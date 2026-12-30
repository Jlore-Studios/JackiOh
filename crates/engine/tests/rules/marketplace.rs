//! Stinkyscape's Marketplace (#1853, R1853000–R1853005; #2250, R2250002; #3047, R3047000–R3047004; #7580,
//! R7580001–R7580003): its opening, each turn start's offers from a count-weighted lot table, prices, Buffs
//! drawn at the roll and shown to their owner, Resource quotes in braces (a `paysCredits` card's too,
//! R4410000), `marketBuy` at (0), `marketSell` refused (R4410000), and effect lots.

use jackioh_engine::effects::{
    add_market_lot, cast, discard_hand, discard_random, discard_resource, gain_market_credits,
    gain_resources, upgrade,
};
use jackioh_engine::rng::rare_side_roll;
use jackioh_engine::testkit::*;
use jackioh_engine::view_for::{HIDDEN_ID, view_for};

use crate::rules::fixtures::catalog::spell_def;
use crate::rules::fixtures::harness::{new_game, next_nonce, run_effect, setup_catalog, spread, types_of};
use crate::rules::fixtures::marketplace::*;
use crate::rules::fixtures::resources::*;

const P1: PlayerId = PlayerId::P1;
const P2: PlayerId = PlayerId::P2;

fn register() {
    setup_catalog();
    register_catalog(marketplace_catalog(resources_catalog(
        registered_catalog().clone(),
    )));
    let mut scripts = registered_scripts();
    scripts.extend(RESOURCE_SCRIPTS.clone());
    register_scripts(scripts);
    register_marketplace_table(MARKET_TABLE);
}

/// Turn 9, `active`'s main phase; a vanilla Unit and a library a side, so no turn ends by itself (§2.5).
fn board(seed: &str, active: &str, p1: Value, p2: Value) -> GameState {
    register();
    let side = |extra: Value| {
        spread(
            json!({ "hand": ["fx-1"], "library": ["fx-2", "fx-3", "fx-4"] }),
            extra,
        )
    };
    scenario(json!({ "seed": seed, "active": active, "p1": side(p1), "p2": side(p2) }))
        .state()
        .clone()
}

/// `player` gains `amount` Credits, opening the Marketplace.
fn credits(state: &mut GameState, player: PlayerId, amount: i32) -> Vec<GameEvent> {
    run_effect(
        state,
        gain_market_credits(json_as(json!({ "amount": amount }))),
        player,
    )
}

/// `turn::start_turn` for `player`, made active.
fn start_turn_of(state: &mut GameState, player: PlayerId) {
    state.active = player;
    let (mut events, mut rng) = events_and_rng(state);
    {
        let mut sink = EngineSink::new(state, &mut events, &mut rng);
        jackioh_engine::turn::start_turn(&mut sink, player);
    }
    state.rng_cursor = rng.cursor();
}

fn market(state: &GameState) -> &Marketplace {
    state.marketplace.as_ref().expect("the Marketplace is open")
}

/// `player`'s rolled offers in order, each with its buy index (its place in `offered_to`, R2250002).
fn own_offers(state: &GameState, player: PlayerId) -> Vec<(i32, MarketOffer)> {
    offered_to(market(state), player)
        .enumerate()
        .filter(|(_, (_, offer))| offer.fixed.is_none())
        .map(|(at, (_, offer))| (at as i32, offer.clone()))
        .collect()
}

/// The buy index of the lot an effect added for `player` (R1853005).
fn fixed_offer(state: &GameState, player: PlayerId) -> i32 {
    offered_to(market(state), player)
        .position(|(_, offer)| offer.fixed == Some(true))
        .expect("the lot an effect added") as i32
}

fn slot_of(state: &GameState, player: PlayerId, offer: i32) -> usize {
    offered_to(market(state), player)
        .nth(offer as usize)
        .map(|(at, _)| at)
        .expect("a lot offered to the player")
}

fn buy_of(offer: i32) -> ActionBody {
    ActionBody::MarketBuy { offer }
}

fn sell_of(id: &str) -> ActionBody {
    ActionBody::MarketSell {
        instance_id: id.to_string(),
    }
}

fn deal(state: &GameState, player: PlayerId, body: ActionBody) -> ReduceResult {
    reduce(state, &Action::new(body, player, next_nonce()))
}

fn buy(state: &GameState, player: PlayerId, offer: i32) -> ReduceResult {
    deal(state, player, buy_of(offer))
}

fn sell(state: &GameState, player: PlayerId, id: &str) -> ReduceResult {
    deal(state, player, sell_of(id))
}

fn buys_listed(state: &GameState, player: PlayerId) -> Vec<i32> {
    legal_actions(state, player)
        .into_iter()
        .filter_map(|action| match action {
            ActionBody::MarketBuy { offer } => Some(offer),
            _ => None,
        })
        .collect()
}

fn sales_listed(state: &GameState, player: PlayerId) -> Vec<String> {
    legal_actions(state, player)
        .into_iter()
        .filter_map(|action| match action {
            ActionBody::MarketSell { instance_id } => Some(instance_id),
            _ => None,
        })
        .collect()
}

/// The lot `offer` in `viewer`'s view; `None` if closed or not theirs.
fn offer_view(state: &GameState, viewer: PlayerId, offer: i32) -> Option<MarketOfferView> {
    view_for(state, viewer)
        .marketplace?
        .offers
        .into_iter()
        .find(|view| view.offer == offer)
}

fn resource_ids() -> Vec<&'static str> {
    RESOURCES.iter().map(|(id, _)| *id).collect()
}

fn is_fixture_resource(def_id: &str) -> bool {
    resource_ids().contains(&def_id)
}

#[test]
fn r1853000_r2250002_the_first_resource_gained_opens_it_and_rolls_each_player_their_offers() {
    let mut state = board("r1853000-resource", "p1", json!({}), json!({}));
    assert!(state.marketplace.is_none(), "closed before anything is gained");
    assert!(view_for(&state, P1).marketplace.is_none());
    let events = run_effect(
        &mut state,
        gain_resources(json_as(json!({ "count": 1, "pool": [COMMON_A] }))),
        P1,
    );
    // R7769005: the Resource gained is reported after it lands; opening adds nothing of its own.
    assert_eq!(
        types_of(&events),
        vec![GameEventType::AddedToHand, GameEventType::ResourceGained],
        "opening reports nothing of its own"
    );
    for player in [P1, P2] {
        let own = own_offers(&state, player);
        assert_eq!(own.len() as i32, MARKETPLACE_OFFERS_PER_TURN, "{player:?}");
        // Each view lists only its own player's offers.
        let shown: Vec<i32> = view_for(&state, player)
            .marketplace
            .expect("both players' views carry it")
            .offers
            .into_iter()
            .map(|view| view.offer)
            .collect();
        assert_eq!(
            shown,
            own.iter().map(|(at, _)| *at).collect::<Vec<_>>(),
            "{player:?}"
        );
    }
    assert_eq!(market(&state).offers[0].owner, Some(P1));
    assert_eq!(
        market(&state).offers.last().map(|offer| offer.owner),
        Some(Some(P2))
    );
}

#[test]
fn r1853000_credits_open_it_and_nothing_else_does() {
    let fresh = new_game("r1853000-fresh", None);
    let json = serde_json::to_value(&fresh).expect("a state serializes");
    assert!(json.get("marketplace").is_none(), "a new game has no Marketplace");

    // A Resource the setup lays out is no gain, nor is a gain of no Credits.
    let mut state = board("r1853000-credits", "p1", json!({ "hand": [COMMON_A] }), json!({}));
    assert!(credits(&mut state, P1, 0).is_empty());
    let json = serde_json::to_value(&state).expect("a state serializes");
    assert!(json.get("marketplace").is_none());
    for viewer in [P1, P2] {
        let view = serde_json::to_value(view_for(&state, viewer)).expect("a view serializes");
        assert!(view.get("marketplace").is_none(), "{viewer:?}'s view");
    }

    let events = credits(&mut state, P2, 20);
    // R7769005: the gain is reported after the count.
    assert_eq!(
        events,
        vec![
            GameEvent::MarketCreditsChanged {
                player: P2,
                value: 20
            },
            GameEvent::ResourceGained {
                player: P2,
                resource: GainedResource::Credits,
                amount: 20
            }
        ]
    );
    assert!(state.marketplace.is_some(), "the first Credits open it");
    assert!(view_for(&state, P1).marketplace.is_some(), "for both players");
}

#[test]
fn r1853001_r2250002_a_roll_draws_four_different_cards_by_the_lots_counts() {
    let state = board("r2250002-roll", "p1", json!({}), json!({}));
    let mut rng = Rng::new("r2250002-roll-draws", 0);
    const ROLLS: i32 = 4_000;
    let mut first: IndexMap<String, i32> = IndexMap::new();
    for _ in 0..ROLLS {
        let offers = roll_offers(&state, &mut rng, MARKET_TABLE, P1);
        assert_eq!(offers.len() as i32, MARKETPLACE_OFFERS_PER_TURN);
        let ids: IndexSet<&str> = offers.iter().map(|offer| offer.def_id.as_str()).collect();
        assert_eq!(ids.len(), offers.len(), "the offers differ: {ids:?}");
        for offer in &offers {
            assert!(MARKET_CARDS.contains(&offer.def_id.as_str()), "{offer:?}");
            assert!(!is_fixture_resource(&offer.def_id), "no Resource is offered");
            assert_eq!(offer.owner, Some(P1));
            assert_eq!(offer.stock, MARKETPLACE_OFFER_STOCK);
            assert_eq!(offer.bought, PerPlayer::new(0, 0));
            assert_eq!(offer.fixed, None);
        }
        *first.entry(offers[0].def_id.clone()).or_default() += 1;
    }
    // The first draw: the named three by 2, the (4) Unit alone by 1, the four Boss-X cards by 1; a four-card
    // pool, so each four-offer roll offers all (R3047000).
    let total = f64::from(4);
    let share = |lot: f64| lot / total;
    let expected = [
        (FREE, share(2.0) / 3.0 + share(1.0) / 4.0),
        (FOUR, share(2.0) / 3.0 + share(1.0) + share(1.0) / 4.0),
        (FIVE, share(2.0) / 3.0 + share(1.0) / 4.0),
        (CHAOS, share(1.0) / 4.0),
    ];
    for (id, chance) in expected {
        let seen = f64::from(first.get(id).copied().unwrap_or(0)) / f64::from(ROLLS);
        assert!(
            (seen - chance).abs() <= 0.03,
            "{id} comes first {seen} of the time against {chance}"
        );
    }
}

