//! A daily game's play (SPEC §9.13, #3727): nothing of it stays in memory between moves. Every request
//! loads the `matches` row, the `daily_games` row, the log and the checkpoint, and folds the game; an
//! action is reduced, then written in one transaction (R8852000). No match actor (§9.2):
//! `Registry::rebuild` refuses a daily id.
//!
//! - `GET /api/daily`: the caller's games, challenges and seeks, and how many games wait on them.
//! - `GET /api/daily/games/:matchId`: one game as the caller's seat sees it: view, legal actions and
//!   attack forecast (R3855000). A finished game whose log the purge took answers its list row with
//!   `expired: true` and no view, never folded (R3934000).
//! - `POST /api/daily/games/:matchId/actions` `{after, nonce, action}`: one action sent after the log's
//!   last row `after`: a retry applies once (its nonce is logged), a stale one is refused (`stale`).
//!
//! Any read past a deadline settles the game first (R3727000): the holder of the move loses,
//! `disconnectExpired` under the nonce `srv-daily-<seq>`, as the sweep (`daily::notify`) would.

use std::panic::AssertUnwindSafe;
use std::sync::Arc;

use serde_json::{Value, json};

use jackioh_engine::{
    Action, ActionBody, CombatForecast, FormatPick, GameOverReason, PlayerId, PortraitId, Winner, opponent_of,
};
use jackioh_shared::host::SERVER_NONCE_PREFIX;
use jackioh_shared::host::daily::{
    DailyBoard, DailyClock, daily_allows, daily_board, daily_expired, daily_legal, daily_sync,
};

use crate::actor::checkpoint::{self, CheckpointBody};
use crate::actor::contracts::{RecordResultInput, VoidMatchInput};
use crate::actor::engine::{self, EngineState, Pinned};
use crate::actor::protocol::{client_nonce, parse_action_body};
use crate::actor::registry::{Prepared, panic_text, pinned_for, prepare_match, stored_fold_args};
use crate::actor::rooms::with_format;
use crate::actor::telemetry::Recorder;
use crate::api::collection::caller_profile;
use crate::api::http::{ApiError, ApiResult, Req, bad_request, json as json_response, now_ms, ok, to_json};
use crate::api::results::{record_result, seats_of, void_match};
use crate::app::App;
use crate::bug_reports::{Finding, FoundIn, refused_rows};
use crate::config::{DAILY_RECENT_FINISHED, DAILY_SETTLE_ATTEMPTS};
use crate::daily::invites::{format_pick_of, stored_choice};
use crate::daily::told::{Told, tell};
use crate::daily::turn::seen_on_board;
use crate::db::store::{
    DailyGameRow, DailyInviteKind, DailyInviteRow, MatchActionRow, MatchCheckpointRow, MatchRow, MatchStatus,
    Profile, QueueMode, StartMatchInput, StoreError, Tx,
};
use crate::notifications::Notice;
use crate::notifications::store::NotificationKind;
use crate::social::{PlayerRef, not_found, param, profiles_by_id};

/// A daily step's future, boxed: opt-level 0 (the e2e server) gives each inline await a stack slot (#8506).
pub(crate) type Boxed<'a, T> = std::pin::Pin<Box<dyn Future<Output = T> + Send + 'a>>;

pub(crate) struct Loaded {
    pub match_row: MatchRow,
    pub daily: DailyGameRow,
    pub log: Vec<MatchActionRow>,
    pub state: Box<EngineState>,
    pub pinned: Pinned,
}

impl Loaded {
    pub fn last_seq(&self) -> i64 {
        self.log.last().map_or(0, |row| row.seq)
    }

    pub fn seat_of(&self, profile_id: &str) -> Option<PlayerId> {
        let home = home_of(&self.daily, profile_id)?;
        Some(engine::seat_played_by(&self.state, home))
    }

    pub fn account_at(&self, seat: PlayerId) -> &str {
        account_at(&self.daily, seat, self.daily.board.seats_swapped)
    }

    fn over(&self) -> bool {
        self.state.result.is_some()
    }
}

pub(crate) fn home_of(daily: &DailyGameRow, profile_id: &str) -> Option<PlayerId> {
    if daily.players.0 == profile_id {
        Some(PlayerId::P1)
    } else if daily.players.1 == profile_id {
        Some(PlayerId::P2)
    } else {
        None
    }
}

fn account_at(daily: &DailyGameRow, seat: PlayerId, swapped: bool) -> &str {
    let first = (seat == PlayerId::P1) != swapped;
    if first { &daily.players.0 } else { &daily.players.1 }
}

fn seat_now(daily: &DailyGameRow, profile_id: &str) -> Option<PlayerId> {
    let home = home_of(daily, profile_id)?;
    Some(if daily.board.seats_swapped {
        opponent_of(home)
    } else {
        home
    })
}

fn lost_on_time(board: &DailyBoard) -> bool {
    board
        .result
        .is_some_and(|result| result.reason == GameOverReason::Disconnect)
}

pub(crate) struct Stored {
    pub match_row: MatchRow,
    pub daily: DailyGameRow,
    log: Vec<MatchActionRow>,
    saved: Option<MatchCheckpointRow>,
}

/// What a player's answer reads beside the game.
#[derive(Default)]
pub(crate) struct Around {
    opponent: Option<Profile>,
    running: Vec<DailyGameRow>,
}

impl Stored {
    pub fn moves_gone(&self) -> bool {
        self.daily.ended_at.is_some() && self.log.is_empty()
    }

    pub fn last_seq(&self) -> i64 {
        self.log.last().map_or(0, |row| row.seq)
    }
}

pub(crate) fn load<'a>(app: &'a Arc<App>, match_id: &'a str) -> Boxed<'a, Result<Option<Loaded>, ApiError>> {
    Box::pin(load_unboxed(app, match_id))
}

async fn load_unboxed(app: &Arc<App>, match_id: &str) -> Result<Option<Loaded>, ApiError> {
    match read_stored(app, match_id, None).await? {
        Some((stored, _)) => Ok(Some(Box::pin(fold_stored(app, stored)).await?)),
        None => Ok(None),
    }
}

