//! #5347 (R5347012): "AI always sells all the spice from abandoned spice tower". While the AI can play a
//! Created card that pays Credits as a Resource does (Stinkyscape #89 Spice, the five #173 Abandoned Spice
//! Tower's Death adds among them), those plays are its only candidates, so it sells every one it can pay for
//! before anything else. A Spice dealt in its deck is weighed as any card.
//!
//! #7234 (R7234000): the lethal solver looks past that filter, so a win this turn that a sale's crystal pays
//! for comes before the sale; with no lethal the sales still come first.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, register_cards, scenario};

const SPICE: &str = "stinkyscape-089";
const TOWER: &str = "stinkyscape-173";
const VANILLA: &str = "core-008";
const TIMMY: &str = "core-011";
const TRUE_STRIKE: &str = "core-044";

fn library() -> Value {
    json!([
        VANILLA, VANILLA, VANILLA, VANILLA, VANILLA, VANILLA, VANILLA, VANILLA
    ])
}

fn scene(seed: &str, mana: i32, hand: Value, created: usize) -> GameState {
    register_cards();
    let mut state = scenario(json!({
        "seed": seed,
        "p1": { "mana": mana, "hand": hand, "library": library() },
        "p2": { "hand": [VANILLA], "library": library() },
    }))
    .state()
    .clone();
    for card in state.players[AI]
        .hand
        .iter_mut()
        .filter(|card| card.def_id == SPICE)
        .take(created)
    {
        card.created = Some(true);
    }
    state
}

fn played_def(state: &GameState, action: &ActionBody) -> Option<String> {
    let ActionBody::Play { instance_id, .. } = action else {
        return None;
    };
    state.players[AI]
        .hand
        .iter()
        .find(|card| card.id == *instance_id)
        .map(|card| card.def_id.clone())
}

#[test]
fn r5347012_while_it_can_sell_a_created_spice_that_is_its_only_candidate() {
    let state = scene("ai-spice-owed", 5, json!([SPICE, SPICE, VANILLA]), 2);
    let candidates = candidate_actions(&state, AI, Prices::NONE);
    assert!(!candidates.is_empty());
    for action in &candidates {
        assert_eq!(played_def(&state, action).as_deref(), Some(SPICE), "{action:?}");
    }
}

