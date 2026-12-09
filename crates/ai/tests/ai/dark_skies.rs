//! Issue #5858 (R5858000): Felinors vs Humans #104 Dark Skies, "Deal 1 damage (Radiant 2) to a random Unit.
//! Repeat this 2 times for each card in your hand. Combo: Draw 1 card." Its hits land on both sides' units, so
//! one step in the cast reads as a card spent and the seat's own units hit, while what it pays for (the
//! attacks past the cleared board, the reply it leaves the opponent) shows only further on: the beam cut the
//! line before it got there. `AI_SEARCH.clear_lines` keeps one such line past the width; its end-of-turn score
//! still judges it, so the AI holds the card where the split would cost it more than the enemy.
//!
//! The scenes were found by playing 150 random ones with `clear_lines` at 0 (the search as it was) and at 1;
//! each of the first four held the card at 0 and casts it at 1, to a better line score.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, register_cards};

const SKIES: &str = "felinorsvshumans-104";
const VANILLA: &str = "core-008";
const STOCKPILE: &str = "core-005";
const LIBRARY: &[&str] = &[VANILLA, STOCKPILE, VANILLA, STOCKPILE];

/// The AI on its turn with `mana`, Dark Skies (on its Radiant face when `radiant`) and `hand`, its own
/// field `own` against the human's `enemy` and the human's hero at `life`.
fn scene(
    seed: &str,
    radiant: bool,
    hand: &[&str],
    own: &[&str],
    enemy: &[&str],
    mana: i32,
    life: i32,
) -> GameState {
    register_cards();
    let mut cards = vec![json!({ "def": SKIES, "radiant": radiant })];
    cards.extend(hand.iter().map(|card| json!(card)));
    let mut state = scenario(json!({
        "seed": seed,
        "p1": { "hand": cards, "field": own, "library": LIBRARY, "mana": mana },
        "p2": { "hand": [STOCKPILE], "field": enemy, "library": LIBRARY },
    }))
    .state()
    .clone();
    state.players.p2.hero.health = life;
    state
}

/// Where the Hard AI's chosen line casts Dark Skies on `state`, if it does.
fn cast_at(state: &GameState, seed: &str) -> Option<usize> {
    let skies = state
        .players
        .p1
        .hand
        .iter()
        .find(|card| card.def_id == SKIES)
        .expect("Dark Skies in hand")
        .id
        .clone();
    let decision = decide(state, AI, &mut AiOptions::new(create_rng(seed, 0))).expect("the AI acts");
    decision
        .line
        .iter()
        .position(|action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == skies))
}

/// Whether the line plays a card before Dark Skies, so its Combo draws (a step of the line before the cast
/// that is a play).
fn combo_line(state: &GameState, seed: &str, at: usize) -> bool {
    let decision = decide(state, AI, &mut AiOptions::new(create_rng(seed, 0))).expect("the AI acts");
    decision.line[..at]
        .iter()
        .any(|action| matches!(action, ActionBody::Play { .. }))
}

#[test]
fn r5858000_hard_casts_base_dark_skies_on_a_lone_enemy_with_seven_cards_in_hand() {
    // 1 + 2 × 7 hits of 1, all on the enemy's 1/4.
    let seed = "rs60";
    let state = scene(
        seed,
        false,
        &[
            "stand-in (1) Spell",
            "stand-in (3) 4/3",
            "stand-in (6) 6/3",
            "stand-in (5) 1/2",
            "stand-in (5) 4/5",
            "stand-in (4) 4/1",
            "stand-in (0) Spell",
        ],
        &[],
        &["stand-in (5) 1/4"],
        6,
        26,
    );
    assert!(cast_at(&state, seed).is_some(), "Hard casts it");
}

#[test]
fn r5858000_hard_casts_base_dark_skies_on_its_combo_line() {
    // Its own two Taunts against the enemy's 6/6: the (0) Spell first, then Dark Skies with five cards
    // left (eleven hits of 1) and its Combo draw.
    let seed = "rs44";
    let state = scene(
        seed,
        false,
        &[
            "stand-in (7) 1/5",
            "stand-in (3) 4/5",
            "stand-in (7) 6/2",
            "stand-in (0) Spell",
            "stand-in (6) 5/2",
            "stand-in (5) 5/1",
        ],
        &["stand-in (4) 1/1 Taunt", "stand-in (4) 5/6 Taunt"],
        &["stand-in (2) 6/6"],
        3,
        26,
    );
    let at = cast_at(&state, seed).expect("Hard casts it");
    assert!(
        combo_line(&state, seed, at),
        "after another card, for its Combo draw"
    );
}

#[test]
fn r5858000_hard_casts_radiant_dark_skies_into_an_enemy_heavy_board() {
    // Four enemy units against its two, eight cards held: seventeen hits of 2.
    let seed = "rs17";
    let state = scene(
        seed,
        true,
        &[
            "stand-in (4) 1/6",
            "stand-in (7) 3/5",
            "stand-in (2) 1/4",
            "stand-in (4) 4/5",
            "stand-in (3) Spell",
            "stand-in (8) 3/3",
            "stand-in (7) 2/5",
            "stand-in (3) 2/5",
        ],
        &["stand-in (1) 3/4", "stand-in (1) 3/3"],
        &[
            "stand-in (3) 3/4",
            "stand-in (2) 2/3",
            "stand-in (5) 6/5",
            "stand-in (1) 2/6",
        ],
        4,
        8,
    );
    assert!(cast_at(&state, seed).is_some(), "Hard casts it");
}

#[test]
fn r5858000_hard_casts_radiant_dark_skies_into_an_even_board_on_its_combo_line() {
    let seed = "rs21";
    let state = scene(
        seed,
        true,
        &[
            "stand-in (0) Spell",
            "stand-in (6) 5/5",
            "stand-in (0) Spell",
            "stand-in (4) 2/4",
            "stand-in (3) 4/6",
        ],
        &["stand-in (5) 0/3", "stand-in (2) 3/8 Taunt"],
        &["stand-in (2) 0/4", "stand-in (5) 1/3"],
        7,
        12,
    );
    let at = cast_at(&state, seed).expect("Hard casts it");
    assert!(
        combo_line(&state, seed, at),
        "after another card, for its Combo draw"
    );
}

#[test]
fn r5858000_hard_holds_dark_skies_when_the_split_would_cost_it_more_than_the_enemy() {
    // Five 2/2s of its own against one enemy unit: the hits would fall mostly on its own board.
    let own = ["stand-in (2) 2/2"; 5];
    let hand = [
        "stand-in (1) 1/2",
        "stand-in (1) 1/2",
        "stand-in (9) 9/9",
        "stand-in (9) 9/9",
        "stand-in (9) 9/9",
    ];
    for (seed, radiant, enemy) in [
        ("hold-base", false, "stand-in (1) 2/2 Taunt"),
        ("hold-radiant", true, "stand-in (1) 3/3 Taunt"),
    ] {
        let state = scene(seed, radiant, &hand, &own, &[enemy], 4, 20);
        assert_eq!(cast_at(&state, seed), None, "{seed}: held");
    }
}
