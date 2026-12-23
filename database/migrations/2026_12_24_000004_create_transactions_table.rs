use laravel::db::{self, Transaction};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    db::query!(
        tx,
        "CREATE TABLE transactions (
            id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
            wallet_id UUID NOT NULL REFERENCES wallets(id) ON DELETE CASCADE,
            recorded_by UUID NULL REFERENCES users(id) ON DELETE SET NULL,
            type VARCHAR(16) NOT NULL CHECK (type IN ('income', 'expense', 'adjustment')),
            amount BIGINT NOT NULL,
            description TEXT NOT NULL,
            source VARCHAR(16) NOT NULL CHECK (source IN ('manual', 'email', 'webhook')),
            external_ref VARCHAR(191) NULL UNIQUE,
            transacted_at TIMESTAMPTZ NOT NULL,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            CONSTRAINT chk_transactions_amount_sign CHECK (
                (type IN ('income', 'expense') AND amount > 0)
                OR (type = 'adjustment' AND amount <> 0)
            )
        )"
    )
    .statement()
    .await?;

    db::query!(
        tx,
        "CREATE INDEX idx_transactions_wallet_transacted ON transactions (wallet_id, transacted_at DESC, created_at DESC)"
    )
    .statement()
    .await?;

    db::query!(
        tx,
        "CREATE INDEX idx_transactions_wallet_type ON transactions (wallet_id, type)"
    )
    .statement()
    .await?;

    db::query!(
        tx,
        "CREATE INDEX idx_transactions_recorded_by ON transactions (recorded_by) WHERE recorded_by IS NOT NULL"
    )
    .statement()
    .await?;

    Ok(())
}
