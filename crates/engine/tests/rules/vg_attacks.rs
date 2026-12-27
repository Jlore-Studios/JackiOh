//! Alt-Attack, the attack ramp and Kestrel's path (R5865208 to R5865210) on `vg-attacks-` fixtures.

use jackioh_engine::effects;
use jackioh_engine::items::{enemies_in_path, ramp_attacks};
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::harness::{both, live, run_effect, setup_catalog};

/// A 3/10 whose Alt-Attack deals its Attack to the enemy hero.
const GRUMP: &str = "vg-attacks-grump";
/// `GRUMP` with two attacks a turn.
const TWICE: &str = "vg-attacks-twice";
/// `GRUMP` with Windfury, and with Deft.
const WINDFURY: &str = "vg-attacks-windfury";
const DEFT: &str = "vg-attacks-deft";
/// A 7/7 and a 14/14, for the ramp.
const FLAIL: &str = "vg-attacks-flail";
const BIG_FLAIL: &str = "vg-attacks-big-flail";
const WALL: &str = "vg-attacks-wall";

const ATTACK: i32 = 3;
const RAMP_ATTACKS: i32 = 3;
const RAMP_PERCENT: i32 = 15;
/// Enough for three ramped attacks of 14 (14, 16, 18).
const ENEMY_HEALTH: i32 = 100;

