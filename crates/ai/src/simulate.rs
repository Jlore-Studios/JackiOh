//! Simulation through the real reducer (https://github.com/Jlore-Studios/JackiOh/blob/636d34b9a749d069264b438f761b82c9238e2bd7/docs/polish/3-ai.md, SPEC §9.9). Every engine `reduce`
//! costs one node of the decision's counter, ensuring deterministic search budgets.
//!
//! Node counters use interior mutability (`&dyn NodeCounter`, `types.rs`). Engine panics are
//! caught via `catch_unwind` and tracked in `SearchStats.simPanics` (#1429).

use std::cell::{Cell, OnceCell};
use std::panic::{AssertUnwindSafe, catch_unwind};

use jackioh_engine::subsystems::ky_competition::worked_answer;
use jackioh_engine::{
    ANSWER_KEY, ANSWER_STOP_KEY, Action, ActionBody, AppliedAction, CardInstance, GameEvent, GameState,
    HookName, KY_COMPETITION_MAX, KeywordKind, NONCE_HISTORY, OffFieldZone, PLAYER_IDS, Phase, PlayerId,
    PromptKind, ReduceResult, Rng, Row, Selection, TurnLog, ZoneSlot, active_units_of, attack_target_of,
    card_at, enters_giga, find_instance, has_keyword, home_of, is_open, is_sick, legal_actions, max_mana_for,
    opponent_of, owed_mana_of, play_cost, printed_cost, reduce_unpiloted, row_size, self_def_ids, slot_of,
    stop_answer, subsystems, trigger_holders_with_hook, unit_view, units_on_field_of, zone_cards,
};
use serde_json::Value;

use crate::candidates::{action_key, candidate_actions, plague_aims_first, plague_placement_open};
use crate::config::{
    AI_EVAL, AI_KY_COMPETITION_EXPECTED_STREAK, AI_KY_COMPETITION_RADIANT_EXPECTED_STREAK, AI_SEARCH,
};
use crate::evaluate::{NextSwing, Prices, evaluate_priced, feng_shui_acts, float_credit};
use crate::types::{NodeCounter, StoppedBy};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum LineStatus {
    Open,
    Passed,
    Yielded,
    Over,
}

/// What a `CountingNodeCounter` is: a root counter of its own, or a slice of a parent.
enum CounterKind<'a> {
    Root {
        used: Cell<usize>,
        limit: usize,
        should_stop: Option<&'a dyn Fn() -> bool>,
        stopped_by: Cell<StoppedBy>,
        sim_errors: Cell<usize>,
        sim_panics: Cell<usize>,
        first_sim_panic: OnceCell<String>,
        memo: SimMemo,
    },
    Sub {
        parent: &'a dyn NodeCounter,
        start: usize,
        limit: usize,
        capped: Cell<bool>,
        /// R3498000: the beam's stop short of the clock, polled once `root_tried` (R4801000).
        wrap_up: Option<&'a dyn Fn() -> bool>,
        /// R4801000: `end_root` was called: the beam has tried every move at its root.
        root_tried: Cell<bool>,
        /// R4604014: the beam's slice (`create_beam_counter`), whose own limit binds once `root_tried`.
        root_free: bool,
        /// The wrap-up fired: no node is taken until `closing`.
        wrapped: Cell<bool>,
        /// `end_exploring` was called: the wrap-up no longer refuses.
        closing: Cell<bool>,
    },
}

/// A NodeCounter that also tallies failed simulations for `SearchStats.simErrors`.
pub struct CountingNodeCounter<'a> {
    kind: CounterKind<'a>,
}

impl NodeCounter for CountingNodeCounter<'_> {
    fn used(&self) -> usize {
        match &self.kind {
            CounterKind::Root { used, .. } => used.get(),
            CounterKind::Sub { parent, .. } => parent.used(),
        }
    }

    fn limit(&self) -> usize {
        match &self.kind {
            CounterKind::Root { limit, .. } => *limit,
            // R4604014: the beam's root draws on the parent alone.
            CounterKind::Sub {
                parent,
                root_free: true,
                root_tried,
                ..
            } if !root_tried.get() => parent.limit(),
            CounterKind::Sub {
                parent, start, limit, ..
            } => parent.limit().min(start + *limit),
        }
    }

    fn take(&self) -> bool {
        match &self.kind {
            CounterKind::Root {
                used,
                limit,
                should_stop,
                stopped_by,
                ..
            } => {
                if stopped_by.get() != StoppedBy::Exhausted {
                    return false;
                }
                if let Some(should_stop) = should_stop
                    && should_stop()
                {
                    stopped_by.set(StoppedBy::Clock);
                    return false;
                }
                if used.get() >= *limit {
                    stopped_by.set(StoppedBy::Budget);
                    return false;
                }
                used.set(used.get() + 1);
                true
            }
            CounterKind::Sub {
                parent,
                start,
                limit,
                capped,
                wrap_up,
                root_tried,
                root_free,
                wrapped,
                closing,
            } => {
                // R4604014: the beam's root takes the parent's nodes however many its moves cost.
                if parent.used().saturating_sub(*start) >= *limit && !(*root_free && !root_tried.get()) {
                    capped.set(true);
                    return false;
                }
                if !closing.get() {
                    if wrapped.get() {
                        return false;
                    }
                    if let Some(wrap_up) = wrap_up
                        && root_tried.get()
                        && wrap_up()
                    {
                        wrapped.set(true);
                        return false;
                    }
                }
                parent.take()
            }
        }
    }

    fn stopped_by(&self) -> StoppedBy {
        match &self.kind {
            CounterKind::Root { stopped_by, .. } => stopped_by.get(),
            CounterKind::Sub {
                parent,
                capped,
                wrapped,
                ..
            } => {
                if parent.stopped_by() != StoppedBy::Exhausted {
                    return parent.stopped_by();
                }
                // R3498000: the wrap-up is the host's clock, ahead of its deadline.
                if wrapped.get() {
                    return StoppedBy::Clock;
                }
                if capped.get() {
                    StoppedBy::Budget
                } else {
                    StoppedBy::Exhausted
                }
            }
        }
    }

    fn end_exploring(&self) {
        if let CounterKind::Sub { closing, .. } = &self.kind {
            closing.set(true);
        }
    }

    fn end_root(&self) {
        if let CounterKind::Sub { root_tried, .. } = &self.kind {
            root_tried.set(true);
        }
    }

    fn sim_errors(&self) -> usize {
        match &self.kind {
            CounterKind::Root { sim_errors, .. } => sim_errors.get(),
            CounterKind::Sub { parent, .. } => parent.sim_errors(),
        }
    }

    fn note_sim_error(&self) {
        match &self.kind {
            CounterKind::Root { sim_errors, .. } => sim_errors.set(sim_errors.get() + 1),
            CounterKind::Sub { parent, .. } => parent.note_sim_error(),
        }
    }

    fn sim_panics(&self) -> usize {
        match &self.kind {
            CounterKind::Root { sim_panics, .. } => sim_panics.get(),
            CounterKind::Sub { parent, .. } => parent.sim_panics(),
        }
    }

    fn first_sim_panic(&self) -> Option<String> {
        match &self.kind {
            CounterKind::Root { first_sim_panic, .. } => first_sim_panic.get().cloned(),
            CounterKind::Sub { parent, .. } => parent.first_sim_panic(),
        }
    }

    fn record_sim_panic(&self, message: &str) {
        match &self.kind {
            CounterKind::Root {
                sim_panics,
                first_sim_panic,
                ..
            } => {
                sim_panics.set(sim_panics.get() + 1);
                if first_sim_panic.get().is_none() {
                    let _ = first_sim_panic.set(message.to_string());
                }
            }
            CounterKind::Sub { parent, .. } => parent.record_sim_panic(message),
        }
    }

    fn sim_memo(&self) -> Option<&SimMemo> {
        match &self.kind {
            CounterKind::Root { memo, .. } => Some(memo),
            CounterKind::Sub { parent, .. } => parent.sim_memo(),
        }
    }
}

