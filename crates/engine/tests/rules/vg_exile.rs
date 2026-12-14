//! Vainglorious exile pieces (B9) on `vg-exile-` fixtures: an aura exiling every permanent that costs (N) or
//! less, and cards fused into it from exile (R5865311).

use jackioh_engine::effects::{self, FuseCardsArgs};
use jackioh_engine::recursion_log::{RecursionLog, deaths_this_game};
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;
use jackioh_engine::zones::active_units_of;

use crate::rules::fixtures::harness::{Bench, both, setup_catalog};

/// (2) 5/5 Unit: "Aura: All permanents that cost (2) or less are exiled."
const FUSATRON: &str = "vg-exile-fusatron";
/// (1) 1/1 vanilla Unit.
const CHEAP: &str = "vg-exile-cheap";
/// (3) 3/3 vanilla Unit.
const DEAR: &str = "vg-exile-dear";

const AURA_COST: i32 = 2;
const MANA: i32 = 10;

fn card(index: u32, id: &str, cost: i32, stats: i32) -> CardDef {
    let face = json!({ "attack": stats, "health": stats, "keywords": [], "text": id });
    json_as(json!({
        "id": id,
        "index": index.to_string(),
        "name": format!("{id} (VG exile fixture)"),
        "set": "Core",
        "type": "Unit",
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": cost,
        "base": face.clone(),
        "radiant": face,
    }))
}

fn board(seed: &str, p1_field: Value, p1_hand: Value, p1_exile: Value) -> Scenario {
    setup_catalog();
    let mut catalog: CardDefs = registered_catalog().clone();
    for def in [
        card(5865320, FUSATRON, AURA_COST, 5),
        card(5865321, CHEAP, 1, 1),
        card(5865322, DEAR, 3, 3),
    ] {
        catalog.insert(def.id.clone(), def);
    }
    register_catalog(catalog);
    let mut scripts: IndexMap<String, CardScripts> = registered_scripts().clone();
    scripts.insert(
        FUSATRON.to_string(),
        both(Script {
            static_flags: Some(json_as(json!({ "exilesCostingAtMost": AURA_COST }))),
            ..Script::default()
        }),
    );
    for id in [CHEAP, DEAR] {
        scripts.insert(id.to_string(), both(Script::default()));
    }
    register_scripts(scripts);
    let mut s = scenario(json!({
        "seed": seed,
        "p1": { "field": p1_field, "hand": p1_hand, "exile": p1_exile, "library": [DEAR, DEAR, DEAR, DEAR, DEAR, DEAR], "mana": MANA },
        "p2": { "field": [CHEAP, DEAR], "hand": [DEAR], "library": [DEAR, DEAR, DEAR, DEAR, DEAR, DEAR], "mana": MANA },
    }));
    s.state_mut().players.p1.recursion = Some(RecursionLog::default());
    for player in [P1, P2] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

fn run(s: &mut Scenario, effect: Effect) {
    let state = s.state_mut();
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
}

fn on_field(s: &Scenario, player: PlayerId) -> Vec<String> {
    let mut defs: Vec<String> = active_units_of(s.state(), player)
        .iter()
        .map(|card| card.def_id.clone())
        .collect();
    defs.sort();
    defs
}

mod r5865311_an_aura_exiling_cheap_permanents {
    use super::*;

    #[test]
    fn r5865311_cheap_permanents_on_both_sides_go_to_exile_and_the_aura_stays() {
        let mut s = board("vg-exile-aura", json!([CHEAP]), json!([FUSATRON]), json!([]));
        s.play(FUSATRON, json!({}));
        assert_eq!(on_field(&s, P1), vec![FUSATRON.to_string()]);
        assert_eq!(on_field(&s, P2), vec![DEAR.to_string()]);
        let exiled = |player: PlayerId| -> Vec<String> {
            s.state().players[player]
                .exile
                .iter()
                .map(|card| card.def_id.clone())
                .collect()
        };
        assert_eq!(exiled(P1), vec![CHEAP.to_string()]);
        assert_eq!(exiled(P2), vec![CHEAP.to_string()]);
        // §6.3 Exile: no Death.
        assert!(deaths_this_game(s.state(), P1).is_empty());
    }

    #[test]
    fn r5865311_a_cheap_unit_played_later_is_exiled_at_once() {
        let mut s = board("vg-exile-later", json!([FUSATRON]), json!([CHEAP]), json!([]));
        run(
            &mut s,
            effects::damage(json_as(json!({ "to": { "of": "enemyHero" }, "amount": 0 }))),
        );
        s.play(CHEAP, json!({}));
        assert_eq!(on_field(&s, P1), vec![FUSATRON.to_string()]);
    }

    #[test]
    fn r5865311_exiled_cards_fuse_into_the_aura_card() {
        let mut s = board("vg-exile-fuse", json!([FUSATRON]), json!([]), json!([DEAR, DEAR]));
        let fusatron = s.card(FUSATRON).id.clone();
        let ingredients: Vec<String> = s.state().players[P1]
            .exile
            .iter()
            .map(|card| card.id.clone())
            .collect();
        run(
            &mut s,
            effects::fuse_cards(FuseCardsArgs {
                instance_ids: Some(ingredients.clone()),
                target_instance_id: Some(fusatron.clone()),
                ..Default::default()
            }),
        );
        assert!(
            s.state().players[P1]
                .exile
                .iter()
                .all(|card| !ingredients.contains(&card.id))
        );
        assert!(
            active_units_of(s.state(), P1)
                .iter()
                .any(|card| card.id == fusatron)
        );
    }
}
