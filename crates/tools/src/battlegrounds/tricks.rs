//! What a trick is worth to the smaller side, whoever likes it (R9966000): a lopsided fight the bots had is fought
//! again with its weakest Unit replaced by the trick, against the same with a plain body of that tavern tier's
//! average numbers; a Trap or a tavern spell is added to it, against the fight without.

use std::collections::BTreeMap;

use jackioh_engine::rng::Rng;
use jackioh_engine::wire::{KeywordKind, PLAYER_IDS, PlayerId, Winner, has_keyword};
use jackioh_run::battlegrounds::combat::{
    CombatInput, Warband, WarbandCard, WarbandCast, WarbandUnit, run_combat,
};
use jackioh_run::battlegrounds::{BgBackrowKind, BgContent, BgEffect, BgSpell, BgState, BgUnit};
use jackioh_run::config::BG_LANES;
use serde::{Deserialize, Serialize};

use super::lopsided::{is_half, stats_of, underdog, won_by};
use super::weigh::{Added, average, side_mut};

/// Seeds each side of a comparison is fought on.
const SEEDS: usize = 6;

/// One trick's, each fight once: what it adds to the smaller side's share of wins, and to the share of ties.
#[derive(Default, Clone, Copy, Serialize, Deserialize)]
pub struct Trick {
    pub won: Added,
    pub tied: Added,
    /// `won` in the fights where the smaller side had at most half (R9957000).
    #[serde(default)]
    pub half: Added,
    /// The share it wins without.
    pub before: Added,
    /// The sides of all fights that had it as the bots played them, and those of them that lost.
    #[serde(default)]
    pub had: u32,
    #[serde(default)]
    pub lost: u32,
}

pub type Tricks = BTreeMap<String, Trick>;

pub fn join(into: &mut Tricks, other: &Tricks) {
    for (name, trick) in other {
        let own = into.entry(name.clone()).or_default();
        own.won.join(&trick.won);
        own.tied.join(&trick.tied);
        own.half.join(&trick.half);
        own.before.join(&trick.before);
        own.had += trick.had;
        own.lost += trick.lost;
    }
}

#[derive(Clone, Copy)]
struct Ends {
    won: f64,
    tied: f64,
}

fn ends(input: &CombatInput, side: PlayerId) -> Ends {
    let mut input = input.clone();
    let seed = input.seed.clone();
    let (mut won, mut tied) = (0, 0);
    for again in 0..SEEDS {
        input.seed = format!("{seed}-{again}");
        let winner = run_combat(&input).map_or(Winner::Draw, |result| result.winner);
        won += usize::from(winner == won_by(side));
        tied += usize::from(winner == Winner::Draw);
    }
    let share = |count: usize| count as f64 / SEEDS as f64;
    Ends {
        won: share(won),
        tied: share(tied),
    }
}

/// The Spell a tavern spell casts as the next combat begins.
fn opening(spell: &BgSpell) -> Option<WarbandCast> {
    fn find(effects: &[BgEffect]) -> Option<WarbandCast> {
        effects.iter().find_map(|effect| match effect {
            BgEffect::Opening { card, radiant } => Some(WarbandCast {
                card: card.clone(),
                radiant: *radiant,
            }),
            BgEffect::NextCombat { effects } => find(effects),
            _ => None,
        })
    }
    spell.rules.iter().find_map(|rule| find(&rule.effects))
}

fn has(side: &Warband, card: &str) -> bool {
    side.units.iter().any(|unit| unit.card == card)
        || side.backrow.iter().any(|set| set.card == card)
        || side.opening.iter().any(|cast| cast.card == card)
}

fn is_trick(unit: &BgUnit) -> bool {
    !unit.token && (unit.trick > 0 || has_keyword(&unit.keywords, KeywordKind::Poisonous))
}

/// Who had which trick in the round's fights, and lost all the same.
fn count(into: &mut Tricks, content: &BgContent, state: &BgState) {
    let units = content.units.values().filter(|unit| is_trick(unit));
    let units = units.map(|unit| (&unit.name, unit.def.clone()));
    let traps = content.backrow.values().filter(|trap| trap.trick > 0);
    let traps = traps.map(|trap| (&trap.name, trap.def.clone()));
    let spells = content.spells.values().filter(|spell| spell.trick > 0);
    let spells = spells.filter_map(|spell| Some((&spell.name, opening(spell)?.card)));
    for (name, card) in units.chain(traps).chain(spells) {
        for fight in &state.fights {
            for side in PLAYER_IDS
                .into_iter()
                .filter(|side| has(fight.input.side(*side), &card))
            {
                let trick = into.entry(name.clone()).or_default();
                trick.had += 1;
                trick.lost += u32::from(fight.result.winner == won_by(side.opponent()));
            }
        }
    }
}

