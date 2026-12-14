//! Vainglorious numbers on `vg-stamp-` fixtures: numbers printed on a card as it is made (B6, R5865303), an
//! effect fixed at random as it is made (B8, R5865304), and "Improved by Spell Damage" on numbers that are not
//! damage (B12, R5865308).

use jackioh_engine::effects::{self, AddToHandArgs, StampArgs, StampRandom, TargetSpec};
use jackioh_engine::query::{improved_by_spell_damage, stamped_number};
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::harness::{Bench, both, setup_catalog};

/// (0) Spell with no text: the card the tests make.
const JOLT: &str = "vg-stamp-jolt";
/// (0) 1/9 Unit with Spell Damage +1.
const SAGE: &str = "vg-stamp-sage";

const MANA: i32 = 10;
const DAMAGE: i32 = 3;
const HEAL: i32 = 2;
const EFFECTS: i32 = 4;
const BASE_STEP: i32 = 1;

fn card(index: u32, id: &str, type_: &str, keywords: Value) -> CardDef {
    let face = if type_ == "Unit" {
        json!({ "attack": 1, "health": 9, "keywords": keywords, "text": id })
    } else {
        json!({ "keywords": keywords, "text": id })
    };
    json_as(json!({
        "id": id,
        "index": index.to_string(),
        "name": format!("{id} (VG stamp fixture)"),
        "set": "Core",
        "type": type_,
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": 0,
        "base": face.clone(),
        "radiant": face,
    }))
}

fn register() {
    setup_catalog();
    let mut catalog: CardDefs = registered_catalog().clone();
    for def in [
        card(5865303, JOLT, "Spell", json!([])),
        card(5865304, SAGE, "Unit", json!([{ "kind": "Spell Damage", "n": 1 }])),
    ] {
        catalog.insert(def.id.clone(), def);
    }
    register_catalog(catalog);
    let mut scripts: IndexMap<String, CardScripts> = registered_scripts().clone();
    for id in [JOLT, SAGE] {
        scripts.insert(id.to_string(), both(Script::default()));
    }
    register_scripts(scripts);
}

