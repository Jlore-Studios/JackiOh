//! C #4 Palantir (SPEC §8.6 row 4; R457, R466, R97, R386, R2476000, R7203003, R767000).
//! The Aura is a draw limit (§2.4) on the opponent every turn: a draw past it does not happen (no
//! move, no fatigue, no cast on draw), and the lowest of several holds. The steal answers their announce
//! (§10.5 step 3a) as a Counter (§6.3, R448): canceled before it moves, it goes to your hand as
//! yours (§3.2, R12; a full hand burns it, R317), then you cast it (R831001, R70: a play, answered
//! too), every choice random and each target aimed your way (R452, R656). It answers the (1) Cost Spells
//! (R7203003; (2) from R3139000 to #7203) by their own cost out of play (R65: an X Spell is 0, R396), Books or not. The base face
//! Tributes itself unasked, then counters; not a Trap, it answers after the traps the announce woke
//! (§10.3), the play waiting on `state.work` (R113). The Radiant face counts steals in `memory.stolen`.
//! `script_v0_5_11o` keeps the (1) Cost answer and `script_before_7203` the (2) Cost one for replays (R767000).

use jackioh_engine::effects::{cast, counter_play, remember, sacrifice};
use jackioh_engine::prelude::*;

pub const ID: &str = "classic-004";

const STOLEN: &str = "stolen";

/// R7203003: a card's own cost out of play (R65).
const STOLEN_COST: i32 = 1;

/// R3139000: `script_before_7203`'s.
const STOLEN_COST_BEFORE_7203: i32 = 2;

/// `script_v0_5_11o`'s.
const STOLEN_COST_V0_5_11O: i32 = 1;

fn answered(ctx: &EffectContext<'_>, event: &GameEvent, stolen_cost: i32) -> Option<String> {
    let GameEvent::CardAnnounced { player, instance_id, card_type, .. } = event else {
        return None;
    };
    if *player == ctx.controller || *card_type != CardType::Spell {
        return None;
    }
    let cost = find_instance(&*ctx.state, instance_id).and_then(|card| own_cost(&*ctx.state, card));
    if cost != Some(stolen_cost) {
        return None;
    }
    Some(instance_id.clone())
}

fn draw_limit() -> DrawLimitHook {
    read_hook(|args| {
        vec![DrawLimit {
            player: DrawLimitPlayer::Enemy,
            count: param(&args, "drawLimit"),
        }]
    })
}

/// Countered into your hand, then cast by you (R831001, R452, R656).
fn steal_and_cast(spell: &str) -> Vec<Effect> {
    let card = json!({ "of": "instance", "instanceId": spell });
    vec![
        counter_play(json_as(json!({ "to": "thief", "target": card.clone() }))),
        cast(json_as(json!({ "target": card, "random": true, "targetEnemies": true }))),
    ]
}

fn steal_one(stolen_cost: i32) -> TriggerDef {
    TriggerDef::new("palantir-steal", &[GameEventType::CardAnnounced], move |ctx, event| {
        let Some(spell) = answered(ctx, event, stolen_cost) else {
            return vec![];
        };
        let mut effects = vec![sacrifice(json_as(json!({ "target": { "of": "self" } })))];
        effects.extend(steal_and_cast(&spell));
        effects
    })
    .with_when(move |ctx, event| answered(ctx, event, stolen_cost).is_some())
}

fn stolen_in(stored: Option<&Value>) -> i32 {
    stored.and_then(Value::as_f64).map_or(0, |n| n as i32)
}

/// R2476000: the Radiant count, on the field only (R78 resets it as it leaves), its threshold as the face
/// prints it now (R386). Each steal was public; the base face counts nothing.
fn preview() -> PreviewHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        if ctx.zone != ConditionZone::Field {
            return vec![];
        }
        let label = format!("Once it has stolen {}", param(&ctx, "threshold"));
        vec![count_preview(&label, stolen_in(ctx.self_.memory.get(STOLEN)))]
    })
}

