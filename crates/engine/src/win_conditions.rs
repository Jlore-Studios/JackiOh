//! Alternative win conditions (SPEC §2.5, ME-WIN, R848–R850), vote removal (#1843, R1843000, R1843001)
//! and fleeing (R1843002), at the state check's game-end point.
//!
//! After `hero_check`, once the board settles (Meditative #8, #20): a hero at 0 loses, then a full
//! tally removes, then a held win wins; two winners draw. A fleer holding another win wins by it.

use crate::config::VOTE_TALLY_SIZE;
use crate::game_over::{end_game, end_game_won_by};
use crate::layers::unit_view;
use crate::script::EngineSink;
use crate::state::{AltWinCondition, GameState, ModifierKind, VoteTally};
use crate::wire::{
    Ballot, FleeOpponent, GameEvent, GameOverReason, PLAYER_IDS, PlayerId, Winner, opponent_of,
};
use crate::zones::active_units_of;

/// R848: whether the threshold is met now.
pub fn condition_met(
    state: &GameState,
    player: PlayerId,
    condition: AltWinCondition,
    threshold: i32,
) -> bool {
    match condition {
        AltWinCondition::Health => state.players[player].hero.health >= threshold,
        AltWinCondition::Graveyard => state.players[player].graveyard.len() as i32 >= threshold,
        AltWinCondition::Board => {
            let (attack, health) = board_totals(state, player);
            attack >= threshold && health >= threshold
        }
    }
}

/// R849: acting Units' total attack and current health (no dormant ones, R13), via §10.4 layers.
pub fn board_totals(state: &GameState, player: PlayerId) -> (i32, i32) {
    let mut attack = 0;
    let mut health = 0;
    for unit in active_units_of(state, player) {
        let view = unit_view(state, unit);
        attack += view.attack;
        health += view.health;
    }
    (attack, health)
}

/// A held win, in claim order (R1843002): effect, alternative condition, flight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Claim {
    WonByEffect,
    AltWin,
    Fled(FleeOpponent),
}

fn claim_of(state: &GameState, player: PlayerId) -> Option<Claim> {
    let claim = own_claim_of(state, player)?;
    // R2201000: no claim ends the game as an undefeatable seat's loss; a flight makes it a draw (R1843004).
    if crate::state::can_lose(state, opponent_of(player)) {
        return Some(claim);
    }
    match claim {
        Claim::WonByEffect | Claim::AltWin => None,
        Claim::Fled(_) => Some(Claim::Fled(FleeOpponent::Draw)),
    }
}

fn own_claim_of(state: &GameState, player: PlayerId) -> Option<Claim> {
    let side = &state.players[player];
    if side.won_by_effect == Some(true) {
        return Some(Claim::WonByEffect);
    }
    let met = side.mods.iter().any(|modifier| match &modifier.kind {
        ModifierKind::AltWin { condition, threshold } => condition_met(state, player, *condition, *threshold),
        _ => false,
    });
    if met {
        return Some(Claim::AltWin);
    }
    side.fled.map(Claim::Fled)
}

/// R7053001: a held win's claim, keying `GameState::win_cards`.
pub enum ClaimKey {
    /// `player`'s won-by-effect flag (`win_game`, a carried win).
    WonByEffect(PlayerId),
    /// An `AltWin` modifier, by its id.
    AltWin(String),
    /// `player`'s flight.
    Fled(PlayerId),
}

impl ClaimKey {
    fn text(&self) -> String {
        match self {
            ClaimKey::WonByEffect(player) => format!("wonByEffect:{}", player.as_str()),
            ClaimKey::AltWin(modifier_id) => modifier_id.clone(),
            ClaimKey::Fled(player) => format!("fled:{}", player.as_str()),
        }
    }
}

/// R7053001: `card` holds the claim `key`; the record is the game record's alone (no rule reads it). Its
/// callers record a claim only as it is taken, so one still held keeps its first card.
pub fn record_win_card(state: &mut GameState, key: ClaimKey, card: Option<String>) {
    if let Some(card) = card {
        state.win_cards.insert(key.text(), card);
    }
}

/// R7053001: the card behind `player`'s ending claim, in `own_claim_of`'s order: the effect, the first met
/// `AltWin` in `mods` order, the flight.
fn claim_card(state: &GameState, player: PlayerId, claim: Claim) -> Option<String> {
    let key = match claim {
        Claim::WonByEffect => ClaimKey::WonByEffect(player),
        Claim::AltWin => {
            let modifier = state.players[player]
                .mods
                .iter()
                .find(|modifier| match &modifier.kind {
                    ModifierKind::AltWin { condition, threshold } => {
                        condition_met(state, player, *condition, *threshold)
                    }
                    _ => false,
                })?;
            ClaimKey::AltWin(modifier.id.clone())
        }
        Claim::Fled(_) => ClaimKey::Fled(player),
    };
    state.win_cards.get(&key.text()).cloned()
}

