//! Starting a daily game (SPEC §9.13, #3727): a challenge to a friend, or a seek in the daily queue.
//!
//! - `POST /api/daily/challenges` `{friendId, mode, perMoveDays, deckId?, leanSet?}`: any friend, online
//!   or not; one open to each friend at a time (`already_challenged`). It reserves nothing and lapses
//!   after `DAILY_CHALLENGE_TTL_DAYS`. A block or unfriending cancels it (R3727007).
//! - `POST /api/daily/challenges/:id/accept` `{mode, deckId?, leanSet?}`: its friend starts the game
//!   with their own deck, and the same friend's accept sent again answers that game (R9566000);
//!   `…/:id/decline` and `DELETE …/:id` close it.
//! - `POST /api/daily/seeks` `{mode, perMoveDays, …}`: pairs at once with the oldest open seek of the
//!   same mode and time from someone else (no rating window while daily games are unranked, never a
//!   ladder bot: R1452's fallback is the live queue's), or else waits up to `DAILY_SEEK_TTL_DAYS`;
//!   `DELETE /api/daily/seeks/:id` cancels it. R9566000: an optional `Idempotency-Key`, so a seek sent
//!   again with it answers the game or the seek it made.
//!
//! An account holds at most `DAILY_MAX_ACTIVE_GAMES` running games, open seeks and sent challenges
//! together (`daily_full`), and none is a seat of R1523000's ledger (R3727004). Each is counted again in
//! the transaction that writes it, under `Tx::daily_lock_account`, so simultaneous requests never pass
//! the cap (#3842). A seek opens only in a transaction that has just checked, under the mode and time's
//! seeks lock (`Tx::daily_lock_seeks`), that nobody fitting waits, so two fitting seeks at once never
//! both wait (R9592000).

use std::sync::Arc;

use serde_json::{Value, json};

use crate::actor::rooms::{HostSide, seats_of_sides};
use crate::api::collection::caller_profile;
use crate::api::decks::{FrozenChoice, ModeChoiceInput, format_played, freeze_choice, read_mode_choice};
use crate::api::http::{ApiError, ApiResult, Req, account_key, now_ms, rate_limited, to_json};
use crate::api::queue::{new_seed, new_uuid, seat_coin_p1_first};
use crate::app::App;
use crate::config::{DAILY_CHALLENGE_TTL_DAYS, DAILY_MAX_ACTIVE_GAMES, DAILY_SEEK_TTL_DAYS, MS_PER_DAY};
use crate::daily::games::{NewDaily, prepare_daily, settle_overdue};
use crate::db::store::{DailyInviteKind, DailyInviteRow, DailyInviteState, ProfileStatus, QueueMode, Tx};
use crate::economy::idempotency::{RequestKey, keep_as, replayed};
use crate::notifications::store::NotificationKind;
use crate::notifications::{Notice, mark_subject, notify};
use crate::social::friends::are_friends;
use crate::social::live::{push_social, send_notification_gone};
use crate::social::{created, no_content, not_found, param, refused};
use jackioh_engine::FormatPick;
use jackioh_shared::formats::resolve_format;
use jackioh_shared::host::daily::is_daily_time;

/// The status a seek answers, and its key keeps (R9566000).
const CREATED: u16 = 201;

fn time_of(body: &Value) -> Option<i32> {
    body.get("perMoveDays")
        .and_then(Value::as_i64)
        .and_then(|days| i32::try_from(days).ok())
        .filter(|days| is_daily_time(*days))
}

fn daily_mode(choice: &ModeChoiceInput) -> Option<QueueMode> {
    match choice {
        ModeChoiceInput::Bo1 { .. } => Some(QueueMode::Bo1),
        ModeChoiceInput::Random { .. } => Some(QueueMode::Random),
        ModeChoiceInput::Bo3 { .. } => None,
    }
}

type Asked = (ModeChoiceInput, QueueMode, i32);

