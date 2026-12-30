use laravel::inertia::{self, Props, props};
use laravel::prelude::*;

use crate::models::User;
use crate::updates;

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let user = request.user::<User>().await?;
        let is_admin = user.as_ref().is_some_and(User::is_admin);
        // Only an administrator can update the server. A guest must not see the version.
        let update = if is_admin { updates::newer().await? } else { None };

        Ok(props! {
            name => laravel::config().app.name.clone(),
            admin => is_admin,
            version => user.is_some().then_some(updates::VERSION),
            update,
            user => user.map(|user| user.email),
        })
    }

    /// After a logout, the Back button then cannot show the private pages of the history.
    fn configure(&self, config: inertia::Config) -> inertia::Config {
        config.encrypt_history(true)
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
