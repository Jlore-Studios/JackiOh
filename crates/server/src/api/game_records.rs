//! The live half of the card statistics (SPEC §9.11, R376): the record a finished match leaves.
//! `record_result` (`results.rs`) calls `record_finished_game` once a result has committed, with the fold
//! `read_finished` made before the result's transaction (#2213). The game half is read off `(seed, decks,
//! log)` by the engine's `summarize_game` (SURFACE §11.3) and filed under the match's mode (R257), the
//! patch it started on (R388, R767000), each seat's pilot (`human` even when the clock answered for one,
//! R79; `ai` for a ladder bot, R1451, R1452, and for a bot token's seat, R8803000; on the seat its account
//! plays as the game ends, R677) and `source: "live"`, apart from the AI's (R378).
//!
//! Telemetry never costs a result: it runs after the result's transaction, and every failure is logged and
//! swallowed. It is keyed by match id, so a result written twice files the game once; the reaper's ceiling
//! draws (R112) leave none. R1596000: the retention loop files a failed filing again while the log is held.
//! R1044000: the store folds each record into the totals in the same transaction. R9985000: a log that misses
//! its result files a bug report only when the match started on the build's own catalog version.

use jackioh_engine::{
    FoldArgs, FoldError, GameMode, GameRecord, GameSource, GameSummary, PerPlayer, Pilot, PlayerId,
    RecordBuild,
};
use serde_json::{Map, Value, json};

use crate::actor::engine;
use crate::actor::protocol::pilots_of;
use crate::actor::registry::pinned_for;
use crate::api::http::log_alert;
use crate::app::App;
use crate::bug_reports::{Finding, FoundIn, refused_rows};
use crate::config::STATS_FOLD_BATCH_RECORDS;
use crate::db::store::{
    Db, FoldedRecords, MatchActionRow, MatchRow, MatchSeat, Profile, ProfileKind, QueueMode, StoreError,
};

/// R1044000: folds every record not yet in the totals, `STATS_FOLD_BATCH_RECORDS` to a transaction. The
/// retention loop runs it before each purge, so a purge never meets a record it may not empty. R1715000: a record whose detail does not read is
/// set aside, alerted (`game_records.fold_poison`) once its batch has committed.
pub async fn fold_pending(db: &Db) -> Result<FoldedRecords, StoreError> {
    let mut done = FoldedRecords::default();
    loop {
        let mut tx = db.begin(None).await?;
        let batch = tx.game_records_fold_pending(STATS_FOLD_BATCH_RECORDS).await?;
        tx.commit().await?;
        for record in &batch.unreadable {
            log_alert(
                "game_records.fold_poison",
                json!({ "recordId": record.id, "message": record.message }),
            );
        }
        let taken = batch.folded + batch.unreadable.len();
        done.folded += batch.folded;
        done.unreadable.extend(batch.unreadable);
        if taken < STATS_FOLD_BATCH_RECORDS {
            return Ok(done);
        }
    }
}

