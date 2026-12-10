//! The "draw complete" point of a cast-on-draw draw (SPEC §2.4, R58, R70; Classic #9).
//!
//! R58: the draw completes once its cast resolves, so its `drawn` is answered after the cast, not inside it
//! (R70). `triggers::dispatch_new_events` holds it until `play_steps::drive` finishes.
//!
//! Keyed by the drawn ids (`state.held_draws`); a fresh id (R227) or replacement (R449) moves no hold. Plain
//! JSON, so a paused cast keeps the hold.

use crate::state::GameState;
use crate::wire::GameEvent;

/// The drawn id a cast-on-draw cast carries in its options data.
pub const CAST_ON_DRAW_KEY: &str = "__castOnDraw";

/// R58: hold this draw's `drawn` until its cast resolves.
pub fn hold_draw(state: &mut GameState, instance_id: &str) {
    let mut held = state.held_draws.clone().unwrap_or_default();
    if !held.iter().any(|id| id == instance_id) {
        held.push(instance_id.to_string());
        state.held_draws = Some(held);
    }
}

/// R58: the cast resolved; release the `drawn`.
pub fn release_draw(state: &mut GameState, instance_id: &str) {
    let Some(held) = state.held_draws.as_ref() else {
        return;
    };
    if !held.iter().any(|id| id == instance_id) {
        return;
    }
    let rest: Vec<String> = held.iter().filter(|id| *id != instance_id).cloned().collect();
    if rest.is_empty() {
        state.held_draws = None;
    } else {
        state.held_draws = Some(rest);
    }
}

/// Whether a dispatch skips this event: an incomplete draw's `drawn`.
pub fn held_back(state: &GameState, event: &GameEvent) -> bool {
    match event {
        GameEvent::Drawn { instance_id, .. } => state
            .held_draws
            .as_ref()
            .is_some_and(|held| held.iter().any(|id| id == instance_id)),
        _ => false,
    }
}
