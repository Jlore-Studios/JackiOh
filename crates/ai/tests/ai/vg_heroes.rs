//! The Vainglorious Heroes (slice VG-J) in the AI: their options and Mighty are plays `legal_actions` lists
//! (R5865020), so the search weighs each with no list of its own. These scenes pin a choice the position
//! makes plain.

use jackioh_ai::*;
use jackioh_engine::heroic::MIGHTY;
use jackioh_engine::testkit::*;

use super::support::{AI, ai_options, register_cards};

/// VG #44 Catherine, Heroic (4) 2/12: Blast Tremor Vanillas every enemy Unit, then deals 2 to each.
const CATHERINE: &str = "vainglorious-044";
const BLAST_TREMOR: &str = "blastTremor";
/// A (2) 2/2 with no text.
const TWO_TWO: &str = "stand-in (2) 2/2 R4/4";
const FILLER: &str = "core-005";

fn decided(state: &GameState, seed: &str) -> Decision {
    decide(state, AI, &mut ai_options(seed, AI_BUDGET)).expect("a decision")
}

fn played_modes(decision: &Decision) -> Option<Vec<String>> {
    match &decision.action {
        ActionBody::Play { modes, .. } => Some(modes.clone().unwrap_or_default()),
        _ => None,
    }
}

/// Three enemy 2/2s and nothing to tribute: Catherine's Blast Tremor clears the board, so the AI declares it.
#[test]
fn catherine_the_ai_declares_blast_tremor_into_a_board_it_clears() {
    register_cards();
    let state = scenario(json!({
        "seed": "ai-vg-catherine",
        "p1": { "hand": [CATHERINE], "mana": 4, "library": [FILLER, FILLER, FILLER, FILLER] },
        "p2": { "field": [TWO_TWO, TWO_TWO, TWO_TWO], "library": [FILLER, FILLER, FILLER, FILLER] },
    }))
    .state()
    .clone();
    let decision = decided(&state, "ai-vg-catherine");
    let modes = played_modes(&decision).expect("plays Catherine");
    assert!(
        modes.iter().any(|mode| mode == BLAST_TREMOR || mode == MIGHTY),
        "declared {modes:?}"
    );
}
