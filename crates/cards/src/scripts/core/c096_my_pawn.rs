//! #96 My Pawn (SPEC §8.5, §4.2 step 4, §6.3 "Cancel an attack", §10.7's AI bullet, R44, R84, R276, R283).
//! Trigger in the §4.2 step 4 trap window on attackDeclared against the hero (R100, §10.3; R61 arms
//! until lethal). `subsystems/lethal.rs` computes lethal damage (R44; forced attacks ignored, R121,
//! R53). Effects in order: cancel_attack, then (radiant) destroy attacker (§6.3, R46, R283, R174,
//! R102), then ai_plays_out_turn (R84, R152). The glow marks a lethal attacker on board (R662).

use jackioh_engine::effects::{ai_plays_out_turn, cancel_attack};
use jackioh_engine::prelude::*;

pub const ID: &str = "core-096";

fn would_be_lethal(ctx: &mut EffectContext<'_>, event: &GameEvent) -> bool {
    let GameEvent::AttackDeclared {
        attacker_id,
        target_id,
        forced,
        ..
    } = event
    else {
        return false;
    };
    // §4.2: forced attacks are declared by the compelling effect, not the opponent (R53).
    if *forced {
        return false;
    }

    let Some(attacker) = find_instance(ctx.state, attacker_id) else {
        return false;
    };
    if attacker.controller != opponent_of(ctx.controller) {
        return false;
    }

    let Some(target) = attack_target_of(ctx.state, target_id) else {
        return false;
    };
    if subsystems::defending_hero(&target) != ctx.controller {
        return false;
    }

    subsystems::is_lethal(ctx.state, attacker, &target)
}

fn my_pawn(destroys_attacker: bool, when: &TriggerWhen) -> TriggerDef {
    // `player: "enemy"` is the attacker's side relative to the trap's controller (§8.5).
    let mut trigger = TriggerDef::new("my-pawn", &[GameEventType::AttackDeclared], move |_ctx, _event| {
        let mut cancel = json!({});
        if destroys_attacker {
            cancel["destroyAttacker"] = json!(true);
        }
        let mut playout = json!({ "player": "enemy" });
        if destroys_attacker {
            playout["settleFirst"] = json!(true);
        }
        vec![cancel_attack(json_as(cancel)), ai_plays_out_turn(json_as(playout))]
    });
    trigger.when = Some(when.clone());
    trigger
}

fn condition_met(ctx: ConditionContext<'_>) -> bool {
    ctx.zone == ConditionZone::Field && !lethal_attackers_of(ctx.state, ctx.controller).is_empty()
}

pub fn script() -> CardScripts {
    let when: TriggerWhen = Arc::new(would_be_lethal);
    CardScripts {
        base: Script {
            triggers: vec![my_pawn(false, &when)],
            condition_met: Some(condition_hook(condition_met)),
            ..Script::default()
        },
        radiant: Script {
            triggers: vec![my_pawn(true, &when)],
            condition_met: Some(condition_hook(condition_met)),
            ..Script::default()
        },
    }
}

// #96 (SPEC §8.5 row 96, BUILD M4-T4 row 96; R44, R46, R84, R276, R283; §4.2 step 4, §6.3, §10.7).
// Tests check `when` directly for the lethal boundary, and R662's glow (`conditionMet`).
#[cfg(test)]
mod tests {
    use super::*;
    use crate::events_json;
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    const MY_PAWN: &str = "core-096";
    const ATTACKER: &str = "stand-in (3) 6/8 R12/16";
    const ANTI_ONESHOT: &str = "core-073";
    const SMALL: &str = "core-t-felinor";

    use crate::js;

    fn trigger(face: &str) -> TriggerDef {
        let scripts = script();
        let chosen = if face == "base" { scripts.base } else { scripts.radiant };
        chosen
            .triggers
            .into_iter()
            .next()
            .unwrap_or_else(|| panic!("#96's {face} face registers no trigger"))
    }

    fn attack_declared(attacker_id: &str, target_id: &str, forced: bool) -> GameEvent {
        GameEvent::AttackDeclared {
            attacker_id: attacker_id.to_string(),
            target_id: target_id.to_string(),
            forced,
                instead_of: None,
        }
    }