/// R3575603: one step a decision simulated and found expensive (`surcharge_nodes`, `announced_surcharge_nodes`): the state it
/// stepped from, the seat and the action, and the engine's answer.
struct MemoEntry {
    state: GameState,
    seat: PlayerId,
    action: ActionBody,
    stepped: ReduceResult,
}

/// R3575603: the expensive steps one decision has simulated, at most `AI_SEARCH.memo_steps`, so the
/// same step from the same state (the lethal solver's and the beam's on one world, a line scored again,
/// the same play reached by two orders) is answered by the engine once. A step is a function of its
/// state and action: its random draws read the state's seed and cursor (CLAUDE.md rule 4), and nothing
/// it does reads the nonces of the steps before it (`GameState.applied`), which only the dedupe asks.
/// So two states are the same step's input when they differ in those nonces alone, and the answer is
/// the one a second run would give, its record of nonces rebuilt as the engine's `remember_nonce` builds
/// it: the input's, then this step's nonce with the events it produced, the oldest dropped past
/// `NONCE_HISTORY`.
#[derive(Default)]
pub struct SimMemo {
    entries: Cell<Vec<MemoEntry>>,
}

/// Whether `a` and `b` are the same state but for their nonce records (`GameState.applied`).
fn same_but_nonces(a: &GameState, b: &GameState) -> bool {
    if a.applied == b.applied {
        return a == b;
    }
    let mut other = b.clone();
    other.applied.clone_from(&a.applied);
    *a == other
}

impl SimMemo {
    /// The steps kept.
    pub fn len(&self) -> usize {
        let entries = self.entries.take();
        let len = entries.len();
        self.entries.set(entries);
        len
    }

    /// Whether no step is kept.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn find(
        &self,
        state: &GameState,
        seat: PlayerId,
        action: &ActionBody,
        nonce: &str,
    ) -> Option<ReduceResult> {
        let entries = self.entries.take();
        let found = entries
            .iter()
            .find(|entry| {
                entry.seat == seat && entry.action == *action && same_but_nonces(&entry.state, state)
            })
            .map(|entry| entry.stepped.clone());
        self.entries.set(entries);
        let mut stepped = found?;
        let mut applied = state.applied.clone();
        applied.push(AppliedAction {
            nonce: nonce.to_string(),
            events: stepped.events.clone(),
        });
        let excess = applied.len().saturating_sub(NONCE_HISTORY);
        applied.drain(0..excess);
        stepped.state.applied = applied;
        Some(stepped)
    }

    fn keep(&self, state: &GameState, seat: PlayerId, action: &ActionBody, stepped: &ReduceResult) {
        let mut entries = self.entries.take();
        if entries.len() < AI_SEARCH.memo_steps.max(0) as usize {
            entries.push(MemoEntry {
                state: state.clone(),
                seat,
                action: action.clone(),
                stepped: stepped.clone(),
            });
        }
        self.entries.set(entries);
    }
}

pub fn create_node_counter<'a>(
    limit: usize,
    should_stop: Option<&'a dyn Fn() -> bool>,
) -> CountingNodeCounter<'a> {
    CountingNodeCounter {
        kind: CounterKind::Root {
            used: Cell::new(0),
            limit,
            should_stop,
            stopped_by: Cell::new(StoppedBy::Exhausted),
            sim_errors: Cell::new(0),
            sim_panics: Cell::new(0),
            first_sim_panic: OnceCell::new(),
            memo: SimMemo::default(),
        },
    }
}

/// A slice of `parent`: at most `limit` more nodes, drawn from the parent. Running out of the slice
/// does not stop the parent, so the lethal solver can hand what it left over to the beam.
pub fn create_sub_counter<'a>(parent: &'a dyn NodeCounter, limit: usize) -> CountingNodeCounter<'a> {
    create_wrap_up_counter(parent, limit, None)
}

/// R3498000: `create_sub_counter` that also refuses once `wrap_up` answers true, polled before each node
/// once `end_root` is called (R4801000: the beam has tried every move at its root), until
/// `end_exploring`; its parent runs on. The beam's slice: with `wrap_up` None it is
/// `create_sub_counter`'s, node for node.
pub fn create_wrap_up_counter<'a>(
    parent: &'a dyn NodeCounter,
    limit: usize,
    wrap_up: Option<&'a dyn Fn() -> bool>,
) -> CountingNodeCounter<'a> {
    CountingNodeCounter {
        kind: CounterKind::Sub {
            parent,
            start: parent.used(),
            limit,
            capped: Cell::new(false),
            wrap_up,
            root_tried: Cell::new(false),
            root_free: false,
            wrapped: Cell::new(false),
            closing: Cell::new(false),
        },
    }
}

/// R4604014: the beam's slice, `create_wrap_up_counter`'s, whose own `limit` binds, as its wrap-up does
/// (R4801000), only once `end_root` is called: the moves at the beam's root draw on the parent however
/// many nodes they cost, so a root move dearer than the whole slice still closes a line (run-sim seed 0's
/// turn 31, two answers of a prompt at 206 nodes each against a slice of 193, fell back with none).
/// The parent's own limit and clock still stop it.
pub fn create_beam_counter<'a>(
    parent: &'a dyn NodeCounter,
    limit: usize,
    wrap_up: Option<&'a dyn Fn() -> bool>,
) -> CountingNodeCounter<'a> {
    let mut counter = create_wrap_up_counter(parent, limit, wrap_up);
    if let CounterKind::Sub { root_free, .. } = &mut counter.kind {
        *root_free = true;
    }
    counter
}

/// #1429: a caught panic is a failed simulation, counted apart too, its message kept when first;
/// returns the message.
pub(crate) fn note_sim_panic(counter: &dyn NodeCounter, payload: &(dyn std::any::Any + Send)) -> String {
    counter.note_sim_error();
    let message = panic_message(payload);
    counter.record_sim_panic(&message);
    message
}

/// A panic payload's message: the one reader every caller shares (the AI's simulations and match runner,
/// the server's match tasks, the tools' agent, fuzz and arena).
pub fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(text) = payload.downcast_ref::<&str>() {
        (*text).to_string()
    } else if let Some(text) = payload.downcast_ref::<String>() {
        text.clone()
    } else {
        "panic".to_string()
    }
}

