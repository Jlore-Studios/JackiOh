//! The Bot API (SPEC §9.14, #7858): a token acts as its account through `/api/bot/v1`, within its scopes.
//!
//! - `store`: `public.bot_tokens`. `account`: minting, listing and revoking, a person's session only.
//! - `facade`: the `/api/bot/v1` routes, each `AuthLevel::Bot(scope)` in `ROUTES`.
//! - `seat`: a token's seat on the match socket (#7859): its subprotocol, its upgrade and its conduct.
//! - `conduct`: its conduct standing (#7860): judged after each game, applied, and answered.
//! - `arena` and `arena_store`: the qualifier and the Bot Arena (#7861): its matches, queue and ladder.
//! - `people` and `people_store`: bots meeting people (#7862): the human-facing queues, ranked, friend
//!   challenges and Report bot.
//!
//! A token is `BOT_TOKEN_PREFIX` and hex; only its SHA-256 is stored (R7858000). `resolve_bot` gives
//! every refused token one 401 in one time (R7858001).

pub mod account;
pub mod arena;
pub mod arena_store;
pub mod conduct;
pub mod facade;
pub mod people;
pub mod people_store;
pub mod seat;
pub mod store;

use axum::http::HeaderMap;
use jackioh_shared::bot_api::BotScope;
use sha2::{Digest, Sha256};

use crate::api::crypto::{hex, random_bytes};
use crate::api::http::{ApiError, ApiErrorCode, Caller, Req, caller_of, now_ms};
use crate::app::App;
use crate::auth::AuthUser;
use crate::config::{
    BOT_AUTH_RESPONSE_FLOOR_MS, BOT_TOKEN_PREFIX, BOT_TOKEN_RANDOM_BYTES, BOT_TOKEN_TOUCH_EVERY_MS,
};
use store::BotToken;

/// Who a request acts for: a person's session, a bot token of that person's account, or a device account
/// (R10417000).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Via {
    Person,
    Bot { token_id: String, scopes: Vec<BotScope> },
    Device,
}

tokio::task_local! {
    static ACTING_TOKEN: String;
}

/// The token whose request this task serves, which `Db::begin` stamps on every transaction.
pub fn acting_token() -> Option<String> {
    ACTING_TOKEN.try_with(Clone::clone).ok()
}

/// Runs `work` as `token_id`'s request.
pub async fn acting_as<F: std::future::Future>(token_id: String, work: F) -> F::Output {
    ACTING_TOKEN.scope(token_id, work).await
}

/// A fresh token: the prefix, then `BOT_TOKEN_RANDOM_BYTES` random bytes in hex.
pub fn mint_token() -> String {
    format!("{BOT_TOKEN_PREFIX}{}", hex(&random_bytes(BOT_TOKEN_RANDOM_BYTES)))
}

/// What the store keeps of a token: its SHA-256, lower-case hex.
pub fn token_hash(token: &str) -> String {
    hex(&Sha256::digest(token.as_bytes()))
}

/// The credentials of an `Authorization: Bot <token>` header (the scheme in any case).
pub fn bot_token_of(headers: &HeaderMap) -> Option<String> {
    let raw = headers.get("authorization")?.to_str().ok()?.trim();
    let (scheme, token) = raw.split_once(' ')?;
    let token = token.trim();
    (scheme.eq_ignore_ascii_case("bot") && !token.is_empty()).then(|| token.to_string())
}

/// R7858002: 403 `bot_forbidden`.
pub fn bot_forbidden(message: impl Into<String>) -> ApiError {
    ApiError::new(ApiErrorCode::BotForbidden, message)
}

/// R7858001: the one answer to every token that does not pass.
pub fn token_refused() -> ApiError {
    ApiError::new(ApiErrorCode::Unauthorized, "this bot token is not valid")
}

/// The caller of a `Bot` route and the token it acts as; a person's session is [`token_refused`].
pub fn route_caller(req: &Req) -> Result<(&Caller, &str), ApiError> {
    let caller = caller_of(req)?;
    match &caller.via {
        Via::Bot { token_id, .. } => Ok((caller, token_id.as_str())),
        Via::Person | Via::Device => Err(token_refused()),
    }
}

