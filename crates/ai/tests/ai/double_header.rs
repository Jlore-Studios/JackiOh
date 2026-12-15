//! R7404000: Meditative #11 Double Header's first-play copy, priced by a staged own play.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, ai_options, decision_prices_at, register_cards};

const DOUBLE_HEADER: &str = "meditative-011";
const LIBRARY: &[&str] = &[
    "stand-in (3) 3/3",
    "stand-in (3) 3/3",
    "stand-in (3) 3/3",
    "stand-in (3) 3/3",
];

fn board(hand: &[&str], backrow: &[&str], mana: i32) -> GameState {
    register_cards();
    scenario(json!({
        "seed": "ai-double-header",
        "active": "p1",
        "turn": 9,
        "p1": { "hand": hand, "backrow": backrow, "mana": mana, "library": LIBRARY },
        "p2": { "hand": ["stand-in (1) 1/1"], "library": LIBRARY },
    }))
    .state()
    .clone()
}

fn header_price(prices: &Prices) -> Option<f64> {
    prices
        .triggers
        .iter()
        .find(|entry| entry.def_id == DOUBLE_HEADER)
        .map(|entry| entry.price)
}

fn header_of(state: &GameState) -> String {
    let card = state.players[AI]
        .hand
        .iter()
        .find(|card| card.def_id == DOUBLE_HEADER);
    card.expect("Double Header in hand").id.clone()
}

#[test]
fn r7404000_double_header_is_priced_by_its_first_play_copy_on_the_field_and_in_hand() {
    let field = board(&["stand-in (3) 3/3"], &[DOUBLE_HEADER], 4);
    let hand = board(&[DOUBLE_HEADER, "stand-in (4) 3/3"], &[], 4);
    for state in [field, hand] {
        let price = header_price(&decision_prices_at(&state, AI)).expect("priced");
        assert!(price > 0.0, "{price}");
    }
}

#[test]
fn r7404000_the_ai_plays_double_header_over_a_weaker_4_drop() {
    for other in ["stand-in (4) 3/3", "stand-in (4) 2/2"] {
        let state = board(&[DOUBLE_HEADER, other], &[], 4);
        let header = header_of(&state);
        for k in ["ai-header-k1", "ai-header-k2"] {
            let decision = decide(&state, AI, &mut ai_options(k, AI_BUDGET)).expect("a decision");
            assert!(
                matches!(&decision.action, ActionBody::Play { instance_id, .. } if *instance_id == header),
                "{other}, {k}: {:?}",
                decision.action
            );
        }
    }
}
