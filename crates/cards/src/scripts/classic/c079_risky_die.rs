//! C #79 Risky Die (SPEC §8.6 row 79; R58, R65, R78, R97, R113, R386).
//! Draws N times (§2.4); "they" are the hand cards that were in the library as the Spell began, noted
//! on the resolving card (`remember`, so a pause cannot lose it). Cast-on-draw, burned, limit-stopped
//! and fatigue draws put nothing there; cards created in hand meanwhile were never in it.
//! Each gets `costMod` −1 (persists, R78); those whose `effectiveCost` now (R65, X-cost 0) exceeds
//! the threshold are exiled publicly, the kept ones stay hidden (R97). Numbers read via `param` (R386).

use jackioh_engine::effects::{ForEachCardArgs, draw, exile, for_each_card, remember, set_cost_mod};
use jackioh_engine::prelude::*;
use indexmap::IndexSet;

pub const ID: &str = "classic-079";

const LIBRARY_KEY: &str = "riskyDieLibrary";

fn drawn_into_hand(ctx: &EffectContext<'_>) -> Vec<CardInstance> {
    let noted = recalled(ctx, LIBRARY_KEY);
    let library: IndexSet<String> = noted
        .as_ref()
        .and_then(|value| value.as_array())
        .map(|ids| ids.iter().filter_map(|id| id.as_str().map(String::from)).collect())
        .unwrap_or_default();
    zone_cards(&*ctx.state, ctx.controller, OffFieldZone::Hand)
        .iter()
        .filter(|card| library.contains(&card.id))
        .map(CardInstance::clone)
        .collect()
}

fn cry(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    let library: Vec<String> = zone_cards(&*ctx.state, ctx.controller, OffFieldZone::Library)
        .iter()
        .map(|card| card.id.clone())
        .collect();
    let discount = param(&*ctx, "discount");
    vec![
        remember(json_as(json!({ "key": LIBRARY_KEY, "value": library }))),
        draw(json_as(json!({ "count": param(&*ctx, "draw") }))),
        for_each_card(ForEachCardArgs {
            cards: Arc::new(|now: &mut EffectContext<'_>| {
                drawn_into_hand(now).into_iter().map(|card| card.id).collect()
            }),
            each: Arc::new(move |instance_id: &str| {
                set_cost_mod(json_as(json!({
                    "target": { "of": "instance", "instanceId": instance_id },
                    "amount": -discount
                })))
            }),
        }),
        for_each_card(ForEachCardArgs {
            cards: Arc::new(|now: &mut EffectContext<'_>| {
                drawn_into_hand(now)
                    .into_iter()
                    .filter(|card| effective_cost(&*now.state, card, Default::default()) > param(now, "threshold"))
                    .map(|card| card.id)
                    .collect()
            }),
            each: Arc::new(|instance_id: &str| {
                exile(json_as(json!({ "target": { "of": "instance", "instanceId": instance_id } })))
            }),
        }),
    ]
}

