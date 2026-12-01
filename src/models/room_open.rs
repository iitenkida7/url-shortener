use laravel::model::model;
use laravel::time::Timestamp;

/// 先着 N 人の部屋を開けた人。1 人（訪問者トークン）1 行。
#[model]
pub struct RoomOpen {
    pub id: i64,
    pub room_id: i64,
    #[serde(skip)]
    pub visitor: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
