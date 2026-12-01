//! Friends and blocks (SPEC S7, B43–B46).
//!
//! - `GET /api/friends`: the caller's friends with their status (B47), requests and blocks.
//! - `POST /api/friends/requests` `{username}` (B43): looked up by sign-in name (R1443).
//!   A request the other side already sent is accepted at once (B44).
//! - `POST /api/friends/requests/:id/accept` makes the friendship; decline/cancel deletes it;
//!   `DELETE /api/friends/:profileId` ends it (B45), canceling challenges and shares (R1689000).
//! - `POST /api/blocks` `{profileId}` (B46): ends friendships, requests, challenges, shares,
//!   the notifications between the two, either way (R4348000), watches (B50, B52) and mutes
//!   emotes (R1351000). `DELETE /api/blocks/:profileId` lifts it.
//!
//! `GET /api/friends` reads everything in one transaction (`presence::standings`, and one read of the
//! online friends' open lobbies, R3732001). R3214000: each
//! change nudges the `/ws/social` sockets of the accounts whose list it changed (`friends`), and one
//! that ends a friendship or a challenge pushes both their social reads.

use std::sync::Arc;

use serde::Serialize;
use serde_json::json;

use crate::actor::rooms::release_room;
use crate::api::collection::caller_profile;
use crate::api::http::{
    ApiResult, Req, account_key, address_key, bad_request, log_info, now_ms, rate_limited, str, to_json,
};
use crate::api::queue::new_uuid;
use crate::app::App;
use crate::config::MAX_FRIENDS;
use crate::db::store::{ChallengeState, DailyInviteState, FriendRequestRow, Profile, StoreError, Tx};
use crate::notifications::store::NotificationKind;
use crate::notifications::{Notice, mark_subject, notify};
use crate::social::live::{nudge_friends, push_social, send_notification_gone};
use crate::social::presence::{Standing, Status, standings};
use crate::social::watch::{revoke_between, revoke_blocked};
use crate::social::{PlayerRef, created, iso, no_content, not_found, param, profiles_by_id, refused};
use crate::username::sign_in_name;

/// S7's `Friend`: a friend as the list shows them.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Friend {
    pub profile_id: String,
    pub username: String,
    pub status: Status,
    pub match_id: Option<String>,
    pub watchable: bool,
    /// R2881000: `match_id` is a co-op game, watched on the co-op board; left off while false.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub duos: bool,
    /// When the friendship began, ISO-8601.
    pub since: String,
    /// R3732001: when an offline friend's last heartbeat was, ISO-8601; left off while they are
    /// online or in a match, and when presence kept none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_seen_at: Option<String>,
    /// R3732001: the turn of the 1v1 match the friend is in, while the viewer may watch it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub turn: Option<i32>,
    /// R3732001: the code of an online friend's lobby (R3730000) with an empty seat and which
    /// has not started, which the friend may enter as anyone holding the code may.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lobby_code: Option<String>,
}

impl Friend {
    pub fn of(
        profile: &Profile,
        since: i64,
        standing: Option<&Standing>,
        lobby_code: Option<String>,
    ) -> Friend {
        let standing = standing.cloned().unwrap_or(Standing::OFFLINE);
        Friend {
            profile_id: profile.id.clone(),
            username: profile.username(),
            status: standing.status,
            match_id: standing.match_id,
            watchable: standing.watchable,
            duos: standing.duos,
            since: iso(since),
            last_seen_at: standing.last_seen.map(iso),
            turn: standing.turn,
            lobby_code,
        }
    }
}

/// S7's `FriendRequest`.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FriendRequest {
    pub request_id: String,
    pub from: PlayerRef,
    pub to: PlayerRef,
    pub created_at: String,
}

/// B46, B53 and the rest of S7: whether the two are friends that neither has blocked, the one
/// relation chat, challenges and shares are open between. (A block ends the friendship, so the
/// second read only guards a row written around it.)
pub(crate) async fn are_friends(tx: &mut Tx<'_>, x: &str, y: &str) -> Result<bool, StoreError> {
    if x == y || tx.friends_get(x, y).await?.is_none() {
        return Ok(false);
    }
    Ok(!tx.blocks_between(x, y).await?)
}

