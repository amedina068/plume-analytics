use app::models::{Site, User};
use laravel::db;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};

use crate::Visitor;

fn days(values: &[(usize, i64)]) -> Vec<i64> {
    let mut days = vec![0; 29];
    for (index, visitors) in values {
        days[*index] = *visitors;
    }
    days
}

#[laravel::test]
async fn a_card_shows_the_visits_of_today_and_the_imported_days(app: Application) -> laravel::Result<()> {
    app.travel_to("2026-05-29T12:00:00Z".parse::<Timestamp>()?);
    let imported = Site::add("a.test", "UTC").await?;
    let measured = Site::add("b.test", "UTC").await?;
    let user = User::factory().create().await?;
    let id = imported.id;
    for (day, visitors) in [
        ("2026-04-30", 100),
        ("2026-05-01", 7),
        ("2026-05-28", 5),
        ("2026-05-29", 3),
    ] {
        db::query!(
            "INSERT INTO imported (site_id, kind, day, value, visitors) VALUES ({id}, 'total', {day}, '', {visitors})"
        )
        .insert()
        .await?;
    }
    for last in [1, 2] {
        Visitor::new(&app, &measured, last).view("/").await;
    }

    let page = app.get("/").acting_as(&user).await;
    page.assert_inertia().equals(
        "sites",
        json!([
            {
                "domain": "a.test", "public": false, "visitors": 12, "has_visits": false,
                "days": days(&[(0, 7), (27, 5), (28, 3)]),
            },
            { "domain": "b.test", "public": false, "visitors": 0, "has_visits": true, "days": days(&[(28, 2)]) },
        ]),
    );
    for (domain, expected) in [("a.test", false), ("b.test", true)] {
        let page = app.get(format!("/sites/{domain}")).acting_as(&user).await;
        page.assert_inertia().equals("has_visits", Value::Bool(expected));
    }

    Ok(())
}
