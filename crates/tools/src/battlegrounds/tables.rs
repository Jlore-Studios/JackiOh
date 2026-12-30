//! What a simulation's games come to, as tables.

use std::collections::{BTreeMap, BTreeSet};

use jackioh_run::battlegrounds::{BgBackrowKind, BgContent, BgPace, bg_shop_seconds};
use jackioh_run::config::{BG_AUGMENT_OPTIONS, BG_COMBAT_SECONDS_MAX};
use jackioh_shared::config::{BG_PLAYBACK_ATTACK_MS, BG_PLAYBACK_LEAD_MS};
use serde::Serialize;

use super::comps::{BESIDE, COMP_SEATS_MIN, CompRow, Comps, TOGETHER, Together, comps};
use super::lopsided::{LATE_FROM, Lopsided, Sizes, late};
use super::springs::Springs;
use super::targets::{ALIKE, TARGETS, TIES_FROM, missed};
use super::tricks::{Tricks, join as join_tricks};
use super::weigh::{Added, Weighed, Weight};
use super::{Finish, Game, SimArgs, offer_name};
use crate::fuzz::COVERAGE_SHOWN;

/// The rows each table prints at most.
const ROWS_MAX: usize = 130;
/// The rows the short list and each table of comps print: from the top, and as many from the bottom.
const COMP_ROWS: usize = 15;
/// The Units of one tribe that make it a warband's main tribe.
pub const MAIN_TRIBE: usize = 3;
/// The start of the round after the second augment, where a comeback is counted from.
const COMEBACK_ROUND: usize = 7;

/// How often something was there and how it placed.
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub name: String,
    pub seats: u32,
    /// The seats that were offered it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offered: Option<u32>,
    pub average_place: f64,
    /// The average place with what its seats have in common beside it taken out: the bot's strength, and for an augment
    /// its tier and the round it was picked in, which only the living reach.
    pub evened: f64,
    /// `evened`'s standard error.
    pub error: f64,
    /// The better half's share: the top 4 of eight.
    pub top_half: f64,
    pub first: f64,
    /// The share of the winning warbands that could hold it, by its tier, that do.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub on_winners: Option<f64>,
}

/// What a card taken out of a fight takes with it (`weigh`).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AddedRow {
    pub name: String,
    pub tier: i32,
    pub fights: u32,
    /// In damage a fight; `words` with the Unit's gains left on the plain body in its place.
    pub words: f64,
    pub damage: f64,
    pub error: f64,
    /// In shares of the win.
    pub won: f64,
}

/// What a trick adds to the smaller side of a lopsided fight (`tricks`), in shares of the fights.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrickRow {
    pub name: String,
    pub tier: i32,
    pub fights: u32,
    /// The sides of all fights that had it, and the share of them that lost.
    pub had: u32,
    pub lost: f64,
    pub before: f64,
    pub won: f64,
    pub error: f64,
    /// `won` where the smaller side had at most half.
    pub half: f64,
    pub half_error: f64,
    pub tied: f64,
}

/// How often a Field Trap springs, over the combats its side set it in.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpringRow {
    pub name: String,
    pub tier: i32,
    pub combats: u32,
    pub sprang: u32,
    pub share: f64,
}

/// One round over all games.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoundRow {
    pub round: usize,
    /// The share of games that reach it.
    pub reached: f64,
    pub alive: f64,
    pub tier: f64,
    pub units: f64,
    /// Attack and Health a Unit, printed and gained.
    pub stats: f64,
    pub ties: f64,
    /// Fights with no attack at all.
    pub silent: f64,
    pub damage: f64,
    /// The steps of a fight.
    pub steps: f64,
    pub combat_seconds: f64,
    pub out: f64,
    /// Of the fights with a clearly smaller side, the share it wins and the share tied (R9966000).
    pub smaller_won: f64,
    pub smaller_tied: f64,
    pub smaller_fights: usize,
    /// The Attack and Health of a side's best Unit.
    pub best: f64,
}

/// How the smaller side does (R9966000), in shares of its fights.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SmallerRow {
    pub fights: usize,
    pub won: f64,
    /// `won`'s standard error.
    pub error: f64,
    pub tied: f64,
}

impl SmallerRow {
    fn of(fights: &Lopsided) -> SmallerRow {
        SmallerRow {
            fights: fights.fights,
            won: fights.won_share(),
            error: fights.error(),
            tied: fights.tied_share(),
        }
    }
}

/// What a bot's shop takes to think through, from its first action to its Ready.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Timing {
    pub shops: usize,
    pub mean_micros: f64,
    pub worst_micros: f64,
}

/// How much alike the seats of a lobby are.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Variety {
    /// The seats that took a lobby's most taken hero, and its most taken augment, on average.
    pub hero_seats: f64,
    pub augment_seats: f64,
    /// The share of lobbies where those are more than `ALIKE`.
    pub heroes_alike: f64,
    pub augments_alike: f64,
    /// The Units two last warbands of a lobby share, of all that either has.
    pub warbands_shared: f64,
    /// The different Units over a lobby's last warbands.
    pub units: f64,
    /// The seats whose last warband holds a lobby's most common Unit.
    pub unit_seats: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackrowUse {
    /// The share of seats that bought a Trap, and those they bought.
    pub traps: f64,
    pub traps_bought: f64,
    pub fields_bought: f64,
    pub spells_bought: f64,
    /// The share of winners that end with a Field Spell or a Field Trap.
    pub fields: f64,
    /// The share of seats that bought nothing for the backrow.
    pub none: f64,
    /// The share of winners that end with a Unit in the backrow (R9948000), and that of the fights won from tavern Tier
    /// `BEHIND_FROM` on.
    pub behind: f64,
    pub won_behind: f64,
}

