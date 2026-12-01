//! R4592002: deck-of-origin tracking (Infinite Assault, Scraper).
//!
//! "Started in your opponent's deck": not Created (R943), and the opponent's before its first owner change.
//! Stamped only in games keeping the recursion log (`recursion_log::kept`, R4589000), so no other game's hash
//! moves (D14).

use crate::query::is_created;
use crate::state::CardInstance;
use crate::wire::opponent_of;

/// Stamps `started_in` before an owner change if `kept` (read before the borrow), not Created and unstamped.
pub fn note_origin(kept: bool, card: &mut CardInstance) {
    if kept && !is_created(card) && card.started_in.is_none() {
        card.started_in = Some(card.owner);
    }
}

/// Whether the card started in its controller's opponent's deck.
pub fn started_in_opponents_deck(card: &CardInstance) -> bool {
    !is_created(card) && card.started_in.unwrap_or(card.owner) == opponent_of(card.controller)
}
