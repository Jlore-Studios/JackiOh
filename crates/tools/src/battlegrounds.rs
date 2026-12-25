//! `cargo jackioh battlegrounds sim --games N --seats S --seed X [--strength K] [--json]` (docs/battlegrounds.md
//! BG11): whole Battlegrounds lobbies of the plain bot (`bg_bot_step`), and how each strength, hero, augment and
//! Unit places. It is how the mode's strawmen are tuned; the bot plays plainly, so read its table as a guide.
//!
//! Game `n` folds from the seed `X-n`, its salts a count of its steps, its seats at strengths 0 to 4 in turn or
//! all at `--strength`. A step a bot was refused, a fight the engine refused, a game that runs past `STEPS_MAX`
//! and a log that does not fold back to its state are faults: each names its game, and any exits 1. A Unit or an
//! augment counts for the seats that ended with it: on the warband they last fought with, or held. Nothing reads
//! a clock and games are kept in order, so the output is the same on any thread count.
//!
//! ```text
//! cargo jackioh battlegrounds sim --games 200
//! cargo jackioh battlegrounds sim --games 50 --seats 2 --seed tune --json
//! ```

use std::collections::BTreeMap;

use anyhow::bail;
use jackioh_run::battlegrounds::{
    BgContent, BgEntry, BgFile, BgSeatSetup, BgSetup, BgStep, bg_bot_step, bg_content, bg_create, bg_fold,
    bg_step,
};
use jackioh_run::config::{BG_BOT_NOISE, BG_SEATS_MAX, BG_SEATS_MIN};
use rayon::prelude::*;
use serde::Serialize;

/// Far more steps than a lobby of eight takes to end: past it a bot is stuck.
const STEPS_MAX: usize = 20_000;
/// The rows each table prints at most.
const ROWS_MAX: usize = 80;

#[derive(clap::Args, Debug)]
pub struct Args {
    #[command(subcommand)]
    command: Command,
}

#[derive(clap::Subcommand, Debug)]
enum Command {
    /// Lobbies of bots, and how each strength, hero, augment and Unit places.
    Sim(SimArgs),
}

#[derive(clap::Args, Debug)]
struct SimArgs {
    /// How many lobbies to play, at least 1.
    #[arg(long)]
    games: u32,
    #[arg(long, default_value_t = BG_SEATS_MAX)]
    seats: usize,
    /// What the games' seeds start with.
    #[arg(long, default_value = "sim")]
    seed: String,
    /// Every bot at this strength, 0 to 4, instead of the five in turn.
    #[arg(long)]
    strength: Option<usize>,
    /// The report as JSON.
    #[arg(long)]
    json: bool,
}

/// One seat at the end of its game.
struct Finish {
    place: i32,
    strength: usize,
    hero: String,
    augments: Vec<String>,
    units: Vec<String>,
}

struct Game {
    seats: Vec<Finish>,
    rounds: i32,
    fights: usize,
    ties: usize,
    longest: usize,
    steps: usize,
}

/// How often something was there and how it placed.
#[derive(Default, Clone, Copy)]
struct Tally {
    seats: u32,
    places: i32,
    top: u32,
    first: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    name: String,
    seats: u32,
    average_place: f64,
    /// The better half's share: the top 4 of eight.
    top_half: f64,
    first: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    games: usize,
    seats: usize,
    average_rounds: f64,
    longest_game: i32,
    average_steps: f64,
    fights: usize,
    ties: f64,
    longest_fight: usize,
    faults: Vec<String>,
    strengths: Vec<Row>,
    heroes: Vec<Row>,
    augments: Vec<Row>,
    units: Vec<Row>,
}

