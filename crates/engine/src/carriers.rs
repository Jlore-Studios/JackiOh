//! A backrow card that carries a Unit (docs/classic-sets.md B5 E21, Classic+ #33; R446).
//!
//! The Unit counts as one (`zones::active_units_of`) but neither attacks nor is attacked; backrow effects
//! find the carrier (`zones::card_at`). Once uncarried, the Unit steps down into a unit zone or is destroyed
//! for want of one, first in every §4.5 pass.

use serde_json::Value;

use crate::animated::FieldSink;
use crate::state::find_instance_mut;
use crate::wire::{GameEvent, PLAYER_IDS, Row};
use crate::zones::{ZoneSlot, first_entry_zone, is_open, slots_of, step_into_unit_zone};

/// R446: a stranded Unit that survived its destroy (R46), so it is destroyed once; R78 clears it.
const STRANDED_KEY: &str = "__stranded";

/// R446: each uncarried Unit steps down into its lane's unit zone, else R64's leftmost open one: a move (no
/// Cry, no R78 reset), reported as `animated` with `carried`. With none open it is destroyed (§6.3 Destroy);
/// an Indestructible one waits, and so does a Dormant one until it awakens (R1839000).
pub fn settle_carried(sink: &mut FieldSink<'_>) {
    for player in PLAYER_IDS {
        if sink.state.players[player].carried.is_none() {
            continue;
        }
        for slot in slots_of(player, Row::Backrow) {
            let Some(unit) = crate::zones::carried_at(sink.state, slot).cloned() else {
                continue;
            };
            if let Some(top) = crate::zones::card_at(sink.state, slot).cloned()
                && crate::zones::is_carrier(sink.state, &top)
            {
                continue;
            }
            // R1839000: nothing reaches it, so no step and no destroy.
            if unit.slumber.is_some() {
                continue;
            }
            let same = ZoneSlot {
                player,
                row: Row::Units,
                lane: slot.lane,
            };
            let to = if is_open(sink.state, same) {
                Some(same)
            } else {
                first_entry_zone(sink.state, player, Row::Units)
            };
            let Some(to) = to else {
                if unit.memory.get(STRANDED_KEY) == Some(&Value::Bool(true)) {
                    continue;
                }
                if let Some(stranded) = find_instance_mut(sink.state, &unit.id) {
                    stranded
                        .memory
                        .insert(STRANDED_KEY.to_string(), Value::Bool(true));
                    stranded.marked_destroyed = Some(true);
                    // R42: a destroy names no killer and clears an older hit's credit.
                    stranded.last_damaged_by = None;
                }
                continue;
            };
            if !step_into_unit_zone(sink.state, &unit, to) {
                continue;
            }
            if let Some(moved) = find_instance_mut(sink.state, &unit.id) {
                // The other memory keys keep their order.
                moved.memory.shift_remove(STRANDED_KEY);
            }
            sink.events.push(GameEvent::Animated {
                player,
                instance_id: unit.id.clone(),
                def_id: unit.def_id.clone(),
                backrow_lane: slot.lane,
                unit_lane: to.lane,
                carried: Some(true),
            });
        }
    }
}
