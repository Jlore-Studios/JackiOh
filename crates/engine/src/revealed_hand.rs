//! R4592003 (Infinite Assault #191 Ground Truth): its side sees the opponent's hand. R5865300 (VG #31 VG
//! Flare): single hand cards revealed to the opponent, each until it leaves the hand.

use crate::state::{CardInstance, GameState};
use crate::wire::{PlayerId, Zone, opponent_of};

/// Whether a `reveals_opponents_hand` card reveals `holder`'s hand to `viewer`.
pub fn hand_revealed_to(state: &GameState, holder: PlayerId, viewer: PlayerId) -> bool {
    holder == opponent_of(viewer)
        && crate::query::acting_with_flag(state, viewer, |f| f.reveals_opponents_hand)
}

/// R5865300: whether this hand card shows its face to `viewer`: its holder's own, a hand revealed whole, or a
/// card revealed one at a time.
pub fn hand_card_revealed_to(state: &GameState, card: &CardInstance, viewer: PlayerId) -> bool {
    let Zone::Hand { player: holder } = card.zone else {
        return false;
    };
    holder == viewer
        || hand_revealed_to(state, holder, viewer)
        || state.players[holder]
            .revealed_hand_cards
            .as_ref()
            .is_some_and(|ids| ids.contains(&card.id))
}

/// R5865300: `holder`'s hand cards revealed one at a time, in hand order.
pub fn revealed_hand_of(state: &GameState, holder: PlayerId) -> Vec<&CardInstance> {
    let Some(ids) = state.players[holder].revealed_hand_cards.as_ref() else {
        return Vec::new();
    };
    state.players[holder]
        .hand
        .iter()
        .filter(|card| ids.contains(&card.id))
        .collect()
}

/// R5865300: reveal every card now in `holder`'s hand to the opponent.
pub fn reveal_hand_now(state: &mut GameState, holder: PlayerId) {
    let ids: Vec<String> = state.players[holder]
        .hand
        .iter()
        .map(|card| card.id.clone())
        .collect();
    if ids.is_empty() {
        return;
    }
    let mut held = state.players[holder]
        .revealed_hand_cards
        .take()
        .unwrap_or_default();
    for id in ids {
        if !held.contains(&id) {
            held.push(id);
        }
    }
    state.players[holder].revealed_hand_cards = Some(held);
}

/// R5865300: a card leaving a hand is hidden again should it come back. Every hand removal calls it through
/// `zones::forget_hand_watch`.
pub fn forget_revealed(state: &mut GameState, instance_id: &str) {
    for player in crate::wire::PLAYER_IDS {
        let side = &mut state.players[player];
        let Some(ids) = side.revealed_hand_cards.as_mut() else {
            continue;
        };
        ids.retain(|id| id != instance_id);
        if ids.is_empty() {
            side.revealed_hand_cards = None;
        }
    }
}