pub fn run(args: Args) -> anyhow::Result<()> {
    let Command::Sim(args) = args.command;
    if args.games == 0 {
        bail!("battlegrounds sim: --games must be at least 1");
    }
    if !(BG_SEATS_MIN..=BG_SEATS_MAX).contains(&args.seats) {
        bail!("battlegrounds sim: --seats is between {BG_SEATS_MIN} and {BG_SEATS_MAX}");
    }
    if args
        .strength
        .is_some_and(|strength| strength >= BG_BOT_NOISE.len())
    {
        bail!(
            "battlegrounds sim: --strength is between 0 and {}",
            BG_BOT_NOISE.len() - 1
        );
    }
    jackioh_cards::register_all();
    let report = sim(&args, &bg_content());
    if args.json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        print(&report);
    }
    if !report.faults.is_empty() {
        bail!("battlegrounds sim: {} faults", report.faults.len());
    }
    Ok(())
}

/// One lobby from its seed to its end.
fn play(args: &SimArgs, content: &BgContent, index: u32) -> Result<Game, String> {
    let setup = BgSetup {
        seed: format!("{}-{index}", args.seed),
        seats: (0..args.seats)
            .map(|seat| BgSeatSetup {
                name: format!("Seat {}", seat + 1),
                bot: Some(
                    args.strength
                        .unwrap_or((seat + index as usize) % BG_BOT_NOISE.len()),
                ),
            })
            .collect(),
    };
    let named = |error: String| format!("{}: {error}", setup.seed);
    let mut state = bg_create(&setup, content).map_err(named)?;
    let mut steps = Vec::new();
    let (mut fights, mut ties, mut longest) = (0, 0, 0);
    while let Some(step) = bg_bot_step(&state, content) {
        let entry = BgEntry {
            salt: steps.len().to_string(),
            step: step.clone(),
        };
        state = bg_step(&state, content, &entry)
            .map_err(|error| named(format!("round {}, {step:?} refused: {error}", state.round)))?;
        if step == BgStep::EndPhase {
            fights += state.fights.len();
            for fight in &state.fights {
                if let Some(error) = &fight.refused {
                    return Err(named(format!("round {}, a fight refused: {error}", state.round)));
                }
                longest = longest.max(fight.result.attacks);
                ties += usize::from(fight.damage == 0);
            }
        }
        steps.push(entry);
        if steps.len() > STEPS_MAX {
            return Err(named(format!(
                "no end after {STEPS_MAX} steps, in round {}",
                state.round
            )));
        }
    }
    let count = steps.len();
    let file = BgFile {
        setup: setup.clone(),
        steps,
    };
    if bg_fold(&file, content).map_err(named)? != state {
        return Err(named("its log folds to another state".into()));
    }
    let units_of = |card: &str| content.unit_of_def(card).map(|unit| unit.name.clone());
    let seats = state
        .seats
        .iter()
        .zip(&setup.seats)
        .map(|(own, seat)| Finish {
            place: own.place.unwrap_or(0),
            strength: seat.bot.unwrap_or(0),
            hero: own
                .hero
                .as_ref()
                .and_then(|id| content.heroes.get(id))
                .map(|hero| hero.name.clone())
                .unwrap_or_default(),
            augments: own
                .augments
                .iter()
                .filter_map(|held| content.augments.get(&held.id))
                .map(|augment| format!("{} ({:?})", augment.name, augment.tier))
                .collect(),
            units: own
                .fielded
                .iter()
                .flat_map(|fielded| &fielded.warband.units)
                .filter_map(|unit| units_of(&unit.card))
                .collect(),
        })
        .collect();
    Ok(Game {
        seats,
        rounds: state.round,
        fights,
        ties,
        longest,
        steps: count,
    })
}