/// R10232001: `player` with `amount` Credits rolls their offers.
fn rolled_with(state: &GameState, rng: &mut Rng, amount: Option<i32>) -> Vec<MarketOffer> {
    let mut rich = state.clone();
    rich.players[P1].market_credits = amount;
    roll_offers(&rich, rng, MARKET_TABLE, P1)
}

fn dearest_face(def_id: &str) -> i32 {
    let def = &registered_catalog()[def_id];
    market_card_price(def, false).max(market_card_price(def, true))
}

#[test]
fn r10232001_no_offer_asks_30_credits_less_than_its_player_holds() {
    let state = board("r10232001-floor", "p1", json!({}), json!({}));
    let mut dearest: Vec<i32> = MARKET_CARDS.iter().map(|id| dearest_face(id)).collect();
    dearest.sort_unstable_by(|a, b| b.cmp(a));
    let mut rng = Rng::new("r10232001-floor-draws", 0);
    for floor in 1..=dearest[0] + 5 {
        let reach = dearest.iter().filter(|price| **price >= floor).count();
        for _ in 0..40 {
            let offers = rolled_with(&state, &mut rng, Some(MARKETPLACE_OFFER_FLOOR_GAP + floor));
            assert_eq!(
                offers.len() as i32,
                MARKETPLACE_OFFERS_PER_TURN,
                "four offers still"
            );
            for (at, offer) in offers.iter().enumerate() {
                let asked = dearest_face(&offer.def_id);
                if at < reach {
                    assert!(offer.price >= floor, "floor {floor}: {offer:?}");
                } else {
                    // Too few reach it: the dearest left, each on its dearer face.
                    assert_eq!(asked, dearest[at], "floor {floor}: {offer:?}");
                    assert_eq!(offer.radiant, Some(true));
                }
            }
        }
    }
}

#[test]
fn r10232001_a_player_with_30_credits_or_fewer_is_offered_every_card_as_before() {
    let state = board("r10232001-poor", "p1", json!({}), json!({}));
    for seed in 0..40 {
        let seed = format!("r10232001-poor-{seed}");
        let roll = |amount| rolled_with(&state, &mut Rng::new(&seed, 0), amount);
        let unheld = roll(None);
        for amount in [0, 1, MARKETPLACE_OFFER_FLOOR_GAP] {
            assert_eq!(roll(Some(amount)), unheld);
        }
    }
}

#[test]
fn r1853001_a_lot_is_radiant_one_time_in_five() {
    let state = board("r1853001-radiant", "p1", json!({}), json!({}));
    let mut rng = Rng::new("r1853001-radiant-rolls", 0);
    let (mut lots, mut radiant) = (0, 0);
    for _ in 0..2_000 {
        let offers = roll_offers(&state, &mut rng, MARKET_TABLE, P1);
        lots += offers.len();
        radiant += offers.iter().filter(|offer| offer.radiant == Some(true)).count();
    }
    let share = radiant as f64 / lots as f64;
    assert!(
        (0.17..=0.23).contains(&share),
        "a lot is Radiant {MARKETPLACE_RADIANT_CHANCE} of the time, got {share}"
    );
}

#[test]
fn r2250002_each_turn_start_rolls_that_player_new_offers_and_leaves_the_others() {
    let mut state = board("r2250002-turns", "p1", json!({}), json!({}));
    credits(&mut state, P1, 500);
    let (first, _) = own_offers(&state, P1)[0].clone();
    let bought = buy(&state, P1, first);
    assert_eq!(bought.error, None);
    let mut state = bought.state;
    let p1_before = own_offers(&state, P1);
    assert_eq!(p1_before[0].1.bought[P1], 1);

    // p2's turn starts: p2's offers reroll, p1's stay, bought copy and all.
    let p2_before = own_offers(&state, P2);
    start_turn_of(&mut state, P2);
    let p1_kept: Vec<MarketOffer> = own_offers(&state, P1)
        .into_iter()
        .map(|(_, offer)| offer)
        .collect();
    assert_eq!(
        p1_kept,
        p1_before
            .iter()
            .map(|(_, offer)| offer.clone())
            .collect::<Vec<_>>()
    );
    assert_eq!(own_offers(&state, P2).len() as i32, MARKETPLACE_OFFERS_PER_TURN);
    assert_ne!(
        own_offers(&state, P2)
            .into_iter()
            .map(|(_, offer)| offer)
            .collect::<Vec<_>>(),
        p2_before.into_iter().map(|(_, offer)| offer).collect::<Vec<_>>(),
        "p2's offers are fresh"
    );

    // p1's turn starts: its old offers go, four fresh unbought ones follow.
    start_turn_of(&mut state, P1);
    let fresh = own_offers(&state, P1);
    assert_eq!(fresh.len() as i32, MARKETPLACE_OFFERS_PER_TURN);
    assert!(
        fresh
            .iter()
            .all(|(_, offer)| offer.bought == PerPlayer::new(0, 0))
    );
    assert_eq!(
        market(&state).offers.len() as i32,
        2 * MARKETPLACE_OFFERS_PER_TURN,
        "each player's four, no more"
    );
}

#[test]
fn r1853001_the_same_seed_rolls_the_same_offering() {
    let open = |seed: &str| -> GameState {
        let mut state = board(seed, "p1", json!({}), json!({}));
        let cursor = state.rng_cursor;
        credits(&mut state, P1, 20);
        assert!(state.rng_cursor > cursor, "the roll draws from the match rng");
        state
    };
    let (one, two) = (open("r1853001-seed"), open("r1853001-seed"));
    assert_eq!(market(&one), market(&two));
}

/// #9450: a held pool shift moves a set lot without the `pool-probe` feature, so a pull request's tests see
/// what the daily probe does.
#[test]
fn a_held_pool_shift_rotates_the_marketplaces_set_lots() {
    const SET_TABLE: &[MarketLot] = &[MarketLot {
        pool: MarketPool::Set(SetName::BossX),
        count: 1,
    }];
    let state = board("held-pool-shift", "p1", json!({}), json!({}));
    let cards: Vec<String> = registered_catalog()
        .values()
        .filter(|def| MARKET_CARDS.contains(&def.id.as_str()))
        .map(|def| def.id.clone())
        .collect();
    assert_eq!(cards.len(), MARKET_CARDS.len());
    for seed in ["held-pool-shift-0", "held-pool-shift-1", "held-pool-shift-2"] {
        let first_place = |shift: usize| {
            let first = with_pool_shift(shift, || {
                roll_offers(&state, &mut Rng::new(seed, 0), SET_TABLE, P1)[0]
                    .def_id
                    .clone()
            });
            cards
                .iter()
                .position(|id| *id == first)
                .expect("a card of the set")
        };
        assert_eq!(first_place(1), (first_place(0) + 1) % cards.len(), "{seed}");
    }
}

#[test]
fn r1853002_the_price_rule_and_an_offer_moves_within_a_tenth_as_it_is_rolled() {
    register();
    let price = |id: &str, radiant: bool| market_card_price(def_of(None, id), radiant);
    // R3951003: each marked up to 108% of the designer's, to the nearest Credit.
    assert_eq!(price(FREE, false), 9, "a (0) card's 8 (R3047000)");
    assert_eq!(price(CHAOS, false), 16, "15");
    assert_eq!(price(FOUR, false), 49, "45");
    assert_eq!(
        price(FIVE, false),
        65,
        "(5) is 45 and 15 for the mana past (4), 60"
    );
    assert_eq!(price(FIVE, true), 130, "twice that on a Radiant lot");

    let state = board("r1853002-rule", "p1", json!({}), json!({}));
    let mut rng = Rng::new("r1853002-rule-rolls", 0);
    let mut moved = false;
    for _ in 0..50 {
        for offer in roll_offers(&state, &mut rng, MARKET_TABLE, P1) {
            let base = tuned_price(
                price(&offer.def_id, offer.radiant == Some(true)),
                offer.buffs.unwrap_or(0),
            );
            assert_eq!(offer.base, base, "{offer:?}");
            let spread = base / MARKETPLACE_PRICE_SPREAD_DIVISOR;
            assert!(
                (base - spread..=base + spread).contains(&offer.price),
                "{offer:?} moves within a tenth of its base"
            );
            moved |= offer.price != offer.base;
        }
    }
    assert!(moved, "prices move as they are rolled");

    // A rolled offer's price stays until the offer goes.
    let mut state = board("r1853002-kept", "p1", json!({}), json!({}));
    credits(&mut state, P1, 20);
    let mine = own_offers(&state, P1);
    start_turn_of(&mut state, P2);
    assert_eq!(own_offers(&state, P1), mine, "p2's turn moves no price of p1's");
}

