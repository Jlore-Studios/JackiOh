//! Stinkyscape's Resources and Credits (#1840, R1840000–R1840006; #2250, R2250000, R2250001;
//! docs/stinkyscape-set.md ST3, ST5).
//!
//! A Resource is a (0) Spell token whose definition carries `resource` (`CardDef.resource`): its
//! rarity and its prices. It is a hand card like any other (R2250000), and played or discarded from the
//! hand it pays its player Credits, its quote (R2250001).
//!
//! Credits (`PlayerState.market_credits`) are a public count per player, absent until first gained
//! (R1840005), named apart from Jlarna's credit line (R1223), and spent at the Marketplace (#1853),
//! which the first Resource or Credits either player gains opens (R1853000). The verbs a card script
//! composes are `effects::tray`'s; this module is the rule they share.

use crate::catalog::{DrawTally, find_def, record_draw, registered_catalog, times_drawn};
use crate::config::{HAND_SALE_PRICE, HAND_SALE_RADIANT_PRICE, RESOURCE_RARITY_ODDS};
use crate::rng::Rng;
use crate::script::EngineSink;
use crate::state::{CardInstance, GameState, new_instance};
use crate::wire::{GameEvent, PlayerId, PrintedRarity, ResourcePrice, Zone};

/// R1840002: the ids of every Resource the catalog holds, shipped or not (R1420's set gate does not
/// reach it), sorted.
pub fn resource_def_ids() -> Vec<String> {
    let mut ids: Vec<String> = registered_catalog()
        .values()
        .filter(|def| def.resource.is_some())
        .map(|def| def.id.clone())
        .collect();
    ids.sort();
    ids
}

/// R1840002: the rarity a Resource's definition rolls as, `None` for a card that is no Resource.
fn resource_rarity(state: &GameState, def_id: &str) -> Option<PrintedRarity> {
    find_def(Some(state), def_id)
        .and_then(|def| def.resource)
        .map(|resource| resource.rarity)
}

/// R1840002: one random Resource's id, of the catalog's or only those `pool` names: the odds over the
/// rarities they hold (one draw, walked in the table's order as `catalog::roll_weighted` walks its),
/// then one of that rarity, uniformly. With no candidate, `None` and no draw. The one-draw form: a
/// run drawing several shares its tally through `roll_resource_unique` (R3563000).
pub fn roll_resource(state: &GameState, rng: &mut Rng, pool: Option<&[String]>) -> Option<String> {
    roll_resource_unique(state, rng, pool, &mut DrawTally::new())
}

/// R3563000: `roll_resource` through the run's tally: only the run's least-drawn candidates take the
/// rarity roll, so no Resource comes twice until every candidate has come once, while the rarity odds
/// still roll over what is left (R1840002).
pub fn roll_resource_unique(
    state: &GameState,
    rng: &mut Rng,
    pool: Option<&[String]>,
    tally: &mut DrawTally,
) -> Option<String> {
    let mut candidates: Vec<(String, PrintedRarity)> = resource_def_ids()
        .into_iter()
        .filter(|id| pool.is_none_or(|pool| pool.contains(id)))
        // R2201001: a held game rolls no Legendary or Mythic Resource.
        .filter(|id| !find_def(Some(state), id).is_some_and(crate::catalog::held_out))
        .filter_map(|id| resource_rarity(state, &id).map(|rarity| (id, rarity)))
        .collect();
    // R3563000: only the run's least-drawn stay; with the tally empty (always, while unique draws
    // do not hold) every candidate counts 0 and all stay.
    let fewest = candidates.iter().map(|(id, _)| times_drawn(tally, id)).min();
    candidates.retain(|(id, _)| Some(times_drawn(tally, id)) == fewest);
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
    // R3563000: the gain counts, so the run's next roll passes it by while its pool has fresher cards.
    let id = rng.pick(&of_rarity).map(|id| (*id).clone())?;
    record_draw(tally, &id);
    Some(id)
}

/// R5382003: a rarity's rank, Common lowest and Mythic highest (`PrintedRarity::ALL`'s order).
fn rarity_rank(state: &GameState, def_id: Option<&str>) -> Option<usize> {
    let rarity = def_id.and_then(|id| resource_rarity(state, id))?;
    PrintedRarity::ALL.iter().position(|each| *each == rarity)
}

/// R5382003 (Stinkyscape #64 to #66, the Miners mk3 to mk5, since issue #5382): a Resource rolled as
/// `roll_resource_unique` rolls it, Lucky X rolling X more times (§6.1) and keeping the rarest, the
/// earlier roll on a tie; below 0, keeping the commonest. Each roll reads the run's tally as it was, and
/// only the kept one counts in it (R3563000). With no Lucky it is the one roll.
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

