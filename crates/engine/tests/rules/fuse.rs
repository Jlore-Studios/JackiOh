//! Fuse and Craft a Card: SPEC §6.3's Fuse row by R77 (R0077.md, with R65's cost cap), a test per clause in
//! order. Fixtures are local (`fu-` from 1501); radiant stats are deliberately *not* double the base, so the
//! two-face clause shows.

use jackioh_engine::catalog::def_of;
use jackioh_engine::effects::damage;
use jackioh_engine::layers::unit_view;
use jackioh_engine::mana::{effective_cost, printed_cost};
use jackioh_engine::resolve::{HookName, HookOptions, run_hook};
use jackioh_engine::scripts::script_of;
use jackioh_engine::subsystems::fuse::{FuseArgs, fuse};
use jackioh_engine::testkit::*;
use jackioh_engine::traps::fire_traps_for;
use jackioh_engine::wire::PlayerId::{P1, P2};
use jackioh_engine::zones::card_at;

use crate::rules::fixtures::harness::{
    Bench, both, events_of_type, in_hand, json_of, live, live_mut, matches_object, new_game, put_at, slot,
};

fn def(name: &str, index: i32, type_: &str, extra: Value) -> CardDef {
    let mut card = json!({
        "id": format!("fu-{name}"),
        "index": index.to_string(),
        "name": format!("{name} (fuse)"),
        "set": "Core",
        "type": type_,
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": 1,
        "base": { "keywords": [], "text": format!("{name} base") },
        "radiant": { "keywords": [], "text": format!("{name} radiant") },
    });
    if let (Some(card), Some(extra)) = (card.as_object_mut(), extra.as_object()) {
        for (key, value) in extra {
            card.insert(key.clone(), value.clone());
        }
    }
    json_as(card)
}

/// Half of every fusion; its radiant face neither doubles the base nor keeps its keywords.
fn ingredient_a() -> CardDef {
    def(
        "ingredient-a",
        1501,
        "Unit",
        json!({
            "tags": ["Human"],
            "rarity": "Rare",
            "cost": 2,
            "base": { "attack": 2, "health": 3, "keywords": [{ "kind": "Taunt" }], "text": "2/3 Taunt" },
            "radiant": {
                "attack": 3,
                "health": 9,
                "keywords": [{ "kind": "Taunt" }, { "kind": "Divine Shield" }],
                "text": "3/9 Taunt, Divine Shield",
            },
        }),
    )
}

/// The other half, again not a doubling.
fn ingredient_b() -> CardDef {
    def(
        "ingredient-b",
        1502,
        "Unit",
        json!({
            "tags": ["Felinor"],
            "cost": 1,
            "base": { "attack": 1, "health": 1, "keywords": [{ "kind": "Rush" }], "text": "1/1 Rush" },
            "radiant": { "attack": 5, "health": 2, "keywords": [{ "kind": "Rush" }, { "kind": "Cleave" }], "text": "5/2 Rush, Cleave" },
        }),
    )
}

/// 4-cost: one fusion's printed costs pass FUSE_COST_CAP.
fn pricey() -> CardDef {
    def(
        "pricey",
        1503,
        "Unit",
        json!({
            "cost": 4,
            "base": { "attack": 1, "health": 1, "keywords": [], "text": "1/1" },
            "radiant": { "attack": 2, "health": 2, "keywords": [], "text": "2/2" },
        }),
    )
}

/// R65: an X card's printed cost is its instance's X.
fn x_unit() -> CardDef {
    def(
        "x-unit",
        1504,
        "Unit",
        json!({
            "cost": "X",
            "base": { "attack": 1, "health": 1, "keywords": [], "text": "1/1 X" },
            "radiant": { "attack": 2, "health": 2, "keywords": [], "text": "2/2 X" },
        }),
    )
}

/// R65: an embiggen card's printed cost is its played price.
fn embiggen_unit() -> CardDef {
    def(
        "embiggen-unit",
        1505,
        "Unit",
        json!({
            "cost": { "base": 2, "embiggen": 4 },
            "base": { "attack": 1, "health": 1, "keywords": [], "text": "1/1 embiggen" },
            "radiant": { "attack": 2, "health": 2, "keywords": [], "text": "2/2 embiggen" },
        }),
    )
}

/// A Field Spell, so "its type is the target's" overrides a type.
fn fieldy() -> CardDef {
    def("fieldy", 1506, "Field Spell", json!({ "cost": 1 }))
}

fn spell_a() -> CardDef {
    def("spell-a", 1507, "Spell", json!({}))
}
fn spell_b() -> CardDef {
    def("spell-b", 1508, "Spell", json!({}))
}
fn spell_c() -> CardDef {
    def("spell-c", 1509, "Spell", json!({}))
}

/// Traps on two different events, and a Field Trap (§5.1).
fn trap_played() -> CardDef {
    def("trap-played", 1510, "Trap", json!({ "cost": 1 }))
}
fn trap_attack() -> CardDef {
    def("trap-attack", 1511, "Trap", json!({ "cost": 1 }))
}
fn field_trap_played() -> CardDef {
    def("field-trap-played", 1512, "Field Trap", json!({ "cost": 1 }))
}

/// R1177000: tokens with the token flag, rarity and tag (§7); the first is a Felinor too, so the tag
/// union's other tags show.
fn token_unit() -> CardDef {
    def(
        "token-unit",
        1513,
        "Unit",
        json!({
            "tags": ["Felinor", "Token"],
            "rarity": "Token",
            "token": true,
            "base": { "attack": 1, "health": 1, "keywords": [], "text": "" },
            "radiant": { "attack": 2, "health": 2, "keywords": [], "text": "" },
        }),
    )
}
fn token_unit_b() -> CardDef {
    def(
        "token-unit-b",
        1514,
        "Unit",
        json!({
            "tags": ["Token"],
            "rarity": "Token",
            "token": true,
            "base": { "attack": 2, "health": 2, "keywords": [], "text": "" },
            "radiant": { "attack": 4, "health": 4, "keywords": [], "text": "" },
        }),
    )
}

fn defs() -> Vec<CardDef> {
    vec![
        ingredient_a(),
        ingredient_b(),
        token_unit(),
        token_unit_b(),
        pricey(),
        x_unit(),
        embiggen_unit(),
        fieldy(),
        spell_a(),
        spell_b(),
        spell_c(),
        trap_played(),
        trap_attack(),
        field_trap_played(),
    ]
}

