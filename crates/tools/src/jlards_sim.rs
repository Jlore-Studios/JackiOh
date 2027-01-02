//! `cargo jackioh jlards-sim --games N [--a <policy>] [--b <policy>] [--seed S] [--threads T] [--json]`
//! (#10374, #10633): whole games of Jlore Jlards between two policies, and what they say of the mode: how long
//! a game is, how it is won, what Player 1's seat is worth, how each card of the shop does, and each side's
//! mana, Valor and board turn by turn. Game `n` is of seed `S:n` (`--join` replaces the `:`), dealt as the
//! mode deals; the policies change seats every other game, so a policy's share is free of the seat's. A run
//! is a function of its flags: `--threads` changes only how long it takes.
//!
//! A policy is `random`, or a plan and a strength: `ai` (buys anything), `money` (Resources and Valor alone),
//! `no-valor` or `board` (draft and Prophet cards alone), `@quick` (the cheap one, for hundreds of games a
//! minute), `@easy`, `@medium` or `@hard` (the practice game's). Either half may be left out.
//!
//! `--cards IDS` plays only the games whose shops hold a named id, instead of the `--from` run (so it takes
//! neither `--from` nor `--join`): the forced screen for a change confined to one card's shop behavior
//! (training/improve.md, the Jlards screen). An id no searched shop holds, or fewer holding shops than
//! `--games`, refuses the run before any game plays.
//!
//! A refusal, a panic or a decision that fell back is a fault: the run prints it and exits 1. So does a slowest
//! Hard decision past `JLARDS_GATE_MAX_DECISION_MS` once re-timed (R10836000), whose report still counts.
//!
//! ```text
//! cargo jackioh jlards-sim --games 400                          # the cheap AI against itself
//! cargo jackioh jlards-sim --games 100 --a hard --b medium
//! cargo jackioh jlards-sim --games 400 --b money --json
//! cargo jackioh jlards-sim --games 400 --a hard --b money --cards jlorejlards-009 --json
//! ```

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use anyhow::bail;
use jackioh_ai::{
    AI_BUDGET, AI_GATE_BUDGET, AI_SKILL_MAX, DecisionReason, JLARDS_GATE_MAX_DECISION_MS, JlardsDecisionRow,
    JlardsHooks, JlardsPolicy, JlardsRecord, JlardsTimeContext, JlardsTurnRow, decide_jlards_at,
    play_jlards_on, play_jlards_on_with_hook,
};
use jackioh_engine::config::{JLARDS_COMPLEXITY_DEFAULT, TURN_CAP_PLAYER_TURNS};
use jackioh_engine::jlards::{BoughtCard, JlardsSetup, Pile, PileKind};
use jackioh_engine::{
    Action, ActionBody, CreateGameOptions, GameOverReason, GameResult, GameState, PLAYER_IDS, PerPlayer,
    PlayerId, Winner, create_game, find_def, rng::Rng,
};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::arena::SCREEN_MAX_GAMES;
use crate::fork_screen::{FORK_SAVE_VERSION, SaveHeader};
use crate::gate::{JudgedRun, MS_PER_SECOND, literal, time_with_yardstick};
use crate::jlards_compare::score_of;
use crate::paired_save::{PairedScreen, SavedGame, play_saved};

/// The seed a run takes when `--seed` names none.
const DEFAULT_SEED: &str = "jlards";
const DEFAULT_JOIN: &str = ":";
/// The faults a run prints before it only counts them.
const FAULTS_SHOWN: usize = 10;
/// The deck sizes each row of the table by deck size covers.
const DECK_STEP: usize = 4;
/// The own turns the table by turn shows.
const TURNS_SHOWN: i32 = 20;
/// JJ15 of docs/jlore-jlards.md: the lengths half of the games end within, in turns each.
const TARGET_TURNS: std::ops::RangeInclusive<i32> = 9..=15;
/// JJ15: the share of the winners' decks no draft card is to pass, of the games that offered it.
const TARGET_IN_WINNERS: f64 = 0.75;
/// Normal quantile of a 95% interval.
const Z95: f64 = 1.96;
const PERCENT: f64 = 100.0;
const SECONDS_PER_MINUTE: f64 = 60.0;

#[derive(clap::Args, Debug)]
pub struct Args {
    /// How many games to play.
    #[arg(long, default_value_t = 200)]
    games: usize,
    /// The first policy: random, or [ai|money|no-valor|board][@quick|easy|medium|hard].
    #[arg(long, default_value = "ai", value_parser = policy)]
    a: Box<JlardsPolicy>,
    /// The second policy.
    #[arg(long, default_value = "ai", value_parser = policy)]
    b: Box<JlardsPolicy>,
    #[arg(long, default_value = DEFAULT_SEED)]
    seed: String,
    /// What goes between `--seed` and the game number in a game's seed.
    #[arg(long, default_value = DEFAULT_JOIN, allow_hyphen_values = true)]
    join: String,
    /// The first game to play, to replay one a fault names.
    #[arg(long, default_value_t = 0)]
    from: usize,
    /// Play only the games whose shops hold these card ids (comma-separated, repeatable), instead of
    /// the `--from` run: the forced screen for a change confined to one card's shop behavior.
    #[arg(long, value_name = "IDS", value_delimiter = ',', conflicts_with_all = ["from", "join"])]
    cards: Vec<String>,
    /// §19.9: the complexity level the games are played at. `--cards` reads the shops of the whole mode.
    #[arg(long, default_value_t = JLARDS_COMPLEXITY_DEFAULT, conflicts_with = "cards",
        value_parser = clap::value_parser!(u8).range(1..=i64::from(JLARDS_COMPLEXITY_DEFAULT)))]
    complexity: u8,
    /// How many games are played at once: every core's worth when left out.
    #[arg(long)]
    threads: Option<usize>,
    /// Print the report as JSON.
    #[arg(long)]
    json: bool,
    /// R4607000: the screen's save file: each finished game is appended at once, and a rerun with the same
    /// flags plays only the games still missing.
    #[arg(long, value_name = "PATH")]
    save: Option<PathBuf>,
    /// R4319000: the other build's `--save` file: play on, `SCREEN_EXTEND_DEALS` games at a time, until
    /// `SCREEN_MIN_DECIDED` games are decided between the two or `SCREEN_MAX_GAMES` are played.
    #[arg(long, value_name = "OTHER_SAVE", requires = "save")]
    extend: Option<PathBuf>,
}

fn policy(text: &str) -> Result<Box<JlardsPolicy>, String> {
    JlardsPolicy::parse(text).map(Box::new)
}

/// A count of games won, of those played; a draw is half a win.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
struct Share {
    won: f64,
    of: f64,
}

impl Share {
    fn add(&mut self, won: f64) {
        self.won += won;
        self.of += 1.0;
    }

    fn rate(self) -> f64 {
        if self.of > 0.0 { self.won / self.of } else { 0.0 }
    }

    /// Half the width of its 95% interval.
    fn margin(self) -> f64 {
        let rate = self.rate();
        if self.of > 0.0 {
            Z95 * (rate * (1.0 - rate) / self.of).sqrt()
        } else {
            0.0
        }
    }

    fn text(self) -> String {
        format!("{:.1}% ±{:.1}", PERCENT * self.rate(), PERCENT * self.margin())
    }
}

/// One card of the shop over the run.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct CardRow {
    id: String,
    name: String,
    kind: PileKind,
    /// The games its pile was on offer.
    offered: usize,
    /// The copies bought, and the Radiant ones among them.
    bought: usize,
    radiant: usize,
    /// The sides that bought one, and how they did.
    bought_by: Share,
    /// The winners' decks that held one, of the games it was on offer.
    in_winners: f64,
    /// Its buyers' win rate in games where the other side bought none.
    alone: Share,
    /// The mean own turn of a side's first copy.
    first_turn: f64,
    /// Plays for each copy bought, a starting deck's own cards' among them.
    played: f64,
}

/// Every side's standing as its own turn of that number began.
#[derive(Clone, Copy, Debug, Default, Serialize)]
struct TurnRow {
    turn: i32,
    sides: usize,
    mana: f64,
    valor: f64,
    health: f64,
    board: f64,
}

/// The turns begun with a deck of `from` cards and up to `DECK_STEP` more: a thin deck of `Currency` cards comes round
/// within one hand, so its mana shows here.
#[derive(Clone, Copy, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct DeckRow {
    from: usize,
    turns: usize,
    mana: f64,
    most_mana: i32,
}

/// One game for `jlards-compare` to pair on (training/improve.md, the Jlards screen): the
/// game index, its seed, policy `a`'s seat, who won, how, and the actions played.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct GameRow {
    game: usize,
    seed: String,
    a_seat: PlayerId,
    winner: String,
    reason: String,
    actions: usize,
    /// R10634000: its decisions in order, which `jlards-compare` ignores.
    decisions: Vec<JlardsDecisionRow>,
    /// R10836000: the game's slowest AI decision in milliseconds, its seat and action number; None
    /// (never 0) when the game timed no AI decision.
    slowest_decision_ms: Option<f64>,
    slowest_decision_seat: Option<PlayerId>,
    slowest_decision_at: Option<usize>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    games: usize,
    /// The games this run played rather than read from its save file, which the two times below are of.
    #[serde(skip)]
    played: usize,
    seconds: f64,
    /// None when it played none.
    games_a_minute: Option<f64>,
    /// The per-game rows, sorted by game; the text report ignores them and wall-clock
    /// fields stay out of the comparison.
    game_rows: Vec<GameRow>,
    /// The first policy's wins, and the first player's.
    a: Share,
    player_one: Share,
    draws: usize,
    /// The turns each player took: the mean, and the length at each tenth of the games.
    turns_each: f64,
    turns_tenths: Vec<i32>,
    /// The games within `TARGET_TURNS`, those that went to the turn limit, and those won by reaching the goal.
    in_target: Share,
    at_limit: Share,
    by_valor: Share,
    /// The games in which a side drew a card twice between two of its turns' ends, the most cards one did, and the
    /// first such game.
    came_round: usize,
    most_came_round: usize,
    first_came_round: Option<usize>,
    reasons: BTreeMap<String, usize>,
    /// Purchases a side, by the kind of pile.
    purchases: BTreeMap<String, f64>,
    /// The Valor a side ends on.
    final_valor: f64,
    cards: Vec<CardRow>,
    /// The draft cards on offer in the run, and the ids of those past `TARGET_IN_WINNERS`, the most bought first.
    draft_cards: usize,
    over_target: Vec<String>,
    turns: Vec<TurnRow>,
    decks: Vec<DeckRow>,
    /// The nodes a decision of either policy took, and the most one did.
    nodes: f64,
    most_nodes: usize,
    decisions: usize,
    faults: usize,
    /// R10836000: the slowest AI decision over the run's timed games in milliseconds, with its
    /// game's seed, and the mean over every timed decision; None (never 0) when none was timed.
    slowest_decision_ms: Option<f64>,
    slowest_decision_seed: Option<String>,
    mean_decision_ms: Option<f64>,
}

