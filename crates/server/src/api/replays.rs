//! Online replays (SPEC §9.3, R768).
//!
//! `GET /api/replays?before=` lists the caller's finished matches within `MATCH_ACTION_RETENTION_DAYS`,
//! paginated by `REPLAY_LIST_PAGE` over the keyset `(ended_at desc, id desc)`: `before` is the previous
//! page's `nextBefore`, and the answer carries the next page's (null on the last). A match ending or a log
//! purged between two page reads shifts no page, as an offset would. Portraits (R641, R642) and opponent
//! usernames (R1436) ride along, flagging replays unplayable under unsupported catalog versions (R767000).
//!
//! `GET /api/replays/:matchId?from=&count=` streams seat-filtered steps (R677, R97, CLAUDE.md rule 7),
//! loadouts (R1834002, R1834003), portraits (R3976000) and shared replays (B52), folded under their
//! original catalog versions and All Random deals (R433, R112).
//!
//! Cached in memory (`REPLAY_CACHE_MATCHES`, `REPLAY_CACHE_TTL_SECONDS`), rate limited to
//! `REPLAY_REQUESTS_PER_MINUTE` per account (R109). An opening not in memory folds a whole game, so those
//! run behind one server-wide permit pool, 1v1 and co-op together (`REPLAY_FOLDS_RUNNING_MAX`): openings
//! of one match share one fold, and one waiting past `REPLAY_FOLD_WAIT_MS` is 429 with `retryAfterMs`
//! (R3500000, R192). A cached page waits for nothing.

use std::collections::BTreeSet;
use std::future::Future;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use indexmap::IndexMap;
use jackioh_engine::config::{REPLAY_CHECKPOINT_EVERY, REPLAY_PAGE_STEPS};
use jackioh_engine::{
    Action, DEFAULT_PORTRAIT, GameOverReason, PerPlayer, PlayerId, PortraitId, ReplayCheckpoints, ReplayOpen,
    ReplayRecord, ReplayRefusal, ReplayStep, Winner,
};
use serde::Serialize;
use serde_json::json;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio::time::{Instant, timeout_at};

use crate::actor::engine::{self, EngineState, Pinned};
use crate::actor::protocol::{automated_mark, automated_of};
use crate::actor::registry::stored_fold_args;
use crate::api::collection::caller_profile;
use crate::api::cursor::{bad_before, join_parts, split_parts, time_part, uuid_part};
use crate::api::http::{
    ApiError, ApiErrorCode, ApiResult, RateLimiter, Req, account_key, bad_request, create_rate_limiter, lock,
    log_warn, now_ms, ok_of, query_number, rate_limited,
};
use crate::app::App;
use crate::config::{
    MS_PER_MINUTE, MS_PER_SECOND, REPLAY_CACHE_MATCHES, REPLAY_CACHE_TTL_SECONDS,
    REPLAY_CURSOR_FUTURE_MAX_MS, REPLAY_FOLD_RETRY_AFTER_MS, REPLAY_FOLD_WAIT_MS, REPLAY_FOLDS_RUNNING_MAX,
    REPLAY_LIST_PAGE, REPLAY_REQUESTS_PER_MINUTE,
};
use crate::db::store::{MatchPhase, Profile, QueueMode, ReplayCursor, ReplayListRow, ReplayRow, ResultRow};
use crate::loadout::{Loadout, SeatCards, SeatLoadout, cards_due, shown_defs};
use crate::notifications::mark_subject;
use crate::notifications::store::NotificationKind;
use crate::social::profiles_by_id;

pub const REPLAY_BUSY_MESSAGE: &str = "other replays are opening right now; try again in a moment";

pub struct Replays {
    pub cache: ReplayCache,
    pub limiter: RateLimiter,
    pub folds: Arc<Semaphore>,
}

impl Default for Replays {
    fn default() -> Replays {
        Replays {
            cache: ReplayCache::default(),
            limiter: create_rate_limiter(REPLAY_REQUESTS_PER_MINUTE, MS_PER_MINUTE),
            folds: Arc::new(Semaphore::new(REPLAY_FOLDS_RUNNING_MAX)),
        }
    }
}

/// The opened replays by match id, least recently used first, with open times: 1v1 and, as
/// `duos::replay::DuosReplayCache`, co-op. They hold whole states, so only their routes read them
/// (CLAUDE.md rule 7). The lock is never held across a fold.
pub struct ReplayCache<T = ReplayOpen> {
    entries: Mutex<IndexMap<String, (i64, Arc<T>)>>,
    /// A turn per match being opened, so concurrent openings fold it once: the holder folds, the others
    /// wait and find its replay kept. An entry lives while a request holds or waits on its turn.
    flights: Mutex<IndexMap<String, Arc<tokio::sync::Mutex<()>>>>,
}

