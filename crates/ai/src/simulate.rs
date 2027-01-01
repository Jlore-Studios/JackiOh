//! Simulation through the real reducer (https://github.com/Jlore-Studios/JackiOh/blob/636d34b9a749d069264b438f761b82c9238e2bd7/docs/polish/3-ai.md, SPEC §9.9). Every engine `reduce`
//! costs one node of the decision's counter, so budgets are deterministic; an engine panic is caught and
//! counted in `SearchStats.simPanics`. Counters use interior mutability (`types.rs`).

use std::cell::{Cell, OnceCell};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;

use jackioh_engine::effects::is_contained;
use jackioh_engine::subsystems::ky_competition::worked_answer;
use jackioh_engine::{
    ANSWER_KEY, ANSWER_STOP_KEY, Action, ActionBody, AppliedAction, AuraTable, CardInstance, ConditionZone,
    GameEvent, GameState, HookName, KY_COMPETITION_MAX, KeywordKind, NONCE_HISTORY, OffFieldZone, PLAYER_IDS,
    Phase, PlayerId, PromptKind, RESOLUTION_EVENT_CAP, ReduceResult, Rng, Row, Selection, TurnLog, ZoneSlot,
    acting_units_of, attack_target_of, card_at, condition_active, entry_size, find_instance, front_of,
    home_of, identity_of, is_open, is_sick, legal_actions, max_mana_for, opponent_of, owed_mana_of,
    play_cost, preview_of, printed_cost, reduce_searching, room_in, row_size, self_def_ids, slot_of,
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

/// A root counter, or a slice of a parent.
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
        /// R3498000: the beam's early stop, polled once `root_tried` (R4801000).
        wrap_up: Option<&'a dyn Fn() -> bool>,
        /// R4801000: `end_root` was called (the beam tried every root move).
        root_tried: Cell<bool>,
        /// R4604014: the beam's slice, its own limit binding once `root_tried`.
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
                // R4604014: the slice's limit binds only once `root_tried`.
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
                // R3498000: the wrap-up is the host's clock.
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

/// R3575603: an expensive step a decision simulated, and the engine's answer.
struct MemoEntry {
    state: GameState,
    seat: PlayerId,
    action: ActionBody,
    stepped: ReduceResult,
}

/// R3575603: the expensive steps one decision simulated (at most `AI_SEARCH.memo_steps`), so the engine runs
/// a repeated step once. A step is a function of its state and action (CLAUDE.md rule 4) and only the
/// dedupe reads earlier nonces (`GameState.applied`), so states differing only there are one input; the
/// answer's nonces are rebuilt as the engine's `remember_nonce` does, capped at `NONCE_HISTORY`.
#[derive(Default)]
pub struct SimMemo {
    entries: Cell<Vec<MemoEntry>>,
    /// R8417002: the `turn_scorer_def_ids` cards, by controller and definition, whose Start of turn a probe of
    /// this decision has fired.
    probe_scorers: Cell<Vec<(PlayerId, String)>>,
    walked: Cell<Option<Box<Walked>>>,
}

/// The steps the lethal walks took from one root, in the order taken, so the next walk and the beam take a
/// line they walked without the engine. A step is a function of its root and line (CLAUDE.md rule 4) but
/// for its nonces, which no other step of the decision holds: each names the node it was taken on.
struct Walked {
    root: GameState,
    seat: PlayerId,
    /// The steps from the root.
    first: Vec<usize>,
    steps: Vec<WalkedStep>,
}

struct WalkedStep {
    action: ActionBody,
    /// `None` once the beam has taken it.
    state: Option<Rc<GameState>>,
    /// What the step costs, its surcharges with it.
    nodes: usize,
    next: Vec<usize>,
}

impl Walked {
    fn after(&self, from: &[usize], action: &ActionBody) -> Option<usize> {
        from.iter()
            .copied()
            .find(|at| self.steps.get(*at).is_some_and(|step| step.action == *action))
    }

    /// The steps that follow `line`, or `None` when a step of it is not kept.
    fn from(&self, line: &[ActionBody]) -> Option<&[usize]> {
        line.iter().try_fold(self.first.as_slice(), |from, action| {
            let at = self.after(from, action)?;
            Some(self.steps.get(at)?.next.as_slice())
        })
    }

    fn step(&mut self, line: &[ActionBody], action: &ActionBody) -> Option<&mut WalkedStep> {
        let at = self.after(self.from(line)?, action)?;
        self.steps.get_mut(at)
    }

    /// The quick walk's steps are kept, and past their count the root's own alone: one state is about 144 KB
    /// in 471 allocations, and a longer walk's took more from the caches than they gave back.
    fn keep(&mut self, line: &[ActionBody], step: WalkedStep) {
        let at = self.steps.len();
        if !line.is_empty() && at >= AI_SEARCH.lethal_quick_nodes.max(0) as usize {
            return;
        }
        match line.split_last() {
            None => self.first.push(at),
            Some((last, before)) => match self.step(before, last) {
                Some(parent) => parent.next.push(at),
                None => return,
            },
        }
        self.steps.push(step);
    }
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

/// R9739000: whether `action`, `seat`'s play that reached `next`, spent a card and its mana on nothing.
/// `reference` is where not casting it leads: the state it was cast from while the turn is open, and the one
/// End turn reaches from there when the cast ended the turn (R82).
pub fn idle_cast(reference: &GameState, next: &GameState, seat: PlayerId, action: &ActionBody) -> bool {
    let ActionBody::Play { instance_id, .. } = action else {
        return false;
    };
    next.pending.is_none()
        && next.result.is_none()
        && next
            .applied
            .last()
            .is_some_and(|step| only_play_events(reference, next, seat, instance_id, &step.events))
        && same_but_cast(reference, next, seat, instance_id)
        && !count_read(reference, next, seat, instance_id)
}

/// R9739000: whether a step's `events` up to its automatic End turn are a paid play's own, and the mana fell
/// by its cost alone.
fn only_play_events(
    reference: &GameState,
    next: &GameState,
    seat: PlayerId,
    id: &str,
    events: &[GameEvent],
) -> bool {
    let ended = events
        .iter()
        .position(|event| matches!(event, GameEvent::TurnAutoEnded { .. }));
    let mut cost = None;
    for event in &events[..ended.unwrap_or(events.len())] {
        let own = match event {
            GameEvent::ManaChanged { player, .. } => *player == seat,
            GameEvent::CardPlayed {
                instance_id,
                cost_paid,
                ..
            } => {
                cost = Some(*cost_paid);
                instance_id == id
            }
            GameEvent::HookResolving { source_id, .. } => source_id == id,
            // A swap of two empty boards says so too; `same_but_cast` sees one that moved anything.
            GameEvent::Swapped { .. } => true,
            GameEvent::CardAnnounced { instance_id, .. }
            | GameEvent::EnteredGraveyard { instance_id, .. }
            | GameEvent::CardResolved { instance_id, .. } => instance_id == id,
            _ => false,
        };
        if !own {
            return false;
        }
    }
    let mana = |state: &GameState| {
        let side = &state.players[seat];
        if ended.is_some() {
            side.turn_log.unspent_at_end
        } else {
            Some(side.mana.current)
        }
    };
    cost.is_some_and(|cost| {
        cost > 0
            && mana(reference)
                .zip(mana(next))
                .is_some_and(|(before, after)| before - after == cost)
    })
}

/// R9739000: whether `next` is `reference` with the card `id` moved from a hand with room to the graveyard
/// for good, but for the play's own records. A field not named here counts as a change.
fn same_but_cast(reference: &GameState, next: &GameState, seat: PlayerId, id: &str) -> bool {
    let (before, after) = (&reference.players[seat], &next.players[seat]);
    let (Some(held), Some(spent)) = (
        before.hand.iter().position(|card| card.id == id),
        after.graveyard.iter().position(|card| card.id == id),
    ) else {
        return false;
    };
    if after.graveyard[spent].return_to_hand_at_end_of_turn == Some(true)
        || room_in(reference, seat, OffFieldZone::Hand) == 0
        || spent > before.graveyard.len()
    {
        return false;
    }
    let mut cast = reference.clone();
    cast.applied.clone_from(&next.applied);
    cast.next_id = next.next_id;
    cast.next_seq = next.next_seq;
    cast.counters.played = next.counters.played;
    cast.last_spell.clone_from(&next.last_spell);
    // The first play logged opens both sides' logs.
    for player in PLAYER_IDS {
        cast.players[player]
            .recursion
            .clone_from(&next.players[player].recursion);
    }
    let side = &mut cast.players[seat];
    side.hand.remove(held);
    side.graveyard.insert(spent, after.graveyard[spent].clone());
    side.mana.current = after.mana.current;
    side.turn_log.clone_from(&after.turn_log);
    side.game_log.clone_from(&after.game_log);
    side.last_float = after.last_float;
    if let Some(shown) = &mut side.revealed_hand_cards {
        shown.retain(|shown| shown != id);
        if shown.is_empty() {
            side.revealed_hand_cards = None;
        }
    }
    cast == *next
}

/// R9739000: whether another card reads a count the cast of `id` raised: a card of the seat's hand or of
/// either field whose cost, glow, preview or stats moved, a copier of the last Spell (C #57 Echo), or a
/// reader of the Recursion log (R4589000) on either field or anywhere of the seat's. One in the enemy's hand or
/// library is a guess (R185), so it reads nothing here.
fn count_read(reference: &GameState, next: &GameState, seat: PlayerId, id: &str) -> bool {
    let side = &reference.players[seat];
    let field = || {
        PLAYER_IDS.into_iter().flat_map(|player| {
            units_on_field_of(reference, player)
                .into_iter()
                .chain(reference.players[player].backrow.iter().flatten())
        })
    };
    if side.recursion != next.players[seat].recursion
        && [&side.hand, &side.graveyard, &side.library]
            .into_iter()
            .flatten()
            .chain(field())
            .any(|card| card.id != id && jackioh_engine::recursion_log::keeps_log(reference, card))
    {
        return true;
    }
    if reference.last_spell != next.last_spell
        && side
            .hand
            .iter()
            .chain(&side.graveyard)
            .any(|card| card.id != id && subsystems::copies_text(card))
    {
        return true;
    }
    let reads = |state: &GameState, card: &CardInstance, zone: ConditionZone| {
        (
            condition_active(state, card, card.controller, zone),
            preview_of(state, card, card.controller, zone),
        )
    };
    let hand_moved = side.hand.iter().filter(|card| card.id != id).any(|card| {
        find_instance(next, &card.id).is_none_or(|after| {
            play_cost(reference, card) != play_cost(next, after)
                || reads(reference, card, ConditionZone::Hand) != reads(next, after, ConditionZone::Hand)
        })
    });
    hand_moved
        || field().any(|card| {
            find_instance(next, &card.id).is_none_or(|after| {
                unit_view(reference, card) != unit_view(next, after)
                    || reads(reference, card, ConditionZone::Field)
                        != reads(next, after, ConditionZone::Field)
            })
        })
}

impl SimMemo {
    pub fn len(&self) -> usize {
        let entries = self.entries.take();
        let len = entries.len();
        self.entries.set(entries);
        len
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Reads and keeps `seat`'s lines from `root` from here on, dropping those of any other root.
    pub(crate) fn walk_from(&self, root: &GameState, seat: PlayerId) {
        let walked = self.walked.take();
        self.walked.set(match walked {
            Some(kept) if kept.seat == seat && kept.root == *root => Some(kept),
            _ => Some(Box::new(Walked {
                root: root.clone(),
                seat,
                first: Vec::new(),
                steps: Vec::new(),
            })),
        });
    }

    pub(crate) fn forget_walk(&self) {
        self.walked.set(None);
    }

    fn with_walk<T>(&self, read: impl FnOnce(&mut Walked) -> Option<T>) -> Option<T> {
        let mut walked = self.walked.take()?;
        let out = read(&mut walked);
        self.walked.set(Some(walked));
        out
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
        // R8517000
        let causes = stepped
            .state
            .applied
            .last()
            .filter(|entry| entry.events == stepped.events)
            .map(|entry| entry.causes.clone())
            .unwrap_or_default();
        applied.push(AppliedAction {
            nonce: nonce.to_string(),
            events: stepped.events.clone(),
            causes,
        });
        let excess = applied.len().saturating_sub(NONCE_HISTORY);
        applied.drain(0..excess);
        stepped.state.applied = applied;
        Some(stepped)
    }

    /// R8417002: whether this is the decision's first probe firing of a Start of turn of `controller`'s
    /// `def_id`, noting it.
    fn first_probe_firing(&self, controller: PlayerId, def_id: &str) -> bool {
        let mut fired = self.probe_scorers.take();
        let first = !fired.iter().any(|(seat, id)| *seat == controller && id == def_id);
        if first {
            fired.push((controller, def_id.to_string()));
        }
        self.probe_scorers.set(fired);
        first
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

/// A slice of `parent`, at most `limit` more nodes; running out does not stop the parent, so the solver's
/// rest goes to the beam.
pub fn create_sub_counter<'a>(parent: &'a dyn NodeCounter, limit: usize) -> CountingNodeCounter<'a> {
    create_wrap_up_counter(parent, limit, None)
}

/// R3498000: `create_sub_counter` that also refuses once `wrap_up` is true, polled per node from `end_root`
/// (R4801000) to `end_exploring`; its parent runs on.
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

/// R4604014: the beam's slice, whose `limit` binds, like its wrap-up (R4801000), only from `end_root`, so a
/// dear root move still closes a line; the parent's limit and clock still bind.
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

/// A caught panic counts as a failed simulation and a panic, the first's message kept; returns it.
pub(crate) fn note_sim_panic(counter: &dyn NodeCounter, payload: &(dyn std::any::Any + Send)) -> String {
    counter.note_sim_error();
    let message = panic_message(payload);
    counter.record_sim_panic(&message);
    message
}

/// A panic payload's message.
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

/// R8417000: whether `action` plays or reveals a `playable_first_def_ids` card, whose ranking also tries each
/// ranked card for a play (R7407000).
fn deals_playable_first(state: &GameState, action: &ActionBody) -> bool {
    match action {
        ActionBody::Play { instance_id, .. } | ActionBody::Activate { instance_id, .. } => {
            find_instance(state, instance_id)
                .is_some_and(|card| stands_for_any(state, &card.def_id, AI_SEARCH.playable_first_def_ids))
        }
        _ => false,
    }
}

/// R8417000: `AI_SEARCH.playable_first_nodes` for each of `deals` playable-first deals.
fn playable_first_nodes(deals: usize) -> usize {
    deals * AI_SEARCH.playable_first_nodes.max(0) as usize
}

/// Up-front node surcharge for heavy actions (expensive scorers §10.7, an attack a turn-granting trap
/// would answer (§8.5 core-096, R4809001), watching players, or R186 sweep flags).
pub fn surcharge_nodes(state: &GameState, actor: PlayerId, action: &ActionBody) -> usize {
    let scorer = if ranks_every_card(state, action) {
        AI_SEARCH.expensive_def_nodes.max(0) as usize
            + playable_first_nodes(usize::from(deals_playable_first(state, action)))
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
            // R4809001: only an attack the trap answers, one its projection calls lethal
            // (`subsystems::is_lethal`, R44): Trample excess through a Unit (R176), effective_life (R964000),
            // never a hero that cannot lose (R2201000).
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
    events_surcharge(&stepped.events)
}

/// R4595003: a step's event nodes beyond its one, one per `AI_SEARCH.events_per_node` past
/// `AI_SEARCH.free_events`; the trigger probes' casts and hits pay it too (R5247000). R8038000: a step the
/// engine's loop cap stopped (`loopCapped`, R3925000) counts at least `RESOLUTION_EVENT_CAP` events, the work
/// the cap trips on whether one loop went round that often or it emitted that many. R9665002: and one per
/// `AI_SEARCH.casts_per_node` cards it cast or played past `AI_SEARCH.free_casts`.
pub(crate) fn events_surcharge(events: &[GameEvent]) -> usize {
    let capped = events
        .iter()
        .rev()
        .any(|event| matches!(event, GameEvent::LoopCapped { .. }));
    let counted = if capped {
        events.len().max(RESOLUTION_EVENT_CAP)
    } else {
        events.len()
    };
    let casts = events
        .iter()
        .filter(|event| matches!(event, GameEvent::CardAnnounced { .. }))
        .count();
    past_free(counted, AI_SEARCH.free_events, AI_SEARCH.events_per_node)
        + past_free(casts, AI_SEARCH.free_casts, AI_SEARCH.casts_per_node)
}

/// One per `per` of `count` past `free`.
fn past_free(count: usize, free: i32, per: i32) -> usize {
    let free = usize::try_from(free).unwrap_or(0);
    match usize::try_from(per) {
        Ok(per) if per > 0 => count.saturating_sub(free) / per,
        _ => 0,
    }
}

/// Post-step surcharge for unannounced expensive card resolves like random/graveyard casts,
/// R5679000 for each ranking a turn's start ran (`turn_scorer_nodes`), R8127000 for each whole-catalog
/// Discover of a `catalog_discover_def_ids` card the step ran (`catalog_discover_charge`), and R8417001 for a
/// ranked Discover the step opened with nothing to pay for it (`opened_scorer_charge`).
pub fn announced_surcharge_nodes(state: &GameState, action: &ActionBody, stepped: &ReduceResult) -> usize {
    announced_cast_nodes(state, action, stepped)
        + turn_scorer_nodes(stepped)
        + catalog_discover_charge(state, action, stepped)
        + opened_scorer_charge(state, action, stepped)
}

/// R8000001: `judged_card_nodes` for each card in a hand a Scout (VG #114, #115) judged once the step settled
/// (`pareto::scouted_ids`): any step that leaves a main phase open, on either player's turn.
pub fn scouted_surcharge_nodes(stepped: &ReduceResult) -> usize {
    let state = &stepped.state;
    if state.result.is_some() || state.pending.is_some() || state.phase != Phase::Main {
        return 0;
    }
    let judged: usize = PLAYER_IDS
        .into_iter()
        .filter(|&player| subsystems::scouting(state, opponent_of(player)))
        .map(|player| state.players[player].hand.len())
        .sum();
    judged * AI_SEARCH.judged_card_nodes.max(0) as usize
}

/// R8417001: `expensive_def_nodes` for a step that left a new Discover of an `expensive_def_ids` card open
/// (Core #97 Zephyrs', whose options the §10.7 scorer ranks as the prompt opens) when neither its action's
/// up-front charge (a Play or reveal of such a card, `ranks_every_card`) nor a cast of one it announced
/// (`announced_cast_nodes`) paid for that ranking: an answer that opens one.
fn opened_scorer_charge(state: &GameState, action: &ActionBody, stepped: &ReduceResult) -> usize {
    let ids = AI_SEARCH.expensive_def_ids;
    let opened = stepped.state.pending.as_ref().is_some_and(|pending| {
        pending.kind == PromptKind::Discover
            && stands_for_any(&stepped.state, &pending.resume.def_id, ids)
            && state
                .pending
                .as_ref()
                .is_none_or(|before| before.id != pending.id)
    });
    let announced = stepped.events.iter().any(|event| {
        matches!(event, GameEvent::CardAnnounced { def_id, .. } if stands_for_any(&stepped.state, def_id, ids))
    });
    if !opened || announced || ranks_every_card(state, action) {
        return 0;
    }
    AI_SEARCH.expensive_def_nodes.max(0) as usize
}

/// R8127000: `catalog_discover_nodes` for each whole-catalog Discover of an `AI_SEARCH.catalog_discover_def_ids`
/// card (or a fused card holding one) the step ran: one for a step that left a new Discover of such a card
/// open, its play or the answer to any of its Discovers but the last, and `catalog_cast_discovers` for each cast of one the
/// step announced without playing it (Plagiarized: Rerun's recasts), whose Discovers it answered at random.
fn catalog_discover_charge(state: &GameState, action: &ActionBody, stepped: &ReduceResult) -> usize {
    let ids = AI_SEARCH.catalog_discover_def_ids;
    let opened = stepped.state.pending.as_ref().is_some_and(|pending| {
        pending.kind == PromptKind::Discover
            && stands_for_any(&stepped.state, &pending.resume.def_id, ids)
            && state
                .pending
                .as_ref()
                .is_none_or(|before| before.id != pending.id)
    });
    let announced = stepped
        .events
        .iter()
        .filter(|event| {
            matches!(event, GameEvent::CardAnnounced { def_id, .. } if stands_for_any(&stepped.state, def_id, ids))
        })
        .count();
    let played = match action {
        ActionBody::Play { instance_id, .. } | ActionBody::Activate { instance_id, .. } => usize::from(
            find_instance(state, instance_id).is_some_and(|card| stands_for_any(state, &card.def_id, ids)),
        ),
        _ => 0,
    };
    let per = AI_SEARCH.catalog_discover_nodes.max(0) as usize;
    let recast = announced.saturating_sub(played) * AI_SEARCH.catalog_cast_discovers.max(0) as usize;
    (usize::from(opened) + recast) * per
}

/// R5679000: `expensive_def_nodes` for each `turn_scorer_def_ids` card holding a Start of turn
/// (`trigger_holders_with_hook`) for a player whose turn the step started, read after the step.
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

/// What a step's casts of `expensive_def_ids` cards it did not pay for up front cost, R8417000's
/// `playable_first_nodes` on top for each such cast of a `playable_first_def_ids` card.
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
    let dealt = stepped
        .events
        .iter()
        .filter(|event| {
            matches!(event, GameEvent::CardAnnounced { def_id, .. }
                if stands_for_any(&stepped.state, def_id, AI_SEARCH.playable_first_def_ids))
        })
        .count();
    announced.saturating_sub(prepaid) * AI_SEARCH.expensive_def_nodes.max(0) as usize
        + playable_first_nodes(dealt.saturating_sub(usize::from(deals_playable_first(state, action))))
}

/// Takes a step's `announced_surcharge_nodes`, `event_surcharge_nodes` (R4595003) and
/// `scouted_surcharge_nodes` (R8000001) while `counter` gives them: the step stands, and a spent counter stops the search at its next node.
pub(crate) fn charge_announced(
    counter: &dyn NodeCounter,
    state: &GameState,
    action: &ActionBody,
    stepped: &ReduceResult,
) {
    let nodes = announced_surcharge_nodes(state, action, stepped)
        + event_surcharge_nodes(stepped)
        + scouted_surcharge_nodes(stepped);
    for _ in 0..nodes {
        if !counter.take() {
            return;
        }
    }
}

/// R8417002: whether a decision's probe may fire `holder`'s Start of turn: always for a card outside
/// `turn_scorer_def_ids`; for one inside (its Start of turn ranks every shipped card, R5679000), only the
/// decision's first firing of that card for its controller (`SimMemo`), the one that prices it (R2477000),
/// as `turn_hook_prices` prices each card once per controller.
pub(crate) fn probe_fires_start(
    counter: &dyn NodeCounter,
    state: &GameState,
    holder: &jackioh_engine::TriggerHolder,
) -> bool {
    !stands_for_any(state, &holder.card.def_id, AI_SEARCH.turn_scorer_def_ids)
        || counter
            .sim_memo()
            .is_none_or(|memo| memo.first_probe_firing(holder.controller, &holder.card.def_id))
}

/// Whether `def_id`, or a fused definition's ingredient (R77, `self_def_ids`), is among `ids`: a
/// fused card runs every ingredient's script.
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

/// The answers `best_auto_answer` tries, Concede left out; `Drawn` samples
/// `AI_SEARCH.max_auto_answer_options` in `action_key` order (R185), but a Plague Counter's placement under
/// a Living Bomb, which aims a destroy, takes all, the enemy's permanents first (R4154402).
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

/// R5224002: the first card new to `seat`'s hand in `next` whose `play_cost` is below its printed cost:
/// what a listed discount play added (Half-True Craft a Card's fused card at (0)).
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

/// R5419002: what an answer of an `AI_SEARCH.discount_def_ids` card's prompt is worth to `answerer` once it
/// plays the card handed it below printed cost (`added_play_score`, scored as the held answer is).
/// `Some(None)` for an unlisted card's prompt; the card is the one asking's identity (R9157000).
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
            .contains(&identity_of(&pending.resume.def_id))
    });
    if !listed {
        return Some(None);
    }
    added_play_score(before, next, answerer, swing, counter, prices)
}

