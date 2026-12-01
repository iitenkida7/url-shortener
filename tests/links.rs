//! 短縮 URL の作成・転送・解析の機能テスト。アプリは `app::testing::create`（インメモリ SQLite）。

use app::models::{Click, Link};
use app::support::abuse::{FORM_SHOWN_AT, now_millis};
use laravel::Application;
use laravel::model::create;
use laravel::testing::MakesHttpRequests;
use serde_json::json;

/// フォームを表示してから十分に時間が経ったセッション。
fn filled_form() -> serde_json::Value {
    json!({ FORM_SHOWN_AT: now_millis() - 5_000 })
}

async fn link(code: &str, url: &str) -> laravel::Result<Link> {
    create!(Link {
        code: code,
        url: url,
        host: "example.com",
        creator: "test"
    })
    .await
}

#[laravel::test]
async fn the_landing_page_is_english_by_default(app: Application) {
    app.get("/")
        .await
        .assert_ok()
        .assert_see("<html lang=\"en\"")
        .assert_see("Shorten long links.")
        .assert_dont_see("長いURLを、短く。")
        .assert_header("content-language", "en")
        .assert_header_contains("vary", "Accept-Language")
        .assert_see("name=\"_token\"");
}

#[laravel::test]
async fn the_landing_page_is_japanese_when_the_browser_prefers_it(app: Application) {
    app.get("/")
        .header("accept-language", "ja-JP,ja;q=0.9,en-US;q=0.8")
        .await
        .assert_ok()
        .assert_see("<html lang=\"ja\"")
        .assert_see("長いURLを、短く。")
        .assert_header("content-language", "ja");

    // 日本語が 2 番手なら英語。
    app.get("/")
        .header("accept-language", "en-US,en;q=0.9,ja;q=0.8")
        .await
        .assert_see("Shorten long links.");
}

#[laravel::test]
async fn validation_messages_follow_the_language(app: Application) {
    app.post("/shorten")
        .from("/")
        .with_session(filled_form())
        .form([("url", "https://bit.ly/abc")])
        .await
        .assert_redirect_back_with_errors(&["url"]);

    app.post("/shorten")
        .from("/")
        .header("accept-language", "ja")
        .with_session(filled_form())
        .form([("url", "https://bit.ly/abc")])
        .follow_redirects()
        .await
        .assert_see("このドメインの URL は短縮できません");
}

#[laravel::test]
async fn anyone_can_shorten_a_url(app: Application) -> laravel::Result<()> {
    app.post("/shorten")
        .from("/")
        .with_session(filled_form())
        .form([("url", "example.com/some/long/path?x=1")])
        .await
        .assert_redirect_to("/#result");

    let links: Vec<Link> = Link::query().get().await?;
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].url, "https://example.com/some/long/path?x=1");
    assert_eq!(links[0].host, "example.com");
    assert_eq!(links[0].code.len(), 6);
    assert_eq!(
        links[0].creator.len(),
        32,
        "the creator is a hash, not an IP address"
    );
    Ok(())
}

#[laravel::test]
async fn bots_that_submit_instantly_or_fill_the_honeypot_are_rejected(
    app: Application,
) -> laravel::Result<()> {
    app.post("/shorten")
        .from("/")
        .with_session(json!({ FORM_SHOWN_AT: now_millis() }))
        .form([("url", "https://example.com/")])
        .await
        .assert_redirect_back_with_errors(&["url"]);

    app.post("/shorten")
        .from("/")
        .with_session(filled_form())
        .form([
            ("url", "https://example.com/"),
            ("website", "http://spam.example"),
        ])
        .await
        .assert_redirect_back_with_errors(&["url"]);

    app.post("/shorten")
        .from("/")
        .form([("url", "https://example.com/")])
        .await
        .assert_redirect_back_with_errors(&["url"]);

    assert_eq!(Link::query().count().await?, 0);
    Ok(())
}

