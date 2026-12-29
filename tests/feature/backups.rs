use std::fs;
use std::path::PathBuf;

use laravel::Application;
use laravel::storage;

fn with_bucket() -> Application {
    app::testing::configure()
        .with_envs([("BACKUP_S3_BUCKET", "copies")])
        .create()
}

fn folder_with(names: &[&str]) -> laravel::Result<PathBuf> {
    let folder = std::env::temp_dir().join(format!("plume-test-{}", laravel::str::random(8)));
    fs::create_dir_all(&folder)?;
    for name in names {
        fs::write(folder.join(name), "local")?;
    }

    Ok(folder)
}

#[laravel::test(app = with_bucket)]
async fn the_bucket_gets_the_missing_backups(_app: Application) -> laravel::Result<()> {
    let bucket = storage::fake("backups")?;
    bucket.put("plume-2026-05-02.sqlite.gz", "bucket").await?;
    bucket.put("notes.txt", "mine").await?;
    let folder = folder_with(&[
        "plume-2026-05-01.sqlite.gz",
        "plume-2026-05-02.sqlite.gz",
        "part.gz.tmp",
    ])?;

    app::backup::copy_to(&bucket, &folder).await?;

    bucket.assert_contents("plume-2026-05-01.sqlite.gz", "local").await;
    // A new server with an empty database must not replace the good backup of the same day.
    bucket.assert_contents("plume-2026-05-02.sqlite.gz", "bucket").await;
    bucket.assert_contents("notes.txt", "mine").await;
    bucket.assert_missing("part.gz.tmp").await;
    fs::remove_dir_all(&folder)?;

    Ok(())
}

#[laravel::test(app = with_bucket)]
async fn the_bucket_keeps_seven_backups(_app: Application) -> laravel::Result<()> {
    let bucket = storage::fake("backups")?;
    for day in 2..=8 {
        bucket
            .put(&format!("plume-2026-05-{day:02}.sqlite.gz"), "bucket")
            .await?;
    }
    bucket.put("birdhide-2026-12-01.sqlite", "bucket").await?;
    let folder = folder_with(&["plume-2026-05-01.sqlite.gz", "plume-2026-05-09.sqlite.gz"])?;

    app::backup::copy_to(&bucket, &folder).await?;

    let copies: Vec<_> = app::backup::copies(&bucket).await?.into_iter().collect();
    assert_eq!(copies.len(), 7);
    assert_eq!(copies[0], "plume-2026-05-03.sqlite.gz");
    assert_eq!(copies[6], "plume-2026-05-09.sqlite.gz");
    fs::remove_dir_all(&folder)?;

    Ok(())
}
