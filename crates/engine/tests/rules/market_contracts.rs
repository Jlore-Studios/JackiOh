//! The Marketplace's contracts (#10343, R10343017–R10343019): each open shop's contracts at the same price
//! every turn, Vainglorious's shop once a card adds a set of its, a Radiant buy at twice the price, and a
//! Discover's odds (R10343018). Fixture defs stand in for the eight tokens and for the cards a contract weighs.

use jackioh_engine::catalog::{ShippedCatalog, with_shipped};
use jackioh_engine::config::{MARKETPLACE_OFFERS_PER_TURN, MARKETPLACE_SHELVES};
use jackioh_engine::effects::{add_market_lot, discover_from_catalog, gain_market_credits};
use jackioh_engine::market_auras::add_market_set;
use jackioh_engine::testkit::*;
use jackioh_engine::view_for::view_for;

use crate::rules::fixtures::catalog::spell_def;
use crate::rules::fixtures::harness::{next_nonce, run_effect, setup_catalog};

const P1: PlayerId = PlayerId::P1;
const P2: PlayerId = PlayerId::P2;
/// A shop's lots in order, the cheap contract twice, by its place in the shelf's contracts, and their prices.
const LOTS: [(usize, i32); 5] = [(0, 18), (0, 18), (1, 36), (2, 60), (3, 100)];
/// A Core card a lot of its own sells.
const EXTRA: &str = "fx-contract-extra";
const EXTRA_PRICE: i32 = 20;

/// The eight tokens as script-less (0) Spells beside the fixture catalog, and no table of the testkit's.
fn board(seed: &str) -> GameState {
    setup_catalog();
    let mut catalog = registered_catalog().clone();
    let ids = MARKETPLACE_SHELVES
        .iter()
        .flat_map(|shelf| shelf.contracts)
        .map(|contract| contract.def_id);
    for (index, id) in ids.enumerate() {
        let index = 10_343_100 + index as i32;
        let def = spell_def(
            index,
            json!({ "id": id, "name": id, "cost": 0, "token": true, "rarity": "Token" }),
        );
        catalog.insert(def.id.clone(), def);
    }
    let extra = spell_def(10_343_200, json!({ "id": EXTRA, "name": "Extra", "cost": 2 }));
    catalog.insert(extra.id.clone(), extra);
    register_catalog(catalog);
    let side = json!({ "hand": ["fx-1"], "library": ["fx-2", "fx-3", "fx-4"] });
    scenario(json!({ "seed": seed, "active": "p1", "p1": side, "p2": side }))
        .state()
        .clone()
}

/// `board` with `amount` Credits gained by p1, the shops open.
fn open(seed: &str, amount: i32) -> GameState {
    let mut state = board(seed);
    run_effect(
        &mut state,
        gain_market_credits(json_as(json!({ "amount": amount }))),
        P1,
    );
    state
}

fn start_turn_of(state: &mut GameState, player: PlayerId) {
    state.active = player;
    let (mut events, mut rng) = events_and_rng(state);
    {
        let mut sink = EngineSink::new(state, &mut events, &mut rng);
        jackioh_engine::turn::start_turn(&mut sink, player);
    }
    state.rng_cursor = rng.cursor();
}

fn lots(state: &GameState, player: PlayerId) -> Vec<MarketOffer> {
    let market = state.marketplace.as_ref().expect("the Marketplace is open");
    offered_to(market, player)
        .map(|(_, offer)| offer.clone())
        .collect()
}

/// The shelf's lots as (def, price, shop).
fn shelf_lots(at: usize) -> Vec<(String, i32, Option<MarketShop>)> {
    let shelf = &MARKETPLACE_SHELVES[at];
    LOTS.iter()
        .map(|(kind, price)| {
            (
                shelf.contracts[*kind].def_id.to_string(),
                *price,
                Some(shelf.shop),
            )
        })
        .collect()
}

fn read(offers: &[MarketOffer]) -> Vec<(String, i32, Option<MarketShop>)> {
    offers
        .iter()
        .map(|offer| (offer.def_id.clone(), offer.price, offer.shop))
        .collect()
}

fn deal(state: &GameState, player: PlayerId, offer: i32, radiant: Option<bool>) -> ReduceResult {
    reduce(
        state,
        &Action::new(ActionBody::MarketBuy { offer, radiant }, player, next_nonce()),
    )
}

/// The buys `legal_actions` lists for p1, as (offer, Radiant).
fn listed(state: &GameState) -> Vec<(i32, bool)> {
    legal_actions(state, P1)
        .into_iter()
        .filter_map(|body| match body {
            ActionBody::MarketBuy { offer, radiant } => Some((offer, radiant == Some(true))),
            _ => None,
        })
        .collect()
}

