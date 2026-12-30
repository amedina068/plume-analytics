//! Examines the installation, and says how to correct each problem.

use std::path::Path;
use std::time::{Duration, SystemTime};

use laravel::db;
use laravel::time::tz::TimeZone;

use crate::config::plume::Plume;
use crate::ingest::geo::Edition;
use crate::models::{Site, User};
use crate::{backup, ingest};

pub enum Finding {
    Good(String),
    Warning(String),
    /// A part of Plume does not operate.
    Problem(String),
}

use Finding::{Good, Problem, Warning};

pub async fn examine() -> laravel::Result<Vec<Finding>> {
    let config = laravel::config();
    let plume = config.section::<Plume>();
    let sites = Site::query().order_by(Site::domain.asc()).get().await?;
    let mut findings = vec![database().await?, address(config.app.url.as_ref())];

    findings.push(if User::query().first().await?.is_some() {
        Good("The server has a user.".to_owned())
    } else {
        Problem("The server has no user. Run `setup:url` and open the address.".to_owned())
    });

    if let Some(path) = plume.geoip_db.as_deref().filter(|path| !path.is_empty()) {
        findings.push(match ingest::geo::check(path) {
            Ok(_) => Good("The location database opens.".to_owned()),
            Err(error) => Problem(format!("The file of GEOIP_DB does not open: {error}.")),
        });
    } else if let Some(path) = plume.downloaded_file() {
        findings.push(match ingest::geo::check(path) {
            Ok(Edition::Cities) => Good("The city database of DB-IP opens.".to_owned()),
            Ok(Edition::Countries) if plume.geoip_cities => Warning(
                "The server has only the country database, so new visits have no region and no city. The server \
                 downloads the city database when the disk has 500 MB of free space."
                    .to_owned(),
            ),
            Ok(Edition::Countries) => Good("The country database of DB-IP opens.".to_owned()),
            Err(_) if !Path::new(path).exists() => Warning(
                "The location database is missing. The server downloads it from download.db-ip.com at its start."
                    .to_owned(),
            ),
            Err(error) => Problem(format!(
                "The location database does not open: {error}. The server downloads it again in less than one hour."
            )),
        });
    } else {
        findings.push(Warning(
            "GEOIP_DB and GEOIP_DOWNLOAD are not set. Without Cloudflare, visits have no country.".to_owned(),
        ));
    }

    let sends_mail = sites
        .iter()
        .any(|site| !(site.weekly_to.is_empty() && site.monthly_to.is_empty() && site.alert_to.is_empty()));
    if sends_mail && config.mail.default == "log" {
        findings.push(Problem(
            "A site has email reports, but MAIL_MAILER is `log`. Set MAIL_MAILER to `ses` or `resend`.".to_owned(),
        ));
    }

    findings.push(match plume.backup_dir.as_deref() {
        Some(folder) if !folder.is_empty() => backups(Path::new(folder)),
        _ => Warning("BACKUP_DIR is not set. The server makes no daily backup.".to_owned()),
    });
    findings.push(second_copy().await);

    if sites.is_empty() {
        findings.push(Warning(
            "The server has no site. Run `site:add example.com`.".to_owned(),
        ));
    }
    for site in &sites {
        findings.push(last_event(site).await?);
    }

    Ok(findings)
}

async fn database() -> laravel::Result<Finding> {
    let result = db::query!("PRAGMA quick_check(1)").scalar::<String>().await?;

    Ok(match result.as_deref() {
        Some("ok") => Good("The database has no damage.".to_owned()),
        other => Problem(format!(
            "The database has damage: {}. Restore a backup.",
            other.unwrap_or("no answer")
        )),
    })
}

fn address(url: &str) -> Finding {
    let local = ["http://localhost", "http://127.0.0.1"]
        .iter()
        .filter_map(|start| url.strip_prefix(start))
        .any(|rest| rest.is_empty() || rest.starts_with([':', '/']));
    if url.starts_with("https://") {
        Good(format!("The address is {url}."))
    } else if local {
        Warning(format!("The address is {url}. Only this computer can use it."))
    } else {
        Problem(format!("The address {url} has no HTTPS. Set APP_DOMAIN or APP_URL."))
    }
}

