//! R9253003: who is a Beast in a Battlegrounds combat. The Beast tag is on more cards than the mode counts
//! (R10226000), so the scripts that name Beasts read this list; `crates/run` holds it equal to its content's.

use jackioh_engine::prelude::*;

/// The card of every Beast entry of `crates/run/src/battlegrounds/content/`, All entries among them
/// (R9946000), sorted.
pub const BEASTS: &[&str] = &[
    "battlegrounds-032",
    "battlegrounds-033",
    "battlegrounds-034",
    "battlegrounds-035",
    "battlegrounds-036",
    "battlegrounds-037",
    "battlegrounds-038",
    "battlegrounds-039",
    "battlegrounds-039-1",
    "battlegrounds-040",
    "battlegrounds-041",
    "battlegrounds-080",
    "battlegrounds-081",
    "battlegrounds-082",
    "battlegrounds-083",
    "battlegrounds-093",
    "core-007",
    "core-009",
    "core-022",
    "core-t-sheep",
    "classic-082",
    "classic-086",
    "felinorsvshumans-014",
    "meditative-087",
    "stinkyscapeplus-002",
    "stinkyscapeplus-027",
    "stinkyscapeplus-093",
    "stinkyscapeplus-161",
    "traininggrounds-004",
    "vainglorious-017",
];

/// Whether the card counts as one: by what it is, or as its warband says (R9255003).
pub(crate) fn is_beast(state: &GameState, instance_id: &str, def_id: &str) -> bool {
    BEASTS.contains(&identity_of(def_id)) || jackioh_engine::skirmish::is_kin(state, instance_id, "Beast")
}

/// The Beasts `player` has on the field, by lane.
pub(crate) fn beasts_of(state: &GameState, player: PlayerId) -> Vec<&CardInstance> {
    active_units_of(state, player)
        .into_iter()
        .filter(|unit| is_beast(state, &unit.id, &unit.def_id))
        .collect()
}
