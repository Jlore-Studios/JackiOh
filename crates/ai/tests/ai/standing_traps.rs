//! R8571000: an enemy face-down card weighs more on the evaluation for each turn of the seat's it has stood
//! (`evaluate::standing_face_down`), so the AI does not wait out a trap it cannot remove forever: sooner or
//! later it swings into it, or spends the answer it holds on it first.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, close, register_cards};

const VANILLA: &str = "core-008";
const SHEEPISH: &str = "core-041";
const GATINSIR: &str = "stinkyscape-022";
const DOOM_SHROOM: &str = "classicplus-001";
const MAGIC_JAMMED: &str = "core-036";
const LIBRARY: [&str; 4] = [VANILLA; 4];
/// Turn 19, the AI's (p1's): a card p2 set on turn 18 has stood none of the AI's turns.
const TURN: i32 = 19;
/// Seeds per scene.
const SEEDS: usize = 16;

/// The AI's `units` Mr. Vanillas and `hand` against p2 at 30 health with no Unit and one face-down `trap`
/// that p2 set `stood` turns of the AI's before this one (its `summonedTurn`, which R185 keeps public).
fn board(trap: &str, stood: i32, units: usize, hand: &[&str]) -> GameState {
    register_cards();
    let mut state = scenario(json!({
        "seed": "standing-trap",
        "active": AI,
        "turn": TURN,
        "p1": { "field": vec![VANILLA; units], "hand": hand, "library": LIBRARY },
        "p2": {
            "health": 30,
            "backrow": [{ "def": trap, "faceUp": false }],
            "hand": ["core-005", "core-016"],
            "library": LIBRARY,
        },
    }))
    .state()
    .clone();
    for card in state.players[HUMAN].backrow.iter_mut().flatten() {
        card.summoned_turn = Some(TURN - 1 - 2 * stood);
    }
    state
}

fn without_trap(state: &GameState) -> GameState {
    let mut out = state.clone();
    for zone in out.players[HUMAN].backrow.iter_mut() {
        *zone = None;
    }
    out
}

/// What the face-down card costs the AI's evaluation.
fn weight_of(state: &GameState, w: &EvalWeights) -> f64 {
    evaluate(&without_trap(state), AI, NextSwing::Enemy, w) - evaluate(state, AI, NextSwing::Enemy, w)
}

fn decisions(state: &GameState) -> Vec<Decision> {
    (1..=SEEDS)
        .map(|seed| {
            decide(
                state,
                AI,
                &mut AiOptions::new(create_rng(&format!("standing:{seed}"), 0)),
            )
            .unwrap_or_else(|| panic!("seed {seed}: no decision"))
        })
        .collect()
}

fn swings(decision: &Decision) -> bool {
    decision
        .line
        .iter()
        .any(|action| matches!(action, ActionBody::Attack { .. }))
}

fn face_down(state: &GameState) -> &CardInstance {
    state.players[HUMAN]
        .backrow
        .iter()
        .flatten()
        .next()
        .expect("the face-down card")
}

#[test]
fn r8571000_a_face_down_card_weighs_its_shown_cost_more_for_each_turn_of_the_seats_past_the_first() {
    close(
        weight_of(&board(GATINSIR, 0, 3, &[]), &AI_EVAL),
        AI_EVAL.enemy_face_down,
    );
    for stood in [1, 2, 5] {
        close(
            weight_of(&board(GATINSIR, stood, 3, &[]), &AI_EVAL),
            AI_EVAL.enemy_face_down + AI_EVAL.standing_face_down * 4.0 * f64::from(stood),
        );
    }
    close(
        weight_of(
            &board(GATINSIR, AI_STANDING_FACE_DOWN_TURNS + 3, 3, &[]),
            &AI_EVAL,
        ),
        AI_EVAL.enemy_face_down + AI_EVAL.standing_face_down * 4.0 * f64::from(AI_STANDING_FACE_DOWN_TURNS),
    );
    // A (1) weighs a quarter of what a (4) does.
    close(
        weight_of(&board(SHEEPISH, 2, 3, &[]), &AI_EVAL),
        AI_EVAL.enemy_face_down + AI_EVAL.standing_face_down * 2.0,
    );
}

#[test]
fn r8571000_the_count_holds_through_the_other_players_turn_and_a_card_with_no_stamp_counts_none() {
    let mine = board(GATINSIR, 2, 3, &[]);
    let mut theirs = mine.clone();
    theirs.active = HUMAN;
    theirs.turn = TURN + 1;
    close(weight_of(&theirs, &AI_EVAL), weight_of(&mine, &AI_EVAL));
    let mut unstamped = mine.clone();
    for card in unstamped.players[HUMAN].backrow.iter_mut().flatten() {
        card.summoned_turn = None;
    }
    close(weight_of(&unstamped, &AI_EVAL), AI_EVAL.enemy_face_down);
}

