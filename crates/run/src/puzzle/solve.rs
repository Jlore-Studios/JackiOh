//! §17.4, R8353000–R8353003: the puzzle solver, every line of one turn walked as `doomed_on` walks
//! (`crates/ai/src/unstoppable.rs`), without the AI as a dependency. Budgets are node counts, never a clock.

use std::collections::{BTreeMap, BTreeSet};

use jackioh_engine::catalog::find_def;
use jackioh_engine::config::UNIT_ZONES;
use jackioh_engine::layers::{unit_has, unit_view};
use jackioh_engine::position::GamePosition;
use jackioh_engine::puzzle::{PuzzlePolicy, PuzzleStop, build_puzzle_game};
use jackioh_engine::reduce::{legal_actions, legal_actions_truncated, reduce};
use jackioh_engine::replay::canonical;
use jackioh_engine::rng::Rng;
use jackioh_engine::state::{CardInstance, GameState, find_instance};
use jackioh_engine::wire::{
    Action, ActionBody, CardDef, KeywordKind, PLAYER_IDS, PlayerId, PromptKind, Selection, Winner, Zone,
    opponent_of,
};
use jackioh_engine::zones::active_units_of;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::bound::Bound;
use super::judge::{is_solver_move, mirror_face, read_goal, unit_row};
use super::{Goal, Puzzle, Tier, under_version};
use crate::config::{
    PUZZLE_CHAIN_PATHS, PUZZLE_LOG_MAX_ACTIONS, SOLVER_LANE_KEYWORDS, SOLVER_LANE_WORDS, SOLVER_NEAR_MISS,
    SOLVER_NEAR_MISS_CAP, SOLVER_NODES_EASY, SOLVER_NODES_EXTREME, SOLVER_NODES_HARD, SOLVER_NODES_MEDIUM,
    SOLVER_ORDER_SAMPLES, SOLVER_SOLUTION_CAP,
};

/// R8353003: the seed suffix of the stream `orderShare` shuffles the winning line's moves on.
const ORDER_STREAM: &str = ":solver-order";
/// R8353000: the 128-bit FNV-1a offset basis the keys start from.
const FNV128_OFFSET: u128 = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d;
/// R8353000: the 128-bit FNV-1a prime.
const FNV128_PRIME: u128 = 0x0000_0000_0100_0000_0000_0000_0000_013b;

/// R8353003: one end state's value for each goal family.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FamilyValues {
    /// Health and Armor lost since the turn began.
    pub enemy_damage: i32,
    pub enemy_dead: bool,
    pub enemy_units: i32,
    pub own_units: i32,
    /// Lanes that do not mirror (R8352005); two empty rows count 1.
    pub mirror_distance: i32,
    pub health: i32,
    pub won: bool,
    pub hero_dead: bool,
}

/// R8353001: a distinct winning end state the report keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Solution {
    pub values: FamilyValues,
    pub drew_rng: bool,
}

/// R8353003: the reorderings of the winning line tried, and those legal that still won.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrderShare {
    pub tried: u32,
    pub won: u32,
}

/// R8353001, R8353003: what the search found for one goal.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoalReport {
    pub goal: Goal,
    pub solutions: Vec<Solution>,
    /// A distinct winning end state beyond those kept exists.
    pub more: bool,
    pub drew_rng: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<Vec<Action>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order_share: Option<OrderShare>,
    /// R9269001: the distinct end states that miss the goal by one step, counted up to `SOLVER_NEAR_MISS_CAP`.
    #[serde(default)]
    pub near_misses: u32,
}

/// R8353000: the size of the searched tree.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TreeSize {
    pub states: u64,
    pub end_states: u64,
    pub max_depth: u32,
}

/// §17.4: the solver's report on one position.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SolveReport {
    /// R8353002: no reason below holds, so the counts are proven.
    pub finished: bool,
    pub budget_spent: bool,
    pub truncated: bool,
    pub open_ended: bool,
    /// R8445001: a bounded search found more solutions than its caller asked about, and stopped there.
    #[serde(default, skip_serializing_if = "is_false")]
    pub outnumbered: bool,
    pub budget: u64,
    pub nodes_used: u64,
    /// R8445001: the states the bound ruled out, 0 where nothing was: `best` and `tree` then hold the rest.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub ruled_out: u64,
    pub tree: TreeSize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub best: Option<FamilyValues>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goal: Option<GoalReport>,
}

fn is_zero(count: &u64) -> bool {
    *count == 0
}

fn is_false(flag: &bool) -> bool {
    !*flag
}

/// §17.4: the node budget for a tier's puzzle.
pub fn budget_for(tier: Tier) -> u64 {
    match tier {
        Tier::Easy => SOLVER_NODES_EASY,
        Tier::Medium => SOLVER_NODES_MEDIUM,
        Tier::Hard => SOLVER_NODES_HARD,
        Tier::HallOfFame => SOLVER_NODES_EXTREME,
    }
}

/// §17.4: `puzzle` solved for its goal under its catalog version, as the judge builds it (R767000).
pub fn solve_puzzle(puzzle: &Puzzle, budget: u64) -> Result<SolveReport, String> {
    under_version(&puzzle.catalog_version, || {
        solve(&puzzle.position, Some(puzzle.goal), puzzle.policy_version, budget)
    })
    .map_err(|refusal| {
        format!(
            "this build cannot solve catalog version {} ({refusal})",
            puzzle.catalog_version
        )
    })?
}

