//! `cargo jackioh battlegrounds sim --games N --seats S --seed X [--strength K | --strengths K,K,…] [--time] [--json]
//! [--deal] [--lean N] [--gift unit|spell|backrow] [--weigh N] [--trick N] [--raw FILE] [--from N] [--save FILE]`
//! (docs/battlegrounds.md BG11): whole lobbies of bots (`bg_bot_step`), how each strength, hero, tribe, augment, Unit and backrow card places (`tables`), which cards
//! and comps are out of line (`comps`, #9955), and what misses the balance pass's targets (`targets`, #9264).
//! The report also names the content no shop offered and, of what was offered, nothing bought (`tables`
//! coverage, #10256): report-only lines, never faults, and a short run names much content by luck alone.
//! `battlegrounds add FILE…` reports several `--save`d runs as one (`saved`), and `battlegrounds daily DAYS --out DIR`
//! what the days of games the workflow keeps say together (`daily`, #9956).
//!
//! Game `n` folds from the seed `X-n`, its salts a count of its steps, its seats at strengths 1 to 5 in turn, all at
//! `--strength`, or at `--strengths`, one a seat, moved on by a seat each game so that no strength keeps one. A step
//! a bot was refused, a fight the engine refused, a game that runs past `STEPS_MAX`, an offer of the wrong augments
//! (`offer_fault`), a fight's damage beside its parts (`damage_fault`), a recorded result that is not
//! its fight's (`result_fault`) and a log that does not fold back to its state are faults: each names its
//! game, and any exits 1. A Unit or an
//! augment counts for the seats that ended with it. The output is the same on any thread count, but for `--time`,
//! which plays the games one after another and says what a bot's shop costs.
//!
//! What the bots like biases a table of what they chose: a hero only the best bot takes looks strong. Four options
//! take the choice from them: `--deal` deals each hero and augment at random among those offered, `--lean N` has each
//! bot like a Unit of the tribe it was dealt by N, so the table says what aiming at one is worth, `--gift` puts one
//! random card of a kind in every hand each second round and tables what each was worth, and `--weigh N` fights one
//! fight in N again with each of its cards taken out (`weigh`). `--trick N` fights one lopsided fight in N again with
//! each trick put into the smaller side (`tricks`).
//!
//! ```text
//! cargo jackioh battlegrounds sim --games 200
//! cargo jackioh battlegrounds sim --games 400 --strengths 1,1,2,2,3,3,4,5
//! cargo jackioh battlegrounds sim --games 50 --seats 2 --seed tune --json
//! cargo jackioh battlegrounds sim --games 2000 --deal --lean 80 --weigh 20
//! cargo jackioh battlegrounds sim --games 1000 --from 1000 --deal --lean 80 --save b.jsonl
//! cargo jackioh battlegrounds add a.jsonl b.jsonl
//! cargo jackioh battlegrounds fuzz --seeds 40
//! cargo jackioh battlegrounds fuzz --seed tune --from 7 --seeds 1
//! ```

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::time::Instant;

use anyhow::{Context, bail};
use jackioh_engine::rng::Rng;
use jackioh_engine::wire::{PlayerId, Winner};
use jackioh_run::battlegrounds::combat::CombatEnd;
use jackioh_run::battlegrounds::{
    BgAction, BgAugmentCategory, BgBackrowKind, BgCard, BgContent, BgEntry, BgFight, BgFile, BgFoe, BgOffer,
    BgOutcome, BgPair, BgPhase, BgResult, BgSeat, BgSeatSetup, BgSetup, BgState, BgStep, BgTribe,
    bg_bot_lean, bg_bot_leaning, bg_bot_leaning_step, bg_content, bg_create, bg_fold, bg_offer_of_tier,
    bg_offer_stands, bg_pool_fault, bg_step, bg_survivor_tiers,
};
use jackioh_run::config::{
    BG_AUGMENT_ROUNDS, BG_BOT_NOISE, BG_BOT_TASTE_TRIBE, BG_DAMAGE_CAP_LATE, BG_DAMAGE_CAPS,
    BG_DAMAGE_UNCAPPED_ALIVE, BG_HAND_MAX, BG_SEATS_MAX, BG_SEATS_MIN,
};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;

mod comps;
mod daily;
pub(crate) mod fuzz;
mod lopsided;
mod saved;
mod springs;
mod tables;
mod targets;
mod tricks;
mod weigh;

use comps::Stood;
use daily::{DailyArgs, daily};
use lopsided::Sizes;
use saved::{Played, join, lines, read, rules};
use springs::{Springs, note_springs};
use tables::{BEHIND_FROM, STEP_SECONDS, print, report, step_seconds};
use tricks::{Tricks, try_tricks};
use weigh::{Weighed, weigh};

/// Far more steps than a lobby of eight takes to end: past it a bot is stuck.
const STEPS_MAX: usize = 20_000;
/// `--gift` gives on each round this divides.
const GIFT_EVERY: i32 = 2;

#[derive(clap::Args, Debug)]
pub struct Args {
    #[command(subcommand)]
    command: Command,
}

#[derive(clap::Subcommand, Debug)]
enum Command {
    /// Lobbies of bots, and how each strength, hero, tribe, augment, Unit and backrow card places.
    Sim(SimArgs),
    /// Several runs of `sim --save` reported as one run of all their games.
    Add(AddArgs),
    /// The days `.github/workflows/battlegrounds.yml` has played, together: what is broken, how sure and since when.
    Daily(DailyArgs),
    /// Random-action lobbies, forged refusals among them, and the fold, pool, places and views after every step.
    Fuzz(fuzz::FuzzArgs),
}

#[derive(clap::Args, Debug)]
struct AddArgs {
    /// What `sim --save` wrote: runs of the same options and content that share no game.
    #[arg(required = true)]
    files: Vec<PathBuf>,
    /// The report as JSON.
    #[arg(long)]
    json: bool,
}

#[derive(clap::ValueEnum, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Gift {
    Unit,
    Spell,
    Backrow,
}

/// Saved with a run, but for what changes neither its games nor its report.
#[derive(clap::Args, Serialize, Deserialize, Clone, Debug, PartialEq)]
pub(crate) struct SimArgs {
    /// At least 1.
    #[arg(long)]
    pub(crate) games: u32,
    /// The first game's number, so that runs of one seed share no game.
    #[arg(long, default_value_t = 0)]
    pub(crate) from: u32,
    #[arg(long, default_value_t = BG_SEATS_MAX)]
    pub(crate) seats: usize,
    /// What the games' seeds start with.
    #[arg(long, default_value = "sim")]
    pub(crate) seed: String,
    /// Every bot at this strength, 1 to 5, instead of the five in turn.
    #[arg(long, conflicts_with = "strengths")]
    pub(crate) strength: Option<usize>,
    /// A strength for each seat, dealt on by a seat each game.
    #[arg(long, value_delimiter = ',')]
    pub(crate) strengths: Option<Vec<usize>>,
    /// Heroes and augments at random among those offered, whatever the bots like.
    #[arg(long)]
    pub(crate) deal: bool,
    /// How much each bot likes a Unit of the tribe it leans to, instead of the little it does by itself.
    #[arg(long)]
    pub(crate) lean: Option<i32>,
    /// One random card of a kind for every seat each second round, and what each was worth.
    #[arg(long)]
    pub(crate) gift: Option<Gift>,
    /// The named units dealt into hands in turn each second round, by id, whatever the bots like.
    #[arg(long, value_delimiter = ',')]
    #[serde(default)]
    pub(crate) units: Vec<String>,
    /// The named heroes picked whenever one is among a seat's offered heroes, by id.
    #[arg(long, value_delimiter = ',')]
    #[serde(default)]
    pub(crate) heroes: Vec<String>,
    /// The named augments picked whenever one is among a seat's offered augments, by id.
    #[arg(long, value_delimiter = ',')]
    #[serde(default)]
    pub(crate) augments: Vec<String>,
    /// The named backrow cards dealt into hands in turn each second round, by id.
    #[arg(long, value_delimiter = ',')]
    #[serde(default)]
    pub(crate) backrow: Vec<String>,
    /// The named tavern spells dealt into hands in turn each second round, by id.
    #[arg(long, value_delimiter = ',')]
    #[serde(default)]
    pub(crate) spells: Vec<String>,
    /// Fights one fight in N again with each of its Units and backrow cards taken out.
    #[arg(long)]
    pub(crate) weigh: Option<u32>,
    /// Fights one fight in N with a clearly smaller side again, each trick of its tavern tier in its warband.
    #[arg(long)]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) trick: Option<u32>,
    /// Skips the check that each game's log folds back to its state, which takes as long as the game,
    /// except for the invocation's first game, which still folds as a sample. Saved with the run,
    /// so that added runs still report the sample; older headers without it read as a full run.
    #[arg(long)]
    #[serde(default)]
    pub(crate) quick: bool,
    /// Plays the content with this JSON file merged onto it, so a number is tried without a build:
    /// `{"units": {"bg-krul": {"health": 9}}}`; a null takes a field or an entry away.
    #[arg(long = "try")]
    #[serde(skip)]
    pub(crate) trial: Option<PathBuf>,
    /// Writes a line of JSON a seat, for a question no table answers.
    #[arg(long)]
    #[serde(skip)]
    pub(crate) raw: Option<PathBuf>,
    /// Writes the games themselves, for `battlegrounds add`.
    #[arg(long)]
    #[serde(skip)]
    pub(crate) save: Option<PathBuf>,
    /// What a bot's shop costs too, in microseconds.
    #[arg(long)]
    pub(crate) time: bool,
    /// The report as JSON.
    #[arg(long)]
    #[serde(skip)]
    pub(crate) json: bool,
}

impl Default for SimArgs {
    fn default() -> SimArgs {
        SimArgs {
            games: 1,
            from: 0,
            seats: BG_SEATS_MAX,
            seed: "sim".into(),
            strength: None,
            strengths: None,
            deal: false,
            lean: None,
            gift: None,
            units: Vec::new(),
            heroes: Vec::new(),
            augments: Vec::new(),
            backrow: Vec::new(),
            spells: Vec::new(),
            weigh: None,
            trick: None,
            quick: false,
            trial: None,
            raw: None,
            save: None,
            time: false,
            json: false,
        }
    }
}

impl SimArgs {
    /// One lobby of the fuzz gate's Battlegrounds rotation: game `index` of `seed` with these content
    /// ids forced in, the fold check on (#10255).
    pub(crate) fn forced(
        seed: String,
        index: u32,
        units: Vec<String>,
        heroes: Vec<String>,
        augments: Vec<String>,
        backrow: Vec<String>,
        spells: Vec<String>,
    ) -> SimArgs {
        SimArgs {
            games: 1,
            from: index,
            seed,
            units,
            heroes,
            augments,
            backrow,
            spells,
            ..SimArgs::default()
        }
    }
}

/// One seat at the end of its game.
#[derive(Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct Finish {
    game: u32,
    place: i32,
    strength: usize,
    hero: String,
    tier: i32,
    /// The round it went out or won in.
    round: i32,
    /// Each with the round it was picked in.
    augments: Vec<(String, i32)>,
    /// Every hero and augment it was shown.
    offered: Vec<String>,
    /// Whether a tribe augment was among them (R9949001).
    tribal: bool,
    /// The options of its augment offers it swapped.
    swaps: usize,
    /// Its last warband: each Unit's name, whether it is Radiant, and the Attack and Health it had gained.
    units: Vec<(String, bool, i32)>,
    /// How many of those stood in the backrow (R9948000).
    behind: usize,
    /// The backrow of that warband.
    backrow: Vec<String>,
    /// The tribe it leaned to, whatever it ended with.
    lean: Option<BgTribe>,
    /// How many of its Units are of each tribe.
    tribes: BTreeMap<BgTribe, usize>,
    traps_bought: u32,
    fields_bought: u32,
    spells_bought: u32,
    /// Its Health and Armor as each round starts, from round 2.
    health: Vec<i32>,
    /// What `--gift` gave it, on which round and at which tavern tier.
    gifts: Vec<(String, i32, i32)>,
    /// What it fielded in each round it lived to.
    warbands: Vec<Stood>,
}

