//! Plague Counters on an instance and Locks on a zone (BUILD M3-T1): §6.3's Plague Counter row with R78's
//! reset; §3.2's Lock, which the occupant survives and which outlives it.

use jackioh_engine::effects::{lock, plague, unlock};
use jackioh_engine::testkit::*;
use jackioh_engine::{
    PlayerId::{P1, P2},
    Row::{Backrow, Units},
};

use super::fixtures::combat::plain;
use super::fixtures::giga::{GIGA_FIELD, GIGA_UNIT, register_giga_fixtures};
use super::fixtures::harness::{Bench, events_of_type, new_game, put_at, slot};
use super::fixtures::scripts::mana_well;
use crate::rules::fixtures::harness::{json_of, live};

#[derive(Default)]
struct RunOptions {
    self_: Option<CardInstance>,
    controller: Option<PlayerId>,
    targets: Option<Vec<Selection>>,
}

/// Looked up by id, so the context sees the card as it stands.
fn run(sink: &mut EngineSink<'_>, effect: Effect, options: RunOptions) {
    let RunOptions {
        self_,
        controller,
        targets,
    } = options;
    let self_ = self_.map(|card| find_instance(sink.state, &card.id).cloned().unwrap_or(card));
    let mut ctx = make_context(
        sink,
        self_.as_ref(),
        HookOptions {
            controller,
            targets,
            ..Default::default()
        },
    );
    (effect.apply)(&mut ctx);
}

fn on_instance(instance: &CardInstance) -> Vec<Selection> {
    vec![Selection::Instance {
        instance_id: instance.id.clone(),
    }]
}

fn hand_card(state: &mut GameState, def_id: &str) -> CardInstance {
    let card = new_instance(state, def_id, P1, Zone::Hand { player: P1 });
    state.players.p1.hand.push(card.clone());
    card
}

fn counter_values(events: &[GameEvent]) -> Vec<i32> {
    events_of_type(events, GameEventType::CounterChanged)
        .iter()
        .map(|event| match event {
            GameEvent::CounterChanged { value, .. } => *value,
            other => panic!("not a counterChanged: {other:?}"),
        })
        .collect()
}

mod plague_s6_3_plague_counter_m3_t1 {
    use super::*;

    #[test]
    fn c91_adds_plague_counters_any_number_of_them_and_reports_the_new_count() {
        let mut state = new_game("plague-add", None);
        let unit = put_at(&mut state, &plain.id, slot(P1, Units, 1));
        let mut sink = Bench::new(&state);

        run(
            &mut sink.sink(&mut state),
            plague(json_as(json!({ "target": { "of": "chosen" }, "amount": 1 }))),
            RunOptions {
                targets: Some(on_instance(&unit)),
                ..Default::default()
            },
        );
        run(
            &mut sink.sink(&mut state),
            plague(json_as(json!({ "target": { "of": "self" }, "amount": 1 }))),
            RunOptions {
                self_: Some(unit.clone()),
                ..Default::default()
            },
        );
        run(
            &mut sink.sink(&mut state),
            plague(json_as(json!({ "target": { "of": "self" }, "amount": 5 }))),
            RunOptions {
                self_: Some(unit.clone()),
                ..Default::default()
            },
        );

        assert_eq!(live(&state, &unit).counters.plague, Some(7));
        // R471: every gain is a placement, reported with its token count.
        assert_eq!(
            json_of(events_of_type(&sink.events, GameEventType::CounterChanged)),
            json!([
                { "type": "counterChanged", "instanceId": unit.id, "counter": "plague", "value": 1, "placed": 1 },
                { "type": "counterChanged", "instanceId": unit.id, "counter": "plague", "value": 2, "placed": 1 },
                { "type": "counterChanged", "instanceId": unit.id, "counter": "plague", "value": 7, "placed": 5 },
            ])
        );
    }

