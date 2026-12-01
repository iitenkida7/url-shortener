use laravel::db::AnyTransaction;

/// クリックのデバイス名などを、表示言語に依存しないキーで保存するように変えた。
/// 以前に日本語で保存した値をキーに置き換える。
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    for sql in [
        "UPDATE clicks SET device = 'mobile' WHERE device = 'スマホ'",
        "UPDATE clicks SET device = 'desktop' WHERE device = 'PC'",
        "UPDATE clicks SET device = 'tablet' WHERE device = 'タブレット'",
        "UPDATE clicks SET browser = 'Other' WHERE browser = 'その他'",
        "UPDATE clicks SET os = 'Other' WHERE os = 'その他'",
    ] {
        tx.query(sql).statement().await?;
    }
    Ok(())
}
