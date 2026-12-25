//! Vainglorious wave 1's lanes and stacks (#7770) on `vg-lanes-` fixtures: lane attacks (R7770000, R7770001),
//! backrow stack bases (R7770002 to R7770004), lane-bound and fitting summons (R7770005, R7770006, R8974000), linked
//! pairs (R7770007), tripwires (R7770008) and Lyra's lanes (R7770009 to R7770011).

use jackioh_engine::effects;
use jackioh_engine::effects::{AttackDownLaneArgs, LaneTarget, TargetSpec, lane_target};
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::harness::{both, put_at, run_effect, setup_catalog, slot};

/// VG #149's shape: attacks down its lane at either turn's end.
const KRAKEN: &str = "vg-lanes-kraken";
/// `KRAKEN` at its own turn's end only.
const OWN_TURN: &str = "vg-lanes-own-turn";
const WALL: &str = "vg-lanes-wall";
const TAUNT: &str = "vg-lanes-taunt";
const FLIER: &str = "vg-lanes-flier";
const FIELD_SPELL: &str = "vg-lanes-field-spell";
/// VG #151.1's shape: a Field Spell stack base that Burns.
const PUDDLE: &str = "vg-lanes-puddle";
/// VG #153.1's shape: a 0/5 stack base.
const GROUND: &str = "vg-lanes-ground";
/// Lane 2 or 4 only (VG #188), and lane 3 only (VG #189).
const SIDE_LANES: &str = "vg-lanes-side-lanes";
const MID_LANE: &str = "vg-lanes-mid-lane";
/// Kills any fixture Unit it attacks.
const BRUTE: &str = "vg-lanes-brute";
/// A Unit whose Cry raises a bulwark for 3 turn ends (VG #106's Bright Bulwark).
const LYRA: &str = "vg-lanes-lyra";
/// The same over the Units in the eight zones around it (R8846000), entering either row.
const SQUARE: &str = "vg-lanes-square";
const GIANT: &str = "vg-lanes-giant";
/// VG #132's shape, and a GIGA that prints Flexible too.
const FLEXIBLE: &str = "vg-lanes-flexible";
const FLEXIBLE_GIANT: &str = "vg-lanes-flexible-giant";
/// VG #71's shape: three unit zones.
const WIDE: &str = "vg-lanes-wide";
const BULWARK_TURNS: i32 = 3;
const PUDDLE_BURN: i32 = 3;
const GROUND_DAMAGE: i32 = 3;

const KRAKEN_ATTACK: i32 = 6;
const KRAKEN_HEALTH: i32 = 28;
const WALL_ATTACK: i32 = 2;
const WALL_HEALTH: i32 = 10;
const LANE: i32 = 2;

fn unit(index: u32, id: &str, attack: i32, health: i32, keywords: Value) -> CardDef {
    let face = json!({ "attack": attack, "health": health, "keywords": keywords, "text": id });
    json_as(json!({
        "id": id,
        "index": index.to_string(),
        "name": format!("{id} (lanes fixture)"),
        "set": "Core",
        "type": "Unit",
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": 0,
        "base": face.clone(),
        "radiant": face,
    }))
}

fn field_spell(index: u32, id: &str) -> CardDef {
    let face = json!({ "keywords": [], "text": id });
    json_as(json!({
        "id": id,
        "index": index.to_string(),
        "name": format!("{id} (lanes fixture)"),
        "set": "Core",
        "type": "Field Spell",
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": 1,
        "base": face.clone(),
        "radiant": face,
    }))
}

fn attacks_down_lane(each_turn: bool) -> CardScripts {
    both(Script {
        end_of_turn: Some(hook(|_ctx| {
            vec![effects::attack_down_lane(AttackDownLaneArgs {
                attacker: TargetSpec::SelfCard,
            })]
        })),
        static_flags: each_turn.then(|| StaticFlags {
            end_of_each_turn: Some(true),
            ..StaticFlags::default()
        }),
        ..Script::default()
    })
}

