//! Cards a play hands the AI below their printed cost (issue #7321). R7320001: an own hand card's set cost
//! (`costOverride`) moves its price by `AI_EVAL.hand_cost_delta` a crystal, as a `costMod` does (`price_shift`).
//! R7321001: the beam ranks a child whose step handed the seat such a card at the better of holding it and
//! playing it at once, whatever card made it, so Core #99 Craft a Card's fused card at (0) and S #4 Olivian
//! Expanse's Terminus card from an empty deck are played on rather than cut a step in.
//!
//! Every board is a turn-9 `scenario()` with the AI as p1 on 4 crystals; p2 holds three cards and fields a
//! 3/3 Rush First Strike and a 6/6, so the AI's units have something to fear.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, close, register_cards};

const CRAFT: &str = "core-099";
const OLIVIAN: &str = "stinkyscape-004";
/// A 4-cost 7/7 with Armor 7: printed 4, nothing in its text reads its cost.
const SEVEN: &str = "core-025";
/// Core #100 Ceaseless Void: printed far past `hand_cost_cap`.
const VOID: &str = "core-100";
const INERT: &str = "stand-in (9) 1/1";
const TWO_THREE: &str = "stand-in (2) 3/3";
const TWO_TWO: &str = "stand-in (2) 2/2";
const ONE_TWO: &str = "stand-in (1) 2/2";

fn library() -> Value {
    json!([INERT, INERT, INERT, INERT, INERT, INERT])
}

fn board(seed: &str, hand: &[&str], library: Value) -> GameState {
    register_cards();
    scenario(json!({
        "seed": seed, "active": AI, "turn": 9,
        "p1": { "hand": hand, "mana": 4, "library": library },
        "p2": {
            "hand": ["core-011", "core-005", "core-008"],
            "field": ["core-011", "stand-in (3) 6/6"],
            "library": [INERT, INERT, INERT],
        },
    }))
    .state()
    .clone()
}

/// The def ids of the AI's turn's plays from its starting hand, and how many plays of cards it did not hold.
fn turn_plays(start: &GameState, seed: &str) -> (Vec<String>, usize) {
    let mut options = AiOptions::with_budget(create_rng(seed, 0), AI_BUDGET);
    let turn = play_ai_turn(start, AI, &mut options);
    let mut held = Vec::new();
    let mut new = 0;
    for decision in &turn.decisions {
        if let ActionBody::Play { instance_id, .. } = &decision.action {
            match start.players[AI].hand.iter().find(|card| card.id == *instance_id) {
                Some(card) => held.push(card.def_id.clone()),
                None => new += 1,
            }
        }
    }
    (held, new)
}

mod a_set_cost_is_priced_in_hand_r7320001 {
    use super::*;

    fn with_set_cost(state: &GameState, cost: Option<i32>) -> GameState {
        let mut next = state.clone();
        next.players[AI].hand[0].cost_override = cost;
        next
    }

    fn gain(state: &GameState, cost: i32, w: &EvalWeights) -> f64 {
        evaluate(&with_set_cost(state, Some(cost)), AI, NextSwing::Enemy, w)
            - evaluate(&with_set_cost(state, None), AI, NextSwing::Enemy, w)
    }

    #[test]
    fn r7320001_a_card_set_below_its_printed_cost_reads_cheaper_by_the_cost_mod_weight() {
        let state = board("r7320001-hand", &[SEVEN], library());
        let delta = AI_EVAL.hand_cost_delta;
        close(gain(&state, 0, &AI_EVAL), delta * 4.0);
        close(gain(&state, 3, &AI_EVAL), delta);
        close(gain(&state, 4, &AI_EVAL), 0.0);
        // Set above its printed cost, it reads dearer, within the cap.
        close(gain(&state, 6, &AI_EVAL), -delta * 2.0);
        close(gain(&state, 9, &AI_EVAL), -delta * (AI_EVAL.hand_cost_cap - 4.0));
        // A `costMod` on top still counts as before.
        let mut modded = with_set_cost(&state, Some(0));
        modded.players[AI].hand[0].cost_mod = 1;
        close(
            evaluate(&modded, AI, NextSwing::Enemy, &AI_EVAL)
                - evaluate(&with_set_cost(&state, None), AI, NextSwing::Enemy, &AI_EVAL),
            delta * 3.0,
        );
    }

    #[test]
    fn r7320001_a_set_cost_counts_within_the_hand_cost_cap_and_never_in_the_greedy_baseline() {
        let void = board("r7320001-void", &[VOID], library());
        let printed = printed_cost(&void, &void.players[AI].hand[0]);
        assert!(f64::from(printed) > AI_EVAL.hand_cost_cap, "{printed}");
        close(
            gain(&void, 0, &AI_EVAL),
            AI_EVAL.hand_cost_delta * AI_EVAL.hand_cost_cap,
        );
        let seven = board("r7320001-greedy", &[SEVEN], library());
        close(gain(&seven, 0, &GREEDY_EVAL), 0.0);
    }

