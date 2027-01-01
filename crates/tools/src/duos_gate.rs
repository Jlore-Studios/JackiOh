//! `cargo jackioh gate --duos [--games N]`: the Duos gate (#936 B32, S5). `jackioh_ai::duos` plays and
//! measures the games; this file runs them, prints the report and fails under the floor.
//!
//! Two matchups (#1760), one per `DuosOpponent`: the Easy AI team against §10.7's random policy and against
//! a team on the 1v1 greedy baseline, `DUOS_GATE_GAMES_SMOKE` games each without `--games`. Games are pure
//! in their opponent and number, so they run in parallel. A matchup passes when the AI team wins at least
//! `DuosOpponent::win_floor` of them (a draw counts for nothing) with no refused action, AI fallback,
//! caught search panic (#1429), caught pool-loss or pass-count panic (`DuosGateGame::pool_panics`,
//! `pass_panics`, B32, #1429), game
//! that does not fold from its own action log to its live end state
//! (`DuosGateGame::replay_errors`) or game stopped by a thrown error (`first_thrown`, #7853); else the gate exits 1, one message per failed matchup. Each game prints as
//! one `[gate duos]` JSON line, its AI team's per-decision rows included (`DuosGateGame::decisions`,
//! R6382000), and each matchup's report after its games, with each game line's slowest AI-team
//! decision in milliseconds and each report's slowest and mean (R6654000), the slowest re-timed
//! past `DUOS_GATE_MAX_DECISION_MS` (R6833000); its position prints to stderr in pinned shape.

use anyhow::{Result, anyhow};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use jackioh_ai::{
    AI_SKILL_MAX, AiOptions, DUOS_GATE_BUDGET, DUOS_GATE_GAMES_SMOKE, DUOS_GATE_MAX_DECISION_MS,
    DUOS_GATE_SERIES, DuosDecision, DuosDecisionRow, DuosGateGame, DuosGateReport, DuosOpponent,
    duos_decision, duos_gate_game_with_hook, duos_gate_report,
};
use jackioh_engine::duos::DuosState;
use jackioh_engine::rng::Rng;
use jackioh_engine::wire::DuosSeat;

use crate::arena::{SCREEN_EXTEND_DEALS, SCREEN_MAX_GAMES, screen_done};
use crate::fork_screen::{
    FORK_SAVE_VERSION, SaveHeader, append_save_line, check_header, create_save, heal_save, parse_save_lines,
    plan_missing, split_save,
};
use crate::gate::{JudgedRun, MS_PER_SECOND, literal, time_with_yardstick};

/// R4607000: the stride separating the matchups' save keys, so one `i32` keys both.
const DUOS_SAVE_STRIDE: i32 = 1_000_000;

/// R4607000: the save key of game `n` against `opponent`.
fn duos_save_key(opponent: DuosOpponent, n: usize) -> i32 {
    let base = match opponent {
        DuosOpponent::Random => 0,
        DuosOpponent::Greedy => DUOS_SAVE_STRIDE,
    };
    base + n as i32
}

/// R4319000: the decided proxy a lone driver can see: non-draw finished games pooled across both
/// matchups (a draw counts for nothing, an unfinished game for nothing either).
fn decided_of_duos(games: &[DuosGateGame]) -> usize {
    games
        .iter()
        .filter(|game| !game.drawn && game.reason.is_some())
        .count()
}

/// R4607000: the save file's header: the Duos screen over its frozen series, the initial per-matchup
/// games and whether it extends. The AI team and its opponents are fixed, so the labels are fixed;
/// a rebuilt binary behind the same labels is caught by the identity replay, a card change by the catalog.
fn duos_header(games: i32, extend: bool) -> SaveHeader {
    SaveHeader {
        v: FORK_SAVE_VERSION,
        screen: "duos".to_string(),
        set: DUOS_GATE_SERIES.to_string(),
        seed: String::new(),
        games,
        extend,
        paired: false,
        a_skill: AI_SKILL_MAX,
        b_skill: AI_SKILL_MAX,
        format: None,
        budget: DUOS_GATE_BUDGET,
        fork_rollouts: 0,
        fork_max_per_game: 0,
        catalog: jackioh_cards::catalog_version().to_string(),
        a_label: "duos-ai".to_string(),
        b_label: "duos-opponents".to_string(),
        a_info: None,
        b_info: None,
    }
}

/// R4607000: one finished Duos game as the save file holds it: the printed game line's game plus its
/// timing numbers, so reports recompute without replaying, and the slowest decision's replay inputs
/// (seat and cursor) so the slowest game replays once at completion.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
struct DuosSaveLine {
    opponent: DuosOpponent,
    n: usize,
    game: DuosGateGame,
    slowest_decision_ms: Option<f64>,
    slowest_decision_at: Option<usize>,
    slowest_decision_ordinal: Option<usize>,
    slowest_decision: Option<DuosDecisionRow>,
    timed_decisions: usize,
    decision_ms_total: f64,
    slowest_seat: Option<DuosSeat>,
    slowest_cursor: Option<u32>,
}

impl DuosSaveLine {
    fn of(timed: &TimedGame, opponent: DuosOpponent, n: usize) -> Self {
        Self {
            opponent,
            n,
            game: timed.game.clone(),
            slowest_decision_ms: timed.slowest_decision_ms,
            slowest_decision_at: timed.slowest_decision_at,
            slowest_decision_ordinal: timed.slowest_decision_ordinal,
            slowest_decision: timed.slowest_decision.clone(),
            timed_decisions: timed.timed_decisions,
            decision_ms_total: timed.decision_ms_total,
            slowest_seat: timed.slowest.as_ref().map(|slow| slow.seat),
            slowest_cursor: timed.slowest.as_ref().map(|slow| slow.cursor),
        }
    }

    /// The stored game as a printed line: the replay data stays out of the JSON, as live.
    fn timed(&self) -> TimedGame {
        TimedGame {
            game: self.game.clone(),
            slowest_decision_ms: self.slowest_decision_ms,
            slowest_decision_at: self.slowest_decision_at,
            slowest_decision_ordinal: self.slowest_decision_ordinal,
            slowest_decision: self.slowest_decision.clone(),
            timed_decisions: self.timed_decisions,
            decision_ms_total: self.decision_ms_total,
            slowest: None,
        }
    }
}

/// R4607000: whether two game lines match on the compare's fields: `won`, `drawn`, `reason` and
/// `actions` (the lines carry no hash, unlike the deal screen's).
fn duos_identity_matches(saved: &DuosGateGame, replayed: &DuosGateGame) -> bool {
    saved.won == replayed.won
        && saved.drawn == replayed.drawn
        && saved.reason == replayed.reason
        && saved.actions == replayed.actions
}

/// R4319000: whether `--extend` stops with this many decided games after this many pooled games.
fn duos_screen_done(decided: usize, games: i32) -> bool {
    screen_done(decided, games)
}

pub fn run(games: Option<usize>, save: Option<&Path>, extend: bool) -> Result<()> {
    jackioh_cards::register_all();
    let games = games.unwrap_or(DUOS_GATE_GAMES_SMOKE);
    if let Some(path) = save {
        return run_with_save(games, path, extend);
    }
    if extend {
        return run_extended(games);
    }
    run_simple(games)
}

