use laravel::db::{self, Transaction};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    db::query!(
        tx,
        "CREATE TABLE wallet_invitations (
            id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
            wallet_id UUID NOT NULL REFERENCES wallets(id) ON DELETE CASCADE,
            email VARCHAR(255) NOT NULL CHECK (email = LOWER(BTRIM(email))),
            token_hash VARCHAR(64) NOT NULL UNIQUE,
            invited_by UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            expires_at TIMESTAMPTZ NOT NULL,
            accepted_at TIMESTAMPTZ NULL,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            CHECK (expires_at > created_at)
        )"
    )
    .statement()
    .await?;

    db::query!(
        tx,
        "CREATE INDEX idx_wallet_invitations_wallet_email ON wallet_invitations (wallet_id, email)"
    )
    .statement()
    .await?;

    db::query!(
        tx,
        "CREATE UNIQUE INDEX uq_wallet_invitations_pending ON wallet_invitations (wallet_id, email) WHERE accepted_at IS NULL"
    )
    .statement()
    .await?;

    Ok(())
}