#[test]
fn r5347012_its_turn_sells_every_created_spice_it_can_pay_for() {
    let state = scene("ai-spice-turn", 3, json!([SPICE, SPICE, SPICE, VANILLA]), 3);
    let spices: Vec<String> = state.players[AI]
        .hand
        .iter()
        .filter(|card| card.def_id == SPICE)
        .map(|card| card.id.clone())
        .collect();
    let turn = play_ai_turn(&state, AI, &mut AiOptions::new(create_rng("ai-spice-turn", 0)));
    let sold: Vec<String> = turn
        .decisions
        .iter()
        .filter_map(|decision| match &decision.action {
            ActionBody::Play { instance_id, .. } if spices.contains(instance_id) => Some(instance_id.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(sold.len(), 3, "every Spice, one (1) each: {:?}", turn.decisions);
}

#[test]
fn r5347012_a_dealt_spice_is_weighed_as_any_card() {
    let state = scene("ai-spice-dealt", 5, json!([SPICE, VANILLA]), 0);
    let candidates = candidate_actions(&state, AI, Prices::NONE);
    assert!(
        candidates
            .iter()
            .any(|action| played_def(&state, action).as_deref() == Some(VANILLA)),
        "the Vanilla stays a candidate beside a dealt Spice"
    );
}

#[test]
fn r5347012_the_towers_spices_are_created_and_owed() {
    register_cards();
    let mut s = scenario(json!({
        "seed": "ai-spice-tower",
        "p1": { "mana": 10, "hand": [VANILLA], "field": [TOWER], "library": library() },
        "p2": { "hand": [VANILLA], "library": library() },
    }));
    let tower = s.unit_at(AI, 1).id;
    s.activate(tower.as_str(), json!({ "ability": "mine" }));
    let state = s.state().clone();
    let spices: Vec<&CardInstance> = state.players[AI]
        .hand
        .iter()
        .filter(|card| card.def_id == SPICE)
        .collect();
    assert!(!spices.is_empty(), "its Death added Spice");
    assert!(
        spices.iter().all(|card| card.created == Some(true)),
        "made by an effect: Created"
    );
    for action in candidate_actions(&state, AI, Prices::NONE) {
        assert_eq!(played_def(&state, &action).as_deref(), Some(SPICE), "{action:?}");
    }
}

/// R7234000: the AI on `mana` with `hand` (every Spice in it Created) and `field`, the enemy hero on
/// `health` with an empty field and backrow.
fn owed_board(seed: &str, mana: i32, hand: Value, field: Value, health: i32) -> GameState {
    register_cards();
    let mut state = scenario(json!({
        "seed": seed,
        "p1": { "mana": mana, "hand": hand, "field": field, "library": library() },
        "p2": { "hand": [VANILLA], "library": library(), "health": health },
    }))
    .state()
    .clone();
    for card in state.players[AI]
        .hand
        .iter_mut()
        .filter(|card| card.def_id == SPICE)
    {
        card.created = Some(true);
    }
    state
}

fn strike_board(seed: &str, health: i32) -> GameState {
    owed_board(seed, 1, json!([SPICE, TRUE_STRIKE]), json!([]), health)
}

fn instance_of(state: &GameState, def_id: &str) -> String {
    state.players[AI]
        .hand
        .iter()
        .find(|card| card.def_id == def_id)
        .map(|card| card.id.clone())
        .unwrap_or_default()
}

fn decide_at(state: &GameState, seed: &str) -> Decision {
    decide(state, AI, &mut AiOptions::new(create_rng(seed, 0))).expect("the AI acts")
}

/// R7234000: one crystal, a Created Spice and True Strike's 4 at an enemy on 4: the Strike, as Lethal,
/// not the Spice as Forced
#[test]
fn r7234000_a_lethal_its_spices_crystal_pays_for_comes_before_the_sale() {
    let state = strike_board("ai-spice-lethal", 4);
    assert_eq!(
        candidate_actions(&state, AI, Prices::NONE).len(),
        1,
        "the beam's list is still the sale alone (R5347012)"
    );
    let strike = instance_of(&state, TRUE_STRIKE);
    let decision = decide_at(&state, "ai-spice-lethal");
    assert_eq!(decision.reason, DecisionReason::Lethal, "{decision:?}");
    assert!(
        matches!(
            &decision.action,
            ActionBody::Play { instance_id, targets: Some(targets), .. }
                if *instance_id == strike && targets.as_slice() == [Selection::Hero { player: PlayerId::P2 }]
        ),
        "True Strike at the enemy hero: {:?}",
        decision.action
    );
}

/// R7234000: five owed Spices take every step of the solver's depth when it must sell first; the two
/// ready attacks for 7 at an enemy on 7 are found beside them
#[test]
fn r7234000_a_board_lethal_is_found_while_five_spices_are_owed() {
    let state = owed_board(
        "ai-spice-board-lethal",
        5,
        json!([SPICE, SPICE, SPICE, SPICE, SPICE]),
        json!([TIMMY, VANILLA]),
        7,
    );
    for action in candidate_actions(&state, AI, Prices::NONE) {
        assert_eq!(
            played_def(&state, &action).as_deref(),
            Some(SPICE),
            "the beam sells first: {action:?}"
        );
    }
    let counter = create_node_counter(AI_BUDGET.lethal_nodes, None);
    let line = find_lethal(
        std::slice::from_ref(&state),
        AI,
        &counter,
        AI_BUDGET.lethal_nodes,
        Prices::NONE,
    );
    assert!(line.is_some(), "the swings win beside the owed Spices");
}

/// R7234000: the same single owed Spice with no lethal is still sold at once, as Forced, with no beam
#[test]
fn r7234000_a_single_owed_spice_with_no_lethal_is_still_sold_forced() {
    let state = strike_board("ai-spice-no-lethal", 30);
    let spice = instance_of(&state, SPICE);
    let decision = decide_at(&state, "ai-spice-no-lethal");
    assert_eq!(decision.reason, DecisionReason::Forced, "{decision:?}");
    assert!(
        matches!(&decision.action, ActionBody::Play { instance_id, .. } if *instance_id == spice),
        "the Spice: {:?}",
        decision.action
    );
}