impl Report {
    /// The report of a run that read all but `played` of its games from its save file.
    fn having_played(self, played: usize) -> Self {
        Self {
            played,
            games_a_minute: rate(played, self.seconds),
            ..self
        }
    }
}

fn mean(values: &[f64]) -> f64 {
    values.iter().fold(0.0, |sum, value| sum + value) / values.len().max(1) as f64
}

/// The seat `a` takes in game `n`.
fn seat_of_a(game: usize) -> PlayerId {
    if game.is_multiple_of(2) {
        PlayerId::P1
    } else {
        PlayerId::P2
    }
}

fn won(record: &JlardsRecord, player: PlayerId) -> f64 {
    match record.result.map(|result| result.winner) {
        Some(Winner::P1) => f64::from(player == PlayerId::P1),
        Some(Winner::P2) => f64::from(player == PlayerId::P2),
        _ => 0.5,
    }
}

fn kind_name(kind: PileKind) -> &'static str {
    match kind {
        PileKind::Resource => "resource",
        PileKind::Valor => "valor",
        PileKind::Draft => "draft",
        PileKind::Prophet => "prophet",
    }
}

/// One game to play: its position in the report, the shop it deals, and the command replaying it.
#[derive(Debug)]
struct PlannedGame {
    position: usize,
    index: usize,
    seed: String,
}

/// The most games the run may play: `--extend` plans to its cap, so a card too rare to fill that is refused
/// before any game plays.
fn games_to_plan(args: &Args) -> usize {
    match args.extend {
        Some(_) => args.games.max(SCREEN_MAX_GAMES as usize),
        None => args.games,
    }
}

/// The games to play, and for a `--cards` run how many `<seed>:<n>` shops were searched. A card run
/// plays the searched shops holding a named id in ascending order, renumbered from 0, so the same
/// `--seed --cards --games` pairs game by game across builds (`jlards-compare` joins on `seed`).
fn planned_games(args: &Args) -> anyhow::Result<(Vec<PlannedGame>, usize)> {
    let games = games_to_plan(args);
    if args.cards.is_empty() {
        return Ok((
            (args.from..args.from + games)
                .map(|game| PlannedGame {
                    position: game,
                    index: game,
                    seed: format!("{}{}{game}", args.seed, args.join),
                })
                .collect(),
            0,
        ));
    }
    let selection = crate::jlards_shops::select_card_games(
        &args.seed,
        &args.cards,
        games,
        crate::jlards_shops::card_scan_max(games),
    );
    check_selection(args, &selection)?;
    Ok((
        selection
            .picked
            .into_iter()
            .enumerate()
            .map(|(position, index)| PlannedGame {
                position,
                index,
                seed: format!("{}:{index}", args.seed),
            })
            .collect(),
        selection.scanned,
    ))
}

/// Refuses a card run no searched shop can play as asked: an id none holds, or fewer holding shops
/// than `--games`, since a screen's size is decided in advance.
fn check_selection(args: &Args, selection: &crate::jlards_shops::CardSelection) -> anyhow::Result<()> {
    let searched = format!(
        "searched {} shops (indices 0..{})",
        selection.scanned, selection.scanned
    );
    if !selection.unheld.is_empty() {
        bail!(
            "--cards {}: no searched shop under --seed {} holds {}; {searched}",
            args.cards.join(","),
            args.seed,
            selection.unheld.join(", "),
        );
    }
    let games = games_to_plan(args);
    if selection.picked.len() < games {
        bail!(
            "--cards {}: asked for {} games, but only {} shops under --seed {} hold one; {searched}",
            args.cards.join(","),
            games,
            selection.picked.len(),
            args.seed,
        );
    }
    Ok(())
}

/// The command replaying a faulted game. A plain run's game sits at its own index, so `--from`
/// replays it as played. A card run's game sits at `position` in the renumbered report while dealing
/// `<seed>:<index>`: when their parities differ the seats swap, so the replay swaps `--a`/`--b` back.
fn fault_replay(args: &Args, game: &PlannedGame) -> String {
    let flags = again_flags(args, game.index);
    if args.cards.is_empty() || seat_of_a(game.position) == seat_of_a(game.index) {
        flags
    } else {
        format!("{flags} with --a/--b swapped")
    }
}

/// The untimed path, for the tests that hold the timed run to it.
#[cfg(test)]
fn play_all(args: &Args, planned: &[PlannedGame]) -> Vec<(usize, JlardsRecord)> {
    jackioh_cards::register_all();
    planned
        .into_par_iter()
        .map(|game| (game.position, play_planned(args, game)))
        .collect()
}

#[cfg(test)]
fn play_planned(args: &Args, game: &PlannedGame) -> JlardsRecord {
    let policies = match seat_of_a(game.position) {
        PlayerId::P1 => PerPlayer::new(*args.a, *args.b),
        PlayerId::P2 => PerPlayer::new(*args.b, *args.a),
    };
    jackioh_ai::play_jlards_at(&game.seed, args.complexity, None, &policies)
}

/// R10836000: the slowest Hard decision's replay data, the one the limit judges. Never serialized.
#[derive(Clone, Debug)]
struct SlowJlardsDecision {
    state: GameState,
    seat: PlayerId,
    policy: JlardsPolicy,
    seed: String,
    cursor: u32,
    at: usize,
    elapsed: Duration,
}

/// R10836000: one game's AI-decision timing. Resumed games keep none: their wall time is unknown.
#[derive(Clone, Debug, Default)]
struct GameTiming {
    slowest_ms: Option<f64>,
    slowest_seat: Option<PlayerId>,
    slowest_at: Option<usize>,
    timed: usize,
    ms_total: f64,
}

/// R10836000: one game played through the timed path, with its timing.
#[derive(Debug)]
struct TimedGame {
    record: JlardsRecord,
    timing: GameTiming,
    judged: Option<SlowJlardsDecision>,
}

fn ms_of(duration: Duration) -> f64 {
    duration.as_secs_f64() * MS_PER_SECOND
}

/// R10836000: whether the limit judges this policy's decisions: only a Hard one, searching at `AI_BUDGET`.
fn is_judged(policy: &JlardsPolicy) -> bool {
    matches!(policy, JlardsPolicy::Ai(tier) if tier.budget == AI_BUDGET)
}

/// R10836000: what one game's timing hook has seen.
#[derive(Debug, Default)]
struct Watch {
    timing: GameTiming,
    judged: Option<SlowJlardsDecision>,
}

impl Watch {
    /// Counts one decision: the slowest of any AI policy is reported, the slowest Hard one kept to
    /// judge, each the first of equals.
    fn saw(
        &mut self,
        (seed, policy): (&str, JlardsPolicy),
        state: &GameState,
        seat: PlayerId,
        context: JlardsTimeContext,
        elapsed: Duration,
    ) {
        let ms = ms_of(elapsed);
        self.timing.timed += 1;
        self.timing.ms_total += ms;
        if self.timing.slowest_ms.is_none_or(|held| ms > held) {
            self.timing.slowest_ms = Some(ms);
            self.timing.slowest_seat = Some(seat);
            self.timing.slowest_at = Some(context.at);
        }
        if is_judged(&policy) && self.judged.as_ref().is_none_or(|held| elapsed > held.elapsed) {
            self.judged = Some(SlowJlardsDecision {
                state: state.clone(),
                seat,
                policy,
                seed: seed.to_string(),
                cursor: context.cursor,
                at: context.at,
                elapsed,
            });
        }
    }
}

/// One game through the timed path (R10836000): each AI policy's decision timed tools-side around
/// the same `act` the untimed game calls.
fn play_timed(args: &Args, game: &PlannedGame) -> TimedGame {
    let policies = match seat_of_a(game.position) {
        PlayerId::P1 => PerPlayer::new(*args.a, *args.b),
        PlayerId::P2 => PerPlayer::new(*args.b, *args.a),
    };
    let mut watch = Watch::default();
    let mut hooks = JlardsHooks {
        time_decision: Some(Box::new(|state, seat, context, run| {
            let started = Instant::now();
            run();
            let elapsed = started.elapsed();
            watch.saw((&game.seed, policies[seat]), state, seat, context, elapsed);
        })),
    };
    let record = play_jlards_on_with_hook(&game.seed, args.complexity, None, &policies, &mut hooks);
    drop(hooks);
    TimedGame {
        record,
        timing: watch.timing,
        judged: watch.judged,
    }
}

fn play_all_timed(args: &Args, planned: &[PlannedGame]) -> Vec<(usize, TimedGame)> {
    jackioh_cards::register_all();
    planned
        .into_par_iter()
        .map(|game| (game.position, play_timed(args, game)))
        .collect()
}

/// R10836000: the slowest Hard decision, re-timed through the shared yardstick at its own tier's
/// budget (the wrapper `decide_jlards_at`, not the inner 1v1 `decide`), with this machine's raw ms
/// beside it.
struct RetimedSlowest {
    seed: String,
    seat: PlayerId,
    at: usize,
    ms: f64,
    raw_ms: f64,
}

fn retimed_slowest(slowest: Option<&SlowJlardsDecision>) -> anyhow::Result<Option<RetimedSlowest>> {
    let Some(slow) = slowest else {
        return Ok(None);
    };
    let JlardsPolicy::Ai(tier) = slow.policy else {
        return Ok(None);
    };
    let timing = time_with_yardstick(JLARDS_GATE_MAX_DECISION_MS, || {
        let mut options = jackioh_ai::AiOptions::with_budget(
            Rng::new(&format!("{}:ctl:{}", slow.seed, slow.seat), slow.cursor),
            tier.budget,
        );
        let decision = decide_jlards_at(&slow.state, slow.seat, &mut options, &tier);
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
    })?;
    Ok(Some(RetimedSlowest {
        seed: slow.seed.clone(),
        seat: slow.seat,
        at: slow.at,
        ms: timing.ms,
        raw_ms: timing.raw_ms,
    }))
}

/// R10836000: no Hard decision passes; past `JLARDS_GATE_MAX_DECISION_MS` fails naming seed and replay.
fn timing_verdict(slow: Option<&RetimedSlowest>, replay: &str) -> anyhow::Result<()> {
    match slow {
        Some(slow) if slow.ms > JLARDS_GATE_MAX_DECISION_MS => bail!(
            "jlards-sim failed on time: the slowest Hard decision took {:.1} ms ({:.1} ms on this machine; {} of {} at action {}) past JLARDS_GATE_MAX_DECISION_MS ({JLARDS_GATE_MAX_DECISION_MS} ms) (again with {replay})",
            slow.ms,
            slow.raw_ms,
            slow.seat,
            slow.seed,
            slow.at,
        ),
        _ => Ok(()),
    }
}

