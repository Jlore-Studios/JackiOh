//! What the balance pass holds a simulation to (#9264): the numbers it tunes towards, and which of them a report misses.
//! The wider ones, `DAILY`, are the daily check's: a fixed set of seeds has to stay inside them (R9264004).
//!
//! Two runs answer them. The bots' own choices say how a game goes and how alike its seats are; what a tribe, a hero
//! or an augment is worth is read from `--deal --lean 80`, where no bot chose it for being good.

use super::comps::{BESIDE, TOGETHER};
use super::tables::{Report, Row};

/// The widest a report may be of each thing the mode is tuned for.
pub struct Targets {
    /// Rounds a game.
    pub rounds: (f64, f64),
    /// How far from the middle the average place is of the seats that lean to a tribe.
    pub tribe: f64,
    /// The least share of the last warbands with a main tribe that are of each.
    pub met: f64,
    /// How far `TOGETHER` or more of a tribe may place behind `BESIDE` of it, for those who aim at the tribe (R9957000).
    pub kept: f64,
    /// The least and the most often the last warbands of a tribe win, in even shares of a lobby (R9957000).
    pub won: (f64, f64),
    /// What `kept` and `won` may be missed by, in standard errors.
    pub comp_errors: f64,
    /// A hero's.
    pub hero: f64,
    /// An augment's, from the middle of those of its tier picked on its round.
    pub augment: f64,
    /// Seats shown a tribe augment in their game, whether or not they swap (R9949001).
    pub tribal: f64,
    /// The share of the winning warbands of its tavern tier a Unit is on.
    pub unit: f64,
    /// Fights with no winner, from round `TIES_FROM` on.
    pub ties: f64,
    /// Seats that bought a Trap.
    pub traps: f64,
    /// Winning warbands with a Field Spell or a Field Trap.
    pub fields: f64,
    /// The combats it is set in that each Field Trap springs in (R9947000).
    pub springs: f64,
    /// Lobbies in which more than `ALIKE` seats took the same hero, and the same augment.
    pub alike: f64,
    /// What a row may miss its target by, in standard errors.
    pub errors: f64,
}

/// The first round whose ties count (R9969000). On round 1's gold everyone buys one Unit, and two equal
/// Units kill each other: a third of those fights tie, which hurts nobody. The report still shows that share.
pub const TIES_FROM: usize = 2;
/// The seats of a lobby that may take the same hero or augment before it looks dealt by one hand.
///
/// Three cannot be asked for: a seat holds 3 of 36 augments, so even dealt at random 46% of lobbies have one on more.
pub const ALIKE: usize = 4;
/// How much the bots like the tribe they were dealt when a tribe is measured: they aim at it, and take the rest too.
#[cfg(test)]
pub const LEAN: i32 = 80;
/// A row with fewer seats says nothing yet, nor do the tribes' shares of fewer last warbands.
pub const SEATS_MIN: u32 = 200;
/// A Field Trap set in fewer combats says nothing yet.
pub const COMBATS_MIN: u32 = 100;

pub const TARGETS: Targets = Targets {
    rounds: (11.0, 15.0),
    tribe: 0.4,
    met: 0.1,
    kept: 0.0,
    won: (2.0 / 3.0, 1.5),
    comp_errors: 0.0,
    hero: 0.6,
    augment: 0.7,
    tribal: 1.0 / 3.0,
    unit: 0.5,
    ties: 0.08,
    traps: 0.5,
    fields: 0.5,
    springs: 0.5,
    alike: 0.15,
    errors: 2.0,
};

/// R9956001: the most places a card may finish better than its like, and two or three together, by more than `errors`
/// standard errors, where heroes, augments and tribes were dealt. A weak one is held to nothing: the bots may play it badly.
pub const CARD_APART: f64 = 0.6;
pub const COMP_APART: f64 = 0.9;

/// Wide enough that chance alone does not cross them in 400 lobbies, and tight enough that a card gone wrong does.
#[cfg(test)]
pub const DAILY: Targets = Targets {
    rounds: (11.0, 16.0),
    tribe: 0.6,
    met: 0.05,
    kept: 0.1,
    won: (0.5, 2.0),
    comp_errors: 3.0,
    hero: 0.8,
    augment: 0.9,
    tribal: 0.4,
    unit: 0.6,
    ties: 0.1,
    traps: 0.5,
    fields: 0.5,
    springs: 0.5,
    alike: 0.3,
    errors: 3.0,
};