fn unit(index: u32, id: &str, attack: i32, health: i32) -> CardDef {
    let face = json!({ "attack": attack, "health": health, "keywords": [], "text": id });
    json_as(json!({
        "id": id,
        "index": index.to_string(),
        "name": format!("{id} (attacks fixture)"),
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

/// `card` printed with `keyword` on both faces.
fn keyworded(mut card: CardDef, keyword: &str) -> CardDef {
    let keywords: Vec<Keyword> = vec![json_as(json!({ "kind": keyword }))];
    card.base.keywords = keywords.clone();
    card.radiant.keywords = keywords;
    card
}

fn grump(flags: Option<StaticFlags>) -> CardScripts {
    let run = hook(|ctx| {
        let Some(me) = ctx.live_self() else {
            return vec![];
        };
        let attack = jackioh_engine::layers::unit_view(ctx.state, me).attack;
        vec![effects::damage(json_as(
            json!({ "to": { "of": "enemyHero" }, "amount": attack }),
        ))]
    });
    both(Script {
        static_flags: flags,
        activations: vec![ActivationDecl {
            id: "stack".into(),
            label: "Alt-Attack".into(),
            uses: ActivationUses::Count(1),
            cost: Some(json_as(json!({ "attack": true }))),
            targets: vec![],
            modes: vec![],
            can_activate: None,
            has: None,
            run,
        }],
        ..Script::default()
    })
}

fn register() {
    setup_catalog();
    let mut catalog: CardDefs = registered_catalog().clone();
    for card in [
        unit(5865260, GRUMP, ATTACK, 10),
        unit(5865261, TWICE, ATTACK, 10),
        unit(5865262, FLAIL, 7, 7),
        unit(5865263, BIG_FLAIL, 14, 14),
        unit(5865264, WALL, 0, 20),
        keyworded(unit(5865265, WINDFURY, ATTACK, 10), "Windfury"),
        keyworded(unit(5865266, DEFT, ATTACK, 10), "Deft"),
    ] {
        catalog.insert(card.id.clone(), card);
    }
    register_catalog(catalog);
    let mut scripts: IndexMap<String, CardScripts> = registered_scripts().clone();
    scripts.insert(GRUMP.into(), grump(None));
    scripts.insert(WINDFURY.into(), grump(None));
    scripts.insert(DEFT.into(), grump(None));
    scripts.insert(TWICE.into(), grump(Some(json_as(json!({ "attacksPerTurn": 2 })))));
    register_scripts(scripts);
}

fn board(seed: &str, p1_field: Value, p2_field: Value) -> Scenario {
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
        "p1": { "field": atk(p1_field), "hand": [], "library": [WALL, WALL, WALL, WALL] },
        "p2": { "field": atk(p2_field), "hand": [], "library": [WALL, WALL, WALL, WALL] },
    }));
    for player in [P1, P2] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

fn enemy_health(s: &Scenario) -> i32 {
    s.state().players[P2].hero.health
}

/// The `usesLeft` p1's own view shows on the Alt-Attack of its Unit in lane 1.
fn shown(s: &Scenario) -> Value {
    let view = serde_json::to_value(s.view(P1)).expect("PlayerView serializes");
    view["you"]["units"][0]["activations"][0]["usesLeft"].clone()
}

mod r5865208_alt_attack_spends_an_attack {
    use super::*;

    #[test]
    fn r5865208_it_runs_and_leaves_no_attack_and_no_second_use() {
        let mut s = board("r5865208", json!([GRUMP]), json!([]));
        let grump = s.unit_at(P1, 1).id;
        let before = enemy_health(&s);
        assert!(!s.activations_of(grump.as_str()).is_empty());
        s.activate(grump.as_str(), json!({}));
        assert_eq!(enemy_health(&s), before - ATTACK);
        assert!(s.attacks_of(grump.as_str()).is_empty());
        assert!(s.activations_of(grump.as_str()).is_empty());
    }

    #[test]
    fn r5865208_after_an_attack_it_is_refused() {
        let mut s = board("r5865208-attacked", json!([GRUMP]), json!([]));
        let grump = s.unit_at(P1, 1).id;
        s.attack(grump.as_str(), "hero");
        assert!(s.activations_of(grump.as_str()).is_empty());
    }

    #[test]
    fn r5865208_two_attacks_a_turn_give_two_uses() {
        let mut s = board("r5865208-twice", json!([TWICE]), json!([]));
        let twice = s.unit_at(P1, 1).id;
        let before = enemy_health(&s);
        s.activate(twice.as_str(), json!({}));
        s.activate(twice.as_str(), json!({}));
        assert_eq!(enemy_health(&s), before - 2 * ATTACK);
        assert!(s.activations_of(twice.as_str()).is_empty());
    }

    #[test]
    fn r5865208_the_view_shows_one_use_then_none_after_the_activate() {
        let mut s = board("r5865208-view", json!([GRUMP]), json!([]));
        let grump = s.unit_at(P1, 1).id;
        assert_eq!(shown(&s), json!(1));
        s.activate(grump.as_str(), json!({}));
        assert_eq!(shown(&s), json!(0));
    }

    /// Issue #9658: played without Rush, it reads 1 and waits out summoning sickness as an attack does, then
    /// is good once.
    #[test]
    fn r5865208_the_turn_its_unit_is_played_it_shows_one_and_waits_on_summoning_sickness() {
        register();
        let library = json!([WALL, WALL, WALL, WALL]);
        let mut s = scenario(json!({
            "seed": "r5865208-played",
            "p1": { "hand": [GRUMP], "library": library },
            "p2": { "library": library },
        }));
        s.state_mut().players.p1.auto_end_turn = Some(false);
        s.state_mut().players.p2.auto_end_turn = Some(false);
        s.play(GRUMP, json!({ "zone": 1 }));
        let grump = s.unit_at(P1, 1).id;
        let button = |s: &Scenario| {
            s.view(P1).you.units[0]
                .as_ref()
                .expect("it stands")
                .activations
                .clone()
        };
        let played = button(&s).expect("its Alt-Attack is listed");
        assert_eq!((played[0].uses_left, played[0].usable), (Some(1), false));
        assert!(
            played[0]
                .reason
                .as_deref()
                .is_some_and(|why| why.contains("sick")),
            "{played:?}"
        );
        assert!(s.activations_of(grump.as_str()).is_empty());
        s.end_turn();
        s.end_turn();
        let ready = button(&s).expect("its Alt-Attack is listed");
        assert_eq!((ready[0].uses_left, ready[0].usable), (Some(1), true));
        s.activate(grump.as_str(), json!({}));
        let spent = button(&s).expect("its Alt-Attack is listed");
        assert_eq!((spent[0].uses_left, spent[0].usable), (Some(0), false));
    }

    #[test]
    fn r5865208_the_view_shows_none_after_a_normal_attack() {
        let mut s = board("r5865208-view-attacked", json!([GRUMP]), json!([]));
        let grump = s.unit_at(P1, 1).id;
        s.attack(grump.as_str(), "hero");
        assert_eq!(shown(&s), json!(0));
    }

    #[test]
    fn r5865208_the_view_counts_attacks_and_activates_together() {
        for def in [TWICE, WINDFURY] {
            for activate_first in [false, true] {
                let seed = format!("r5865208-view-{def}-{activate_first}");
                let mut s = board(&seed, json!([def]), json!([]));
                let unit = s.unit_at(P1, 1).id;
                assert_eq!(shown(&s), json!(2), "{seed}");
                for (step, left) in [(0, 1), (1, 0)] {
                    if (step == 0) == activate_first {
                        s.activate(unit.as_str(), json!({}));
                    } else {
                        s.attack(unit.as_str(), "hero");
                    }
                    assert_eq!(shown(&s), json!(left), "{seed}");
                    assert_eq!(s.activations_of(unit.as_str()).is_empty(), left == 0, "{seed}");
                }
            }
        }
    }

    #[test]
    fn r5865208_the_view_shows_none_after_a_switch_without_deft() {
        for (def, left) in [(GRUMP, 0), (DEFT, 1)] {
            let mut s = board(&format!("r5865208-view-switch-{def}"), json!([def]), json!([]));
            let unit = s.unit_at(P1, 1).id;
            s.card_mut(unit.as_str()).position = Some(Position::Def);
            s.switch_position(unit.as_str());
            assert_eq!(s.stats(unit.as_str()).position, Position::Atk, "{def}");
            assert_eq!(shown(&s), json!(left), "{def}");
            assert_eq!(s.activations_of(unit.as_str()).is_empty(), left == 0, "{def}");
        }
    }

    #[test]
    fn r5865208_the_view_shows_none_once_a_spending_run_took_its_uses() {
        let mut s = board("r5865208-view-spent", json!([GRUMP]), json!([]));
        let grump = s.unit_at(P1, 1).id;
        let run = effects::run_activation(effects::ActivationOfArgs {
            instance_id: Some(grump.clone()),
            spend_use: Some(true),
            ..effects::ActivationOfArgs::default()
        });
        run_effect(s.state_mut(), run, P1);
        assert!(!s.attacks_of(grump.as_str()).is_empty());
        assert_eq!(shown(&s), json!(0));
        assert!(s.activations_of(grump.as_str()).is_empty());
    }

    #[test]
    fn r5865208_a_summoning_sick_unit_may_not_use_it() {
        let mut s = board("r5865208-sick", json!([GRUMP]), json!([]));
        let grump = s.unit_at(P1, 1).id;
        let turn = s.state().turn;
        s.card_mut(grump.as_str()).summoned_turn = Some(turn);
        assert!(s.activations_of(grump.as_str()).is_empty());
    }
}

mod r5865209_each_attack_adds_a_percent_of_the_base_attack {
    use super::*;

    fn ramped(seed: &str, def: &str) -> Vec<i32> {
        let mut s = board(seed, json!([def]), json!([]));
        let flail = s.unit_at(P1, 1).id;
        s.state_mut().players[P2].hero.health = ENEMY_HEALTH;
        let target = json_as(json!({ "of": "instance", "instanceId": flail }));
        run_effect(
            s.state_mut(),
            ramp_attacks(target, RAMP_ATTACKS, RAMP_PERCENT),
            P1,
        );
        let mut dealt = Vec::new();
        for _ in 0..RAMP_ATTACKS {
            let before = enemy_health(&s);
            s.attack(flail.as_str(), "hero");
            dealt.push(before - enemy_health(&s));
        }
        assert!(s.attacks_of(flail.as_str()).is_empty());
        dealt
    }

    #[test]
    fn r5865209_seven_attack_deals_7_8_9_rounded_to_the_nearest() {
        assert_eq!(ramped("r5865209-7", FLAIL), vec![7, 8, 9]);
    }

    #[test]
    fn r5865209_fourteen_attack_deals_14_16_18() {
        assert_eq!(ramped("r5865209-14", BIG_FLAIL), vec![14, 16, 18]);
    }

    #[test]
    fn r5865940_the_forecast_of_each_attack_counts_its_rise() {
        let mut s = board("r5865940", json!([FLAIL]), json!([]));
        let flail = s.unit_at(P1, 1).id;
        s.state_mut().players[P2].hero.health = ENEMY_HEALTH;
        let target = json_as(json!({ "of": "instance", "instanceId": flail }));
        run_effect(
            s.state_mut(),
            ramp_attacks(target, RAMP_ATTACKS, RAMP_PERCENT),
            P1,
        );
        for _ in 0..RAMP_ATTACKS {
            let forecast = jackioh_engine::query::combat_forecast(s.state(), P1);
            let dealt = forecast
                .attacks
                .iter()
                .find(|entry| entry.attacker_id == flail && entry.target_id.starts_with("hero"))
                .expect("the attack on the hero is forecast")
                .dealt;
            let before = enemy_health(&s);
            s.attack(flail.as_str(), "hero");
            assert_eq!(before - enemy_health(&s), dealt);
        }
    }

    #[test]
    fn r5865209_it_leaves_with_the_unit() {
        let mut s = board("r5865209-reset", json!([FLAIL]), json!([]));
        let flail = s.unit_at(P1, 1).id;
        let target = json_as(json!({ "of": "instance", "instanceId": flail }));
        run_effect(
            s.state_mut(),
            ramp_attacks(target, RAMP_ATTACKS, RAMP_PERCENT),
            P1,
        );
        assert!(live(s.state(), &flail).attack_ramp.is_some());
        let mut card = live(s.state(), &flail);
        jackioh_engine::zones::reset_instance(&mut card);
        assert_eq!(card.attack_ramp, None);
    }
}

mod r5865210_the_path_is_the_lanes_enemy_units_then_the_hero {
    use super::*;

    #[test]
    fn r5865210_the_enemy_across_then_the_hero_and_not_the_next_lane() {
        let s = board("r5865210", json!([WALL, GRUMP]), json!([WALL, WALL]));
        let kestrel = s.unit_at(P1, 2);
        let across = s.unit_at(P2, 2).id;
        let path: Vec<String> = enemies_in_path(s.state(), &kestrel)
            .iter()
            .map(jackioh_engine::reduce::attack_target_id)
            .collect();
        assert_eq!(path, vec![across, "hero-p2".to_string()]);
    }

    #[test]
    fn r5865210_an_empty_lane_leaves_the_hero() {
        let s = board("r5865210-empty", json!([WALL, WALL, GRUMP]), json!([WALL, WALL]));
        let kestrel = s.unit_at(P1, 3);
        let path = enemies_in_path(s.state(), &kestrel);
        assert_eq!(
            path,
            vec![jackioh_engine::damage::DamageTarget::Hero { player: P2 }]
        );
    }
}
