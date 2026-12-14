//! B5 E7 set health (`effects/health.rs`, Classic #29) and E8 heal into damage: the this-turn modifier
//! `replacements.rs` leaves after converting a heal, and what a heal meets under it.

use jackioh_engine::effects::{heal, set_health};
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::damage_combat::{
    blood_moon, gambit, grunt, playing, recorder, replays_to, vital_kill,
};
use crate::rules::fixtures::harness::{Bench, events_of_type, in_hand, put_at, slot};

/// The effects applied with `self_id`'s card, as it stands, as `self`.
fn apply(bench: &mut Bench, state: &mut GameState, effects: &[Effect], self_id: Option<&str>) {
    let self_: Option<CardInstance> = self_id.map(|id| {
        find_instance(&*state, id)
            .expect("the card is in the state")
            .clone()
    });
    let mut engine = bench.sink(state);
    let mut ctx = make_context(&mut engine, self_.as_ref(), HookOptions::default());
    apply_effects(effects, &mut ctx);
}

fn of_type(events: &[GameEvent], kind: GameEventType) -> Value {
    serde_json::to_value(events_of_type(events, kind)).expect("events serialize")
}

mod e7_set_health {
    use super::*;

    #[test]
    fn sets_either_hero_s_health_up_or_down_with_no_pipeline_no_damage_no_heal_no_replacement() {
        let mut state = playing("dc-set-health");
        let self_ = put_at(&mut state, &grunt.id, slot(P1, Row::Units, 1));
        put_at(&mut state, &gambit.id, slot(P1, Row::Backrow, 1));
        state.players[P1].hero.armor = 5;
        state.players[P2].hero.health = 40;
        let mut sink = Bench::new(&state);
        {
            let mut engine = sink.sink(&mut state);
            let mut ctx = make_context(&mut engine, Some(&self_), HookOptions::default());
            apply_effects(
                &[
                    set_health(json_as(json!({ "to": { "of": "enemyHero" }, "value": 13 }))),
                    set_health(json_as(json!({ "to": { "of": "selfHero" }, "value": 13 }))),
                ],
                &mut ctx,
            );
            assert_eq!(ctx.state.players[P2].hero.health, 13);
            assert_eq!(ctx.state.players[P1].hero.health, 13);
            // Down to 0 is no hit either: a Final Gambit has nothing to answer.
            apply_effects(
                &[set_health(json_as(
                    json!({ "to": { "of": "selfHero" }, "value": 0 }),
                ))],
                &mut ctx,
            );
            assert_eq!(ctx.state.players[P1].hero.health, 0);
        }
        assert_eq!(
            of_type(&sink.events, GameEventType::HealthSet),
            json!([
                { "type": "healthSet", "player": "p2", "health": 13, "sourceId": self_.id },
                { "type": "healthSet", "player": "p1", "health": 13, "sourceId": self_.id },
                { "type": "healthSet", "player": "p1", "health": 0, "sourceId": self_.id },
            ])
        );
        assert_eq!(of_type(&sink.events, GameEventType::Damage), json!([]));
        assert_eq!(of_type(&sink.events, GameEventType::Healed), json!([]));
        assert_eq!(of_type(&sink.events, GameEventType::TrapFired), json!([]));
    }

    #[test]
    fn a_target_that_is_not_a_hero_fizzles() {
        let mut state = playing("dc-set-health-unit");
        let self_ = put_at(&mut state, &grunt.id, slot(P1, Row::Units, 1));
        let mut sink = Bench::new(&state);
        apply(
            &mut sink,
            &mut state,
            &[set_health(json_as(
                json!({ "to": { "of": "self" }, "value": 13 }),
            ))],
            Some(self_.id.as_str()),
        );
        assert_eq!(sink.events, Vec::<GameEvent>::new());
    }

    #[test]
    fn r97_the_event_is_public_to_both_seats_and_the_game_replays() {
        let mut state = playing("dc-set-health-view");
        let Some(spell) = in_hand(&mut state, &vital_kill.id, P1, 1).into_iter().next() else {
            panic!("no spell");
        };
        let mut game = recorder(&state);
        game.play(json!({
            "type": "play",
            "instanceId": spell.id,
            "targets": [{ "pick": "hero", "player": "p2" }],
            "playerId": "p1",
        }));
        for viewer in [P1, P2] {
            let seen: Vec<Value> = view_for(game.state(), viewer)
                .events
                .iter()
                .filter(|event| event.event_type() == GameEventType::HealthSet)
                .map(|event| serde_json::to_value(event).expect("an event serializes"))
                .collect();
            assert_eq!(
                seen,
                vec![json!({ "type": "healthSet", "player": "p2", "health": 13, "sourceId": spell.id })]
            );
        }
        assert!(replays_to(&game.start, &game.log, game.state()));
    }
}

mod e8_convert_healing {
    use super::*;

    /// The rest-of-turn modifier a converting replacement leaves (`replacements::healing_replaced`).
    fn convert_heals(sink: &mut Bench, state: &mut GameState, converter: &CardInstance) {
        let turn = state.turn;
        add_modifier(
            &mut sink.sink(state),
            P2,
            ModifierExpiry::ThisTurn { turn },
            ModifierKind::HealToDamage {
                converter_id: converter.id.clone(),
            },
        );
    }

