//! Slice VG-A's Activates (#5865): the AI plays Vainglorious #25 Tornado Trigger (R5865603) for lethal.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, every_card, register_cards};

/// VG #25 Tornado Trigger: its Activate makes a Unit of yours attack 2 times, at random enemy Units (R9686006).
const TORNADO: &str = "vainglorious-025";
/// Its attacks deal 6: the two forced ones of one kill the Taunt Unit, which frees the other's for the hero.
const HITTER: &str = "stand-in (0) 6/30";
const TAUNT: &str = "stand-in (3) 1/12 Taunt";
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
fn r5865603_the_ai_clears_a_taunt_with_tornado_triggers_two_forced_attacks_and_wins() {
    register_cards();
    let state = scenario(json!({
        "seed": "vg-a-tornado",
        "p1": {
            "backrow": [{ "def": TORNADO, "faceUp": true, "lane": 1 }],
            "field": [{ "def": HITTER, "lane": 1 }, { "def": HITTER, "lane": 2 }],
            "hand": [FILLER],
            "library": LIBRARY,
        },
        "p2": { "field": [TAUNT], "hand": [FILLER], "library": LIBRARY, "health": 6 },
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
