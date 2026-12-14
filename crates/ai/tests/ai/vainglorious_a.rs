//! Slice VG-A's Activates (#5865): the AI plays Vainglorious #25 Tornado Trigger (R5865603) for lethal.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, every_card, register_cards};

/// VG #25 Tornado Trigger: its Activate makes a Unit of yours attack 3 times at random targets.
const TORNADO: &str = "vainglorious-025";
/// Its one attack deals 6, a third of the enemy hero's health; the forced attacks make up the rest.
const HITTER: &str = "stand-in (0) 6/30";
const FILLER: &str = "core-005";
const LIBRARY: &[&str] = &[FILLER, FILLER, FILLER, FILLER];

fn won(turn: &AiTurnResult) -> bool {
    turn.state
        .result
        .as_ref()
        .and_then(|result| result.winner.player())
        == Some(AI)
}

fn activated(turn: &AiTurnResult, instance: &str) -> bool {
    turn.actions.iter().any(
        |action| matches!(&action.body, ActionBody::Activate { instance_id, .. } if instance_id == instance),
    )
}

#[test]
fn r5865603_the_ai_wins_with_tornado_triggers_three_forced_attacks() {
    register_cards();
    let state = scenario(json!({
        "seed": "vg-a-tornado",
        "p1": {
            "backrow": [{ "def": TORNADO, "faceUp": true, "lane": 1 }],
            "field": [{ "def": HITTER, "lane": 1 }],
            "hand": [FILLER],
            "library": LIBRARY,
        },
        // 18: three hits of 6, more than its one attack.
        "p2": { "hand": [FILLER], "library": LIBRARY, "health": 18 },
    }))
    .state()
    .clone();
    let tornado = every_card(&state)
        .into_iter()
        .find(|card| card.def_id == TORNADO)
        .map(|card| card.id.clone())
        .expect("the Tornado Trigger");
    let turn = play_ai_turn(&state, AI, &mut AiOptions::new(create_rng("vg-a-tornado", 0)));
    assert!(activated(&turn, &tornado), "{:?}", turn.actions);
    assert!(won(&turn), "{:?}", turn.actions);
}
