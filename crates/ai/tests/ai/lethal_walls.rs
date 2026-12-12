//! Facing lethal on board, a block that takes more than one switch to Defense Position (#6828, R6828000):
//! past the AI's life each point of `face_threat` costs `AI_EVAL.overkill_per_damage` on top of
//! `lethal_threat`, so a wall that lowers a lethal threat without ending it scores, and the beam keeps the
//! first wall of a block that takes two. In Defense Position a unit has Taunt and Armor +1 (§4.1), so every
//! attack the enemy may make must target it (§4.2 step 3). The cards: Mr. Vanilla (core-008), a 4/4, set to
//! other stats where a test says so, and Tempo Timmy (core-011), a 3/3 with Rush and First Strike.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, PuzzleRun, act, all_out_attack, close, register_cards, run_puzzle, trace};

const VANILLA: &str = "core-008";
const TIMMY: &str = "core-011";

/// AI_EVAL with the flat cliff it had before R6828000.
const FLAT: EvalWeights = EvalWeights {
    overkill_per_damage: 0.0,
    ..AI_EVAL
};

fn vanilla(attack: i32, health: i32) -> Value {
    json!({ "def": VANILLA, "statsOverride": { "attack": attack, "health": health } })
}

/// The AI at 5 with two 1/8s in Attack Position against five 4/4s: 20 face damage. One 1/8 in Defense
/// Position takes three 4s at 3 each before it falls and leaves 8, still lethal; two take all five.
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

/// The AI's turn ended with the game on, and the human's swing at the face with every unit it has leaves the
/// AI standing.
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

    // At exactly the AI's life the cliff is what it was.
    let mut exact = s.clone();
    exact.players[AI].hero.health = 20;
    close(
        evaluate(&exact, AI, NextSwing::Enemy, &FLAT),
        evaluate(&exact, AI, NextSwing::Enemy, &AI_EVAL),
    );

    // The greedy yardstick keeps the flat cliff.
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

/// The AI at 6 with a 3/7, a 2/8 and a 1/9 that could all swing at the enemy hero at 12, two Mr. Vanillas and
/// a Tempo Timmy in hand and 3 mana, against five 4/9s it cannot kill: 20 face damage. Each of its three
/// units walls three of the five, so it takes two of them; a played Mr. Vanilla walls two. On the flat cliff
/// a lone wall, still lethal, scored below every play and face attack the beam held.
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
