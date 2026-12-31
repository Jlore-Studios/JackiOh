//! Does the smaller warband ever win (R9966000)? Each fight by the Attack and Health its two sides field, gains and
//! backrow Units included: how often a side with far less of it wins, and how often it ties.

use jackioh_engine::wire::{AttackHealth, PLAYER_IDS, PlayerId, Winner};
use jackioh_run::battlegrounds::combat::{CombatInput, WarbandUnit};
use serde::{Deserialize, Serialize};

use super::Game;

/// The most of the other side's stats a clearly smaller side has, and one that is hopelessly smaller: over, under.
const SMALLER: (i32, i32) = (2, 3);
const HALF: (i32, i32) = (1, 2);
/// The first round the target is for: before it a gain or two makes a side twice the other.
pub const LATE_FROM: usize = 6;

/// Fights one side of which is far smaller.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Lopsided {
    pub fights: usize,
    /// Those the smaller side won, and those nobody did.
    pub won: usize,
    pub tied: usize,
}

impl Lopsided {
    fn note(&mut self, smaller: PlayerId, winner: Winner) {
        self.fights += 1;
        self.won += usize::from(winner == won_by(smaller));
        self.tied += usize::from(winner == Winner::Draw);
    }

    pub fn join(&mut self, other: &Lopsided) {
        self.fights += other.fights;
        self.won += other.won;
        self.tied += other.tied;
    }

    fn of(&self, count: usize) -> f64 {
        count as f64 / self.fights.max(1) as f64
    }

    pub fn won_share(&self) -> f64 {
        self.of(self.won)
    }

    pub fn tied_share(&self) -> f64 {
        self.of(self.tied)
    }

    /// The standard error of `won_share`.
    pub fn error(&self) -> f64 {
        let share = self.won_share();
        (share * (1.0 - share) / self.fights.max(1) as f64).sqrt()
    }
}

/// A round's fights with a side at two thirds of the other's stats or under, and those of them at half or under.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Sizes {
    pub smaller: Lopsided,
    pub half: Lopsided,
    /// All fights, and over both sides of them the Attack and Health of the best Unit.
    pub fights: usize,
    pub best: i32,
}

impl Sizes {
    pub fn note(&mut self, input: &CombatInput, winner: Winner) {
        self.fights += 1;
        self.best += PLAYER_IDS.iter().map(|side| best_of(input, *side)).sum::<i32>();
        let [ours, theirs] = PLAYER_IDS.map(|side| size_of(input, side));
        for (band, into) in [(SMALLER, &mut self.smaller), (HALF, &mut self.half)] {
            if let Some(side) = smaller_side(ours, theirs, band) {
                into.note(side, winner);
            }
        }
    }

    pub fn join(&mut self, other: &Sizes) {
        self.smaller.join(&other.smaller);
        self.half.join(&other.half);
        self.fights += other.fights;
        self.best += other.best;
    }

    /// The Attack and Health of a side's best Unit.
    pub fn mean_best(&self) -> f64 {
        f64::from(self.best) / (2 * self.fights).max(1) as f64
    }
}

/// Every game's fights from round `LATE_FROM`.
pub fn late(games: &[&Game]) -> Sizes {
    let mut all = Sizes::default();
    let rounds = games
        .iter()
        .flat_map(|game| game.rounds.iter().skip(LATE_FROM - 1));
    rounds.for_each(|note| all.join(&note.sizes));
    all
}

pub fn won_by(side: PlayerId) -> Winner {
    match side {
        PlayerId::P1 => Winner::P1,
        PlayerId::P2 => Winner::P2,
    }
}

/// What a fielded Unit starts the fight with, its lanes' and its side's auras apart.
pub fn stats_of(input: &CombatInput, unit: &WarbandUnit) -> i32 {
    let numbers = input.numbers.get(&unit.card);
    let face = numbers.map(|faces| if unit.radiant { faces.radiant } else { faces.base });
    let sum = |stats: AttackHealth| stats.attack + stats.health;
    unit.stats.or(face).map_or(0, sum) + unit.buffs.map_or(0, sum)
}

