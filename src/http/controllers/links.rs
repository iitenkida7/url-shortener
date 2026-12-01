//! 短縮 URL の転送と QR コード。

use laravel::axum::http::{StatusCode, header};
use laravel::config::Section;
use laravel::http::{Redirect, Request, Response};
use laravel::model::create;
use laravel::prelude::*;
use laravel::routing::Params;
use laravel::view::{data, view};

use crate::config::Shortener;
use crate::http::controllers::stats;
use crate::models::{Click, Link};
use crate::support::lang::Locale;
use crate::support::{abuse, analytics};

/// `/{code}` を転送し、`/{code}+` は解析ページを返す。
pub async fn show(
    settings: Section<Shortener>,
    Params(code): Params<String>,
    request: Request,
) -> laravel::Result<Response> {
    if let Some(code) = code.strip_suffix('+') {
        let locale = Locale::from_accept_language(request.header(header::ACCEPT_LANGUAGE));
        return stats::show(&settings, locale, code).await;
    }

    let Some(mut link) = Link::find_by_code(&code).await? else {
        return Err(laravel::abort(404));
    };
    if !link.is_active {
        return Ok(gone());
    }

    if let Err(error) = record_click(&settings, &mut link, &request).await {
        // 集計の失敗で転送を止めない。
        laravel::report(error);
    }

    let mut response = Redirect::to(link.url.clone()).into_response();
    *response.status_mut() = StatusCode::FOUND;
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, "private, no-store".parse()?);
    response
        .headers_mut()
        .insert(header::REFERRER_POLICY, "unsafe-url".parse()?);
    Ok(response)
}

async fn record_click(
    settings: &Shortener,
    link: &mut Link,
    request: &Request,
) -> laravel::Result<()> {
    let user_agent = request.header(header::USER_AGENT).unwrap_or_default();
    let visit = analytics::classify(user_agent);
    let visitor = abuse::fingerprint(&format!("{}|{user_agent}", request.ip()));
    if !abuse::should_count_click(link.id, &visitor).await? {
        return Ok(());
    }

    let country = settings
        .country_header()
        .and_then(|name| request.header(name))
        .map(|v| v.trim().to_ascii_uppercase())
        .filter(|v| v.len() == 2 && v != "XX" && v != "T1");

    create!(Click {
        link: &*link,
        visitor: visitor,
        referrer: analytics::referrer_host(request.header(header::REFERER)),
        browser: visit.browser,
        os: visit.os,
        device: visit.device,
        language: analytics::language(request.header(header::ACCEPT_LANGUAGE)),
        country: country,
        is_bot: visit.is_bot,
    })
    .await?;

    if !visit.is_bot {
        link.increment(Link::clicks, 1).await?;
    }
    Ok(())
}

/// 停止されたリンク。
pub fn gone() -> Response {
    let mut response = view("gone", data! {}).into_response();
    *response.status_mut() = StatusCode::GONE;
    response
}

pub async fn qr(Params(code): Params<String>) -> laravel::Result<Response> {
    let Some(link) = Link::find_by_code(&code).await?.filter(|l| l.is_active) else {
        return Err(laravel::abort(404));
    };
    let svg = qrcode::QrCode::with_error_correction_level(
        link.short_url().as_bytes(),
        qrcode::EcLevel::M,
    )
    .map_err(|_| laravel::abort(500))?
    .render::<qrcode::render::svg::Color>()
    .min_dimensions(320, 320)
    .quiet_zone(true)
    .dark_color(qrcode::render::svg::Color("#0b1020"))
    .light_color(qrcode::render::svg::Color("#ffffff"))
    .build();

    Ok((
        [
            (header::CONTENT_TYPE, "image/svg+xml; charset=utf-8"),
            (header::CACHE_CONTROL, "public, max-age=86400"),
        ],
        svg,
    )
        .into_response())
}

/// 短縮 URL はクロールを許可する。SNS のプレビュー取得 bot（X など）は robots.txt を守るので、
/// ここで止めると転送先の OGP カードが出なくなる。解析ページは `noindex` で検索結果から外す。
pub async fn robots() -> Response {
    (
        [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
        "User-agent: *\nAllow: /\n",
    )
        .into_response()
}