impl<T> Default for ReplayCache<T> {
    fn default() -> Self {
        ReplayCache {
            entries: Mutex::new(IndexMap::new()),
            flights: Mutex::new(IndexMap::new()),
        }
    }
}

/// A request's hold on its match's entry in `ReplayCache::flights`: the last to let go removes it (a
/// count of two, the map's and this handle's, taken under the map's lock).
struct Flight<'a, T> {
    cache: &'a ReplayCache<T>,
    key: &'a str,
    turn: Arc<tokio::sync::Mutex<()>>,
}

impl<T> Drop for Flight<'_, T> {
    fn drop(&mut self) {
        let mut flights = lock(&self.cache.flights);
        if Arc::strong_count(&self.turn) <= 2 {
            flights.shift_remove(self.key);
        }
    }
}

impl<T> ReplayCache<T> {
    fn expire(entries: &mut IndexMap<String, (i64, Arc<T>)>, now: i64) {
        entries.retain(|_, (opened_at, _)| now - *opened_at < REPLAY_CACHE_TTL_SECONDS * MS_PER_SECOND);
    }

    pub fn get(&self, match_id: &str, now: i64) -> Option<Arc<T>> {
        let mut entries = lock(&self.entries);
        Self::expire(&mut entries, now);
        let entry = entries.shift_remove(match_id)?;
        let open = Arc::clone(&entry.1);
        entries.insert(match_id.to_string(), entry);
        Some(open)
    }

    pub fn put(&self, match_id: &str, open: Arc<T>, now: i64) {
        let mut entries = lock(&self.entries);
        Self::expire(&mut entries, now);
        entries.shift_remove(match_id);
        while entries.len() >= REPLAY_CACHE_MATCHES {
            entries.shift_remove_index(0);
        }
        entries.insert(match_id.to_string(), (now, open));
    }

    pub fn held(&self, now: i64) -> usize {
        let mut entries = lock(&self.entries);
        Self::expire(&mut entries, now);
        entries.len()
    }

    pub fn clear(&self) {
        lock(&self.entries).clear();
    }

    fn flight<'a>(&'a self, key: &'a str) -> Flight<'a, T> {
        let turn = Arc::clone(lock(&self.flights).entry(key.to_string()).or_default());
        Flight {
            cache: self,
            key,
            turn,
        }
    }