/// R5419002, R7321001: what `next` is worth to `answerer` once it plays the card `added_below_printed` finds,
/// scored with `swing`. `Some(None)` with no such play or when it fails or prompts; `None` once spent (R185).
pub(crate) fn added_play_score(
    before: &GameState,
    next: &GameState,
    answerer: PlayerId,
    swing: NextSwing,
    counter: &dyn NodeCounter,
    prices: &Prices,
) -> Option<Option<f64>> {
    let own_prompt = next
        .pending
        .as_ref()
        .is_some_and(|pending| pending.player_id == answerer);
    if own_prompt || next.result.is_some() {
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

/// The best auto-answer from the answerer's side (R185), one node each; `None` once spent.
/// R5419002: a listed discount answer scores the better of holding and playing its card
/// (`played_added_score`).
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

/// R1563005, R1184002: `decide`'s worked answer to `seat`'s question (`worked_answer`:
/// KY's Competition, KY's Test's Easy problem), on a copy of `state` keyed with it so the step judges it
/// right without the true key (R465); at the face's expected streak, Stopped, summoning that Kenny
/// (R1184000).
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

/// `seat`'s `answer` stepped on `state`: one node (`None` once spent), a refusal a failed simulation;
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
    let next = reduce_searching(state, &action);
    if let Some(error) = next.error {
        counter.note_sim_error();
        return Some(Err(error));
    }
    charge_announced(counter, state, &action.body, &next);
    Some(Ok(next.state))
}

/// How the beam ranks a child waiting on `seat`'s own prompt (search.rs): its prompts answered
/// (`best_auto_answer`, worked ones by `worked_step`), at most AI_SEARCH.max_auto_answers, then the hand
/// eval. Only a score; `None` keeps the plain evaluation.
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

/// R4807000: `simulate`'s refusal when a step's up-front surcharge does not fit the slice: the slice's
/// refusal, not the step's, which the lethal solver's first walk reads as a cut.
pub(crate) const UNPAID_SURCHARGE: &str = "the step's surcharge does not fit the budget's slice";

/// One AI action on a determinized state, later prompts auto-answered; `None` once the counter is spent.
pub fn simulate(
    state: &GameState,
    seat: PlayerId,
    action: &ActionBody,
    counter: &dyn NodeCounter,
    prices: &Prices,
) -> Option<SimStep> {
    simulate_answering(state, seat, action, counter, AnswersTried::Drawn, prices)
}

/// `simulate` answering each opponent prompt with its first legal action (the greedy baseline).
pub fn simulate_first_answers(
    state: &GameState,
    seat: PlayerId,
    action: &ActionBody,
    counter: &dyn NodeCounter,
) -> Option<SimStep> {
    simulate_answering(state, seat, action, counter, AnswersTried::First, Prices::NONE)
}

/// R4799000: the greedy baseline's and skill miss's one-ply step, on a counter sized for it alone, so each
/// candidate gets its simulation. R7672000: each panic that counter caught is then counted on `tally` too
/// (one failed simulation and one panic, the first's message kept, as `note_sim_panic` counts), so the
/// caller's records see it; the step itself reads nothing of `tally`, so it steps as it did without it.
pub fn one_ply_step(
    det: &GameState,
    seat: PlayerId,
    action: &ActionBody,
    tally: &dyn NodeCounter,
) -> Option<SimStep> {
    let nodes = 1 + AI_SEARCH.max_auto_answers as usize + surcharge_nodes(det, seat, action);
    let counter = create_node_counter(nodes, None);
    let step = simulate_first_answers(det, seat, action, &counter);
    let message = counter.first_sim_panic().unwrap_or_default();
    for _ in 0..counter.sim_panics() {
        tally.note_sim_error();
        tally.record_sim_panic(&message);
    }
    step
}

/// R7672000: a tally's node limit. It only gathers the panics `one_ply_step` hands it and lends no node:
/// each step runs on a counter of its own (R4799000).
const TALLY_NODES: usize = 0;

/// R7672000: a counter that only tallies the panics of the one-ply probes it is handed
/// (`skill_miss_action_counted`, `greedy_action_counted`), of `lethal_hint_counted` and of
/// `unstoppable_lethal_counted`; nothing takes a node from it.
pub fn create_tally_counter() -> CountingNodeCounter<'static> {
    create_node_counter(TALLY_NODES, None)
}