/// R10836000: the slowest Hard decision as one stderr line in the pinned fixtures' shape.
fn slowest_position_line(slow: &SlowJlardsDecision) -> anyhow::Result<String> {
    Ok(serde_json::to_string(&serde_json::json!({
        "seed": slow.seed,
        "seat": slow.seat,
        "rngSeed": format!("{}:ctl:{}", slow.seed, slow.seat),
        "rngCursor": slow.cursor,
        "state": slow.state,
    }))?)
}

/// `work` on `--threads` threads.
fn on_threads<T: Send>(args: &Args, work: impl FnOnce() -> T + Send) -> anyhow::Result<T> {
    Ok(match args.threads {
        Some(threads) => rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()?
            .install(work),
        None => work(),
    })
}

/// The shop the live pools deal game `index` of `seed`, for `perf --pin`.
pub(crate) fn dealt_piles(seed: &str, index: u32) -> Vec<Pile> {
    let created = create_game(&CreateGameOptions {
        seed: format!("{seed}:{index}"),
        jlards: Some(JlardsSetup::default()),
        ..CreateGameOptions::default()
    });
    created.jlards.map(|jlards| jlards.piles).unwrap_or_default()
}

/// Game `index` of `seed` on the shop `piles`, between two `quick` policies. The cards are assumed
/// registered (`perf::run` does it). A broken-off game would look fast, so it is an error.
pub(crate) fn perf_game(seed: &str, index: u32, piles: &[Pile]) -> Result<JlardsRecord, String> {
    let quick =
        JlardsPolicy::parse("quick").map_err(|error| format!("the perf policy parses no more: {error}"))?;
    let record = play_jlards_on(
        &format!("{seed}:{index}"),
        Some(piles),
        &PerPlayer::new(quick, quick),
    );
    check_perf_record(&record, seed, index)?;
    Ok(record)
}

/// What refuses a record: a fault, a fallback or no result, each on its own.
pub(crate) fn record_fault(record: &JlardsRecord) -> Option<String> {
    if let Some(fault) = record.faults.first() {
        return Some(format!("faulted: {fault}"));
    }
    if record.fallbacks > 0 {
        return Some(format!("fell back {} time(s)", record.fallbacks));
    }
    record.result.is_none().then(|| "never finished".to_string())
}

/// `record_fault`, naming the perf game and its replay. Split from the play so a test can refuse a record
/// without playing it.
pub(crate) fn check_perf_record(record: &JlardsRecord, seed: &str, index: u32) -> Result<(), String> {
    let replay = format!(
        "jlards-sim --seed {seed} --from {index} --games 1, while the live pools still deal its pinned piles"
    );
    match record_fault(record) {
        None => Ok(()),
        Some(fault) => Err(format!(
            "jlards game {index} ({seed}:{index}) {fault} (again with {replay})"
        )),
    }
}

/// Nothing at the whole mode, so that its commands read as they did before there were levels.
fn level_flag(args: &Args) -> String {
    if args.complexity == JLARDS_COMPLEXITY_DEFAULT {
        String::new()
    } else {
        format!(" --complexity {}", args.complexity)
    }
}

/// The flags that play game `game` of this run again.
fn again_flags(args: &Args, game: usize) -> String {
    let join = if args.join == DEFAULT_JOIN {
        String::new()
    } else {
        format!(" --join {}", args.join)
    };
    format!(
        "--seed {} --from {game} --games 1{join}{}",
        args.seed,
        level_flag(args)
    )
}

fn card_rows(records: &[(usize, JlardsRecord)]) -> Vec<CardRow> {
    let mut rows: BTreeMap<String, (CardRow, Vec<f64>, usize)> = BTreeMap::new();
    for (_, record) in records {
        for pile in &record.piles {
            let (row, first, played) = rows.entry(pile.def_id.clone()).or_insert_with(|| {
                let name = find_def(None, &pile.def_id).map_or_else(String::new, |def| def.name.clone());
                let row = CardRow {
                    id: pile.def_id.clone(),
                    name,
                    kind: pile.kind,
                    offered: 0,
                    bought: 0,
                    radiant: 0,
                    bought_by: Share::default(),
                    in_winners: 0.0,
                    alone: Share::default(),
                    first_turn: 0.0,
                    played: 0.0,
                };
                (row, Vec::new(), 0)
            });
            row.offered += 1;
            let copies = PLAYER_IDS.map(|player| {
                record.bought[player]
                    .iter()
                    .filter(|bought| bought.def_id == pile.def_id)
                    .collect::<Vec<_>>()
            });
            for (at, player) in PLAYER_IDS.into_iter().enumerate() {
                let (own, others) = (&copies[at], &copies[1 - at]);
                let Some(earliest) = own.first() else {
                    continue;
                };
                row.bought += own.len();
                row.radiant += own.iter().filter(|bought| bought.radiant).count();
                row.bought_by.add(won(record, player));
                row.in_winners += won(record, player);
                if others.is_empty() {
                    row.alone.add(won(record, player));
                }
                // A player's own turn: the player turns count both.
                first.push(f64::from((earliest.turn + 1) / 2));
                *played += record.played[player]
                    .iter()
                    .filter(|id| **id == pile.def_id)
                    .count();
            }
        }
    }
    let mut rows: Vec<CardRow> = rows
        .into_values()
        .map(|(mut row, first, played)| {
            row.in_winners /= row.offered.max(1) as f64;
            row.first_turn = mean(&first);
            row.played = played as f64 / row.bought.max(1) as f64;
            row
        })
        .collect();
    rows.sort_by(|a, b| {
        let share = |row: &CardRow| row.bought as f64 / row.offered.max(1) as f64;
        (a.kind as u8)
            .cmp(&(b.kind as u8))
            .then(share(b).total_cmp(&share(a)))
            .then(a.id.cmp(&b.id))
    });
    rows
}

fn over_target(rows: &[CardRow]) -> Vec<String> {
    rows.iter()
        .filter(|row| row.kind == PileKind::Draft && row.in_winners > TARGET_IN_WINNERS)
        .map(|row| row.id.clone())
        .collect()
}

fn turn_rows(records: &[(usize, JlardsRecord)]) -> Vec<TurnRow> {
    let mut rows: BTreeMap<i32, TurnRow> = BTreeMap::new();
    for row in records.iter().flat_map(|(_, record)| &record.rows) {
        let sum = rows.entry(row.turn).or_default();
        sum.turn = row.turn;
        sum.sides += 1;
        sum.mana += f64::from(row.mana);
        sum.valor += f64::from(row.valor);
        sum.health += f64::from(row.health);
        sum.board += f64::from(row.board);
    }
    rows.into_values()
        .map(|mut row| {
            let sides = row.sides as f64;
            row.mana /= sides;
            row.valor /= sides;
            row.health /= sides;
            row.board /= sides;
            row
        })
        .collect()
}

fn deck_rows(records: &[(usize, JlardsRecord)]) -> Vec<DeckRow> {
    let mut rows: BTreeMap<usize, DeckRow> = BTreeMap::new();
    for row in records.iter().flat_map(|(_, record)| &record.rows) {
        let from = row.deck / DECK_STEP * DECK_STEP;
        let sum = rows.entry(from).or_default();
        sum.from = from;
        sum.turns += 1;
        sum.mana += f64::from(row.mana);
        sum.most_mana = sum.most_mana.max(row.mana);
    }
    rows.into_values()
        .map(|row| DeckRow {
            mana: row.mana / row.turns as f64,
            ..row
        })
        .collect()
}

/// The games a minute of a run that played `played` games; none to speak of when it played none.
fn rate(played: usize, seconds: f64) -> Option<f64> {
    (played > 0).then(|| played as f64 * SECONDS_PER_MINUTE / seconds.max(f64::EPSILON))
}

fn report_of(
    records: &[(usize, JlardsRecord)],
    timings: &BTreeMap<usize, GameTiming>,
    seconds: f64,
) -> Report {
    let mut a = Share::default();
    let mut player_one = Share::default();
    let mut reasons: BTreeMap<String, usize> = BTreeMap::new();
    let mut purchases: BTreeMap<String, f64> = BTreeMap::new();
    let mut lengths: Vec<i32> = Vec::new();
    let mut valor: Vec<f64> = Vec::new();
    let (mut in_target, mut at_limit, mut by_valor) = (Share::default(), Share::default(), Share::default());
    let mut rounds: Vec<(usize, usize)> = Vec::new();
    let mut draws = 0;
    let mut faults = 0;
    let (mut nodes, mut most_nodes, mut decisions) = (0, 0, 0);
    let (mut slowest_ms, mut slowest_seed, mut ms_total, mut timed) = (None, None, 0.0, 0usize);
    let sides = (records.len() * PLAYER_IDS.len()) as f64;
    for (game, record) in records {
        a.add(won(record, seat_of_a(*game)));
        player_one.add(won(record, PlayerId::P1));
        let turns = (record.turns + 1) / 2;
        lengths.push(turns);
        let limit = record.turns >= TURN_CAP_PLAYER_TURNS;
        in_target.add(f64::from(u8::from(TARGET_TURNS.contains(&turns))));
        at_limit.add(f64::from(u8::from(limit)));
        let on_valor = record
            .result
            .is_some_and(|result| result.reason == GameOverReason::Valor);
        by_valor.add(f64::from(u8::from(on_valor && !limit)));
        if record.came_round > 0 {
            rounds.push((*game, record.came_round));
        }
        faults += record.faults.len() + record.fallbacks;
        if let Some(timing) = timings.get(game) {
            ms_total += timing.ms_total;
            timed += timing.timed;
            if let Some(ms) = timing.slowest_ms
                && slowest_ms.is_none_or(|held| ms > held)
            {
                slowest_ms = Some(ms);
                slowest_seed = Some(record.seed.clone());
            }
        }
        let reason = match record.result {
            Some(result) => {
                draws += usize::from(result.winner == Winner::Draw);
                result.reason.to_string()
            }
            None => "unfinished".to_string(),
        };
        *reasons.entry(reason).or_default() += 1;
        for player in PLAYER_IDS {
            nodes += record.nodes[player];
            most_nodes = most_nodes.max(record.most_nodes[player]);
            decisions += record.decisions[player];
            valor.push(f64::from(record.valor[player]));
            for bought in &record.bought[player] {
                let kind = record
                    .piles
                    .iter()
                    .find(|pile| pile.def_id == bought.def_id)
                    .map_or("other", |pile| kind_name(pile.kind));
                *purchases.entry(kind.to_string()).or_default() += 1.0 / sides;
            }
        }
    }
    lengths.sort_unstable();
    let tenth = |tenths: usize| {
        let at = (lengths.len() * tenths / 10).min(lengths.len().saturating_sub(1));
        lengths.get(at).copied().unwrap_or(0)
    };
    let mut game_rows: Vec<GameRow> = records
        .iter()
        .map(|(game, record)| {
            let (winner, reason) = outcome(record.result);
            let timing = timings.get(game);
            GameRow {
                game: *game,
                seed: record.seed.clone(),
                a_seat: seat_of_a(*game),
                winner,
                reason,
                actions: record.log.len(),
                decisions: record.decision_rows.clone(),
                slowest_decision_ms: timing.and_then(|timing| timing.slowest_ms),
                slowest_decision_seat: timing.and_then(|timing| timing.slowest_seat),
                slowest_decision_at: timing.and_then(|timing| timing.slowest_at),
            }
        })
        .collect();
    game_rows.sort_by_key(|row| row.game);
    let cards = card_rows(records);
    Report {
        games: records.len(),
        played: records.len(),
        seconds,
        games_a_minute: rate(records.len(), seconds),
        game_rows,
        a,
        player_one,
        draws,
        turns_each: mean(&lengths.iter().map(|turns| f64::from(*turns)).collect::<Vec<_>>()),
        turns_tenths: (0..=10).map(tenth).collect(),
        in_target,
        at_limit,
        by_valor,
        came_round: rounds.len(),
        most_came_round: rounds.iter().map(|(_, cards)| *cards).max().unwrap_or(0),
        first_came_round: rounds.first().map(|(game, _)| *game),
        reasons,
        purchases,
        final_valor: mean(&valor),
        draft_cards: cards.iter().filter(|row| row.kind == PileKind::Draft).count(),
        over_target: over_target(&cards),
        cards,
        turns: turn_rows(records),
        decks: deck_rows(records),
        nodes: nodes as f64 / decisions.max(1) as f64,
        most_nodes,
        decisions,
        faults,
        slowest_decision_ms: slowest_ms,
        slowest_decision_seed: slowest_seed,
        mean_decision_ms: (timed > 0).then_some(ms_total / timed as f64),
    }
}