    /// The replay of `match_id`, from memory or else folded by `fold` and kept. A request waits for its
    /// match's turn and for a permit, `REPLAY_FOLD_WAIT_MS` in all, and is refused with 429 past it
    /// (R192). `fold` holds the permit while it runs, so a fold whose request is dropped still counts.
    pub async fn open<F, Fut>(
        &self,
        folds: &Arc<Semaphore>,
        match_id: &str,
        fold: F,
    ) -> Result<Arc<T>, ApiError>
    where
        F: FnOnce(OwnedSemaphorePermit) -> Fut,
        Fut: Future<Output = Result<T, ApiError>>,
    {
        let busy = || rate_limited(REPLAY_BUSY_MESSAGE, REPLAY_FOLD_RETRY_AFTER_MS);
        let deadline = Instant::now() + Duration::from_millis(REPLAY_FOLD_WAIT_MS);
        // Declared before the guard so it drops after it, and sees the turn let go.
        let flight = self.flight(match_id);
        let _turn = timeout_at(deadline, Arc::clone(&flight.turn).lock_owned())
            .await
            .map_err(|_| busy())?;
        if let Some(open) = self.get(match_id, now_ms()) {
            return Ok(open);
        }
        let permit = timeout_at(deadline, Arc::clone(folds).acquire_owned())
            .await
            .map_err(|_| busy())?
            .map_err(|_| ApiError::internal("the replay folds' permits are closed"))?;
        let open = Arc::new(fold(permit).await?);
        self.put(match_id, Arc::clone(&open), now_ms());
        Ok(open)
    }
}

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ReplayResult {
    Win,
    Loss,
    Draw,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ReplayListing {
    pub match_id: String,
    /// The mode it was made in (R257), or null.
    pub mode: Option<QueueMode>,
    pub ended_at: i64,
    pub seat: PlayerId,
    pub result: ReplayResult,
    pub turns: i64,
    pub steps: i64,
    pub portraits: PerPlayer<PortraitId>,
    pub opponent: ReplayOpponent,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unavailable: Option<ReplayRefusal>,
    /// R6370000: the format an All Random game was dealt in; absent, every shipped set.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<jackioh_engine::Format>,
    /// R8984000: by the seat each account began in, which seats a bot token drove, as `ReplaySteps` marks
    /// them; left out when neither did.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub automated: Option<PerPlayer<bool>>,
}

/// The other seat of a listed match (R1436: keyed by profile id, shown by username). Both are empty for a
/// seat a deleted account left in Postgres (KNOWN DIVERGENCES in `db/pg.rs`); the memory store keeps the
/// id and finds no username.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ReplayOpponent {
    pub profile_id: String,
    pub username: String,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ReplayList {
    pub replays: Vec<ReplayListing>,
    pub next_before: Option<String>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ReplaySteps {
    pub match_id: String,
    pub from: usize,
    pub steps: Vec<ReplayStep>,
    pub total: usize,
    pub loadouts: PerPlayer<SeatLoadout>,
    pub card_loadouts: Vec<SeatCards>,
    pub portraits: PerPlayer<PortraitId>,
    /// R7859002: by engine seat, which seats a bot token drove, as the loadouts froze them; left out when
    /// neither did (a ladder bot's seat never is, R2614000).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub automated: Option<PerPlayer<bool>>,
}

pub(crate) fn check_rate(app: &App, profile_id: &str) -> Result<(), ApiError> {
    let key = account_key(profile_id);
    let now = now_ms();
    if app.replays.limiter.allow(&key, now) {
        return Ok(());
    }
    log_warn("replays.rate_limited", json!({ "key": key }));
    Err(rate_limited(
        "too many replay requests; slow down",
        app.replays.limiter.retry_after_ms(&key, now),
    ))
}

pub(crate) fn cursor_text(cursor: &ReplayCursor) -> String {
    join_parts(&[&cursor.ended_at, &cursor.id])
}

/// R768: a page edge exactly as `cursor_text` writes one (an `ended_at` in `0..=now +
/// REPLAY_CURSOR_FUTURE_MAX_MS` and a lowercase hyphenated uuid), or `None`. The id is validated here,
/// as chat's cursor is (#4838): match ids are uuids, and anything else would make Postgres's
/// `m.id < $4::uuid` cast error while the memory store filters lexically, answering different statuses
/// for the same page. The time is bounded the same way, before `to_timestamp` errors the same way.
pub(crate) fn parse_cursor(text: &str, now: i64) -> Option<ReplayCursor> {
    let [time, id] = split_parts(text)?;
    let cursor = ReplayCursor {
        ended_at: time_part(time, now, REPLAY_CURSOR_FUTURE_MAX_MS)?,
        id: uuid_part(id)?,
    };
    (cursor_text(&cursor) == text).then_some(cursor)
}

pub(crate) fn no_such_replay() -> ApiError {
    ApiError::new(ApiErrorCode::NotFound, "no such replay")
}

/// §2.5: the endings that always name a winner (`DECISIVE_REASONS` in `db/pg.rs`): a hero's death, a
/// concede, a disconnect, an effect's win (R1412), a player voted out (R1843000) and a flight that chose a
/// loss for the other (R1843002). `alt-win` is a draw when both held a win (R850), and `fled` when both
/// fled (R1843002); every other ending is a draw.
fn names_a_winner(reason: GameOverReason) -> bool {
    matches!(
        reason,
        GameOverReason::HeroDeath
            | GameOverReason::Concede
            | GameOverReason::Disconnect
            | GameOverReason::WonByEffect
            | GameOverReason::VotedOut
            | GameOverReason::FledDecisive
    )
}

/// Whether the results row records an ending `winner` won (R677: its players are the seats as the game
/// ended). A winnerless row whose reason names a winner had its winner delete their account (migration
/// 0012), emptying that seat: the emptied seat won. A winnerless `alt-win` or `fled` is a draw.
fn records_winner(result: &ResultRow, winner: Winner) -> bool {
    let seat_of = |profile_id: &str| {
        if profile_id == result.players.0 {
            Some(Winner::P1)
        } else if profile_id == result.players.1 {
            Some(Winner::P2)
        } else {
            None
        }
    };
    match result.winner_profile_id.as_deref() {
        Some(won) => seat_of(won) == Some(winner),
        None if names_a_winner(result.reason) => seat_of("") == Some(winner),
        None if matches!(result.reason, GameOverReason::AltWin | GameOverReason::Fled) => {
            winner == Winner::Draw || seat_of("") == Some(winner)
        }
        None => winner == Winner::Draw,
    }
}

/// The caller's result as their record counts it (`results_record_for`): a winnerless row is a loss when
/// its reason names a winner, else a draw; R1843004: the other player's `fled` is a draw for the caller.
pub(crate) fn result_for(result: &ResultRow, profile_id: &str) -> ReplayResult {
    match result.winner_profile_id.as_deref() {
        Some(winner) if winner == profile_id => ReplayResult::Win,
        Some(_) if jackioh_engine::config::LOSER_DRAWS_REASONS.contains(&result.reason) => ReplayResult::Draw,
        Some(_) => ReplayResult::Loss,
        None if names_a_winner(result.reason) => ReplayResult::Loss,
        None => ReplayResult::Draw,
    }
}

/// R768: a match with no recorded hash is held to its results row: the fold ends with the same winner,
/// reason and turn count.
fn ends_as_recorded(state: &EngineState, result: &ResultRow) -> bool {
    let snapshot = engine::snapshot(state);
    let Some(ended) = snapshot.result else {
        return false;
    };
    records_winner(result, ended.winner)
        && ended.reason == result.reason
        && i64::from(snapshot.turn) == result.turns
}

fn rules_changed() -> ReplayOpen {
    ReplayOpen::Refused {
        reason: ReplayRefusal::RulesChanged,
    }
}

/// R768: the match's log folded once and checked, as the actor's rebuild folds it, under its catalog
/// version (R767000). Run off the runtime; panics on a setup `create_game` refuses.
fn open_folded(replay: &ReplayRow, log: Vec<Action>, mode: Option<QueueMode>) -> ReplayOpen {
    let row = &replay.row;
    // Refused before anything is folded, the legacy check's fold included.
    let pinned = match Pinned::of(&row.catalog_version) {
        Ok(pinned) => pinned,
        Err(reason) => return ReplayOpen::Refused { reason },
    };
    let args = stored_fold_args(row, log, mode);
    pinned.run(|| {
        let final_hash = match &row.final_hash {
            Some(final_hash) => final_hash.clone(),
            None => {
                let folded = engine::fold(pinned, &args);
                if !ends_as_recorded(&folded.state, &replay.result) {
                    return rules_changed();
                }
                engine::hash_state(&folded.state)
            }
        };
        engine::replay_open(
            &args,
            &ReplayRecord {
                catalog_version: row.catalog_version.clone(),
                final_hash,
            },
        )
    })
}

/// R768: `open_folded` in one job off the runtime. The job holds `permit` until it ends, even if its
/// request is dropped (R3500000).
async fn open_uncached(
    app: &App,
    replay: &ReplayRow,
    log: Vec<Action>,
    mode: Option<QueueMode>,
    permit: OwnedSemaphorePermit,
) -> ReplayOpen {
    let folding = replay.clone();
    let opened = engine::off_runtime(app.engine_thread, move || {
        let _permit = permit;
        open_folded(&folding, log, mode)
    })
    .await;
    opened.unwrap_or_else(|message| {
        tracing::error!(event = "replay.open.panicked", matchId = %replay.row.id, message = %message);
        rules_changed()
    })
}

/// The replay of a match the caller may read: in memory, else `log` folded and kept, behind R3500000's
/// turn and permit.
async fn open_replay(
    app: &App,
    replay: &ReplayRow,
    kept: Option<Arc<ReplayOpen>>,
    log: Vec<Action>,
    mode: Option<QueueMode>,
) -> Result<Arc<ReplayOpen>, ApiError> {
    if let Some(open) = kept {
        return Ok(open);
    }
    app.replays
        .cache
        .open(&app.replays.folds, &replay.row.id, |permit| async move {
            Ok(open_uncached(app, replay, log, mode, permit).await)
        })
        .await
}

/// R768000: why a listed match cannot be shown, as far as is known without folding it: a catalog version
/// this build neither is nor carries (R767000), else the refusal of an opening still kept. Any other
/// match lists as openable.
fn known_refusal(app: &App, listed: &ReplayListRow, now: i64) -> Option<ReplayRefusal> {
    if let Err(reason) = Pinned::of(&listed.catalog_version) {
        return Some(reason);
    }
    match app.replays.cache.get(&listed.id, now)?.as_ref() {
        ReplayOpen::Refused { reason } => Some(*reason),
        ReplayOpen::Ready { .. } => None,
    }
}

/// R677: the seat the account that began in `home` plays at step `from`, and for how many steps (up to
/// `count`) it keeps playing it, so a page never spans a Glitch's swap. Read off the states as
/// `replay_page` reads them, from the kept state at or before `from`.
pub(crate) fn seat_run(
    pinned: Pinned,
    checkpoints: &ReplayCheckpoints,
    home: PlayerId,
    from: usize,
    count: usize,
) -> (PlayerId, usize) {
    let end = (from + count).min(checkpoints.accepted.len() + 1);
    let mut at = from - from % REPLAY_CHECKPOINT_EVERY;
    let Some(mut state) = checkpoints.states.get(at / REPLAY_CHECKPOINT_EVERY).cloned() else {
        return (home, 1);
    };
    while at < from {
        state = engine::reduce(pinned, &state, &checkpoints.accepted[at]).state;
        at += 1;
    }
    let seat = engine::seat_played_by(&state, home);
    let mut run = 1;
    while at + 1 < end {
        state = engine::reduce(pinned, &state, &checkpoints.accepted[at]).state;
        at += 1;
        if engine::seat_played_by(&state, home) != seat {
            break;
        }
        run += 1;
    }
    (seat, run)
}

fn home_seat(players: &(String, String), profile_id: &str) -> PlayerId {
    if players.0 == profile_id {
        PlayerId::P1
    } else {
        PlayerId::P2
    }
}

fn portraits_of(portraits: Option<(PortraitId, PortraitId)>) -> PerPlayer<PortraitId> {
    let (p1, p2) = portraits.unwrap_or((DEFAULT_PORTRAIT, DEFAULT_PORTRAIT));
    PerPlayer::new(p1, p2)
}

pub(crate) fn opponent_of<'a>(players: &'a (String, String), profile_id: &str) -> &'a str {
    match home_seat(players, profile_id) {
        PlayerId::P1 => &players.1,
        PlayerId::P2 => &players.0,
    }
}

