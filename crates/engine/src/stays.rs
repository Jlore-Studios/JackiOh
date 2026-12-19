//! A card's stay in a zone, off the event stream (SPEC §10.3, R174, R212): as every change emits an event
//! (§10.3), later events say if a card left the field since (R174; only its `destroyed` tells, a Reborn
//! body being back under its id by §4.5 step 4), or arrived or changed hands (R212).
//!
//! No instance field records a stay (https://github.com/Jlore-Studios/JackiOh/blob/2c11d3a71f9472aadf1f5d75be0ef3a601e8dc3b/docs/polish/reference.md), and a sequence a prompt splits resumes in a later
//! action whose events begin after the pause, so R174 is also kept in state (`exit_mark`).

use indexmap::{IndexMap, IndexSet};
use serde_json::Value;

use crate::state::{FieldExits, GameState, UncoveredNote};
use crate::wire::{GameEvent, LibraryOverflowOutcome, PlayerId, opponent_of};

pub use crate::state::EventStay;

/// R174: departures so far, for `left_field_after`.
pub fn exit_mark(state: &GameState) -> u32 {
    state.field_exits.as_ref().map_or(0, |exits| exits.count)
}

/// R174, R212: a play-pipeline event's stay, for a later response (R70); a card gone since is another (R83).
pub fn event_mark(event: &GameEvent) -> Option<u32> {
    match event {
        GameEvent::CardPlayed { exits_from, .. }
        | GameEvent::Summoned { exits_from, .. }
        | GameEvent::CardResolved { exits_from, .. } => *exits_from,
        _ => None,
    }
}

const CARD_FIELDS: &[&str] = &[
    "instanceId",
    "newInstanceId",
    "resultInstanceId",
    "sourceId",
    "targetId",
    "killerId",
    "attackerId",
    "byInstanceId",
];

/// Every card id an event names.
pub fn cards_named_by(event: &GameEvent) -> Vec<String> {
    let fields = serde_json::to_value(event).unwrap_or(Value::Null);
    let mut named: Vec<String> = CARD_FIELDS
        .iter()
        .filter_map(|field| fields.get(*field).and_then(Value::as_str).map(str::to_string))
        .collect();
    if let GameEvent::Fused { instance_ids, .. } = event {
        named.extend(instance_ids.iter().cloned());
    }
    named
}

/// An event's stays, for a trigger queued now.
pub fn event_stay_of(state: &GameState, event: &GameEvent) -> EventStay {
    EventStay {
        from: event_mark(event).unwrap_or_else(|| exit_mark(state)),
        ids: cards_named_by(event),
    }
}

/// R174: a card just left the field (`zones::move_to_zone`, `zones::cease_to_exist`).
pub fn note_field_exit(state: &mut GameState, instance_id: &str) {
    let exits = state.field_exits.get_or_insert_with(FieldExits::default);
    exits.count += 1;
    let count = exits.count;
    exits.last.insert(instance_id.to_string(), count);
}

/// R174: left the field since `mark`, even if back (R78, R83); not by control (R171) or Vanilla (§6.3).
pub fn left_field_after(state: &GameState, mark: u32, instance_id: &str) -> bool {
    state
        .field_exits
        .as_ref()
        .and_then(|exits| exits.last.get(instance_id))
        .copied()
        .unwrap_or(0)
        > mark
}

/// §3.2, R153, R212: a card left the field and `resumed` tops its pile; unreported (R153), it is noted on the
/// leaver for `uncovered_by` until reported (`note_reported`) and moved again (`note_moved`).
pub fn note_uncovered(state: &mut GameState, removed_id: &str, resumed: Option<&str>) {
    note_moved(state, removed_id);
    let Some(resumed) = resumed else {
        return;
    };
    let exits = state.field_exits.get_or_insert_with(FieldExits::default);
    exits.uncovered.get_or_insert_with(IndexMap::new).insert(
        removed_id.to_string(),
        UncoveredNote {
            resumed: resumed.to_string(),
            reported: None,
            moved_on: None,
        },
    );
}

