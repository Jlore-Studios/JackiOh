//! C+ #27 Zephrys Zealotism (SPEC §8.7 row 27, §6.3; R29, R364, R387, R416, R1446, R11, R97, R7407000, B5 E34).
//! R29's Zephyrs scorer ranks every non-token card of every shipped set (R1446) but this one (R387) for the
//! state as this resolves, each on the face it would arrive with, ties by card id; the other hand cards go to
//! the graveyard (not a discard; a unit-token card ceases to exist, R11) and the top N distinct arrive in
//! rank order (R416), the cards its caster could play after the Replenish first (R7407000; the script before
//! #7407, `script_before_7407`, kept, R767000). Replenish (R364) raises current mana toward max, never past it: the
//! declared `mana`, all of it on the Radiant face (R10343005; both faces in `script_before_10343`).

use jackioh_engine::effects::{refresh_mana, replace_hand_with_perfect};
use jackioh_engine::prelude::*;

pub const ID: &str = "classicplus-027";

/// "Replenish your mana": every spent crystal, capped at max (R364; §9.9's handicaps). Half of `i32::MAX`:
/// `mana::refresh_some_mana` adds this to current mana before capping, so the sum must stay in range.
const ALL_MANA: i32 = i32::MAX / 2;

fn zealotism(radiant: bool, playable_first: bool, all_mana: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let mana = if all_mana { ALL_MANA } else { param(&*ctx, "mana") };
            eprintln!("DBG mana {mana} {all_mana} {:?}", ctx.sink.state.players[ctx.controller].mana);
            vec![
                replace_hand_with_perfect(json_as(json!({ "radiant": radiant, "playableFirst": playable_first }))),
                refresh_mana(json_as(json!({ "amount": mana }))),
            ]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: zealotism(false, true, false),
        radiant: zealotism(true, true, true),
    }
}

/// R767000: before #10343, all mana on both faces.
pub fn script_before_10343() -> CardScripts {
    CardScripts {
        base: zealotism(false, true, true),
        radiant: zealotism(true, true, true),
    }
}

