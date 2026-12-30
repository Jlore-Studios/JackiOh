//! SPEC §10.7's random-legal-action policy (BUILD M3-T7, R44), for My Pawn's turn and "Targets chosen
//! randomly": uniform over `legal_actions`, ending the turn when nothing else is left or with
//! AI_END_TURN_PROBABILITY.
//!
//! It draws on the seeded rng (§10.7), whose cursor `reduce` stores back, so a My Pawn turn replays (R44).
//! `AI_PLAYOUT_STEP_CAP` (CLAUDE.md rule 9, SURFACE §6.4) stops a hand that keeps refilling. `work.rs` sends
//! `"@aiTurn"` to `run_owed_ai_turn` (SURFACE §6.6).

use indexmap::IndexMap;
use serde_json::{Value, json};

use crate::config::{AI_END_TURN_PROBABILITY, AI_PLAYOUT_STEP_CAP};
use crate::reduce::ReduceResult;
use crate::rng::Rng;
use crate::script::EngineSink;
use crate::state::{GameState, WorkItem};
use crate::wire::{Action, ActionBody, ActionType, Phase, PlayerId, is_player_id};
use crate::work::engine_resume;

/// Never taken: as `legal_actions` always offers `concede`, §10.7's "only option" is read without these, so
/// R44's AI plays out rather than resigns (R84).
pub const AI_SKIPPED_ACTIONS: &[ActionType] = &[
    ActionType::Concede,
    ActionType::OfferDraw,
    ActionType::AnswerDraw,
    // MD-D29, R1127: it never emotes.
    ActionType::Emote,
];

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct PolicyOptions {
    /// Replaces AI_SKIPPED_ACTIONS; `Some(vec![])` draws over all of `legal_actions`.
    pub skip: Option<Vec<ActionType>>,
}

/// `legal_actions` minus the skipped types.
pub fn policy_actions(state: &GameState, player: PlayerId, options: PolicyOptions) -> Vec<ActionBody> {
    let skip: &[ActionType] = options.skip.as_deref().unwrap_or(AI_SKIPPED_ACTIONS);
    crate::reduce::legal_actions(state, player)
        .into_iter()
        .filter(|action| !skip.contains(&action.action_type()))
        .collect()
}

/// One default policy step (§10.7), for the fuzz, golden recorder and training lanes (SURFACE §9, §10.1).
pub fn choose_action(state: &GameState, player: PlayerId, rng: &mut Rng) -> Option<ActionBody> {
    choose_action_with(state, player, rng, PolicyOptions::default())
}

/// One policy step (§10.7): end the turn if nothing else is offered, else with AI_END_TURN_PROBABILITY, else
/// uniformly, prompts included (R211's concede skipped, R44).
pub fn choose_action_with(
    state: &GameState,
    player: PlayerId,
    rng: &mut Rng,
    options: PolicyOptions,
) -> Option<ActionBody> {
    let actions = policy_actions(state, player, options);
    let end_turn = actions
        .iter()
        .find(|action| action.action_type() == ActionType::EndTurn)
        .cloned();
    let others: Vec<ActionBody> = actions
        .into_iter()
        .filter(|action| action.action_type() != ActionType::EndTurn)
        .collect();

    // No choice, no draw: the cursor tracks decisions.
    if others.is_empty() {
        return end_turn;
    }
    if end_turn.is_some() && rng.chance(AI_END_TURN_PROBABILITY) {
        return end_turn;
    }
    let at = rng.int(others.len() as i32);
    usize::try_from(at).ok().and_then(|at| others.get(at).cloned())
}

/// Why a playout stopped; all but `StepCap` and `Rejected` are ordinary.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PlayoutStop {
    TurnEnded,
    PromptElsewhere,
    GameOver,
    NoAction,
    Rejected,
    StepCap,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlayoutResult {
    /// The actions taken, in order.
    pub actions: Vec<Action>,
    pub stopped: PlayoutStop,
    /// With `Rejected`: why the reducer refused an offered action.
    pub error: Option<String>,
}

impl PlayoutResult {
    fn stopped(actions: Vec<Action>, stopped: PlayoutStop) -> PlayoutResult {
        PlayoutResult {
            actions,
            stopped,
            error: None,
        }
    }
}

/// A fresh nonce (§9.3's dedupe), from the state so replay stays exact.
fn nonce_for(state: &GameState, player: PlayerId, step: usize) -> String {
    let base = format!("ai:{player}:t{}:s{step}", state.turn);
    let mut nonce = base.clone();
    let mut n = 1;
    while state.applied.iter().any(|entry| entry.nonce == nonce) {
        nonce = format!("{base}#{n}");
        n += 1;
    }
    nonce
}

/// Adopts `reduce`'s state but `applied` (§9.3, §10.8): the playout's events reach the enclosing entry through
/// the sink (R168), else each shows twice (§10.10).
fn adopt_state(sink: &mut EngineSink<'_>, next: GameState) {
    let applied = std::mem::take(&mut sink.state.applied);
    *sink.state = next;
    sink.state.applied = applied;
}

