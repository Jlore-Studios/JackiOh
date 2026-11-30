//! Test seams that replace engine code from outside. Compiled under the `testkit` feature alone,
//! beside SURFACE §8's registry override and in its spirit: each is a thread-local the engine
//! consults only under that feature, and each `#[test]` is its own thread, so a seam a test sets
//! never reaches another test.
//!
//! - `register_work_handler` owns a test-made engine sequence: `work::run_work_item` and
//!   `work::can_resume` consult the table when no built-in sequence owns the hook, before a card's own
//!   continuation.
//! - `mock_brittle_tick`, `mock_animate_at_turn_start` and `mock_return_at_cleanup` stand in for the
//!   three turn stages: `turn.rs` runs the double in place of `brittle::brittle_tick`,
//!   `animated::animate_at_turn_start` and `animated::return_at_cleanup` while one is set, and the
//!   real stage otherwise.
//! - `record_target_draw` keeps each `target` pick drawn at random with no prompt open (a random
//!   cast's, R452, a Mayor's, R1200) for the fuzz monitor's I22 (#4540): the engine calls it at its
//!   draw sites under the feature, and it keeps a draw only while a record is open. The monitor's
//!   `before` opens one and its `after` takes it, so a run with no monitor (`cargo jackioh gate`, an
//!   AI search; `jackioh-tools` links the testkit) keeps nothing.
//! - The run record says what pushed each event of a step, for the fuzz monitor's I19 and I21 (#5432,
//!   R5432000; #5500, R5500000): the card whose effect list was running (every `EffectContext` spans
//!   the events pushed while it lives), or a plain game step (the state check, an attack, a turn's start
//!   or end, a turn played out inside the step), the innermost winning; and, for a killerless
//!   `destroyed`, the effect lists that marked the card. `reduce` and `begin_game` open a stream over
//!   their own event list, and a sink over any other list (a dry run's, an AI search's) records nothing.
//!   Kept, as the draws are, only while the monitor's `before` has a record open: with none, each call
//!   is one thread-local read.
//! - `record_hook_run` keeps, for the fuzz monitor's I18 (R5453000), each attack hook, `wouldDie` or
//!   `lethalHit` replacement and Tribute the engine runs, none of which an event marks. The record is
//!   opened and taken as I22's is, and a dry run (the autopilot's, the scorer's) keeps nothing.

use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;

use crate::script::{EffectContext, EngineSink};
use crate::state::{CardInstance, GameState, WorkItem};
use crate::wire::{GameEvent, PlayerId, Selection};

/// Runs one owed item of the sequence it is registered for.
pub type WorkHandler = fn(&mut EngineSink<'_>, &WorkItem);

/// A stand-in for one turn stage: handed the turn's sink and the player whose turn it is.
pub type StageDouble = dyn Fn(&mut EngineSink<'_>, PlayerId);

thread_local! {
    static WORK_HANDLERS: Cell<Vec<(String, WorkHandler)>> = const { Cell::new(Vec::new()) };
    static BRITTLE_TICK: Cell<Option<Rc<StageDouble>>> = const { Cell::new(None) };
    static ANIMATE_AT_TURN_START: Cell<Option<Rc<StageDouble>>> = const { Cell::new(None) };
    static RETURN_AT_CLEANUP: Cell<Option<Rc<StageDouble>>> = const { Cell::new(None) };
    /// `None` while no record is open.
    static TARGET_DRAWS: Cell<Option<Vec<TargetDraw>>> = const { Cell::new(None) };
    /// Whether a run record is open: read first, so a step with none costs this one read.
    static RECORDING: Cell<bool> = const { Cell::new(false) };
    /// The open run record, `None` while none is.
    static RUNS: Cell<Option<RunRecord>> = const { Cell::new(None) };
    /// `None` while no record is open.
    static HOOK_RUNS: Cell<Option<Vec<HookRun>>> = const { Cell::new(None) };
}

/// What drew a `target` pick at random, with nobody asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetDrawBy {
    /// A random cast makes its caster's picks itself (R452).
    RandomCast,
    /// While a Mayor acts every `target` pick is drawn at random (R1200).
    Mayor,
}

/// One random `target` draw, as I22 judges it (#4540).
#[derive(Clone, Debug)]
pub struct TargetDraw {
    /// The state the draw was made on.
    pub state: GameState,
    /// The card whose targeting drew, `None` for a prompt whose card is gone.
    pub source: Option<CardInstance>,
    /// The player the picks were drawn for.
    pub seat: PlayerId,
    pub by: TargetDrawBy,
    pub picks: Vec<Selection>,
}

/// What the engine ran that the forecast leaves out and no event marks (R5453000).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HookRunKind {
    /// One of the five attack hooks, named by its owed item's `OwedHook::WORK`
    /// (`combat::WHEN_ATTACKS_WORK`, `AFTER_ATTACK_WORK`, `AFTER_ATTACKED_WORK`, `ALLY_ATTACK_WORK`,
    /// `ALLY_ATTACKED_WORK`).
    AttackHook(&'static str),
    /// A `wouldDie` replacement answered (§4.5).
    WouldDie,
    /// A `lethalHit` replacement answered (R1704001).
    LethalHit,
    /// A "When …, Tribute this" condition held and its card was sacrificed (R403).
    TributeWhen,
}

/// One run the engine reported, as I18 reads it (R5453000).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HookRun {
    /// The instance whose text ran.
    pub card_id: String,
    pub kind: HookRunKind,
}

