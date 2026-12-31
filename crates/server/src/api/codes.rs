//! Invite codes and SPEC §9.4's six-step redemption transaction, all `Tx::redeem` (one store call;
//! migration 0001 §6 in Postgres), whose ordering `db/store.rs`'s `redeem` states. §9.8's brute-force row
//! names the same mitigations.
//!
//! Kept here: R107's response floor (SQL cannot pad); R4131000's mirror of the operator's pause (no
//! failure count pauses it: steps 2 and 3 block one profile or address, never everyone); R145's distinct
//! refusals; R1310000's first rewards, paid in the activating transaction while the economy is live;
//! R2124000: a repeated `Idempotency-Key` answers what it committed (`economy::idempotency`).

use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

use crate::api::consent::consent_owed;
use crate::api::crypto::{
    canonical_invite_code, format_code, hashes_for_pepper, is_well_formed_code, normalize_code, random_code,
};
use crate::api::http::{ApiError, ApiErrorCode, ApiResult, Req, caller_of, json, lock, rate_limited};
use crate::app::App;
use crate::config::{
    CODE_ATTEMPT_WINDOW_SECONDS, CODE_ATTEMPTS_PER_PROFILE_PER_HOUR, INVITE_CODE_LENGTH, MS_PER_SECOND,
    REDEMPTION_IDENTICAL_ERROR, REDEMPTION_PAUSE_MIRROR_SECONDS, REDEMPTION_RESPONSE_FLOOR_MS,
};
use crate::db::store::{Db, InviteCode, Profile, ProfileStatus, RedeemInviteCodeInput, RedeemResult, Tx};
use crate::economy::idempotency::{RequestKey, Spent, keep, replayed};
use crate::economy::rewards::pay_starting_rewards;

// R161: single-use unless its mint says otherwise. Matches migration 0001's `max_uses ... default 1`.
pub const DEFAULT_INVITE_CODE_MAX_USES: i32 = 1;

// R145: code-dependent outcomes share one identical error; those depending only on the caller's
// account, and the rate-limit and pause refusals, are distinct as they leak nothing about the code space.
// A client branches on the `ApiError` code, never the sentence.
const RATE_LIMITED_MESSAGE: &str = "Too many invite code attempts. Try again later.";
const PAUSED_MESSAGE: &str = "Invite redemption is temporarily unavailable. Try again later.";
const ALREADY_ACTIVE_MESSAGE: &str = "This account is already active.";
const BANNED_MESSAGE: &str = "this account is banned";
const EMAIL_UNVERIFIED_MESSAGE: &str = "Verify your email address before redeeming an invite code.";
// R757000, R757001: the account owes the age screen or the terms box.
pub(crate) const CONSENT_OWED_MESSAGE: &str = "Finish setting up your account first.";

struct Limits {
    redeem_per_profile_per_hour: i64,
    redeem_window_ms: i64,
    redeem_constant_ms: u64,
    pause_mirror_ms: i64,
}

fn limits() -> Limits {
    Limits {
        redeem_per_profile_per_hour: CODE_ATTEMPTS_PER_PROFILE_PER_HOUR,
        redeem_window_ms: CODE_ATTEMPT_WINDOW_SECONDS * MS_PER_SECOND,
        redeem_constant_ms: REDEMPTION_RESPONSE_FLOOR_MS as u64,
        pause_mirror_ms: REDEMPTION_PAUSE_MIRROR_SECONDS * MS_PER_SECOND,
    }
}

/// §9.4: "...an identical error in identical time." One constructor, no `details`: every such refusal,
/// a revoked or malformed code's too (§9.8), is the same bytes. The reason stays in `code_attempts`.
fn identical_code_error() -> ApiError {
    ApiError::new(ApiErrorCode::InvalidCode, REDEMPTION_IDENTICAL_ERROR)
}

