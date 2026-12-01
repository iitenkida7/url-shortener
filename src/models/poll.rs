use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;

use super::Room;

#[model]
pub struct PollOption {
    pub id: i64,
    pub room_id: i64,
    pub label: String,
    pub position: i64,
    #[default]
    pub votes: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    #[belongs_to]
    pub room: BelongsTo<Room>,
}

/// 1 人（訪問者トークン）1 票。
#[model]
pub struct PollVote {
    pub id: i64,
    pub room_id: i64,
    pub poll_option_id: i64,
    #[serde(skip)]
    pub voter: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct Report {
    pub id: i64,
    pub link_id: i64,
    pub reporter: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
