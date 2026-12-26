//! R9253003: who is a Monster in a Battlegrounds combat. The engine has no such tag, so the scripts that name
//! Monsters read this list; `crates/run` holds it equal to its content's.

use jackioh_engine::prelude::*;

/// The card of every Monster entry of `crates/run/src/battlegrounds/content/`, sorted.
pub const MONSTERS: &[&str] = &[
    "battlegrounds-018",
    "battlegrounds-019",
    "battlegrounds-020",
    "battlegrounds-021",
    "battlegrounds-022",
    "battlegrounds-023",
    "battlegrounds-024",
    "battlegrounds-025",
    "battlegrounds-025-1",
    "battlegrounds-026",
    "battlegrounds-027",
    "core-007",
    "core-009",
    "core-022",
    "core-t-sheep",
    "classic-082",
    "felinorsvshumans-014",
    "meditative-002",
    "stinkyscape-091",
    "stinkyscapeplus-002",
    "stinkyscapeplus-027",
    "stinkyscapeplus-093",
    "stinkyscapeplus-161",
    "traininggrounds-004",
    "vainglorious-017",
];

pub(crate) fn is_monster(def_id: &str) -> bool {
    MONSTERS.contains(&identity_of(def_id))
}

/// The Monsters `player` has on the field, by lane.
pub(crate) fn monsters_of(state: &GameState, player: PlayerId) -> Vec<&CardInstance> {
    active_units_of(state, player)
        .into_iter()
        .filter(|unit| is_monster(&unit.def_id))
        .collect()
}
