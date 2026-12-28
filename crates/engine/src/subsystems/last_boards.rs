//! Last boards (docs/classic-sets.md B5 E30; SPEC §8.7 C+ #29 Portal to the Past, §9.3, §10.1, R417, R564):
//! "your last game" is a setup input per seat, frozen by `create_game` (`GameState.last_boards`) from catalog
//! and id alone, so the match folds from its inputs (§9.3, `replay::ReplayInput.last_boards`). The server
//! calls `last_board_for` at game end; no view sends it; the AI keeps its own (R185).

use crate::catalog::{fused_id_specs, is_card, is_digest_id};
// R77's smallest fusion (`FUSE_MIN_INGREDIENTS`).
use crate::config::FUSED_MIN_PARTS;
use crate::preview::is_face_down;
use crate::state::{CardInstance, GameState, LastBoardEntry, LastBoardInput};
use crate::wire::{CardDefs, PLAYER_IDS, PerPlayerOpt, PlayerId, Row};
use crate::zones::{card_at, carried_at, slots_of};

/// R564: rebuildable from the id: a catalog card or a fused id (R179) of such; never a digest (R468).
pub fn rebuildable_from_id(def_id: &str, catalog: &CardDefs) -> bool {
    if catalog.contains_key(def_id) {
        return true;
    }
    if is_digest_id(def_id) {
        return false;
    }
    // No state: `create_game` freezes before the match exists.
    let Some(specs) = fused_id_specs(None, def_id) else {
        return false;
    };
    if specs.len() < FUSED_MIN_PARTS {
        return false;
    }
    specs
        .iter()
        .all(|spec| rebuildable_from_id(&spec.def_id, catalog))
}

/// R417, R564: the kept `lastBoards` per seat as `{ defId, radiant }`, unrebuildable entries dropped.
pub fn freeze_last_boards(
    input: Option<&LastBoardInput>,
    catalog: &CardDefs,
) -> Option<PerPlayerOpt<Vec<LastBoardEntry>>> {
    let input = input?;
    let mut frozen: PerPlayerOpt<Vec<LastBoardEntry>> = PerPlayerOpt::default();
    for (seat, player) in PLAYER_IDS.into_iter().enumerate() {
        let entries: &Vec<LastBoardEntry> = if seat == 0 { &input.0 } else { &input.1 };
        let kept: Vec<LastBoardEntry> = entries
            .iter()
            .filter(|entry| rebuildable_from_id(&entry.def_id, catalog))
            .map(|entry| LastBoardEntry {
                def_id: entry.def_id.clone(),
                radiant: entry.radiant,
            })
            .collect();
        if !kept.is_empty() {
            *frozen.slot(player) = Some(kept);
        }
    }
    if frozen.is_empty() { None } else { Some(frozen) }
}

fn entry_of(card: &CardInstance) -> LastBoardEntry {
    LastBoardEntry {
        def_id: card.def_id.clone(),
        radiant: card.radiant,
    }
}

/// R417: `seat`'s board to take away, in board order (carried Unit before carrier, R446), minus face-down
/// backrow it does not control (R33); Dormant cards are off the field (R13).
pub fn last_board_for(state: &GameState, seat: PlayerId) -> Vec<LastBoardEntry> {
    let mut board: Vec<LastBoardEntry> = Vec::new();
    for player in PLAYER_IDS {
        for slot in slots_of(player, Row::Units) {
            if let Some(top) = card_at(state, slot) {
                board.push(entry_of(top));
            }
        }
        for slot in slots_of(player, Row::Backrow) {
            if let Some(carried) = carried_at(state, slot) {
                board.push(entry_of(carried));
            }
            if let Some(card) = card_at(state, slot)
                && !(is_face_down(state, card) && card.controller != seat)
            {
                board.push(entry_of(card));
            }
        }
    }
    board
}

/// R564: C+ #29's candidates, each definition once, Radiant if any was, minus `exclude` (R387),
/// fused into or not (R9455000).
pub fn last_board_candidates(state: &GameState, player: PlayerId, exclude: &[String]) -> Vec<LastBoardEntry> {
    let mut candidates: Vec<LastBoardEntry> = Vec::new();
    let entries: &[LastBoardEntry] = state
        .last_boards
        .as_ref()
        .and_then(|boards| boards.get(player))
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    for entry in entries {
        if exclude.iter().any(|id| is_card(&entry.def_id, id)) {
            continue;
        }
        match candidates
            .iter_mut()
            .find(|candidate| candidate.def_id == entry.def_id)
        {
            None => candidates.push(entry.clone()),
            Some(held) => held.radiant = held.radiant || entry.radiant,
        }
    }
    candidates
}
