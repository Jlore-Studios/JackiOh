//! Temporary (R637): a card discarded from its owner's hand at the end of their turn; a card keyword, not
//! temporary mana (§2.3).
//!
//! It prints or is granted (`card_keywords`; a Vanilla keeps only a granted one, §10.4). Cleanup (`turn.rs`)
//! runs after every end-of-turn step, so those may use the card first; the discard is real (§6.3,
//! `end_of_turn_cleanup_settle`).
//!
//! R2179001: Temporary X counts ends of turn in hand down to a discard at 0 (plain is 1); the count rides
//! `CardInstance.temporary` and stands in for the number in the view.

use crate::layers::card_keywords;
use crate::script::EngineSink;
use crate::state::{CardInstance, GameState, find_instance_mut};
use crate::wire::{Keyword, KeywordKind, PlayerId, has_keyword};

/// R637: discarded at its owner's end of turn.
pub fn is_temporary_card(state: &GameState, card: &CardInstance) -> bool {
    has_keyword(&card_keywords(state, card), KeywordKind::Temporary)
}

/// R2179001: the largest Temporary number in `keywords` (plain counts 1), or `None`.
pub fn temporary_number(keywords: &[Keyword]) -> Option<i32> {
    keywords
        .iter()
        .filter_map(|keyword| match keyword {
            Keyword::Temporary { n } => Some(n.unwrap_or(1)),
            _ => None,
        })
        .max()
}

/// R2179001: `keywords` with one Temporary entry: the stored count if counted down, else the largest.
pub fn with_temporary_count(keywords: &[Keyword], instance: &CardInstance) -> Vec<Keyword> {
    let Some(most) = temporary_number(keywords) else {
        return keywords.to_vec();
    };
    let merged = match instance.temporary {
        Some(left) => Keyword::Temporary { n: Some(left) },
        None => keywords
            .iter()
            .find(|keyword| matches!(keyword, Keyword::Temporary { n } if n.unwrap_or(1) == most))
            .cloned()
            .unwrap_or(Keyword::TEMPORARY),
    };
    let mut out: Vec<Keyword> = Vec::with_capacity(keywords.len());
    let mut placed = false;
    for keyword in keywords {
        if keyword.kind() != KeywordKind::Temporary {
            out.push(keyword.clone());
        } else if !placed {
            out.push(merged.clone());
            placed = true;
        }
    }
    out
}

/// R637, R2179001: count down `player`'s Temporary hand cards in order, discarding those at 0; no rng.
pub fn discard_temporary_cards(sink: &mut EngineSink<'_>, player: PlayerId) {
    // A snapshot, as discards splice the hand.
    let hand: Vec<CardInstance> = sink.state.players[player].hand.clone();
    for card in &hand {
        let Some(count) = temporary_number(&card_keywords(sink.state, card)) else {
            continue;
        };
        let left = count - 1;
        if left <= 0 {
            crate::effects::move_::discard_by_temporary(sink, card);
        } else if let Some(live) = find_instance_mut(sink.state, &card.id) {
            live.temporary = Some(left);
        }
    }
}