fn asked(body: &Value, timed: bool) -> Result<Result<Asked, ApiResult>, ApiError> {
    let choice = read_mode_choice(body)?;
    let Some(mode) = daily_mode(&choice) else {
        return Ok(Err(refused(
            422,
            "bad_mode",
            "A daily game is Best of 1 or All random.",
        )));
    };
    let days = if timed {
        match time_of(body) {
            Some(days) => days,
            None => {
                return Ok(Err(refused(
                    422,
                    "bad_time",
                    "Pick 1 day, 3 days, 1 week or 2 weeks per move.",
                )));
            }
        }
    } else {
        0
    };
    Ok(Ok((choice, mode, days)))
}

/// R3727004: whether `profile_id` may hold one more daily game, seek or challenge, read before the
/// choice is frozen so a full account is refused cheaply; the write counts again ([`has_room_locked`]).
/// At the cap, games past their deadline are settled first (R3727000); one that fails to settle still
/// counts, and the request is refused `daily_full`, never 500.
async fn has_room(app: &Arc<App>, profile_id: &str, now: i64) -> Result<bool, ApiError> {
    let mut tx = app.db.begin(Some(profile_id)).await?;
    let held = tx.daily_active_count(profile_id, now).await?;
    tx.commit().await?;
    if held < i64::from(DAILY_MAX_ACTIVE_GAMES) {
        return Ok(true);
    }
    settle_overdue(app, profile_id, now).await?;
    let mut tx = app.db.begin(Some(profile_id)).await?;
    let held = tx.daily_active_count(profile_id, now).await?;
    tx.commit().await?;
    Ok(held < i64::from(DAILY_MAX_ACTIVE_GAMES))
}

/// R3727004, #3842: the same question in the transaction that writes the challenge, seek or game,
/// whose caller took the account's daily lock: simultaneous requests count in turn what the earlier ones
/// wrote.
async fn has_room_locked(tx: &mut Tx<'_>, profile_id: &str, now: i64) -> Result<bool, ApiError> {
    let held = tx.daily_active_count(profile_id, now).await?;
    Ok(held < i64::from(DAILY_MAX_ACTIVE_GAMES))
}

fn full() -> ApiResult {
    refused(
        409,
        "daily_full",
        "You have as many daily games going as you can. Finish one first.",
    )
}

pub(crate) fn stored_choice(row: &DailyInviteRow) -> Result<FrozenChoice, ApiError> {
    serde_json::from_value(row.choice.clone())
        .map_err(|error| ApiError::internal(format!("daily invite {} holds no choice: {error}", row.id)))
}

/// R6370000: a frozen choice's format pick, `all` for a deck.
pub(crate) fn format_pick_of(choice: &FrozenChoice) -> FormatPick {
    match choice {
        FrozenChoice::Random { format, .. } => *format,
        FrozenChoice::Bo1 { .. } | FrozenChoice::Bo3 { .. } => FormatPick::All,
    }
}

/// Seats `invite`'s sender and `joiner_id` by the seed's coin (R1989000); prepares their game. R6370000: a
/// challenge plays its challenger's format pick, a seek the format both seeks' picks play, each resolved on
/// the seed.
async fn prepare_between(
    app: &Arc<App>,
    invite: &DailyInviteRow,
    match_id: String,
    joiner_id: &str,
    joiner: &FrozenChoice,
    now: i64,
) -> Result<NewDaily, ApiError> {
    let host_choice = stored_choice(invite)?;
    let host = HostSide::of_choice(&invite.from_profile, &host_choice)
        .ok_or_else(|| ApiError::internal(format!("daily invite {} froze a trio", invite.id)))?;
    let seed = new_seed();
    let host_is_p1 = seat_coin_p1_first(&seed);
    let format = match invite.kind {
        DailyInviteKind::Seek => format_played(resolve_format(host.format, format_pick_of(joiner), &seed)),
        DailyInviteKind::Challenge => host.format_on(&seed),
    };
    let (host_seat, joiner_seat) = seats_of_sides(&host, joiner_id, joiner, &seed, host_is_p1, format)?;
    let seats = if host_is_p1 {
        (host_seat, joiner_seat)
    } else {
        (joiner_seat, host_seat)
    };
    prepare_daily(
        app,
        match_id,
        seed,
        seats,
        (invite.mode, format),
        invite.per_move_days,
        now,
    )
    .await
}

