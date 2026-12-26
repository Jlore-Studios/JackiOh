//! Lock variants and Unlock (B5 E20; SPEC §3.2 Lock): a lane (Classic #71 Lane Eater), the zone a permanent
//! was just played into (Classic #84 Lockdown, Classic+ #34 Memory Leak), a random unLocked zone
//! (Classic+ #34), the firing trap's zone (Classic+ #1 Doom Shroom), Unlock (Classic+ #77
//! Anti-Softlock) and a random Locked zone's (Meditative #27 Clip-Farming Lawyer, R900), on
//! `fixtures/field.rs`.

use jackioh_engine::effects::counters::{lock, unlock};
use jackioh_engine::effects::locks::{
    lock_lane, lock_played_zone, lock_random_zone, unlock_all, unlock_random_zone,
};
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::combat::plain;
use crate::rules::fixtures::field::{eater, flush, leak, lockdown, playing, unlocker};
use crate::rules::fixtures::giga::{GIGA_FIELD, GIGA_UNIT, register_giga_fixtures};
use crate::rules::fixtures::harness::{Bench, act_result, events_of_type, in_hand, new_game, put_at, slot};

struct Played {
    state: GameState,
    events: Vec<GameEvent>,
    id: String,
}

/// `def_id` played from p1's hand (Radiant if asked, mana flushed) via `reduce`, into `zone` if named.
fn play(state: &mut GameState, def_id: &str, zone: Option<(Row, i32)>, radiant: bool) -> Played {
    let Some(card) = in_hand(state, def_id, P1, 1).into_iter().next() else {
        panic!("no card");
    };
    if radiant {
        find_instance_mut(state, &card.id)
            .expect("the card is in the hand")
            .radiant = true;
    }
    flush(state, P1, 10);
    let mut body = json!({ "type": "play", "instanceId": card.id, "playerId": "p1" });
    if let Some((row, lane)) = zone {
        body["zone"] = json!({ "row": row, "lane": lane });
    }
    let result = act_result(state, body);
    if let Some(error) = result.error {
        panic!("{error}");
    }
    Played {
        state: result.state,
        events: result.events,
        id: card.id,
    }
}

fn locked_zones(state: &GameState) -> Vec<String> {
    let mut zones = Vec::new();
    for player in [P1, P2] {
        for row in [Row::Units, Row::Backrow] {
            for zone in slots_of(player, row) {
                if is_locked(state, zone) {
                    zones.push(format!("{}:{}:{}", player.as_str(), row.as_str(), zone.lane));
                }
            }
        }
    }
    zones
}

fn apply_as_p1(bench: &mut Bench, state: &mut GameState, effect: Effect, self_: Option<&CardInstance>) {
    let mut engine = bench.sink(state);
    let mut ctx = make_context(
        &mut engine,
        self_,
        HookOptions {
            controller: Some(P1),
            ..Default::default()
        },
    );
    (effect.apply)(&mut ctx);
}

fn id_at(state: &GameState, at: ZoneSlot) -> Option<String> {
    card_at(state, at).map(|card| card.id.clone())
}

fn lane_zone(row: &str, lane: i32) -> Value {
    json!({ "zone": { "of": "lane", "row": row, "lane": lane } })
}

mod b5_e20_lock_a_lane {
    use super::*;

    #[test]
    fn lane_eater_s_cry_locks_the_four_zones_of_its_lane_itself_staying_in_its_locked_zone() {
        let mut state = playing("lock-lane");
        let out = play(&mut state, &eater.id, Some((Row::Units, 3)), false);
        assert_eq!(
            locked_zones(&out.state),
            vec!["p1:units:3", "p1:backrow:3", "p2:units:3", "p2:backrow:3"]
        );
        assert_eq!(id_at(&out.state, slot(P1, Row::Units, 3)), Some(out.id.clone()));
        assert_eq!(events_of_type(&out.events, GameEventType::Locked).len(), 4);
        // Both seats read the Locks (public, §10.8).
        for viewer in [P1, P2] {
            let view = view_for(&out.state, viewer);
            assert!(view.you.locks.units[2]);
            assert_eq!(events_of_type(&view.events, GameEventType::Locked).len(), 4);
        }
    }

