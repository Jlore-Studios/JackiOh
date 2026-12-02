//! SPEC §8.12 S+ #102 Cosmic Bard (§2.4, §6.2, §6.3; R65, R129, R801, R1420, R3568001).
//! A Combo is met by one card played earlier this turn (§6.2): `played_earlier`, as Core #10 Rapid Replenish
//! reads it. The hand's glow (R195) is a `conditionMet` hook asking the same count (R4189000). The Cry draws
//! the topmost Units of its controller's library, top first (R801: no random number), each its own named
//! §2.4 draw, so the hand cap, a cast on draw and the draw limit apply to each (R135). Fewer Units than
//! `summons` draws what there is; none draws nothing and causes no fatigue (R129). The Radiant face then
//! sets every Unit it drew that is in the hand to the cheapest price the drawn Units had in the deck: the
//! effective cost as the library reads it (R65, R66: an X-cost Unit's is 0), so a Unit the hand cap burned
//! or a cast on draw took still counts toward the cheapest and gets nothing (R3568001).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-102";

const COMBO: i32 = 1;

fn topmost_units(ctx: &EffectContext<'_>) -> Vec<CardInstance> {
    let count = param(ctx, "summons").max(0) as usize;
    zone_cards(ctx.state, ctx.controller, OffFieldZone::Library)
        .into_iter()
        .filter(|card| card_type_of(ctx.state, card) == CardType::Unit)
        .take(count)
        .collect()
}

/// R65: the set price replaces the printed one and the card's own cost change still adds, so the override
/// takes that change off; a raise larger than the cheapest cannot fit under an override (it bottoms out at
/// 0), so the override is 0 and the excess comes off the change itself, in the hand only.
fn set_to_cheapest(drawn: &[CardInstance], cheapest: i32) -> Vec<Effect> {
    drawn
        .iter()
        .flat_map(|card| {
            if card.cost_mod > cheapest {
                vec![
                    set_cost_override(json_as(json!({
                        "target": { "of": "instance", "instanceId": card.id },
                        "cost": 0,
                        "inHandOnly": true,
                    }))),
                    set_cost_mod(json_as(json!({
                        "target": { "of": "instance", "instanceId": card.id },
                        "amount": cheapest - card.cost_mod,
                        "inHandOnly": true,
                    }))),
                ]
            } else {
                vec![set_cost_override(json_as(json!({
                    "target": { "of": "instance", "instanceId": card.id },
                    "cost": (cheapest - card.cost_mod).max(0),
                    "inHandOnly": true,
                })))]
            }
        })
        .collect()
}

/// R65: the pre-#4832 set price, an override alone, replayed by `KEPT_SCRIPTS`.
fn set_to_cheapest_kept(drawn: &[CardInstance], cheapest: i32) -> Vec<Effect> {
    drawn
        .iter()
        .map(|card| {
            set_cost_override(json_as(json!({
                "target": { "of": "instance", "instanceId": card.id },
                "cost": (cheapest - card.cost_mod).max(0),
                "inHandOnly": true,
            })))
        })
        .collect()
}

fn bard_with(radiant: bool, set_prices: fn(&[CardInstance], i32) -> Vec<Effect>) -> Script {
    Script {
        // R4189000: in hand it glows once a card was played earlier this turn.
        condition_met: Some(condition_hook(|ctx: ConditionContext<'_>| {
            ctx.zone == ConditionZone::Hand
                && played_earlier(ctx.state, ctx.controller, ctx.self_) >= COMBO
        })),
        cry: Some(hook(move |ctx| {
            if played_earlier(ctx.state, ctx.controller, ctx.live_self()) < COMBO {
                return vec![];
            }
            let drawn = topmost_units(&*ctx);
            let mut effects: Vec<Effect> = drawn
                .iter()
                .map(|card| draw_from_library(json_as(json!({ "instanceId": card.id }))))
                .collect();
            let prices = drawn
                .iter()
                .map(|card| effective_cost(ctx.state, card, Default::default()));
            if radiant && let Some(cheapest) = prices.min() {
                effects.extend(set_prices(&drawn, cheapest));
            }
            effects
        })),
        ..Script::default()
    }
}

fn bard(radiant: bool) -> Script {
    bard_with(radiant, set_to_cheapest)
}

pub fn script() -> CardScripts {
    CardScripts {
        base: bard(false),
        radiant: bard(true),
    }
}

