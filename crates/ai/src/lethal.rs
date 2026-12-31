//! The lethal solver (SPEC §9.9): bounded search for a line winning this turn across all determinizations.
//!
//! Stages: (1) depth-first in move order for `AI_SEARCH.lethalQuickNodes`; (2) best-first ordered by
//! `ready_gap` (enemy hero life with Duos pool R964000 less ready attacks). A step the slice cannot pay
//! the surcharge of (`UNPAID_SURCHARGE`) leaves a walk cut, not exhausted, so stage 2 still runs (R4807000).
//! R5119000: stage 2 keeps its attackers ready at a gap above 0 (`Gaps::taunt_free`) and sets aside a child
//! whose dive has tried more than `AI_SEARCH.lethal_dive_moves` moves.
//!
//! Each walk's visited set reads `position_key`, `search_signature` with the units' lanes (R4806000). Proved
//! lines are verified across all determinizations and trimmed (`trim_lethal`, R1965000). R4788000: a
//! decision whose allowance was scaled down hands the walk a reach past it (`find_lethal_reaching`).

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;

use indexmap::IndexSet;
use jackioh_engine::{
    ActionBody, AttackTarget, CardInstance, ExertionKind, GameState, KeywordKind, Phase, PlayerId, Rng,
    acting_units_of, active_units_of, attack_restriction, attacks_per_turn, can_attack, can_lose,
    effective_life, find_instance, has_exertion, is_sick, legal_actions, unit_has, unit_view,
};

use crate::candidates::lethal_candidate_actions;
use crate::config::{
    AI_CRIT_LETHAL_RESEEDS, AI_CRIT_RESEED_MARK, AI_EVAL, AI_SEARCH, EvalWeights,
    LETHAL_HINT_DETERMINIZATIONS, LETHAL_HINT_NODES, LETHAL_HINT_SEED,
};
use crate::crits::chance_crits_in_play;
use crate::determinize::{DeterminizeOptions, det_ground, determinize_on};
use crate::evaluate::{Prices, barred_from_hero, damage_past_taunts_with, deft_in_defense, hero_swings};
use crate::observe::redact;
use crate::simulate::{
    LineStatus, UNPAID_SURCHARGE, create_node_counter, create_sub_counter, create_tally_counter, line_status,
    note_sim_panic, position_key, simulate, simulate_walk,
};
use crate::types::{NodeCounter, StoppedBy};
use crate::unstoppable::sure_step;

struct Frame {
    state: Rc<GameState>,
    line: Rc<Vec<ActionBody>>,
    action: ActionBody,
}

struct Open {
    state: Rc<GameState>,
    line: Vec<ActionBody>,
    gap: f64,
    taunt_free: f64,
    branch: usize,
}

struct Branch {
    parent: usize,
    gap: f64,
    dive: usize,
    aside: bool,
}

fn below_aside(branches: &[Branch], mut branch: usize) -> bool {
    while let Some(at) = branches.get(branch) {
        if at.aside {
            return true;
        }
        if at.parent == branch {
            return false;
        }
        branch = at.parent;
    }
    false
}

/// R5119000: counts an expansion's `tried` moves at `gap` against `branch` and each branch above it whose
/// parent stands no closer, and sets aside each whose count passes `dive_moves`.
fn charge_dive(branches: &mut [Branch], mut branch: usize, gap: f64, tried: usize, dive_moves: usize) {
    while let Some(parent) = branches.get(branch).map(|at| at.parent) {
        if parent == branch {
            return;
        }
        let flat = branches.get(parent).is_some_and(|up| gap >= up.gap);
        if flat && let Some(at) = branches.get_mut(branch) {
            at.dive += tried;
            at.aside |= at.dive > dive_moves;
        }
        branch = parent;
    }
}

/// R7233000: the lethal hint alone walks `Sure` steps (`sure_step`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Steps {
    Any,
    Sure,
}

impl Steps {
    fn allow(self, before: &GameState, after: &GameState, seat: PlayerId) -> bool {
        match self {
            Steps::Any => true,
            Steps::Sure => sure_step(before, after, seat),
        }
    }
}

enum Walk {
    Line(Vec<ActionBody>),
    Exhausted,
    Cut,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Verdict {
    Lethal,
    Deeper,
    /// R4807000: wins here, but a step on another determinization has a surcharge the slice cannot pay.
    Unpaid,
    Dead,
}

/// The actions tried from a position: never ending the turn, and no position switch but a Deft unit's.
fn lethal_moves(state: &GameState, seat: PlayerId, prices: &Prices) -> Vec<ActionBody> {
    lethal_candidate_actions(state, seat, prices)
        .into_iter()
        .filter(|action| match action {
            ActionBody::EndTurn => false,
            // Jlore Jlards: a card bought with mana goes to the graveyard, so it wins nothing this turn.
            ActionBody::Buy { .. } => !crate::jlards::buys_for_later(state, action),
            ActionBody::SwitchPosition { instance_id } => deft_ready_switch(state, instance_id),
            _ => true,
        })
        .collect()
}

/// R49: whether `instance_id` is a Deft unit in Defense Position with its attack unspent: its switch to
/// Attack spends only the exertion.
pub(crate) fn deft_ready_switch(state: &GameState, instance_id: &str) -> bool {
    find_instance(state, instance_id).is_some_and(|unit| {
        deft_in_defense(&unit_view(state, unit)) && has_exertion(state, unit, ExertionKind::Attack)
    })
}

fn push_moves(
    stack: &mut Vec<Frame>,
    state: Rc<GameState>,
    line: Rc<Vec<ActionBody>>,
    seat: PlayerId,
    prices: &Prices,
) {
    let moves = lethal_moves(&state, seat, prices);
    for action in moves.into_iter().rev() {
        stack.push(Frame {
            state: Rc::clone(&state),
            line: Rc::clone(&line),
            action,
        });
    }
}

/// Replays a lethal line on each of `worlds`: each action must be legal there and the line must end with
/// `seat` the winner. `None` when the counter ran out. `Unpaid` when a step's surcharge does not fit
/// `counter`'s slice (R4807000), else `Dead`. R5865501: a line that wins there, with a chance crit able to
/// roll before one of its steps (`luck` already, or on a world or `reseed`'s root), must also win on
/// `AI_CRIT_LETHAL_RESEEDS` copies of each of `reseed` whose rolls are drawn afresh.
fn wins_on(
    worlds: &[GameState],
    rolls: Rolls<'_>,
    seat: PlayerId,
    line: &[ActionBody],
    counter: &dyn NodeCounter,
    prices: &Prices,
    steps: Steps,
) -> Option<Verdict> {
    let Rolls { reseed, mut luck } = rolls;
    let verdict = replays_on(worlds, seat, line, counter, prices, steps, &mut luck)?;
    luck |= reseed.iter().any(chance_crits_in_play);
    if verdict != Verdict::Lethal || !luck {
        return Some(verdict);
    }
    let copies: Vec<GameState> = (1..=AI_CRIT_LETHAL_RESEEDS)
        .flat_map(|draw| reseed.iter().map(move |world| reseeded(world, draw)))
        .collect();
    replays_on(&copies, seat, line, counter, prices, steps, &mut luck)
}

/// R5865501: the worlds whose rolls `wins_on` draws afresh, and whether a chance crit could already roll.
#[derive(Clone, Copy)]
struct Rolls<'a> {
    reseed: &'a [GameState],
    luck: bool,
}

