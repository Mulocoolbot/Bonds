use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::str::Uuid;

use crate::actions::ledger::{self, LedgerRange, TransactionFilterType};
use crate::actions::{inbound_email, invitations, wallets as wallet_actions};
use crate::models::User;

#[laravel::query]
pub struct HomeQuery {
    pub wallet: Option<Uuid>,
    #[default]
    pub range: LedgerRange,
}

pub async fn show(auth: Auth<User>, Query(query): Query<HomeQuery>) -> laravel::Result<Page> {
    let Some(user) = auth.user().await? else {
        return Ok(inertia::render("Welcome", props! {}));
    };

    let wallets = wallet_actions::list_for_user(user.id).await?;
    let active_wallet = query
        .wallet
        .and_then(|id| wallets.iter().find(|w| w.id == id))
        .or_else(|| wallets.first())
        .cloned();

    let (ledger_result, members_payload, recent_logs) = if let Some(ref active) = active_wallet {
        let ledger = ledger::query_wallet_ledger(
            active.id,
            active.initial_balance,
            query.range,
            TransactionFilterType::All,
        )
        .await?;
        let members = invitations::list_members(active.id).await?;
        let logs = inbound_email::recent_logs_for_wallet(active.id, 5).await?;
        (Some(ledger), Some(members), logs)
    } else {
        (None, None, Vec::new())
    };

    let active_role = active_wallet.as_ref().map(|w| w.role);

    Ok(inertia::render(
        "Home",
        props! {
            wallets,
            activeWallet => active_wallet,
            activeRole => active_role,
            ledger => ledger_result,
            members => members_payload,
            recentLogs => recent_logs,
        },
    ))
}
