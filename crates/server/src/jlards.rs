//! Jlore Jlards on the server (SPEC §9.5, §9.12, §19; #10375): a fourth queue and room mode of the duel's own
//! pipeline, `jlards`, with a ladder of its own (R10375000). What is the mode's alone is here: its switch
//! (R10375003), which every door into a game of it asks, and the edition a match freezes (R10375001).

use std::sync::Arc;
use std::sync::atomic::Ordering;

use serde_json::{Value, json};

use crate::api::http::{ApiError, ApiErrorCode, ApiResult, Req, bad_request, json as answer};
use crate::app::App;
use crate::config::{JLARDS_ACTIONS_PER_SECOND, MATCH_ACTIONS_PER_SECOND};
use crate::db::store::QueueMode;
use crate::ranked::ladder::Ladder;

/// R10375003: `JLARDS=on`; in end-to-end mode, unless a spec closed it (R10380000).
pub fn is_open(app: &App) -> bool {
    if app.env.e2e {
        !app.jlards_closed.load(Ordering::SeqCst)
    } else {
        app.env.jlards
    }
}

/// R10375003: whether a game of `mode` may start here.
pub fn may_start(app: &App, mode: QueueMode) -> bool {
    mode != QueueMode::Jlards || is_open(app)
}

/// R10375003: what a room, a rematch or a lobby made while the mode was open meets once it is closed.
pub fn ensure_may_start(app: &App, mode: QueueMode) -> Result<(), ApiError> {
    if may_start(app, mode) {
        Ok(())
    } else {
        Err(ApiError::new(
            ApiErrorCode::Conflict,
            "Jlore Jlards is closed right now.",
        ))
    }
}

/// R10375004: the actions a seat of a match of `mode` may send in a second (R109).
pub fn actions_per_second(mode: Option<QueueMode>) -> usize {
    match mode {
        Some(QueueMode::Jlards) => JLARDS_ACTIONS_PER_SECOND,
        Some(QueueMode::Bo1 | QueueMode::Bo3 | QueueMode::Random) | None => MATCH_ACTIONS_PER_SECOND,
    }
}

/// The 400 of a body whose `mode` this server does not know, which while the mode is closed is what `jlards`
/// is too (R10375003).
pub fn unknown_mode(open: bool) -> ApiError {
    bad_request(if open {
        r#""mode" must be "bo1", "bo3", "random" or "jlards""#
    } else {
        r#""mode" must be "bo1", "bo3" or "random""#
    })
}

/// `?ladder=`, where the Jlore Jlards ladder is one the server does not know while the mode is closed
/// (R10375003), which reads as Constructed (R2778000).
pub fn ladder_asked(app: &App, req: &Req) -> Ladder {
    match Ladder::parse(req.query.get("ladder").map(String::as_str)) {
        Ladder::Jlards if !is_open(app) => Ladder::Constructed,
        ladder => ladder,
    }
}

/// `GET /api/jlards/constants` (R10375003): `{"open": true}`, and a path nothing serves while the mode is
/// closed, so a signed-out page can ask.
pub async fn get_constants(app: &Arc<App>, _req: Req) -> ApiResult {
    if !is_open(app) {
        return Err(ApiError::new(ApiErrorCode::NotFound, "no such endpoint"));
    }
    Ok(answer(200, json!({ "open": true })))
}

pub const E2E_JLARDS_PATH: &str = "/api/e2e/jlards";

/// R10380000: `{open}` closes or opens the mode, in end-to-end mode only, and answers as a path nobody serves
/// outside it.
pub async fn post_open(app: &Arc<App>, req: Req) -> ApiResult {
    if !app.env.e2e {
        return Err(ApiError::new(ApiErrorCode::NotFound, "no such endpoint"));
    }
    let open = req
        .body
        .get("open")
        .and_then(Value::as_bool)
        .ok_or_else(|| bad_request("\"open\" must be true or false"))?;
    app.jlards_closed.store(!open, Ordering::SeqCst);
    Ok(answer(200, json!({ "open": open })))
}