/// `seat`'s view of a state during a line that started on `rootTurn`.
pub fn line_status(state: &GameState, seat: PlayerId, root_turn: i32) -> LineStatus {
    if state.result.is_some() {
        return LineStatus::Over;
    }
    if state.turn != root_turn {
        return LineStatus::Passed;
    }
    if state.pending.is_none() && state.active != seat {
        return LineStatus::Yielded;
    }
    LineStatus::Open
}

/// `simulate`'s answer: the state reached, or the error.
pub type SimStep = Result<GameState, String>;

/// Whether `action` plays an `expensive_def_ids` card, or reveals one face-down (`activate`, R4595004):
/// a step that ranks every shipped card for its player (the §10.7 scorer) as it resolves.
pub fn ranks_every_card(state: &GameState, action: &ActionBody) -> bool {
    match action {
        ActionBody::Play { instance_id, .. } | ActionBody::Activate { instance_id, .. } => {
            find_instance(state, instance_id)
                .is_some_and(|card| stands_for_any(state, &card.def_id, AI_SEARCH.expensive_def_ids))
        }
        _ => false,
    }
}

/// Up-front node surcharge for heavy actions (expensive scorers §10.7, an attack a turn-granting trap
/// would answer (§8.5 core-096, R4809001), watching players, or R186 sweep flags; #1240).
pub fn surcharge_nodes(state: &GameState, actor: PlayerId, action: &ActionBody) -> usize {
    let scorer = if ranks_every_card(state, action) {
        AI_SEARCH.expensive_def_nodes.max(0) as usize
    } else {
        0
    };
    match action {
        ActionBody::Play { .. } => {
            let judged = if subsystems::watching(state, actor) {
                AI_SEARCH.judged_card_nodes.max(0) as usize * state.players[actor].hand.len()
            } else {
                0
            };
            scorer + judged
        }
        // R4595004: a face-down expensive card's reveal (`activate`) runs its scorer as a Play does.
        ActionBody::Activate { .. } => scorer,
        ActionBody::Attack {
            attacker_id,
            target_id,
        } => {
            let defender = opponent_of(actor);
            let trapped = state.players[defender]
                .backrow
                .iter()
                .flatten()
                .any(|card| stands_for_any(state, &card.def_id, AI_SEARCH.ai_turn_trap_ids));
            // R4809001: only an attack the trap would answer, one its own projection calls lethal to its
            // controller's hero (`subsystems::is_lethal`, R44): through a Unit only by Trample excess
            // (R176), against effective_life (R964000), never to a hero that cannot lose (R2201000).
            let answered = trapped
                && find_instance(state, attacker_id)
                    .zip(attack_target_of(state, target_id))
                    .is_some_and(|(attacker, target)| {
                        subsystems::defending_hero(&target) == defender
                            && subsystems::is_lethal(state, attacker, &target)
                    });
            if answered {
                AI_SEARCH.ai_turn_trap_nodes.max(0) as usize
            } else {
                0
            }
        }
        _ => 0,
    }
}

/// R4595003: the nodes a step's own events cost beyond its one (`events_surcharge`).
pub fn event_surcharge_nodes(stepped: &ReduceResult) -> usize {
    events_surcharge(stepped.events.len())
}

/// R4595003: the nodes a step that emitted `events` costs beyond its one: one for every
/// `AI_SEARCH.events_per_node` past `AI_SEARCH.free_events`. The trigger probes' casts and hits pay it too
/// (R5247000).
pub(crate) fn events_surcharge(events: usize) -> usize {
    let free = usize::try_from(AI_SEARCH.free_events).unwrap_or(0);
    match usize::try_from(AI_SEARCH.events_per_node) {
        Ok(per) if per > 0 => events.saturating_sub(free) / per,
        _ => 0,
    }
}

/// Post-step surcharge for unannounced expensive card resolves like random/graveyard casts (#1347), and
/// R5679000 for each ranking a turn's start ran (`turn_scorer_nodes`).
pub fn announced_surcharge_nodes(state: &GameState, action: &ActionBody, stepped: &ReduceResult) -> usize {
    announced_cast_nodes(state, action, stepped) + turn_scorer_nodes(stepped)
}

/// R5679000: `AI_SEARCH.expensive_def_nodes` for each `AI_SEARCH.turn_scorer_def_ids` card that holds a
/// Start of turn (`trigger_holders_with_hook`: face-up, its text on) for a player whose turn the step
/// started, read where the step left it: each ranked every shipped card at that start (Wardrum Blob's
/// helpful cast, R1844002).
fn turn_scorer_nodes(stepped: &ReduceResult) -> usize {
    let ids = AI_SEARCH.turn_scorer_def_ids;
    let scorers: usize = stepped
        .events
        .iter()
        .filter_map(|event| match event {
            GameEvent::TurnStarted { player, .. } => Some(*player),
            _ => None,
        })
        .map(|player| {
            trigger_holders_with_hook(&stepped.state, HookName::StartOfTurn, Some(player))
                .into_iter()
                .filter(|holder| stands_for_any(&stepped.state, &holder.card.def_id, ids))
                .count()
        })
        .sum();
    scorers * AI_SEARCH.expensive_def_nodes.max(0) as usize
}

/// #1347: what a step's casts of `expensive_def_ids` cards it did not pay for up front cost.
fn announced_cast_nodes(state: &GameState, action: &ActionBody, stepped: &ReduceResult) -> usize {
    let ids = AI_SEARCH.expensive_def_ids;
    let announced = stepped
        .events
        .iter()
        .filter(|event| {
            matches!(event, GameEvent::CardAnnounced { def_id, .. } if stands_for_any(&stepped.state, def_id, ids))
        })
        .count();
    let prepaid = match action {
        ActionBody::Play { instance_id, .. } | ActionBody::Activate { instance_id, .. } => usize::from(
            find_instance(state, instance_id).is_some_and(|card| stands_for_any(state, &card.def_id, ids)),
        ),
        _ => 0,
    };
    announced.saturating_sub(prepaid) * AI_SEARCH.expensive_def_nodes.max(0) as usize
}

/// Takes a step's `announced_surcharge_nodes` and `event_surcharge_nodes` (R4595003) from `counter`, as many as it still gives: the step's
/// work is done and kept, and a spent counter stops the search at its next node.
pub(crate) fn charge_announced(
    counter: &dyn NodeCounter,
    state: &GameState,
    action: &ActionBody,
    stepped: &ReduceResult,
) {
    for _ in 0..announced_surcharge_nodes(state, action, stepped) + event_surcharge_nodes(stepped) {
        if !counter.take() {
            return;
        }
    }
}

/// #1240: whether `def_id` is one of `ids`, or a fused definition (R77) one of whose ingredients is
/// (`self_def_ids`, fused ingredients included), since a fused card runs every ingredient's script.
fn stands_for_any(state: &GameState, def_id: &str, ids: &[&str]) -> bool {
    self_def_ids(Some(state), def_id)
        .iter()
        .any(|id| ids.contains(&id.as_str()))
}

/// Which answers of a prompt `best_auto_answer` tries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AnswersTried {
    /// The first one legal_actions lists: the greedy baseline's (`simulate_first_answers`).
    First,
    /// AI_SEARCH.max_auto_answer_options of the whole answer set (`auto_answers`).
    Drawn,
}

