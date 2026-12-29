//! Whole games and whole AI turns, for the gates, the sweep and the puzzles. See
//! https://github.com/Jlore-Studios/JackiOh/blob/636d34b9a749d069264b438f761b82c9238e2bd7/docs/polish/3-ai.md
//!
//! Both runners are deterministic: the game rng lives in the state (it resumes from `(seed, rngCursor)` as
//! `fold` does), every controller draws from its own stream seeded from the match seed and its seat, and
//! every nonce is derived from the log. So a config is a game, and folding a record's log with
//! `MatchConfig::fold_args` reproduces its hash. Illegal states surface via `catch_unwind` (SURFACE §4.4.9).

use std::panic::{AssertUnwindSafe, catch_unwind};

use jackioh_engine::{
    Action, ActionBody, ActionType, CreateGameOptions, DeckMark, FoldArgs, GameResult, GameState, Handicap,
    LastBoardInput, PerPlayer, PerPlayerOpt, PlayerId, Rng, SetName, begin_game, create_game, hash_state,
    legal_actions, reduce, seat_to_act, subsystems,
};
use serde::{Deserialize, Serialize};

use jackioh_engine::subsystems::recorded;

use crate::baselines::{greedy_action_counted, random_action};
use crate::config::{AI_BUDGET, AI_SKILL_MAX, MATCH_MAX_DECISION_ROWS};
use crate::decide::decide;
use crate::observe::ai_to_act;
use crate::simulate::create_tally_counter;
use crate::skill::{plays_best, skill_miss_action_counted};
use crate::types::{AiOptions, Decision, DecisionReason, NodeCounter, SearchBudget, SearchStats};

struct AiMatch {
    max_actions: usize,
    /// R9700000: the actions one turn takes before the match ends it, about twice the longest turn (49) in
    /// 100 gather games.
    turn_actions: usize,
}

const AI_MATCH: AiMatch = AiMatch {
    max_actions: 3000,
    turn_actions: 100,
};

/// `play_ai_turn`'s ceiling on actions in one turn.
const AI_TURN_MAX_ACTIONS: usize = 60;

pub(crate) fn seated<T>(seat: PlayerId, mine: T, theirs: T) -> (T, T) {
    if seat == PlayerId::P1 {
        (mine, theirs)
    } else {
        (theirs, mine)
    }
}

/// Who plays a seat: the AI (at a budget, AI_BUDGET by default, and a skill, full by default: R747000),
/// the greedy baseline or the random policy.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum SeatController {
    Ai {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        budget: Option<SearchBudget>,
        /// R747000: the chance each decision follows the AI, the rest the skill miss (R2214000)
        /// (`skill::plays_best`); `None` is `AI_SKILL_MAX`, with no extra draw.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        skill: Option<f64>,
    },
    Greedy,
    Random,
}

impl SeatController {
    pub fn kind(&self) -> &'static str {
        match self {
            SeatController::Ai { .. } => "ai",
            SeatController::Greedy => "greedy",
            SeatController::Random => "random",
        }
    }
}

/// The setup inputs a match is created with beyond its decks and handicaps (§9.3), as `create_game` and
/// `fold` take them (#1697). Each is `None` unless a caller sets it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct MatchSetup {
    /// R433: the seats whose deck their player was dealt rather than built.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dealt: Option<Vec<PlayerId>>,
    /// R417, R564: each seat's last board, which C+ #29 Portal to the Past Discovers from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_boards: Option<LastBoardInput>,
    /// R678: the boards a Glitch may lay down, one per seat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub glitch_boards: Option<LastBoardInput>,
    /// R2702000: each seat's deck marks, cards of its list dealt Radiant or Buffed at setup (#3065).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deck_marks: Option<PerPlayerOpt<Vec<DeckMark>>>,
    /// R4595000, R4597001: the sets each seat's deck is dealt from (an Assault enemy's).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deck_sets: Option<PerPlayerOpt<Vec<SetName>>>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MatchConfig {
    pub seed: String,
    pub decks: (Vec<String>, Vec<String>),
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handicaps: Option<PerPlayerOpt<Handicap>>,
    pub controllers: PerPlayer<SeatController>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_actions: Option<usize>,
    /// #1697: the setup inputs the game is created with; its keys (`dealt`, `lastBoards`, `glitchBoards`,
    /// `deckMarks`, `deckSets`) sit beside the others.
    #[serde(flatten)]
    pub setup: MatchSetup,
}

