//! 公開アクセス解析（`/{code}+`）。

use laravel::axum::http::header;
use laravel::http::Response;
use laravel::prelude::*;
use laravel::view::{data, view};

use crate::config::Shortener;
use crate::http::controllers::links::gone;
use crate::http::resources::LinkResource;
use crate::models::Link;
use crate::support::analytics;
use crate::support::lang::Locale;

pub async fn show(settings: &Shortener, locale: Locale, code: &str) -> laravel::Result<Response> {
    let Some(link) = Link::find_by_code(code).await? else {
        return Err(laravel::abort(404));
    };
    if !link.is_active {
        return Ok(gone());
    }

    let report = analytics::report(settings, locale, link.id).await?;
    let link = LinkResource::from(link);
    let tz = settings.timezone.clone();
    let days = analytics::DAYS;

    let mut response = view("stats", data! { link, report, tz, days }).into_response();
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, "no-store".parse()?);
    response
        .headers_mut()
        .insert("x-robots-tag", "noindex".parse()?);
    Ok(response)
}