/// For this thread, `handler` runs every owed item whose `resume.hook` is `hook` and that no engine
/// sequence owns. Returns the handler it replaced.
pub fn register_work_handler(hook: &str, handler: WorkHandler) -> Option<WorkHandler> {
    WORK_HANDLERS.with(|cell| {
        let mut table = cell.take();
        let previous = match table.iter_mut().find(|(name, _)| name == hook) {
            Some(entry) => Some(std::mem::replace(&mut entry.1, handler)),
            None => {
                table.push((hook.to_string(), handler));
                None
            }
        };
        cell.set(table);
        previous
    })
}

/// This thread's handler for `hook` goes. Returns it.
pub fn unregister_work_handler(hook: &str) -> Option<WorkHandler> {
    WORK_HANDLERS.with(|cell| {
        let mut table = cell.take();
        let previous = table
            .iter()
            .position(|(name, _)| name == hook)
            .map(|at| table.remove(at).1);
        cell.set(table);
        previous
    })
}

/// The handler this thread registered for `hook`, if any (what `work.rs` consults).
pub fn work_handler(hook: &str) -> Option<WorkHandler> {
    WORK_HANDLERS.with(|cell| {
        let table = cell.take();
        let found = table
            .iter()
            .find(|(name, _)| name == hook)
            .map(|(_, handler)| *handler);
        cell.set(table);
        found
    })
}

fn set_double(slot: &'static std::thread::LocalKey<Cell<Option<Rc<StageDouble>>>>, double: Rc<StageDouble>) {
    slot.with(|cell| cell.set(Some(double)));
}

fn double_of(slot: &'static std::thread::LocalKey<Cell<Option<Rc<StageDouble>>>>) -> Option<Rc<StageDouble>> {
    slot.with(|cell| {
        let double = cell.take();
        cell.set(double.clone());
        double
    })
}

/// For this thread, `double` runs in place of the start-of-turn Brittle stage (`brittle::brittle_tick`).
pub fn mock_brittle_tick(double: impl Fn(&mut EngineSink<'_>, PlayerId) + 'static) {
    set_double(&BRITTLE_TICK, Rc::new(double));
}

/// For this thread, `double` runs in place of `animated::animate_at_turn_start`.
pub fn mock_animate_at_turn_start(double: impl Fn(&mut EngineSink<'_>, PlayerId) + 'static) {
    set_double(&ANIMATE_AT_TURN_START, Rc::new(double));
}

/// For this thread, `double` runs in place of `animated::return_at_cleanup`.
pub fn mock_return_at_cleanup(double: impl Fn(&mut EngineSink<'_>, PlayerId) + 'static) {
    set_double(&RETURN_AT_CLEANUP, Rc::new(double));
}

/// The Brittle stage's double this thread set, if any (what `turn.rs` consults).
pub fn brittle_tick_double() -> Option<Rc<StageDouble>> {
    double_of(&BRITTLE_TICK)
}

/// The start-of-turn Animated stage's double this thread set, if any.
pub fn animate_at_turn_start_double() -> Option<Rc<StageDouble>> {
    double_of(&ANIMATE_AT_TURN_START)
}

/// The cleanup return's double this thread set, if any.
pub fn return_at_cleanup_double() -> Option<Rc<StageDouble>> {
    double_of(&RETURN_AT_CLEANUP)
}

/// Opens this thread's record of random `target` draws, empty (the monitor's `before`).
pub fn start_target_draws() {
    TARGET_DRAWS.with(|cell| cell.set(Some(Vec::new())));
}

/// The draws this thread recorded since `start_target_draws`, in draw order; closes the record.
pub fn take_target_draws() -> Vec<TargetDraw> {
    TARGET_DRAWS.with(|cell| cell.take().unwrap_or_default())
}

/// Keeps one random `target` draw made on `state` while a record is open; nothing else. What the engine
/// calls where it draws (`prompts::answer_at_random`, `play_steps`, `cry_trigger`, `play_choices`,
/// `effects::plague`).
pub fn record_target_draw(
    state: &GameState,
    source: Option<&CardInstance>,
    seat: PlayerId,
    by: TargetDrawBy,
    picks: &[Selection],
) {
    if picks.is_empty() {
        return;
    }
    TARGET_DRAWS.with(|cell| {
        let Some(mut draws) = cell.take() else {
            return;
        };
        draws.push(TargetDraw {
            state: state.clone(),
            source: source.cloned(),
            seat,
            by,
            picks: picks.to_vec(),
        });
        cell.set(Some(draws));
    });
}

/// A plain game step the run record names: what pushed an event when no card's effect list was
/// running inside it (R5432000).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameStep {
    /// §4.5's state check (`state_check::state_check`, its owed `@deaths`).
    StateCheck,
    /// An attack, a forced one included, with its owed combat items (§4.2, §4.4).
    Combat,
    /// A turn's start or end and their owed stages (§2.2, R62).
    Turn,
    /// A turn played out inside the step: the autopilot's (R1183002), the AI's (R44).
    Playout,
}

/// The card whose effect list ran, as its context reads it as the list ends (R5432000): the card as
/// it stands (`EffectContext::live_self`), else the definition a continuation names (R127).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunCard {
    /// The running instance; `None` for a list that has none (a continuation whose card is gone).
    pub instance_id: Option<String>,
    /// The definition it runs; `""` for none (an engine delayed effect, `make_context(sink, None)`).
    pub def_id: String,
    pub radiant: bool,
    /// Whether the card was set face-down as its list ended (`set_as`): a Trap's run (R3806000).
    pub face_down: bool,
}

impl RunCard {
    /// The card `ctx` runs, as the engine's own immunity check reads it (`restrictions::effect_is_from_spell`).
    pub fn of(ctx: &EffectContext<'_>) -> RunCard {
        match ctx.live_self() {
            Some(card) => RunCard {
                instance_id: Some(card.id.clone()),
                def_id: card.def_id.clone(),
                radiant: card.radiant,
                face_down: card.set_as.is_some(),
            },
            None => RunCard {
                instance_id: None,
                def_id: ctx.def_id.clone().unwrap_or_default(),
                radiant: ctx.radiant,
                face_down: false,
            },
        }
    }

    /// A test's card: `instance_id` running `def_id` face-up on its base face.
    pub fn named(instance_id: &str, def_id: &str) -> RunCard {
        RunCard {
            instance_id: Some(instance_id.to_string()),
            def_id: def_id.to_string(),
            radiant: false,
            face_down: false,
        }
    }
}

/// What pushed the events of a span.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpanBy {
    Card(RunCard),
    Game(GameStep),
}

