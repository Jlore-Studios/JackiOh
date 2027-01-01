//! Device accounts (SPEC §9.4, §9.8, issue #10417): a visitor's account with no sign-up, behind `GUEST_PLAY`. The
//! player-facing name is `Guest#n`; in code a "guest" is a lobby's second seat or a puzzle visitor.
//!
//! - `store`: `public.device_accounts`. `turnstile`: the check that a visitor is no program (R10417002).
//!
//! One is a pending profile of kind `device` and a random key the device keeps, sent as `Authorization: Device
//! <key>`; only its SHA-256 is stored (R10417000). It reaches [`DEVICE_ROUTES`] (R10417001), `/ws/match`
//! (R10418003) and `/ws/battlegrounds` (R10421003), both by [`authenticate_device_upgrade`], and nothing else.

pub mod store;
pub mod turnstile;

use std::sync::Arc;

use axum::http::HeaderMap;
use serde_json::json;

use crate::actor::ws_server::{UpgradeFailure, WS_CLOSE, offered_credential};
use crate::api::auth::ME_PATH;
use crate::api::codes::CONSENT_OWED_MESSAGE;
use crate::api::consent::{
    BIRTH_REQUIRED_MESSAGE, agreed_to_current_terms, birth_of, consent_owed, old_enough, under_age,
};
use crate::api::crypto::{hex, random_bytes};
use crate::api::http::{
    ApiError, ApiErrorCode, ApiResult, Caller, RateLimiter, Req, address_key, assert_active, bad_request,
    count_upgrade, create_rate_limiter, json, now_ms, ok, rate_limited, refuse_rate_limited, spent_account,
    str,
};
use crate::api::queue::PresenceHold;
use crate::app::App;
use crate::auth::AuthUser;
use crate::bot_api::{Via, token_hash};
use crate::config::{
    DEVICE_ACCOUNT_TOUCH_EVERY_MS, DEVICE_ACCOUNTS_PER_ADDRESS_PER_HOUR, DEVICE_KEY_PREFIX,
    DEVICE_KEY_RANDOM_BYTES, MIN_ACCOUNT_AGE_YEARS, MS_PER_HOUR, TERMS_VERSION, TURNSTILE_TOKEN_MAX_BYTES,
};
use crate::db::store::{Profile, ProfileKind, ProfileStatus, TermsSource};
use crate::env::{TURNSTILE_SECRET_KEY, TURNSTILE_SITE_KEY};
use store::DeviceAccount;
use turnstile::Verdict;

/// R10417001: every signed-in route a device account reaches, as `ROUTES` spells it. While `GUEST_PLAY` is on, a
/// pending account passes the gate on one that is `Active` too.
pub const DEVICE_ROUTES: [(&str, &str); 29] = [
    ("GET", ME_PATH),
    // R10418000: Casual.
    ("POST", "/api/queue"),
    ("DELETE", "/api/queue"),
    // R10419000: a 1v1 lobby, but not its invites; its handlers refuse the other formats.
    ("POST", "/api/lobbies"),
    ("GET", "/api/lobbies"),
    ("GET", "/api/lobbies/:code"),
    ("POST", "/api/lobbies/:code/enter"),
    ("POST", "/api/lobbies/:code/leave"),
    ("POST", "/api/lobbies/:code/remove"),
    ("POST", "/api/lobbies/:code/settings"),
    ("POST", "/api/lobbies/:code/pick"),
    ("POST", "/api/lobbies/:code/ready"),
    ("POST", "/api/lobbies/:code/start"),
    // R10419001.
    ("POST", "/api/matches/:matchId/rematch"),
    ("GET", "/api/matches/:matchId/rematch"),
    // R10421000: unranked Battlegrounds, the handler refusing the ranked queue.
    ("POST", "/api/battlegrounds/queue"),
    ("DELETE", "/api/battlegrounds/queue"),
    ("GET", "/api/battlegrounds/games/:id"),
    // R10421003: a Battlegrounds lobby, but not its invites.
    ("POST", "/api/battlegrounds/lobbies"),
    ("GET", "/api/battlegrounds/lobbies"),
    ("GET", "/api/battlegrounds/lobbies/:code"),
    ("POST", "/api/battlegrounds/lobbies/:code/join"),
    ("POST", "/api/battlegrounds/lobbies/:code/leave"),
    ("POST", "/api/battlegrounds/lobbies/:code/remove"),
    ("POST", "/api/battlegrounds/lobbies/:code/move"),
    ("POST", "/api/battlegrounds/lobbies/:code/settings"),
    ("POST", "/api/battlegrounds/lobbies/:code/bot"),
    ("POST", "/api/battlegrounds/lobbies/:code/ready"),
    ("POST", "/api/battlegrounds/lobbies/:code/start"),
];

