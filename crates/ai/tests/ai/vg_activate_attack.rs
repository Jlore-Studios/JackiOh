//! Activate Attack (VG2, R5865208) in the AI: VG #35 Grumpjaw and VG #63 Kestrel, whose Activates stand in
//! for an attack, are listed by `legal_actions` and weighed by the search like any Activate. These scenes show
//! the AI uses each when it wins value: Grumpjaw Stacks an enemy it cannot kill by attacking, and Kestrel's
//! sweep down its path wins past a Taunt that would bind an attack (R5865210).

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, register_cards};

/// VG #35 Grumpjaw: 3/10, "Activate Attack: Stack a Unit under this."
const GRUMPJAW: &str = "vainglorious-035";
/// VG #63 Kestrel: 5/2, "Activate Attack: Deal this one's Attack in damage to each enemy in its path."
const KESTREL: &str = "vainglorious-063";
const BRUTE: &str = "stand-in (0) 9/9";
const WALL: &str = "stand-in (0) 0/20 Taunt";
const LIBRARY: &[&str] = &["core-008", "core-011", "core-008", "core-011"];

fn activated(turn: &AiTurnResult, instance: &str) -> bool {
    turn.actions.iter().any(
        |action| matches!(&action.body, ActionBody::Activate { instance_id, .. } if instance_id == instance),
    )
}

#[test]
fn r5865208_the_ai_stacks_an_enemy_its_grumpjaw_cannot_kill_by_attacking() {
    register_cards();
    let s = scenario(json!({
        "seed": "ai-vg-grumpjaw",
        "p1": { "field": [{ "def": GRUMPJAW, "lane": 1 }], "library": LIBRARY },
        "p2": { "field": [{ "def": BRUTE, "lane": 1 }], "library": LIBRARY },
    }));
    let grumpjaw = s.unit_at(AI, 1).id;
    let brute = s.unit_at(HUMAN, 1).id;
    let state = s.state().clone();
    let turn = play_ai_turn(&state, AI, &mut AiOptions::new(create_rng("ai-vg-grumpjaw", 0)));
    assert!(activated(&turn, &grumpjaw), "{:?}", turn.actions);
    assert!(
        !active_units_of(&turn.state, HUMAN)
            .iter()
            .any(|unit| unit.id == brute),
        "the 9/9 is Stacked beneath Grumpjaw: {:?}",
        turn.actions
    );
}

#[test]
fn r5865210_the_ai_wins_with_kestrels_sweep_past_a_taunt() {
    register_cards();
    let s = scenario(json!({
        "seed": "ai-vg-kestrel",
        "p1": { "field": [{ "def": KESTREL, "lane": 1 }], "library": LIBRARY },
        // A Taunt in lane 2 binds an attack; Kestrel's path (lane 1, then the hero) is open, and 5 is lethal.
        "p2": { "field": [{ "def": WALL, "lane": 2 }], "library": LIBRARY, "health": 5 },
    }));
    let kestrel = s.unit_at(AI, 1).id;
    let state = s.state().clone();
    let turn = play_ai_turn(&state, AI, &mut AiOptions::new(create_rng("ai-vg-kestrel", 0)));
    assert!(activated(&turn, &kestrel), "{:?}", turn.actions);
    assert_eq!(
        turn.state
            .result
            .as_ref()
            .and_then(|result| result.winner.player()),
        Some(AI),
        "{:?}",
        turn.actions
    );
}
