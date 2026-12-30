use app::models::User;
use app::models::user::Role;
use app::updates;
use laravel::http::client;
use laravel::testing::prelude::*;
use serde_json::json;

#[laravel::test]
async fn an_administrator_sees_a_newer_version(app: Application) -> laravel::Result<()> {
    let admin = User::factory().create().await?;
    let viewer = User::factory().role(Role::Viewer).create().await?;
    let http = client::fake().with(
        "*api.github.com*",
        client::response().json(json!({ "tag_name": "v99.1.0" })),
    );

    // The test server has UPDATE_CHECK=false.
    updates::run_due().await?;
    http.assert_sent_count(0);
    updates::check().await?;

    let page = app.get("/").acting_as(&admin).await;
    page.assert_inertia()
        .equals("version", updates::VERSION)
        .equals("update", "99.1.0");
    let page = app.get("/").acting_as(&viewer).await;
    page.assert_inertia()
        .equals("version", updates::VERSION)
        .equals("update", json!(null));

    Ok(())
}

#[laravel::test]
async fn a_guest_does_not_see_the_version(app: Application) -> laravel::Result<()> {
    User::factory().create().await?;
    let page = app.get("/login").await;
    page.assert_inertia().equals("version", json!(null));

    Ok(())
}

#[laravel::test]
async fn the_same_version_is_not_an_update(_app: Application) -> laravel::Result<()> {
    let tag = format!("v{}", updates::VERSION);
    let _http = client::fake().with("*", client::response().json(json!({ "tag_name": tag })));
    updates::check().await?;
    assert_eq!(updates::newer().await?, None);

    Ok(())
}

#[laravel::test]
async fn an_error_of_github_is_not_a_version(_app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("*", 403);
    assert!(updates::check().await.is_err());
    assert_eq!(updates::newer().await?, None);

    Ok(())
}
