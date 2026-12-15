//! VG-H's cards in the AI's hand end its turn (#5865, R5865930, R5865934); R5865936's cap ends Radiant
//! Minion's Foot's free Activate.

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
    ends_by(turn, None);
}

/// The turn passed within `TURN_ACTIONS`, its last action an End Turn or a play of `ender`, a card that
/// ends its caster's turn.
fn ends_by(turn: &AiTurnResult, ender: Option<&str>) {
    assert!(
        turn.actions.len() <= TURN_ACTIONS,
        "{} actions",
        turn.actions.len()
    );
    if turn.state.result.is_some() {
        return;
    }
    let last = turn.actions.last().map(|action| &action.body);
    let played_ender = matches!(last, Some(ActionBody::Play { instance_id, .. })
        if find_instance(&turn.state, instance_id).map(|card| card.def_id.as_str()) == ender);
    assert!(played_ender || last == Some(&ActionBody::EndTurn), "{last:?}");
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
    // R5865934: the base face's own play ends the turn after its roll.
    ends_by(&turn, Some(DC_GLITCH));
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
