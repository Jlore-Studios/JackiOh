//! SPEC §8.12 S+ #151 Volcanic Rounds (§4.4, R1420, R3535000, R4285001, R4783001).
//! Equip fuses a piece into a Unit (R1086), which carries the rider. R4783001: the hit lands as damage, then
//! a surviving target gains Burn equal to the damage dealt (§4.4 step 7, beside R3540002's riders); none if it
//! dealt none or killed. `script_v0_6_13h` keeps the old "Damage dealt Burns" (the hit becomes Burn, no
//! damage, R3540003) for replays through v0.6.13h (R767000).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-151";

fn rounds() -> Script {
    Script {
        static_flags: Some(StaticFlags {
            damage_also_burns: Some(true),
            ..StaticFlags::default()
        }),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: rounds(),
        radiant: rounds(),
    }
}

fn rounds_v0_6_13h() -> Script {
    Script {
        static_flags: Some(StaticFlags {
            damage_burns: Some(true),
            ..StaticFlags::default()
        }),
        ..Script::default()
    }
}

/// R767000: replays through v0.6.13h fold under it (`KEPT_SCRIPTS`).
pub fn script_v0_6_13h() -> CardScripts {
    CardScripts {
        base: rounds_v0_6_13h(),
        radiant: rounds_v0_6_13h(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{built_starship, hits, launch_starship, weapon_board};
    use jackioh_engine::query::{burn_on, hero_burn_of};
    use jackioh_engine::testkit::*;

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    const TARGET: &str = "stand-in (1) 0/30";
    const ARMORED: &str = "stand-in (1) 0/30 Armor 2";
    const DOOMED: &str = "stand-in (1) 0/1";
    const HOST: &str = "stand-in (1) 4/4 R12/12";

    const ATTACK: i32 = 6;
    const RADIANT_ATTACK: i32 = 12;
    const ARMOR: i32 = 2;
    const TARGET_HEALTH: i32 = 30;

    fn rounds_on(radiant: bool, p2: Value) -> Scenario {
        weapon_board(
            "s151",
            json!({ "field": [{ "def": ID, "radiant": radiant }] }),
            p2,
        )
    }

    fn burn_of(s: &Scenario, id: &str) -> i32 {
        burn_on(s.card(id))
    }

    fn burned(events: &[GameEvent]) -> bool {
        events.iter().any(|event| {
            matches!(
                event,
                GameEvent::CounterChanged {
                    counter: CounterKind::Burn,
                    ..
                }
            )
        })
    }

    fn strikes(radiant: bool, attack: i32) {
        let mut s = rounds_on(radiant, json!({ "field": [TARGET] }));
        let target = s.unit_at(P2, 1).id;
        s.attack(ID, target.as_str());
        assert_eq!(hits(s.last_events()), vec![(target.clone(), attack)], "radiant {radiant}");
        assert_eq!(burn_of(&s, &target), attack, "radiant {radiant}");
        s.expect_stats(target.as_str(), json!({ "health": TARGET_HEALTH - attack }));
    }

    /// R3540003: the attack deals nothing and Burns the attack.
    fn converts(radiant: bool, attack: i32) {
        let mut s = rounds_on(radiant, json!({ "field": [TARGET] }));
        let target = s.unit_at(P2, 1).id;
        s.attack(ID, target.as_str());
        assert!(hits(s.last_events()).is_empty(), "radiant {radiant}");
        assert_eq!(burn_of(&s, &target), attack, "radiant {radiant}");
        s.expect_stats(target.as_str(), json!({ "health": TARGET_HEALTH }));
    }

    mod base {
        use super::*;

        #[test]
        fn r4783001_its_hit_deals_its_attack_and_then_burns_as_much() {
            strikes(false, ATTACK);
        }

        #[test]
        fn r4783001_it_burns_the_enemy_hero_as_much_as_it_hurt_it() {
            let mut s = rounds_on(false, json!({}));
            s.attack(ID, "hero");
            assert_eq!(hits(s.last_events()), vec![("hero-p2".to_string(), ATTACK)]);
            assert_eq!(hero_burn_of(s.state(), P2), ATTACK);
            s.expect_health(P2, HERO_HEALTH - ATTACK);
        }

        #[test]
        fn r4783001_the_burn_is_what_got_past_armor() {
            let mut s = rounds_on(false, json!({ "field": [ARMORED] }));
            let target = s.unit_at(P2, 1).id;
            s.attack(ID, target.as_str());
            assert_eq!(hits(s.last_events()), vec![(target.clone(), ATTACK - ARMOR)]);
            assert_eq!(burn_of(&s, &target), ATTACK - ARMOR);
        }

        #[test]
        fn r4783001_a_hit_that_kills_burns_nothing() {
            let mut s = rounds_on(false, json!({ "field": [DOOMED] }));
            let target = s.unit_at(P2, 1).id;
            s.attack(ID, target.as_str());
            assert_eq!(hits(s.last_events()), vec![(target, ATTACK)]);
            assert!(s.unit(P2, 1).is_none());
            assert!(!burned(s.last_events()));
        }

        #[test]
        fn r4783001_equipped_into_a_unit_its_host_burns_what_it_deals() {
            let mut s = weapon_board(
                "s151-equip",
                json!({ "hand": [ID], "field": [HOST], "mana": 10 }),
                json!({ "field": [TARGET] }),
            );
            let host = s.unit_at(P1, 1).id;
            let target = s.unit_at(P2, 1).id;
            crate::give_equip(&mut s, ID);
            s.play(ID, json!({ "zone": 1, "equip": true }));
            let attack = s.stats(host.as_str()).attack;
            s.attack(host.as_str(), target.as_str());
            assert_eq!(hits(s.last_events()), vec![(target.clone(), attack)]);
            assert_eq!(burn_of(&s, &target), attack);
        }

        #[test]
        fn r4783001_a_launched_starship_carries_the_rider_and_no_conversion() {
            let (mut s, ship) = built_starship(
                "s151-ship",
                json!([{ "def": ID, "lane": 2 }]),
                json!({}),
                json!({}),
            );
            launch_starship(&mut s, &ship);
            let flags = jackioh_engine::scripts::flags_of(s.state(), s.card(ship.as_str()));
            assert_eq!(flags.damage_also_burns, Some(true));
            assert_eq!(flags.damage_burns, None);
        }

        #[test]
        fn r767000_r3540003_the_script_kept_for_v0_6_13h_converts_each_hit_into_burn() {
            crate::under_kept(ID, script_v0_6_13h(), || {
                converts(false, ATTACK);
                converts(true, RADIANT_ATTACK);
            });
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4783001_its_hit_deals_its_attack_and_then_burns_as_much_twice_as_hard() {
            strikes(true, RADIANT_ATTACK);
        }

        #[test]
        fn its_stats_are_doubled() {
            let s = rounds_on(true, json!({}));
            let view = s.stats(ID);
            assert_eq!((view.attack, view.health), (RADIANT_ATTACK, 2));
        }
    }
}