fn pace(report: &Report) -> String {
    let Some(rate) = report.games_a_minute else {
        return format!("{} games, all from the save file", report.games);
    };
    let took = format!("in {:.1} s ({rate:.0} a minute)", report.seconds);
    if report.played == report.games {
        format!("{} games {took}", report.games)
    } else {
        format!(
            "{} games, {} of them played now {took}",
            report.games, report.played
        )
    }
}

fn print_report(report: &Report) {
    println!("{}", pace(report));
    println!(
        "{} decisions, {:.0} nodes each and {} at most",
        report.decisions, report.nodes, report.most_nodes
    );
    match (
        report.slowest_decision_ms,
        &report.slowest_decision_seed,
        report.mean_decision_ms,
    ) {
        (Some(ms), Some(seed), Some(mean)) => {
            println!("slowest AI decision: {ms:.1} ms ({seed}); mean AI decision {mean:.1} ms")
        }
        _ => println!("slowest AI decision: none timed"),
    }
    println!(
        "policy a wins {}, Player 1 wins {}, {} draws",
        report.a.text(),
        report.player_one.text(),
        report.draws
    );
    println!(
        "turns each: {:.1} on average; by tenths of the games {:?}",
        report.turns_each, report.turns_tenths
    );
    println!(
        "{} to {} turns each: {}; at the turn limit: {}; won by reaching the Valor goal: {}",
        TARGET_TURNS.start(),
        TARGET_TURNS.end(),
        report.in_target.text(),
        report.at_limit.text(),
        report.by_valor.text()
    );
    if let Some(game) = report.first_came_round {
        println!(
            "a deck came round within one turn in {} games, {} cards at most; first in game {game}",
            report.came_round, report.most_came_round
        );
    }
    let reasons: Vec<String> = report
        .reasons
        .iter()
        .map(|(reason, count)| {
            format!(
                "{reason} {:.1}%",
                PERCENT * *count as f64 / report.games.max(1) as f64
            )
        })
        .collect();
    println!("won by: {}", reasons.join(", "));
    let purchases: Vec<String> = report
        .purchases
        .iter()
        .map(|(kind, count)| format!("{kind} {count:.1}"))
        .collect();
    println!(
        "a side buys: {}; it ends on {:.1} Valor",
        purchases.join(", "),
        report.final_valor
    );
    println!("\n turn  sides   mana  valor health  board");
    for row in report.turns.iter().filter(|row| row.turn <= TURNS_SHOWN) {
        println!(
            "{:5} {:6} {:6.1} {:6.1} {:6.1} {:6.1}",
            row.turn, row.sides, row.mana, row.valor, row.health, row.board
        );
    }
    println!("\ndeck size   turns   mana  most");
    for row in &report.decks {
        println!(
            "{:4}-{:<4} {:7} {:6.1} {:5}",
            row.from,
            row.from + DECK_STEP - 1,
            row.turns,
            row.mana,
            row.most_mana
        );
    }
    println!(
        "\nkind     offered  bought radiant  a side  win-if-bought   win-alone  in-winner  turn  plays  card"
    );
    for row in &report.cards {
        println!(
            "{:8} {:7} {:7} {:7} {:6.0}% {:>14} {:10.0}% {:9.0}% {:5.1} {:6.1}  {} ({})",
            kind_name(row.kind),
            row.offered,
            row.bought,
            row.radiant,
            PERCENT * row.bought_by.of / (2.0 * row.offered.max(1) as f64),
            row.bought_by.text(),
            PERCENT * row.alone.rate(),
            PERCENT * row.in_winners,
            row.first_turn,
            row.played,
            row.name,
            row.id
        );
    }
    println!(
        "\nin over {:.0}% of the winners' decks: {} of {} draft cards on offer: {}",
        PERCENT * TARGET_IN_WINNERS,
        report.over_target.len(),
        report.draft_cards,
        report.over_target.join(", ")
    );
}

/// R4607000: the save file's header. The policies' `Debug` text holds every weight and the strength.
fn save_header(args: &Args) -> anyhow::Result<SaveHeader> {
    Ok(SaveHeader {
        v: FORK_SAVE_VERSION,
        screen: "jlards".to_string(),
        set: format!(
            "jlards|join={}|from={}|cards={}{}",
            args.join,
            args.from,
            args.cards.join(","),
            level_flag(args)
        ),
        seed: args.seed.clone(),
        games: i32::try_from(args.games)?,
        extend: args.extend.is_some(),
        paired: false,
        a_skill: AI_SKILL_MAX,
        b_skill: AI_SKILL_MAX,
        format: None,
        budget: AI_GATE_BUDGET,
        fork_rollouts: 0,
        fork_max_per_game: 0,
        catalog: jackioh_cards::catalog_version().to_string(),
        a_label: format!("{:?}", args.a),
        b_label: format!("{:?}", args.b),
        a_info: None,
        b_info: None,
    })
}

/// R4607000: one `JlardsTurnRow` as the save file holds it (`JlardsTurnRow` itself is not `Serialize`).
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
struct JlardsTurnSave {
    turn: i32,
    player: PlayerId,
    mana: i32,
    buys: i32,
    valor: i32,
    health: i32,
    board: i32,
    deck: usize,
}

impl JlardsTurnSave {
    fn of(row: &JlardsTurnRow) -> Self {
        Self {
            turn: row.turn,
            player: row.player,
            mana: row.mana,
            buys: row.buys,
            valor: row.valor,
            health: row.health,
            board: row.board,
            deck: row.deck,
        }
    }

    fn row(&self) -> JlardsTurnRow {
        JlardsTurnRow {
            turn: self.turn,
            player: self.player,
            mana: self.mana,
            buys: self.buys,
            valor: self.valor,
            health: self.health,
            board: self.board,
            deck: self.deck,
        }
    }
}

/// R4607000: one decision as the save file holds it (`JlardsDecisionRow` itself is `Serialize`
/// only, so the save mirrors it field for field).
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
struct JlardsDecisionSave {
    turn: i32,
    seat: PlayerId,
    action: Option<ActionBody>,
    reason: Option<DecisionReason>,
    nodes: usize,
    determinizations: usize,
    fallback: bool,
    sim_panics: usize,
}

impl JlardsDecisionSave {
    fn of(row: &JlardsDecisionRow) -> Self {
        Self {
            turn: row.turn,
            seat: row.seat,
            action: row.action.clone(),
            reason: row.reason,
            nodes: row.nodes,
            determinizations: row.determinizations,
            fallback: row.fallback,
            sim_panics: row.sim_panics,
        }
    }

    fn row(&self) -> JlardsDecisionRow {
        JlardsDecisionRow {
            turn: self.turn,
            seat: self.seat,
            action: self.action.clone(),
            reason: self.reason,
            nodes: self.nodes,
            determinizations: self.determinizations,
            fallback: self.fallback,
            sim_panics: self.sim_panics,
        }
    }
}

/// R4607000: one finished game as the save file holds it: the full record, so a resumed run prints the same
/// report, and policy `a`'s seat.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
struct SavedJlardsGame {
    a_seat: PlayerId,
    seed: String,
    result: Option<GameResult>,
    turns: i32,
    piles: Vec<Pile>,
    bought: PerPlayer<Vec<BoughtCard>>,
    played: PerPlayer<Vec<String>>,
    valor: PerPlayer<i32>,
    health: PerPlayer<i32>,
    rows: Vec<JlardsTurnSave>,
    log: Vec<Action>,
    decisions: PerPlayer<usize>,
    nodes: PerPlayer<usize>,
    most_nodes: PerPlayer<usize>,
    came_round: usize,
    decision_rows: Vec<JlardsDecisionSave>,
    fallbacks: usize,
    faults: Vec<String>,
}

impl SavedJlardsGame {
    fn of(a_seat: PlayerId, record: &JlardsRecord) -> Self {
        Self {
            a_seat,
            seed: record.seed.clone(),
            result: record.result,
            turns: record.turns,
            piles: record.piles.clone(),
            bought: record.bought.clone(),
            played: record.played.clone(),
            valor: record.valor.clone(),
            health: record.health.clone(),
            rows: record.rows.iter().map(JlardsTurnSave::of).collect(),
            log: record.log.clone(),
            decisions: record.decisions.clone(),
            nodes: record.nodes.clone(),
            most_nodes: record.most_nodes.clone(),
            came_round: record.came_round,
            decision_rows: record.decision_rows.iter().map(JlardsDecisionSave::of).collect(),
            fallbacks: record.fallbacks,
            faults: record.faults.clone(),
        }
    }

    fn record(&self) -> JlardsRecord {
        JlardsRecord {
            seed: self.seed.clone(),
            result: self.result,
            turns: self.turns,
            piles: self.piles.clone(),
            bought: self.bought.clone(),
            played: self.played.clone(),
            valor: self.valor.clone(),
            health: self.health.clone(),
            rows: self.rows.iter().map(|row| row.row()).collect(),
            log: self.log.clone(),
            decisions: self.decisions.clone(),
            nodes: self.nodes.clone(),
            most_nodes: self.most_nodes.clone(),
            came_round: self.came_round,
            decision_rows: self.decision_rows.iter().map(|row| row.row()).collect(),
            fallbacks: self.fallbacks,
            faults: self.faults.clone(),
        }
    }
}

