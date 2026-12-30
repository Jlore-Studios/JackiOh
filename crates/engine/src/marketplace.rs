//! Stinkyscape's Marketplace (R1853000–R1853005, R2250002, R3047000–R3047004; docs/stinkyscape-set.md ST3),
//! on the night market's shop (Meditative #42, R1000) and Credits (`resources.rs`).
//!
//! It opens for both players at the first Resource or Credits gained (R1853000); before that
//! `GameState.marketplace` is absent. Each turn start stocks that player's shops anew (opening stocks both,
//! R2250002) with the same contracts at the same prices (R10343017) and quotes Resources (R1853002), then
//! `paysCredits` cards (R4410000). An effect's lot is its caster's and fixed-price (R1853005), and Rivershop's
//! Items (R7769003) roll beside them.
//!
//! `roll_offers` is what a turn start did before the contracts: cards from the three Stinkyscape sets' lots
//! (R7580000), some Buffed, never Nerfed (R3047002, R7580001), each Buff's Upgrade drawn as it is rolled and
//! landed as drawn (R7580002), shown to its owner (R7580003). An older version's games still fold on it.
//!
//! Buying: own main phase, no prompt, Credits not mana (`marketBuy { offer }`, R1853003), a contract Radiant
//! at twice its price if asked (`radiant`, R10343019), one check everywhere (`why_market_buy_refused`, §9.3); hidden like a gain (R97), the card costing (0) (R3047001).
//! Nothing sells (`NOTHING_SELLS`, R4410000): a Resource or `paysCredits` card (S #89 Spice) pays Credits as
//! played or discarded (R2250001, R4410000), its quote in braces (R3047004, `preview.rs`).
//!
//! Rolls and price moves draw from the match's rng in this file's order (§10.7); opening and rolling report
//! nothing (R1853000).

use crate::catalog::{
    def_of, find_def, identity_of, made_by_a_rule, query_cost, registered_catalog, set_is_open,
};
use crate::config::{
    GLITCH_DEF_ID, HAND_SALE_PRICE, HAND_SALE_RADIANT_PRICE, MARKET_GLITCH_ODDS_DENOMINATOR,
    MARKET_GLITCH_STREAM, MARKETPLACE_ADDED_SET_LOT_COUNT, MARKETPLACE_BOUGHT_COST, MARKETPLACE_BUFF_CHANCE,
    MARKETPLACE_BUFF_PRICE_PERCENT, MARKETPLACE_CREDITS_PER_MANA, MARKETPLACE_CREDITS_PER_MANA_PAST,
    MARKETPLACE_FIXED_LOT_STOCK, MARKETPLACE_FULL_PRICE_MANA, MARKETPLACE_MARKUP_PERCENT,
    MARKETPLACE_OFFER_FLOOR_GAP, MARKETPLACE_OFFER_STOCK, MARKETPLACE_OFFERS_PER_TURN,
    MARKETPLACE_PRICE_BASE, MARKETPLACE_PRICE_SPREAD_DIVISOR, MARKETPLACE_RADIANT_CHANCE,
    MARKETPLACE_RADIANT_PRICE_MULTIPLIER, MARKETPLACE_SHELVES, MARKETPLACE_TABLE, MARKETPLACE_TUNE_MAX,
    MARKETPLACE_ZERO_COST_PRICE, MarketContract, MarketLot, MarketPool, MarketShelf, PERCENT,
};
use crate::effects::tune::{TuneDirection, tune_once};
use crate::resolve::{HookOptions, make_context};
use crate::resources::{draw_sell_price, resource_def_ids, spend_market_credits};
use crate::rng::Rng;
use crate::script::EngineSink;
use crate::state::{
    CardInstance, EngineError, GameState, MarketOffer, MarketShop, Marketplace, NextId, ResourceQuote,
    new_instance,
};
use crate::wire::{
    CardDef, GameEvent, MarketOfferView, MarketUpgradeView, MarketplaceView, PerPlayer, Phase, PlayerId,
    Tuning, TuningChange, Zone, has_keyword, opponent_of,
};

/// R1853001: the testkit's override, else `MARKETPLACE_TABLE`.
pub fn marketplace_table() -> &'static [MarketLot] {
    #[cfg(feature = "testkit")]
    if let Some(table) = crate::testkit::scenario::marketplace_table_override() {
        return table;
    }
    MARKETPLACE_TABLE
}

/// R1853002, R3047000, R3951003: 5 + 10 × min(c, 4) + 15 × max(c − 4, 0) Credits
/// (`MARKETPLACE_ZERO_COST_PRICE` at (0)), times `MARKETPLACE_MARKUP_PERCENT` rounded half up, times
/// `MARKETPLACE_RADIANT_PRICE_MULTIPLIER` Radiant: 9, 16, 27, 38, 49, 65, 81, 97, 113 for (0) to (8), on
/// printed cost (`query_cost`: X is 0).
pub fn market_card_price(def: &CardDef, radiant: bool) -> i32 {
    let cost = query_cost(def);
    let designer = if cost <= 0 {
        MARKETPLACE_ZERO_COST_PRICE
    } else {
        MARKETPLACE_PRICE_BASE
            + MARKETPLACE_CREDITS_PER_MANA * cost.min(MARKETPLACE_FULL_PRICE_MANA)
            + MARKETPLACE_CREDITS_PER_MANA_PAST * (cost - MARKETPLACE_FULL_PRICE_MANA).max(0)
    };
    let price = (designer * MARKETPLACE_MARKUP_PERCENT + PERCENT / 2) / PERCENT;
    if radiant {
        price * MARKETPLACE_RADIANT_PRICE_MULTIPLIER
    } else {
        price
    }
}