/// The game's rows and, for `reader` when they play it, what their answer reads beside them.
pub(crate) async fn read_stored(
    app: &Arc<App>,
    match_id: &str,
    reader: Option<&str>,
) -> Result<Option<(Stored, Around)>, ApiError> {
    let mut tx = app.db.begin(None).await?;
    let daily = tx.daily_games_get(match_id).await?;
    let match_row = match &daily {
        Some(_) => tx.matches_get(match_id).await?,
        None => None,
    };
    let (Some(daily), Some(match_row)) = (daily, match_row) else {
        tx.commit().await?;
        return Ok(None);
    };
    let log = tx.matches_actions(match_id).await?;
    let saved = tx.matches_checkpoint(match_id).await?;
    let mut around = Around::default();
    if let Some(me) = reader
        && let Some(home) = home_of(&daily, me)
    {
        let opponent_id = account_at(&daily, opponent_of(home), false);
        if !opponent_id.is_empty() {
            around.opponent = tx.profiles_get_by_id(opponent_id).await?;
        }
        around.running = tx.daily_games_of(me, 0).await?;
    }
    tx.commit().await?;
    let stored = Stored {
        match_row,
        daily,
        log,
        saved,
    };
    Ok(Some((stored, around)))
}

pub(crate) fn fold_stored<'a>(app: &'a Arc<App>, stored: Stored) -> Boxed<'a, Result<Loaded, ApiError>> {
    Box::pin(fold_stored_unboxed(app, stored))
}

async fn fold_stored_unboxed(app: &Arc<App>, stored: Stored) -> Result<Loaded, ApiError> {
    let Stored {
        match_row,
        daily,
        log,
        saved,
    } = stored;
    let match_id = match_row.id.as_str();
    // R388, R767000, R3727005: the catalog the game started on.
    let pinned = pinned_for(&match_row);
    let args = stored_fold_args(
        &match_row,
        log.iter().map(|row| row.action.clone()).collect(),
        Some(daily.mode),
    );
    let (row, rows) = (match_row.clone(), log.clone());
    // #1035: off the runtime, as a rebuild folds. #1169: from a passing checkpoint, else the log, and
    // R8433000: from a checkpoint of another rules build when the whole log's fold refuses a row.
    let (folded, other_rules) = engine::off_runtime(app.engine_thread, move || {
        let Some(saved) = saved else {
            return (engine::fold(pinned, &args), None);
        };
        if let Ok(body) = checkpoint::verify(&saved, &row, &rows) {
            let tail = checkpoint::tail_after(&rows, saved.seq);
            return (checkpoint::fold_tail(pinned, body.state, tail), None);
        }
        let folded = engine::fold(pinned, &args);
        if folded.errors.is_empty() {
            return (folded, None);
        }
        let Ok(body) = checkpoint::verify_other_rules(&saved, &row, &rows) else {
            return (folded, None);
        };
        let tail = checkpoint::tail_after(&rows, saved.seq);
        let mut resumed = checkpoint::fold_tail(pinned, body.state, tail);
        resumed.errors = checkpoint::refusals_of(folded.errors, resumed.errors);
        (resumed, Some(saved.seq))
    })
    .await
    .map_err(ApiError::internal)?;
    if let Some(seq) = other_rules {
        // R8433000: refused for its rules, resumed all the same; only the seq, never the body.
        tracing::warn!(
            event = "daily.checkpoint.resumed",
            matchId = %match_id,
            seq = seq,
            reason = checkpoint::Refusal::Rules.as_str(),
        );
    }
    if !folded.errors.is_empty() && daily.ended_at.is_some() {
        // R8481000: a finished game keeps its result, and a later build's rules may refuse its rows
        // (R767000), so opening it is logged and files nothing.
        tracing::warn!(event = "daily.fold.finished", matchId = %match_id, errors = ?folded.errors);
    } else if !folded.errors.is_empty() {
        // §9.3: the engine refused an action it once accepted. The game goes on from what folds (R8433000:
        // from its checkpoint as played, when one of another rules build passes every other check); the
        // night bot hears of it under its own signature (R8433002).
        tracing::error!(event = "daily.fold.errors", matchId = %match_id, errors = ?folded.errors);
        app.bug_reports.file(
            app.env.deployed_commit.as_deref(),
            Finding {
                match_id: match_id.to_string(),
                found_in: FoundIn::DailyRebuild,
                catalog_version: match_row.catalog_version.clone(),
                actions: log.len(),
                refused: refused_rows(&log, &folded.errors),
            },
        );
    }
    let loaded = Loaded {
        match_row,
        daily,
        log,
        state: Box::new(folded.state),
        pinned,
    };
    // R8433000: the state as played, stored again under this build's rules at the log's head, so the next
    // read resumes from it and folds the whole log no more. A checkpoint at the head already is kept: the
    // store replaces one only with a later seq (#4291), so the game's next action stores it.
    if !loaded.over() && other_rules.is_some_and(|seq| seq < loaded.last_seq()) {
        Box::pin(store_checkpoint(app, &loaded, now_ms())).await;
    }
    Ok(loaded)
}

pub(crate) enum Applied {
    /// Stored; the caller queues what it tells.
    Done(Done),
    Clash,
    Refused(String),
}

/// What a stored action has to tell: the feed's notices, and whose move it changed. Whether it ended the
/// game is the [`Loaded`] game's own result.
pub(crate) struct Done {
    notices: Vec<Notice>,
    passed: Passed,
}

/// R9531000: the accounts an action changed the move for, told apart by account and never by seat: R677's
/// swap trades the seats in the middle of an action.
#[derive(Debug, Default, PartialEq, Eq)]
struct Passed {
    /// Each account that holds a move it did not hold before: none, or one under another key.
    gained: Vec<String>,
    /// Each account that held a move and holds none.
    lost: Vec<String>,
}

/// [`Passed`] between two clocks of `daily`'s game, each with whether its accounts held each other's
/// seats. `daily_sync` keeps a hold only while its seat holds the same move (its key).
fn passed(daily: &DailyGameRow, before: (&DailyClock, bool), after: (&DailyClock, bool)) -> Passed {
    let held = |(clock, swapped): (&DailyClock, bool)| -> Vec<(String, String)> {
        clock
            .holds
            .iter()
            .map(|hold| {
                let account = account_at(daily, hold.player, swapped).to_string();
                (account, hold.key.clone())
            })
            .collect()
    };
    let (was, is) = (held(before), held(after));
    Passed {
        gained: is
            .iter()
            .filter(|hold| !was.contains(hold))
            .map(|(account, _)| account.clone())
            .collect(),
        lost: was
            .iter()
            .filter(|(account, _)| !is.iter().any(|(holder, _)| holder == account))
            .map(|(account, _)| account.clone())
            .collect(),
    }
}

