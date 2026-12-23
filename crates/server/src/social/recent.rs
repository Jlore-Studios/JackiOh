//! Recently played (R3732000, issue #3732): `GET /api/friends/recent`, the people the caller lately
//! played an unranked game with and has no friendship or block with.
//!
//! The store's read holds only games between people (R8805000): not ranked, so no opponent the ranked queue
//! paired and no ladder bot (R1452: they fill only ranked tickets), and no seat driven by a bot token, on
//! either side. A game the unranked queue paired two people in is one of them. Nothing here reads a name, a
//! rating or a profile's kind to decide; a bot's profile that somehow sat in such a game is left out as well.

use std::collections::BTreeSet;
use std::sync::Arc;

use serde::Serialize;
use serde_json::json;

use crate::api::collection::caller_profile;
use crate::api::http::{ApiResult, Req, to_json};
use crate::app::App;
use crate::config::{
    RECENT_OPPONENTS_LOOKBACK, RECENT_OPPONENTS_MAX, RECENT_OPPONENTS_MAX_PAGES, RECENT_OPPONENTS_SCAN,
};
use crate::db::store::{Profile, ProfileKind, ReplayCursor};
use crate::social::{iso, profiles_by_id};

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RecentOpponent {
    pub profile_id: String,
    pub username: String,
    pub played_at: String,
}

/// `GET /api/friends/recent`: newest first, at most `RECENT_OPPONENTS_MAX`, from up to
/// `RECENT_OPPONENTS_MAX_PAGES` pages of `RECENT_OPPONENTS_SCAN` games between people (R8805000). Left out:
/// the caller, a friend, anyone a block stands between, and a bot, none of whom takes a place.
pub async fn get_recent(app: &Arc<App>, req: Req) -> ApiResult {
    let me = caller_profile(&req)?.id;

    let mut tx = app.db.begin(Some(&me)).await?;
    let friends: BTreeSet<String> = tx
        .friends_of(&me)
        .await?
        .iter()
        .map(|row| row.other(&me).to_string())
        .collect();

    // Newest first, one entry per opponent. A blocked one or a bot uses up no place; the next page starts
    // after the page's last row.
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut found: Vec<(Profile, i64)> = Vec::new();
    let mut before: Option<ReplayCursor> = None;
    for _ in 0..RECENT_OPPONENTS_MAX_PAGES {
        let games = tx
            .replays_recent_people(
                &me,
                RECENT_OPPONENTS_SCAN,
                RECENT_OPPONENTS_LOOKBACK,
                before.take(),
            )
            .await?;
        let mut candidates: Vec<(String, i64)> = Vec::new();
        for game in &games {
            let opponent = &game.opponent;
            if opponent.is_empty()
                || *opponent == me
                || friends.contains(opponent)
                || !seen.insert(opponent.clone())
            {
                continue;
            }
            candidates.push((opponent.clone(), game.ended_at));
        }
        if !candidates.is_empty() {
            let candidate_ids: Vec<String> = candidates.iter().map(|(id, _)| id.clone()).collect();
            let blocked = tx.blocks_with(&me, &candidate_ids).await?;
            let kept: Vec<(String, i64)> = candidates
                .into_iter()
                .filter(|(id, _)| !blocked.contains(id))
                .collect();
            let kept_ids: Vec<String> = kept.iter().map(|(id, _)| id.clone()).collect();
            let mut profiles = profiles_by_id(&mut tx, &kept_ids).await?;
            found.extend(kept.into_iter().filter_map(|(id, ended_at)| {
                let profile = profiles
                    .swap_remove(&id)
                    .filter(|profile| profile.kind != ProfileKind::Bot)?;
                Some((profile, ended_at))
            }));
        }
        let full_page = i64::try_from(games.len()).is_ok_and(|len| len >= RECENT_OPPONENTS_SCAN);
        if found.len() >= RECENT_OPPONENTS_MAX || !full_page {
            break;
        }
        before = games.last().map(|last| ReplayCursor {
            ended_at: last.ended_at,
            id: last.id.clone(),
        });
    }
    found.truncate(RECENT_OPPONENTS_MAX);
    tx.commit().await?;

    let recent: Vec<RecentOpponent> = found
        .iter()
        .map(|(profile, ended_at)| RecentOpponent {
            profile_id: profile.id.clone(),
            username: profile.username(),
            played_at: iso(*ended_at),
        })
        .collect();
    Ok(crate::api::http::ok(json!({ "recent": to_json(&recent)? })))
}