/// R5865501: `world` with its rolls drawn from a stream of its own, the `draw`th.
fn reseeded(world: &GameState, draw: usize) -> GameState {
    let mut copy = world.clone();
    copy.seed = format!("{}{AI_CRIT_RESEED_MARK}{draw}", world.seed);
    copy.rng_cursor = 0;
    copy
}

/// `wins_on`'s replay on each of `worlds`, setting `luck` when a chance crit could roll before a step.
fn replays_on(
    worlds: &[GameState],
    seat: PlayerId,
    line: &[ActionBody],
    counter: &dyn NodeCounter,
    prices: &Prices,
    steps: Steps,
    luck: &mut bool,
) -> Option<Verdict> {
    for det in worlds {
        let mut state = det.clone();
        for action in line {
            if state.result.is_some() {
                break;
            }
            if !legal_actions(&state, seat).iter().any(|legal| legal == action) {
                return Some(Verdict::Dead);
            }
            *luck = *luck || chance_crits_in_play(&state);
            match simulate(&state, seat, action, counter, prices) {
                None => return None,
                Some(Err(error)) if error == UNPAID_SURCHARGE => return Some(Verdict::Unpaid),
                Some(Err(_)) => return Some(Verdict::Dead),
                Some(Ok(next)) if !steps.allow(&state, &next, seat) => return Some(Verdict::Dead),
                Some(Ok(next)) => state = next,
            }
        }
        if state
            .result
            .is_none_or(|result| result.winner.player() != Some(seat))
        {
            return Some(Verdict::Dead);
        }
    }
    Some(Verdict::Lethal)
}

fn has_attack(state: &GameState, unit: &CardInstance) -> bool {
    if !has_exertion(state, unit, ExertionKind::Attack) {
        return false;
    }
    let enemy = unit.controller.opponent();
    if can_attack(state, unit, &AttackTarget::Hero { player: enemy }) {
        return true;
    }
    active_units_of(state, enemy).into_iter().any(|instance| {
        can_attack(
            state,
            unit,
            &AttackTarget::Unit {
                instance: instance.clone(),
            },
        )
    })
}

/// Whether `unit` may hit enemy hero once Taunts clear (§4.2, Gauntlet R1849005, Charge/Rush §6.1,
/// Iron Mandate's bar R8389001).
fn may_hit_hero(state: &GameState, unit: &CardInstance) -> bool {
    let hero = AttackTarget::Hero {
        player: unit.controller.opponent(),
    };
    attack_restriction(state, unit, &hero).is_ok()
        && !barred_from_hero(state, unit)
        && (!is_sick(state, unit) || unit_has(state, unit, KeywordKind::Charge))
}

/// R636: the attacks `unit` may still declare this turn.
fn attacks_left(state: &GameState, unit: &CardInstance) -> i32 {
    let spent = unit
        .exertion
        .attacks
        .unwrap_or(if unit.exertion.attacked { 1 } else { 0 });
    attacks_per_turn(state, unit) - spent
}

/// Gap to lethal: enemy hero life (with Duos pool R964000) less damage past Taunts (#1823), with the Burn
/// tick its hits leave counted (R5229000).
pub fn ready_gap(state: &GameState, seat: PlayerId) -> f64 {
    gaps(state, seat, &AI_EVAL).ready
}

/// R5229000: the weights the solver's gaps walk the Taunts at: `AI_EVAL` with the damage riders unread. A
/// rider's Burn ticks at the turn's end (R4154000), which the solver never reaches.
const LETHAL_WALK: EvalWeights = EvalWeights {
    damage_rider_read: false,
    ..AI_EVAL
};

struct Gaps {
    ready: f64,
    /// The enemy hero's life less every ready attack that may hit it once no Taunt walls it; unlike `ready`
    /// it reads the attacks through an open prompt.
    taunt_free: f64,
}