    #[test]
    fn the_radiant_face_locks_only_the_enemy_side_of_the_lane_a_zone_locked_already_emits_nothing_more() {
        let mut state = playing("lock-lane-radiant");
        state.players[P2].locks.backrow[1] = true;
        let out = play(&mut state, &eater.id, Some((Row::Units, 2)), true);
        assert_eq!(locked_zones(&out.state), vec!["p2:units:2", "p2:backrow:2"]);
        assert_eq!(
            serde_json::to_value(events_of_type(&out.events, GameEventType::Locked))
                .expect("events serialize"),
            json!([{ "type": "locked", "player": "p2", "row": "units", "lane": 2 }])
        );
    }

    #[test]
    fn a_numbered_lane_and_a_scope_narrowed_to_one_row() {
        let mut state = playing("lock-lane-number");
        let mut sink = Bench::new(&state);
        let mut engine = sink.sink(&mut state);
        let mut ctx = make_context(
            &mut engine,
            None,
            HookOptions {
                controller: Some(P1),
                ..Default::default()
            },
        );
        (lock_lane(json_as(json!({ "lane": 5, "rows": ["backrow"] }))).apply)(&mut ctx);
        assert_eq!(locked_zones(&*ctx.state), vec!["p1:backrow:5", "p2:backrow:5"]);
        (lock_lane(json_as(json!({ "lane": 9 }))).apply)(&mut ctx);
        assert_eq!(locked_zones(&*ctx.state), vec!["p1:backrow:5", "p2:backrow:5"]);
    }
}

mod b5_e20_lock_the_zone_a_permanent_was_just_played_into {
    use super::*;

    #[test]
    fn lockdown_locks_the_zone_of_each_permanent_played_either_player_s_and_never_a_spell_s() {
        let mut state = playing("lock-played");
        put_at(&mut state, &lockdown.id, slot(P2, Row::Backrow, 1));
        let unit = play(&mut state, &plain.id, Some((Row::Units, 4)), false);
        let mut state = unit.state;
        assert_eq!(locked_zones(&state), vec!["p1:units:4"]);
        assert_eq!(id_at(&state, slot(P1, Row::Units, 4)), Some(unit.id.clone()));
        // A Locked zone takes no further play.
        let Some(next) = in_hand(&mut state, &plain.id, P1, 1).into_iter().next() else {
            return;
        };
        assert!(!legal_zones_for(&state, P1, &next, &[]).contains(&ZoneChoice {
            row: Row::Units,
            lane: 4,
            player: None,
        }));
        let spell = play(&mut state, &leak.id, None, false);
        let ours: Vec<String> = locked_zones(&spell.state)
            .into_iter()
            .filter(|zone| zone.starts_with("p1"))
            .collect();
        assert_eq!(ours, vec!["p1:units:4"]);
    }

    #[test]
    fn reads_a_summoned_event_s_zone_and_locks_nothing_for_a_card_already_gone_from_where_it_landed() {
        let mut state = playing("lock-played-events");
        let mut sink = Bench::new(&state);
        let summoned: GameEvent = json_as(json!({
            "type": "summoned", "player": "p2", "instanceId": "c999", "defId": plain.id, "row": "backrow", "lane": 2,
        }));
        apply_as_p1(
            &mut sink,
            &mut state,
            lock_played_zone(json_as(json!({ "event": summoned }))),
            None,
        );
        assert_eq!(locked_zones(&state), vec!["p2:backrow:2"]);
        let gone: GameEvent = json_as(json!({
            "type": "cardPlayed", "player": "p1", "instanceId": "c998", "defId": plain.id, "costPaid": 1,
        }));
        apply_as_p1(
            &mut sink,
            &mut state,
            lock_played_zone(json_as(json!({ "event": gone }))),
            None,
        );
        assert_eq!(locked_zones(&state), vec!["p2:backrow:2"]);
    }
}