    fn arms(s: &Scenario, event: &GameEvent) -> bool {
        let trap = s.card(MY_PAWN).clone();
        let mut state = s.state().clone();
        let mut events: Vec<GameEvent> = Vec::new();
        let mut rng = Rng::new(&state.seed, state.rng_cursor);
        let mut sink = EngineSink::new(&mut state, &mut events, &mut rng);
        let mut ctx = make_context(
            &mut sink,
            Some(&trap),
            HookOptions {
                controller: Some(trap.controller),
                ..Default::default()
            },
        );
        let when = trigger("base").when.expect("#96's trigger has no `when` predicate");
        when(&mut ctx, event)
    }

    #[derive(Default)]
    struct Swing {
        health: i32,
        armor: Option<i32>,
        backrow: Vec<Value>,
        field: Option<Vec<Value>>,
    }

    fn swing(p1: Swing) -> Scenario {
        let mut side = json!({ "health": p1.health });
        if let Some(armor) = p1.armor {
            side["armor"] = json!(armor);
        }
        let mut backrow = vec![json!(MY_PAWN)];
        backrow.extend(p1.backrow);
        side["backrow"] = json!(backrow);
        if let Some(field) = p1.field {
            side["field"] = json!(field);
        }
        scenario(json!({
            "seed": "my-pawn",
            "active": "p2",
            "p1": side,
            "p2": { "field": [ATTACKER] },
        }))
    }

    fn id_of(s: &Scenario, card: &str) -> String {
        s.card(card).id.clone()
    }

    fn grant_trample(s: &mut Scenario, instance_id: &str) {
        find_instance_mut(s.state_mut(), instance_id)
            .expect("the attacker is on the field")
            .granted_keywords = vec![json_as(json!({ "kind": "Trample" }))];
    }

    mod n96_my_pawn_the_trigger_it_registers {
        use super::*;

        #[test]
        fn r61_the_arming_condition_is_a_when_predicate_not_an_empty_run() {
            crate::register_all();
            // `traps.rs`: a trap whose `run` returns `[]` fired for nothing, so a non-lethal swing is refused before `run`.
            assert!(trigger("base").when.is_some());
        }

        #[test]
        fn r276_the_radiant_face_registers_its_own_trigger_on_the_same_event_and_the_same_condition() {
            crate::register_all();
            let scripts = script();
            let base = &scripts.base.triggers[0];
            let radiant = &scripts.radiant.triggers[0];
            assert!(!Arc::ptr_eq(&radiant.run, &base.run));
            assert_eq!(scripts.radiant.triggers.len(), 1);
            assert_eq!(radiant.on, base.on);
            let (Some(radiant_when), Some(base_when)) = (&radiant.when, &base.when) else {
                panic!("both faces carry the `when` predicate");
            };
            assert!(Arc::ptr_eq(radiant_when, base_when));
        }
    }

    mod n96_my_pawn_lethal_detection_r44 {
        use super::*;

        #[test]
        fn r44_fires_when_the_projected_damage_is_at_least_the_hero_s_health() {
            crate::register_all();
            let s = swing(Swing { health: 6, ..Swing::default() });
            assert!(arms(&s, &attack_declared(&id_of(&s, ATTACKER), "hero-p1", false)));
        }

        #[test]
        fn r44_does_not_fire_when_the_hero_would_survive_by_one() {
            crate::register_all();
            let s = swing(Swing { health: 7, ..Swing::default() });
            assert!(!arms(&s, &attack_declared(&id_of(&s, ATTACKER), "hero-p1", false)));
        }

        #[test]
        fn r44_counts_armor_1_armor_makes_the_same_6_damage_swing_survivable_at_6_health() {
            crate::register_all();
            let armored = swing(Swing { health: 6, armor: Some(1), ..Swing::default() });
            assert!(!arms(&armored, &attack_declared(&id_of(&armored, ATTACKER), "hero-p1", false)));

            // 6 − 1 Armor = 5, exactly lethal (§4.4 step 2, §4.5 step 2).
            let exact = swing(Swing { health: 5, armor: Some(1), ..Swing::default() });
            assert!(arms(&exact, &attack_declared(&id_of(&exact, ATTACKER), "hero-p1", false)));
        }

