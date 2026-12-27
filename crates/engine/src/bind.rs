//! Bind (R9686000, R9686001; §6.3): a hand card its holder can't play for N of their turns. The count is an
//! enchantment (`Enchantment::Bind`) and ends as the card leaves the hand.

use crate::script::EngineSink;
use crate::state::{CardInstance, find_instance_mut};
use crate::wire::{Enchantment, PlayerId};

pub const BOUND_REASON: &str = "this card is Bound: it can't be played yet";

/// R9686000: its holder's turns a card is still Bound for, this one included.
pub fn bound_turns(card: &CardInstance) -> Option<i32> {
    crate::enchantments::enchantments_of(card)
        .iter()
        .filter_map(|entry| match entry {
            Enchantment::Bind { turns } => Some(*turns),
            _ => None,
        })
        .max()
}

pub fn unbind(card: &mut CardInstance) {
    let Some(held) = card.enchantments.as_mut() else {
        return;
    };
    held.retain(|entry| !matches!(entry, Enchantment::Bind { .. }));
    if held.is_empty() {
        card.enchantments = None;
    }
}

/// R9686001: at `player`'s turn's end.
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
