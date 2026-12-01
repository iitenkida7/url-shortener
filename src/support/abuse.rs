//! 乱用対策：URL ポリシー、作成のレート制限、送信速度、Turnstile、IP のハッシュ化。

use std::net::IpAddr;

use laravel::rate_limit::{self, Limit};
use laravel::time::Timestamp;
use sha2::{Digest, Sha256};

use crate::config::{Shortener, matches_domain};

pub const MAX_URL_LENGTH: usize = 2048;

/// フォーム表示からこれより速い送信は bot とみなす（ミリ秒）。
pub const MIN_FILL_MILLIS: i64 = 1200;

/// フォームを表示した時刻を入れておくセッションキー。
pub const FORM_SHOWN_AT: &str = "form_shown_at";

pub fn now_millis() -> i64 {
    Timestamp::now().as_millisecond()
}

/// IP などを `APP_KEY` をソルトにした不可逆なハッシュにする。生の値は保存しない。
pub fn fingerprint(value: &str) -> String {
    let salt = laravel::config().app.key.clone().unwrap_or_default();
    let mut hasher = Sha256::new();
    hasher.update(salt.as_bytes());
    hasher.update(b"|");
    hasher.update(value.as_bytes());
    hex::encode(&hasher.finalize()[..16])
}

/// 入力された URL を正規化し、短縮してよいか判定する。`Ok((url, host))`。エラーは翻訳キー（英語の原文）。
pub fn check_url(settings: &Shortener, raw: &str) -> Result<(String, String), &'static str> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Err("Please enter a URL.");
    }
    if raw.len() > MAX_URL_LENGTH {
        return Err("The URL is too long (up to 2,048 characters).");
    }
    if raw.chars().any(char::is_whitespace) {
        return Err("The URL can't contain spaces.");
    }

    let candidate = if raw.contains("://") {
        raw.to_owned()
    } else {
        format!("https://{raw}")
    };
    let url = url::Url::parse(&candidate).map_err(|_| "That doesn't look like a valid URL.")?;

    if !matches!(url.scheme(), "http" | "https") {
        return Err("Only http:// and https:// URLs can be shortened.");
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("URLs containing a username or password can't be shortened.");
    }

    let host = url
        .host_str()
        .ok_or("That doesn't look like a valid URL.")?
        .trim_end_matches('.')
        .to_ascii_lowercase();

    let internal = match url.host() {
        Some(url::Host::Ipv4(ip)) => is_internal(IpAddr::V4(ip)),
        Some(url::Host::Ipv6(ip)) => is_internal(IpAddr::V6(ip)),
        Some(url::Host::Domain(_)) => {
            !host.contains('.')
                || host == "localhost"
                || [
                    ".localhost",
                    ".local",
                    ".internal",
                    ".lan",
                    ".home.arpa",
                    ".onion",
                ]
                .iter()
                .any(|suffix| host.ends_with(suffix))
        }
        None => true,
    };
    if internal {
        return Err("This destination can't be shortened.");
    }

    let own = Shortener::own_host();
    if !own.is_empty() && matches_domain(&host, &own) {
        return Err("Links on this service are already short.");
    }
    if settings.blocks(&host) {
        return Err("URLs on this domain can't be shortened (including other URL shorteners).");
    }

    Ok((url.to_string(), host))
}

fn is_internal(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let [a, b, ..] = ip.octets();
            ip.is_private()
                || ip.is_loopback()
                || ip.is_link_local()
                || ip.is_unspecified()
                || ip.is_broadcast()
                || ip.is_documentation()
                || (a == 100 && (b & 0b1100_0000) == 64)
        }
        IpAddr::V6(ip) => {
            ip.is_loopback()
                || ip.is_unspecified()
                || (ip.segments()[0] & 0xfe00) == 0xfc00
                || (ip.segments()[0] & 0xffc0) == 0xfe80
                || ip
                    .to_ipv4_mapped()
                    .is_some_and(|v4| is_internal(IpAddr::V4(v4)))
        }
    }
}

