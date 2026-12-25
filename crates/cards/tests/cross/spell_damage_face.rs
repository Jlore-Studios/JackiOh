//! R8393000: a hand Spell's marked numbers (R8393001) show its Spell Damage, as step 0 deals it.

use jackioh_engine::damage::hero_armor_of;
use jackioh_engine::params::step_param;
use jackioh_engine::testkit::*;
use jackioh_engine::wire::{CardView, GameOverReason, GameResult, HandView, Winner};

const P1: PlayerId = PlayerId::P1;
const P2: PlayerId = PlayerId::P2;

/// Spell Damage +1.
const FELINOR: &str = "felinorsvshumans-096";
const ECLIPSE: &str = "core-035";
const MISSILES: &str = "vainglorious-191-2";
const HARMONY: &str = "vainglorious-054-1";
/// A Field Spell, a Trap and a Unit, each with damage text.
const INTROSPECTION: &str = "meditative-007";
const RUNES: &str = "traininggrounds-013";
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
    // Killing a Felinor drops the other Eclipse to 1.
    let doomed = s.unit_at(P1, 1);
    let target = json!({ "pick": "instance", "instanceId": doomed.id });
    s.play(ECLIPSE, json!({ "targets": [target] }));
    assert_eq!(hits_on(&s, &doomed.id), [5]);
    s.expect_in_zone(&doomed, "graveyard");
    assert_eq!(shown(&s, ECLIPSE), [Some(1)]);
    // A hand revealed at game end shows none (R280).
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

/// R8855001: what each seat's view raises on p1's backrow card in `lane`.
fn raised_on_field(s: &Scenario, lane: i32) -> [Option<i32>; 2] {
    let id = s.backrow(P1, lane).expect("it stands").id;
    let find = |side: &[Option<jackioh_engine::wire::BackrowView>]| {
        side.iter().flatten().find_map(|card| match card {
            jackioh_engine::wire::BackrowView::Public(card) if card.instance_id == id => card.spell_damage,
            _ => None,
        })
    };
    [find(&s.view(P1).you.backrow), find(&s.view(P2).opponent.backrow)]
}

#[test]
fn r8855001_a_card_improved_by_spell_damage_is_raised_on_the_field_as_it_acts() {
    jackioh_cards::register_all();
    const CRYSTAL_BIT: &str = "vainglorious-053";
    const FROSTBURN: &str = "vainglorious-059";
    for radiant in [false, true] {
        let mut s = scenario(json!({
            "p1": {
                "backrow": [{ "def": CRYSTAL_BIT, "radiant": radiant }, FROSTBURN, INTROSPECTION],
                "field": [FELINOR],
                "hand": [CRYSTAL_BIT, FILLER],
                "library": [FILLER, FILLER, FILLER],
            },
            "p2": { "hand": [FILLER], "library": [FILLER, FILLER, FILLER] },
        }));
        let raise = jackioh_engine::damage::spell_damage_of(s.state(), P1);
        assert!(raise >= 3, "both crystals' and the Felinor's");
        assert_eq!(raised_on_field(&s, 1), [Some(raise); 2], "both seats read it");
        assert_eq!(raised_on_field(&s, 2), [Some(raise); 2]);
        assert_eq!(raised_on_field(&s, 3), [None; 2], "it is not improved by Spell Damage");
        assert_eq!(shown(&s, CRYSTAL_BIT), [None], "it stays as printed in hand");

        const PRINTED: i32 = 1;
        let before = s.state().players[P2].hero.health;
        let crystal = s.backrow(P1, 1).expect("it stands");
        s.activate(&crystal, json!({ "targets": [{ "pick": "hero", "player": P2 }] }));
        assert_eq!(before - s.state().players[P2].hero.health, PRINTED + raise, "it deals what it shows");
    }
}

#[test]
fn r8855001_every_crystal_improved_by_spell_damage_is_raised_on_both_faces() {
    jackioh_cards::register_all();
    let improved: Vec<_> = jackioh_cards::CATALOG
        .iter()
        .filter(|(_, def)| {
            def.type_ != jackioh_engine::CardType::Spell && def.base.text.contains("Improved by Spell Damage")
        })
        .map(|(id, _)| id.as_str())
        .collect();
    assert_eq!(improved.len(), 7, "{improved:?}");
    for id in improved {
        for radiant in [false, true] {
            let s = scenario(json!({
                "p1": { "backrow": [{ "def": id, "radiant": radiant }], "library": [FILLER, FILLER] },
                "p2": { "library": [FILLER, FILLER] },
            }));
            let raise = jackioh_engine::damage::spell_damage_of(s.state(), P1);
            assert!(raise > 0, "{id}: its own Spell Damage");
            assert_eq!(raised_on_field(&s, 1), [Some(raise); 2], "{id}");
        }
    }
}

/// R33: set by a Buff's Cloaked (R2727000), as a Field Spell is public otherwise.
#[test]
fn r8855001_a_face_down_one_tells_its_controller_alone() {
    jackioh_cards::register_all();
    const CRYSTAL_BIT: &str = "vainglorious-053";
    let mut s = scenario(json!({
        "p1": { "hand": [CRYSTAL_BIT], "field": [FELINOR], "mana": 10, "library": [FILLER, FILLER] },
        "p2": { "library": [FILLER, FILLER] },
    }));
    let held = s.hand(P1)[0].id.clone();
    s.card_mut(held.as_str()).tuning = Some(jackioh_engine::wire::view::Tuning {
        add_keywords: Some(vec![Keyword::Cloaked]),
        ..Default::default()
    });
    s.play(CRYSTAL_BIT, json!({ "zone": 1, "row": "backrow", "faceDown": "cloaked" }));
    let raise = jackioh_engine::damage::spell_damage_of(s.state(), P1);
    assert!(raise > 0, "the Felinor's");
    assert_eq!(raised_on_field(&s, 1), [Some(raise), None], "a card back says nothing");
}