/// The answers `best_auto_answer` tries of `answerer`'s prompt (excluding Concede).
/// `Drawn` (#1382) sorts by `action_key` and samples up to `AI_SEARCH.max_auto_answer_options` (R185), but
/// takes every answer of a Plague Counter's placement under a Living Bomb, the enemy's permanents first
/// (`plague_aims_first`, R4154402).
fn auto_answers(state: &GameState, answerer: PlayerId, tried: AnswersTried) -> Vec<ActionBody> {
    let answers = legal_actions(state, answerer)
        .into_iter()
        .filter(|answer| !matches!(answer, ActionBody::Concede));
    if tried == AnswersTried::First {
        return answers.take(1).collect();
    }
    let mut keyed: Vec<(String, ActionBody)> = answers.map(|answer| (action_key(&answer), answer)).collect();
    keyed.sort_by(|a, b| a.0.cmp(&b.0));
    let ordered: Vec<ActionBody> = keyed.into_iter().map(|(_, answer)| answer).collect();
    // R4154402: a Plague Counter placed under a Living Bomb is a destroy aimed, so every answer is tried,
    // the enemy's permanents first, never a draw of a few.
    if plague_placement_open(state, answerer) {
        return plague_aims_first(state, answerer, ordered);
    }
    let cap = AI_SEARCH.max_auto_answer_options.max(1) as usize;
    if ordered.len() <= cap {
        return ordered;
    }
    let prompt = state.pending.as_ref().map_or("", |pending| pending.id.as_str());
    let stream = format!("{}:{}:{prompt}", AI_SEARCH.auto_answer_seed, state.seed);
    let mut drawn = Rng::new(&stream, 0).shuffle(&ordered);
    drawn.truncate(cap);
    drawn
}

/// R5224002: the first card of `seat`'s hand in `next` that its hand in `before` did not hold, at a
/// `play_cost` below its own printed cost (`printed_cost`): the card a listed discount play added at a
/// discount, Half-True Craft a Card's fused card at (0).
pub(crate) fn added_below_printed(
    before: &GameState,
    next: &GameState,
    seat: PlayerId,
) -> Option<CardInstance> {
    let held = zone_cards(before, seat, OffFieldZone::Hand);
    zone_cards(next, seat, OffFieldZone::Hand)
        .into_iter()
        .find(|card| {
            !held.iter().any(|old| old.id == card.id) && play_cost(next, card) < printed_cost(next, card)
        })
}

/// R5419002: what an answer of an `AI_SEARCH.discount_def_ids` card's prompt (`before`'s) is worth to
/// `answerer` once it plays the card the answer handed it below its printed cost
/// (`added_below_printed`): the first `candidate_actions` play of that card, simulated, scored as the
/// held answer is, with `swing`. `Some(None)` when there is no such answer, card or play, or the play
/// fails or opens the answerer's own prompt; `None` once the counter is spent. It reads the answerer's
/// own hand and prompt alone, on its own world (R185).
fn played_added_score(
    before: &GameState,
    next: &GameState,
    answerer: PlayerId,
    swing: NextSwing,
    counter: &dyn NodeCounter,
    prices: &Prices,
) -> Option<Option<f64>> {
    let listed = before.pending.as_ref().is_some_and(|pending| {
        AI_SEARCH
            .discount_def_ids
            .contains(&pending.resume.def_id.as_str())
    });
    let own_prompt = next
        .pending
        .as_ref()
        .is_some_and(|pending| pending.player_id == answerer);
    if !listed || own_prompt || next.result.is_some() {
        return Some(None);
    }
    let Some(card) = added_below_printed(before, next, answerer) else {
        return Some(None);
    };
    let Some(play) = candidate_actions(next, answerer, prices)
        .into_iter()
        .find(|action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == card.id))
    else {
        return Some(None);
    };
    let after = match simulate(next, answerer, &play, counter, prices)? {
        Ok(after) => after,
        Err(_) => return Some(None),
    };
    if after
        .pending
        .as_ref()
        .is_some_and(|pending| pending.player_id == answerer)
    {
        return Some(None);
    }
    Some(Some(evaluate_priced(&after, answerer, swing, &AI_EVAL, prices)))
}

/// Finds best auto-answer by evaluating from the answerer's perspective (#891, R185).
/// Costs one node per answer tried; returns `None` on counter exhaustion. R5419002: an answer of a listed
/// discount card's prompt that hands the answerer a card below its printed cost scores the better of
/// holding that card and playing it (`played_added_score`).
pub(crate) fn best_auto_answer(
    state: &GameState,
    answerer: PlayerId,
    tried: AnswersTried,
    counter: &dyn NodeCounter,
    prefix: &str,
    prices: &Prices,
) -> Option<SimStep> {
    let answers = auto_answers(state, answerer, tried);
    if answers.is_empty() {
        counter.note_sim_error();
        return Some(Err("the prompt has no answer".to_string()));
    }
    let scored = answers.len() > 1;
    let mut best: Option<(GameState, f64)> = None;
    let mut failure = String::new();
    for answer in answers {
        let stepped = catch_unwind(AssertUnwindSafe(|| {
            step_answer(state, answerer, answer, counter, prefix)
        }));
        let next = match stepped {
            Ok(None) => return None,
            Ok(Some(Ok(next))) => next,
            Ok(Some(Err(error))) => {
                failure = error;
                continue;
            }
            Err(payload) => {
                failure = note_sim_panic(counter, payload.as_ref());
                continue;
            }
        };
        let score = if scored {
            let swing = if next.active == answerer {
                NextSwing::Seat
            } else {
                NextSwing::Enemy
            };
            let held = evaluate_priced(&next, answerer, swing, &AI_EVAL, prices);
            match played_added_score(state, &next, answerer, swing, counter, prices)? {
                Some(played) => held.max(played),
                None => held,
            }
        } else {
            0.0
        };
        if best.as_ref().is_none_or(|(_, best_score)| score > *best_score) {
            best = Some((next, score));
        }
    }
    Some(best.map(|(state, _)| state).ok_or(failure))
}

/// #2929 (R1563005, R1184002): the answer `seat`'s own open question gets in a simulation when `decide`
/// would work it out (`worked_answer`: KY's Competition, KY's Test's Easy problem), and the copy of
/// `state` to step it on. The copy's `ANSWER_KEY` is the worked option's letter, written over any key it
/// held, so the step judges it right on a world with no key and the true key is never read (R465). A
/// sequence is answered right until its streak is the face's expected one, then Stopped, which summons
/// that Kenny (R1184000). `None` for any other prompt, which keeps `best_auto_answer`.
pub(crate) fn worked_step(state: &GameState, seat: PlayerId) -> Option<(GameState, ActionBody)> {
    let pending = state.pending.as_ref()?;
    if pending.player_id != seat || pending.kind != PromptKind::Answer {
        return None;
    }
    let worked = worked_answer(&pending.prompt)?.to_string();
    let option = pending
        .options
        .iter()
        .find(|option| option.label == worked && option.key != ANSWER_STOP_KEY)?;
    let Selection::Mode { option: letter } = &option.selection else {
        return None;
    };
    if let Some(streak) = pending.streak {
        let expected = if pending.resume.radiant {
            AI_KY_COMPETITION_RADIANT_EXPECTED_STREAK
        } else {
            AI_KY_COMPETITION_EXPECTED_STREAK
        };
        if streak >= expected {
            return Some((state.clone(), stop_answer(state)?));
        }
    }
    let answer = ActionBody::Answer {
        choice_id: pending.id.clone(),
        selection: vec![option.selection.clone()],
    };
    let letter = letter.clone();
    let mut keyed = state.clone();
    if let Some(pending) = keyed.pending.as_mut() {
        pending
            .resume
            .data
            .insert(ANSWER_KEY.to_string(), Value::String(letter));
    }
    Some((keyed, answer))
}

