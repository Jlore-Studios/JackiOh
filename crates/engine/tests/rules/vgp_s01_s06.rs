//! Vainglorious+'s engine rules for its slices 1 and 6 (R9663010 to R9663012), on `vgp-` fixtures, each called the
//! way its card (VG+ #1 Ozo, #22.3 Vigor, #22.4 It That Betrays) calls it.

use jackioh_engine::damage::{
    DamageArgs, DamageFlags, DamageTarget, ProjectedPools, deal_damage, project_hit,
};
use jackioh_engine::damage_rules::friendly_damage_taker;
use jackioh_engine::effects::{
    MoveToAnyZoneArgs, TargetSpec, enemy_permanent_pool, forced_attack, move_to_any_zone, steal,
};
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::harness::{both, live, live_mut, run_effect, setup_catalog, sink_for};

const WALL: &str = "vgp-wall";
const ARMORED: &str = "vgp-armored";
const SHIELDED: &str = "vgp-shielded";
const TAKER: &str = "vgp-taker";
const LEECH: &str = "vgp-leech";
const THIEF: &str = "vgp-thief";

const WALL_HEALTH: i32 = 20;
const ARMOR: i32 = 2;
const LEECH_ATTACK: i32 = 6;

fn def(index: u32, id: &str, attack: i32, keywords: Value) -> CardDef {
    let face = json!({ "attack": attack, "health": WALL_HEALTH, "keywords": keywords, "text": id });
    json_as(json!({
        "id": id,
        "index": index.to_string(),
        "name": format!("{id} (Vainglorious+ fixture)"),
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

fn register() {
    setup_catalog();
    let mut catalog: CardDefs = registered_catalog().clone();
    for card in [
        def(9663001, WALL, 1, json!([])),
        def(9663002, ARMORED, 0, json!([{ "kind": "Armor", "n": ARMOR }])),
        def(9663003, SHIELDED, 0, json!([{ "kind": "Divine Shield" }])),
        def(9663004, TAKER, 0, json!([{ "kind": "Flexible" }])),
        def(9663005, LEECH, LEECH_ATTACK, json!([{ "kind": "Lifesteal" }])),
        def(9663006, THIEF, LEECH_ATTACK, json!([])),
    ] {
        catalog.insert(card.id.clone(), card);
    }
    register_catalog(catalog);
    let mut scripts: IndexMap<String, CardScripts> = registered_scripts().clone();
    scripts.insert(
        TAKER.into(),
        both(Script {
            static_flags: Some(json_as(json!({ "takesFriendlyDamage": 1 }))),
            ..Script::default()
        }),
    );
    // VG+ #22.4: steals every enemy permanent before its hit.
    scripts.insert(
        THIEF.into(),
        both(Script {
            when_attacks: Some(hook(|ctx: &mut EffectContext<'_>| {
                enemy_permanent_pool(ctx)
                    .into_iter()
                    .map(|card| steal(json_as(json!({ "instanceId": card.id }))))
                    .collect()
            })),
            ..Script::default()
        }),
    );
    register_scripts(scripts);
}

/// p1's turn, p1's side the hitters' and p2's the taker's; an entry may name its `lane` and `row`.
fn board(p1_field: Value, p2_field: Value) -> Scenario {
    register();
    let mut s = scenario(json!({
        "seed": "vgp",
        "active": "p1",
        "p1": { "field": p1_field, "hand": [], "library": [WALL, WALL, WALL, WALL] },
        "p2": { "field": p2_field, "hand": [], "library": [WALL, WALL, WALL, WALL] },
    }));
    for player in [P1, P2] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

fn hit(
    state: &mut GameState,
    source: Option<&str>,
    id: &str,
    amount: i32,
    flags: Option<DamageFlags>,
) -> i32 {
    let source = source.map(|id| live(state, id));
    let target = DamageTarget::Unit {
        instance: live(state, id),
    };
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

fn gained(state: &GameState, id: &str) -> (i32, i32) {
    let buffs = live(state, id).buffs;
    (buffs.attack, buffs.health)
}

mod r9663010_a_card_takes_the_damage_its_friends_would_take {
    use super::*;

    #[test]
    fn r9663010_it_gains_what_armor_leaves_and_a_shield_leaves_it_nothing() {
        let mut s = board(json!([]), json!([TAKER, ARMORED, SHIELDED]));
        let [taker, armored, shielded] = [1, 2, 3].map(|lane| s.unit_at(P2, lane).id);
        let state = s.state_mut();
        assert_eq!(hit(state, None, &armored, 7, None), 0);
        assert_eq!(live(state, &armored).damage, 0);
        assert_eq!(gained(state, &taker), (7 - ARMOR, 7 - ARMOR));
        assert_eq!(hit(state, None, &shielded, 7, None), 0);
        assert_eq!(gained(state, &taker), (7 - ARMOR, 7 - ARMOR), "the shield had it");
        assert_eq!(hit(state, None, &shielded, 3, None), 0);
        assert_eq!(
            gained(state, &taker),
            (7 - ARMOR + 3, 7 - ARMOR + 3),
            "the shield is spent"
        );
    }

    #[test]
    fn r9663010_the_first_of_two_takes_it_and_the_second_takes_the_firsts() {
        let mut s = board(json!([]), json!([WALL, TAKER, TAKER]));
        let [wall, first, second] = [1, 2, 3].map(|lane| s.unit_at(P2, lane).id);
        let state = s.state_mut();
        for (hurt, gains) in [(&wall, &first), (&second, &first), (&first, &second)] {
            let before = gained(state, gains);
            assert_eq!(hit(state, None, hurt, 4, None), 0);
            assert_eq!(gained(state, gains), (before.0 + 4, before.1 + 4));
        }
    }

    #[test]
    fn r9663010_its_own_the_heros_and_an_enemy_units_damage_land() {
        let mut s = board(json!([WALL]), json!([TAKER]));
        let (enemy, taker) = (s.unit_at(P1, 1).id, s.unit_at(P2, 1).id);
        let state = s.state_mut();
        assert_eq!(hit(state, None, &taker, 4, None), 4);
        assert_eq!(hit(state, None, &enemy, 4, None), 4);
        let mut sink = sink_for(state);
        let dealt = deal_damage(
            &mut sink,
            DamageArgs {
                source: None,
                target: DamageTarget::Hero { player: P2 },
                amount: 4,
                flags: None,
            },
        );
        assert_eq!(dealt, 4);
        assert_eq!(gained(state, &taker), (0, 0));
    }

    #[test]
    fn r9663010_in_the_backrow_it_takes_it_too_and_a_dead_one_does_not() {
        let mut s = board(
            json!([]),
            json!([WALL, { "def": TAKER, "row": "backrow", "lane": 2 }]),
        );
        let wall = s.unit_at(P2, 1).id;
        let taker = s.backrow(P2, 2).expect("the taker").id;
        let state = s.state_mut();
        assert_eq!(hit(state, None, &wall, 4, None), 0);
        assert_eq!(gained(state, &taker), (4, 4));
        live_mut(state, taker.as_str()).damage = WALL_HEALTH + 4;
        assert!(friendly_damage_taker(state, &live(state, &wall)).is_none());
        assert_eq!(hit(state, None, &wall, 4, None), 4);
    }

    #[test]
    fn r9663010_prevented_damage_heals_no_lifesteal_and_is_forecast_as_none() {
        let mut s = board(json!([LEECH]), json!([WALL, TAKER]));
        s.state_mut().players[P1].hero.health = 10;
        let [leech, wall, taker] = [s.unit_at(P1, 1).id, s.unit_at(P2, 1).id, s.unit_at(P2, 2).id];
        let state = s.state();
        let on_wall = DamageTarget::Unit {
            instance: live(state, &wall),
        };
        let mut pools = ProjectedPools::default();
        let source = live(state, &leech);
        assert_eq!(
            project_hit(state, Some(&source), &on_wall, LEECH_ATTACK, &mut pools),
            0
        );
        s.attack(leech.as_str(), wall.as_str());
        assert_eq!(s.state().players[P1].hero.health, 10);
        assert_eq!(gained(s.state(), &taker), (LEECH_ATTACK, LEECH_ATTACK));
        assert_eq!(s.card(leech.as_str()).damage, 1, "the Wall still strikes back");
    }

    #[test]
    fn r9663010_a_trampling_hits_excess_goes_on() {
        let mut s = board(json!([]), json!([WALL, TAKER]));
        let (wall, taker) = (s.unit_at(P2, 1).id, s.unit_at(P2, 2).id);
        let state = s.state_mut();
        let hero = state.players[P2].hero.health;
        let flags = DamageFlags {
            trample: Some(true),
            ..DamageFlags::default()
        };
        hit(state, None, &wall, WALL_HEALTH + 5, Some(flags));
        assert_eq!(gained(state, &taker), (WALL_HEALTH, WALL_HEALTH));
        assert_eq!(state.players[P2].hero.health, hero - 5);
    }
}

mod r9663011_a_forced_attack_whose_target_changed_sides_hits_no_one {
    use super::*;

    fn forced(attacker: &str, target: &str, allies: bool) -> Effect {
        forced_attack(json_as(json!({
            "attacker": { "of": "instance", "instanceId": attacker },
            "target": { "of": "instance", "instanceId": target },
            "allies": allies,
        })))
    }

    #[test]
    fn r9663011_a_target_its_hook_stole_is_not_hit() {
        let mut s = board(json!([THIEF]), json!([WALL]));
        let (thief, wall) = (s.unit_at(P1, 1).id, s.unit_at(P2, 1).id);
        run_effect(s.state_mut(), forced(&thief, &wall, false), P1);
        assert_eq!(live(s.state(), &wall).controller, P1);
        assert_eq!(
            (live(s.state(), &wall).damage, live(s.state(), &thief).damage),
            (0, 0)
        );
    }

    #[test]
    fn r9663011_an_ally_aimed_at_from_the_start_still_is() {
        let mut s = board(json!([THIEF, WALL]), json!([]));
        let (thief, wall) = (s.unit_at(P1, 1).id, s.unit_at(P1, 2).id);
        run_effect(s.state_mut(), forced(&thief, &wall, true), P1);
        assert_eq!(live(s.state(), &wall).damage, LEECH_ATTACK);
    }
}

mod r9663012_a_move_between_rows_names_the_row_it_lands_in {
    use super::*;

    #[test]
    fn r9663012_a_flexible_unit_moved_out_of_its_backrow() {
        let mut s = board(json!([{ "def": TAKER, "row": "backrow", "lane": 2 }]), json!([]));
        let mover = s.backrow(P1, 2).expect("the mover").id;
        let to = ZoneRef {
            player: P1,
            row: Row::Units,
            lane: 4,
        };
        let events = run_effect(
            s.state_mut(),
            move_to_any_zone(MoveToAnyZoneArgs {
                target: TargetSpec::Instance {
                    instance_id: mover.clone(),
                },
                zone: Some(to),
            }),
            P1,
        );
        assert_eq!(s.unit_at(P1, 4).id, mover);
        assert!(events.iter().any(|event| matches!(
            event,
            GameEvent::UnitMoved {
                row: Row::Units,
                from_lane: 2,
                to_lane: 4,
                ..
            }
        )));
    }
}
