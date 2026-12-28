//! `cargo jackioh declined <id>` (#9816): the turns the AI could have played a card in pass 2's games and did
//! not, each replayed on fresh worlds to ask whether the card's line was better. It deals the sweep's own
//! games (`pass2_game`), so it reaches what a forced pair cannot: a handicapped tier and a Radiant face.
//!
//! Every world is sampled from the seat's redacted view, as `decide` samples its own, on streams of this
//! tool's, so the game plays on as the sweep's. The scores are the AI's own evaluation after the reply:
//! a row where the card does better shows a line the search missed, never a wrong evaluation. It is a lead
//! for a change, not a keep rule.

use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};

use anyhow::{Context, Result, bail};
use rayon::prelude::*;

use jackioh_ai::{
    AI_EVAL, AI_GATE_BUDGET, AI_SWEEP, AI_WON_SCORE_SHARE, AiOptions, DeterminizeOptions, MatchConfig,
    MatchHooks, MatchRecord, NodeCounter, Prices, ReplayFill, SHADOW_BAN, SearchBudget, SweepFace,
    beam_search, create_node_counter, decide, decision_prices, det_ground, determinize_on, hidden_card_ids,
    panic_message, pass2_game, play_match, probe_world, redact, replay_line, search_world, sweep_turn_starts,
};
use jackioh_engine::catalog::{CatalogQueryArgs, query};
use jackioh_engine::state::find_instance;
use jackioh_engine::testkit::preview_every_set;
use jackioh_engine::{ActionBody, Difficulty, GameState, PlayerId, Rng, held_still, legal_actions};

use crate::board::{EVAL_DECIMALS, describe, hand_names};
use crate::patches::repo_root;
use crate::sweep::{
    ReportInputs, SHADOW_BAN_RS, head_commit, keep_out_of, name_of, read_report, record_paths, to_fixed,
    tree_notice,
};

/// How a position is searched and replayed.
struct Method {
    gate: SearchBudget,
    /// The beam that finds a line of the card the gate's drops.
    wide: SearchBudget,
    search_worlds: usize,
    /// Drawn apart from the search worlds: a line scored where it was found would favor the card.
    replay_worlds: usize,
    /// One replay's nodes, on a counter of its own, so no line is cut short by what another spent.
    replay_nodes: usize,
}

const METHOD: Method = Method {
    gate: AI_GATE_BUDGET,
    wide: SearchBudget {
        beam_width: 24,
        nodes: 20_000,
        ..AI_GATE_BUDGET
    },
    search_worlds: 2,
    replay_worlds: 24,
    replay_nodes: 20_000,
};

/// `cargo jackioh declined …`.
#[derive(clap::Args, Debug)]
pub struct Args {
    /// The card (a non-token card id).
    pub id: String,
    /// Games per face.
    #[arg(long, value_name = "N", default_value_t = AI_SWEEP.seeds_per_card_at_risk,
          value_parser = clap::value_parser!(i32).range(1..))]
    pub games: i32,
    /// The first game's number, as the sweep's seeds end in it.
    #[arg(long, value_name = "N", default_value_t = 1, value_parser = clap::value_parser!(i32).range(1..))]
    pub from: i32,
    /// The AI's handicap.
    #[arg(long, value_parser = ["easy", "hard"], default_value = "hard")]
    pub tier: String,
    /// The face the card is dealt on; default both.
    #[arg(long, value_parser = ["base", "radiant"])]
    pub face: Option<String>,
    /// The sweep report whose at-risk list and flags deal the filler; default the last report of record.
    #[arg(long, value_name = "REPORT")]
    pub from_report: Option<String>,
}

/* finding the positions */

/// A turn start where a play of the card was legal, with the AI's stream as its decision there found it.
struct Position {
    state: GameState,
    rng: Rng,
}

/// Follows one game for the turns `id` was playable at the start of and never played in.
struct Watch<'a> {
    id: &'a str,
    seat: PlayerId,
    counted_turn: Option<i32>,
    /// The playable turn under way, while the card is unplayed.
    open: Option<Position>,
    playable: usize,
    declined: Vec<Position>,
    played: bool,
}

