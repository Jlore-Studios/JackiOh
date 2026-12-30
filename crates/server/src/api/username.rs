//! Username preview, claim and skip routes (SPEC §9.4, §9.1, R1432–R1435): `AuthLevel::Active`, rate-limited
//! per account (R109). The server validates usernames and tag allocation (CLAUDE.md rule 7). Usernames are
//! never logged (R1436).

use std::sync::Arc;

use serde_json::{Value, json};

use crate::api::collection::caller_profile;
use crate::api::http::{ApiError, ApiErrorCode, ApiResult, Req, bad_request, json, now_ms, str};
use crate::app::App;
use crate::config::{USERNAME_CHANGE_COOLDOWN_MS, USERNAME_CHANGE_COOLDOWN_SECONDS};
use crate::db::store::{Profile, ProfileStatus, UsernameClaim, UsernameClaimOutcome};
use crate::username::{is_named_by_login, normalize_username, parse_username, render_username, username_key};

/// Unit conversion: the cooldown is stated in seconds and said in hours.
const SECONDS_PER_HOUR: i64 = 3600;

/// R1435: a preview's `reason` while the cooldown runs ([`cooldown_message`]).
const COOLDOWN_REASON: &str = "cooldown";

/// R1435: a preview's `reason` for the name the player already has.
const UNCHANGED_REASON: &str = "unchanged";

const UNCHANGED_MESSAGE: &str = "That's already your username.";

const CHANGED_MESSAGE: &str = "the username a save would give has changed since the preview";

const NAMED_BY_LOGIN_MESSAGE: &str = "Change your name in your Jlore Studios account.";

const NOT_A_USERNAME_MESSAGE: &str = "\"username\" must be a username as a preview gave it";

/// R1435: the sentence a preview shows while the cooldown runs.
fn cooldown_message() -> String {
    format!(
        "You can change your username once every {} hours.",
        USERNAME_CHANGE_COOLDOWN_SECONDS / SECONDS_PER_HOUR
    )
}

/// R1435: when the caller may next change their username, or none when they may now. A profile that never
/// changed has no clock.
fn next_change_at(profile: &Profile, now: i64) -> Option<i64> {
    profile
        .username_changed_at
        .map(|changed_at| changed_at + USERNAME_CHANGE_COOLDOWN_MS)
        .filter(|next| *next > now)
}

/// R1435: the caller's own username as `GET /api/auth/me` and every username route answer with it: the name
/// as shown, when the next change is allowed (null while one is), and whether the prompt after activation
/// is still owed. Only ever the caller's own: no read about another player carries the last two (R1436).
pub fn own_username(profile: &Profile, now: i64) -> Value {
    json!({
        "name": profile.username(),
        "nextChangeAt": next_change_at(profile, now),
        "promptOwed": profile.status == ProfileStatus::Active && !profile.username_prompted,
    })
}

fn cooldown_preview(next_change_at: i64) -> Value {
    json!({
        "ok": false,
        "reason": COOLDOWN_REASON,
        "message": cooldown_message(),
        "nextChangeAt": next_change_at,
    })
}

/// R10222006: a player of the Jlore Studios login is named there, for every site at once.
fn named_here(profile: &Profile) -> Result<(), ApiError> {
    if is_named_by_login(&profile.username_key) {
        return Err(ApiError::new(ApiErrorCode::Conflict, NAMED_BY_LOGIN_MESSAGE));
    }
    Ok(())
}

/// R1435: a username preview against cooldown, filter (R1432, R1433), tag availability (R1434) and the
/// current username.
async fn preview(app: &App, profile: &Profile, raw: &str, now: i64) -> Result<Value, ApiError> {
    if let Some(next_change_at) = next_change_at(profile, now) {
        return Ok(cooldown_preview(next_change_at));
    }
    let base = match normalize_username(raw) {
        Ok(base) => base,
        Err(refusal) => {
            return Ok(json!({ "ok": false, "reason": refusal.code(), "message": refusal.message() }));
        }
    };
    let key = username_key(&base);
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    let tag = tx.profiles_username_tag_for(&profile.id, &key).await?;
    tx.commit().await?;
    let username = render_username(&base, tag);
    if username == profile.username() {
        return Ok(json!({ "ok": false, "reason": UNCHANGED_REASON, "message": UNCHANGED_MESSAGE }));
    }
    Ok(json!({ "ok": true, "base": base, "username": username, "tagged": tag.is_some() }))
}

