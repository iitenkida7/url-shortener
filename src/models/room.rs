use laravel::model::{BelongsTo, HasMany, model};
use laravel::time::{SignedDuration, Timestamp};

use super::{Link, RoomEntry};

/// 空き部屋。
pub const EMPTY: &str = "empty";

/// 空き部屋の持ち主が何も置かないまま、この時間が過ぎたら次に開いた人のものになる。
pub const CLAIM_HOURS: i64 = 24;

#[model]
pub struct Room {
    pub id: i64,
    pub link_id: i64,
    #[default]
    pub plugin: String,
    #[serde(skip)]
    pub owner: String,
    pub claimed_at: Timestamp,
    pub data: Option<String>,
    pub stickers: Option<String>,
    pub opens_at: Option<Timestamp>,
    /// 旧「一度きり」。今は `open_limit` を使う（移行済み）。
    #[default]
    pub once: bool,
    pub opened_at: Option<Timestamp>,
    #[serde(skip)]
    pub opener: Option<String>,
    /// 先着 N 人だけが見られる（空なら誰でも）。
    pub open_limit: Option<i64>,
    #[serde(skip)]
    pub secret: Option<String>,
    pub hint: Option<String>,
    pub locked_at: Option<Timestamp>,
    pub closed_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    #[belongs_to]
    pub link: BelongsTo<Link>,
    #[has_many]
    pub entries: HasMany<RoomEntry>,
}

impl Room {
    pub async fn for_link(link: &Link) -> laravel::Result<Option<Room>> {
        Room::query()
            .filter(Room::link_id.eq(link.id))
            .first()
            .await
    }

    pub fn is_empty(&self) -> bool {
        self.plugin == EMPTY
    }

    /// 空き部屋で、持ち主の確保期限が切れている。
    pub fn claim_expired(&self) -> bool {
        self.is_empty()
            && self.claimed_at
                < laravel::now()
                    .timestamp()
                    .checked_sub(SignedDuration::from_hours(CLAIM_HOURS))
                    .unwrap_or(Timestamp::UNIX_EPOCH)
    }

    pub fn data_json(&self) -> serde_json::Value {
        self.data
            .as_deref()
            .and_then(|d| serde_json::from_str(d).ok())
            .unwrap_or(serde_json::Value::Null)
    }

    pub fn sticker_list(&self) -> Vec<String> {
        self.stickers
            .as_deref()
            .unwrap_or_default()
            .split(' ')
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect()
    }
}