fn sim(args: &SimArgs, content: &BgContent) -> Report {
    let played: Vec<Result<Game, String>> = (0..args.games)
        .into_par_iter()
        .map(|index| play(args, content, index))
        .collect();
    let faults: Vec<String> = played
        .iter()
        .filter_map(|game| game.as_ref().err().cloned())
        .collect();
    let games: Vec<&Game> = played.iter().filter_map(|game| game.as_ref().ok()).collect();
    let rows = |names: &dyn Fn(&Finish) -> Vec<String>| tallied(&games, args.seats, names);
    let mean = |total: usize| total as f64 / games.len().max(1) as f64;
    let fights: usize = games.iter().map(|game| game.fights).sum();
    let ties: usize = games.iter().map(|game| game.ties).sum();
    Report {
        games: games.len(),
        seats: args.seats,
        average_rounds: mean(games.iter().map(|game| game.rounds as usize).sum()),
        longest_game: games.iter().map(|game| game.rounds).max().unwrap_or(0),
        average_steps: mean(games.iter().map(|game| game.steps).sum()),
        fights,
        ties: ties as f64 / fights.max(1) as f64,
        longest_fight: games.iter().map(|game| game.longest).max().unwrap_or(0),
        faults,
        strengths: rows(&|seat| vec![format!("strength {}", seat.strength)]),
        heroes: rows(&|seat| vec![seat.hero.clone()]),
        augments: rows(&|seat| seat.augments.clone()),
        units: rows(&|seat| {
            let mut units = seat.units.clone();
            units.sort();
            units.dedup();
            units
        }),
    }
}

/// Each name's tally, the best average place first.
fn tallied(games: &[&Game], seats: usize, names: &dyn Fn(&Finish) -> Vec<String>) -> Vec<Row> {
    let half = (seats / 2) as i32;
    let mut tallies: BTreeMap<String, Tally> = BTreeMap::new();
    for seat in games.iter().flat_map(|game| &game.seats) {
        for name in names(seat) {
            let tally = tallies.entry(name).or_default();
            tally.seats += 1;
            tally.places += seat.place;
            tally.top += u32::from(seat.place <= half);
            tally.first += u32::from(seat.place == 1);
        }
    }
    let mut rows: Vec<Row> = tallies
        .into_iter()
        .map(|(name, tally)| {
            let of = |count: u32| f64::from(count) / f64::from(tally.seats);
            Row {
                name,
                seats: tally.seats,
                average_place: f64::from(tally.places) / f64::from(tally.seats),
                top_half: of(tally.top),
                first: of(tally.first),
            }
        })
        .collect();
    rows.sort_by(|a, b| a.average_place.total_cmp(&b.average_place));
    rows
}

fn print(report: &Report) {
    println!(
        "battlegrounds sim: {} games of {} bots, {:.1} rounds a game (longest {}), {:.0} steps a game",
        report.games, report.seats, report.average_rounds, report.longest_game, report.average_steps
    );
    println!(
        "{} fights, {:.1}% ties, the longest {} attacks",
        report.fights,
        100.0 * report.ties,
        report.longest_fight
    );
    for (title, rows) in [
        ("Strength", &report.strengths),
        ("Hero", &report.heroes),
        ("Augment", &report.augments),
        ("Unit in the last warband", &report.units),
    ] {
        println!(
            "\n{title:<44}{:>7}{:>8}{:>8}{:>7}",
            "seats", "place", "top", "1st"
        );
        for row in rows.iter().take(ROWS_MAX) {
            println!(
                "{:<44}{:>7}{:>8.2}{:>7.0}%{:>6.0}%",
                row.name,
                row.seats,
                row.average_place,
                100.0 * row.top_half,
                100.0 * row.first
            );
        }
    }
    for fault in &report.faults {
        println!("FAULT {fault}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(seats: usize) -> SimArgs {
        SimArgs {
            games: 2,
            seats,
            seed: "tools-test".into(),
            strength: None,
            json: false,
        }
    }

    #[test]
    fn a_sim_plays_its_games_to_the_end_and_counts_every_seat() {
        jackioh_cards::register_all();
        let content = bg_content();
        for seats in [2, 8] {
            let report = sim(&args(seats), &content);
            assert_eq!(report.faults, Vec::<String>::new());
            assert_eq!(report.games, 2);
            let counted: u32 = report.heroes.iter().map(|row| row.seats).sum();
            assert_eq!(counted as usize, 2 * seats);
            assert!(report.fights > 0 && report.longest_fight > 0);
        }
    }

    #[test]
    fn a_sim_is_the_same_run_twice() {
        jackioh_cards::register_all();
        let content = bg_content();
        let json = |report: &Report| serde_json::to_string(report).expect("a report serializes");
        assert_eq!(json(&sim(&args(4), &content)), json(&sim(&args(4), &content)));
    }
}
