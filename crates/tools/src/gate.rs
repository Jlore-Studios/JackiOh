//! `cargo jackioh gate [--full] [--shard k/K] [--out dir]` and `cargo jackioh gate merge [dir]`: the
//! AI's quality gates (https://github.com/Jlore-Studios/JackiOh/blob/636d34b9a749d069264b438f761b82c9238e2bd7/docs/polish/3-ai.md B28–B31, B42, SPEC §9.9; SURFACE §12). `jackioh_ai::gate`
//! plays and measures the games; this file turns a run into a pass or a fail.
//!
//! Two matchups, the subject alternating seats: `ai-vs-greedy` (B29, the Easy AI against the one-ply
//! greedy baseline) must win `gateNeeded(matchup, n)` of n games, a draw counting for nothing;
//! `hard-vs-easy` (R180, Hard's handicap against Easy) plays `AI_GATE.clean_seeds` games and counts no win
//! (R10153000). Every game must be clean (B31): nothing rejected, thrown or fallen back, a
//! log that folds to the live hash, and no panic caught in an AI's search (#1429), in the browser a
//! trap. The perf gate (B42, #1240) then times decisions. A game is a pure function of matchup and
//! number, so parallel runs match a sequential one; a failed gate returns `Err` naming every problem
//! (exit 1). `gate --duos` plays the Duos gate (#936 B32, #1760; `duos_gate.rs`). Each matchup also prints
//! its games' triage lines (`gate_timing.rs`, R7024000): flagged decision rows and the slowest decision.

use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::{Context, Result, anyhow, bail};
use clap::Subcommand;
use indexmap::{IndexMap, IndexSet};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::gate_timing::{GameLine, TimedGateGame, flagged_text, matchup_line, play_timed_game};
use jackioh_ai::{
    AI_BUDGET, AI_EVAL, AI_GATE, AI_GATE_BUDGET, AI_TUNING_SERIES, AiDeckOptions, AiOptions, GREEDY_EVAL,
    GateGame, GateReport, MatchConfig, MatchHooks, Matchup, Prices, SHADOW_BAN, SearchBudget, SeatController,
    binomial_tail, build_ai_deck, candidate_actions, decide, game_config, gate_needed, gate_needed_with_rate,
    gate_shard_games, greedy_action, play_match, subject_seat_of,
};
/// Issue #1113: only the `cargo test` smokes play the seeded fixtures, so they exist in test builds.
#[cfg(test)]
use jackioh_ai::{FIXTURE_BANNED_IDS, fixture_game_config, fixture_gated_sets};
use jackioh_engine::config::{AI_DIFFICULTY, HUMAN_HANDICAP};
use jackioh_engine::rng::Rng;
use jackioh_engine::testkit::preview_every_set;
use jackioh_engine::{
    ActionBody, GameOverReason, GameState, Handicap, PerPlayer, PlayerId, Winner, opponent_of,
};

/// `cargo jackioh gate …` (SURFACE §12).
#[derive(clap::Args, Debug)]
pub struct Args {
    #[command(subcommand)]
    pub command: Option<GateCommand>,
    /// Play AI_GATE.fullSeeds of ai-vs-greedy and AI_GATE.perfFullGames perf games, as `pnpm ai:gate`
    /// did (also `JACKIOH_AI_GATE=full`). Without it, the smoke size.
    #[arg(long)]
    pub full: bool,
    /// Play only shard k of K ("k/K", 1 ≤ k ≤ K) of every gate's games, and write them to `--out`
    /// for `gate merge` (also `JACKIOH_AI_GATE_SHARD`).
    #[arg(long, value_name = "k/K")]
    pub shard: Option<String>,
    /// Where a shard writes its games (also `JACKIOH_AI_GATE_OUT`; default `ai-gate-shards`).
    #[arg(long, value_name = "DIR")]
    pub out: Option<PathBuf>,
    /// Play the Duos gate instead (#936 B32, `duos_gate.rs`): the Easy AI team against a
    /// random-policy team and against a greedy team (#1760); prints both reports and fails under
    /// either's floor (DUOS_GATE_WIN_FLOOR, DUOS_GATE_GREEDY_WIN_FLOOR), on any refused action, AI
    /// action off a fallback path, panic caught in a search, pool-loss or pass count, replay error or
    /// thrown error, or past DUOS_GATE_MAX_DECISION_MS (R6833000).
    #[arg(long, conflicts_with_all = ["full", "shard", "out", "measure"])]
    pub duos: bool,
    /// Measure the AI's win rate against greedy on tuning deals (AI_TUNING_SERIES).
    #[arg(long, conflicts_with_all = ["full", "shard", "out", "duos"])]
    pub measure: bool,
    /// With `--measure`, the matchup to play: ai-vs-greedy, the one whose wins count (R10153000).
    #[arg(long, requires = "measure", value_parser = parse_counted_matchup)]
    pub matchup: Option<Matchup>,
    /// The games to play per matchup (defaults: DUOS_GATE_GAMES_SMOKE for duos, 300 for measure). Alone,
    /// it plays games 1 to N of each 1v1 matchup, writing their game, slowest and report lines, the
    /// matchup headers to stderr and no perf gate (`analysis/fixtures/1v1-gate-small.jsonl`'s recipe);
    /// it is refused with `--full`, `JACKIOH_AI_GATE=full`, a shard, `--out` and `merge`, and N is at least 1.
    #[arg(long, value_name = "N", conflicts_with_all = ["full", "shard", "out"])]
    pub games: Option<usize>,
    /// R4607000: the Duos screen's save file: each finished game appended as one JSON line as soon as
    /// it is done, and a rerun with the same flags plays only the games still missing. Needs `--duos`;
    /// refused on the 1v1 path before anything plays.
    #[arg(long, value_name = "PATH", requires = "duos")]
    pub save: Option<PathBuf>,
    /// R4319000: the Duos screen's extend flag, decided in advance: batches on in 100-game batches per
    /// matchup to `SCREEN_MIN_DECIDED` decided games or `SCREEN_MAX_GAMES` pooled games, reading the
    /// edge only at the end. Needs `--duos`; refused on the 1v1 path before anything plays.
    #[arg(long, requires = "duos")]
    pub extend: bool,
}

/// `gate`'s one subcommand.
#[derive(Subcommand, Debug)]
pub enum GateCommand {
    /// The full gates' verdict when CI has played them in shards (`gate-merge.ts`).
    Merge {
        /// The directory the shards wrote their files to.
        #[arg(default_value = DEFAULT_SHARD_DIR)]
        dir: PathBuf,
    },
}

/// Where a shard writes its games, and where `gate merge` reads them, unless told otherwise.
const DEFAULT_SHARD_DIR: &str = "ai-gate-shards";

/// Default games per matchup for `gate --measure` (#4513).
const DEFAULT_MEASURE_GAMES: usize = 300;

const MATCHUP_NAMES: [&str; 3] = ["ai-vs-random", "ai-vs-greedy", "hard-vs-easy"];

/// The games of n 1..=GAME_CONFIG_PROBES whose seating every gate's first check reads.
const GAME_CONFIG_PROBES: i32 = 3;

/// B29: the games whose decks the shadow-ban check deals.
const SHADOW_BAN_PROBES: i32 = 40;

/// B29: the greedy-against-greedy game the frozen-weights check plays, and its action limit.
const GREEDY_PROBE_GAME: i32 = 2;
const GREEDY_PROBE_ACTIONS: usize = 120;
/// B29: greedy has to have acted in its main phase more often than this for the check to mean anything.
const GREEDY_PROBE_MIN_STATES: usize = 3;

const CLOSE_TO_12: f64 = 0.5e-12;
const CLOSE_TO_10: f64 = 0.5e-10;

pub(crate) const MS_PER_SECOND: f64 = 1000.0;

// Matchups, seats and the gate's numbers

pub(crate) fn matchup_name(matchup: Matchup) -> String {
    matchup.as_str().to_string()
}

pub(crate) fn parse_matchup(text: &str) -> Result<Matchup> {
    serde_json::from_value(Value::String(text.to_string())).map_err(|_| {
        anyhow!(
            "unknown matchup {text:?}: expected one of {}",
            MATCHUP_NAMES.join(", ")
        )
    })
}

/// `gate --measure --matchup`'s parser: only a matchup whose wins count has a rate to measure (R10153000).
fn parse_counted_matchup(text: &str) -> Result<Matchup> {
    let matchup = parse_matchup(text)?;
    if gate_needed(matchup, 1).is_none() {
        bail!("{text} counts no wins, so it has no rate to measure (R10153000)");
    }
    Ok(matchup)
}

/// The matchups the gate plays (R10153000).
pub(crate) fn matchups() -> Vec<Matchup> {
    Matchup::GATES.to_vec()
}

/// A serialized string union's literal; any other value as its JSON text.
pub(crate) fn literal<T: Serialize>(value: &T) -> String {
    match serde_json::to_value(value) {
        Ok(Value::String(text)) => text,
        Ok(other) => other.to_string(),
        Err(error) => format!("<{error}>"),
    }
}

/// A full run's games: a matchup that counts no wins plays `clean_seeds` in either run (R10153000).
fn full_seeds(matchup: Matchup) -> i32 {
    match gate_needed(matchup, 1) {
        Some(_) => AI_GATE.full_seeds,
        None => AI_GATE.clean_seeds,
    }
}

fn smoke_seeds(matchup: Matchup) -> i32 {
    match gate_needed(matchup, 1) {
        Some(_) => AI_GATE.smoke_seeds,
        None => AI_GATE.clean_seeds,
    }
}

fn gate_seed(matchup: Matchup, n: i32) -> String {
    format!("{}:{}:{n}", AI_GATE.seed_series, matchup_name(matchup))
}

fn deck_of(config: &MatchConfig, seat: PlayerId) -> &Vec<String> {
    match seat {
        PlayerId::P1 => &config.decks.0,
        PlayerId::P2 => &config.decks.1,
    }
}

fn handicap_of(config: &MatchConfig, seat: PlayerId) -> Handicap {
    config
        .handicaps
        .as_ref()
        .and_then(|handicaps| handicaps.get(seat))
        .copied()
        .unwrap_or(HUMAN_HANDICAP)
}

/// Every seat's deck rule (R186 included): `build_ai_deck` seeded by `{seed}:deck:{seat}`.
fn gate_deck(seed: &str, seat: PlayerId, handicap: &Handicap) -> Vec<String> {
    let mut rng = Rng::new(&format!("{seed}:deck:{seat}"), 0);
    build_ai_deck(
        &mut rng,
        handicap.deck_size,
        &AiDeckOptions {
            mana_cap: Some(handicap.mana_cap),
            ..AiDeckOptions::default()
        },
    )
}

