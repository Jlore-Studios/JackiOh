//! R5865313 (VG #38 Unguarded): the player's delayed effects and Dormant countdowns come a turn sooner.

use crate::script::EngineSink;
use crate::state::{DelayedEffect, GameState, Slumber, find_instance_mut};
use crate::wire::{GameEvent, Phase, PlayerId};

pub const HASTENED: &str = "@hastened";
pub const DELAYED_ID_KEY: &str = "delayedId";

/// Due at this turn's end.
fn due_this_turn(state: &GameState, entry: &DelayedEffect) -> bool {
    entry.at.phase == Phase::End
        && entry.at.player == state.active
        && entry.not_before.is_none_or(|not_before| state.turn >= not_before)
        && crate::modifiers::own_turn_reached(state, entry)
}

/// Its player's turns until due, at least 1.
fn turns_away(state: &GameState, entry: &DelayedEffect) -> i32 {
    match entry.due_own_turn {
        Some(due) => (due - state.players[entry.at.player].turns_started).max(1),
        None => 1,
    }
}

/// R5865313: bring `player`'s future effects a turn closer.
pub fn hasten_future_effects(sink: &mut EngineSink<'_>, player: PlayerId) {
    // R1839001: 1 awakens now.
    let sleeping: Vec<(String, i32)> = crate::state::every_instance(sink.state)
        .filter(|card| card.controller == player && crate::slumber::is_slumbering(card))
        .filter_map(|card| crate::slumber::slumber_turns_of(card).map(|turns| (card.id.clone(), turns)))
        .collect();
    for (id, turns) in sleeping {
        if turns > 1 {
            if let Some(live) = find_instance_mut(sink.state, &id) {
                live.slumber = Some(Slumber {
                    turns: Some(turns - 1),
                });
            }
        } else {
            crate::slumber::awaken_card(sink, &id);
        }
    }
    // Delayed effects, in creation order (R68).
    let mut owned: Vec<DelayedEffect> = sink
        .state
        .delayed
        .iter()
        .filter(|entry| entry.owner == player && !due_this_turn(sink.state, entry))
        .cloned()
        .collect();
    owned.sort_by_key(|entry| entry.seq);
    for entry in owned {
        if turns_away(sink.state, &entry) <= 1 {
            crate::triggers::queue_hastened(sink, &entry);
        } else if let Some(live) = sink.state.delayed.iter_mut().find(|due| due.id == entry.id)
            && let Some(due) = live.due_own_turn.as_mut()
        {
            *due -= 1;
        }
    }
}

/// R5865313: run it now as R62 would, dropped first; one gone (R174) does nothing.
pub fn run_hastened(sink: &mut EngineSink<'_>, entry: &crate::state::QueuedTrigger) {
    let Some(id) = entry.resume.data.get(DELAYED_ID_KEY).and_then(|id| id.as_str()) else {
        return;
    };
    let Some(live) = sink.state.delayed.iter().find(|due| due.id == id).cloned() else {
        return;
    };
    sink.state.delayed.retain(|due| due.id != live.id);
    if crate::modifiers::has_countdown(&live) {
        sink.events.push(GameEvent::ModifierChanged {
            player: live.owner,
            modifier_id: live.id.clone(),
            added: false,
        });
    }
    if !crate::effects::delay::run_engine_delayed(sink, &live) {
        crate::turn::run_resume_for(sink, &crate::effects::delay::due_resume(&live), live.owner);
    }
}
