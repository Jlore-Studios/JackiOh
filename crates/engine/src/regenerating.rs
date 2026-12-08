//! The Regenerating Deck (docs/vainglorious-sovereigns-set.md VS3; R6063005, R6063006): a seat whose handicap
//! sets `regeneratingDeck` keeps its starting cards in its library. `PlayerState.regenerating` records each
//! starting card as dealt and names the copy standing for it; whenever that copy leaves the library by any
//! means, `regenerate` shuffles a fresh one in, so the library never empties and the seat never fatigues
//! (§2.4, R3). The copies are immutable there: a steal or library swap refuses them, an Immutable-honouring
//! verb skips them (`layers::is_immutable`) and `settle`, run after every effect, undoes any other change.
//!
//! Every library removal funnels here: `zones::move_to_zone` and `zones::remove_from_any_zone` call
//! `regenerate` once the card is out, and `take_from_library` is the one direct removal by index;
//! `crates/tools/tests/acceptance.rs` fails on a removal from a library anywhere else, and `settle` is the
//! backstop behind both.

use crate::config::LIBRARY_CAP;
use crate::rng::Rng;
use crate::state::{CardInstance, GameState};
use crate::wire::{PLAYER_IDS, PlayerId, Zone};

/// R6063005: the seed suffix of the stream a fresh copy's place is drawn from, keyed by its number, so the
/// match's rng never moves and no other game's hash does (as R223's numbering stream).
pub const REGENERATION_STREAM: &str = ":regeneration";

/// R6063005: at the game's creation (`state::create_game`), after the deck marks' Buffs (R2702000): each
/// regenerating seat's library as dealt, each card standing for itself.
pub(crate) fn arm(state: &mut GameState) {
    for player in PLAYER_IDS {
        let side = &mut state.players[player];
        if side
            .handicap
            .is_some_and(|handicap| handicap.regenerating_deck == Some(true))
        {
            side.regenerating = Some(side.library.clone());
        }
    }
}

/// R6063005: whether `player`'s library regenerates.
pub fn regenerates(state: &GameState, player: PlayerId) -> bool {
    state.players[player].regenerating.is_some()
}

/// R6063006: whether `instance_id` is the copy standing for a starting card in its owner's regenerating
/// library, and so immutable there; a card shuffled in later is not.
pub fn is_regenerating_copy(state: &GameState, instance_id: &str) -> bool {
    PLAYER_IDS.into_iter().any(|player| {
        let side = &state.players[player];
        side.regenerating
            .as_ref()
            .is_some_and(|starting| starting.iter().any(|card| card.id == instance_id))
            && side.library.iter().any(|card| card.id == instance_id)
    })
}

/// R6063005: the card at `index` of `player`'s library taken out, the library regenerating behind it: the one
/// direct removal from a library by index (a draw, a steal's draw), so no path can miss `regenerate`.
pub fn take_from_library(state: &mut GameState, player: PlayerId, index: usize) -> Option<CardInstance> {
    if index >= state.players[player].library.len() {
        return None;
    }
    let card = state.players[player].library.remove(index);
    regenerate(state, player);
    Some(card)
}

/// R6063005: each starting card of `player`'s regenerating library whose copy is no longer in it gets a fresh
/// one: the card as dealt under the next number, shuffled in at a place `REGENERATION_STREAM` draws, silently
/// (nobody reads a library, R177; its count holds). A full library (R80's LIBRARY_CAP) waits for room.
pub fn regenerate(state: &mut GameState, player: PlayerId) {
    let Some(starting) = state.players[player].regenerating.as_ref() else {
        return;
    };
    let library = &state.players[player].library;
    let missing: Vec<usize> = starting
        .iter()
        .enumerate()
        .filter(|(_, card)| !library.iter().any(|held| held.id == card.id))
        .map(|(at, _)| at)
        .collect();
    for at in missing {
        let len = state.players[player].library.len();
        if i32::try_from(len).unwrap_or(i32::MAX) >= LIBRARY_CAP {
            return;
        }
        let number = state.next_id;
        state.next_id += 1;
        let id = format!("c{number}");
        let stream = format!("{}{REGENERATION_STREAM}:{number}", state.seed);
        let place = Rng::new(&stream, 0).int(i32::try_from(len).unwrap_or(i32::MAX).saturating_add(1));
        let side = &mut state.players[player];
        let Some(record) = side
            .regenerating
            .as_mut()
            .and_then(|starting| starting.get_mut(at))
        else {
            continue;
        };
        record.id = id;
        let mut fresh = record.clone();
        fresh.zone = Zone::Library { player };
        let place = usize::try_from(place).unwrap_or(0).min(len);
        side.library.insert(place, fresh);
    }
}

/// R6063006: each starting card's copy in `player`'s regenerating library back as dealt, keeping its id, its
/// zone and what anyone was shown of it (`known_as`, `shownToOpponent`, `revealed`) and its memory: whatever
/// an effect changed on it there is undone.
fn restore(state: &mut GameState, player: PlayerId) {
    let side = &mut state.players[player];
    let Some(starting) = side.regenerating.as_ref() else {
        return;
    };
    for card in side.library.iter_mut() {
        let Some(record) = starting.iter().find(|record| record.id == card.id) else {
            continue;
        };
        let mut dealt = record.clone();
        dealt.zone = card.zone.clone();
        dealt.known_as = card.known_as.take();
        dealt.shown_to_opponent = card.shown_to_opponent.take();
        dealt.revealed = card.revealed.take();
        dealt.memory = std::mem::take(&mut card.memory);
        *card = dealt;
    }
}

/// R6063005, R6063006: after every effect (`resolve::apply_effects`): each regenerating library refilled and
/// its starting cards' copies restored. A game without one returns at once.
pub fn settle(state: &mut GameState) {
    for player in PLAYER_IDS {
        if regenerates(state, player) {
            regenerate(state, player);
            restore(state, player);
        }
    }
}
