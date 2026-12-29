//! VG+ #14's crafted Field Spells, engine side (R9663071, R9663072, R10006000); the card's own file proves the effects.

use std::collections::BTreeSet;

use jackioh_engine::config::{FIELD_CRAFT_COSTS, FIELD_CRAFT_DURABILITY, FIELD_CRAFT_RADIANT_DURABILITY};
use jackioh_engine::subsystems::craft::{
    compile_crafted_def, compile_crafted_scripts, craft_id, validate_answer, validate_recipe,
};
use jackioh_engine::subsystems::field_craft::{
    FIELD_ACTIVATE, field_cost_named, field_names, field_offers, field_recipe, field_recipe_before_10006,
    field_words,
};
use jackioh_engine::testkit::*;
use jackioh_engine::wire::{CraftFieldOption, CraftRecipe, FaceKind, fill_params};

use crate::rules::fixtures::harness::setup_catalog;

const SECRETS: usize = 4;
const SEEDS: u32 = 200;

fn every_recipe() -> Vec<CraftRecipe> {
    let mut recipes = Vec::new();
    for cost in FIELD_CRAFT_COSTS {
        for first in CraftFieldOption::ALL {
            for second in CraftFieldOption::ALL {
                if first != second {
                    recipes.push(field_recipe(cost, [*first, *second]).expect("a known Cost"));
                }
            }
        }
    }
    recipes
}

#[test]
fn r9663071_every_pair_of_effects_at_every_cost_compiles_to_a_card_that_says_and_does_them() {
    setup_catalog();
    let mut ids = BTreeSet::new();
    for recipe in every_recipe() {
        assert_eq!(validate_recipe(&recipe, recipe.cost, None), Ok(()));
        let def = compile_crafted_def(&recipe);
        assert!(ids.insert(def.id.clone()), "{} is one card", def.id);
        assert_eq!(field_cost_named(&def.name), Some(recipe.cost));
        assert_eq!(def.type_, CardType::FieldSpell);
        assert_eq!(
            def.base.keywords,
            [Keyword::Durability {
                n: FIELD_CRAFT_DURABILITY
            }]
        );
        assert_eq!(
            def.radiant.keywords,
            [Keyword::Durability {
                n: FIELD_CRAFT_RADIANT_DURABILITY
            }]
        );
        let keys: Vec<&str> = def
            .params
            .iter()
            .flatten()
            .map(|param| param.key.as_str())
            .collect();
        assert_eq!(
            keys.iter().collect::<BTreeSet<_>>().len(),
            keys.len(),
            "a key each: {keys:?}"
        );
        for key in &keys {
            let used = [format!("{{{key}}}"), format!("{{{key}|")];
            assert!(
                used.iter().any(|form| def.base.text.contains(form)),
                "{key} in {}",
                def.base.text
            );
        }
        assert_eq!(
            def.base.text.matches('{').count(),
            keys.len(),
            "{}",
            def.base.text
        );
        let scripts = compile_crafted_scripts(&recipe);
        for face in [&scripts.base, &scripts.radiant] {
            let abilities: Vec<&str> = face
                .activations
                .iter()
                .map(|ability| ability.id.as_str())
                .collect();
            assert_eq!(abilities, [FIELD_ACTIVATE]);
        }
        assert_eq!(
            def.base.text.matches("Activate: ").count(),
            1,
            "{}",
            def.base.text
        );
        assert_eq!(def.base.text.lines().count(), 2, "{}", def.base.text);
    }
}

#[test]
fn r10005000_each_effect_reads_as_the_crafted_card_does_at_each_cost() {
    setup_catalog();
    for cost in FIELD_CRAFT_COSTS {
        for option in CraftFieldOption::ALL.iter().copied() {
            let other = if option == CraftFieldOption::LavaStream {
                CraftFieldOption::BurstingGeyser
            } else {
                CraftFieldOption::LavaStream
            };
            let def = compile_crafted_def(&field_recipe(cost, [option, other]).expect("a known Cost"));
            let filled = fill_params(&def, FaceKind::Base, None);
            let printed = filled.lines().find_map(|line| line.strip_prefix("Activate: "));
            let told = field_words(option, cost).expect("a known Cost");
            // R10006000: the one Activate says both effects, in order.
            let both = format!("{told} {}", field_words(other, cost).expect("a known Cost"));
            assert_eq!(Some(both.as_str()), printed, "{option:?} at ({cost})");
            assert!(!told.contains('{'), "{told}");
            // "1/1" is a copy's stats; any other slash would list more than one Cost's words.
            assert!(!told.replace("1/1", "").contains('/'), "{told}");
        }
    }
    let geyser = |cost| field_words(CraftFieldOption::BurstingGeyser, cost);
    for (cost, damage) in [(1, 2), (3, 4), (5, 6)] {
        assert_eq!(
            geyser(cost),
            Some(format!("Deal {damage} damage to all enemies."))
        );
    }
    assert_eq!(geyser(2), None, "no Field Spell is made at (2)");
}

