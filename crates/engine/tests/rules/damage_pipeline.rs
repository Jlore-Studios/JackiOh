//! B5 E6's damage-pipeline additions (SPEC §4.4; R463): Spell Damage at step 0, the hero's divisors after
//! Armor and the lowest hit cap at step 3, Trample on a Spell, every hit projection (R44's lethal one, the
//! Zephyrs scorer) reading the hit's steps.

use jackioh_engine::damage::HeroHitSteps;
use jackioh_engine::effects::damage;
use jackioh_engine::state::{ModifierExpiry, ModifierKind, PlayerModifier};
use jackioh_engine::subsystems::lethal::{projected_hero_damage, projected_hero_damage_worn};
use jackioh_engine::testkit::*;
use jackioh_engine::wire::PlayerId::{P1, P2};

use crate::rules::fixtures::damage_combat::{
    anime_armor, argus, bolt, grunt, hidden_argus, hidden_lens, jacket, lance, lens, playing, recorder,
    replays_to, self_guard, solar, sweep, wall,
};
use crate::rules::fixtures::harness::{events_of_type, in_hand, json_of, put, put_at, slot};
use crate::rules::fixtures::scripts::anti_oneshot;

fn spell_in(state: &mut GameState, def_id: &str) -> CardInstance {
    in_hand(state, def_id, P1, 1).first().cloned().expect("no card")
}

fn damage_hits(events: &[GameEvent]) -> Vec<(String, i32)> {
    events_of_type(events, GameEventType::Damage)
        .iter()
        .map(|hit| match hit {
            GameEvent::Damage {
                target_id, amount, ..
            } => (target_id.clone(), *amount),
            other => panic!("not a damage event: {other:?}"),
        })
        .collect()
}

fn hero(player: PlayerId) -> DamageTarget {
    DamageTarget::Hero { player }
}

mod e6_spell_damage_s4_4_step_0 {
    use super::*;

    #[test]
    fn r1563002_a_spell_s_hit_is_raised_by_the_sum_of_the_spell_damage_on_its_controller_s_cards_once_per_hit()
     {
        let mut state = playing("dc-spell-damage");
        put_at(&mut state, &solar.id, slot(P1, Row::Units, 1));
        put(
            &mut state,
            &solar.id,
            slot(P1, Row::Units, 2),
            json!({ "radiant": true }),
        );
        // Not the opponent's; a face-up Field Spell's counts (R1563002), a face-down Trap's not (R1487000).
        put_at(&mut state, &solar.id, slot(P2, Row::Units, 1));
        put_at(&mut state, &lens.id, slot(P1, Row::Backrow, 1));
        put_at(&mut state, &hidden_lens.id, slot(P1, Row::Backrow, 2));
        assert_eq!(spell_damage_of(&state, P1), 2 + 5 + 1);
        let target = put_at(&mut state, &wall.id, slot(P2, Row::Units, 2));
        find_instance_mut(&mut state, &target.id)
            .expect("on the field")
            .buffs = AttackHealth {
            attack: 0,
            health: 20,
        };
        let spell = spell_in(&mut state, &bolt.id);
        let mut game = recorder(&state);

        let result = game.play(json!({
            "type": "play",
            "instanceId": spell.id,
            "targets": [{ "pick": "instance", "instanceId": target.id }],
            "playerId": "p1",
        }));
        assert_eq!(
            json_of(events_of_type(&result.events, GameEventType::Damage)),
            json!([{ "type": "damage", "sourceId": spell.id, "targetId": target.id, "amount": 3 + 8, "combat": false }])
        );
        assert!(replays_to(&game.start, &game.log, game.state()));
    }

    #[test]
    fn not_a_unit_s_a_field_spell_s_or_a_trap_s_hit_and_a_hit_of_0_is_nothing_to_raise() {
        let mut state = playing("dc-spell-damage-other");
        let mage = put_at(&mut state, &solar.id, slot(P1, Row::Units, 1));
        let field = put_at(&mut state, &sweep.id, slot(P1, Row::Backrow, 1));
        let (mut events, mut rng) = events_and_rng(&state);
        let mut sink = EngineSink::new(&mut state, &mut events, &mut rng);
        apply_effects(
            &[damage(json_as(
                json!({ "to": { "of": "enemyHero" }, "amount": 2 }),
            ))],
            &mut make_context(&mut sink, Some(&mage), HookOptions::default()),
        );
        apply_effects(
            &[damage(json_as(
                json!({ "to": { "of": "enemyHero" }, "amount": 2 }),
            ))],
            &mut make_context(&mut sink, Some(&field), HookOptions::default()),
        );
        assert_eq!(sink.state.players[P2].hero.health, 26);
        let spell = spell_in(sink.state, &bolt.id);
        assert_eq!(
            deal_damage(
                &mut sink,
                DamageArgs {
                    source: Some(spell.clone()),
                    target: hero(P2),
                    amount: 0,
                    flags: None,
                },
            ),
            0
        );
        assert_eq!(sink.state.players[P2].hero.health, 26);
        // Resolving or in hand, it is the same Spell.
        assert_eq!(
            deal_damage(
                &mut sink,
                DamageArgs {
                    source: Some(spell.clone()),
                    target: hero(P2),
                    amount: 1,
                    flags: None,
                },
            ),
            3
        );
    }
}

