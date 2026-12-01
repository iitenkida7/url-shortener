//! LP 兼 生成ページと、短縮 URL の作成。

use laravel::config::Section;
use laravel::http::{Redirect, Request};
use laravel::model::create;
use laravel::session::Session;
use laravel::validation::invalid;
use laravel::view::{View, data, view};

use crate::config::Shortener;
use crate::http::requests::ShortenRequest;
use crate::http::resources::LinkResource;
use crate::models::Link;
use crate::support::abuse;
use crate::support::lang::{Locale, translate};

/// ブラウザごとに覚えておく「最近作ったリンク」の数。
const RECENT_LIMIT: usize = 8;

pub async fn show(settings: Section<Shortener>, session: Session) -> laravel::Result<View> {
    // 送信までの時間を測る（速すぎる送信は bot）。
    session.put(abuse::FORM_SHOWN_AT, abuse::now_millis());

    let created_code: Option<String> = session.get("created");
    let created = match &created_code {
        Some(code) => Link::find_by_code(code).await?.map(LinkResource::from),
        None => None,
    };

    let mut recent = Vec::new();
    for code in session.get::<Vec<String>>("recent").unwrap_or_default() {
        if created_code.as_ref() == Some(&code) {
            continue;
        }
        if let Some(link) = Link::find_by_code(&code).await?.filter(|l| l.is_active) {
            recent.push(LinkResource::from(link));
        }
    }

    let turnstile_site_key = settings.turnstile_site_key();
    let catalog = crate::rooms::catalog();
    Ok(view(
        "home",
        data! { created, recent, turnstile_site_key, catalog },
    ))
}

pub async fn store(
    settings: Section<Shortener>,
    session: Session,
    request: Request,
) -> laravel::Result<Redirect> {
    let ip = request.ip();
    let locale = Locale::from_accept_language(request.header("accept-language"));
    let input: ShortenRequest = request.validate().await?;
    let creator = abuse::fingerprint(&ip.to_string());

    // bot 対策：ハニーポットと送信速度。どちらも理由は明かさない。
    let shown_at: Option<i64> = session.get(abuse::FORM_SHOWN_AT);
    let too_fast = shown_at.is_none_or(|at| abuse::now_millis() - at < abuse::MIN_FILL_MILLIS);
    if input
        .website
        .as_deref()
        .is_some_and(|v| !v.trim().is_empty())
        || too_fast
    {
        invalid!(url => translate(locale, "We couldn't accept that submission. Please reload the page and try again."));
    }

    let (url, host) = match abuse::check_url(&settings, input.url.as_deref().unwrap_or_default()) {
        Ok(checked) => checked,
        Err(message) => invalid!(url => translate(locale, message)),
    };

    if !abuse::verify_turnstile(&settings, input.turnstile.as_deref(), ip).await? {
        invalid!(url => translate(locale, "We couldn't verify that you're human. Please try again."));
    }
    if let Some(message) = abuse::creation_limit(&settings, &creator).await? {
        invalid!(url => translate(locale, message));
    }

    let code = Link::generate_code().await?;
    let link = create!(Link {
        code: code,
        url: url,
        host: host,
        creator: creator
    })
    .await?;

    let mut recent: Vec<String> = session.get("recent").unwrap_or_default();
    recent.retain(|c| c != &link.code);
    recent.insert(0, link.code.clone());
    recent.truncate(RECENT_LIMIT);
    session.put("recent", recent);
    session.flash("created", &link.code);
    session.put(abuse::FORM_SHOWN_AT, abuse::now_millis());

    Ok(Redirect::to("/#result"))
}
