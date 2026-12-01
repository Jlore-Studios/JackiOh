//! What a player may know of their own library (SPEC §10.8, R310–R312): the cards left, never their order
//! (§9.1), only as shown.
//!
//! - R310: a multiset by definition and face with counts, sorted by printed cost (R65's `query_cost`), name,
//!   id, base first; no instance id, position, live cost or rolled power.
//! - R311: the list reads each card's `knownAs`, never the card, so a change inside a library
//!   (#28, #42, #95, #98) shows nothing.
//! - R312: an unrecorded card is unknown until it leaves (#87; #83, R177; #51): less than the owner knows,
//!   never more.
//!
//! Recorded where a card goes in openly (`state::create_game`, `setup::finish_mulligan`,
//! `draw::shuffle_into_library`); a missed path shows a card back. R433: a DEALT deck (All Random's, R258;
//! practice's) gets none from `create_game` (`CreateGameOptions.dealt`).

use std::cmp::Ordering;

use indexmap::IndexMap;

use crate::catalog::{def_of, query_cost};
use crate::state::{CardInstance, GameState, KnownAs};
use crate::wire::{LibraryEntryView, LibraryView, PlayerId};

/// R311: record what the owner was shown of a card going in openly.
pub fn show_to_owner(card: &mut CardInstance) {
    card.known_as = Some(KnownAs {
        def_id: card.def_id.clone(),
        radiant: card.radiant,
    });
}

/// R312: never shown (a library that changed hands, #87).
pub fn hide_from_owner(card: &mut CardInstance) {
    card.known_as = None;
}

/// UTF-16 code-unit order, the same in every runtime (not `localeCompare` or UTF-8 bytes).
fn compare_text(a: &str, b: &str) -> Ordering {
    if a == b {
        return Ordering::Equal;
    }
    a.encode_utf16().cmp(b.encode_utf16())
}

/// R310: cost (R65), name, id, base first: nothing about position.
fn compare_entries(state: &GameState, a: &LibraryEntryView, b: &LibraryEntryView) -> Ordering {
    if a.def_id != b.def_id {
        let left = def_of(Some(state), &a.def_id);
        let right = def_of(Some(state), &b.def_id);
        let by_cost = query_cost(left) - query_cost(right);
        if by_cost != 0 {
            return by_cost.cmp(&0);
        }
        let by_name = compare_text(&left.name, &right.name);
        if by_name != Ordering::Equal {
            return by_name;
        }
        return compare_text(&a.def_id, &b.def_id);
    }
    a.radiant.cmp(&b.radiant).then(a.created.cmp(&b.created))
}

/// R310–R312: `player`'s own library as they may know it.
pub fn own_library_view(state: &GameState, player: PlayerId) -> LibraryView {
    let mut counts: IndexMap<String, LibraryEntryView> = IndexMap::new();
    let mut unknown: i32 = 0;
    for card in &state.players[player].library {
        let Some(known) = &card.known_as else {
            unknown += 1;
            continue;
        };
        // MD-B6, R943: a known Created card is marked, grouping apart.
        let created = if card.created == Some(true) {
            Some(true)
        } else {
            None
        };
        let key = format!(
            "{}:{}:{}",
            if known.radiant { "R" } else { "B" },
            if created == Some(true) { "C" } else { "-" },
            known.def_id
        );
        match counts.get_mut(&key) {
            Some(entry) => entry.count += 1,
            None => {
                counts.insert(
                    key,
                    LibraryEntryView {
                        def_id: known.def_id.clone(),
                        radiant: known.radiant,
                        count: 1,
                        created,
                    },
                );
            }
        }
    }
    let mut cards: Vec<LibraryEntryView> = counts.into_values().collect();
    cards.sort_by(|a, b| compare_entries(state, a, b));
    LibraryView { cards, unknown }
}