#[test]
fn r1853002_r2250001_quotes_move_each_turn_and_a_discarded_resource_fetches_this_turns() {
    let mut state = board(
        "r1853002-quotes",
        "p1",
        json!({ "hand": ["fx-1", RARE, { "def": RARE, "radiant": true }] }),
        json!({}),
    );
    credits(&mut state, P2, 20);
    let mut sorted = resource_ids();
    sorted.sort();
    let mut rare_quotes: Vec<(i32, i32)> = Vec::new();
    for turn in 0..4 {
        let quotes = &market(&state).quotes;
        let ids: Vec<&str> = quotes.iter().map(|quote| quote.def_id.as_str()).collect();
        assert_eq!(ids, sorted, "every Resource is quoted, in sorted order");
        for quote in quotes {
            assert!((BASE_SELL.0..=BASE_SELL.1).contains(&quote.base), "{quote:?}");
            assert!(
                (RADIANT_SELL.0..=RADIANT_SELL.1).contains(&quote.radiant),
                "{quote:?}"
            );
            if quote.def_id == RARE {
                rare_quotes.push((quote.base, quote.radiant));
            }
        }
        start_turn_of(&mut state, if turn % 2 == 0 { P2 } else { P1 });
    }
    assert!(
        rare_quotes.iter().any(|quote| *quote != rare_quotes[0]),
        "sell prices move from turn to turn: {rare_quotes:?}"
    );

    // While open, the Marketplace pays a discarded Resource this turn's quote.
    let quote = market(&state)
        .quotes
        .iter()
        .find(|quote| quote.def_id == RARE)
        .cloned()
        .expect("the Rare is quoted");
    let before = state.players[P1].market_credits.unwrap_or(0);
    run_effect(
        &mut state,
        discard_resource(json_as(json!({ "defIds": [RARE] }))),
        P1,
    );
    let after_base = state.players[P1].market_credits.unwrap_or(0);
    assert_eq!(after_base - before, quote.base, "the base face's quote");
    run_effect(
        &mut state,
        discard_resource(json_as(json!({ "defIds": [RARE] }))),
        P1,
    );
    assert_eq!(
        state.players[P1].market_credits.unwrap_or(0) - after_base,
        quote.radiant,
        "the Radiant face's quote"
    );
}

#[test]
fn r1853003_a_buy_pays_credits_not_mana_and_arrives_hidden() {
    let mut state = board("r1853003-buy", "p1", json!({}), json!({}));
    credits(&mut state, P1, 200);
    let (at, offer) = own_offers(&state, P1)[0].clone();
    let mana = state.players[P1].mana.current;
    assert!(buys_listed(&state, P1).contains(&at));
    let out = buy(&state, P1, at);
    assert_eq!(out.error, None);
    // The lot's Buffs follow the card's arrival, an event each (R3047003).
    let mut expected = vec![
        GameEventType::MarketBought,
        GameEventType::MarketCreditsChanged,
        GameEventType::AddedToHand,
    ];
    expected.extend((0..offer.buffs.unwrap_or(0)).map(|_| GameEventType::Upgraded));
    assert_eq!(types_of(&out.events), expected);
    let after = &out.state;
    assert_eq!(after.players[P1].market_credits, Some(200 - offer.price));
    assert_eq!(after.players[P1].mana.current, mana, "no mana is paid");
    let GameEvent::MarketBought {
        instance_id,
        def_id,
        radiant,
        credits: paid,
        ..
    } = &out.events[0]
    else {
        panic!("the buy first");
    };
    assert_eq!(
        (def_id.as_str(), *paid, *radiant),
        (offer.def_id.as_str(), offer.price, offer.radiant)
    );
    let card = find_instance(after, instance_id).expect("the card bought exists");
    assert_eq!(card.zone, Zone::Hand { player: P1 });
    assert_eq!(card.radiant, offer.radiant == Some(true), "on the offer's face");
    assert_eq!(
        offer_view(after, P1, at).map(|view| view.left),
        Some(0),
        "its one copy"
    );
    let theirs: Vec<(String, i32)> = view_for(after, P2)
        .marketplace
        .expect("open")
        .offers
        .into_iter()
        .map(|view| (view.def_id, view.price))
        .collect();
    assert_eq!(
        theirs,
        own_offers(after, P2)
            .into_iter()
            .map(|(_, offer)| (offer.def_id, offer.price))
            .collect::<Vec<_>>()
    );

    let bought_in = |viewer: PlayerId| -> GameEvent {
        view_for(after, viewer)
            .events
            .into_iter()
            .find(|event| event.event_type() == GameEventType::MarketBought)
            .expect("the view carries the buy")
    };
    assert_eq!(bought_in(P1), out.events[0]);
    assert_eq!(
        bought_in(P2),
        GameEvent::MarketBought {
            player: P1,
            instance_id: HIDDEN_ID.to_string(),
            def_id: HIDDEN_ID.to_string(),
            radiant: None,
            credits: offer.price,
        },
        "the other player learns that a card was bought, not which"
    );
}

/// p1's buy of `offer` is refused three ways alike: `legal_actions` lists none, the reducer says `why`, and
/// while p1 may act the view shows `why` as the lot's reason.
fn refused_everywhere(state: &GameState, offer: i32, why: &str) {
    assert!(!buys_listed(state, P1).contains(&offer), "{why}: not listed");
    assert_eq!(buy(state, P1, offer).error.as_deref(), Some(why));
    let may_act = state.active == P1 && state.phase == Phase::Main && state.pending.is_none();
    if may_act && let Some(view) = offer_view(state, P1, offer) {
        assert_eq!(view.reason.as_deref(), Some(why), "the view's reason");
    }
}

#[test]
fn r1853003_r2250002_the_listing_the_refusal_and_the_view_agree() {
    let closed = board("r1853003-agree", "p1", json!({}), json!({}));
    refused_everywhere(&closed, 0, "the Marketplace is not open");

    let mut state = closed.clone();
    credits(&mut state, P1, 1000);
    let (at, lot) = own_offers(&state, P1)[0].clone();
    let name = def_of(Some(&state), &lot.def_id).name.clone();
    assert!(buys_listed(&state, P1).contains(&at));
    let shown = offer_view(&state, P1, at).expect("the lot is shown");
    assert_eq!(
        (shown.reason, shown.price),
        (None, lot.price),
        "an affordable lot has no reason"
    );

    let mut theirs = state.clone();
    theirs.active = P2;
    refused_everywhere(&theirs, at, "it is not your turn");
    assert_eq!(offer_view(&theirs, P1, at).and_then(|view| view.reason), None);

    refused_everywhere(&state, 99, "no offer 99 at the Marketplace");
    refused_everywhere(&state, -1, "no offer -1 at the Marketplace");
    // p2's four follow p1's in the list, yet p1 is offered four.
    let past = own_offers(&state, P1).len() as i32;
    refused_everywhere(&state, past, &format!("no offer {past} at the Marketplace"));

    let mut spent = state.clone();
    let slot = slot_of(&state, P1, at);
    spent.marketplace.as_mut().expect("open").offers[slot].bought[P1] = lot.stock;
    refused_everywhere(&spent, at, &format!("you have bought {name}"));

    let mut short = state.clone();
    short.players[P1].market_credits = Some(lot.price - 1);
    refused_everywhere(
        &short,
        at,
        &format!(
            "{name} costs {} Credits and you have {}",
            lot.price,
            lot.price - 1
        ),
    );

    let mut full_hand = state.clone();
    while (full_hand.players[P1].hand.len() as i32) < HAND_CAP {
        let card = new_instance(&mut full_hand, "fx-5", P1, Zone::Hand { player: P1 });
        full_hand.players[P1].hand.push(card);
    }
    refused_everywhere(&full_hand, at, "your hand is full");
}

#[test]
fn r1853003_r2250001_a_resource_is_not_sold_and_the_view_lists_no_sale_of_it() {
    let mut state = board("r1853003-no-sale", "p1", json!({ "hand": [COMMON_A] }), json!({}));
    credits(&mut state, P1, 10);
    let id = resources_in_hand_of(&state, P1)[0].id.clone();
    assert!(sales_listed(&state, P1).is_empty());
    assert_eq!(sell(&state, P1, &id).error.as_deref(), Some(NOTHING_SELLS));
    assert!(view_for(&state, P1).marketplace.expect("open").sales.is_empty());
}

/// p1 may only buy their first Spell offer; once bought (at (0), R3047001) and played no Unit is left to
/// switch position.
fn only_a_buy(seed: &str) -> (GameState, i32) {
    let mut state = board(seed, "p1", json!({ "hand": [] }), json!({}));
    credits(&mut state, P1, 1);
    state.players[P1].mana.current = 0;
    let own = own_offers(&state, P1);
    let (chosen, lot) = own
        .iter()
        .find(|(_, offer)| [FREE, CHAOS].contains(&offer.def_id.as_str()))
        .cloned()
        .expect("a roll offers each of the four fixture cards, two of them Spells");
    let slots: Vec<usize> = own
        .iter()
        .filter(|(at, _)| *at != chosen)
        .map(|(at, _)| slot_of(&state, P1, *at))
        .collect();
    let market = state.marketplace.as_mut().expect("open");
    for slot in slots {
        market.offers[slot].bought[P1] = market.offers[slot].stock;
    }
    let price = lot.price;
    state.players[P1].market_credits = Some(price);
    assert_eq!(buys_listed(&state, P1), vec![chosen]);
    (state, chosen)
}

#[test]
fn r1853004_a_deal_left_keeps_the_turn_from_ending_by_itself() {
    let (state, chosen) = only_a_buy("r1853004-auto");
    let poke = Action::new(ActionBody::SetAutoEndTurn { enabled: true }, P1, "p0");
    let kept = reduce(&state, &poke);
    assert_eq!(kept.error, None);
    assert_eq!(kept.state.active, P1, "a buy left is something to do (R82)");
    assert!(!types_of(&kept.events).contains(&GameEventType::TurnAutoEnded));
    // Costing (0) (R3047001), it is something to play: the turn waits for it, then ends by itself.
    let bought = buy(&kept.state, P1, chosen);
    assert_eq!(bought.error, None);
    assert!(!types_of(&bought.events).contains(&GameEventType::TurnAutoEnded));
    assert_eq!(bought.state.active, P1, "the card bought is playable at no mana");
    let card = bought.state.players[P1].hand[0].id.clone();
    let play = plays_in(&bought.state, P1, &card)
        .into_iter()
        .next()
        .expect("the card bought is listed to play");
    let played = reduce(&bought.state, &Action::new(play, P1, next_nonce()));
    assert_eq!(played.error, None);
    assert!(types_of(&played.events).contains(&GameEventType::TurnAutoEnded));
    assert_eq!(played.state.active, P2);
}

#[test]
fn r1853004_the_random_policy_may_deal_and_the_timeout_never_does() {
    let (state, chosen) = only_a_buy("r1853004-policy");
    let offered = jackioh_engine::subsystems::ai_policy::policy_actions(&state, P1, Default::default());
    assert!(
        offered.contains(&buy_of(chosen)),
        "the random policy draws from the buys too"
    );
    let timed_out = reduce(&state, &Action::new(ActionBody::Timeout, P1, "srv-t"));
    assert_eq!(timed_out.error, None);
    assert!(!types_of(&timed_out.events).contains(&GameEventType::MarketBought));
    assert_eq!(
        timed_out.state.active, P2,
        "the clock ends the turn and buys nothing"
    );
}