        #[test]
        fn r44_counts_the_anti_oneshot_cap_a_6_damage_swing_projects_4() {
            crate::register_all();
            let capped = swing(Swing { health: 5, backrow: vec![json!(ANTI_ONESHOT)], ..Swing::default() });
            assert!(!arms(&capped, &attack_declared(&id_of(&capped, ATTACKER), "hero-p1", false)));

            let exact = swing(Swing { health: 4, backrow: vec![json!(ANTI_ONESHOT)], ..Swing::default() });
            assert!(arms(&exact, &attack_declared(&id_of(&exact, ATTACKER), "hero-p1", false)));
        }

        #[test]
        fn r44_counts_the_radiant_anti_oneshot_cap_of_3() {
            let s = scenario(json!({
                "seed": "my-pawn-cap-3",
                "active": "p2",
                "p1": { "health": 4, "backrow": [MY_PAWN, { "def": ANTI_ONESHOT, "radiant": true }] },
                "p2": { "field": [ATTACKER] },
            }));
            assert!(!arms(&s, &attack_declared(&id_of(&s, ATTACKER), "hero-p1", false)));

            let exact = scenario(json!({
                "seed": "my-pawn-cap-3",
                "active": "p2",
                "p1": { "health": 3, "backrow": [MY_PAWN, { "def": ANTI_ONESHOT, "radiant": true }] },
                "p2": { "field": [ATTACKER] },
            }));
            assert!(arms(&exact, &attack_declared(&id_of(&exact, ATTACKER), "hero-p1", false)));
        }

        #[test]
        fn r44_counts_trample_excess_from_an_attack_on_a_unit_and_nothing_without_trample() {
            crate::register_all();
            let mut s = swing(Swing { health: 5, field: Some(vec![json!(SMALL)]), ..Swing::default() });
            let attacker = id_of(&s, ATTACKER);
            let victim = id_of(&s, SMALL);

            // §4.4 step 9 sends only the excess on: 6 − 1 = 5, exactly lethal.
            grant_trample(&mut s, &attacker);
            assert!(arms(&s, &attack_declared(&attacker, &victim, false)));

            let plain = swing(Swing { health: 5, field: Some(vec![json!(SMALL)]), ..Swing::default() });
            assert!(!arms(&plain, &attack_declared(&id_of(&plain, ATTACKER), &id_of(&plain, SMALL), false)));
        }
    }

    mod n96_my_pawn_whose_attack_it_answers {
        use super::*;

        #[test]
        fn s8_5_the_opponent_declares_it_never_answers_its_own_controller_s_attack() {
            let s = scenario(json!({
                "seed": "my-pawn-own",
                "active": "p1",
                "p1": { "health": 6, "backrow": [MY_PAWN], "field": [ATTACKER] },
                "p2": { "health": 6 },
            }));
            assert!(!arms(&s, &attack_declared(&id_of(&s, ATTACKER), "hero-p2", false)));
        }

        #[test]
        fn r121_a_forced_attack_is_declared_by_the_effect_not_the_player_so_a_trigger_keyed_to_an_opponent_s_declaration_does_not_arm() {
            crate::register_all();
            let s = swing(Swing { health: 6, ..Swing::default() });
            // §4.2, R53: a forced attack skips steps 1-3.
            assert!(!arms(&s, &attack_declared(&id_of(&s, ATTACKER), "hero-p1", true)));
        }

        #[test]
        fn r44_lethal_to_your_hero_the_hero_the_projection_reaches_is_the_one_that_matters() {
            let mut s = scenario(json!({
                "seed": "my-pawn-other-hero",
                "active": "p2",
                "p1": { "health": 1, "backrow": [MY_PAWN] },
                // §4.4 step 9: Trample excess goes to the target's controller's hero.
                "p2": { "health": 30, "field": [ATTACKER, SMALL] },
            }));
            let attacker = s.unit(P2, 1);
            let victim = s.unit(P2, 2);
            assert!(attacker.is_some());
            assert!(victim.is_some());
            if let Some(found) = &attacker {
                grant_trample(&mut s, &found.id);
            }

            let attacker_id = attacker.map(|card| card.id).unwrap_or_default();
            let victim_id = victim.map(|card| card.id).unwrap_or_default();
            assert!(!arms(&s, &attack_declared(&attacker_id, &victim_id, false)));
        }
    }

