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
//! A refusal, a panic or a decision that fell back is a fault: the run prints it and exits 1.
//!
//! ```text
//! cargo jackioh jlards-sim --games 400                          # the cheap AI against itself
//! cargo jackioh jlards-sim --games 100 --a hard --b medium
//! cargo jackioh jlards-sim --games 400 --b money --json
//! cargo jackioh jlards-sim --games 400 --a hard --b money --cards jlorejlards-009 --json
//! ```

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::Instant;

use anyhow::bail;
use jackioh_ai::{
    AI_GATE_BUDGET, DecisionReason, JlardsDecisionRow, JlardsPolicy, JlardsRecord, JlardsTurnRow,
    play_jlards, play_jlards_on,
};
use jackioh_engine::config::TURN_CAP_PLAYER_TURNS;
use jackioh_engine::jlards::{BoughtCard, JlardsSetup, Pile, PileKind};
use jackioh_engine::{
    Action, ActionBody, CreateGameOptions, GameOverReason, GameResult, PLAYER_IDS, PerPlayer, PlayerId,
    Winner, create_game, find_def,
};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::arena::{SCREEN_EXTEND_DEALS, SCREEN_MAX_GAMES, screen_done};
use crate::fork_screen::{
    FORK_SAVE_VERSION, SaveHeader, append_save_line, check_header, create_save, heal_save, parse_save_lines,
    plan_missing, split_save,
};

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
    /// How many games are played at once: every core's worth when left out.
    #[arg(long)]
    threads: Option<usize>,
    /// Print the report as JSON.
    #[arg(long)]
    json: bool,
    /// R4607000: the screen's save file: each finished game appends at once, a rerun with the same
    /// flags plays only the games still missing. Save files live in the worktree and are deleted by hand.
    #[arg(long, value_name = "PATH")]
    save: Option<std::path::PathBuf>,
    /// R4319000: batch on in 100-game batches to `SCREEN_MIN_DECIDED` decided games or
    /// `SCREEN_MAX_GAMES` games, reading the edge only at the end (the compare reads it).
    #[arg(long)]
    extend: bool,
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
#[derive(Clone, Debug, PartialEq, Serialize)]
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
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    games: usize,
    seconds: f64,
    games_a_minute: f64,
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
#[derive(Debug, Clone)]
struct PlannedGame {
    position: usize,
    index: usize,
    seed: String,
}