    /// S #4 Olivian Expanse's Discover can hand Core #100 Ceaseless Void, printed (100), at (0) from an empty
    /// deck. Read past the cap, the set cost priced it 50 over its printed price held, more than a free 10/10 is
    /// worth on the field, so the AI kept it in hand while the enemy's board was empty or small.
    #[test]
    fn r7320001_a_card_set_to_zero_far_past_the_cap_is_played_rather_than_hoarded() {
        register_cards();
        for (name, field) in [("empty", json!([])), ("small", json!([TWO_TWO]))] {
            let mut start = scenario(json!({
                "seed": format!("r7320001-void-{name}"), "active": AI, "turn": 9,
                "p1": { "hand": [VOID], "mana": 4, "library": library() },
                "p2": { "hand": ["core-011", "core-005", "core-008"], "field": field, "library": [INERT, INERT, INERT] },
            }))
            .state()
            .clone();
            start.players[AI].hand[0].cost_override = Some(0);
            for decision in 1..=2 {
                let seed = format!("r7320001-void-{name}-{decision}");
                let (held, _) = turn_plays(&start, &seed);
                assert!(held.iter().any(|id| id == VOID), "{seed}: {held:?}");
            }
        }
    }
}

mod a_card_handed_below_its_printed_cost_is_played_on_r7321001 {
    use super::*;

    #[test]
    fn r7321001_the_ai_casts_craft_a_card_over_two_units_and_plays_the_fused_card() {
        let start = board(
            "r7321001-craft",
            &[CRAFT, TWO_THREE, TWO_THREE, ONE_TWO],
            library(),
        );
        for seed in ["r7321001-craft-1", "r7321001-craft-2"] {
            let (held, new) = turn_plays(&start, seed);
            assert_eq!(held.first().map(String::as_str), Some(CRAFT), "{seed}: {held:?}");
            assert_eq!(new, 1, "{seed}: the fused card is played: {held:?}");
        }
    }

    #[test]
    fn r7321001_a_beam_one_line_wide_plays_on_from_craft_a_card_past_its_discovers() {
        let start = board(
            "r7321001-craft",
            &[CRAFT, TWO_THREE, TWO_THREE, ONE_TWO],
            library(),
        );
        let craft = start.players[AI].hand[0].id.clone();
        let held: Vec<String> = start.players[AI]
            .hand
            .iter()
            .map(|card| card.id.clone())
            .collect();
        let narrow = SearchBudget {
            beam_width: 1,
            ..AI_BUDGET
        };
        let counter = create_node_counter(AI_BUDGET.nodes, None);
        let lines = beam_search(&start, AI, &counter, narrow, Prices::NONE);
        let plays_the_fused_card = |line: &Line| {
            matches!(line.actions.first(), Some(ActionBody::Play { instance_id, .. }) if *instance_id == craft)
                && line.actions.iter().skip(1).any(
                    |action| matches!(action, ActionBody::Play { instance_id, .. } if !held.contains(instance_id)),
                )
        };
        assert!(
            lines.iter().any(plays_the_fused_card),
            "{:?}",
            lines
                .iter()
                .map(|line| line.actions.iter().map(action_key).collect::<Vec<_>>())
                .collect::<Vec<_>>()
        );
    }

    /// Four deals, two decisions each: ranked held, the cast was cut in three of the eight. The Terminus card
    /// it picks may be held for a later turn: the cast is what the width cut.
    #[test]
    fn r7321001_the_ai_casts_olivian_expanse_from_an_empty_deck_over_two_units() {
        for deal in 2..=5 {
            let board_seed = format!("r7321001-olivian-{deal}");
            let start = board(&board_seed, &[OLIVIAN, TWO_THREE, TWO_TWO], json!([]));
            for decision in 1..=2 {
                let seed = format!("{board_seed}-{decision}");
                let (held, _) = turn_plays(&start, &seed);
                assert_eq!(
                    held.first().map(String::as_str),
                    Some(OLIVIAN),
                    "{seed}: {held:?}"
                );
            }
        }
    }

    #[test]
    fn r7321001_the_ai_holds_olivian_expanse_while_its_terminus_card_costs_its_printed_four() {
        let start = board("r7321001-olivian-held", &[OLIVIAN, TWO_THREE, TWO_TWO], library());
        for seed in ["r7321001-olivian-held-1", "r7321001-olivian-held-2"] {
            let (held, new) = turn_plays(&start, seed);
            assert!(!held.iter().any(|id| id == OLIVIAN), "{seed}: {held:?}");
            assert_eq!(new, 0, "{seed}: {held:?}");
        }
    }
}
