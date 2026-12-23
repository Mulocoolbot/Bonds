use laravel::db::{self, Transaction};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    db::query!(tx, "CREATE EXTENSION IF NOT EXISTS pgcrypto")
        .statement()
        .await?;

    db::query!(
        tx,
        "CREATE TABLE users (
            id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
            name VARCHAR(120) NOT NULL,
            email VARCHAR(255) NOT NULL UNIQUE CHECK (email = LOWER(BTRIM(email))),
            email_verified_at TIMESTAMPTZ NULL,
            password_hash TEXT NOT NULL,
            remember_token VARCHAR(100) NULL,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )"
    )
    .statement()
    .await?;

    Ok(())
}
