use laravel::db::{self, Transaction};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    db::query!(
        tx,
        "CREATE TABLE raw_email_logs (
            id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
            wallet_id UUID NULL REFERENCES wallets(id) ON DELETE SET NULL,
            sender VARCHAR(320) NOT NULL,
            subject TEXT NOT NULL,
            raw_headers JSONB NOT NULL,
            raw_body TEXT NOT NULL,
            parse_status VARCHAR(24) NOT NULL CHECK (parse_status IN ('received', 'parsed', 'duplicate', 'ignored', 'failed')),
            parse_error TEXT NULL,
            received_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )"
    )
    .statement()
    .await?;

    db::query!(
        tx,
        "CREATE INDEX idx_raw_email_logs_wallet_received ON raw_email_logs (wallet_id, received_at DESC)"
    )
    .statement()
    .await?;

    db::query!(
        tx,
        "CREATE INDEX idx_raw_email_logs_status_received ON raw_email_logs (parse_status, received_at DESC)"
    )
    .statement()
    .await?;

    Ok(())
}
