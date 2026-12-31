//! A person who forgot the password gets a link by email. The link works one time, for 60 minutes.

use laravel::auth::Passwords;
use laravel::cache;
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::mail::{self, Mailable};
use laravel::prelude::*;
use laravel::task;

use super::{invitations, sessions};
use crate::models::User;
use crate::sso;

#[derive(Mailable)]
#[mail(subject = "Set a new password for Plume")]
pub struct PasswordReset {
    pub url: String,
}

pub async fn create() -> Page {
    inertia::render(
        "ForgotPassword",
        props! { sends_mail => laravel::config().mail.default != "log" },
    )
}

#[laravel::input]
#[validate(anyone)]
pub struct Forgotten {
    #[validate(required, email)]
    #[transform(lowercase)]
    email: String,
}

/// The answer is the same with and without an account, so a guest cannot find who has one.
pub async fn store(passwords: Passwords<User>, Valid(input): Valid<Forgotten>) -> laravel::Result<Redirect> {
    passwords
        .send_reset_link_with(&input.email, async |user, token| {
            if sso::is_required(user.role) {
                return Ok(());
            }
            let url = route!(edit, token = &token, email = &input.email)?.to_string();
            // The provider needs some time. A slow answer tells that the account exists.
            task::background(async move {
                mail::to(user.email.as_str()).send(PasswordReset { url }).await?;

                Ok(())
            })
        })
        .await?;
    inertia::flash("sent", true)?;

    Ok(redirect!(create))
}

/// End the link that an email has. The framework has no function for this, so the key is the one of its `Passwords`.
pub async fn revoke(user: u64) -> laravel::Result<()> {
    cache::forget(&format!("password_reset:web:{user}")).await?;

    Ok(())
}

#[laravel::query]
pub struct Link {
    #[default]
    email: String,
}

#[laravel::auth::page(reset_password)]
pub async fn edit(
    passwords: Passwords<User>,
    Params(token): Params<String>,
    Query(Link { email }): Query<Link>,
) -> laravel::Result<Page> {
    let works = passwords.validate(&email, &token).await?.is_some();

    Ok(inertia::render("ResetPassword", props! { token, email, works }))
}

#[laravel::input]
#[validate(anyone)]
pub struct NewPassword {
    #[validate(required)]
    token: String,
    #[validate(required, email)]
    #[transform(lowercase)]
    email: String,
    #[validate(required, min_length(10))]
    password: Password,
    #[validate(required, same(password).message("Write the same password two times."))]
    password_confirmation: Password,
}

/// The change ends all sessions of the person, and the link of an administrator for a new password. The person then
/// logs in, with the second step if the account has one.
pub async fn update(passwords: Passwords<User>, Valid(input): Valid<NewPassword>) -> laravel::Result<Redirect> {
    if passwords.validate(&input.email, &input.token).await?.is_none() {
        return Ok(redirect!(edit, token = &input.token, email = &input.email));
    }
    let user = passwords.reset(&input.email, &input.token, &input.password).await?;
    invitations::revoke(&user.email).await?;
    inertia::flash("notice", "Password changed. Log in with the new password.")?;

    Ok(redirect!(sessions::create))
}
