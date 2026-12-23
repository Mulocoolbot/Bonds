use laravel::auth::Authenticated;
use laravel::http::NoContent;
use laravel::prelude::*;
use laravel::str::Uuid;

use crate::actions::invitations;
use crate::http::handlers::wallets;
use crate::models::{User, WalletPolicy};

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Params(wallet_id): Params<Uuid>,
) -> laravel::Result<Json<invitations::WalletMembersPayload>> {
    user.authorize(WalletPolicy::view_wallet, &wallet_id).await?;
    let payload = invitations::list_members(wallet_id).await?;

    Ok(Json(payload))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params((wallet_id, member_id)): Params<(Uuid, Uuid)>,
    request: Request,
) -> laravel::Result<Response> {
    user.authorize(WalletPolicy::remove_member, &wallet_id).await?;
    invitations::remove_member(wallet_id, member_id).await?;

    if request.wants_json() {
        return Ok(NoContent.into_response());
    }

    Ok(redirect!(wallets::show, wallet_id).into_response())
}