/// R10418003: the offered subprotocol that carries a device key to a game's socket, base64url without padding after
/// this prefix; read, never echoed.
pub const WS_DEVICE_PROTOCOL_PREFIX: &str = "jackioh.device.v1.";

/// One per `App`.
pub struct DeviceAccounts {
    /// R10417003: the accounts each address made this hour.
    pub made: RateLimiter,
    pub http: reqwest::Client,
    /// `config::TURNSTILE_VERIFY_URL`; a test's own.
    pub verify_url: String,
}

impl DeviceAccounts {
    pub fn new(verify_url: impl Into<String>) -> DeviceAccounts {
        DeviceAccounts {
            made: create_rate_limiter(DEVICE_ACCOUNTS_PER_ADDRESS_PER_HOUR, MS_PER_HOUR),
            http: turnstile::client(),
            verify_url: verify_url.into(),
        }
    }
}

/// R10417002: the site key and the secret, when an account can be made.
fn open_keys(app: &App) -> Option<(&str, &str)> {
    let site = app.env.turnstile_site_key.as_deref()?;
    let secret = app.env.turnstile_secret_key.as_deref()?;
    app.env.guest_play.then_some((site, secret))
}

/// R10417002: says at boot why the switch is on and no account can be made.
pub fn log_if_closed(app: &App) {
    if !app.env.guest_play || open_keys(app).is_some() {
        return;
    }
    let missing: Vec<&str> = [
        (TURNSTILE_SITE_KEY, &app.env.turnstile_site_key),
        (TURNSTILE_SECRET_KEY, &app.env.turnstile_secret_key),
    ]
    .into_iter()
    .filter(|(_, value)| value.is_none())
    .map(|(name, _)| name)
    .collect();
    tracing::warn!(event = "device_accounts.closed", missing = %missing.join(", "));
}

/// Switched off, the router's own answer to a path it does not know.
fn ensure_on(app: &App) -> Result<(), ApiError> {
    if app.env.guest_play {
        Ok(())
    } else {
        Err(ApiError::new(ApiErrorCode::NotFound, "no such endpoint"))
    }
}

fn unavailable() -> ApiError {
    ApiError::new(
        ApiErrorCode::Unavailable,
        "Playing as a guest isn't available right now. Try again later.",
    )
}

/// `GET /api/device-accounts` (`AuthLevel::None`): `{ open, siteKey }`, the key `null` while closed.
pub async fn get_device_accounts(app: &Arc<App>, _req: Req) -> ApiResult {
    ensure_on(app)?;
    let site_key = open_keys(app).map(|(site, _)| site);
    Ok(ok(json!({ "open": site_key.is_some(), "siteKey": site_key })))
}

/// R10417003: an account counted against its address, given back unless it is made.
struct HourSlot<'a> {
    made: &'a RateLimiter,
    key: String,
    at: i64,
    kept: bool,
}

impl<'a> HourSlot<'a> {
    fn take(made: &'a RateLimiter, key: String, at: i64) -> Result<HourSlot<'a>, ApiError> {
        if !made.allow(&key, at) {
            let wait = made.retry_after_ms(&key, at);
            return Err(rate_limited(
                "too many guests from this network; try again later",
                wait,
            ));
        }
        Ok(HourSlot {
            made,
            key,
            at,
            kept: false,
        })
    }
}

impl Drop for HourSlot<'_> {
    fn drop(&mut self) {
        if !self.kept {
            self.made.give_back(&self.key, self.at);
        }
    }
}

