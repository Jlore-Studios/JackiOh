//! R3925000, §10.3: the loop cap, one rule that ends every endless resolution loop.
//!
//! An *interaction* is what starts a resolution loop: an action a seat takes (`reduce`), each answer a
//! `timeout` gives and the End turn it takes (R79), each autopilot (R1183002) or AI (R44) action, a turn the
//! engine ends for a seat (R82, R456), and the setup and a Glitch's reset (R676), which are no seat's. Each
//! starts a count of the events emitted since (`begin_interaction`), every `GameEvent` counted. When the
//! count reaches `RESOLUTION_EVENT_CAP`, or one loop goes round that many times (the `passes` of `halted`,
//! for a loop that could spin without an event), the cap trips (`trip`):
//! - the trigger queue and every event not yet offered are dropped;
//! - a public `loopCapped` names the interaction's seat;
//! - a last state check collects the dead with no Death, Reborn, Starship fusion or "would die" replacement,
//!   and its hero check still ends a game that has ended (`state_check::capped_check`).
//!
//! Card text is then off until the next interaction: no event is offered, no trap fires, no queued trigger
//! runs, and an effect list stops at its next effect, as at a game's end (R216). Owed work still drains, so
//! the engine's own steps under way (a play's last steps, a combat, a turn's end) finish with their cards'
//! text off. A prompt that opens before the cap is a pause, not a trip, and its answer is the next
//! interaction; so is the answer to one an engine step opens after it.
//!
//! The count lives on the sink's `Frontier`, never in state, so a game that never reaches the cap hashes as
//! before. The per-card terminators (R28, R58, R452, R2067000, R2197004, …) stay as the cap's backstop, and
//! `STATE_CHECK_PASS_CAP` and `MAX_WORK_STEPS` are assertions it trips before.

use crate::config::RESOLUTION_EVENT_CAP;
use crate::script::EngineSink;
use crate::wire::{ActionType, GameEvent, PlayerId};

/// A new interaction (`by`: seat and kind, `None` for setup or a Glitch's reset) closes the last and restarts
/// the count; one that ended capped offers none of its leftover events.
pub fn begin_interaction(sink: &mut EngineSink<'_>, by: Option<(PlayerId, ActionType)>) {
    note_peak(sink);
    if capped(sink) {
        offer_nothing(sink);
    }
    let from = sink.events.len();
    let frontier = sink.frontier.get_mut();
    frontier.capped = false;
    frontier.interaction_from = from;
    frontier.interaction = by;
}

/// A nested `reduce`'s copied-in events (an AI turn's, `ai_policy.rs`) were its count, not this
/// interaction's.
pub fn skip_nested(sink: &mut EngineSink<'_>) {
    let from = sink.events.len();
    sink.frontier.get_mut().interaction_from = from;
}

/// The last interaction of a `reduce` closes.
pub fn end_interaction(sink: &EngineSink<'_>) {
    note_peak(sink);
}

/// Events the resolving interaction has emitted.
pub fn events_since(sink: &EngineSink<'_>) -> usize {
    sink.events
        .len()
        .saturating_sub(sink.frontier.get().interaction_from)
}

/// Whether the resolving interaction is capped, its text off.
pub fn capped(sink: &EngineSink<'_>) -> bool {
    sink.frontier.get().capped
}

/// Trip if due, by events or `passes`. An open prompt or game over is a pause or end, never a trip.
pub fn trip_if_due(sink: &mut EngineSink<'_>, passes: usize) {
    if capped(sink) || crate::work::paused(sink) {
        return;
    }
    if events_since(sink) < RESOLUTION_EVENT_CAP && passes < RESOLUTION_EVENT_CAP {
        return;
    }
    trip(sink);
}

/// A loop's top: trip if due, and whether the loop must stop.
pub fn halted(sink: &mut EngineSink<'_>, passes: usize) -> bool {
    trip_if_due(sink, passes);
    capped(sink)
}

/// Drop the rest, emit `loopCapped`, run the capped check, so `gameOver` stays last (R216).
fn trip(sink: &mut EngineSink<'_>) {
    sink.frontier.get_mut().capped = true;
    let player = sink
        .frontier
        .get()
        .interaction
        .map_or(sink.state.active, |(seat, _)| seat);
    sink.events.push(GameEvent::LoopCapped { player });
    offer_nothing(sink);
    crate::state_check::state_check(sink);
    offer_nothing(sink);
}

/// Capped: all events so far go unoffered; the frontier's list, the trigger queue and the gone killers kept
/// for a `destroyed` (R2396000) empty.
pub fn offer_nothing(sink: &mut EngineSink<'_>) {
    let len = sink.events.len();
    sink.frontier.get_mut().collected = len;
    sink.state.dispatch.clear();
    sink.state.trigger_queue.clear();
    sink.state.kill_snapshots = None;
}

/// `triggers::settle` capped: owed work drains text-off (a Spell, a combat, a turn's end), then the capped
/// check.
pub fn settle_capped(sink: &mut EngineSink<'_>) {
    offer_nothing(sink);
    if crate::work::paused(sink) {
        return;
    }
    crate::work::drain_work(sink);
    offer_nothing(sink);
    if sink.state.result.is_some() {
        return;
    }
    crate::state_check::state_check(sink);
    offer_nothing(sink);
}

/// The cap's measurement seam (`testkit::loop_peak`, `JACKIOH_LOOP_PEAK`): the closing interaction's count
/// and kind.
#[cfg(feature = "testkit")]
fn note_peak(sink: &EngineSink<'_>) {
    let frontier = sink.frontier.get();
    crate::testkit::loop_peak::note(
        events_since(sink),
        sink.state.turn,
        frontier.interaction.map(|(_, kind)| kind),
        frontier.capped,
    );
}

#[cfg(not(feature = "testkit"))]
fn note_peak(_sink: &EngineSink<'_>) {}
