//! What the login tells us (R10222002), and the two things a player's own request asks of it.

use std::sync::Arc;

use serde_json::json;

use super::{Person, Standing};
use crate::api::auth::remove_player;
use crate::api::http::{ApiError, ApiErrorCode, ApiResult, Req, bad_request, caller_of, now_ms, ok};
use crate::app::App;
use crate::auth::Auth;
use crate::social::no_content;

/// `POST /api/jlore/notice`: the login's word that something about a person changed, each with the person
/// as they are now. 204 once it is done, and for a person or a version we have no use for. Anything else and
/// the login sends it again until it is.
pub async fn post_notice(app: &Arc<App>, req: Req) -> ApiResult {
    let Auth::Amplify(auth) = &app.auth else {
        return Err(not_here());
    };
    let Some(login) = &auth.login else {
        return Err(not_here());
    };
    if !login.wrote(&req.headers, &req.raw, now_ms()) {
        return Err(ApiError::new(
            ApiErrorCode::Unauthorized,
            "not signed by the login",
        ));
    }
    let person = Person::parse(&req.body["person"]).ok_or_else(|| bad_request("no person"))?;
    let kind = req.body["type"].as_str().unwrap_or_default();
    if person.standing == Standing::Deleted {
        let Some(user_id) = auth.accounts.player_of(&person.jlore_id).await? else {
            return Ok(no_content());
        };
        // A game still going on refuses this, as it does a player's own deletion, and the notice comes again.
        remove_player(app, &user_id).await?;
        tracing::info!(event = "jlore.notice", kind, "erased");
        return Ok(no_content());
    }
    if let Some(user_id) = auth.accounts.heard(&person).await? {
        auth.forget_sessions(&user_id);
        if person.standing != Standing::Active {
            crate::social::watch::revoke_watcher(app, &user_id);
        }
        tracing::info!(event = "jlore.notice", kind, standing = person.standing.as_str());
    }
    Ok(no_content())
}

fn not_here() -> ApiError {
    ApiError::new(ApiErrorCode::NotFound, "no such endpoint")
}

/// `POST /api/jlore/address` (`AuthLevel::User`): asks the login whether the caller has an address of their
/// own by now, which becoming active needs (R10222003). 200 `{ emailVerified }`.
pub async fn post_address(app: &Arc<App>, req: Req) -> ApiResult {
    let user = &caller_of(&req)?.user;
    let verified = user.email_verified || app.auth.look_for_address(&user.user_id).await?;
    Ok(ok(json!({ "emailVerified": verified })))
}
