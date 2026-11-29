//! R5413000: the AI counts the infinite mana a card on a side's field will give it. S+ #56 Impact
//! Reactor, a (3) GIGA Field Spell, "Cry: Overload (2). Dormant for 2 turns. When this awakens: Gain
//! infinite mana", is the one card whose flags hold `infinite_mana` (R3548004). `material` adds
//! `AI_EVAL.infinite_mana` × `next_turn_mana` × the crystals the card frees its side (the hand's cost
//! above the side's maximum mana, an enemy's hand read by its size alone, R185, never below
//! `AI_INFINITE_MANA_MIN_FREED`) × the card's nearness to waking (R2380000's shares), the freed crystals
//! read once at the decision's root.
//!
//! The stand-ins: a textless (9) 1/1 in each library, so no draw is a play; a textless (7) Spell; a (4)
//! 4/4; a (1) 1/1; and a textless (3) Field Spell in the Reactor's place for the greedy baseline.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, act, close, decision_prices_at, register_cards};

const REACTOR: &str = "stinkyscapeplus-056";
const INERT: &str = "stand-in (9) 1/1";
const SEVEN: &str = "stand-in (7) Spell";
const FOUR: &str = "stand-in (4) 4/4";
const ONE: &str = "stand-in (1) 1/1";
const LIBRARY: [&str; 4] = [INERT; 4];
/// A textless Field Spell at the Reactor's cost, in its place for the greedy baseline.
const FIELD_SPELL: &str = "stand-in (3) Field Spell";
/// The decisions each scene takes, one stream each.
const SEEDS: usize = 6;
/// The AI's weights with R5413000's term off.
const OFF: EvalWeights = EvalWeights {
    infinite_mana: 0.0,
    ..AI_EVAL
};

/// The AI's turn 9 with 4 crystals, `hand` and `backrow`; the human's `enemy_backrow` and
/// `enemy_hand`; a library of inert 9-drops on each side.
fn board(hand: Value, backrow: Value, enemy_backrow: Value, enemy_hand: Value) -> GameState {
    register_cards();
    scenario(json!({
        "seed": "ai-infinite-mana",
        "active": "p1",
        "turn": 9,
        "p1": { "hand": hand, "mana": 4, "backrow": backrow, "library": LIBRARY },
        "p2": { "hand": enemy_hand, "backrow": enemy_backrow, "library": LIBRARY },
    }))
    .state()
    .clone()
}

/// How many of `SEEDS` decisions of the AI's on `state` play the Reactor in its hand.
fn reactor_plays(state: &GameState) -> usize {
    let reactor = state.players[AI]
        .hand
        .iter()
        .find(|card| card.def_id == REACTOR)
        .expect("a Reactor in hand")
        .id
        .clone();
    (0..SEEDS)
        .filter(|seed| {
            let mut options = AiOptions::with_budget(create_rng(&format!("r5413000-{seed}"), 0), AI_BUDGET);
            let decision = decide(state, AI, &mut options).expect("a decision");
            assert_ne!(
                decision.reason,
                DecisionReason::Fallback,
                "a fallback on seed {seed}"
            );
            assert_eq!(
                decision.stats.sim_panics, 0,
                "a simulation panicked on seed {seed}"
            );
            matches!(&decision.action, ActionBody::Play { instance_id, .. } if *instance_id == reactor)
        })
        .count()
}

/// `count` copies of `def`, as a hand.
fn copies(def: &str, count: usize) -> Value {
    json!(vec![def; count])
}

/// The term R5413000 adds to the AI's score on `state`: its `evaluate` less the same with `infinite_mana` off.
fn term(state: &GameState, seat: PlayerId) -> f64 {
    evaluate(state, seat, NextSwing::Enemy, &AI_EVAL) - evaluate(state, seat, NextSwing::Enemy, &OFF)
}

/// `term` for the AI under the decision's `prices`.
fn priced_term(state: &GameState, prices: &Prices) -> f64 {
    evaluate_priced(state, AI, NextSwing::Enemy, &AI_EVAL, prices)
        - evaluate_priced(state, AI, NextSwing::Enemy, &OFF, prices)
}

/// A Reactor anchored in backrow lane 1 with `slumber`: `{ "turns": n }` Dormant for n more turns, `{}`
/// Dormant with no countdown, `null` awake.
fn reactor(slumber: Value) -> Value {
    json!({ "def": REACTOR, "lane": 1, "slumber": slumber })
}

/// `player`'s maximum mana, which the freed crystals are read above.
fn max_of(state: &GameState, player: PlayerId) -> f64 {
    f64::from(state.players[player].mana.max)
}

#[test]
fn r5413000_the_ai_sets_an_impact_reactor_down_over_a_4_drop_when_its_hand_costs_far_above_its_mana() {
    // 21 crystals of 7-drops it cannot cast, and a 4/4 it can, which `main`'s AI plays on every seed.
    let state = board(
        json!([REACTOR, FOUR, SEVEN, SEVEN, SEVEN]),
        json!([]),
        json!([]),
        json!([ONE]),
    );
    assert_eq!(reactor_plays(&state), SEEDS);
}

#[test]
fn r5413000_the_ai_keeps_an_impact_reactor_when_its_hand_frees_little() {
    // Beside it the hand costs 4, the AI's own mana, so the Reactor reads as freeing the floor's 2
    // crystals, two turns off.
    let state = board(json!([REACTOR, FOUR]), json!([]), json!([]), json!([ONE]));
    assert_eq!(reactor_plays(&state), 0);
}

