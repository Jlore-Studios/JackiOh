//! SPEC §8.16 VG #100 Street Magician (R5865100, R380, R382, R4189000).
//! Combo (§6.2): one card played earlier this turn, `played_earlier` (S+ #102's), the hand's glow asking the
//! same count (R4189000). Met, its Cry adds one random non-token Common card carrying the Item tag, of any
//! type, from the pool's sets (R380, R382), its price set to (0) (`costOverride`); Radiant: made Radiant.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-100";

const COMBO: i32 = 1;

fn face(radiant: bool) -> Script {
    Script {
        condition_met: Some(condition_hook(|ctx: ConditionContext<'_>| {
            ctx.zone == ConditionZone::Hand && played_earlier(ctx.state, ctx.controller, ctx.self_) >= COMBO
        })),
        cry: Some(hook(move |ctx| {
            if played_earlier(ctx.state, ctx.controller, ctx.live_self()) < COMBO {
                return vec![];
            }
            vec![add_random_from_catalog(json_as(json!({
                "query": { "tags": ["Item"], "rarity": "Common" },
                "count": 1,
                "radiant": radiant,
                "costOverride": 0,
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;
    use jackioh_engine::SetName;

    /// p1's hand after Street Magician is played, after `earlier` Stockpiles this turn.
    fn added(seed: &str, radiant: bool, earlier: usize) -> (Scenario, Vec<CardInstance>) {
        let _held = preview_sets(&[SetName::Vainglorious]);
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

    fn combo_adds_a_free_common_item(radiant: bool) {
        for n in 0..8 {
            let (s, added) = added(&format!("street-magician-{radiant}-{n}"), radiant, 1);
            assert_eq!(added.len(), 1);
            let card = &added[0];
            let def = card_def(&card.def_id);
            assert!(def.tags.contains(&Tag::Item) && !def.token, "{}", def.id);
            assert_eq!(def.rarity, Rarity::Common, "{}", def.id);
            assert_eq!(card.radiant, radiant, "{}", def.id);
            assert_eq!(effective_cost(s.state(), card, Default::default()), 0, "{}", def.id);
        }
    }

    fn no_combo_adds_nothing(radiant: bool) {
        let (_, added) = added("street-magician-alone", radiant, 0);
        assert!(added.is_empty(), "{added:?}");
    }

    /// R4189000: it glows in hand once a card was played earlier this turn.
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
        fn combo_adds_a_random_common_item_costing_0() {
            combo_adds_a_free_common_item(false);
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
        fn combo_adds_a_random_radiant_common_item_costing_0() {
            combo_adds_a_free_common_item(true);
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
