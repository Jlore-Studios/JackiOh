//! The cosmetics an account owns, and the ones it marked as favorites (R10043000).
//!
//! What it owns (SPEC §14.2, SPEC §11 R1313000) is read-only, only the caller's own, keyed on
//! the verified token's profile, never on a request field. The client reads it for what its own copies may
//! wear (R1655000). Another player's ownership never travels here: it reaches a client only as the loadout
//! the server froze for their seat (R1834002, R1834003; CLAUDE.md rule 7).

use std::collections::BTreeMap;
use std::sync::Arc;

use serde_json::{Value, json};

use crate::api::collection::caller_profile;
use crate::api::http::{ApiResult, Req, bad_request, log_info, ok_of};
use crate::app::{App, now_ms};
use crate::cosmetics::{check_pick, registry};
use crate::loadout::{FAVORITE_KINDS, setting_key};

/// `GET /api/cosmetics` (`AuthLevel::Active`): `{ cards: [{ cardId, cosmeticId }], account: [id] }`. The
/// starter cosmetics, owned by every account, have no row and are not listed.
pub async fn get_owned_cosmetics(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    let owned = tx.economy_cosmetics_get(&profile.id).await?;
    tx.commit().await?;
    ok_of(&owned)
}

/// `GET /api/cosmetics/favorites` (`AuthLevel::Active`, R10043000): `{ favorites: { <kind>: [id] } }`, a kind
/// with none left out.
pub async fn get_favorites(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    let row = tx.player_settings_get(&profile.id).await?;
    tx.commit().await?;
    let favorites: BTreeMap<String, Vec<String>> = row
        .map(|row| row.favorites)
        .unwrap_or_default()
        .into_iter()
        .filter(|(_, ids)| !ids.is_empty())
        .collect();
    ok_of(&json!({ "favorites": favorites }))
}

/// `PUT /api/cosmetics/favorites` `{ kind, ids }` (`AuthLevel::Active`, R10043000): replaces the caller's
/// favorites of one kind (`setting_key`'s name of it), none clearing them; 200 `{ kind, ids }`. An id of
/// another kind, a repeated one or one the account does not own is a 400, and nothing is written.
pub async fn put_favorites(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let sent = req.body.get("kind").and_then(Value::as_str);
    let kind = FAVORITE_KINDS
        .into_iter()
        .find(|kind| Some(setting_key(*kind)) == sent)
        .ok_or_else(|| bad_request("\"kind\" is not a kind with favorites"))?;
    let key = setting_key(kind);
    let ids: Vec<String> = req
        .body
        .get("ids")
        .and_then(Value::as_array)
        .and_then(|ids| ids.iter().map(|id| id.as_str().map(str::to_owned)).collect())
        .ok_or_else(|| bad_request("\"ids\" must be a list of cosmetic ids"))?;

    let mut tx = app.db.begin(Some(&profile.id)).await?;
    let owned = tx.economy_cosmetics_get(&profile.id).await?;
    for (at, id) in ids.iter().enumerate() {
        check_pick(registry(), &owned, kind, id, None)
            .map_err(|refusal| bad_request(refusal.message(key)))?;
        if ids.iter().take(at).any(|earlier| earlier == id) {
            return Err(bad_request(format!("\"{key}\" names a cosmetic twice")));
        }
    }
    tx.player_settings_set_favorites(&profile.id, key, &ids, now_ms())
        .await?;
    tx.commit().await?;
    log_info(
        "cosmetics.favorites_set",
        json!({ "profileId": profile.id, "kind": key, "count": ids.len() }),
    );
    ok_of(&json!({ "kind": key, "ids": ids }))
}
