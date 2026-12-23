//! Unlucky outcomes (R5865402): luck-based rolls kept off their best, counted and cued only in a game
//! that counts them (D14).

use crate::script::{Effect, EngineSink};
use crate::state::{CardInstance, GameState};
use crate::wire::{GameEvent, PlayerId};

/// Whether the game counts Unlucky outcomes: once one is counted, or while a card in it counts them in hand.
pub fn counted(state: &GameState) -> bool {
    state.players.p1.unlucky.is_some()
        || state.players.p2.unlucky.is_some()
        || crate::heroic::game_counts_unlucky(state)
}

/// The player's Unlucky outcomes this game.
pub fn unlucky_count(state: &GameState, player: PlayerId) -> i32 {
    state.players[player].unlucky.unwrap_or(0)
}

/// One Unlucky outcome of `player`'s, by `source`: counted, on their counting hand cards too, and cued.
pub(crate) fn note_unlucky(sink: &mut EngineSink<'_>, player: PlayerId, source: Option<&CardInstance>) {
    if !counted(sink.state) {
        return;
    }
    let count = unlucky_count(sink.state, player) + 1;
    sink.state.players[player].unlucky = Some(count);
    crate::heroic::count_unlucky_in_hand(sink.state, player);
    let (instance_id, def_id) =
        source.map_or_else(Default::default, |card| (card.id.clone(), card.def_id.clone()));
    crate::heroic::push_cue(
        sink,
        GameEvent::Unlucky {
            player,
            instance_id,
            def_id,
            count,
        },
    );
}

/// R8907000: one failed chance roll. A standing count does not open its gate, or replays from before #8907
/// would count it (R767000).
pub(crate) fn note_failed_roll_of(
    sink: &mut EngineSink<'_>,
    player: PlayerId,
    source: Option<&CardInstance>,
) {
    if crate::heroic::game_counts_failed_rolls(sink.state) {
        note_unlucky(sink, player, source);
    }
}

/// R8907000: for a hook whose chance roll failed, first in its list, counted or not, so a paused list rebuilds
/// alike (R113).
pub fn note_failed_roll() -> Effect {
    Effect::new("noteFailedRoll", |ctx| {
        let card = ctx.live_self().cloned();
        let player = ctx.controller;
        note_failed_roll_of(&mut ctx.sink, player, card.as_ref());
    })
}
