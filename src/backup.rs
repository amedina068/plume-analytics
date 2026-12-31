//! Copies of the database. SQLite writes a complete copy while the server runs.

use std::collections::BTreeSet;
use std::fs::File;
use std::path::Path;

use flate2::Compression;
use flate2::write::GzEncoder;
use laravel::config::database::ConnectionConfig;
use laravel::config::filesystems::LocalDisk;
use laravel::db::{self, DatabaseManager};
use laravel::storage::{self, Disk};
use laravel::stream::TryStreamExt;
use laravel::task;
use laravel::time::civil::Date;

use crate::config::filesystems::BACKUPS;
use crate::config::plume::Plume;

const PREFIX: &str = "plume-";
/// The copies of version 0.1.0. They sort before the new copies, so the server deletes them first.
const OLD_PREFIX: &str = "birdhide-";
/// The number of daily copies in the backup folder, if `BACKUP_KEEP` is not set.
const KEEP: usize = 7;

pub async fn write(path: &Path) -> laravel::Result<()> {
    if path.exists() {
        return Err(laravel::Error::msg(format!(
            "The file {} already exists.",
            path.display()
        )));
    }
    let written = copy(path).await;
    if written.is_err() {
        // A partial copy can have the salts.
        let _ = std::fs::remove_file(path);
    }

    written
}

async fn copy(path: &Path) -> laravel::Result<()> {
    let target = path.to_string_lossy().into_owned();
    db::query!("VACUUM INTO {target}").statement().await?;
    // With a salt and an address, a reader of the copy can calculate the ID of a visitor. A session has the addresses that
    // the person opened, for example an invitation that still works. The copy must not have salts or sessions.
    let copy = laravel::resolve::<DatabaseManager>()
        .await?
        .connect(ConnectionConfig::new(format!("sqlite://{target}?journal_mode=delete")))?;
    db::query!(
        copy,
        "PRAGMA secure_delete = ON; DELETE FROM salts; DELETE FROM sessions;"
    )
    .unprepared()
    .await?;

    Ok(())
}

fn compress(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut output = GzEncoder::new(File::create(to)?, Compression::fast());
    std::io::copy(&mut File::open(from)?, &mut output)?;

    output.finish()?.sync_all()
}

/// The folder of `BACKUP_DIR`, or `None` when the server makes no daily backup.
pub fn folder() -> Option<String> {
    let config = laravel::config();

    config
        .section::<Plume>()
        .backup_dir
        .clone()
        .filter(|folder| !folder.is_empty())
}

/// Write the copy of today to `BACKUP_DIR`, delete the oldest copies, and do the same in the bucket.
pub async fn run_due() -> laravel::Result<()> {
    let Some(folder) = folder() else {
        return Ok(());
    };

    let folder = Path::new(&folder);
    run(folder).await?;
    if let Some(bucket) = bucket()? {
        copy_to(&bucket, folder).await?;
    }

    Ok(())
}

pub async fn run(folder: &Path) -> laravel::Result<()> {
    let day = laravel::now().timestamp().strftime("%Y-%m-%d").to_string();
    let path = folder.join(format!("{PREFIX}{day}.sqlite.gz"));
    if path.exists() {
        return Ok(());
    }
    std::fs::create_dir_all(folder)?;
    // A stopped server can leave a part of a file. Only a complete copy gets the final name.
    let part = folder.join("part.tmp");
    if part.exists() {
        std::fs::remove_file(&part)?;
    }
    let packed = folder.join("part.gz.tmp");
    let made = pack(&part, &packed, &path).await;
    let _ = std::fs::remove_file(&part);
    if made.is_err() {
        let _ = std::fs::remove_file(&packed);
    }
    made?;

    let mut copies: Vec<_> = std::fs::read_dir(folder)?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| is_copy(&path.file_name().unwrap_or_default().to_string_lossy()))
        .collect();
    copies.sort();
    for old in copies.iter().rev().skip(keep()) {
        std::fs::remove_file(old)?;
    }

    Ok(())
}

async fn pack(part: &Path, packed: &Path, path: &Path) -> laravel::Result<()> {
    write(part).await?;
    task::spawn_blocking({
        let (part, packed) = (part.to_owned(), packed.to_owned());
        move || compress(&part, &packed)
    })
    .await??;
    std::fs::rename(packed, path)?;

    Ok(())
}

/// The bucket of `BACKUP_S3_BUCKET`, or `None` when the server has no bucket.
pub fn bucket() -> laravel::Result<Option<Disk>> {
    let config = laravel::config();
    let name = config.section::<Plume>().backup_bucket.as_deref().unwrap_or_default();
    if name.is_empty() {
        return Ok(None);
    }

    storage::disk(BACKUPS).map(Some)
}

/// Copy the newest backups to the bucket, and delete the older ones there. A backup in the bucket never changes. If
/// the disk of the server is lost, the empty database of a new server cannot replace the good backup of the same day.
pub async fn copy_to(bucket: &Disk, folder: &Path) -> laravel::Result<()> {
    let local = storage::build(LocalDisk::new(folder))?;
    let here = copies(&local).await?;
    let there = copies(bucket).await?;
    let all: BTreeSet<_> = here.union(&there).collect();
    let newest: BTreeSet<_> = all.into_iter().rev().take(keep()).collect();

    for name in &here {
        if newest.contains(name) && !there.contains(name) {
            local.copy_to_disk(bucket, name).await?;
        }
    }
    for name in &there {
        if !newest.contains(name) {
            bucket.delete(name).await?;
        }
    }

    Ok(())
}

/// The names of the backups on a disk, with the oldest first.
pub async fn copies(disk: &Disk) -> laravel::Result<BTreeSet<String>> {
    let files: Vec<String> = disk.files("").try_collect().await?;

    Ok(files.into_iter().filter(|name| is_copy(name)).collect())
}

pub fn is_copy(name: &str) -> bool {
    (name.starts_with(PREFIX) || name.starts_with(OLD_PREFIX))
        && (name.ends_with(".sqlite") || name.ends_with(".sqlite.gz"))
}

/// The day in the name of a daily backup.
pub fn day(name: &str) -> Option<Date> {
    let name = name.strip_prefix(PREFIX).or_else(|| name.strip_prefix(OLD_PREFIX))?;

    name.split('.').next()?.parse().ok()
}

fn keep() -> usize {
    laravel::config().section::<Plume>().backup_keep.unwrap_or(KEEP).max(1)
}