mod r9386000_the_played_zones {
    use super::*;

    /// `new_game` registers the shared catalog, so the GIGA cards go in after it.
    fn giga_game(seed: &str) -> GameState {
        let state = new_game(seed, None);
        register_giga_fixtures();
        state
    }

    /// The zones `event`'s Lock takes, checked against its `locked` events, which come in the same order.
    fn locked_by(state: &mut GameState, event: Value) -> Vec<String> {
        let mut sink = Bench::new(state);
        let event: GameEvent = json_as(event);
        apply_as_p1(
            &mut sink,
            state,
            lock_played_zone(json_as(json!({ "event": event }))),
            None,
        );
        let told: Vec<String> = sink
            .events
            .iter()
            .map(|event| match event {
                GameEvent::Locked { player, row, lane } => {
                    format!("{}:{}:{lane}", player.as_str(), row.as_str())
                }
                other => panic!("not a locked: {other:?}"),
            })
            .collect();
        assert_eq!(told, locked_zones(state));
        told
    }

    #[test]
    fn r9386000_the_played_zone_is_every_zone_the_card_fills() {
        for (def_id, at, zones) in [
            (GIGA_UNIT, slot(P2, Row::Units, 2), ["p2:units:2", "p2:units:3"]),
            (
                GIGA_FIELD,
                slot(P2, Row::Backrow, 4),
                ["p2:backrow:4", "p2:backrow:5"],
            ),
        ] {
            let played = |id: &str| {
                json!({
                    "type": "cardPlayed", "player": "p2", "instanceId": id, "defId": def_id, "costPaid": 0,
                })
            };
            let summoned = |id: &str, lane: i32| {
                json!({
                    "type": "summoned", "player": "p2", "instanceId": id, "defId": def_id,
                    "row": at.row, "lane": lane,
                })
            };
            for by_play in [true, false] {
                let mut state = giga_game("lock-played-giga");
                let id = put_at(&mut state, def_id, at).id;
                let event = if by_play {
                    played(&id)
                } else {
                    summoned(&id, at.lane)
                };
                assert_eq!(locked_by(&mut state, event), zones, "{def_id}, a play: {by_play}");
            }
            // It stands elsewhere now: the zone it was summoned into, alone.
            let mut state = giga_game("lock-moved-giga");
            let id = put_at(&mut state, def_id, at).id;
            assert_eq!(
                locked_by(&mut state, summoned(&id, 1)),
                [format!("p2:{}:1", at.row.as_str())]
            );
        }
    }
}

mod b5_e20_lock_a_random_zone {
    use super::*;

    #[test]
    fn locks_one_of_the_opponent_s_zones_not_locked_already_from_the_match_rng_and_replays_to_the_same_zone()
    {
        let run = |seed: &str| -> (Vec<String>, String) {
            let mut state = playing(seed);
            for lane in 1..=5 {
                state.players[P2].locks.units[lane - 1] = true;
            }
            state.players[P2].locks.backrow[0] = true;
            let out = play(&mut state, &leak.id, None, false);
            (locked_zones(&out.state), hash_state(&out.state))
        };
        let live = run("lock-random");
        assert_eq!(live.0.len(), 7);
        let added: Vec<&String> = live
            .0
            .iter()
            .filter(|zone| zone.starts_with("p2:backrow") && zone.as_str() != "p2:backrow:1")
            .collect();
        assert_eq!(added.len(), 1);
        assert_eq!(run("lock-random"), live);
    }