/// R1436: one batched read of the opponents' profiles for a page of [`ReplayListRow`], keyed by id.
/// A deleted seat's empty id is never looked up; a profile the store does not know stays absent and
/// each caller falls back to its own default. The ids go through [`profiles_by_id`], so a page against
/// one opponent asks the store for that profile once.
pub(crate) async fn opponent_profiles(
    tx: &mut Tx<'_>,
    rows: &[ReplayListRow],
    viewer_id: &str,
) -> Result<IndexMap<String, Profile>, StoreError> {
    let opponents: Vec<String> = rows
        .iter()
        .map(|row| opponent_of(&row.players, viewer_id))
        .filter(|opponent| !opponent.is_empty())
        .map(str::to_string)
        .collect();
    profiles_by_id(tx, &opponents).await
}

pub async fn list_replays(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    check_rate(app, &profile.id)?;
    if req.query.contains_key("offset") {
        return Err(bad_request("offset is gone; page with ?before= instead"));
    }
    let now = now_ms();
    let before = match req.query.get("before").map(|text| text.trim()) {
        None | Some("") => None,
        Some(text) => Some(parse_cursor(text, now).ok_or_else(bad_before)?),
    };
    let page = REPLAY_LIST_PAGE as i64;

    // One past the page, to know whether another follows, each row paired with its mode in one batched
    // read. No log is read and no replay opened: `known_refusal` folds nothing.
    let mut tx = app.db.begin(None).await?;
    let mut entries = tx.replays_list_with_modes(&profile.id, page + 1, before).await?;
    let more = entries.len() > REPLAY_LIST_PAGE;
    entries.truncate(REPLAY_LIST_PAGE);
    let profiles = opponent_profiles(&mut tx, &entries, &profile.id).await?;
    tx.commit().await?;

    let mut replays = Vec::with_capacity(entries.len());
    for entry in &entries {
        let opponent = opponent_of(&entry.players, &profile.id);
        replays.push(ReplayListing {
            match_id: entry.id.clone(),
            mode: entry.mode,
            ended_at: entry.result.ended_at,
            seat: home_seat(&entry.players, &profile.id),
            result: result_for(&entry.result, &profile.id),
            turns: entry.result.turns,
            steps: entry.actions + 1,
            portraits: portraits_of(entry.portraits),
            opponent: ReplayOpponent {
                profile_id: opponent.to_string(),
                username: profiles.get(opponent).map(Profile::username).unwrap_or_default(),
            },
            unavailable: known_refusal(app, entry, now),
            format: entry.format,
            automated: automated_mark(PerPlayer::new(entry.automated.0, entry.automated.1)),
        });
    }
    // The keyset's edge: the last shown row, whose page holds what follows it. `more` means the fetch
    // held one past the page, so the page is full and a last row answers.
    let next_before = if more {
        entries.last().map(|last| {
            cursor_text(&ReplayCursor {
                ended_at: last.result.ended_at,
                id: last.id.clone(),
            })
        })
    } else {
        None
    };
    ok_of(&ReplayList { replays, next_before })
}

