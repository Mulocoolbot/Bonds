use laravel::db::{self, Transaction};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    db::query!(
        tx,
        "CREATE TABLE wallet_members (
            wallet_id UUID NOT NULL REFERENCES wallets(id) ON DELETE CASCADE,
            user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            role VARCHAR(16) NOT NULL CHECK (role IN ('owner', 'contributor')),
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            PRIMARY KEY (wallet_id, user_id)
        )"
    )
    .statement()
    .await?;

    db::query!(
        tx,
        "CREATE INDEX idx_wallet_members_user_id ON wallet_members (user_id)"
    )
    .statement()
    .await?;

    db::query!(
        tx,
        "CREATE UNIQUE INDEX uq_wallet_members_single_owner ON wallet_members (wallet_id) WHERE role = 'owner'"
    )
    .statement()
    .await?;

    Ok(())
}