/// `events[from..to]` of a step were pushed while `by` ran; spans nest, the innermost winning.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunSpan {
    pub from: usize,
    pub to: usize,
    pub by: SpanBy,
}

impl RunSpan {
    pub fn game(range: Range<usize>, step: GameStep) -> RunSpan {
        RunSpan {
            from: range.start,
            to: range.end,
            by: SpanBy::Game(step),
        }
    }

    pub fn card(range: Range<usize>, card: RunCard) -> RunSpan {
        RunSpan {
            from: range.start,
            to: range.end,
            by: SpanBy::Card(card),
        }
    }

    fn offset(&self, by: usize) -> RunSpan {
        RunSpan {
            from: self.from + by,
            to: self.to + by,
            by: self.by.clone(),
        }
    }
}

/// An effect list marked a card destroyed (§6.3 Destroy) when the step's list stood at `at` events: the
/// state check that collects it pushes a killerless `destroyed` under its own step (R5432000).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DestroyMark {
    pub instance_id: String,
    pub at: usize,
    pub by: RunCard,
}

impl DestroyMark {
    pub fn new(instance_id: &str, at: usize, by: RunCard) -> DestroyMark {
        DestroyMark {
            instance_id: instance_id.to_string(),
            at,
            by,
        }
    }

    fn offset(&self, by: usize) -> DestroyMark {
        DestroyMark {
            at: self.at + by,
            ..self.clone()
        }
    }
}

/// One step's record: the events `reduce` (or `begin_game`) returned for the game of `seed`, with the
/// spans and marks over them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunStream {
    pub seed: String,
    pub events: Vec<GameEvent>,
    pub spans: Vec<RunSpan>,
    pub marks: Vec<DestroyMark>,
}

impl RunStream {
    pub fn new(seed: &str, events: &[GameEvent]) -> RunStream {
        RunStream {
            seed: seed.to_string(),
            events: events.to_vec(),
            spans: Vec::new(),
            marks: Vec::new(),
        }
    }

    /// `inner` ahead of the spans it holds, so each wins a tie with one of them over the same events.
    pub fn with_spans(mut self, inner: &[RunSpan]) -> RunStream {
        self.spans.splice(0..0, inner.iter().cloned());
        self
    }

    pub fn with_marks(mut self, marks: &[DestroyMark]) -> RunStream {
        self.marks.extend(marks.iter().cloned());
        self
    }

