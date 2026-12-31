use laravel::auth::Authenticated;
use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use crate::models::api_key::{self, Scope};
use crate::models::{Site, User};
use crate::{search, two_factor};

#[derive(Serialize, db::FromRow)]
struct Key {
    name: String,
    created_at: i64,
    /// The domain of its only site, or `None` for all sites.
    site: Option<String>,
    manage: bool,
}

/// The account page. Only an administrator gets the server settings. A person who must first add the second step
/// gets only the parts for that.
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let two_factor = two_factor::is_on(&user).await?;
    let two_factor_required = two_factor::is_required().await?;
    let provider = user.provider.clone();
    if two_factor::is_missing(&user).await? {
        return Ok(inertia::render(
            "Account",
            props! { two_factor, two_factor_required, provider },
        ));
    }
    let app_url = laravel::config().app.url.to_string();
    let mcp_url = format!("{}/mcp", app_url.trim_end_matches('/'));
    if !user.is_admin() {
        return Ok(inertia::render(
            "Account",
            props! { two_factor, two_factor_required, provider, mcp_url },
        ));
    }
    let keys: Vec<Key> = db::query!(
        "SELECT api_keys.name, api_keys.created_at, sites.domain AS site, api_keys.manage
         FROM api_keys LEFT JOIN sites ON sites.id = api_keys.site_id ORDER BY api_keys.name"
    )
    .select_as()
    .await?;
    let sites: Vec<String> = user.sites().await?.into_iter().map(|site| site.domain).collect();

    Ok(inertia::render(
        "Account",
        props! {
            two_factor, two_factor_required, provider, keys, sites, search => search::account().await?, mcp_url,
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct KeyName {
    #[validate(required, max_length(100))]
    name: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewKey {
    #[validate(required, max_length(100))]
    name: String,
    /// The domain of the only site that the key can read. Empty means all sites.
    site: Option<String>,
    /// The key can also change the sites.
    #[serde(default)]
    manage: bool,
}

/// The plain token is in the flash data one time. After that, nobody can read it again.
pub async fn store(Authenticated(user): Authenticated<User>, Valid(input): Valid<NewKey>) -> laravel::Result<Redirect> {
    let name = &input.name;
    if db::query!("SELECT 1 FROM api_keys WHERE name = {name}")
        .scalar::<i64>()
        .await?
        .is_some()
    {
        invalid!(name => "This key already exists.");
    }
    let scope = match input.site.as_deref().filter(|site| !site.is_empty()) {
        None => Scope::AllSites,
        Some(domain) => match Site::by_domain(domain).await? {
            Some(site) => Scope::Site(site.id),
            None => invalid!(site => "This site does not exist."),
        },
    };
    let token = api_key::store(name, scope, input.manage, Some(user.id)).await?;
    inertia::flash("token", token)?;

    Ok(Redirect::back())
}

pub async fn destroy(Valid(input): Valid<KeyName>) -> laravel::Result<Redirect> {
    api_key::delete(&input.name).await?;

    inertia::flash("toast", "Key deleted.")?;

    Ok(Redirect::back())
}
