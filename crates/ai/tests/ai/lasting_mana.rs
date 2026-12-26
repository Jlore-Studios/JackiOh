//! R9019000 (#9019): a side's lasting max mana (a crystal stolen, moved or gained, a raised cap) counted over
//! the refreshes the decision expects (`evaluate::lasting_crystals`).

use jackioh_ai::*;
use jackioh_engine::config::AI_DIFFICULTY;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, close, register_cards};

const LEECH: &str = "felinorsvshumans-152";
const DEVIL: &str = "vainglorious-190";
const THREE: &str = "stand-in (3) 3/3";
const WALL: &str = "stand-in (3) 1/6 Taunt";
const LIB: &str = "stand-in (3) 3/3";
const LIBRARY: [&str; 8] = [LIB; 8];
const CURSORS: u32 = 4;
/// The AI's turn 3, its second, below the cap: two refreshes still grow the maximum.
const EARLY: i32 = 3;
/// Its tenth turn, long at the cap.
const LATE: i32 = 19;

const UNREAD: EvalWeights = EvalWeights {
    lasting_max_mana: 0.0,
    ..AI_EVAL
};

fn board(turn: i32) -> GameState {
    register_cards();
    scenario(json!({
        "seed": "r9019000",
        "active": "p1",
        "turn": turn,
        "p1": { "hand": [LIB], "field": [THREE], "library": LIBRARY },
        "p2": { "hand": [LIB], "field": [THREE], "library": LIBRARY },
    }))
    .state()
    .clone()
}

fn over(turns: i32) -> Prices {
    Prices {
        stay_turns: Some(turns),
        ..Prices::default()
    }
}

fn eval(state: &GameState, seat: PlayerId, w: &EvalWeights, prices: &Prices) -> f64 {
    evaluate_priced(state, seat, NextSwing::Enemy, w, prices)
}

/// What the term adds to `seat`'s score.
fn adds(state: &GameState, seat: PlayerId, prices: &Prices) -> f64 {
    eval(state, seat, &AI_EVAL, prices) - eval(state, seat, &UNREAD, prices)
}

/// `AI_EVAL.lasting_max_mana` times each coming refresh's crystals at `stay_turn_share` of the one before.
fn worth(crystals: &[i32]) -> f64 {
    let share = AI_EVAL.stay_turn_share;
    let total: f64 = crystals
        .iter()
        .zip(0..)
        .map(|(crystal, ahead)| f64::from(*crystal) * share.powi(ahead))
        .sum();
    AI_EVAL.lasting_max_mana * total
}

/// `state` once the AI has stolen one crystal, as Mana Leech steals it.
fn stolen(state: &GameState) -> GameState {
    let mut after = state.clone();
    let moved = jackioh_engine::mana::move_some_mana_crystals_filled(&mut after, AI, HUMAN, 1, false);
    assert_eq!(moved, (1, 1));
    after
}

fn with(state: &GameState, change: impl FnOnce(&mut PlayerState)) -> GameState {
    let mut after = state.clone();
    change(&mut after.players[AI]);
    after
}

#[test]
fn r9019000_a_stolen_crystal_counts_for_the_thief_and_against_the_victim() {
    // The victim has started one turn at turn 3: 1 of 2, 2 of 3, 3 of 4, 4 of 5, then whole at the cap.
    for (turn, started, victim) in [(EARLY, 1, [-1, -1, -1, -1, 0]), (LATE, 9, [0, 0, 0, 0, 0])] {
        let before = board(turn);
        assert_eq!(before.players[HUMAN].turns_started, started, "turn {turn}");
        let after = stolen(&before);
        let prices = over(5);
        // The victim's side alone, off the thief's.
        let lone = with(&after, |side| side.stolen_mana_crystals = None);
        close(adds(&lone, HUMAN, &prices), worth(&victim));
        close(adds(&after, AI, &prices), worth(&[1; 5]) - worth(&victim));
        close(adds(&after, HUMAN, &prices), worth(&victim) - worth(&[1; 5]));
        assert!(eval(&after, AI, &AI_EVAL, &prices) > eval(&before, AI, &AI_EVAL, &prices));
        assert!(eval(&after, HUMAN, &AI_EVAL, &prices) < eval(&before, HUMAN, &AI_EVAL, &prices));
    }
}

#[test]
fn r9019000_a_crystal_is_worth_less_with_one_turn_left_than_with_ten() {
    let state = with(&board(LATE), |side| side.stolen_mana_crystals = Some(1));
    let one = adds(&state, AI, &over(1));
    close(one, AI_EVAL.lasting_max_mana);
    close(adds(&state, AI, &over(10)), worth(&[1; 10]));
    assert!(one < adds(&state, AI, &over(10)));
    close(adds(&state, AI, Prices::NONE), one);
}