    // §8; R44, R84, R152: base trap cancel, lockout, and AI play.


    const SORCERER: &str = "core-068";
    const JILLIAX: &str = "core-056";
    const ROCK: &str = "core-066";
    const STOCKPILE: &str = "core-005";
    const TIMMY: &str = "core-011";
    const GIGA: &str = "core-029";
    /// #5888 gave Core #3 Right-house defender "Can't attack": a Reborn attacker in its place.
    const REBORN: &str = "stand-in (1) 1/1 Reborn";
    const CORPSE_EATER: &str = "core-089";
    const POINTMASTER: &str = "core-020";

    /// p1 swings `attacker` from lane 1 at p2's hero (at `health`) behind a face-down My Pawn of `face`.
    fn pawn_game(attacker: Value, health: i32, face: &str) -> (Scenario, CardInstance) {
        let mut s = scenario(json!({
            "seed": "my-pawn-r283",
            "p1": { "field": [attacker], "hand": [STOCKPILE, TIMMY], "library": [GIGA, GIGA, GIGA] },
            "p2": {
                "health": health,
                "hand": [STOCKPILE],
                "backrow": [{ "def": MY_PAWN, "lane": 1, "faceUp": false, "radiant": face == "radiant" }],
                "library": [GIGA, GIGA],
            },
        }));
        let unit = s.unit(P1, 1).unwrap_or_else(|| panic!("p1 should have an attacker in lane 1"));
        s.attack(&unit, "hero");
        (s, unit)
    }

    fn from_cancel(s: &Scenario, count: usize) -> Vec<String> {
        let all = events_json(s);
        let at = all
            .iter()
            .position(|event| event["type"] == "attackCancelled")
            .unwrap_or_else(|| panic!("no attack was canceled"));
        all[at..]
            .iter()
            .take(count)
            .map(|event| event["type"].as_str().unwrap_or_default().to_string())
            .collect()
    }

    fn events_on(s: &Scenario, id: &str, kind: &str) -> usize {
        events_json(s)
            .iter()
            .filter(|event| event["type"] == kind && event.get("instanceId").is_some_and(|found| found == id))
            .count()
    }

    fn any_event(s: &Scenario, kind: &str) -> bool {
        events_json(s).iter().any(|event| event["type"] == kind)
    }

    fn turn_went_on(s: &Scenario, from: PlayerId) {
        assert!(any_event(s, "turnEnded"));
        assert_ne!(s.state().active, from);
        assert!(!s.state().players[from].ai_turn);
    }

    mod n96_my_pawn_radiant_r283 {
        use super::*;

        #[test]
        fn r283_cancels_the_lethal_attack_then_destroys_the_attacker_and_the_check_collects_it_before_the_ai_takes_the_turn() {
            crate::register_all();
            let (mut s, attacker) = pawn_game(json!(SORCERER), 5, "radiant");

            s.expect_health(P2, 5);
            assert_eq!(events_json(&s).iter().filter(|event| event["type"] == "attackCancelled").count(), 1);
            assert!(!any_event(&s, "damage"));

            // Destroyed after the cancel, collected before any event of the AI's turn.
            assert_eq!(from_cancel(&s, 3), vec!["attackCancelled", "destroyed", "enteredGraveyard"]);
            assert_eq!(events_on(&s, &attacker.id, "destroyed"), 1);
            s.expect_in_zone(&attacker, "graveyard");

            turn_went_on(&s, P1);
        }

        #[test]
        fn r283_the_destroy_is_ordinary_a_reborn_attacker_comes_back_before_the_ai_takes_the_turn() {
            crate::register_all();
            let (mut s, attacker) = pawn_game(json!({ "def": JILLIAX, "radiant": true }), 6, "radiant");

            s.expect_health(P2, 6);
            // §4.5 step 4: Reborn returns it to its reserved zone (R64) at 1 health, ahead of the AI turn.
            assert_eq!(from_cancel(&s, 3), vec!["attackCancelled", "destroyed", "summoned"]);
            assert_eq!(s.card(&attacker).reborn_spent, Some(true));
            s.expect_in_zone(&attacker, "field");
            turn_went_on(&s, P1);
        }

