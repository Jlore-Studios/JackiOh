//! SPEC §8.16 VG #92 Capacitor Plate (R5865100, R5865206).
//! A Tradable Field Spell (the list's second #12). `StaticFlags.heal_bonus_percent` (A7, R5865206) makes
//! each heal on its controller's side 50% (Radiant 100%) larger, rounded down, the declared `healBonus`
//! (R386); the engine's `healed_units_gain` gives a Unit of theirs healed by 1 or more Rush until end of
//! turn (Radiant: Rush and Windfury).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-092";

fn printed(radiant: bool) -> i32 {
    let def = crate::card_def(ID);
    match def.params.iter().flatten().find(|param| param.key == "healBonus") {
        Some(param) if radiant => param.radiant,
        Some(param) => param.base,
        None => panic!("{ID} declares healBonus"),
    }
}

fn plate(radiant: bool) -> Script {
    let keywords = if radiant {
        vec![Keyword::Rush, Keyword::Windfury]
    } else {
        vec![Keyword::Rush]
    };
    Script {
        static_flags: Some(StaticFlags {
            heal_bonus_percent: Some(printed(radiant)),
            ..StaticFlags::default()
        }),
        triggers: vec![healed_units_gain(keywords)],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: plate(false),
        radiant: plate(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    /// Classic #3: "Heal a target 9".
    const MEND: &str = "classic-003";
    const STATED: i32 = 9;
    const UNIT: &str = "stand-in (1) 2/30";
    const DAMAGE: i32 = 25;

    fn plated(radiant: bool) -> Scenario {
        let mut s = crate::scenario(json!({
            "p1": {
                "hand": [MEND, MEND, FILLER],
                "mana": 10,
                "health": 10,
                "field": [UNIT],
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true }],
                "library": filler(4),
            },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }));
        let unit = s.unit_at(P1, 1);
        s.card_mut(&unit).damage = DAMAGE;
        s
    }

    fn holds(s: &Scenario, unit: &CardInstance, wanted: &Keyword) -> bool {
        s.stats(unit)
            .keywords
            .iter()
            .any(|keyword| keyword.kind() == wanted.kind())
    }

    fn run(radiant: bool, healed: i32) {
        let mut s = plated(radiant);
        let unit = s.unit_at(P1, 1);
        s.play(MEND, json!({ "targets": [{ "pick": "hero", "player": "p1" }] }));
        s.expect_health(P1, 10 + healed);
        assert!(
            !holds(&s, &unit, &Keyword::Rush),
            "a hero heal gives no Unit Rush"
        );
        s.play(
            MEND,
            json!({ "targets": [{ "pick": "instance", "instanceId": unit.id }] }),
        );
        s.expect_stats(&unit, json!({ "health": 30 - DAMAGE + healed }));
        assert!(holds(&s, &unit, &Keyword::Rush));
        assert_eq!(holds(&s, &unit, &Keyword::Windfury), radiant);
    }

    #[test]
    fn base_heals_half_again_and_the_healed_unit_gains_rush() {
        run(false, STATED + STATED / 2);
    }

    #[test]
    fn radiant_heals_double_and_gives_rush_and_windfury() {
        run(true, STATED * 2);
    }
}