fn message_of(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn game_mode_of(mode: QueueMode) -> GameMode {
    match mode {
        QueueMode::Bo1 => GameMode::Bo1,
        QueueMode::Bo3 => GameMode::Bo3,
        QueueMode::Random => GameMode::Random,
    }
}

pub(crate) fn fold_args_of(row: &MatchRow, log: Vec<Value>) -> Result<FoldArgs, serde_json::Error> {
    let mut args = Map::new();
    args.insert("seed".into(), json!(row.seed));
    args.insert("decks".into(), serde_json::to_value(&row.decks)?);
    args.insert("log".into(), Value::Array(log));
    // R417, R678: frozen boards are setup, so the fold reads them as the live game did.
    if let Some(last_boards) = &row.last_boards {
        args.insert("lastBoards".into(), serde_json::to_value(last_boards)?);
    }
    if let Some(glitch_boards) = &row.glitch_boards {
        args.insert("glitchBoards".into(), serde_json::to_value(glitch_boards)?);
    }
    // R3049000: so is the win-rate snapshot, or CN Tech and NA Tech pick other cards.
    if let Some(win_rates) = &row.win_rates {
        args.insert("winRates".into(), serde_json::to_value(win_rates)?);
    }
    // R6370000: and the format, or the fold's random pools draw other cards (R6369000).
    if let Some(format) = row.format {
        args.insert("format".into(), serde_json::to_value(format)?);
    }
    serde_json::from_value(Value::Object(args))
}

/// #2213: one fold of a finished match's log: its summary, or `None` when the log reaches no result, and
/// the actions the fold refused.
pub(crate) struct Folded {
    pub game: Option<GameSummary>,
    pub refused: Vec<FoldError>,
}

/// #2213: a finished match as `record_result` reads it: the row, the log and its one fold, which its quests
/// and its game record both read. The log is final: append-only, and `MatchActor::apply_action` refuses any
/// action once the game has a result. An `Err` is the fold's failure (an unreadable log, a panic).
pub(crate) struct Finished {
    pub row: MatchRow,
    pub log: Vec<MatchActionRow>,
    pub folded: Result<Folded, String>,
}

/// #2213: reads match `match_id` and its log in a transaction of its own, and folds the log once off the
/// runtime with no transaction open, so a long fold holds no lock or connection.
pub(crate) async fn read_finished(app: &App, match_id: &str) -> Result<Option<Finished>, StoreError> {
    let mut tx = app.db.begin(None).await?;
    let Some(row) = tx.matches_get(match_id).await? else {
        tx.commit().await?;
        return Ok(None);
    };
    let log = tx.matches_actions(match_id).await?;
    tx.commit().await?;
    let folded = fold_log(app, &row, &log, false).await.map(|(folded, _)| folded);
    Ok(Some(Finished { row, log, folded }))
}

/// #2213: one fold of a match's log, off the runtime (#1035). `read_swap` is asked only by the refile path,
/// which has no credited seats to read a Glitch's seat swap from (R677). A panic on refused decks is the
/// `Err`.
async fn fold_log(
    app: &App,
    row: &MatchRow,
    log: &[MatchActionRow],
    read_swap: bool,
) -> Result<(Folded, bool), String> {
    let mut entries = Vec::with_capacity(log.len());
    for entry in log {
        entries.push(serde_json::to_value(&entry.action).map_err(message_of)?);
    }
    let args = fold_args_of(row, entries).map_err(message_of)?;
    let pinned = pinned_for(row);
    engine::off_runtime(app.engine_thread, move || {
        // R4552000: the turn rows beside the summary.
        let game = engine::summarize_with_swing_turns(pinned, &args);
        let swapped =
            game.is_some() && read_swap && engine::snapshot(&engine::fold(pinned, &args).state).seats_swapped;
        let refused = if game.is_none() {
            engine::fold(pinned, &args).errors
        } else {
            Vec::new()
        };
        (Folded { game, refused }, swapped)
    })
    .await
}

/// Who played a match, by the seat each account began in.
struct Seated {
    /// Whether a ladder bot of JackiOh's own holds a seat (R1367000).
    ladder_bot: bool,
    /// R8803000: each seat's pilot.
    began: PerPlayer<Pilot>,
}

impl Seated {
    fn of(row: &MatchRow, profiles: &[Profile]) -> Self {
        let is_bot = |profile_id: &str| {
            profiles
                .iter()
                .any(|profile| profile.id == profile_id && profile.kind == ProfileKind::Bot)
        };
        let bots = PerPlayer::new(is_bot(&row.players.0), is_bot(&row.players.1));
        Seated {
            ladder_bot: bots.p1 || bots.p2,
            began: pilots_of(bots, row.loadouts.as_ref()),
        }
    }

    /// R677, R1451: each seat's pilot as the game ends, when each account plays the other's seat if a
    /// Glitch `swapped` them.
    fn ended(&self, swapped: bool) -> PerPlayer<Pilot> {
        if swapped {
            PerPlayer::new(self.began.p2, self.began.p1)
        } else {
            self.began.clone()
        }
    }
}

fn skipped(match_id: &str, found: bool) {
    let reason = if found {
        "no series, room or queue ticket made the match"
    } else {
        "no match row"
    };
    tracing::warn!(event = "game.record.skipped", matchId = %match_id, reason = %reason);
}

/// R1596000: files one finished match for the card statistics, for the retention loop's refile
/// (`retention::refile_unfiled`): the record it wrote, or `None` (no series, room or ticket, no result in
/// the log, the record exists, or a failure). The filing server may be a later deploy than the one that
/// played, so no build (R1367000).
pub async fn refile_live_game(app: &App, match_id: &str) -> Option<GameRecord> {
    match refile_live_game_inner(app, match_id).await {
        Ok(record) => record,
        Err(message) => {
            tracing::error!(event = "game.record.failed", matchId = %match_id, message = %message);
            None
        }
    }
}

async fn refile_live_game_inner(app: &App, match_id: &str) -> Result<Option<GameRecord>, String> {
    let mut tx = app.db.begin(None).await.map_err(message_of)?;
    let found = tx.matches_get(match_id).await.map_err(message_of)?;
    let mode = match &found {
        None => None,
        Some(_) => tx.matches_mode_of(match_id).await.map_err(message_of)?,
    };
    let (row, mode) = match (found, mode) {
        (Some(row), Some(mode)) => (row, mode),
        (found, _) => {
            tx.commit().await.map_err(message_of)?;
            skipped(match_id, found.is_some());
            return Ok(None);
        }
    };

    let log = tx.matches_actions(match_id).await.map_err(message_of)?;
    let profiles = tx
        .profiles_get_many(&[row.players.0.clone(), row.players.1.clone()])
        .await
        .map_err(message_of)?;
    tx.commit().await.map_err(message_of)?;
    let seated = Seated::of(&row, &profiles);
    // R677, R1451: each seat is filed under the account that plays it as the game ends, so after a Glitch's
    // seat swap a bot's `ai` goes on the seat it ended in. Only a game of a bot against a person can tell,
    // so only it folds the log again to read the swap (#1035).
    let (folded, swapped) = fold_log(app, &row, &log, seated.began.p1 != seated.began.p2).await?;
    let build = build_of(None, &seated);
    file_game(app, &row, &log, folded, mode, seated.ended(swapped), build).await
}

/// #2213: `record_result`'s filing of a finished match once its result has committed, with
/// `read_finished`'s fold. `finished` is `None` when that read found no match row. Each seat is filed under
/// the account the result credits it to (`seats`, R677, R1451).
pub(crate) async fn record_finished_game(
    app: &App,
    match_id: &str,
    finished: Option<Finished>,
    seats: &(MatchSeat, MatchSeat),
) -> Option<GameRecord> {
    match record_finished_game_inner(app, match_id, finished, seats).await {
        Ok(record) => record,
        Err(message) => {
            tracing::error!(event = "game.record.failed", matchId = %match_id, message = %message);
            None
        }
    }
}

async fn record_finished_game_inner(
    app: &App,
    match_id: &str,
    finished: Option<Finished>,
    seats: &(MatchSeat, MatchSeat),
) -> Result<Option<GameRecord>, String> {
    let mut tx = app.db.begin(None).await.map_err(message_of)?;
    let mode = match &finished {
        None => None,
        Some(_) => tx.matches_mode_of(match_id).await.map_err(message_of)?,
    };
    let (finished, mode) = match (finished, mode) {
        (Some(finished), Some(mode)) => (finished, mode),
        (finished, _) => {
            tx.commit().await.map_err(message_of)?;
            skipped(match_id, finished.is_some());
            return Ok(None);
        }
    };
    let profiles = tx
        .profiles_get_many(&[seats.0.profile_id.clone(), seats.1.profile_id.clone()])
        .await
        .map_err(message_of)?;
    tx.commit().await.map_err(message_of)?;
    let Finished { row, log, folded } = finished;
    let folded = folded?;
    // R677, R1451: each seat under the account the result credits it to, as above.
    let swapped = credited_across(&row.players, seats);
    let seated = Seated::of(&row, &profiles);
    let build = build_of(app.env.deployed_commit.as_deref(), &seated);
    file_game(app, &row, &log, folded, mode, seated.ended(swapped), build).await
}

/// R677: whether the result credits a seat to the account that began in the other one, as it does after a
/// Glitch's seat swap. An account deleted since is blank in the row, so either seat's match is enough.
fn credited_across(players: &(String, String), seats: &(MatchSeat, MatchSeat)) -> bool {
    let (p1, p2) = if seats.0.player == PlayerId::P1 {
        (&seats.0, &seats.1)
    } else {
        (&seats.1, &seats.0)
    };
    players.0 != players.1 && (p1.profile_id == players.1 || p2.profile_id == players.0)
}

/// R1367000: the build of a game `played_on` a deploy's commit (none when refiled, R1596000), with its AI
/// generation when one of JackiOh's own ladder bots played a seat, never for a stranger's bot (R8803000).
fn build_of(played_on: Option<&str>, seated: &Seated) -> Option<RecordBuild> {
    let generation = if seated.ladder_bot {
        jackioh_ai::ai_generation()
    } else {
        None
    };
    RecordBuild::of(played_on, generation, &seated.began)
}

/// Files the record of a folded match, the shared end of both paths. A fold with no result files none: on
/// the build's own catalog version it is a determinism break and files a bug report, and on an earlier one
/// it is only logged (R9985000).
async fn file_game(
    app: &App,
    row: &MatchRow,
    log: &[MatchActionRow],
    folded: Folded,
    mode: QueueMode,
    pilots: PerPlayer<Pilot>,
    build: Option<RecordBuild>,
) -> Result<Option<GameRecord>, String> {
    let Some(game) = folded.game else {
        let actions = log.len();
        if row.catalog_version != app.catalog.version {
            // R9985000: rules changed since the match began may refuse its rows by design (R767000).
            tracing::warn!(
                event = "game.record.rules_changed",
                matchId = %row.id,
                catalogVersion = %row.catalog_version,
                actions = actions,
                errors = ?folded.refused,
            );
            return Ok(None);
        }
        // A fold that does not reach the result is a determinism break (§9.3): file it for the night bot
        // (`bug_reports.rs`).
        tracing::error!(event = "game.record.unfinished", matchId = %row.id, actions = actions);
        app.bug_reports.file(
            app.env.deployed_commit.as_deref(),
            Finding {
                match_id: row.id.clone(),
                found_in: FoundIn::FinishedLog,
                catalog_version: row.catalog_version.clone(),
                actions,
                refused: refused_rows(log, &folded.refused),
            },
        );
        return Ok(None);
    };

    let record = GameRecord {
        id: row.id.clone(),
        source: GameSource::Live,
        mode: game_mode_of(mode),
        patch: row.catalog_version.clone(),
        build,
        pilots,
        game,
        // R6370000: the format it was dealt in.
        format: row.format,
    };
    let mut tx = app.db.begin(None).await.map_err(message_of)?;
    let inserted = tx.game_records_insert(&record).await.map_err(message_of)?;
    tx.commit().await.map_err(message_of)?;
    if !inserted {
        return Ok(None);
    }
    tracing::info!(
        event = "game.recorded",
        matchId = %row.id,
        mode = %mode.as_str(),
        patch = %record.patch,
    );
    Ok(Some(record))
}

#[cfg(test)]
mod tests {
    use jackioh_engine::Format;
    use jackioh_engine::state::LastBoardEntry;

    use super::*;
    use crate::actor::clock::initial_clocks;
    use crate::actor::registry::stored_fold_args;
    use crate::db::store::MatchStatus;

    fn row(format: Option<Format>) -> MatchRow {
        let board = vec![LastBoardEntry {
            def_id: "core-001".into(),
            radiant: true,
        }];
        MatchRow {
            id: "m-1".into(),
            seed: "seed-1".into(),
            players: ("a".into(), "b".into()),
            decks: (vec!["core-001".into()], vec!["core-002".into()]),
            catalog_version: jackioh_cards::catalog_version().into(),
            ranked: None,
            mode: None,
            stake: None,
            status: MatchStatus::Finished,
            created_at: 0,
            finished_at: Some(1),
            clocks: initial_clocks(0),
            last_boards: Some((board.clone(), Vec::new())),
            glitch_boards: Some((Vec::new(), board)),
            portraits: None,
            loadouts: None,
            final_hash: None,
            win_rates: None,
            format,
        }
    }

    /// R6370000: the record's fold is built by key, out of the compiler's reach, so it is held to the
    /// fold every other door makes: a format game's record folds in its format, and a game of every set in
    /// none.
    #[test]
    fn r6370000_a_records_fold_takes_the_format_and_the_setup_every_other_fold_takes() {
        for format in [Some(Format::Core), None] {
            let row = row(format);
            let args = fold_args_of(&row, Vec::new()).expect("the record's fold args");
            assert_eq!(args.format, format);
            assert_eq!(args, stored_fold_args(&row, Vec::new(), None), "{format:?}");
        }
    }
}