/// R4410000: every `marketSell`'s refusal.
pub const NOTHING_SELLS: &str = "nothing sells at the Marketplace";

/// R4410000: registered `paysCredits` cards, sorted.
fn credit_paying_def_ids() -> Vec<String> {
    match crate::catalog::own_lists().filter(|_| crate::scripts::own_registry().is_some()) {
        Some(lists) => lists.paying.get_or_init(paying_ids).clone(),
        None => paying_ids(),
    }
}

fn paying_ids() -> Vec<String> {
    let mut ids: Vec<String> = registered_catalog()
        .values()
        .filter(|def| {
            crate::scripts::registered_entry(&def.id)
                .is_some_and(|entry| entry.base.flags().pays_credits == Some(true))
        })
        .map(|def| def.id.clone())
        .collect();
    ids.sort();
    ids
}

/// R3047002: each Buff compounds `MARKETPLACE_BUFF_PRICE_PERCENT`, rounded down once (whole Credits,
/// R1853002), in a wider integer so it neither rounds per step nor overflows.
pub fn tuned_price(price: i32, buffs: i32) -> i32 {
    let mut scaled = i128::from(price);
    let mut whole = 1_i128;
    for _ in 0..buffs.max(0) {
        scaled *= i128::from(MARKETPLACE_BUFF_PRICE_PERCENT);
        whole *= i128::from(PERCENT);
    }
    crate::capped_i32(scaled / whole)
}

/// R3047002: rolls at `chance` landed in a row, at most `MARKETPLACE_TUNE_MAX`, one draw each.
pub fn repeated_rolls(rng: &mut Rng, chance: f64) -> i32 {
    let mut landed = 0;
    while landed < MARKETPLACE_TUNE_MAX && rng.chance(chance) {
        landed += 1;
    }
    landed
}

/// R1853002: `base` moved by a uniform whole number within ⌊base / `MARKETPLACE_PRICE_SPREAD_DIVISOR`⌋; no
/// draw at 0.
fn moved_price(rng: &mut Rng, base: i32) -> i32 {
    let spread = base / MARKETPLACE_PRICE_SPREAD_DIVISOR;
    if spread <= 0 {
        return base;
    }
    base - spread + rng.int(2 * spread + 1)
}

/// R1853001: a lot's ids in fixed order: named ids with a definition, (R3571001) an open set's, a set's
/// non-tokens in catalog order, (R1881006, R7580000) those of sets with a base-face keyword, or (R3869004)
/// open sets' tagged cards; never a rule-made card (R1857001's Dormant Starship).
fn pool_ids(state: &GameState, pool: MarketPool) -> Vec<&'static str> {
    let named = |ids: &'static [&'static str], keep: &dyn Fn(&CardDef) -> bool| -> Vec<&'static str> {
        ids.iter()
            .filter(|id| find_def(Some(state), id).is_some_and(keep))
            .copied()
            .collect()
    };
    let ids: Vec<&'static str> = match pool {
        MarketPool::Ids(ids) => named(ids, &|_| true),
        MarketPool::OpenIds(ids) => named(ids, &|def| set_is_open(def.set)),
        MarketPool::Set(_) | MarketPool::SetsKeyword { .. } | MarketPool::Tagged { .. } => {
            let of_open_sets = matches!(pool, MarketPool::Tagged { .. });
            let read;
            let family: &[&'static CardDef] = match kept_family(pool) {
                Some(kept) => kept,
                None => {
                    read = family_of(pool);
                    &read
                }
            };
            family
                .iter()
                .filter(|def| !of_open_sets || set_is_open(def.set))
                .map(|def| def.id.as_str())
                .collect()
        }
    };
    shifted_pool_ids(pool, ids)
}

/// The catalog's cards a pool other than a list of ids names, open set or not.
fn family_of(pool: MarketPool) -> Vec<&'static CardDef> {
    let in_family = |def: &CardDef| match pool {
        MarketPool::Ids(_) | MarketPool::OpenIds(_) => false,
        MarketPool::Set(set) => def.set == set && !def.token,
        MarketPool::SetsKeyword { sets, keyword } => {
            sets.contains(&def.set) && !def.token && has_keyword(&def.base.keywords, keyword)
        }
        // R3869004: by tag, and name when it names one.
        MarketPool::Tagged {
            sets,
            tag,
            tokens,
            name,
        } => {
            sets.contains(&def.set)
                && def.is_token() == tokens
                && def.tags.contains(&tag)
                && name.is_none_or(|(text, holds)| def.name.contains(text) == holds)
        }
    };
    registered_catalog()
        .values()
        .filter(|def| in_family(def) && !made_by_a_rule(def))
        .collect()
}