#[test]
fn r1853005_r2250002_a_fixed_lot_is_its_casters_alone_at_a_fixed_price_renewed_each_turn() {
    let mut state = board("r1853005-fixed", "p1", json!({}), json!({}));
    let events = run_effect(
        &mut state,
        add_market_lot(json_as(json!({ "pool": [CHAOS], "price": CHAOS_PRICE }))),
        P1,
    );
    assert!(events.is_empty(), "adding a lot reports nothing");
    let fixed = fixed_offer(&state, P1);
    assert_eq!(
        fixed, MARKETPLACE_OFFERS_PER_TURN,
        "the Marketplace opened, and the lot follows p1's rolled ones"
    );
    assert_eq!(
        market(&state).offers[slot_of(&state, P1, fixed)],
        MarketOffer {
            def_id: CHAOS.to_string(),
            radiant: None,
            base: CHAOS_PRICE,
            price: CHAOS_PRICE,
            stock: MARKETPLACE_FIXED_LOT_STOCK,
            bought: PerPlayer::new(0, 0),
            owner: Some(P1),
            fixed: Some(true),
            buffs: None,
            upgrades: None,
            tuning: None,
            glitch: None,
        }
    );
    credits(&mut state, P1, 100);
    credits(&mut state, P2, 100);
    let shown = offer_view(&state, P1, fixed).expect("p1 is offered it");
    assert_eq!(
        (shown.fixed, shown.price, shown.left),
        (Some(true), CHAOS_PRICE, 1)
    );
    assert!(offer_view(&state, P2, fixed).is_none(), "p2 is not");
    let mut theirs = state.clone();
    theirs.active = P2;
    assert!(!buys_listed(&theirs, P2).contains(&fixed));
    assert_eq!(
        buy(&theirs, P2, fixed).error,
        Some(format!("no offer {fixed} at the Marketplace"))
    );

    // Its price never moves, a second copy before its owner's next turn is refused, each of theirs renews it.
    let mut state = buy(&state, P1, fixed).state;
    assert_eq!(
        buy(&state, P1, fixed).error.as_deref(),
        Some("you have bought Fixture Chaos")
    );
    for player in [P2, P1, P2, P1] {
        start_turn_of(&mut state, player);
        let kept: Vec<&MarketOffer> = market(&state)
            .offers
            .iter()
            .filter(|offer| offer.fixed == Some(true))
            .collect();
        assert_eq!(kept.len(), 1, "kept for the rest of the game");
        assert_eq!(kept[0].price, CHAOS_PRICE, "on turn {}", state.turn);
    }
    let fixed = fixed_offer(&state, P1);
    assert_eq!(offer_view(&state, P1, fixed).map(|view| view.left), Some(1));
    assert!(buys_listed(&state, P1).contains(&fixed));

    // A pool empty in the catalog adds nothing.
    let before = market(&state).offers.len();
    run_effect(
        &mut state,
        add_market_lot(json_as(json!({ "pool": ["fx-mkt-none"], "price": CHAOS_PRICE }))),
        P1,
    );
    assert_eq!(market(&state).offers.len(), before);
}

/// `board`, plus the Credits-paying card and its script (R4410000).
fn pays_credits_board(seed: &str, p1: Value, p2: Value) -> GameState {
    register();
    let mut defs = registered_catalog().clone();
    defs.insert(PAYS_CREDITS.to_string(), PAYS_CREDITS_DEF.clone());
    register_catalog(defs);
    let mut scripts = registered_scripts();
    scripts.extend(PAYS_CREDITS_SCRIPTS.clone());
    register_scripts(scripts);
    let side = |extra: Value| {
        spread(
            json!({ "hand": ["fx-1"], "library": ["fx-2", "fx-3", "fx-4"] }),
            extra,
        )
    };
    scenario(json!({ "seed": seed, "active": "p1", "p1": side(p1), "p2": side(p2) }))
        .state()
        .clone()
}

fn in_range(price: ResourcePrice, credits: i32) -> bool {
    (price.sell_min..=price.sell_max).contains(&credits)
}

fn hand_ids_of(state: &GameState, player: PlayerId) -> Vec<String> {
    state.players[player]
        .hand
        .iter()
        .map(|card| card.id.clone())
        .collect()
}

/// The last quote for the card that pays Credits (R4410000).
fn pays_credits_quote(state: &GameState) -> ResourceQuote {
    let quote = market(state).quotes.last().cloned().expect("quoted");
    assert_eq!(quote.def_id, PAYS_CREDITS, "quoted after the Resources");
    quote
}

/// `player`'s first listed play of hand card `id`, reduced.
fn play_listed(state: &GameState, player: PlayerId, id: &str) -> ReduceResult {
    let play = plays_in(state, player, id)
        .into_iter()
        .next()
        .expect("the play is listed");
    let out = deal(state, player, play);
    assert_eq!(out.error, None);
    out
}

fn position_of(events: &[GameEvent], kind: GameEventType) -> usize {
    let kinds = types_of(events);
    kinds
        .iter()
        .position(|each| *each == kind)
        .unwrap_or_else(|| panic!("no {kind:?} in {kinds:?}"))
}

#[test]
fn r4410000_r1861000_a_card_that_pays_credits_is_quoted_after_the_resources_and_shows_it_in_braces() {
    let mut state = pays_credits_board(
        "r4410000-quote",
        json!({ "hand": ["fx-1", PAYS_CREDITS, { "def": PAYS_CREDITS, "radiant": true }, COMMON_A] }),
        json!({ "hand": ["fx-1", PAYS_CREDITS] }),
    );
    let shown = |state: &GameState, viewer: PlayerId| -> Vec<Option<Vec<PreviewValue>>> {
        hand_of(state, viewer)
            .into_iter()
            .map(|card| card.preview)
            .collect()
    };
    assert!(
        shown(&state, P1).iter().all(Option::is_none),
        "closed, nothing is quoted"
    );
    credits(&mut state, P1, 10);

    // Quoted after every Resource, each face in its range, every turn (R1861000's order).
    let mut expected = resource_ids();
    expected.sort();
    expected.push(PAYS_CREDITS);
    for player in [P2, P1, P2] {
        let ids: Vec<&str> = market(&state)
            .quotes
            .iter()
            .map(|quote| quote.def_id.as_str())
            .collect();
        assert_eq!(
            ids, expected,
            "the Resources sorted, then the card that pays Credits"
        );
        let quote = pays_credits_quote(&state);
        assert!(in_range(HAND_SALE_PRICE, quote.base), "{quote:?}");
        assert!(in_range(HAND_SALE_RADIANT_PRICE, quote.radiant), "{quote:?}");
        start_turn_of(&mut state, player);
    }
    state.active = P1;
    let quote = pays_credits_quote(&state);

    // Its quote in braces on each face in its owner's hand, as a Resource's (R3047004).
    let braces = |credits: i32| {
        Some(vec![PreviewValue {
            label: SELL_QUOTE_LABEL.to_string(),
            value: credits,
            display: None,
            ids: None,
        }])
    };
    let mine = shown(&state, P1);
    assert_eq!(mine[0], None, "a card that pays nothing shows nothing");
    assert_eq!(mine[1], braces(quote.base), "the base face's quote");
    assert_eq!(mine[2], braces(quote.radiant), "the Radiant face's quote");
    assert_eq!(shown(&state, P2)[1], braces(quote.base), "p2's own hand");
    assert!(
        sales_listed(&state, P1).is_empty(),
        "and nothing sells (R1853003)"
    );
}

#[test]
fn r4410000_played_it_pays_its_quote_right_after_card_played() {
    let mut state = pays_credits_board(
        "r4410000-play",
        json!({ "hand": ["fx-1", PAYS_CREDITS, { "def": PAYS_CREDITS, "radiant": true }] }),
        json!({}),
    );
    let hand = hand_ids_of(&state, P1);
    let (plain, radiant) = (hand[1].clone(), hand[2].clone());
    credits(&mut state, P1, 10);
    let quote = pays_credits_quote(&state);

    let out = play_listed(&state, P1, &plain);
    let played = position_of(&out.events, GameEventType::CardPlayed);
    assert_eq!(
        types_of(&out.events).get(played + 1),
        Some(&GameEventType::MarketCreditsChanged),
        "paid right after its cardPlayed (§10.5 step 4, R2250001)"
    );
    assert_eq!(out.state.players[P1].market_credits, Some(10 + quote.base));

    let out = play_listed(&out.state, P1, &radiant);
    assert_eq!(
        out.state.players[P1].market_credits,
        Some(10 + quote.base + quote.radiant),
        "a Radiant one pays the Radiant quote"
    );
}

#[test]
fn r4410000_discarded_it_pays_its_quote_after_the_graveyard() {
    let mut state = pays_credits_board(
        "r4410000-discard",
        json!({ "hand": [{ "def": PAYS_CREDITS, "radiant": true }] }),
        json!({}),
    );
    let id = hand_ids_of(&state, P1).remove(0);
    credits(&mut state, P1, 10);
    let quote = pays_credits_quote(&state);
    let events = run_effect(&mut state, discard_random(json_as(json!({ "count": 1 }))), P1);
    assert!(
        position_of(&events, GameEventType::Discarded)
            < position_of(&events, GameEventType::MarketCreditsChanged)
    );
    assert_eq!(state.players[P1].market_credits, Some(10 + quote.radiant));
    assert!(state.players[P1].graveyard.iter().any(|card| card.id == id));
}

#[test]
fn r4410000_closed_its_play_draws_in_range_and_opens_the_marketplace() {
    for radiant in [false, true] {
        let state = pays_credits_board(
            &format!("r4410000-closed-{radiant}"),
            json!({ "hand": ["fx-1", { "def": PAYS_CREDITS, "radiant": radiant }] }),
            json!({}),
        );
        assert!(state.marketplace.is_none());
        let id = hand_ids_of(&state, P1).remove(1);
        let out = play_listed(&state, P1, &id);
        let paid = out.state.players[P1].market_credits.expect("it paid");
        let range = if radiant {
            HAND_SALE_RADIANT_PRICE
        } else {
            HAND_SALE_PRICE
        };
        assert!(in_range(range, paid), "radiant {radiant}: {paid}");
        assert!(
            out.state.marketplace.is_some(),
            "radiant {radiant}: the Credits opened it (R1853000)"
        );
    }
}

