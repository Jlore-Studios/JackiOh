//! C #17 Counterspell (SPEC §8.6 row 17; R33, R381).
//! Counter (§6.3, R448) answers the opponent's `cardAnnounced` of a Spell in §10.5's window, before the
//! card moves (a cast included, R70): it never resolves and goes to the graveyard. Of two Counters set, the
//! first cancels the play and the other stays set (R448, §5.1). The condition is in `when` (R99, R61).
//! Radiant: a copy of the Spell to hand (R57, R1300) at `setCost` (R78, R386); a full hand burns it (R317);
//! the opponent's view no longer names it (R97).
//! R8973000: the Radiant copy keeps the Spell's printed numbers.

use jackioh_engine::prelude::*;

pub const ID: &str = "classic-017";

struct Announced {
    instance_id: String,
    def_id: String,
}

fn opponents_spell(ctx: &EffectContext<'_>, event: &GameEvent) -> Option<Announced> {
    let GameEvent::CardAnnounced { player, instance_id, def_id, card_type, .. } = event else {
        return None;
    };
    if *player == ctx.controller {
        return None;
    }
    if *card_type == CardType::Spell {
        Some(Announced { instance_id: instance_id.clone(), def_id: def_id.clone() })
    } else {
        None
    }
}

fn counter_it(ctx: &EffectContext<'_>, announced: &Announced, copy: bool) -> Vec<Effect> {
    let countered = counter_play(json_as(json!({
        "target": { "of": "instance", "instanceId": announced.instance_id },
    })));
    if !copy {
        return vec![countered];
    }
    // Read before the counter moves it: the copy keeps its face (R57) and a Chinese card's language (R1300).
    let countered_card = find_instance(ctx.state, &announced.instance_id);
    let radiant = countered_card.is_some_and(|card| card.radiant);
    let mut args = json!({
        "defId": announced.def_id,
        "radiant": radiant,
        "costOverride": param(ctx, "setCost"),
        "copiedStamp": copied_numbers(ctx.state, &announced.instance_id, &announced.def_id),
    });
    if countered_card.is_some_and(|card| card.chinese == Some(true)) {
        args["chinese"] = json!(true);
    }
    vec![countered, add_to_hand(json_as(args))]
}

fn counterspell(copy: bool) -> TriggerDef {
    TriggerDef::new("counterspell", &[GameEventType::CardAnnounced], move |ctx, event| {
        match opponents_spell(ctx, event) {
            None => vec![],
            Some(announced) => counter_it(ctx, &announced, copy),
        }
    })
    .with_when(|ctx, event| opponents_spell(ctx, event).is_some())
}