#[test]
fn r9019000_a_raised_cap_and_a_lasting_offset_count_once_they_change_a_maximum() {
    let prices = over(5);
    // Two turns started: the raise shows from the fourth refresh, 6 then 7 against 5.
    let early = board(EARLY);
    assert_eq!(early.players[AI].turns_started, 2);
    let raised = |state: &GameState| with(state, |side| side.mana_cap_bonus = Some(2));
    close(adds(&raised(&early), AI, &prices), worth(&[0, 0, 0, 1, 2]));
    let late = board(LATE);
    close(adds(&raised(&late), AI, &prices), worth(&[2; 5]));
    for (offset, reads) in [
        (1, [1; 5]),
        (-1, [-1; 5]),
        (-MAX_MANA, [-MAX_MANA; 5]),
        (-9, [-MAX_MANA; 5]),
    ] {
        let state = with(&late, |side| side.mana.perm_mod = offset);
        close(adds(&state, AI, &prices), worth(&reads));
        close(adds(&state, HUMAN, &prices), -worth(&reads));
    }
}

#[test]
fn r9019000_no_changed_crystals_leaves_every_score_bit_identical() {
    for turn in [1, EARLY, LATE] {
        let state = board(turn);
        for seat in [AI, HUMAN] {
            for prices in [Prices::default(), over(1), over(10)] {
                assert_eq!(
                    eval(&state, seat, &AI_EVAL, &prices).to_bits(),
                    eval(&state, seat, &UNREAD, &prices).to_bits(),
                    "turn {turn}, {seat}"
                );
            }
        }
    }
    let state = stolen(&board(EARLY));
    let greedy = EvalWeights {
        max_mana_upkeep: 0.0,
        ..GREEDY_EVAL
    };
    assert_eq!(
        eval(&state, AI, &GREEDY_EVAL, &over(10)).to_bits(),
        eval(&state, AI, &greedy, &over(10)).to_bits()
    );
    assert_eq!(GREEDY_EVAL.lasting_max_mana, 0.0);
}

#[test]
fn r9019000_a_payday_loan_holder_scores_as_before() {
    register_cards();
    let mut s = scenario(json!({
        "seed": "r9019000-loan",
        "active": "p1",
        "turn": LATE,
        "p1": { "hand": [DEVIL, LIB], "library": LIBRARY },
        "p2": { "hand": [LIB], "library": LIBRARY },
    }));
    s.play(DEVIL, json!({ "modes": ["Payday Loan"] }));
    let loaned = s.state().clone();
    assert_ne!(loaned.players[AI].mana.perm_mod, 0);
    let thief = with(&loaned, |side| side.stolen_mana_crystals = Some(1));
    for state in [loaned, thief] {
        for seat in [AI, HUMAN] {
            for prices in [Prices::default(), over(10)] {
                assert_eq!(
                    eval(&state, seat, &AI_EVAL, &prices).to_bits(),
                    eval(&state, seat, &UNREAD, &prices).to_bits()
                );
            }
        }
    }
}

#[test]
fn r9019000_a_handicap_is_never_read() {
    for turn in [EARLY, LATE] {
        let plain = with(&board(turn), |side| {
            side.stolen_mana_crystals = Some(1);
            side.mana_cap_bonus = Some(2);
        });
        for handicap in [AI_DIFFICULTY.medium, AI_DIFFICULTY.hard] {
            let handed = with(&plain, |side| side.handicap = Some(handicap));
            close(adds(&handed, AI, &over(6)), adds(&plain, AI, &over(6)));
        }
    }
}

#[test]
fn r9019000_a_raised_cap_signs_apart() {
    let early = board(EARLY);
    let raised = with(&early, |side| side.mana_cap_bonus = Some(2));
    assert_eq!(
        jackioh_engine::mana::max_mana_for(&raised.players[AI]),
        jackioh_engine::mana::max_mana_for(&early.players[AI]),
        "the raise moves no maximum yet"
    );
    assert_ne!(search_signature(&early, AI), search_signature(&raised, AI));
}

/// The card each cursor's first play on Hard's handicap puts down, of `hand` with 3 crystals.
fn first_plays(hand: [&str; 2], life: i32, enemy: Value) -> Vec<Option<String>> {
    register_cards();
    let mut s = scenario(json!({
        "seed": "r9019000-hard",
        "active": "p1",
        "turn": EARLY,
        "p1": { "hand": hand, "mana": 3, "health": life, "library": LIBRARY },
        "p2": { "hand": [LIB, LIB], "field": enemy, "library": LIBRARY },
    }));
    s.state_mut().players[AI].handicap = Some(AI_DIFFICULTY.hard);
    let state = s.state();
    assert_eq!(jackioh_engine::mana::max_mana_for(&state.players[AI]), 3);
    (0..CURSORS)
        .map(|cursor| {
            let mut options = AiOptions::new(create_rng("r9019000-hard", cursor));
            let decision = decide(state, AI, &mut options).expect("the AI acts");
            let ActionBody::Play { instance_id, .. } = &decision.action else {
                return None;
            };
            let card = state.players[AI].hand.iter().find(|card| card.id == *instance_id);
            card.map(|card| card.def_id.clone())
        })
        .collect()
}

fn all(def_id: &str) -> Vec<Option<String>> {
    vec![Some(def_id.to_string()); CURSORS as usize]
}

#[test]
fn r9019000_hard_plays_mana_leech_early_over_a_vanilla_three_drop() {
    assert_eq!(first_plays([LEECH, THREE], 25, json!([])), all(LEECH));
}

#[test]
fn r9019000_a_board_that_must_be_answered_still_is() {
    assert_eq!(
        first_plays([LEECH, WALL], 4, json!(["stand-in (3) 5/3"])),
        all(WALL)
    );
}