/// The gate as today: each matchup's games, report, slowest position and timing verdict.
fn run_simple(games: usize) -> Result<()> {
    let numbers: Vec<usize> = (1..=games).collect();
    let mut failures: Vec<String> = Vec::new();
    for opponent in DuosOpponent::ALL {
        let played: Vec<TimedGame> = numbers
            .par_iter()
            .map(|&n| play_timed_game(n, opponent))
            .collect();
        for game in &played {
            println!(
                "[gate duos] {}",
                serde_json::to_string(game).unwrap_or_else(|error| format!("<{error}>"))
            );
        }
        let plain: Vec<DuosGateGame> = played.iter().map(|game| game.game.clone()).collect();
        let report = TimedReport::from_report(duos_gate_report(opponent, &plain), &played);
        println!(
            "[gate duos] {}",
            serde_json::to_string(&report).unwrap_or_else(|error| format!("<{error}>"))
        );
        if let Err(error) = verdict(&report.report, &plain) {
            failures.push(error.to_string());
        }
        let slowest = slowest_candidate(&played);
        if let Some(slow) = slowest {
            match slowest_position_line(slow) {
                Ok(line) => eprintln!("[gate duos-slowest-position] {line}"),
                Err(error) => failures.push(format!(
                    "the Duos gate failed on time: the slowest position: {error:#}"
                )),
            }
        }
        match retimed_slowest(slowest) {
            Ok(retimed) => {
                if let Err(error) = timing_verdict(retimed.as_ref()) {
                    failures.push(error.to_string());
                }
            }
            Err(error) => failures.push(format!(
                "the Duos gate failed on time: re-timing the slowest AI-team decision: {error:#}"
            )),
        }
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(anyhow!(failures.join("\n")))
    }
}

/// R4319000: `--extend` without `--save`: batches on in memory in 100-game batches per matchup to
/// `SCREEN_MIN_DECIDED` decided games or `SCREEN_MAX_GAMES` pooled games. Game lines print per
/// batch; reports, verdicts and the timing read happen once at the end.
fn run_extended(initial: usize) -> Result<()> {
    let mut per_opponent: BTreeMap<usize, Vec<TimedGame>> = BTreeMap::new();
    for (index, _) in DuosOpponent::ALL.iter().enumerate() {
        per_opponent.insert(index, Vec::new());
    }
    let mut per_matchup = initial;
    loop {
        for (index, opponent) in DuosOpponent::ALL.iter().enumerate() {
            let have = per_opponent[&index].len();
            if have < per_matchup {
                let numbers: Vec<usize> = (have + 1..=per_matchup).collect();
                let mut played: Vec<TimedGame> = numbers
                    .par_iter()
                    .map(|&n| play_timed_game(n, *opponent))
                    .collect();
                played.sort_by_key(|game| game.game.seed.clone());
                for game in &played {
                    println!(
                        "[gate duos] {}",
                        serde_json::to_string(game).unwrap_or_else(|error| format!("<{error}>"))
                    );
                }
                per_opponent.get_mut(&index).expect("matchup").extend(played);
            }
        }
        let pooled: Vec<DuosGateGame> = per_opponent
            .values()
            .flat_map(|played| played.iter().map(|game| game.game.clone()))
            .collect();
        let total = pooled.len() as i32;
        if duos_screen_done(decided_of_duos(&pooled), total) {
            break;
        }
        let next = ((SCREEN_MAX_GAMES - total) / 2).min(SCREEN_EXTEND_DEALS);
        if next <= 0 {
            break;
        }
        per_matchup += next as usize;
    }
    finish_report(per_opponent)
}

/// Prints each matchup's report over all its games with one timing read at the end.
fn finish_report(per_opponent: BTreeMap<usize, Vec<TimedGame>>) -> Result<()> {
    let mut failures: Vec<String> = Vec::new();
    for (index, opponent) in DuosOpponent::ALL.iter().enumerate() {
        let played = per_opponent.get(&index).cloned().unwrap_or_default();
        let plain: Vec<DuosGateGame> = played.iter().map(|game| game.game.clone()).collect();
        let report = TimedReport::from_report(duos_gate_report(*opponent, &plain), &played);
        println!(
            "[gate duos] {}",
            serde_json::to_string(&report).unwrap_or_else(|error| format!("<{error}>"))
        );
        if let Err(error) = verdict(&report.report, &plain) {
            failures.push(error.to_string());
        }
        let slowest = slowest_candidate(&played);
        if let Some(slow) = slowest {
            match slowest_position_line(slow) {
                Ok(line) => eprintln!("[gate duos-slowest-position] {line}"),
                Err(error) => failures.push(format!(
                    "the Duos gate failed on time: the slowest position: {error:#}"
                )),
            }
        }
        match retimed_slowest(slowest) {
            Ok(retimed) => {
                if let Err(error) = timing_verdict(retimed.as_ref()) {
                    failures.push(error.to_string());
                }
            }
            Err(error) => failures.push(format!(
                "the Duos gate failed on time: re-timing the slowest AI-team decision: {error:#}"
            )),
        }
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(anyhow!(failures.join("\n")))
    }
}

/// R4607000: `--save` (with or without `--extend`): each finished game appends at once, a rerun
/// plays only the games still missing, and a finished save reprints its lines with the recomputed
/// reports. A header mismatch is refused before any game plays; the first saved game of each
/// matchup replays as the identity check.
fn run_with_save(initial: usize, path: &Path, extend: bool) -> Result<()> {
    jackioh_cards::register_all();
    let expected = duos_header(initial as i32, extend);
    let mut map: BTreeMap<i32, DuosSaveLine> = if path.exists() {
        let (header, lines) = split_save(path)?;
        check_header(&header, &expected, path)?;
        let (parsed, torn) = parse_save_lines(path, &lines, |line: &DuosSaveLine| {
            duos_save_key(line.opponent, line.n)
        })?;
        if torn {
            heal_save(path, &header, &parsed)?;
        }
        parsed
    } else {
        create_save(path, &expected)?;
        BTreeMap::new()
    };
    let contains = |deal: i32| {
        DuosOpponent::ALL
            .iter()
            .all(|opponent| map.contains_key(&duos_save_key(*opponent, deal as usize)))
    };
    let decided_upto = |upto: i32| {
        let mut games = Vec::new();
        for deal in 1..=upto {
            for opponent in DuosOpponent::ALL {
                if let Some(line) = map.get(&duos_save_key(opponent, deal as usize)) {
                    games.push(line.game.clone());
                }
            }
        }
        decided_of_duos(&games)
    };
    // A finished save plays nothing, not even identity games: reprint its lines and reports.
    let Some(mut target) = plan_missing(
        contains,
        decided_upto,
        extend,
        initial as i32,
        DuosOpponent::ALL.len() as i32,
    ) else {
        return finish_saved(&map);
    };
    // The identity replay: each matchup's first saved game, compared on the compare's fields.
    for opponent in DuosOpponent::ALL {
        let first = map
            .iter()
            .filter(|(_, line)| line.opponent == opponent)
            .map(|(_, line)| line.n)
            .min();
        if let Some(n) = first {
            let replayed = jackioh_ai::duos_gate_game(n, DUOS_GATE_SERIES, opponent);
            let saved = &map[&duos_save_key(opponent, n)].game;
            if !duos_identity_matches(saved, &replayed) {
                anyhow::bail!(
                    "arena: save {}: game {n} against {} differs from the saved one",
                    path.display(),
                    opponent,
                );
            }
        }
    }
    loop {
        let mut missing: Vec<(DuosOpponent, usize)> = Vec::new();
        for n in 1..=target as usize {
            for opponent in DuosOpponent::ALL {
                if !map.contains_key(&duos_save_key(opponent, n)) {
                    missing.push((opponent, n));
                }
            }
        }
        if !missing.is_empty() {
            let append = Mutex::new(());
            let played: Vec<(i32, DuosSaveLine)> = missing
                .par_iter()
                .map(|(opponent, n)| {
                    let timed = play_timed_game(*n, *opponent);
                    let line = DuosSaveLine::of(&timed, *opponent, *n);
                    let _guard = append
                        .lock()
                        .map_err(|_| anyhow!("arena: save: the save writer is poisoned"))?;
                    append_save_line(path, &line)?;
                    Ok((duos_save_key(*opponent, *n), line))
                })
                .collect::<Result<Vec<_>>>()?;
            for (key, line) in played {
                map.insert(key, line);
            }
        }
        let contains = |deal: i32| {
            DuosOpponent::ALL
                .iter()
                .all(|opponent| map.contains_key(&duos_save_key(*opponent, deal as usize)))
        };
        let decided_upto = |upto: i32| {
            let mut games = Vec::new();
            for deal in 1..=upto {
                for opponent in DuosOpponent::ALL {
                    if let Some(line) = map.get(&duos_save_key(opponent, deal as usize)) {
                        games.push(line.game.clone());
                    }
                }
            }
            decided_of_duos(&games)
        };
        match plan_missing(
            contains,
            decided_upto,
            extend,
            initial as i32,
            DuosOpponent::ALL.len() as i32,
        ) {
            None => break,
            Some(next) => target = next,
        }
    }
    // The slowest game replays once to rebuild its stderr line and the retimed verdict; the reports
    // recompute from the stored timing numbers, so a resumed run prints the same tally.
    let slowest_replay = slowest_saved_game(&map);
    let finished = finish_saved(&map);
    if let Some((opponent, n)) = slowest_replay {
        let replayed = play_timed_game(n, opponent);
        if let Some(slow) = replayed.slowest.as_ref() {
            match slowest_position_line(slow) {
                Ok(line) => eprintln!("[gate duos-slowest-position] {line}"),
                Err(error) => {
                    return Err(anyhow!(
                        "the Duos gate failed on time: the slowest position: {error:#}"
                    ));
                }
            }
            let timed = &[replayed];
            match retimed_slowest(slowest_candidate(timed)) {
                Ok(retimed) => timing_verdict(retimed.as_ref())?,
                Err(error) => {
                    return Err(anyhow!(
                        "the Duos gate failed on time: re-timing the slowest AI-team decision: {error:#}"
                    ));
                }
            }
        }
    }
    finished
}

