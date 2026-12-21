//! Issue #8659: the AI prices the enemy's seen hand cards by their shown faces.
//!
//! A hand card the seat has legitimately seen (a reveal, a watched arrival, a shown prompt) keeps its
//! face on the redacted state and survives determinization, so the worlds the search scores already
//! carry it. The static evaluation used to price every enemy hand card alike at `opponent_hand_cost`;
//! now a seen card counts at its `hand_card_value` while only a still-hidden card keeps the flat price,
//! and `infinite_mana_freed` sizes a seen enemy hand card by its shown cost the same way.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, close, det, register_cards};

/// An 8-cost textless Spell: above `hand_cost_cap`, so it prices at the cap.
const EIGHT: &str = "stand-in (8) Spell";
const SEVEN: &str = "stand-in (7) Spell";
const ONE: &str = "stand-in (1) 1/1";
const INERT: &str = "stand-in (9) 1/1";
const LIBRARY: [&str; 4] = [INERT; 4];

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
    evaluate(world, AI, NextSwing::Enemy, &AI_EVAL)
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
    // The enemy's bomb makes the AI's position worse than the flat price assumes.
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
    // The enemy's cheap card makes the AI's position better than the flat price assumes.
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
    let freed = |state: &GameState| infinite_mana_freed(state, HUMAN, AI, &AI_EVAL);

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
