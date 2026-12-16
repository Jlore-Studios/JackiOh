//! Vainglorious engine D (issue #7768), the verbs its generated cards call, on `vgd-` fixtures, as the
//! engine never imports `crates/cards`. E16 (R7768002): "better in every way", a Unit pool relative to a
//! given Unit and the Transform into one of it (#112 Level Juice). E18 (R7768004): Craft an Item, a kind,
//! a Cost and one of five Items (#95).

use jackioh_engine::config::{CRAFT_ITEM_COSTS, CRAFT_ITEM_OFFERS, CRAFT_ITEM_ROWS};
use jackioh_engine::effects;
use jackioh_engine::effects::{better_in_every_way, craft_item_script};
use jackioh_engine::reduce::legal_actions;
use jackioh_engine::subsystems::craft::{
    compile_crafted_def, craft_id, craft_item_offers, item_row, validate_answer, validate_recipe,
};
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;
use jackioh_engine::wire::{ActionBody, CraftItemKind, CraftRecipe, Tag};

use crate::rules::fixtures::harness::{apply_now, setup_catalog};

/// A (60) 2/2 Common with 10 lines of code: the Unit made better.
const OLD: &str = "vgd-old";
/// (61) 3/3, 12 lines, Rare: better in every way, and rarer.
const RARER: &str = "vgd-rarer";
/// (61) 3/3, 12 lines, Common: better, but not rarer.
const SAME_RARITY: &str = "vgd-same-rarity";
/// (61) 2/5, 20 lines, Epic: no more Attack.
const NO_ATTACK: &str = "vgd-no-attack";
/// (61) 5/5, 10 lines, Epic: no more code.
const NO_CODE: &str = "vgd-no-code";
/// (62) 5/5, 30 lines, Mythic: two more, not one.
const TWO_MORE: &str = "vgd-two-more";
/// (61) 9/9, 30 lines, a Legendary token: no token is drawn.
const TOKEN: &str = "vgd-token";
/// A (70) 1/1 Rare with 1 line…
const LONE: &str = "vgd-lone";
/// …and its one better Unit, (71) 2/2 with 2 lines, a Common: no higher rarity exists, so it is drawn.
const LONE_BETTER: &str = "vgd-lone-better";
/// A (80) 1/1 nothing beats.
const TOP: &str = "vgd-top";
/// A Spell: Transform a Unit into one better in every way, keeping its face (#112's base).
const JUICE: &str = "vgd-juice";
/// `JUICE`, made Radiant (#112's Radiant face).
const RADIANT_JUICE: &str = "vgd-juice-radiant";
/// A Spell running `craft_item_script` (#95's base face).
const CRAFTER: &str = "vgd-craft-item";
/// `CRAFTER` on its Radiant face.
const RADIANT_CRAFTER: &str = "vgd-craft-item-radiant";

fn unit(index: u32, id: &str, cost: i32, stats: (i32, i32), loc: i32, rarity: &str, token: bool) -> CardDef {
    let face = json!({ "attack": stats.0, "health": stats.1, "keywords": [], "text": id });
    json_as(json!({
        "id": id,
        "index": index.to_string(),
        "name": format!("{id} (engine D fixture)"),
        "set": "Core",
        "type": "Unit",
        "tags": [],
        "rarity": if token { "Token" } else { rarity },
        "printedRarity": rarity,
        "token": token,
        "cost": cost,
        "loc": loc,
        "base": face.clone(),
        "radiant": face,
    }))
}

fn spell(index: u32, id: &str) -> CardDef {
    let face = json!({ "keywords": [], "text": id });
    json_as(json!({
        "id": id,
        "index": index.to_string(),
        "name": format!("{id} (engine D fixture)"),
        "set": "Core",
        "type": "Spell",
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": 0,
        "base": face.clone(),
        "radiant": face,
    }))
}

