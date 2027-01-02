//! `cargo jackioh perf [--smoke] [--json]` (#3429): the engine's speed and the replay fold's, timed on a
//! frozen corpus of states and each median held to a budget.
//!
//! The corpus is the hotseat fixture's states (its opening and the state after each action of its log),
//! the AI gate's two wide boards (`gate::wide_boards`), the heaviest states by the fuzz's growth measures
//! (`fuzz::weigh`, #1254) of the pinned games of `perf-corpus/` (#4924): plain golden seeds
//! PERF_SEED_FIRST..=PERF_SEED_LAST, handicapped golden seeds
//! PERF_HANDICAP_SEED_FIRST..=PERF_HANDICAP_SEED_LAST, one run-start game (§15), one seeded Duos co-op
//! game (§13), one Assault attempt (§16) and one dungeon run (§15), and one game of each other shape the fuzz gate plays (§10.7, #8182): dealt seats (R433),
//! last boards (R417), Glitch boards (R678) and one game in each `Format::ALL` format (R6369000), at the
//! golden seeds PERF_SHAPE_SEED_FIRST onward, plus two endings-channel games (#1572). Each game is played from its record's decks under fixed
//! streams, never dealt from the live pools, so a new card re-deals none of it (nor the lobbies, the Jlards
//! games, the Assault attempt and the dungeon run below); `--pin` writes a missing record, the only deal from the live pools. On each 1v1 state a pass times `legal_actions`, `view_for` and
//! `combat_forecast` for each seat, `hash_state`, and `reduce` of PERF_ACTIONS_PER_SEAT evenly spread listed
//! actions of each seat; on each Duos state it times `duos_legal_actions` and `duos_view_for` for all four
//! seats, `combat_forecast` on each seat's underlying duel, and `duos_reduce` of PERF_ACTIONS_PER_SEAT evenly
//! spread listed actions. A listing or forecast sample counts only for a seat with a choice (`has_choice`);
//! then it folds the longest 1v1 game and the Duos game from their logs and hashes the results, then plays
//! PERF_BG_LOBBIES Battlegrounds lobbies on their records' content ids and PERF_JLARDS_GAMES quick Jlards
//! games on their records' piles (#10562), then replays the pinned Assault attempt's steps through
//! `assault_reduce` and the pinned dungeon run's log through `run_reduce`, each folded to its end as the
//! hash-check (#10919). After
//! PERF_WARMUP_PASSES passes whose samples are dropped, PERF_PASSES passes are timed (one under
//! `--smoke`, which plays none of those four samples). One work measure needs no clock and cannot flake: the bytes of each
//! `view_for`. `--smoke` judges only it, so every pull request holds it (#4196), and leaves the fifteen
//! timings to the daily run: one pass on a shared runner is too noisy to judge a time.
//!
//! Each budget bounds a measure's median (the p95 is shown, not judged), at the profile the binary was
//! built at: `cargo test`'s (`*_TEST`, debug assertions on) or release (`*_RELEASE`). No yardstick divides
//! the clock, as the AI's perf gate's does (`gate.rs`): that is engine work, so an engine slowdown would
//! slow it as much and hide itself.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::Path;
use std::time::Instant;

use anyhow::{Context, Result, anyhow, bail};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use jackioh_cards::{CATALOG, CATALOG_VERSION, register_all, shipped_versions};
use jackioh_engine::jlards::Pile;
use jackioh_engine::replay::{FoldArgs, fold};
use jackioh_engine::rng::Rng;
use jackioh_engine::subsystems::{AI_SKIPPED_ACTIONS, choose_action, rebuildable_from_id};
use jackioh_engine::testkit::golden::{HOTSEAT, HOTSEAT_HASH};
use jackioh_engine::{
    Action, ActionBody, CreateGameArgs, CreateGameOptions, DECK_SIZE, DUOS_SEATS, DeckMark, DuosAction,
    DuosActionBody, DuosCreateOptions, DuosDecks, DuosReplayInput, DuosSeat, DuosState, Format, GameState,
    HUMAN_HANDICAP, Handicap, LastBoardInput, PLAYER_IDS, PerPlayerOpt, PlayerId, begin_game,
    combat_forecast, create_game, create_recorded_game, duos_begin, duos_create, duos_fold, duos_hash,
    duos_legal_actions, duos_reduce, duos_seats_to_act, duos_view_for, hash_state, legal_actions, reduce,
    registered_catalog, view_for,
};
use jackioh_run::battlegrounds::{BgContent, bg_content};
use jackioh_run::config::{ASSAULT_LEVELS, RUN_STARTER_CARDS, RUN_STARTER_SIZE};
use jackioh_run::{
    AssaultAction, AssaultDay, AssaultDeckSource, AssaultFile, AssaultPhase, AssaultRecord, AssaultSetup,
    RunAction, RunContent, RunFile, RunPhase, RunSetup, RunState, RunUnlocks, assault_catalog_content,
    assault_create, assault_day, assault_fold, assault_reduce, run_catalog_content, run_create, run_fold,
    run_max_hp, run_next_cols, run_reduce, run_seed,
};

use crate::battlegrounds::perf_lobby_steps;
use crate::duos_fuzz::{duos_decks_for_seed_from, duos_endings_action};
use crate::fuzz::{
    SHIPPED_FUZZ_POOL, SHIPPED_HANDICAP_POOL, StartKind, actor_of, decks_for_seed_from, endings_action,
    weigh, weigh_duos,
};
use crate::gate;
use crate::golden::{STEP_CAP, Start, spec_for_seed, spec_for_start_from};
use crate::jlards_sim::{dealt_piles, perf_game};

// The corpus and the passes

/// The first golden seed whose game the corpus pins (§13.1: 1–200 are the plain fuzz's games).
pub const PERF_SEED_FIRST: u32 = 1;
/// The last golden seed whose game the corpus pins.
pub const PERF_SEED_LAST: u32 = 55;
/// The first golden seed whose game the handicapped wave sample pins (§13.1: 201–240 are handicapped).
pub const PERF_HANDICAP_SEED_FIRST: u32 = 201;
/// Twelve seeds keep the sample bounded.
pub const PERF_HANDICAP_SEED_LAST: u32 = 212;
pub const PERF_HEAVIEST_PER_MEASURE: usize = 5;
/// The run-start game's record seed: a label (its streams are `perf-run-start`'s own); 0 shares no
/// golden seed.
pub const PERF_RUN_START_SEED: u32 = 0;
pub const PERF_COOP_SEED: u32 = 1;
/// The co-op endings game's seed (#8676): `PERF_COOP_SEED`'s channel stays silent, so it would replay its twin.
pub const PERF_COOP_ENDINGS_SEED: u32 = 14;
/// The golden seed of the dealt-seats game (R433); the last-boards game (R417) and the Glitch-boards game
/// (R678) take the two after it, then one seed per `Format::ALL` entry, in its order (R6369000). Seeds
/// 101 and on are plain fuzz games (§13.1) no other kind of the corpus pins.
pub const PERF_SHAPE_SEED_FIRST: u32 = 101;
/// The pinned games' records (#4924; `perf-corpus/README.md`).
pub const PERF_CORPUS_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/perf-corpus");
/// How many of each seat's listed actions `reduce` is timed on per state, evenly spread: the wide boards
/// list hundreds, which would make the pass theirs alone.
pub const PERF_ACTIONS_PER_SEAT: usize = 4;
pub const PERF_PASSES: usize = 10;
/// The passes before them whose samples are dropped: the first touches cold caches and pages.
pub const PERF_WARMUP_PASSES: usize = 1;
/// Lobby `n` of the Battlegrounds sample plays seed `perf-bg-n`.
pub const PERF_BG_SEED: &str = "perf-bg";
pub const PERF_BG_LOBBIES: u32 = 4;
/// Game `n` of the Jlards sample plays seed `perf-jlards:n`, as `jlards-sim` names it.
pub const PERF_JLARDS_SEED: &str = "perf-jlards";
pub const PERF_JLARDS_GAMES: u32 = 2;
/// The date of the Assault sample's pinned attempt: a Monday, whose deal the week's seed is dealt by
/// (R9498000). A label: the attempt's file holds the date its steps were dealt for.
pub const PERF_ASSAULT_DATE: &str = "2026-11-30";
/// The Assault sample's record seed: a label (the date names its deal), so no golden seed is taken.
pub const PERF_ASSAULT_SEED: u32 = 0;
/// The dungeon-run sample's record seed: a label (its file's seed names its deal); 0 shares no golden seed.
pub const PERF_RUN_SEED: u32 = 0;

const US_PER_SECOND: f64 = 1_000_000.0;
const MEDIAN: f64 = 0.5;
const P95: f64 = 0.95;

// The time budgets, measured on 2026-12-27 (#9558): twelve runs of each profile, one at a time with nothing
// else running, on a 4-vCPU GitHub Actions ubuntu runner (AMD EPYC 7763)
// (`cargo test -p jackioh-tools --test perf perf_holds_every_budget -- --ignored` for `cargo test`'s,
// `target/release/jackioh perf` for release's). Each time budget is 5x the largest of its twelve medians,
// rounded up to two significant figures, so a runner several times slower still passes and a slowdown of
// that size fails; each work budget is 2x its value (the view's: 12,706 bytes), rounded up the same way. A
// budget crossed by a change that meant to cost more is measured again the same way.

/// `reduce` of one listed action, in microseconds, at `cargo test`'s profile.
pub const REDUCE_US_BUDGET_TEST: f64 = 930.0;
/// `view_for` of one seat, in microseconds, at `cargo test`'s profile.
pub const VIEW_FOR_US_BUDGET_TEST: f64 = 2_700.0;
/// `combat_forecast` of one seat, in microseconds, at `cargo test`'s profile.
pub const COMBAT_FORECAST_US_BUDGET_TEST: f64 = 1_200.0;
/// `legal_actions` of one seat, in microseconds, at `cargo test`'s profile.
pub const LEGAL_ACTIONS_US_BUDGET_TEST: f64 = 630.0;
/// `hash_state`, in microseconds, at `cargo test`'s profile.
pub const HASH_STATE_US_BUDGET_TEST: f64 = 1_900.0;
/// The fold of the longest corpus game and its hash, in microseconds per folded action, at `cargo test`'s
/// profile.
pub const FOLD_US_PER_ACTION_BUDGET_TEST: f64 = 2_500.0;
/// `reduce` of one listed action, in microseconds, at release.
pub const REDUCE_US_BUDGET_RELEASE: f64 = 700.0;
/// `view_for` of one seat, in microseconds, at release.
pub const VIEW_FOR_US_BUDGET_RELEASE: f64 = 2_000.0;
/// `combat_forecast` of one seat, in microseconds, at release.
pub const COMBAT_FORECAST_US_BUDGET_RELEASE: f64 = 760.0;
/// `legal_actions` of one seat, in microseconds, at release.
pub const LEGAL_ACTIONS_US_BUDGET_RELEASE: f64 = 460.0;
/// `hash_state`, in microseconds, at release.
pub const HASH_STATE_US_BUDGET_RELEASE: f64 = 1_600.0;
/// The fold of the longest corpus game and its hash, in microseconds per folded action, at release.
pub const FOLD_US_PER_ACTION_BUDGET_RELEASE: f64 = 1_900.0;
/// `duos_reduce` of one listed action, in microseconds, at `cargo test`'s profile.
pub const DUOS_REDUCE_US_BUDGET_TEST: f64 = 1_700.0;
/// `duos_reduce` of one listed action, in microseconds, at release.
pub const DUOS_REDUCE_US_BUDGET_RELEASE: f64 = 1_200.0;
/// `duos_view_for` of one seat, in microseconds, at `cargo test`'s profile.
pub const DUOS_VIEW_FOR_US_BUDGET_TEST: f64 = 6_100.0;
/// `combat_forecast` of one Duos seat's underlying duel, in microseconds, at `cargo test`'s profile.
pub const DUOS_COMBAT_FORECAST_US_BUDGET_TEST: f64 = 1_100.0;
/// `duos_view_for` of one seat, in microseconds, at release.
pub const DUOS_VIEW_FOR_US_BUDGET_RELEASE: f64 = 4_500.0;
/// `combat_forecast` of one Duos seat's underlying duel, in microseconds, at release.
pub const DUOS_COMBAT_FORECAST_US_BUDGET_RELEASE: f64 = 770.0;
/// `duos_legal_actions` of one seat, in microseconds, at `cargo test`'s profile.
pub const DUOS_LEGAL_ACTIONS_US_BUDGET_TEST: f64 = 790.0;
/// `duos_legal_actions` of one seat, in microseconds, at release.
pub const DUOS_LEGAL_ACTIONS_US_BUDGET_RELEASE: f64 = 640.0;
/// The fold of the Duos co-op game, in microseconds per folded action, at `cargo test`'s profile.
pub const DUOS_FOLD_US_PER_ACTION_BUDGET_TEST: f64 = 3_000.0;
/// The fold of the Duos co-op game, in microseconds per folded action, at release.
pub const DUOS_FOLD_US_PER_ACTION_BUDGET_RELEASE: f64 = 2_200.0;
/// The JSON size of one seat's `view_for`, in bytes, at either profile, with 2x headroom.
pub const VIEW_FOR_BYTES_BUDGET: f64 = 26_000.0;
// Battlegrounds (#10301), 2026-12-30, 4-vCPU Azure VM (EPYC 9V45): 5x the largest of twelve medians,
// rounded up. Smallest and largest: test 234.3 and 265.8, release 165.8 and 172.7.
pub const BG_US_PER_STEP_BUDGET_TEST: f64 = 1_400.0;
pub const BG_US_PER_STEP_BUDGET_RELEASE: f64 = 870.0;
// Jlards (#10477), 2026-12-31, 4-vCPU Azure VM (EPYC 7763): 5x the largest of twelve medians,
// rounded up. Smallest and largest: test 8933.5 and 9549.3, release 5753.4 and 5966.7.
pub const JLARDS_US_PER_ACTION_BUDGET_TEST: f64 = 48_000.0;
pub const JLARDS_US_PER_ACTION_BUDGET_RELEASE: f64 = 30_000.0;
// Assault and the dungeon run (#10919), 2027-01-02, 4-vCPU Azure VM (EPYC 7763): 5x the largest of
// twelve medians, rounded up. Smallest and largest: test 1.311 and 1.329, release 0.347 and 0.363
// (assault); test 90.48 and 91.07, release 37.17 and 37.97 (run).
pub const PERF_ASSAULT_US_PER_STEP_BUDGET_TEST: f64 = 6.7;
pub const PERF_ASSAULT_US_PER_STEP_BUDGET_RELEASE: f64 = 1.9;
pub const PERF_RUN_US_PER_STEP_BUDGET_TEST: f64 = 460.0;
pub const PERF_RUN_US_PER_STEP_BUDGET_RELEASE: f64 = 190.0;

const PROFILE: &str = if cfg!(debug_assertions) { "test" } else { "release" };

/// `perf [--smoke] [--json]` and `perf --pin`.
#[derive(clap::Args, Debug)]
pub struct Args {
    /// Time the corpus once and judge only the work budget (the per-pull-request smoke test).
    #[arg(long)]
    pub smoke: bool,
    /// Print the report as one JSON object instead of the table.
    #[arg(long)]
    pub json: bool,
    /// Write a record, dealt from the shipped pools, for each pinned game with no live record; time nothing.
    #[arg(long, conflicts_with_all = ["smoke", "json"])]
    pub pin: bool,
}

/// `cargo jackioh perf`: the table (or `--json`'s object) on stdout, exit 1 when a median passes its budget;
/// `--pin` prints each record it writes instead.
pub fn run(args: Args) -> Result<()> {
    register_all();
    if args.pin {
        let written = pin(Path::new(PERF_CORPUS_DIR))?;
        for name in &written {
            println!("pinned {name}");
        }
        println!("perf --pin: {} record(s) written", written.len());
        return Ok(());
    }
    let report = measure(args.smoke)?;
    if args.json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        print!("{}", perf_table(&report));
    }
    if !report.failures.is_empty() {
        bail!(
            "perf: {} budget(s) crossed:\n{}",
            report.failures.len(),
            report.failures.join("\n")
        );
    }
    Ok(())
}

// The measures

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Measure {
    Reduce,
    ViewFor,
    CombatForecast,
    LegalActions,
    HashState,
    Fold,
    DuosReduce,
    DuosViewFor,
    DuosCombatForecast,
    DuosLegalActions,
    DuosFold,
    ViewForBytes,
    Battlegrounds,
    Jlards,
    Assault,
    Run,
}

const MEASURES: [Measure; 16] = [
    Measure::Reduce,
    Measure::ViewFor,
    Measure::CombatForecast,
    Measure::LegalActions,
    Measure::HashState,
    Measure::Fold,
    Measure::DuosReduce,
    Measure::DuosViewFor,
    Measure::DuosCombatForecast,
    Measure::DuosLegalActions,
    Measure::DuosFold,
    Measure::ViewForBytes,
    Measure::Battlegrounds,
    Measure::Jlards,
    Measure::Assault,
    Measure::Run,
];

