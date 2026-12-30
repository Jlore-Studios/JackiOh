//! Which cards, and which cards together, place seats better or worse than their like (#9955).
//!
//! A card counts once a seat, in the first round it was fielded, and a comp in the first round it stood whole. Its seat's
//! place is held against those of every seat alive in that round at the same strength and tavern tier. The round a seat
//! went out in would not do: that nearly is its place, and hides how a card got it there.

use std::collections::{BTreeMap, BTreeSet};

use jackioh_run::battlegrounds::{BG_TRIBES, BgTribe};
use jackioh_run::config::BG_LANES;
use serde::{Deserialize, Serialize};

use super::Finish;
use super::tables::MAIN_TRIBE;
use crate::sample_size::normal_quantile;

/// A row with fewer seats is left out.
pub const COMP_SEATS_MIN: u32 = 30;
/// The chance that luck alone puts anything on the short list, over every row it could pick.
const LUCK: f64 = 0.05;
/// The errors a comp is further out by than its best part, or that part is all there is to it.
const COMP_ADDS_ERRORS: f64 = 2.0;

pub const TOGETHER: usize = 4;
pub const BESIDE: usize = 2;

const CAVEAT: &str = "A card the bots play badly looks weak: a weak row is a question, a strong one better evidence. They take a Death, an aura or other words of a fight at a flat worth by tier, whatever they do.";
const CAVEAT_CHOSEN: &str = "Heroes and augments were the bots' own choice, which a comp may owe its place to: --deal takes it from them.";

/// A living seat's warband as a round's fights begin.
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct Stood {
    pub round: i32,
    pub tier: i32,
    pub units: Vec<String>,
    pub backrow: Vec<String>,
    pub tribes: BTreeMap<BgTribe, usize>,
}

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Unit,
    Backrow,
    Pair,
    Three,
    WithBackrow,
    Tribe,
}

impl Kind {
    pub fn is_card(self) -> bool {
        matches!(self, Kind::Unit | Kind::Backrow)
    }
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct CompRow {
    pub kind: Kind,
    pub name: String,
    pub seats: u32,
    pub average_place: f64,
    pub top_half: f64,
    pub first: f64,
    /// Its place less its like's: below 0 is better than they do.
    pub apart: f64,
    pub error: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Listed {
    pub strong: bool,
    #[serde(flatten)]
    pub row: CompRow,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Comps {
    /// What chance does not explain: the cards, then the comps, the surest and furthest out first.
    pub listed: Vec<Listed>,
    pub cannot_judge: Vec<&'static str>,
    pub cards: Vec<CompRow>,
    pub pairs: Vec<CompRow>,
    pub threes: Vec<CompRow>,
    pub with_backrow: Vec<CompRow>,
    /// Each tribe by how many of it stood, over every round.
    pub tribe_counts: Vec<CompRow>,
    pub together: Vec<Together>,
}

/// Whether a tribe pays for being kept to (#9965).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Together {
    pub tribe: BgTribe,
    pub all: Option<Gap>,
    /// The seats `--lean` sent after the tribe alone.
    pub aiming: Option<Gap>,
}

/// `TOGETHER` or more of a tribe against `BESIDE` of it, over every round, each against its like.
#[derive(Serialize, Clone, Copy, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Gap {
    /// Those that ever stood with `TOGETHER`.
    pub seats: u32,
    pub few: f64,
    pub many: f64,
    /// `many` less `few`: below 0, keeping to it places better.
    pub apart: f64,
    pub error: f64,
}

/// The cards of a comp, Units first; what it does not fill is empty.
type Key<'a> = (Kind, [&'a str; 3]);
/// A bot's strength, its tavern tier and the round.
type Like = (usize, i32, i32);

/// The final places of the seats alike in one round.
#[derive(Default)]
struct Cell {
    seats: f64,
    sum: f64,
    squares: f64,
}

impl Cell {
    fn mean(&self) -> f64 {
        self.sum / self.seats
    }

    fn variance(&self) -> f64 {
        ((self.squares - self.sum * self.sum / self.seats) / (self.seats - 1.0)).max(0.0)
    }
}

struct Cells(BTreeMap<Like, Cell>);

