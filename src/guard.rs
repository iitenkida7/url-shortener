//! 乱用対策：URL ポリシー、レート制限、ハニーポット、送信速度チェック、Turnstile（任意）。

use std::net::IpAddr;

use laravel::axum::http::HeaderMap;
use laravel::rate_limit::{self, Limit};
use laravel::time::Timestamp;
use sha2::{Digest, Sha256};

use crate::settings::Settings;

pub const MAX_URL_LENGTH: usize = 2048;

/// フォーム表示からこれより速い送信は bot とみなす（ミリ秒）。
pub const MIN_FILL_MILLIS: i64 = 1200;

/// クライアント IP。Fly.io ではエッジが `Fly-Client-IP` を上書きするので信頼できる。
pub fn client_ip(settings: &Settings, headers: &HeaderMap) -> String {
    headers
        .get(settings.ip_header.as_str())
        .and_then(|v| v.to_str().ok())
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "local".to_owned())
}

/// IP などを不可逆なハッシュにする。生の値は保存しない。
pub fn fingerprint(settings: &Settings, value: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(settings.salt.as_bytes());
    hasher.update(b"|");
    hasher.update(value.as_bytes());
    hex::encode(&hasher.finalize()[..16])
}

pub fn now_millis() -> i64 {
    Timestamp::now().as_millisecond()
}

/// 入力された URL を正規化し、短縮してよいか判定する。エラーはユーザー向けの文言。
pub fn check_url(settings: &Settings, raw: &str) -> Result<(String, String), &'static str> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Err("URL を入力してください。");
    }
    if raw.len() > MAX_URL_LENGTH {
        return Err("URL が長すぎます（2048 文字まで）。");
    }
    if raw.chars().any(char::is_whitespace) {
        return Err("URL に空白を含めることはできません。");
    }

    let candidate = if raw.contains("://") { raw.to_owned() } else { format!("https://{raw}") };
    let url = url::Url::parse(&candidate).map_err(|_| "URL の形式が正しくありません。")?;

    if !matches!(url.scheme(), "http" | "https") {
        return Err("http:// または https:// の URL のみ短縮できます。");
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("ユーザー名やパスワードを含む URL は短縮できません。");
    }

    let host = url.host_str().ok_or("URL の形式が正しくありません。")?.to_ascii_lowercase();
    let host = host.trim_end_matches('.').to_owned();

    match url.host() {
        Some(url::Host::Ipv4(ip)) if is_private(IpAddr::V4(ip)) => return Err("この宛先は短縮できません。"),
        Some(url::Host::Ipv6(ip)) if is_private(IpAddr::V6(ip)) => return Err("この宛先は短縮できません。"),
        Some(url::Host::Domain(_)) => {
            if !host.contains('.')
                || host == "localhost"
                || [".localhost", ".local", ".internal", ".lan", ".home.arpa", ".onion"]
                    .iter()
                    .any(|suffix| host.ends_with(suffix))
            {
                return Err("この宛先は短縮できません。");
            }
        }
        _ => {}
    }

    if !settings.own_host.is_empty() && matches_domain(&host, &settings.own_host) {
        return Err("このサービスの URL はそれ以上短縮できません。");
    }
    if settings.blocked_domains.iter().any(|d| matches_domain(&host, d)) {
        return Err("このドメインの URL は短縮できません（他の短縮サービスを含みます）。");
    }

    Ok((url.to_string(), host))
}

fn matches_domain(host: &str, domain: &str) -> bool {
    host == domain || host.ends_with(&format!(".{domain}"))
}

fn is_private(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            ip.is_private()
                || ip.is_loopback()
                || ip.is_link_local()
                || ip.is_unspecified()
                || ip.is_broadcast()
                || ip.is_documentation()
                || ip.octets()[0] == 100 && (ip.octets()[1] & 0b1100_0000) == 64
        }
        IpAddr::V6(ip) => {
            ip.is_loopback()
                || ip.is_unspecified()
                || (ip.segments()[0] & 0xfe00) == 0xfc00
                || (ip.segments()[0] & 0xffc0) == 0xfe80
                || ip.to_ipv4_mapped().is_some_and(|v4| is_private(IpAddr::V4(v4)))
        }
    }
}

