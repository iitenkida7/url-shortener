//! 運用コマンドのテスト。

use app::models::Link;
use laravel::Application;
use laravel::model::create;
use laravel::testing::{MakesConsoleRequests, MakesHttpRequests};

async fn link(code: &str, host: &str, creator: &str) -> laravel::Result<Link> {
    let url = format!("https://{host}/");
    create!(Link {
        code: code,
        url: url,
        host: host,
        creator: creator
    })
    .await
}

async fn active(code: &str) -> laravel::Result<bool> {
    Ok(Link::find_by_code(code).await?.unwrap().is_active)
}

#[laravel::test]
async fn block_and_unblock_a_link(app: Application) -> laravel::Result<()> {
    link("aaa111", "example.com", "x").await?;

    app.command("links:block aaa111")
        .await
        .assert_successful()
        .assert_error_output_contains("Disabled 1 link(s).");
    assert!(!active("aaa111").await?);
    app.get("/aaa111").await.assert_status(410);

    app.command("links:unblock aaa111")
        .await
        .assert_successful();
    assert!(active("aaa111").await?);
    app.get("/aaa111").await.assert_status(302);

    app.command("links:block missing").await.assert_failed();
    Ok(())
}

#[laravel::test]
async fn block_every_link_of_a_creator_or_host(app: Application) -> laravel::Result<()> {
    link("spam01", "spam.example", "spammer").await?;
    link("spam02", "other.example", "spammer").await?;
    link("good01", "spam.example", "someone").await?;
    link("good02", "fine.example", "someone").await?;

    app.command("links:block spam01 --creator")
        .await
        .assert_successful();
    assert!(!active("spam01").await? && !active("spam02").await?);
    assert!(active("good01").await? && active("good02").await?);

    app.command("links:block spam.example --host")
        .await
        .assert_successful()
        .assert_error_output_contains("Disabled 1 link(s).");
    assert!(!active("good01").await?);
    assert!(active("good02").await?);
    Ok(())
}

#[laravel::test]
async fn list_recent_links(app: Application) -> laravel::Result<()> {
    link("list01", "example.com", "x").await?;
    app.command("links:recent --limit 5")
        .await
        .assert_successful()
        .assert_output_contains("list01");
    Ok(())
}