impl Measure {
    fn name(self) -> &'static str {
        match self {
            Measure::Reduce => "reduce",
            Measure::ViewFor => "view_for",
            Measure::CombatForecast => "combat_forecast",
            Measure::LegalActions => "legal_actions",
            Measure::HashState => "hash_state",
            Measure::Fold => "fold",
            Measure::DuosReduce => "duos_reduce",
            Measure::DuosViewFor => "duos_view_for",
            Measure::DuosCombatForecast => "duos_combat_forecast",
            Measure::DuosLegalActions => "duos_legal_actions",
            Measure::DuosFold => "duos_fold",
            Measure::ViewForBytes => "view_for bytes",
            Measure::Battlegrounds => "battlegrounds",
            Measure::Jlards => "jlards",
            Measure::Assault => "assault",
            Measure::Run => "run",
        }
    }

    fn unit(self) -> &'static str {
        match self {
            Measure::Reduce
            | Measure::ViewFor
            | Measure::CombatForecast
            | Measure::LegalActions
            | Measure::HashState
            | Measure::DuosReduce
            | Measure::DuosViewFor
            | Measure::DuosCombatForecast
            | Measure::DuosLegalActions => "us",
            Measure::Fold | Measure::DuosFold | Measure::Jlards => "us/action",
            Measure::ViewForBytes => "bytes",
            Measure::Battlegrounds | Measure::Assault | Measure::Run => "us/step",
        }
    }

    /// Whether the measure is a time, which only a judged run can judge; the work measure is the same on
    /// every run, so `--smoke` judges it too.
    fn needs_clock(self) -> bool {
        match self {
            Measure::Reduce
            | Measure::ViewFor
            | Measure::CombatForecast
            | Measure::LegalActions
            | Measure::HashState
            | Measure::Fold
            | Measure::DuosReduce
            | Measure::DuosViewFor
            | Measure::DuosCombatForecast
            | Measure::DuosLegalActions
            | Measure::DuosFold
            | Measure::Battlegrounds
            | Measure::Jlards
            | Measure::Assault
            | Measure::Run => true,
            Measure::ViewForBytes => false,
        }
    }

    /// The measure's budget at this binary's profile, and the constant's name.
    fn budget(self) -> (f64, &'static str) {
        let test = cfg!(debug_assertions);
        match self {
            Measure::Reduce if test => (REDUCE_US_BUDGET_TEST, "REDUCE_US_BUDGET_TEST"),
            Measure::Reduce => (REDUCE_US_BUDGET_RELEASE, "REDUCE_US_BUDGET_RELEASE"),
            Measure::ViewFor if test => (VIEW_FOR_US_BUDGET_TEST, "VIEW_FOR_US_BUDGET_TEST"),
            Measure::ViewFor => (VIEW_FOR_US_BUDGET_RELEASE, "VIEW_FOR_US_BUDGET_RELEASE"),
            Measure::CombatForecast if test => {
                (COMBAT_FORECAST_US_BUDGET_TEST, "COMBAT_FORECAST_US_BUDGET_TEST")
            }
            Measure::CombatForecast => (
                COMBAT_FORECAST_US_BUDGET_RELEASE,
                "COMBAT_FORECAST_US_BUDGET_RELEASE",
            ),
            Measure::LegalActions if test => (LEGAL_ACTIONS_US_BUDGET_TEST, "LEGAL_ACTIONS_US_BUDGET_TEST"),
            Measure::LegalActions => (LEGAL_ACTIONS_US_BUDGET_RELEASE, "LEGAL_ACTIONS_US_BUDGET_RELEASE"),
            Measure::HashState if test => (HASH_STATE_US_BUDGET_TEST, "HASH_STATE_US_BUDGET_TEST"),
            Measure::HashState => (HASH_STATE_US_BUDGET_RELEASE, "HASH_STATE_US_BUDGET_RELEASE"),
            Measure::Fold if test => (FOLD_US_PER_ACTION_BUDGET_TEST, "FOLD_US_PER_ACTION_BUDGET_TEST"),
            Measure::Fold => (
                FOLD_US_PER_ACTION_BUDGET_RELEASE,
                "FOLD_US_PER_ACTION_BUDGET_RELEASE",
            ),
            Measure::DuosReduce if test => (DUOS_REDUCE_US_BUDGET_TEST, "DUOS_REDUCE_US_BUDGET_TEST"),
            Measure::DuosReduce => (DUOS_REDUCE_US_BUDGET_RELEASE, "DUOS_REDUCE_US_BUDGET_RELEASE"),
            Measure::DuosViewFor if test => (DUOS_VIEW_FOR_US_BUDGET_TEST, "DUOS_VIEW_FOR_US_BUDGET_TEST"),
            Measure::DuosViewFor => (DUOS_VIEW_FOR_US_BUDGET_RELEASE, "DUOS_VIEW_FOR_US_BUDGET_RELEASE"),
            Measure::DuosCombatForecast if test => (
                DUOS_COMBAT_FORECAST_US_BUDGET_TEST,
                "DUOS_COMBAT_FORECAST_US_BUDGET_TEST",
            ),
            Measure::DuosCombatForecast => (
                DUOS_COMBAT_FORECAST_US_BUDGET_RELEASE,
                "DUOS_COMBAT_FORECAST_US_BUDGET_RELEASE",
            ),
            Measure::DuosLegalActions if test => (
                DUOS_LEGAL_ACTIONS_US_BUDGET_TEST,
                "DUOS_LEGAL_ACTIONS_US_BUDGET_TEST",
            ),
            Measure::DuosLegalActions => (
                DUOS_LEGAL_ACTIONS_US_BUDGET_RELEASE,
                "DUOS_LEGAL_ACTIONS_US_BUDGET_RELEASE",
            ),
            Measure::DuosFold if test => (
                DUOS_FOLD_US_PER_ACTION_BUDGET_TEST,
                "DUOS_FOLD_US_PER_ACTION_BUDGET_TEST",
            ),
            Measure::DuosFold => (
                DUOS_FOLD_US_PER_ACTION_BUDGET_RELEASE,
                "DUOS_FOLD_US_PER_ACTION_BUDGET_RELEASE",
            ),
            Measure::ViewForBytes => (VIEW_FOR_BYTES_BUDGET, "VIEW_FOR_BYTES_BUDGET"),
            Measure::Battlegrounds if test => (BG_US_PER_STEP_BUDGET_TEST, "BG_US_PER_STEP_BUDGET_TEST"),
            Measure::Battlegrounds => (BG_US_PER_STEP_BUDGET_RELEASE, "BG_US_PER_STEP_BUDGET_RELEASE"),
            Measure::Jlards if test => (
                JLARDS_US_PER_ACTION_BUDGET_TEST,
                "JLARDS_US_PER_ACTION_BUDGET_TEST",
            ),
            Measure::Jlards => (
                JLARDS_US_PER_ACTION_BUDGET_RELEASE,
                "JLARDS_US_PER_ACTION_BUDGET_RELEASE",
            ),
            Measure::Assault if test => (
                PERF_ASSAULT_US_PER_STEP_BUDGET_TEST,
                "PERF_ASSAULT_US_PER_STEP_BUDGET_TEST",
            ),
            Measure::Assault => (
                PERF_ASSAULT_US_PER_STEP_BUDGET_RELEASE,
                "PERF_ASSAULT_US_PER_STEP_BUDGET_RELEASE",
            ),
            Measure::Run if test => (
                PERF_RUN_US_PER_STEP_BUDGET_TEST,
                "PERF_RUN_US_PER_STEP_BUDGET_TEST",
            ),
            Measure::Run => (
                PERF_RUN_US_PER_STEP_BUDGET_RELEASE,
                "PERF_RUN_US_PER_STEP_BUDGET_RELEASE",
            ),
        }
    }
}

fn nearest_rank(sorted: &[f64], p: f64) -> f64 {
    let len = sorted.len();
    sorted[((p * len as f64).ceil() as usize).clamp(1, len) - 1]
}

/// `take` indices spread evenly over a list of `len`, the first among them; all if the list is no longer.
fn spread(len: usize, take: usize) -> Vec<usize> {
    let take = take.min(len);
    (0..take).map(|i| i * len / take).collect()
}

fn seconds_with_result<T>(work: impl FnOnce() -> T) -> (f64, T) {
    let started = Instant::now();
    let done = std::hint::black_box(work());
    let took = started.elapsed().as_secs_f64();
    (took, done)
}

fn seconds<T>(work: impl FnOnce() -> T) -> f64 {
    let (took, done) = seconds_with_result(work);
    drop(done);
    took
}

fn fold_us_per_action(elapsed_secs: f64, actions: usize) -> f64 {
    elapsed_secs * US_PER_SECOND / actions.max(1) as f64
}

// The pinned corpus (#4924)

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
enum PerfKind {
    Plain,
    Handicapped,
    RunStart,
    Coop,
    Dealt,
    LastBoards,
    GlitchBoards,
    Format,
    Bg,
    Jlards,
    Assault,
    Run,
}

impl PerfKind {
    /// How many shapes are a start: dealt, last boards and Glitch boards.
    const SHAPE_STARTS: u32 = 3;

    fn as_str(self) -> &'static str {
        match self {
            PerfKind::Plain => "plain",
            PerfKind::Handicapped => "handicapped",
            PerfKind::RunStart => "run-start",
            PerfKind::Coop => "coop",
            PerfKind::Dealt => "dealt",
            PerfKind::LastBoards => "last-boards",
            PerfKind::GlitchBoards => "glitch-boards",
            PerfKind::Format => "format",
            PerfKind::Bg => "bg",
            PerfKind::Jlards => "jlards",
            PerfKind::Assault => "assault",
            PerfKind::Run => "run",
        }
    }

    /// The start the gate's `GameSetup` deals the kind with, for the kinds that are a start.
    fn start(self) -> Option<StartKind> {
        match self {
            PerfKind::Dealt => Some(StartKind::Dealt),
            PerfKind::LastBoards => Some(StartKind::LastBoards),
            PerfKind::GlitchBoards => Some(StartKind::GlitchBoards),
            _ => None,
        }
    }

    /// Whether the kind is a shape (#8182).
    fn is_shape(self) -> bool {
        matches!(
            self,
            PerfKind::Dealt | PerfKind::LastBoards | PerfKind::GlitchBoards | PerfKind::Format
        )
    }
}

/// The shapes' games: dealt, last boards, Glitch boards, then one per `Format::ALL` entry.
fn shape_games() -> Vec<(PerfKind, u32)> {
    [PerfKind::Dealt, PerfKind::LastBoards, PerfKind::GlitchBoards]
        .into_iter()
        .chain(Format::ALL.iter().map(|_| PerfKind::Format))
        .zip(PERF_SHAPE_SEED_FIRST..)
        .collect()
}

/// The format a `format` game at `seed` is played in: `Format::ALL`'s entry at its slot.
fn shape_format(seed: u32) -> Option<Format> {
    let slot = seed.checked_sub(PERF_SHAPE_SEED_FIRST + PerfKind::SHAPE_STARTS)?;
    Format::ALL.get(slot as usize).copied()
}

/// The ids of a `BgContent`, by its maps, each list sorted.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct BgIds {
    units: Vec<String>,
    spells: Vec<String>,
    backrow: Vec<String>,
    heroes: Vec<String>,
    augments: Vec<String>,
}

impl BgIds {
    fn of(content: &BgContent) -> Self {
        Self {
            units: content.units.keys().cloned().collect(),
            spells: content.spells.keys().cloned().collect(),
            backrow: content.backrow.keys().cloned().collect(),
            heroes: content.heroes.keys().cloned().collect(),
            augments: content.augments.keys().cloned().collect(),
        }
    }

    fn groups(&self) -> [(&'static str, &[String]); 5] {
        [
            ("units", &self.units),
            ("spells", &self.spells),
            ("backrow", &self.backrow),
            ("heroes", &self.heroes),
            ("augments", &self.augments),
        ]
    }

    /// `live` cut down to these ids and every entry a kept one names, so no kept rule names a missing entry.
    fn cut(&self, live: &BgContent) -> Result<BgContent> {
        let entries = serde_json::to_value(live)?;
        let mut kept: BTreeSet<String> = BTreeSet::new();
        let mut named: Vec<String> = self
            .groups()
            .into_iter()
            .flat_map(|(_, ids)| ids.iter().cloned())
            .collect();
        while let Some(id) = named.pop() {
            let found: Vec<&Value> = entries
                .as_object()
                .into_iter()
                .flat_map(|groups| groups.values())
                .filter_map(|group| group.get(&id))
                .collect();
            if !found.is_empty() && kept.insert(id) {
                for entry in found {
                    push_strings(entry, &mut named);
                }
            }
        }
        let mut cut = live.clone();
        cut.units.retain(|id, _| kept.contains(id));
        cut.spells.retain(|id, _| kept.contains(id));
        cut.backrow.retain(|id, _| kept.contains(id));
        cut.heroes.retain(|id, _| kept.contains(id));
        cut.augments.retain(|id, _| kept.contains(id));
        Ok(cut)
    }
}

fn push_strings(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::String(text) => out.push(text.clone()),
        Value::Array(items) => items.iter().for_each(|item| push_strings(item, out)),
        Value::Object(fields) => fields.values().for_each(|field| push_strings(field, out)),
        _ => {}
    }
}

/// One pinned game (`perf-corpus/README.md`): what its deal drew from the live pools the day it was
/// pinned, kept literally. No `Eq`: the pinned attempt and run files do not implement it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PerfRecord {
    kind: PerfKind,
    /// A plain or handicapped game's golden seed, which names its streams; the co-op game's likewise; the
    /// run-start game's label, PERF_RUN_START_SEED; the assault game's label, PERF_ASSAULT_SEED, and the
    /// run game's label, PERF_RUN_SEED (their files name their deals).
    seed: u32,
    catalog_version: String,
    /// p1's deck then p2's: every kind but co-op, bg, jlards, assault and run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    decks: Option<(Vec<String>, Vec<String>)>,
    /// The four seats' decks: co-op alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    duos_decks: Option<DuosDecks>,
    /// R180: the seats' handicaps: handicapped and run-start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    handicaps: Option<PerPlayerOpt<Handicap>>,
    /// R2702000: the decks' marks: run-start alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    deck_marks: Option<PerPlayerOpt<Vec<DeckMark>>>,
    /// R433: dealt alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    dealt: Option<Vec<PlayerId>>,
    /// R417, kept literally: last-boards alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    last_boards: Option<LastBoardInput>,
    /// R678, kept literally: glitch-boards alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    glitch_boards: Option<LastBoardInput>,
    /// R6369000: format alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    format: Option<Format>,
    /// The content the lobby deals from: bg alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    bg_content: Option<BgIds>,
    /// The shop as dealt: jlards alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    jlards_piles: Option<Vec<Pile>>,
    /// The pinned attempt's file: assault alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    assault_file: Option<AssaultFile>,
    /// The pinned run's file: run alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    run_file: Option<RunFile>,
    /// What the pinned run deals from, whole: run alone. Its seed shuffles the whole pool, so one more card
    /// in it would deal another run than the log was played on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    run_content: Option<RunContent>,
    /// The fuzz's endings channel (#1572): one plain and the co-op game alone. Skipped when false.
    #[serde(default, skip_serializing_if = "is_false")]
    endings: bool,
    /// Which ids left the catalog, and in which patch, or which change broke its log: a retired record is listed, not played or edited.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    retired: Option<String>,
}

fn is_false(flag: &bool) -> bool {
    !flag
}

type NamedRecord = (String, PerfRecord);

/// Every game the corpus plays, as `(kind, seed, endings)` (#8676).
fn wanted() -> Vec<(PerfKind, u32, bool)> {
    (PERF_SEED_FIRST..=PERF_SEED_LAST)
        .map(|seed| (PerfKind::Plain, seed, false))
        .chain(
            (PERF_HANDICAP_SEED_FIRST..=PERF_HANDICAP_SEED_LAST)
                .map(|seed| (PerfKind::Handicapped, seed, false)),
        )
        .chain([
            (PerfKind::RunStart, PERF_RUN_START_SEED, false),
            (PerfKind::Coop, PERF_COOP_SEED, false),
        ])
        .chain(shape_games().into_iter().map(|(kind, seed)| (kind, seed, false)))
        .chain((0..PERF_BG_LOBBIES).map(|seed| (PerfKind::Bg, seed, false)))
        .chain((0..PERF_JLARDS_GAMES).map(|seed| (PerfKind::Jlards, seed, false)))
        .chain([
            (PerfKind::Assault, PERF_ASSAULT_SEED, false),
            (PerfKind::Run, PERF_RUN_SEED, false),
        ])
        .chain([
            (PerfKind::Plain, PERF_SEED_FIRST, true),
            (PerfKind::Coop, PERF_COOP_ENDINGS_SEED, true),
        ])
        .collect()
}

/// A plain-seeded or handicapped game's streams, as `golden::spec_for_seed` names them: the game's, the
/// policy's and the mulligan order's (R265).
fn golden_streams(kind: PerfKind, seed: u32) -> (String, String, String) {
    if kind == PerfKind::Handicapped {
        (
            format!("jackioh-fuzz-handicap-{seed}"),
            format!("jackioh-fuzz-handicap-policy-{seed}"),
            format!("jackioh-fuzz-handicap-policy-order-{seed}"),
        )
    } else {
        (
            format!("jackioh-fuzz-{seed}"),
            format!("jackioh-fuzz-policy-{seed}"),
            format!("jackioh-fuzz-policy-order-{seed}"),
        )
    }
}

/// The 1v1 steps stream; the choice stream is never drawn (#8676).
fn endings_steps_stream(kind: PerfKind, seed: u32) -> String {
    if kind == PerfKind::Handicapped {
        format!("jackioh-fuzz-handicap-endings-steps-{seed}")
    } else {
        format!("jackioh-fuzz-endings-steps-{seed}")
    }
}

fn live_record(records: &[NamedRecord], kind: PerfKind, seed: u32, endings: bool) -> Option<&NamedRecord> {
    records.iter().find(|(_, record)| {
        record.retired.is_none() && record.kind == kind && record.seed == seed && record.endings == endings
    })
}

/// One line per problem with `record`: its shape, then its ids against the live catalog. Deck sizes and
/// handicaps are the engine's to refuse (`begin_game`).
fn lint_record(record: &PerfRecord) -> Vec<String> {
    let mut problems: Vec<String> = Vec::new();
    if !shipped_versions().contains(&record.catalog_version.as_str()) {
        problems.push(format!(
            "catalogVersion \"{}\" is no version in crates/cards/patches/patches.json",
            record.catalog_version
        ));
    }

    let kind = record.kind;
    let fields = [
        (
            "decks",
            record.decks.is_some(),
            !matches!(
                kind,
                PerfKind::Coop | PerfKind::Bg | PerfKind::Jlards | PerfKind::Assault | PerfKind::Run
            ),
        ),
        ("duosDecks", record.duos_decks.is_some(), kind == PerfKind::Coop),
        (
            "handicaps",
            record.handicaps.is_some(),
            matches!(kind, PerfKind::Handicapped | PerfKind::RunStart),
        ),
        (
            "deckMarks",
            record.deck_marks.is_some(),
            kind == PerfKind::RunStart,
        ),
        ("dealt", record.dealt.is_some(), kind == PerfKind::Dealt),
        (
            "lastBoards",
            record.last_boards.is_some(),
            kind == PerfKind::LastBoards,
        ),
        (
            "glitchBoards",
            record.glitch_boards.is_some(),
            kind == PerfKind::GlitchBoards,
        ),
        ("format", record.format.is_some(), kind == PerfKind::Format),
        ("bgContent", record.bg_content.is_some(), kind == PerfKind::Bg),
        (
            "jlardsPiles",
            record.jlards_piles.is_some(),
            kind == PerfKind::Jlards,
        ),
        (
            "assaultFile",
            record.assault_file.is_some(),
            kind == PerfKind::Assault,
        ),
        ("runFile", record.run_file.is_some(), kind == PerfKind::Run),
        ("runContent", record.run_content.is_some(), kind == PerfKind::Run),
    ];
    for (name, present, required) in fields {
        if required && !present {
            problems.push(format!("{} requires {name}", kind.as_str()));
        } else if present && !required {
            problems.push(format!("{} cannot set {name}", kind.as_str()));
        }
    }

    // #8676: only the two pinned variants take the endings channel.
    if record.endings && !matches!(kind, PerfKind::Plain | PerfKind::Coop) {
        problems.push(format!("{} cannot take the endings channel", kind.as_str()));
    }

    if kind == PerfKind::Format
        && let (Some(format), Some(slot)) = (record.format, shape_format(record.seed))
        && format != slot
    {
        problems.push(format!(
            "format seed {} is the {slot} game, not {format}'s: its format is the one at its slot of Format::ALL",
            record.seed
        ));
    }

    if kind == PerfKind::Assault
        && let Some(file) = &record.assault_file
        && (file.setup.date != PERF_ASSAULT_DATE || file.record.date != PERF_ASSAULT_DATE)
    {
        problems.push(format!(
            "assaultFile is the attempt of {} / {}, not of {PERF_ASSAULT_DATE}: the sample replays the pinned day's",
            file.setup.date, file.record.date
        ));
    }

    let live_bg = record.bg_content.as_ref().map(|_| BgIds::of(&bg_content()));
    let mut lists: Vec<(String, Vec<&str>)> = Vec::new();
    let mut gone: Vec<(&str, String)> = Vec::new();
    if let (Some(pinned), Some(live)) = (&record.bg_content, &live_bg) {
        for ((group, ids), (_, live)) in pinned.groups().into_iter().zip(live.groups()) {
            lists.push((
                format!("bgContent.{group}"),
                ids.iter().map(String::as_str).collect(),
            ));
            gone.extend(
                ids.iter()
                    .filter(|id| !live.contains(id))
                    .map(|id| (id.as_str(), format!("entry of the live Battlegrounds {group}"))),
            );
        }
    }
    if let Some(piles) = &record.jlards_piles {
        lists.push((
            "jlardsPiles".to_string(),
            piles.iter().map(|pile| pile.id.as_str()).collect(),
        ));
        for pile in piles.iter().filter(|pile| pile.id != pile.def_id) {
            problems.push(format!(
                "jlardsPiles sells \"{}\" as \"{}\": a pile's id is its card's",
                pile.def_id, pile.id
            ));
        }
    }
    for (name, ids) in lists {
        if ids.is_empty() {
            problems.push(format!("{name} is empty"));
        }
        let mut seen = BTreeSet::new();
        for id in ids {
            if !seen.insert(id) {
                problems.push(format!("{name} lists \"{id}\" twice"));
            }
        }
    }

    // The ids the live catalog no longer ships: deck and pile ids by the same lookup the live arm reports per id,
    // board ids as `create_game` freezes them (a fused id is no catalog key): a retired record is excused
    // only when one is gone.
    // A run's ids are its own `runContent`'s, never the live catalog's.
    let deck_ids = record
        .decks
        .iter()
        .flat_map(|(p1, p2)| [p1, p2])
        .chain(
            record
                .duos_decks
                .iter()
                .flat_map(|decks| [&decks.a1, &decks.a2, &decks.b1, &decks.b2]),
        )
        .flatten()
        .chain(record.jlards_piles.iter().flatten().map(|pile| &pile.def_id))
        .chain(record.assault_file.iter().flat_map(|file| &file.setup.deck))
        .map(String::as_str)
        .filter(|id| !CATALOG.contains_key(*id));
    let board_ids = [&record.last_boards, &record.glitch_boards]
        .into_iter()
        .flatten()
        .flat_map(|(first, second)| first.iter().chain(second))
        .map(|entry| entry.def_id.as_str())
        .filter(|id| !rebuildable_from_id(id, &CATALOG));
    gone.extend(
        deck_ids
            .chain(board_ids)
            .map(|id| (id, "catalog card".to_string())),
    );
    // A recorded log replays only under the rules it was played by. A gone id breaks it too, and is named above.
    let unfolded = if gone.is_empty() { fold_error(record) } else { None };
    match &record.retired {
        Some(why) if why.trim().is_empty() => {
            problems.push("retired is empty: say which ids left the catalog, and in which patch".to_string());
        }
        Some(_) => {
            if gone.is_empty() && unfolded.is_none() {
                let holds = if matches!(kind, PerfKind::Assault | PerfKind::Run) {
                    "its log still folds"
                } else {
                    "every id still resolves"
                };
                problems.push(format!("retired but {holds}: drop the marker"));
            }
        }
        None => {
            for (id, what) in gone {
                problems.push(format!(
                    "\"{id}\" names no {what}: mark the record retired (add \"retired\": \"<which ids, \
                     which patch>\"), never edit its decks or other pins, then run `cargo jackioh perf --pin` for its \
                     replacement"
                ));
            }
            if let Some(error) = unfolded {
                problems.push(format!(
                    "its log no longer folds ({error}): mark the record retired (add \"retired\": \"<which \
                     change>\"), never edit its pins, then run `cargo jackioh perf --pin` for its replacement"
                ));
            }
        }
    }
    problems
}

