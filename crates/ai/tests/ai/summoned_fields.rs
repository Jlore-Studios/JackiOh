//! R7391000, R7391001: a Field Spell a hand card summons is priced, its firings chained (S+ #61 Jayaad).

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, decision_prices_at, register_cards};

const JAYAAD: &str = "stinkyscapeplus-061";
const SHAWARMA_LAW: &str = "stinkyscapeplus-061-1";
/// Jayaad's 9/11 body without its Cry.
const BODY: &str = "stand-in (4) 9/11";
const OWN: &str = "stand-in (3) 4/4";
const ENEMY: &str = "stand-in (2) 2/3";
const LIB: &str = "stand-in (9) 1/1";
const CURSORS: u32 = 4;

fn scene(hand: &[&str], own: Value, enemy: Value) -> GameState {
    register_cards();
    scenario(json!({
        "seed": "ai-summoned-fields",
        "active": "p1",
        "turn": 7,
        "p1": {
            "hand": hand,
            "field": own,
            "mana": 4,
            "library": [LIB, LIB, LIB, LIB, LIB, LIB, LIB, LIB],
        },
        "p2": { "hand": [LIB], "field": enemy, "library": [LIB, LIB, LIB, LIB, LIB, LIB, LIB, LIB] },
    }))
    .state()
    .clone()
}

fn ahead() -> GameState {
    scene(&[JAYAAD, BODY], json!([OWN, OWN, OWN]), json!([ENEMY]))
}

fn shawarma(prices: &Prices) -> Option<&TurnHookPrice> {
    prices
        .turn_hooks
        .iter()
        .find(|entry| entry.def_id == SHAWARMA_LAW)
}

fn first_plays(state: &GameState) -> Vec<String> {
    (0..CURSORS)
        .map(|cursor| {
            let decision = decide(
                state,
                AI,
                &mut AiOptions::new(create_rng("ai-summoned-fields", cursor)),
            )
            .expect("the AI decides");
            match &decision.action {
                ActionBody::Play { instance_id, .. } => state.players[AI]
                    .hand
                    .iter()
                    .find(|card| card.id == *instance_id)
                    .map(|card| card.def_id.clone())
                    .unwrap_or_default(),
                other => format!("{other:?}"),
            }
        })
        .collect()
}

#[test]
fn r7391000_a_field_spell_a_hand_card_summons_is_priced() {
    let prices = decision_prices_at(&ahead(), AI);
    let entry = shawarma(&prices).expect("Jayaad's Shawarma Law is priced");
    assert_eq!(entry.controller, AI);
}

#[test]
fn r7391001_a_stepping_per_turn_text_is_counted_firing_by_firing() {
    let prices = decision_prices_at(&ahead(), AI);
    let entry = shawarma(&prices).expect("priced");
    // The first Shawarma's Health helps the larger side; the second's Can't attack costs it more.
    assert!(entry.price > 0.0, "{entry:?}");
    assert!(
        entry.later.first().is_some_and(|second| *second < -entry.price),
        "{entry:?}"
    );
}

#[test]
fn r7391001_the_ai_plays_the_plain_body_over_jayaad_ahead_on_board() {
    let plays = first_plays(&ahead());
    assert!(plays.iter().all(|play| play == BODY), "{plays:?}");
}

#[test]
fn r7391001_the_ai_plays_jayaad_where_shawarma_law_strips_the_enemy() {
    let state = scene(&[JAYAAD, BODY], json!([]), json!([OWN, OWN, OWN]));
    let plays = first_plays(&state);
    assert!(plays.iter().all(|play| play == JAYAAD), "{plays:?}");
}
