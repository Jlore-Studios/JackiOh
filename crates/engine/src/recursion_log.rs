//! The recursion log (R4589000–R4589001, R4589004): what an Infinite Assault Recursion game remembers of
//! plays and deaths, for IA #99 to #120.
//!
//! `RecursionLog`, per player beside `game_log`: `played`, every face-up play (casts count, R70; countered,
//! R448, and face-down, R451, never) as a `FaceUpPlay`, and `deaths`, the Units that died under that player
//! (R172's controller, tokens included) with face (R4577002) and player-turn.
//!
//! Kept only while the game holds an Infinite Assault card (`kept`), (R5237013) one tagged
//! `RECURSION_LOG_TAGS`, or (R7087000) a Call to Chaos whose table casts those (`casts_log_readers`); no
//! recorded game holds one, so no recorded hash moves (D14, R768). Not gated on `set_is_open`, never true for
//! a single-player set. Public facts only, so no view redacts it. Read also for R4592000, R4594005 and
//! R4594009.

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::state::{CardInstance, GameState, PlayRecord};
use crate::wire::{CardType, GameEvent, PlayerId, Tag};
use crate::zones::TokenFace;

/// R4589001: "since your last turn" spans this player-turn and the one before (`config`, CLAUDE.md rule 9).
pub use crate::config::SINCE_LAST_TURN;

/// R4589000: one death: what, on which face (R4577002), on which player-turn.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct DeathRecord {
    pub def_id: String,
    pub radiant: bool,
    pub turn: i32,
    /// R8817000: a token's summoned face, for a copy of it; out of every hash.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub token_face: Option<TokenFace>,
}

/// R4589000, R4592000: one face-up play: what, face, type, Chinese (R1300), player-turn.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct FaceUpPlay {
    pub def_id: String,
    pub radiant: bool,
    #[serde(rename = "type")]
    pub type_: CardType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub chinese: Option<bool>,
    /// R8973000: the numbers printed on the played card (`CardInstance.stamped`), which a copy of it keeps.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub stamped: Option<IndexMap<String, i32>>,
    pub turn: i32,
}

/// R4589000: a player's per-game recursion record (`PlayerState.recursion`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct RecursionLog {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub played: Vec<FaceUpPlay>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deaths: Vec<DeathRecord>,
}

/// R4589000: once either log is `Some` or an Infinite Assault card is anywhere (D14). R5237013: or a
/// `RECURSION_LOG_TAGS` card (Plagiarized). R7087000: or a Call to Chaos whose table casts those
/// (`casts_log_readers`), so a card it casts mid-game reads the whole game.
pub fn kept(state: &GameState) -> bool {
    if state.players.p1.recursion.is_some() || state.players.p2.recursion.is_some() {
        return true;
    }
    crate::state::every_instance(state).any(|card| keeps_log(state, card))
}

/// Whether `card` alone has the log kept (`kept`).
pub fn keeps_log(state: &GameState, card: &CardInstance) -> bool {
    // R5237013: so a Plagiarized reprint (FV4) of a Recursion card reads the log with no Assault card.
    crate::catalog::find_def(Some(state), &card.def_id).is_some_and(|def| {
        crate::config::RECURSION_LOG_SETS.contains(&def.set)
            || def
                .tags
                .iter()
                .any(|tag| crate::config::RECURSION_LOG_TAGS.contains(tag))
            // R7087000: the tag first (R5698000: it marks every chaos table), so the registry is read
            // only for a Call to Chaos; through it a fold reads its kept script's table (R767000).
            || (def.tags.contains(&Tag::CallToChaos)
                && crate::subsystems::chaos_table_of(&card.def_id).is_some_and(casts_log_readers))
    })
}

/// R7087000: whether a Call to Chaos table holds an entry that casts `RECURSION_LOG_TAGS` cards
/// (`RECURSION_LOG_CHAOS_ENTRIES`, by `ChaosEffectDef.name`); `kept` and the cards' cross-test both ask it.
pub fn casts_log_readers(table: &[crate::subsystems::ChaosEffectDef]) -> bool {
    table
        .iter()
        .any(|entry| crate::config::RECURSION_LOG_CHAOS_ENTRIES.contains(&entry.name))
}

/// R5237002, R5237005: keep `PlayerState.last_float` and `cardPlayed.fromHand` while an `FVH_KEPT_SET`
/// card is anywhere; no recorded game holds one (D14, R768). R7186000: and once either `last_float` is
/// `Some`, so the Float goes on being written after the game's last such card ceases (R11).
pub fn fvh_kept(state: &GameState) -> bool {
    if state.players.p1.last_float.is_some() || state.players.p2.last_float.is_some() {
        return true;
    }
    crate::state::every_instance(state).any(|card| {
        crate::catalog::find_def(Some(state), &card.def_id)
            .is_some_and(|def| def.set == crate::config::FVH_KEPT_SET)
    })
}

