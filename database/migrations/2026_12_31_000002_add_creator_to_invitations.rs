use laravel::db::{self, Transaction};

/// The administrator who created the invitation. It goes away with this person.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    db::query!(
        tx,
        "ALTER TABLE invitations ADD COLUMN created_by INTEGER REFERENCES users (id) ON DELETE CASCADE"
    )
    .unprepared()
    .await?;

    Ok(())
}
