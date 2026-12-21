//! SPEC §8.16 VG #151.1 Goo Puddle (R5865100, R7770002, R7770004, R8566020).
//! A stack base (engine F, E25) any Unit may be played onto, and a Unit Stacked on it that is attacked gets
//! Burn `burn` as its combat begins (`stackedAttackedBurn`, R7770004). Since issue #8566 it is a 0/1 Unit
//! (Radiant 0/2) with Flexible, Immutable, Can't attack and Can't Defend (R8566020): a stack base in its unit
//! row; standing in a backrow zone it is a standing Unit, which no Unit is played onto (R7770002).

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

    /// p2's Goo Puddle (`radiant` its face) in unit lane 2, a Unit to play onto it in hand; p1's striker.
    fn board(radiant: bool) -> Scenario {
        let mut s = crate::scenario(json!({
            "seed": "goo-puddle",
            "p1": { "field": [{ "def": STRIKER, "lane": 1 }], "hand": [FILLER], "library": crate::filler(4) },
            "p2": {
                "field": [{ "def": ID, "radiant": radiant, "lane": 2 }],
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
        s.play(UNIT, json!({ "zone": 2 }));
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

    /// R8566020: a Flexible, Immutable 0/1 Unit (Radiant 0/2) that can neither attack nor defend.
    #[test]
    fn r8566020_it_is_a_unit_that_neither_attacks_nor_defends() {
        crate::register_all();
        let def = card_def(ID);
        assert_eq!(def.type_, CardType::Unit);
        for (face, health) in [(&def.base, 1), (&def.radiant, 2)] {
            assert_eq!((face.attack, face.health), (Some(0), Some(health)));
            let kinds: Vec<KeywordKind> = face.keywords.iter().map(Keyword::kind).collect();
            assert_eq!(
                kinds,
                [KeywordKind::Flexible, KeywordKind::Immutable, KeywordKind::CantAttack, KeywordKind::CantDefend]
            );
        }
    }

    /// R8566020, R7770002: standing in a backrow zone it is a Unit, which no Unit is played onto.
    #[test]
    fn r8566020_standing_in_the_backrow_it_takes_no_unit_on_top() {
        let mut s = crate::scenario(json!({
            "seed": "goo-puddle-backrow",
            "p1": { "hand": [FILLER], "library": crate::filler(4) },
            "p2": {
                "backrow": [{ "def": ID, "lane": 2 }],
                "hand": [UNIT, FILLER],
                "library": crate::filler(4),
                "mana": 10,
            },
        }));
        s.state_mut().players[P2].auto_end_turn = Some(false);
        s.end_turn();
        let unit = s.card(UNIT).clone();
        let zones = jackioh_engine::play_choices::legal_zones_for(s.state(), P2, &unit, &[]);
        assert!(
            !zones.iter().any(|zone| zone.row == Row::Backrow && zone.lane == 2),
            "{zones:?}"
        );
    }
}
