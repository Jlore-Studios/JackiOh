//! What a fight's boards show of the card game they are played on: only what this mode has (R10317000).

use std::collections::BTreeMap;

use jackioh_engine::catalog::identity_of;
use jackioh_engine::config::DORMANT_STARSHIP_DEF_ID;
use jackioh_engine::wire::{BackrowView, PlayerView, UnitView};

use super::super::content::is_unused;

/// The name each Starship launched under, by its definition: a Starship that fell is on no board to say its own.
pub(super) type ShipNames = BTreeMap<String, String>;

fn unit_in_mode(unit: &mut UnitView, ships: &mut ShipNames) {
    unit.keywords.retain(|keyword| !is_unused(keyword.kind()));
    unit.brittle = None;
    unit.activations = None;
    unit.can_act = true;
    unit.attack_reason = None;
    unit.switch_reason = None;
    for rear in unit.rears.iter_mut().flatten() {
        unit_in_mode(rear, ships);
    }
    if let Some(name) = unit.starship.as_ref().and_then(|ship| ship.name.clone()) {
        ships.insert(unit.def_id.clone(), name);
    }
}

pub(super) fn in_mode(view: &mut PlayerView, ships: &mut ShipNames) {
    for side in [&mut view.you, &mut view.opponent] {
        side.jade = None;
        for unit in side.units.iter_mut().flatten() {
            unit_in_mode(unit, ships);
        }
        for card in side.backrow.iter_mut().flatten() {
            match card {
                BackrowView::FaceDown(back) => back.cost = None,
                BackrowView::Public(card) => {
                    card.brittle = None;
                    card.activations = None;
                    for unit in card.unit.iter_mut().chain(card.rears.iter_mut().flatten()) {
                        unit_in_mode(unit, ships);
                    }
                }
            }
        }
    }
    for (id, def) in view.defs.iter_mut().flatten() {
        if identity_of(id) != DORMANT_STARSHIP_DEF_ID {
            continue;
        }
        if let Some(name) = ships.get(id) {
            def.name.clone_from(name);
        }
    }
}
