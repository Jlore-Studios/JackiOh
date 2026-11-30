//! Face-down facts the Hallucination cards read (R4586001, R4586004).
//!
//! "Face-down" is `preview::is_face_down`: a backrow Trap or Field Trap neither flipped nor revealed. A
//! Cloaked-set card counts; a Revealed one does not. Paranoia Engine's ward: opposing effects' `destroy`,
//! `destroyAll` and `reveal` pass over the controller's face-down cards.

use crate::preview::{is_face_down, lasting_text_off};
use crate::state::{CardInstance, GameState};
use crate::wire::PlayerId;

/// `player`'s face-down backrow cards, in lane order. R185, R4595000: on a redacted state an unreadable card
/// is a def-less placeholder, and only hidden cards are, so it counts as face-down.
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

/// Whether face-down `card` is warded from `by`: `by` is the opponent and the controller has a field card
/// whose lasting text carries the ward.
pub fn face_down_warded(state: &GameState, card: &CardInstance, by: PlayerId) -> bool {
    if !is_face_down(state, card) || by == card.controller {
        return false;
    }
    crate::layers::aura_sources(state).iter().any(|ward| {
        ward.controller == card.controller
            && !lasting_text_off(state, ward)
            && crate::scripts::flags_of(state, ward).face_down_ward == Some(true)
    })
}

/// Whether face-down `card` is indestructible: its controller has a field card whose lasting text carries
/// `face_down_indestructible` (R4594001). Either side's destroy stops; a face-up card still dies.
pub fn face_down_indestructible(state: &GameState, card: &CardInstance) -> bool {
    if !is_face_down(state, card) {
        return false;
    }
    crate::layers::aura_sources(state).iter().any(|guard| {
        guard.controller == card.controller
            && !lasting_text_off(state, guard)
            && crate::scripts::flags_of(state, guard).face_down_indestructible == Some(true)
    })
}
