use app::favicon;
use app::models::{Site, User};
use laravel::http::client;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;

const PAGE: &str = r#"<head><link rel="icon" href="/img/icon.gif"></head>"#;

#[laravel::test]
async fn a_site_shows_its_own_icon(app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    let user = User::factory().create().await?;
    let url = format!("/sites/{}/icon", site.domain);
    let http = client::fake()
        .with("*/img/icon.gif", client::response().body("GIF89a icon"))
        .with("*", client::response().body(PAGE));

    app.get(&url).acting_as(&user).await.assert_no_content();
    favicon::run_due().await?;
    app.get(&url)
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_header("content-type", "image/gif")
        .assert_header("x-content-type-options", "nosniff")
        .assert_header_contains("content-security-policy", "sandbox")
        .assert_see("GIF89a icon");
    app.get(&url).await.assert_not_found();

    // The server asks again after one week.
    favicon::run_due().await?;
    http.assert_sent_count(2);
    app.travel(8.days());
    favicon::run_due().await?;
    http.assert_sent_count(4);

    Ok(())
}

#[laravel::test]
async fn a_site_that_does_not_answer_keeps_its_icon(app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    let http = client::fake().with("*", client::response().body("GIF89a icon"));
    favicon::run_due().await?;
    drop(http);

    let _http = client::fake().with("*", 503);
    app.travel(8.days());
    favicon::run_due().await?;
    assert!(favicon::of(site.id).await?.is_some());

    Ok(())
}

#[laravel::test]
async fn an_empty_file_is_not_an_icon(_app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    let http = client::fake().with("*", client::response().body(""));
    favicon::run_due().await?;
    assert!(favicon::of(site.id).await?.is_none());

    // The next try is after one day, and not at each tick.
    favicon::run_due().await?;
    http.assert_sent_count(2);

    Ok(())
}
