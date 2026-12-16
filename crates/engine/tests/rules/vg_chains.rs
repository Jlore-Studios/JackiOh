//! Churnwalker's chains, delayed and chaining attack damage, the first-attack rider, crits that Freeze and
//! damage raised by Spell Damage (R5865211 to R5865214, R5865217 to R5865219) on `vg-chains-` fixtures.

use jackioh_engine::damage::{DamageArgs, DamageTarget, deal_damage};
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::harness::{both, live, setup_catalog, sink_for};

const WALL: &str = "vg-chains-wall";
const ARMORED: &str = "vg-chains-armored";
const ECHO: &str = "vg-chains-echo";
const ECHO_TWICE: &str = "vg-chains-echo-twice";
const EVEN: &str = "vg-chains-even";
const ARMOR_FIRST: &str = "vg-chains-armor-first";
const BARON: &str = "vg-chains-baron";
const VOX: &str = "vg-chains-vox";
const RIDER: &str = "vg-chains-rider";
const STRIKER: &str = "vg-chains-striker";
const FREEZER: &str = "vg-chains-freezer";
const CRYSTAL: &str = "vg-chains-crystal";
const AMPLIFIER: &str = "vg-chains-amplifier";
const CHARGED: &str = "vg-chains-charged";
const CHARGED_CLEAVER: &str = "vg-chains-charged-cleaver";

const WALL_HEALTH: i32 = 20;
const ARMOR: i32 = 2;
const ATTACK: i32 = 3;
const RIDER_DAMAGE: i32 = 1;

fn card(index: u32, id: &str, type_: &str, stats: (i32, i32), keywords: Value) -> CardDef {
    let face = if type_ == "Unit" {
        json!({ "attack": stats.0, "health": stats.1, "keywords": keywords, "text": id })
    } else {
        json!({ "keywords": keywords, "text": id })
    };
    json_as(json!({
        "id": id,
        "index": index.to_string(),
        "name": format!("{id} (chains fixture)"),
        "set": "Core",
        "type": type_,
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": 0,
        "base": face.clone(),
        "radiant": face,
    }))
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
    let field = |index, id| card(index, id, "Field Spell", (0, 0), json!([]));
    let attacker = (ATTACK, WALL_HEALTH);
    for def in [
        card(5865270, WALL, "Unit", (0, WALL_HEALTH), json!([])),
        card(
            5865271,
            ARMORED,
            "Unit",
            (0, WALL_HEALTH),
            json!([{ "kind": "Armor", "n": ARMOR }]),
        ),
        field(5865272, ECHO),
        field(5865273, ECHO_TWICE),
        field(5865274, EVEN),
        field(5865275, ARMOR_FIRST),
        card(5865276, BARON, "Unit", attacker, json!([])),
        card(5865277, VOX, "Unit", attacker, json!([])),
        field(5865278, RIDER),
        card(5865279, STRIKER, "Unit", attacker, json!([])),
        card(
            5865280,
            FREEZER,
            "Unit",
            attacker,
            json!([{ "kind": "Crit", "n": 100 }]),
        ),
        field(5865281, CRYSTAL),
        card(
            5865282,
            AMPLIFIER,
            "Unit",
            (0, WALL_HEALTH),
            json!([{ "kind": "Spell Damage", "n": 1 }]),
        ),
        card(5865283, CHARGED, "Unit", attacker, json!([])),
        card(
            7619006,
            CHARGED_CLEAVER,
            "Unit",
            attacker,
            json!([{ "kind": "Cleave" }]),
        ),
    ] {
        catalog.insert(def.id.clone(), def);
    }
    register_catalog(catalog);
    let mut scripts: IndexMap<String, CardScripts> = registered_scripts().clone();
    scripts.insert(ECHO.into(), flagged(json!({ "chainsEnemies": 1 })));
    scripts.insert(ECHO_TWICE.into(), flagged(json!({ "chainsEnemies": 2 })));
    scripts.insert(EVEN.into(), flagged(json!({ "chainsAllies": "even" })));
    scripts.insert(
        ARMOR_FIRST.into(),
        flagged(json!({ "chainsAllies": "armorFirst" })),
    );
    scripts.insert(BARON.into(), flagged(json!({ "delaysAttackDamage": true })));
    scripts.insert(VOX.into(), flagged(json!({ "chainsAttackDamage": true })));
    scripts.insert(
        RIDER.into(),
        flagged(json!({ "firstAttackRider": {
            "damage": RIDER_DAMAGE, "crit": true, "keywords": [{ "kind": "Trample" }]
        } })),
    );
    scripts.insert(FREEZER.into(), flagged(json!({ "critsFreeze": true })));
    scripts.insert(CRYSTAL.into(), flagged(json!({ "affectedBySpellDamage": true })));
    scripts.insert(CHARGED.into(), flagged(json!({ "affectedBySpellDamage": true })));
    scripts.insert(
        CHARGED_CLEAVER.into(),
        flagged(json!({ "affectedBySpellDamage": true })),
    );
    register_scripts(scripts);
}

