//! The Vainglorious Items' engine pieces (R5865200 to R5865207) on `vg-items-` fixtures.

use jackioh_engine::damage::{DamageArgs, DamageTarget, deal_damage, heal_hero, heal_unit};
use jackioh_engine::effects;
use jackioh_engine::items::{
    counter_first_enemy_spell, healed_units_gain, hero_max_health, hero_missing_health, is_damaging_spell,
    undamaged_since_last_turn,
};
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::harness::{both, in_hand, live, run_effect, setup_catalog, sink_for};

const WALL: &str = "vg-items-wall";
const LEGEND: &str = "vg-items-legend";
const COMMON: &str = "vg-items-common";
const TOP: &str = "vg-items-top";
const CAP: &str = "vg-items-cap";
const CUT: &str = "vg-items-cut";
const OAK: &str = "vg-items-oak";
const AEGIS: &str = "vg-items-aegis";
const BOLT: &str = "vg-items-bolt";
const MEND: &str = "vg-items-mend";
const PLATE: &str = "vg-items-plate";
const READER: &str = "vg-items-reader";

const WALL_HEALTH: i32 = 20;
const ATTACK: i32 = 3;
const CAP_PERCENT: i32 = 60;
const CUT_PERCENT: i32 = 15;
const OAK_HEALTH: i32 = 10;
const BOLT_HIT: i32 = 5;
const BONUS_PERCENT: i32 = 50;
const HERO_START: i32 = 30;

fn def(index: u32, id: &str, type_: &str, rarity: &str, stats: (i32, i32), extra: Value) -> CardDef {
    let face = if type_ == "Unit" {
        json!({ "attack": stats.0, "health": stats.1, "keywords": [], "text": id })
    } else {
        json!({ "keywords": [], "text": id })
    };
    let mut card = json!({
        "id": id,
        "index": index.to_string(),
        "name": format!("{id} (Items fixture)"),
        "set": "Core",
        "type": type_,
        "tags": [],
        "rarity": rarity,
        "token": false,
        "cost": 0,
        "base": face.clone(),
        "radiant": face,
    });
    if let (Value::Object(card), Value::Object(extra)) = (&mut card, extra) {
        card.extend(extra);
    }
    json_as(card)
}

fn flagged(flags: Value) -> CardScripts {
    both(Script {
        static_flags: Some(json_as(flags)),
        ..Script::default()
    })
}

fn register() {
    setup_catalog();
    let mut catalog: CardDefs = registered_catalog().clone();
    let field = |index, id| def(index, id, "Field Spell", "Common", (0, 0), json!({}));
    for card in [
        def(5865240, WALL, "Unit", "Common", (0, WALL_HEALTH), json!({})),
        def(
            5865241,
            LEGEND,
            "Unit",
            "Legendary",
            (ATTACK, WALL_HEALTH),
            json!({}),
        ),
        def(
            5865242,
            COMMON,
            "Unit",
            "Common",
            (ATTACK, WALL_HEALTH),
            json!({}),
        ),
        def(5865243, TOP, "Unit", "Legendary", (1, WALL_HEALTH), json!({})),
        field(5865244, CAP),
        field(5865245, CUT),
        field(5865246, OAK),
        field(5865247, AEGIS),
        def(
            5865248,
            BOLT,
            "Spell",
            "Common",
            (0, 0),
            json!({ "dealsDamage": true }),
        ),
        def(5865249, MEND, "Spell", "Common", (0, 0), json!({})),
        field(5865250, PLATE),
        field(5865251, READER),
    ] {
        catalog.insert(card.id.clone(), card);
    }
    register_catalog(catalog);
    let mut scripts: IndexMap<String, CardScripts> = registered_scripts().clone();
    scripts.insert(CAP.into(), flagged(json!({ "hitCapPercent": CAP_PERCENT })));
    scripts.insert(
        CUT.into(),
        flagged(json!({ "heroDamageCutPercent": CUT_PERCENT })),
    );
    scripts.insert(OAK.into(), flagged(json!({ "heroHealthAura": OAK_HEALTH })));
    scripts.insert(
        TOP.into(),
        flagged(json!({ "attackableOnlyBy": ["Legendary", "Mythic"] })),
    );
    scripts.insert(
        AEGIS.into(),
        both(Script {
            static_flags: Some(json_as(json!({ "heroImmuneToSpells": true }))),
            triggers: vec![counter_first_enemy_spell()],
            ..Script::default()
        }),
    );
    scripts.insert(
        BOLT.into(),
        both(Script {
            cry: Some(hook(|_ctx| {
                vec![effects::damage(json_as(
                    json!({ "to": { "of": "enemyHero" }, "amount": BOLT_HIT }),
                ))]
            })),
            ..Script::default()
        }),
    );
    scripts.insert(
        PLATE.into(),
        both(Script {
            static_flags: Some(json_as(json!({ "healBonusPercent": BONUS_PERCENT }))),
            triggers: vec![healed_units_gain(vec![Keyword::Rush])],
            ..Script::default()
        }),
    );
    scripts.insert(READER.into(), flagged(json!({ "readsDamageTurns": true })));
    register_scripts(scripts);
}