#[derive(Clone, Copy)]
pub struct MintDeps<'a> {
    pub db: &'a Db,
    pub code_pepper: &'a str,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MintInput {
    pub max_uses: Option<i32>,
    pub expires_at: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MintedCode {
    pub id: String,
    pub formatted: String,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MintError {
    #[error("{0}")]
    Invalid(String),
    #[error("{0}")]
    Store(String),
}

/// Mints one code: `INVITE_CODE_LENGTH` characters (§9.4's 80 bits over the 32-symbol alphabet), stored
/// **hashed**. The plaintext is returned once; nothing persists it.
pub async fn mint_invite_code(deps: MintDeps<'_>, input: MintInput) -> Result<MintedCode, MintError> {
    let max_uses = input.max_uses.unwrap_or(DEFAULT_INVITE_CODE_MAX_USES);
    if max_uses < 1 {
        return Err(MintError::Invalid(format!(
            "maxUses must be a positive integer (got {max_uses})"
        )));
    }

    let plain = random_code(INVITE_CODE_LENGTH as _);
    if !is_well_formed_code(&normalize_code(&plain), INVITE_CODE_LENGTH as _) {
        return Err(MintError::Invalid(format!(
            "ids.code() produced a code outside CODE_ALPHABET; {INVITE_CODE_LENGTH} symbols from §9.4's alphabet are required"
        )));
    }

    let code = InviteCode {
        id: uuid::Uuid::new_v4().to_string(),
        code_hash: hashes_for_pepper(deps.code_pepper).code(&plain),
        max_uses: i64::from(max_uses),
        uses: 0,
        revoked: false,
        expires_at: input.expires_at,
        created_at: crate::app::now_ms(),
    };
    let mut tx = deps
        .db
        .begin(None)
        .await
        .map_err(|error| MintError::Store(format!("{error:?}")))?;
    tx.codes_insert(&code)
        .await
        .map_err(|error| MintError::Store(format!("{error:?}")))?;
    tx.commit()
        .await
        .map_err(|error| MintError::Store(format!("{error:?}")))?;
    Ok(MintedCode {
        id: code.id,
        formatted: format_code(&plain),
    })
}

// The operator's pause (§9.4, R4131000)

/// R4131000: this process's mirror of the database's pause (`moderate redemption off`), the one thing
/// that refuses redemption to everyone. No failure count opens it: a guess spread over many addresses
/// cannot find an 80-bit code, and a breaker it could trip would shut sign-ups for all.
///
/// A value, not module state: `App` holds one (`app.redemption_pause`), so each test gets a fresh one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PauseState {
    pub paused_until: i64,
}

pub fn create_pause_state() -> PauseState {
    PauseState { paused_until: 0 }
}

/// Success, or a refusal as a value so it can be padded; only a store fault is raised. `Replayed` is a
/// kept answer (R2124000).
#[derive(Debug)]
pub enum RedeemOutcome {
    Ok,
    Refused(ApiError),
    Replayed { status: u16, body: Value },
}

fn redeemed_body() -> Value {
    json!({ "status": "active", "needsInviteCode": false })
}

#[derive(Debug)]
pub struct RedeemInput<'a> {
    /// The router's profile, read only for R145's refusals; `Tx::redeem` re-reads it under a row lock.
    pub profile: &'a Profile,
    pub plain_code: &'a str,
    pub ip_hash: &'a str,
    /// §9.4 step 1's "verified email", from `AuthUser.email_verified` (the auth server's
    /// `email_confirmed_at`, never a user-editable claim). R159 (`EMAIL_CONFIRMED_CACHE_TTL_MS`): how long
    /// a yes may be remembered.
    pub email_verified: bool,
    pub pause: Option<&'a Mutex<PauseState>>,
    /// The request's `Idempotency-Key` (R2124000).
    pub key: Option<&'a RequestKey>,
}

