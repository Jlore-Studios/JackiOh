//! Stinkyscape's Marketplace (R1853000–R1853005, R2250002, R3047000–R3047004; docs/stinkyscape-set.md ST3),
//! on the night market's shop (Meditative #42, R1000) and Credits (`resources.rs`).
//!
//! It opens for both players at the first Resource or Credits gained (R1853000); before that
//! `GameState.marketplace` is absent. Each turn start rerolls that player's offers (opening rolls both,
//! R2250002) and quotes Resources (R1853002), then `paysCredits` cards (R4410000). Offers may roll Buffed or
//! Nerfed (R3047002, R3047003); an effect's lot is its caster's, fixed-price and untuned (R1853005).
//!
//! Buying: own main phase, no prompt, Credits not mana (`marketBuy { offer }`, R1853003), one check
//! everywhere (`why_market_buy_refused`, §9.3); hidden like a gain (R97), the card costing (0) (R3047001).
//! Nothing sells (`NOTHING_SELLS`, R4410000): a Resource or `paysCredits` card (S #89 Spice) pays Credits as
//! played or discarded (R2250001, R4410000), its quote in braces (R3047004, `preview.rs`).
//!
//! Rolls and price moves draw from the match's rng in this file's order (§10.7); opening and rolling report
//! nothing (R1853000).

