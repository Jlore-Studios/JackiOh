//! The news an account may claim a reward from (SPEC §14.13), kept by `economy::news`. A caller sees
//! only its own claims (§14).

use std::sync::Arc;

use crate::api::collection::caller_profile;
use crate::api::http::{ApiError, ApiErrorCode, ApiResult, Req, json};
use crate::app::{App, now_ms};
use crate::economy::idempotency::RequestKey;
use crate::economy::news::{board, claim_all_news_once, claim_news_once, posts_live_from};

/// The route a claim's `Idempotency-Key` is kept under (R2124000).
const CLAIM_ROUTE: &str = "/api/news/:newsId/claim";

/// Claim all's, as `CLAIM_ROUTE`.
const CLAIM_ALL_ROUTE: &str = "/api/news/claim-all";

/// R2875000: the refusal while `ECONOMY_LIVE` is off.
fn not_live() -> ApiError {
    ApiError::new(ApiErrorCode::Conflict, "News rewards can't be claimed yet.")
}

/// `GET /api/news` (`AuthLevel::Active`): `{ news }`, live entries ([[R2875001]]) and dashboard posts
/// ([[R3074003]]), each marked `claimed` ([[R2875002]]). A read: no turn, no lock.
pub async fn get_news(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let now = now_ms();
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    let claimed = tx.economy_news_claims_get(&profile.id).await?;
    let posts = tx.admin_posts_standing(posts_live_from(now), now).await?;
    tx.commit().await?;
    Ok(json(200, board(&app.news, &posts, &claimed, now)))
}

/// `POST /api/news/:newsId/claim` (`AuthLevel::Active`): [`claim_news_once`] ([[R2875000]]), with an
/// optional `Idempotency-Key` hashing the entry (R2124000), in the spend turn (R2378000); answers as
/// `GET /api/news`. 409, writing nothing, while the economy is off.
pub async fn post_claim_news(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    if !app.economy_live {
        return Err(not_live());
    }
    let news_id = req
        .params
        .get("newsId")
        .cloned()
        .ok_or_else(|| ApiError::new(ApiErrorCode::NotFound, "That news isn't posted."))?;
    let request = RequestKey::of_target(app, &req, CLAIM_ROUTE, &news_id)?;
    let _turn = app.spends.claim(&profile.id).await?;
    claim_news_once(app, &profile.id, &news_id, request.as_ref())
        .await?
        .answer()
}

/// `POST /api/news/claim-all`: as [`post_claim_news`], for every unclaimed entry in one transaction
/// ([`claim_all_news_once`], [[R3191000]]).
pub async fn post_claim_all_news(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    if !app.economy_live {
        return Err(not_live());
    }
    let request = RequestKey::of(app, &req, CLAIM_ALL_ROUTE)?;
    let _turn = app.spends.claim(&profile.id).await?;
    claim_all_news_once(app, &profile.id, request.as_ref())
        .await?
        .answer()
}