fn steal_some(stolen_cost: i32) -> TriggerDef {
    TriggerDef::new("palantir-spells", &[GameEventType::CardAnnounced], move |ctx, event| {
        let Some(spell) = answered(ctx, event, stolen_cost) else {
            return vec![];
        };
        let total = stolen_in(recalled(ctx, STOLEN).as_ref()) + 1;
        let mut effects = steal_and_cast(&spell);
        effects.push(remember(json_as(json!({ "key": STOLEN, "value": total }))));
        if total >= param(&*ctx, "threshold") {
            effects.push(sacrifice(json_as(json!({ "target": { "of": "self" } }))));
        }
        effects
    })
    .with_when(move |ctx, event| answered(ctx, event, stolen_cost).is_some())
}

fn palantir(stolen_cost: i32) -> CardScripts {
    let limit = draw_limit();
    let base = Script {
        draw_limit: Some(limit.clone()),
        triggers: vec![steal_one(stolen_cost)],
        ..Script::default()
    };

    let radiant = Script {
        draw_limit: Some(limit),
        triggers: vec![steal_some(stolen_cost)],
        preview: Some(preview()),
        ..Script::default()
    };

    CardScripts { base, radiant }
}

pub fn script() -> CardScripts {
    palantir(STOLEN_COST)
}

/// R767000: the (2) Cost answer from R3139000 until #7203.
pub fn script_before_7203() -> CardScripts {
    palantir(STOLEN_COST_BEFORE_7203)
}

