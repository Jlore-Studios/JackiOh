//! Disenchant in the AI's search (R7760022): each Disenchant `legalActions` lists is a candidate, after the
//! Trades and before End Turn, and a decision with one on offer stays legal. Mr. Vanilla is given Disenchant.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, ai_options, is_legal, register_cards};

/// Core #5 Mr. Vanilla.
const VANILLA: &str = "core-005";
const LIBRARY: &[&str] = &[
    "core-008", "core-005", "core-011", "core-019", "core-025", "core-020",
];

/// The AI's main phase holding two Mr. Vanillas, the first given Disenchant, with `mana`: the state and that
/// card's id.
fn board(seed: &str, mana: i32) -> (GameState, String) {
    register_cards();
    let mut state = scenario(json!({
        "seed": seed,
        "p1": { "mana": mana, "hand": [VANILLA, VANILLA], "library": LIBRARY },
        "p2": { "hand": [VANILLA], "field": ["core-008"], "library": LIBRARY },
    }))
    .state()
    .clone();
    let card = &mut state.players[AI].hand[0];
    card.granted_keywords.push(Keyword::Disenchant);
    let id = card.id.clone();
    (state, id)
}

#[test]
fn r7760022_a_listed_disenchant_is_a_candidate_before_end_turn() {
    let (state, id) = board("ai-disenchant-candidates", 0);
    let disenchant = ActionBody::Disenchant { instance_id: id };
    assert!(legal_actions(&state, AI).contains(&disenchant), "listed");
    let candidates = candidate_actions(&state, AI, Prices::NONE);
    let at = candidates
        .iter()
        .position(|action| *action == disenchant)
        .expect("the Disenchant is a candidate");
    let end = candidates
        .iter()
        .position(|action| *action == ActionBody::EndTurn)
        .expect("End Turn is a candidate");
    assert!(at < end, "tried before End Turn: {candidates:?}");
    assert_eq!(
        candidates
            .iter()
            .filter(|action| matches!(action, ActionBody::Disenchant { .. }))
            .count(),
        1,
        "only the card with Disenchant"
    );
}

#[test]
fn r7760022_the_ai_answers_a_turn_with_a_disenchant_on_offer_with_a_legal_action() {
    let (state, _id) = board("ai-disenchant-decide", 3);
    for k in ["ai-disenchant-k1", "ai-disenchant-k2"] {
        let decision = decide(&state, AI, &mut ai_options(k, AI_BUDGET)).expect("a decision");
        assert!(
            is_legal(&state, AI, &decision.action),
            "{k}: {:?}",
            decision.action
        );
        assert_ne!(decision.reason, DecisionReason::Fallback, "{k}");
        assert_eq!(decision.stats.sim_panics, 0, "{k}");
    }
}
