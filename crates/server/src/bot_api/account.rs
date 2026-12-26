//! `/api/account/bots`: a person mints, lists and revokes their account's bot tokens (R7858003), and reads
//! one token's health (R7863000). Each route is `AuthLevel::Active`, so a token is 403 `bot_forbidden` on
//! all four (R7858002).

use std::sync::Arc;

use jackioh_shared::bot_api::{BotScope, BotTokenHealth};
use jackioh_shared::bot_conduct::BotStanding;
use serde_json::{Value, json};

use super::store::{BotToken, BotTokenView};
use super::{mint_token, token_hash};
use crate::api::http::{
    ApiError, ApiErrorCode, ApiResult, Req, bad_request, caller_of, json, now_ms, ok_of, str, to_json,
    whole_number,
};
use crate::app::App;
use crate::config::{
    BOT_ACCOUNT_MIN_AGE_DAYS, BOT_DAY_MS, BOT_TOKEN_MAX_DAYS, BOT_TOKEN_NAME_MAX_CHARS, BOT_TOKENS_MAX,
};

fn name_of(body: &Value) -> Result<String, ApiError> {
    let name = str(body, "name")?.trim().to_string();
    if name.is_empty() || name.chars().count() > BOT_TOKEN_NAME_MAX_CHARS {
        return Err(bad_request(format!(
            "\"name\" must be 1 to {BOT_TOKEN_NAME_MAX_CHARS} characters"
        )));
    }
    Ok(name)
}

fn scopes_of(body: &Value) -> Result<Vec<BotScope>, ApiError> {
    let refused = || bad_request("\"scopes\" must list at least one known scope");
    let listed = body.get("scopes").and_then(Value::as_array).ok_or_else(refused)?;
    let mut scopes: Vec<BotScope> = listed
        .iter()
        .map(|entry| entry.as_str().and_then(BotScope::parse).ok_or_else(refused))
        .collect::<Result<_, _>>()?;
    scopes.sort();
    scopes.dedup();
    if scopes.is_empty() {
        return Err(refused());
    }
    Ok(scopes)
}

fn days_of(body: &Value) -> Result<i64, ApiError> {
    body.get("expiresInDays")
        .and_then(whole_number)
        .and_then(|days| i64::try_from(days).ok())
        .filter(|days| (1..=BOT_TOKEN_MAX_DAYS).contains(days))
        .ok_or_else(|| bad_request(format!("\"expiresInDays\" must be 1 to {BOT_TOKEN_MAX_DAYS}")))
}

/// `POST /api/account/bots`: `{ name, scopes, expiresInDays }` mints a token, answering 201 `{ token,
/// bot }`, the token's only showing. 409 while the API is not live or at `BOT_TOKENS_MAX` live tokens;
/// 403 `email_unverified` without a verified email, `forbidden` under `BOT_ACCOUNT_MIN_AGE_DAYS`.
pub async fn post_bot(app: &Arc<App>, req: Req) -> ApiResult {
    let caller = caller_of(&req)?;
    if !app.bot_api_live {
        return Err(ApiError::new(
            ApiErrorCode::Conflict,
            "Bot tokens can't be made yet.",
        ));
    }
    if !caller.user.email_verified {
        return Err(ApiError::new(
            ApiErrorCode::EmailUnverified,
            "verify your email before making a bot token",
        ));
    }
    let now = now_ms();
    if now - caller.profile.created_at < BOT_ACCOUNT_MIN_AGE_DAYS * BOT_DAY_MS {
        return Err(ApiError::new(
            ApiErrorCode::Forbidden,
            format!("an account must be {BOT_ACCOUNT_MIN_AGE_DAYS} days old to make a bot token"),
        ));
    }
    let name = name_of(&req.body)?;
    let scopes = scopes_of(&req.body)?;
    let days = days_of(&req.body)?;
    let profile_id = caller.profile.id.clone();

    let token = mint_token();
    let row = BotToken {
        id: uuid::Uuid::new_v4().to_string(),
        profile_id: profile_id.clone(),
        name,
        token_hash: token_hash(&token),
        scopes,
        created_at: now,
        expires_at: now + days * BOT_DAY_MS,
        revoked_at: None,
        last_used_at: None,
        last_ip_hash: None,
        standing: BotStanding::Probation.as_str().to_string(),
    };
    let mut tx = app.db.begin(Some(&profile_id)).await?;
    // Two mints at once count one after the other.
    tx.economy_lock_account(&profile_id).await?;
    let live = tx
        .bot_tokens_list(&profile_id)
        .await?
        .iter()
        .filter(|held| held.is_live(now))
        .count();
    if live >= BOT_TOKENS_MAX {
        return Err(ApiError::new(
            ApiErrorCode::Conflict,
            format!("an account holds at most {BOT_TOKENS_MAX} bot tokens; revoke one first"),
        ));
    }
    tx.bot_tokens_insert(&row).await?;
    tx.commit().await?;
    tracing::info!(event = "bot_api.minted", "profileId" = %profile_id, "tokenId" = %row.id);
    Ok(json(
        201,
        json!({ "token": token, "bot": to_json(&BotTokenView::from(&row))? }),
    ))
}