fn juice(radiant: bool) -> CardScripts {
    let script = Script {
        targets: vec![TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit"] }))],
        cry: Some(hook(move |_ctx| {
            let mut args = json!({ "target": { "of": "chosen" } });
            if radiant {
                args["radiant"] = json!(true);
            }
            vec![effects::transform_better(json_as(args))]
        })),
        ..Script::default()
    };
    CardScripts {
        base: script.clone(),
        radiant: script,
    }
}

fn register() {
    setup_catalog();
    let mut catalog: CardDefs = registered_catalog().clone();
    for def in [
        unit(7768000, OLD, 60, (2, 2), 10, "Common", false),
        unit(7768001, RARER, 61, (3, 3), 12, "Rare", false),
        unit(7768002, SAME_RARITY, 61, (3, 3), 12, "Common", false),
        unit(7768003, NO_ATTACK, 61, (2, 5), 20, "Epic", false),
        unit(7768004, NO_CODE, 61, (5, 5), 10, "Epic", false),
        unit(7768005, TWO_MORE, 62, (5, 5), 30, "Mythic", false),
        unit(7768006, TOKEN, 61, (9, 9), 30, "Legendary", true),
        unit(7768007, LONE, 70, (1, 1), 1, "Rare", false),
        unit(7768008, LONE_BETTER, 71, (2, 2), 2, "Common", false),
        unit(7768009, TOP, 80, (1, 1), 1, "Common", false),
        spell(7768010, JUICE),
        spell(7768011, RADIANT_JUICE),
        spell(7768012, CRAFTER),
        spell(7768013, RADIANT_CRAFTER),
    ] {
        catalog.insert(def.id.clone(), def);
    }
    register_catalog(catalog);
    let mut scripts: IndexMap<String, CardScripts> = registered_scripts().clone();
    scripts.insert(JUICE.to_string(), juice(false));
    scripts.insert(RADIANT_JUICE.to_string(), juice(true));
    for (id, radiant) in [(CRAFTER, false), (RADIANT_CRAFTER, true)] {
        let script = craft_item_script(radiant);
        scripts.insert(
            id.to_string(),
            CardScripts {
                base: script.clone(),
                radiant: script,
            },
        );
    }
    register_scripts(scripts);
}

fn board(p1: Value, p2: Value) -> Scenario {
    register();
    let mut s = scenario(json!({ "seed": "vgd", "p1": p1, "p2": p2 }));
    for player in [P1, P2] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

fn better_ids(def_id: &str) -> Vec<String> {
    let def = registered_catalog().get(def_id).expect("a fixture").clone();
    better_in_every_way(&def, None)
        .into_iter()
        .map(|def| def.id.clone())
        .collect()
}

mod r7768002_better_in_every_way {
    use super::*;

    #[test]
    fn r7768002_the_pool_costs_one_more_with_higher_stats_more_code_and_a_higher_rarity_where_one_exists() {
        register();
        assert_eq!(
            better_ids(OLD),
            vec![RARER.to_string()],
            "the rarer of the two better Units"
        );
        assert_eq!(
            better_ids(LONE),
            vec![LONE_BETTER.to_string()],
            "no higher rarity exists, so a lower one is drawn"
        );
        assert!(better_ids(TOP).is_empty(), "nothing beats it");
    }

    #[test]
    fn r7768002_a_unit_on_the_field_becomes_one_better_in_its_place() {
        let mut s = board(
            json!({ "hand": [JUICE], "library": [TOP, TOP] }),
            json!({ "field": [OLD], "library": [TOP, TOP] }),
        );
        let target = s.unit_at(P2, 1).id;
        s.play(JUICE, pick::targets(pick::id(&target)));
        let now = s.unit_at(P2, 1);
        assert_eq!(now.def_id, RARER, "better in every way, in place");
        assert!(!now.radiant, "the base face keeps its face");
    }

    #[test]
    fn r7768002_a_hand_unit_keeps_its_place_and_radiant_makes_it_radiant() {
        let mut s = board(
            json!({ "hand": [TOP, OLD, TOP], "library": [TOP, TOP] }),
            json!({ "library": [TOP, TOP] }),
        );
        let id = s.hand(P1)[1].id.clone();
        apply_now(
            s.state_mut(),
            effects::transform_better(json_as(json!({
                "target": { "of": "instance", "instanceId": id },
                "radiant": true,
            }))),
        );
        let hand = s.hand(P1);
        assert_eq!(hand.len(), 3);
        assert_eq!(hand[1].def_id, RARER, "the middle card, transformed where it was");
        assert!(hand[1].radiant, "#112's Radiant face makes it Radiant");
        assert_eq!(hand[0].def_id, TOP);
        assert_eq!(hand[2].def_id, TOP);
    }

    #[test]
    fn r7768002_none_better_does_nothing_and_draws_nothing() {
        let mut s = board(
            json!({ "hand": [RADIANT_JUICE], "library": [TOP, TOP] }),
            json!({ "field": [TOP], "library": [TOP, TOP] }),
        );
        let target = s.unit_at(P2, 1).id;
        let cursor = s.state().rng_cursor;
        s.play(RADIANT_JUICE, pick::targets(pick::id(&target)));
        assert_eq!(s.unit_at(P2, 1).id, target, "the Unit stays");
        assert_eq!(s.unit_at(P2, 1).def_id, TOP);
        assert_eq!(s.state().rng_cursor, cursor, "R129: no draw");
    }
}

fn offered(s: &Scenario) -> Vec<String> {
    let pending = s.state().pending.clone().expect("a prompt is open");
    pending
        .options
        .iter()
        .filter_map(|option| match &option.selection {
            Selection::Mode { option } => Some(option.clone()),
            _ => None,
        })
        .collect()
}

/// p1 plays `crafter` and answers its kind and Cost steps; the Items step is open.
fn crafting(crafter: &str, kind: CraftItemKind, cost: i32) -> Scenario {
    let mut s = board(
        json!({ "hand": [crafter], "mana": 10, "library": [TOP, TOP] }),
        json!({ "library": [TOP, TOP] }),
    );
    s.play(crafter, json!({}));
    let kinds = offered(&s);
    let expected: Vec<String> = CRAFT_ITEM_ROWS
        .iter()
        .map(|row| row.kind.as_str().to_string())
        .collect();
    assert_eq!(kinds, expected, "the five kinds, in the table's order");
    s.answer(json!([kind.as_str()]));
    let costs = offered(&s);
    let expected: Vec<String> = CRAFT_ITEM_COSTS.iter().map(i32::to_string).collect();
    assert_eq!(costs, expected, "five Costs");
    s.answer(json!([cost.to_string()]));
    s
}

mod r7768004_craft_an_item {
    use super::*;

    #[test]
    fn r7768004_each_kind_offers_five_items_of_its_frame_at_each_cost() {
        register();
        let mut rng = Rng::new("vgd", 0);
        for row in CRAFT_ITEM_ROWS {
            for cost in CRAFT_ITEM_COSTS {
                let offers = craft_item_offers(&mut rng, row.kind, cost);
                // Five from (1) up; at (0) the budget fits fewer for some kinds, never none.
                if cost > 0 {
                    assert_eq!(
                        offers.len(),
                        CRAFT_ITEM_OFFERS,
                        "{} at ({cost})",
                        row.kind.as_str()
                    );
                } else {
                    assert!(
                        !offers.is_empty() && offers.len() <= CRAFT_ITEM_OFFERS,
                        "{} at (0)",
                        row.kind.as_str()
                    );
                }
                let mut pairs = Vec::new();
                for recipe in &offers {
                    assert_eq!(validate_recipe(recipe, cost, None), Ok(()), "{recipe:?}");
                    assert_eq!(recipe.item, Some(row.kind));
                    assert_eq!(recipe.type_, row.type_);
                    assert_eq!(recipe.cost, cost);
                    let hat = &recipe.hats[0];
                    assert!(row.hats.contains(&hat.hat), "{recipe:?}");
                    assert!(row.verbs.contains(&hat.effects[0].verb), "{recipe:?}");
                    pairs.push((hat.hat, hat.effects[0].verb));
                    let def = compile_crafted_def(recipe);
                    assert_eq!(def.tags, vec![Tag::Item, row.kind.tag()], "an Item of its kind");
                    assert_eq!(def.set, SetName::Vainglorious);
                }
                let mut unique = pairs.clone();
                unique.sort();
                unique.dedup();
                assert_eq!(unique.len(), pairs.len(), "no two of the same hat and verb");
            }
        }
    }

    #[test]
    fn r7768004_an_item_keeps_its_kinds_frame_and_other_recipes_keep_their_ids() {
        register();
        let mut rng = Rng::new("vgd", 1);
        let recipe = craft_item_offers(&mut rng, CraftItemKind::Consumable, 2).remove(0);
        let mut wrong_type = recipe.clone();
        wrong_type.type_ = CardType::FieldSpell;
        assert!(
            validate_recipe(&wrong_type, 2, None).is_err(),
            "a Consumable is a Spell"
        );
        let mut wrong_verb = recipe.clone();
        wrong_verb.hats[0].effects[0].verb = jackioh_engine::wire::CraftVerb::Destroy;
        wrong_verb.hats[0].effects[0].n = None;
        assert!(
            validate_recipe(&wrong_verb, 2, None).is_err(),
            "a Consumable uses no Destroy"
        );
        // R882: a recipe with no kind serializes as before, so its id is unchanged.
        let mut plain: CraftRecipe = recipe.clone();
        plain.item = None;
        let value = serde_json::to_value(&plain).expect("a recipe serializes");
        assert!(value.get("item").is_none(), "no `item` key");
        assert_ne!(
            craft_id(&plain),
            craft_id(&recipe),
            "the kind is part of an Item's id"
        );
        assert_eq!(item_row(CraftItemKind::Power).kind, CraftItemKind::Power);
        // M #17's editor answers no Item: only the Discover makes one.
        assert_eq!(validate_recipe(&recipe, 2, None), Ok(()));
        assert!(
            validate_answer(&recipe, 2, None, None).is_err(),
            "the editor crafts no Item"
        );
        assert_eq!(
            validate_answer(&plain, 2, None, None),
            validate_recipe(&plain, 2, None)
        );
    }

    #[test]
    fn r7768004_the_chain_adds_the_item_picked_and_it_plays_as_one() {
        let mut s = crafting(CRAFTER, CraftItemKind::Crystal, 3);
        let items = offered(&s);
        assert_eq!(items.len(), CRAFT_ITEM_OFFERS, "five Items");
        let pending = s.state().pending.clone().expect("the Items step");
        assert_eq!(pending.kind, PromptKind::Discover);
        assert!(
            pending.options.iter().all(|option| option.radiant.is_none()),
            "base faces"
        );
        for id in &items {
            let def = s
                .state()
                .transient_defs
                .get(id)
                .expect("each Item is minted to show");
            assert_eq!(def.tags, vec![Tag::Item, Tag::CrystalItem]);
            assert_eq!(def.cost, CardCost::Fixed(3));
        }
        // The AI's legal moves answer each step.
        assert!(
            legal_actions(s.state(), P1)
                .iter()
                .any(|action| matches!(action, ActionBody::Answer { .. })),
            "the policy can pick an Item"
        );
        let picked = items[2].clone();
        s.answer(json!([picked]));
        let hand = s.hand(P1);
        let item = hand
            .iter()
            .find(|card| card.def_id == picked)
            .expect("the Item picked is in hand");
        assert!(!item.radiant);
        // It plays as a Field Spell of the set's Items.
        let id = item.id.clone();
        s.play(id.as_str(), json!({}));
        assert!(
            s.state().players[P1]
                .backrow
                .iter()
                .flatten()
                .any(|card| card.def_id == picked),
            "the crafted Crystal Item stands in the backrow"
        );
    }

    #[test]
    fn r7768004_the_radiant_face_offers_and_adds_a_radiant_item() {
        let mut s = crafting(RADIANT_CRAFTER, CraftItemKind::Consumable, 1);
        let pending = s.state().pending.clone().expect("the Items step");
        assert!(
            pending.options.iter().all(|option| option.radiant == Some(true)),
            "Radiant faces shown"
        );
        let picked = offered(&s)[0].clone();
        s.answer(json!([picked]));
        let item = s
            .hand(P1)
            .into_iter()
            .find(|card| card.def_id == picked)
            .expect("in hand");
        assert!(item.radiant, "a Radiant Item");
    }
}
