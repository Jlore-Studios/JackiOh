//! SPEC §8.12 S+ #149 Flaming Rounds (R1420, R3535000, R4285001, R767000, R9131007).
//! Equip fuses a piece into a Unit (R1086), which carries the rider. R3540002: each hit its target survives
//! adds N Burn after the hit; a hit that dealt nothing or killed adds nothing. N is the declared `burns`
//! (R386) per face, so an Equip adds it to the host's and a launched Starship carries it.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-149";

const BURNS: i32 = 2;

const RADIANT_BURNS: i32 = 4;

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

#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::query::{burn_on, hero_burn_of};
    use crate::testing::*;

    const TARGET: &str = "stand-in (1) 0/30";
    const DOOMED: &str = "stand-in (1) 0/1";
    const HOST: &str = "stand-in (1) 4/4 R12/12";

    const ATTACK: i32 = 2;
    const RADIANT_ATTACK: i32 = 4;

    fn rounds_on(radiant: bool, p2: Value) -> Scenario {
        weapon_board(
            "s149",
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

    /// The Attack its host hits with once Equipped, and the Burn that hit leaves.
    fn equipped() -> (i32, i32) {
        let mut s = weapon_board(
            "s149-equip",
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
        (attack, burn_of(&s, &target))
    }

    /// R767000: "Damage also Burns N", whatever the hit dealt, before #9131.
    #[test]
    fn r3540002_r767000_the_kept_script_adds_its_printed_number() {
        crate::under_kept(ID, script_before_9131(), || {
            strikes(false, ATTACK, BURNS);
            strikes(true, RADIANT_ATTACK, RADIANT_BURNS);
            assert_eq!(equipped().1, BURNS);
        });
    }

    mod base {
        use super::*;

        #[test]
        fn r9131007_it_burns_what_it_hits_that_much_and_the_target_survives() {
            strikes(false, ATTACK, ATTACK);
        }

        #[test]
        fn r9131007_a_hit_that_kills_adds_nothing() {
            let mut s = rounds_on(false, json!({ "field": [DOOMED] }));
            let target = s.unit_at(P2, 1).id;
            s.attack(ID, target.as_str());
            assert_eq!(hits(s.last_events()), vec![(target, ATTACK)]);
            assert!(s.unit(P2, 1).is_none());
            assert!(!burned(s.last_events()));
        }

        #[test]
        fn r9131007_it_burns_the_enemy_hero_it_hits() {
            let mut s = rounds_on(false, json!({}));
            s.attack(ID, "hero");
            assert_eq!(hits(s.last_events()), vec![("hero-p2".to_string(), ATTACK)]);
            assert_eq!(hero_burn_of(s.state(), P2), ATTACK);
            s.expect_health(P2, HERO_HEALTH - ATTACK);
        }

        #[test]
        fn r9131007_equipped_into_a_unit_its_host_carries_the_rider() {
            let (attack, marks) = equipped();
            assert!(attack > ATTACK, "the host's own Attack too");
            assert_eq!(marks, attack, "its host's whole hit");
        }

        #[test]
        fn r9131007_a_launched_starship_carries_the_rider() {
            let (mut s, ship) = built_starship(
                "s149-ship",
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
    }

    mod radiant {
        use super::*;

        #[test]
        fn r9131007_it_burns_what_it_hits_that_much() {
            strikes(true, RADIANT_ATTACK, RADIANT_ATTACK);
        }

        #[test]
        fn its_stats_are_doubled() {
            let s = rounds_on(true, json!({}));
            let view = s.stats(ID);
            assert_eq!((view.attack, view.health), (4, 2));
        }
    }
}
