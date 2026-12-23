use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::str::Uuid;

use crate::actions::invitations;
use crate::http::handlers::wallets;
use crate::models::{User, WalletPolicy};

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params((wallet_id, invitation_id)): Params<(Uuid, Uuid)>,
    request: Request,
) -> laravel::Result<Response> {
    user.authorize(WalletPolicy::resend_invitation, &wallet_id).await?;
    let invitation = invitations::resend(&user, wallet_id, invitation_id).await?;

    if request.wants_json() {
        return Ok(Json(invitation).into_response());
    }

    Ok(redirect!(wallets::show, wallet_id).into_response())
}