        #[test]
        fn r283_r46_an_indestructible_attacker_is_knocked_down_instead_and_the_attack_is_canceled_either_way() {
            crate::register_all();
            // #66 The Rock: 10/10 Indestructible, no Taunt (R347 takes any).
            let (mut s, attacker) = pawn_game(json!(ROCK), 10, "radiant");

            s.expect_health(P2, 10);
            assert!(!events_json(&s)
                .iter()
                .any(|event| event["type"] == "damage" && event["sourceId"] == attacker.id.as_str()));

            // R46, R91: a destroy mark on Indestructible does not kill.
            assert_eq!(from_cancel(&s, 1), vec!["attackCancelled"]);
            assert_eq!(events_on(&s, &attacker.id, "positionSwitched"), 0);
            assert_eq!(events_on(&s, &attacker.id, "keywordGranted"), 0);
            assert_eq!(events_on(&s, &attacker.id, "destroyed"), 0);
            s.expect_in_zone(&attacker, "field");
            turn_went_on(&s, P1);
        }

        #[test]
        fn r283_destroy_is_not_damage_an_attacker_with_divine_shield_is_destroyed_all_the_same_its_shield_unspent() {
            crate::register_all();
            // §6.1, §6.3: Divine Shield negates damage, not destroy.
            let printed: Vec<Value> = js(&crate::card_def(POINTMASTER))["radiant"]["keywords"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .iter()
                .map(|keyword| keyword["kind"].clone())
                .collect();
            assert!(printed.contains(&json!("Divine Shield")));
            assert!(!printed.contains(&json!("Reborn")));
            let (mut s, attacker) = pawn_game(json!({ "def": POINTMASTER, "radiant": true }), 12, "radiant");

            s.expect_health(P2, 12);
            assert!(!any_event(&s, "damage"));

            assert_eq!(from_cancel(&s, 3), vec!["attackCancelled", "destroyed", "enteredGraveyard"]);
            assert_eq!(events_on(&s, &attacker.id, "destroyed"), 1);
            assert_eq!(events_on(&s, &attacker.id, "divineShieldLost"), 0);
            s.expect_in_zone(&attacker, "graveyard");
            turn_went_on(&s, P1);
        }

        #[test]
        fn r283_the_attacker_s_death_is_answered_before_the_ai_takes_the_turn_a_corpse_eater_in_the_ai_s_hand_eats_it_first() {
            crate::register_all();
            // R212, #89: death dispatch and the hand trigger run before the AI acts.
            let mut s = scenario(json!({
                "seed": "my-pawn-r283-eater",
                "p1": {
                    "field": [SORCERER],
                    "hand": [CORPSE_EATER, STOCKPILE],
                    "library": [GIGA, GIGA, GIGA],
                    "mana": 4,
                },
                "p2": {
                    "health": 5,
                    "hand": [STOCKPILE],
                    "backrow": [{ "def": MY_PAWN, "lane": 1, "faceUp": false, "radiant": true }],
                    "library": [GIGA, GIGA],
                },
            }));
            let eater = s.card(CORPSE_EATER).clone();
            let attacker = s.unit(P1, 1).unwrap_or_else(|| panic!("p1 should have an attacker in lane 1"));
            s.attack(&attacker, "hero");

            // 5 attack/health gained while in hand (R38, R89).
            assert_eq!(js(&s.card(&eater).buffs), json!({ "attack": 5, "health": 5 }));
            let all = events_json(&s);
            let index_of = |kind: &str| -> isize {
                all.iter()
                    .position(|event| event["type"] == kind)
                    .map_or(-1, |at| at as isize)
            };
            let fed = all
                .iter()
                .position(|event| event["type"] == "buffed" && event["instanceId"] == eater.id.as_str())
                .map_or(-1, |at| at as isize);
            let canceled_at = index_of("attackCancelled");
            let ai_acts = all
                .iter()
                .enumerate()
                .position(|(at, event)| {
                    (at as isize) > canceled_at && (event["type"] == "cardPlayed" || event["type"] == "turnEnded")
                })
                .map_or(-1, |at| at as isize);
            assert!(fed > index_of("destroyed"));
            assert!(fed < ai_acts);
            turn_went_on(&s, P1);
        }

        #[test]
        fn r283_r174_a_radiant_my_pawn_fused_onto_a_radiant_my_pawn_destroys_the_attacker_once_not_its_reborn_body_again() {
            crate::register_all();
            // R77: a fused trap runs both texts in sequence.
            let mut s = scenario(json!({
                "seed": "my-pawn-r283-fused",
                "active": "p2",
                "turn": 10,
                "p1": {
                    "health": 1,
                    "field": ["core-008"],
                    "library": [GIGA, GIGA],
                    "backrow": [
                        { "def": MY_PAWN, "faceUp": false, "radiant": true },
                        { "def": "core-085", "faceUp": false },
                    ],
                },
                "p2": { "hand": [MY_PAWN], "field": [REBORN], "mana": 4 },
            }));
            s.play(MY_PAWN, json!({}));
            let fused = s.backrow(P1, 1).map(|card| card.def_id).unwrap_or_default();
            assert!(fused.ends_with("core-096+core-096"));

            let attacker = s
                .unit(P2, 1)
                .unwrap_or_else(|| panic!("p2 should have its Reborn Unit in lane 1"));
            s.attack(&attacker, "hero");

            // The second half finds the attacker gone from the stay the declaration named (R174).
            assert_eq!(events_on(&s, &attacker.id, "destroyed"), 1);
            s.expect_in_zone(&attacker, "field");
            assert_eq!(s.card(&attacker).reborn_spent, Some(true));
        }

        #[test]
        fn the_base_face_does_not_destroy_the_attacker_it_only_cancels_and_hands_the_turn_over() {
            crate::register_all();
            let (mut s, attacker) = pawn_game(json!(SORCERER), 5, "base");

            s.expect_health(P2, 5);
            assert_eq!(events_on(&s, &attacker.id, "destroyed"), 0);
            s.expect_in_zone(&attacker, "field");
            turn_went_on(&s, P1);
        }

        #[test]
        fn r61_a_non_lethal_swing_leaves_the_radiant_trap_armed_and_the_attacker_standing() {
            crate::register_all();
            let (mut s, attacker) = pawn_game(json!(SORCERER), 30, "radiant");

            s.expect_health(P2, 25);
            assert!(!any_event(&s, "trapFired"));
            assert_eq!(s.backrow(P2, 1).and_then(|card| card.face_up), Some(false));
            s.expect_in_zone(&attacker, "field");
        }
    }