/// §17.4: `position` under the build's catalog; without a goal it stops at Submit and reads the families.
pub fn solve(
    position: &GamePosition,
    goal: Option<Goal>,
    policy: PuzzlePolicy,
    budget: u64,
) -> Result<SolveReport, String> {
    let stop = goal.map_or(PuzzleStop::AfterSubmit, |goal| goal.stop(policy));
    walk(position, goal, stop, Mode::Full, budget).map(|chain| chain.report)
}

/// §17.4, R8445001: `solve` for `goal`, a plain position's states that can reach it by no line left unwalked, so
/// its solutions are `solve`'s and its best values and tree are not. A position that is not plain is walked in
/// full. The search stops, unfinished, at its first solution past `most`.
pub fn solve_bounded(
    position: &GamePosition,
    goal: Goal,
    policy: PuzzlePolicy,
    most: usize,
    budget: u64,
) -> Result<SolveReport, String> {
    walk(
        position,
        Some(goal),
        goal.stop(policy),
        Mode::Bounded(most),
        budget,
    )
    .map(|chain| chain.report)
}

/// R9269001: `solve` over a chain deal (`chain.rs`), whose goal is Lethal or Clear board and where no card reads the
/// order things were played in, so states that differ in that order alone are walked once. On the way to a
/// clear board no move at the enemy hero is walked, as nothing on such a board answers one. It stops at the goal's
/// second answer, or as a `survey` walks the whole turn past the goal.
pub(super) fn solve_chain(
    position: &GamePosition,
    goal: Goal,
    survey: bool,
    budget: u64,
) -> Result<ChainReport, String> {
    let asked = (!survey).then_some(goal);
    walk(
        position,
        asked,
        goal.stop(PuzzlePolicy::V1),
        Mode::Chain(goal),
        budget,
    )
}

/// R9269000: what `solve_chain` found: its report, and every value its end states reach, each with the first
/// `PUZZLE_CHAIN_PATHS` lines there when it had no goal.
pub(super) struct ChainReport {
    pub(super) report: SolveReport,
    pub(super) outcomes: BTreeMap<FamilyValues, Vec<Vec<Action>>>,
}

/// R9269000: `path` up to where it solves `position` for `goal`, without the moves it does so without.
pub(super) fn trimmed(position: &GamePosition, goal: Goal, path: &[Action]) -> Option<Vec<Action>> {
    let stop = goal.stop(PuzzlePolicy::V1);
    let root = build_puzzle_game(position, stop).ok()?;
    let walk = Walk::new(root, position.active, Some(goal), stop, 0);
    let first = (1..=path.len()).find(|&to| walk.wins(goal, &path[..to]))?;
    Some(walk.trim(goal, path[..first].to_vec()))
}

/// R9269000: whether `line` solves `position` for `goal`, and how often its moves do in another order.
pub(super) fn try_line(position: &GamePosition, goal: Goal, line: &[Action]) -> Option<OrderShare> {
    let stop = goal.stop(PuzzlePolicy::V1);
    let root = build_puzzle_game(position, stop).ok()?;
    let walk = Walk::new(root, position.active, Some(goal), stop, 0);
    walk.wins(goal, line)
        .then(|| walk.order_share(goal, line, &position.seed))
}

/// `try_line` without the other orders.
pub(super) fn line_wins(position: &GamePosition, goal: Goal, line: &[Action]) -> bool {
    let stop = goal.stop(PuzzlePolicy::V1);
    build_puzzle_game(position, stop)
        .is_ok_and(|root| Walk::new(root, position.active, Some(goal), stop, 0).wins(goal, line))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Full,
    Bounded(usize),
    Chain(Goal),
}

fn walk(
    position: &GamePosition,
    goal: Option<Goal>,
    stop: PuzzleStop,
    mode: Mode,
    budget: u64,
) -> Result<ChainReport, String> {
    let root = build_puzzle_game(position, stop)
        .map_err(|why| format!("the puzzle's position is refused: {why}"))?;
    let bound = goal
        .filter(|_| matches!(mode, Mode::Bounded(_)))
        .and_then(|goal| Bound::of(position, &root, goal));
    let mut walk = Walk::new(root, position.active, goal, stop, budget);
    walk.mode = mode;
    walk.order_free = bound.is_some() || matches!(mode, Mode::Chain(_));
    walk.bound = bound;
    walk.most = match mode {
        Mode::Full => None,
        Mode::Bounded(most) => Some(most),
        Mode::Chain(_) => goal.map(|_| 1),
    };
    let root_key = walk.key(&walk.root);
    walk.visited.insert(root_key);
    let start = walk.root.clone();
    if walk.bound.is_some() {
        walk.expand_bounded(start);
    } else {
        walk.expand(&start);
    }
    let outcomes = std::mem::take(&mut walk.outcomes);
    let outnumbered = walk.outnumbered();
    Ok(ChainReport {
        report: walk.report(&position.seed, outnumbered),
        outcomes,
    })
}

/// One state of the walk's stack and the next of its moves to try.
struct Frame {
    state: GameState,
    moves: Vec<ActionBody>,
    next: usize,
}

/// R8445001: a plain position's state with its moves tried: those that may still reach the goal, and those that
/// cannot.
struct Tried {
    ready: std::vec::IntoIter<(ActionBody, GameState)>,
    dead: Vec<ActionBody>,
    state: GameState,
}

struct Walk {
    root: GameState,
    solver: PlayerId,
    goal: Option<Goal>,
    stop: PuzzleStop,
    budget: u64,
    nodes: u64,
    stopped: bool,
    truncated: bool,
    open_ended: bool,
    visited: BTreeSet<u128>,
    ends: BTreeSet<u128>,
    max_depth: u32,
    path: Vec<Action>,
    best: Option<FamilyValues>,
    winning: BTreeSet<u128>,
    solutions: Vec<Solution>,
    more: bool,
    drew_rng: bool,
    line: Option<Vec<Action>>,
    bound: Option<Bound>,
    ruled_out: u64,
    most: Option<usize>,
    order_free: bool,
    mode: Mode,
    near: BTreeSet<u128>,
    outcomes: BTreeMap<FamilyValues, Vec<Vec<Action>>>,
}