    #[test]
    fn takes_tokens_off_floors_the_count_at_0_and_taking_them_all_clears_the_counter() {
        let mut state = new_game("plague-clear", None);
        let card = put_at(&mut state, &mana_well().id, slot(P1, Backrow, 1));
        let mut sink = Bench::new(&state);
        let as_self = || RunOptions {
            self_: Some(card.clone()),
            ..Default::default()
        };

        run(
            &mut sink.sink(&mut state),
            plague(json_as(json!({ "target": { "of": "self" }, "amount": 3 }))),
            as_self(),
        );
        run(
            &mut sink.sink(&mut state),
            plague(json_as(json!({ "target": { "of": "self" }, "amount": -2 }))),
            as_self(),
        );
        assert_eq!(live(&state, &card).counters.plague, Some(1));

        // Removing more than it has floors at 0.
        run(
            &mut sink.sink(&mut state),
            plague(json_as(json!({ "target": { "of": "self" }, "amount": -9 }))),
            as_self(),
        );
        assert_eq!(live(&state, &card).counters.plague, None);
        assert_eq!(counter_values(&sink.events), vec![3, 1, 0]);

        // An unchanged count emits nothing.
        run(
            &mut sink.sink(&mut state),
            plague(json_as(json!({ "target": { "of": "self" }, "amount": -1 }))),
            as_self(),
        );
        assert_eq!(
            events_of_type(&sink.events, GameEventType::CounterChanged).len(),
            3
        );

        run(
            &mut sink.sink(&mut state),
            plague(json_as(json!({ "target": { "of": "self" }, "amount": 4 }))),
            as_self(),
        );
        run(
            &mut sink.sink(&mut state),
            plague(json_as(json!({ "amount": -4 }))),
            as_self(),
        );
        assert_eq!(live(&state, &card).counters.plague, None);
        assert_eq!(counter_values(&sink.events), vec![3, 1, 0, 4, 0]);
    }

    #[test]
    fn r78_plague_counters_reset_when_the_card_leaves_the_field() {
        let mut state = new_game("plague-leaves", None);
        let unit = put_at(&mut state, &plain.id, slot(P1, Units, 1));
        let mut sink = Bench::new(&state);

        run(
            &mut sink.sink(&mut state),
            plague(json_as(json!({ "target": { "of": "self" }, "amount": 3 }))),
            RunOptions {
                self_: Some(unit.clone()),
                ..Default::default()
            },
        );
        assert_eq!(live(&state, &unit).counters.plague, Some(3));

        let mut moving = live(&state, &unit).clone();
        move_to_zone(
            &mut state,
            &mut moving,
            OffFieldZone::Graveyard,
            Default::default(),
        );
        assert_eq!(live(&state, &unit).counters.plague, None);
    }

    #[test]
    fn does_nothing_without_a_card_a_hero_selection_an_empty_selection_or_a_zero_amount() {
        let mut state = new_game("plague-fizzle", None);
        let unit = put_at(&mut state, &plain.id, slot(P1, Units, 1));
        let mut sink = Bench::new(&state);

        run(
            &mut sink.sink(&mut state),
            plague(json_as(json!({ "target": { "of": "enemyHero" }, "amount": 2 }))),
            RunOptions {
                controller: Some(P1),
                ..Default::default()
            },
        );
        run(
            &mut sink.sink(&mut state),
            plague(json_as(json!({ "target": { "of": "chosen" }, "amount": 2 }))),
            RunOptions {
                targets: Some(vec![]),
                ..Default::default()
            },
        );
        run(
            &mut sink.sink(&mut state),
            plague(json_as(json!({ "target": { "of": "self" }, "amount": 0 }))),
            RunOptions {
                self_: Some(unit.clone()),
                ..Default::default()
            },
        );

        assert_eq!(live(&state, &unit).counters.plague, None);
        assert_eq!(sink.events.len(), 0);
    }
}

mod lock_s3_2_m3_t1 {
    use super::*;

