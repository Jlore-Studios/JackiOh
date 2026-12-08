//! SPEC §8.14 FvH #87 Baku's Bingeing (R4, R65, R66, R135, R1748003, §2.3).
//! Core #94 Genn's Greed's shape, in the text's order: every (1) Cost card of the deck drawn, top down, X Cost
//! never (costs read now, R65, R66; the hand cap burns the rest, R4); then every even Cost card of deck, hand
//! and graveyard exiled, X Cost excepted ("X or adaptive" read as X Cost), a (0) being even, in R135's order,
//! so a (1) just drawn is spared; then (R5888004) every odd Cost card of hand and deck, X Cost excepted, costs
//! (1) less for good (R78), on both faces, its Cost read as the clause begins (R66), a (1) just drawn among
//! them; then `gain_mana`, this turn's, which may pass the max (§2.3).

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-087";

const DRAWN_COST: i32 = 1;
const EXILED_PARITY: &str = "even";
/// R5888004: what every odd Cost card of hand and deck comes to cost less, on both faces.
const ODD_DISCOUNT: i32 = 1;

/// R66: every card of the deck that costs (1) now, X Cost cards never, top down, by instance id.
fn drawn_cards(ctx: &mut EffectContext<'_>) -> Vec<String> {
    zone_cards(ctx.state, ctx.controller, OffFieldZone::Library)
        .iter()
        .filter(|card| {
            !is_x_cost(ctx.state, card) && effective_cost(ctx.state, card, Default::default()) == DRAWN_COST
        })
        .map(|card| card.id.clone())
        .collect()
}

/// R5888004: every card of hand and deck whose Cost is odd now, X Cost cards never, hand first.
fn odd_cards(ctx: &mut EffectContext<'_>) -> Vec<String> {
    [OffFieldZone::Hand, OffFieldZone::Library]
        .into_iter()
        .flat_map(|zone| zone_cards(ctx.state, ctx.controller, zone))
        .filter(|card| {
            !is_x_cost(ctx.state, card)
                && effective_cost(ctx.state, card, Default::default()).rem_euclid(2) == 1
        })
        .map(|card| card.id)
        .collect()
}

fn bingeing(discounts_odd: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let mana = param(&*ctx, "mana");
            let mut effects = vec![
                // One draw per card, read once as the clause begins (R66, R113).
                for_each_card(ForEachCardArgs {
                    cards: Arc::new(drawn_cards),
                    each: Arc::new(|instance_id: &str| {
                        draw_from_library(json_as(json!({ "instanceId": instance_id })))
                    }),
                }),
                // R135: deck, then hand, then graveyard, after the draws.
                exile_matching(json_as(json!({ "parity": EXILED_PARITY, "exemptXCost": true }))),
            ];
            if discounts_odd {
                effects.push(for_each_card(ForEachCardArgs {
                    cards: Arc::new(odd_cards),
                    each: Arc::new(|instance_id: &str| {
                        set_cost_mod(json_as(json!({
                            "target": { "of": "instance", "instanceId": instance_id },
                            "amount": -ODD_DISCOUNT,
                        })))
                    }),
                }));
            }
            effects.push(gain_mana(json_as(json!({ "amount": mana }))));
            effects
        })),
        ..Script::default()
    }
}

fn faces(discounts_odd: bool) -> CardScripts {
    // The faces differ only in the declared number: catalog data.
    let base = bingeing(discounts_odd);
    CardScripts {
        radiant: base.clone(),
        base,
    }
}

pub fn script() -> CardScripts {
    faces(true)
}

/// Before #5888 (R5888004): no odd Cost discount. Kept for replays (R767000).
pub fn script_before_5888() -> CardScripts {
    faces(false)
}

// FvH #87 Baku's Bingeing — SPEC §8.14 row 87 (R4, R65, R66, R135, R386, R1748003).
#[cfg(test)]
mod tests {
    use super::ID;
    use jackioh_engine::testkit::*;

    use crate::{def_ids, weapon_board};

    const P1: PlayerId = PlayerId::P1;