impl Walk {
    fn new(root: GameState, solver: PlayerId, goal: Option<Goal>, stop: PuzzleStop, budget: u64) -> Walk {
        Walk {
            root,
            solver,
            goal,
            stop,
            budget,
            nodes: 0,
            stopped: false,
            truncated: false,
            open_ended: false,
            visited: BTreeSet::new(),
            ends: BTreeSet::new(),
            max_depth: 0,
            path: Vec::new(),
            best: None,
            winning: BTreeSet::new(),
            solutions: Vec::new(),
            more: false,
            drew_rng: false,
            line: None,
            bound: None,
            ruled_out: 0,
            most: None,
            order_free: false,
            mode: Mode::Full,
            near: BTreeSet::new(),
            outcomes: BTreeMap::new(),
        }
    }

    /// R8353000: the key a state is walked once under; R8445001: a plain position's reads no order of play, since
    /// none of its cards do.
    fn key(&self, state: &GameState) -> u128 {
        if matches!(self.mode, Mode::Chain(_)) {
            chain_key(state)
        } else if self.order_free {
            order_free_key(state)
        } else {
            transposition_key(state)
        }
    }

    /// R8353000: every move, depth first in the listing's order; a visited state is not expanded again. The
    /// walk keeps its own stack, one frame a move deep, so a long line costs heap, not the thread's stack.
    fn expand(&mut self, start: &GameState) {
        let mut stack: Vec<Frame> = vec![self.frame(start.clone())];
        // R9269002: a state Submit solves submits itself, so no line goes on from it.
        while let Some(top) = stack.len().checked_sub(1) {
            let Some(body) = stack[top].moves.get(stack[top].next).cloned() else {
                stack.pop();
                if !stack.is_empty() {
                    self.path.pop();
                }
                continue;
            };
            stack[top].next += 1;
            if self.nodes >= self.budget {
                self.stopped = true;
                return;
            }
            self.nodes += 1;
            let depth = self.path.len();
            let action = Action::new(body, self.solver, format!("solve-{depth}"));
            let result = reduce(&stack[top].state, &action);
            if result.error.is_some() {
                continue;
            }
            self.path.push(action);
            self.max_depth = self.max_depth.max(self.path.len() as u32);
            let mut next = result.state;
            // R8353000: no rule reads the nonce history but the refusal of a repeat, and a line's nonces are its
            // depths, so a state carries none on: the history would be cloned and compared at every node.
            next.applied.clear();
            // R8353000: Submit ends a line only once the game ends; a prompt parking the turn's end is walked on.
            if next.result.is_some() {
                self.end(&next);
                self.path.pop();
                if self.outnumbered() {
                    return;
                }
            } else if self.path.len() >= PUZZLE_LOG_MAX_ACTIONS {
                // R8354007: no longer log is judged, so the line is cut and the search unfinished.
                self.truncated = true;
                self.path.pop();
            } else if self.visited.insert(self.key(&next)) {
                let mut frame = self.frame(next);
                match self.submits_itself(&mut frame) {
                    None => return,
                    Some(true) => {
                        self.path.pop();
                        if self.outnumbered() {
                            return;
                        }
                    }
                    Some(false) => stack.push(frame),
                }
            } else {
                self.path.pop();
            }
        }
    }

    /// R9269002: Submit, tried before `frame`'s other moves: whether it solves the puzzle, which ends the line
    /// there. One that ends the game unsolved is done with, and one that opens a prompt stays a move to walk.
    /// `None` when the budget is out.
    fn submits_itself(&mut self, frame: &mut Frame) -> Option<bool> {
        let Some(goal) = self.goal else {
            return Some(false);
        };
        let Some(at) = frame.moves.iter().position(|body| *body == ActionBody::EndTurn) else {
            return Some(false);
        };
        if self.nodes >= self.budget {
            self.stopped = true;
            return None;
        }
        self.nodes += 1;
        let action = self.action(ActionBody::EndTurn);
        let result = reduce(&frame.state, &action);
        if result.error.is_some() || result.state.result.is_none() {
            return Some(false);
        }
        frame.moves.remove(at);
        let mut end = result.state;
        end.applied.clear();
        self.path.push(action);
        self.max_depth = self.max_depth.max(self.path.len() as u32);
        self.end(&end);
        self.path.pop();
        Some(read_goal(&end, self.solver, goal).0)
    }

    /// R8445001: `expand` over a plain position. Each state's moves are all tried before any is followed, and one
    /// the bound rules out stays ruled out after every move apart from it, untried.
    fn expand_bounded(&mut self, start: GameState) {
        let Some(root) = self.tried(start, Vec::new()) else {
            return;
        };
        let mut stack = vec![root];
        while let Some(top) = stack.last_mut() {
            let Some((body, next)) = top.ready.next() else {
                stack.pop();
                self.path.pop();
                continue;
            };
            let dead = top.dead.iter().filter(|other| apart(&top.state, other, &body));
            let dead: Vec<ActionBody> = dead.cloned().collect();
            if !self.visited.insert(self.key(&next)) {
                continue;
            }
            let action = self.action(body);
            self.path.push(action);
            let Some(tried) = self.tried(next, dead) else {
                return;
            };
            stack.push(tried);
        }
    }

