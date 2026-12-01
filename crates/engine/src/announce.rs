//! The announce window's record (docs/classic-sets.md B5 E1, R448): plays and casts announced
//! (`cardAnnounced`) but not yet moved by §10.5 step 4.
//!
//! Between §10.5 steps 3 and 4 (`play_steps::announce_step`), Counters answer the play, traps first, then
//! triggers (§10.3), while the card waits in its player's resolving zone, out of a hand's reach (R448). A
//! canceled announce leaves a trap set and a trigger fizzled.

use crate::state::{AnnounceRecord, CardInstance, GameState};
use crate::wire::{PlayerId, ZoneName};

/// Every open announce, outermost first.
pub fn open_announces(state: &GameState) -> &[AnnounceRecord] {
    state.announcing.as_deref().unwrap_or(&[])
}

/// This card's open announce, if any.
pub fn announce_of<'a>(state: &'a GameState, instance_id: &str) -> Option<&'a AnnounceRecord> {
    open_announces(state)
        .iter()
        .find(|record| record.instance_id == instance_id)
}

/// R448: whether a Counter can still answer this card's play (not countered, not moved).
pub fn is_announce_live(state: &GameState, instance_id: &str) -> bool {
    announce_of(state, instance_id).is_some_and(|record| record.countered != Some(true))
}

/// The innermost live announce: what an unaimed Counter answers.
pub fn innermost_live_announce(state: &GameState) -> Option<&AnnounceRecord> {
    open_announces(state)
        .iter()
        .rev()
        .find(|record| record.countered != Some(true))
}

/// Open a card's announce (§10.5).
pub fn begin_announce(state: &mut GameState, record: AnnounceRecord) {
    let mut open: Vec<AnnounceRecord> = open_announces(state)
        .iter()
        .filter(|open| open.instance_id != record.instance_id)
        .cloned()
        .collect();
    open.push(record);
    state.announcing = Some(open);
}

/// Close a card's announce, returning it; the field goes with the last, so the hash is as before.
pub fn end_announce(state: &mut GameState, instance_id: &str) -> Option<AnnounceRecord> {
    let record = announce_of(state, instance_id).cloned();
    let rest: Vec<AnnounceRecord> = open_announces(state)
        .iter()
        .filter(|open| open.instance_id != instance_id)
        .cloned()
        .collect();
    if rest.is_empty() {
        state.announcing = None;
    } else {
        state.announcing = Some(rest);
    }
    record
}

/// R448: a Counter canceled this announce; false if none was live.
pub fn mark_countered(state: &mut GameState, instance_id: &str) -> bool {
    let Some(record) = state
        .announcing
        .as_mut()
        .and_then(|open| open.iter_mut().find(|record| record.instance_id == instance_id))
    else {
        return false;
    };
    if record.countered == Some(true) {
        return false;
    }
    record.countered = Some(true);
    true
}

/// R448, R97, R227: a card announced face-down is read by its player alone; face-up is public (R98).
pub fn announced_face_down_to(state: &GameState, card: &CardInstance, viewer: PlayerId) -> bool {
    if card.zone.z() != ZoneName::Resolving {
        return false;
    }
    announce_of(state, &card.id)
        .is_some_and(|record| record.face_down == Some(true) && record.player != viewer)
}