/// `family_of`, read once for the pools every roll draws from: the table's and each set's.
fn kept_family(pool: MarketPool) -> Option<&'static [&'static CardDef]> {
    crate::catalog::own_lists()?
        .market
        .get_or_init(|| {
            let sets = crate::wire::CATALOG_SETS.iter().map(|set| MarketPool::Set(*set));
            let families = MARKETPLACE_TABLE.iter().map(|lot| lot.pool);
            sets.chain(families).map(|pool| (pool, family_of(pool))).collect()
        })
        .iter()
        .find(|(kept, _)| *kept == pool)
        .map(|(_, family)| family.as_slice())
}

/// #6646, #9450 (R380): rotate catalog-order pools by the thread's pool shift, as `catalog::query` does; no rng draw.
#[cfg(feature = "testkit")]
fn shifted_pool_ids<T>(pool: MarketPool, mut ids: Vec<T>) -> Vec<T> {
    if matches!(
        pool,
        MarketPool::Set(_) | MarketPool::SetsKeyword { .. } | MarketPool::Tagged { .. }
    ) {
        let by = crate::testkit::pool_probe::pool_shift() % ids.len().max(1);
        ids.rotate_left(by);
    }
    ids
}

#[cfg(not(feature = "testkit"))]
fn shifted_pool_ids<T>(_pool: MarketPool, ids: Vec<T>) -> Vec<T> {
    ids
}

/// R2250002, R3047000, R3047002: `MARKETPLACE_OFFERS_PER_TURN` single-copy offers, each drawing in order: a
/// lot (by counts of those with cards left), an unoffered card, Radiant (`MARKETPLACE_RADIANT_CHANCE`), Buffs
/// (`MARKETPLACE_BUFF_CHANCE`, repeated; R7580001: no Nerf), each Buff's Upgrade (R7580002), then the price
/// moved (R1853002). R7769003, R7769004: guaranteed Items first; shaped and added sets join the table.
/// R10232001: each asks at least `offer_floor`, or is the dearest card left. R10343017: an older version's
/// games alone, and a testkit's own table.
pub fn roll_offers(
    state: &GameState,
    rng: &mut Rng,
    table: &[MarketLot],
    player: PlayerId,
) -> Vec<MarketOffer> {
    // R2201001: a held game offers no Legendary or Mythic card.
    let unheld = |ids: Vec<&'static str>| -> Vec<&'static str> {
        if !crate::catalog::pool_held() {
            return ids;
        }
        ids.into_iter()
            .filter(|id| !find_def(Some(state), id).is_some_and(crate::catalog::held_out))
            .collect()
    };
    let mut lots: Vec<(i32, Vec<&'static str>)> = table
        .iter()
        .filter(|lot| lot.count > 0)
        .map(|lot| (lot.count, unheld(pool_ids(state, lot.pool))))
        .collect();
    let shape = crate::market_auras::market_shape_for(state, player);
    // R7769004: added sets.
    for set in crate::market_auras::market_sets_of(state, player) {
        lots.push((
            MARKETPLACE_ADDED_SET_LOT_COUNT,
            unheld(pool_ids(state, MarketPool::Set(set))),
        ));
    }
    // R7769003: each shaped set weighs as much as the table.
    let weight: i32 = lots.iter().map(|(count, _)| count).sum();
    for set in &shape.sets {
        lots.push((weight, unheld(pool_ids(state, MarketPool::Set(*set)))));
    }
    let floor = offer_floor(state, player);
    // R7769003: the guaranteed Items first.
    let mut offers = item_offers(state, rng, player, &shape, floor);
    while (offers.len() as i32) < MARKETPLACE_OFFERS_PER_TURN {
        for (_, ids) in lots.iter_mut() {
            ids.retain(|id| offers.iter().all(|offer| offer.def_id != *id));
        }
        // R6369000: a format game rolls among the lots with an unoffered fit and offers a fit, while any is
        // left; then every remaining id, as a game with no format does.
        let fits = |id: &&'static str| find_def(Some(state), id).is_some_and(crate::catalog::in_pool_format);
        let preferring =
            crate::catalog::pool_format().is_some() && lots.iter().any(|(_, ids)| ids.iter().any(fits));
        let in_format = |id: &&'static str| !preferring || fits(id);
        let least = least_price(
            state,
            lots.iter()
                .flat_map(|(_, ids)| ids.iter().filter(|id| in_format(id)).copied()),
            floor,
            &shape,
        );
        let fits = |id: &&'static str| in_format(id) && (floor <= 0 || top_price(state, id, &shape) >= least);
        let open = |ids: &Vec<&'static str>| ids.iter().any(fits);
        let total: i32 = lots
            .iter()
            .filter(|(_, ids)| open(ids))
            .map(|(count, _)| count)
            .sum();
        if total <= 0 {
            break;
        }
        let mut at = rng.int(total);
        let Some((_, ids)) = lots.iter_mut().filter(|(_, ids)| open(ids)).find(|(count, _)| {
            if at < *count {
                true
            } else {
                at -= count;
                false
            }
        }) else {
            break;
        };
        let places: Vec<usize> = (0..ids.len()).filter(|place| fits(&ids[*place])).collect();
        let def_id = ids.remove(places[rng.int(places.len() as i32) as usize]);
        offers.push(rolled_offer(
            state,
            rng,
            player,
            def_id.to_string(),
            &shape,
            floor,
        ));
    }
    offers
}

/// R10232001: the least a rolled offer asks of `player`, never below 0.
fn offer_floor(state: &GameState, player: PlayerId) -> i32 {
    if crate::catalog::offers_any_price() {
        return 0;
    }
    (state.players[player].market_credits.unwrap_or(0) - MARKETPLACE_OFFER_FLOOR_GAP).max(0)
}

/// R10232001: what a face asks before Buffs and the turn's drift.
fn face_price(
    state: &GameState,
    def_id: &str,
    radiant: bool,
    shape: &crate::market_auras::MarketShape,
) -> i32 {
    let def = def_of(Some(state), def_id);
    crate::market_auras::shaped_price(def, market_card_price(def, radiant), shape)
}

/// R10232001: the most a card may ask, its dearer face's price.
fn top_price(state: &GameState, def_id: &str, shape: &crate::market_auras::MarketShape) -> i32 {
    face_price(state, def_id, false, shape).max(face_price(state, def_id, true, shape))
}

/// R10232001: `floor` while one of `ids` reaches it, else the dearest of them's price.
fn least_price<'a>(
    state: &GameState,
    ids: impl Iterator<Item = &'a str>,
    floor: i32,
    shape: &crate::market_auras::MarketShape,
) -> i32 {
    if floor <= 0 {
        return 0;
    }
    ids.map(|id| top_price(state, id, shape))
        .max()
        .map_or(floor, |dearest| dearest.min(floor))
}

