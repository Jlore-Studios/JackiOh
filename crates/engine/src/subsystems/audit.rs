//! C+ #44 Simplicity and #45 Complexity Audit (SPEC §8.7 rows 44, 45; docs/classic-sets.md E36): permanents
//! with less (or more) code than the Audit by frozen `loc` (E36, SURFACE §7.5; a fusion's is the sum, R77).

use serde::{Deserialize, Serialize};

use crate::state::{CardInstance, GameState};
use crate::wire::{PlayerId, Row, opponent_of};

/// E36: a definition's lines of code (0 unscripted).
pub fn lines_of_code(state: &GameState, def_id: &str) -> i32 {
    crate::catalog::def_of(Some(state), def_id).loc.unwrap_or(0)
}

/// Runner, active player (R68), `loc`, direction, opponent-only or not.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AuditArgs {
    pub controller: PlayerId,
    pub active: PlayerId,
    pub loc: i32,
    pub more: bool,
    pub enemy_only: bool,
}

/// Every card acting on the field (§3.2) under `sides`, side by side: its Units, then its backrow.
pub fn acting_permanents(state: &GameState, sides: &[PlayerId]) -> Vec<CardInstance> {
    sides
        .iter()
        .copied()
        .flat_map(|player| {
            let mut cards = crate::zones::active_units_of(state, player)
                .into_iter()
                .cloned()
                .collect::<Vec<_>>();
            for slot in crate::zones::slots_of(player, Row::Backrow) {
                // R1081000: a backrow Unit is scanned once.
                let extra: Option<CardInstance> = crate::zones::card_at(state, slot)
                    .filter(|card| !cards.iter().any(|held| held.id == card.id))
                    .cloned();
                cards.extend(extra);
            }
            cards
        })
        .collect()
}

/// What an Audit by `controller` exiles: cards acting on the field (§3.2), `active`'s side first (R68; a
/// preview never reads `state.active`, R280) or the opponent's only, `loc` below (or, `more`, above) `loc`.
pub fn audit_targets(state: &GameState, args: AuditArgs) -> Vec<CardInstance> {
    let sides = if args.enemy_only {
        vec![opponent_of(args.controller)]
    } else {
        vec![args.active, opponent_of(args.active)]
    };
    acting_permanents(state, &sides)
        .into_iter()
        .filter(|card| {
            let loc = lines_of_code(state, &card.def_id);
            if args.more { loc > args.loc } else { loc < args.loc }
        })
        .collect()
}
