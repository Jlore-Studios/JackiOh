//! SPEC §8.12 S+ #152 Venomous Rounds (R1420, R3535000, R4285001, R767000, R9131007).
//! Equip fuses a piece into a Unit (R1086), which carries the rider. R3540002: each hit its target survives
//! adds N Toxic after the hit; none if it dealt nothing or killed. N is the declared `toxic` (R386) per face,
//! so an Equip adds it to the host's and a launched Starship carries it.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-152";

const TOXIC: i32 = 2;

const RADIANT_TOXIC: i32 = 4;

fn rounds(toxic: i32) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            toxic_on_damage: Some(toxic),
            ..StaticFlags::default()
        }),
        ..Script::default()
    }
}

/// R9131007: "Damage applies Toxic."
pub fn script() -> CardScripts {
    let face = || Script {
        static_flags: Some(StaticFlags {
            damage_also_toxic: Some(true),
            ..StaticFlags::default()
        }),
        ..Script::default()
    };
    CardScripts {
        base: face(),
        radiant: face(),
    }
}

/// R767000: before #9131, "Damage also applies Toxic N" (R3540002).
pub fn script_before_9131() -> CardScripts {
    CardScripts {
        base: rounds(TOXIC),
        radiant: rounds(RADIANT_TOXIC),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::query::{hero_toxic_of, toxic_on};
    use crate::testing::*;

    const TARGET: &str = "stand-in (1) 0/30";
    const DOOMED: &str = "stand-in (1) 0/1";
    const HOST: &str = "stand-in (1) 4/4 R12/12";

    const ATTACK: i32 = 1;
    const RADIANT_ATTACK: i32 = 2;

    fn rounds_on(radiant: bool, p2: Value) -> Scenario {
        weapon_board(
            "s152",
            json!({ "field": [card_spec(ID, radiant)] }),
            p2,
        )
    }

    fn toxic_of(s: &Scenario, id: &str) -> i32 {
        toxic_on(s.card(id))
    }

    fn toxified(events: &[GameEvent]) -> bool {
        events.iter().any(|event| {
            matches!(
                event,
                GameEvent::CounterChanged {
                    counter: CounterKind::Toxic,
                    ..
                }
            )
        })
    }

    fn strikes(radiant: bool, attack: i32, toxic: i32) {
        let mut s = rounds_on(radiant, json!({ "field": [TARGET] }));
        let target = s.unit_at(P2, 1).id;
        s.attack(ID, target.as_str());
        assert_eq!(hits(s.last_events()), vec![(target.clone(), attack)], "radiant {radiant}");
        assert_eq!(toxic_of(&s, &target), toxic, "radiant {radiant}");
    }

    /// The Attack its host hits with once Equipped, and the Toxic that hit leaves.
    fn equipped() -> (i32, i32) {
        let mut s = weapon_board(
            "s152-equip",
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
        (attack, toxic_of(&s, &target))
    }

    /// R767000: "Damage also applies Toxic N", whatever the hit dealt, before #9131.
    #[test]
    fn r3540002_r767000_the_kept_script_adds_its_printed_number() {
        crate::under_kept(ID, script_before_9131(), || {
            strikes(false, ATTACK, TOXIC);
            strikes(true, RADIANT_ATTACK, RADIANT_TOXIC);
            assert_eq!(equipped().1, TOXIC);
        });
    }

    mod base {
        use super::*;

        #[test]
        fn r9131007_it_applies_that_much_toxic_to_what_it_hits_and_the_target_survives() {
            strikes(false, ATTACK, ATTACK);
        }

        #[test]
        fn r9131007_a_hit_that_kills_adds_nothing() {
            let mut s = rounds_on(false, json!({ "field": [DOOMED] }));
            let target = s.unit_at(P2, 1).id;
            s.attack(ID, target.as_str());
            assert_eq!(hits(s.last_events()), vec![(target, ATTACK)]);
            assert!(s.unit(P2, 1).is_none());
            assert!(!toxified(s.last_events()));
        }

        #[test]
        fn r9131007_it_applies_toxic_to_the_enemy_hero_it_hits() {
            let mut s = rounds_on(false, json!({}));
            s.attack(ID, "hero");
            assert_eq!(hits(s.last_events()), vec![("hero-p2".to_string(), ATTACK)]);
            assert_eq!(hero_toxic_of(s.state(), P2), ATTACK);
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
                "s152-ship",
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
        fn r9131007_it_applies_that_much_toxic_to_what_it_hits() {
            strikes(true, RADIANT_ATTACK, RADIANT_ATTACK);
        }

        #[test]
        fn its_stats_are_doubled() {
            let s = rounds_on(true, json!({}));
            let view = s.stats(ID);
            assert_eq!((view.attack, view.health), (2, 10));
        }
    }
}
