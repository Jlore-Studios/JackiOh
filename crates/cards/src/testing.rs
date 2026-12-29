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
use jackioh_engine::effects::drawn_combat_keywords;
pub(crate) use jackioh_engine::testkit::PlayerId::{P1, P2};
pub(crate) use jackioh_engine::testkit::*;

/// Core #5 Stockpile: a play always open, so no turn ends by itself (§2.5).
pub(crate) const FILLER: &str = "core-005";
/// A 1-mana 4/4 (12/12 Radiant) with no text.
pub(crate) const VANILLA: &str = "stand-in (1) 4/4 R12/12";
/// A 1-mana Spell with no text.
pub(crate) const SPELL: &str = "stand-in (1) Spell";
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

/// R781004, R3778000: `card`'s kept drawn combat keywords in draw order, even ones a lowered number hides.
pub(crate) fn drawn(s: &Scenario, card: impl Into<CardRef>) -> Vec<KeywordKind> {
    drawn_combat_keywords(s.card(card), None)
        .iter()
        .map(Keyword::kind)
        .collect()
}

/// R781004, R3778000: `drawn` filtered to the kinds `card` acts with (`keywords_of`), still in draw
/// order; not the engine's `aura_combat_keywords`, which is what the tests check.
pub(crate) fn aura(s: &Scenario, card: impl Into<CardRef>) -> Vec<KeywordKind> {
    let instance = s.card(card);
    let acting: Vec<KeywordKind> = keywords_of(s.state(), instance)
        .iter()
        .map(Keyword::kind)
        .collect();
    drawn_combat_keywords(instance, None)
        .iter()
        .map(Keyword::kind)
        .filter(|kind| acting.contains(kind))
        .collect()
}

/// Card `id` as a scenario deals it.
pub(crate) fn card_spec(id: &str, radiant: bool) -> Value {
    json!({ "def": id, "radiant": radiant })
}

/// The two tokens that print 0/0: the card that makes one sets its X/X.
pub(crate) const BREAD: &str = "core-t-bread";
pub(crate) const GHOUL: &str = "core-t-ghoul";

/// R8817000: token `def` on the field as its maker summoned it, X/X.
pub(crate) fn xx_token(def: &str, x: i32) -> Value {
    json!({ "def": def, "statsOverride": { "attack": x, "health": x } })
}

/// `player`'s standing Units of `def`, as `(attack, health)`.
pub(crate) fn standing(s: &Scenario, player: PlayerId, def: &str) -> Vec<(i32, i32)> {
    let units = active_units_of(s.state(), player)
        .into_iter()
        .filter(|unit| unit.def_id == def);
    units
        .map(|unit| unit_view(s.state(), unit))
        .map(|view| (view.attack, view.health))
        .collect()
}

/// R9023000: each preview `viewer` reads on `card`, as the face prints it: "label {value}"; "" for none.
pub(crate) fn braced(s: &Scenario, viewer: PlayerId, card: impl Into<CardRef>) -> String {
    let id = s.card(card).id.clone();
    let values = preview_seen(s, viewer, &id).into_iter();
    let printed = values.map(|(label, value, display)| match display {
        Some(display) => format!("{label} {{{display}}}"),
        None => format!("{label} {{{value}}}"),
    });
    printed.collect::<Vec<_>>().join("; ")
}

/// `player`'s first `def` in hand, as they read it (`braced`).
pub(crate) fn braced_in_hand(s: &Scenario, player: PlayerId, def: &str) -> String {
    let held = s.hand(player).into_iter().find(|card| card.def_id == def);
    braced(s, player, held.expect("the card is in hand"))
}

/// `player`'s Units on the field, by lane.
pub(crate) fn units_of(s: &Scenario, player: PlayerId) -> Vec<CardInstance> {
    active_units_of(s.state(), player).into_iter().cloned().collect()
}

/// A seat holding Stockpile over four more: it can always play and never decks.
pub(crate) fn idle() -> Value {
    json!({ "hand": [FILLER], "library": filler(4) })
}

/// R9456000: the Walls and Field Spells its tests play Embiggened, and the X Unit beside them.
pub(crate) const THORIUM_WALL: &str = "stinkyscapeplus-065";
pub(crate) const SUPPRESSIVE_AURA: &str = "core-046";
pub(crate) const UNBIASED_IMMIGRATION: &str = "core-059";
pub(crate) const BUFF_BILLY: &str = "classicplus-069";

/// p2's `plays` made for real, each its card and its options (`"free": true` plays it at an override of 0),
/// then p1's turn on p1's `side`.
pub(crate) fn against_played(side: Value, plays: &[(&str, Value)]) -> Scenario {
    let mut hand: Vec<&str> = plays.iter().map(|(id, _)| *id).collect();
    hand.push(FILLER);
    let mut s = scenario(json!({
        "p1": merged(json!({ "library": filler(12), "mana": 10 }), side),
        "p2": { "hand": hand, "library": filler(4), "mana": 10 },
        "active": "p2",
    }));
    for player in jackioh_engine::PLAYER_IDS {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    for (id, options) in plays {
        let mut options = options.clone();
        let free = options.as_object_mut().and_then(|given| given.remove("free"));
        let held = s
            .hand(P2)
            .into_iter()
            .find(|card| card.def_id == *id)
            .expect("the card to play");
        if free.is_some() {
            s.card_mut(&held).cost_override = Some(0);
        }
        s.state_mut().players[P2].mana.current = 10;
        s.play(&held, options);
    }
    s.end_turn();
    s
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
