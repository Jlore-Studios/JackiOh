//! Test seams under the `testkit` feature alone, in the spirit of SURFACE §8's registry override:
//! thread-locals the engine reads only under that feature (each `#[test]` is its own thread, so none leaks).
//! `holding_off_turn` keeps an off-turn prompt open (R5710000).
//! `register_work_handler` adds a test-made sequence `work.rs` consults, before a card's own continuation,
//! when no built-in one owns the hook; the `mock_` functions double `turn.rs`'s three stages.
//!
//! For the fuzz monitor: `record_target_draw` keeps random `target` picks made with no prompt open (R452,
//! R1200), for I22; the run record, what pushed each event (a card's effect list or a game step, innermost
//! winning) and which lists marked a killerless `destroyed`'s card, for I19 and I21 (R5432000, R5500000), and
//! each declaration's allowance, for I2 (R5646000), each Unit let attack again by name (R9689002), for
//! I2 and I12, and each `cardPlayed`'s facts, for I32;
//! `record_hook_run`, the attack hooks, `wouldDie` and `lethalHit` replacements and Tributes run, which no
//! event marks, for I18 (R5453000). A record keeps anything only while the monitor's `before` has it open,
//! so with no monitor (`cargo jackioh gate`, an AI search: `jackioh-tools` links the testkit) a call is one
//! thread-local read. A dry run, or a sink over a list not its step's own, records no run.

use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;

use crate::script::{EffectContext, EngineSink};
use crate::state::{CardInstance, GameState, WorkItem, find_instance};
use crate::wire::{GameEvent, KeywordKind, PlayerId, Selection};

/// Runs one owed item.
pub type WorkHandler = fn(&mut EngineSink<'_>, &WorkItem);

/// A stand-in for one turn stage.
pub type StageDouble = dyn Fn(&mut EngineSink<'_>, PlayerId);

thread_local! {
    static WORK_HANDLERS: Cell<Vec<(String, WorkHandler)>> = const { Cell::new(Vec::new()) };
    static BRITTLE_TICK: Cell<Option<Rc<StageDouble>>> = const { Cell::new(None) };
    static ANIMATE_AT_TURN_START: Cell<Option<Rc<StageDouble>>> = const { Cell::new(None) };
    static RETURN_AT_CLEANUP: Cell<Option<Rc<StageDouble>>> = const { Cell::new(None) };
    static TARGET_DRAWS: Cell<Option<Vec<TargetDraw>>> = const { Cell::new(None) };
    /// Read first: a step with none open costs one read.
    static RECORDING: Cell<bool> = const { Cell::new(false) };
    static RUNS: Cell<Option<RunRecord>> = const { Cell::new(None) };
    static HOOK_RUNS: Cell<Option<Vec<HookRun>>> = const { Cell::new(None) };
    static OFF_TURN_HELD: Cell<bool> = const { Cell::new(false) };
    static VIEW_PROBE: Cell<Option<ViewProbe>> = const { Cell::new(None) };
}

/// Called as each `view_for` starts.
pub type ViewProbe = fn(&GameState, PlayerId);

/// Holds this thread's view probe until dropped (a panic included).
#[must_use = "the probe is put back when the hold is dropped"]
pub struct ViewProbeHold(Option<ViewProbe>);

impl Drop for ViewProbeHold {
    fn drop(&mut self) {
        VIEW_PROBE.set(self.0);
    }
}

/// Runs `probe` on this thread's views until the hold drops: a test counts them or makes one throw.
pub fn hold_view_probe(probe: ViewProbe) -> ViewProbeHold {
    ViewProbeHold(VIEW_PROBE.replace(Some(probe)))
}

pub(crate) fn probe_view(state: &GameState, viewer: PlayerId) {
    if let Some(probe) = VIEW_PROBE.get() {
        probe(state, viewer);
    }
}

/// R5710000: runs `run` with the off-turn answer held back. Play never sets it.
pub fn holding_off_turn<T>(run: impl FnOnce() -> T) -> T {
    let was = OFF_TURN_HELD.replace(true);
    let out = run();
    OFF_TURN_HELD.set(was);
    out
}

/// Whether `holding_off_turn` runs.
pub fn off_turn_held() -> bool {
    OFF_TURN_HELD.get()
}

/// What drew a random `target` pick with nobody asked: a random cast (R452) or a Mayor (R1200).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetDrawBy {
    RandomCast,
    Mayor,
}

/// One random `target` draw, for I22.
#[derive(Clone, Debug)]
pub struct TargetDraw {
    /// The state drawn on.
    pub state: GameState,
    /// The targeting card; `None` once gone.
    pub source: Option<CardInstance>,
    /// The player drawn for.
    pub seat: PlayerId,
    pub by: TargetDrawBy,
    pub picks: Vec<Selection>,
}

/// What the engine ran that the forecast leaves out and no event marks (R5453000): an attack hook, a
/// `wouldDie` (§4.5) or `lethalHit` (R1704001) replacement, a "When …, Tribute this" (R403).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HookRunKind {
    /// By its `OwedHook::WORK` (`combat::WHEN_ATTACKS_WORK`, …).
    AttackHook(&'static str),
    WouldDie,
    LethalHit,
    TributeWhen,
}

/// One run, for I18 (R5453000).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HookRun {
    /// The instance whose text ran.
    pub card_id: String,
    pub kind: HookRunKind,
}