    /// A test's stand-in for the record of a fabricated list, read off its markers as the runs that mark
    /// themselves would record it: a `hookResolving` opens its card's span after it, a `trapFired` its
    /// card's, set face-down; a turn edge and the autopilot's start close the open span; a `cardPlayed`
    /// closes it until the play's `cardResolved` reopens it, and a `cardResolved` whose play the list
    /// never shows reopens nothing (R4604003).
    pub fn from_markers(seed: &str, events: &[GameEvent]) -> RunStream {
        let mut spans: Vec<RunSpan> = Vec::new();
        let mut open: Option<(usize, RunCard)> = None;
        let mut nested: Vec<(&str, Option<RunCard>)> = Vec::new();
        let mut close = |open: &mut Option<(usize, RunCard)>, to: usize| {
            if let Some((from, card)) = open.take()
                && to > from
            {
                spans.push(RunSpan::card(from..to, card));
            }
        };
        for (at, event) in events.iter().enumerate() {
            match event {
                GameEvent::HookResolving {
                    source_id, def_id, ..
                } => {
                    close(&mut open, at);
                    open = Some((at + 1, RunCard::named(source_id, def_id)));
                }
                GameEvent::TrapFired {
                    instance_id, def_id, ..
                } => {
                    close(&mut open, at);
                    let card = RunCard {
                        face_down: true,
                        ..RunCard::named(instance_id, def_id)
                    };
                    open = Some((at + 1, card));
                }
                GameEvent::TurnEnded { .. }
                | GameEvent::TurnStarted { .. }
                | GameEvent::AutopilotEngaged { .. } => {
                    close(&mut open, at);
                }
                GameEvent::CardPlayed { instance_id, .. } => {
                    let card = open.as_ref().map(|(_, card)| card.clone());
                    close(&mut open, at);
                    nested.push((instance_id.as_str(), card));
                }
                GameEvent::CardResolved { instance_id, .. } => {
                    close(&mut open, at);
                    if let Some(played) = nested.iter().rposition(|(id, _)| *id == instance_id.as_str()) {
                        open = nested[played].1.take().map(|card| (at + 1, card));
                        nested.truncate(played);
                    }
                }
                _ => {}
            }
        }
        close(&mut open, events.len());
        RunStream {
            spans,
            ..RunStream::new(seed, events)
        }
    }
}

/// A step's spans and marks laid over the list the monitor holds (`RunRecord::log_for`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RunLog {
    pub spans: Vec<RunSpan>,
    pub marks: Vec<DestroyMark>,
}

impl RunLog {
    /// The place in `spans` of the innermost span over event `at`: the latest to begin, then the first to
    /// end, then the first recorded (a span is recorded as it closes, so of two over the same events the
    /// inner comes first).
    pub fn span_at(&self, at: usize) -> Option<usize> {
        let mut best: Option<(usize, &RunSpan)> = None;
        for (index, span) in self.spans.iter().enumerate() {
            if !(span.from <= at && at < span.to) {
                continue;
            }
            let better = best.is_none_or(|(_, kept)| {
                span.from > kept.from || (span.from == kept.from && span.to < kept.to)
            });
            if better {
                best = Some((index, span));
            }
        }
        best.map(|(index, _)| index)
    }

    /// The marks on `instance_id` an effect list left by event `at`, in the order they were left.
    pub fn marks_before<'a>(
        &'a self,
        instance_id: &'a str,
        at: usize,
    ) -> impl Iterator<Item = &'a DestroyMark> + 'a {
        self.marks
            .iter()
            .filter(move |mark| mark.instance_id == instance_id && mark.at <= at)
    }
}

/// A step `reduce` or `begin_game` has under way: its own event list, by address alone (never read
/// through it), which tells its sink from a sink over any other list; what it has recorded; and the
/// record of the last step reduced inside it, for `adopt_nested_stream`.
#[derive(Clone, Debug)]
struct OpenStream {
    seed: String,
    events: *const Vec<GameEvent>,
    spans: Vec<RunSpan>,
    marks: Vec<DestroyMark>,
    child: Option<Nested>,
}

/// A step reduced inside another (`ai_policy::play_out_turn`): its event count, spans and marks.
#[derive(Clone, Debug)]
struct Nested {
    len: usize,
    spans: Vec<RunSpan>,
    marks: Vec<DestroyMark>,
}

/// This thread's run record while one is open: the streams of the steps closed so far, and the steps
/// under way, innermost last.
#[derive(Clone, Debug, Default)]
pub struct RunRecord {
    pub streams: Vec<RunStream>,
    stack: Vec<OpenStream>,
}

impl RunRecord {
    /// The record of `events`, a step's list of the game of `seed` as the monitor holds it (a Duos duel's
    /// is its share of the step, with events the Duos pass makes itself between its steps): each stream
    /// of that game, the latest first, is laid where its events stand whole in `events`, the last such
    /// place before the streams already laid, and its spans and marks are offset there. A stream found
    /// nowhere (a probe's, an earlier step's) adds nothing.
    pub fn log_for(&self, seed: &str, events: &[GameEvent]) -> RunLog {
        let mut log = RunLog::default();
        let mut end = events.len();
        for stream in self.streams.iter().rev().filter(|stream| stream.seed == seed) {
            let len = stream.events.len();
            if len == 0 || len > end {
                continue;
            }
            let Some(at) = (0..=end - len)
                .rev()
                .find(|&at| events[at..at + len] == stream.events[..])
            else {
                continue;
            };
            log.spans.extend(stream.spans.iter().map(|span| span.offset(at)));
            log.marks.extend(stream.marks.iter().map(|mark| mark.offset(at)));
            end = at;
        }
        log
    }
}