    /// Odd and (1): what the draw clause takes.
    const ONE: &str = "stand-in (1) 1/1";
    /// Even: what the exile clause takes, a (0) among them.
    const ZERO: &str = "stand-in (0) Spell";
    const TWO: &str = "stand-in (2) 2/2";
    const FOUR: &str = "stand-in (4) Spell";
    const THREE: &str = "stand-in (3) 3/3";
    /// X Cost, spared by both clauses (R66).
    const X_COST: &str = "core-074"; // Adaptive UI

    const MANA: i32 = 10;
    const COST: i32 = 3;
    const GAIN: i32 = 1;
    const RADIANT_GAIN: i32 = 5;

    struct Piles {
        hand: Vec<String>,
        library: Vec<String>,
        graveyard: Vec<String>,
        exile: Vec<String>,
    }

    fn piles(s: &Scenario) -> Piles {
        let sorted = |zone: &str| {
            let mut ids = def_ids(&s.pile(P1, zone));
            ids.sort();
            ids
        };
        Piles {
            hand: sorted("hand"),
            library: sorted("library"),
            graveyard: sorted("graveyard"),
            exile: sorted("exile"),
        }
    }

    fn sorted(ids: &[&str]) -> Vec<String> {
        let mut ids: Vec<String> = ids.iter().map(|id| id.to_string()).collect();
        ids.sort();
        ids
    }

    fn binged(radiant: bool) -> Scenario {
        let mut s = weapon_board(
            "fvh087",
            json!({
                "hand": [{ "def": ID, "radiant": radiant }, TWO, THREE, X_COST],
                "library": [THREE, ONE, FOUR, ONE, X_COST, ZERO],
                "graveyard": [FOUR, THREE, ONE],
                "mana": MANA,
            }),
            json!({}),
        );
        s.play(ID, json!({}));
        s
    }

    fn binges(radiant: bool, gain: i32) {
        let mut s = binged(radiant);
        let piles = piles(&s);
        // Both (1)s drawn, and spared as odd once in hand.
        assert_eq!(piles.hand, sorted(&[ONE, ONE, THREE, X_COST]));
        assert_eq!(piles.library, sorted(&[THREE, X_COST]));
        // The Spell itself is odd, so its graveyard keeps it.
        assert_eq!(piles.graveyard, sorted(&[ID, ONE, THREE]));
        assert_eq!(piles.exile, sorted(&[FOUR, FOUR, TWO, ZERO]));
        s.expect_mana(P1, MANA - COST + gain);
        // R5888004: every odd Cost card left in hand and deck costs (1) less, the (1)s just drawn among them.
        assert_eq!(discounts(&s), sorted_discounts(&[(ONE, -1), (ONE, -1), (THREE, -1), (THREE, -1)]));
    }

    /// The `costMod` of every card of hand and deck that has one, by definition.
    fn discounts(s: &Scenario) -> Vec<(String, i32)> {
        let mut found: Vec<(String, i32)> = ["hand", "library"]
            .into_iter()
            .flat_map(|zone| s.pile(P1, zone))
            .filter(|card| card.cost_mod != 0)
            .map(|card| (card.def_id.clone(), card.cost_mod))
            .collect();
        found.sort();
        found
    }

    fn sorted_discounts(pairs: &[(&str, i32)]) -> Vec<(String, i32)> {
        let mut pairs: Vec<(String, i32)> = pairs.iter().map(|(id, n)| (id.to_string(), *n)).collect();
        pairs.sort();
        pairs
    }

    #[test]
    fn r5888004_kept_script_discounts_nothing() {
        for radiant in [false, true] {
            let s = crate::under_kept(ID, super::script_before_5888(), || binged(radiant));
            assert!(discounts(&s).is_empty(), "Radiant {radiant}");
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r5888004_draws_every_1_cost_card_exiles_every_even_one_discounts_every_odd_one_and_gains_1_mana() {
            binges(false, GAIN);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5888004_draws_every_1_cost_card_exiles_every_even_one_discounts_every_odd_one_and_gains_5_mana() {
            binges(true, RADIANT_GAIN);
        }
    }
}
