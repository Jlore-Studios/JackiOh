//! A Unit standing in three unit zones (R5865215) and a Unit made a Field Spell with Animated on your turn
//! (R5865216) on `vg-board-` fixtures.

use jackioh_engine::animated::{face_type_of, is_animated};
use jackioh_engine::effects::{SwapArgs, swap};
use jackioh_engine::faces::card_type_of;
use jackioh_engine::giga::{is_wide, lanes_of, occupant_at};
use jackioh_engine::items::become_animated_field_spell;
use jackioh_engine::play_choices::{equip_host_at, legal_zones_for};
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;
use jackioh_engine::zones::{is_open, place_on_field, remove_from_field, reserve_zone};

use crate::rules::fixtures::harness::{both, live, run_effect, setup_catalog, slot};

/// A 2/2 that stands wide.
const WIDE: &str = "vg-board-wide";
/// A plain 1/1.
const PAWN: &str = "vg-board-pawn";
/// A 1/1 with Stack.
const STACKER: &str = "vg-board-stacker";
/// A 1/1 with Stack and Tribute 1.
const PAYER: &str = "vg-board-payer";
/// A 1/1 Equip that leaves its host a Field Spell with Animated on your turn.
const BLADE: &str = "vg-board-blade";

fn unit(index: u32, id: &str, attack: i32, health: i32) -> CardDef {
    let keywords = match id {
        BLADE => json!([{ "kind": "Equip" }]),
        STACKER | PAYER => json!([{ "kind": "Stack" }]),
        _ => json!([]),
    };
    let face = json!({ "attack": attack, "health": health, "keywords": keywords, "text": id });
    json_as(json!({
        "id": id,
        "index": index.to_string(),
        "name": format!("{id} (board fixture)"),
        "set": "Core",
        "type": "Unit",
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": 0,
        "base": face.clone(),
        "radiant": face,
    }))
}

fn register() {
    setup_catalog();
    let mut catalog: CardDefs = registered_catalog().clone();
    for card in [
        unit(5865290, WIDE, 2, 2),
        unit(5865291, PAWN, 1, 1),
        unit(5865292, BLADE, 1, 1),
        unit(5865293, STACKER, 1, 1),
        unit(5865294, PAYER, 1, 1),
    ] {
        catalog.insert(card.id.clone(), card);
    }
    register_catalog(catalog);
    let mut scripts: IndexMap<String, CardScripts> = registered_scripts().clone();
    let wide = Script {
        static_flags: Some(json_as(json!({ "standsWide": true }))),
        ..Script::default()
    };
    scripts.insert(WIDE.into(), both(wide));
    let payer = Script {
        static_flags: Some(json_as(json!({ "tribute": 1 }))),
        ..Script::default()
    };
    scripts.insert(PAYER.into(), both(payer));
    let blade = Script {
        fused_into: Some(hook(|_ctx| {
            vec![become_animated_field_spell(json_as(json!({ "of": "self" })))]
        })),
        ..Script::default()
    };
    scripts.insert(BLADE.into(), both(blade));
    register_scripts(scripts);
}

fn board(seed: &str, p1_field: Value) -> Scenario {
    two_sided(seed, p1_field, json!([]))
}

