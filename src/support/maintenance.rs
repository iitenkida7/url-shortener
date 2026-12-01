//! 定期メンテナンス。サーバー内の tick として動く（単一インスタンス前提）。

use laravel::time::{SignedDuration, Timestamp};

use crate::models::Click;

/// bot のクリック記録を残す日数。人のクリックは解析に使うので消さない。
pub const BOT_CLICK_RETENTION_DAYS: i64 = 14;

/// 古い bot のクリック記録を消す。消した件数を返す。
pub async fn prune_bot_clicks() -> laravel::Result<u64> {
    let cutoff = Timestamp::now()
        .checked_sub(SignedDuration::from_hours(24 * BOT_CLICK_RETENTION_DAYS))
        .unwrap_or(Timestamp::UNIX_EPOCH);
    Click::query()
        .filter(Click::is_bot.eq(true) & Click::created_at.lt(cutoff))
        .delete()
        .await
}