    #[test]
    fn locks_nothing_and_draws_nothing_when_every_zone_of_the_scope_is_locked() {
        let mut state = playing("lock-random-none");
        for lane in 1..=5 {
            state.players[P2].locks.units[lane - 1] = true;
            state.players[P2].locks.backrow[lane - 1] = true;
        }
        let mut sink = Bench::new(&state);
        let cursor = sink.rng.cursor();
        apply_as_p1(
            &mut sink,
            &mut state,
            lock_random_zone(json_as(json!({ "side": "enemy" }))),
            None,
        );
        assert_eq!(sink.rng.cursor(), cursor);
        assert_eq!(sink.events, Vec::<GameEvent>::new());
    }

    #[test]
    fn an_occupied_zone_is_a_fair_pick_a_lock_evicts_nothing() {
        let mut state = playing("lock-random-occupied");
        for lane in 1..=5 {
            state.players[P2].locks.backrow[lane - 1] = true;
        }
        for lane in 2..=5 {
            state.players[P2].locks.units[lane - 1] = true;
        }
        let unit = put_at(&mut state, &plain.id, slot(P2, Row::Units, 1));
        let mut sink = Bench::new(&state);
        apply_as_p1(
            &mut sink,
            &mut state,
            lock_random_zone(json_as(json!({ "side": "enemy" }))),
            None,
        );
        assert!(is_locked(&state, slot(P2, Row::Units, 1)));
        assert_eq!(id_at(&state, slot(P2, Row::Units, 1)), Some(unit.id.clone()));
    }
}

mod b5_e20_unlock {
    use super::*;

    #[test]
    fn r68_unlock_every_zone_opens_each_locked_zone_once_in_r68_s_walk_and_the_zones_take_plays_again() {
        let mut state = playing("unlock-all");
        state.players[P1].locks.units[1] = true;
        state.players[P2].locks.backrow[4] = true;
        let mut out = play(&mut state, &unlocker.id, None, false);
        assert_eq!(locked_zones(&out.state), Vec::<String>::new());
        assert_eq!(
            serde_json::to_value(events_of_type(&out.events, GameEventType::Unlocked))
                .expect("events serialize"),
            json!([
                { "type": "unlocked", "player": "p1", "row": "units", "lane": 2 },
                { "type": "unlocked", "player": "p2", "row": "backrow", "lane": 5 },
            ])
        );
        for viewer in [P1, P2] {
            assert_eq!(
                events_of_type(&view_for(&out.state, viewer).events, GameEventType::Unlocked).len(),
                2
            );
        }
        let Some(next) = in_hand(&mut out.state, &plain.id, P1, 1).into_iter().next() else {
            return;
        };
        assert!(legal_zones_for(&out.state, P1, &next, &[]).contains(&ZoneChoice {
            row: Row::Units,
            lane: 2,
            player: None,
        }));
    }

    #[test]
    fn the_single_unlock_opens_one_zone_an_open_zone_is_left_as_it_is_with_no_event() {
        let mut state = playing("unlock-one");
        let mut sink = Bench::new(&state);
        {
            let mut engine = sink.sink(&mut state);
            let mut ctx = make_context(
                &mut engine,
                None,
                HookOptions {
                    controller: Some(P1),
                    ..Default::default()
                },
            );
            (lock(json_as(lane_zone("units", 3))).apply)(&mut ctx);
            (unlock(json_as(lane_zone("units", 3))).apply)(&mut ctx);
            (unlock(json_as(lane_zone("units", 3))).apply)(&mut ctx);
            (unlock_all(json_as(json!({ "side": "enemy" }))).apply)(&mut ctx);
        }
        assert_eq!(locked_zones(&state), Vec::<String>::new());
        assert_eq!(
            sink.events.iter().map(GameEvent::event_type).collect::<Vec<_>>(),
            vec![GameEventType::Locked, GameEventType::Unlocked]
        );
    }
}

mod r900_unlock_a_random_locked_zone_meditative_27 {
    use super::*;