/// Why an Assault attempt's or a dungeon run's log no longer folds; `None` when it does, and for every other
/// kind, which records no log.
fn fold_error(record: &PerfRecord) -> Option<String> {
    if let Some(file) = &record.assault_file {
        return assault_day(&file.setup.date, &assault_catalog_content(registered_catalog()))
            .and_then(|day| assault_fold(file, &day))
            .err();
    }
    let (file, content) = record.run_file.as_ref().zip(record.run_content.as_ref())?;
    run_fold(file, content).err()
}

fn game_label(kind: PerfKind, seed: u32, endings: bool) -> String {
    if endings {
        format!("{} seed {seed} with the endings channel", kind.as_str())
    } else {
        format!("{} seed {seed}", kind.as_str())
    }
}

/// Every `.json` file of `dir`, sorted by name, parsed, with every problem found, one line each, led by the
/// file's name: a file that is no record, a record's lint, a live record of no game the PERF_* constants
/// name, and a second live record of one game.
fn read_corpus(dir: &Path) -> Result<(Vec<NamedRecord>, Vec<String>)> {
    let (records, mut problems) = crate::fuzz::read_named_records(dir, "perf record", lint_record)?;
    let wanted = wanted();
    for (at, (name, record)) in records.iter().enumerate() {
        if record.retired.is_some() {
            continue;
        }
        let (kind, seed, endings) = (record.kind, record.seed, record.endings);
        if !wanted.contains(&(kind, seed, endings)) {
            problems.push(format!(
                "{name}: {} is no game the PERF_* constants name: delete the file",
                game_label(kind, seed, endings)
            ));
        } else if live_record(&records[..at], kind, seed, endings).is_some() {
            problems.push(format!(
                "{name}: a second live record of {}: keep one",
                game_label(kind, seed, endings)
            ));
        }
    }
    Ok((records, problems))
}

struct Pinned {
    games: Vec<NamedRecord>,
    retired: Vec<String>,
}

impl Pinned {
    fn of(&self, kind: PerfKind) -> Vec<&PerfRecord> {
        self.games
            .iter()
            .filter(|(_, record)| record.kind == kind)
            .map(|(_, record)| record)
            .collect()
    }
}

fn pinned_games(dir: &Path) -> Result<Pinned> {
    let (records, mut problems) = read_corpus(dir)?;
    let mut games = Vec::new();
    for (kind, seed, endings) in wanted() {
        match live_record(&records, kind, seed, endings) {
            Some(game) => games.push(game.clone()),
            None => problems.push(format!(
                "no live record of {}: `cargo jackioh perf --pin` deals one",
                game_label(kind, seed, endings)
            )),
        }
    }
    if !problems.is_empty() {
        bail!(
            "perf-corpus ({}): {} problem(s):\n{}",
            dir.display(),
            problems.len(),
            problems.join("\n")
        );
    }
    let retired = records
        .iter()
        .filter(|(_, record)| record.retired.is_some())
        .map(|(name, _)| name.clone())
        .collect();
    Ok(Pinned { games, retired })
}

// Dealing: `perf --pin` alone reads the live pools

/// The run-start game's inputs: seed 1's fuzz decks, hero health, armor, an extra opening card and a mana
/// bonus, and a deck mark dealing each deck's first card Radiant with an upgrade.
fn run_start_inputs() -> PerfRecord {
    let decks = decks_for_seed_from(1, &SHIPPED_FUZZ_POOL);
    let mut handicaps = PerPlayerOpt::default();
    let mut marks = PerPlayerOpt::default();
    for player in PLAYER_IDS {
        let mut handicap = HUMAN_HANDICAP;
        handicap.hero_health = Some(35);
        handicap.hero_armor = Some(5);
        handicap.extra_opening_cards = 1;
        handicap.mana_bonus = 1;
        *handicaps.slot(player) = Some(handicap);
        *marks.slot(player) = Some(vec![DeckMark {
            index: 0,
            radiant: true,
            upgrades: 1,
        }]);
    }
    PerfRecord {
        decks: Some(decks),
        handicaps: Some(handicaps),
        deck_marks: Some(marks),
        ..unpinned(PerfKind::RunStart, PERF_RUN_START_SEED, false)
    }
}

fn unpinned(kind: PerfKind, seed: u32, endings: bool) -> PerfRecord {
    PerfRecord {
        kind,
        seed,
        catalog_version: CATALOG_VERSION.to_string(),
        decks: None,
        duos_decks: None,
        handicaps: None,
        deck_marks: None,
        dealt: None,
        last_boards: None,
        glitch_boards: None,
        format: None,
        bg_content: None,
        jlards_piles: None,
        assault_file: None,
        run_file: None,
        run_content: None,
        endings,
        retired: None,
    }
}

/// The Assault sample's pinned attempt: the `golden record --assault-date` shape (a Core deck winning
/// every level on fixed turns, no duel played) on the pinned day, from the live catalog's content.
fn deal_assault_file() -> Result<AssaultFile> {
    let content = assault_catalog_content(registered_catalog());
    let day = assault_day(PERF_ASSAULT_DATE, &content)
        .map_err(|error| anyhow!("perf --pin: assault day {PERF_ASSAULT_DATE}: {error}"))?;
    let setup = AssaultSetup {
        date: PERF_ASSAULT_DATE.to_string(),
        deck: (1..=DECK_SIZE).map(|n| format!("core-{n:03}")).collect(),
        source: AssaultDeckSource::Saved,
        start_level: 1,
        attempt: 1,
    };
    let record = AssaultRecord {
        date: PERF_ASSAULT_DATE.to_string(),
        best: 0,
        checkpoints: Vec::new(),
        attempts: 0,
        repelled_on: None,
    };
    let mut state = assault_create(&setup, &record, &day)
        .map_err(|error| anyhow!("perf --pin: the assault attempt does not begin: {error}"))?;
    let mut actions = Vec::new();
    while state.phase == AssaultPhase::Briefing {
        if actions.len() >= 4 * ASSAULT_LEVELS as usize {
            bail!("perf --pin: the assault attempt is past its last level at {actions:?}");
        }
        for action in [
            AssaultAction::Fight,
            AssaultAction::FightOver { won: true, turns: 10 },
        ] {
            state = assault_reduce(&state, &day, &action)
                .map_err(|error| anyhow!("perf --pin: the assault attempt refuses {action:?}: {error}"))?;
            actions.push(action);
        }
    }
    Ok(AssaultFile {
        version: CATALOG_VERSION.to_string(),
        setup,
        record,
        actions,
    })
}

/// How many steps the run deal may take before it is a fault: a full run is about a hundred.
const RUN_DEAL_STEPS: usize = 2000;

/// The deal's choice at `state`: a won fight's report, else the first action the run takes, so the pinned
/// file replays without re-rolling policy choices. Fights are reported, never played: the sample times the
/// reducers, not the AI.
fn deal_run_action(state: &RunState, content: &RunContent, seed: u32) -> Result<RunAction> {
    let mut candidates = Vec::new();
    match &state.phase {
        RunPhase::Fight => candidates.push(RunAction::FightOver {
            won: true,
            hp: run_max_hp(state, content),
            damage_dealt: 25,
            healing_done: 5,
            cards_drawn: 5,
            turns: 10,
        }),
        RunPhase::Map => {
            if let Some(col) = run_next_cols(state).first() {
                candidates.push(RunAction::Go { col: *col });
            }
        }
        RunPhase::Reward {
            artifact: Some(_), ..
        } => {
            candidates.push(RunAction::TakeArtifact { take: false });
        }
        RunPhase::Reward { .. } => candidates.push(RunAction::OpenPack { index: 0 }),
        RunPhase::Pack { cards, keep } => candidates.push(RunAction::Keep {
            cards: cards.iter().take(*keep).cloned().collect(),
        }),
        RunPhase::ExtractCard | RunPhase::ExtractArtifact => {
            candidates.push(RunAction::Extract { index: None });
        }
        RunPhase::Shop { .. } => candidates.push(RunAction::Leave),
        RunPhase::Campfire => candidates.push(RunAction::GainMaxHp),
        RunPhase::Event { id } => {
            let len = content
                .events
                .iter()
                .find(|event| &event.id == id)
                .ok_or_else(|| anyhow!("perf --pin: no event {id} in the content"))?
                .options
                .len();
            candidates.extend((0..len).map(|index| RunAction::Choose { index }));
        }
        RunPhase::Shrine { .. } => candidates.push(RunAction::Bless { index: None }),
        RunPhase::Won | RunPhase::Dead => bail!("perf --pin: the run is already over"),
    }
    for action in candidates {
        if run_reduce(state, content, &action).is_ok() {
            return Ok(action);
        }
    }
    bail!(
        "perf --pin: run seed {seed} is stuck at {}",
        run_phase_name(&state.phase)
    )
}

/// The phase's name, for the deal's fault.
fn run_phase_name(phase: &RunPhase) -> &'static str {
    match phase {
        RunPhase::Map => "map",
        RunPhase::Fight => "fight",
        RunPhase::Reward { .. } => "reward",
        RunPhase::Pack { .. } => "pack",
        RunPhase::ExtractCard => "extractCard",
        RunPhase::ExtractArtifact => "extractArtifact",
        RunPhase::Shop { .. } => "shop",
        RunPhase::Campfire => "campfire",
        RunPhase::Event { .. } => "event",
        RunPhase::Shrine { .. } => "shrine",
        RunPhase::Won => "won",
        RunPhase::Dead => "dead",
    }
}

/// The dungeon-run sample's pinned file: a full won run from `run_seed("perf-run-{seed}")` on `content`,
/// played by the deal's choices to its end, so the deal never moves the medians.
fn deal_run_file(seed: u32, content: &RunContent) -> Result<RunFile> {
    let setup = RunSetup {
        seed: run_seed(&format!("perf-run-{seed}")),
        starter: RUN_STARTER_CARDS[..RUN_STARTER_SIZE]
            .iter()
            .map(|id| (*id).to_string())
            .collect(),
        artifacts: Vec::new(),
        curses: Vec::new(),
    };
    let unlocks = RunUnlocks::default();
    let mut state = run_create(&setup, &unlocks, content)
        .map_err(|error| anyhow!("perf --pin: run seed {seed} does not begin: {error}"))?;
    let mut log = Vec::new();
    while !matches!(state.phase, RunPhase::Won | RunPhase::Dead) {
        if log.len() >= RUN_DEAL_STEPS {
            bail!("perf --pin: run seed {seed} is past {RUN_DEAL_STEPS} steps");
        }
        let action = deal_run_action(&state, content, seed)?;
        state = run_reduce(&state, content, &action)
            .map_err(|error| anyhow!("perf --pin: run seed {seed} refuses {action:?}: {error}"))?;
        log.push(action);
    }
    if state.phase != RunPhase::Won {
        bail!("perf --pin: run seed {seed} ends {:?}, not won", state.phase);
    }
    Ok(RunFile { setup, unlocks, log })
}

fn deal(kind: PerfKind, seed: u32, endings: bool) -> Result<PerfRecord> {
    Ok(match kind {
        PerfKind::Plain | PerfKind::Handicapped => {
            let spec = spec_for_seed(seed)?;
            PerfRecord {
                decks: Some(spec.decks),
                handicaps: spec.handicaps,
                ..unpinned(kind, seed, endings)
            }
        }
        PerfKind::RunStart => PerfRecord {
            seed,
            ..run_start_inputs()
        },
        PerfKind::Coop => PerfRecord {
            duos_decks: Some(duos_decks_for_seed_from(seed, &SHIPPED_FUZZ_POOL)),
            ..unpinned(kind, seed, endings)
        },
        PerfKind::Bg => PerfRecord {
            bg_content: Some(BgIds::of(&bg_content())),
            ..unpinned(kind, seed, endings)
        },
        PerfKind::Jlards => PerfRecord {
            jlards_piles: Some(dealt_piles(PERF_JLARDS_SEED, seed)),
            ..unpinned(kind, seed, endings)
        },
        PerfKind::Assault => PerfRecord {
            assault_file: Some(deal_assault_file()?),
            ..unpinned(kind, seed, endings)
        },
        PerfKind::Run => {
            let content = run_catalog_content(registered_catalog());
            PerfRecord {
                run_file: Some(deal_run_file(seed, &content)?),
                run_content: Some(content),
                ..unpinned(kind, seed, endings)
            }
        }
        PerfKind::Dealt | PerfKind::LastBoards | PerfKind::GlitchBoards | PerfKind::Format => {
            // The gate's own `GameSetup`, as `golden record --start/--format` builds it, from the shipped
            // pools (R1420) and the live board pools: the one deal from the live catalog.
            let start =
                Start {
                    kind: kind.start().unwrap_or_default(),
                    format: if kind == PerfKind::Format {
                        Some(shape_format(seed).ok_or_else(|| {
                            anyhow!("perf --pin: format seed {seed} is no slot of Format::ALL")
                        })?)
                    } else {
                        None
                    },
                    endings: false,
                };
            let spec = spec_for_start_from(seed, start, 0, &SHIPPED_FUZZ_POOL, &SHIPPED_HANDICAP_POOL)?;
            PerfRecord {
                decks: Some(spec.decks),
                dealt: spec.dealt,
                last_boards: spec.last_boards,
                glitch_boards: spec.glitch_boards,
                format: spec.format,
                ..unpinned(kind, seed, endings)
            }
        }
    })
}

/// A record's file: pretty JSON, but a run's content, whose pool is every deckable card, one row a line.
fn record_text(record: &PerfRecord) -> Result<String> {
    let Some(content) = &record.run_content else {
        return Ok(serde_json::to_string_pretty(record)? + "\n");
    };
    let mut text = serde_json::to_string_pretty(&PerfRecord {
        run_content: None,
        ..record.clone()
    })?;
    text.truncate(text.len() - "\n}".len());
    let mut lists = Vec::new();
    for (name, rows) in serde_json::to_value(content)?.as_object().into_iter().flatten() {
        let rows: Vec<String> = rows
            .as_array()
            .into_iter()
            .flatten()
            .map(Value::to_string)
            .collect();
        lists.push(format!(
            "    \"{name}\": [\n      {}\n    ]",
            rows.join(",\n      ")
        ));
    }
    Ok(format!(
        "{text},\n  \"runContent\": {{\n{}\n  }}\n}}\n",
        lists.join(",\n")
    ))
}

/// `perf --pin`: for each wanted game with no live record, its `deal`, written to the first free name of
/// `<kind>-<seed>-<catalogVersion>.json`, `…-2.json`, `…-3.json` and on. It never rewrites a file and
/// writes nothing while `dir` has a problem. Returns the names written.
fn pin(dir: &Path) -> Result<Vec<String>> {
    fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    let (records, problems) = read_corpus(dir)?;
    if !problems.is_empty() {
        bail!(
            "perf --pin: fix {} problem(s) first:\n{}",
            problems.len(),
            problems.join("\n")
        );
    }
    let mut written = Vec::new();
    for (kind, seed, endings) in wanted() {
        if live_record(&records, kind, seed, endings).is_some() {
            continue;
        }
        let record = deal(kind, seed, endings)?;
        let problems = lint_record(&record);
        if !problems.is_empty() {
            bail!(
                "perf --pin: the deal of {} does not lint clean:\n{}",
                game_label(kind, seed, endings),
                problems.join("\n")
            );
        }
        let stem = format!("{}-{seed}-{}", kind.as_str(), record.catalog_version);
        let name = (1u32..)
            .map(|n| {
                if n == 1 {
                    format!("{stem}.json")
                } else {
                    format!("{stem}-{n}.json")
                }
            })
            .find(|name| !dir.join(name).exists())
            .ok_or_else(|| anyhow!("perf --pin: no free name for {stem}"))?;
        let path = dir.join(&name);
        let mut file = fs::File::create_new(&path).with_context(|| format!("creating {}", path.display()))?;
        file.write_all(record_text(&record)?.as_bytes())
            .with_context(|| format!("writing {}", path.display()))?;
        written.push(name);
    }
    Ok(written)
}

// The corpus

fn hotseat_states() -> Result<Vec<GameState>> {
    let input: FoldArgs = serde_json::from_str(HOTSEAT)?;
    let begun = begin_game(&create_recorded_game(&CreateGameOptions {
        seed: input.seed.clone(),
        decks: input.decks.clone(),
        ..CreateGameOptions::default()
    }));
    if let Some(error) = begun.error {
        bail!("the hotseat fixture does not begin: {error}");
    }
    let mut states = vec![begun.state];
    for (n, action) in input.log.iter().enumerate() {
        let result = reduce(states.last().expect("the opening is in"), action);
        if let Some(error) = result.error {
            bail!("the hotseat fixture's action {n} is refused: {error}");
        }
        states.push(result.state);
    }
    let hash = states.last().map(hash_state).unwrap_or_default();
    if hash != HOTSEAT_HASH {
        bail!("the hotseat fixture folds to {hash}, not {HOTSEAT_HASH} (SURFACE §5.2)");
    }
    Ok(states)
}

/// One action the endings channel sent (#8676), timed on the state it met and the one it left.
struct ChannelStep<S, A> {
    before: S,
    action: A,
    after: S,
}

impl<S: Clone, A: Clone> ChannelStep<S, A> {
    fn duplicate(&self) -> Self {
        Self {
            before: self.before.clone(),
            action: self.action.clone(),
            after: self.after.clone(),
        }
    }
}

struct Played {
    seed: u32,
    input: FoldArgs,
    hash: String,
    /// The channel game flag (#8676).
    endings: bool,
    channel: Vec<ChannelStep<GameState, Action>>,
    /// For each growth measure (`fuzz::weigh`'s order), the first state that weighed the most by it:
    /// the weight, the step it followed (1-based) and the state.
    heaviest: [Option<(i64, usize, GameState)>; 3],
}

struct PlayStreams {
    policy: Rng,
    order: Rng,
    endings: Option<Rng>,
}

/// `golden::play_game`'s loop from a begun game (stopped at the game's end or STEP_CAP), seats answering
/// in the order `order` draws and acting as `policy` draws, with no hashing: `label` names the game in a
/// refusal, and each action's nonce is `<nonce>-<n>`. When `endings` is set the channel may send a
/// step's action in the policy's place (#1572).
fn play_out(
    seed: u32,
    label: &str,
    nonce: &str,
    mut state: GameState,
    mut input: FoldArgs,
    mut streams: PlayStreams,
) -> Result<Played> {
    let mut heaviest: [Option<(i64, usize, GameState)>; 3] = [None, None, None];
    let mut channel: Vec<ChannelStep<GameState, Action>> = Vec::new();

    while state.result.is_none() && input.log.len() < STEP_CAP {
        let n = input.log.len();
        let player = actor_of(&state, &mut streams.order);
        // The channel's send in the policy's place (SPEC §2.5, R79, R36, R269, R1127, R268).
        let sent = streams
            .endings
            .as_mut()
            .and_then(|rng| endings_action(&state, player, rng));
        let from_channel = sent.is_some();
        let (player, chosen) = if let Some(sent) = sent {
            sent
        } else {
            let chosen = choose_action(&state, player, &mut streams.policy).ok_or_else(|| {
                anyhow!(
                    "{label} step {n}: no legal action for {player} while the game is live (turn {}): R82 auto-ends \
                     a turn with nothing left to do, so this is a stall",
                    state.turn
                )
            })?;
            (player, chosen)
        };
        let action = Action::new(chosen, player, format!("{nonce}-{n}"));
        let result = reduce(&state, &action);
        if let Some(error) = result.error {
            bail!(
                "{label} step {n}: {} \"{}\" but reduce refused it: {error}",
                if from_channel {
                    "the endings channel sent"
                } else {
                    "legalActions offered"
                },
                action.action_type()
            );
        }
        if from_channel {
            channel.push(ChannelStep {
                before: state.clone(),
                action: action.clone(),
                after: result.state.clone(),
            });
        }
        input
            .log
            .push(jackioh_engine::subsystems::recorded(action, &result.state));
        for (kept, value) in heaviest.iter_mut().zip(weigh(&result.events, &result.state)) {
            if kept.as_ref().is_none_or(|(most, _, _)| value > *most) {
                *kept = Some((value, n + 1, result.state.clone()));
            }
        }
        state = result.state;
    }

    Ok(Played {
        seed,
        input,
        hash: hash_state(&state),
        endings: streams.endings.is_some(),
        channel,
        heaviest,
    })
}