/// One round of a game.
#[derive(Serialize, Deserialize, Clone, Copy, Default)]
struct RoundNote {
    fights: usize,
    ties: usize,
    /// The fights won from tavern Tier `BEHIND_FROM` on, and those of them whose winner had a Unit in its backrow.
    won_late: usize,
    won_behind: usize,
    /// Fights with no attack in them.
    silent: usize,
    /// The steps of its longest fight, which its time is made of.
    steps: usize,
    /// The steps of all its fights.
    all_steps: usize,
    /// Fights whose steps are shown for less than `STEP_SECONDS` each.
    hurried: usize,
    damage: i32,
    /// The living seats and, over them, their tavern tiers, Units and those Units' Attack and Health.
    alive: usize,
    tiers: i32,
    units: usize,
    stats: i32,
    out: usize,
    /// Absent from a game saved before R9966000, as `Game::tricks` is.
    #[serde(default)]
    sizes: Sizes,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Game {
    seats: Vec<Finish>,
    rounds: Vec<RoundNote>,
    longest: usize,
    /// Each fight cut off at the attack cap or stuck, by the Units in it.
    capped: Vec<String>,
    steps: usize,
    /// Each seat's shops, in nanoseconds; empty without `--time`.
    shops: Vec<u64>,
    weighed: Weighed,
    #[serde(default)]
    tricks: Tricks,
    /// By each Field Trap's name.
    springs: BTreeMap<String, Springs>,
    /// The forced content ids this lobby held: named heroes and augments picked, named units, tavern
    /// spells and backrow cards dealt (#10255).
    #[serde(default)]
    pub(crate) forced: Vec<String>,
    /// The content entry ids the shops, hero offers and augment offers showed this game.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    shown: BTreeSet<String>,
    /// The content entry ids a seat bought out of a shop this game.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    bought: BTreeSet<String>,
    /// Whether this game ran the log-fold check and matched. Skipped when false, so saves
    /// of unfolded games read exactly as before and the probe hash does not move.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    folded: bool,
}

pub fn run(args: Args) -> anyhow::Result<()> {
    match args.command {
        Command::Sim(args) => sim(&args),
        Command::Add(args) => add(&args),
        Command::Daily(args) => daily(&args),
        Command::Fuzz(args) => fuzz::run(&args),
    }
}

fn add(args: &AddArgs) -> anyhow::Result<()> {
    let runs = args
        .files
        .iter()
        .map(|path| read(path))
        .collect::<anyhow::Result<_>>()?;
    let (played_as, content, played) = join(runs).context("battlegrounds add")?;
    show(&played_as, &content, &played, args.json)
}

fn sim(args: &SimArgs) -> anyhow::Result<()> {
    if args.games == 0 {
        bail!("battlegrounds sim: --games must be at least 1");
    }
    if args.from.checked_add(args.games).is_none() {
        bail!("battlegrounds sim: --from and --games go past the last game's number");
    }
    for (option, each) in [("--weigh", args.weigh), ("--trick", args.trick)] {
        if each == Some(0) {
            bail!("battlegrounds sim: {option} must be at least 1");
        }
    }
    if !(BG_SEATS_MIN..=BG_SEATS_MAX).contains(&args.seats) {
        bail!("battlegrounds sim: --seats is between {BG_SEATS_MIN} and {BG_SEATS_MAX}");
    }
    check_strengths(args)?;
    jackioh_cards::register_all();
    let mut content = bg_content();
    if let Some(path) = &args.trial {
        let text = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        content = tried(&content, serde_json::from_str(&text)?)?;
    }
    check_forcing("sim", &content, args)?;
    let played = play_all(args, &content);
    if let Some(path) = &args.raw {
        std::fs::write(path, raw_lines(&played)?).with_context(|| format!("writing {}", path.display()))?;
    }
    if let Some(path) = &args.save {
        std::fs::write(path, lines(args, &content, rules(&content)?, &played)?)
            .with_context(|| format!("writing {}", path.display()))?;
    }
    show(args, &content, &played, args.json)
}

fn show(args: &SimArgs, content: &BgContent, played: &Played, json: bool) -> anyhow::Result<()> {
    let report = report(args, content, played);
    if json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        print(&report);
    }
    if !report.faults.is_empty() {
        bail!("battlegrounds: {} faults", report.faults.len());
    }
    Ok(())
}

/// What `--raw` writes: each seat of each game on a line of its own.
fn raw_lines(played: &[Result<Game, String>]) -> anyhow::Result<String> {
    let mut lines = String::new();
    for seat in played.iter().flatten().flat_map(|game| &game.seats) {
        lines.push_str(&serde_json::to_string(seat)?);
        lines.push('\n');
    }
    Ok(lines)
}

/// `content` with `trial` merged onto it.
fn tried(content: &BgContent, trial: Value) -> anyhow::Result<BgContent> {
    let mut whole = serde_json::to_value(content)?;
    merge(&mut whole, trial);
    serde_json::from_value(whole).context("the trial leaves no valid content")
}

