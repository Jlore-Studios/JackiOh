//! SPEC §8.14 FvH #2 M.O.T.H.E.R (R5235000).
//! Tribute 1 (`StaticFlags.tribute`, R101; 2 before #9280, R767000). The Cry (R1) asks for one hand card as it resolves
//! (`choose_from_hand`), the hand read then, without M.O.T.H.E.R; the answer puts a `costMod` (R78) of
//! `discount − d` on each card d places out from it while above 0. No price falls below (0), an X cost is
//! left alone (R65); an empty hand asks nothing (R90, R831009). `discount` is read by its Cry (R1748000).

use jackioh_engine::effects::{choose_from_hand, set_cost_mod};
use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-002";

/// §6.3.
const TRIBUTE_COST: i32 = 1;
const TRIBUTE_BEFORE_9280: i32 = 2;

/// §10.6 resume step.
const REDUCE: &str = "reduce";

fn reductions(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    let Some(Selection::Instance { instance_id }) = ctx.targets.first().cloned() else {
        return vec![];
    };
    let discount = param(ctx, "discount");
    let hand = zone_cards(ctx.state, ctx.controller, OffFieldZone::Hand);
    let Some(chosen) = hand.iter().position(|card| card.id == instance_id) else {
        return vec![];
    };
    hand.iter()
        .enumerate()
        .filter_map(|(at, card)| {
            let places = (at as i32 - chosen as i32).abs();
            let amount = discount - places;
            (amount > 0).then(|| {
                set_cost_mod(json_as(json!({
                    "target": { "of": "instance", "instanceId": card.id },
                    "amount": -amount,
                    "inHandOnly": true,
                })))
            })
        })
        .collect()
}

fn mother(tribute: i32) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            tribute: Some(tribute),
            ..StaticFlags::default()
        }),
        cry: Some(hook(|_ctx| {
            vec![choose_from_hand(json_as(json!({
                "step": REDUCE,
                "count": 1,
                "prompt": "M.O.T.H.E.R: choose a card in your hand",
            })))]
        })),
        resume: IndexMap::from([(REDUCE, hook(reductions))]),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    // `param` reads the running face's `discount`, so both faces share one script.
    let base = mother(TRIBUTE_COST);
    let radiant = base.clone();
    CardScripts { base, radiant }
}

