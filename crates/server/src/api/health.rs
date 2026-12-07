//! The deploy probes, `GET /healthz` and `GET /readyz`.
//!
//! Both are `AuthLevel::None`. The Worker's daily cron requests `/readyz` (apps/edge/src/index.ts's
//! `scheduled`): it answers 200 only once the store answers `select 1`, as the lazy pool hides a
//! database lost after boot. The Worker compares `/healthz`'s `x-deployed-commit` with its own, to
//! restart a container on an older image. A stopped background loop is an alert, not a failed probe.

use std::sync::Arc;
use std::time::Duration;

use axum::http::HeaderValue;
use axum::response::Response;
use serde_json::json;

use crate::api::catalog::DEPLOYED_COMMIT_HEADER;
use crate::api::http::{ApiError, ApiErrorCode, ApiResult, Req, ok};
use crate::app::App;
use crate::config::READINESS_PROBE_TIMEOUT_MS;

/// Both probes' answer: `{ status, version }` and `x-deployed-commit`, as `GET /api/catalog` (R163).
fn alive(app: &App) -> Response {
    let mut response = ok(json!({ "status": "ok", "version": app.catalog.version }));
    if let Some(commit) = &app.catalog.commit
        && let Ok(value) = HeaderValue::from_str(commit)
    {
        response.headers_mut().insert(DEPLOYED_COMMIT_HEADER, value);
    }
    response
}

/// `GET /healthz`: liveness. Never touches the store: 200 with the database down.
pub async fn get_healthz(app: &Arc<App>, _req: Req) -> ApiResult {
    Ok(alive(app))
}

/// `GET /readyz`: readiness. 503 `unavailable` until the store answers `select 1` within
/// `READINESS_PROBE_TIMEOUT_MS`. The store's error is logged, never sent.
pub async fn get_readyz(app: &Arc<App>, _req: Req) -> ApiResult {
    let wait = Duration::from_millis(u64::try_from(READINESS_PROBE_TIMEOUT_MS).unwrap_or(0));
    let failure = match tokio::time::timeout(wait, app.db.ping()).await {
        Ok(Ok(())) => return Ok(alive(app)),
        Ok(Err(error)) => error.to_string(),
        Err(_) => format!("no answer within {READINESS_PROBE_TIMEOUT_MS} ms"),
    };
    tracing::warn!(event = "server.not_ready", message = %failure);
    Err(ApiError::new(
        ApiErrorCode::Unavailable,
        "the database is not answering",
    ))
}
