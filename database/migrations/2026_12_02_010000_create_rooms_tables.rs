use laravel::db::AnyTransaction;

/// 部屋：`clk.jp/好きな言葉` を最初に開いた人が持ち主になり、プラグイン（URL・手紙・音声・
/// 寄せ書き・投票…）を 1 つ置ける。プラグイン固有の設定は `data`（JSON）、訪問者の書き込み・
/// 投票・回答はすべて `room_entries` に入るので、プラグインを足してもスキーマは変わらない。
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // links.kind: `redirect`（ランダムな短縮 URL）または `room`（部屋）。
    tx.schema()
        .alter("links", |table| {
            table.string("kind").length(16).default("redirect");
        })
        .await?;

    tx.schema()
        .create("rooms", |table| {
            table.id();
            table.foreign_id("link_id").constrained().cascade_on_delete();
            // 置いたプラグイン。`empty` は空き部屋。
            table.string("plugin").length(24).default("empty");
            // 持ち主の訪問者トークンのハッシュ。
            table.string("owner").length(64);
            table.timestamp("claimed_at");
            table.text("data").nullable();
            table.string("stickers").length(64).nullable();
            // 開け方：タイムカプセル（開封日時）、一度きり、合言葉（ハッシュ）とヒント。
            table.timestamp("opens_at").nullable();
            table.boolean("once").default(false);
            table.timestamp("opened_at").nullable();
            table.string("opener").length(64).nullable();
            table.string("secret").length(64).nullable();
            table.string("hint").length(140).nullable();
            // 置いた（鍵をかけた）日時と、書き込みを締め切った日時。
            table.timestamp("locked_at").nullable();
            table.timestamp("closed_at").nullable();
            table.timestamps();
            table.unique(["link_id"]);
            table.index(["plugin", "claimed_at"]);
        })
        .await?;

    tx.schema()
        .create("room_entries", |table| {
            table.id();
            table.foreign_id("room_id").constrained().cascade_on_delete();
            // 書いた人の訪問者トークンのハッシュ。
            table.string("author").length(64);
            table.string("name").length(40).nullable();
            table.text("body").nullable();
            table.integer("value").nullable();
            table.string("sticker").length(16).nullable();
            table.timestamps();
            table.index(["room_id", "author"]);
            table.index(["room_id", "value"]);
        })
        .await?;

    tx.schema()
        .create("reports", |table| {
            table.id();
            table.foreign_id("link_id").constrained().cascade_on_delete();
            table.string("reporter").length(64);
            table.timestamps();
            table.unique(["link_id", "reporter"]);
        })
        .await
}