/// `seat`'s `answer` stepped on `state`, as `best_auto_answer` steps each it tries and #2929 the one the
/// seat works out: one node (`None` once `counter` is spent), a refused step a failed simulation. Its
/// callers catch a panic.
fn step_answer(
    state: &GameState,
    seat: PlayerId,
    answer: ActionBody,
    counter: &dyn NodeCounter,
    prefix: &str,
) -> Option<SimStep> {
    if !counter.take() {
        return None;
    }
    let action = Action::new(answer, seat, format!("{prefix}:{}", counter.used()));
    let next = reduce_unpiloted(state, &action);
    if let Some(error) = next.error {
        counter.note_sim_error();
        return Some(Err(error));
    }
    charge_announced(counter, state, &action.body, &next);
    Some(Ok(next.state))
}

/// #1112: what a state waiting on `seat`'s own prompt is worth once its prompts are answered, which is
/// how the beam ranks a child that waits there (search.rs): every prompt open on the way, either seat's,
/// gets its holder's best auto-answer (`best_auto_answer`, each answer one node of `counter`), but the
/// seat's own question it works out answered as `decide` would (`worked_step`, #2929), at most
/// AI_SEARCH.max_auto_answers prompts, and the state reached is scored by the hand eval. Only a score: the
/// child stays at its prompt, and keeps its plain evaluation on `None`.
pub fn own_prompt_score(
    state: &GameState,
    seat: PlayerId,
    counter: &dyn NodeCounter,
    prices: &Prices,
) -> Option<f64> {
    own_prompt_answered(state, seat, counter, prices).map(|(_, score)| score)
}

/// `own_prompt_score` with the state its answers reach, which R5224002's discount reads (search.rs).
pub fn own_prompt_answered(
    state: &GameState,
    seat: PlayerId,
    counter: &dyn NodeCounter,
    prices: &Prices,
) -> Option<(GameState, f64)> {
    let holder = |state: &GameState| match (&state.result, &state.pending) {
        (None, Some(pending)) => Some(pending.player_id),
        _ => None,
    };
    if holder(state) != Some(seat) {
        return None;
    }
    let run = catch_unwind(AssertUnwindSafe(|| -> Option<(GameState, f64)> {
        let mut current = state.clone();
        let mut answered: usize = 0;
        let mut worked: usize = 0;
        while let Some(answerer) = holder(&current) {
            if let Some((keyed, answer)) = worked_step(&current, seat) {
                if worked >= KY_COMPETITION_MAX as usize {
                    return None;
                }
                current = step_answer(&keyed, seat, answer, counter, "ahead")?.ok()?;
                worked += 1;
                continue;
            }
            if answered >= AI_SEARCH.max_auto_answers as usize {
                return None;
            }
            current =
                best_auto_answer(&current, answerer, AnswersTried::Drawn, counter, "ahead", prices)?.ok()?;
            answered += 1;
        }
        let score = evaluate_priced(&current, seat, NextSwing::Enemy, &AI_EVAL, prices);
        Some((current, score))
    }));
    run.unwrap_or_else(|payload| {
        note_sim_panic(counter, payload.as_ref());
        None
    })
}

/// `simulate`'s refusal of a step whose up-front surcharge (`surcharge_nodes`) the counter's slice
/// cannot pay once the step's own node is taken: a refusal of the slice, not of the step. The lethal
/// solver's first walk reads it as a cut, not a searched tree (R4807000).
pub(crate) const UNPAID_SURCHARGE: &str = "the step's surcharge does not fit the budget's slice";

/// Simulates one AI action on determinized state and auto-answers subsequent opponent prompts.
/// Returns `None` when node counter exhausts.
pub fn simulate(
    state: &GameState,
    seat: PlayerId,
    action: &ActionBody,
    counter: &dyn NodeCounter,
    prices: &Prices,
) -> Option<SimStep> {
    simulate_answering(state, seat, action, counter, AnswersTried::Drawn, prices)
}

/// `simulate` variant using first legal action for opponent prompts (baseline before #891).
pub fn simulate_first_answers(
    state: &GameState,
    seat: PlayerId,
    action: &ActionBody,
    counter: &dyn NodeCounter,
) -> Option<SimStep> {
    simulate_answering(state, seat, action, counter, AnswersTried::First, Prices::NONE)
}

/// R4799000: the greedy baseline's and the skill miss's one-ply simulation of `action` on `det`
/// (`simulate_first_answers`), on a counter of its own sized to what the step may take: its own node, its
/// up-front surcharge (`surcharge_nodes`) and `max_auto_answers` answers. So every candidate gets its one
/// simulation, a surcharged one included, whatever the candidates before it took.
pub fn one_ply_step(det: &GameState, seat: PlayerId, action: &ActionBody) -> Option<SimStep> {
    let nodes = 1 + AI_SEARCH.max_auto_answers as usize + surcharge_nodes(det, seat, action);
    simulate_first_answers(det, seat, action, &create_node_counter(nodes, None))
}

fn simulate_answering(
    state: &GameState,
    seat: PlayerId,
    action: &ActionBody,
    counter: &dyn NodeCounter,
    tried: AnswersTried,
    prices: &Prices,
) -> Option<SimStep> {
    if !counter.take() {
        return None;
    }
    // An action whose surcharge the slice cannot pay must not drain it node by node and then
    // return `None`: `None` is the callers' "the budget is spent, stop the wave" signal, so one
    // expensive step would stop every cheaper sibling beside it. Refuse the step like any refused
    // action instead (Some(Err): the beam's `continue`). The reply checks a try's surcharge before
    // it calls this and cuts instead (`best_try`, R4809000). The lethal solver's first walk tells it
    // apart by `UNPAID_SURCHARGE` (R4807000).
    let surcharge = surcharge_nodes(state, seat, action);
    if counter.used() + surcharge > counter.limit() {
        counter.note_sim_error();
        return Some(Err(UNPAID_SURCHARGE.to_string()));
    }
    for _ in 0..surcharge {
        if !counter.take() {
            return None;
        }
    }
    let run = catch_unwind(AssertUnwindSafe(|| -> Option<SimStep> {
        // R3575603: an expensive step this decision already took from this state is answered again.
        let nonce = format!("sim:{}", counter.used());
        let memo = counter.sim_memo();
        let first = match memo.and_then(|memo| memo.find(state, seat, action, &nonce)) {
            Some(stepped) => stepped,
            None => {
                let stepped = reduce_unpiloted(state, &Action::new(action.clone(), seat, nonce));
                // R3575603: the memo keeps only a step the search pays more than its node for.
                if let Some(memo) = memo
                    && stepped.error.is_none()
                    && (surcharge_nodes(state, seat, action) > 0
                        || announced_surcharge_nodes(state, action, &stepped) > 0
                        || event_surcharge_nodes(&stepped) > 0)
                {
                    memo.keep(state, seat, action, &stepped);
                }
                stepped
            }
        };
        if let Some(error) = first.error {
            counter.note_sim_error();
            return Some(Err(error));
        }
        charge_announced(counter, state, action, &first);
        let mut current = first.state;
        let mut answered: usize = 0;
        let mut worked: usize = 0;
        while let (None, Some(pending)) = (&current.result, &current.pending) {
            let other = pending.player_id;
            if other == seat {
                // #2929: the seat's own question it works out is answered as `decide` answers it; the
                // greedy baseline's simulation (`First`, the gates' yardstick) leaves the seat's prompts
                // open, as before.
                let step = if tried == AnswersTried::Drawn {
                    worked_step(&current, seat)
                } else {
                    None
                };
                let Some((keyed, answer)) = step else {
                    break;
                };
                if worked >= KY_COMPETITION_MAX as usize {
                    counter.note_sim_error();
                    return Some(Err("too many worked answers in one step".to_string()));
                }
                current = match step_answer(&keyed, seat, answer, counter, "sim")? {
                    Ok(next) => next,
                    Err(error) => return Some(Err(error)),
                };
                worked += 1;
                continue;
            }
            if answered >= AI_SEARCH.max_auto_answers as usize {
                counter.note_sim_error();
                return Some(Err("too many opponent prompts in one step".to_string()));
            }
            current = match best_auto_answer(&current, other, tried, counter, "sim", prices)? {
                Ok(next) => next,
                Err(error) => return Some(Err(error)),
            };
            answered += 1;
        }
        Some(Ok(current))
    }));
    match run {
        Ok(step) => step,
        Err(payload) => Some(Err(note_sim_panic(counter, payload.as_ref()))),
    }
}

