//! GIGA (#3546, R3546000–R3546004): a permanent two lanes wide in both rows, in both lanes for every
//! lane-reading rule; the mark making a card GIGA from hand or on embiggen. R5359000, R5359001: a keeping
//! Fuse leaving a field card GIGA grows it, bouncing what it covers. R9762000, R9762001: a wide Unit that is
//! GIGA fills its whole side, and moves and holds its zones as a GIGA does. On `fixtures/giga.rs`.

use jackioh_engine::config::HAND_CAP;
use jackioh_engine::effects::move_::bounce_card;
use jackioh_engine::effects::transform::vanilla;
use jackioh_engine::effects::{
    SwapArgs, TuneDirection, grant_keyword, grant_keyword_cards, steal, summon, swap,
};
use jackioh_engine::geometry::BlackHole;
use jackioh_engine::giga::{Size, is_giga, lanes_of, occupant_at};
use jackioh_engine::state_check::state_check;
use jackioh_engine::subsystems::fuse::{FuseArgs, fuse};
use jackioh_engine::subsystems::rotation::rotate_rings;
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;
use jackioh_engine::view_for::view_for;
use jackioh_engine::zones::{PlaceOnFieldOptions, place_on_field};

use super::fixtures::giga::*;
use super::fixtures::harness::{
    Bench, act_result, cloak, live, live_mut, run_effect, run_on_sink as run, slot, tune,
};

