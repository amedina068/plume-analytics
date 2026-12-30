//! Examines a backup and prepares it to replace the database. The server has the database open, so it cannot replace
//! the file itself. `docker/plume` moves the prepared file before the next start of the server.

use std::fs::{self, File};
use std::io::{Read, Seek};
use std::path::{Path, PathBuf};

use flate2::read::GzDecoder;
use laravel::config::database::ConnectionConfig;
use laravel::config::filesystems::LocalDisk;
use laravel::db::{self, Connection, DatabaseManager};
use laravel::storage;
use laravel::task;
use laravel::time::Timestamp;

use crate::backup;
use crate::config::plume::Plume;

const GZIP: [u8; 2] = [0x1f, 0x8b];

/// The content of a backup, so that a person can see if it is the correct one.
#[derive(Debug)]
pub struct Summary {
    pub sites: i64,
    pub last_visit: Option<Timestamp>,
}

/// The file of the database, or `None` if the database is only in memory.
pub fn database() -> Option<PathBuf> {
    let config = laravel::config();
    let url = config.section::<Plume>().database_url.as_deref()?;
    let path = url.strip_prefix("sqlite://")?.split('?').next()?;

    (!path.is_empty() && path != ":memory:").then(|| PathBuf::from(path))
}

/// The file that replaces the database at the next start. `docker/plume` has the same name.
pub fn prepared(database: &Path) -> PathBuf {
    beside(database, ".restore")
}

fn beside(database: &Path, end: &str) -> PathBuf {
    let mut path = database.as_os_str().to_owned();
    path.push(end);

    path.into()
}

/// Prepare a backup. `name` is the path of a file, or the name of a backup on the server or in the bucket.
pub async fn run(name: &str, database: &Path) -> laravel::Result<Summary> {
    let folder = backup::folder().map(PathBuf::from).unwrap_or_default();
    let local = [PathBuf::from(name), folder.join(name)]
        .into_iter()
        .find(|path| path.is_file());
    if let Some(path) = local {
        return prepare(&path, database).await;
    }

    let bucket = backup::bucket()?;
    let Some(bucket) = bucket else {
        return Err(laravel::Error::msg(format!("The backup {name} does not exist.")));
    };
    if !backup::copies(&bucket).await?.contains(name) {
        return Err(laravel::Error::msg(format!(
            "The backup {name} is not on this server and not in the bucket."
        )));
    }
    let packed = beside(database, ".restore.download");
    let (Some(parent), Some(file)) = (packed.parent(), packed.file_name()) else {
        return Err(laravel::Error::msg("The path of the database is not valid."));
    };
    let result = async {
        bucket
            .copy_to_disk_as(&storage::build(LocalDisk::new(parent))?, name, &file.to_string_lossy())
            .await?;
        prepare(&packed, database).await
    }
    .await;
    remove(&packed)?;

    result
}

/// The database does not change here. Only a complete copy with no damage gets the name that the next start uses.
pub async fn prepare(backup: &Path, database: &Path) -> laravel::Result<Summary> {
    let part = beside(database, ".restore.part");
    let unpacked = task::spawn_blocking({
        let (backup, part) = (backup.to_owned(), part.clone());
        move || unpack(&backup, &part)
    })
    .await?
    .map_err(|error| laravel::Error::msg(format!("Could not read {}: {error}.", backup.display())));
    let result = match unpacked {
        Ok(()) => examine(&part).await,
        Err(error) => Err(error),
    };
    if result.is_ok() {
        fs::rename(&part, prepared(database))?;
    } else {
        remove(&part)?;
    }

    result
}

fn remove(path: &Path) -> std::io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

fn unpack(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut input = File::open(from)?;
    let mut start = Vec::new();
    input.by_ref().take(2).read_to_end(&mut start)?;
    input.rewind()?;
    let mut output = File::create(to)?;
    if start == GZIP {
        std::io::copy(&mut GzDecoder::new(input), &mut output)?;
    } else {
        std::io::copy(&mut input, &mut output)?;
    }

    output.sync_all()
}

async fn examine(path: &Path) -> laravel::Result<Summary> {
    // A copy of the file of a live server can have the WAL mode. This mode needs two more files.
    let url = format!("sqlite://{}?mode=rw&journal_mode=delete", path.display());
    let copy = laravel::resolve::<DatabaseManager>()
        .await?
        .connect(ConnectionConfig::new(url))?;

    let state = db::query!(copy, "PRAGMA quick_check(1)").scalar::<String>().await;
    if !matches!(&state, Ok(Some(state)) if state == "ok") {
        return Err(laravel::Error::msg(
            "The file has damage, or it is not a database. Use an older backup.",
        ));
    }
    let tables = db::query!(
        copy,
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name IN ('migrations', 'sites', 'visits')"
    )
    .scalar::<i64>()
    .await?;
    if tables != Some(3) {
        return Err(laravel::Error::msg("The file is not a database of Plume."));
    }
    if is_newer(&copy).await? {
        return Err(laravel::Error::msg(
            "The backup is from a newer version of Plume. Update Plume first.",
        ));
    }

    let sites = db::query!(copy, "SELECT COUNT(*) FROM sites").scalar::<i64>().await?;
    let last = db::query!(copy, "SELECT last_at FROM visits ORDER BY id DESC LIMIT 1")
        .scalar::<i64>()
        .await?;

    Ok(Summary {
        sites: sites.unwrap_or(0),
        last_visit: last.map(Timestamp::from_second).transpose()?,
    })
}

/// A newer version adds migrations that this version does not know.
async fn is_newer(copy: &Connection) -> laravel::Result<bool> {
    let known = db::query!("SELECT migration FROM migrations")
        .select_as::<(String,)>()
        .await;
    // If the database has damage, there is nothing to compare. A person needs the backup then.
    let Ok(known) = known else {
        return Ok(false);
    };
    if known.is_empty() {
        return Ok(false);
    }
    let applied = db::query!(copy, "SELECT migration FROM migrations")
        .select_as::<(String,)>()
        .await?;

    Ok(applied.iter().any(|migration| !known.contains(migration)))
}