pub async fn challenge(app: &Arc<App>, req: Req) -> ApiResult {
    let me = caller_profile(&req)?.id;
    let friend_id = crate::api::http::str(&req.body, "friendId")?.to_ascii_lowercase();
    // §9.8: counted with the live challenges, on every attempt, before anything is read.
    let key = account_key(&me);
    if !app.social.challenges.allow(&key, now_ms()) {
        return Err(rate_limited(
            "too many challenges; try again later",
            app.social.challenges.retry_after_ms(&key, now_ms()),
        ));
    }
    let (choice, mode, days) = match asked(&req.body, true)? {
        Ok(asked) => asked,
        Err(refusal) => return refusal,
    };
    let now = app.daily.now();
    {
        let mut tx = app.db.begin(Some(&me)).await?;
        let friends = are_friends(&mut tx, &me, &friend_id).await?;
        tx.commit().await?;
        if !friends {
            return Err(not_found("that player isn't your friend"));
        }
    }
    if !has_room(app, &me, now).await? {
        return full();
    }
    // R253: frozen now, as a room freezes it; the friend's at its accept.
    let frozen = freeze_choice(app, &me, &choice).await?;
    let row = DailyInviteRow {
        id: new_uuid(),
        kind: DailyInviteKind::Challenge,
        from_profile: me.clone(),
        to_profile: Some(friend_id.clone()),
        mode,
        per_move_days: days,
        choice: to_json(&frozen)?,
        state: DailyInviteState::Open,
        match_id: None,
        created_at: now,
        expires_at: now + DAILY_CHALLENGE_TTL_DAYS * MS_PER_DAY,
    };
    let mut tx = app.db.begin(Some(&me)).await?;
    // R1689000, R3727007: read again where it is written, so a block made meanwhile leaves none open.
    if !are_friends(&mut tx, &me, &friend_id).await? {
        tx.commit().await?;
        return Err(not_found("that player isn't your friend"));
    }
    // R3727004, #3842: as `has_room_locked`.
    tx.daily_lock_account(&me).await?;
    if !has_room_locked(&mut tx, &me, now).await? {
        tx.commit().await?;
        return full();
    }
    if !tx.daily_invites_create(&row, now).await? {
        tx.commit().await?;
        return refused(
            409,
            "already_challenged",
            "You've already challenged them to a daily game.",
        );
    }
    tx.commit().await?;
    push_social(app, &[&me, &friend_id]);
    tracing::info!(event = "daily.challenged", challengeId = %row.id, mode = ?mode, perMoveDays = days);
    notify(
        app,
        vec![
            Notice::new(NotificationKind::DailyChallenge, &friend_id, &me, &row.id)
                .with(json!({ "mode": mode, "perMoveDays": days })),
        ],
    )
    .await;
    Ok(created(json!({ "id": row.id })))
}

async fn open_challenge(
    app: &App,
    req: &Req,
    now: i64,
    mine: impl Fn(&DailyInviteRow) -> bool,
) -> Result<DailyInviteRow, ApiError> {
    open_of(invite_of(app, req).await?, now, mine)
}

async fn invite_of(app: &App, req: &Req) -> Result<Option<DailyInviteRow>, ApiError> {
    let id = param(req, "id");
    let mut tx = app.db.begin(None).await?;
    let row = tx.daily_invites_get(&id).await?;
    tx.commit().await?;
    Ok(row)
}