/// R2124000: a keyed redemption's kept answer, under the account's economy lock in `tx`: the answer
/// for the same key and code, a padded 422 `idempotency_key_reused` for another code, `None` if none.
async fn replay_of(
    tx: &mut Tx<'_>,
    profile_id: &str,
    key: &RequestKey,
) -> Result<Option<RedeemOutcome>, ApiError> {
    tx.economy_lock_account(profile_id).await?;
    match replayed::<Value>(tx, profile_id, Some(key)).await {
        Ok(Some(Spent::Before { status, body })) => Ok(Some(RedeemOutcome::Replayed { status, body })),
        Ok(_) => Ok(None),
        Err(error) if error.code == ApiErrorCode::IdempotencyKeyReused => {
            Ok(Some(RedeemOutcome::Refused(error)))
        }
        Err(error) => Err(error),
    }
}

pub async fn redeem_code(app: &App, input: RedeemInput<'_>) -> Result<RedeemOutcome, ApiError> {
    let own_pause = Mutex::new(create_pause_state());
    let pause = input.pause.unwrap_or(&own_pause);
    let limits = limits();
    let now = crate::app::now_ms();

    // R2124000: a kept answer comes first, ahead of the pause and R145's checks: the redemption it
    // replays activated the account.
    if let Some(key) = input.key {
        let mut tx = app.db.begin(Some(&input.profile.id)).await?;
        let outcome = replay_of(&mut tx, &input.profile.id, key).await?;
        tx.commit().await?;
        if let Some(outcome) = outcome {
            return Ok(outcome);
        }
    }

    // R4131000: the mirrored pause, before step 1: while it holds nothing is touched.
    if now < lock(pause).paused_until {
        return Ok(RedeemOutcome::Refused(ApiError::new(
            ApiErrorCode::Unavailable,
            PAUSED_MESSAGE,
        )));
    }

    // R145's three account refusals, which `Tx::redeem` answers as one `NotPending` and §9.4 requires
    // distinguishable. The store re-checks under its lock; a change in between is `NotPending`.
    let profile = input.profile;
    if matches!(profile.status, ProfileStatus::Banned) {
        return Ok(RedeemOutcome::Refused(ApiError::new(
            ApiErrorCode::AccountBanned,
            BANNED_MESSAGE,
        )));
    }
    // Not a code failure: redemption is only the pending → active step (§9.4), so an active account
    // asking again is a conflict.
    if matches!(profile.status, ProfileStatus::Active) {
        return Ok(RedeemOutcome::Refused(ApiError::new(
            ApiErrorCode::Conflict,
            ALREADY_ACTIVE_MESSAGE,
        )));
    }
    // §9.4 step 1 (R159): refused first, so an unverified caller stays out of the attempt log.
    if !input.email_verified {
        return Ok(RedeemOutcome::Refused(ApiError::new(
            ApiErrorCode::EmailUnverified,
            EMAIL_UNVERIFIED_MESSAGE,
        )));
    }
    // R757000, R757001: an account owing the age check or the terms goes back to the consent screen
    // before the attempt log, costing no try.
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    let consent = tx.consent_get(&profile.id).await?;
    tx.commit().await?;
    if consent_owed(profile, &consent) {
        return Ok(RedeemOutcome::Refused(ApiError::new(
            ApiErrorCode::ConsentOwed,
            CONSENT_OWED_MESSAGE,
        )));
    }

    // §9.4: "stored hashed". R191 fixes the reading, shared with the client's code field (NFKC, upper
    // case, separators removed, R104's alphabet and length). A code that could never exist travels as
    // `None`: §9.4 logs the attempt (step 4) before the lookup (step 5), so it must cost the same row.
    let code_hash = canonical_invite_code(input.plain_code)
        .map(|canonical| hashes_for_pepper(&app.env.code_pepper).code(&canonical));

    let mut tx = app.db.begin(Some(&profile.id)).await?;
    let result = tx
        .redeem(&RedeemInviteCodeInput {
            profile_id: profile.id.clone(),
            code_hash,
            ip_hash: input.ip_hash.to_string(),
        })
        .await?;
    // R2124000: a retry that raced its first try past the read above waited on the profile's row lock
    // and found it active; the kept answer is its answer. Read after the store's locks, in the order
    // `pay_starting_rewards` takes them.
    if let Some(key) = input.key
        && matches!(result, RedeemResult::NotPending)
        && let Some(outcome) = replay_of(&mut tx, &profile.id, key).await?
    {
        return Ok(outcome);
    }
    // R1310000: first rewards of the tracks, same transaction, while the economy is live (§14.12). The
    // starter cards are the activation's own grant (R111).
    if matches!(result, RedeemResult::Ok) && app.economy_live {
        pay_starting_rewards(&mut tx, &profile.id, now).await?;
    }
    // R2124000: the answer is kept with the activation; a refusal keeps nothing.
    if matches!(result, RedeemResult::Ok) {
        keep(&mut tx, &profile.id, input.key, &redeemed_body()).await?;
    }
    tx.commit().await?;
    // R10639000: an active account takes no guest place, the game it is in included.
    if matches!(result, RedeemResult::Ok) {
        app.seats.forget_visitor(&profile.id);
    }

    if matches!(result, RedeemResult::CircuitOpen) {
        // The database's switch (`app.settings.redemption_enabled`) is off. Mirrored for
        // `REDEMPTION_PAUSE_MIRROR_SECONDS`, so `GET /api/codes/status` says "paused" (R192) and presses
        // are refused before the store, each of which would spend a try. No alert: an operator did it.
        let mut state = lock(pause);
        state.paused_until = state.paused_until.max(now + limits.pause_mirror_ms);
    }

    Ok(outcome_for(result, &limits))
}

