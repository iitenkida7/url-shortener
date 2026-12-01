use laravel::db::AnyTransaction;

/// 部屋：`clk.jp/好きな言葉` を最初に開いた人が持ち主になり、URL・手紙・寄せ書き・投票を置ける。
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
            // empty / url / text / guestbook / poll
            table.string("type").length(16).default("empty");
            // 持ち主の訪問者トークンのハッシュ。
            table.string("owner").length(64);
            table.timestamp("claimed_at");
            table.string("title").length(120).nullable();
            table.text("body").nullable();
            table.string("stickers").length(64).nullable();
            // 開け方：タイムカプセル（開封日時）、一度きり、合言葉（ハッシュ）とヒント。
            table.timestamp("opens_at").nullable();
            table.boolean("once").default(false);
            table.timestamp("opened_at").nullable();
            table.string("opener").length(64).nullable();
            table.string("secret").length(64).nullable();
            table.string("hint").length(140).nullable();
            // 置いた（鍵をかけた）日時と、寄せ書き・投票を締め切った日時。
            table.timestamp("locked_at").nullable();
            table.timestamp("closed_at").nullable();
            table.timestamps();
            table.unique(["link_id"]);
        })
        .await?;

    tx.schema()
        .create("room_entries", |table| {
            table.id();
            table.foreign_id("room_id").constrained().cascade_on_delete();
            table.string("author").length(64);
            table.string("name").length(40).nullable();
            table.text("body");
            table.string("sticker").length(16).nullable();
            table.timestamps();
            table.unique(["room_id", "author"]);
        })
        .await?;

    tx.schema()
        .create("poll_options", |table| {
            table.id();
            table.foreign_id("room_id").constrained().cascade_on_delete();
            table.string("label").length(80);
            table.integer("position");
            table.integer("votes").default(0);
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("poll_votes", |table| {
            table.id();
            table.foreign_id("room_id").constrained().cascade_on_delete();
            table.foreign_id("poll_option_id").constrained().cascade_on_delete();
            table.string("voter").length(64);
            table.timestamps();
            table.unique(["room_id", "voter"]);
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
