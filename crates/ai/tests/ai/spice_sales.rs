//! Issue #5347 (R5347012): "AI always sells all the spice from abandoned spice tower". While the AI can play a
//! Created card that pays Credits as a Resource does (Stinkyscape #89 Spice, the five Stinkyscape #173
//! Abandoned Spice Tower's Death adds among them), those plays are its only candidates, so it sells every one
//! it can pay for before anything else. A Spice dealt in its deck is weighed as any card.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, register_cards, scenario};

const SPICE: &str = "stinkyscape-089";
const TOWER: &str = "stinkyscape-173";
/// Core #8 Mr. Vanilla: a (1) 4/4 with no text.
const VANILLA: &str = "core-008";

fn library() -> Value {
    json!([
        VANILLA, VANILLA, VANILLA, VANILLA, VANILLA, VANILLA, VANILLA, VANILLA
    ])
}

/// The AI on its turn with `mana` and `hand` over Mr. Vanillas; each Spice in `created` of them is made Created.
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
