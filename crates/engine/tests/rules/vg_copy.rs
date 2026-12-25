//! VG copies and returning deaths (B7, R5865309, R5865310).

use jackioh_engine::effects::{self, CastLastPlayedArgs, SummonFromDeathsArgs, last_played_copy_price};
use jackioh_engine::recursion_log::{RecursionLog, deaths_this_game};
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;
use jackioh_engine::zones::active_units_of;

use crate::rules::fixtures::harness::{Bench, both, setup_catalog};

const BOLT: &str = "vg-copy-bolt";
const ORC: &str = "vg-copy-orc";
const PAWN: &str = "vg-copy-pawn";
/// An X-cost Spell dealing the damage printed on it, as VG #62.1 does.
const JOLT: &str = "vg-copy-jolt";
const TOKEN: &str = "fx-token-rush";

const MANA: i32 = 10;
const BOLT_COST: i32 = 3;
const DISCOUNT: i32 = 2;
const BOLT_DAMAGE: i32 = 1;
const BUFF: i32 = 2;

fn card(index: u32, id: &str, type_: &str, cost: i32, stats: i32) -> CardDef {
    let face = if type_ == "Unit" {
        json!({ "attack": stats, "health": stats, "keywords": [], "text": id })
    } else {
        json!({ "keywords": [], "text": id })
    };
    json_as(json!({
        "id": id,
        "index": index.to_string(),
        "name": format!("{id} (VG copy fixture)"),
        "set": "Core",
        "type": type_,
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": cost,
        "base": face.clone(),
        "radiant": face,
    }))
}

