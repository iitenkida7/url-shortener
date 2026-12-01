//! `.env`（本番は fly secrets）から読むアプリ固有の設定。

use laravel::config::Env;
use laravel::time::Timestamp;
use laravel::time::tz::TimeZone;

/// よく使われる短縮 URL サービス。短縮の多段化（行き先の隠蔽）を防ぐためブロックする。
const SHORTENERS: &[&str] = &[
    "bit.ly", "t.co", "tinyurl.com", "goo.gl", "ow.ly", "is.gd", "v.gd", "buff.ly", "cutt.ly", "rebrand.ly",
    "shorturl.at", "rb.gy", "x.gd", "t.ly", "s.id", "tiny.cc", "bl.ink", "short.io", "bit.do", "qr.ae",
    "lnkd.in", "dlvr.it", "amzn.to", "urx.nu", "00m.in", "shorturl.asia", "u0u.jp",
];

pub struct Settings {
    /// 公開 URL（例: https://clk.jp）。短縮 URL の表示に使う。
    pub app_url: String,
    /// 自ドメイン。自分自身への短縮（ループ）を防ぐ。
    pub own_host: String,
    /// IP ハッシュ用のソルト（APP_KEY）。生の IP は保存しない。
    pub salt: String,
    /// クライアント IP を読むヘッダー。Fly.io は `fly-client-ip`。
    pub ip_header: String,
    /// 国コードを読むヘッダー（Cloudflare 経由なら `cf-ipcountry`）。
    pub country_header: Option<String>,
    pub timezone: String,
    pub blocked_domains: Vec<String>,
    pub create_per_minute: u32,
    pub create_per_day: u32,
    pub create_global_per_hour: u32,
    pub turnstile_site_key: Option<String>,
    pub turnstile_secret: Option<String>,
    pub abuse_contact: Option<String>,
}

fn non_empty(env: &Env, key: &str) -> Option<String> {
    env.get::<String>(key).map(|v| v.trim().to_owned()).filter(|v| !v.is_empty())
}

impl Settings {
    pub fn from_env(env: &Env) -> Self {
        let app_url = non_empty(env, "APP_URL")
            .unwrap_or_else(|| "http://127.0.0.1:8000".to_owned())
            .trim_end_matches('/')
            .to_owned();
        let own_host = url::Url::parse(&app_url)
            .ok()
            .and_then(|u| u.host_str().map(str::to_owned))
            .unwrap_or_default();

        let mut blocked_domains: Vec<String> = SHORTENERS.iter().map(|s| (*s).to_owned()).collect();
        if let Some(extra) = non_empty(env, "BLOCKED_DOMAINS") {
            blocked_domains.extend(
                extra
                    .split(',')
                    .map(|d| d.trim().trim_start_matches('.').to_ascii_lowercase())
                    .filter(|d| !d.is_empty()),
            );
        }

        Self {
            app_url,
            own_host,
            salt: non_empty(env, "APP_KEY").unwrap_or_else(|| "local-dev-salt".to_owned()),
            ip_header: non_empty(env, "CLIENT_IP_HEADER").unwrap_or_else(|| "fly-client-ip".to_owned()),
            country_header: non_empty(env, "COUNTRY_HEADER"),
            timezone: non_empty(env, "DISPLAY_TIMEZONE").unwrap_or_else(|| "Asia/Tokyo".to_owned()),
            blocked_domains,
            create_per_minute: env.get::<u32>("CREATE_PER_MINUTE").unwrap_or(5).max(1),
            create_per_day: env.get::<u32>("CREATE_PER_DAY").unwrap_or(50).max(1),
            create_global_per_hour: env.get::<u32>("CREATE_GLOBAL_PER_HOUR").unwrap_or(600).max(1),
            turnstile_site_key: non_empty(env, "TURNSTILE_SITE_KEY"),
            turnstile_secret: non_empty(env, "TURNSTILE_SECRET_KEY"),
            abuse_contact: non_empty(env, "ABUSE_CONTACT"),
        }
    }

    pub fn zone(&self) -> TimeZone {
        TimeZone::get(&self.timezone).unwrap_or_else(|_| TimeZone::fixed(laravel::time::tz::offset(9)))
    }

    /// 表示用タイムゾーンの、現在の UTC からのずれ（秒）。SQLite の日付関数に渡す。
    pub fn utc_offset_seconds(&self) -> i32 {
        Timestamp::now().to_zoned_datetime(self.zone()).offset().seconds()
    }

    pub fn short_url(&self, code: &str) -> String {
        format!("{}/{code}", self.app_url)
    }

    pub fn display_host(&self) -> String {
        if self.own_host.is_empty() { self.app_url.clone() } else { self.own_host.clone() }
    }
}