/// R1853001, R1853002, R3047002, R7580002, R7769003: one offer of `def_id` to `player`, priced under `shape`.
fn rolled_offer(
    state: &GameState,
    rng: &mut Rng,
    player: PlayerId,
    def_id: String,
    shape: &crate::market_auras::MarketShape,
    floor: i32,
) -> MarketOffer {
    // R10232001: a card whose plain face asks too little is offered Radiant.
    let radiant = rng.chance(MARKETPLACE_RADIANT_CHANCE) || face_price(state, &def_id, false, shape) < floor;
    let buffs = repeated_rolls(rng, MARKETPLACE_BUFF_CHANCE);
    let (upgrades, tuning) = if buffs > 0 {
        let (upgrades, tuning) = roll_upgrades(state, rng, player, &def_id, radiant, buffs);
        (Some(upgrades), tuning)
    } else {
        (None, None)
    };
    let def = def_of(Some(state), &def_id);
    let base =
        crate::market_auras::shaped_price(def, tuned_price(market_card_price(def, radiant), buffs), shape);
    let price = moved_price(rng, base).max(floor.min(base));
    MarketOffer {
        def_id,
        radiant: radiant.then_some(true),
        base,
        price,
        stock: MARKETPLACE_OFFER_STOCK,
        bought: PerPlayer::new(0, 0),
        owner: Some(player),
        fixed: None,
        buffs: (buffs > 0).then_some(buffs),
        upgrades,
        tuning,
        shop: None,
        glitch: None,
    }
}

/// R10343017: the contract `def_id` is, if any, and its shelf.
pub fn contract_of(def_id: &str) -> Option<(&'static MarketShelf, &'static MarketContract)> {
    MARKETPLACE_SHELVES.iter().find_map(|shelf| {
        let contract = shelf
            .contracts
            .iter()
            .find(|contract| contract.def_id == def_id)?;
        Some((shelf, contract))
    })
}

/// R10343017: whether `shelf` is open to `player`: Stinkyscape's always, another once a card adds one of its
/// sets to their Marketplace, for good (R7769004) or while its aura acts (R7769003).
fn shelf_open(
    state: &GameState,
    player: PlayerId,
    shelf: &MarketShelf,
    shape: &crate::market_auras::MarketShape,
) -> bool {
    shelf.shop == MarketShop::Stinkyscape
        || crate::market_auras::market_sets_of(state, player)
            .iter()
            .chain(&shape.sets)
            .any(|set| shelf.sets.contains(set))
}

/// R10343017: a turn's stock for `player`: each open shop's contracts in order, a lot each and no draw, then
/// a shaped Marketplace's Items (R7769003), rolled as `roll_offers` rolls them.
pub fn contract_offers(state: &GameState, rng: &mut Rng, player: PlayerId) -> Vec<MarketOffer> {
    let shape = crate::market_auras::market_shape_for(state, player);
    let mut offers: Vec<MarketOffer> = Vec::new();
    for shelf in MARKETPLACE_SHELVES
        .iter()
        .filter(|shelf| shelf_open(state, player, shelf, &shape))
    {
        for contract in &shelf.contracts {
            if find_def(Some(state), contract.def_id).is_none() {
                continue;
            }
            for _ in 0..contract.lots {
                offers.push(MarketOffer {
                    def_id: contract.def_id.to_string(),
                    radiant: None,
                    base: contract.price,
                    price: contract.price,
                    stock: MARKETPLACE_OFFER_STOCK,
                    bought: PerPlayer::new(0, 0),
                    owner: Some(player),
                    fixed: None,
                    buffs: None,
                    upgrades: None,
                    tuning: None,
                    shop: Some(shelf.shop),
                    glitch: None,
                });
            }
        }
    }
    offers.extend(item_offers(
        state,
        rng,
        player,
        &shape,
        offer_floor(state, player),
    ));
    offers
}