#[test]
fn r10343017_every_turn_offers_each_player_the_same_five_contracts() {
    let mut state = open("r10343017-same", 40);
    for player in [P1, P2] {
        assert_eq!(
            read(&lots(&state, player)),
            shelf_lots(0),
            "{player:?} as it opens"
        );
    }
    for turn in 0..3 {
        for player in [P2, P1] {
            start_turn_of(&mut state, player);
            let offers = lots(&state, player);
            assert_eq!(read(&offers), shelf_lots(0), "turn {turn}, {player:?}");
            assert!(offers.iter().all(|offer| {
                offer.radiant.is_none()
                    && offer.buffs.is_none()
                    && offer.stock == 1
                    && offer.base == offer.price
            }));
        }
    }
}

#[test]
fn r10343017_a_contract_bought_is_back_at_its_owners_next_turn_and_costs_0() {
    let state = open("r10343017-restock", 40);
    let out = deal(&state, P1, 1, None);
    assert_eq!(out.error, None);
    let mut after = out.state;
    assert_eq!(after.players[P1].market_credits, Some(22));
    let bought = after.players[P1].hand.last().expect("the contract").clone();
    assert_eq!(bought.def_id, MARKETPLACE_SHELVES[0].contracts[0].def_id);
    assert_eq!((bought.radiant, bought.cost_override), (false, Some(0)));
    assert_eq!(
        listed(&after),
        [(0, false)],
        "its one copy is gone; the other cheap one is left"
    );
    start_turn_of(&mut after, P2);
    assert_eq!(
        lots(&after, P1)[1].bought[P1],
        1,
        "nothing restocks on the other's turn"
    );
    start_turn_of(&mut after, P1);
    assert_eq!(lots(&after, P1)[1].bought[P1], 0);
}

#[test]
fn r10343017_a_set_added_opens_its_shop_of_covenants_for_that_player() {
    for set in [SetName::Vainglorious, SetName::VaingloriousPlus] {
        let mut state = open("r10343017-covenants", 40);
        add_market_set(&mut state, P1, set);
        assert_eq!(
            read(&lots(&state, P1)),
            shelf_lots(0),
            "from the next turn (R7769004)"
        );
        start_turn_of(&mut state, P2);
        start_turn_of(&mut state, P1);
        let both: Vec<_> = shelf_lots(0).into_iter().chain(shelf_lots(1)).collect();
        assert_eq!(read(&lots(&state, P1)), both, "{set:?}");
        assert_eq!(read(&lots(&state, P2)), shelf_lots(0), "{set:?}: p2's stays");
    }
}

#[test]
fn r10343017_an_effects_lot_stays_beside_the_contracts() {
    let mut state = open("r10343017-lot", 40);
    run_effect(
        &mut state,
        add_market_lot(json_as(json!({ "pool": [EXTRA], "price": EXTRA_PRICE }))),
        P1,
    );
    start_turn_of(&mut state, P1);
    let offers = lots(&state, P1);
    assert_eq!(offers.len(), LOTS.len() + 1);
    let extra = offers
        .iter()
        .find(|offer| offer.def_id == EXTRA)
        .expect("the lot");
    assert_eq!(
        (extra.price, extra.shop, extra.fixed),
        (EXTRA_PRICE, None, Some(true))
    );
}

#[test]
fn r10343017_r767000_an_older_versions_games_still_roll_cards() {
    let state = board("r10343017-older");
    let older = || ShippedCatalog::new("v0.0.0-test", registered_catalog().clone(), registered_scripts());
    let opened_under = |shipped: ShippedCatalog| {
        let shipped: &'static ShippedCatalog = Box::leak(Box::new(shipped));
        with_shipped(Some(shipped), || {
            let mut state = state.clone();
            run_effect(
                &mut state,
                gain_market_credits(json_as(json!({ "amount": 5 }))),
                P1,
            );
            state
        })
    };
    assert_eq!(read(&lots(&opened_under(older()), P1)), shelf_lots(0));
    let rolled = lots(&opened_under(older().with_rolled_market_cards()), P1);
    assert!(rolled.len() <= MARKETPLACE_OFFERS_PER_TURN as usize);
    assert!(rolled.iter().all(|offer| offer.shop.is_none()), "{rolled:?}");
}

#[test]
fn r10343019_a_radiant_buy_costs_twice_and_adds_the_contract_radiant() {
    let state = open("r10343019-buy", 200);
    for (offer, (_, price)) in LOTS.iter().enumerate() {
        let out = deal(&state, P1, offer as i32, Some(true));
        assert_eq!(out.error, None);
        assert_eq!(out.state.players[P1].market_credits, Some(200 - 2 * price));
        let bought = out.state.players[P1].hand.last().expect("the contract");
        assert_eq!((bought.radiant, bought.cost_override), (true, Some(0)));
        assert!(out.events.iter().any(|event| matches!(
            event,
            GameEvent::MarketBought { radiant: Some(true), credits, .. } if *credits == 2 * price
        )));
        let again = deal(&out.state, P1, offer as i32, None);
        assert!(again.error.is_some(), "either buy takes the one copy");
    }
}