/// The tavern tier from which a won fight's backrow is looked at for a Unit (#9948).
pub const BEHIND_FROM: i32 = 4;

/// The share of seats that a tribe augment was shown to in the whole game (R9949001).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TribeOffers {
    pub all: f64,
    /// Of those that swapped no option, and of those that swapped every one: 0 without any.
    pub kept: f64,
    pub swapped: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pace {
    /// The round the first seat goes out in, and the share of games where that is before round 7.
    pub first_out: f64,
    pub out_early: f64,
    /// Every phase to its last second, and with the shops at `SHOP_LIKELY` of theirs.
    pub minutes_at_most: f64,
    pub minutes_likely: f64,
    /// The share of rounds whose longest fight would play longer than a combat's time.
    pub combats_cut: f64,
    /// The share of fights whose steps are shown for less than `STEP_SECONDS` each.
    pub hurried: f64,
    /// Of the seats in the lower half by Health as round `COMEBACK_ROUND` starts, those that reach the top half; and
    /// the share of winners they are.
    pub comebacks: f64,
    pub winners_from_behind: f64,
}

/// What one content kind's pool came to: how much of it the shops showed, and what they never
/// did. Never bought means offered and never bought, as the fuzz counts never played among dealt
/// cards; a never-offered card is named once, not twice. Heroes and augments are picked, not
/// bought, so they hold no `never_bought`.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CoverageKind {
    pub pool: usize,
    pub offered: usize,
    pub never_offered: Vec<String>,
    /// Of the offered ids, those no seat bought. `None` for heroes and augments.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub never_bought: Option<Vec<String>>,
}

/// The content no lobby was offered, by entry id, and what no seat bought of what was: a report,
/// never a fault (#10256).
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Coverage {
    pub units: CoverageKind,
    pub heroes: CoverageKind,
    pub augments: CoverageKind,
    pub backrow: CoverageKind,
    pub spells: CoverageKind,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub games: usize,
    pub seats: usize,
    pub average_rounds: f64,
    pub longest_game: usize,
    pub average_steps: f64,
    pub fights: usize,
    pub ties: f64,
    /// The share tied of the fights from round `TIES_FROM`, which the target is for (R9969000).
    pub later_ties: f64,
    /// The fights from round `LATE_FROM` with a clearly smaller side.
    pub smaller: SmallerRow,
    /// Those where it has half of the other's stats or less.
    pub half: SmallerRow,
    pub silent: f64,
    pub longest_fight: usize,
    pub capped: Vec<String>,
    pub faults: Vec<String>,
    /// The games quick mode folded back to their state: the invocation's first game, when it
    /// played. Empty in full mode, where every game folds, and in gift runs, which stay exempt.
    pub folded: Vec<u32>,
    /// The heroes and augments no seat was offered, or none picked.
    pub unpicked: Vec<String>,
    /// The content no shop offered and what nothing bought of what was, by entry id. `None` when
    /// no game finished or a game kept no offers, as games saved before it did.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub coverage: Option<Coverage>,
    pub comps: Comps,
    pub pace: Pace,
    pub variety: Variety,
    pub backrow_use: BackrowUse,
    pub tribe_offers: TribeOffers,
    pub rounds: Vec<RoundRow>,
    pub strengths: Vec<Row>,
    pub heroes: Vec<Row>,
    /// By the tribe a seat leaned to, which says what a tribe is worth: the one it ends with also says how long it
    /// lived.
    pub leans: Vec<Row>,
    pub tribes: Vec<Row>,
    pub augments: Vec<Row>,
    pub units: Vec<Row>,
    pub backrow: Vec<Row>,
    pub gifts: Vec<Row>,
    pub units_add: Vec<AddedRow>,
    pub backrow_adds: Vec<AddedRow>,
    pub tricks: Vec<TrickRow>,
    pub field_traps: Vec<SpringRow>,
    /// The targets of the balance pass it misses.
    pub misses: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shop: Option<Timing>,
}

/// One thing a seat had: its name, and what else sets that seat apart from others.
struct Had<'a> {
    name: String,
    beside: String,
    seat: &'a Finish,
}

fn plain(name: String, seat: &Finish) -> Had<'_> {
    Had {
        name,
        beside: seat.strength.to_string(),
        seat,
    }
}

/// Each name's row, the best place first.
fn rows(had: Vec<Had<'_>>, seats: usize) -> Vec<Row> {
    let middle = (seats as f64 + 1.0) / 2.0;
    let half = (seats / 2) as i32;
    let mut cells: BTreeMap<&str, (f64, f64)> = BTreeMap::new();
    for one in &had {
        let cell = cells.entry(&one.beside).or_default();
        cell.0 += f64::from(one.seat.place);
        cell.1 += 1.0;
    }
    let mut names: BTreeMap<&str, Vec<&Had<'_>>> = BTreeMap::new();
    for one in &had {
        names.entry(&one.name).or_default().push(one);
    }
    let mut rows: Vec<Row> = names
        .into_iter()
        .map(|(name, held)| {
            let n = held.len() as f64;
            let share =
                |is: &dyn Fn(i32) -> bool| held.iter().filter(|one| is(one.seat.place)).count() as f64 / n;
            let mut evened = Added::default();
            for one in &held {
                let (sum, count) = cells[one.beside.as_str()];
                evened.note(f64::from(one.seat.place) - sum / count + middle);
            }
            Row {
                name: name.to_string(),
                seats: held.len() as u32,
                offered: None,
                average_place: held.iter().map(|one| f64::from(one.seat.place)).sum::<f64>() / n,
                evened: evened.mean(),
                error: evened.error(),
                top_half: share(&|place| place <= half),
                first: share(&|place| place == 1),
                on_winners: None,
            }
        })
        .collect();
    rows.sort_by(|a, b| a.evened.total_cmp(&b.evened));
    rows
}

