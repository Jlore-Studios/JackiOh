//! VG copies and returning deaths (B7, R5865309, R5865310, R9304000).

use jackioh_engine::effects::{self, CastLastPlayedArgs, SummonFromDeathsArgs, last_played_copy_price};
use jackioh_engine::recursion_log::{RecursionLog, deaths_this_game};
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;
use jackioh_engine::zones::active_units_of;

use crate::rules::fixtures::harness::{Bench, both, put_at, setup_catalog, slot};

const BOLT: &str = "vg-copy-bolt";
const ORC: &str = "vg-copy-orc";
const PAWN: &str = "vg-copy-pawn";
/// An X-cost Spell dealing the damage printed on it, as VG #62.1 does.
const JOLT: &str = "vg-copy-jolt";
const TOKEN: &str = "fx-token-rush";
/// A 6/6 GIGA and a 7/7 that stands in three unit zones.
const GIANT: &str = "vg-copy-giant";
const WIDE: &str = "vg-copy-wide";
/// A Field Spell, to hold a backrow zone.
const ROCK: &str = "vg-copy-rock";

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
    let mut giant = card(9304001, GIANT, "Unit", 2, 6);
    giant.base.keywords.push(Keyword::Giga);
    giant.radiant.keywords.push(Keyword::Giga);
    let rock = card(9304004, ROCK, "Field Spell", 1, 0);
    for def in [giant, card(9304002, WIDE, "Unit", 2, 7), rock] {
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
    for id in [ORC, PAWN, GIANT, ROCK] {
        scripts.insert(id.to_string(), both(Script::default()));
    }
    let stands_wide = Script {
        static_flags: Some(StaticFlags {
            stands_wide: Some(true),
            ..StaticFlags::default()
        }),
        ..Script::default()
    };
    scripts.insert(WIDE.to_string(), both(stands_wide));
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
                ..SummonFromDeathsArgs::default()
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
                ..SummonFromDeathsArgs::default()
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

mod r9304000_a_zone_takes_only_a_unit_that_fits {
    use super::*;
    use jackioh_engine::effects::SummonPlayedCopiesArgs;
    use jackioh_engine::giga::lanes_of;
    use jackioh_engine::recursion_log::{DeathRecord, FaceUpPlay};

    /// The Bloodreaver's zone, behind lane 1.
    const BEHIND: [(&str, Row, i32); 1] = [(ROCK, Row::Backrow, 1)];

    /// P1's `held` cards on its board, `units` P1's dead and P2's played, in that order.
    fn logged(seed: &str, held: &[(&str, Row, i32)], units: &[&str]) -> Scenario {
        let mut s = board(seed, json!([]), json!([]));
        for (def, row, lane) in held {
            put_at(s.state_mut(), def, slot(P1, *row, *lane));
        }
        let deaths = units
            .iter()
            .map(|def_id| DeathRecord {
                def_id: (*def_id).to_string(),
                radiant: false,
                turn: 0,
                token_face: None,
            })
            .collect();
        let played = units
            .iter()
            .map(|def_id| FaceUpPlay {
                def_id: (*def_id).to_string(),
                radiant: false,
                type_: CardType::Unit,
                chinese: None,
                stamped: None,
                turn: 0,
            })
            .collect();
        s.state_mut().players.p1.recursion = Some(RecursionLog {
            deaths,
            ..RecursionLog::default()
        });
        s.state_mut().players.p2.recursion = Some(RecursionLog {
            played,
            ..RecursionLog::default()
        });
        s
    }

    fn from_deaths(strongest: bool, fitting: bool) -> Effect {
        effects::summon_from_deaths(SummonFromDeathsArgs {
            strongest: strongest.then_some(true),
            fitting: fitting.then_some(true),
            ..SummonFromDeathsArgs::default()
        })
    }

    fn from_plays(fitting: bool) -> Effect {
        effects::summon_played_copies(SummonPlayedCopiesArgs {
            fill: Some(true),
            unique: Some(true),
            fitting: fitting.then_some(true),
            ..SummonPlayedCopiesArgs::default()
        })
    }

    /// Runs `effect` and lists the Units it summoned, by lane.
    fn summoned(s: &mut Scenario, effect: Effect) -> Vec<(String, Vec<i32>)> {
        let before: Vec<String> = active_units_of(s.state(), P1)
            .iter()
            .map(|card| card.id.clone())
            .collect();
        run(s, effect);
        active_units_of(s.state(), P1)
            .into_iter()
            .filter(|card| !before.contains(&card.id))
            .map(|card| (card.def_id.clone(), lanes_of(card)))
            .collect()
    }

    fn placed(units: &[(&str, &[i32])]) -> Vec<(String, Vec<i32>)> {
        units
            .iter()
            .map(|(def, lanes)| (def.to_string(), lanes.to_vec()))
            .collect()
    }

    #[test]
    fn r9304000_the_strongest_that_fits_takes_each_zone() {
        let mut s = logged("r9304000-strongest", &BEHIND, &[PAWN, GIANT, ORC]);
        assert_eq!(
            summoned(&mut s, from_deaths(true, true)),
            placed(&[(ORC, &[1]), (GIANT, &[2, 3]), (PAWN, &[4])])
        );
    }

    #[test]
    fn r9304000_a_random_fill_uses_up_no_unit_it_cannot_place() {
        for seed in 0..12 {
            for effect in [from_deaths(false, true), from_plays(true)] {
                let mut s = logged(&format!("r9304000-random-{seed}"), &BEHIND, &[PAWN, GIANT, ORC]);
                let cursor = s.state().rng_cursor;
                let back = summoned(&mut s, effect);
                assert_eq!(back.len(), 3, "seed {seed}: {back:?}");
                assert_eq!(
                    s.state().rng_cursor - cursor,
                    3,
                    "a draw for each Unit, none for a covered zone"
                );
            }
        }
    }

    #[test]
    fn r9304000_a_wide_unit_waits_for_three_open_zones() {
        let field = [(PAWN, Row::Units, 2)];
        let mut s = logged("r9304000-wide", &field, &[ORC, WIDE]);
        let want = placed(&[(ORC, &[1]), (WIDE, &[3, 4, 5])]);
        assert_eq!(summoned(&mut s, from_deaths(true, true)), want);
        let mut s = logged("r9304000-wide-played", &field, &[ORC, WIDE]);
        assert_eq!(summoned(&mut s, from_plays(true)), want);
    }

    /// Alone in the pool the GIGA fits no zone, and lane 1 being refused does not end the fill.
    #[test]
    fn r9304000_a_giga_with_no_room_is_skipped() {
        let split = [(PAWN, Row::Units, 2), (PAWN, Row::Units, 4)];
        for played in [false, true] {
            let effect = || {
                if played {
                    from_plays(true)
                } else {
                    from_deaths(true, true)
                }
            };
            let mut s = logged("r9304000-no-room", &split, &[GIANT, ORC]);
            assert_eq!(
                summoned(&mut s, effect()),
                placed(&[(ORC, &[1])]),
                "played {played}"
            );
            let mut s = logged("r9304000-later", &BEHIND, &[GIANT]);
            assert_eq!(
                summoned(&mut s, effect()),
                placed(&[(GIANT, &[2, 3])]),
                "played {played}"
            );
        }
    }

    #[test]
    fn r9304000_without_fitting_the_fill_is_as_before() {
        let mut s = logged("r9304000-kept", &BEHIND, &[PAWN, GIANT, ORC]);
        assert_eq!(
            summoned(&mut s, from_deaths(true, false)),
            placed(&[(ORC, &[2]), (PAWN, &[3])])
        );
        let mut s = logged("r9304000-kept-played", &BEHIND, &[GIANT]);
        assert_eq!(summoned(&mut s, from_plays(false)), placed(&[]));
    }
}
