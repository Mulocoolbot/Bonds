use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::inbound_email_webhook;

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));
    route.post("/webhooks/email/inbound", inbound_email_webhook::store);
}
