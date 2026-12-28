//! R9689000: an engine state as the lab's board, for the tests that hold the two to each other.

use jackioh_engine::effects::TAILS_NEXT_KEY;
use jackioh_engine::giga::is_giga;
use jackioh_engine::layers::unit_view;
use jackioh_engine::state::{CardInstance, GameState};
use jackioh_engine::wire::{KeywordKind, PLAYER_IDS, PlayerId, Position, Row, has_keyword};
use jackioh_engine::zones::{card_at, slots_of};

use super::board::{
    ATTACKED, BACKROW, BIG, Board, DEFENSE, ENEMY, FLYING, LAB_CARDS, OWN, RETURNED, RUSH, SHIELD, SICK,
    SWITCHED, Slot, TAILS, UNITS, USED,
};
use super::kit::Kit;

/// The seats in the lab's order: the solver's, then the enemy's.
fn seats(solver: PlayerId) -> [PlayerId; 2] {
    if solver == PLAYER_IDS[0] {
        PLAYER_IDS
    } else {
        [PLAYER_IDS[1], PLAYER_IDS[0]]
    }
}

/// The solver's turn in `state` as a lab's board, or `None` when a card or a mark of it is none of the kit's.
pub(in crate::puzzle) fn read(kit: &Kit, state: &GameState, solver: PlayerId) -> Option<Board> {
    let seats = seats(solver);
    let mut board = Board::empty(
        state.players[solver].mana.current,
        seats.map(|seat| state.players[seat].hero.health),
    );
    for (side, seat) in seats.into_iter().enumerate() {
        let player = &state.players[seat];
        for (lane, zone) in slots_of(seat, Row::Units).into_iter().enumerate() {
            if let Some(unit) = card_at(state, zone) {
                board.units[side][lane] = unit_slot(kit, state, unit, side == OWN)?;
            }
        }
        for (lane, zone) in slots_of(seat, Row::Backrow).into_iter().enumerate() {
            if let Some(card) = card_at(state, zone) {
                let mut slot = Slot::standing(kit.find(&card.def_id)?, card.radiant);
                if jackioh_engine::subsystems::activate::uses_this_turn(state, card) > 0 {
                    slot.mark(USED);
                }
                if card.memory.get(TAILS_NEXT_KEY).and_then(|next| next.as_bool()) == Some(true) {
                    slot.mark(TAILS);
                }
                board.fields[side][lane] = slot;
            }
            for (row, locks) in [(UNITS, &player.locks.units), (BACKROW, &player.locks.backrow)] {
                if locks[lane] {
                    board.lock(side, row, lane);
                }
            }
        }
        board.tire(side, player.fatigue_count);
        if side == ENEMY && !player.library.is_empty() {
            return None;
        }
        if player.hero.armor != 0 {
            return None;
        }
    }
    let own = &state.players[solver];
    if own.hand.len() + own.library.len() > LAB_CARDS
        || own.hand.iter().chain(&own.library).any(|card| card.radiant)
    {
        return None;
    }
    for card in &own.hand {
        board.hold(held(kit, card)?);
    }
    let library: Vec<u8> = own
        .library
        .iter()
        .map(|card| held(kit, card))
        .collect::<Option<_>>()?;
    board.stack(&library);
    Some(board)
}

fn held(kit: &Kit, card: &CardInstance) -> Option<u8> {
    kit.find(&card.def_id).filter(|piece| kit.piece(*piece).held())
}

fn unit_slot(kit: &Kit, state: &GameState, unit: &CardInstance, own: bool) -> Option<Slot> {
    let mut slot = Slot::standing(kit.find(&unit.def_id)?, unit.radiant);
    let view = unit_view(state, unit);
    if unit.stats_override.is_some() {
        return None;
    }
    slot.wound(unit.damage);
    slot.grow(unit.buffs.attack, unit.buffs.health);
    if has_keyword(&view.keywords, KeywordKind::DivineShield) {
        slot.mark(SHIELD);
    }
    if view.position == Position::Def {
        slot.mark(DEFENSE);
    }
    if unit.reborn_spent == Some(true) {
        slot.mark(RETURNED);
    }
    if is_giga(unit) {
        slot.mark(BIG);
    }
    for (kind, mark) in [(KeywordKind::Rush, RUSH), (KeywordKind::Flying, FLYING)] {
        if has_keyword(&unit.granted_keywords, kind) {
            slot.mark(mark);
        }
    }
    if own {
        for (is, mark) in [
            (unit.exertion.attacked, ATTACKED),
            (unit.exertion.switched, SWITCHED),
            (unit.summoned_turn == Some(state.turn), SICK),
        ] {
            if is {
                slot.mark(mark);
            }
        }
    }
    Some(slot)
}
