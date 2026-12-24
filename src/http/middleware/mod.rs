mod handle_inertia_requests;

use laravel::http::middleware::Throttle;
use laravel::http::{Next, middleware};
use laravel::prelude::*;

use crate::config::rate_limit::RateLimit;

pub use handle_inertia_requests::HandleInertiaRequests;

#[derive(Clone, Copy, Debug)]
pub struct IpRateLimit {
    pub bucket: &'static str,
    pub max_per_minute: u32,
}

#[middleware]
pub async fn security_headers(request: Request, next: Next) -> Response {
    next.run(request)
        .await
        .with_header("x-content-type-options", "nosniff")
        .with_header("x-frame-options", "DENY")
        .with_header("referrer-policy", "strict-origin-when-cross-origin")
}

#[middleware]
pub async fn ip_rate_limit(request: Request, next: Next, limit: IpRateLimit) -> laravel::Result<Response> {
    if !laravel::config().section::<RateLimit>().enabled {
        return Ok(next.run(request).await);
    }

    let ip_key = request.ip_network();

    Throttle::per_minute(limit.max_per_minute)
        .bucket(limit.bucket)
        .by(ip_key)
        .handle(request, next)
        .await
}
