//! SPEC §8.16 VG #101 VG Item Shop (R5865100, R7780005, R7769010, R7769011, R7769012, R1000, R1001, R386).
//! The engine's night market in gold (`item_shop_script`), its opening gold the declared {gold}: a shelf of
//! different random non-token Items of the pool's sets and VG #87.1 Reforger at its fixed price (R7780005). The
//! Radiant face barters (R1001), a hand card sold at the shop's price (R7769012).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-101";

const REFORGER: &str = "vainglorious-087-1";

fn shop() -> Script {
    let made = subsystems::item_shop_script(&[
        subsystems::MarketShelf::Pool {
            query: Box::new(json_as(json!({ "tags": ["Item"] }))),
            count: ITEM_SHOP_ITEM_LOTS,
        },
        subsystems::MarketShelf::Priced {
            def_id: REFORGER.to_string(),
            count: ITEM_SHOP_REFORGER_LOTS,
            price: ITEM_SHOP_REFORGER_PRICE,
        },
    ]);
    Script {
        cry: Some(made.cry),
        resume: made.resume,
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    // The Radiant face's barter reads the face that cast it (R1001) and its gold is the declared `gold`.
    CardScripts {
        base: shop(),
        radiant: shop(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;
    use jackioh_engine::SetName;
    use jackioh_engine::subsystems::MARKET_RADIANT_SUFFIX;

    fn opened(radiant_face: bool, hand: Value) -> Scenario {
        let mut cards = vec![json!({ "def": ID, "radiant": radiant_face })];
        cards.extend(hand.as_array().cloned().unwrap_or_default());
        let mut s = scenario(json!({
            "seed": "vg-item-shop",
            "p1": { "hand": cards, "library": filler(4), "mana": 10 },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }));
        s.play(ID, json!({}));
        s
    }

    fn options(s: &Scenario) -> Vec<PromptOption> {
        s.state().pending.as_ref().expect("the shop is open").options.clone()
    }

    #[test]
    fn r7780005_the_shelf_is_items_and_a_reforger_at_its_fixed_price() {
        let _held = preview_sets(&[SetName::Vainglorious]);
        let s = opened(false, json!([]));
        let lots: Vec<String> =
            s.prompt_modes().into_iter().filter(|lot| !lot.ends_with(MARKET_RADIANT_SUFFIX)).collect();
        let reforger_price = options(&s)
            .into_iter()
            .find(|option| option.key == format!("mode:{REFORGER}"))
            .and_then(|option| option.cost);
        assert_eq!(reforger_price, Some(ITEM_SHOP_REFORGER_PRICE));
        let items: Vec<&String> = lots.iter().filter(|lot| lot.as_str() != REFORGER).collect();
        assert!(items.len() <= ITEM_SHOP_ITEM_LOTS as usize);
        for lot in nonempty(items, "the shop's Items") {
            assert!(card_def(lot).tags.contains(&Tag::Item), "{lot}");
        }
    }

    #[test]
    fn r7769010_its_purse_is_the_declared_gold_on_each_face() {
        let _held = preview_sets(&[SetName::Vainglorious]);
        for (radiant_face, gold) in [(false, 50), (true, 80)] {
            let s = opened(radiant_face, json!([]));
            let prompt = s.state().pending.as_ref().expect("the shop is open").prompt.clone();
            assert!(prompt.contains(&format!("{gold} gold")), "{prompt}");
        }
    }

    #[test]
    fn r1001_only_the_radiant_face_barters() {
        let _held = preview_sets(&[SetName::Vainglorious]);
        for radiant_face in [false, true] {
            let s = opened(radiant_face, json!([FILLER]));
            let sells = options(&s).iter().any(|option| option.cost.is_some_and(|cost| cost < 0));
            assert_eq!(sells, radiant_face);
        }
    }
}