    #[test]
    fn s3_2_the_current_occupant_is_unaffected_and_the_lock_outlives_it() {
        let mut state = new_game("lock-occupant", None);
        let occupant = put_at(&mut state, &plain.id, slot(P2, Units, 2));
        let mut sink = Bench::new(&state);

        run(
            &mut sink.sink(&mut state),
            lock(json_as(json!({ "zone": { "of": "chosen" } }))),
            RunOptions {
                targets: Some(on_instance(&occupant)),
                controller: Some(P1),
                ..Default::default()
            },
        );

        assert_eq!(
            card_at(&state, slot(P2, Units, 2)).map(|card| card.id.clone()),
            Some(occupant.id.clone())
        );
        assert_eq!(
            live(&state, &occupant).zone,
            Zone::Field {
                player: P2,
                row: Units,
                lane: 2
            }
        );
        assert!(is_locked(&state, slot(P2, Units, 2)));
        assert!(!is_open(&state, slot(P2, Units, 2)));
        assert_eq!(
            json_of(events_of_type(&sink.events, GameEventType::Locked)),
            json!([{ "type": "locked", "player": "p2", "row": "units", "lane": 2 }])
        );

        // Once it leaves, the lock lasts the game; R688: it refuses plays, never summons or moves.
        let mut moving = live(&state, &occupant).clone();
        move_to_zone(
            &mut state,
            &mut moving,
            OffFieldZone::Graveyard,
            Default::default(),
        );
        assert!(card_at(&state, slot(P2, Units, 2)).is_none());
        assert!(is_locked(&state, slot(P2, Units, 2)));
        let mut newcomer = new_instance(&mut state, &plain.id, P2, Zone::Hand { player: P2 });
        assert!(place_on_field(
            &mut state,
            &mut newcomer,
            slot(P2, Units, 2),
            Default::default()
        ));
        assert_eq!(
            card_at(&state, slot(P2, Units, 2)).map(|card| card.id.clone()),
            Some(newcomer.id.clone())
        );
        assert!(is_locked(&state, slot(P2, Units, 2)));
    }

    #[test]
    fn c36_magic_jammed_locks_a_named_backrow_zone_and_locking_it_again_changes_nothing() {
        let mut state = new_game("lock-backrow", None);
        let trap = put_at(&mut state, &mana_well().id, slot(P2, Backrow, 4));
        let mut sink = Bench::new(&state);

        run(
            &mut sink.sink(&mut state),
            lock(json_as(json!({ "zone": { "of": "chosen" } }))),
            RunOptions {
                targets: Some(on_instance(&trap)),
                controller: Some(P1),
                ..Default::default()
            },
        );
        let mut moving = live(&state, &trap).clone();
        move_to_zone(
            &mut state,
            &mut moving,
            OffFieldZone::Graveyard,
            Default::default(),
        );

        assert!(is_locked(&state, slot(P2, Backrow, 4)));
        // Only that row and lane: the lane's unit zone is untouched.
        assert!(!is_locked(&state, slot(P2, Units, 4)));
        assert!(!is_locked(&state, slot(P1, Backrow, 4)));

        run(
            &mut sink.sink(&mut state),
            lock(json_as(
                json!({ "zone": { "of": "lane", "player": "enemy", "row": "backrow", "lane": 4 } }),
            )),
            RunOptions {
                controller: Some(P1),
                ..Default::default()
            },
        );
        assert_eq!(events_of_type(&sink.events, GameEventType::Locked).len(), 1);
    }

    #[test]
    fn s3_1_locks_a_lane_by_index_and_r64s_placement_then_skips_it() {
        let mut state = new_game("lock-lane", None);
        let mut sink = Bench::new(&state);

        run(
            &mut sink.sink(&mut state),
            lock(json_as(
                json!({ "zone": { "of": "lane", "row": "units", "lane": 1 } }),
            )),
            RunOptions {
                controller: Some(P1),
                ..Default::default()
            },
        );

        assert_eq!(
            json_of(events_of_type(&sink.events, GameEventType::Locked)),
            json!([{ "type": "locked", "player": "p1", "row": "units", "lane": 1 }])
        );
        assert_eq!(first_free_zone(&state, P1, Units).map(|zone| zone.lane), Some(2));
        assert_eq!(first_free_zone(&state, P2, Units).map(|zone| zone.lane), Some(1));
    }

