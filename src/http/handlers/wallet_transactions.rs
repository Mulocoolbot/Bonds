use laravel::auth::Authenticated;
use laravel::http::{Created, NoContent};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use laravel::validation::{Sometimes, ValidRequest};

use crate::actions::ledger::{self, LedgerRange, TransactionFilterType};
use crate::actions::wallets as wallet_actions;
use crate::http::handlers::wallets;
use crate::models::{TransactionType, User, WalletPolicy};

#[laravel::query]
pub struct TransactionQuery {
    #[default]
    pub range: LedgerRange,
    #[default]
    #[serde(rename = "type")]
    pub kind: TransactionFilterType,
}

#[laravel::query]
pub struct TransactionsPageQuery {
    pub wallet: Option<Uuid>,
    #[default]
    pub range: LedgerRange,
    #[default]
    #[serde(rename = "type")]
    pub kind: TransactionFilterType,
    pub q: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct StoreTransaction {
    #[serde(rename = "type")]
    #[validate(one_of([TransactionType::Income, TransactionType::Expense]))]
    pub kind: TransactionType,
    #[validate(min_value(1), max_value(1_000_000_000_000_000))]
    pub amount: i64,
    #[validate(required, max_length(500))]
    pub description: String,
    pub transacted_at: Option<Timestamp>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateTransaction {
    #[serde(rename = "type")]
    #[validate(one_of([TransactionType::Income, TransactionType::Expense]))]
    pub kind: Sometimes<TransactionType>,
    #[validate(min_value(1), max_value(1_000_000_000_000_000))]
    pub amount: Sometimes<i64>,
    #[validate(required, max_length(500))]
    pub description: Sometimes<String>,
    pub transacted_at: Sometimes<Timestamp>,
}

pub async fn page(
    Authenticated(user): Authenticated<User>,
    Query(query): Query<TransactionsPageQuery>,
) -> laravel::Result<Page> {
    let wallets = wallet_actions::list_for_user(user.id).await?;
    let active_wallet = query
        .wallet
        .and_then(|id| wallets.iter().find(|w| w.id == id))
        .or_else(|| wallets.first())
        .cloned();

    let ledger_result = if let Some(ref active) = active_wallet {
        Some(ledger::query_wallet_ledger(active.id, active.initial_balance, query.range, query.kind).await?)
    } else {
        None
    };

    let active_role = active_wallet.as_ref().map(|w| w.role);

    Ok(inertia::render(
        "Transactions/Index",
        props! {
            wallets,
            activeWallet => active_wallet,
            activeRole => active_role,
            ledger => ledger_result,
            search => query.q.unwrap_or_default(),
        },
    ))
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Params(wallet_id): Params<Uuid>,
    Query(filters): Query<TransactionQuery>,
) -> laravel::Result<Json<ledger::LedgerQueryResult>> {
    user.authorize(WalletPolicy::view_transactions, &wallet_id).await?;
    let (wallet, _) = wallet_actions::find_for_member(user.id, wallet_id).await?;
    let result = ledger::query_wallet_ledger(wallet.id, wallet.initial_balance, filters.range, filters.kind).await?;

    Ok(Json(result))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(wallet_id): Params<Uuid>,
    input: ValidRequest<StoreTransaction>,
) -> laravel::Result<Response> {
    user.authorize(WalletPolicy::create_manual_transaction, &wallet_id)
        .await?;
    let (form, request) = input.into_parts();
    let transaction = wallet_actions::record_manual_transaction(
        user.id,
        wallet_id,
        form.kind,
        form.amount,
        form.description,
        form.transacted_at,
    )
    .await?;

    if request.wants_json() {
        return Ok(Created(transaction).into_response());
    }

    Ok(Redirect::to(format!("/transactions?wallet={wallet_id}")).into_response())
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params((wallet_id, transaction_id)): Params<(Uuid, Uuid)>,
    input: ValidRequest<UpdateTransaction>,
) -> laravel::Result<Response> {
    user.authorize(WalletPolicy::create_manual_transaction, &wallet_id)
        .await?;
    let (form, request) = input.into_parts();
    let transaction = wallet_actions::update_manual_transaction(
        user.id,
        wallet_id,
        transaction_id,
        form.kind,
        form.amount,
        form.description,
        form.transacted_at,
    )
    .await?;

    if request.wants_json() {
        return Ok(Json(transaction).into_response());
    }

    Ok(redirect!(wallets::show, wallet_id).into_response())
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params((wallet_id, transaction_id)): Params<(Uuid, Uuid)>,
    request: Request,
) -> laravel::Result<Response> {
    user.authorize(WalletPolicy::create_manual_transaction, &wallet_id)
        .await?;
    wallet_actions::delete_transaction(user.id, wallet_id, transaction_id).await?;

    if request.wants_json() {
        return Ok(NoContent.into_response());
    }

    Ok(redirect!(wallets::show, wallet_id).into_response())
}