    fn action(&self, body: ActionBody) -> Action {
        Action::new(body, self.solver, format!("solve-{}", self.path.len()))
    }

    fn tried(&mut self, state: GameState, mut dead: Vec<ActionBody>) -> Option<Tried> {
        let mut frame = self.frame(state);
        let mut ready = Vec::new();
        if !self.path.is_empty()
            && self.bound.as_ref()?.submits(&frame.state)
            && self.submits_itself(&mut frame)?
        {
            return (!self.outnumbered()).then(|| Tried {
                ready: Vec::new().into_iter(),
                dead,
                state: frame.state,
            });
        }
        for body in frame.moves {
            let submits = matches!(body, ActionBody::EndTurn);
            let bound = self.bound.as_ref()?;
            if dead.contains(&body) || (submits && !bound.submits(&frame.state)) {
                self.ruled_out += 1;
                continue;
            }
            if self.nodes >= self.budget {
                self.stopped = true;
                return None;
            }
            self.nodes += 1;
            let action = self.action(body);
            let result = reduce(&frame.state, &action);
            if result.error.is_some() {
                continue;
            }
            let mut next = result.state;
            next.applied.clear();
            self.max_depth = self.max_depth.max(self.path.len() as u32 + 1);
            if next.result.is_some() {
                self.path.push(action);
                self.end(&next);
                self.path.pop();
                if self.outnumbered() {
                    return None;
                }
            } else if self.path.len() + 1 >= PUZZLE_LOG_MAX_ACTIONS {
                self.truncated = true;
            } else if self.bound.as_ref()?.reaches(&next) {
                ready.push((action.body, next));
            } else {
                self.ruled_out += 1;
                dead.push(action.body);
            }
        }
        Some(Tried {
            ready: ready.into_iter(),
            dead,
            state: frame.state,
        })
    }

    fn outnumbered(&self) -> bool {
        // `more` says only that there are more than the cap keeps.
        self.most
            .is_some_and(|most| self.solutions.len() > most || (self.more && most <= SOLVER_SOLUTION_CAP))
    }

    /// A state about to be expanded: its moves, and whether it is open-ended or a listing of it was cut.
    fn frame(&mut self, state: GameState) -> Frame {
        if state
            .pending
            .as_ref()
            .is_some_and(|pending| matches!(pending.kind, PromptKind::Craft | PromptKind::Market))
        {
            self.open_ended = true;
        }
        if legal_actions_truncated(&state, self.solver) {
            self.truncated = true;
        }
        Frame {
            moves: self.moves(&state),
            state,
            next: 0,
        }
    }

    /// Every listed move the judge folds (R8352004) but a concession, alike lanes merged (R8353001).
    fn moves(&self, state: &GameState) -> Vec<ActionBody> {
        let moves: Vec<ActionBody> = legal_actions(state, self.solver)
            .into_iter()
            .filter(|body| is_solver_move(body) && !matches!(body, ActionBody::Concede))
            .filter(|body| match self.mode {
                Mode::Chain(goal) => self.serves(goal, body),
                _ => true,
            })
            .collect();
        let laned = moves
            .iter()
            .filter(|body| lane_choice(body, state).is_some())
            .count();
        if laned < 2 || !self.lanes_merge(state) {
            return moves;
        }
        let mut classes: BTreeSet<String> = BTreeSet::new();
        moves
            .into_iter()
            .filter(|body| match lane_class_key(state, self.solver, body) {
                Some(key) => classes.insert(key),
                None => true,
            })
            .collect()
    }

    /// R9269001: whether `body` can serve a chain deal's goal.
    fn serves(&self, goal: Goal, body: &ActionBody) -> bool {
        let enemy = opponent_of(self.solver);
        let at_enemy_hero = match body {
            ActionBody::Attack { target_id, .. } => *target_id == format!("hero-{enemy}"),
            ActionBody::Play { targets, .. } => targets
                .iter()
                .flatten()
                .any(|target| matches!(target, Selection::Hero { player } if *player == enemy)),
            _ => false,
        };
        goal != Goal::ClearBoard || !at_enemy_hero
    }

    /// R8353001: a Submit stop, no zone-keyed record and no lane-aware card.
    fn lanes_merge(&self, state: &GameState) -> bool {
        if self.stop != PuzzleStop::AfterSubmit {
            return false;
        }
        let zone_keyed = !state.reserved.is_empty()
            || state.homes.as_ref().is_some_and(|homes| !homes.is_empty())
            || state.black_hole.is_some()
            || state.slashed_lane.is_some()
            || state.both_halves.is_some()
            || !state.delayed.is_empty()
            || state.delayed_hits.as_ref().is_some_and(|hits| !hits.is_empty())
            || PLAYER_IDS.into_iter().any(|player| {
                let side = &state.players[player];
                side.backrow_piles.is_some()
                    || side
                        .locks
                        .units
                        .iter()
                        .chain(side.locks.backrow.iter())
                        .any(|locked| *locked)
            });
        if zone_keyed {
            return false;
        }
        if state.transient_defs.values().any(def_is_lane_aware) {
            return false;
        }
        let aware_def = every_card(state)
            .into_iter()
            .any(|card| find_def(Some(state), &card.def_id).is_none_or(def_is_lane_aware));
        // A keyword a standing unit was given, which its definition does not show.
        let aware_unit = PLAYER_IDS.into_iter().any(|player| {
            active_units_of(state, player).into_iter().any(|unit| {
                unit_view(state, unit)
                    .keywords
                    .iter()
                    .any(|keyword| SOLVER_LANE_KEYWORDS.contains(&keyword.kind()))
            })
        });
        !aware_def && !aware_unit
    }

