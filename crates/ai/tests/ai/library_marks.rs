//! R5455000: the AI prices the marks its own searched line writes on its library. `material` adds, for the
//! seat's own side only, `AI_EVAL.library_marks` × Σ (`hand_card_value(card)` − `hand_card_value(record)`)
//! over the library cards that differ from their `knownAs` record by a Radiant face the record does not show
//! or a nonzero `costMod`, the record being the same card on the record's face with no `costMod`. `redact`
//! rebuilds every such card from its record (R2691000), so a decision's root reads 0, and the enemy's
//! library, hidden, is never read.
//!
//! The stand-ins: a textless (3) Spell, which has no Unit face, so a Radiant mark on it is worth exactly
//! `radiant_in_hand` in hand and a `costMod` of ±n exactly `hand_cost_delta` × n; a (3) 3/3, whose Radiant
//! face R349's fallback builds, so a mark on it is worth its face's uplift too; and a (2) 2/2.
//!
//! The scenes pit Selective Breeding (core #42) against the 2/2 rather than against passing: alone in hand,
//! its cast ends the turn by itself (R82) and its price in hand ties the crystals a pass leaves unspent, so
//! the AI casts it at a zero share as often as not, and a scene of it alone proves nothing.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, close, register_cards};

const BREEDING: &str = "core-042";
/// No Unit face: a mark is worth `radiant_in_hand` and a `costMod` of ±n `hand_cost_delta` × n.
const SPELL: &str = "stand-in (3) Spell";
/// Two Unit faces (R349's fallback builds the Radiant one), so a mark adds its face's uplift too.
const THREE_DROP: &str = "stand-in (3) 3/3";
const TWO_DROP: &str = "stand-in (2) 2/2";
/// The decisions each scene takes, one stream each.
const SEEDS: usize = 6;
/// The AI's weights with R5455000's term off.
const OFF: EvalWeights = EvalWeights {
    library_marks: 0.0,
    ..AI_EVAL
};

/// The AI's turn 9 with `own` as its library and `enemy` as the human's; a (3) Spell in each hand.
fn world(own: Value, enemy: Value) -> GameState {
    register_cards();
    scenario(json!({
        "seed": "r5455000",
        "active": "p1",
        "turn": 9,
        "p1": { "hand": [SPELL], "library": own },
        "p2": { "hand": [SPELL], "library": enemy },
    }))
    .state()
    .clone()
}

/// The term R5455000 adds to the AI's score on `state`: its `evaluate` less the same with `library_marks` off.
fn term(state: &GameState) -> f64 {
    evaluate(state, AI, NextSwing::Enemy, &AI_EVAL) - evaluate(state, AI, NextSwing::Enemy, &OFF)
}

/// A (3) Spell set Radiant inside the library, where its owner was shown its base face (R311).
fn radiant() -> Value {
    json!({ "def": SPELL, "radiant": true })
}

/// A (3) Spell whose `costMod` was set to `n` inside the library.
fn discounted(n: i32) -> Value {
    json!({ "def": SPELL, "costMod": n })
}

/// How many of `SEEDS` decisions of the AI's, on its turn 9 with Selective Breeding and a 2/2 in hand, 2
/// crystals and `library`, cast Breeding and how many play the 2/2.
fn picks(library: Value) -> (usize, usize) {
    register_cards();
    let state = scenario(json!({
        "seed": "r5455000-scene",
        "active": "p1",
        "turn": 9,
        "p1": { "hand": [BREEDING, TWO_DROP], "mana": 2, "library": library },
        "p2": { "hand": [SPELL], "library": [SPELL, SPELL, SPELL] },
    }))
    .state()
    .clone();
    let id_of = |def: &str| {
        state.players[AI]
            .hand
            .iter()
            .find(|card| card.def_id == def)
            .unwrap_or_else(|| panic!("{def} in hand"))
            .id
            .clone()
    };
    let (breeding, two_drop) = (id_of(BREEDING), id_of(TWO_DROP));
    let mut counts = (0, 0);
    for seed in 0..SEEDS {
        let mut options = AiOptions::with_budget(create_rng(&format!("r5455000-{seed}"), 0), AI_BUDGET);
        let decision = decide(&state, AI, &mut options).expect("a decision");
        assert_ne!(
            decision.reason,
            DecisionReason::Fallback,
            "a fallback on seed {seed}"
        );
        assert_eq!(
            decision.stats.sim_panics, 0,
            "a simulation panicked on seed {seed}"
        );
        if let ActionBody::Play { instance_id, .. } = &decision.action {
            if *instance_id == breeding {
                counts.0 += 1;
            } else if *instance_id == two_drop {
                counts.1 += 1;
            }
        }
    }
    counts
}