/// R767000: the script #4832 replaced, an override alone.
pub fn script_kept_4832() -> CardScripts {
    CardScripts {
        base: bard_with(false, set_to_cheapest_kept),
        radiant: bard_with(true, set_to_cheapest_kept),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::{def_ids, scenario};

    const P1: PlayerId = PlayerId::P1;

    const CHEAP: &str = "stand-in (0) Spell"; // a play that does nothing: the Combo's earlier card
    const FILLER: &str = "core-005"; // Stockpile: a card in hand, so no turn ends by itself
    const SPELL: &str = "stand-in (2) Spell"; // a library card that is no Unit
    const DEAR: &str = "stand-in (3) 3/3";
    const FREE_UNIT: &str = "stand-in (0) 1/1";
    const CHEAPEST: &str = "stand-in (1) 1/1";
    const MIDDLING: &str = "stand-in (2) 2/2";
    const X_UNIT: &str = "classicplus-069"; // Buff Billy: an X-cost Unit

    fn board(radiant: bool, library: Value) -> Scenario {
        scenario(json!({
            "seed": "cosmic-bard",
            "p1": {
                "hand": [CHEAP, { "def": ID, "radiant": radiant }, FILLER],
                "library": library,
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "library": [FILLER, FILLER] },
        }))
    }

    fn price(s: &Scenario, def_id: &str) -> i32 {
        let card = s
            .hand(P1)
            .into_iter()
            .find(|card| card.def_id == def_id)
            .expect("drawn into the hand");
        effective_cost(s.state(), &card, Default::default())
    }

    #[test]
    fn combo_draws_two_units() {
        crate::register_all();
        let mut s = board(false, json!([SPELL, DEAR, CHEAPEST, MIDDLING, FILLER]));
        s.play(CHEAP, json!({})).play(ID, json!({}));
        // The two topmost Units, top first; the Spell above them stays (R801).
        assert_eq!(
            def_ids(&s.hand(P1)),
            vec![FILLER.to_string(), DEAR.to_string(), CHEAPEST.to_string()]
        );
        let library: Vec<String> = def_ids(&s.pile(P1, "library"));
        assert_eq!(
            library,
            vec![SPELL.to_string(), MIDDLING.to_string(), FILLER.to_string()]
        );
        assert_eq!(price(&s, DEAR), 3);
        assert_eq!(price(&s, CHEAPEST), 1);
    }

    #[test]
    fn without_combo_draws_nothing() {
        crate::register_all();
        let mut s = board(false, json!([DEAR, CHEAPEST, MIDDLING]));
        // Played first: no card earlier this turn.
        s.play(ID, json!({}));
        assert_eq!(def_ids(&s.hand(P1)), vec![CHEAP.to_string(), FILLER.to_string()]);
        assert_eq!(s.pile(P1, "library").len(), 3);
    }

    /// R4189000: the Bard is dark with nothing played earlier, glows after one play, and that play draws the
    /// 2 Units.
    #[test]
    fn r4189000_base_dark_first_glows_after_one_play_and_draws_2() {
        let mut s = board(false, json!([SPELL, DEAR, CHEAPEST, MIDDLING, FILLER]));
        let bard = s.card(ID).id.clone();
        assert!(!hand_glows(&s, &bard, P1));
        s.play(CHEAP, json!({}));
        let bard = s.card(ID).id.clone();
        assert!(hand_glows(&s, &bard, P1));
        assert!(
            !serde_json::to_string(&s.view(PlayerId::P2)).unwrap().contains("conditionActive"),
            "the opponent never sees the flag"
        );
        s.play(ID, json!({}));
        assert_eq!(
            def_ids(&s.hand(P1)),
            vec![FILLER.to_string(), DEAR.to_string(), CHEAPEST.to_string()]
        );
    }

    /// R4189000: the Radiant face asks the same count, and the play sets both drawn Units to the cheapest.
    #[test]
    fn r4189000_radiant_glows_after_one_play_and_sets_both_costs_to_the_cheapest() {
        let mut s = board(true, json!([SPELL, DEAR, CHEAPEST, MIDDLING]));
        let bard = s.card(ID).id.clone();
        assert!(!hand_glows(&s, &bard, P1));
        s.play(CHEAP, json!({}));
        let bard = s.card(ID).id.clone();
        assert!(hand_glows(&s, &bard, P1));
        s.play(ID, json!({}));
        assert_eq!(
            def_ids(&s.hand(P1)),
            vec![FILLER.to_string(), DEAR.to_string(), CHEAPEST.to_string()]
        );
        assert_eq!(price(&s, DEAR), 1);
        assert_eq!(price(&s, CHEAPEST), 1);
    }

    #[test]
    fn radiant_without_combo_draws_and_sets_nothing() {
        crate::register_all();
        let mut s = board(true, json!([DEAR, CHEAPEST, MIDDLING]));
        s.play(ID, json!({}));
        assert_eq!(def_ids(&s.hand(P1)), vec![CHEAP.to_string(), FILLER.to_string()]);
        assert_eq!(s.pile(P1, "library").len(), 3);
    }

    #[test]
    fn r3568001_radiant_sets_both_costs_to_the_cheapest() {
        crate::register_all();
        let mut s = board(true, json!([SPELL, DEAR, CHEAPEST, MIDDLING]));
        s.play(CHEAP, json!({})).play(ID, json!({}));
        assert_eq!(
            def_ids(&s.hand(P1)),
            vec![FILLER.to_string(), DEAR.to_string(), CHEAPEST.to_string()]
        );
        assert_eq!(price(&s, DEAR), 1);
        assert_eq!(price(&s, CHEAPEST), 1);
        let left = s
            .pile(P1, "library")
            .into_iter()
            .find(|card| card.def_id == MIDDLING)
            .expect("left in the deck");
        assert_eq!(effective_cost(s.state(), &left, Default::default()), 2);
        assert_eq!(left.cost_override, None);
    }

    #[test]
    fn r3568001_a_cost_change_a_card_carries_is_taken_off_so_both_cost_the_cheapest() {
        crate::register_all();
        let mut s = board(true, json!([DEAR, CHEAPEST, MIDDLING]));
        // The (3) Unit already costs (1) more in the deck, (4): the cheapest drawn is still the (1).
        s.card_mut(DEAR).cost_mod = 1;
        s.play(CHEAP, json!({})).play(ID, json!({}));
        assert_eq!(price(&s, DEAR), 1);
        assert_eq!(price(&s, CHEAPEST), 1);
    }

    #[test]
    fn r3568001_radiant_sets_a_drawn_unit_carrying_a_larger_raise_to_the_cheapest() {
        crate::register_all();
        // The (0) Unit carries a raise of (2), so it costs (2) in the deck: the cheapest drawn is
        // still the plain (1).
        let mut s = board(true, json!([{ "def": FREE_UNIT, "costMod": 2 }, CHEAPEST, FILLER, FILLER]));
        s.play(CHEAP, json!({})).play(ID, json!({}));
        assert_eq!(price(&s, CHEAPEST), 1, "the cheapest drawn stays at its price");
        assert_eq!(
            price(&s, FREE_UNIT),
            1,
            "each drawn Unit ends at the cheapest drawn price, the raise it carried taken off"
        );
        let raised = s
            .hand(P1)
            .into_iter()
            .find(|card| card.def_id == FREE_UNIT)
            .expect("drawn into the hand");
        // The excess came off the change itself, override at 0: the carried +2 took a −1.
        assert_eq!(raised.cost_override, Some(0));
        assert_eq!(raised.cost_mod, 1);
    }

    #[test]
    fn kept_script_before_4832_still_prices_the_raised_unit_at_2() {
        crate::under_kept(ID, super::script_kept_4832(), || {
            let mut s = board(true, json!([{ "def": FREE_UNIT, "costMod": 2 }, CHEAPEST, FILLER, FILLER]));
            s.play(CHEAP, json!({})).play(ID, json!({}));
            assert_eq!(price(&s, CHEAPEST), 1);
            // The old override alone bottomed out at 0 and the carried +2 still added.
            assert_eq!(price(&s, FREE_UNIT), 2);
        });
    }

    #[test]
    fn r3568001_an_x_cost_unit_counts_as_0() {
        crate::register_all();
        let mut s = board(true, json!([X_UNIT, MIDDLING, DEAR]));
        s.play(CHEAP, json!({})).play(ID, json!({}));
        // R65: outside play an X-cost card's is 0, so both are free.
        assert_eq!(price(&s, X_UNIT), 0);
        assert_eq!(price(&s, MIDDLING), 0);
    }

    #[test]
    fn one_unit_in_deck_draws_one() {
        crate::register_all();
        let mut s = board(true, json!([SPELL, DEAR, SPELL]));
        s.play(CHEAP, json!({})).play(ID, json!({}));
        assert_eq!(def_ids(&s.hand(P1)), vec![FILLER.to_string(), DEAR.to_string()]);
        assert_eq!(price(&s, DEAR), 3);
    }

    #[test]
    fn no_unit_in_deck_draws_nothing_and_no_fatigue() {
        crate::register_all();
        let mut s = board(true, json!([SPELL, SPELL]));
        let health = s.state().players[P1].hero.health;
        s.play(CHEAP, json!({})).play(ID, json!({}));
        assert_eq!(def_ids(&s.hand(P1)), vec![FILLER.to_string()]);
        assert_eq!(s.state().players[P1].hero.health, health);
    }
}
