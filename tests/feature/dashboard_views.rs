use app::models::{Site, User};
use laravel::testing::prelude::*;
use serde_json::{Value, json};

fn view(period: &str) -> Value {
    json!({ "period": period, "comparison": "none", "metric": "pageviews", "interval": "day" })
}

#[laravel::test]
async fn the_dashboard_opens_with_the_last_view(app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    Site::factory().create().await?;
    let user = User::factory().create().await?;
    let other = User::factory().create().await?;
    let url = format!("/sites/{}", site.domain);
    let page = app.get(&url).acting_as(&user).await;
    page.assert_inertia().equals("last_view", json!(null));

    app.put("/account/view")
        .acting_as(&user)
        .json(view("7d"))
        .await
        .assert_no_content();

    let user = User::find_or_fail(user.id).await?;
    for url in [url.as_str(), "/all"] {
        let page = app.get(url).acting_as(&user).await;
        page.assert_inertia().equals("last_view", view("7d"));
    }
    let page = app.get(&url).acting_as(&other).await;
    page.assert_inertia().equals("last_view", json!(null));

    Ok(())
}

#[laravel::test]
async fn the_interval_can_be_empty(app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    let user = User::factory().create().await?;
    let mut view = view("7d");
    view["interval"] = json!("");
    app.put("/account/view")
        .acting_as(&user)
        .json(&view)
        .await
        .assert_no_content();

    let user = User::find_or_fail(user.id).await?;
    let page = app.get(format!("/sites/{}", site.domain)).acting_as(&user).await;
    page.assert_inertia().equals(
        "last_view",
        json!({ "period": "7d", "comparison": "none", "metric": "pageviews" }),
    );

    Ok(())
}

#[laravel::test]
async fn a_guest_has_no_last_view(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    app.put("/account/view").json(view("7d")).await.assert_unauthorized();
    app.put("/account/view")
        .acting_as(&user)
        .json(view("7d&x"))
        .await
        .assert_invalid(&["period"]);
    let user = User::find_or_fail(user.id).await?;
    assert_eq!(user.dashboard_view, None);

    Ok(())
}