/// The saved game with the longest stored slowest decision, for the one replay at completion.
fn slowest_saved_game(map: &BTreeMap<i32, DuosSaveLine>) -> Option<(DuosOpponent, usize)> {
    let mut best: Option<((DuosOpponent, usize), f64)> = None;
    for line in map.values() {
        if let Some(ms) = line.slowest_decision_ms
            && best.is_none_or(|(_, held)| ms > held)
        {
            best = Some(((line.opponent, line.n), ms));
        }
    }
    best.map(|(game, _)| game)
}

/// Reprints every saved game line in seed order with each matchup's recomputed report; plays nothing.
fn finish_saved(map: &BTreeMap<i32, DuosSaveLine>) -> Result<()> {
    let mut failures: Vec<String> = Vec::new();
    for opponent in DuosOpponent::ALL {
        let mut lines: Vec<&DuosSaveLine> = map.values().filter(|line| line.opponent == opponent).collect();
        lines.sort_by_key(|line| line.n);
        let played: Vec<TimedGame> = lines.iter().map(|line| line.timed()).collect();
        for game in &played {
            println!(
                "[gate duos] {}",
                serde_json::to_string(game).unwrap_or_else(|error| format!("<{error}>"))
            );
        }
        let plain: Vec<DuosGateGame> = played.iter().map(|game| game.game.clone()).collect();
        let report = TimedReport::from_report(duos_gate_report(opponent, &plain), &played);
        println!(
            "[gate duos] {}",
            serde_json::to_string(&report).unwrap_or_else(|error| format!("<{error}>"))
        );
        if let Err(error) = verdict(&report.report, &plain) {
            failures.push(error.to_string());
        }
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(anyhow!(failures.join("\n")))
    }
}

thread_local! {
    /// One game runs whole on one rayon worker, so this thread's buffer of its AI-team decision
    /// durations is sound; cleared and drained per game (rule 4 bans statics in pure crates only).
    static TIMINGS: RefCell<Vec<Duration>> = const { RefCell::new(Vec::new()) };
    /// This thread's game seed (R6833000).
    static SEED: RefCell<String> = const { RefCell::new(String::new()) };
    /// The longest decision's replay data (R6833000).
    static SLOWEST: RefCell<Option<SlowDuosDecision>> = const { RefCell::new(None) };
}

/// R6833000: the slowest decision's replay data; only the longest is kept.
#[derive(Clone, Debug)]
struct SlowDuosDecision {
    state: DuosState,
    seat: DuosSeat,
    seed: String,
    cursor: u32,
    elapsed: Duration,
}

/// `duos_gate_game_with`'s decider timing `duos_decision` (R6654000): one duration per `Some`.
fn timed_decision(state: &DuosState, seat: DuosSeat, options: &mut AiOptions<'_>) -> Option<DuosDecision> {
    let cursor = options.rng.cursor();
    let started = Instant::now();
    let decided = duos_decision(state, seat, options);
    if decided.is_some() {
        let elapsed = started.elapsed();
        TIMINGS.with(|timings| timings.borrow_mut().push(elapsed));
        SLOWEST.with(|slowest| {
            let mut slowest = slowest.borrow_mut();
            if slowest.as_ref().is_none_or(|held| elapsed > held.elapsed) {
                *slowest = Some(SlowDuosDecision {
                    state: state.clone(),
                    seat,
                    seed: SEED.with(|seed| seed.borrow().clone()),
                    cursor,
                    elapsed,
                });
            }
        });
    }
    decided
}

/// One game through the timed path (R6654000/R6833000).
fn play_timed_game(n: usize, opponent: DuosOpponent) -> TimedGame {
    TIMINGS.with(|timings| timings.borrow_mut().clear());
    SLOWEST.with(|slowest| slowest.borrow_mut().take());
    SEED.with(|seed| *seed.borrow_mut() = opponent.seed(DUOS_GATE_SERIES, n));
    // R7219000: every AI-team row the game builds, kept or cut, in send order beside the timings.
    let mut rows: Vec<DuosDecisionRow> = Vec::new();
    let game = duos_gate_game_with_hook(
        n,
        DUOS_GATE_SERIES,
        opponent,
        DUOS_GATE_BUDGET,
        timed_decision,
        Some(&mut |row: DuosDecisionRow| rows.push(row)),
    );
    let timings = TIMINGS.with(|timings| std::mem::take(&mut *timings.borrow_mut()));
    let slowest = SLOWEST.with(|slowest| slowest.borrow_mut().take());
    let mut timed = TimedGame::from_game(game, &timings, &rows);
    timed.slowest = slowest;
    timed
}

fn ms_of(duration: Duration) -> f64 {
    duration.as_secs_f64() * MS_PER_SECOND
}

/// R6654000: the longest of `timings` with its ordinal (first of equal maxima); None when empty.
fn slowest(timings: &[Duration]) -> Option<(usize, Duration)> {
    let mut longest: Option<(usize, Duration)> = None;
    for (ordinal, &timing) in timings.iter().enumerate() {
        if longest.is_none_or(|(_, held)| timing > held) {
            longest = Some((ordinal, timing));
        }
    }
    longest
}

/// R6654000: one gate game with its timing, flattened for `analysis/`;
/// only the re-timed slowest reaches a verdict (R6833000).
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
struct TimedGame {
    #[serde(flatten)]
    game: DuosGateGame,
    /// Longest timed decision in milliseconds; None (never 0) when none was timed.
    slowest_decision_ms: Option<f64>,
    /// R7219000: action number the slowest decision was sent at, read off its captured row, so it
    /// survives the row cap; None when none was timed.
    slowest_decision_at: Option<usize>,
    /// The slowest decision's ordinal among the timed decisions.
    slowest_decision_ordinal: Option<usize>,
    /// R7219000: the slowest decision's row, captured before the row cap takes it, so the line
    /// carries it even past the cap.
    slowest_decision: Option<DuosDecisionRow>,
    timed_decisions: usize,
    decision_ms_total: f64,
    /// The slowest replay data (R6833000); never serialized.
    #[serde(skip)]
    slowest: Option<SlowDuosDecision>,
}

impl TimedGame {
    /// `rows` holds every AI-team row the game built, in send order beside `timings`, kept or cut.
    fn from_game(game: DuosGateGame, timings: &[Duration], rows: &[DuosDecisionRow]) -> Self {
        let (ordinal, ms) = match slowest(timings) {
            Some((ordinal, longest)) => (Some(ordinal), Some(ms_of(longest))),
            None => (None, None),
        };
        // R7219000: the slowest row out of every row built, never the truncated `decisions` by
        // ordinal, so both survive the row cap.
        let slowest_row = ordinal.and_then(|ordinal| rows.get(ordinal).cloned());
        Self {
            slowest_decision_ms: ms,
            slowest_decision_at: slowest_row.as_ref().map(|row| row.at),
            slowest_decision_ordinal: ordinal,
            slowest_decision: slowest_row,
            timed_decisions: timings.len(),
            decision_ms_total: timings.iter().map(|&timing| ms_of(timing)).sum(),
            slowest: None,
            game,
        }
    }
}