#[laravel::test]
async fn dangerous_destinations_are_rejected(app: Application) -> laravel::Result<()> {
    for url in [
        "https://bit.ly/abc",
        "http://192.168.0.1/",
        "https://clk.test/abc",
        "javascript:alert(1)",
    ] {
        app.post("/shorten")
            .from("/")
            .with_session(filled_form())
            .form([("url", url)])
            .await
            .assert_redirect_back_with_errors(&["url"]);
    }
    assert_eq!(Link::query().count().await?, 0);
    Ok(())
}

#[laravel::test]
async fn creation_is_rate_limited_per_client(app: Application) -> laravel::Result<()> {
    for i in 0..5 {
        app.post("/shorten")
            .from("/")
            .with_ip([203, 0, 113, 7])
            .with_session(filled_form())
            .form([("url", format!("https://example.com/{i}"))])
            .await
            .assert_redirect_to("/#result");
    }
    app.post("/shorten")
        .from("/")
        .with_ip([203, 0, 113, 7])
        .with_session(filled_form())
        .form([("url", "https://example.com/6")])
        .await
        .assert_redirect_back_with_errors(&["url"]);

    // 別の利用者は作れる。
    app.post("/shorten")
        .from("/")
        .with_ip([198, 51, 100, 9])
        .with_session(filled_form())
        .form([("url", "https://example.com/other")])
        .await
        .assert_redirect_to("/#result");

    assert_eq!(Link::query().count().await?, 6);
    Ok(())
}

#[laravel::test]
async fn the_client_ip_comes_from_the_trusted_proxy(app: Application) -> laravel::Result<()> {
    for client in ["203.0.113.1", "203.0.113.2"] {
        app.post("/shorten")
            .from("/")
            .with_ip([172, 16, 5, 9])
            .header("x-forwarded-for", client)
            .with_session(filled_form())
            .form([("url", format!("https://example.com/{client}"))])
            .await
            .assert_redirect_to("/#result");
    }
    let links: Vec<Link> = Link::query().get().await?;
    assert_ne!(links[0].creator, links[1].creator);
    Ok(())
}

#[laravel::test]
async fn short_links_redirect_and_count_human_clicks(app: Application) -> laravel::Result<()> {
    link("abc123", "https://example.com/landing").await?;

    app.get("/abc123")
        .header(
            "user-agent",
            "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) Mobile Safari/604.1",
        )
        .header("referer", "https://t.co/xyz")
        .await
        .assert_status(302)
        .assert_header("location", "https://example.com/landing")
        .assert_header("cache-control", "private, no-store");

    app.get("/abc123")
        .header("user-agent", "Twitterbot/1.0")
        .await
        .assert_status(302);

    let link = Link::find_by_code("abc123").await?.unwrap();
    assert_eq!(link.clicks, 1, "bots are recorded but not counted");

    let clicks: Vec<Click> = Click::query().latest(Click::id).get().await?;
    assert_eq!(clicks.len(), 2);
    assert!(clicks[0].is_bot);
    assert_eq!(clicks[1].referrer.as_deref(), Some("x.com"));
    assert_eq!(
        (clicks[1].os.as_str(), clicks[1].device.as_str()),
        ("iOS", "mobile")
    );
    Ok(())
}

#[laravel::test]
async fn repeated_clicks_from_one_visitor_are_not_counted(app: Application) -> laravel::Result<()> {
    link("rapid1", "https://example.com/").await?;
    for _ in 0..10 {
        app.get("/rapid1")
            .header("user-agent", "Mozilla/5.0 Chrome/131")
            .await
            .assert_status(302);
    }
    assert_eq!(Link::find_by_code("rapid1").await?.unwrap().clicks, 3);
    Ok(())
}

#[laravel::test]
async fn anyone_can_see_the_analytics(app: Application) -> laravel::Result<()> {
    link("stats1", "https://example.com/report").await?;
    app.get("/stats1+")
        .await
        .assert_ok()
        .assert_see("No clicks yet");

    app.get("/stats1")
        .header("user-agent", "Mozilla/5.0 (Windows NT 10.0) Chrome/131")
        .await;
    app.get("/stats1+")
        .await
        .assert_ok()
        .assert_header("x-robots-tag", "noindex")
        .assert_see("Public analytics")
        .assert_see("https://example.com/report")
        .assert_see("Desktop")
        .assert_see("Windows");
    app.get("/stats1+")
        .header("accept-language", "ja")
        .await
        .assert_see("公開アクセス解析")
        .assert_see("日別クリック")
        .assert_see("PC");
    Ok(())
}

