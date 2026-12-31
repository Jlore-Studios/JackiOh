//! Board geometry (R3554000–R3554004): the Black Hole, the slashed board and its halves, on
//! `fixtures/board_geometry.rs`.

use jackioh_engine::effects;
use jackioh_engine::geometry::BlackHole;
use jackioh_engine::layers::unit_view;
use jackioh_engine::plague::plague_on;
use jackioh_engine::state_check::state_check;
use jackioh_engine::subsystems::ai_policy::policy_actions;
use jackioh_engine::subsystems::hero_power::POWER_KEY;
use jackioh_engine::subsystems::rotation::rotate_rings;
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use super::fixtures::board_geometry::*;
use super::fixtures::harness::{
    act_result, live, put_at, run_effect, run_on_sink as run, run_with_targets, slot,
};

/// p1's main phase, `p1` and `p2` as given, plain cards to draw, so no turn ends itself.
fn board(seed: &str, p1: Value, p2: Value) -> Scenario {
    register_geometry_fixtures();
    let mut p1 = p1;
    let mut p2 = p2;
    for side in [&mut p1, &mut p2] {
        if side.get("library").is_none() {
            side["library"] = json!([PLAIN, PLAIN, PLAIN, PLAIN]);
        }
    }
    let mut s = scenario(json!({ "seed": seed, "active": "p1", "p1": p1, "p2": p2 }));
    for player in [P1, P2] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

fn field_unit(def: &str, lane: i32) -> Value {
    json!({ "def": def, "lane": lane })
}

fn backrow_card(def: &str, lane: i32) -> Value {
    json!({ "def": def, "lane": lane, "row": "backrow" })
}

fn id_at(s: &Scenario, player: PlayerId, lane: i32) -> String {
    s.unit(player, lane)
        .unwrap_or_else(|| panic!("no unit at {player:?}'s lane {lane}"))
        .id
}

/// Each zone offered to a play of `id`, as (row, lane).
fn play_zones(s: &Scenario, id: &str) -> Vec<(Row, i32)> {
    plays_in(s.state(), P1, id)
        .into_iter()
        .filter_map(|action| match action {
            ActionBody::Play { zone, .. } => zone,
            _ => None,
        })
        .map(|zone| (zone.row, zone.lane))
        .collect()
}

fn dealt_to(events: &[GameEvent], id: &str) -> Vec<i32> {
    collect_events!(events, GameEvent::Damage { target_id, amount, .. } if target_id == id => *amount)
}

fn damage_on(state: &GameState, id: &str) -> i32 {
    find_instance(state, id).map_or(0, |card| card.damage)
}

/// Where a card sits, as "p2 units 5".
fn where_is(state: &GameState, id: &str) -> String {
    match find_instance(state, id).map(|found| &found.zone) {
        None => "gone".to_string(),
        Some(Zone::Field { player, row, lane }) => format!("{player} {row} {lane}"),
        Some(zone) => zone.z().to_string(),
    }
}

fn offers_attack(s: &Scenario, player: PlayerId, attacker: &str, target_id: &str) -> bool {
    legal_actions(s.state(), player).iter().any(|action| {
        matches!(
            action,
            ActionBody::Attack { attacker_id, target_id: offered }
                if attacker_id == attacker && offered == target_id
        )
    })
}

/// Declare `attacker` on unit `target`: the refusal's text or `None`.
fn declare(state: &mut GameState, attacker: &str, target: &str) -> Option<String> {
    let attacker = live(state, attacker);
    let target = AttackTarget::Unit {
        instance: live(state, target),
    };
    run(state, |sink| {
        declare_attack(sink, &attacker, &target)
            .err()
            .map(|error| error.message)
    })
    .0
}

/// Each `Answer` body `legal_actions` offers `player`.
fn answers(state: &GameState, player: PlayerId) -> Vec<ActionBody> {
    legal_actions(state, player)
        .into_iter()
        .filter(|action| matches!(action, ActionBody::Answer { .. }))
        .collect()
}

mod r3554000_black_hole {
    use super::*;

    #[test]
    fn r3554000_opening_swallows_the_midlane_and_counts_a_pile_once() {
        let mut s = board(
            "r3554000-opening",
            json!({
                "hand": [HOLE],
                "field": [field_unit(PLAIN, 3), backrow_card(LANCER, 3)],
            }),
            json!({
                "field": [field_unit(PLAIN, 3), backrow_card(LANCER, 3)],
            }),
        );
        let at = slot(P1, Row::Units, 3);
        let mut extra = new_instance(s.state_mut(), PLAIN, P1, Zone::Hand { player: P1 });
        assert!(
            place_on_field(
                s.state_mut(),
                &mut extra,
                at,
                PlaceOnFieldOptions { stack: Some(true) }
            ),
            "the second plain stacks onto the midlane"
        );
        let pile = id_at(&s, P1, 3);
        s.play(HOLE, json!({}));
        let state = s.state();
        // Five cards in the midlane, the pile counted once: four swallowed.
        assert_eq!(where_is(state, &pile), "exile");
        for (player, row, lane) in [
            (P1, Row::Units, 3),
            (P1, Row::Backrow, 3),
            (P2, Row::Units, 3),
            (P2, Row::Backrow, 3),
        ] {
            assert!(
                card_at(state, slot(player, row, lane)).is_none(),
                "{player} {row} {lane} stands empty"
            );
        }
        assert_eq!(
            state.black_hole.map(|hole| hole.swallowed_count()),
            Some(4),
            "the pile counted once"
        );
        assert_eq!(state.black_hole.map(|hole| hole.lane), Some(3));
    }

    #[test]
    fn r3554000_hole_is_no_play_zone_and_a_rotation_into_it_is_swallowed() {
        let mut s = board(
            "r3554000-no-play",
            json!({ "hand": [HOLE, PLAIN], "field": [field_unit(PLAIN, 2)] }),
            json!({}),
        );
        s.play(HOLE, json!({}));
        let plain = s
            .hand(P1)
            .iter()
            .find(|card| card.def_id == PLAIN)
            .expect("a plain in hand")
            .id
            .clone();
        assert!(
            play_zones(&s, &plain).iter().all(|(_, lane)| *lane != 3),
            "no play enters the hole: {:?}",
            play_zones(&s, &plain)
        );
        let at_lane_2 = id_at(&s, P1, 2);
        run(s.state_mut(), |sink| {
            rotate_rings(
                sink,
                &json_as(json!({ "direction": "right", "perspective": "p1" })),
            )
        });
        assert_eq!(where_is(s.state(), &at_lane_2), "p1 units 3");
        run(s.state_mut(), state_check);
        assert_eq!(where_is(s.state(), &at_lane_2), "exile");
        assert_eq!(s.state().black_hole.map(|hole| hole.swallowed_count()), Some(1));
    }

    #[test]
    fn r3554000_a_stack_card_is_offered_no_zone_in_the_hole() {
        let mut s = board("r3554000-stack", json!({ "hand": [HOLE, PLAIN] }), json!({}));
        s.play(HOLE, json!({}));
        assert_eq!(s.state().black_hole.map(|hole| hole.lane), Some(3));
        let stacker = s
            .hand(P1)
            .iter()
            .find(|card| card.def_id == PLAIN)
            .expect("a plain in hand")
            .id
            .clone();
        find_instance_mut(s.state_mut(), &stacker)
            .expect("in hand")
            .granted_keywords = vec![Keyword::Stack];
        let zones = play_zones(&s, &stacker);
        assert!(!zones.is_empty(), "the Stack card has zones to enter");
        assert!(
            zones.iter().all(|(_, lane)| *lane != 3),
            "no Stack play enters the hole: {zones:?}"
        );
        let refused = reduce(
            s.state(),
            &Action::new(
                ActionBody::Play {
                    instance_id: stacker.clone(),
                    zone: Some(ZoneChoice {
                        row: Row::Units,
                        lane: 3,
                        player: None,
                    }),
                    x: None,
                    embiggen: None,
                    equip: None,
                    tributes: None,
                    targets: None,
                    modes: None,
                    plague: None,
                    face_down: None,
                },
                P1,
                "srv-t",
            ),
        );
        assert!(refused.error.is_some(), "a play into the hole is refused");
        assert_eq!(where_is(&refused.state, &stacker), "hand");
    }

    #[test]
    fn r3554000_a_tribute_standing_in_the_hole_opens_no_zone_there() {
        let mut s = board(
            "r3554000-tribute",
            json!({ "hand": [OFFERING, WIDE_OFFERING], "field": [field_unit(RELIC, 3)] }),
            json!({}),
        );
        let [offering, wide] = [OFFERING, WIDE_OFFERING].map(|def| s.card(def).id.clone());
        let lanes = |s: &Scenario, id: &str| -> Vec<i32> {
            play_zones(s, id).into_iter().map(|(_, lane)| lane).collect()
        };
        // R391: with no hole its Tribute opens lane 3.
        assert_eq!(lanes(&s, &offering), vec![1, 2, 3, 4, 5]);
        assert_eq!(lanes(&s, &wide), vec![1, 2, 3]);
        let relic = id_at(&s, P1, 3);
        s.state_mut().black_hole = Some(BlackHole::new(3, None));
        run(s.state_mut(), state_check);
        assert_eq!(where_is(s.state(), &relic), "p1 units 3", "it can't be exiled");
        assert_eq!(lanes(&s, &offering), vec![1, 2, 4, 5]);
        assert_eq!(
            lanes(&s, &wide),
            Vec::<i32>::new(),
            "every wide anchor fills lane 3"
        );
        for id in [&offering, &wide] {
            let refused = act_result(
                s.state(),
                json!({
                    "type": "play",
                    "instanceId": id,
                    "zone": { "row": "units", "lane": 3 },
                    "tributes": [relic],
                    "playerId": "p1",
                }),
            );
            assert!(refused.error.is_some(), "a play into the hole is refused");
            assert_eq!(where_is(&refused.state, id), "hand");
            assert_eq!(
                where_is(&refused.state, &relic),
                "p1 units 3",
                "no Tribute is paid"
            );
        }
    }

    #[test]
    fn r3554000_closes_at_capacity() {
        let mut s = board(
            "r3554000-capacity",
            json!({ "field": [field_unit(PLAIN, 3)] }),
            json!({ "field": [field_unit(PLAIN, 3)] }),
        );
        run_effect(s.state_mut(), effects::open_black_hole(json_as(json!({}))), P1);
        s.state_mut().black_hole = Some(BlackHole {
            lane: 3,
            swallowed: Some(9),
            pulls: None,
            capacity: None,
            at_end: None,
            swallows_dormant: None,
        });
        let first = id_at(&s, P1, 3);
        let second = id_at(&s, P2, 3);
        run(s.state_mut(), state_check);
        // At 9 swallowed, two cards in the lane: one goes, the hole closes.
        assert_eq!(where_is(s.state(), &first), "exile");
        assert_eq!(where_is(s.state(), &second), "p2 units 3");
        assert_eq!(s.state().black_hole, None);
    }

    #[test]
    fn r3561000_a_hole_opened_with_a_capacity_closes_there() {
        let mut s = board("r3561000-capacity", json!({}), json!({}));
        run_effect(s.state_mut(), effects::open_black_hole(json_as(json!({}))), P1);
        assert_eq!(
            s.state().black_hole.map(|hole| hole.closes_at()),
            Some(BLACK_HOLE_CAPACITY),
            "a hole opened with no number closes at the engine's"
        );
        run_effect(
            s.state_mut(),
            effects::open_black_hole(json_as(json!({ "capacity": 1 }))),
            P1,
        );
        assert_eq!(s.state().black_hole.map(|hole| hole.closes_at()), Some(1));
        assert_eq!(
            s.view(P2).black_hole.map(|hole| hole.capacity),
            Some(1),
            "the view shows the number the hole closes at"
        );
        let mine = put_at(s.state_mut(), PLAIN, slot(P1, Row::Units, 3)).id;
        let theirs = put_at(s.state_mut(), PLAIN, slot(P2, Row::Units, 3)).id;
        run(s.state_mut(), state_check);
        // One swallowed closes it; the lane's second card stays.
        assert_eq!(where_is(s.state(), &mine), "exile");
        assert_eq!(where_is(s.state(), &theirs), "p2 units 3");
        assert_eq!(s.state().black_hole, None);
    }
}

mod r3554001_pull {
    use super::*;

    #[test]
    fn r3554001_pull_steps_toward_the_hole_nearest_first() {
        let mut s = board(
            "r3554001-pull",
            json!({
                "hand": [HOLE],
                "field": [
                    field_unit(PLAIN, 1),
                    field_unit(PLAIN, 2),
                    field_unit(PLAIN, 4),
                    field_unit(PLAIN, 5),
                ],
            }),
            json!({}),
        );
        s.play(HOLE, json!({}));
        let (one, two, four, five) = (
            id_at(&s, P1, 1),
            id_at(&s, P1, 2),
            id_at(&s, P1, 4),
            id_at(&s, P1, 5),
        );
        s.end_turn();
        s.end_turn();
        // p1's turn began again: lanes 2 and 4 swallowed, 1 stepped to 2, 5 to 4.
        assert_eq!(where_is(s.state(), &two), "exile");
        assert_eq!(where_is(s.state(), &four), "exile");
        assert_eq!(where_is(s.state(), &one), "p1 units 2");
        assert_eq!(where_is(s.state(), &five), "p1 units 4");
        assert_eq!(s.state().black_hole.map(|hole| hole.swallowed_count()), Some(2));
    }

    #[test]
    fn r3554001_radiant_pulls_only_the_opponent() {
        let mut s = board(
            "r3554001-radiant",
            json!({
                "hand": [{ "def": HOLE, "radiant": true }],
                "field": [field_unit(PLAIN, 2)],
            }),
            json!({ "field": [field_unit(PLAIN, 1), field_unit(PLAIN, 4)] }),
        );
        s.play(HOLE, json!({}));
        let mine = id_at(&s, P1, 2);
        let (near, far) = (id_at(&s, P2, 1), id_at(&s, P2, 4));
        s.end_turn();
        // The opponent's turn began: only theirs stepped, lane 1 up, lane 4 swallowed.
        assert_eq!(where_is(s.state(), &mine), "p1 units 2");
        assert_eq!(where_is(s.state(), &near), "p2 units 2");
        assert_eq!(where_is(s.state(), &far), "exile");
        s.end_turn();
        // My turn began: the Radiant hole pulls nothing of mine.
        assert_eq!(where_is(s.state(), &mine), "p1 units 2");
        assert_eq!(where_is(s.state(), &near), "p2 units 2");
    }

    /// R4440050: an `atEnd` hole pulls each player's permanents at their turn's end, after the Burn tick,
    /// never at a start.
    #[test]
    fn r4440050_a_hole_opened_at_end_pulls_at_each_turns_end_never_its_start() {
        let mut s = board(
            "r4440050-at-end",
            json!({ "field": [field_unit(PLAIN, 1), field_unit(PLAIN, 5)] }),
            json!({ "field": [field_unit(PLAIN, 4)] }),
        );
        run_effect(
            s.state_mut(),
            effects::open_black_hole(json_as(json!({ "atEnd": true }))),
            P1,
        );
        assert!(s.state().black_hole.is_some_and(|hole| hole.pulls_at_end()));
        let (one, five) = (id_at(&s, P1, 1), id_at(&s, P1, 5));
        let theirs = id_at(&s, P2, 4);
        s.end_turn();
        // p1's turn ended: theirs stepped; p2's began, pulling nothing.
        assert_eq!(where_is(s.state(), &one), "p1 units 2");
        assert_eq!(where_is(s.state(), &five), "p1 units 4");
        assert_eq!(where_is(s.state(), &theirs), "p2 units 4");
        s.end_turn();
        // p2's turn ended: its lane 4 unit swallowed; p1's began, pulling nothing.
        assert_eq!(where_is(s.state(), &theirs), "exile");
        assert_eq!(where_is(s.state(), &one), "p1 units 2");
        assert_eq!(where_is(s.state(), &five), "p1 units 4");
        assert_eq!(s.state().black_hole.map(|hole| hole.swallowed_count()), Some(1));
    }

    #[test]
    fn r3554001_pull_passes_dormant_cards_by() {
        let mut s = board(
            "r3554001-dormant",
            json!({
                "hand": [HOLE],
                "field": [field_unit(PLAIN, 2)],
            }),
            json!({}),
        );
        // A Dormant card beside the hole, Slumber stamped by hand (white-box).
        let at = slot(P1, Row::Units, 4);
        let dormant = put_at(s.state_mut(), PLAIN, at);
        find_instance_mut(s.state_mut(), &dormant.id)
            .expect("the unit")
            .slumber = Some(Slumber { turns: Some(2) });
        s.play(HOLE, json!({}));
        let mine = id_at(&s, P1, 2);
        s.end_turn();
        s.end_turn();
        assert_eq!(where_is(s.state(), &mine), "exile", "lane 2 was swallowed");
        assert_eq!(
            where_is(s.state(), &dormant.id),
            "p1 units 4",
            "the hole passes Dormant cards by"
        );
    }

    /// R4524000: a Stack card may top a Dormant one (R1839003); a hole opened without `swallowsDormant`, as
    /// `HOLE` and every replay before R7905000 open, passes that pile by untouched and swallows the lane beyond.
    #[test]
    fn r4524000_pull_passes_a_pile_holding_a_dormant_card_by() {
        let mut s = board(
            "r4524000-pile",
            json!({
                "hand": [HOLE],
                "field": [field_unit(PLAIN, 4)],
            }),
            json!({}),
        );
        // A Dormant card in lane 2 (Slumber stamped by hand), topped by a Stack card.
        let at = slot(P1, Row::Units, 2);
        let dormant = put_at(s.state_mut(), PLAIN, at);
        find_instance_mut(s.state_mut(), &dormant.id)
            .expect("the unit")
            .slumber = Some(Slumber { turns: Some(2) });
        let mut top = new_instance(s.state_mut(), PLAIN, P1, Zone::Hand { player: P1 });
        assert!(place_on_field(
            s.state_mut(),
            &mut top,
            at,
            PlaceOnFieldOptions { stack: Some(true) }
        ));
        let beside = id_at(&s, P1, 4);
        s.play(HOLE, json!({}));
        s.end_turn();
        s.end_turn();
        assert_eq!(where_is(s.state(), &beside), "exile", "lane 4 was swallowed");
        assert_eq!(where_is(s.state(), &top.id), "p1 units 2", "the pile's top stays");
        assert_eq!(
            where_is(s.state(), &dormant.id),
            "p1 units 2",
            "and so does the Dormant card beneath it"
        );
    }

    #[test]
    fn r3554001_giga_steps_whole_or_is_swallowed() {
        let mut s = board(
            "r3554001-giga",
            json!({ "field": [field_unit(GIGA, 1)] }),
            json!({}),
        );
        run_effect(s.state_mut(), effects::open_black_hole(json_as(json!({}))), P1);
        let giga = id_at(&s, P1, 1);
        s.end_turn();
        s.end_turn();
        // Its shifted lanes reached the hole: the whole GIGA went, counted once.
        assert_eq!(where_is(s.state(), &giga), "exile");
        assert_eq!(s.state().black_hole.map(|hole| hole.swallowed_count()), Some(1));
        for (row, lane) in [
            (Row::Units, 1),
            (Row::Units, 2),
            (Row::Backrow, 1),
            (Row::Backrow, 2),
        ] {
            assert!(
                is_empty(s.state(), slot(P1, row, lane)),
                "p1 {row} {lane} stands empty"
            );
        }
    }
}

/// R7905000: a hole opened `swallowsDormant` (S+ #77's since) swallows and pulls piles holding a Dormant card
/// like any other; the fixture's `HOLE` opens one without it, which passes them by (R4524000).
mod r7905000_dormant {
    use super::*;
    use jackioh_engine::geometry::pull_at_turn_start;

    /// A plain card at `at`, Slumber stamped by hand (white-box), `turns` its countdown.
    fn dormant(s: &mut Scenario, at: ZoneSlot, turns: i32) -> String {
        let id = put_at(s.state_mut(), PLAIN, at).id;
        find_instance_mut(s.state_mut(), &id).expect("the unit").slumber =
            Some(Slumber { turns: Some(turns) });
        id
    }

    /// A Plain stacked on `at`'s pile.
    fn stack(s: &mut Scenario, at: ZoneSlot) -> String {
        let mut top = new_instance(s.state_mut(), PLAIN, P1, Zone::Hand { player: P1 });
        let options = PlaceOnFieldOptions { stack: Some(true) };
        assert!(place_on_field(s.state_mut(), &mut top, at, options));
        top.id
    }

    /// Opens a hole that swallows Dormant piles, pulling at turn starts, with `args` beside the flag.
    fn open(s: &mut Scenario, args: Value) {
        let mut args = args;
        args["swallowsDormant"] = json!(true);
        run_effect(s.state_mut(), effects::open_black_hole(json_as(args)), P1);
        assert!(s.state().black_hole.is_some_and(|hole| hole.swallows_dormant()));
    }

    fn awakened(events: &[GameEvent]) -> usize {
        collect_events!(events, GameEvent::Awakened { .. } => ()).len()
    }

    fn swallowed(s: &Scenario) -> Option<i32> {
        s.state().black_hole.map(|hole| hole.swallowed_count())
    }

    #[test]
    fn r7905000_opening_swallows_a_dormant_pile_in_lane_3_as_one_permanent() {
        let mut s = board("r7905000-open", json!({}), json!({}));
        let mine = dormant(&mut s, slot(P1, Row::Units, 3), 2);
        let theirs = dormant(&mut s, slot(P2, Row::Units, 3), 2);
        let top = stack(&mut s, slot(P2, Row::Units, 3));
        open(&mut s, json!({}));
        let (_, events) = run(s.state_mut(), state_check);
        for id in [&mine, &theirs, &top] {
            assert_eq!(where_is(s.state(), id), "exile", "{id}");
        }
        assert_eq!(swallowed(&s), Some(2), "a pile counts as one swallowed permanent");
        assert_eq!(awakened(&events), 0, "exiled unawakened");
        let gone = find_instance(s.state(), &theirs).expect("in exile");
        assert_eq!(gone.slumber, None, "R78's reset clears the status");
    }

    #[test]
    fn r7905000_the_pull_steps_a_dormant_pile_one_lane_still_dormant_then_swallows_it() {
        let mut s = board(
            "r7905000-pull",
            json!({ "field": [field_unit(PLAIN, 1)] }),
            json!({}),
        );
        let behind = id_at(&s, P1, 1);
        let beside = dormant(&mut s, slot(P1, Row::Units, 2), 3);
        let far = dormant(&mut s, slot(P1, Row::Units, 5), 3);
        open(&mut s, json!({}));
        run(s.state_mut(), |sink| pull_at_turn_start(sink, P1));
        assert_eq!(
            where_is(s.state(), &beside),
            "exile",
            "lane 2's Dormant card reached the hole"
        );
        assert_eq!(
            where_is(s.state(), &behind),
            "p1 units 2",
            "the lane beyond followed in the same pull"
        );
        assert_eq!(
            where_is(s.state(), &far),
            "p1 units 4",
            "lane 5's stepped a lane closer"
        );
        assert_eq!(
            find_instance(s.state(), &far).expect("on the field").slumber,
            Some(Slumber { turns: Some(3) }),
            "still Dormant, its countdown unchanged: a move on the field is no arrival (R1839000)"
        );
        assert_eq!(swallowed(&s), Some(1));
        let (_, events) = run(s.state_mut(), |sink| pull_at_turn_start(sink, P1));
        assert_eq!(where_is(s.state(), &far), "exile");
        assert_eq!(swallowed(&s), Some(3), "lane 2's card was swallowed too");
        assert_eq!(awakened(&events), 0);
    }

    #[test]
    fn r7905000_a_pile_with_a_dormant_card_beneath_its_top_moves_and_goes_whole() {
        let mut s = board("r7905000-pile", json!({}), json!({}));
        let at = slot(P1, Row::Units, 1);
        let under = dormant(&mut s, at, 2);
        let top = stack(&mut s, at);
        open(&mut s, json!({}));
        run(s.state_mut(), |sink| pull_at_turn_start(sink, P1));
        assert_eq!(where_is(s.state(), &top), "p1 units 2", "the pile stepped whole");
        assert_eq!(
            where_is(s.state(), &under),
            "p1 units 2",
            "the Dormant card beneath with it"
        );
        assert!(find_instance(s.state(), &under).is_some_and(|card| card.slumber.is_some()));
        run(s.state_mut(), |sink| pull_at_turn_start(sink, P1));
        assert_eq!(where_is(s.state(), &top), "exile");
        assert_eq!(where_is(s.state(), &under), "exile");
        assert_eq!(swallowed(&s), Some(1), "one pile, one swallowed permanent");
    }

    #[test]
    fn r7905000_a_dormant_pile_can_be_the_swallow_that_closes_the_hole() {
        let mut s = board(
            "r7905000-closes",
            json!({}),
            json!({ "field": [field_unit(PLAIN, 3)] }),
        );
        let mine = dormant(&mut s, slot(P1, Row::Units, 3), 2);
        let theirs = id_at(&s, P2, 3);
        open(&mut s, json!({ "capacity": 1 }));
        run(s.state_mut(), state_check);
        assert_eq!(
            where_is(s.state(), &mine),
            "exile",
            "the active side's Dormant card went first"
        );
        assert_eq!(s.state().black_hole, None, "and closed the hole");
        assert_eq!(where_is(s.state(), &theirs), "p2 units 3");
    }
}

mod r3554002_slash {
    use super::*;

    #[test]
    fn r3554002_slash_exiles_the_lane_and_voids_it() {
        let mut s = board(
            "r3554002-slash",
            json!({
                "hand": [SLASH, PLAIN],
                "field": [field_unit(PLAIN, 3), backrow_card(LANCER, 3)],
            }),
            json!({
                "field": [field_unit(PLAIN, 3), backrow_card(LANCER, 3)],
            }),
        );
        let (mine, theirs) = (id_at(&s, P1, 3), id_at(&s, P2, 3));
        s.play(SLASH, json!({}));
        assert_eq!(where_is(s.state(), &mine), "exile");
        assert_eq!(where_is(s.state(), &theirs), "exile");
        assert_eq!(s.state().slashed_lane, Some(3));
        let plain = s
            .hand(P1)
            .iter()
            .find(|card| card.def_id == PLAIN)
            .expect("a plain in hand")
            .id
            .clone();
        assert!(
            play_zones(&s, &plain).iter().all(|(_, lane)| *lane != 3),
            "no play enters the void: {:?}",
            play_zones(&s, &plain)
        );
        run_effect(
            s.state_mut(),
            effects::summon(json_as(json!({ "defId": PLAIN, "lane": 3 }))),
            P1,
        );
        assert!(
            card_at(s.state(), slot(P1, Row::Units, 3)).is_none(),
            "a summon into the void places nothing"
        );
        run_effect(
            s.state_mut(),
            effects::summon(json_as(json!({ "defId": GIGA, "lane": 3 }))),
            P1,
        );
        assert!(
            card_at(s.state(), slot(P1, Row::Units, 3)).is_none(),
            "a GIGA into the void places nothing"
        );
        // A rotation into the void bounces home, no panic.
        let at_lane_2 = put_at(s.state_mut(), PLAIN, slot(P1, Row::Units, 2));
        run(s.state_mut(), |sink| {
            rotate_rings(
                sink,
                &json_as(json!({ "direction": "right", "perspective": "p1" })),
            )
        });
        assert_eq!(
            where_is(s.state(), &at_lane_2.id),
            "hand",
            "a rotation into the void bounces home"
        );
        run_effect(s.state_mut(), effects::slash_board(json_as(json!({}))), P1);
        assert_eq!(s.state().slashed_lane, Some(3));
    }

    /// R4221001: a Stack card, though it may enter an occupied zone (§6.1), is offered no voided zone
    /// (`zones::accepts_stack_card`).
    #[test]
    fn r4221001_a_stack_card_is_offered_no_zone_the_slash_voided() {
        let mut s = board("r4221001-stack", json!({ "hand": [SLASH, PLAIN] }), json!({}));
        s.play(SLASH, json!({}));
        assert_eq!(s.state().slashed_lane, Some(3));
        let stacker = s
            .hand(P1)
            .iter()
            .find(|card| card.def_id == PLAIN)
            .expect("a plain in hand")
            .id
            .clone();
        find_instance_mut(s.state_mut(), &stacker)
            .expect("in hand")
            .granted_keywords = vec![Keyword::Stack];
        let zones = play_zones(&s, &stacker);
        assert!(!zones.is_empty(), "the Stack card has zones to enter");
        assert!(
            zones.iter().all(|(_, lane)| *lane != 3),
            "no Stack play enters the void: {zones:?}"
        );
    }

    #[test]
    fn r3554002_radiant_slash_lane_prompt_is_answered() {
        let mut s = board(
            "r3554002-prompt",
            json!({ "hand": [{ "def": SLASH, "radiant": true }] }),
            json!({}),
        );
        s.play(SLASH, json!({}));
        assert!(s.state().pending.is_some(), "the lane pick is open");
        assert_eq!(answers(s.state(), P1).len(), 3);
        assert!(
            policy_actions(s.state(), P1, Default::default())
                .iter()
                .any(|action| matches!(action, ActionBody::Answer { .. })),
            "the AI policy answers the pick"
        );
        let timed_out = reduce(s.state(), &Action::new(ActionBody::Timeout, P1, "srv-t"));
        assert_eq!(timed_out.error, None);
        assert!(
            timed_out.state.pending.is_none(),
            "the clock answers the pick through the AI policy"
        );
        assert!(
            SLASH_LANES.contains(&timed_out.state.slashed_lane.unwrap_or(0)),
            "the timeout slashed one of the three lanes"
        );
    }

    #[test]
    fn r3554002_radiant_slash_picks_its_lane() {
        let mut s = board(
            "r3554002-pick",
            json!({
                "hand": [{ "def": SLASH, "radiant": true }],
                "field": [field_unit(PLAIN, 2)],
            }),
            json!({ "field": [field_unit(PLAIN, 2)] }),
        );
        s.play(SLASH, json!({}));
        s.answer(json!(["4"]));
        assert_eq!(s.state().slashed_lane, Some(4));
        assert_eq!(where_is(s.state(), &id_at(&s, P1, 2)), "p1 units 2");
    }

    #[test]
    fn r3554002_lanes_with_cleave_across_crater_and_giga() {
        let mut s = board(
            "r3554002-lanes",
            json!({
                "hand": [SLASH],
                "field": [
                    field_unit(CLEAVER, 1),
                    field_unit(CRATER, 2),
                    field_unit(GIGA, 4),
                ],
            }),
            json!({
                "field": [
                    field_unit(BULWARK, 1),
                    field_unit(BULWARK, 2),
                    field_unit(BULWARK, 5),
                ],
            }),
        );
        s.play(SLASH, json!({}));
        // A Cleave within its half still splashes.
        let (cleaver, first, second) = (id_at(&s, P1, 1), id_at(&s, P2, 1), id_at(&s, P2, 2));
        s.attack(cleaver.as_str(), first.as_str());
        assert_eq!(damage_on(s.state(), &first), 3);
        assert_eq!(damage_on(s.state(), &second), 3, "the Cleave crossed no slash");
        // A GIGA meets a lane from either of its lanes, no farther.
        let giga = live(s.state(), id_at(&s, P1, 4));
        let near = live(s.state(), id_at(&s, P2, 5));
        let far = live(s.state(), id_at(&s, P2, 2));
        assert!(lanes_meet(&giga, &near));
        assert!(!lanes_meet(&giga, &far));
        run_effect(
            s.state_mut(),
            effects::summon(json_as(json!({ "defId": CRATER, "lane": 4 }))),
            P2,
        );
        assert!(
            is_locked(s.state(), slot(P2, Row::Units, 4)),
            "Crater locks its zone"
        );
    }
}

mod r3554003_halves {
    use super::*;

    /// Force `attacker` onto unit `target`: the damage events (none across the slash).
    fn force(state: &mut GameState, attacker: &str, target: &str) -> Vec<GameEvent> {
        let attacker = live(state, attacker);
        let target = AttackTarget::Unit {
            instance: live(state, target),
        };
        run(state, |sink| force_attack(sink, &attacker, &target)).1
    }

    #[test]
    fn r3554003_attacks_taunt_auras_and_scopes_keep_to_their_half() {
        let mut s = board(
            "r3554003-halves",
            json!({
                "hand": [SLASH, CRIER],
                "field": [
                    field_unit(PLAIN, 1),
                    field_unit(AURA, 2),
                    field_unit(PLAIN, 5),
                ],
            }),
            json!({
                "field": [
                    field_unit(PLAIN, 1),
                    field_unit(TAUNT, 5),
                ],
            }),
        );
        s.play(SLASH, json!({}));
        let (mine_left, foe_left) = (id_at(&s, P1, 1), id_at(&s, P2, 1));
        let (mine_right, foe_right) = (id_at(&s, P1, 5), id_at(&s, P2, 5));
        assert_eq!(
            declare(s.state_mut(), &mine_left, &foe_right),
            Some("that unit is across the slash".to_string())
        );
        assert!(!offers_attack(&s, P1, &mine_left, &foe_right));
        assert!(offers_attack(&s, P1, &mine_left, &foe_left));
        assert!(offers_attack(&s, P1, &mine_left, &foe_left));
        // Forced attacks too: silent across the slash, damage within.
        assert!(force(s.state_mut(), &mine_left, &foe_right).is_empty());
        assert!(!force(s.state_mut(), &mine_left, &foe_left).is_empty());
        assert_eq!(unit_view(s.state(), &live(s.state(), &mine_left)).attack, 2);
        assert_eq!(unit_view(s.state(), &live(s.state(), &mine_right)).attack, 1);
        // A scope from one half takes nothing of the other: the crier, on the right.
        s.play(CRIER, json!({ "zone": 4 }));
        assert_eq!(dealt_to(s.last_events(), &foe_right), vec![1]);
        assert!(dealt_to(s.last_events(), &foe_left).is_empty());
    }

    #[test]
    fn r3554003_summons_keep_to_their_half() {
        let mut s = board(
            "r3554003-summon",
            json!({ "hand": [SLASH, MOTHER, MOTHER], "field": [field_unit(PLAIN, 4)] }),
            json!({}),
        );
        s.play(SLASH, json!({}));
        // The summoner's half is full: nothing lands, the other open or not.
        let first = s
            .hand(P1)
            .iter()
            .find(|card| card.def_id == MOTHER)
            .expect("a mother in hand")
            .id
            .clone();
        s.play(first.as_str(), json!({ "zone": 5 }));
        assert_eq!(
            unit_count(s.state(), P1),
            2,
            "the summon fizzled on its full half"
        );
        let before: Vec<String> = s.state().players[P1]
            .units
            .iter()
            .flatten()
            .flatten()
            .map(|card| card.id.clone())
            .collect();
        let second = s
            .hand(P1)
            .iter()
            .find(|card| card.def_id == MOTHER)
            .expect("a mother in hand")
            .id
            .clone();
        s.play(second.as_str(), json!({ "zone": 1 }));
        assert_eq!(where_is(s.state(), &newest_plain(&s, &before)), "p1 units 2");
    }

    /// p1's board slashed at lane 3 (Left 1–2, Right 4–5).
    fn slashed(seed: &str, p1: Value, p2: Value) -> Scenario {
        let mut p1 = p1;
        p1["hand"] = json!([SLASH, PLAIN]);
        let mut s = board(seed, p1, p2);
        s.play(SLASH, json!({}));
        assert_eq!(s.state().slashed_lane, Some(3));
        s
    }

    fn instance(id: &str) -> Selection {
        Selection::Instance {
            instance_id: id.to_string(),
        }
    }

    /// Each target `legal_actions` offers an activation of `source`.
    fn activation_targets(state: &GameState, source: &str) -> Vec<Selection> {
        legal_actions(state, P1)
            .into_iter()
            .filter_map(|action| match action {
                ActionBody::Activate {
                    instance_id, targets, ..
                } if instance_id == source => Some(targets.unwrap_or_default()),
                _ => None,
            })
            .flatten()
            .collect()
    }

    /// `source`'s first ability on `target`, as the client sends it.
    fn activate_on(state: &GameState, source: &str, target: Selection) -> ReduceResult {
        let body = ActionBody::Activate {
            instance_id: source.to_string(),
            ability: None,
            targets: Some(vec![target]),
            modes: None,
            tributes: None,
        };
        reduce(state, &Action::new(body, P1, "r3554003-activate"))
    }

    #[test]
    fn r3554003_an_activation_offers_no_target_across_the_slash_and_reduce_refuses_one() {
        let s = slashed(
            "r3554003-activation",
            json!({ "field": [field_unit(PINGER, 1)] }),
            json!({ "field": [field_unit(PLAIN, 1), field_unit(PLAIN, 5)] }),
        );
        let pinger = id_at(&s, P1, 1);
        let (foe_left, foe_right) = (id_at(&s, P2, 1), id_at(&s, P2, 5));
        let offered = activation_targets(s.state(), &pinger);
        assert!(offered.contains(&instance(&foe_left)), "{offered:?}");
        assert!(!offered.contains(&instance(&foe_right)), "{offered:?}");
        let refused = activate_on(s.state(), &pinger, instance(&foe_right));
        assert!(refused.error.is_some(), "the pick across the slash was accepted");
        assert_eq!(refused.state, *s.state());
        let hit = activate_on(s.state(), &pinger, instance(&foe_left));
        assert_eq!(hit.error, None);
        assert_eq!(damage_on(&hit.state, &foe_left), 1);
        assert_eq!(damage_on(&hit.state, &foe_right), 0);
    }

    #[test]
    fn r3554003_heroes_stay_targetable_from_either_half() {
        let s = slashed(
            "r3554003-heroes",
            json!({ "field": [field_unit(PINGER, 1), field_unit(PINGER, 5)] }),
            json!({}),
        );
        let heroes = [Selection::Hero { player: P1 }, Selection::Hero { player: P2 }];
        for lane in [1, 5] {
            let offered = activation_targets(s.state(), &id_at(&s, P1, lane));
            for hero in &heroes {
                assert!(offered.contains(hero), "lane {lane} lacks {hero:?}: {offered:?}");
            }
        }
        let before = s.state().players[P2].hero.health;
        let hit = activate_on(s.state(), &id_at(&s, P1, 5), Selection::Hero { player: P2 });
        assert_eq!(hit.error, None);
        assert_eq!(hit.state.players[P2].hero.health, before - 1);
    }

    #[test]
    fn r3554003_a_backrow_activation_keeps_to_its_half_and_none_there_lists_none() {
        let mut s = slashed(
            "r3554003-backrow",
            json!({ "field": [backrow_card(PING_FIELD, 5)] }),
            json!({ "field": [field_unit(PLAIN, 1)] }),
        );
        let field = s.backrow(P1, 5).expect("the field spell").id;
        let foe_left = id_at(&s, P2, 1);
        // R703: its required pick has nothing on its half, so it is neither listed nor accepted.
        assert!(s.activations_of(field.as_str()).is_empty());
        assert!(
            activate_on(s.state(), &field, instance(&foe_left))
                .error
                .is_some()
        );
        let foe_right = put_at(s.state_mut(), PLAIN, slot(P2, Row::Units, 4)).id;
        let offered = activation_targets(s.state(), &field);
        assert_eq!(offered, vec![instance(&foe_right)]);
        let hit = activate_on(s.state(), &field, instance(&foe_right));
        assert_eq!(hit.error, None);
        assert_eq!(damage_on(&hit.state, &foe_right), 1);
    }

    #[test]
    fn r3554003_a_heroic_power_reaches_both_halves() {
        let mut s = slashed(
            "r3554003-heroic-power",
            json!({ "field": [backrow_card("fx-heroic-power", 1), field_unit(PINGER, 1)] }),
            json!({ "field": [field_unit(PLAIN, 5)] }),
        );
        let power = s.backrow(P1, 1).expect("the heroic power").id;
        let pinger = id_at(&s, P1, 1);
        for holder in [&power, &pinger] {
            find_instance_mut(s.state_mut(), holder)
                .expect("the holder")
                .memory
                .insert(POWER_KEY.to_string(), json!("ping"));
        }
        let foe_right = id_at(&s, P2, 5);
        assert!(activation_targets(s.state(), &power).contains(&instance(&foe_right)));
        // A Unit holding a power (a fused one, R102) still keeps to its half.
        assert!(!activation_targets(s.state(), &pinger).contains(&instance(&foe_right)));
        let hit = activate_on(s.state(), &power, instance(&foe_right));
        assert_eq!(hit.error, None);
        assert_eq!(damage_on(&hit.state, &foe_right), 1);
    }

    #[test]
    fn r3554003_a_cry_triggered_on_the_field_asks_only_its_half() {
        let mut s = slashed(
            "r3554003-cry",
            json!({ "field": [field_unit(ARC, 1)] }),
            json!({ "field": [field_unit(BULWARK, 1), field_unit(BULWARK, 5)] }),
        );
        let arc = id_at(&s, P1, 1);
        let (foe_left, foe_right) = (id_at(&s, P2, 1), id_at(&s, P2, 5));
        run_effect(
            s.state_mut(),
            effects::trigger_cry(json_as(json!({ "instanceId": arc }))),
            P1,
        );
        let pending = s.state().pending.as_ref().expect("the Cry's target prompt");
        let options = serde_json::to_string(&pending.options).expect("options serialize");
        assert!(options.contains(&foe_left), "{options}");
        assert!(!options.contains(&foe_right), "{options}");
    }

    /// The open prompt's option keys.
    fn option_keys(state: &GameState) -> Vec<String> {
        let pending = state.pending.as_ref().expect("a prompt");
        pending.options.iter().map(|option| option.key.clone()).collect()
    }

    /// `effect` run as p1's, its source `source` (none for a halfless one).
    fn run_from(s: &mut Scenario, source: Option<&str>, effect: Effect) {
        let me = source.map(|id| live(s.state(), id));
        run_with_targets(s.state_mut(), effect, me.as_ref(), vec![], P1);
    }

    #[test]
    fn r3554003_choose_target_and_choose_target_where_offer_only_the_sources_half() {
        let mut s = slashed(
            "r3554003-choose-target",
            json!({ "field": [field_unit(PINGER, 1), field_unit(PLAIN, 5)] }),
            json!({ "field": [field_unit(PLAIN, 1), field_unit(PLAIN, 5), backrow_card(PING_FIELD, 4)] }),
        );
        let pinger = id_at(&s, P1, 1);
        let (mine_right, foe_left, foe_right) = (id_at(&s, P1, 5), id_at(&s, P2, 1), id_at(&s, P2, 5));
        let foe_field = s.backrow(P2, 4).expect("the field spell").id;
        let scope = json!({ "of": ["unit", "backrow", "hero"] });
        let near = vec![
            format!("instance:{pinger}"),
            "hero:p1".to_string(),
            format!("instance:{foe_left}"),
            "hero:p2".to_string(),
        ];
        let start = s.state().clone();
        for effect in [
            effects::choose_target(json_as(json!({ "step": "hit", "scope": scope }))),
            effects::choose_target_where(json_as(json!({ "step": "hit", "scope": scope }))),
        ] {
            *s.state_mut() = start.clone();
            run_from(&mut s, Some(&pinger), effect);
            assert_eq!(option_keys(s.state()), near);
        }
        // A halfless source (none here) still reaches both halves.
        *s.state_mut() = start;
        run_from(
            &mut s,
            None,
            effects::choose_target(json_as(json!({ "step": "hit", "scope": scope }))),
        );
        let keys = option_keys(s.state());
        for far in [&mine_right, &foe_right, &foe_field] {
            assert!(keys.contains(&format!("instance:{far}")), "{keys:?}");
        }
    }

    #[test]
    fn r3554003_a_plague_placement_offers_only_its_half_and_places_nothing_across_the_slash() {
        let mut s = slashed(
            "r3554003-plague",
            json!({ "field": [field_unit(PINGER, 1)] }),
            json!({ "field": [field_unit(PLAIN, 1), field_unit(PLAIN, 5)] }),
        );
        let pinger = id_at(&s, P1, 1);
        let (foe_left, foe_right) = (id_at(&s, P2, 1), id_at(&s, P2, 5));
        let place = || effects::place_plague_tokens(json_as(json!({ "count": 1, "amount": 2 })));
        run_from(&mut s, Some(&pinger), place());
        let near = vec![format!("instance:{pinger}"), format!("instance:{foe_left}")];
        assert_eq!(option_keys(s.state()), near);
        let start = s.state().clone();
        // A prompt that offers the far card anyway (an older one) closes on it with nothing placed.
        let far = PromptOption {
            key: format!("instance:{foe_right}"),
            label: "far".to_string(),
            selection: instance(&foe_right),
            cost: None,
            radiant: None,
        };
        s.state_mut()
            .pending
            .as_mut()
            .expect("the placement prompt")
            .options
            .push(far);
        s.answer(json!([instance(&foe_right)]));
        assert!(s.state().pending.is_none());
        assert_eq!(plague_on(&live(s.state(), &foe_right)), 0);
        *s.state_mut() = start;
        s.answer(json!([instance(&foe_left)]));
        assert_eq!(plague_on(&live(s.state(), &foe_left)), 2);
    }

    fn unit_count(state: &GameState, player: PlayerId) -> usize {
        state.players[player].units.iter().flatten().flatten().count()
    }

    /// The plain summoned since `before`: the summon's.
    fn newest_plain(s: &Scenario, before: &[String]) -> String {
        s.state().players[P1]
            .units
            .iter()
            .flatten()
            .flatten()
            .find(|card| card.def_id == PLAIN && !before.contains(&card.id))
            .map(|card| card.id.clone())
            .expect("a summoned plain")
    }
}

mod r3554004_spell_half {
    use super::*;

    #[test]
    fn r3554004_untargeted_spell_asks_a_half_and_hits_only_it() {
        let mut s = board(
            "r3554004-untargeted",
            json!({ "hand": [SLASH, BLAST] }),
            json!({
                "field": [field_unit(BULWARK, 1), field_unit(BULWARK, 4)],
            }),
        );
        s.play(SLASH, json!({}));
        s.play(BLAST, json!({}));
        assert!(s.state().pending.is_some(), "the half pick is open");
        assert_eq!(answers(s.state(), P1).len(), 2);
        assert!(
            policy_actions(s.state(), P1, Default::default())
                .iter()
                .any(|action| matches!(action, ActionBody::Answer { .. })),
            "the AI policy answers the pick"
        );
        let timed_out = reduce(s.state(), &Action::new(ActionBody::Timeout, P1, "srv-t"));
        assert_eq!(timed_out.error, None);
        assert!(timed_out.state.pending.is_none());
        let (left, right) = (id_at(&s, P2, 1), id_at(&s, P2, 4));
        let hit_left = damage_on(&timed_out.state, &left) > 0;
        let hit_right = damage_on(&timed_out.state, &right) > 0;
        assert!(hit_left != hit_right, "the blast hit exactly one half");
    }

    #[test]
    fn r3554004_targeted_spell_takes_its_targets_half_unasked() {
        let mut s = board(
            "r3554004-targeted",
            json!({ "hand": [SLASH, BOLT] }),
            json!({
                "field": [field_unit(BULWARK, 1), field_unit(BULWARK, 4)],
            }),
        );
        s.play(SLASH, json!({}));
        let right = id_at(&s, P2, 4);
        s.play(
            BOLT,
            json!({ "targets": [{ "pick": "instance", "instanceId": right }] }),
        );
        assert!(s.state().pending.is_none());
        assert_eq!(damage_on(s.state(), &right), 3);
        assert_eq!(damage_on(s.state(), &id_at(&s, P2, 1)), 0);
    }

    #[test]
    fn r3561001_a_spell_that_slashes_the_board_asks_no_half() {
        let mut s = board(
            "r3561001-no-half",
            json!({ "hand": [{ "def": SLASH, "radiant": true }] }),
            json!({}),
        );
        s.play(SLASH, json!({}));
        assert!(s.state().pending.is_some(), "the lane pick is open");
        s.answer(json!(["4"]));
        assert_eq!(s.state().slashed_lane, Some(4));
        assert!(
            s.state().pending.is_none(),
            "the board it slashed asks no half: {:?}",
            s.state().pending
        );
    }
}