/// p1's main phase, plain draws; tests end their own turns.
fn board(seed: &str, p1: Value, p2: Value) -> Scenario {
    register_giga_fixtures();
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

/// Offered zones of a play of `id`, as (row, lane).
fn zone_pairs(s: &Scenario, id: &str) -> Vec<(Row, i32)> {
    plays_in(s.state(), P1, id)
        .into_iter()
        .filter_map(|action| match action {
            ActionBody::Play { zone, .. } => zone,
            _ => None,
        })
        .map(|zone| (zone.row, zone.lane))
        .collect()
}

/// Offered unit lanes of a play of `id`, sorted.
fn unit_lanes(s: &Scenario, id: &str) -> Vec<i32> {
    let mut lanes: Vec<i32> = zone_pairs(s, id)
        .into_iter()
        .filter(|(row, _)| *row == Row::Units)
        .map(|(_, lane)| lane)
        .collect();
    lanes.sort();
    lanes
}

fn offers(s: &Scenario, player: PlayerId, attacker: &str, target_id: &str) -> bool {
    legal_actions(s.state(), player).iter().any(|action| {
        matches!(
            action,
            ActionBody::Attack { attacker_id, target_id: offered }
                if attacker_id == attacker && offered == target_id
        )
    })
}

/// The refusal of `attacker`'s attack on unit `target`, or `None`.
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

/// `force_attack` on unit `target`, both read live; its events.
fn force(state: &mut GameState, attacker: &str, target: &str) -> Vec<GameEvent> {
    let attacker = live(state, attacker);
    let target = AttackTarget::Unit {
        instance: live(state, target),
    };
    run(state, |sink| force_attack(sink, &attacker, &target)).1
}

fn dealt_to(events: &[GameEvent], id: &str) -> Vec<i32> {
    collect_events!(events, GameEvent::Damage { target_id, amount, .. } if target_id == id => *amount)
}

fn damage_on(state: &GameState, id: &str) -> i32 {
    find_instance(state, id).map_or(0, |card| card.damage)
}

fn field_unit(def: &str, lane: i32) -> Value {
    json!({ "def": def, "lane": lane })
}

fn backrow_card(def: &str, lane: i32) -> Value {
    json!({ "def": def, "lane": lane, "row": "backrow" })
}

/// Damage enough for 0 health, read through the layers (§10.4).
fn lethal_damage(state: &mut GameState, id: &str) {
    let unit = find_instance(state, id).unwrap_or_else(|| panic!("no instance {id}"));
    let max_health = layers::unit_view(state, unit).max_health;
    live_mut(state, id).damage = max_health;
}

fn where_is(state: &GameState, card: &CardInstance) -> String {
    match find_instance(state, &card.id).map(|found| &found.zone) {
        None => "gone".to_string(),
        Some(Zone::Field { player, row, lane }) => format!("{player} {row} {lane}"),
        Some(zone) => zone.z().to_string(),
    }
}

fn rotate(state: &mut GameState, direction: &str) {
    let (mut events, mut rng) = events_and_rng(state);
    let args = json!({ "direction": direction, "perspective": "p1" });
    rotate_rings(&mut EngineSink::new(state, &mut events, &mut rng), &json_as(args));
}

#[test]
fn a_size_is_multi_zone_exactly_when_it_fills_more_than_one_zone() {
    let anchor = ZoneSlot {
        player: P1,
        row: Row::Units,
        lane: 1,
    };
    for (size, multi) in [
        (Size::One, false),
        (Size::Wide, true),
        (Size::Giga, true),
        (Size::Side, true),
    ] {
        let filled = size.slots(anchor).expect("every size fits from lane 1").len();
        assert_eq!(size.is_multi_zone(), multi, "{size:?}");
        assert_eq!(filled > 1, multi, "{size:?} fills {filled}");
    }
}

mod r3546000_four_zones {
    use super::*;

    #[test]
    fn r3546000_a_giga_is_offered_only_the_left_lanes_where_it_fits() {
        let s = board(
            "r3546000-offered",
            json!({ "mana": 4, "hand": [GIGA_UNIT], "field": [field_unit(PLAIN, 3)] }),
            json!({}),
        );
        let id = s.card(GIGA_UNIT).id.clone();
        assert_eq!(unit_lanes(&s, &id), vec![1, 4]);
    }

    #[test]
    fn r3546000_a_played_giga_fills_four_zones_and_nothing_enters_them() {
        let mut s = board(
            "r3546000-fills",
            json!({ "mana": 4, "hand": [GIGA_UNIT, PLAIN] }),
            json!({}),
        );
        s.play(GIGA_UNIT, json!({ "zone": 2 }));
        let state = s.state();
        for (row, lane) in [
            (Row::Units, 2),
            (Row::Units, 3),
            (Row::Backrow, 2),
            (Row::Backrow, 3),
        ] {
            assert!(
                !is_empty(state, slot(P1, row, lane)),
                "{row} {lane} is filled by the GIGA"
            );
        }
        let id = s.card(PLAIN).id.clone();
        assert_eq!(unit_lanes(&s, &id), vec![1, 4, 5]);
        run_effect(
            s.state_mut(),
            summon(json_as(json!({ "defId": PLAIN, "lane": 3 }))),
            P1,
        );
        assert!(
            card_at(s.state(), slot(P1, Row::Units, 3)).is_none(),
            "a summon into a covered lane places nothing"
        );
    }

    #[test]
    fn r3546000_a_giga_summon_takes_the_leftmost_fit_or_fails() {
        let mut s = board(
            "r3546000-summon-blocked",
            json!({ "field": [field_unit(PLAIN, 2), field_unit(PLAIN, 4)] }),
            json!({}),
        );
        run_effect(s.state_mut(), summon(json_as(json!({ "defId": GIGA_UNIT }))), P1);
        assert!(
            s.state().players[P1]
                .units
                .iter()
                .flatten()
                .flatten()
                .all(|card| card.def_id != GIGA_UNIT),
            "no fit anywhere, so nothing lands"
        );

        let mut s = board(
            "r3546000-summon-fit",
            json!({ "field": [field_unit(PLAIN, 1)] }),
            json!({}),
        );
        run_effect(s.state_mut(), summon(json_as(json!({ "defId": GIGA_UNIT }))), P1);
        let landed = card_at(s.state(), slot(P1, Row::Units, 2))
            .unwrap_or_else(|| panic!("a GIGA summon lands at the leftmost fit"));
        assert_eq!(landed.def_id, GIGA_UNIT);
        assert_eq!(landed.giga, Some(true));
    }

    #[test]
    fn r3546000_a_giga_field_spell_fills_the_unit_zones_of_its_lanes() {
        let s = board(
            "r3546000-field",
            json!({ "mana": 4, "hand": [PLAIN], "field": [backrow_card(GIGA_FIELD, 1)] }),
            json!({}),
        );
        let state = s.state();
        assert!(!is_empty(state, slot(P1, Row::Units, 1)));
        assert!(!is_empty(state, slot(P1, Row::Units, 2)));
        let id = s.card(PLAIN).id.clone();
        assert_eq!(unit_lanes(&s, &id), vec![3, 4, 5]);
    }

    #[test]
    fn r3546000_nothing_stacks_onto_a_giga() {
        let s = board(
            "r3546000-stack",
            json!({ "mana": 4, "hand": [STACKER], "field": [field_unit(GIGA_UNIT, 1)] }),
            json!({}),
        );
        let id = s.card(STACKER).id.clone();
        assert_eq!(unit_lanes(&s, &id), vec![3, 4, 5]);
    }
}

mod r3546000_set_face_down {
    use super::*;

    /// Cloaked given to `id`, then its face-down backrow lanes at `embiggen`.
    fn set_lanes(s: &mut Scenario, id: &str, want: Option<bool>) -> Vec<i32> {
        s.card_mut(id).granted_keywords = vec![Keyword::Cloaked];
        plays_in(s.state(), P1, id)
            .into_iter()
            .filter_map(|action| match action {
                ActionBody::Play {
                    zone: Some(zone),
                    embiggen,
                    face_down: Some(RevealAt::Cloaked),
                    ..
                } if embiggen == want => Some(zone.lane),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn r3546000_a_cloaked_giga_is_offered_face_down_only_where_it_fits() {
        let mut s = board(
            "r3546000-cloaked",
            json!({ "mana": 4, "hand": [GIGA_UNIT, WIDE_UNIT, GROWER] }),
            json!({}),
        );
        let [giga, wide, grower] = [GIGA_UNIT, WIDE_UNIT, GROWER].map(|def| s.card(def).id.clone());
        assert_eq!(set_lanes(&mut s, &giga, None), vec![1, 2, 3, 4], "the row's end");
        s.state_mut().black_hole = Some(BlackHole::new(3, None));
        assert_eq!(set_lanes(&mut s, &giga, None), vec![1, 4], "beside the hole");
        assert_eq!(
            set_lanes(&mut s, &wide, None),
            vec![1, 2, 4, 5],
            "a wide Unit is one zone in the backrow (R5865855)"
        );
        // R3546002: sized at the price it is set for.
        assert_eq!(set_lanes(&mut s, &grower, Some(false)), vec![1, 2, 4, 5]);
        assert_eq!(set_lanes(&mut s, &grower, Some(true)), vec![1, 4]);

        for (id, embiggen) in [(&giga, None), (&grower, Some(true))] {
            let misfit = json!({
                "type": "play",
                "instanceId": id,
                "zone": { "row": "backrow", "lane": 2 },
                "embiggen": embiggen,
                "faceDown": "cloaked",
                "playerId": "p1",
            });
            let refused = act_result(s.state(), misfit);
            assert!(refused.error.is_some(), "a misfit is refused");
            assert_eq!(where_is(&refused.state, &live(s.state(), id)), "hand");
        }
        let set = cloak(s.state_mut(), &giga, 1);
        assert_eq!((set.giga, lanes_of(&set)), (Some(true), vec![1, 2]));
    }

    #[test]
    fn r3546000_a_cloaked_giga_is_offered_no_backrow_anchor_over_a_filled_zone() {
        let mut s = board(
            "r3546000-cloaked-filled",
            json!({ "hand": [GIGA_UNIT], "field": [field_unit(PLAIN, 2)] }),
            json!({}),
        );
        let giga = s.card(GIGA_UNIT).id.clone();
        assert_eq!(set_lanes(&mut s, &giga, None), vec![3, 4]);
    }
}

mod r3546001_both_lanes {
    use super::*;

    #[test]
    fn r3546001_cleave_on_a_giga_hits_the_units_beside_both_its_lanes() {
        let mut s = board(
            "r3546001-cleave-both",
            json!({ "field": [field_unit(CLEAVER, 1)] }),
            json!({ "field": [field_unit(GIGA_UNIT, 2), field_unit(PLAIN, 1), field_unit(PLAIN, 4)] }),
        );
        let cleaver = s.unit(P1, 1).expect("no cleaver in lane 1").id.clone();
        let giga = s.unit(P2, 2).expect("no GIGA in lane 2").id.clone();
        let left = s.unit(P2, 1).expect("no plain in lane 1").id.clone();
        let right = s.unit(P2, 4).expect("no plain in lane 4").id.clone();
        let events = force(s.state_mut(), &cleaver, &giga);
        assert_eq!(dealt_to(&events, &left), vec![3], "beside its first lane");
        assert_eq!(dealt_to(&events, &right), vec![3], "beside its second lane");
        assert_eq!(dealt_to(&events, &giga), vec![3], "the target takes the hit");
    }

    #[test]
    fn r3546001_a_cleave_beside_a_giga_hits_it_once() {
        let mut s = board(
            "r3546001-cleave-once",
            json!({ "field": [field_unit(CLEAVER, 3)] }),
            json!({ "field": [field_unit(GIGA_UNIT, 1), field_unit(PLAIN, 3)] }),
        );
        let cleaver = s.unit(P1, 3).expect("no cleaver in lane 3").id.clone();
        let target = s.unit(P2, 3).expect("no plain in lane 3").id.clone();
        let giga = s.unit(P2, 1).expect("no GIGA in lane 1").id.clone();
        let events = force(s.state_mut(), &cleaver, &target);
        assert_eq!(
            dealt_to(&events, &giga),
            vec![3],
            "a GIGA beside the target takes Cleave's hit once, not per lane"
        );
    }

    /// R4257000: `cleave_struck` (the lethal projection's and the AI's static splash's read) walks both
    /// boards as dealt.
    #[test]
    fn r3546001_the_cleave_struck_board_fact_meets_a_giga_from_either_side() {
        let ids = |units: Vec<CardInstance>| units.into_iter().map(|unit| unit.id).collect::<Vec<_>>();
        let s = board(
            "r3546001-struck-both",
            json!({ "field": [field_unit(CLEAVER, 1)] }),
            json!({ "field": [field_unit(GIGA_UNIT, 2), field_unit(PLAIN, 1), field_unit(PLAIN, 4)] }),
        );
        let cleaver = s.unit(P1, 1).expect("no cleaver in lane 1");
        let giga = s.unit(P2, 2).expect("no GIGA in lane 2");
        let left = s.unit(P2, 1).expect("no plain in lane 1");
        let right = s.unit(P2, 4).expect("no plain in lane 4");
        assert_eq!(
            ids(cleave_struck(s.state(), &cleaver, &giga)),
            vec![giga.id.clone(), left.id.clone(), right.id.clone()],
            "a GIGA target, then the units beside both its lanes"
        );

        let s = board(
            "r3546001-struck-once",
            json!({ "field": [field_unit(CLEAVER, 3)] }),
            json!({ "field": [field_unit(GIGA_UNIT, 1), field_unit(PLAIN, 3)] }),
        );
        let cleaver = s.unit(P1, 3).expect("no cleaver in lane 3");
        let target = s.unit(P2, 3).expect("no plain in lane 3");
        let giga = s.unit(P2, 1).expect("no GIGA in lane 1");
        assert_eq!(
            ids(cleave_struck(s.state(), &cleaver, &target)),
            vec![target.id.clone(), giga.id.clone()],
            "the target, then the GIGA beside it once"
        );
    }

    #[test]
    fn r3546001_only_units_in_this_lane_admits_a_giga_from_either_lane() {
        let mut s = board(
            "r3546001-lane-only",
            json!({ "field": [field_unit(GIGA_UNIT, 1)] }),
            json!({ "field": [field_unit(LANE_ONLY, 2), field_unit(LANE_ONLY, 3)] }),
        );
        let giga = s.unit(P1, 1).expect("no GIGA in lane 1").id.clone();
        let near = s.unit(P2, 2).expect("no lane-only in lane 2").id.clone();
        let far = s.unit(P2, 3).expect("no lane-only in lane 3").id.clone();
        assert!(offers(&s, P1, &giga, &near), "its second lane meets lane 2");
        assert!(!offers(&s, P1, &giga, &far), "neither lane meets lane 3");
        assert!(
            declare(s.state_mut(), &giga, &far)
                .is_some_and(|refusal| refusal.contains("only a unit in its lane")),
            "declared attacks are refused across lanes"
        );
    }

    #[test]
    fn r3546001_a_lane_read_finds_a_giga_in_both_lanes_of_its_row() {
        let s = board(
            "r3546001-reads",
            json!({ "field": [field_unit(GIGA_UNIT, 2)] }),
            json!({}),
        );
        let state = s.state();
        let giga = find_instance(state, &s.unit(P1, 2).expect("no GIGA in lane 2").id)
            .expect("no GIGA")
            .clone();
        assert_eq!(lanes_of(&giga), vec![2, 3]);
        assert_eq!(
            occupant_at(state, slot(P1, Row::Units, 3)).map(|card| card.id.clone()),
            Some(giga.id.clone()),
            "covered in its own row"
        );
        assert!(
            occupant_at(state, slot(P1, Row::Backrow, 2)).is_none(),
            "no unit-zone occupant in the backrow"
        );
        assert!(
            occupant_at(state, slot(P1, Row::Backrow, 3)).is_none(),
            "no unit-zone occupant in the backrow"
        );
        assert!(!lane_is_empty(state, 2), "its anchor lane");
        assert!(!lane_is_empty(state, 3), "its covered lane");
        assert!(lane_is_empty(state, 4), "a free lane");
    }

    #[test]
    fn r3546001_a_giga_attacks_once() {
        let mut s = board(
            "r3546001-once",
            json!({ "field": [field_unit(GIGA_UNIT, 1)] }),
            json!({ "field": [field_unit(PLAIN, 1)] }),
        );
        let giga = s.unit(P1, 1).expect("no GIGA in lane 1").id.clone();
        let plain = s.unit(P2, 1).expect("no plain in lane 1").id.clone();
        force(s.state_mut(), &giga, &plain);
        let state = s.state();
        assert_eq!(damage_on(state, &plain), 2, "one strike of 2");
        assert_eq!(damage_on(state, &giga), 1, "one strike back of 1");
    }
}

mod r3546002_taken_on_entry {
    use super::*;

    #[test]
    fn r3546002_a_hand_card_given_giga_plays_into_four_zones_and_a_bounce_ends_it() {
        let mut s = board("r3546002-grant", json!({ "mana": 4, "hand": [PLAIN] }), json!({}));
        run_effect(
            s.state_mut(),
            grant_keyword_cards(json_as(
                json!({ "scope": { "zones": ["hand"] }, "keyword": { "kind": "GIGA" } }),
            )),
            P1,
        );
        let id = s.card(PLAIN).id.clone();
        assert_eq!(
            unit_lanes(&s, &id),
            vec![1, 2, 3, 4],
            "granted GIGA plays GIGA-sized"
        );
        s.play(PLAIN, json!({ "zone": 1 }));
        let state = s.state();
        for (row, lane) in [
            (Row::Units, 1),
            (Row::Units, 2),
            (Row::Backrow, 1),
            (Row::Backrow, 2),
        ] {
            assert!(!is_empty(state, slot(P1, row, lane)), "{row} {lane} is filled");
        }
        let landed = live(s.state(), &id);
        assert_eq!(landed.giga, Some(true));
        run(s.state_mut(), |sink| {
            let card = find_instance(sink.state, &id).expect("no granted GIGA").clone();
            bounce_card(sink, &card);
        });
        let back = live(s.state(), &id);
        assert_eq!(back.zone.z(), ZoneName::Hand, "bounced to hand");
        assert_eq!(back.giga, None, "R78's reset ends the size");
        assert_eq!(unit_lanes(&s, &id), vec![1, 2, 3, 4, 5], "plain-sized again");
    }

    #[test]
    fn r3546002_an_embiggened_grower_is_giga_and_a_normal_one_is_not() {
        let mut s = board(
            "r3546002-grower",
            json!({ "mana": 4, "hand": [GROWER] }),
            json!({}),
        );
        let id = s.card(GROWER).id.clone();
        let mut normal: Vec<i32> = Vec::new();
        let mut big: Vec<i32> = Vec::new();
        for action in s.plays_of(&id) {
            if let ActionBody::Play { zone, embiggen, .. } = action
                && let Some(zone) = zone
                && zone.row == Row::Units
            {
                if embiggen == Some(true) {
                    big.push(zone.lane);
                } else {
                    normal.push(zone.lane);
                }
            }
        }
        normal.sort();
        big.sort();
        assert_eq!(normal, vec![1, 2, 3, 4, 5], "normal-sized");
        assert_eq!(big, vec![1, 2, 3, 4], "embiggened anchors only");
        s.play(GROWER, json!({ "zone": 4, "embiggen": true }));
        let landed = live(s.state(), &s.unit(P1, 4).expect("no grower in lane 4").id);
        assert_eq!(landed.giga, Some(true), "embiggened lands GIGA");
    }

    /// R979000, R3546002: a GIGA card payable only embiggened, without two adjacent free lanes: no play
    /// listed, and why (I13).
    #[test]
    fn r3546002_r979000_an_embiggened_giga_with_no_room_at_its_only_payable_price_says_why() {
        let s = board(
            "r3546002-cheap-grower",
            json!({
                "mana": 0,
                "hand": [CHEAP_GROWER],
                "field": [field_unit(PLAIN, 2), field_unit(PLAIN, 3), field_unit(PLAIN, 4)],
            }),
            json!({}),
        );
        let id = s.card(CHEAP_GROWER).id.clone();
        // Price (1) is past the mana; embiggened (0) has lanes 1 and 5 open, no pair.
        assert_eq!(zone_pairs(&s, &id), Vec::<(Row, i32)>::new(), "no play is listed");
        let HandView::Cards(hand) = s.view(P1).you.hand else {
            panic!("p1 reads its own hand");
        };
        let shown = hand
            .into_iter()
            .find(|card| card.instance_id == id)
            .expect("p1's view lists the card");
        let reason = shown.play_reason.expect("an unplayable card says why");
        assert!(reason.contains("GIGA"), "{reason}");
    }

    #[test]
    fn r3546002_vanilla_and_a_grant_on_the_field_change_no_size() {
        let mut s = board(
            "r3546002-fixed",
            json!({ "field": [field_unit(GIGA_UNIT, 1), field_unit(PLAIN, 4)] }),
            json!({}),
        );
        let giga = s.unit(P1, 1).expect("no GIGA in lane 1").id.clone();
        let plain = s.unit(P1, 4).expect("no plain in lane 4").id.clone();
        run_effect(s.state_mut(), vanilla(json_as(json!({ "instanceId": giga }))), P1);
        assert_eq!(live(s.state(), &giga).giga, Some(true), "Vanilla keeps the size");
        run_effect(
            s.state_mut(),
            grant_keyword(json_as(
                json!({ "target": { "of": "instance", "instanceId": plain }, "keyword": { "kind": "GIGA" } }),
            )),
            P1,
        );
        let granted = live(s.state(), &plain);
        assert!(
            granted.granted_keywords.contains(&Keyword::Giga),
            "the grant lands"
        );
        assert_eq!(granted.giga, None, "but a field grant changes no size");
    }
}

mod r3546003_moves_whole {
    use super::*;

    #[test]
    fn r3546003_a_rotation_carries_a_giga_whole_or_bounces_it() {
        let mut s = board(
            "r3546003-rotation",
            json!({ "field": [field_unit(GIGA_UNIT, 1), field_unit(GIGA_UNIT, 4)] }),
            json!({}),
        );
        let near = s.unit(P1, 1).expect("no GIGA in lane 1").id.clone();
        let far = s.unit(P1, 4).expect("no GIGA in lane 4").id.clone();
        rotate(s.state_mut(), "right");
        let state = s.state();
        assert_eq!(
            where_is(state, &live(state, &near)),
            "p1 units 2",
            "carried whole"
        );
        assert_eq!(live(state, &near).giga, Some(true));
        let bounced = live(state, &far);
        assert_eq!(bounced.zone.z(), ZoneName::Hand, "no whole landing, so home");
        assert!(!is_empty(state, slot(P1, Row::Units, 2)));
        assert!(!is_empty(state, slot(P1, Row::Units, 3)));
    }

    #[test]
    fn r3546003_a_swap_carries_a_giga_whole() {
        let mut s = board(
            "r3546003-swap",
            json!({ "field": [field_unit(GIGA_UNIT, 1)] }),
            json!({}),
        );
        let id = s.unit(P1, 1).expect("no GIGA in lane 1").id.clone();
        run_effect(
            s.state_mut(),
            swap(SwapArgs {
                what: Some(SwapWhat::Board),
            }),
            P1,
        );
        let state = s.state();
        let moved = live(state, &id);
        assert_eq!(where_is(state, &moved), "p2 units 1");
        assert_eq!(moved.controller, P2);
        assert_eq!(moved.giga, Some(true));
        assert!(!is_empty(state, slot(P2, Row::Units, 2)));
    }

    #[test]
    fn r3546003_a_stolen_giga_needs_four_free_zones() {
        let mut s = board(
            "r3546003-steal",
            json!({}),
            json!({ "field": [field_unit(GIGA_UNIT, 1)] }),
        );
        let id = s.unit(P2, 1).expect("no GIGA in lane 1").id.clone();
        run_effect(s.state_mut(), steal(json_as(json!({ "instanceId": id }))), P1);
        assert_eq!(where_is(s.state(), &live(s.state(), &id)), "p1 units 1");

        let mut s = board(
            "r3546003-steal-blocked",
            json!({ "field": [field_unit(PLAIN, 1), field_unit(PLAIN, 3), field_unit(PLAIN, 5)] }),
            json!({ "field": [field_unit(GIGA_UNIT, 1)] }),
        );
        let id = s.unit(P2, 1).expect("no GIGA in lane 1").id.clone();
        run_effect(s.state_mut(), steal(json_as(json!({ "instanceId": id }))), P1);
        let state = s.state();
        let stayed = live(state, &id);
        assert_eq!(where_is(state, &stayed), "p2 units 1", "no fit, so no steal");
        assert_eq!(stayed.controller, P2);
        assert_eq!(
            stayed.marked_destroyed,
            Some(true),
            "R4205000: marked destroyed instead"
        );
    }

    #[test]
    fn r4205000_r3546003_a_giga_with_no_fit_is_destroyed() {
        let mut s = board(
            "r4205000-giga-no-fit",
            json!({ "field": [field_unit(PLAIN, 1), field_unit(PLAIN, 3), field_unit(PLAIN, 5)] }),
            json!({ "field": [field_unit(GIGA_UNIT, 1)] }),
        );
        let id = s.unit(P2, 1).expect("no GIGA in lane 1").id.clone();
        let stolen = run_effect(s.state_mut(), steal(json_as(json!({ "instanceId": id }))), P1);
        assert!(stolen.is_empty(), "no fit, so nothing changes sides");
        let state = s.state_mut();
        let mut bench = Bench::new(&*state);
        state_check(&mut bench.sink(state));
        let state = s.state();
        let gone = live(state, &id);
        assert_eq!(where_is(state, &gone), "graveyard");
        assert_eq!(gone.owner, P2);
        assert!(
            is_empty(state, slot(P2, Row::Units, 1)),
            "its four zones are free"
        );
        assert!(
            bench
                .events
                .iter()
                .any(|event| matches!(event, GameEvent::Destroyed { instance_id, .. } if *instance_id == id))
        );
    }

    #[test]
    fn r3546003_a_reborn_giga_returns_into_its_four_zones() {
        let mut s = board(
            "r3546003-reborn",
            json!({ "field": [field_unit(REBORN_GIGA, 1)] }),
            json!({}),
        );
        let id = s.unit(P1, 1).expect("no Reborn GIGA in lane 1").id.clone();
        let state = s.state_mut();
        lethal_damage(state, &id);
        let mut bench = Bench::new(&*state);
        state_check(&mut bench.sink(state));
        let state = s.state();
        let back = live(state, &id);
        assert_eq!(where_is(state, &back), "p1 units 1");
        assert_eq!(back.giga, Some(true), "returns at its size");
        assert_eq!(back.reborn_spent, Some(true));
        assert_eq!(back.damage, 0, "a 1/1 returns at 1 health");
        assert!(!is_empty(state, slot(P1, Row::Units, 2)), "its cover holds");
        assert!(!is_empty(state, slot(P1, Row::Backrow, 1)), "its cover holds");
    }
}

mod r3546004_anchor_view {
    use super::*;

    #[test]
    fn r3546004_the_view_draws_a_giga_at_its_anchor() {
        let s = board(
            "r3546004-unit",
            json!({ "field": [field_unit(GIGA_UNIT, 1)] }),
            json!({}),
        );
        let view = view_for(s.state(), P2);
        assert_eq!(
            view.opponent.units[0].as_ref().expect("no anchor unit").giga,
            Some(true),
            "the flag rides the anchor"
        );
        assert!(view.opponent.units[1].is_none(), "covered units read empty");
        assert!(view.opponent.backrow[0].is_none(), "covered backrow reads empty");
        assert!(view.opponent.backrow[1].is_none(), "covered backrow reads empty");

        let s = board(
            "r3546004-facedown",
            json!({ "field": [backrow_card(GIGA_TRAP, 1)] }),
            json!({}),
        );
        let view = view_for(s.state(), P2);
        match &view.opponent.backrow[0] {
            Some(BackrowView::FaceDown(face)) => assert_eq!(
                face.giga,
                Some(true),
                "the size is public on a face-down card too"
            ),
            other => panic!("no face-down card at the anchor: {other:?}"),
        }
        assert!(view.opponent.backrow[1].is_none(), "covered backrow reads empty");
        assert!(view.opponent.units[0].is_none(), "covered units read empty");
        assert!(view.opponent.units[1].is_none(), "covered units read empty");
    }
}

mod r391_r3546000_tribute_a_giga {
    use super::*;

    /// Offered zones of a play of `id` with their Tribute, sorted.
    fn tributed_plays(s: &Scenario, id: &str) -> Vec<(Row, i32, Vec<String>)> {
        let mut plays: Vec<(Row, i32, Vec<String>)> = s
            .plays_of(id)
            .into_iter()
            .filter_map(|action| match action {
                ActionBody::Play {
                    zone: Some(zone),
                    tributes,
                    ..
                } => Some((zone.row, zone.lane, tributes.unwrap_or_default())),
                _ => None,
            })
            .collect();
        plays.sort();
        plays
    }

    /// The refusal of p1's `id` into (`row`, `lane`) paying `tributes`, or `None`.
    fn refusal(s: &Scenario, id: &str, row: Row, lane: i32, tributes: &[&str]) -> Option<String> {
        let body = ActionBody::Play {
            instance_id: id.to_string(),
            zone: Some(ZoneChoice {
                row,
                lane,
                player: None,
                place: None,
            }),
            x: None,
            embiggen: None,
            equip: None,
            tributes: Some(tributes.iter().map(|tribute| tribute.to_string()).collect()),
            targets: None,
            modes: None,
            plague: None,
            face_down: None,
        };
        reduce(s.state(), &Action::new(body, P1, "tribute a giga")).error
    }

    fn says_not_open(error: Option<String>) -> bool {
        error.is_some_and(|message| message.contains("not open"))
    }

    fn in_graveyard(s: &Scenario, id: &str) -> bool {
        s.state().players[P1].graveyard.iter().any(|card| card.id == id)
    }

    /// R391, R3546000: a GIGA Tribute card (S+ #52's shape) on a GIGA Unit takes its four emptied zones,
    /// covered three included, and the lane past.
    #[test]
    fn r391_r3546000_a_giga_tribute_card_anchors_in_the_zones_its_tributed_giga_covers() {
        let mut s = board(
            "r391-r3546000-giga-for-giga",
            json!({
                "mana": 4,
                "hand": [TRIBUTE_GIGA],
                "field": [field_unit(GIGA_UNIT, 1), field_unit(PLAIN, 4)],
            }),
            json!({}),
        );
        let id = s.card(TRIBUTE_GIGA).id.clone();
        let giga = s.unit(P1, 1).expect("no GIGA in lane 1").id.clone();
        let plain = s.unit(P1, 4).expect("no plain in lane 4").id.clone();
        let state = s.state();
        assert!(freed_by_tribute(
            state,
            &slot(P1, Row::Backrow, 1),
            std::slice::from_ref(&giga)
        ));
        assert!(freed_by_tribute(
            state,
            &slot(P1, Row::Units, 2),
            std::slice::from_ref(&giga)
        ));
        assert!(
            !freed_by_tribute(state, &slot(P1, Row::Units, 2), std::slice::from_ref(&plain)),
            "tributing another Unit leaves the GIGA where it stands"
        );
        assert_eq!(
            tributed_plays(&s, &id),
            vec![
                (Row::Backrow, 1, vec![giga.clone()]),
                (Row::Backrow, 2, vec![giga.clone()]),
                (Row::Backrow, 3, vec![plain.clone()]),
                (Row::Backrow, 4, vec![plain.clone()]),
            ]
        );
        assert_eq!(refusal(&s, &id, Row::Backrow, 1, &[&giga]), None);
        assert!(refusal(&s, &id, Row::Backrow, 1, &[&plain]).is_some());

        s.play(TRIBUTE_GIGA, json!({ "zone": 1, "tributes": [giga.clone()] }));
        let state = s.state();
        let landed = card_at(state, slot(P1, Row::Backrow, 1)).expect("the Tribute card lands at backrow 1");
        assert_eq!(landed.id, id);
        assert_eq!(landed.giga, Some(true));
        assert!(in_graveyard(&s, &giga), "the tributed GIGA is in the graveyard");
        for (row, lane) in [
            (Row::Backrow, 1),
            (Row::Units, 1),
            (Row::Backrow, 2),
            (Row::Units, 2),
        ] {
            assert!(!is_empty(state, slot(P1, row, lane)), "{row} {lane} is filled");
            assert!(
                !is_reserved(state, slot(P1, row, lane)),
                "{row} {lane} is no longer reserved"
            );
        }
    }

    /// R391, R3546000: with the tributed GIGA its only fit, a GIGA Tribute card is listed it, unrefused in
    /// view, and a zone-less play takes it.
    #[test]
    fn r391_r3546000_a_lone_giga_pays_for_a_giga_tribute_card_that_names_no_zone_and_its_reason_clears() {
        let mut s = board(
            "r391-r3546000-lone-giga",
            json!({
                "mana": 4,
                "hand": [TRIBUTE_GIGA],
                "field": [field_unit(GIGA_UNIT, 1), backrow_card(GIGA_FIELD, 3)],
            }),
            json!({}),
        );
        let id = s.card(TRIBUTE_GIGA).id.clone();
        let giga = s.unit(P1, 1).expect("no GIGA in lane 1").id.clone();
        assert_eq!(zone_pairs(&s, &id), vec![(Row::Backrow, 1)]);
        let HandView::Cards(hand) = s.view(P1).you.hand else {
            panic!("p1 reads its own hand");
        };
        let shown = hand
            .into_iter()
            .find(|card| card.instance_id == id)
            .expect("p1's view lists the card");
        assert_eq!(shown.play_reason, None, "a playable card gives no reason");

        s.play(TRIBUTE_GIGA, json!({ "tributes": [giga.clone()] }));
        let landed = card_at(s.state(), slot(P1, Row::Backrow, 1)).expect("the play takes backrow 1");
        assert_eq!(landed.id, id);
        assert!(in_graveyard(&s, &giga), "the tributed GIGA is in the graveyard");
    }

    /// R391, R3546000: not past a Lock, or a Reborn GIGA's reserved zone (R64).
    #[test]
    fn r391_r3546000_a_tribute_card_may_enter_either_lane_its_tributed_giga_covered_unless_reborn_or_locked()
    {
        let p1 = |giga: &str| {
            json!({
                "mana": 4,
                "hand": [TRIBUTE_PLAIN],
                "field": [field_unit(giga, 1), field_unit(PLAIN, 3), field_unit(PLAIN, 4), field_unit(PLAIN, 5)],
            })
        };
        let mut s = board("r391-r3546000-lane-two", p1(GIGA_UNIT), json!({}));
        let id = s.card(TRIBUTE_PLAIN).id.clone();
        let giga = s.unit(P1, 1).expect("no GIGA in lane 1").id.clone();
        let third = s.unit(P1, 3).expect("no plain in lane 3").id.clone();
        let paid_by_giga = |s: &Scenario| -> Vec<i32> {
            tributed_plays(s, &id)
                .into_iter()
                .filter(|(row, _, tributes)| *row == Row::Units && *tributes == vec![giga.clone()])
                .map(|(_, lane, _)| lane)
                .collect()
        };
        assert_eq!(paid_by_giga(&s), vec![1, 2]);
        assert!(
            says_not_open(refusal(&s, &id, Row::Units, 2, &[&third])),
            "another Unit's Tribute leaves lane 2 covered"
        );
        lock_zone(s.state_mut(), slot(P1, Row::Units, 2));
        assert_eq!(paid_by_giga(&s), vec![1], "a Locked covered zone stays shut");
        unlock_zone(s.state_mut(), slot(P1, Row::Units, 2));

        s.play(TRIBUTE_PLAIN, json!({ "zone": 2, "tributes": [giga.clone()] }));
        let state = s.state();
        let landed = card_at(state, slot(P1, Row::Units, 2)).expect("the Tribute card lands in lane 2");
        assert_eq!(landed.id, id);
        assert!(in_graveyard(&s, &giga), "the tributed GIGA is in the graveyard");
        for (row, lane) in [(Row::Units, 1), (Row::Backrow, 1), (Row::Backrow, 2)] {
            assert!(is_open(state, slot(P1, row, lane)), "{row} {lane} is open again");
        }

        let s = board("r391-r3546000-reborn", p1(REBORN_GIGA), json!({}));
        let id = s.card(TRIBUTE_PLAIN).id.clone();
        let reborn = s.unit(P1, 1).expect("no Reborn GIGA in lane 1").id.clone();
        assert!(
            tributed_plays(&s, &id)
                .iter()
                .all(|(_, _, tributes)| *tributes != vec![reborn.clone()]),
            "a Reborn GIGA's zones stay reserved, so tributing it frees none"
        );
    }

    /// R391, R9699000: a Stack card enters either lane its own Tribute of a GIGA empties; with another Unit
    /// tributed it lands on neither.
    #[test]
    fn r9699000_a_stack_card_enters_either_lane_its_tributed_giga_filled() {
        let mut s = board(
            "r9699000-stack-for-giga",
            json!({
                "mana": 4,
                "hand": [TRIBUTE_STACKER],
                "field": [field_unit(GIGA_UNIT, 1), field_unit(PLAIN, 3)],
            }),
            json!({}),
        );
        let id = s.card(TRIBUTE_STACKER).id.clone();
        let giga = s.unit(P1, 1).expect("no GIGA in lane 1").id.clone();
        let plain = s.unit(P1, 3).expect("no plain in lane 3").id.clone();
        let paid_by = |tribute: &String| -> Vec<i32> {
            tributed_plays(&s, &id)
                .into_iter()
                .filter(|(row, _, tributes)| *row == Row::Units && *tributes == vec![tribute.clone()])
                .map(|(_, lane, _)| lane)
                .collect()
        };
        assert_eq!(paid_by(&giga), vec![1, 2, 3, 4, 5]);
        assert_eq!(paid_by(&plain), vec![3, 4, 5]);
        assert!(refusal(&s, &id, Row::Units, 2, &[&plain]).is_some());

        s.play(TRIBUTE_STACKER, json!({ "zone": 2, "tributes": [giga.clone()] }));
        let landed = card_at(s.state(), slot(P1, Row::Units, 2)).expect("the Stack card lands in lane 2");
        assert_eq!(landed.id, id);
        assert!(in_graveyard(&s, &giga), "the tributed GIGA is in the graveyard");
    }
}

/// R5359000, R5359001: a keeping Fuse (#85's shape) of `ingredient` into field card `kept`; the kept card and
/// events.
fn fuse_into_kept(state: &mut GameState, ingredient: &str, kept: &str) -> (CardInstance, Vec<GameEvent>) {
    let ingredient = live(state, ingredient);
    let kept = live(state, kept);
    let (result, events) = run(state, |sink| {
        fuse(
            sink,
            FuseArgs {
                ingredients: vec![ingredient],
                target: Some(kept),
                ..FuseArgs::default()
            },
        )
    });
    (result.expect("the fusion is made"), events)
}

fn bounced(events: &[GameEvent], id: &str) -> bool {
    events
        .iter()
        .any(|event| matches!(event, GameEvent::Bounced { instance_id, .. } if instance_id == id))
}

mod r5359000_a_fusion_grows_giga {
    use super::*;

    #[test]
    fn r5359000_a_kept_unit_fused_with_giga_fills_four_zones_in_both_its_lanes() {
        let mut s = board(
            "r5359000-grows",
            json!({ "hand": [GIGA_UNIT], "field": [{ "def": PLAIN, "lane": 2, "damage": 1 }] }),
            json!({}),
        );
        let kept = s.unit(P1, 2).expect("no plain in lane 2").id.clone();
        let giga = s.card(GIGA_UNIT).id.clone();
        assert!(!is_giga(&live(s.state(), &kept)), "PREMISE: one zone wide");
        let (result, _) = fuse_into_kept(s.state_mut(), &giga, &kept);
        assert_eq!(result.id, kept, "the kept card is the result");
        let state = s.state();
        let grown = live(state, &kept);
        assert!(is_giga(&grown), "the fusion makes it GIGA");
        assert_eq!(grown.giga, Some(true));
        assert_eq!(lanes_of(&grown), vec![2, 3], "in both its lanes");
        assert_eq!(where_is(state, &grown), "p1 units 2", "anchored where it stood");
        assert_eq!(grown.damage, 1, "R77: it keeps its damage");
        for (row, lane) in [
            (Row::Units, 2),
            (Row::Units, 3),
            (Row::Backrow, 2),
            (Row::Backrow, 3),
        ] {
            assert!(!is_empty(state, slot(P1, row, lane)), "{row} {lane} is filled");
        }
        assert!(is_empty(state, slot(P1, Row::Units, 4)), "and no more");
    }

    #[test]
    fn r5359000_a_kept_card_in_its_rows_last_lane_anchors_one_lane_left() {
        let mut s = board(
            "r5359000-last-lane",
            json!({
                "hand": [GIGA_UNIT],
                "field": [{ "def": PLAIN, "lane": 5, "damage": 2 }, field_unit(PLAIN, 4)],
            }),
            json!({}),
        );
        let kept = s.unit(P1, 5).expect("no plain in lane 5").id.clone();
        let beside = s.unit(P1, 4).expect("no plain in lane 4").id.clone();
        let giga = s.card(GIGA_UNIT).id.clone();
        let (_, events) = fuse_into_kept(s.state_mut(), &giga, &kept);
        let state = s.state();
        let grown = live(state, &kept);
        assert!(is_giga(&grown));
        assert_eq!(where_is(state, &grown), "p1 units 4", "anchored one lane left");
        assert_eq!(lanes_of(&grown), vec![4, 5], "still in its own lane");
        assert_eq!(grown.damage, 2, "a move within the field keeps its damage");
        assert_eq!(
            live(state, &beside).zone,
            Zone::Hand { player: P1 },
            "the card in lane 4 is bounced to its hand"
        );
        assert!(bounced(&events, &beside));
        assert!(!bounced(&events, &kept), "the kept card itself is never bounced");
    }

    #[test]
    fn r3546002_r5359000_fusing_giga_into_a_hand_card_still_enters_the_field_giga() {
        let mut s = board(
            "r5359000-hand",
            json!({ "mana": 4, "hand": [PLAIN, GIGA_UNIT] }),
            json!({}),
        );
        let id = s.card(PLAIN).id.clone();
        let into = live(s.state(), &id);
        let giga = s.card(GIGA_UNIT).clone();
        let (result, _) = run(s.state_mut(), |sink| {
            fuse(
                sink,
                FuseArgs {
                    ingredients: vec![giga],
                    into: Some(into),
                    ..FuseArgs::default()
                },
            )
        });
        assert!(result.is_some(), "the fusion is made");
        let held = live(s.state(), &id);
        assert_eq!(held.zone, Zone::Hand { player: P1 }, "it stays in the hand");
        assert_eq!(held.giga, None, "no size in a hand");
        assert_eq!(unit_lanes(&s, &id), vec![1, 2, 3, 4], "it plays GIGA-sized");
        s.play(id.as_str(), json!({ "zone": 1 }));
        let landed = live(s.state(), &id);
        assert_eq!(landed.giga, Some(true), "R3546002: it enters the field GIGA");
        assert_eq!(lanes_of(&landed), vec![1, 2]);
    }

    #[test]
    fn r5359000_a_field_grant_changes_no_size_until_the_cards_next_fusion() {
        let mut s = board(
            "r5359000-grant",
            json!({ "hand": [PLAIN], "field": [field_unit(PLAIN, 1)] }),
            json!({}),
        );
        let kept = s.unit(P1, 1).expect("no plain in lane 1").id.clone();
        let other = s
            .hand(P1)
            .into_iter()
            .find(|card| card.def_id == PLAIN)
            .expect("no plain in hand")
            .id;
        run_effect(
            s.state_mut(),
            grant_keyword(json_as(
                json!({ "target": { "of": "instance", "instanceId": kept }, "keyword": { "kind": "GIGA" } }),
            )),
            P1,
        );
        assert_eq!(live(s.state(), &kept).giga, None, "a field grant changes no size");
        fuse_into_kept(s.state_mut(), &other, &kept);
        let grown = live(s.state(), &kept);
        assert!(
            grown.granted_keywords.contains(&Keyword::Giga),
            "R77: the kept card keeps its grant"
        );
        assert_eq!(lanes_of(&grown), vec![1, 2], "and its next fusion grows it");
    }
}

mod r5359001_what_it_covers_is_bounced {
    use super::*;

    #[test]
    fn r5359001_a_unit_and_a_face_down_trap_it_covers_go_to_hand_with_no_death() {
        let mut s = board(
            "r5359001-bounce",
            json!({
                "hand": [GIGA_UNIT],
                "field": [field_unit(PLAIN, 2), field_unit(DEATH_WARDEN, 3), backrow_card(PLAIN_TRAP, 2)],
            }),
            json!({}),
        );
        let kept = s.unit(P1, 2).expect("no plain in lane 2").id.clone();
        let warden = s.unit(P1, 3).expect("no warden in lane 3").id.clone();
        let trap = s.backrow(P1, 2).expect("no trap in backrow 2");
        assert_ne!(trap.face_up, Some(true), "PREMISE: the trap is face-down");
        let trap = trap.id;
        let giga = s.card(GIGA_UNIT).id.clone();
        let destroyed = s.state().counters.destroyed;
        let health = s.state().players[P2].hero.health;
        let (_, events) = fuse_into_kept(s.state_mut(), &giga, &kept);
        let state = s.state();
        assert_eq!(live(state, &warden).zone, Zone::Hand { player: P1 });
        assert_eq!(live(state, &trap).zone, Zone::Hand { player: P1 });
        assert!(bounced(&events, &warden) && bounced(&events, &trap));
        let fused_at = events
            .iter()
            .position(|event| matches!(event, GameEvent::Fused { .. }))
            .expect("a fused event");
        let first_bounce = events
            .iter()
            .position(|event| matches!(event, GameEvent::Bounced { .. }))
            .expect("a bounced event");
        assert!(fused_at < first_bounce, "the fusion lands, then the bounces");
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, GameEvent::Destroyed { .. })),
            "a Bounce, no Death: Indestructible holds nothing"
        );
        assert_eq!(state.counters.destroyed, destroyed, "nothing counts as destroyed");
        assert_eq!(state.players[P2].hero.health, health, "no Death trigger ran");
        let seen = serde_json::to_string(&view_for(state, P2)).expect("the view serializes");
        assert!(
            !seen.contains(PLAIN_TRAP),
            "the face-down Trap returns hidden from the opponent"
        );
        assert!(
            serde_json::to_string(&view_for(state, P1))
                .expect("the view serializes")
                .contains(PLAIN_TRAP),
            "PREMISE: its controller reads it in hand"
        );
    }

    #[test]
    fn r5359001_a_token_it_covers_is_gone() {
        let mut s = board(
            "r5359001-token",
            json!({ "hand": [GIGA_UNIT], "field": [field_unit(PLAIN, 2), field_unit(UNIT_TOKEN, 3)] }),
            json!({}),
        );
        let kept = s.unit(P1, 2).expect("no plain in lane 2").id.clone();
        let token = s.unit(P1, 3).expect("no token in lane 3").id.clone();
        let giga = s.card(GIGA_UNIT).id.clone();
        let (_, events) = fuse_into_kept(s.state_mut(), &giga, &kept);
        assert!(bounced(&events, &token), "the token is bounced");
        let state = s.state();
        assert!(
            find_instance(state, &token).is_none_or(|card| card.zone.z() == ZoneName::Gone),
            "R11: and ceases to exist, in no hand"
        );
        assert!(
            state.players[P1].hand.iter().all(|card| card.id != token),
            "it never reaches the hand"
        );
    }

    #[test]
    fn r5359001_a_bounced_card_a_full_hand_burns() {
        let full: Vec<&str> = vec![PLAIN; HAND_CAP as usize];
        let mut s = board(
            "r5359001-burn",
            json!({ "hand": full, "field": [field_unit(PLAIN, 2), field_unit(PLAIN, 3)] }),
            json!({ "hand": [GIGA_UNIT] }),
        );
        let kept = s.unit(P1, 2).expect("no plain in lane 2").id.clone();
        let covered = s.unit(P1, 3).expect("no plain in lane 3").id.clone();
        let giga = s.card(GIGA_UNIT).id.clone();
        assert_eq!(s.hand(P1).len(), HAND_CAP as usize, "PREMISE: a full hand");
        let (_, events) = fuse_into_kept(s.state_mut(), &giga, &kept);
        assert_eq!(
            live(s.state(), &covered).zone,
            Zone::Graveyard { player: P1 },
            "the full hand burns it"
        );
        assert!(
            events.iter().any(
                |event| matches!(event, GameEvent::Burned { instance_id, .. } if *instance_id == covered)
            )
        );
        assert!(is_giga(&live(s.state(), &kept)), "the growth stands");
    }

    #[test]
    fn r5359001_a_giga_it_overlaps_is_bounced_whole() {
        let mut s = board(
            "r5359001-overlap",
            json!({
                "hand": [GIGA_UNIT],
                "field": [field_unit(PLAIN, 5), { "def": GIGA_FIELD, "lane": 3, "row": "backrow", "faceUp": true }],
            }),
            json!({}),
        );
        let kept = s.unit(P1, 5).expect("no plain in lane 5").id.clone();
        let field = s.backrow(P1, 3).expect("no GIGA in backrow 3").id.clone();
        assert!(
            is_giga(&live(s.state(), &field)),
            "PREMISE: the Field Spell covers lanes 3 and 4"
        );
        let giga = s.card(GIGA_UNIT).id.clone();
        fuse_into_kept(s.state_mut(), &giga, &kept);
        let state = s.state();
        let gone = live(state, &field);
        assert_eq!(gone.zone, Zone::Hand { player: P1 }, "bounced whole");
        assert_eq!(gone.giga, None, "R78's reset ends its size");
        assert!(is_empty(state, slot(P1, Row::Units, 3)), "its other lane is free");
        assert!(
            is_empty(state, slot(P1, Row::Backrow, 3)),
            "its other lane is free"
        );
        let grown = live(state, &kept);
        assert_eq!(where_is(state, &grown), "p1 units 4");
        assert_eq!(lanes_of(&grown), vec![4, 5]);
    }
}

/// The zones of `player`'s side nothing may enter, row by row: ten with a whole-side Unit there.
fn filled(state: &GameState, player: PlayerId) -> Vec<(Row, i32)> {
    let mut zones = Vec::new();
    for row in [Row::Units, Row::Backrow] {
        zones.extend((1..=5).map(|lane| (row, lane)));
    }
    zones.retain(|(row, lane)| !is_empty(state, slot(player, *row, *lane)));
    zones
}

const SIDE_ZONES: usize = 10;

mod r9762000_a_giga_wide_unit_fills_its_whole_side {
    use super::*;

    #[test]
    fn r9762000_it_is_played_from_lane_1_and_only_onto_an_empty_side() {
        let mut s = board(
            "r9762000-play",
            json!({ "mana": 4, "hand": [SIDE_UNIT, PLAIN, PLAIN_TRAP] }),
            json!({ "field": [field_unit(PLAIN, 3)] }),
        );
        let id = s.card(SIDE_UNIT).id.clone();
        assert_eq!(zone_pairs(&s, &id), vec![(Row::Units, 1)]);
        s.expect_refused(|s| s.play(id.as_str(), json!({ "zone": 2 })));
        s.play(id.as_str(), json!({ "zone": 1 }));
        let state = s.state();
        let landed = live(state, &id);
        assert_eq!((landed.giga, landed.wide), (Some(true), Some(true)));
        assert_eq!(lanes_of(&landed), vec![1, 2, 3, 4, 5]);
        assert_eq!(filled(state, P1).len(), SIDE_ZONES);
        assert_eq!(
            filled(state, P2),
            vec![(Row::Units, 3)],
            "the other side is left alone"
        );
        for held in [PLAIN, PLAIN_TRAP] {
            assert!(zone_pairs(&s, &s.card(held).id).is_empty(), "no room for {held}");
        }
    }

    #[test]
    fn r9762000_one_card_anywhere_on_its_side_keeps_it_out() {
        for blocker in [field_unit(PLAIN, 5), backrow_card(PLAIN_TRAP, 4)] {
            let mut s = board(
                "r9762000-blocked",
                json!({ "mana": 4, "hand": [SIDE_UNIT], "field": [blocker] }),
                json!({}),
            );
            let id = s.card(SIDE_UNIT).id.clone();
            assert!(zone_pairs(&s, &id).is_empty(), "{blocker}");
            s.expect_refused_with(
                |s| s.play(id.as_str(), json!({ "zone": 1 })),
                "every zone on its side",
            );
            let summoned = run_effect(s.state_mut(), summon(json_as(json!({ "defId": SIDE_UNIT }))), P1);
            assert!(summoned.is_empty(), "nor is it summoned: {blocker}");
        }
    }

    #[test]
    fn r9762000_it_is_met_in_every_lane_of_its_row() {
        let s = board(
            "r9762000-lanes",
            json!({ "field": [field_unit(PLAIN, 5)] }),
            json!({ "field": [field_unit(SIDE_UNIT, 1)] }),
        );
        let state = s.state();
        let id = s.unit(P2, 1).expect("no Unit in lane 1").id;
        for lane in 1..=5 {
            let met = occupant_at(state, slot(P2, Row::Units, lane)).map(|unit| unit.id.clone());
            assert_eq!(met, Some(id.clone()), "lane {lane}");
        }
        let view = view_for(state, P1);
        let anchor = view.opponent.units[0].as_ref().expect("no anchor unit");
        assert_eq!((anchor.giga, anchor.wide), (Some(true), Some(true)));
        assert!(view.opponent.units[1..].iter().all(Option::is_none));
        assert!(view.opponent.backrow.iter().all(Option::is_none));
    }

    #[test]
    fn r9762000_a_fusion_that_makes_a_wide_unit_giga_grows_it_from_lane_1_and_bounces_the_rest() {
        let mut s = board(
            "r9762000-grows",
            json!({
                "hand": [GIGA_UNIT],
                "field": [
                    { "def": WIDE_UNIT, "lane": 3, "damage": 1 },
                    field_unit(PLAIN, 1),
                    backrow_card(PLAIN_TRAP, 5),
                ],
            }),
            json!({}),
        );
        let kept = s.unit(P1, 3).expect("no wide Unit in lane 3").id;
        let covered = [
            s.unit(P1, 1).expect("no plain in lane 1").id,
            s.backrow(P1, 5).expect("no trap in backrow 5").id,
        ];
        let giga = s.card(GIGA_UNIT).id.clone();
        assert_eq!(lanes_of(&live(s.state(), &kept)), vec![3, 4, 5], "PREMISE: wide");
        let (_, events) = fuse_into_kept(s.state_mut(), &giga, &kept);
        let state = s.state();
        let grown = live(state, &kept);
        assert_eq!(where_is(state, &grown), "p1 units 1");
        assert_eq!(
            (grown.giga, grown.wide, grown.damage),
            (Some(true), Some(true), 1)
        );
        assert_eq!(filled(state, P1).len(), SIDE_ZONES);
        for id in &covered {
            assert!(bounced(&events, id));
            assert_eq!(live(state, id).zone, Zone::Hand { player: P1 });
        }
    }
}

mod r9762001_a_bigger_card_moves_and_holds_whole {
    use super::*;

    fn stolen(seed: &str, def: &str, mine: Value) -> (Scenario, CardInstance) {
        let mut s = board(
            seed,
            json!({ "field": mine }),
            json!({ "field": [field_unit(def, 1)] }),
        );
        let id = s.unit(P2, 1).expect("no Unit in lane 1").id;
        run_effect(s.state_mut(), steal(json_as(json!({ "instanceId": id }))), P1);
        let card = live(s.state(), &id);
        (s, card)
    }

    #[test]
    fn r9762001_a_whole_side_unit_changes_sides_only_onto_an_empty_one() {
        let (s, taken) = stolen("r9762001-steal", SIDE_UNIT, json!([]));
        assert_eq!(where_is(s.state(), &taken), "p1 units 1");
        assert_eq!(filled(s.state(), P1).len(), SIDE_ZONES);
        assert!(filled(s.state(), P2).is_empty());

        let (s, stayed) = stolen(
            "r9762001-steal-blocked",
            SIDE_UNIT,
            json!([backrow_card(PLAIN_TRAP, 5)]),
        );
        assert_eq!(where_is(s.state(), &stayed), "p2 units 1");
        assert_eq!(stayed.marked_destroyed, Some(true), "R4205000");
    }

    #[test]
    fn r9762001_a_stolen_wide_unit_takes_locked_zones_when_no_open_three_are_left() {
        let mut s = board(
            "r9762001-steal-locked",
            json!({ "field": [field_unit(PLAIN, 1)] }),
            json!({ "field": [field_unit(WIDE_UNIT, 1)] }),
        );
        lock_zone(s.state_mut(), slot(P1, Row::Units, 3));
        let id = s.unit(P2, 1).expect("no Unit in lane 1").id;
        run_effect(s.state_mut(), steal(json_as(json!({ "instanceId": id }))), P1);
        assert_eq!(lanes_of(&live(s.state(), &id)), vec![2, 3, 4]);
    }

    #[test]
    fn r9762001_a_rotation_sends_a_whole_side_unit_home() {
        let mut s = board(
            "r9762001-rotation",
            json!({ "field": [field_unit(SIDE_UNIT, 1)] }),
            json!({}),
        );
        let id = s.unit(P1, 1).expect("no Unit in lane 1").id;
        rotate(s.state_mut(), "right");
        assert_eq!(live(s.state(), &id).zone.z(), ZoneName::Hand);
        assert!(filled(s.state(), P1).is_empty());
    }

    #[test]
    fn r9762001_a_reborn_one_returns_at_its_size_into_the_zones_it_held() {
        for (def, giga, held) in [(REBORN_WIDE, None, 3), (REBORN_SIDE, Some(true), SIDE_ZONES)] {
            let mut s = board(
                "r9762001-reborn",
                json!({ "field": [field_unit(def, 1)] }),
                json!({}),
            );
            let id = s.unit(P1, 1).expect("no Reborn Unit in lane 1").id;
            let state = s.state_mut();
            lethal_damage(state, &id);
            let mut bench = Bench::new(&*state);
            state_check(&mut bench.sink(state));
            let state = s.state();
            let back = live(state, &id);
            assert_eq!(where_is(state, &back), "p1 units 1", "{def}");
            assert_eq!((back.giga, back.wide), (giga, Some(true)), "{def}");
            assert_eq!(back.reborn_spent, Some(true));
            assert_eq!(filled(state, P1).len(), held, "{def}");
        }
    }

    #[test]
    fn r9762001_r4693000_crater_locks_every_zone_it_fills() {
        for (def, zones) in [(WIDE_UNIT, 3), (SIDE_UNIT, SIDE_ZONES)] {
            let mut s = board("r9762001-crater", json!({ "mana": 4, "hand": [def] }), json!({}));
            let id = s.card(def).id.clone();
            live_mut(s.state_mut(), &id)
                .granted_keywords
                .push(Keyword::Crater);
            s.play(id.as_str(), json!({ "zone": 1 }));
            let locked: usize = [Row::Units, Row::Backrow]
                .into_iter()
                .map(|row| {
                    (1..=5)
                        .filter(|lane| is_locked(s.state(), slot(P1, row, *lane)))
                        .count()
                })
                .sum();
            assert_eq!(locked, zones, "{def}");
        }
    }

    #[test]
    fn r9762001_r391_a_reborn_wide_units_zones_stay_held_when_it_is_tributed() {
        for (def, frees) in [(WIDE_UNIT, vec![1, 2, 3, 4, 5]), (REBORN_WIDE, vec![4, 5])] {
            let s = board(
                "r9762001-tribute",
                json!({ "mana": 4, "hand": [TRIBUTE_PLAIN], "field": [field_unit(def, 1)] }),
                json!({}),
            );
            assert_eq!(unit_lanes(&s, &s.card(TRIBUTE_PLAIN).id), frees, "{def}");
        }
    }
}

mod r9762003_the_view_carries_the_size {
    use super::*;

    #[test]
    fn r9762003_the_owners_wide_giga_hand_card_says_so_and_the_enemys_view_does_not() {
        let s = board(
            "r9762003-hand",
            json!({ "hand": [SIDE_UNIT, WIDE_UNIT, PLAIN] }),
            json!({}),
        );
        let state = s.state();
        let hand = json!(view_for(state, P1).you.hand);
        let wide_of = |def: &str| {
            let held = hand.as_array().expect("the owner's hand is a list");
            let card = held
                .iter()
                .find(|card| card["defId"] == def)
                .expect("a hand card");
            card.get("wide").cloned()
        };
        assert_eq!(wide_of(SIDE_UNIT), Some(json!(true)));
        assert_eq!(
            wide_of(WIDE_UNIT),
            None,
            "not GIGA: it lights one anchor, as any card does"
        );
        assert_eq!(wide_of(PLAIN), None);
        let enemy = serde_json::to_string(&view_for(state, P2).opponent).expect("the view serializes");
        assert!(!enemy.contains("\"wide\""), "{enemy}");
    }

    #[test]
    fn r9762003_a_face_down_card_shows_its_size_only_while_it_fills_its_side() {
        for (def, shown) in [(SIDE_UNIT, Some(true)), (WIDE_UNIT, None)] {
            let mut s = board("r9762003-face-down", json!({ "hand": [def] }), json!({}));
            let mut card = s.card(def).clone();
            let turn = s.state().turn;
            s.state_mut().players[P1].hand.clear();
            card.set_as = Some(SetAs {
                reveal: RevealAt::Cloaked,
                set_turn: turn,
                echo: None,
                revealing: None,
            });
            let at = slot(P1, Row::Backrow, 1);
            let landed = place_on_field(s.state_mut(), &mut card, at, PlaceOnFieldOptions::default());
            assert!(landed, "{def}");
            let view = view_for(s.state(), P2);
            match &view.opponent.backrow[0] {
                Some(BackrowView::FaceDown(face)) => {
                    assert_eq!((face.giga, face.wide), (shown, shown), "{def}")
                }
                other => panic!("no face-down {def} at the anchor: {other:?}"),
            }
        }
    }
}

mod r10308000_wide_is_a_keyword {
    use super::*;

    /// Grants a field or hand card Wide, as an effect gives any keyword.
    fn give_wide(s: &mut Scenario, id: &str) {
        run_effect(
            s.state_mut(),
            grant_keyword(json_as(
                json!({ "target": { "of": "instance", "instanceId": id }, "keyword": { "kind": "Wide" } }),
            )),
            P1,
        );
    }

    fn has_wide(s: &Scenario, id: &str) -> bool {
        s.stats(id).keywords.contains(&Keyword::Wide)
    }

    fn switches(s: &Scenario) -> Vec<String> {
        legal_actions(s.state(), P1)
            .into_iter()
            .filter_map(|action| match action {
                ActionBody::SwitchPosition { instance_id, .. } => Some(instance_id),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn r10308000_a_unit_whose_only_text_is_wide_fills_three_unit_zones_and_its_side_once_giga() {
        for (def, lanes, zones) in [
            (WIDE_UNIT, vec![1, 2, 3], 3),
            (SIDE_UNIT, vec![1, 2, 3, 4, 5], SIDE_ZONES),
        ] {
            let mut s = board(
                "r10308000-play",
                json!({ "mana": 4, "hand": [def, PLAIN] }),
                json!({}),
            );
            let id = s.card(def).id.clone();
            let offered = if def == WIDE_UNIT { vec![1, 2, 3] } else { vec![1] };
            assert_eq!(unit_lanes(&s, &id), offered, "{def}");
            s.play(id.as_str(), json!({ "zone": 1 }));
            assert_eq!(lanes_of(&live(s.state(), &id)), lanes, "{def}");
            assert_eq!(filled(s.state(), P1).len(), zones, "{def}");
        }
    }

    #[test]
    fn r10308000_given_in_the_hand_it_is_the_size_the_unit_enters_at() {
        let mut s = board(
            "r10308000-hand",
            json!({ "mana": 4, "hand": [PLAIN], "field": [field_unit(PLAIN, 5)] }),
            json!({}),
        );
        let id = s.state().players[P1].hand[0].id.clone();
        if let Some(card) = find_instance_mut(s.state_mut(), &id) {
            card.granted_keywords.push(Keyword::Wide);
        }
        assert_eq!(unit_lanes(&s, &id), vec![1, 2]);
        s.play(id.as_str(), json!({ "zone": 2 }));
        assert_eq!(lanes_of(&live(s.state(), &id)), vec![2, 3, 4]);
    }

    #[test]
    fn r10308000_given_or_lost_on_the_field_it_changes_no_size() {
        let mut s = board(
            "r10308000-field",
            json!({ "field": [field_unit(WIDE_UNIT, 1), field_unit(PLAIN, 5)] }),
            json!({}),
        );
        let wide = s.unit(P1, 1).expect("no wide Unit in lane 1").id;
        let plain = s.unit(P1, 5).expect("no plain in lane 5").id;
        run_effect(s.state_mut(), vanilla(json_as(json!({ "instanceId": wide }))), P1);
        assert!(!has_wide(&s, &wide));
        assert_eq!(
            lanes_of(&live(s.state(), &wide)),
            vec![1, 2, 3],
            "Vanilla keeps the size"
        );
        give_wide(&mut s, &plain);
        assert!(has_wide(&s, &plain));
        assert_eq!(lanes_of(&live(s.state(), &plain)), vec![5]);
        // R10308001: the Defense Position follows the keyword, not the size.
        assert_eq!(switches(&s), vec![wide]);
    }

    #[test]
    fn r10308001_a_unit_with_wide_is_never_in_defense_position_and_lists_wide_alone() {
        let mut s = board(
            "r10308001-defense",
            json!({ "field": [field_unit(WIDE_UNIT, 1)] }),
            json!({}),
        );
        let id = s.unit(P1, 1).expect("no wide Unit in lane 1").id;
        assert_eq!(
            s.stats(id.as_str()).keywords,
            vec![Keyword::Wide],
            "no Can't Defend is added"
        );
        assert!(switches(&s).is_empty(), "no switch to Defense is offered");
        s.expect_refused_with(|s| s.switch_position(id.as_str()), "Defense Position");
        if let Some(card) = find_instance_mut(s.state_mut(), &id) {
            card.position = Some(Position::Def);
        }
        s.end_turn();
        assert_eq!(
            s.card(id.as_str()).position,
            Some(Position::Atk),
            "the check switches it back"
        );
    }

    #[test]
    fn r10308002_no_nerf_or_buff_takes_wide_off() {
        for direction in [TuneDirection::Degrade, TuneDirection::Upgrade] {
            for n in 0..60 {
                let mut s = board(
                    &format!("r10308002-{n}"),
                    json!({ "hand": [WIDE_UNIT], "field": [field_unit(WIDE_UNIT, 1)] }),
                    json!({}),
                );
                let field = s.unit(P1, 1).expect("no wide Unit in lane 1").id;
                let hand = s.state().players[P1].hand[0].id.clone();
                for id in [&field, &hand] {
                    tune(&mut s, id, direction);
                    assert!(
                        card_keywords(s.state(), s.card(id.as_str())).contains(&Keyword::Wide),
                        "{direction:?} {n}"
                    );
                }
            }
        }
    }
}
