//! Challenges (SPEC S7, B48, B49): a challenge to a friend is a room code sent to them.
//!
//! Only a friend neither side blocked may be challenged (else 404, read again as the challenge is
//! written, R1689000); one in a match, series, co-op or Battlegrounds game is 409 `busy`, one not online
//! 409 `offline` (B47); a second open challenge to the same friend is 409 `already_challenged`.
//!
//! - `GET /api/social` lists the caller's open, unlapsed challenges, received and sent (R3210000).
//! - `POST /api/challenges/:id/decline` (its friend) and `DELETE /api/challenges/:id` (its challenger)
//!   close it and free its room (`actor::rooms::release_room`).
//! - A challenge lapses `CHALLENGE_TTL_MS` after it was made, its room with it; the sweeper
//!   (`CHALLENGE_SWEEP_INTERVAL_SECONDS`) then deletes its row, telling the two accounts of each open
//!   row it deleted (R9756000).
//! - R3214000: each change, a lapse among them, is pushed to both accounts' `/ws/social` sockets.
//! - R9208000: a bot token's challenge ends once its token can no longer play a person: it is left out of
//!   its friend's list, and its friend's join closes it ([`admit_join`]).

use std::sync::Arc;
use std::time::Duration;

use indexmap::IndexMap;
use jackioh_shared::bot_api::BotBadge;
use serde::Serialize;
use serde_json::json;

use crate::actor::rooms::{open_room, release_room};
use crate::api::collection::caller_profile;
use crate::api::http::{
    ApiError, ApiResult, Req, account_key, log_info, log_warn, now_ms, rate_limited, str,
};
use crate::api::queue::new_uuid;
use crate::app::App;
use crate::bot_api::people::plays_people;
use crate::bot_api::people_store::BotChallengeRow;
use crate::config::{CHALLENGE_SWEEP_INTERVAL_SECONDS, CHALLENGE_TTL_MS};
use crate::db::store::{ChallengeRow, ChallengeState, QueueMode, StoreError, Tx};
use crate::loops::FailingStreak;
use crate::social::friends::are_friends;
use crate::social::live::{push_social, push_social_after};
use crate::social::presence::{Status, standings};
use crate::social::{PlayerRef, created, iso, no_content, not_found, param, profiles_by_id, refused};

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Challenge {
    pub challenge_id: String,
    pub from: PlayerRef,
    pub to: PlayerRef,
    pub room_code: String,
    pub mode: QueueMode,
    pub expires_at: String,
    /// R7862008: a challenge one of `from`'s bot tokens made: the token's name and its owner's username.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from_bot: Option<BotBadge>,
}

pub async fn create(app: &Arc<App>, req: Req) -> ApiResult {
    create_as(app, req, None).await
}

