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

/// R7767000, R7767001 (VG #155 to #159): Trace `id` in p1's hand is refused as a play; at p1's turn end the
/// card in its place carries the Trace and is Radiant as the Trace was. That card's definition.
pub(crate) fn trace_held_to_turn_end(id: &str, radiant: bool) -> CardDef {
    let mut s = scenario(json!({
        "p1": { "hand": [card_spec(id, radiant), FILLER], "library": filler(4) },
        "p2": idle(),
    }));
    let trace = s.hand(P1)[0].id.clone();
    assert!(!s.can_play(trace.as_str()), "{id} is never played as itself");
    s.end_turn();
    let became = s.hand(P1).into_iter().next().expect("the card it became");
    assert_ne!(became.def_id, id, "a random card in its place");
    assert!(trace_of(&became).is_some(), "it keeps the Trace");
    assert_eq!(became.radiant, radiant);
    card_def(&became.def_id)
}

/// Unit tokens that print 0/0: whoever makes one sets its X/X.
pub(crate) const BREAD: &str = "core-t-bread";
pub(crate) const GHOUL: &str = "core-t-ghoul";

/// Token `id` summoned `x`/`x`, as a scenario deals it.
pub(crate) fn x_x(id: &str, x: i32) -> Value {
    json!({ "def": id, "statsOverride": { "attack": x, "health": x } })
}

/// R8817000: `player`'s one `def_id` on the field, a copy other than `dead`, standing at `x`/`x`.
#[track_caller]
pub(crate) fn expect_x_x_copy(
    s: &Scenario,
    player: PlayerId,
    def_id: &str,
    dead: &str,
    x: i32,
) -> CardInstance {
    let found: Vec<CardInstance> = active_units_of(s.state(), player)
        .into_iter()
        .filter(|unit| unit.def_id == def_id)
        .cloned()
        .collect();
    assert_eq!(found.len(), 1, "one copy of {def_id} stands");
    assert_ne!(found[0].id, dead, "a copy, not the dead one");
    let view = s.stats(&found[0]);
    assert_eq!((view.attack, view.health), (x, x));
    found[0].clone()
}
