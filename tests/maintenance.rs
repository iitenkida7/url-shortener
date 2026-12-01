use app::models::{Click, Link};
use app::support::maintenance::prune_bot_clicks;
use laravel::Application;
use laravel::model::create;
use laravel::time::{SignedDuration, Timestamp};

async fn click(link: &Link, is_bot: bool) -> laravel::Result<Click> {
    create!(Click {
        link: link,
        visitor: "v",
        browser: "Chrome",
        os: "Windows",
        device: "PC",
        is_bot: is_bot,
    })
    .await
}

#[laravel::test]
async fn old_bot_clicks_are_pruned_but_human_clicks_are_kept(
    app: Application,
) -> laravel::Result<()> {
    let link = create!(Link {
        code: "prune1",
        url: "https://example.com/",
        host: "example.com",
        creator: "x"
    })
    .await?;

    let now = Timestamp::now();
    app.travel_to(
        now.checked_sub(SignedDuration::from_hours(24 * 30))
            .unwrap(),
    );
    click(&link, true).await?;
    click(&link, false).await?;
    app.travel_to(now);
    click(&link, true).await?;

    assert_eq!(prune_bot_clicks().await?, 1);
    let left: Vec<Click> = Click::query().get().await?;
    assert_eq!(left.len(), 2);
    assert_eq!(
        left.iter().filter(|c| c.is_bot).count(),
        1,
        "recent bot clicks stay"
    );
    Ok(())
}

#[laravel::test]
async fn abandoned_empty_rooms_are_pruned(app: Application) -> laravel::Result<()> {
    use app::models::{KIND_ROOM, Room};
    use laravel::testing::MakesHttpRequests;

    let browser = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) Mobile Safari/604.1";
    let now = Timestamp::now();
    app.travel_to(
        now.checked_sub(SignedDuration::from_hours(24 * 10))
            .unwrap(),
    );
    app.get("/old-empty")
        .header("user-agent", browser)
        .await
        .assert_ok();
    app.travel_to(now);
    app.get("/new-empty")
        .header("user-agent", browser)
        .await
        .assert_ok();

    assert_eq!(app::support::maintenance::prune_empty_rooms().await?, 1);
    assert!(Link::find_by_code("old-empty").await?.is_none());
    assert!(
        Link::find_by_code("new-empty")
            .await?
            .is_some_and(|l| l.kind == KIND_ROOM)
    );
    assert_eq!(Room::query().count().await?, 1);
    Ok(())
}
