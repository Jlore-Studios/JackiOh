//! Recently played (R3732000, issue #3732): `GET /api/friends/recent`, the people the caller lately
//! played an unranked game with and has no friendship or block with.
//!
//! A queue game is ranked (R604); a room, lobby, challenge or daily game is not, so the ranked flag
//! alone keeps every queue opponent out: R1452 asks that a ladder bot be indistinguishable from a
//! person. Nothing here reads a name, a rating or a profile's kind to decide; a bot's profile that
//! somehow sat in an unranked game is left out as well.

use std::collections::BTreeSet;
use std::sync::Arc;

use serde::Serialize;
use serde_json::json;

use crate::api::collection::caller_profile;
use crate::api::http::{ApiResult, Req, to_json};
use crate::app::App;
use crate::config::{RECENT_OPPONENTS_MAX, RECENT_OPPONENTS_SCAN};
use crate::db::store::ProfileKind;
use crate::social::{iso, profiles_by_id};

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RecentOpponent {
    pub profile_id: String,
    pub username: String,
    pub played_at: String,
}

/// `GET /api/friends/recent`: newest first, at most `RECENT_OPPONENTS_MAX`, from the newest
/// `RECENT_OPPONENTS_SCAN` games. Left out: ranked games (R3732000), the caller, a friend, and anyone a
/// block stands between.
pub async fn get_recent(app: &Arc<App>, req: Req) -> ApiResult {
    let me = caller_profile(&req)?.id;

    let mut tx = app.db.begin(Some(&me)).await?;
    let games = tx
        .replays_list_with_modes(&me, RECENT_OPPONENTS_SCAN, None)
        .await?;
    let friends: BTreeSet<String> = tx
        .friends_of(&me)
        .await?
        .iter()
        .map(|row| row.other(&me).to_string())
        .collect();

    // Newest first, one entry per opponent. The block read runs once for the scan's every candidate, since
    // the cap counts unblocked people: a blocked one must not use up a place.
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut candidates: Vec<(String, i64)> = Vec::new();
    for entry in games.iter().filter(|entry| entry.ranked != Some(true)) {
        let opponent = if entry.players.0 == me {
            &entry.players.1
        } else {
            &entry.players.0
        };
        if opponent.is_empty()
            || *opponent == me
            || friends.contains(opponent)
            || !seen.insert(opponent.clone())
        {
            continue;
        }
        candidates.push((opponent.clone(), entry.result.ended_at));
    }
    let candidate_ids: Vec<String> = candidates.iter().map(|(id, _)| id.clone()).collect();
    let blocked = tx.blocks_with(&me, &candidate_ids).await?;
    let found: Vec<(String, i64)> = candidates
        .into_iter()
        .filter(|(id, _)| !blocked.contains(id))
        .take(RECENT_OPPONENTS_MAX)
        .collect();
    let ids: Vec<String> = found.iter().map(|(id, _)| id.clone()).collect();
    let profiles = profiles_by_id(&mut tx, &ids).await?;
    tx.commit().await?;

    let recent: Vec<RecentOpponent> = found
        .iter()
        .filter_map(|(id, ended_at)| {
            let profile = profiles
                .get(id)
                .filter(|profile| profile.kind != ProfileKind::Bot)?;
            Some(RecentOpponent {
                profile_id: profile.id.clone(),
                username: profile.username(),
                played_at: iso(*ended_at),
            })
        })
        .collect();
    Ok(crate::api::http::ok(json!({ "recent": to_json(&recent)? })))
}
