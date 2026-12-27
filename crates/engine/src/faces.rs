//! A card's running face (B2.7, §5.2). A face may carry its own type (Classic+ #22 Blood Moon's Radiant is a
//! Field Trap), so what an instance *is* is read here; a bare definition (a pool, a catalog filter) reads
//! `def.type`.

use crate::catalog::def_of;
use crate::state::{CardInstance, GameState};
use crate::wire::{CardDef, CardFace, CardType, Row, Zone};

/// §5.2: the face worn, radiant if so.
pub fn running_face<'a>(state: &'a GameState, instance: &CardInstance) -> &'a CardFace {
    let def = crate::catalog::def_of(Some(state), &instance.def_id);
    if instance.radiant { &def.radiant } else { &def.base }
}

/// `running_face` by definition and face.
pub fn running_face_of<'a>(state: &'a GameState, def_id: &str, radiant: bool) -> &'a CardFace {
    let def = def_of(Some(state), def_id);
    if radiant { &def.radiant } else { &def.base }
}

/// B2.7: the type now: the running face's, else the definition's.
///
/// R383 (B3.1 rule 3): a card in a unit zone is a Unit for every rule, but its triggers work by its face's
/// type, which the trap machinery reads (`animated::face_type_of`).
pub fn card_type_of(state: &GameState, instance: &CardInstance) -> CardType {
    card_type_with(state, instance, || {
        crate::catalog::def_of(Some(state), &instance.def_id)
    })
}

/// `card_type_of`, its definition from `def`, asked only when the type is the face's.
pub(crate) fn card_type_with<'a>(
    state: &GameState,
    instance: &CardInstance,
    def: impl FnOnce() -> &'a CardDef,
) -> CardType {
    // R4665000: a card lying on a unit zone (S #9 Ticketed) keeps its type.
    if let Zone::Field { row: Row::Units, .. } = instance.zone
        && !crate::zones::lies_on_unit_zone(state, instance)
    {
        return CardType::Unit;
    }
    // R5865216: a type it was made.
    if let Some(became) = instance.became {
        return became;
    }
    let printed = printed_type(def(), instance.radiant);
    crate::alt_play::set_type_from(instance, printed).unwrap_or(printed)
}

/// `card_type_of` with no zone.
pub fn card_type_of_face(state: &GameState, def_id: &str, radiant: bool) -> CardType {
    printed_type(def_of(Some(state), def_id), radiant)
}

fn printed_type(def: &CardDef, radiant: bool) -> CardType {
    let face = if radiant { &def.radiant } else { &def.base };
    face.type_.unwrap_or(def.type_)
}