impl MatchConfig {
    /// What `fold` takes to replay `log` as the game `play_match` created from this config (§9.3).
    pub fn fold_args(&self, log: Vec<Action>) -> FoldArgs {
        FoldArgs {
            seed: self.seed.clone(),
            decks: self.decks.clone(),
            log,
            handicaps: self.handicaps.clone(),
            dealt: self.setup.dealt.clone(),
            last_boards: self.setup.last_boards.clone(),
            glitch_boards: self.setup.glitch_boards.clone(),
            deck_marks: self.setup.deck_marks.clone(),
            deck_sets: self.setup.deck_sets.clone(),
            ..FoldArgs::default()
        }
    }
}

pub type AfterActionHook<'a> = Box<dyn FnMut(&GameState, &GameState, PlayerId, &ActionBody) + 'a>;

/// Wraps controller calls for timing (e.g. sweep re-decision, R977000). Must invoke callback once.
pub type TimeDecisionHook<'a> = Box<dyn FnMut(&GameState, PlayerId, &Rng, &mut dyn FnMut()) + 'a>;

/// Handed (the true state, the seat, the controller's answer); answers the action the controller plays.
pub type OverrideChoiceHook<'a> =
    Box<dyn FnMut(&GameState, PlayerId, Option<ActionBody>) -> Option<ActionBody> + 'a>;

/// R7219000: handed each decision row `play_match` builds, kept or cut; a hook that only watches leaves
/// the game as the plain gate plays it.
pub type DecisionRowHook<'a> = Box<dyn FnMut(&MatchDecisionRow) + 'a>;

#[derive(Default)]
pub struct MatchHooks<'a> {
    pub after_action: Option<AfterActionHook<'a>>,
    pub time_decision: Option<TimeDecisionHook<'a>>,
    pub override_choice: Option<OverrideChoiceHook<'a>>,
    pub on_decision_row: Option<DecisionRowHook<'a>>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RejectedAction {
    pub seat: PlayerId,
    pub action: ActionBody,
    pub error: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ThrownError {
    pub seat: PlayerId,
    pub message: String,
}

/// The first panic an AI's search caught in a match (`MatchRecord.first_sim_panic`, #1429).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SimPanic {
    pub seat: PlayerId,
    pub message: String,
}

/// R7024000: one AI decision of a match, for triage; no count or verdict reads it. R7672000: also a skill
/// miss's or greedy step whose one-ply probes panicked, with no reason or stats and the controller's own
/// answer as its action.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MatchDecisionRow {
    /// The match's action number (`m{at}` is the nonce of the action it led to).
    pub at: usize,
    pub seat: PlayerId,
    /// None when the controller answered nothing.
    pub action: Option<ActionBody>,
    pub reason: Option<DecisionReason>,
    pub stats: Option<SearchStats>,
    /// Counted in `MatchRecord::fallbacks`: the decision's reason is a fallback, or the controller answered
    /// nothing and the random policy stood in.
    pub fallback: bool,
    pub sim_panics: usize,
}

/// R7024000, R6382000: the shared decision-row cap both gate paths keep: keeps `row` while fewer
/// than `cap` are kept, and past them only when `survives_past_cap` holds; each other row past them is
/// counted in `cut`.
pub(crate) fn keep_row_past_cap<T>(
    rows: &mut Vec<T>,
    cut: &mut usize,
    row: T,
    cap: usize,
    survives_past_cap: bool,
) {
    if rows.len() < cap || survives_past_cap {
        rows.push(row);
    } else {
        *cut += 1;
    }
}

