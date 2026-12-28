//! What the balance pass holds a simulation to (#9264): the numbers it tunes towards, and which of them a report misses.
//! The wider ones, `DAILY`, are the daily check's: a fixed set of seeds has to stay inside them.

use super::tables::{Report, Row};

/// The widest a report may be of each thing the mode is tuned for.
pub struct Targets {
    /// Rounds a game.
    pub rounds: (f64, f64),
    /// How far from the middle the average place is of the seats that lean to a tribe.
    pub tribe: f64,
    /// The least share of the last warbands with a main tribe that are of each.
    pub met: f64,
    /// A hero's.
    pub hero: f64,
    /// An augment's, from the middle of those of its tier picked on its round.
    pub augment: f64,
    /// The share of the winning warbands of its tavern tier a Unit is on.
    pub unit: f64,
    /// Fights with no winner.
    pub ties: f64,
    /// Seats that bought a Trap.
    pub traps: f64,
    /// Winning warbands with a Field Spell or a Field Trap.
    pub fields: f64,
    /// Lobbies in which more than `ALIKE` seats took the same hero, and the same augment.
    pub alike: f64,
}

/// The seats of a lobby that may take the same hero or augment before it looks dealt by one hand.
pub const ALIKE: usize = 3;
/// A row with fewer seats says nothing yet.
pub const SEATS_MIN: u32 = 200;

pub const TARGETS: Targets = Targets {
    rounds: (11.0, 15.0),
    tribe: 0.4,
    met: 0.1,
    hero: 0.6,
    augment: 0.7,
    unit: 0.5,
    ties: 0.08,
    traps: 0.5,
    fields: 0.5,
    alike: 0.1,
};

/// The rows further than `most` from the middle, by more than two standard errors.
fn astray(what: &str, rows: &[Row], middle: f64, most: f64) -> Vec<String> {
    rows.iter()
        .filter(|row| row.seats >= SEATS_MIN)
        .filter(|row| (row.evened - middle).abs() - 2.0 * row.error > most)
        .map(|row| {
            let name = &row.name;
            format!(
                "{what} {name}: {:+.2} from the middle, {most} at most",
                row.evened - middle
            )
        })
        .collect()
}

/// Each target `report` misses, in words.
pub fn missed(report: &Report, targets: &Targets) -> Vec<String> {
    let middle = (report.seats as f64 + 1.0) / 2.0;
    let mut misses = Vec::new();
    let mut hold = |stands: bool, miss: String| {
        if !stands {
            misses.push(miss);
        }
    };
    let (least, most) = targets.rounds;
    let rounds = report.average_rounds;
    hold(
        (least..=most).contains(&rounds),
        format!("{rounds:.1} rounds a game, {least} to {most}"),
    );
    let most_of = |what: &str, share: f64, most: f64| {
        (
            share <= most,
            format!("{what}: {:.1}%, {:.0}% at most", 100.0 * share, 100.0 * most),
        )
    };
    let least_of = |what: &str, share: f64, least: f64| {
        (
            share >= least,
            format!("{what}: {:.1}%, {:.0}% at least", 100.0 * share, 100.0 * least),
        )
    };
    for (stands, miss) in [
        most_of("fights tied", report.ties, targets.ties),
        least_of(
            "seats that bought a Trap",
            report.backrow_use.traps,
            targets.traps,
        ),
        least_of(
            "winners with a Field card",
            report.backrow_use.fields,
            targets.fields,
        ),
        most_of(
            "lobbies with one hero too often",
            report.variety.heroes_alike,
            targets.alike,
        ),
        most_of(
            "lobbies with one augment too often",
            report.variety.augments_alike,
            targets.alike,
        ),
    ] {
        hold(stands, miss);
    }
    let told: u32 = report.tribes.iter().map(|row| row.seats).sum();
    for row in &report.tribes {
        let (stands, miss) = least_of(
            &format!("last warbands of {}", row.name),
            f64::from(row.seats) / f64::from(told.max(1)),
            targets.met,
        );
        if !stands {
            misses.push(miss);
        }
    }
    misses.extend(astray("tribe", &report.leans, middle, targets.tribe));
    misses.extend(astray("hero", &report.heroes, middle, targets.hero));
    misses.extend(astray("augment", &report.augments, middle, targets.augment));
    let common = report.units.iter().filter_map(|row| Some((row, row.on_winners?)));
    misses.extend(
        common
            .filter(|(_, share)| *share > targets.unit)
            .map(|(row, share)| {
                format!(
                    "Unit {}: on {:.0}% of winning warbands of its tier",
                    row.name,
                    100.0 * share
                )
            }),
    );
    misses
}
