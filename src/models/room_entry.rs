use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;

use super::Room;

/// 寄せ書きの 1 行。1 人（訪問者トークン）1 行まで。
#[model]
pub struct RoomEntry {
    pub id: i64,
    pub room_id: i64,
    #[serde(skip)]
    pub author: String,
    pub name: Option<String>,
    pub body: String,
    pub sticker: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    #[belongs_to]
    pub room: BelongsTo<Room>,
}
