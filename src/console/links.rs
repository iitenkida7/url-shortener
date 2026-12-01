use laravel::console::{Console, command};
use laravel::model::update;

use crate::models::Link;

/// 短縮リンクを停止する（悪用されたリンクへの対応）。
#[command("links:block")]
async fn block(
    /// 短縮コード（--host のときは宛先ドメイン）。
    target: String,
    /// 同じ作成者（IP ハッシュ）のリンクをすべて停止する。
    #[arg(long)]
    creator: bool,
    /// 宛先ドメインのリンクをすべて停止する。
    #[arg(long)]
    host: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    let query = if host {
        Link::query().filter(Link::host.eq(target.trim().to_ascii_lowercase()))
    } else {
        let Some(link) = Link::find_by_code(&target).await? else {
            console.error(format!("`{target}` は見つかりません。"));
            return Ok(1);
        };
        if creator {
            Link::query().filter(Link::creator.eq(link.creator))
        } else {
            Link::query().filter(Link::id.eq(link.id))
        }
    };

    let count = query
        .clone()
        .filter(Link::is_active.eq(true))
        .count()
        .await?;
    update!(query { is_active: false }).await?;
    console.success(format!("{count} 件のリンクを停止しました。"));
    Ok(0)
}

/// 停止したリンクを元に戻す。
#[command("links:unblock")]
async fn unblock(
    /// 短縮コード。
    code: String,
    console: &mut Console,
) -> laravel::Result<u8> {
    let Some(mut link) = Link::find_by_code(&code).await? else {
        console.error(format!("`{code}` は見つかりません。"));
        return Ok(1);
    };
    update!(link { is_active: true }).await?;
    console.success(format!("/{code} を再開しました。"));
    Ok(0)
}

/// 最近作られたリンクを一覧表示する（巡回・監視用）。
#[command("links:recent")]
async fn recent(
    /// 表示件数。
    #[arg(long, default_value_t = 30)]
    limit: u64,
    console: &mut Console,
) -> laravel::Result<()> {
    let links: Vec<Link> = Link::query().latest(Link::id).limit(limit).get().await?;
    console.table(
        ["code", "状態", "clicks", "作成者", "作成日時", "URL"],
        links.into_iter().map(|link| {
            [
                link.code,
                if link.is_active {
                    "有効".to_owned()
                } else {
                    "停止".to_owned()
                },
                link.clicks.to_string(),
                link.creator.chars().take(8).collect(),
                link.created_at.to_string(),
                link.url.chars().take(80).collect(),
            ]
        }),
    );
    Ok(())
}
