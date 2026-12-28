//! `cargo jackioh battlegrounds sim --games N --seats S --seed X [--strength K | --strengths K,K,…] [--time] [--json]`
//! (docs/battlegrounds.md BG11): whole lobbies of bots (`bg_bot_step`), and how each strength, hero, augment and Unit
//! places.
//!
//! Game `n` folds from the seed `X-n`, its salts a count of its steps, its seats at strengths 1 to 5 in turn, all at
//! `--strength`, or at `--strengths`, one a seat, moved on by a seat each game so that no strength keeps one. A step
//! a bot was refused, a fight the engine refused, a game that runs past `STEPS_MAX`, an offer that breaks its guard
//! and a log that does not fold back to its state are faults: each names its game, and any exits 1. A Unit or an
//! augment counts for the seats that ended with it. The output is the same on any thread count, but for `--time`,
//! which plays the games one after another and says what a bot's shop costs.
//!
//! ```text
//! cargo jackioh battlegrounds sim --games 200
//! cargo jackioh battlegrounds sim --games 400 --strengths 1,1,2,2,3,3,4,5
//! cargo jackioh battlegrounds sim --games 50 --seats 2 --seed tune --json
//! ```

use std::collections::BTreeMap;
use std::time::Instant;

use anyhow::bail;
use jackioh_run::battlegrounds::combat::CombatEnd;
use jackioh_run::battlegrounds::{
    BgContent, BgEntry, BgFile, BgPhase, BgSeatSetup, BgSetup, BgState, BgStep, bg_bot_action, bg_bot_step,
    bg_content, bg_create, bg_fold, bg_offer_stands, bg_step,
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
    /// At least 1.
    #[arg(long)]
    games: u32,
    #[arg(long, default_value_t = BG_SEATS_MAX)]
    seats: usize,
    /// What the games' seeds start with.
    #[arg(long, default_value = "sim")]
    seed: String,
    /// Every bot at this strength, 1 to 5, instead of the five in turn.
    #[arg(long, conflicts_with = "strengths")]
    strength: Option<usize>,
    /// A strength for each seat, dealt on by a seat each game.
    #[arg(long, value_delimiter = ',')]
    strengths: Option<Vec<usize>>,
    /// What a bot's shop costs too, in microseconds.
    #[arg(long)]
    time: bool,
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
    /// Every hero and augment it was shown.
    offered: Vec<String>,
    units: Vec<String>,
}

struct Game {
    seats: Vec<Finish>,
    rounds: i32,
    fights: usize,
    ties: usize,
    longest: usize,
    /// Each fight cut off at the attack cap or stuck, by the Units in it.
    capped: Vec<String>,
    steps: usize,
    /// Each seat's shops, in nanoseconds; empty without `--time`.
    shops: Vec<u64>,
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
    /// The seats that were offered it.
    #[serde(skip_serializing_if = "Option::is_none")]
    offered: Option<u32>,
    average_place: f64,
    /// The better half's share: the top 4 of eight.
    top_half: f64,
    first: f64,
}

/// What a bot's shop takes to think through, from its first action to its Ready.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Timing {
    shops: usize,
    mean_micros: f64,
    worst_micros: f64,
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
    capped: Vec<String>,
    faults: Vec<String>,
    /// The heroes and augments no seat was offered, or none picked.
    unpicked: Vec<String>,
    strengths: Vec<Row>,
    heroes: Vec<Row>,
    augments: Vec<Row>,
    units: Vec<Row>,
    #[serde(skip_serializing_if = "Option::is_none")]
    shop: Option<Timing>,
}

