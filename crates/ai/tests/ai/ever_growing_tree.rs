//! R7405000: Meditative #75 Ever Growing Tree's Activate, priced with the Field Spell text it fuses in.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, act, ai_options, card_by_id, decision_prices_at, register_cards};

const TREE: &str = "meditative-075";
const LIBRARY: &[&str] = &[
    "stand-in (3) 3/3",
    "stand-in (3) 3/3",
    "stand-in (3) 3/3",
    "stand-in (3) 3/3",
];

fn board(hand: &[&str], backrow: &[&str], mana: i32) -> GameState {
    register_cards();
    scenario(json!({
        "seed": "ai-ever-growing-tree",
        "active": "p1",
        "turn": 9,
        "p1": { "hand": hand, "backrow": backrow, "mana": mana, "library": LIBRARY },
        "p2": { "hand": ["stand-in (1) 1/1"], "library": LIBRARY },
    }))
    .state()
    .clone()
}

fn tree_price(prices: &Prices) -> Option<f64> {
    prices
        .activations
        .iter()
        .find(|entry| entry.def_id == TREE)
        .map(|entry| entry.price)
}

fn tree_of(state: &GameState) -> CardInstance {
    let mut cards = state.players[AI]
        .hand
        .iter()
        .chain(state.players[AI].backrow.iter().flatten());
    cards.find(|card| card.def_id == TREE).expect("the Tree").clone()
}

#[test]
fn r7405000_ever_growing_tree_is_priced_with_the_text_it_fuses_in() {
    let field = board(&["stand-in (1) 1/1"], &[TREE], 4);
    let hand = board(&[TREE, "stand-in (4) 3/3"], &[], 4);
    for state in [field, hand] {
        let price = tree_price(&decision_prices_at(&state, AI)).expect("priced");
        assert!(price > 0.0, "{price}");
    }
}

#[test]
fn r7405000_a_fused_tree_keeps_reading_its_own_price() {
    let state = board(&["stand-in (1) 1/1"], &[TREE], 4);
    let prices = decision_prices_at(&state, AI);
    let tree = tree_of(&state).id;
    let grow = legal_actions(&state, AI)
        .into_iter()
        .find(|action| matches!(action, ActionBody::Activate { instance_id, .. } if *instance_id == tree))
        .expect("the Tree's Activate");
    let asked = act(&state, AI, &grow);
    let answer = legal_actions(&asked, AI)
        .into_iter()
        .find(|action| matches!(action, ActionBody::Answer { .. }))
        .expect("a Field Spell to fuse");
    let fused = act(&asked, AI, &answer);
    assert_ne!(card_by_id(&fused, &tree).expect("the Tree").def_id, TREE);
    let read = |prices: &Prices| evaluate_priced(&fused, AI, NextSwing::Enemy, &AI_EVAL, prices);
    assert!(read(&prices) > read(Prices::NONE));
}

#[test]
fn r7405000_the_ai_plays_ever_growing_tree_over_a_vanilla_3_3() {
    let state = board(&[TREE, "stand-in (4) 3/3"], &[], 4);
    let tree = tree_of(&state).id;
    for k in ["ai-tree-k1", "ai-tree-k2", "ai-tree-k3"] {
        let decision = decide(&state, AI, &mut ai_options(k, AI_BUDGET)).expect("a decision");
        assert!(
            matches!(&decision.action, ActionBody::Play { instance_id, .. } if *instance_id == tree),
            "{k}: {:?}",
            decision.action
        );
    }
}
