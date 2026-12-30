use laravel::db::{self, Transaction};

/// The number of events that Plume did not store. The key has the domain and not a site, because a script can send
/// events before a person adds the site. The table has no address and no user agent.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    db::query!(
        tx,
        "CREATE TABLE rejected_events (
            day INTEGER NOT NULL,
            reason TEXT NOT NULL,
            domain TEXT NOT NULL,
            events INTEGER NOT NULL,
            PRIMARY KEY (day, reason, domain)
        ) WITHOUT ROWID;"
    )
    .unprepared()
    .await?;

    Ok(())
}
