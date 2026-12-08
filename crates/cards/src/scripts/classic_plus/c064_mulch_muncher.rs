//! C+ #64 Mulch Muncher (SPEC §8.7 row 64, R55, R70, R2179002, R584, R65, R767000, R63, E11, B5 E4).
//! A `cost` hook (Core #100's pattern, R55) reading the per-game count of Fruit-tagged plays
//! (`playedThisGameWithTag`, B5 E4: casts count, R70; a cast on draw not, R2179002), floored at 0. R584: the
//! discount holds where a play takes the card from (its player's hand, or a graveyard a permission lets them
//! play it from, E11) and counts that player's Fruits; elsewhere it costs its printed cost (R65). That cost is
//! read off the definition the game folds under (R767000), so an older replay prices it as it was.

use jackioh_engine::prelude::*;

pub const ID: &str = "classicplus-064";

pub fn script() -> CardScripts {
    let base = Script {
        cost: Some(cost_hook(|CostArgs { state, instance }| {
            // The printed cost of the version the game folds under (R767000).
            let printed_cost = query_cost(def_of(Some(state), ID));
            let at = &instance.zone;
            let for_play = matches!(at, Zone::Hand { .. })
                || (matches!(at, Zone::Graveyard { .. }) && playable_from_graveyard(state, instance));
            if !for_play {
                return printed_cost;
            }
            let discount = param(
                &HookArgs {
                    state,
                    self_: instance,
                    radiant: instance.radiant,
                },
                "discount",
            );
            (printed_cost - discount * played_this_game_with_tag(state, at.player(), Tag::Fruit)).max(0)
        })),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::effects::cast_new;
    use jackioh_engine::testkit::*;

    const MULCH: &str = "classicplus-064";
    const FIG: &str = "core-047"; // Fig of Life: a Spell, Fruit
    const GRAPE: &str = "classicplus-065-1"; // Rotten Grape: a Fruit token
    const TREE: &str = "classicplus-063"; // Fruit Tree: no Fruit
    const PRODUCE: &str = "classicplus-068"; // Organic Produce: no Fruit
    const FILLER: &str = "core-005";
    const SPACEBERRY: &str = "stinkyscapeplus-070"; // Spaceberry: a Fruit cast on draw

    use crate::scenario;

    fn hand_cost(s: &Scenario, player: PlayerId) -> i32 {
        let card = s
            .hand(player)
            .into_iter()
            .find(|held| held.def_id == MULCH)
            .unwrap_or_else(|| panic!("no Mulch Muncher in hand"));
        let view = match s.view(player).you.hand {
            HandView::Cards(cards) => cards,
            HandView::Count { .. } => panic!("own hand is a list"),
        };
        let shown = view.iter().find(|held| held.instance_id == card.id).map(|held| held.cost);
        let charged = effective_cost(s.state(), &card, Default::default());
        assert_eq!(shown, Some(charged), "the view shows the cost the engine charges");
        charged
    }

    fn play_fig(s: &mut Scenario) {
        let active = s.state().active;
        let fig = s
            .hand(active)
            .into_iter()
            .find(|card| card.def_id == FIG)
            .unwrap_or_else(|| panic!("no Fig of Life in hand"));
        s.play(&fig, json!({ "targets": [{ "pick": "hero", "player": active }] }));
    }

    fn with_fruit(radiant: bool, figs: Option<usize>) -> Scenario {
        let mut hand = vec![json!({ "def": MULCH, "radiant": radiant })];
        hand.extend((0..figs.unwrap_or(2)).map(|_| json!(FIG)));
        hand.push(json!(FILLER));
        scenario(json!({
            "p1": { "hand": hand, "mana": 30 },
            "p2": { "hand": [FILLER, FIG] },
        }))
    }

    /// R1837000: Fruit Tree and Organic Produce played before a Fig of Life; only the Fig takes (1) off.
    fn after_the_field_spells_and_a_fig(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": MULCH, "radiant": radiant }, TREE, PRODUCE, FIG, FILLER], "mana": 30 },
            "p2": { "hand": [FILLER] },
        }));
        s.play(TREE, json!({ "zone": 1 }));
        s.play(PRODUCE, json!({ "zone": 2 }));
        assert_eq!(hand_cost(&s, PlayerId::P1), 5);
        play_fig(&mut s);
        s
    }

    fn kinds(keywords: &[Keyword]) -> Vec<String> {
        keywords.iter().map(|keyword| keyword.kind().as_str().to_string()).collect()
    }

    mod base {
        use super::*;

        #[test]
        fn r55_costs_1_less_for_each_fruit_its_controller_has_played_this_game_shown_as_its_cost_in_hand() {
            let mut s = with_fruit(false, None);
            assert_eq!(hand_cost(&s, PlayerId::P1), 5);
            play_fig(&mut s);
            assert_eq!(hand_cost(&s, PlayerId::P1), 4);
            play_fig(&mut s);
            assert_eq!(hand_cost(&s, PlayerId::P1), 3);
        }

        #[test]
        fn r1837000_fruit_tree_and_organic_produce_are_no_fruits_and_their_plays_count_for_nothing() {
            let s = after_the_field_spells_and_a_fig(false);
            assert_eq!(hand_cost(&s, PlayerId::P1), 4);
        }

        #[test]
        fn r382_a_grape_is_a_fruit_and_counts() {
            let mut s = scenario(json!({ "p1": { "hand": [MULCH, GRAPE, FILLER], "mana": 10 }, "p2": { "hand": [FILLER] } }));
            s.play(GRAPE, json!({}));
            assert_eq!(hand_cost(&s, PlayerId::P1), 4);
        }

        #[test]
        fn r70_a_cast_fruit_counts_as_a_play() {
            let mut s = scenario(json!({ "p1": { "hand": [MULCH, FILLER] }, "p2": { "hand": [FILLER] } }));
            let mut rng = create_rng(&s.state().seed, s.state().rng_cursor);
            let mut events: Vec<GameEvent> = Vec::new();
            {
                let mut sink = EngineSink::new(s.state_mut(), &mut events, &mut rng);
                {
                    let mut ctx = make_context(
                        &mut sink,
                        None,
                        HookOptions { controller: Some(PlayerId::P1), ..HookOptions::default() },
                    );
                    apply_effects(&[cast_new(json_as(json!({ "def": FIG, "random": true })))], &mut ctx);
                }
                settle(&mut sink, SettleOptions::default());
            }
            s.state_mut().rng_cursor = rng.cursor();
            assert_eq!(hand_cost(&s, PlayerId::P1), 4);
        }

        #[test]
        fn r2179002_a_fruit_cast_on_draw_is_no_play_and_takes_nothing_off() {
            let mut s = scenario(json!({
                "p1": { "hand": [MULCH, FILLER, FILLER], "library": [SPACEBERRY, FILLER, FILLER], "mana": 10 },
                "p2": { "hand": [FILLER] },
            }));
            let stockpile = s
                .hand(PlayerId::P1)
                .into_iter()
                .find(|card| card.def_id == FILLER)
                .unwrap_or_else(|| panic!("no Stockpile in hand"));
            s.play(&stockpile, json!({}));
            assert!(s.last_events().iter().any(
                |event| matches!(event, GameEvent::CardResolved { def_id, .. } if def_id == SPACEBERRY)
            ));
            assert_eq!(hand_cost(&s, PlayerId::P1), 5);
        }

        #[test]
        fn the_opponents_fruits_dont_count() {
            let mut s = scenario(json!({
                "active": "p2",
                "p1": { "hand": [MULCH, FILLER] },
                "p2": { "hand": [FIG, FILLER], "mana": 10 },
            }));
            play_fig(&mut s);
            assert_eq!(hand_cost(&s, PlayerId::P1), 5);
        }

        #[test]
        fn the_per_game_count_never_resets_the_discount_outlives_the_turn_and_the_fruit() {
            let mut s = with_fruit(false, Some(1));
            play_fig(&mut s);
            s.expect_in_zone(FIG, "graveyard");
            s.end_turn().end_turn();
            assert_eq!(s.state().active, PlayerId::P1);
            assert_eq!(hand_cost(&s, PlayerId::P1), 4);
        }

        #[test]
        fn s2_3_the_cost_floors_at_0() {
            let mut s = with_fruit(false, Some(2));
            step_param(s.card_mut(MULCH), "discount", 2);
            play_fig(&mut s);
            assert_eq!(hand_cost(&s, PlayerId::P1), 2);
            play_fig(&mut s);
            assert_eq!(hand_cost(&s, PlayerId::P1), 0);
        }

        #[test]
        fn r386_the_discount_reads_through_param_an_upgrade_makes_each_fruit_2_off_a_degrade_never_takes_it_below_1() {
            let mut up = with_fruit(false, Some(1));
            step_param(up.card_mut(MULCH), "discount", 1);
            play_fig(&mut up);
            assert_eq!(hand_cost(&up, PlayerId::P1), 3);
            let mut down = with_fruit(false, Some(1));
            step_param(down.card_mut(MULCH), "discount", -1);
            play_fig(&mut down);
            assert_eq!(hand_cost(&down, PlayerId::P1), 4);
        }

        #[test]
        fn r584_r65_out_of_play_it_costs_5_in_a_pool_in_a_deck_in_a_graveyard_and_on_the_field_whatever_was_played() {
            let ids: Vec<String> = {
                crate::register_all();
                query(&json_as(json!({ "cost": 5 }))).iter().map(|card| card.id.clone()).collect()
            };
            assert!(ids.contains(&MULCH.to_string()));
            let mut s = scenario(json!({
                "p1": { "hand": [MULCH, FIG, FIG, FILLER], "library": [MULCH], "graveyard": [MULCH], "mana": 30 },
                "p2": { "hand": [FILLER] },
            }));
            play_fig(&mut s);
            play_fig(&mut s);
            assert_eq!(hand_cost(&s, PlayerId::P1), 3);
            let in_deck = s.pile(PlayerId::P1, "library").into_iter().next().expect("a library card");
            let in_grave = s.pile(PlayerId::P1, "graveyard").into_iter().next().expect("a graveyard card");
            assert_eq!(effective_cost(s.state(), &in_deck, Default::default()), 5);
            assert_eq!(effective_cost(s.state(), &in_grave, Default::default()), 5);
            s.play(MULCH, json!({ "zone": 1 }));
            let unit = s.unit(PlayerId::P1, 1).expect("the Muncher on the field");
            assert_eq!(cost_now(s.state(), &unit), 5);
            s.expect_mana(PlayerId::P1, 30 - 3 - 3 - 3);
        }

        #[test]
        fn r63_rush_lets_it_attack_a_unit_at_once_and_its_trample_excess_reaches_the_hero() {
            // One mana left for the Stockpile, so the turn does not end itself (§2.5).
            let mut s = scenario(json!({
                "p1": { "hand": [MULCH, FILLER], "mana": 6 },
                "p2": { "hand": [FILLER], "field": ["core-008"] },
            }));
            s.play(MULCH, json!({ "zone": 1 }));
            let attacker = s.unit(PlayerId::P1, 1).expect("the Muncher");
            let target = s.unit(PlayerId::P2, 1).expect("Mr. Vanilla");
            s.attack(&attacker, &target);
            // 9 into Mr. Vanilla's 4/4: 5 tramples over.
            s.expect_health(PlayerId::P2, 25);
            assert!(s.unit(PlayerId::P2, 1).is_none());
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn is_an_18_18_with_divine_shield_and_its_cost_falls_the_same_way() {
            let mut s = with_fruit(true, Some(1));
            assert_eq!(hand_cost(&s, PlayerId::P1), 5);
            play_fig(&mut s);
            assert_eq!(hand_cost(&s, PlayerId::P1), 4);
            s.play(MULCH, json!({ "zone": 2 }));
            let unit = s.unit(PlayerId::P1, 2).expect("the Muncher");
            let stats = s.stats(&unit);
            assert_eq!(stats.attack, 18);
            assert_eq!(stats.health, 18);
            assert_eq!(
                kinds(&stats.keywords),
                vec!["Rush".to_string(), "Trample".to_string(), "Divine Shield".to_string()]
            );
        }

        #[test]
        fn r1837000_fruit_tree_and_organic_produce_count_for_nothing_on_this_face_either() {
            let s = after_the_field_spells_and_a_fig(true);
            assert_eq!(hand_cost(&s, PlayerId::P1), 4);
        }
    }
}