/// The cards of `id` that `seat` may play now, from hand or graveyard.
fn playable_copies(state: &GameState, seat: PlayerId, id: &str) -> Vec<String> {
    let mut copies: Vec<String> = Vec::new();
    for action in legal_actions(state, seat) {
        if let ActionBody::Play { instance_id, .. } = action
            && !copies.contains(&instance_id)
            && find_instance(state, &instance_id).is_some_and(|card| card.def_id == id)
        {
            copies.push(instance_id);
        }
    }
    copies
}

impl<'a> Watch<'a> {
    fn new(id: &'a str, seat: PlayerId) -> Watch<'a> {
        Watch {
            id,
            seat,
            counted_turn: None,
            open: None,
            playable: 0,
            declined: Vec::new(),
            played: false,
        }
    }

    /// Before a decision. A start-of-turn question offers no play, so the turn starts once it is answered.
    fn decision(&mut self, state: &GameState, seat: PlayerId, rng: &Rng) {
        if seat != self.seat
            || state.pending.is_some()
            || !sweep_turn_starts(&mut self.counted_turn, state, seat)
            || playable_copies(state, seat, self.id).is_empty()
        {
            return;
        }
        self.playable += 1;
        self.open = Some(Position {
            state: state.clone(),
            rng: rng.clone(),
        });
    }

    fn action(&mut self, before: &GameState, after: &GameState, seat: PlayerId, action: &ActionBody) {
        if seat == self.seat
            && let ActionBody::Play { instance_id, .. } = action
            && find_instance(before, instance_id).is_some_and(|card| card.def_id == self.id)
        {
            self.played = true;
            self.open = None;
        }
        if let Some(position) = self
            .open
            .take_if(|open| after.turn != open.state.turn || after.result.is_some())
        {
            self.declined.push(position);
        }
    }
}

/* replaying one */

/// What the replays of one position gave.
struct Replayed {
    /// The AI's line first, then each line of the card.
    lines: Vec<Vec<ActionBody>>,
    /// A replay world each: the lines' scores, `None` for one its replay could not finish.
    worlds: Vec<Vec<Option<f64>>>,
    sim_panics: usize,
}

fn replay_position(
    position: &Position,
    seat: PlayerId,
    id: &str,
    seed: &str,
    method: &Method,
) -> Result<Replayed> {
    let mut options = AiOptions::with_budget(position.rng.clone(), method.gate);
    let hard = decide(&position.state, seat, &mut options).context("the AI owed no action")?;
    let mut sim_panics = hard.stats.sim_panics;

    let public = redact(&position.state, seat);
    let copies = playable_copies(&position.state, seat, id);
    let ground = det_ground(&public, seat);
    let sampled = |stream: &str, count: usize| -> Vec<GameState> {
        let mut rng = Rng::new(&format!("{seed}:declined:{}:{stream}", public.turn), 0);
        (0..count)
            .map(|_| {
                let world = determinize_on(&public, seat, &mut rng, DeterminizeOptions::default(), &ground);
                held_still(search_world(world, seat))
            })
            .collect()
    };
    let pricing = create_node_counter(method.replay_nodes, None);
    let prices = decision_prices(&held_still(probe_world(&public, seat, &ground)), seat, &pricing);
    sim_panics += pricing.sim_panics();
    let fill = ReplayFill::configured(method.gate.branching);
    let mut score = |world: &GameState, line: &[ActionBody], prices: &Prices| -> Option<f64> {
        let counter = create_node_counter(method.replay_nodes, None);
        let hidden = hidden_card_ids(world, seat);
        let replay = replay_line(world, seat, line, &counter, Some(&hidden), prices, fill);
        sim_panics += counter.sim_panics();
        replay.map(|replay| replay.score)
    };

    let mut lines = vec![hard.line];
    let mut searched_panics = 0;
    for world in sampled("search", method.search_worlds) {
        for budget in [method.gate, method.wide] {
            let counter = create_node_counter(budget.nodes, None);
            let found = beam_search(&world, seat, &counter, budget, &prices);
            searched_panics += counter.sim_panics();
            // `Line.score` is before the reply, so each line is replayed on the world it was found on.
            let mut best: Option<(f64, Vec<ActionBody>)> = None;
            for line in found {
                let plays_it = line.actions.iter().any(
                    |action| matches!(action, ActionBody::Play { instance_id, .. } if copies.contains(instance_id)),
                );
                if plays_it
                    && let Some(replied) = score(&world, &line.actions, &prices)
                    && best.as_ref().is_none_or(|(held, _)| replied > *held)
                {
                    best = Some((replied, line.actions));
                }
            }
            if let Some((_, line)) = best
                && !lines[1..].contains(&line)
            {
                lines.push(line);
            }
        }
    }
    let worlds = sampled("replay", method.replay_worlds)
        .iter()
        .map(|world| lines.iter().map(|line| score(world, line, &prices)).collect())
        .collect();
    Ok(Replayed {
        lines,
        worlds,
        sim_panics: sim_panics + searched_panics,
    })
}

/* the tally */

#[derive(Debug, PartialEq)]
struct CardLine {
    /// Which of the card's lines, 0 the first found.
    index: usize,
    cell: String,
    better: usize,
    worse: usize,
}

#[derive(Debug, PartialEq)]
struct Tally {
    /// The worlds every line finished on.
    worlds: usize,
    hard: String,
    /// The card's line; `None` when no search kept one.
    card: Option<CardLine>,
}

fn median(scores: &[f64]) -> Option<f64> {
    let mut sorted = scores.to_vec();
    sorted.sort_by(f64::total_cmp);
    let upper = *sorted.get(sorted.len() / 2)?;
    if sorted.len() % 2 == 1 {
        return Some(upper);
    }
    Some(f64::midpoint(sorted[sorted.len() / 2 - 1], upper))
}

/// A line's scores as the table prints them. Wins are counted, not read off the median, which an even split
/// leaves half way to a win.
fn score_cell(scores: &[f64]) -> String {
    let won = scores
        .iter()
        .filter(|score| **score > AI_WON_SCORE_SHARE * AI_EVAL.win)
        .count();
    if won * 2 > scores.len() {
        return "won".to_string();
    }
    if won > 0 {
        return format!("won in {won} of {}", scores.len());
    }
    median(scores).map_or_else(|| "n/a".to_string(), |middle| to_fixed(middle, EVAL_DECIMALS))
}

/// Tallies `worlds` (`Replayed.worlds`). The card is held to one line on every world, its best by median, then
/// mean, then the first found: the best line of each world would be a choice no player has.
fn tally(worlds: &[Vec<Option<f64>>]) -> Tally {
    let finished: Vec<Vec<f64>> = worlds
        .iter()
        .filter_map(|row| row.iter().copied().collect())
        .collect();
    let line = |index: usize| -> Vec<f64> { finished.iter().map(|row| row[index]).collect() };
    let hard = line(0);
    let rank = |scores: &[f64]| {
        let mean = scores.iter().sum::<f64>() / scores.len() as f64;
        (median(scores).unwrap_or(f64::NEG_INFINITY), mean)
    };
    let mut best: Option<(usize, Vec<f64>)> = None;
    for index in 1..worlds.first().map_or(0, Vec::len) {
        let scores = line(index);
        if best.as_ref().is_none_or(|(_, held)| rank(&scores) > rank(held)) {
            best = Some((index - 1, scores));
        }
    }
    let above = |ours: &[f64], theirs: &[f64]| ours.iter().zip(theirs).filter(|(a, b)| a > b).count();
    Tally {
        worlds: finished.len(),
        hard: score_cell(&hard),
        card: best.map(|(index, scores)| CardLine {
            index,
            cell: score_cell(&scores),
            better: above(&scores, &hard),
            worse: above(&hard, &scores),
        }),
    }
}

/* the games */

struct Row {
    turn: i32,
    hand: Vec<String>,
    hard_line: String,
    card_line: Option<String>,
    tally: Tally,
    /// The worlds asked for.
    asked: usize,
}

struct Game {
    n: i32,
    face: SweepFace,
    seed: String,
    playable: usize,
    declined: usize,
    played: bool,
    rows: Vec<Row>,
    /// What went wrong in it, if anything did.
    trouble: Vec<String>,
}

/// What a record says went wrong in its game.
fn record_trouble(record: &MatchRecord) -> Vec<String> {
    let mut trouble: Vec<String> = record.thrown.iter().map(|error| error.message.clone()).collect();
    for (count, what) in [
        (record.rejected.len(), "rejected action(s)"),
        (usize::try_from(record.fallbacks).unwrap_or(0), "fallback(s)"),
        (record.sim_panics, "simulated panic(s)"),
    ] {
        if count > 0 {
            trouble.push(format!("{count} {what}"));
        }
    }
    trouble
}

fn row_of(position: &Position, seat: PlayerId, replayed: &Replayed) -> Row {
    let public = redact(&position.state, seat);
    let in_words = |line: &[ActionBody]| {
        let steps: Vec<String> = line
            .iter()
            .map(|action| describe(&public, seat, action).trim_end().to_string())
            .collect();
        steps.join(" | ")
    };
    let tally = tally(&replayed.worlds);
    Row {
        turn: public.turn,
        hand: hand_names(&public, seat),
        hard_line: in_words(&replayed.lines[0]),
        card_line: tally
            .card
            .as_ref()
            .map(|card| in_words(&replayed.lines[card.index + 1])),
        tally,
        asked: replayed.worlds.len(),
    }
}

/// Plays game `n` as the sweep's pass 2 and replays its declined positions. A failure is the game's trouble.
fn play_game(
    id: &str,
    at_risk: &[String],
    keep_out: &[String],
    tier: Difficulty,
    face: SweepFace,
    n: i32,
) -> Game {
    // The preview is this thread's: another of rayon's workers would deal without the unshipped sets.
    let _preview = preview_every_set();
    let mut game = Game {
        n,
        face,
        seed: format!("game {n}, {face}"),
        playable: 0,
        declined: 0,
        played: false,
        rows: Vec::new(),
        trouble: Vec::new(),
    };
    let dealt = catch_unwind(|| pass2_game(id, at_risk, keep_out, tier, face, n));
    let (config, seat): (MatchConfig, PlayerId) = match dealt {
        Ok(dealt) => dealt,
        Err(payload) => {
            let why = panic_message(payload.as_ref());
            game.trouble.push(format!("dealing it panicked: {why}"));
            return game;
        }
    };
    game.seed.clone_from(&config.seed);

    let watch = RefCell::new(Watch::new(id, seat));
    let mut hooks = MatchHooks {
        time_decision: Some(Box::new(|state, seat, rng, run| {
            watch.borrow_mut().decision(state, seat, rng);
            run();
        })),
        after_action: Some(Box::new(|before, after, seat, action| {
            watch.borrow_mut().action(before, after, seat, action);
        })),
        ..MatchHooks::default()
    };
    match catch_unwind(AssertUnwindSafe(|| play_match(&config, &mut hooks))) {
        Ok(record) => game.trouble.extend(record_trouble(&record)),
        Err(payload) => {
            let why = panic_message(payload.as_ref());
            game.trouble.push(format!("the match panicked: {why}"));
        }
    }
    drop(hooks);
    let watch = watch.into_inner();
    game.playable = watch.playable;
    game.declined = watch.declined.len();
    game.played = watch.played;
    if watch.open.is_some() {
        game.trouble
            .push("its last playable turn was cut off".to_string());
    }

    for position in &watch.declined {
        let turn = position.state.turn;
        let replayed = catch_unwind(AssertUnwindSafe(|| {
            let replayed = replay_position(position, seat, id, &config.seed, &METHOD)?;
            Ok::<_, anyhow::Error>((row_of(position, seat, &replayed), replayed.sim_panics))
        }))
        .unwrap_or_else(|payload| bail!("panicked: {}", panic_message(payload.as_ref())));
        match replayed {
            Ok((row, sim_panics)) => {
                game.rows.push(row);
                if sim_panics > 0 {
                    game.trouble
                        .push(format!("turn {turn}'s replay: {sim_panics} simulated panic(s)"));
                }
            }
            Err(why) => game.trouble.push(format!("turn {turn}'s replay: {why}")),
        }
    }
    game
}

/* the output */

/// The number a card's id ends in, and the face.
fn label(id: &str, face: SweepFace) -> String {
    let number = id.rsplit_once('-').map_or(id, |(_, number)| number);
    format!("{number} {face}")
}

/// `tier`'s name as a sentence starts with it.
fn titled(tier: Difficulty) -> &'static str {
    match tier {
        Difficulty::Easy => "Easy",
        Difficulty::Medium => "Medium",
        Difficulty::Hard => "Hard",
    }
}

