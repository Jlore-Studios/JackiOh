//! Bind (SPEC §6.3, R9686000, R9686001): a hand card its player can't play for some of their turns.

use jackioh_engine::bind::{BOUND_REASON, bound_turns};
use jackioh_engine::effects::discard;
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::combat::plain;
use crate::rules::fixtures::harness::{
    act, act_result, in_hand, live, live_mut, own_hand, past_the_mulligans, run_as_p1,
};

const TURNS: i32 = 2;

/// Player one's main phase with a Bound (0) Unit in hand.
fn bound_board(seed: &str, binds: &[i32]) -> (GameState, String) {
    let mut state = past_the_mulligans(seed);
    let id = in_hand(&mut state, &plain.id, P1, 1)[0].id.clone();
    let card = live_mut(&mut state, id.as_str());
    card.cost_override = Some(0);
    card.enchantments = Some(
        binds
            .iter()
            .map(|turns| Enchantment::Bind { turns: *turns })
            .collect(),
    );
    (state, id)
}

fn end_turn(state: &GameState, player: &str) -> GameState {
    act(state, json!({ "type": "endTurn", "playerId": player }))
}

fn refusal(state: &GameState, id: &str) -> Option<String> {
    act_result(
        state,
        json!({ "type": "play", "instanceId": id, "zone": { "row": "units", "lane": 1 }, "playerId": "p1" }),
    )
    .error
    .map(|error| error.to_string())
}

#[test]
fn r9686000_a_bound_card_is_offered_in_no_play_and_refused_as_bound() {
    let (mut state, id) = bound_board("r9686000-refused", &[TURNS]);
    assert_eq!(plays_in(&state, P1, &id), vec![]);
    let refused = refusal(&state, &id).expect("a Bound card's play is refused");
    assert!(refused.contains(BOUND_REASON), "{refused}");

    live_mut(&mut state, id.as_str()).enchantments = None;
    assert!(!plays_in(&state, P1, &id).is_empty(), "free, it is offered");
    assert_eq!(refusal(&state, &id), None);
}

#[test]
fn r9686000_the_holders_view_carries_the_bind_and_its_turns_and_the_opponents_nothing() {
    let (state, id) = bound_board("r9686000-view", &[TURNS]);
    let mine = own_hand(&view_for(&state, P1));
    let card = mine
        .iter()
        .find(|card| card.instance_id == id)
        .expect("its own card in hand");
    assert_eq!(card.enchantments, Some(vec![Enchantment::Bind { turns: TURNS }]));
    let theirs = serde_json::to_string(&view_for(&state, P2)).expect("a view serializes");
    assert!(!theirs.contains(r#""kind":"bind""#), "{theirs}");
}

#[test]
fn r9686000_two_binds_last_as_long_as_the_longer() {
    let (state, id) = bound_board("r9686000-two", &[1, TURNS]);
    assert_eq!(bound_turns(&live(&state, id.as_str())), Some(TURNS));
    let next = end_turn(&state, "p1");
    assert_eq!(bound_turns(&live(&next, id.as_str())), Some(TURNS - 1));
}

#[test]
fn r9686001_bind_2_holds_this_turn_and_the_next_and_frees_the_card_on_the_one_after() {
    let (state, id) = bound_board("r9686001-turns", &[TURNS]);
    let theirs = end_turn(&state, "p1");
    assert_eq!(bound_turns(&live(&theirs, id.as_str())), Some(1));
    let mine = end_turn(&theirs, "p2");
    assert_eq!(
        bound_turns(&live(&mine, id.as_str())),
        Some(1),
        "the opponent's turn counts nothing"
    );
    assert_eq!(plays_in(&mine, P1, &id), vec![]);
    let theirs = end_turn(&mine, "p1");
    assert_eq!(live(&theirs, id.as_str()).enchantments, None);
    let mine = end_turn(&theirs, "p2");
    assert!(!plays_in(&mine, P1, &id).is_empty());
    assert_eq!(refusal(&mine, &id), None);
}

#[test]
fn r9686001_a_card_that_leaves_the_hand_is_no_longer_bound() {
    let (mut state, id) = bound_board("r9686001-leaves", &[TURNS]);
    run_as_p1(
        &mut state,
        discard(json_as(
            json!({ "target": { "of": "instance", "instanceId": id } }),
        )),
    );
    let gone = live(&state, id.as_str());
    assert_eq!(gone.zone.z(), ZoneName::Graveyard);
    assert_eq!(gone.enchantments, None);
}