/// R7769003: a shaped Marketplace's guaranteed Items, different ones, each at least `floor` where one can be
/// (R10232001).
fn item_offers(
    state: &GameState,
    rng: &mut Rng,
    player: PlayerId,
    shape: &crate::market_auras::MarketShape,
    floor: i32,
) -> Vec<MarketOffer> {
    let mut offers: Vec<MarketOffer> = Vec::new();
    if shape.items <= 0 {
        return offers;
    }
    let mut items = crate::market_auras::item_offer_ids();
    items.retain(|id| !find_def(Some(state), id).is_some_and(crate::catalog::held_out));
    for _ in 0..shape.items.min(MARKETPLACE_OFFERS_PER_TURN) {
        if items.is_empty() {
            break;
        }
        let least = least_price(state, items.iter().map(String::as_str), floor, shape);
        let places: Vec<usize> = (0..items.len())
            .filter(|place| top_price(state, &items[*place], shape) >= least)
            .collect();
        let def_id = items.remove(places[rng.int(places.len() as i32) as usize]);
        offers.push(rolled_offer(state, rng, player, def_id, shape, floor));
    }
    offers
}

/// R3047001: the card a buy adds: `def_id` for `player`, in their hand, Radiant as the lot, costing (0).
fn bought_card(ids: &mut impl NextId, def_id: &str, player: PlayerId, radiant: bool) -> CardInstance {
    let mut card = new_instance(ids, def_id, player, Zone::Hand { player });
    card.radiant = radiant;
    card.cost_override = Some(MARKETPLACE_BOUGHT_COST);
    card
}

/// R7580002: a rolled offer's `buffs` Upgrades, drawn now, in order, from the match rng (§10.7): each a
/// `tune_once` (§6.3, R386) on the card as its buy would add it, in its owner's hand (R3888000's hand column),
/// on a copy of the game, so only the rng moves. Each Buff's change, `None` for one that moved nothing, and
/// the tuning they leave.
fn roll_upgrades(
    state: &GameState,
    rng: &mut Rng,
    player: PlayerId,
    def_id: &str,
    radiant: bool,
    buffs: i32,
) -> (Vec<TuningChange>, Option<Tuning>) {
    let mut scratch = state.clone();
    let card = bought_card(&mut scratch, def_id, player, radiant);
    scratch.players[player].hand.push(card.clone());
    let mut events: Vec<GameEvent> = Vec::new();
    {
        let mut sink = EngineSink::new(&mut scratch, &mut events, rng);
        let mut ctx = make_context(
            &mut sink,
            Some(&card),
            HookOptions {
                controller: Some(player),
                ..HookOptions::default()
            },
        );
        for _ in 0..buffs {
            tune_once(&mut ctx, &card, TuneDirection::Upgrade, true);
        }
    }
    let mut upgrades: Vec<TuningChange> = events
        .into_iter()
        .filter_map(|event| match event {
            GameEvent::Upgraded {
                instance_id, change, ..
            } if instance_id == card.id => Some(change),
            _ => None,
        })
        .collect();
    // `tune_once` reports nothing for a Buff that moved nothing on a card every seat reads: the last ones.
    upgrades.resize(usize::try_from(buffs).unwrap_or(0), TuningChange::None);
    let tuning = crate::state::find_instance(&scratch, &card.id).and_then(|card| card.tuning.clone());
    (upgrades, tuning)
}

/// R10343017: whether a turn start rolls cards (`roll_offers`), not contracts.
fn rolls_cards() -> bool {
    #[cfg(feature = "testkit")]
    if crate::testkit::scenario::marketplace_table_override().is_some() {
        return true;
    }
    crate::catalog::rolls_market_cards()
}

/// R2250002: old offers go, new follow, effect lots renew (R1853005).
fn reroll_for(sink: &mut EngineSink<'_>, player: PlayerId) {
    let Some(mut market) = sink.state.marketplace.take() else {
        return;
    };
    let mut fresh = if rolls_cards() {
        roll_offers(sink.state, sink.rng, marketplace_table(), player)
    } else {
        contract_offers(sink.state, sink.rng, player)
    };
    // R8190004: a hit hovers a free Glitch over every new lot.
    let key = format!("{player:?}:{}", sink.rng.cursor());
    if crate::catalog::rare_rolls_open(sink.state)
        && crate::rng::rare_side_roll(
            &sink.state.seed,
            MARKET_GLITCH_STREAM,
            &key,
            MARKET_GLITCH_ODDS_DENOMINATOR,
        )
    {
        for offer in fresh.iter_mut() {
            offer.glitch = Some(true);
        }
    }
    market
        .offers
        .retain(|offer| offer.owner != Some(player) || offer.fixed == Some(true));
    for offer in market.offers.iter_mut() {
        if offer.owner == Some(player) {
            offer.bought[player] = 0;
        }
    }
    market.offers.extend(fresh);
    sink.state.marketplace = Some(market);
}