#[test]
fn r10343019_the_listing_the_refusal_and_the_view_agree_on_each_buy() {
    // 40 Credits: the cheap ones either way, the professional one plain, the rest neither.
    let mut state = open("r10343019-agree", 40);
    run_effect(
        &mut state,
        add_market_lot(json_as(json!({ "pool": [EXTRA], "price": EXTRA_PRICE }))),
        P1,
    );
    assert_eq!(
        listed(&state),
        [
            (0, false),
            (0, true),
            (1, false),
            (1, true),
            (2, false),
            (5, false)
        ]
    );
    let view = view_for(&state, P1).marketplace.expect("open");
    for offer in &view.offers {
        for (radiant, reason) in [(None, &offer.reason), (Some(true), &offer.radiant_reason)] {
            let refused = deal(&state, P1, offer.offer, radiant).error;
            if radiant.is_some() && offer.radiant_price.is_none() {
                assert_eq!(refused.as_deref(), Some("Extra has no Radiant price"));
                continue;
            }
            assert_eq!(&refused, reason, "{}, Radiant {radiant:?}", offer.def_id);
        }
    }
    let prices: Vec<Option<i32>> = view.offers.iter().map(|offer| offer.radiant_price).collect();
    assert_eq!(prices, [Some(36), Some(36), Some(72), Some(120), Some(200), None]);
}

// R10343018

/// Ten equal cards, one of them weighing 9 and two of them guests.
const POOL: [&str; 10] = [
    "fx-odds-0",
    "fx-odds-1",
    "fx-odds-2",
    "fx-odds-3",
    "fx-odds-4",
    "fx-odds-5",
    "fx-odds-6",
    "fx-odds-7",
    "fx-odds-8",
    "fx-odds-9",
];
const HEAVY: &str = "fx-odds-3";
const GUESTS: [&str; 2] = ["fx-odds-8", "fx-odds-9"];
const DEALS: usize = 400;

/// What one Discover of `POOL` with `odds` offers p1, over `DEALS` seeds.
fn offers_with(odds: Value) -> Vec<Vec<String>> {
    let mut state = board("r10343018-odds");
    let mut catalog = registered_catalog().clone();
    for (index, id) in POOL.iter().enumerate() {
        let def = spell_def(10_343_300 + index as i32, json!({ "id": id, "name": id }));
        catalog.insert(def.id.clone(), def);
    }
    register_catalog(catalog);
    (0..DEALS)
        .map(|seed| {
            state.seed = format!("r10343018-{seed}");
            let mut dealt = state.clone();
            let discover = discover_from_catalog(json_as(json!({
                "step": "picked", "query": { "defId": POOL }, "odds": odds,
            })));
            run_effect(&mut dealt, discover, P1);
            let pending = dealt.pending.expect("a Discover");
            pending
                .options
                .iter()
                .map(|option| option.key.trim_start_matches("mode:").to_string())
                .collect()
        })
        .collect()
}

#[test]
fn r10343018_a_card_of_a_weighted_group_is_offered_that_many_times_as_often() {
    let dealt = offers_with(json!({ "weighted": [{ "cards": { "defId": [HEAVY] }, "weight": 9 }] }));
    let first = |id: &str| {
        dealt
            .iter()
            .filter(|offer| offer.iter().any(|shown| shown == id))
            .count()
    };
    assert!(
        dealt
            .iter()
            .all(|offer| offer.len() == 3
                && offer.iter().collect::<std::collections::BTreeSet<_>>().len() == 3)
    );
    // One draw takes it half the time, so three do 7 times in 8; a plain card fills 1 of 9 of what is left.
    assert!((320..=380).contains(&first(HEAVY)), "{}", first(HEAVY));
    for id in POOL.iter().filter(|id| **id != HEAVY) {
        assert!((60..=130).contains(&first(id)), "{id}: {}", first(id));
    }
}

#[test]
fn r10343018_guests_fill_one_slot_at_most_at_their_own_chance_and_no_other() {
    let dealt = offers_with(json!({ "guest": { "defIds": GUESTS, "percent": 50 } }));
    let guests = |offer: &Vec<String>| offer.iter().filter(|id| GUESTS.contains(&id.as_str())).count();
    assert!(dealt.iter().all(|offer| offer.len() == 3 && guests(offer) <= 1));
    let with: Vec<&Vec<String>> = dealt.iter().filter(|offer| guests(offer) == 1).collect();
    assert!((160..=240).contains(&with.len()), "{} of {DEALS}", with.len());
    for guest in GUESTS {
        let shown = with
            .iter()
            .filter(|offer| offer.iter().any(|id| id == guest))
            .count();
        assert!(shown > with.len() / 3, "{guest}: {shown} of {}", with.len());
    }
    for slot in 0..3 {
        let at = with
            .iter()
            .filter(|offer| GUESTS.contains(&offer[slot].as_str()))
            .count();
        assert!(
            at > with.len() / 5,
            "a guest in slot {slot}: {at} of {}",
            with.len()
        );
    }
    let none = offers_with(json!({ "guest": { "defIds": GUESTS, "percent": 0 } }));
    assert!(none.iter().all(|offer| guests(offer) == 0), "no other way in");
}
