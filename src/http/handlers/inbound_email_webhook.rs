use laravel::prelude::*;

use crate::actions::inbound_email::{self, InboundEmailPayload, InboundWebhookOutcome};
use crate::config::superbank::Superbank;
use crate::support::webhook_auth::verify_webhook_signature;

pub async fn store(request: Request) -> laravel::Result<Json<InboundWebhookOutcome>> {
    let raw_body = request.content().or_abort(400)?;
    let signature = request.header("x-bonds-signature");
    let timestamp = request.header("x-bonds-timestamp");

    let config = laravel::config().section::<Superbank>().clone();
    verify_webhook_signature(
        &config.webhook_secret,
        signature,
        timestamp,
        raw_body,
        laravel::now().timestamp().as_second(),
        config.max_skew_seconds,
    )?;

    let payload: InboundEmailPayload =
        serde_json::from_slice(raw_body).map_err(|_| laravel::abort_with(422, "Invalid JSON payload"))?;

    let outcome = inbound_email::process(payload, &config).await?;
    Ok(Json(outcome))
}