#[test]
fn r5455000_a_library_card_marked_radiant_adds_the_share_of_its_hand_worth() {
    let marked = world(json!([radiant(), radiant(), SPELL]), json!([SPELL]));
    close(
        term(&marked),
        2.0 * AI_EVAL.library_marks * AI_EVAL.radiant_in_hand,
    );
    let plain = world(json!([SPELL, SPELL, SPELL]), json!([SPELL]));
    close(term(&plain), 0.0);
    assert!(
        evaluate(&marked, AI, NextSwing::Enemy, &AI_EVAL) > evaluate(&plain, AI, NextSwing::Enemy, &AI_EVAL)
    );
}

#[test]
fn r5455000_a_discount_on_a_library_card_counts_as_in_hand_times_the_share() {
    let once = world(json!([discounted(-1), SPELL]), json!([SPELL]));
    assert_eq!(once.players[AI].library[0].cost_mod, -1);
    assert!(term(&once) > 0.0, "a discount on a library card reads");
    let share = AI_EVAL.library_marks * AI_EVAL.hand_cost_delta;
    close(term(&once), share);
    close(
        term(&world(json!([discounted(-2), SPELL]), json!([SPELL]))),
        2.0 * share,
    );
    // A price hike counts against, as it does in hand.
    close(
        term(&world(json!([discounted(1), SPELL]), json!([SPELL]))),
        -share,
    );
}

#[test]
fn r5455000_a_radiant_mark_and_a_discount_on_one_card_sum() {
    let state = world(
        json!([{ "def": SPELL, "radiant": true, "costMod": -1 }, SPELL]),
        json!([SPELL]),
    );
    assert!(term(&state) > 0.0, "a marked and discounted library card reads");
    close(
        term(&state),
        AI_EVAL.library_marks * (AI_EVAL.radiant_in_hand + AI_EVAL.hand_cost_delta),
    );
}

#[test]
fn r5455000_a_library_card_with_no_record_is_never_read() {
    let mut state = world(json!([radiant(), discounted(-1), SPELL]), json!([SPELL]));
    for card in state.players[AI].library.iter_mut() {
        card.known_as = None;
    }
    close(term(&state), 0.0);
}

#[test]
fn r5455000_a_card_whose_record_shows_it_radiant_reads_zero() {
    let mut state = world(json!([radiant(), SPELL]), json!([SPELL]));
    let known = state.players[AI].library[0]
        .known_as
        .as_mut()
        .expect("a record of the library card");
    known.radiant = true;
    close(term(&state), 0.0);
}

#[test]
fn r5455000_redact_leaves_the_term_nothing_to_read() {
    let state = world(json!([radiant(), discounted(-1), SPELL]), json!([SPELL]));
    assert!(term(&state) > 0.0, "the true state's marks read");
    close(term(&redact(&state, AI)), 0.0);
}

#[test]
fn r5455000_marks_and_discounts_on_the_opponents_library_change_nothing() {
    let marked = world(json!([SPELL]), json!([radiant(), discounted(-1), SPELL]));
    let plain = world(json!([SPELL]), json!([SPELL, SPELL, SPELL]));
    assert_eq!(
        evaluate(&marked, AI, NextSwing::Enemy, &AI_EVAL),
        evaluate(&plain, AI, NextSwing::Enemy, &AI_EVAL)
    );
}

#[test]
fn r5455000_greedy_eval_reads_no_marks() {
    assert_eq!(GREEDY_EVAL.library_marks, 0.0);
    let marked = world(json!([radiant(), discounted(-1), SPELL]), json!([SPELL]));
    let plain = world(json!([SPELL, SPELL, SPELL]), json!([SPELL]));
    assert_eq!(
        evaluate(&marked, AI, NextSwing::Enemy, &GREEDY_EVAL),
        evaluate(&plain, AI, NextSwing::Enemy, &GREEDY_EVAL)
    );
}

#[test]
fn r5455000_selective_breeding_marks_what_the_evaluation_then_counts() {
    register_cards();
    let mut s = scenario(json!({
        "seed": "r5455000-cast",
        "p1": { "hand": [BREEDING], "library": vec![SPELL; 10] },
    }));
    s.play(BREEDING, json!({}));
    let state = s.state();
    let marked = state.players[AI]
        .library
        .iter()
        .filter(|card| card.radiant && card.known_as.as_ref().is_some_and(|known| !known.radiant))
        .count();
    assert!(marked >= 1, "Breeding's 50% marked none of 10 cards");
    assert!(term(state) > 0.0, "Breeding's marks read");
    close(
        term(state),
        marked as f64 * AI_EVAL.library_marks * AI_EVAL.radiant_in_hand,
    );
}

#[test]
fn r5455000_the_ai_casts_selective_breeding_over_a_two_drop_when_its_deck_is_three_drops() {
    assert_eq!(picks(json!(vec![THREE_DROP; 10])), (SEEDS, 0));
}

#[test]
fn r5455000_the_ai_plays_the_two_drop_when_its_deck_is_spells() {
    assert_eq!(picks(json!(vec![SPELL; 10])), (0, SEEDS));
}
