//! Stinkyscape's Resources and Credits (#1840, R1840000–R1840006; #2250, R2250000, R2250001;
//! docs/stinkyscape-set.md ST3, ST5).
//!
//! A Resource is a (0) Spell token with `CardDef.resource` (rarity, prices), a hand card (R2250000) that pays
//! its quote in Credits when played or discarded (R2250001). Credits (`PlayerState.market_credits`) are
//! public, absent until gained (R1840005), apart from Jlarna's credit line (R1223), and spent at the
//! Marketplace (#1853), opened by the first gain (R1853000). The verbs are `effects::tray`'s.

use crate::catalog::{DrawTally, find_def, identity_of, record_draw, registered_catalog, times_drawn};
use crate::config::{HAND_SALE_PRICE, HAND_SALE_RADIANT_PRICE, ICE_MINER_ODDS, RESOURCE_RARITY_ODDS};
use crate::rng::Rng;
use crate::script::EngineSink;
use crate::state::{CardInstance, GameState, new_instance};
use crate::wire::{GameEvent, PlayerId, PrintedRarity, ResourcePrice, Zone};

/// R1840002: every Resource id that rolls, shipped or not (R1420's gate aside), sorted: what a roll over all
/// Resources and the Marketplace's quotes draw on. R5680002: one whose `rolls` is `Some(false)` is left out.
pub fn resource_def_ids() -> Vec<String> {
    match crate::catalog::own_lists() {
        Some(lists) => lists.resources.get_or_init(rolling_resource_ids).clone(),
        None => rolling_resource_ids(),
    }
}

fn rolling_resource_ids() -> Vec<String> {
    let mut ids: Vec<String> = registered_catalog()
        .values()
        .filter(|def| def.resource.is_some_and(|resource| resource.rolls()))
        .map(|def| def.id.clone())
        .collect();
    ids.sort();
    ids
}

/// R5680002: every Resource id, one that never rolls (`rolls: Some(false)`) included, sorted: what a gain
/// whose pool names its Resources draws on, so a pool that names a Water still gains it.
fn pooled_resource_def_ids() -> Vec<String> {
    let mut ids: Vec<String> = registered_catalog()
        .values()
        .filter(|def| def.resource.is_some())
        .map(|def| def.id.clone())
        .collect();
    ids.sort();
    ids
}

/// R1840002: a Resource's rarity.
fn resource_rarity(state: &GameState, def_id: &str) -> Option<PrintedRarity> {
    find_def(Some(state), def_id)
        .and_then(|def| def.resource)
        .map(|resource| resource.rarity)
}

/// R1840002: one random Resource id (of `pool`, if any): a weighted rarity draw (`catalog::roll_weighted`'s
/// order), then a uniform pick; no candidate, no draw. A run uses `roll_resource_unique` (R3563000).
pub fn roll_resource(state: &GameState, rng: &mut Rng, pool: Option<&[String]>) -> Option<String> {
    roll_resource_unique(state, rng, pool, &mut DrawTally::new())
}

