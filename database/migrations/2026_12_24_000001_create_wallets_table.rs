use laravel::db::{self, Transaction};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    db::query!(
        tx,
        "CREATE TABLE wallets (
            id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
            name VARCHAR(120) NOT NULL,
            owner_id UUID NOT NULL REFERENCES users(id) ON DELETE RESTRICT,
            initial_balance BIGINT NOT NULL DEFAULT 0,
            account_identifier VARCHAR(64) NULL UNIQUE,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )"
    )
    .statement()
    .await?;

    db::query!(tx, "CREATE INDEX idx_wallets_owner_id ON wallets (owner_id)")
        .statement()
        .await?;

    Ok(())
}
