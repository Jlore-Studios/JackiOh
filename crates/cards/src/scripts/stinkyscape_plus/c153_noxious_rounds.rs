//! SPEC §8.12 S+ #153 Noxious Rounds (R1420, R3535000, R4285001, R4440005, R767000, R7203002, R7203003).
//! Equip fuses a piece into a Unit (R1086), which carries the rider. R5239007, R7203002: each hit deals its
//! damage, then adds what it dealt to a surviving target's Toxic. `script_before_7203` keeps the conversion
//! (R3540003: the hit became Toxic and dealt nothing).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-153";

fn rounds(flags: StaticFlags) -> Script {
    Script {
        static_flags: Some(flags),
        ..Script::default()
    }
}

fn also_toxic() -> StaticFlags {
    StaticFlags {
        damage_also_toxic: Some(true),
        ..StaticFlags::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: rounds(also_toxic()),
        radiant: rounds(also_toxic()),
    }
}

/// R767000: through issue #7203 its hits converted to Toxic and dealt nothing (R3540003).
pub fn script_before_7203() -> CardScripts {
    let converts = || StaticFlags {
        damage_is_toxic: Some(true),
        ..StaticFlags::default()
    };
    CardScripts {
        base: rounds(converts()),
        radiant: rounds(converts()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;
    use jackioh_engine::query::{hero_toxic_of, toxic_on};

    const TARGET: &str = "stand-in (1) 0/30";
    const HOST: &str = "stand-in (1) 4/4 R12/12";

    const ATTACK: i32 = 4;
    const RADIANT_ATTACK: i32 = 8;

    fn rounds_on(radiant: bool, p2: Value) -> Scenario {
        weapon_board(
            "s153",
            json!({ "field": [{ "def": ID, "radiant": radiant }] }),
            p2,
        )
    }

    fn toxic_of(s: &Scenario, id: &str) -> i32 {
        toxic_on(s.card(id))
    }

    /// R7203002: the hit lands whole, then its target carries that much Toxic.
    fn hurts_then_poisons(radiant: bool, attack: i32) {
        let mut s = rounds_on(radiant, json!({ "field": [TARGET] }));
        let target = s.unit_at(P2, 1).id;
        s.attack(ID, target.as_str());
        assert_eq!(toxic_of(&s, &target), attack, "radiant {radiant}");
        s.expect_stats(target.as_str(), json!({ "health": 30 - attack }));
    }

    mod base {
        use super::*;

        #[test]
        fn r7203002_its_damage_lands_and_adds_as_much_toxic() {
            hurts_then_poisons(false, ATTACK);
        }

        #[test]
        fn r7203002_it_hurts_the_enemy_hero_and_applies_as_much_toxic() {
            let mut s = rounds_on(false, json!({}));
            s.attack(ID, "hero");
            assert_eq!(hero_toxic_of(s.state(), P2), ATTACK);
            s.expect_health(P2, HERO_HEALTH - ATTACK);
        }

        #[test]
        fn r767000_the_kept_script_still_converts() {
            let flags = script_before_7203().base.static_flags.expect("its flags");
            assert_eq!(flags.damage_is_toxic, Some(true));
            assert_eq!(flags.damage_also_toxic, None);
        }

        #[test]
        fn r7203002_equipped_into_a_unit_its_host_poisons_with_its_hits() {
            let mut s = weapon_board(
                "s153-equip",
                json!({ "hand": [ID], "field": [HOST], "mana": 10 }),
                json!({ "field": [TARGET] }),
            );
            let host = s.unit_at(P1, 1).id;
            let target = s.unit_at(P2, 1).id;
            crate::give_equip(&mut s, ID);
            s.play(ID, json!({ "zone": 1, "equip": true }));
            let attack = s.stats(host.as_str()).attack;
            s.attack(host.as_str(), target.as_str());
            assert_eq!(toxic_of(&s, &target), attack);
            s.expect_stats(target.as_str(), json!({ "health": 30 - attack }));
        }

        #[test]
        fn r7203002_a_launched_starship_carries_the_rider() {
            let (mut s, ship) = built_starship(
                "s153-ship",
                json!([{ "def": ID, "lane": 2 }]),
                json!({}),
                json!({}),
            );
            launch_starship(&mut s, &ship);
            assert_eq!(
                jackioh_engine::scripts::flags_of(s.state(), s.card(ship.as_str())).damage_also_toxic,
                Some(true)
            );
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r7203002_its_damage_lands_and_adds_as_much_toxic_twice_as_hard() {
            hurts_then_poisons(true, RADIANT_ATTACK);
        }

        #[test]
        fn r4440005_r7203003_its_stats_double_4_1_to_8_2() {
            for (radiant, stats) in [(false, (ATTACK, 1)), (true, (RADIANT_ATTACK, 2))] {
                let s = rounds_on(radiant, json!({}));
                let view = s.stats(ID);
                assert_eq!((view.attack, view.health), stats, "radiant {radiant}");
            }
        }
    }
}
