use app::ingest::rejected;
use app::models::user::Role;
use app::models::{Site, User};
use app::retention;
use laravel::db;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use serde_json::json;

use crate::CHROME;

const BOT: &str = "Mozilla/5.0 (compatible; Googlebot/2.1; +http://www.google.com/bot.html)";

async fn send(app: &Application, agent: &str, name: &str, sites: &str) {
    let body = json!({ "name": name, "url": "https://a.test/", "site": sites });
    app.post("/api/v1/events")
        .with_ip([203, 0, 113, 5])
        .header("user-agent", agent)
        .body(body.to_string())
        .await
        .assert_accepted();
}

#[laravel::test]
async fn the_settings_show_the_rejected_events(app: Application) -> laravel::Result<()> {
    app.travel_to("2026-05-10T12:00:00Z".parse::<Timestamp>()?);
    let site = Site::factory().create().await?;
    let user = User::factory().create().await?;
    send(&app, BOT, "pageview", &site.domain).await;
    app.travel(3.days());
    send(&app, BOT, "pageview", &site.domain).await;
    send(&app, BOT, "engagement", &site.domain).await;
    let settings = json!({ "timezone": "UTC", "public": false, "exclude_addresses": "203.0.113.5" });
    app.put(format!("/sites/{}/settings", site.domain))
        .acting_as(&user)
        .json(settings)
        .await
        .assert_redirect();
    send(&app, CHROME, "pageview", &site.domain).await;

    let page = app
        .get(format!("/sites/{}/settings", site.domain))
        .acting_as(&user)
        .await;
    page.assert_inertia().equals(
        "rejected",
        json!([
            { "reason": "bot", "today": 1, "week": 2, "month": 2 },
            { "reason": "excluded", "today": 1, "week": 1, "month": 1 },
        ]),
    );

    app.travel(40.days());
    retention::run_due().await?;
    let rows = db::query!("SELECT COUNT(*) FROM rejected_events")
        .scalar::<i64>()
        .await?;
    assert_eq!(rows, Some(0));

    Ok(())
}

#[laravel::test]
async fn an_administrator_sees_the_unknown_sites(app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    let admin = User::factory().create().await?;
    let viewer = User::factory().role(Role::Viewer).create().await?;
    send(&app, CHROME, "pageview", &format!("{},new.test", site.domain)).await;
    send(&app, CHROME, "pageview", "new.test").await;
    send(&app, CHROME, "engagement", "new.test").await;
    send(&app, BOT, "pageview", "bots.test").await;
    send(&app, CHROME, "pageview", "not a domain").await;

    let expected = json!([{ "domain": "new.test", "events": 2 }]);
    let page = app.get("/").acting_as(&admin).await;
    page.assert_inertia().equals("unknown_sites", expected);
    let page = app.get("/").acting_as(&viewer).await;
    page.assert_inertia().equals("unknown_sites", json!([]));

    let site = Site::add("new.test", "UTC").await?;
    assert!(rejected::unknown_sites().await?.is_empty());
    assert_eq!(rejected::of_site(&site).await?[0].reason, "unknown-site");
    site.erase().await?;
    assert!(rejected::unknown_sites().await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn false_domains_do_not_fill_the_disk(_app: Application) -> laravel::Result<()> {
    for number in 0..105 {
        rejected::count_unknown(&format!("site-{number}.test")).await?;
    }
    rejected::count_unknown("site-0.test").await?;

    let totals = db::query!("SELECT COUNT(*), SUM(events) FROM rejected_events")
        .select_one_as::<(i64, i64)>()
        .await?;
    assert_eq!(totals, Some((100, 101)));

    Ok(())
}
