//! C #84 Lockdown (SPEC §8.6 row 84; §3.2, §6.2, §6.3, R13, R33, R46, R70, R119, R384, R1850006, R9386000).
//! A `cardPlayed` trigger Locks each zone the permanent fills. A cast by an effect counts (R70), a
//! summon that is no play does not, nor its own arrival (R119; its Crater, R1850006, Locks its own
//! zone). Face-down Trap zones lock without revealing the Trap (R33). Indestructible survives destroy
//! (R46), exile removes it. Activate (R384) Tributes it past Indestructible; the Locks stay.

use jackioh_engine::effects::lock_played_zone;
use jackioh_engine::prelude::*;

pub const ID: &str = "classic-084";

fn lock_after_play(opponent_only: bool) -> TriggerDef {
    TriggerDef::new("lock-played-zone", &[GameEventType::CardPlayed], move |ctx, event| {
        let GameEvent::CardPlayed { player, instance_id, .. } = event else {
            return vec![];
        };
        // R119: not its own arrival.
        if ctx.self_.as_ref().is_some_and(|me| me.id == *instance_id) {
            return vec![];
        }
        if opponent_only && *player == ctx.controller {
            return vec![];
        }
        vec![lock_played_zone(json_as(json!({ "event": event })))]
    })
}

fn lockdown(opponent_only: bool) -> Script {
    Script {
        triggers: vec![lock_after_play(opponent_only)],
        activations: vec![ActivationDecl {
            id: "tribute".into(),
            label: "Tribute this".into(),
            uses: ActivationUses::Count(1),
            cost: Some(ActivationCost {
                tribute_self: Some(true),
                ..ActivationCost::default()
            }),
            targets: vec![],
            modes: vec![],
            can_activate: None,
            has: None,
            run: hook(|_ctx| vec![]),
        }],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: lockdown(false),
        radiant: lockdown(true),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::effects::{CastNewArgs, cast_new};
    use crate::lock_events;
    use crate::testing::*;

    const LOCKDOWN: &str = "classic-084";
    const TOKEN_MAKER: &str = "core-015";
    const CALL_TO_ARMS: &str = "core-069";
    const MAGIC_JAMMED: &str = "core-036";
    const TIMMY: &str = "core-011";
    const GRAND_COUNTERSPELL: &str = "classic-072";

    fn spare() -> Value {
        json!({ "hand": [STOCKPILE], "library": spare_library() })
    }

    fn spare_library() -> Value {
        json!([VANILLA, VANILLA, VANILLA])
    }

    fn with_spare(side: Value) -> Value {
        let mut merged = side;
        if let (Some(into), Value::Object(extra)) = (merged.as_object_mut(), spare()) {
            for (key, value) in extra {
                into.insert(key, value);
            }
        }
        merged
    }

    fn spare_with(side: Value) -> Value {
        let mut merged = spare();
        if let (Some(into), Value::Object(extra)) = (merged.as_object_mut(), side) {
            for (key, value) in extra {
                into.insert(key, value);
            }
        }
        merged
    }

    fn locked(s: &Scenario, player: PlayerId, row: Row, lane: i32) -> bool {
        is_locked(s.state(), ZoneSlot { player, row, lane })
    }

    fn fixture(s: &mut Scenario, id: &str, type_: CardType, script: Script) -> String {
        let face = json!({ "keywords": [], "text": id });
        let def: CardDef = json_as(json!({
            "id": id,
            "index": id,
            "name": id,
            "set": "Core",
            "type": type_,
            "tags": [],
            "rarity": "Common",
            "token": false,
            "cost": 0,
            "base": face,
            "radiant": face
        }));
        s.state_mut().transient_defs.insert(id.to_string(), def);
        let mut scripts = registered_scripts();
        scripts.insert(
            id.to_string(),
            CardScripts {
                base: script.clone(),
                radiant: script,
            },
        );
        register_scripts(scripts);
        id.to_string()
    }

    mod base {
        use super::*;

        #[test]
        fn s8_6_after_a_unit_is_played_its_zone_locks_and_the_unit_stays() {
            let mut s = scenario(json!({
                "p1": { "backrow": [LOCKDOWN], "hand": [VANILLA, STOCKPILE], "library": spare_library() },
                "p2": spare()
            }));
            s.play(VANILLA, json!({ "zone": 3 }));
            assert_eq!(lock_events(&s), ["p1 units 3"]);
            assert_eq!(s.unit(P1, 3).map(|card| card.def_id), Some(VANILLA.to_string()));
        }

        #[test]
        fn s8_6_a_field_spell_s_zone_and_a_face_down_trap_s_zone_lock_too_the_other_seat_never_told_which_trap_r33() {
            let mut s = scenario(json!({
                "p1": { "backrow": [LOCKDOWN], "hand": [MANA_WELL, SHEEPISH, STOCKPILE], "library": spare_library(), "mana": 10 },
                "p2": spare()
            }));
            s.play(MANA_WELL, json!({ "zone": 2 }));
            assert_eq!(lock_events(&s), ["p1 backrow 2"]);
            s.play(SHEEPISH, json!({ "zone": 3 }));
            assert_eq!(lock_events(&s), ["p1 backrow 3"]);
            assert_eq!(s.backrow(P1, 3).map(|card| card.def_id), Some(SHEEPISH.to_string()));
            let seen = js(&s.view(P2))["events"].clone();
            let locks: Vec<Value> = seen
                .as_array()
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .filter(|event| event["type"] == json!("locked"))
                .collect();
            assert!(locks.contains(&json!({ "type": "locked", "player": "p1", "row": "backrow", "lane": 3 })));
            let trap = must(s.backrow(P1, 3), "p1's Trap");
            let text = serde_json::to_string(&seen).expect("serializable");
            assert!(!text.contains(SHEEPISH));
            assert!(!text.contains(&format!("\"{}\"", trap.id)));
        }

        #[test]
        fn s8_6_either_player_s_plays_the_opponent_s_unit_locks_its_zone_on_their_turn() {
            let mut s = scenario(json!({
                "active": "p2",
                "p1": with_spare(json!({ "backrow": [LOCKDOWN] })),
                "p2": { "hand": [VANILLA, STOCKPILE], "library": spare_library() }
            }));
            s.play(VANILLA, json!({ "zone": 4 }));
            assert!(locked(&s, P2, Row::Units, 4));
        }

        #[test]
        fn s8_6_a_spell_stands_in_no_zone_and_locks_nothing() {
            let mut s = scenario(json!({
                "p1": { "backrow": [LOCKDOWN], "hand": [STOCKPILE, TIMMY], "library": spare_library() },
                "p2": spare()
            }));
            s.play(STOCKPILE, json!({}));
            assert!(lock_events(&s).is_empty());
        }

        /// R119 its trigger does not answer its own arrival; its Crater Locks the zone once (R1850006).
        #[test]
        fn r119_lockdown_does_not_answer_its_own_arrival() {
            let mut s = scenario(json!({ "p1": { "hand": [LOCKDOWN, STOCKPILE], "library": spare_library() }, "p2": spare() }));
            s.play(LOCKDOWN, json!({ "zone": 1 }));
            assert_eq!(lock_events(&s), ["p1 backrow 1"], "its Crater alone");
            assert!(locked(&s, P1, Row::Backrow, 1));
        }

        #[test]
        fn r70_a_summon_that_is_no_play_locks_nothing_a_cry_s_token_a_recruit_a_reborn() {
            let mut s = scenario(json!({
                "p1": {
                    "backrow": [LOCKDOWN],
                    "field": [{ "def": DEFENDER, "lane": 5 }],
                    "hand": [TOKEN_MAKER, CALL_TO_ARMS, HIT_JOB, STOCKPILE],
                    "library": [TIMMY, VANILLA],
                    "mana": 20
                },
                "p2": spare()
            }));
            s.play(TOKEN_MAKER, json!({ "zone": 1 }));
            assert_eq!(lock_events(&s), ["p1 units 1"]);
            assert_eq!(s.unit(P1, 2).map(|card| card.def_id), Some("core-t-rush".to_string()));
            s.play(CALL_TO_ARMS, json!({}));
            assert_eq!(s.unit(P1, 3).map(|card| card.def_id), Some(TIMMY.to_string()));
            assert!(lock_events(&s).is_empty());
            let defender = must(s.unit(P1, 5), "the Defender");
            s.play(HIT_JOB, json!({ "targets": [{ "pick": "instance", "instanceId": defender.id }] }));
            assert_eq!(s.unit(P1, 5).map(|card| card.id), Some(defender.id.clone()));
            assert!(!locked(&s, P1, Row::Units, 5));
        }

        #[test]
        fn r70_a_cast_by_an_effect_counts_as_a_play_the_cast_unit_s_zone_locks_the_casting_spell_s_nothing() {
            let mut s = scenario(json!({
                "p1": { "backrow": [LOCKDOWN], "hand": [STOCKPILE, TIMMY], "library": spare_library() },
                "p2": spare()
            }));
            let caster = fixture(
                &mut s,
                "fx-cast-vanilla",
                CardType::Spell,
                Script {
                    cry: Some(hook(|_ctx| {
                        vec![cast_new(CastNewArgs {
                            def: VANILLA.into(),
                            radiant: None,
                            how: Default::default(),
                        })]
                    })),
                    ..Script::default()
                },
            );
            let spell = new_instance(s.state_mut(), &caster, P1, Zone::Hand { player: P1 });
            s.state_mut().players.p1.hand.push(spell.clone());
            s.play(&spell, json!({}));
            let cast = must(s.unit(P1, 1), "the cast Vanilla");
            assert_eq!(cast.def_id, VANILLA);
            assert!(s.last_events().iter().any(
                |event| matches!(event, GameEvent::CardPlayed { instance_id, .. } if *instance_id == cast.id)
            ));
            assert_eq!(lock_events(&s), ["p1 units 1"]);
        }

        /// §8.6 a countered card locks nothing: C #72 stops a Field Spell before it reaches a zone
        #[test]
        fn s8_6_a_countered_card_locks_nothing_c_n72_grand_counterspell_stops_a_field_spell_before_it_reaches_a_zone() {
            let mut s = scenario(json!({
                "p1": { "backrow": [LOCKDOWN], "hand": [MANA_WELL, STOCKPILE], "library": spare_library() },
                "p2": spare_with(json!({ "backrow": [{ "def": GRAND_COUNTERSPELL, "faceUp": false }] }))
            }));
            s.play(MANA_WELL, json!({ "zone": 3 }));
            assert!(s.last_events().iter().any(|event| matches!(event, GameEvent::Countered { .. })));
            s.expect_in_zone(MANA_WELL, "graveyard");
            assert!(lock_events(&s).is_empty());
            assert!(!locked(&s, P1, Row::Backrow, 3));
        }

        /// R13 a Lockdown dormant under a backrow pile does not act
        #[test]
        fn r13_a_lockdown_dormant_under_a_backrow_pile_does_not_act_a_play_locks_nothing() {
            let mut s = scenario(json!({
                "p1": {
                    "backrow": [LOCKDOWN, { "def": MANA_WELL, "stack": true }],
                    "hand": [VANILLA, STOCKPILE],
                    "library": spare_library()
                },
                "p2": spare()
            }));
            s.play(VANILLA, json!({ "zone": 2 }));
            assert!(lock_events(&s).is_empty());
        }

        #[test]
        fn r46_indestructible_a_destroy_leaves_it_an_exile_removes_it() {
            let mut s = scenario(json!({
                "active": "p2",
                "p1": with_spare(json!({ "backrow": [LOCKDOWN] })),
                "p2": { "hand": [MAGIC_JAMMED, COLLATERAL, STOCKPILE], "library": spare_library(), "mana": 10 }
            }));
            let lockdown = s.card(LOCKDOWN).id.clone();
            s.play(MAGIC_JAMMED, json!({ "targets": [{ "pick": "instance", "instanceId": lockdown }] }));
            s.expect_in_zone(LOCKDOWN, "field");
            let lockdown = s.card(LOCKDOWN).id.clone();
            s.play(COLLATERAL, json!({ "targets": [{ "pick": "instance", "instanceId": lockdown }] }));
            s.expect_in_zone(LOCKDOWN, "exile");
        }

        #[test]
        fn r384_activate_tribute_this_which_bypasses_indestructible_the_locks_it_made_stay() {
            let mut s = scenario(json!({
                "p1": { "backrow": [LOCKDOWN], "hand": [VANILLA, STOCKPILE], "library": spare_library() },
                "p2": spare()
            }));
            s.play(VANILLA, json!({ "zone": 2 }));
            let lockdown = s.card(LOCKDOWN).clone();
            assert!(
                legal_actions(s.state(), P1)
                    .iter()
                    .map(js)
                    .any(|action| action["type"] == json!("activate") && action["instanceId"] == json!(lockdown.id))
            );
            assert!(!legal_actions(s.state(), P2).iter().any(|action| js(action)["type"] == json!("activate")));
            s.activate(LOCKDOWN, json!({ "ability": "tribute" }));
            s.expect_in_zone(&lockdown, "graveyard");
            assert!(locked(&s, P1, Row::Units, 2));
        }
    }

    /// R3546001: a GIGA Unit fills its row's two zones, and a GIGA Field Spell its own row's.
    #[test]
    fn r9386000_a_played_giga_locks_both_zones() {
        const GIGA_FELINOR: &str = "felinorsvshumans-089";
        const LASER_DRILL: &str = "stinkyscapeplus-053";
        for radiant in [false, true] {
            for (def, zones) in [
                (GIGA_FELINOR, ["p2 units 2", "p2 units 3"]),
                (LASER_DRILL, ["p2 backrow 2", "p2 backrow 3"]),
            ] {
                let mut s = scenario(json!({
                    "active": "p2",
                    "p1": with_spare(json!({ "backrow": [card_spec(LOCKDOWN, radiant)] })),
                    "p2": { "hand": [def, STOCKPILE], "library": spare_library(), "mana": 10 }
                }));
                s.play(def, json!({ "zone": 2 }));
                assert_eq!(lock_events(&s), zones, "{def}, radiant {radiant}");
                assert_eq!(crate::locked_zones(&s), zones, "{def}, radiant {radiant}");
            }
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn s8_6_only_the_opponent_s_plays_your_own_unit_locks_nothing_theirs_locks_its_zone() {
            let mut s = scenario(json!({
                "p1": { "backrow": [card_spec(LOCKDOWN, true)], "hand": [VANILLA, STOCKPILE], "library": spare_library() },
                "p2": { "hand": [VANILLA, STOCKPILE], "library": spare_library() }
            }));
            s.play(VANILLA, json!({ "zone": 1 }));
            assert!(lock_events(&s).is_empty());
            s.end_turn();
            s.play(VANILLA, json!({ "zone": 1 }));
            assert!(locked(&s, P2, Row::Units, 1));
            assert!(!locked(&s, P1, Row::Units, 1));
        }

        #[test]
        fn r384_the_radiant_face_keeps_indestructible_and_its_activate() {
            let mut s = scenario(json!({
                "p1": { "backrow": [card_spec(LOCKDOWN, true)], "hand": [MAGIC_JAMMED, STOCKPILE], "library": spare_library() },
                "p2": spare()
            }));
            let lockdown = s.card(LOCKDOWN).id.clone();
            s.play(MAGIC_JAMMED, json!({ "targets": [{ "pick": "instance", "instanceId": lockdown }] }));
            s.expect_in_zone(LOCKDOWN, "field");
            s.activate(LOCKDOWN, json!({ "ability": "tribute" }));
            s.expect_in_zone(LOCKDOWN, "graveyard");
        }
    }
}