/// `GET /api/account/bots`: `{ bots }`, every token of the account, newest first, never a hash.
pub async fn get_bots(app: &Arc<App>, req: Req) -> ApiResult {
    let profile_id = caller_of(&req)?.profile.id.clone();
    let mut tx = app.db.begin(Some(&profile_id)).await?;
    let tokens = tx.bot_tokens_list(&profile_id).await?;
    tx.commit().await?;
    let mut bots: Vec<BotTokenView> = tokens.iter().map(BotTokenView::from).collect();
    // R7860012: only a suspension reads otherwise than it is stored, once it has ended.
    let now = now_ms();
    let mut tx = app.db.begin(None).await?;
    for bot in &mut bots {
        if BotStanding::parse(&bot.standing) == Some(BotStanding::Suspended)
            && let Some(row) = tx.bot_standing_get(&bot.id).await?
        {
            bot.standing = super::conduct::as_of(row, now).standing.as_str().to_string();
        }
    }
    tx.commit().await?;
    ok_of(&json!({ "bots": bots }))
}

/// `DELETE /api/account/bots/:id`: revokes one token, again harmlessly; 404 for one the account lacks.
pub async fn delete_bot(app: &Arc<App>, req: Req) -> ApiResult {
    let profile_id = caller_of(&req)?.profile.id.clone();
    let id = req.params.get("id").cloned().unwrap_or_default();
    let mut tx = app.db.begin(Some(&profile_id)).await?;
    let held = tx.bot_tokens_revoke(&profile_id, &id, now_ms()).await?;
    tx.commit().await?;
    if !held {
        return Err(ApiError::new(ApiErrorCode::NotFound, "no such bot token"));
    }
    ok_of(&json!({ "revoked": id }))
}

/// `GET /api/account/bots/:id/standing` (R7863000): one of the account's tokens' health, `BotTokenHealth`:
/// its standing as `GET /api/bot/v1/standing` answers it, its qualifier progress and its arena rating. 404
/// for a token the account lacks. An ended suspension reads as ended, as the token's own read does.
pub async fn get_bot_standing(app: &Arc<App>, req: Req) -> ApiResult {
    let profile_id = caller_of(&req)?.profile.id.clone();
    let id = req.params.get("id").cloned().unwrap_or_default();
    let not_found = || ApiError::new(ApiErrorCode::NotFound, "no such bot token");
    let now = now_ms();
    let held = {
        let mut tx = app.db.begin(Some(&profile_id)).await?;
        let tokens = tx.bot_tokens_list(&profile_id).await?;
        tx.commit().await?;
        tokens.into_iter().any(|token| token.id == id)
    };
    if !held {
        return Err(not_found());
    }
    super::conduct::admission(app, &id, now).await?;
    let (row, qualifier) = {
        let mut tx = app.db.begin(None).await?;
        let row = tx.bot_standing_get(&id).await?.ok_or_else(not_found)?;
        let row = super::conduct::as_of(row, now);
        let qualifier = super::arena::progress_since(&mut tx, &id, row.standing, row.standing_since).await?;
        tx.commit().await?;
        (row, qualifier)
    };
    ok_of(&BotTokenHealth {
        standing: super::conduct::standing_view(app, &row, now).await?,
        qualifier,
        arena: super::arena::rating_of(app, &id).await?,
    })
}