    fn end(&mut self, end: &GameState) {
        let chained = matches!(self.mode, Mode::Chain(_));
        self.ends.insert(if chained {
            chain_key(end)
        } else {
            transposition_key(end)
        });
        let values = self.values(end);
        self.best = Some(match self.best {
            None => values,
            Some(best) => better(best, values),
        });
        if matches!(self.mode, Mode::Chain(_)) {
            let paths = self.outcomes.entry(values).or_default();
            if self.goal.is_none() && paths.len() < PUZZLE_CHAIN_PATHS {
                paths.push(self.path.clone());
            }
        }
        let Some(goal) = self.goal else {
            return;
        };
        if !read_goal(end, self.solver, goal).0 {
            if self.near.len() < SOLVER_NEAR_MISS_CAP && self.nearly(goal, end, values) {
                self.near.insert(if chained {
                    chain_key(end)
                } else {
                    end_state_key(end)
                });
            }
            return;
        }
        let drew = end.rng_cursor != self.root.rng_cursor;
        self.drew_rng |= drew;
        let (line, end_key) = if chained {
            self.answer(goal)
        } else {
            (self.path.clone(), end_state_key(end))
        };
        self.line.get_or_insert_with(|| line.clone());
        if self.winning.contains(&end_key) {
            return;
        }
        if self.solutions.len() < SOLVER_SOLUTION_CAP {
            self.winning.insert(end_key);
            self.solutions.push(Solution {
                values,
                drew_rng: drew,
            });
        } else {
            self.more = true;
        }
    }

    /// R9269000: the winning path without the moves it wins without, and the key of the moves left, in any order:
    /// a win with a needless attack thrown in is the same answer, and so is one that plays the other of two copies.
    fn answer(&self, goal: Goal) -> (Vec<Action>, u128) {
        let line = self.trim(goal, self.path.clone());
        let hand = &self.root.players[self.solver].hand;
        let mut moves: Vec<String> = line
            .iter()
            .map(|action| {
                let mut body = action.body.clone();
                if let ActionBody::Play { instance_id, .. } = &mut body
                    && let Some(card) = hand.iter().find(|card| card.id == *instance_id)
                {
                    instance_id.clone_from(&card.def_id);
                }
                canonical(&json!(body))
            })
            .collect();
        moves.sort();
        let key = fnv1a128(moves.join("\n").as_bytes());
        (line, key)
    }

    /// R9269000: a winning line without the moves it wins without.
    fn trim(&self, goal: Goal, mut line: Vec<Action>) -> Vec<Action> {
        let mut at = 0;
        while at < line.len() {
            let mut shorter = line.clone();
            shorter.remove(at);
            if self.wins(goal, &shorter) {
                line = shorter;
            } else {
                at += 1;
            }
        }
        line
    }

    /// R9269001: whether a failed end state is one step from `goal`: the goal met by a hero that died of it, or
    /// short by at most `SOLVER_NEAR_MISS` health, one Unit or one lane with the hero alive.
    fn nearly(&self, goal: Goal, end: &GameState, values: FamilyValues) -> bool {
        let short = end.players[opponent_of(self.solver)].hero.health;
        match goal {
            Goal::Lethal | Goal::Win => {
                if values.hero_dead {
                    values.enemy_dead
                } else {
                    short <= SOLVER_NEAR_MISS
                }
            }
            Goal::ClearBoard => values.enemy_units == i32::from(!values.hero_dead),
            Goal::Survive => values.hero_dead && values.health > -SOLVER_NEAR_MISS,
            Goal::ReachHealth { n } => !values.hero_dead && values.health >= n - SOLVER_NEAR_MISS,
            Goal::Mirror => !values.hero_dead && values.mirror_distance == 1,
        }
    }

    fn values(&self, end: &GameState) -> FamilyValues {
        let enemy = opponent_of(self.solver);
        let guard = |state: &GameState| state.players[enemy].hero.health + state.players[enemy].hero.armor;
        let standing = |player: PlayerId| unit_row(end, player).iter().flatten().count() as i32;
        let ours = unit_row(end, self.solver);
        let theirs = unit_row(end, enemy);
        let mut mirror_distance = ours
            .iter()
            .zip(theirs.iter())
            .filter(|(mine, other)| match (mine, other) {
                (None, None) => false,
                (Some(mine), Some(other)) => mirror_face(end, mine) != mirror_face(end, other),
                _ => true,
            })
            .count() as i32;
        if ours.iter().chain(theirs.iter()).all(Option::is_none) {
            mirror_distance = 1;
        }
        let won = end
            .result
            .is_some_and(|result| result.winner == Winner::from(self.solver));
        let hero_dead = end
            .result
            .is_some_and(|result| result.winner == Winner::from(enemy))
            || end.players[self.solver].hero.health <= 0;
        FamilyValues {
            enemy_damage: guard(&self.root) - guard(end),
            enemy_dead: end.players[enemy].hero.health <= 0,
            enemy_units: standing(enemy),
            own_units: standing(self.solver),
            mirror_distance,
            health: end.players[self.solver].hero.health,
            won,
            hero_dead,
        }
    }

    fn report(self, seed: &str, outnumbered: bool) -> SolveReport {
        let order_share = match (self.goal, &self.line) {
            (Some(goal), Some(line)) => Some(self.order_share(goal, line, seed)),
            _ => None,
        };
        let budget_spent = self.stopped;
        SolveReport {
            finished: !budget_spent && !self.truncated && !self.open_ended && !outnumbered,
            budget_spent,
            truncated: self.truncated,
            open_ended: self.open_ended,
            outnumbered,
            budget: self.budget,
            nodes_used: self.nodes,
            ruled_out: self.ruled_out,
            tree: TreeSize {
                states: self.visited.len() as u64,
                end_states: self.ends.len() as u64,
                max_depth: self.max_depth,
            },
            best: self.best,
            goal: self.goal.map(|goal| GoalReport {
                goal,
                solutions: self.solutions.clone(),
                more: self.more,
                drew_rng: self.drew_rng,
                line: self.line.clone(),
                order_share,
                near_misses: self.near.len() as u32,
            }),
        }
    }