/// Reduces `action` at `now`, stores it (`write`) and records the result when the game ended.
pub(crate) fn apply<'a>(
    app: &'a Arc<App>,
    loaded: &'a mut Loaded,
    action: Action,
    now: i64,
) -> Boxed<'a, Result<Applied, ApiError>> {
    Box::pin(apply_unboxed(app, loaded, action, now))
}

async fn apply_unboxed(
    app: &Arc<App>,
    loaded: &mut Loaded,
    action: Action,
    now: i64,
) -> Result<Applied, ApiError> {
    let pinned = loaded.pinned;
    let reduced = std::panic::catch_unwind(AssertUnwindSafe(|| {
        engine::reduce_watched(pinned, &loaded.state, &action, action.player_id)
    }))
    .map_err(|payload| ApiError::internal(panic_text(payload)))?;
    if let Some(error) = reduced.error {
        return Ok(Applied::Refused(error));
    }
    let state = reduced.state;
    // R4039000: who sent it, as the seats stood before it (R677); the feed never tells them of it.
    let sender = loaded.account_at(action.player_id).to_string();
    // R4233000: the server's own `disconnectExpired` is not its sender's act (R270 names its nonce): a
    // loss on time still tells its loser; a player's own concession or winning blow is told read.
    let own = !action.nonce.starts_with(SERVER_NONCE_PREFIX);
    let clock = daily_sync(&loaded.daily.clock, &state, now);
    let board = daily_board(&state);
    let ended_at = state.result.is_some().then_some(now);
    let row = MatchActionRow {
        match_id: loaded.match_row.id.clone(),
        seq: loaded.last_seq() + 1,
        // R9991001: the row keeps what the judge decided.
        action: jackioh_engine::subsystems::recorded(action, &state),
        at: now,
    };
    // The clock's seq, not the log's: `load` reads the two in turn, so a move committed between them
    // leaves the log one row ahead of its clock, and a write after the log's seq would store a clock
    // older than the log. After the clock's, it clashes and reads again.
    let after = loaded.daily.seq;
    let step = Step {
        row: &row,
        after,
        clock: &clock,
        board: &board,
        ended_at,
    };
    // R8433001: a finished game stores no checkpoint; its result drops the one it held.
    let saved = match ended_at {
        None => checkpoint_of(loaded, &state, &row, now),
        Some(_) => None,
    };
    let mut wrote = Box::pin(write(app, &step, saved.as_ref())).await;
    if let Err(WriteError::Checkpoint(error)) = &wrote {
        checkpoint_failed(&row.match_id, row.seq, &error.to_string());
        wrote = Box::pin(write(app, &step, None)).await;
    }
    match wrote {
        Ok(true) => {}
        Ok(false) => return Ok(Applied::Clash),
        Err(WriteError::Checkpoint(error) | WriteError::Move(error)) => return Err(error.into()),
    }

    loaded.log.push(row);
    *loaded.state = state;
    loaded.daily.next_deadline_at = clock.next_deadline();
    loaded.daily.seq = after + 1;
    let before = std::mem::replace(&mut loaded.daily.clock, clock);
    let swapped_before = loaded.daily.board.seats_swapped;
    loaded.daily.board = board;
    loaded.daily.ended_at = ended_at;
    if loaded.over() {
        Box::pin(record(app, loaded, now)).await;
    }
    let passed = passed(
        &loaded.daily,
        (&before, swapped_before),
        (&loaded.daily.clock, loaded.daily.board.seats_swapped),
    );
    let notices = feed_notices(loaded, &passed.gained, &sender, own);
    Ok(Applied::Done(Done { notices, passed }))
}

/// One action's log row, and the clock and board it leaves over seq `after`.
struct Step<'a> {
    row: &'a MatchActionRow,
    after: i64,
    clock: &'a DailyClock,
    board: &'a DailyBoard,
    ended_at: Option<i64>,
}

enum WriteError {
    /// The checkpoint's own statement failed, the transaction with it.
    Checkpoint(StoreError),
    Move(StoreError),
}

impl From<StoreError> for WriteError {
    fn from(error: StoreError) -> WriteError {
        WriteError::Move(error)
    }
}

/// Log and clock never disagree; false when another request's action took its place.
async fn write(
    app: &Arc<App>,
    step: &Step<'_>,
    saved: Option<&MatchCheckpointRow>,
) -> Result<bool, WriteError> {
    let mut tx = app.db.begin(None).await?;
    match tx.matches_append_actions(std::slice::from_ref(step.row)).await {
        Ok(()) => {}
        Err(StoreError::SeqClash(_)) => return Ok(false),
        Err(error) => return Err(error.into()),
    }
    if !tx
        .daily_games_put(
            &step.row.match_id,
            step.after,
            step.clock,
            step.board,
            step.clock.next_deadline(),
            step.ended_at,
        )
        .await?
    {
        // Another request wrote after the seq we read, or ended the game. Its row stands even when it
        // carried our nonce (the append takes a repeated nonce at the same seq as a retry), so ours,
        // never logged, writes no clock.
        return Ok(false);
    }
    if let Some(saved) = saved {
        tx.matches_put_checkpoint(saved)
            .await
            .map_err(WriteError::Checkpoint)?;
    }
    tx.commit().await?;
    Ok(true)
}

/// R4039000: what the feed tells of an action that left `loaded`, sent by `sender`, each about the game,
/// by the other player. A game that ended tells both players the result as each sees it (`dailyEnded`; a
/// void tells nobody, R679); one that goes on tells each account that `gained` the move unless it sent it
/// (`dailyMove`). A loss on time is told too. R4233000: `own` is the sender's own act, whose ended row is
/// written already read.
fn feed_notices(loaded: &Loaded, gained: &[String], sender: &str, own: bool) -> Vec<Notice> {
    let match_id = loaded.match_row.id.as_str();
    let (a, b) = (loaded.daily.players.0.as_str(), loaded.daily.players.1.as_str());
    let other = |me: &str| if me == a { b } else { a };
    if let Some(result) = loaded.daily.board.result {
        if result.reason == GameOverReason::Voided {
            return Vec::new();
        }
        return [a, b]
            .into_iter()
            .filter_map(|me| {
                let seat = seat_now(&loaded.daily, me)?;
                let notice = Notice::new(NotificationKind::DailyEnded, me, other(me), match_id).with(json!({
                    "outcome": outcome_of(result.winner, seat),
                    "reason": result.reason,
                }));
                Some(if own && me == sender {
                    notice.read()
                } else {
                    notice
                })
            })
            .collect();
    }
    gained
        .iter()
        .filter(|holder| *holder != sender)
        .map(|holder| Notice::new(NotificationKind::DailyMove, holder, other(holder), match_id))
        .collect()
}

