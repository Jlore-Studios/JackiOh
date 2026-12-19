//! R8393000 (§4.4 step 0, §10.8): a hand Spell shows its Spell Damage on its marked numbers (R8393001),
//! the number a hit then deals to a plain target.

use jackioh_engine::damage::hero_armor_of;
use jackioh_engine::params::step_param;
use jackioh_engine::testkit::*;
use jackioh_engine::wire::{CardView, GameOverReason, GameResult, HandView, Winner};

const P1: PlayerId = PlayerId::P1;
const P2: PlayerId = PlayerId::P2;

/// Magic Inclined Felinor: a 3/5 Unit with Spell Damage +1.
const FELINOR: &str = "felinorsvshumans-096";
/// Lunar Eclipse: "Deal {damage} damage." (3), `spellDamage: ["damage"]`.
const ECLIPSE: &str = "core-035";
/// Halcyon Missiles: "Deal {damage} damage to a random enemy {missiles} times." (1 a hit, 3 hits).
const MISSILES: &str = "vainglorious-191-2";
/// Harmony Note: heals {heal} and gives +{armor} Armor, both raised by Spell Damage (3 each).
const HARMONY: &str = "vainglorious-054-1";
/// Introspection: a Field Spell whose text deals damage.
const INTROSPECTION: &str = "meditative-007";
/// Explosive Runes: a Trap whose text deals {damage} damage.
const RUNES: &str = "traininggrounds-013";
/// Twisted Sorcerer: a Unit whose Cry deals {damage} damage.
const SORCERER: &str = "core-068";
const FILLER: &str = "core-005";
const VANILLA: &str = "core-008";

fn hand_of(view: &PlayerView) -> &[CardView] {
    match &view.you.hand {
        HandView::Cards(cards) => cards,
        HandView::Count { .. } => panic!("the viewer's own hand lists its cards"),
    }
}

fn shown(s: &Scenario, def_id: &str) -> Vec<Option<i32>> {
    hand_of(&s.view(P1)).iter().filter(|card| card.def_id == def_id).map(|card| card.spell_damage).collect()
}

fn hits_on(s: &Scenario, target_id: &str) -> Vec<i32> {
    s.last_events()
        .iter()
        .filter_map(|event| match event {
            GameEvent::Damage { target_id: target, amount, .. } if target == target_id => Some(*amount),
            _ => None,
        })
        .collect()
}

fn two_felinors(hand: Value) -> Scenario {
    jackioh_cards::register_all();
    scenario(json!({
        "p1": {
            "health": 20,
            "mana": 10,
            "hand": hand,
            "field": [{ "def": FELINOR, "damage": 4 }, FELINOR],
            "library": [FILLER, FILLER, FILLER],
        },
        "p2": { "hand": [FILLER], "field": [VANILLA], "library": [FILLER, FILLER, FILLER] },
    }))
}

#[test]
fn r8393000_two_spell_damage_units_raise_a_hand_spell_by_two() {
    let mut s = two_felinors(json!([ECLIPSE, ECLIPSE, INTROSPECTION, RUNES, SORCERER, FILLER]));
    assert_eq!(shown(&s, ECLIPSE), [Some(2), Some(2)]);
    for unchanged in [INTROSPECTION, RUNES, SORCERER, FILLER] {
        assert_eq!(shown(&s, unchanged), [None], "{unchanged} stays as printed");
    }
    assert!(matches!(s.view(P2).opponent.hand, HandView::Count { .. }));
    // The first Eclipse deals the 3 + 2 it showed, killing a Felinor: the other shows 1.
    let doomed = s.unit_at(P1, 1);
    let target = json!({ "pick": "instance", "instanceId": doomed.id });
    s.play(ECLIPSE, json!({ "targets": [target] }));
    assert_eq!(hits_on(&s, &doomed.id), [5]);
    s.expect_in_zone(&doomed, "graveyard");
    assert_eq!(shown(&s, ECLIPSE), [Some(1)]);
    // A hand revealed at the game's end shows its cards but no Spell Damage (R280's reach).
    s.state_mut().result = Some(GameResult { winner: Winner::P1, reason: GameOverReason::Concede });
    let HandView::Cards(revealed) = &s.view(P2).opponent.hand else {
        panic!("a finished game shows the opponent's hand (R434)");
    };
    assert!(revealed.iter().any(|card| card.def_id == ECLIPSE));
    assert!(revealed.iter().all(|card| card.spell_damage.is_none()));
}

#[test]
fn r8393000_no_spell_damage_shows_nothing() {
    jackioh_cards::register_all();
    let s = scenario(json!({ "p1": { "hand": [ECLIPSE, FILLER] } }));
    assert_eq!(shown(&s, ECLIPSE), [None]);
}

#[test]
fn r8393000_a_buffed_damage_number_shows_tuned_plus_spell_damage() {
    let mut s = two_felinors(json!([ECLIPSE, FILLER]));
    step_param(s.card_mut(ECLIPSE), "damage", 1);
    let view = s.view(P1);
    let eclipse = hand_of(&view).iter().find(|card| card.def_id == ECLIPSE).expect("the Eclipse in hand");
    let tuned = eclipse.params.as_ref().and_then(|params| params.get("damage").copied());
    assert_eq!(tuned, Some(4), "the Buff moved the declared number");
    assert_eq!(eclipse.spell_damage, Some(2));
    s.play(ECLIPSE, json!({ "targets": [{ "pick": "hero", "player": "p2" }] }));
    assert_eq!(hits_on(&s, "hero-p2"), [4 + 2]);
}

#[test]
fn r8393000_harmony_notes_heal_and_armor_rise_as_its_damage_would() {
    let mut s = two_felinors(json!([HARMONY, FILLER]));
    assert_eq!(shown(&s, HARMONY), [Some(2)]);
    s.play(HARMONY, json!({}));
    s.expect_health(P1, 20 + 3 + 2);
    assert_eq!(hero_armor_of(s.state(), P1), 3 + 2);
}

#[test]
fn r8393000_shown_equals_dealt_single_hit() {
    let mut s = two_felinors(json!([ECLIPSE, FILLER]));
    let raise = shown(&s, ECLIPSE)[0].unwrap_or(0);
    s.play(ECLIPSE, json!({ "targets": [{ "pick": "hero", "player": "p2" }] }));
    assert_eq!(hits_on(&s, "hero-p2"), [3 + raise]);
}

#[test]
fn r8393000_shown_equals_dealt_split_hit() {
    let mut s = two_felinors(json!([MISSILES, FILLER]));
    let raise = shown(&s, MISSILES)[0].unwrap_or(0);
    assert_eq!(raise, 2);
    s.play(MISSILES, json!({}));
    let hits: Vec<i32> = s
        .last_events()
        .iter()
        .filter_map(|event| match event {
            GameEvent::Damage { amount, .. } => Some(*amount),
            _ => None,
        })
        .collect();
    assert_eq!(hits.len(), 3, "its three missiles each land");
    assert!(hits.iter().all(|hit| *hit == 1 + raise), "each hit is the shown {}: {hits:?}", 1 + raise);
}