/// `input` with `unit` in the place of its `at`th.
fn with_unit(input: &CombatInput, side: PlayerId, at: usize, unit: WarbandUnit) -> CombatInput {
    let mut input = input.clone();
    side_mut(&mut input, side).units[at] = unit;
    input
}

/// One lopsided fight of the round's in `each`, with every trick its smaller side could hold.
pub fn try_tricks(into: &mut Tricks, content: &BgContent, state: &BgState, each: u32) {
    count(into, content, state);
    let mut rng = Rng::new(&format!("trick-{}-{}", state.seed, state.round), 0);
    for fight in &state.fights {
        let Some(side) = underdog(&fight.input) else {
            continue;
        };
        if rng.int(each as i32) != 0 {
            continue;
        }
        let seat = if side == PlayerId::P1 {
            fight.pair.a
        } else {
            fight.pair.b
        };
        let tavern = state.seats[seat].tier;
        let input = &fight.input;
        let units = &input.side(side).units;
        let half = is_half(input);
        let mut note = |name: &str, with: Ends, without: Ends| {
            let trick = into.entry(name.to_string()).or_default();
            trick.won.note(with.won - without.won);
            if half {
                trick.half.note(with.won - without.won);
            }
            trick.tied.note(with.tied - without.tied);
            trick.before.note(without.won);
        };

        let weakest = units
            .iter()
            .enumerate()
            .filter(|(_, unit)| !unit.backrow && !unit.stack)
            .min_by_key(|(_, unit)| stats_of(input, unit));
        if let Some((at, given_up)) = weakest {
            let mut bodies: BTreeMap<i32, Ends> = BTreeMap::new();
            let place = |card: &str| WarbandUnit {
                card: card.to_string(),
                lane: given_up.lane,
                ..WarbandUnit::default()
            };
            let tricks = content.units.values();
            let tricks = tricks.filter(|unit| unit.tier <= tavern && is_trick(unit));
            for unit in tricks {
                let mut with = with_unit(
                    input,
                    side,
                    at,
                    WarbandUnit {
                        keywords: unit.extra_keywords.clone(),
                        ..place(&unit.def)
                    },
                );
                with.numbers.insert(unit.def.clone(), unit.numbers());
                let without = *bodies.entry(unit.tier).or_insert_with(|| {
                    let plain = WarbandUnit {
                        vanilla: true,
                        stats: Some(average(content, unit.tier)),
                        ..place(&given_up.card)
                    };
                    ends(&with_unit(input, side, at, plain), side)
                });
                note(&unit.name, ends(&with, side), without);
            }
        }

        let mut as_it_was: Option<Ends> = None;
        let own = input.side(side);
        let taken = |lane: &i32| {
            own.backrow.iter().any(|card| card.lane == *lane)
                || units.iter().any(|unit| unit.backrow && unit.lane == *lane)
        };
        let free = (1..=BG_LANES as i32).find(|lane| !taken(lane));
        let traps = content.backrow.values().filter(|trap| {
            trap.kind == BgBackrowKind::Trap
                && trap.trick > 0
                && trap.tier <= tavern
                && !own.backrow.iter().any(|card| card.card == trap.def)
        });
        for (trap, lane) in traps.filter_map(|trap| Some((trap, free?))) {
            let mut with = input.clone();
            side_mut(&mut with, side).backrow.push(WarbandCard {
                card: trap.def.clone(),
                lane,
                ..WarbandCard::default()
            });
            let without = *as_it_was.get_or_insert_with(|| ends(input, side));
            note(&trap.name, ends(&with, side), without);
        }
        let spells = content
            .spells
            .values()
            .filter(|spell| spell.trick > 0 && spell.tier <= tavern);
        for (spell, cast) in spells.filter_map(|spell| Some((spell, opening(spell)?))) {
            let mut with = input.clone();
            side_mut(&mut with, side).opening.push(cast);
            let without = *as_it_was.get_or_insert_with(|| ends(input, side));
            note(&spell.name, ends(&with, side), without);
        }
    }
}
