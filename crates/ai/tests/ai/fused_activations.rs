//! R7405000: an Activate that fuses a definition into its Field Spell priced with the text it fuses in
//! (`evaluate::activation_prices`), Meditative #75 Ever Growing Tree's; R7405001: the fused card keeps it.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, act, ai_options, budget_counter, card_by_id, decision_prices_at, register_cards};

const TREE: &str = "meditative-075";
const MANA_WELL: &str = "core-006";
const VANILLA: &str = "core-008";
const LIBRARY: &[&str] = &[VANILLA, VANILLA, VANILLA, VANILLA];

/// The catalog's Field Spells narrowed to the Tree and `keep` on this thread, so the Tree's Discover offers
/// `keep` alone (R387); the production catalog is back on drop.
struct Narrowed;

impl Narrowed {
    fn to(keep: &str) -> Self {
        register_cards();
        let catalog: CardDefs = registered_catalog()
            .iter()
            .filter(|(id, def)| {
                def.type_ != CardType::FieldSpell || id.as_str() == TREE || id.as_str() == keep
            })
            .map(|(id, def)| (id.clone(), def.clone()))
            .collect();
        register_catalog(catalog);
        Narrowed
    }
}

impl Drop for Narrowed {
    fn drop(&mut self) {
        clear_overrides();
    }
}

fn tree_board(seed: &str) -> GameState {
    scenario(json!({
        "seed": seed,
        "active": "p1",
        "turn": 5,
        "p1": { "backrow": [TREE], "library": LIBRARY },
        "p2": { "hand": [VANILLA], "library": LIBRARY },
    }))
    .state()
    .clone()
}

fn tree_price(prices: &[ActivationPrice]) -> Option<f64> {
    prices
        .iter()
        .find(|entry| entry.def_id == TREE && entry.controller == AI)
        .map(|entry| entry.price)
}

#[test]
fn r7405000_the_tree_counts_the_turn_hook_it_fuses_in() {
    let _narrowed = Narrowed::to(MANA_WELL);
    let state = tree_board("ai-tree-mana-well");
    let counter = budget_counter();
    let prices = activation_prices(&state, AI, &counter);
    // Mana Well's start of turn, fused in, is one firing more each turn.
    assert!(
        tree_price(&prices).is_some_and(|price| price > 0.0),
        "the Tree's grow is priced by the Field Spell it fuses in: {prices:?}"
    );
}

#[test]
fn r7405000_a_decision_passes_the_trees_price() {
    let _narrowed = Narrowed::to(MANA_WELL);
    let state = tree_board("ai-tree-decision");
    let prices = decision_prices_at(&state, AI);
    assert!(
        tree_price(&prices.activations).is_some_and(|price| price > 0.0),
        "{:?}",
        prices.activations
    );
}

#[test]
fn r7405001_a_grown_tree_keeps_reading_the_roots_price() {
    let _narrowed = Narrowed::to(MANA_WELL);
    let state = tree_board("ai-tree-grown");
    let prices = decision_prices_at(&state, AI);
    let tree = state.players[AI]
        .backrow
        .iter()
        .flatten()
        .find(|card| card.def_id == TREE)
        .expect("the Tree")
        .id
        .clone();
    let grow = legal_actions(&state, AI)
        .into_iter()
        .find(|action| matches!(action, ActionBody::Activate { instance_id, .. } if *instance_id == tree))
        .expect("the Tree's Activate");
    let asked = act(&state, AI, &grow);
    let answer = legal_actions(&asked, AI)
        .into_iter()
        .find(|action| matches!(action, ActionBody::Answer { .. }))
        .expect("a Field Spell to fuse");
    let grown = act(&asked, AI, &answer);
    assert_ne!(card_by_id(&grown, &tree).expect("the Tree").def_id, TREE);
    let read = |prices: &Prices| evaluate_priced(&grown, AI, NextSwing::Enemy, &AI_EVAL, prices);
    assert!(read(&prices) > read(Prices::NONE));
}

#[test]
fn r7405001_the_ai_grows_its_tree_on_most_seeds() {
    register_cards();
    let mut grown = 0;
    for k in ["k1", "k2", "k3", "k4", "k5"] {
        let mut state = scenario(json!({
            "seed": format!("ai-tree-grows-{k}"),
            "active": "p1",
            "turn": 5,
            "p1": { "backrow": [TREE], "hand": [VANILLA], "mana": 1, "library": LIBRARY },
            "p2": { "hand": [VANILLA], "library": LIBRARY },
        }))
        .state()
        .clone();
        let tree = state.players[AI]
            .backrow
            .iter()
            .flatten()
            .find(|card| card.def_id == TREE)
            .expect("the Tree")
            .id
            .clone();
        for _ in 0..6 {
            let Some(decision) = decide(&state, AI, &mut ai_options(k, AI_BUDGET)) else {
                break;
            };
            if matches!(&decision.action, ActionBody::Activate { instance_id, .. } if *instance_id == tree) {
                grown += 1;
                break;
            }
            let ended = matches!(decision.action, ActionBody::EndTurn);
            state = act(&state, AI, &decision.action);
            if ended || state.active != AI {
                break;
            }
        }
    }
    assert!(grown >= 3, "the Tree grew on {grown} of 5 seeds");
}
