//! SPEC §8.16 VG #100 Street Magician (R5865100, R380, R382, R4189000).
//! Combo is S+ #102's `played_earlier`; the Item is non-token, printed at (0) or (1) (`ITEM_MAX_COST`) of any
//! rarity since #8566, priced (0). `script_before_balance_vg_ii` keeps the Common Item (R767000).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-100";

const COMBO: i32 = 1;
/// "a (0) or (1) Cost Item": the dearest printed cost its Item may have.
const ITEM_MAX_COST: i32 = 1;

fn face(radiant: bool, cheap: bool) -> Script {
    Script {
        condition_met: Some(condition_hook(|ctx: ConditionContext<'_>| {
            ctx.zone == ConditionZone::Hand && played_earlier(ctx.state, ctx.controller, ctx.self_) >= COMBO
        })),
        cry: Some(hook(move |ctx| {
            if played_earlier(ctx.state, ctx.controller, ctx.live_self()) < COMBO {
                return vec![];
            }
            let query = if cheap {
                json!({ "tags": ["Item"], "costRange": { "min": 0, "max": ITEM_MAX_COST } })
            } else {
                json!({ "tags": ["Item"], "rarity": "Common" })
            };
            vec![add_random_from_catalog(json_as(json!({
                "query": query,
                "count": 1,
                "radiant": radiant,
                "costOverride": param_or(&*ctx, "setCost", 0),
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false, true),
        radiant: face(true, true),
    }
}

/// R767000: through #8566 its Item was a random Common one.
pub fn script_before_balance_vg_ii() -> CardScripts {
    CardScripts {
        base: face(false, false),
        radiant: face(true, false),
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, ITEM_MAX_COST, script_before_balance_vg_ii};
    use crate::testing::*;

    fn added(seed: &str, radiant: bool, earlier: usize) -> (Scenario, Vec<CardInstance>) {
        let mut hand = vec![card_spec(ID, radiant)];
        hand.extend((0..earlier).map(|_| json!(FILLER)));
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": hand, "library": filler(4), "mana": 10 },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }));
        for _ in 0..earlier {
            s.play(FILLER, json!({}));
        }
        s.play(ID, json!({}));
        let hand = s.hand(P1).into_iter().filter(|card| card.def_id != FILLER).collect();
        (s, hand)
    }

    fn combo_adds_a_free_cheap_item(radiant: bool) {
        for n in 0..8 {
            let (s, added) = added(&format!("street-magician-{radiant}-{n}"), radiant, 1);
            assert_eq!(added.len(), 1);
            let card = &added[0];
            let def = card_def(&card.def_id);
            assert!(def.tags.contains(&Tag::Item) && !def.token, "{}", def.id);
            let printed = match def.cost {
                CardCost::Fixed(n) | CardCost::Embiggen { base: n, .. } => n,
                CardCost::X => 0,
            };
            assert!((0..=ITEM_MAX_COST).contains(&printed), "{} costs {printed}", def.id);
            assert_eq!(card.radiant, radiant, "{}", def.id);
            assert_eq!(effective_cost(s.state(), card, Default::default()), 0, "{}", def.id);
        }
    }

    fn no_combo_adds_nothing(radiant: bool) {
        let (_, added) = added("street-magician-alone", radiant, 0);
        assert!(added.is_empty(), "{added:?}");
    }

    fn glows_after_a_play(radiant: bool) {
        let mut s = scenario(json!({
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "mana": 10 },
            "p2": { "hand": [FILLER] },
        }));
        let magician = s.hand(P1)[0].id.clone();
        assert!(!hand_glows(&s, &magician, P1));
        s.play(FILLER, json!({}));
        assert!(hand_glows(&s, &magician, P1));
    }

    mod base {
        use super::*;

        #[test]
        fn combo_adds_a_random_0_or_1_cost_item_costing_0() {
            combo_adds_a_free_cheap_item(false);
        }

        #[test]
        fn r767000_kept_before_balance_vg_ii_it_adds_a_common_item() {
            crate::under_kept(ID, script_before_balance_vg_ii(), || {
                for n in 0..4 {
                    let (_, added) = added(&format!("street-magician-kept-{n}"), false, 1);
                    let def = card_def(&added[0].def_id);
                    assert_eq!(def.rarity, Rarity::Common, "{}", def.id);
                }
            });
        }

        #[test]
        fn without_a_combo_it_adds_nothing() {
            no_combo_adds_nothing(false);
        }

        #[test]
        fn r4189000_it_glows_once_a_card_was_played_this_turn() {
            glows_after_a_play(false);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn combo_adds_a_random_radiant_0_or_1_cost_item_costing_0() {
            combo_adds_a_free_cheap_item(true);
        }

        #[test]
        fn without_a_combo_it_adds_nothing() {
            no_combo_adds_nothing(true);
        }

        #[test]
        fn r4189000_it_glows_once_a_card_was_played_this_turn() {
            glows_after_a_play(true);
        }
    }
}