pub async fn get_replay(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    check_rate(app, &profile.id)?;
    let match_id = req.params.get("matchId").map(String::as_str).unwrap_or("");
    let (from, count) = page_query(&req)?;

    let mut tx = app.db.begin(None).await?;
    // The seat check comes first and answers what an unknown id answers, so a seatless account learns
    // nothing about the match. B52's friend holding a share reads from the sharer's seat (`replay_reader`).
    let Some((seats, reader)) = replay_reader(&mut tx, match_id, &profile.id).await? else {
        return Err(no_such_replay());
    };
    let page = seat_page(app, tx, &seats, match_id, from, count, |players| {
        home_seat(players, &reader)
    })
    .await?;
    // R4233000: a friend opening a replay shared with them marks its row read, once the page is built. Only
    // the caller's own `replayShared` rows are marked, so a sharer's open and refused or failed opens
    // mark nothing.
    mark_subject(
        app,
        &profile.id,
        &[NotificationKind::ReplayShared],
        match_id,
        None,
    )
    .await;
    ok_of(&page)
}

/// R768: a replay page's `?from=` (default 0) and `?count=` (default `REPLAY_PAGE_STEPS`, at least 1).
pub(crate) fn page_query(req: &Req) -> Result<(usize, usize), ApiError> {
    let from = query_number(
        req,
        "from",
        0,
        usize::MAX,
        "from must be a whole number",
        "from must be a whole number",
    )?
    .unwrap_or(0);
    let count = query_number(
        req,
        "count",
        1,
        usize::MAX,
        "count must be a whole number",
        "count must be at least 1",
    )?
    .unwrap_or(REPLAY_PAGE_STEPS);
    Ok((from, count))
}

