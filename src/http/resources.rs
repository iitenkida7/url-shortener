//! ビューに渡す形。モデルをそのまま渡さず、表示に要る値だけを出す。

use laravel::time::Timestamp;
use serde::Serialize;

use crate::models::Link;

#[derive(Serialize)]
pub struct LinkResource {
    pub code: String,
    pub url: String,
    pub host: String,
    pub short_url: String,
    pub stats_url: String,
    pub clicks: i64,
    pub created_at: Timestamp,
}

impl From<Link> for LinkResource {
    fn from(link: Link) -> Self {
        Self {
            short_url: link.short_url(),
            stats_url: link.stats_url(),
            code: link.code,
            url: link.url,
            host: link.host,
            clicks: link.clicks,
            created_at: link.created_at,
        }
    }
}
