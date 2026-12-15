//! R7404000: a Field Spell of the AI's own answering a play priced by one staged first play
//! (`evaluate::play_trigger_prices`).

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, budget_counter, close, decision_prices_at, register_cards};

const DOUBLE_HEADER: &str = "meditative-011";
const VANILLA: &str = "core-008";
const LIBRARY: &[&str] = &[VANILLA, VANILLA, VANILLA, VANILLA];

fn board(seed: &str, mut p1: Value, mut p2: Value) -> GameState {
    register_cards();
    p1["library"] = json!(LIBRARY);
    p2["library"] = json!(LIBRARY);
    scenario(json!({ "seed": seed, "turn": 9, "p1": p1, "p2": p2 }))
        .state()
        .clone()
}

fn priced(state: &GameState) -> (Vec<TriggerPrice>, usize) {
    let counter = budget_counter();
    let prices = play_trigger_prices(state, AI, &counter);
    (prices, counter.used())
}

fn price_of(prices: &[TriggerPrice], def_id: &str) -> Option<f64> {
    prices
        .iter()
        .find(|entry| entry.def_id == def_id && entry.controller == AI)
        .map(|entry| entry.price)
}

fn scored(state: &GameState, prices: &Prices) -> f64 {
    evaluate_priced(state, AI, NextSwing::Enemy, &AI_EVAL, prices)
}

#[test]
fn r7404000_double_header_counts_the_copy_of_the_first_play() {
    let state = board(
        "ai-play-trigger-set",
        json!({ "backrow": [DOUBLE_HEADER], "hand": [VANILLA] }),
        json!({}),
    );
    let (prices, used) = priced(&state);
    let price = price_of(&prices, DOUBLE_HEADER).unwrap_or_else(|| panic!("priced: {prices:?}"));
    assert!(price > 0.0, "the copy of the turn's first play counts: {price}");
    assert!((2..=AI_PLAY_TRIGGER_PROBE_NODES).contains(&used), "{used} nodes");
    // Outside a decision a Field Spell's text counts one firing (R7319000).
    let worth = scored(
        &state,
        &Prices {
            play_triggers: prices,
            ..Prices::default()
        },
    );
    close(worth - scored(&state, Prices::NONE), AI_EVAL.trigger * price);
}

#[test]
fn r7404000_double_header_in_hand_is_priced_as_it_would_be_set() {
    let state = board(
        "ai-play-trigger-hand",
        json!({ "hand": [DOUBLE_HEADER, VANILLA], "mana": 4 }),
        json!({}),
    );
    let (prices, used) = priced(&state);
    assert!(
        price_of(&prices, DOUBLE_HEADER).is_some_and(|price| price > 0.0),
        "{prices:?}"
    );
    assert!(
        (3..=AI_PLAY_TRIGGER_PROBE_NODES).contains(&used),
        "a set and two casts: {used}"
    );
    let short = board(
        "ai-play-trigger-hand-short",
        json!({ "hand": [DOUBLE_HEADER, VANILLA], "mana": 3 }),
        json!({}),
    );
    assert_eq!(
        priced(&short),
        (Vec::new(), 0),
        "one it cannot play now is not probed"
    );
}

#[test]
fn r7404000_the_opponents_double_header_is_never_probed() {
    let state = board(
        "ai-play-trigger-enemy",
        json!({ "hand": [VANILLA] }),
        json!({ "backrow": [DOUBLE_HEADER] }),
    );
    assert_eq!(priced(&state), (Vec::new(), 0));
}

#[test]
fn r7404000_a_decision_passes_it_beside_the_trigger_prices() {
    let state = board(
        "ai-play-trigger-decision",
        json!({ "backrow": [DOUBLE_HEADER], "hand": [VANILLA] }),
        json!({}),
    );
    let prices = decision_prices_at(&state, AI);
    assert!(
        price_of(&prices.play_triggers, DOUBLE_HEADER).is_some_and(|price| price > 0.0),
        "{:?}",
        prices.play_triggers
    );
}