/// `Tx::redeem`'s result as §9.4's response. Code-dependent results collapse onto R145's one identical
/// error; the rest depend only on the caller's account or availability.
fn outcome_for(result: RedeemResult, limits: &Limits) -> RedeemOutcome {
    match result {
        RedeemResult::Ok => RedeemOutcome::Ok,
        // No longer pending under the store's lock: a concurrent redemption, a ban, or the row gone,
        // indistinguishable, so R170 fixes one answer, the conflict: the state changed.
        RedeemResult::NotPending => {
            RedeemOutcome::Refused(ApiError::new(ApiErrorCode::Conflict, ALREADY_ACTIVE_MESSAGE))
        }
        RedeemResult::EmailUnverified => RedeemOutcome::Refused(ApiError::new(
            ApiErrorCode::EmailUnverified,
            EMAIL_UNVERIFIED_MESSAGE,
        )),
        // §9.4 steps 2 and 3, not told apart: the per-IP one would say something about other accounts
        // behind the address. R192: a rate limit with its wait (the whole window, an upper bound), never
        // folded into R145's identical error.
        RedeemResult::RateLimitedProfile | RedeemResult::RateLimitedIp => {
            RedeemOutcome::Refused(rate_limited(RATE_LIMITED_MESSAGE, limits.redeem_window_ms))
        }
        RedeemResult::CircuitOpen => {
            RedeemOutcome::Refused(ApiError::new(ApiErrorCode::Unavailable, PAUSED_MESSAGE))
        }
        RedeemResult::InvalidCode => RedeemOutcome::Refused(identical_code_error()),
    }
}

// Routes

/// §9.4: "...identical time." Every redemption response is padded to one floor from `started_at`, on
/// the tokio clock, so a test with `tokio::time::pause()` measures it unwaited.
async fn pad_to(started_at: tokio::time::Instant, floor_ms: u64) {
    tokio::time::sleep_until(started_at + std::time::Duration::from_millis(floor_ms)).await;
}

/// The code as sent, the empty string included: R191 calls it malformed (R145's identical error and an
/// attempt row, after the account's checks). Only a non-string is a bad request.
fn plain_code_of(body: &Value) -> Result<String, ApiError> {
    match body.get("code") {
        Some(Value::String(value)) => Ok(value.clone()),
        _ => Err(ApiError::new(
            ApiErrorCode::BadRequest,
            "\"code\" must be a string",
        )),
    }
}