/// R7024000: keeps `row` while fewer than `cap` are kept, and past them only a fallback's or a panic's; each
/// other row past them is counted in `cut`.
fn keep_row(rows: &mut Vec<MatchDecisionRow>, cut: &mut usize, row: MatchDecisionRow, cap: usize) {
    let survives_past_cap = row.fallback || row.sim_panics > 0;
    keep_row_past_cap(rows, cut, row, cap, survives_past_cap);
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MatchRecord {
    pub result: Option<GameResult>,
    pub log: Vec<Action>,
    pub hash: String,
    pub turns: i32,
    pub rejected: Vec<RejectedAction>,
    pub thrown: Vec<ThrownError>,
    /// AI decisions with reason "fallback", plus controller nulls replaced by random_action.
    pub fallbacks: i32,
    pub decisions: i32,
    pub nodes: usize,
    /// The AI decisions' `stats.sim_panics`, summed (#1429), and the panics a skill miss's or greedy seat's
    /// one-ply probes caught (R7672000): each a trap that loses the decision in the browser; the gates fail
    /// on any (B31).
    pub sim_panics: usize,
    /// The first of them, by the seat that caught it.
    pub first_sim_panic: Option<SimPanic>,
    pub played: PerPlayer<Vec<String>>,
    /// R7024000: the AI decisions in order (every seat the AI plays), every step that fell back to the
    /// random policy, and every skill-miss or greedy step whose probes panicked (R7672000): the first
    /// `MATCH_MAX_DECISION_ROWS` and after them only those with a fallback or a panic, so the rows'
    /// `fallback`s and `sim_panics` sum to `fallbacks` and `sim_panics`; read by no count or verdict.
    #[serde(default)]
    pub decision_rows: Vec<MatchDecisionRow>,
    #[serde(default)]
    pub decision_rows_cut: usize,
}

#[derive(Clone, Debug)]
pub struct AiTurnResult {
    pub state: GameState,
    pub actions: Vec<Action>,
    pub decisions: Vec<Decision>,
}

struct ControllerChoice {
    action: Option<ActionBody>,
    decision: Option<Decision>,
    /// R7672000: the panics a skill miss's or the greedy baseline's one-ply probes caught; `None` when none.
    probe_panics: Option<ProbePanics>,
}

/// R7672000: what the one-ply probes of one skill-miss or greedy step caught.
struct ProbePanics {
    count: usize,
    first: String,
    /// The controller's own answer, before `override_choice` sees it.
    answered: Option<ActionBody>,
}

impl ControllerChoice {
    /// A controller's answer with no decision, carrying what `tally` counted of its probes (R7672000).
    fn probed(action: Option<ActionBody>, tally: &dyn NodeCounter) -> ControllerChoice {
        let probe_panics = (tally.sim_panics() > 0).then(|| ProbePanics {
            count: tally.sim_panics(),
            first: tally.first_sim_panic().unwrap_or_default(),
            answered: action.clone(),
        });
        ControllerChoice {
            action,
            decision: None,
            probe_panics,
        }
    }
}

fn choose_for(
    controller: &SeatController,
    state: &GameState,
    seat: PlayerId,
    rng: &mut Rng,
) -> ControllerChoice {
    match controller {
        SeatController::Ai { budget, skill } => {
            if !plays_best(skill.unwrap_or(AI_SKILL_MAX), rng) {
                let tally = create_tally_counter();
                let action = skill_miss_action_counted(state, seat, rng, &tally);
                return ControllerChoice::probed(action, &tally);
            }
            let mut options = AiOptions {
                rng: rng.clone(),
                budget: budget.unwrap_or(AI_BUDGET),
                should_stop: None,
                wrap_up: None,
            };
            let decision = decide(state, seat, &mut options);
            *rng = options.rng;
            ControllerChoice {
                action: decision.as_ref().map(|decision| decision.action.clone()),
                decision,
                probe_panics: None,
            }
        }
        SeatController::Greedy => {
            let tally = create_tally_counter();
            let action = greedy_action_counted(state, seat, rng, &tally);
            ControllerChoice::probed(action, &tally)
        }
        SeatController::Random => ControllerChoice {
            action: random_action(state, seat, rng),
            decision: None,
            probe_panics: None,
        },
    }
}

/// What stands in for a refused action: endTurn when legal, else the first legal answer (or mulligan),
/// else any other legal action the random policy would take, in this order. `decide` reads the same list
/// (`submitted`), so a refusal costs no recorded rejection.
pub(crate) fn replacements_for(state: &GameState, seat: PlayerId) -> Vec<ActionBody> {
    let legal = legal_actions(state, seat);
    fallback_order(&legal).into_iter().cloned().collect()
}

/// The order `replacements_for` and the Duos `duel_fallback` both read: `AI_SKIPPED_ACTIONS` left out,
/// then endTurn, answers and mulligans, the rest, each group in the order given.
pub(crate) fn fallback_order<'a>(legal: impl IntoIterator<Item = &'a ActionBody>) -> Vec<&'a ActionBody> {
    let mut kept: Vec<&ActionBody> = legal
        .into_iter()
        .filter(|action| !subsystems::AI_SKIPPED_ACTIONS.contains(&action.action_type()))
        .collect();
    kept.sort_by_key(|action| match action.action_type() {
        ActionType::EndTurn => 0,
        ActionType::Answer | ActionType::Mulligan => 1,
        _ => 2,
    });
    kept
}