/// A record's winner and reason as `gameRows` and the compare name them.
fn outcome(result: Option<GameResult>) -> (String, String) {
    match result {
        Some(result) => (result.winner.to_string(), result.reason.to_string()),
        None => ("unfinished".to_string(), "unfinished".to_string()),
    }
}

impl SavedGame for SavedJlardsGame {
    fn seed(&self) -> &str {
        &self.seed
    }

    fn score(&self) -> f64 {
        score_of(&outcome(self.result).0, &self.a_seat.to_string())
    }

    fn identity(&self) -> String {
        let (winner, reason) = outcome(self.result);
        format!(
            "{}: {winner} by {reason} after {} actions",
            self.seed,
            self.log.len()
        )
    }
}

/// R4607000, R4319000: the games of a `--save` run, and how many of them `play` played now.
/// R10836000: only the games played now carry timing (resumed ones keep none, their wall time being
/// unknown). The identity replays `play_saved` runs of saved games time them too, so the run drops
/// every timing for a game its save file already held.
fn saved_records(
    args: &Args,
    save: &Path,
    planned: &[PlannedGame],
    play: &(dyn Fn(&PlannedGame) -> TimedGame + Sync),
) -> anyhow::Result<(Vec<(usize, TimedGame)>, usize)> {
    jackioh_cards::register_all();
    let before = crate::paired_save::saved_numbers(save)?;
    let fresh: Mutex<BTreeMap<i32, (GameTiming, Option<SlowJlardsDecision>)>> = Mutex::new(BTreeMap::new());
    let screen = PairedScreen {
        save,
        header: save_header(args)?,
        other: args.extend.as_deref(),
        matchups: 1,
    };
    let run = on_threads(args, || {
        play_saved(&screen, &|number| {
            let game = usize::try_from(number - 1)
                .ok()
                .and_then(|at| planned.get(at))
                .ok_or_else(|| anyhow::anyhow!("game {number} is past the run's plan"))?;
            let played = play(game);
            let saved = SavedJlardsGame::of(seat_of_a(game.position), &played.record);
            fresh
                .lock()
                .map_err(|_| anyhow::anyhow!("arena: save: the fresh timings lock is poisoned"))?
                .insert(number, (played.timing, played.judged));
            Ok(saved)
        })
    })??;
    let mut fresh = fresh
        .into_inner()
        .map_err(|_| anyhow::anyhow!("arena: save: the fresh timings lock is poisoned"))?;
    let timed = planned
        .iter()
        .zip(&run.games)
        .enumerate()
        .map(|(at, (game, saved))| {
            let record = saved.record();
            let number = i32::try_from(at + 1).unwrap_or(i32::MAX);
            let (timing, judged) = if before.contains(&number) {
                (GameTiming::default(), None)
            } else {
                fresh.remove(&number).unwrap_or_default()
            };
            (
                game.position,
                TimedGame {
                    record,
                    timing,
                    judged,
                },
            )
        })
        .collect();
    Ok((timed, run.played))
}

