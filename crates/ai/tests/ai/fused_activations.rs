//! R7405000: an Activate that fuses a definition into its Field Spell priced with the text it fuses in
//! (`evaluate::activation_prices`), Meditative #75 Ever Growing Tree's.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, budget_counter, decision_prices_at, register_cards};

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