fn outcome_of(winner: Winner, seat: PlayerId) -> &'static str {
    match winner {
        Winner::Draw => "draw",
        winner if winner == Winner::from(seat) => "win",
        _ => "loss",
    }
}

/// #1169, R8433001: the state after `last`, the log's newest row, under this build's rules: the next
/// request folds on from it, and a deploy finds the game as played (R8433000). No play
/// telemetry (§9.13): the recorder is empty.
fn checkpoint_of(
    loaded: &Loaded,
    state: &EngineState,
    last: &MatchActionRow,
    now: i64,
) -> Option<MatchCheckpointRow> {
    let body = CheckpointBody {
        state: state.clone(),
        telemetry: Recorder::new(
            loaded.pinned,
            &loaded.match_row.id,
            loaded.match_row.created_at,
            &engine::snapshot(state),
        ),
        bot_moved_turn: jackioh_engine::PerPlayer::new(None, None),
    };
    match checkpoint::checkpoint_row(&loaded.match_row, last.seq, &last.action.nonce, &body, now) {
        Ok(row) => Some(row),
        Err(error) => {
            checkpoint_failed(&loaded.match_row.id, last.seq, &error.to_string());
            None
        }
    }
}

/// R8433001: a checkpoint that cannot be stored is only logged; the next read folds from the last one.
fn checkpoint_failed(match_id: &str, seq: i64, message: &str) {
    tracing::warn!(event = "daily.checkpoint.failed", matchId = %match_id, seq = seq, message = %message);
}

/// The loaded state's checkpoint on its own, for a game resumed under other rules.
async fn store_checkpoint(app: &Arc<App>, loaded: &Loaded, now: i64) {
    let Some(row) = loaded
        .log
        .last()
        .and_then(|last| checkpoint_of(loaded, &loaded.state, last, now))
    else {
        return;
    };
    let written: Result<(), StoreError> = async {
        let mut tx = app.db.begin(None).await?;
        tx.matches_put_checkpoint(&row).await?;
        tx.commit().await
    }
    .await;
    if let Err(error) = written {
        checkpoint_failed(&row.match_id, row.seq, &error.to_string());
    }
}

/// §9.5: the result, written once, as a friend's room game's: unranked, paying and counting as one
/// (§9.13). A failed write leaves the match `live`; the next read retries.
fn record<'a>(app: &'a Arc<App>, loaded: &'a Loaded, now: i64) -> Boxed<'a, ()> {
    Box::pin(record_unboxed(app, loaded, now))
}

async fn record_unboxed(app: &Arc<App>, loaded: &Loaded, now: i64) {
    let snapshot = engine::snapshot(&loaded.state);
    let Some(outcome) = snapshot.result else {
        return;
    };
    if outcome.reason == GameOverReason::Voided {
        // R679, as the live actor's void: the store forgets the match row, its log and (0089's `on delete
        // cascade`) its daily game, and writes no result. A failed void leaves the match `live`; the next
        // read voids again.
        let input = VoidMatchInput {
            match_id: loaded.match_row.id.clone(),
            players: loaded.match_row.players.clone(),
            at: now,
        };
        if let Err(error) = void_match(app, input).await {
            tracing::error!(event = "daily.void.failed", matchId = %loaded.match_row.id, message = %error.message);
        }
        return;
    }
    let mut seats = seats_of(&loaded.match_row);
    if snapshot.seats_swapped {
        std::mem::swap(&mut seats.0.profile_id, &mut seats.1.profile_id);
    }
    let input = RecordResultInput {
        match_id: loaded.match_row.id.clone(),
        seats,
        outcome,
        turns: snapshot.turn,
        at: now,
        last_boards: Some(engine::last_boards(&loaded.state)),
        final_hash: Some(engine::hash_state(&loaded.state)),
        conduct: Vec::new(),
    };
    match Box::pin(record_result(app, input)).await {
        Ok(_) => {
            tracing::info!(event = "daily.recorded", matchId = %loaded.match_row.id, reason = ?outcome.reason)
        }
        Err(error) => {
            tracing::error!(event = "daily.record.failed", matchId = %loaded.match_row.id, message = %error.message)
        }
    }
}

/// R3727000: a game whose move ran out by `now` is lost by its holder, logged as the server's own
/// `disconnectExpired`. A clash is read again, up to `DAILY_SETTLE_ATTEMPTS` times. A game over whose
/// result never landed is recorded again.
pub(crate) fn settle<'a>(app: &'a Arc<App>, loaded: Loaded, now: i64) -> Boxed<'a, Result<Loaded, ApiError>> {
    Box::pin(settle_unboxed(app, loaded, now))
}

async fn settle_unboxed(app: &Arc<App>, mut loaded: Loaded, now: i64) -> Result<Loaded, ApiError> {
    for _ in 0..DAILY_SETTLE_ATTEMPTS {
        if loaded.over() {
            if loaded.match_row.status == MatchStatus::Live {
                Box::pin(record(app, &loaded, now)).await;
            }
            return Ok(loaded);
        }
        let Some(player) = daily_expired(&loaded.daily.clock, now) else {
            return Ok(loaded);
        };
        let nonce = format!("{SERVER_NONCE_PREFIX}daily-{}", loaded.last_seq() + 1);
        let action = Action::new(ActionBody::DisconnectExpired { player }, player, nonce);
        match Box::pin(apply(app, &mut loaded, action, now)).await? {
            Applied::Done(done) => {
                tracing::info!(event = "daily.time_up", matchId = %loaded.match_row.id, player = %player);
                tell_action(app, &loaded, done.notices, &done.passed).await;
                return Ok(loaded);
            }
            Applied::Clash => {
                let id = loaded.match_row.id.clone();
                loaded = Box::pin(load(app, &id))
                    .await?
                    .ok_or_else(|| not_found("no such daily game"))?;
            }
            Applied::Refused(error) => {
                return Err(ApiError::internal(format!(
                    "the engine refused a daily expiry: {error}"
                )));
            }
        }
    }
    Ok(loaded)
}