fn gaps(state: &GameState, seat: PlayerId, w: &EvalWeights) -> Gaps {
    let both = |gap: f64| Gaps {
        ready: gap,
        taunt_free: gap,
    };
    if let Some(result) = &state.result {
        return both(if result.winner.player() == Some(seat) {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        });
    }
    let opp = seat.opponent();
    // R2201000: a seat that cannot lose is infinitely far from lethal.
    if !can_lose(state, opp) {
        return both(f64::INFINITY);
    }
    let life = effective_life(state, opp);
    // No attack is listed outside the seat's own main phase.
    if state.active != seat || state.phase != Phase::Main {
        return both(f64::from(life));
    }
    // Fused scripts are built on lookup (SURFACE §6.6).
    let mut attacks: Vec<(&CardInstance, i32, bool)> = Vec::new();
    let mut free = 0;
    // R4792000: while a Mayor acts each target is drawn (R1200): an attack counts only if the hero is its
    // only possible target.
    let drawn =
        crate::config::AI_REPLY.drawn_attacks && jackioh_engine::random_targets::targets_random(state);
    for unit in acting_units_of(state, seat) {
        // R5865500: a sure crit's double; a chance crit counts none.
        let attack = crate::crits::crit_strike(state, unit, unit_view(state, unit).attack);
        if attack > 0 && has_attack(state, unit) {
            let left = attacks_left(state, unit).max(0);
            // R8389002: a Flail unit's attacks go at Units but for one.
            let at_hero = if may_hit_hero(state, unit) {
                hero_swings(unit, left)
            } else {
                0
            };
            free += attack * at_hero;
            if !drawn || crate::candidates::draws_only_hero(state, unit) {
                attacks.extend((0..left).map(|n| (unit, attack, n < at_hero)));
            }
        }
    }
    let ready = if state.pending.is_some() {
        life
    } else {
        life - damage_past_taunts_with(state, opp, &attacks, w)
    };
    Gaps {
        ready: f64::from(ready),
        taunt_free: f64::from(life - free),
    }
}

/// What a new position means for the walk: a proved lethal, a position to search on from, a lethal the slice
/// cannot pay to prove (`Unpaid`), or neither. `None` when the counter ran out.
#[expect(
    clippy::too_many_arguments,
    reason = "the walk's position and its counters, each borrowed apart"
)]
fn judge(
    dets: &[GameState],
    seat: PlayerId,
    line: &[ActionBody],
    next: &GameState,
    root_turn: i32,
    visited: &mut IndexSet<String>,
    counter: &dyn NodeCounter,
    prices: &Prices,
    steps: Steps,
) -> Option<Verdict> {
    if let Some(result) = &next.result {
        if result.winner.player() != Some(seat) {
            return Some(Verdict::Dead);
        }
        let luck = chance_crits_in_play(next);
        return wins_on(
            dets.get(1..).unwrap_or_default(),
            Rolls { reseed: dets, luck },
            seat,
            line,
            counter,
            prices,
            steps,
        );
    }
    if line.len() as i32 >= AI_SEARCH.lethal_max_depth {
        return Some(Verdict::Dead);
    }
    if line_status(next, seat, root_turn) != LineStatus::Open {
        return Some(Verdict::Dead);
    }
    if !visited.insert(position_key(next, seat)) {
        return Some(Verdict::Dead);
    }
    Some(Verdict::Deeper)
}

/// Stage 1: depth-first in move order, with a visited set on `position_key` (R4806000). A step whose
/// surcharge the slice cannot pay is skipped like a refused one, but the walk then ends `Cut` (R4807000).
fn depth_first(
    dets: &[GameState],
    seat: PlayerId,
    counter: &dyn NodeCounter,
    prices: &Prices,
    steps: Steps,
) -> Walk {
    let root = &dets[0]; // `find_lethal` rules out an empty slice.
    let mut visited: IndexSet<String> = IndexSet::new();
    visited.insert(position_key(root, seat));
    let mut stack: Vec<Frame> = Vec::new();
    push_moves(
        &mut stack,
        Rc::new(root.clone()),
        Rc::new(Vec::new()),
        seat,
        prices,
    );

    let mut unpaid = false;
    while let Some(frame) = stack.pop() {
        let next = match simulate_walk(&frame.line, &frame.state, seat, &frame.action, counter, prices) {
            None => return Walk::Cut,
            Some(Err(error)) => {
                unpaid |= error == UNPAID_SURCHARGE;
                continue;
            }
            Some(Ok(next)) if !steps.allow(&frame.state, &next, seat) => continue,
            Some(Ok(next)) => next,
        };
        let mut line: Vec<ActionBody> = frame.line.as_ref().clone();
        line.push(frame.action.clone());
        let Some(verdict) = judge(
            dets,
            seat,
            &line,
            &next,
            root.turn,
            &mut visited,
            counter,
            prices,
            steps,
        ) else {
            return Walk::Cut;
        };
        match verdict {
            Verdict::Lethal => return Walk::Line(line),
            Verdict::Deeper => push_moves(&mut stack, next, Rc::new(line), seat, prices),
            Verdict::Unpaid => unpaid = true,
            Verdict::Dead => {}
        }
    }
    if unpaid { Walk::Cut } else { Walk::Exhausted }
}

/// Index of the open position to expand next: the smallest gap, then (R5119000) one below no set-aside
/// branch, then the longest line, then (R5119000, with `keep_attacks` at a gap above 0) the smallest
/// `taunt_free` gap, then the oldest.
fn next_open(open: &[Open], branches: &[Branch], keep_attacks: bool) -> usize {
    let mut best = 0usize;
    let mut best_aside = open
        .first()
        .is_some_and(|first| below_aside(branches, first.branch));
    for i in 1..open.len() {
        let (Some(a), Some(b)) = (open.get(i), open.get(best)) else {
            continue;
        };
        let a_aside = below_aside(branches, a.branch);
        let closer = a.gap < b.gap;
        let kept = a.gap == b.gap && !a_aside && best_aside;
        let tied = a.gap == b.gap && a_aside == best_aside;
        let deeper = tied && a.line.len() > b.line.len();
        let level = tied && a.line.len() == b.line.len();
        let by_free = level && keep_attacks && a.gap > 0.0;
        let freer = by_free && a.taunt_free < b.taunt_free;
        if closer || kept || deeper || freer {
            best = i;
            best_aside = a_aside;
        }
    }
    best
}

/// R5119000: opens `next`, reached by `line` from `parent`'s branch, on a branch of its own.
fn open_child(
    open: &mut Vec<Open>,
    branches: &mut Vec<Branch>,
    parent: usize,
    seat: PlayerId,
    next: impl Into<Rc<GameState>>,
    line: Vec<ActionBody>,
) {
    let next = next.into();
    let next_gaps = gaps(&next, seat, &LETHAL_WALK);
    branches.push(Branch {
        parent,
        gap: next_gaps.ready,
        dive: 0,
        aside: false,
    });
    open.push(Open {
        state: next,
        line,
        gap: next_gaps.ready,
        taunt_free: next_gaps.taunt_free,
        branch: branches.len() - 1,
    });
}