impl Cells {
    fn of(seats: &[&Finish]) -> Cells {
        let mut cells: BTreeMap<Like, Cell> = BTreeMap::new();
        for seat in seats {
            let place = f64::from(seat.place);
            for stood in &seat.warbands {
                let cell = cells.entry((seat.strength, stood.tier, stood.round)).or_default();
                cell.seats += 1.0;
                cell.sum += place;
                cell.squares += place * place;
            }
        }
        Cells(cells)
    }

    /// The seats like `seat` in that round; none where it is alone.
    fn like(&self, seat: &Finish, stood: &Stood) -> Option<&Cell> {
        let cell = self.0.get(&(seat.strength, stood.tier, stood.round))?;
        (cell.seats > 1.0).then_some(cell)
    }
}

#[derive(Default)]
struct Tally {
    seats: u32,
    places: f64,
    top: u32,
    first: u32,
    apart: f64,
    variance: f64,
}

impl Tally {
    fn seat(&mut self, place: i32, half: i32) {
        self.seats += 1;
        self.places += f64::from(place);
        self.top += u32::from(place <= half);
        self.first += u32::from(place == 1);
    }

    fn row(&self, kind: Kind, name: String, over: f64) -> CompRow {
        let seats = f64::from(self.seats);
        CompRow {
            kind,
            name,
            seats: self.seats,
            average_place: self.places / seats,
            top_half: f64::from(self.top) / seats,
            first: f64::from(self.first) / seats,
            apart: self.apart / over,
            error: self.variance.sqrt() / over,
        }
    }
}

/// Every card and comp of a warband.
fn keys<'a>(stood: &'a Stood) -> Vec<Key<'a>> {
    let distinct = |names: &'a [String]| -> Vec<&'a str> {
        let names: BTreeSet<&str> = names.iter().map(String::as_str).collect();
        names.into_iter().collect()
    };
    let (units, backrow) = (distinct(&stood.units), distinct(&stood.backrow));
    let mut keys: Vec<Key<'a>> = backrow
        .iter()
        .map(|card| (Kind::Backrow, [*card, "", ""]))
        .collect();
    for (at, one) in units.iter().enumerate() {
        keys.push((Kind::Unit, [one, "", ""]));
        keys.extend(backrow.iter().map(|card| (Kind::WithBackrow, [*one, *card, ""])));
        for (next, two) in units.iter().enumerate().skip(at + 1) {
            keys.push((Kind::Pair, [one, two, ""]));
            keys.extend(
                units[next + 1..]
                    .iter()
                    .map(|three| (Kind::Three, [*one, *two, *three])),
            );
        }
    }
    keys
}

/// Every smaller card or comp inside one.
fn parts<'a>((kind, [a, b, c]): Key<'a>) -> Vec<Key<'a>> {
    let unit = |name| (Kind::Unit, [name, "", ""]);
    let pair = |one, two| (Kind::Pair, [one, two, ""]);
    match kind {
        Kind::Pair => vec![unit(a), unit(b)],
        Kind::Three => vec![unit(a), unit(b), unit(c), pair(a, b), pair(a, c), pair(b, c)],
        Kind::WithBackrow => vec![unit(a), (Kind::Backrow, [b, "", ""])],
        Kind::Unit | Kind::Backrow | Kind::Tribe => Vec::new(),
    }
}

fn by_card<'a>(seats: &[&'a Finish], cells: &Cells, half: i32) -> BTreeMap<Key<'a>, CompRow> {
    let mut tallies: BTreeMap<Key<'a>, Tally> = BTreeMap::new();
    for seat in seats {
        let mut had = BTreeSet::new();
        for stood in &seat.warbands {
            let Some(like) = cells.like(seat, stood) else {
                continue;
            };
            for key in keys(stood) {
                if had.insert(key) {
                    let tally = tallies.entry(key).or_default();
                    tally.seat(seat.place, half);
                    tally.apart += f64::from(seat.place) - like.mean();
                    tally.variance += like.variance();
                }
            }
        }
    }
    let enough = tallies
        .into_iter()
        .filter(|(_, tally)| tally.seats >= COMP_SEATS_MIN);
    enough
        .map(|(key, tally)| {
            let named: Vec<&str> = key.1.into_iter().filter(|name| !name.is_empty()).collect();
            (key, tally.row(key.0, named.join(" + "), f64::from(tally.seats)))
        })
        .collect()
}