fn recording() -> bool {
    RECORDING.with(Cell::get)
}

/// `f` on the open record, `None` while none is open.
fn with_record<R>(f: impl FnOnce(&mut RunRecord) -> R) -> Option<R> {
    if !recording() {
        return None;
    }
    RUNS.with(|cell| {
        let mut record = cell.take()?;
        let out = f(&mut record);
        cell.set(Some(record));
        Some(out)
    })
}

/// `f` on the step under way whose own list `sink` writes to, `None` for a sink over any other list.
fn with_stream<R>(sink: &EngineSink<'_>, f: impl FnOnce(&mut OpenStream) -> R) -> Option<R> {
    let at: *const Vec<GameEvent> = &*sink.events;
    with_record(|record| {
        record
            .stack
            .iter_mut()
            .rev()
            .find(|open| std::ptr::eq(open.events, at))
            .map(f)
    })
    .flatten()
}

/// Opens this thread's run record, empty (the monitor's `before`).
pub fn start_run_record() {
    RUNS.with(|cell| cell.set(Some(RunRecord::default())));
    RECORDING.with(|cell| cell.set(true));
}

/// The record this thread kept since `start_run_record`, its steps still under way dropped; closes it.
pub fn take_run_record() -> Option<RunRecord> {
    RECORDING.with(|cell| cell.set(false));
    RUNS.with(Cell::take).map(|record| RunRecord {
        streams: record.streams,
        stack: Vec::new(),
    })
}

/// A step of the game of `seed` begins, over the list at `events` (`reduce`, `begin_game`), an address
/// only compared, never read through. Returns how many steps were under way, for its `close_stream`.
pub fn open_stream(seed: &str, events: *const Vec<GameEvent>) -> Option<usize> {
    with_record(|record| {
        record.stack.push(OpenStream {
            seed: seed.to_string(),
            events,
            spans: Vec::new(),
            marks: Vec::new(),
            child: None,
        });
        record.stack.len() - 1
    })
}

/// The step `open_stream` opened at `depth` ends with `events` (a step one left unclosed above it, by a
/// panic, goes with it). A refused step keeps nothing; one reduced inside another waits for that one's
/// `adopt_nested_stream`; any other is kept when it recorded anything.
pub fn close_stream(depth: Option<usize>, events: &[GameEvent], accepted: bool) {
    let Some(depth) = depth else {
        return;
    };
    with_record(|record| {
        if record.stack.len() <= depth {
            return;
        }
        record.stack.truncate(depth + 1);
        let Some(closed) = record.stack.pop() else {
            return;
        };
        if !accepted {
            return;
        }
        if let Some(outer) = record.stack.last_mut() {
            outer.child = Some(Nested {
                len: events.len(),
                spans: closed.spans,
                marks: closed.marks,
            });
        } else if !closed.spans.is_empty() || !closed.marks.is_empty() {
            record.streams.push(RunStream {
                seed: closed.seed,
                events: events.to_vec(),
                spans: closed.spans,
                marks: closed.marks,
            });
        }
    });
}

/// The step last reduced inside the one `sink` runs joins its record where its events are about to
/// be appended to the sink's (`ai_policy::play_out_turn`), all of them a turn played out.
pub fn adopt_nested_stream(sink: &EngineSink<'_>) {
    let at = sink.events.len();
    with_stream(sink, |open| {
        let Some(child) = open.child.take() else {
            return;
        };
        open.spans.extend(child.spans.iter().map(|span| span.offset(at)));
        open.marks.extend(child.marks.iter().map(|mark| mark.offset(at)));
        if child.len > 0 {
            open.spans
                .push(RunSpan::game(at..at + child.len, GameStep::Playout));
        }
    });
}

/// The sink's list was cut back to `events_at` events (a refused autopilot action, `reduce::autopilot_step`):
/// what was recorded past it goes.
pub fn truncate_run(sink: &EngineSink<'_>, events_at: usize) {
    with_stream(sink, |open| {
        open.spans.retain(|span| span.to <= events_at);
        open.marks.retain(|mark| mark.at < events_at);
        open.child = None;
    });
}

/// Where a span over `sink`'s next events would begin, `None` while no step of the record runs on it.
pub fn open_span(sink: &EngineSink<'_>) -> Option<usize> {
    if !recording() {
        return None;
    }
    with_stream(sink, |_| sink.events.len())
}