/// R768, R6024000: the page of `match_id`'s replay from `from`, read from the seat `home_of` names (the
/// home seat, R677, given the match's two accounts), once the caller is known to read it from there. 409
/// while the match is live, 404 with no result row, 410 `expired` once its log is purged, and
/// `replay_unavailable` when it cannot be shown. Commits `tx` before it folds.
pub(crate) async fn seat_page(
    app: &App,
    mut tx: Tx<'_>,
    seats: &MatchSeats,
    match_id: &str,
    from: usize,
    count: usize,
    home_of: impl FnOnce(&(String, String)) -> PlayerId,
) -> Result<ReplaySteps, ApiError> {
    let now = now_ms();
    if seats.phase != MatchPhase::Over {
        return Err(ApiError::new(
            ApiErrorCode::Conflict,
            "this match has not finished",
        ));
    }
    let Some(replay) = tx.replays_get(match_id).await? else {
        return Err(no_such_replay());
    };
    if replay.actions == 0 {
        return Err(ApiError::new(ApiErrorCode::Gone, "expired"));
    }
    let kept = app.replays.cache.get(match_id, now);
    let (log, mode) = match kept {
        Some(_) => (Vec::new(), None),
        None => (
            tx.matches_actions(match_id)
                .await?
                .into_iter()
                .map(|row| row.action)
                .collect(),
            tx.matches_mode_of(match_id).await?,
        ),
    };
    tx.commit().await?;

    let open = open_replay(app, &replay, kept, log, mode).await?;
    let (total, checkpoints) = match open.as_ref() {
        ReplayOpen::Refused { reason } => {
            return Err(ApiError::with_details(
                ApiErrorCode::ReplayUnavailable,
                format!("this replay cannot be shown: {reason}"),
                json!({ "reason": reason }),
            ));
        }
        ReplayOpen::Ready { steps, checkpoints } => (*steps, checkpoints),
    };
    if from >= total {
        return Err(bad_request(format!("no step {from}: this replay has {total}")));
    }
    let (seat, run) = seat_run(
        Pinned::of_checkpoints(checkpoints),
        checkpoints,
        home_of(&replay.row.players),
        from,
        count.min(REPLAY_PAGE_STEPS),
    );
    let page = engine::replay_page(checkpoints, seat, from, run);
    let loadouts = replay
        .row
        .loadouts
        .clone()
        .unwrap_or_else(|| (Loadout::defaults(), Loadout::defaults()));
    let dealt = checkpoints
        .states
        .first()
        .map(engine::dealt_cards)
        .unwrap_or_default();
    let shown: BTreeSet<(PlayerId, String)> = page
        .steps
        .iter()
        .flat_map(|step| shown_defs(&step.view, &dealt))
        .collect();
    let card_loadouts = cards_due(&shown, &loadouts, &mut BTreeSet::new());
    let automated = automated_mark(automated_of(&loadouts));
    Ok(ReplaySteps {
        match_id: replay.row.id.clone(),
        from: page.from,
        steps: page.steps,
        total,
        loadouts: PerPlayer::new(loadouts.0.seat, loadouts.1.seat),
        card_loadouts,
        portraits: portraits_of(replay.row.portraits),
        automated,
    })
}

use crate::db::store::{MatchSeats, StoreError, Tx};