/// R3214000, R4039000, R9531000: an action's notices, and a social frame for each account it changed the
/// move for, or for both players when it ended the game. With neither, nothing is queued.
async fn tell_action(app: &Arc<App>, loaded: &Loaded, notices: Vec<Notice>, passed: &Passed) {
    let social = if loaded.over() {
        let (a, b) = &loaded.daily.players;
        vec![a.clone(), b.clone()]
    } else {
        passed.gained.iter().chain(&passed.lost).cloned().collect()
    };
    if notices.is_empty() && social.is_empty() {
        return;
    }
    let told = Told {
        notices,
        social,
        ..Told::default()
    };
    tell(app, told).await;
}

/// A daily game ready to start: its `matches` and `daily_games` rows, not yet written.
/// [`NewDaily::create`] writes both in the transaction that closes the challenge or claims the seek, so
/// an accepted challenge never names an unwritten game.
pub(crate) struct NewDaily {
    match_row: MatchRow,
    daily: DailyGameRow,
}

impl NewDaily {
    pub(crate) fn match_id(&self) -> &str {
        &self.match_row.id
    }

    pub(crate) async fn create(&self, tx: &mut Tx<'_>) -> Result<(), ApiError> {
        tx.matches_create(&self.match_row).await?;
        tx.daily_games_create(&self.daily).await?;
        Ok(())
    }

    /// The log line, once the caller's transaction committed.
    pub(crate) fn started(&self) {
        tracing::info!(
            event = "daily.started",
            matchId = %self.match_row.id,
            mode = ?self.daily.mode,
            perMoveDays = self.daily.per_move_days
        );
    }
}

/// Prepares a daily game between `seats` in `mode` at `per_move_days` from `now`, with no actor, no
/// ledger seat and no in-match flag (R3727004), writing nothing.
pub(crate) async fn prepare_daily(
    app: &Arc<App>,
    match_id: String,
    seed: String,
    seats: (crate::db::store::MatchSeat, crate::db::store::MatchSeat),
    (mode, format): (QueueMode, Option<jackioh_engine::Format>),
    per_move_days: i32,
    now: i64,
) -> Result<NewDaily, ApiError> {
    let input = StartMatchInput {
        match_id: match_id.clone(),
        seed,
        // R3727005: the catalog this build plays, which the game keeps for its whole life.
        catalog_version: app.catalog.version.clone(),
        ranked: false,
        seats,
        mode: Some(mode),
        stake: None,
        win_rates: None,
        // R6370000: the format both seats were dealt in.
        format,
        automated: (false, false),
        jlards_complexity: None,
    };
    let Prepared { match_row, state, .. } = prepare_match(app, &input, now).await?;
    let clock = daily_sync(&DailyClock::new(per_move_days), &state, now);
    let daily = DailyGameRow {
        match_id,
        players: match_row.players.clone(),
        mode,
        per_move_days,
        board: daily_board(&state),
        next_deadline_at: clock.next_deadline(),
        clock,
        seq: 0,
        created_at: now,
        ended_at: None,
    };
    Ok(NewDaily { match_row, daily })
}

pub(crate) fn waiting_of(rows: &[DailyGameRow], profile_id: &str) -> Vec<(String, i64, i64)> {
    let mut waiting: Vec<(String, i64, i64)> = rows
        .iter()
        .filter(|row| row.ended_at.is_none())
        .filter_map(|row| {
            let hold = row.clock.hold_of(seat_now(row, profile_id)?)?;
            Some((row.match_id.clone(), hold.since, hold.deadline))
        })
        .collect();
    waiting.sort_by(|a, b| a.2.cmp(&b.2).then_with(|| a.0.cmp(&b.0)));
    waiting
}

/// How many daily games wait on `profile_id` at `now`: the `social` frame's `dailyWaiting` (§9.13). A
/// move past its deadline is lost (R3727000), so it waits on nobody.
pub(crate) async fn waiting_count(tx: &mut Tx<'_>, profile_id: &str, now: i64) -> Result<usize, StoreError> {
    let rows = tx.daily_games_of(profile_id, 0).await?;
    Ok(waiting_of(&rows, profile_id)
        .into_iter()
        .filter(|(_, _, deadline)| *deadline > now)
        .count())
}

/// Whether `row` is a running game past its deadline at `now`, so lost on time (R3727000).
fn is_overdue(row: &DailyGameRow, now: i64) -> bool {
    row.ended_at.is_none() && row.next_deadline_at.is_some_and(|at| at <= now)
}

/// Every one of `profile_id`'s games past its deadline at `now`, settled (R3727000): the list's read,
/// the cap's check and what holds an account from deletion (R3727004, R3727008) share it, so no screen
/// shows a game past its time between sweeps. A game that fails to settle stays running.
pub(crate) fn settle_overdue<'a>(
    app: &'a Arc<App>,
    profile_id: &'a str,
    now: i64,
) -> Boxed<'a, Result<(), ApiError>> {
    Box::pin(settle_overdue_unboxed(app, profile_id, now))
}

async fn settle_overdue_unboxed(app: &Arc<App>, profile_id: &str, now: i64) -> Result<(), ApiError> {
    let mut tx = app.db.begin(Some(profile_id)).await?;
    let rows = tx.daily_games_of(profile_id, 0).await?;
    tx.commit().await?;
    for row in &rows {
        if !is_overdue(row, now) {
            continue;
        }
        let id = row.match_id.clone();
        let settled = async {
            match load(app, &id).await? {
                Some(loaded) => Box::pin(settle(app, loaded, now)).await.map(|_| ()),
                None => Ok(()),
            }
        }
        .await;
        if let Err(error) = settled {
            tracing::warn!(event = "daily.settle_failed", matchId = %id, message = %error.message);
        }
    }
    Ok(())
}

/// How many daily games `profile_id` plays at `now`, once every overdue one is settled (R3727000), as
/// what holds an account from deletion (R3727008).
pub(crate) async fn running_after_settling(
    app: &Arc<App>,
    profile_id: &str,
    now: i64,
) -> Result<usize, ApiError> {
    settle_overdue(app, profile_id, now).await?;
    let mut tx = app.db.begin(Some(profile_id)).await?;
    let rows = tx.daily_games_of(profile_id, 0).await?;
    tx.commit().await?;
    Ok(rows.len())
}

