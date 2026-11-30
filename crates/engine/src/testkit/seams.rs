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
//! - `record_hook_run` keeps, for the fuzz monitor's I18 (R5453000), each attack hook, `wouldDie` or
//!   `lethalHit` replacement and Tribute the engine runs, none of which an event marks. The record is
//!   opened and taken as I22's is, and a dry run (the autopilot's, the scorer's) keeps nothing.

use std::cell::Cell;
use std::rc::Rc;

use crate::script::EngineSink;
use crate::state::{CardInstance, GameState, WorkItem};
use crate::wire::{PlayerId, Selection};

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
/// record of target draws or hook runs.
pub fn clear_seams() {
    WORK_HANDLERS.with(|cell| cell.set(Vec::new()));
    BRITTLE_TICK.with(|cell| cell.set(None));
    ANIMATE_AT_TURN_START.with(|cell| cell.set(None));
    RETURN_AT_CLEANUP.with(|cell| cell.set(None));
    TARGET_DRAWS.with(|cell| cell.set(None));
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