    mod n96_my_pawn_glows_while_an_enemy_unit_could_swing_for_lethal_r662_r44 {
        use super::*;

        const SEVEN_SEVEN: &str = "stand-in (4) 7/7 Armor 7 R14/14 Armor 7, Reborn"; // a plain hitter

        fn face_of(radiant: bool) -> &'static str {
            if radiant { "radiant" } else { "base" }
        }

        fn glows_at_7(radiant: bool) {
            let face = face_of(radiant);
            let mut s = scenario(json!({
                "seed": format!("r662-096-{face}-on"),
                "active": "p2",
                "p1": { "backrow": [{ "def": "core-096", "radiant": radiant }], "health": 7 },
                "p2": { "field": [SEVEN_SEVEN], "hand": ["core-010"] },
            }));
            assert!(backrow_glows(&s, 1, P1));
            assert!(!opponent_sees_glow(&s, 1, P1));

            s.attack(SEVEN_SEVEN, "hero");
            assert!(any_event(&s, "trapFired"));
        }

        fn dark_at_8(radiant: bool) {
            let face = face_of(radiant);
            let mut s = scenario(json!({
                "seed": format!("r662-096-{face}-off"),
                "active": "p2",
                "p1": { "backrow": [{ "def": "core-096", "radiant": radiant }], "health": 8 },
                "p2": { "field": [SEVEN_SEVEN], "hand": ["core-010"] },
            }));
            assert!(!backrow_glows(&s, 1, P1));

            s.attack(SEVEN_SEVEN, "hero");
            assert!(!any_event(&s, "trapFired"));
            s.expect_health(P1, 1);
        }

