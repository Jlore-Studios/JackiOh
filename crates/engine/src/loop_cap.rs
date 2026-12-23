//! R3925000, §10.3: the loop cap, one rule ending every endless resolution loop.
//!
//! An *interaction* starts a resolution loop: a seat's action (`reduce`), each answer a `timeout` gives and
//! its End turn (R79), each autopilot (R1183002) or AI (R44) action, a turn the engine ends for a seat (R82,
//! R456), and the setup and a Glitch's reset (R676), no seat's. Each restarts a count of every `GameEvent`
//! emitted since (`begin_interaction`) but R5189000's markers (`leave_uncounted`). When it reaches
//! `RESOLUTION_EVENT_CAP`, or one loop goes round that often (`halted`'s `passes`, for a loop that could
//! spin eventless), the cap trips (`trip`):
//! - the trigger queue and every event not yet offered are dropped;
//! - a public `loopCapped` names the interaction's seat;
//! - a last state check collects the dead with no Death, Reborn, Starship fusion or "would die" replacement,
//!   and its hero check still ends an ended game (`state_check::capped_check`).
//!
//! Card text is then off until the next interaction: no event is offered, no trap fires, no queued trigger
//! runs, and an effect list stops at its next effect, as at a game's end (R216). Owed work still drains, so
//! engine steps under way (a play's last steps, a combat, a turn's end) finish text-off. A prompt opening
//! before the cap is a pause, not a trip, and its answer is the next interaction; so is the answer to one an
//! engine step opens after it.
//!
//! The count lives on the sink's `Frontier`, never in state, so a game that never reaches the cap hashes as
//! before. The per-card terminators (R28, R58, R452, R2067000, R2197004, …) stay: this is their backstop,
//! and `STATE_CHECK_PASS_CAP` and `MAX_WORK_STEPS` are assertions it trips before.

use crate::config::RESOLUTION_EVENT_CAP;
use crate::script::EngineSink;
use crate::wire::{ActionType, GameEvent, PlayerId};

/// A new interaction (`by`: seat and kind; `None` for setup or a Glitch's reset) restarts the count; a capped
/// one's leftovers are not offered.
pub fn begin_interaction(sink: &mut EngineSink<'_>, by: Option<(PlayerId, ActionType)>) {
    // R8517000: the last one's events take their causes inside it.
    crate::causes::stamp(sink);
    note_peak(sink);
    if capped(sink) {
        offer_nothing(sink);
    }
    let from = sink.events.len();
    let frontier = sink.frontier.get_mut();
    frontier.capped = false;
    frontier.interaction_from = from;
    frontier.interaction_start = from;
    frontier.interaction = by;
}

/// A nested `reduce`'s copied-in events (an AI turn's, `ai_policy.rs`) count there, not here.
pub fn skip_nested(sink: &mut EngineSink<'_>) {
    crate::causes::stamp(sink);
    let from = sink.events.len();
    let frontier = sink.frontier.get_mut();
    frontier.interaction_from = from;
    frontier.interaction_start = from;
}

/// R5762001: every event the resolving interaction has emitted, uncounted markers too.
pub fn interaction_events<'e>(sink: &'e EngineSink<'_>) -> &'e [GameEvent] {
    sink.events
        .get(sink.frontier.get().interaction_start..)
        .unwrap_or_default()
}

/// R5189000: the marker just pushed, of a hook R5189000 added, takes no room in the count, so the cap
/// trips where it did before.
pub fn leave_uncounted(sink: &mut EngineSink<'_>) {
    sink.frontier.get_mut().interaction_from += 1;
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

/// Trip if due, by events or `passes`; a prompt or game over never trips.
pub fn trip_if_due(sink: &mut EngineSink<'_>, passes: usize) {
    if capped(sink) || crate::work::paused(sink) {
        return;
    }
    if events_since(sink) < RESOLUTION_EVENT_CAP && passes < RESOLUTION_EVENT_CAP {
        return;
    }
    trip(sink);
}

/// A loop's top: trip if due; whether to stop.
pub fn halted(sink: &mut EngineSink<'_>, passes: usize) -> bool {
    trip_if_due(sink, passes);
    capped(sink)
}

/// Drop the rest, emit `loopCapped`, run the capped check; `gameOver` stays last (R216).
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

/// Capped: empty the frontier's list, the trigger queue and the gone killers kept for a `destroyed`
/// (R2396000).
pub fn offer_nothing(sink: &mut EngineSink<'_>) {
    let len = sink.events.len();
    sink.frontier.get_mut().collected = len;
    sink.state.dispatch.clear();
    sink.state.trigger_queue.clear();
    sink.state.kill_snapshots = None;
}

/// Capped `triggers::settle`: owed work drains text-off (a Spell, combat, turn's end), then the capped check.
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

/// Measurement seam (`testkit::loop_peak`, `JACKIOH_LOOP_PEAK`): the closing interaction's count and kind.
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