#[test]
fn r8571000_greedy_eval_keeps_the_flat_price() {
    assert_eq!(GREEDY_EVAL.standing_face_down, 0.0);
    close(
        weight_of(&board(GATINSIR, 5, 3, &[]), &GREEDY_EVAL),
        GREEDY_EVAL.enemy_face_down,
    );
}

/// R185: the price reads only what the seat sees: two cards that show the same cost price alike, and so
/// does the redaction.
#[test]
fn r8571000_r185_the_price_reads_the_shown_cost_and_the_stamp_alone() {
    let gatinsir = board(GATINSIR, 3, 3, &[]);
    let shroom = board(DOOM_SHROOM, 3, 3, &[]);
    let priced = weight_of(&gatinsir, &AI_EVAL);
    close(weight_of(&shroom, &AI_EVAL), priced);
    close(weight_of(&redact(&gatinsir, AI), &AI_EVAL), priced);
    close(weight_of(&redact(&shroom, AI), &AI_EVAL), priced);
}

/// A trap set from the hand carries the turn it was set, and the redaction keeps it, so the count runs in a
/// real game and not only in these scenes.
#[test]
fn r8571000_a_trap_set_from_the_hand_is_stamped_with_its_turn_and_the_redaction_keeps_the_stamp() {
    register_cards();
    let mut s = scenario(json!({
        "seed": "standing-trap-set",
        "active": HUMAN,
        "turn": TURN - 1,
        "p1": { "field": [VANILLA], "library": LIBRARY },
        "p2": { "hand": [DOOM_SHROOM, "core-005"], "library": LIBRARY },
    }));
    s.play(DOOM_SHROOM, json!({}));
    let set = face_down(s.state()).clone();
    assert_eq!(set.def_id, DOOM_SHROOM, "PREMISE: Doom Shroom is set");
    assert_eq!(set.summoned_turn, Some(TURN - 1));
    let seen = redact(s.state(), AI);
    let placeholder = face_down(&seen);
    assert_eq!(placeholder.id, set.id);
    assert_ne!(placeholder.def_id, DOOM_SHROOM, "PREMISE: the AI cannot read it");
    assert_eq!(placeholder.summoned_turn, Some(TURN - 1));
}

/// Three Mr. Vanillas against 30 health and a (4) the AI cannot remove, p2's deck dealt from Classic+ alone
/// (R4595000), so every world's face-down card is Doom Shroom, which exiles every attacker. (Dealt from every
/// set, since #8566 a world may hold Gatinsir's bigger ambush, which a swing springs on 30% only, or The True
/// Sheep, Cloaked: neither comes off the ledger for a swing.) Fresh, the AI holds back; four of its turns
/// on, the trap's standing price has it swing on nearly every seed.
#[test]
fn r8571000_the_ai_swings_into_a_face_down_4_it_has_played_around_for_four_turns() {
    let swung = |stood: i32| {
        let mut state = board(DOOM_SHROOM, stood, 3, &[]);
        state.players[HUMAN].deck_sets = Some(vec![json_as(json!("Classic+"))]);
        decisions(&state)
            .iter()
            .filter(|decision| swings(decision))
            .count()
    };
    let fresh = swung(0);
    assert!(
        fresh + 5 <= SEEDS,
        "PREMISE: fresh, the AI holds back on 5 or more of {SEEDS} seeds; it swings on {fresh}"
    );
    let stood = swung(4);
    assert!(
        stood + 2 >= SEEDS,
        "four turns on, the AI swings on only {stood} of {SEEDS} seeds"
    );
}

/// With Magic Jammed in hand, the AI spends it on a trap that has stood four of its turns before it swings.
#[test]
fn r8571000_the_ai_answers_a_standing_trap_it_can_remove_before_it_swings() {
    let state = board(GATINSIR, 4, 3, &[MAGIC_JAMMED]);
    let trap = face_down(&state).id.clone();
    for (at, decision) in decisions(&state).iter().enumerate() {
        let first = serde_json::to_string(&decision.action).expect("the action serializes");
        assert!(
            first.contains("\"play\"") && first.contains(&format!("\"{trap}\"")),
            "seed {}: {}",
            at + 1,
            serde_json::to_string(&decision.line).expect("the line serializes")
        );
    }
}
