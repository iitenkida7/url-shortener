use laravel::model::model;
use laravel::time::Timestamp;
use rand::Rng;

use crate::config::Shortener;

/// 紛らわしい文字（0/O, 1/l/I）を除いた 57 文字。
const CODE_CHARS: &[u8] = b"abcdefghijkmnopqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789";

/// ルートと衝突する、または紛らわしいコード。
const RESERVED: &[&str] = &[
    "shorten",
    "up",
    "favicon.ico",
    "robots.txt",
    "about",
    "terms",
    "privacy",
    "api",
    "admin",
];

pub const KIND_REDIRECT: &str = "redirect";
pub const KIND_ROOM: &str = "room";

#[model]
pub struct Link {
    pub id: i64,
    pub code: String,
    pub url: String,
    pub host: String,
    /// 作成者の IP ハッシュ。乱用時にまとめて停止するためだけに使う。
    #[serde(skip)]
    pub creator: String,
    #[default]
    pub clicks: i64,
    #[default]
    pub is_active: bool,
    /// `redirect`（ランダムな短縮 URL）または `room`（部屋）。
    #[default]
    pub kind: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Link {
    pub async fn find_by_code(code: &str) -> laravel::Result<Option<Link>> {
        Link::query().filter(Link::code.eq(code)).first().await
    }

    /// 未使用のランダムなコード。衝突が続くと少しずつ長くする。
    pub async fn generate_code() -> laravel::Result<String> {
        for length in [6, 6, 6, 7, 7, 8] {
            let code: String = {
                let mut rng = rand::thread_rng();
                (0..length)
                    .map(|_| CODE_CHARS[rng.gen_range(0..CODE_CHARS.len())] as char)
                    .collect()
            };
            if !RESERVED.contains(&code.to_ascii_lowercase().as_str())
                && Self::find_by_code(&code).await?.is_none()
            {
                return Ok(code);
            }
        }
        Err(laravel::abort(503))
    }

    pub fn is_room(&self) -> bool {
        self.kind == KIND_ROOM
    }

    pub fn short_url(&self) -> String {
        Shortener::short_url(&self.code)
    }

    pub fn stats_url(&self) -> String {
        format!("{}+", self.short_url())
    }
}
