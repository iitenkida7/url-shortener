//! アプリのミドルウェア。

use laravel::axum::http::HeaderValue;
use laravel::axum::http::header::{self, HeaderName};
use laravel::http::{Next, Request, Response, middleware};

use crate::support::lang::Locale;

/// 外部から読むのは CDN（Tailwind・htmx、SRI つき）と Turnstile（任意）だけ。
/// htmx の eval 系機能は無効化しているので `unsafe-eval` は許可しない。
const CONTENT_SECURITY_POLICY: &str = "default-src 'self'; \
    script-src 'self' 'unsafe-inline' https://cdn.jsdelivr.net https://challenges.cloudflare.com; \
    style-src 'self' 'unsafe-inline'; \
    img-src 'self' data:; \
    frame-src https://challenges.cloudflare.com; \
    connect-src 'self' https://challenges.cloudflare.com; \
    base-uri 'none'; form-action 'self'; frame-ancestors 'none'; object-src 'none'";

/// フレームワーク標準（X-Frame-Options・nosniff）に加えるセキュリティヘッダー。
/// ハンドラが自分で付けたヘッダー（転送時の Referrer-Policy など）は上書きしない。
#[middleware]
pub async fn security_headers(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    let mut set = |name: HeaderName, value: &'static str| {
        headers
            .entry(name)
            .or_insert(HeaderValue::from_static(value));
    };

    set(header::CONTENT_SECURITY_POLICY, CONTENT_SECURITY_POLICY);
    set(header::REFERRER_POLICY, "strict-origin-when-cross-origin");
    set(
        HeaderName::from_static("permissions-policy"),
        "camera=(), microphone=(), geolocation=(), interest-cohort=()",
    );
    if laravel::config().app.env.is_production() {
        set(
            header::STRICT_TRANSPORT_SECURITY,
            "max-age=31536000; includeSubDomains",
        );
    }
    response
}

/// 言語を決めてビューに渡す（`locale`）。キャッシュが言語ごとに分かれるよう `Vary` を付ける。
#[middleware]
pub async fn localize(request: Request, next: Next) -> Response {
    let locale = Locale::from_accept_language(request.header(header::ACCEPT_LANGUAGE));
    laravel::view::share("locale", locale);

    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    headers.append(header::VARY, HeaderValue::from_static("Accept-Language"));
    headers.insert(
        header::CONTENT_LANGUAGE,
        HeaderValue::from_static(locale.code()),
    );
    response
}