fn merge(into: &mut Value, from: Value) {
    let (Value::Object(own), Value::Object(new)) = (&mut *into, &from) else {
        *into = from;
        return;
    };
    for (key, value) in new {
        if value.is_null() {
            own.remove(key);
        } else {
            merge(own.entry(key).or_insert(Value::Null), value.clone());
        }
    }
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

/// The `--units/--heroes/--augments/--backrow/--spells` ids no lobby can hold: unknown to `content`,
/// which is the trial's when one is tried. Fails fast, naming the first. `command`: whose flags they are.
fn check_forcing(command: &str, content: &BgContent, args: &SimArgs) -> anyhow::Result<()> {
    let kinds: [(&str, &str, &[String]); 5] = [
        ("units", "unit", &args.units),
        ("heroes", "hero", &args.heroes),
        ("augments", "augment", &args.augments),
        ("backrow", "backrow card", &args.backrow),
        ("spells", "tavern spell", &args.spells),
    ];
    for (flag, kind, ids) in kinds {
        let known = |id: &String| match flag {
            "units" => content.units.contains_key(id),
            "heroes" => content.heroes.contains_key(id),
            "augments" => content.augments.contains_key(id),
            "backrow" => content.backrow.contains_key(id),
            _ => content.spells.contains_key(id),
        };
        if let Some(id) = ids.iter().find(|id| !known(id)) {
            bail!("battlegrounds {command}: --{flag} names no such {kind}: {id}");
        }
    }
    Ok(())
}

/// Whether `args` forces any Battlegrounds content into its lobbies.
fn has_forcing(args: &SimArgs) -> bool {
    !args.units.is_empty()
        || !args.heroes.is_empty()
        || !args.augments.is_empty()
        || !args.backrow.is_empty()
        || !args.spells.is_empty()
}

/// The step the forced picks take in the bots' stead: the first named hero among a hero-less seat's
/// offered heroes, else the first named augment among a living seat's offered augments. Deterministic
/// and stream-neutral: no draw, only picks among what the lobby offered.
fn forced_step(state: &BgState, args: &SimArgs) -> Option<BgStep> {
    if state.phase == BgPhase::Hero {
        state.seats.iter().enumerate().find_map(|(seat, own)| {
            if own.hero.is_some() {
                return None;
            }
            args.heroes
                .iter()
                .find(|id| own.hero_offer.contains(id))
                .map(|id| BgStep::Act {
                    seat,
                    action: BgAction::PickHero { id: id.clone() },
                })
        })
    } else if state.phase == BgPhase::Shop {
        state.seats.iter().enumerate().find_map(|(seat, own)| {
            if !own.alive() {
                return None;
            }
            let offer = own.offer.as_ref()?;
            args.augments
                .iter()
                .find(|id| offer.options.contains(id))
                .map(|id| BgStep::Act {
                    seat,
                    action: BgAction::PickAugment { id: id.clone() },
                })
        })
    } else {
        None
    }
}

/// The named units, tavern spells and backrow cards dealt into hands on even rounds, the way `--gift`
/// deals but deterministically: each living seat takes the first piece in flag order from its rotating
/// place that fits its tier with room in hand. Tokens never deal, as in `give`. No stream is read, so
/// the game, policy and `deal`/`gift` streams do not move. Called from `play` and from `fold_forced` at
/// the same points, so a forced lobby folds. Returns the dealt ids, a seat each.
fn maybe_force_deal(state: &mut BgState, content: &BgContent, args: &SimArgs) -> Vec<String> {
    if state.phase != BgPhase::Shop || state.round % GIFT_EVERY != 0 || !has_forcing(args) {
        return Vec::new();
    }
    let mut named: Vec<(i32, bool, &String, &String)> = Vec::new();
    for id in &args.units {
        if let Some(unit) = content.units.get(id) {
            named.push((unit.tier, !unit.token, &unit.id, &unit.name));
        }
    }
    for id in &args.spells {
        if let Some(spell) = content.spells.get(id) {
            named.push((spell.tier, !spell.token, &spell.id, &spell.name));
        }
    }
    for id in &args.backrow {
        if let Some(card) = content.backrow.get(id) {
            named.push((card.tier, true, &card.id, &card.name));
        }
    }
    if named.is_empty() {
        return Vec::new();
    }
    let from = state.round as usize / GIFT_EVERY as usize;
    state
        .seats
        .iter_mut()
        .enumerate()
        .filter_map(|(seat, own)| {
            if !own.alive() || own.hand.len() >= BG_HAND_MAX {
                return None;
            }
            let id = (0..named.len())
                .map(|offset| &named[(from + seat + offset) % named.len()])
                .find(|(tier, dealt, ..)| *dealt && *tier <= own.tier)
                .map(|(_, _, id, _)| *id)?;
            own.next_uid += 1;
            own.hand.push(BgCard {
                uid: own.next_uid,
                id: id.clone(),
                dormant: content.units.get(id).map_or(0, |unit| unit.dormant),
                ..BgCard::default()
            });
            Some(id.clone())
        })
        .collect()
}

/// A forced lobby's log replayed from its start, dealing the named pieces at the same points `play`
/// does, so its fold compares like an unforced one's.
fn fold_forced(file: &BgFile, content: &BgContent, args: &SimArgs) -> Result<BgState, String> {
    let mut state = bg_create(&file.setup, content)?;
    for (index, entry) in file.steps.iter().enumerate() {
        state = bg_step(&state, content, entry).map_err(|error| format!("step {index}: {error}"))?;
        if entry.step == BgStep::EndPhase {
            maybe_force_deal(&mut state, content, args);
        }
    }
    Ok(state)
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

/// `bg_bot_leaning_step`, the time each shop's seat takes to answer added to its own in `open`.
fn timed_step(state: &BgState, content: &BgContent, liking: i32, open: &mut [u64]) -> Option<BgStep> {
    if state.phase != BgPhase::Shop {
        return bg_bot_leaning_step(state, content, liking);
    }
    for (seat, own) in state.seats.iter().enumerate() {
        let Some(strength) = own.bot else { continue };
        let start = Instant::now();
        let action = bg_bot_leaning(state, content, seat, strength, liking);
        if let Some(action) = action {
            open[seat] += start.elapsed().as_nanos() as u64;
            return Some(BgStep::Act { seat, action });
        }
    }
    bg_bot_leaning_step(state, content, liking)
}

/// The step `--deal` takes in the bots' stead: the next hero or augment to pick, any of those offered. Every other
/// seat swaps each option first, for the most that a player may be shown (R9949001).
fn dealt_step(state: &BgState, seed: &str) -> Option<BgStep> {
    let mut rng = Rng::new(&format!("deal-{seed}-{}", state.steps), 0);
    state.seats.iter().enumerate().find_map(|(seat, own)| {
        let action = match (&own.offer, state.phase) {
            (_, BgPhase::Hero) if own.hero.is_none() => BgAction::PickHero {
                id: rng.pick(&own.hero_offer)?.clone(),
            },
            (Some(offer), BgPhase::Shop) if own.alive() => {
                let left = offer.swapped.iter().position(|swapped| !swapped);
                match left.filter(|_| seat % 2 == 1) {
                    Some(at) => BgAction::SwapAugment {
                        id: offer.options[at].clone(),
                    },
                    None => BgAction::PickAugment {
                        id: rng.pick(&offer.options)?.clone(),
                    },
                }
            }
            _ => return None,
        };
        Some(BgStep::Act { seat, action })
    })
}

/// A random card of `gift`'s kind and of its tavern tier or lower into each hand; the name of each, by seat.
fn give(state: &mut BgState, content: &BgContent, gift: Gift, seed: &str) -> Vec<Option<String>> {
    let mut rng = Rng::new(&format!("gift-{seed}-{}", state.steps), 0);
    let mut one = |own: &mut BgSeat| {
        if !own.alive() || own.hand.len() >= BG_HAND_MAX {
            return None;
        }
        let units = content
            .units
            .values()
            .map(|unit| (unit.tier, !unit.token, &unit.id, &unit.name));
        let spells = content
            .spells
            .values()
            .map(|spell| (spell.tier, !spell.token, &spell.id, &spell.name));
        let backrow = content
            .backrow
            .values()
            .map(|card| (card.tier, true, &card.id, &card.name));
        let kind: Vec<_> = match gift {
            Gift::Unit => units.collect(),
            Gift::Spell => spells.collect(),
            Gift::Backrow => backrow.collect(),
        };
        let fit: Vec<_> = kind
            .into_iter()
            .filter(|(tier, dealt, ..)| *dealt && *tier <= own.tier)
            .collect();
        let (.., id, name) = rng.pick(&fit)?;
        own.next_uid += 1;
        own.hand.push(BgCard {
            uid: own.next_uid,
            id: (*id).clone(),
            dormant: content.units.get(*id).map_or(0, |unit| unit.dormant),
            ..BgCard::default()
        });
        Some((*name).clone())
    };
    state.seats.iter_mut().map(&mut one).collect()
}

/// The Units of both rows.
fn fielded_of<'a>(content: &'a BgContent, own: &'a BgSeat) -> impl Iterator<Item = &'a BgCard> {
    let behind = own.backrow.iter().flatten();
    let behind = behind.filter(|card| content.units.contains_key(&card.id));
    own.board.iter().flatten().chain(behind)
}

/// What the round's fights and the warbands in them say of it.
fn note_round(state: &BgState, content: &BgContent, note: &mut RoundNote) {
    for fight in &state.fights {
        let result = &fight.result;
        note.fights += 1;
        note.ties += usize::from(fight.damage == 0);
        note.silent += usize::from(result.attacks == 0);
        let steps = result.attacks + result.others;
        note.steps = note.steps.max(steps);
        note.all_steps += steps;
        note.hurried += usize::from(step_seconds(steps) < STEP_SECONDS);
        note.damage += fight.damage;
        note.sizes.note(&fight.input, result.winner);
        let won = [
            (Winner::P1, fight.pair.a, PlayerId::P1),
            (Winner::P2, fight.pair.b, PlayerId::P2),
        ];
        for (_, seat, side) in won.into_iter().filter(|(winner, ..)| *winner == result.winner) {
            if state.seats[seat].tier >= BEHIND_FROM {
                note.won_late += 1;
                let units = &fight.input.side(side).units;
                note.won_behind += usize::from(units.iter().any(|unit| unit.backrow));
            }
        }
    }
    for own in state.seats.iter().filter(|own| own.alive()) {
        note.alive += 1;
        note.tiers += own.tier;
        for unit in fielded_of(content, own) {
            note.units += 1;
            note.stats += unit.attack + unit.health;
        }
    }
}

/// The attacks of a warband's Units and Health, printed and gained.
fn printed_stats(state: &BgState, content: &BgContent) -> i32 {
    let living = state.seats.iter().filter(|own| own.alive());
    let units = living.flat_map(|own| fielded_of(content, own));
    units
        .filter_map(|card| Some(content.units.get(&card.id)?.stats(card.radiant)))
        .map(|(attack, health)| attack + health)
        .sum()
}

fn play_all(args: &SimArgs, content: &BgContent) -> Played {
    let games = args.from..args.from + args.games;
    if args.time {
        return games.map(|index| play(args, content, index)).collect();
    }
    games
        .into_par_iter()
        .map(|index| play(args, content, index))
        .collect()
}

/// The steps of game `index` of `seed`, a quick 8-seat lobby, for `perf`.
pub(crate) fn perf_lobby_steps(content: &BgContent, seed: &str, index: u32) -> Result<usize, String> {
    let args = SimArgs {
        seats: BG_SEATS_MAX,
        seed: seed.to_string(),
        quick: true,
        ..SimArgs::default()
    };
    play(&args, content, index).map(|game| game.steps)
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
    let mut seats: Vec<Finish> = (0..args.seats).map(|_| Finish::default()).collect();
    let mut rounds: Vec<RoundNote> = Vec::new();
    let mut longest = 0;
    let mut weighed = Weighed::default();
    let mut tricks = Tricks::default();
    let mut springs = BTreeMap::new();
    let units_of = |card: &str| content.unit_of_def(card).map(|unit| unit.name.clone());
    let mut capped = Vec::new();
    let mut shops = Vec::new();
    let mut open = vec![0; args.seats];
    let mut forced: Vec<String> = Vec::new();
    let mut shown = BTreeSet::new();
    let mut bought = BTreeSet::new();
    note_shown(&mut shown, &[], &state);
    let liking = args.lean.unwrap_or(BG_BOT_TASTE_TRIBE);
    while let Some(step) = forced_step(&state, args)
        .or_else(|| args.deal.then(|| dealt_step(&state, &setup.seed)).flatten())
        .or_else(|| {
            if args.time {
                timed_step(&state, content, liking, &mut open)
            } else {
                bg_bot_leaning_step(&state, content, liking)
            }
        })
    {
        let before: Vec<u32> = state.seats.iter().map(|own| own.next_uid).collect();
        if let BgStep::Act { seat, action } = &step {
            count(&mut seats[*seat], content, &state, *seat, action);
            match action {
                BgAction::PickHero { id } if args.heroes.contains(id) => forced.push(id.clone()),
                BgAction::PickAugment { id } if args.augments.contains(id) => {
                    forced.push(id.clone());
                }
                _ => {}
            }
            if let Some(id) = bought_id(&state, *seat, action) {
                bought.insert(id);
            }
        }
        let entry = BgEntry {
            salt: steps.len().to_string(),
            step: step.clone(),
        };
        let after = bg_step(&state, content, &entry)
            .map_err(|error| named(format!("round {}, {step:?} refused: {error}", state.round)))?;
        if let Some(fault) = result_fault(&state, &after, &step) {
            return Err(named(fault));
        }
        state = after;
        note_shown(&mut shown, &before, &state);
        if let Some(fault) = offer_fault(&state, content) {
            return Err(named(fault));
        }
        if step == BgStep::EndPhase {
            shops.extend(open.iter_mut().map(std::mem::take).filter(|nanos| *nanos > 0));
            for fight in &state.fights {
                if let Some(error) = &fight.refused {
                    return Err(named(format!("round {}, a fight refused: {error}", state.round)));
                }
                longest = longest.max(fight.result.attacks);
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
            if state.phase == BgPhase::Combat {
                if let Some(fault) = damage_fault(&state, content) {
                    return Err(named(fault));
                }
                let mut note = RoundNote {
                    stats: printed_stats(&state, content),
                    ..RoundNote::default()
                };
                note_round(&state, content, &mut note);
                rounds.push(note);
                note_springs(&mut springs, content, &state);
                for (seat, own) in seats.iter_mut().zip(&state.seats) {
                    if own.alive() {
                        seat.warbands.push(stood(content, own, state.round));
                    }
                }
                if let Some(each) = args.weigh {
                    weigh(&mut weighed, content, &state, each);
                }
                if let Some(each) = args.trick {
                    try_tricks(&mut tricks, content, &state, each);
                }
            } else {
                let alive = state.seats.iter().filter(|own| own.alive()).count();
                if let Some(note) = rounds.last_mut() {
                    note.out = note.alive - alive;
                }
                for (seat, own) in seats.iter_mut().zip(&state.seats) {
                    seat.health.push(own.health + own.armor);
                }
                if let Some(gift) = args.gift
                    && state.phase == BgPhase::Shop
                    && state.round % GIFT_EVERY == 0
                {
                    let given = give(&mut state, content, gift, &setup.seed);
                    for ((seat, name), own) in seats.iter_mut().zip(given).zip(&state.seats) {
                        seat.gifts.extend(name.map(|name| (name, state.round, own.tier)));
                    }
                }
                forced.extend(maybe_force_deal(&mut state, content, args));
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
    // BG3 (R9249001): a game that played to the end holds every copy whole; a gift bypasses the pool.
    if let Some(error) = pool_error(args, content, &state, &setup.seed) {
        return Err(error);
    }
    let count = steps.len();
    let file = BgFile {
        setup: setup.clone(),
        steps,
    };
    // A gift is no step of the log. Quick mode skips the per-game fold except for the
    // invocation's first game, so one sampled lobby still proves its log folds back.
    // The flag below is the only proof the fold ran: `report()` reports the sample
    // only when its game carries it, so removing the sampling fails the sample tests.
    let folds = args.gift.is_none() && (!args.quick || index == args.from);
    if folds {
        let folded = if has_forcing(args) {
            fold_forced(&file, content, args)
        } else {
            bg_fold(&file, content)
        }
        .map_err(named)?;
        if folded != state {
            return Err(named("its log folds to another state".into()));
        }
    }
    for ((seat, own), dealt) in seats.iter_mut().zip(&state.seats).zip(&setup.seats) {
        finish(seat, content, own);
        (seat.game, seat.strength) = (index, dealt.bot.unwrap_or(0));
    }
    for (at, seat) in seats.iter_mut().enumerate() {
        seat.lean = Some(bg_bot_lean(&state, at));
    }
    for own in &state.seats {
        shown.extend(own.hero_offer.iter().cloned());
        shown.extend(own.seen_augments.iter().cloned());
    }
    Ok(Game {
        seats,
        rounds,
        longest,
        capped,
        steps: count,
        shops,
        weighed,
        tricks,
        springs,
        forced,
        shown,
        bought,
        folded: folds,
    })
}

/// What `after`'s shops show that was dealt this step: a card in a seat's shop whose uid is above
/// that seat's `next_uid` in `before`. A traded Unit keeps its old uid in the shop, so it is not
/// noted; neither is anything a gift, a find or an effect put there, which all keep the uids they
/// had. An empty `before` notes every card, for the lobby's first shops.
fn note_shown(shown: &mut BTreeSet<String>, before: &[u32], after: &BgState) {
    for (at, own) in after.seats.iter().enumerate() {
        let next = before.get(at).copied().unwrap_or(0);
        let cards = own
            .shop
            .units
            .iter()
            .chain(own.shop.spell.iter())
            .chain(own.shop.backrow.iter());
        for card in cards.filter(|card| card.uid > next) {
            shown.insert(card.id.clone());
        }
    }
}

/// What `action` buys, looked up in `state` before the step, in the shop's Units too. A gift in the
/// hand is no shop card, so it is never bought.
fn bought_id(state: &BgState, at: usize, action: &BgAction) -> Option<String> {
    let BgAction::Buy { uid } = action else {
        return None;
    };
    let own = state.seats.get(at)?;
    own.shop
        .units
        .iter()
        .chain(own.shop.spell.iter())
        .chain(own.shop.backrow.iter())
        .find(|card| card.uid == *uid)
        .map(|card| card.id.clone())
}

/// BG3 (R9249001): why the game that ended in `state` is not whole, named with its seed and round the
/// way `play`'s other faults are. `None` for gift games, whose cards enter hands without passing
/// through the pool, and for whole games.
fn pool_error(args: &SimArgs, content: &BgContent, state: &BgState, seed: &str) -> Option<String> {
    if args.gift.is_some() {
        return None;
    }
    bg_pool_fault(state, content)
        .map(|fault| format!("{seed}: round {}, pool not whole: {fault}", state.round))
}

/// BG10: what is wrong with a fight's damage in `state`: a tie that hurts or keeps parts, or a won
/// fight whose damage is not its parts' under the round's cap ([[R9261001]], [[R9264001]]). Only the
/// detail, starting `round …`; the callers name the game beside their other faults.
pub(crate) fn damage_fault(state: &BgState, content: &BgContent) -> Option<String> {
    state
        .fights
        .iter()
        .find_map(|fight| damage_fault_of(state, content, fight))
}

/// What is wrong with `fight`'s damage: a refused fight is already a fault on both waves, so only one
/// with `refused: None` is checked.
fn damage_fault_of(state: &BgState, content: &BgContent, fight: &BgFight) -> Option<String> {
    if fight.refused.is_some() {
        return None;
    }
    let head = |side: &str| {
        format!(
            "round {}, fight {} vs {} ({side}): ",
            state.round, fight.pair.a, fight.pair.b
        )
    };
    if fight.result.winner == Winner::Draw {
        if fight.damage != 0 {
            return Some(head("draw") + &format!("a tie deals {}, not 0", fight.damage));
        }
        if fight.parts.is_some() {
            return Some(head("draw") + "a tie keeps its parts");
        }
        return None;
    }
    let side = if fight.result.winner == Winner::P1 {
        "P1 wins"
    } else {
        "P2 wins"
    };
    let Some(parts) = fight.parts.as_ref() else {
        return Some(head(side) + "no parts for a won fight");
    };
    let sum = parts.tier + parts.survivors.iter().sum::<i32>();
    if fight.damage != parts.cap.unwrap_or(sum) {
        return Some(
            head(side)
                + &format!(
                    "damage {} is not its parts' {}",
                    fight.damage,
                    parts.cap.unwrap_or(sum)
                ),
        );
    }
    let won = match fight.result.winner {
        Winner::P1 => &fight.result.survivors.p1,
        _ => &fight.result.survivors.p2,
    };
    if parts.survivors != bg_survivor_tiers(content, won, parts.tier) {
        return Some(head(side) + "its parts' tiers are not its survivors'");
    }
    let round_cap = BG_DAMAGE_CAPS
        .iter()
        .find(|(last, _)| state.round <= *last)
        .map_or(BG_DAMAGE_CAP_LATE, |(_, cap)| *cap);
    // Who was alive as the fights were made: each living seat has one side of one fight, so a concede since,
    // which leaves `fights` as they were, does not lift the cap.
    let alive: usize = state
        .fights
        .iter()
        .map(|fight| 1 + usize::from(!fight.pair.ghost))
        .sum();
    let capped = (alive > BG_DAMAGE_UNCAPPED_ALIVE && sum > round_cap).then_some(round_cap);
    if parts.cap != capped {
        return Some(head(side) + &format!("its cap is {:?}, not {capped:?} with {alive} alive", parts.cap));
    }
    // A ghost's win copies no living seat's tier, so only a living winner's tier is compared.
    let winner = if fight.result.winner == Winner::P1 {
        fight.pair.a
    } else {
        fight.pair.b
    };
    let ghost_wins = fight.pair.ghost && fight.result.winner == Winner::P2;
    let held = state.seats.get(winner).map(|own| own.tier);
    if !ghost_wins && held != Some(parts.tier) {
        return Some(head(side) + &format!("its tier is {}, not {held:?}", parts.tier));
    }
    // A beaten ghost takes damage and leaves nothing: `left` is absent exactly with no loser.
    let loser = if fight.result.winner == Winner::P2 {
        Some(fight.pair.a)
    } else if fight.pair.ghost {
        None
    } else {
        Some(fight.pair.b)
    };
    match (loser, &parts.left) {
        (None, None) => None,
        (None, Some(_)) => Some(head(side) + "a beaten ghost is left with something said"),
        (Some(_), None) => Some(head(side) + "no saying what the loser is left with"),
        (Some(seat), Some(left)) => {
            let Some(own) = state.seats.get(seat) else {
                return Some(head(side) + &format!("its loser is no seat: {seat}"));
            };
            let blocked = own.armor.min(fight.damage);
            if left.armor != own.armor - blocked || left.health != own.health - (fight.damage - blocked) {
                return Some(head(side) + "its left is not the loser after its damage");
            }
            None
        }
    }
}

/// What is wrong with an augment offer open in `state`: an option of another tier than the round's, or a guard broken
/// on the first round of offers, when nothing has been seen (R9249008).
fn offer_fault(state: &BgState, content: &BgContent) -> Option<String> {
    let mut offers = state.seats.iter().filter_map(|own| own.offer.as_ref());
    offers.find_map(|BgOffer { options, .. }| {
        let what = if !bg_offer_of_tier(state, content, options) {
            "is not all of the round's tier"
        } else if state.round == BG_AUGMENT_ROUNDS[0] && !bg_offer_stands(content, options) {
            "breaks its guards"
        } else {
            return None;
        };
        Some(format!("round {}, an offer {what}: {options:?}", state.round))
    })
}

/// The first seat whose results after `step` are not those it held plus what the step owes (§18.9, R9249006).
/// Only a combat's end owes any, read from the fights and places of `before`.
fn result_fault(before: &BgState, after: &BgState, step: &BgStep) -> Option<String> {
    let mut owed = vec![Vec::new(); before.seats.len()];
    if *step == BgStep::EndPhase && before.phase == BgPhase::Combat {
        for fight in &before.fights {
            let BgPair { a, b, ghost } = fight.pair;
            for (side, seat, foe) in [(0, a, b), (1, b, a)] {
                // A ghost records nothing, nor does a seat that conceded during the combat.
                if (side == 1 && ghost) || !before.seats[seat].alive() {
                    continue;
                }
                let outcome = match (fight.result.winner, side) {
                    (Winner::Draw, _) => BgOutcome::Tied,
                    (Winner::P1, 0) | (Winner::P2, 1) => BgOutcome::Won,
                    _ => BgOutcome::Lost,
                };
                owed[seat].push(BgResult {
                    round: before.round,
                    foe: BgFoe { seat: foe, ghost },
                    outcome,
                    damage: fight.damage,
                });
            }
        }
    }
    let seats = before.seats.iter().zip(&after.seats).zip(owed);
    seats.enumerate().find_map(|(seat, ((was, own), owed))| {
        let fresh = own.results.strip_prefix(was.results.as_slice());
        if fresh == Some(owed.as_slice()) {
            return None;
        }
        let what = match fresh {
            Some(fresh) => format!("recorded {fresh:?}"),
            None => "rewrote its earlier results".to_string(),
        };
        Some(format!(
            "round {}, seat {seat} {what}, owed {owed:?}",
            before.round
        ))
    })
}

/// What `action`, about to be taken in `state`, adds to its seat's counts.
fn count(seat: &mut Finish, content: &BgContent, state: &BgState, at: usize, action: &BgAction) {
    let own = &state.seats[at];
    match action {
        BgAction::PickAugment { id } => seat.augments.push((offer_name(content, id), state.round)),
        BgAction::SwapAugment { .. } => seat.swaps += 1,
        BgAction::Buy { uid } => {
            let mut shown = own.shop.spell.iter().chain(&own.shop.backrow);
            let Some(card) = shown.find(|card| card.uid == *uid) else {
                return;
            };
            match content.backrow.get(&card.id).map(|entry| entry.kind) {
                Some(BgBackrowKind::Trap) => seat.traps_bought += 1,
                Some(BgBackrowKind::FieldTrap | BgBackrowKind::FieldSpell) => seat.fields_bought += 1,
                None => seat.spells_bought += 1,
            }
        }
        _ => {}
    }
}

fn finish(seat: &mut Finish, content: &BgContent, own: &BgSeat) {
    seat.place = own.place.unwrap_or(0);
    seat.tier = own.tier;
    seat.round = own.results.last().map_or(0, |result| result.round);
    let hero = own.hero.as_ref();
    seat.hero = hero.map(|id| offer_name(content, id)).unwrap_or_default();
    let offered = own.hero_offer.iter().chain(&own.seen_augments);
    seat.offered = offered.map(|id| offer_name(content, id)).collect();
    let mut shown = own.seen_augments.iter().filter_map(|id| content.augments.get(id));
    seat.tribal = shown.any(|augment| augment.category == BgAugmentCategory::Tribe);
    for fielded in own.fielded.iter().flat_map(|fielded| &fielded.warband.units) {
        let Some(unit) = content.unit_of_def(&fielded.card) else {
            continue;
        };
        for tribe in BgTribe::expand(&unit.tribes) {
            *seat.tribes.entry(tribe).or_default() += 1;
        }
        let gained = fielded.buffs.map_or(0, |buffs| buffs.attack + buffs.health);
        seat.units.push((unit.name.clone(), fielded.radiant, gained));
        seat.behind += usize::from(fielded.backrow);
    }
    let named = |def: &str| {
        content
            .backrow
            .values()
            .find(|card| card.def == def)
            .map(|card| card.name.clone())
    };
    let backrow = own.fielded.iter().flat_map(|fielded| &fielded.warband.backrow);
    seat.backrow = backrow.filter_map(|card| named(&card.card)).collect();
}

/// What a living seat fights the round with.
fn stood(content: &BgContent, own: &BgSeat, round: i32) -> Stood {
    let mut seat = Finish::default();
    finish(&mut seat, content, own);
    Stood {
        round,
        tier: own.tier,
        units: seat.units.into_iter().map(|(name, ..)| name).collect(),
        backrow: seat.backrow,
        tribes: seat.tribes,
    }
}

/// What the tables call a hero or an augment.
fn offer_name(content: &BgContent, id: &str) -> String {
    match (content.heroes.get(id), content.augments.get(id)) {
        (Some(hero), _) => hero.name.clone(),
        (_, Some(augment)) => format!("{} ({:?})", augment.name, augment.tier),
        _ => id.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::comps::{Gap, Together};
    use super::saved::{join, parse};
    use super::tables::{Coverage, CoverageKind, Report, Row, coverage_lines};
    use super::targets::{DAILY, LEAN, SEATS_MIN, TARGETS, Targets, missed_dealt, missed_own};
    use super::*;
    use crate::fuzz::COVERAGE_SHOWN;
    use jackioh_engine::wire::PerPlayer;
    use jackioh_run::battlegrounds::combat::{CombatInput, CombatResult, Survivor};
    use jackioh_run::battlegrounds::{BG_TRIBES, BgAugmentTier, BgDamageParts, BgHeroLeft, BgPair, BgTribe};
    use jackioh_run::config::{BG_AUGMENT_OPTIONS, BG_HERO_OPTIONS};

    fn told(args: &SimArgs, content: &BgContent) -> Report {
        report(args, content, &play_all(args, content))
    }

    fn args(seats: usize) -> SimArgs {
        SimArgs {
            games: 2,
            seats,
            seed: "tools-test".into(),
            ..SimArgs::default()
        }
    }

    #[test]
    fn r9946000_an_all_unit_counts_toward_each_tribe_of_the_table() {
        let content = bg_content();
        let totem = &content.units["bg-tatches-the-totem"].def;
        let units = serde_json::json!([{ "card": totem, "lane": 1 }]);
        let own: BgSeat =
            serde_json::from_value(serde_json::json!({ "fielded": { "warband": { "units": units } } }))
                .expect("a seat");
        let mut seat = Finish::default();
        finish(&mut seat, &content, &own);
        assert_eq!(seat.tribes, BG_TRIBES.map(|tribe| (tribe, 1)).into());
    }

    #[test]
    fn a_sim_plays_its_games_to_the_end_and_counts_every_seat() {
        jackioh_cards::register_all();
        let content = bg_content();
        for seats in [2, 8] {
            let report = told(&args(seats), &content);
            assert_eq!(report.faults, Vec::<String>::new());
            assert_eq!(report.games, 2);
            let counted: u32 = report.heroes.iter().map(|row| row.seats).sum();
            assert_eq!(counted as usize, 2 * seats);
            assert!(report.fights > 0 && report.longest_fight > 0);
        }
    }

    #[test]
    fn a_planted_pool_fault_fails_the_game_with_its_seed_and_its_round() {
        jackioh_cards::register_all();
        let content = bg_content();
        let args = SimArgs {
            games: 1,
            seats: 2,
            seed: "pool-fault".into(),
            ..SimArgs::default()
        };
        let setup = BgSetup {
            seed: format!("{}-0", args.seed),
            seats: (0..args.seats)
                .map(|seat| BgSeatSetup {
                    name: format!("Seat {}", seat + 1),
                    bot: Some(1),
                    ..BgSeatSetup::default()
                })
                .collect(),
            ..BgSetup::default()
        };
        let mut state = bg_create(&setup, &content).expect("a lobby");
        // A dealt copy the pool never lost: one more copy accounted for than the pool holds.
        let id = state.pool.keys().next().cloned().expect("a pooled Unit");
        *state.pool.get_mut(&id).expect("the pool") += 1;
        let error = pool_error(&args, &content, &state, &setup.seed).expect("the planted fault");
        assert!(error.contains(&setup.seed), "{error}");
        assert!(error.contains(&format!("round {}", state.round)), "{error}");
        assert!(error.contains(&id), "{error}");
        // A gift game skips the check: its cards enter hands without passing through the pool.
        let gifted = SimArgs {
            gift: Some(Gift::Backrow),
            ..args
        };
        assert_eq!(pool_error(&gifted, &content, &state, &setup.seed), None);
    }

    #[test]
    fn a_checked_sim_passes_on_dealt_leaned_weighed_and_quick_games() {
        jackioh_cards::register_all();
        let content = bg_content();
        let base = SimArgs {
            games: 2,
            seats: 2,
            seed: "pool-checked".into(),
            ..SimArgs::default()
        };
        for args in [
            SimArgs {
                deal: true,
                ..base.clone()
            },
            SimArgs {
                lean: Some(80),
                ..base.clone()
            },
            SimArgs {
                weigh: Some(20),
                ..base.clone()
            },
            SimArgs {
                quick: true,
                ..base.clone()
            },
        ] {
            let faults: Vec<String> = play_all(&args, &content)
                .into_iter()
                .filter_map(Result::err)
                .collect();
            assert_eq!(faults, Vec::<String>::new());
        }
    }

    #[test]
    fn r9947000_a_sim_reports_how_often_each_field_trap_springs() {
        jackioh_cards::register_all();
        let content = bg_content();
        let given = SimArgs {
            games: 4,
            gift: Some(Gift::Backrow),
            ..args(8)
        };
        let report = told(&given, &content);
        assert!(!report.field_traps.is_empty());
        for row in &report.field_traps {
            let named = content.backrow.values().find(|card| card.name == row.name);
            assert!(named.is_some_and(|card| card.kind == BgBackrowKind::FieldTrap && card.tier == row.tier));
            assert!(row.sprang > 0 && row.sprang <= row.combats, "{}", row.name);
            assert_eq!(row.share, f64::from(row.sprang) / f64::from(row.combats));
        }
    }

    #[test]
    fn a_sim_counts_what_was_offered_and_picked() {
        jackioh_cards::register_all();
        let content = bg_content();
        let report = told(&args(8), &content);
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

    fn quick(seats: usize, games: u32) -> SimArgs {
        SimArgs {
            games,
            quick: true,
            ..args(seats)
        }
    }

    #[test]
    fn a_unit_no_shop_offers_is_named() {
        jackioh_cards::register_all();
        let content = bg_content();
        let id = content
            .units
            .iter()
            .find(|(_, unit)| !unit.token)
            .map(|(id, _)| id.clone())
            .expect("a unit");
        let trial: Value = serde_json::from_str(&format!("{{\"units\": {{\"{id}\": {{\"token\": true}}}}}}"))
            .expect("a trial");
        let without = tried(&content, trial).expect("valid content");
        let played = play_all(&quick(8, 2), &without);
        let report = report(&quick(8, 2), &content, &played);
        assert_eq!(report.faults, Vec::<String>::new());
        let coverage = report.coverage.as_ref().expect("coverage");
        assert!(
            coverage.units.never_offered.contains(&id),
            "{id} is never offered"
        );
        assert!(
            !coverage
                .units
                .never_bought
                .as_ref()
                .expect("bought kinds name some")
                .contains(&id),
            "{id} is named once, not twice"
        );
        let json = serde_json::to_value(&report).expect("a report serializes");
        let never: Vec<String> = serde_json::from_value(json["coverage"]["units"]["neverOffered"].clone())
            .expect("never offered lists");
        assert!(never.contains(&id), "{id} is in --json");
        assert!(
            coverage_lines(&report.coverage)
                .iter()
                .any(|line| line.contains(&id)),
            "{id} is in the text"
        );
    }

    #[test]
    fn a_backrow_card_and_a_spell_past_the_last_tier_are_never_offered() {
        jackioh_cards::register_all();
        let content = bg_content();
        let backrow = content.backrow.keys().next().cloned().expect("a backrow card");
        let spell = content
            .spells
            .iter()
            .find(|(_, spell)| !spell.token)
            .map(|(id, _)| id.clone())
            .expect("a spell");
        let trial: Value = serde_json::from_str(&format!(
            "{{\"backrow\": {{\"{backrow}\": {{\"tier\": 7}}}}, \
             \"spells\": {{\"{spell}\": {{\"tier\": 7}}}}}}"
        ))
        .expect("a trial");
        let changed = tried(&content, trial).expect("valid content");
        let played = play_all(&quick(8, 2), &changed);
        let report = report(&quick(8, 2), &content, &played);
        assert_eq!(report.faults, Vec::<String>::new());
        let coverage = report.coverage.as_ref().expect("coverage");
        assert!(
            coverage.backrow.never_offered.contains(&backrow),
            "{backrow} is never offered"
        );
        assert!(
            coverage.spells.never_offered.contains(&spell),
            "{spell} is never offered"
        );
    }

    #[test]
    fn a_traded_or_given_unit_is_not_an_offer() {
        use jackioh_run::battlegrounds::{BgCard, BgSeat, BgShop, BgState};
        use std::collections::BTreeSet;
        let seat = |next_uid: u32, units: Vec<BgCard>| BgSeat {
            next_uid,
            shop: BgShop {
                units,
                ..BgShop::default()
            },
            ..BgSeat::default()
        };
        let old = BgCard {
            uid: 5,
            id: "bg-old".into(),
            ..BgCard::default()
        };
        let new = BgCard {
            uid: 7,
            id: "bg-new".into(),
            ..BgCard::default()
        };
        let after = BgState {
            seats: vec![seat(7, vec![old.clone(), new.clone()])],
            ..BgState::default()
        };
        let mut shown = BTreeSet::new();
        note_shown(&mut shown, &[6], &after);
        assert_eq!(shown, BTreeSet::from(["bg-new".to_string()]));
        let mut all = BTreeSet::new();
        note_shown(&mut all, &[], &after);
        assert_eq!(all, BTreeSet::from(["bg-old".to_string(), "bg-new".to_string()]));
        assert_eq!(
            bought_id(&after, 0, &BgAction::Buy { uid: 7 }),
            Some("bg-new".to_string())
        );
        assert_eq!(bought_id(&after, 0, &BgAction::Buy { uid: 999 }), None);
        assert_eq!(
            bought_id(&after, 0, &BgAction::PickAugment { id: "bg-new".into() }),
            None
        );
    }

    #[test]
    fn coverage_counts_add_up() {
        jackioh_cards::register_all();
        let content = bg_content();
        let report = told(&quick(8, 2), &content);
        assert_eq!(report.faults, Vec::<String>::new());
        let coverage = report.coverage.as_ref().expect("coverage");
        let pools = [
            (
                &coverage.units,
                content.units.values().filter(|unit| !unit.token).count(),
            ),
            (&coverage.heroes, content.heroes.len()),
            (&coverage.augments, content.augments.len()),
            (&coverage.backrow, content.backrow.len()),
            (
                &coverage.spells,
                content.spells.values().filter(|spell| !spell.token).count(),
            ),
        ];
        for (kind, pool) in &pools {
            assert_eq!(kind.pool, *pool);
            assert_eq!(kind.offered + kind.never_offered.len(), kind.pool);
            for bought in kind.never_bought.iter().flatten() {
                assert!(!kind.never_offered.contains(bought), "{bought} was offered");
            }
        }
        assert!(
            coverage.heroes.never_bought.is_none() && coverage.augments.never_bought.is_none(),
            "picked kinds are never bought"
        );
        for id in &coverage.units.never_offered {
            assert!(!content.units[id].token, "{id} is no token");
        }
        for id in coverage
            .units
            .never_bought
            .iter()
            .flatten()
            .chain(coverage.backrow.never_bought.iter().flatten())
            .chain(coverage.spells.never_bought.iter().flatten())
        {
            let token = content
                .units
                .get(id)
                .map(|unit| unit.token)
                .or_else(|| content.spells.get(id).map(|spell| spell.token));
            assert!(!token.unwrap_or(false), "{id} is no token");
        }
    }

    #[test]
    fn coverage_lines_cap_their_ids() {
        let long: Vec<String> = (0..COVERAGE_SHOWN + 2)
            .map(|n| format!("bg-test-{n:03}"))
            .collect();
        let kind = |never_offered: Vec<String>| CoverageKind {
            pool: never_offered.len(),
            offered: 0,
            never_offered,
            never_bought: Some(Vec::new()),
        };
        let coverage = Some(Coverage {
            units: kind(long.clone()),
            heroes: kind(Vec::new()),
            augments: CoverageKind {
                pool: 0,
                offered: 0,
                never_offered: Vec::new(),
                never_bought: None,
            },
            backrow: kind(Vec::new()),
            spells: kind(Vec::new()),
        });
        let lines = coverage_lines(&coverage);
        let units = lines
            .iter()
            .find(|line| line.contains("Units never offered"))
            .expect("a units line");
        assert!(
            units.ends_with(&format!("(+{} more)", long.len() - COVERAGE_SHOWN)),
            "{units}"
        );
        assert!(
            units.contains(&long[0]) && !units.contains(&long[COVERAGE_SHOWN]),
            "{units}"
        );
        assert!(
            lines.iter().any(|line| line.ends_with("never offered: none")),
            "an empty list says none"
        );
        assert_eq!(coverage_lines(&None), Vec::<String>::new());
        let json = serde_json::to_value(&coverage).expect("coverage serializes");
        assert_eq!(
            json["units"]["neverOffered"].as_array().expect("a list").len(),
            long.len(),
            "the JSON list is whole"
        );
    }

    #[test]
    fn games_saved_before_coverage_report_none() {
        jackioh_cards::register_all();
        let content = bg_content();
        let text = lines(
            &quick(8, 2),
            &content,
            String::new(),
            &play_all(&quick(8, 2), &content),
        )
        .expect("they serialize");
        let stripped: String = text
            .lines()
            .map(|line| {
                let mut value: Value = serde_json::from_str(line).expect("JSON");
                if let Some(game) = value.get_mut("Ok").and_then(Value::as_object_mut) {
                    game.remove("shown");
                    game.remove("bought");
                }
                serde_json::to_string(&value).expect("a line")
            })
            .collect::<Vec<_>>()
            .join("\n")
            + "\n";
        let saved = parse("stripped", stripped.as_bytes()).expect("they still parse");
        let (played_as, on, played) = join(vec![saved]).expect("they add");
        let report = report(&played_as, &on, &played);
        assert!(report.coverage.is_none());
    }

    #[test]
    fn an_offer_of_another_tier_is_a_fault() {
        jackioh_cards::register_all();
        let content = bg_content();
        let [first, next, _] = BG_AUGMENT_ROUNDS;
        let mut state = BgState {
            round: next,
            augment_tiers: [BgAugmentTier::Gold; 3],
            seats: vec![BgSeat::default(); 2],
            ..BgState::default()
        };
        assert_eq!(offer_fault(&state, &content), None);
        let of = |tier, category| {
            let mut augments = content.augments.values();
            augments
                .find(|augment| augment.tier == tier && augment.category == category)
                .map(|augment| augment.id.clone())
                .expect("one of them")
        };
        let [economy, streak, silver] = [
            of(BgAugmentTier::Gold, BgAugmentCategory::Economy),
            of(BgAugmentTier::Gold, BgAugmentCategory::Streak),
            of(BgAugmentTier::Silver, BgAugmentCategory::Shop),
        ];
        let mut offer = |round, options: [&String; 2]| {
            state.round = round;
            state.seats[1].offer = Some(BgOffer {
                options: options.map(Clone::clone).to_vec(),
                swapped: vec![false; 2],
            });
            offer_fault(&state, &content)
        };
        assert_eq!(offer(next, [&economy, &streak]), None, "a guard may give way");
        let fault = offer(first, [&economy, &streak]).expect("the first offer keeps both");
        assert!(fault.starts_with(&format!("round {first}, ")), "{fault}");
        let fault = offer(next, [&economy, &silver]).expect("a silver option");
        assert!(fault.starts_with(&format!("round {next}, ")), "{fault}");
    }

    /// A lobby mid-combat on round 1 whose first fight seat 0 wins whole: its two strongest Units
    /// standing, capped, the loser's Armor taking some of it. Damage and every part of it agree. The other
    /// seats tie in pairs, an odd one against a ghost.
    fn damage_lobby(content: &BgContent, seats: usize, seed: &str) -> BgState {
        let mut stood: Vec<(String, i32)> = content
            .units
            .values()
            .filter(|unit| !unit.token)
            .map(|unit| (unit.def.clone(), unit.tier))
            .collect();
        stood.sort_by_key(|(_, tier)| -*tier);
        let (defs, tiers): (Vec<String>, Vec<i32>) = stood.into_iter().take(2).unzip();
        assert_eq!(defs.len(), 2);
        let tier = 2;
        let round = 1;
        let sum = tier + tiers.iter().sum::<i32>();
        let round_cap = BG_DAMAGE_CAPS
            .iter()
            .find(|(last, _)| round <= *last)
            .map_or(BG_DAMAGE_CAP_LATE, |(_, cap)| *cap);
        assert!(sum > round_cap, "the probe is capped");
        let damage = round_cap;
        let blocked = 2.min(damage);
        let survivors: Vec<Survivor> = defs
            .iter()
            .map(|def| Survivor {
                card: def.clone(),
                lane: 1,
                radiant: false,
                attack: 0,
                health: 1,
                max_health: 1,
                from: None,
            })
            .collect();
        let fight = BgFight {
            pair: BgPair {
                a: 0,
                b: 1,
                ghost: false,
            },
            input: CombatInput::default(),
            result: CombatResult {
                winner: Winner::P1,
                end: CombatEnd::Wiped,
                first: PlayerId::P1,
                attacks: 1,
                others: 0,
                survivors: PerPlayer::new(survivors, Vec::new()),
                hash: String::new(),
            },
            damage,
            parts: Some(BgDamageParts {
                tier,
                survivors: tiers,
                cap: Some(round_cap),
                left: Some(BgHeroLeft {
                    armor: 2 - blocked,
                    health: 30 - (damage - blocked),
                }),
            }),
            fell: Default::default(),
            attacked: Default::default(),
            deaths: [0, 0],
            gains: Default::default(),
            refused: None,
        };
        let mut fights = vec![fight];
        for a in (2..seats).step_by(2) {
            let ghost = a + 1 == seats;
            let mut tie = fights[0].clone();
            tie.pair = BgPair {
                a,
                b: if ghost { 0 } else { a + 1 },
                ghost,
            };
            tie.result.winner = Winner::Draw;
            tie.result.survivors = PerPlayer::new(Vec::new(), Vec::new());
            tie.damage = 0;
            tie.parts = None;
            fights.push(tie);
        }
        let mut lobby = BgState {
            seed: seed.into(),
            round,
            phase: BgPhase::Combat,
            seats: vec![BgSeat::default(); seats],
            fights,
            ..BgState::default()
        };
        lobby.seats[0].tier = tier;
        lobby.seats[1].armor = 2;
        lobby.seats[1].health = 30;
        lobby
    }

    /// The cards' content and `damage_lobby` on it, which holds until a probe breaks one thing.
    fn damage_probe(seats: usize, seed: &str) -> (BgState, BgContent) {
        jackioh_cards::register_all();
        let content = bg_content();
        let state = damage_lobby(&content, seats, seed);
        assert_eq!(damage_fault(&state, &content), None, "{seed} holds unbroken");
        (state, content)
    }

    /// Seat 0's win charged without a cap, its damage and what it leaves agreeing.
    fn uncap(state: &mut BgState) {
        let (armor, health) = (state.seats[1].armor, state.seats[1].health);
        let fight = &mut state.fights[0];
        let parts = fight.parts.as_mut().expect("parts");
        let sum = parts.tier + parts.survivors.iter().sum::<i32>();
        let blocked = armor.min(sum);
        parts.cap = None;
        parts.left = Some(BgHeroLeft {
            armor: armor - blocked,
            health: health - (sum - blocked),
        });
        fight.damage = sum;
    }

    /// Holds that `state` faults for `why`, naming the seed as the sim does, the round and the side.
    fn assert_damage_fault(state: &BgState, content: &BgContent, why: &str) {
        let fault = damage_fault(state, content).expect("a broken fight faults");
        let told = format!("{}: {fault}", state.seed);
        let head = format!("{}: round 1, fight 0 vs 1 (P1 wins): ", state.seed);
        assert!(told.starts_with(&head), "{told}");
        assert!(told.contains(why), "{told}");
    }

    #[test]
    fn a_mutated_survivor_tier_faults_naming_seed_and_round() {
        let (mut state, content) = damage_probe(6, "damage-tier");
        state.fights[0].parts.as_mut().expect("parts").survivors[0] += 1;
        assert_damage_fault(&state, &content, "its parts' tiers are not its survivors'");
    }

    #[test]
    fn a_mutated_cap_faults_naming_seed_and_round() {
        let (mut state, content) = damage_probe(6, "damage-cap");
        uncap(&mut state);
        assert_damage_fault(&state, &content, "its cap is None, not Some(5) with 6 alive");
    }

    #[test]
    fn a_mutated_damage_faults_naming_seed_and_round() {
        let (mut state, content) = damage_probe(6, "damage-total");
        state.fights[0].damage += 1;
        assert_damage_fault(&state, &content, "damage 6 is not its parts' 5");
    }

    #[test]
    fn a_mutated_tavern_tier_faults() {
        let (mut state, content) = damage_probe(6, "damage-tavern");
        state.seats[0].tier += 1;
        assert_damage_fault(&state, &content, "its tier is 2, not Some(3)");
    }

    #[test]
    fn a_mutated_left_faults() {
        let (mut state, content) = damage_probe(6, "damage-left");
        let left = state.fights[0].parts.as_mut().expect("parts").left.as_mut();
        left.expect("a loser").health += 1;
        assert_damage_fault(&state, &content, "its left is not the loser after its damage");
    }

    #[test]
    fn a_beaten_ghost_left_with_something_faults() {
        let (mut state, content) = damage_probe(6, "damage-ghost-left");
        state.fights[0].pair.ghost = true;
        assert_damage_fault(&state, &content, "a beaten ghost is left with something");
    }

    #[test]
    fn a_cap_with_four_alive_faults() {
        jackioh_cards::register_all();
        let content = bg_content();
        let state = damage_lobby(&content, BG_DAMAGE_UNCAPPED_ALIVE, "damage-four");
        assert_damage_fault(&state, &content, "its cap is Some(5), not None with 4 alive");
    }

    #[test]
    fn a_concede_during_combat_from_five_alive_keeps_the_cap() {
        let (state, content) = damage_probe(BG_DAMAGE_UNCAPPED_ALIVE + 1, "damage-concede");
        let concede = BgStep::Act {
            seat: 4,
            action: BgAction::Concede,
        };
        let mut state = applied(&state, &content, 0, concede);
        let alive = state.seats.iter().filter(|own| own.alive()).count();
        assert_eq!(alive, BG_DAMAGE_UNCAPPED_ALIVE);
        assert_eq!(damage_fault(&state, &content), None);
        uncap(&mut state);
        assert_damage_fault(&state, &content, "its cap is None, not Some(5) with 5 alive");
    }

    #[test]
    fn a_tie_a_ghost_loss_and_an_uncapped_lobby_pass() {
        jackioh_cards::register_all();
        let content = bg_content();
        let mut state = damage_lobby(&content, 6, "damage-pass");
        assert_eq!(damage_fault(&state, &content), None);
        state.fights[0].result.winner = Winner::Draw;
        state.fights[0].result.survivors = PerPlayer::new(Vec::new(), Vec::new());
        state.fights[0].damage = 0;
        state.fights[0].parts = None;
        assert_eq!(damage_fault(&state, &content), None, "a tie hurts nobody");
        let mut state = damage_lobby(&content, 6, "damage-ghost");
        state.fights[0].pair.ghost = true;
        state.fights[0].parts.as_mut().expect("parts").left = None;
        assert_eq!(
            damage_fault(&state, &content),
            None,
            "a beaten ghost leaves nothing"
        );
        let mut state = damage_lobby(&content, 4, "damage-uncapped");
        uncap(&mut state);
        assert_eq!(damage_fault(&state, &content), None, "four alive lifts the cap");
        let mut state = damage_lobby(&content, 6, "damage-refused");
        state.fights[0].refused = Some("boom".into());
        state.fights[0].damage = 999;
        state.fights[0].parts = None;
        assert_eq!(damage_fault(&state, &content), None, "a refusal is its own fault");
    }

    /// Walks a lobby of strength 1 to 5 bots to its end, handing `visit` each step with the states around it.
    fn walk(seats: usize, seed: &str, mut visit: impl FnMut(&BgState, &BgState, &BgStep)) {
        jackioh_cards::register_all();
        let content = bg_content();
        let setup = BgSetup {
            seed: seed.into(),
            seats: (0..seats)
                .map(|seat| BgSeatSetup {
                    name: format!("Seat {}", seat + 1),
                    bot: Some(seat % BG_BOT_NOISE.len() + 1),
                    ..BgSeatSetup::default()
                })
                .collect(),
            ..BgSetup::default()
        };
        let mut state = bg_create(&setup, &content).expect("a lobby");
        for at in 0..STEPS_MAX {
            let Some(step) = bg_bot_leaning_step(&state, &content, BG_BOT_TASTE_TRIBE) else {
                return;
            };
            let after = applied(&state, &content, at, step.clone());
            visit(&state, &after, &step);
            state = after;
        }
        panic!("{seed} never ended");
    }

    fn applied(state: &BgState, content: &BgContent, at: usize, step: BgStep) -> BgState {
        let entry = BgEntry {
            salt: at.to_string(),
            step,
        };
        bg_step(state, content, &entry).expect("a legal step")
    }

    /// The first combat's end of a seven-seat lobby with a decided fight: the states around it.
    fn decided_end() -> (BgState, BgState) {
        let mut found = None;
        walk(7, "result-probe", |before, after, step| {
            let decided = before
                .fights
                .iter()
                .any(|fight| fight.result.winner != Winner::Draw);
            if found.is_none() && *step == BgStep::EndPhase && before.phase == BgPhase::Combat && decided {
                found = Some((before.clone(), after.clone()));
            }
        });
        found.expect("a decided fight")
    }

    #[test]
    fn every_fresh_result_matches_its_fight() {
        let (mut ghosts, mut ties, mut capped) = (0, 0, 0);
        for game in 0..3 {
            walk(7, &format!("results-{game}"), |before, after, step| {
                assert_eq!(result_fault(before, after, step), None);
                if *step == BgStep::EndPhase && before.phase == BgPhase::Combat {
                    for fight in &before.fights {
                        ghosts += usize::from(fight.pair.ghost);
                        ties += usize::from(fight.result.winner == Winner::Draw);
                        capped += usize::from(fight.parts.as_ref().is_some_and(|parts| parts.cap.is_some()));
                    }
                }
            });
        }
        assert!(
            ghosts > 0 && ties > 0 && capped > 0,
            "{ghosts} ghosts, {ties} ties, {capped} capped"
        );
    }

    /// A wrong thing done to a seat's results.
    type Plant<'a> = &'a dyn Fn(&mut Vec<BgResult>);

    #[test]
    fn a_result_that_is_not_its_fights_is_a_fault() {
        let (before, after) = decided_end();
        let step = BgStep::EndPhase;
        assert_eq!(result_fault(&before, &after, &step), None);
        let fight = before
            .fights
            .iter()
            .find(|fight| fight.result.winner != Winner::Draw);
        let seat = fight.expect("a decided fight").pair.a;
        let seats = before.seats.len();
        let plants: [(&str, Plant); 7] = [
            ("a flipped outcome", &|results| {
                let line = results.last_mut().expect("a line");
                line.outcome = match line.outcome {
                    BgOutcome::Won => BgOutcome::Lost,
                    _ => BgOutcome::Won,
                };
            }),
            ("a wrong foe", &|results| {
                let line = results.last_mut().expect("a line");
                line.foe.seat = (line.foe.seat + 1) % seats;
            }),
            ("a flipped ghost flag", &|results| {
                let line = results.last_mut().expect("a line");
                line.foe.ghost = !line.foe.ghost;
            }),
            ("another damage", &|results| {
                results.last_mut().expect("a line").damage += 1
            }),
            ("a stale round", &|results| {
                results.last_mut().expect("a line").round -= 1
            }),
            ("a missing line", &|results| {
                results.pop();
            }),
            ("a doubled line", &|results| {
                results.extend(results.last().copied());
            }),
        ];
        let named = format!("round {}, seat {seat} ", before.round);
        for (what, plant) in plants {
            let mut wrong = after.clone();
            plant(&mut wrong.seats[seat].results);
            let fault = result_fault(&before, &wrong, &step).expect(what);
            assert!(fault.starts_with(&named), "{what}: {fault}");
        }
        // A step that ends no combat owes no line.
        let mut wrong = before.clone();
        wrong.seats[seat].results.push(BgResult::default());
        let concede = BgStep::Act {
            seat,
            action: BgAction::Concede,
        };
        let fault = result_fault(&before, &wrong, &concede).expect("a line out of turn");
        assert!(fault.starts_with(&named), "{fault}");
    }

    #[test]
    fn a_seat_that_conceded_in_the_combat_is_owed_no_result() {
        let (before, _) = decided_end();
        let content = bg_content();
        let pair = before
            .fights
            .iter()
            .map(|fight| fight.pair)
            .find(|pair| !pair.ghost);
        let BgPair { a, b, .. } = pair.expect("a pair of two living seats");
        let concede = BgStep::Act {
            seat: a,
            action: BgAction::Concede,
        };
        let conceded = applied(&before, &content, 0, concede.clone());
        assert_eq!(result_fault(&before, &conceded, &concede), None);
        assert_eq!(conceded.phase, BgPhase::Combat);
        let after = applied(&conceded, &content, 1, BgStep::EndPhase);
        assert_eq!(result_fault(&conceded, &after, &BgStep::EndPhase), None);
        assert_eq!(after.seats[a].results, before.seats[a].results);
        let line = after.seats[b].results.last().expect("its opponent's line");
        assert_eq!(
            (line.round, line.foe),
            (
                before.round,
                BgFoe {
                    seat: a,
                    ghost: false
                }
            )
        );
        let mut wrong = after.clone();
        wrong.seats[a].results.push(*line);
        let fault = result_fault(&conceded, &wrong, &BgStep::EndPhase).expect("a line it is not owed");
        assert!(
            fault.starts_with(&format!("round {}, seat {a} ", before.round)),
            "{fault}"
        );
    }

    fn place(report: &Report, strength: usize) -> f64 {
        let name = format!("strength {strength}");
        let row = report.strengths.iter().find(|row| row.name == name);
        row.expect("it played").average_place
    }

    /// Its games are what makes each gap over four standard errors wide: 3 and 5 stand 0.7 to 0.9 of a place apart,
    /// and 160 games tell that within 0.15 (80 within 0.21, and once by chance the other way round).
    #[test]
    fn r9250001_strengths_1_3_and_5_finish_in_that_order() {
        jackioh_cards::register_all();
        let report = told(
            &SimArgs {
                games: 160,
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
        let report = told(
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

    /// The two runs the targets are read from: the bots' own choices, and what each choice is worth dealt at random.
    fn missed_by(games: u32, seed: &str) -> Vec<String> {
        jackioh_cards::register_all();
        let content = bg_content();
        let own = SimArgs {
            games,
            seed: seed.into(),
            quick: true,
            ..args(8)
        };
        let dealt = SimArgs {
            deal: true,
            lean: Some(LEAN),
            ..own.clone()
        };
        let [own, dealt] = [own, dealt].map(|args| told(&args, &content));
        assert_eq!([&own.faults, &dealt.faults], [&Vec::<String>::new(); 2]);
        [missed_own(&own, &DAILY), missed_dealt(&dealt, &DAILY)].concat()
    }

    #[test]
    fn r9969000_ties_count_from_round_2() {
        jackioh_cards::register_all();
        let (args, content) = (args(8), bg_content());
        let misses = |round: usize| {
            let mut game = play(&args, &content, 0).expect("a game");
            for (at, note) in game.rounds.iter_mut().enumerate() {
                note.ties = if at + 1 == round { note.fights } else { 0 };
            }
            let report = report(&args, &content, &[Ok(game)]);
            assert_eq!(
                report.rounds[round - 1].ties,
                1.0,
                "the round's own share is shown"
            );
            let mut misses = report.misses.iter();
            misses.any(|miss| miss.starts_with("fights tied"))
        };
        assert!(!misses(1));
        assert!(misses(2));
    }

    #[test]
    fn a_tribes_share_is_held_once_enough_warbands_are_told() {
        jackioh_cards::register_all();
        let (args, content) = (args(8), bg_content());
        let mut report = report(&args, &content, &[play(&args, &content, 0)]);
        let row = report.heroes[0].clone();
        let mut misses = |rare: u32, told: u32| {
            report.tribes = [rare, told - rare]
                .map(|seats| Row { seats, ..row.clone() })
                .to_vec();
            let misses = missed_own(&report, &DAILY);
            misses
                .iter()
                .filter(|miss| miss.starts_with("last warbands of"))
                .count()
        };
        assert_eq!(misses(0, SEATS_MIN - 1), 0);
        assert_eq!(misses(SEATS_MIN / 20 - 1, SEATS_MIN), 1);
        assert_eq!(misses(SEATS_MIN / 20, SEATS_MIN), 0);
    }

    #[test]
    fn r9957000_a_tribe_pays_to_be_kept_to_and_wins_its_share() {
        jackioh_cards::register_all();
        let (args, content) = (args(8), bg_content());
        let mut report = report(&args, &content, &[play(&args, &content, 0)]);
        let gap = |apart, seats| Gap {
            seats,
            few: 0.0,
            many: apart,
            apart,
            error: 0.1,
        };
        let mut kept = |apart, seats, targets: &Targets| {
            report.comps.together = vec![Together {
                tribe: BgTribe::Human,
                all: Some(gap(1.0, SEATS_MIN)),
                aiming: Some(gap(apart, seats)),
            }];
            let misses = missed_dealt(&report, targets);
            misses.iter().any(|miss| miss.starts_with("4 or more Human"))
        };
        assert!(kept(0.0, SEATS_MIN, &TARGETS) && kept(0.1, SEATS_MIN, &TARGETS));
        assert!(!kept(-0.01, SEATS_MIN, &TARGETS) && !kept(0.1, SEATS_MIN - 1, &TARGETS));
        assert!(!kept(0.39, SEATS_MIN, &DAILY) && kept(0.41, SEATS_MIN, &DAILY));

        let row = report.heroes[0].clone();
        let mut won = |first, seats, targets: &Targets| {
            report.tribes = vec![Row {
                first,
                seats,
                ..row.clone()
            }];
            let misses = missed_own(&report, targets);
            misses.iter().any(|miss| miss.starts_with("games won by"))
        };
        for (first, misses) in [(0.08, true), (0.09, false), (0.18, false), (0.19, true)] {
            assert_eq!(won(first, SEATS_MIN, &TARGETS), misses, "{first}");
            assert!(!won(first, SEATS_MIN, &DAILY), "{first}");
        }
        assert!(!won(0.5, SEATS_MIN - 1, &TARGETS) && won(0.5, SEATS_MIN, &DAILY));
    }

    #[test]
    fn r9949001_the_report_says_how_many_seats_met_a_tribe_augment() {
        jackioh_cards::register_all();
        let dealt = SimArgs {
            deal: true,
            games: 1,
            ..args(8)
        };
        let content = bg_content();
        let mut game = play(&dealt, &content, 0).expect("a game");
        for (at, seat) in game.seats.iter_mut().enumerate() {
            let options = seat.augments.len() * BG_AUGMENT_OPTIONS;
            assert_eq!(seat.swaps, if at % 2 == 1 { options } else { 0 }, "seat {at}");
            seat.tribal = at == 1 || at == 3;
        }
        let mut report = report(&dealt, &content, &[Ok(game)]);
        let offers = &report.tribe_offers;
        assert_eq!([offers.all, offers.kept, offers.swapped], [0.25, 0.0, 0.5]);
        let mut misses = |games| {
            report.games = games;
            let misses = missed_dealt(&report, &DAILY);
            misses
                .iter()
                .any(|miss| miss.starts_with("seats shown a tribe augment"))
        };
        assert!(!misses(SEATS_MIN as usize / 8 - 1));
        assert!(misses(SEATS_MIN as usize / 8));
    }

    #[test]
    fn r9264004_a_few_lobbies_stay_inside_the_widest_targets() {
        assert_eq!(missed_by(20, "daily"), Vec::<String>::new());
    }

    #[test]
    #[ignore = "daily: 800 whole lobbies; r9264004_a_few_lobbies_stay_inside_the_widest_targets keeps the length, the ties and the backrow per pull request"]
    fn r9264004_the_mode_stays_inside_the_widest_targets() {
        assert_eq!(missed_by(400, "daily"), Vec::<String>::new());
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
    fn a_gift_is_counted_for_each_seat_it_went_to() {
        jackioh_cards::register_all();
        let content = bg_content();
        for gift in [Gift::Unit, Gift::Spell, Gift::Backrow] {
            let given = SimArgs {
                games: 1,
                gift: Some(gift),
                ..args(4)
            };
            let report = told(&given, &content);
            assert_eq!(report.faults, Vec::<String>::new());
            let known = |name: &str| match gift {
                Gift::Unit => content.units.values().any(|card| card.name == name),
                Gift::Spell => content.spells.values().any(|card| card.name == name),
                Gift::Backrow => content.backrow.values().any(|card| card.name == name),
            };
            assert!(!report.gifts.is_empty(), "{gift:?}");
            for row in &report.gifts {
                assert!(known(&row.name) && row.seats > 0, "{gift:?}: {}", row.name);
            }
        }
    }

    #[test]
    fn a_weighed_sim_says_what_the_cards_of_its_fights_add() {
        jackioh_cards::register_all();
        let weighed = SimArgs {
            weigh: Some(8),
            ..args(4)
        };
        let report = told(&weighed, &bg_content());
        assert_eq!(report.faults, Vec::<String>::new());
        assert!(!report.units_add.is_empty() && !report.backrow_adds.is_empty());
    }

    #[test]
    fn a_trial_changes_what_it_names_and_takes_away_a_null() {
        let content = bg_content();
        let trial = serde_json::json!({ "units": { "bg-krul": { "health": 90 }, "bg-siva-2": null } });
        let changed = tried(&content, trial).expect("valid content");
        let (was, now) = (&content.units["bg-krul"], &changed.units["bg-krul"]);
        assert_eq!((now.attack, now.health), (was.attack, 90));
        assert!(!changed.units.contains_key("bg-siva-2"));
        assert_eq!(changed.units.len() + 1, content.units.len());
        let broken = serde_json::json!({ "units": { "bg-krul": { "health": "much" } } });
        assert!(tried(&content, broken).is_err());
    }

    #[test]
    fn raw_lines_are_one_a_seat() {
        jackioh_cards::register_all();
        let lines = raw_lines(&play_all(&args(3), &bg_content())).expect("they serialize");
        let seats: Vec<Value> = lines
            .lines()
            .map(|line| serde_json::from_str(line).expect("JSON"))
            .collect();
        assert_eq!(seats.len(), 2 * 3);
        assert!(seats.iter().all(|seat| seat["place"].as_i64() >= Some(1)));
    }

    #[test]
    fn a_sim_is_the_same_run_twice() {
        jackioh_cards::register_all();
        let content = bg_content();
        let json = |report: &Report| serde_json::to_string(report).expect("a report serializes");
        assert_eq!(json(&told(&args(4), &content)), json(&told(&args(4), &content)));
    }

    /// Runs of `args`, saved and read back.
    fn saved(runs: &[(&str, SimArgs)], content: &BgContent) -> anyhow::Result<(SimArgs, BgContent, Played)> {
        let read = runs.iter().map(|(name, args)| {
            let text = lines(args, content, String::new(), &play_all(args, content))?;
            parse(name, text.as_bytes())
        });
        join(read.collect::<anyhow::Result<_>>()?)
    }

    fn json((args, content, played): &(SimArgs, BgContent, Played)) -> Value {
        serde_json::to_value(report(args, content, played)).expect("a report serializes")
    }

    /// Its games give a card the `COMP_SEATS_MIN` seats a comp needs to be listed.
    #[test]
    fn three_runs_added_are_one_run_of_all_their_games() {
        jackioh_cards::register_all();
        let content = bg_content();
        let whole = SimArgs {
            games: 10,
            weigh: Some(4),
            trick: Some(4),
            quick: true,
            ..args(8)
        };
        let part = |from, games| SimArgs {
            from,
            games,
            ..whole.clone()
        };
        let runs = [("c", part(7, 3)), ("a", part(0, 4)), ("b", part(4, 3))];
        let (played_as, on, played) = saved(&runs, &content).expect("they add");
        let added = report(&played_as, &on, &played);
        assert_eq!((added.games, added.faults.len()), (10, 0));
        assert!(!added.units_add.is_empty() && !added.comps.cards.is_empty());
        assert!(!added.tricks.is_empty());
        let text = |report: &Report| serde_json::to_string(report).expect("a report serializes");
        assert_eq!(text(&added), text(&told(&whole, &content)));
    }

    #[test]
    fn r9966000_a_sim_reports_how_the_smaller_side_does_and_what_a_trick_adds_to_it() {
        jackioh_cards::register_all();
        let content = bg_content();
        let report = told(
            &SimArgs {
                games: 4,
                trick: Some(1),
                quick: true,
                ..args(8)
            },
            &content,
        );
        let late = report.rounds.iter().skip(lopsided::LATE_FROM - 1);
        let fights: usize = late.map(|row| row.smaller_fights).sum();
        assert_eq!(report.smaller.fights, fights);
        assert!(report.half.fights <= fights && fights > 0);
        for kind in ["The Banisher", "Traitorous Blood", "Freeze Ray"] {
            let row = report.tricks.iter().find(|row| row.name == kind);
            let row = row.unwrap_or_else(|| panic!("no fight with {kind}"));
            assert!(row.tier > 0 && row.fights > 0 && (0.0..=1.0).contains(&row.before));
        }
    }

    #[test]
    fn runs_of_other_seeds_add_up() {
        jackioh_cards::register_all();
        let content = bg_content();
        let named = |seed: &str| SimArgs {
            seed: seed.into(),
            ..args(4)
        };
        let both = saved(&[("a", named("a")), ("b", named("b"))], &content).expect("they add");
        let turned = saved(&[("b", named("b")), ("a", named("a"))], &content).expect("they add");
        let report = json(&both);
        assert_eq!(report["games"], 4);
        let heroes = report["heroes"].as_array().expect("rows");
        assert_eq!(
            heroes.iter().filter_map(|row| row["seats"].as_u64()).sum::<u64>(),
            16
        );
        assert_eq!(report, json(&turned));
    }

    #[test]
    fn r9966000_a_run_saved_before_the_smaller_side_was_counted_still_reads() {
        jackioh_cards::register_all();
        let content = bg_content();
        let args = args(2);
        let text = lines(&args, &content, String::new(), &play_all(&args, &content)).expect("they serialize");
        let mut older = String::new();
        for line in text.lines() {
            let mut line: Value = serde_json::from_str(line).expect("a line of JSON");
            if let Some(game) = line.get_mut("Ok").and_then(Value::as_object_mut) {
                assert!(game.remove("tricks").is_some());
                for round in game["rounds"].as_array_mut().expect("rounds") {
                    let sizes = round.as_object_mut().expect("a round").remove("sizes");
                    assert!(sizes.is_some());
                }
            }
            older.push_str(&format!("{line}\n"));
        }
        let run = parse("older", older.as_bytes()).expect("it reads");
        assert_eq!(json(&join(vec![run]).expect("one run"))["games"], 2);
    }

    #[test]
    fn add_refuses_other_settings_and_a_game_twice() {
        jackioh_cards::register_all();
        let content = bg_content();
        let own = SimArgs {
            quick: true,
            ..args(2)
        };
        let text = |args: &SimArgs, content: &BgContent| {
            lines(args, content, String::new(), &play_all(args, content)).expect("they serialize")
        };
        let trial = serde_json::json!({ "units": { "bg-krul": { "health": 90 } } });
        let changed = tried(&content, trial).expect("valid content");
        let later = SimArgs {
            from: 2,
            ..own.clone()
        };
        let dealt = SimArgs {
            deal: true,
            ..later.clone()
        };
        let again = SimArgs {
            from: 1,
            ..own.clone()
        };
        let first = text(&own, &content);
        let refused = |other: &str| {
            let runs = [("first", first.as_str()), ("other", other)]
                .map(|(name, text)| parse(name, text.as_bytes()));
            let runs = runs.into_iter().collect::<anyhow::Result<_>>();
            runs.and_then(join).err().map(|error| error.to_string())
        };
        assert_eq!(refused(&text(&later, &content)), None);
        for (other, why) in [
            (text(&later, &changed), "other content"),
            (text(&dealt, &content), "other options"),
            (text(&again, &content), "both hold game tools-test-1"),
            (first.clone(), "both hold game tools-test-0"),
        ] {
            let error = refused(&other).expect("it is refused");
            assert!(
                error.contains("first and other") && error.contains(why),
                "{error}"
            );
        }
        let cut = first.trim_end().rsplit_once('\n').expect("two games").0;
        assert!(refused(cut).expect("it is refused").contains("1 of its 2 games"));
    }

    /// Named content is dealt or picked within a few lobbies, unknown ids error, and the same seed
    /// twice folds to the same report, fold check on (#10255).
    #[test]
    fn bg_forcing_deals_each_named_piece() {
        jackioh_cards::register_all();
        let content = bg_content();
        let named = || SimArgs {
            games: 8,
            seed: "forced".into(),
            units: vec!["bg-jewelosco-scarab".into()],
            heroes: vec!["bg-hero-gary".into()],
            augments: vec!["bg-aug-stimmycheck".into()],
            backrow: vec!["bg-plagiarized-false-positive".into()],
            spells: vec!["bg-the-coin".into()],
            ..args(8)
        };
        assert!(
            !SimArgs::forced(
                "forced".into(),
                0,
                vec!["bg-jewelosco-scarab".into()],
                vec!["bg-hero-gary".into()],
                vec!["bg-aug-stimmycheck".into()],
                vec!["bg-plagiarized-false-positive".into()],
                vec!["bg-the-coin".into()],
            )
            .quick
        );
        assert!(check_forcing("sim", &content, &named()).is_ok());
        for (flag, ids) in [
            ("units", vec!["bg-no-such-unit".to_string()]),
            ("heroes", vec!["bg-hero-nope".to_string()]),
            ("augments", vec!["bg-aug-nope".to_string()]),
            ("backrow", vec!["bg-backrow-nope".to_string()]),
            ("spells", vec!["bg-spell-nope".to_string()]),
        ] {
            let mut wrong = named();
            match flag {
                "units" => wrong.units = ids,
                "heroes" => wrong.heroes = ids,
                "augments" => wrong.augments = ids,
                "backrow" => wrong.backrow = ids,
                _ => wrong.spells = ids,
            }
            let error = check_forcing("sim", &content, &wrong).expect_err("an unknown id fails fast");
            assert!(
                error
                    .to_string()
                    .starts_with(&format!("battlegrounds sim: --{flag} names no such")),
                "{error}"
            );
        }
        let played = play_all(&named(), &content);
        assert!(
            played.iter().all(|game| game.is_ok()),
            "no fault, so every fold held"
        );
        let mut held: Vec<String> = played
            .iter()
            .flatten()
            .flat_map(|game| game.forced.clone())
            .collect();
        held.sort();
        held.dedup();
        for id in [
            "bg-jewelosco-scarab",
            "bg-hero-gary",
            "bg-aug-stimmycheck",
            "bg-plagiarized-false-positive",
            "bg-the-coin",
        ] {
            assert!(held.contains(&id.to_string()), "{id} was never held: {held:?}");
        }
        let text = |played: &Played| serde_json::to_string(played).expect("a report serializes");
        assert_eq!(text(&played), text(&play_all(&named(), &content)));
    }

    #[test]
    fn quick_own_sample_folds_first_game() {
        jackioh_cards::register_all();
        let content = bg_content();
        let given = SimArgs {
            games: 4,
            from: 5,
            quick: true,
            ..args(8)
        };
        let report = told(&given, &content);
        assert_eq!(report.faults, Vec::<String>::new());
        assert_eq!(report.folded, vec![5]);
        let json = serde_json::to_value(&report).expect("a report serializes");
        assert_eq!(json["folded"], serde_json::json!([5]));
    }

    #[test]
    fn quick_dealt_sample_folds_first_game() {
        jackioh_cards::register_all();
        let content = bg_content();
        let given = SimArgs {
            games: 4,
            from: 5,
            deal: true,
            lean: Some(LEAN),
            quick: true,
            ..args(8)
        };
        let report = told(&given, &content);
        assert_eq!(report.faults, Vec::<String>::new());
        assert_eq!(report.folded, vec![5]);
    }

    #[test]
    fn quick_gift_sample_folds_nothing() {
        jackioh_cards::register_all();
        let content = bg_content();
        let given = SimArgs {
            games: 2,
            gift: Some(Gift::Unit),
            quick: true,
            ..args(2)
        };
        let report = told(&given, &content);
        assert_eq!(report.faults, Vec::<String>::new());
        assert_eq!(report.folded, Vec::<u32>::new());
    }

    /// In 50 lobbies the card stood six of its errors better than its like, over a bar of under four.
    #[test]
    fn a_card_made_far_too_strong_tops_the_list() {
        jackioh_cards::register_all();
        let content = bg_content();
        let dealt = SimArgs {
            games: 50,
            deal: true,
            lean: Some(LEAN),
            quick: true,
            ..args(8)
        };
        let top = |content: &BgContent| {
            let report = told(&dealt, content);
            assert_eq!(report.faults, Vec::<String>::new());
            let first = report.comps.listed.first();
            first.map(|one| (one.row.name.clone(), one.strong))
        };
        let trial = serde_json::json!({ "units": { "bg-nurse-cleaver": { "attack": 40, "health": 40 } } });
        let strong = Some(("Nurse Cleaver".to_string(), true));
        assert_eq!(top(&tried(&content, trial).expect("valid content")), strong);
        assert_ne!(top(&content), strong);
    }
}
