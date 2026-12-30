use laravel::db::{self, Transaction};

/// The icon of each site. A row with no image tells that the site has no icon, so the server waits before it asks again.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    db::query!(
        tx,
        "CREATE TABLE favicons (
            site_id INTEGER PRIMARY KEY REFERENCES sites (id) ON DELETE CASCADE,
            image BLOB,
            kind TEXT,
            checked_at INTEGER NOT NULL
        );"
    )
    .unprepared()
    .await?;

    Ok(())
}