/// On this thread, `handler` runs owed `hook` items no engine sequence owns; returns the old one.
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

/// Drops this thread's handler for `hook`, returning it.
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

/// This thread's handler for `hook`.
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

/// Replaces `brittle::brittle_tick` on this thread.
pub fn mock_brittle_tick(double: impl Fn(&mut EngineSink<'_>, PlayerId) + 'static) {
    set_double(&BRITTLE_TICK, Rc::new(double));
}

/// Replaces `animated::animate_at_turn_start` on this thread.
pub fn mock_animate_at_turn_start(double: impl Fn(&mut EngineSink<'_>, PlayerId) + 'static) {
    set_double(&ANIMATE_AT_TURN_START, Rc::new(double));
}

/// Replaces `animated::return_at_cleanup` on this thread.
pub fn mock_return_at_cleanup(double: impl Fn(&mut EngineSink<'_>, PlayerId) + 'static) {
    set_double(&RETURN_AT_CLEANUP, Rc::new(double));
}

/// This thread's Brittle double.
pub fn brittle_tick_double() -> Option<Rc<StageDouble>> {
    double_of(&BRITTLE_TICK)
}

/// This thread's Animated double.
pub fn animate_at_turn_start_double() -> Option<Rc<StageDouble>> {
    double_of(&ANIMATE_AT_TURN_START)
}

/// This thread's cleanup double.
pub fn return_at_cleanup_double() -> Option<Rc<StageDouble>> {
    double_of(&RETURN_AT_CLEANUP)
}

/// Opens this thread's record of random `target` draws.
pub fn start_target_draws() {
    TARGET_DRAWS.with(|cell| cell.set(Some(Vec::new())));
}

/// Closes the record, returning its draws in order.
pub fn take_target_draws() -> Vec<TargetDraw> {
    TARGET_DRAWS.with(|cell| cell.take().unwrap_or_default())
}

/// Keeps one random `target` draw on `state` while a record is open.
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

/// What pushed an event when no card's list ran inside it (R5432000).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameStep {
    /// §4.5's state check and its owed `@deaths`.
    StateCheck,
    /// An attack, forced ones included, and its owed items (§4.2, §4.4).
    Combat,
    /// A turn's start or end and its owed stages (§2.2, R62).
    Turn,
    /// A turn played out inside the step (the autopilot's, R1183002; the AI's, R44).
    Playout,
    /// A Black Hole swallowing Dormant piles exiles a zone (R7905000).
    BlackHole,
}

/// The card whose list ran, at its end (R5432000): `EffectContext::live_self`, else a continuation's
/// definition (R127).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunCard {
    /// The running instance; `None` for a gone continuation's.
    pub instance_id: Option<String>,
    /// The definition run; `""` for an engine delayed effect (`make_context(sink, None)`).
    pub def_id: String,
    pub radiant: bool,
    /// Set face-down as its list ended (`set_as`): a Trap's run (R3806000).
    pub face_down: bool,
    /// R399, R546 (#7345): a copier's copy as it ran, `Some(None)` for none; `None` for other cards.
    pub copied: Option<Option<String>>,
}

fn copy_as_run(state: &crate::state::GameState, card: &crate::state::CardInstance) -> Option<Option<String>> {
    crate::subsystems::copied_text::copies_text(card)
        .then(|| crate::subsystems::copied_text::copied_text_of(state, card).map(|copy| copy.def_id))
}

impl RunCard {
    /// The card `ctx` runs, as `restrictions::effect_is_from_spell` reads it.
    pub fn of(ctx: &EffectContext<'_>) -> RunCard {
        match ctx.live_self() {
            Some(card) => RunCard {
                instance_id: Some(card.id.clone()),
                def_id: card.def_id.clone(),
                radiant: card.radiant,
                face_down: card.set_as.is_some(),
                copied: copy_as_run(&*ctx.sink.state, card),
            },
            None => RunCard {
                instance_id: None,
                def_id: ctx.def_id.clone().unwrap_or_default(),
                radiant: ctx.radiant,
                face_down: false,
                copied: None,
            },
        }
    }

    /// A test's card: `instance_id` running `def_id` face-up, base face.
    pub fn named(instance_id: &str, def_id: &str) -> RunCard {
        RunCard {
            instance_id: Some(instance_id.to_string()),
            def_id: def_id.to_string(),
            radiant: false,
            face_down: false,
            copied: None,
        }
    }
}

/// What pushed the events of a span.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpanBy {
    Card(RunCard),
    Game(GameStep),
}