/// R7769003: `reroll_for` for `effects::reroll_market`.
pub fn reroll_offers_now(sink: &mut EngineSink<'_>, player: PlayerId) {
    reroll_for(sink, player);
}

/// R1853002: Resources (base then Radiant, sorted), then `paysCredits` cards (R4410000) where R1861000's
/// hand-sale cards were, so a game draws as it did.
fn requote(sink: &mut EngineSink<'_>) {
    let Some(mut market) = sink.state.marketplace.take() else {
        return;
    };
    let state = &*sink.state;
    market.quotes = resource_def_ids()
        .into_iter()
        .filter_map(|def_id| {
            let resource = find_def(Some(state), &def_id)?.resource?;
            let base = draw_sell_price(sink.rng, resource.base);
            let radiant = draw_sell_price(sink.rng, resource.radiant);
            Some(ResourceQuote {
                def_id,
                base,
                radiant,
            })
        })
        .collect();
    for def_id in credit_paying_def_ids() {
        let base = draw_sell_price(sink.rng, HAND_SALE_PRICE);
        let radiant = draw_sell_price(sink.rng, HAND_SALE_RADIANT_PRICE);
        market.quotes.push(ResourceQuote {
            def_id,
            base,
            radiant,
        });
    }
    sink.state.marketplace = Some(market);
}

/// R1853000, R2250002: if closed, open it: the turn player's offers, the other's, then quotes. Silent.
pub fn open_marketplace(sink: &mut EngineSink<'_>) {
    if sink.state.marketplace.is_some() {
        return;
    }
    sink.state.marketplace = Some(Marketplace {
        offers: Vec::new(),
        quotes: Vec::new(),
    });
    let active = sink.state.active;
    reroll_for(sink, active);
    reroll_for(sink, opponent_of(active));
    requote(sink);
}

/// R2250002, R1853002: nothing while closed.
pub fn marketplace_turn_start(sink: &mut EngineSink<'_>, player: PlayerId) {
    if sink.state.marketplace.is_none() {
        return;
    }
    reroll_for(sink, player);
    requote(sink);
}

/// R1853002: this Resource's or `paysCredits` card's (R4410000) quote this turn on its face; `None` while
/// closed. R3548002: a Warhero Token always quotes the game-wide worth for the hand's braces. R9455000: one
/// with a card fused into it quotes as itself.
pub fn sell_quote(state: &GameState, card: &CardInstance) -> Option<i32> {
    if let Some(worth) = crate::warhero::worth_of(state, card) {
        return Some(worth);
    }
    let sold = identity_of(&card.def_id);
    let quote = state
        .marketplace
        .as_ref()?
        .quotes
        .iter()
        .find(|quote| quote.def_id == sold)?;
    Some(if card.radiant { quote.radiant } else { quote.base })
}

/// R2250002: `player`'s lots with market places; `marketBuy { offer }` indexes this list, so others' hidden
/// lots never move it.
pub fn offered_to(market: &Marketplace, player: PlayerId) -> impl Iterator<Item = (usize, &MarketOffer)> {
    market
        .offers
        .iter()
        .enumerate()
        .filter(move |(_, offer)| offer.owner.is_none_or(|owner| owner == player))
}

/// R1853005, R2250002: copies `player` may still buy; none of another's lot.
pub fn market_left(offer: &MarketOffer, player: PlayerId) -> i32 {
    if offer.owner.is_some_and(|owner| owner != player) {
        return 0;
    }
    (offer.stock - offer.bought[player]).max(0)
}

/// R1853003: the open Marketplace, after `trade::why_not_in_main_phase`.
fn open_for_deals(state: &GameState, player: PlayerId) -> Result<&Marketplace, EngineError> {
    crate::trade::why_not_in_main_phase(state, player)?;
    state
        .marketplace
        .as_ref()
        .ok_or_else(|| EngineError::new("the Marketplace is not open"))
}

/// R1853003: the one buy check `legal_actions`, the reducer and the view ask, in order: own main phase, no
/// prompt, open, lot exists, copy left, (R10343019) a contract for `radiant`, Credits, hand room.
pub fn why_market_buy_refused(
    state: &GameState,
    player: PlayerId,
    offer: i32,
    radiant: bool,
) -> Result<(), EngineError> {
    let market = open_for_deals(state, player)?;
    let Some((_, lot)) = usize::try_from(offer)
        .ok()
        .and_then(|at| offered_to(market, player).nth(at))
    else {
        return Err(EngineError::new(format!("no offer {offer} at the Marketplace")));
    };
    let name = &def_of(Some(state), &lot.def_id).name;
    if market_left(lot, player) <= 0 {
        return Err(EngineError::new(format!("you have bought {name}")));
    }
    let credits = state.players[player].market_credits.unwrap_or(0);
    let price = if radiant {
        radiant_price(lot).ok_or_else(|| EngineError::new(format!("{name} has no Radiant price")))?
    } else {
        lot_price(lot)
    };
    if credits < price {
        return Err(EngineError::new(format!(
            "{name} costs {price} Credits and you have {credits}"
        )));
    }
    if crate::query::room_in(state, player, crate::zones::OffFieldZone::Hand) == 0 {
        return Err(EngineError::new("your hand is full"));
    }
    Ok(())
}