fn atk(list: Value) -> Value {
    Value::Array(
        list.as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .map(|def| match def {
                Value::String(def) => json!({ "def": def, "position": "ATK" }),
                other => other,
            })
            .collect(),
    )
}

fn board(seed: &str, p1_field: Value, p1_backrow: Value, p2_field: Value) -> Scenario {
    register();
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

fn damages(s: &Scenario, player: PlayerId, lanes: &[i32]) -> Vec<i32> {
    lanes.iter().map(|lane| s.unit_at(player, *lane).damage).collect()
}

fn on_unit(s: &Scenario, player: PlayerId, lane: i32) -> DamageTarget {
    DamageTarget::Unit {
        instance: s.unit_at(player, lane),
    }
}

mod r5865211_chained_enemies_each_take_what_one_takes {
    use super::*;

    #[test]
    fn r5865211_each_other_enemy_takes_it_once_and_twice_on_the_radiant_echo() {
        let mut s = board("r5865211", json!([]), json!([ECHO]), json!([WALL, WALL, WALL]));
        let target = on_unit(&s, P2, 1);
        hit(s.state_mut(), None, target, ATTACK);
        assert_eq!(damages(&s, P2, &[1, 2, 3]), vec![ATTACK, ATTACK, ATTACK]);

        let mut s = board(
            "r5865211-twice",
            json!([]),
            json!([ECHO_TWICE]),
            json!([WALL, WALL, WALL]),
        );
        let target = on_unit(&s, P2, 2);
        hit(s.state_mut(), None, target, ATTACK);
        assert_eq!(damages(&s, P2, &[1, 2, 3]), vec![2 * ATTACK, ATTACK, 2 * ATTACK]);
    }

    #[test]
    fn r5865211_its_controllers_own_units_are_not_chained_by_it() {
        let mut s = board("r5865211-own", json!([WALL, WALL]), json!([ECHO]), json!([]));
        let target = on_unit(&s, P1, 1);
        hit(s.state_mut(), None, target, ATTACK);
        assert_eq!(damages(&s, P1, &[1, 2]), vec![ATTACK, 0]);
    }
}

mod r5865212_chained_allies_split_a_hit {
    use super::*;

    #[test]
    fn r5865212_an_even_split_is_rounded_down_and_armor_takes_its_own_share() {
        let mut s = board(
            "r5865212-even",
            json!([WALL, ARMORED, WALL]),
            json!([EVEN]),
            json!([]),
        );
        let target = on_unit(&s, P1, 1);
        hit(s.state_mut(), None, target, 10);
        assert_eq!(damages(&s, P1, &[1, 2, 3]), vec![3, 3 - ARMOR, 3]);
    }

    #[test]
    fn r5865212_armor_first_feeds_the_armored_its_armor_then_splits_the_rest() {
        let mut s = board(
            "r5865212-armor",
            json!([WALL, ARMORED, WALL]),
            json!([ARMOR_FIRST]),
            json!([]),
        );
        let target = on_unit(&s, P1, 1);
        hit(s.state_mut(), None, target, 10);
        // 2 to the armored ally's Armor, then 8 split three ways: 2 each.
        assert_eq!(damages(&s, P1, &[1, 2, 3]), vec![2, 2, 2]);
    }
}

mod r5865213_an_attacks_damage_is_dealt_a_turn_later {
    use super::*;

    #[test]
    fn r5865213_set_aside_through_the_opponents_turn_and_dealt_at_its_controllers_next() {
        let mut s = board("r5865213", json!([BARON]), json!([]), json!([WALL]));
        let baron = s.unit_at(P1, 1).id;
        let wall = s.unit_at(P2, 1).id;
        let hero = s.state().players[P2].hero.health;
        s.attack(baron.as_str(), "hero");
        assert_eq!(s.state().players[P2].hero.health, hero);
        assert_eq!(s.state().delayed_hits.as_ref().map(Vec::len), Some(1));
        s.end_turn();
        assert_eq!(s.state().players[P2].hero.health, hero);
        s.end_turn();
        assert_eq!(s.state().players[P2].hero.health, hero - ATTACK);
        assert_eq!(s.state().delayed_hits, None);
        s.attack(baron.as_str(), wall.as_str());
        assert_eq!(live(s.state(), &wall).damage, 0);
        s.end_turn().end_turn();
        assert_eq!(live(s.state(), &wall).damage, ATTACK);
    }
}

mod r5865214_an_attacks_damage_chains_to_adjacent_units {
    use super::*;

    #[test]
    fn r5865214_the_whole_adjacent_group_is_hit_once_and_a_unit_apart_is_not() {
        let far = json!({ "def": WALL, "position": "ATK", "lane": 5 });
        let mut s = board(
            "r5865214",
            json!([VOX]),
            json!([]),
            json!([WALL, WALL, WALL, far]),
        );
        let vox = s.unit_at(P1, 1).id;
        let middle = s.unit_at(P2, 2).id;
        s.attack(vox.as_str(), middle.as_str());
        assert_eq!(damages(&s, P2, &[1, 2, 3, 5]), vec![ATTACK, ATTACK, ATTACK, 0]);
    }
}

mod r5865857_a_strike_back_chains_too {
    use super::*;

    #[test]
    fn r5865857_voxs_strike_back_jumps_through_the_attackers_adjacent_group() {
        let vox = json!({ "def": VOX, "position": "ATK", "lane": 2 });
        let mut s = board("r5865857", json!([WALL, STRIKER, WALL]), json!([]), json!([vox]));
        let striker = s.unit_at(P1, 2).id;
        let vox = s.unit_at(P2, 2).id;
        s.attack(striker.as_str(), vox.as_str());
        assert_eq!(damages(&s, P1, &[1, 2, 3]), vec![ATTACK, ATTACK, ATTACK]);
    }
}

mod r5865217_the_first_attack_each_turn_takes_the_rider {
    use super::*;

    #[test]
    fn r5865217_the_first_crits_with_its_bonus_and_keywords_and_the_second_does_not() {
        let mut s = board("r5865217", json!([STRIKER, STRIKER]), json!([RIDER]), json!([]));
        let first = s.unit_at(P1, 1).id;
        let second = s.unit_at(P1, 2).id;
        let hero = s.state().players[P2].hero.health;
        s.attack(first.as_str(), "hero");
        let after_first = s.state().players[P2].hero.health;
        assert_eq!(hero - after_first, (ATTACK + RIDER_DAMAGE) * 2);
        let view = jackioh_engine::layers::unit_view(s.state(), &live(s.state(), &first));
        assert!(has_keyword(&view.keywords, KeywordKind::Trample));
        s.attack(second.as_str(), "hero");
        assert_eq!(after_first - s.state().players[P2].hero.health, ATTACK);
    }
}

mod r5865937_an_immutable_attacker_takes_the_riders_strike_but_not_its_keywords {
    use super::*;

    #[test]
    fn r5865937_its_keywords_skip_an_immutable_attacker_and_its_damage_and_crit_still_ride() {
        let mut s = board("r5865937", json!([STRIKER]), json!([RIDER]), json!([]));
        let first = s.unit_at(P1, 1).id;
        find_instance_mut(s.state_mut(), &first)
            .expect("the striker")
            .granted_keywords
            .push(Keyword::Immutable);
        let hero = s.state().players[P2].hero.health;
        s.attack(first.as_str(), "hero");
        assert_eq!(
            hero - s.state().players[P2].hero.health,
            (ATTACK + RIDER_DAMAGE) * 2
        );
        let striker = live(s.state(), &first);
        assert_eq!(striker.turn_buff, None);
        let view = jackioh_engine::layers::unit_view(s.state(), &striker);
        assert!(!has_keyword(&view.keywords, KeywordKind::Trample));
    }
}

mod r5865218_a_crit_that_freezes {
    use super::*;

    #[test]
    fn r5865218_the_unit_its_crit_damages_is_frozen() {
        let mut s = board("r5865218", json!([FREEZER]), json!([]), json!([WALL]));
        let freezer = s.unit_at(P1, 1).id;
        let wall = s.unit_at(P2, 1).id;
        s.attack(freezer.as_str(), wall.as_str());
        assert!(live(s.state(), &wall).frozen.is_some());
    }
}

mod r5865219_affected_by_spell_damage {
    use super::*;

    #[test]
    fn r5865219_its_hits_rise_by_its_controllers_spell_damage() {
        let mut s = board("r5865219", json!([AMPLIFIER]), json!([CRYSTAL]), json!([WALL]));
        let crystal = s.state().players[P1].backrow[0]
            .clone()
            .expect("the crystal stands")
            .id;
        let target = on_unit(&s, P2, 1);
        assert_eq!(hit(s.state_mut(), Some(&crystal), target, 2), 3);
    }
}

mod r5865945_the_forecast_raises_a_flagged_units_strike {
    use super::*;

    fn forecast_of(s: &Scenario, attacker: &str, target: &str) -> (i32, i32) {
        let forecast = jackioh_engine::query::combat_forecast(s.state(), P1);
        let entry = forecast
            .attacks
            .iter()
            .find(|entry| entry.attacker_id == attacker && entry.target_id == target)
            .expect("the attack is forecast");
        (entry.dealt, entry.taken)
    }

    #[test]
    fn r5865945_its_strike_and_its_strike_back_deal_what_the_forecast_says() {
        let mut s = board(
            "r5865945-strike",
            json!([CHARGED, AMPLIFIER]),
            json!([]),
            json!([WALL]),
        );
        let charged = s.unit_at(P1, 1).id;
        let wall = s.unit_at(P2, 1).id;
        let (dealt, _) = forecast_of(&s, &charged, &wall);
        s.attack(charged.as_str(), wall.as_str());
        assert_eq!(live(s.state(), &wall).damage, dealt);
        assert_eq!(dealt, ATTACK + 1);

        let mut s = board(
            "r5865945-back",
            json!([STRIKER]),
            json!([]),
            json!([CHARGED, AMPLIFIER]),
        );
        let striker = s.unit_at(P1, 1).id;
        let charged = s.unit_at(P2, 1).id;
        let (_, taken) = forecast_of(&s, &striker, &charged);
        s.attack(striker.as_str(), charged.as_str());
        assert_eq!(live(s.state(), &striker).damage, taken);
        assert_eq!(taken, ATTACK + 1);
    }
}

mod r7619006_the_forecast_raises_a_flagged_units_cleave {
    use super::*;

    #[test]
    fn r7619006_its_cleave_deals_what_the_forecast_says() {
        let mut s = board(
            "r7619006",
            json!([CHARGED_CLEAVER, AMPLIFIER]),
            json!([]),
            json!([WALL, WALL, WALL]),
        );
        let cleaver = s.unit_at(P1, 1).id;
        let target = s.unit_at(P2, 2).id;
        let forecast = jackioh_engine::query::combat_forecast(s.state(), P1);
        let entry = forecast
            .attacks
            .iter()
            .find(|entry| entry.attacker_id == cleaver && entry.target_id == target)
            .expect("the attack is forecast");
        let splash: Vec<(String, i32)> = entry
            .splash
            .iter()
            .map(|hit| (hit.instance_id.clone(), hit.dealt))
            .collect();
        s.attack(cleaver.as_str(), target.as_str());
        assert_eq!(splash.len(), 2);
        for (id, dealt) in splash {
            assert_eq!(dealt, ATTACK + 1);
            assert_eq!(live(s.state(), &id).damage, dealt);
        }
    }
}
