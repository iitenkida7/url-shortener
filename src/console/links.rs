use laravel::console::{Console, command};
use laravel::model::update;

use crate::models::Link;

/// Disable a short link (for abuse).
#[command("links:block")]
async fn block(
    /// The short code (or the destination domain with --host).
    target: String,
    /// Disable every link made by the same creator (IP hash).
    #[arg(long)]
    creator: bool,
    /// Disable every link to the destination domain.
    #[arg(long)]
    host: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    let query = if host {
        Link::query().filter(Link::host.eq(target.trim().to_ascii_lowercase()))
    } else {
        let Some(link) = Link::find_by_code(&target).await? else {
            console.error(format!("`{target}` was not found."));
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
    console.success(format!("Disabled {count} link(s)."));
    Ok(0)
}

/// Re-enable a disabled short link.
#[command("links:unblock")]
async fn unblock(
    /// The short code.
    code: String,
    console: &mut Console,
) -> laravel::Result<u8> {
    let Some(mut link) = Link::find_by_code(&code).await? else {
        console.error(format!("`{code}` was not found."));
        return Ok(1);
    };
    update!(link { is_active: true }).await?;
    console.success(format!("Re-enabled /{code}."));
    Ok(0)
}

/// List recently created links (for moderation).
#[command("links:recent")]
async fn recent(
    /// How many links to show.
    #[arg(long, default_value_t = 30)]
    limit: u64,
    console: &mut Console,
) -> laravel::Result<()> {
    let links: Vec<Link> = Link::query().latest(Link::id).limit(limit).get().await?;
    console.table(
        ["code", "status", "clicks", "creator", "created at", "URL"],
        links.into_iter().map(|link| {
            [
                link.code,
                if link.is_active {
                    "active".to_owned()
                } else {
                    "disabled".to_owned()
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