/// R882, R767000: what a game from before the mark holds reads, compiles and is named as it was.
#[test]
fn r10006000_a_recipe_without_the_mark_is_the_card_it_was() {
    use CraftFieldOption::{LavaStream, SnappingPlants};
    setup_catalog();
    let pair = [SnappingPlants, LavaStream];
    let old = field_recipe_before_10006(3, pair).expect("a known Cost");
    let json = serde_json::to_string(&old).expect("a recipe serializes");
    assert_eq!(
        json,
        r#"{"cost":3,"type":"Field Spell","adjective":"Base","noun":"Walls","attack":0,"health":0,"keywords":[],"echo":0,"hats":[],"field":["Snapping Plants","Lava Stream"]}"#
    );
    assert_eq!(serde_json::from_str::<CraftRecipe>(&json).expect("it reads"), old);
    assert_eq!(craft_id(&old), "craft:#941f8fb782bc55b9");
    assert_eq!(validate_recipe(&old, old.cost, None), Ok(()));
    let text =
        "Durability 2\nActivate: Give your Units +{attack} Attack.\nActivate: Your hero gains {armor} Armor.";
    assert_eq!(compile_crafted_def(&old).base.text, text);
    let scripts = compile_crafted_scripts(&old);
    let abilities: Vec<&str> = scripts
        .base
        .activations
        .iter()
        .map(|ability| ability.id.as_str())
        .collect();
    assert_eq!(abilities, ["Snapping Plants", "Lava Stream"]);

    let new = field_recipe(3, pair).expect("a known Cost");
    assert_ne!(craft_id(&new), craft_id(&old));
    let unmarked = CraftRecipe {
        one_activate: Some(false),
        ..new.clone()
    };
    assert!(validate_recipe(&unmarked, new.cost, None).is_err());
    let plain = CraftRecipe { field: None, ..new };
    let refused = validate_recipe(&plain, plain.cost, None).expect_err("no Field Spell of effects");
    assert!(
        refused.iter().any(|reason| reason.contains("one Activate")),
        "{refused:?}"
    );
}

#[test]
fn r9663071_only_a_named_cost_with_two_different_effects_and_nothing_else_is_a_field_spell() {
    use CraftFieldOption::{BurstingGeyser, LavaStream, TreasureTrove};
    assert_eq!(field_names(), ["The River", "Base Walls", "The Fountain"]);
    assert_eq!(field_recipe(2, [BurstingGeyser, LavaStream]), None);
    let made = |options: [CraftFieldOption; 2]| field_recipe(3, options).expect("a known Cost");
    let good = made([BurstingGeyser, LavaStream]);
    for bad in [
        made([LavaStream, LavaStream]),
        CraftRecipe {
            cost: 5,
            ..good.clone()
        },
        CraftRecipe {
            type_: CardType::Spell,
            ..good.clone()
        },
        CraftRecipe {
            attack: 1,
            ..good.clone()
        },
    ] {
        assert!(validate_recipe(&bad, bad.cost, None).is_err(), "{bad:?}");
    }
    // One effect or three is no recipe at all.
    for effects in [vec![LavaStream], vec![LavaStream, BurstingGeyser, TreasureTrove]] {
        let mut json = serde_json::to_value(&good).expect("a recipe serializes");
        json["field"] = serde_json::to_value(effects).expect("effects serialize");
        assert!(serde_json::from_value::<CraftRecipe>(json).is_err());
    }
    // Scratch Pad's editor makes none, and a recipe without effects reads as it always did (R882).
    assert!(validate_answer(&good, good.cost, None, None).is_err());
    let plain = CraftRecipe {
        field: None,
        one_activate: None,
        ..good.clone()
    };
    let json = serde_json::to_value(&plain).expect("a recipe serializes");
    assert!(json.get("field").is_none(), "no `field` key");
    assert!(json.get("oneActivate").is_none(), "no `oneActivate` key");
    assert_ne!(craft_id(&plain), craft_id(&good));
}

#[test]
fn r9663072_offers_are_three_different_effects_one_secret_at_least_when_they_are_open() {
    let secret: Vec<CraftFieldOption> = CraftFieldOption::ALL
        .iter()
        .copied()
        .filter(|option| option.is_secret())
        .collect();
    assert_eq!(secret.len(), SECRETS);
    let mut places = BTreeSet::new();
    let mut offered = BTreeSet::new();
    for cursor in 0..SEEDS {
        for secrets in [false, true] {
            for taken in [None, Some(CraftFieldOption::LavaStream), Some(secret[0])] {
                let offers = field_offers(&mut Rng::new("vgp-s04", cursor), secrets, taken);
                assert_eq!(offers.len(), DISCOVER_OPTIONS as usize);
                let names: BTreeSet<&str> = offers.iter().map(|option| option.as_str()).collect();
                assert_eq!(names.len(), offers.len(), "{names:?}");
                assert!(taken.is_none_or(|taken| !offers.contains(&taken)));
                let hidden = offers.iter().filter(|option| option.is_secret()).count();
                assert_eq!(hidden > 0, secrets);
                if secrets && hidden == 1 {
                    places.insert(offers.iter().position(|option| option.is_secret()));
                }
                offered.extend(names);
            }
        }
    }
    assert_eq!(places.len(), DISCOVER_OPTIONS as usize, "its place tells nothing");
    assert_eq!(
        offered.len(),
        CraftFieldOption::ALL.len(),
        "every effect comes up"
    );
}
