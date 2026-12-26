//! SPEC §8.14 FvH #87 Baku's Bingeing (R4, R65, R66, R135, R1748003, §2.3, R767000, R8853000).
//! Core #94 Genn's Greed's shape, in the text's order: every (1) Cost card of the deck drawn, top down, X Cost
//! never (costs read now, R65, R66; the hand cap burns the rest, R4); then every even Cost card of deck, hand
//! and graveyard exiled, X Cost excepted ("X or adaptive" read as X Cost), a (0) being even, in R135's order,
//! so a (1) just drawn is spared; then (R5888004) every odd Cost card of hand and deck, X Cost excepted, costs
//! `discount` less for good (R78), its Cost read as the clause begins (R66), a (1) just drawn among
//! them.

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-087";

const DRAWN_COST: i32 = 1;
const EXILED_PARITY: &str = "even";
/// R5888004: the `discount` of a version that declares none (#8854 declared it).
const ODD_DISCOUNT: i32 = 1;

/// What the odd Cost cards come to cost less: nothing before #5888, else `discount`, with the mana before #9280.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Odd {
    Kept,
    One,
    Declared,
}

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

fn bingeing(odd: Odd) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let discount = param_or(&*ctx, "discount", ODD_DISCOUNT);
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
            if odd != Odd::Kept {
                effects.push(for_each_card(ForEachCardArgs {
                    cards: Arc::new(odd_cards),
                    each: Arc::new(move |instance_id: &str| {
                        set_cost_mod(json_as(json!({
                            "target": { "of": "instance", "instanceId": instance_id },
                            "amount": -discount,
                        })))
                    }),
                }));
            }
            // Before #9280, this turn's mana, which may pass the max (§2.3).
            if odd != Odd::Declared {
                effects.push(gain_mana(json_as(json!({ "amount": param(&*ctx, "mana") }))));
            }
            effects
        })),
        ..Script::default()
    }
}

fn faces(odd: Odd) -> CardScripts {
    // The faces differ only in the declared number: catalog data.
    let base = bingeing(odd);
    CardScripts {
        radiant: base.clone(),
        base,
    }
}

pub fn script() -> CardScripts {
    faces(Odd::Declared)
}

pub fn script_before_9280() -> CardScripts {
    faces(Odd::One)
}

/// Before #5888 (R5888004): no odd Cost discount. Kept for replays (R767000).
pub fn script_before_5888() -> CardScripts {
    faces(Odd::Kept)
}

// FvH #87 Baku's Bingeing — SPEC §8.14 row 87 (R4, R65, R66, R135, R386, R1748003).
#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    /// Odd and (1): what the draw clause takes.
    const ONE: &str = "stand-in (1) 1/1";
    /// Even: what the exile clause takes, a (0) among them.
    const ZERO: &str = "stand-in (0) Spell";
    const TWO: &str = "stand-in (2) 2/2";
    const FOUR: &str = "stand-in (4) Spell";
    const THREE: &str = "stand-in (3) 3/3";
    /// X Cost, spared by both clauses (R66).
    const X_COST: &str = "core-074";

    const MANA: i32 = 10;
    const COST: i32 = 5;
    const DISCOUNT: i32 = 2;
    const RADIANT_DISCOUNT: i32 = 4;
    /// Before issue #9280: its price, its discount on both faces and the mana each face gained.
    const COST_BEFORE_9280: i32 = 3;
    const DISCOUNT_BEFORE_9280: i32 = 1;
    const GAIN: i32 = 1;
    const RADIANT_GAIN: i32 = 3;

    /// R767000: the card as printed before issue #9280, declaring the `mana` it gained.
    fn as_printed_before_9280(def: &mut CardDef) {
        def.cost = CardCost::Fixed(COST_BEFORE_9280);
        def.params = Some(vec![json_as(json!({
            "key": "mana", "base": GAIN, "radiant": RADIANT_GAIN, "better": "up", "step": 1, "min": 1,
        }))]);
    }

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
                "hand": [card_spec(ID, radiant), TWO, THREE, X_COST],
                "library": [THREE, ONE, FOUR, ONE, X_COST, ZERO],
                "graveyard": [FOUR, THREE, ONE],
                "mana": MANA,
            }),
            json!({}),
        );
        s.play(ID, json!({}));
        s
    }

    /// `binged`'s piles, `mana` left and every odd Cost card of hand and deck `discount` cheaper.
    fn expect_binged(mut s: Scenario, mana: i32, discount: i32) {
        let piles = piles(&s);
        // Both (1)s drawn, and spared as odd once in hand.
        assert_eq!(piles.hand, sorted(&[ONE, ONE, THREE, X_COST]));
        assert_eq!(piles.library, sorted(&[THREE, X_COST]));
        // The Spell itself is odd, so its graveyard keeps it.
        assert_eq!(piles.graveyard, sorted(&[ID, ONE, THREE]));
        assert_eq!(piles.exile, sorted(&[FOUR, FOUR, TWO, ZERO]));
        s.expect_mana(P1, mana);
        // R5888004: every odd Cost card left in hand and deck costs less, the (1)s just drawn among them.
        let cheaper = [(ONE, -discount), (ONE, -discount), (THREE, -discount), (THREE, -discount)];
        assert_eq!(discounts(&s), sorted_discounts(&cheaper));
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
            let kept = super::script_before_5888();
            let s = crate::under_kept_as(ID, kept, as_printed_before_9280, || binged(radiant));
            assert!(discounts(&s).is_empty(), "Radiant {radiant}");
        }
    }

    /// R767000: before issue #9280 the odd ones cost (1) less on both faces, and it gained 1 (Radiant 5) mana.
    #[test]
    fn r5888004_the_script_kept_from_before_9280_discounts_1_and_gains_1_or_5_mana() {
        for (radiant, gain) in [(false, GAIN), (true, RADIANT_GAIN)] {
            let kept = super::script_before_9280();
            let s = crate::under_kept_as(ID, kept, as_printed_before_9280, || binged(radiant));
            expect_binged(s, MANA - COST_BEFORE_9280 + gain, DISCOUNT_BEFORE_9280);
        }
    }

    /// R767000: v0.9.5l and v0.9.5m declared `discount`, so the kept script reads what theirs says.
    #[test]
    fn r767000_the_kept_script_reads_the_discount_a_shipped_version_declares() {
        let declared = |def: &mut CardDef| {
            as_printed_before_9280(def);
            def.params.get_or_insert_default().push(json_as(json!({
                "key": "discount", "base": DISCOUNT, "radiant": DISCOUNT, "better": "up", "step": 1, "min": 1,
            })));
        };
        let s = crate::under_kept_as(ID, super::script_before_9280(), declared, || binged(false));
        expect_binged(s, MANA - COST_BEFORE_9280 + GAIN, DISCOUNT);
    }

    mod base {
        use super::*;

        #[test]
        fn r5888004_draws_every_1_cost_card_exiles_every_even_one_and_discounts_every_odd_one_by_2() {
            expect_binged(binged(false), MANA - COST, DISCOUNT);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5888004_draws_every_1_cost_card_exiles_every_even_one_and_discounts_every_odd_one_by_4() {
            expect_binged(binged(true), MANA - COST, RADIANT_DISCOUNT);
        }
    }
}