fn with_offers(mut rows: Vec<Row>, seats: &[&Finish]) -> Vec<Row> {
    let mut offers: BTreeMap<&str, u32> = BTreeMap::new();
    for name in seats.iter().flat_map(|seat| &seat.offered) {
        *offers.entry(name).or_default() += 1;
    }
    for row in &mut rows {
        row.offered = Some(offers.get(row.name.as_str()).copied().unwrap_or(0));
    }
    rows
}

fn share(count: usize, of: usize) -> f64 {
    count as f64 / of.max(1) as f64
}

fn mean(all: impl Iterator<Item = f64>) -> f64 {
    let (sum, n) = all.fold((0.0, 0.0), |(sum, n), one| (sum + one, n + 1.0));
    if n == 0.0 { 0.0 } else { sum / n }
}

/// The tribe `seat`'s last warband is made of, if one is.
fn main_tribe(seat: &Finish) -> Option<String> {
    let most = seat.tribes.values().max().filter(|most| **most >= MAIN_TRIBE)?;
    let mut of = seat.tribes.iter().filter(|(_, n)| *n == most);
    let (tribe, _) = of.next()?;
    of.next().is_none().then(|| format!("{tribe:?}"))
}

/// A lobby's most common name, by the seats that have it.
fn most(names: impl Iterator<Item = BTreeSet<String>>) -> usize {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for name in names.flatten() {
        *counts.entry(name).or_default() += 1;
    }
    counts.into_values().max().unwrap_or(0)
}

fn units_of(seat: &Finish) -> BTreeSet<String> {
    seat.units.iter().map(|(name, ..)| name.clone()).collect()
}

fn variety(games: &[&Game]) -> Variety {
    let hero = |seat: &Finish| BTreeSet::from([seat.hero.clone()]);
    let augments = |seat: &Finish| seat.augments.iter().map(|(name, _)| name.clone()).collect();
    let mosts = |of: &dyn Fn(&Finish) -> BTreeSet<String>| -> Vec<usize> {
        games.iter().map(|game| most(game.seats.iter().map(of))).collect()
    };
    let [heroes, augments, units] = [mosts(&hero), mosts(&augments), mosts(&units_of)];
    let alike = |mosts: &[usize]| share(mosts.iter().filter(|n| **n > ALIKE).count(), mosts.len());
    let average = |mosts: &[usize]| mean(mosts.iter().map(|n| *n as f64));
    let shared = games.iter().flat_map(|game| {
        let boards: Vec<BTreeSet<String>> = game.seats.iter().map(units_of).collect();
        let pairs = (0..boards.len()).flat_map(|a| (a + 1..boards.len()).map(move |b| (a, b)));
        pairs
            .map(|(a, b)| {
                let both = boards[a].intersection(&boards[b]).count();
                share(both, boards[a].union(&boards[b]).count())
            })
            .collect::<Vec<f64>>()
    });
    let different = games.iter().map(|game| {
        let all: BTreeSet<String> = game.seats.iter().flat_map(units_of).collect();
        all.len() as f64
    });
    Variety {
        hero_seats: average(&heroes),
        augment_seats: average(&augments),
        heroes_alike: alike(&heroes),
        augments_alike: alike(&augments),
        warbands_shared: mean(shared),
        units: mean(different),
        unit_seats: average(&units),
    }
}

/// Below this a step of a fight is too fast to follow (R9262005).
pub const STEP_SECONDS: f64 = 1.0;
/// What a person takes of a shop's time, or so.
const SHOP_LIKELY: f64 = 0.6;

/// How long each step of a fight of `steps` is shown, in the most time a combat has.
pub fn step_seconds(steps: usize) -> f64 {
    let time = f64::from(BG_COMBAT_SECONDS_MAX) - BG_PLAYBACK_LEAD_MS as f64 / 1000.0;
    (time / steps.max(1) as f64).min(BG_PLAYBACK_ATTACK_MS as f64 / 1000.0)
}

/// A round's combat on the clock, in seconds, and whether it was cut to the most it may take.
fn combat_seconds(steps: usize) -> (f64, bool) {
    let whole = (BG_PLAYBACK_LEAD_MS + steps as i64 * BG_PLAYBACK_ATTACK_MS) as f64 / 1000.0;
    let most = f64::from(BG_COMBAT_SECONDS_MAX);
    (whole.min(most), whole > most)
}