fn board(seed: &str, field: Value, hand: Value) -> Scenario {
    setup_catalog();
    let mut catalog: CardDefs = registered_catalog().clone();
    for def in [
        card(5865315, BOLT, "Spell", BOLT_COST, 0),
        card(5865316, ORC, "Unit", 2, 3),
        card(5865317, PAWN, "Unit", 1, 1),
    ] {
        catalog.insert(def.id.clone(), def);
    }
    let mut jolt = card(8973002, JOLT, "Spell", 0, 0);
    jolt.cost = jackioh_engine::wire::CardCost::X;
    catalog.insert(JOLT.to_string(), jolt);
    register_catalog(catalog);
    let mut scripts: IndexMap<String, CardScripts> = registered_scripts().clone();
    scripts.insert(
        BOLT.to_string(),
        both(Script {
            cry: Some(hook(|_ctx| {
                vec![effects::damage(json_as(
                    json!({ "to": { "of": "enemyHero" }, "amount": BOLT_DAMAGE }),
                ))]
            })),
            ..Script::default()
        }),
    );
    scripts.insert(
        JOLT.to_string(),
        both(Script {
            cry: Some(hook(|ctx| {
                let printed = ctx
                    .self_
                    .as_ref()
                    .and_then(|card| jackioh_engine::query::stamped_number(card, "damage"));
                vec![effects::damage(json_as(
                    json!({ "to": { "of": "enemyHero" }, "amount": printed.unwrap_or(0) }),
                ))]
            })),
            ..Script::default()
        }),
    );
    for id in [ORC, PAWN] {
        scripts.insert(id.to_string(), both(Script::default()));
    }
    register_scripts(scripts);
    let mut s = scenario(json!({
        "seed": seed,
        "p1": { "field": field, "hand": hand, "library": [PAWN, PAWN, PAWN, PAWN, PAWN, PAWN], "mana": MANA },
        "p2": { "hand": [PAWN], "library": [PAWN, PAWN, PAWN, PAWN, PAWN, PAWN], "mana": MANA },
    }));
    // R4589000: the log is kept, as a card of a logging set makes it.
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

fn mana(s: &Scenario) -> i32 {
    s.state().players[P1].mana.current
}

fn enemy_health(s: &Scenario) -> i32 {
    s.state().players[P2].hero.health
}

mod r5865309_a_copy_of_the_last_spell_or_unit_played {
    use super::*;

    fn copy(discount: i32) -> Effect {
        effects::cast_last_played(CastLastPlayedArgs {
            discount: Some(discount),
            free: None,
        })
    }

    #[test]
    fn r5865309_the_copy_is_cast_for_its_cost_less_the_discount() {
        let mut s = board("vg-copy-cast", json!([]), json!([BOLT]));
        s.play(BOLT, json!({}));
        assert_eq!(mana(&s), MANA - BOLT_COST);
        assert_eq!(
            last_played_copy_price(s.state(), P1, DISCOUNT),
            Some(BOLT_COST - DISCOUNT)
        );
        let health = enemy_health(&s);
        run(&mut s, copy(DISCOUNT));
        assert_eq!(mana(&s), MANA - BOLT_COST - (BOLT_COST - DISCOUNT));
        assert_eq!(enemy_health(&s), health - BOLT_DAMAGE);
    }

    #[test]
    fn r5865309_free_costs_nothing() {
        let mut s = board("vg-copy-free", json!([]), json!([BOLT]));
        s.play(BOLT, json!({}));
        let before = mana(&s);
        let health = enemy_health(&s);
        run(
            &mut s,
            effects::cast_last_played(CastLastPlayedArgs {
                discount: None,
                free: Some(true),
            }),
        );
        assert_eq!(mana(&s), before);
        assert_eq!(enemy_health(&s), health - BOLT_DAMAGE);
    }

    #[test]
    fn r5865309_nothing_played_or_too_little_mana_does_nothing() {
        let mut s = board("vg-copy-none", json!([]), json!([BOLT]));
        assert_eq!(last_played_copy_price(s.state(), P1, DISCOUNT), None);
        run(&mut s, copy(DISCOUNT));
        assert_eq!(mana(&s), MANA);
        s.play(BOLT, json!({}));
        s.state_mut().players[P1].mana.current = 0;
        let health = enemy_health(&s);
        run(&mut s, copy(DISCOUNT));
        assert_eq!(enemy_health(&s), health);
    }

    #[test]
    fn r8973000_the_recast_keeps_the_numbers_and_prices_the_stamped_cost() {
        const COST: i32 = 4;
        const DAMAGE: i32 = 6;
        let mut s = board("vg-copy-numbers", json!([]), json!([JOLT]));
        let jolt = s.card(JOLT).id.clone();
        let live = s.card_mut(&jolt);
        live.stamped = Some([("cost".to_string(), COST), ("damage".to_string(), DAMAGE)].into());
        live.fixed_x = Some(COST);
        s.play(JOLT, json!({}));
        assert_eq!(mana(&s), MANA - COST);
        assert_eq!(
            last_played_copy_price(s.state(), P1, DISCOUNT),
            Some(COST - DISCOUNT)
        );
        let health = enemy_health(&s);
        run(&mut s, copy(DISCOUNT));
        assert!(s.state().pending.is_none(), "no X asked");
        assert_eq!(mana(&s), MANA - COST - (COST - DISCOUNT));
        assert_eq!(enemy_health(&s), health - DAMAGE);
    }

    #[test]
    fn r5865309_a_unit_played_last_is_the_one_copied() {
        let mut s = board("vg-copy-unit", json!([]), json!([BOLT, ORC]));
        s.play(BOLT, json!({}));
        s.play(ORC, json!({}));
        let orcs = |s: &Scenario| {
            active_units_of(s.state(), P1)
                .iter()
                .filter(|card| card.def_id == ORC)
                .count()
        };
        assert_eq!(orcs(&s), 1);
        run(&mut s, copy(DISCOUNT));
        assert_eq!(orcs(&s), 2);
    }
}

mod r5865310_filling_the_board_with_units_that_died {
    use super::*;

    fn kill_all(s: &mut Scenario) {
        let ids: Vec<String> = active_units_of(s.state(), P1)
            .iter()
            .map(|card| card.id.clone())
            .collect();
        for id in ids {
            run(
                s,
                effects::damage(json_as(
                    json!({ "to": { "of": "instance", "instanceId": id }, "amount": 9 }),
                )),
            );
        }
    }

    #[test]
    fn r5865310_each_death_comes_back_once_with_the_buff() {
        let mut s = board("vg-copy-deaths", json!([ORC, PAWN]), json!([]));
        kill_all(&mut s);
        assert_eq!(deaths_this_game(s.state(), P1).len(), 2);
        run(
            &mut s,
            effects::summon_from_deaths(SummonFromDeathsArgs {
                strongest: Some(true),
                buff: Some(AttackHealth {
                    attack: BUFF,
                    health: BUFF,
                }),
            }),
        );
        let units = active_units_of(s.state(), P1);
        let mut back: Vec<&str> = units.iter().map(|card| card.def_id.as_str()).collect();
        back.sort_unstable();
        assert_eq!(back, vec![ORC, PAWN]);
        assert!(
            units
                .iter()
                .all(|card| card.buffs.attack == BUFF && card.buffs.health == BUFF)
        );
    }

    /// A 3/3 against a printed 3/3 token, summoned as a 1/1 and then as a 5/5.
    #[test]
    fn r8817000_the_strongest_death_reads_a_token_s_summoned_face() {
        for (x, first) in [(1, ORC), (5, TOKEN)] {
            let token = json!({ "def": TOKEN, "statsOverride": { "attack": x, "health": x } });
            let mut s = board("vg-copy-token", json!([ORC, token]), json!([]));
            kill_all(&mut s);
            let strongest = SummonFromDeathsArgs {
                strongest: Some(true),
                buff: None,
            };
            run(&mut s, effects::summon_from_deaths(strongest));
            let units = active_units_of(s.state(), P1);
            assert_eq!(units.len(), 2, "{x}/{x}: both came back");
            assert_eq!(units[0].def_id, first, "{x}/{x}");
            let token = units.iter().find(|card| card.def_id == TOKEN).expect("the token");
            let view = unit_view(s.state(), token);
            assert_eq!((view.attack, view.health), (x, x));
        }
    }

    #[test]
    fn r5865310_no_deaths_does_nothing() {
        let mut s = board("vg-copy-empty", json!([]), json!([]));
        run(
            &mut s,
            effects::summon_from_deaths(SummonFromDeathsArgs::default()),
        );
        assert!(active_units_of(s.state(), P1).is_empty());
    }
}
