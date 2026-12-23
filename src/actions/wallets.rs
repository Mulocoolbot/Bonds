use laravel::db;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use laravel::validation::{Sometimes, invalid};
use serde::Serialize;

use crate::actions::ledger::{self, TransactionRecord};
use crate::models::{TransactionType, WalletRole};
use crate::services::bank_parser::text::strip_html_to_plain_text;
use crate::support::DomainError;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, db::FromRow)]
pub struct WalletRecord {
    pub id: Uuid,
    pub name: String,
    pub owner_id: Uuid,
    pub initial_balance: i64,
    pub account_identifier: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct WalletSummary {
    pub id: Uuid,
    pub name: String,
    pub owner_id: Uuid,
    pub initial_balance: i64,
    pub account_identifier: Option<String>,
    pub role: WalletRole,
    pub current_balance: i64,
    pub total_income: i64,
    pub total_expense: i64,
    pub total_adjustment: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AdjustBalanceOutcome {
    pub wallet_id: Uuid,
    pub previous_balance: i64,
    pub current_balance: i64,
    pub delta: i64,
    pub transaction: Option<TransactionRecord>,
}

#[derive(Debug, db::FromRow)]
struct WalletMemberRow {
    id: Uuid,
    name: String,
    owner_id: Uuid,
    initial_balance: i64,
    account_identifier: Option<String>,
    created_at: Timestamp,
    updated_at: Timestamp,
    role: String,
}

#[derive(Debug, db::FromRow)]
struct WalletAggregateRow {
    id: Uuid,
    name: String,
    owner_id: Uuid,
    initial_balance: i64,
    account_identifier: Option<String>,
    role: String,
    total_income: i64,
    total_expense: i64,
    total_adjustment: i64,
    created_at: Timestamp,
    updated_at: Timestamp,
}

#[derive(Debug, db::FromRow)]
struct LockedWalletRow {
    initial_balance: i64,
}

fn parse_role(role: &str) -> WalletRole {
    match role {
        "owner" => WalletRole::Owner,
        _ => WalletRole::Contributor,
    }
}

fn kind_to_sql(kind: TransactionType) -> &'static str {
    match kind {
        TransactionType::Income => "income",
        TransactionType::Expense => "expense",
        TransactionType::Adjustment => "adjustment",
    }
}

fn map_wallet_unique_err(err: laravel::Error) -> laravel::Error {
    if db::is_unique_violation(&err) {
        DomainError::DuplicateAccountIdentifier.into()
    } else {
        err
    }
}

pub async fn find_for_member(user_id: Uuid, wallet_id: Uuid) -> laravel::Result<(WalletRecord, WalletRole)> {
    let row = db::query!(
        "SELECT w.id, w.name, w.owner_id, w.initial_balance, w.account_identifier, w.created_at, w.updated_at, wm.role
        FROM wallets w
        INNER JOIN wallet_members wm ON wm.wallet_id = w.id
        WHERE w.id = {wallet_id} AND wm.user_id = {user_id}"
    )
    .select_one_as::<WalletMemberRow>()
    .await?
    .ok_or(DomainError::WalletNotFound)?;

    let role = parse_role(&row.role);
    let wallet = WalletRecord {
        id: row.id,
        name: row.name,
        owner_id: row.owner_id,
        initial_balance: row.initial_balance,
        account_identifier: row.account_identifier,
        created_at: row.created_at,
        updated_at: row.updated_at,
    };

    Ok((wallet, role))
}

pub async fn list_for_user(user_id: Uuid) -> laravel::Result<Vec<WalletSummary>> {
    let rows = db::query!(
        "SELECT
            w.id,
            w.name,
            w.owner_id,
            w.initial_balance,
            w.account_identifier,
            wm.role,
            COALESCE(t.total_income, 0)::BIGINT AS total_income,
            COALESCE(t.total_expense, 0)::BIGINT AS total_expense,
            COALESCE(t.total_adjustment, 0)::BIGINT AS total_adjustment,
            w.created_at,
            w.updated_at
        FROM wallets w
        INNER JOIN wallet_members wm ON wm.wallet_id = w.id
        LEFT JOIN (
            SELECT
                wallet_id,
                SUM(amount) FILTER (WHERE type = 'income')::BIGINT AS total_income,
                SUM(amount) FILTER (WHERE type = 'expense')::BIGINT AS total_expense,
                SUM(amount) FILTER (WHERE type = 'adjustment')::BIGINT AS total_adjustment
            FROM transactions
            GROUP BY wallet_id
        ) t ON t.wallet_id = w.id
        WHERE wm.user_id = {user_id}
        ORDER BY w.created_at DESC, w.id DESC"
    )
    .select_as::<WalletAggregateRow>()
    .await?;

    let mut summaries = Vec::with_capacity(rows.len());
    for row in rows {
        let current_balance = ledger::calculate_balance(
            row.initial_balance,
            row.total_income,
            row.total_expense,
            row.total_adjustment,
        )?;
        summaries.push(WalletSummary {
            id: row.id,
            name: row.name,
            owner_id: row.owner_id,
            initial_balance: row.initial_balance,
            account_identifier: row.account_identifier,
            role: parse_role(&row.role),
            current_balance,
            total_income: row.total_income,
            total_expense: row.total_expense,
            total_adjustment: row.total_adjustment,
            created_at: row.created_at,
            updated_at: row.updated_at,
        });
    }

    Ok(summaries)
}

pub async fn create(
    owner_id: Uuid,
    name: String,
    initial_balance: i64,
    account_identifier: Option<String>,
) -> laravel::Result<WalletRecord> {
    let now = laravel::now().timestamp();

    db::transaction(async |tx| {
        let wallet = db::query!(
            tx,
            "INSERT INTO wallets (name, owner_id, initial_balance, account_identifier, created_at, updated_at)
            VALUES ({name}, {owner_id}, {initial_balance}, {account_identifier}, {now}, {now})
            RETURNING id, name, owner_id, initial_balance, account_identifier, created_at, updated_at"
        )
        .select_one_as::<WalletRecord>()
        .await
        .map_err(map_wallet_unique_err)?
        .ok_or_else(|| laravel::Error::msg("Failed to create wallet"))?;

        db::query!(
            tx,
            "INSERT INTO wallet_members (wallet_id, user_id, role, created_at)
            VALUES ({wallet.id}, {owner_id}, 'owner', {now})"
        )
        .insert()
        .await?;

        Ok(wallet)
    })
    .await
}

pub async fn update(
    user_id: Uuid,
    wallet_id: Uuid,
    name: Sometimes<String>,
    account_identifier: Sometimes<Option<String>>,
) -> laravel::Result<WalletRecord> {
    let (current, role) = find_for_member(user_id, wallet_id).await?;
    if role != WalletRole::Owner {
        return Err(DomainError::OwnerRequired.into());
    }

    let next_name = match name {
        Sometimes::Present(value) => value,
        Sometimes::Missing => current.name,
    };
    let next_identifier = match account_identifier {
        Sometimes::Present(value) => value,
        Sometimes::Missing => current.account_identifier,
    };
    let now = laravel::now().timestamp();

    let updated = db::query!(
        "UPDATE wallets
        SET name = {next_name}, account_identifier = {next_identifier}, updated_at = {now}
        WHERE id = {wallet_id}
        RETURNING id, name, owner_id, initial_balance, account_identifier, created_at, updated_at"
    )
    .select_one_as::<WalletRecord>()
    .await
    .map_err(map_wallet_unique_err)?
    .ok_or(DomainError::WalletNotFound)?;

    Ok(updated)
}

pub async fn destroy(user_id: Uuid, wallet_id: Uuid) -> laravel::Result<()> {
    let (_, role) = find_for_member(user_id, wallet_id).await?;
    if role != WalletRole::Owner {
        return Err(DomainError::OwnerRequired.into());
    }

    db::query!("DELETE FROM wallets WHERE id = {wallet_id}")
        .delete()
        .await?;

    Ok(())
}

pub async fn adjust_balance(
    user_id: Uuid,
    wallet_id: Uuid,
    target_balance: i64,
    note: Option<String>,
) -> laravel::Result<AdjustBalanceOutcome> {
    let now = laravel::now().timestamp();
    let description = note
        .map(|s| strip_html_to_plain_text(&s))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Penyesuaian saldo".to_owned());

    db::transaction(async |tx| {
        // Lock the wallet row so concurrent adjustments serialize delta calculation.
        let locked = db::query!(
            tx,
            "SELECT w.initial_balance
            FROM wallets w
            INNER JOIN wallet_members wm ON wm.wallet_id = w.id
            WHERE w.id = {wallet_id} AND wm.user_id = {user_id}
            FOR UPDATE OF w"
        )
        .select_one_as::<LockedWalletRow>()
        .await?
        .ok_or(DomainError::WalletNotFound)?;

        let current_balance =
            ledger::balance_in_tx(tx, wallet_id, locked.initial_balance).await?;
        let delta = target_balance
            .checked_sub(current_balance)
            .ok_or(DomainError::BalanceOverflow)?;

        if delta == 0 {
            return Ok(AdjustBalanceOutcome {
                wallet_id,
                previous_balance: current_balance,
                current_balance,
                delta: 0,
                transaction: None,
            });
        }

        let record = db::query!(
            tx,
            "INSERT INTO transactions (wallet_id, recorded_by, type, amount, description, source, transacted_at, created_at)
            VALUES ({wallet_id}, {user_id}, 'adjustment', {delta}, {description}, 'manual', {now}, {now})
            RETURNING id, wallet_id, recorded_by, type, amount, description, source, external_ref, transacted_at, created_at"
        )
        .select_one_as::<TransactionRecord>()
        .await?
        .ok_or_else(|| laravel::Error::msg("Failed to record balance adjustment"))?;

        Ok(AdjustBalanceOutcome {
            wallet_id,
            previous_balance: current_balance,
            current_balance: target_balance,
            delta,
            transaction: Some(record),
        })
    })
    .await
}

pub async fn record_manual_transaction(
    user_id: Uuid,
    wallet_id: Uuid,
    kind: TransactionType,
    amount: i64,
    description: String,
    transacted_at: Option<Timestamp>,
) -> laravel::Result<TransactionRecord> {
    find_for_member(user_id, wallet_id).await?;

    let clean_description = strip_html_to_plain_text(&description);
    if clean_description.is_empty() {
        invalid!(description => "Deskripsi transaksi tidak boleh kosong.");
    }

    let kind_sql = kind_to_sql(kind);
    let now = laravel::now().timestamp();
    let tx_at = transacted_at.unwrap_or(now);

    db::query!(
        "INSERT INTO transactions (wallet_id, recorded_by, type, amount, description, source, transacted_at, created_at)
        VALUES ({wallet_id}, {user_id}, {kind_sql}, {amount}, {clean_description}, 'manual', {tx_at}, {now})
        RETURNING id, wallet_id, recorded_by, type, amount, description, source, external_ref, transacted_at, created_at"
    )
    .select_one_as::<TransactionRecord>()
    .await?
    .ok_or_else(|| laravel::Error::msg("Failed to record transaction"))
}

pub async fn update_manual_transaction(
    user_id: Uuid,
    wallet_id: Uuid,
    transaction_id: Uuid,
    kind: Sometimes<TransactionType>,
    amount: Sometimes<i64>,
    description: Sometimes<String>,
    transacted_at: Sometimes<Timestamp>,
) -> laravel::Result<TransactionRecord> {
    find_for_member(user_id, wallet_id).await?;

    let current = db::query!(
        "SELECT id, wallet_id, recorded_by, type, amount, description, source, external_ref, transacted_at, created_at
        FROM transactions
        WHERE id = {transaction_id} AND wallet_id = {wallet_id}"
    )
    .select_one_as::<TransactionRecord>()
    .await?
    .ok_or(DomainError::TransactionNotFound)?;

    let next_kind = match kind {
        Sometimes::Present(value) => kind_to_sql(value).to_owned(),
        Sometimes::Missing => current.kind,
    };
    let next_amount = match amount {
        Sometimes::Present(value) => value,
        Sometimes::Missing => current.amount,
    };
    let next_description = match description {
        Sometimes::Present(value) => {
            let clean = strip_html_to_plain_text(&value);
            if clean.is_empty() {
                invalid!(description => "Deskripsi transaksi tidak boleh kosong.");
            }
            clean
        }
        Sometimes::Missing => current.description,
    };
    let next_transacted_at = match transacted_at {
        Sometimes::Present(value) => value,
        Sometimes::Missing => current.transacted_at,
    };

    db::query!(
        "UPDATE transactions
        SET type = {next_kind}, amount = {next_amount}, description = {next_description}, transacted_at = {next_transacted_at}
        WHERE id = {transaction_id} AND wallet_id = {wallet_id}
        RETURNING id, wallet_id, recorded_by, type, amount, description, source, external_ref, transacted_at, created_at"
    )
    .select_one_as::<TransactionRecord>()
    .await?
    .ok_or(DomainError::TransactionNotFound.into())
}

pub async fn delete_transaction(user_id: Uuid, wallet_id: Uuid, transaction_id: Uuid) -> laravel::Result<()> {
    find_for_member(user_id, wallet_id).await?;

    let deleted = db::query!(
        "DELETE FROM transactions
        WHERE id = {transaction_id} AND wallet_id = {wallet_id}"
    )
    .delete()
    .await?;

    if deleted == 0 {
        return Err(DomainError::TransactionNotFound.into());
    }

    Ok(())
}
