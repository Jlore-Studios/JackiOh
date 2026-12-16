//! The two baselines the quality gates measure the AI against (SURFACE §9): SPEC §10.7's random
//! policy, and a one-ply greedy player that sees exactly what the AI sees (R185).

use jackioh_engine::{ActionBody, GameState, PlayerId, Rng, mulligan_prompt_for, subsystems};

use crate::candidates::candidate_actions;
use crate::config::{GREEDY_EVAL, GREEDY_MULLIGAN};
use crate::determinize::{DeterminizeOptions, determinize};
use crate::evaluate::{NextSwing, Prices, evaluate};
use crate::mulligan::mulligan_keep;
use crate::observe::{ai_to_act, redact, unanswered_draw_offer};
use crate::simulate::{create_tally_counter, one_ply_step};
use crate::types::NodeCounter;

/// §10.7's random policy for `seat` (`subsystems::choose_action` with AI_SKIPPED_ACTIONS, its default
/// skip set).
pub fn random_action(state: &GameState, seat: PlayerId, rng: &mut Rng) -> Option<ActionBody> {
    subsystems::choose_action(state, seat, rng)
}

/// One-ply greedy on one determinization of redact(state, seat): mulligan → mulligan_keep; draw offer →
/// decline; else the candidate (not endTurn) with the highest `evaluate` (frozen GREEDY_EVAL weights) after
/// `simulate_first_answers`, or endTurn when none beats standing still. `None` if !ai_to_act.
pub fn greedy_action(state: &GameState, seat: PlayerId, rng: &mut Rng) -> Option<ActionBody> {
    greedy_action_counted(state, seat, rng, &create_tally_counter())
}

/// R7672000: `greedy_action`, counting each panic its one-ply probes caught on `tally`; a panicking probe is
/// still skipped, so it picks and draws as `greedy_action` does.
pub fn greedy_action_counted(
    state: &GameState,
    seat: PlayerId,
    rng: &mut Rng,
    tally: &dyn NodeCounter,
) -> Option<ActionBody> {
    if !ai_to_act(state, seat) {
        return None;
    }

    let public = redact(state, seat);
    if unanswered_draw_offer(&public, seat) {
        return Some(ActionBody::AnswerDraw { accept: false });
    }
    if public.pending.is_none() && mulligan_prompt_for(&public, seat).is_some() {
        return Some(ActionBody::Mulligan {
            keep: mulligan_keep(&public, seat, GREEDY_MULLIGAN.keep_max_cost),
        });
    }

    // The only draws greedy takes from its rng: one determinization per decision. R762's shown-cost match
    // stays off: the gates were fixed on this sampler.
    let det = determinize(
        &public,
        seat,
        rng,
        DeterminizeOptions {
            match_shown_cost: Some(false),
        },
    );
    let candidates = candidate_actions(&det, seat, Prices::NONE);
    if candidates.is_empty() {
        return None;
    }
    if candidates.len() == 1 {
        return candidates.into_iter().next();
    }

    let answering = det
        .pending
        .as_ref()
        .is_some_and(|pending| pending.player_id == seat);
    // Each candidate gets one simulation, the other seat's prompts answered first-legal
    // (`simulate_first_answers`), on its own counter that pays its surcharge (R4799000).
    let mut best: Option<ActionBody> = None;
    let mut best_score = f64::NEG_INFINITY;
    for action in &candidates {
        if matches!(action, ActionBody::EndTurn) {
            continue;
        }
        let Some(Ok(next)) = one_ply_step(&det, seat, action, tally) else {
            continue;
        };
        let score = evaluate(&next, seat, NextSwing::Enemy, &GREEDY_EVAL);
        // Strictly greater, so a tie keeps the earlier candidate in move order.
        if score > best_score {
            best = Some(action.clone());
            best_score = score;
        }
    }

    if answering {
        return best.or_else(|| candidates.first().cloned());
    }

    let Some(end_turn) = candidates
        .iter()
        .find(|action| matches!(action, ActionBody::EndTurn))
        .cloned()
    else {
        return best.or_else(|| candidates.first().cloned());
    };
    if best.is_some() && best_score > evaluate(&det, seat, NextSwing::Enemy, &GREEDY_EVAL) {
        return best;
    }
    Some(end_turn)
}
