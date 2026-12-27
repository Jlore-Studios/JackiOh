//! R4592003 (Infinite Assault #191 Ground Truth): its side sees the opponent's hand. R5865300 (VG #31 VG
//! Flare): single hand cards revealed to the opponent, each until it leaves the hand. R7599000: so is each card
//! a prompt or a hand reveal showed the other seat.

use crate::state::{CardInstance, GameState, PendingChoice};
use crate::wire::{PlayerId, Selection, Zone, opponent_of};

/// Whether a `reveals_opponents_hand` card reveals `holder`'s hand to `viewer`.
pub fn hand_revealed_to(state: &GameState, holder: PlayerId, viewer: PlayerId) -> bool {
    holder == opponent_of(viewer)
        && crate::query::acting_with_flag(
            state,
            viewer,
            crate::texts::Feature::reveals_opponents_hand,
            |f| f.reveals_opponents_hand,
        )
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
    note_seen(state, holder, ids.iter().map(String::as_str));
}

/// R5865300, R7599000: append each id not yet marked in `holder`'s hand, in order, keeping `None` when empty.
pub(crate) fn note_seen<'a>(state: &mut GameState, holder: PlayerId, ids: impl IntoIterator<Item = &'a str>) {
    let mut held = state.players[holder]
        .revealed_hand_cards
        .take()
        .unwrap_or_default();
    for id in ids {
        if !held.iter().any(|seen| seen == id) {
            held.push(id.to_string());
        }
    }
    state.players[holder].revealed_hand_cards = (!held.is_empty()).then_some(held);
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

/// R7599000: mark these cards of `viewer`'s opponent's hand as seen by `viewer`; an id not in that hand is
/// skipped. A prompt the engine answers for `viewer` (off turn, R5710000; an AI's playout of the turn, R44) or a
/// finished game marks nothing.
pub fn mark_seen<'a>(state: &mut GameState, viewer: PlayerId, ids: impl IntoIterator<Item = &'a str>) {
    if state.result.is_some()
        || crate::prompts::asked_off_turn(state, viewer)
        || state.players[viewer].ai_turn
    {
        return;
    }
    let holder = opponent_of(viewer);
    let in_hand: Vec<&str> = ids
        .into_iter()
        .filter(|id| state.players[holder].hand.iter().any(|card| card.id == *id))
        .collect();
    note_seen(state, holder, in_hand);
}

/// R7599000: an open prompt marks each card of the other seat's hand it offers its chooser.
pub fn mark_offered(state: &mut GameState, pending: &PendingChoice) {
    let offered: Vec<String> = pending
        .options
        .iter()
        .filter_map(|option| match &option.selection {
            Selection::Instance { instance_id } => Some(instance_id.clone()),
            _ => None,
        })
        .collect();
    mark_seen(state, pending.player_id, offered.iter().map(String::as_str));
}

/// R7599000: a prompt naming every card of `holder`'s hand (Mind Melt's Radiant cost groups) marks them all,
/// once it is open, for a chooser on the other seat.
pub fn mark_hand_shown(state: &mut GameState, holder: PlayerId) {
    let Some(chooser) = state.pending.as_ref().map(|pending| pending.player_id) else {
        return;
    };
    if chooser != opponent_of(holder) {
        return;
    }
    let ids: Vec<String> = state.players[holder]
        .hand
        .iter()
        .map(|card| card.id.clone())
        .collect();
    mark_seen(state, chooser, ids.iter().map(String::as_str));
}

/// R7599000: a hand revealed whole (R4592003) leaves each card in it seen once the reveal ends. Run as each
/// resolution settles, so a card drawn and gone within one settle is never marked.
pub fn mark_revealed_hands(state: &mut GameState) {
    if state.result.is_some() {
        return;
    }
    for viewer in crate::wire::PLAYER_IDS {
        let holder = opponent_of(viewer);
        if !state.players[holder].hand.is_empty() && hand_revealed_to(state, holder, viewer) {
            reveal_hand_now(state, holder);
        }
    }
}

/// R7599000: whether `instance_id` is marked seen in `holder`'s hand, for a move that keeps the card's place.
pub fn is_marked(state: &GameState, holder: PlayerId, instance_id: &str) -> bool {
    state.players[holder]
        .revealed_hand_cards
        .as_ref()
        .is_some_and(|ids| ids.iter().any(|id| id == instance_id))
}

/// R7599000: mark `instance_id` in `holder`'s hand again, where a move kept its place (a refused summon put
/// back, R4990000) or a Transform replaced it there.
pub fn remark(state: &mut GameState, holder: PlayerId, instance_id: &str) {
    note_seen(state, holder, [instance_id]);
}

/// R7599000: both hands changed holders whole (IA #48 Ego Death): no card is seen where it now sits.
pub fn forget_both(state: &mut GameState) {
    for player in crate::wire::PLAYER_IDS {
        state.players[player].revealed_hand_cards = None;
    }
}