    #[test]
    fn locks_the_zone_the_card_running_the_effect_sits_in_s3_1_this_lane() {
        let mut state = new_game("lock-self", None);
        let self_card = put_at(&mut state, &plain.id, slot(P1, Units, 3));
        let mut sink = Bench::new(&state);

        run(
            &mut sink.sink(&mut state),
            lock(json_as(json!({ "zone": { "of": "self" } }))),
            RunOptions {
                self_: Some(self_card.clone()),
                ..Default::default()
            },
        );

        assert!(is_locked(&state, slot(P1, Units, 3)));
        assert_eq!(events_of_type(&sink.events, GameEventType::Locked).len(), 1);
    }

    #[test]
    fn does_nothing_when_the_zone_cannot_be_named_no_card_an_off_field_card_a_bad_lane() {
        let mut state = new_game("lock-fizzle", None);
        let in_hand_card = hand_card(&mut state, &plain.id);
        let mut sink = Bench::new(&state);

        run(
            &mut sink.sink(&mut state),
            lock(json_as(json!({ "zone": { "of": "self" } }))),
            RunOptions {
                self_: None,
                ..Default::default()
            },
        );
        run(
            &mut sink.sink(&mut state),
            lock(json_as(json!({ "zone": { "of": "chosen" } }))),
            RunOptions {
                targets: Some(vec![]),
                ..Default::default()
            },
        );
        run(
            &mut sink.sink(&mut state),
            lock(json_as(json!({ "zone": { "of": "chosen" } }))),
            RunOptions {
                targets: Some(on_instance(&in_hand_card)),
                ..Default::default()
            },
        );
        run(
            &mut sink.sink(&mut state),
            lock(json_as(
                json!({ "zone": { "of": "lane", "row": "units", "lane": 6 } }),
            )),
            RunOptions {
                controller: Some(P1),
                ..Default::default()
            },
        );
        run(
            &mut sink.sink(&mut state),
            lock(json_as(
                json!({ "zone": { "of": "lane", "row": "backrow", "lane": 0 } }),
            )),
            RunOptions {
                controller: Some(P1),
                ..Default::default()
            },
        );

        assert_eq!(sink.events.len(), 0);
        assert_eq!(
            json_of(&state.players.p1.locks),
            json!({
                "units": [false, false, false, false, false],
                "backrow": [false, false, false, false, false],
            })
        );
    }
}

mod r9386000_a_lock_on_a_card {
    use super::*;

    /// `new_game` registers the shared catalog, so the GIGA cards go in after it.
    fn giga_game(seed: &str) -> GameState {
        let state = new_game(seed, None);
        register_giga_fixtures();
        state
    }

    /// `def_id` on the field at `at`, three zones wide if `wide`.
    fn stand(state: &mut GameState, def_id: &str, at: ZoneSlot, wide: bool) -> CardInstance {
        let id = put_at(state, def_id, at).id;
        let card = find_instance_mut(state, &id).expect("the card stands there");
        if wide {
            card.wide = Some(true);
        }
        card.clone()
    }

    /// Every Locked zone, p1's then p2's, units then backrow.
    fn locked_zones(state: &GameState) -> Vec<ZoneSlot> {
        [P1, P2]
            .into_iter()
            .flat_map(|player| [Units, Backrow].map(|row| slots_of(player, row)))
            .flatten()
            .filter(|zone| is_locked(state, *zone))
            .collect()
    }

    /// The zones of the `kind` events, in order.
    fn zones_told(events: &[GameEvent], kind: GameEventType) -> Vec<ZoneSlot> {
        events
            .iter()
            .filter(|event| event.event_type() == kind)
            .map(|event| match event {
                GameEvent::Locked { player, row, lane } | GameEvent::Unlocked { player, row, lane } => {
                    slot(*player, *row, *lane)
                }
                other => panic!("no zone event: {other:?}"),
            })
            .collect()
    }

    fn lanes(player: PlayerId, row: Row, lanes: &[i32]) -> Vec<ZoneSlot> {
        lanes.iter().map(|lane| slot(player, row, *lane)).collect()
    }

