use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("clicks", |table| {
            table.id();
            table.foreign_id("link_id").constrained().cascade_on_delete();
            // 生の IP は保存しない。日替わりソルト付きハッシュでユニーク数だけ数える。
            table.string("visitor").length(64);
            table.string("referrer").length(255).nullable();
            table.string("browser").length(32);
            table.string("os").length(32);
            table.string("device").length(16);
            table.string("language").length(16).nullable();
            table.string("country").length(8).nullable();
            table.boolean("is_bot").default(false);
            table.timestamps();
            table.index(["link_id", "created_at"]);
        })
        .await
}