fn pace(games: &[&Game]) -> Pace {
    let first_out: Vec<usize> = games
        .iter()
        .filter_map(|game| game.rounds.iter().position(|note| note.out > 0))
        .map(|at| at + 1)
        .collect();
    let minutes = |shop: f64| {
        mean(games.iter().map(|game| {
            let rounds = (1..).zip(&game.rounds);
            let seconds: f64 = rounds
                .map(|(round, note)| {
                    shop * f64::from(bg_shop_seconds(round, BgPace::Normal)) + combat_seconds(note.steps).0
                })
                .sum();
            seconds / 60.0
        }))
    };
    let combats = || games.iter().flat_map(|game| &game.rounds);
    let (mut behind, mut back, mut won, mut counted) = (0, 0, 0, 0);
    for game in games {
        let at = |seat: &Finish| seat.health.get(COMEBACK_ROUND - 1).copied().unwrap_or(i32::MIN);
        let mut order: Vec<&Finish> = game.seats.iter().collect();
        order.sort_by_key(|seat| std::cmp::Reverse(at(seat)));
        let half = order.len() / 2;
        // Where the middle two are level there is no telling who is behind.
        if game.rounds.len() < COMEBACK_ROUND || at(order[half - 1]) == at(order[half]) {
            continue;
        }
        counted += 1;
        let lower = &order[half..];
        behind += lower.len();
        back += lower.iter().filter(|seat| seat.place as usize <= half).count();
        won += lower.iter().filter(|seat| seat.place == 1).count();
    }
    Pace {
        first_out: mean(first_out.iter().map(|round| *round as f64)),
        out_early: share(
            first_out.iter().filter(|round| **round < COMEBACK_ROUND).count(),
            games.len(),
        ),
        minutes_at_most: minutes(1.0),
        minutes_likely: minutes(SHOP_LIKELY),
        combats_cut: share(
            combats().filter(|note| combat_seconds(note.steps).1).count(),
            combats().count(),
        ),
        hurried: share(
            combats().map(|note| note.hurried).sum(),
            combats().map(|note| note.fights).sum(),
        ),
        comebacks: share(back, behind),
        winners_from_behind: share(won, counted),
    }
}

fn by_round(games: &[&Game]) -> Vec<RoundRow> {
    let longest = games.iter().map(|game| game.rounds.len()).max().unwrap_or(0);
    (0..longest)
        .map(|at| {
            let notes: Vec<_> = games.iter().filter_map(|game| game.rounds.get(at)).collect();
            let sum = |of: &dyn Fn(&super::RoundNote) -> f64| notes.iter().map(|note| of(note)).sum::<f64>();
            let fights = sum(&|note| note.fights as f64);
            let alive = sum(&|note| note.alive as f64);
            let units = sum(&|note| note.units as f64);
            let n = notes.len() as f64;
            let mut sizes = Sizes::default();
            notes.iter().for_each(|note| sizes.join(&note.sizes));
            RoundRow {
                round: at + 1,
                reached: share(notes.len(), games.len()),
                alive: alive / n,
                tier: sum(&|note| f64::from(note.tiers)) / alive,
                units: units / alive,
                stats: sum(&|note| f64::from(note.stats)) / units,
                ties: sum(&|note| note.ties as f64) / fights,
                silent: sum(&|note| note.silent as f64) / fights,
                damage: sum(&|note| f64::from(note.damage)) / fights,
                steps: sum(&|note| note.all_steps as f64) / fights,
                combat_seconds: sum(&|note| combat_seconds(note.steps).0) / n,
                out: sum(&|note| note.out as f64) / n,
                smaller_won: sizes.smaller.won_share(),
                smaller_tied: sizes.smaller.tied_share(),
                smaller_fights: sizes.smaller.fights,
                best: sizes.mean_best(),
            }
        })
        .collect()
}

fn added(content: &BgContent, weights: &BTreeMap<String, Weight>) -> Vec<AddedRow> {
    let mut rows: Vec<AddedRow> = weights
        .iter()
        .map(|(name, weight)| AddedRow {
            name: name.clone(),
            tier: tier_of(content, name),
            fights: weight.damage.fights,
            words: weight.words.mean(),
            damage: weight.damage.mean(),
            error: weight.damage.error(),
            won: weight.won.mean(),
        })
        .collect();
    rows.sort_by(|a, b| a.tier.cmp(&b.tier).then(b.damage.total_cmp(&a.damage)));
    rows
}

fn trick_rows(content: &BgContent, games: &[&Game]) -> Vec<TrickRow> {
    let mut all = Tricks::new();
    games.iter().for_each(|game| join_tricks(&mut all, &game.tricks));
    let mut rows: Vec<TrickRow> = all
        .into_iter()
        .map(|(name, trick)| TrickRow {
            tier: tier_of(content, &name),
            name,
            fights: trick.won.fights,
            had: trick.had,
            lost: f64::from(trick.lost) / f64::from(trick.had.max(1)),
            before: trick.before.mean(),
            won: trick.won.mean(),
            error: trick.won.error(),
            half: trick.half.mean(),
            half_error: trick.half.error(),
            tied: trick.tied.mean(),
        })
        .collect();
    rows.sort_by(|a, b| a.tier.cmp(&b.tier).then(b.won.total_cmp(&a.won)));
    rows
}

fn spring_rows(content: &BgContent, games: &[&Game]) -> Vec<SpringRow> {
    let mut all: BTreeMap<&String, Springs> = BTreeMap::new();
    for (name, springs) in games.iter().flat_map(|game| &game.springs) {
        all.entry(name).or_default().join(springs);
    }
    let mut rows: Vec<SpringRow> = all
        .into_iter()
        .map(|(name, springs)| SpringRow {
            name: name.clone(),
            tier: tier_of(content, name),
            combats: springs.combats,
            sprang: springs.sprang,
            share: share(springs.sprang as usize, springs.combats as usize),
        })
        .collect();
    rows.sort_by_key(|row| row.tier);
    rows
}

/// One content kind's pool against what the games showed and bought.
fn coverage_kind(
    pool: BTreeSet<String>,
    shown: &BTreeSet<String>,
    bought: &BTreeSet<String>,
    buys: bool,
) -> CoverageKind {
    let offered = pool.intersection(shown).count();
    let never_offered: Vec<String> = pool.difference(shown).cloned().collect();
    let never_bought = buys.then(|| {
        pool.intersection(shown)
            .filter(|id| !bought.contains(*id))
            .cloned()
            .collect()
    });
    CoverageKind {
        pool: pool.len(),
        offered,
        never_offered,
        never_bought,
    }
}