/// A challenge from the caller's account, or (R7862008) from one of its bot tokens, `token_id`: the same
/// friend, rate and room rules, its token recorded beside the row in the row's own transaction.
pub async fn create_as(app: &Arc<App>, req: Req, token_id: Option<String>) -> ApiResult {
    let me = caller_profile(&req)?.id;
    let friend_id = str(&req.body, "friendId")?.to_ascii_lowercase();
    let now = now_ms();

    // Counted on every attempt, before anything is read (B43).
    let key = account_key(&me);
    if !app.social.challenges.allow(&key, now) {
        return Err(rate_limited(
            "too many challenges; try again later",
            app.social.challenges.retry_after_ms(&key, now),
        ));
    }

    let mut tx = app.db.begin(Some(&me)).await?;
    let friend = if are_friends(&mut tx, &me, &friend_id).await? {
        tx.profiles_get_by_id(&friend_id).await?
    } else {
        None
    };
    let open = tx.challenges_open_of(&me, now).await?;
    let Some(friend) = friend else {
        return Err(not_found("that player isn't your friend"));
    };
    if open
        .iter()
        .any(|challenge| challenge.from_profile == me && challenge.to_profile == friend.id)
    {
        return refused(409, "already_challenged", "You've already challenged them.");
    }
    // B48: an online, idle friend.
    let status = standings(&mut tx, app, &me, std::slice::from_ref(&friend))
        .await?
        .get(&friend.id)
        .map(|standing| standing.status);
    tx.commit().await?;
    match status {
        Some(Status::Online) => {}
        Some(Status::InMatch) => return refused(409, "busy", "They're playing a game right now."),
        _ => return refused(409, "offline", "They're not online."),
    }

    let room = open_room(app, &req, CHALLENGE_TTL_MS).await?;
    let challenge = ChallengeRow {
        id: new_uuid(),
        from_profile: me.clone(),
        to_profile: friend.id.clone(),
        room_code: room.code.clone(),
        mode: room.mode,
        created_at: now,
        expires_at: room.expires_at,
        state: ChallengeState::Open,
    };
    let mut tx = app.db.begin(Some(&me)).await?;
    // R1689000: read again where it is written: a friendship ended or block made while the room opened
    // (its cleanup ran before this row existed) leaves no open challenge.
    if !are_friends(&mut tx, &me, &friend.id).await? {
        release_room(&mut tx, &room.code).await?;
        tx.commit().await?;
        return Err(not_found("that player isn't your friend"));
    }
    if !tx.challenges_create(&challenge, now_ms()).await? {
        release_room(&mut tx, &room.code).await?;
        tx.commit().await?;
        return refused(409, "already_challenged", "You've already challenged them.");
    }
    if let Some(token_id) = &token_id {
        tx.bot_challenges_insert(&BotChallengeRow {
            challenge_id: challenge.id.clone(),
            token_id: token_id.clone(),
            created_at: now,
        })
        .await?;
    }
    tx.commit().await?;
    push_social(app, &[&me, &friend.id]);
    push_social_after(
        app,
        vec![me.clone(), friend.id.clone()],
        challenge.expires_at - now_ms(),
    );
    log_info(
        "challenge.created",
        json!({
            "challengeId": challenge.id,
            "fromProfileId": me,
            "toProfileId": friend.id,
            "mode": challenge.mode,
            "tokenId": token_id,
        }),
    );
    Ok(created(
        json!({ "challengeId": challenge.id, "roomCode": challenge.room_code }),
    ))
}

/// The challenges `GET /api/social` answers (B48, B57, R3210000). R9208000: a token's challenge is received
/// only while its token may play a person, so never while the Bot API is off (`bot_api_live`).
pub(crate) async fn open_challenges(
    tx: &mut Tx<'_>,
    me: &str,
    now: i64,
    bot_api_live: bool,
) -> Result<(Vec<Challenge>, Vec<Challenge>), StoreError> {
    let open = tx.challenges_open_of(me, now).await?;
    let named: Vec<String> = open
        .iter()
        .flat_map(|row| [row.from_profile.clone(), row.to_profile.clone()])
        .collect();
    let profiles = profiles_by_id(tx, &named).await?;
    // R7862008: which of them a bot token made, and its badge.
    let ids: Vec<String> = open.iter().map(|row| row.id.clone()).collect();
    let by_token = tx.bot_challenges_of(&ids).await?;
    let owner_of = |challenge_id: &str| {
        open.iter()
            .find(|challenge| challenge.id == challenge_id)
            .and_then(|challenge| profiles.get(&challenge.from_profile))
    };
    let mut owners: Vec<String> = Vec::new();
    for row in &by_token {
        if let Some(owner) = owner_of(&row.challenge_id)
            && !owners.contains(&owner.id)
        {
            owners.push(owner.id.clone());
        }
    }
    let tokens_of = tx.bot_tokens_list_of(&owners).await?;
    let mut badges: IndexMap<String, BotBadge> = IndexMap::new();
    // R9208000: the challenges whose own token can no longer play them.
    let mut ended: Vec<&str> = Vec::new();
    for row in &by_token {
        let Some(owner) = owner_of(&row.challenge_id) else {
            continue;
        };
        let token = tokens_of
            .get(&owner.id)
            .and_then(|tokens| tokens.iter().find(|token| token.id == row.token_id));
        if !bot_api_live || !token.is_some_and(|token| plays_people(token, now)) {
            ended.push(&row.challenge_id);
        }
        let Some(token) = token else {
            continue;
        };
        badges.insert(
            row.challenge_id.clone(),
            BotBadge {
                token_name: token.name.clone(),
                owner_username: owner.username(),
            },
        );
    }

    let challenge_of = |row: &ChallengeRow| -> Option<Challenge> {
        Some(Challenge {
            challenge_id: row.id.clone(),
            from: PlayerRef::of(profiles.get(&row.from_profile)?),
            to: PlayerRef::of(profiles.get(&row.to_profile)?),
            room_code: row.room_code.clone(),
            mode: row.mode,
            expires_at: iso(row.expires_at),
            from_bot: badges.get(&row.id).cloned(),
        })
    };
    let incoming: Vec<Challenge> = open
        .iter()
        .filter(|row| row.to_profile == me && !ended.contains(&row.id.as_str()))
        .filter_map(&challenge_of)
        .collect();
    let outgoing: Vec<Challenge> = open
        .iter()
        .filter(|row| row.from_profile == me)
        .filter_map(&challenge_of)
        .collect();
    Ok((incoming, outgoing))
}

