//! Vainglorious #101 VG Item Shop's engine pieces (E21, #7769; R7769010 to R7769012) on `vg-shop-` fixtures:
//! the night market in gold, a fixed-price lot sold on its base face, and the barter at the shop's price.

use jackioh_engine::subsystems::night_market::{
    MARKET_LEAVE_KEY, MarketShelf, item_shop_script, night_market_script, yuan_price,
};
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;
use jackioh_engine::view_for::view_for;

use crate::rules::fixtures::harness::{both, setup_catalog};

const SHOP: &str = "vg-shop-shop";
const YUAN_SHOP: &str = "vg-shop-yuan";
const ITEM_A: &str = "vg-shop-item-a";
const ITEM_B: &str = "vg-shop-item-b";
const ITEM_C: &str = "vg-shop-item-c";
const REFORGER: &str = "vg-shop-reforger";
const PLAIN: &str = "vg-shop-plain";
const FILLER: &str = "vg-shop-filler";

const GOLD: i32 = 50;
const RADIANT_GOLD: i32 = 80;
const REFORGER_PRICE: i32 = 5;
const ITEM_LOTS: i32 = 3;

fn def(index: u32, id: &str, tags: Value, rarity: &str, cost: i32, extra: Value) -> CardDef {
    let mut card = json!({
        "id": id,
        "index": index.to_string(),
        "name": format!("{id} (shop fixture)"),
        "set": "Core",
        "type": "Spell",
        "tags": tags,
        "rarity": rarity,
        "token": false,
        "cost": cost,
        "base": { "keywords": [], "text": id },
        "radiant": { "keywords": [], "text": id },
    });
    if let (Value::Object(card), Value::Object(extra)) = (&mut card, extra) {
        card.extend(extra);
    }
    json_as(card)
}

fn shelves() -> Vec<MarketShelf> {
    vec![
        MarketShelf::Pool {
            query: Box::new(json_as(json!({ "tags": ["Item"] }))),
            count: ITEM_LOTS,
        },
        MarketShelf::Priced {
            def_id: REFORGER.to_string(),
            count: 1,
            price: REFORGER_PRICE,
        },
    ]
}

fn register() {
    setup_catalog();
    let mut catalog: CardDefs = registered_catalog().clone();
    let gold = json!({ "params": [{ "key": "gold", "base": GOLD, "radiant": RADIANT_GOLD, "better": "up", "step": 10, "min": 10 }] });
    let yuan = json!({ "params": [{ "key": "yuan", "base": GOLD, "radiant": RADIANT_GOLD, "better": "up", "step": 10, "min": 10 }] });
    for card in [
        def(7769100, SHOP, json!([]), "Legendary", 0, gold),
        def(7769101, YUAN_SHOP, json!([]), "Legendary", 0, yuan),
        def(7769102, ITEM_A, json!(["Item"]), "Common", 1, json!({})),
        def(7769103, ITEM_B, json!(["Item"]), "Rare", 2, json!({})),
        def(7769104, ITEM_C, json!(["Item"]), "Epic", 1, json!({})),
        def(
            7769105,
            REFORGER,
            json!(["Token"]),
            "Token",
            3,
            json!({ "token": true, "printedRarity": "Legendary" }),
        ),
        def(7769106, PLAIN, json!([]), "Rare", 2, json!({})),
        def(7769107, FILLER, json!([]), "Common", 1, json!({})),
    ] {
        catalog.insert(card.id.clone(), card);
    }
    register_catalog(catalog);
    let mut scripts: IndexMap<String, CardScripts> = registered_scripts().clone();
    for (id, made) in [
        (SHOP, item_shop_script(&shelves())),
        (YUAN_SHOP, night_market_script(&shelves())),
    ] {
        scripts.insert(
            id.into(),
            both(Script {
                cry: Some(made.cry),
                resume: made.resume,
                ..Script::default()
            }),
        );
    }
    register_scripts(scripts);
}

/// p1's main phase with `shop` (Radiant on `radiant`) and `hand` in hand, the shop played and open.
fn opened(seed: &str, shop: &str, radiant: bool, hand: Value) -> Scenario {
    register();
    let mut cards = vec![json!({ "def": shop, "radiant": radiant })];
    cards.extend(hand.as_array().cloned().unwrap_or_default());
    let mut s = scenario(json!({
        "seed": seed,
        "active": "p1",
        "p1": { "hand": cards, "library": [FILLER, FILLER, FILLER] },
        "p2": { "hand": [FILLER], "library": [FILLER, FILLER, FILLER] },
    }));
    s.play(shop, json!({}));
    s
}

fn pending(s: &Scenario) -> PendingChoice {
    s.state().pending.clone().expect("the shop is open")
}

fn cost_of(s: &Scenario, key: &str) -> Option<i32> {
    pending(s)
        .options
        .iter()
        .find(|option| option.key == key)
        .and_then(|option| option.cost)
}

