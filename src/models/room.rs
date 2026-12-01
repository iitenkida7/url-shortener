use laravel::model::{BelongsTo, HasMany, model};
use laravel::time::Timestamp;

use super::{Link, PollOption, RoomEntry};

pub const TYPE_EMPTY: &str = "empty";
pub const TYPE_URL: &str = "url";
pub const TYPE_TEXT: &str = "text";
pub const TYPE_GUESTBOOK: &str = "guestbook";
pub const TYPE_POLL: &str = "poll";

/// 空き部屋の持ち主が何も置かないまま、この時間が過ぎたら次に開いた人のものになる。
pub const CLAIM_HOURS: i64 = 24;

#[model]
pub struct Room {
    pub id: i64,
    pub link_id: i64,
    #[default]
    pub r#type: String,
    #[serde(skip)]
    pub owner: String,
    pub claimed_at: Timestamp,
    pub title: Option<String>,
    pub body: Option<String>,
    pub stickers: Option<String>,
    pub opens_at: Option<Timestamp>,
    #[default]
    pub once: bool,
    pub opened_at: Option<Timestamp>,
    #[serde(skip)]
    pub opener: Option<String>,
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
    #[has_many]
    pub options: HasMany<PollOption>,
}

impl Room {
    pub async fn for_link(link: &Link) -> laravel::Result<Option<Room>> {
        Room::query()
            .filter(Room::link_id.eq(link.id))
            .first()
            .await
    }

    pub fn is_empty(&self) -> bool {
        self.r#type == TYPE_EMPTY
    }

    /// 空き部屋で、持ち主の確保期限が切れている。
    pub fn claim_expired(&self) -> bool {
        self.is_empty()
            && self.claimed_at
                < Timestamp::now()
                    .checked_sub(laravel::time::SignedDuration::from_hours(CLAIM_HOURS))
                    .unwrap_or(Timestamp::UNIX_EPOCH)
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
