use std::fs;
use std::path::PathBuf;

use app::models::Site;
use app::{backup, restore};
use laravel::db;
use laravel::storage;
use laravel::testing::prelude::*;

use crate::Visitor;

fn with_bucket() -> Application {
    app::testing::configure()
        .with_envs([("BACKUP_S3_BUCKET", "copies")])
        .create()
}

/// A new folder with the compressed backup of today. The second path is the database that the backup replaces.
async fn backup_of_today() -> laravel::Result<(PathBuf, PathBuf)> {
    let folder = std::env::temp_dir().join(format!("plume-test-{}", laravel::str::random(8)));
    backup::run(&folder).await?;
    let file = fs::read_dir(&folder)?.next().expect("a backup")?.path();

    Ok((file, folder.join("plume.sqlite")))
}

#[laravel::test]
async fn a_backup_waits_for_the_next_start(app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    Visitor::new(&app, &site, 1).view("/").await;
    let (file, database) = backup_of_today().await?;
    fs::write(&database, "the current data")?;

    let summary = restore::run(&file.to_string_lossy(), &database).await?;

    assert_eq!(summary.sites, 1);
    assert!(summary.last_visit.is_some());
    assert_eq!(fs::read_to_string(&database)?, "the current data");
    assert!(fs::read(restore::prepared(&database))?.starts_with(b"SQLite format 3"));
    fs::remove_dir_all(database.parent().expect("a folder"))?;

    Ok(())
}

#[laravel::test]
async fn a_file_with_damage_is_not_prepared(_app: Application) -> laravel::Result<()> {
    let (file, database) = backup_of_today().await?;
    let folder = database.parent().expect("a folder");
    let bytes = fs::read(&file)?;
    let half = folder.join("half.sqlite.gz");
    fs::write(&half, &bytes[..bytes.len() / 2])?;
    let text = folder.join("text.sqlite");
    fs::write(&text, "This is not a database.".repeat(500))?;
    let empty = folder.join("empty.sqlite");
    fs::write(&empty, "")?;

    for wrong in [&half, &text, &empty, &folder.join("missing.sqlite.gz")] {
        assert!(
            restore::run(&wrong.to_string_lossy(), &database).await.is_err(),
            "{}",
            wrong.display()
        );
    }

    let left: Vec<_> = fs::read_dir(folder)?
        .filter_map(|entry| Some(entry.ok()?.file_name().to_string_lossy().into_owned()))
        .filter(|name| name.starts_with("plume.sqlite"))
        .collect();
    assert!(left.is_empty(), "{left:?}");
    fs::remove_dir_all(folder)?;

    Ok(())
}

#[laravel::test]
async fn a_backup_of_a_newer_version_is_refused(_app: Application) -> laravel::Result<()> {
    let (file, database) = backup_of_today().await?;
    db::query!("UPDATE migrations SET migration = 'old' WHERE id = (SELECT MAX(id) FROM migrations)")
        .update()
        .await?;

    let error = restore::prepare(&file, &database).await.expect_err("an error");
    assert!(error.to_string().contains("newer version"), "{error}");
    fs::remove_dir_all(database.parent().expect("a folder"))?;

    Ok(())
}

#[laravel::test(app = with_bucket)]
async fn a_backup_comes_from_the_bucket(_app: Application) -> laravel::Result<()> {
    Site::factory().create().await?;
    let bucket = storage::fake("backups")?;
    let (file, database) = backup_of_today().await?;
    bucket.put("plume-2026-05-01.sqlite.gz", fs::read(&file)?).await?;

    let summary = restore::run("plume-2026-05-01.sqlite.gz", &database).await?;

    assert_eq!(summary.sites, 1);
    assert!(restore::prepared(&database).exists());
    assert!(!database.with_file_name("plume.sqlite.restore.download").exists());
    assert!(restore::run("plume-2026-04-01.sqlite.gz", &database).await.is_err());
    fs::remove_dir_all(database.parent().expect("a folder"))?;

    Ok(())
}