fn board(seed: &str, field: Value) -> Scenario {
    register();
    let mut s = scenario(json!({
        "seed": seed,
        "p1": { "field": field, "library": [JOLT, JOLT, JOLT], "mana": MANA },
        "p2": { "library": [JOLT, JOLT, JOLT], "mana": MANA },
    }));
    for player in [P1, P2] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

/// One effect for P1 outside any card, then settle; returns the rng draws it made.
fn run(s: &mut Scenario, effect: Effect) -> u32 {
    let state = s.state_mut();
    let before = state.rng_cursor;
    let mut bench = Bench::new(state);
    {
        let mut engine = bench.sink(state);
        {
            let mut ctx = make_context(
                &mut engine,
                None,
                HookOptions {
                    controller: Some(P1),
                    ..Default::default()
                },
            );
            (effect.apply)(&mut ctx);
        }
        settle(&mut engine, Default::default());
    }
    state.rng_cursor = bench.rng.cursor();
    state.rng_cursor - before
}

fn numbers(pairs: &[(&str, i32)]) -> IndexMap<String, i32> {
    pairs
        .iter()
        .map(|(key, value)| ((*key).to_string(), *value))
        .collect()
}

fn newest_in_hand(s: &Scenario) -> String {
    s.hand(P1).last().expect("a card in hand").id.clone()
}

mod r5865303_numbers_printed_as_a_card_is_made {
    use super::*;

    #[test]
    fn r5865303_the_made_card_carries_its_numbers_and_its_owner_sees_them() {
        let mut s = board("vg-stamp-made", json!([]));
        run(
            &mut s,
            effects::add_to_hand(AddToHandArgs {
                def_id: Some(JOLT.to_string()),
                stamped: Some(numbers(&[("damage", DAMAGE), ("heal", HEAL)])),
                ..Default::default()
            }),
        );
        let id = newest_in_hand(&s);
        assert_eq!(stamped_number(&s.card(&id), "damage"), Some(DAMAGE));
        assert_eq!(stamped_number(&s.card(&id), "heal"), Some(HEAL));
        assert_eq!(stamped_number(&s.card(&id), "cost"), None);
        let HandView::Cards(hand) = s.view(P1).you.hand else {
            panic!("the owner reads their hand");
        };
        let shown = hand.iter().find(|card| card.instance_id == id).expect("shown");
        assert_eq!(
            shown.stamped,
            Some(numbers(&[("damage", DAMAGE), ("heal", HEAL)]))
        );
        assert!(matches!(s.view(P2).opponent.hand, HandView::Count { .. }));
    }

    #[test]
    fn r5865303_a_copy_keeps_the_numbers() {
        let mut s = board("vg-stamp-copy", json!([]));
        run(
            &mut s,
            effects::add_to_hand(AddToHandArgs {
                def_id: Some(JOLT.to_string()),
                stamped: Some(numbers(&[("damage", DAMAGE)])),
                ..Default::default()
            }),
        );
        let original = newest_in_hand(&s);
        run(
            &mut s,
            effects::add_to_hand(AddToHandArgs {
                copy_of: Some(original.clone()),
                ..Default::default()
            }),
        );
        let copy = newest_in_hand(&s);
        assert_ne!(copy, original);
        assert_eq!(stamped_number(&s.card(&copy), "damage"), Some(DAMAGE));
    }

    #[test]
    fn r5865303_an_unstamped_card_serializes_without_the_field() {
        let mut s = board("vg-stamp-none", json!([]));
        run(
            &mut s,
            effects::add_to_hand(AddToHandArgs {
                def_id: Some(JOLT.to_string()),
                ..Default::default()
            }),
        );
        let id = newest_in_hand(&s);
        let json = serde_json::to_value(s.card(&id)).expect("serializes");
        assert!(json.get("stamped").is_none());
    }
}

mod r5865304_an_effect_fixed_at_random_as_the_card_is_made {
    use super::*;

    fn made_with_random(seed: &str) -> (Scenario, String, u32) {
        let mut s = board(seed, json!([]));
        let draws = run(
            &mut s,
            effects::add_to_hand(AddToHandArgs {
                def_id: Some(JOLT.to_string()),
                stamp_random: Some(StampRandom {
                    key: "effect".to_string(),
                    count: EFFECTS,
                }),
                ..Default::default()
            }),
        );
        let id = newest_in_hand(&s);
        (s, id, draws)
    }

    #[test]
    fn r5865304_one_of_the_effects_is_printed_and_the_same_seed_prints_the_same() {
        let (s, id, _) = made_with_random("vg-stamp-random");
        let pick = stamped_number(&s.card(&id), "effect").expect("fixed");
        assert!((0..EFFECTS).contains(&pick));
        let (again, again_id, _) = made_with_random("vg-stamp-random");
        assert_eq!(stamped_number(&again.card(&again_id), "effect"), Some(pick));
    }

    #[test]
    fn r5865304_a_later_stamp_does_not_roll_again() {
        let (mut s, id, _) = made_with_random("vg-stamp-kept");
        let pick = stamped_number(&s.card(&id), "effect");
        let draws = run(
            &mut s,
            effects::stamp(StampArgs {
                target: Some(TargetSpec::Instance {
                    instance_id: id.clone(),
                }),
                random: Some(StampRandom {
                    key: "effect".to_string(),
                    count: EFFECTS,
                }),
                ..Default::default()
            }),
        );
        assert_eq!(draws, 0);
        assert_eq!(stamped_number(&s.card(&id), "effect"), pick);
    }

    #[test]
    fn r5865304_an_unstamped_card_is_fixed_when_stamped_later_and_one_effect_draws_nothing() {
        let mut s = board("vg-stamp-late", json!([]));
        run(
            &mut s,
            effects::add_to_hand(AddToHandArgs {
                def_id: Some(JOLT.to_string()),
                ..Default::default()
            }),
        );
        let id = newest_in_hand(&s);
        let draws = run(
            &mut s,
            effects::stamp(StampArgs {
                target: Some(TargetSpec::Instance {
                    instance_id: id.clone(),
                }),
                random: Some(StampRandom {
                    key: "effect".to_string(),
                    count: 1,
                }),
                ..Default::default()
            }),
        );
        assert_eq!(draws, 0);
        assert_eq!(stamped_number(&s.card(&id), "effect"), Some(0));
    }
}

mod r5865308_improved_by_spell_damage_beyond_damage {
    use super::*;

    #[test]
    fn r5865308_a_number_rises_by_its_players_spell_damage() {
        let s = board("vg-stamp-sd", json!([SAGE, SAGE]));
        assert_eq!(improved_by_spell_damage(s.state(), P1, BASE_STEP), BASE_STEP + 2);
        assert_eq!(improved_by_spell_damage(s.state(), P2, BASE_STEP), BASE_STEP);
    }

    #[test]
    fn r5865308_never_below_zero() {
        let s = board("vg-stamp-zero", json!([]));
        assert_eq!(improved_by_spell_damage(s.state(), P1, -BASE_STEP), 0);
    }
}