/// B52: whose seat `caller` reads the replay of `match_id` from, with the match's seats: their own when
/// they held one; else, for a finished match, the first seat holder who shared it with them and is still
/// their friend, neither blocking the other (`shares_sharers`). `None` for anyone else, who gets what an
/// unknown id gets, so an unshare, an unfriend or a block ends the read at once.
async fn replay_reader(
    tx: &mut Tx<'_>,
    match_id: &str,
    caller: &str,
) -> Result<Option<(MatchSeats, String)>, StoreError> {
    let Some(seats) = tx.matches_seats(match_id).await? else {
        return Ok(None);
    };
    if seats.players.iter().any(|player| player == caller) {
        return Ok(Some((seats, caller.to_string())));
    }
    if seats.phase != MatchPhase::Over {
        return Ok(None);
    }
    let sharer = tx
        .shares_sharers(match_id, caller)
        .await?
        .into_iter()
        .find(|sharer| seats.players.contains(sharer));
    Ok(sharer.map(|sharer| (seats, sharer)))
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    const FOLD_MS: u64 = 10;

    fn folds() -> Arc<Semaphore> {
        Arc::new(Semaphore::new(REPLAY_FOLDS_RUNNING_MAX))
    }

    fn flights_held(cache: &ReplayCache<usize>) -> usize {
        lock(&cache.flights).len()
    }

    #[tokio::test(start_paused = true)]
    async fn r3500000_concurrent_opens_of_one_match_fold_it_once() {
        let (cache, folds) = (ReplayCache::<usize>::default(), folds());
        let folded = AtomicUsize::new(0);
        let open = || {
            cache.open(&folds, "m-1", |_permit| async {
                folded.fetch_add(1, Ordering::SeqCst);
                tokio::time::sleep(Duration::from_millis(FOLD_MS)).await;
                Ok(7)
            })
        };
        let (a, b, c) = tokio::join!(open(), open(), open());
        assert_eq!(folded.load(Ordering::SeqCst), 1);
        for answer in [a, b, c] {
            assert_eq!(*answer.expect("every open answers"), 7);
        }
        assert_eq!(cache.held(now_ms()), 1);
        assert_eq!(flights_held(&cache), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn r3500000_opens_of_different_matches_never_exceed_the_fold_cap() {
        let (cache, folds) = (Arc::new(ReplayCache::<usize>::default()), folds());
        let (running, peak) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let opens: Vec<_> = (0..6)
            .map(|n| {
                let (cache, folds) = (Arc::clone(&cache), Arc::clone(&folds));
                let (running, peak) = (Arc::clone(&running), Arc::clone(&peak));
                tokio::spawn(async move {
                    cache
                        .open(&folds, &format!("m-{n}"), |permit| async move {
                            let _permit = permit;
                            let now = running.fetch_add(1, Ordering::SeqCst) + 1;
                            peak.fetch_max(now, Ordering::SeqCst);
                            tokio::time::sleep(Duration::from_millis(FOLD_MS)).await;
                            running.fetch_sub(1, Ordering::SeqCst);
                            Ok(n)
                        })
                        .await
                })
            })
            .collect();
        for open in opens {
            open.await.expect("the task ran").expect("every open answers");
        }
        let peak = peak.load(Ordering::SeqCst);
        assert!((1..=REPLAY_FOLDS_RUNNING_MAX).contains(&peak), "peak {peak}");
        assert_eq!(cache.held(now_ms()), 6);
        assert_eq!(flights_held(&cache), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn r3500000_an_open_waiting_for_a_long_fold_of_its_match_is_a_429_and_leaves_the_fold_alone() {
        let (cache, folds) = (ReplayCache::<usize>::default(), folds());
        let folded = AtomicUsize::new(0);
        let long_fold = Duration::from_millis(REPLAY_FOLD_WAIT_MS * 2);
        let first = cache.open(&folds, "m-1", |_permit| async {
            folded.fetch_add(1, Ordering::SeqCst);
            tokio::time::sleep(long_fold).await;
            Ok(7)
        });
        let second = async {
            tokio::time::sleep(Duration::from_millis(1)).await;
            cache
                .open(&folds, "m-1", |_permit| async {
                    folded.fetch_add(1, Ordering::SeqCst);
                    Ok(8)
                })
                .await
        };
        let (first, second) = tokio::join!(first, second);
        assert_eq!(*first.expect("the fold that holds the turn answers"), 7);
        let error = second.expect_err("the turn is not free for the whole wait");
        assert_eq!(error.code, ApiErrorCode::RateLimited);
        assert_eq!(error.retry_after_ms, Some(REPLAY_FOLD_RETRY_AFTER_MS));
        assert_eq!(folded.load(Ordering::SeqCst), 1);
        assert_eq!(cache.held(now_ms()), 1);
        assert_eq!(flights_held(&cache), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn r3500000_an_open_past_the_wait_is_a_429_with_retry_after_ms() {
        let (cache, folds) = (ReplayCache::<usize>::default(), folds());
        let taken = Arc::clone(&folds)
            .acquire_many_owned(u32::try_from(REPLAY_FOLDS_RUNNING_MAX).expect("a small cap"))
            .await
            .expect("the permits are free");
        let folded = AtomicUsize::new(0);
        let error = cache
            .open(&folds, "m-1", |_permit| async {
                folded.fetch_add(1, Ordering::SeqCst);
                Ok(1)
            })
            .await
            .expect_err("no permit is free for the whole wait");
        assert_eq!(error.code, ApiErrorCode::RateLimited);
        assert_eq!(error.message, REPLAY_BUSY_MESSAGE);
        assert_eq!(error.retry_after_ms, Some(REPLAY_FOLD_RETRY_AFTER_MS));
        assert_eq!(folded.load(Ordering::SeqCst), 0);
        assert_eq!(cache.held(now_ms()), 0);
        assert_eq!(flights_held(&cache), 0);

        drop(taken);
        let opened = cache
            .open(&folds, "m-1", |_permit| async { Ok(2) })
            .await
            .expect("a permit is free again");
        assert_eq!(*opened, 2);
    }

    fn list_row(id: &str, players: (&str, &str)) -> ReplayListRow {
        ReplayListRow {
            id: id.to_string(),
            players: (players.0.to_string(), players.1.to_string()),
            catalog_version: String::new(),
            ranked: None,
            portraits: None,
            result: ResultRow {
                match_id: id.to_string(),
                players: (players.0.to_string(), players.1.to_string()),
                winner_profile_id: None,
                reason: GameOverReason::Concede,
                turns: 1,
                ended_at: 1,
                rating_before: (0.0, 0.0),
                rating_after: (0.0, 0.0),
            },
            actions: 1,
            mode: None,
            format: None,
            automated: (false, false),
        }
    }

    #[tokio::test]
    async fn opponent_profiles_skips_empty_and_unknown() {
        use crate::db::store::Db;

        let db = Db::fake();
        if let Db::Fake(data) = &db {
            let mut data = data.lock().await;
            data.seed_profile(json!({ "id": "viewer", "username": "Viewer" }));
            data.seed_profile(json!({ "id": "opp-a", "username": "OppA" }));
            data.seed_profile(json!({ "id": "opp-b", "username": "OppB" }));
        }
        // A normal opponent on each seat, a deleted seat's empty id, and a profile the store
        // does not know.
        let rows = [
            list_row("m-1", ("viewer", "opp-a")),
            list_row("m-2", ("opp-b", "viewer")),
            list_row("m-3", ("viewer", "")),
            list_row("m-4", ("viewer", "gone")),
        ];
        let mut tx = db.begin(None).await.expect("the fake begins");
        let profiles = opponent_profiles(&mut tx, &rows, "viewer")
            .await
            .expect("the fake reads");
        assert_eq!(profiles.len(), 2);
        assert_eq!(
            profiles.get("opp-a").map(Profile::username),
            Some("OppA".to_string())
        );
        assert_eq!(
            profiles.get("opp-b").map(Profile::username),
            Some("OppB".to_string())
        );
        assert!(profiles.get("gone").is_none());
        assert!(profiles.get("").is_none());
    }

    #[tokio::test]
    async fn opponent_profiles_one_lookup_for_a_repeated_opponent() {
        use crate::db::store::Db;

        let db = Db::fake();
        if let Db::Fake(data) = &db {
            let mut data = data.lock().await;
            data.seed_profile(json!({ "id": "viewer", "username": "Viewer" }));
            data.seed_profile(json!({ "id": "opp-a", "username": "OppA" }));
        }
        // The same opponent on both seats across three rows, and a deleted seat.
        let rows = [
            list_row("m-1", ("viewer", "opp-a")),
            list_row("m-2", ("opp-a", "viewer")),
            list_row("m-3", ("viewer", "opp-a")),
            list_row("m-4", ("viewer", "")),
        ];
        let mut tx = db.begin(None).await.expect("the fake begins");
        let profiles = opponent_profiles(&mut tx, &rows, "viewer")
            .await
            .expect("the fake reads");
        let alone = opponent_profiles(&mut tx, &rows[..1], "viewer")
            .await
            .expect("the fake reads");
        drop(tx);
        assert_eq!(profiles.len(), 1);
        assert_eq!(
            profiles.get("opp-a").map(Profile::username),
            Some("OppA".to_string())
        );
        assert_eq!(profiles, alone);
        // The store was asked once per page, for `opp-a` once: no repeat, no deleted seat's empty id.
        if let Db::Fake(data) = &db {
            let reads = data.lock().await.profile_reads.clone();
            assert_eq!(reads, vec![vec!["opp-a".to_string()]; 2]);
        }
    }

    fn page_req(query: &[(&str, &str)]) -> Req {
        Req {
            caller: None,
            params: IndexMap::new(),
            query: query
                .iter()
                .map(|(name, value)| (name.to_string(), value.to_string()))
                .collect(),
            body: json!({}),
            address: String::new(),
            headers: axum::http::HeaderMap::new(),
        }
    }

    #[test]
    fn page_query_defaults_messages_and_trims_spaces() {
        assert_eq!(
            page_query(&page_req(&[])).expect("absent means the defaults"),
            (0, REPLAY_PAGE_STEPS)
        );
        assert_eq!(
            page_query(&page_req(&[("from", " 5 "), ("count", " 3 ")])).expect("surrounding spaces parse"),
            (5, 3)
        );
        let refused = page_query(&page_req(&[("count", "0")])).expect_err("`?count=0` is refused");
        assert_eq!(refused.message, "count must be at least 1");
        let refused = page_query(&page_req(&[("from", "x")])).expect_err("`?from=x` is refused");
        assert_eq!(refused.message, "from must be a whole number");
        let refused = page_query(&page_req(&[("count", "abc")])).expect_err("`?count=abc` is refused");
        assert_eq!(refused.message, "count must be a whole number");
    }
}