pub fn script_before_9280() -> CardScripts {
    CardScripts {
        base: mother(TRIBUTE_BEFORE_9280),
        radiant: mother(TRIBUTE_BEFORE_9280),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const BODY: &str = "stand-in (1) 1/1"; // a Tribute
    const CARD: &str = "stand-in (9) 1/1";
    const CHEAP: &str = "stand-in (1) 2/2";
    const DIVIDEND: &str = "core-024"; // Efficiency Dividend: an X cost

    /// M.O.T.H.E.R first in p1's hand, `others` copies of `CARD` after it, two Units, one to tribute.
    fn board(radiant: bool, others: usize) -> Scenario {
        let mut hand = vec![json!(card_spec(ID, radiant))];
        hand.extend((0..others).map(|_| json!(CARD)));
        scenario(json!({
            "seed": "mother",
            "p1": { "hand": hand, "field": [BODY, BODY], "library": crate::filler(3), "mana": 10 },
            "p2": { "hand": [FILLER], "library": crate::filler(3) },
        }))
    }

    fn play(s: &mut Scenario) {
        let tribute = s.unit_at(P1, 1).id;
        s.play(ID, json!({ "tributes": [tribute] }));
    }

    /// Answers the prompt with the hand card at `at`; returns each hand card's `costMod`.
    fn reduced(radiant: bool, others: usize, at: usize) -> Vec<i32> {
        let mut s = board(radiant, others);
        play(&mut s);
        let pending = must(s.state().pending.clone(), "the hand prompt");
        assert_eq!(pending.player_id, P1);
        assert_eq!(pending.options.len(), others, "every card of the hand, M.O.T.H.E.R out of it");
        let chosen = s.hand(P1)[at].id.clone();
        s.answer(json!(chosen));
        assert_no_prompt(&s);
        s.hand(P1).iter().map(|card| card.cost_mod).collect()
    }

    /// None is too few and two are too many.
    fn asks_a_tribute_of_one(radiant: bool) {
        let mut s = board(radiant, 1);
        let both = [s.unit_at(P1, 1).id, s.unit_at(P1, 2).id];
        s.expect_refused_with(|s| s.play(ID, json!({})), "needs Tribute 1");
        s.expect_refused_with(|s| s.play(ID, json!({ "tributes": both })), "tributes 1, no more");
        play(&mut s);
        s.expect_in_zone(ID, "field");
    }

    #[test]
    fn r101_it_asks_a_tribute_of_one() {
        asks_a_tribute_of_one(false);
    }

    #[test]
    fn r767000_the_script_kept_from_before_9280_asks_a_tribute_of_two() {
        crate::under_kept(ID, super::script_before_9280(), || {
            for radiant in [false, true] {
                let mut s = board(radiant, 1);
                let both = [s.unit_at(P1, 1).id, s.unit_at(P1, 2).id];
                let one = both[0].clone();
                s.expect_refused_with(|s| s.play(ID, json!({ "tributes": [one] })), "needs Tribute 2");
                s.play(ID, json!({ "tributes": both }));
                s.expect_in_zone(ID, "field");
            }
        });
    }

    #[test]
    fn r831009_an_empty_hand_asks_nothing_and_does_nothing() {
        for radiant in [false, true] {
            let mut s = board(radiant, 0);
            play(&mut s);
            assert!(s.state().pending.is_none(), "radiant {radiant}");
            s.expect_in_zone(ID, "field");
        }
    }

    /// M.O.T.H.E.R, a (1) card and Efficiency Dividend (an X cost) in hand; the (1) card chosen.
    fn floors_and_x(radiant: bool) {
        let mut s = scenario(json!({
            "seed": "mother-floor",
            "p1": {
                "hand": [card_spec(ID, radiant), CHEAP, DIVIDEND],
                "field": [BODY, BODY],
                "library": crate::filler(3),
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "library": crate::filler(3) },
        }));
        play(&mut s);
        let cheap = s.card(CHEAP).clone();
        s.answer(json!(cheap.id));
        let cheap = s.card(CHEAP).clone();
        assert!(
            cheap.cost_mod < -1,
            "radiant {radiant}: more than its (1) taken off"
        );
        assert_eq!(
            effective_cost(s.state(), &cheap, Default::default()),
            0,
            "radiant {radiant}: floored at (0)"
        );
        assert!(
            s.card(DIVIDEND).cost_mod < 0,
            "radiant {radiant}: the next card out is marked too"
        );
        let mana = s.state().players.p1.mana.current;
        s.play(DIVIDEND, json!({ "x": 3, "modes": ["mana"] }));
        s.expect_mana(P1, mana - 3);
    }

    #[test]
    fn r65_no_price_falls_below_0_and_an_x_cost_is_left_alone_on_both_faces() {
        for radiant in [false, true] {
            floors_and_x(radiant);
        }
    }

    mod base {
        use super::*;

        #[test]
        fn the_chosen_card_costs_3_less_and_the_cards_outward_2_then_1() {
            assert_eq!(reduced(false, 7, 3), vec![0, -1, -2, -3, -2, -1, 0]);
        }

        #[test]
        fn at_the_hands_edge_the_steps_run_one_way_only() {
            assert_eq!(reduced(false, 4, 0), vec![-3, -2, -1, 0]);
        }

        #[test]
        fn r65_the_cost_is_reduced_as_r65_reads_it() {
            let mut s = board(false, 3);
            play(&mut s);
            let chosen = s.hand(P1)[1].id.clone();
            s.answer(json!(chosen));
            let costs: Vec<i32> =
                s.hand(P1).iter().map(|card| effective_cost(s.state(), card, Default::default())).collect();
            assert_eq!(costs, vec![7, 6, 7]);
        }

        #[test]
        fn r1748000_the_discount_reads_through_param() {
            let mut s = board(false, 5);
            let discount = crate::upgrade_number(&mut s, ID, "discount");
            assert_eq!(discount, 4);
            play(&mut s);
            let chosen = s.hand(P1)[2].id.clone();
            s.answer(json!(chosen));
            let mods: Vec<i32> = s.hand(P1).iter().map(|card| card.cost_mod).collect();
            assert_eq!(mods, vec![-2, -3, -4, -3, -2]);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r101_it_asks_a_tribute_of_one() {
            asks_a_tribute_of_one(true);
        }

        #[test]
        fn the_chosen_card_costs_5_less_and_the_cards_outward_4_3_2_1() {
            assert_eq!(reduced(true, 9, 4), vec![-1, -2, -3, -4, -5, -4, -3, -2, -1]);
        }

        #[test]
        fn at_the_hands_edge_the_steps_run_one_way_only() {
            assert_eq!(reduced(true, 6, 5), vec![0, -1, -2, -3, -4, -5]);
        }
    }
}