    /// R8353003: moves (an action and its answers) shuffled on the seed's stream, Submit kept last.
    fn order_share(&self, goal: Goal, line: &[Action], seed: &str) -> OrderShare {
        let mut moves: Vec<Vec<Action>> = Vec::new();
        for action in line {
            match (&action.body, moves.last_mut()) {
                (ActionBody::Answer { .. }, Some(last)) => last.push(action.clone()),
                _ => moves.push(vec![action.clone()]),
            }
        }
        let submit = moves
            .last()
            .filter(|last| matches!(last[0].body, ActionBody::EndTurn))
            .cloned();
        if submit.is_some() {
            moves.pop();
        }
        let mut rng = Rng::new(&format!("{seed}{ORDER_STREAM}"), 0);
        let mut won = 0;
        for _ in 0..SOLVER_ORDER_SAMPLES {
            let mut order: Vec<Action> = rng.shuffle(&moves).into_iter().flatten().collect();
            order.extend(submit.iter().flatten().cloned());
            if self.wins(goal, &order) {
                won += 1;
            }
        }
        OrderShare {
            tried: SOLVER_ORDER_SAMPLES,
            won,
        }
    }

    fn wins(&self, goal: Goal, line: &[Action]) -> bool {
        let mut state = self.root.clone();
        for (at, action) in line.iter().enumerate() {
            if state.result.is_some() {
                return false;
            }
            let fresh = Action::new(action.body.clone(), self.solver, format!("solve-{at}"));
            let result = reduce(&state, &fresh);
            if result.error.is_some() {
                return false;
            }
            state = result.state;
        }
        read_goal(&state, self.solver, goal).0
    }
}

/// R8353003: each family's better value.
fn better(best: FamilyValues, other: FamilyValues) -> FamilyValues {
    FamilyValues {
        enemy_damage: best.enemy_damage.max(other.enemy_damage),
        enemy_dead: best.enemy_dead || other.enemy_dead,
        enemy_units: best.enemy_units.min(other.enemy_units),
        own_units: best.own_units.max(other.own_units),
        mirror_distance: best.mirror_distance.min(other.mirror_distance),
        health: best.health.max(other.health),
        won: best.won || other.won,
        hero_dead: best.hero_dead && other.hero_dead,
    }
}

fn fnv1a128(bytes: &[u8]) -> u128 {
    bytes.iter().fold(FNV128_OFFSET, |hash, byte| {
        (hash ^ u128::from(*byte)).wrapping_mul(FNV128_PRIME)
    })
}

/// R8353000: the whole state but its nonce history; ids, `nextId` and sequence numbers are read by rules.
pub fn transposition_key(state: &GameState) -> u128 {
    let mut without = None;
    if !state.applied.is_empty() {
        let mut keyed = state.clone();
        keyed.applied.clear();
        without = Some(keyed);
    }
    match serde_json::to_string(without.as_ref().unwrap_or(state)) {
        Ok(text) => fnv1a128(text.as_bytes()),
        Err(error) => panic!("transposition_key: a GameState did not serialize: {error}"),
    }
}

/// R9269000: a chain board's state by all its cards read: each side's Units, hand, hero and mana. Who hurt a Unit
/// last and what the turn has seen so far are play order, which none of them reads, and two copies in a hand are
/// one card twice.
fn chain_key(state: &GameState) -> u128 {
    if state.pending.is_some() {
        return order_free_key(state);
    }
    let sides: Vec<_> = PLAYER_IDS
        .into_iter()
        .map(|player| {
            let side = &state.players[player];
            let read = |card: &CardInstance| {
                let mut card = card.clone();
                card.last_damaged_by = None;
                card
            };
            let units: Vec<Vec<CardInstance>> = side
                .units
                .iter()
                .map(|pile| pile.iter().flatten().map(read).collect())
                .collect();
            let mut hand: Vec<String> = side
                .hand
                .iter()
                .map(|card| {
                    let mut card = read(card);
                    card.id.clear();
                    canonical(&json!(card))
                })
                .collect();
            hand.sort();
            (&side.hero, &side.mana, units, hand)
        })
        .collect();
    match serde_json::to_string(&(sides, &state.result, state.rng_cursor)) {
        Ok(text) => fnv1a128(text.as_bytes()),
        Err(error) => panic!("chain_key: a GameState did not serialize: {error}"),
    }
}

/// R8445001: whether two moves of a plain position's `state` reach one state in either order, each still legal
/// after the other: they touch no Unit in common and do not both fill a lane. A hero only adds up what it takes.
fn apart(state: &GameState, a: &ActionBody, b: &ActionBody) -> bool {
    let (Some(one), Some(other)) = (touched(state, a), touched(state, b)) else {
        return false;
    };
    !(one.fills && other.fills) && one.ids.iter().all(|id| !other.ids.contains(id))
}

struct Touched<'a> {
    ids: Vec<&'a str>,
    fills: bool,
}

