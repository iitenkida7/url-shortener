//! HTTP ハンドラ。

use laravel::axum::http::{HeaderMap, StatusCode, header};
use laravel::config::Section;
use laravel::http::{Redirect, Response};
use laravel::model::create;
use laravel::prelude::*;
use laravel::routing::Params;
use laravel::session::Session;
use laravel::validation::{Valid, invalid};
use laravel::view::{View, data, view};
use rand::Rng;
use serde::Serialize;

use crate::analytics;
use crate::guard;
use crate::models::{Click, Link};
use crate::settings::Settings;

/// 紛らわしい文字（0/O, 1/l/I）を除いた 57 文字。
const CODE_CHARS: &[u8] = b"abcdefghijkmnopqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789";
/// ルートと衝突するパス。
const RESERVED: &[&str] = &["shorten", "up", "favicon.ico", "robots.txt", "about", "terms", "privacy", "api"];
/// ブラウザごとに覚えておく「最近作ったリンク」の数。
const RECENT_LIMIT: usize = 8;

#[laravel::input]
#[validate(anyone)]
pub struct ShortenInput {
    pub url: Option<String>,
    /// ハニーポット。人間には見えない欄で、bot だけが埋める。
    pub website: Option<String>,
    #[serde(rename = "cf-turnstile-response")]
    pub turnstile: Option<String>,
}

#[derive(Serialize)]
struct LinkView {
    code: String,
    url: String,
    host: String,
    short_url: String,
    stats_url: String,
    clicks: i64,
    is_active: bool,
    created_at: laravel::time::Timestamp,
}

impl LinkView {
    fn new(settings: &Settings, link: Link) -> Self {
        Self {
            short_url: settings.short_url(&link.code),
            stats_url: format!("{}+", settings.short_url(&link.code)),
            code: link.code,
            url: link.url,
            host: link.host,
            clicks: link.clicks,
            is_active: link.is_active,
            created_at: link.created_at,
        }
    }
}

async fn generate_code() -> laravel::Result<String> {
    for length in [6, 6, 6, 7, 7, 8] {
        let code: String = {
            let mut rng = rand::thread_rng();
            (0..length).map(|_| CODE_CHARS[rng.gen_range(0..CODE_CHARS.len())] as char).collect()
        };
        if !RESERVED.contains(&code.to_ascii_lowercase().as_str()) && Link::find_by_code(&code).await?.is_none() {
            return Ok(code);
        }
    }
    Err(laravel::abort(503))
}

// ---------------------------------------------------------------------------
// LP 兼 生成ページ
// ---------------------------------------------------------------------------

pub async fn home(settings: Section<Settings>, session: Session) -> laravel::Result<View> {
    // 送信までの時間を測る（速すぎる送信は bot）。
    session.put("form_at", guard::now_millis());

    let created = match session.get::<String>("created") {
        Some(code) => Link::find_by_code(&code).await?.map(|l| LinkView::new(&settings, l)),
        None => None,
    };

    let mut recent = Vec::new();
    for code in session.get::<Vec<String>>("recent").unwrap_or_default() {
        if created.as_ref().is_some_and(|c| c.code == code) {
            continue;
        }
        if let Some(link) = Link::find_by_code(&code).await? {
            recent.push(LinkView::new(&settings, link));
        }
    }

    let host = settings.display_host();
    let turnstile_site_key = settings.turnstile_site_key.clone();
    let abuse_contact = settings.abuse_contact.clone();
    Ok(view("home", data! { created, recent, host, turnstile_site_key, abuse_contact }))
}

pub async fn shorten(
    settings: Section<Settings>,
    session: Session,
    headers: HeaderMap,
    Valid(input): Valid<ShortenInput>,
) -> laravel::Result<Redirect> {
    let ip = guard::client_ip(&settings, &headers);
    let creator = guard::fingerprint(&settings, &ip);

    // bot 対策：ハニーポットと送信速度。どちらも理由は明かさない。
    let filled_at: Option<i64> = session.get("form_at");
    let too_fast = filled_at.is_none_or(|at| guard::now_millis() - at < guard::MIN_FILL_MILLIS);
    if input.website.as_deref().is_some_and(|v| !v.trim().is_empty()) || too_fast {
        invalid!(url => "送信を受け付けられませんでした。ページを再読み込みしてもう一度お試しください。");
    }

    let (url, host) = match guard::check_url(&settings, input.url.as_deref().unwrap_or_default()) {
        Ok(ok) => ok,
        Err(message) => invalid!(url => message),
    };

    if !guard::verify_turnstile(&settings, input.turnstile.as_deref(), &ip).await? {
        invalid!(url => "ロボットでないことの確認に失敗しました。もう一度お試しください。");
    }
    if let Some(message) = guard::check_rate(&settings, &creator).await? {
        invalid!(url => message);
    }

    let code = generate_code().await?;
    let link = create!(Link { code: code, url: url, host: host, creator: creator }).await?;

    let mut recent: Vec<String> = session.get("recent").unwrap_or_default();
    recent.retain(|c| c != &link.code);
    recent.insert(0, link.code.clone());
    recent.truncate(RECENT_LIMIT);
    session.put("recent", recent);
    session.flash("created", &link.code);
    // 次の送信も「表示からの経過時間」を測り直す。
    session.put("form_at", guard::now_millis());

    Ok(Redirect::to("/#result"))
}