        fn glows_on_own_turn(radiant: bool) {
            let face = face_of(radiant);
            let s = scenario(json!({
                "seed": format!("r662-096-{face}-mine"),
                "p1": { "backrow": [{ "def": "core-096", "radiant": radiant }], "health": 7, "hand": ["core-010"] },
                "p2": { "field": [SEVEN_SEVEN] },
            }));
            assert!(backrow_glows(&s, 1, P1));
        }

        #[test]
        fn r662_base_at_7_health_it_glows_for_its_controller_only_and_the_swing_is_canceled() {
            crate::register_all();
            glows_at_7(false);
        }

        #[test]
        fn r662_base_at_8_health_it_does_not_glow_and_the_swing_lands() {
            crate::register_all();
            dark_at_8(false);
        }

        #[test]
        fn r662_base_on_its_controller_s_own_turn_it_glows_for_the_blow_on_the_board() {
            crate::register_all();
            glows_on_own_turn(false);
        }

        #[test]
        fn r662_radiant_at_7_health_it_glows_for_its_controller_only_and_the_swing_is_canceled() {
            crate::register_all();
            glows_at_7(true);
        }

        #[test]
        fn r662_radiant_at_8_health_it_does_not_glow_and_the_swing_lands() {
            crate::register_all();
            dark_at_8(true);
        }

        #[test]
        fn r662_radiant_on_its_controller_s_own_turn_it_glows_for_the_blow_on_the_board() {
            crate::register_all();
            glows_on_own_turn(true);
        }
    }

    mod n96_my_pawn_behind_a_force_projector_r4032000 {
        use super::*;

        const FORCE_PROJECTOR: &str = "stinkyscapeplus-042";

        fn behind_the_pool(health: i32, face: &str) -> (Scenario, CardInstance) {
            let s = scenario(json!({
                "seed": format!("my-pawn-r4032000-{face}-{health}"),
                "p1": { "field": [ATTACKER], "hand": [STOCKPILE, TIMMY], "library": [GIGA, GIGA, GIGA] },
                "p2": {
                    "health": health,
                    "hand": [STOCKPILE],
                    "backrow": [
                        { "def": MY_PAWN, "lane": 1, "faceUp": false, "radiant": face == "radiant" },
                        { "def": FORCE_PROJECTOR, "lane": 2, "faceUp": true },
                    ],
                    "library": [GIGA, GIGA],
                },
            }));
            let unit = s.unit(P1, 1).unwrap_or_else(|| panic!("p1 should have an attacker in lane 1"));
            (s, unit)
        }

        #[test]
        fn r4032000_a_force_projector_that_soaks_the_blow_leaves_my_pawn_face_down() {
            crate::register_all();
            for face in ["base", "radiant"] {
                let (mut s, unit) = behind_the_pool(4, face);
                assert!(!backrow_glows(&s, 1, P2), "{face}");
                s.attack(&unit, "hero");
                s.expect_health(P2, 3);
                assert!(!any_event(&s, "trapFired"), "{face}");
                assert_eq!(s.backrow(P2, 1).and_then(|card| card.face_up), Some(false));
                let projector = s.backrow(P2, 2).expect("the projector stays");
                assert_eq!(damage_pool_left(s.state(), &projector), Some(0));
                s.expect_in_zone(&unit, "field");
            }
        }

        #[test]
        fn r4032000_a_blow_the_pool_leaves_lethal_still_fires_it() {
            crate::register_all();
            for face in ["base", "radiant"] {
                let (mut s, unit) = behind_the_pool(1, face);
                assert!(backrow_glows(&s, 1, P2), "{face}");
                s.attack(&unit, "hero");
                assert!(any_event(&s, "trapFired"), "{face}");
                assert!(
                    !events_json(&s)
                        .iter()
                        .any(|event| event["type"] == "damage" && event["sourceId"] == unit.id.as_str()),
                    "{face}: the canceled blow deals nothing"
                );
            }
        }
    }
}