/// R767000: v0.5.11r's and earlier replays fold under this (`KEPT_SCRIPTS`).
pub fn script_v0_5_11o() -> CardScripts {
    palantir(STOLEN_COST_V0_5_11O)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const PALANTIR: &str = "classic-004";
    const BOOK: &str = "classic-024";
    const FLAME: &str = "classic-016"; // Book of Flame: a targeted Spell
    const CURSE: &str = "meditative-028-1"; // Ancient Curse: cast on draw
    const REPLENISH: &str = "core-010";
    const DIVIDEND: &str = "core-024";
    const VANILLA: &str = "core-008";
    const TIMMY: &str = "core-011";
    const TWINSPELL: &str = "core-079"; // Twinspell: a Field Spell
    const CALL: &str = "core-069";
    const COUNTERSPELL: &str = "classic-017";
    const GAMBIT: &str = "classic-052"; // Final Gambit: draws 3 at a lethal hit

    const DECK: [&str; 6] = [VANILLA, VANILLA, VANILLA, VANILLA, VANILLA, VANILLA];

    fn setup(p1: Value, p2: Value, radiant_face: bool) -> Scenario {
        scenario(json!({
            "active": "p2",
            "p1": merged(
                json!({
                    "hand": [TIMMY],
                    "backrow": [{ "def": PALANTIR, "radiant": radiant_face, "faceUp": true, "lane": 1 }],
                    "library": DECK,
                }),
                p1,
            ),
            "p2": merged(json!({ "hand": [dear(BOOK), dear(STOCKPILE), VANILLA], "library": DECK }), p2),
        }))
    }

    /// R7203003: a (1) Cost Spell as printed, its own cost out of play (R65).
    fn dear(def: &str) -> Value {
        json!({ "def": def })
    }

    /// A (1) Cost Spell made (2) by a `costMod` of 1: no longer answered since #7203.
    fn dearer(def: &str) -> Value {
        json!({ "def": def, "costMod": 1 })
    }

    fn draws_by(events: &[GameEvent], player: PlayerId) -> usize {
        events
            .iter()
            .filter(|event| matches!(event, GameEvent::Drawn { player: drawer, .. } if *drawer == player))
            .count()
    }

    fn stolen(s: &Scenario, palantir: &CardInstance) -> Option<Value> {
        s.card(palantir).memory.get("stolen").cloned()
    }

    fn in_your_graveyard(s: &Scenario, card: &CardInstance) -> bool {
        matches_object(&js(&s.card(&card.id).zone), &json!({ "z": "graveyard", "player": "p1" }))
            && s.card(&card.id).owner == P1
    }

    mod c_n4_palantir {
        use super::*;

        #[test]
        fn both_faces_set_a_draw_limit_on_the_opponent() {
            crate::register_all();
            assert_eq!(ID, PALANTIR);
            let scripts = script();
            assert!(scripts.base.draw_limit.is_some());
            assert!(scripts.radiant.draw_limit.is_some());
        }

        mod the_aura_both_faces {
            use super::*;

            #[test]
            fn s2_4_the_opponent_s_draws_beyond_1_in_a_turn_do_not_happen_at_all() {
                crate::register_all();
                let mut s = setup(json!({}), json!({ "hand": [dearer(STOCKPILE), VANILLA] }), false);

                s.play(STOCKPILE, json!({}));

                assert_eq!(draws_by(s.last_events(), P2), 1);
                assert_eq!(s.pile(P2, "library").len(), DECK.len() - 1);
                assert_eq!(s.last_count("drawLimited"), 1);
                assert_eq!(s.last_count("fatigue"), 0);
            }

            #[test]
            fn s2_4_the_start_of_turn_draw_counts_after_it_every_other_draw_that_turn_is_stopped() {
                let mut s = scenario(json!({
                    "p1": { "hand": [TIMMY], "backrow": [{ "def": PALANTIR, "faceUp": true }], "library": [VANILLA, VANILLA] },
                    "p2": { "hand": [dearer(STOCKPILE), VANILLA], "library": DECK },
                }));

                s.end_turn();
                assert_eq!(s.state().active, P2);
                assert_eq!(draws_by(s.last_events(), P2), 1);
                s.play(STOCKPILE, json!({}));

                assert_eq!(draws_by(s.last_events(), P2), 0);
                assert_eq!(s.last_count("drawLimited"), 2);
            }

            #[test]
            fn s2_4_a_stopped_draw_casts_nothing_a_cast_on_draw_card_stays_in_the_deck() {
                crate::register_all();
                let mut s = setup(
                    json!({}),
                    json!({ "hand": [dearer(STOCKPILE), VANILLA], "library": [VANILLA, { "def": HINDER, "radiant": true }, VANILLA] }),
                    false,
                );
                let hinder = s.card(HINDER).clone();

                s.play(STOCKPILE, json!({}));

                s.expect_in_zone(&hinder, "library");
                assert_eq!(s.state().players.p1.mana.next_turn_mod, 0);
            }

            #[test]
            fn s2_4_a_stopped_draw_from_an_empty_deck_deals_no_fatigue() {
                crate::register_all();
                let mut s = setup(json!({}), json!({ "hand": [dearer(STOCKPILE), VANILLA], "library": [VANILLA] }), false);

                s.play(STOCKPILE, json!({}));

                assert_eq!(draws_by(s.last_events(), P2), 1);
                assert_eq!(s.last_count("fatigue"), 0);
                s.expect_health(P2, 32);
            }

            #[test]
            fn s2_4_it_holds_on_its_controller_s_turn_too_the_opponent_s_off_turn_draw_counts_and_a_second_is_stopped() {
                crate::register_all();
                // p1's Book of Flame would take p2 to 0, so p2's C #52 reveals on p1's turn and draws 3:
                // only the first draw is within the limit.
                let mut s = scenario(json!({
                    "p1": {
                        "hand": [FLAME, TIMMY],
                        "backrow": [{ "def": PALANTIR, "faceUp": true, "lane": 1 }],
                        "library": [VANILLA],
                    },
                    "p2": {
                        "hand": [VANILLA],
                        "backrow": [{ "def": GAMBIT, "faceUp": false, "lane": 2 }],
                        "library": [VANILLA, VANILLA, VANILLA],
                        "health": 3,
                    },
                }));

                s.play(FLAME, json!({ "targets": [{ "pick": "hero", "player": "p2" }] }));

                assert_eq!(s.state().active, P1);
                assert_eq!(draws_by(s.events(), P2), 1);
                assert_eq!(s.last_count("drawLimited"), 2);
                assert_eq!(s.pile(P2, "library").len(), 2);
            }

            #[test]
            fn its_controller_s_own_draws_are_not_limited() {
                let mut s = scenario(json!({
                    "p1": { "hand": [STOCKPILE, TIMMY], "backrow": [{ "def": PALANTIR, "faceUp": true }], "library": [VANILLA, VANILLA, VANILLA] },
                    "p2": { "hand": [VANILLA] },
                }));

                s.play(STOCKPILE, json!({}));

                assert_eq!(draws_by(s.last_events(), P1), 2);
            }

            #[test]
            fn s2_4_with_another_limit_the_lowest_holds() {
                crate::register_all();
                let mut s = setup(
                    json!({ "backrow": [
                        { "def": PALANTIR, "faceUp": true, "lane": 1 },
                        { "def": PALANTIR, "faceUp": true, "lane": 2 },
                    ] }),
                    json!({ "hand": [dearer(STOCKPILE), VANILLA] }),
                    false,
                );
                let Some(lenient) = s.backrow(P1, 2) else {
                    panic!("fixture");
                };
                step_param(s.card_mut(&lenient.id), "drawLimit", 1);

                s.play(STOCKPILE, json!({}));

                assert_eq!(draws_by(s.last_events(), P2), 1);
            }

            #[test]
            fn r386_a_degrade_of_the_limit_lets_the_opponent_draw_2_a_turn() {
                crate::register_all();
                let mut s = setup(json!({}), json!({ "hand": [dearer(STOCKPILE), VANILLA] }), false);
                step_param(s.card_mut(PALANTIR), "drawLimit", 1);

                s.play(STOCKPILE, json!({}));

                assert_eq!(draws_by(s.last_events(), P2), 2);
            }

            #[test]
            fn r386_an_upgrade_never_takes_the_limit_below_1() {
                crate::register_all();
                let mut s = setup(json!({}), json!({ "hand": [dearer(STOCKPILE), VANILLA] }), false);
                step_param(s.card_mut(PALANTIR), "drawLimit", -1);

                s.play(STOCKPILE, json!({}));

                assert_eq!(draws_by(s.last_events(), P2), 1);
            }

            #[test]
            fn the_limit_is_lifted_when_palantir_leaves_the_field() {
                crate::register_all();
                let mut s = setup(json!({}), json!({}), false);
                s.play(BOOK, json!({}));
                s.play(STOCKPILE, json!({}));

                assert_eq!(draws_by(s.last_events(), P2), 2);
            }
        }

        mod base_the_steal {
            use super::*;

            #[test]
            fn r448_r831001_r7203003_the_opponent_s_1_cost_spell_opens_no_prompt_it_is_countered_and_you_cast_it() {
                crate::register_all();
                let mut s = setup(json!({}), json!({}), false);
                let stockpile = s.card(STOCKPILE).clone();
                let palantir = s.card(PALANTIR).clone();

                s.play(&stockpile, json!({}));

                assert!(s.state().pending.is_none());
                assert_eq!(s.count("promptOpened"), 0);
                s.expect_in_zone(&palantir, "graveyard");
                assert_eq!(s.count("countered"), 1);
                assert_eq!(s.state().players.p2.turn_log.cards_played, 0);
                assert_eq!(draws_by(s.events(), P2), 0);
                assert_eq!(draws_by(s.events(), P1), 2);
                s.expect_health(P1, 32);
                s.expect_mana(P2, 3);
                assert!(s.events().iter().any(|event| matches!(
                    event,
                    GameEvent::CardPlayed { player: P1, instance_id, .. } if *instance_id == stockpile.id
                )));
                assert!(in_your_graveyard(&s, &stockpile));
            }

            #[test]
            fn r831001_r7203003_a_book_is_stolen_as_any_1_cost_spell_and_you_draw_its_3() {
                crate::register_all();
                let mut s = setup(json!({}), json!({}), false);
                let book = s.card(BOOK).clone();
                // It draws 2 or 3: both ends at 3.
                set_param(s.card_mut(book.id.as_str()), "least", 3);

                s.play(&book, json!({}));

                assert_eq!(draws_by(s.events(), P1), 3);
                assert_eq!(draws_by(s.events(), P2), 0);
                assert!(in_your_graveyard(&s, &book));
            }

            #[test]
            fn r831001_r656_r3139000_a_stolen_damage_spell_is_aimed_at_your_opponent() {
                crate::register_all();
                let mut s = setup(json!({}), json!({ "hand": [dear(FLAME), VANILLA] }), false);

                // They aim it at your hero; stolen, it is yours, aimed at their side (R656).
                s.play(FLAME, json!({ "targets": [{ "pick": "hero", "player": "p1" }] }));

                s.expect_health(P1, 30);
                s.expect_health(P2, 26);
            }

            #[test]
            fn r65_r396_r7203003_a_0_cost_spell_an_x_spell_and_a_2_cost_spell_are_not_stolen() {
                crate::register_all();
                let hand = json!([REPLENISH, DIVIDEND, dearer(STOCKPILE), VANILLA]);
                let mut s = setup(json!({}), json!({ "hand": hand, "mana": 9 }), false);
                let palantir = s.card(PALANTIR).clone();

                s.play(REPLENISH, json!({}));
                s.play(DIVIDEND, json!({ "x": 1, "modes": ["mana"] }));
                s.play(STOCKPILE, json!({}));

                s.expect_in_zone(&palantir, "field");
                assert_eq!(s.count("countered"), 0);
                assert!(s.state().pending.is_none());
            }

            #[test]
            fn r317_with_a_full_hand_the_stolen_spell_burns_into_your_graveyard_and_you_still_cast_it() {
                crate::register_all();
                let ten = vec![VANILLA; 10];
                let mut s = setup(json!({ "hand": ten }), json!({}), false);
                let stockpile = s.card(STOCKPILE).clone();

                s.play(&stockpile, json!({}));

                assert_eq!(s.hand(P1).len(), 10);
                assert!(in_your_graveyard(&s, &stockpile));
                s.expect_health(P1, 32);
            }

            #[test]
            fn r97_the_stolen_spell_is_cast_in_the_open_and_both_seats_read_it_in_your_graveyard() {
                crate::register_all();
                let mut s = setup(json!({}), json!({}), false);
                let book = s.card(BOOK).clone();

                s.play(&book, json!({}));

                for viewer in [P1, P2] {
                    let graveyard = if viewer == P1 {
                        js(&s.view(viewer))["you"]["graveyard"].clone()
                    } else {
                        js(&s.view(viewer))["opponent"]["graveyard"].clone()
                    };
                    assert!(graveyard.to_string().contains(BOOK), "{viewer:?}");
                }
            }

            #[test]
            fn s9_3_the_stolen_play_replays_from_the_log_the_same_actions_on_the_starting_state_reach_the_same_state() {
                crate::register_all();
                let mut s = setup(json!({}), json!({}), false);
                let start: GameState = serde_json::from_value(js(s.state())).expect("the state round-trips");
                let book = s.card(BOOK).clone();

                s.play(&book, json!({}));

                let played = reduce(
                    &start,
                    &json_as::<Action>(json!({ "type": "play", "playerId": "p2", "instanceId": book.id, "nonce": "replay-1" })),
                );
                assert!(played.error.is_none());
                assert!(played.state.pending.is_none());
                assert_eq!(hash_state(&played.state), hash_state(s.state()));
            }

            #[test]
            fn s9_3_the_resolved_steal_survives_a_json_round_trip_with_the_spell_in_your_graveyard() {
                crate::register_all();
                let mut s = setup(json!({}), json!({}), false);
                let book = s.card(BOOK).clone();
                s.play(&book, json!({}));
                let done = s.state().clone();
                let revived: GameState = serde_json::from_value(js(&done)).expect("the state round-trips");
                assert_eq!(revived, done);
                assert!(revived.pending.is_none());
                assert!(revived.players.p1.graveyard.iter().any(|card| card.id == book.id));
            }

            /// R7203003; Palantir stays.
            #[test]
            fn r7203003_a_2_cost_spell_is_no_longer_stolen_it_resolves_for_its_player() {
                crate::register_all();
                let mut s = setup(json!({}), json!({ "hand": [dearer(STOCKPILE), dearer(BOOK), VANILLA] }), false);
                let palantir = s.card(PALANTIR).clone();

                s.play(STOCKPILE, json!({}));
                s.play(BOOK, json!({}));

                s.expect_in_zone(&palantir, "field");
                assert_eq!(s.count("countered"), 0);
                assert!(s.state().pending.is_none());
                assert_eq!(draws_by(s.events(), P1), 0);
                assert!(draws_by(s.events(), P2) >= 1);
            }

            #[test]
            fn r7203003_a_spell_printed_at_2_is_not_stolen_and_its_recruits_are_its_players() {
                crate::register_all();
                let mut s = setup(json!({}), json!({ "hand": [CALL, VANILLA] }), false);
                let palantir = s.card(PALANTIR).clone();

                s.play(CALL, json!({}));

                s.expect_in_zone(&palantir, "field");
                assert_eq!(s.count("countered"), 0);
                let recruits = |player: PlayerId| (1..=5).filter(|lane| s.unit(player, *lane).is_some()).count();
                assert_eq!(recruits(P1), 0);
                assert_eq!(recruits(P2), 3);
            }
        }

        mod radiant_up_to_3_spells {
            use super::*;

            #[test]
            fn r831001_r7203003_steals_and_casts_each_opponent_1_cost_spell_with_no_prompt() {
                crate::register_all();
                let mut s = setup(json!({}), json!({}), true);
                let spell = s.card(STOCKPILE).clone();
                let palantir = s.card(PALANTIR).clone();

                s.play(&spell, json!({}));

                assert!(s.state().pending.is_none());
                assert!(in_your_graveyard(&s, &spell));
                assert_eq!(draws_by(s.events(), P2), 0);
                assert_eq!(draws_by(s.events(), P1), 2);
                s.expect_in_zone(&palantir, "field");
                assert_eq!(stolen(&s, &palantir), Some(json!(1)));
            }

            #[test]
            fn counts_what_it_stole_and_tributes_itself_once_it_has_stolen_3_not_before() {
                crate::register_all();
                let mut s = setup(
                    json!({}),
                    json!({ "hand": [dear(STOCKPILE), dear(BOOK), dear(STOCKPILE), VANILLA], "mana": 9 }),
                    true,
                );
                let palantir = s.card(PALANTIR).clone();

                let first = s.hand(P2).into_iter().find(|card| card.def_id == STOCKPILE).expect("a Stockpile");
                s.play(&first, json!({}));
                s.expect_in_zone(&palantir, "field");
                s.play(BOOK, json!({}));
                s.expect_in_zone(&palantir, "field");
                assert_eq!(stolen(&s, &palantir), Some(json!(2)));

                let second = s.hand(P2).into_iter().find(|card| card.def_id == STOCKPILE).expect("a Stockpile");
                s.play(&second, json!({}));
                s.expect_in_zone(&palantir, "graveyard");
                assert!(in_your_graveyard(&s, &second));
            }

            #[test]
            fn r65_r396_a_0_cost_spell_and_an_x_spell_are_not_stolen() {
                crate::register_all();
                let mut s = setup(json!({}), json!({ "hand": [REPLENISH, DIVIDEND, VANILLA] }), true);
                let palantir = s.card(PALANTIR).clone();

                s.play(REPLENISH, json!({}));
                s.play(DIVIDEND, json!({ "x": 1, "modes": ["mana"] }));

                s.expect_in_zone(&palantir, "field");
                assert!(stolen(&s, &palantir).is_none());
            }

            #[test]
            fn r386_an_upgrade_of_its_threshold_lets_it_steal_4_before_it_goes() {
                crate::register_all();
                let mut s = setup(
                    json!({}),
                    json!({ "hand": [dear(STOCKPILE), dear(BOOK), dear(STOCKPILE), VANILLA], "mana": 9 }),
                    true,
                );
                let palantir = s.card(PALANTIR).clone();
                step_param(s.card_mut(&palantir.id), "threshold", 1);

                for _ in 0..3 {
                    let next = s
                        .hand(P2)
                        .into_iter()
                        .find(|card| card.def_id == STOCKPILE || card.def_id == BOOK)
                        .expect("a (1) Cost Spell");
                    s.play(&next, json!({}));
                }

                s.expect_in_zone(&palantir, "field");
                assert_eq!(stolen(&s, &palantir), Some(json!(3)));
            }

            #[test]
            fn only_the_spell_type_a_field_spell_and_a_unit_are_played_as_usual_and_add_nothing() {
                crate::register_all();
                let mut s = setup(json!({}), json!({ "hand": [TWINSPELL, VANILLA, STOCKPILE] }), true);
                let palantir = s.card(PALANTIR).clone();

                s.play(TWINSPELL, json!({ "zone": 2 }));
                s.play(VANILLA, json!({ "zone": 1 }));

                s.expect_in_zone(TWINSPELL, "field");
                s.expect_in_zone(VANILLA, "field");
                assert_eq!(s.count("countered"), 0);
                assert!(stolen(&s, &palantir).is_none());
            }

            #[test]
            /// A (2) Cost Spell made (1) by a `costMod` of -1.
            fn r70_r7203003_a_1_cost_spell_cast_on_draw_is_stolen_too_and_cast_by_you() {
                let mut s = scenario(json!({
                    "p1": {
                        "hand": [TIMMY],
                        "backrow": [{ "def": PALANTIR, "radiant": true, "faceUp": true }],
                        "library": [VANILLA, VANILLA],
                    },
                    "p2": { "hand": [VANILLA], "library": [{ "def": CURSE, "costMod": -1 }, VANILLA] },
                }));
                let curse = s.card(CURSE).clone();

                s.end_turn();

                assert_eq!(s.state().active, P2);
                // Its 7 damage is the thief's.
                s.expect_health(P1, 23);
                s.expect_health(P2, 30);
                assert!(in_your_graveyard(&s, &curse));
            }

            #[test]
            fn r448_a_spell_a_trap_has_already_countered_is_not_stolen_and_adds_nothing() {
                crate::register_all();
                let mut s = setup(
                    json!({ "backrow": [
                        { "def": PALANTIR, "radiant": true, "faceUp": true, "lane": 1 },
                        { "def": COUNTERSPELL, "faceUp": false, "lane": 2 },
                    ] }),
                    json!({}),
                    false,
                );
                let palantir = s.card(PALANTIR).clone();
                let stockpile = s.card(STOCKPILE).clone();

                s.play(&stockpile, json!({}));

                assert!(matches_object(&js(&s.card(&stockpile).zone), &json!({ "z": "graveyard", "player": "p2" })));
                assert_eq!(s.card(&stockpile).owner, P2);
                s.expect_in_zone(&palantir, "field");
                assert!(stolen(&s, &palantir).is_none());
            }

            /// R2476000, to both seats: 0, then 1 after a Stockpile; it stays until 3.
            #[test]
            fn r2476000_it_previews_the_spells_it_has_stolen_toward_its_threshold() {
                crate::register_all();
                let mut s = setup(json!({}), json!({}), true);
                let palantir = s.card(PALANTIR).id.clone();
                let label = "Once it has stolen 3".to_string();
                assert_eq!(crate::preview_seen(&s, P1, &palantir), vec![(label.clone(), 0, None)]);
                s.play(STOCKPILE, json!({}));
                s.expect_in_zone(palantir.as_str(), "field");
                assert_eq!(crate::preview_seen(&s, P1, &palantir), vec![(label.clone(), 1, None)]);
                assert_eq!(crate::preview_seen(&s, P2, &palantir), vec![(label, 1, None)]);
            }

            #[test]
            fn r386_a_degrade_of_its_threshold_makes_it_tribute_itself_after_2() {
                crate::register_all();
                let mut s = setup(json!({}), json!({}), true);
                let palantir = s.card(PALANTIR).clone();
                step_param(s.card_mut(&palantir.id), "threshold", -1);

                s.play(STOCKPILE, json!({}));
                s.expect_in_zone(&palantir, "field");
                s.play(BOOK, json!({}));

                s.expect_in_zone(&palantir, "graveyard");
            }

            #[test]
            fn its_own_controller_s_spells_are_never_stolen() {
                let mut s = scenario(json!({
                    "p1": {
                        "hand": [dear(STOCKPILE), TIMMY],
                        "backrow": [{ "def": PALANTIR, "radiant": true, "faceUp": true }],
                        "library": [VANILLA, VANILLA],
                    },
                    "p2": { "hand": [VANILLA] },
                }));

                s.play(STOCKPILE, json!({}));

                assert_eq!(s.count("countered"), 0);
                assert_eq!(draws_by(s.events(), P1), 2);
            }

            /// R7203003.
            #[test]
            fn r7203003_a_2_cost_spell_is_no_longer_stolen_or_counted() {
                crate::register_all();
                let mut s = setup(json!({}), json!({ "hand": [dearer(STOCKPILE), dearer(BOOK), VANILLA] }), true);
                let palantir = s.card(PALANTIR).clone();

                s.play(STOCKPILE, json!({}));
                s.play(BOOK, json!({}));

                s.expect_in_zone(&palantir, "field");
                assert_eq!(s.count("countered"), 0);
                assert!(stolen(&s, &palantir).is_none());
                assert_eq!(draws_by(s.events(), P1), 0);
            }

            #[test]
            fn r7203003_a_spell_printed_at_2_is_not_stolen_or_counted() {
                crate::register_all();
                let mut s = setup(json!({}), json!({ "hand": [CALL, VANILLA] }), true);
                let palantir = s.card(PALANTIR).clone();

                s.play(CALL, json!({}));

                s.expect_in_zone(&palantir, "field");
                assert_eq!(s.count("countered"), 0);
                assert!(stolen(&s, &palantir).is_none());
                assert_eq!((1..=5).filter(|lane| s.unit(P2, *lane).is_some()).count(), 3);
            }
        }

        /// R767000, R3139000.
        #[test]
        fn r767000_the_script_kept_before_7203_steals_a_2_cost_spell_and_ignores_a_1_cost_one() {
            for radiant in [false, true] {
                crate::under_kept(PALANTIR, script_before_7203(), || {
                    let mut s = setup(json!({}), json!({ "hand": [STOCKPILE, CALL, VANILLA] }), radiant);

                    s.play(STOCKPILE, json!({}));
                    assert_eq!(s.count("countered"), 0);
                    assert_eq!(draws_by(s.events(), P1), 0, "radiant {radiant}: Stockpile resolves for p2");

                    s.play(CALL, json!({}));
                    assert_eq!(s.count("countered"), 1);
                    assert_eq!((1..=5).filter(|lane| s.unit(P1, *lane).is_some()).count(), 3);
                });
            }
        }

        /// R767000.
        #[test]
        fn r3139000_r767000_the_script_kept_for_v0_5_11o_steals_a_1_cost_spell_and_ignores_a_2_cost_one() {
            for radiant in [false, true] {
                crate::under_kept(PALANTIR, script_v0_5_11o(), || {
                    let mut s = setup(json!({}), json!({ "hand": [STOCKPILE, CALL, VANILLA] }), radiant);
                    let palantir = s.card(PALANTIR).clone();

                    s.play(CALL, json!({}));
                    s.expect_in_zone(&palantir, "field");
                    assert_eq!(s.count("countered"), 0);
                    assert_eq!((1..=5).filter(|lane| s.unit(P2, *lane).is_some()).count(), 3);

                    s.play(STOCKPILE, json!({}));
                    assert_eq!(s.count("countered"), 1);
                    assert_eq!(draws_by(s.events(), P1), 2, "radiant {radiant}: Stockpile is stolen and cast by you");
                });
            }
        }
    }
}
