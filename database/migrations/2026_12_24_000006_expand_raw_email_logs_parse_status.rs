use laravel::db::{self, Transaction};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    db::query!(
        tx,
        "ALTER TABLE raw_email_logs DROP CONSTRAINT IF EXISTS raw_email_logs_parse_status_check"
    )
    .statement()
    .await?;

    db::query!(
        tx,
        "ALTER TABLE raw_email_logs ALTER COLUMN parse_status TYPE VARCHAR(32)"
    )
    .statement()
    .await?;

    db::query!(
        tx,
        "ALTER TABLE raw_email_logs
        ADD CONSTRAINT raw_email_logs_parse_status_check CHECK (
            parse_status IN (
                'received',
                'parsed',
                'duplicate',
                'ignored',
                'ignored_non_transaction',
                'rejected_auth',
                'unmatched_wallet',
                'failed'
            )
        )"
    )
    .statement()
    .await?;

    Ok(())
}
