use laravel::db::{self, Transaction};

/// The last period, comparison, metric and interval of a person, as JSON. The dashboard opens with them.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    db::query!(tx, "ALTER TABLE users ADD COLUMN dashboard_view TEXT")
        .unprepared()
        .await?;

    Ok(())
}