/// A passed turn's value: the line's hand eval, less the crystals the seat left unspent,
/// plus what that Float brought its Float-discount cards (R3695000).
fn passed_score(state: &GameState, seat: PlayerId, prices: &Prices) -> f64 {
    let unspent = state.players[seat].turn_log.unspent_at_end.unwrap_or(0);
    evaluate_priced(state, seat, NextSwing::Enemy, &AI_EVAL, prices)
        - AI_EVAL.unspent_mana * f64::from(unspent)
        + float_credit(state, seat, unspent, &AI_EVAL)
}

/// Where a line stops: a line still open in the seat's main phase ends its turn here (one node, when
/// one is left). Anything else stops where it stands.
pub fn close_line(
    state: &GameState,
    seat: PlayerId,
    root_turn: i32,
    counter: &dyn NodeCounter,
    prices: &Prices,
) -> GameState {
    // An open line with no prompt is the seat's own turn (`line_status`).
    if line_status(state, seat, root_turn) == LineStatus::Open
        && state.pending.is_none()
        && state.phase == Phase::Main
        && let Some(Ok(next)) = simulate(state, seat, &ActionBody::EndTurn, counter, prices)
    {
        return next;
    }
    state.clone()
}

/// The static value of a line that stopped at `state`: a passed turn pays for its unspent mana.
pub fn static_score(state: &GameState, seat: PlayerId, root_turn: i32, prices: &Prices) -> f64 {
    if line_status(state, seat, root_turn) == LineStatus::Passed {
        passed_score(state, seat, prices)
    } else {
        evaluate_priced(state, seat, NextSwing::Enemy, &AI_EVAL, prices)
    }
}

/// `items` sorted and joined by commas: a part of `search_signature` that two orders of the same moves
/// must sign alike.
fn sorted(items: impl Iterator<Item = String>) -> String {
    let mut items: Vec<String> = items.collect();
    items.sort();
    items.join(",")
}

/// What rides a card through its zones and changes how it plays later (#898): its memory, keys sorted
/// so the order a script wrote them in splits nothing, and its tuning (B3.4, R386). Each only when it
/// holds something, so a card without them signs as before.
fn rides_signature(card: &CardInstance) -> String {
    let mut signature = String::new();
    if !card.memory.is_empty() {
        let memory = sorted(card.memory.iter().map(|(key, value)| format!("{key}={value}")));
        signature.push_str(&format!(";m{memory}"));
    }
    if let Some(tuning) = &card.tuning {
        signature.push_str(&format!(";t{tuning:?}"));
    }
    signature
}

/// R4793000: what a card off the field was given, which rides it onto the field (R1878003): its buffs and
/// its granted keywords, sorted so two orders of the same grants split nothing. Each only when it holds
/// something, and only with `AI_SEARCH.hand_grants_signed`, so every other card signs as before.
fn grants_signature(card: &CardInstance) -> String {
    let mut signature = String::new();
    if !AI_SEARCH.hand_grants_signed {
        return signature;
    }
    if card.buffs.attack != 0 || card.buffs.health != 0 {
        signature.push_str(&format!(";b{}/{}", card.buffs.attack, card.buffs.health));
    }
    if !card.granted_keywords.is_empty() {
        let keywords = sorted(card.granted_keywords.iter().map(|keyword| format!("{keyword:?}")));
        signature.push_str(&format!(";k{keywords}"));
    }
    signature
}

/// What a card off the field is, for `search_signature` (B5 E39, #898; its grants, R4793000).
fn card_signature(card: &CardInstance) -> String {
    let enchantments = match &card.enchantments {
        Some(enchantments) if !enchantments.is_empty() => format!(";e{enchantments:?}"),
        _ => String::new(),
    };
    format!(
        "{}={}{}{}/{:?}{}{enchantments}{}",
        card.id,
        card.def_id,
        if card.radiant { "*" } else { "" },
        card.cost_mod,
        card.cost_override,
        rides_signature(card),
        grants_signature(card),
    )
}

/// Unit signature for search duplicate detection, incorporating layers (§10.4), #898, and freeze thaw (R1174000).
fn unit_play_signature(state: &GameState, unit: &CardInstance) -> String {
    let view = unit_view(state, unit);
    let frozen = unit.frozen.map(|thaw| format!(":f{thaw}")).unwrap_or_default();
    // R4808000: the damage chain a Churnwalker put the unit in (R3554007), only while it is in one.
    let shared = unit
        .shared_chain
        .map(|chain| format!(":c{chain}"))
        .unwrap_or_default();
    let split = unit
        .split_chain
        .map(|chain| format!(":x{chain}"))
        .unwrap_or_default();
    format!(
        "{}{}{}:{}/{}/{}/{}:{:?}:{:?}/{:?}:{}:{:?}:{:?}{}{frozen}{shared}{split}",
        unit.def_id,
        if unit.radiant { "*" } else { "" },
        if unit.vanilla { "~" } else { "" },
        view.attack,
        view.max_health,
        view.health,
        view.armor,
        view.keywords,
        unit.stats_override,
        unit.armor_override,
        u8::from(unit.divine_shield_spent == Some(true)),
        unit.counters,
        unit.enchantments,
        rides_signature(unit),
    )
}