/// The cards a plain position's move reads or changes, or `None` where that is more than it names: a Cleave, or a
/// move no plain card has.
fn touched<'a>(state: &GameState, body: &'a ActionBody) -> Option<Touched<'a>> {
    match body {
        ActionBody::Play {
            instance_id,
            targets,
            modes: None,
            ..
        } => {
            let mut ids = vec![instance_id.as_str()];
            for target in targets.iter().flatten() {
                match target {
                    Selection::Instance { instance_id } => ids.push(instance_id),
                    Selection::Hero { .. } => {}
                    _ => return None,
                }
            }
            Some(Touched {
                ids,
                fills: targets.iter().flatten().next().is_none(),
            })
        }
        ActionBody::Attack {
            attacker_id,
            target_id,
        } => {
            let attacker = find_instance(state, attacker_id)?;
            (!unit_has(state, attacker, KeywordKind::Cleave)).then(|| Touched {
                ids: vec![attacker_id, target_id],
                fills: false,
            })
        }
        ActionBody::SwitchPosition { instance_id } => Some(Touched {
            ids: vec![instance_id],
            fills: false,
        }),
        _ => None,
    }
}

/// R8353001: an end state with its cards renamed in zone order and its id and sequence counters dropped.
/// R8354005: a game that ended mid-action drops what that action left unfinished. R8354006: an order of play
/// that reached it is no part of it.
pub fn end_state_key(state: &GameState) -> u128 {
    order_free_key(state)
}

/// `end_state_key`'s reading of any state, a line still to walk among them (R8445001).
fn order_free_key(state: &GameState) -> u128 {
    let settled = settled(state);
    let state = &settled;
    let mut labels: Vec<(String, String)> = Vec::new();
    for card in every_card(state) {
        if !labels.iter().any(|(id, _)| *id == card.id) {
            let label = format!("#{}", labels.len());
            labels.push((card.id.clone(), label));
        }
    }
    let mut value = match serde_json::to_value(state) {
        Ok(value) => value,
        Err(error) => panic!("end_state_key: a GameState did not serialize: {error}"),
    };
    label_held_cards(&value, &mut labels);
    if let Value::Object(map) = &mut value {
        for key in ["applied", "nextId", "nextSeq"] {
            map.remove(key);
        }
    }
    relabel(&mut value, &labels);
    unordered(&mut value);
    fnv1a128(canonical(&value).as_bytes())
}

/// R8354005: an ended game's undispatched events dropped and each card still resolving put at the end of its
/// side's graveyard, as a graveyard card, so the hit that ended it does not tell two lines apart. R8354006: then
/// each graveyard and exile sorted by what its cards are, since the order they arrived in is play order.
fn settled(state: &GameState) -> GameState {
    let mut settled = state.clone();
    let ended = settled.result.is_some();
    if ended {
        settled.dispatch.clear();
        // R8365001: no trigger still queued runs once the game has ended.
        settled.trigger_queue.clear();
    }
    if ended || settled.pending.is_none() {
        for player in PLAYER_IDS {
            let side = &mut settled.players[player];
            if ended {
                let resolving = std::mem::take(&mut side.resolving);
                side.graveyard.extend(resolving.into_iter().map(|mut card| {
                    card.zone = Zone::Graveyard { player };
                    card
                }));
            }
            for card in side.graveyard.iter_mut().chain(side.exile.iter_mut()) {
                // R4592002: an unstamped origin reads as the owner's, as a stamped one does.
                if card.started_in == Some(card.owner) {
                    card.started_in = None;
                }
            }
            side.graveyard.sort_by_cached_key(content_key);
            side.exile.sort_by_cached_key(content_key);
        }
    }
    settled
}

/// R8354006: a card as canonical text without its id.
fn content_key(card: &CardInstance) -> String {
    let mut value = match serde_json::to_value(card) {
        Ok(value) => value,
        Err(error) => panic!("content_key: a card did not serialize: {error}"),
    };
    if let Value::Object(map) = &mut value {
        map.remove("id");
    }
    canonical(&value)
}

/// R8354006: an end state's records of the order things happened in, renamed, dropped or sorted: the last
/// spell, face-up play and element, each card's field-exit sequence, and the turn's plays, deaths and attackers.
fn unordered(value: &mut Value) {
    let Value::Object(map) = value else {
        return;
    };
    map.remove("lastSpell");
    // R8365001: a win condition's card, whichever id its modifier took.
    if let Some(Value::Object(cards)) = map.get_mut("winCards") {
        let mut named: Vec<Value> = std::mem::take(cards).into_iter().map(|(_, card)| card).collect();
        named.sort_by_cached_key(canonical);
        map.insert("winCards".to_string(), Value::Array(named));
    }
    if let Some(Value::Object(exits)) = map.get_mut("fieldExits")
        && let Some(Value::Object(last)) = exits.get_mut("last")
    {
        for at in last.values_mut() {
            *at = Value::Bool(true);
        }
    }
    let Some(Value::Object(players)) = map.get_mut("players") else {
        return;
    };
    for side in players.values_mut() {
        if let Some(Value::Object(log)) = side.get_mut("gameLog") {
            for key in ["lastFaceUpPlay", "lastElement", "playBeforeLast"] {
                log.remove(key);
            }
        }
        for (record, key) in [
            ("turnLog", "playedIds"),
            ("turnLog", "costsPaid"),
            ("turnLog", "attackers"),
            ("recursion", "played"),
            ("recursion", "deaths"),
        ] {
            if let Some(Value::Array(items)) = side.get_mut(record).and_then(|inner| inner.get_mut(key)) {
                items.sort_by_cached_key(canonical);
            }
        }
    }
}