mod e6_trample_on_a_spell {
    use super::*;

    #[test]
    fn the_excess_over_the_target_unit_s_health_hits_its_controller_s_hero_as_a_new_instance_raised_once() {
        let mut state = playing("dc-lance");
        put_at(&mut state, &solar.id, slot(P1, Row::Units, 1));
        let target = put_at(&mut state, &grunt.id, slot(P2, Row::Units, 1));
        state.players[P2].hero.armor = 3;
        let spell = spell_in(&mut state, &lance.id);
        let mut game = recorder(&state);
        let result = game.play(json!({
            "type": "play",
            "instanceId": spell.id,
            "targets": [{ "pick": "instance", "instanceId": target.id }],
            "playerId": "p1",
        }));
        // 11 + 2 Spell Damage = 13: 2 on the 2/2, 11 to the hero, less Armor 3.
        assert_eq!(
            damage_hits(&result.events),
            vec![(target.id.clone(), 2), ("hero-p2".to_string(), 8)]
        );
        assert_eq!(game.state().players[P2].hero.health, 22);
        assert!(replays_to(&game.start, &game.log, game.state()));
    }

    #[test]
    fn a_printed_trample_is_read_off_the_spell_and_an_effect_may_state_it_where_no_source_is_left() {
        let mut state = playing("dc-lance-stated");
        let target = put_at(&mut state, &grunt.id, slot(P2, Row::Units, 1));
        let (mut events, mut rng) = events_and_rng(&state);
        let mut sink = EngineSink::new(&mut state, &mut events, &mut rng);
        let source = spell_in(sink.state, &lance.id);
        deal_damage(
            &mut sink,
            DamageArgs {
                source: Some(source),
                target: DamageTarget::Unit { instance: target },
                amount: 5,
                flags: None,
            },
        );
        assert_eq!(sink.state.players[P2].hero.health, 27);
        let other = put_at(sink.state, &grunt.id, slot(P2, Row::Units, 2));
        deal_damage(
            &mut sink,
            DamageArgs {
                source: None,
                target: DamageTarget::Unit { instance: other },
                amount: 6,
                flags: Some(json_as(json!({ "trample": true }))),
            },
        );
        assert_eq!(sink.state.players[P2].hero.health, 23);
        // Without it, nothing tramples.
        let third = put_at(sink.state, &grunt.id, slot(P2, Row::Units, 3));
        deal_damage(
            &mut sink,
            DamageArgs {
                source: None,
                target: DamageTarget::Unit { instance: third },
                amount: 6,
                flags: None,
            },
        );
        assert_eq!(sink.state.players[P2].hero.health, 23);
    }
}

mod e6_hero_divisors_and_caps_s4_4_steps_2_and_3 {
    use super::*;

