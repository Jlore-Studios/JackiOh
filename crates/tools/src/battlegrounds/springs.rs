//! In how many of the combats it is set in a Field Trap springs (R9947000).

use std::collections::BTreeMap;

use jackioh_engine::wire::{GameEvent, PLAYER_IDS};
use jackioh_run::battlegrounds::combat::watch_combat;
use jackioh_run::battlegrounds::{BgBackrowKind, BgContent, BgState};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Default, Clone, Copy)]
pub struct Springs {
    pub combats: u32,
    pub sprang: u32,
}

impl Springs {
    pub fn join(&mut self, other: &Springs) {
        self.combats += other.combats;
        self.sprang += other.sprang;
    }
}

/// Fights the round's fights with a Field Trap in them again, for what the lobby does not keep: which of them sprang.
pub fn note_springs(into: &mut BTreeMap<String, Springs>, content: &BgContent, state: &BgState) {
    let entry_of = |def: &str| {
        let mut backrow = content.backrow.values();
        backrow.find(|entry| entry.def == def && entry.kind == BgBackrowKind::FieldTrap)
    };
    for fight in &state.fights {
        let set: Vec<_> = PLAYER_IDS
            .into_iter()
            .flat_map(|side| {
                fight
                    .input
                    .side(side)
                    .backrow
                    .iter()
                    .map(move |card| (side, card))
            })
            .filter_map(|(side, card)| Some((side, entry_of(&card.card)?)))
            .collect();
        if set.is_empty() {
            continue;
        }
        let mut fired = Vec::new();
        let fought = watch_combat(&fight.input, &mut |state| {
            let events = state.applied.last().into_iter().flat_map(|step| &step.events);
            fired.extend(events.filter_map(|event| match event {
                GameEvent::TrapFired {
                    def_id, controller, ..
                } => Some((*controller, def_id.clone())),
                _ => None,
            }));
        });
        if fought.is_err() {
            continue;
        }
        for (side, entry) in set {
            let own = into.entry(entry.name.clone()).or_default();
            own.combats += 1;
            own.sprang += u32::from(fired.iter().any(|(by, def)| *by == side && *def == entry.def));
        }
    }
}
