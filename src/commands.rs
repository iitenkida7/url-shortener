//! 運用コマンド。本番では `fly ssh console -C "/app/clk links:block abc123"` のように使う。

use laravel::console::Console;
use laravel::model::update;

use crate::models::Link;

/// 短縮リンクを無効化する（悪用されたリンクの停止）。
#[derive(clap::Parser)]
#[command(name = "links:block")]
pub struct Block {
    /// 短縮コード（--host のときはドメイン）。
    target: String,
    /// 同じ作成者（IP ハッシュ）のリンクをすべて無効化する。
    #[arg(long)]
    creator: bool,
    /// 指定ドメイン宛てのリンクをすべて無効化する。
    #[arg(long)]
    host: bool,
}

#[laravel::console::command]
impl Block {
    async fn handle(self, console: &mut Console) -> laravel::Result<u8> {
        let count = if self.host {
            let host = self.target.trim().to_ascii_lowercase();
            let links: Vec<Link> = Link::query().filter(Link::host.eq(host.clone())).get().await?;
            update!(Link::query().filter(Link::host.eq(host)) { is_active: false }).await?;
            links.len()
        } else {
            let Some(link) = Link::find_by_code(&self.target).await? else {
                console.error(format!("`{}` は見つかりません。", self.target));
                return Ok(1);
            };
            if self.creator {
                let links: Vec<Link> = Link::query().filter(Link::creator.eq(link.creator.clone())).get().await?;
                update!(Link::query().filter(Link::creator.eq(link.creator.clone())) { is_active: false }).await?;
                links.len()
            } else {
                let mut link = link;
                update!(link { is_active: false }).await?;
                1
            }
        };
        console.info(format!("{count} 件のリンクを無効化しました。"));
        Ok(0)
    }
}

/// 無効化した短縮リンクを元に戻す。
#[derive(clap::Parser)]
#[command(name = "links:unblock")]
pub struct Unblock {
    /// 短縮コード。
    code: String,
}

#[laravel::console::command]
impl Unblock {
    async fn handle(self, console: &mut Console) -> laravel::Result<u8> {
        let Some(mut link) = Link::find_by_code(&self.code).await? else {
            console.error(format!("`{}` は見つかりません。", self.code));
            return Ok(1);
        };
        update!(link { is_active: true }).await?;
        console.info(format!("/{} を有効にしました。", self.code));
        Ok(0)
    }
}

/// 最近作成されたリンクを一覧表示する（巡回・監視用）。
#[derive(clap::Parser)]
#[command(name = "links:recent")]
pub struct Recent {
    /// 表示件数。
    #[arg(long, default_value_t = 30)]
    limit: u64,
}

#[laravel::console::command]
impl Recent {
    async fn handle(self, console: &mut Console) -> laravel::Result<()> {
        let links: Vec<Link> = Link::query().latest(Link::id).limit(self.limit).get().await?;
        let rows = links
            .into_iter()
            .map(|l| {
                [
                    l.code,
                    if l.is_active { "有効".into() } else { "停止".into() },
                    l.clicks.to_string(),
                    l.creator.chars().take(8).collect(),
                    l.created_at.to_string(),
                    l.url.chars().take(80).collect(),
                ]
            })
            .collect::<Vec<[String; 6]>>();
        console.table(["code", "状態", "clicks", "作成者", "作成日時", "URL"], rows);
        Ok(())
    }
}