/// 作成のレート制限。超えていればユーザー向けの文言を返す。
pub async fn check_rate(settings: &Settings, creator: &str) -> laravel::Result<Option<&'static str>> {
    if rate_limit::attempt("create:global", Limit::per_hour(settings.create_global_per_hour))
        .await?
        .is_err()
    {
        return Ok(Some("現在アクセスが集中しています。しばらくしてからお試しください。"));
    }
    if rate_limit::attempt(&format!("create:min:{creator}"), Limit::per_minute(settings.create_per_minute))
        .await?
        .is_err()
    {
        return Ok(Some("短時間に作成しすぎです。1 分ほど待ってからお試しください。"));
    }
    if rate_limit::attempt(&format!("create:day:{creator}"), Limit::per_day(settings.create_per_day))
        .await?
        .is_err()
    {
        return Ok(Some("本日の作成上限に達しました。明日またお試しください。"));
    }
    Ok(None)
}

/// 同じ訪問者による同じリンクの連打は集計しない（リダイレクトはする）。
pub async fn should_count_click(link_id: i64, visitor: &str) -> laravel::Result<bool> {
    Ok(rate_limit::attempt(&format!("click:{link_id}:{visitor}"), Limit::per_minute(3))
        .await?
        .is_ok())
}

/// Cloudflare Turnstile のトークンを検証する。キー未設定なら常に通す。
pub async fn verify_turnstile(settings: &Settings, token: Option<&str>, ip: &str) -> laravel::Result<bool> {
    let Some(secret) = settings.turnstile_secret.as_deref() else {
        return Ok(true);
    };
    let Some(token) = token.filter(|t| !t.is_empty()) else {
        return Ok(false);
    };

    let response = laravel::http::client::post("https://challenges.cloudflare.com/turnstile/v0/siteverify")
        .form([("secret", secret), ("response", token), ("remoteip", ip)])
        .await;
    let Ok(response) = response else {
        // 検証サービス障害時は通す（可用性優先。レート制限は別途効いている）。
        return Ok(true);
    };
    let body: serde_json::Value = response.json().unwrap_or_default();
    Ok(body.get("success").and_then(serde_json::Value::as_bool).unwrap_or(false))
}

#[cfg(test)]
mod tests {
    use laravel::config::Env;

    use super::*;

    fn settings() -> Settings {
        Settings::from_env(&Env::from_iter([("APP_URL", "https://clk.jp"), ("BLOCKED_DOMAINS", "evil.example")]))
    }

    #[test]
    fn accepts_and_normalizes_urls() {
        let s = settings();
        assert_eq!(
            check_url(&s, "example.com/a?b=1").unwrap(),
            ("https://example.com/a?b=1".to_owned(), "example.com".to_owned())
        );
        assert_eq!(check_url(&s, " https://Example.COM ").unwrap().1, "example.com");
        assert!(check_url(&s, "http://例え.jp/パス").is_ok());
    }

    #[test]
    fn rejects_dangerous_urls() {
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
            "https://clk.jp/abc",
            "https://www.clk.jp/abc",
            "https://bit.ly/x",
            "https://sub.evil.example/",
            "https://exa mple.com/",
        ] {
            assert!(check_url(&s, url).is_err(), "{url} should be rejected");
        }
        assert!(check_url(&s, &format!("https://example.com/{}", "a".repeat(MAX_URL_LENGTH))).is_err());
    }

    #[test]
    fn fingerprints_are_stable_and_salted() {
        let a = settings();
        let b = Settings::from_env(&Env::from_iter([("APP_KEY", "other")]));
        assert_eq!(fingerprint(&a, "1.2.3.4"), fingerprint(&a, "1.2.3.4"));
        assert_ne!(fingerprint(&a, "1.2.3.4"), fingerprint(&a, "1.2.3.5"));
        assert_ne!(fingerprint(&a, "1.2.3.4"), fingerprint(&b, "1.2.3.4"));
        assert_eq!(fingerprint(&a, "x").len(), 32);
    }
}