/// The order the list is shown in: by name, then tag, then id, so it reads the same each time.
fn by_name(a: &Profile, b: &Profile) -> std::cmp::Ordering {
    (&a.username_key, a.username_tag, &a.id).cmp(&(&b.username_key, b.username_tag, &b.id))
}

/// `GET /api/friends` (B47, B55): `{ friends, incoming, outgoing, blocked }`.
pub async fn get_friends(app: &Arc<App>, req: Req) -> ApiResult {
    let me = caller_profile(&req)?.id;

    let mut tx = app.db.begin(Some(&me)).await?;
    let friendships = tx.friends_of(&me).await?;
    let requests = tx.friends_requests_of(&me).await?;
    let blocks = tx.blocks_of(&me).await?;
    let mut named: Vec<String> = friendships.iter().map(|row| row.other(&me).to_string()).collect();
    named.extend(
        requests
            .iter()
            .flat_map(|row| [row.from_profile.clone(), row.to_profile.clone()]),
    );
    named.extend(blocks.iter().map(|row| row.blocked.clone()));
    named.push(me.clone());
    let profiles = profiles_by_id(&mut tx, &named).await?;

    let mut friend_profiles: Vec<(Profile, i64)> = friendships
        .iter()
        .filter_map(|row| {
            profiles
                .get(row.other(&me))
                .map(|profile| (profile.clone(), row.since))
        })
        .collect();
    friend_profiles.sort_by(|a, b| by_name(&a.0, &b.0));
    let listed: Vec<Profile> = friend_profiles
        .iter()
        .map(|(profile, _)| profile.clone())
        .collect();
    let standing = standings(&mut tx, app, &me, &listed).await?;
    // R3732001: one read of the open lobbies of every online friend; the newest of a host's is the
    // one their row names.
    let online: Vec<String> = listed
        .iter()
        .filter(|profile| {
            standing
                .get(&profile.id)
                .is_some_and(|standing| standing.status == Status::Online)
        })
        .map(|profile| profile.id.clone())
        .collect();
    let lobbies = tx.lobbies_open_of_hosts(&online, now_ms()).await?;
    tx.commit().await?;
    let friends: Vec<Friend> = friend_profiles
        .iter()
        .map(|(profile, since)| {
            let lobby = lobbies.iter().find(|lobby| lobby.host == profile.id);
            Friend::of(
                profile,
                *since,
                standing.get(&profile.id),
                lobby.map(|lobby| lobby.code.clone()),
            )
        })
        .collect();

    let request_of = |row: &FriendRequestRow| -> Option<FriendRequest> {
        Some(FriendRequest {
            request_id: row.id.clone(),
            from: PlayerRef::of(profiles.get(&row.from_profile)?),
            to: PlayerRef::of(profiles.get(&row.to_profile)?),
            created_at: iso(row.created_at),
        })
    };
    let incoming: Vec<FriendRequest> = requests
        .iter()
        .filter(|row| row.to_profile == me)
        .filter_map(&request_of)
        .collect();
    let outgoing: Vec<FriendRequest> = requests
        .iter()
        .filter(|row| row.from_profile == me)
        .filter_map(&request_of)
        .collect();
    let blocked: Vec<PlayerRef> = blocks
        .iter()
        .filter_map(|row| profiles.get(&row.blocked).map(PlayerRef::of))
        .collect();

    Ok(crate::api::http::ok(json!({
        "friends": to_json(&friends)?,
        "incoming": to_json(&incoming)?,
        "outgoing": to_json(&outgoing)?,
        "blocked": to_json(&blocked)?,
    })))
}