fn register() {
    setup_catalog();
    let mut catalog: CardDefs = registered_catalog().clone();
    let cant_attack = json!([{ "kind": "Can't attack" }, { "kind": "Can't Defend" }]);
    for card in [
        unit(7770900, KRAKEN, KRAKEN_ATTACK, KRAKEN_HEALTH, cant_attack.clone()),
        unit(7770901, OWN_TURN, KRAKEN_ATTACK, KRAKEN_HEALTH, cant_attack),
        unit(7770902, WALL, WALL_ATTACK, WALL_HEALTH, json!([])),
        unit(7770903, TAUNT, 0, WALL_HEALTH, json!([{ "kind": "Taunt" }])),
        unit(
            7770904,
            FLIER,
            WALL_ATTACK,
            WALL_HEALTH,
            json!([{ "kind": "Flying" }]),
        ),
        field_spell(7770905, FIELD_SPELL),
        field_spell(7770906, PUDDLE),
        unit(7770907, GROUND, 0, 5, json!([{ "kind": "Can't attack" }])),
        unit(7770908, SIDE_LANES, WALL_ATTACK, WALL_HEALTH, json!([])),
        unit(7770909, MID_LANE, WALL_ATTACK, WALL_HEALTH, json!([])),
        unit(7770910, BRUTE, 20, 30, json!([])),
        unit(7770911, LYRA, 3, 7, json!([])),
        unit(7770912, SQUARE, 3, 7, json!([{ "kind": "Flying" }])),
        unit(
            7770913,
            GIANT,
            WALL_ATTACK,
            WALL_HEALTH,
            json!([{ "kind": "GIGA" }]),
        ),
        unit(9304003, WIDE, WALL_ATTACK, WALL_HEALTH, json!([])),
        unit(
            7770914,
            FLEXIBLE,
            WALL_ATTACK,
            WALL_HEALTH,
            json!([{ "kind": "Flexible" }]),
        ),
        unit(
            7770915,
            FLEXIBLE_GIANT,
            WALL_ATTACK,
            WALL_HEALTH,
            json!([{ "kind": "GIGA" }, { "kind": "Flexible" }]),
        ),
    ] {
        catalog.insert(card.id.clone(), card);
    }
    register_catalog(catalog);
    let mut scripts: IndexMap<String, CardScripts> = registered_scripts().clone();
    scripts.insert(KRAKEN.into(), attacks_down_lane(true));
    scripts.insert(OWN_TURN.into(), attacks_down_lane(false));
    scripts.insert(
        PUDDLE.into(),
        both(Script {
            static_flags: Some(StaticFlags {
                stack_base: Some(true),
                stacked_attacked_burn: Some(PUDDLE_BURN),
                ..StaticFlags::default()
            }),
            ..Script::default()
        }),
    );
    for (id, lanes) in [(SIDE_LANES, vec![2, 4]), (MID_LANE, vec![3])] {
        scripts.insert(
            id.into(),
            both(Script {
                static_flags: Some(StaticFlags {
                    plays_in_lanes: Some(lanes),
                    ..StaticFlags::default()
                }),
                ..Script::default()
            }),
        );
    }
    scripts.insert(
        WIDE.into(),
        both(Script {
            static_flags: Some(StaticFlags {
                stands_wide: Some(true),
                ..StaticFlags::default()
            }),
            ..Script::default()
        }),
    );
    scripts.insert(
        LYRA.into(),
        both(Script {
            cry: Some(hook(|_ctx| {
                vec![effects::raise_bulwark(effects::RaiseBulwarkArgs {
                    turns: BULWARK_TURNS,
                    square: false,
                })]
            })),
            ..Script::default()
        }),
    );
    scripts.insert(
        SQUARE.into(),
        both(Script {
            cry: Some(hook(|_ctx| {
                vec![effects::raise_bulwark(effects::RaiseBulwarkArgs {
                    turns: BULWARK_TURNS,
                    square: true,
                })]
            })),
            ..Script::default()
        }),
    );
    scripts.insert(
        GROUND.into(),
        both(Script {
            static_flags: Some(StaticFlags {
                stack_base: Some(true),
                stack_base_damage: Some(GROUND_DAMAGE),
                ..StaticFlags::default()
            }),
            ..Script::default()
        }),
    );
    register_scripts(scripts);
}

