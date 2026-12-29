//! §10.7's judge (R9991000): `evaluate`, asked by every card that ranks, picks or plays for a player, and
//! `decide`, asked for each action of a turn the autopilot plays (R1183003).

use jackioh_engine::subsystems::Judge;
use jackioh_engine::{ActionBody, GameState, PlayerId, Rng};

use crate::config::{
    AI_EVAL, AUTOPILOT_BUDGET, AUTOPILOT_NODES_HALVED_AFTER, AUTOPILOT_SEED, JUDGE_ANSWER_NODES,
};
use crate::decide::decide;
use crate::evaluate::{NextSwing, Prices, evaluate};
use crate::simulate::{create_node_counter, own_prompt_score};
use crate::types::{AiOptions, SearchBudget};

/// Hands the engine this crate's judge; `jackioh_cards::register_all()` calls it.
pub fn register_judge() {
    jackioh_engine::subsystems::register_judge(Judge {
        value: judged_value,
        next_action: autopilot_action,
    });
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

/// R1183003: the budget of the autopilot's next search after `taken` actions of its turn, so that one turn, which
/// one `reduce` plays, stays short however many it takes.
pub fn autopilot_budget(taken: i32) -> SearchBudget {
    let share = 1 + usize::try_from(taken).unwrap_or(0) / AUTOPILOT_NODES_HALVED_AFTER;
    SearchBudget {
        nodes: AUTOPILOT_BUDGET.nodes / share,
        lethal_nodes: AUTOPILOT_BUDGET.lethal_nodes / share,
        ..AUTOPILOT_BUDGET
    }
}

/// R1183003: `decide` on a stream of its own, never the game's (R1714000), so the same position plays the same.
pub fn autopilot_action(state: &GameState, seat: PlayerId) -> Option<ActionBody> {
    let taken = state.players[seat].autopilot.map_or(0, |status| status.actions);
    let mut options = AiOptions::with_budget(Rng::new(AUTOPILOT_SEED, 0), autopilot_budget(taken));
    decide(state, seat, &mut options).map(|decision| decision.action)
}