async fn redeem_for_request(
    app: &App,
    req: &Req,
    pause: &Mutex<PauseState>,
) -> Result<RedeemOutcome, ApiError> {
    // `AuthLevel::User` guarantees the caller; `Req` only types it optional.
    let caller = match caller_of(req) {
        Ok(caller) => caller,
        Err(refused) => return Ok(RedeemOutcome::Refused(refused)),
    };
    let plain_code = match plain_code_of(&req.body) {
        Ok(plain_code) => plain_code,
        Err(error) => return Ok(RedeemOutcome::Refused(error)),
    };
    let key = match RequestKey::of(app, req, "/api/codes/redeem") {
        Ok(key) => key,
        Err(error) => return Ok(RedeemOutcome::Refused(error)),
    };
    // A store fault is no code oracle: 500, logged, unpadded.
    redeem_code(
        app,
        RedeemInput {
            profile: &caller.profile,
            plain_code: &plain_code,
            ip_hash: &req.address,
            email_verified: caller.user.email_verified,
            pause: Some(pause),
            key: key.as_ref(),
        },
    )
    .await
}

/// `POST /api/codes/redeem` (`AuthLevel::User`, not `Active`: a pending account is the caller this is
/// for, §9.4: "Redeeming an invite code flips pending to active").
pub async fn redeem(app: &Arc<App>, req: Req) -> ApiResult {
    // From the first line: §9.4's "identical time" is the response's, not the lookup's.
    let started_at = tokio::time::Instant::now();
    let outcome = redeem_for_request(app, &req, &app.redemption_pause).await?;
    pad_to(started_at, limits().redeem_constant_ms).await;
    match outcome {
        RedeemOutcome::Ok => Ok(json(200, redeemed_body())),
        RedeemOutcome::Refused(error) => Err(error),
        RedeemOutcome::Replayed { status, body } => Ok(json(status, body)),
    }
}

/// `GET /api/codes/status` (`AuthLevel::User`): lets the code screen say "redemption is paused".
/// `attemptsRemaining` and `attemptsRetryAfterMs` (R192): this profile's tries left in §9.4 step 2's
/// window and the wait, its own only (the address's would leak). The `+ 1` is config.rs's reading of
/// step 2's strict "more than". Advisory: the per-IP window can refuse sooner (429).
pub async fn get_status(app: &Arc<App>, req: Req) -> ApiResult {
    let limits = limits();
    let now = crate::app::now_ms();
    let paused_until = lock(&app.redemption_pause).paused_until;
    let paused = now < paused_until;
    let since = now - limits.redeem_window_ms;
    let profile_id = req.caller.as_ref().map(|caller| caller.profile.id.clone());

    let mut attempts: i64 = 0;
    let mut attempts_retry_after_ms: i64 = 0;
    if let Some(profile_id) = profile_id.as_deref() {
        let mut tx = app.db.begin(Some(profile_id)).await?;
        attempts = tx.codes_count_attempts_by_profile(profile_id, since).await? as i64;
        let remaining = (limits.redeem_per_profile_per_hour + 1 - attempts).max(0);
        if remaining == 0 {
            let oldest = tx.codes_oldest_attempt_at_by_profile(profile_id, since).await?;
            attempts_retry_after_ms = match oldest {
                None => 0,
                Some(oldest) => (oldest + limits.redeem_window_ms - now).max(0),
            };
        }
        tx.commit().await?;
    }
    let attempts_remaining = (limits.redeem_per_profile_per_hour + 1 - attempts).max(0);

    Ok(json(
        200,
        json!({
            "redemptionEnabled": !paused,
            "retryAfterMs": if paused { paused_until - now } else { 0 },
            "attemptsRemaining": attempts_remaining,
            "attemptsRetryAfterMs": attempts_retry_after_ms,
        }),
    ))
}