    /// The Locked zones after one `unlock_random_zone` over `scope` (p1's unit zone 2, p2's backrow zone 5
    /// and unit zone 4 Locked), its events and rng draws.
    fn unlock_once(seed: &str, scope: Value) -> (Vec<String>, Vec<GameEvent>, u32) {
        let mut state = playing(seed);
        state.players[P1].locks.units[1] = true;
        state.players[P2].locks.backrow[4] = true;
        state.players[P2].locks.units[3] = true;
        let mut sink = Bench::new(&state);
        let cursor = sink.rng.cursor();
        apply_as_p1(&mut sink, &mut state, unlock_random_zone(json_as(scope)), None);
        let draws = sink.rng.cursor() - cursor;
        (locked_zones(&state), sink.events, draws)
    }

    #[test]
    fn r900_unlocks_one_of_the_locked_zones_of_either_side_and_row_from_the_match_rng_and_replays_to_the_same_zone()
     {
        let all = ["p1:units:2", "p2:units:4", "p2:backrow:5"];
        let mut opened: Vec<String> = Vec::new();
        for n in 0..24 {
            let seed = format!("unlock-random-{n}");
            let (locked, events, draws) = unlock_once(&seed, json!({}));
            assert_eq!(locked.len(), 2);
            assert_eq!(draws, 1);
            let open: Vec<&str> = all
                .iter()
                .copied()
                .filter(|zone| !locked.iter().any(|still| still == zone))
                .collect();
            assert_eq!(open.len(), 1);
            let parts: Vec<&str> = open[0].split(':').collect();
            assert_eq!(
                serde_json::to_value(&events).expect("events serialize"),
                json!([{ "type": "unlocked", "player": parts[0], "row": parts[1], "lane": parts[2].parse::<i32>().expect("a lane") }])
            );
            assert_eq!(unlock_once(&seed, json!({})).0, locked);
            if !opened.iter().any(|zone| zone == open[0]) {
                opened.push(open[0].to_string());
            }
        }
        // Uniform over both sides and rows: some seed picks every Locked zone.
        opened.sort();
        assert_eq!(opened, vec!["p1:units:2", "p2:backrow:5", "p2:units:4"]);
    }

    #[test]
    fn r900_r129_opens_nothing_and_draws_nothing_when_no_zone_of_the_scope_is_locked() {
        let mut state = playing("unlock-random-none");
        state.players[P1].locks.units[1] = true;
        let mut sink = Bench::new(&state);
        let cursor = sink.rng.cursor();
        apply_as_p1(
            &mut sink,
            &mut state,
            unlock_random_zone(json_as(json!({ "side": "enemy" }))),
            None,
        );
        assert_eq!(sink.rng.cursor(), cursor);
        assert_eq!(sink.events, Vec::<GameEvent>::new());
        assert_eq!(locked_zones(&state), vec!["p1:units:2"]);
    }

    #[test]
    fn r900_a_scope_narrows_the_pick_to_its_side_and_rows() {
        for n in 0..8 {
            let seed = format!("unlock-random-scope-{n}");
            let (locked, _, draws) = unlock_once(&seed, json!({ "side": "enemy", "rows": ["backrow"] }));
            assert_eq!(locked, vec!["p1:units:2", "p2:units:4"]);
            assert_eq!(draws, 1);
        }
    }

    #[test]
    fn r900_an_occupied_zone_is_a_fair_pick_and_its_card_stays() {
        let mut state = playing("unlock-random-occupied");
        let unit = put_at(&mut state, &plain.id, slot(P2, Row::Units, 1));
        state.players[P2].locks.units[0] = true;
        let mut sink = Bench::new(&state);
        apply_as_p1(
            &mut sink,
            &mut state,
            unlock_random_zone(json_as(json!({}))),
            None,
        );
        assert_eq!(locked_zones(&state), Vec::<String>::new());
        assert_eq!(id_at(&state, slot(P2, Row::Units, 1)), Some(unit.id.clone()));
    }
}