/// R767000: through issue #7407 the hand was the ranking's top N, cards its caster could not play included.
pub fn script_before_7407() -> CardScripts {
    CardScripts {
        base: zealotism(false, false, true),
        radiant: zealotism(true, false, true),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    const ZEALOTISM: &str = "classicplus-027";
    const TIMMY: &str = "core-011";
    const COST: i32 = 5;
    const HIDDEN: &str = "hidden";

    fn side(setup: &Value, seat: &str) -> Value {
        setup.get(seat).cloned().unwrap_or_else(|| json!({}))
    }

    fn play(setup: &Value, radiant: bool) -> Scenario {
        let mut options = json!({});
        if let Some(seed) = setup.get("seed") {
            options["seed"] = seed.clone();
        }
        let mut p1 = side(setup, "p1");
        let mut hand = vec![json!(card_spec(ZEALOTISM, radiant))];
        if let Some(rest) = setup.get("p1").and_then(|p1| p1.get("hand")).and_then(Value::as_array) {
            hand.extend(rest.iter().cloned());
        }
        p1["hand"] = Value::Array(hand);
        options["p1"] = p1;
        if let Some(p2) = setup.get("p2") {
            options["p2"] = p2.clone();
        }
        let mut s = scenario(options);
        s.play(ZEALOTISM, json!({}));
        s
    }

    fn resolving_state(setup: &Value) -> GameState {
        let mana = setup
            .get("p1")
            .and_then(|p1| p1.get("mana"))
            .and_then(Value::as_i64)
            .map(|mana| mana as i32)
            .unwrap_or(COST)
            - COST;
        let mut options = setup.clone();
        let mut p1 = side(setup, "p1");
        p1["mana"] = json!(mana);
        options["p1"] = p1;
        scenario(options).state().clone()
    }

    fn ranked(setup: &Value, radiant: bool) -> Vec<subsystems::Scored> {
        let mut options = json!({ "selfDefId": ZEALOTISM });
        if radiant {
            options["radiant"] = json!(true);
        }
        subsystems::deal_perfect_hand(&resolving_state(setup), P1, json_as(options), usize::MAX)
    }

    fn playable(s: &Scenario, card: &CardInstance) -> bool {
        !jackioh_engine::play_choices::play_actions_for(s.state(), P1, card).is_empty()
    }

    fn top_ids(scored: &[subsystems::Scored], n: usize) -> Vec<String> {
        scored.iter().take(n).map(|entry| entry.def.id.clone()).collect()
    }

    fn contains_all(xs: &[String], want: &[&str]) -> bool {
        want.iter().all(|w| xs.iter().any(|x| x == w))
    }

    fn is_token(def: &CardDef) -> bool {
        def.token || def.tags.contains(&Tag::Token)
    }

    mod c_n27_zephrys_zealotism {
        use super::*;

        mod base {
            use super::*;

            #[test]
            fn r416_each_other_card_goes_to_your_graveyard_not_a_discard_and_as_many_cards_arrive() {
                crate::register_all();
                let setup = json!({ "p1": { "hand": [SPELL, MENACE, TIMMY] } });
                let mut s = play(&setup, false);
                assert_eq!(s.hand(P1).len(), 3);
                for old in [SPELL, MENACE, TIMMY] {
                    s.expect_in_zone(old, "graveyard");
                }
                assert!(!s.events().iter().any(|event| matches!(event, GameEvent::Discarded { .. })));
                let entered: Vec<String> = collect_events!(s.events(), GameEvent::EnteredGraveyard { def_id, .. } => def_id.clone());
                assert!(contains_all(&entered, &[SPELL, MENACE, TIMMY]));
                s.expect_in_zone(ZEALOTISM, "graveyard");
            }

            #[test]
            fn r416_the_new_hand_is_the_scorer_s_top_distinct_picks_in_rank_order_for_the_state_as_it_resolves() {
                crate::register_all();
                let setup = json!({ "p1": { "hand": [SPELL, MENACE, TIMMY] } });
                let s = play(&setup, false);
                assert_eq!(def_ids(&s.hand(P1)), top_ids(&ranked(&setup, false), 3));
                let distinct: IndexSet<String> = def_ids(&s.hand(P1)).into_iter().collect();
                assert_eq!(distinct.len(), 3);
            }

            #[test]
            fn r387_r1446_every_card_from_a_set_that_ships_never_a_token_never_zephrys_zealotism_itself() {
                crate::register_all();
                let s = play(
                    &json!({ "p1": { "hand": [SPELL, MENACE, TIMMY, SPELL, MENACE, TIMMY, SPELL, MENACE, TIMMY] } }),
                    false,
                );
                assert_eq!(s.hand(P1).len(), 9);
                for card in s.hand(P1) {
                    let ranking = subsystems::rank_perfect_hand(
                        s.state(),
                        P1,
                        json_as(json!({ "selfDefId": ZEALOTISM })),
                    );
                    let entry = ranking
                        .iter()
                        .find(|scored| scored.def.id == card.def_id)
                        .expect("the arrived card is in the ranking");
                    assert!(SHIPPED_SETS.contains(&entry.def.set));
                    assert!(!is_token(&entry.def));
                    assert_ne!(card.def_id, ZEALOTISM);
                }
                let mut pool: Vec<String> =
                    ranked(&json!({}), false).iter().map(|scored| scored.def.id.clone()).collect();
                pool.sort();
                let mut expected: Vec<String> = crate::CATALOG
                    .values()
                    .filter(|def| !is_token(def) && !jackioh_engine::catalog::made_by_a_rule(def) && SHIPPED_SETS.contains(&def.set) && def.id != ZEALOTISM)
                    .map(|def| def.id.clone())
                    .collect();
                expected.sort();
                assert_eq!(pool, expected);
                assert!(pool.contains(&"core-097".to_string()));
                for set in SHIPPED_SETS {
                    assert!(
                        pool.iter().any(|id| crate::card_def(id).set == set),
                        "{set} is in the pool"
                    );
                }
            }

            #[test]
            fn r1446_every_candidate_scores_on_both_faces_without_a_panic() {
                crate::register_all();
                let _preview = preview_every_set();
                let candidates = subsystems::perfect_pool(None, Some(ZEALOTISM)).len();
                let lethal = json!({ "p1": { "hand": [SPELL, MENACE], "mana": 9 }, "p2": { "health": 4 } });
                let pressed = json!({ "p1": { "hand": [SPELL], "health": 5 }, "p2": { "field": [TIMMY] } });
                for setup in [&lethal, &pressed] {
                    for radiant in [false, true] {
                        assert_eq!(ranked(setup, radiant).len(), candidates);
                    }
                }
            }

            #[test]
            fn r29_a_card_that_enables_lethal_ranks_first_when_lethal_exists() {
                crate::register_all();
                // p2 at 4: a 4-attack Charge body, played with the 4 mana left after this card's, is lethal.
                let setup = json!({ "p1": { "hand": [SPELL, MENACE], "mana": 9 }, "p2": { "health": 4 } });
                let ranking = ranked(&setup, false);
                let top = ranking.first().expect("a ranking");
                assert!(matches!(top.priority, subsystems::ScorePriority::Lethal));
                let s = play(&setup, false);
                assert_eq!(def_ids(&s.hand(P1))[0], top.def.id);
                assert!(
                    ranked(&json!({ "p1": { "hand": [SPELL, MENACE], "mana": 9 } }), false)
                        .iter()
                        .all(|scored| !matches!(scored.priority, subsystems::ScorePriority::Lethal))
                );
            }

            #[test]
            fn r1446_a_core_card_that_enables_lethal_ranks_with_them_45_deft_duelist() {
                crate::register_all();
                // p2 at 4 with 4 mana left after this card's: #45 Deft Duelist (Core 4/3 Charge for 2) is lethal; the
                // pool reaches Core since R1446. Every card dealt is lethal while there is one to deal.
                const DEFT_DUELIST: &str = "core-045";
                let setup =
                    json!({ "p1": { "hand": [SPELL, MENACE, SPELL], "mana": 9 }, "p2": { "health": 4 } });
                let duelist = ranked(&setup, false)
                    .into_iter()
                    .find(|scored| scored.def.id == DEFT_DUELIST)
                    .expect("#45 is in the pool");
                assert_eq!(duelist.def.set, SetName::Core);
                assert!(matches!(duelist.priority, subsystems::ScorePriority::Lethal));
                let lethal: Vec<String> = ranked(&setup, false)
                    .into_iter()
                    .filter(|scored| matches!(scored.priority, subsystems::ScorePriority::Lethal))
                    .map(|scored| scored.def.id)
                    .collect();
                assert!(def_ids(&play(&setup, false).hand(P1)).iter().all(|dealt| lethal.contains(dealt)));
            }

            #[test]
            fn s10_7_the_same_state_always_gives_the_same_hand_whatever_the_seed_and_draws_nothing() {
                crate::register_all();
                let setup = json!({ "p1": { "hand": [SPELL, MENACE, TIMMY], "field": [MENACE] }, "p2": { "field": [TIMMY] } });
                let mut seeded_a = setup.clone();
                seeded_a["seed"] = json!("zealotism-a");
                let mut seeded_b = setup.clone();
                seeded_b["seed"] = json!("zealotism-b");
                let a = play(&seeded_a, false);
                let b = play(&seeded_b, false);
                assert_eq!(def_ids(&a.hand(P1)), def_ids(&b.hand(P1)));
                let mut options = setup.clone();
                options["p1"]["hand"] = json!([ZEALOTISM, SPELL, MENACE, TIMMY]);
                let mut before = scenario(options);
                let cursor = before.state().rng_cursor;
                before.play(ZEALOTISM, json!({}));
                assert_eq!(before.state().rng_cursor, cursor);
            }

            #[test]
            fn r7407000_every_card_dealt_is_one_its_caster_can_play_after_the_replenish() {
                crate::register_all();
                let setup = json!({ "p1": { "hand": [SPELL, MENACE, TIMMY] } });
                let s = play(&setup, false);
                assert_eq!(s.hand(P1).len(), 3);
                for card in s.hand(P1) {
                    assert!(playable(&s, &card), "{} is playable", card.def_id);
                }
            }

            /// Before it resolves, p2 is promised the ranking's top cards for that very position, dead cards and all.
            #[test]
            fn r7407000_r767000_the_kept_script_deals_the_ranking_as_it_stands() {
                const HELD: usize = 3;
                let kept = crate::scripts::classic_plus::c027_zephrys_zealotism::script_before_7407();
                let deals = kept.base.cry.clone().expect("the kept Cry");
                let beside_its_ranking = Script {
                    cry: Some(hook(move |ctx| {
                        let options = json_as(json!({ "selfDefId": ZEALOTISM }));
                        let ranking = subsystems::rank_perfect_hand(&*ctx.state, ctx.controller, options);
                        let mut effects = deals(ctx);
                        effects.extend(top_ids(&ranking, HELD).into_iter().map(|id| {
                            jackioh_engine::effects::add_to_hand(json_as(json!({ "defId": id, "player": "enemy" })))
                        }));
                        effects
                    })),
                    ..kept.base.clone()
                };
                let scripts = CardScripts { base: beside_its_ranking, radiant: kept.radiant };
                crate::under_kept(ZEALOTISM, scripts, || {
                    let s = play(&json!({ "p1": { "hand": [SPELL, MENACE, TIMMY] } }), false);
                    let ranked = def_ids(&s.hand(P2));
                    assert_eq!(def_ids(&s.hand(P1)), ranked[ranked.len() - HELD..]);
                });
            }

            #[test]
            fn r416_with_only_this_card_in_hand_nothing_arrives_and_the_replenish_still_happens() {
                crate::register_all();
                let mut s = play(&json!({ "p1": { "hand": [] } }), false);
                assert_eq!(s.hand(P1).len(), 0);
                s.expect_mana(P1, 3);
            }

            #[test]
            fn r11_a_unit_token_card_in_the_replaced_hand_ceases_to_exist() {
                let mut s = scenario(json!({ "p1": { "hand": [ZEALOTISM, RUSH_TOKEN, SPELL] } }));
                let token = s.card(RUSH_TOKEN).id.clone();
                s.play(ZEALOTISM, json!({}));
                assert_eq!(s.hand(P1).len(), 2);
                s.expect_in_zone(&token, "gone");
                let graveyard = def_ids(&s.pile(P1, "graveyard"));
                assert!(!graveyard.iter().any(|id| id == RUSH_TOKEN));
                assert!(graveyard.iter().any(|id| id == SPELL));
            }

            #[test]
            fn r364_r10343005_the_replenish_gives_back_3_and_the_radiant_one_all_of_max_mana() {
                fn left(radiant: bool) -> [i32; 3] {
                    [5, 6, 9].map(|mana| {
                        let s = play(&json!({ "p1": { "hand": [SPELL], "mana": mana } }), radiant);
                        s.state().players[P1].mana.current
                    })
                }
                crate::register_all();
                // 0, 1 and 4 left once it is paid for; never past the max of 5.
                assert_eq!((left(false), left(true)), ([3, 4, 5], [5, 5, 5]));
                let kept = crate::scripts::classic_plus::c027_zephrys_zealotism::script_before_10343();
                crate::under_kept(ZEALOTISM, kept, || {
                    assert_eq!((left(false), left(true)), ([5, 5, 5], [5, 5, 5]), "R767000");
                });
            }

            #[test]
            fn r364_and_never_past_max_a_player_still_above_max_after_paying_gains_nothing() {
                crate::register_all();
                // A unit on the field keeps the turn alive (§2.5).
                let mut s = play(&json!({ "p1": { "hand": [SPELL], "field": [MENACE], "mana": 11 } }), false);
                s.expect_mana(P1, 6);
                let changes = s
                    .events()
                    .iter()
                    .filter(|event| matches!(event, GameEvent::ManaChanged { .. }))
                    .count();
                assert_eq!(changes, 1);
            }

            #[test]
            fn r97_the_replaced_cards_are_public_in_the_graveyard_the_new_cards_are_hidden_from_the_opponent() {
                crate::register_all();
                let s = play(&json!({ "p1": { "hand": [SPELL, MENACE] } }), false);
                let theirs = s.view(P2);
                let added: Vec<&GameEvent> = theirs
                    .events
                    .iter()
                    .filter(|event| matches!(event, GameEvent::AddedToHand { .. }))
                    .collect();
                assert_eq!(added.len(), 2);
                for event in added {
                    if let GameEvent::AddedToHand { def_id, instance_id, .. } = event {
                        assert_eq!(def_id, HIDDEN);
                        assert_eq!(instance_id, HIDDEN);
                    }
                }
                let graveyard: Vec<String> = theirs.opponent.graveyard.iter().map(|card| card.def_id.clone()).collect();
                assert!(contains_all(&graveyard, &[SPELL, MENACE]));
                let text = serde_json::to_string(&theirs).unwrap();
                for card in s.hand(P1) {
                    assert!(!text.contains(&card.id));
                    assert!(!text.contains(&card.def_id));
                }
            }

            #[test]
            fn s9_3_the_state_survives_json_and_the_play_replays_to_the_same_hash() {
                let s = scenario(json!({ "p1": { "hand": [ZEALOTISM, SPELL, MENACE] }, "p2": { "field": [TIMMY] } }));
                let thawed: GameState =
                    serde_json::from_str(&serde_json::to_string(s.state()).unwrap()).unwrap();
                let action: Action = json_as(json!({
                    "type": "play",
                    "instanceId": s.card(ZEALOTISM).id,
                    "playerId": "p1",
                    "nonce": "zealotism-replay",
                }));
                let live = reduce(s.state(), &action);
                let again = reduce(&thawed, &action);
                assert!(live.error.is_none());
                assert_eq!(hash_state(&again.state), hash_state(&live.state));
                assert_eq!(again.events, live.events);
            }
        }

        mod radiant {
            use super::*;

            #[test]
            fn r416_the_perfect_radiant_hand_ranked_on_the_radiant_faces_and_the_new_cards_arrive_radiant() {
                crate::register_all();
                let setup = json!({ "p1": { "hand": [SPELL, MENACE, TIMMY] } });
                let mut s = play(&setup, true);
                assert_eq!(def_ids(&s.hand(P1)), top_ids(&ranked(&setup, true), 3));
                assert!(s.hand(P1).iter().all(|card| card.radiant));
                s.expect_mana(P1, 5);
            }

            #[test]
            fn r7407000_every_radiant_card_dealt_is_one_its_caster_can_play_after_the_replenish() {
                crate::register_all();
                let s = play(&json!({ "p1": { "hand": [SPELL, MENACE, TIMMY] } }), true);
                assert_eq!(s.hand(P1).len(), 3);
                for card in s.hand(P1) {
                    assert!(card.radiant && playable(&s, &card), "{} is a playable Radiant card", card.def_id);
                }
            }

            #[test]
            fn r1446_the_radiant_face_draws_on_every_set_that_ships_too() {
                crate::register_all();
                let s = play(&json!({ "p1": { "hand": [SPELL, MENACE] } }), true);
                for card in s.hand(P1) {
                    assert!(card.radiant);
                    assert!(SHIPPED_SETS.contains(&crate::card_def(&card.def_id).set));
                }
                let pool = ranked(&json!({}), true);
                for set in SHIPPED_SETS {
                    assert!(pool.iter().any(|scored| scored.def.set == set), "{set} is in the Radiant pool");
                }
            }
        }
    }
}