/// Every round a seat lived counts here, since a tribe comes and goes; a seat's rounds share its place, so they err
/// together.
fn by_tribe(seats: &[&Finish], cells: &Cells, half: i32) -> Vec<(usize, CompRow)> {
    let mut rows = Vec::new();
    for tribe in BG_TRIBES {
        for count in 0..=BG_LANES {
            let mut tally = Tally::default();
            let mut rounds = 0.0;
            for seat in seats {
                let of = |stood: &&Stood| stood.tribes.get(&tribe).copied().unwrap_or(0) == count;
                let held = seat.warbands.iter().filter(of);
                let apart: Vec<f64> = held
                    .filter_map(|stood| Some(f64::from(seat.place) - cells.like(seat, stood)?.mean()))
                    .collect();
                if apart.is_empty() {
                    continue;
                }
                let sum: f64 = apart.iter().sum();
                tally.seat(seat.place, half);
                tally.apart += sum;
                tally.variance += sum * sum;
                rounds += apart.len() as f64;
            }
            if tally.seats >= COMP_SEATS_MIN {
                rows.push((
                    count,
                    tally.row(Kind::Tribe, format!("{count} {tribe:?}"), rounds),
                ));
            }
        }
    }
    rows
}

/// One seat's rounds at one side of a `Gap`: how many, and the sum of how far its place is from its like's.
type Rounds = (f64, f64);

fn gap<'a>(seats: impl Iterator<Item = &'a &'a Finish>, cells: &Cells, tribe: BgTribe) -> Option<Gap> {
    let rounds = |seat: &Finish, on: &dyn Fn(usize) -> bool| -> Rounds {
        let held = seat
            .warbands
            .iter()
            .filter(|stood| on(stood.tribes.get(&tribe).copied().unwrap_or(0)));
        let apart = held.filter_map(|stood| Some(f64::from(seat.place) - cells.like(seat, stood)?.mean()));
        apart.fold((0.0, 0.0), |(rounds, sum), one| (rounds + 1.0, sum + one))
    };
    let told: Vec<[Rounds; 2]> = seats
        .map(|seat| {
            [
                rounds(seat, &|count| count == BESIDE),
                rounds(seat, &|count| count >= TOGETHER),
            ]
        })
        .collect();
    let stood = |side: usize| told.iter().filter(|seat| seat[side].0 > 0.0).count() as u32;
    if stood(0).min(stood(1)) < COMP_SEATS_MIN {
        return None;
    }
    let total = |side: usize| {
        told.iter().fold((0.0, 0.0), |sum, seat| {
            (sum.0 + seat[side].0, sum.1 + seat[side].1)
        })
    };
    let of = [total(0), total(1)];
    let [few, many] = of.map(|(rounds, sum)| sum / rounds);
    // A seat may have rounds on both sides, which err together.
    let pull = |seat: &[Rounds; 2]| {
        let side = |at: usize, mean: f64| (seat[at].1 - mean * seat[at].0) / of[at].0;
        side(1, many) - side(0, few)
    };
    Some(Gap {
        seats: stood(1),
        few,
        many,
        apart: many - few,
        error: told.iter().map(|seat| pull(seat).powi(2)).sum::<f64>().sqrt(),
    })
}

fn together(seats: &[&Finish], cells: &Cells) -> Vec<Together> {
    let of = |tribe| Together {
        tribe,
        all: gap(seats.iter(), cells, tribe),
        aiming: gap(seats.iter().filter(|seat| seat.lean == Some(tribe)), cells, tribe),
    };
    BG_TRIBES.map(of).into()
}