fn two_sided(seed: &str, p1_field: Value, p2_field: Value) -> Scenario {
    register();
    let mut s = scenario(json!({
        "seed": seed,
        "active": "p1",
        "p1": { "field": p1_field, "hand": [WIDE, PAWN, BLADE, STACKER], "library": [PAWN, PAWN, PAWN, PAWN] },
        "p2": { "field": p2_field, "hand": [], "library": [PAWN, PAWN, PAWN, PAWN] },
    }));
    for player in [P1, P2] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

fn held(s: &Scenario, def: &str) -> CardInstance {
    s.hand(P1)
        .into_iter()
        .find(|card| card.def_id == def)
        .expect("in hand")
}

fn lanes_offered(s: &Scenario, def: &str) -> Vec<i32> {
    legal_zones_for(s.state(), P1, &held(s, def), &[])
        .into_iter()
        .map(|zone| zone.lane)
        .collect()
}

mod r5865215_a_wide_unit_stands_in_three_unit_zones {
    use super::*;

    #[test]
    fn r5865215_it_needs_three_open_in_a_row() {
        let pawn = json!([{ "def": PAWN, "position": "ATK", "lane": 4 }]);
        let s = board("r5865215-room", pawn);
        assert_eq!(lanes_offered(&s, WIDE), vec![1]);
        let crowded = json!([{ "def": PAWN, "position": "ATK", "lane": 3 }]);
        let s = board("r5865215-none", crowded);
        assert!(lanes_offered(&s, WIDE).is_empty());
    }

    #[test]
    fn r5865215_it_fills_its_three_zones_and_meets_every_lane_read_there() {
        let mut s = board("r5865215-stands", json!([]));
        let wide = held(&s, WIDE).id;
        s.play(wide.as_str(), json!({ "zone": 2 }));
        let card = live(s.state(), &wide);
        assert!(is_wide(&card));
        assert_eq!(lanes_of(&card), vec![2, 3, 4]);
        for lane in [3, 4] {
            let at = slot(P1, Row::Units, lane);
            assert!(!is_open(s.state(), at));
            assert_eq!(
                occupant_at(s.state(), at).map(|found| found.id.clone()),
                Some(wide.clone())
            );
        }
        assert_eq!(lanes_offered(&s, PAWN), vec![1, 5]);
    }

    #[test]
    fn r5865215_a_card_back_from_the_field_is_no_longer_wide() {
        let mut s = board("r5865215-reset", json!([]));
        let wide = held(&s, WIDE).id;
        s.play(wide.as_str(), json!({ "zone": 1 }));
        let mut card = live(s.state(), &wide);
        jackioh_engine::zones::reset_instance(&mut card);
        assert!(!is_wide(&card));
    }
}

/// #9699: a card atop a wide Unit hid its span, and the zones beside it took a Unit it woke up over.
mod r9699000_nothing_stacks_onto_a_wide_unit {
    use super::*;

    /// The wide Unit played into lane 1 beside a PAWN in lane 4, and its id.
    fn wide_in_lane_one(seed: &str) -> (Scenario, String) {
        let mut s = board(seed, json!([{ "def": PAWN, "position": "ATK", "lane": 4 }]));
        let wide = held(&s, WIDE).id;
        s.play(wide.as_str(), json!({ "zone": 1 }));
        (s, wide)
    }

    #[test]
    fn r9699000_a_stack_card_takes_no_zone_a_wide_unit_fills() {
        let (mut s, wide) = wide_in_lane_one("vg-board-stack");
        assert_eq!(
            lanes_offered(&s, STACKER),
            vec![4, 5],
            "a plain Unit's zone and the open one"
        );
        let stacker = held(&s, STACKER).id;
        for lane in [1, 2, 3] {
            s.expect_refused(|s| s.play(stacker.as_str(), json!({ "zone": lane })));
        }
        s.play(stacker.as_str(), json!({ "zone": 4 }));
        assert_eq!(s.unit(P1, 4).map(|top| top.id), Some(stacker));
        assert_eq!(s.unit(P1, 1).map(|top| top.id), Some(wide));
    }

    /// R391: its own Tribute of the wide Unit empties all three zones, so it may enter any of them.
    #[test]
    fn r9699000_a_stack_card_that_tributes_the_wide_unit_enters_any_zone_it_filled() {
        let (mut s, wide) = wide_in_lane_one("vg-board-tribute");
        let pawn = s.unit(P1, 4).expect("the PAWN in lane 4").id;
        let state = s.state_mut();
        let payer = new_instance(state, PAYER, P1, Zone::Hand { player: P1 });
        let id = payer.id.clone();
        state.players[P1].hand.push(payer);

        let paid_by = |tribute: &String| -> Vec<i32> {
            let mut lanes: Vec<i32> = s
                .plays_of(&id)
                .into_iter()
                .filter_map(|action| match action {
                    ActionBody::Play {
                        zone: Some(zone),
                        tributes: Some(tributes),
                        ..
                    } if tributes == vec![tribute.clone()] => Some(zone.lane),
                    _ => None,
                })
                .collect();
            lanes.sort();
            lanes
        };
        assert_eq!(paid_by(&wide), vec![1, 2, 3, 4, 5]);
        assert_eq!(
            paid_by(&pawn),
            vec![4, 5],
            "the wide Unit still stands in lanes 1 to 3"
        );
        for lane in [1, 2, 3] {
            s.expect_refused(|s| s.play(id.as_str(), json!({ "zone": lane, "tributes": [pawn.clone()] })));
        }

        s.play(id.as_str(), json!({ "zone": 3, "tributes": [wide.clone()] }));
        assert_eq!(s.unit(P1, 3).map(|top| top.id), Some(id));
        assert!(s.state().players[P1].graveyard.iter().any(|card| card.id == wide));
        assert!(
            is_open(s.state(), slot(P1, Row::Units, 1)),
            "lane 1 is open again"
        );
    }

    #[test]
    fn r9699000_an_equip_still_takes_a_wide_unit_as_its_host() {
        let (s, wide) = wide_in_lane_one("vg-board-equip");
        assert_eq!(
            equip_host_at(s.state(), P1, &slot(P1, Row::Units, 1), &[]),
            Some(wide)
        );
    }
}

mod r9699001_a_board_swap_and_a_wide_unit {
    use super::*;

    fn swap_boards(state: &mut GameState) {
        run_effect(
            state,
            swap(SwapArgs {
                what: Some(SwapWhat::Board),
            }),
            P1,
        );
    }

    /// The wide Unit played into lane 1, and its id.
    fn wide_alone(seed: &str) -> (Scenario, String) {
        let mut s = board(seed, json!([]));
        let wide = held(&s, WIDE).id;
        s.play(wide.as_str(), json!({ "zone": 1 }));
        (s, wide)
    }

    #[test]
    fn r9699001_it_swaps_whole() {
        let (mut s, wide) = wide_alone("vg-board-swap");
        swap_boards(s.state_mut());
        let card = live(s.state(), &wide);
        assert_eq!(card.controller, P2);
        assert!(is_wide(&card));
        assert_eq!(lanes_of(&card), vec![1, 2, 3]);
        assert_eq!(
            occupant_at(s.state(), slot(P2, Row::Units, 3)).map(|met| met.id.clone()),
            Some(wide)
        );
    }

    #[test]
    fn r9699001_it_goes_home_when_a_zone_of_its_span_over_there_takes_nothing() {
        let (mut s, wide) = wide_alone("vg-board-swap-held");
        reserve_zone(s.state_mut(), slot(P2, Row::Units, 3));
        swap_boards(s.state_mut());
        assert_eq!(live(s.state(), &wide).zone.z(), ZoneName::Hand);
        assert!(is_open(s.state(), slot(P2, Row::Units, 1)));
    }

    /// Gather game 39925738: a game begun before R9699000 may hold a wide Unit standing over another.
    #[test]
    fn r9699001_a_unit_found_inside_its_span_goes_home_instead_of_stopping_the_game() {
        let (mut s, wide) = wide_alone("vg-board-swap-over");
        let state = s.state_mut();
        let stacked = PlaceOnFieldOptions { stack: Some(true) };
        let mut lid = new_instance(state, STACKER, P1, Zone::Hand { player: P1 });
        let mut inside = new_instance(state, PAWN, P1, Zone::Hand { player: P1 });
        assert!(place_on_field(state, &mut lid, slot(P1, Row::Units, 1), stacked));
        assert!(place_on_field(
            state,
            &mut inside,
            slot(P1, Row::Units, 2),
            PlaceOnFieldOptions::default()
        ));
        remove_from_field(state, &lid, RemoveFromFieldOptions::default());
        assert!(is_wide(&live(state, &wide)), "it stands over lane 2 again");

        swap_boards(state);

        let card = live(state, &wide);
        assert_eq!((card.controller, lanes_of(&card)), (P2, vec![1, 2, 3]));
        assert_eq!(live(state, &inside.id).zone.z(), ZoneName::Hand);
    }
}

mod r5865216_a_unit_made_a_field_spell_with_animated_on_your_turn {
    use super::*;

    fn pawn_at(lane: i32) -> Value {
        json!([{ "def": PAWN, "position": "ATK", "lane": lane }])
    }

    fn make(s: &mut Scenario, id: &str) {
        let target = json_as(json!({ "of": "instance", "instanceId": id }));
        run_effect(s.state_mut(), become_animated_field_spell(target), P1);
    }

    fn row_of(s: &Scenario, id: &str) -> Option<Row> {
        match live(s.state(), id).zone {
            Zone::Field { row, .. } => Some(row),
            _ => None,
        }
    }

    #[test]
    fn r5865216_on_its_turn_it_stays_animated_and_goes_back_at_cleanup() {
        let mut s = board("r5865216-own", pawn_at(2));
        let pawn = s.unit_at(P1, 2).id;
        make(&mut s, &pawn);
        let card = live(s.state(), &pawn);
        assert_eq!(face_type_of(s.state(), &card), CardType::FieldSpell);
        assert_eq!(card_type_of(s.state(), &card), CardType::Unit);
        assert!(is_animated(s.state(), &card));
        s.end_turn();
        assert_eq!(row_of(&s, &pawn), Some(Row::Backrow));
        assert_eq!(
            card_type_of(s.state(), &live(s.state(), &pawn)),
            CardType::FieldSpell
        );
        s.end_turn();
        assert_eq!(row_of(&s, &pawn), Some(Row::Units));
    }

    #[test]
    fn r5865216_an_equip_leaves_its_host_one() {
        let mut s = board("r5865216-equip", pawn_at(1));
        let host = s.unit_at(P1, 1).id;
        let blade = held(&s, BLADE).id;
        s.play(blade.as_str(), json!({ "zone": 1, "equip": true }));
        let card = live(s.state(), &host);
        assert_eq!(face_type_of(s.state(), &card), CardType::FieldSpell);
        assert_eq!(s.stats(host.as_str()).attack, 2);
        s.end_turn();
        assert_eq!(row_of(&s, &host), Some(Row::Backrow));
    }

    #[test]
    fn r5865216_off_its_turn_it_steps_back_to_the_backrow_at_once() {
        let mut s = two_sided("r5865216-enemy", json!([]), pawn_at(3));
        let pawn = s.unit_at(P2, 3).id;
        make(&mut s, &pawn);
        assert_eq!(row_of(&s, &pawn), Some(Row::Backrow));
        assert_eq!(live(s.state(), &pawn).controller, P2);
    }

    #[test]
    fn r5865216_a_card_back_from_the_field_is_its_printed_type() {
        let mut s = board("r5865216-reset", pawn_at(1));
        let pawn = s.unit_at(P1, 1).id;
        make(&mut s, &pawn);
        let mut card = live(s.state(), &pawn);
        jackioh_engine::zones::reset_instance(&mut card);
        assert_eq!(card.became, None);
    }
}