/// Non-default player parts for `search_signature` (mana, riders R844, locks, fatigue, graveyard, R1854003, R4331001, R1224, #898).
fn push_side_parts(state: &GameState, player: PlayerId, parts: &mut Vec<String>) {
    let side = &state.players[player];
    let mana = &side.mana;
    if mana.max != max_mana_for(side) || mana.next_turn_mod != 0 || mana.perm_mod != 0 {
        parts.push(format!(
            "M{player}{}/{}/{}",
            mana.max, mana.next_turn_mod, mana.perm_mod
        ));
    }
    // R844: a lost refresh still to come, only while one is.
    if let Some(through) = side.lost_refresh_through {
        parts.push(format!("R{player}{through}"));
    }
    // R1854003: mana crystals a steal moved, which every later refresh reads, only while some are.
    if let Some(crystals) = side.mana_crystals {
        parts.push(format!("C{player}{crystals}"));
    }
    // R4331001: crystals a steal took past the cap, only while some stand.
    if let Some(crystals) = side.stolen_mana_crystals {
        parts.push(format!("S{player}{crystals}"));
    }
    if side
        .locks
        .units
        .iter()
        .chain(&side.locks.backrow)
        .any(|locked| *locked)
    {
        parts.push(format!(
            "L{player}{:?}/{:?}",
            side.locks.units, side.locks.backrow
        ));
    }
    if !side.mods.is_empty() {
        let mods = sorted(
            side.mods
                .iter()
                .map(|modifier| format!("{:?}{:?}", modifier.expiry, modifier.kind)),
        );
        parts.push(format!("X{player}{mods}"));
    }
    // The log's counts, not `unspentAtEnd`: the close of the other player's last turn stays in their
    // log all through the seat's turn (`turn.rs`), the same in every position a search compares.
    let log = &side.turn_log;
    let quiet = TurnLog {
        unspent_at_end: log.unspent_at_end,
        ..TurnLog::default()
    };
    if *log != quiet {
        let mut costs = log.costs_paid.clone().unwrap_or_default();
        costs.sort_unstable();
        parts.push(format!(
            "T{player}{}:{}:{costs:?}:{}:{:?}/{:?}/{:?}",
            log.cards_played,
            sorted(log.played_ids.iter().cloned()),
            sorted(
                log.played_by_type
                    .iter()
                    .flatten()
                    .map(|(kind, count)| format!("{kind:?}{count}"))
            ),
            log.mana_borrowed,
            log.borrowed_parts,
            log.mana_locked,
        ));
    }
    if side.fatigue_count != 0 {
        parts.push(format!("F{player}{}", side.fatigue_count));
    }
    if let Some(jade) = side.jade {
        parts.push(format!("J{player}{jade}"));
    }
    if let Some(extra) = side.extra_turns {
        parts.push(format!("E{player}{extra}"));
    }
    if let Some(cap) = side.hand_cap {
        parts.push(format!("C{player}{cap}"));
    }
    if !side.graveyard.is_empty() {
        parts.push(format!(
            "G{player}{}",
            sorted(side.graveyard.iter().map(card_signature))
        ));
    }
    if !side.exile.is_empty() {
        parts.push(format!(
            "Y{player}{}",
            sorted(side.exile.iter().map(card_signature))
        ));
    }
    if let Some(piles) = &side.backrow_piles
        && piles.iter().any(|pile| !pile.is_empty())
    {
        let piles = piles
            .iter()
            .map(|pile| pile.iter().map(card_signature).collect::<Vec<_>>().join(","))
            .collect::<Vec<_>>()
            .join("/");
        parts.push(format!("P{player}{piles}"));
    }
}

/// Position signature for the beam's duplicate check and, with the units' lanes (`position_key`, R4806000),
/// the lethal solver's visited set (R1224, #898, #1797, R3772000, R4808000).
pub fn search_signature(state: &GameState, seat: PlayerId) -> String {
    position_signature(state, seat, false)
}

/// R4132000: `search_signature` without where its cards stand: each side's unit parts sorted (each
/// leads with its unit's id, so the order is canonical) and its backrow signed as its cards sorted,
/// empty zones left out. The beam's lane variants read it; a lane that changes a card (an aura's
/// stats, a Cry's work) still splits two positions.
pub fn lane_free_signature(state: &GameState, seat: PlayerId) -> String {
    position_signature(state, seat, true)
}

/// R5344001: each zone of `player`'s two rows, in lane order: the card standing there, `-` when it is
/// open and `x` when it is not (a GIGA's covered zone, a Locked or reserved one).
fn side_zones(state: &GameState, player: PlayerId) -> String {
    [Row::Units, Row::Backrow]
        .into_iter()
        .map(|row| row_zones(state, player, row))
        .collect::<Vec<_>>()
        .join("/")
}

/// One row of `side_zones`.
fn row_zones(state: &GameState, player: PlayerId, row: Row) -> String {
    (1..=row_size(row))
        .map(|lane| {
            let slot = ZoneSlot { player, row, lane };
            match card_at(state, slot) {
                Some(card) => card.id.clone(),
                None if is_open(state, slot) => "-".to_string(),
                None => "x".to_string(),
            }
        })
        .collect::<Vec<_>>()
        .join(",")
}

/// R5344008: whether any active Unit of `player` has Cleave, whose splash meets the Units beside the one
/// it attacks (§6.1), so where the other side's Units stand is part of what it threatens.
fn fields_a_cleave(state: &GameState, player: PlayerId) -> bool {
    active_units_of(state, player)
        .into_iter()
        .any(|unit| has_keyword(&unit_view(state, unit).keywords, KeywordKind::Cleave))
}