/// The games to play, and for a `--cards` run how many `<seed>:<n>` shops were searched. A card run
/// plays the searched shops holding a named id in ascending order, renumbered from 0, so the same
/// `--seed --cards --games` pairs game by game across builds (`jlards-compare` joins on `seed`).
fn planned_games(args: &Args) -> anyhow::Result<(Vec<PlannedGame>, usize)> {
    if args.cards.is_empty() {
        return Ok((
            (args.from..args.from + args.games)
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
        args.games,
        crate::jlards_shops::card_scan_max(args.games),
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
    if selection.picked.len() < args.games {
        bail!(
            "--cards {}: asked for {} games, but only {} shops under --seed {} hold one; {searched}",
            args.cards.join(","),
            args.games,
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

fn play_all(args: &Args, planned: &[PlannedGame]) -> Vec<(usize, JlardsRecord)> {
    jackioh_cards::register_all();
    planned
        .into_par_iter()
        .map(|game| {
            let policies = match seat_of_a(game.position) {
                PlayerId::P1 => PerPlayer::new(*args.a, *args.b),
                PlayerId::P2 => PerPlayer::new(*args.b, *args.a),
            };
            (game.position, play_jlards(&game.seed, &policies))
        })
        .collect()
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

/// The flags that play game `game` of this run again.
fn again_flags(args: &Args, game: usize) -> String {
    let join = if args.join == DEFAULT_JOIN {
        String::new()
    } else {
        format!(" --join {}", args.join)
    };
    format!("--seed {} --from {game} --games 1{join}", args.seed)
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

fn report_of(records: &[(usize, JlardsRecord)], seconds: f64) -> Report {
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
            let (winner, reason) = match record.result {
                Some(result) => (result.winner.to_string(), result.reason.to_string()),
                None => ("unfinished".to_string(), "unfinished".to_string()),
            };
            GameRow {
                game: *game,
                seed: record.seed.clone(),
                a_seat: seat_of_a(*game),
                winner,
                reason,
                actions: record.log.len(),
                decisions: record.decision_rows.clone(),
            }
        })
        .collect();
    game_rows.sort_by_key(|row| row.game);
    let cards = card_rows(records);
    Report {
        games: records.len(),
        seconds,
        games_a_minute: records.len() as f64 * SECONDS_PER_MINUTE / seconds.max(f64::EPSILON),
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
    }
}

fn print_report(report: &Report) {
    println!(
        "{} games in {:.1} s ({:.0} a minute)",
        report.games, report.seconds, report.games_a_minute
    );
    println!(
        "{} decisions, {:.0} nodes each and {} at most",
        report.decisions, report.nodes, report.most_nodes
    );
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

/// R4607000: the `set` the Jlards save header carries: the join, first game and card filter the
/// run planned, so a rerun with different ones is refused before any game plays.
fn jlards_set(args: &Args) -> String {
    format!(
        "jlards|join={}|from={}|cards={}",
        args.join,
        args.from,
        args.cards.join(",")
    )
}

/// R4607000: the save file's header. The policies' `Debug` rendering is the same-build identity
/// check (raw CLI-text plumbing was rejected as invasive); `--threads` and `--json` stay out:
/// threads change only timing, and `--json` composes with `--save`.
fn jlards_header(args: &Args) -> SaveHeader {
    use jackioh_ai::AI_SKILL_MAX;
    SaveHeader {
        v: FORK_SAVE_VERSION,
        screen: "jlards".to_string(),
        set: jlards_set(args),
        seed: args.seed.clone(),
        games: args.games as i32,
        extend: args.extend,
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
    }
}

/// R4607000: one `JlardsTurnRow` as the save file holds it (`JlardsTurnRow` itself is not `Serialize`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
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
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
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

/// R4607000: one finished Jlards game as the save file holds it: the full record (so a resumed run
/// prints the same `gameRows` and report), keyed by its planned position.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
struct JlardsSaveLine {
    position: usize,
    index: usize,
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

impl JlardsSaveLine {
    fn of(position: usize, index: usize, record: &JlardsRecord) -> Self {
        Self {
            position,
            index,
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

    /// The compare's identity fields: winner, reason and actions.
    fn identity(&self) -> (String, String, usize) {
        let (winner, reason) = match self.result {
            Some(result) => (result.winner.to_string(), result.reason.to_string()),
            None => ("unfinished".to_string(), "unfinished".to_string()),
        };
        (winner, reason, self.log.len())
    }
}

/// R4319000: the decided proxy a lone driver can see: games with winner `p1`/`p2`
/// (draws and `unfinished` excluded).
fn decided_of_jlards(records: &[(usize, JlardsRecord)]) -> usize {
    records
        .iter()
        .filter(|(_, record)| {
            matches!(
                record.result.map(|result| result.winner),
                Some(Winner::P1 | Winner::P2)
            )
        })
        .count()
}

/// The 1-based deal a planned position is, for `plan_missing`.
fn deal_of(args: &Args, position: usize) -> i32 {
    (position.saturating_sub(args.from) + 1) as i32
}

pub fn run(args: Args) -> anyhow::Result<()> {
    if args.games == 0 {
        bail!("--games must be at least 1");
    }
    if args.save.is_some() || args.extend {
        return run_with_save_or_extend(args);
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
    let records = match args.threads {
        Some(threads) => rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()?
            .install(|| play_all(&args, &planned)),
        None => play_all(&args, &planned),
    };
    let report = report_of(&records, started.elapsed().as_secs_f64());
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
    Ok(())
}

/// The games a run of `total` plays, planned as `planned_games` plans `args.games`.
fn planned_for(args: &Args, total: usize) -> anyhow::Result<(Vec<PlannedGame>, usize)> {
    if args.cards.is_empty() {
        return Ok((
            (args.from..args.from + total)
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
        total,
        crate::jlards_shops::card_scan_max(total),
    );
    check_selection_for(args, total, &selection)?;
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

/// `check_selection` for a run of `total` games.
fn check_selection_for(
    args: &Args,
    total: usize,
    selection: &crate::jlards_shops::CardSelection,
) -> anyhow::Result<()> {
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
    if selection.picked.len() < total {
        bail!(
            "--cards {}: asked for {} games, but only {} shops under --seed {} hold one; {searched}",
            args.cards.join(","),
            total,
            selection.picked.len(),
            args.seed,
        );
    }
    Ok(())
}

/// Plays `planned` with `args`' threads.
fn play_planned(args: &Args, planned: &[PlannedGame]) -> Vec<(usize, JlardsRecord)> {
    match args.threads {
        Some(threads) => rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .expect("threads build")
            .install(|| play_all(args, planned)),
        None => play_all(args, planned),
    }
}

/// Prints the report over `records` planned as `planned`, with the fault lines and exit code as today.
fn finish_jlards_run(
    args: &Args,
    planned: &[PlannedGame],
    records: &[(usize, JlardsRecord)],
    seconds: f64,
) -> anyhow::Result<()> {
    let mut sorted: Vec<(usize, JlardsRecord)> = records.to_vec();
    sorted.sort_by_key(|(game, _)| *game);
    let report = report_of(&sorted, seconds);
    if args.json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        print_report(&report);
    }
    let faulty = sorted.iter().flat_map(|(game, record)| {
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
        let replay = planned_game.map_or_else(|| again_flags(args, game), |game| fault_replay(args, game));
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
    Ok(())
}

/// R4607000/R4319000: `--save` (with or without `--extend`) and `--extend` without `--save`.
/// With `--save` each finished game appends at once and a rerun plays only the games still missing;
/// a finished save replays nothing and reprints its report. `--extend` batches on in 100-game batches
/// to `SCREEN_MIN_DECIDED` decided games or `SCREEN_MAX_GAMES` games, reading the edge only at the end.
fn run_with_save_or_extend(args: Args) -> anyhow::Result<()> {
    jackioh_cards::register_all();
    if args.save.is_none() {
        return run_extended_jlards(args);
    }
    let path = args.save.as_deref().expect("save");
    let expected = jlards_header(&args);
    let mut map: BTreeMap<i32, JlardsSaveLine> = if path.exists() {
        let (header, lines) = split_save(path)?;
        check_header(&header, &expected, path)?;
        let (parsed, torn) = parse_save_lines(path, &lines, |line: &JlardsSaveLine| {
            deal_of(&args, line.position)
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
        let position = args.from + deal as usize - 1;
        map.contains_key(&deal_of(&args, position))
            && map
                .get(&deal_of(&args, position))
                .is_some_and(|line| line.position == position)
    };
    let decided_upto = |upto: i32| {
        let mut records = Vec::new();
        for deal in 1..=upto {
            let position = args.from + deal as usize - 1;
            if let Some(line) = map.get(&deal)
                && line.position == position
            {
                records.push((position, line.record()));
            }
        }
        decided_of_jlards(&records)
    };
    // A finished save plays nothing, not even the identity game.
    let Some(mut target) = plan_missing(contains, decided_upto, args.extend, args.games as i32, 1) else {
        return finish_saved_jlards(&args, &map);
    };
    // The identity replay: the first saved position, compared on the compare's fields.
    if let Some(first) = map.values().map(|line| line.position).min() {
        let planned = planned_for(&args, target as usize)?.0;
        let wanted = planned
            .iter()
            .find(|game| game.position == first)
            .ok_or_else(|| {
                anyhow::anyhow!(
                    "arena: save {} holds game {first}, which this run does not plan",
                    path.display()
                )
            })?;
        let saved = map
            .values()
            .find(|line| line.position == first)
            .expect("first saved");
        if saved.seed != wanted.seed {
            anyhow::bail!(
                "arena: save {}: game {first}'s seed is {}, not the planned {}",
                path.display(),
                saved.seed,
                wanted.seed
            );
        }
        let policies = match seat_of_a(first) {
            PlayerId::P1 => PerPlayer::new(*args.a, *args.b),
            PlayerId::P2 => PerPlayer::new(*args.b, *args.a),
        };
        let replayed = play_jlards(&wanted.seed, &policies);
        let (winner, reason) = match replayed.result {
            Some(result) => (result.winner.to_string(), result.reason.to_string()),
            None => ("unfinished".to_string(), "unfinished".to_string()),
        };
        let (saved_winner, saved_reason, saved_actions) = saved.identity();
        if (winner, reason.as_str(), replayed.log.len())
            != (saved_winner, saved_reason.as_str(), saved_actions)
        {
            anyhow::bail!(
                "arena: save {}: game {first}'s replay differs from the saved one",
                path.display()
            );
        }
    }
    let started = Instant::now();
    loop {
        let (planned, scanned) = planned_for(&args, target as usize)?;
        if !args.cards.is_empty() {
            eprintln!(
                "cards {}: {} game(s) whose shops hold one, of {} {}:<n> shops scanned",
                args.cards.join(","),
                planned.len(),
                scanned,
                args.seed,
            );
        }
        let mut missing: Vec<PlannedGame> = planned
            .into_iter()
            .filter(|game| {
                map.get(&deal_of(&args, game.position))
                    .is_none_or(|line| line.position != game.position)
            })
            .collect();
        missing.sort_by_key(|game| game.position);
        if !missing.is_empty() {
            let append = Mutex::new(());
            let played: Vec<(i32, JlardsSaveLine)> = missing
                .par_iter()
                .map(|game| {
                    let policies = match seat_of_a(game.position) {
                        PlayerId::P1 => PerPlayer::new(*args.a, *args.b),
                        PlayerId::P2 => PerPlayer::new(*args.b, *args.a),
                    };
                    let record = play_jlards(&game.seed, &policies);
                    let line = JlardsSaveLine::of(game.position, game.index, &record);
                    let _guard = append
                        .lock()
                        .map_err(|_| anyhow::anyhow!("arena: save: the save writer is poisoned"))?;
                    append_save_line(path, &line)?;
                    Ok((deal_of(&args, game.position), line))
                })
                .collect::<anyhow::Result<Vec<_>>>()?;
            for (key, line) in played {
                map.insert(key, line);
            }
        }
        let contains = |deal: i32| {
            let position = args.from + deal as usize - 1;
            map.contains_key(&deal_of(&args, position))
                && map
                    .get(&deal_of(&args, position))
                    .is_some_and(|line| line.position == position)
        };
        let decided_upto = |upto: i32| {
            let mut records = Vec::new();
            for deal in 1..=upto {
                let position = args.from + deal as usize - 1;
                if let Some(line) = map.get(&deal)
                    && line.position == position
                {
                    records.push((position, line.record()));
                }
            }
            decided_of_jlards(&records)
        };
        match plan_missing(contains, decided_upto, args.extend, args.games as i32, 1) {
            None => break,
            Some(next) => target = next,
        }
    }
    finish_saved_jlards(&args, &map)?;
    let _ = started;
    Ok(())
}

/// Reprints the saved games' report; plays nothing.
fn finish_saved_jlards(args: &Args, map: &BTreeMap<i32, JlardsSaveLine>) -> anyhow::Result<()> {
    let mut lines: Vec<&JlardsSaveLine> = map.values().collect();
    lines.sort_by_key(|line| line.position);
    let planned_positions: Vec<usize> = lines.iter().map(|line| line.position).collect();
    let planned: Vec<PlannedGame> = lines
        .iter()
        .map(|line| PlannedGame {
            position: line.position,
            index: line.index,
            seed: line.seed.clone(),
        })
        .collect();
    let records: Vec<(usize, JlardsRecord)> =
        lines.iter().map(|line| (line.position, line.record())).collect();
    let _ = planned_positions;
    // Fault replay lines need the planned seeds; saved lines carry them.
    finish_jlards_run(args, &planned, &records, 0.0)
}

/// R4319000: `--extend` without `--save`: batches on in memory in 100-game batches.
fn run_extended_jlards(args: Args) -> anyhow::Result<()> {
    let started = Instant::now();
    let mut total = args.games;
    let mut records: Vec<(usize, JlardsRecord)> = Vec::new();
    loop {
        let (planned, scanned) = planned_for(&args, total)?;
        if !args.cards.is_empty() {
            eprintln!(
                "cards {}: {} game(s) whose shops hold one, of {} {}:<n> shops scanned",
                args.cards.join(","),
                planned.len(),
                scanned,
                args.seed,
            );
        }
        let have: std::collections::HashSet<usize> = records.iter().map(|(game, _)| *game).collect();
        let missing: Vec<PlannedGame> = planned
            .into_iter()
            .filter(|game| !have.contains(&game.position))
            .collect();
        let mut played = play_planned(&args, &missing);
        records.append(&mut played);
        if screen_done(decided_of_jlards(&records), total as i32) {
            break;
        }
        let next = (SCREEN_MAX_GAMES as usize)
            .saturating_sub(total)
            .min(SCREEN_EXTEND_DEALS as usize);
        if next == 0 {
            break;
        }
        total += next;
    }
    let (planned_all, _) = planned_for(&args, total)?;
    finish_jlards_run(&args, &planned_all, &records, started.elapsed().as_secs_f64())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arena::{SCREEN_MAX_GAMES, SCREEN_MIN_DECIDED};
    use jackioh_engine::GameResult;
    use jackioh_engine::jlards::BoughtCard;

    fn args(games: usize) -> Args {
        Args {
            games,
            a: Box::new(JlardsPolicy::Random),
            b: Box::new(JlardsPolicy::Random),
            seed: "jlards-sim-test".to_string(),
            from: 0,
            cards: Vec::new(),
            join: DEFAULT_JOIN.to_string(),
            threads: None,
            json: false,
            save: None,
            extend: false,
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
        let report = report_of(&records, 1.0);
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
        let report = report_of(&records, 1.0);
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
        let report = report_of(&records, 1.0);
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
        let report = json(&report_of(&play_all(&played, &planned(&played)), 1.0));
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
        let again = json(&report_of(&play_all(&played, &planned(&played)), 2.0));
        assert_eq!(
            report["gameRows"], again["gameRows"],
            "a run is a function of its flags"
        );
    }

    #[test]
    fn jlards_sim_json_lists_each_game_row() {
        let played = args(6);
        let records = play_all(&played, &planned(&played));
        let report = report_of(&records, 1.0);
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
        let again = report_of(&play_all(&played, &planned(&played)), 2.0);
        let again_json = serde_json::to_value(&again).expect("report serializes");
        assert_eq!(
            json.get("gameRows"),
            again_json.get("gameRows"),
            "repeat runs agree"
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
        let report = report_of(&records, 1.0);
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
        let again_json = serde_json::to_value(report_of(&again, 2.0)).expect("report serializes");
        assert_eq!(
            serde_json::to_value(&report)
                .expect("report serializes")
                .get("gameRows"),
            again_json.get("gameRows"),
            "repeat runs agree"
        );
    }

    fn save_path(tag: &str) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!(
            "jackioh-jlards-save-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ));
        let _ = std::fs::remove_file(&path);
        path
    }

    fn save_lines(records: &[(usize, JlardsRecord)], planned: &[PlannedGame]) -> Vec<JlardsSaveLine> {
        let at: std::collections::BTreeMap<usize, &PlannedGame> =
            planned.iter().map(|game| (game.position, game)).collect();
        records
            .iter()
            .map(|(position, record)| {
                let game = at.get(position).expect("planned");
                JlardsSaveLine::of(*position, game.index, record)
            })
            .collect()
    }

    #[test]
    fn jlards_save_resume_after_cut_matches_uninterrupted() {
        jackioh_cards::register_all();
        let played = args(4);
        let planned_all = planned(&played);
        let records = play_all(&played, &planned_all);
        assert_eq!(records.len(), 4);
        let uninterrupted = report_of(&records, 1.0);
        // A cut file holding the first two games: the rerun plans the same target and the saved
        // gameRows match the uninterrupted run's.
        let path = save_path("cut");
        let header = jlards_header(&played);
        create_save(&path, &header).expect("save creates");
        for line in save_lines(&records[..2], &planned_all) {
            append_save_line(&path, &line).expect("line appends");
        }
        let (saved_header, raw) = split_save(&path).expect("cut parses");
        check_header(&saved_header, &jlards_header(&played), &path).expect("header matches");
        let (map, torn) =
            parse_save_lines::<JlardsSaveLine>(&path, &raw, |line| deal_of(&played, line.position))
                .expect("lines parse");
        assert!(!torn);
        assert_eq!(map.len(), 2);
        let target = plan_missing(
            |deal| {
                let position = played.from + deal as usize - 1;
                map.contains_key(&deal_of(&played, position))
                    && map
                        .get(&deal_of(&played, position))
                        .is_some_and(|line| line.position == position)
            },
            |_| 0,
            false,
            played.games as i32,
            1,
        )
        .expect("a cut file is unfinished");
        assert_eq!(target, played.games as i32);
        // Playing only the missing two and merging gives the same gameRows.
        let have: std::collections::HashSet<usize> = map.values().map(|line| line.position).collect();
        let missing: Vec<PlannedGame> = planned_all
            .iter()
            .filter(|game| !have.contains(&game.position))
            .cloned()
            .collect();
        assert_eq!(missing.len(), 2);
        let mut merged: Vec<(usize, JlardsRecord)> =
            map.values().map(|line| (line.position, line.record())).collect();
        merged.extend(play_all(&played, &missing));
        merged.sort_by_key(|(game, _)| *game);
        let resumed = report_of(&merged, 1.0);
        assert_eq!(resumed.game_rows, uninterrupted.game_rows);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn jlards_save_refuses_changed_policy_seed_or_cards() {
        jackioh_cards::register_all();
        let played = args(2);
        let path = save_path("refuse");
        create_save(&path, &jlards_header(&played)).expect("save creates");
        let (saved, _) = split_save(&path).expect("save parses");
        // A different policy is refused before any game plays.
        let mut other = args(2);
        *other.a = JlardsPolicy::parse("quick").expect("quick parses");
        assert!(check_header(&saved, &jlards_header(&other), &path).is_err());
        // A different seed is refused too.
        let mut seeded = args(2);
        seeded.seed = "another-seed".to_string();
        assert!(check_header(&saved, &jlards_header(&seeded), &path).is_err());
        // A card filter changes the set the header carries, so it is refused as well.
        let mut carded = args(2);
        carded.cards = vec!["jlorejlards-001".to_string()];
        assert!(check_header(&saved, &jlards_header(&carded), &path).is_err());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn jlards_save_finished_reprints_report_without_playing() {
        jackioh_cards::register_all();
        let played = args(2);
        let planned_all = planned(&played);
        let records = play_all(&played, &planned_all);
        let path = save_path("finished");
        create_save(&path, &jlards_header(&played)).expect("save creates");
        for line in save_lines(&records, &planned_all) {
            append_save_line(&path, &line).expect("line appends");
        }
        let (header, raw) = split_save(&path).expect("save parses");
        check_header(&header, &jlards_header(&played), &path).expect("header matches");
        let (map, _) =
            parse_save_lines::<JlardsSaveLine>(&path, &raw, |line| deal_of(&played, line.position))
                .expect("lines parse");
        let target = plan_missing(
            |deal| {
                let position = played.from + deal as usize - 1;
                map.contains_key(&deal_of(&played, position))
            },
            |_| 0,
            false,
            played.games as i32,
            1,
        );
        assert_eq!(target, None, "a finished save plays nothing");
        let saved: Vec<(usize, JlardsRecord)> = {
            let mut lines: Vec<&JlardsSaveLine> = map.values().collect();
            lines.sort_by_key(|line| line.position);
            lines.iter().map(|line| (line.position, line.record())).collect()
        };
        let again = report_of(&saved, 1.0);
        let expected = report_of(&records, 1.0);
        assert_eq!(again.game_rows, expected.game_rows);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn jlards_extend_batches_to_floor_or_cap() {
        jackioh_cards::register_all();
        // Fabricated rows, no live games: below the decided floor the screen is not done, at the
        // floor or the cap it is.
        assert!(screen_done(SCREEN_MIN_DECIDED, 400));
        assert!(!screen_done(SCREEN_MIN_DECIDED - 1, 400));
        assert!(screen_done(0, SCREEN_MAX_GAMES));
        assert!(!screen_done(0, SCREEN_MAX_GAMES - 2));
        // Draws and unfinished games decide nothing.
        let drawn = JlardsRecord {
            result: Some(GameResult {
                winner: Winner::Draw,
                reason: jackioh_engine::GameOverReason::TurnCap,
            }),
            ..play_jlards(
                "jlards-sim-extend-test:0",
                &PerPlayer::new(JlardsPolicy::Random, JlardsPolicy::Random),
            )
        };
        assert_eq!(decided_of_jlards(&[(0, drawn)]), 0);
    }
}
