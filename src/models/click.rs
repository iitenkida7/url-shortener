use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;

use super::Link;

#[model]
pub struct Click {
    pub id: i64,
    pub link_id: i64,
    /// 訪問者（IP + User-Agent）のハッシュ。ユニーク数の計算にだけ使う。
    pub visitor: String,
    pub referrer: Option<String>,
    pub browser: String,
    pub os: String,
    pub device: String,
    pub language: Option<String>,
    pub country: Option<String>,
    pub is_bot: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    #[belongs_to]
    pub link: BelongsTo<Link>,
}