/// The effect list `ctx` runs ends: the events pushed since `from` were its card's (`EffectContext`'s drop).
pub fn close_card_span(ctx: &EffectContext<'_>, from: usize) {
    let to = ctx.sink.events.len();
    if to <= from {
        return;
    }
    with_stream(&ctx.sink, |open| {
        open.spans.push(RunSpan::card(from..to, RunCard::of(ctx)));
    });
}

/// An effect a card deals with no effect list of its own ends (R5344007: a Feng Shui's hit on a play it
/// punished, R983): the events pushed since `from` (`open_span`) were `source`'s, the card the engine's
/// own immunity check reads as their source, or no card's when it has none.
pub fn close_source_span(sink: &EngineSink<'_>, from: Option<usize>, source: Option<&CardInstance>) {
    let Some(from) = from else {
        return;
    };
    let to = sink.events.len();
    if to <= from {
        return;
    }
    let by = match source {
        Some(card) => RunCard {
            instance_id: Some(card.id.clone()),
            def_id: card.def_id.clone(),
            radiant: card.radiant,
            face_down: card.set_as.is_some(),
        },
        None => RunCard {
            instance_id: None,
            def_id: String::new(),
            radiant: false,
            face_down: false,
        },
    };
    with_stream(sink, |open| {
        open.spans.push(RunSpan::card(from..to, by));
    });
}

/// The game step that began at `from` (`open_span`) ends: the events pushed since were `step`'s.
pub fn close_game_span(sink: &EngineSink<'_>, from: Option<usize>, step: GameStep) {
    let Some(from) = from else {
        return;
    };
    let to = sink.events.len();
    if to <= from {
        return;
    }
    with_stream(sink, |open| {
        open.spans.push(RunSpan::game(from..to, step));
    });
}

/// `ctx`'s effect list marked `instance_id` destroyed (§6.3 Destroy, `effects::destroy`).
pub fn record_destroy_mark(ctx: &EffectContext<'_>, instance_id: &str) {
    if !recording() {
        return;
    }
    let at = ctx.sink.events.len();
    with_stream(&ctx.sink, |open| {
        open.marks
            .push(DestroyMark::new(instance_id, at, RunCard::of(ctx)));
    });
}

/// The state check dropped `instance_id`'s mark unspent (R46's Indestructible): no later death of it
/// is the mark's.
pub fn forget_destroy_mark(sink: &EngineSink<'_>, instance_id: &str) {
    if !recording() {
        return;
    }
    with_stream(sink, |open| {
        open.marks.retain(|mark| mark.instance_id != instance_id);
    });
}

/// A test's stream, as if a step had recorded it (`RunStream::from_markers`); nothing while no record
/// is open.
pub fn push_stream(stream: RunStream) {
    with_record(|record| record.streams.push(stream));
}

/// Opens this thread's record of hook runs, empty (the monitor's `before`, after its forecast).
pub fn start_hook_runs() {
    HOOK_RUNS.with(|cell| cell.set(Some(Vec::new())));
}

/// The runs this thread recorded since `start_hook_runs`, in run order; closes the record.
pub fn take_hook_runs() -> Vec<HookRun> {
    HOOK_RUNS.with(|cell| cell.take().unwrap_or_default())
}

/// Keeps one run of `card_id`'s text of `kind` while a record is open and `sink` runs no dry line;
/// nothing else. What the engine calls where it runs one (`combat::run_engine_hook`,
/// `replacements::lethal_hit_window`, `replacements::would_die_window`, `state_check::state_check`).
pub fn record_hook_run(sink: &EngineSink<'_>, card_id: &str, kind: HookRunKind) {
    if sink.dry_running {
        return;
    }
    HOOK_RUNS.with(|cell| {
        let Some(mut runs) = cell.take() else {
            return;
        };
        runs.push(HookRun {
            card_id: card_id.to_string(),
            kind,
        });
        cell.set(Some(runs));
    });
}