/// `POST /api/friends/requests` `{username}` (B43, B44): `201 {requestId}`.
pub async fn post_request(app: &Arc<App>, req: Req) -> ApiResult {
    let me = caller_profile(&req)?.id;
    let typed = str(&req.body, "username")?;
    let now = now_ms();

    // B43: counted on every attempt, before the name is looked up.
    let key = account_key(&me);
    if !app.social.friend_requests.allow(&key, now) {
        return Err(rate_limited(
            "too many friend requests; try again later",
            app.social.friend_requests.retry_after_ms(&key, now),
        ));
    }
    // R4008001: and per address, so a second account at the same address starts no fresh allowance.
    let address = address_key(&req.address);
    if !app.social.friend_requests_by_address.allow(&address, now) {
        return Err(rate_limited(
            "too many friend requests; try again later",
            app.social
                .friend_requests_by_address
                .retry_after_ms(&address, now),
        ));
    }

    let unknown = || not_found("no player has that username");
    let Some((name_key, tag)) = sign_in_name(&typed) else {
        return Err(unknown());
    };
    let mut tx = app.db.begin(Some(&me)).await?;
    let Some(target) = tx.profiles_get_by_username(&name_key, tag).await? else {
        return Err(unknown());
    };
    if target.id == me {
        return refused(409, "self", "That's you.");
    }
    // B43, B46: a block either way is an unknown name.
    if tx.blocks_between(&me, &target.id).await? {
        return Err(unknown());
    }
    if tx.friends_get(&me, &target.id).await?.is_some() {
        return refused(409, "already_friends", "You're already friends.");
    }
    if tx.friends_request_between(&me, &target.id).await?.is_some() {
        return refused(409, "already_requested", "You've already sent them a request.");
    }
    if tx.friends_count(&me).await? >= MAX_FRIENDS {
        return refused(409, "friend_cap", "Your friend list is full.");
    }

    // B44: they asked first, so this is their request accepted.
    if let Some(theirs) = tx.friends_request_between(&target.id, &me).await? {
        if tx.friends_count(&target.id).await? >= MAX_FRIENDS {
            return refused(409, "friend_cap", "Their friend list is full.");
        }
        tx.friends_make(&me, &target.id, now).await?;
        tx.commit().await?;
        nudge_friends(app, &[&me, &target.id]);
        log_info(
            "friends.added",
            json!({ "profileId": me, "friendProfileId": target.id, "mutual": true }),
        );
        // R4039000: the one who asked first is told their request was taken.
        notify(
            app,
            vec![Notice::new(
                NotificationKind::FriendAccepted,
                &target.id,
                &me,
                &theirs.id,
            )],
        )
        .await;
        // R4233000: taking their request answers it, marking its row read, after the add committed.
        mark_subject(
            app,
            &me,
            &[NotificationKind::FriendRequest],
            &theirs.id,
            Some(&target.id),
        )
        .await;
        return Ok(created(json!({ "requestId": theirs.id })));
    }

    let request = FriendRequestRow {
        id: new_uuid(),
        from_profile: me.clone(),
        to_profile: target.id.clone(),
        created_at: now,
    };
    if !tx.friends_request_create(&request).await? {
        return refused(409, "already_requested", "You've already sent them a request.");
    }
    tx.commit().await?;
    nudge_friends(app, &[&me, &target.id]);
    log_info(
        "friends.requested",
        json!({ "requestId": request.id, "fromProfileId": me, "toProfileId": target.id }),
    );
    notify(
        app,
        vec![Notice::new(
            NotificationKind::FriendRequest,
            &target.id,
            &me,
            &request.id,
        )],
    )
    .await;
    Ok(created(json!({ "requestId": request.id })))
}

