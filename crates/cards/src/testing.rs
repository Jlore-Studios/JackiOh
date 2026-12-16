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
/// The shipped cards the card tests deal most, by catalog id.
pub(crate) const HIT_JOB: &str = "core-016";
pub(crate) const MENACE: &str = "core-019";
pub(crate) const STOCKPILE: &str = "core-005";
pub(crate) const MANA_WELL: &str = "core-006";
pub(crate) const ROCK: &str = "core-066";
pub(crate) const SHEEPISH: &str = "core-041";
pub(crate) const FIENDER: &str = "core-092";
pub(crate) const RUSH_TOKEN: &str = "core-t-rush";
pub(crate) const MOTHS: &str = "core-009";
pub(crate) const NETHER: &str = "core-088";
pub(crate) const DEFENDER: &str = "core-003";
pub(crate) const HINDER: &str = "core-021";
pub(crate) const AP_ROUNDS: &str = "stinkyscape-100";
pub(crate) const FELINORS: &str = "core-012";
pub(crate) const FLOOD: &str = "core-017";
pub(crate) const SOLARIUS: &str = "classicplus-038";
pub(crate) const LUNAR: &str = "core-035";
pub(crate) const INTERCEPTOR: &str = "stinkyscape-t-drone-interceptor";
pub(crate) const MR_TOKEN: &str = "core-015";
pub(crate) const COLLATERAL: &str = "core-034";
pub(crate) const TRUE_STRIKE: &str = "core-044";

/// Card `id` as a scenario deals it.
pub(crate) fn card_spec(id: &str, radiant: bool) -> Value {
    json!({ "def": id, "radiant": radiant })
}

/// A seat holding Stockpile over four more: it can always play and never decks.
pub(crate) fn idle() -> Value {
    json!({ "hand": [FILLER], "library": filler(4) })
}

#[track_caller]
pub(crate) fn assert_no_prompt(s: &Scenario) {
    assert!(s.state().pending.is_none());
}

/// R7619000: whether `card`'s first time is spent this stay (`crate::first_time`'s mark).
pub(crate) fn first_time_spent(s: &Scenario, card: impl Into<CardRef>) -> bool {
    s.card(card).memory.get(crate::first_time::MARK) == Some(&Value::Bool(true))
}
