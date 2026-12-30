//! The actor registry (SURFACE §11.2).
//!
//! Match lifecycles and rebuilds:
//!  - `start` writes the `matches` row and creates the actor (§9.2).
//!  - `actor_for` rebuilds a missing actor by folding `(seed, log)` (SPEC §9.5), sound because §9.3 makes
//!    `reduce` pure and the log append-only.
//!  - `stop` drops the in-memory actor, leaving the log alone: what a crash looks like outside.
//!
//! Finished actors stay in memory while rematch presence reads sockets, until `reap_finished` drops them
//! past the window, closing any open socket (R3694000), or a restart drains them (SURFACE §11.3).

use std::panic::AssertUnwindSafe;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use indexmap::IndexMap;
use tokio::sync::OnceCell;

use jackioh_engine::{PLAYER_IDS, PerPlayer, PlayerId};
use jackioh_shared::host::again::again_window_lapsed;

use crate::actor::checkpoint;
use crate::actor::contracts::one_tx;
use crate::actor::engine;
use crate::actor::match_actor::{
    LiveSummary, MatchActor, MatchActorInput, create_match_actor, last_boards_of,
};
use crate::actor::starts::{Starting, Starts, Waited};
use crate::actor::telemetry;
use crate::actor::ws_server::Socket;
use crate::api::http::{ApiError, ApiErrorCode, lock};
use crate::app::{App, now_ms};
use crate::bot_api::seat::{SeatDriver, SeatGame, seat_refusal};
use crate::bug_reports::{Finding, FoundIn, refused_rows};
use crate::config::{GLITCH_BOARDS_SAMPLED, MATCH_CEILING_MINUTES};
use crate::db::store::{
    BotRow, LastBoardKind, MatchClocks, MatchRow, MatchStatus, ProfileKind, QueueMode, StartMatchInput,
    StoreError, Tx,
};
use crate::loadout::{Loadout, read_seat_picks};

#[derive(Debug)]
pub enum AttachError {
    Api(ApiError),
    Internal(String),
}