/// Opens both sides at once, so the two reads agree.
fn open(state: &mut GameState) {
    if state.players.p1.recursion.is_none() {
        state.players.p1.recursion = Some(RecursionLog::default());
    }
    if state.players.p2.recursion.is_none() {
        state.players.p2.recursion = Some(RecursionLog::default());
    }
}

/// R4589000: log a face-up play (`play_record_of`; R1300's `chinese`, R8973000's `stamped`). No `set_is_open`
/// gate (the Assault's never opens).
pub fn note_play(
    state: &mut GameState,
    player: PlayerId,
    record: &PlayRecord,
    type_: CardType,
    chinese: Option<bool>,
    stamped: Option<IndexMap<String, i32>>,
) {
    if !kept(state) {
        return;
    }
    open(state);
    let turn = state.turn;
    if let Some(log) = state.players[player].recursion.as_mut() {
        log.played.push(FaceUpPlay {
            def_id: record.def_id.clone(),
            radiant: record.radiant,
            type_,
            chinese,
            stamped,
            turn,
        });
    }
}

/// R4589000: log a Unit's death under its controller (R172), from a `Destroyed` (`query::is_unit_death`),
/// with its face.
pub fn note_death(state: &mut GameState, died: &GameEvent) {
    let GameEvent::Destroyed {
        def_id,
        controller,
        radiant,
        token_face,
        ..
    } = died
    else {
        return;
    };
    if !kept(state) {
        return;
    }
    open(state);
    if let Some(log) = state.players[*controller].recursion.as_mut() {
        log.deaths.push(DeathRecord {
            def_id: def_id.clone(),
            radiant: *radiant == Some(true),
            turn: state.turn,
            token_face: *token_face,
        });
    }
}

/// R4589000: every face-up play this game, oldest first.
pub fn played_this_game(state: &GameState, player: PlayerId) -> Vec<FaceUpPlay> {
    state.players[player]
        .recursion
        .as_ref()
        .map(|log| log.played.clone())
        .unwrap_or_default()
}

/// R4592000: the newest `count` face-up plays, oldest first.
pub fn last_plays(state: &GameState, player: PlayerId, count: usize) -> Vec<FaceUpPlay> {
    let plays = played_this_game(state, player);
    let from = plays.len().saturating_sub(count);
    plays[from..].to_vec()
}

/// R4592000: the newest Unit played face-up.
pub fn last_unit_played(state: &GameState, player: PlayerId) -> Option<FaceUpPlay> {
    played_this_game(state, player)
        .into_iter()
        .rev()
        .find(|play| play.type_ == CardType::Unit)
}

/// R5865309 (VG #81.4): the newest Spell or Unit played face-up.
pub fn last_spell_or_unit_played(state: &GameState, player: PlayerId) -> Option<FaceUpPlay> {
    played_this_game(state, player)
        .into_iter()
        .rev()
        .find(|play| matches!(play.type_, CardType::Spell | CardType::Unit))
}

/// R4592000: face-up plays on the previous player-turn.
pub fn plays_last_turn(state: &GameState, player: PlayerId) -> Vec<FaceUpPlay> {
    played_this_game(state, player)
        .into_iter()
        .filter(|play| play.turn == state.turn - 1)
        .collect()
}

/// R9023000: face-up plays this player-turn.
pub fn plays_this_turn(state: &GameState, player: PlayerId) -> Vec<FaceUpPlay> {
    played_this_game(state, player)
        .into_iter()
        .filter(|play| play.turn == state.turn)
        .collect()
}

/// R4594009: distinct Units played, in first-play order.
pub fn units_played_by(state: &GameState, player: PlayerId) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    for play in played_this_game(state, player) {
        if play.type_ == CardType::Unit && !seen.contains(&play.def_id) {
            seen.push(play.def_id);
        }
    }
    seen
}

/// R4589000: every Unit that died under `player`, oldest first.
pub fn deaths_this_game(state: &GameState, player: PlayerId) -> Vec<DeathRecord> {
    state.players[player]
        .recursion
        .as_ref()
        .map(|log| log.deaths.clone())
        .unwrap_or_default()
}

/// R4589001: deaths this player-turn.
pub fn deaths_this_turn(state: &GameState, player: PlayerId) -> Vec<DeathRecord> {
    deaths_this_game(state, player)
        .into_iter()
        .filter(|death| death.turn == state.turn)
        .collect()
}

/// R4589001: deaths this player-turn or the one before.
pub fn deaths_since_last_turn(state: &GameState, player: PlayerId) -> Vec<DeathRecord> {
    deaths_this_game(state, player)
        .into_iter()
        .filter(|death| death.turn >= state.turn - SINCE_LAST_TURN)
        .collect()
}

/// R4589004: returned through Reborn (`reborn_spent`, or a kept Reborn's marker, R4589003); `Summoned.via`
/// never reaches a trigger (R2783001).
pub fn returned_by_reborn(card: &CardInstance) -> bool {
    card.reborn_spent == Some(true) || card.memory.contains_key(crate::state_check::REBORN_KEPT_KEY)
}