fn open_of(
    row: Option<DailyInviteRow>,
    now: i64,
    mine: impl Fn(&DailyInviteRow) -> bool,
) -> Result<DailyInviteRow, ApiError> {
    row.filter(|row| row.state == DailyInviteState::Open && row.expires_at > now && mine(row))
        .ok_or_else(|| not_found("no such daily challenge"))
}

/// R9566000: the game a challenge sent to `me` started when they accepted it.
fn accepted_game<'a>(row: Option<&'a DailyInviteRow>, me: &str) -> Option<&'a str> {
    row.filter(|row| {
        row.kind == DailyInviteKind::Challenge
            && row.state == DailyInviteState::Accepted
            && row.to_profile.as_deref() == Some(me)
    })
    .and_then(|row| row.match_id.as_deref())
}

pub async fn accept(app: &Arc<App>, req: Req) -> ApiResult {
    let me = caller_profile(&req)?.id;
    let now = app.daily.now();
    let row = invite_of(app, &req).await?;
    // R9566000: sent again after its game began, whatever changed since.
    if let Some(match_id) = accepted_game(row.as_ref(), &me) {
        return Ok(created(json!({ "matchId": match_id })));
    }
    let invite = open_of(row, now, |row| {
        row.kind == DailyInviteKind::Challenge && row.to_profile.as_deref() == Some(me.as_str())
    })?;
    let (choice, mode, _) = match asked(&req.body, false)? {
        Ok(asked) => asked,
        Err(refusal) => return refusal,
    };
    if mode != invite.mode {
        return refused(
            409,
            "mode_mismatch",
            "That challenge is for another mode. Pick a deck for its mode.",
        );
    }
    if !has_room(app, &me, now).await? {
        return full();
    }
    let frozen = freeze_choice(app, &me, &choice).await?;
    // Prepared first, written in the accept's transaction: a failed start leaves the challenge open.
    let game = prepare_between(app, &invite, new_uuid(), &me, &frozen, now).await?;
    let mut tx = app.db.begin(Some(&me)).await?;
    // R9566000: under the lock, so of two accepts at once the second answers the first's game.
    tx.daily_lock_account(&me).await?;
    let row = tx.daily_invites_get(&invite.id).await?;
    if let Some(match_id) = accepted_game(row.as_ref(), &me) {
        tx.commit().await?;
        return Ok(created(json!({ "matchId": match_id })));
    }
    // R1689000: still friends as it starts.
    if !are_friends(&mut tx, &me, &invite.from_profile).await? {
        tx.commit().await?;
        return Err(not_found("no such daily challenge"));
    }
    // R4019000: a banned challenger's challenge waits out the ban.
    if !matches!(
        tx.profiles_get_by_id(&invite.from_profile).await?,
        Some(profile) if profile.status == ProfileStatus::Active
    ) {
        tx.commit().await?;
        return Err(not_found("no such daily challenge"));
    }
    // R3727004, #3842: as `has_room_locked`.
    if !has_room_locked(&mut tx, &me, now).await? {
        tx.commit().await?;
        return full();
    }
    let closed = tx
        .daily_invites_close(&invite.id, DailyInviteState::Accepted, Some(game.match_id()))
        .await?;
    if closed.is_none() {
        tx.commit().await?;
        return Err(not_found("no such daily challenge"));
    }
    game.create(&mut tx).await?;
    tx.commit().await?;
    game.started();
    let match_id = game.match_id().to_string();
    push_social(app, &[&me, &invite.from_profile]);
    crate::daily::notify::after_move(app, &[&me, &invite.from_profile]);
    notify(
        app,
        vec![
            Notice::new(
                NotificationKind::DailyAnswered,
                &invite.from_profile,
                &me,
                &invite.id,
            )
            .with(json!({ "answer": "accepted", "matchId": match_id })),
        ],
    )
    .await;
    mark_subject(app, &me, &[NotificationKind::DailyChallenge], &invite.id, None).await;
    Ok(created(json!({ "matchId": match_id })))
}