/// R1840001, R1853002: a whole number drawn uniformly in one face's sell range.
pub fn draw_sell_price(rng: &mut Rng, price: ResourcePrice) -> i32 {
    price.sell_min + rng.int(price.sell_max.max(price.sell_min) - price.sell_min + 1)
}

/// R1840001, R2250001: what a Resource fetches now: its quote this turn while the Marketplace is open,
/// with no draw (R1853002); otherwise a draw in its face's sell range. 0, with no draw, for no Resource.
/// R3548002: a Warhero Token fetches the game-wide worth, doubled on its Radiant face, whatever the
/// Marketplace holds. R4410000: a card that pays Credits as a Resource does (`paysCredits`, S #89 Spice)
/// fetches its quote the same way, else a draw in `HAND_SALE_PRICE` (`HAND_SALE_RADIANT_PRICE` on its
/// Radiant face).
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

/// R1840005: raise `player`'s Credits by `amount`, reported by the public `marketCreditsChanged`. A gain
/// of 0 or less changes and reports nothing, so Credits stay absent until first gained.
pub fn add_market_credits(sink: &mut EngineSink<'_>, player: PlayerId, amount: i32) {
    if amount <= 0 {
        return;
    }
    crate::marketplace::open_marketplace(sink);
    let value = sink.state.players[player].market_credits.unwrap_or(0) + amount;
    sink.state.players[player].market_credits = Some(value);
    sink.events
        .push(GameEvent::MarketCreditsChanged { player, value });
}

/// R1853003: `player`'s Credits fall by `amount`, a price the Marketplace refused unless they held it.
pub fn spend_market_credits(sink: &mut EngineSink<'_>, player: PlayerId, amount: i32) {
    let value = sink.state.players[player].market_credits.unwrap_or(0) - amount;
    sink.state.players[player].market_credits = Some(value);
    sink.events
        .push(GameEvent::MarketCreditsChanged { player, value });
}

/// R1840000, R2250000: `player` gains a fresh Resource of `def_id`, opening the Marketplace first, into
/// their hand as any card is (hidden from the other player as a gain is, R97); a full hand burns it (R4).
pub fn gain_resource(sink: &mut EngineSink<'_>, player: PlayerId, def_id: &str, radiant: bool) {
    crate::marketplace::open_marketplace(sink);
    let mut card = new_instance(&mut *sink.state, def_id, player, Zone::Hand { player });
    card.radiant = radiant;
    let _ = crate::draw::add_to_hand(sink, &mut card);
}

/// R2250000, R2250001: whether a card is a Resource (its definition carries `resource`).
/// R3548002: a Warhero Token is one too, though its definition carries no `resource` block: it pays
/// the game-wide worth instead of a roll, so `resource_def_ids` — the rolls and the requote — never
/// lists it.
pub fn is_resource_card(state: &GameState, card: &CardInstance) -> bool {
    find_def(Some(state), &card.def_id).is_some_and(|def| def.resource.is_some())
        || crate::warhero::is_warhero_token(&card.def_id)
}

/// R4410000: whether a card that is no Resource pays Credits as one does: its face sets
/// `StaticFlags.pays_credits` (Stinkyscape #89 Spice). Read off its registered face, as a Resource is
/// read off its definition (`is_resource_card`), so a Vanilla one pays as a Vanilla Resource does.
pub fn pays_credits_like_a_resource(card: &CardInstance) -> bool {
    face_pays_credits(&card.def_id, card.radiant)
}

/// R4410000, R5524000: whether the face of `def_id` shown (`radiant`) sets `StaticFlags.pays_credits`,
/// read off its registered script: what `pays_credits_like_a_resource` asks of a card, asked of a
/// definition, so a face that prints the card (R5524000) needs no instance.
pub fn face_pays_credits(def_id: &str, radiant: bool) -> bool {
    crate::scripts::registered_entry(def_id).is_some_and(|entry| {
        let face = if radiant { &entry.radiant } else { &entry.base };
        face.flags().pays_credits == Some(true)
    })
}

/// R4410000, R5524000: the range a `paysCredits` face's Credits are drawn in, `HAND_SALE_PRICE` on the
/// base face and `HAND_SALE_RADIANT_PRICE` on the Radiant one: what its play or discard pays while the
/// Marketplace is closed, and what its face prints (R5524000).
pub const fn hand_sale_price(radiant: bool) -> ResourcePrice {
    if radiant {
        HAND_SALE_RADIANT_PRICE
    } else {
        HAND_SALE_PRICE
    }
}

/// R2250001: a Resource `player` played or discarded from their hand pays them its Credits
/// (`sell_price`), and so does a card that pays Credits as one does (R4410000). Any other card pays
/// nothing and draws nothing.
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