    #[test]
    fn under_the_this_turn_modifier_heals_on_its_controller_s_enemies_become_pierce_damage_from_the_card() {
        let mut state = playing("dc-convert");
        let moon = put_at(&mut state, &blood_moon.id, slot(P2, Row::Backrow, 2));
        find_instance_mut(&mut state, &moon.id)
            .expect("the card is in the state")
            .face_up = Some(true);
        let mut sink = Bench::new(&state);
        convert_heals(&mut sink, &mut state, &moon);
        let mods = serde_json::to_value(&state.players[P2].mods).expect("mods serialize");
        let Value::Array(mods) = mods else {
            panic!("a list of modifiers");
        };
        assert_eq!(mods.len(), 1);
        let mut only = mods[0].clone();
        assert!(only.get("id").is_some_and(Value::is_string));
        if let Value::Object(fields) = &mut only {
            fields.remove("id");
        }
        assert_eq!(
            only,
            json!({ "kind": "healToDamage", "converterId": moon.id, "expiry": { "until": "thisTurn", "turn": state.turn } })
        );
        state.players[P1].hero.armor = 2;
        heal_hero(&mut sink.sink(&mut state), P1, 7);
        assert_eq!(state.players[P1].hero.health, 23);
        // An enemy unit: a heal of 3 on it deals 3.
        let body = put_at(&mut state, &grunt.id, slot(P1, Row::Units, 1));
        apply(
            &mut sink,
            &mut state,
            &[heal(json_as(
                json!({ "target": { "of": "instance", "instanceId": body.id }, "amount": 3 }),
            ))],
            Some(body.id.as_str()),
        );
        assert_eq!(
            find_instance(&state, &body.id)
                .expect("the card is in the state")
                .damage,
            3
        );
        // The badge both seats read says what it does (R169).
        let label = "Healing on your enemies deals Pierce damage instead";
        assert_eq!(
            view_for(&state, P2)
                .you
                .modifiers
                .iter()
                .map(|m| m.label.clone())
                .collect::<Vec<_>>(),
            vec![label.to_string()]
        );
        assert_eq!(
            view_for(&state, P1)
                .opponent
                .modifiers
                .iter()
                .map(|m| m.label.clone())
                .collect::<Vec<_>>(),
            vec![label.to_string()]
        );
    }

    #[test]
    fn a_converted_heal_is_a_new_damage_instance_divine_shield_and_the_lethal_window_meet_it() {
        let mut state = playing("dc-convert-lethal");
        let moon = put_at(&mut state, &blood_moon.id, slot(P2, Row::Backrow, 2));
        let mut sink = Bench::new(&state);
        convert_heals(&mut sink, &mut state, &moon);
        put_at(&mut state, &gambit.id, slot(P1, Row::Backrow, 1));
        state.players[P1].hero.health = 3;
        heal_hero(&mut sink.sink(&mut state), P1, 5);
        // p1's Final Gambit sent the 5 to p2's hero.
        assert_eq!(state.players[P1].hero.health, 3);
        assert_eq!(state.players[P2].hero.health, 25);
        assert_eq!(events_of_type(&sink.events, GameEventType::Redirected).len(), 1);
    }
}

/// R7346000: a heal a Spell's effect list makes, which a face-down Blood Moon fires on and turns into
/// Pierce damage, is the Trap's hit in the fuzz monitor's run record, not the Spell's, so I21 (§6.1, R4453000)
/// lets it reach a Unit Immune to Spells.
mod r7346000 {
    use super::*;
    use crate::rules::fixtures::damage_combat::pile_on;
    use jackioh_engine::testkit::seams::{
        SpanBy, close_stream, open_stream, start_run_record, take_run_record,
    };

    #[test]
    fn r7346000_a_heal_a_trap_turns_into_damage_in_a_spell_s_run_is_the_trap_s_hit() {
        let mut state = playing("r7346000");
        let moon = put_at(&mut state, &blood_moon.id, slot(P2, Row::Backrow, 2));
        let body = put_at(&mut state, &grunt.id, slot(P1, Row::Units, 1));
        let spell = put_at(&mut state, &pile_on.id, slot(P1, Row::Backrow, 1));
        let mut bench = Bench::new(&state);
        let seed = state.seed.clone();
        start_run_record();
        let depth = open_stream(&seed, &raw const bench.events);
        {
            let mut sink = bench.sink(&mut state);
            let options = HookOptions {
                controller: Some(P1),
                ..Default::default()
            };
            let mut ctx = make_context(&mut sink, Some(&spell), options);
            apply_effects(
                &[heal(json_as(
                    json!({ "target": { "of": "instance", "instanceId": body.id }, "amount": 3 }),
                ))],
                &mut ctx,
            );
        }
        close_stream(depth, &bench.events, true);
        let events = bench.events.clone();
        assert!(
            events.iter().any(
                |event| matches!(event, GameEvent::TrapFired { instance_id, .. } if *instance_id == moon.id)
            ),
            "the Blood Moon fired: {events:?}"
        );
        let record = take_run_record().expect("the record opened above");
        let log = record.log_for(&seed, &events);
        let hit = events
            .iter()
            .position(|event| {
                matches!(event, GameEvent::Damage { target_id, source_id: Some(source), .. }
                    if *target_id == body.id && *source == moon.id)
            })
            .expect("the converted heal's hit");
        let by = log.span_at(hit).map(|span| &log.spans[span].by);
        assert!(
            matches!(by, Some(SpanBy::Card(card))
                if card.instance_id.as_deref() == Some(moon.id.as_str()) && card.def_id == blood_moon.id),
            "{by:?}"
        );
    }
}