async fn close(
    app: &Arc<App>,
    req: Req,
    state: DailyInviteState,
    mine: impl Fn(&DailyInviteRow, &str) -> bool,
) -> ApiResult {
    let me = caller_profile(&req)?.id;
    let now = app.daily.now();
    let invite = open_challenge(app, &req, now, |row| mine(row, &me)).await?;
    let mut tx = app.db.begin(None).await?;
    let closed = tx.daily_invites_close(&invite.id, state, None).await?;
    tx.commit().await?;
    if closed.is_none() {
        return Err(not_found("no such daily challenge"));
    }
    // R5535000: a cancel drops the toast in the friend's tabs, before the count.
    if state == DailyInviteState::Cancelled
        && let Some(friend) = invite.to_profile.as_deref()
    {
        send_notification_gone(app, friend, NotificationKind::DailyChallenge, &invite.id);
    }
    let mut told = vec![invite.from_profile.as_str()];
    told.extend(invite.to_profile.as_deref());
    push_social(app, &told);
    // R4039000: a decline is told to the challenger, a cancel to nobody.
    if state == DailyInviteState::Declined {
        notify(
            app,
            vec![
                Notice::new(
                    NotificationKind::DailyAnswered,
                    &invite.from_profile,
                    &me,
                    &invite.id,
                )
                .with(json!({ "answer": "declined" })),
            ],
        )
        .await;
        // R4233000: answering marks its row read, after the decline committed.
        mark_subject(app, &me, &[NotificationKind::DailyChallenge], &invite.id, None).await;
    }
    Ok(no_content())
}

pub async fn decline(app: &Arc<App>, req: Req) -> ApiResult {
    close(app, req, DailyInviteState::Declined, |row, me| {
        row.kind == DailyInviteKind::Challenge && row.to_profile.as_deref() == Some(me)
    })
    .await
}

pub async fn cancel(app: &Arc<App>, req: Req) -> ApiResult {
    close(app, req, DailyInviteState::Cancelled, |row, me| {
        row.kind == DailyInviteKind::Challenge && row.from_profile == me
    })
    .await
}

pub async fn cancel_seek(app: &Arc<App>, req: Req) -> ApiResult {
    close(app, req, DailyInviteState::Cancelled, |row, me| {
        row.kind == DailyInviteKind::Seek && row.from_profile == me
    })
    .await
}

/// The route a daily seek's `Idempotency-Key` belongs to (R9566000).
const SEEK_ROUTE: &str = "/api/daily/seeks";