/// Issue #1113: the fixture games' deck rule: `gate_deck` from the frozen fixture pool
/// (`FIXTURE_BANNED_IDS`), so a shadow-ban change re-deals none.
#[cfg(test)]
fn fixture_gate_deck(seed: &str, seat: PlayerId, handicap: &Handicap) -> Vec<String> {
    let mut rng = Rng::new(&format!("{seed}:deck:{seat}"), 0);
    build_ai_deck(
        &mut rng,
        handicap.deck_size,
        &AiDeckOptions {
            mana_cap: Some(handicap.mana_cap),
            banned: Some(FIXTURE_BANNED_IDS.iter().map(|id| id.to_string()).collect()),
            gated_sets: Some(fixture_gated_sets()),
            ..AiDeckOptions::default()
        },
    )
}

/// `Err` naming the label and both sides when they differ.
fn expect_eq<T: PartialEq + std::fmt::Debug>(actual: T, expected: T, label: &str) -> Result<()> {
    if actual == expected {
        Ok(())
    } else {
        Err(anyhow!("{label}: expected {expected:?}, got {actual:?}"))
    }
}

fn expect_that(holds: bool, label: impl FnOnce() -> String) -> Result<()> {
    if holds { Ok(()) } else { Err(anyhow!(label())) }
}

fn result_json(result: &Option<jackioh_engine::GameResult>) -> String {
    serde_json::to_string(result).unwrap_or_else(|error| format!("<{error}>"))
}

/// A draw at the turn cap: reported beside the wins, and counts for nothing.
fn is_turn_cap_draw(result: &Option<jackioh_engine::GameResult>) -> bool {
    matches!(result, Some(r) if r.winner == Winner::Draw && r.reason == GameOverReason::TurnCap)
}

// Shards: CI plays the full gates in shards (.github/workflows/ci.yml). A win-rate threshold belongs to
// the whole run, so a shard writes its games out and `gate merge` judges them together. A shard keeps the
// whole run's allowance, not a share: one game can take minutes, and the job's timeout bounds it.

/// One shard of a gate run: shard `index` of `count`, both 1-based.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct GateShard {
    pub(crate) index: i32,
    pub(crate) count: i32,
}

/// The shard this process plays, from `--shard` or `JACKIOH_AI_GATE_SHARD` ("k/K", 1 ≤ k ≤ K), or none.
pub(crate) fn gate_shard(raw: Option<&str>) -> Result<Option<GateShard>> {
    let Some(raw) = raw else { return Ok(None) };
    if raw.trim().is_empty() {
        return Ok(None);
    }
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    let parsed = raw.trim().split_once('/').and_then(|(index, count)| {
        if digits(index) && digits(count) {
            Some((index.parse::<i32>().ok()?, count.parse::<i32>().ok()?))
        } else {
            None
        }
    });
    match parsed {
        Some((index, count)) if index >= 1 && count >= 1 && index <= count => {
            Ok(Some(GateShard { index, count }))
        }
        _ => bail!(
            "--shard (or JACKIOH_AI_GATE_SHARD) must be \"k/K\" with 1 ≤ k ≤ K, not {}",
            serde_json::to_string(raw).unwrap_or_default()
        ),
    }
}

/// The game numbers (1-based) this process plays out of a run of `total`.
pub(crate) fn games_to_play(total: i32, shard: Option<GateShard>) -> Vec<i32> {
    let numbers = match shard {
        None => gate_shard_games(total, 1, 1),
        Some(shard) => gate_shard_games(total, shard.index, shard.count),
    };
    numbers.into_iter().collect()
}

