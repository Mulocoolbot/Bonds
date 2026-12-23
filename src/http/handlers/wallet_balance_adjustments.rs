use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::validation::ValidRequest;

use crate::actions::wallets as wallet_actions;
use crate::models::{User, WalletPolicy};

#[laravel::input]
#[validate(authenticated)]
pub struct AdjustBalanceInput {
    #[validate(min_value(-1_000_000_000_000_000), max_value(1_000_000_000_000_000))]
    pub target_balance: i64,
    #[validate(max_length(500))]
    pub note: Option<String>,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(wallet_id): Params<Uuid>,
    input: ValidRequest<AdjustBalanceInput>,
) -> laravel::Result<Response> {
    user.authorize(WalletPolicy::adjust_balance, &wallet_id).await?;
    let (form, request) = input.into_parts();
    let outcome = wallet_actions::adjust_balance(user.id, wallet_id, form.target_balance, form.note).await?;

    if request.wants_json() {
        return Ok(Json(outcome).into_response());
    }

    Ok(Redirect::to(format!("/?wallet={wallet_id}")).into_response())
}