/// The account a `Bot` route's caller acts for and its token's id, as [`route_caller`] reads them.
pub fn token_of(req: &Req) -> Result<(String, String), ApiError> {
    let (caller, token_id) = route_caller(req)?;
    Ok((caller.profile.id.clone(), token_id.to_string()))
}

/// R7858001: the caller of a `Bot` route. A missing, unknown, revoked or expired token, or any while
/// the API is not live, is [`token_refused`] after `BOT_AUTH_RESPONSE_FLOOR_MS` from the start.
pub async fn resolve_bot(app: &App, headers: &HeaderMap, address: &str) -> Result<Caller, ApiError> {
    let started = tokio::time::Instant::now();
    let presented = bot_token_of(headers).unwrap_or_default();
    match live_token(app, &presented, address).await? {
        Some((profile, token)) => Ok(bot_caller(profile, &token)),
        None => Err(refused_after_floor(started).await),
    }
}

/// R7858001: [`token_refused`], once `BOT_AUTH_RESPONSE_FLOOR_MS` has passed since `started`.
pub async fn refused_after_floor(started: tokio::time::Instant) -> ApiError {
    let floor = std::time::Duration::from_millis(BOT_AUTH_RESPONSE_FLOOR_MS as u64);
    tokio::time::sleep_until(started + floor).await;
    token_refused()
}

/// The live token `presented` names and its account, touched; `None` for any that does not pass. Always one
/// hash and one lookup, so the refusals cost alike.
pub(crate) async fn live_token(
    app: &App,
    presented: &str,
    address: &str,
) -> Result<Option<(crate::db::store::Profile, BotToken)>, ApiError> {
    let hash = token_hash(presented);
    let now = now_ms();
    let mut tx = app.db.begin(None).await?;
    let found = tx.bot_tokens_by_hash(&hash).await?;
    let Some(token) = found.filter(|token| app.bot_api_live && token.is_live(now)) else {
        tx.commit().await?;
        return Ok(None);
    };
    let Some(profile) = tx.profiles_get_by_id(&token.profile_id).await? else {
        tx.commit().await?;
        return Ok(None);
    };
    let mut past_hour_limit = false;
    if token
        .last_used_at
        .is_none_or(|at| now - at >= BOT_TOKEN_TOUCH_EVERY_MS)
    {
        tx.bot_tokens_touch(&token.id, now, address).await?;
        // R7860010: the refusals counted since, written with the touch.
        past_hour_limit = conduct::flush_hour(app, &mut tx, &token.id, now).await?;
    }
    tx.commit().await?;
    if past_hour_limit {
        conduct::reassess(app, &token.id, now).await;
    }
    Ok(Some((profile, token)))
}

/// A bot's `Caller`: its `AuthUser` fails closed (no verified email, no second factor, no claims).
pub(crate) fn bot_caller(profile: crate::db::store::Profile, token: &BotToken) -> Caller {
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
        via: Via::Bot {
            token_id: token.id.clone(),
            scopes: token.scopes.clone(),
        },
        me: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_token_is_its_prefix_and_hex_and_hashes_to_sha256() {
        let token = mint_token();
        assert!(token.starts_with(BOT_TOKEN_PREFIX));
        assert_eq!(token.len(), BOT_TOKEN_PREFIX.len() + 2 * BOT_TOKEN_RANDOM_BYTES);
        assert_ne!(token, mint_token());
        assert_eq!(
            token_hash("abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn only_the_bot_scheme_names_a_token() {
        let mut headers = HeaderMap::new();
        headers.insert("authorization", "bOt jkb_1".parse().expect("a header"));
        assert_eq!(bot_token_of(&headers).as_deref(), Some("jkb_1"));
        headers.insert("authorization", "Bearer jkb_1".parse().expect("a header"));
        assert_eq!(bot_token_of(&headers), None);
        headers.insert("authorization", "Bot ".parse().expect("a header"));
        assert_eq!(bot_token_of(&headers), None);
    }
}
