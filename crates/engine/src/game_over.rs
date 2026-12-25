//! The end of a game (SPEC §2.5, R216): every ending goes through `end_game`, giving one shape.

use crate::config::LOSER_DRAWS_REASONS;
use crate::script::EngineSink;
use crate::wire::{GameEvent, GameOverReason, GameResult, PLAYER_IDS, Phase, PlayerId, Winner};

/// §2.5, R216: nothing happens after: open questions (R211, R156) and mulligans (R265) close with it (§10.8);
/// `gameOver` is the action's last event.
pub fn end_game(sink: &mut EngineSink, winner: impl Into<Winner>, reason: GameOverReason) {
    end_game_won_by(sink, winner, reason, None);
}

/// `end_game`, naming the card that won (R7053001).
pub fn end_game_won_by(
    sink: &mut EngineSink,
    winner: impl Into<Winner>,
    reason: GameOverReason,
    won_by: Option<String>,
) {
    // A skirmish is not a game: its host reads who is left standing.
    if crate::skirmish::is_skirmish(sink.state) {
        return;
    }
    let winner: Winner = winner.into();
    let state = &mut *sink.state;
    state.result = Some(GameResult { winner, reason });
    state.phase = Phase::Over;
    state.pending = None;
    state.mulligan = None;
    // R3800003: only an end of turn reads the play count, so a game over inside one keeps its pre-count state
    // and hash (R767000).
    for player in PLAYER_IDS {
        state.players[player].turn_log.played_before_end = None;
    }
    sink.events.push(GameEvent::GameOver {
        winner,
        reason,
        won_by,
    });
}

/// R1843004: how a finished game ended for one seat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeatOutcome {
    Win,
    Draw,
    Loss,
}

/// R1843004: win, draw when no one won, else loss, unless the ending leaves the loser a draw
/// (`LOSER_DRAWS_REASONS`, Stinkyscape #148.1's `fled`). Every reader of a seat's result goes through this.
pub fn seat_outcome(winner: Winner, reason: GameOverReason, player: PlayerId) -> SeatOutcome {
    match winner.player() {
        None => SeatOutcome::Draw,
        Some(won) if won == player => SeatOutcome::Win,
        Some(_) if LOSER_DRAWS_REASONS.contains(&reason) => SeatOutcome::Draw,
        Some(_) => SeatOutcome::Loss,
    }
}

/// `seat_outcome` for a finished game's `result`.
pub fn outcome_for(result: &GameResult, player: PlayerId) -> SeatOutcome {
    seat_outcome(result.winner, result.reason, player)
}