/// `amount` to the enemy hero: a concatenated list's visible act.
fn hit(amount: i32) -> Option<Hook> {
    Some(hook(move |_ctx| {
        vec![damage(json_as(
            json!({ "to": { "of": "enemyHero" }, "amount": amount }),
        ))]
    }))
}

fn trap(id: &str, on: GameEventType, amount: i32) -> CardScripts {
    both(Script {
        triggers: vec![TriggerDef::new(id, &[on], move |_ctx, _event| {
            vec![damage(json_as(
                json!({ "to": { "of": "enemyHero" }, "amount": amount }),
            ))]
        })],
        ..Script::default()
    })
}

fn scripts() -> Vec<(String, CardScripts)> {
    vec![
        // Base Cries hit 1 and 2, Deaths 3 and 4, radiant ×10: the hero's health reads the pair.
        (
            ingredient_a().id,
            CardScripts {
                base: Script {
                    cry: hit(1),
                    death: hit(3),
                    ..Script::default()
                },
                radiant: Script {
                    cry: hit(10),
                    death: hit(30),
                    ..Script::default()
                },
            },
        ),
        (
            ingredient_b().id,
            CardScripts {
                base: Script {
                    cry: hit(2),
                    death: hit(4),
                    ..Script::default()
                },
                radiant: Script {
                    cry: hit(20),
                    death: hit(40),
                    ..Script::default()
                },
            },
        ),
        (trap_played().id, trap("on-play", GameEventType::CardPlayed, 1)),
        (
            trap_attack().id,
            trap("on-attack", GameEventType::AttackDeclared, 2),
        ),
        (
            field_trap_played().id,
            trap("on-play", GameEventType::CardPlayed, 5),
        ),
    ]
}

/// A game with this file's fixtures too (BUILD §0).
fn game(seed: &str) -> GameState {
    let mut state = new_game(seed, None);
    let mut catalog = registered_catalog().clone();
    for entry in defs() {
        catalog.insert(entry.id.clone(), entry);
    }
    register_catalog(catalog);
    let mut registered = registered_scripts().clone();
    registered.extend(scripts());
    register_scripts(registered);
    state.turn = 4;
    state.active = P1;
    state.phase = Phase::Main;
    state
}

fn keyword_kinds(keywords: &[Keyword]) -> Vec<String> {
    let mut kinds: Vec<String> = keywords
        .iter()
        .filter_map(|keyword| serde_json::to_value(keyword).ok())
        .filter_map(|keyword| keyword["kind"].as_str().map(str::to_string))
        .collect();
    kinds.sort();
    kinds
}

fn fuse_in(state: &mut GameState, sink: &mut Bench, args: Value) -> Option<CardInstance> {
    let args: FuseArgs = json_as(args);
    fuse(&mut sink.sink(state), args)
}

fn fuse_fresh(state: &mut GameState, args: Value) -> Option<CardInstance> {
    let mut sink = Bench::new(state);
    fuse_in(state, &mut sink, args)
}

fn put_radiant(state: &mut GameState, def_id: &str, at: ZoneSlot) -> CardInstance {
    let card = put_at(state, def_id, at);
    live_mut(state, &card.id).radiant = true;
    live(state, &card.id)
}

fn first_in_hand(state: &mut GameState, def_id: &str, what: &str) -> CardInstance {
    in_hand(state, def_id, P1, 1)
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("expected {what}"))
}

fn sorted_keys(defs: &IndexMap<String, CardDef>) -> Vec<String> {
    let mut keys: Vec<String> = defs.keys().cloned().collect();
    keys.sort();
    keys
}

fn sorted(mut ids: Vec<String>) -> Vec<String> {
    ids.sort();
    ids
}

fn stats(state: &GameState, card: &CardInstance) -> (i32, i32) {
    let view = unit_view(state, card);
    (view.attack, view.max_health)
}

fn played_by_p2() -> GameEvent {
    json_as(json!({
        "type": "cardPlayed",
        "player": "p2",
        "instanceId": "c999",
        "defId": ingredient_a().id,
        "costPaid": 1,
    }))
}

mod fuse_the_transient_definition_r77_m3_t7 {
    use super::*;

    #[test]
    fn r77_fuse_creates_a_transient_definition_and_registers_its_new_def_id_in_state_transient_defs() {
        let mut state = game("fuse-transient");
        let target = put_at(&mut state, &ingredient_a().id, slot(P1, Row::Units, 1));
        let food = put_at(&mut state, &ingredient_b().id, slot(P1, Row::Units, 2));

        assert!(state.transient_defs.is_empty());
        let result = must(
            fuse_fresh(
                &mut state,
                json!({ "ingredients": [target, food], "target": target }),
            ),
            "a fusion",
        );

        // No catalog id: it lives in the state, where `defOf` looks first (§10.1).
        assert_ne!(result.def_id, ingredient_a().id);
        assert_eq!(sorted_keys(&state.transient_defs), vec![result.def_id.clone()]);
        assert_eq!(
            state.transient_defs.get(&result.def_id).map(|def| def.id.clone()),
            Some(result.def_id.clone())
        );
        assert_eq!(
            json_of(def_of(Some(&state), &result.def_id)),
            json_of(&state.transient_defs[&result.def_id])
        );

        // A second fusion is its own definition: the first is never edited (§10.1).
        let other = put_at(&mut state, &ingredient_a().id, slot(P1, Row::Units, 3));
        let other_food = put_at(&mut state, &ingredient_b().id, slot(P1, Row::Units, 4));
        let second = must(
            fuse_fresh(
                &mut state,
                json!({ "ingredients": [other, other_food], "target": other }),
            ),
            "a second fusion",
        );
        assert_ne!(second.def_id, result.def_id);
        assert_eq!(
            sorted_keys(&state.transient_defs),
            sorted(vec![result.def_id.clone(), second.def_id.clone()])
        );
    }

