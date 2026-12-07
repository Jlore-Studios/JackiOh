//! The card tests' prelude (#5322): `use crate::testing::*;` in a script's `mod tests` brings the engine's
//! testkit, this crate's test helpers (`scenario` registers the shipped cards first), both seats and the
//! fillers most tests deal.

pub(crate) use crate::{
    built_starship, can_degrade_number, can_upgrade_number, card_def, def_ids, degrade_number, events_json,
    filler, give_flying, hits, ids, js, launch_starship, matches_object, merged, next_turn_of, play_resource,
    preview_seen, resources_in_hand, run_as, scenario, stand_in_backrow, under_kept, under_kept_as,
    unit_or_blank, upgrade_number, weapon_board,
};
pub(crate) use jackioh_engine::collect_events;
pub(crate) use jackioh_engine::testkit::PlayerId::{P1, P2};
pub(crate) use jackioh_engine::testkit::*;

/// Core #5 Stockpile: a play always open, so no turn ends by itself (§2.5).
pub(crate) const FILLER: &str = "core-005";
/// A 1-mana 4/4 (12/12 Radiant) with no text.
pub(crate) const VANILLA: &str = "stand-in (1) 4/4 R12/12";