/// The rows further than `most` from the middle, by more than `errors` standard errors.
fn astray(what: &str, rows: &[Row], middle: f64, most: f64, errors: f64) -> Vec<String> {
    rows.iter()
        .filter(|row| row.seats >= SEATS_MIN)
        .filter(|row| (row.evened - middle).abs() - errors * row.error > most)
        .map(|row| {
            let name = &row.name;
            format!(
                "{what} {name}: {:+.2} from the middle, {most} at most",
                row.evened - middle
            )
        })
        .collect()
}

/// Each target `report` misses, in words, what it is of before the last colon: of what was dealt if it was, else of how the bots' own games go.
pub fn missed(report: &Report, targets: &Targets, dealt: bool) -> Vec<String> {
    if dealt {
        missed_dealt(report, targets)
    } else {
        missed_own(report, targets)
    }
}

/// What a tribe, a hero and an augment are worth.
pub fn missed_dealt(report: &Report, targets: &Targets) -> Vec<String> {
    let middle = (report.seats as f64 + 1.0) / 2.0;
    let of = |what: &str, rows: &[Row], most: f64| astray(what, rows, middle, most, targets.errors);
    let offers = &report.tribe_offers;
    let shown = offers.all.max(offers.kept).max(offers.swapped);
    let told = report.games * report.seats;
    let tribal = (told >= SEATS_MIN as usize && shown > targets.tribal).then(|| {
        let most = 100.0 * targets.tribal;
        format!(
            "seats shown a tribe augment: {:.1}%, {most:.0}% at most",
            100.0 * shown
        )
    });
    let kept = report.comps.together.iter().filter_map(|row| {
        let gap = row.aiming.filter(|gap| gap.seats >= SEATS_MIN)?;
        (gap.apart - targets.comp_errors * gap.error >= targets.kept).then(|| {
            format!(
                "{TOGETHER} or more {:?} against {BESIDE}: {:+.2} places, below {} at most",
                row.tribe, gap.apart, targets.kept
            )
        })
    });
    [
        tribal.into_iter().collect(),
        kept.collect(),
        of("tribe", &report.leans, targets.tribe),
        of("hero", &report.heroes, targets.hero),
        of("augment", &report.augments, targets.augment),
    ]
    .concat()
}

/// How a game goes, how alike its seats are, and what they buy and win with.
pub fn missed_own(report: &Report, targets: &Targets) -> Vec<String> {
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
        format!("rounds a game: {rounds:.1}, {least} to {most}"),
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
        most_of(
            &format!("fights tied from round {TIES_FROM} on"),
            report.later_ties,
            targets.ties,
        ),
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
    for row in report.field_traps.iter().filter(|row| row.combats >= COMBATS_MIN) {
        let what = format!("combats {} springs in", row.name);
        let (stands, miss) = least_of(&what, row.share, targets.springs);
        hold(stands, miss);
    }
    let told: u32 = report.tribes.iter().map(|row| row.seats).sum();
    for row in report.tribes.iter().filter(|_| told >= SEATS_MIN) {
        let (stands, miss) = least_of(
            &format!("last warbands of {}", row.name),
            f64::from(row.seats) / f64::from(told),
            targets.met,
        );
        if !stands {
            misses.push(miss);
        }
    }
    for row in report.tribes.iter().filter(|row| row.seats >= SEATS_MIN) {
        let even = 1.0 / report.seats as f64;
        let [least, most] = [(targets.won.0, -1.0), (targets.won.1, 1.0)].map(|(line, side)| {
            let share = line * even;
            let error = (share * (1.0 - share) / f64::from(row.seats)).sqrt();
            share + side * targets.comp_errors * error
        });
        if !(least..=most).contains(&row.first) {
            misses.push(format!(
                "games won by a last warband of {}: {:.1}%, {:.1}% to {:.1}%",
                row.name,
                100.0 * row.first,
                100.0 * least,
                100.0 * most
            ));
        }
    }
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
