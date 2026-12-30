use std::fs::{self, File};
use std::io::{self, Write};
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use flate2::write::GzDecoder;
use laravel::http::client::{self, StreamedResponse};
use laravel::prelude::*;
use laravel::stream::TryStreamExt;
use laravel::task;
use laravel::time::tz::TimeZone;

use super::mmdb::Database;
use crate::config::plume::Plume;

#[derive(Debug, Default)]
pub struct Location {
    pub country: String,
    pub region: String,
    pub city: String,
}

/// The free databases of DB-IP, with the license CC BY 4.0. The pages with countries must have a link to DB-IP.
const SOURCE: &str = "https://download.db-ip.com/free/dbip";
/// DB-IP publishes a new file each month.
const MAX_AGE: Duration = Duration::from_hours(31 * 24);
/// The city database has 125 MB.
const MAX_SIZE: u64 = 300 * 1024 * 1024;
/// The free space for the city database. During a download, the disk has the old file and the new file, and the
/// events also need space.
const MIN_SPACE: u64 = 500 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Edition {
    Countries,
    /// The countries, the regions and the cities.
    Cities,
}

impl Edition {
    fn of(database: &Database) -> Self {
        if database.kind().to_lowercase().contains("country") {
            Self::Countries
        } else {
            Self::Cities
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Countries => "country",
            Self::Cities => "city",
        }
    }
}

/// The open database. The server opens the file again after it changes.
static OPEN: Mutex<Option<(Source, Arc<Database>)>> = Mutex::new(None);

#[derive(PartialEq)]
struct Source {
    path: PathBuf,
    modified: SystemTime,
    size: u64,
}

impl Source {
    fn of(path: &str) -> io::Result<Self> {
        let file = fs::metadata(path)?;

        Ok(Self {
            path: path.into(),
            modified: file.modified()?,
            size: file.len(),
        })
    }
}

/// Cloudflare knows more addresses than a free database, so its country has priority.
pub async fn locate(request: &Request, ip: IpAddr) -> laravel::Result<Location> {
    let found = task::spawn_blocking(move || lookup(ip)).await?.unwrap_or_default();

    Ok(match cloudflare_country(request, ip) {
        Some(country) if country != found.country => Location {
            country,
            ..Location::default()
        },
        _ => found,
    })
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
pub fn check(path: &str) -> io::Result<Edition> {
    Database::open(Path::new(path)).map(|database| Edition::of(&database))
}

/// The dashboard tells the person why the lists of regions and cities are empty.
pub fn has_cities() -> bool {
    database().is_some_and(|database| Edition::of(&database) == Edition::Cities)
}

/// The locations come from the file of DB-IP. Then the dashboard must have a link to DB-IP.
pub fn uses_db_ip() -> bool {
    laravel::config().section::<Plume>().downloaded_file().is_some()
}

/// Download the location database if the server needs a new one.
pub async fn run_due() -> laravel::Result<()> {
    let config = laravel::config();
    let plume = config.section::<Plume>();
    let Some(path) = plume.downloaded_file() else {
        if let Some(path) = plume.location_file()
            && let Err(error) = check(path)
        {
            tracing::error!(path, %error, "Could not open the location database. Visits have no location.");
        }

        return Ok(());
    };
    if let Err(error) = update(Path::new(path), plume.geoip_cities).await {
        tracing::warn!(
            %error,
            "Could not download the location database. The server tries again in one hour. \
             To stop the download, set GEOIP_DOWNLOAD to an empty value."
        );
    }

    Ok(())
}

/// If the download fails, the server keeps the file that it has.
pub async fn update(path: &Path, cities: bool) -> laravel::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let part = path.with_extension("tmp");
    // The server can stop in the middle of a download.
    if part.exists() {
        fs::remove_file(&part)?;
    }
    let installed = Database::open(path).ok().map(|database| Edition::of(&database));
    let is_new = fs::metadata(path)
        .and_then(|file| file.modified())
        .is_ok_and(|at| at.elapsed().unwrap_or_default() < MAX_AGE);
    let has_space = free_space(path)? >= MIN_SPACE;
    let Some(edition) = due(installed, is_new, cities, has_space)? else {
        return Ok(());
    };
    if cities && edition == Edition::Countries {
        tracing::warn!("The disk has less than 500 MB of free space, so the server downloads only the countries.");
    }

    let result = install(download(edition).await?, &part, path).await;
    if result.is_err() && part.exists() {
        fs::remove_file(&part)?;
    }

    result
}

