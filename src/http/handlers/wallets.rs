use laravel::auth::Authenticated;
use laravel::http::{Created, NoContent};
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::validation::{Sometimes, ValidRequest};
use serde_json::json;

use crate::actions::{self, inbound_email, invitations, ledger};
use crate::http::handlers::wallet_transactions::TransactionQuery;
use crate::models::{User, WalletPolicy};

#[laravel::input]
#[validate(authenticated)]
pub struct StoreWallet {
    #[validate(required, max_length(120))]
    pub name: String,
    #[serde(default)]
    #[validate(min_value(-1_000_000_000_000_000), max_value(1_000_000_000_000_000))]
    pub initial_balance: i64,
    #[validate(max_length(64))]
    pub account_identifier: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateWallet {
    #[validate(required, max_length(120))]
    pub name: Sometimes<String>,
    #[validate(max_length(64))]
    pub account_identifier: Sometimes<Option<String>>,
}

#[laravel::auth::page(home)]
pub async fn index(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Response> {
    let wallets = actions::wallets::list_for_user(user.id).await?;

    if request.wants_json() {
        return Ok(Json(json!({ "wallets": wallets })).into_response());
    }

    let active_wallet = wallets.first().cloned();
    let (members_payload, recent_logs, ledger_result) = if let Some(ref active) = active_wallet {
        let members = invitations::list_members(active.id).await?;
        let logs = inbound_email::recent_logs_for_wallet(active.id, 10).await?;
        let ledger = ledger::query_wallet_ledger(
            active.id,
            active.initial_balance,
            ledger::LedgerRange::OneMonth,
            ledger::TransactionFilterType::All,
        )
        .await?;
        (Some(members), logs, Some(ledger))
    } else {
        (None, Vec::new(), None)
    };

    let active_role = active_wallet.as_ref().map(|w| w.role);

    Ok(inertia::render(
        "Wallets/Index",
        props! {
            wallets,
            activeWallet => active_wallet,
            activeRole => active_role,
            membersPayload => members_payload,
            recentLogs => recent_logs,
            ledger => ledger_result,
        },
    )
    .into_response())
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    input: ValidRequest<StoreWallet>,
) -> laravel::Result<Response> {
    let (form, request) = input.into_parts();
    let wallet = actions::wallets::create(user.id, form.name, form.initial_balance, form.account_identifier).await?;

    if request.wants_json() {
        return Ok(Created(wallet).into_response());
    }

    Ok(Redirect::to(format!("/?wallet={}", wallet.id)).into_response())
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    Params(wallet_id): Params<Uuid>,
    Query(filters): Query<TransactionQuery>,
    request: Request,
) -> laravel::Result<Response> {
    user.authorize(WalletPolicy::view_wallet, &wallet_id).await?;
    let (wallet, role) = actions::wallets::find_for_member(user.id, wallet_id).await?;
    let ledger = ledger::query_wallet_ledger(wallet.id, wallet.initial_balance, filters.range, filters.kind).await?;

    if request.wants_json() {
        return Ok(Json(json!({
            "wallet": wallet,
            "role": role,
            "ledger": ledger,
        }))
        .into_response());
    }

    let wallets = actions::wallets::list_for_user(user.id).await?;
    let active_wallet = wallets.iter().find(|w| w.id == wallet.id).cloned();
    let members_payload = invitations::list_members(wallet.id).await?;
    let recent_logs = inbound_email::recent_logs_for_wallet(wallet.id, 10).await?;

    Ok(inertia::render(
        "Wallets/Index",
        props! {
            wallets,
            activeWallet => active_wallet,
            activeRole => Some(role),
            membersPayload => Some(members_payload),
            recentLogs => recent_logs,
            ledger => Some(ledger),
        },
    )
    .into_response())
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(wallet_id): Params<Uuid>,
    input: ValidRequest<UpdateWallet>,
) -> laravel::Result<Response> {
    user.authorize(WalletPolicy::update_wallet, &wallet_id).await?;
    let (form, request) = input.into_parts();
    let wallet = actions::wallets::update(user.id, wallet_id, form.name, form.account_identifier).await?;

    if request.wants_json() {
        return Ok(Json(wallet).into_response());
    }

    Ok(redirect!(show, wallet.id).into_response())
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params(wallet_id): Params<Uuid>,
    request: Request,
) -> laravel::Result<Response> {
    user.authorize(WalletPolicy::delete_wallet, &wallet_id).await?;
    actions::wallets::destroy(user.id, wallet_id).await?;

    if request.wants_json() {
        return Ok(NoContent.into_response());
    }

    Ok(redirect!(index).into_response())
}
