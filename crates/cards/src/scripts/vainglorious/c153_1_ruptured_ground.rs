//! SPEC §8.16 VG #153.1 Ruptured Ground (R5865100, R7770002, R7770003, R10014001).
//! A Field Spell token of #153; its keywords (Flexible, Immutable, Evasive, Brittle) are catalog data. A stack
//! base (engine F, E25): its controller may play any Unit onto it, and that Unit takes `damage` from it as it
//! lands (`stackBaseDamage`, R7770003).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-153-1";

/// What a Unit played onto it takes, base and Radiant.
const DAMAGE: i32 = 3;
const RADIANT_DAMAGE: i32 = 6;

fn ground(damage: i32) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            stack_base: Some(true),
            stack_base_damage: Some(damage),
            ..StaticFlags::default()
        }),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: ground(DAMAGE),
        radiant: ground(RADIANT_DAMAGE),
    }
}

#[cfg(test)]
mod tests {
    use super::{DAMAGE, ID, RADIANT_DAMAGE};
    use crate::testing::*;

    const UNIT: &str = "stand-in (1) 2/30";

    fn a_unit_played_onto_it_takes_its_damage(radiant: bool, damage: i32) {
        let mut s = crate::scenario(json!({
            "seed": "ruptured-ground",
            "p1": {
                "field": [{ "def": ID, "radiant": radiant, "row": "units", "lane": 2 }],
                "hand": [UNIT, FILLER],
                "library": crate::filler(4),
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "library": crate::filler(4) },
        }));
        s.play(UNIT, json!({ "zone": 2 }));
        let unit = s.unit_at(P1, 2);
        assert_eq!(unit.def_id, UNIT, "the Unit tops the pile");
        assert_eq!(s.stats(&unit.id).health, 30 - damage);
    }

    #[test]
    fn base_a_unit_played_onto_it_takes_3_damage() {
        a_unit_played_onto_it_takes_its_damage(false, DAMAGE);
    }

    #[test]
    fn radiant_a_unit_played_onto_it_takes_6_damage() {
        a_unit_played_onto_it_takes_its_damage(true, RADIANT_DAMAGE);
    }

    #[test]
    fn r10014001_it_is_a_flexible_field_spell_that_lies_on_a_unit_zone_until_it_crumbles() {
        let mut s = crate::scenario(json!({
            "seed": "ruptured-ground-lies",
            "p1": {
                "field": [{ "def": ID, "row": "units", "lane": 2 }],
                "hand": [FILLER],
                "library": crate::filler(6),
            },
            "p2": { "hand": [FILLER], "library": crate::filler(6) },
        }));
        let ground = s.unit(P1, 2).expect("the Ground");
        assert!(zones::lies_on_unit_zone(s.state(), &ground));
        assert!(active_units_of(s.state(), P1).is_empty());
        for _ in 0..6 {
            s.end_turn();
        }
        assert!(s.unit(P1, 2).is_none(), "Brittle 2 broke it");
    }
}
