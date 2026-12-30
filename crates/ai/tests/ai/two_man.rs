//! #10343: a Two-Man pair (R10343020) as the AI reads it. The Unit behind attacks, threatens and is worth what it is,
//! and its front takes the strike back for it (R10343021). The cards are stand-ins.

use jackioh_ai::*;
use jackioh_engine::testkit::*;
use jackioh_engine::zones::{PlaceOnFieldOptions, place_on_field};

use super::support::{AI, HUMAN, budget_counter, register_cards};

/// Hits for 4 and falls to anything.
const GLASS: &str = "stand-in (0) 4/1";
const SHIELD: &str = "stand-in (0) 1/9 Stack, Two-Man-L";
const COVER: &str = "stand-in (0) 1/9 Stack";
const OGRE: &str = "stand-in (0) 4/4";
const PLAIN: &str = "stand-in (0) 2/2";

fn board(p1: Value, p2: Value) -> GameState {
    register_cards();
    scenario(json!({ "seed": "ai-two-man", "active": AI, "p1": p1, "p2": p2 }))
        .state()
        .clone()
}

fn in_lane_1(state: &GameState, player: PlayerId) -> String {
    active_units_of(state, player)[0].id.clone()
}

/// A new `def_id` set down on `player`'s Unit in lane 1: a `SHIELD` in front of it, a `COVER` over it.
fn land(state: &mut GameState, def_id: &str, player: PlayerId) {
    let mut card = new_instance(state, def_id, player, Zone::Hand { player });
    let slot = ZoneSlot {
        player,
        row: Row::Units,
        lane: 1,
    };
    let options = PlaceOnFieldOptions { stack: Some(true) };
    assert!(place_on_field(state, &mut card, slot, options));
}

#[test]
fn r10343021_a_trade_its_front_takes_the_strike_for_is_tried_before_the_plays() {
    let mut state = board(
        json!({ "field": [GLASS], "hand": [PLAIN], "mana": 1 }),
        json!({ "field": [OGRE] }),
    );
    let trade = ActionBody::Attack {
        attacker_id: in_lane_1(&state, AI),
        target_id: in_lane_1(&state, HUMAN),
    };
    land(&mut state, SHIELD, AI);
    let tried = candidate_actions(&state, AI, Prices::NONE);
    let place = |found: &dyn Fn(&ActionBody) -> bool| tried.iter().position(found).expect("a candidate");
    let play = place(&|action| matches!(action, ActionBody::Play { .. }));
    assert!(place(&|action| *action == trade) < play);
}

#[test]
fn r10343020_the_unit_behind_is_worth_what_it_is_and_a_covered_one_is_not() {
    let with = |def_id: &str| {
        let mut state = board(json!({ "field": [GLASS] }), json!({ "field": [OGRE] }));
        land(&mut state, def_id, AI);
        evaluate(&state, AI, NextSwing::Enemy, &AI_EVAL)
    };
    assert!(with(SHIELD) > with(COVER));
}

#[test]
fn r10343020_the_unit_behind_threatens_the_face_and_finds_the_lethal() {
    let mut state = board(
        json!({ "field": [GLASS] }),
        json!({ "field": [GLASS], "health": 5 }),
    );
    land(&mut state, SHIELD, HUMAN);
    assert_eq!(face_threat(&state, HUMAN), 5, "both of the pair may swing");
    land(&mut state, SHIELD, AI);
    assert!(ready_gap(&state, AI) <= 0.0);
    let line = find_lethal(
        &[state],
        AI,
        &budget_counter(),
        AI_BUDGET.lethal_nodes,
        Prices::NONE,
    );
    assert_eq!(line.as_ref().map(Vec::len), Some(2), "1 and 4: {line:?}");
}
