//! `skirmish`, Battlegrounds' automatic combat, where it changes a rule the engine's own reads share: whom an
//! attacker may name (R9249022). The combat as a whole is `crates/run/src/battlegrounds/combat_tests.rs`.
//! `fixtures/keywords_783.rs` stands in for the catalog.

use jackioh_engine::combat::why_cannot_attack;
use jackioh_engine::skirmish::{Skirmish, attack, unit_targets};
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use super::fixtures::harness::{live, new_game, put_at, unit_slot};
use super::fixtures::keywords_783::{flyer, flying_taunter, grunt, ranged, register_keywords_783};

/// p1's main, turn 4: an ordinary game until `state.skirmish` is set.
fn board(seed: &str) -> GameState {
    let mut state = new_game(seed, None);
    register_keywords_783();
    state.turn = 4;
    state.active = P1;
    state.phase = Phase::Main;
    state
}

fn refusal(state: &GameState, attacker: &str, target: &str) -> String {
    let target = AttackTarget::Unit {
        instance: live(state, target),
    };
    why_cannot_attack(state, &live(state, attacker), &target)
        .err()
        .map(|error| error.message)
        .unwrap_or_default()
}

#[test]
fn r9249022_flying_is_attacked_last_in_a_skirmish_and_as_ever_in_a_game() {
    let mut state = board("r9249022-flying");
    let walker = put_at(&mut state, &grunt().id, unit_slot(P1, 1));
    let bird = put_at(&mut state, &flyer().id, unit_slot(P2, 1));
    assert!(unit_targets(&state, &walker.id).is_empty());
    assert!(refusal(&state, &walker.id, &bird.id).contains("Flying or Ranged"));

    // Alone it is in reach, and the attack a target list offers is one the declaration takes.
    state.skirmish = Some(Skirmish::default());
    assert_eq!(unit_targets(&state, &walker.id), [bird.id.clone()]);
    assert_eq!(refusal(&state, &walker.id, &bird.id), "");

    // Beside a ground Unit it is not, except to a Ranged attacker, which reached it all along.
    let friend = put_at(&mut state, &grunt().id, unit_slot(P2, 2));
    let archer = put_at(&mut state, &ranged().id, unit_slot(P1, 2));
    assert_eq!(unit_targets(&state, &walker.id), [friend.id.clone()]);
    assert!(refusal(&state, &walker.id, &bird.id).contains("Flying or Ranged"));
    assert!(attack(&mut state, &walker.id, &bird.id).is_err());
    assert_eq!(unit_targets(&state, &archer.id), [bird.id.clone(), friend.id]);
}

#[test]
fn r9249022_a_taunt_out_of_reach_binds_only_once_nothing_is_in_reach() {
    let mut state = board("r9249022-taunt");
    state.skirmish = Some(Skirmish::default());
    let walker = put_at(&mut state, &grunt().id, unit_slot(P1, 1));
    put_at(&mut state, &flyer().id, unit_slot(P2, 1));
    let wall = put_at(&mut state, &flying_taunter().id, unit_slot(P2, 3));
    assert_eq!(unit_targets(&state, &walker.id), [wall.id]);
    let ground = put_at(&mut state, &grunt().id, unit_slot(P2, 5));
    assert_eq!(unit_targets(&state, &walker.id), [ground.id]);
}

#[test]
fn r9249022_an_attacker_barred_for_its_own_reasons_stays_barred() {
    let mut state = board("r9249022-own");
    state.skirmish = Some(Skirmish::default());
    let walker = put_at(&mut state, &grunt().id, unit_slot(P1, 1));
    let bird = put_at(&mut state, &flyer().id, unit_slot(P2, 1));
    let card = find_instance_mut(&mut state, &walker.id).expect("the walker");
    card.frozen = Some(9);
    assert!(unit_targets(&state, &walker.id).is_empty());
    assert!(refusal(&state, &walker.id, &bird.id).contains("Frozen"));
}