/// R3855000: R3477000's forecast of `seat`'s attacks, under the game's catalog (R767000, R3727005), kept
/// to the attacks `legal` lists: none while the other seat holds the move.
fn forecast_of(pinned: Pinned, state: &EngineState, seat: PlayerId, legal: &[ActionBody]) -> CombatForecast {
    let mut forecast = engine::combat_forecast(pinned, state, seat);
    forecast.attacks.retain(|entry| {
        legal.iter().any(|action| {
            matches!(action, ActionBody::Attack { attacker_id, target_id }
                if *attacker_id == entry.attacker_id && *target_id == entry.target_id)
        })
    });
    forecast.lethal = forecast.lethal && !forecast.attacks.is_empty();
    forecast
}

/// R9238000: whether `daily::turn` has something of the opponent's to show `seat`, read off the log alone:
/// `new` when they acted since `seat` did, `seen` when they only have before, else `none`. A hint for the
/// client to ask by: after R677's swap `daily::turn` decides.
fn opponent_turn_of(log: &[MatchActionRow], seat: PlayerId) -> &'static str {
    let mut shown = log
        .iter()
        .rev()
        .map(|row| &row.action)
        .filter(|action| seen_on_board(&action.body) && !matches!(action.body, ActionBody::Mulligan { .. }))
        .map(|action| action.player_id != seat);
    match shown.next() {
        Some(true) => "new",
        Some(false) if shown.any(|theirs| theirs) => "seen",
        _ => "none",
    }
}

fn game_json(
    app: &App,
    loaded: &Loaded,
    me: &str,
    seat: PlayerId,
    around: &Around,
) -> Result<Value, ApiError> {
    let opponent_id = loaded.account_at(opponent_of(seat));
    // CLAUDE.md rule 7: the caller's view, legal actions and forecast only, under the game's catalog.
    let pinned = loaded.pinned;
    let view = engine::view_for(pinned, &loaded.state, seat);
    let legal: Vec<ActionBody> = daily_legal(
        &loaded.state,
        seat,
        engine::legal_actions(pinned, &loaded.state, seat),
    )
    .into_iter()
    // R1127: an emote rides the live socket's rate gate; a daily game has none.
    .filter(|action| !matches!(action, ActionBody::Emote { .. }))
    .collect();
    let forecast = forecast_of(pinned, &loaded.state, seat, &legal);
    // R3727000: a move past its deadline is lost, settled or not, so it waits on nobody (as
    // `waiting_count` and `notify`'s `waiting_at`).
    let now = app.daily.now();
    let next_game = waiting_of(&around.running, me)
        .into_iter()
        .filter(|(_, _, deadline)| *deadline > now)
        .map(|(id, _, _)| id)
        .find(|id| *id != loaded.match_row.id);
    Ok(json!({
        "matchId": loaded.match_row.id,
        "seat": seat,
        "view": to_json(&view)?,
        "legal": to_json(&legal)?,
        "forecast": to_json(&forecast)?,
        "seq": loaded.last_seq(),
        "opponentTurn": opponent_turn_of(&loaded.log, seat),
        "holds": to_json(&loaded.daily.clock.holds)?,
        "hasMove": loaded.daily.clock.has_move(seat),
        "perMoveDays": loaded.daily.per_move_days,
        "mode": loaded.daily.mode,
        // R6370000: the format the game was dealt in, "all" or a format's id; public, never in the view.
        "format": loaded.match_row.format.map_or(jackioh_engine::FormatPick::All, jackioh_engine::FormatPick::Format),
        "catalogVersion": loaded.match_row.catalog_version,
        "olderCatalog": loaded.match_row.catalog_version != app.catalog.version,
        "opponent": opponent_ref(opponent_id, around.opponent.as_ref()),
        "over": loaded.over(),
        "lostOnTime": lost_on_time(&loaded.daily.board),
        "nextGame": next_game,
    }))
}

fn refused_with(status: u16, code: &str, message: &str, game: Value) -> ApiResult {
    Ok(json_response(
        status,
        json!({ "error": { "code": code, "message": message }, "game": game }),
    ))
}

enum Found {
    Played(Box<Loaded>, PlayerId, Around),
    MovesGone(Box<Stored>, Around),
}

impl Found {
    fn json(&self, app: &App, me: &str) -> Result<Value, ApiError> {
        match self {
            Found::Played(loaded, seat, around) => game_json(app, loaded, me, *seat, around),
            Found::MovesGone(stored, around) => expired_json(stored, me, around),
        }
    }
}

/// R3934000: the read of a finished game whose log the purge took: its list row from the stored board
/// and `expired: true`, no view, legal actions or forecast (CLAUDE.md rule 7); an empty log would fold
/// to a new game at the mulligan.
fn expired_json(stored: &Stored, me: &str, around: &Around) -> Result<Value, ApiError> {
    let home = home_of(&stored.daily, me).ok_or_else(|| not_found("no such daily game"))?;
    let opponent_id = account_at(&stored.daily, opponent_of(home), false);
    let mut game = summary_json(
        &stored.daily,
        stored.match_row.portraits,
        me,
        opponent_ref(opponent_id, around.opponent.as_ref()),
    )
    .ok_or_else(|| not_found("no such daily game"))?;
    game["expired"] = json!(true);
    Ok(game)
}

fn over_refusal(board: &DailyBoard, game: Value) -> ApiResult {
    if lost_on_time(board) {
        refused_with(409, "time_up", "Time ran out on this game.", game)
    } else {
        refused_with(409, "over", "This game is over.", game)
    }
}

/// Loads the game `:matchId` for the caller, settled at now; a game the caller does not play is not
/// found (nothing of anyone else's games). R3934000: a purged game is not folded. R4233000: its
/// board is marked seen, behind what a settling just told.
async fn caller_game(app: &Arc<App>, req: &Req) -> Result<(String, Found), ApiError> {
    let me = caller_profile(req)?.id;
    let match_id = param(req, "matchId");
    let (stored, around) = read_stored(app, &match_id, Some(&me))
        .await?
        .ok_or_else(|| not_found("no such daily game"))?;
    if home_of(&stored.daily, &me).is_none() {
        return Err(not_found("no such daily game"));
    }
    let seen = Told {
        seen: Some((me.clone(), match_id)),
        ..Told::default()
    };
    if stored.moves_gone() {
        tell(app, seen).await;
        return Ok((me, Found::MovesGone(Box::new(stored), around)));
    }
    let loaded = Box::pin(fold_stored(app, stored)).await?;
    let loaded = Box::pin(settle(app, loaded, app.daily.now())).await?;
    tell(app, seen).await;
    let seat = loaded
        .seat_of(&me)
        .ok_or_else(|| not_found("no such daily game"))?;
    Ok((me, Found::Played(Box::new(loaded), seat, around)))
}

