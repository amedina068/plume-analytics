//! Emails about a sudden rise or fall of the traffic. The table `sent_reports` prevents a second email in 12 hours.

use laravel::db;
use laravel::mail::{self, Mailable};

use crate::models::Site;
use crate::{reports, stats};

const HALF_DAY: i64 = 12 * 3_600;

#[derive(Mailable)]
#[mail(subject = "{title}: {domain}")]
pub struct TrafficAlert {
    pub title: String,
    pub domain: String,
    pub text: String,
    pub url: String,
}

pub async fn send_due() -> laravel::Result<()> {
    for site in Site::query().filter(Site::alert_to.ne("")).get().await? {
        // An error of one site must not stop the alerts of the other sites.
        if let Err(error) = send_alerts(&site).await {
            tracing::error!(site = %site.domain, %error, "The traffic alerts of a site did not go out.");
        }
    }

    Ok(())
}

async fn send_alerts(site: &Site) -> laravel::Result<()> {
    if site.alert_above > 0 {
        let current = stats::current_visitors(site).await?;
        if current >= site.alert_above {
            let text = format!("The site has {current} current {}.", visitors(current));
            send(site, "Traffic spike", text).await?;
        }
    }
    if site.alert_below > 0
        && let Some(count) = half_day_visitors(site).await?
        && count < site.alert_below
    {
        let text = format!(
            "The site had {count} {} in the last 12 hours. Make sure that the site and the script operate.",
            visitors(count)
        );
        send(site, "Traffic drop", text).await?;
    }

    Ok(())
}

fn visitors(count: i64) -> &'static str {
    if count == 1 { "visitor" } else { "visitors" }
}

/// Returns `None` for a site that did not measure 12 hours yet.
async fn half_day_visitors(site: &Site) -> laravel::Result<Option<i64>> {
    let id = site.id;
    let since = laravel::now().timestamp().as_second() - HALF_DAY;
    let older = db::query!("SELECT 1 FROM visits WHERE site_id = {id} AND started_at < {since} LIMIT 1")
        .scalar::<i64>()
        .await?;
    if older.is_none() {
        return Ok(None);
    }

    Ok(Some(stats::visitors_since(site, since).await?))
}

async fn send(site: &Site, title: &str, text: String) -> laravel::Result<()> {
    let id = site.id;
    let now = laravel::now().timestamp().as_second();
    let since = now - HALF_DAY;
    let app_url = laravel::config().app.url.to_string();
    for email in reports::recipients(&site.alert_to) {
        let recent = db::query!(
            "SELECT 1 FROM sent_reports
             WHERE site_id = {id} AND email = {email} AND period LIKE {title} || '/%'
                AND CAST(substr(period, length({title}) + 2) AS INTEGER) > {since}"
        )
        .scalar::<i64>()
        .await?;
        if recent.is_some() {
            continue;
        }
        let alert = TrafficAlert {
            title: title.to_owned(),
            domain: site.domain.clone(),
            text: text.clone(),
            url: format!("{}/sites/{}", app_url.trim_end_matches('/'), site.domain),
        };
        // An error for one address must not stop the other alerts. The next tick tries again.
        if let Err(error) = mail::to(email.as_str()).send(alert).await {
            tracing::error!(site = %site.domain, %error, "The traffic alert did not go out.");
            continue;
        }
        let period = format!("{title}/{now}");
        db::query!("INSERT INTO sent_reports (site_id, period, email) VALUES ({id}, {period}, {email})")
            .insert()
            .await?;
    }

    Ok(())
}
