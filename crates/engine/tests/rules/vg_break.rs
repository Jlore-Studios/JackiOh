//! Vainglorious Mechanic Break's options (B15, R5865312) on `vg-break-` fixtures: Armor that cannot be
//! lowered, infinite luck, Discover from either exile, and a card from anywhere weighted to rare ones.

use jackioh_engine::config::{ANYWHERE_RARE_WEIGHT, INFINITE_LUCK_ROLLS};
use jackioh_engine::damage::hero_armor_of;
use jackioh_engine::effects::{self, AddFromAnywhereArgs, UnlowerableHeroArmorArgs};
use jackioh_engine::query::{has_infinite_luck, luck_of, lucky_on};
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::harness::{Bench, both, setup_catalog};

/// (0) 1/1 vanilla Unit: the running card.
const BREAKER: &str = "vg-break-breaker";
/// (0) 1/1 vanilla Unit.
const PAWN: &str = "vg-break-pawn";
/// A token no ordinary pool offers.
const COG: &str = "vg-break-cog";

const MANA: i32 = 10;
const ARMOR: i32 = 3;
const HIT: i32 = 4;

fn card(index: u32, id: &str, token: bool) -> CardDef {
    let face = json!({ "attack": 1, "health": 1, "keywords": [], "text": id });
    json_as(json!({
        "id": id,
        "index": index.to_string(),
        "name": format!("{id} (VG break fixture)"),
        "set": "Core",
        "type": "Unit",
        "tags": [],
        "rarity": "Common",
        "token": token,
        "cost": 0,
        "base": face.clone(),
        "radiant": face,
    }))
}

fn board(seed: &str, p1_exile: Value, p2_exile: Value) -> Scenario {
    setup_catalog();
    let mut catalog: CardDefs = registered_catalog().clone();
    let mut scripts: IndexMap<String, CardScripts> = registered_scripts().clone();
    for (index, id, token) in [
        (5865312, BREAKER, false),
        (5865313, PAWN, false),
        (5865314, COG, true),
    ] {
        catalog.insert(id.to_string(), card(index, id, token));
        scripts.insert(id.to_string(), both(Script::default()));
    }
    register_catalog(catalog);
    register_scripts(scripts);
    let side = |exile: Value| json!({ "field": [BREAKER], "hand": [PAWN], "library": [PAWN, PAWN, PAWN, PAWN, PAWN, PAWN], "exile": exile, "mana": MANA });
    let mut s = scenario(json!({ "seed": seed, "p1": side(p1_exile), "p2": side(p2_exile) }));
    for player in [P1, P2] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

/// One effect run by P1's Breaker, then settle.
fn run(s: &mut Scenario, effect: Effect) {
    // P1 is active and holds no Breaker in hand, so this is P1's on the field.
    let breaker = s.card(BREAKER).clone();
    let state = s.state_mut();
    let mut bench = Bench::new(state);
    {
        let mut engine = bench.sink(state);
        {
            let mut ctx = make_context(
                &mut engine,
                Some(&breaker),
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

mod r5865312_mechanic_breaks_options {
    use super::*;

    #[test]
    fn r5865312_armor_that_cannot_be_lowered_soaks_every_hit_and_stays() {
        let mut s = board("vg-break-armor", json!([]), json!([]));
        run(
            &mut s,
            effects::gain_unlowerable_hero_armor(UnlowerableHeroArmorArgs {
                amount: ARMOR,
                player: None,
            }),
        );
        assert_eq!(hero_armor_of(s.state(), P1), ARMOR);
        for _ in 0..2 {
            let before = s.state().players[P1].hero.health;
            run(
                &mut s,
                effects::damage(json_as(json!({ "to": { "of": "selfHero" }, "amount": HIT }))),
            );
            assert_eq!(before - s.state().players[P1].hero.health, HIT - ARMOR);
            assert_eq!(hero_armor_of(s.state(), P1), ARMOR);
        }
        s.end_turn();
        s.end_turn();
        assert_eq!(hero_armor_of(s.state(), P1), ARMOR);
    }

    #[test]
    fn r5865312_infinite_luck_outrolls_any_lucky_and_is_had_once() {
        let mut s = board("vg-break-luck", json!([]), json!([]));
        run(&mut s, effects::gain_infinite_luck());
        run(&mut s, effects::gain_infinite_luck());
        assert!(has_infinite_luck(s.state(), P1));
        assert!(!has_infinite_luck(s.state(), P2));
        let breaker = s.card(BREAKER).clone();
        assert_eq!(lucky_on(s.state(), &breaker), INFINITE_LUCK_ROLLS);
        assert_eq!(luck_of(s.state(), P1), INFINITE_LUCK_ROLLS);
        assert_eq!(luck_of(s.state(), P2), 0);
        let held = s.state().players[P1]
            .mods
            .iter()
            .filter(|modifier| matches!(modifier.kind, ModifierKind::InfiniteLuck))
            .count();
        assert_eq!(held, 1);
    }

    #[test]
    fn r5865312_discover_offers_cards_from_both_exiles() {
        let mut s = board("vg-break-exile", json!([PAWN]), json!([COG]));
        let mine = s.state().players[P1].exile[0].id.clone();
        let theirs = s.state().players[P2].exile[0].id.clone();
        run(
            &mut s,
            effects::discover_from_exiles(json_as(json!({ "step": "chosen" }))),
        );
        let pending = s.state().pending.clone().expect("a Discover");
        let mut offered: Vec<String> = pending
            .options
            .iter()
            .filter_map(|option| match &option.selection {
                Selection::Instance { instance_id } => Some(instance_id.clone()),
                _ => None,
            })
            .collect();
        offered.sort();
        let mut both_exiles = vec![mine, theirs];
        both_exiles.sort();
        assert_eq!(offered, both_exiles);
    }

    #[test]
    fn r5865312_discover_with_both_exiles_empty_does_nothing() {
        let mut s = board("vg-break-empty", json!([]), json!([]));
        run(
            &mut s,
            effects::discover_from_exiles(json_as(json!({ "step": "chosen" }))),
        );
        assert!(s.state().pending.is_none());
    }

    #[test]
    fn r5865312_a_card_from_anywhere_weighs_what_no_pool_offers_heavier() {
        let _s = board("vg-break-pool", json!([]), json!([]));
        let pool = effects::anywhere_pool();
        let weight = |id: &str| {
            pool.iter()
                .find(|(def, _)| def.id == id)
                .map(|(_, weight)| *weight)
        };
        assert_eq!(weight(PAWN), Some(1));
        assert_eq!(weight(COG), Some(ANYWHERE_RARE_WEIGHT));
    }

    #[test]
    fn r5865312_a_card_from_anywhere_lands_in_hand_and_is_never_the_running_card() {
        let mut s = board("vg-break-add", json!([]), json!([]));
        let before = s.hand(P1).len();
        run(&mut s, effects::add_from_anywhere(AddFromAnywhereArgs::default()));
        assert_eq!(s.hand(P1).len(), before + 1);
        assert_ne!(s.hand(P1).last().expect("added").def_id, BREAKER);
    }
}
