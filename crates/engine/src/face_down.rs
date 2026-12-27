//! Face-down facts the Hallucination cards read (R4586001, R4586004). Face-down is `preview::is_face_down`: a
//! backrow Trap or Field Trap neither flipped nor revealed (Cloaked-set yes, Revealed no). Paranoia Engine's
//! ward: opposing `destroy`, `destroyAll` and `reveal` skip the controller's face-down cards.

use crate::preview::{is_face_down, lasting_text_off};
use crate::state::{CardInstance, GameState};
use crate::wire::PlayerId;

/// `player`'s face-down backrow cards in lane order; R185, R4595000: a redacted placeholder counts.
pub fn face_down_cards(state: &GameState, player: PlayerId) -> Vec<CardInstance> {
    state.players[player]
        .backrow
        .iter()
        .filter_map(|slot| slot.as_ref())
        .filter(|card| {
            crate::catalog::find_def(Some(state), &card.def_id).is_none() || is_face_down(state, card)
        })
        .cloned()
        .collect()
}

/// How many face-down cards `player` holds.
pub fn face_down_count(state: &GameState, player: PlayerId) -> i32 {
    face_down_cards(state, player).len() as i32
}

/// Whether `card` is warded from `by`, the opponent, by a controller's field card with the ward.
pub fn face_down_warded(state: &GameState, card: &CardInstance, by: PlayerId) -> bool {
    if !is_face_down(state, card) || by == card.controller {
        return false;
    }
    crate::layers::aura_sources_with(state, crate::texts::Feature::face_down_ward)
        .iter()
        .any(|ward| {
            ward.controller == card.controller
                && !lasting_text_off(state, ward)
                && crate::scripts::flags_of(state, ward).face_down_ward == Some(true)
        })
}

/// Whether face-down `card` is indestructible by either side, via a controller's field card with
/// `face_down_indestructible` (R4594001).
pub fn face_down_indestructible(state: &GameState, card: &CardInstance) -> bool {
    if !is_face_down(state, card) {
        return false;
    }
    crate::layers::aura_sources_with(state, crate::texts::Feature::face_down_indestructible)
        .iter()
        .any(|guard| {
            guard.controller == card.controller
                && !lasting_text_off(state, guard)
                && crate::scripts::flags_of(state, guard).face_down_indestructible == Some(true)
        })
}
