//! Crit X in the AI's static reads (E1: R5865000 to R5865003; the AI's R5865500 and R5865501).
//!
//! A chance crit is luck: the static damage reads (`face_threat`, the Taunt walk, `ready_gap`, the reply's
//! blows) count only a sure crit's double and Pierce, and the expected extra damage of every crit is priced in
//! the unit's worth (`KeywordWeights::crit`). The lethal solver proves a line only when it wins with chance
//! crits rolled afresh (`lethal::wins_on`, `AI_CRIT_LETHAL_RESEEDS`). The static trader reads an unspent
//! first-attack crit rider as a sure crit (R5865608) and a chance crit at its mean, killing as plain (R5865609).
//! `StrikeRead` is the one read of what a rider and a crit make of a declared strike, on a Unit and on the
//! hero alike (R9321000).

use jackioh_engine::config::{CRIT_MULTIPLIER, CRIT_SURE_AT};
use jackioh_engine::crit::{crit_amount, crit_chance, crit_chance_in, crit_on};
use jackioh_engine::items::FIRST_ATTACK_RIDDEN_KEY;
use jackioh_engine::params::declared_or;
use jackioh_engine::query::lucky_on;
use jackioh_engine::scripts::flags_of;
use jackioh_engine::{
    CardInstance, GameState, Keyword, ZoneName, acts_on_field, every_instance, pierces_in, unit_view,
};

/// R5865608: whether `attacker`'s side's unspent first-attack rider (R5865217) makes its next attack a sure
/// crit, and the damage it adds first; none off that side's turn.
pub fn pending_rider(state: &GameState, attacker: &CardInstance) -> (bool, i32) {
    let side = attacker.controller;
    if state.active != side {
        return (false, 0);
    }
    let given = serde_json::json!(state.turn);
    let mut crit = false;
    let mut damage = 0;
    for card in every_instance(state).filter(|card| card.controller == side && acts_on_field(state, card)) {
        if card.memory.get(FIRST_ATTACK_RIDDEN_KEY) == Some(&given) {
            continue;
        }
        if let Some(rider) = flags_of(state, card).first_attack_rider.as_ref() {
            crit |= rider.crit == Some(true);
            damage += rider.damage.map_or(0, |n| declared_or(state, card, "bonus", n));
        }
    }
    (crit, damage)
}

/// R5865217: the keywords `attacker`'s unspent first-attack riders give it as it declares (R5865937).
pub fn pending_rider_keywords(state: &GameState, attacker: &CardInstance) -> Vec<Keyword> {
    let side = attacker.controller;
    if state.active != side || jackioh_engine::is_immutable(state, attacker) {
        return Vec::new();
    }
    let given = serde_json::json!(state.turn);
    let mut keywords: Vec<Keyword> = Vec::new();
    for card in every_instance(state).filter(|card| card.controller == side && acts_on_field(state, card)) {
        if card.memory.get(FIRST_ATTACK_RIDDEN_KEY) == Some(&given) {
            continue;
        }
        if let Some(rider) = flags_of(state, card).first_attack_rider.as_ref() {
            for keyword in &rider.keywords {
                if !keywords.iter().any(|held| held.kind() == keyword.kind()) {
                    keywords.push(keyword.clone());
                }
            }
        }
    }
    keywords
}

/// R9321000: what `attacker`'s pending rider (R5865608) and its crit make of its next declared strike. A
/// rider's damage and crit are the main hit's alone; a sure or `critted` crit is every hit's (R5865609).
#[derive(Clone, Copy, Debug)]
pub(crate) struct StrikeRead {
    /// Every hit crits: a sure crit, or the outcome where a chance crit lands.
    crits: bool,
    rider_crit: bool,
    rider_damage: i32,
}

impl StrikeRead {
    /// Of `attacker` with its layered `keywords`; `critted` prices the outcome where its chance crit lands.
    pub(crate) fn of(
        state: &GameState,
        attacker: &CardInstance,
        keywords: &[Keyword],
        critted: bool,
    ) -> StrikeRead {
        let (rider_crit, rider_damage) = pending_rider(state, attacker);
        StrikeRead {
            crits: critted || crit_chance_in(state, attacker, keywords) >= 1.0,
            rider_crit,
            rider_damage,
        }
    }

    /// The main hit of `base`: the rider's damage first, then doubled once on a crit (R5865000, R5865217).
    pub(crate) fn main(&self, base: i32) -> i32 {
        doubled(base + self.rider_damage, self.main_crits())
    }

    /// Any other hit of `base` (a Cleave splash, a sweep's), which no rider reaches.
    pub(crate) fn other(&self, base: i32) -> i32 {
        doubled(base, self.crits)
    }