/// One shard's games, as `gate merge` reads them.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
struct ShardFile {
    matchup: String,
    total: i32,
    shard: String,
    games: Vec<ShardGame>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
struct ShardGame {
    n: i32,
    seed: String,
    subject_seat: String,
    won: bool,
    turn_cap_draw: bool,
    result: Value,
}

/// Writes a shard's games to `dir` and answers the file's path.
fn write_shard(
    run: &GateReport,
    total: i32,
    shard: GateShard,
    played: &[i32],
    dir: &Path,
) -> Result<PathBuf> {
    std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    let file = ShardFile {
        matchup: matchup_name(run.matchup),
        total,
        shard: format!("{}/{}", shard.index, shard.count),
        games: run
            .games
            .iter()
            .enumerate()
            .map(|(at, game)| ShardGame {
                n: played.get(at).copied().unwrap_or(0),
                seed: game.seed.clone(),
                subject_seat: game.subject_seat.to_string(),
                won: game.won,
                turn_cap_draw: is_turn_cap_draw(&game.record.result),
                result: serde_json::to_value(game.record.result).unwrap_or(Value::Null),
            })
            .collect(),
    };
    let path = dir.join(format!(
        "{}-{}-of-{}.json",
        matchup_name(run.matchup),
        shard.index,
        shard.count
    ));
    std::fs::write(&path, format!("{}\n", serde_json::to_string_pretty(&file)?))
        .with_context(|| format!("writing {}", path.display()))?;
    Ok(path)
}

// gate merge: reads every shard's files in `dir` (default `ai-gate-shards/`) and holds each matchup to
// what one unsharded `gate --full` would: every game 1..fullSeeds played once, `gateNeeded` won if it
// counts wins. A file of a matchup the gate no longer plays is not read. The
// shards already checked B31 and timed every perf decision (B42). A failure names the first problem.

/// Every `.json` file under `dir`, recursively, in a stable (sorted) order.
pub(crate) fn json_files(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .with_context(|| format!("reading {}", dir.display()))?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<std::io::Result<_>>()?;
    entries.sort();
    for path in entries {
        if path.is_dir() {
            found.extend(json_files(&path)?);
        } else if path.to_string_lossy().ends_with(".json") {
            found.push(path);
        }
    }
    Ok(found)
}

/// `scripts/failures.py`'s `GATE_WINS` parses this line (`findings.py` keys on it): change a fixed word there too.
/// It must not match a matchup that counts no wins, which would file a missed count (R10153000).
fn report_line(name: &str, wins: usize, draws: usize, total: i32, needed: Option<i32>) -> String {
    match needed {
        Some(needed) => {
            format!("[gate {name}] {wins} wins and {draws} turn-cap draws of {total}; {needed} wins needed")
        }
        None => format!("[gate {name}] {total} games, held to clean play alone; no win counts"),
    }
}

fn merge(dir: &Path) -> Result<()> {
    let files = json_files(dir)?
        .iter()
        .map(|path| {
            let text =
                std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
            serde_json::from_str::<ShardFile>(&text).with_context(|| format!("parsing {}", path.display()))
        })
        .collect::<Result<Vec<_>>>()?;

    let mut problems: Vec<String> = Vec::new();
    for matchup in matchups() {
        let name = matchup_name(matchup);
        let total = full_seeds(matchup);
        let needed = gate_needed(matchup, total);
        let mut games: Vec<&ShardGame> = Vec::new();
        for file in files.iter().filter(|file| file.matchup == name) {
            if file.total != total {
                bail!(
                    "{name}: shard {} played a run of {}, not {total}",
                    file.shard,
                    file.total
                );
            }
            games.extend(file.games.iter());
        }

        let mut seen: IndexMap<i32, i32> = IndexMap::new();
        for game in &games {
            *seen.entry(game.n).or_insert(0) += 1;
        }
        let mut missing: Vec<i32> = Vec::new();
        let mut doubled: Vec<i32> = Vec::new();
        for n in 1..=total {
            let count = seen.get(&n).copied().unwrap_or(0);
            if count == 0 {
                missing.push(n);
            }
            if count > 1 {
                doubled.push(n);
            }
        }
        let strays: Vec<i32> = seen
            .keys()
            .copied()
            .filter(|n| !(*n >= 1 && *n <= total))
            .collect();

        let wins = games.iter().filter(|game| game.won).count();
        let draws = games.iter().filter(|game| game.turn_cap_draw).count();
        println!("{}", report_line(&name, wins, draws, total, needed));

        let list = |numbers: &[i32]| numbers.iter().map(i32::to_string).collect::<Vec<_>>().join(", ");
        if !missing.is_empty() || !doubled.is_empty() || !strays.is_empty() {
            problems.push(format!(
                "{name}: games missing [{}], played twice [{}], out of range [{}]; every shard must upload its file",
                list(&missing),
                list(&doubled),
                list(&strays)
            ));
        } else if let Some(needed) = needed.filter(|needed| (wins as i32) < *needed) {
            let mut lost: Vec<&&ShardGame> = games.iter().filter(|game| !game.won).collect();
            lost.sort_by_key(|game| game.n);
            let lost = lost
                .iter()
                .map(|game| format!("{} ({}, {})", game.seed, game.subject_seat, game.result))
                .collect::<Vec<_>>()
                .join(", ");
            problems.push(format!("{name}: {wins} wins, {needed} needed; not won: {lost}"));
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(anyhow!(problems.join("\n")))
    }
}

/// A run of games with its subject's decision timing (R7024000).
struct TimedRun {
    report: GateReport,
    timed: Vec<TimedGateGame>,
}

/// Plays the listed games of a matchup (1-based), each folded with its handicaps to fill
/// replayHash/replayErrors; one rayon task per game, collected in the listed order.
fn play_gate(matchup: Matchup, played: &[i32]) -> TimedRun {
    play_gate_with(matchup, played, AI_GATE.seed_series, game_config)
}

fn play_measure_matchup(matchup: Matchup, played: &[i32]) -> GateReport {
    play_gate_with(matchup, played, AI_TUNING_SERIES, game_config).report
}

/// Issue #1113: `play_gate` on the seeded fixtures' games (`fixture_game_config`).
#[cfg(test)]
fn play_fixture_gate(matchup: Matchup, played: &[i32]) -> TimedRun {
    play_gate_with(matchup, played, AI_GATE.seed_series, fixture_game_config)
}

/// The games `config_for` deals at AI_GATE_BUDGET, each timed around the subject's decisions
/// (`gate_timing.rs`, R7024000): a timed game is played exactly as an untimed one.
fn play_gate_with(
    matchup: Matchup,
    played: &[i32],
    series: &str,
    config_for: fn(Matchup, i32, SearchBudget, &str) -> MatchConfig,
) -> TimedRun {
    let timed: Vec<TimedGateGame> = played
        .par_iter()
        .map(|&n| play_timed_game(config_for(matchup, n, AI_GATE_BUDGET, series), subject_seat_of(n)))
        .collect();
    timed_run(matchup, timed)
}

/// A matchup's report on its timed games, in the order played.
fn timed_run(matchup: Matchup, timed: Vec<TimedGateGame>) -> TimedRun {
    let games: Vec<GateGame> = timed.iter().map(|timed| timed.game.clone()).collect();
    let wins = games.iter().filter(|game| game.won).count() as i32;
    let turn_cap_draws = games
        .iter()
        .filter(|game| is_turn_cap_draw(&game.record.result))
        .count() as i32;
    let rate = if games.is_empty() {
        0.0
    } else {
        f64::from(wins) / games.len() as f64
    };
    TimedRun {
        report: GateReport {
            matchup,
            games,
            wins,
            turn_cap_draws,
            rate,
        },
        timed,
    }
}

/// The seeds the subject did not win, each with its seat and result.
fn losing_seeds(run: &GateReport) -> String {
    run.games
        .iter()
        .filter(|game| !game.won)
        .map(|game| {
            format!(
                "{} ({}, {})",
                game.seed,
                game.subject_seat,
                result_json(&game.record.result)
            )
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// B28/B29/R180 B30: `gameConfig` seats the subject and its opponent as the matchup says, alternating
/// seats, on the specified handicaps and decks. Hard-vs-easy runs the same AI and budget on both.
fn check_game_config(matchup: Matchup) -> Result<()> {
    let name = matchup_name(matchup);
    let hard_vs_easy = name == "hard-vs-easy";
    for n in 1..=GAME_CONFIG_PROBES {
        let config = game_config(matchup, n, AI_GATE_BUDGET, AI_GATE.seed_series);
        let seed = gate_seed(matchup, n);
        let subject = subject_seat_of(n);
        let other = opponent_of(subject);
        let subject_handicap = if hard_vs_easy {
            AI_DIFFICULTY.hard
        } else {
            AI_DIFFICULTY.easy
        };
        let easy = AI_DIFFICULTY.easy;
        let label = format!("{name} game {n}");

        expect_eq(config.seed.as_str(), seed.as_str(), &format!("{label}: seed"))?;
        expect_eq(
            &config.controllers[subject],
            &SeatController::Ai {
                budget: Some(AI_GATE_BUDGET),
                skill: None,
            },
            &format!("{label}: the subject's controller"),
        )?;
        let opponent = match name.as_str() {
            "ai-vs-random" => SeatController::Random,
            "ai-vs-greedy" => SeatController::Greedy,
            _ => SeatController::Ai {
                budget: Some(AI_GATE_BUDGET),
                skill: None,
            },
        };
        expect_eq(
            &config.controllers[other],
            &opponent,
            &format!("{label}: the opponent's controller"),
        )?;
        expect_eq(
            handicap_of(&config, subject),
            subject_handicap,
            &format!("{label}: the subject's handicap"),
        )?;
        expect_eq(
            handicap_of(&config, other),
            easy,
            &format!("{label}: the opponent's handicap"),
        )?;

        if hard_vs_easy {
            expect_eq(
                deck_of(&config, subject).len(),
                subject_handicap.deck_size as usize,
                &format!("{label}: the Hard deck's size"),
            )?;
            expect_eq(
                deck_of(&config, other).len(),
                easy.deck_size as usize,
                &format!("{label}: the Easy deck's size"),
            )?;
        }
        expect_eq(
            deck_of(&config, subject),
            &gate_deck(&seed, subject, &subject_handicap),
            &format!("{label}: the subject's deck"),
        )?;
        expect_eq(
            deck_of(&config, other),
            &gate_deck(&seed, other, &easy),
            &format!("{label}: the opponent's deck"),
        )?;
    }
    Ok(())
}

/// Issue #1113, R5678004: `fixture_game_config` seats the subject and its opponent as the matchup says,
/// every deck from the frozen fixture pool (`FIXTURE_BANNED_IDS`, `FIXTURE_SETS`).
#[cfg(test)]
fn check_fixture_game_config(matchup: Matchup) -> Result<()> {
    let name = matchup_name(matchup);
    let hard_vs_easy = name == "hard-vs-easy";
    for n in 1..=GAME_CONFIG_PROBES {
        let config = fixture_game_config(matchup, n, AI_GATE_BUDGET, AI_GATE.seed_series);
        let seed = gate_seed(matchup, n);
        let subject = subject_seat_of(n);
        let other = opponent_of(subject);
        let subject_handicap = if hard_vs_easy {
            AI_DIFFICULTY.hard
        } else {
            AI_DIFFICULTY.easy
        };
        let easy = AI_DIFFICULTY.easy;
        let label = format!("{name} fixture game {n}");

        expect_eq(config.seed.as_str(), seed.as_str(), &format!("{label}: seed"))?;
        expect_eq(
            deck_of(&config, subject),
            &fixture_gate_deck(&seed, subject, &subject_handicap),
            &format!("{label}: the subject's deck"),
        )?;
        expect_eq(
            deck_of(&config, other),
            &fixture_gate_deck(&seed, other, &easy),
            &format!("{label}: the opponent's deck"),
        )?;
    }
    Ok(())
}

/// `binomialTail` is P(X >= k) for X ~ Binomial(n, p).
fn check_binomial_tail() -> Result<()> {
    let close = |actual: f64, expected: f64, label: &str| {
        expect_that((actual - expected).abs() < CLOSE_TO_12, || {
            format!("binomialTail{label}: expected {expected} within 1e-12, got {actual}")
        })
    };
    close(binomial_tail(2, 0.5, 0), 1.0, "(2, 0.5, 0)")?;
    close(binomial_tail(2, 0.5, 1), 0.75, "(2, 0.5, 1)")?;
    close(binomial_tail(2, 0.5, 2), 0.25, "(2, 0.5, 2)")?;
    close(binomial_tail(3, 0.2, 3), 0.008, "(3, 0.2, 3)")?;
    expect_eq(binomial_tail(20, 0.68, 21), 0.0, "binomialTail(20, 0.68, 21)")?;
    close(binomial_tail(20, 1.0, 20), 1.0, "(20, 1, 20)")?;
    expect_eq(binomial_tail(20, 0.0, 1), 0.0, "binomialTail(20, 0, 1)")?;
    Ok(())
}

/// B29: the gate needs the most wins an AI at the lowest rate its measurement supports reaches in
/// 1 - falseAlarm of runs of that size (SPEC §9.9, R8719000).
fn check_gate_rule() -> Result<()> {
    let matchup = Matchup::AiVsGreedy;
    let rate = AI_GATE.measured.floor_rate();
    let false_alarm = AI_GATE.false_alarm;
    for games in [smoke_seeds(matchup), full_seeds(matchup)] {
        let needed = gate_needed(matchup, games).context("ai-vs-greedy counts no wins")?;
        let label = format!("{}, {games} games: {needed}", matchup_name(matchup));
        expect_that(binomial_tail(games, rate, needed) >= 1.0 - false_alarm, || {
            format!("{label}: an AI as strong as measured fails more often than falseAlarm")
        })?;
        let tighter = binomial_tail(games, rate, needed + 1) < 1.0 - false_alarm;
        expect_that(tighter, || format!("{label}: one more win would still pass"))?;
    }
    Ok(())
}

/// B29: the gate plays its own frozen seed series, never tuning's, and deals both seats by one deck rule.
fn check_series(matchup: Matchup) -> Result<()> {
    expect_eq(AI_GATE.seed_series, "gate:v3", "AI_GATE.seedSeries")?;
    expect_that(AI_TUNING_SERIES != AI_GATE.seed_series, || {
        "AI_TUNING_SERIES is the gate's own series".to_string()
    })?;
    expect_eq(
        game_config(matchup, 1, AI_GATE_BUDGET, AI_GATE.seed_series).seed,
        gate_seed(matchup, 1),
        "game 1's seed",
    )?;
    expect_eq(
        game_config(matchup, 1, AI_GATE_BUDGET, AI_TUNING_SERIES).seed,
        format!("{AI_TUNING_SERIES}:{}:1", matchup_name(matchup)),
        "game 1's seed in the tuning series",
    )?;
    // Neither side is dealt a card the AI's shadow ban keeps out of the other (R186).
    let banned: IndexSet<&str> = SHADOW_BAN.iter().map(|(id, _)| *id).collect();
    for n in 1..=SHADOW_BAN_PROBES {
        let config = game_config(matchup, n, AI_GATE_BUDGET, AI_GATE.seed_series);
        for deck in [&config.decks.0, &config.decks.1] {
            for id in deck {
                expect_that(!banned.contains(id.as_str()), || format!("game {n}: {id}"))?;
            }
        }
    }
    Ok(())
}

/// B29: the greedy baseline keeps its own frozen weights, so tuning the AI's never moves it. That greedy
/// reads GREEDY_EVAL alone is a fact of `baselines.rs`'s source; a run proves the two tables differ,
/// greedy acts in its main phase, and each decision is a function of its state and rng.
fn check_greedy_frozen(matchup: Matchup) -> Result<()> {
    expect_that(GREEDY_EVAL != AI_EVAL, || "GREEDY_EVAL is AI_EVAL".to_string())?;
    let config = game_config(matchup, GREEDY_PROBE_GAME, AI_GATE_BUDGET, AI_GATE.seed_series);
    let greedy_seat = PlayerId::P1;
    expect_eq(
        &config.controllers[greedy_seat],
        &SeatController::Greedy,
        "game 2's p1 controller",
    )?;
    let mut states: Vec<GameState> = Vec::new();
    {
        let mut hooks = MatchHooks {
            after_action: Some(Box::new(
                |before: &GameState, _after: &GameState, seat: PlayerId, _action: &ActionBody| {
                    if seat == greedy_seat && before.pending.is_none() {
                        states.push(before.clone());
                    }
                },
            )),
            ..MatchHooks::default()
        };
        let both_greedy = MatchConfig {
            controllers: PerPlayer {
                p1: SeatController::Greedy,
                p2: SeatController::Greedy,
            },
            max_actions: Some(GREEDY_PROBE_ACTIONS),
            ..config
        };
        play_match(&both_greedy, &mut hooks);
    }
    expect_that(states.len() > GREEDY_PROBE_MIN_STATES, || {
        format!("greedy acted in its main phase only {} time(s)", states.len())
    })?;
    let decisions = || -> Vec<Option<ActionBody>> {
        states
            .iter()
            .enumerate()
            .map(|(i, state)| {
                greedy_action(state, greedy_seat, &mut Rng::new(&format!("greedy-probe:{i}"), 0))
            })
            .collect()
    };
    let before = decisions();
    expect_eq(decisions(), before, "greedy's decisions asked twice")?;
    Ok(())
}

/// The win-count check's first half: one game per number played, each with its seed and subject seat,
/// and `won` is exactly "the result names the subject".
fn check_report_series(run: &GateReport, played: &[i32], series: &str) -> Result<()> {
    let name = matchup_name(run.matchup);
    expect_eq(run.games.len(), played.len(), &format!("{name}: games played"))?;
    for (at, game) in run.games.iter().enumerate() {
        let n = played.get(at).copied().unwrap_or(0);
        let expected_seed = format!("{series}:{name}:{n}");
        expect_eq(
            game.seed.as_str(),
            expected_seed.as_str(),
            &format!("{name} game {n}: seed"),
        )?;
        expect_eq(
            game.subject_seat,
            subject_seat_of(n),
            &format!("{name} game {n}: subject seat"),
        )?;
        let subject_won = game
            .record
            .result
            .as_ref()
            .is_some_and(|result| result.winner == Winner::from(game.subject_seat));
        expect_eq(game.won, subject_won, &format!("{name} game {n}: won"))?;
    }
    // Only wins count: a turn-cap draw is reported beside them and is a game the AI did not close.
    let wins = run.games.iter().filter(|game| game.won).count() as i32;
    expect_eq(run.wins, wins, &format!("{name}: wins"))?;
    let capped = run
        .games
        .iter()
        .filter(|game| is_turn_cap_draw(&game.record.result))
        .count() as i32;
    expect_eq(run.turn_cap_draws, capped, &format!("{name}: turn-cap draws"))?;
    if !played.is_empty() {
        let rate = f64::from(run.wins) / played.len() as f64;
        expect_that((run.rate - rate).abs() < CLOSE_TO_10, || {
            format!("{name}: rate {} is not {rate}", run.rate)
        })?;
    }
    Ok(())
}

fn check_report(run: &GateReport, played: &[i32]) -> Result<()> {
    check_report_series(run, played, AI_GATE.seed_series)
}

/// #1429: the panics the AI's searches caught over a run's games.
fn search_panics(run: &GateReport) -> usize {
    run.games.iter().map(|game| game.record.sim_panics).sum()
}

/// B31: every game is clean: nothing rejected or thrown, no fallback, no panic caught in an AI's search
/// (#1429), a result, and a matching replay.
fn check_clean(run: &GateReport) -> Result<()> {
    for game in &run.games {
        let label = format!("{} ({})", game.seed, game.subject_seat);
        expect_that(game.record.rejected.is_empty(), || {
            format!("{label}: rejected {:?}", game.record.rejected)
        })?;
        expect_that(game.record.thrown.is_empty(), || {
            format!("{label}: thrown {:?}", game.record.thrown)
        })?;
        expect_that(game.record.sim_panics == 0, || {
            let first = game.record.first_sim_panic.as_ref().map_or_else(
                || "no message kept".to_string(),
                |first| format!("the first in {}'s search: {}", first.seat, first.message),
            );
            format!(
                "{label}: {} search panics, {first}{}",
                game.record.sim_panics,
                flagged_text(game)
            )
        })?;
        expect_that(game.record.fallbacks == 0, || {
            format!(
                "{label}: fallbacks: expected 0, got {}{}",
                game.record.fallbacks,
                flagged_text(game)
            )
        })?;
        expect_that(game.record.result.is_some(), || format!("{label}: no result"))?;
        expect_eq(game.replay_errors as i64, 0, &format!("{label}: replay errors"))?;
        expect_eq(
            game.replay_hash.as_str(),
            game.record.hash.as_str(),
            &format!("{label}: replay hash"),
        )?;
    }
    Ok(())
}

/// The checks that read no game, per matchup.
fn config_checks(matchup: Matchup) -> Vec<Result<()>> {
    match matchup_name(matchup).as_str() {
        "ai-vs-greedy" => vec![
            check_game_config(matchup),
            check_binomial_tail(),
            check_gate_rule(),
            check_series(matchup),
            check_greedy_frozen(matchup),
        ],
        _ => vec![check_game_config(matchup)],
    }
}

/// The games a matchup plays: `--games N` if given, else the full size, else the smoke size.
fn matchup_games(matchup: Matchup, full: bool, games: Option<i32>) -> i32 {
    match games {
        Some(games) => games,
        None if full => full_seeds(matchup),
        None => smoke_seeds(matchup),
    }
}

/// One matchup's gate file: its checks, then its run of `games` games (or its shard's share), judged
/// against `gateNeeded` unless sharded or uncounted, and B31 over every game. Answers the problems found.
fn gate_matchup(
    matchup: Matchup,
    full: bool,
    games_flag: Option<i32>,
    shard: Option<GateShard>,
    out: &Path,
) -> Vec<String> {
    let name = matchup_name(matchup);
    let games = matchup_games(matchup, full, games_flag);
    let needed = gate_needed(matchup, games);
    let played = games_to_play(games, shard);
    let shard_label = match shard {
        None => String::new(),
        Some(shard) => format!(", shard {}/{}: {} played", shard.index, shard.count, played.len()),
    };
    let header = format!(
        "gate {name} ({}: {games} games{shard_label})",
        match (full, games_flag) {
            (true, _) => "full",
            (false, None) => "smoke",
            (false, Some(_)) => "games",
        }
    );
    // `--games` writes a fixture to stdout (`load_1v1_gate` reads only JSON and `[gate ` lines).
    if games_flag.is_some() {
        eprintln!("{header}");
    } else {
        println!("{header}");
    }

    let mut problems: Vec<String> = config_checks(matchup)
        .into_iter()
        .filter_map(|check| check.err().map(|error| format!("{name}: {error:#}")))
        .collect();

    let started = Instant::now();
    let TimedRun { report: run, timed } = play_gate(matchup, &played);
    let seconds = started.elapsed().as_secs_f64();
    problems.extend(print_timing(&name, &timed));
    if let Err(error) = check_report(&run, &played) {
        problems.push(format!("{name}: {error:#}"));
    }
    if let Err(error) = check_clean(&run) {
        problems.push(format!("{name}: {error:#}"));
    }

    // A shard's wins are a share of the run's: `gate merge` holds them against NEEDED together.
    // B31 is still checked here.
    if let Some(shard) = shard {
        match write_shard(&run, games, shard, &played, out) {
            Ok(path) => println!(
                "[gate {name}{shard_label}] {} wins, {} turn-cap draws and {} search panics, written to {} \
                 ({seconds:.1}s)",
                run.wins,
                run.turn_cap_draws,
                search_panics(&run),
                path.display()
            ),
            Err(error) => problems.push(format!("{name}: {error:#}")),
        }
        return problems;
    }
    // Written to stdout, so a green gate still shows how it passed.
    println!(
        "{}; {} search panics ({seconds:.1}s)",
        report_line(
            &name,
            run.wins as usize,
            run.turn_cap_draws as usize,
            games,
            needed
        ),
        search_panics(&run)
    );
    if let Some(needed) = needed.filter(|needed| run.wins < *needed) {
        problems.push(format!(
            "{name}: {} wins, {} turn-cap draws, {needed} needed; not won: {}",
            run.wins,
            run.turn_cap_draws,
            losing_seeds(&run)
        ));
    }
    problems
}

/// R7024000: prints each game's and the matchup's triage lines, as the Duos gate does. No verdict reads
/// them; the one problem it answers is a yardstick that could not run.
fn print_timing(name: &str, timed: &[TimedGateGame]) -> Vec<String> {
    for timed in timed {
        println!(
            "[gate {name} game] {}",
            serde_json::to_string(&GameLine::of(timed)).unwrap_or_else(|error| format!("<{error}>"))
        );
    }
    match matchup_line(timed) {
        Ok(line) => {
            println!(
                "[gate {name} slowest] {}",
                serde_json::to_string(&line).unwrap_or_else(|error| format!("<{error}>"))
            );
            Vec::new()
        }
        Err(error) => vec![format!("{name}: re-timing the slowest decision: {error:#}")],
    }
}

// The perf gate (https://github.com/Jlore-Studios/JackiOh/blob/636d34b9a749d069264b438f761b82c9238e2bd7/docs/polish/3-ai.md "Budgets", SPEC §9.9): a decision at the browser's budget stays
// under AI_GATE.maxDecisionMs as the development machine would time it. The node budget is asserted
// exactly; the clock is read against a yardstick (`AI_GATE.calibrationGames` random-policy games,
// scaled by `calibrationRefMs`), since a wall-clock limit failed whenever the machine was busy. The
// shadow-ban sweep times its slow decisions again with this yardstick (R977000, `sweep.rs`'s `still_slow`).

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Timing {
    /// The decision's cost in ms: normalized to the development machine when judged, raw otherwise.
    pub(crate) ms: f64,
    /// The fastest judged run, or the unjudged run, as this machine timed it.
    pub(crate) raw_ms: f64,
    nodes: i64,
    reason: String,
    /// R3498000: the decision's `SearchStats.replied` and `worldsScored`, and whether it fell short
    /// (`Decision::fell_short`). Reported only: the gate's search has no clock, so nothing fails on them.
    replied: usize,
    worlds_scored: usize,
    fell_short: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
struct Timed {
    game: i32,
    turn: i32,
    #[serde(flatten)]
    timing: Timing,
}

/// Every state the AI seat decided in the ai-vs-greedy gate games `played`, played at AI_BUDGET.
fn decision_states(played: &[i32]) -> Result<Vec<(i32, PlayerId, GameState)>> {
    let greedy = parse_matchup("ai-vs-greedy")?;
    let mut states: Vec<(i32, PlayerId, GameState)> = Vec::new();
    for &n in played {
        let seat = subject_seat_of(n);
        let mut hooks = MatchHooks {
            after_action: Some(Box::new(
                |before: &GameState, _after: &GameState, actor: PlayerId, _action: &ActionBody| {
                    if actor == seat {
                        states.push((n, seat, before.clone()));
                    }
                },
            )),
            ..MatchHooks::default()
        };
        play_match(
            &game_config(greedy, n, AI_BUDGET, AI_GATE.seed_series),
            &mut hooks,
        );
    }
    Ok(states)
}

/// The timing's `Rng` stream and the printed `rngSeed`, one source.
fn perf_stream(game: i32, turn: i32) -> String {
    format!("perf:{game}:{turn}")
}

/// The decision with the most search nodes; the first met wins a tie.
struct Heaviest {
    nodes: i64,
    game: i32,
    seat: PlayerId,
    state: GameState,
}

fn is_heavier(nodes: i64, best: Option<&Heaviest>) -> bool {
    best.is_none_or(|best| nodes > best.nodes)
}

/// `heaviest` as one line in the pinned fixtures' shape.
fn position_line(heaviest: &Heaviest) -> Result<String> {
    let turn = heaviest.state.turn;
    let line = json!({
        "game": heaviest.game,
        "turn": turn,
        "seat": heaviest.seat,
        "rngSeed": perf_stream(heaviest.game, turn),
        "rngCursor": 0,
        "state": heaviest.state,
    });
    Ok(serde_json::to_string(&line)?)
}

/// The wide boards: p1 (the AI) to act on turn 9, no lethal on the board, hundreds of candidates.
const WIDE_HAND: [&str; 6] = [
    "core-055", "core-024", "core-074", "core-035", "core-031", "core-044",
];
const WIDE_FIELD: [&str; 5] = ["core-020", "core-008", "core-011", "core-045", "core-030"];
const WIDE_ENEMY: [&str; 5] = ["core-019", "core-025", "core-037", "core-032", "core-068"];
const WIDE_TURN: i32 = 9;
const WIDE_HARD_MANA: i32 = 7;
const WIDE_EASY_MANA: i32 = 4;
const WIDE_ENEMY_HEALTH: i32 = 30;
/// Wide enough to be the worst case: 195 candidates at Easy's four crystals, more at Hard's seven (R90,
/// R348).
const WIDE_MIN_CANDIDATES: usize = 190;

pub(crate) fn wide_boards() -> Vec<(&'static str, Value)> {
    let board = |mana: i32| {
        json!({
            "p1": { "hand": WIDE_HAND, "mana": mana, "field": WIDE_FIELD },
            "p2": { "field": WIDE_ENEMY, "health": WIDE_ENEMY_HEALTH },
        })
    };
    vec![
        ("wide-hard", board(WIDE_HARD_MANA)),
        ("wide-easy", board(WIDE_EASY_MANA)),
    ]
}

pub(crate) fn wide_state(name: &str, setup: &Value) -> GameState {
    let mut options = json!({ "seed": format!("perf-{name}"), "active": "p1", "turn": WIDE_TURN });
    if let (Some(into), Some(from)) = (options.as_object_mut(), setup.as_object()) {
        for (key, value) in from {
            into.insert(key.clone(), value.clone());
        }
    }
    jackioh_engine::testkit::scenario(options).state().clone()
}

/// #1240: a pinned position: its name, its fixture, and whether it is decided with every set previewed (R1420).
struct PinnedPosition {
    name: &'static str,
    text: &'static str,
    preview: bool,
}

/// #1240: the pinned positions: decisions found slow, two by the improve screen of
/// 2026-10-16 (`https://github.com/Jlore-Studios/JackiOh/blob/a1482b7ece3b8489c5fafd0835e58f5fa32ed1f3/training/history/improve-cycle-2026-10-16.md`) and one whose search ended the turn
/// into the other side's Cognitive Offloading (#1337), captured as the true state, the deciding seat
/// and its stream (`crates/ai/tests/ai/pinned.rs` says how). R9185000: and the sweep's turn 13 whose hand
/// holds an X-cost card, on which the AI passed; the sweep previews every set, so its timing does too.
const PINNED: [PinnedPosition; 4] = [
    PinnedPosition {
        name: "improve-dev-154",
        text: include_str!("../../ai/tests/fixtures/pinned-improve-dev-154.json"),
        preview: false,
    },
    PinnedPosition {
        name: "improve-dev-200",
        text: include_str!("../../ai/tests/fixtures/pinned-improve-dev-200.json"),
        preview: false,
    },
    PinnedPosition {
        name: "autopilot-draw",
        text: include_str!("../../ai/tests/fixtures/pinned-autopilot-draw.json"),
        preview: false,
    },
    PinnedPosition {
        name: "x-cost-width",
        text: include_str!("../../ai/tests/fixtures/pinned-x-cost-width.json"),
        preview: true,
    },
];

fn pinned_position(text: &str) -> Result<(GameState, PlayerId, Rng)> {
    let fixture: Value = serde_json::from_str(text)?;
    let state: GameState = serde_json::from_value(fixture["state"].clone())?;
    let seat: PlayerId = serde_json::from_value(fixture["seat"].clone())?;
    let seed = fixture["rngSeed"].as_str().context("no rngSeed")?;
    let cursor = fixture["rngCursor"]
        .as_u64()
        .and_then(|cursor| u32::try_from(cursor).ok())
        .context("no rngCursor")?;
    Ok((state, seat, Rng::new(seed, cursor)))
}

/// R5678003: the yardstick's decks, one pair a game, frozen before Stinkyscape++'s gate lifted, so no gate,
/// ban or new set redeals the work `calibration_ref_ms` measures.
const YARDSTICK_DECKS: &str = include_str!("../../ai/tests/fixtures/yardstick-decks.json");

/// Random-policy games on the gate's seeds, dealt `YARDSTICK_DECKS`.
pub(crate) fn yardstick_configs() -> Result<Vec<MatchConfig>> {
    let random = Matchup::AiVsRandom;
    let decks: Vec<(Vec<String>, Vec<String>)> =
        serde_json::from_str(YARDSTICK_DECKS).context("yardstick-decks.json")?;
    Ok((1..=AI_GATE.calibration_games)
        .zip(decks)
        .map(|(n, decks)| MatchConfig {
            decks,
            controllers: PerPlayer {
                p1: SeatController::Random,
                p2: SeatController::Random,
            },
            ..game_config(random, n, AI_BUDGET, AI_GATE.seed_series)
        })
        .collect())
}

/// The yardstick: a fixed piece of engine work, random-policy games played through `reduce`.
pub(crate) fn yardstick_ms() -> Result<f64> {
    // The deal stays inside the timing, where `calibration_ref_ms` was measured with it.
    let started = Instant::now();
    for config in &yardstick_configs()? {
        play_match(config, &mut MatchHooks::default());
    }
    Ok(started.elapsed().as_secs_f64() * MS_PER_SECOND)
}

/// One judged run's decision stats, whatever decided it.
pub(crate) struct JudgedRun {
    pub(crate) nodes: i64,
    pub(crate) reason: String,
    pub(crate) replied: usize,
    pub(crate) worlds_scored: usize,
    pub(crate) fell_short: bool,
}

/// Shared yardstick normalization for `time_decision` and the Duos slowest retime (R6833000):
/// up to `perf_repeats` runs, stopping at the first run under `limit_ms`.
pub(crate) fn time_with_yardstick(limit_ms: f64, mut decide: impl FnMut() -> JudgedRun) -> Result<Timing> {
    let reference = AI_GATE.calibration_ref_ms;
    let mut ratio = f64::INFINITY;
    let mut raw_ms = f64::INFINITY;
    let mut judged = JudgedRun {
        nodes: 0,
        reason: String::new(),
        replied: 0,
        worlds_scored: 0,
        fell_short: false,
    };
    for _ in 0..AI_GATE.perf_repeats {
        let unit = yardstick_ms()?;
        let started = Instant::now();
        judged = decide();
        let ms = started.elapsed().as_secs_f64() * MS_PER_SECOND;
        ratio = ratio.min(ms / unit);
        raw_ms = raw_ms.min(ms);
        if ratio * reference < limit_ms {
            break;
        }
    }
    Ok(Timing {
        ms: ratio * reference,
        raw_ms,
        nodes: judged.nodes,
        reason: judged.reason,
        replied: judged.replied,
        worlds_scored: judged.worlds_scored,
        fell_short: judged.fell_short,
    })
}

/// Up to AI_GATE.perfRepeats runs of one decision at `budget` on a clone of `rng`, each timed right after
/// the yardstick, stopping at the first under `limit_ms`: the smallest ratio, in the development
/// machine's ms, with the node count. The perf gate's (AI_BUDGET, AI_GATE.maxDecisionMs) and the sweep's
/// for a decision its clock found slow (AI_GATE_BUDGET, AI_SWEEP.decisionMs, R977000).
pub(crate) fn time_decision(
    state: &GameState,
    seat: PlayerId,
    rng: &Rng,
    budget: SearchBudget,
    limit_ms: f64,
) -> Result<Timing> {
    time_with_yardstick(limit_ms, || {
        let mut options = AiOptions {
            rng: rng.clone(),
            budget,
            should_stop: None,
            wrap_up: None,
        };
        let decision = decide(state, seat, &mut options);
        JudgedRun {
            nodes: decision
                .as_ref()
                .map_or(0, |decision| decision.stats.nodes as i64),
            reason: decision
                .as_ref()
                .map_or_else(|| "none".to_string(), |decision| literal(&decision.reason)),
            replied: decision.as_ref().map_or(0, |decision| decision.stats.replied),
            worlds_scored: decision
                .as_ref()
                .map_or(0, |decision| decision.stats.worlds_scored),
            fell_short: decision.as_ref().is_some_and(|decision| decision.fell_short()),
        }
    })
}

/// One unjudged decision, with its raw duration reported in both timing fields.
fn time_decision_once(state: &GameState, seat: PlayerId, rng: &Rng, budget: SearchBudget) -> Timing {
    let started = Instant::now();
    let mut options = AiOptions {
        rng: rng.clone(),
        budget,
        should_stop: None,
        wrap_up: None,
    };
    let decision = decide(state, seat, &mut options);
    let raw_ms = started.elapsed().as_secs_f64() * MS_PER_SECOND;
    let nodes = decision
        .as_ref()
        .map_or(0, |decision| decision.stats.nodes as i64);
    let reason = decision
        .as_ref()
        .map_or_else(|| "none".to_string(), |decision| literal(&decision.reason));
    let (replied, worlds_scored, fell_short) = decision.as_ref().map_or((0, 0, false), |decision| {
        (
            decision.stats.replied,
            decision.stats.worlds_scored,
            decision.fell_short(),
        )
    });
    Timing {
        ms: raw_ms,
        raw_ms,
        nodes,
        reason,
        replied,
        worlds_scored,
        fell_short,
    }
}

fn perf_decision(
    state: &GameState,
    seat: PlayerId,
    rng: &Rng,
    budget: SearchBudget,
    limit_ms: f64,
    judge_time: bool,
) -> Result<Timing> {
    if judge_time {
        time_decision(state, seat, rng, budget, limit_ms)
    } else {
        Ok(time_decision_once(state, seat, rng, budget))
    }
}

/// B42: every decision this process times (its perf games and each wide board) stays within the node
/// budget and under AI_GATE.maxDecisionMs, and one on each pinned position (#1240) under
/// AI_GATE.pinnedDecisionMs. `judge_time` false skips yardstick normalization and retries (the unit
/// tests' unoptimized build): it decides once and reports the raw duration unjudged.
fn perf_gate(full: bool, shard: Option<GateShard>, judge_time: bool) -> Vec<String> {
    let games = if full {
        AI_GATE.perf_full_games
    } else {
        AI_GATE.perf_smoke_games
    };
    let played = games_to_play(games, shard);
    let limit = AI_GATE.max_decision_ms;
    let budget_nodes = AI_BUDGET.nodes as i64;
    let shard_label = match shard {
        None => String::new(),
        Some(shard) => format!(", shard {}/{}: {} timed", shard.index, shard.count, played.len()),
    };
    println!(
        "gate perf: one decision at AI_BUDGET ({}: {games} game(s){shard_label})",
        if full { "full" } else { "smoke" }
    );
    let mut problems: Vec<String> = Vec::new();

    if judge_time {
        // The yardstick's first run warms the caches; it is no measurement.
        if let Err(error) = yardstick_ms() {
            problems.push(format!("perf: {error:#}"));
            return problems;
        }
    }

    // A shard with more shards than games has none of its own; the wide boards below still run.
    if !played.is_empty() {
        let mut timed: Vec<Timed> = Vec::new();
        let mut heaviest: Option<Heaviest> = None;
        match decision_states(&played) {
            Ok(states) => {
                for (game, seat, state) in states {
                    let rng = Rng::new(&perf_stream(game, state.turn), 0);
                    match perf_decision(&state, seat, &rng, AI_BUDGET, limit, judge_time) {
                        Ok(timing) => {
                            if is_heavier(timing.nodes, heaviest.as_ref()) {
                                heaviest = Some(Heaviest {
                                    nodes: timing.nodes,
                                    game,
                                    seat,
                                    state: state.clone(),
                                });
                            }
                            timed.push(Timed {
                                game,
                                turn: state.turn,
                                timing,
                            });
                        }
                        Err(error) => problems.push(format!("perf: {error:#}")),
                    }
                }
            }
            Err(error) => problems.push(format!("perf: {error:#}")),
        }
        if timed.is_empty() {
            problems.push("perf: no decision was timed".to_string());
        }
        for entry in &timed {
            if entry.timing.nodes > budget_nodes {
                problems.push(format!(
                    "perf: over the node budget: {}",
                    serde_json::to_string(entry).unwrap_or_default()
                ));
            }
        }
        if let Some(slowest) = timed.iter().reduce(|worst, entry| {
            if entry.timing.ms > worst.timing.ms {
                entry
            } else {
                worst
            }
        }) {
            let line = serde_json::to_string(slowest).unwrap_or_default();
            println!("[gate perf] {} decision(s); slowest: {line}", timed.len());
            if judge_time && slowest.timing.ms >= limit {
                problems.push(format!("perf: slowest decision: {line}"));
            }
        }
        if let Some(heaviest) = &heaviest {
            match position_line(heaviest) {
                Ok(line) => println!("[gate perf-slowest-position] {line}"),
                Err(error) => problems.push(format!("perf: slowest position: {error:#}")),
            }
        }
    }

    for (name, setup) in wide_boards() {
        let state = wide_state(name, &setup);
        let candidates = candidate_actions(&state, PlayerId::P1, Prices::NONE).len();
        if candidates <= WIDE_MIN_CANDIDATES {
            problems.push(format!(
                "perf: {name}: {candidates} candidates, not more than {WIDE_MIN_CANDIDATES}"
            ));
        }
        let rng = Rng::new(&format!("perf:{name}"), 0);
        match perf_decision(&state, PlayerId::P1, &rng, AI_BUDGET, limit, judge_time) {
            Ok(timing) => {
                let line = serde_json::to_string(&timing).unwrap_or_default();
                println!("[gate perf] {name}: {line}");
                if timing.nodes > budget_nodes {
                    problems.push(format!("perf: {name}: over the node budget: {line}"));
                }
                if judge_time && timing.ms >= limit {
                    problems.push(format!("perf: {name}: {line}"));
                }
            }
            Err(error) => problems.push(format!("perf: {name}: {error:#}")),
        }
    }

    // Printed apart from `[gate perf]`, which a parent build with no pinned positions prints too.
    let pinned_limit = AI_GATE.pinned_decision_ms;
    for PinnedPosition { name, text, preview } in PINNED {
        let _preview = preview.then(preview_every_set);
        let timed = pinned_position(text).and_then(|(state, seat, rng)| {
            perf_decision(&state, seat, &rng, AI_BUDGET, pinned_limit, judge_time)
        });
        match timed {
            Ok(timing) => {
                let line = serde_json::to_string(&timing).unwrap_or_default();
                println!("[gate pinned] {name}: {line}");
                if timing.nodes > budget_nodes {
                    problems.push(format!("perf: pinned {name}: over the node budget: {line}"));
                }
                if judge_time && timing.ms >= pinned_limit {
                    problems.push(format!(
                        "perf: pinned {name}: not under AI_GATE.pinned_decision_ms ({pinned_limit} ms): {line}"
                    ));
                }
            }
            Err(error) => problems.push(format!("perf: pinned {name}: {error:#}")),
        }
    }
    problems
}

fn measure_projected_floors(matchup: Matchup, rate: f64) -> [(i32, i32); 2] {
    [smoke_seeds(matchup), full_seeds(matchup)].map(|games| (games, gate_needed_with_rate(games, rate)))
}

/// Measures the AI's win rate on tuning deals (`AI_TUNING_SERIES`) against greedy (#4513):
/// wins, turn-cap draws, win rates with 95% Wilson intervals, and projected floor counts at the matchup's
/// smoke and full sizes. Exits 1 only on unclean games (B31); judges no win-count floor.
fn measure(matchup: Matchup, games: usize) -> Result<()> {
    let mut problems: Vec<String> = Vec::new();
    let played: Vec<i32> = (1..=games as i32).collect();
    let name = matchup_name(matchup);
    let started = Instant::now();
    let run = play_measure_matchup(matchup, &played);
    let seconds = started.elapsed().as_secs_f64();
    if let Err(error) = check_report_series(&run, &played, AI_TUNING_SERIES) {
        problems.push(format!("{name}: {error:#}"));
    }
    if let Err(error) = check_clean(&run) {
        problems.push(format!("{name}: {error:#}"));
    }
    let (low, high) = jackioh_engine::wire::stats::wilson_interval(run.wins as i64, games as i64);
    let [(smoke_games, smoke_floor), (full_games, full_floor)] = measure_projected_floors(matchup, low);
    println!(
        "[gate measure {name}] {} wins and {} turn-cap draws of {games}; rate: {:.3} (95% Wilson: [{:.3}, {:.3}]); needed: {smoke_games} -> {smoke_floor}, {full_games} -> {full_floor} ({seconds:.1}s)",
        run.wins, run.turn_cap_draws, run.rate, low, high
    );
    if problems.is_empty() {
        Ok(())
    } else {
        Err(anyhow!("unclean games:\n{}", problems.join("\n")))
    }
}

/// A switch's value from its flag, else its environment variable.
fn flag_or_env(flag: Option<String>, variable: &str) -> Option<String> {
    flag.or_else(|| std::env::var(variable).ok())
}

/// `cargo jackioh gate …`: the two matchups and the perf gate, or `merge`, or the Duos gate.
pub fn run(args: Args) -> Result<()> {
    if args.duos {
        return crate::duos_gate::run(args.games, args.save.as_deref(), args.extend);
    }
    if args.measure {
        jackioh_cards::register_all();
        let games = args.games.unwrap_or(DEFAULT_MEASURE_GAMES);
        return measure(args.matchup.unwrap_or(Matchup::AiVsGreedy), games);
    }
    if let Some(GateCommand::Merge { dir }) = args.command {
        if args.games.is_some() {
            bail!("--games does not apply to `gate merge`");
        }
        return merge(&dir);
    }
    let games = match args.games {
        None => None,
        Some(0) => bail!("--games must be at least 1"),
        Some(games) => Some(i32::try_from(games).map_err(|_| anyhow!("--games {games} is too large"))?),
    };
    jackioh_cards::register_all();

    let full = args.full || std::env::var("JACKIOH_AI_GATE").is_ok_and(|value| value == "full");
    let shard = gate_shard(flag_or_env(args.shard, "JACKIOH_AI_GATE_SHARD").as_deref())?;
    if games.is_some() && (full || shard.is_some()) {
        bail!("--games does not combine with JACKIOH_AI_GATE=full or JACKIOH_AI_GATE_SHARD");
    }
    let out = args
        .out
        .or_else(|| std::env::var("JACKIOH_AI_GATE_OUT").ok().map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from(DEFAULT_SHARD_DIR));

    let mut problems: Vec<String> = Vec::new();
    for matchup in matchups() {
        problems.extend(gate_matchup(matchup, full, games, shard, &out));
    }
    // `--games` asks for the matchups' lines only; the perf gate has its own sizes.
    if games.is_none() {
        problems.extend(perf_gate(full, shard, true));
    }

    if problems.is_empty() {
        Ok(())
    } else {
        Err(anyhow!("the gate failed:\n{}", problems.join("\n")))
    }
}

#[cfg(test)]
mod tests {
    //! The gates' smoke run: every check that reads no game, and each matchup's games held to
    //! `gateNeeded(matchup, games)`, if it counts wins, and B31. Per pull request ai-vs-greedy plays
    //! `SMOKE_GAMES` on the live table, unrotated (`play_gate_unshifted`); daily both matchups play the CLI
    //! smoke's games (§9.9, R2977000) on the frozen fixture pool (#1113).

    use super::*;
    use jackioh_ai::{MatchRecord, SimPanic};

    const SMOKE_GAMES: i32 = 4;

    /// `play_gate` on unrotated pools (#3117), held in each rayon job: a worker keeps its own shift.
    fn play_gate_unshifted(matchup: Matchup, played: &[i32]) -> TimedRun {
        let timed: Vec<TimedGateGame> = played
            .par_iter()
            .map(|&n| {
                let _unshifted = jackioh_engine::testkit::hold_pool_shift(0);
                let config = game_config(matchup, n, AI_GATE_BUDGET, AI_GATE.seed_series);
                play_timed_game(config, subject_seat_of(n))
            })
            .collect();
        timed_run(matchup, timed)
    }

    /// Issue #1113: the seeded fixtures' smoke: the same games, dealt from the frozen fixture pool.
    fn smoke_fixture(name: &str, games: i32) {
        smoke_with(name, games, play_fixture_gate);
    }

    fn smoke_with(name: &str, games: i32, play: fn(Matchup, &[i32]) -> TimedRun) {
        jackioh_cards::register_all();
        let matchup = parse_matchup(name).unwrap();
        let played: Vec<i32> = (1..=games).collect();
        let run = play(matchup, &played).report;
        check_report(&run, &played).unwrap();
        check_clean(&run).unwrap();
        let needed = gate_needed(matchup, games).unwrap_or(0);
        assert!(
            run.wins >= needed,
            "{} wins, {} turn-cap draws, {needed} needed; not won: {}",
            run.wins,
            run.turn_cap_draws,
            losing_seeds(&run)
        );
    }

    #[derive(clap::Parser, Debug)]
    struct GateCli {
        #[command(flatten)]
        gate: Args,
    }

    #[test]
    fn games_flag_plays_games_one_to_n_on_the_1v1_path() {
        for matchup in matchups() {
            assert_eq!(matchup_games(matchup, false, None), smoke_seeds(matchup));
            assert_eq!(matchup_games(matchup, true, None), full_seeds(matchup));
            assert_eq!(matchup_games(matchup, false, Some(1)), 1);
            assert_eq!(
                games_to_play(matchup_games(matchup, false, Some(1)), None),
                vec![1]
            );
            assert_eq!(
                games_to_play(matchup_games(matchup, false, Some(3)), None),
                vec![1, 2, 3]
            );
            assert!(
                gate_needed(matchup, 1).is_none_or(|needed| needed <= 1),
                "{matchup:?}"
            );
        }
    }

    #[test]
    fn games_flag_conflicts_with_full_shard_and_out() {
        use clap::Parser;
        let parse =
            |args: &[&str]| GateCli::try_parse_from(std::iter::once("gate").chain(args.iter().copied()));
        assert_eq!(parse(&["--games", "1"]).unwrap().gate.games, Some(1));
        assert_eq!(parse(&[]).unwrap().gate.games, None);
        assert!(parse(&["--full"]).is_ok());
        assert!(parse(&["--duos", "--games", "2"]).is_ok());
        assert!(parse(&["--duos", "--save", "duos.save"]).is_ok());
        assert!(parse(&["--duos", "--extend"]).is_ok());
        assert!(parse(&["--duos", "--games", "2", "--save", "duos.save", "--extend"]).is_ok());
        assert!(parse(&["--save", "duos.save"]).is_err());
        assert!(parse(&["--extend"]).is_err());
        assert!(parse(&["--measure", "--games", "2"]).is_ok());
        assert!(parse(&["--measure", "--matchup", "ai-vs-greedy"]).is_ok());
        for unmeasured in ["ai-vs-nobody", "ai-vs-random", "hard-vs-easy"] {
            assert!(
                parse(&["--measure", "--matchup", unmeasured]).is_err(),
                "{unmeasured}"
            );
        }
        assert!(parse(&["--matchup", "ai-vs-greedy"]).is_err());
        for other in [&["--full"][..], &["--shard", "1/2"], &["--out", "dir"]] {
            let mut args = vec!["--games", "1"];
            args.extend_from_slice(other);
            assert!(parse(&args).is_err(), "{other:?}");
        }
    }

    #[test]
    fn games_flag_refuses_zero_and_merge_without_playing() {
        let run_with = |args: Args| run(args).unwrap_err().to_string();
        let args = |games: usize, command: Option<GateCommand>| Args {
            command,
            full: false,
            shard: None,
            out: None,
            duos: false,
            measure: false,
            matchup: None,
            games: Some(games),
            save: None,
            extend: false,
        };
        assert!(run_with(args(0, None)).contains("at least 1"));
        let merge = GateCommand::Merge {
            dir: PathBuf::from("nowhere"),
        };
        assert!(run_with(args(1, Some(merge))).contains("gate merge"));
    }

    #[test]
    fn b28_game_config_seats_the_easy_ai_against_the_random_policy_alternating_seats_with_the_specified_decks()
     {
        jackioh_cards::register_all();
        check_game_config(parse_matchup("ai-vs-random").unwrap()).unwrap();
    }

    #[test]
    fn r5678003_the_yardstick_plays_its_frozen_decks_whatever_the_gate_deals() {
        use jackioh_engine::SetName;
        jackioh_cards::register_all();
        let random = parse_matchup("ai-vs-random").unwrap();
        let configs = yardstick_configs().unwrap();
        assert_eq!(configs.len(), AI_GATE.calibration_games as usize);
        for (n, config) in (1..).zip(&configs) {
            let dealt = game_config(random, n, AI_BUDGET, AI_GATE.seed_series);
            assert_eq!(config.seed, dealt.seed, "game {n}");
            assert_eq!(config.handicaps, dealt.handicaps, "game {n}");
            assert!(
                matches!(config.controllers.p1, SeatController::Random),
                "game {n}"
            );
            assert!(
                matches!(config.controllers.p2, SeatController::Random),
                "game {n}"
            );
            for (frozen, live) in [
                (&config.decks.0, &dealt.decks.0),
                (&config.decks.1, &dealt.decks.1),
            ] {
                assert_eq!(frozen.len(), live.len(), "game {n}");
                assert!(
                    frozen.iter().all(|id| jackioh_cards::CATALOG
                        .get(id.as_str())
                        .is_some_and(|def| def.set != SetName::StinkyscapePlusPlus)),
                    "game {n}: {frozen:?}"
                );
            }
        }
    }

    #[test]
    fn binomial_tail_is_p_x_at_least_k_for_x_binomial_n_p() {
        check_binomial_tail().unwrap();
    }

    #[test]
    fn r8719000_b28_b30_each_gate_needs_the_count_an_ai_at_its_measurements_floor_rate_reaches() {
        check_gate_rule().unwrap();
    }

    /// R10153000: what every pull request plays of the AI's own whole games.
    #[test]
    fn b29_b31_the_easy_ai_wins_against_greedy_on_every_pull_request_and_every_game_is_clean() {
        smoke_with("ai-vs-greedy", SMOKE_GAMES, play_gate_unshifted);
    }

    #[test]
    fn b29_game_config_seats_the_easy_ai_against_the_greedy_baseline_at_equal_resources() {
        jackioh_cards::register_all();
        check_game_config(parse_matchup("ai-vs-greedy").unwrap()).unwrap();
    }

    #[test]
    fn b29_the_gate_plays_its_own_frozen_seed_series_and_deals_both_seats_by_one_deck_rule() {
        jackioh_cards::register_all();
        check_series(parse_matchup("ai-vs-greedy").unwrap()).unwrap();
    }

    #[test]
    fn b29_the_greedy_baseline_keeps_its_own_frozen_weights() {
        jackioh_cards::register_all();
        check_greedy_frozen(parse_matchup("ai-vs-greedy").unwrap()).unwrap();
    }

    #[test]
    #[ignore = "daily: a gate matchup's smoke games; `gate --full` plays it at full size daily, and b29_b31_the_easy_ai_wins_against_greedy_on_every_pull_request_and_every_game_is_clean plays a smaller greedy smoke"]
    fn b29_b31_the_easy_ai_wins_against_the_greedy_baseline_and_every_game_is_clean() {
        smoke_fixture("ai-vs-greedy", smoke_seeds(Matchup::AiVsGreedy));
    }

    #[test]
    fn fixture_game_config_deals_both_seats_from_the_frozen_fixture_pool() {
        jackioh_cards::register_all();
        check_fixture_game_config(parse_matchup("ai-vs-greedy").unwrap()).unwrap();
        check_fixture_game_config(parse_matchup("hard-vs-easy").unwrap()).unwrap();
    }

    #[test]
    fn r180_b30_game_config_seats_hards_handicap_against_easys_the_same_ai_and_budget_on_both() {
        jackioh_cards::register_all();
        check_game_config(parse_matchup("hard-vs-easy").unwrap()).unwrap();
    }

    /// R8719000 took out the set shares: each count is what its measurement gives, above or below a share the
    /// brief or R4132001 named, and an AI as strong as measured passes.
    #[test]
    fn r4132001_r4513000_r8719000_every_count_comes_from_the_measurement_and_none_from_a_set_share() {
        let measured = AI_GATE.measured;
        assert!(measured.games >= DEFAULT_MEASURE_GAMES as i32, "{measured:?}");
        let full = full_seeds(Matchup::AiVsGreedy);
        let asked = gate_needed(Matchup::AiVsGreedy, full).unwrap();
        assert_eq!(asked, gate_needed_with_rate(full, measured.floor_rate()));
        let point = f64::from(measured.wins) / f64::from(measured.games);
        assert!(binomial_tail(full, point, asked) >= 1.0 - AI_GATE.false_alarm);
    }

    /// B31 on Hard against Easy: every game is clean, and none is counted as a win since R10153000. The name,
    /// older than that ruling, still says "wins": `.github/ci/daily-times.toml` keys this test's runner time by
    /// it, and the bot selftest fails on a key no daily test bears, so the name changes only with that key.
    #[test]
    #[ignore = "daily: a gate matchup's smoke games; `gate --full` plays it at full size daily, and b29_b31_the_easy_ai_wins_against_greedy_on_every_pull_request_and_every_game_is_clean plays a smaller greedy smoke"]
    fn b30_b31_the_hard_ai_wins_against_itself_on_easy_and_every_game_is_clean() {
        smoke_fixture("hard-vs-easy", smoke_seeds(Matchup::HardVsEasy));
    }

    #[test]
    fn b31_a_search_panic_fails_the_gate_and_names_its_seed_seat_and_first_message() {
        let seed = gate_seed(Matchup::HardVsEasy, 2);
        let game = GateGame {
            seed: seed.clone(),
            subject_seat: PlayerId::P2,
            record: MatchRecord {
                result: Some(jackioh_engine::GameResult {
                    winner: Winner::P2,
                    reason: GameOverReason::HeroDeath,
                }),
                log: Vec::new(),
                hash: "h".into(),
                turns: 9,
                rejected: Vec::new(),
                thrown: Vec::new(),
                fallbacks: 0,
                decisions: 1,
                nodes: 1,
                sim_panics: 0,
                first_sim_panic: None,
                played: PerPlayer {
                    p1: Vec::new(),
                    p2: Vec::new(),
                },
                decision_rows: Vec::new(),
                decision_rows_cut: 0,
            },
            won: true,
            replay_hash: "h".into(),
            replay_errors: 0,
        };
        let mut run = GateReport {
            matchup: Matchup::HardVsEasy,
            games: vec![game],
            wins: 1,
            turn_cap_draws: 0,
            rate: 1.0,
        };
        assert_eq!(search_panics(&run), 0);
        check_clean(&run).unwrap();

        run.games[0].record.sim_panics = 2;
        run.games[0].record.first_sim_panic = Some(SimPanic {
            seat: PlayerId::P1,
            message: "a guessed world broke".into(),
        });
        assert_eq!(search_panics(&run), 2);
        let error = check_clean(&run).unwrap_err().to_string();
        assert!(
            error.contains(&format!(
                "{seed} (p2): 2 search panics, the first in p1's search: a guessed world broke"
            )),
            "{error}"
        );
    }

    /// The clock is judged only in an optimized build: an unoptimized binary slows the search and the
    /// yardstick by different factors. The node budget and the wide boards' width are judged in every build.
    #[test]
    fn b42_every_decision_stays_within_the_node_budget_and_the_wide_boards_are_wide() {
        jackioh_cards::register_all();
        let problems = perf_gate(false, None, !cfg!(debug_assertions));
        assert!(problems.is_empty(), "{}", problems.join("\n"));
    }

    fn heaviest_of(nodes: i64, game: i32) -> Heaviest {
        let (_, setup) = wide_boards().remove(1);
        Heaviest {
            nodes,
            game,
            seat: PlayerId::P1,
            state: wide_state("wide-easy", &setup),
        }
    }

    #[test]
    fn b42_slowest_position_line_loads_like_a_pinned_fixture() {
        jackioh_cards::register_all();
        let heaviest = heaviest_of(7, 3);
        let line = position_line(&heaviest).expect("line");
        assert!(!line.contains('\n'), "one line: {line}");

        let value: Value = serde_json::from_str(&line).expect("json");
        let object = value.as_object().expect("object");
        for key in ["state", "seat", "rngSeed", "rngCursor"] {
            assert!(object.contains_key(key), "{key} missing: {line}");
        }

        let (state, seat, rng) = pinned_position(&line).expect("pinned shape");
        assert_eq!(
            serde_json::to_value(&state).unwrap(),
            serde_json::to_value(&heaviest.state).unwrap()
        );
        assert_eq!(seat, PlayerId::P1);
        assert_eq!(rng, Rng::new(&perf_stream(3, heaviest.state.turn), 0));
        assert_eq!(perf_stream(3, 9), "perf:3:9");
    }

    #[test]
    fn b42_slowest_position_picks_the_highest_node_count_first_on_a_tie() {
        jackioh_cards::register_all();
        let mut best: Option<Heaviest> = None;
        for (nodes, game) in [(5, 1), (9, 2), (9, 3), (4, 4)] {
            if is_heavier(nodes, best.as_ref()) {
                best = Some(heaviest_of(nodes, game));
            }
        }
        let best = best.expect("a pick");
        assert_eq!((best.nodes, best.game), (9, 2));
    }

    #[test]
    fn b42_unjudged_decision_reports_the_node_count_of_one_plain_decide() {
        jackioh_cards::register_all();
        let (_, setup) = wide_boards()
            .into_iter()
            .find(|(name, _)| *name == "wide-easy")
            .expect("wide-easy board");
        let state = wide_state("wide-easy", &setup);
        let rng = Rng::new("perf:wide-easy", 0);

        let timing = perf_decision(
            &state,
            PlayerId::P1,
            &rng,
            AI_BUDGET,
            AI_GATE.max_decision_ms,
            false,
        )
        .unwrap();
        let mut options = AiOptions {
            rng: rng.clone(),
            budget: AI_BUDGET,
            should_stop: None,
            wrap_up: None,
        };
        let nodes =
            decide(&state, PlayerId::P1, &mut options).map_or(0, |decision| decision.stats.nodes as i64);

        assert_eq!(timing.nodes, nodes);
    }

    #[test]
    fn the_shard_switch_reads_k_of_k_and_refuses_anything_else() {
        assert_eq!(gate_shard(None).unwrap(), None);
        assert_eq!(gate_shard(Some("  ")).unwrap(), None);
        assert_eq!(
            gate_shard(Some("2/3")).unwrap(),
            Some(GateShard { index: 2, count: 3 })
        );
        assert_eq!(
            gate_shard(Some(" 1/1 ")).unwrap(),
            Some(GateShard { index: 1, count: 1 })
        );
        for bad in ["0/3", "4/3", "1/0", "a/b", "1/", "/2", "1-2", "1/2/3", "-1/2"] {
            let error = gate_shard(Some(bad)).unwrap_err().to_string();
            assert!(error.contains("must be \"k/K\""), "{bad}: {error}");
        }
    }

    #[test]
    fn every_shard_plays_every_kth_game_and_the_shards_together_play_each_once() {
        assert_eq!(games_to_play(5, None), vec![1, 2, 3, 4, 5]);
        assert_eq!(
            games_to_play(10, Some(GateShard { index: 2, count: 3 })),
            vec![2, 5, 8]
        );
        let mut all: Vec<i32> = (1..=3)
            .flat_map(|index| games_to_play(10, Some(GateShard { index, count: 3 })))
            .collect();
        all.sort_unstable();
        assert_eq!(all, (1..=10).collect::<Vec<_>>());
        assert!(games_to_play(1, Some(GateShard { index: 2, count: 2 })).is_empty());
    }

    #[test]
    fn r10153000_the_report_line_matches_gate_wins_only_for_a_matchup_that_counts_wins() {
        let line = report_line("ai-vs-greedy", 7, 1, 10, Some(6));
        assert_eq!(
            line,
            "[gate ai-vs-greedy] 7 wins and 1 turn-cap draws of 10; 6 wins needed"
        );
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let triage = std::fs::read_to_string(root.join("scripts/failures.py")).expect("failures.py reads");
        let pattern = triage
            .lines()
            .find(|line| line.starts_with("GATE_WINS = "))
            .expect("GATE_WINS is in scripts/failures.py")
            .strip_prefix("GATE_WINS = re.compile(r\"")
            .and_then(|rest| rest.strip_suffix("\")"))
            .expect("GATE_WINS is one raw pattern");
        let reader = regex::Regex::new(pattern).expect("GATE_WINS compiles");
        for sample in [
            line.as_str(),
            "[gate ai-vs-greedy] 7 wins and 1 turn-cap draws of 10; 6 wins needed; 0 search panics (12.3s)",
        ] {
            let matched = reader
                .captures(sample)
                .unwrap_or_else(|| panic!("GATE_WINS matches {sample}"));
            assert_eq!(
                [&matched[1], &matched[2], &matched[3], &matched[4]],
                ["ai-vs-greedy", "7", "10", "6"],
                "{sample}"
            );
        }
        let uncounted = report_line("hard-vs-easy", 0, 0, 4, None);
        assert_eq!(
            uncounted,
            "[gate hard-vs-easy] 4 games, held to clean play alone; no win counts"
        );
        assert!(!reader.is_match(&uncounted));
    }

    #[test]
    fn r10153000_merge_holds_the_shards_together_and_names_a_missing_or_doubled_game() {
        let dir = std::env::temp_dir().join(format!("jackioh-gate-merge-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("nested")).unwrap();
        let shard_of = |name: &str, total: i32, numbers: &[i32], won: bool| ShardFile {
            matchup: name.to_string(),
            total,
            shard: "1/1".to_string(),
            games: numbers
                .iter()
                .map(|&n| ShardGame {
                    n,
                    seed: format!("gate:v3:{name}:{n}"),
                    subject_seat: subject_seat_of(n).to_string(),
                    won,
                    turn_cap_draw: false,
                    result: json!({ "winner": subject_seat_of(n).to_string(), "reason": "hero-death" }),
                })
                .collect(),
        };
        let write = |path: PathBuf, file: &ShardFile| {
            std::fs::write(path, serde_json::to_string_pretty(file).unwrap()).unwrap()
        };
        for matchup in matchups() {
            let name = matchup_name(matchup);
            let total = full_seeds(matchup);
            let all: Vec<i32> = (1..=total).collect();
            let (first, second) = all.split_at(all.len() / 2);
            write(
                dir.join(format!("{name}-1-of-2.json")),
                &shard_of(&name, total, first, true),
            );
            write(
                dir.join("nested").join(format!("{name}-2-of-2.json")),
                &shard_of(&name, total, second, true),
            );
        }
        merge(&dir).unwrap();

        // R10153000: hard-vs-easy may lose every game but must play each, and an old random shard is not read.
        write(
            dir.join("ai-vs-random-1-of-1.json"),
            &shard_of("ai-vs-random", 100, &[1], false),
        );
        let hard: Vec<i32> = (1..=AI_GATE.clean_seeds).collect();
        let (first, second) = hard.split_at(hard.len() / 2);
        let second_half = dir.join("nested").join("hard-vs-easy-2-of-2.json");
        write(
            dir.join("hard-vs-easy-1-of-2.json"),
            &shard_of("hard-vs-easy", AI_GATE.clean_seeds, first, false),
        );
        write(
            second_half.clone(),
            &shard_of("hard-vs-easy", AI_GATE.clean_seeds, second, false),
        );
        merge(&dir).unwrap();
        write(
            second_half.clone(),
            &shard_of("hard-vs-easy", AI_GATE.clean_seeds, &second[1..], false),
        );
        let error = merge(&dir).unwrap_err().to_string();
        assert!(error.contains("hard-vs-easy: games missing [3]"), "{error}");
        write(
            second_half,
            &shard_of("hard-vs-easy", AI_GATE.clean_seeds, second, false),
        );

        let name = "ai-vs-greedy";
        let total = full_seeds(parse_matchup(name).unwrap());
        write(
            dir.join(format!("{name}-extra.json")),
            &shard_of(name, total, &[1], true),
        );
        let error = merge(&dir).unwrap_err().to_string();
        assert!(error.contains("played twice [1]"), "{error}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn measure_projects_floors_at_the_smoke_and_full_sizes() {
        let projected = measure_projected_floors(Matchup::AiVsGreedy, AI_GATE.measured.floor_rate());
        assert_eq!(projected, [(20, 14), (50, 37)]);
    }

    #[test]
    fn r4513000_one_tuning_game_is_clean_and_every_matchup_has_tuning_seeds() {
        jackioh_cards::register_all();
        let played = [1];
        let run = play_measure_matchup(Matchup::AiVsGreedy, &played);
        check_report_series(&run, &played, AI_TUNING_SERIES).expect("report matches tuning series");
        check_clean(&run).expect("tuning series game must be clean");

        for &matchup in Matchup::ALL {
            let seed = game_config(matchup, 1, AI_GATE_BUDGET, AI_TUNING_SERIES).seed;
            assert_eq!(seed, format!("{AI_TUNING_SERIES}:{}:1", matchup_name(matchup)));
            assert!(!seed.starts_with(AI_GATE.seed_series), "gate seed: {seed}");
        }
    }

    #[test]
    #[ignore = "daily: two tuning games of each gate matchup; r4513000_one_tuning_game_is_clean_and_every_matchup_has_tuning_seeds keeps the common route and every tuning seed per pull request"]
    fn r4513000_measure_gate_tuning_series_is_clean() {
        jackioh_cards::register_all();
        let played = [1, 2];
        for matchup in matchups() {
            let run = play_measure_matchup(matchup, &played);
            check_report_series(&run, &played, AI_TUNING_SERIES).expect("report matches tuning series");
            check_clean(&run).expect("tuning series games must be clean");
        }
    }
}