/// Stage 2: best-first by `ready_gap`, each expansion simulating its first AI_SEARCH.lethalWidth moves.
/// R4788000: `near` is the walk's allowance; once spent, the walk goes on only from a position whose ready
/// attacks already reach lethal (`ready_gap` at or under 0), on `far`, which also pays every proof of a line
/// that won on determinization 0. With `far` no wider than `near` the walk stops where `near` does.
fn best_first(
    dets: &[GameState],
    seat: PlayerId,
    near: &dyn NodeCounter,
    far: &dyn NodeCounter,
    prices: &Prices,
    steps: Steps,
) -> Walk {
    let root = &dets[0]; // `find_lethal` rules out an empty slice.
    let mut visited: IndexSet<String> = IndexSet::new();
    visited.insert(position_key(root, seat));
    let root_gaps = gaps(root, seat, &LETHAL_WALK);
    let mut open: Vec<Open> = vec![Open {
        state: Rc::new(root.clone()),
        line: Vec::new(),
        gap: root_gaps.ready,
        taunt_free: root_gaps.taunt_free,
        branch: 0,
    }];
    let mut branches: Vec<Branch> = vec![Branch {
        parent: 0,
        gap: root_gaps.ready,
        dive: 0,
        aside: false,
    }];
    let dive_moves = usize::try_from(AI_SEARCH.lethal_dive_moves).unwrap_or(usize::MAX);

    let mut near_spent = false;
    while !open.is_empty() {
        let node = open.remove(next_open(&open, &branches, AI_SEARCH.lethal_keep_attacks));
        let reaches = node.gap <= 0.0;
        if near_spent && !reaches {
            return Walk::Cut;
        }
        let counter = if reaches { far } else { near };
        let width = AI_SEARCH.lethal_width.max(0) as usize;
        let mut tried = 0usize;
        for action in lethal_moves(&node.state, seat, prices).into_iter().take(width) {
            tried += 1;
            let next = match simulate_walk(&node.line, &node.state, seat, &action, counter, prices) {
                None if reaches => return Walk::Cut,
                None => {
                    near_spent = true;
                    break;
                }
                Some(Err(_)) => continue,
                Some(Ok(next)) if !steps.allow(&node.state, &next, seat) => continue,
                Some(Ok(next)) => next,
            };
            let mut line = node.line.clone();
            line.push(action);
            let Some(verdict) = judge(
                dets,
                seat,
                &line,
                &next,
                root.turn,
                &mut visited,
                far,
                prices,
                steps,
            ) else {
                return Walk::Cut;
            };
            match verdict {
                Verdict::Lethal => return Walk::Line(line),
                Verdict::Deeper => open_child(&mut open, &mut branches, node.branch, seat, next, line),
                Verdict::Dead | Verdict::Unpaid => {}
            }
        }
        charge_dive(&mut branches, node.branch, node.gap, tried, dive_moves);
    }
    Walk::Exhausted
}

/// Runs depth-first then best-first lethal search on dets[0], requiring lines to win on all
/// determinizations. Spends at most `limit` nodes of `counter`.
pub fn find_lethal(
    dets: &[GameState],
    seat: PlayerId,
    counter: &dyn NodeCounter,
    limit: usize,
    prices: &Prices,
) -> Option<Vec<ActionBody>> {
    find_lethal_with_quick_nodes(
        dets,
        seat,
        counter,
        limit,
        AI_SEARCH.lethal_quick_nodes as usize,
        prices,
    )
}

pub fn find_lethal_with_quick_nodes(
    dets: &[GameState],
    seat: PlayerId,
    counter: &dyn NodeCounter,
    limit: usize,
    quick_nodes: usize,
    prices: &Prices,
) -> Option<Vec<ActionBody>> {
    walks(
        dets,
        seat,
        counter,
        limit,
        counter,
        limit,
        quick_nodes,
        prices,
        Steps::Any,
    )
}

/// R4788000: `find_lethal` for a decision whose allowance was scaled down (decide.rs `scaled_budget`): past
/// `limit` nodes of `counter` it goes on, up to `reach` nodes in all and on `beyond`'s, only at a position
/// that already reaches lethal (`ready_gap` at or under 0) or to prove a line that won on the first
/// determinization. With `reach` at or under `limit` it is `find_lethal`.
pub fn find_lethal_reaching(
    dets: &[GameState],
    seat: PlayerId,
    counter: &dyn NodeCounter,
    limit: usize,
    beyond: &dyn NodeCounter,
    reach: usize,
    prices: &Prices,
) -> Option<Vec<ActionBody>> {
    walks(
        dets,
        seat,
        counter,
        limit,
        beyond,
        reach,
        AI_SEARCH.lethal_quick_nodes as usize,
        prices,
        Steps::Any,
    )
}

#[expect(
    clippy::too_many_arguments,
    reason = "the two walks' counters and allowances, each borrowed apart"
)]
fn walks(
    dets: &[GameState],
    seat: PlayerId,
    counter: &dyn NodeCounter,
    limit: usize,
    beyond: &dyn NodeCounter,
    reach: usize,
    quick_nodes: usize,
    prices: &Prices,
    steps: Steps,
) -> Option<Vec<ActionBody>> {
    let root = dets.first()?;
    if limit == 0 || !can_lose(root, seat.opponent()) {
        return None;
    }
    if line_status(root, seat, root.turn) != LineStatus::Open {
        return None;
    }

    if let Some(memo) = counter.sim_memo() {
        memo.walk_from(root, seat);
    }
    let start = counter.used();
    let first = {
        let quick = create_sub_counter(counter, limit.min(quick_nodes));
        depth_first(dets, seat, &quick, prices, steps)
    };
    match first {
        Walk::Line(line) => return Some(line),
        Walk::Exhausted => return None,
        Walk::Cut => {}
    }
    if counter.stopped_by() != StoppedBy::Exhausted {
        return None;
    }

    let spent = counter.used() - start;
    let left = limit.saturating_sub(spent);
    if left == 0 {
        return None;
    }
    let second = {
        let rest = create_sub_counter(counter, left);
        if reach > limit {
            let far = create_sub_counter(beyond, reach.saturating_sub(spent));
            best_first(dets, seat, &rest, &far, prices, steps)
        } else {
            best_first(dets, seat, &rest, &rest, prices, steps)
        }
    };
    match second {
        Walk::Line(line) => Some(line),
        Walk::Exhausted | Walk::Cut => None,
    }
}