fn gains(events: &[GameEvent]) -> Vec<(GainedResource, i32)> {
    events
        .iter()
        .filter_map(|event| match event {
            GameEvent::ResourceGained { resource, amount, .. } => Some((*resource, *amount)),
            _ => None,
        })
        .collect()
}

mod r7769010_the_item_shop_is_the_night_market_in_gold {
    use super::*;

    #[test]
    fn r7769010_it_opens_with_its_gold_says_gold_and_reports_the_gain() {
        let s = opened("r7769010", SHOP, false, json!([]));
        let open = pending(&s);
        assert_eq!(open.kind, PromptKind::Market);
        assert_eq!(open.budget, Some(GOLD));
        assert_eq!(open.money, Some(MarketMoney::Gold));
        assert_eq!(open.prompt, format!("Item shop: {GOLD} gold"));
        let view = view_for(s.state(), P1);
        let Some(PendingView::ForYou(asked)) = view.pending else {
            panic!("p1 is asked");
        };
        assert_eq!(asked.money, Some(MarketMoney::Gold));
        assert_eq!(gains(s.events()), vec![(GainedResource::Gold, GOLD)]);
    }

    #[test]
    fn r7769010_its_radiant_face_opens_with_more_gold() {
        let s = opened("r7769010-radiant", SHOP, true, json!([]));
        assert_eq!(pending(&s).budget, Some(RADIANT_GOLD));
    }

    #[test]
    fn r7769010_the_night_market_keeps_yuan_and_names_no_money() {
        let s = opened("r7769010-yuan", YUAN_SHOP, false, json!([]));
        let open = pending(&s);
        assert_eq!(open.money, None);
        assert_eq!(open.prompt, format!("Night market: {GOLD} yuan"));
        assert_eq!(gains(s.events()), vec![(GainedResource::Yuan, GOLD)]);
    }

    #[test]
    fn r7769010_an_items_only_shelf_offers_items_alone_at_the_markets_prices() {
        let s = opened("r7769010-items", SHOP, false, json!([]));
        for item in [ITEM_A, ITEM_B, ITEM_C] {
            let price = yuan_price(def_of(None, item), false);
            assert_eq!(cost_of(&s, &format!("mode:{item}")), Some(price), "{item}");
        }
        assert!(cost_of(&s, &format!("mode:{PLAIN}")).is_none());
    }
}

mod r7769011_a_fixed_price_lot_sells_on_its_base_face_alone {
    use super::*;

    #[test]
    fn r7769011_the_reforger_costs_its_price_and_has_no_radiant_lot() {
        let mut s = opened("r7769011", SHOP, false, json!([]));
        assert_eq!(cost_of(&s, &format!("mode:{REFORGER}")), Some(REFORGER_PRICE));
        assert!(cost_of(&s, &format!("mode:{REFORGER}:radiant")).is_none());
        s.answer(json!([format!("mode:{REFORGER}")]));
        assert_eq!(pending(&s).budget, Some(GOLD - REFORGER_PRICE));
        assert_eq!(pending(&s).money, Some(MarketMoney::Gold));
        assert!(s.hand(P1).iter().any(|card| card.def_id == REFORGER));
        assert!(
            cost_of(&s, &format!("mode:{REFORGER}")).is_none(),
            "one copy sold"
        );
        s.answer(json!([MARKET_LEAVE_KEY]));
        assert!(s.state().pending.is_none());
    }
}

mod r7769012_the_barter_sells_a_hand_card_for_the_shops_price {
    use super::*;

    #[test]
    fn r7769012_a_radiant_shop_buys_a_hand_card_for_what_it_would_ask() {
        let mut s = opened("r7769012", SHOP, true, json!([PLAIN, REFORGER]));
        let plain = s
            .hand(P1)
            .into_iter()
            .find(|card| card.def_id == PLAIN)
            .expect("in hand");
        let reforger = s
            .hand(P1)
            .into_iter()
            .find(|card| card.def_id == REFORGER)
            .expect("in hand");
        let plain_price = yuan_price(def_of(None, PLAIN), false);
        assert_eq!(cost_of(&s, &format!("instance:{}", plain.id)), Some(-plain_price));
        assert_eq!(
            cost_of(&s, &format!("instance:{}", reforger.id)),
            Some(-REFORGER_PRICE),
            "the shop's own fixed price"
        );
        s.answer(json!([format!("instance:{}", plain.id)]));
        assert_eq!(pending(&s).budget, Some(RADIANT_GOLD + plain_price));
        assert_eq!(gains(s.last_events()), vec![(GainedResource::Gold, plain_price)]);
        assert!(s.hand(P1).iter().all(|card| card.def_id != PLAIN));
        assert!(s.state().players[P2].hand.len() == 1);
    }
}
