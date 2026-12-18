//! Vainglorious engine I's damage rules (#7772, E30; R7772000 to R7772003) on `vg-dmg-` fixtures, each called the
//! way its card (VG #132, #162, #185, #189, #194, #208) will call it.

use jackioh_engine::damage::{
    DamageArgs, DamageFlags, DamageTarget, TrampleOnto, deal_damage, unit_damage_cap,
};
use jackioh_engine::damage_rules::{half_held, no_enemy_unit_across, standing_named};
use jackioh_engine::query::combat_forecast;
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;
use std::sync::Arc;

use crate::rules::fixtures::harness::{both, live, live_mut, setup_catalog, sink_for};

const WALL: &str = "vg-dmg-wall";
const BRUTE: &str = "vg-dmg-brute";
const HOLD: &str = "vg-dmg-hold";
const WARD: &str = "vg-dmg-ward";
const JOULE: &str = "vg-dmg-joule";
const TURRET: &str = "vg-dmg-turret";
const CLAW: &str = "vg-dmg-claw";

const WALL_HEALTH: i32 = 20;
const BRUTE_ATTACK: i32 = 8;
const HOLD_CREDITS: i32 = 1;
const NEAR_ARMOR: i32 = 5;
const TURRET_ARMOR: i32 = 5;
const WARDS_FOR_HERO: i32 = 3;
const CLAW_ATTACK: i32 = 4;