#[test]
fn r4410000_a_cast_by_an_effect_pays_nothing() {
    let mut state = pays_credits_board("r4410000-cast", json!({ "hand": [PAYS_CREDITS] }), json!({}));
    let id = hand_ids_of(&state, P1).remove(0);
    credits(&mut state, P1, 10);
    let events = run_effect(
        &mut state,
        cast(json_as(
            json!({ "target": { "of": "instance", "instanceId": id } }),
        )),
        P1,
    );
    position_of(&events, GameEventType::CardPlayed);
    assert!(
        events
            .iter()
            .all(|event| event.event_type() != GameEventType::MarketCreditsChanged),
        "a cast is no play of its player's: {:?}",
        types_of(&events)
    );
    assert_eq!(state.players[P1].market_credits, Some(10));
}

#[test]
fn r4410000_a_vanilla_one_pays_as_a_vanilla_resource_does() {
    let mut state = pays_credits_board(
        "r4410000-vanilla",
        json!({ "hand": ["fx-1", PAYS_CREDITS, PAYS_CREDITS] }),
        json!({}),
    );
    credits(&mut state, P1, 10);
    let quote = pays_credits_quote(&state);
    let hand = hand_ids_of(&state, P1);
    for card in state.players[P1].hand.iter_mut() {
        card.vanilla = true;
    }
    let out = play_listed(&state, P1, &hand[1]);
    assert_eq!(out.state.players[P1].market_credits, Some(10 + quote.base));
    let mut state = out.state;
    state.players[P1].hand.retain(|card| card.id == hand[2]);
    run_effect(&mut state, discard_random(json_as(json!({ "count": 1 }))), P1);
    assert_eq!(state.players[P1].market_credits, Some(10 + 2 * quote.base));
}

#[test]
fn r4410000_r1853003_no_hand_card_sells() {
    let mut state = pays_credits_board(
        "r4410000-no-sale",
        json!({ "hand": ["fx-1", PAYS_CREDITS, { "def": PAYS_CREDITS, "radiant": true }, COMMON_A] }),
        json!({ "hand": [PAYS_CREDITS] }),
    );
    let mut ids = hand_ids_of(&state, P1);
    ids.extend(hand_ids_of(&state, P2));
    let refused = |state: &GameState, name: &str, why: &str| {
        assert!(sales_listed(state, P1).is_empty(), "{name}: none is listed");
        for id in &ids {
            assert_eq!(sell(state, P1, id).error.as_deref(), Some(why), "{name}: {id}");
        }
    };
    refused(&state, "closed", NOTHING_SELLS);
    credits(&mut state, P1, 10);
    refused(&state, "open", NOTHING_SELLS);
    let mut theirs = state.clone();
    theirs.active = P2;
    refused(&theirs, "the other seat's turn", "it is not your turn");
    // The view keeps `sales` on the wire, always empty, for both seats.
    for viewer in [P1, P2] {
        let view = serde_json::to_value(view_for(&state, viewer)).expect("a view serializes");
        assert_eq!(view["marketplace"]["sales"], json!([]), "{viewer:?}");
    }
}

// #4143: the I8 oracle forges the Marketplace's buys and sales too (§10.2).

/// I8's findings for p1 against `legal_actions`' list.
fn unlisted_of(state: &GameState) -> Vec<String> {
    unlisted_accepted(state, P1, &legal_actions(state, P1))
}

/// `legal` less `left_out`, as the oracle reads a list missing it.
fn without_deal(legal: Vec<ActionBody>, left_out: &ActionBody) -> Vec<ActionBody> {
    assert!(legal.contains(left_out), "{left_out:?} was listed");
    legal.into_iter().filter(|body| body != left_out).collect()
}

#[test]
fn i8_stays_clean_where_the_marketplace_refuses_a_deal_the_list_does_not_hold() {
    let closed = board("i8-closed", "p1", json!({}), json!({}));
    assert_eq!(unlisted_of(&closed), Vec::<String>::new(), "closed");

    let mut open = closed.clone();
    credits(&mut open, P1, 1000);
    let offers = own_offers(&open, P1);
    assert!(!offers.is_empty() && offers.len() < market(&open).offers.len());
    assert_eq!(unlisted_of(&open), Vec::<String>::new(), "open, the full list");

    let mut short = open.clone();
    short.players[P1].market_credits = Some(0);
    let mut spent = open.clone();
    for (at, lot) in &offers {
        let slot = slot_of(&open, P1, *at);
        spent.marketplace.as_mut().expect("open").offers[slot].bought[P1] = lot.stock;
    }
    let mut theirs = open.clone();
    theirs.active = P2;
    let cases = [
        ("short of Credits", &short, None),
        ("out of stock", &spent, None),
        ("the other seat's turn", &theirs, Some("it is not your turn")),
    ];
    for (name, state, why) in cases {
        for (at, _) in &offers {
            let refused = buy(state, P1, *at).error;
            assert!(refused.is_some(), "{name}: buy {at} is refused");
            if why.is_some() {
                assert_eq!(refused.as_deref(), why, "{name}");
            }
        }
        assert_eq!(
            buys_listed(state, P1),
            Vec::<i32>::new(),
            "{name}: no buy is listed"
        );
        assert_eq!(unlisted_of(state), Vec::<String>::new(), "{name}");
    }
}

#[test]
fn i8_fires_on_a_buy_reduce_accepts_that_the_list_leaves_out() {
    let mut state = board("i8-buy", "p1", json!({}), json!({}));
    credits(&mut state, P1, 1000);
    let (at, lot) = own_offers(&state, P1)[0].clone();
    let legal = without_deal(legal_actions(&state, P1), &buy_of(at));
    let found = unlisted_accepted(&state, P1, &legal);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].starts_with("I8 unlisted marketBuy accepted"),
        "{}",
        found[0]
    );
    assert!(found[0].contains(&format!("offer {at}")), "{}", found[0]);
    assert!(found[0].contains(&lot.def_id), "{}", found[0]);
    assert!(found[0].contains("R1853003"), "{}", found[0]);
    assert!(found[0].contains("§10.2"), "{}", found[0]);
}

#[test]
fn i8_stays_clean_as_every_sale_is_refused() {
    let mut state = pays_credits_board("i8-sale", json!({ "hand": ["fx-1", PAYS_CREDITS] }), json!({}));
    credits(&mut state, P1, 10);
    assert!(sales_listed(&state, P1).is_empty());
    assert_eq!(
        unlisted_of(&state),
        Vec::<String>::new(),
        "a forged marketSell of each hand card is refused (R4410000)"
    );
}

// #3047: four offers a turn, prices, a (0) card bought, Buffed and Nerfed offers, quotes in braces.

/// The card `offer` names, bought into p1's hand by `out`, from its `marketBought`.
fn bought_in(out: &ReduceResult) -> CardInstance {
    let Some(GameEvent::MarketBought { instance_id, .. }) = out.events.first() else {
        panic!("the buy reports marketBought first: {:?}", out.events);
    };
    find_instance(&out.state, instance_id)
        .expect("the card bought exists")
        .clone()
}

/// p1's main phase, the Marketplace open, on the first seed `<prefix>-<n>` rolling p1 an offer passing
/// `pick`.
fn opened_with(prefix: &str, pick: impl Fn(&MarketOffer) -> bool) -> (GameState, i32, MarketOffer) {
    let open = |seed: &str| -> GameState {
        let mut state = board(seed, "p1", json!({}), json!({}));
        credits(&mut state, P1, 1000);
        state
    };
    let seed = seed_where(prefix, |seed| {
        own_offers(&open(seed), P1).iter().any(|(_, offer)| pick(offer))
    });
    let state = open(&seed);
    let (at, offer) = own_offers(&state, P1)
        .into_iter()
        .find(|(_, offer)| pick(offer))
        .expect("the seed holds the offer");
    (state, at, offer)
}

fn hand_of(state: &GameState, viewer: PlayerId) -> Vec<CardView> {
    match view_for(state, viewer).you.hand {
        HandView::Cards(cards) => cards,
        HandView::Count { count } => panic!("the viewer's own hand is cards, not a count of {count}"),
    }
}

#[test]
fn r3047000_a_turn_rolls_four_offers_of_their_own() {
    assert_eq!(MARKETPLACE_OFFERS_PER_TURN, 4);
    let mut state = board("r3047000-four", "p1", json!({}), json!({}));
    credits(&mut state, P1, 20);
    for player in [P1, P2] {
        assert_eq!(own_offers(&state, player).len(), 4, "{player:?}");
        let view = view_for(&state, player).marketplace.expect("open");
        assert_eq!(view.offers.len(), 4, "{player:?}'s view");
    }
    // The Boss-X pool's four cards fill each four-offer roll.
    let mut cards: Vec<String> = MARKET_CARDS.iter().map(|id| (*id).to_string()).collect();
    cards.sort();
    for player in [P2, P1, P2, P1] {
        start_turn_of(&mut state, player);
        let mut offered: Vec<String> = own_offers(&state, player)
            .into_iter()
            .map(|(_, offer)| offer.def_id)
            .collect();
        offered.sort();
        assert_eq!(offered, cards, "{player:?} on turn {}", state.turn);
    }
    // A table larger than a roll still offers four different cards.
    let rolling = board("r3047000-nine", "p1", json!({}), json!({}));
    let mut rng = Rng::new("r3047000-nine-rolls", 0);
    for _ in 0..50 {
        let offers = roll_offers(&rolling, &mut rng, COST_TABLE, P1);
        let ids: IndexSet<&str> = offers.iter().map(|offer| offer.def_id.as_str()).collect();
        assert_eq!((offers.len(), ids.len()), (4, 4));
    }
}