pub fn script() -> CardScripts {
    let base = Script { triggers: vec![counterspell(false)], ..Script::default() };

    let radiant = Script { triggers: vec![counterspell(true)], ..Script::default() };
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const COUNTER: &str = "classic-017";
    const REPLENISH: &str = "core-010";
    const TWINSPELL: &str = "core-079";
    const BEAR: &str = "core-060"; // Bear Honeypot: a Trap

    fn armed(radiant_face: bool, lane: i32) -> Value {
        json!({ "def": COUNTER, "radiant": radiant_face, "faceUp": false, "lane": lane })
    }

    fn setup(p1: Value, p2: Value, radiant_face: bool) -> Scenario {
        scenario(json!({
            "active": "p2",
            "p1": merged(json!({ "hand": [VANILLA], "backrow": [armed(radiant_face, 2)], "library": [VANILLA, VANILLA] }), p1),
            "p2": merged(json!({ "hand": [STOCKPILE, REPLENISH], "library": [VANILLA, VANILLA, VANILLA, VANILLA], "health": 20 }), p2),
        }))
    }

    /// Every key of `expected` matches in `actual`, recursively.
    fn assert_subset(actual: &Value, expected: &Value) {
        match (actual, expected) {
            (Value::Object(actual_map), Value::Object(expected_map)) => {
                for (key, want) in expected_map {
                    let Some(got) = actual_map.get(key) else {
                        panic!("{actual} has no key {key}");
                    };
                    assert_subset(got, want);
                }
            }
            _ => assert_eq!(actual, expected),
        }
    }

    fn copy_in_hand(s: &Scenario, player: PlayerId) -> Option<CardInstance> {
        s.hand(player).into_iter().find(|card| card.def_id == STOCKPILE)
    }

    #[test]
    fn is_a_trap_whose_condition_lives_in_when_r99() {
        assert_eq!(crate::card_def(COUNTER).type_, CardType::Trap);
        let CardScripts { base, radiant } = script();
        assert!(base.triggers.first().is_some_and(|trigger| trigger.when.is_some()));
        assert!(radiant.triggers.first().is_some_and(|trigger| trigger.when.is_some()));
    }

    mod base {
        use super::*;

        #[test]
        fn r33_it_is_face_down_and_the_opponent_s_view_never_names_it() {
            let s = setup(json!({}), json!({}), false);
            let trap = s.card(COUNTER).clone();
            assert_eq!(trap.face_up, Some(false));
            assert!(!serde_json::to_string(&s.view(P2)).unwrap().contains(COUNTER));
        }

        #[test]
        fn r448_counters_the_opponent_s_spell_before_it_moves_it_never_resolves_and_goes_to_its_owner_s_graveyard() {
            let mut s = setup(json!({}), json!({}), false);
            let spell = s.card(STOCKPILE).clone();
            let hand_before = s.hand(P2).len();

            s.play(&spell, json!({}));

            s.expect_in_zone(&spell, "graveyard");
            assert!(s.pile(P2, "graveyard").iter().any(|card| card.id == spell.id));
            // Stockpile's script never ran: no draws, no heal.
            assert_eq!(s.hand(P2).len(), hand_before - 1);
            s.expect_health(P2, 20);
            s.expect_events(json!(["cardAnnounced", "trapFired", "countered"]));
            assert_eq!(s.last_count(GameEventType::CardPlayed), 0);
            assert_eq!(s.last_count(GameEventType::CardResolved), 0);
            assert_eq!(s.last_count(GameEventType::Drawn), 0);
        }

        #[test]
        fn sec5_1_the_trap_is_consumed_when_it_fires() {
            let mut s = setup(json!({}), json!({}), false);
            let trap = s.card(COUNTER).clone();

            s.play(STOCKPILE, json!({}));

            s.expect_in_zone(&trap, "graveyard");
            assert!(s.backrow(P1, 2).is_none());
        }

        #[test]
        fn r448_a_countered_spell_counts_as_never_played_and_its_mana_stays_spent() {
            let mut s = setup(json!({}), json!({}), false);
            let played = s.state().players.p2.turn_log.cards_played;
            let game = s.state().counters.played;

            s.play(STOCKPILE, json!({}));

            assert_eq!(s.state().players.p2.turn_log.cards_played, played);
            assert_eq!(s.state().counters.played, game);
            s.expect_mana(P2, 3);
        }

        #[test]
        fn r448_combo_does_not_count_it_a_later_combo_reads_only_the_plays_that_were_made() {
            let mut s = setup(json!({}), json!({ "hand": [STOCKPILE, REPLENISH, VANILLA] }), false);

            s.play(VANILLA, json!({ "zone": 1 }));
            s.play(STOCKPILE, json!({}));
            s.play(REPLENISH, json!({}));

            // Rapid Replenish's Combo 3 needs three earlier plays; the Vanilla alone was played.
            assert_eq!(s.state().players.p2.turn_log.cards_played, 2);
            assert_eq!(s.last_count(GameEventType::Drawn), 0);
        }

        #[test]
        fn r448_a_countered_spell_makes_no_echo_repeats() {
            let mut s = setup(json!({}), json!({ "backrow": [{ "def": TWINSPELL, "faceUp": true }] }), false);
            s.activate(TWINSPELL, json!({}));

            s.play(STOCKPILE, json!({}));

            assert_eq!(s.last_count(GameEventType::Drawn), 0);
            assert_eq!(s.last_count(GameEventType::CardResolved), 0);
            s.expect_health(P2, 20);
        }

        #[test]
        fn r70_a_spell_cast_by_an_effect_is_announced_and_countered_too_a_cast_on_draw_card() {
            // p2's draw finds a Radiant Hinder, which casts itself on draw (R58), announced like a play.
            let mut s = scenario(json!({
                "p1": { "hand": [VANILLA], "backrow": [armed(false, 2)], "library": [VANILLA, VANILLA] },
                "p2": { "hand": [VANILLA], "library": [card_spec(HINDER, true), VANILLA, VANILLA] },
            }));
            let hinder = s.card(HINDER).clone();

            s.end_turn();

            assert_eq!(s.state().active, P2);
            s.expect_in_zone(&hinder, "graveyard");
            assert_eq!(s.count(GameEventType::Countered), 1);
            assert_eq!(s.count(GameEventType::CardResolved), 0);
            // Hinder never resolved, so p1's next refresh is not lowered.
            assert_eq!(s.state().players.p1.mana.next_turn_mod, 0);
        }

        #[test]
        fn a_field_spell_a_trap_and_a_unit_leave_it_set() {
            let mut s = setup(json!({}), json!({ "hand": [TWINSPELL, BEAR, VANILLA] }), false);
            s.play(TWINSPELL, json!({ "zone": 1 }));
            s.play(BEAR, json!({ "zone": 3 }));
            s.play(VANILLA, json!({ "zone": 1 }));

            assert_eq!(s.count(GameEventType::Countered), 0);
            assert_eq!(s.backrow(P1, 2).and_then(|card| card.face_up), Some(false));
            s.expect_in_zone(TWINSPELL, "field");
            s.expect_in_zone(VANILLA, "field");
        }

        #[test]
        fn your_own_spells_never_fire_it() {
            let mut s = scenario(json!({
                "p1": { "hand": [STOCKPILE, VANILLA], "backrow": [armed(false, 2)], "library": [VANILLA, VANILLA, VANILLA] },
                "p2": { "hand": [VANILLA] },
            }));

            s.play(STOCKPILE, json!({}));

            assert_eq!(s.count(GameEventType::Countered), 0);
            assert_eq!(s.backrow(P1, 2).and_then(|card| card.face_up), Some(false));
            assert_eq!(s.count(GameEventType::Drawn), 2);
        }

        #[test]
        fn r448_with_two_set_the_first_to_resolve_cancels_the_play_and_the_other_stays_set() {
            let mut s = setup(json!({ "backrow": [armed(false, 1), armed(false, 2)] }), json!({}), false);

            s.play(STOCKPILE, json!({}));

            assert_eq!(s.count(GameEventType::Countered), 1);
            assert_eq!(s.count(GameEventType::TrapFired), 1);
            let left: Vec<CardInstance> = [s.backrow(P1, 1), s.backrow(P1, 2)].into_iter().flatten().collect();
            assert_eq!(left.len(), 1);
            assert_eq!(left.first().and_then(|card| card.face_up), Some(false));
        }

        #[test]
        fn r97_cardannounced_and_countered_name_the_spell_as_cardplayed_would_for_a_spell_public() {
            let mut s = setup(json!({}), json!({}), false);
            let spell = s.card(STOCKPILE).clone();

            s.play(&spell, json!({}));

            let view = serde_json::to_value(s.view(P1)).unwrap();
            let seen = view["events"].as_array().cloned().unwrap_or_default();
            let Some(announced) = seen.iter().find(|event| event["type"] == "cardAnnounced") else {
                panic!("no cardAnnounced");
            };
            let Some(countered) = seen.iter().find(|event| event["type"] == "countered") else {
                panic!("no countered");
            };
            assert_subset(announced, &json!({ "instanceId": spell.id, "defId": STOCKPILE, "cardType": "Spell" }));
            assert_subset(countered, &json!({ "instanceId": spell.id, "defId": STOCKPILE, "to": "graveyard" }));
        }

        #[test]
        fn the_base_face_adds_no_copy_to_your_hand() {
            let mut s = setup(json!({}), json!({}), false);
            let before = s.hand(P1).len();

            s.play(STOCKPILE, json!({}));

            assert_eq!(s.hand(P1).len(), before);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn counters_the_spell_and_adds_a_fresh_copy_of_it_to_your_hand_yours_costing_0() {
            let mut s = setup(json!({}), json!({}), true);
            let spell = s.card(STOCKPILE).clone();

            s.play(&spell, json!({}));

            s.expect_in_zone(&spell, "graveyard");
            let copy = copy_in_hand(&s, P1);
            assert!(copy.is_some());
            let Some(copy) = copy else {
                panic!("no copy");
            };
            assert_ne!(copy.id, spell.id);
            assert_eq!(copy.owner, P1);
            assert_eq!(copy.cost_override, Some(0));
            s.expect_health(P2, 20);
        }

        #[test]
        fn r57_the_copy_keeps_the_countered_spell_s_radiant_flag() {
            let mut s = setup(json!({}), json!({ "hand": [card_spec(STOCKPILE, true), REPLENISH] }), true);

            s.play(STOCKPILE, json!({}));

            assert_eq!(copy_in_hand(&s, P1).map(|card| card.radiant), Some(true));
        }

        #[test]
        fn r1300_a_copy_of_a_chinese_card_is_chinese() {
            for chinese in [true, false] {
                let mut s = setup(json!({}), json!({}), true);
                let spell = s.card(STOCKPILE).id.clone();
                if chinese && let Some(card) = find_instance_mut(s.state_mut(), &spell) {
                    card.chinese = Some(true);
                }

                s.play(STOCKPILE, json!({}));

                assert_eq!(copy_in_hand(&s, P1).and_then(|card| card.chinese), chinese.then_some(true));
            }
        }

        #[test]
        fn r317_a_full_hand_burns_the_copy_into_your_graveyard() {
            let ten = vec![VANILLA; 10];
            let mut s = setup(json!({ "hand": ten }), json!({}), true);

            s.play(STOCKPILE, json!({}));

            assert_eq!(s.hand(P1).len(), 10);
            assert!(s.pile(P1, "graveyard").iter().any(|card| card.def_id == STOCKPILE));
            assert_eq!(s.count(GameEventType::Burned), 1);
        }

        #[test]
        fn r97_once_in_your_hand_the_opponent_s_view_never_names_the_copy() {
            let mut s = setup(json!({}), json!({}), true);

            s.play(STOCKPILE, json!({}));

            let Some(copy) = copy_in_hand(&s, P1) else {
                panic!("no copy");
            };
            let quoted = format!("\"{}\"", copy.id);
            // The event that put it in p1's hand named it; p2's whole view (its events included) does not.
            assert!(s.events().iter().any(|event| serde_json::to_string(event).unwrap().contains(&quoted)));
            assert!(!serde_json::to_string(&s.view(P2)).unwrap().contains(&quoted));
            assert!(serde_json::to_string(&s.view(P1).you.hand).unwrap().contains(&quoted));
        }

        #[test]
        fn r386_a_degrade_of_its_set_cost_makes_the_copy_cost_1() {
            let mut s = setup(json!({}), json!({}), true);
            step_param(s.card_mut(COUNTER), "setCost", 1);

            s.play(STOCKPILE, json!({}));

            assert_eq!(copy_in_hand(&s, P1).and_then(|card| card.cost_override), Some(1));
        }

        #[test]
        fn a_unit_leaves_the_radiant_face_set_too() {
            let mut s = setup(json!({}), json!({ "hand": [VANILLA, MENACE] }), true);

            s.play(VANILLA, json!({ "zone": 1 }));

            assert_eq!(s.count(GameEventType::Countered), 0);
            assert_eq!(s.backrow(P1, 2).and_then(|card| card.face_up), Some(false));
        }
    }

    #[test]
    fn r8973000_the_radiant_copy_keeps_the_numbers_at_its_set_price() {
        let mut s = setup(json!({}), json!({ "hand": [crate::JOLT, REPLENISH], "mana": 10 }), true);
        let jolt = crate::numbered_jolt(&mut s, crate::JOLT);
        s.play(&jolt, pick::targets(pick::hero(P1)));
        let copy = s.hand(P1).into_iter().find(|card| card.def_id == crate::JOLT).expect("the copy");
        assert!(copy.cost_override.is_some());
        crate::expect_numbers(&copy, None);
    }
}