    /// `effect` run by `card` as `self`, or by no card with `card` chosen.
    fn aimed(state: &mut GameState, effect: Effect, card: &CardInstance, of: &str) -> Vec<GameEvent> {
        let mut sink = Bench::new(state);
        let options = RunOptions {
            self_: (of == "self").then(|| card.clone()),
            targets: (of == "chosen").then(|| on_instance(card)),
            controller: Some(P1),
        };
        run(&mut sink.sink(state), effect, options);
        sink.events
    }

    #[test]
    fn r9386000_a_lock_on_a_card_takes_every_zone_it_fills_in_its_row() {
        let rows: [(&str, ZoneSlot, bool, &[i32]); 4] = [
            (GIGA_UNIT, slot(P2, Units, 2), false, &[2, 3]),
            (&plain.id, slot(P2, Units, 2), true, &[2, 3, 4]),
            (&plain.id, slot(P2, Units, 2), false, &[2]),
            (GIGA_FIELD, slot(P2, Backrow, 4), false, &[4, 5]),
        ];
        for of in ["chosen", "self"] {
            for (def_id, at, wide, filled) in rows {
                let mut state = giga_game("lock-filled");
                let card = stand(&mut state, def_id, at, wide);
                let effect = lock(json_as(json!({ "zone": { "of": of } })));
                let events = aimed(&mut state, effect, &card, of);
                let zones = lanes(P2, at.row, filled);
                assert_eq!(locked_zones(&state), zones, "{def_id} by {of}");
                assert_eq!(
                    zones_told(&events, GameEventType::Locked),
                    zones,
                    "{def_id} by {of}"
                );
                assert_eq!(events.len(), zones.len());
            }
        }
    }

    #[test]
    fn r9386000_a_zone_locked_already_gives_no_event() {
        for (before, told) in [(2, 3), (3, 2)] {
            let mut state = giga_game("lock-half");
            let card = stand(&mut state, GIGA_UNIT, slot(P2, Units, 2), false);
            lock_zone(&mut state, slot(P2, Units, before));
            let effect = lock(json_as(json!({ "zone": { "of": "chosen" } })));
            let events = aimed(&mut state, effect, &card, "chosen");
            assert_eq!(locked_zones(&state), lanes(P2, Units, &[2, 3]));
            assert_eq!(
                zones_told(&events, GameEventType::Locked),
                lanes(P2, Units, &[told])
            );
        }
    }

    #[test]
    fn r9386000_a_named_lane_under_a_giga_is_one_zone() {
        for lane in [2, 3] {
            let mut state = giga_game("lock-named");
            let card = stand(&mut state, GIGA_UNIT, slot(P2, Units, 2), false);
            let effect = lock(json_as(json!({
                "zone": { "of": "lane", "row": "units", "lane": lane, "player": "enemy" },
            })));
            let events = aimed(&mut state, effect, &card, "chosen");
            assert_eq!(locked_zones(&state), lanes(P2, Units, &[lane]));
            assert_eq!(
                zones_told(&events, GameEventType::Locked),
                lanes(P2, Units, &[lane])
            );
        }
    }

    #[test]
    fn r9386000_an_unlock_on_a_card_opens_every_zone_it_fills() {
        let mut state = giga_game("unlock-filled");
        let card = stand(&mut state, GIGA_UNIT, slot(P2, Units, 2), false);
        for zone in slots_of(P2, Units).into_iter().chain(slots_of(P2, Backrow)) {
            lock_zone(&mut state, zone);
        }
        let effect = unlock(json_as(json!({ "zone": { "of": "chosen" } })));
        let events = aimed(&mut state, effect, &card, "chosen");
        let mut left = lanes(P2, Units, &[1, 4, 5]);
        left.extend(slots_of(P2, Backrow));
        assert_eq!(locked_zones(&state), left);
        assert_eq!(
            zones_told(&events, GameEventType::Unlocked),
            lanes(P2, Units, &[2, 3])
        );
    }
}