#[test]
fn r3047000_r3951003_the_base_price_at_each_cost_from_0_to_8_within_the_spread() {
    register();
    let curve = [9, 16, 27, 38, 49, 65, 81, 97, 113];
    for (cost, (id, price)) in COST_CARDS.iter().zip(curve).enumerate() {
        let def = def_of(None, id);
        let mana = cost as i32;
        assert_eq!(market_card_price(def, false), price, "a ({mana}) card");
        assert_eq!(market_card_price(def, true), 2 * price, "a Radiant ({mana}) card");
        let by_rule = if mana == 0 {
            MARKETPLACE_ZERO_COST_PRICE
        } else {
            MARKETPLACE_PRICE_BASE
                + MARKETPLACE_CREDITS_PER_MANA * mana.min(MARKETPLACE_FULL_PRICE_MANA)
                + MARKETPLACE_CREDITS_PER_MANA_PAST * (mana - MARKETPLACE_FULL_PRICE_MANA).max(0)
        };
        let marked_up = (by_rule * MARKETPLACE_MARKUP_PERCENT + PERCENT / 2) / PERCENT;
        assert_eq!(price, marked_up, "({mana}) by the rule, marked up");
    }
    // An untuned offer's base is that price, its rolled price within a tenth; every cost is offered.
    let state = board("r3047000-curve", "p1", json!({}), json!({}));
    let mut rng = Rng::new("r3047000-curve-rolls", 0);
    let mut seen = [false; 9];
    for _ in 0..400 {
        for offer in roll_offers(&state, &mut rng, COST_TABLE, P1) {
            let cost = COST_CARDS
                .iter()
                .position(|id| *id == offer.def_id)
                .expect("a cost card");
            seen[cost] = true;
            let radiant = offer.radiant == Some(true);
            let designer = curve[cost]
                * if radiant {
                    MARKETPLACE_RADIANT_PRICE_MULTIPLIER
                } else {
                    1
                };
            assert_eq!(
                offer.base,
                tuned_price(designer, offer.buffs.unwrap_or(0)),
                "{offer:?}"
            );
            if offer.buffs.is_none() {
                assert_eq!(offer.base, designer, "{offer:?}");
            }
            let spread = offer.base / MARKETPLACE_PRICE_SPREAD_DIVISOR;
            assert!(
                (offer.base - spread..=offer.base + spread).contains(&offer.price),
                "{offer:?} moves within a tenth of its base"
            );
        }
    }
    assert_eq!(seen, [true; 9], "each cost from (0) to (8) was offered");
}

#[test]
fn r3047001_a_bought_card_costs_0_in_hand_and_its_printed_cost_again_in_the_graveyard() {
    let mut state = board("r3047001-free", "p1", json!({}), json!({}));
    credits(&mut state, P1, 1000);
    // Every roll offers all four: the (4) Unit is among p1's.
    let (at, offer) = own_offers(&state, P1)
        .into_iter()
        .find(|(_, offer)| offer.def_id == FOUR)
        .expect("the (4) Unit is offered");
    let out = buy(&state, P1, at);
    assert_eq!(out.error, None);
    let card = bought_in(&out);
    assert_eq!(card.zone, Zone::Hand { player: P1 });
    assert_eq!(card.cost_override, Some(MARKETPLACE_BOUGHT_COST));
    assert_eq!(MARKETPLACE_BOUGHT_COST, 0);
    assert_eq!(play_cost(&out.state, &card), 0, "it costs (0) in hand, not (4)");
    let shown = hand_of(&out.state, P1)
        .into_iter()
        .find(|shown| shown.instance_id == card.id)
        .expect("the hand shows it");
    assert_eq!(shown.cost, 0, "the view shows (0)");
    assert_eq!(
        out.state.players[P1].market_credits,
        Some(1000 - offer.price),
        "the Credits are the price, and the mana nothing"
    );

    // In a graveyard it costs its printed cost again (R766).
    let mut state = out.state;
    run_effect(&mut state, discard_hand(json_as(json!({}))), P1);
    let card = find_instance(&state, &card.id).expect("it is in the graveyard");
    assert!(matches!(card.zone, Zone::Graveyard { .. }), "{:?}", card.zone);
    assert_eq!(card.cost_override, None);
    assert_eq!(play_cost(&state, card), 4);

    // A Spell bought is free in hand too.
    let mut state = board("r3047001-spell", "p1", json!({}), json!({}));
    credits(&mut state, P1, 1000);
    let (at, _) = own_offers(&state, P1)
        .into_iter()
        .find(|(_, offer)| offer.def_id == CHAOS)
        .expect("the (1) Spell is offered");
    let spell = bought_in(&buy(&state, P1, at));
    assert_eq!(spell.cost_override, Some(0));
}

#[test]
fn r3047002_a_price_compounds_each_step_and_rounds_down_once() {
    assert_eq!(tuned_price(100, 0), 100);
    assert_eq!(tuned_price(100, 1), MARKETPLACE_BUFF_PRICE_PERCENT);
    assert_eq!(tuned_price(100, 2), 144, "120% of 120%, not 140%");
    // Rounded once, at the end: 8 × 1.2³ is 13.824, where rounding each step would give 9, 10, 12.
    assert_eq!(tuned_price(8, 3), 13);
    // Radiant first, then the percent: a Radiant (5) lot, 120, Buffed once.
    assert_eq!(tuned_price(2 * 60, 1), 144);
    // Within the bound a Buffed lot never falls below its price nor overflows.
    for base in MARKETPLACE_ZERO_COST_PRICE..=2 * market_card_price(&COST_DEFS[8], false) {
        for steps in 0..=MARKETPLACE_TUNE_MAX {
            assert!(tuned_price(base, steps) >= base, "{base} after {steps} Buffs");
        }
    }
}

#[test]
fn r3047002_a_run_of_rolls_stops_at_the_bound() {
    let mut rng = Rng::new("r3047002-bound", 0);
    assert_eq!(
        repeated_rolls(&mut rng, 1.0),
        MARKETPLACE_TUNE_MAX,
        "a roll that always lands stops"
    );
    assert_eq!(
        rng.cursor(),
        MARKETPLACE_TUNE_MAX as u32,
        "one draw for each roll made, none past the bound"
    );
    let mut rng = Rng::new("r3047002-bound", 0);
    assert_eq!(repeated_rolls(&mut rng, 0.0), 0);
    assert_eq!(
        rng.cursor(),
        1,
        "a roll that fails ends the run after its one draw"
    );
}

/// R7580002: `buffs` Upgrades of a (0) copy of `def_id` in p1's hand, drawn from `rng` as the `upgrade` verb
/// draws them: each change, and the tuning they leave.
fn upgrades_by_hand(
    state: &GameState,
    seed: &str,
    rng: &mut Rng,
    def_id: &str,
    radiant: bool,
    buffs: i32,
) -> (Vec<TuningChange>, Option<Tuning>) {
    let mut copy = state.clone();
    copy.seed = seed.to_string();
    copy.rng_cursor = rng.cursor();
    let mut card = new_instance(&mut copy, def_id, P1, Zone::Hand { player: P1 });
    card.radiant = radiant;
    card.cost_override = Some(MARKETPLACE_BOUGHT_COST);
    copy.players[P1].hand.push(card.clone());
    let events = run_effect(
        &mut copy,
        upgrade(json_as(json!({ "instanceId": card.id, "times": buffs }))),
        P1,
    );
    *rng = Rng::new(&copy.seed, copy.rng_cursor);
    let changes = collect_events!(events, GameEvent::Upgraded { change, .. } => change.clone());
    let tuning = find_instance(&copy, &card.id).and_then(|card| card.tuning.clone());
    (changes, tuning)
}

#[test]
fn r3047002_r7580002_a_roll_draws_the_card_radiant_buffs_each_upgrade_then_the_spread_in_that_order() {
    let state = board("r3047002-order", "p1", json!({}), json!({}));
    let four = def_of(None, FOUR).clone();
    let (mut buffed, mut plain) = (0, 0);
    for n in 0..400 {
        let seed = format!("r3047002-order-{n}");
        let mut rng = Rng::new(&seed, 0);
        let offers = roll_offers(&state, &mut rng, ONE_CARD_TABLE, P1);

        // The same draws by hand: the lot, its card, Radiant, Buffs, each Buff's Upgrade on the card as its buy
        // adds it (R7580001: no Nerf), the spread.
        let mut by_hand = Rng::new(&seed, 0);
        by_hand.int(1);
        by_hand.int(1);
        let radiant = by_hand.chance(MARKETPLACE_RADIANT_CHANCE);
        let mut buffs = 0;
        while buffs < MARKETPLACE_TUNE_MAX && by_hand.chance(MARKETPLACE_BUFF_CHANCE) {
            buffs += 1;
        }
        let (upgrades, tuning) = if buffs > 0 {
            let (upgrades, tuning) = upgrades_by_hand(&state, &seed, &mut by_hand, FOUR, radiant, buffs);
            assert_eq!(upgrades.len() as i32, buffs, "{seed}: a change a Buff");
            (Some(upgrades), tuning)
        } else {
            (None, None)
        };
        let base = tuned_price(market_card_price(&four, radiant), buffs);
        let spread = base / MARKETPLACE_PRICE_SPREAD_DIVISOR;
        let price = if spread > 0 {
            base - spread + by_hand.int(2 * spread + 1)
        } else {
            base
        };
        assert_eq!(
            offers,
            vec![MarketOffer {
                def_id: FOUR.to_string(),
                radiant: radiant.then_some(true),
                base,
                price,
                stock: MARKETPLACE_OFFER_STOCK,
                bought: PerPlayer::new(0, 0),
                owner: Some(P1),
                fixed: None,
                buffs: (buffs > 0).then_some(buffs),
                upgrades,
                tuning,
                glitch: None,
            }],
            "{seed}"
        );
        assert_eq!(
            rng.cursor(),
            by_hand.cursor(),
            "{seed}: the same draws and no more"
        );
        if buffs == 0 {
            plain += 1;
        } else {
            buffed += 1;
        }
    }
    assert!(buffed > 0 && plain > 0, "{buffed} {plain}");
}