fn play_seed(record: &PerfRecord) -> Result<Played> {
    let (game, policy_stream, order_stream) = golden_streams(record.kind, record.seed);
    let decks = record
        .decks
        .clone()
        .ok_or_else(|| anyhow!("perf-corpus: a {} record has no decks", record.kind.as_str()))?;
    let args = CreateGameArgs {
        seed: game.clone(),
        decks: decks.clone(),
        handicaps: record.handicaps.clone(),
        dealt: record.dealt.clone(),
        last_boards: record.last_boards.clone(),
        glitch_boards: record.glitch_boards.clone(),
        format: record.format,
        ..CreateGameArgs::default()
    };
    let begun = begin_game(&create_game(&args));
    if let Some(error) = begun.error {
        bail!("{game}: beginGame refused: {error}");
    }
    let policy = Rng::new(&policy_stream, 0);
    // R265: the stream that picks which seat answers first while both mulligans are open.
    let order = Rng::new(&order_stream, 0);
    let endings = record
        .endings
        .then(|| Rng::new(&endings_steps_stream(record.kind, record.seed), 0));
    let input = FoldArgs {
        seed: game.clone(),
        decks,
        handicaps: record.handicaps.clone(),
        dealt: record.dealt.clone(),
        last_boards: record.last_boards.clone(),
        glitch_boards: record.glitch_boards.clone(),
        format: record.format,
        ..FoldArgs::default()
    };
    play_out(
        record.seed,
        &game,
        "perf",
        begun.state,
        input,
        PlayStreams {
            policy,
            order,
            endings,
        },
    )
}

/// The run-start game (§15) on its record's pinned decks, handicaps and deck marks
/// (`run_start_inputs`).
fn play_run_start(record: &PerfRecord) -> Result<Played> {
    let missing = |field: &str| anyhow!("perf-corpus: a {} record has no {field}", record.kind.as_str());
    let decks = record.decks.clone().ok_or_else(|| missing("decks"))?;
    let handicaps = record.handicaps.clone().ok_or_else(|| missing("handicaps"))?;
    let marks = record.deck_marks.clone().ok_or_else(|| missing("deckMarks"))?;
    let options = CreateGameOptions {
        seed: "perf-run-start".to_string(),
        decks: decks.clone(),
        handicaps: Some(handicaps.clone()),
        deck_marks: Some(marks.clone()),
        ..CreateGameOptions::default()
    };
    let begun = begin_game(&create_recorded_game(&options));
    if let Some(error) = begun.error {
        bail!("perf-run-start: beginGame refused: {error}");
    }
    let policy = Rng::new("perf-run-start-policy", 0);
    let order = Rng::new("perf-run-start-order", 0);
    let input = FoldArgs {
        seed: "perf-run-start".to_string(),
        decks,
        handicaps: Some(handicaps),
        deck_marks: Some(marks),
        ..FoldArgs::default()
    };
    play_out(
        record.seed,
        "perf-run-start",
        "perf-run-start",
        begun.state,
        input,
        PlayStreams {
            policy,
            order,
            endings: None,
        },
    )
}

struct PlayedDuos {
    input: DuosReplayInput,
    hash: String,
    /// The channel game flag (#8676).
    endings: bool,
    channel: Vec<ChannelStep<DuosState, DuosAction>>,
    heaviest: [Option<(i64, usize, DuosState)>; 3],
}

fn play_coop_game(record: &PerfRecord) -> Result<PlayedDuos> {
    let seed = record.seed;
    let options = DuosCreateOptions {
        seed: format!("perf-duos-{seed}"),
        decks: record
            .duos_decks
            .clone()
            .ok_or_else(|| anyhow!("perf-corpus: a {} record has no duosDecks", record.kind.as_str()))?,
        ..DuosCreateOptions::default()
    };
    let begun = duos_begin(&duos_create(&options));
    let mut state = begun.state;
    let mut rng = Rng::new(&format!("perf-duos-policy-{seed}"), 0);
    // #8676: the channel's own stream (only it sends R84/B9/B10/B37/B38/R79/R1127).
    let mut endings = record
        .endings
        .then(|| Rng::new(&format!("jackioh-duos-fuzz-endings-steps-{seed}"), 0));
    let mut log: Vec<DuosAction> = Vec::new();
    let mut heaviest: [Option<(i64, usize, DuosState)>; 3] = [None, None, None];
    let mut channel: Vec<ChannelStep<DuosState, DuosAction>> = Vec::new();

    while log.len() < 200 && state.result.is_none() {
        let seats = duos_seats_to_act(&state);
        let sent = endings
            .as_mut()
            .and_then(|rng| duos_endings_action(&state, &seats, rng));
        let from_channel = sent.is_some();
        let (seat, body) = if let Some(sent) = sent {
            sent
        } else {
            let Some(&seat) = rng.pick(&seats) else { break };
            let actions: Vec<DuosActionBody> = duos_legal_actions(&state, seat)
                .into_iter()
                .filter(|action| match action {
                    DuosActionBody::Concede => false,
                    DuosActionBody::Duel { body } => !AI_SKIPPED_ACTIONS.contains(&body.action_type()),
                    DuosActionBody::Pass { .. } => true,
                })
                .collect();
            let Some(body) = rng.pick(&actions).cloned() else {
                break;
            };
            (seat, body)
        };
        let action = DuosAction {
            seat,
            nonce: format!("perf-duos-{seed}-{}", log.len()),
            body,
            judged: Vec::new(),
        };
        let result = duos_reduce(&state, &action);
        if let Some(error) = result.error {
            bail!(
                "perf duos step {}: {} but duos_reduce refused it: {error}",
                log.len(),
                if from_channel {
                    "the endings channel sent an action"
                } else {
                    "duos_legal_actions offered an action"
                }
            );
        }
        if from_channel {
            channel.push(ChannelStep {
                before: state.clone(),
                action: action.clone(),
                after: result.state.clone(),
            });
        }
        log.push(jackioh_engine::subsystems::recorded_duos(action, &result.state));
        for (kept, value) in heaviest.iter_mut().zip(weigh_duos(&result.events, &result.state)) {
            if kept.as_ref().is_none_or(|(most, _, _)| value > *most) {
                *kept = Some((value, log.len(), result.state.clone()));
            }
        }
        state = result.state;
    }

    Ok(PlayedDuos {
        input: DuosReplayInput { options, log },
        hash: duos_hash(&state),
        endings: endings.is_some(),
        channel,
        heaviest,
    })
}

fn take_heaviest(games: &[Played]) -> Vec<GameState> {
    let mut states = Vec::new();
    // Twins share a seed (#8676), so the flag joins the dedup key.
    let mut taken: Vec<(u32, bool, usize)> = Vec::new();
    for measure in 0..3 {
        let mut candidates: Vec<(i64, u32, bool, usize, &GameState)> = games
            .iter()
            .filter_map(|game| {
                game.heaviest[measure]
                    .as_ref()
                    .map(|(value, step, state)| (*value, game.seed, game.endings, *step, state))
            })
            .collect();
        candidates.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
        let mut added = 0;
        for (_, seed, endings, step, state) in candidates {
            if added == PERF_HEAVIEST_PER_MEASURE {
                break;
            }
            if taken.contains(&(seed, endings, step)) {
                continue;
            }
            taken.push((seed, endings, step));
            states.push(state.clone());
            added += 1;
        }
    }
    states
}

fn take_heaviest_duos(games: &[PlayedDuos]) -> Vec<DuosState> {
    let mut states = Vec::new();
    // Both co-op records share one seed, so the flag joins the key, as above.
    let mut taken: Vec<(bool, usize)> = Vec::new();
    for measure in 0..3 {
        let mut candidates: Vec<(i64, bool, usize, &DuosState)> = games
            .iter()
            .filter_map(|game| {
                game.heaviest[measure]
                    .as_ref()
                    .map(|(value, step, state)| (*value, game.endings, *step, state))
            })
            .collect();
        candidates.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
        let mut added = 0;
        for (_, endings, step, state) in candidates {
            if added == PERF_HEAVIEST_PER_MEASURE {
                break;
            }
            if taken.contains(&(endings, step)) {
                continue;
            }
            taken.push((endings, step));
            states.push(state.clone());
            added += 1;
        }
    }
    states
}

struct Corpus {
    states: Vec<GameState>,
    coop_states: Vec<DuosState>,
    hotseat: usize,
    wide: usize,
    plain: usize,
    handicapped: usize,
    run_start: usize,
    coop: usize,
    shapes: usize,
    /// The channel games played (#8676).
    endings: usize,
    /// The channel's 1v1 sends (#8676).
    channel_steps: Vec<ChannelStep<GameState, Action>>,
    coop_channel_steps: Vec<ChannelStep<DuosState, DuosAction>>,
    fold: FoldArgs,
    fold_seed: u32,
    fold_hash: String,
    duos_fold: DuosReplayInput,
    duos_fold_hash: String,
    /// Each lobby's seed and pinned content, and each Jlards game's seed and piles.
    lobbies: Vec<(u32, BgContent)>,
    jlards: Vec<(u32, Vec<Pile>)>,
    /// The Assault sample's day and pinned attempt.
    assault_day: AssaultDay,
    assault_file: AssaultFile,
    /// The dungeon-run sample's content and pinned file.
    run_content: RunContent,
    run_file: RunFile,
    games: Vec<String>,
    retired: Vec<String>,
}

fn corpus() -> Result<Corpus> {
    let pinned = pinned_games(Path::new(PERF_CORPUS_DIR))?;
    let only = |kind: PerfKind| {
        pinned
            .of(kind)
            .first()
            .copied()
            .ok_or_else(|| anyhow!("perf-corpus: no {} record", kind.as_str()))
    };
    let mut states = hotseat_states()?;
    let hotseat = states.len();
    let wide_boards = gate::wide_boards();
    let wide = wide_boards.len();
    states.extend(
        wide_boards
            .iter()
            .map(|(name, setup)| gate::wide_state(name, setup)),
    );

    let plain_games: Vec<Played> = pinned
        .of(PerfKind::Plain)
        .into_par_iter()
        .map(play_seed)
        .collect::<Result<Vec<_>>>()?;

    let handicapped_games: Vec<Played> = pinned
        .of(PerfKind::Handicapped)
        .into_par_iter()
        .map(play_seed)
        .collect::<Result<Vec<_>>>()?;

    let shape_games: Vec<Played> = pinned
        .games
        .iter()
        .map(|(_, record)| record)
        .filter(|record| record.kind.is_shape())
        .collect::<Vec<_>>()
        .into_par_iter()
        .map(play_seed)
        .collect::<Result<Vec<_>>>()?;

    let run_start_game = play_run_start(only(PerfKind::RunStart)?)?;

    let plain_states = take_heaviest(&plain_games);
    let plain = plain_states.len();
    states.extend(plain_states);

    let handicapped_states = take_heaviest(&handicapped_games);
    let handicapped = handicapped_states.len();
    states.extend(handicapped_states);

    let run_start_states = take_heaviest(std::slice::from_ref(&run_start_game));
    let run_start = run_start_states.len();
    states.extend(run_start_states);

    let shape_states = take_heaviest(&shape_games);
    let shapes = shape_states.len();
    states.extend(shape_states);

    let coop_games: Vec<PlayedDuos> = pinned
        .of(PerfKind::Coop)
        .into_par_iter()
        .map(play_coop_game)
        .collect::<Result<Vec<_>>>()?;
    let coop_states = take_heaviest_duos(&coop_games);
    let coop = coop_states.len();

    // The longest co-op game; the channel-off one wins a tie.
    let coop_game = coop_games
        .iter()
        .reduce(|best, game| {
            if game.input.log.len() > best.input.log.len()
                || (game.input.log.len() == best.input.log.len() && best.endings && !game.endings)
            {
                game
            } else {
                best
            }
        })
        .ok_or_else(|| anyhow!("perf-corpus: no co-op game was played"))?;

    let endings = pinned.games.iter().filter(|(_, record)| record.endings).count();
    // The heaviest states miss the channel, so its own sends are timed too.
    let channel_steps: Vec<ChannelStep<GameState, Action>> = plain_games
        .iter()
        .chain(&handicapped_games)
        .chain(&shape_games)
        .flat_map(|game| game.channel.iter().map(ChannelStep::duplicate))
        .collect();
    let coop_channel_steps: Vec<ChannelStep<DuosState, DuosAction>> = coop_games
        .iter()
        .flat_map(|game| game.channel.iter().map(ChannelStep::duplicate))
        .collect();

    // The longest 1v1 game, the lower seed on a tie (the channel-off twin comes first).
    let longest = plain_games
        .iter()
        .chain(&handicapped_games)
        .chain(std::slice::from_ref(&run_start_game))
        .chain(&shape_games)
        .reduce(|best, game| {
            if game.input.log.len() > best.input.log.len() {
                game
            } else {
                best
            }
        })
        .ok_or_else(|| anyhow!("no corpus game was played"))?;

    let live_bg = bg_content();
    let lobbies = pinned
        .of(PerfKind::Bg)
        .into_iter()
        .filter_map(|record| Some((record.seed, record.bg_content.as_ref()?)))
        .map(|(seed, ids)| Ok((seed, ids.cut(&live_bg)?)))
        .collect::<Result<Vec<_>>>()?;
    let jlards = pinned
        .of(PerfKind::Jlards)
        .into_iter()
        .filter_map(|record| Some((record.seed, record.jlards_piles.clone()?)))
        .collect();

    // `lint_record` has folded both files, so each timed pass only replays them.
    let assault_file = only(PerfKind::Assault)?
        .assault_file
        .clone()
        .ok_or_else(|| anyhow!("perf-corpus: an assault record has no assaultFile"))?;
    let assault_day = assault_day(
        &assault_file.setup.date,
        &assault_catalog_content(registered_catalog()),
    )
    .map_err(|error| anyhow!("the assault day: {error}"))?;
    let run_record = only(PerfKind::Run)?;
    let (run_file, run_content) = run_record
        .run_file
        .clone()
        .zip(run_record.run_content.clone())
        .ok_or_else(|| anyhow!("perf-corpus: a run record has no runFile or no runContent"))?;

    Ok(Corpus {
        states,
        coop_states,
        hotseat,
        wide,
        plain,
        handicapped,
        run_start,
        coop,
        shapes,
        endings,
        channel_steps,
        coop_channel_steps,
        fold: longest.input.clone(),
        fold_seed: longest.seed,
        fold_hash: longest.hash.clone(),
        duos_fold: coop_game.input.clone(),
        duos_fold_hash: coop_game.hash.clone(),
        lobbies,
        jlards,
        assault_day,
        assault_file,
        run_content,
        run_file,
        games: pinned.games.iter().map(|(name, _)| name.clone()).collect(),
        retired: pinned.retired,
    })
}

// The passes

#[derive(Default)]
struct Samples {
    reduce: Vec<f64>,
    view_for: Vec<f64>,
    combat_forecast: Vec<f64>,
    legal_actions: Vec<f64>,
    hash_state: Vec<f64>,
    fold: Vec<f64>,
    duos_reduce: Vec<f64>,
    duos_view_for: Vec<f64>,
    duos_combat_forecast: Vec<f64>,
    duos_legal_actions: Vec<f64>,
    duos_fold: Vec<f64>,
    battlegrounds: Vec<f64>,
    jlards: Vec<f64>,
    assault: Vec<f64>,
    run: Vec<f64>,
    forecast_attacks: usize,
    max_forecast_attacks: usize,
    duos_forecast_attacks: usize,
    max_duos_forecast_attacks: usize,
}

impl Samples {
    fn extend(&mut self, pass: Samples) {
        self.reduce.extend(pass.reduce);
        self.view_for.extend(pass.view_for);
        self.combat_forecast.extend(pass.combat_forecast);
        self.legal_actions.extend(pass.legal_actions);
        self.hash_state.extend(pass.hash_state);
        self.fold.extend(pass.fold);
        self.duos_reduce.extend(pass.duos_reduce);
        self.duos_view_for.extend(pass.duos_view_for);
        self.duos_combat_forecast.extend(pass.duos_combat_forecast);
        self.duos_legal_actions.extend(pass.duos_legal_actions);
        self.duos_fold.extend(pass.duos_fold);
        self.battlegrounds.extend(pass.battlegrounds);
        self.jlards.extend(pass.jlards);
        self.assault.extend(pass.assault);
        self.run.extend(pass.run);
        self.forecast_attacks += pass.forecast_attacks;
        self.max_forecast_attacks = self.max_forecast_attacks.max(pass.max_forecast_attacks);
        self.duos_forecast_attacks += pass.duos_forecast_attacks;
        self.max_duos_forecast_attacks = self.max_duos_forecast_attacks.max(pass.max_duos_forecast_attacks);
    }
}

/// Whether a seat has more to do than concede (#9558): most sampled seats wait, listing `Concede` alone in
/// about a microsecond, and would be the median. Not a length test: a Duos list drops an offered `Concede`.
fn has_choice(listed: &[ActionBody]) -> bool {
    listed.iter().any(|body| !matches!(body, ActionBody::Concede))
}

/// `has_choice`, for a Duos seat's list.
fn has_duos_choice(listed: &[DuosActionBody]) -> bool {
    listed.iter().any(|body| !matches!(body, DuosActionBody::Concede))
}

/// Files a seat's `took` seconds as microseconds, only when the seat has a choice.
fn keep_choice(samples: &mut Vec<f64>, choice: bool, took: f64) {
    if choice {
        samples.push(took * US_PER_SECOND);
    }
}

/// Times `seat`'s `legal_actions`; returns whether it has a choice, read once the clock has stopped.
fn timed_listing(samples: &mut Samples, state: &GameState, seat: PlayerId) -> bool {
    let (took, listed) = seconds_with_result(|| legal_actions(state, seat));
    let choice = has_choice(&listed);
    keep_choice(&mut samples.legal_actions, choice, took);
    choice
}

/// `timed_listing`, for a Duos seat.
fn timed_duos_listing(samples: &mut Samples, state: &DuosState, seat: DuosSeat) -> bool {
    let (took, listed) = seconds_with_result(|| duos_legal_actions(state, seat));
    let choice = has_duos_choice(&listed);
    keep_choice(&mut samples.duos_legal_actions, choice, took);
    choice
}

/// Each seat's listing, view and forecast on one 1v1 state; only the view counts a waiting seat.
fn time_seats(samples: &mut Samples, state: &GameState) {
    for seat in PLAYER_IDS {
        let choice = timed_listing(samples, state, seat);
        samples
            .view_for
            .push(seconds(|| view_for(state, seat)) * US_PER_SECOND);
        let (took, forecast) = seconds_with_result(|| combat_forecast(state, seat));
        keep_choice(&mut samples.combat_forecast, choice, took);
        let attacks = forecast.attacks.len();
        samples.forecast_attacks += attacks;
        samples.max_forecast_attacks = samples.max_forecast_attacks.max(attacks);
    }
}

/// `time_seats` for a Duos state. The Duos list decides for the forecast too: the duel's own holds
/// actions Duos refuses.
fn time_duos_seats(samples: &mut Samples, state: &DuosState) {
    for seat in DUOS_SEATS {
        let choice = timed_duos_listing(samples, state, seat);
        samples
            .duos_view_for
            .push(seconds(|| duos_view_for(state, seat)) * US_PER_SECOND);
        let (took, forecast) =
            seconds_with_result(|| combat_forecast(&state.duels[seat.duel()], seat.player()));
        keep_choice(&mut samples.duos_combat_forecast, choice, took);
        let attacks = forecast.attacks.len();
        samples.duos_forecast_attacks += attacks;
        samples.max_duos_forecast_attacks = samples.max_duos_forecast_attacks.max(attacks);
    }
}

