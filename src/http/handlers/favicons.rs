use laravel::auth::Auth;
use laravel::prelude::*;

use crate::favicon;
use crate::models::{Site, SitePolicy, User};

/// An SVG file can have a script. A browser that opens the file as a page must not run it.
const NO_SCRIPTS: &str = "default-src 'none'; style-src 'unsafe-inline'; sandbox";

/// The icon of a site. With no icon, the answer is empty and the page shows a letter.
pub async fn show(Params(domain): Params<String>, auth: Auth<User>) -> laravel::Result<Response> {
    let site = Site::by_domain(&domain).await?.or_abort(404)?;
    auth.authorize(SitePolicy::view, &site).await?;

    Ok(match favicon::of(site.id).await? {
        Some((image, kind)) => image
            .with_header("content-type", kind)
            .with_header("cache-control", "private, max-age=86400")
            .with_header("content-security-policy", NO_SCRIPTS)
            .with_header("x-content-type-options", "nosniff")
            .into_response(),
        None => ""
            .with_status(StatusCode::NO_CONTENT)
            .with_header("cache-control", "private, max-age=60")
            .with_header("content-security-policy", NO_SCRIPTS)
            .into_response(),
    })
}
