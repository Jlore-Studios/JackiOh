//! R89: the `destroyed` event carries the dead unit's Radiant face, which a vanished token no longer can
//! (C+ #12.8 Frostspatula remembers kills by definition and face, R409). Absent on a base face: nothing else
//! changes.

use jackioh_engine::testkit::PlayerId::P2;
use jackioh_engine::testkit::*;

use crate::rules::fixtures::combat::plain;
use crate::rules::fixtures::field::playing;
use crate::rules::fixtures::harness::{put, slot};

fn killed(radiant: bool) -> Option<GameEvent> {
    let mut state = playing(&format!("destroyed-face-{radiant}"));
    let unit = put(
        &mut state,
        &plain.id,
        slot(P2, Row::Units, 1),
        json!({ "radiant": radiant }),
    );
    let (mut events, mut rng) = events_and_rng(&state);
    let mut sink = EngineSink::new(&mut state, &mut events, &mut rng);
    deal_damage(
        &mut sink,
        DamageArgs {
            source: None,
            target: DamageTarget::Unit { instance: unit },
            amount: 99,
            flags: None,
        },
    );
    state_check(&mut sink);
    events
        .iter()
        .find(|event| matches!(event, GameEvent::Destroyed { .. }))
        .cloned()
}

mod r89_a_destroyed_unit_s_face {
    use super::*;

    #[test]
    fn r89_a_radiant_unit_s_destroyed_event_says_so() {
        let event = killed(true);
        assert!(
            matches!(
                event,
                Some(GameEvent::Destroyed {
                    radiant: Some(true),
                    ..
                })
            ),
            "expected a destroyed event with radiant: true, got {event:?}"
        );
    }

    #[test]
    fn r89_a_base_face_unit_s_event_carries_no_flag() {
        let event = killed(false);
        assert_eq!(
            event.as_ref().map(|e| e.event_type()),
            Some(GameEventType::Destroyed)
        );
        let carries_flag = match &event {
            Some(event) => serde_json::to_value(event)
                .expect("event serializes")
                .get("radiant")
                .is_some(),
            None => false,
        };
        assert!(!carries_flag);
    }
}

mod r4423000_what_a_card_died_as {
    use super::*;
    use crate::rules::fixtures::field::banner;

    fn died(def_id: &str, died_as: Option<CardType>) -> GameEvent {
        GameEvent::Destroyed {
            instance_id: "c9".into(),
            def_id: def_id.into(),
            owner: P2,
            controller: P2,
            attack: 1,
            max_health: 1,
            killer_id: None,
            radiant: None,
            animated: None,
            died_as,
            token_face: None,
            via: None,
        }
    }

    #[test]
    fn r4423000_an_ordinary_unit_s_destroyed_event_carries_no_died_as() {
        for radiant in [false, true] {
            let event = killed(radiant).expect("a destroyed event");
            let json = serde_json::to_value(&event).expect("event serializes");
            assert!(json.get("diedAs").is_none(), "{json}");
            assert!(query::is_unit_death(&playing("is-unit-death"), &event));
        }
    }

    #[test]
    fn r4423000_is_unit_death_reads_the_printed_face_unless_the_event_says_otherwise() {
        let state = playing("is-unit-death");
        assert!(query::is_unit_death(&state, &died(&plain.id, None)));
        assert!(!query::is_unit_death(
            &state,
            &died(&plain.id, Some(CardType::FieldTrap))
        ));
        assert!(!query::is_unit_death(&state, &died(&banner.id, None)));
        assert!(query::is_unit_death(
            &state,
            &died(&banner.id, Some(CardType::Unit))
        ));
        assert!(!query::is_unit_death(
            &state,
            &GameEvent::DivineShieldLost {
                instance_id: "c9".into()
            }
        ));
    }
}

mod r8817000_a_dead_token_s_summoned_face {
    use super::*;
    use crate::rules::fixtures::harness::{Bench, live_mut, put_at};
    use jackioh_engine::effects::health::set_stats_all;
    use jackioh_engine::zones::TokenFace;

    const TOKEN: &str = "fx-token-rush";

    fn x(n: i32) -> Option<AttackHealth> {
        Some(AttackHealth { attack: n, health: n })
    }

    /// p2's `def_id` in lane 1, changed by `prepare`, then killed; its `destroyed`.
    fn died(def_id: &str, set_to: Option<i32>, prepare: impl FnOnce(&mut CardInstance)) -> GameEvent {
        let mut state = playing("dead-token-face");
        let id = put_at(&mut state, def_id, slot(P2, Row::Units, 1)).id;
        prepare(live_mut(&mut state, &id));
        let mut bench = Bench::new(&state);
        if let Some(n) = set_to {
            let set = set_stats_all(json_as(json!({ "side": "any", "attack": n, "health": n })));
            let mut sink = bench.sink(&mut state);
            let mut ctx = make_context(
                &mut sink,
                None,
                HookOptions {
                    controller: Some(P2),
                    ..Default::default()
                },
            );
            (set.apply)(&mut ctx);
        }
        let instance = find_instance(&state, &id).cloned().expect("it stands");
        let mut sink = bench.sink(&mut state);
        deal_damage(
            &mut sink,
            DamageArgs {
                source: None,
                target: DamageTarget::Unit { instance },
                amount: 99,
                flags: None,
            },
        );
        state_check(&mut sink);
        sink.events
            .iter()
            .find(|event| matches!(event, GameEvent::Destroyed { .. }))
            .cloned()
            .expect("it died")
    }

    #[test]
    fn r8817000_a_dead_x_x_token_s_event_carries_its_summoned_face() {
        for set_to in [None, Some(3)] {
            let event = died(TOKEN, set_to, |token| {
                token.stats_override = x(5);
                token.armor_override = Some(2);
                token.buffs.attack = 4;
            });
            let GameEvent::Destroyed { token_face, .. } = &event else {
                unreachable!("a destroyed");
            };
            let summoned = TokenFace {
                stats_override: x(5),
                armor_override: Some(2),
            };
            assert_eq!(*token_face, Some(summoned), "set to {set_to:?}");
            let GameEvent::Destroyed { token_face, .. } = event.as_rules_read() else {
                unreachable!("a destroyed");
            };
            assert_eq!(token_face, Some(summoned), "the rules read it");
        }
    }

    #[test]
    fn r8817000_no_other_death_carries_one() {
        let buffed = died(&plain.id, None, |unit| unit.buffs.attack = 5);
        let given = died(&plain.id, None, |unit| unit.stats_override = x(5));
        let printed = died(TOKEN, None, |_| ());
        // Set Stats saves an empty face for a token at its printed stats.
        let set = died(TOKEN, Some(3), |_| ());
        for event in [buffed, given, printed, set] {
            let json = serde_json::to_value(&event).expect("event serializes");
            assert!(json.get("tokenFace").is_none(), "{json}");
        }
    }
}