#[test]
fn r7580001_over_many_seeds_no_offer_is_nerfed_and_a_fifth_are_buffed() {
    let state = board("r7580001-many", "p1", json!({}), json!({}));
    let (mut offers_seen, mut buffed, mut twice) = (0, 0, 0);
    for n in 0..3_000 {
        let mut rng = Rng::new(&format!("r7580001-many-{n}"), 0);
        for offer in roll_offers(&state, &mut rng, MARKET_TABLE, P1) {
            offers_seen += 1;
            let designer = market_card_price(def_of(None, &offer.def_id), offer.radiant == Some(true));
            assert_eq!(
                offer.base,
                tuned_price(designer, offer.buffs.unwrap_or(0)),
                "{offer:?}"
            );
            assert!(offer.base >= designer, "nothing lowers a price: {offer:?}");
            match offer.buffs {
                None => assert_eq!(
                    (offer.upgrades.as_ref(), offer.tuning.as_ref()),
                    (None, None),
                    "an unbuffed offer carries no change: {offer:?}"
                ),
                Some(count) => {
                    assert!(
                        (1..=MARKETPLACE_TUNE_MAX).contains(&count),
                        "absent, never 0: {offer:?}"
                    );
                    assert!(offer.base > designer, "a Buff raises the price: {offer:?}");
                    assert_eq!(
                        offer.upgrades.as_ref().map(Vec::len),
                        Some(count as usize),
                        "an Upgrade a Buff: {offer:?}"
                    );
                    buffed += 1;
                }
            }
            twice += i32::from(offer.buffs == Some(2));
        }
    }
    let share = |count: i32| f64::from(count) / f64::from(offers_seen);
    // A Buff is 0.2 of the offers; Buffed twice 0.2² × 0.8.
    assert!((0.17..=0.23).contains(&share(buffed)), "Buffed {}", share(buffed));
    assert!(
        (0.02..=0.045).contains(&share(twice)),
        "Buffed twice {}",
        share(twice)
    );
}

#[test]
fn r3047003_r7580002_a_buy_lands_each_buff_of_the_lot_as_rolled_after_marketbought() {
    let (state, at, offer) = opened_with("r3047003-buff", |offer| {
        offer.buffs == Some(2) && [FOUR, FIVE].contains(&offer.def_id.as_str())
    });
    let designer = market_card_price(def_of(None, &offer.def_id), offer.radiant == Some(true));
    assert_eq!(offer.base, tuned_price(designer, 2));
    assert!(offer.base > designer, "two Buffs raise the price");
    let rolled = offer
        .upgrades
        .clone()
        .expect("each Buff's Upgrade, drawn at the roll");
    assert_eq!(rolled.len(), 2);

    let out = buy(&state, P1, at);
    assert_eq!(out.error, None);
    assert_eq!(
        types_of(&out.events),
        vec![
            GameEventType::MarketBought,
            GameEventType::MarketCreditsChanged,
            GameEventType::AddedToHand,
            GameEventType::Upgraded,
            GameEventType::Upgraded,
        ],
        "each Buff is a Buff, after the buy's own events"
    );
    let card = bought_in(&out);
    assert_eq!(out.state.players[P1].market_credits, Some(1000 - offer.price));
    let mut landed: Vec<TuningChange> = Vec::new();
    for event in &out.events[3..] {
        let GameEvent::Upgraded {
            instance_id,
            change,
            hidden_from,
            ..
        } = event
        else {
            panic!("an upgrade: {event:?}");
        };
        assert_eq!(*instance_id, card.id);
        assert_ne!(*change, TuningChange::None, "a Unit has a row to Buff");
        assert_eq!(
            *hidden_from,
            Some(vec![P2]),
            "the other seat reads nothing of it (R177)"
        );
        landed.push(change.clone());
    }
    assert_eq!(landed, rolled, "the Buffs rolled, in order");
    assert_eq!(card.tuning, offer.tuning, "the card carries exactly them");
    assert!(card.tuning.is_some());
    assert_eq!(play_cost(&out.state, &card), 0, "and still costs (0)");
}

#[test]
fn r7580002_a_buffed_lots_upgrades_are_fixed_at_its_roll_and_its_buy_draws_none() {
    let (mut state, at, offer) = opened_with("r7580002-fixed", |offer| {
        offer.buffs.is_some() && [FOUR, FIVE].contains(&offer.def_id.as_str())
    });
    // The other player's turn start leaves the lot, its Upgrades with it.
    start_turn_of(&mut state, P2);
    state.active = P1;
    let kept = own_offers(&state, P1)
        .into_iter()
        .find(|(place, _)| *place == at)
        .map(|(_, kept)| kept);
    assert_eq!(
        kept.as_ref(),
        Some(&offer),
        "rolled once, kept till p1's next roll"
    );
    // Wherever the match rng stands when it is bought, the same changes land, and none is drawn.
    let mut tunings = Vec::new();
    for skip in [0, 1, 7, 50] {
        let mut later = state.clone();
        later.rng_cursor += skip;
        let out = buy(&later, P1, at);
        assert_eq!(out.error, None);
        assert_eq!(out.state.rng_cursor, later.rng_cursor, "the buy draws nothing");
        let changes = collect_events!(out.events, GameEvent::Upgraded { change, .. } => change.clone());
        assert_eq!(Some(changes), offer.upgrades, "skip {skip}");
        tunings.push(bought_in(&out).tuning);
    }
    assert!(
        tunings.iter().all(|tuning| *tuning == offer.tuning),
        "{tunings:?}"
    );

    // Over many seeds every Buffed lot bought lands its rolled Upgrades, and nothing Nerfs (R7580001).
    let mut landed = 0;
    for n in 0..120 {
        let mut state = board(&format!("r7580002-buys-{n}"), "p1", json!({}), json!({}));
        credits(&mut state, P1, 1000);
        for (at, offer) in own_offers(&state, P1) {
            let out = buy(&state, P1, at);
            assert_eq!(out.error, None);
            assert!(
                !types_of(&out.events).contains(&GameEventType::Degraded),
                "{offer:?}"
            );
            let card = bought_in(&out);
            assert_eq!(card.tuning, offer.tuning, "{offer:?}");
            assert_eq!(play_cost(&out.state, &card), 0, "{offer:?}");
            let changes = collect_events!(out.events, GameEvent::Upgraded { change, .. } => change.clone());
            assert_eq!(changes, offer.upgrades.clone().unwrap_or_default(), "{offer:?}");
            landed += changes.len();
        }
    }
    assert!(landed >= 10, "the seeds Buffed {landed} cards");
}

#[test]
fn r7580003_a_buffed_lots_owner_reads_each_buff_and_the_card_its_buy_adds_and_the_opponent_neither() {
    let (state, at, offer) = opened_with("r7580003-shown", |offer| {
        offer.buffs.is_some() && [FOUR, FIVE].contains(&offer.def_id.as_str())
    });
    let shown = offer_view(&state, P1, at).expect("shown");
    let upgrades = shown.upgrades.clone().expect("its Buffs");
    assert_eq!(
        upgrades
            .iter()
            .map(|shown| shown.change.clone())
            .collect::<Vec<_>>(),
        offer.upgrades.clone().expect("rolled"),
        "each Buff, in the order its buy lands them"
    );
    assert!(
        upgrades
            .iter()
            .all(|shown| (shown.from, shown.to) == (None, None)),
        "no declared number on a vanilla Unit"
    );
    let drawn = shown.card.clone().expect("the card drawn with its Buffs");
    let printed = def_of(None, &offer.def_id);
    assert_eq!(
        (drawn.def_id.as_str(), drawn.radiant, drawn.cost),
        (
            offer.def_id.as_str(),
            offer.radiant == Some(true),
            query_cost(printed)
        ),
        "the card offered, at its printed cost as every offer's face shows"
    );
    assert_eq!(
        drawn.tuning, offer.tuning,
        "its Buffs on it, so a face marks them"
    );
    assert!(
        find_instance(&state, &drawn.instance_id).is_none(),
        "its id is no card's"
    );

    // The card bought reads as the card drawn, but for its id and its (0).
    let out = buy(&state, P1, at);
    let card = bought_in(&out);
    let mut in_hand = hand_of(&out.state, P1)
        .into_iter()
        .find(|shown| shown.instance_id == card.id)
        .expect("in hand");
    assert_eq!(in_hand.cost, 0);
    in_hand.instance_id = drawn.instance_id.clone();
    in_hand.cost = drawn.cost;
    assert_eq!(in_hand, drawn);

    // The opponent's view is the same with or without p1's lots: it holds nothing of them.
    let mut stripped = state.clone();
    if let Some(market) = stripped.marketplace.as_mut() {
        market.offers.retain(|lot| lot.owner != Some(P1));
    }
    assert_eq!(view_for(&state, P2), view_for(&stripped, P2));
}

#[test]
fn r7580003_a_buff_on_a_declared_number_shows_its_value_before_and_after() {
    let mut state = board("r7580003-number", "p1", json!({}), json!({}));
    register_marketplace_table(NUMBERED_TABLE);
    let numbers = |offer: &MarketOffer| {
        offer
            .upgrades
            .iter()
            .flatten()
            .filter(|change| matches!(change, TuningChange::Number { .. }))
            .count()
    };
    let seed = seed_where("r7580003-number", |seed| {
        let mut state = state.clone();
        state.seed = seed.to_string();
        credits(&mut state, P1, 1000);
        own_offers(&state, P1)
            .iter()
            .any(|(_, offer)| numbers(offer) >= 2)
    });
    state.seed = seed;
    credits(&mut state, P1, 1000);
    let (at, offer) = own_offers(&state, P1)
        .into_iter()
        .find(|(_, offer)| numbers(offer) >= 2)
        .expect("the Spell, its number Buffed twice");
    let printed = if offer.radiant == Some(true) { 3 } else { 2 };
    let shown = offer_view(&state, P1, at).expect("shown");
    let upgrades = shown.upgrades.expect("its Buffs");
    let mut value = printed;
    for upgrade in &upgrades {
        let TuningChange::Number { key, delta } = &upgrade.change else {
            assert_eq!((upgrade.from, upgrade.to), (None, None), "{upgrade:?}");
            continue;
        };
        assert_eq!(key, "damage");
        assert_eq!(
            (upgrade.from, upgrade.to),
            (Some(value), Some(value + delta)),
            "each Buff from where the last left it"
        );
        value += delta;
    }
    assert!(value > printed);
    let drawn = shown.card.expect("drawn");
    assert_eq!(
        drawn.params.and_then(|params| params.get("damage").copied()),
        Some(value),
        "the face reads the value the Buffs leave"
    );
    let out = buy(&state, P1, at);
    let card = bought_in(&out);
    assert_eq!(
        param_value(&out.state, Some(&card), "damage", Default::default()),
        value,
        "and so does the card bought"
    );
    register_marketplace_table(MARKET_TABLE);
}

