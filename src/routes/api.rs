use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::inbound_email_webhook;
use crate::http::middleware::{IpRateLimit, ip_rate_limit};

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));
    route
        .post("/webhooks/email/inbound", inbound_email_webhook::store)
        .middleware(ip_rate_limit(IpRateLimit {
            bucket: "inbound_webhook",
            max_per_minute: 60,
        }));
}
