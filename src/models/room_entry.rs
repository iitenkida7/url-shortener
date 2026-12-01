use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;

use super::Room;

/// 訪問者が部屋に残したもの（寄せ書きの 1 行、投票、回答など）。意味はプラグインが決める。
#[model]
pub struct RoomEntry {
    pub id: i64,
    pub room_id: i64,
    #[serde(skip)]
    pub author: String,
    pub name: Option<String>,
    pub body: Option<String>,
    pub value: Option<i64>,
    pub sticker: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    #[belongs_to]
    pub room: BelongsTo<Room>,
}