/// R6654000: one matchup's report with its AI-team timing: the slowest over its games (with
/// seed) and the mean over every timed decision; None when none timed.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
struct TimedReport {
    #[serde(flatten)]
    report: DuosGateReport,
    slowest_decision_ms: Option<f64>,
    slowest_decision_seed: Option<String>,
    mean_decision_ms: Option<f64>,
}

impl TimedReport {
    fn from_report(report: DuosGateReport, played: &[TimedGame]) -> Self {
        let mut slowest_ms: Option<f64> = None;
        let mut slowest_seed: Option<String> = None;
        let mut total = 0.0;
        let mut count = 0usize;
        for game in played {
            total += game.decision_ms_total;
            count += game.timed_decisions;
            if let Some(ms) = game.slowest_decision_ms
                && slowest_ms.is_none_or(|held| ms > held)
            {
                slowest_ms = Some(ms);
                slowest_seed = Some(game.game.seed.clone());
            }
        }
        Self {
            slowest_decision_ms: slowest_ms,
            slowest_decision_seed: slowest_seed,
            mean_decision_ms: if count > 0 {
                Some(total / count as f64)
            } else {
                None
            },
            report,
        }
    }
}

/// R6833000: the matchup's slowest decision; None when nothing timed.
fn slowest_candidate(played: &[TimedGame]) -> Option<&SlowDuosDecision> {
    let mut slowest: Option<&SlowDuosDecision> = None;
    let mut slowest_ms: Option<f64> = None;
    for game in played {
        let Some(candidate) = game.slowest.as_ref() else {
            continue;
        };
        let Some(ms) = game.slowest_decision_ms else {
            continue;
        };
        if slowest_ms.is_none_or(|held| ms > held) {
            slowest_ms = Some(ms);
            slowest = Some(candidate);
        }
    }
    slowest
}

/// R6833000: the slowest decision re-timed through the shared yardstick (the wrapper
/// `duos_decision`, not the inner `decide`), with this machine's raw ms beside it.
struct RetimedSlowest {
    seed: String,
    seat: DuosSeat,
    ms: f64,
    raw_ms: f64,
}

fn retimed_slowest(slowest: Option<&SlowDuosDecision>) -> Result<Option<RetimedSlowest>> {
    let Some(slow) = slowest else {
        return Ok(None);
    };
    let timing = time_with_yardstick(DUOS_GATE_MAX_DECISION_MS, || {
        let mut options = AiOptions::with_budget(
            Rng::new(&format!("{}:ctl:{}", slow.seed, slow.seat.as_str()), slow.cursor),
            DUOS_GATE_BUDGET,
        );
        let decision = duos_decision(&slow.state, slow.seat, &mut options);
        JudgedRun {
            nodes: decision
                .as_ref()
                .and_then(|decision| decision.decision.as_ref())
                .map_or(0, |inner| inner.stats.nodes as i64),
            reason: decision
                .as_ref()
                .and_then(|decision| decision.decision.as_ref())
                .map_or_else(|| "none".to_string(), |inner| literal(&inner.reason)),
            replied: decision
                .as_ref()
                .and_then(|decision| decision.decision.as_ref())
                .map_or(0, |inner| inner.stats.replied),
            worlds_scored: decision
                .as_ref()
                .and_then(|decision| decision.decision.as_ref())
                .map_or(0, |inner| inner.stats.worlds_scored),
            fell_short: decision
                .as_ref()
                .and_then(|decision| decision.decision.as_ref())
                .is_some_and(|inner| inner.fell_short()),
        }
    })?;
    Ok(Some(RetimedSlowest {
        seed: slow.seed.clone(),
        seat: slow.seat,
        ms: timing.ms,
        raw_ms: timing.raw_ms,
    }))
}

/// R6833000: nothing timed passes; past `DUOS_GATE_MAX_DECISION_MS` fails naming seed and seat.
fn timing_verdict(slowest: Option<&RetimedSlowest>) -> Result<()> {
    match slowest {
        Some(slow) if slow.ms > DUOS_GATE_MAX_DECISION_MS => Err(anyhow!(
            "the Duos gate failed on time: the slowest AI-team decision took {:.1} ms ({:.1} ms on this machine; {} of {}), past DUOS_GATE_MAX_DECISION_MS ({DUOS_GATE_MAX_DECISION_MS} ms)",
            slow.ms,
            slow.raw_ms,
            slow.seat,
            slow.seed,
        )),
        _ => Ok(()),
    }
}

/// R6833000: the slowest decision as one stderr line in the pinned fixtures' shape.
fn slowest_position_line(slow: &SlowDuosDecision) -> Result<String> {
    Ok(serde_json::to_string(&serde_json::json!({
        "seed": slow.seed,
        "seat": slow.seat,
        "rngSeed": format!("{}:ctl:{}", slow.seed, slow.seat.as_str()),
        "rngCursor": slow.cursor,
        "state": slow.state,
    }))?)
}

/// Pass, or an `Err` naming the opponent, the floor, the counts and every offending game (#1429).
fn verdict(report: &DuosGateReport, played: &[DuosGateGame]) -> Result<()> {
    if report.passes() {
        return Ok(());
    }
    let not_won: Vec<String> = played
        .iter()
        .filter(|game| !game.won)
        .map(|game| {
            format!(
                "{} (AI team {}, {})",
                game.seed,
                game.subject,
                game.reason.as_deref().unwrap_or("unfinished")
            )
        })
        .collect();
    let refused: Vec<String> = played
        .iter()
        .filter(|game| game.rejected > 0)
        .map(|game| {
            format!(
                "{} (AI team {}, {} refused, {} by the AI team)",
                game.seed, game.subject, game.rejected, game.ai_rejected
            )
        })
        .collect();
    let fell_back: Vec<String> = played
        .iter()
        .filter(|game| game.fallbacks > 0)
        .map(|game| format!("{} ({} fallbacks)", game.seed, game.fallbacks))
        .collect();
    let panicked: Vec<String> = played
        .iter()
        .filter(|game| game.sim_panics > 0)
        .map(|game| match &game.first_sim_panic {
            Some(first) => format!(
                "{} ({} search panics, the first in {}'s search: {})",
                game.seed, game.sim_panics, first.seat, first.message
            ),
            None => format!("{} ({} search panics)", game.seed, game.sim_panics),
        })
        .collect();
    let pool_panicked: Vec<String> = played
        .iter()
        .filter(|game| game.pool_panics > 0)
        .map(|game| match &game.first_pool_panic {
            Some(first) => format!(
                "{} ({} pool-loss panics, the first in {}'s pool loss: {})",
                game.seed, game.pool_panics, first.seat, first.message
            ),
            None => format!("{} ({} pool-loss panics)", game.seed, game.pool_panics),
        })
        .collect();
    let pass_panicked: Vec<String> = played
        .iter()
        .filter(|game| game.pass_panics > 0)
        .map(|game| match &game.first_pass_panic {
            Some(first) => format!(
                "{} ({} pass-count panics, the first in {}'s pass count: {})",
                game.seed, game.pass_panics, first.seat, first.message
            ),
            None => format!("{} ({} pass-count panics)", game.seed, game.pass_panics),
        })
        .collect();
    let did_not_replay: Vec<String> = played
        .iter()
        .filter(|game| game.replay_errors > 0)
        .map(|game| {
            format!(
                "{} (AI team {}, {} replay errors)",
                game.seed, game.subject, game.replay_errors
            )
        })
        .collect();
    let threw: Vec<String> = played
        .iter()
        .filter_map(|game| {
            let first = game.first_thrown.as_ref()?;
            Some(format!(
                "{} (AI team {}, {}: {})",
                game.seed, game.subject, first.seat, first.message
            ))
        })
        .collect();
    Err(anyhow!(
        "the Duos gate failed against the {} team: {} wins and {} draws in {} games ({:.3}), {} needed; \
         {} actions refused, none allowed; {} fallback actions, none allowed; {} search panics, none \
         allowed; {} pool-loss panics, none allowed; {} pass-count panics, none allowed; {} replay errors, \
         none allowed; {} thrown errors, none allowed; not won: {}; refused: {}; fell back: {}; panicked: {}; \
         pool loss failed: {}; pass count failed: {}; did not replay: {}; threw: {}",
        report.opponent,
        report.wins,
        report.draws,
        report.games,
        report.rate(),
        report.opponent.win_floor(),
        report.rejected,
        report.fallbacks,
        report.sim_panics,
        report.pool_panics,
        report.pass_panics,
        report.replay_errors,
        report.thrown,
        listed(&not_won),
        listed(&refused),
        listed(&fell_back),
        listed(&panicked),
        listed(&pool_panicked),
        listed(&pass_panicked),
        listed(&did_not_replay),
        listed(&threw)
    ))
}