/// Events pushed while `by` ran; spans nest, the innermost winning.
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

/// An effect list's Destroy mark (§6.3) on a card at event `at`, for the killerless `destroyed` its state
/// check pushes (R5432000).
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

/// The `damage` at event `at` left `instance_id` doomed (lethal, Poisonous, Fragile): what its `destroyed`
/// answers, where a hit it survived is only what a later mark's list may answer (R8517000, R8519005).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DoomingHit {
    pub instance_id: String,
    pub at: usize,
}

impl DoomingHit {
    pub fn new(instance_id: &str, at: usize) -> DoomingHit {
        DoomingHit {
            instance_id: instance_id.to_string(),
            at,
        }
    }

    fn offset(&self, by: usize) -> DoomingHit {
        DoomingHit {
            at: self.at + by,
            ..self.clone()
        }
    }
}

/// The attacks a turn (`combat::attacks_per_turn`) `declarer` held as `combat::declare_attack` judged its
/// declaration legal, where the declaration's events begin at event `at`, for I2 (R5646000), and its Deft
/// (I12, R49, #7377) and Frenzy (R9131026) then.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AttackAllowance {
    pub declarer_id: String,
    pub at: usize,
    pub allowed: i32,
    pub deft: bool,
    pub frenzy: bool,
}

impl AttackAllowance {
    pub fn new(declarer_id: &str, at: usize, allowed: i32) -> AttackAllowance {
        AttackAllowance {
            declarer_id: declarer_id.to_string(),
            at,
            allowed,
            deft: false,
            frenzy: false,
        }
    }

    pub fn with_deft(self, deft: bool) -> AttackAllowance {
        AttackAllowance { deft, ..self }
    }

    pub fn with_frenzy(self, frenzy: bool) -> AttackAllowance {
        AttackAllowance { frenzy, ..self }
    }

    fn offset(&self, by: usize) -> AttackAllowance {
        AttackAllowance {
            at: self.at + by,
            ..self.clone()
        }
    }
}

/// R9689002, R9659000: a Unit an effect that names it (PB #26 War Drum's) let attack again at event `at`, which
/// no event says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refresh {
    pub instance_id: String,
    pub at: usize,
}

impl Refresh {
    pub fn new(instance_id: &str, at: usize) -> Refresh {
        Refresh {
            instance_id: instance_id.to_string(),
            at,
        }
    }

    fn offset(&self, by: usize) -> Refresh {
        Refresh::new(&self.instance_id, self.at + by)
    }
}

/// What a `cardPlayed` at event `at` does not say (I32, R5865401): whether it was a cast (R70), set as a
/// Trap (R1040) and Radiant.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayFacts {
    pub at: usize,
    pub cast: bool,
    pub set_as: bool,
    pub radiant: bool,
}

impl PlayFacts {
    fn offset(&self, by: usize) -> PlayFacts {
        PlayFacts {
            at: self.at + by,
            ..self.clone()
        }
    }
}

/// One step's record: the events `reduce` or `begin_game` returned for game `seed`, with spans, marks,
/// dooming hits, allowances, refreshes and plays.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunStream {
    pub seed: String,
    pub events: Vec<GameEvent>,
    pub spans: Vec<RunSpan>,
    pub marks: Vec<DestroyMark>,
    pub hits: Vec<DoomingHit>,
    pub allowances: Vec<AttackAllowance>,
    pub refreshes: Vec<Refresh>,
    pub plays: Vec<PlayFacts>,
}

impl RunStream {
    pub fn new(seed: &str, events: &[GameEvent]) -> RunStream {
        RunStream {
            seed: seed.to_string(),
            events: events.to_vec(),
            spans: Vec::new(),
            marks: Vec::new(),
            hits: Vec::new(),
            allowances: Vec::new(),
            refreshes: Vec::new(),
            plays: Vec::new(),
        }
    }

    /// `inner` ahead of its spans, so each wins a tie over the same events.
    pub fn with_spans(mut self, inner: &[RunSpan]) -> RunStream {
        self.spans.splice(0..0, inner.iter().cloned());
        self
    }

    pub fn with_marks(mut self, marks: &[DestroyMark]) -> RunStream {
        self.marks.extend(marks.iter().cloned());
        self
    }

