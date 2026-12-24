use std::time::Duration;

use laravel::db;
use laravel::prelude::*;
use serde_json::json;

const DB_CHECK_TIMEOUT: Duration = Duration::from_secs(2);

pub async fn show() -> Response {
    match tokio::time::timeout(DB_CHECK_TIMEOUT, db::query!("SELECT 1").scalar::<i32>()).await {
        Ok(Ok(Some(1))) => Json(json!({ "status": "ok", "db": "ok" })).into_response(),
        _ => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({ "status": "degraded", "db": "error" })),
        )
            .into_response(),
    }
}