fn listed(items: &[String]) -> String {
    if items.is_empty() {
        "none".to_string()
    } else {
        items.join(", ")
    }
}

#[cfg(test)]
mod tests {

    use super::*;
    use crate::arena::{SCREEN_MAX_GAMES, SCREEN_MIN_DECIDED};
    use crate::fork_screen::{
        append_save_line, check_header, create_save, parse_save_lines, plan_missing, split_save,
    };
    use jackioh_ai::{
        DUOS_GATE_GREEDY_WIN_FLOOR, DUOS_GATE_MAX_DECISION_ROWS, DUOS_GATE_WIN_FLOOR, DecisionReason,
        DuosDecisionRow, DuosSimPanic, DuosThrownError, SearchStats,
    };
    use jackioh_engine::ActionBody;
    use jackioh_engine::wire::{DuosActionBody, DuosSeat, Team};

    fn game(n: usize, won: bool) -> DuosGateGame {
        DuosGateGame {
            seed: format!("{DUOS_GATE_SERIES}:{n}"),
            subject: jackioh_ai::duos_gate_subject(n),
            opponent: DuosOpponent::Random,
            won,
            drawn: false,
            reason: Some("poolEmptied".to_string()),
            actions: 1,
            rejected: 0,
            ai_rejected: 0,
            fallbacks: 0,
            sim_panics: 0,
            first_sim_panic: None,
            pool_panics: 0,
            first_pool_panic: None,
            pass_panics: 0,
            first_pass_panic: None,
            decisions: Vec::new(),
            decisions_cut: 0,
            replay_hash: "00000000".to_string(),
            replay_errors: 0,
            first_thrown: None,
        }
    }

    #[test]
    fn b32_the_duos_gate_passes_at_the_floor_and_fails_one_win_under_it() {
        let needed = (DUOS_GATE_WIN_FLOOR * DUOS_GATE_GAMES_SMOKE as f64).ceil() as usize;
        let at_floor: Vec<DuosGateGame> = (1..=DUOS_GATE_GAMES_SMOKE)
            .map(|n| game(n, n <= needed))
            .collect();
        assert!(verdict(&duos_gate_report(DuosOpponent::Random, &at_floor), &at_floor).is_ok());

        let under: Vec<DuosGateGame> = (1..=DUOS_GATE_GAMES_SMOKE).map(|n| game(n, n < needed)).collect();
        let error = verdict(&duos_gate_report(DuosOpponent::Random, &under), &under)
            .unwrap_err()
            .to_string();
        assert!(error.contains(&format!("{DUOS_GATE_SERIES}:{needed}")), "{error}");
    }

    #[test]
    fn b32_the_greedy_matchup_passes_at_its_own_floor_and_fails_one_win_under_it() {
        let greedy = |n: usize, won: bool| DuosGateGame {
            seed: DuosOpponent::Greedy.seed(DUOS_GATE_SERIES, n),
            opponent: DuosOpponent::Greedy,
            ..game(n, won)
        };
        let needed = (DUOS_GATE_GREEDY_WIN_FLOOR * DUOS_GATE_GAMES_SMOKE as f64).ceil() as usize;
        let at_floor: Vec<DuosGateGame> = (1..=DUOS_GATE_GAMES_SMOKE)
            .map(|n| greedy(n, n <= needed))
            .collect();
        assert!(verdict(&duos_gate_report(DuosOpponent::Greedy, &at_floor), &at_floor).is_ok());

        let under: Vec<DuosGateGame> = (1..=DUOS_GATE_GAMES_SMOKE)
            .map(|n| greedy(n, n < needed))
            .collect();
        let error = verdict(&duos_gate_report(DuosOpponent::Greedy, &under), &under)
            .unwrap_err()
            .to_string();
        assert!(error.contains("against the greedy team"), "{error}");
        assert!(
            error.contains(&format!("{DUOS_GATE_SERIES}:greedy:{needed}")),
            "{error}"
        );
    }

    #[test]
    fn b32_the_ai_plays_team_a_in_odd_games_and_team_b_in_even_ones() {
        assert_eq!(jackioh_ai::duos_gate_subject(1), Team::A);
        assert_eq!(jackioh_ai::duos_gate_subject(2), Team::B);
    }

