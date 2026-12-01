use laravel::db::AnyTransaction;

/// 「一度きり」を「先着 N 人」に広げる。`rooms.open_limit` が N（空なら誰でも見られる）、
/// 開けた人は `room_opens` に 1 人 1 行で残る。
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("rooms", |table| {
            table.integer("open_limit").nullable();
        })
        .await?;

    tx.schema()
        .create("room_opens", |table| {
            table.id();
            table.foreign_id("room_id").constrained().cascade_on_delete();
            // 開けた人の訪問者トークンのハッシュ。
            table.string("visitor").length(64);
            table.timestamps();
            table.unique(["room_id", "visitor"]);
        })
        .await?;

    // これまでの「一度きり」は「先着 1 人」。開けた人も移す。
    for sql in [
        "UPDATE rooms SET open_limit = 1 WHERE once = 1",
        "INSERT INTO room_opens (room_id, visitor, created_at, updated_at) \
         SELECT id, opener, opened_at, opened_at FROM rooms WHERE opener IS NOT NULL AND opened_at IS NOT NULL",
    ] {
        tx.query(sql).statement().await?;
    }
    Ok(())
}