    pub fn with_allowances(mut self, allowances: &[AttackAllowance]) -> RunStream {
        self.allowances.extend(allowances.iter().cloned());
        self
    }

    pub fn with_plays(mut self, plays: &[PlayFacts]) -> RunStream {
        self.plays.extend(plays.iter().cloned());
        self
    }

    /// A test's record of a fabricated list, read off its markers: a `hookResolving` opens its card's span, a
    /// `trapFired` its card's, marked face-down; a turn edge or the autopilot's start closes it, and a
    /// `cardPlayed` closes it until its `cardResolved` reopens it (if the play shows, R4604003).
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

/// A step's spans, marks, allowances and refreshes over the monitor's list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RunLog {
    pub spans: Vec<RunSpan>,
    pub marks: Vec<DestroyMark>,
    pub hits: Vec<DoomingHit>,
    pub allowances: Vec<AttackAllowance>,
    pub refreshes: Vec<Refresh>,
    pub plays: Vec<PlayFacts>,
}

impl RunLog {
    /// The innermost span over event `at`, by place in `spans`: latest begun, then first ended, then first
    /// recorded (spans are recorded as they close, inner first).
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

    /// The marks on `instance_id` left by event `at`, in order.
    pub fn marks_before<'a>(
        &'a self,
        instance_id: &'a str,
        at: usize,
    ) -> impl Iterator<Item = &'a DestroyMark> + 'a {
        self.marks
            .iter()
            .filter(move |mark| mark.instance_id == instance_id && mark.at <= at)
    }

    /// Whether the `damage` at event `at` doomed `instance_id`.
    pub fn hit_doomed(&self, instance_id: &str, at: usize) -> bool {
        self.hits
            .iter()
            .any(|hit| hit.at == at && hit.instance_id == instance_id)
    }

    /// R5646000: the allowance `declarer`'s declaration at event `at` was judged with: its latest recorded at
    /// or before `at`.
    pub fn allowance_for(&self, declarer: &str, at: usize) -> Option<i32> {
        self.declaration_of(declarer, at)
            .map(|declaration| declaration.allowed)
    }

    fn declaration_of(&self, declarer: &str, at: usize) -> Option<&AttackAllowance> {
        self.allowances
            .iter()
            .filter(|allowance| allowance.declarer_id == declarer && allowance.at <= at)
            .max_by_key(|allowance| allowance.at)
    }

    /// R49: `declarer`'s Deft as its declaration at event `at` was judged, as `allowance_for` reads.
    pub fn deft_for(&self, declarer: &str, at: usize) -> Option<bool> {
        self.declaration_of(declarer, at)
            .map(|declaration| declaration.deft)
    }

    /// R9131026: and its Frenzy.
    pub fn frenzy_for(&self, declarer: &str, at: usize) -> Option<bool> {
        self.declaration_of(declarer, at)
            .map(|declaration| declaration.frenzy)
    }
}

/// A step under way; `events` (never read through) tells its sink from others.
#[derive(Clone, Debug)]
struct OpenStream {
    seed: String,
    events: *const Vec<GameEvent>,
    spans: Vec<RunSpan>,
    marks: Vec<DestroyMark>,
    hits: Vec<DoomingHit>,
    allowances: Vec<AttackAllowance>,
    refreshes: Vec<Refresh>,
    plays: Vec<PlayFacts>,
    child: Option<Nested>,
}

/// A step reduced inside another (`ai_policy::play_out_turn`).
#[derive(Clone, Debug)]
struct Nested {
    len: usize,
    spans: Vec<RunSpan>,
    marks: Vec<DestroyMark>,
    hits: Vec<DoomingHit>,
    allowances: Vec<AttackAllowance>,
    refreshes: Vec<Refresh>,
    plays: Vec<PlayFacts>,
}

/// This thread's open run record: kept streams and steps under way, innermost last.
#[derive(Clone, Debug, Default)]
pub struct RunRecord {
    pub streams: Vec<RunStream>,
    stack: Vec<OpenStream>,
}

impl RunRecord {
    /// The record of `events`, game `seed`'s step list as the monitor holds it (a Duos duel's share, the
    /// pass's own events between): each of the game's streams, latest first, is laid at the last place before
    /// those laid where its events stand whole, spans, marks and allowances offset there; a stream found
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
            log.hits.extend(stream.hits.iter().map(|hit| hit.offset(at)));
            log.allowances
                .extend(stream.allowances.iter().map(|allowance| allowance.offset(at)));
            log.refreshes
                .extend(stream.refreshes.iter().map(|refresh| refresh.offset(at)));
            log.plays.extend(stream.plays.iter().map(|play| play.offset(at)));
            end = at;
        }
        log
    }
}

fn recording() -> bool {
    RECORDING.with(Cell::get)
}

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

