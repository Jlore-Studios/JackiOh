//! C #51 Back Breaker (SPEC §8.6 row 51, §6.1 Taunt; R3777000, issue #4665).
//! Both backrows (Radiant: the enemy's), face-down included: each zone's top card (a dormant card under
//! a pile is not on the field, R13, §3.2). Indestructible cards stay (R46). An animated card (§6.1,
//! R383) is in the unit row, not backrow (R446); a card set face-down by its Cloaked is a backrow card
//! (R3777000). Taunt (§6.1) on both faces (issue #4665) forces the enemy through it; Stack (§6.2)
//! buries the card beneath. The Death is §4.5 step 3's hook: any death (destroy,
//! Tribute §6.3, combat) fires it, a bounce or exile never. The next state check collects the marked
//! cards together (R59). Radiant's `enemy` is the opponent of the controller it died under (R89).

use jackioh_engine::effects::destroy_all;
use jackioh_engine::prelude::*;

pub const ID: &str = "classic-051";

pub fn script() -> CardScripts {
    let base = Script {
        death: Some(hook(|_ctx| vec![destroy_all(json_as(json!({ "side": "any", "rows": ["backrow"] })))])),
        ..Script::default()
    };

    let radiant = Script {
        death: Some(hook(|_ctx| vec![destroy_all(json_as(json!({ "side": "enemy", "rows": ["backrow"] })))])),
        ..Script::default()
    };

    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::*;

    use crate::scenario;
    use crate::def_ids;

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    const BACK_BREAKER: &str = "classic-051";
    const VANILLA: &str = "stand-in (1) 4/4 R12/12";
    const MENACE: &str = "core-019"; // Midrange Menace
    const HIT_JOB: &str = "core-016"; // Hit Job
    const FLOOD: &str = "core-017"; // Flood
    const COLLATERAL: &str = "core-034"; // Collateral Damage
    const THE_ROCK: &str = "core-066"; // The Rock
    const MANA_WELL: &str = "core-006"; // Mana Well
    const GOING_LONG: &str = "core-084"; // Going Long
    const SHEEPISH: &str = "core-041"; // Sheepish
    const HONEYPOT: &str = "core-060"; // Bear Honeypot
    const HEROIC_POWER: &str = "core-098"; // Heroic Power
    const LOCKDOWN: &str = "classic-084"; // Lockdown
    const IN_TOO_DEEP: &str = "classic-090"; // In Too Deep
    const TESLA: &str = "classic-005"; // Tesla
    const STOCKPILE: &str = "core-005";

    use crate::js;

    fn spare() -> Value {
        json!({ "hand": [STOCKPILE], "library": spare_library() })
    }

    fn spare_library() -> Value {
        json!([VANILLA, VANILLA])
    }

    fn with_spare(side: Value) -> Value {
        let mut out = side;
        if let (Some(fields), Some(over)) = (out.as_object_mut(), spare().as_object()) {
            for (key, value) in over {
                fields.insert(key.clone(), value.clone());
            }
        }
        out
    }

    fn backrow_ids(s: &Scenario, player: PlayerId) -> Vec<Option<String>> {
        [1, 2, 3, 4, 5].into_iter().map(|lane| s.backrow(player, lane).map(|card| card.def_id)).collect()
    }

    fn both_backrows() -> (Value, Value) {
        (
            json!([MANA_WELL, { "def": SHEEPISH, "faceUp": false }]),
            json!([GOING_LONG, { "def": HONEYPOT, "faceUp": false }]),
        )
    }

    fn hit(s: &mut Scenario, card: &str) {
        let id = s.card(card).id.clone();
        s.play(HIT_JOB, json!({ "targets": [{ "pick": "instance", "instanceId": id }] }));
    }

    mod c51_back_breaker {
        use super::*;

        mod base {
            use super::*;

            #[test]
            fn s3_2_stack_it_may_be_played_onto_an_occupied_unit_zone_the_card_beneath_dormant_r13_and_resuming_when_it_leaves() {
                let mut s = scenario(json!({
                    "p1": { "hand": [BACK_BREAKER, HIT_JOB, STOCKPILE], "field": [VANILLA], "library": spare_library(), "mana": 10 },
                    "p2": spare(),
                }));
                let breaker = s.card(BACK_BREAKER).clone();
                assert!(legal_actions(s.state(), P1).iter().map(js).any(|a| {
                    a["type"] == "play" && a["instanceId"] == breaker.id.as_str() && a["zone"]["lane"] == 1
                }));
                s.play(BACK_BREAKER, json!({ "zone": 1 }));
                assert_eq!(s.unit(P1, 1).map(|card| card.def_id), Some(BACK_BREAKER.to_string()));
                let first = js(&s.view(P1))["you"]["units"][0].clone();
                assert_eq!(first["defId"], BACK_BREAKER);
                assert_eq!(first["buried"], 1);
                hit(&mut s, BACK_BREAKER);
                s.expect_in_zone(BACK_BREAKER, "graveyard");
                assert_eq!(s.unit(P1, 1).map(|card| card.def_id), Some(VANILLA.to_string()));
            }

            #[test]
            fn s8_6_death_by_a_destroy_every_backrow_card_on_both_sides_face_down_ones_included() {
                crate::register_all();
                let (backrow, p2_backrow) = both_backrows();
                let mut s = scenario(json!({
                    "p1": { "field": [BACK_BREAKER], "backrow": backrow, "hand": [HIT_JOB, STOCKPILE], "library": spare_library() },
                    "p2": with_spare(json!({ "backrow": p2_backrow })),
                }));
                hit(&mut s, BACK_BREAKER);
                assert_eq!(backrow_ids(&s, P1), vec![None, None, None, None, None]);
                assert_eq!(backrow_ids(&s, P2), vec![None, None, None, None, None]);
                for id in [MANA_WELL, SHEEPISH] {
                    assert!(def_ids(&s.pile(P1, "graveyard")).iter().any(|card| card == id));
                }
                for id in [GOING_LONG, HONEYPOT] {
                    assert!(def_ids(&s.pile(P2, "graveyard")).iter().any(|card| card == id));
                }
            }

            /// R1081000: a Unit in a backrow zone is no backrow card (§6.1 Animated): it stays.
            #[test]
            fn r1081000_a_unit_standing_in_the_backrow_is_no_backrow_card_and_stays() {
                let mut s = scenario(json!({
                    "p1": { "field": [BACK_BREAKER], "hand": [HIT_JOB, STOCKPILE], "library": spare_library() },
                    "p2": with_spare(json!({ "field": [{ "def": VANILLA, "lane": 1 }], "backrow": [GOING_LONG] })),
                }));
                let standing = s.unit(P2, 1).expect("a Unit in lane 1").id;
                crate::stand_in_backrow(&mut s, &standing, 2);
                hit(&mut s, BACK_BREAKER);
                assert!(backrow_ids(&s, P2)[0].is_none());
                assert_eq!(s.backrow(P2, 2).map(|card| card.id), Some(standing));
            }

            /// R3777000: a card set face-down by its Cloaked (C #6) is a backrow card: it goes too.
            #[test]
            fn r3777000_a_set_cloaked_unit_is_a_backrow_card_it_destroys() {
                let mut s = scenario(json!({
                    "active": "p2",
                    "p1": { "field": [BACK_BREAKER], "hand": [HIT_JOB, STOCKPILE], "library": spare_library() },
                    "p2": { "hand": ["classic-006", STOCKPILE], "library": spare_library() },
                }));
                s.play("classic-006", json!({ "zone": 2, "row": "backrow", "faceDown": "cloaked" }));
                assert!(s.backrow(P2, 2).is_some_and(|card| card.set_as.is_some()));
                s.end_turn();
                hit(&mut s, BACK_BREAKER);
                assert!(s.backrow(P2, 2).is_none());
                assert!(def_ids(&s.pile(P2, "graveyard")).iter().any(|card| card == "classic-006"));
            }

            #[test]
            fn s4_5_a_combat_death_fires_it_too() {
                let mut s = scenario(json!({
                    "p1": with_spare(json!({ "field": [BACK_BREAKER], "backrow": [MANA_WELL] })),
                    "p2": with_spare(json!({ "field": [MENACE], "backrow": [GOING_LONG] })),
                }));
                s.attack(BACK_BREAKER, MENACE);
                s.expect_in_zone(BACK_BREAKER, "graveyard");
                assert!(backrow_ids(&s, P1)[0].is_none());
                assert!(backrow_ids(&s, P2)[0].is_none());
            }

            #[test]
            fn s6_3_a_tribute_is_a_death_tributed_for_the_rock_its_death_fires() {
                let mut s = scenario(json!({
                    "p1": { "field": [BACK_BREAKER], "backrow": [MANA_WELL], "hand": [THE_ROCK, STOCKPILE], "library": spare_library(), "mana": 10 },
                    "p2": with_spare(json!({ "backrow": [GOING_LONG] })),
                }));
                s.play(THE_ROCK, json!({ "tributes": [BACK_BREAKER] }));
                s.expect_in_zone(BACK_BREAKER, "graveyard");
                assert!(backrow_ids(&s, P1)[0].is_none());
                assert!(backrow_ids(&s, P2)[0].is_none());
            }

            #[test]
            fn r46_indestructible_backrow_cards_stay_heroic_power_lockdown_in_too_deep() {
                let mut s = scenario(json!({
                    "p1": { "field": [BACK_BREAKER], "backrow": [HEROIC_POWER, IN_TOO_DEEP], "hand": [HIT_JOB, STOCKPILE], "library": spare_library() },
                    "p2": with_spare(json!({ "backrow": [LOCKDOWN, MANA_WELL] })),
                }));
                hit(&mut s, BACK_BREAKER);
                assert_eq!(json!(backrow_ids(&s, P1)[0..2]), json!([HEROIC_POWER, IN_TOO_DEEP]));
                assert_eq!(json!(backrow_ids(&s, P2)[0..2]), json!([LOCKDOWN, null]));
            }

            #[test]
            fn r13_only_the_top_of_a_backrow_pile_is_destroyed_and_the_card_beneath_resumes() {
                crate::register_all();
                // A backrow pile (B5 E21): a Mana Well stacked onto Going Long.
                let mut s = scenario(json!({
                    "p1": { "field": [BACK_BREAKER], "hand": [HIT_JOB, STOCKPILE], "library": spare_library() },
                    "p2": with_spare(json!({ "backrow": [GOING_LONG, { "def": MANA_WELL, "stack": true }] })),
                }));
                let top = s.backrow(P2, 1).expect("p2's backrow pile should have a top");
                assert_eq!(top.def_id, MANA_WELL);
                hit(&mut s, BACK_BREAKER);
                s.expect_in_zone(&top, "graveyard");
                assert_eq!(s.backrow(P2, 1).map(|card| card.def_id), Some(GOING_LONG.to_string()));
            }

            #[test]
            fn r383_an_animated_card_stands_in_the_unit_row_and_is_spared() {
                let mut s = scenario(json!({
                    "p1": { "field": [BACK_BREAKER], "hand": [HIT_JOB, STOCKPILE], "library": spare_library() },
                    "p2": with_spare(json!({ "backrow": [TESLA, MANA_WELL] })),
                }));
                // Tesla steps into the unit row as its firing's last step would (B3.1, R383).
                let tesla = s.card(TESLA).clone();
                let mut rng = Rng::new(&s.state().seed.clone(), s.state().rng_cursor);
                let mut events: Vec<GameEvent> = Vec::new();
                let animated = {
                    let mut sink = EngineSink::new(s.state_mut(), &mut events, &mut rng);
                    animate_card(&mut sink, &tesla, Default::default())
                };
                assert!(animated);
                assert_eq!(s.unit(P2, 1).map(|card| card.def_id), Some(TESLA.to_string()));
                hit(&mut s, BACK_BREAKER);
                assert_eq!(s.unit(P2, 1).map(|card| card.def_id), Some(TESLA.to_string()));
                assert!(backrow_ids(&s, P2)[1].is_none());
            }

            #[test]
            fn s8_6_a_bounce_or_an_exile_is_no_death_nothing_fires() {
                let mut bounced = scenario(json!({
                    "p1": { "field": [BACK_BREAKER], "backrow": [MANA_WELL], "hand": [FLOOD, STOCKPILE], "library": spare_library(), "mana": 10 },
                    "p2": with_spare(json!({ "backrow": [GOING_LONG] })),
                }));
                bounced.play(FLOOD, json!({}));
                bounced.expect_in_zone(BACK_BREAKER, "hand");
                assert_eq!(backrow_ids(&bounced, P1)[0].as_deref(), Some(MANA_WELL));
                assert_eq!(backrow_ids(&bounced, P2)[0].as_deref(), Some(GOING_LONG));

                let mut exiled = scenario(json!({
                    "p1": { "backrow": [MANA_WELL], "hand": [COLLATERAL, STOCKPILE], "library": spare_library(), "mana": 10 },
                    "p2": with_spare(json!({ "field": [BACK_BREAKER], "backrow": [GOING_LONG] })),
                }));
                let breaker = exiled.card(BACK_BREAKER).id.clone();
                exiled.play(COLLATERAL, json!({ "targets": [{ "pick": "instance", "instanceId": breaker }] }));
                exiled.expect_in_zone(BACK_BREAKER, "exile");
                assert_eq!(backrow_ids(&exiled, P1)[0].as_deref(), Some(MANA_WELL));
                assert_eq!(backrow_ids(&exiled, P2)[0].as_deref(), Some(GOING_LONG));
            }

            #[test]
            fn s6_1_taunt_is_printed_on_the_base_face_so_the_enemy_must_come_through_it() {
                let mut s = scenario(json!({
                    "active": "p2",
                    "p1": { "field": [{ "def": BACK_BREAKER, "lane": 1 }, { "def": VANILLA, "lane": 2 }] },
                    "p2": { "field": [MENACE] },
                }));
                let breaker = s.card(BACK_BREAKER).clone();
                assert_eq!(breaker.position, Some(Position::Atk));
                assert!(keywords_of(s.state(), &breaker).contains(&Keyword::Taunt));
                let attacker = s.unit(P2, 1).expect("p2's attacker").id.clone();
                let ally = s.unit(P1, 2).expect("the unit behind it").id.clone();
                let offered = |s: &Scenario, target: &str| {
                    legal_actions(s.state(), P2).iter().map(js).any(|action| {
                        action["type"] == json!("attack")
                            && action["attackerId"] == json!(attacker)
                            && action["targetId"] == json!(target)
                    })
                };
                assert!(offered(&s, &breaker.id), "the attacker may hit Back Breaker");
                assert!(!offered(&s, &ally), "Taunt bars the unit behind it");
                assert!(!offered(&s, "hero-p1"), "Taunt bars the hero");
                s.expect_refused_with(|s| s.attack(attacker.as_str(), ally.as_str()), "Taunt");
            }
        }

        mod radiant {
            use super::*;

            #[test]
            fn s8_6_6_4_its_death_destroys_the_enemy_backrow_only_face_down_cards_included() {
                crate::register_all();
                let (backrow, p2_backrow) = both_backrows();
                let mut s = scenario(json!({
                    "p1": {
                        "field": [{ "def": BACK_BREAKER, "radiant": true }],
                        "backrow": backrow,
                        "hand": [HIT_JOB, STOCKPILE],
                        "library": spare_library(),
                    },
                    "p2": with_spare(json!({ "backrow": p2_backrow })),
                }));
                s.expect_stats(BACK_BREAKER, json!({ "attack": 6, "health": 4 }));
                hit(&mut s, BACK_BREAKER);
                assert_eq!(json!(backrow_ids(&s, P1)[0..2]), json!([MANA_WELL, SHEEPISH]));
                assert_eq!(backrow_ids(&s, P2), vec![None, None, None, None, None]);
            }

            #[test]
            fn r89_enemy_is_the_opponent_of_the_player_it_died_under_on_p2s_side_it_takes_p1s_backrow() {
                let mut s = scenario(json!({
                    "active": "p2",
                    "p1": with_spare(json!({ "backrow": [MANA_WELL] })),
                    "p2": {
                        "field": [{ "def": BACK_BREAKER, "radiant": true }],
                        "backrow": [GOING_LONG],
                        "hand": [HIT_JOB, STOCKPILE],
                        "library": spare_library(),
                    },
                }));
                hit(&mut s, BACK_BREAKER);
                assert!(backrow_ids(&s, P1)[0].is_none());
                assert_eq!(backrow_ids(&s, P2)[0].as_deref(), Some(GOING_LONG));
            }

            #[test]
            fn s6_1_the_radiant_face_keeps_taunt_too() {
                let mut s = scenario(json!({
                    "active": "p2",
                    "p1": { "field": [{ "def": BACK_BREAKER, "radiant": true, "lane": 1 }, { "def": VANILLA, "lane": 2 }] },
                    "p2": { "field": [MENACE] },
                }));
                let breaker = s.card(BACK_BREAKER).clone();
                assert!(breaker.radiant);
                assert_eq!(breaker.position, Some(Position::Atk));
                assert!(keywords_of(s.state(), &breaker).contains(&Keyword::Taunt));
                let attacker = s.unit(P2, 1).expect("p2's attacker").id.clone();
                let ally = s.unit(P1, 2).expect("the unit behind it").id.clone();
                let offered = |s: &Scenario, target: &str| {
                    legal_actions(s.state(), P2).iter().map(js).any(|action| {
                        action["type"] == json!("attack")
                            && action["attackerId"] == json!(attacker)
                            && action["targetId"] == json!(target)
                    })
                };
                assert!(offered(&s, &breaker.id), "the attacker may hit Back Breaker");
                assert!(!offered(&s, &ally), "Taunt bars the unit behind it");
                assert!(!offered(&s, "hero-p1"), "Taunt bars the hero");
                s.expect_refused_with(|s| s.attack(attacker.as_str(), ally.as_str()), "Taunt");
            }
        }
    }
}