/// The database to download now. A server with little free space uses the countries, but it does not lose the cities
/// that it has.
fn due(installed: Option<Edition>, is_new: bool, cities: bool, has_space: bool) -> laravel::Result<Option<Edition>> {
    let edition = if cities && (has_space || installed == Some(Edition::Cities)) {
        Edition::Cities
    } else {
        Edition::Countries
    };
    if is_new && installed == Some(edition) {
        return Ok(None);
    }
    if edition == Edition::Cities && !has_space {
        return Err(laravel::Error::msg(
            "The disk has less than 500 MB of free space, so the server keeps the old city database.",
        ));
    }

    Ok(Some(edition))
}

fn free_space(path: &Path) -> io::Result<u64> {
    let folder = path.parent().filter(|folder| !folder.as_os_str().is_empty());
    let disk = rustix::fs::statvfs(folder.unwrap_or(Path::new(".")))?;

    Ok(disk.f_bavail.saturating_mul(disk.f_frsize))
}

async fn download(edition: Edition) -> laravel::Result<StreamedResponse> {
    let today = laravel::now().timestamp().to_zoned_datetime(TimeZone::UTC).date();
    let mut status = 0;
    // On the first day of a month, the new file can be missing.
    for month in [today, today.first_of_month().yesterday()?] {
        let url = format!("{SOURCE}-{}-lite-{}.mmdb.gz", edition.name(), month.strftime("%Y-%m"));
        let response = client::get(&url).stream().await?;
        if response.successful() {
            return Ok(response);
        }
        status = response.status().as_u16();
    }

    Err(laravel::Error::msg(format!("DB-IP answered {status}.")))
}

/// The file goes to the disk in small parts, because it is too large for the memory of a small server. Only a complete
/// file that opens replaces the old one.
async fn install(response: StreamedResponse, part: &Path, path: &Path) -> laravel::Result<()> {
    let mut chunks = response.chunks();
    let mut file = GzDecoder::new(File::create(part)?);
    while let Some(chunk) = chunks.try_next().await? {
        file = task::spawn_blocking(move || unpack(file, &chunk)).await??;
    }

    let (part, path) = (part.to_owned(), path.to_owned());
    task::spawn_blocking(move || {
        file.finish()?.sync_all()?;
        Database::open(&part)?;
        fs::rename(&part, &path)
    })
    .await??;

    Ok(())
}

fn unpack(mut file: GzDecoder<File>, chunk: &[u8]) -> io::Result<GzDecoder<File>> {
    file.write_all(chunk)?;
    if file.get_ref().metadata()?.len() > MAX_SIZE {
        return Err(io::Error::other("the file is too large"));
    }

    Ok(file)
}

fn database() -> Option<Arc<Database>> {
    let config = laravel::config();
    // During the first download, the server has no file.
    let source = Source::of(config.section::<Plume>().location_file()?).ok()?;
    let mut open = OPEN.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((known, database)) = &*open
        && *known == source
    {
        return Some(database.clone());
    }

    let database = Arc::new(Database::open(&source.path).ok()?);
    *open = Some((source, database.clone()));

    Some(database)
}

fn lookup(ip: IpAddr) -> Option<Location> {
    let database = database()?;
    let mut record = database.find(ip).ok()??;
    let mut text = |path: &[&str]| record.text(path).ok().flatten().unwrap_or_default();
    let city = text(&["city", "names", "en"]);

    Some(Location {
        country: text(&["country", "iso_code"]),
        region: text(&["subdivisions", "names", "en"]),
        // DB-IP adds the district to large cities, for example `Mexico City (Polanco)`.
        city: city.split(" (").next().unwrap_or_default().to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::Edition::{Cities, Countries};
    use super::due;

    #[test]
    fn a_small_disk_keeps_the_database_that_it_has() {
        let next = |installed, is_new, cities, has_space| due(installed, is_new, cities, has_space).ok();

        assert_eq!(next(None, false, true, true), Some(Some(Cities)));
        assert_eq!(next(Some(Countries), true, true, true), Some(Some(Cities)));
        assert_eq!(next(Some(Cities), true, true, true), Some(None));
        assert_eq!(next(Some(Cities), false, true, true), Some(Some(Cities)));

        assert_eq!(next(None, false, true, false), Some(Some(Countries)));
        assert_eq!(next(Some(Countries), true, true, false), Some(None));
        assert_eq!(next(Some(Cities), true, true, false), Some(None));
        assert_eq!(next(Some(Cities), false, true, false), None);

        assert_eq!(next(Some(Cities), true, false, true), Some(Some(Countries)));
        assert_eq!(next(Some(Countries), true, false, true), Some(None));
    }
}