/// p1's main phase: `p1_backrow` set up, `p1_field` and `p2_field` attacking.
fn board(seed: &str, p1_field: Value, p1_backrow: Value, p2_field: Value) -> Scenario {
    register();
    let atk = |list: Value| -> Value {
        Value::Array(
            list.as_array()
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .map(|def| json!({ "def": def, "position": "ATK" }))
                .collect(),
        )
    };
    let mut s = scenario(json!({
        "seed": seed,
        "active": "p1",
        "p1": { "field": atk(p1_field), "backrow": p1_backrow, "hand": [], "library": [WALL, WALL, WALL, WALL] },
        "p2": { "field": atk(p2_field), "hand": [], "library": [WALL, WALL, WALL, WALL] },
    }));
    for player in [P1, P2] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

fn hit(state: &mut GameState, source: Option<&str>, target: DamageTarget, amount: i32) -> i32 {
    let source = source.map(|id| live(state, id));
    let mut sink = sink_for(state);
    deal_damage(
        &mut sink,
        DamageArgs {
            source,
            target,
            amount,
            flags: None,
        },
    )
}

fn unit(state: &GameState, id: &str) -> DamageTarget {
    DamageTarget::Unit {
        instance: live(state, id),
    }
}

fn hero_health(state: &GameState, player: PlayerId) -> i32 {
    state.players[player].hero.health
}

mod r5865200_a_hit_takes_at_most_a_percent_of_max_health {
    use super::*;

    #[test]
    fn r5865200_the_controllers_units_and_hero_are_capped_and_the_enemys_are_not() {
        let mut s = board("r5865200", json!([WALL]), json!([CAP]), json!([WALL]));
        let mine = s.unit_at(P1, 1).id;
        let theirs = s.unit_at(P2, 1).id;
        let state = s.state_mut();
        let capped = WALL_HEALTH * CAP_PERCENT / 100;
        assert_eq!(hit(state, None, unit(state, &mine), WALL_HEALTH), capped);
        assert_eq!(hit(state, None, unit(state, &theirs), WALL_HEALTH), WALL_HEALTH);
        let hero_cap = HERO_START * CAP_PERCENT / 100;
        assert_eq!(
            hit(state, None, DamageTarget::Hero { player: P1 }, HERO_START),
            hero_cap
        );
        assert_eq!(hero_health(state, P1), HERO_START - hero_cap);
    }
}

mod r5865201_the_hero_takes_a_percent_less_after_armor {
    use super::*;

    #[test]
    fn r5865201_the_cut_is_rounded_down_and_only_on_its_controllers_hero() {
        let mut s = board("r5865201", json!([]), json!([CUT]), json!([]));
        let state = s.state_mut();
        // 10 less 15% (1.5, rounded down to 1) is 9.
        assert_eq!(hit(state, None, DamageTarget::Hero { player: P1 }, 10), 9);
        assert_eq!(hit(state, None, DamageTarget::Hero { player: P1 }, 20), 17);
        assert_eq!(hit(state, None, DamageTarget::Hero { player: P2 }, 10), 10);
    }
}

mod r5865202_the_game_keeps_each_hits_turn_once_a_card_reads_it {
    use super::*;

    #[test]
    fn r5865202_a_hit_marks_its_turn_and_it_lapses_after_the_turn_before() {
        let mut s = board("r5865202", json!([WALL]), json!([READER]), json!([]));
        let wall = s.unit_at(P1, 1).id;
        s.end_turn().end_turn();
        assert_eq!(s.state().damage_turns, Some(true));
        let state = s.state_mut();
        let wall_target = unit(state, &wall);
        hit(state, None, wall_target.clone(), 1);
        hit(state, None, DamageTarget::Hero { player: P1 }, 1);
        let turn = state.turn;
        assert_eq!(live(state, &wall).damaged_on_turn, Some(turn));
        assert!(!undamaged_since_last_turn(state, &wall_target));
        s.end_turn();
        assert!(!undamaged_since_last_turn(
            s.state(),
            &DamageTarget::Hero { player: P1 }
        ));
        s.end_turn();
        assert!(undamaged_since_last_turn(
            s.state(),
            &DamageTarget::Hero { player: P1 }
        ));
        assert!(undamaged_since_last_turn(s.state(), &unit(s.state(), &wall)));
    }

    #[test]
    fn r5865202_a_game_with_no_reader_writes_nothing() {
        let mut s = board("r5865202-none", json!([WALL]), json!([]), json!([]));
        let wall = s.unit_at(P1, 1).id;
        s.end_turn().end_turn();
        let state = s.state_mut();
        hit(state, None, unit(state, &wall), 1);
        assert_eq!(state.damage_turns, None);
        assert_eq!(live(state, &wall).damaged_on_turn, None);
    }
}

mod r5865203_a_hero_health_aura_follows_hearthstones_aura_rule {
    use super::*;

    fn with_oak(seed: &str) -> (Scenario, String) {
        let mut s = board(seed, json!([]), json!([]), json!([]));
        let oak = in_hand(s.state_mut(), OAK, P1, 1)[0].id.clone();
        s.play(oak.as_str(), json!({}));
        (s, oak)
    }

    fn remove(s: &mut Scenario, oak: &str) {
        let state = s.state_mut();
        run_effect(
            state,
            effects::destroy(json_as(
                json!({ "target": { "of": "instance", "instanceId": oak } }),
            )),
            P1,
        );
        jackioh_engine::state_check::state_check(&mut sink_for(state));
    }

    #[test]
    fn r5865203_it_lends_health_as_it_starts_acting() {
        let (s, _) = with_oak("r5865203-lend");
        assert_eq!(hero_health(s.state(), P1), HERO_START + OAK_HEALTH);
        assert_eq!(hero_max_health(s.state(), P1), HERO_START + OAK_HEALTH);
        assert_eq!(hero_missing_health(s.state(), P1), 0);
    }

    #[test]
    fn r5865203_at_full_health_losing_it_takes_the_lent_health_back() {
        let (mut s, oak) = with_oak("r5865203-full");
        remove(&mut s, &oak);
        assert_eq!(hero_health(s.state(), P1), HERO_START);
        assert_eq!(s.state().players[P1].hero_health_lent, None);
    }

    #[test]
    fn r5865203_damage_past_the_lent_health_is_not_taken_again() {
        let (mut s, oak) = with_oak("r5865203-hurt");
        let state = s.state_mut();
        hit(state, None, DamageTarget::Hero { player: P1 }, 25);
        remove(&mut s, &oak);
        assert_eq!(hero_health(s.state(), P1), HERO_START + OAK_HEALTH - 25);
    }

    #[test]
    fn r5865203_damage_inside_the_lent_health_leaves_the_starting_health() {
        let (mut s, oak) = with_oak("r5865203-scratch");
        let state = s.state_mut();
        hit(state, None, DamageTarget::Hero { player: P1 }, 4);
        remove(&mut s, &oak);
        assert_eq!(hero_health(s.state(), P1), HERO_START);
    }
}

mod r5865204_a_hero_immune_to_spells_and_the_first_enemy_spell_countered {
    use super::*;

    #[test]
    fn r5865204_a_spell_neither_picks_nor_damages_the_immune_hero() {
        let mut s = board("r5865204-immune", json!([]), json!([AEGIS]), json!([]));
        let state = s.state_mut();
        let bolt = in_hand(state, BOLT, P2, 1)[0].clone();
        let decl = TargetDecl::target(1, 1, json!({ "side": "any", "of": ["hero"] }));
        let picks = jackioh_engine::play_choices::legal_selections_for(state, P2, &bolt, &decl);
        assert_eq!(picks, vec![Selection::Hero { player: P2 }]);
        assert_eq!(
            hit(state, Some(&bolt.id), DamageTarget::Hero { player: P1 }, BOLT_HIT),
            0
        );
        assert_eq!(
            hit(state, None, DamageTarget::Hero { player: P1 }, BOLT_HIT),
            BOLT_HIT
        );
    }

    #[test]
    fn r5865204_the_opponents_first_spell_each_turn_is_countered_and_the_second_resolves() {
        let mut s = board("r5865204-counter", json!([]), json!([AEGIS]), json!([]));
        s.end_turn();
        let bolts = in_hand(s.state_mut(), BOLT, P2, 2);
        let before = hero_health(s.state(), P1);
        s.play(bolts[0].id.as_str(), json!({}));
        assert_eq!(s.count(GameEventType::Countered), 1);
        // The aura keeps the hero out of the second's reach; the point is that it is not countered.
        s.play(bolts[1].id.as_str(), json!({}));
        assert_eq!(s.last_count(GameEventType::Countered), 0);
        assert_eq!(hero_health(s.state(), P1), before);
    }
}

mod r5865205_a_damaging_spell_is_one_the_catalog_marks {
    use super::*;

    #[test]
    fn r5865205_deals_damage_marks_it_and_a_field_spell_is_none() {
        let mut s = board("r5865205", json!([]), json!([CAP]), json!([]));
        let state = s.state_mut();
        let bolt = in_hand(state, BOLT, P1, 1)[0].clone();
        let mend = in_hand(state, MEND, P1, 1)[0].clone();
        let cap = state.players[P1].backrow[0].clone().expect("the cap stands");
        assert!(is_damaging_spell(state, &bolt));
        assert!(!is_damaging_spell(state, &mend));
        assert!(!is_damaging_spell(state, &cap));
    }
}

mod r5865206_heals_grow_by_a_percent_and_a_healed_unit_gains_rush {
    use super::*;

    #[test]
    fn r5865206_a_heal_is_half_again_rounded_down_on_its_side_only() {
        let mut s = board("r5865206-bonus", json!([WALL]), json!([PLATE]), json!([WALL]));
        let mine = s.unit_at(P1, 1).id;
        let state = s.state_mut();
        hit(state, None, unit(state, &mine), 10);
        let instance = live(state, &mine);
        assert_eq!(heal_unit(&mut sink_for(state), &instance, 3), 4);
        hit(state, None, DamageTarget::Hero { player: P1 }, 10);
        hit(state, None, DamageTarget::Hero { player: P2 }, 10);
        assert_eq!(heal_hero(&mut sink_for(state), P1, 4), 6);
        assert_eq!(heal_hero(&mut sink_for(state), P2, 4), 4);
    }

    #[test]
    fn r5865206_a_unit_of_its_side_healed_gains_rush_this_turn() {
        let mut s = board("r5865206-rush", json!([WALL]), json!([PLATE]), json!([]));
        let mine = s.unit_at(P1, 1).id;
        let state = s.state_mut();
        hit(state, None, unit(state, &mine), 2);
        let mend = in_hand(state, MEND, P1, 1)[0].id.clone();
        let mut merged: IndexMap<String, CardScripts> = registered_scripts().clone();
        let target = mine.clone();
        merged.insert(
            MEND.into(),
            both(Script {
                cry: Some(hook(move |_ctx| {
                    vec![effects::heal(json_as(json!({
                        "target": { "of": "instance", "instanceId": target },
                        "amount": 1,
                    })))]
                })),
                ..Script::default()
            }),
        );
        register_scripts(merged);
        s.play(mend.as_str(), json!({}));
        let view = jackioh_engine::layers::unit_view(s.state(), &live(s.state(), &mine));
        assert!(has_keyword(&view.keywords, KeywordKind::Rush));
    }
}

mod r5865207_only_an_attacker_of_a_named_rarity_may_attack_it {
    use super::*;

    #[test]
    fn r5865207_a_legendary_may_and_a_common_may_not() {
        let s = board("r5865207", json!([LEGEND, COMMON]), json!([]), json!([TOP]));
        let legend = s.unit_at(P1, 1).id;
        let common = s.unit_at(P1, 2).id;
        let top = s.unit_at(P2, 1).id;
        let names = |attacker: &str| {
            s.attacks_of(attacker)
                .into_iter()
                .any(|attack| serde_json::to_value(&attack).unwrap().to_string().contains(&top))
        };
        assert!(names(&legend));
        assert!(!names(&common));
    }
}