pub fn run(args: Args) -> anyhow::Result<()> {
    let Command::Sim(args) = args.command;
    if args.games == 0 {
        bail!("battlegrounds sim: --games must be at least 1");
    }
    if !(BG_SEATS_MIN..=BG_SEATS_MAX).contains(&args.seats) {
        bail!("battlegrounds sim: --seats is between {BG_SEATS_MIN} and {BG_SEATS_MAX}");
    }
    check_strengths(&args)?;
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

fn check_strengths(args: &SimArgs) -> anyhow::Result<()> {
    let known = 1..=BG_BOT_NOISE.len();
    let named = args.strengths.iter().flatten().chain(&args.strength);
    if let Some(strength) = named.copied().find(|strength| !known.contains(strength)) {
        bail!(
            "battlegrounds sim: a strength is between 1 and {}, not {strength}",
            known.end()
        );
    }
    if let Some(strengths) = args.strengths.as_ref().filter(|list| list.len() != args.seats) {
        bail!(
            "battlegrounds sim: --strengths names {} for {} seats",
            strengths.len(),
            args.seats
        );
    }
    Ok(())
}

/// The strength `seat` plays game `index` at.
fn strength_of(args: &SimArgs, seat: usize, index: u32) -> usize {
    let at = seat + index as usize;
    match (&args.strengths, args.strength) {
        (Some(strengths), _) => strengths[at % strengths.len()],
        (None, Some(strength)) => strength,
        (None, None) => at % BG_BOT_NOISE.len() + 1,
    }
}

/// `bg_bot_step`, the time each shop's seat takes to answer added to its own in `open`.
fn timed_step(state: &BgState, content: &BgContent, open: &mut [u64]) -> Option<BgStep> {
    if state.phase != BgPhase::Shop {
        return bg_bot_step(state, content);
    }
    for (seat, own) in state.seats.iter().enumerate() {
        let Some(strength) = own.bot else { continue };
        let start = Instant::now();
        let action = bg_bot_action(state, content, seat, strength);
        if let Some(action) = action {
            open[seat] += start.elapsed().as_nanos() as u64;
            return Some(BgStep::Act { seat, action });
        }
    }
    bg_bot_step(state, content)
}

/// One lobby from its seed to its end.
fn play(args: &SimArgs, content: &BgContent, index: u32) -> Result<Game, String> {
    let setup = BgSetup {
        seed: format!("{}-{index}", args.seed),
        seats: (0..args.seats)
            .map(|seat| BgSeatSetup {
                name: format!("Seat {}", seat + 1),
                bot: Some(strength_of(args, seat, index)),
                ..BgSeatSetup::default()
            })
            .collect(),
        ..BgSetup::default()
    };
    let named = |error: String| format!("{}: {error}", setup.seed);
    let mut state = bg_create(&setup, content).map_err(named)?;
    let mut steps = Vec::new();
    let (mut fights, mut ties, mut longest) = (0, 0, 0);
    let units_of = |card: &str| content.unit_of_def(card).map(|unit| unit.name.clone());
    let mut capped = Vec::new();
    let mut shops = Vec::new();
    let mut open = vec![0; args.seats];
    while let Some(step) = if args.time {
        timed_step(&state, content, &mut open)
    } else {
        bg_bot_step(&state, content)
    } {
        let entry = BgEntry {
            salt: steps.len().to_string(),
            step: step.clone(),
        };
        state = bg_step(&state, content, &entry)
            .map_err(|error| named(format!("round {}, {step:?} refused: {error}", state.round)))?;
        let offers = state.seats.iter().filter_map(|own| own.offer.as_ref());
        if let Some(offer) = offers
            .into_iter()
            .find(|offer| !bg_offer_stands(content, &offer.options))
        {
            return Err(named(format!(
                "round {}, an offer breaks its guard: {:?}",
                state.round, offer.options
            )));
        }
        if step == BgStep::EndPhase {
            shops.extend(open.iter_mut().map(std::mem::take).filter(|nanos| *nanos > 0));
            fights += state.fights.len();
            for fight in &state.fights {
                if let Some(error) = &fight.refused {
                    return Err(named(format!("round {}, a fight refused: {error}", state.round)));
                }
                longest = longest.max(fight.result.attacks);
                ties += usize::from(fight.damage == 0);
                if matches!(fight.result.end, CombatEnd::AttackCap | CombatEnd::Stuck) {
                    let sides = [&fight.input.p1, &fight.input.p2].map(|side| {
                        let names: Vec<String> = side
                            .units
                            .iter()
                            .filter_map(|unit| units_of(&unit.card))
                            .collect();
                        names.join(", ")
                    });
                    capped.push(named(format!(
                        "round {}, {:?}: {} against {}",
                        state.round, fight.result.end, sides[0], sides[1]
                    )));
                }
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
                .map(|id| offer_name(content, id))
                .unwrap_or_default(),
            augments: own
                .augments
                .iter()
                .map(|held| offer_name(content, &held.id))
                .collect(),
            offered: own
                .hero_offer
                .iter()
                .chain(&own.seen_augments)
                .map(|id| offer_name(content, id))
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
        capped,
        steps: count,
        shops,
    })
}

/// What the tables call a hero or an augment.
fn offer_name(content: &BgContent, id: &str) -> String {
    match (content.heroes.get(id), content.augments.get(id)) {
        (Some(hero), _) => hero.name.clone(),
        (_, Some(augment)) => format!("{} ({:?})", augment.name, augment.tier),
        _ => id.to_string(),
    }
}

fn sim(args: &SimArgs, content: &BgContent) -> Report {
    let played: Vec<Result<Game, String>> = if args.time {
        (0..args.games).map(|index| play(args, content, index)).collect()
    } else {
        (0..args.games)
            .into_par_iter()
            .map(|index| play(args, content, index))
            .collect()
    };
    let faults: Vec<String> = played
        .iter()
        .filter_map(|game| game.as_ref().err().cloned())
        .collect();
    let games: Vec<&Game> = played.iter().filter_map(|game| game.as_ref().ok()).collect();
    let rows = |names: &dyn Fn(&Finish) -> Vec<String>| tallied(&games, args.seats, names);
    let mut offers: BTreeMap<&str, u32> = BTreeMap::new();
    for name in games
        .iter()
        .flat_map(|game| &game.seats)
        .flat_map(|seat| &seat.offered)
    {
        *offers.entry(name).or_default() += 1;
    }
    let with_offers = |mut rows: Vec<Row>| {
        for row in &mut rows {
            row.offered = Some(offers.get(row.name.as_str()).copied().unwrap_or(0));
        }
        rows
    };
    let heroes = with_offers(rows(&|seat| vec![seat.hero.clone()]));
    let augments = with_offers(rows(&|seat| seat.augments.clone()));
    let ids = content.heroes.keys().chain(content.augments.keys());
    let unpicked = ids
        .map(|id| offer_name(content, id))
        .filter(|name| !heroes.iter().chain(&augments).any(|row| row.name == *name))
        .collect();
    let mean = |total: usize| total as f64 / games.len().max(1) as f64;
    let fights: usize = games.iter().map(|game| game.fights).sum();
    let ties: usize = games.iter().map(|game| game.ties).sum();
    let shops: Vec<u64> = games.iter().flat_map(|game| &game.shops).copied().collect();
    let shop = args.time.then(|| Timing {
        shops: shops.len(),
        mean_micros: shops.iter().sum::<u64>() as f64 / shops.len().max(1) as f64 / 1000.0,
        worst_micros: shops.iter().max().copied().unwrap_or(0) as f64 / 1000.0,
    });
    Report {
        games: games.len(),
        seats: args.seats,
        average_rounds: mean(games.iter().map(|game| game.rounds as usize).sum()),
        longest_game: games.iter().map(|game| game.rounds).max().unwrap_or(0),
        average_steps: mean(games.iter().map(|game| game.steps).sum()),
        fights,
        ties: ties as f64 / fights.max(1) as f64,
        longest_fight: games.iter().map(|game| game.longest).max().unwrap_or(0),
        capped: games.iter().flat_map(|game| game.capped.clone()).collect(),
        faults,
        unpicked,
        strengths: rows(&|seat| vec![format!("strength {}", seat.strength)]),
        heroes,
        augments,
        units: rows(&|seat| {
            let mut units = seat.units.clone();
            units.sort();
            units.dedup();
            units
        }),
        shop,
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
                offered: None,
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
    println!("{} fights hit the attack cap or got stuck", report.capped.len());
    for fight in &report.capped {
        println!("  {fight}");
    }
    if let Some(shop) = &report.shop {
        println!(
            "{} shops of a bot, {:.1} µs each, the worst {:.1} µs",
            shop.shops, shop.mean_micros, shop.worst_micros
        );
    }
    for (title, rows) in [
        ("Strength", &report.strengths),
        ("Hero", &report.heroes),
        ("Augment", &report.augments),
        ("Unit in the last warband", &report.units),
    ] {
        println!(
            "\n{title:<44}{:>8}{:>7}{:>8}{:>8}{:>7}",
            "offered", "seats", "place", "top", "1st"
        );
        for row in rows.iter().take(ROWS_MAX) {
            println!(
                "{:<44}{:>8}{:>7}{:>8.2}{:>7.0}%{:>6.0}%",
                row.name,
                row.offered.map(|offered| offered.to_string()).unwrap_or_default(),
                row.seats,
                row.average_place,
                100.0 * row.top_half,
                100.0 * row.first
            );
        }
    }
    if !report.unpicked.is_empty() {
        println!("\nNever picked: {}", report.unpicked.join(", "));
    }
    for fault in &report.faults {
        println!("FAULT {fault}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_run::config::BG_HERO_OPTIONS;

    fn args(seats: usize) -> SimArgs {
        SimArgs {
            games: 2,
            seats,
            seed: "tools-test".into(),
            strength: None,
            strengths: None,
            time: false,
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
    fn a_sim_counts_what_was_offered_and_picked() {
        jackioh_cards::register_all();
        let content = bg_content();
        let report = sim(&args(8), &content);
        let offered = |rows: &[Row]| rows.iter().map(|row| row.offered.unwrap_or(0)).sum::<u32>();
        assert!(
            report
                .heroes
                .iter()
                .chain(&report.augments)
                .all(|row| row.offered >= Some(row.seats))
        );
        assert!(offered(&report.heroes) <= 2 * 8 * BG_HERO_OPTIONS as u32);
        assert_eq!(
            report.unpicked.len() + report.heroes.len() + report.augments.len(),
            16 + 36
        );
    }

    fn place(report: &Report, strength: usize) -> f64 {
        let name = format!("strength {strength}");
        let row = report.strengths.iter().find(|row| row.name == name);
        row.expect("it played").average_place
    }

    /// Its games are what makes each gap over four standard errors wide.
    #[test]
    fn r9250001_strengths_1_3_and_5_finish_in_that_order() {
        jackioh_cards::register_all();
        let report = sim(
            &SimArgs {
                games: 80,
                strengths: Some(vec![1, 3, 5, 1, 3, 5, 1, 5]),
                ..args(8)
            },
            &bg_content(),
        );
        assert_eq!(report.faults, Vec::<String>::new());
        let [weak, middle, strong] = [1, 3, 5].map(|strength| place(&report, strength));
        assert!(weak > middle && middle > strong, "{weak} {middle} {strong}");
    }

    #[test]
    #[ignore = "daily: 500 whole lobbies; r9250001_strengths_1_3_and_5_finish_in_that_order keeps the order per pull request"]
    fn every_strength_places_better_than_the_last() {
        jackioh_cards::register_all();
        let report = sim(
            &SimArgs {
                games: 500,
                ..args(8)
            },
            &bg_content(),
        );
        assert_eq!(report.faults, Vec::<String>::new());
        let places: Vec<f64> = (1..=BG_BOT_NOISE.len())
            .map(|strength| place(&report, strength))
            .collect();
        assert!(places.windows(2).all(|pair| pair[1] < pair[0]), "{places:?}");
        assert!(places[0] - places[places.len() - 1] >= 2.0, "{places:?}");
    }

    #[test]
    fn strengths_are_dealt_in_turn_over_the_seats() {
        let named = |strengths: Vec<usize>| SimArgs {
            strengths: Some(strengths),
            ..args(3)
        };
        let dealt = |args: &SimArgs, index| [0, 1, 2].map(|seat| strength_of(args, seat, index));
        let mixed = named(vec![1, 4, 5]);
        assert_eq!(dealt(&mixed, 0), [1, 4, 5]);
        assert_eq!(dealt(&mixed, 1), [4, 5, 1]);
        assert_eq!(dealt(&args(3), 4), [5, 1, 2]);
        assert!(check_strengths(&mixed).is_ok() && check_strengths(&args(3)).is_ok());
        for wrong in [vec![1, 2], vec![1, 0, 2], vec![1, 6, 2]] {
            assert!(check_strengths(&named(wrong)).is_err());
        }
        for wrong in [0, 6] {
            let every = SimArgs {
                strength: Some(wrong),
                ..args(3)
            };
            assert!(check_strengths(&every).is_err());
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