/// Labels each card held outside the zones, in serialization order.
fn label_held_cards(value: &Value, labels: &mut Vec<(String, String)>) {
    match value {
        Value::Object(map) => {
            if let (Some(Value::String(id)), true, true) =
                (map.get("id"), map.contains_key("defId"), map.contains_key("zone"))
                && label_of(labels, id).is_none()
            {
                let label = format!("#{}", labels.len());
                labels.push((id.clone(), label));
            }
            for inner in map.values() {
                label_held_cards(inner, labels);
            }
        }
        Value::Array(items) => {
            for item in items {
                label_held_cards(item, labels);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

fn label_of<'a>(labels: &'a [(String, String)], text: &str) -> Option<&'a str> {
    labels
        .iter()
        .find(|(id, _)| id == text)
        .map(|(_, label)| label.as_str())
}

fn relabel(value: &mut Value, labels: &[(String, String)]) {
    match value {
        Value::String(text) => {
            if let Some(label) = label_of(labels, text) {
                *text = label.to_string();
            }
        }
        Value::Array(items) => {
            for item in items {
                relabel(item, labels);
            }
        }
        Value::Object(map) => {
            map.remove("seq");
            let own_id = map.get("id").and_then(Value::as_str).map(str::to_string);
            if let Some(id) = own_id
                && label_of(labels, &id).is_none()
            {
                map.remove("id");
            }
            let renamed: Vec<(String, String)> = map
                .keys()
                .filter_map(|key| label_of(labels, key).map(|label| (key.clone(), label.to_string())))
                .collect();
            for (key, label) in renamed {
                if let Some(inner) = map.remove(&key) {
                    map.insert(label, inner);
                }
            }
            for inner in map.values_mut() {
                relabel(inner, labels);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

/// Every card in either side's zones, in zone order.
fn every_card(state: &GameState) -> Vec<&CardInstance> {
    let mut out: Vec<&CardInstance> = Vec::new();
    for player in PLAYER_IDS {
        let side = &state.players[player];
        out.extend(side.hand.iter());
        out.extend(side.units.iter().flatten().flatten());
        out.extend(side.backrow.iter().flatten());
        out.extend(side.backrow_piles.iter().flatten().flatten());
        out.extend(side.library.iter());
        out.extend(side.graveyard.iter());
        out.extend(side.exile.iter());
        out.extend(side.resolving.iter());
    }
    out
}

/// R8353001: a face naming a lane word or keyword, or holding a lane keyword.
fn def_is_lane_aware(def: &CardDef) -> bool {
    [&def.base, &def.radiant].into_iter().any(|face| {
        let text = face.text.to_lowercase();
        SOLVER_LANE_WORDS.iter().any(|word| text.contains(word))
            || SOLVER_LANE_KEYWORDS
                .iter()
                .any(|kind| text.contains(&kind.as_str().to_lowercase()))
            || face
                .keywords
                .iter()
                .any(|keyword| SOLVER_LANE_KEYWORDS.contains(&keyword.kind()))
    })
}

/// The side, row and lane a play or a Zone or Cell answer places in.
fn lane_choice(body: &ActionBody, state: &GameState) -> Option<(Option<PlayerId>, String, i32)> {
    match body {
        ActionBody::Play { zone: Some(zone), .. } => {
            Some((zone.player, zone.row.as_str().to_string(), zone.lane))
        }
        ActionBody::Answer { selection, .. }
            if state
                .pending
                .as_ref()
                .is_some_and(|pending| matches!(pending.kind, PromptKind::Zone | PromptKind::Cell)) =>
        {
            match selection.as_slice() {
                [Selection::Zone { player, row, lane }] => {
                    Some((Some(*player), row.as_str().to_string(), *lane))
                }
                _ => None,
            }
        }
        _ => None,
    }
}

/// R8353001: the move without its lane, its side and row, and its lane's signature.
fn lane_class_key(state: &GameState, solver: PlayerId, body: &ActionBody) -> Option<String> {
    let (side, row, lane) = lane_choice(body, state)?;
    let mut laneless = match serde_json::to_value(body) {
        Ok(value) => value,
        Err(error) => panic!("lane_class_key: an action did not serialize: {error}"),
    };
    strip_lane(&mut laneless);
    let side = side.unwrap_or(solver);
    Some(format!(
        "{}|{}|{row}|{}",
        canonical(&laneless),
        side.as_str(),
        lane_signature(state, lane)
    ))
}

fn strip_lane(value: &mut Value) {
    match value {
        Value::Object(map) => {
            map.remove("lane");
            for inner in map.values_mut() {
                strip_lane(inner);
            }
        }
        Value::Array(items) => {
            for item in items {
                strip_lane(item);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

/// R8353001: the lane and its neighbours' four zones each, an edge apart from an empty lane.
fn lane_signature(state: &GameState, lane: i32) -> String {
    let mut parts: Vec<String> = Vec::new();
    for at in [lane - 1, lane, lane + 1] {
        if !(1..=UNIT_ZONES).contains(&at) {
            parts.push("edge".to_string());
            continue;
        }
        let index = (at - 1) as usize;
        for player in PLAYER_IDS {
            let side = &state.players[player];
            let units: Vec<Value> = side
                .units
                .get(index)
                .cloned()
                .flatten()
                .unwrap_or_default()
                .iter()
                .map(placed)
                .collect();
            let backrow: Option<Value> = side.backrow.get(index).cloned().flatten().as_ref().map(placed);
            parts.push(canonical(&serde_json::json!([units, backrow])));
        }
    }
    parts.join("|")
}

fn placed(card: &CardInstance) -> Value {
    let mut value = match serde_json::to_value(card) {
        Ok(value) => value,
        Err(error) => panic!("placed: a card did not serialize: {error}"),
    };
    if let Value::Object(map) = &mut value {
        for key in ["id", "zone", "startedIn"] {
            map.remove(key);
        }
    }
    value
}