/// `f` on the step under way whose own list `sink` writes, `None` for any other list.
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

/// Opens this thread's run record.
pub fn start_run_record() {
    RUNS.with(|cell| cell.set(Some(RunRecord::default())));
    RECORDING.with(|cell| cell.set(true));
}

/// Closes the record, dropping steps under way.
pub fn take_run_record() -> Option<RunRecord> {
    RECORDING.with(|cell| cell.set(false));
    RUNS.with(Cell::take).map(|record| RunRecord {
        streams: record.streams,
        stack: Vec::new(),
    })
}

/// Opens a step of game `seed` over the list at `events` (never read through); returns its depth for
/// `close_stream`.
pub fn open_stream(seed: &str, events: *const Vec<GameEvent>) -> Option<usize> {
    with_record(|record| {
        record.stack.push(OpenStream {
            seed: seed.to_string(),
            events,
            spans: Vec::new(),
            marks: Vec::new(),
            hits: Vec::new(),
            allowances: Vec::new(),
            refreshes: Vec::new(),
            plays: Vec::new(),
            child: None,
        });
        record.stack.len() - 1
    })
}

/// Ends the step `open_stream` opened at `depth`, with any a panic left open above it: a refused one keeps
/// nothing, a nested one waits for `adopt_nested_stream`, any other is kept if it recorded anything.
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
                hits: closed.hits,
                allowances: closed.allowances,
                refreshes: closed.refreshes,
                plays: closed.plays,
            });
        } else if !closed.spans.is_empty()
            || !closed.marks.is_empty()
            || !closed.hits.is_empty()
            || !closed.allowances.is_empty()
            || !closed.refreshes.is_empty()
            || !closed.plays.is_empty()
        {
            record.streams.push(RunStream {
                seed: closed.seed,
                events: events.to_vec(),
                spans: closed.spans,
                marks: closed.marks,
                hits: closed.hits,
                allowances: closed.allowances,
                refreshes: closed.refreshes,
                plays: closed.plays,
            });
        }
    });
}

/// The step last nested in `sink`'s joins its record where its events will be appended
/// (`ai_policy::play_out_turn`), as a turn played out.
pub fn adopt_nested_stream(sink: &EngineSink<'_>) {
    let at = sink.events.len();
    with_stream(sink, |open| {
        let Some(child) = open.child.take() else {
            return;
        };
        open.spans.extend(child.spans.iter().map(|span| span.offset(at)));
        open.marks.extend(child.marks.iter().map(|mark| mark.offset(at)));
        open.hits.extend(child.hits.iter().map(|hit| hit.offset(at)));
        open.allowances
            .extend(child.allowances.iter().map(|allowance| allowance.offset(at)));
        open.refreshes
            .extend(child.refreshes.iter().map(|refresh| refresh.offset(at)));
        open.plays.extend(child.plays.iter().map(|play| play.offset(at)));
        if child.len > 0 {
            open.spans
                .push(RunSpan::game(at..at + child.len, GameStep::Playout));
        }
    });
}

/// Drops what was recorded past `events_at`, where the sink's list was cut back (`reduce::autopilot_step`'s
/// refused action).
pub fn truncate_run(sink: &EngineSink<'_>, events_at: usize) {
    with_stream(sink, |open| {
        open.spans.retain(|span| span.to <= events_at);
        open.marks.retain(|mark| mark.at < events_at);
        open.hits.retain(|hit| hit.at < events_at);
        open.allowances.retain(|allowance| allowance.at < events_at);
        open.refreshes.retain(|refresh| refresh.at < events_at);
        open.plays.retain(|play| play.at < events_at);
        open.child = None;
    });
}

/// Where a span over `sink`'s next events would begin; `None` while no recorded step runs on it.
pub fn open_span(sink: &EngineSink<'_>) -> Option<usize> {
    if !recording() {
        return None;
    }
    with_stream(sink, |_| sink.events.len())
}

/// `ctx`'s effect list ends: the events since `from` were its card's (`EffectContext`'s drop).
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
/// punished, R983; R5928000: a fatigue hit a Spell's draw deals): the events since `from` were `source`'s,
/// the card the engine's own immunity check reads as their source, or no card's when it has none.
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
            copied: copy_as_run(&*sink.state, card),
        },
        None => RunCard {
            instance_id: None,
            def_id: String::new(),
            radiant: false,
            face_down: false,
            copied: None,
        },
    };
    with_stream(sink, |open| {
        open.spans.push(RunSpan::card(from..to, by));
    });
}

/// The game step begun at `from` (`open_span`) ends: the events since were `step`'s.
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

