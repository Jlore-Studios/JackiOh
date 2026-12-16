//! Lanes and stacks, Vainglorious wave 1's engine F (issue #7770), on `vg-lanes-` fixtures: "Attack down this
//! lane" and "End of EITHER player's turn" (R7770000, R7770001).

use jackioh_engine::effects;
use jackioh_engine::effects::{AttackDownLaneArgs, LaneTarget, TargetSpec, lane_target};
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::harness::{both, setup_catalog};

/// A 6/28 that can't attack and attacks down its lane at the end of either player's turn (VG #149's shape).
const KRAKEN: &str = "vg-lanes-kraken";
/// `KRAKEN` whose End of turn runs at its controller's turn's end only.
const OWN_TURN: &str = "vg-lanes-own-turn";
const WALL: &str = "vg-lanes-wall";
const TAUNT: &str = "vg-lanes-taunt";
const FLIER: &str = "vg-lanes-flier";
const FIELD_SPELL: &str = "vg-lanes-field-spell";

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
    ] {
        catalog.insert(card.id.clone(), card);
    }
    register_catalog(catalog);
    let mut scripts: IndexMap<String, CardScripts> = registered_scripts().clone();
    scripts.insert(KRAKEN.into(), attacks_down_lane(true));
    scripts.insert(OWN_TURN.into(), attacks_down_lane(false));
    register_scripts(scripts);
}

/// `p1_field` and `p2_field` are `(def, lane)` pairs in Attack Position; `p2_backrow` likewise.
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
