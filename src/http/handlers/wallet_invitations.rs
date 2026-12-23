use laravel::auth::Authenticated;
use laravel::http::{Created, NoContent};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::validation::ValidRequest;

use crate::actions::invitations;
use crate::http::handlers::wallets;
use crate::models::{User, WalletPolicy};

#[laravel::input]
#[validate(authenticated)]
pub struct StoreInvitation {
    #[transform(lowercase)]
    #[validate(required, email)]
    pub email: String,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(wallet_id): Params<Uuid>,
    input: ValidRequest<StoreInvitation>,
) -> laravel::Result<Response> {
    user.authorize(WalletPolicy::invite_member, &wallet_id).await?;
    let (form, request) = input.into_parts();
    let invitation = invitations::create(&user, wallet_id, &form.email).await?;

    if request.wants_json() {
        return Ok(Created(invitation).into_response());
    }

    Ok(redirect!(wallets::show, wallet_id).into_response())
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params((wallet_id, invitation_id)): Params<(Uuid, Uuid)>,
    request: Request,
) -> laravel::Result<Response> {
    user.authorize(WalletPolicy::revoke_invitation, &wallet_id).await?;
    invitations::revoke(wallet_id, invitation_id).await?;

    if request.wants_json() {
        return Ok(NoContent.into_response());
    }

    Ok(redirect!(wallets::show, wallet_id).into_response())
}