/// The content no game was offered, and what nothing bought of what was, by entry id. `None` when
/// no game finished or a game kept no offers, as games saved before coverage did: those would name
/// every entry never offered.
fn coverage(content: &BgContent, games: &[&Game]) -> Option<Coverage> {
    if games.is_empty() || games.iter().any(|game| game.shown.is_empty()) {
        return None;
    }
    let shown: BTreeSet<String> = games.iter().flat_map(|game| game.shown.iter().cloned()).collect();
    let bought: BTreeSet<String> = games
        .iter()
        .flat_map(|game| game.bought.iter().cloned())
        .collect();
    Some(Coverage {
        units: coverage_kind(
            content
                .units
                .iter()
                .filter(|(_, unit)| !unit.token)
                .map(|(id, _)| id.clone())
                .collect(),
            &shown,
            &bought,
            true,
        ),
        heroes: coverage_kind(content.heroes.keys().cloned().collect(), &shown, &bought, false),
        augments: coverage_kind(content.augments.keys().cloned().collect(), &shown, &bought, false),
        backrow: coverage_kind(content.backrow.keys().cloned().collect(), &shown, &bought, true),
        spells: coverage_kind(
            content
                .spells
                .iter()
                .filter(|(_, spell)| !spell.token)
                .map(|(id, _)| id.clone())
                .collect(),
            &shown,
            &bought,
            true,
        ),
    })
}

/// The ids a line names, at most `COVERAGE_SHOWN` of them before counting the rest, as the fuzz's
/// `Coverage::shown` does (its file is left alone so the fuzz jobs do not move).
fn shown(ids: &[String]) -> String {
    if ids.is_empty() {
        "none".to_string()
    } else if ids.len() > COVERAGE_SHOWN {
        format!(
            "{}, … (+{} more)",
            ids[..COVERAGE_SHOWN].join(", "),
            ids.len() - COVERAGE_SHOWN
        )
    } else {
        ids.join(", ")
    }
}

/// The report's `coverage:` lines, after `Never picked`. A test reads them here; `print` prints
/// them.
pub fn coverage_lines(coverage: &Option<Coverage>) -> Vec<String> {
    let Some(coverage) = coverage else {
        return Vec::new();
    };
    let mut lines = Vec::new();
    for (kind, name) in [
        (&coverage.units, "Units"),
        (&coverage.heroes, "Heroes"),
        (&coverage.augments, "Augments"),
        (&coverage.backrow, "Backrow"),
        (&coverage.spells, "Spells"),
    ] {
        lines.push(format!(
            "  coverage: {} of {} {name} never offered: {}",
            kind.never_offered.len(),
            kind.pool,
            shown(&kind.never_offered)
        ));
        if let Some(never_bought) = &kind.never_bought {
            lines.push(format!(
                "  coverage: {} of {} offered {name} never bought: {}",
                never_bought.len(),
                kind.offered,
                shown(never_bought)
            ));
        }
    }
    lines
}

fn tier_of(content: &BgContent, name: &str) -> i32 {
    let units = content.units.values().filter(|unit| !unit.token);
    let units = units.map(|unit| (&unit.name, unit.tier));
    let backrow = content.backrow.values().map(|card| (&card.name, card.tier));
    let spells = content.spells.values().map(|spell| (&spell.name, spell.tier));
    units
        .chain(backrow)
        .chain(spells)
        .find(|(is, _)| *is == name)
        .map_or(0, |(_, tier)| tier)
}

