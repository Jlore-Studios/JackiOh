//! R10440000: a watched `reduce` plays the game `reduce` plays, and its steps end with its action. Shipped cards
//! prove the steps themselves (`crates/cards/tests/cross/trail.rs`).

use jackioh_engine::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;
use jackioh_engine::{hash_state, reduce, reduce_watched, view_for};

use crate::rules::fixtures::harness::setup_catalog;

const UNIT: &str = "fx-1";

fn game() -> Scenario {
    setup_catalog();
    scenario(json!({
        "seed": "trail",
        "p1": { "hand": [UNIT], "field": [UNIT], "library": [UNIT, UNIT, UNIT] },
        "p2": { "hand": [UNIT], "field": [UNIT], "library": [UNIT, UNIT, UNIT] },
    }))
}

fn end_turn(player: PlayerId, nonce: &str) -> Action {
    Action::new(ActionBody::EndTurn, player, nonce.to_string())
}

#[test]
fn r10440000_a_watched_reduce_plays_the_same_game() {
    let state = game().state().clone();
    let action = end_turn(P1, "end");
    let (plain, watched) = (
        reduce(&state, &action),
        reduce_watched(&state, &action, &[P1, P2]),
    );
    assert_eq!(plain, watched);
    assert_eq!(
        json!(plain.state),
        json!(watched.state),
        "no trail in a state's JSON"
    );
    assert_eq!(hash_state(&plain.state), hash_state(&watched.state));
    for viewer in [P1, P2] {
        let (without, with) = (view_for(&plain.state, viewer), view_for(&watched.state, viewer));
        assert_eq!(without.trail, vec![]);
        assert!(!with.trail.is_empty(), "the turn's stages step");
        assert!(json!(without).get("trail").is_none(), "absent, never empty (D14)");
        assert_eq!(
            PlayerView {
                trail: vec![],
                ..with
            },
            without
        );
    }
}

#[test]
fn r10440000_only_a_watched_seat_has_steps() {
    let watched = reduce_watched(game().state(), &end_turn(P1, "end"), &[P2]);
    assert_eq!(view_for(&watched.state, P1).trail, vec![]);
    assert!(!view_for(&watched.state, P2).trail.is_empty());
}

#[test]
fn r10440000_the_next_action_carries_no_old_trail() {
    let first = reduce_watched(game().state(), &end_turn(P1, "one"), &[P1, P2]).state;
    let second = reduce(&first, &end_turn(P2, "two")).state;
    assert_eq!(view_for(&second, P1).trail, vec![]);
    // A repeated nonce answers with the first result, its steps included; a refusal with the state it was given.
    let again = reduce(&first, &end_turn(P1, "one")).state;
    assert_eq!(view_for(&again, P1), view_for(&first, P1));
}