/// `POST /api/device-accounts` (`AuthLevel::None`): `{ termsVersion, birthYear, birthMonth, turnstileToken }`
/// makes one, answering 201 `{ key, username }`, the key's only showing. The token is asked about last, so a
/// refusal of ours spends none, and the body is never logged.
pub async fn post_device_account(app: &Arc<App>, req: Req) -> ApiResult {
    ensure_on(app)?;
    let (_, secret) = open_keys(app).ok_or_else(unavailable)?;
    agreed_to_current_terms(&req.body)?;
    let birth = birth_of(&req.body)?.ok_or_else(|| bad_request(BIRTH_REQUIRED_MESSAGE))?;
    let now = now_ms();
    if !old_enough(birth, now)? {
        return Err(under_age());
    }
    let token = str(&req.body, "turnstileToken")?;
    if token.len() > TURNSTILE_TOKEN_MAX_BYTES {
        return Err(bad_request("\"turnstileToken\" is too long"));
    }

    let mut slot = HourSlot::take(&app.device_accounts.made, address_key(&req.address), now)?;
    match turnstile::check(app, secret, &token).await {
        Verdict::Passed => {}
        Verdict::Refused => {
            return Err(ApiError::new(
                ApiErrorCode::CheckFailed,
                "The check didn't pass. Try it again.",
            ));
        }
        Verdict::Unanswered(reason) => {
            tracing::warn!(event = "device_accounts.check_unanswered", reason = %reason);
            return Err(unavailable());
        }
    }

    let key = format!(
        "{DEVICE_KEY_PREFIX}{}",
        hex(&random_bytes(DEVICE_KEY_RANDOM_BYTES))
    );
    let account = DeviceAccount {
        profile_id: uuid::Uuid::new_v4().to_string(),
        key_hash: token_hash(&key),
        created_at: now,
        last_used_at: now,
    };
    let mut tx = app.db.begin(None).await?;
    let profile = tx.device_accounts_create(&account).await?;
    tx.consent_record_age(&profile.id, MIN_ACCOUNT_AGE_YEARS, now)
        .await?;
    tx.consent_record_terms(&profile.id, TERMS_VERSION, TermsSource::Signup, now)
        .await?;
    tx.commit().await?;
    slot.kept = true;
    tracing::info!(event = "device_accounts.made", profileId = %profile.id);
    Ok(json(201, json!({ "key": key, "username": profile.username() })))
}

/// The key of an `Authorization: Device <key>` header (the scheme in any case); none while the switch is off.
pub fn device_key_of(app: &App, headers: &HeaderMap) -> Option<String> {
    if !app.env.guest_play {
        return None;
    }
    let raw = headers.get("authorization")?.to_str().ok()?.trim();
    let (scheme, key) = raw.split_once(' ')?;
    let key = key.trim();
    (scheme.eq_ignore_ascii_case("device") && !key.is_empty()).then(|| key.to_string())
}

/// R10417001: 403 `device_forbidden`.
pub fn device_forbidden() -> ApiError {
    ApiError::new(
        ApiErrorCode::DeviceForbidden,
        "this needs an account; sign up to use it",
    )
}

/// R10418000: a visitor, who plays Casual, 1v1 private lobbies (R10419000) and unranked Battlegrounds (R10421000): a
/// device account, or an account that signed up and has not redeemed a code.
pub fn is_visitor(profile: &Profile) -> bool {
    profile.kind == ProfileKind::Device || profile.status == ProfileStatus::Pending
}

/// R10418000: what a visitor is told at a door that is not theirs, by who they are.
pub fn visitor_refused(profile: &Profile) -> ApiError {
    match assert_active(profile) {
        Err(refused) if profile.kind != ProfileKind::Device => refused,
        _ => device_forbidden(),
    }
}

/// R10418000: a signed-up visitor owing the age check or the terms gives them before a game. A device account gave
/// both when it was made.
pub async fn assert_visitor_agreed(app: &App, profile: &Profile) -> Result<(), ApiError> {
    if !is_visitor(profile) || profile.kind == ProfileKind::Device {
        return Ok(());
    }
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    let consent = tx.consent_get(&profile.id).await?;
    tx.commit().await?;
    if consent_owed(profile, &consent) {
        return Err(ApiError::new(ApiErrorCode::ConsentOwed, CONSENT_OWED_MESSAGE));
    }
    Ok(())
}

/// R10417001: whether a route is one a device account reaches.
pub fn is_listed(method: &str, pattern: &str) -> bool {
    DEVICE_ROUTES.contains(&(method, pattern))
}

/// R10417001: whether §9.4's gate lets this account by although it is not active: a pending one, a device
/// account among them, on a listed route.
pub fn passes_pending(guest_play: bool, listed: bool, status: ProfileStatus) -> bool {
    guest_play && listed && status == ProfileStatus::Pending
}