/// Each side's cards as `(def, lane)` pairs in Attack Position.
fn board(
    seed: &str,
    p1_field: &[(&str, i32)],
    p2_field: &[(&str, i32)],
    p2_backrow: &[(&str, i32)],
) -> Scenario {
    register();
    let placed = |list: &[(&str, i32)]| -> Value {
        Value::Array(
            list.iter()
                .map(|(def, lane)| json!({ "def": def, "lane": lane, "position": "ATK" }))
                .collect(),
        )
    };
    let backrow = Value::Array(
        p2_backrow
            .iter()
            .map(|(def, lane)| json!({ "def": def, "lane": lane, "faceUp": true }))
            .collect(),
    );
    let library = json!([WALL, WALL, WALL, WALL, WALL, WALL]);
    let mut s = scenario(json!({
        "seed": seed,
        "active": "p1",
        "p1": { "field": placed(p1_field), "hand": [], "library": library.clone() },
        "p2": { "field": placed(p2_field), "backrow": backrow, "hand": [], "library": library },
    }));
    for player in [P1, P2] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

fn hero_health(s: &Scenario, player: PlayerId) -> i32 {
    s.state().players[player].hero.health
}

fn damage_of(s: &Scenario, card: &CardInstance) -> i32 {
    s.card(card.id.as_str()).damage
}

mod r7770000_attack_down_this_lane {
    use super::*;

    #[test]
    fn r7770000_it_attacks_the_unit_across_past_taunt_and_cant_attack() {
        let mut s = board(
            "r7770000-across",
            &[(KRAKEN, LANE)],
            &[(TAUNT, 1), (WALL, LANE)],
            &[(FIELD_SPELL, LANE)],
        );
        let kraken = s.unit_at(P1, LANE);
        let across = s.unit_at(P2, LANE);
        let taunt = s.unit_at(P2, 1);
        let hero = hero_health(&s, P2);
        assert_eq!(
            lane_target(s.state(), &kraken),
            Some(LaneTarget::Unit(across.clone()))
        );
        s.end_turn();
        assert_eq!(damage_of(&s, &across), KRAKEN_ATTACK);
        assert_eq!(
            damage_of(&s, &kraken),
            WALL_ATTACK,
            "the Unit across strikes back"
        );
        assert_eq!(damage_of(&s, &taunt), 0);
        assert_eq!(hero_health(&s, P2), hero);
        s.expect_in_zone(FIELD_SPELL, "field");
    }

    #[test]
    fn r7770000_an_empty_unit_zone_sends_the_hit_to_the_backrow_card() {
        let mut s = board(
            "r7770000-backrow",
            &[(KRAKEN, LANE)],
            &[(WALL, 1)],
            &[(FIELD_SPELL, LANE)],
        );
        let kraken = s.unit_at(P1, LANE);
        let spell = must(s.backrow(P2, LANE), "the Field Spell");
        let hero = hero_health(&s, P2);
        assert_eq!(
            lane_target(s.state(), &kraken),
            Some(LaneTarget::Backrow(spell.clone()))
        );
        s.end_turn();
        s.expect_in_zone(spell.id.as_str(), "graveyard");
        assert_eq!(hero_health(&s, P2), hero);
        assert_eq!(damage_of(&s, &kraken), 0);
    }

    #[test]
    fn r7770000_an_empty_lane_sends_the_hit_to_the_hero() {
        let mut s = board(
            "r7770000-hero",
            &[(KRAKEN, LANE)],
            &[(WALL, 1)],
            &[(FIELD_SPELL, 3)],
        );
        let kraken = s.unit_at(P1, LANE);
        let hero = hero_health(&s, P2);
        assert_eq!(lane_target(s.state(), &kraken), Some(LaneTarget::Hero(P2)));
        s.end_turn();
        assert_eq!(hero_health(&s, P2), hero - KRAKEN_ATTACK);
        s.expect_in_zone(FIELD_SPELL, "field");
    }

    #[test]
    fn r7770000_a_unit_it_may_not_attack_is_passed_over() {
        let mut s = board("r7770000-flier", &[(KRAKEN, LANE)], &[(FLIER, LANE)], &[]);
        let kraken = s.unit_at(P1, LANE);
        let flier = s.unit_at(P2, LANE);
        let hero = hero_health(&s, P2);
        assert_eq!(lane_target(s.state(), &kraken), Some(LaneTarget::Hero(P2)));
        s.end_turn();
        assert_eq!(damage_of(&s, &flier), 0);
        assert_eq!(hero_health(&s, P2), hero - KRAKEN_ATTACK);
    }
}

mod r7770001_end_of_either_players_turn {
    use super::*;

    #[test]
    fn r7770001_it_attacks_at_the_end_of_each_players_turn() {
        let mut s = board("r7770001-each", &[(KRAKEN, LANE)], &[(WALL, 1)], &[]);
        let hero = hero_health(&s, P2);
        s.end_turn();
        assert_eq!(hero_health(&s, P2), hero - KRAKEN_ATTACK);
        assert_eq!(s.state().active, P2);
        s.end_turn();
        assert_eq!(hero_health(&s, P2), hero - 2 * KRAKEN_ATTACK);
    }

    #[test]
    fn r7770001_without_the_flag_only_its_controllers_turn_runs_it() {
        let mut s = board("r7770001-own", &[(OWN_TURN, LANE)], &[(WALL, 1)], &[]);
        let hero = hero_health(&s, P2);
        s.end_turn();
        assert_eq!(hero_health(&s, P2), hero - KRAKEN_ATTACK);
        s.end_turn();
        assert_eq!(hero_health(&s, P2), hero - KRAKEN_ATTACK);
    }
}

/// P1 holds `hand` with `p1` on its field; P2 has an attacker.
fn stack_board(seed: &str, hand: &[&str], p1: &[(&str, &str, i32)], p2: &[(&str, &str, i32)]) -> Scenario {
    register();
    let side = |list: &[(&str, &str, i32)], row: &str| -> Value {
        Value::Array(
            list.iter()
                .filter(|(_, r, _)| *r == row)
                .map(|(def, _, lane)| {
                    if row == "units" {
                        json!({ "def": def, "lane": lane, "position": "ATK" })
                    } else {
                        json!({ "def": def, "lane": lane, "faceUp": true })
                    }
                })
                .collect(),
        )
    };
    let library = json!([WALL, WALL, WALL, WALL, WALL, WALL]);
    let mut s = scenario(json!({
        "seed": seed,
        "active": "p1",
        "p1": { "field": side(p1, "units"), "backrow": side(p1, "backrow"), "hand": hand, "library": library.clone() },
        "p2": { "field": side(p2, "units"), "backrow": side(p2, "backrow"), "hand": [], "library": library },
    }));
    for player in [P1, P2] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

fn offered_zones(s: &Scenario, card: &str) -> Vec<(Row, i32)> {
    s.plays_of(card)
        .into_iter()
        .filter_map(|action| match action {
            ActionBody::Play { zone, .. } => zone.map(|zone| (zone.row, zone.lane)),
            _ => None,
        })
        .collect()
}

mod r7770002_a_backrow_stack_base {
    use super::*;

    #[test]
    fn r7770002_a_unit_is_played_onto_a_field_spell_stack_base_and_stands_there() {
        let mut s = stack_board(
            "r7770002-onto",
            &[WALL],
            &[(PUDDLE, "backrow", 3), (FIELD_SPELL, "backrow", 4)],
            &[(WALL, "units", 1)],
        );
        let zones = offered_zones(&s, WALL);
        assert!(zones.contains(&(Row::Backrow, 3)), "{zones:?}");
        assert!(
            !zones.contains(&(Row::Backrow, 4)),
            "a Field Spell without the flag is no base"
        );
        let puddle = must(s.backrow(P1, 3), "the puddle");
        let wall = s.hand(P1)[0].clone();
        s.play(wall.id.as_str(), json!({ "zone": 3, "row": "backrow" }));
        let top = must(s.backrow(P1, 3), "the zone's top");
        assert_eq!(top.id, wall.id);
        assert!(top.position.is_some(), "it stands, a Unit");
        let beneath: Vec<String> = jackioh_engine::zones::beneath_at(
            s.state(),
            jackioh_engine::zones::ZoneSlot {
                player: P1,
                row: Row::Backrow,
                lane: 3,
            },
        )
        .iter()
        .map(|card| card.id.clone())
        .collect();
        assert_eq!(beneath, vec![puddle.id.clone()]);
    }

    #[test]
    fn r7770002_the_opponents_base_is_not_offered() {
        let s = stack_board(
            "r7770002-theirs",
            &[WALL],
            &[],
            &[(PUDDLE, "backrow", 3), (WALL, "units", 1)],
        );
        let zones = offered_zones(&s, WALL);
        assert!(zones.iter().all(|(row, _)| *row == Row::Units), "{zones:?}");
    }
}

mod r7770003_damage_as_it_is_stacked {
    use super::*;

    #[test]
    fn r7770003_a_unit_played_onto_the_base_takes_its_damage() {
        let mut s = stack_board(
            "r7770003-damage",
            &[WALL],
            &[(GROUND, "units", 2)],
            &[(WALL, "units", 1)],
        );
        assert!(offered_zones(&s, WALL).contains(&(Row::Units, 2)));
        let wall = s.hand(P1)[0].clone();
        s.play(wall.id.as_str(), json!({ "zone": 2 }));
        assert_eq!(s.unit_at(P1, 2).id, wall.id);
        assert_eq!(s.card(wall.id.as_str()).damage, GROUND_DAMAGE);
    }

    #[test]
    fn r7770003_a_unit_played_into_an_open_zone_takes_none() {
        let mut s = stack_board(
            "r7770003-open",
            &[WALL],
            &[(GROUND, "units", 2)],
            &[(WALL, "units", 1)],
        );
        let wall = s.hand(P1)[0].clone();
        s.play(wall.id.as_str(), json!({ "zone": 3 }));
        assert_eq!(s.card(wall.id.as_str()).damage, 0);
    }
}

mod r7770004_burn_when_attacked_on_the_base {
    use super::*;

    #[test]
    fn r7770004_a_unit_on_the_base_gets_burn_when_attacked() {
        let mut s = stack_board(
            "r7770004-burn",
            &[WALL],
            &[(PUDDLE, "backrow", 3)],
            &[(WALL, "units", 1)],
        );
        let wall = s.hand(P1)[0].clone();
        s.play(wall.id.as_str(), json!({ "zone": 3, "row": "backrow" }));
        s.end_turn();
        let attacker = s.unit_at(P2, 1);
        s.attack(attacker.id.as_str(), wall.id.as_str());
        assert_eq!(
            jackioh_engine::afflictions::burn_on(s.card(wall.id.as_str())),
            PUDDLE_BURN
        );
    }

    #[test]
    fn r7770004_a_unit_off_any_base_gets_none() {
        let mut s = stack_board("r7770004-none", &[], &[(WALL, "units", 3)], &[(WALL, "units", 1)]);
        let wall = s.unit_at(P1, 3);
        s.end_turn();
        let attacker = s.unit_at(P2, 1);
        s.attack(attacker.id.as_str(), wall.id.as_str());
        assert_eq!(jackioh_engine::afflictions::burn_on(s.card(wall.id.as_str())), 0);
    }
}

mod r7770005_lane_bound_plays {
    use super::*;

    #[test]
    fn r7770005_only_its_lanes_are_offered_and_another_is_refused() {
        let mut s = stack_board("r7770005-lanes", &[SIDE_LANES], &[], &[(WALL, "units", 1)]);
        let zones = offered_zones(&s, SIDE_LANES);
        assert_eq!(zones, vec![(Row::Units, 2), (Row::Units, 4)]);
        let card = s.hand(P1)[0].clone();
        let id = card.id.clone();
        s.expect_refused(move |s| s.play(id.as_str(), json!({ "zone": 1 })));
        s.play(card.id.as_str(), json!({}));
        assert_eq!(s.unit_at(P1, 2).id, card.id, "no zone named: its first lane");
    }

    #[test]
    fn r7770005_with_its_lanes_full_it_cannot_be_played() {
        let s = stack_board(
            "r7770005-full",
            &[MID_LANE],
            &[(WALL, "units", 3)],
            &[(WALL, "units", 1)],
        );
        assert!(!s.can_play(MID_LANE));
    }
}

mod r7770006_summoned_where_each_fits {
    use super::*;

    fn fitting(def_ids: &[&str]) -> Effect {
        effects::summon_fitting(effects::SummonFittingArgs {
            def_ids: def_ids.iter().map(|id| id.to_string()).collect(),
            ..Default::default()
        })
    }

    #[test]
    fn r7770006_lane_bound_cards_take_their_lanes_first() {
        let mut s = stack_board("r7770006-fit", &[], &[], &[(WALL, "units", 1)]);
        run_effect(
            s.state_mut(),
            fitting(&[WALL, WALL, SIDE_LANES, MID_LANE, WALL]),
            P1,
        );
        let at = |lane: i32| s.unit(P1, lane).map(|card| card.def_id);
        assert_eq!(at(2).as_deref(), Some(SIDE_LANES));
        assert_eq!(at(3).as_deref(), Some(MID_LANE));
        assert_eq!(at(1).as_deref(), Some(WALL));
        assert_eq!(at(4).as_deref(), Some(WALL));
        assert_eq!(at(5).as_deref(), Some(WALL));
    }

    #[test]
    fn r7770006_a_card_with_no_lane_open_is_skipped() {
        let mut s = stack_board("r7770006-skip", &[], &[(WALL, "units", 3)], &[(WALL, "units", 1)]);
        run_effect(s.state_mut(), fitting(&[MID_LANE, WALL]), P1);
        let mids = (1..=5)
            .filter(|lane| s.unit(P1, *lane).is_some_and(|card| card.def_id == MID_LANE))
            .count();
        assert_eq!(mids, 0);
        assert_eq!(s.unit(P1, 1).map(|card| card.def_id).as_deref(), Some(WALL));
    }
}

mod r8974000_the_flexible_cards_come_last {
    use super::*;

    /// Summons `def_ids` for P1 and returns them as `(def, row, lane)` in the order they arrived.
    fn summoned(
        s: &mut Scenario,
        def_ids: &[&str],
        flexible_in_turn: Option<bool>,
    ) -> Vec<(String, Row, i32)> {
        let effect = effects::summon_fitting(effects::SummonFittingArgs {
            def_ids: def_ids.iter().map(|id| id.to_string()).collect(),
            flexible_in_turn,
            ..Default::default()
        });
        run_effect(s.state_mut(), effect, P1)
            .into_iter()
            .filter_map(|event| match event {
                GameEvent::Summoned {
                    def_id, row, lane, ..
                } => Some((def_id, row, lane)),
                _ => None,
            })
            .collect()
    }

    fn placed(list: &[(&str, Row, i32)]) -> Vec<(String, Row, i32)> {
        list.iter()
            .map(|(def_id, row, lane)| (def_id.to_string(), *row, *lane))
            .collect()
    }

    #[test]
    fn r8974000_lane_bound_then_one_row_then_flexible_in_printed_order() {
        let mut s = stack_board("r8974000-order", &[], &[], &[(WALL, "units", 1)]);
        let list = [FLEXIBLE, WALL, FLIER, FIELD_SPELL, MID_LANE, TAUNT];
        assert_eq!(
            summoned(&mut s, &list, None),
            placed(&[
                (MID_LANE, Row::Units, 3),
                (WALL, Row::Units, 1),
                (FIELD_SPELL, Row::Backrow, 1),
                (TAUNT, Row::Units, 2),
                (FLEXIBLE, Row::Units, 4),
                (FLIER, Row::Units, 5),
            ])
        );
    }

    #[test]
    fn r8974000_a_giga_card_goes_with_the_one_row_cards_though_it_prints_flexible() {
        let mut s = stack_board("r8974000-giga", &[], &[], &[(WALL, "units", 1)]);
        assert_eq!(
            summoned(&mut s, &[FLEXIBLE, FLEXIBLE_GIANT], None),
            placed(&[(FLEXIBLE_GIANT, Row::Units, 1), (FLEXIBLE, Row::Units, 3)])
        );
    }

    #[test]
    fn r8974000_a_flexible_card_stands_in_the_backrow_once_the_unit_row_is_full() {
        let mut s = stack_board(
            "r8974000-backrow",
            &[],
            &[(WALL, "units", 1), (WALL, "units", 2), (WALL, "units", 3)],
            &[(WALL, "units", 1)],
        );
        assert_eq!(
            summoned(&mut s, &[FLEXIBLE, FLEXIBLE, WALL, TAUNT], None),
            placed(&[
                (WALL, Row::Units, 4),
                (TAUNT, Row::Units, 5),
                (FLEXIBLE, Row::Backrow, 1),
                (FLEXIBLE, Row::Backrow, 2),
            ])
        );
        let standing = must(s.backrow(P1, 1), "the first Flexible Unit");
        assert!(standing.position.is_some(), "it stands, a Unit");
    }

    #[test]
    fn r8974000_a_card_with_no_zone_is_skipped_and_the_rest_arrive() {
        let full: Vec<(&str, &str, i32)> = (1..=5).map(|lane| (WALL, "units", lane)).collect();
        let mut s = stack_board("r8974000-skip", &[], &full, &[(WALL, "units", 1)]);
        assert_eq!(
            summoned(&mut s, &[MID_LANE, FLEXIBLE, WALL, FIELD_SPELL], None),
            placed(&[(FIELD_SPELL, Row::Backrow, 1), (FLEXIBLE, Row::Backrow, 2)])
        );
    }

    #[test]
    fn r8974000_r767000_a_kept_script_still_summons_them_in_turn() {
        let mut s = stack_board("r8974000-kept", &[], &[], &[(WALL, "units", 1)]);
        assert_eq!(
            summoned(&mut s, &[FLEXIBLE, WALL, MID_LANE], Some(true)),
            placed(&[
                (MID_LANE, Row::Units, 3),
                (FLEXIBLE, Row::Units, 1),
                (WALL, Row::Units, 2),
            ])
        );
    }
}

mod r7770007_a_linked_pair {
    use super::*;

    fn link(s: &mut Scenario, a: &CardInstance, b: &CardInstance) {
        let target = |card: &CardInstance| {
            effects::LinkedCard::Target(TargetSpec::Instance {
                instance_id: card.id.clone(),
            })
        };
        run_effect(
            s.state_mut(),
            effects::link_deaths(effects::LinkDeathsArgs {
                a: target(a),
                b: target(b),
            }),
            P1,
        );
    }

    #[test]
    fn r7770007_when_one_dies_the_other_is_destroyed() {
        let mut s = stack_board(
            "r7770007-pair",
            &[],
            &[(WALL, "units", 1), (WALL, "units", 2), (WALL, "units", 3)],
            &[(BRUTE, "units", 1)],
        );
        let (a, b, c) = (s.unit_at(P1, 1), s.unit_at(P1, 2), s.unit_at(P1, 3));
        link(&mut s, &a, &b);
        s.end_turn();
        let brute = s.unit_at(P2, 1);
        s.attack(brute.id.as_str(), a.id.as_str());
        s.expect_in_zone(a.id.as_str(), "graveyard");
        s.expect_in_zone(b.id.as_str(), "graveyard");
        s.expect_in_zone(c.id.as_str(), "field");
    }

    /// R1839000: nothing reaches a Dormant partner, so it stays when the other dies.
    #[test]
    fn r7770007_r1839000_a_dormant_partner_stays() {
        let mut s = stack_board(
            "r7770007-dormant",
            &[],
            &[(WALL, "units", 1), (WALL, "units", 2)],
            &[(BRUTE, "units", 1)],
        );
        let (a, b) = (s.unit_at(P1, 1), s.unit_at(P1, 2));
        link(&mut s, &a, &b);
        s.card_mut(b.id.as_str()).slumber = Some(jackioh_engine::Slumber { turns: Some(3) });
        s.end_turn();
        let brute = s.unit_at(P2, 1);
        s.attack(brute.id.as_str(), a.id.as_str());
        s.expect_in_zone(a.id.as_str(), "graveyard");
        s.expect_in_zone(b.id.as_str(), "field");
    }

    #[test]
    fn r7770007_an_unlinked_neighbour_stays() {
        let mut s = stack_board(
            "r7770007-unlinked",
            &[],
            &[(WALL, "units", 1), (WALL, "units", 2)],
            &[(BRUTE, "units", 1)],
        );
        let (a, b) = (s.unit_at(P1, 1), s.unit_at(P1, 2));
        s.end_turn();
        let brute = s.unit_at(P2, 1);
        s.attack(brute.id.as_str(), a.id.as_str());
        s.expect_in_zone(a.id.as_str(), "graveyard");
        s.expect_in_zone(b.id.as_str(), "field");
    }
}

mod r7770008_tripwires {
    use super::*;

    /// P2's side wired across `rows`; P2 to play a Unit or a Field Spell.
    fn wired(seed: &str, rows: Vec<Row>) -> Scenario {
        register();
        let library = json!([WALL, WALL, WALL, WALL, WALL, WALL]);
        let mut s = scenario(json!({
            "seed": seed,
            "active": "p2",
            "p1": { "field": [{ "def": WALL, "lane": 1, "position": "ATK" }], "hand": [WALL], "library": library.clone() },
            "p2": { "field": [{ "def": WALL, "lane": 1, "position": "ATK" }], "hand": [WALL, FIELD_SPELL], "library": library },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        run_effect(
            s.state_mut(),
            effects::stretch_tripwire(effects::StretchTripwireArgs { rows, player: None }),
            P1,
        );
        s
    }

    fn locked(s: &Scenario, player: PlayerId, row: Row, lane: i32) -> bool {
        jackioh_engine::zones::is_locked(s.state(), jackioh_engine::zones::ZoneSlot { player, row, lane })
    }

    #[test]
    fn r7770008_a_card_played_along_the_wire_locks_its_zone() {
        let mut s = wired("r7770008-units", vec![Row::Units]);
        assert_eq!(s.view(P1).opponent.tripwires, Some(vec![Row::Units]), "public");
        let wall = s
            .hand(P2)
            .into_iter()
            .find(|card| card.def_id == WALL)
            .map(|card| card.id);
        let wall = must(wall, "P2's Unit");
        s.play(wall.as_str(), json!({ "zone": 3 }));
        s.expect_in_zone(wall.as_str(), "field");
        assert!(locked(&s, P2, Row::Units, 3));
        assert!(!locked(&s, P2, Row::Units, 2));
        let spell = must(s.hand(P2).first().map(|card| card.id.clone()), "P2's Field Spell");
        s.play(spell.as_str(), json!({ "zone": 3 }));
        assert!(!locked(&s, P2, Row::Backrow, 3), "the backrow is not wired");
    }

    /// P2 plays `def` in `lane` with both its rows wired: the lanes Locked in each row, and the `locked` events.
    fn locked_by(def: &str, lane: i32) -> (Vec<i32>, Vec<i32>, usize) {
        let mut s = wired("r9304001-lanes", vec![Row::Units, Row::Backrow]);
        s.state_mut().players[P2].units = vec![None; 5];
        let big = put_in_hand(&mut s, def);
        s.play(big.as_str(), json!({ "zone": lane }));
        let events = s
            .last_events()
            .iter()
            .filter(|event| matches!(event, GameEvent::Locked { .. }))
            .count();
        let lanes = |row: Row| (1..=5).filter(|lane| locked(&s, P2, row, *lane)).collect();
        (lanes(Row::Units), lanes(Row::Backrow), events)
    }

    fn put_in_hand(s: &mut Scenario, def: &str) -> String {
        let card = must(s.state_mut().players[P2].hand.first_mut(), "a card in P2's hand");
        card.def_id = def.to_string();
        card.id.clone()
    }

    #[test]
    fn r9304001_a_giga_on_the_wire_locks_both_its_zones_in_that_row() {
        assert_eq!(locked_by(GIANT, 2), (vec![2, 3], vec![], 2));
        assert_eq!(
            locked_by(WALL, 2),
            (vec![2], vec![], 1),
            "a one-zone card Locks one"
        );
    }

    #[test]
    fn r9304001_a_wide_unit_locks_its_three_zones() {
        assert_eq!(locked_by(WIDE, 2), (vec![2, 3, 4], vec![], 3));
    }

    #[test]
    fn r7770008_both_rows_and_only_the_wired_side() {
        let mut s = wired("r7770008-both", vec![Row::Units, Row::Backrow]);
        let spell = s
            .hand(P2)
            .into_iter()
            .find(|card| card.def_id == FIELD_SPELL)
            .map(|card| card.id);
        let spell = must(spell, "P2's Field Spell");
        s.play(spell.as_str(), json!({ "zone": 2 }));
        assert!(locked(&s, P2, Row::Backrow, 2));
        s.end_turn();
        let wall = must(s.hand(P1).first().map(|card| card.id.clone()), "P1's Unit");
        s.play(wall.as_str(), json!({ "zone": 2 }));
        assert!(!locked(&s, P1, Row::Units, 2), "P1's own side has no wire");
    }
}

/// One effect applied with `card` running it, as its controller's; no settle.
fn run_as_card(s: &mut Scenario, card: &CardInstance, effect: Effect) {
    let state = s.state_mut();
    let (mut events, mut rng) = events_and_rng(state);
    {
        let mut sink = EngineSink::new(state, &mut events, &mut rng);
        let mut ctx = jackioh_engine::resolve::make_context(
            &mut sink,
            Some(card),
            jackioh_engine::resolve::HookOptions {
                controller: Some(card.controller),
                ..Default::default()
            },
        );
        (effect.apply)(&mut ctx);
    }
    state.rng_cursor = rng.cursor();
}

mod r7770009_a_move_to_any_open_zone {
    use super::*;
    use jackioh_engine::wire::ZoneRef;

    fn zone(player: PlayerId, lane: i32) -> ZoneRef {
        ZoneRef {
            player,
            row: Row::Units,
            lane,
        }
    }

    #[test]
    fn r7770009_either_sides_open_unit_zones_are_offered() {
        let mut s = stack_board(
            "r7770009-offer",
            &[],
            &[(WALL, "units", 1)],
            &[(WALL, "units", 1)],
        );
        let wall = s.unit_at(P1, 1);
        let zones = effects::move_zones_for(s.state(), &wall);
        assert_eq!(zones.len(), 8, "{zones:?}");
        assert!(zones.contains(&zone(P1, 5)) && zones.contains(&zone(P2, 2)));
        assert!(!zones.contains(&zone(P2, 1)) && !zones.contains(&zone(P1, 1)));
        run_as_card(
            &mut s,
            &wall,
            effects::ask_move_zone(effects::AskMoveZoneArgs {
                target: TargetSpec::SelfCard,
                step: "passage".into(),
            }),
        );
        let pending = must(s.state().pending.clone(), "the zone prompt");
        assert_eq!(pending.kind, PromptKind::Cell);
        assert_eq!(pending.options.len(), 8);
    }

    #[test]
    fn r7770009_a_move_on_its_side_keeps_control_and_across_hands_it_over() {
        let mut s = stack_board("r7770009-move", &[], &[(WALL, "units", 1)], &[(WALL, "units", 1)]);
        let wall = s.unit_at(P1, 1);
        let move_to = |at: ZoneRef| {
            effects::move_to_any_zone(effects::MoveToAnyZoneArgs {
                target: TargetSpec::Instance {
                    instance_id: wall.id.clone(),
                },
                zone: Some(at),
            })
        };
        run_effect(s.state_mut(), move_to(zone(P1, 4)), P1);
        assert_eq!(s.unit_at(P1, 4).id, wall.id);
        assert!(s.unit(P1, 1).is_none());
        run_effect(s.state_mut(), move_to(zone(P2, 1)), P1);
        assert_eq!(s.unit_at(P1, 4).id, wall.id, "an occupied zone is no move");
        run_effect(s.state_mut(), move_to(zone(P2, 3)), P1);
        assert_eq!(s.unit_at(P2, 3).id, wall.id);
        assert_eq!(s.card(wall.id.as_str()).controller, P2);
    }

    /// R7770009, R171: a move across enters its new side this turn, as a steal does; one on its side does not.
    #[test]
    fn r7770009_r171_a_move_across_enters_the_new_side_this_turn() {
        let mut s = stack_board("r7770009-enters", &[], &[(WALL, "units", 1)], &[]);
        let wall = s.unit_at(P1, 1);
        let earlier = s.state().turn - 1;
        s.card_mut(wall.id.as_str()).summoned_turn = Some(earlier);
        let move_to = |at: ZoneRef| {
            effects::move_to_any_zone(effects::MoveToAnyZoneArgs {
                target: TargetSpec::Instance {
                    instance_id: wall.id.clone(),
                },
                zone: Some(at),
            })
        };
        run_effect(s.state_mut(), move_to(zone(P1, 4)), P1);
        assert_eq!(
            s.card(wall.id.as_str()).summoned_turn,
            Some(earlier),
            "no entry on its own side"
        );
        run_effect(s.state_mut(), move_to(zone(P2, 3)), P1);
        let turn = s.state().turn;
        assert_eq!(
            s.card(wall.id.as_str()).summoned_turn,
            Some(turn),
            "it entered its new side"
        );
    }
}

mod r7770010_a_lane_sigil {
    use super::*;

    #[test]
    fn r7770010_it_hurts_enemies_and_heals_allies_in_its_lane_at_each_turn_end() {
        let mut s = stack_board(
            "r7770010-sigil",
            &[],
            &[(WALL, "units", 2), (WALL, "units", 3)],
            &[(WALL, "units", 2)],
        );
        let (ally, outside, enemy) = (s.unit_at(P1, 2), s.unit_at(P1, 3), s.unit_at(P2, 2));
        s.card_mut(ally.id.as_str()).damage = 5;
        run_effect(
            s.state_mut(),
            effects::throw_lane_sigil(effects::ThrowLaneSigilArgs {
                lane: Some(2),
                damage: 4,
                heal: 4,
                turns: 3,
            }),
            P1,
        );
        assert_eq!(
            s.view(P2).opponent.lane_sigils.map(|sigils| sigils.len()),
            Some(1),
            "public"
        );
        s.end_turn();
        assert_eq!(s.card(enemy.id.as_str()).damage, 4);
        assert_eq!(s.card(ally.id.as_str()).damage, 1);
        assert_eq!(s.card(outside.id.as_str()).damage, 0);
        s.end_turn();
        assert_eq!(s.card(enemy.id.as_str()).damage, 8);
        s.end_turn();
        s.expect_in_zone(enemy.id.as_str(), "graveyard");
        assert!(
            s.state().players[P1].lane_sigils.is_none(),
            "spent after its third turn end"
        );
    }
}

mod r7770011_a_bulwark {
    use super::*;

    #[test]
    fn r7770011_the_cards_beside_it_are_vanilla_until_it_dissipates() {
        let mut s = stack_board(
            "r7770011-bulwark",
            &[LYRA],
            &[
                (TAUNT, "units", 2),
                (WALL, "units", 4),
                (WALL, "units", 1),
                (FIELD_SPELL, "backrow", 2),
            ],
            &[(WALL, "units", 1)],
        );
        let (taunt, wall, far) = (s.unit_at(P1, 2), s.unit_at(P1, 4), s.unit_at(P1, 1));
        let spell = must(s.backrow(P1, 2), "the Field Spell");
        let lyra = s.hand(P1)[0].clone();
        s.play(lyra.id.as_str(), json!({ "zone": 3 }));
        for card in [&taunt, &wall, &spell] {
            assert!(s.card(card.id.as_str()).vanilla, "{} is Vanilla", card.def_id);
        }
        assert!(!s.card(far.id.as_str()).vanilla);
        assert!(!s.card(lyra.id.as_str()).vanilla);
        assert!(
            !s.stats(taunt.id.as_str())
                .keywords
                .iter()
                .any(|k| k.kind() == KeywordKind::Taunt)
        );
        let covered = s.view(P2).opponent.bulwarks.map(|views| views[0].zones.clone());
        let beside = [2, 4].into_iter().flat_map(|lane| {
            jackioh_engine::zones::BOTH_ROWS.map(|row| ZoneRef {
                player: P1,
                row,
                lane,
            })
        });
        assert_eq!(covered, Some(beside.collect()));
        for _ in 0..BULWARK_TURNS {
            s.end_turn();
        }
        for card in [&taunt, &wall, &spell] {
            assert!(
                !s.card(card.id.as_str()).vanilla,
                "{} has its text back",
                card.def_id
            );
        }
        assert!(
            s.stats(taunt.id.as_str())
                .keywords
                .iter()
                .any(|k| k.kind() == KeywordKind::Taunt)
        );
    }
}

mod r8846000_a_square_bulwark {
    use super::*;

    /// The zones of `lanes` in `player`'s `row`.
    fn zones(player: PlayerId, row: Row, lanes: &[i32]) -> Vec<ZoneRef> {
        lanes
            .iter()
            .map(|lane| ZoneRef {
                player,
                row,
                lane: *lane,
            })
            .collect()
    }

    fn covered(s: &Scenario) -> Vec<ZoneRef> {
        must(s.view(P1).you.bulwarks, "a bulwark")[0].zones.clone()
    }

    fn is_vanilla(s: &Scenario, card: &CardInstance) -> bool {
        s.card(card.id.as_str()).vanilla
    }

    #[test]
    fn r8846000_it_covers_the_units_in_the_8_zones_around_it_until_it_fades() {
        let mut s = stack_board(
            "r8846000-square",
            &[SQUARE],
            &[
                (TAUNT, "units", 2),
                (WALL, "units", 5),
                (FIELD_SPELL, "backrow", 4),
            ],
            &[
                (WALL, "units", 1),
                (TAUNT, "units", 3),
                (WALL, "units", 4),
                (FIELD_SPELL, "backrow", 3),
            ],
        );
        let flier = put_at(s.state_mut(), FLIER, slot(P1, Row::Backrow, 2));
        let near = [s.unit_at(P1, 2), s.unit_at(P2, 3), s.unit_at(P2, 4), flier];
        let far = [
            s.unit_at(P1, 5),
            s.unit_at(P2, 1),
            must(s.backrow(P1, 4), "p1's Field Spell"),
            must(s.backrow(P2, 3), "p2's Field Spell"),
        ];
        s.play(SQUARE, json!({ "zone": 3 }));
        assert_eq!(
            covered(&s),
            [
                zones(P1, Row::Backrow, &[2, 3, 4]),
                zones(P1, Row::Units, &[2, 4]),
                zones(P2, Row::Units, &[2, 3, 4]),
            ]
            .concat(),
            "eight zones"
        );
        for card in &near {
            assert!(is_vanilla(&s, card), "{} is Vanilla", card.def_id);
        }
        for card in &far {
            assert!(!is_vanilla(&s, card), "{} keeps its text", card.def_id);
        }
        assert!(!s.card(SQUARE).vanilla, "never its own card");
        for _ in 0..BULWARK_TURNS {
            s.end_turn();
        }
        for card in &near {
            assert!(!is_vanilla(&s, card), "{} has its text back", card.def_id);
        }
    }

    #[test]
    fn r8846000_at_the_boards_edge_it_covers_the_zones_there_are() {
        let mut s = stack_board("r8846000-edge", &[SQUARE], &[], &[]);
        s.play(SQUARE, json!({ "zone": 1 }));
        assert_eq!(
            covered(&s),
            [
                zones(P1, Row::Backrow, &[1, 2]),
                zones(P1, Row::Units, &[2]),
                zones(P2, Row::Units, &[1, 2]),
            ]
            .concat()
        );
    }

    #[test]
    fn r8846000_standing_in_the_backrow_it_covers_its_own_side() {
        let mut s = stack_board("r8846000-backrow", &[], &[], &[(WALL, "units", 3)]);
        let anchor = put_at(s.state_mut(), SQUARE, slot(P1, Row::Backrow, 3)).id;
        let square = effects::lanes::Bulwark {
            anchor_id: anchor,
            turns_left: BULWARK_TURNS,
            square: Some(true),
        };
        s.state_mut().players[P1].bulwarks = Some(vec![square]);
        assert_eq!(
            covered(&s),
            [
                zones(P1, Row::Backrow, &[2, 4]),
                zones(P1, Row::Units, &[2, 3, 4]),
            ]
            .concat()
        );
    }

    #[test]
    fn r8846000_a_giga_unit_reaching_into_it_is_covered() {
        let mut s = stack_board("r8846000-giga", &[SQUARE], &[], &[]);
        // Anchored in lane 1, it fills lanes 1 and 2; the square starts at lane 2.
        let giant = put_at(s.state_mut(), GIANT, slot(P2, Row::Units, 1));
        assert!(
            s.card(giant.id.as_str()).giga == Some(true),
            "setup: it stands GIGA"
        );
        s.play(SQUARE, json!({ "zone": 3 }));
        assert!(is_vanilla(&s, &giant));
    }

    #[test]
    fn r8846000_it_stops_at_a_slash() {
        let mut s = stack_board(
            "r8846000-slash",
            &[SQUARE],
            &[],
            &[(WALL, "units", 1), (WALL, "units", 2)],
        );
        s.state_mut().slashed_lane = Some(3);
        s.play(SQUARE, json!({ "zone": 2 }));
        assert!(covered(&s).iter().all(|zone| zone.lane < 3), "its own half");
        assert!(is_vanilla(&s, &s.unit_at(P2, 1)));
    }
}