/// `reduce` rebuilds its rng from `(state.seed, state.rng_cursor)` (SURFACE §6.1), so the sink's cursor goes
/// in and comes back; a side stream (a scorer's) stays put.
fn reduce_on_sink_rng(sink: &mut EngineSink<'_>, action: &Action) -> ReduceResult {
    let own_stream = Rng::new(&sink.state.seed, sink.rng.cursor()) == *sink.rng;
    if own_stream {
        sink.state.rng_cursor = sink.rng.cursor();
    }
    // R1183002: no search nests in a search or a try.
    let result = if sink.state.searched.0
        || sink.state.searched.1
        || crate::subsystems::scorer::dry_running(sink.state)
    {
        crate::reduce::reduce_unpiloted(sink.state, action)
    } else {
        crate::reduce::reduce(sink.state, action)
    };
    if own_stream && result.error.is_none() {
        *sink.rng = Rng::new(&result.state.seed, result.state.rng_cursor);
    }
    result
}

/// Plays this player's turn out (R44), until it ends, another's prompt opens, the game ends or
/// AI_PLAYOUT_STEP_CAP.
pub fn play_out_turn(sink: &mut EngineSink<'_>, player: PlayerId, options: PolicyOptions) -> PlayoutResult {
    let mut actions: Vec<Action> = Vec::new();
    // R44, R152: only THIS turn; R82 can hand the next straight back.
    let turn = sink.state.turn;

    for step in 0..AI_PLAYOUT_STEP_CAP {
        if sink.state.result.is_some() {
            return PlayoutResult::stopped(actions, PlayoutStop::GameOver);
        }
        if sink.state.turn != turn {
            return PlayoutResult::stopped(actions, PlayoutStop::TurnEnded);
        }
        if let Some(pending) = &sink.state.pending {
            // Another's prompt blocks us (§9.3); the owed turn resumes after it (R113, R44).
            if pending.player_id != player {
                if sink.state.players[player].ai_turn {
                    owe_ai_turn(sink, player, turn);
                }
                return PlayoutResult::stopped(actions, PlayoutStop::PromptElsewhere);
            }
        } else if sink.state.active != player || sink.state.phase != Phase::Main {
            return PlayoutResult::stopped(actions, PlayoutStop::TurnEnded);
        }

        let Some(chosen) = choose_action_with(sink.state, player, sink.rng, options.clone()) else {
            return PlayoutResult::stopped(actions, PlayoutStop::NoAction);
        };

        let nonce = nonce_for(sink.state, player, step);
        let action = Action::new(chosen, player, nonce);
        let result = reduce_on_sink_rng(sink, &action);
        if let Some(error) = result.error {
            return PlayoutResult {
                actions,
                stopped: PlayoutStop::Rejected,
                error: Some(error),
            };
        }

        // R3925000: `reduce` counted the action as an interaction; count on after its events.
        crate::loop_cap::begin_interaction(sink, Some((player, action.action_type())));
        // R8517000: the step's own causes.
        let nested_causes = result
            .state
            .applied
            .last()
            .filter(|entry| entry.events == result.events)
            .map(|entry| entry.causes.clone())
            .unwrap_or_default();
        adopt_state(sink, result.state);
        // §10.3: already run; reported (R168's window), not offered again.
        let delivered = result.events.clone();
        // R5432000: the step's fuzz run record joins this one's.
        #[cfg(feature = "testkit")]
        crate::testkit::seams::adopt_nested_stream(sink);
        let base = sink.events.len();
        sink.events.extend(result.events);
        crate::causes::adopt_nested(sink, base, &nested_causes);
        crate::triggers::mark_dispatched(sink, &delivered);
        crate::loop_cap::skip_nested(sink);
        crate::trail::note(sink, crate::trail::Moment::Effect);
        actions.push(action);
    }

    PlayoutResult::stopped(actions, PlayoutStop::StepCap)
}

/// R113: the `resume.hook` of an AI turn another's prompt stopped (#96 My Pawn), still the AI's (R44, R152's
/// lockout); parked as it stops (R117), behind the action's own work.
pub const AI_TURN_WORK: &str = "@aiTurn";

fn owe_ai_turn(sink: &mut EngineSink<'_>, player: PlayerId, turn: i32) {
    let mut data: IndexMap<String, Value> = IndexMap::new();
    data.insert("player".to_string(), json!(player));
    data.insert("turn".to_string(), json!(turn));
    let _ = crate::work::owe(sink, engine_resume(AI_TURN_WORK, "turn", data));
}

/// `work.rs`'s handler for `AI_TURN_WORK`: the turn resumes once the answer's events and triggers resolve
/// (§10.3); the enclosing work waits aside (R117), then comes back behind it.
pub fn run_owed_ai_turn(sink: &mut EngineSink<'_>, item: &WorkItem) {
    let Some(player) = is_player_id(item.resume.data.get("player")) else {
        return;
    };
    let turn = item.resume.data.get("turn").and_then(Value::as_i64);
    if sink.state.result.is_some() || turn != Some(i64::from(sink.state.turn)) {
        return;
    }
    let turn = sink.state.turn;
    if !sink.state.players[player].ai_turn {
        return;
    }

    let after = std::mem::take(&mut sink.state.work);
    sink.state.work_cursor = 0;
    continue_owed_ai_turn(sink, player, turn);
    sink.state.work.extend(after);
}

fn continue_owed_ai_turn(sink: &mut EngineSink<'_>, player: PlayerId, turn: i32) {
    crate::triggers::settle(sink, Default::default());
    if sink.state.result.is_some() {
        return;
    }
    // Another's question waits; the playout answers the AI's (R44).
    if sink
        .state
        .pending
        .as_ref()
        .is_some_and(|pending| pending.player_id != player)
    {
        owe_ai_turn(sink, player, turn);
        return;
    }
    play_out_turn(sink, player, PolicyOptions::default());
}