pub fn report(args: &SimArgs, content: &BgContent, played: &[Result<Game, String>]) -> Report {
    let faults = played.iter().filter_map(|game| game.as_ref().err().cloned());
    let games: Vec<&Game> = played.iter().filter_map(|game| game.as_ref().ok()).collect();
    let seats: Vec<&Finish> = games.iter().flat_map(|game| &game.seats).collect();
    let table = |names: &dyn Fn(&Finish) -> Vec<String>| {
        let had = seats.iter().flat_map(|seat| {
            let names = names(seat).into_iter();
            names.map(|name| plain(name, seat)).collect::<Vec<_>>()
        });
        rows(had.collect(), args.seats)
    };
    let heroes = with_offers(table(&|seat| vec![seat.hero.clone()]), &seats);
    let augments = seats.iter().flat_map(|seat| {
        let picks = seat.augments.iter();
        picks.map(|(name, round)| {
            let tier = name.rsplit('(').next().unwrap_or_default();
            Had {
                name: name.clone(),
                beside: format!("{} {round} {tier}", seat.strength),
                seat,
            }
        })
    });
    let augments = with_offers(rows(augments.collect(), args.seats), &seats);
    let gifts = seats.iter().flat_map(|seat| {
        let given = seat.gifts.iter();
        given.map(|(name, round, tavern)| Had {
            name: name.clone(),
            beside: format!("{} {round} {tavern}", seat.strength),
            seat,
        })
    });
    let gifts = rows(gifts.collect(), args.seats);
    let winners: Vec<&&Finish> = seats.iter().filter(|seat| seat.place == 1).collect();
    let mut units = table(&|seat| units_of(seat).into_iter().collect());
    for row in &mut units {
        let tier = tier_of(content, &row.name);
        let able: Vec<_> = winners
            .iter()
            .filter(|seat| tier > 0 && seat.tier >= tier)
            .collect();
        let with = able
            .iter()
            .filter(|seat| units_of(seat).contains(&row.name))
            .count();
        row.on_winners = Some(share(with, able.len()));
    }
    let lasting = |name: &String| {
        let entry = content.backrow.values().find(|card| card.name == *name);
        entry.is_some_and(|card| card.kind != BgBackrowKind::Trap)
    };
    let ids = content.heroes.keys().chain(content.augments.keys());
    let unpicked = ids
        .map(|id| offer_name(content, id))
        .filter(|name| !heroes.iter().chain(&augments).any(|row| row.name == *name))
        .collect();
    let notes = || games.iter().flat_map(|game| &game.rounds);
    let fights: usize = notes().map(|note| note.fights).sum();
    let later = || {
        games
            .iter()
            .flat_map(|game| game.rounds.iter().skip(TIES_FROM - 1))
    };
    let mut weighed = Weighed::default();
    for game in &games {
        weighed.join(&game.weighed);
    }
    let shops: Vec<u64> = games.iter().flat_map(|game| &game.shops).copied().collect();
    let shop = args.time.then(|| Timing {
        shops: shops.len(),
        mean_micros: shops.iter().sum::<u64>() as f64 / shops.len().max(1) as f64 / 1000.0,
        worst_micros: shops.iter().max().copied().unwrap_or(0) as f64 / 1000.0,
    });
    let of_seats =
        |is: &dyn Fn(&Finish) -> bool| share(seats.iter().filter(|seat| is(seat)).count(), seats.len());
    let bought = |of: &dyn Fn(&Finish) -> u32| mean(seats.iter().map(|seat| f64::from(of(seat))));
    let late = late(&games);
    let mut report = Report {
        games: games.len(),
        seats: args.seats,
        average_rounds: mean(games.iter().map(|game| game.rounds.len() as f64)),
        longest_game: games.iter().map(|game| game.rounds.len()).max().unwrap_or(0),
        average_steps: mean(games.iter().map(|game| game.steps as f64)),
        fights,
        ties: share(notes().map(|note| note.ties).sum(), fights),
        later_ties: share(
            later().map(|note| note.ties).sum(),
            later().map(|note| note.fights).sum(),
        ),
        smaller: SmallerRow::of(&late.smaller),
        half: SmallerRow::of(&late.half),
        silent: share(notes().map(|note| note.silent).sum(), fights),
        longest_fight: games.iter().map(|game| game.longest).max().unwrap_or(0),
        capped: games.iter().flat_map(|game| game.capped.clone()).collect(),
        faults: faults.collect(),
        folded: if args.quick && args.gift.is_none() {
            // The sample counts only when its game ran the fold: `Game.folded` is set
            // in `play()` where the steps still exist, so skipping the fold empties this.
            let sampled = played
                .iter()
                .flatten()
                .any(|game| game.folded && game.seats.first().is_some_and(|seat| seat.game == args.from));
            sampled.then_some(args.from).into_iter().collect()
        } else {
            Vec::new()
        },
        unpicked,
        coverage: coverage(content, &games),
        comps: comps(&seats, args.seats, args.deal),
        pace: pace(&games),
        variety: variety(&games),
        backrow_use: BackrowUse {
            traps: of_seats(&|seat| seat.traps_bought > 0),
            traps_bought: bought(&|seat| seat.traps_bought),
            fields_bought: bought(&|seat| seat.fields_bought),
            spells_bought: bought(&|seat| seat.spells_bought),
            fields: share(
                winners
                    .iter()
                    .filter(|seat| seat.backrow.iter().any(lasting))
                    .count(),
                winners.len(),
            ),
            none: of_seats(&|seat| seat.traps_bought + seat.fields_bought == 0),
            behind: share(
                winners.iter().filter(|seat| seat.behind > 0).count(),
                winners.len(),
            ),
            won_behind: share(
                notes().map(|note| note.won_behind).sum(),
                notes().map(|note| note.won_late).sum(),
            ),
        },
        tribe_offers: {
            let shown = |of: &dyn Fn(&Finish) -> bool| {
                let those: Vec<_> = seats.iter().filter(|seat| of(seat)).collect();
                share(those.iter().filter(|seat| seat.tribal).count(), those.len())
            };
            TribeOffers {
                all: shown(&|_| true),
                kept: shown(&|seat| seat.swaps == 0),
                swapped: shown(&|seat| {
                    seat.swaps > 0 && seat.swaps == seat.augments.len() * BG_AUGMENT_OPTIONS
                }),
            }
        },
        rounds: by_round(&games),
        strengths: table(&|seat| vec![format!("strength {}", seat.strength)]),
        heroes,
        leans: table(&|seat| seat.lean.iter().map(|tribe| format!("{tribe:?}")).collect()),
        tribes: table(&|seat| main_tribe(seat).into_iter().collect()),
        augments,
        units,
        backrow: table(&|seat| {
            let names: BTreeSet<String> = seat.backrow.iter().cloned().collect();
            names.into_iter().collect()
        }),
        gifts,
        units_add: added(content, &weighed.units),
        backrow_adds: added(content, &weighed.backrow),
        tricks: trick_rows(content, &games),
        field_traps: spring_rows(content, &games),
        misses: Vec::new(),
        shop,
    };
    report.misses = missed(&report, &TARGETS, args.deal);
    report
}

fn print_comp(row: &CompRow, before: &str) {
    println!(
        "{:<62}{:>7}{:>7.2}{:>6.0}%{:>5.0}%{:>8}{:>6.2}",
        format!("{before}{}", row.name),
        row.seats,
        row.average_place,
        100.0 * row.top_half,
        100.0 * row.first,
        format!("{:+.2}", row.apart),
        row.error
    );
}

