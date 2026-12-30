//! What a card adds to a fight, whoever likes it: a fight the bots had is fought again with the card taken out, and the
//! card is worth the damage that goes with it.

use std::collections::BTreeMap;

use jackioh_engine::rng::Rng;
use jackioh_engine::wire::{AttackHealth, Keyword, PLAYER_IDS, PlayerId, Winner};
use jackioh_run::battlegrounds::combat::{CombatInput, Warband, run_combat};
use jackioh_run::battlegrounds::{BgContent, BgState, BgUnit, bg_survivor_tiers};
use serde::{Deserialize, Serialize};

use super::saved::bits;

/// Seeds each side of a comparison is fought on.
const SEEDS: usize = 6;

/// What taking one card out changed, over the fights it was in, each fight once.
#[derive(Default, Clone, Copy, Serialize, Deserialize)]
pub struct Added {
    pub fights: u32,
    #[serde(with = "bits")]
    pub sum: f64,
    #[serde(with = "bits")]
    pub squares: f64,
}

impl Added {
    pub fn note(&mut self, added: f64) {
        self.fights += 1;
        self.sum += added;
        self.squares += added * added;
    }

    pub fn join(&mut self, other: &Added) {
        self.fights += other.fights;
        self.sum += other.sum;
        self.squares += other.squares;
    }

    pub fn mean(&self) -> f64 {
        self.sum / f64::from(self.fights.max(1))
    }

    pub fn error(&self) -> f64 {
        let n = f64::from(self.fights.max(1));
        (self.squares / n - self.mean().powi(2)).max(0.0).sqrt() / n.sqrt()
    }
}

/// One card's: a Unit against a body of its tier's average numbers with nothing to say, once with what the Unit had
/// gained on it (`words`) and once without (`damage`, `won`); a backrow card against an empty slot.
#[derive(Default, Clone, Copy, Serialize, Deserialize)]
pub struct Weight {
    pub words: Added,
    pub damage: Added,
    pub won: Added,
}

impl Weight {
    fn note(&mut self, words: f64, whole: Outcome, without: Outcome) {
        self.words.note(words);
        self.damage.note(whole.damage - without.damage);
        self.won.note(whole.won - without.won);
    }
}

/// By card's name.
#[derive(Default, Clone, Serialize, Deserialize)]
pub struct Weighed {
    pub units: BTreeMap<String, Weight>,
    pub backrow: BTreeMap<String, Weight>,
}

impl Weighed {
    pub fn join(&mut self, other: &Weighed) {
        for (into, from) in [
            (&mut self.units, &other.units),
            (&mut self.backrow, &other.backrow),
        ] {
            for (name, weight) in from {
                let own = into.entry(name.clone()).or_default();
                own.words.join(&weight.words);
                own.damage.join(&weight.damage);
                own.won.join(&weight.won);
            }
        }
    }
}

/// The average Unit of `tier` the pool deals.
pub fn average(content: &BgContent, tier: i32) -> AttackHealth {
    let of: Vec<&BgUnit> = content
        .units
        .values()
        .filter(|unit| unit.tier == tier && !unit.token)
        .collect();
    let mean = |stat: fn(&BgUnit) -> i32| {
        let sum: i32 = of.iter().map(|unit| stat(unit)).sum();
        (sum + of.len() as i32 / 2) / of.len().max(1) as i32
    };
    AttackHealth {
        attack: mean(|unit| unit.attack),
        health: mean(|unit| unit.health),
    }
}

pub fn side_mut(input: &mut CombatInput, side: PlayerId) -> &mut Warband {
    match side {
        PlayerId::P1 => &mut input.p1,
        PlayerId::P2 => &mut input.p2,
    }
}

/// What a side comes out of a fight with.
#[derive(Clone, Copy)]
struct Outcome {
    /// Its share of the wins, a tie half of one.
    won: f64,
    /// The damage it deals less the damage it takes, uncapped: unlike a win it still tells two lost fights apart.
    damage: f64,
}