/// R848: a held condition's badge, with its progress.
pub fn alt_win_label(
    state: &GameState,
    player: PlayerId,
    condition: AltWinCondition,
    threshold: i32,
) -> String {
    match condition {
        AltWinCondition::Health => {
            let now = state.players[player].hero.health;
            format!("You win at {threshold} hero Health ({now}/{threshold})")
        }
        AltWinCondition::Graveyard => {
            let now = state.players[player].graveyard.len() as i32;
            format!("You win at {threshold} cards in your graveyard ({now}/{threshold})")
        }
        AltWinCondition::Board => {
            let (attack, health) = board_totals(state, player);
            format!(
                "You win at {threshold} Attack and {threshold} Health on your Units ({attack}/{threshold}, {health}/{threshold})"
            )
        }
    }
}

/// R850: the game-end point, after the hero check; tallies first (R1843001), as a removal is a loss
/// and losses precede held wins. Two holders draw: `Fled` if both only fled (R1843002), else `AltWin`.
pub fn win_check(sink: &mut EngineSink<'_>) -> bool {
    if vote_check(sink) {
        return true;
    }
    let claims: Vec<(PlayerId, Claim)> = PLAYER_IDS
        .into_iter()
        .filter_map(|player| claim_of(sink.state, player).map(|claim| (player, claim)))
        .collect();
    match claims.as_slice() {
        [] => false,
        [(winner, claim)] => {
            let (winner, claim) = (*winner, *claim);
            let reason = match claim {
                Claim::WonByEffect => GameOverReason::WonByEffect,
                Claim::AltWin => GameOverReason::AltWin,
                Claim::Fled(opponent) => {
                    sink.events.push(GameEvent::Fled {
                        player: winner,
                        opponent,
                    });
                    match opponent {
                        FleeOpponent::Draw => GameOverReason::Fled,
                        FleeOpponent::Loss => GameOverReason::FledDecisive,
                    }
                }
            };
            // R7053001: a single holder's win names its card; a draw between two names none.
            let won_by = claim_card(sink.state, winner, claim);
            end_game_won_by(sink, winner, reason, won_by);
            true
        }
        _ => {
            let fleers: Vec<(PlayerId, FleeOpponent)> = claims
                .iter()
                .filter_map(|(player, claim)| match claim {
                    Claim::Fled(opponent) => Some((*player, *opponent)),
                    _ => None,
                })
                .collect();
            let reason = if fleers.len() == claims.len() {
                for (player, opponent) in fleers {
                    sink.events.push(GameEvent::Fled { player, opponent });
                }
                GameOverReason::Fled
            } else {
                GameOverReason::AltWin
            };
            end_game(sink, Winner::Draw, reason);
            true
        }
    }
}

/// R1843000: whether `player`'s tally is full this turn.
pub fn voted_out(state: &GameState, player: PlayerId) -> bool {
    state.players[player]
        .votes
        .as_ref()
        .is_some_and(|tally| tally.turn == state.turn && tally.ballots.len() as i32 >= VOTE_TALLY_SIZE)
}

/// R1843000: a vote to remove `player` (`effects::vote_out`); a stale turn's tally restarts, and a
/// definition that voted this turn adds nothing.
pub fn cast_vote(sink: &mut EngineSink<'_>, player: PlayerId, ballot: Ballot) {
    if sink.state.result.is_some() {
        return;
    }
    let turn = sink.state.turn;
    let tally = sink.state.players[player].votes.get_or_insert_with(|| VoteTally {
        turn,
        ballots: Vec::new(),
    });
    if tally.turn != turn {
        *tally = VoteTally {
            turn,
            ballots: Vec::new(),
        };
    }
    if tally.ballots.iter().any(|cast| cast.def_id == ballot.def_id) {
        return;
    }
    tally.ballots.push(ballot.clone());
    let votes = tally.ballots.len() as i32;
    sink.events.push(GameEvent::VoteCast {
        player,
        instance_id: ballot.instance_id,
        def_id: ballot.def_id,
        votes,
        needed: VOTE_TALLY_SIZE,
    });
}

/// R1843000, R1843001: a full tally removes its player, the other's win; both full, a draw.
fn vote_check(sink: &mut EngineSink<'_>) -> bool {
    let out: Vec<PlayerId> = PLAYER_IDS
        .into_iter()
        .filter(|player| voted_out(sink.state, *player))
        // R2201000: never a seat that cannot lose.
        .filter(|player| crate::state::can_lose(sink.state, *player))
        .collect();
    if out.is_empty() {
        return false;
    }
    for player in &out {
        let ballots = sink.state.players[*player]
            .votes
            .as_ref()
            .map(|tally| tally.ballots.clone())
            .unwrap_or_default();
        sink.events.push(GameEvent::VotedOut {
            player: *player,
            ballots,
        });
    }
    match out.as_slice() {
        [removed] => end_game(sink, opponent_of(*removed), GameOverReason::VotedOut),
        _ => end_game(sink, Winner::Draw, GameOverReason::BothVotedOut),
    }
    true
}