fn refused(code: ApiErrorCode, message: impl Into<String>, preview: Value) -> ApiError {
    ApiError::with_details(code, message, preview)
}

/// `GET /api/username/preview?name=…` (R1435): always 200, a refused name is a verdict, not an error. An
/// empty or missing `name` is previewed as typed, too short.
pub async fn get_preview(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    named_here(&profile)?;
    let raw = req.query.get("name").map(String::as_str).unwrap_or("");
    Ok(json(200, preview(app, &profile, raw, now_ms()).await?))
}

/// `PUT /api/username`: claims the username as previewed (R1435). 200 `{ username }` with it, 400 on invalid
/// shape, 409 on conflict or cooldown. Saving the name the caller already has is a 200 no-op that writes
/// nothing: `{ username, preview }`, `preview` the cooldown verdict while the clock runs and the unchanged
/// verdict otherwise.
pub async fn put_username(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    named_here(&profile)?;
    let sent = str(&req.body, "username")?;
    let Some((base, expected_tag)) = parse_username(&sent) else {
        return Err(bad_request(NOT_A_USERNAME_MESSAGE));
    };
    let now = now_ms();
    let stored = match normalize_username(base) {
        Ok(stored) => stored,
        Err(refusal) => {
            return Err(refused(
                ApiErrorCode::BadRequest,
                refusal.message(),
                json!({ "ok": false, "reason": refusal.code(), "message": refusal.message() }),
            ));
        }
    };
    if stored != base {
        return Err(refused(
            ApiErrorCode::Conflict,
            CHANGED_MESSAGE,
            preview(app, &profile, base, now).await?,
        ));
    }
    if render_username(&stored, expected_tag) == profile.username() {
        // Saving the name the caller already has writes nothing and starts no clock: the verdict is built from
        // the profile, never by previewing `base` again, which would offer a tagged default's bare base.
        let verdict = match next_change_at(&profile, now) {
            Some(next_change_at) => cooldown_preview(next_change_at),
            None => json!({ "ok": false, "reason": UNCHANGED_REASON, "message": UNCHANGED_MESSAGE }),
        };
        return Ok(json(
            200,
            json!({ "username": own_username(&profile, now), "preview": verdict }),
        ));
    }
    let claim = UsernameClaim {
        profile_id: profile.id.clone(),
        key: username_key(&stored),
        base: stored,
        expected_tag,
        at: now,
        cooldown_ms: USERNAME_CHANGE_COOLDOWN_MS,
    };
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    match tx.profiles_claim_username(&claim).await? {
        UsernameClaimOutcome::Claimed { .. } => {
            let saved = tx.profiles_get_by_id(&profile.id).await?;
            tx.commit().await?;
            let saved =
                saved.ok_or_else(|| ApiError::internal("the profile that claimed a username is gone"))?;
            Ok(json(200, json!({ "username": own_username(&saved, now) })))
        }
        UsernameClaimOutcome::Cooldown { next_change_at } => {
            drop(tx);
            Err(refused(
                ApiErrorCode::Conflict,
                cooldown_message(),
                cooldown_preview(next_change_at),
            ))
        }
        UsernameClaimOutcome::Changed { .. } => {
            drop(tx);
            Err(refused(
                ApiErrorCode::Conflict,
                CHANGED_MESSAGE,
                preview(app, &profile, base, now).await?,
            ))
        }
    }
}

/// `POST /api/username/skip` (R1435): answers the prompt after activation and keeps the name; 200
/// `{ username }`. Idempotent.
pub async fn post_skip(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    tx.profiles_answer_username_prompt(&profile.id).await?;
    let answered = tx.profiles_get_by_id(&profile.id).await?;
    tx.commit().await?;
    let answered =
        answered.ok_or_else(|| ApiError::internal("the profile that skipped the prompt is gone"))?;
    Ok(json(
        200,
        json!({ "username": own_username(&answered, now_ms()) }),
    ))
}
