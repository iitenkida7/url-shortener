//! 定期メンテナンス。サーバー内の tick として動く（単一インスタンス前提）。

use laravel::time::{SignedDuration, Timestamp};

use crate::models::{CLAIM_HOURS, Click, EMPTY, Link, Room};

/// bot のクリック記録を残す日数。人のクリックは解析に使うので消さない。
pub const BOT_CLICK_RETENTION_DAYS: i64 = 14;

/// 古い bot のクリック記録を消す。消した件数を返す。
pub async fn prune_bot_clicks() -> laravel::Result<u64> {
    let cutoff = laravel::now()
        .timestamp()
        .checked_sub(SignedDuration::from_hours(24 * BOT_CLICK_RETENTION_DAYS))
        .unwrap_or(Timestamp::UNIX_EPOCH);
    Click::query()
        .filter(Click::is_bot.eq(true) & Click::created_at.lt(cutoff))
        .delete()
        .await
}

/// 誰も何も置かないまま放置された空き部屋を残す日数（確保期限の後）。
pub const EMPTY_ROOM_RETENTION_DAYS: i64 = 7;

/// 放置された空き部屋（とそのリンク・アクセスログ）を消す。消した件数を返す。
pub async fn prune_empty_rooms() -> laravel::Result<u64> {
    let cutoff = laravel::now()
        .timestamp()
        .checked_sub(SignedDuration::from_hours(
            CLAIM_HOURS + 24 * EMPTY_ROOM_RETENTION_DAYS,
        ))
        .unwrap_or(Timestamp::UNIX_EPOCH);
    let rooms: Vec<Room> = Room::query()
        .filter(Room::plugin.eq(EMPTY) & Room::claimed_at.lt(cutoff))
        .limit(500)
        .get()
        .await?;
    let mut deleted = 0;
    for room in rooms {
        deleted += Link::query()
            .filter(Link::id.eq(room.link_id))
            .delete()
            .await?;
    }
    Ok(deleted)
}
