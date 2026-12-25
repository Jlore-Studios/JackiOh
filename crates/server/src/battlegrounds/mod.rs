//! The Battlegrounds mode's server (docs/battlegrounds.md). R9249050: each handler starts with [`ensure_open`].

use std::sync::Arc;

use serde_json::json;

use crate::api::http::{ApiError, ApiErrorCode, ApiResult, Req, json};
use crate::app::App;

/// R9249050: whether players can open the mode: `BATTLEGROUNDS=on`, or end-to-end mode.
pub fn is_open(app: &App) -> bool {
    app.env.battlegrounds || app.env.e2e
}

/// R9249050: a closed mode's refusal, the router's own answer to a path it does not know.
pub fn ensure_open(app: &App) -> Result<(), ApiError> {
    if is_open(app) {
        Ok(())
    } else {
        Err(ApiError::new(ApiErrorCode::NotFound, "no such endpoint"))
    }
}

/// `GET /api/battlegrounds/constants`, public (R9249051): what a page needs before it has a lobby.
pub async fn get_constants(app: &Arc<App>, _req: Req) -> ApiResult {
    ensure_open(app)?;
    Ok(json(200, json!({ "open": true })))
}