    #[test]
    fn r463_divides_after_armor_rounded_up_once_several_multiply_then_the_lowest_cap() {
        let mut state = playing("dc-divisors");
        put_at(&mut state, &argus.id, slot(P2, Row::Backrow, 1));
        assert_eq!(hero_damage_divisor(&state, P2), 2);
        assert_eq!(hero_hit_amount(&state, P2, 5, false), 3);
        state.players[P2].hero.armor = 1;
        assert_eq!(hero_hit_amount(&state, P2, 5, false), 2);
        // Pierce skips the Armor alone.
        assert_eq!(hero_hit_amount(&state, P2, 5, true), 3);
        state.players[P2].hero.armor = 0;
        // Radiant (4) beside base (2): 8, and 5 / 8 rounds up to 1, once, not per divisor.
        put(
            &mut state,
            &argus.id,
            slot(P2, Row::Backrow, 2),
            json!({ "radiant": true }),
        );
        assert_eq!(hero_damage_divisor(&state, P2), 8);
        assert_eq!(hero_hit_amount(&state, P2, 5, false), 1);
        assert_eq!(hero_hit_amount(&state, P2, 17, false), 3);
        // Caps: Anti-oneshot's 4 and Anime Armor's 1: the lowest wins.
        let mut capped = playing("dc-caps");
        put_at(&mut capped, &anti_oneshot().id, slot(P2, Row::Backrow, 1));
        assert_eq!(hero_damage_cap(&capped, P2), Some(4));
        put_at(&mut capped, &anime_armor.id, slot(P2, Row::Units, 1));
        assert_eq!(hero_damage_cap(&capped, P2), Some(1));
        assert_eq!(hero_hit_amount(&capped, P2, 30, false), 1);
        // Divisor, then cap: 30 / 2 capped at 1 either way; under Anti-oneshot alone (4), 6 / 2 = 3 is under.
        let mut both = playing("dc-caps-order");
        put_at(&mut both, &argus.id, slot(P2, Row::Backrow, 1));
        put_at(&mut both, &anti_oneshot().id, slot(P2, Row::Backrow, 2));
        assert_eq!(hero_hit_amount(&both, P2, 6, false), 3);
        assert_eq!(hero_hit_amount(&both, P2, 30, false), 4);
    }

    #[test]
    fn r463_a_face_down_trap_guards_no_hero_until_it_fires() {
        let mut state = playing("dc-hidden-guard");
        let trap = put_at(&mut state, &hidden_argus.id, slot(P2, Row::Backrow, 1));
        assert_eq!(hero_hit_amount(&state, P2, 6, false), 6);
        find_instance_mut(&mut state, &trap.id)
            .expect("in the backrow")
            .face_up = Some(true);
        assert_eq!(hero_hit_amount(&state, P2, 6, false), 3);
    }

    #[test]
    fn applies_to_every_hit_on_the_hero_fatigue_included_and_not_to_a_unit_lose_health_is_not_damage() {
        let mut state = playing("dc-divisor-hits");
        put_at(&mut state, &argus.id, slot(P1, Row::Backrow, 1));
        let body = put_at(&mut state, &grunt.id, slot(P1, Row::Units, 1));
        find_instance_mut(&mut state, &body.id)
            .expect("on the field")
            .buffs = AttackHealth {
            attack: 0,
            health: 10,
        };
        let (mut events, mut rng) = events_and_rng(&state);
        let mut sink = EngineSink::new(&mut state, &mut events, &mut rng);
        deal_damage(
            &mut sink,
            DamageArgs {
                source: None,
                target: hero(P1),
                amount: 7,
                flags: None,
            },
        );
        assert_eq!(sink.state.players[P1].hero.health, 26);
        let body_now = find_instance(sink.state, &body.id)
            .cloned()
            .expect("on the field");
        deal_damage(
            &mut sink,
            DamageArgs {
                source: None,
                target: DamageTarget::Unit { instance: body_now },
                amount: 7,
                flags: None,
            },
        );
        assert_eq!(
            find_instance(sink.state, &body.id).expect("on the field").damage,
            7
        );
        sink.state.players[P1].library = vec![];
        sink.state.players[P1].fatigue_count = 2;
        draw_one(&mut sink, P1, None);
        // The 3rd fatigue draw deals 3, halved up to 2 (R125).
        assert_eq!(sink.state.players[P1].hero.health, 24);
        // R18: losing health is no hit: nothing divides it.
        lose_health(&mut sink, P1, 5);
        assert_eq!(sink.state.players[P1].hero.health, 19);
    }

    #[test]
    fn r44_the_lethal_projection_reads_the_same_steps_as_the_hit() {
        let mut state = playing("dc-projection");
        put_at(&mut state, &argus.id, slot(P2, Row::Backrow, 1));
        put_at(&mut state, &anime_armor.id, slot(P2, Row::Units, 1));
        for amount in [1, 2, 5, 9] {
            assert_eq!(
                projected_hero_damage(&state, P2, amount, false),
                hero_hit_amount(&state, P2, amount, false)
            );
        }
        let mut unguarded = playing("dc-projection-plain");
        put_at(&mut unguarded, &argus.id, slot(P2, Row::Backrow, 1));
        assert_eq!(projected_hero_damage(&unguarded, P2, 9, false), 5);
    }

