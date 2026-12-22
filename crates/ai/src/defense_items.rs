//! Vainglorious's Defense Items in the AI's board worth (#7980: R7980000).
//!
//! A hit cap (VG #9 Slumbering Husk, R5865200: each hit on its side's Units takes at most a percent of the
//! target's max health) is already in every damage read: the trade model, the reply's blows and the Taunt walk
//! cap each hit through `unit_damage_cap`, and `face_threat` caps the hero's through `hero_damage_cap`. What no
//! read gave it is the worth of the Units it keeps alive: `unit_worth` reads health and armor, never the cap,
//! so the Field Spell's own worth was its flat backrow price, and a Radiant Husk lost `radiant_in_hand` as it
//! left the hand with nothing to repay it. `capped_hits` counts, for each Unit of a side under a hit cap, the
//! hits of the enemy's hardest-hitting Unit it now survives before it dies, which `EvalWeights::hit_cap_hit`
//! prices: the lower the cap, the more hits, so Radiant's 40% is worth more than the base face's 60%, and
//! an enemy board that hits no harder than the cap (or no board) makes it worth nothing.

use jackioh_engine::items::percent_of;
use jackioh_engine::params::declared_or;
use jackioh_engine::preview::lasting_text_off;
use jackioh_engine::scripts::flags_of;
use jackioh_engine::{
    AuraTable, GameState, PlayerId, StandingAt, acting_on, find_def, opponent_of, units_on_field_of,
};

use crate::config::AI_HIT_CAP_HITS_MAX;

/// R7980000: the hits of the enemy's hardest-hitting Unit that `player`'s Units survive under their side's hit
/// cap beyond those they survive without it, at most `AI_HIT_CAP_HITS_MAX` a Unit; 0 with no cap or no enemy
/// Unit that hits past it. Public state only (R185): both sides' fields are face up, and the cap is read off
/// the side's readable texts (`side_hit_cap_percent`).
pub fn capped_hits(state: &GameState, player: PlayerId) -> i32 {
    capped_hits_in(&AuraTable::per_read(state), player)
}

/// `capped_hits` through one evaluation's `AuraTable`.
pub(crate) fn capped_hits_in(auras: &AuraTable<'_>, player: PlayerId) -> i32 {
    let state = auras.state();
    let Some(percent) = side_hit_cap_percent(state, player) else {
        return 0;
    };
    let hardest = units_on_field_of(state, opponent_of(player))
        .into_iter()
        .map(|unit| auras.read(unit).attack)
        .max()
        .unwrap_or(0);
    if hardest <= 0 {
        return 0;
    }
    units_on_field_of(state, player)
        .into_iter()
        .map(|unit| {
            let view = auras.read(unit);
            extra_hits(view.health, hardest, percent_of(view.max_health, percent).max(0))
        })
        .sum()
}

/// The engine's `items::hit_cap_percent_of` (§4.4 step 3, R5865200) over the texts of `player`'s that the
/// redacted state can read: a hidden card (`observe::HIDDEN_DEF_ID`, no def) is face down, and face-down text
/// sleeps (R1487000), so it caps nothing, and the engine's walk would ask its script for flags it has not got.
fn side_hit_cap_percent(state: &GameState, player: PlayerId) -> Option<i32> {
    acting_on(state, player, StandingAt::AmongUnits)
        .into_iter()
        .filter(|card| find_def(Some(state), &card.def_id).is_some() && !lasting_text_off(state, card))
        .filter_map(|card| {
            flags_of(state, card)
                .hit_cap_percent
                .map(|flag| declared_or(state, card, "hitCap", flag))
        })
        .min()
}

/// The hits of `blow` a Unit at `health` survives once each takes at most `cap`, beyond those it survives
/// uncapped, at most `AI_HIT_CAP_HITS_MAX`. A cap of 0 (no damage gets through) counts the most.
pub fn extra_hits(health: i32, blow: i32, cap: i32) -> i32 {
    if health <= 0 || blow <= 0 {
        return 0;
    }
    let taken = blow.min(cap);
    if taken <= 0 {
        return AI_HIT_CAP_HITS_MAX;
    }
    let capped = (health + taken - 1) / taken;
    let uncapped = (health + blow - 1) / blow;
    (capped - uncapped).clamp(0, AI_HIT_CAP_HITS_MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn r7980000_a_lower_cap_survives_more_hits() {
        // A full 6-health Unit against an 8-Attack hitter: 60% caps each hit at 3 (one more hit survived), 40%
        // at 2 (two more), and no cap at the blow itself (none).
        assert_eq!(extra_hits(6, 8, 6 * 60 / 100), 1);
        assert_eq!(extra_hits(6, 8, 6 * 40 / 100), 2);
        assert_eq!(extra_hits(6, 8, 8), 0);
        // A hitter no harder than the cap gains the Unit nothing.
        assert_eq!(extra_hits(6, 2, 3), 0);
        // A cap of 0 and a huge health count at most AI_HIT_CAP_HITS_MAX.
        assert_eq!(extra_hits(6, 8, 0), AI_HIT_CAP_HITS_MAX);
        assert_eq!(extra_hits(100, 100, 1), AI_HIT_CAP_HITS_MAX);
        assert_eq!(extra_hits(0, 8, 2), 0);
    }
}