/// R3563000: only the run's least-drawn candidates roll, so none repeats until all have come (rarity odds as
/// R1840002).
pub fn roll_resource_unique(
    state: &GameState,
    rng: &mut Rng,
    pool: Option<&[String]>,
    tally: &mut DrawTally,
) -> Option<String> {
    // R5680002: a roll over all Resources skips one that never rolls; a pool that names it reaches it.
    let ids = match pool {
        Some(_) => pooled_resource_def_ids(),
        None => resource_def_ids(),
    };
    let mut candidates: Vec<(String, PrintedRarity)> = ids
        .into_iter()
        .filter(|id| pool.is_none_or(|pool| pool.contains(id)))
        // R2201001: a held game rolls no Legendary or Mythic Resource.
        .filter(|id| !find_def(Some(state), id).is_some_and(crate::catalog::held_out))
        .filter_map(|id| resource_rarity(state, &id).map(|rarity| (id, rarity)))
        .collect();
    // R3563000: keep the least-drawn; an empty tally keeps all.
    let fewest = candidates.iter().map(|(id, _)| times_drawn(tally, id)).min();
    // R6369000: a format game keeps its least-drawn fits, unless a Resource outside the format is drawn fewer
    // times; with no fit, or no format, the least-drawn of all.
    let fits = |id: &String| find_def(Some(state), id).is_some_and(crate::catalog::in_pool_format);
    let fewest_fit = candidates
        .iter()
        .filter(|(id, _)| crate::catalog::pool_format().is_some() && fits(id))
        .map(|(id, _)| times_drawn(tally, id))
        .min();
    match fewest_fit {
        Some(fewest_fit) if Some(fewest_fit) <= fewest => {
            candidates.retain(|(id, _)| fits(id) && times_drawn(tally, id) == fewest_fit);
        }
        _ => candidates.retain(|(id, _)| Some(times_drawn(tally, id)) == fewest),
    }
    let table: Vec<(PrintedRarity, i32)> = RESOURCE_RARITY_ODDS
        .iter()
        .copied()
        .filter(|(rarity, _)| candidates.iter().any(|(_, held)| held == rarity))
        .collect();
    let (last, _) = *table.last()?;
    let total: i32 = table.iter().map(|(_, weight)| weight).sum();
    let mut at = rng.int(total);
    let mut rolled = last;
    for (rarity, weight) in &table {
        if at < *weight {
            rolled = *rarity;
            break;
        }
        at -= weight;
    }
    let of_rarity: Vec<&String> = candidates
        .iter()
        .filter(|(_, rarity)| *rarity == rolled)
        .map(|(id, _)| id)
        .collect();
    // R3563000: count the gain for the run's next roll.
    let id = rng.pick(&of_rarity).map(|id| (*id).clone())?;
    record_draw(tally, &id);
    Some(id)
}

/// R5382003: Common lowest (`PrintedRarity::ALL`'s order).
fn rarity_rank(state: &GameState, def_id: Option<&str>) -> Option<usize> {
    let rarity = def_id.and_then(|id| resource_rarity(state, id))?;
    PrintedRarity::ALL.iter().position(|each| *each == rarity)
}

/// R5382003 (Stinkyscape #64 to #66): Lucky X rolls X more times (§6.1), keeping the rarest (first on a tie),
/// the commonest below 0; each reads the old tally, only the kept one counts (R3563000).
pub fn roll_resource_lucky(
    state: &GameState,
    rng: &mut Rng,
    pool: Option<&[String]>,
    tally: &mut DrawTally,
    lucky: i32,
) -> Option<String> {
    if lucky == 0 {
        return roll_resource_unique(state, rng, pool, tally);
    }
    let seen = tally.clone();
    let kept = rng.lucky(
        lucky,
        |rng| roll_resource_unique(state, rng, pool, &mut seen.clone()),
        |kept, next| {
            if rarity_rank(state, next.as_deref()) > rarity_rank(state, kept.as_deref()) {
                next
            } else {
                kept
            }
        },
    );
    if let Some(id) = &kept {
        record_draw(tally, id);
    }
    kept
}

/// R5680002 (S++ #17, #18): the Water or Heavy Water an Ice Miner gains, rolled over `ICE_MINER_ODDS` at net
/// luck `lucky` (`catalog::roll_weighted`: above 0 keeps the better, below 0 the worse).
pub fn roll_ice_miner(rng: &mut Rng, lucky: i32) -> String {
    crate::catalog::roll_weighted(rng, ICE_MINER_ODDS, lucky)
}

/// R1840001, R1853002: uniform in a face's sell range.
pub fn draw_sell_price(rng: &mut Rng, price: ResourcePrice) -> i32 {
    price.sell_min + rng.int(price.sell_max.max(price.sell_min) - price.sell_min + 1)
}

/// R1840001, R2250001: a Resource's worth: the open Marketplace's quote, no draw (R1853002), else a draw in
/// its sell range; 0 if none. R3548002: a Warhero Token's game-wide worth. R4410000: a `paysCredits` card (S
/// #89) likewise, its range `HAND_SALE_PRICE`.
pub fn sell_price(state: &GameState, rng: &mut Rng, card: &CardInstance) -> i32 {
    if let Some(worth) = crate::warhero::worth_of(state, card) {
        return worth;
    }
    if let Some(quote) = crate::marketplace::sell_quote(state, card) {
        return quote;
    }
    let price = match find_def(Some(state), &card.def_id).and_then(|def| def.resource) {
        Some(resource) if card.radiant => resource.radiant,
        Some(resource) => resource.base,
        None if pays_credits_like_a_resource(card) => hand_sale_price(card.radiant),
        None => return 0,
    };
    draw_sell_price(rng, price)
}

