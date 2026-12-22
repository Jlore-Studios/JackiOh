//! Issue #8659: with `seen_hand_read`, an enemy hand card the seat has seen (R7599000) is priced by its
//! face. The scenes turn the read on themselves (`READ`), whatever `AI_EVAL` ships.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, close, det, register_cards};

/// Above `hand_cost_cap`.
const EIGHT: &str = "stand-in (8) Spell";
const SEVEN: &str = "stand-in (7) Spell";
const ONE: &str = "stand-in (1) 1/1";
const INERT: &str = "stand-in (9) 1/1";
const LIBRARY: [&str; 4] = [INERT; 4];
/// FvH #147, whose holder sees the opponent's whole hand (R4592003).
const GROUND_TRUTH: &str = "felinorsvshumans-147";
/// `AI_EVAL` with the seen-hand read on.
const READ: EvalWeights = EvalWeights {
    seen_hand_read: true,
    ..AI_EVAL
};

fn board(enemy_hand: Value) -> GameState {
    register_cards();
    scenario(json!({
        "seed": "ai-seen-hand",
        "active": "p1",
        "turn": 9,
        "p1": { "hand": [INERT], "mana": 4, "library": LIBRARY },
        "p2": { "hand": enemy_hand, "mana": 4, "library": LIBRARY },
    }))
    .state()
    .clone()
}

/// `board`, the AI's field holding Ground Truth, so it sees the whole enemy hand.
fn board_under_ground_truth(enemy_hand: Value) -> GameState {
    register_cards();
    scenario(json!({
        "seed": "ai-seen-hand",
        "active": "p1",
        "turn": 9,
        "p1": { "hand": [INERT], "mana": 4, "library": LIBRARY, "field": [GROUND_TRUTH] },
        "p2": { "hand": enemy_hand, "mana": 4, "library": LIBRARY },
    }))
    .state()
    .clone()
}

fn copies(def: &str, count: usize) -> Value {
    json!(vec![def; count])
}

/// Mark every card in the enemy's hand as seen by the AI, as a reveal would.
fn mark_seen(state: &mut GameState) {
    let ids: Vec<String> = state.players[HUMAN]
        .hand
        .iter()
        .map(|card| card.id.clone())
        .collect();
    state.players[HUMAN].revealed_hand_cards = Some(ids);
}

/// The determinized world the AI scores: the redacted state's seen faces kept, its hidden cards sampled.
fn world_of(state: &GameState, seed: &str) -> GameState {
    let public = redact(state, AI);
    let mut rng = create_rng(seed, 0);
    det(&public, AI, &mut rng)
}

fn score(world: &GameState) -> f64 {
    evaluate(world, AI, NextSwing::Enemy, &READ)
}

fn flat() -> f64 {
    AI_EVAL.hand_card + AI_EVAL.hand_per_cost * AI_EVAL.opponent_hand_cost
}

fn face(cost: f64) -> f64 {
    AI_EVAL.hand_card + AI_EVAL.hand_per_cost * cost.min(AI_EVAL.hand_cost_cap)
}

#[test]
fn seen_high_cost_enemy_hand_card_scores_above_the_flat_price() {
    let mut seen = board(json!([EIGHT]));
    mark_seen(&mut seen);
    let hidden = board(json!([EIGHT]));
    let seen_world = world_of(&seen, "seen-hand-eight-seen");
    let hidden_world = world_of(&hidden, "seen-hand-eight-hidden");
    assert!(
        score(&seen_world) < score(&hidden_world),
        "a seen 8-cost should score above the flat price"
    );
    close(score(&hidden_world) - score(&seen_world), face(8.0) - flat());
}

#[test]
fn seen_low_cost_enemy_hand_card_scores_below_the_flat_price() {
    let mut seen = board(json!([ONE]));
    mark_seen(&mut seen);
    let hidden = board(json!([ONE]));
    let seen_world = world_of(&seen, "seen-hand-one-seen");
    let hidden_world = world_of(&hidden, "seen-hand-one-hidden");
    assert!(
        score(&seen_world) > score(&hidden_world),
        "a seen 1-cost should score below the flat price"
    );
    close(score(&seen_world) - score(&hidden_world), flat() - face(1.0));
}

#[test]
fn unseen_enemy_hand_cards_keep_the_flat_price_on_every_world() {
    let hidden = board(json!([EIGHT]));
    let public = redact(&hidden, AI);
    let first = score(&public);
    // Whatever face a hidden card is sampled as, it still prices at the flat cost.
    for seed in 1..=4 {
        let world = world_of(&hidden, &format!("seen-hand-unseen-{seed}"));
        close(score(&world), first);
    }
}

#[test]
fn freed_crystals_price_a_seen_enemy_hand_by_face() {
    let max = f64::from(board(json!([ONE])).players[HUMAN].mana.max);
    let floor = AI_INFINITE_MANA_MIN_FREED;
    let freed = |state: &GameState| infinite_mana_freed(state, HUMAN, AI, &READ);

    let hidden_seven = board(copies(SEVEN, 5));
    close(
        freed(&hidden_seven),
        (5.0 * AI_EVAL.opponent_hand_cost - max).max(floor),
    );

    let mut seen_seven = board(copies(SEVEN, 5));
    mark_seen(&mut seen_seven);
    close(freed(&seen_seven), (35.0 - max).max(floor));
    assert!(
        freed(&seen_seven) > freed(&hidden_seven),
        "five seen 7-drops free more than five unseen cards"
    );

    let mut seen_one = board(copies(ONE, 5));
    mark_seen(&mut seen_one);
    close(freed(&seen_one), (5.0 - max).max(floor));
    assert!(
        freed(&seen_one) < freed(&hidden_seven),
        "five seen 1-drops free less than five unseen cards"
    );
}

#[test]
fn a_hand_revealed_whole_is_priced_by_face() {
    let eight = world_of(&board_under_ground_truth(json!([EIGHT])), "seen-hand-truth-eight");
    let one = world_of(&board_under_ground_truth(json!([ONE])), "seen-hand-truth-one");
    close(score(&one) - score(&eight), face(8.0) - face(1.0));
}

#[test]
fn a_seen_dearer_card_counts_its_nerf_once() {
    let mut plain = board(json!([ONE]));
    mark_seen(&mut plain);
    let mut dearer = plain.clone();
    dearer.players[HUMAN].hand[0].cost_mod = 1;
    // Its face prices the crystal (`hand_cost_delta`), so `enemy_hand_nerf` does not price it again.
    close(score(&dearer) - score(&plain), AI_EVAL.hand_cost_delta);
}

#[test]
fn the_greedy_yardstick_prices_a_seen_hand_flat() {
    let greedy = |state: &GameState| evaluate(state, AI, NextSwing::Enemy, &GREEDY_EVAL);
    let hidden = board(json!([EIGHT]));
    let mut seen = hidden.clone();
    mark_seen(&mut seen);
    close(greedy(&seen), greedy(&hidden));

    let hidden_sevens = board(copies(SEVEN, 5));
    let mut seen_sevens = hidden_sevens.clone();
    mark_seen(&mut seen_sevens);
    close(
        infinite_mana_freed(&seen_sevens, HUMAN, AI, &GREEDY_EVAL),
        infinite_mana_freed(&hidden_sevens, HUMAN, AI, &GREEDY_EVAL),
    );
}
