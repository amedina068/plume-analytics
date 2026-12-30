//! Counts the events that Plume did not store. It keeps a number for each day, reason and domain, and no data of a
//! visitor.

use laravel::db;
use laravel::time::tz::TimeZone;
use serde::Serialize;

use crate::models::Site;
use crate::models::site::is_domain;
use crate::stats::rollup::epoch_day;

pub const BOT: &str = "bot";
pub const EXCLUDED: &str = "excluded";
pub const UNKNOWN_SITE: &str = "unknown-site";

/// The number of days that the table keeps.
const KEEP: i64 = 30;
/// Anyone can send events for any domain. Without a limit, one person can fill the disk.
const MAX_UNKNOWN: i64 = 100;

#[derive(Debug, Serialize, db::FromRow)]
pub struct Rejected {
    pub reason: String,
    pub today: i64,
    pub week: i64,
    pub month: i64,
}

#[derive(Debug, Serialize, db::FromRow)]
pub struct UnknownSite {
    pub domain: String,
    pub events: i64,
}

fn today(zone: TimeZone) -> i64 {
    epoch_day(laravel::now().timestamp().to_zoned_datetime(zone).date())
}

/// Count an event of a site.
pub async fn count(site: &Site, reason: &str) -> laravel::Result<()> {
    let (day, domain) = (today(site.tz()), &site.domain);
    db::query!(
        "INSERT INTO rejected_events (day, reason, domain, events) VALUES ({day}, {reason}, {domain}, 1)
         ON CONFLICT (day, reason, domain) DO UPDATE SET events = events + 1"
    )
    .insert()
    .await?;

    Ok(())
}

/// Count an event for a domain that is not a site.
pub async fn count_unknown(domain: &str) -> laravel::Result<()> {
    if domain.len() > 253 || !is_domain(domain) {
        return Ok(());
    }
    let day = today(TimeZone::UTC);
    db::query!(
        "INSERT INTO rejected_events (day, reason, domain, events)
         SELECT {day}, {UNKNOWN_SITE}, {domain}, 1
         WHERE EXISTS (
            SELECT 1 FROM rejected_events WHERE day = {day} AND reason = {UNKNOWN_SITE} AND domain = {domain}
         ) OR (
            SELECT COUNT(*) FROM rejected_events WHERE day = {day} AND reason = {UNKNOWN_SITE}
         ) < {MAX_UNKNOWN}
         ON CONFLICT (day, reason, domain) DO UPDATE SET events = events + 1"
    )
    .insert()
    .await?;

    Ok(())
}

/// The rejected events of a site in the last 30 days, with the most frequent reason first.
pub async fn of_site(site: &Site) -> laravel::Result<Vec<Rejected>> {
    let (day, domain) = (today(site.tz()), &site.domain);

    db::query!(
        "SELECT reason,
            SUM(CASE WHEN day = {day} THEN events ELSE 0 END) AS today,
            SUM(CASE WHEN day > {day} - 7 THEN events ELSE 0 END) AS week,
            SUM(events) AS month
         FROM rejected_events WHERE day > {day} - {KEEP} AND domain = {domain}
         GROUP BY reason ORDER BY month DESC, reason"
    )
    .select_as()
    .await
}

/// The domains that sent the most events in the last 7 days, but that are not in Plume.
pub async fn unknown_sites() -> laravel::Result<Vec<UnknownSite>> {
    let day = today(TimeZone::UTC);

    db::query!(
        "SELECT domain, SUM(events) AS events FROM rejected_events
         WHERE day > {day} - 7 AND reason = {UNKNOWN_SITE} AND domain NOT IN (SELECT domain FROM sites)
         GROUP BY domain ORDER BY events DESC, domain LIMIT 5"
    )
    .select_as()
    .await
}

/// Delete the days that no page shows.
pub async fn delete_old() -> laravel::Result<()> {
    let day = today(TimeZone::UTC);
    db::query!("DELETE FROM rejected_events WHERE day < {day} - {KEEP}")
        .delete()
        .await?;

    Ok(())
}

/// Delete the numbers of a domain.
pub async fn forget(domain: &str) -> laravel::Result<()> {
    db::query!("DELETE FROM rejected_events WHERE domain = {domain}")
        .delete()
        .await?;

    Ok(())
}