/// R1965000: trim `line` to the actions it needs so unnecessary free plays (e.g. C #90 In Too Deep,
/// R454) do not stall `decide`: the shortest winning suffix across all worlds, then unneeded prefix
/// actions dropped greedily.
pub fn trim_lethal(
    dets: &[GameState],
    seat: PlayerId,
    mut line: Vec<ActionBody>,
    counter: &dyn NodeCounter,
    prices: &Prices,
) -> Option<Vec<ActionBody>> {
    for start in (1..line.len()).rev() {
        if wins_on(
            dets,
            Rolls {
                reseed: dets,
                luck: false,
            },
            seat,
            &line[start..],
            counter,
            prices,
            Steps::Any,
        )? == Verdict::Lethal
        {
            line.drain(..start);
            break;
        }
    }
    let mut at = 1;
    while at < line.len() {
        let mut without = line.clone();
        without.remove(at);
        match wins_on(
            dets,
            Rolls {
                reseed: dets,
                luck: false,
            },
            seat,
            &without,
            counter,
            prices,
            Steps::Any,
        ) {
            None => break,
            Some(Verdict::Lethal) => {
                line = without;
                at = 0;
            }
            Some(_) => at += 1,
        }
    }
    Some(line)
}

/// R2102000: practice AI lethal hint (SPEC §9.9): like `decide` (R185), checks that `find_lethal` wins on
/// determinizations sampled from `redact(state, seat)` within budget, by sure steps alone (R7233000).
pub fn lethal_hint(state: &GameState, seat: PlayerId, should_stop: Option<&dyn Fn() -> bool>) -> bool {
    lethal_hint_counted(state, seat, should_stop, &create_tally_counter())
}

