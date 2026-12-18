//! SPEC §8.16 VG #151.1 Goo Puddle (R5865100, R3828000, R7770002, R7770004).
//! A Field Spell token of #151: a stack base (engine F, E25) any Unit may be played onto, and a Unit Stacked on
//! it that is attacked gets Burn `burn` as its combat begins (`stackedAttackedBurn`, R7770004). Its printed
//! Flexible is a Unit's keyword, which a Field Spell prints none of (R3828000).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-151-1";

/// The declared `burn`'s faces (R386), the flag's number when none is declared.
const BURN: i32 = 3;
const RADIANT_BURN: i32 = 6;

fn puddle(burn: i32) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            stack_base: Some(true),
            stacked_attacked_burn: Some(burn),
            ..StaticFlags::default()
        }),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: puddle(BURN),
        radiant: puddle(RADIANT_BURN),
    }
}

#[cfg(test)]
mod tests {
    use super::{BURN, ID, RADIANT_BURN};
    use crate::testing::*;
    use jackioh_engine::afflictions::burn_on;

    const UNIT: &str = "stand-in (1) 2/30";
    const STRIKER: &str = "stand-in (1) 1/30";

    /// p2's Goo Puddle (`radiant` its face) in backrow lane 2, a Unit to play onto it in hand; p1's striker.
    fn board(radiant: bool) -> Scenario {
        let mut s = crate::scenario(json!({
            "seed": "goo-puddle",
            "p1": { "field": [{ "def": STRIKER, "lane": 1 }], "hand": [FILLER], "library": crate::filler(4) },
            "p2": {
                "backrow": [{ "def": ID, "radiant": radiant, "lane": 2, "faceUp": true }],
                "hand": [UNIT, FILLER],
                "library": crate::filler(4),
                "mana": 10,
            },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s.end_turn();
        s
    }

    fn a_unit_stacked_on_it_burns_when_attacked(radiant: bool, burn: i32) {
        let mut s = board(radiant);
        s.play(UNIT, json!({ "zone": 2, "row": "backrow" }));
        let unit = s.card(UNIT).id.clone();
        s.end_turn();
        let striker = s.unit_at(P1, 1).id;
        s.attack(striker.as_str(), unit.as_str());
        assert_eq!(burn_on(s.card(unit.as_str())), burn);
    }

    #[test]
    fn base_a_unit_stacked_on_it_gets_burn_3_when_attacked() {
        a_unit_stacked_on_it_burns_when_attacked(false, BURN);
    }

    #[test]
    fn radiant_a_unit_stacked_on_it_gets_burn_6_when_attacked() {
        a_unit_stacked_on_it_burns_when_attacked(true, RADIANT_BURN);
    }
}
