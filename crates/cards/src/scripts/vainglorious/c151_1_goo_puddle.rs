//! SPEC §8.16 VG #151.1 Goo Puddle (R5865100, R7770002, R7770004, R10014001).
//! A stack base (engine F, E25) any Unit may be played onto, and a Unit Stacked on it that is attacked gets
//! Burn `burn` as its combat begins (`stackedAttackedBurn`, R7770004). A Flexible, Immutable Field Spell
//! (R10014001, over R8566020), a base in either row; on a unit zone it lies, no Unit (R10014000).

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

    fn board(radiant: bool) -> Scenario {
        let mut s = crate::scenario(json!({
            "seed": "goo-puddle",
            "p1": { "field": [{ "def": STRIKER, "lane": 1 }], "hand": [FILLER], "library": crate::filler(4) },
            "p2": {
                "field": [{ "def": ID, "radiant": radiant, "row": "units", "lane": 2 }],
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

    #[test]
    fn r8566020_r10014001_it_is_a_flexible_immutable_field_spell_with_no_stats() {
        crate::register_all();
        let def = card_def(ID);
        assert_eq!(def.type_, CardType::FieldSpell);
        for face in [&def.base, &def.radiant] {
            assert_eq!((face.attack, face.health), (None, None));
            let kinds: Vec<KeywordKind> = face.keywords.iter().map(Keyword::kind).collect();
            assert_eq!(kinds, [KeywordKind::Flexible, KeywordKind::Immutable]);
        }
    }

    #[test]
    fn r10014001_its_controller_stacks_a_unit_on_it_in_either_row() {
        for row in ["units", "backrow"] {
            let mut s = crate::scenario(json!({
                "seed": "goo-puddle-rows",
                "p1": { "hand": [FILLER], "library": crate::filler(4) },
                "p2": {
                    "field": [{ "def": ID, "row": row, "lane": 2 }],
                    "hand": [UNIT, FILLER],
                    "library": crate::filler(4),
                    "mana": 10,
                },
            }));
            for player in [P1, P2] {
                s.state_mut().players[player].auto_end_turn = Some(false);
            }
            s.end_turn();
            s.play(UNIT, json!({ "zone": 2, "row": row }));
            let top = if row == "units" { s.unit(P2, 2) } else { s.backrow(P2, 2) };
            assert_eq!(top.map(|card| card.def_id), Some(UNIT.to_string()), "{row}");
        }
    }
}