fn def(index: u32, id: &str, type_: &str, stats: (i32, i32), keywords: Value) -> CardDef {
    let face = if type_ == "Unit" {
        json!({ "attack": stats.0, "health": stats.1, "keywords": keywords, "text": id })
    } else {
        json!({ "keywords": keywords, "text": id })
    };
    json_as(json!({
        "id": id,
        "index": index.to_string(),
        "name": format!("{id} (damage rules fixture)"),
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
    for card in [
        def(7772001, WALL, "Unit", (0, WALL_HEALTH), json!([])),
        def(7772002, BRUTE, "Unit", (BRUTE_ATTACK, WALL_HEALTH), json!([])),
        def(7772003, HOLD, "Field Spell", (0, 0), json!([])),
        def(7772004, WARD, "Unit", (0, 3), json!([{ "kind": "Flexible" }])),
        def(7772005, JOULE, "Unit", (1, WALL_HEALTH), json!([])),
        def(7772006, TURRET, "Unit", (0, WALL_HEALTH), json!([])),
        def(7772007, CLAW, "Unit", (CLAW_ATTACK, WALL_HEALTH), json!([])),
    ] {
        catalog.insert(card.id.clone(), card);
    }
    register_catalog(catalog);
    let mut scripts: IndexMap<String, CardScripts> = registered_scripts().clone();
    scripts.insert(HOLD.into(), flagged(json!({ "holdsAtHalf": HOLD_CREDITS })));
    // VG #185's two auras: the lane ward, and a hero guard while 3 or more of its name stand.
    scripts.insert(
        WARD.into(),
        both(Script {
            static_flags: Some(json_as(json!({ "laneWard": true }))),
            hero_guard: Some(Arc::new(|args: HookArgs<'_>| {
                if standing_named(args.state, args.self_.controller, WARD) >= WARDS_FOR_HERO {
                    vec![HeroGuard {
                        cap: Some(0),
                        ..HeroGuard::default()
                    }]
                } else {
                    Vec::new()
                }
            })),
            ..Script::default()
        }),
    );
    scripts.insert(JOULE.into(), flagged(json!({ "nearAttackArmor": NEAR_ARMOR })));
    // VG #132: Armor while no enemy Unit stands across.
    scripts.insert(
        TURRET.into(),
        both(Script {
            conditional_keywords: Some(Arc::new(|args: HookArgs<'_>| {
                if no_enemy_unit_across(args.state, args.self_) {
                    vec![Keyword::Armor { n: TURRET_ARMOR }]
                } else {
                    Vec::new()
                }
            })),
            ..Script::default()
        }),
    );
    scripts.insert(CLAW.into(), flagged(json!({ "damageAlsoBurns": true })));
    register_scripts(scripts);
}

/// p1's main phase, every listed card in Attack Position; an entry may name its `lane`.
fn board(seed: &str, p1_field: Value, p1_backrow: Value, p2_field: Value) -> Scenario {
    register();
    let atk = |list: Value| -> Value {
        Value::Array(
            list.as_array()
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .map(|entry| match entry {
                    Value::String(def) => json!({ "def": def, "position": "ATK" }),
                    Value::Object(mut fields) => {
                        fields.insert("position".into(), json!("ATK"));
                        Value::Object(fields)
                    }
                    other => other,
                })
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

fn hit_with(
    state: &mut GameState,
    source: Option<&str>,
    target: DamageTarget,
    amount: i32,
    flags: Option<DamageFlags>,
) -> i32 {
    let source = source.map(|id| live(state, id));
    let mut sink = sink_for(state);
    deal_damage(
        &mut sink,
        DamageArgs {
            source,
            target,
            amount,
            flags,
        },
    )
}

fn hit(state: &mut GameState, target: DamageTarget, amount: i32) -> i32 {
    hit_with(state, None, target, amount, None)
}

fn unit(state: &GameState, id: &str) -> DamageTarget {
    DamageTarget::Unit {
        instance: live(state, id),
    }
}

fn health(state: &GameState, id: &str) -> i32 {
    layers::unit_view(state, &live(state, id)).health
}

fn credits(state: &GameState, player: PlayerId) -> i32 {
    state.players[player].market_credits.unwrap_or(0)
}

mod r7772000_a_hit_below_half_health_is_held_at_half_once_a_unit {
    use super::*;

    #[test]
    fn r7772000_the_first_such_hit_is_cut_to_half_and_gains_the_credits_the_next_is_not() {
        let mut s = board("r7772000-a", json!([WALL]), json!([HOLD]), json!([WALL]));
        let mine = s.unit_at(P1, 1).id;
        let theirs = s.unit_at(P2, 1).id;
        let state = s.state_mut();
        let half = WALL_HEALTH / 2;
        assert_eq!(
            unit_damage_cap(state, &live(state, &mine)),
            Some(WALL_HEALTH - half)
        );
        assert_eq!(hit(state, unit(state, &mine), 15), WALL_HEALTH - half);
        assert_eq!(health(state, &mine), half);
        assert!(half_held(&live(state, &mine)));
        assert_eq!(credits(state, P1), HOLD_CREDITS);
        // Once a Unit: the next hit lands whole and gains nothing.
        assert_eq!(hit(state, unit(state, &mine), 5), 5);
        assert_eq!(credits(state, P1), HOLD_CREDITS);
        // The enemy's Units are not held.
        assert_eq!(hit(state, unit(state, &theirs), 15), 15);
    }

    #[test]
    fn r7772000_a_hit_that_stays_above_half_spends_nothing_and_one_at_half_is_stopped() {
        let mut s = board("r7772000-b", json!([WALL]), json!([HOLD]), json!([]));
        let mine = s.unit_at(P1, 1).id;
        let state = s.state_mut();
        assert_eq!(hit(state, unit(state, &mine), 10), 10);
        assert!(!half_held(&live(state, &mine)));
        assert_eq!(credits(state, P1), 0);
        // At exactly half, any hit would take it below: the whole hit is cut.
        assert_eq!(hit(state, unit(state, &mine), 3), 0);
        assert_eq!(health(state, &mine), WALL_HEALTH / 2);
        assert!(half_held(&live(state, &mine)));
        assert_eq!(credits(state, P1), HOLD_CREDITS);
    }

    #[test]
    fn r7772000_a_unit_already_below_half_is_not_held() {
        let mut s = board("r7772000-c", json!([WALL]), json!([HOLD]), json!([]));
        let mine = s.unit_at(P1, 1).id;
        let state = s.state_mut();
        live_mut(state, &mine).damage = 12;
        assert_eq!(unit_damage_cap(state, &live(state, &mine)), None);
        assert_eq!(hit(state, unit(state, &mine), 3), 3);
        assert_eq!(credits(state, P1), 0);
    }
}

mod r7772001_a_lane_ward_makes_its_sides_other_units_immune {
    use super::*;

    #[test]
    fn r7772001_while_a_friendly_unit_shares_its_lane_the_others_take_no_damage_and_it_does() {
        let mut s = board(
            "r7772001-a",
            json!([WALL, { "def": WALL, "lane": 2 }]),
            json!([{ "def": WARD, "lane": 2, "row": "backrow", "position": "ATK" }]),
            json!([WALL]),
        );
        let left = s.unit_at(P1, 1).id;
        let front = s.unit_at(P1, 2).id;
        let ward = s.backrow(P1, 2).expect("the ward stands in the backrow").id;
        let theirs = s.unit_at(P2, 1).id;
        let state = s.state_mut();
        assert_eq!(hit(state, unit(state, &left), 5), 0);
        assert_eq!(hit(state, unit(state, &front), 5), 0);
        assert_eq!(hit(state, unit(state, &theirs), 5), 5);
        // The ward itself is not warded.
        assert_eq!(hit(state, unit(state, &ward), 1), 1);
    }

    #[test]
    fn r7772001_with_its_lane_empty_of_friends_the_ward_holds_nothing() {
        let mut s = board(
            "r7772001-b",
            json!([WALL]),
            json!([{ "def": WARD, "lane": 2, "row": "backrow", "position": "ATK" }]),
            json!([]),
        );
        let left = s.unit_at(P1, 1).id;
        let state = s.state_mut();
        assert_eq!(hit(state, unit(state, &left), 5), 5);
    }

    #[test]
    fn r7772001_the_hero_is_immune_while_three_of_the_name_stand() {
        let mut two = board("r7772001-c", json!([WARD, WARD]), json!([]), json!([]));
        let state = two.state_mut();
        assert_eq!(standing_named(state, P1, WARD), 2);
        assert_eq!(hit(state, DamageTarget::Hero { player: P1 }, 4), 4);
        let mut three = board("r7772001-d", json!([WARD, WARD, WARD]), json!([]), json!([]));
        let state = three.state_mut();
        assert_eq!(standing_named(state, P1, WARD), WARDS_FOR_HERO);
        assert_eq!(hit(state, DamageTarget::Hero { player: P1 }, 4), 0);
        assert_eq!(hit(state, DamageTarget::Hero { player: P2 }, 4), 4);
    }
}

mod r7772002_armor_against_an_attack_from_its_lane_or_a_lane_beside_it {
    use super::*;

    fn attacking() -> Option<DamageFlags> {
        Some(DamageFlags {
            attacking: Some(true),
            combat: Some(true),
            ..DamageFlags::default()
        })
    }

    #[test]
    fn r7772002_an_attack_from_a_near_lane_meets_the_armor_and_a_far_one_does_not() {
        let mut s = board(
            "r7772002-a",
            json!([{ "def": BRUTE, "lane": 1 }, { "def": BRUTE, "lane": 4 }]),
            json!([]),
            json!([{ "def": JOULE, "lane": 2 }]),
        );
        let near = s.unit_at(P1, 1).id;
        let far = s.unit_at(P1, 4).id;
        let joule = s.unit_at(P2, 2).id;
        let state = s.state_mut();
        assert_eq!(
            hit_with(state, Some(&near), unit(state, &joule), BRUTE_ATTACK, attacking()),
            BRUTE_ATTACK - NEAR_ARMOR
        );
        assert_eq!(
            hit_with(state, Some(&far), unit(state, &joule), BRUTE_ATTACK, attacking()),
            BRUTE_ATTACK
        );
        // A hit that is no attack (a strike back, a card's text) meets none.
        assert_eq!(
            hit_with(state, Some(&near), unit(state, &joule), BRUTE_ATTACK, None),
            BRUTE_ATTACK
        );
    }

    #[test]
    fn r7772002_a_declared_attack_and_its_forecast_agree_and_the_strike_back_is_whole() {
        let mut s = board(
            "r7772002-b",
            json!([{ "def": BRUTE, "lane": 2 }]),
            json!([]),
            json!([{ "def": JOULE, "lane": 2 }]),
        );
        let brute = s.unit_at(P1, 2).id;
        let joule = s.unit_at(P2, 2).id;
        let forecast = combat_forecast(s.state(), P1);
        let shown = forecast
            .attacks
            .iter()
            .find(|attack| attack.attacker_id == brute && attack.target_id == joule)
            .map(|attack| attack.dealt);
        assert_eq!(shown, Some(BRUTE_ATTACK - NEAR_ARMOR));
        s.attack(brute.as_str(), joule.as_str());
        assert_eq!(
            health(s.state(), &joule),
            WALL_HEALTH - (BRUTE_ATTACK - NEAR_ARMOR)
        );
        // Joule striking at the Brute's lane is no attack on Joule: the Brute's strike back lands whole.
        s.end_turn();
        s.attack(joule.as_str(), brute.as_str());
        assert_eq!(
            health(s.state(), &joule),
            WALL_HEALTH - (BRUTE_ATTACK - NEAR_ARMOR) - BRUTE_ATTACK
        );
    }
}

mod r7772003_a_spells_excess_rolls_onto_the_unit_to_the_right {
    use super::*;

    fn rolling() -> Option<DamageFlags> {
        Some(DamageFlags {
            trample_onto: Some(TrampleOnto::Right),
            ..DamageFlags::default()
        })
    }

    fn worn(state: &mut GameState, id: &str, left: i32) {
        let damage = WALL_HEALTH - left;
        hit(state, unit(state, id), damage);
    }

    #[test]
    fn r7772003_the_excess_rolls_right_unit_by_unit_and_never_onto_the_hero() {
        let mut s = board(
            "r7772003-a",
            json!([]),
            json!([]),
            json!([WALL, WALL, WALL, WALL]),
        );
        let ids: Vec<String> = (1..=4).map(|lane| s.unit_at(P2, lane).id).collect();
        let state = s.state_mut();
        worn(state, &ids[0], 3);
        worn(state, &ids[1], 2);
        let hero = state.players[P2].hero.health;
        assert_eq!(hit_with(state, None, unit(state, &ids[0]), 8, rolling()), 3);
        assert_eq!(health(state, &ids[1]), 0);
        assert_eq!(health(state, &ids[2]), WALL_HEALTH - 3);
        assert_eq!(health(state, &ids[3]), WALL_HEALTH);
        assert_eq!(state.players[P2].hero.health, hero);
    }

    #[test]
    fn r7772003_an_empty_zone_on_the_right_stops_it_and_the_rest_is_lost() {
        let mut s = board(
            "r7772003-b",
            json!([]),
            json!([]),
            json!([{ "def": WALL, "lane": 1 }, { "def": WALL, "lane": 3 }]),
        );
        let first = s.unit_at(P2, 1).id;
        let beyond = s.unit_at(P2, 3).id;
        let state = s.state_mut();
        worn(state, &first, 3);
        let hero = state.players[P2].hero.health;
        assert_eq!(hit_with(state, None, unit(state, &first), 8, rolling()), 3);
        assert_eq!(health(state, &beyond), WALL_HEALTH);
        assert_eq!(state.players[P2].hero.health, hero);
    }
}

/// VG #132 Turret: Armor while no enemy Unit stands across (`no_enemy_unit_across` in `conditional_keywords`).
#[test]
fn vg132_armor_holds_while_the_zone_across_is_empty() {
    let mut s = board(
        "vg132-a",
        json!([TURRET]),
        json!([]),
        json!([{ "def": WALL, "lane": 2 }]),
    );
    let turret = s.unit_at(P1, 1).id;
    let state = s.state_mut();
    assert_eq!(hit(state, unit(state, &turret), 8), 8 - TURRET_ARMOR);
    let mut s = board("vg132-b", json!([TURRET]), json!([]), json!([WALL]));
    let turret = s.unit_at(P1, 1).id;
    let state = s.state_mut();
    assert_eq!(hit(state, unit(state, &turret), 8), 8);
}

/// VG #189 Blackclaw's "Damage dealt also burns" is R4783001's rider: its strike and its strike back each add
/// what they dealt in Burn to a target they leave standing.
#[test]
fn r4783001_a_units_strike_and_strike_back_burn_by_what_they_dealt() {
    let mut s = board("r4783001-vg189", json!([CLAW]), json!([]), json!([WALL]));
    let claw = s.unit_at(P1, 1).id;
    let wall = s.unit_at(P2, 1).id;
    s.attack(claw.as_str(), wall.as_str());
    assert_eq!(afflictions::burn_on(&live(s.state(), &wall)), CLAW_ATTACK);
    let mut s = board("r4783001-vg189-b", json!([BRUTE]), json!([]), json!([CLAW]));
    let brute = s.unit_at(P1, 1).id;
    let claw = s.unit_at(P2, 1).id;
    s.attack(brute.as_str(), claw.as_str());
    assert_eq!(afflictions::burn_on(&live(s.state(), &brute)), CLAW_ATTACK);
}