#[laravel::test]
async fn unknown_and_blocked_links(app: Application) -> laravel::Result<()> {
    // 存在しないコードは空き部屋になる（bot や UA なしでは作らない）。
    app.get("/nothing")
        .await
        .assert_ok()
        .assert_see("This room is empty!");
    app.get("/nothing+").await.assert_status(404);
    // 部屋にできない名前は 404。
    app.get("/has%20space").await.assert_status(404);

    let mut blocked = link("block1", "https://example.com/").await?;
    laravel::model::update!(blocked { is_active: false }).await?;
    app.get("/block1").await.assert_status(410);
    app.get("/block1+").await.assert_status(410);
    app.get("/block1/qr.svg").await.assert_status(404);
    Ok(())
}

#[laravel::test]
async fn qr_codes_are_svg(app: Application) -> laravel::Result<()> {
    link("qrcode", "https://example.com/").await?;
    app.get("/qrcode/qr.svg")
        .await
        .assert_ok()
        .assert_header("content-type", "image/svg+xml; charset=utf-8")
        .assert_see("<svg");
    Ok(())
}

#[laravel::test]
async fn pages_send_security_headers(app: Application) -> laravel::Result<()> {
    app.get("/")
        .await
        .assert_header_contains("content-security-policy", "frame-ancestors 'none'")
        .assert_header_contains("content-security-policy", "script-src 'self' 'nonce-")
        .assert_see("<script nonce=\"")
        .assert_header("referrer-policy", "strict-origin-when-cross-origin")
        .assert_header_present("permissions-policy")
        .assert_header("x-content-type-options", "nosniff");

    // インラインスクリプトは nonce で許可する（unsafe-inline は使わない）。
    let csp = app
        .get("/")
        .await
        .header("content-security-policy")
        .unwrap_or_default()
        .to_owned();
    let script_src = csp
        .split(';')
        .find(|d| d.trim().starts_with("script-src"))
        .unwrap_or_default();
    assert!(!script_src.contains("unsafe-inline"), "{script_src}");

    // 転送時は行き先に参照元を渡す（ハンドラの指定を優先）。
    link("hdr001", "https://example.com/").await?;
    app.get("/hdr001")
        .await
        .assert_header("referrer-policy", "unsafe-url");
    Ok(())
}

#[laravel::test]
async fn social_preview_bots_follow_the_redirect_to_the_destination_ogp(
    app: Application,
) -> laravel::Result<()> {
    link("social", "https://example.com/article").await?;

    // robots.txt で止めると X などはカード（転送先の OGP）を出さない。
    app.get("/robots.txt")
        .await
        .assert_ok()
        .assert_see("Allow: /")
        .assert_dont_see("Disallow");

    for bot in [
        "Twitterbot/1.0",
        "facebookexternalhit/1.1 (+http://www.facebook.com/externalhit_uatext.php)",
        "Slackbot-LinkExpanding 1.0 (+https://api.slack.com/robots)",
        "Mozilla/5.0 (compatible; Discordbot/2.0; +https://discordapp.com)",
    ] {
        app.get("/social")
            .header("user-agent", bot)
            .await
            .assert_status(302)
            .assert_header("location", "https://example.com/article");
    }

    // 同じ IP から大量に来ても、ページ用の上限（240/分）では止めない。
    for i in 0..300 {
        let response = app
            .get("/social")
            .with_ip([203, 0, 113, 50])
            .header("user-agent", "Twitterbot/1.0")
            .await;
        assert_eq!(
            response.status().as_u16(),
            302,
            "request #{i}: limit {:?}",
            response.headers().get("x-ratelimit-limit")
        );
    }

    assert_eq!(
        Link::find_by_code("social").await?.unwrap().clicks,
        0,
        "bots are not counted"
    );
    Ok(())
}