pub fn script() -> CardScripts {
    let base = Script {
        cry: Some(hook(cry)),
        ..Script::default()
    };

    let radiant = base.clone();

    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::*;
    use crate::def_ids;

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    const RISKY: &str = "classic-079";
    const MACHINE: &str = "classic-049"; // Anti-Greed Machine: players can't draw more than 1 card each turn.
    const FILLER: &str = "core-010"; // Rapid Replenish
    const STOCKPILE: &str = "core-005"; // Stockpile
    const ARMOR: &str = "core-073"; // Anti-oneshot Armor
    const MENACE: &str = "core-019"; // Midrange Menace
    const DIVIDEND: &str = "core-024"; // Efficiency Dividend
    const SUPER_VIRUS: &str = "core-090-1"; // Super-Virus: Cast on draw
    const HINDER: &str = "core-021"; // Hinder: Cast on draw, discards 1 random card.
    const VANILLA: &str = "stand-in (1) 4/4 R12/12";

    use crate::scenario;

    use crate::js;

    fn drawn_ids(events: &[GameEvent], player: PlayerId) -> Vec<String> {
        events
            .iter()
            .filter_map(|event| match event {
                GameEvent::Drawn { player: p, instance_id, .. } if *p == player => Some(instance_id.clone()),
                _ => None,
            })
            .collect()
    }

    fn hand_costs(s: &Scenario) -> IndexMap<String, i64> {
        let view = js(&s.view(P1));
        let hand = view["you"]["hand"].as_array().cloned().unwrap_or_default();
        let mut costs = IndexMap::new();
        for card in &hand {
            if let (Some(def_id), Some(cost)) = (card["defId"].as_str(), card["cost"].as_i64()) {
                costs.insert(def_id.to_string(), cost);
            }
        }
        costs
    }

    mod base {
        use super::*;

        #[test]
        fn draws_3_they_cost_1_less_those_that_still_cost_1_or_more_are_exiled() {
            let mut s = scenario(json!({ "p1": { "hand": [RISKY, VANILLA], "library": [FILLER, STOCKPILE, MENACE, VANILLA] } }));
            s.play(RISKY, json!({}));
            assert_eq!(drawn_ids(s.last_events(), P1).len(), 3);
            s.expect_in_zone(FILLER, "hand")
                .expect_in_zone(STOCKPILE, "hand")
                .expect_in_zone(MENACE, "exile");
            assert_eq!(s.card(STOCKPILE).cost_mod, -1);
            assert_eq!(s.card(FILLER).cost_mod, -1);
            assert_eq!(hand_costs(&s).get(STOCKPILE).copied(), Some(0));
        }

        /// R78 the discount persists: a kept card costs (1) less in later turns
        #[test]
        fn r78_the_discount_persists_a_kept_card_costs_1_less_in_later_turns() {
            let mut s = scenario(json!({ "p1": { "hand": [RISKY, VANILLA], "library": [STOCKPILE, FILLER, FILLER, VANILLA] } }));
            s.play(RISKY, json!({})).end_turn().end_turn();
            assert_eq!(s.card(STOCKPILE).cost_mod, -1);
            assert_eq!(hand_costs(&s).get(STOCKPILE).copied(), Some(0));
        }

        #[test]
        fn cards_already_in_your_hand_are_untouched() {
            let mut s = scenario(json!({ "p1": { "hand": [RISKY, STOCKPILE], "library": [FILLER, FILLER, FILLER] } }));
            let held = s.card(STOCKPILE).clone();
            s.play(RISKY, json!({}));
            s.expect_in_zone(&held, "hand");
            assert_eq!(s.card(&held).cost_mod, 0);
        }

        /// R65 an X-cost card costs 0 in hand and stays
        #[test]
        fn r65_an_x_cost_card_costs_0_in_hand_and_stays() {
            let mut s = scenario(json!({ "p1": { "hand": [RISKY, VANILLA], "library": [DIVIDEND, FILLER, FILLER] } }));
            s.play(RISKY, json!({}));
            s.expect_in_zone(DIVIDEND, "hand");
        }

        /// R58 a card cast on draw never reaches your hand: it is not one of them, and the draw repeats
        #[test]
        fn r58_a_card_cast_on_draw_never_reaches_your_hand_it_is_not_one_of_them_and_the_draw_repeats() {
            let mut s = scenario(json!({ "p1": { "hand": [RISKY, VANILLA], "library": [SUPER_VIRUS, MENACE, STOCKPILE, FILLER] } }));
            s.play(RISKY, json!({}));
            s.expect_in_zone(SUPER_VIRUS, "graveyard");
            s.expect_in_zone(MENACE, "exile")
                .expect_in_zone(STOCKPILE, "hand")
                .expect_in_zone(FILLER, "hand");
            assert_eq!(s.card(SUPER_VIRUS).cost_mod, 0);
        }

        /// §2.4 a burned card is not one of them: it stays in your graveyard at its own cost
        #[test]
        fn s2_4_a_burned_card_is_not_one_of_them_it_stays_in_your_graveyard_at_its_own_cost() {
            let mut hand = vec![RISKY];
            hand.extend(vec![VANILLA; 9]);
            let mut s = scenario(json!({ "p1": { "hand": hand, "library": [FILLER, MENACE, STOCKPILE] } }));
            s.play(RISKY, json!({}));
            s.expect_in_zone(FILLER, "hand")
                .expect_in_zone(MENACE, "graveyard")
                .expect_in_zone(STOCKPILE, "graveyard");
            assert_eq!(s.card(MENACE).cost_mod, 0);
        }

        /// §2.4 a fatigue draw puts nothing in your hand: from a deck of one, one card is judged and two hits land
        #[test]
        fn s2_4_a_fatigue_draw_puts_nothing_in_your_hand_from_a_deck_of_one_one_card_is_judged_and_two_hits_land() {
            let mut s = scenario(json!({ "p1": { "hand": [RISKY, VANILLA], "library": [MENACE] } }));
            s.play(RISKY, json!({}));
            s.expect_in_zone(MENACE, "exile");
            assert_eq!(s.state().players.p1.fatigue_count, 2);
            s.expect_health(P1, 27);
            let hand: Vec<(String, i32)> = s.hand(P1).into_iter().map(|card| (card.def_id, card.cost_mod)).collect();
            assert_eq!(hand, vec![(VANILLA.to_string(), 0)]);
        }

        /// B5 E3 a draw a limit stopped draws nothing: under Anti-Greed Machine only the first card is one of them
        #[test]
        fn b5_e3_a_draw_a_limit_stopped_draws_nothing_under_anti_greed_machine_only_the_first_card_is_one_of_them() {
            let mut s = scenario(json!({ "p1": { "hand": [RISKY, VANILLA], "field": [MACHINE], "library": [MENACE, STOCKPILE, FILLER] } }));
            s.play(RISKY, json!({}));
            assert_eq!(drawn_ids(s.last_events(), P1).len(), 1);
            s.expect_in_zone(MENACE, "exile");
            let library = def_ids(&s.pile(P1, "library"));
            assert_eq!(library, [STOCKPILE, FILLER]);
        }

        /// §9.3 a cast on draw resolves inside the draws (R682: no prompt); after a JSON round trip only the drawn cards are judged
        #[test]
        fn s9_3_a_cast_on_draw_resolves_inside_the_draws_r682_no_prompt_after_a_json_round_trip_they_finish_and_only_the_drawn_cards_are_judged()
         {
            let mut s = scenario(json!({ "p1": { "hand": [RISKY, VANILLA], "library": [HINDER, MENACE, STOCKPILE, FILLER] } }));
            s.play(RISKY, json!({}));
            // Hinder is cast on the first draw; its random discard (R682) takes the lone Vanilla, no prompt.
            assert!(s.state().pending.is_none());
            let round: GameState = serde_json::from_str(&serde_json::to_string(s.state()).expect("serializable"))
                .expect("a state reads back");
            assert_eq!(&round, s.state());
            let after = s.state().clone();
            let where_ = |def_id: &str| -> Option<ZoneName> {
                let side = &after.players.p1;
                side.hand
                    .iter()
                    .chain(side.exile.iter())
                    .chain(side.graveyard.iter())
                    .chain(side.library.iter())
                    .find(|card| card.def_id == def_id)
                    .map(|card| card.zone.z())
            };
            assert_eq!(where_(MENACE), Some(ZoneName::Exile));
            assert_eq!(where_(STOCKPILE), Some(ZoneName::Hand));
            assert_eq!(where_(FILLER), Some(ZoneName::Hand));
            assert_eq!(where_(VANILLA), Some(ZoneName::Graveyard));
            assert!(after.pending.is_none());
        }

        /// R97 kept cards are never named in the opponent's view; exiled ones are public
        #[test]
        fn r97_kept_cards_are_never_named_in_the_opponent_s_view_exiled_ones_are_public() {
            let mut s = scenario(json!({ "p1": { "hand": [RISKY, VANILLA], "library": [FILLER, STOCKPILE, MENACE] } }));
            s.play(RISKY, json!({}));
            let theirs = js(&s.view(P2));
            let kept = [s.card(FILLER).id.clone(), s.card(STOCKPILE).id.clone()];
            let text = serde_json::to_string(&theirs["events"]).expect("serializable");
            for id in &kept {
                assert!(!text.contains(id.as_str()));
            }
            let exiled: Vec<Value> = theirs["opponent"]["exile"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .iter()
                .map(|card| card["defId"].clone())
                .collect();
            assert_eq!(json!(exiled), json!([MENACE]));
        }

        /// R386 its draw count is declared: an Upgrade's step draws 4
        #[test]
        fn r386_its_draw_count_is_declared_an_upgrade_s_step_draws_4() {
            let mut s = scenario(json!({ "p1": { "hand": [RISKY, VANILLA], "library": [FILLER, FILLER, FILLER, FILLER, FILLER] } }));
            step_param(s.card_mut(RISKY), "draw", 1);
            s.play(RISKY, json!({}));
            assert_eq!(drawn_ids(s.last_events(), P1).len(), 4);
        }

        /// R386 its kept threshold is declared: an Upgrade's step keeps a card that costs (1)
        #[test]
        fn r386_its_kept_threshold_is_declared_an_upgrade_s_step_keeps_a_card_that_costs_1() {
            let mut s = scenario(json!({ "p1": { "hand": [RISKY, VANILLA], "library": [ARMOR, FILLER, FILLER] } }));
            step_param(s.card_mut(RISKY), "threshold", 1);
            s.play(RISKY, json!({}));
            s.expect_in_zone(ARMOR, "hand");
            assert_eq!(hand_costs(&s).get(ARMOR).copied(), Some(1));
        }

        /// R386 its discount is declared: an Upgrade's step takes (2) off, so a (2) card is kept at (0);
        /// a Degrade finds the discount at its floor of 1
        #[test]
        fn r386_its_discount_is_declared_an_upgrade_s_step_keeps_a_2_card_at_0() {
            let mut s = scenario(json!({ "p1": { "hand": [RISKY, VANILLA], "library": [ARMOR, FILLER, FILLER] } }));
            assert!(!crate::can_degrade_number(&s, RISKY, "discount"));
            assert_eq!(crate::upgrade_number(&mut s, RISKY, "discount"), 2);
            s.play(RISKY, json!({}));
            s.expect_in_zone(ARMOR, "hand");
            assert_eq!(hand_costs(&s).get(ARMOR).copied(), Some(0));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn only_those_that_still_cost_2_or_more_are_exiled_a_2_card_kept_at_1_a_3_card_exiled() {
            let mut s = scenario(json!({ "p1": { "hand": [{ "def": RISKY, "radiant": true }, VANILLA], "library": [ARMOR, MENACE, STOCKPILE] } }));
            s.play(RISKY, json!({}));
            s.expect_in_zone(ARMOR, "hand")
                .expect_in_zone(STOCKPILE, "hand")
                .expect_in_zone(MENACE, "exile");
            assert_eq!(hand_costs(&s).get(ARMOR).copied(), Some(1));
        }

        /// R386 its threshold steps from (1): a Degrade's step exiles the (2) card too
        #[test]
        fn r386_its_threshold_steps_from_1_a_degrade_s_step_exiles_the_2_card_too() {
            let mut s = scenario(json!({ "p1": { "hand": [{ "def": RISKY, "radiant": true }, VANILLA], "library": [ARMOR, FILLER, FILLER] } }));
            step_param(s.card_mut(RISKY), "threshold", -1);
            s.play(RISKY, json!({}));
            s.expect_in_zone(ARMOR, "exile");
        }

        #[test]
        fn draws_3_and_a_card_cast_on_draw_is_still_none_of_them() {
            let mut s = scenario(json!({ "p1": { "hand": [{ "def": RISKY, "radiant": true }, VANILLA], "library": [SUPER_VIRUS, ARMOR, FILLER, FILLER] } }));
            s.play(RISKY, json!({}));
            s.expect_in_zone(SUPER_VIRUS, "graveyard").expect_in_zone(ARMOR, "hand");
        }
    }
}