// ---------------------------------------------------------------------------
// リダイレクト & 解析ページ
// ---------------------------------------------------------------------------

pub async fn resolve(
    settings: Section<Settings>,
    Params(code): Params<String>,
    headers: HeaderMap,
) -> laravel::Result<Response> {
    if let Some(code) = code.strip_suffix('+') {
        return stats(&settings, code).await;
    }

    let Some(mut link) = Link::find_by_code(&code).await? else {
        return Err(laravel::abort(404));
    };
    if !link.is_active {
        return Ok(gone(&settings));
    }

    if let Err(error) = record_click(&settings, &mut link, &headers).await {
        // 集計の失敗で転送を止めない。
        laravel::report(error);
    }

    let mut response = Redirect::to(link.url.clone()).into_response();
    *response.status_mut() = StatusCode::FOUND;
    response.headers_mut().insert(header::CACHE_CONTROL, "private, no-store".parse().unwrap());
    response.headers_mut().insert(header::REFERRER_POLICY, "unsafe-url".parse().unwrap());
    Ok(response)
}

async fn record_click(settings: &Settings, link: &mut Link, headers: &HeaderMap) -> laravel::Result<()> {
    let text = |name: header::HeaderName| headers.get(name).and_then(|v| v.to_str().ok());
    let user_agent = text(header::USER_AGENT).unwrap_or_default();
    let visit = analytics::classify(user_agent);

    let ip = guard::client_ip(settings, headers);
    let visitor = guard::fingerprint(settings, &format!("{ip}|{user_agent}"));
    if !guard::should_count_click(link.id, &visitor).await? {
        return Ok(());
    }

    let country = settings
        .country_header
        .as_deref()
        .and_then(|name| headers.get(name))
        .and_then(|v| v.to_str().ok())
        .map(|v| v.trim().to_ascii_uppercase())
        .filter(|v| v.len() == 2 && v != "XX" && v != "T1");

    create!(Click {
        link_id: link.id,
        visitor: visitor,
        referrer: analytics::referrer_host(settings, text(header::REFERER)),
        browser: visit.browser,
        os: visit.os,
        device: visit.device,
        language: analytics::language(text(header::ACCEPT_LANGUAGE)),
        country: country,
        is_bot: visit.is_bot,
    })
    .await?;

    if !visit.is_bot {
        link.increment(Link::clicks, 1).await?;
    }
    Ok(())
}

async fn stats(settings: &Settings, code: &str) -> laravel::Result<Response> {
    let Some(link) = Link::find_by_code(code).await? else {
        return Err(laravel::abort(404));
    };
    if !link.is_active {
        return Ok(gone(settings));
    }

    let report = analytics::report(settings, link.id).await?;
    let link = LinkView::new(settings, link);
    let tz = settings.timezone.clone();
    let host = settings.display_host();
    let days = analytics::DAYS;
    let abuse_contact = settings.abuse_contact.clone();

    let mut response = view("stats", data! { link, report, tz, host, days, abuse_contact }).into_response();
    response.headers_mut().insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
    response.headers_mut().insert("x-robots-tag", "noindex".parse().unwrap());
    Ok(response)
}

fn gone(settings: &Settings) -> Response {
    let host = settings.display_host();
    let abuse_contact = settings.abuse_contact.clone();
    let mut response = view("gone", data! { host, abuse_contact }).into_response();
    *response.status_mut() = StatusCode::GONE;
    response
}

pub async fn qr(settings: Section<Settings>, Params(code): Params<String>) -> laravel::Result<Response> {
    let Some(link) = Link::find_by_code(&code).await?.filter(|l| l.is_active) else {
        return Err(laravel::abort(404));
    };
    let target = settings.short_url(&link.code);
    let svg = qrcode::QrCode::with_error_correction_level(target.as_bytes(), qrcode::EcLevel::M)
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

pub async fn robots() -> Response {
    (
        [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
        "User-agent: *\nAllow: /$\nDisallow: /\n",
    )
        .into_response()
}