/// Every seam back to the engine's own code for this thread: no test work handler, no stage double, no
/// record of target draws, of hook runs or of runs.
pub fn clear_seams() {
    WORK_HANDLERS.with(|cell| cell.set(Vec::new()));
    BRITTLE_TICK.with(|cell| cell.set(None));
    ANIMATE_AT_TURN_START.with(|cell| cell.set(None));
    RETURN_AT_CLEANUP.with(|cell| cell.set(None));
    TARGET_DRAWS.with(|cell| cell.set(None));
    RECORDING.with(|cell| cell.set(false));
    RUNS.with(|cell| cell.set(None));
    HOOK_RUNS.with(|cell| cell.set(None));
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::rng::Rng;
    use crate::state::{GameState, Resume};
    use crate::testkit::scenario::{Scenario, catalog_override, register_catalog, scenario};
    use crate::wire::{CardDefs, GameEvent};
    use crate::work::{can_resume, drain_work, engine_resume, push_work};

    const HOOK: &str = "__seam";

    /// The real catalog through the thread-local override (this crate cannot link `jackioh_cards`),
    /// a unit on each side, so `reduce` never auto-ends a turn under the test (§2.5), and a library
    /// on each, so a turn's draw takes no fatigue hit (§2.4).
    fn board() -> Scenario {
        if catalog_override().is_none() {
            let defs: CardDefs = serde_json::from_str(include_str!("../../../cards/catalog.json"))
                .expect("crates/cards/catalog.json parses as CardDefs");
            register_catalog(defs);
        }
        scenario(json!({
            "p1": { "field": [{ "def": "core-056", "lane": 5 }], "library": ["core-056", "core-056"] },
            "p2": { "field": [{ "def": "core-056", "lane": 5 }], "library": ["core-056", "core-056"] },
        }))
    }

    fn seam_resume() -> Resume {
        engine_resume(HOOK, "seam", Default::default())
    }

    /// A test sequence's step: one point off its owner's hero, so the run shows on the board.
    fn hit_owner(sink: &mut EngineSink<'_>, item: &WorkItem) {
        sink.state.players[item.owner].hero.health -= 1;
    }

    /// Owe one item under `HOOK` to p2, then drain the queue.
    fn owe_and_drain(state: &mut GameState) {
        let seed = state.seed.clone();
        let mut events: Vec<GameEvent> = Vec::new();
        let mut rng = Rng::new(&seed, 0);
        let mut sink = EngineSink::new(state, &mut events, &mut rng);
        push_work(&mut sink, seam_resume(), Some(PlayerId::P2));
        drain_work(&mut sink);
    }

    #[test]
    fn owed_work_under_a_registered_hook_is_resumable_and_runs_its_handler() {
        let mut state = board().state().clone();
        assert!(!can_resume(&state, &seam_resume()));
        register_work_handler(HOOK, hit_owner);
        assert!(can_resume(&state, &seam_resume()));
        let before = state.players[PlayerId::P2].hero.health;
        owe_and_drain(&mut state);
        assert!(state.work.is_empty());
        assert_eq!(state.players[PlayerId::P2].hero.health, before - 1);
    }

    #[test]
    #[should_panic(expected = "no handler for owed work")]
    fn owed_work_under_an_unregistered_hook_still_raises() {
        let mut state = board().state().clone();
        owe_and_drain(&mut state);
    }

    #[test]
    fn the_turn_runs_each_stage_double_in_place_of_its_stage_and_clear_seams_restores_them() {
        let mut s = board();
        mock_brittle_tick(|sink: &mut EngineSink<'_>, player: PlayerId| {
            sink.state.players[player].hero.health -= 1;
        });
        mock_animate_at_turn_start(|sink: &mut EngineSink<'_>, player: PlayerId| {
            sink.state.players[player].hero.health -= 2;
        });
        mock_return_at_cleanup(|sink: &mut EngineSink<'_>, player: PlayerId| {
            sink.state.players[player].hero.health -= 4;
        });
        let p1 = s.state().players[PlayerId::P1].hero.health;
        let p2 = s.state().players[PlayerId::P2].hero.health;
        // p1's cleanup runs the return double; p2's start runs the Brittle and the Animated doubles.
        s.end_turn();
        assert_eq!(s.state().players[PlayerId::P1].hero.health, p1 - 4);
        assert_eq!(s.state().players[PlayerId::P2].hero.health, p2 - 3);

        clear_seams();
        assert!(brittle_tick_double().is_none());
        assert!(animate_at_turn_start_double().is_none());
        assert!(return_at_cleanup_double().is_none());
        s.end_turn();
        assert_eq!(s.state().players[PlayerId::P1].hero.health, p1 - 4);
        assert_eq!(s.state().players[PlayerId::P2].hero.health, p2 - 3);
    }

    /// One step over its own list, as `reduce` runs one: p1's Unit's effect list destroys p2's Unit and
    /// the state check inside it collects the mark. Returns the step's events.
    fn destroy_step(state: &mut GameState, mine: &CardInstance, target: &str) -> Vec<GameEvent> {
        let seed = state.seed.clone();
        let mut events: Vec<GameEvent> = Vec::new();
        let stream = open_stream(&seed, &events);
        let mut rng = Rng::new(&seed, 0);
        {
            let mut sink = EngineSink::new(state, &mut events, &mut rng);
            let mut ctx = EffectContext::new(sink.reborrow(), PlayerId::P1);
            ctx.self_ = Some(mine.clone());
            let destroy = crate::effects::destroy(crate::effects::DestroyArgs {
                target: crate::effects::TargetSpec::Instance {
                    instance_id: target.to_string(),
                },
            });
            (destroy.apply)(&mut ctx);
            crate::state_check::state_check(&mut ctx.sink);
        }
        close_stream(stream, &events, true);
        events
    }

    #[test]
    fn r5432000_the_run_record_keeps_each_event_s_source_only_while_a_record_is_open() {
        let start = board().state().clone();
        let mine = crate::zones::active_units_of(&start, PlayerId::P1)[0].clone();
        let target = crate::zones::active_units_of(&start, PlayerId::P2)[0].id.clone();
        // With no record open, nothing is kept.
        let mut state = start.clone();
        let events = destroy_step(&mut state, &mine, &target);
        assert!(!events.is_empty());
        assert!(take_run_record().is_none());
        // With one open, the step's stream is its events with the source of each.
        let mut state = start.clone();
        start_run_record();
        let events = destroy_step(&mut state, &mine, &target);
        let record = take_run_record().expect("the record was open");
        assert_eq!(record.streams.len(), 1);
        assert_eq!(record.streams[0].events, events);
        let log = record.log_for(&start.seed, &events);
        let died = events
            .iter()
            .position(
                |event| matches!(event, GameEvent::Destroyed { instance_id, .. } if *instance_id == target),
            )
            .expect("the state check collected the mark");
        let card = RunCard {
            instance_id: Some(mine.id.clone()),
            def_id: mine.def_id.clone(),
            radiant: false,
            face_down: false,
        };
        // Every event lies in the Unit's list; the `destroyed` in the state check's inside it.
        assert!(
            log.spans.contains(&RunSpan::card(0..events.len(), card.clone())),
            "{:?}",
            log.spans
        );
        let innermost = log.span_at(died).map(|at| &log.spans[at].by);
        assert_eq!(innermost, Some(&SpanBy::Game(GameStep::StateCheck)));
        let marks: Vec<&DestroyMark> = log.marks_before(&target, died).collect();
        assert_eq!(marks, vec![&DestroyMark::new(&target, 0, card)]);
        // Taken, the record is closed: the next step keeps nothing.
        let mut state = start.clone();
        destroy_step(&mut state, &mine, &target);
        assert!(take_run_record().is_none());
    }

    #[test]
    fn r5432000_each_stream_is_laid_where_its_events_stand_whole_in_the_list_the_monitor_holds() {
        let start = board().state().clone();
        let event = |turn: i32| GameEvent::TurnStarted {
            player: PlayerId::P1,
            turn,
            extra: None,
        };
        let by = |at: usize| RunSpan::game(at..at + 1, GameStep::Turn);
        start_run_record();
        // A probe's stream, another game's and the step's two, which a Duos pass parts with an event of
        // its own.
        push_stream(RunStream::new(&start.seed, &[event(9)]).with_spans(&[by(0)]));
        push_stream(RunStream::new("another game", &[event(1)]).with_spans(&[by(0)]));
        push_stream(RunStream::new(&start.seed, &[event(1), event(2)]).with_spans(&[by(1)]));
        push_stream(RunStream::new(&start.seed, &[event(4)]).with_spans(&[by(0)]));
        let record = take_run_record().expect("the record was open");
        let list = [event(1), event(2), event(3), event(4)];
        let log = record.log_for(&start.seed, &list);
        assert_eq!(log.spans, vec![by(3), by(1)]);
        assert_eq!(log.span_at(0), None);
        assert_eq!(log.span_at(2), None);
    }

    fn run(card_id: &str, kind: HookRunKind) -> HookRun {
        HookRun {
            card_id: card_id.to_string(),
            kind,
        }
    }

    /// R5453000: a run counts only while a record is open, comes back in run order, and the take, like
    /// `clear_seams`, closes the record.
    #[test]
    fn r5453000_hook_runs_are_kept_in_order_only_while_a_record_is_open() {
        let mut state = board().state().clone();
        let seed = state.seed.clone();
        let mut events: Vec<GameEvent> = Vec::new();
        let mut rng = Rng::new(&seed, 0);
        let sink = EngineSink::new(&mut state, &mut events, &mut rng);
        let attack = HookRunKind::AttackHook(crate::combat::WHEN_ATTACKS_WORK);

        record_hook_run(&sink, "a", attack);
        start_hook_runs();
        record_hook_run(&sink, "b", attack);
        record_hook_run(&sink, "c", HookRunKind::TributeWhen);
        assert_eq!(
            take_hook_runs(),
            vec![run("b", attack), run("c", HookRunKind::TributeWhen)]
        );
        assert!(take_hook_runs().is_empty());

        start_hook_runs();
        record_hook_run(&sink, "d", HookRunKind::WouldDie);
        clear_seams();
        record_hook_run(&sink, "e", HookRunKind::LethalHit);
        assert!(take_hook_runs().is_empty());
    }

    /// R5453000: an autopilot's or a scorer's trial line is no run of the step.
    #[test]
    fn r5453000_a_dry_run_records_no_hook_run() {
        let mut state = board().state().clone();
        let seed = state.seed.clone();
        let mut events: Vec<GameEvent> = Vec::new();
        let mut rng = Rng::new(&seed, 0);
        let mut sink = EngineSink::new(&mut state, &mut events, &mut rng);
        sink.dry_running = true;
        start_hook_runs();
        record_hook_run(&sink, "a", HookRunKind::WouldDie);
        assert!(take_hook_runs().is_empty());
    }
}