    /// #8928: the steps kept through a walk deal each hit, and wear the Armor, as steps read afresh per hit do,
    /// and as the pipeline itself does.
    #[test]
    fn kept_hero_steps_deal_what_fresh_ones_do() {
        let modifier = |state: &mut GameState, kind: ModifierKind| {
            state.players[P2].mods.push(PlayerModifier {
                id: "kept-steps".into(),
                expiry: ModifierExpiry::Never,
                kind,
            });
        };
        let mut boards = vec![playing("dc-kept-steps")];
        // Each board adds to the last: own Armor, granted Armor and a percent cut, a divisor, a cap, immunity.
        for step in 0..5 {
            let mut state = boards[step].clone();
            match step {
                0 => state.players[P2].hero.armor = 3,
                1 => {
                    put_at(&mut state, &jacket.id, slot(P2, Row::Backrow, 1));
                }
                2 => {
                    put_at(&mut state, &argus.id, slot(P2, Row::Backrow, 2));
                }
                3 => {
                    put_at(&mut state, &anti_oneshot().id, slot(P2, Row::Backrow, 3));
                }
                _ => modifier(&mut state, ModifierKind::HeroImmune),
            }
            boards.push(state);
        }
        let hits = [
            (0, false),
            (2, false),
            (20, true),
            (-1, false),
            (9, false),
            (6, false),
            (30, false),
            (7, false),
        ];
        let mut series = Vec::new();
        for state in &boards {
            let steps = HeroHitSteps::of(state, P2);
            let (mut kept_worn, mut fresh_worn) = (0, 0);
            let mut live = state.clone();
            live.players[P2].hero.health = 1000;
            let mut dealt = Vec::new();
            for (amount, pierce) in hits {
                let kept = steps.wearing(amount, pierce, &mut kept_worn);
                let fresh = projected_hero_damage_worn(state, P2, amount, pierce, &mut fresh_worn);
                assert_eq!((kept, kept_worn), (fresh, fresh_worn), "a {amount} hit");
                let (mut events, mut rng) = events_and_rng(&live);
                let mut sink = EngineSink::new(&mut live, &mut events, &mut rng);
                let landed = deal_damage(
                    &mut sink,
                    DamageArgs {
                        source: None,
                        target: hero(P2),
                        amount,
                        flags: pierce.then(|| json_as(json!({ "ignoreArmor": true }))),
                    },
                );
                assert_eq!(kept, landed, "a {amount} hit");
                dealt.push(kept);
            }
            assert_eq!(
                live.players[P2].hero.armor,
                state.players[P2].hero.armor - kept_worn
            );
            series.push((dealt, kept_worn));
        }
        assert_eq!(
            series,
            vec![
                (vec![0, 2, 20, 0, 9, 6, 30, 7], 0),
                // Own Armor 3, worn by each unpierced hit.
                (vec![0, 0, 20, 0, 7, 5, 30, 7], 3),
                // 2 more that never wears, then 15% off, rounded down.
                (vec![0, 0, 17, 0, 5, 3, 24, 5], 3),
                // Halved, rounded up, before the cut.
                (vec![0, 0, 9, 0, 3, 2, 12, 3], 3),
                (vec![0, 0, 4, 0, 3, 2, 4, 3], 3),
                (vec![0; 8], 0),
            ]
        );
    }

    /// R2179005: a self-guard caps each hit on its Unit at §4.4 step 3, after Armor, before Trample's excess
    /// splits; another guard's cap is the hero's.
    #[test]
    fn r2179005_a_guard_that_guards_itself_caps_each_hit_on_its_unit_and_nothing_tramples_past_it() {
        let mut state = playing("dc-self-guard");
        let guard = put_at(&mut state, &self_guard.id, slot(P2, Row::Units, 1));
        let other = put_at(&mut state, &anime_armor.id, slot(P2, Row::Units, 2));
        assert_eq!(unit_damage_cap(&state, &guard), Some(1));
        assert_eq!(unit_damage_cap(&state, &other), None);
        assert_eq!(hero_damage_cap(&state, P2), Some(1));
        let (mut events, mut rng) = events_and_rng(&state);
        let mut sink = EngineSink::new(&mut state, &mut events, &mut rng);
        deal_damage(
            &mut sink,
            DamageArgs {
                source: None,
                target: DamageTarget::Unit {
                    instance: guard.clone(),
                },
                amount: 9,
                flags: Some(json_as(json!({ "trample": true }))),
            },
        );
        deal_damage(
            &mut sink,
            DamageArgs {
                source: None,
                target: DamageTarget::Unit {
                    instance: other.clone(),
                },
                amount: 3,
                flags: None,
            },
        );
        assert_eq!(
            find_instance(sink.state, &guard.id).map(|card| card.damage),
            Some(1)
        );
        assert_eq!(
            find_instance(sink.state, &other.id).map(|card| card.damage),
            Some(3)
        );
        assert_eq!(sink.state.players[P2].hero.health, 30);
    }
}
