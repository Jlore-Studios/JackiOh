//! The Regenerating Deck (VS3; R6063005, R6063006). `PlayerState.regenerating` records each starting card
//! as dealt; a removal from the library refills it (`zones::move_to_zone`, `remove_from_any_zone`,
//! `take_from_library`, held there by `acceptance.rs`), and `settle` is the backstop.

use crate::config::LIBRARY_CAP;
use crate::rng::Rng;
use crate::state::{CardInstance, GameState};
use crate::wire::{PLAYER_IDS, PlayerId, Zone};

/// R6063005: the seed suffix a fresh copy's place is drawn from, so the match rng never moves (as R223).
pub const REGENERATION_STREAM: &str = ":regeneration";

/// R6063005: at `create_game`, after the deck marks (R2702000): each regenerating library as dealt.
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

/// R6063006: whether `instance_id` is a starting card's copy in its regenerating library (immutable there).
pub fn is_regenerating_copy(state: &GameState, instance_id: &str) -> bool {
    PLAYER_IDS.into_iter().any(|player| {
        let side = &state.players[player];
        side.regenerating
            .as_ref()
            .is_some_and(|starting| starting.iter().any(|card| card.id == instance_id))
            && side.library.iter().any(|card| card.id == instance_id)
    })
}

/// R6063005: the library's card at `index` taken out, the library refilled.
pub fn take_from_library(state: &mut GameState, player: PlayerId, index: usize) -> Option<CardInstance> {
    if index >= state.players[player].library.len() {
        return None;
    }
    let card = state.players[player].library.remove(index);
    regenerate(state, player);
    Some(card)
}

/// R6063005: a fresh copy, as dealt under the next number, for each starting card missing from the library,
/// silently; a full library (R80) waits.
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

/// R6063006: each starting card's copy back as dealt, keeping its zone, what was shown of it and its memory.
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

/// R6063005, R6063006: after every effect and in the state check: refill, then restore.
pub fn settle(state: &mut GameState) {
    for player in PLAYER_IDS {
        if regenerates(state, player) {
            regenerate(state, player);
            restore(state, player);
        }
    }
}
