//! アプリ固有の設定セクション。`app.discover(..)` で自動登録され、ハンドラでは
//! `Section<Shortener>`、それ以外では `laravel::config().get::<Shortener>()` で読む。

use laravel::config::Section;
use laravel::time::Timestamp;
use laravel::time::tz::TimeZone;

/// よく使われる短縮 URL サービス。短縮の多段化（行き先の隠蔽）を防ぐため常にブロックする。
pub const SHORTENERS: &[&str] = &[
    "bit.ly",
    "t.co",
    "tinyurl.com",
    "goo.gl",
    "ow.ly",
    "is.gd",
    "v.gd",
    "buff.ly",
    "cutt.ly",
    "rebrand.ly",
    "shorturl.at",
    "rb.gy",
    "x.gd",
    "t.ly",
    "s.id",
    "tiny.cc",
    "bl.ink",
    "short.io",
    "bit.do",
    "qr.ae",
    "lnkd.in",
    "dlvr.it",
    "amzn.to",
    "urx.nu",
    "00m.in",
    "shorturl.asia",
    "u0u.jp",
];

#[derive(Debug, Clone, Section)]
pub struct Shortener {
    /// IP 単位：1 分あたりの作成数。
    #[env("CREATE_PER_MINUTE", default = 5)]
    pub create_per_minute: u32,
    /// IP 単位：1 日あたりの作成数。
    #[env("CREATE_PER_DAY", default = 50)]
    pub create_per_day: u32,
    /// サービス全体：1 時間あたりの作成数。
    #[env("CREATE_GLOBAL_PER_HOUR", default = 600)]
    pub create_global_per_hour: u32,
    /// IP 単位：1 分あたりのリクエスト数（転送・解析を含む全体の上限）。
    #[env("REQUESTS_PER_MINUTE", default = 240)]
    pub requests_per_minute: u32,
    /// 追加でブロックするドメイン（サブドメインも対象）。
    #[env("BLOCKED_DOMAINS", separator = ",")]
    pub blocked_domains: Vec<String>,
    /// Cloudflare Turnstile。両方そろうと有効。
    #[env("TURNSTILE_SITE_KEY")]
    pub turnstile_site_key: Option<String>,
    #[env("TURNSTILE_SECRET_KEY")]
    pub turnstile_secret_key: Option<String>,
    /// 不正利用の報告先（フッターに表示）。
    #[env("ABUSE_CONTACT")]
    pub abuse_contact: Option<String>,
    /// 国コードを読むヘッダー（Cloudflare 経由なら `cf-ipcountry`）。
    #[env("COUNTRY_HEADER")]
    pub country_header: Option<String>,
    /// 解析の日付・時間帯の基準。
    #[env("DISPLAY_TIMEZONE", default = "Asia/Tokyo")]
    pub timezone: String,
    /// `X-Forwarded-For` を信じるプロキシ。Fly.io のエッジは私設アドレスから接続してくる。
    #[env(
        "TRUSTED_PROXIES",
        separator = ",",
        default = ["10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16", "fc00::/7", "127.0.0.1", "::1"]
            .map(str::to_owned)
            .to_vec()
    )]
    pub trusted_proxies: Vec<String>,
    /// `APP_URL` のホストに加えて受け付けるホスト。
    #[env("TRUSTED_HOSTS", separator = ",", default = vec!["*.fly.dev".to_owned()])]
    pub trusted_hosts: Vec<String>,
}

fn present(value: &Option<String>) -> Option<&str> {
    value.as_deref().map(str::trim).filter(|v| !v.is_empty())
}

impl Shortener {
    /// 公開 URL（`APP_URL`、末尾のスラッシュなし）。
    pub fn app_url() -> String {
        laravel::config().app.url.trim_end_matches('/').to_owned()
    }

    /// 自ドメイン（例: `clk.jp`）。
    pub fn own_host() -> String {
        Self::host_of(&Self::app_url())
    }

    pub fn host_of(url: &str) -> String {
        url::Url::parse(url)
            .ok()
            .and_then(|u| u.host_str().map(str::to_ascii_lowercase))
            .unwrap_or_default()
    }

    /// 画面に出すサービス名（ホスト名）。
    pub fn display_host() -> String {
        let host = Self::own_host();
        if host.is_empty() {
            Self::app_url()
        } else {
            host
        }
    }

    pub fn short_url(code: &str) -> String {
        format!("{}/{code}", Self::app_url())
    }

    pub fn turnstile(&self) -> Option<(&str, &str)> {
        Some((
            present(&self.turnstile_site_key)?,
            present(&self.turnstile_secret_key)?,
        ))
    }

    pub fn turnstile_site_key(&self) -> Option<String> {
        self.turnstile().map(|(site, _)| site.to_owned())
    }

    pub fn abuse_contact(&self) -> Option<String> {
        present(&self.abuse_contact).map(str::to_owned)
    }

    pub fn country_header(&self) -> Option<&str> {
        present(&self.country_header)
    }

    pub fn blocks(&self, host: &str) -> bool {
        SHORTENERS
            .iter()
            .copied()
            .chain(
                self.blocked_domains
                    .iter()
                    .map(|d| d.trim().trim_start_matches('.')),
            )
            .filter(|d| !d.is_empty())
            .any(|domain| matches_domain(host, &domain.to_ascii_lowercase()))
    }

    pub fn zone(&self) -> TimeZone {
        TimeZone::get(&self.timezone)
            .unwrap_or_else(|_| TimeZone::fixed(laravel::time::tz::offset(9)))
    }

    /// 表示タイムゾーンの、現在の UTC からのずれ（秒）。SQLite の日付関数に渡す。
    pub fn utc_offset_seconds(&self) -> i32 {
        Timestamp::now()
            .to_zoned_datetime(self.zone())
            .offset()
            .seconds()
    }
}

pub fn matches_domain(host: &str, domain: &str) -> bool {
    host == domain || host.ends_with(&format!(".{domain}"))
}