/// Total seconds over total steps, so a longer lobby does not use up the budget.
fn bg_us_per_step(elapsed_secs: f64, steps: usize) -> f64 {
    elapsed_secs * US_PER_SECOND / steps.max(1) as f64
}

/// Total seconds over total actions, so a longer game does not use up the budget.
fn jlards_us_per_action(elapsed_secs: f64, actions: usize) -> f64 {
    elapsed_secs * US_PER_SECOND / actions.max(1) as f64
}

/// The games run in series, so the core count does not move the wall time.
fn timed_jlards_games(games: &[(u32, Vec<Pile>)]) -> Result<f64> {
    let started = Instant::now();
    let mut actions = 0usize;
    for (index, piles) in games {
        actions += perf_game(PERF_JLARDS_SEED, *index, piles)
            .map_err(anyhow::Error::msg)?
            .log
            .len();
    }
    Ok(jlards_us_per_action(started.elapsed().as_secs_f64(), actions))
}

/// Total seconds over total steps, so a longer attempt does not use up the budget.
fn assault_us_per_step(elapsed_secs: f64, steps: usize) -> f64 {
    elapsed_secs * US_PER_SECOND / steps.max(1) as f64
}

/// Total seconds over total steps, so a longer run does not use up the budget.
fn run_us_per_step(elapsed_secs: f64, steps: usize) -> f64 {
    elapsed_secs * US_PER_SECOND / steps.max(1) as f64
}

/// The pinned attempt's steps through `assault_reduce`, then its fold to the same end: the sample is
/// the steps' time alone, so the hash-check costs no budget.
fn timed_assault_attempt(day: &AssaultDay, file: &AssaultFile) -> Result<f64> {
    let started = Instant::now();
    let mut state = assault_create(&file.setup, &file.record, day)
        .map_err(|error| anyhow!("the assault attempt does not begin: {error}"))?;
    for (step, action) in file.actions.iter().enumerate() {
        state = std::hint::black_box(assault_reduce(&state, day, action))
            .map_err(|error| anyhow!("the assault attempt refuses its step {step}: {error}"))?;
    }
    let sample = assault_us_per_step(started.elapsed().as_secs_f64(), file.actions.len());
    let folded =
        assault_fold(file, day).map_err(|error| anyhow!("the assault file does not fold: {error}"))?;
    if folded != state {
        bail!("the assault fold reaches another end than the timed replay");
    }
    Ok(sample)
}

/// The pinned run's log through `run_reduce`, then its fold to the same end: the sample is the log's
/// time alone, so the hash-check costs no budget.
fn timed_run(content: &RunContent, file: &RunFile) -> Result<f64> {
    let started = Instant::now();
    let mut state = run_create(&file.setup, &file.unlocks, content)
        .map_err(|error| anyhow!("the run does not begin: {error}"))?;
    for (step, action) in file.log.iter().enumerate() {
        state = std::hint::black_box(run_reduce(&state, content, action))
            .map_err(|error| anyhow!("the run refuses its step {step}: {error}"))?;
    }
    let sample = run_us_per_step(started.elapsed().as_secs_f64(), file.log.len());
    let folded = run_fold(file, content).map_err(|error| anyhow!("the run file does not fold: {error}"))?;
    if folded != state {
        bail!("the run fold reaches another end than the timed replay");
    }
    Ok(sample)
}

/// The lobbies run in series, so the core count does not move the wall time.
fn timed_bg_lobbies(lobbies: &[(u32, BgContent)]) -> Result<f64> {
    let started = Instant::now();
    let mut steps = 0usize;
    for (index, content) in lobbies {
        steps += perf_lobby_steps(content, PERF_BG_SEED, *index)
            .map_err(|error| anyhow!("battlegrounds lobby {index} ({PERF_BG_SEED}-{index}): {error}"))?;
    }
    Ok(bg_us_per_step(started.elapsed().as_secs_f64(), steps))
}

/// One pass: each state (`time_seats`, `hash_state`, `reduce` of `kept`'s actions) and the fold, then
/// Duos, then the lobbies, the Jlards games, the Assault attempt and the dungeon run unless `smoke`.
fn timed_pass(
    corpus: &Corpus,
    kept: &[Vec<Action>],
    duos_kept: &[Vec<DuosAction>],
    smoke: bool,
) -> Result<Samples> {
    let mut samples = Samples::default();
    for (state, actions) in corpus.states.iter().zip(kept) {
        time_seats(&mut samples, state);
        samples
            .hash_state
            .push(seconds(|| hash_state(state)) * US_PER_SECOND);
        for action in actions {
            samples
                .reduce
                .push(seconds(|| reduce(state, action)) * US_PER_SECOND);
        }
    }

    // #8676: each channel send through `reduce`, then the state it left through `legal_actions`, `view_for`.
    for step in &corpus.channel_steps {
        samples
            .reduce
            .push(seconds(|| reduce(&step.before, &step.action)) * US_PER_SECOND);
        if step.after.result.is_none() {
            for seat in PLAYER_IDS {
                timed_listing(&mut samples, &step.after, seat);
                samples
                    .view_for
                    .push(seconds(|| view_for(&step.after, seat)) * US_PER_SECOND);
            }
        }
    }

    let started = Instant::now();
    let folded = std::hint::black_box(fold(&corpus.fold));
    let hash = std::hint::black_box(hash_state(&folded.state));
    samples.fold.push(fold_us_per_action(
        started.elapsed().as_secs_f64(),
        corpus.fold.log.len(),
    ));
    if let Some(first) = folded.errors.first() {
        bail!(
            "the fold of fuzz seed {} refused {} action(s); first at nonce \"{}\": {}",
            corpus.fold_seed,
            folded.errors.len(),
            first.nonce,
            first.error
        );
    }
    if hash != corpus.fold_hash {
        bail!(
            "the fold of fuzz seed {} reaches {hash}, not the live game's {}",
            corpus.fold_seed,
            corpus.fold_hash
        );
    }

    for (state, actions) in corpus.coop_states.iter().zip(duos_kept) {
        time_duos_seats(&mut samples, state);
        for action in actions {
            samples
                .duos_reduce
                .push(seconds(|| duos_reduce(state, action)) * US_PER_SECOND);
        }
    }

    for step in &corpus.coop_channel_steps {
        samples
            .duos_reduce
            .push(seconds(|| duos_reduce(&step.before, &step.action)) * US_PER_SECOND);
        if step.after.result.is_none() {
            for seat in DUOS_SEATS {
                timed_duos_listing(&mut samples, &step.after, seat);
                samples
                    .duos_view_for
                    .push(seconds(|| duos_view_for(&step.after, seat)) * US_PER_SECOND);
            }
        }
    }

    let started = Instant::now();
    let duos_folded = std::hint::black_box(duos_fold(&corpus.duos_fold));
    samples.duos_fold.push(fold_us_per_action(
        started.elapsed().as_secs_f64(),
        corpus.duos_fold.log.len(),
    ));
    if let Some(at) = duos_folded.refused_at {
        bail!("the fold of duos co-op game refused action at index {at}");
    }
    if duos_folded.hash != corpus.duos_fold_hash {
        bail!(
            "the fold of duos co-op game reaches {}, not the live game's {}",
            duos_folded.hash,
            corpus.duos_fold_hash
        );
    }

    if !smoke {
        samples.battlegrounds.push(timed_bg_lobbies(&corpus.lobbies)?);
        samples.jlards.push(timed_jlards_games(&corpus.jlards)?);
        samples
            .assault
            .push(timed_assault_attempt(&corpus.assault_day, &corpus.assault_file)?);
        samples
            .run
            .push(timed_run(&corpus.run_content, &corpus.run_file)?);
    }

    Ok(samples)
}

/// One measure's row of the report.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    measure: &'static str,
    unit: &'static str,
    samples: usize,
    median: f64,
    p95: f64,
    budget: f64,
    #[serde(skip)]
    budget_name: &'static str,
    /// Whether the measure is a time (`Measure::needs_clock`), which `--smoke` does not judge.
    #[serde(skip)]
    needs_clock: bool,
}