/// The caller a device key names, as `http::resolve_caller` resolves a session's: a spent budget is refused
/// before the store is read, `path` decides whether `Caller::me` is read, and the hold keeps its queue ticket.
/// Every key that names nobody is one 401.
pub async fn resolve_device<'a>(
    app: &'a App,
    key: &str,
    path: &str,
) -> Result<(Caller, PresenceHold<'a>), ApiError> {
    let hash = token_hash(key);
    let known_as = format!("device:{hash}");
    let now = now_ms();
    if let Some((spent, wait)) = spent_account(app, &known_as, now) {
        return Err(refuse_rate_limited(app, path, &spent, now, wait));
    }
    let known = app.known_profiles.get(&known_as);
    let held = known.as_deref().map(|id| app.queue_presence.hold(id));

    let refused = || ApiError::new(ApiErrorCode::Unauthorized, "this device key is not valid");
    let mut tx = app.db.begin(None).await?;
    let account = tx.device_accounts_by_hash(&hash).await?.ok_or_else(refused)?;
    // R10417004: a deletion that took the row first leaves nothing to touch.
    if now - account.last_used_at >= DEVICE_ACCOUNT_TOUCH_EVERY_MS
        && !tx.device_accounts_touch(&account.profile_id, now).await?
    {
        return Err(refused());
    }
    let profile = tx
        .profiles_get_by_id(&account.profile_id)
        .await?
        .ok_or_else(refused)?;
    let me = if path == ME_PATH {
        Some(Box::new(tx.me_reads(&profile.id).await?))
    } else {
        None
    };
    tx.commit().await?;
    app.known_profiles.remember(&known_as, &profile.id);
    let hold = held.unwrap_or_else(|| app.queue_presence.hold(&profile.id));
    Ok((device_caller(profile, me), hold))
}

/// R10418003: the device key a socket upgrade offers; empty when it does not decode, so it is still refused as a
/// device's.
pub fn offered_device_key(headers: &HeaderMap) -> Option<String> {
    offered_credential(headers, WS_DEVICE_PROTOCOL_PREFIX)
}

/// R10418003: the account behind an offered device key: 4401 for one that names nobody and for any while
/// `GUEST_PLAY` is off, 4429 past the account's budget (R2478000), 4403 for a banned one.
pub(crate) async fn authenticate_device_upgrade(
    app: &App,
    key: &str,
    path: &str,
) -> Result<Profile, UpgradeFailure> {
    if !app.env.guest_play {
        return Err(UpgradeFailure::refused(WS_CLOSE.unauthorized, "sign in first"));
    }
    let refused = |error: ApiError| match error.code {
        ApiErrorCode::Unauthorized => UpgradeFailure::refused(WS_CLOSE.unauthorized, &error.message),
        ApiErrorCode::RateLimited => UpgradeFailure::refused(WS_CLOSE.rate_limited, &error.message),
        _ => UpgradeFailure::Threw(error.message),
    };
    let (caller, hold) = resolve_device(app, key, path).await.map_err(refused)?;
    // A person's upgrade keeps no ticket either.
    hold.end_unheard();
    count_upgrade(app, &caller.profile.id, path).map_err(refused)?;
    assert_plays(app, &caller.profile).map_err(|error| UpgradeFailure::api(&error))?;
    Ok(caller.profile)
}

/// R10418003, R10419002: §9.4's gate as a game's socket and presence ask it: while `GUEST_PLAY` is on a visitor
/// passes, as on a listed route.
pub fn assert_plays(app: &App, profile: &Profile) -> Result<(), ApiError> {
    if passes_pending(app.env.guest_play, true, profile.status) {
        Ok(())
    } else {
        assert_active(profile)
    }
}

/// A device account's `Caller`: its `AuthUser` fails closed, as `bot_api::bot_caller`'s does.
fn device_caller(profile: Profile, me: Option<Box<crate::db::store::MeReads>>) -> Caller {
    let user = AuthUser {
        user_id: profile.user_id.clone(),
        email: None,
        email_verified: false,
        app_metadata: Default::default(),
        second_factor: false,
    };
    Caller {
        profile,
        user,
        via: Via::Device,
        me,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::http::AuthLevel;
    use crate::app::ROUTES;

    #[test]
    fn r10417001_a_pending_account_passes_wherever_a_device_account_does() {
        // A device account is pending, so one answer is both's. `true` is a listed route.
        for (guest_play, listed, status, passes) in [
            (true, true, ProfileStatus::Pending, true),
            (true, false, ProfileStatus::Pending, false),
            (false, true, ProfileStatus::Pending, false),
            (false, false, ProfileStatus::Pending, false),
            (true, true, ProfileStatus::Banned, false),
            (true, true, ProfileStatus::Active, false),
        ] {
            assert_eq!(
                passes_pending(guest_play, listed, status),
                passes,
                "{guest_play} {listed} {status}"
            );
        }
    }

    #[test]
    fn r10417001_every_listed_route_is_one_a_person_calls() {
        for (method, pattern) in DEVICE_ROUTES {
            let level = ROUTES
                .iter()
                .find(|route| (route.0, route.1) == (method, pattern))
                .map(|route| route.2);
            assert!(
                matches!(
                    level,
                    Some(AuthLevel::User | AuthLevel::Active | AuthLevel::ActiveOrGuest)
                ),
                "{method} {pattern}: {level:?}"
            );
            assert!(is_listed(method, pattern));
        }
        assert!(!is_listed("POST", ME_PATH));
    }
}
