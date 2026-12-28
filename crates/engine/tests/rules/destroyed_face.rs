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
            killer_controller: None,
            fell: None,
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

mod r8817000_the_face_a_token_was_summoned_with {
    use super::*;
    use crate::rules::fixtures::harness::live_mut;
    use jackioh_engine::effects::{DeadCopy, set_stats_all};
    use jackioh_engine::zones::TokenFace;

    const TOKEN: &str = "fx-token-rush";
    const SIX: AttackHealth = AttackHealth { attack: 6, health: 6 };

    /// `def_id` with `face`, set to 3/3 by Set Stats if `set`, dies: its event, as the log and the rules read it.
    fn death_of(def_id: &str, face: TokenFace, set: bool) -> GameEvent {
        let mut state = playing("token-face");
        let unit = put(&mut state, def_id, slot(P2, Row::Units, 1), json!({}));
        let live = live_mut(&mut state, &unit.id);
        live.stats_override = face.stats_override;
        live.armor_override = face.armor_override;
        live.buffs = AttackHealth { attack: 2, health: 2 };
        let (mut events, mut rng) = events_and_rng(&state);
        let mut sink = EngineSink::new(&mut state, &mut events, &mut rng);
        if set {
            let mut ctx = make_context(
                &mut sink,
                None,
                HookOptions {
                    controller: Some(P2),
                    ..Default::default()
                },
            );
            (set_stats_all(json_as(json!({ "side": "any", "attack": 3, "health": 3 }))).apply)(&mut ctx);
        }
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
        let died = events
            .into_iter()
            .find(|event| matches!(event, GameEvent::Destroyed { .. }));
        died.expect("a destroyed event")
    }

    fn json(event: &GameEvent) -> Value {
        serde_json::to_value(event).expect("event serializes")
    }

    #[test]
    fn r8817000_a_dead_x_x_token_s_event_carries_its_summoned_face() {
        let face = TokenFace {
            stats_override: Some(SIX),
            armor_override: Some(2),
        };
        // R1185002: the summoned X/X, not a later Set Stats'.
        for set in [false, true] {
            let event = death_of(TOKEN, face, set);
            let shown = json!({ "statsOverride": { "attack": 6, "health": 6 }, "armorOverride": 2 });
            assert_eq!(json(&event)["tokenFace"], shown, "set {set}");
            assert_eq!(
                DeadCopy::of_event(&event).and_then(|copy| copy.token_face),
                Some(face)
            );
            assert_eq!(
                json(&event.as_rules_read())["tokenFace"],
                shown,
                "the rules read it"
            );
        }
    }

    #[test]
    fn r8817000_no_other_death_carries_one() {
        let plain_unit = TokenFace {
            stats_override: Some(SIX),
            armor_override: None,
        };
        let none = TokenFace::default();
        for (def_id, face, set) in [
            (plain.id.as_str(), none, false),
            (plain.id.as_str(), plain_unit, false),
            (TOKEN, none, false),
            // Set Stats saves this token's empty face.
            (TOKEN, none, true),
        ] {
            let event = json(&death_of(def_id, face, set));
            assert!(event.get("tokenFace").is_none(), "{event}");
        }
    }
}
