//! How an account becomes active (SPEC §9.4, R10423000 to R10423004; issue #10423): a confirmed email, the age
//! check, the terms in force and Cloudflare's check that a visitor is no program. The client asks by itself once
//! the first three hold; nobody types anything.
//!
//! `POST /api/account/activate` checks in this order, so nothing of ours that would refuse spends a token: banned
//! (403), already active (200, and Cloudflare is never asked), the email, what the account owes, the operator's
//! pause, the token's shape, Cloudflare, and last `Tx::activate`, which checks the account, the pause and the
//! address's limits again under its locks. No transaction is open while Cloudflare answers.
//!
//! A device account reaches none of this: neither route is on `DEVICE_ROUTES`.

use std::sync::Arc;

use serde_json::json;

use crate::api::consent::consent_owed;
use crate::api::http::{
    ApiError, ApiErrorCode, ApiResult, Req, caller_of, log_info, now_ms, ok, rate_limited,
};
use crate::app::App;
use crate::config::{
    ACTIVATIONS_PER_ADDRESS_PER_DAY, ACTIVATIONS_PER_ADDRESS_PER_HOUR, MS_PER_DAY, MS_PER_HOUR,
};
use crate::db::store::{ActivateInput, ActivateResult, ProfileStatus};
use crate::device_accounts::turnstile;
use crate::economy::rewards::pay_starting_rewards;

/// R757000, R757001: the account owes the age screen or the terms box.
pub(crate) const CONSENT_OWED_MESSAGE: &str = "Finish setting up your account first.";

fn active() -> ApiResult {
    Ok(ok(json!({ "status": "active" })))
}

fn banned() -> ApiError {
    ApiError::new(ApiErrorCode::AccountBanned, "this account is banned")
}

fn email_unverified() -> ApiError {
    ApiError::new(
        ApiErrorCode::EmailUnverified,
        "Confirm your email address to finish signing up.",
    )
}

/// R10423003: a code of its own, so the client tells the pause from an outage.
fn paused() -> ApiError {
    ApiError::new(
        ApiErrorCode::SignUpsPaused,
        "New sign-ups are paused right now. Your account is saved; try again later.",
    )
}

/// R10423001: no keys, or no answer from Cloudflare.
fn unavailable() -> ApiError {
    ApiError::new(
        ApiErrorCode::Unavailable,
        "We couldn't run the check right now. Your account is saved; try again in a moment.",
    )
}

/// R10423002, R192: the address spent its hour or its day. The wait is the whole window, an upper bound.
fn too_many(window_ms: i64) -> ApiError {
    rate_limited(
        "Too many new accounts from this network. Your account is saved; try again later.",
        window_ms,
    )
}

/// `GET /api/account/activation` (`AuthLevel::User`): `{ siteKey, paused }`. The key is `null` while the check
/// cannot run.
pub async fn get_activation(app: &Arc<App>, _req: Req) -> ApiResult {
    let mut tx = app.db.begin(None).await?;
    let enabled = tx.new_accounts_enabled().await?;
    tx.commit().await?;
    let site_key = turnstile::activation_keys(app).map(|keys| keys.site);
    Ok(ok(json!({ "siteKey": site_key, "paused": !enabled })))
}

/// `POST /api/account/activate` (`AuthLevel::User`): `{ turnstileToken }`, answering `{ status: "active" }`. A
/// repeat answers the same and grants nothing.
pub async fn post_activate(app: &Arc<App>, req: Req) -> ApiResult {
    let caller = caller_of(&req)?;
    let profile = &caller.profile;
    match profile.status {
        ProfileStatus::Banned => return Err(banned()),
        ProfileStatus::Active => return active(),
        ProfileStatus::Pending => {}
    }
    // R159: how long a yes may be remembered.
    if !caller.user.email_verified {
        return Err(email_unverified());
    }
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    let consent = tx.consent_get(&profile.id).await?;
    let enabled = tx.new_accounts_enabled().await?;
    tx.commit().await?;
    if consent_owed(profile, &consent) {
        return Err(ApiError::new(ApiErrorCode::ConsentOwed, CONSENT_OWED_MESSAGE));
    }
    if !enabled {
        return Err(paused());
    }
    let token = turnstile::token_of(&req.body)?;
    let keys = turnstile::activation_keys(app).ok_or_else(unavailable)?;
    turnstile::pass(app, keys, &token, unavailable).await?;

    let mut tx = app.db.begin(Some(&profile.id)).await?;
    let result = tx
        .activate(&ActivateInput {
            profile_id: profile.id.clone(),
            ip_hash: req.address.clone(),
            per_hour: ACTIVATIONS_PER_ADDRESS_PER_HOUR,
            per_day: ACTIVATIONS_PER_ADDRESS_PER_DAY,
        })
        .await?;
    match result {
        ActivateResult::Ok => {
            // R1310000: the tracks' first rewards, while the economy is live (§14.12). The starter cards are the
            // activation's own grant (R111).
            if app.economy_live {
                pay_starting_rewards(&mut tx, &profile.id, now_ms()).await?;
            }
            tx.commit().await?;
            // R10639000: an active account takes no guest place, the game it is in included.
            app.seats.forget_visitor(&profile.id);
            log_info("account.activated", json!({ "profileId": profile.id }));
            active()
        }
        // The account changed while Cloudflare answered: another tab activated it, a ban, or a deletion (R170).
        ActivateResult::NotPending => {
            let now = tx.profiles_get_by_id(&profile.id).await?.map(|row| row.status);
            match now {
                Some(ProfileStatus::Active) => active(),
                Some(ProfileStatus::Banned) => Err(banned()),
                Some(ProfileStatus::Pending) | None => Err(ApiError::new(
                    ApiErrorCode::Conflict,
                    "This account changed. Reload the page.",
                )),
            }
        }
        ActivateResult::EmailUnverified => Err(email_unverified()),
        ActivateResult::Paused => Err(paused()),
        ActivateResult::RateLimitedIp => Err(too_many(MS_PER_HOUR)),
        ActivateResult::RateLimitedIpDay => Err(too_many(MS_PER_DAY)),
    }
}

/// `POST /api/codes/redeem` (`AuthLevel::None`), R10423004: the code screen of a page left open from before
/// prints this message.
pub async fn post_old_redeem(_app: &Arc<App>, _req: Req) -> ApiResult {
    Err(ApiError::new(
        ApiErrorCode::UpdateRequired,
        "JackiOh no longer needs a code. Reload the page to finish signing up.",
    ))
}
