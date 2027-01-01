//! `cargo jackioh jlards-sim --games N [--a <policy>] [--b <policy>] [--seed S] [--threads T] [--json]`
//! (#10374): whole games of Jlore Jlards between two policies, and what they say of the mode: how long a game
//! is, how it is won, what Player 1's seat is worth, how each card of the shop does, and each side's mana, Valor
//! and board turn by turn. Game `n` is of seed `S:n`, dealt as the mode deals; the policies change seats every
//! other game, so a policy's share is free of the seat's. A run is a function of its flags: `--threads` changes
//! only how long it takes.
//!
//! A policy is `random`, or a plan and a strength: `ai` (buys anything), `money` (Resources and Valor alone),
//! `no-valor` or `board` (draft and Prophet cards alone), `@quick` (the cheap one, for hundreds of games a
//! minute), `@easy`, `@medium` or `@hard` (the practice game's). Either half may be left out.
//!
//! A refusal, a panic or a decision that fell back is a fault: the run prints it and exits 1.
//!
//! ```text
//! cargo jackioh jlards-sim --games 400                          # the cheap AI against itself
//! cargo jackioh jlards-sim --games 100 --a hard --b medium
//! cargo jackioh jlards-sim --games 400 --b money --json
//! ```

use std::collections::BTreeMap;
use std::time::Instant;

use anyhow::bail;
use jackioh_ai::{JlardsPolicy, JlardsRecord, play_jlards, play_jlards_on};
use jackioh_engine::config::TURN_CAP_PLAYER_TURNS;
use jackioh_engine::jlards::{JlardsSetup, Pile, PileKind};
use jackioh_engine::{
    CreateGameOptions, GameOverReason, PLAYER_IDS, PerPlayer, PlayerId, Winner, create_game, find_def,
};
use rayon::prelude::*;
use serde::Serialize;

/// The seed a run takes when `--seed` names none.
const DEFAULT_SEED: &str = "jlards";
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
    /// The first game to play, to replay one a fault names.
    #[arg(long, default_value_t = 0)]
    from: usize,
    /// How many games are played at once: every core's worth when left out.
    #[arg(long)]
    threads: Option<usize>,
    /// Print the report as JSON.
    #[arg(long)]
    json: bool,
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

fn play_all(args: &Args) -> Vec<(usize, JlardsRecord)> {
    jackioh_cards::register_all();
    (args.from..args.from + args.games)
        .into_par_iter()
        .map(|game| {
            let policies = match seat_of_a(game) {
                PlayerId::P1 => PerPlayer::new(*args.a, *args.b),
                PlayerId::P2 => PerPlayer::new(*args.b, *args.a),
            };
            (game, play_jlards(&format!("{}:{game}", args.seed), &policies))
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

/// A record with a fault, a fallback or no result is refused, each on its own, naming the game and its
/// replay. Split from the play so a test can refuse a record without playing it.
pub(crate) fn check_perf_record(record: &JlardsRecord, seed: &str, index: u32) -> Result<(), String> {
    let replay = format!(
        "jlards-sim --seed {seed} --from {index} --games 1, while the live pools still deal its pinned piles"
    );
    if let Some(fault) = record.faults.first() {
        return Err(format!(
            "jlards game {index} ({seed}:{index}) faulted: {fault} (again with {replay})"
        ));
    }
    if record.fallbacks > 0 {
        return Err(format!(
            "jlards game {index} ({seed}:{index}) fell back {} time(s) (again with {replay})",
            record.fallbacks
        ));
    }
    if record.result.is_none() {
        return Err(format!(
            "jlards game {index} ({seed}:{index}) never finished (again with {replay})"
        ));
    }
    Ok(())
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

pub fn run(args: Args) -> anyhow::Result<()> {
    if args.games == 0 {
        bail!("--games must be at least 1");
    }
    let started = Instant::now();
    let records = match args.threads {
        Some(threads) => rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()?
            .install(|| play_all(&args)),
        None => play_all(&args),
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
    for (game, fault) in faulty.take(FAULTS_SHOWN) {
        eprintln!(
            "game {game}: {fault} (again with --seed {} --from {game} --games 1)",
            args.seed
        );
    }
    if report.faults > 0 {
        bail!("{} fault(s)", report.faults);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::GameResult;
    use jackioh_engine::jlards::BoughtCard;

    fn args(games: usize) -> Args {
        Args {
            games,
            a: Box::new(JlardsPolicy::Random),
            b: Box::new(JlardsPolicy::Random),
            seed: "jlards-sim-test".to_string(),
            from: 0,
            threads: None,
            json: false,
        }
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
    fn a_run_plays_whole_games_and_counts_every_one_once() {
        let games = 6;
        let records = play_all(&args(games));
        let again = play_all(&args(games));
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
        let (_, played) = play_all(&args(1)).remove(0);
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
        let (_, played) = play_all(&args(1)).remove(0);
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
    fn jlards_sim_json_lists_each_game_row() {
        let played = args(6);
        let records = play_all(&played);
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
        let again = report_of(&play_all(&played), 2.0);
        let again_json = serde_json::to_value(&again).expect("report serializes");
        assert_eq!(
            json.get("gameRows"),
            again_json.get("gameRows"),
            "repeat runs agree"
        );
    }
}
