//! SPEC §8.12 S+ #150 Scorching Rounds (R1420, R3535000, R4285001).
//! Equip fuses a piece into a Unit (R1086), which carries the rider. R9131007: each hit its target survives
//! adds as much Burn as it dealt; none if it dealt nothing or killed. Before #9131 it added a number (R3540002):
//! `script_before_9131` keeps 5 (Radiant 10), `script_before_balance_vi` the 4 (8) before #8341 and
//! `script_v0_6_13h` the 3 (6) of then (R767000).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-150";

const BURNS: i32 = 5;

const RADIANT_BURNS: i32 = 10;

const BURNS_BEFORE_BALANCE_VI: i32 = 4;
const RADIANT_BURNS_BEFORE_BALANCE_VI: i32 = 8;

const BURNS_V0_6_13C: i32 = 3;
const RADIANT_BURNS_V0_6_13C: i32 = 6;

fn rounds(burns: i32) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            burns_on_damage: Some(burns),
            ..StaticFlags::default()
        }),
        ..Script::default()
    }
}

/// R9131007: "Damage Burns."
pub fn script() -> CardScripts {
    let face = || Script {
        static_flags: Some(StaticFlags {
            damage_also_burns: Some(true),
            ..StaticFlags::default()
        }),
        ..Script::default()
    };
    CardScripts {
        base: face(),
        radiant: face(),
    }
}

/// R767000: before #9131, "Damage also Burns N" (R3540002).
pub fn script_before_9131() -> CardScripts {
    CardScripts {
        base: rounds(BURNS),
        radiant: rounds(RADIANT_BURNS),
    }
}

pub fn script_before_balance_vi() -> CardScripts {
    CardScripts {
        base: rounds(BURNS_BEFORE_BALANCE_VI),
        radiant: rounds(RADIANT_BURNS_BEFORE_BALANCE_VI),
    }
}

