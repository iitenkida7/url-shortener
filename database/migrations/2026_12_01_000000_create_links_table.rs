use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("links", |table| {
            table.id();
            table.string("code").length(32).unique();
            table.text("url");
            table.string("host").length(255);
            // 作成者の IP ハッシュ（乱用時の一括無効化用）。
            table.string("creator").length(64);
            table.integer("clicks").default(0);
            table.boolean("is_active").default(true);
            table.timestamps();
            table.index(["creator", "created_at"]);
            table.index(["host"]);
        })
        .await
}
