//! Vainglorious slice VG-H's cards in the AI's hands (#5865): the search plays each through the engine, so
//! these scenes hold only that a turn holding one ends. Radiant Minion's Foot (VG #19) has a free Activate
//! with no Durability (R5865933), DC Glitch (VG #82) a roll that can lose the game (R5865934), Reforger
//! (VG #87.1) a declared hand card (R5865930). R5865936: the AI uses a free Activate of unlimited uses at
//! most `AI_FREE_ACTIVATES_PER_TURN` times a turn.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, TEST_BUDGET, ai_options, register_cards};

const VANILLA: &str = "core-008";
const MINIONS_FOOT: &str = "vainglorious-019";
const VG_FLARE: &str = "vainglorious-031";
const DC_GLITCH: &str = "vainglorious-082";
const REFORGER: &str = "vainglorious-087-1";
const ETERNAL_FORGE: &str = "vainglorious-089";
const LIBRARY: &[&str] = &[VANILLA, VANILLA, VANILLA, VANILLA, VANILLA, VANILLA];
/// A turn that ends: far under the match's action cap.
const TURN_ACTIONS: usize = 40;

fn turn(seed: &str, p1: Value) -> AiTurnResult {
    register_cards();
    let _open = preview_sets(&[SetName::Vainglorious]);
    let mut p1 = p1;
    p1["library"] = json!(LIBRARY);
    let state = scenario(json!({ "seed": seed, "p1": p1, "p2": { "hand": [VANILLA], "library": LIBRARY } }))
        .state()
        .clone();
    play_ai_turn(&state, AI, &mut ai_options(seed, TEST_BUDGET))
}

fn ends(turn: &AiTurnResult) {
    assert!(
        turn.actions.len() <= TURN_ACTIONS,
        "{} actions",
        turn.actions.len()
    );
    // DC Glitch's ban ends the game rather than the turn.
    if turn.state.result.is_some() {
        return;
    }
    assert_eq!(
        turn.actions.last().map(|action| &action.body),
        Some(&ActionBody::EndTurn)
    );
    assert_ne!(turn.state.active, AI);
}

#[test]
fn r5865936_a_radiant_minions_foot_with_no_durability_never_holds_the_turn_open() {
    let turn = turn(
        "ai-vg-minions-foot",
        json!({
            "hand": [VANILLA, VG_FLARE],
            "backrow": [{ "def": MINIONS_FOOT, "radiant": true, "faceUp": true }],
            "mana": 10,
        }),
    );
    ends(&turn);
}

#[test]
fn r5865934_the_ai_holding_dc_glitch_ends_its_turn() {
    let turn = turn(
        "ai-vg-dc-glitch",
        json!({ "hand": [DC_GLITCH, VANILLA], "mana": 10 }),
    );
    ends(&turn);
}

#[test]
fn r5865930_the_ai_with_a_reforger_and_an_eternal_forge_ends_its_turn() {
    let turn = turn(
        "ai-vg-reforger",
        json!({
            "hand": [REFORGER, VG_FLARE],
            "backrow": [{ "def": ETERNAL_FORGE, "faceUp": true }],
            "mana": 10,
        }),
    );
    ends(&turn);
}
