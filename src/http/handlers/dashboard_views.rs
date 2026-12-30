//! The view that a person used last. The dashboard opens with it on each site and on each device.

use laravel::auth::Authenticated;
use laravel::model::update;
use laravel::prelude::*;
use serde::Serialize;
use serde_json::Value;

use crate::models::User;

/// The page has the lists of the valid values, and it ignores a value that it does not know. A filter is not here: a
/// person who forgot it reads wrong numbers the next day.
#[laravel::input]
#[validate(authenticated)]
#[derive(Serialize)]
pub struct DashboardView {
    #[validate(required, max_length(20), regex(r"\A[a-z0-9_]+\z"))]
    period: String,
    #[validate(required, max_length(20), regex(r"\A[a-z0-9_]+\z"))]
    comparison: String,
    #[validate(required, max_length(30), regex(r"\A[a-z0-9_]+\z"))]
    metric: String,
    #[validate(max_length(10), regex(r"\A[a-z]*\z"))]
    #[serde(skip_serializing_if = "Option::is_none")]
    interval: Option<String>,
}

pub async fn update(
    Authenticated(mut user): Authenticated<User>,
    Valid(input): Valid<DashboardView>,
) -> laravel::Result<StatusCode> {
    update!(user {
        dashboard_view: serde_json::to_string(&input)?
    })
    .await?;

    Ok(StatusCode::NO_CONTENT)
}

/// The stored view for the page, or `None` if the person did not select one.
pub fn of(user: &User) -> Option<Value> {
    serde_json::from_str(user.dashboard_view.as_deref()?).ok()
}