/// 作成のレート制限。超えていれば翻訳キー（英語の原文）を返す。
pub async fn creation_limit(
    settings: &Shortener,
    creator: &str,
) -> laravel::Result<Option<&'static str>> {
    let checks = [
        (
            "create:global".to_owned(),
            Limit::per_hour(settings.create_global_per_hour.max(1)),
            "We're busy right now. Please try again in a little while.",
        ),
        (
            format!("create:minute:{creator}"),
            Limit::per_minute(settings.create_per_minute.max(1)),
            "You're creating links too quickly. Please wait a minute and try again.",
        ),
        (
            format!("create:day:{creator}"),
            Limit::per_day(settings.create_per_day.max(1)),
            "You've reached today's limit. Please try again tomorrow.",
        ),
    ];
    for (key, limit, message) in checks {
        if rate_limit::attempt(&key, limit).await?.is_err() {
            return Ok(Some(message));
        }
    }
    Ok(None)
}

/// 同じ訪問者による同じリンクの連打は集計しない（転送はする）。
pub async fn should_count_click(link_id: i64, visitor: &str) -> laravel::Result<bool> {
    Ok(
        rate_limit::attempt(&format!("click:{link_id}:{visitor}"), Limit::per_minute(3))
            .await?
            .is_ok(),
    )
}

/// Cloudflare Turnstile のトークンを検証する。キー未設定なら常に通す。
pub async fn verify_turnstile(
    settings: &Shortener,
    token: Option<&str>,
    ip: IpAddr,
) -> laravel::Result<bool> {
    let Some((_, secret)) = settings.turnstile() else {
        return Ok(true);
    };
    let Some(token) = token.filter(|t| !t.is_empty()) else {
        return Ok(false);
    };

    let ip = ip.to_string();
    let response =
        laravel::http::client::post("https://challenges.cloudflare.com/turnstile/v0/siteverify")
            .form([
                ("secret", secret),
                ("response", token),
                ("remoteip", ip.as_str()),
            ])
            .await;
    let Ok(response) = response else {
        // 検証サービスの障害時は通す（可用性優先。レート制限は別に効いている）。
        return Ok(true);
    };
    let body: serde_json::Value = response.json().unwrap_or_default();
    Ok(body
        .get("success")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false))
}

#[cfg(test)]
mod tests {
    use laravel::Application;
    use laravel::config::Env;

    use super::*;

    fn settings() -> Shortener {
        Shortener::from_env(&Env::from_iter([("BLOCKED_DOMAINS", "evil.example")]))
    }

    #[laravel::test]
    fn accepts_and_normalizes_urls(_app: Application) {
        let s = settings();
        assert_eq!(
            check_url(&s, "example.com/a?b=1").unwrap(),
            (
                "https://example.com/a?b=1".to_owned(),
                "example.com".to_owned()
            )
        );
        assert_eq!(
            check_url(&s, " https://Example.COM ").unwrap().1,
            "example.com"
        );
        assert!(check_url(&s, "http://例え.jp/パス").is_ok());
    }

    #[laravel::test]
    fn rejects_dangerous_urls(_app: Application) {
        let s = settings();
        for url in [
            "",
            "javascript:alert(1)",
            "ftp://example.com/file",
            "https://user:pass@example.com/",
            "http://localhost:8080/",
            "http://127.0.0.1/",
            "http://10.0.0.5/",
            "http://192.168.1.1/",
            "http://169.254.169.254/latest/meta-data",
            "http://[::1]/",
            "http://intranet/",
            "http://printer.local/",
            "https://clk.test/abc",
            "https://www.clk.test/abc",
            "https://bit.ly/x",
            "https://sub.evil.example/",
            "https://exa mple.com/",
        ] {
            assert!(check_url(&s, url).is_err(), "{url} should be rejected");
        }
        assert!(
            check_url(
                &s,
                &format!("https://example.com/{}", "a".repeat(MAX_URL_LENGTH))
            )
            .is_err()
        );
    }
}