/// R3047003, R7580002: a Buffed lot's Upgrades land on the bought card in hand exactly as they were drawn at
/// its roll: its stored tuning (summed onto any an arrival gave it, R102's sum), each Buff reported as the
/// `upgraded` it was (R177: judged before the change, so hidden from the opponent). No draw.
fn land_offer_tuning(sink: &mut EngineSink<'_>, instance_id: &str, lot: &MarketOffer) {
    let Some(upgrades) = lot.upgrades.as_ref() else {
        return;
    };
    let Some(card) = crate::state::find_instance(sink.state, instance_id).cloned() else {
        return;
    };
    let hidden_from = crate::effects::card_scope::unreadable_by(sink.state, &card);
    if let Some(live) = crate::state::find_instance_mut(sink.state, instance_id) {
        live.tuning = match live.tuning.take() {
            None => lot.tuning.clone(),
            had => crate::tuning::sum_tunings(&[had, lot.tuning.clone()]),
        };
        crate::tuning::tidy_tuning(live);
    }
    // R6554000: Lucky and Unlucky settle as each Upgrade did.
    crate::luck::settle(sink.state, instance_id);
    for change in upgrades {
        // `tune_once`: a change that moved nothing on a card every seat reads goes unreported.
        if *change == TuningChange::None && hidden_from.is_empty() {
            continue;
        }
        sink.events.push(GameEvent::Upgraded {
            instance_id: card.id.clone(),
            def_id: card.def_id.clone(),
            change: change.clone(),
            hidden_from: (!hidden_from.is_empty()).then(|| hidden_from.clone()),
        });
    }
}

/// R1853003, R3047001, R3047003: the buy, after `why_market_buy_refused`: `marketBought` (hidden as
/// `addedToHand`), Credits paid, stock counted, card added at `MARKETPLACE_BOUGHT_COST` with the lot's
/// Upgrades (R7580002). Nothing is played.
/// R10343019: `radiant` buys a contract Radiant, at `radiant_price`.
pub fn apply_market_buy(
    sink: &mut EngineSink<'_>,
    player: PlayerId,
    offer: i32,
    radiant: bool,
) -> Result<(), EngineError> {
    why_market_buy_refused(sink.state, player, offer, radiant)?;
    let Some((at, lot)) = sink.state.marketplace.as_ref().and_then(|market| {
        offered_to(market, player)
            .nth(offer as usize)
            .map(|(at, lot)| (at, lot.clone()))
    }) else {
        return Err(EngineError::new(format!("no offer {offer} at the Marketplace")));
    };
    if lot.glitch == Some(true) {
        buy_glitch(sink, player);
        return Ok(());
    }
    let radiant = radiant || lot.radiant == Some(true);
    let price = if radiant {
        radiant_price(&lot).unwrap_or(lot.price)
    } else {
        lot.price
    };
    let mut card = bought_card(&mut *sink.state, &lot.def_id, player, radiant);
    sink.events.push(GameEvent::MarketBought {
        player,
        instance_id: card.id.clone(),
        def_id: card.def_id.clone(),
        radiant: radiant.then_some(true),
        credits: price,
    });
    spend_market_credits(sink, player, price);
    if let Some(bought) = sink
        .state
        .marketplace
        .as_mut()
        .and_then(|market| market.offers.get_mut(at))
    {
        bought.bought[player] += 1;
    }
    if crate::draw::add_to_hand(sink, &mut card) == crate::draw::AddToHandOutcome::Hand {
        land_offer_tuning(sink, &card.id, &lot);
    }
    Ok(())
}

/// R8190004: what a lot costs now: 0 while a Glitch hovers over it.
fn lot_price(lot: &MarketOffer) -> i32 {
    if lot.glitch == Some(true) { 0 } else { lot.price }
}

/// R10343019: what a contract asks in Radiant mode; `None` for any other lot, and under a Glitch, whose buy
/// is the Glitch.
pub fn radiant_price(lot: &MarketOffer) -> Option<i32> {
    (lot.shop.is_some() && lot.glitch != Some(true))
        .then_some(lot.price * MARKETPLACE_RADIANT_PRICE_MULTIPLIER)
}

/// R8190004: a buy under a Glitch: a free Glitch, and every Glitch over `player`'s lots gone.
fn buy_glitch(sink: &mut EngineSink<'_>, player: PlayerId) {
    let mut card = bought_card(&mut *sink.state, GLITCH_DEF_ID, player, false);
    sink.events.push(GameEvent::MarketBought {
        player,
        instance_id: card.id.clone(),
        def_id: card.def_id.clone(),
        radiant: None,
        credits: 0,
    });
    if let Some(market) = sink.state.marketplace.as_mut() {
        for offer in market
            .offers
            .iter_mut()
            .filter(|offer| offer.owner == Some(player))
        {
            offer.glitch = None;
        }
    }
    crate::draw::add_to_hand(sink, &mut card);
}