/// The two signatures' one body; `lane_free` is R4132000's.
fn position_signature(state: &GameState, seat: PlayerId, lane_free: bool) -> String {
    let opp = opponent_of(seat);
    let mut parts: Vec<String> = vec![
        format!(
            "h{}/{}",
            state.players[opp].hero.health, state.players[opp].hero.armor
        ),
        format!(
            "m{}/{}",
            state.players[seat].hero.health, state.players[seat].hero.armor
        ),
        format!("${}", state.players[seat].mana.current),
        format!("n{}", state.players[opp].hand.len()),
        format!(
            "q{}",
            state
                .pending
                .as_ref()
                .map_or("-".to_string(), |pending| format!("{pending:?}"))
        ),
        format!(
            "l{}/{}",
            state.players[seat].library.len(),
            state.players[opp].library.len()
        ),
    ];
    for player in PLAYER_IDS {
        let mut units: Vec<String> = active_units_of(state, player)
            .into_iter()
            .map(|unit| {
                let attacks = unit
                    .exertion
                    .attacks
                    .unwrap_or(if unit.exertion.attacked { 1 } else { 0 });
                // R1829000: a card a Stack pile uncovers keeps its id and is summoning sick again, so the
                // sickness is part of the position, or two children that differ only in it would merge.
                let exerted = format!(
                    "{}{}{}",
                    attacks,
                    if unit.exertion.switched { 1 } else { 0 },
                    if is_sick(state, unit) { "z" } else { "" }
                );
                format!(
                    "{}:{}:{}/{}:{}:{}:{}",
                    unit.id,
                    unit.damage,
                    unit.buffs.attack,
                    unit.buffs.health,
                    exerted,
                    unit.position.map_or("ATK", |position| position.as_str()),
                    unit_play_signature(state, unit),
                )
            })
            .collect();
        // R4132000: the lane-free signature lists no lane order.
        if lane_free {
            units.sort();
        }
        parts.extend(units);
        // R5344008: while the other side fields a Cleave unit, its splash meets this side's Units beside
        // the one it attacks, so which of them stand side by side is part of the position (the Units above
        // list no lane); said only then, so every other signature stays as it was. The lane-free signature
        // leaves it out: such placements stay lane variants, which the reply tells apart (#1797).
        if !lane_free && fields_a_cleave(state, opponent_of(player)) {
            parts.push(format!("c{}", row_zones(state, player, Row::Units)));
        }
        // R1839000: a Dormant card is no active unit, yet it fills its zone and counts down: it is part of
        // the position, said only when there is one, so every other signature stays as it was.
        for unit in units_on_field_of(state, player) {
            if let Some(slumber) = unit.slumber {
                parts.push(format!("z{}:{:?}", unit.id, slumber.turns));
            }
            // R1852000: and a Dormant Starship is the pieces fused into it, which its definition names.
            if let Some(ship) = unit.starship.as_ref().filter(|_| unit.slumber.is_some()) {
                parts.push(format!("s{}:{}:{}", unit.id, unit.def_id, ship.pieces.len()));
            }
        }
        let zones = state.players[player].backrow.iter().map(|card| {
            card.as_ref().map(|card| {
                // R686: a revealed card shows its face but is not face-up (a Trap of it still fires).
                let face = if card.face_up == Some(true) {
                    "^"
                } else if card.revealed == Some(true) {
                    "~"
                } else {
                    ""
                };
                format!("{}{face}:{:?}", card_signature(card), card.counters)
            })
        });
        // R4132000: the lane-free signature signs the backrow's cards alone, sorted.
        let backrow = if lane_free {
            sorted(zones.flatten())
        } else {
            zones
                .map(|zone| zone.unwrap_or_else(|| "-".to_string()))
                .collect::<Vec<_>>()
                .join(",")
        };
        parts.push(format!("b{backrow}"));
        push_side_parts(state, player, &mut parts);
    }
    parts.push(format!(
        "H{}",
        state.players[seat]
            .hand
            .iter()
            .map(card_signature)
            .collect::<Vec<_>>()
            .join(",")
    ));
    // R5344001: while the seat holds a card that enters GIGA, where its own cards stand decides where that
    // card fits (four zones, two lanes wide, R3546000), so each zone of its two rows is part of the
    // position; said only then, so every other signature stays as it was.
    if state.players[seat]
        .hand
        .iter()
        .any(|card| enters_giga(state, card))
    {
        parts.push(format!("g{}", side_zones(state, seat)));
    }
    // R1224: a debt is part of the position — but only when one is owed, so signatures without debt
    // stay exactly as they were.
    let owed = owed_mana_of(state, seat);
    if owed > 0 {
        parts.push(format!("d{owed}"));
    }
    // #898: the game's delayed effects and marks, by the same rule — only when there are some, sorted,
    // and without the sequence ids the engine names them by.
    if !state.delayed.is_empty() {
        let delayed = sorted(state.delayed.iter().map(|entry| {
            format!(
                "{}{:?}{:?}{:?}{:?}{:?}",
                entry.owner, entry.at, entry.not_before, entry.resume, entry.watch, entry.hand_watch
            )
        }));
        parts.push(format!("D{delayed}"));
    }
    if let Some(marks) = &state.marks
        && !marks.is_empty()
    {
        let marks = sorted(
            marks
                .iter()
                .map(|mark| format!("{}:{}:{}", mark.instance_id, mark.mark, mark.color)),
        );
        parts.push(format!("K{marks}"));
    }
    // R3772000: the secrets a Mind Games kept, by the same rule: each one's owner, choice and whether
    // it is revealed, sorted and without the id the engine minted it, so the three choices of one cast
    // stay three positions.
    if let Some(secrets) = &state.secrets
        && !secrets.is_empty()
    {
        let secrets = sorted(secrets.iter().map(|secret| {
            format!(
                "{}:{}:{}",
                secret.owner,
                secret.choice.map_or("-", |choice| choice.as_str()),
                if secret.revealed == Some(true) { "r" } else { "" }
            )
        }));
        parts.push(format!("S{secrets}"));
    }
    // R1853004: an open Marketplace's deals change the seat's Credits and its stock, which are part of
    // the position only while it is open, so every other signature stays as it was (a card bought or
    // sold is in the hand's part).
    if let Some(market) = &state.marketplace {
        let side = &state.players[seat];
        parts.push(format!(
            "W{}:{:?}",
            side.market_credits.unwrap_or(0),
            market
                .offers
                .iter()
                .map(|offer| offer.bought[seat])
                .collect::<Vec<_>>()
        ));
    }
    // R3951100: while a Feng Shui acts, the seat's last element judges its next play and the evaluation
    // reads it (`feng_shui_outlook`), so two orders of the same plays that end on different elements are
    // two positions; said only then, so every other signature stays as it was.
    if feng_shui_acts(state)
        && let Some(element) = subsystems::feng_shui::last_element(state, seat)
    {
        parts.push(format!("E{}", element.as_str()));
    }
    // R4808000: while a card that copies the last Spell (C #57 Echo) is where the seat could play it
    // (its hand or its graveyard), the last Spell is that card's text (`subsystems::copied_text_of`),
    // so two orders of the same plays that end on different Spells are two positions; said only then,
    // so every other signature stays as it was.
    let side = &state.players[seat];
    if side
        .hand
        .iter()
        .chain(&side.graveyard)
        .any(subsystems::copies_text)
    {
        let last = state.last_spell.as_ref().map_or("-".to_string(), |last| {
            format!("{}{}", last.def_id, if last.radiant { "*" } else { "" })
        });
        parts.push(format!("V{last}"));
    }
    parts.join("|")
}

/// Every unit's lane, Dormant cards included, with an animated card's home zone beside it (R4808000),
/// each side's in `units_on_field_of` order, the sides in `PLAYER_IDS` order (#1797): what
/// `search_signature` leaves out. The beam's duplicate check reads the two together, as `position_key` does
/// for the lethal solver's and the concession check's walks, so two placements of one play that differ only
/// in lane stay two positions, while two orders of the same moves into the same lanes stay one.
pub fn unit_lanes(state: &GameState) -> String {
    PLAYER_IDS
        .into_iter()
        .map(|player| {
            units_on_field_of(state, player)
                .into_iter()
                .map(|unit| {
                    let lane = slot_of(state, unit).map_or(0, |slot| slot.lane);
                    // R4808000: an animated card's home, the backrow zone it goes back to.
                    match home_of(state, &unit.id) {
                        Some(home) => format!("{lane}h{}{}", home.zone.player, home.zone.lane),
                        None => lane.to_string(),
                    }
                })
                .collect::<Vec<_>>()
                .join(",")
        })
        .collect::<Vec<_>>()
        .join("/")
}

/// A position of the lethal solver's and the concession check's walks (R4806000, R2660000): the
/// search's own identity for it (`search_signature`) and the units' lanes, which that leaves out, so a
/// unit played into another lane is another position, while two orders of the same moves into the same
/// lanes stay one.
pub(crate) fn position_key(state: &GameState, seat: PlayerId) -> String {
    format!("{}|{}", search_signature(state, seat), unit_lanes(state))
}