fn played_def_id(state: &GameState, seat: PlayerId, action: &ActionBody) -> Option<String> {
    let ActionBody::Play { instance_id, .. } = action else {
        return None;
    };
    state.players[seat]
        .hand
        .iter()
        .find(|instance| instance.id == *instance_id)
        .map(|card| card.def_id.clone())
}

struct Accepted {
    body: ActionBody,
    action: Action,
    next: GameState,
}

/// Plays a deterministic match, querying `seat_to_act` (R265); records rejected actions and thrown errors.
pub fn play_match(config: &MatchConfig, hooks: &mut MatchHooks) -> MatchRecord {
    play_match_capped(config, hooks, MATCH_MAX_DECISION_ROWS, AI_MATCH.turn_actions)
}

/// R9700000: may `seat` end its turn now? Not while a prompt is open, nor on the other seat's turn.
fn can_end_turn(state: &GameState, seat: PlayerId) -> bool {
    seat == state.active && legal_actions(state, seat).contains(&ActionBody::EndTurn)
}

/// `play_match` keeping `row_cap` rows before the cut (R7024000) and ending a turn after `turn_cap` actions
/// (R9700000): the tests' seam onto a cut row and a cut turn.
fn play_match_capped(
    config: &MatchConfig,
    hooks: &mut MatchHooks,
    row_cap: usize,
    turn_cap: usize,
) -> MatchRecord {
    let max_actions = config.max_actions.unwrap_or(AI_MATCH.max_actions);
    let created = create_game(&CreateGameOptions {
        seed: config.seed.clone(),
        decks: config.decks.clone(),
        handicaps: config.handicaps.clone(),
        dealt: config.setup.dealt.clone(),
        last_boards: config.setup.last_boards.clone(),
        glitch_boards: config.setup.glitch_boards.clone(),
        deck_marks: config.setup.deck_marks.clone(),
        deck_sets: config.setup.deck_sets.clone(),
        ..CreateGameOptions::default()
    });
    let mut state = begin_game(&created).state;

    let mut rngs: PerPlayer<Rng> = PerPlayer {
        p1: Rng::new(&format!("{}:ctl:p1", config.seed), 0),
        p2: Rng::new(&format!("{}:ctl:p2", config.seed), 0),
    };

    let mut log: Vec<Action> = Vec::new();
    let mut rejected: Vec<RejectedAction> = Vec::new();
    let mut thrown: Vec<ThrownError> = Vec::new();
    let mut played: PerPlayer<Vec<String>> = PerPlayer {
        p1: Vec::new(),
        p2: Vec::new(),
    };
    let mut fallbacks: i32 = 0;
    let mut decisions: i32 = 0;
    let mut nodes: usize = 0;
    let mut sim_panics: usize = 0;
    let mut first_sim_panic: Option<SimPanic> = None;
    let mut decision_rows: Vec<MatchDecisionRow> = Vec::new();
    let mut decision_rows_cut = 0usize;
    // R9700000: the actions the seat whose turn it is has taken this turn.
    let mut turn_taken = 0usize;

    while state.result.is_none() && log.len() < max_actions {
        let seat: PlayerId = seat_to_act(&state).unwrap_or(state.active);
        let controller = config.controllers[seat];
        let current = &state;

        let mut choice: Option<ControllerChoice> = None;
        let called = {
            let rng = &mut rngs[seat];
            let time_decision = &mut hooks.time_decision;
            let override_choice = &mut hooks.override_choice;
            catch_unwind(AssertUnwindSafe(|| {
                // R9700000: a turn at its ceiling ends with no decision asked for, so an endless combo ends too.
                if turn_taken >= turn_cap && can_end_turn(current, seat) {
                    choice = Some(ControllerChoice {
                        action: Some(ActionBody::EndTurn),
                        decision: None,
                        probe_panics: None,
                    });
                    return;
                }
                // The controller's stream before the call, for a hook that decides again (R977000).
                let before = time_decision.as_ref().map(|_| rng.clone());
                let mut run = || {
                    let mut made = choose_for(&controller, current, seat, rng);
                    if let Some(over) = override_choice.as_mut() {
                        made.action = over(current, seat, made.action.take());
                    }
                    choice = Some(made);
                };
                match (time_decision.as_mut(), before.as_ref()) {
                    (Some(time), Some(before)) => time(current, seat, before, &mut run),
                    _ => run(),
                }
            }))
        };
        if let Err(error) = called {
            thrown.push(ThrownError {
                seat,
                message: format!(
                    "controller {} threw: {}",
                    controller.kind(),
                    crate::simulate::panic_message(error.as_ref())
                ),
            });
            break;
        }
        let choice = choice.unwrap_or(ControllerChoice {
            action: None,
            decision: None,
            probe_panics: None,
        });

        if let Some(decision) = &choice.decision {
            decisions += 1;
            nodes += decision.stats.nodes;
            sim_panics += decision.stats.sim_panics;
            if first_sim_panic.is_none()
                && let Some(message) = &decision.first_sim_panic
            {
                first_sim_panic = Some(SimPanic {
                    seat,
                    message: message.clone(),
                });
            }
            if decision.reason == DecisionReason::Fallback {
                fallbacks += 1;
            }
        }
        // R7672000: a skill miss's or greedy step's probe panics count as a decision's do, but no decision
        // or node.
        let probed = choice.probe_panics.as_ref();
        if let Some(probe) = probed {
            sim_panics += probe.count;
            if first_sim_panic.is_none() {
                first_sim_panic = Some(SimPanic {
                    seat,
                    message: probe.first.clone(),
                });
            }
        }

        // R7024000: a row for an AI decision, or a step the random policy stood in for; R7672000: or a step
        // whose one-ply probes panicked.
        if choice.decision.is_some() || choice.action.is_none() || probed.is_some() {
            let decided = choice.decision.as_ref();
            let row = MatchDecisionRow {
                at: log.len(),
                seat,
                action: match decided {
                    Some(decision) => Some(decision.action.clone()),
                    None => probed.and_then(|probe| probe.answered.clone()),
                },
                reason: decided.map(|decision| decision.reason),
                stats: decided.map(|decision| decision.stats),
                fallback: choice.action.is_none()
                    || decided.is_some_and(|decision| decision.reason == DecisionReason::Fallback),
                sim_panics: decided.map_or(0, |decision| decision.stats.sim_panics)
                    + probed.map_or(0, |probe| probe.count),
            };
            // R7219000: the row goes out before the cap takes it, so a timed game keeps its
            // slowest decision's row even past the cap; watching changes nothing played.
            if let Some(on_row) = hooks.on_decision_row.as_mut() {
                on_row(&row);
            }
            keep_row(&mut decision_rows, &mut decision_rows_cut, row, row_cap);
        }

        let chosen = match choice.action {
            Some(chosen) => chosen,
            None => {
                fallbacks += 1;
                match random_action(current, seat, &mut rngs[seat]) {
                    Some(chosen) => chosen,
                    None => {
                        thrown.push(ThrownError {
                            seat,
                            message: format!(
                                "no action for {} while the game is live (turn {})",
                                seat.as_str(),
                                current.turn
                            ),
                        });
                        break;
                    }
                }
            }
        };

        let nonce = format!("m{}", log.len());
        let reduced = catch_unwind(AssertUnwindSafe(|| {
            let action = Action::new(chosen.clone(), seat, nonce.clone());
            let result = reduce(current, &action);
            match result.error {
                None => Some(Accepted {
                    body: chosen.clone(),
                    action: recorded(action, &result.state),
                    next: result.state,
                }),
                Some(error) => {
                    rejected.push(RejectedAction {
                        seat,
                        action: chosen.clone(),
                        error,
                    });
                    for replacement in replacements_for(current, seat) {
                        let alternative = Action::new(replacement.clone(), seat, nonce.clone());
                        let retry = reduce(current, &alternative);
                        if retry.error.is_none() {
                            return Some(Accepted {
                                body: replacement,
                                action: recorded(alternative, &retry.state),
                                next: retry.state,
                            });
                        }
                    }
                    None
                }
            }
        }));
        let accepted = match reduced {
            Ok(accepted) => accepted,
            Err(error) => {
                thrown.push(ThrownError {
                    seat,
                    message: format!(
                        "reduce threw on \"{}\": {}",
                        chosen.action_type().as_str(),
                        crate::simulate::panic_message(error.as_ref())
                    ),
                });
                break;
            }
        };

        let Some(accepted) = accepted else {
            thrown.push(ThrownError {
                seat,
                message: format!(
                    "no legal replacement for a refused \"{}\" (turn {})",
                    chosen.action_type().as_str(),
                    current.turn
                ),
            });
            break;
        };

        if let Some(def_id) = played_def_id(current, seat, &accepted.body) {
            played[seat].push(def_id);
        }

        log.push(accepted.action);
        if let Some(after_action) = hooks.after_action.as_mut() {
            after_action(&state, &accepted.next, seat, &accepted.body);
        }
        turn_taken = if accepted.next.turn != state.turn {
            0
        } else {
            turn_taken + usize::from(seat == state.active)
        };
        state = accepted.next;
    }

    MatchRecord {
        result: state.result,
        log,
        hash: hash_state(&state),
        turns: state.turn,
        rejected,
        thrown,
        fallbacks,
        decisions,
        nodes,
        sim_panics,
        first_sim_panic,
        played,
        decision_rows,
        decision_rows_cut,
    }
}

