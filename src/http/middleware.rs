//! アプリのミドルウェア。

use laravel::axum::http::HeaderValue;
use laravel::axum::http::header::{self, HeaderName};
use laravel::http::{Next, Request, Response, middleware};

use crate::support::lang::Locale;

/// 外部から読むのは CDN（Tailwind・htmx、SRI つき）、Google Fonts（丸ゴシック）、Turnstile（任意）だけ。
///
/// - インラインの `<script>` はリクエストごとの nonce（`{{ csp_nonce() }}`）があるものだけ実行できる。
/// - htmx の eval 系機能は無効化しているので `unsafe-eval` は許可しない。
/// - スタイルは Tailwind のブラウザ版が実行時に `<style>` を差し込み、グラフは `style` 属性を使うので
///   `unsafe-inline` のまま（style-src に nonce を入れると unsafe-inline が無効になるため入れない）。
fn content_security_policy(nonce: &str) -> String {
    format!(
        "default-src 'self'; \
         script-src 'self' 'nonce-{nonce}' https://cdn.jsdelivr.net https://challenges.cloudflare.com; \
         style-src 'self' 'unsafe-inline' https://fonts.googleapis.com; \
         font-src 'self' https://fonts.gstatic.com; \
         img-src 'self' data:; \
         media-src 'self' data:; \
         frame-src https://challenges.cloudflare.com; \
         connect-src 'self' https://challenges.cloudflare.com; \
         base-uri 'none'; form-action 'self'; frame-ancestors 'none'; object-src 'none'"
    )
}

/// フレームワーク標準（X-Frame-Options・nosniff）に加えるセキュリティヘッダー。
/// ハンドラが自分で付けたヘッダー（転送時の Referrer-Policy など）は上書きしない。
#[middleware]
pub async fn security_headers(request: Request, next: Next) -> Response {
    let nonce = laravel::str::random(32);
    laravel::view::use_csp_nonce(&nonce);

    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    if let Ok(policy) = HeaderValue::from_str(&content_security_policy(&nonce)) {
        headers
            .entry(header::CONTENT_SECURITY_POLICY)
            .or_insert(policy);
    }
    let mut set = |name: HeaderName, value: &'static str| {
        headers
            .entry(name)
            .or_insert(HeaderValue::from_static(value));
    };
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
    // SNS のクローラーは Accept-Language を送らないことが多い。そのときは URL に日本語があれば日本語にする
    // （clk.jp/ゆいの誕プレ のシェアカードが日本語になるように）。
    let locale = match request.header(header::ACCEPT_LANGUAGE) {
        Some(value) => Locale::from_accept_language(Some(value)),
        None => {
            let path = percent_encoding::percent_decode_str(request.path()).decode_utf8_lossy();
            if path
                .chars()
                .any(|c| matches!(c as u32, 0x3040..=0x30ff | 0x3400..=0x9fff))
            {
                Locale::Ja
            } else {
                Locale::En
            }
        }
    };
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