    #[test]
    fn b32_a_refused_action_fails_the_duos_gate_with_every_game_won_and_names_its_seed_and_team() {
        let mut played: Vec<DuosGateGame> = (1..=DUOS_GATE_GAMES_SMOKE).map(|n| game(n, true)).collect();
        assert!(verdict(&duos_gate_report(DuosOpponent::Random, &played), &played).is_ok());

        played[2].rejected = 2;
        played[2].ai_rejected = 1;
        played[3].rejected = 1;
        let error = verdict(&duos_gate_report(DuosOpponent::Random, &played), &played)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains(&format!(
                "{DUOS_GATE_SERIES}:3 (AI team a, 2 refused, 1 by the AI team)"
            )),
            "{error}"
        );
        assert!(
            error.contains(&format!(
                "{DUOS_GATE_SERIES}:4 (AI team b, 1 refused, 0 by the AI team)"
            )),
            "{error}"
        );
        assert!(error.contains("3 actions refused"), "{error}");
    }

    #[test]
    fn b32_a_replay_error_fails_the_duos_gate_with_every_game_won_and_names_its_seed() {
        let mut played: Vec<DuosGateGame> = (1..=DUOS_GATE_GAMES_SMOKE).map(|n| game(n, true)).collect();
        assert!(verdict(&duos_gate_report(DuosOpponent::Random, &played), &played).is_ok());

        played[4].replay_errors = 1;
        let error = verdict(&duos_gate_report(DuosOpponent::Random, &played), &played)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains(&format!("{DUOS_GATE_SERIES}:5 (AI team a, 1 replay errors)")),
            "{error}"
        );
        assert!(error.contains("1 replay errors, none allowed"), "{error}");
    }

    #[test]
    fn b32_a_fallback_fails_the_duos_gate_with_every_game_won_and_names_its_seed_and_count() {
        let mut played: Vec<DuosGateGame> = (1..=DUOS_GATE_GAMES_SMOKE).map(|n| game(n, true)).collect();
        assert!(verdict(&duos_gate_report(DuosOpponent::Random, &played), &played).is_ok());

        played[2].fallbacks = 2;
        played[3].fallbacks = 1;
        let error = verdict(&duos_gate_report(DuosOpponent::Random, &played), &played)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains(&format!(
                "fell back: {DUOS_GATE_SERIES}:3 (2 fallbacks), {DUOS_GATE_SERIES}:4 (1 fallbacks)"
            )),
            "{error}"
        );
        assert!(error.contains("3 fallback actions, none allowed"), "{error}");
        assert!(error.contains("refused: none"), "{error}");
    }

    #[test]
    fn b32_a_search_panic_fails_the_duos_gate_with_every_game_won_and_names_its_seed_seat_and_message() {
        let mut played: Vec<DuosGateGame> = (1..=DUOS_GATE_GAMES_SMOKE).map(|n| game(n, true)).collect();
        assert!(verdict(&duos_gate_report(DuosOpponent::Random, &played), &played).is_ok());

        played[2].sim_panics = 2;
        played[2].first_sim_panic = Some(DuosSimPanic {
            seat: DuosSeat::A2,
            message: "a guessed world broke".into(),
        });
        let error = verdict(&duos_gate_report(DuosOpponent::Random, &played), &played)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains(&format!(
                "panicked: {DUOS_GATE_SERIES}:3 (2 search panics, the first in a2's search: a guessed world \
                 broke)"
            )),
            "{error}"
        );
        assert!(error.contains("2 search panics, none allowed"), "{error}");
        assert!(error.contains("fell back: none"), "{error}");
    }

    #[test]
    fn b32_a_pool_loss_panic_fails_the_duos_gate_with_every_game_won_and_names_its_seed_seat_and_message() {
        let mut played: Vec<DuosGateGame> = (1..=DUOS_GATE_GAMES_SMOKE).map(|n| game(n, true)).collect();
        assert!(verdict(&duos_gate_report(DuosOpponent::Random, &played), &played).is_ok());

        played[3].pool_panics = 1;
        played[3].first_pool_panic = Some(DuosSimPanic {
            seat: DuosSeat::B1,
            message: "a teammate's board broke".into(),
        });
        let error = verdict(&duos_gate_report(DuosOpponent::Random, &played), &played)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains(&format!(
                "pool loss failed: {DUOS_GATE_SERIES}:4 (1 pool-loss panics, the first in b1's pool loss: a \
                 teammate's board broke)"
            )),
            "{error}"
        );
        assert!(error.contains("1 pool-loss panics, none allowed"), "{error}");
        assert!(error.contains("0 search panics, none allowed"), "{error}");
        assert!(error.contains("; panicked: none"), "{error}");
    }

    #[test]
    fn b32_a_pass_count_panic_fails_the_duos_gate_with_every_game_won_and_names_its_seed_seat_and_message() {
        let mut played: Vec<DuosGateGame> = (1..=DUOS_GATE_GAMES_SMOKE).map(|n| game(n, true)).collect();
        assert!(verdict(&duos_gate_report(DuosOpponent::Random, &played), &played).is_ok());

        played[2].pass_panics = 2;
        played[2].first_pass_panic = Some(DuosSimPanic {
            seat: DuosSeat::A2,
            message: "a teammate's hand broke".into(),
        });
        let error = verdict(&duos_gate_report(DuosOpponent::Random, &played), &played)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains(&format!(
                "pass count failed: {DUOS_GATE_SERIES}:3 (2 pass-count panics, the first in a2's pass count: \
                 a teammate's hand broke)"
            )),
            "{error}"
        );
        assert!(error.contains("2 pass-count panics, none allowed"), "{error}");
        assert!(error.contains("0 pool-loss panics, none allowed"), "{error}");
        assert!(error.contains("; pool loss failed: none"), "{error}");
        assert!(error.contains("; panicked: none"), "{error}");
    }

    #[test]
    fn b32_a_thrown_error_fails_the_duos_gate_with_every_game_won_and_names_its_seed_seat_and_message() {
        let mut played: Vec<DuosGateGame> = (1..=DUOS_GATE_GAMES_SMOKE).map(|n| game(n, true)).collect();
        assert!(verdict(&duos_gate_report(DuosOpponent::Random, &played), &played).is_ok());

        played[1].first_thrown = Some(DuosThrownError {
            seat: DuosSeat::B1,
            message: "reducing a \"play\" threw (round 3): broke".into(),
        });
        let error = verdict(&duos_gate_report(DuosOpponent::Random, &played), &played)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains(&format!(
                "threw: {DUOS_GATE_SERIES}:2 (AI team b, b1: reducing a \"play\" threw (round 3): broke)"
            )),
            "{error}"
        );
        assert!(error.contains("1 thrown errors, none allowed"), "{error}");
        assert!(error.contains("did not replay: none"), "{error}");
        assert!(error.contains("; panicked: none"), "{error}");
    }

    /// A stand-in AI team whose decider panics on its first decision (#7853).
    fn panicking_team(_: &DuosState, _: DuosSeat, _: &mut AiOptions<'_>) -> Option<DuosDecision> {
        panic!("a planted decider bug");
    }

    #[test]
    fn b32_a_run_whose_ai_decider_panics_plays_every_game_and_fails_naming_each_seed_and_the_message() {
        jackioh_cards::register_all();
        let played: Vec<DuosGateGame> = (1..=2)
            .map(|n| {
                jackioh_ai::duos_gate_game_with(
                    n,
                    DUOS_GATE_SERIES,
                    DuosOpponent::Random,
                    DUOS_GATE_BUDGET,
                    panicking_team,
                )
            })
            .collect();
        let report = duos_gate_report(DuosOpponent::Random, &played);
        assert_eq!((report.games, report.thrown), (2, 2), "{report:?}");
        let error = verdict(&report, &played).unwrap_err().to_string();
        for game in &played {
            let thrown = game.first_thrown.as_ref().expect("the panic is recorded");
            assert_eq!(thrown.seat.team(), game.subject);
            assert!(thrown.message.ends_with("a planted decider bug"), "{thrown:?}");
            assert!(
                error.contains(&format!(
                    "{} (AI team {}, {}: {})",
                    game.seed, game.subject, thrown.seat, thrown.message
                )),
                "{error}"
            );
        }
        assert!(error.contains("2 thrown errors, none allowed"), "{error}");
    }

    #[test]
    fn b32_no_games_is_no_pass() {
        assert!(verdict(&duos_gate_report(DuosOpponent::Random, &[]), &[]).is_err());
    }

    fn row(at: usize) -> DuosDecisionRow {
        DuosDecisionRow {
            at,
            seat: DuosSeat::A1,
            body: DuosActionBody::Duel {
                body: ActionBody::EndTurn,
            },
            action: None,
            reason: None,
            stats: None,
            fallback: false,
            sim_panics: 0,
            pool_panic: false,
            pass_panic: false,
        }
    }

    #[test]
    fn r6654000_slowest_keeps_the_longest_decision_and_its_ordinal() {
        assert_eq!(slowest(&[]), None);
        assert_eq!(
            slowest(&[
                Duration::from_millis(3),
                Duration::from_millis(9),
                Duration::from_millis(5)
            ]),
            Some((1, Duration::from_millis(9)))
        );
        assert_eq!(
            slowest(&[Duration::from_millis(7), Duration::from_millis(7)]),
            Some((0, Duration::from_millis(7)))
        );
        let mut lined = game(1, true);
        lined.decisions = vec![row(4), row(9)];
        let timed = TimedGame::from_game(
            lined,
            &[Duration::from_millis(2), Duration::from_millis(6)],
            &[row(4), row(9)],
        );
        assert_eq!(timed.slowest_decision_ordinal, Some(1));
        assert_eq!(timed.slowest_decision_at, Some(9));
        assert_eq!(timed.timed_decisions, 2);
        // Past the row cap the ordinal still counts every timed decision, and the `at` and the
        // row come from the captured rows, never the truncated `decisions` (R7219000).
        let mut many = game(1, true);
        many.decisions = (0..DUOS_GATE_MAX_DECISION_ROWS).map(row).collect();
        many.decisions_cut = 1;
        let mut timings = vec![Duration::ZERO; DUOS_GATE_MAX_DECISION_ROWS + 1];
        timings[DUOS_GATE_MAX_DECISION_ROWS] = Duration::from_millis(1);
        let rows: Vec<DuosDecisionRow> = (0..=DUOS_GATE_MAX_DECISION_ROWS).map(row).collect();
        let past = TimedGame::from_game(many, &timings, &rows);
        assert_eq!(past.slowest_decision_ordinal, Some(DUOS_GATE_MAX_DECISION_ROWS));
        assert_eq!(past.slowest_decision_at, Some(DUOS_GATE_MAX_DECISION_ROWS));
        assert_eq!(
            past.slowest_decision.as_ref().map(|kept| kept.at),
            Some(DUOS_GATE_MAX_DECISION_ROWS)
        );
        // No timed decision is None, never 0.
        let none = TimedGame::from_game(game(1, true), &[], &[]);
        assert_eq!(none.slowest_decision_ms, None);
        assert_eq!(none.slowest_decision_at, None);
        assert_eq!(none.slowest_decision_ordinal, None);
        assert!(none.slowest_decision.is_none());
        assert_eq!(none.timed_decisions, 0);
    }

    #[test]
    fn r7219000_slowest_row_survives_the_row_cap() {
        // A planted long game: more AI-team decisions than the cap keeps, the slowest past it.
        let rows: Vec<DuosDecisionRow> = (0..=DUOS_GATE_MAX_DECISION_ROWS)
            .map(|at| DuosDecisionRow {
                reason: Some(DecisionReason::Search),
                stats: Some(SearchStats {
                    nodes: 12,
                    ..SearchStats::default()
                }),
                ..row(at)
            })
            .collect();
        let mut kept = game(1, true);
        kept.decisions = rows[..DUOS_GATE_MAX_DECISION_ROWS].to_vec();
        kept.decisions_cut = 1;
        let mut timings = vec![Duration::ZERO; DUOS_GATE_MAX_DECISION_ROWS + 1];
        timings[DUOS_GATE_MAX_DECISION_ROWS] = Duration::from_millis(1);
        let past = TimedGame::from_game(kept, &timings, &rows);
        assert_eq!(past.slowest_decision_ordinal, Some(DUOS_GATE_MAX_DECISION_ROWS));
        assert_eq!(past.slowest_decision_at, Some(DUOS_GATE_MAX_DECISION_ROWS));
        let carried = past
            .slowest_decision
            .as_ref()
            .expect("past the cap the slowest row is kept");
        assert_eq!(carried.at, DUOS_GATE_MAX_DECISION_ROWS);
        assert_eq!(carried.reason, Some(DecisionReason::Search));
        assert!(
            carried.stats.is_some_and(|stats| stats.nodes == 12),
            "{carried:?}"
        );
        let line = serde_json::to_value(&past).expect("a timed game serialises");
        assert_eq!(line["slowestDecisionAt"], DUOS_GATE_MAX_DECISION_ROWS, "{line}");
        assert_eq!(
            line["slowestDecision"]["at"], DUOS_GATE_MAX_DECISION_ROWS,
            "{line}"
        );
        assert_eq!(line["slowestDecision"]["reason"], "search", "{line}");
        assert_eq!(line["slowestDecision"]["stats"]["nodes"], 12, "{line}");
        // The line still reads as its game: the new slot is beside the flattened game.
        let back: DuosGateGame = serde_json::from_value(line).expect("the timed line reads as its game");
        assert_eq!(back.decisions.len(), DUOS_GATE_MAX_DECISION_ROWS);
    }

    #[test]
    fn r6654000_a_one_game_gate_run_reports_a_finite_slowest_decision_that_brackets_every_timing() {
        jackioh_cards::register_all();
        TIMINGS.with(|timings| timings.borrow_mut().clear());
        let wall = Instant::now();
        // R7219000: the hook hands every row out, so the line keeps the slowest one.
        let mut rows: Vec<DuosDecisionRow> = Vec::new();
        let live = duos_gate_game_with_hook(
            1,
            DUOS_GATE_SERIES,
            DuosOpponent::Random,
            DUOS_GATE_BUDGET,
            timed_decision,
            Some(&mut |row: DuosDecisionRow| rows.push(row)),
        );
        let wall_ms = ms_of(wall.elapsed());
        let timings = TIMINGS.with(|timings| std::mem::take(&mut *timings.borrow_mut()));
        let timed = TimedGame::from_game(live, &timings, &rows);
        assert_eq!(rows.len(), timed.timed_decisions);
        assert!(
            timed.timed_decisions > 0,
            "a gate game times its AI-team decisions"
        );
        let slowest_ms = timed
            .slowest_decision_ms
            .expect("a timed game has a slowest decision");
        assert!(slowest_ms.is_finite() && slowest_ms >= 0.0, "{slowest_ms}");
        let max_ms = ms_of(*timings.iter().max().expect("a decision was timed"));
        assert_eq!(timed.slowest_decision_ms, Some(max_ms));
        let (ordinal, _) = slowest(&timings).expect("a decision was timed");
        assert_eq!(timed.slowest_decision_ordinal, Some(ordinal));
        assert_eq!(timed.slowest_decision_at, Some(rows[ordinal].at));
        assert_eq!(
            timed.slowest_decision.as_ref().map(|row| row.at),
            Some(rows[ordinal].at)
        );
        for timing in &timings {
            assert!(ms_of(*timing) <= slowest_ms, "{timing:?} over {slowest_ms}");
        }
        assert!(slowest_ms <= wall_ms, "{slowest_ms} over {wall_ms}");
        // Timing cannot change play: the same game untimed.
        let plain = jackioh_ai::duos_gate_game(1, DUOS_GATE_SERIES, DuosOpponent::Random);
        assert_eq!(timed.game.actions, plain.actions);
        assert_eq!(timed.game.won, plain.won);
        assert_eq!(timed.game.replay_hash, plain.replay_hash);
    }

    #[test]
    fn r6654000_the_timed_game_line_keeps_the_original_keys() {
        let lined = game(1, true);
        let timed = TimedGame::from_game(lined.clone(), &[Duration::from_millis(2)], &[row(0)]);
        let line = serde_json::to_string(&timed).expect("a timed game serialises");
        let back: DuosGateGame = serde_json::from_str(&line).expect("the timed line reads as its game");
        assert_eq!(back, lined);
        assert!(line.contains("slowestDecisionMs"), "{line}");
    }

    #[test]
    fn r6833000_slowest_past_the_max_fails_the_gate_while_at_or_under_passes() {
        let at = |ms: f64| RetimedSlowest {
            seed: format!("{DUOS_GATE_SERIES}:1"),
            seat: DuosSeat::A1,
            ms,
            raw_ms: ms,
        };
        assert!(timing_verdict(None).is_ok());
        let under = at(DUOS_GATE_MAX_DECISION_MS);
        assert!(timing_verdict(Some(&under)).is_ok());
        let over = at(DUOS_GATE_MAX_DECISION_MS + 0.1);
        let error = timing_verdict(Some(&over)).unwrap_err().to_string();
        assert!(error.contains("failed on time"), "{error}");
        assert!(error.contains(&format!("{DUOS_GATE_SERIES}:1")), "{error}");
        assert!(error.contains("a1"), "{error}");
        assert!(error.contains("DUOS_GATE_MAX_DECISION_MS"), "{error}");
        let untimed = TimedGame::from_game(game(1, true), &[], &[]);
        assert!(slowest_candidate(std::slice::from_ref(&untimed)).is_none());
        assert!(timing_verdict(None).is_ok());
    }

    #[test]
    fn r6833000_the_slowest_candidate_replays_its_stream_and_prints_in_pinned_shape() {
        jackioh_cards::register_all();
        let timed = play_timed_game(1, DuosOpponent::Random);
        let slow =
            slowest_candidate(std::slice::from_ref(&timed)).expect("a timed game keeps its slowest decision");
        assert_eq!(slow.seed, format!("{DUOS_GATE_SERIES}:1"));
        assert_eq!(slow.seat.team(), Team::A);
        assert_eq!(Some(ms_of(slow.elapsed)), timed.slowest_decision_ms);
        let line = slowest_position_line(slow).expect("the slowest position prints");
        let back: serde_json::Value = serde_json::from_str(&line).expect("the slowest position is JSON");
        assert_eq!(back["seed"], serde_json::json!(slow.seed));
        assert_eq!(
            back["rngSeed"],
            serde_json::json!(format!("{}:ctl:{}", slow.seed, slow.seat.as_str()))
        );
        assert!(back["rngCursor"].is_number(), "{line}");
        assert_eq!(back["seat"], serde_json::json!(slow.seat.as_str()), "{line}");
        serde_json::from_value::<DuosState>(back["state"].clone())
            .expect("the slowest position carries its state");
    }

    #[test]
    fn r6654000_the_report_mean_is_total_over_count() {
        let first = TimedGame::from_game(
            game(1, true),
            &[Duration::from_millis(10), Duration::from_millis(30)],
            &[row(4), row(9)],
        );
        let second = TimedGame::from_game(game(2, false), &[Duration::from_millis(20)], &[row(1)]);
        let plain = [first.game.clone(), second.game.clone()];
        let timed =
            TimedReport::from_report(duos_gate_report(DuosOpponent::Random, &plain), &[first, second]);
        assert_eq!(timed.slowest_decision_ms, Some(ms_of(Duration::from_millis(30))));
        assert_eq!(
            timed.slowest_decision_seed.as_deref(),
            Some(format!("{DUOS_GATE_SERIES}:1").as_str())
        );
        let mean = timed.mean_decision_ms.expect("two timed games have a mean");
        let expected = (ms_of(Duration::from_millis(10))
            + ms_of(Duration::from_millis(30))
            + ms_of(Duration::from_millis(20)))
            / 3.0;
        assert!((mean - expected).abs() < 1e-9, "{mean} against {expected}");
        assert_eq!(timed.report.games, 2);
        assert_eq!(timed.report.wins, 1);
        // Nothing timed is nothing reported, never 0.
        let empty = TimedReport::from_report(duos_gate_report(DuosOpponent::Random, &[]), &[]);
        assert_eq!(empty.slowest_decision_ms, None);
        assert_eq!(empty.slowest_decision_seed, None);
        assert_eq!(empty.mean_decision_ms, None);
    }

    fn save_line(opponent: DuosOpponent, n: usize, won: bool) -> DuosSaveLine {
        let mut game = game(n, won);
        game.seed = opponent.seed(DUOS_GATE_SERIES, n);
        game.opponent = opponent;
        let timed = TimedGame::from_game(game, &[Duration::from_millis(1)], &[row(0)]);
        DuosSaveLine::of(&timed, opponent, n)
    }

    fn save_file(lines: &[DuosSaveLine], games: i32, extend: bool) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!(
            "jackioh-duos-save-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        let _ = std::fs::remove_file(&path);
        let header = duos_header(games, extend);
        create_save(&path, &header).expect("save creates");
        for line in lines {
            append_save_line(&path, line).expect("line appends");
        }
        path
    }

    #[test]
    fn duos_save_resume_after_cut_plays_only_missing() {
        // Four games, two per matchup, all won: the uninterrupted decided count.
        let full: Vec<DuosSaveLine> = [DuosOpponent::Random, DuosOpponent::Greedy]
            .iter()
            .flat_map(|opponent| (1..=2).map(move |n| save_line(*opponent, n, true)))
            .collect();
        let decided_full = decided_of_duos(&full.iter().map(|line| line.game.clone()).collect::<Vec<_>>());
        assert_eq!(decided_full, 4);
        // A cut file holding only game 1 of each matchup: the rerun plans the same target and
        // plays only the two missing games.
        let cut: Vec<DuosSaveLine> = full.iter().filter(|line| line.n == 1).cloned().collect();
        let path = save_file(&cut, 2, false);
        let (header, raw) = split_save(&path).expect("cut parses");
        assert_eq!(header.screen, "duos");
        let (mut map, torn) =
            parse_save_lines::<DuosSaveLine>(&path, &raw, |line| duos_save_key(line.opponent, line.n))
                .expect("lines parse");
        assert!(!torn);
        assert!(!map.contains_key(&duos_save_key(DuosOpponent::Random, 2)));
        // A counting play fn stands in for the live games: only the missing two play.
        let mut plays = 0usize;
        let mut play = |opponent: DuosOpponent, n: usize| {
            plays += 1;
            save_line(opponent, n, true)
        };
        let target = plan_missing(
            |deal| {
                DuosOpponent::ALL
                    .iter()
                    .all(|opponent| map.contains_key(&duos_save_key(*opponent, deal as usize)))
            },
            |upto| {
                let mut games = Vec::new();
                for deal in 1..=upto {
                    for opponent in DuosOpponent::ALL {
                        if let Some(line) = map.get(&duos_save_key(opponent, deal as usize)) {
                            games.push(line.game.clone());
                        }
                    }
                }
                decided_of_duos(&games)
            },
            false,
            2,
            2,
        )
        .expect("a cut file is unfinished");
        assert_eq!(target, 2);
        let mut missing = Vec::new();
        for n in 1..=target as usize {
            for opponent in DuosOpponent::ALL {
                if !map.contains_key(&duos_save_key(opponent, n)) {
                    missing.push((opponent, n));
                }
            }
        }
        assert_eq!(missing.len(), 2);
        for (opponent, n) in missing {
            let line = play(opponent, n);
            map.insert(duos_save_key(opponent, n), line);
        }
        assert_eq!(plays, 2);
        let decided = decided_of_duos(&map.values().map(|line| line.game.clone()).collect::<Vec<_>>());
        assert_eq!(decided, decided_full);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn duos_save_refuses_changed_games_or_extend() {
        let lines = vec![
            save_line(DuosOpponent::Random, 1, true),
            save_line(DuosOpponent::Greedy, 1, true),
        ];
        let path = save_file(&lines, 2, false);
        let (saved, _) = split_save(&path).expect("save parses");
        // A rerun with different `--games` is refused before any game plays.
        let changed = duos_header(4, false);
        assert!(check_header(&saved, &changed, &path).is_err());
        // A rerun with a different `--extend` is refused too.
        let extended = duos_header(2, true);
        assert!(check_header(&saved, &extended, &path).is_err());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn duos_save_finished_replays_reports_without_playing() {
        // A finished save: both matchups' games present, no extend, so the plan is done.
        let lines: Vec<DuosSaveLine> = [DuosOpponent::Random, DuosOpponent::Greedy]
            .iter()
            .flat_map(|opponent| (1..=2).map(move |n| save_line(*opponent, n, true)))
            .collect();
        let path = save_file(&lines, 2, false);
        let (header, raw) = split_save(&path).expect("save parses");
        check_header(&header, &duos_header(2, false), &path).expect("header matches");
        let (map, _) =
            parse_save_lines::<DuosSaveLine>(&path, &raw, |line| duos_save_key(line.opponent, line.n))
                .expect("lines parse");
        let target = plan_missing(
            |deal| {
                DuosOpponent::ALL
                    .iter()
                    .all(|opponent| map.contains_key(&duos_save_key(*opponent, deal as usize)))
            },
            |_| 4,
            false,
            2,
            2,
        );
        assert_eq!(target, None, "a finished save plays nothing");
        // Reprinting the stored lines recomputes the same reports: all won on both sides.
        for opponent in DuosOpponent::ALL {
            let plain: Vec<DuosGateGame> = map
                .values()
                .filter(|line| line.opponent == opponent)
                .map(|line| line.game.clone())
                .collect();
            assert_eq!(plain.len(), 2);
            assert!(verdict(&duos_gate_report(opponent, &plain), &plain).is_ok());
        }
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn duos_extend_stops_at_decided_floor_or_cap() {
        // Fabricated outcomes, no live games: the stop rule never looks at which way they went.
        assert!(duos_screen_done(SCREEN_MIN_DECIDED, 400));
        assert!(!duos_screen_done(SCREEN_MIN_DECIDED - 1, 400));
        assert!(duos_screen_done(0, SCREEN_MAX_GAMES));
        assert!(!duos_screen_done(0, SCREEN_MAX_GAMES - 2));
        // All draws: never decided, so extend runs to the cap.
        let draws: Vec<DuosGateGame> = (1..=4)
            .map(|n| DuosGateGame {
                drawn: true,
                reason: Some("turnCap".to_string()),
                ..game(n, false)
            })
            .collect();
        assert_eq!(decided_of_duos(&draws), 0);
        // Unfinished games (no reason) decide nothing either.
        let unfinished: Vec<DuosGateGame> = (1..=2)
            .map(|n| DuosGateGame {
                reason: None,
                ..game(n, false)
            })
            .collect();
        assert_eq!(decided_of_duos(&unfinished), 0);
    }
}