    /// Whether the main hit crits, and so has Pierce (R5865000).
    pub(crate) fn main_crits(&self) -> bool {
        self.crits || self.rider_crit
    }

    /// Whether the other hits do.
    pub(crate) fn other_crits(&self) -> bool {
        self.crits
    }

    /// Whether neither a crit nor a rider, its keywords included, changes `attacker`'s strike.
    pub(crate) fn is_plain(&self, state: &GameState, attacker: &CardInstance) -> bool {
        !self.main_crits() && self.rider_damage == 0 && pending_rider_keywords(state, attacker).is_empty()
    }
}

/// `amount`, doubled when it `crits`; a hit of 0 or less is none.
pub(crate) fn doubled(amount: i32, crits: bool) -> i32 {
    if crits && amount > 0 {
        crit_amount(amount)
    } else {
        amount
    }
}

/// R5865609: the odds a chance crit lands on `attacker`'s next strike; 0 when sure (R5865608) or absent.
pub fn chance_crit_odds(state: &GameState, attacker: &CardInstance) -> f64 {
    let odds = crit_odds(state, attacker);
    if odds >= 1.0 || pending_rider(state, attacker).0 {
        0.0
    } else {
        odds
    }
}

/// R5865500: whether `card`'s next hit crits without a roll: its Crit at or past the bottom its misses left
/// (R5865001). A hit a card's text tells to crit (R5865002) is not read here; the simulation lands it.
pub fn sure_crit(state: &GameState, card: &CardInstance) -> bool {
    crit_chance(state, card) >= 1.0
}

/// R5865500: the chance `card`'s next hit crits, its net luck's extra rolls counted (R5865003): with luck L
/// at or above 0 any of L + 1 draws, below 0 every one of 1 − L.
pub fn crit_odds(state: &GameState, card: &CardInstance) -> f64 {
    crit_odds_in(state, card, &unit_view(state, card).keywords)
}

/// `crit_odds` over the card's layered keywords, already read, as the two forms below.
pub fn crit_odds_in(state: &GameState, card: &CardInstance, keywords: &[Keyword]) -> f64 {
    let chance = crit_chance_in(state, card, keywords);
    if chance <= 0.0 || chance >= 1.0 {
        return chance;
    }
    let luck = lucky_on(state, card);
    let draws = luck.unsigned_abs() as i32 + 1;
    if luck >= 0 {
        1.0 - (1.0 - chance).powi(draws)
    } else {
        chance.powi(draws)
    }
}

/// R5865500: the hit `amount` of `card` the static reads count: doubled on a sure crit, else as it is.
pub fn crit_strike(state: &GameState, card: &CardInstance, amount: i32) -> i32 {
    if amount <= 0 {
        return amount;
    }
    crit_strike_in(state, card, &unit_view(state, card).keywords, amount)
}

pub fn crit_strike_in(state: &GameState, card: &CardInstance, keywords: &[Keyword], amount: i32) -> i32 {
    doubled(amount, crit_chance_in(state, card, keywords) >= 1.0)
}

/// R5865500: whether `card`'s next hit, by its layered `keywords`, skips Armor: Pierce, or a sure crit's
/// (R5865000).
pub fn strike_pierces_in(state: &GameState, card: &CardInstance, keywords: &[Keyword]) -> bool {
    pierces_in(keywords) || crit_chance_in(state, card, keywords) >= 1.0
}

/// R5865500: the share of a hit a crit adds on average: the odds times what doubling adds.
pub fn crit_expected_share(odds: f64) -> f64 {
    odds * f64::from(CRIT_MULTIPLIER - 1)
}

/// R5865500: a printed face's crit odds, its Crit entries summed (R5865000) over `CRIT_SURE_AT`, at most 1:
/// a hand card has no misses yet and its luck is read once it lands.
pub fn printed_crit_odds(keywords: &[Keyword]) -> f64 {
    let crit: i32 = keywords
        .iter()
        .map(|keyword| match keyword {
            Keyword::Crit { n } => *n,
            _ => 0,
        })
        .sum();
    (f64::from(crit.max(0)) / f64::from(CRIT_SURE_AT)).min(1.0)
}

/// R5865501: whether a card in a hand or on a field (its backrow included), either side's, would roll a chance crit
/// (Crit above 0, short of sure): only then can a line's win lean on a roll.
pub fn chance_crits_in_play(state: &GameState) -> bool {
    every_instance(state).any(|card| {
        matches!(card.zone.z(), ZoneName::Hand | ZoneName::Field)
            && crit_on(state, card) > 0
            && !sure_crit(state, card)
    })
}