/// `POST /api/daily/seeks`: `201 {matchId}` when it paired at once, else `201 {seekId}`; the waiting
/// seek's claim and the game commit together (R5440000). A seek opens only in a transaction that has
/// just checked, under the mode and time's seeks lock, that nobody fitting waits, so two fitting seeks
/// at once never both wait (R9592000). R9566000: the answer is kept under the request's
/// `Idempotency-Key` in the transaction that writes the game or the seek; the key is read before every
/// check, since what the first send made may now fill the cap, and again under the account's lock, so two
/// sends at once make one.
pub async fn seek(app: &Arc<App>, req: Req) -> ApiResult {
    let me = caller_profile(&req)?.id;
    let request = RequestKey::of(app, &req, SEEK_ROUTE)?;
    if request.is_some() {
        let mut tx = app.db.begin(Some(&me)).await?;
        let kept = replayed::<Value>(&mut tx, &me, request.as_ref()).await?;
        tx.commit().await?;
        if let Some(kept) = kept {
            return kept.answer();
        }
    }
    let (choice, mode, days) = match asked(&req.body, true)? {
        Ok(asked) => asked,
        Err(refusal) => return refusal,
    };
    let now = app.daily.now();
    if !has_room(app, &me, now).await? {
        return full();
    }
    let frozen = freeze_choice(app, &me, &choice).await?;
    let format = format_pick_of(&frozen);
    // R9592000: the opening transaction holds the account's lock and the mode and time's seeks lock
    // across its recount and its peek, so two seeks at once open in turn: the second's peek, its own
    // statement after the lock, sees what the first committed. A lost claim loops back to it: the row
    // stopped fitting (taken, canceled, blocked, banned or lapsed since the read), and the claim and the
    // peek share one filter and one `now`, so the loop always moves on.
    loop {
        let mut tx = app.db.begin(Some(&me)).await?;
        // R3727004, #3842: the account's lock first, as `has_room_locked`; the seeks lock after it.
        tx.daily_lock_account(&me).await?;
        if let Some(kept) = replayed::<Value>(&mut tx, &me, request.as_ref()).await? {
            tx.commit().await?;
            return kept.answer();
        }
        if !has_room_locked(&mut tx, &me, now).await? {
            tx.commit().await?;
            return full();
        }
        tx.daily_lock_seeks(mode, days).await?;
        let waiting = tx.daily_seek_peek(mode, days, format, &me, now).await?;
        let Some(other) = waiting else {
            let row = DailyInviteRow {
                id: new_uuid(),
                kind: DailyInviteKind::Seek,
                from_profile: me.clone(),
                to_profile: None,
                mode,
                per_move_days: days,
                choice: to_json(&frozen)?,
                state: DailyInviteState::Open,
                match_id: None,
                created_at: now,
                expires_at: now + DAILY_SEEK_TTL_DAYS * MS_PER_DAY,
            };
            let opened = tx.daily_invites_create(&row, now).await?;
            let answer = json!({ "seekId": row.id });
            if opened {
                keep_as(&mut tx, &me, request.as_ref(), CREATED, &answer).await?;
            }
            tx.commit().await?;
            if !opened {
                return refused(
                    409,
                    "already_seeking",
                    "You're already looking for a daily game like that one.",
                );
            }
            push_social(app, &[&me]);
            return Ok(created(answer));
        };
        tx.commit().await?;
        // R5440000: the waiting seek is read, not claimed; the game is prepared against it (the statistics'
        // first load can take a minute, the client gives up at 75 s); then one transaction claims it by id
        // and writes the game, so a request cut off before that commit leaves the seek open. The seeks
        // lock is never held across the prepare.
        let game = prepare_between(app, &other, new_uuid(), &me, &frozen, now).await?;
        let mut tx = app.db.begin(Some(&me)).await?;
        tx.daily_lock_account(&me).await?;
        if let Some(kept) = replayed::<Value>(&mut tx, &me, request.as_ref()).await? {
            tx.commit().await?;
            return kept.answer();
        }
        // R3727004, #3842: as `has_room_locked`, before anything is claimed.
        if !has_room_locked(&mut tx, &me, now).await? {
            tx.commit().await?;
            return full();
        }
        let claimed = tx
            .daily_seek_claim(&other.id, (mode, days, format), &me, game.match_id(), now)
            .await?;
        if claimed.is_none() {
            // Taken, canceled, blocked, banned or lapsed since the read: nothing was written.
            tx.commit().await?;
            continue;
        }
        game.create(&mut tx).await?;
        let match_id = game.match_id().to_string();
        let answer = json!({ "matchId": match_id });
        keep_as(&mut tx, &me, request.as_ref(), CREATED, &answer).await?;
        tx.commit().await?;
        game.started();
        push_social(app, &[&me, &other.from_profile]);
        crate::daily::notify::after_move(app, &[&me, &other.from_profile]);
        // R4039000: the seeker who waited is told the game began.
        notify(
            app,
            vec![Notice::new(
                NotificationKind::DailyMove,
                &other.from_profile,
                &me,
                &match_id,
            )],
        )
        .await;
        return Ok(created(answer));
    }
}