#[test]
fn r3047002_a_lot_an_effect_adds_is_never_buffed_yet_its_card_costs_0() {
    let mut state = board("r3047002-fixed", "p1", json!({}), json!({}));
    run_effect(
        &mut state,
        add_market_lot(json_as(json!({ "pool": [CHAOS], "price": CHAOS_PRICE }))),
        P1,
    );
    credits(&mut state, P1, 100);
    let fixed = fixed_offer(&state, P1);
    let lot = market(&state).offers[slot_of(&state, P1, fixed)].clone();
    assert_eq!(
        (lot.buffs, lot.upgrades, lot.tuning, lot.price),
        (None, None, None, CHAOS_PRICE)
    );
    let shown = offer_view(&state, P1, fixed).expect("shown");
    assert_eq!((shown.upgrades, shown.card), (None, None));
    // It stays so through a turn start, which renews its copy.
    start_turn_of(&mut state, P1);
    let renewed = market(&state).offers[slot_of(&state, P1, fixed_offer(&state, P1))].clone();
    assert_eq!(
        (renewed.buffs, renewed.upgrades, renewed.price),
        (None, None, CHAOS_PRICE)
    );
    let out = buy(&state, P1, fixed_offer(&state, P1));
    assert_eq!(out.error, None);
    assert_eq!(
        types_of(&out.events),
        vec![
            GameEventType::MarketBought,
            GameEventType::MarketCreditsChanged,
            GameEventType::AddedToHand
        ]
    );
    assert_eq!(
        bought_in(&out).cost_override,
        Some(0),
        "bought at (0) like any lot"
    );
}

#[test]
fn r3047004_a_resource_in_its_owners_hand_shows_what_it_sells_for_while_the_marketplace_is_open() {
    let mut state = board(
        "r3047004-quote",
        "p1",
        json!({ "hand": ["fx-1", COMMON_A, { "def": COMMON_A, "radiant": true }] }),
        json!({ "hand": ["fx-1", COMMON_A] }),
    );
    let shown = |state: &GameState, viewer: PlayerId| -> Vec<(String, Option<Vec<PreviewValue>>)> {
        hand_of(state, viewer)
            .into_iter()
            .map(|card| (card.def_id, card.preview))
            .collect()
    };
    assert!(state.marketplace.is_none());
    assert!(
        shown(&state, P1).iter().all(|(_, preview)| preview.is_none()),
        "no quote while the Marketplace is closed"
    );

    credits(&mut state, P2, 1);
    for turn in [P1, P2, P1, P2, P1] {
        let quote = market(&state)
            .quotes
            .iter()
            .find(|quote| quote.def_id == COMMON_A)
            .cloned()
            .expect("quoted");
        let value = |credits: i32| {
            Some(vec![PreviewValue {
                label: SELL_QUOTE_LABEL.to_string(),
                value: credits,
                display: None,
                ids: None,
            }])
        };
        let hand = shown(&state, P1);
        assert_eq!(hand[0].1, None, "a card that is no Resource shows no quote");
        assert_eq!(
            hand[1].1,
            value(quote.base),
            "the base face's quote, turn {}",
            state.turn
        );
        assert_eq!(hand[2].1, value(quote.radiant), "the Radiant face's quote");
        let theirs = shown(&state, P2);
        assert_eq!(
            (theirs[0].1.clone(), theirs[1].1.clone()),
            (None, value(quote.base)),
            "p2's own hand"
        );

        assert!(matches!(
            view_for(&state, P2).opponent.hand,
            HandView::Count { .. }
        ));
        start_turn_of(&mut state, turn);
    }

    // It shows what it pays when discarded (R2250001).
    let before = state.players[P1].market_credits.unwrap_or(0);
    let shown_base = shown(&state, P1)[1].1.clone().expect("the quote").remove(0).value;
    run_effect(
        &mut state,
        discard_resource(json_as(json!({ "defIds": [COMMON_A] }))),
        P1,
    );
    assert_eq!(state.players[P1].market_credits.unwrap_or(0) - before, shown_base);
}

#[test]
fn r3571001_an_open_ids_lot_offers_a_card_only_while_its_set_is_open() {
    let state = board("r3571001-open", "p1", json!({}), json!({}));
    // FREE and FOUR are Boss-X, an unshipped set; a lot with no set names FIVE.
    let table = [
        MarketLot {
            pool: MarketPool::OpenIds(&[FREE, FOUR]),
            count: 1,
        },
        MarketLot {
            pool: MarketPool::Ids(&[FIVE]),
            count: 1,
        },
    ];
    let def_ids = |state: &GameState| -> Vec<String> {
        roll_offers(state, &mut Rng::new("r3571001-open-roll", 0), &table, P1)
            .into_iter()
            .map(|offer| offer.def_id)
            .collect()
    };
    assert_eq!(
        def_ids(&state),
        vec![FIVE.to_string()],
        "the held set's cards wait"
    );
    let _preview = preview_sets(&[SetName::BossX]);
    assert_eq!(def_ids(&state).len(), 3, "the open set's cards join the roll");
}

/// R8190004: the seed whose opening hovers Glitches over `player`'s offering.
/// Past `SEED_SEARCH_BOUND`, as the roll is rarer.
const GLITCH_SEED_SEARCH_BOUND: usize = 200_000;
/// The cursors an opening's roll can draw at.
const GLITCH_CURSOR_WINDOW: u32 = 96;

fn glitch_market(player: PlayerId) -> GameState {
    let open = |seed: &str| {
        let mut state = board(seed, "p1", json!({}), json!({}));
        // R8190000: the rolls are drawn under a catalog holding Cosmic Jade; a buy adds a Glitch.
        let mut catalog = registered_catalog().clone();
        for (index, id) in [(9101, GLITCH_DEF_ID), (9102, COSMIC_JADE_DEF_ID)] {
            let def = spell_def(index, json!({ "id": id, "cost": 0, "token": true }));
            catalog.insert(def.id.clone(), def);
        }
        register_catalog(catalog);
        credits(&mut state, P1, 200);
        state
    };
    // A board costs memory: build only seeds that hit somewhere in the window.
    let may_hit = |seed: &str| {
        (0..=GLITCH_CURSOR_WINDOW).any(|cursor| {
            rare_side_roll(
                seed,
                MARKET_GLITCH_STREAM,
                &format!("{player:?}:{cursor}"),
                MARKET_GLITCH_ODDS_DENOMINATOR,
            )
        })
    };
    let seed = (0..GLITCH_SEED_SEARCH_BOUND)
        .map(|n| format!("r8190004-glitch-{n}"))
        .filter(|seed| may_hit(seed))
        .find(|seed| {
            own_offers(&open(seed), player)
                .iter()
                .any(|(_, offer)| offer.glitch == Some(true))
        })
        .expect("a seed whose offering rolls the Glitches");
    open(&seed)
}

#[test]
fn r8190000_without_cosmic_jade_in_the_catalog_no_offering_rolls_glitches() {
    for n in 0..600 {
        let mut state = board(&format!("r8190000-closed-{n}"), "p1", json!({}), json!({}));
        credits(&mut state, P1, 200);
        assert!(market(&state).offers.iter().all(|offer| offer.glitch.is_none()));
    }
}

#[test]
fn r8190004_a_rare_roll_hovers_a_free_glitch_over_every_new_lot() {
    let state = glitch_market(P1);
    let offers = own_offers(&state, P1);
    assert!(!offers.is_empty());
    assert!(
        offers.iter().all(|(_, offer)| offer.glitch == Some(true)),
        "every lot"
    );
    let view = offer_view(&state, P1, offers[0].0).expect("p1 reads their lot");
    assert_eq!(
        (view.glitch, view.price),
        (Some(true), 0),
        "free, the lot beneath kept"
    );
    assert_eq!(view.def_id, offers[0].1.def_id);
    let theirs = own_offers(&state, P2);
    assert!(
        theirs.iter().all(|(_, offer)| offer.glitch.is_none()),
        "each offering rolls on its own"
    );
}

#[test]
fn r8190004_buying_one_adds_a_glitch_free_and_the_offering_beneath_is_normal_again() {
    let state = glitch_market(P1);
    let (at, lot) = own_offers(&state, P1)[0].clone();
    let out = buy(&state, P1, at);
    assert_eq!(out.error, None);
    let after = &out.state;
    assert_eq!(after.players[P1].market_credits, Some(200), "free");
    assert!(
        after.players[P1]
            .hand
            .iter()
            .any(|card| card.def_id == GLITCH_DEF_ID)
    );
    let offers = own_offers(after, P1);
    assert!(
        offers.iter().all(|(_, offer)| offer.glitch.is_none()),
        "every Glitch gone"
    );
    assert_eq!(offers[0].1.bought[P1], 0, "the lot beneath still has its copy");
    let again = buy(after, P1, at);
    assert_eq!(again.error, None);
    assert_eq!(
        again.state.players[P1].market_credits,
        Some(200 - lot.price),
        "a normal buy"
    );
}

#[test]
fn r8190004_the_glitches_last_until_the_owners_next_roll() {
    let mut state = glitch_market(P1);
    start_turn_of(&mut state, P2);
    assert!(
        own_offers(&state, P1)
            .iter()
            .all(|(_, offer)| offer.glitch == Some(true)),
        "kept over p2's turn"
    );
    start_turn_of(&mut state, P1);
    assert!(
        own_offers(&state, P1)
            .iter()
            .all(|(_, offer)| offer.glitch.is_none()),
        "p1's next roll replaced them"
    );
}
