use laravel::auth::{Auth, Authenticated};
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::stream::{self, StreamExt, TryStreamExt};
use laravel::task;
use laravel::time::ToSpan;
use laravel::validation::invalid;
use serde::Serialize;
use serde_json::{Value, json};
use tokio::sync::oneshot;

use super::{dashboard_views, sessions, site_settings};
use crate::ingest::{geo, rejected};
use crate::models::site::{is_domain, normalize_domain};
use crate::models::{Funnel, Note, Segment, Site, SitePolicy, User};
use crate::{search, stats};

#[derive(Serialize)]
struct Card {
    domain: String,
    public: bool,
    /// The visitors of the last 28 complete days, as on the dashboard.
    visitors: i64,
    /// The visitors of each of these days, and of today.
    days: Vec<i64>,
    /// False if all the data comes from an import.
    has_visits: bool,
}

/// The cards that the server makes at the same time.
const CARDS: usize = 4;

#[laravel::auth::page(home)]
pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<impl IntoResponse> {
    let sites: Vec<Card> = stream::iter(user.sites().await?)
        .map(card)
        .buffered(CARDS)
        .try_collect()
        .await?;

    let unknown_sites = if user.is_admin() {
        rejected::unknown_sites().await?
    } else {
        Vec::new()
    };

    Ok(inertia::render("Sites/Index", props! { sites, unknown_sites }))
}

async fn card(site: Site) -> laravel::Result<Card> {
    let today = laravel::now().timestamp().to_zoned_datetime(site.tz()).date();
    let dates = json!([today.checked_sub(28.days())?.to_string(), today.to_string()]);
    let total = visitors(&site, json!({ "metrics": ["visitors"], "period": "28d" })).await?;
    let days = visitors(
        &site,
        json!({ "metrics": ["visitors"], "period": dates, "by": ["day"], "labels": true }),
    )
    .await?;

    Ok(Card {
        has_visits: stats::first_visit_day(&site).await?.is_some(),
        visitors: total.first().copied().unwrap_or(0),
        days,
        domain: site.domain,
        public: site.public,
    })
}

/// The visitors of each time label, or one total.
async fn visitors(site: &Site, body: Value) -> laravel::Result<Vec<i64>> {
    let report = stats::run(site, serde_json::from_value(body)?)
        .await?
        .map_err(laravel::Error::msg)?;
    let count = |row: &stats::Entry| row.metrics.first().and_then(Value::as_i64).unwrap_or(0);
    let Some(labels) = report.meta.time_labels else {
        return Ok(report.results.iter().map(count).collect());
    };

    Ok(labels
        .iter()
        .map(|label| {
            let row = report.results.iter().find(|row| row.dimensions.first() == Some(label));
            row.map_or(0, count)
        })
        .collect())
}

async fn domains(user: &User) -> laravel::Result<Vec<String>> {
    Ok(user.sites().await?.into_iter().map(|site| site.domain).collect())
}

/// The domains for the command menu.
pub async fn names(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Vec<String>>> {
    Ok(Json(domains(&user).await?))
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewSite {
    #[validate(required, max_length(253))]
    domain: String,
    #[validate(required, max_length(64))]
    timezone: String,
}

pub async fn store(Valid(input): Valid<NewSite>) -> laravel::Result<Redirect> {
    let domain = normalize_domain(&input.domain);
    if !is_domain(&domain) {
        invalid!(domain => "Enter a domain, for example example.com.");
    }
    if Site::by_domain(&domain).await?.is_some() {
        invalid!(domain => "This site already exists.");
    }
    site_settings::check_timezone(&input.timezone)?;
    let site = Site::add(&domain, &input.timezone).await?;

    Ok(redirect!(show, &site))
}

pub async fn show(Params(domain): Params<String>, auth: Auth<User>) -> laravel::Result<Response> {
    let user = auth.user().await?;
    let site = Site::by_domain(&domain).await?;
    // The answer for a guest is the same for a private site and for an unknown site.
    if user.is_none() && !site.as_ref().is_some_and(|site| site.public) {
        return Ok(redirect!(sessions::create).into_response());
    }
    let site = site.or_abort(404)?;
    auth.authorize(SitePolicy::view, &site).await?;

    dashboard(&site, user, &format!("/sites/{}", site.domain)).await
}

/// The page of a site. `base` is the address of its reports.
pub async fn dashboard(site: &Site, user: Option<User>, base: &str) -> laravel::Result<Response> {
    let sites = match &user {
        Some(user) => domains(user).await?,
        None => Vec::new(),
    };
    let app_url = laravel::config().app.url.to_string();
    let last_view = user.as_ref().and_then(dashboard_views::of);
    let is_member = match &user {
        Some(user) => user.has_site(site.id).await?,
        None => false,
    };
    let (can_edit, has_searches) = match user {
        Some(user) => (
            user.can(SitePolicy::update, site).await?,
            is_member && search::is_connected().await?,
        ),
        None => (false, false),
    };
    let funnels: Vec<serde_json::Value> = Funnel::query()
        .filter(Funnel::site_id.eq(site.id))
        .order_by(Funnel::name.asc())
        .get()
        .await?
        .into_iter()
        .map(|funnel| serde_json::json!({ "id": funnel.id, "name": funnel.name, "kind": funnel.kind }))
        .collect();
    // The name or the filter of a segment can have the name of a customer. The guests of a public site do not get it.
    let segments = if is_member {
        Segment::query()
            .filter(Segment::site_id.eq(site.id))
            .order_by(Segment::name.asc())
            .get()
            .await?
    } else {
        Vec::new()
    };
    let segments: Vec<serde_json::Value> = segments
        .into_iter()
        .map(|segment| serde_json::json!({ "id": segment.id, "name": segment.name, "filters": segment.filters }))
        .collect();
    let notes = if is_member { Note::of(site).await? } else { Vec::new() };
    let first_day = stats::first_day(site).await?;
    let has_data = first_day.is_some();
    let has_revenue = is_member && stats::has_revenue(site).await?;
    let today = laravel::now().timestamp().to_zoned_datetime(site.tz()).date();
    let is_new = first_day.is_some_and(|day| day >= today);

    Ok(inertia::render(
        "Sites/Show",
        props! {
            site => serde_json::json!({ "domain": site.domain, "base": base, "timezone": site.timezone, "public": site.public, "currency": site.currency }),
            has_revenue,
            funnels,
            segments,
            notes,
            has_data,
            has_visits => stats::first_visit_day(site).await?.is_some(),
            is_new,
            last_view,
            can_edit,
            has_searches,
            uses_db_ip => geo::uses_db_ip(),
            has_cities => geo::has_cities(),
            sites,
            app_url,
        },
    )
    .into_response())
}

pub async fn destroy(site: Site) -> laravel::Result<Redirect> {
    let (sender, done) = oneshot::channel();
    task::background(async move {
        site.erase().await?;
        // A handler that does not wait anymore is not an error.
        let _ = sender.send(());
        Ok(())
    })?;
    // The deletion of a large site needs minutes.
    let message = match task::timeout(2.seconds(), done).await {
        Ok(result) => {
            result?;
            "Site deleted."
        }
        Err(_) => "The server deletes the site in the background. A large site needs some minutes.",
    };
    inertia::flash("toast", message)?;

    Ok(redirect!(index))
}
