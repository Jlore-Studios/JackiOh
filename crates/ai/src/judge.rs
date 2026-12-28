//! The AI's side of §10.7's judge (R9991000): what a position is worth, asked by every card that ranks, picks or
//! plays for a player. The one place that opinion is coded: it is `evaluate`, the eval the search itself reads,
//! so a better `evaluate` makes the practice AI and those cards better in one change.

use jackioh_engine::subsystems::Judge;
use jackioh_engine::{GameState, PlayerId};

use crate::config::{AI_EVAL, JUDGE_ANSWER_NODES};
use crate::evaluate::{NextSwing, Prices, evaluate};
use crate::simulate::{create_node_counter, own_prompt_score};

/// Hands the engine this crate's judge; `jackioh_cards::register_all()` calls it.
pub fn register_judge() {
    jackioh_engine::subsystems::register_judge(Judge { value: judged_value });
}

/// How good `state` is for `seat`, with the enemy to swing next. A question of `seat`'s own open there is
/// answered first as the search's beam reads one (`own_prompt_score`), so a card that asks (a Discover) is worth
/// what its answer gives.
pub fn judged_value(state: &GameState, seat: PlayerId) -> f64 {
    if state.pending.is_some() {
        let counter = create_node_counter(JUDGE_ANSWER_NODES, None);
        if let Some(score) = own_prompt_score(state, seat, &counter, Prices::NONE) {
            return score;
        }
    }
    evaluate(state, seat, NextSwing::Enemy, &AI_EVAL)
}