pub async fn read(app: &Arc<App>, req: Req) -> ApiResult {
    let (me, found) = caller_game(app, &req).await?;
    Ok(ok(found.json(app, &me)?))
}

pub async fn act(app: &Arc<App>, req: Req) -> ApiResult {
    let after = req
        .body
        .get("after")
        .and_then(Value::as_i64)
        .ok_or_else(|| bad_request("\"after\" must be the number of the log's last action"))?;
    let nonce = client_nonce(req.body.get("nonce"))
        .map_err(|error| bad_request(error.reason))?
        .to_string();
    let body = req
        .body
        .get("action")
        .and_then(Value::as_object)
        .ok_or_else(|| bad_request("\"action\" must be an action"))
        .and_then(|raw| parse_action_body(raw).map_err(|error| bad_request(error.reason)))?;
    let (me, found) = caller_game(app, &req).await?;
    let (mut loaded, seat, around) = match found {
        Found::Played(loaded, seat, around) => (loaded, seat, around),
        // R3934000: never tried, never logged.
        Found::MovesGone(stored, around) => {
            let game = expired_json(&stored, &me, &around)?;
            return over_refusal(&stored.daily.board, game);
        }
    };

    // §9.3: a nonce already logged was applied; its retry answers the game as it stands.
    if loaded.log.iter().any(|row| row.action.nonce == nonce) {
        return Ok(ok(game_json(app, &loaded, &me, seat, &around)?));
    }
    if loaded.over() {
        let game = game_json(app, &loaded, &me, seat, &around)?;
        return over_refusal(&loaded.daily.board, game);
    }
    if after != loaded.last_seq() {
        let game = game_json(app, &loaded, &me, seat, &around)?;
        return refused_with(409, "stale", "The game moved on. Here it is now.", game);
    }
    // §9.13: a seat holding no move may only concede (R3727006's offerer among them), so only the holder
    // appends to the log and makes its next move stale.
    if !daily_allows(&loaded.state, seat, &body) {
        let game = game_json(app, &loaded, &me, seat, &around)?;
        return refused_with(422, "not_your_move", "Your opponent has the move.", game);
    }
    let now = app.daily.now();
    let done = match Box::pin(apply(
        app,
        &mut loaded,
        Action::new(body, seat, nonce.clone()),
        now,
    ))
    .await?
    {
        Applied::Done(done) => done,
        Applied::Clash => {
            let (me, found) = caller_game(app, &req).await?;
            let game = found.json(app, &me)?;
            // §9.3: a retry sent alongside its first try finds that one logged, as a later retry does.
            if matches!(&found, Found::Played(loaded, ..) if loaded.log.iter().any(|row| row.action.nonce == nonce))
            {
                return Ok(ok(game));
            }
            return refused_with(409, "stale", "The game moved on. Here it is now.", game);
        }
        Applied::Refused(error) => {
            let game = game_json(app, &loaded, &me, seat, &around)?;
            return refused_with(422, "illegal", &error, game);
        }
    };
    tell_action(app, &loaded, done.notices, &done.passed).await;
    // §9.13, R9531000: only an account that gained the move is decided for; an ended game has none.
    let gained: Vec<&str> = done.passed.gained.iter().map(String::as_str).collect();
    crate::daily::notify::after_move(app, &gained);
    // R677, CLAUDE.md rule 7: the seat the caller plays after the action (a Glitch's swap changes it),
    // never the seat the opponent now plays.
    let seat = loaded.seat_of(&me).unwrap_or(seat);
    Ok(ok(game_json(app, &loaded, &me, seat, &around)?))
}

fn summary_json(
    row: &DailyGameRow,
    portraits: Option<(PortraitId, PortraitId)>,
    me: &str,
    opponent: Option<PlayerRef>,
) -> Option<Value> {
    let seat = seat_now(row, me)?;
    let other = opponent_of(seat);
    let home = home_of(row, me)?;
    let portrait = |at: PlayerId| portraits.map(|pair| if at == PlayerId::P1 { pair.0 } else { pair.1 });
    let mine = row.clock.hold_of(seat).map(|hold| hold.deadline);
    let theirs = row.clock.hold_of(other).map(|hold| hold.deadline);
    let result = row
        .board
        .result
        .map(|result| json!({ "outcome": outcome_of(result.winner, seat), "reason": result.reason }));
    Some(json!({
        "matchId": row.match_id,
        "mode": row.mode,
        "perMoveDays": row.per_move_days,
        "seat": seat,
        "opponent": opponent,
        "portraits": { "me": portrait(home), "them": portrait(opponent_of(home)) },
        "turn": row.board.turn,
        "life": { "me": row.board.life[seat], "them": row.board.life[other] },
        "hasMove": mine.is_some(),
        "theirMove": theirs.is_some(),
        "deadline": mine.or(theirs),
        "over": row.ended_at.is_some(),
        "result": result,
        "endedAt": row.ended_at,
        "createdAt": row.created_at,
    }))
}

/// R4621000: the opponent at `id`. A seat a deleted account emptied names nobody, both fields empty as
/// `/api/replays` does, never null, and is never looked up (Postgres casts the id to uuid).
fn opponent_ref(id: &str, profile: Option<&crate::db::store::Profile>) -> Option<PlayerRef> {
    if id.is_empty() {
        return Some(PlayerRef {
            profile_id: String::new(),
            username: String::new(),
        });
    }
    profile.map(PlayerRef::of)
}

fn invite_json(
    row: &DailyInviteRow,
    people: &indexmap::IndexMap<String, crate::db::store::Profile>,
) -> Value {
    let named = |id: &str| people.get(id).map(PlayerRef::of);
    let invite = json!({
        "id": row.id,
        "kind": row.kind,
        "from": named(&row.from_profile),
        "to": row.to_profile.as_deref().and_then(named),
        "mode": row.mode,
        "perMoveDays": row.per_move_days,
        "expiresAt": row.expires_at,
        "createdAt": row.created_at,
    });
    // R9175000: the stored pick, unresolved. A choice that does not read names none rather than fail the
    // whole list; accepting that invite still errors.
    let format = stored_choice(row).map_or(FormatPick::All, |choice| format_pick_of(&choice));
    with_format(invite, format)
}