fn table(id: &str, tier: Difficulty, games: &[&Game]) -> String {
    let mut out = format!(
        "| face | n, turn | hand | {}'s line | best card line | card better / worse |\n|---|---|---:|---:|---:|---:|\n",
        titled(tier)
    );
    for game in games {
        for row in &game.rows {
            let (cell, mut count) = row.tally.card.as_ref().map_or_else(
                || ("none".to_string(), "n/a".to_string()),
                |card| (card.cell.clone(), format!("{} / {}", card.better, card.worse)),
            );
            if row.tally.worlds < row.asked {
                count.push_str(&format!(" ({} of {} worlds)", row.tally.worlds, row.asked));
            }
            out.push_str(&format!(
                "| {} | {}, {} | {} | {} | {cell} | {count} |\n",
                label(id, game.face),
                game.n,
                row.turn,
                row.hand.len(),
                row.tally.hard
            ));
        }
    }
    out
}

fn face_report(id: &str, tier: Difficulty, face: SweepFace, games: &[Game]) -> String {
    let games: Vec<&Game> = games.iter().filter(|game| game.face == face).collect();
    let sum = |count: fn(&Game) -> usize| games.iter().map(|game| count(game)).sum::<usize>();
    let mut out = format!(
        "## {}\n\n{} game(s): playable at {} turn start(s), declined at {}, played in {} game(s).\n",
        label(id, face),
        games.len(),
        sum(|game| game.playable),
        sum(|game| game.declined),
        sum(|game| usize::from(game.played))
    );
    let troubled: Vec<&&Game> = games.iter().filter(|game| !game.trouble.is_empty()).collect();
    if !troubled.is_empty() {
        out.push_str(&format!("\n{} game(s) with trouble:\n\n", troubled.len()));
        for game in troubled {
            out.push_str(&format!("- `{}`: {}\n", game.seed, game.trouble.join("; ")));
        }
    }
    if sum(|game| game.rows.len()) == 0 {
        return out;
    }
    out.push_str(&format!("\n{}", table(id, tier, &games)));
    for game in games {
        for row in &game.rows {
            out.push_str(&format!(
                "\n`{}`, turn {}\n\n- hand: {}\n- {}'s line: {}\n- best card line: {}\n",
                game.seed,
                row.turn,
                row.hand.join(", "),
                titled(tier),
                row.hard_line,
                row.card_line
                    .as_deref()
                    .unwrap_or("none, no search kept a line that plays it")
            ));
        }
    }
    out
}