impl std::fmt::Display for AttachError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AttachError::Api(error) => f.write_str(&error.message),
            AttachError::Internal(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for AttachError {}

#[derive(Clone, Debug)]
enum RebuildError {
    NotFound,
    Internal(String),
}

impl From<RebuildError> for AttachError {
    fn from(error: RebuildError) -> AttachError {
        match error {
            RebuildError::NotFound => {
                AttachError::Api(ApiError::new(ApiErrorCode::NotFound, "no such match"))
            }
            RebuildError::Internal(message) => AttachError::Internal(message),
        }
    }
}

type Rebuild = Arc<OnceCell<Result<MatchActor, RebuildError>>>;

/// §9.5: one rebuild of `match_id` for every caller at once, on a match or a co-op game. The first caller
/// makes the cell, all wait on its one `rebuild`, and the first removes it, unless it was replaced.
pub(crate) async fn rebuild_once<T: Clone, F: Future<Output = T>>(
    rebuilding: &Mutex<IndexMap<String, Arc<OnceCell<T>>>>,
    match_id: &str,
    rebuild: impl FnOnce() -> F,
) -> T {
    let (cell, mine) = {
        let mut rebuilding = lock(rebuilding);
        match rebuilding.get(match_id) {
            Some(in_flight) => (Arc::clone(in_flight), false),
            None => {
                let cell = Arc::new(OnceCell::new());
                rebuilding.insert(match_id.to_string(), Arc::clone(&cell));
                (cell, true)
            }
        }
    };
    let outcome = cell.get_or_init(rebuild).await.clone();
    if mine {
        let mut rebuilding = lock(rebuilding);
        if rebuilding
            .get(match_id)
            .is_some_and(|current| Arc::ptr_eq(current, &cell))
        {
            rebuilding.shift_remove(match_id);
        }
    }
    outcome
}

/// #1169, R8433000: where a rebuild's fold started.
enum FoldedFrom {
    /// A checkpoint that passed every check, at its seq.
    Checkpoint(i64),
    /// R8433000: a checkpoint of another rules build, at its seq, since the whole log's fold refused a row.
    OtherRules(i64),
    /// The whole log, and why the stored checkpoint was refused, when one was stored.
    Log(Option<checkpoint::Refusal>),
}

impl FoldedFrom {
    fn seq(&self) -> i64 {
        match self {
            FoldedFrom::Checkpoint(seq) | FoldedFrom::OtherRules(seq) => *seq,
            FoldedFrom::Log(_) => 0,
        }
    }
}

pub struct Registry {
    actors: Mutex<IndexMap<String, MatchActor>>,
    rebuilding: Mutex<IndexMap<String, Rebuild>>,
    /// #4114: set by `drain`, never cleared, so an actor that `start` or a rebuild makes after it (or across
    /// it) is stopped, not kept.
    draining: AtomicBool,
    /// R9575000: the starts whose match may be asked for before its actor stands.
    starts: Starts,
}

impl Default for Registry {
    fn default() -> Registry {
        Registry::new()
    }
}

pub(crate) fn panic_text(payload: Box<dyn std::any::Any + Send>) -> String {
    if let Some(text) = payload.downcast_ref::<&str>() {
        (*text).to_string()
    } else if let Some(text) = payload.downcast_ref::<String>() {
        text.clone()
    } else {
        "the engine panicked".to_string()
    }
}

/// R79: the hard ceiling runs from the moment the match row is written.
fn initial_clocks(now: i64, ceiling_minutes: i64) -> MatchClocks {
    MatchClocks {
        turn_deadline: None,
        prompt_deadline: None,
        grace_deadline: PerPlayer::new(None, None),
        ceiling_at: now + ceiling_minutes * 60_000,
    }
}

/// R258, R433: an All Random match deals both decks, so `create_game` and every `fold` are told so. The row
/// has no mode, so it is read off what made the match (`matches_mode_of`).
pub(crate) fn dealt_for(mode: Option<QueueMode>) -> Option<Vec<PlayerId>> {
    if matches!(mode, Some(QueueMode::Random)) {
        Some(PLAYER_IDS.to_vec())
    } else {
        None
    }
}

/// What a stored 1v1 match folds with, as the server folds it (the rebuild, a replay, the reaper, a daily
/// game and `match-export`): its seed, decks, `log`, boards, the All Random deal its `mode` names
/// (R258, R433) and the win-rate snapshot its row kept (R3049000). One place, so a setup field added later
/// reaches every fold and the export together.
pub fn stored_fold_args(
    match_row: &MatchRow,
    log: Vec<jackioh_engine::Action>,
    mode: Option<QueueMode>,
) -> engine::FoldArgs {
    let (last_boards, glitch_boards) = last_boards_of(match_row);
    engine::fold_args(
        engine::create_game_args(
            &match_row.seed,
            &match_row.decks,
            last_boards,
            glitch_boards,
            dealt_for(mode),
            match_row.win_rates.clone(),
            match_row.format,
        ),
        log,
    )
}

pub(crate) fn pinned_for(match_row: &MatchRow) -> engine::Pinned {
    engine::Pinned::of(&match_row.catalog_version).unwrap_or_else(|reason| {
        tracing::error!(
            event = "match.catalog.unpinned",
            matchId = %match_row.id,
            catalogVersion = %match_row.catalog_version,
            reason = %reason,
        );
        engine::Pinned::default()
    })
}

/// R1452: the ladder bot at each home seat, or none; read inside the caller's transaction, so `start` and
/// `rebuild` read the same seats. R7861003: a qualifier's house bot plays at `BOT_QUALIFY_STRENGTH`.
async fn bots_of(
    t: &mut Tx<'_>,
    match_id: &str,
    players: &(String, String),
) -> Result<PerPlayer<Option<BotRow>>, StoreError> {
    let profiles = t
        .profiles_get_many(&[players.0.clone(), players.1.clone()])
        .await?;
    let is_bot = |id: &str| {
        profiles
            .iter()
            .any(|profile| profile.id == id && profile.kind == ProfileKind::Bot)
    };
    if !is_bot(&players.0) && !is_bot(&players.1) {
        return Ok(PerPlayer::new(None, None));
    }
    let ids: Vec<String> = [&players.0, &players.1]
        .into_iter()
        .filter(|id| is_bot(id))
        .cloned()
        .collect();
    let bots = t.bots_get_many(&ids).await?;
    let strength = crate::bot_api::arena::house_strength(t, match_id).await?;
    let bot = |id: &str| {
        is_bot(id)
            .then(|| bots.iter().find(|bot| bot.profile_id == id).cloned())
            .flatten()
            .map(|mut bot| {
                bot.strength = strength.unwrap_or(bot.strength);
                bot
            })
    };
    Ok(PerPlayer::new(bot(&players.0), bot(&players.1)))
}

pub(crate) struct Prepared {
    pub match_row: MatchRow,
    pub state: engine::EngineState,
    pub derived_mode: Option<QueueMode>,
    pub bots: PerPlayer<Option<BotRow>>,
    pub pinned: engine::Pinned,
    pub dealt_cards: std::collections::BTreeMap<String, (PlayerId, String)>,
}

pub(crate) async fn prepare_match(
    app: &Arc<App>,
    input: &StartMatchInput,
    now: i64,
) -> Result<Prepared, ApiError> {
    let (first, second) = &input.seats;
    let profile_ids = vec![first.profile_id.clone(), second.profile_id.clone()];
    let players = (first.profile_id.clone(), second.profile_id.clone());
    // R3049000: the win-rate snapshot the game is handed, always one, so no new game reads a version's
    // frozen table. R6004001: the kept row, never a load.
    let snapshot = match input.win_rates.clone() {
        Some(table) => table,
        None => crate::api::stats::match_win_rates(app).await,
    };
    let (boards, sampled, derived_mode, bots, picks) = one_tx!(app.db, Some(&first.profile_id), |t| {
        // R417: each seat's last server-match board, frozen at start.
        let boards = (
            t.last_boards_get(&first.profile_id, LastBoardKind::Server)
                .await?
                .unwrap_or_default(),
            t.last_boards_get(&second.profile_id, LastBoardKind::Server)
                .await?
                .unwrap_or_default(),
        );
        // R678: two other players' last boards, never a seat's own, sampled once and frozen so every rebuild
        // folds the same Glitch.
        let sampled = t
            .last_boards_sample_others(&profile_ids, GLITCH_BOARDS_SAMPLED as i64)
            .await?;
        // R433: mode read from tickets/room/series, the same before the row is written as in `rebuild`.
        // R672: a rematch states its mode.
        let derived_mode = match input.mode {
            Some(mode) => Some(mode),
            None => t.matches_mode_of(&input.match_id).await?,
        };
        let bots = bots_of(&mut t, &input.match_id, &players).await?;
        // R1834002: what each loadout freezes from; R1834005: a bot's from its own row.
        let picks = (
            read_seat_picks(&mut t, &first.profile_id, bots.p1.as_ref()).await?,
            read_seat_picks(&mut t, &second.profile_id, bots.p2.as_ref()).await?,
        );
        (boards, sampled, derived_mode, bots, picks)
    })?;
    // R10043000: of several favorites, the ones this match is played with, frozen below with the row.
    let picks = (
        picks.0.draw(&input.seed, PlayerId::P1.as_str()),
        picks.1.draw(&input.seed, PlayerId::P2.as_str()),
    );

    let glitch_boards = (
        sampled.first().cloned().unwrap_or_default(),
        sampled.get(1).cloned().unwrap_or_default(),
    );
    // R10375003: the last door, whatever made the match.
    if let Some(mode) = derived_mode {
        crate::jlards::ensure_may_start(app, mode)?;
    }
    let deckless = derived_mode.is_some_and(QueueMode::deckless);
    let mut match_row = MatchRow {
        id: input.match_id.clone(),
        seed: input.seed.clone(),
        players: (first.profile_id.clone(), second.profile_id.clone()),
        decks: (first.deck.clone(), second.deck.clone()),
        catalog_version: input.catalog_version.clone(),
        ranked: Some(input.ranked),
        // R672, R1555000: rematch and bot-vs-bot matches state mode/stakes.
        mode: input.mode,
        stake: input.stake,
        status: MatchStatus::Live,
        created_at: now,
        finished_at: None,
        clocks: initial_clocks(now, MATCH_CEILING_MINUTES),
        last_boards: if boards.0.len() + boards.1.len() > 0 {
            Some(boards)
        } else {
            None
        },
        glitch_boards: if sampled.is_empty() {
            None
        } else {
            Some(glitch_boards)
        },
        // R642, R10040000: each seat's hero, frozen so a rebuilt actor reads the same pair.
        portraits: Some((
            picks.0.hero(first.portrait.as_deref(), deckless),
            picks.1.hero(second.portrait.as_deref(), deckless),
        )),
        // R1834002: frozen below.
        loadouts: None,
        // R768: written with the result.
        final_hash: None,
        win_rates: None,
        format: input.format,
        jlards_edition: None,
    };
    let dealt = dealt_for(derived_mode);
    // R388, R767000: pinned to the catalog the row froze. A version this build neither is nor carries is
    // refused before anything is written, as a co-op join refuses (`duos::rooms`).
    let pinned = engine::Pinned::of(&match_row.catalog_version).map_err(|reason| {
        ApiError::internal(format!(
            "catalog {} cannot be played: {reason}",
            match_row.catalog_version
        ))
    })?;

    // The opening draw is the engine's, not the log's (§9.3). It runs before the row is written, so a game
    // the engine cannot begin leaves no `live` row; an `open` skeleton stays for `matches_discard_open`
    // (R263).
    let (last_boards, glitch) = last_boards_of(&match_row);
    let args = engine::create_game_args(
        &match_row.seed,
        &match_row.decks,
        last_boards,
        glitch,
        dealt,
        Some(snapshot),
        match_row.format,
    );
    let state = std::panic::catch_unwind(AssertUnwindSafe(|| {
        engine::begin_game(pinned, &engine::create_game(pinned, &args)).state
    }))
    .map_err(|payload| ApiError::internal(panic_text(payload)))?;
    match_row.win_rates = state.win_rates.clone();
    let dealt_cards = engine::dealt_cards(&state);
    let deck_cards = |seat: PlayerId| -> Vec<String> {
        dealt_cards
            .values()
            .filter(|(owner, _)| *owner == seat)
            .map(|(_, def)| def.clone())
            .collect()
    };
    // R7859002: frozen with the loadout.
    match_row.loadouts = Some((
        Loadout {
            automated: input.automated.0,
            ..picks
                .0
                .freeze(first.deck_slots.as_ref(), &deck_cards(PlayerId::P1))
        },
        Loadout {
            automated: input.automated.1,
            ..picks
                .1
                .freeze(second.deck_slots.as_ref(), &deck_cards(PlayerId::P2))
        },
    ));

    Ok(Prepared {
        match_row,
        state,
        derived_mode,
        bots,
        pinned,
        dealt_cards,
    })
}

impl Registry {
    pub fn new() -> Registry {
        Registry {
            actors: Mutex::new(IndexMap::new()),
            rebuilding: Mutex::new(IndexMap::new()),
            draining: AtomicBool::new(false),
            starts: Starts::default(),
        }
    }

    /// R679: a voided match's actor leaves the map without `stop` (which waits on the actor's own queue, and
    /// the void runs inside it).
    pub(crate) fn forget(&self, match_id: &str) {
        lock(&self.actors).shift_remove(match_id);
        tracing::info!(event = "match.forgotten", matchId = %match_id);
    }

    fn on_voided(app: &Arc<App>, match_id: &str) -> Box<dyn Fn() + Send + Sync> {
        let app = Arc::clone(app);
        let match_id = match_id.to_string();
        Box::new(move || app.matches.forget(&match_id))
    }

    pub async fn start(&self, app: &Arc<App>, input: StartMatchInput) -> Result<(), ApiError> {
        let Prepared {
            match_row,
            state,
            derived_mode,
            bots,
            pinned,
            dealt_cards,
        } = prepare_match(app, &input, now_ms()).await?;
        one_tx!(app.db, Some(&match_row.players.0), |t| t
            .matches_create(&match_row)
            .await?)?;
        let match_id = match_row.id.clone();
        let players = match_row.players.clone();
        let actor = create_match_actor(
            Arc::clone(app),
            MatchActorInput {
                match_row,
                state,
                log: Vec::new(),
                on_voided: Some(Registry::on_voided(app, &match_id)),
                telemetry: None,
                bots,
                bot_moved_turn: PerPlayer::new(None, None),
                // R641000: a series game draws its bot no rematch plan.
                series_game: derived_mode == Some(QueueMode::Bo3),
                mode: derived_mode,
                pinned,
                dealt_cards,
            },
        );
        if !self.keep(&match_id, &actor) {
            // #4114: the restart drain began first. The row is written, so the next process rebuilds it; this
            // actor goes the drain's way.
            Registry::drain_one(&match_id, &actor).await;
            return Ok(());
        }
        tracing::info!(event = "match.started", matchId = %match_id, players = ?players);
        Ok(())
    }

    async fn rebuild(&self, app: &Arc<App>, match_id: &str) -> Result<MatchActor, RebuildError> {
        let store = |error: crate::db::store::StoreError| RebuildError::Internal(error.to_string());
        let (match_row, log, mode, bots, saved, daily) = one_tx!(app.db, |t| {
            let match_row = t.matches_get(match_id).await?;
            // §9.13 (#3727): a daily game is played over HTTPS (`daily::games`), never by an actor.
            let daily = t.daily_games_get(match_id).await?.is_some();
            let log = t.matches_actions(match_id).await?;
            let mode = t.matches_mode_of(match_id).await?;
            let bots = match &match_row {
                Some(row) => bots_of(&mut t, match_id, &row.players).await?,
                None => PerPlayer::new(None, None),
            };
            // #1169: the checkpoint the last drain or (#4224) periodic write stored.
            let saved = match &match_row {
                Some(_) => t.matches_checkpoint(match_id).await?,
                None => None,
            };
            (match_row, log, mode, bots, saved, daily)
        })
        .map_err(store)?;
        let Some(match_row) = match_row.filter(|_| !daily) else {
            return Err(RebuildError::NotFound);
        };
        if match_row.status == MatchStatus::Finished && log.is_empty() {
            // R1285000: the retention purge took the log (`api/retention.rs`): nothing to show or fold.
            return Err(RebuildError::NotFound);
        }
        let pinned = pinned_for(&match_row);

        let dealt = dealt_for(mode);
        let args = stored_fold_args(
            &match_row,
            log.iter().map(|row| row.action.clone()).collect(),
            mode,
        );
        // R1834003: the cards each deck dealt, when a loadout names a card (a match from before 0061 names
        // none).
        let opening = match_row
            .loadouts
            .as_ref()
            .is_some_and(|(first, second)| !first.cards.is_empty() || !second.cards.is_empty())
            .then(|| stored_fold_args(&match_row, Vec::new(), mode));
        let live = match_row.status == MatchStatus::Live;
        let has_bot = bots.p1.is_some() || bots.p2.is_some();
        let saved_seq = saved.as_ref().map(|saved| saved.seq);
        let (row, rows) = (match_row.clone(), log.clone());
        // #1035: the fold and the replay in one job off the runtime. A panic in the first is the internal error.
        let (folded, replayed, bot_turns, from, dealt_cards) =
            engine::off_runtime(app.engine_thread, move || {
                let dealt_cards = opening
                    .map(|opening| engine::dealt_cards(&engine::fold(pinned, &opening).state))
                    .unwrap_or_default();
                // #1169: from a checkpoint only the tail rows are folded, and the recorder and the bot turns
                // carry on from its body.
                let resume = |seq: i64, body: checkpoint::CheckpointBody| {
                    let tail = checkpoint::tail_after(&rows, seq);
                    let folded = checkpoint::fold_tail(pinned, body.state.clone(), tail);
                    // A live bot match replays the recorder and the bot-move turns in the one fused
                    // walk; any other live match replays the recorder alone.
                    let (replayed, bot_turns) = if has_bot && live {
                        match std::panic::catch_unwind(AssertUnwindSafe(|| {
                            telemetry::replay_from_with_bots(
                                pinned,
                                body.telemetry,
                                body.state.clone(),
                                tail,
                                body.bot_moved_turn,
                            )
                        }))
                        .map_err(panic_text)
                        {
                            Ok((recorder, moved, _)) => (Some(Ok(recorder)), Some(Ok::<_, String>(moved))),
                            Err(message) => (Some(Err(message)), None),
                        }
                    } else {
                        (
                            live.then(|| {
                                std::panic::catch_unwind(AssertUnwindSafe(|| {
                                    telemetry::replay_from(pinned, body.telemetry, body.state, tail).0
                                }))
                                .map_err(panic_text)
                            }),
                            None,
                        )
                    };
                    (folded, replayed, bot_turns)
                };
                let refusal = match saved.as_ref().map(|saved| checkpoint::verify(saved, &row, &rows)) {
                    Some(Ok(body)) => {
                        let seq = saved.as_ref().map_or(0, |saved| saved.seq);
                        let (folded, replayed, bot_turns) = resume(seq, body);
                        return (
                            folded,
                            replayed,
                            bot_turns,
                            FoldedFrom::Checkpoint(seq),
                            dealt_cards,
                        );
                    }
                    Some(Err(refusal)) => Some(refusal),
                    None => None,
                };
                let folded = engine::fold(pinned, &args);
                // R8433000: a whole fold that refuses a row the match was played with loses to a checkpoint
                // of another rules build that passes every other check; both folds' refusals are reported.
                let other_rules = saved
                    .as_ref()
                    .filter(|_| !folded.errors.is_empty())
                    .and_then(|saved| {
                        checkpoint::verify_other_rules(saved, &row, &rows)
                            .ok()
                            .map(|body| (saved.seq, body))
                    });
                if let Some((seq, body)) = other_rules {
                    let (mut resumed, replayed, bot_turns) = resume(seq, body);
                    resumed.errors = checkpoint::refusals_of(folded.errors, resumed.errors);
                    return (
                        resumed,
                        replayed,
                        bot_turns,
                        FoldedFrom::OtherRules(seq),
                        dealt_cards,
                    );
                }
                // As above: one fused walk for a live bot match, the recorder alone otherwise.
                let (replayed, bot_turns) = if has_bot && live {
                    match std::panic::catch_unwind(AssertUnwindSafe(|| {
                        telemetry::replay_with_bots(pinned, &row, &rows, dealt)
                    }))
                    .map_err(panic_text)
                    {
                        Ok((recorder, moved, _)) => (Some(Ok(recorder)), Some(Ok::<_, String>(moved))),
                        Err(message) => (Some(Err(message)), None),
                    }
                } else {
                    (
                        live.then(|| {
                            std::panic::catch_unwind(AssertUnwindSafe(|| {
                                telemetry::replay(pinned, &row, &rows, dealt.clone()).0
                            }))
                            .map_err(panic_text)
                        }),
                        None,
                    )
                };
                (folded, replayed, bot_turns, FoldedFrom::Log(refusal), dealt_cards)
            })
            .await
            .map_err(RebuildError::Internal)?;
        // #1169: only the reason, never the body, which holds both hands and both libraries.
        match from {
            FoldedFrom::Log(Some(reason)) => tracing::warn!(
                event = "match.checkpoint.refused",
                matchId = %match_id,
                seq = saved_seq.unwrap_or(0),
                reason = reason.as_str(),
            ),
            // R8433000: refused for its rules, resumed all the same.
            FoldedFrom::OtherRules(seq) => tracing::warn!(
                event = "match.checkpoint.resumed",
                matchId = %match_id,
                seq = seq,
                reason = checkpoint::Refusal::Rules.as_str(),
            ),
            FoldedFrom::Checkpoint(_) | FoldedFrom::Log(None) => {}
        }
        let telemetry = match replayed {
            Some(Ok(recorder)) => Some(recorder),
            Some(Err(message)) => {
                tracing::warn!(event = "telemetry.replay_failed", matchId = %match_id, message = %message);
                None
            }
            None => None,
        };
        // R639000: a fold that panics costs that alone: the bot reads its next move as its turn's first.
        let bot_moved_turn = match bot_turns {
            Some(Ok(moved)) => moved,
            Some(Err(message)) => {
                tracing::warn!(event = "bot.turns.replay_failed", matchId = %match_id, message = %message);
                PerPlayer::new(None, None)
            }
            None => PerPlayer::new(None, None),
        };
        if !folded.errors.is_empty() {
            tracing::error!(event = "match.fold.errors", matchId = %match_id, errors = ?folded.errors);
            app.bug_reports.file(
                app.env.deployed_commit.as_deref(),
                Finding {
                    match_id: match_id.to_string(),
                    found_in: FoundIn::Rebuild,
                    catalog_version: match_row.catalog_version.clone(),
                    actions: log.len(),
                    refused: refused_rows(&log, &folded.errors),
                },
            );
        }

        let actions = log.len();
        let actor = create_match_actor(
            Arc::clone(app),
            MatchActorInput {
                match_row,
                state: folded.state,
                log,
                on_voided: Some(Registry::on_voided(app, match_id)),
                telemetry,
                bots,
                bot_moved_turn,
                series_game: mode == Some(QueueMode::Bo3),
                mode,
                pinned,
                dealt_cards,
            },
        );
        if !self.keep(match_id, &actor) {
            // #4114: the restart drain began before this rebuild landed and never saw this actor; it goes the
            // drain's way, so the socket `attach` hands it hears 1001 (S10) and reconnects.
            Registry::drain_one(match_id, &actor).await;
            return Ok(actor);
        }
        let from_seq = from.seq();
        tracing::info!(event = "match.rebuilt", matchId = %match_id, actions = actions, fromSeq = from_seq);
        Ok(actor)
    }

    /// #4114: inserts `actor` unless the restart drain has begun. The mark is read under the actors lock, so
    /// an actor inserted before `stop_all` takes the map is drained with it; one that finds the mark is the
    /// caller's to drain.
    fn keep(&self, match_id: &str, actor: &MatchActor) -> bool {
        let mut actors = lock(&self.actors);
        let kept = !self.draining.load(Ordering::SeqCst);
        if kept {
            actors.insert(match_id.to_string(), actor.clone());
        }
        kept
    }

    /// R9575000: held by a door from before it names `match_id` to anyone until its start stands or is undone.
    pub fn starting(&self, match_id: &str, profiles: &[&str]) -> Starting<'_> {
        self.starts.begin(match_id, profiles)
    }

    /// R9575000: whether a start in flight seats `profile_id` in `match_id`.
    pub fn is_starting_for(&self, match_id: &str, profile_id: &str) -> bool {
        self.starts.seats(match_id, profile_id)
    }

    pub async fn actor_for(&self, app: &Arc<App>, match_id: &str) -> Result<MatchActor, AttachError> {
        self.actor_while(app, match_id, || true).await
    }

    /// `actor_for` for an asker that may go away, as `wanted` says. R9575000: a start in flight is waited for
    /// before the store is read, so its match is neither refused for the row it has not written yet nor rebuilt
    /// beside the actor it is making.
    async fn actor_while(
        &self,
        app: &Arc<App>,
        match_id: &str,
        wanted: impl Fn() -> bool,
    ) -> Result<MatchActor, AttachError> {
        match self.starts.over(match_id, wanted).await {
            Waited::Over => {}
            Waited::Unwanted => return Err(RebuildError::NotFound.into()),
            Waited::TooLong => {
                tracing::warn!(event = "match.start.wait_expired", matchId = %match_id);
                return Err(RebuildError::NotFound.into());
            }
        }
        if let Some(existing) = lock(&self.actors).get(match_id).cloned() {
            return Ok(existing);
        }

        rebuild_once(&self.rebuilding, match_id, || self.rebuild(app, match_id))
            .await
            .map_err(AttachError::from)
    }

    pub fn has(&self, match_id: &str) -> bool {
        lock(&self.actors).contains_key(match_id)
    }

    /// R672: the seats' open sockets, or `None` once the actor is gone.
    pub fn presence_of(&self, match_id: &str) -> Option<PerPlayer<bool>> {
        let actor = lock(&self.actors).get(match_id).cloned();
        actor.map(|actor| actor.presence())
    }

    /// R639000: the actor in memory, never rebuilt.
    pub fn get(&self, match_id: &str) -> Option<MatchActor> {
        lock(&self.actors).get(match_id).cloned()
    }

    pub async fn stop(&self, match_id: &str) {
        let actor = lock(&self.actors).shift_remove(match_id);
        let Some(actor) = actor else { return };
        actor.stop().await;
        tracing::info!(event = "match.stopped", matchId = %match_id);
    }

    /// #861 drain: stops every actor as `stop` does, 1001 to open sockets, its queue drained so a result
    /// being written lands. `halt` sets `stopped` first, so `on_socket_gone` stores no grace. The next
    /// process rebuilds from the log (§9.5) or checkpoint (#1169); unreturned seats start grace (R744).
    pub async fn stop_all(&self) -> usize {
        let actors: Vec<(String, MatchActor)> = lock(&self.actors).drain(..).collect();
        let count = actors.len();
        let mut stopping = tokio::task::JoinSet::new();
        for (match_id, actor) in actors {
            stopping.spawn(async move { Registry::drain_one(&match_id, &actor).await });
        }
        while stopping.join_next().await.is_some() {}
        count
    }

    /// #861, #4114: the restart drain (`app::serve_until`): marks the registry draining, then `stop_all`.
    /// From then on `start` and a rebuild drain the actor they make instead of keeping it (`keep`).
    pub async fn drain(&self) -> usize {
        self.draining.store(true, Ordering::SeqCst);
        self.stop_all().await
    }

    /// #861, #1169: one actor of the restart drain: checkpointed before its 1001 frames, so a socket that
    /// reconnects at once finds it stored.
    async fn drain_one(match_id: &str, actor: &MatchActor) {
        actor.checkpoint().await;
        actor.stop().await;
        tracing::info!(event = "match.stopped", matchId = %match_id);
    }

    /// Hands a socket to the seat this profile holds, rebuilding if needed (SURFACE §11.2); only its own
    /// `view_for` (§10.8).
    pub async fn attach(
        &self,
        app: &Arc<App>,
        match_id: &str,
        profile_id: &str,
        socket: Socket,
    ) -> Result<(), AttachError> {
        self.attach_as(app, match_id, profile_id, socket, SeatDriver::Person)
            .await
    }

    /// `attach` for a socket `driver` drives: a person's session or a bot token (R7859004).
    pub async fn attach_as(
        &self,
        app: &Arc<App>,
        match_id: &str,
        profile_id: &str,
        socket: Socket,
        driver: SeatDriver,
    ) -> Result<(), AttachError> {
        let actor = self.actor_while(app, match_id, || socket.is_open()).await?;
        // Identical to a missing match on purpose: a socket learns nothing about matches it is not in (§9.1).
        let Some(seat) = actor.seat_of(profile_id) else {
            return Err(AttachError::Api(ApiError::new(
                ApiErrorCode::NotFound,
                "no such match",
            )));
        };
        // R7861010: a token's seat in a qualifier or arena match is the one token's its row names.
        let game = match driver.token_id() {
            Some(_) => {
                let arena = one_tx!(app.db, |t| t.bot_arena_matches_get(match_id).await?)
                    .map_err(|error| AttachError::Api(ApiError::from(error)))?;
                match arena {
                    Some(row) => SeatGame::Arena {
                        kind: row.kind,
                        token_id: row.seat(seat).map(|held| held.token_id.clone()),
                    },
                    // R7862009: a human-facing seat is the token's its binding names.
                    None => match crate::bot_api::people::seat_binding(app, match_id, profile_id)
                        .await
                        .map_err(|error| AttachError::Api(ApiError::from(error)))?
                    {
                        Some(binding) => SeatGame::People {
                            kind: binding.kind,
                            token_id: Some(binding.token_id),
                        },
                        None => SeatGame::Other,
                    },
                }
            }
            None => SeatGame::Other,
        };
        // R7859004.
        if let Some(reason) = seat_refusal(&driver, actor.automated(seat), &game, actor.vs_person(seat)) {
            // R7860010: a token's refused seat counts in its hour.
            if let Some(token_id) = driver.token_id() {
                app.bot_tally.note_refusal(token_id, crate::api::http::now_ms());
            }
            return Err(AttachError::Api(ApiError::new(ApiErrorCode::Forbidden, reason)));
        }
        actor.attach_driven(seat, socket, driver);
        Ok(())
    }

    /// R672, R3694000: drops finished actors past their rematch window (`REMATCH_OFFER_TTL_MS` since
    /// `finished_at`), closing open sockets with `MATCH_OVER_CLOSE_CODE`. The reaper calls it every tick
    /// (`api::results::run_reaper`); the check and the removal share the map's lock.
    pub async fn reap_finished(&self, now: i64) -> Vec<String> {
        let reaped: Vec<(String, MatchActor)> = {
            let mut actors = lock(&self.actors);
            let due: Vec<String> = actors
                .iter()
                .filter(|(_, actor)| {
                    actor
                        .finished_at()
                        .is_some_and(|finished_at| again_window_lapsed(finished_at, now))
                })
                .map(|(match_id, _)| match_id.clone())
                .collect();
            due.into_iter()
                .filter_map(|match_id| actors.shift_remove(&match_id).map(|actor| (match_id, actor)))
                .collect()
        };
        let mut ids = Vec::with_capacity(reaped.len());
        for (match_id, actor) in reaped {
            actor.stop_match_over().await;
            tracing::info!(event = "match.evicted", matchId = %match_id);
            ids.push(match_id);
        }
        ids
    }

    pub fn live(&self) -> Vec<String> {
        lock(&self.actors).keys().cloned().collect()
    }

    /// R6023000: each actor in memory, finished ones included, read without a rebuild.
    pub fn summaries(&self) -> Vec<LiveSummary> {
        let actors: Vec<MatchActor> = lock(&self.actors).values().cloned().collect();
        actors.iter().map(MatchActor::live_summary).collect()
    }
}