/// `simulate` of `action` at the end of `line` from the lethal walks' root (`SimMemo::walk_from`), read from
/// the walk that took it before, or kept for the next.
pub(crate) fn simulate_walk(
    line: &[ActionBody],
    state: &GameState,
    seat: PlayerId,
    action: &ActionBody,
    counter: &dyn NodeCounter,
    prices: &Prices,
) -> Option<Result<Rc<GameState>, String>> {
    let Some(memo) = counter.sim_memo() else {
        return Some(simulate(state, seat, action, counter, prices)?.map(Rc::new));
    };
    let kept = memo.with_walk(|walked| {
        let step = walked.step(line, action)?;
        Some((step.state.clone()?, step.nodes))
    });
    if let Some((next, nodes)) = kept
        && counter.used() + nodes <= counter.limit()
    {
        return take_all(counter, nodes).then_some(Ok(next));
    }
    let (used, errors) = (counter.used(), counter.sim_errors());
    let next = match simulate(state, seat, action, counter, prices)? {
        Ok(next) => Rc::new(next),
        Err(error) => return Some(Err(error)),
    };
    // One action and no answer after it: a prompt's answer reads the prices and the nodes left.
    if next.applied.len() == state.applied.len() + 1
        && counter.sim_errors() == errors
        && counter.stopped_by() == StoppedBy::Exhausted
    {
        memo.with_walk(|walked| {
            walked.keep(
                line,
                WalkedStep {
                    action: action.clone(),
                    state: Some(Rc::clone(&next)),
                    nodes: counter.used() - used,
                    next: Vec::new(),
                },
            );
            Some(())
        });
    }
    Some(Ok(next))
}