#[test]
fn r5413000_an_enemy_dormant_reactor_lowers_the_score_by_its_hand_size_alone() {
    let w = AI_EVAL.infinite_mana;
    let share = AI_EVAL.slumber_turn_share;
    let enemy = |hand: Value| {
        board(
            json!([ONE]),
            json!([]),
            json!([reactor(json!({ "turns": 2 }))]),
            hand,
        )
    };
    let fives = [copies(ONE, 5), copies(SEVEN, 5), copies(FOUR, 5)];
    let first = enemy(fives[0].clone());
    let enemy_max = max_of(&first, HUMAN);
    let expected = -w
        * AI_EVAL.next_turn_mana
        * (5.0 * AI_EVAL.opponent_hand_cost - enemy_max).max(AI_INFINITE_MANA_MIN_FREED)
        * share
        * share;
    assert!(expected < 0.0, "{expected}");
    for hand in fives {
        let state = enemy(hand.clone());
        close(term(&state, AI), expected);
        // The AI's own view: the hidden hand is placeholders, and the price is the same.
        close(term(&redact(&state, AI), AI), expected);
    }
    let six = enemy(copies(ONE, 6));
    assert!(term(&six, AI) < expected, "{} vs {expected}", term(&six, AI));
}

#[test]
fn r5413000_a_reactor_one_dormant_turn_from_waking_counts_more_than_one_just_played() {
    let w = AI_EVAL.infinite_mana;
    let share = AI_EVAL.slumber_turn_share;
    let own = |slumber: Value| {
        board(
            copies(SEVEN, 3),
            json!([reactor(slumber)]),
            json!([]),
            json!([ONE]),
        )
    };
    let max = max_of(&own(Value::Null), AI);
    let whole = w * AI_EVAL.next_turn_mana * (21.0 - max);
    let just_played = term(&own(json!({ "turns": 2 })), AI);
    let one_turn = term(&own(json!({ "turns": 1 })), AI);
    let awake = term(&own(Value::Null), AI);
    close(just_played, whole * share * share);
    close(one_turn, whole * share);
    close(awake, whole);
    assert!(0.0 < just_played && just_played < one_turn && one_turn < awake);
    close(term(&own(json!({})), AI), whole * AI_EVAL.slumber_waiting_share);
}

#[test]
fn r5413000_the_seats_own_hand_is_read_card_by_card_and_an_empty_one_is_floored() {
    let share = AI_EVAL.slumber_turn_share;
    let per = AI_EVAL.infinite_mana * AI_EVAL.next_turn_mana * share * share;
    let own = |hand: Value| {
        board(
            hand,
            json!([reactor(json!({ "turns": 2 }))]),
            json!([]),
            json!([ONE]),
        )
    };
    close(
        term(&own(json!([SEVEN, SEVEN])), AI) - term(&own(json!([SEVEN])), AI),
        7.0 * per,
    );
    for hand in [json!([]), json!([ONE, ONE])] {
        close(term(&own(hand), AI), AI_INFINITE_MANA_MIN_FREED * per);
    }
    // A second Reactor in hand frees nothing: it is the card that frees the others.
    let state = own(json!([REACTOR, SEVEN, SEVEN]));
    close(
        infinite_mana_freed(&state, AI, AI, &AI_EVAL),
        14.0 - max_of(&state, AI),
    );
}

#[test]
fn r5413000_a_decision_reads_the_freed_crystals_once_at_its_root() {
    let state = board(
        json!([FOUR, SEVEN, SEVEN]),
        json!([reactor(Value::Null)]),
        json!([]),
        json!([ONE]),
    );
    let prices = decision_prices_at(&state, AI);
    assert_eq!(prices.infinite_freed_of(AI), Some(18.0 - max_of(&state, AI)));
    assert_eq!(
        prices.infinite_freed_of(HUMAN),
        Some((AI_EVAL.opponent_hand_cost - max_of(&state, HUMAN)).max(AI_INFINITE_MANA_MIN_FREED))
    );
    assert_eq!(Prices::NONE.infinite_freed_of(AI), None);
    let four = state.players[AI]
        .hand
        .iter()
        .find(|card| card.def_id == FOUR)
        .expect("the 4/4 in hand")
        .id
        .clone();
    let play = legal_actions(&state, AI)
        .into_iter()
        .find(|action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == four))
        .expect("the 4/4 is playable");
    let after = act(&state, AI, &play);
    // The line's own play moves nothing the decision priced, though the hand it leaves costs less.
    close(priced_term(&after, &prices), priced_term(&state, &prices));
    assert!(
        term(&after, AI) < term(&state, AI),
        "{} vs {}",
        term(&after, AI),
        term(&state, AI)
    );
}

#[test]
fn r5413000_greedy_eval_ignores_an_infinite_mana_card() {
    assert_eq!(GREEDY_EVAL.infinite_mana, 0.0);
    for slumber in [
        json!({ "turns": 2 }),
        json!({ "turns": 1 }),
        Value::Null,
        json!({}),
    ] {
        let with = board(
            copies(SEVEN, 3),
            json!([reactor(slumber.clone())]),
            json!([]),
            json!([ONE]),
        );
        let without = board(
            copies(SEVEN, 3),
            json!([{ "def": FIELD_SPELL, "lane": 1 }]),
            json!([]),
            json!([ONE]),
        );
        close(
            evaluate(&with, AI, NextSwing::Enemy, &GREEDY_EVAL),
            evaluate(&without, AI, NextSwing::Enemy, &GREEDY_EVAL),
        );
        assert!(term(&with, AI) > 0.0, "slumber {slumber}");
    }
}