/// I32: the facts of the `cardPlayed` `sink` pushes next, for `card` (R70, R1040, R5865401).
pub fn record_play_facts(sink: &EngineSink<'_>, card: &CardInstance, cast: bool) {
    if !recording() {
        return;
    }
    let facts = PlayFacts {
        at: sink.events.len(),
        cast,
        set_as: card.set_as.is_some(),
        radiant: card.radiant,
    };
    with_stream(sink, |open| open.plays.push(facts));
}

/// `ctx`'s effect list marked `instance_id` destroyed (§6.3 Destroy).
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

/// The state check dropped `instance_id`'s mark unspent (R46, Indestructible): no later death is the mark's. One an
/// earlier death in the step spent stays (R8519005).
pub fn forget_destroy_mark(sink: &EngineSink<'_>, instance_id: &str) {
    if !recording() {
        return;
    }
    let events = &sink.events;
    with_stream(sink, |open| {
        open.marks
            .retain(|mark| mark.instance_id != instance_id || died_since(events, instance_id, mark.at));
    });
}

/// The `damage` at event `at` doomed `instance_id` (`damage`'s step 7).
pub fn record_dooming_hit(sink: &EngineSink<'_>, instance_id: &str, at: usize) {
    if !recording() {
        return;
    }
    with_stream(sink, |open| open.hits.push(DoomingHit::new(instance_id, at)));
}

/// Whether `events` hold a `destroyed` of `instance_id` at or after `at`.
fn died_since(events: &[GameEvent], instance_id: &str, at: usize) -> bool {
    events
        .iter()
        .skip(at)
        .any(|event| matches!(event, GameEvent::Destroyed { instance_id: died, .. } if died == instance_id))
}

fn stands_marked(state: &GameState, instance_id: &str) -> bool {
    find_instance(state, instance_id).is_some_and(|card| card.marked_destroyed == Some(true))
}

/// The state check spared `instance_id`, or every card it leaves unmarked when `None` (a Flicker answering its
/// death reset it, R78): a hit or a Destroy's mark on one, with no `destroyed` since, dooms it no more.
pub fn forget_dooms(sink: &EngineSink<'_>, instance_id: Option<&str>) {
    if !recording() {
        return;
    }
    let state = &*sink.state;
    let events = &sink.events;
    let stands = |doomed: &str, at: usize| {
        let spared = match instance_id {
            Some(id) => doomed == id,
            None => find_instance(state, doomed).is_none_or(|card| card.marked_destroyed != Some(true)),
        };
        !spared
            || events.iter().skip(at).any(
                |event| matches!(event, GameEvent::Destroyed { instance_id, .. } if instance_id == doomed),
            )
    };
    with_stream(sink, |open| {
        open.hits.retain(|hit| stands(&hit.instance_id, hit.at));
        open.marks.retain(|mark| stands(&mark.instance_id, mark.at));
    });
}

/// R8519005: the state check spared every card it leaves unmarked (C #14 Shadowstep's Flicker): a mark on one,
/// with no `destroyed` since, names no later death. A spent mark stays: the monitor reads it after the step.
pub fn forget_spared_marks(sink: &EngineSink<'_>) {
    if !recording() {
        return;
    }
    let state = &*sink.state;
    let events = &sink.events;
    with_stream(sink, |open| {
        open.marks.retain(|mark| {
            stands_marked(state, &mark.instance_id) || died_since(events, &mark.instance_id, mark.at)
        });
    });
}

/// R5646000: `declarer`'s `combat::attacks_per_turn` as `combat::declare_attack` judges its declaration
/// legal, where the declaration's events begin on `sink`'s step, for I2, and its Deft and Frenzy then.
pub fn record_attack_allowance(sink: &EngineSink<'_>, declarer: &CardInstance) {
    if !recording() {
        return;
    }
    let at = sink.events.len();
    with_stream(sink, |open| {
        open.allowances.push(
            AttackAllowance::new(
                &declarer.id,
                at,
                crate::combat::attacks_per_turn(sink.state, declarer),
            )
            .with_deft(crate::layers::unit_has(sink.state, declarer, KeywordKind::Deft))
            .with_frenzy(crate::layers::unit_has(sink.state, declarer, KeywordKind::Frenzy)),
        );
    });
}

/// R9689002: `ctx`'s effect let `instance_id` attack again.
pub fn record_refresh(ctx: &EffectContext<'_>, instance_id: &str) {
    if !recording() {
        return;
    }
    let at = ctx.sink.events.len();
    with_stream(&ctx.sink, |open| {
        open.refreshes.push(Refresh::new(instance_id, at))
    });
}

/// Keeps a test's stream as if a step recorded it.
pub fn push_stream(stream: RunStream) {
    with_record(|record| record.streams.push(stream));
}

/// Opens this thread's record of hook runs (in the monitor's `before`, after its forecast).
pub fn start_hook_runs() {
    HOOK_RUNS.with(|cell| cell.set(Some(Vec::new())));
}