/// R1853005: "add a lot for the rest of the game": opens if closed, draws one defined card of `pool` for
/// `player` alone at fixed `price`, never Radiant, `MARKETPLACE_FIXED_LOT_STOCK` copies renewed each turn
/// start (R2250002).
pub fn add_fixed_market_lot(sink: &mut EngineSink<'_>, player: PlayerId, pool: &[String], price: i32) {
    open_marketplace(sink);
    let found: Vec<&String> = pool
        .iter()
        .filter(|id| find_def(Some(&*sink.state), id).is_some())
        .collect();
    let Some(def_id) = sink.rng.pick(&found).map(|id| (*id).clone()) else {
        return;
    };
    let price = price.max(0);
    if let Some(market) = sink.state.marketplace.as_mut() {
        market.offers.push(MarketOffer {
            def_id,
            radiant: None,
            base: price,
            price,
            stock: MARKETPLACE_FIXED_LOT_STOCK,
            bought: PerPlayer::new(0, 0),
            owner: Some(player),
            fixed: Some(true),
            buffs: None,
            upgrades: None,
            tuning: None,
            shop: None,
            glitch: None,
        });
    }
}

/// R7580003: the id a Buffed lot's drawn card carries in its view, off the state's ids (`c<n>`), so nothing the
/// view reads by id finds another card.
pub const MARKET_OFFER_CARD_ID: &str = "marketOffer";

/// R7580003: a Buffed lot's Buffs as its owner reads them: each change, and a declared number's value before
/// and after it, on the card's printed face (`params::param_value`).
fn upgrades_view(
    state: &GameState,
    card: &CardInstance,
    upgrades: &[TuningChange],
) -> Vec<MarketUpgradeView> {
    let mut moved: Vec<(String, i32)> = Vec::new();
    upgrades
        .iter()
        .map(|change| {
            let (from, to) = match change {
                TuningChange::Number { key, delta } => {
                    let printed = crate::params::param_value(state, Some(card), key, Default::default());
                    let before: i32 = moved
                        .iter()
                        .filter(|(moved_key, _)| moved_key == key)
                        .map(|(_, delta)| delta)
                        .sum();
                    moved.push((key.clone(), *delta));
                    (Some(printed + before), Some(printed + before + delta))
                }
                _ => (None, None),
            };
            MarketUpgradeView {
                change: change.clone(),
                from,
                to,
            }
        })
        .collect()
}

/// R7580003: a Buffed lot's card as its buy adds it to `viewer`'s hand, its Buffs on it, at its printed cost as
/// every offer's face shows.
fn offered_card(offer: &MarketOffer, at: usize, viewer: PlayerId) -> CardInstance {
    let mut scratch: u32 = 0;
    let mut card = bought_card(&mut scratch, &offer.def_id, viewer, offer.radiant == Some(true));
    card.id = format!("{MARKET_OFFER_CARD_ID}{at}");
    card.cost_override = None;
    card
}

/// R1853003, R2250002, §10.8: `viewer`'s Marketplace, `None` while closed: their lots and, while they may
/// act, an unlisted buy's refusal. `sales` is always empty (R4410000); others' offers stay hidden (R97), their
/// Buffs with them (R7580003).
pub fn marketplace_view(state: &GameState, viewer: PlayerId) -> Option<MarketplaceView> {
    let market = state.marketplace.as_ref()?;
    let may_act = state.result.is_none()
        && state.phase == Phase::Main
        && state.pending.is_none()
        && state.active == viewer;
    let offers = offered_to(market, viewer)
        .enumerate()
        .map(|(at, (_, offer))| {
            let index = at as i32;
            let refusal = |radiant: bool| {
                why_market_buy_refused(state, viewer, index, radiant)
                    .err()
                    .filter(|_| may_act)
                    .map(|refusal| refusal.message)
                    .filter(|message| !message.is_empty())
            };
            let radiant_price = radiant_price(offer);
            let (upgrades, card) = match offer.upgrades.as_deref() {
                Some(upgrades) if !upgrades.is_empty() => {
                    let mut card = offered_card(offer, at, viewer);
                    let upgrades = upgrades_view(state, &card, upgrades);
                    card.tuning = offer.tuning.clone();
                    let mut view = crate::view_for::offered_card_view(state, &card, viewer);
                    view.cost = query_cost(def_of(Some(state), &offer.def_id));
                    (Some(upgrades), Some(view))
                }
                _ => (None, None),
            };
            MarketOfferView {
                offer: index,
                def_id: offer.def_id.clone(),
                radiant: offer.radiant,
                price: lot_price(offer),
                left: market_left(offer, viewer),
                fixed: offer.fixed,
                upgrades,
                card,
                shop: offer.shop,
                radiant_price,
                radiant_reason: radiant_price.and_then(|_| refusal(true)),
                reason: refusal(false),
                glitch: offer.glitch,
            }
        })
        .collect();
    Some(MarketplaceView {
        offers,
        sales: Vec::new(),
    })
}
