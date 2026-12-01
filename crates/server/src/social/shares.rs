//! Sharing a finished match's replay with a friend (SPEC S7, B52; #940).
//!
//! The friend reads the replay through `GET /api/replays/:matchId`, from the sharer's seat
//! (`api/replays.rs`'s `replay_reader`). Every read, there and here, judges the friendship anew
//! (`shares_sharers`, `shares_for`), so an unshare, an unfriend or a block ends it at once; anyone
//! else still gets the unknown-id answer (R768). An account may share `REPLAY_SHARES_PER_HOUR` times
//! an hour, and a share already held tells the friend nothing again (R4391000).

use std::sync::Arc;

use indexmap::IndexSet;
use serde::Serialize;
use serde_json::json;

use crate::api::collection::caller_profile;
use crate::api::http::{ApiError, ApiResult, Req, account_key, log_info, now_ms, ok_of, rate_limited, str};
use crate::app::App;
use crate::config::SHARED_REPLAYS_LIST_MAX;
use crate::db::store::{MatchPhase, ReplayShare, StoreError, Tx};
use crate::notifications::store::NotificationKind;
use crate::notifications::{Notice, notify};
use crate::social::friends::are_friends;
use crate::social::live::{push_social, send_notification_gone};
use crate::social::{PlayerRef, iso, no_content, not_found, param};

/// S7's `SharedReplay`: one replay a friend shared with the caller. The times are ISO 8601 strings,
/// as S7 types them.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SharedReplay {
    pub match_id: String,
    pub sharer: PlayerRef,
    pub created_at: String,
    pub ended_at: Option<String>,
}

/// `GET /api/replays/shared`'s answer.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct SharedReplays {
    pub shared: Vec<SharedReplay>,
}

/// R1435000: `GET /api/replays/:matchId/shares`' answer, the friends' profile ids.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ReplayShares {
    pub friend_ids: Vec<String>,
}

/// The one answer for a match the caller may not share and a friend it may not share with.
fn no_such_share() -> ApiError {
    not_found("no such replay or friend")
}

/// B52: whether `profile_id` held a seat in the finished match `match_id`, the only matches it shares.
async fn shares_as_seat(tx: &mut Tx<'_>, match_id: &str, profile_id: &str) -> Result<bool, StoreError> {
    Ok(tx.matches_seats(match_id).await?.is_some_and(|seats| {
        seats.phase == MatchPhase::Over && seats.players.iter().any(|player| player == profile_id)
    }))
}

/// `POST /api/replays/:matchId/shares` `{ friendId }`.
pub async fn share_replay(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let match_id = param(&req, "matchId");
    let friend_id = str(&req.body, "friendId")?.to_ascii_lowercase();

    // R4391000: counted on every attempt, before any lookup.
    let now = now_ms();
    let key = account_key(&profile.id);
    if !app.social.replay_shares.allow(&key, now) {
        return Err(rate_limited(
            "too many replay shares; try again later",
            app.social.replay_shares.retry_after_ms(&key, now),
        ));
    }

    let mut tx = app.db.begin(Some(&profile.id)).await?;
    let seated = shares_as_seat(&mut tx, &match_id, &profile.id).await?;
    if !seated || !are_friends(&mut tx, &profile.id, &friend_id).await? {
        return Err(no_such_share());
    }
    // The retention purge took the log: there is nothing to share, so the match is as
    // unshareable as one the caller held no seat in, with the same answer. Asked without reading the
    // log (#1825).
    if !tx.matches_has_actions(&match_id).await? {
        return Err(no_such_share());
    }
    let wrote = tx
        .shares_put(&ReplayShare {
            match_id: match_id.clone(),
            sharer: profile.id.clone(),
            friend: friend_id.clone(),
            created_at: now,
        })
        .await?;
    tx.commit().await?;
    log_info("replay.shared", json!({ "matchId": match_id }));
    // R4391000: told only when a row was written; a share already held tells nobody again. R4039000:
    // the friend is told, the shared list's link the subject.
    if wrote {
        notify(
            app,
            vec![Notice::new(
                NotificationKind::ReplayShared,
                &friend_id,
                &profile.id,
                &match_id,
            )],
        )
        .await;
    }
    Ok(no_content())
}

/// R1435000: `GET /api/replays/:matchId/shares`: the friends the caller shared it with who may still
/// read it, first shared first.
pub async fn list_shares(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let match_id = param(&req, "matchId");
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    if !shares_as_seat(&mut tx, &match_id, &profile.id).await? {
        return Err(no_such_share());
    }
    let friend_ids = tx.shares_by(&match_id, &profile.id).await?;
    tx.commit().await?;
    ok_of(&ReplayShares { friend_ids })
}

/// `DELETE /api/replays/:matchId/shares/:friendId`: the caller's own share, taken back.
/// R5604000: when a share went, the friend's tabs drop its toast, then hear the count without it.
pub async fn unshare_replay(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let match_id = param(&req, "matchId");
    let friend_id = param(&req, "friendId");
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    let removed = tx.shares_remove(&match_id, &profile.id, &friend_id).await?;
    tx.commit().await?;
    if removed {
        send_notification_gone(app, &friend_id, NotificationKind::ReplayShared, &match_id);
        push_social(app, &[&friend_id]).await;
    }
    Ok(no_content())
}

/// `GET /api/replays/shared`.
pub async fn list_shared(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    let rows = tx.shares_for(&profile.id, SHARED_REPLAYS_LIST_MAX).await?;
    let sharers: Vec<String> = rows
        .iter()
        .map(|row| row.sharer.clone())
        .collect::<IndexSet<String>>()
        .into_iter()
        .collect();
    // R1436: each username read now, so a rename shows here too.
    let profiles = tx.profiles_get_many(&sharers).await?;
    tx.commit().await?;

    let shared = rows
        .into_iter()
        .filter_map(|row| {
            let sharer = profiles.iter().find(|found| found.id == row.sharer)?;
            Some(SharedReplay {
                match_id: row.match_id,
                sharer: PlayerRef::of(sharer),
                created_at: iso(row.created_at),
                ended_at: row.ended_at.map(iso),
            })
        })
        .collect();
    ok_of(&SharedReplays { shared })
}
