//! Bind (R9686000, R9686001; §6.3): a hand card its holder can't play for N of their turns, the one it is
//! Bound on included if it is theirs. The count rides the card as an enchantment (`Enchantment::Bind`), so the
//! view, the client's chains and the AI all read one number. It ends as the card leaves the hand.

use crate::script::EngineSink;
use crate::state::{CardInstance, find_instance_mut};
use crate::wire::{Enchantment, PlayerId};

/// R9686000: why a Bound card is refused.
pub const BOUND_REASON: &str = "this card is Bound: it can't be played yet";

/// R9686000: its holder's turns a card is still Bound for, the present one included; `None` when it is free.
pub fn bound_turns(card: &CardInstance) -> Option<i32> {
    crate::enchantments::enchantments_of(card)
        .iter()
        .filter_map(|entry| match entry {
            Enchantment::Bind { turns } => Some(*turns),
            _ => None,
        })
        .max()
}

/// R9686001: free a card.
pub fn unbind(card: &mut CardInstance) {
    let Some(held) = card.enchantments.as_mut() else {
        return;
    };
    held.retain(|entry| !matches!(entry, Enchantment::Bind { .. }));
    if held.is_empty() {
        card.enchantments = None;
    }
}

/// R9686001: the end of `player`'s turn counts each of their hand's Binds down, freeing a card at 0.
pub fn count_down_binds(sink: &mut EngineSink<'_>, player: PlayerId) {
    let bound: Vec<(String, i32)> = sink.state.players[player]
        .hand
        .iter()
        .filter_map(|card| bound_turns(card).map(|turns| (card.id.clone(), turns)))
        .collect();
    for (id, turns) in bound {
        let Some(card) = find_instance_mut(sink.state, &id) else {
            continue;
        };
        unbind(card);
        if turns > 1 {
            crate::enchantments::add_enchantment(card, &Enchantment::Bind { turns: turns - 1 });
        }
    }
}
