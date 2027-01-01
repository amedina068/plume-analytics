use app::http::handlers::password_resets::PasswordReset;
use app::models::User;
use app::models::user::Role;
use laravel::mail::{self, MailFake};
use laravel::task;
use laravel::testing::prelude::*;
use serde_json::json;

/// The server sends the email after its answer.
async fn sent_link(mail: &MailFake) -> String {
    for _ in 0..100 {
        if let Some(email) = mail.sent::<PasswordReset>().last() {
            return email.mailable().url.clone();
        }
        task::sleep(10.milliseconds()).await;
    }

    panic!("The server sent no email.");
}

fn token(link: &str) -> &str {
    let path = link.split('?').next().unwrap_or_default();
    path.rsplit('/').next().unwrap_or_default()
}

#[laravel::test]
async fn a_person_sets_a_new_password_one_time(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().create().await?;
    app.post("/forgot-password")
        .form(json!({ "email": user.email.to_uppercase() }))
        .await
        .assert_redirect_to("/forgot-password");

    let link = sent_link(&mail).await;
    mail.assert_sent_where::<PasswordReset>(|sent| sent.has_to(&user.email));
    assert!(link.starts_with("http://localhost/reset-password/"), "{link}");
    app.get(link.trim_start_matches("http://localhost")).await.assert_ok();

    let form = |password: &str, again: &str| json!({ "token": token(&link), "email": user.email, "password": password, "password_confirmation": again });
    app.post("/reset-password")
        .form(form("short", "short"))
        .await
        .assert_invalid(&["password"]);
    app.post("/reset-password")
        .form(form("a new password", "another password"))
        .await
        .assert_invalid(&["password_confirmation"]);
    app.post("/reset-password")
        .form(form("a new password", "a new password"))
        .await
        .assert_redirect_to("/login");
    app.post("/reset-password")
        .form(form("the second one", "the second one"))
        .await
        .assert_redirect_contains("/reset-password/");

    let login = |password: &str| json!({ "email": user.email, "password": password });
    for old in ["password", "the second one"] {
        app.post("/login").form(login(old)).await.assert_invalid(&["email"]);
    }
    app.post("/login")
        .form(login("a new password"))
        .await
        .assert_redirect_to("/");

    Ok(())
}

#[laravel::test]
async fn the_answer_does_not_tell_who_has_an_account(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    app.post("/forgot-password")
        .form(json!({ "email": "nobody@example.com" }))
        .await
        .assert_redirect_to("/forgot-password");
    task::sleep(100.milliseconds()).await;
    mail.assert_nothing_sent();

    let user = User::factory().create().await?;
    app.get(format!("/reset-password/wrong?email={}", user.email))
        .await
        .assert_ok()
        .assert_see("\"works\":false");

    Ok(())
}

fn with_sso_only() -> laravel::Application {
    app::testing::configure()
        .with_envs([
            ("GOOGLE_CLIENT_ID", "id"),
            ("GOOGLE_CLIENT_SECRET", "secret"),
            ("SSO_ONLY", "true"),
        ])
        .create()
}

#[laravel::test(app = with_sso_only)]
async fn a_person_without_a_password_login_gets_no_link(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let viewer = User::factory().role(Role::Viewer).create().await?;
    app.post("/forgot-password")
        .form(json!({ "email": viewer.email }))
        .await
        .assert_redirect_to("/forgot-password");
    task::sleep(100.milliseconds()).await;
    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn a_new_password_ends_the_link_of_an_old_email(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().create().await?;
    app.post("/forgot-password")
        .form(json!({ "email": user.email }))
        .await
        .assert_redirect_to("/forgot-password");
    let link = sent_link(&mail).await;

    app.put("/account/password")
        .acting_as(&user)
        .json(json!({
            "current_password": "password",
            "password": "my-new-password",
            "password_confirmation": "my-new-password",
        }))
        .await
        .assert_redirect();
    app.post("/reset-password")
        .form(json!({
            "token": token(&link),
            "email": user.email,
            "password": "password-of-a-thief",
            "password_confirmation": "password-of-a-thief",
        }))
        .await
        .assert_redirect_contains("/reset-password/");

    Ok(())
}