pub fn comps(seats: &[&Finish], of: usize, dealt: bool) -> Comps {
    let half = (of / 2) as i32;
    let cells = Cells::of(seats);
    let cards = by_card(seats, &cells, half);
    let tribes = by_tribe(seats, &cells, half);
    let main = || {
        tribes
            .iter()
            .filter(|(count, _)| *count >= MAIN_TRIBE)
            .map(|(_, row)| row)
    };
    let tried = (cards.len() + main().count()).max(1);
    let errors = normal_quantile(1.0 - LUCK / 2.0 / tried as f64);
    let past = |row: &CompRow| row.apart.abs() - errors * row.error;
    let adds = |key: &Key<'_>, row: &CompRow| {
        let side = row.apart.signum();
        parts(*key)
            .iter()
            .filter_map(|part| cards.get(part))
            .all(|part| side * (row.apart - part.apart) > COMP_ADDS_ERRORS * row.error)
    };
    let mut listed: Vec<&CompRow> = cards
        .iter()
        .filter(|(key, row)| past(row) > 0.0 && adds(key, row))
        .map(|(_, row)| row)
        .chain(main().filter(|row| past(row) > 0.0))
        .collect();
    listed.sort_by(|a, b| {
        let cards_first = b.kind.is_card().cmp(&a.kind.is_card());
        cards_first.then(past(b).total_cmp(&past(a)))
    });
    let listed = listed
        .into_iter()
        .map(|row| Listed {
            strong: row.apart < 0.0,
            row: row.clone(),
        })
        .collect();
    let table = |is: &dyn Fn(Kind) -> bool| {
        let mut rows: Vec<CompRow> = cards.values().filter(|row| is(row.kind)).cloned().collect();
        rows.sort_by(|a, b| a.apart.total_cmp(&b.apart));
        rows
    };
    Comps {
        listed,
        cannot_judge: if dealt {
            vec![CAVEAT]
        } else {
            vec![CAVEAT, CAVEAT_CHOSEN]
        },
        cards: table(&Kind::is_card),
        pairs: table(&|kind| kind == Kind::Pair),
        threes: table(&|kind| kind == Kind::Three),
        with_backrow: table(&|kind| kind == Kind::WithBackrow),
        tribe_counts: tribes.into_iter().map(|(_, row)| row).collect(),
        together: together(seats, &cells),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A seat placed `place` with these Units in each round from the first, all at `tier`.
    fn seat(place: i32, tier: i32, rounds: &[&[&str]]) -> Finish {
        let warbands = (1..).zip(rounds).map(|(round, units)| Stood {
            round,
            tier,
            units: units.iter().map(|name| name.to_string()).collect(),
            ..Stood::default()
        });
        Finish {
            place,
            warbands: warbands.collect(),
            ..Finish::default()
        }
    }

    fn told(seats: &[Finish]) -> Comps {
        comps(&seats.iter().collect::<Vec<_>>(), 8, true)
    }

    fn row<'a>(rows: &'a [CompRow], name: &str) -> &'a CompRow {
        rows.iter().find(|row| row.name == name).expect("it has a row")
    }

    fn listed(comps: &Comps) -> Vec<(&str, bool)> {
        comps
            .listed
            .iter()
            .map(|one| (one.row.name.as_str(), one.strong))
            .collect()
    }

    #[test]
    fn a_card_is_measured_against_seats_of_its_tier_and_round() {
        let mut seats = Vec::new();
        for place in (1..=4).cycle().take(80) {
            seats.push(seat(place, 6, &[&["Late"]]));
            seats.push(seat(place, 6, &[&["Other"]]));
            seats.push(seat(place + 4, 2, &[&["Early"]]));
        }
        let comps = told(&seats);
        for name in ["Late", "Early"] {
            assert_eq!(row(&comps.cards, name).apart, 0.0, "{name}");
        }
        assert_eq!(row(&comps.cards, "Late").average_place, 2.5);
        assert_eq!(listed(&comps), []);
    }

    #[test]
    fn a_comp_counts_from_the_round_it_stood_whole() {
        let mut seats = Vec::new();
        for _ in 0..40 {
            seats.push(seat(1, 1, &[&["A", "A"], &["B", "A"], &["A", "B"]]));
            seats.push(seat(3, 1, &[&["C"], &["C"]]));
            seats.push(seat(8, 1, &[&["C"]]));
        }
        let comps = told(&seats);
        let pair = row(&comps.pairs, "A + B");
        assert_eq!((pair.seats, pair.apart), (40, -1.0));
        assert_eq!(
            (row(&comps.cards, "A").seats, row(&comps.cards, "A").apart),
            (40, -3.0)
        );
    }

    #[test]
    fn a_pair_always_first_still_has_an_error() {
        let mut seats: Vec<Finish> = (0..40).map(|_| seat(1, 1, &[&["A", "B"]])).collect();
        seats.extend((0..80).map(|at| seat(at % 7 + 2, 1, &[&["C"]])));
        let comps = told(&seats);
        let pair = row(&comps.pairs, "A + B");
        assert_eq!((pair.first, pair.top_half), (1.0, 1.0));
        assert!(pair.error > 0.2, "{}", pair.error);
    }

    #[test]
    fn a_pair_no_better_than_its_best_card_is_not_listed() {
        let mut seats = Vec::new();
        for at in 0..400 {
            let with: &[&str] = if at % 2 == 0 {
                &["Strong", "Plain"]
            } else {
                &["Strong"]
            };
            seats.push(seat(at / 2 % 3 + 1, 1, &[with]));
            seats.push(seat(
                at / 2 % 5 + 4,
                1,
                &[if at % 2 == 0 { &["Plain"] } else { &["Weak"] }],
            ));
        }
        let comps = told(&seats);
        let names = listed(&comps);
        assert_eq!(names[0], ("Strong", true));
        assert!(names.contains(&("Weak", false)));
        assert!(row(&comps.pairs, "Plain + Strong").apart < -1.0);
        assert!(!names.iter().any(|(name, _)| name.contains('+')), "{names:?}");
    }

    #[test]
    fn a_pair_better_than_either_card_is_listed_after_the_cards() {
        let mut seats = Vec::new();
        for at in 0..400 {
            seats.push(seat(at % 2 + 1, 1, &[&["A", "B"]]));
            for alone in ["A", "B"] {
                seats.push(seat(at % 4 + 4, 1, &[&[alone]]));
            }
            seats.push(seat(at % 2 + 7, 1, &[&["Weak"]]));
        }
        let comps = told(&seats);
        assert_eq!(listed(&comps).last(), Some(&("A + B", true)));
        assert!(comps.listed[0].row.kind.is_card());
    }

    #[test]
    fn a_tribe_has_a_row_for_each_count_it_was_fielded_at() {
        let mut seats = Vec::new();
        for _ in 0..40 {
            for count in 0..=BG_LANES {
                let mut one = seat(count as i32 + 1, 1, &[&[], &[]]);
                for stood in &mut one.warbands {
                    stood.tribes.insert(BgTribe::Fleet, count);
                }
                seats.push(one);
            }
        }
        let comps = told(&seats);
        let fleet = comps
            .tribe_counts
            .iter()
            .filter(|row| row.name.ends_with("Fleet"));
        let fleet: Vec<_> = fleet
            .map(|row| (row.name.as_str(), row.seats, row.apart))
            .collect();
        let expected = [-2.5, -1.5, -0.5, 0.5, 1.5, 2.5];
        assert_eq!(fleet.len(), expected.len());
        for ((at, (name, seats, apart)), expected) in fleet.into_iter().enumerate().zip(expected) {
            assert_eq!(
                (name, seats, apart),
                (format!("{at} Fleet").as_str(), 40, expected)
            );
        }
        assert!(listed(&comps).contains(&("5 Fleet", false)));
    }

    #[test]
    fn a_tribe_kept_to_is_held_against_two_of_it() {
        let mut seats = Vec::new();
        for at in 0..160 {
            let aims = at % 2 == 0;
            // Those who aim at it place 3 with five and 5 with two, the others 6 either way.
            for (count, place) in [(BESIDE, 5), (TOGETHER + 1, 3)] {
                let mut one = seat(if aims { place } else { 6 }, 1, &[&[], &[]]);
                one.lean = Some(if aims { BgTribe::Beast } else { BgTribe::Human });
                for stood in &mut one.warbands {
                    stood.tribes.insert(BgTribe::Beast, count);
                }
                seats.push(one);
            }
        }
        let comps = told(&seats);
        let beast = comps
            .together
            .iter()
            .find(|row| row.tribe == BgTribe::Beast)
            .expect("a row");
        let (all, aiming) = (beast.all.expect("all"), beast.aiming.expect("aiming"));
        assert_eq!((all.seats, all.apart), (160, -1.0));
        assert_eq!((aiming.seats, aiming.apart, aiming.error), (80, -2.0, 0.0));
        assert!((0.05..0.3).contains(&all.error), "{}", all.error);
        let fleet = comps
            .together
            .iter()
            .find(|row| row.tribe == BgTribe::Fleet)
            .expect("a row");
        assert!(fleet.all.is_none(), "nobody stood with it");
    }
}