/// `POST /api/friends/requests/:id/accept` (B45): `200 {friend}`. Only the request's recipient may
/// accept it; anyone else, and an id no request holds, is 404. Past `MAX_FRIENDS` on either side,
/// 409 `friend_cap`, and the request stays.
pub async fn accept_request(app: &Arc<App>, req: Req) -> ApiResult {
    let me = caller_profile(&req)?.id;
    let request_id = param(&req, "id");
    let now = now_ms();

    let mut tx = app.db.begin(Some(&me)).await?;
    let request = match tx.friends_request_get(&request_id).await? {
        Some(request) if request.to_profile == me => request,
        _ => return Err(not_found("no such friend request")),
    };
    let sender_id = request.from_profile.clone();
    if tx.blocks_between(&me, &sender_id).await? {
        return Err(not_found("no such friend request"));
    }
    if tx.friends_count(&me).await? >= MAX_FRIENDS {
        return refused(409, "friend_cap", "Your friend list is full.");
    }
    if tx.friends_count(&sender_id).await? >= MAX_FRIENDS {
        return refused(409, "friend_cap", "Their friend list is full.");
    }
    let friendship = tx.friends_make(&me, &sender_id, now).await?;
    let Some(sender) = tx.profiles_get_by_id(&sender_id).await? else {
        return Err(not_found("no such friend request"));
    };
    let standing = standings(&mut tx, app, &me, std::slice::from_ref(&sender)).await?;
    tx.commit().await?;
    nudge_friends(app, &[&me, &sender_id]);
    log_info(
        "friends.added",
        json!({ "profileId": me, "friendProfileId": sender.id, "mutual": false }),
    );
    notify(
        app,
        vec![Notice::new(
            NotificationKind::FriendAccepted,
            &sender_id,
            &me,
            &request_id,
        )],
    )
    .await;
    // R4233000: accepting the request marks its row read, after the add committed.
    mark_subject(
        app,
        &me,
        &[NotificationKind::FriendRequest],
        &request_id,
        Some(&sender_id),
    )
    .await;
    let friend = Friend::of(&sender, friendship.since, standing.get(&sender.id), None);
    Ok(crate::api::http::ok(json!({ "friend": to_json(&friend)? })))
}

/// `POST /api/friends/requests/:id/decline` (B45): its recipient deletes it. 204, or 404.
pub async fn decline_request(app: &Arc<App>, req: Req) -> ApiResult {
    remove_request(app, req, |request, me| request.to_profile == me).await
}

/// `DELETE /api/friends/requests/:id` (B45): its sender cancels it. 204, or 404.
pub async fn cancel_request(app: &Arc<App>, req: Req) -> ApiResult {
    remove_request(app, req, |request, me| request.from_profile == me).await
}

/// Deletes the request `:id` when `mine` says the caller holds the side that may.
async fn remove_request(app: &App, req: Req, mine: fn(&FriendRequestRow, &str) -> bool) -> ApiResult {
    let me = caller_profile(&req)?.id;
    let request_id = param(&req, "id");
    let mut tx = app.db.begin(Some(&me)).await?;
    let request = match tx.friends_request_get(&request_id).await? {
        Some(request) if mine(&request, &me) => request,
        _ => return Err(not_found("no such friend request")),
    };
    tx.friends_request_delete(&request.id).await?;
    tx.commit().await?;
    nudge_friends(app, &[&request.from_profile, &request.to_profile]);
    if request.to_profile == me {
        // R4233000: a decline answers the request, marking its row read.
        mark_subject(
            app,
            &me,
            &[NotificationKind::FriendRequest],
            &request.id,
            Some(&request.from_profile),
        )
        .await;
    } else {
        // R5535000: a sender's cancel marks nothing, but the row no longer counts: the recipient's
        // tabs drop its toast, then hear the count without it.
        send_notification_gone(
            app,
            &request.to_profile,
            NotificationKind::FriendRequest,
            &request.id,
        );
        push_social(app, &[&request.to_profile]).await;
    }
    Ok(no_content())
}

/// `DELETE /api/friends/:profileId` (B45): ends the friendship, if there is one, and with it the
/// replay shares between the two (B52), every open challenge between them, its room freed
/// (R1689000), and a watch of either by the other (B50). 204 either way.
pub async fn remove_friend(app: &Arc<App>, req: Req) -> ApiResult {
    let me = caller_profile(&req)?.id;
    let friend_id = param(&req, "profileId");
    let now = now_ms();
    let mut tx = app.db.begin(Some(&me)).await?;
    let removed = tx.friends_remove(&me, &friend_id).await?;
    let shares = tx.shares_remove_between(&me, &friend_id).await?;
    // R1689000: an open challenge either way is canceled and its room freed, as a block's is.
    let closed = tx
        .challenges_close_between(&me, &friend_id, ChallengeState::Canceled)
        .await?;
    for challenge in closed.iter().filter(|challenge| challenge.expires_at > now) {
        release_room(&mut tx, &challenge.room_code).await?;
    }
    // R3727007: and the open daily challenges either way; a daily game already running goes on.
    let daily_closed = tx
        .daily_invites_close_between(&me, &friend_id, DailyInviteState::Cancelled)
        .await?;
    tx.commit().await?;
    // After the commit, so a hello judged from here on is refused and one judged before is revoked.
    let watchers = revoke_between(app, &me, &friend_id);
    if removed {
        // R3214000: both lists lose the other, and both are shown the challenges and the unread
        // counts between them gone.
        nudge_friends(app, &[&me, &friend_id]);
        push_social(app, &[&me, &friend_id]).await;
        log_info(
            "friends.removed",
            json!({
                "profileId": me,
                "friendProfileId": friend_id,
                "challengesClosed": closed.len(),
                "dailyChallengesClosed": daily_closed.len(),
                "sharesRemoved": shares,
                "watchersRevoked": watchers,
            }),
        );
    }
    Ok(no_content())
}