fn size_of(input: &CombatInput, side: PlayerId) -> i32 {
    let units = &input.side(side).units;
    units.iter().map(|unit| stats_of(input, unit)).sum()
}

fn best_of(input: &CombatInput, side: PlayerId) -> i32 {
    let units = &input.side(side).units;
    units.iter().map(|unit| stats_of(input, unit)).max().unwrap_or(0)
}

/// The side with at most `most.0 / most.1` of the other's stats, if it fields anything.
fn smaller_side(ours: i32, theirs: i32, most: (i32, i32)) -> Option<PlayerId> {
    let (small, big, side) = if ours <= theirs {
        (ours, theirs, PlayerId::P1)
    } else {
        (theirs, ours, PlayerId::P2)
    };
    (small > 0 && small * most.1 <= big * most.0).then_some(side)
}

/// The clearly smaller side of `input`.
pub fn underdog(input: &CombatInput) -> Option<PlayerId> {
    let [ours, theirs] = PLAYER_IDS.map(|side| size_of(input, side));
    smaller_side(ours, theirs, SMALLER)
}

/// Whether the clearly smaller side has at most half.
pub fn is_half(input: &CombatInput) -> bool {
    let [ours, theirs] = PLAYER_IDS.map(|side| size_of(input, side));
    smaller_side(ours, theirs, HALF).is_some()
}

#[cfg(test)]
mod tests {
    use jackioh_run::battlegrounds::combat::Warband;

    use super::*;

    fn body(attack: i32, health: i32, gained: i32) -> WarbandUnit {
        WarbandUnit {
            card: "core-t-felinor".into(),
            lane: 1,
            stats: Some(AttackHealth { attack, health }),
            buffs: (gained > 0).then_some(AttackHealth {
                attack: gained,
                health: gained,
            }),
            ..WarbandUnit::default()
        }
    }

    fn fight(ours: Vec<WarbandUnit>, theirs: Vec<WarbandUnit>) -> CombatInput {
        let side = |units| Warband {
            units,
            ..Warband::default()
        };
        CombatInput {
            p1: side(ours),
            p2: side(theirs),
            ..CombatInput::default()
        }
    }

    #[test]
    fn r9966000_a_side_with_two_thirds_of_the_others_stats_is_the_smaller_one() {
        // 4 against 6, the 6 half of it gained; then 5 against 6; then 3 against 6.
        let even = fight(vec![body(2, 3, 0)], vec![body(1, 1, 2)]);
        let small = fight(vec![body(2, 2, 0)], vec![body(1, 1, 2)]);
        let half = fight(vec![body(1, 1, 2)], vec![body(2, 1, 0)]);
        assert_eq!(underdog(&even), None);
        assert_eq!(underdog(&small), Some(PlayerId::P1));
        assert_eq!(underdog(&half), Some(PlayerId::P2));
        assert_eq!([&small, &half].map(is_half), [false, true]);

        let mut sizes = Sizes::default();
        sizes.note(&even, Winner::P1);
        sizes.note(&small, Winner::P1);
        sizes.note(&small, Winner::P2);
        sizes.note(&half, Winner::Draw);
        let of = |fights, won, tied| Lopsided { fights, won, tied };
        assert_eq!((sizes.smaller, sizes.half), (of(3, 1, 1), of(1, 0, 1)));
        assert_eq!(sizes.mean_best(), f64::from(5 + 6 + 4 + 6 + 4 + 6 + 6 + 3) / 8.0);
    }

    #[test]
    fn r9966000_a_side_with_no_unit_is_not_the_smaller_one() {
        assert_eq!(underdog(&fight(Vec::new(), vec![body(3, 3, 0)])), None);
    }
}