/// `side`'s average over `SEEDS` fights of `input`; `tiers` are the taverns of p1 and p2.
fn outcome(content: &BgContent, input: &CombatInput, tiers: [i32; 2], side: PlayerId) -> Outcome {
    let mut input = input.clone();
    let seed = input.seed.clone();
    let mut sum = Outcome {
        won: 0.0,
        damage: 0.0,
    };
    for again in 0..SEEDS {
        input.seed = format!("{seed}-{again}");
        let result = run_combat(&input).ok();
        let winner = result.as_ref().map_or(Winner::Draw, |result| result.winner);
        let (player, tavern) = match winner {
            Winner::P1 => (PlayerId::P1, tiers[0]),
            Winner::P2 => (PlayerId::P2, tiers[1]),
            Winner::Draw => {
                sum.won += 0.5;
                continue;
            }
        };
        let left: i32 = result
            .iter()
            .flat_map(|result| bg_survivor_tiers(content, &result.survivors[player], tavern))
            .sum();
        let damage = f64::from(tavern + left);
        if player == side {
            sum.won += 1.0;
            sum.damage += damage;
        } else {
            sum.damage -= damage;
        }
    }
    let n = SEEDS as f64;
    Outcome {
        won: sum.won / n,
        damage: sum.damage / n,
    }
}

/// One of the round's fights in `each`, every card of it weighed.
pub fn weigh(into: &mut Weighed, content: &BgContent, state: &BgState, each: u32) {
    let mut rng = Rng::new(&format!("weigh-{}-{}", state.seed, state.round), 0);
    for fight in &state.fights {
        if rng.int(each as i32) != 0 {
            continue;
        }
        let tiers = [fight.pair.a, fight.pair.b].map(|seat| state.seats[seat].tier);
        for side in PLAYER_IDS {
            let of = |input: &CombatInput| outcome(content, input, tiers, side);
            let whole = of(&fight.input);
            let warband = fight.input.side(side);
            for (at, card) in warband.backrow.iter().enumerate() {
                let Some(entry) = content.backrow.values().find(|entry| entry.def == card.card) else {
                    continue;
                };
                let mut without = fight.input.clone();
                side_mut(&mut without, side).backrow.remove(at);
                let without = of(&without);
                let words = whole.damage - without.damage;
                into.backrow
                    .entry(entry.name.clone())
                    .or_default()
                    .note(words, whole, without);
            }
            // What one more Unit is worth in a slot, beside the cards that could have it (R9948000).
            for (at, fielded) in warband.units.iter().enumerate().filter(|(_, unit)| unit.backrow) {
                let tier = content.unit_of_def(&fielded.card).map_or(0, |unit| unit.tier);
                let mut without = fight.input.clone();
                side_mut(&mut without, side).units.remove(at);
                let without = of(&without);
                into.backrow
                    .entry(format!("A Unit of tier {tier}"))
                    .or_default()
                    .note(whole.damage - without.damage, whole, without);
            }
            for (at, fielded) in warband.units.iter().enumerate() {
                let Some(unit) = content.unit_of_def(&fielded.card).filter(|unit| !unit.token) else {
                    continue;
                };
                let times = if fielded.radiant { 2 } else { 1 };
                let mean = average(content, unit.tier);
                let mut plain = fight.input.clone();
                let body = &mut side_mut(&mut plain, side).units[at];
                body.vanilla = true;
                body.memory.clear();
                body.stats = Some(AttackHealth {
                    attack: mean.attack * times,
                    health: mean.health * times,
                });
                let mut without = of(&plain);
                let words = whole.damage - without.damage;
                if fielded.buffs.is_some() || !fielded.keywords.is_empty() {
                    let body = &mut side_mut(&mut plain, side).units[at];
                    body.buffs = None;
                    // In the backrow it needs the one it stands there by (R9948000).
                    body.keywords
                        .retain(|keyword| body.backrow && *keyword == Keyword::Flexible);
                    without = of(&plain);
                }
                into.units
                    .entry(unit.name.clone())
                    .or_default()
                    .note(words, whole, without);
            }
        }
    }
}
