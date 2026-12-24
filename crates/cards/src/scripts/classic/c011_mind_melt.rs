//! C #11 Mind Melt (SPEC §8.6 row 11, §10.6, §10.8; R65, R81, R177, R386, R1838000, R1431, R7599000).
//! Tradable is catalog data the engine reads in the hand (`trade.rs`, R1838000); the shipped catalogs keep it
//! off through v0.6.9n (R767000). The look is the prompt itself: `chooseFromHand` offers their hand to you, and
//! `viewFor` shows its options to you alone, their owner reading only that a prompt is open (R177) and how many
//! costs it offers (R2739000); the cards it showed stay face up for you (R7599000); exile is public. A shorter
//! hand offers what it holds, an empty one asks nothing (`openPrompt`). The Radiant cost is each card's play
//! cost now (R65, `effectiveCost`): `chooseCostInHand` groups the hand by it for a `mode` prompt and
//! `exileMatching` sweeps by the same cost, so the group chosen is the group exiled.

use jackioh_engine::prelude::*;

pub const ID: &str = "classic-011";

pub fn script() -> CardScripts {
    let base = Script {
        cry: Some(hook(|ctx| {
            vec![choose_from_hand(json_as(json!({
                "of": "enemy",
                "count": param(&*ctx, "cards"),
                "step": "exile",
                "prompt": "Look at your opponent's hand: exile a card from it",
            })))]
        })),
        resume: IndexMap::from([(
            "exile",
            hook(|ctx| {
                ctx.targets
                    .iter()
                    .enumerate()
                    .map(|(index, _)| exile(json_as(json!({ "target": { "of": "chosen", "index": index } }))))
                    .collect()
            }),
        )]),
        ..Script::default()
    };

    let radiant = Script {
        cry: Some(hook(|_ctx| {
            vec![choose_cost_in_hand(json_as(json!({
                "of": "enemy",
                "step": "cost",
                "prompt": "Look at your opponent's hand: choose a cost",
            })))]
        })),
        resume: IndexMap::from([(
            "cost",
            hook(|ctx| match chosen_number(&*ctx) {
                None => vec![],
                Some(cost) => vec![exile_matching(json_as(json!({ "zones": ["hand"], "player": "enemy", "cost": cost })))],
            }),
        )]),
        ..Script::default()
    };
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const MELT: &str = "classic-011";
    const SEVEN: &str = "stand-in (4) 7/7 Armor 7 R14/14 Armor 7, Reborn";
    const REPLENISH: &str = "core-010"; // Rapid Replenish: a Spell
    const SPECIESIST: &str = "stand-in (2) 4/1 R8/2";
    const THEIR_HAND: [&str; 5] = [MENACE, SEVEN, FELINORS, VANILLA, REPLENISH];

    fn open(s: &Scenario) -> PendingChoice {
        must(s.state().pending.clone(), "open prompt")
    }

    fn melt(radiant_face: bool, their_hand: Value) -> Scenario {
        scenario(json!({
            "p1": { "hand": [{ "def": MELT, "radiant": radiant_face }, FILLER] },
            "p2": { "hand": their_hand, "library": [FILLER] },
        }))
    }

    /// The JSON round trip of §9.3, then the answer sent through `reduce`.
    fn revive_and_answer(s: &Scenario, selection: Value, nonce: &str) -> ReduceResult {
        let revived: GameState = serde_json::from_value(js(s.state())).unwrap();
        assert_eq!(&revived, s.state());
        let pending = must(revived.pending.clone(), "revived prompt");
        let action: Action = json_as(json!({
            "type": "answer",
            "playerId": "p1",
            "choiceId": pending.id,
            "selection": selection,
            "nonce": nonce,
        }));
        reduce(&revived, &action)
    }

    /// R7599000: (place, instance id) of each of p2's cards face up in p1's view.
    fn seen_by_p1(s: &Scenario) -> Vec<(i32, String)> {
        s.view(P1)
            .opponent
            .revealed_hand
            .unwrap_or_default()
            .into_iter()
            .map(|shown| (shown.index, shown.card.instance_id))
            .collect()
    }

    fn hand_of_p2(s: &Scenario) -> Vec<(i32, String)> {
        s.hand(P2)
            .iter()
            .enumerate()
            .map(|(index, card)| (index as i32, card.id.clone()))
            .collect()
    }

    fn exiles(events: &[GameEvent], id: &str) -> bool {
        events
            .iter()
            .any(|event| matches!(event, GameEvent::Exiled { instance_id, .. } if instance_id == id))
    }

    /// R1838000; a Trade is no play of it (R1838002), so it looks at no hand.
    #[test]
    fn r1838000_both_faces_trade_into_the_deck_for_a_draw_at_no_mana() {
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": { "hand": [card_spec(MELT, radiant), FILLER], "library": [FILLER, FILLER] },
                "p2": { "hand": THEIR_HAND, "library": [FILLER] },
            }));
            let melt = s.card(MELT).clone();
            assert!(is_tradable(s.state(), &melt), "radiant {radiant}: the face prints Tradable");
            let mana = s.state().players.p1.mana.current;
            s.trade(&melt.id);
            s.expect_events(json!(["traded", "shuffledIn", "drawn"]));
            assert_eq!(s.hand(P1).len(), 2, "one card went in and one came out");
            assert_eq!(s.state().players.p1.mana.current, mana, "at no mana");
            assert!(s.state().pending.is_none(), "radiant {radiant}: no hand is looked at");
            assert_eq!(s.hand(P2).len(), THEIR_HAND.len());
        }
    }

    #[test]
    fn declares_its_one_number_cards_exiled_r386() {
        assert_eq!(
            js(&crate::card_def(MELT).params),
            json!([{ "key": "cards", "base": 1, "radiant": 1, "better": "up", "step": 1, "min": 1, "tunedOn": "base" }])
        );
        let CardScripts { base, radiant } = script();
        assert!(base.targets.is_empty());
        assert!(radiant.targets.is_empty());
    }

    mod base {
        use super::*;

        #[test]
        fn e17_opens_a_prompt_for_you_whose_options_are_the_opponent_s_hand_cards_one_to_pick() {
            let mut s = melt(false, json!(THEIR_HAND));
            s.play(MELT, json!({}));
            let pending = open(&s);
            assert_eq!(pending.player_id, P1);
            assert_eq!(pending.kind, PromptKind::Hand);
            assert_eq!(pending.min, 1);
            assert_eq!(pending.max, 1);
            let offered: Vec<String> = pending
                .options
                .iter()
                .map(|option| match &option.selection {
                    Selection::Instance { instance_id } => s.card(instance_id.as_str()).def_id.clone(),
                    _ => "?".to_string(),
                })
                .collect();
            assert_eq!(offered, THEIR_HAND);
            let mine = js(&s.view(P1))["pending"].clone();
            assert!(!mine.is_null(), "p1's view of the prompt");
            assert_eq!(mine["forYou"], json!(true));
            assert!(mine.to_string().contains("Midrange Menace"));
        }

        #[test]
        fn exiles_the_card_you_choose_from_their_hand_and_only_that_one() {
            let mut s = melt(false, json!(THEIR_HAND));
            s.play(MELT, json!({}));
            let menace = s.card(MENACE).clone();
            s.answer(json!(menace.id));
            s.expect_in_zone(&menace, "exile");
            assert_eq!(def_ids(&s.hand(P2)), [SEVEN, FELINORS, VANILLA, REPLENISH]);
            assert_no_prompt(&s);
            s.expect_in_zone(MELT, "graveyard");
            s.expect_events(json!(["promptOpened", "promptAnswered", "exiled"]));
        }

        #[test]
        fn an_empty_hand_opens_no_prompt_and_the_spell_still_resolves() {
            let mut s = melt(false, json!([]));
            s.play(MELT, json!({}));
            assert_no_prompt(&s);
            assert!(!s.events().iter().any(|event| event.event_type() == GameEventType::PromptOpened));
            s.expect_in_zone(MELT, "graveyard");
        }

        #[test]
        fn r177_the_opponent_s_view_shows_a_prompt_open_for_you_and_names_none_of_its_options() {
            let mut s = melt(false, json!(THEIR_HAND));
            s.play(MELT, json!({}));
            let theirs = js(&s.view(P2))["pending"].clone();
            assert!(!theirs.is_null(), "p2's view of the prompt");
            assert_eq!(theirs, json!({ "forYou": false, "pendingFor": "p1" }));
            assert!(!theirs.to_string().contains("Menace"));
        }

        #[test]
        fn r7599000_exile_is_public_and_their_remaining_hand_stays_face_up_in_your_view_alone() {
            let mut s = melt(false, json!(THEIR_HAND));
            s.play(MELT, json!({}));
            let menace = s.card(MENACE).clone();
            s.answer(json!(menace.id));
            for viewer in [P1, P2] {
                let exiled: Vec<Value> = s
                    .view(viewer)
                    .events
                    .iter()
                    .filter(|event| event.event_type() == GameEventType::Exiled)
                    .map(js)
                    .collect();
                assert_eq!(
                    exiled,
                    vec![json!({ "type": "exiled", "instanceId": menace.id, "defId": MENACE, "owner": "p2" })]
                );
            }
            assert_eq!(seen_by_p1(&s), hand_of_p2(&s), "each card the look showed stays face up");
            assert_eq!(s.view(P2).opponent.revealed_hand, None, "p1's hand is not seen");
        }

        #[test]
        fn sec9_3_the_open_prompt_survives_a_json_round_trip_and_resumes_through_reduce() {
            let mut s = melt(false, json!(THEIR_HAND));
            s.play(MELT, json!({}));
            let seven = s.card(SEVEN).clone();
            let result = revive_and_answer(
                &s,
                json!([{ "pick": "instance", "instanceId": seven.id }]),
                "mind-melt-round-trip",
            );
            assert!(result.error.is_none());
            assert!(result.state.pending.is_none());
            assert!(result.state.work.is_empty());
            assert!(exiles(&result.events, &seven.id));
        }

        #[test]
        fn r386_an_upgrade_of_cards_exiled_makes_it_two_picks_both_exiled() {
            let mut s = melt(false, json!(THEIR_HAND));
            step_param(s.card_mut(MELT), "cards", 1);
            s.play(MELT, json!({}));
            let pending = open(&s);
            assert_eq!(pending.min, 2);
            assert_eq!(pending.max, 2);
            let menace = s.card(MENACE).clone();
            let vanilla = s.card(VANILLA).clone();
            s.answer(json!([menace.id, vanilla.id]));
            s.expect_in_zone(&menace, "exile");
            s.expect_in_zone(&vanilla, "exile");
            assert_eq!(def_ids(&s.hand(P2)), [SEVEN, FELINORS, REPLENISH]);
        }

        #[test]
        fn r386_an_upgraded_count_larger_than_their_hand_picks_the_whole_hand() {
            let mut s = melt(false, json!([MENACE]));
            step_param(s.card_mut(MELT), "cards", 2);
            s.play(MELT, json!({}));
            assert_eq!(open(&s).max, 1);
            let menace = s.card(MENACE).id.clone();
            s.answer(json!(menace));
            assert!(s.hand(P2).is_empty());
        }
    }

    mod radiant {
        use super::*;

        fn mixed_hand() -> Value {
            json!([MENACE, { "def": FELINORS, "costMod": -1 }, VANILLA, REPLENISH, SPECIESIST])
        }

        #[test]
        fn r65_the_options_are_their_hand_grouped_by_the_cost_each_would_be_played_for_now() {
            let mut s = melt(true, mixed_hand());
            s.play(MELT, json!({}));
            let pending = open(&s);
            assert_eq!(pending.player_id, P1);
            assert_eq!(s.prompt_modes(), ["0", "1", "2", "3"]);
            assert_eq!(pending.options.len(), 4, "an option other than a Mode is offered");
        }

        #[test]
        fn exiles_every_card_of_the_chosen_cost_from_their_hand_and_leaves_the_rest() {
            let mut s = melt(true, mixed_hand());
            s.play(MELT, json!({}));
            let felinors = s.card(FELINORS).clone();
            let vanilla = s.card(VANILLA).clone();
            s.answer(json!("1"));
            s.expect_in_zone(&felinors, "exile");
            s.expect_in_zone(&vanilla, "exile");
            assert_eq!(def_ids(&s.hand(P2)), [MENACE, REPLENISH, SPECIESIST]);
            s.expect_in_zone(MELT, "graveyard");
        }

        #[test]
        fn a_cost_only_one_card_has_exiles_that_card_alone() {
            let mut s = melt(true, json!(THEIR_HAND));
            s.play(MELT, json!({}));
            s.answer(json!("4"));
            s.expect_in_zone(SEVEN, "exile");
            assert_eq!(def_ids(&s.hand(P2)), [MENACE, FELINORS, VANILLA, REPLENISH]);
        }

        #[test]
        fn an_empty_hand_opens_no_prompt() {
            let mut s = melt(true, json!([]));
            s.play(MELT, json!({}));
            assert_no_prompt(&s);
            s.expect_in_zone(MELT, "graveyard");
        }

        #[test]
        fn r177_the_opponent_s_view_shows_a_prompt_open_for_you_and_names_none_of_its_options() {
            let mut s = melt(true, json!(THEIR_HAND));
            s.play(MELT, json!({}));
            // R2739000, R7962000: five costs are five backs, a count its viewer can read off their own hand.
            assert_eq!(
                js(&s.view(P2))["pending"],
                json!({ "forYou": false, "pendingFor": "p1", "optionCount": 5 })
            );
            assert!(js(&s.view(P1))["pending"].to_string().contains("Midrange Menace"));
        }

        #[test]
        fn r7599000_once_it_closes_the_cards_its_groups_named_stay_face_up_in_your_view() {
            let mut s = melt(true, json!(THEIR_HAND));
            s.play(MELT, json!({}));
            s.answer(json!("3"));
            assert!(!s.hand(P2).is_empty());
            assert_eq!(seen_by_p1(&s), hand_of_p2(&s), "every card a group named and kept");
            assert_eq!(s.view(P2).opponent.revealed_hand, None);
        }

        #[test]
        fn sec9_3_the_open_prompt_survives_a_json_round_trip_and_resumes_through_reduce() {
            let mut s = melt(true, json!(THEIR_HAND));
            s.play(MELT, json!({}));
            let result = revive_and_answer(&s, pick::mode("2"), "mind-melt-radiant-round-trip");
            assert!(result.error.is_none());
            assert!(result.state.pending.is_none());
            let felinors = s.card(FELINORS).id.clone();
            assert!(exiles(&result.events, &felinors));
        }
    }
}
