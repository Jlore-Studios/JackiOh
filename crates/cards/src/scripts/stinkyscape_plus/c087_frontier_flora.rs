//! SPEC §8.12 S+ #87 Frontier Flora (R1420, R3535000, R383, R2280000, R1852003, R7619000).
//! R3542000: it prints no stats, so as a Field Spell it stays one while it carries no Plague Counter: its
//! text gives it a stat line (`Script.stat_line_when`) only while it carries one. Its own trigger on
//! `starshipLaunched`, either player's launch, the first time a stay (`first_time`, R7619000), places the declared `counters` (`place_plague`,
//! R471); the first counter owes it its animation at the state check (R2280001): it steps into a unit zone
//! as a Unit, with 3 Attack and 3 Health per counter (a self aura, §10.4 layer 5; the 3 is a formula term,
//! `tests/cross/params.rs`). With no open unit zone it stays a Field Spell. Once animated it stays a Unit;
//! losing every counter leaves a 0/0 that dies.
//! Row: R767000, R3536001, R3536000.

use jackioh_engine::prelude::*;

use crate::first_time::{first_time, first_time_preview};

pub const ID: &str = "stinkyscapeplus-087";

const STATS_PER_COUNTER: i32 = 3;

fn flora() -> Script {
    Script {
        triggers: vec![TriggerDef::new(
            "flora-launch",
            &[GameEventType::StarshipLaunched],
            |ctx, _event| {
                first_time(
                    ctx,
                    vec![place_plague(json_as(json!({ "amount": param(ctx, "counters") })))],
                )
            },
        )],
        stat_line_when: Some(read_hook(|args| plague_on(args.self_) > 0)),
        aura: Some(aura_hook(|args| {
            let counters = plague_on(args.self_);
            if counters == 0 {
                return Vec::new();
            }
            let id = args.self_.id.clone();
            vec![AuraEntry {
                applies: Box::new(move |card: &CardInstance| card.id == id),
                mod_: StatMod {
                    attack: Some(counters * STATS_PER_COUNTER),
                    max_health: Some(counters * STATS_PER_COUNTER),
                    ..StatMod::default()
                },
            }]
        })),
        preview: Some(first_time_preview("The first time a Starship is launched")),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    // One script serves both faces: the Radiant face's 4 counters are the declared `counters`.
    let base = flora();
    CardScripts {
        radiant: base.clone(),
        base,
    }
}

/// R767000: replays before issue #7619, whose script ran an Evolve text.
pub fn script_before_7619() -> CardScripts {
    before_7619::script()
}

mod before_7619 {
    use jackioh_engine::prelude::*;

    const STATS_PER_COUNTER: i32 = 3;

    fn flora() -> Script {
        Script {
            triggers: vec![TriggerDef::new(
                "flora-launch",
                &[GameEventType::StarshipLaunched],
                |_ctx, _event| vec![evolve(json_as(json!({ "target": { "of": "self" } })))],
            )],
            evolve: Some(hook(|ctx| {
                vec![place_plague(json_as(json!({ "amount": param(&*ctx, "counters") })))]
            })),
            stat_line_when: Some(read_hook(|args| plague_on(args.self_) > 0)),
            aura: Some(aura_hook(|args| {
                let counters = plague_on(args.self_);
                if counters == 0 {
                    return Vec::new();
                }
                let id = args.self_.id.clone();
                vec![AuraEntry {
                    applies: Box::new(move |card: &CardInstance| card.id == id),
                    mod_: StatMod {
                        attack: Some(counters * STATS_PER_COUNTER),
                        max_health: Some(counters * STATS_PER_COUNTER),
                        ..StatMod::default()
                    },
                }]
            })),
            ..Script::default()
        }
    }

    pub fn script() -> CardScripts {
        let base = flora();
        CardScripts {
            radiant: base.clone(),
            base,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use jackioh_engine::effects::place_plague;
    use crate::testing::*;

    fn board(seed: &str, radiant: bool, owner: PlayerId, p2_field: Value) -> (Scenario, String) {
        let flora = json!([{ "def": ID, "lane": 2, "radiant": radiant }]);
        let (p1, p2) = if owner == P1 {
            (json!({ "backrow": flora, "hand": [ID] }), json!({ "field": p2_field }))
        } else {
            (json!({ "hand": [ID] }), json!({ "backrow": flora, "field": p2_field }))
        };
        built_starship(seed, json!([{ "def": AP_ROUNDS, "lane": 1 }]), p1, p2)
    }

    fn animated(s: &Scenario) -> usize {
        s.events().iter().filter(|event| matches!(event, GameEvent::Animated { .. })).count()
    }

    #[test]
    fn r3542000_played_it_stays_a_field_spell() {
        let mut s = crate::scenario(json!({
            "p1": { "mana": 10, "hand": [ID], "library": crate::filler(3) },
            "p2": { "hand": crate::filler(1), "library": crate::filler(3) },
        }));
        s.play(ID, json!({ "zone": 2 }));
        let flora = s.backrow(P1, 2).expect("it stays in the backrow");
        assert_eq!(flora.def_id, ID);
        assert!(s.unit(P1, 2).is_none());
        assert_eq!(animated(&s), 0);
    }

    mod base {
        use super::*;

        #[test]
        fn r3542000_a_launch_animates_it_as_a_6_6() {
            let (mut s, ship) = board("s087-base", false, P1, json!([]));
            let flora = s.backrow(P1, 2).expect("the Flora");
            launch_starship(&mut s, &ship);
            let card = s.card(&flora).clone();
            assert!(card.memory.get(crate::first_time::MARK).is_some());
            assert_eq!(plague_on(&card), 2);
            assert!(matches!(card.zone, Zone::Field { row: Row::Units, lane: 2, .. }), "{:?}", card.zone);
            assert_eq!(animated(&s), 1);
            s.expect_stats(&flora, json!({ "attack": 6, "health": 6 }));
        }

        #[test]
        fn each_counter_gives_it_3_3() {
            let (mut s, ship) = board("s087-counters", false, P1, json!([]));
            let flora = s.backrow(P1, 2).expect("the Flora");
            launch_starship(&mut s, &ship);
            run_as(
                &mut s,
                place_plague(json_as(json!({ "amount": 1, "target": { "of": "instance", "instanceId": flora.id } }))),
                P1,
            );
            s.expect_stats(&flora, json!({ "attack": 9, "health": 9 }));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r3542000_4_counters_a_12_12() {
            let (mut s, ship) = board("s087-radiant", true, P1, json!([]));
            let flora = s.backrow(P1, 2).expect("the Flora");
            launch_starship(&mut s, &ship);
            assert_eq!(plague_on(s.card(&flora)), 4);
            s.expect_stats(&flora, json!({ "attack": 12, "health": 12 }));
        }
    }

    #[test]
    fn either_players_launch_counts() {
        let (mut s, ship) = board("s087-theirs", false, P2, json!([]));
        let flora = s.backrow(P2, 2).expect("the Flora");
        launch_starship(&mut s, &ship);
        assert!(first_time_spent(&s, &flora));
        s.expect_stats(&flora, json!({ "attack": 6, "health": 6 }));
    }

    #[test]
    fn r3542000_with_every_unit_zone_full_it_stays_with_its_counters() {
        let (mut s, ship) = board("s087-full", false, P2, json!([VANILLA, VANILLA, VANILLA, VANILLA, VANILLA]));
        let flora = s.backrow(P2, 2).expect("the Flora");
        launch_starship(&mut s, &ship);
        let card = s.card(&flora).clone();
        assert_eq!(plague_on(&card), 2);
        assert!(matches!(card.zone, Zone::Field { row: Row::Backrow, lane: 2, .. }), "{:?}", card.zone);
        assert_eq!(animated(&s), 0);
    }
}