/// `lethal_hint`, each panic it caught (in a simulation or around the walk) counted on `tally` as
/// `one_ply_step` counts (R7672000); it reads nothing of `tally`, so it answers as `lethal_hint` does.
pub fn lethal_hint_counted(
    state: &GameState,
    seat: PlayerId,
    should_stop: Option<&dyn Fn() -> bool>,
    tally: &dyn NodeCounter,
) -> bool {
    let own_main = state.active == seat && state.phase == Phase::Main;
    if state.result.is_some() || state.pending.is_some() || !own_main {
        return false;
    }
    let counter = create_node_counter(LETHAL_HINT_NODES, should_stop);
    let run = catch_unwind(AssertUnwindSafe(|| {
        let public = redact(state, seat);
        let ground = det_ground(&public, seat);
        let mut rng = Rng::new(LETHAL_HINT_SEED, 0);
        let worlds: Vec<GameState> = (0..LETHAL_HINT_DETERMINIZATIONS)
            .map(|_| determinize_on(&public, seat, &mut rng, DeterminizeOptions::default(), &ground))
            .collect();
        let quick = AI_SEARCH.lethal_quick_nodes as usize;
        let nodes = LETHAL_HINT_NODES;
        walks(
            &worlds,
            seat,
            &counter,
            nodes,
            &counter,
            nodes,
            quick,
            Prices::NONE,
            Steps::Sure,
        )
        .is_some()
    }));
    let message = counter.first_sim_panic().unwrap_or_default();
    for _ in 0..counter.sim_panics() {
        tally.note_sim_error();
        tally.record_sim_panic(&message);
    }
    run.unwrap_or_else(|payload| {
        note_sim_panic(tally, payload.as_ref());
        false
    })
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::{json, scenario};

    use super::*;
    use crate::config::AI_BUDGET;
    use crate::simulate::surcharge_nodes;

    const P1: PlayerId = PlayerId::P1;
    /// #8 Mr. Vanilla, a 4/4.
    const VANILLA: &str = "core-008";
    /// #96 My Pawn: an attack it would answer costs `AI_SEARCH.ai_turn_trap_nodes` more (R4809001).
    const MY_PAWN: &str = "core-096";
    /// #7 Jewelosco Scarab, a (1) Unit whose Cry opens a Discover.
    const SCARAB: &str = "core-007";

    /// p1, turn 9: Mr. Vanilla on the field since before this turn, no hand, against a hero at `health`;
    /// with `pawn`, p2 has My Pawn face-down. p1's ids come first, so worlds share them.
    fn vanilla_into(health: i32, pawn: bool) -> GameState {
        jackioh_cards::register_all();
        let backrow = if pawn { json!([MY_PAWN]) } else { json!([]) };
        scenario(json!({
            "seed": "lethal-r4807000", "active": P1, "turn": 9,
            "p1": { "field": [VANILLA], "library": [VANILLA, VANILLA] },
            "p2": { "health": health, "backrow": backrow, "library": [VANILLA, VANILLA] },
        }))
        .state()
        .clone()
    }

    fn swing(state: &GameState) -> ActionBody {
        let attacker_id = active_units_of(state, P1)
            .first()
            .map(|unit| unit.id.clone())
            .unwrap_or_default();
        ActionBody::Attack {
            attacker_id,
            target_id: format!("hero-{}", P1.opponent().as_str()),
        }
    }

    fn quick() -> impl NodeCounter {
        create_node_counter(AI_SEARCH.lethal_quick_nodes as usize, None)
    }

    #[test]
    fn r4807000_an_attack_the_quick_slice_cannot_pay_for_cuts_the_first_walk() {
        let trapped = vanilla_into(3, true);
        assert!(
            1 + surcharge_nodes(&trapped, P1, &swing(&trapped)) > AI_SEARCH.lethal_quick_nodes as usize,
            "the attack's surcharge fits the quick slice"
        );
        assert!(
            matches!(
                depth_first(
                    std::slice::from_ref(&trapped),
                    P1,
                    &quick(),
                    Prices::NONE,
                    Steps::Any
                ),
                Walk::Cut
            ),
            "a walk that skipped a step it could not pay for read as a searched tree"
        );
    }

    #[test]
    fn r4807000_a_replay_the_quick_slice_cannot_pay_for_on_another_world_cuts_the_first_walk() {
        let worlds = [vanilla_into(3, false), vanilla_into(3, true)];
        let line = [swing(&worlds[0])];
        assert_eq!(swing(&worlds[0]), swing(&worlds[1]));
        assert_eq!(
            wins_on(
                &worlds[1..],
                Rolls {
                    reseed: &worlds,
                    luck: false
                },
                P1,
                &line,
                &quick(),
                Prices::NONE,
                Steps::Any
            ),
            Some(Verdict::Unpaid)
        );
        let roomy = create_node_counter(AI_BUDGET.lethal_nodes, None);
        assert_eq!(
            wins_on(
                &worlds[1..],
                Rolls {
                    reseed: &worlds,
                    luck: false
                },
                P1,
                &line,
                &roomy,
                Prices::NONE,
                Steps::Any
            ),
            Some(Verdict::Dead),
            "My Pawn cancels the lethal attack"
        );
        assert!(
            matches!(
                depth_first(&worlds, P1, &quick(), Prices::NONE, Steps::Any),
                Walk::Cut
            ),
            "a lethal the slice could not pay to prove on the other world read as a searched tree"
        );
    }

    #[test]
    fn a_first_walk_that_pays_every_step_still_reads_a_tree_without_a_lethal_as_searched() {
        let worlds = [vanilla_into(5, true), vanilla_into(5, true)];
        assert_eq!(surcharge_nodes(&worlds[0], P1, &swing(&worlds[0])), 0);
        assert!(matches!(
            depth_first(&worlds, P1, &quick(), Prices::NONE, Steps::Any),
            Walk::Exhausted
        ));
    }

    fn scarab_in_hand() -> GameState {
        jackioh_cards::register_all();
        scenario(json!({
            "seed": "lethal-r5119000", "active": P1, "turn": 9,
            "p1": { "field": [VANILLA], "hand": [SCARAB], "mana": 1, "library": [VANILLA, VANILLA] },
            "p2": { "health": 10, "library": [VANILLA, VANILLA] },
        }))
        .state()
        .clone()
    }

    #[test]
    fn r5119000_an_open_prompt_spends_no_attack() {
        let state = scarab_in_hand();
        let ready = gaps(&state, P1, &LETHAL_WALK);
        assert_eq!(
            (ready.ready, ready.taunt_free),
            (6.0, 6.0),
            "the Vanilla's 4 of the hero's 10"
        );
        let scarab = state.players[P1]
            .hand
            .first()
            .map(|card| card.id.clone())
            .unwrap_or_default();
        let play = legal_actions(&state, P1)
            .into_iter()
            .find(|action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == scarab))
            .expect("the Scarab can be played");
        let counter = create_node_counter(AI_BUDGET.lethal_nodes, None);
        let prompted = simulate(&state, P1, &play, &counter, Prices::NONE)
            .and_then(Result::ok)
            .expect("the play runs");
        assert!(prompted.pending.is_some(), "the Cry's Discover is open");
        let open = gaps(&prompted, P1, &LETHAL_WALK);
        assert_eq!(open.ready, 10.0, "no attack is listed while the prompt is open");
        assert_eq!(
            open.taunt_free, 6.0,
            "answering it spends no attack, so the Vanilla is still ready"
        );
    }

    /// #55 Lava Golem, a 10/5 Taunt.
    const GOLEM: &str = "core-055";
    /// S+ #126 Vela: its Activate opens a prompt for an enemy tile and deals 8 along its line.
    const VELA: &str = "stinkyscapeplus-126";

    #[test]
    fn r5119000_a_prompt_whose_answer_closes_the_gap_is_ordered_with_the_attackers_kept() {
        jackioh_cards::register_all();
        let root = scenario(json!({
            "seed": "lethal-r5119000-prompt", "active": P1, "turn": 9,
            "p1": { "field": [VANILLA, VELA], "mana": 2, "library": [VANILLA, VANILLA] },
            "p2": { "field": [GOLEM], "health": 4, "library": [VANILLA, VANILLA] },
        }))
        .state()
        .clone();
        assert_eq!(
            gaps(&root, P1, &LETHAL_WALK).ready,
            4.0,
            "the Golem walls the Vanilla"
        );
        let legal = legal_actions(&root, P1);
        let attack = legal
            .iter()
            .find(|action| matches!(action, ActionBody::Attack { target_id, .. } if !target_id.starts_with("hero")))
            .cloned()
            .expect("the Vanilla may attack the Golem");
        let activate = legal
            .iter()
            .find(|action| matches!(action, ActionBody::Activate { .. }))
            .cloned()
            .expect("Vela may Activate");
        let counter = create_node_counter(AI_BUDGET.lethal_nodes, None);
        let reach = |from: &GameState, action: &ActionBody| {
            simulate(from, P1, action, &counter, Prices::NONE)
                .and_then(Result::ok)
                .expect("the move runs")
        };
        let spent = reach(&root, &attack);
        let prompted = reach(&root, &activate);
        assert!(prompted.pending.is_some(), "Vela's tile prompt is open");
        let closes = legal_actions(&prompted, P1).iter().any(|answer| {
            simulate(&prompted, P1, answer, &counter, Prices::NONE)
                .and_then(Result::ok)
                .is_some_and(|next| gaps(&next, P1, &LETHAL_WALK).ready <= 0.0)
        });
        assert!(
            closes,
            "an answer clears the wall, and the Vanilla's hit is lethal"
        );
        let state = Rc::new(root.clone());
        let branches = [branch_at(0, 4.0), branch_at(0, 4.0), branch_at(0, 4.0)];
        let opened = [(&spent, 1), (&prompted, 2)].map(|(next, branch)| {
            let at = gaps(next, P1, &LETHAL_WALK);
            assert_eq!(at.ready, 4.0);
            open_at(&state, at.ready, at.taunt_free, 1, branch)
        });
        assert_eq!(
            next_open(&opened, &branches, true),
            1,
            "the prompt, whose answer spends no attack, before the attack that spent the Vanilla"
        );
    }

    #[test]
    fn r5119000_each_open_position_stands_on_a_branch_of_its_own() {
        let state = vanilla_into(5, false);
        let mut open: Vec<Open> = Vec::new();
        let mut branches = vec![branch_at(0, 4.0)];
        for _ in 0..2 {
            open_child(
                &mut open,
                &mut branches,
                0,
                P1,
                state.clone(),
                vec![swing(&state)],
            );
        }
        let first = open[0].branch;
        open_child(
            &mut open,
            &mut branches,
            first,
            P1,
            state.clone(),
            vec![swing(&state), swing(&state)],
        );
        assert_eq!(open.iter().map(|at| at.branch).collect::<Vec<_>>(), [1, 2, 3]);
        assert_eq!(
            branches.iter().map(|at| at.parent).collect::<Vec<_>>(),
            [0, 0, 0, 1]
        );
        let dive = 10;
        charge_dive(&mut branches, open[2].branch, 4.0, dive + 1, dive);
        assert!(below_aside(&branches, open[0].branch));
        assert!(!below_aside(&branches, open[1].branch));
    }

    /// #45 Deft Duelist, a (2) 4/3 Charge.
    const DUELIST: &str = "core-045";

    fn duelist_against_four() -> GameState {
        jackioh_cards::register_all();
        scenario(json!({
            "seed": "lethal-r4788000", "active": P1, "turn": 9,
            "p1": { "hand": [DUELIST], "mana": 2, "library": [VANILLA, VANILLA] },
            "p2": { "health": 4, "library": [VANILLA, VANILLA] },
        }))
        .state()
        .clone()
    }

    #[test]
    fn r4788000_an_allowance_spent_mid_expansion_goes_on_from_a_child_that_reads_as_lethal() {
        let root = duelist_against_four();
        assert_eq!(gaps(&root, P1, &LETHAL_WALK).ready, 4.0, "nothing ready");
        let moves = lethal_moves(&root, P1, Prices::NONE);
        assert!(moves.len() >= 2, "more than one move from the root");
        let probe = create_node_counter(AI_BUDGET.lethal_nodes, None);
        let child = simulate(&root, P1, &moves[0], &probe, Prices::NONE)
            .and_then(Result::ok)
            .expect("the first move runs");
        let cost = probe.used();
        assert!(
            gaps(&child, P1, &LETHAL_WALK).ready <= 0.0,
            "the Duelist's Charge reaches the hero's 4"
        );
        let dets = std::slice::from_ref(&root);
        // `near` pays for the first move alone, so the root's expansion spends it on its second.
        let nodes = create_node_counter(AI_BUDGET.lethal_nodes * 2, None);
        let near = create_sub_counter(&nodes, cost);
        let far = create_sub_counter(&nodes, AI_BUDGET.lethal_nodes);
        match best_first(dets, P1, &near, &far, Prices::NONE, Steps::Any) {
            Walk::Line(line) => {
                assert_eq!(line.len(), 2, "{line:?}");
                assert_eq!(
                    line[0], moves[0],
                    "the line goes on from the child that reads as lethal"
                );
            }
            Walk::Exhausted | Walk::Cut => panic!("the walk stopped where its allowance ran out"),
        }
        let alone = create_sub_counter(&nodes, cost);
        assert!(matches!(
            best_first(dets, P1, &alone, &alone, Prices::NONE, Steps::Any),
            Walk::Cut
        ));
    }

    #[test]
    fn r4788000_a_reach_no_wider_than_the_allowance_walks_on_the_counter_alone() {
        let root = duelist_against_four();
        let moves = lethal_moves(&root, P1, Prices::NONE);
        let probe = create_node_counter(AI_BUDGET.lethal_nodes, None);
        assert!(simulate(&root, P1, &moves[0], &probe, Prices::NONE).is_some_and(|step| step.is_ok()));
        let cost = probe.used();
        let dets = std::slice::from_ref(&root);
        let limit = AI_BUDGET.lethal_nodes;
        // `counter` has room for the root's first move alone though its allowance says more, as a decision's
        // narrow slice can; `beyond` has room to spare.
        let walk = |reach: usize| {
            let nodes = create_node_counter(limit * 4, None);
            let beyond = create_sub_counter(&nodes, limit * 2);
            let counter = create_sub_counter(&beyond, cost);
            walks(
                dets,
                P1,
                &counter,
                limit,
                &beyond,
                reach,
                0,
                Prices::NONE,
                Steps::Any,
            )
        };
        assert_eq!(
            walk(limit),
            None,
            "a reach at the allowance is `find_lethal` on the counter, which is spent"
        );
        assert!(
            walk(limit + 1).is_some(),
            "a reach past it goes on, on `beyond`, from the child that reads as lethal"
        );
    }

    fn open_at(state: &Rc<GameState>, gap: f64, taunt_free: f64, depth: usize, branch: usize) -> Open {
        Open {
            state: Rc::clone(state),
            line: vec![ActionBody::EndTurn; depth],
            gap,
            taunt_free,
            branch,
        }
    }

    fn branch_at(parent: usize, gap: f64) -> Branch {
        Branch {
            parent,
            gap,
            dive: 0,
            aside: false,
        }
    }

    #[test]
    fn r5119000_at_a_flat_gap_the_walk_keeps_its_attackers_ready() {
        let state = Rc::new(vanilla_into(5, false));
        let branches = [branch_at(0, 4.0), branch_at(0, 4.0), branch_at(0, 4.0)];
        let pair = [open_at(&state, 4.0, 4.0, 1, 1), open_at(&state, 4.0, 0.0, 1, 2)];
        assert_eq!(
            next_open(&pair, &branches, true),
            1,
            "the attacker kept ready first"
        );
        assert_eq!(next_open(&pair, &branches, false), 0, "without it, by age alone");
        // Where the ready attacks already reach lethal the oldest comes first.
        let lethal = [open_at(&state, 0.0, 0.0, 1, 1), open_at(&state, 0.0, -4.0, 1, 2)];
        assert_eq!(next_open(&lethal, &branches, true), 0);
    }

    #[test]
    fn r5119000_a_dive_past_its_moves_at_a_flat_gap_is_set_aside() {
        let state = Rc::new(vanilla_into(5, false));
        let mut branches = vec![
            branch_at(0, 4.0),
            branch_at(0, 4.0),
            branch_at(0, 4.0),
            branch_at(1, 4.0),
        ];
        let sibling_and_deep = || [open_at(&state, 4.0, 4.0, 1, 2), open_at(&state, 4.0, 4.0, 2, 3)];
        let dive = 10;
        assert_eq!(
            next_open(&sibling_and_deep(), &branches, true),
            1,
            "the deeper first while nothing is set aside"
        );
        charge_dive(&mut branches, 3, 3.0, dive + 1, dive);
        assert!(!below_aside(&branches, 3));
        charge_dive(&mut branches, 3, 4.0, dive + 1, dive);
        assert!(branches[1].aside && branches[3].aside && !branches[2].aside);
        assert_eq!(
            next_open(&sibling_and_deep(), &branches, true),
            0,
            "the sibling before the dive set aside"
        );
        let sibling_and_closer = [open_at(&state, 4.0, 4.0, 1, 2), open_at(&state, 3.0, 3.0, 2, 3)];
        assert_eq!(
            next_open(&sibling_and_closer, &branches, true),
            1,
            "a closer position first, set aside or not"
        );
    }

    /// S+ #114 Reign, a 10/6 Ranged Windfury: "Damage Burns."
    const REIGN: &str = "stinkyscapeplus-114";

    /// R5229000, R7203005: Reign's two swings at a hero on 30 deal 20 and leave Burn 20, which ticks at the
    /// end of the hero's turn: `ready_gap` and the solver's gap read 30 less 20.
    #[test]
    fn r5229000_r7203005_the_solvers_gap_counts_no_burn_tick() {
        jackioh_cards::register_all();
        let state = scenario(json!({
            "seed": "lethal-r5229000", "active": P1, "turn": 9,
            "p1": { "field": [REIGN], "library": [VANILLA, VANILLA] },
            "p2": { "health": 30, "library": [VANILLA, VANILLA] },
        }))
        .state()
        .clone();
        assert_eq!(ready_gap(&state, P1), 10.0);
        assert_eq!(gaps(&state, P1, &LETHAL_WALK).ready, 10.0);
    }

    /// p1's ready 5/5 against `theirs` and a hero at 12, `change` made to it.
    fn five_five(theirs: serde_json::Value, change: impl Fn(&mut CardInstance, i32)) -> GameState {
        jackioh_cards::register_all();
        let s = scenario(json!({
            "seed": "lethal-r8389", "active": P1, "turn": 9,
            "p1": { "field": ["stand-in (1) 5/5"], "library": [VANILLA, VANILLA] },
            "p2": { "field": theirs, "health": 12, "library": [VANILLA, VANILLA] },
        }));
        let id = s.unit_at(P1, 1).id;
        let mut state = s.state().clone();
        let turn = state.turn;
        change(
            jackioh_engine::find_instance_mut(&mut state, &id).expect("the 5/5"),
            turn,
        );
        state
    }

    fn ramp(unit: &mut CardInstance, ends_on_hero: Option<bool>) {
        unit.attack_ramp = Some(jackioh_engine::state::AttackRamp {
            attacks: 3,
            percent: 15,
            ends_on_hero,
        });
    }

    fn both_gaps(state: &GameState) -> (f64, f64) {
        let at = gaps(state, P1, &LETHAL_WALK);
        assert_eq!(ready_gap(state, P1), at.ready);
        (at.ready, at.taunt_free)
    }

    #[test]
    fn r8389002_a_flail_unit_counts_one_hit_on_the_hero() {
        let flail = five_five(json!([]), |unit, _| ramp(unit, Some(true)));
        assert_eq!(both_gaps(&flail), (7.0, 7.0));
        let before_8389 = five_five(json!([]), |unit, _| ramp(unit, None));
        assert_eq!(both_gaps(&before_8389), (-3.0, -3.0));
    }

    #[test]
    fn r8389002_a_flail_units_other_attacks_go_into_the_taunt() {
        let state = five_five(json!(["stand-in (1) 0/5 Taunt"]), |unit, _| {
            ramp(unit, Some(true))
        });
        assert_eq!(
            both_gaps(&state),
            (7.0, 7.0),
            "one breaks the Taunt, one hits the hero"
        );
    }

    /// The enemy Unit gives the barred one an attack to declare, so its attack is still read.
    #[test]
    fn r8389001_a_barred_unit_is_not_counted_at_the_hero_this_turn() {
        for (since, gap) in [(0, 12.0), (1, 7.0)] {
            let state = five_five(json!(["stand-in (1) 0/5"]), |unit, turn| {
                unit.summoned_turn = Some(turn);
                unit.granted_keywords.push(jackioh_engine::Keyword::Charge);
                unit.memory.insert(
                    jackioh_engine::effects::NO_HERO_ATTACK_TURN_KEY.to_string(),
                    json!(turn - since),
                );
            });
            assert_eq!(both_gaps(&state), (gap, gap));
            let legal = legal_actions(&state, P1);
            assert!(legal.iter().any(
                |action| matches!(action, ActionBody::Attack { target_id, .. } if !target_id.starts_with("hero"))
            ));
            assert_eq!(legal.contains(&swing(&state)), since > 0);
        }
    }
}