/// R212: a card moved again; its last removal's note goes now or with its report (`note_reported`).
pub fn note_moved(state: &mut GameState, instance_id: &str) {
    let Some(uncovered) = state
        .field_exits
        .as_mut()
        .and_then(|exits| exits.uncovered.as_mut())
    else {
        return;
    };
    let Some(reported) = uncovered.get(instance_id).map(|note| note.reported == Some(true)) else {
        return;
    };
    if reported {
        uncovered.shift_remove(instance_id);
    } else if let Some(note) = uncovered.get_mut(instance_id) {
        note.moved_on = Some(true);
    }
}

/// R212: a dispatched removal keeps its note for its other reports (`enteredGraveyard` after `destroyed`)
/// until the card moves.
pub fn note_reported(state: &mut GameState, event: &GameEvent) {
    let Some(uncovered) = state
        .field_exits
        .as_mut()
        .and_then(|exits| exits.uncovered.as_mut())
    else {
        return;
    };
    for id in removals_in(event) {
        let Some(moved_on) = uncovered.get(&id).map(|note| note.moved_on == Some(true)) else {
            continue;
        };
        if moved_on {
            uncovered.shift_remove(&id);
        } else if let Some(note) = uncovered.get_mut(&id) {
            note.reported = Some(true);
        }
    }
}

/// Cards an event takes off the field or to another hand (a pile's top, R13).
fn removals_in(event: &GameEvent) -> Vec<String> {
    match event {
        GameEvent::Destroyed { instance_id, .. }
        | GameEvent::EnteredGraveyard { instance_id, .. }
        | GameEvent::Exiled { instance_id, .. }
        | GameEvent::Bounced { instance_id, .. }
        | GameEvent::ShuffledIn { instance_id, .. }
        | GameEvent::Held { instance_id, .. }
        | GameEvent::ControlChanged { instance_id, .. } => vec![instance_id.clone()],
        // R316: a refused card stays; a never-made copy left nothing.
        GameEvent::LibraryOverflow {
            instance_id, outcome, ..
        } => {
            if *outcome == LibraryOverflowOutcome::NotCreated {
                vec![]
            } else {
                vec![instance_id.clone()]
            }
        }
        GameEvent::Fused {
            instance_ids,
            result_instance_id,
            ..
        } => instance_ids
            .iter()
            .filter(|id| *id != result_instance_id)
            .cloned()
            .collect(),
        _ => vec![],
    }
}

/// R212, §3.2: dormant cards its removals uncovered (`note_uncovered`).
pub fn uncovered_by(state: &GameState, event: &GameEvent) -> Vec<String> {
    let Some(uncovered) = state
        .field_exits
        .as_ref()
        .and_then(|exits| exits.uncovered.as_ref())
    else {
        return vec![];
    };
    removals_in(event)
        .into_iter()
        .filter_map(|id| uncovered.get(&id).map(|note| note.resumed.clone()))
        .collect()
}

/// What events did to the cards they name (R212).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LaterMoves {
    /// Cards moved, made or replaced, and (with a state) dormant ones uncovered (§3.2).
    pub moved: IndexSet<String>,
    /// Controllers before the first control change: the new one's opponent, since stealing your own does
    /// nothing (R76).
    pub controller_before: IndexMap<String, PlayerId>,
}

