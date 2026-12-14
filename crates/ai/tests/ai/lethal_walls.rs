//! R6828000: facing lethal, a block that takes more than one switch to Defense Position (#6828).

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, PuzzleRun, act, all_out_attack, close, register_cards, run_puzzle, trace};

const VANILLA: &str = "core-008";
const TIMMY: &str = "core-011";

const FLAT: EvalWeights = EvalWeights {
    overkill_per_damage: 0.0,
    ..AI_EVAL
};

fn vanilla(attack: i32, health: i32) -> Value {
    json!({ "def": VANILLA, "statsOverride": { "attack": attack, "health": health } })
}

/// The AI at 5 against 20: one 1/8 wall takes three 4/4s and leaves 8; two take all five.
fn two_walls() -> Value {
    json!({
        "p1": { "health": 5, "field": [vanilla(1, 8), vanilla(1, 8)] },
        "p2": { "field": [VANILLA, VANILLA, VANILLA, VANILLA, VANILLA] },
    })
}

fn two_walls_board() -> GameState {
    register_cards();
    let mut setup = two_walls();
    setup["seed"] = json!("ai-lethal-walls");
    setup["active"] = json!(AI);
    setup["turn"] = json!(9);
    scenario(setup).state().clone()
}

fn survives_the_swing_back(run: &PuzzleRun) {
    assert!(run.end.result.is_none(), "{}", trace(&run.turn));
    let after = all_out_attack(&run.end, HUMAN);
    assert!(
        after.players[AI].hero.health > 0,
        "the AI fell to the swing back: {}",
        trace(&run.turn)
    );
}

fn walls_up(state: &GameState) -> usize {
    active_units_of(state, AI)
        .into_iter()
        .filter(|unit| unit_view(state, unit).position == Position::Def)
        .count()
}

#[test]
fn r6828000_past_the_ais_life_each_point_of_the_threat_costs_overkill_per_damage() {
    let s = two_walls_board();
    assert_eq!(face_threat(&s, HUMAN), 20);
    close(
        evaluate(&s, AI, NextSwing::Enemy, &FLAT) - evaluate(&s, AI, NextSwing::Enemy, &AI_EVAL),
        15.0 * AI_EVAL.overkill_per_damage,
    );

    let mut exact = s.clone();
    exact.players[AI].hero.health = 20;
    close(
        evaluate(&exact, AI, NextSwing::Enemy, &FLAT),
        evaluate(&exact, AI, NextSwing::Enemy, &AI_EVAL),
    );

    assert_eq!(GREEDY_EVAL.overkill_per_damage, 0.0);
}

#[test]
fn r6828000_a_wall_that_lowers_a_lethal_threat_without_ending_it_scores_above_standing_still() {
    let s = two_walls_board();
    let first = active_units_of(&s, AI)[0].id.clone();
    let walled = act(&s, AI, ActionBody::SwitchPosition { instance_id: first });
    assert_eq!(face_threat(&walled, HUMAN), 8, "one wall takes three of the five");

    let gain =
        |w: &EvalWeights| evaluate(&walled, AI, NextSwing::Enemy, w) - evaluate(&s, AI, NextSwing::Enemy, w);
    assert!(
        gain(&FLAT) < 0.0,
        "on the flat cliff the wall only loses: {}",
        gain(&FLAT)
    );
    assert!(gain(&AI_EVAL) > 0.0, "{}", gain(&AI_EVAL));
    close(gain(&AI_EVAL) - gain(&FLAT), 12.0 * AI_EVAL.overkill_per_damage);
}

#[test]
fn r6828000_two_walls_neither_enough_alone_both_go_up_and_the_ai_survives() {
    let run = run_puzzle("r6828000-two-walls", two_walls());
    assert_eq!(face_threat(&run.start, HUMAN), 20);
    survives_the_swing_back(&run);
    assert_eq!(walls_up(&run.end), 2, "{}", trace(&run.turn));
}

/// Units that could swing at the face, plays in hand, five 4/9s it cannot kill: each unit walls three of five.
#[test]
fn r6828000_with_plays_and_face_attacks_on_offer_the_ai_still_walls_off_the_lethal() {
    let run = run_puzzle(
        "r6828000-attack-or-wall",
        json!({
            "p1": {
                "health": 6,
                "field": [vanilla(3, 7), vanilla(2, 8), vanilla(1, 9)],
                "hand": [VANILLA, VANILLA, TIMMY],
                "mana": 3,
            },
            "p2": {
                "health": 12,
                "field": [vanilla(4, 9), vanilla(4, 9), vanilla(4, 9), vanilla(4, 9), vanilla(4, 9)],
            },
        }),
    );
    assert_eq!(face_threat(&run.start, HUMAN), 20);
    survives_the_swing_back(&run);
    assert!(walls_up(&run.end) >= 2, "{}", trace(&run.turn));
}