/// R1840005: reported by the public `marketCreditsChanged`; a gain of 0 or less does nothing, so Credits stay
/// absent until gained.
/// R7769000: raised first by the player's Credits bonus, rounded down; R7769005: then reported as a gain.
pub fn add_market_credits(sink: &mut EngineSink<'_>, player: PlayerId, amount: i32) {
    if amount <= 0 {
        return;
    }
    let amount = crate::market_auras::boosted_credits(sink.state, player, amount);
    crate::marketplace::open_marketplace(sink);
    let value = sink.state.players[player].market_credits.unwrap_or(0) + amount;
    sink.state.players[player].market_credits = Some(value);
    sink.events
        .push(GameEvent::MarketCreditsChanged { player, value });
    crate::market_auras::report_gain(sink, player, crate::wire::GainedResource::Credits, amount);
}

/// R1853003: a price the Marketplace checked they hold.
pub fn spend_market_credits(sink: &mut EngineSink<'_>, player: PlayerId, amount: i32) {
    let value = sink.state.players[player].market_credits.unwrap_or(0) - amount;
    sink.state.players[player].market_credits = Some(value);
    sink.events
        .push(GameEvent::MarketCreditsChanged { player, value });
}

/// R1840000, R2250000: opens the Marketplace first; hidden as any gain (R97), burned by a full hand (R4).
/// R7769005: one that reaches the hand is a Resource gained.
pub fn gain_resource(sink: &mut EngineSink<'_>, player: PlayerId, def_id: &str, radiant: bool) {
    crate::marketplace::open_marketplace(sink);
    let mut card = new_instance(&mut *sink.state, def_id, player, Zone::Hand { player });
    card.radiant = radiant;
    if crate::draw::add_to_hand(sink, &mut card) == crate::draw::AddToHandOutcome::Hand {
        crate::market_auras::report_gain(sink, player, crate::wire::GainedResource::Resource, 1);
    }
}

/// R2250000, R2250001: its definition carries `resource`. R3548002: a Warhero Token is one too, though
/// `resource_def_ids` never lists it (it pays the game-wide worth).
pub fn is_resource_card(state: &GameState, card: &CardInstance) -> bool {
    find_def(Some(state), &card.def_id).is_some_and(|def| def.resource.is_some())
        || crate::warhero::is_warhero_token(&card.def_id)
}

/// R4410000: `StaticFlags.pays_credits` (Stinkyscape #89) on its registered face, so a Vanilla one pays as a
/// Vanilla Resource.
pub fn pays_credits_like_a_resource(card: &CardInstance) -> bool {
    face_pays_credits(&card.def_id, card.radiant)
}

/// R4410000, R5524000: whether the face of `def_id` shown (`radiant`) sets `StaticFlags.pays_credits`,
/// read off its registered script: what `pays_credits_like_a_resource` asks of a card, asked of a
/// definition, so a face that prints the card (R5524000) needs no instance. R9455000: of the card it is.
pub fn face_pays_credits(def_id: &str, radiant: bool) -> bool {
    crate::scripts::registered_entry(identity_of(def_id)).is_some_and(|entry| {
        let face = if radiant { &entry.radiant } else { &entry.base };
        face.flags().pays_credits == Some(true)
    })
}

/// R4410000, R5524000: the range a `paysCredits` face's Credits are drawn in, which its face prints too
/// (R5524000).
pub const fn hand_sale_price(radiant: bool) -> ResourcePrice {
    if radiant {
        HAND_SALE_RADIANT_PRICE
    } else {
        HAND_SALE_PRICE
    }
}

/// R2250001: a Resource played or discarded from hand pays `sell_price`, as does a `pays_credits` card
/// (R4410000).
pub fn pay_resource_credits(sink: &mut EngineSink<'_>, player: PlayerId, card: &CardInstance) {
    if !is_resource_card(sink.state, card) && !pays_credits_like_a_resource(card) {
        return;
    }
    let credits = sell_price(sink.state, sink.rng, card);
    add_market_credits(sink, player, credits);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// R1840002: the table's weights are the percents the rule prints.
    #[test]
    fn the_rarity_odds_add_to_100() {
        let total: i32 = RESOURCE_RARITY_ODDS.iter().map(|(_, weight)| weight).sum();
        assert_eq!(total, 100);
        assert_eq!(RESOURCE_RARITY_ODDS.len(), PrintedRarity::ALL.len());
    }
}
