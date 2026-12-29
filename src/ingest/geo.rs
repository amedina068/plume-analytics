use std::io::Read;
use std::net::IpAddr;
use std::path::Path;
use std::sync::{Arc, OnceLock, PoisonError, RwLock};
use std::time::Duration;

use flate2::read::GzDecoder;
use laravel::http::client;
use laravel::prelude::*;
use laravel::task;
use laravel::time::ToSpan;
use laravel::time::tz::TimeZone;
use maxminddb::{Reader, geoip2};

use crate::config::plume::Plume;

#[derive(Debug, Default)]
pub struct Location {
    pub country: String,
    pub region: String,
    pub city: String,
}

/// The free database of DB-IP, with the license CC BY 4.0. The pages with countries must have a link to DB-IP.
const SOURCE: &str = "https://download.db-ip.com/free/dbip-country-lite";
/// DB-IP publishes a new file each month.
const MAX_AGE: Duration = Duration::from_hours(31 * 24);
const MAX_SIZE: u64 = 100 * 1024 * 1024;

type Database = Reader<Vec<u8>>;

/// The server opens the file one time, and again after each download.
static DATABASE: OnceLock<RwLock<Option<Arc<Database>>>> = OnceLock::new();

/// Cloudflare knows more addresses than a free database, so its country has priority.
pub fn locate(request: &Request, ip: IpAddr) -> Location {
    let found = current().and_then(|database| lookup(&database, ip)).unwrap_or_default();

    match cloudflare_country(request, ip) {
        Some(country) if country != found.country => Location {
            country,
            ..Location::default()
        },
        _ => found,
    }
}

/// Cloudflare describes the address that connected to it. If a site proxies its events through its own server, that
/// address is the server, not the visitor.
fn cloudflare_country(request: &Request, ip: IpAddr) -> Option<String> {
    let connecting = request.header("cf-connecting-ip").and_then(|value| value.parse().ok());

    request
        .header("cf-ipcountry")
        .filter(|country| connecting == Some(ip) && country.len() == 2 && !matches!(*country, "XX" | "T1"))
        .map(str::to_uppercase)
}

/// Make sure that the file opens.
pub fn check(path: &str) -> Result<(), String> {
    Reader::open_readfile(path).map(drop).map_err(|error| error.to_string())
}

/// Download the country database if the server has none, or if its file is old.
pub async fn run_due() -> laravel::Result<()> {
    let config = laravel::config();
    let Some(path) = config.section::<Plume>().country_file() else {
        return Ok(());
    };
    if let Err(error) = update(Path::new(path)).await {
        tracing::warn!(
            %error,
            "Could not download the country database. The server tries again in one hour. \
             To stop the download, set GEOIP_DOWNLOAD to an empty value."
        );
    }

    Ok(())
}

/// The countries come from the file of DB-IP. Then the dashboard must have a link to DB-IP.
pub fn uses_db_ip() -> bool {
    laravel::config().section::<Plume>().country_file().is_some()
}

pub async fn update(path: &Path) -> laravel::Result<()> {
    let is_new = std::fs::metadata(path)
        .and_then(|file| file.modified())
        .is_ok_and(|at| at.elapsed().unwrap_or_default() < MAX_AGE);
    if is_new {
        return Ok(());
    }
    let packed = download().await?;
    let path = path.to_owned();
    let database = task::spawn_blocking(move || install(&packed, &path)).await??;
    *slot().write().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(database));

    Ok(())
}

async fn download() -> laravel::Result<Vec<u8>> {
    let today = laravel::now().timestamp().to_zoned_datetime(TimeZone::UTC).date();
    let mut status = 0;
    // On the first day of a month, the new file can be missing.
    for month in [today, today.first_of_month().yesterday()?] {
        let url = format!("{SOURCE}-{}.mmdb.gz", month.strftime("%Y-%m"));
        let response = client::get(&url).timeout(2.minutes()).await?;
        if response.successful() {
            return Ok(response.bytes().to_vec());
        }
        status = response.status().as_u16();
    }

    Err(laravel::Error::msg(format!("DB-IP answered {status}.")))
}

/// Only a complete file that opens replaces the old one.
fn install(packed: &[u8], path: &Path) -> laravel::Result<Database> {
    let mut bytes = Vec::new();
    GzDecoder::new(packed).take(MAX_SIZE).read_to_end(&mut bytes)?;
    Reader::from_source(bytes.as_slice())?;
    let part = path.with_extension("tmp");
    std::fs::write(&part, &bytes)?;
    std::fs::rename(&part, path)?;

    Ok(Reader::from_source(bytes)?)
}

fn slot() -> &'static RwLock<Option<Arc<Database>>> {
    DATABASE.get_or_init(|| RwLock::new(open().map(Arc::new)))
}

fn current() -> Option<Arc<Database>> {
    slot().read().unwrap_or_else(PoisonError::into_inner).clone()
}

fn open() -> Option<Database> {
    let config = laravel::config();
    let plume = config.section::<Plume>();
    // The first download did not end yet.
    let path = match plume.country_file() {
        Some(path) if !Path::new(path).exists() => return None,
        Some(path) => path,
        None => plume.geoip_db.as_deref().filter(|path| !path.is_empty())?,
    };

    match Reader::open_readfile(path) {
        Ok(database) => Some(database),
        Err(error) => {
            tracing::error!(path, %error, "Could not open the location database. Visits have no location.");
            None
        }
    }
}

fn lookup(database: &Database, ip: IpAddr) -> Option<Location> {
    let record: geoip2::City<'_> = database.lookup(ip).ok()?.decode().ok()??;
    let text = |value: Option<&str>| value.unwrap_or_default().to_owned();

    Some(Location {
        country: text(record.country.iso_code),
        region: text(record.subdivisions.first().and_then(|region| region.names.english)),
        city: text(record.city.names.english),
    })
}