/// R767000: Burns 3 (Radiant 6) through v0.6.13h.
pub fn script_v0_6_13h() -> CardScripts {
    CardScripts {
        base: rounds(BURNS_V0_6_13C),
        radiant: rounds(RADIANT_BURNS_V0_6_13C),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::query::{burn_on, hero_burn_of};
    use crate::testing::*;

    const TARGET: &str = "stand-in (1) 0/30";
    const DOOMED: &str = "stand-in (1) 0/1";
    const HOST: &str = "stand-in (1) 4/4 R12/12";

    const ATTACK: i32 = 5;
    const RADIANT_ATTACK: i32 = 10;

    fn rounds_on(radiant: bool, p2: Value) -> Scenario {
        weapon_board(
            "s150",
            json!({ "field": [card_spec(ID, radiant)] }),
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

    fn strikes(radiant: bool, attack: i32, burns: i32) {
        let mut s = rounds_on(radiant, json!({ "field": [TARGET] }));
        let target = s.unit_at(P2, 1).id;
        s.attack(ID, target.as_str());
        assert_eq!(hits(s.last_events()), vec![(target.clone(), attack)], "radiant {radiant}");
        assert_eq!(burn_of(&s, &target), burns, "radiant {radiant}");
    }

    mod base {
        use super::*;

        #[test]
        fn r9131007_it_burns_what_it_hits_that_much_and_the_target_survives() {
            strikes(false, ATTACK, ATTACK);
        }

        #[test]
        fn r3540002_a_hit_that_kills_adds_nothing() {
            let mut s = rounds_on(false, json!({ "field": [DOOMED] }));
            let target = s.unit_at(P2, 1).id;
            s.attack(ID, target.as_str());
            assert_eq!(hits(s.last_events()), vec![(target, ATTACK)]);
            assert!(s.unit(P2, 1).is_none());
            assert!(!burned(s.last_events()));
        }

        #[test]
        fn r3540002_it_burns_the_enemy_hero_it_hits() {
            let mut s = rounds_on(false, json!({}));
            s.attack(ID, "hero");
            assert_eq!(hits(s.last_events()), vec![("hero-p2".to_string(), ATTACK)]);
            assert_eq!(hero_burn_of(s.state(), P2), BURNS);
            s.expect_health(P2, HERO_HEALTH - ATTACK);
        }

        #[test]
        fn r9131007_equipped_into_a_unit_its_host_carries_the_rider() {
            let mut s = weapon_board(
                "s150-equip",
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
        fn r9131007_a_launched_starship_carries_the_rider() {
            let (mut s, ship) = built_starship(
                "s150-ship",
                json!([{ "def": ID, "lane": 2 }]),
                json!({}),
                json!({}),
            );
            launch_starship(&mut s, &ship);
            assert_eq!(
                jackioh_engine::scripts::flags_of(s.state(), s.card(ship.as_str())).damage_also_burns,
                Some(true)
            );
        }

        /// R767000: `run` under the v0.6.13h script and its declared `burns`, 3 (Radiant 6).
        fn through_v0_6_13h<T>(run: impl FnOnce() -> T) -> T {
            crate::under_kept_as(
                ID,
                script_v0_6_13h(),
                |def| {
                    def.params = Some(vec![json_as(json!({
                        "key": "burns",
                        "base": BURNS_V0_6_13C,
                        "radiant": RADIANT_BURNS_V0_6_13C,
                        "better": "up",
                        "step": 1,
                        "min": 1,
                    }))]);
                },
                run,
            )
        }

        #[test]
        fn r767000_the_script_kept_for_v0_6_13h_burns_3_and_6_on_the_radiant_face() {
            through_v0_6_13h(|| {
                strikes(false, ATTACK, BURNS_V0_6_13C);
                strikes(true, RADIANT_ATTACK, RADIANT_BURNS_V0_6_13C);
            });
        }

        /// R767000: `run` under the script kept from before #8341 and its declared `burns`, 4
        /// (Radiant 8).
        fn before_balance_vi<T>(run: impl FnOnce() -> T) -> T {
            crate::under_kept_as(
                ID,
                script_before_balance_vi(),
                |def| {
                    def.params = Some(vec![json_as(json!({
                        "key": "burns",
                        "base": BURNS_BEFORE_BALANCE_VI,
                        "radiant": RADIANT_BURNS_BEFORE_BALANCE_VI,
                        "better": "up",
                        "step": 1,
                        "min": 1,
                    }))]);
                },
                run,
            )
        }

        #[test]
        fn r767000_the_script_kept_from_before_balance_vi_burns_4_and_8_on_the_radiant_face() {
            before_balance_vi(|| {
                strikes(false, ATTACK, BURNS_BEFORE_BALANCE_VI);
                strikes(true, RADIANT_ATTACK, RADIANT_BURNS_BEFORE_BALANCE_VI);
            });
        }

        #[test]
        fn r767000_the_script_kept_from_before_9131_burns_5_and_10_however_hard_it_hits() {
            crate::under_kept(ID, script_before_9131(), || {
                for (radiant, attack, burns) in [(false, ATTACK, BURNS), (true, RADIANT_ATTACK, RADIANT_BURNS)] {
                    let mut s = rounds_on(radiant, json!({ "field": [TARGET] }));
                    s.card_mut(ID).buffs.attack = 1;
                    let target = s.unit_at(P2, 1).id;
                    s.attack(ID, target.as_str());
                    assert_eq!(hits(s.last_events()), vec![(target.clone(), attack + 1)], "radiant {radiant}");
                    assert_eq!(burn_of(&s, &target), burns, "radiant {radiant}");
                }
            });
        }

        #[test]
        fn r9131007_a_buffed_attack_burns_as_much_more() {
            let mut s = rounds_on(false, json!({ "field": [TARGET] }));
            s.card_mut(ID).buffs.attack = 1;
            let target = s.unit_at(P2, 1).id;
            s.attack(ID, target.as_str());
            assert_eq!(burn_of(&s, &target), ATTACK + 1);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r9131007_it_burns_what_it_hits_that_much_twice_as_hard() {
            strikes(true, RADIANT_ATTACK, RADIANT_ATTACK);
        }

        #[test]
        fn its_stats_are_doubled() {
            let s = rounds_on(true, json!({}));
            let view = s.stats(ID);
            assert_eq!((view.attack, view.health), (10, 2));
        }
    }
}
