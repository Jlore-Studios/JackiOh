//! §10.7's judge (R9991000): `evaluate`, asked by every card that ranks, picks or plays for a player.

use jackioh_engine::subsystems::Judge;
use jackioh_engine::{GameState, PlayerId};

use crate::config::{AI_EVAL, JUDGE_ANSWER_NODES};
use crate::evaluate::{NextSwing, Prices, evaluate};
use crate::simulate::{create_node_counter, own_prompt_score};

/// Hands the engine this crate's judge; `jackioh_cards::register_all()` calls it.
pub fn register_judge() {
    jackioh_engine::subsystems::register_judge(Judge { value: judged_value });
}

/// `evaluate` with the enemy to swing next, `seat`'s own open question answered first as the search's beam does.
pub fn judged_value(state: &GameState, seat: PlayerId) -> f64 {
    if state.pending.is_some() {
        let counter = create_node_counter(JUDGE_ANSWER_NODES, None);
        if let Some(score) = own_prompt_score(state, seat, &counter, Prices::NONE) {
            return score;
        }
    }
    evaluate(state, seat, NextSwing::Enemy, &AI_EVAL)
}
