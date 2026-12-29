use laravel::testing::prelude::*;
use serde_json::json;

use app::models::{Site, User};

#[laravel::test]
async fn a_guest_sees_only_public_sites(app: Application) -> laravel::Result<()> {
    let private = Site::factory().create().await?;
    let public = Site::factory().public().create().await?;
    let body = json!({ "metrics": ["visitors"], "period": "today" });

    app.get("/").await.assert_redirect();
    app.get(format!("/sites/{}", private.domain)).await.assert_redirect();
    app.get(format!("/sites/{}", public.domain)).await.assert_ok();
    for path in ["query", "properties", "funnels/1"] {
        app.post(format!("/sites/{}/{path}", private.domain))
            .json(&body)
            .await
            .assert_not_found();
    }
    app.get(format!("/sites/{}/current", private.domain))
        .await
        .assert_not_found();
    app.post(format!("/sites/{}/query", public.domain))
        .json(&body)
        .await
        .assert_ok();
    app.get(format!("/sites/{}/settings", public.domain))
        .await
        .assert_redirect();

    Ok(())
}

#[laravel::test]
async fn a_user_can_log_in(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let login = |password: &str| json!({ "email": user.email, "password": password });

    app.post("/login").form(login("wrong")).await.assert_invalid(&["email"]);
    app.post("/login").form(login("password")).await.assert_redirect();
    app.get("/").acting_as(&user).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn the_sixth_wrong_password_must_wait(app: Application) -> laravel::Result<()> {
    // The limit gives attempts back with time, and a password check is slow on a busy computer.
    app.freeze_time();
    let user = User::factory().create().await?;
    let login = async |email: &str, password: &str| {
        app.post("/login")
            .from("/login")
            .form(json!({ "email": email, "password": password }))
            .await
    };

    for _ in 0..5 {
        login(&user.email, "wrong").await.assert_invalid(&["email"]);
    }
    // The page shows the time to wait, so the answer must go back to the form.
    let limited = login(&user.email, "password").await;
    limited.assert_redirect_to("/login");
    app.get("/login")
        .with_cookies_from(&limited)
        .await
        .assert_see_html("Too many login attempts.");

    let other = User::factory().create().await?;
    login(&other.email, "password").await.assert_redirect_to("/");

    Ok(())
}

#[laravel::test]
async fn a_form_after_the_end_of_the_session_does_not_open_the_login_page(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let site = Site::factory().create().await?;
    let goals = format!("/sites/{}/goals", site.domain);
    let goal = json!({ "path": "/thanks" });

    app.post(&goals)
        .header("X-Inertia", "true")
        .json(&goal)
        .await
        .assert_unauthorized();
    app.post(&goals).form(&goal).await.assert_redirect_to("/login");
    app.post(&goals)
        .header("X-Inertia", "true")
        .json(&goal)
        .acting_as(&user)
        .await
        .assert_redirect();

    Ok(())
}

#[laravel::test]
async fn a_dashboard_session_stores_no_ip_address(_app: Application) -> laravel::Result<()> {
    for payload in ["first", "second"] {
        laravel::db::query!(
            "INSERT INTO sessions (id, ip_address, user_agent, payload, last_activity)
             VALUES ('one', '203.0.113.7', 'Firefox', {payload}, '2026-01-01 00:00:00')
             ON CONFLICT (id) DO UPDATE SET
                ip_address = excluded.ip_address, user_agent = excluded.user_agent, payload = excluded.payload"
        )
        .insert()
        .await?;
        let stored = laravel::db::query!(
            "SELECT payload || ifnull(ip_address, '') || ifnull(user_agent, '') FROM sessions WHERE id = 'one'"
        )
        .scalar::<String>()
        .await?;
        assert_eq!(stored.as_deref(), Some(payload));
    }

    Ok(())
}

#[laravel::test]
async fn the_browser_encrypts_the_history_of_a_private_page(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    app.get("/")
        .acting_as(&user)
        .await
        .assert_header("cache-control", "no-store, private")
        .assert_see_html(r#""encryptHistory":true"#);

    Ok(())
}
