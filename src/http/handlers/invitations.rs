use laravel::auth::{Auth, Authenticated};
use laravel::hash::Password;
use laravel::http::{Created, NoContent};
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde_json::json;

use crate::actions::invitations::{self, InvitationAccountState};
use crate::http::handlers::wallets;
use crate::models::User;
use crate::support::redirect::remember_intended_url;

#[laravel::input]
#[validate(anyone)]
pub struct RegisterFromInvitation {
    #[transform(lowercase)]
    pub email: Option<String>,
    #[validate(required, max_length(120))]
    pub name: String,
    #[validate(required, password, confirmed)]
    pub password: Password,
}

pub async fn show(
    auth: Auth<User>,
    session: Session,
    Params(raw_token): Params<String>,
    request: Request,
) -> laravel::Result<Response> {
    let current_user = auth.user().await?;
    let invitation = invitations::inspect(&raw_token, current_user.as_ref()).await?;

    if invitation.account_state == InvitationAccountState::LoginRequired {
        let target = format!("/invitations/{raw_token}");
        remember_intended_url(&session, Some(&target));
    }

    if request.wants_json() {
        return Ok(Json(invitation).into_response());
    }

    Ok(inertia::render("Invitations/Accept", props! { invitation }).into_response())
}

pub async fn register_and_accept(
    auth: Auth<User>,
    Params(raw_token): Params<String>,
    input: ValidRequest<RegisterFromInvitation>,
) -> laravel::Result<Response> {
    let (form, request) = input.into_parts();
    if auth.check().await? {
        return Ok(redirect!(show, raw_token).into_response());
    }

    let (user, wallet_id) =
        invitations::register_and_accept(&raw_token, form.email.as_deref(), &form.name, &form.password).await?;
    auth.login(&user).await?;

    if request.wants_json() {
        return Ok(Created(json!({
            "wallet_id": wallet_id,
            "user_id": user.id,
        }))
        .into_response());
    }

    Ok(Redirect::to(format!("/?wallet={wallet_id}")).into_response())
}

pub async fn accept(
    Authenticated(user): Authenticated<User>,
    Params(raw_token): Params<String>,
    request: Request,
) -> laravel::Result<Response> {
    let wallet_id = invitations::accept(&user, &raw_token).await?;

    if request.wants_json() {
        return Ok(Json(json!({
            "wallet_id": wallet_id,
            "role": "contributor",
        }))
        .into_response());
    }

    Ok(Redirect::to(format!("/?wallet={wallet_id}")).into_response())
}

pub async fn decline(
    Authenticated(user): Authenticated<User>,
    Params(raw_token): Params<String>,
    request: Request,
) -> laravel::Result<Response> {
    invitations::decline(&user, &raw_token).await?;

    if request.wants_json() {
        return Ok(NoContent.into_response());
    }

    Ok(redirect!(wallets::index).into_response())
}