/// decide → reduce until !ai_to_act(state, seat) or AI_TURN_MAX_ACTIONS; nonces `t${n}`, skipping any the
/// game already applied.
pub fn play_ai_turn(state: &GameState, seat: PlayerId, options: &mut AiOptions) -> AiTurnResult {
    let mut actions: Vec<Action> = Vec::new();
    let mut decisions: Vec<Decision> = Vec::new();
    let mut current = state.clone();

    let mut n = 0usize;
    while actions.len() < AI_TURN_MAX_ACTIONS && ai_to_act(&current, seat) {
        let Some(decision) = decide(&current, seat, options) else {
            break;
        };
        while current.applied.iter().any(|entry| entry.nonce == format!("t{n}")) {
            n += 1;
        }
        let action = Action::new(decision.action.clone(), seat, format!("t{n}"));
        n += 1;
        decisions.push(decision);
        let result = reduce(&current, &action);
        // A refusal would repeat on the unchanged state, so the turn stops.
        if result.error.is_some() {
            break;
        }
        actions.push(recorded(action, &result.state));
        current = result.state;
    }

    AiTurnResult {
        state: current,
        actions,
        decisions,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(id: &str) -> ActionBody {
        ActionBody::Play {
            instance_id: id.to_string(),
            zone: None,
            x: None,
            embiggen: None,
            equip: None,
            tributes: None,
            targets: None,
            modes: None,
            plague: None,
            face_down: None,
        }
    }

    #[test]
    fn fallback_order_puts_end_turn_then_answers_and_mulligans_then_the_rest_dropping_skipped_actions() {
        let answer = ActionBody::Answer {
            choice_id: "c1".to_string(),
            selection: Vec::new(),
        };
        let mulligan = ActionBody::Mulligan { keep: Vec::new() };
        let scrambled = [
            play("a"),
            ActionBody::Concede,
            answer.clone(),
            ActionBody::Emote {
                emote: jackioh_engine::EmoteId::Greetings,
            },
            play("b"),
            ActionBody::OfferDraw,
            mulligan.clone(),
            ActionBody::AnswerDraw { accept: true },
            ActionBody::EndTurn,
        ];
        let expected = [ActionBody::EndTurn, answer, mulligan, play("a"), play("b")];
        assert_eq!(fallback_order(&scrambled), expected.iter().collect::<Vec<_>>());
        let others = [ActionBody::Concede, play("b"), play("a")];
        assert_eq!(fallback_order(&others), vec![&play("b"), &play("a")]);
        assert!(fallback_order(&[ActionBody::Concede, ActionBody::OfferDraw]).is_empty());
    }

    fn row(at: usize, fallback: bool, sim_panics: usize) -> MatchDecisionRow {
        MatchDecisionRow {
            at,
            seat: PlayerId::P1,
            action: None,
            reason: None,
            stats: None,
            fallback,
            sim_panics,
        }
    }

    #[test]
    fn r7024000_keep_row_keeps_the_first_rows_and_past_them_only_a_fallbacks_or_a_panics() {
        let mut rows = Vec::new();
        let mut cut = 0usize;
        let stream = [
            row(0, false, 0),
            row(1, false, 0),
            row(2, false, 0),
            row(3, true, 0),
            row(4, false, 2),
            row(5, false, 0),
            row(6, true, 1),
        ];
        for each in stream {
            keep_row(&mut rows, &mut cut, each, 2);
        }
        assert_eq!(
            rows.iter().map(|kept| kept.at).collect::<Vec<_>>(),
            vec![0, 1, 3, 4, 6]
        );
        assert_eq!(cut, 2);
        assert_eq!(rows.len() + cut, 7, "the rows plus the cut are the decisions");
        assert_eq!(rows.iter().filter(|kept| kept.fallback).count(), 2);
        assert_eq!(rows.iter().map(|kept| kept.sim_panics).sum::<usize>(), 3);
    }

    #[test]
    fn keep_row_past_cap_keeps_only_survivors() {
        let (mut rows, mut cut) = (Vec::new(), 0usize);
        keep_row_past_cap(&mut rows, &mut cut, 0, 2, false);
        keep_row_past_cap(&mut rows, &mut cut, 1, 2, false);
        keep_row_past_cap(&mut rows, &mut cut, 2, 2, true);
        keep_row_past_cap(&mut rows, &mut cut, 3, 2, false);
        assert_eq!(rows, vec![0, 1, 2]);
        assert_eq!(cut, 1);
    }

    /// Plays `config` capped at `row_cap`, a hook watching when `watch`: the record and the rows it saw.
    fn watched(config: &MatchConfig, row_cap: usize, watch: bool) -> (MatchRecord, Vec<MatchDecisionRow>) {
        let mut seen: Vec<MatchDecisionRow> = Vec::new();
        let record = {
            let mut hooks = MatchHooks::default();
            if watch {
                hooks.on_decision_row = Some(Box::new(|row: &MatchDecisionRow| seen.push(row.clone())));
            }
            play_match_capped(config, &mut hooks, row_cap, AI_MATCH.turn_actions)
        };
        (record, seen)
    }

    /// Plays a random game under `turn_cap`: its record, and for each action the turn's owner took, how many it
    /// had taken that turn before it, whether it could end the turn, and whether it did.
    fn turns_under(seed: &str, turn_cap: usize) -> (MatchRecord, Vec<(usize, bool, bool)>) {
        let mut config = crate::gate::game_config(crate::gate::Matchup::AiVsRandom, 1, AI_BUDGET, seed);
        config.controllers = PerPlayer::new(SeatController::Random, SeatController::Random);
        let mut steps: Vec<(usize, bool, bool)> = Vec::new();
        let mut turn = (0, 0usize);
        let record = {
            let mut hooks = MatchHooks {
                after_action: Some(Box::new(|before: &GameState, _after, seat, action| {
                    if before.turn != turn.0 {
                        turn = (before.turn, 0);
                    }
                    if seat == before.active {
                        steps.push((turn.1, can_end_turn(before, seat), *action == ActionBody::EndTurn));
                        turn.1 += 1;
                    }
                })),
                ..MatchHooks::default()
            };
            play_match_capped(&config, &mut hooks, MATCH_MAX_DECISION_ROWS, turn_cap)
        };
        let folded = jackioh_engine::fold(&config.fold_args(record.log.clone()));
        assert!(folded.errors.is_empty(), "{:?}", folded.errors);
        assert_eq!(hash_state(&folded.state), record.hash);
        (record, steps)
    }

    #[test]
    fn r9700000_a_turn_ends_at_the_matchs_ceiling_and_the_game_goes_on_to_a_result() {
        jackioh_cards::register_all();
        let cap = 3;
        let past = |steps: &[(usize, bool, bool)]| {
            let spent = steps
                .iter()
                .filter(|(taken, can_end, _)| *taken >= cap && *can_end);
            spent.map(|(_, _, ended)| *ended).collect::<Vec<_>>()
        };

        let (free, steps) = turns_under("r9700000", AI_MATCH.turn_actions);
        assert!(steps.iter().all(|(taken, ..)| *taken < AI_MATCH.turn_actions));
        assert!(
            past(&steps).contains(&false),
            "some turn must run past {cap} actions uncapped"
        );

        let (capped, steps) = turns_under("r9700000", cap);
        let ended = past(&steps);
        assert!(!ended.is_empty() && ended.iter().all(|ended| *ended), "{ended:?}");
        assert!(capped.result.is_some(), "the game goes on after a turn is cut");
        assert!(capped.rejected.is_empty() && capped.thrown.is_empty());
        assert_eq!(
            (capped.fallbacks, capped.decisions),
            (0, 0),
            "no decision, and none fell back"
        );
        assert_ne!(capped.log, free.log);
    }

    #[test]
    fn r7219000_play_match_hands_every_decision_row_to_the_hook_before_the_cap_and_watching_changes_nothing()
    {
        jackioh_cards::register_all();
        let budget = SearchBudget {
            nodes: 150,
            lethal_nodes: 40,
            ..AI_BUDGET
        };
        let config = MatchConfig {
            max_actions: Some(80),
            ..crate::gate::game_config(crate::gate::Matchup::AiVsRandom, 1, budget, "r7219000")
        };
        let cap = 2;

        let (record, seen) = watched(&config, cap, true);
        assert!(
            record.decision_rows_cut > 0,
            "the game must run past the cap of {cap} for the hook to see a cut row"
        );
        assert_eq!(
            seen.len(),
            record.decision_rows.len() + record.decision_rows_cut,
            "the hook sees each row, kept or cut, once"
        );
        let decided = seen.iter().filter(|row| row.reason.is_some()).count();
        assert_eq!(decided, record.decisions as usize, "one row per AI decision");
        // The rows the hook saw, capped as the game caps them, are the game's own rows and cut: it saw
        // each row before the cap took it, in order, none twice and none missing.
        let (mut kept, mut cut) = (Vec::new(), 0usize);
        for row in seen {
            keep_row(&mut kept, &mut cut, row, cap);
        }
        assert_eq!(kept, record.decision_rows);
        assert_eq!(cut, record.decision_rows_cut);

        let (unwatched, none) = watched(&config, cap, false);
        assert!(none.is_empty());
        assert_eq!(record, unwatched, "watching the rows changes nothing played");

        // `play_match` hands its hook the rows too, at the real cap, and plays as it does unwatched.
        let mut seen: Vec<MatchDecisionRow> = Vec::new();
        let hooked = {
            let mut hooks = MatchHooks {
                on_decision_row: Some(Box::new(|row: &MatchDecisionRow| seen.push(row.clone()))),
                ..MatchHooks::default()
            };
            play_match(&config, &mut hooks)
        };
        assert!(!seen.is_empty());
        assert_eq!(seen.len(), hooked.decision_rows.len() + hooked.decision_rows_cut);
        assert_eq!(hooked, play_match(&config, &mut MatchHooks::default()));
    }
}