use crate::catalog::{def_of, find_def, made_by_a_rule, query_cost, registered_catalog, set_is_open};
use crate::config::{
    HAND_SALE_PRICE, HAND_SALE_RADIANT_PRICE, MARKETPLACE_BOUGHT_COST, MARKETPLACE_BUFF_CHANCE,
    MARKETPLACE_BUFF_PRICE_PERCENT, MARKETPLACE_CREDITS_PER_MANA, MARKETPLACE_CREDITS_PER_MANA_PAST,
    MARKETPLACE_FIXED_LOT_STOCK, MARKETPLACE_FULL_PRICE_MANA, MARKETPLACE_MARKUP_PERCENT,
    MARKETPLACE_NERF_CHANCE, MARKETPLACE_NERF_PRICE_PERCENT, MARKETPLACE_OFFER_STOCK,
    MARKETPLACE_OFFERS_PER_TURN, MARKETPLACE_PRICE_BASE, MARKETPLACE_PRICE_SPREAD_DIVISOR,
    MARKETPLACE_RADIANT_CHANCE, MARKETPLACE_RADIANT_PRICE_MULTIPLIER, MARKETPLACE_TABLE,
    MARKETPLACE_TUNE_MAX, MARKETPLACE_ZERO_COST_PRICE, MarketLot, MarketPool, PERCENT,
};
use crate::effects::tune::{TuneDirection, degrade_sparing_cost, tune_once};
use crate::resolve::{HookOptions, make_context};
use crate::resources::{draw_sell_price, resource_def_ids, spend_market_credits};
use crate::rng::Rng;
use crate::script::EngineSink;
use crate::state::{
    CardInstance, EngineError, GameState, MarketOffer, Marketplace, ResourceQuote, new_instance,
};
use crate::wire::{
    CardDef, GameEvent, MarketOfferView, MarketplaceView, PerPlayer, Phase, PlayerId, Zone, has_keyword,
    opponent_of,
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

/// R3047002: each Buff or Nerf compounds `MARKETPLACE_BUFF_PRICE_PERCENT` or
/// `MARKETPLACE_NERF_PRICE_PERCENT`, rounded down once (whole Credits, R1853002), in a wider integer so it
/// neither rounds per step nor overflows.
pub fn tuned_price(price: i32, buffs: i32, nerfs: i32) -> i32 {
    let mut scaled = i128::from(price);
    let mut whole = 1_i128;
    for (steps, percent) in [
        (buffs, MARKETPLACE_BUFF_PRICE_PERCENT),
        (nerfs, MARKETPLACE_NERF_PRICE_PERCENT),
    ] {
        for _ in 0..steps.max(0) {
            scaled *= i128::from(percent);
            whole *= i128::from(PERCENT);
        }
    }
    i32::try_from(scaled / whole).unwrap_or(i32::MAX)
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
/// non-tokens in catalog order (all, or R1881006 a base-face keyword's), or (R3869004) open sets' tagged
/// cards; never a rule-made card (R1857001's Dormant Starship).
fn pool_ids(state: &GameState, pool: MarketPool) -> Vec<String> {
    let in_set = |def: &CardDef, set| def.set == set && !def.token && !made_by_a_rule(def);
    let ids: Vec<String> = match pool {
        MarketPool::Ids(ids) => ids
            .iter()
            .filter(|id| find_def(Some(state), id).is_some())
            .map(|id| (*id).to_string())
            .collect(),
        MarketPool::OpenIds(ids) => ids
            .iter()
            .filter(|id| find_def(Some(state), id).is_some_and(|def| set_is_open(def.set)))
            .map(|id| (*id).to_string())
            .collect(),
        MarketPool::Set(set) => registered_catalog()
            .values()
            .filter(|def| in_set(def, set))
            .map(|def| def.id.clone())
            .collect(),
        MarketPool::SetKeyword(set, keyword) => registered_catalog()
            .values()
            .filter(|def| in_set(def, set) && has_keyword(&def.base.keywords, keyword))
            .map(|def| def.id.clone())
            .collect(),
        // R3869004: by tag, and name when it names one.
        MarketPool::Tagged {
            sets,
            tag,
            tokens,
            name,
        } => registered_catalog()
            .values()
            .filter(|def| {
                sets.contains(&def.set)
                    && set_is_open(def.set)
                    && def.is_token() == tokens
                    && !made_by_a_rule(def)
                    && def.tags.contains(&tag)
                    && name.is_none_or(|(text, holds)| def.name.contains(text) == holds)
            })
            .map(|def| def.id.clone())
            .collect(),
    };
    shifted_pool_ids(pool, ids)
}

/// #6646 (#3117, R380): the probe rotates the catalog-order pools as if one more card had joined
/// them, so a test pinning where a roll lands fails before that card does. `Ids`/`OpenIds` are
/// hand-written lists no card join moves; `roll_weighted`'s tables are fixed. No rng draw, so no
/// game, replay or hash changes.
#[cfg(feature = "pool-probe")]
fn shifted_pool_ids(pool: MarketPool, mut ids: Vec<String>) -> Vec<String> {
    if matches!(
        pool,
        MarketPool::Set(_) | MarketPool::SetKeyword(_, _) | MarketPool::Tagged { .. }
    ) {
        let by = crate::testkit::pool_probe::pool_shift() % ids.len().max(1);
        ids.rotate_left(by);
    }
    ids
}

/// No probe: a lot's ids stay in fixed order.
#[cfg(not(feature = "pool-probe"))]
fn shifted_pool_ids(_pool: MarketPool, ids: Vec<String>) -> Vec<String> {
    ids
}

/// R2250002, R3047000, R3047002: `MARKETPLACE_OFFERS_PER_TURN` single-copy offers, each drawing in order: a
/// lot (by counts of those with cards left), an unoffered card, Radiant (`MARKETPLACE_RADIANT_CHANCE`), Buffs
/// (`MARKETPLACE_BUFF_CHANCE`, repeated), with none Nerfs (`MARKETPLACE_NERF_CHANCE`), then the price moved
/// (R1853002).
pub fn roll_offers(
    state: &GameState,
    rng: &mut Rng,
    table: &[MarketLot],
    player: PlayerId,
) -> Vec<MarketOffer> {
    let mut lots: Vec<(i32, Vec<String>)> = table
        .iter()
        .filter(|lot| lot.count > 0)
        .map(|lot| {
            // R2201001: a held game offers no Legendary or Mythic card.
            let ids = pool_ids(state, lot.pool)
                .into_iter()
                .filter(|id| !find_def(Some(state), id).is_some_and(crate::catalog::held_out))
                .collect();
            (lot.count, ids)
        })
        .collect();
    let mut offers: Vec<MarketOffer> = Vec::new();
    for _ in 0..MARKETPLACE_OFFERS_PER_TURN {
        for (_, ids) in lots.iter_mut() {
            ids.retain(|id| offers.iter().all(|offer| offer.def_id != *id));
        }
        // R6369000: a format game rolls among the lots with an unoffered fit and offers a fit, while any is
        // left; then every remaining id, as a game with no format does.
        let fits = |id: &String| find_def(Some(state), id).is_some_and(crate::catalog::in_pool_format);
        let preferring =
            crate::catalog::pool_format().is_some() && lots.iter().any(|(_, ids)| ids.iter().any(fits));
        let open = |ids: &Vec<String>| {
            if preferring {
                ids.iter().any(fits)
            } else {
                !ids.is_empty()
            }
        };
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
        let def_id = if preferring {
            let places: Vec<usize> = (0..ids.len()).filter(|place| fits(&ids[*place])).collect();
            ids.remove(places[rng.int(places.len() as i32) as usize])
        } else {
            ids.remove(rng.int(ids.len() as i32) as usize)
        };
        let radiant = rng.chance(MARKETPLACE_RADIANT_CHANCE);
        let buffs = repeated_rolls(rng, MARKETPLACE_BUFF_CHANCE);
        let nerfs = if buffs == 0 {
            repeated_rolls(rng, MARKETPLACE_NERF_CHANCE)
        } else {
            0
        };
        let base = tuned_price(
            market_card_price(def_of(Some(state), &def_id), radiant),
            buffs,
            nerfs,
        );
        let price = moved_price(rng, base);
        offers.push(MarketOffer {
            def_id,
            radiant: radiant.then_some(true),
            base,
            price,
            stock: MARKETPLACE_OFFER_STOCK,
            bought: PerPlayer::new(0, 0),
            owner: Some(player),
            fixed: None,
            buffs: (buffs > 0).then_some(buffs),
            nerfs: (nerfs > 0).then_some(nerfs),
        });
    }
    offers
}

/// R2250002: old offers go, new follow, effect lots renew (R1853005).
fn reroll_for(sink: &mut EngineSink<'_>, player: PlayerId) {
    let Some(mut market) = sink.state.marketplace.take() else {
        return;
    };
    let fresh = roll_offers(sink.state, sink.rng, marketplace_table(), player);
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
/// closed. R3548002: a Warhero Token always quotes the game-wide worth for the hand's braces.
pub fn sell_quote(state: &GameState, card: &CardInstance) -> Option<i32> {
    if let Some(worth) = crate::warhero::worth_of(state, card) {
        return Some(worth);
    }
    let quote = state
        .marketplace
        .as_ref()?
        .quotes
        .iter()
        .find(|quote| quote.def_id == card.def_id)?;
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
/// prompt, open, lot exists, copy left, Credits, hand room.
pub fn why_market_buy_refused(state: &GameState, player: PlayerId, offer: i32) -> Result<(), EngineError> {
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
    if credits < lot.price {
        return Err(EngineError::new(format!(
            "{name} costs {} Credits and you have {credits}",
            lot.price
        )));
    }
    if crate::query::room_in(state, player, crate::zones::OffFieldZone::Hand) == 0 {
        return Err(EngineError::new("your hand is full"));
    }
    Ok(())
}

/// R3047003: a lot's tuning lands on the bought card in hand (§6.3, R386): each Buff an Upgrade, each Nerf a
/// `degrade_sparing_cost`, so it stays (0) (R3047001); each draws from the match rng after `marketBought`.
fn land_offer_tuning(sink: &mut EngineSink<'_>, player: PlayerId, instance_id: &str, lot: &MarketOffer) {
    let Some(card) = crate::state::find_instance(sink.state, instance_id).cloned() else {
        return;
    };
    let mut ctx = make_context(
        sink,
        Some(&card),
        HookOptions {
            controller: Some(player),
            ..HookOptions::default()
        },
    );
    for _ in 0..lot.buffs.unwrap_or(0).max(0) {
        tune_once(&mut ctx, &card, TuneDirection::Upgrade, true);
    }
    for _ in 0..lot.nerfs.unwrap_or(0).max(0) {
        degrade_sparing_cost(&mut ctx, &card);
    }
}

/// R1853003, R3047001, R3047003: the buy, after `why_market_buy_refused`: `marketBought` (hidden as
/// `addedToHand`), Credits paid, stock counted, card added at `MARKETPLACE_BOUGHT_COST` with the lot's
/// tuning. Nothing is played.
pub fn apply_market_buy(sink: &mut EngineSink<'_>, player: PlayerId, offer: i32) -> Result<(), EngineError> {
    why_market_buy_refused(sink.state, player, offer)?;
    let Some((at, lot)) = sink.state.marketplace.as_ref().and_then(|market| {
        offered_to(market, player)
            .nth(offer as usize)
            .map(|(at, lot)| (at, lot.clone()))
    }) else {
        return Err(EngineError::new(format!("no offer {offer} at the Marketplace")));
    };
    let mut card = new_instance(&mut *sink.state, &lot.def_id, player, Zone::Hand { player });
    card.radiant = lot.radiant == Some(true);
    card.cost_override = Some(MARKETPLACE_BOUGHT_COST);
    sink.events.push(GameEvent::MarketBought {
        player,
        instance_id: card.id.clone(),
        def_id: card.def_id.clone(),
        radiant: lot.radiant,
        credits: lot.price,
    });
    spend_market_credits(sink, player, lot.price);
    if let Some(bought) = sink
        .state
        .marketplace
        .as_mut()
        .and_then(|market| market.offers.get_mut(at))
    {
        bought.bought[player] += 1;
    }
    if crate::draw::add_to_hand(sink, &mut card) == crate::draw::AddToHandOutcome::Hand {
        land_offer_tuning(sink, player, &card.id, &lot);
    }
    Ok(())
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
            nerfs: None,
        });
    }
}

/// R1853003, R2250002, §10.8: `viewer`'s Marketplace, `None` while closed: their lots and, while they may
/// act, an unlisted buy's refusal. `sales` is always empty (R4410000); others' offers stay hidden (R97).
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
            let reason = if may_act {
                why_market_buy_refused(state, viewer, index)
                    .err()
                    .map(|refusal| refusal.message)
                    .filter(|message| !message.is_empty())
            } else {
                None
            };
            MarketOfferView {
                offer: index,
                def_id: offer.def_id.clone(),
                radiant: offer.radiant,
                price: offer.price,
                left: market_left(offer, viewer),
                fixed: offer.fixed,
                buffs: offer.buffs,
                nerfs: offer.nerfs,
                reason,
            }
        })
        .collect();
    Some(MarketplaceView {
        offers,
        sales: Vec::new(),
    })
}