pub async fn decline(app: &Arc<App>, req: Req) -> ApiResult {
    close(app, req, ChallengeState::Declined, |row, me| row.to_profile == me).await
}

pub async fn cancel(app: &Arc<App>, req: Req) -> ApiResult {
    close(app, req, ChallengeState::Canceled, |row, me| {
        row.from_profile == me
    })
    .await
}

async fn close(
    app: &App,
    req: Req,
    state: ChallengeState,
    mine: fn(&ChallengeRow, &str) -> bool,
) -> ApiResult {
    let me = caller_profile(&req)?.id;
    let challenge_id = param(&req, "id");
    let now = now_ms();
    let mut tx = app.db.begin(None).await?;
    let challenge = match tx.challenges_get(&challenge_id).await? {
        Some(challenge) if mine(&challenge, &me) => challenge,
        _ => return Err(not_found("no such challenge")),
    };
    let closed = tx.challenges_close(&challenge.id, state).await?;
    if closed.is_some() && challenge.expires_at > now {
        release_room(&mut tx, &challenge.room_code).await?;
    }
    tx.commit().await?;
    if closed.is_some() {
        push_social(app, &[&challenge.from_profile, &challenge.to_profile]);
        log_info(
            "challenge.closed",
            json!({ "challengeId": challenge.id, "profileId": me, "state": state }),
        );
    }
    Ok(no_content())
}

/// What a join of a room code meets.
enum Join {
    /// No challenge's room, or one the joiner may join.
    Open,
    /// B49, R1689000: a challenge's room that is not the joiner's to join.
    Refused,
    /// R9208000: the joiner's own challenge, made by a bot token that can no longer play it.
    Ended(ChallengeRow),
}

/// The joiner is judged before the token, so nobody but the challenged friend ever meets [`Join::Ended`].
async fn join_of(app: &App, tx: &mut Tx<'_>, code: &str, joiner: &str) -> Result<Join, StoreError> {
    let now = now_ms();
    let Some(challenge) = tx.challenges_open_for_room(code, now).await? else {
        return Ok(Join::Open);
    };
    if challenge.to_profile != joiner || !are_friends(tx, joiner, &challenge.from_profile).await? {
        return Ok(Join::Refused);
    }
    // No row: a person's challenge. Read with the Bot API off too, which joins no token's challenge.
    let by_token = tx.bot_challenges_of(std::slice::from_ref(&challenge.id)).await?;
    let Some(by_token) = by_token.first() else {
        return Ok(Join::Open);
    };
    if app.bot_api_live {
        let tokens_of = tx
            .bot_tokens_list_of(std::slice::from_ref(&challenge.from_profile))
            .await?;
        // The challenge's own token, never another of its account's.
        let plays = tokens_of
            .get(&challenge.from_profile)
            .into_iter()
            .flatten()
            .any(|token| token.id == by_token.token_id && plays_people(token, now));
        if plays {
            return Ok(Join::Open);
        }
    }
    Ok(Join::Ended(challenge))
}