/// `POST /api/blocks` `{profileId}` (B46): 204. Blocking oneself is 400; an id no profile holds,
/// 404. Blocking again changes nothing.
pub async fn post_block(app: &Arc<App>, req: Req) -> ApiResult {
    let me = caller_profile(&req)?.id;
    let target = str(&req.body, "profileId")?.to_ascii_lowercase();
    if target == me {
        return Err(bad_request("you cannot block yourself"));
    }
    let now = now_ms();

    let mut tx = app.db.begin(Some(&me)).await?;
    if tx.profiles_find(&target).await?.is_none() {
        return Err(not_found("no such player"));
    }
    tx.blocks_add(&me, &target, now).await?;
    let unfriended = tx.friends_remove(&me, &target).await?;
    let requests = tx.friends_requests_delete_between(&me, &target).await?;
    // B46, B52: a share either way ends for good, so unblocking restores none.
    let shares = tx.shares_remove_between(&me, &target).await?;
    // R4348000: and the notifications between the two, either way, for the same reason.
    let notifications = tx.notifications_delete_between(&me, &target).await?;
    // B46, B49: an open challenge either way is canceled and its room freed.
    let closed = tx
        .challenges_close_between(&me, &target, ChallengeState::Canceled)
        .await?;
    for challenge in closed.iter().filter(|challenge| challenge.expires_at > now) {
        release_room(&mut tx, &challenge.room_code).await?;
    }
    // R3727007: and the open daily challenges either way; a daily game already running goes on.
    let daily_closed = tx
        .daily_invites_close_between(&me, &target, DailyInviteState::Cancelled)
        .await?;
    tx.commit().await?;
    // B46, B50: and a watch either way ends at once, a co-op one of the other's teammate's seat too
    // (R2881000).
    let watchers = revoke_blocked(app, &me, &target);
    // R1351000: and a match in memory between the two relays neither one's emotes from now on.
    let matches_muted = app.matches.mute_emotes_between(&me, &target);
    // R3214000: the blocker's list shows the block. The blocked is told only of what it could already
    // see go (a friend, a request, a challenge), so a block of a stranger reaches it not at all.
    nudge_friends(app, &[&me]);
    if unfriended || requests > 0 || !closed.is_empty() || !daily_closed.is_empty() || notifications > 0 {
        nudge_friends(app, &[&target]);
        push_social(app, &[&me, &target]).await;
    }
    log_info(
        "blocks.added",
        json!({
            "profileId": me,
            "blockedProfileId": target,
            "challengesClosed": closed.len(),
            "dailyChallengesClosed": daily_closed.len(),
            "sharesRemoved": shares,
            "notificationsRemoved": notifications,
            "watchersRevoked": watchers,
            "matchesMuted": matches_muted,
        }),
    );
    Ok(no_content())
}

/// `DELETE /api/blocks/:profileId` (B46): lifts the caller's block, if there is one. 204 either
/// way. The friendship it ended stays ended.
pub async fn delete_block(app: &Arc<App>, req: Req) -> ApiResult {
    let me = caller_profile(&req)?.id;
    let target = param(&req, "profileId");
    let mut tx = app.db.begin(Some(&me)).await?;
    tx.blocks_remove(&me, &target).await?;
    tx.commit().await?;
    // R3214000: only the blocker's own list changed.
    nudge_friends(app, &[&me]);
    Ok(no_content())
}
