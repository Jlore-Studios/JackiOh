//! Crater (#783, R783010, R783011): a Unit Locks its zone as it arrives, a Trap or Field Trap its backrow
//! zone as revealed. R688's Lock refuses plays there (Stack plays too), never a summon or move, and stays
//! until an Unlock.
//!
//! `lock_on_arrival` follows every arrival's event, before its Cry (play, cast, summon, Reborn, Flicker,
//! Cloaked reveal…); a control change, swap, Transform or restored board is none. On a Spell it does nothing,
//! on a Field Spell it Locks the backrow zone (R1850006); a GIGA Locks its four zones (R4693000).

use crate::script::EngineSink;
use crate::state::{CardInstance, GameState, find_instance};
use crate::wire::{CardType, GameEvent, KeywordKind, Row, Zone};
use crate::zones::{ZoneSlot, is_locked, lock_zone, slot_of};

/// Lock one zone (`locked`); a Locked one stays.
fn lock(sink: &mut EngineSink<'_>, slot: ZoneSlot) {
    if is_locked(sink.state, slot) {
        return;
    }
    lock_zone(sink.state, slot);
    sink.events.push(GameEvent::Locked {
        player: slot.player,
        row: slot.row,
        lane: slot.lane,
    });
}

/// R4693000: the zones Crater Locks: a GIGA's four (`giga::spanned_slots`, R3546000), else one.
fn crater_zones(card: &CardInstance, at: ZoneSlot) -> Vec<ZoneSlot> {
    if crate::giga::is_giga(card)
        && let Some(span) = crate::giga::spanned_slots(at)
    {
        span
    } else {
        vec![at]
    }
}

/// Lock each zone (R4693000), in order.
fn lock_all(sink: &mut EngineSink<'_>, zones: Vec<ZoneSlot>) {
    for slot in zones {
        lock(sink, slot);
    }
}

/// R783010: a Crater card in a unit zone (§10.4) Locks it on arrival, before its Cry; so do a Flying Unit in
/// a backrow zone (R1081000) and a face-up Field Spell (R1850006), and a GIGA its four (R4693000).
pub fn lock_on_arrival(sink: &mut EngineSink<'_>, id: &str) {
    // R8190007: every field arrival passes here, so a Jade Beauty's Allure of an arriving enemy does too.
    crate::effects::jade::allure_on_arrival(sink, id);
    let Some(card) = find_instance(sink.state, id) else {
        return;
    };
    if field_spell_in_backrow(sink.state, card) {
        if crate::layers::unit_has(sink.state, card, KeywordKind::Crater)
            && let Some(at) = slot_of(sink.state, card)
        {
            lock_all(sink, crater_zones(card, at));
        }
        return;
    }
    if !crate::zones::in_units_row_or_standing(sink.state, card) {
        return;
    }
    if !crate::layers::unit_has(sink.state, card, KeywordKind::Crater) {
        return;
    }
    let Some(at) = slot_of(sink.state, card) else {
        return;
    };
    lock_all(sink, crater_zones(card, at));
}

/// R1850006: a face-up Field Spell in its own backrow zone.
fn field_spell_in_backrow(state: &GameState, card: &CardInstance) -> bool {
    matches!(
        card.zone,
        Zone::Field {
            row: Row::Backrow,
            ..
        }
    ) && !crate::zones::stands_in_backrow(state, card)
        && !crate::preview::is_face_down(state, card)
        && crate::faces::card_type_of(state, card) == CardType::FieldSpell
}

/// R783011: a Crater Trap Locks its backrow zone `at` as it fires face-down (`traps::fire_trap`,
/// `replacements`, §5.1); not a Field Trap firing again or a Cloaked card. A GIGA Trap Locks four (R4693000).
pub fn lock_on_firing(sink: &mut EngineSink<'_>, trap: &CardInstance, at: Option<ZoneSlot>) {
    let Some(at) = at else {
        return;
    };
    if at.row != Row::Backrow || trap.face_up == Some(true) || trap.set_as.is_some() {
        return;
    }
    let printed = crate::faces::card_type_of_face(sink.state, &trap.def_id, trap.radiant);
    if !crate::catalog::TRAP_TYPES.contains(&printed) {
        return;
    }
    if !crate::layers::unit_has(sink.state, trap, KeywordKind::Crater) {
        return;
    }
    lock_all(sink, crater_zones(trap, at));
}