/// The one answer every refused join of a challenge's room gets: an unknown code's (R1689000).
fn room_not_open() -> ApiError {
    not_found("that lobby code isn't open")
}

/// B49, R1689000: a challenge's room is its friend's to join while the two are friends and neither blocks
/// the other, and (R9208000) while a token that made it may still play a person; anyone else gets an unknown
/// code's answer. Reads only: the join is [`admit_join`].
pub async fn assert_may_join(app: &App, code: &str, joiner: &str) -> Result<(), ApiError> {
    let mut tx = app.db.begin(None).await?;
    let join = join_of(app, &mut tx, code, joiner).await?;
    tx.commit().await?;
    match join {
        Join::Open => Ok(()),
        Join::Refused | Join::Ended(_) => Err(room_not_open()),
    }
}

/// The join's own check: [`assert_may_join`]'s answer, and (R9208000) a challenge its token ended is closed
/// as canceled, its room freed and both accounts told.
pub async fn admit_join(app: &App, code: &str, joiner: &str) -> Result<(), ApiError> {
    let mut tx = app.db.begin(None).await?;
    let challenge = match join_of(app, &mut tx, code, joiner).await? {
        Join::Open => {
            tx.commit().await?;
            return Ok(());
        }
        Join::Refused => {
            tx.commit().await?;
            return Err(room_not_open());
        }
        Join::Ended(challenge) => challenge,
    };
    // `None`: its challenger closed it meanwhile, and freed its room.
    let closed = tx
        .challenges_close(&challenge.id, ChallengeState::Canceled)
        .await?;
    if closed.is_some() {
        release_room(&mut tx, &challenge.room_code).await?;
    }
    // Committed before the refusal is answered, and before the push reads.
    tx.commit().await?;
    if closed.is_some() {
        push_social(app, &[&challenge.from_profile, &challenge.to_profile]);
        log_info(
            "challenge.closed",
            json!({ "challengeId": challenge.id, "profileId": joiner, "state": ChallengeState::Canceled }),
        );
    }
    Err(room_not_open())
}

/// R9756000: the sweep tells the two accounts of every open challenge it deleted, so a restart costs only
/// the wait for the next sweep. Rows already declined, canceled, accepted or expired stay silent.
pub async fn sweep(app: &App) -> Result<i64, ApiError> {
    let mut tx = app.db.begin(None).await?;
    let purged = tx.challenges_purge(now_ms()).await?;
    tx.commit().await?;
    let mut told: Vec<String> = Vec::new();
    for row in &purged {
        if row.state == ChallengeState::Open {
            for id in [&row.from_profile, &row.to_profile] {
                if !told.contains(id) {
                    told.push(id.clone());
                }
            }
        }
    }
    if !told.is_empty() {
        let ids: Vec<&str> = told.iter().map(String::as_str).collect();
        push_social(app, &ids);
    }
    Ok(purged.len() as i64)
}

/// The challenge sweeper: once now, then every `CHALLENGE_SWEEP_INTERVAL_SECONDS`; spawned by `app.rs`.
pub async fn run_sweeper(app: Arc<App>) {
    // #3770: a sweep failing on every pass for a while is an alert, not a warning each time.
    let mut sweeping = FailingStreak::new("challenges.sweeper");
    loop {
        match sweeping.track(sweep(&app).await) {
            Ok(0) => {}
            Ok(purged) => log_info("challenges.purged", json!({ "count": purged })),
            Err(error) => log_warn("challenges.sweep_failed", json!({ "message": error.message })),
        }
        tokio::time::sleep(Duration::from_secs(
            u64::try_from(CHALLENGE_SWEEP_INTERVAL_SECONDS).unwrap_or(0),
        ))
        .await;
    }
}
