//! R4592003 (Infinite Assault #191 Ground Truth): its side sees the opponent's hand.

use crate::state::GameState;
use crate::wire::{PlayerId, opponent_of};

/// Whether a `reveals_opponents_hand` card reveals `holder`'s hand to `viewer`.
pub fn hand_revealed_to(state: &GameState, holder: PlayerId, viewer: PlayerId) -> bool {
    holder == opponent_of(viewer)
        && crate::query::acting_with_flag(state, viewer, |f| f.reveals_opponents_hand)
}
