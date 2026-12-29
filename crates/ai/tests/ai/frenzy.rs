//! R10098000: `AI_EVAL.keyword.frenzy` prices Frenzy (R3543003) as every other keyword. No board here has a
//! Taunt, past which the walk reads a Frenzy attacker's extra swing (R4402000).
//!
//! The cards: Mr. Vanilla 4/4, Tmack Trav (Frenzy on both faces) and Vox (Frenzy on its Radiant face alone).

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, act, close, register_cards, unit};

const VANILLA: &str = "core-008";
const TMACK: &str = "stinkyscape-094";
const VOX: &str = "vainglorious-067";

/// The weight as screened, whatever AI_EVAL holds, so these tests pin the term, not its tuning.
const PRICED: EvalWeights = weighing(0.5);
const UNPRICED: EvalWeights = weighing(0.0);

const fn weighing(frenzy: f64) -> EvalWeights {
    EvalWeights {
        keyword: KeywordWeights {
            frenzy,
            ..AI_EVAL.keyword
        },
        ..AI_EVAL
    }
}

fn board(p1: Value, p2: Value) -> GameState {
    register_cards();
    scenario(json!({ "seed": "ai-frenzy", "p1": p1, "p2": p2 }))
        .state()
        .clone()
}

/// `state` with Frenzy granted to `player`'s first Unit.
fn frenzied(state: &GameState, player: PlayerId) -> GameState {
    let mut out = state.clone();
    let id = active_units_of(&out, player)[0].id.clone();
    find_instance_mut(&mut out, &id)
        .expect("the unit")
        .granted_keywords
        .push(Keyword::Frenzy);
    out
}

fn even() -> GameState {
    board(json!({ "field": [VANILLA] }), json!({ "field": [VANILLA] }))
}

fn worth(state: &GameState, def_id: &str, w: &EvalWeights) -> f64 {
    unit_worth(state, unit(state, AI, def_id), w, Prices::NONE)
}

fn scored(state: &GameState, w: &EvalWeights) -> f64 {
    evaluate(state, AI, NextSwing::Enemy, w)
}

/// What the weight adds to the AI's score of `state`.
fn added(state: &GameState) -> f64 {
    scored(state, &PRICED) - scored(state, &UNPRICED)
}

#[test]
fn r10098000_the_table_names_frenzy_and_the_frozen_baseline_gives_it_nothing() {
    assert_eq!(
        AI_EVAL.keyword.of(KeywordKind::Frenzy),
        Some(AI_EVAL.keyword.frenzy)
    );
    assert_eq!(PRICED.keyword.of(KeywordKind::Frenzy), Some(0.5));
    assert_eq!(GREEDY_EVAL.keyword.of(KeywordKind::Frenzy), Some(0.0));
    let plain = even();
    assert_eq!(
        worth(&frenzied(&plain, AI), VANILLA, &GREEDY_EVAL),
        worth(&plain, VANILLA, &GREEDY_EVAL)
    );
}

#[test]
fn r10098000_a_frenzy_unit_is_worth_the_weight_more_than_the_same_body() {
    let plain = even();
    let own = frenzied(&plain, AI);
    close(
        worth(&own, VANILLA, &PRICED) - worth(&plain, VANILLA, &PRICED),
        PRICED.keyword.frenzy,
    );
    close(worth(&own, VANILLA, &UNPRICED), worth(&plain, VANILLA, &UNPRICED));
    // Printed.
    let trav = board(json!({ "field": [TMACK] }), json!({}));
    close(
        worth(&trav, TMACK, &PRICED) - worth(&trav, TMACK, &UNPRICED),
        PRICED.keyword.frenzy,
    );
}

#[test]
fn r10098000_the_evaluation_counts_an_own_frenzy_unit_up_and_an_enemy_one_down() {
    let state = even();
    close(added(&state), 0.0);
    close(added(&frenzied(&state, AI)), PRICED.keyword.frenzy);
    close(added(&frenzied(&state, HUMAN)), -PRICED.keyword.frenzy);
}

#[test]
fn r10098000_losing_the_plain_body_beats_losing_the_frenzy_one() {
    // The AI has kept one 4/4 of two: the Frenzy one, or the plain one.
    let kept_plain = even();
    let kept_frenzy = frenzied(&kept_plain, AI);
    assert!(scored(&kept_frenzy, &PRICED) > scored(&kept_plain, &PRICED));
    close(scored(&kept_frenzy, &UNPRICED), scored(&kept_plain, &UNPRICED));
}

#[test]
fn r10098000_an_even_trade_costs_the_weight_more_when_the_own_unit_has_frenzy() {
    // The AI's Mr. Vanilla attacks the enemy's: both die.
    let traded = |state: &GameState, w: &EvalWeights| {
        let after = act(
            state,
            AI,
            ActionBody::Attack {
                attacker_id: unit(state, AI, VANILLA).id.clone(),
                target_id: unit(state, HUMAN, VANILLA).id.clone(),
            },
        );
        assert!(active_units_of(&after, AI).is_empty() && active_units_of(&after, HUMAN).is_empty());
        scored(&after, w) - scored(state, w)
    };
    let plain = even();
    let shift = |state: &GameState| traded(state, &PRICED) - traded(state, &UNPRICED);
    close(shift(&plain), 0.0);
    close(shift(&frenzied(&plain, AI)), -PRICED.keyword.frenzy);
    close(shift(&frenzied(&plain, HUMAN)), PRICED.keyword.frenzy);
}

#[test]
fn r10098000_a_held_card_counts_only_a_frenzy_its_printed_face_lacks() {
    let held = |card: Value| added(&board(json!({ "hand": [card] }), json!({})));
    close(held(json!(TMACK)), 0.0);
    close(held(json!({ "def": TMACK, "radiant": true })), 0.0);
    close(held(json!(VOX)), 0.0);
    close(
        held(json!({ "def": VOX, "radiant": true })),
        PRICED.radiant_face_share * PRICED.keyword.frenzy,
    );
}