/// Closes the record, returning its runs in order.
pub fn take_hook_runs() -> Vec<HookRun> {
    HOOK_RUNS.with(|cell| cell.take().unwrap_or_default())
}

/// Keeps a run of `card_id`'s `kind` text while a record is open and `sink` is not dry running.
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

/// Puts every seam back on this thread.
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

    /// The real catalog by override (this crate cannot link `jackioh_cards`); a unit a side so `reduce` never
    /// auto-ends a turn (§2.5), a library so draws take no fatigue (§2.4).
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

    /// A test sequence's step: one off its owner's hero, so the run shows.
    fn hit_owner(sink: &mut EngineSink<'_>, item: &WorkItem) {
        sink.state.players[item.owner].hero.health -= 1;
    }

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

    /// A `reduce`-like step: p1's Unit's list destroys p2's Unit and the state check collects the mark.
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
        let mut state = start.clone();
        let events = destroy_step(&mut state, &mine, &target);
        assert!(!events.is_empty());
        assert!(take_run_record().is_none());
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
            copied: None,
        };
        // Every event lies in the Unit's list, the state check's `destroyed` too.
        assert!(
            log.spans.contains(&RunSpan::card(0..events.len(), card.clone())),
            "{:?}",
            log.spans
        );
        let innermost = log.span_at(died).map(|at| &log.spans[at].by);
        assert_eq!(innermost, Some(&SpanBy::Game(GameStep::StateCheck)));
        let marks: Vec<&DestroyMark> = log.marks_before(&target, died).collect();
        assert_eq!(marks, vec![&DestroyMark::new(&target, 0, card)]);
        let mut state = start.clone();
        destroy_step(&mut state, &mine, &target);
        assert!(take_run_record().is_none());
    }

    /// R8519005 (handicap fuzz seed 2602): a state check forgets the mark of a card it leaves standing
    /// unmarked, and keeps one still to be collected and one a `destroyed` spent.
    #[test]
    fn r8519005_a_mark_the_state_check_spared_is_forgotten_and_a_spent_one_kept() {
        let mut state = board().state().clone();
        let unit = |player: PlayerId| crate::zones::active_units_of(&state, player)[0].id.clone();
        let (spared, held) = (unit(PlayerId::P1), unit(PlayerId::P2));
        crate::state::find_instance_mut(&mut state, &held)
            .expect("p2's Unit")
            .marked_destroyed = Some(true);
        let destroyed = |id: &str| -> GameEvent {
            serde_json::from_value(json!({
                "type": "destroyed", "instanceId": id, "defId": "core-056", "controller": "p1", "owner": "p1",
                "attack": 1, "maxHealth": 1,
            }))
            .expect("a destroyed event")
        };
        let seed = state.seed.clone();
        let mut events = vec![destroyed(&spared), destroyed("c-dead")];
        let mut rng = Rng::new(&seed, 0);
        start_run_record();
        let stream = open_stream(&seed, &events);
        {
            let mut sink = EngineSink::new(&mut state, &mut events, &mut rng);
            let by = RunCard::named("c-by", "core-056");
            // `spared` died once, by the mark at 0, and came back before the mark at 1.
            let marks = [(&*spared, 0), (&*spared, 1), (&*held, 1), ("c-dead", 1)];
            with_stream(&sink, |open| {
                open.marks
                    .extend(marks.map(|(id, at)| DestroyMark::new(id, at, by.clone())));
            });
            crate::causes::forget_all_doomed(&mut sink);
        }
        close_stream(stream, &events, true);
        let record = take_run_record().expect("the record was open");
        let kept: Vec<(&str, usize)> = record.streams[0]
            .marks
            .iter()
            .map(|mark| (mark.instance_id.as_str(), mark.at))
            .collect();
        assert_eq!(kept, [(&*spared, 0), (&*held, 1), ("c-dead", 1)]);
    }

    /// R8519005 (handicapped fuzz seed 118): a card destroyed in the step, back on the field and Indestructible keeps
    /// the mark its death spent when the state check drops a new one.
    #[test]
    fn r8519005_a_mark_indestructible_dropped_is_forgotten_and_one_its_death_spent_kept() {
        let mut state = board().state().clone();
        let back = crate::zones::active_units_of(&state, PlayerId::P1)[0].id.clone();
        let seed = state.seed.clone();
        let mut events: Vec<GameEvent> = vec![serde_json::from_value(json!({
            "type": "destroyed", "instanceId": back, "defId": "core-056", "controller": "p1", "owner": "p1",
            "attack": 1, "maxHealth": 1,
        }))
        .expect("a destroyed event")];
        let mut rng = Rng::new(&seed, 0);
        start_run_record();
        let stream = open_stream(&seed, &events);
        {
            let sink = EngineSink::new(&mut state, &mut events, &mut rng);
            let by = RunCard::named("c-by", "core-056");
            with_stream(&sink, |open| {
                open.marks
                    .extend([0, 1].map(|at| DestroyMark::new(&back, at, by.clone())));
            });
            forget_destroy_mark(&sink, &back);
        }
        close_stream(stream, &events, true);
        let record = take_run_record().expect("the record was open");
        let kept: Vec<usize> = record.streams[0].marks.iter().map(|mark| mark.at).collect();
        assert_eq!(kept, [0]);
    }

    /// #10333, handicapped fuzz seed 2602: a Radiant Shadowstep's Flicker resets a Unit one Spell marked, and
    /// the next Spell of the same step destroys it.
    #[test]
    fn r5432000_a_mark_the_state_check_spares_is_not_a_later_death_s() {
        let mut state = board().state().clone();
        let first = crate::zones::active_units_of(&state, PlayerId::P1)[0].clone();
        let mut second = first.clone();
        second.id = "second".to_string();
        let target = crate::zones::active_units_of(&state, PlayerId::P2)[0].id.clone();
        let seed = state.seed.clone();
        let mut events: Vec<GameEvent> = Vec::new();
        start_run_record();
        let stream = open_stream(&seed, &events);
        let mut rng = Rng::new(&seed, 0);
        {
            let mut sink = EngineSink::new(&mut state, &mut events, &mut rng);
            for (by, spared) in [(&first, true), (&second, false)] {
                let mut ctx = EffectContext::new(sink.reborrow(), PlayerId::P1);
                ctx.self_ = Some(by.clone());
                let destroy = crate::effects::destroy(crate::effects::DestroyArgs {
                    target: crate::effects::TargetSpec::Instance {
                        instance_id: target.clone(),
                    },
                });
                (destroy.apply)(&mut ctx);
                if spared {
                    crate::state::find_instance_mut(ctx.sink.state, &target)
                        .expect("the marked Unit")
                        .marked_destroyed = None;
                }
                crate::state_check::state_check(&mut ctx.sink);
            }
        }
        close_stream(stream, &events, true);
        let record = take_run_record().expect("the record was open");
        let log = record.log_for(&seed, &events);
        let died = events
            .iter()
            .position(
                |event| matches!(event, GameEvent::Destroyed { instance_id, .. } if *instance_id == target),
            )
            .expect("the second list's mark was collected");
        let by: Vec<Option<&str>> = log
            .marks_before(&target, died)
            .map(|mark| mark.by.instance_id.as_deref())
            .collect();
        assert_eq!(by, vec![Some("second")]);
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
        // A probe's stream, another game's and the step's two, which a Duos pass parts with its own event.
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

    /// R5646000: an attack's declaration keeps the allowance it was judged with, at its event, only while a
    /// record is open.
    #[test]
    fn r5646000_the_run_record_keeps_each_declaration_s_allowance_at_its_event() {
        for (windfury, allowed) in [(false, 1), (true, crate::config::WINDFURY_ATTACKS)] {
            let mut s = board();
            let attacker = crate::zones::active_units_of(s.state(), PlayerId::P1)[0]
                .id
                .clone();
            let prey = crate::zones::active_units_of(s.state(), PlayerId::P2)[0]
                .id
                .clone();
            if windfury {
                crate::state::find_instance_mut(s.state_mut(), &attacker)
                    .expect("p1's Unit")
                    .granted_keywords =
                    vec![serde_json::from_value(json!({ "kind": "Windfury" })).expect("a keyword")];
            }
            start_run_record();
            s.attack(attacker.as_str(), prey.as_str());
            let record = take_run_record().expect("the record was open");
            let events = s.last_events();
            let at = events
                .iter()
                .position(|event| matches!(event, GameEvent::AttackDeclared { .. }))
                .expect("the attack was declared");
            let log = record.log_for(&s.state().seed, events);
            assert_eq!(
                log.allowances,
                vec![AttackAllowance::new(&attacker, at, allowed)],
                "Windfury: {windfury}"
            );
        }
        let mut s = board();
        let attacker = crate::zones::active_units_of(s.state(), PlayerId::P1)[0]
            .id
            .clone();
        let prey = crate::zones::active_units_of(s.state(), PlayerId::P2)[0]
            .id
            .clone();
        s.attack(attacker.as_str(), prey.as_str());
        assert!(take_run_record().is_none());
    }

    fn run(card_id: &str, kind: HookRunKind) -> HookRun {
        HookRun {
            card_id: card_id.to_string(),
            kind,
        }
    }

    /// R5453000: runs count in order while a record is open; the take, like `clear_seams`, closes it.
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