fn comp_heading(title: &str) {
    println!(
        "\n{title:<62}{:>7}{:>7}{:>7}{:>6}{:>8}{:>6}",
        "seats", "place", "top", "1st", "apart", "±"
    );
}

/// The cards and comps out of line, and what the bots cannot judge of them.
fn print_listed(comps: &Comps) {
    comp_heading("Out of line with seats of the same strength, tier and round");
    if comps.listed.is_empty() {
        println!("  nothing that chance does not explain");
    }
    let (cards, together) = comps
        .listed
        .split_at(comps.listed.partition_point(|one| one.row.kind.is_card()));
    for block in [cards, together] {
        for one in block.iter().take(COMP_ROWS) {
            print_comp(&one.row, if one.strong { "strong  " } else { "weak    " });
        }
        if block.len() > COMP_ROWS {
            println!("  and {} more in --json", block.len() - COMP_ROWS);
        }
    }
    for line in &comps.cannot_judge {
        println!("{line}");
    }
    println!();
}

fn print_together(rows: &[Together]) {
    if rows.iter().all(|row| row.all.is_none()) {
        return;
    }
    println!(
        "\n{TOGETHER} or more of a tribe against {BESIDE} of it, by place: below 0, keeping to it is better"
    );
    for row in rows {
        for (who, gap) in [("all", row.all), ("aiming at it", row.aiming)] {
            if let Some(gap) = gap {
                println!(
                    "  {:<12} {who:<12} {:>7} seats  {:+.2} against {:+.2}: {:+.2} ±{:.2}",
                    format!("{:?}", row.tribe),
                    gap.seats,
                    gap.many,
                    gap.few,
                    gap.apart,
                    gap.error
                );
            }
        }
    }
}

fn print_comps(comps: &Comps) {
    for (title, rows) in [
        ("Card, from its first round fielded", &comps.cards),
        ("Two Units", &comps.pairs),
        ("Three Units", &comps.threes),
        ("Unit with a backrow card", &comps.with_backrow),
    ] {
        if rows.is_empty() {
            continue;
        }
        comp_heading(title);
        let left_out = rows.len().saturating_sub(2 * COMP_ROWS);
        for (at, row) in rows.iter().enumerate() {
            if left_out > 0 && at == COMP_ROWS {
                println!("  {left_out} between, in --json");
            }
            if at < COMP_ROWS || at >= COMP_ROWS + left_out {
                print_comp(row, "");
            }
        }
    }
    if !comps.tribe_counts.is_empty() {
        comp_heading("Units of a tribe, over every round");
        for row in &comps.tribe_counts {
            print_comp(row, "");
        }
    }
    print_together(&comps.together);
    println!("\nA card or comp with under {COMP_SEATS_MIN} seats is left out.");
}

