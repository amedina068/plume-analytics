//! Weekly and monthly reports by email. The server sends them, so no cron job is necessary.

use laravel::db;
use laravel::mail::{self, Mailable};
use laravel::model::update;
use laravel::time::ToSpan;
use laravel::time::civil::{Date, Weekday};
use serde::Serialize;
use serde_json::{Value, json};

use crate::models::Site;
use crate::stats;

/// The local hour of the site from which a report can go out.
const SEND_HOUR: i8 = 8;

#[derive(Clone, Mailable)]
#[mail(subject = "{title}: {domain}")]
pub struct TrafficReport {
    pub title: String,
    pub domain: String,
    pub dates: String,
    pub totals: Vec<Total>,
    pub lists: Vec<List>,
    pub url: String,
}

#[derive(Mailable)]
#[mail(subject = "Test email from Plume")]
pub struct TestMail {
    pub url: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Total {
    pub name: &'static str,
    pub value: String,
    pub change: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct List {
    pub name: &'static str,
    pub rows: Vec<(String, i64)>,
}

fn addresses(text: &str) -> impl Iterator<Item = Option<String>> {
    text.split(|sign: char| sign.is_whitespace() || matches!(sign, ',' | ';'))
        .filter(|address| !address.is_empty())
        .map(|address| {
            let (name, host) = address.split_once('@')?;
            let valid = !name.is_empty()
                && host.contains('.')
                && host.split('.').all(|label| !label.is_empty())
                && !host.contains('@')
                && !address.contains(['<', '>', '"']);
            valid.then(|| address.to_lowercase())
        })
}

/// Split a list of addresses. Returns `None` if one address is not valid.
pub fn parse_recipients(text: &str) -> Option<Vec<String>> {
    addresses(text).collect()
}

/// The valid addresses of a stored list. An older version accepted some addresses that are not valid.
pub fn recipients(text: &str) -> Vec<String> {
    addresses(text).flatten().collect()
}

/// Remove an address from the lists of the sites that its person cannot open. `None` means that the person has all sites.
pub async fn forget_recipient(email: &str, allowed: Option<Vec<i64>>) -> laravel::Result<()> {
    let Some(allowed) = allowed else {
        return Ok(());
    };
    let is_other = |address: &String| !address.eq_ignore_ascii_case(email);
    for mut site in Site::query().get().await? {
        let lists = [&site.weekly_to, &site.monthly_to, &site.alert_to].map(|list| recipients(list));
        if allowed.contains(&site.id) || lists.iter().flatten().all(is_other) {
            continue;
        }
        let [weekly_to, monthly_to, alert_to] =
            lists.map(|list| list.into_iter().filter(is_other).collect::<Vec<_>>().join(","));
        update!(site {
            weekly_to,
            monthly_to,
            alert_to
        })
        .await?;
    }

    Ok(())
}

/// Send each report of today that did not go out yet. The table `sent_reports` prevents a second copy.
pub async fn send_due() -> laravel::Result<()> {
    let sites = Site::query().get().await?;
    for site in sites {
        // An error of one site must not stop the reports of the other sites.
        if let Err(error) = send_reports(&site).await {
            tracing::error!(site = %site.domain, %error, "The email reports of a site did not go out.");
        }
    }

    Ok(())
}

async fn send_reports(site: &Site) -> laravel::Result<()> {
    let now = laravel::now().timestamp().to_zoned_datetime(site.tz());
    if now.hour() < SEND_HOUR {
        return Ok(());
    }
    let today = now.date();
    let yesterday = today.yesterday()?;
    if today.weekday() == Weekday::Monday {
        let first = today.checked_sub(7.days())?;
        send(site, "Weekly report", &site.weekly_to, first, yesterday).await?;
    }
    if today.day() == 1 {
        let first = yesterday.first_of_month();
        send(site, "Monthly report", &site.monthly_to, first, yesterday).await?;
    }

    Ok(())
}

async fn send(site: &Site, title: &str, list: &str, first: Date, last: Date) -> laravel::Result<()> {
    let period = format!("{first}/{last}");
    let site_id = site.id;
    let mut report = None;
    for email in recipients(list) {
        let sent = db::query!(
            "SELECT 1 FROM sent_reports WHERE site_id = {site_id} AND period = {period} AND email = {email}"
        )
        .scalar::<i64>()
        .await?;
        if sent.is_some() {
            continue;
        }
        // The numbers are the same for each address, so the server calculates them one time.
        let report = match &report {
            Some(report) => report,
            None => report.insert(build(site, title, first, last).await?),
        };
        // An error for one address must not stop the other reports. The next tick tries again.
        if let Err(error) = mail::to(email.as_str()).send(report.clone()).await {
            tracing::error!(site = %site.domain, %error, "The email report did not go out.");
            continue;
        }
        db::query!("INSERT INTO sent_reports (site_id, period, email) VALUES ({site_id}, {period}, {email})")
            .insert()
            .await?;
    }

    Ok(())
}

async fn build(site: &Site, title: &str, first: Date, last: Date) -> laravel::Result<TrafficReport> {
    let range = json!([first.to_string(), last.to_string()]);
    let totals = run(
        site,
        json!({
            "metrics": ["visitors", "pageviews", "bounce_rate"],
            "period": range,
            "compare": "previous_period",
        }),
    )
    .await?;
    let numbers = |report: Option<&stats::Report>| -> Vec<Option<f64>> {
        report
            .and_then(|report| report.results.first())
            .map(|row| row.metrics.iter().map(Value::as_f64).collect())
            .unwrap_or_default()
    };
    let (now, before) = (numbers(Some(&totals)), numbers(totals.comparison.as_deref()));
    let totals = ["Unique visitors", "Page views", "Bounce rate"]
        .into_iter()
        .enumerate()
        .map(|(index, name)| {
            let value = now.get(index).copied().flatten();
            let old = before.get(index).copied().flatten();
            total(name, value, old, name == "Bounce rate")
        })
        .collect();

    let mut lists = Vec::new();
    for (name, dimension) in [("Top sources", "source"), ("Top pages", "page")] {
        let report = run(
            site,
            json!({
                "metrics": ["visitors"],
                "period": range,
                "by": [dimension],
                "limit": 5,
            }),
        )
        .await?;
        let rows = report
            .results
            .into_iter()
            .map(|row| {
                let visitors = row.metrics.first().and_then(Value::as_i64).unwrap_or(0);
                // A visitor can write each text here. A short text has no space for a false message.
                (shorten(&row.dimensions.concat()), visitors)
            })
            .collect();
        lists.push(List { name, rows });
    }

    let app_url = laravel::config().app.url.to_string();
    Ok(TrafficReport {
        title: title.to_owned(),
        domain: site.domain.clone(),
        dates: format!("{} – {}", first.strftime("%b %-d"), last.strftime("%b %-d, %Y")),
        totals,
        lists,
        url: format!(
            "{}/sites/{}?period=custom&from={first}&to={last}",
            app_url.trim_end_matches('/'),
            site.domain
        ),
    })
}

async fn run(site: &Site, body: Value) -> laravel::Result<stats::Report> {
    stats::run(site, serde_json::from_value(body)?)
        .await?
        .map_err(laravel::Error::msg)
}

fn shorten(text: &str) -> String {
    if text.chars().count() <= 60 {
        return text.to_owned();
    }

    text.chars().take(59).chain(['…']).collect()
}

fn total(name: &'static str, now: Option<f64>, before: Option<f64>, rate: bool) -> Total {
    let unit = if rate { "%" } else { "" };
    let value = now.map_or_else(|| "–".to_owned(), |now| format!("{now}{unit}"));
    // The sum with 0 changes `-0` to `0`.
    let whole = |change: f64| change.round() + 0.0;
    let change = match (now, before) {
        (Some(now), Some(before)) if rate => {
            let points = whole(now - before);
            format!("{points:+} {}", if points.abs() == 1.0 { "point" } else { "points" })
        }
        (Some(now), Some(before)) if before > 0.0 => format!("{:+}%", whole((now - before) / before * 100.0)),
        _ => String::new(),
    };

    Total { name, value, change }
}

#[cfg(test)]
mod tests {
    use super::{parse_recipients, recipients, shorten, total};

    #[test]
    fn it_reads_a_list_of_addresses() {
        assert_eq!(
            parse_recipients("Ana@a.test; ben@b.test,\r\neva@c.test"),
            Some(vec!["ana@a.test".into(), "ben@b.test".into(), "eva@c.test".into()])
        );
        for wrong in ["a@x@b.test", "a@.test", "a@b.", "a@b..test", "@b.test", "a@b"] {
            assert_eq!(parse_recipients(wrong), None, "{wrong}");
        }
        assert_eq!(recipients("ana@a.test, ben@b."), ["ana@a.test"]);
    }

    #[test]
    fn a_change_has_no_negative_zero() {
        let change = |now, before, rate| total("Name", Some(now), Some(before), rate).change;
        assert_eq!(change(999.0, 1000.0, false), "+0%");
        assert_eq!(change(50.0, 100.0, false), "-50%");
        assert_eq!(change(40.0, 40.4, true), "+0 points");
        assert_eq!(change(41.0, 40.0, true), "+1 point");
        assert_eq!(change(38.0, 40.0, true), "-2 points");
    }

    #[test]
    fn a_long_text_shows_that_it_is_not_complete() {
        assert_eq!(shorten(&"a".repeat(60)), "a".repeat(60));
        assert_eq!(shorten(&"a".repeat(61)), format!("{}…", "a".repeat(59)));
    }
}