/// The report's path as printed and its inputs: `named`, else the last report of record.
fn report_inputs(named: Option<&str>) -> Result<(String, ReportInputs)> {
    let (shown, path) = match named {
        Some(path) => (path.to_string(), path.into()),
        None => {
            let table = repo_root().join(SHADOW_BAN_RS);
            let text =
                std::fs::read_to_string(&table).with_context(|| format!("reading {}", table.display()))?;
            let last = record_paths(&text)?
                .pop()
                .with_context(|| format!("{SHADOW_BAN_RS} names no report of record"))?;
            let path = repo_root().join(&last);
            (last, path)
        }
    };
    let text = std::fs::read_to_string(&path).with_context(|| format!("reading {shown}"))?;
    let inputs = read_report(&text).with_context(|| shown.clone())?;
    Ok((shown, inputs))
}

/// `cargo jackioh declined`.
pub fn run(args: Args) -> Result<()> {
    jackioh_cards::register_all();
    let id = args.id.as_str();
    {
        let _preview = preview_every_set();
        if !query(&CatalogQueryArgs::default()).iter().any(|def| def.id == id) {
            bail!("`{id}` is not a non-token card id");
        }
    }
    let tier = AI_SWEEP
        .tiers
        .iter()
        .copied()
        .find(|tier| tier.as_str() == args.tier)
        .with_context(|| format!("`{}` is not a tier the sweep plays", args.tier))?;
    let faces: Vec<SweepFace> = SweepFace::ALL
        .into_iter()
        .filter(|face| args.face.as_deref().is_none_or(|named| named == face.as_str()))
        .collect();
    let (report, inputs) = report_inputs(args.from_report.as_deref())?;
    if let Some(notice) = tree_notice(inputs.tree.as_deref(), head_commit().as_deref()) {
        eprintln!("[declined] {notice}");
    }
    let keep_out = keep_out_of(SHADOW_BAN, &inputs.pass1_bugs);

    let last = args
        .from
        .checked_add(args.games - 1)
        .context("--from is too large")?;
    let deals: Vec<(SweepFace, i32)> = faces
        .iter()
        .flat_map(|face| (args.from..=last).map(|n| (*face, n)))
        .collect();
    // Collected in the deals' order, so the output is the same on any number of threads.
    let games: Vec<Game> = deals
        .into_par_iter()
        .map(|(face, n)| {
            let game = play_game(id, &inputs.at_risk, &keep_out, tier, face, n);
            eprintln!("[declined] {}: {} declined", game.seed, game.declined);
            game
        })
        .collect();

    println!(
        "# {id} {}: declined turns at {tier}, games {} to {last}, dealt from {report}",
        name_of(id),
        args.from
    );
    for face in faces {
        print!("\n{}", face_report(id, tier, face, &games));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::testkit::{Scenario, json, scenario};

    const VANILLA: &str = "core-008";
    const SEAT: PlayerId = PlayerId::P1;

    /// Rows whose every line finished.
    fn worlds(rows: &[&[f64]]) -> Vec<Vec<Option<f64>>> {
        rows.iter()
            .map(|row| row.iter().copied().map(Some).collect())
            .collect()
    }

    fn counts(tally: &Tally) -> (usize, usize, usize) {
        let card = tally.card.as_ref().expect("a line of the card");
        (card.index, card.better, card.worse)
    }

    /// `won` worlds of `of` won, the rest at 4.
    fn wins(won: usize, of: usize) -> Vec<f64> {
        let win = AI_EVAL.win - 9.0;
        (0..of).map(|at| if at < won { win } else { 4.0 }).collect()
    }

    #[test]
    fn the_tally_counts_worlds_above_and_below_and_leaves_ties_out() {
        let mixed = tally(&worlds(&[
            &[10.0, 12.0],
            &[10.0, 10.0],
            &[10.0, 3.0],
            &[10.0, 11.0],
        ]));
        assert_eq!(counts(&mixed), (0, 2, 1));
        assert_eq!((mixed.worlds, mixed.hard.as_str()), (4, "10.0"));
        assert_eq!(mixed.card.map(|card| card.cell), Some("10.5".to_string()));

        let tied = tally(&worlds(&[&[7.0, 7.0], &[-2.0, -2.0]]));
        assert_eq!(counts(&tied), (0, 0, 0));
    }

    #[test]
    fn one_card_line_is_picked_for_every_world_by_its_median() {
        // The better of the two on each world would read 3 / 0.
        let split = tally(&worlds(&[&[5.0, 9.0, 0.0], &[5.0, 1.0, 8.0], &[5.0, 7.0, 1.0]]));
        assert_eq!(counts(&split), (0, 2, 1));
        let second = tally(&worlds(&[&[5.0, 1.0, 6.0], &[5.0, 9.0, 6.0], &[5.0, 1.0, 6.0]]));
        assert_eq!(counts(&second), (1, 3, 0));
        // Level medians go to the mean, and level means to the first found.
        let by_mean = tally(&worlds(&[&[5.0, 0.0, 3.0], &[5.0, 6.0, 6.0], &[5.0, 7.0, 7.0]]));
        assert_eq!(counts(&by_mean).0, 1);
        let level = tally(&worlds(&[&[5.0, 6.0, 7.0], &[5.0, 7.0, 6.0]]));
        assert_eq!(counts(&level).0, 0);
    }

    #[test]
    fn a_world_a_line_could_not_finish_is_left_out_for_every_line() {
        let mut rows = worlds(&[&[5.0, 9.0, 8.0], &[90.0, 9.0, 8.0], &[5.0, 9.0, 8.0]]);
        rows[1][2] = None;
        let cut = tally(&rows);
        assert_eq!((cut.worlds, cut.hard.as_str()), (2, "5.0"));
        assert_eq!(counts(&cut), (0, 2, 0));

        let none = tally(&[vec![Some(1.0), None]]);
        assert_eq!((none.worlds, none.hard.as_str()), (0, "n/a"));
        assert_eq!(counts(&none), (0, 0, 0));
    }

    #[test]
    fn a_cell_reads_won_only_when_most_worlds_are_won() {
        assert_eq!(score_cell(&wins(13, 24)), "won");
        assert_eq!(score_cell(&wins(12, 24)), "won in 12 of 24");
        assert_eq!(score_cell(&wins(0, 24)), "4.0");
        assert_eq!(score_cell(&wins(2, 3)), "won");
        assert_eq!(score_cell(&wins(1, 3)), "won in 1 of 3");
    }

    fn row(turn: i32, hand: usize, asked: usize, rows: &[Vec<Option<f64>>]) -> Row {
        let tally = tally(rows);
        Row {
            turn,
            hand: vec!["Mr. Vanilla".to_string(); hand],
            hard_line: "play Mr. Vanilla".to_string(),
            card_line: tally.card.as_ref().map(|_| "play Airblast Drill".to_string()),
            tally,
            asked,
        }
    }

    #[test]
    fn the_table_has_the_screen_9771_columns() {
        let won: Vec<Vec<Option<f64>>> = wins(3, 3).into_iter().map(|score| vec![Some(score); 2]).collect();
        let game = |n: i32, face: SweepFace, rows: Vec<Row>| Game {
            n,
            face,
            seed: format!("sweep2:hard:stinkyscapeplus-052:{n}"),
            playable: rows.len(),
            declined: rows.len(),
            played: false,
            rows,
            trouble: Vec::new(),
        };
        let normal = worlds(&[&[-155.0, -89.1], &[-155.0, -89.1], &[-155.0, -160.0]]);
        let base = game(
            6,
            SweepFace::Base,
            vec![row(16, 6, 3, &normal), row(18, 10, 3, &won)],
        );
        let mut short = worlds(&[&[1.5], &[2.5]]);
        short.push(vec![None]);
        let radiant = game(7, SweepFace::Radiant, vec![row(8, 9, 3, &short)]);
        assert_eq!(
            table("stinkyscapeplus-052", Difficulty::Hard, &[&base, &radiant]),
            "| face | n, turn | hand | Hard's line | best card line | card better / worse |\n\
             |---|---|---:|---:|---:|---:|\n\
             | 052 base | 6, 16 | 6 | -155.0 | -89.1 | 2 / 1 |\n\
             | 052 base | 6, 18 | 10 | won | won | 0 / 0 |\n\
             | 052 radiant | 7, 8 | 9 | 2.0 | none | n/a (2 of 3 worlds) |\n"
        );
        let report = face_report(
            "stinkyscapeplus-052",
            Difficulty::Hard,
            SweepFace::Radiant,
            &[base, radiant],
        );
        assert!(
            report.contains("1 game(s): playable at 1 turn start(s), declined at 1, played in 0 game(s).")
        );
        assert!(
            report.contains("- best card line: none, no search kept a line that plays it\n"),
            "{report}"
        );
        assert!(
            !report.contains("6, 16"),
            "the other face's rows stay out: {report}"
        );
    }

    fn vanilla_in_hand() -> Scenario {
        jackioh_cards::register_all();
        scenario(json!({
            "seed": "declined-position",
            "p1": { "hand": [VANILLA, VANILLA], "library": [VANILLA, VANILLA, VANILLA, VANILLA] },
            "p2": { "hand": [VANILLA], "library": [VANILLA, VANILLA, VANILLA, VANILLA] },
        }))
    }

    fn at(state: &GameState) -> Position {
        Position {
            state: state.clone(),
            rng: Rng::new("declined-position:ctl", 0),
        }
    }

    #[test]
    fn a_position_replays_alike_twice_and_finds_the_cards_line() {
        let small = SearchBudget {
            nodes: 120,
            lethal_nodes: 10,
            ..AI_GATE_BUDGET
        };
        let method = Method {
            gate: small,
            wide: SearchBudget {
                beam_width: 6,
                ..small
            },
            search_worlds: 1,
            replay_worlds: 2,
            replay_nodes: 1_000,
        };
        let position = at(vanilla_in_hand().state());
        let replay = || replay_position(&position, SEAT, VANILLA, "declined-position", &method).unwrap();
        let (first, second) = (replay(), replay());
        assert_eq!((&first.lines, &first.worlds), (&second.lines, &second.worlds));
        assert_eq!(first.sim_panics, 0);
        assert_eq!(first.worlds.len(), 2);
        assert!(first.worlds.iter().flatten().all(Option::is_some));

        let found = tally(&first.worlds).card.expect("a line of the card");
        let copies = playable_copies(&position.state, SEAT, VANILLA);
        assert_eq!(copies.len(), 2);
        assert!(first.lines[found.index + 1].iter().any(
            |action| matches!(action, ActionBody::Play { instance_id, .. } if copies.contains(instance_id))
        ));
        let row = row_of(&position, SEAT, &first);
        assert_eq!(row.hand, ["Mr. Vanilla", "Mr. Vanilla"]);
        assert!(
            row.card_line
                .is_some_and(|line| line.contains("play Mr. Vanilla"))
        );
    }

    #[test]
    fn a_turn_that_plays_the_card_late_is_no_refusal() {
        let mut game = vanilla_in_hand();
        let start = game.state().clone();
        let play = game.plays_of(VANILLA).remove(0);
        game.act(play.clone(), SEAT, "the late play");
        let played = game.state().clone();
        game.end_turn();
        let ended = game.state().clone();
        assert_ne!(ended.turn, start.turn);
        let rng = Rng::new("declined-watch", 0);

        let mut late = Watch::new(VANILLA, SEAT);
        late.decision(&start, SEAT, &rng);
        late.action(&start, &start, SEAT, &ActionBody::EndTurn);
        late.decision(&start, SEAT, &rng);
        late.action(&start, &played, SEAT, &play);
        late.action(&played, &ended, SEAT, &ActionBody::EndTurn);
        assert_eq!((late.playable, late.declined.len(), late.played), (1, 0, true));

        let mut refused = Watch::new(VANILLA, SEAT);
        refused.decision(&start, SEAT, &rng);
        assert!(
            refused.declined.is_empty(),
            "a turn under way is not declined yet"
        );
        refused.action(&start, &ended, SEAT, &ActionBody::EndTurn);
        assert_eq!(
            (refused.playable, refused.declined.len(), refused.played),
            (1, 1, false)
        );

        let mut other = Watch::new("core-011", SEAT);
        other.decision(&start, SEAT, &rng);
        assert_eq!(other.playable, 0);
    }
}