pub fn run(args: Args) -> anyhow::Result<()> {
    if args.games == 0 {
        bail!("--games must be at least 1");
    }
    if args.extend.is_some() && args.cards.len() > 1 {
        // Several ids rotate over the games asked for, so a longer plan is not a shorter one played on.
        bail!("--extend takes one --cards id: the games picked for several change with their number");
    }
    let (planned, scanned) = planned_games(&args)?;
    if !args.cards.is_empty() {
        eprintln!(
            "cards {}: {} game(s) whose shops hold one, of {} {}:<n> shops scanned",
            args.cards.join(","),
            planned.len(),
            scanned,
            args.seed,
        );
    }
    let started = Instant::now();
    let (timed, played) = match &args.save {
        Some(save) => saved_records(&args, save, &planned, &|game| play_timed(&args, game))?,
        None => (
            on_threads(&args, || play_all_timed(&args, &planned))?,
            planned.len(),
        ),
    };
    let mut records = Vec::with_capacity(timed.len());
    let mut timings = BTreeMap::new();
    let mut slowest: Vec<(usize, SlowJlardsDecision)> = Vec::new();
    for (position, game) in timed {
        if let Some(slow) = game.judged {
            slowest.push((position, slow));
        }
        timings.insert(position, game.timing);
        records.push((position, game.record));
    }
    let report = report_of(&records, &timings, started.elapsed().as_secs_f64()).having_played(played);
    if args.json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        print_report(&report);
    }
    let faulty = records.iter().flat_map(|(game, record)| {
        let fell_back = (record.fallbacks > 0).then(|| format!("{} fallback(s)", record.fallbacks));
        record
            .faults
            .iter()
            .cloned()
            .chain(fell_back)
            .map(move |fault| (*game, fault))
    });
    let replay_at: BTreeMap<usize, &PlannedGame> = planned.iter().map(|game| (game.position, game)).collect();
    for (game, fault) in faulty.take(FAULTS_SHOWN) {
        let planned_game = replay_at.get(&game).copied();
        let replay = planned_game.map_or_else(|| again_flags(&args, game), |game| fault_replay(&args, game));
        if args.cards.is_empty() {
            eprintln!("game {game}: {fault} (again with {replay})");
        } else {
            let index = planned_game.map_or(game, |game| game.index);
            eprintln!(
                "game {game} ({}:{index}): {fault} (again with {replay})",
                args.seed
            );
        }
    }
    if report.faults > 0 {
        bail!("{} fault(s)", report.faults);
    }
    // R10836000: the slowest Hard decision of the games played now, re-timed through the yardstick. A
    // run with no Hard seat has none, so no clock fails it.
    let slowest = slowest
        .iter()
        .filter_map(|(position, slow)| Some((*replay_at.get(position)?, slow)))
        .reduce(|held, next| {
            if next.1.elapsed > held.1.elapsed {
                next
            } else {
                held
            }
        });
    if let Some((game, slow)) = slowest {
        match slowest_position_line(slow) {
            Ok(line) => eprintln!("[jlards-sim slowest-position] {line}"),
            Err(error) => bail!("jlards-sim failed on time: the slowest position: {error:#}"),
        }
        let replay = fault_replay(&args, game);
        timing_verdict(retimed_slowest(Some(slow))?.as_ref(), &replay)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paired_save::TestSaves;
    use jackioh_ai::play_jlards;
    use jackioh_engine::GameResult;
    use jackioh_engine::jlards::BoughtCard;
    use std::sync::Mutex;

    fn args(games: usize) -> Args {
        Args {
            games,
            a: Box::new(JlardsPolicy::Random),
            b: Box::new(JlardsPolicy::Random),
            seed: "jlards-sim-test".to_string(),
            from: 0,
            cards: Vec::new(),
            complexity: JLARDS_COMPLEXITY_DEFAULT,
            join: DEFAULT_JOIN.to_string(),
            threads: None,
            json: false,
            save: None,
            extend: None,
        }
    }

    fn planned(args: &Args) -> Vec<PlannedGame> {
        planned_games(args).expect("no --cards: nothing to refuse").0
    }

    #[test]
    fn a_perf_game_counts_the_same_actions_twice() {
        jackioh_cards::register_all();
        let piles = dealt_piles("jlards-sim-perf", 0);
        let actions = || {
            perf_game("jlards-sim-perf", 0, &piles)
                .unwrap_or_else(|error| panic!("{error}"))
                .log
                .len()
        };
        let first = actions();
        assert!(first > 0, "a perf game plays no action");
        let second = actions();
        assert_eq!(second, first, "the same seed plays the same game twice");
    }

    #[test]
    fn a_broken_perf_game_is_an_error() {
        jackioh_cards::register_all();
        let quick = JlardsPolicy::parse("quick").expect("quick parses");
        let record = play_jlards("jlards-sim-perf:9", &PerPlayer::new(quick, quick));
        assert_eq!(
            check_perf_record(&record, "jlards-sim-perf", 9),
            Ok(()),
            "{record:?}"
        );
        for broken in [
            JlardsRecord {
                faults: vec!["boom".to_string()],
                ..record.clone()
            },
            JlardsRecord {
                fallbacks: record.fallbacks + 1,
                ..record.clone()
            },
            JlardsRecord {
                result: None,
                ..record.clone()
            },
        ] {
            let Err(error) = check_perf_record(&broken, "jlards-sim-perf", 9) else {
                panic!("a broken perf game must fail: {broken:?}");
            };
            for needed in [
                "jlards game 9",
                "jlards-sim --seed jlards-sim-perf --from 9 --games 1",
            ] {
                assert!(error.contains(needed), "{error:?} lacks {needed:?}");
            }
        }
    }

    #[test]
    fn a_fuzz_replay_line_plays_the_fuzz_seed() {
        use clap::Parser;
        #[derive(Parser)]
        struct Cli {
            #[command(flatten)]
            args: Args,
        }
        let line = crate::fuzz::jlards_ai_replay(7);
        let flags = line
            .strip_prefix("cargo jackioh jlards-sim ")
            .expect("a jlards-sim command");
        let parsed = Cli::try_parse_from(std::iter::once("jlards-sim").chain(flags.split(' ')));
        let mut replay = parsed.unwrap_or_else(|error| panic!("{line}: {error}")).args;
        let quick = JlardsPolicy::parse("quick").expect("quick parses");
        assert_eq!((*replay.a, *replay.b), (quick, quick));
        assert!(line.ends_with(&again_flags(&replay, 7)), "{line}");
        (replay.a, replay.b) = (Box::new(JlardsPolicy::Random), Box::new(JlardsPolicy::Random));
        let records = play_all(&replay, &planned(&replay));
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].1.seed, crate::fuzz::GameSetup::jlards(7).stream(""));
        let plain = args(1);
        assert_eq!(play_all(&plain, &planned(&plain))[0].1.seed, "jlards-sim-test:0");
        let line = ["jlards-sim", "--cards", "jlorejlards-001", "--join", "-"];
        assert!(
            Cli::try_parse_from(line).is_err(),
            "a card run searches `<seed>:<n>` shops"
        );
    }

    #[test]
    fn a_run_plays_whole_games_and_counts_every_one_once() {
        let games = 6;
        let played = args(games);
        let records = play_all(&played, &planned(&played));
        let again = play_all(&played, &planned(&played));
        assert_eq!(records, again, "a run is a function of its flags");
        let report = report_of(&records, &BTreeMap::new(), 1.0);
        assert_eq!(report.games, games);
        assert_eq!(report.faults, 0, "{records:?}");
        assert_eq!(report.reasons.values().sum::<usize>(), games);
        assert!(!report.reasons.contains_key("unfinished"));
        assert_eq!(report.a.of, games as f64);
        assert_eq!(report.player_one.of, games as f64);
        let resources = report.cards.iter().filter(|row| row.kind == PileKind::Resource);
        for row in resources {
            assert_eq!(row.offered, games, "{}", row.id);
        }
        let begun: usize = report.turns.iter().map(|row| row.sides).sum();
        assert_eq!(report.decks.iter().map(|row| row.turns).sum::<usize>(), begun);
        let first = report.turns.first().unwrap();
        assert_eq!(
            (first.turn, first.sides),
            (1, games * 2),
            "each side's first turn"
        );
    }

    #[test]
    fn a_report_counts_the_targets_games() {
        let (_, played) = play_all(&args(1), &planned(&args(1))).remove(0);
        let ended = |player_turns: i32, reason: GameOverReason, came_round: usize| {
            let mut record = played.clone();
            record.turns = player_turns;
            record.came_round = came_round;
            record.result = record.result.map(|result| GameResult { reason, ..result });
            record
        };
        let records: Vec<(usize, JlardsRecord)> = [
            // 8 turns each, then 9, 15 and 16.
            ended(16, GameOverReason::Valor, 0),
            ended(17, GameOverReason::HeroDeath, 0),
            ended(30, GameOverReason::Valor, 2),
            ended(31, GameOverReason::HeroDeath, 4),
            // Valor decides at the limit too, but nobody reached the goal.
            ended(TURN_CAP_PLAYER_TURNS, GameOverReason::Valor, 0),
        ]
        .into_iter()
        .enumerate()
        .collect();
        let report = report_of(&records, &BTreeMap::new(), 1.0);
        assert_eq!((report.in_target.won, report.in_target.of), (2.0, 5.0));
        assert_eq!(report.at_limit.won, 1.0);
        assert_eq!(report.by_valor.won, 2.0);
        assert_eq!(
            (report.came_round, report.most_came_round, report.first_came_round),
            (2, 4, Some(2))
        );
    }

    #[test]
    fn a_report_names_each_draft_card_over_the_winners_target() {
        let (_, played) = play_all(&args(1), &planned(&args(1))).remove(0);
        let of_kind = |kind: PileKind| {
            let ids = played.piles.iter().filter(|pile| pile.kind == kind);
            ids.map(|pile| pile.def_id.clone()).collect::<Vec<_>>()
        };
        let drafts = of_kind(PileKind::Draft);
        let resource = of_kind(PileKind::Resource).remove(0);
        let copy = |id: &String| BoughtCard {
            def_id: id.clone(),
            radiant: false,
            turn: 1,
        };
        // Both sides buy the first draft card and a Resource in all four games, and the second in three: 75%, no more.
        let records: Vec<(usize, JlardsRecord)> = (0..4)
            .map(|game| {
                let mut record = played.clone();
                let mut bought = vec![copy(&drafts[0]), copy(&resource)];
                if game < 3 {
                    bought.push(copy(&drafts[1]));
                }
                record.bought = PerPlayer::new(bought.clone(), bought);
                (game, record)
            })
            .collect();
        let report = report_of(&records, &BTreeMap::new(), 1.0);
        assert_eq!(report.draft_cards, drafts.len());
        assert_eq!(report.over_target, vec![drafts[0].clone()]);
    }

    #[test]
    fn r10634000_each_game_row_lists_its_decisions() {
        let quick = JlardsPolicy::parse("quick").expect("quick parses");
        let played = Args {
            a: Box::new(quick),
            b: Box::new(JlardsPolicy::Random),
            ..args(1)
        };
        let json = |report: &Report| serde_json::to_value(report).expect("report serializes");
        let report = json(&report_of(
            &play_all(&played, &planned(&played)),
            &BTreeMap::new(),
            1.0,
        ));
        let rows = report["gameRows"][0]["decisions"].as_array().expect("decisions");
        assert_eq!(report["decisions"], rows.len());
        for row in rows {
            let keys: Vec<&str> = row
                .as_object()
                .expect("a row")
                .keys()
                .map(String::as_str)
                .collect();
            assert_eq!(keys.len(), 8, "{keys:?}");
            assert!(row["turn"].is_i64() && row["nodes"].is_u64() && row["determinizations"].is_u64());
            assert!(row["action"]["type"].is_string(), "{row}");
            assert_eq!(
                row["reason"].is_null(),
                row["seat"] == "p2",
                "random play has no reason"
            );
            assert_eq!((&row["fallback"], &row["simPanics"]), (&false.into(), &0.into()));
        }
        let again = json(&report_of(
            &play_all(&played, &planned(&played)),
            &BTreeMap::new(),
            2.0,
        ));
        assert_eq!(
            report["gameRows"], again["gameRows"],
            "a run is a function of its flags"
        );
    }

    #[test]
    fn jlards_sim_json_lists_each_game_row() {
        let played = args(6);
        let records = play_all(&played, &planned(&played));
        let report = report_of(&records, &BTreeMap::new(), 1.0);
        assert_eq!(report.game_rows.len(), 6);
        let mut games: Vec<usize> = report.game_rows.iter().map(|row| row.game).collect();
        games.sort_unstable();
        assert_eq!(games, vec![0, 1, 2, 3, 4, 5]);
        for row in &report.game_rows {
            assert_eq!(row.seed, format!("jlards-sim-test:{}", row.game));
            assert_eq!(row.a_seat, seat_of_a(row.game));
            assert!(["p1", "p2", "draw", "unfinished"].contains(&row.winner.as_str()));
            assert!(!row.reason.is_empty());
            assert!(row.actions > 0);
        }
        let json = serde_json::to_value(&report).expect("report serializes");
        let rows = json.get("gameRows").expect("gameRows in --json");
        assert_eq!(rows.as_array().expect("rows array").len(), 6);
        let again = report_of(&play_all(&played, &planned(&played)), &BTreeMap::new(), 2.0);
        let again_json = serde_json::to_value(&again).expect("report serializes");
        assert_eq!(
            json.get("gameRows"),
            again_json.get("gameRows"),
            "repeat runs agree"
        );
    }

    #[test]
    fn r10807000_a_level_is_in_the_replay_and_the_save_of_its_games() {
        let mut level = args(1);
        let whole = save_header(&level).expect("a header").set;
        level.complexity = 1;
        assert_eq!(
            again_flags(&level, 3),
            "--seed jlards-sim-test --from 3 --games 1 --complexity 1"
        );
        assert_ne!(save_header(&level).expect("a header").set, whole);
        // The path the command plays, timed (R10836000).
        let played = records_of(&play_all_timed(&level, &planned(&level)));
        let piles = &played[0].1.piles;
        let pool = jackioh_engine::jlards::levels::draft_pool(1);
        assert!(
            piles.iter().all(|pile| match pile.kind {
                PileKind::Draft => pool.contains(&pile.def_id.as_str()),
                kind => kind != PileKind::Prophet,
            }),
            "a level 1 game sells {piles:?}"
        );
    }

    #[test]
    fn card_fault_replay_swaps_policies_only_when_parity_differs() {
        let mut carded = args(2);
        carded.cards = vec!["jlorejlards-001".to_string()];
        let replay = |position: usize, index: usize| {
            fault_replay(
                &carded,
                &PlannedGame {
                    position,
                    index,
                    seed: format!("{}:{index}", carded.seed),
                },
            )
        };
        assert_eq!(replay(0, 0), "--seed jlards-sim-test --from 0 --games 1");
        assert_eq!(replay(1, 17), "--seed jlards-sim-test --from 17 --games 1");
        assert_eq!(
            replay(0, 17),
            "--seed jlards-sim-test --from 17 --games 1 with --a/--b swapped"
        );
        assert_eq!(
            replay(1, 2),
            "--seed jlards-sim-test --from 2 --games 1 with --a/--b swapped"
        );
        // A plain run seats by its own index, so its replay never swaps.
        let plain = args(2);
        assert_eq!(
            fault_replay(
                &plain,
                &PlannedGame {
                    position: 3,
                    index: 3,
                    seed: "jlards-sim-test:3".to_string(),
                },
            ),
            "--seed jlards-sim-test --from 3 --games 1"
        );
    }

    #[test]
    fn card_fault_replay_with_swapped_policies_replays_the_game() {
        // Position 1 seats `a` at P2, while `--from 2` seats `a` at P1: the parities differ.
        let mut carded = args(1);
        *carded.a = JlardsPolicy::parse("quick").expect("quick parses");
        *carded.b = JlardsPolicy::Random;
        carded.seed = "jlards-sim-replay-test".to_string();
        carded.cards = vec!["jlorejlards-001".to_string()];
        let game = PlannedGame {
            position: 1,
            index: 2,
            seed: format!("{}:2", carded.seed),
        };
        assert_eq!(
            fault_replay(&carded, &game),
            format!("--seed {} --from 2 --games 1 with --a/--b swapped", carded.seed)
        );
        assert_ne!(
            seat_of_a(game.position),
            seat_of_a(game.index),
            "the test needs the mismatched seats it claims"
        );
        let played = play_all(&carded, std::slice::from_ref(&game));
        // The printed replay seats by `seat_of_a(2)` with `a`/`b` swapped, which seats both
        // policies back where the card run sat them.
        let replayed = play_jlards(&game.seed, &PerPlayer::new(*carded.b, *carded.a));
        assert_eq!(played.len(), 1);
        assert_eq!(
            played[0].1, replayed,
            "the swapped replay plays the faulted game again"
        );
    }

    #[test]
    fn cards_refuses_an_id_no_searched_seed_holds() {
        let mut refused = args(2);
        refused.cards = vec!["no-such-card".to_string()];
        let error = planned_games(&refused).expect_err("an id no shop holds must refuse");
        for needed in ["--cards", "no-such-card", "jlards-sim-test"] {
            assert!(error.to_string().contains(needed), "{error:#}");
        }
        // A real id held nowhere in a one-shop window refuses the same way, before any game plays.
        let shops = crate::jlards_shops::shops_in("jlards-sim-cards-test", 0, 1);
        let missing = crate::jlards_shops::sold_ids()
            .into_iter()
            .map(str::to_string)
            .find(|id| !shops[0].1.contains(id))
            .expect("one shop cannot hold the whole catalog");
        let picked = crate::jlards_shops::select_card_games(
            "jlards-sim-cards-test",
            std::slice::from_ref(&missing),
            2,
            1,
        );
        assert!(picked.picked.is_empty());
        assert_eq!(picked.unheld, [missing]);
    }

    #[test]
    fn cards_refuses_a_search_that_fills_fewer_games_than_asked() {
        let mut short = args(5);
        short.cards = vec!["jlorejlards-001".to_string()];
        // Every shop holds it, so a three-shop window fills three of the five games.
        let select = |games| crate::jlards_shops::select_card_games(&short.seed, &short.cards, games, 3);
        let error = check_selection(&short, &select(5)).expect_err("a short run must refuse");
        for needed in ["asked for 5 games", "only 3 shops", "searched 3 shops"] {
            assert!(error.to_string().contains(needed), "{error:#}");
        }
        check_selection(&args(3), &select(3)).expect("a filled run plays");
    }

    #[test]
    fn cards_scan_limit_grows_with_the_games_asked_for() {
        use crate::jlards_shops::{CARD_SCAN_MIN, CARD_SCAN_PER_GAME, card_scan_max};
        assert_eq!(card_scan_max(2), CARD_SCAN_MIN);
        assert_eq!(card_scan_max(400), 400 * CARD_SCAN_PER_GAME);
        assert_eq!(card_scan_max(800), 800 * CARD_SCAN_PER_GAME);
    }

    #[test]
    fn cards_two_game_quick_run_plays_holding_shops_only() {
        // A card shop 0 does not hold but two of the first 64 shops do: a plain `--from 0` run
        // then plays different seeds, so this test cannot pass with the filter bypassed.
        let seed = "jlards-sim-cards-test";
        let shops = crate::jlards_shops::shops_in(seed, 0, 64);
        let mut candidates: Vec<String> = crate::jlards_shops::sold_ids()
            .into_iter()
            .map(str::to_string)
            .collect();
        candidates.sort_unstable();
        let id = candidates
            .into_iter()
            .find(|id| {
                !shops[0].1.contains(id) && shops.iter().filter(|(_, held)| held.contains(id)).count() >= 2
            })
            .expect("some sold card is missed by shop 0 but held twice in the first 64 shops");
        let mut picked = args(2);
        *picked.a = JlardsPolicy::parse("quick").expect("quick parses");
        *picked.b = JlardsPolicy::parse("quick").expect("quick parses");
        picked.seed = seed.to_string();
        picked.cards = vec![id.clone()];
        let (selected, _) = planned_games(&picked).expect("the id is held in the scanned shops");
        assert_eq!(selected.len(), 2);
        let indices: Vec<usize> = selected.iter().map(|game| game.index).collect();
        assert!(
            !indices.contains(&0),
            "the filter mattered: shop 0 holds no {id}, yet the run plays {indices:?}"
        );
        let positions: Vec<usize> = selected.iter().map(|game| game.position).collect();
        assert_eq!(positions, [0, 1], "a card run renumbers its games from 0");
        let records = play_all(&picked, &selected);
        let again = play_all(&picked, &selected);
        assert_eq!(records, again, "a card run is a function of its flags");
        let report = report_of(&records, &BTreeMap::new(), 1.0);
        assert_eq!(report.games, 2);
        assert_eq!(report.faults, 0, "{records:?}");
        for (game, record) in &records {
            assert!(
                record.piles.iter().any(|pile| pile.def_id == id),
                "game {game} plays a shop holding the named id: {record:?}"
            );
        }
        assert_eq!(report.game_rows.len(), 2);
        for row in &report.game_rows {
            assert_eq!(row.seed, format!("{seed}:{}", indices[row.game]));
            assert_eq!(row.a_seat, seat_of_a(row.game));
            assert!(row.actions > 0);
        }
        // The plain `--from 0` run plays shops 0 and 1, which cannot both hold the id.
        let mut plain = args(2);
        plain.seed = seed.to_string();
        let plain_records = play_all(&plain, &planned(&plain));
        let plain_seeds: Vec<&str> = plain_records
            .iter()
            .map(|(_, record)| record.seed.as_str())
            .collect();
        let card_seeds: Vec<&str> = records.iter().map(|(_, record)| record.seed.as_str()).collect();
        assert_ne!(
            plain_seeds, card_seeds,
            "a filter bypass would play the plain run's seeds"
        );
        let again_json =
            serde_json::to_value(report_of(&again, &BTreeMap::new(), 2.0)).expect("report serializes");
        assert_eq!(
            serde_json::to_value(&report)
                .expect("report serializes")
                .get("gameRows"),
            again_json.get("gameRows"),
            "repeat runs agree"
        );
    }

    /// The report as `--json` prints it, without its two times.
    fn untimed(records: &[(usize, JlardsRecord)]) -> serde_json::Value {
        let mut json =
            serde_json::to_value(report_of(records, &BTreeMap::new(), 1.0)).expect("the report serializes");
        for timed in ["seconds", "gamesAMinute"] {
            json.as_object_mut().expect("a report is an object").remove(timed);
        }
        json
    }

    /// The records of timed games, for comparing a timed run with the untimed path.
    fn records_of(timed: &[(usize, TimedGame)]) -> Vec<(usize, JlardsRecord)> {
        timed
            .iter()
            .map(|(game, play)| (*game, play.record.clone()))
            .collect()
    }

    /// A game the tests' fake `play` closures stand in for, with no timing.
    fn unplayed(record: JlardsRecord) -> TimedGame {
        TimedGame {
            record,
            timing: GameTiming::default(),
            judged: None,
        }
    }

    #[test]
    fn jlards_save_resumes_a_cut_run_and_reports_what_the_uncut_one_does() {
        let saves = TestSaves::new("jlards-resume");
        let save = saves.path("run.save");
        let mut args = args(4);
        args.from = 3;
        args.threads = Some(3);
        let calls = Mutex::new(Vec::new());
        let run = |args: &Args| {
            saved_records(args, &save, &planned(args), &|game| {
                assert_eq!(rayon::current_num_threads(), 3, "--threads holds with --save");
                calls.lock().expect("no play panicked").push(game.position);
                unplayed(play_planned(args, game))
            })
        };
        let taken = || {
            let mut played = std::mem::take(&mut *calls.lock().expect("calls"));
            played.sort_unstable();
            played
        };
        let (uncut, played) = run(&args).expect("a fresh run plays");
        assert_eq!((played, taken()), (4, vec![3, 4, 5, 6]));
        assert_eq!(
            untimed(&records_of(&uncut)),
            untimed(&play_all(&args, &planned(&args)))
        );

        // A finished save plays nothing.
        let (again, played) = run(&args).expect("a finished save reports");
        assert_eq!((played, taken()), (0, vec![]));
        assert_eq!(untimed(&records_of(&again)), untimed(&records_of(&uncut)));

        // Two whole games and a torn third are left: the other two play, and the first saved one again.
        saves.cut("run.save", 2, true);
        let (resumed, played) = run(&args).expect("a cut save resumes");
        assert_eq!((played, taken().len()), (2, 3));
        assert_eq!(untimed(&records_of(&resumed)), untimed(&records_of(&uncut)));

        // Other agents, flags or seeds are refused before a game plays.
        type Change = fn(&mut Args);
        let changed: [(&str, Change); 7] = [
            ("for set", |args| args.from = 0),
            ("for set", |args| args.join = "-".to_string()),
            ("for seed", |args| args.seed = "other".to_string()),
            ("--games", |args| args.games = 5),
            ("--extend", |args| args.extend = Some("other.save".into())),
            ("for candidate", |args| {
                *args.a = JlardsPolicy::parse("quick").expect("a policy")
            }),
            ("for control", |args| {
                *args.b = JlardsPolicy::parse("quick").expect("a policy")
            }),
        ];
        for (field, change) in changed {
            let mut other = Args {
                a: args.a.clone(),
                b: args.b.clone(),
                seed: args.seed.clone(),
                join: args.join.clone(),
                cards: Vec::new(),
                save: None,
                extend: None,
                ..args
            };
            change(&mut other);
            let error = run(&other).expect_err("another run's save");
            assert!(error.to_string().contains(field), "{field}: {error:#}");
        }
        assert!(taken().is_empty());

        // Another AI behind the same flags is caught by the first saved game.
        saves.cut("run.save", 2, false);
        let error = saved_records(&args, &save, &planned(&args), &|game| {
            unplayed(JlardsRecord {
                log: Vec::new(),
                ..play_planned(&args, game)
            })
        })
        .expect_err("another AI's save");
        assert!(error.to_string().contains("not the saved"), "{error:#}");
    }

    #[test]
    fn r10836000_a_save_run_keeps_timing_only_for_the_games_it_played_now() {
        let saves = TestSaves::new("jlards-save-timing");
        let args = args(2);
        let save = saves.path("run.save");
        let play = |game: &PlannedGame| TimedGame {
            record: play_planned(&args, game),
            timing: timed_game(Some(9.0), Some(PlayerId::P1), Some(2), 3, 27.0),
            judged: None,
        };
        let (fresh, played) = saved_records(&args, &save, &planned(&args), &play).expect("a fresh run");
        assert_eq!(played, 2);
        assert!(fresh.iter().all(|(_, game)| game.timing.slowest_ms == Some(9.0)));
        // A rerun plays nothing: the identity replay times a saved game, but every timing drops.
        let (resumed, played) = saved_records(&args, &save, &planned(&args), &play).expect("a resume");
        assert_eq!(played, 0);
        assert!(resumed.iter().all(|(_, game)| game.timing.slowest_ms.is_none()));
        assert_eq!(records_of(&resumed), records_of(&fresh));
    }

    #[test]
    fn a_report_names_the_pace_of_the_games_it_played() {
        let record = play_planned(&args(1), &planned(&args(1))[0]);
        let records: Vec<(usize, JlardsRecord)> = (0..4).map(|game| (game, record.clone())).collect();
        assert_eq!(
            pace(&report_of(&records, &BTreeMap::new(), 2.0)),
            "4 games in 2.0 s (120 a minute)"
        );
        let resumed = report_of(&records, &BTreeMap::new(), 2.0).having_played(1);
        assert_eq!(
            pace(&resumed),
            "4 games, 1 of them played now in 2.0 s (30 a minute)"
        );
        let finished = report_of(&records, &BTreeMap::new(), 0.0).having_played(0);
        assert_eq!(pace(&finished), "4 games, all from the save file");
        assert_eq!(
            serde_json::to_value(&finished).expect("json")["gamesAMinute"],
            serde_json::Value::Null
        );
    }

    /// Runs the two builds in turn, as training/improve.md says, until both finish, and says how many games
    /// each played. Policy `a` wins every game but, on the second build, those `split`.
    fn screen(name: &str, split: impl Fn(usize) -> bool + Sync) -> [usize; 2] {
        jackioh_cards::register_all();
        let blank = JlardsRecord {
            rows: Vec::new(),
            log: Vec::new(),
            piles: Vec::new(),
            decision_rows: Vec::new(),
            ..play_planned(&args(1), &planned(&args(1))[0])
        };
        let saves = TestSaves::new(name);
        let paths = [saves.path("before.save"), saves.path("after.save")];
        let build = |own: usize| {
            let mut args = args(400);
            args.extend = Some(paths[1 - own].clone());
            let played = saved_records(&args, &paths[own], &planned(&args), &|game| {
                let a_wins = own == 0 || !split(game.position);
                let winner = if a_wins == (seat_of_a(game.position) == PlayerId::P1) {
                    Winner::P1
                } else {
                    Winner::P2
                };
                unplayed(JlardsRecord {
                    seed: game.seed.clone(),
                    result: Some(GameResult {
                        winner,
                        reason: GameOverReason::Valor,
                    }),
                    ..blank.clone()
                })
            });
            played.map(|(records, _)| records.len())
        };
        // The first build cannot finish before the second has played.
        let error = build(0).expect_err("nothing to pair with yet");
        assert!(error.to_string().contains("run the other build"), "{error:#}");
        for _ in 0..20 {
            if let (Ok(after), Ok(before)) = (build(1), build(0)) {
                return [before, after];
            }
        }
        panic!("the two builds never finished");
    }

    #[test]
    fn jlards_extend_plays_both_builds_to_the_floor_of_decided_games() {
        // Every game has a winner, yet only those the builds split are decided (R4319000).
        assert_eq!(screen("jlards-decided", |game| game % 20 == 0), [400, 400]);
        // 16 split in the first 400, the 20th at game 475.
        assert_eq!(screen("jlards-floor", |game| game % 25 == 0), [500, 500]);
        assert_eq!(screen("jlards-cap", |_| false), [SCREEN_MAX_GAMES as usize; 2]);
    }

    #[test]
    fn jlards_extend_refuses_a_save_it_cannot_pair_with() {
        let saves = TestSaves::new("jlards-other");
        let (own, other) = (saves.path("own.save"), saves.path("other.save"));
        let plain = args(2);
        let play = |game: &PlannedGame| unplayed(play_planned(&plain, game));
        saved_records(&plain, &other, &planned(&plain), &play).expect("a run without --extend");
        let extended = |with: &Path| {
            let mut args = args(2);
            args.extend = Some(with.to_path_buf());
            saved_records(&args, &own, &planned(&args), &|_| {
                panic!("a refused run plays nothing")
            })
            .expect_err("nothing to pair with")
            .to_string()
        };
        assert!(extended(&other).contains("is for --extend false"));
        assert!(extended(&own).contains("the other build's save file"));
    }

    #[test]
    fn jlards_extend_adds_games_to_a_card_run_and_changes_none() {
        let pick = |cards: &[&str], games| {
            let cards: Vec<String> = cards.iter().map(|id| id.to_string()).collect();
            crate::jlards_shops::select_card_games("jlards-sim-test", &cards, games, 1_200).picked
        };
        let longer = pick(&["jlorejlards-009"], 12);
        assert_eq!(longer.len(), 12);
        assert_eq!(pick(&["jlorejlards-009"], 5), longer[..5]);
        // Several ids rotate over the games asked for, so they are refused.
        let mut several = args(2);
        several.cards = vec!["jlorejlards-001".to_string(), "jlorejlards-009".to_string()];
        several.save = Some("never-written.save".into());
        several.extend = Some("other.save".into());
        let error = run(several).expect_err("two ids cannot extend");
        assert!(error.to_string().contains("one --cards id"), "{error:#}");
    }

    #[test]
    fn jlards_extend_needs_a_save() {
        use clap::Parser;
        #[derive(Parser)]
        struct Cli {
            #[command(flatten)]
            args: Args,
        }
        assert!(Cli::try_parse_from(["jlards-sim", "--extend", "other.save"]).is_err());
        let parsed = Cli::try_parse_from(["jlards-sim", "--save", "own.save", "--extend", "other.save"]);
        assert!(parsed.expect("both parse").args.extend.is_some());
    }

    fn timed_game(
        ms: Option<f64>,
        seat: Option<PlayerId>,
        at: Option<usize>,
        timed: usize,
        total: f64,
    ) -> GameTiming {
        GameTiming {
            slowest_ms: ms,
            slowest_seat: seat,
            slowest_at: at,
            timed,
            ms_total: total,
        }
    }

    #[test]
    fn r10836000_only_a_hard_decision_is_judged_while_the_slowest_of_any_tier_is_reported() {
        jackioh_cards::register_all();
        let state = create_game(&CreateGameOptions {
            seed: "jlards:3".to_string(),
            jlards: Some(JlardsSetup::default()),
            ..CreateGameOptions::default()
        });
        let policy = |text: &str| JlardsPolicy::parse(text).expect("a policy");
        let mut watch = Watch::default();
        assert_eq!(watch.timing.slowest_ms, None);
        let mut saw = |text: &str, seat, at, ms| {
            let context = JlardsTimeContext { cursor: 7, at };
            watch.saw(
                ("jlards:3", policy(text)),
                &state,
                seat,
                context,
                Duration::from_millis(ms),
            );
        };
        saw("hard", PlayerId::P1, 0, 10);
        saw("money@quick", PlayerId::P2, 1, 900);
        saw("hard:valor=60", PlayerId::P1, 2, 30);
        saw("hard", PlayerId::P1, 3, 30);
        saw("medium", PlayerId::P2, 4, 900);
        assert_eq!(watch.timing.slowest_ms, Some(900.0));
        assert_eq!(watch.timing.slowest_seat, Some(PlayerId::P2));
        assert_eq!(watch.timing.slowest_at, Some(1), "the first of equals");
        assert_eq!((watch.timing.timed, watch.timing.ms_total), (5, 1870.0));
        let judged = watch.judged.expect("a Hard decision is judged");
        assert_eq!((judged.seat, judged.at, judged.cursor), (PlayerId::P1, 2, 7));
        assert_eq!(judged.elapsed, Duration::from_millis(30));
        let line = slowest_position_line(&judged).expect("a position line");
        let parsed: serde_json::Value = serde_json::from_str(&line).expect("JSON");
        assert_eq!(parsed["seed"], "jlards:3");
        assert_eq!(parsed["seat"], "p1");
        assert_eq!(parsed["rngSeed"], "jlards:3:ctl:p1");
        assert_eq!(parsed["rngCursor"], 7);
        assert!(parsed["state"].is_object(), "{line}");
    }

    #[test]
    fn r10836000_the_report_keeps_the_longest_slowest_decision_first_of_equals() {
        let (_, template) = play_all(&args(1), &planned(&args(1))).remove(0);
        let records: Vec<(usize, JlardsRecord)> = (0..3).map(|game| (game, template.clone())).collect();
        let mut timings = BTreeMap::new();
        timings.insert(0, timed_game(Some(10.0), Some(PlayerId::P1), Some(3), 5, 20.0));
        timings.insert(1, timed_game(Some(30.0), Some(PlayerId::P2), Some(41), 5, 40.0));
        timings.insert(2, timed_game(Some(30.0), Some(PlayerId::P1), Some(7), 5, 50.0));
        let report = report_of(&records, &timings, 1.0);
        // The longest wins; the first of equal maxima keeps its game's seed.
        assert_eq!(report.slowest_decision_ms, Some(30.0));
        assert_eq!(
            report.slowest_decision_seed.as_deref(),
            Some(records[1].1.seed.as_str())
        );
        assert_eq!(report.mean_decision_ms, Some(110.0 / 15.0));
        let rows = &report.game_rows;
        assert_eq!(rows[0].slowest_decision_ms, Some(10.0));
        assert_eq!(rows[0].slowest_decision_seat, Some(PlayerId::P1));
        assert_eq!(rows[0].slowest_decision_at, Some(3));
        assert_eq!(rows[1].slowest_decision_ms, Some(30.0));
        assert_eq!(rows[1].slowest_decision_seat, Some(PlayerId::P2));
        assert_eq!(rows[1].slowest_decision_at, Some(41));
        assert_eq!(rows[2].slowest_decision_ms, Some(30.0));
        // Resumed games, absent from the timings, keep none.
        let mut resumed = timings.clone();
        resumed.remove(&2);
        let resumed = report_of(&records, &resumed, 1.0);
        assert_eq!(resumed.game_rows[2].slowest_decision_ms, None);
        assert_eq!(resumed.game_rows[2].slowest_decision_seat, None);
        assert_eq!(resumed.game_rows[2].slowest_decision_at, None);
        assert_eq!(resumed.slowest_decision_ms, Some(30.0));
        assert_eq!(resumed.mean_decision_ms, Some(60.0 / 10.0));
    }

    #[test]
    fn r10836000_a_report_with_no_timed_decision_carries_nulls_never_zero() {
        let (_, template) = play_all(&args(1), &planned(&args(1))).remove(0);
        let records: Vec<(usize, JlardsRecord)> = (0..2).map(|game| (game, template.clone())).collect();
        let report = report_of(&records, &BTreeMap::new(), 1.0);
        assert_eq!(report.slowest_decision_ms, None);
        assert_eq!(report.slowest_decision_seed, None);
        assert_eq!(report.mean_decision_ms, None);
        let json = serde_json::to_value(&report).expect("the report serializes");
        for key in ["slowestDecisionMs", "slowestDecisionSeed", "meanDecisionMs"] {
            assert!(
                json.get(key).is_some_and(|value| value.is_null()),
                "{key}: {json}"
            );
        }
        let rows = json.get("gameRows").expect("game rows").as_array().expect("rows");
        assert_eq!(rows.len(), 2);
        for row in rows {
            for key in ["slowestDecisionMs", "slowestDecisionSeat", "slowestDecisionAt"] {
                assert!(row.get(key).is_some_and(|value| value.is_null()), "{key}: {row}");
            }
        }
    }

    #[test]
    fn r10836000_a_slowest_decision_past_the_limit_fails_naming_seed_and_replay() {
        let replay = "--seed jlards --from 3 --games 1";
        let over = RetimedSlowest {
            seed: "jlards:3".to_string(),
            seat: PlayerId::P2,
            at: 41,
            ms: JLARDS_GATE_MAX_DECISION_MS + 1.0,
            raw_ms: JLARDS_GATE_MAX_DECISION_MS + 1.0,
        };
        let error = timing_verdict(Some(&over), replay).unwrap_err().to_string();
        for needed in [
            "jlards:3",
            replay,
            "JLARDS_GATE_MAX_DECISION_MS",
            &format!("{JLARDS_GATE_MAX_DECISION_MS}"),
        ] {
            assert!(error.contains(needed), "{error:?} lacks {needed:?}");
        }
        // At the limit and nothing timed pass.
        let at_limit = RetimedSlowest {
            ms: JLARDS_GATE_MAX_DECISION_MS,
            ..over
        };
        assert!(timing_verdict(Some(&at_limit), replay).is_ok());
        assert!(timing_verdict(None, replay).is_ok());
    }

    #[test]
    fn r10836000_a_run_with_no_hard_seat_is_timed_and_has_nothing_to_judge() {
        let mut played = args(1);
        *played.a = JlardsPolicy::parse("quick").expect("a policy");
        let games = planned(&played);
        let game = &games[0];
        let timed = play_timed(&played, game);
        assert_eq!(timed.record, play_planned(&played, game), "timing watches only");
        assert!(
            timed.timing.timed > 0,
            "quick is an AI policy: its decisions time"
        );
        assert!(timed.timing.slowest_ms.is_some() && timed.timing.slowest_at.is_some());
        assert!(timed.judged.is_none(), "no clock judges a quick-only run");
        // Random against random times nothing: nulls, never zero.
        let random = play_timed(&args(1), &planned(&args(1))[0]);
        assert_eq!(random.timing.timed, 0);
        assert!(random.judged.is_none());
    }
}