pub fn print(report: &Report) {
    println!(
        "battlegrounds sim: {} games of {} bots, {:.1} rounds a game (longest {}), {:.0} steps a game",
        report.games, report.seats, report.average_rounds, report.longest_game, report.average_steps
    );
    print_listed(&report.comps);
    println!(
        "{} fights, {:.1}% ties ({:.1}% from round {TIES_FROM} on), {:.1}% with no attack, the longest {} attacks",
        report.fights,
        100.0 * report.ties,
        100.0 * report.later_ties,
        100.0 * report.silent,
        report.longest_fight
    );
    for (row, what) in [(&report.smaller, "two thirds"), (&report.half, "half")] {
        println!(
            "From round {LATE_FROM}, a side with {what} of the other's stats or less wins {:.1}% (± {:.1}) and ties {:.1}% of {} fights",
            100.0 * row.won,
            100.0 * row.error,
            100.0 * row.tied,
            row.fights
        );
    }
    println!("{} fights hit the attack cap or got stuck", report.capped.len());
    for fight in &report.capped {
        println!("  {fight}");
    }
    let pace = &report.pace;
    println!(
        "The first seat is out in round {:.1}, before round {COMEBACK_ROUND} in {:.0}% of games; {:.0} minutes a game at most, {:.0} with shops at {:.0}% of their time; {:.0}% of combats cut to {BG_COMBAT_SECONDS_MAX} s, {:.0}% of fights at under {STEP_SECONDS} s a step",
        pace.first_out,
        100.0 * pace.out_early,
        pace.minutes_at_most,
        pace.minutes_likely,
        100.0 * SHOP_LIKELY,
        100.0 * pace.combats_cut,
        100.0 * pace.hurried
    );
    println!(
        "{:.0}% of the lower half at round {COMEBACK_ROUND} reach the top half, and {:.0}% of winners come from it",
        100.0 * pace.comebacks,
        100.0 * pace.winners_from_behind
    );
    let alike = &report.variety;
    println!(
        "A lobby's most taken hero is on {:.2} seats (over {ALIKE} in {:.1}% of lobbies), its augment on {:.2} (over {ALIKE} in {:.1}%), its commonest Unit on {:.2}; {:.1} different Units in the last warbands, two of which share {:.0}%",
        alike.hero_seats,
        100.0 * alike.heroes_alike,
        alike.augment_seats,
        100.0 * alike.augments_alike,
        alike.unit_seats,
        alike.units,
        100.0 * alike.warbands_shared
    );
    let tribal = &report.tribe_offers;
    println!(
        "{:.0}% of seats are shown a tribe augment: {:.0}% of those that swap nothing, {:.0}% of those that swap every option",
        100.0 * tribal.all,
        100.0 * tribal.kept,
        100.0 * tribal.swapped
    );
    let backrow = &report.backrow_use;
    println!(
        "{:.0}% of seats buy a Trap, {:.0}% of winners have a Field card, {:.1}% of seats never buy either; {:.1} Traps, {:.1} Field cards and {:.1} tavern spells bought a seat",
        100.0 * backrow.traps,
        100.0 * backrow.fields,
        100.0 * backrow.none,
        backrow.traps_bought,
        backrow.fields_bought,
        backrow.spells_bought
    );
    println!(
        "{:.0}% of winners end with a Unit in the backrow, and so do {:.0}% of the warbands that win a fight from tavern Tier {BEHIND_FROM} on",
        100.0 * backrow.behind,
        100.0 * backrow.won_behind
    );
    for row in &report.field_traps {
        println!(
            "Field Trap {} (tier {}) springs in {:.0}% of the {} combats it is set in",
            row.name,
            row.tier,
            100.0 * row.share,
            row.combats
        );
    }
    if let Some(shop) = &report.shop {
        println!(
            "{} shops of a bot, {:.1} µs each, the worst {:.1} µs",
            shop.shops, shop.mean_micros, shop.worst_micros
        );
    }
    println!(
        "\n{:<6}{:>8}{:>7}{:>7}{:>7}{:>8}{:>7}{:>8}{:>8}{:>7}{:>7}{:>6}{:>7}{:>9}{:>7}{:>6}",
        "Round",
        "reached",
        "alive",
        "tier",
        "Units",
        "stats",
        "ties",
        "silent",
        "damage",
        "steps",
        "secs",
        "out",
        "best",
        "smaller",
        "wins",
        "ties"
    );
    for row in &report.rounds {
        println!(
            "{:<6}{:>7.0}%{:>7.1}{:>7.2}{:>7.2}{:>8.1}{:>6.1}%{:>7.1}%{:>8.1}{:>7.1}{:>7.1}{:>6.2}{:>7.1}{:>9}{:>6.1}%{:>5.1}%",
            row.round,
            100.0 * row.reached,
            row.alive,
            row.tier,
            row.units,
            row.stats,
            100.0 * row.ties,
            100.0 * row.silent,
            row.damage,
            row.steps,
            row.combat_seconds,
            row.out,
            row.best,
            row.smaller_fights,
            100.0 * row.smaller_won,
            100.0 * row.smaller_tied
        );
    }
    for (title, rows) in [
        ("Strength", &report.strengths),
        ("Hero", &report.heroes),
        ("Tribe leaned to", &report.leans),
        ("Main tribe of the last warband", &report.tribes),
        ("Augment", &report.augments),
        ("Unit in the last warband", &report.units),
        ("Backrow of the last warband", &report.backrow),
        ("Gift", &report.gifts),
    ] {
        if rows.is_empty() {
            continue;
        }
        println!(
            "\n{title:<40}{:>8}{:>7}{:>7}{:>8}{:>6}{:>7}{:>6}{:>9}",
            "offered", "seats", "place", "evened", "±", "top", "1st", "winners"
        );
        for row in rows.iter().take(ROWS_MAX) {
            println!(
                "{:<40}{:>8}{:>7}{:>7.2}{:>8.2}{:>6.2}{:>6.0}%{:>5.0}%{:>9}",
                row.name,
                row.offered.map(|offered| offered.to_string()).unwrap_or_default(),
                row.seats,
                row.average_place,
                row.evened,
                row.error,
                100.0 * row.top_half,
                100.0 * row.first,
                row.on_winners
                    .map(|share| format!("{:.0}%", 100.0 * share))
                    .unwrap_or_default()
            );
        }
    }
    for (title, rows) in [
        ("What a Unit adds to a fight", &report.units_add),
        ("What a backrow card adds", &report.backrow_adds),
    ] {
        if rows.is_empty() {
            continue;
        }
        println!(
            "\n{title:<40}{:>5}{:>8}{:>8}{:>8}{:>7}{:>7}",
            "tier", "fights", "words", "damage", "±", "wins"
        );
        for row in rows {
            println!(
                "{:<40}{:>5}{:>8}{:>8.2}{:>8.2}{:>7.2}{:>6.1}%",
                row.name,
                row.tier,
                row.fights,
                row.words,
                row.damage,
                row.error,
                100.0 * row.won
            );
        }
    }
    if !report.tricks.is_empty() {
        println!(
            "\n{:<40}{:>5}{:>8}{:>8}{:>8}{:>7}{:>8}{:>7}{:>7}{:>8}{:>7}",
            "What a trick adds to the smaller side",
            "tier",
            "fights",
            "before",
            "wins",
            "±",
            "of half",
            "±",
            "ties",
            "had it",
            "lost"
        );
    }
    for row in &report.tricks {
        println!(
            "{:<40}{:>5}{:>8}{:>7.1}%{:>+7.1}%{:>7.1}{:>+7.1}%{:>7.1}{:>+6.1}%{:>8}{:>6.1}%",
            row.name,
            row.tier,
            row.fights,
            100.0 * row.before,
            100.0 * row.won,
            100.0 * row.error,
            100.0 * row.half,
            100.0 * row.half_error,
            100.0 * row.tied,
            row.had,
            100.0 * row.lost
        );
    }
    print_comps(&report.comps);
    if !report.unpicked.is_empty() {
        println!("\nNever picked: {}", report.unpicked.join(", "));
    }
    for line in coverage_lines(&report.coverage) {
        println!("{line}");
    }
    println!("\nTargets missed: {}", report.misses.len());
    for miss in &report.misses {
        println!("  {miss}");
    }
    for game in &report.folded {
        println!("Folded game {game}: its log folds back to its state");
    }
    for fault in &report.faults {
        println!("FAULT {fault}");
    }
}