fn backups(folder: &Path) -> Finding {
    let newest = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|entry| backup::is_copy(&entry.file_name().to_string_lossy()))
        .filter_map(|entry| entry.metadata().ok()?.modified().ok())
        .max();
    // If the clock of the server changed, the time of a new backup can be in the future.
    let age = newest.map(|at| SystemTime::now().duration_since(at).unwrap_or_default());

    match age {
        Some(age) if age < Duration::from_hours(26) => Good("The last backup is less than 26 hours old.".to_owned()),
        Some(age) => Problem(format!("The last backup is {} hours old.", age.as_secs() / 3_600)),
        None => Warning(format!(
            "The folder {} has no backup. The server makes one each day.",
            folder.display()
        )),
    }
}

/// A backup on the disk of the server does not help when the disk is lost.
async fn second_copy() -> Finding {
    let bucket = match backup::bucket() {
        Ok(Some(bucket)) => bucket,
        Ok(None) => {
            return Warning("BACKUP_S3_BUCKET is not set. The backups are only on this server.".to_owned());
        }
        Err(error) => return Problem(format!("The settings of BACKUP_S3_BUCKET are not correct: {error}.")),
    };

    match backup::copies(&bucket).await {
        Ok(copies) => match copies.last() {
            Some(name) => bucket_copy(name),
            None => Warning("The bucket has no backup. Run `backup:run` to make one now.".to_owned()),
        },
        Err(error) => Problem(format!("The bucket of BACKUP_S3_BUCKET does not answer: {error}.")),
    }
}

fn bucket_copy(name: &str) -> Finding {
    let today = laravel::now().timestamp().to_zoned_datetime(TimeZone::UTC).date();
    let old = backup::day(name)
        .map(|day| today.duration_since(day).as_hours() / 24)
        .filter(|days| *days > 1);

    match old {
        Some(days) => Problem(format!(
            "The newest backup in the bucket is {days} days old: {name}. Run `backup:run` to see the error."
        )),
        None => Good(format!("The newest backup in the bucket is {name}.")),
    }
}

async fn last_event(site: &Site) -> laravel::Result<Finding> {
    let (id, domain) = (site.id, &site.domain);
    let last = db::query!("SELECT MAX(last_at) FROM visits WHERE site_id = {id}")
        .scalar::<Option<i64>>()
        .await?
        .flatten();
    let hours = last.map(|at| (laravel::now().timestamp().as_second() - at) / 3_600);

    Ok(match hours {
        Some(hours) if hours < 24 => Good(format!("{domain}: the last event is less than 24 hours old.")),
        Some(hours) => Warning(format!(
            "{domain}: the last event is {hours} hours old. Examine the script tag."
        )),
        None => Warning(format!("{domain}: no event yet. Examine the script tag.")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_this_computer_is_local() {
        assert!(matches!(address("http://localhost:8080"), Warning(_)));
        assert!(matches!(address("http://127.0.0.1"), Warning(_)));
        assert!(matches!(address("http://localhost.example.com"), Problem(_)));
    }

    #[test]
    fn only_a_backup_counts_as_a_backup() {
        let folder = std::env::temp_dir().join(format!("plume-test-{}", laravel::str::random(8)));
        std::fs::create_dir_all(&folder).expect("a folder");
        std::fs::write(folder.join("part.tmp"), "").expect("a file");
        assert!(matches!(backups(&folder), Warning(_)));

        let file = std::fs::File::create(folder.join("plume-2026-05-01.sqlite.gz")).expect("a file");
        assert!(matches!(backups(&folder), Good(_)));
        file.set_modified(SystemTime::now() + Duration::from_hours(1))
            .expect("a time in the future");
        assert!(matches!(backups(&folder), Good(_)));
        std::fs::remove_dir_all(&folder).expect("no folder");
    }
}