fn row(measure: Measure, mut samples: Vec<f64>) -> Result<Row> {
    if samples.is_empty() {
        bail!("perf: no sample of {}", measure.name());
    }
    samples.sort_by(f64::total_cmp);
    let (budget, budget_name) = measure.budget();
    Ok(Row {
        measure: measure.name(),
        unit: measure.unit(),
        samples: samples.len(),
        median: nearest_rank(&samples, MEDIAN),
        p95: nearest_rank(&samples, P95),
        budget,
        budget_name,
        needs_clock: measure.needs_clock(),
    })
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct CorpusCounts {
    states: usize,
    hotseat: usize,
    wide: usize,
    plain: usize,
    handicapped: usize,
    run_start: usize,
    coop: usize,
    /// The states taken from the dealt, last-boards, Glitch-boards and format games (#8182).
    shapes: usize,
    /// The channel games played (#8676).
    endings: usize,
    /// The channel's 1v1 sends timed, and its Duos sends (#8676).
    endings_steps: usize,
    endings_coop_steps: usize,
    /// The Assault attempt's steps and the dungeon run's log timed each pass (#10919).
    assault_steps: usize,
    run_steps: usize,
    forecast_attacks: usize,
    max_forecast_attacks: usize,
    duos_forecast_attacks: usize,
    max_duos_forecast_attacks: usize,
    /// The golden seeds whose games were played, first and last.
    seeds: [u32; 2],
    /// The pinned games' records played (`perf-corpus/`), by file name, in play order.
    games: Vec<String>,
    /// The retired records, listed and not played.
    retired: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct FoldInfo {
    /// The golden seed of the game folded.
    seed: u32,
    actions: usize,
    passes: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct DuosFoldInfo {
    actions: usize,
    passes: usize,
}

/// What `perf` measured, as the table prints it and `--json` emits it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    profile: &'static str,
    smoke: bool,
    passes: usize,
    corpus: CorpusCounts,
    fold: FoldInfo,
    duos_fold: DuosFoldInfo,
    measures: Vec<Row>,
    /// One message per median past its budget; under `--smoke`, only the work measure is judged.
    failures: Vec<String>,
}

fn reported(smoke: bool) -> Vec<Measure> {
    MEASURES
        .into_iter()
        .filter(|measure| {
            !smoke
                || (*measure != Measure::Battlegrounds
                    && *measure != Measure::Jlards
                    && *measure != Measure::Assault
                    && *measure != Measure::Run)
        })
        .collect()
}

fn measure(smoke: bool) -> Result<Report> {
    let corpus = corpus()?;
    let passes = if smoke { 1 } else { PERF_PASSES };
    let warmups = if smoke { 0 } else { PERF_WARMUP_PASSES };

    let kept: Vec<Vec<Action>> = corpus
        .states
        .iter()
        .map(|state| {
            PLAYER_IDS
                .into_iter()
                .flat_map(|seat| {
                    let listed = legal_actions(state, seat);
                    spread(listed.len(), PERF_ACTIONS_PER_SEAT)
                        .into_iter()
                        .map(|i| Action::new(listed[i].clone(), seat, format!("perf-timed-{i}")))
                        .collect::<Vec<_>>()
                })
                .collect()
        })
        .collect();

    let duos_kept: Vec<Vec<DuosAction>> = corpus
        .coop_states
        .iter()
        .map(|state| {
            DUOS_SEATS
                .into_iter()
                .flat_map(|seat| {
                    let listed = duos_legal_actions(state, seat);
                    spread(listed.len(), PERF_ACTIONS_PER_SEAT)
                        .into_iter()
                        .map(|i| DuosAction {
                            seat,
                            nonce: format!("perf-duos-timed-{seat}-{i}"),
                            body: listed[i].clone(),
                            judged: Vec::new(),
                        })
                        .collect::<Vec<_>>()
                })
                .collect()
        })
        .collect();

    for _ in 0..warmups {
        timed_pass(&corpus, &kept, &duos_kept, smoke)?;
    }
    let mut samples = Samples::default();
    for _ in 0..passes {
        samples.extend(timed_pass(&corpus, &kept, &duos_kept, smoke)?);
    }

    let mut bytes = Vec::new();
    for state in &corpus.states {
        for seat in PLAYER_IDS {
            bytes.push(serde_json::to_string(&view_for(state, seat))?.len() as f64);
        }
    }

    let measures = reported(smoke)
        .into_iter()
        .map(|measure| {
            let taken = match measure {
                Measure::Reduce => std::mem::take(&mut samples.reduce),
                Measure::ViewFor => std::mem::take(&mut samples.view_for),
                Measure::CombatForecast => std::mem::take(&mut samples.combat_forecast),
                Measure::LegalActions => std::mem::take(&mut samples.legal_actions),
                Measure::HashState => std::mem::take(&mut samples.hash_state),
                Measure::Fold => std::mem::take(&mut samples.fold),
                Measure::DuosReduce => std::mem::take(&mut samples.duos_reduce),
                Measure::DuosViewFor => std::mem::take(&mut samples.duos_view_for),
                Measure::DuosCombatForecast => std::mem::take(&mut samples.duos_combat_forecast),
                Measure::DuosLegalActions => std::mem::take(&mut samples.duos_legal_actions),
                Measure::DuosFold => std::mem::take(&mut samples.duos_fold),
                Measure::ViewForBytes => std::mem::take(&mut bytes),
                Measure::Battlegrounds => std::mem::take(&mut samples.battlegrounds),
                Measure::Jlards => std::mem::take(&mut samples.jlards),
                Measure::Assault => std::mem::take(&mut samples.assault),
                Measure::Run => std::mem::take(&mut samples.run),
            };
            row(measure, taken)
        })
        .collect::<Result<Vec<_>>>()?;
    let failures = if smoke {
        judge_smoke(&measures)
    } else {
        judge(&measures)
    };
    Ok(Report {
        profile: PROFILE,
        smoke,
        passes,
        corpus: CorpusCounts {
            states: corpus.states.len() + corpus.coop_states.len(),
            hotseat: corpus.hotseat,
            wide: corpus.wide,
            plain: corpus.plain,
            handicapped: corpus.handicapped,
            run_start: corpus.run_start,
            coop: corpus.coop,
            shapes: corpus.shapes,
            endings: corpus.endings,
            endings_steps: corpus.channel_steps.len(),
            endings_coop_steps: corpus.coop_channel_steps.len(),
            assault_steps: corpus.assault_file.actions.len(),
            run_steps: corpus.run_file.log.len(),
            forecast_attacks: samples.forecast_attacks / passes,
            max_forecast_attacks: samples.max_forecast_attacks,
            duos_forecast_attacks: samples.duos_forecast_attacks / passes,
            max_duos_forecast_attacks: samples.max_duos_forecast_attacks,
            seeds: [PERF_SEED_FIRST, PERF_SEED_LAST],
            games: corpus.games.clone(),
            retired: corpus.retired.clone(),
        },
        fold: FoldInfo {
            seed: corpus.fold_seed,
            actions: corpus.fold.log.len(),
            passes,
        },
        duos_fold: DuosFoldInfo {
            actions: corpus.duos_fold.log.len(),
            passes,
        },
        measures,
        failures,
    })
}

// The verdict and the table

/// One message per row whose median is past its budget: the measure, median, p95 and the budget's value
/// and constant.
fn judge(rows: &[Row]) -> Vec<String> {
    rows.iter()
        .filter(|row| row.median > row.budget)
        .map(|row| {
            let Row {
                measure,
                unit,
                median,
                p95,
                budget,
                budget_name,
                ..
            } = row;
            format!(
                "{measure}: median {median:.1} {unit}, p95 {p95:.1} {unit}, over its budget of {budget:.1} {unit} ({budget_name})"
            )
        })
        .collect()
}

/// `--smoke`'s verdict: `judge` over the rows that need no clock, the one work measure.
fn judge_smoke(rows: &[Row]) -> Vec<String> {
    let unclocked: Vec<Row> = rows.iter().filter(|row| !row.needs_clock).cloned().collect();
    judge(&unclocked)
}

/// The report as one table: a line saying what was measured, then measure, unit, median, p95 and budget.
fn perf_table(report: &Report) -> String {
    let corpus = &report.corpus;
    let mut out = format!(
        "perf: {} profile, {} timed pass(es) over {} states ({} hotseat, {} wide, {} plain, {} handicapped, {} run-start, {} co-op, {} shaped) from {} pinned games ({} retired, {} endings-channel games: {} 1v1 and {} co-op sends timed); forecast: {} attacks (max {}); duos forecast: {} attacks (max {}); fold: fuzz seed {}, {} actions; duos fold: {} actions",
        report.profile,
        report.passes,
        corpus.states,
        corpus.hotseat,
        corpus.wide,
        corpus.plain,
        corpus.handicapped,
        corpus.run_start,
        corpus.coop,
        corpus.shapes,
        corpus.games.len(),
        corpus.retired.len(),
        corpus.endings,
        corpus.endings_steps,
        corpus.endings_coop_steps,
        corpus.forecast_attacks,
        corpus.max_forecast_attacks,
        corpus.duos_forecast_attacks,
        corpus.max_duos_forecast_attacks,
        report.fold.seed,
        report.fold.actions,
        report.duos_fold.actions,
    );
    if report.smoke {
        out.push_str("; smoke: work budget judged, clock budgets not");
    }
    out.push('\n');
    let _ = writeln!(
        out,
        "{:<21} {:<5} {:>12} {:>12} {:>12}",
        "measure", "unit", "median", "p95", "budget"
    );
    for row in &report.measures {
        let _ = writeln!(
            out,
            "{:<21} {:<5} {:>12.1} {:>12.1} {:>12.1}",
            row.measure, row.unit, row.median, row.p95, row.budget
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use indexmap::IndexSet;

    use jackioh_engine::jlards::PileKind;
    use jackioh_engine::{LastBoardEntry, Phase};
    use jackioh_run::battlegrounds::BgEffect;

    use super::*;

    /// A fresh, empty directory of this process's own.
    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("jackioh-perf-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("a scratch directory");
        dir
    }

    fn write(dir: &Path, name: &str, record: &PerfRecord) {
        let text = record_text(record).expect("a record serializes");
        fs::write(dir.join(name), text).expect("the record is written");
    }

    /// Every file of `dir` and its bytes, sorted by name.
    fn files(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        let mut paths: Vec<PathBuf> = fs::read_dir(dir)
            .expect("the directory reads")
            .map(|entry| entry.expect("an entry").path())
            .collect();
        paths.sort();
        paths
            .into_iter()
            .map(|path| {
                let bytes = fs::read(&path).expect("the file reads");
                (path, bytes)
            })
            .collect()
    }

    fn dealt(kind: PerfKind, seed: u32, endings: bool) -> PerfRecord {
        deal(kind, seed, endings).unwrap_or_else(|error| panic!("{error:#}"))
    }

    fn kinds_and_seeds(pinned: &Pinned) -> Vec<(PerfKind, u32, bool)> {
        pinned
            .games
            .iter()
            .map(|(_, record)| (record.kind, record.seed, record.endings))
            .collect()
    }

    #[test]
    fn every_dealt_record_lints_clean_and_round_trips() {
        register_all();
        let games = wanted();
        let plain = PERF_SEED_LAST - PERF_SEED_FIRST + 1;
        let handicapped = PERF_HANDICAP_SEED_LAST - PERF_HANDICAP_SEED_FIRST + 1;
        assert_eq!(
            games.len(),
            (plain + handicapped) as usize
                + 2
                + PerfKind::SHAPE_STARTS as usize
                + Format::ALL.len()
                + 2
                + (PERF_BG_LOBBIES + PERF_JLARDS_GAMES) as usize
                + 2,
            "{games:?}"
        );
        assert_eq!(games[games.len() - 2], (PerfKind::Plain, PERF_SEED_FIRST, true));
        assert_eq!(
            games[games.len() - 1],
            (PerfKind::Coop, PERF_COOP_ENDINGS_SEED, true)
        );
        for (kind, seed, endings) in games {
            let record = dealt(kind, seed, endings);
            assert_eq!(record.endings, endings, "{kind:?} seed {seed}");
            assert_eq!(lint_record(&record), Vec::<String>::new(), "{kind:?} seed {seed}");
            let text = record_text(&record).expect("a record serializes");
            let value: serde_json::Value = serde_json::from_str(&text).expect("a record parses to JSON");
            assert_eq!(value.get("endings").is_some(), endings, "{kind:?} seed {seed}");
            let back: PerfRecord = serde_json::from_str(&text).expect("a record parses");
            assert_eq!(back, record, "{kind:?} seed {seed}");
        }
        for kind in [
            PerfKind::Plain,
            PerfKind::Handicapped,
            PerfKind::RunStart,
            PerfKind::Coop,
            PerfKind::Dealt,
            PerfKind::LastBoards,
            PerfKind::GlitchBoards,
            PerfKind::Format,
            PerfKind::Bg,
            PerfKind::Jlards,
            PerfKind::Assault,
            PerfKind::Run,
        ] {
            assert_eq!(
                serde_json::to_value(kind).expect("a kind serializes"),
                kind.as_str()
            );
        }
        let mut found = serde_json::to_value(dealt(PerfKind::Plain, PERF_SEED_FIRST, false))
            .expect("a record serializes");
        found["found"] = "a fuzz record's key".into();
        let error = serde_json::from_value::<PerfRecord>(found).expect_err("an unknown key is refused");
        assert!(error.to_string().contains("unknown field `found`"), "{error}");
    }

    #[test]
    fn the_streams_are_the_golden_seeds() {
        register_all();
        for (kind, seed) in [
            (PerfKind::Plain, PERF_SEED_FIRST),
            (PerfKind::Plain, PERF_SEED_LAST),
            (PerfKind::Handicapped, PERF_HANDICAP_SEED_FIRST),
            (PerfKind::Handicapped, PERF_HANDICAP_SEED_LAST),
        ] {
            let spec = spec_for_seed(seed).unwrap_or_else(|error| panic!("{error:#}"));
            assert_eq!(golden_streams(kind, seed), (spec.seed, spec.policy, spec.order));
            let record = dealt(kind, seed, false);
            assert_eq!(record.decks, Some(spec.decks), "{kind:?} seed {seed}");
            assert_eq!(record.handicaps, spec.handicaps, "{kind:?} seed {seed}");
        }
    }

    #[test]
    fn the_endings_steps_streams_match_the_fuzz_waves() {
        assert_eq!(
            endings_steps_stream(PerfKind::Plain, 7),
            "jackioh-fuzz-endings-steps-7"
        );
        assert_eq!(
            endings_steps_stream(PerfKind::Handicapped, 7),
            "jackioh-fuzz-handicap-endings-steps-7"
        );
    }

    /// Log actions only the channel sends, either wave (the policies refuse them).
    fn is_channel_only(body: &ActionBody) -> bool {
        matches!(
            body,
            ActionBody::Concede
                | ActionBody::OfferDraw
                | ActionBody::AnswerDraw { .. }
                | ActionBody::Emote { .. }
                | ActionBody::DisconnectExpired { .. }
                | ActionBody::CeilingReached
        )
    }

    fn is_duos_channel_only(body: &DuosActionBody) -> bool {
        match body {
            DuosActionBody::Concede => true,
            DuosActionBody::Duel { body } => is_channel_only(body),
            _ => false,
        }
    }

    #[test]
    fn endings_records_play_the_channel() {
        register_all();
        let pinned = pinned_games(Path::new(PERF_CORPUS_DIR)).unwrap_or_else(|error| panic!("{error:#}"));
        // Twins share all but the steps stream.
        let twins = |kind: PerfKind| {
            let mut records = pinned.games.iter().map(|(_, record)| record);
            let on = records
                .find(|record| record.kind == kind && record.endings)
                .unwrap_or_else(|| panic!("{kind:?}: an endings record"))
                .clone();
            let off = PerfRecord {
                endings: false,
                ..on.clone()
            };
            (on, off)
        };
        let (on, off) = twins(PerfKind::Plain);
        let off_played = play_seed(&off).unwrap_or_else(|error| panic!("{error:#}"));
        let played = play_seed(&on).unwrap_or_else(|error| panic!("{error:#}"));
        assert!(!played.input.log.is_empty());
        assert_ne!(played.hash, off_played.hash);
        assert!(
            played
                .input
                .log
                .iter()
                .any(|action| is_channel_only(&action.body)),
            "no channel-only action in {} steps",
            played.input.log.len()
        );
        assert!(!played.channel.is_empty() && off_played.channel.is_empty());
        assert!(played.channel.iter().all(|step| step.before != step.after));
        let folded = fold(&played.input);
        assert!(folded.errors.is_empty(), "{:?}", folded.errors.first());
        assert_eq!(hash_state(&folded.state), played.hash);

        let (on, off) = twins(PerfKind::Coop);
        let played = play_coop_game(&on).unwrap_or_else(|error| panic!("{error:#}"));
        let off_played = play_coop_game(&off).unwrap_or_else(|error| panic!("{error:#}"));
        assert!(
            played
                .input
                .log
                .iter()
                .any(|action| is_duos_channel_only(&action.body)),
            "no channel-only action in {} steps",
            played.input.log.len()
        );
        assert_ne!(played.hash, off_played.hash);
        assert!(!played.channel.is_empty() && off_played.channel.is_empty());
        let folded = duos_fold(&played.input);
        assert!(folded.refused_at.is_none(), "{:?}", folded.refused_at);
        assert_eq!(folded.hash, played.hash);
    }

    #[test]
    fn a_record_plays_its_pinned_decks_whatever_cards_join_the_live_pool() {
        register_all();
        // The pool before its last cards landed: the grown pool re-deals seed 1.
        const EXTRA_CARDS: usize = 3;
        let before = &SHIPPED_FUZZ_POOL[..SHIPPED_FUZZ_POOL.len() - EXTRA_CARDS];
        let record = PerfRecord {
            decks: Some(decks_for_seed_from(PERF_SEED_FIRST, before)),
            ..dealt(PerfKind::Plain, PERF_SEED_FIRST, false)
        };
        assert_eq!(lint_record(&record), Vec::<String>::new());
        let live = spec_for_seed(PERF_SEED_FIRST).unwrap_or_else(|error| panic!("{error:#}"));
        assert_ne!(record.decks.as_ref(), Some(&live.decks));

        let played = play_seed(&record).unwrap_or_else(|error| panic!("{error:#}"));
        assert_eq!(Some(&played.input.decks), record.decks.as_ref());
        assert_eq!(played.input.seed, live.seed);
        assert!(!played.input.log.is_empty());
        let folded = fold(&played.input);
        assert!(folded.errors.is_empty(), "{:?}", folded.errors.first());
        assert_eq!(hash_state(&folded.state), played.hash);
    }

    #[test]
    fn a_record_naming_a_removed_id_is_told_to_add_the_retired_marker() {
        register_all();
        let dir = scratch("removed");
        let mut record = dealt(PerfKind::Plain, PERF_SEED_FIRST, false);
        if let Some((p1, _)) = record.decks.as_mut() {
            p1[0] = "core-gone".to_string();
        }
        let name = format!("plain-{PERF_SEED_FIRST}-{CATALOG_VERSION}.json");
        write(&dir, &name, &record);
        let (records, problems) = read_corpus(&dir).unwrap_or_else(|error| panic!("{error:#}"));
        assert_eq!(records.len(), 1);
        assert_eq!(problems.len(), 1, "{problems:#?}");
        assert!(problems[0].starts_with(&format!("{name}: ")), "{problems:#?}");
        for needed in [
            "\"core-gone\" names no catalog card",
            "add \"retired\": \"<which ids, which patch>\"",
            "never edit its decks",
            "cargo jackioh perf --pin",
        ] {
            assert!(problems[0].contains(needed), "{problems:#?} lacks {needed:?}");
        }
        let Err(error) = pinned_games(&dir) else {
            panic!("a record naming a removed id must fail the corpus");
        };
        assert!(
            format!("{error:#}").contains("\"core-gone\" names no catalog card"),
            "{error:#}"
        );

        let retired = PerfRecord {
            retired: Some("core-gone left the catalog in a test's patch".to_string()),
            ..record.clone()
        };
        assert_eq!(lint_record(&retired), Vec::<String>::new());
        let blank = PerfRecord {
            retired: Some("  ".to_string()),
            ..record
        };
        assert_eq!(
            lint_record(&blank),
            ["retired is empty: say which ids left the catalog, and in which patch"]
        );

        let coop = dealt(PerfKind::Coop, PERF_COOP_SEED, false);
        let mut first_seat = coop.clone();
        let mut last_seat = coop;
        if let (Some(first), Some(last)) = (first_seat.duos_decks.as_mut(), last_seat.duos_decks.as_mut()) {
            first.a1[0] = "core-gone".to_string();
            last.b2[0] = "core-gone".to_string();
        }
        for record in [first_seat, last_seat] {
            let problems = lint_record(&record);
            assert_eq!(problems.len(), 1, "{problems:#?}");
            assert!(
                problems[0].starts_with("\"core-gone\" names no catalog card: mark the record retired"),
                "{problems:#?}"
            );
        }

        // A board's ids are held to the catalog too: a gone id is told to add the marker, and a fused id
        // of live cards is no gone id (it is no catalog key).
        let boards = dealt(PerfKind::LastBoards, PERF_SHAPE_SEED_FIRST + 1, false);
        let glitch = dealt(PerfKind::GlitchBoards, PERF_SHAPE_SEED_FIRST + 2, false);
        assert_eq!(lint_record(&boards), Vec::<String>::new());
        assert_eq!(lint_record(&glitch), Vec::<String>::new());
        let mut gone_last = boards.clone();
        if let Some((first, _)) = gone_last.last_boards.as_mut() {
            first.push(LastBoardEntry {
                def_id: "core-gone".to_string(),
                radiant: false,
            });
        }
        let mut gone_glitch = glitch.clone();
        if let Some((_, second)) = gone_glitch.glitch_boards.as_mut() {
            second.push(LastBoardEntry {
                def_id: "core-gone".to_string(),
                radiant: false,
            });
        }
        for record in [&gone_last, &gone_glitch] {
            let problems = lint_record(record);
            assert_eq!(problems.len(), 1, "{problems:#?}");
            assert!(
                problems[0].starts_with("\"core-gone\" names no catalog card: mark the record retired"),
                "{problems:#?}"
            );
            let retired = PerfRecord {
                retired: Some("core-gone left the catalog in a test's patch".to_string()),
                ..record.clone()
            };
            assert_eq!(lint_record(&retired), Vec::<String>::new());
        }
        for record in [&boards, &glitch] {
            let marked = PerfRecord {
                retired: Some("all ids still ship".to_string()),
                ..record.clone()
            };
            assert_eq!(
                lint_record(&marked),
                ["retired but every id still resolves: drop the marker"]
            );
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_retired_record_whose_ids_still_resolve_is_told_to_drop_the_marker() {
        register_all();
        let record = PerfRecord {
            retired: Some("all ids still ship".to_string()),
            ..dealt(PerfKind::Plain, PERF_SEED_FIRST, false)
        };
        assert_eq!(
            lint_record(&record),
            ["retired but every id still resolves: drop the marker"]
        );
        let coop = PerfRecord {
            retired: Some("all ids still ship".to_string()),
            ..dealt(PerfKind::Coop, PERF_COOP_SEED, false)
        };
        assert_eq!(
            lint_record(&coop),
            ["retired but every id still resolves: drop the marker"]
        );
    }

    #[test]
    fn a_record_holds_only_its_kinds_fields() {
        register_all();
        let plain = dealt(PerfKind::Plain, PERF_SEED_FIRST, false);
        let handicapped = dealt(PerfKind::Handicapped, PERF_HANDICAP_SEED_FIRST, false);
        let run_start = dealt(PerfKind::RunStart, PERF_RUN_START_SEED, false);
        let coop = dealt(PerfKind::Coop, PERF_COOP_SEED, false);
        let [dealt_seats, last_boards, glitch_boards, format] = [
            PerfKind::Dealt,
            PerfKind::LastBoards,
            PerfKind::GlitchBoards,
            PerfKind::Format,
        ]
        .map(|kind| {
            let (kind, seed) = shape_games()
                .into_iter()
                .find(|(shaped, _)| *shaped == kind)
                .expect("the shape is wanted");
            dealt(kind, seed, false)
        });
        let bg = dealt(PerfKind::Bg, 0, false);
        let jlards = dealt(PerfKind::Jlards, 0, false);
        let assault = dealt(PerfKind::Assault, PERF_ASSAULT_SEED, false);
        let run = dealt(PerfKind::Run, PERF_RUN_SEED, false);
        let mismatch = format!(
            "format seed {} is the {} game, not {}'s: its format is the one at its slot of Format::ALL",
            format.seed,
            Format::ALL[0],
            Format::Classic
        );
        let mut wrong_day = assault
            .assault_file
            .clone()
            .expect("an assault record holds its file");
        wrong_day.setup.date = "2026-11-23".to_string();
        wrong_day.record.date = "2026-11-23".to_string();
        let wrong_date = format!(
            "assaultFile is the attempt of 2026-11-23 / 2026-11-23, not of {PERF_ASSAULT_DATE}: the sample replays the pinned day's"
        );
        let cases = [
            (
                PerfRecord {
                    bg_content: None,
                    ..bg.clone()
                },
                "bg requires bgContent",
            ),
            (
                PerfRecord {
                    decks: plain.decks.clone(),
                    ..bg.clone()
                },
                "bg cannot set decks",
            ),
            (
                PerfRecord {
                    endings: true,
                    ..bg.clone()
                },
                "bg cannot take the endings channel",
            ),
            (
                PerfRecord {
                    bg_content: bg.bg_content.clone(),
                    ..plain.clone()
                },
                "plain cannot set bgContent",
            ),
            (
                PerfRecord {
                    jlards_piles: None,
                    ..jlards.clone()
                },
                "jlards requires jlardsPiles",
            ),
            (
                PerfRecord {
                    decks: plain.decks.clone(),
                    ..jlards.clone()
                },
                "jlards cannot set decks",
            ),
            (
                PerfRecord {
                    jlards_piles: jlards.jlards_piles.clone(),
                    ..bg
                },
                "bg cannot set jlardsPiles",
            ),
            (
                PerfRecord {
                    assault_file: None,
                    ..assault.clone()
                },
                "assault requires assaultFile",
            ),
            (
                PerfRecord {
                    decks: plain.decks.clone(),
                    ..assault.clone()
                },
                "assault cannot set decks",
            ),
            (
                PerfRecord {
                    assault_file: assault.assault_file.clone(),
                    ..plain.clone()
                },
                "plain cannot set assaultFile",
            ),
            (
                PerfRecord {
                    run_file: None,
                    ..run.clone()
                },
                "run requires runFile",
            ),
            (
                PerfRecord {
                    run_content: None,
                    ..run.clone()
                },
                "run requires runContent",
            ),
            (
                PerfRecord {
                    run_content: run.run_content.clone(),
                    ..plain.clone()
                },
                "plain cannot set runContent",
            ),
            (
                PerfRecord {
                    decks: plain.decks.clone(),
                    ..run.clone()
                },
                "run cannot set decks",
            ),
            (
                PerfRecord {
                    run_file: run.run_file.clone(),
                    ..jlards.clone()
                },
                "jlards cannot set runFile",
            ),
            (
                PerfRecord {
                    assault_file: Some(wrong_day),
                    ..assault.clone()
                },
                &wrong_date,
            ),
            (
                PerfRecord {
                    endings: true,
                    ..assault.clone()
                },
                "assault cannot take the endings channel",
            ),
            (
                PerfRecord {
                    endings: true,
                    ..run.clone()
                },
                "run cannot take the endings channel",
            ),
            (
                PerfRecord {
                    dealt: None,
                    ..dealt_seats.clone()
                },
                "dealt requires dealt",
            ),
            (
                PerfRecord {
                    last_boards: None,
                    ..last_boards.clone()
                },
                "last-boards requires lastBoards",
            ),
            (
                PerfRecord {
                    glitch_boards: None,
                    ..glitch_boards.clone()
                },
                "glitch-boards requires glitchBoards",
            ),
            (
                PerfRecord {
                    format: None,
                    ..format.clone()
                },
                "format requires format",
            ),
            (
                PerfRecord {
                    last_boards: last_boards.last_boards.clone(),
                    ..plain.clone()
                },
                "plain cannot set lastBoards",
            ),
            (
                PerfRecord {
                    glitch_boards: last_boards.last_boards.clone(),
                    ..last_boards.clone()
                },
                "last-boards cannot set glitchBoards",
            ),
            (
                PerfRecord {
                    dealt: dealt_seats.dealt.clone(),
                    ..format.clone()
                },
                "format cannot set dealt",
            ),
            (
                PerfRecord {
                    format: format.format,
                    ..dealt_seats.clone()
                },
                "dealt cannot set format",
            ),
            (
                PerfRecord {
                    format: Some(Format::Classic),
                    ..format.clone()
                },
                &mismatch,
            ),
            (
                PerfRecord {
                    handicaps: handicapped.handicaps.clone(),
                    ..plain.clone()
                },
                "plain cannot set handicaps",
            ),
            (
                PerfRecord {
                    decks: None,
                    ..plain.clone()
                },
                "plain requires decks",
            ),
            (
                PerfRecord {
                    duos_decks: coop.duos_decks.clone(),
                    ..plain.clone()
                },
                "plain cannot set duosDecks",
            ),
            (
                PerfRecord {
                    handicaps: None,
                    ..handicapped.clone()
                },
                "handicapped requires handicaps",
            ),
            (
                PerfRecord {
                    deck_marks: run_start.deck_marks.clone(),
                    ..handicapped
                },
                "handicapped cannot set deckMarks",
            ),
            (
                PerfRecord {
                    deck_marks: None,
                    ..run_start
                },
                "run-start requires deckMarks",
            ),
            (
                PerfRecord {
                    decks: plain.decks.clone(),
                    ..coop.clone()
                },
                "coop cannot set decks",
            ),
            (
                PerfRecord {
                    duos_decks: None,
                    ..coop
                },
                "coop requires duosDecks",
            ),
            (
                PerfRecord {
                    catalog_version: "v9.9.9".to_string(),
                    ..plain
                },
                "catalogVersion \"v9.9.9\" is no version in crates/cards/patches/patches.json",
            ),
            (
                PerfRecord {
                    endings: true,
                    ..dealt(PerfKind::Handicapped, PERF_HANDICAP_SEED_FIRST, false)
                },
                "handicapped cannot take the endings channel",
            ),
            (
                PerfRecord {
                    endings: true,
                    ..dealt(PerfKind::RunStart, PERF_RUN_START_SEED, false)
                },
                "run-start cannot take the endings channel",
            ),
            (
                PerfRecord {
                    endings: true,
                    ..dealt(PerfKind::Dealt, PERF_SHAPE_SEED_FIRST, false)
                },
                "dealt cannot take the endings channel",
            ),
            (
                PerfRecord {
                    endings: true,
                    ..dealt(
                        PerfKind::Format,
                        PERF_SHAPE_SEED_FIRST + PerfKind::SHAPE_STARTS,
                        false,
                    )
                },
                "format cannot take the endings channel",
            ),
        ];
        for (record, problem) in cases {
            assert_eq!(
                lint_record(&record),
                [problem],
                "{:?} seed {}",
                record.kind,
                record.seed
            );
        }
        for (kind, seed) in [
            (PerfKind::Plain, PERF_SEED_FIRST),
            (PerfKind::Coop, PERF_COOP_SEED),
        ] {
            let record = dealt(kind, seed, true);
            assert_eq!(lint_record(&record), Vec::<String>::new(), "{kind:?} seed {seed}");
        }
    }

    #[test]
    fn the_corpus_names_a_broken_a_stray_and_a_second_live_record() {
        register_all();
        let dir = scratch("strays");
        let version = CATALOG_VERSION;
        let stray = PERF_SEED_LAST + 1;
        write(
            &dir,
            &format!("plain-{stray}-{version}.json"),
            &dealt(PerfKind::Plain, stray, false),
        );
        let first = dealt(PerfKind::Plain, PERF_SEED_FIRST, false);
        write(&dir, &format!("plain-{PERF_SEED_FIRST}-{version}.json"), &first);
        write(&dir, &format!("plain-{PERF_SEED_FIRST}-{version}-2.json"), &first);
        fs::write(dir.join("broken.json"), "{\"seed\": 1}").expect("the file is written");
        fs::write(dir.join("notes.txt"), "not a record").expect("the file is written");
        let (records, problems) = read_corpus(&dir).unwrap_or_else(|error| panic!("{error:#}"));
        assert_eq!(records.len(), 3, "{problems:#?}");
        assert_eq!(problems.len(), 3, "{problems:#?}");
        assert!(
            problems[0].starts_with("broken.json: not a perf record: missing field `kind`"),
            "{problems:#?}"
        );
        // By name `…-2.json` sorts before `….json`, so the second of the two is the unnumbered one.
        assert_eq!(
            problems[1],
            format!(
                "plain-{PERF_SEED_FIRST}-{version}.json: a second live record of plain seed {PERF_SEED_FIRST}: keep one"
            )
        );
        assert_eq!(
            problems[2],
            format!(
                "plain-{stray}-{version}.json: plain seed {stray} is no game the PERF_* constants name: delete the file"
            )
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_missing_or_second_live_shape_record_is_named() {
        register_all();
        let dir = scratch("shapes");
        let version = CATALOG_VERSION;
        let shapes = shape_games();
        for (kind, seed) in &shapes {
            let record = dealt(*kind, *seed, false);
            write(&dir, &format!("{}-{seed}-{version}.json", kind.as_str()), &record);
        }
        let (last_kind, last_seed) = *shapes.last().expect("a shape is wanted");
        let last = format!("{}-{last_seed}-{version}.json", last_kind.as_str());
        fs::remove_file(dir.join(&last)).expect("the record is removed");
        let (dealt_kind, dealt_seed) = shapes[0];
        write(
            &dir,
            &format!("{}-{dealt_seed}-{version}-2.json", dealt_kind.as_str()),
            &dealt(dealt_kind, dealt_seed, false),
        );
        let (_, problems) = read_corpus(&dir).unwrap_or_else(|error| panic!("{error:#}"));
        assert_eq!(problems.len(), 1, "{problems:#?}");
        assert_eq!(
            problems[0],
            format!(
                "dealt-{dealt_seed}-{version}.json: a second live record of dealt seed {dealt_seed}: keep one"
            )
        );
        let Err(error) = pinned_games(&dir) else {
            panic!("a corpus missing a shape's record must fail");
        };
        let message = format!("{error:#}");
        assert!(
            message.contains(&format!(
                "no live record of {} seed {last_seed}: `cargo jackioh perf --pin` deals one",
                last_kind.as_str()
            )),
            "{message}"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_new_format_variant_needs_a_record() {
        let formats = shape_games()
            .into_iter()
            .filter(|(kind, _)| *kind == PerfKind::Format)
            .count();
        assert_eq!(formats, Format::ALL.len());
        assert_eq!(
            wanted()
                .iter()
                .filter(|(kind, _, _)| *kind == PerfKind::Format)
                .count(),
            Format::ALL.len()
        );
        for (slot, format) in Format::ALL.iter().enumerate() {
            let seed = PERF_SHAPE_SEED_FIRST + PerfKind::SHAPE_STARTS + slot as u32;
            assert_eq!(shape_format(seed), Some(*format), "seed {seed}");
            assert!(wanted().contains(&(PerfKind::Format, seed, false)), "seed {seed}");
        }
        let past = PERF_SHAPE_SEED_FIRST + PerfKind::SHAPE_STARTS + Format::ALL.len() as u32;
        assert_eq!(shape_format(past), None);
        for (_, seed) in shape_games() {
            assert!(spec_for_seed(seed).is_ok(), "seed {seed}");
            assert!(
                seed > PERF_SEED_LAST && seed < PERF_HANDICAP_SEED_FIRST,
                "seed {seed}"
            );
        }
    }

    #[test]
    fn each_shape_game_opens_in_its_shape() {
        register_all();
        for (kind, seed) in shape_games() {
            let record = dealt(kind, seed, false);
            let played = play_seed(&record).unwrap_or_else(|error| panic!("{error:#}"));
            assert!(!played.input.log.is_empty(), "{kind:?} seed {seed}");
            assert_eq!(played.input.dealt, record.dealt, "{kind:?} seed {seed}");
            assert_eq!(
                played.input.last_boards, record.last_boards,
                "{kind:?} seed {seed}"
            );
            assert_eq!(
                played.input.glitch_boards, record.glitch_boards,
                "{kind:?} seed {seed}"
            );
            assert_eq!(played.input.format, record.format, "{kind:?} seed {seed}");
            let folded = fold(&played.input);
            assert!(folded.errors.is_empty(), "{:?}", folded.errors.first());
            assert_eq!(hash_state(&folded.state), played.hash, "{kind:?} seed {seed}");

            let decks = record.decks.clone().expect("a shape record has decks");
            let (game, _, _) = golden_streams(kind, seed);
            let opened = |args: CreateGameArgs| begin_game(&create_game(&args)).state;
            let plain = opened(CreateGameArgs {
                seed: game.clone(),
                decks: decks.clone(),
                ..CreateGameArgs::default()
            });
            let shaped = opened(CreateGameArgs {
                seed: game,
                decks,
                dealt: record.dealt.clone(),
                last_boards: record.last_boards.clone(),
                glitch_boards: record.glitch_boards.clone(),
                format: record.format,
                ..CreateGameArgs::default()
            });
            assert_ne!(hash_state(&plain), hash_state(&shaped), "{kind:?} seed {seed}");
            match kind {
                PerfKind::Dealt => assert!(record.dealt.as_ref().is_some_and(|seats| !seats.is_empty())),
                PerfKind::LastBoards => assert!(shaped.last_boards.is_some()),
                PerfKind::GlitchBoards => assert!(shaped.glitch_boards.is_some()),
                PerfKind::Format => assert_eq!(shaped.format, record.format),
                _ => panic!("{kind:?} is no shape"),
            }
        }
    }

    #[test]
    fn pin_writes_each_missing_game_once_and_never_rewrites_a_file() {
        register_all();
        let dir = scratch("pin");
        let written = pin(&dir).unwrap_or_else(|error| panic!("{error:#}"));
        assert_eq!(written.len(), wanted().len(), "{written:#?}");
        let pinned = pinned_games(&dir).unwrap_or_else(|error| panic!("{error:#}"));
        assert_eq!(kinds_and_seeds(&pinned), wanted());
        assert!(pinned.retired.is_empty(), "{:?}", pinned.retired);

        let before = files(&dir);
        assert_eq!(
            pin(&dir).unwrap_or_else(|error| panic!("{error:#}")),
            Vec::<String>::new()
        );
        assert_eq!(files(&dir), before);

        // Retire the first game's record: the corpus names the missing game, and `--pin` deals it anew.
        let first = format!("plain-{PERF_SEED_FIRST}-{CATALOG_VERSION}.json");
        let path = dir.join(&first);
        let mut record: PerfRecord =
            serde_json::from_str(&fs::read_to_string(&path).expect("the record reads"))
                .expect("a record parses");
        // A retirement excuses only a missing catalog id, so the retired record names one.
        if let Some((p1, _)) = record.decks.as_mut() {
            p1[0] = "core-gone".to_string();
        }
        record.retired = Some("core-gone left the catalog in a test's patch".to_string());
        write(&dir, &first, &record);
        let retired_bytes = fs::read(&path).expect("the record reads");
        let Err(error) = pinned_games(&dir) else {
            panic!("a game with no live record must fail the corpus");
        };
        let message = format!("{error:#}");
        assert!(
            message.contains(&format!(
                "no live record of plain seed {PERF_SEED_FIRST}: `cargo jackioh perf --pin` deals one"
            )),
            "{message}"
        );
        // The channel variant holds `…-2.json`, so the replacement takes `…-3.json`.
        let second = format!("plain-{PERF_SEED_FIRST}-{CATALOG_VERSION}-3.json");
        assert_eq!(
            pin(&dir).unwrap_or_else(|error| panic!("{error:#}")),
            std::slice::from_ref(&second)
        );
        assert_eq!(fs::read(&path).expect("the record reads"), retired_bytes);
        let pinned = pinned_games(&dir).unwrap_or_else(|error| panic!("{error:#}"));
        assert_eq!(kinds_and_seeds(&pinned), wanted());
        assert_eq!(pinned.games[0].0, second);
        assert_eq!(pinned.retired, [first]);

        // With a problem in the corpus `--pin` writes nothing, not even a missing game.
        let coop = dir.join(format!("coop-{PERF_COOP_SEED}-{CATALOG_VERSION}.json"));
        fs::remove_file(&coop).expect("the record is removed");
        fs::write(dir.join("broken.json"), "{}").expect("the file is written");
        let before = files(&dir);
        let Err(error) = pin(&dir) else {
            panic!("--pin must refuse a corpus with a problem");
        };
        assert!(
            format!("{error:#}")
                .starts_with("perf --pin: fix 1 problem(s) first:\nbroken.json: not a perf record"),
            "{error:#}"
        );
        assert_eq!(files(&dir), before);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_corpus_missing_the_coop_record_names_it() {
        register_all();
        let pinned = pinned_games(Path::new(PERF_CORPUS_DIR)).unwrap_or_else(|error| panic!("{error:#}"));
        let dir = scratch("no-coop");
        for (name, record) in &pinned.games {
            if record.kind == PerfKind::Coop {
                continue;
            }
            write(&dir, name, record);
        }
        let Err(error) = pinned_games(&dir) else {
            panic!("a corpus with no live co-op record must fail");
        };
        let message = format!("{error:#}");
        assert!(
            message.contains(&format!(
                "no live record of coop seed {PERF_COOP_SEED}: `cargo jackioh perf --pin` deals one"
            )),
            "{message}"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_corpus_missing_a_bg_or_jlards_record_names_it() {
        register_all();
        let pinned = pinned_games(Path::new(PERF_CORPUS_DIR)).unwrap_or_else(|error| panic!("{error:#}"));
        let dir = scratch("no-modes");
        for (kind, seed) in [
            (PerfKind::Bg, PERF_BG_LOBBIES - 1),
            (PerfKind::Jlards, PERF_JLARDS_GAMES - 1),
        ] {
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("a scratch directory");
            for (name, record) in &pinned.games {
                if (record.kind, record.seed) != (kind, seed) {
                    write(&dir, name, record);
                }
            }
            let Err(error) = pinned_games(&dir) else {
                panic!("a corpus with a {kind:?} record missing must fail");
            };
            let message = format!("{error:#}");
            assert!(message.contains(": 1 problem(s):"), "{message}");
            assert!(
                message.contains(&format!(
                    "no live record of {} seed {seed}: `cargo jackioh perf --pin` deals one",
                    kind.as_str()
                )),
                "{message}"
            );
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_bg_or_jlards_record_naming_a_gone_id_is_told_to_add_the_marker() {
        register_all();
        let bg = dealt(PerfKind::Bg, 0, false);
        let jlards = dealt(PerfKind::Jlards, 0, false);
        let with_ids = |edit: &dyn Fn(&mut BgIds)| {
            let mut record = bg.clone();
            edit(record.bg_content.as_mut().expect("a bg record"));
            record
        };
        let with_piles = |edit: &dyn Fn(&mut Vec<Pile>)| {
            let mut record = jlards.clone();
            edit(record.jlards_piles.as_mut().expect("a jlards record"));
            record
        };
        for (record, id, what) in [
            (
                with_ids(&|ids| ids.heroes[0] = "bg-gone".to_string()),
                "bg-gone",
                "entry of the live Battlegrounds heroes",
            ),
            (
                with_piles(&|piles| {
                    piles[0].id = "core-gone".to_string();
                    piles[0].def_id = "core-gone".to_string();
                }),
                "core-gone",
                "catalog card",
            ),
        ] {
            let problems = lint_record(&record);
            assert_eq!(problems.len(), 1, "{problems:#?}");
            assert!(
                problems[0].starts_with(&format!(
                    "\"{id}\" names no {what}: mark the record retired (add \"retired\""
                )),
                "{problems:#?}"
            );
            assert!(
                problems[0].contains("`cargo jackioh perf --pin`"),
                "{problems:#?}"
            );
            let retired = PerfRecord {
                retired: Some("it left in a test's patch".to_string()),
                ..record
            };
            assert_eq!(lint_record(&retired), Vec::<String>::new());
        }

        // An id is held to its own group.
        let unit = bg.bg_content.as_ref().expect("a bg record").units[0].clone();
        let problems = lint_record(&with_ids(&|ids| ids.spells.push(unit.clone())));
        assert_eq!(problems.len(), 1, "{problems:#?}");
        assert!(
            problems[0].contains("entry of the live Battlegrounds spells"),
            "{problems:#?}"
        );

        let pile = jlards.jlards_piles.as_ref().expect("a jlards record")[0]
            .id
            .clone();
        for (record, problem) in [
            (
                with_ids(&|ids| ids.augments.clear()),
                "bgContent.augments is empty".to_string(),
            ),
            (
                with_ids(&|ids| ids.units.push(unit.clone())),
                format!("bgContent.units lists \"{unit}\" twice"),
            ),
            (
                with_piles(&|piles| piles.clear()),
                "jlardsPiles is empty".to_string(),
            ),
            (
                with_piles(&|piles| piles.push(piles[0].clone())),
                format!("jlardsPiles lists \"{pile}\" twice"),
            ),
            (
                with_piles(&|piles| piles[0].id = "other".to_string()),
                format!("jlardsPiles sells \"{pile}\" as \"other\": a pile's id is its card's"),
            ),
        ] {
            assert_eq!(lint_record(&record), [problem]);
        }
        for record in [&bg, &jlards] {
            let marked = PerfRecord {
                retired: Some("all ids still ship".to_string()),
                ..record.clone()
            };
            assert_eq!(
                lint_record(&marked),
                ["retired but every id still resolves: drop the marker"]
            );
        }
    }

    /// `content` with a copy of a Unit the shop sells under the id `bg-new`.
    fn with_a_new_unit(content: &BgContent) -> BgContent {
        let mut grown = content.clone();
        let mut unit = grown
            .units
            .values()
            .find(|unit| !unit.token)
            .expect("a Unit the shop sells")
            .clone();
        unit.id = "bg-new".to_string();
        grown.units.insert(unit.id.clone(), unit);
        grown
    }

    #[test]
    fn a_new_battlegrounds_unit_moves_no_pinned_lobby() {
        register_all();
        let live = bg_content();
        let grown = with_a_new_unit(&live);
        assert_ne!(grown, live);
        let ids = BgIds::of(&live);
        let [before, after] =
            [&live, &grown].map(|content| ids.cut(content).unwrap_or_else(|error| panic!("{error:#}")));
        assert_eq!(before, live, "a record of every id keeps every entry");
        assert_eq!(after, before);
        let [before, after] = [before, after].map(|content| {
            perf_lobby_steps(&content, PERF_BG_SEED, 0).unwrap_or_else(|error| panic!("{error}"))
        });
        assert_eq!(after, before);
    }

    /// A run pinned on a pool one card smaller or one larger than the live one is the run a card's landing or
    /// leaving has since passed by.
    #[test]
    fn a_card_joining_or_leaving_the_live_pool_moves_no_pinned_run() {
        register_all();
        let live = run_catalog_content(registered_catalog());
        let mut smaller = live.clone();
        smaller.pool.pop().expect("the live pool holds a card");
        let mut larger = live.clone();
        let mut card = live.pool[0].clone();
        card.id = "core-gone".to_string();
        larger.pool.push(card);
        for content in [smaller, larger] {
            let file = deal_run_file(PERF_RUN_SEED, &content).unwrap_or_else(|error| panic!("{error:#}"));
            let end = run_fold(&file, &content).unwrap_or_else(|error| panic!("{error}"));
            assert_ne!(
                run_fold(&file, &live).as_ref(),
                Ok(&end),
                "the live pool deals this log another run"
            );
            let record = PerfRecord {
                run_file: Some(file),
                run_content: Some(content),
                ..unpinned(PerfKind::Run, PERF_RUN_SEED, false)
            };
            assert_eq!(lint_record(&record), Vec::<String>::new());
            let text = record_text(&record).unwrap_or_else(|error| panic!("{error:#}"));
            let back: PerfRecord = serde_json::from_str(&text).expect("a record parses");
            let (file, content) = back.run_file.zip(back.run_content).expect("a run record");
            timed_run(&content, &file).unwrap_or_else(|error| panic!("{error:#}"));
            assert_eq!(run_fold(&file, &content), Ok(end));
        }
    }

    #[test]
    fn a_record_whose_log_no_longer_folds_is_told_to_add_the_marker() {
        register_all();
        let assault = dealt(PerfKind::Assault, PERF_ASSAULT_SEED, false);
        let run = dealt(PerfKind::Run, PERF_RUN_SEED, false);
        let mut broken_assault = assault.clone();
        let file = broken_assault.assault_file.as_mut().expect("an assault record");
        file.actions.push(AssaultAction::Fight);
        let mut broken_run = run.clone();
        let file = broken_run.run_file.as_mut().expect("a run record");
        file.log.push(RunAction::Leave);
        for (broken, whole) in [(broken_assault, assault.clone()), (broken_run, run)] {
            let problems = lint_record(&broken);
            assert_eq!(problems.len(), 1, "{problems:#?}");
            assert!(
                problems[0].starts_with("its log no longer folds (step ")
                    && problems[0].contains("mark the record retired")
                    && problems[0].contains("`cargo jackioh perf --pin`"),
                "{problems:#?}"
            );
            let retired = |record: PerfRecord| PerfRecord {
                retired: Some("a rule moved in a test's change".to_string()),
                ..record
            };
            assert_eq!(lint_record(&retired(broken)), Vec::<String>::new());
            assert_eq!(
                lint_record(&retired(whole)),
                ["retired but its log still folds: drop the marker"]
            );
        }

        // A gone deck id is named as the id, not as the fold it breaks.
        let mut gone = assault;
        let file = gone.assault_file.as_mut().expect("an assault record");
        file.setup.deck[0] = "core-gone".to_string();
        let problems = lint_record(&gone);
        assert_eq!(problems.len(), 1, "{problems:#?}");
        assert!(
            problems[0].starts_with("\"core-gone\" names no catalog card: mark the record retired"),
            "{problems:#?}"
        );
    }

    #[test]
    fn a_pinned_piece_brings_the_entry_it_names() {
        register_all();
        let live = bg_content();
        let ids = BgIds::of(&live);
        let mut grown = with_a_new_unit(&live);
        let names = |card: &str| BgEffect::Add {
            card: card.to_string(),
            n: 1,
        };
        // A pinned spell names `bg-new`, which names `bg-newer`.
        let spell = grown
            .spells
            .values_mut()
            .find(|spell| !spell.rules.is_empty())
            .expect("a spell with a rule");
        spell.rules[0].effects.push(names("bg-new"));
        let mut rule = spell.rules[0].clone();
        rule.effects = vec![names("bg-newer")];
        let new = grown.units.get_mut("bg-new").expect("the new Unit");
        new.rules.push(rule);
        let mut newer = new.clone();
        newer.id = "bg-newer".to_string();
        grown.units.insert(newer.id.clone(), newer);
        let cut = ids.cut(&grown).unwrap_or_else(|error| panic!("{error:#}"));
        assert_eq!(cut, grown);
    }

    #[test]
    fn a_jlards_record_plays_its_pinned_piles() {
        register_all();
        let mut piles = dealt(PerfKind::Jlards, 0, false)
            .jlards_piles
            .expect("a jlards record");
        let draft = piles
            .iter()
            .position(|pile| pile.kind == PileKind::Draft)
            .expect("a draft pile");
        piles.remove(draft);
        assert_ne!(piles, dealt_piles(PERF_JLARDS_SEED, 0));
        let played = perf_game(PERF_JLARDS_SEED, 0, &piles).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(played.piles, piles);
    }

    #[test]
    fn the_checked_in_corpus_pins_every_game() {
        register_all();
        let pinned = pinned_games(Path::new(PERF_CORPUS_DIR)).unwrap_or_else(|error| panic!("{error:#}"));
        assert_eq!(kinds_and_seeds(&pinned), wanted());
        for (name, record) in &pinned.games {
            let stem = format!(
                "{}-{}-{}",
                record.kind.as_str(),
                record.seed,
                record.catalog_version
            );
            assert!(name.starts_with(&stem), "{name} is not named {stem}.json");
        }
    }

    /// The ids of every deck a live record deals, whatever its kind.
    fn live_deck_ids(pinned: &Pinned) -> Vec<&String> {
        pinned
            .games
            .iter()
            .flat_map(|(_, record)| {
                let duos = record
                    .duos_decks
                    .iter()
                    .flat_map(|decks| [&decks.a1, &decks.a2, &decks.b1, &decks.b2]);
                let decks = record.decks.iter().flat_map(|(p1, p2)| [p1, p2]);
                decks.chain(duos).flatten()
            })
            .collect()
    }

    #[test]
    fn every_shipped_set_has_a_card_in_a_live_record() {
        register_all();
        let pinned = pinned_games(Path::new(PERF_CORPUS_DIR)).unwrap_or_else(|error| panic!("{error:#}"));
        let held: IndexSet<&str> = live_deck_ids(&pinned)
            .into_iter()
            .filter_map(|id| CATALOG.get(id.as_str()))
            .map(|def| def.set.as_str())
            .collect();
        let shipped: IndexSet<&str> = SHIPPED_FUZZ_POOL
            .iter()
            .filter_map(|id| CATALOG.get(id.as_str()))
            .map(|def| def.set.as_str())
            .collect();
        let missing: Vec<&str> = shipped.difference(&held).copied().collect();
        assert!(
            missing.is_empty(),
            "no live perf record holds a card of {}: the speed budgets time no play of it. Widen \
             PERF_SEED_LAST (or PERF_HANDICAP_SEED_LAST) in crates/tools/src/perf.rs and run \
             `cargo jackioh perf --pin`",
            missing.join(", ")
        );
    }

    fn row_at(measure: Measure, value: f64) -> Row {
        let (budget, budget_name) = measure.budget();
        Row {
            measure: measure.name(),
            unit: measure.unit(),
            samples: 1,
            median: value,
            p95: value,
            budget,
            budget_name,
            needs_clock: measure.needs_clock(),
        }
    }

    /// A waiting seat's call, in microseconds.
    const WAITING_SEAT_US: f64 = 1.0;

    /// The smallest of the twelve medians each repaired budget was set from (#9558), in microseconds.
    const SMALLEST_LEGAL_ACTIONS_US: f64 = if cfg!(debug_assertions) { 121.1 } else { 87.8 };
    const SMALLEST_COMBAT_FORECAST_US: f64 = if cfg!(debug_assertions) { 211.6 } else { 148.4 };
    const SMALLEST_DUOS_LEGAL_ACTIONS_US: f64 = if cfg!(debug_assertions) { 148.4 } else { 119.9 };
    const SMALLEST_DUOS_COMBAT_FORECAST_US: f64 = if cfg!(debug_assertions) { 204.6 } else { 149.9 };
    const SMALLEST_BG_US_PER_STEP: f64 = if cfg!(debug_assertions) { 234.3 } else { 165.8 };
    const SMALLEST_JLARDS_US_PER_ACTION: f64 = if cfg!(debug_assertions) { 8933.5 } else { 5753.4 };
    const SMALLEST_ASSAULT_US_PER_STEP: f64 = if cfg!(debug_assertions) { 1.31 } else { 0.347 };
    const SMALLEST_RUN_US_PER_STEP: f64 = if cfg!(debug_assertions) { 90.5 } else { 37.2 };

    /// A main-phase state of the hotseat fixture, and the seat that only waits in it.
    fn a_state_with_a_waiting_seat() -> (GameState, PlayerId) {
        hotseat_states()
            .unwrap_or_else(|error| panic!("{error:#}"))
            .into_iter()
            .filter(|state| {
                state.result.is_none()
                    && state.pending.is_none()
                    && state.mulligan.is_none()
                    && state.phase == Phase::Main
            })
            .map(|state| {
                let waiting = state.active.opponent();
                (state, waiting)
            })
            .next()
            .expect("the hotseat fixture holds a main-phase state")
    }

    /// A state of the pinned co-op game where at least half the seats only wait and some act.
    fn a_duos_state_with_waiting_seats() -> (DuosState, Vec<DuosSeat>) {
        let pinned = pinned_games(Path::new(PERF_CORPUS_DIR)).unwrap_or_else(|error| panic!("{error:#}"));
        let game = play_coop_game(pinned.of(PerfKind::Coop)[0]).unwrap_or_else(|error| panic!("{error:#}"));
        take_heaviest_duos(std::slice::from_ref(&game))
            .into_iter()
            .find_map(|state| {
                let waiting: Vec<DuosSeat> = DUOS_SEATS
                    .into_iter()
                    .filter(|&seat| duos_legal_actions(&state, seat) == [DuosActionBody::Concede])
                    .collect();
                (waiting.len() * 2 >= DUOS_SEATS.len() && waiting.len() < DUOS_SEATS.len())
                    .then_some((state, waiting))
            })
            .expect("the co-op game holds a state with waiting and acting seats")
    }

    #[test]
    fn only_a_list_with_more_than_concede_is_a_choice() {
        assert!(!has_choice(&[]));
        assert!(!has_choice(&[ActionBody::Concede]));
        assert!(has_choice(&[ActionBody::EndTurn]));
        assert!(has_choice(&[ActionBody::EndTurn, ActionBody::Concede]));

        let end_turn = DuosActionBody::Duel {
            body: ActionBody::EndTurn,
        };
        assert!(!has_duos_choice(&[]));
        assert!(!has_duos_choice(&[DuosActionBody::Concede]));
        assert!(has_duos_choice(std::slice::from_ref(&end_turn)));
        assert!(has_duos_choice(&[end_turn, DuosActionBody::Concede]));
    }

    #[test]
    fn a_waiting_seat_gives_no_listing_or_forecast_sample() {
        register_all();
        let (state, waiting) = a_state_with_a_waiting_seat();
        assert_eq!(legal_actions(&state, waiting), [ActionBody::Concede]);
        let mut samples = Samples::default();
        time_seats(&mut samples, &state);
        assert_eq!(samples.legal_actions.len(), 1);
        assert_eq!(samples.combat_forecast.len(), 1);
        assert_eq!(samples.view_for.len(), PLAYER_IDS.len());
    }

    #[test]
    fn a_waiting_duos_seat_gives_no_listing_or_forecast_sample() {
        register_all();
        let (state, waiting) = a_duos_state_with_waiting_seats();
        let acting = DUOS_SEATS.len() - waiting.len();
        assert_eq!(duos_seats_to_act(&state).len(), acting);
        let mut samples = Samples::default();
        time_duos_seats(&mut samples, &state);
        assert_eq!(samples.duos_legal_actions.len(), acting);
        assert_eq!(samples.duos_combat_forecast.len(), acting);
        assert_eq!(samples.duos_view_for.len(), DUOS_SEATS.len());
    }

    /// Invented times go through `keep_choice`: were waiting seats kept, ten times slower would pass.
    #[test]
    fn ten_times_slower_real_lists_cross_each_repaired_budget() {
        register_all();
        let (state, _) = a_state_with_a_waiting_seat();
        let seats: Vec<bool> = PLAYER_IDS
            .into_iter()
            .map(|seat| has_choice(&legal_actions(&state, seat)))
            .collect();
        let (duos_state, _) = a_duos_state_with_waiting_seats();
        let duos_seats: Vec<bool> = DUOS_SEATS
            .into_iter()
            .map(|seat| has_duos_choice(&duos_legal_actions(&duos_state, seat)))
            .collect();

        for (measure, choices, real_us) in [
            (Measure::LegalActions, &seats, SMALLEST_LEGAL_ACTIONS_US),
            (Measure::CombatForecast, &seats, SMALLEST_COMBAT_FORECAST_US),
            (
                Measure::DuosLegalActions,
                &duos_seats,
                SMALLEST_DUOS_LEGAL_ACTIONS_US,
            ),
            (
                Measure::DuosCombatForecast,
                &duos_seats,
                SMALLEST_DUOS_COMBAT_FORECAST_US,
            ),
        ] {
            let waiting = choices.iter().filter(|&&choice| !choice).count();
            assert!(waiting * 2 >= choices.len(), "{choices:?}");
            let judged = |slower: f64| {
                let mut samples = Vec::new();
                for &choice in choices {
                    let took_us = if choice { real_us * slower } else { WAITING_SEAT_US };
                    keep_choice(&mut samples, choice, took_us / US_PER_SECOND);
                }
                judge(&[row(measure, samples).expect("a sample")])
            };
            assert_eq!(judged(1.0), Vec::<String>::new());
            assert_eq!(judged(10.0).len(), 1, "{}", measure.name());
        }
    }

    #[test]
    fn a_timed_lobby_gives_a_sample_per_step() {
        register_all();
        let pinned = pinned_games(Path::new(PERF_CORPUS_DIR)).unwrap_or_else(|error| panic!("{error:#}"));
        let ids = pinned.of(PerfKind::Bg)[0]
            .bg_content
            .clone()
            .expect("a bg record");
        let content = ids.cut(&bg_content()).unwrap_or_else(|error| panic!("{error:#}"));
        let started = Instant::now();
        let first = perf_lobby_steps(&content, PERF_BG_SEED, 0).unwrap_or_else(|error| panic!("{error}"));
        let sample = bg_us_per_step(started.elapsed().as_secs_f64(), first);
        assert!(first > 0, "a lobby plays no step");
        assert!(sample.is_finite() && sample > 0.0, "{sample}");
        let second = perf_lobby_steps(&content, PERF_BG_SEED, 0).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(second, first, "the same seed plays the same steps twice");
    }

    #[test]
    fn ten_times_slower_lobbies_cross_the_battlegrounds_budget() {
        register_all();
        assert_eq!(Measure::Battlegrounds.unit(), "us/step");
        let expected = if cfg!(debug_assertions) {
            "BG_US_PER_STEP_BUDGET_TEST"
        } else {
            "BG_US_PER_STEP_BUDGET_RELEASE"
        };
        assert_eq!(Measure::Battlegrounds.budget().1, expected);
        let judged = |slower: f64| {
            let steps = 1_000;
            let secs = steps as f64 * SMALLEST_BG_US_PER_STEP * slower / US_PER_SECOND;
            judge(&[row(Measure::Battlegrounds, vec![bg_us_per_step(secs, steps)]).expect("a sample")])
        };
        assert_eq!(judged(1.0), Vec::<String>::new());
        assert_eq!(judged(10.0).len(), 1);
    }

    #[test]
    fn ten_times_slower_games_cross_the_jlards_budget() {
        assert_eq!(Measure::Jlards.unit(), "us/action");
        let expected = if cfg!(debug_assertions) {
            "JLARDS_US_PER_ACTION_BUDGET_TEST"
        } else {
            "JLARDS_US_PER_ACTION_BUDGET_RELEASE"
        };
        assert_eq!(Measure::Jlards.budget().1, expected);
        let judged = |slower: f64| {
            let actions = 100;
            let secs = actions as f64 * SMALLEST_JLARDS_US_PER_ACTION * slower / US_PER_SECOND;
            judge(&[row(Measure::Jlards, vec![jlards_us_per_action(secs, actions)]).expect("a sample")])
        };
        assert_eq!(judged(1.0), Vec::<String>::new());
        assert_eq!(judged(10.0).len(), 1);
    }

    #[test]
    fn a_timed_assault_attempt_gives_a_sample_per_step() {
        register_all();
        let file = dealt(PerfKind::Assault, PERF_ASSAULT_SEED, false)
            .assault_file
            .expect("an assault record holds its file");
        let day = assault_day(&file.setup.date, &assault_catalog_content(registered_catalog()))
            .unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(
            file.actions.len(),
            2 * ASSAULT_LEVELS as usize,
            "every level is won on two steps"
        );
        let first = timed_assault_attempt(&day, &file).unwrap_or_else(|error| panic!("{error:#}"));
        assert!(first.is_finite() && first > 0.0, "{first}");
        let second = timed_assault_attempt(&day, &file).unwrap_or_else(|error| panic!("{error:#}"));
        assert!(second.is_finite() && second > 0.0, "{second}");
        let folded = assault_fold(&file, &day).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(folded.phase, AssaultPhase::Repelled);
    }

    #[test]
    fn a_timed_run_gives_a_sample_per_step() {
        register_all();
        let record = dealt(PerfKind::Run, PERF_RUN_SEED, false);
        let file = record.run_file.expect("a run record holds its file");
        let content = record.run_content.expect("a run record holds its content");
        let first = timed_run(&content, &file).unwrap_or_else(|error| panic!("{error:#}"));
        assert!(!file.log.is_empty(), "a run plays no step");
        assert!(first.is_finite() && first > 0.0, "{first}");
        let second = timed_run(&content, &file).unwrap_or_else(|error| panic!("{error:#}"));
        assert!(second.is_finite() && second > 0.0, "{second}");
        let folded = run_fold(&file, &content).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(folded.phase, RunPhase::Won);
    }

    #[test]
    fn ten_times_slower_attempt_and_run_cross_their_budgets() {
        register_all();
        for (measure, smallest, per_step) in [
            (
                Measure::Assault,
                SMALLEST_ASSAULT_US_PER_STEP,
                assault_us_per_step as fn(f64, usize) -> f64,
            ),
            (
                Measure::Run,
                SMALLEST_RUN_US_PER_STEP,
                run_us_per_step as fn(f64, usize) -> f64,
            ),
        ] {
            let expected = if cfg!(debug_assertions) {
                match measure {
                    Measure::Assault => "PERF_ASSAULT_US_PER_STEP_BUDGET_TEST",
                    _ => "PERF_RUN_US_PER_STEP_BUDGET_TEST",
                }
            } else {
                match measure {
                    Measure::Assault => "PERF_ASSAULT_US_PER_STEP_BUDGET_RELEASE",
                    _ => "PERF_RUN_US_PER_STEP_BUDGET_RELEASE",
                }
            };
            assert_eq!(measure.unit(), "us/step", "{}", measure.name());
            assert_eq!(measure.budget().1, expected, "{}", measure.name());
            let judged = |slower: f64| {
                let steps = 1_000;
                let secs = steps as f64 * smallest * slower / US_PER_SECOND;
                judge(&[row(measure, vec![per_step(secs, steps)]).expect("a sample")])
            };
            assert_eq!(judged(1.0), Vec::<String>::new(), "{}", measure.name());
            assert_eq!(judged(10.0).len(), 1, "{}", measure.name());
        }
    }

    #[test]
    fn smoke_leaves_the_lobbies_and_the_jlards_games_out() {
        let smoked = reported(true);
        assert_eq!(smoked, MEASURES[..12].to_vec());
        assert!(!smoked.contains(&Measure::Battlegrounds));
        assert!(!smoked.contains(&Measure::Jlards));
        assert!(!smoked.contains(&Measure::Assault));
        assert!(!smoked.contains(&Measure::Run));
        let mut expected = smoked.clone();
        expected.push(Measure::Battlegrounds);
        expected.push(Measure::Jlards);
        expected.push(Measure::Assault);
        expected.push(Measure::Run);
        assert_eq!(reported(false), expected);
    }

    #[test]
    fn nearest_rank_reads_the_median_and_the_p95() {
        let twenty: Vec<f64> = (1..=20).map(f64::from).collect();
        assert_eq!(nearest_rank(&twenty, MEDIAN), 10.0);
        assert_eq!(nearest_rank(&twenty, P95), 19.0);
        assert_eq!(nearest_rank(&[5.0], MEDIAN), 5.0);
        assert_eq!(nearest_rank(&[5.0], P95), 5.0);
    }

    #[test]
    fn spread_picks_evenly_spaced_actions() {
        assert_eq!(spread(10, 4), [0, 2, 5, 7]);
        assert_eq!(spread(3, 4), [0, 1, 2]);
        assert!(spread(0, 4).is_empty());
    }

    #[test]
    fn every_measure_over_its_budget_fails_naming_its_median_p95_and_budget() {
        let rows: Vec<Row> = MEASURES
            .iter()
            .map(|&measure| row_at(measure, 2.0 * measure.budget().0))
            .collect();
        let failures = judge(&rows);
        assert_eq!(failures.len(), MEASURES.len(), "{failures:#?}");
        for (message, measure) in failures.iter().zip(MEASURES) {
            let (budget, name) = measure.budget();
            for needed in [
                format!("{}:", measure.name()),
                format!("median {:.1} {}", 2.0 * budget, measure.unit()),
                format!("p95 {:.1} {}", 2.0 * budget, measure.unit()),
                format!("budget of {budget:.1} {}", measure.unit()),
                name.to_string(),
            ] {
                assert!(message.contains(&needed), "{message:?} lacks {needed:?}");
            }
        }
    }

    #[test]
    fn a_measure_at_its_budget_passes() {
        let rows: Vec<Row> = MEASURES
            .iter()
            .map(|&measure| row_at(measure, measure.budget().0))
            .collect();
        assert_eq!(judge(&rows), Vec::<String>::new());
    }

    #[test]
    fn under_smoke_only_the_work_budget_fails_even_at_twice_every_budget() {
        let rows: Vec<Row> = MEASURES
            .iter()
            .map(|&measure| row_at(measure, 2.0 * measure.budget().0))
            .collect();
        let failures = judge_smoke(&rows);
        assert_eq!(failures.len(), 1, "{failures:#?}");
        assert!(
            failures[0].starts_with("view_for bytes:") && failures[0].ends_with("(VIEW_FOR_BYTES_BUDGET)"),
            "{failures:#?}"
        );
    }

    #[test]
    fn fold_divides_the_fold_time_by_its_actions() {
        assert_eq!(fold_us_per_action(0.2424, 256), 946.875);
        assert_eq!(Measure::Fold.unit(), "us/action");
        let expected = if cfg!(debug_assertions) {
            "FOLD_US_PER_ACTION_BUDGET_TEST"
        } else {
            "FOLD_US_PER_ACTION_BUDGET_RELEASE"
        };
        assert_eq!(Measure::Fold.budget().1, expected);
        assert_eq!(Measure::DuosFold.unit(), "us/action");
        let expected_duos = if cfg!(debug_assertions) {
            "DUOS_FOLD_US_PER_ACTION_BUDGET_TEST"
        } else {
            "DUOS_FOLD_US_PER_ACTION_BUDGET_RELEASE"
        };
        assert_eq!(Measure::DuosFold.budget().1, expected_duos);
    }

    #[test]
    fn under_smoke_every_measure_at_its_budget_passes() {
        let rows: Vec<Row> = MEASURES
            .iter()
            .map(|&measure| row_at(measure, measure.budget().0))
            .collect();
        assert_eq!(judge_smoke(&rows), Vec::<String>::new());
    }

    #[test]
    fn the_table_has_a_line_per_measure_under_its_header() {
        let report = Report {
            profile: PROFILE,
            smoke: true,
            passes: 1,
            corpus: CorpusCounts {
                states: 6,
                hotseat: 1,
                wide: 1,
                plain: 1,
                handicapped: 1,
                run_start: 1,
                coop: 1,
                shapes: 1,
                endings: 2,
                endings_steps: 3,
                endings_coop_steps: 1,
                assault_steps: 40,
                run_steps: 100,
                forecast_attacks: 13,
                max_forecast_attacks: 14,
                duos_forecast_attacks: 15,
                max_duos_forecast_attacks: 16,
                seeds: [PERF_SEED_FIRST, PERF_SEED_LAST],
                games: vec![format!("plain-1-{CATALOG_VERSION}.json")],
                retired: Vec::new(),
            },
            fold: FoldInfo {
                seed: 7,
                actions: 12,
                passes: 1,
            },
            duos_fold: DuosFoldInfo {
                actions: 18,
                passes: 1,
            },
            measures: MEASURES.iter().map(|&measure| row_at(measure, 1.5)).collect(),
            failures: Vec::new(),
        };
        let table = perf_table(&report);
        let lines: Vec<&str> = table.lines().collect();
        assert_eq!(lines.len(), 2 + MEASURES.len(), "{table}");
        assert!(lines[0].starts_with("perf: "), "{table}");
        assert!(
            lines[0].ends_with("; smoke: work budget judged, clock budgets not"),
            "{table}"
        );
        assert!(lines[0].contains("fuzz seed 7, 12 actions"), "{table}");
        assert!(
            lines[0].contains("1 co-op, 1 shaped) from 1 pinned games (0 retired, 2 endings-channel games: 3 1v1 and 1 co-op sends timed); "),
            "{table}"
        );
        assert!(lines[0].contains("duos fold: 18 actions"), "{table}");
        assert!(lines[0].contains("forecast: 13 attacks (max 14)"), "{table}");
        assert!(lines[0].contains("duos forecast: 15 attacks (max 16)"), "{table}");
        let header: Vec<&str> = lines[1].split_whitespace().collect();
        assert_eq!(header, ["measure", "unit", "median", "p95", "budget"]);
        for (line, measure) in lines[2..].iter().zip(MEASURES) {
            assert!(line.starts_with(measure.name()), "{line}");
            let numbers: Vec<&str> = line.split_whitespace().rev().take(3).collect();
            assert_eq!(numbers[1..], ["1.5", "1.5"], "{line}");
            assert!(line.contains(&format!(" {} ", measure.unit())), "{line}");
        }
    }
}