/// Ids a zone-changing event moves: both of a `transformed` (§6.3 Replace), a Fuse's ingredients, not its
/// target (R77); control changes, rotations and swaps are no moves (R171, R174).
pub(crate) fn moved_by(event: &GameEvent) -> Vec<String> {
    match event {
        GameEvent::CardPlayed { instance_id, .. }
        | GameEvent::Summoned { instance_id, .. }
        | GameEvent::Destroyed { instance_id, .. }
        | GameEvent::EnteredGraveyard { instance_id, .. }
        | GameEvent::Exiled { instance_id, .. }
        | GameEvent::Bounced { instance_id, .. }
        | GameEvent::Burned { instance_id, .. }
        | GameEvent::Discarded { instance_id, .. }
        // R7760020: a Disenchant moves its card from the hand to a graveyard.
        | GameEvent::Disenchanted { instance_id, .. }
        | GameEvent::Drawn { instance_id, .. }
        | GameEvent::AddedToHand { instance_id, .. }
        | GameEvent::ShuffledIn { instance_id, .. }
        | GameEvent::Held { instance_id, .. } => vec![instance_id.clone()],
        // R316: as in `removals_in`.
        GameEvent::LibraryOverflow {
            instance_id, outcome, ..
        } => {
            if *outcome == LibraryOverflowOutcome::NotCreated {
                vec![]
            } else {
                vec![instance_id.clone()]
            }
        }
        GameEvent::Transformed {
            instance_id,
            new_instance_id,
            ..
        } => vec![instance_id.clone(), new_instance_id.clone()],
        GameEvent::Fused {
            instance_ids,
            result_instance_id,
            ..
        } => instance_ids
            .iter()
            .filter(|id| *id != result_instance_id)
            .cloned()
            .collect(),
        _ => vec![],
    }
}

/// B5 E5: `event` sends `id` toward a graveyard.
fn sends_toward_graveyard(event: &GameEvent, id: &str) -> bool {
    matches!(
        event,
        GameEvent::Discarded { instance_id, .. }
        | GameEvent::Disenchanted { instance_id, .. }
        | GameEvent::Burned { instance_id, .. }
        | GameEvent::Destroyed { instance_id, .. }
        if instance_id == id
    )
}

/// B5 E5: `event` reports where such a move landed `id`.
fn is_landing_report(event: &GameEvent, id: &str) -> bool {
    matches!(
        event,
        GameEvent::EnteredGraveyard { instance_id, .. }
        | GameEvent::Exiled { instance_id, .. }
        | GameEvent::ShuffledIn { instance_id, .. }
        if instance_id == id
    )
}

/// R212, R862: `id`, sent toward a graveyard by `event`, still stands where it landed in `later`, answering
/// `event` there (B5 E5; Meditative #22.1); `false` if `event` sent it nowhere.
pub fn stands_where_it_landed(
    event: &GameEvent,
    later: &[GameEvent],
    id: &str,
    state: Option<&GameState>,
) -> bool {
    if !sends_toward_graveyard(event, id) {
        return false;
    }
    let first_move = later
        .iter()
        .position(|after| moved_by(after).iter().any(|moved| moved == id));
    let Some(first_move) = first_move else {
        return true;
    };
    if !is_landing_report(&later[first_move], id) {
        return false;
    }
    let since_landing = later
        .iter()
        .enumerate()
        .filter(|(at, _)| *at != first_move)
        .map(|(_, after)| after);
    !moves_in(since_landing, state).moved.contains(id)
}

/// R212: events after an event, oldest first; with `state`, a card resumed atop a pile (`uncovered_by`)
/// counts as moved (§3.2, R153).
pub fn moves_in<'a>(
    events: impl IntoIterator<Item = &'a GameEvent>,
    state: Option<&GameState>,
) -> LaterMoves {
    let mut moved: IndexSet<String> = IndexSet::new();
    let mut controller_before: IndexMap<String, PlayerId> = IndexMap::new();
    for event in events {
        for id in moved_by(event) {
            moved.insert(id);
        }
        if let Some(state) = state {
            for id in uncovered_by(state, event) {
                moved.insert(id);
            }
        }
        if let GameEvent::ControlChanged {
            instance_id,
            controller,
            ..
        } = event
            && !controller_before.contains_key(instance_id)
        {
            controller_before.insert(instance_id.clone(), opponent_of(*controller));
        }
    }
    LaterMoves {
        moved,
        controller_before,
    }
}