    #[test]
    fn r77_sums_the_ingredients_base_attack_and_health_and_does_the_same_with_the_radiant_forms() {
        let mut state = game("fuse-both-faces");
        let target = put_at(&mut state, &ingredient_a().id, slot(P1, Row::Units, 1)); // base 2/3, radiant 3/9
        let food = put_at(&mut state, &ingredient_b().id, slot(P1, Row::Units, 2)); // base 1/1, radiant 5/2

        let result = must(
            fuse_fresh(
                &mut state,
                json!({ "ingredients": [target, food], "target": target }),
            ),
            "a fusion",
        );
        let fused = def_of(Some(&state), &result.def_id).clone();

        // Each face fuses that face of every ingredient.
        assert_eq!((fused.base.attack, fused.base.health), (Some(3), Some(4)));
        assert_eq!((fused.radiant.attack, fused.radiant.health), (Some(8), Some(11)));

        // Read by the layers (§10.4 layer 1), on the instance's running face.
        assert!(!result.radiant);
        assert_eq!(stats(&state, &live(&state, &result.id)), (3, 4));
        live_mut(&mut state, &result.id).radiant = true;
        assert_eq!(stats(&state, &live(&state, &result.id)), (8, 11));
    }

    #[test]
    fn r77_unions_the_base_keywords_keeps_the_targets_tags_and_takes_the_radiant_keywords_from_the_radiant_forms()
     {
        let mut state = game("fuse-keywords");
        let target = put_at(&mut state, &ingredient_a().id, slot(P1, Row::Units, 1)); // Taunt / Taunt + Divine Shield
        let food = put_at(&mut state, &ingredient_b().id, slot(P1, Row::Units, 2)); // Rush / Rush + Cleave

        let result = must(
            fuse_fresh(
                &mut state,
                json!({ "ingredients": [target, food], "target": target }),
            ),
            "a fusion",
        );
        let fused = def_of(Some(&state), &result.def_id).clone();

        assert_eq!(keyword_kinds(&fused.base.keywords), vec!["Rush", "Taunt"]);
        assert_eq!(
            keyword_kinds(&fused.radiant.keywords),
            vec!["Cleave", "Divine Shield", "Rush", "Taunt"]
        );
        assert_eq!(
            keyword_kinds(&fused.base.keywords)
                .iter()
                .filter(|kind| *kind == "Taunt")
                .count(),
            1
        );
        let mut tags: Vec<String> = json_of(&fused.tags)
            .as_array()
            .map(|tags| {
                tags.iter()
                    .filter_map(|tag| tag.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        tags.sort();
        assert_eq!(tags, vec!["Human"]);
    }

    #[test]
    fn r77_concatenates_the_base_scripts_so_both_ingredients_cry_and_death_lists_run() {
        let mut state = game("fuse-scripts");
        let mut sink = Bench::new(&state);
        let target = put_at(&mut state, &ingredient_a().id, slot(P1, Row::Units, 1)); // Cry 1, Death 3
        let food = put_at(&mut state, &ingredient_b().id, slot(P1, Row::Units, 2)); // Cry 2, Death 4

        let result = must(
            fuse_in(
                &mut state,
                &mut sink,
                json!({ "ingredients": [target, food], "target": target }),
            ),
            "a fusion",
        );
        let fused_scripts = script_of(&state, result.def_id.as_str());
        assert!(fused_scripts.base.cry.is_some());
        assert!(fused_scripts.base.death.is_some());

        let card = live(&state, &result.id);
        run_hook(
            &mut sink.sink(&mut state),
            &card,
            HookName::Cry,
            HookOptions::default(),
        );
        assert_eq!(state.players.p2.hero.health, HERO_HEALTH - 3); // 1 + 2

        let card = live(&state, &result.id);
        run_hook(
            &mut sink.sink(&mut state),
            &card,
            HookName::Death,
            HookOptions::default(),
        );
        assert_eq!(state.players.p2.hero.health, HERO_HEALTH - 3 - 7); // 3 + 4
    }

    #[test]
    fn r77_concatenates_the_radiant_scripts_separately_so_a_radiant_fusion_runs_the_radiant_texts() {
        let mut state = game("fuse-radiant-scripts");
        let mut sink = Bench::new(&state);
        let target = put_radiant(&mut state, &ingredient_a().id, slot(P1, Row::Units, 1)); // radiant Cry 10
        let food = put_at(&mut state, &ingredient_b().id, slot(P1, Row::Units, 2)); // radiant Cry 20

        let result = must(
            fuse_in(
                &mut state,
                &mut sink,
                json!({ "ingredients": [target, food], "target": target }),
            ),
            "a fusion",
        );
        assert!(result.radiant);

        // The running face is the radiant one (§5.2), whose texts fused.
        let card = live(&state, &result.id);
        run_hook(
            &mut sink.sink(&mut state),
            &card,
            HookName::Cry,
            HookOptions::default(),
        );
        assert_eq!(state.players.p2.hero.health, HERO_HEALTH - 30); // 10 + 20

        live_mut(&mut state, &result.id).radiant = false;
        let card = live(&state, &result.id);
        run_hook(
            &mut sink.sink(&mut state),
            &card,
            HookName::Cry,
            HookOptions::default(),
        );
        assert_eq!(state.players.p2.hero.health, HERO_HEALTH - 30 - 3); // 1 + 2
    }

    #[test]
    fn r77_cards_fused_together_cost_min_sum_of_the_printed_costs_fuse_cost_cap() {
        let mut under = game("fuse-cost-under");
        let a = first_in_hand(&mut under, &ingredient_a().id, "a (2) Cost card");
        let b = first_in_hand(&mut under, &ingredient_b().id, "a (1) Cost card");
        let cheap = must(
            fuse_fresh(&mut under, json!({ "ingredients": [a, b], "toHand": "p1" })),
            "a fusion",
        );
        assert_eq!(json_of(def_of(Some(&under), &cheap.def_id).cost), json!(3));
        const { assert!(3 < FUSE_COST_CAP) };

        let mut over = game("fuse-cost-capped");
        let a = first_in_hand(&mut over, &ingredient_a().id, "a (2) Cost card");
        let b = first_in_hand(&mut over, &pricey().id, "a (4) Cost card");
        let capped = must(
            fuse_fresh(&mut over, json!({ "ingredients": [a, b], "toHand": "p1" })),
            "a fusion",
        );
        assert_eq!(
            json_of(def_of(Some(&over), &capped.def_id).cost),
            json!(FUSE_COST_CAP)
        );
    }

    #[test]
    fn r10343000_cards_fused_together_cost_5_at_most() {
        assert_eq!(FUSE_COST_CAP, 5);
        let mut at = game("fuse-cost-at-5");
        let x = first_in_hand(&mut at, &pricey().id, "a (4) Cost card");
        let y = first_in_hand(&mut at, &ingredient_b().id, "a (1) Cost card");
        let fused = must(
            fuse_fresh(&mut at, json!({ "ingredients": [x, y], "toHand": "p1" })),
            "a fusion",
        );
        assert_eq!(json_of(def_of(Some(&at), &fused.def_id).cost), json!(5));
    }

    #[test]
    fn r77_sums_the_printed_costs_per_r65_an_x_card_counts_its_x_and_an_embiggen_card_its_price() {
        for (embiggened, price) in [(false, 2), (true, 4)] {
            let mut state = game("fuse-cost-r65");
            let x = first_in_hand(&mut state, &x_unit().id, "an X card");
            live_mut(&mut state, &x.id).x = Some(1);
            let x = live(&state, &x.id);
            let big = first_in_hand(&mut state, &embiggen_unit().id, "an embiggen card");
            live_mut(&mut state, &big.id).embiggened = Some(embiggened);
            let big = live(&state, &big.id);

            assert_eq!(printed_cost(&state, &x), 1);
            assert_eq!(printed_cost(&state, &big), price);
            let fused = must(
                fuse_fresh(&mut state, json!({ "ingredients": [x, big], "toHand": "p1" })),
                "a fusion",
            );
            assert_eq!(
                json_of(def_of(Some(&state), &fused.def_id).cost),
                json!(std::cmp::min(1 + price, FUSE_COST_CAP))
            );
        }
    }

    #[test]
    fn r77_takes_the_targets_type_when_an_ingredient_is_a_target_on_the_field() {
        let mut state = game("fuse-type-target");
        let target = put_at(&mut state, &ingredient_a().id, slot(P1, Row::Units, 1)); // Unit
        let food = first_in_hand(&mut state, &fieldy().id, "a Field Spell ingredient"); // Field Spell

        let result = must(
            fuse_fresh(
                &mut state,
                json!({ "ingredients": [target, food], "target": target }),
            ),
            "a fusion",
        );
        assert_eq!(json_of(def_of(Some(&state), &result.def_id).type_), json!("Unit"));
    }

    #[test]
    fn r77_takes_the_ingredients_shared_type_when_there_is_no_target_on_the_field() {
        let mut state = game("fuse-type-shared");
        let a = first_in_hand(&mut state, &spell_a().id, "a Spell");
        let b = first_in_hand(&mut state, &spell_b().id, "another Spell");

        let crafted = must(
            fuse_fresh(&mut state, json!({ "ingredients": [a, b], "toHand": "p1" })),
            "a crafted card",
        );
        assert_eq!(
            json_of(def_of(Some(&state), &crafted.def_id).type_),
            json!("Spell")
        );
    }

    #[test]
    fn r77_makes_the_result_a_field_trap_when_an_ingredient_is_one_and_no_target_is_on_the_field() {
        let mut state = game("fuse-type-field-trap");
        let plain_trap = first_in_hand(&mut state, &trap_played().id, "a Trap");
        let field = first_in_hand(&mut state, &field_trap_played().id, "a Field Trap");

        let crafted = must(
            fuse_fresh(
                &mut state,
                json!({ "ingredients": [plain_trap, field], "toHand": "p1" }),
            ),
            "a crafted card",
        );
        assert_eq!(
            json_of(def_of(Some(&state), &crafted.def_id).type_),
            json!("Field Trap")
        );

        // Two plain Traps share a type and stay one (§5.1).
        let mut two = game("fuse-type-two-traps");
        let first = first_in_hand(&mut two, &trap_played().id, "a Trap");
        let second = first_in_hand(&mut two, &trap_attack().id, "another Trap");
        let plain_result = must(
            fuse_fresh(
                &mut two,
                json!({ "ingredients": [first, second], "toHand": "p1" }),
            ),
            "a crafted card",
        );
        assert_eq!(
            json_of(def_of(Some(&two), &plain_result.def_id).type_),
            json!("Trap")
        );
    }
}

// The kept instance; the ingredients cease to exist.

mod fuse_the_instance_the_result_keeps_r77_m3_t7 {
    use super::*;

    #[test]
    fn r77_keeps_the_target_instance_with_its_zone_position_damage_exertion_summoned_turn_counters_memory_and_radiant_flag()
     {
        let mut state = game("fuse-keeps-instance");
        let target = put_radiant(&mut state, &ingredient_a().id, slot(P1, Row::Units, 3));
        let food = put_at(&mut state, &ingredient_b().id, slot(P1, Row::Units, 1));

        {
            let card = live_mut(&mut state, &target.id);
            card.position = Some(Position::Def);
            card.damage = 2;
            card.exertion = Exertion {
                attacked: true,
                switched: false,
                attacks: None,
            };
            card.summoned_turn = Some(2);
            card.counters = json_as(json!({ "plague": 3, "grade": 1 }));
            card.memory = json_as(json!({ "meal": "felinor" }));
        }
        let target = live(&state, &target.id);

        let result = must(
            fuse_fresh(
                &mut state,
                json!({ "ingredients": [target, food], "target": target }),
            ),
            "a fusion",
        );

        assert_eq!(result.id, target.id);
        assert_eq!(
            result.zone,
            Zone::Field {
                player: P1,
                row: Row::Units,
                lane: 3,
            }
        );
        assert_eq!(
            card_at(&state, slot(P1, Row::Units, 3)).map(|card| card.id.clone()),
            Some(target.id.clone())
        );
        assert_eq!(result.position, Some(Position::Def));
        assert_eq!(result.damage, 2);
        assert_eq!(
            result.exertion,
            Exertion {
                attacked: true,
                switched: false,
                attacks: None,
            }
        );
        assert_eq!(result.summoned_turn, Some(2));
        assert_eq!(json_of(result.counters), json!({ "plague": 3, "grade": 1 }));
        assert_eq!(json_of(&result.memory), json!({ "meal": "felinor" }));
        assert!(result.radiant);
    }

    #[test]
    fn r77_sums_every_ingredients_buffs_and_unions_their_granted_keywords() {
        let mut state = game("fuse-buffs");
        let target = put_at(&mut state, &ingredient_a().id, slot(P1, Row::Units, 1));
        let food = put_at(&mut state, &ingredient_b().id, slot(P1, Row::Units, 2));

        {
            let card = live_mut(&mut state, &target.id);
            card.buffs = AttackHealth { attack: 1, health: 2 };
            card.granted_keywords = json_as(json!([{ "kind": "Lifesteal" }, { "kind": "Taunt" }]));
        }
        {
            let card = live_mut(&mut state, &food.id);
            card.buffs = AttackHealth {
                attack: 3,
                health: -1,
            };
            card.granted_keywords = json_as(json!([{ "kind": "Taunt" }, { "kind": "Charge" }]));
        }
        let target = live(&state, &target.id);
        let food = live(&state, &food.id);

        let result = must(
            fuse_fresh(
                &mut state,
                json!({ "ingredients": [target, food], "target": target }),
            ),
            "a fusion",
        );

        assert_eq!(result.buffs, AttackHealth { attack: 4, health: 1 });
        assert_eq!(
            keyword_kinds(&result.granted_keywords),
            vec!["Charge", "Lifesteal", "Taunt"]
        );
        // Layer 4 tops the fused printed stats (§10.4): 3/4 plus +4/+1.
        assert_eq!(stats(&state, &live(&state, &result.id)), (7, 5));
    }

    #[test]
    fn r77_leaves_every_other_field_of_the_kept_instance_unchanged_the_vanilla_flag_included_and_sums_its_stats_override_into_the_fused_face()
     {
        let mut state = game("fuse-other-fields");
        let target = put_at(&mut state, &ingredient_a().id, slot(P1, Row::Units, 1));
        let food = put_at(&mut state, &ingredient_b().id, slot(P1, Row::Units, 2));

        let turn = state.turn;
        {
            let card = live_mut(&mut state, &target.id);
            card.stats_override = Some(AttackHealth { attack: 7, health: 7 });
            card.vanilla = true;
            card.cost_mod = 2;
            card.cost_override = Some(1);
            card.divine_shield_spent = Some(true);
            card.last_damaged_by = Some("c99".to_string());
            card.face_up = Some(true);
            card.taunt_suppressed_turn = Some(turn);
        }
        let target = live(&state, &target.id);

        let result = must(
            fuse_fresh(
                &mut state,
                json!({ "ingredients": [target, food], "target": target }),
            ),
            "a fusion",
        );

        // §7, R175: the token's X/X is printed, so the fusion sums it (7/7 + 1/1) and the override leaves the
        // instance, not hiding that sum.
        assert!(result.stats_override.is_none());
        let fused_def = state.transient_defs.get(&result.def_id);
        assert!(matches_object(
            &json_of(fused_def.map(|def| &def.base)),
            &json!({ "attack": 8, "health": 8 })
        ));
        assert!(matches_object(
            &json_of(fused_def.map(|def| &def.radiant)),
            &json!({ "attack": 12, "health": 9 })
        ));
        assert!(result.vanilla);
        assert_eq!(result.cost_mod, 2);
        assert_eq!(result.cost_override, Some(1));
        assert_eq!(result.divine_shield_spent, Some(true));
        assert_eq!(result.last_damaged_by.as_deref(), Some("c99"));
        assert_eq!(result.face_up, Some(true));
        assert_eq!(result.taunt_suppressed_turn, Some(state.turn));
        assert_eq!(result.owner, P1);
        assert_eq!(result.controller, P1);

        // Layer 1 reads the fused face; Vanilla clears printed keywords, not granted.
        let view = unit_view(&state, &live(&state, &result.id));
        assert_eq!((view.attack, view.max_health), (8, 8));
        assert!(view.keywords.is_empty());
    }

    #[test]
    fn r77_the_other_ingredients_cease_to_exist_without_a_death_trigger_and_without_counting_as_destroyed() {
        let mut state = game("fuse-ingredients-gone");
        let target = put_at(&mut state, &ingredient_a().id, slot(P1, Row::Units, 1));
        let food = put_at(&mut state, &ingredient_b().id, slot(P1, Row::Units, 2)); // Death: 4 to the enemy hero

        let before = state.counters.destroyed;
        let mut sink = Bench::new(&state);
        let result = must(
            fuse_in(
                &mut state,
                &mut sink,
                json!({ "ingredients": [target, food], "target": target }),
            ),
            "a fusion",
        );
        let events = sink.events;
        assert_eq!(result.id, target.id);

        // Off the field, in no pile: `{ z: "gone" }` (§10.1, R86).
        assert!(card_at(&state, slot(P1, Row::Units, 2)).is_none());
        assert!(find_instance(&state, &food.id).is_none());
        assert!(state.players.p1.graveyard.is_empty());
        assert!(state.players.p1.exile.is_empty());

        // No death or destruction: no events, counter or Death script.
        assert!(events_of_type(&events, GameEventType::Destroyed).is_empty());
        assert!(events_of_type(&events, GameEventType::EnteredGraveyard).is_empty());
        assert_eq!(state.counters.destroyed, before);
        assert_eq!(state.players.p2.hero.health, HERO_HEALTH);

        // One `fused` event naming every ingredient and the result (§10.3).
        assert_eq!(
            json_of(events_of_type(&events, GameEventType::Fused)),
            json!([{
                "type": "fused",
                "instanceIds": [target.id, food.id],
                "resultInstanceId": target.id,
                "defId": result.def_id,
            }])
        );
    }

    #[test]
    fn r77_radiant_unlicensed_experimentation_fuses_onto_each_matching_permanent_separately_one_fusion_at_a_time()
     {
        // #85r's loop is the card's (M4); the engine gives each fusion its own definition and instance.
        let mut state = game("fuse-one-at-a-time");
        let mut sink = Bench::new(&state);
        let first = put_at(&mut state, &ingredient_a().id, slot(P1, Row::Units, 1));
        let second = put_at(&mut state, &ingredient_a().id, slot(P1, Row::Units, 2));
        let played = put_at(&mut state, &ingredient_b().id, slot(P2, Row::Units, 1));

        let one = must(
            fuse_in(
                &mut state,
                &mut sink,
                json!({ "ingredients": [played], "target": first }),
            ),
            "the first fusion",
        );
        assert_eq!(one.id, first.id);
        assert!(find_instance(&state, &played.id).is_none());

        // A second call, with a fresh copy, leaves the first fusion alone.
        let again = put_at(&mut state, &ingredient_b().id, slot(P2, Row::Units, 2));
        let two = must(
            fuse_in(
                &mut state,
                &mut sink,
                json!({ "ingredients": [again], "target": second }),
            ),
            "the second fusion",
        );
        assert_eq!(two.id, second.id);
        assert_ne!(two.def_id, one.def_id);
        assert_eq!(
            sorted_keys(&state.transient_defs),
            sorted(vec![one.def_id.clone(), two.def_id.clone()])
        );
        assert_eq!(stats(&state, &live(&state, &one.id)), (3, 4));
        assert_eq!(stats(&state, &live(&state, &two.id)), (3, 4));
    }
}

mod fuse_traps_and_craft_a_card_r77_m3_t7 {
    use super::*;

    #[test]
    fn r77_a_fused_trap_has_every_ingredients_trigger_condition_and_runs_only_the_script_whose_condition_was_met()
     {
        let mut state = game("fuse-trap-conditions");
        let mut sink = Bench::new(&state);
        let target = put_at(&mut state, &trap_played().id, slot(P1, Row::Backrow, 1)); // fires on cardPlayed, for 1
        let food = first_in_hand(&mut state, &trap_attack().id, "a second trap"); // fires on attackDeclared, for 2

        let result = must(
            fuse_in(
                &mut state,
                &mut sink,
                json!({ "ingredients": [target, food], "target": target }),
            ),
            "a fused trap",
        );
        let triggers = script_of(&state, result.def_id.as_str()).base.triggers.clone();
        let mut on: Vec<String> = triggers
            .iter()
            .flat_map(|trigger| trigger.on.iter().map(|event| event.as_str().to_string()))
            .collect();
        on.sort();
        assert_eq!(on, vec!["attackDeclared", "cardPlayed"]);
        // Two conditions, two trigger ids.
        let ids: IndexSet<String> = triggers.iter().map(|trigger| trigger.id.clone()).collect();
        assert_eq!(ids.len(), 2);

        // Only the met condition's script runs: `cardPlayed`'s half hits 1, not 3.
        fire_traps_for(&mut sink.sink(&mut state), &played_by_p2());
        assert_eq!(state.players.p2.hero.health, HERO_HEALTH - 1);
    }

    #[test]
    fn r77_a_fused_trap_is_consumed_unless_it_is_a_field_trap() {
        let mut consumed = game("fuse-trap-consumed");
        let mut consumed_sink = Bench::new(&consumed);
        let plain_target = put_at(&mut consumed, &trap_played().id, slot(P1, Row::Backrow, 1));
        let extra = first_in_hand(&mut consumed, &trap_attack().id, "a second trap");
        let plain_result = must(
            fuse_in(
                &mut consumed,
                &mut consumed_sink,
                json!({ "ingredients": [plain_target, extra], "target": plain_target }),
            ),
            "a fused Trap",
        );
        assert_eq!(
            json_of(def_of(Some(&consumed), &plain_result.def_id).type_),
            json!("Trap")
        );

        fire_traps_for(&mut consumed_sink.sink(&mut consumed), &played_by_p2());
        assert!(card_at(&consumed, slot(P1, Row::Backrow, 1)).is_none());
        assert_eq!(
            consumed
                .players
                .p1
                .graveyard
                .iter()
                .map(|card| card.id.clone())
                .collect::<Vec<_>>(),
            vec![plain_result.id.clone()]
        );

        // A Field Trap target keeps its type: the fused trap stays (§5.1).
        let mut stays = game("fuse-field-trap-stays");
        let mut stays_sink = Bench::new(&stays);
        let field_target = put_at(&mut stays, &field_trap_played().id, slot(P1, Row::Backrow, 1));
        let other = first_in_hand(&mut stays, &trap_attack().id, "a second trap");
        let field_result = must(
            fuse_in(
                &mut stays,
                &mut stays_sink,
                json!({ "ingredients": [field_target, other], "target": field_target }),
            ),
            "a fused Field Trap",
        );
        assert_eq!(
            json_of(def_of(Some(&stays), &field_result.def_id).type_),
            json!("Field Trap")
        );

        let played = played_by_p2();
        fire_traps_for(&mut stays_sink.sink(&mut stays), &played);
        fire_traps_for(&mut stays_sink.sink(&mut stays), &played);
        assert_eq!(
            card_at(&stays, slot(P1, Row::Backrow, 1)).map(|card| card.id.clone()),
            Some(field_result.id.clone())
        );
        assert!(stays.players.p1.graveyard.is_empty());
        assert_eq!(stays.players.p2.hero.health, HERO_HEALTH - 10); // 5 twice
    }

    #[test]
    fn r77_craft_a_card_fuses_two_or_three_cards_with_no_target_giving_a_fresh_non_radiant_hand_card_with_cost_override_0()
     {
        let mut state = game("fuse-craft");
        let mut sink = Bench::new(&state);
        let a = first_in_hand(&mut state, &spell_a().id, "a Spell");
        let b = first_in_hand(&mut state, &spell_b().id, "another Spell");
        live_mut(&mut state, &a.id).radiant = true; // a Radiant ingredient still crafts a non-Radiant result
        let a = live(&state, &a.id);

        let two = must(
            fuse_in(
                &mut state,
                &mut sink,
                json!({ "ingredients": [a, b], "toHand": "p1" }),
            ),
            "a crafted card",
        );
        assert_ne!(two.id, a.id);
        assert_ne!(two.id, b.id);
        assert!(!two.radiant);
        assert_eq!(two.cost_override, Some(0));
        assert_eq!(effective_cost(&state, &two, Default::default()), 0);
        assert_eq!(two.zone, Zone::Hand { player: P1 });
        assert_eq!(
            state
                .players
                .p1
                .hand
                .iter()
                .map(|card| card.id.clone())
                .collect::<Vec<_>>(),
            vec![two.id.clone()]
        );
        assert!(find_instance(&state, &a.id).is_none());
        assert!(find_instance(&state, &b.id).is_none());

        // Three cards craft alike, at min(sum, cap).
        let mut three = game("fuse-craft-three");
        let x = first_in_hand(&mut three, &spell_a().id, &format!("{} in hand", spell_a().id));
        let y = first_in_hand(&mut three, &spell_b().id, &format!("{} in hand", spell_b().id));
        let z = first_in_hand(&mut three, &spell_c().id, &format!("{} in hand", spell_c().id));
        let crafted = must(
            fuse_fresh(&mut three, json!({ "ingredients": [x, y, z], "toHand": "p1" })),
            "a crafted card",
        );
        assert_eq!(
            json_of(def_of(Some(&three), &crafted.def_id).cost),
            json!(std::cmp::min(3, FUSE_COST_CAP))
        );
        assert_eq!(crafted.cost_override, Some(0));
        assert_eq!(
            three
                .players
                .p1
                .hand
                .iter()
                .map(|card| card.id.clone())
                .collect::<Vec<_>>(),
            vec![crafted.id.clone()]
        );

        // Under two cards, or with nowhere for the result, is no fusion.
        let mut lone = game("fuse-craft-one");
        let only = first_in_hand(&mut lone, &spell_a().id, "a Spell");
        let pair = first_in_hand(&mut lone, &spell_b().id, "another Spell");
        assert!(fuse_fresh(&mut lone, json!({ "ingredients": [only], "toHand": "p1" })).is_none());
        assert!(fuse_fresh(&mut lone, json!({ "ingredients": [only, pair] })).is_none());
        assert!(lone.transient_defs.is_empty());
    }
}

mod fuse_into_a_card_and_fuse_together_r9157000 {
    use super::*;

    fn tags_of(def: &CardDef) -> Vec<String> {
        let mut tags: Vec<String> = def.tags.iter().map(|tag| tag.as_str().to_string()).collect();
        tags.sort();
        tags
    }

    /// A definition's three signals, agreeing on every card (§5, §7).
    fn signals(def: &CardDef) -> (bool, bool, bool) {
        (
            def.token,
            def.rarity == Rarity::Token,
            def.tags.contains(&Tag::Token),
        )
    }

    /// `food` fused into a fresh `target` in lane 1, and the definition it is read by.
    fn fused_into(state: &mut GameState, target: &CardDef, food: &CardDef) -> (CardInstance, CardDef) {
        let target = put_at(state, &target.id, slot(P1, Row::Units, 1));
        let food = put_at(state, &food.id, slot(P1, Row::Units, 2));
        let result = must(
            fuse_fresh(state, json!({ "ingredients": [food], "target": target })),
            "a fusion",
        );
        let def = def_of(Some(state), &result.def_id).clone();
        (result, def)
    }

    #[test]
    fn r9157000_a_card_something_is_fused_into_stays_itself_and_gains_the_rest() {
        let mut state = game("fuse-stays-itself");
        let (first, fused) = fused_into(&mut state, &pricey(), &ingredient_a());

        let kept = pricey();
        assert_eq!(fused.name, kept.name);
        assert_eq!((fused.set, fused.rarity), (kept.set, kept.rarity));
        assert_eq!(json_of(fused.cost), json_of(kept.cost));
        assert!(fused.tags.is_empty());
        assert!(!fused.token);
        assert_eq!(stats(&state, &live(&state, &first.id)), (3, 4));
        assert_eq!(keyword_kinds(&fused.base.keywords), vec!["Taunt"]);
        assert!(fused.base.text.contains("1/1") && fused.base.text.contains("2/3 Taunt"));
        assert_eq!(identity_of(&first.def_id), kept.id);

        let target = live(&state, &first.id);
        let more = put_at(&mut state, &ingredient_b().id, slot(P1, Row::Units, 3));
        let second = must(
            fuse_fresh(&mut state, json!({ "ingredients": [more], "target": target })),
            "a second fusion",
        );
        let fused = def_of(Some(&state), &second.def_id).clone();
        assert_eq!(fused.name, kept.name);
        assert_eq!(json_of(fused.cost), json_of(kept.cost));
        assert_eq!(stats(&state, &live(&state, &second.id)), (4, 5));
        assert_eq!(identity_of(&second.def_id), kept.id);
        assert_eq!(
            fused
                .ingredients
                .iter()
                .flatten()
                .filter(|ingredient| ingredient.kept == Some(true))
                .map(|ingredient| ingredient.def_id.clone())
                .collect::<Vec<_>>(),
            vec![first.def_id.clone()]
        );
    }

    #[test]
    fn r9157000_a_kept_card_keeps_its_cost_in_the_form_it_prints_it() {
        // An Embiggen price is the card's own still, not the number they stood at.
        for kept in [embiggen_unit(), pricey()] {
            let mut state = game("fuse-kept-cost");
            let (_, fused) = fused_into(&mut state, &kept, &ingredient_a());
            assert_eq!(json_of(fused.cost), json_of(kept.cost), "{}", kept.name);
        }
        // An X card on the field costs the X it paid (R65); in hand it is an X card still.
        for (paid, printed) in [(Some(3), json!(3)), (None, json!("X"))] {
            let mut state = game("fuse-kept-x");
            let (kept, onto) = match paid {
                Some(_) => (
                    put_at(&mut state, &x_unit().id, slot(P1, Row::Units, 2)),
                    "target",
                ),
                None => (first_in_hand(&mut state, &x_unit().id, "a hand card"), "into"),
            };
            live_mut(&mut state, &kept.id).x = paid;
            let kept = live(&state, &kept.id);
            let food = put_at(&mut state, &ingredient_b().id, slot(P1, Row::Units, 1));
            let result = must(
                fuse_fresh(&mut state, json!({ "ingredients": [food], onto: kept })),
                "a fusion",
            );
            assert_eq!(json_of(def_of(Some(&state), &result.def_id).cost), printed);
        }
        let mut state = game("fuse-kept-override");
        let target = first_in_hand(&mut state, &pricey().id, "a hand card");
        live_mut(&mut state, &target.id).cost_override = Some(1);
        let target = live(&state, &target.id);
        let food = put_at(&mut state, &ingredient_b().id, slot(P1, Row::Units, 1));
        let result = must(
            fuse_fresh(&mut state, json!({ "ingredients": [food], "into": target })),
            "a fusion",
        );
        assert_eq!(result.cost_override, Some(1));
    }

    #[test]
    fn r9157000_the_card_it_is_reads_off_the_id_alone_past_the_digests_cap_too() {
        let mut state = game("fuse-identity-digest");
        let mut kept = put_at(&mut state, &pricey().id, slot(P1, Row::Units, 1));
        for _ in 0..12 {
            let food = first_in_hand(&mut state, &ingredient_a().id, "food");
            kept = must(
                fuse_fresh(&mut state, json!({ "ingredients": [food], "target": kept })),
                "a fusion",
            );
            assert_eq!(identity_of(&kept.def_id), pricey().id, "{}", kept.def_id);
            assert_eq!(def_of(Some(&state), &kept.def_id).name, pricey().name);
        }
        assert!(kept.def_id.contains('#'), "{} is a digest", kept.def_id);
        let a = first_in_hand(&mut state, &spell_a().id, "a Spell");
        let b = first_in_hand(&mut state, &spell_b().id, "another Spell");
        let crafted = must(
            fuse_fresh(&mut state, json!({ "ingredients": [a, b], "toHand": "p1" })),
            "a crafted card",
        );
        assert_eq!(identity_of(&crafted.def_id), crafted.def_id);
    }

    #[test]
    fn r9455000_a_kept_resource_stays_one_and_one_fused_in_makes_none() {
        let mut state = game("fuse-resource");
        let ore = CardDef {
            resource: Some(json_as(json!({
                "rarity": "Rare",
                "base": { "sellMin": 1, "sellMax": 2, "buy": 3 },
                "radiant": { "sellMin": 4, "sellMax": 5, "buy": 6 },
            }))),
            ..spell_a()
        };
        let mut catalog = registered_catalog().clone();
        catalog.insert(ore.id.clone(), ore.clone());
        register_catalog(catalog);
        let resource_of = |state: &GameState, card: &CardInstance| {
            assert_eq!(
                is_resource_card(state, card),
                def_of(Some(state), &card.def_id).resource.is_some()
            );
            def_of(Some(state), &card.def_id).resource
        };

        let kept = first_in_hand(&mut state, &ore.id, "the Resource");
        let food = first_in_hand(&mut state, &spell_b().id, "a Spell");
        let args = json!({ "ingredients": [food], "into": kept });
        let fused = must(fuse_fresh(&mut state, args), "a fusion");
        assert_eq!(resource_of(&state, &fused), ore.resource);

        let host = first_in_hand(&mut state, &spell_b().id, "a Spell");
        let food = first_in_hand(&mut state, &ore.id, "the Resource");
        let args = json!({ "ingredients": [food], "into": host });
        let fused = must(fuse_fresh(&mut state, args), "a fusion");
        assert_eq!(resource_of(&state, &fused), None);

        let a = first_in_hand(&mut state, &ore.id, "the Resource");
        let b = first_in_hand(&mut state, &ore.id, "another");
        let args = json!({ "ingredients": [a, b], "toHand": "p1" });
        let fused = must(fuse_fresh(&mut state, args), "cards fused together");
        assert_eq!(resource_of(&state, &fused), None);
    }

    #[test]
    fn r1177000_a_kept_cards_token_signals_are_its_own_and_agree() {
        let mut state = game("fuse-token-into-card");
        let (_, fused) = fused_into(&mut state, &ingredient_a(), &token_unit());
        assert_eq!(signals(&fused), (false, false, false));
        assert_eq!(tags_of(&fused), vec!["Human"]);
        assert_eq!(fused.rarity, Rarity::Rare);

        let mut state = game("fuse-card-into-token");
        let (_, fused) = fused_into(&mut state, &token_unit(), &ingredient_a());
        assert_eq!(signals(&fused), (true, true, true));
        assert_eq!(tags_of(&fused), vec!["Felinor", "Token"]);
        assert_eq!(fused.name, token_unit().name);
    }

    #[test]
    fn r9157001_cards_fused_together_become_a_fused_token_named_for_the_tag_or_type_they_share() {
        let mut state = game("fuse-together-names");
        let fused_of = |state: &mut GameState, defs: [CardDef; 2]| {
            let [a, b] = defs.map(|def| first_in_hand(state, &def.id, "an ingredient"));
            let result = must(
                fuse_fresh(state, json!({ "ingredients": [a, b], "toHand": "p1" })),
                "a fusion",
            );
            def_of(Some(state), &result.def_id).clone()
        };

        let felinors = fused_of(&mut state, [ingredient_b(), token_unit()]);
        assert_eq!(felinors.name, "Fused Felinor");
        assert_eq!(signals(&felinors), (true, true, true));
        assert_eq!(tags_of(&felinors), vec!["Felinor", "Token"]);

        let units = fused_of(&mut state, [ingredient_a(), ingredient_b()]);
        assert_eq!(units.name, "Fused Unit");
        assert_eq!(signals(&units), (true, true, true));
        assert_eq!(tags_of(&units), vec!["Felinor", "Human", "Token"]);

        assert_eq!(
            fused_of(&mut state, [token_unit(), token_unit_b()]).name,
            "Fused Unit"
        );
        assert_eq!(fused_of(&mut state, [spell_a(), spell_b()]).name, "Fused Spell");
    }

    #[test]
    fn r9157001_units_fused_together_on_the_field_are_a_fused_token_where_the_target_stood() {
        let mut state = game("fuse-together-field");
        let target = put_at(&mut state, &pricey().id, slot(P1, Row::Units, 3));
        live_mut(&mut state, &target.id).damage = 1;
        let target = live(&state, &target.id);
        let food = put_at(&mut state, &ingredient_a().id, slot(P1, Row::Units, 1));
        let result = must(
            fuse_fresh(
                &mut state,
                json!({ "ingredients": [food], "target": target, "together": true }),
            ),
            "a fusion",
        );
        let fused = def_of(Some(&state), &result.def_id).clone();

        assert_eq!((result.id.as_str(), result.damage), (target.id.as_str(), 1));
        assert_eq!(result.zone, target.zone);
        assert_eq!(fused.name, "Fused Unit");
        assert_eq!(signals(&fused), (true, true, true));
        assert_eq!(json_of(fused.cost), json!(FUSE_COST_CAP));
        assert_eq!(stats(&state, &live(&state, &result.id)), (3, 4));
    }
}