impl Registry {
    /// B50: hands a watcher's socket to a friend's seat, rebuilding if needed; `social::watch` has judged
    /// it may watch. A seatless friend reads as a missing match, a full match a conflict. `watcher_name` is
    /// the name its emotes carry (R2990000).
    pub async fn attach_watcher(
        &self,
        app: &Arc<App>,
        match_id: &str,
        friend_id: &str,
        watcher_id: &str,
        watcher_name: &str,
        socket: Socket,
    ) -> Result<(), AttachError> {
        let actor = self.actor_for(app, match_id).await?;
        let Some(home) = actor.seat_of(friend_id) else {
            return Err(AttachError::Api(ApiError::new(
                ApiErrorCode::NotFound,
                "no such match",
            )));
        };
        actor
            .attach_watcher(home, watcher_id, watcher_name, socket)
            .map_err(|refused| AttachError::Api(ApiError::new(ApiErrorCode::Conflict, refused.message())))
    }

    /// B51, S7's `watchable`: how many sockets watch the match.
    pub fn watcher_count(&self, match_id: &str) -> usize {
        self.get(match_id).map_or(0, |actor| actor.watcher_count())
    }

    /// B50, B46: drops revoked watchers in memory.
    pub fn revoke_watchers(&self, revoked: impl Fn(&str, &str) -> bool) -> usize {
        let actors: Vec<MatchActor> = lock(&self.actors).values().cloned().collect();
        actors.iter().map(|actor| actor.revoke_watchers(&revoked)).sum()
    }

    /// R1351000: mutes emotes between blocked users across live matches; returns the count.
    pub fn mute_emotes_between(&self, x: &str, y: &str) -> usize {
        let actors: Vec<MatchActor> = lock(&self.actors).values().cloned().collect();
        actors
            .iter()
            .filter(|actor| actor.mute_emotes_between(x, y))
            .count()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicUsize;

    use super::*;

    #[tokio::test]
    async fn one_rebuild_serves_every_caller_at_once_and_leaves_no_cell() {
        let rebuilding: Mutex<IndexMap<String, Arc<OnceCell<u32>>>> = Mutex::new(IndexMap::new());
        let runs = AtomicUsize::new(0);
        let counted = &runs;
        let rebuild = move || async move {
            counted.fetch_add(1, Ordering::SeqCst);
            tokio::task::yield_now().await;
            7
        };
        let (first, second) = tokio::join!(
            rebuild_once(&rebuilding, "m-1", rebuild),
            rebuild_once(&rebuilding, "m-1", rebuild),
        );
        assert_eq!((first, second), (7, 7));
        assert_eq!(runs.load(Ordering::SeqCst), 1);
        assert!(lock(&rebuilding).is_empty());
    }
}