/// `simulate_walk` for the beam, the last to walk that root: it takes a kept step out, and keeps none.
pub(crate) fn simulate_walked(
    line: &[ActionBody],
    state: &GameState,
    seat: PlayerId,
    action: &ActionBody,
    counter: &dyn NodeCounter,
    prices: &Prices,
) -> Option<SimStep> {
    let kept = counter.sim_memo().and_then(|memo| {
        memo.with_walk(|walked| {
            let step = walked.step(line, action)?;
            let fits = counter.used() + step.nodes <= counter.limit();
            Some((fits.then(|| step.state.take())??, step.nodes))
        })
    });
    match kept {
        Some((next, nodes)) => take_all(counter, nodes).then(|| Ok(Rc::unwrap_or_clone(next))),
        None => simulate(state, seat, action, counter, prices),
    }
}

fn take_all(counter: &dyn NodeCounter, nodes: usize) -> bool {
    (0..nodes).all(|_| counter.take())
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
    // An unpayable surcharge is refused (Some(Err)), not drained to the callers' `None` ("budget spent"),
    // which would stop every cheaper sibling. The reply checks first (`best_try`, R4809000); the solver's
    // first walk spots `UNPAID_SURCHARGE` (R4807000).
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
        // R3575603: a repeated expensive step is answered from the memo.
        let nonce = format!("sim:{}", counter.used());
        let memo = counter.sim_memo();
        let first = match memo.and_then(|memo| memo.find(state, seat, action, &nonce)) {
            Some(stepped) => stepped,
            None => {
                let stepped = reduce_searching(state, &Action::new(action.clone(), seat, nonce));
                // R3575603: only a step dearer than its node is kept.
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
        crate::jlards::settle_deal(&mut current, &first.events, seat);
        let mut answered: usize = 0;
        let mut worked: usize = 0;
        while let (None, Some(pending)) = (&current.result, &current.pending) {
            let other = pending.player_id;
            if other == seat {
                // A worked question is answered as `decide` would; the greedy baseline (`First`)
                // leaves the seat's prompts open.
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

/// What a crystal left unspent costs a passed line. In Jlore Jlards mana buys, and a line that leaves some unspent
/// has forgone what it could buy (`jlards::mode_worth`), so it costs nothing twice.
pub(crate) fn unspent_price(state: &GameState) -> f64 {
    if state.jlards.is_some() {
        0.0
    } else {
        AI_EVAL.unspent_mana
    }
}

/// A passed turn's value: its hand eval less the unspent crystals, plus their Float discounts (R3695000).
fn passed_score(state: &GameState, seat: PlayerId, prices: &Prices) -> f64 {
    let unspent = state.players[seat].turn_log.unspent_at_end.unwrap_or(0);
    evaluate_priced(state, seat, NextSwing::Enemy, &AI_EVAL, prices)
        - unspent_price(state) * f64::from(unspent)
        + float_credit(state, seat, unspent, &AI_EVAL)
}

/// Where a line stops: one open in the seat's main phase ends its turn (one node, if left).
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

/// `items` sorted and joined by commas, so two orders of the same moves sign alike.
fn sorted(items: impl Iterator<Item = String>) -> String {
    let mut items: Vec<String> = items.collect();
    items.sort();
    items.join(",")
}

/// Writes one piece onto a signature: a position signs dozens of cards, so none is a `String` of its own.
fn sign(signature: &mut String, piece: std::fmt::Arguments<'_>) {
    // Writing to a `String` cannot fail.
    let _ = std::fmt::Write::write_fmt(signature, piece);
}

/// What rides a card through its zones and changes its later play: its memory, keys sorted, and its
/// tuning (B3.4, R386), each only when held.
fn sign_rides(signature: &mut String, card: &CardInstance) {
    if !card.memory.is_empty() {
        let memory = sorted(card.memory.iter().map(|(key, value)| format!("{key}={value}")));
        signature.push_str(";m");
        signature.push_str(&memory);
    }
    if let Some(tuning) = &card.tuning {
        sign(signature, format_args!(";t{tuning:?}"));
    }
}

/// R4793000: a card's buffs and granted keywords off the field, which ride it onto the field (R1878003),
/// sorted, only with `AI_SEARCH.hand_grants_signed`.
fn sign_grants(signature: &mut String, card: &CardInstance) {
    if !AI_SEARCH.hand_grants_signed {
        return;
    }
    if card.buffs.attack != 0 || card.buffs.health != 0 {
        sign(
            signature,
            format_args!(";b{}/{}", card.buffs.attack, card.buffs.health),
        );
    }
    if !card.granted_keywords.is_empty() {
        let keywords = sorted(card.granted_keywords.iter().map(|keyword| format!("{keyword:?}")));
        signature.push_str(";k");
        signature.push_str(&keywords);
    }
}

/// R8786000: a card's Vanilla mark and Brittle count, each only while held; a Unit signs both itself
/// (`sign_unit`). The raw count: one a Vanilla switches off comes back with the card's text.
fn sign_marks(signature: &mut String, card: &CardInstance) {
    if card.vanilla {
        signature.push_str(";v");
    }
    if let Some(brittle) = card.brittle {
        sign(signature, format_args!(";n{}", brittle.count));
    }
}

/// What a card off the unit zones is, for `search_signature` (B5 E39; its grants, R4793000; its marks,
/// R8786000).
fn card_signature(card: &CardInstance) -> String {
    let mut signature = String::with_capacity(CARD_SIGNATURE_BYTES);
    sign_card(&mut signature, card);
    signature
}

/// Room for a plain card's signature, so that signing one takes one allocation.
const CARD_SIGNATURE_BYTES: usize = 64;

/// `card_signature`, onto one that is being written.
fn sign_card(signature: &mut String, card: &CardInstance) {
    signature.push_str(&card.id);
    signature.push('=');
    signature.push_str(&card.def_id);
    if card.radiant {
        signature.push('*');
    }
    match (card.cost_mod, card.cost_override) {
        (0, None) => signature.push_str("0/None"),
        (cost_mod, cost_override) => sign(signature, format_args!("{cost_mod}/{cost_override:?}")),
    }
    sign_rides(signature, card);
    if let Some(enchantments) = card.enchantments.as_ref().filter(|held| !held.is_empty()) {
        sign(signature, format_args!(";e{enchantments:?}"));
    }
    // R10742016: it sets the next judgement.
    if let Some(element) = card.element {
        sign(signature, format_args!(";E{}", element.as_str()));
    }
    sign_grants(signature, card);
    sign_marks(signature, card);
}

/// `cards` signed in order, joined by commas.
fn sign_cards<'a>(signature: &mut String, cards: impl IntoIterator<Item = &'a CardInstance>) {
    for (place, card) in cards.into_iter().enumerate() {
        if place > 0 {
            signature.push(',');
        }
        sign_card(signature, card);
    }
}

/// R8786000: what a Unit was given that its view does not show, each only while held and sorted: a containment
/// still running, its granted abilities and tags, the Heroic options it resolved with (in printed order), its
/// attack ramp, and the first-attack rider of its declared attack while that waits on a prompt (R113).
fn sign_given(signature: &mut String, state: &GameState, unit: &CardInstance) {
    if let Some(held) = unit.contained.filter(|_| is_contained(state, unit)) {
        sign(signature, format_args!(";u{}", held.until_turn));
    }
    if let Some(grants) = unit.grants.as_ref().filter(|grants| !grants.is_empty()) {
        let grants = sorted(grants.iter().map(|grant| format!("{grant:?}")));
        sign(signature, format_args!(";g{grants}"));
    }
    if let Some(tags) = unit.granted_tags.as_ref().filter(|tags| !tags.is_empty()) {
        let tags = sorted(tags.iter().map(|tag| format!("{tag:?}")));
        sign(signature, format_args!(";a{tags}"));
    }
    let options = unit.heroic.as_ref().and_then(|heroic| heroic.options.as_ref());
    if let Some(options) = options.filter(|options| !options.is_empty()) {
        sign(signature, format_args!(";o{}", options.join(",")));
    }
    if let Some(ramp) = unit.attack_ramp {
        sign(signature, format_args!(";r{ramp:?}"));
    }
    if let Some(rider) = &unit.attack_rider {
        sign(signature, format_args!(";d{rider:?}"));
    }
}

/// A unit's part of `search_signature`: its layered view (§10.4) and freeze thaw (R1174000).
fn sign_unit(signature: &mut String, auras: &AuraTable<'_>, unit: &CardInstance) {
    let state = auras.state();
    let view = auras.read(unit);
    signature.push_str(&unit.def_id);
    if unit.radiant {
        signature.push('*');
    }
    if unit.vanilla {
        signature.push('~');
    }
    sign(
        signature,
        format_args!(
            ":{}/{}/{}/{}:{:?}:{:?}/{:?}:{}:{:?}:{:?}",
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
        ),
    );
    sign_rides(signature, unit);
    if let Some(thaw) = unit.frozen {
        sign(signature, format_args!(":f{thaw}"));
    }
    // R9243000: what a steal stamps again.
    if let Some(turns) = unit.frozen_turns {
        sign(signature, format_args!("x{turns}"));
    }
    // R4808000: the damage chain a Blood Bonder put the unit in (R3554007).
    if let Some(chain) = unit.shared_chain {
        sign(signature, format_args!(":c{chain}"));
    }
    if let Some(chain) = unit.split_chain {
        sign(signature, format_args!(":x{chain}"));
    }
    sign_given(signature, state, unit);
}

/// A side's non-default `search_signature` parts (mana, riders R844, locks, fatigue, graveyard; R1854003,
/// R4331001, R1224, R8786000, R9019000).
fn push_side_parts(state: &GameState, player: PlayerId, parts: &mut Vec<String>) {
    let side = &state.players[player];
    let mana = &side.mana;
    if mana.max != max_mana_for(side) || mana.next_turn_mod != 0 || mana.perm_mod != 0 {
        parts.push(format!(
            "M{player}{}/{}/{}",
            mana.max, mana.next_turn_mod, mana.perm_mod
        ));
    }
    // R844: a lost refresh still to come.
    if let Some(through) = side.lost_refresh_through {
        parts.push(format!("R{player}{through}"));
    }
    // R1854003: crystals a steal moved, which every later refresh reads.
    if let Some(crystals) = side.mana_crystals {
        parts.push(format!("C{player}{crystals}"));
    }
    // R4331001: crystals a steal took past the cap.
    if let Some(crystals) = side.stolen_mana_crystals {
        parts.push(format!("S{player}{crystals}"));
    }
    // R9019000: a raised cap, which moves no maximum below the old one yet every later refresh past it.
    if let Some(raised) = side.mana_cap_bonus {
        parts.push(format!("cap{player}{raised}"));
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
    // The log's counts, not `unspentAtEnd`: the other player's log keeps its last turn's close all through
    // the seat's turn (`turn.rs`), alike in every position compared.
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
            .map(|pile| {
                let mut signature = String::new();
                sign_cards(&mut signature, pile);
                signature
            })
            .collect::<Vec<_>>()
            .join("/");
        parts.push(format!("P{player}{piles}"));
    }
    if let Some(rows) = side.tripwires.as_ref().filter(|rows| !rows.is_empty()) {
        let rows = sorted(rows.iter().map(|row| format!("{row:?}")));
        parts.push(format!("I{player}{rows}"));
    }
    if let Some(sigils) = side.lane_sigils.as_ref().filter(|sigils| !sigils.is_empty()) {
        let sigils = sorted(sigils.iter().map(|sigil| format!("{sigil:?}")));
        parts.push(format!("A{player}{sigils}"));
    }
    if let Some(bulwarks) = side.bulwarks.as_ref().filter(|bulwarks| !bulwarks.is_empty()) {
        let bulwarks = sorted(bulwarks.iter().map(|bulwark| format!("{bulwark:?}")));
        parts.push(format!("B{player}{bulwarks}"));
    }
}

/// Position signature for the beam's duplicate check and, with the units' lanes (`position_key`, R4806000),
/// the lethal solver's visited set (R1224, R3772000, R4808000).
pub fn search_signature(state: &GameState, seat: PlayerId) -> String {
    SignatureParts::of(&AuraTable::with_units(state), seat).with_order()
}

/// R4132000: `search_signature` without where its cards stand (unit parts sorted, each led by its id, and
/// backrow cards sorted), for the beam's lane variants; a lane that changes a card (an aura's stats, a
/// Cry's work) still splits.
pub fn lane_free_signature(state: &GameState, seat: PlayerId) -> String {
    SignatureParts::of(&AuraTable::with_units(state), seat).lane_free()
}

/// `lane_free_signature` as the beam compares it, with the cards made since the root (R9090000).
pub fn lane_free_since(state: &GameState, seat: PlayerId, prices: &Prices) -> String {
    SignatureParts::since(&AuraTable::with_units(state), seat, prices).lane_free()
}

/// R5344001: each zone of `player`'s two rows by lane: its card's id, `-` open, `x` closed (a GIGA's
/// covered zone, a Locked or reserved one).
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

/// R5344008: whether a Unit of `player` has Cleave, whose splash meets the Units beside its target (§6.1), a
/// Dormant one read awake, as `evaluate::slumber_worth` prices it (R2380000).
fn fields_a_cleave(auras: &AuraTable<'_>, player: PlayerId) -> bool {
    units_on_field_of(auras.state(), player).into_iter().any(|unit| {
        if unit.slumber.is_none() {
            return auras.unit_has(unit, KeywordKind::Cleave);
        }
        let mut awake = unit.clone();
        awake.slumber = None;
        auras.unit_has(&awake, KeywordKind::Cleave)
    })
}

/// A position's signature parts, built once for both signatures (#8928). A part a rule adds is said only
/// while it holds something.
pub(crate) struct SignatureParts {
    /// The parts before the sides'.
    head: Vec<String>,
    /// In `PLAYER_IDS` order.
    sides: Vec<SidePieces>,
    /// The parts after them.
    tail: Vec<String>,
}

/// One side's parts, those where its cards stand changes held apart.
struct SidePieces {
    /// Its Units, in `acting_units_of` order.
    units: Vec<String>,
    /// R5344008: facing a Cleave unit, which Units stand side by side counts (`units` lists no lane); the
    /// lane-free signature leaves that to the reply.
    beside: Option<String>,
    /// Its Dormant cards.
    dormant: Vec<String>,
    /// Its backrow by zone, `None` an empty one.
    backrow: Vec<Option<String>>,
    /// `push_side_parts`' own.
    rest: Vec<String>,
}

impl SignatureParts {
    /// The parts of `auras`' state, every Unit read through it.
    pub(crate) fn of(auras: &AuraTable<'_>, seat: PlayerId) -> Self {
        let state = auras.state();
        Self {
            head: head_parts(state, seat),
            sides: PLAYER_IDS
                .into_iter()
                .map(|player| SidePieces::of(auras, player))
                .collect(),
            tail: tail_parts(state, seat),
        }
    }

    /// `of`, plus the cards made since a decision's root in its seat's library, which `material` prices
    /// (R9090000); said only while there are any.
    pub(crate) fn since(auras: &AuraTable<'_>, seat: PlayerId, prices: &Prices) -> Self {
        let mut parts = Self::of(auras, seat);
        let created = prices
            .created_since
            .as_ref()
            .and_then(|root| root.signature(auras.state()));
        parts.tail.extend(created.map(|cards| format!("+{cards}")));
        parts
    }

    /// `search_signature`.
    pub(crate) fn with_order(&self) -> String {
        let mut parts: Vec<&str> = self.head.iter().map(String::as_str).collect();
        let backrows: Vec<String> = self
            .sides
            .iter()
            .map(|side| {
                let zones: Vec<&str> = side
                    .backrow
                    .iter()
                    .map(|zone| zone.as_deref().unwrap_or("-"))
                    .collect();
                format!("b{}", zones.join(","))
            })
            .collect();
        for (side, backrow) in self.sides.iter().zip(&backrows) {
            parts.extend(side.units.iter().chain(&side.beside).map(String::as_str));
            parts.extend(side.dormant.iter().map(String::as_str));
            parts.push(backrow);
            parts.extend(side.rest.iter().map(String::as_str));
        }
        parts.extend(self.tail.iter().map(String::as_str));
        parts.join("|")
    }

    /// `lane_free_signature` (R4132000): no lane order, and the backrow's cards alone, sorted.
    pub(crate) fn lane_free(self) -> String {
        let mut parts = self.head;
        for mut side in self.sides {
            side.units.sort();
            parts.extend(side.units);
            parts.extend(side.dormant);
            parts.push(format!("b{}", sorted(side.backrow.into_iter().flatten())));
            parts.extend(side.rest);
        }
        parts.extend(self.tail);
        parts.join("|")
    }
}

/// The parts before the sides': both heroes, the seat's mana, the opponent's hand size, the prompt and the
/// libraries' sizes.
fn head_parts(state: &GameState, seat: PlayerId) -> Vec<String> {
    let opp = opponent_of(seat);
    vec![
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
    ]
}

/// Room for a plain Unit's part, its view and its counters included.
const UNIT_SIGNATURE_BYTES: usize = 256;

impl SidePieces {
    fn of(auras: &AuraTable<'_>, player: PlayerId) -> Self {
        let state = auras.state();
        let units = acting_units_of(state, player)
            .into_iter()
            .map(|unit| {
                // R10343020: which card stands in front is state.
                let front = front_of(state, unit).map_or("", |front| front.id.as_str());
                let attacks = unit
                    .exertion
                    .attacks
                    .unwrap_or(if unit.exertion.attacked { 1 } else { 0 });
                // R1829000: a card a Stack pile uncovers keeps its id but is sick again, so its sickness is
                // signed, lest two children differing only in it merge.
                let mut signature = String::with_capacity(UNIT_SIGNATURE_BYTES);
                sign(
                    &mut signature,
                    format_args!(
                        "{}{front}:{}:{}/{}:{}{}{}:{}:",
                        unit.id,
                        unit.damage,
                        unit.buffs.attack,
                        unit.buffs.health,
                        attacks,
                        if unit.exertion.switched { 1 } else { 0 },
                        if is_sick(state, unit) { "z" } else { "" },
                        unit.position.map_or("ATK", |position| position.as_str()),
                    ),
                );
                sign_unit(&mut signature, auras, unit);
                signature
            })
            .collect();
        let beside = fields_a_cleave(auras, opponent_of(player))
            .then(|| format!("c{}", row_zones(state, player, Row::Units)));
        let mut dormant: Vec<String> = Vec::new();
        // R1839000: a Dormant card is no active unit, yet it fills its zone and counts down.
        for unit in units_on_field_of(state, player) {
            if let Some(slumber) = unit.slumber {
                dormant.push(format!("z{}:{:?}", unit.id, slumber.turns));
            }
            // R1852000: a Dormant Starship's pieces, which its definition names.
            if let Some(ship) = unit.starship.as_ref().filter(|_| unit.slumber.is_some()) {
                dormant.push(format!("s{}:{}:{}", unit.id, unit.def_id, ship.pieces.len()));
            }
        }
        let backrow = state.players[player].backrow.iter().map(|card| {
            card.as_ref().map(|card| {
                // R686: a revealed card shows its face but is not face-up (a Trap of it still fires).
                let face = if card.face_up == Some(true) {
                    "^"
                } else if card.revealed == Some(true) {
                    "~"
                } else {
                    ""
                };
                let mut signature = card_signature(card);
                sign(&mut signature, format_args!("{face}:{:?}", card.counters));
                signature
            })
        });
        let mut rest: Vec<String> = Vec::new();
        push_side_parts(state, player, &mut rest);
        Self {
            units,
            beside,
            dormant,
            backrow: backrow.collect(),
            rest,
        }
    }
}

/// The parts after the sides': the seat's hand, its debt and what the whole game holds.
fn tail_parts(state: &GameState, seat: PlayerId) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();
    let hand = &state.players[seat].hand;
    let mut held = String::with_capacity(1 + hand.len() * CARD_SIGNATURE_BYTES);
    held.push('H');
    sign_cards(&mut held, hand);
    parts.push(held);
    // R5344001, R9762001: holding a card that enters GIGA or wide (R3546000, R5865215), the seat's zones decide
    // where it fits.
    if state.players[seat]
        .hand
        .iter()
        .any(|card| entry_size(state, card, Row::Units).is_multi_zone())
    {
        parts.push(format!("g{}", side_zones(state, seat)));
    }
    // R1224: a debt, when one is owed.
    let owed = owed_mana_of(state, seat);
    if owed > 0 {
        parts.push(format!("d{owed}"));
    }
    // Delayed effects and marks, sorted, without the engine's sequence ids.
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
    // R3772000: a Mind Games' secrets (owner, choice, revealed), sorted, without their minted ids, so one
    // cast's three choices are three positions.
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
    // R1853004: while a Marketplace is open, the seat's Credits and its stock (a card bought or sold is in
    // the hand's part).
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
    // R3951100: while a Feng Shui acts, the last element judges the next play (`feng_shui_outlook`).
    if feng_shui_acts(state)
        && let Some(element) = subsystems::feng_shui::last_element(state, seat)
    {
        parts.push(format!("E{}", element.as_str()));
    }
    // R4808000: while a card that copies the last Spell (C #57 Echo) is in the seat's hand or graveyard,
    // the last Spell is its text (`subsystems::copied_text_of`).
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
    if let Some(lane) = state.slashed_lane {
        parts.push(format!("U{lane}"));
    }
    parts.extend(crate::jlards::signature(state, seat));
    parts
}

/// Every unit's lane (Dormant ones too), with an animated card's home (R4808000), in `units_on_field_of`
/// and `PLAYER_IDS` order: what `search_signature` leaves out. Read with it (by the beam and
/// `position_key`), one play in two lanes makes two positions, two orders of the same moves one.
pub fn unit_lanes(state: &GameState) -> String {
    PLAYER_IDS
        .into_iter()
        .map(|player| {
            units_on_field_of(state, player)
                .into_iter()
                .map(|unit| {
                    let lane = slot_of(state, unit).map_or(0, |slot| slot.lane);
                    // R4808000: its home, the backrow zone it goes back to.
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

/// A position of the lethal solver's and the concession check's walks (R4806000, R2660000):
/// `search_signature` and `unit_lanes`.
pub(crate) fn position_key(state: &GameState, seat: PlayerId) -> String {
    format!("{}|{}", search_signature(state, seat), unit_lanes(state))
}

#[cfg(test)]
mod tests {
    use jackioh_engine::PlayerState;
    use jackioh_engine::testkit::{json, scenario};

    use super::*;
    use crate::evaluate::tests::{permissions_scene, pinned_states};

    /// #8928: both signatures from one build are the ones built alone, and the ones whose every Unit is read
    /// afresh.
    #[test]
    fn signatures_from_one_build_are_each_alone() {
        let mut states = pinned_states();
        states.push(permissions_scene());
        // C #73 Nurse Cleaver faces two Units, one Dormant, and each backrow has an empty zone before a card.
        let mut state = scenario(json!({
            "p1": { "field": ["classic-073", "core-008"], "backrow": ["core-041", "classic-075"] },
            "p2": { "field": ["core-008", "core-004", "core-008"], "backrow": ["core-041", "core-041", "classic-075"] },
        }))
        .state()
        .clone();
        let slumbering = state.players[PlayerId::P2].units[1]
            .as_mut()
            .and_then(|pile| pile.first_mut())
            .expect("the unit");
        slumbering.slumber = Some(jackioh_engine::Slumber { turns: Some(1) });
        for player in PLAYER_IDS {
            state.players[player].backrow[0] = None;
        }
        states.push(state);
        for state in &states {
            for seat in PLAYER_IDS {
                for auras in [AuraTable::with_units(state), AuraTable::per_read(state)] {
                    let parts = SignatureParts::of(&auras, seat);
                    assert_eq!(parts.with_order(), search_signature(state, seat));
                    assert_eq!(parts.lane_free(), lane_free_signature(state, seat));
                }
            }
        }
        // The last board shows what the lane-free one leaves out: the lanes beside a Cleave, the empty zones.
        let last = states.last().expect("the board");
        let ordered = search_signature(last, PlayerId::P1);
        let free = lane_free_signature(last, PlayerId::P1);
        for (part, ordered_has, free_has) in [("|cc", 1, 0), ("|b-,", 2, 0), ("|z", 1, 1)] {
            assert_eq!(ordered.matches(part).count(), ordered_has, "{part} in {ordered}");
            assert_eq!(free.matches(part).count(), free_has, "{part} in {free}");
        }
    }

    /// What `SignatureParts` does with a field.
    enum Mark {
        Signed,
        LeftOut(&'static str),
    }
    use Mark::{LeftOut, Signed};

    const PROBED: &str =
        "unsigned: #8786's probe of 1,794 cards' plays from one board saw no choice merge on it";
    const LIBRARY: &str = "the owner's record of a library card (R311): a library signs its size, and the \
                           beam the recorded face of each card made since the root (R9090000)";
    const CLEARED: &str = "R1845000: `forget_hidden_nerfs` clears it on every card before the search";
    const DEALT: &str = "fixed as the game is dealt, so alike in every position compared";

    /// Marks every field with no rest pattern, so a new one stops this module building until it is judged.
    macro_rules! judged {
        ($of:ident => $($field:ident: $mark:expr),+ $(,)?) => {{
            let _ = |value: &$of| {
                let $of { $($field: _),+ } = value;
            };
            vec![$((stringify!($field), $mark)),+]
        }};
    }

    /// R8786000: a field signs on the field, off it or through `unit_view`, or is left out for a reason.
    /// `Signed` means wherever a play's choice can change it, a backrow card included: this list only names
    /// the fields, and `tests/ai/position_model.rs` and `signature_gaps.rs` hold it to that.
    #[test]
    fn r8786000_every_card_and_side_field_is_signed_or_left_out_for_a_reason() {
        let card = judged!(CardInstance =>
            id: Signed,
            def_id: Signed,
            owner: LeftOut(PROBED),
            controller: Signed,
            radiant: Signed,
            zone: Signed,
            position: Signed,
            summoned_turn: Signed,
            damage: Signed,
            buffs: Signed,
            granted_keywords: Signed,
            vanilla: Signed,
            cost_mod: Signed,
            cost_override: Signed,
            x: LeftOut(PROBED),
            embiggened: LeftOut(PROBED),
            embiggen_cost_override: LeftOut(PROBED),
            no_embiggen_premium: LeftOut(PROBED),
            counters: Signed,
            memory: Signed,
            exertion: Signed,
            stats_override: Signed,
            armor_override: Signed,
            return_to_hand_at_end_of_turn: LeftOut(PROBED),
            taunt_suppressed_turn: Signed,
            turn_buff: Signed,
            timed_buffs: Signed,
            face_up: Signed,
            revealed: Signed,
            last_damaged_by: LeftOut(PROBED),
            divine_shield_spent: Signed,
            marked_destroyed: LeftOut(PROBED),
            marked_exiled: LeftOut(PROBED),
            unpreventable_destroy: LeftOut(PROBED),
            reborn_spent: Signed,
            known_as: LeftOut(LIBRARY),
            tuning: Signed,
            brittle: Signed,
            durability_spent: LeftOut(PROBED),
            crit_spent: LeftOut(PROBED),
            damaged_on_turn: LeftOut(PROBED),
            attack_ramp: Signed,
            attack_rider: Signed,
            became: LeftOut(PROBED),
            temporary: LeftOut(PROBED),
            enchantments: Signed,
            berserk: LeftOut(PROBED),
            frozen: Signed,
            frozen_turns: Signed,
            slumber: Signed,
            awakened: LeftOut(PROBED),
            starship: Signed,
            times_played: LeftOut(PROBED),
            flashback_spent: LeftOut(PROBED),
            chinese: LeftOut(PROBED),
            element: Signed,
            created: LeftOut(PROBED),
            set_as: LeftOut(PROBED),
            granted_tags: Signed,
            grants: Signed,
            fixed_x: LeftOut(PROBED),
            stamped: LeftOut(PROBED),
            tracked_plays: LeftOut(PROBED),
            hidden_nerfs: LeftOut(CLEARED),
            shown_to_opponent: LeftOut(PROBED),
            evolved: LeftOut(PROBED),
            enters_evolved: LeftOut(PROBED),
            giga: LeftOut(PROBED),
            wide: LeftOut(PROBED),
            woozy: LeftOut(PROBED),
            half: LeftOut(PROBED),
            shared_chain: Signed,
            split_chain: Signed,
            started_in: LeftOut(PROBED),
            attack_this_turn: Signed,
            contained: Signed,
            heroic: Signed,
            given_luck_cancelled: LeftOut(PROBED),
            rank: LeftOut(PROBED),
            rank_shift: LeftOut(PROBED),
            two_man: Signed,
        );
        let side = judged!(PlayerState =>
            hero: Signed,
            mana: Signed,
            hand: Signed,
            library: Signed,
            graveyard: Signed,
            exile: Signed,
            resolving: LeftOut(PROBED),
            units: Signed,
            backrow: Signed,
            locks: Signed,
            mods: Signed,
            turn_log: Signed,
            draw_offer: LeftOut(PROBED),
            fatigue_count: Signed,
            turns_started: LeftOut(PROBED),
            owed_instalments: Signed,
            ai_turn: LeftOut(PROBED),
            handicap: LeftOut(DEALT),
            deck_sets: LeftOut(DEALT),
            auto_end_turn: LeftOut(PROBED),
            backrow_piles: Signed,
            carried: Signed,
            game_log: LeftOut(PROBED),
            last_played_rank: LeftOut(PROBED),
            recursion: LeftOut(PROBED),
            draws: LeftOut(PROBED),
            trades: LeftOut(PROBED),
            trades_per_turn: LeftOut(PROBED),
            death_watch_casts: LeftOut(PROBED),
            launch_watch_casts: LeftOut(PROBED),
            hand_cap: Signed,
            revealed_hand_cards: LeftOut(PROBED),
            jade: Signed,
            jade_beauty: LeftOut(PROBED),
            lost_refresh_through: Signed,
            resource_mana: LeftOut("§19: `mana.max`, which signs, holds it, and no game but Jlore Jlards has it"),
            mana_crystals: Signed,
            stolen_mana_crystals: Signed,
            mana_cap_bonus: Signed,
            tripwires: Signed,
            lane_sigils: Signed,
            bulwarks: Signed,
            last_float: LeftOut(PROBED),
            hero_damaged_on_turn: LeftOut(PROBED),
            hero_health_lent: LeftOut(PROBED),
            extra_turns: Signed,
            rift_extra_turn: LeftOut(PROBED),
            won_by_effect: LeftOut(PROBED),
            duos: LeftOut(PROBED),
            autopilot: LeftOut(PROBED),
            pareto_hint: LeftOut(PROBED),
            answer_chain: LeftOut(PROBED),
            market_credits: Signed,
            market_sets: LeftOut(PROBED),
            opened_packs: LeftOut(PROBED),
            votes: LeftOut(PROBED),
            fled: LeftOut(PROBED),
            starscape: LeftOut(PROBED),
            anomaly_misses: LeftOut(PROBED),
            evolutions: LeftOut(PROBED),
            hero_burn: LeftOut(PROBED),
            hero_toxic: LeftOut(PROBED),
            woozy: LeftOut(PROBED),
            once_a_game: LeftOut(PROBED),
            unlucky: LeftOut(PROBED),
            subdued: LeftOut(PROBED),
            launches: LeftOut(PROBED),
            hits_dealt: LeftOut(PROBED),
        );
        for (field, mark) in card.iter().chain(&side) {
            if let LeftOut(reason) = mark {
                assert!(!reason.is_empty(), "`{field}` is left out with no reason");
            }
        }
        let is_signed = |list: &[(&str, Mark)], name: &str| {
            list.iter()
                .any(|(field, mark)| *field == name && matches!(mark, Signed))
        };
        for name in [
            "contained",
            "grants",
            "granted_tags",
            "heroic",
            "attack_ramp",
            "attack_rider",
        ] {
            assert!(is_signed(&card, name), "{name}");
        }
        for name in ["tripwires", "lane_sigils", "bulwarks"] {
            assert!(is_signed(&side, name), "{name}");
        }
    }
}
