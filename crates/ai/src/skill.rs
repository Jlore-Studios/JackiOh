//! R747000 (SPEC §9.12, R1452): the skill knob. A seat at skill `s` follows the best AI at a decision with
//! chance `s` and plays the skill miss (`skill_miss_action`, R2214000) otherwise, so 1.0 decides exactly as
//! the AI always did and 0.0 is the miss at every decision. The roll draws on the caller's own seeded
//! stream, so a seeded run reproduces. The knob knows nothing about cards or sets, so it keeps its meaning
//! when the AI improves or a set ships.

use jackioh_engine::{ActionBody, GameState, PlayerId, Rng, mulligan_prompt_for};

use crate::candidates::candidate_set;
use crate::config::{AI_SKILL_MAX, AI_SKILL_MIN, AI_SKILL_MISS_TEMPERATURE, GREEDY_EVAL, GREEDY_MULLIGAN};
use crate::decide::{pick_finalist, probe_world};
use crate::determinize::{DeterminizeOptions, det_ground, determinize_on};
use crate::evaluate::{NextSwing, evaluate};
use crate::mulligan::mulligan_keep;
use crate::observe::{ai_to_act, redact, unanswered_draw_offer};
use crate::simulate::{create_tally_counter, one_ply_step};
use crate::types::NodeCounter;

/// R747000: `skill` kept inside `AI_SKILL_MIN..=AI_SKILL_MAX`; a NaN is full skill.
pub fn clamp_skill(skill: f64) -> f64 {
    if skill.is_nan() {
        AI_SKILL_MAX
    } else {
        skill.clamp(AI_SKILL_MIN, AI_SKILL_MAX)
    }
}

/// R747000: whether this decision follows the AI (true) or is the skill miss (false, R2214000), by one
/// roll of `rng` at `skill` (clamped); either end of the range takes no draw.
pub fn plays_best(skill: f64, rng: &mut Rng) -> bool {
    let skill = clamp_skill(skill);
    if skill >= AI_SKILL_MAX {
        return true;
    }
    if skill <= AI_SKILL_MIN {
        return false;
    }
    rng.chance(skill)
}

/// R2214000, R4216000: a decision the skill's roll does not give to the AI: the candidates the probe world
/// lists (`probe_world` of `redact(state, seat)`, as `decide` lists its own), read one ply ahead on one
/// determinization at the shown costs (`one_ply_scores`, R762) and drawn by a softmax at
/// `AI_SKILL_MISS_TEMPERATURE`. Past `ai_to_act` and `redact` nothing reads `state` (R185). A draw offer,
/// a mulligan (the greedy baseline's keep) and a lone candidate take no draw.
pub fn skill_miss_action(state: &GameState, seat: PlayerId, rng: &mut Rng) -> Option<ActionBody> {
    skill_miss_action_counted(state, seat, rng, &create_tally_counter())
}

/// R7672000: `skill_miss_action`, counting each panic its one-ply probes caught on `tally`
/// (`one_ply_scores_counted`); the same pick and the same draws.
pub fn skill_miss_action_counted(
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
    // R4216000: listed as `decide` lists its own, on the probe world dealt from what the seat sees (the
    // redaction's placeholders have no definition for a play's targets to read), drawing nothing.
    let ground = det_ground(&public, seat);
    let candidates = candidate_set(&probe_world(&public, seat, &ground), seat);
    if candidates.len() < 2 {
        return candidates.into_iter().next();
    }
    // R762: it prices them on a world holding a trap at the cost a face-down card shows, as the search does.
    let det = determinize_on(&public, seat, rng, DeterminizeOptions::default(), &ground);
    let scores = one_ply_scores_counted(&det, seat, &candidates, tally);
    candidates
        .get(pick_finalist(&scores, AI_SKILL_MISS_TEMPERATURE, rng))
        .cloned()
}

/// R2214000: each candidate's greedy-baseline score on `det` one ply ahead (GREEDY_EVAL after
/// `simulate_first_answers`, each on a counter of its own that pays its surcharge, `one_ply_step`,
/// R4799000); endTurn and an unsimulated step score as standing still.
pub fn one_ply_scores(det: &GameState, seat: PlayerId, candidates: &[ActionBody]) -> Vec<f64> {
    one_ply_scores_counted(det, seat, candidates, &create_tally_counter())
}

/// R7672000: `one_ply_scores`, counting each panic a probe caught on `tally`; a panicking probe still scores
/// as standing still.
pub fn one_ply_scores_counted(
    det: &GameState,
    seat: PlayerId,
    candidates: &[ActionBody],
    tally: &dyn NodeCounter,
) -> Vec<f64> {
    let standing = evaluate(det, seat, NextSwing::Enemy, &GREEDY_EVAL);
    candidates
        .iter()
        .map(|action| {
            if matches!(action, ActionBody::EndTurn) {
                return standing;
            }
            match one_ply_step(det, seat, action, tally) {
                Some(Ok(next)) => evaluate(&next, seat, NextSwing::Enemy, &GREEDY_EVAL),
                _ => standing,
            }
        })
        .collect()
}