pub async fn list(app: &Arc<App>, req: Req) -> ApiResult {
    let me = caller_profile(&req)?.id;
    let now = app.daily.now();
    let recent = i64::from(DAILY_RECENT_FINISHED);
    let mut tx = app.db.begin(Some(&me)).await?;
    let mut rows = tx.daily_games_of(&me, recent).await?;
    if rows.iter().any(|row| is_overdue(row, now)) {
        // `settle_overdue` opens transactions of its own, so none is held across it, and everything
        // is read again. Once: a game that fails to settle stays overdue and is listed as running.
        tx.commit().await?;
        settle_overdue(app, &me, now).await?;
        tx = app.db.begin(Some(&me)).await?;
        rows = tx.daily_games_of(&me, recent).await?;
    }
    let invites = tx.daily_invites_open_of(&me, now).await?;
    let ids: Vec<String> = rows.iter().map(|row| row.match_id.clone()).collect();
    let portraits: indexmap::IndexMap<String, Option<(PortraitId, PortraitId)>> =
        tx.matches_portraits(&ids).await?.into_iter().collect();
    let mut named: Vec<String> = rows
        .iter()
        .flat_map(|row| [row.players.0.clone(), row.players.1.clone()])
        .collect();
    named.extend(
        invites
            .iter()
            .flat_map(|row| std::iter::once(row.from_profile.clone()).chain(row.to_profile.clone())),
    );
    let people = profiles_by_id(&mut tx, &named).await?;
    tx.commit().await?;

    let games: Vec<Value> = rows
        .iter()
        .filter_map(|row| {
            let home = home_of(row, &me)?;
            let opponent_id = if home == PlayerId::P1 {
                &row.players.1
            } else {
                &row.players.0
            };
            summary_json(
                row,
                portraits.get(&row.match_id).copied().flatten(),
                &me,
                opponent_ref(opponent_id, people.get(opponent_id)),
            )
        })
        .collect();
    let challenge = |row: &&DailyInviteRow| row.kind == DailyInviteKind::Challenge;
    let incoming: Vec<Value> = invites
        .iter()
        .filter(challenge)
        .filter(|row| row.to_profile.as_deref() == Some(me.as_str()))
        .map(|row| invite_json(row, &people))
        .collect();
    let outgoing: Vec<Value> = invites
        .iter()
        .filter(challenge)
        .filter(|row| row.from_profile == me)
        .map(|row| invite_json(row, &people))
        .collect();
    let seeks: Vec<Value> = invites
        .iter()
        .filter(|row| row.kind == DailyInviteKind::Seek && row.from_profile == me)
        .map(|row| invite_json(row, &people))
        .collect();
    Ok(ok(json!({
        "games": games,
        "challenges": { "incoming": incoming, "outgoing": outgoing },
        "seeks": seeks,
        "waiting": waiting_of(&rows, &me).len(),
    })))
}

#[cfg(test)]
mod tests {
    use jackioh_shared::host::daily::DailyHold;

    use super::*;

    /// A game between the accounts "ada" (home seat p1) and "bo".
    fn daily() -> DailyGameRow {
        DailyGameRow {
            match_id: "match".to_string(),
            players: ("ada".to_string(), "bo".to_string()),
            mode: QueueMode::Random,
            per_move_days: 3,
            board: DailyBoard {
                turn: 1,
                life: jackioh_engine::PerPlayer::new(30, 30),
                seats_swapped: false,
                result: None,
            },
            clock: DailyClock::new(3),
            next_deadline_at: None,
            seq: 0,
            created_at: 0,
            ended_at: None,
        }
    }

    fn clock(holds: &[(PlayerId, &str)]) -> DailyClock {
        DailyClock {
            per_move_days: 3,
            holds: holds
                .iter()
                .map(|(player, key)| DailyHold {
                    player: *player,
                    key: (*key).to_string(),
                    since: 0,
                    deadline: 1,
                })
                .collect(),
        }
    }

    fn told(gained: &[&str], lost: &[&str]) -> Passed {
        let named = |ids: &[&str]| ids.iter().map(|id| id.to_string()).collect();
        Passed {
            gained: named(gained),
            lost: named(lost),
        }
    }

    #[test]
    fn r9531000_who_gained_and_lost_the_move_is_told_by_account() {
        use PlayerId::{P1, P2};
        let cases = [
            (
                "a play that keeps the hold",
                (clock(&[(P1, "1:p1")]), false),
                (clock(&[(P1, "1:p1")]), false),
                told(&[], &[]),
            ),
            (
                "an ended turn",
                (clock(&[(P1, "1:p1")]), false),
                (clock(&[(P2, "2:p2")]), false),
                told(&["bo"], &["ada"]),
            ),
            (
                "a first mulligan",
                (clock(&[(P1, "mulligan"), (P2, "mulligan")]), false),
                (clock(&[(P2, "mulligan")]), false),
                told(&[], &["ada"]),
            ),
            (
                "a second mulligan into the same player's turn",
                (clock(&[(P1, "mulligan")]), false),
                (clock(&[(P1, "1:p1")]), false),
                told(&["ada"], &[]),
            ),
            (
                "a prompt for the opponent (R3727001)",
                (clock(&[(P1, "1:p1")]), false),
                (clock(&[(P2, "1:p1")]), false),
                told(&["bo"], &["ada"]),
            ),
            (
                "its answer",
                (clock(&[(P2, "1:p1")]), false),
                (clock(&[(P1, "1:p1")]), false),
                told(&["ada"], &["bo"]),
            ),
            (
                "a seat swap, the same seat still to move (R677)",
                (clock(&[(P1, "1:p1")]), false),
                (clock(&[(P1, "1:p1:1")]), true),
                told(&["bo"], &["ada"]),
            ),
            (
                "two swaps in one action, a new hold for the same account",
                (clock(&[(P1, "1:p1")]), false),
                (clock(&[(P1, "1:p1:2")]), false),
                told(&["ada"], &[]),
            ),
        ];
        for (name, before, after, expected) in cases {
            let got = passed(&daily(), (&before.0, before.1), (&after.0, after.1));
            assert_eq!(got, expected, "{name}");
        }
    }
}
