//! Vainglorious's Credits, more (E20, #7769; R7769000–R7769005; docs/vainglorious-set.md VG3): a percent bonus
//! on each Credits gain while a card says so (R7769000), Credits at each turn start (R7769001) and for each Unit
//! a player destroys (R7769002) while an aura stands, the Marketplace's offers shaped by an aura (Items
//! guaranteed and cheaper, a set's cards at equal odds with the table, R7769003) or joined by a set for good
//! (R7769004), and `resourceGained`, the event a watcher on "a resource other than mana" answers (R7769005).
//!
//! The Marketplace itself (`marketplace.rs`) reads the shape and the added sets as it rolls; with neither, a
//! roll draws exactly as it did.

use serde::{Deserialize, Serialize};

use crate::catalog::{CatalogQueryArgs, find_def, made_by_a_rule, query_whole};
use crate::config::PERCENT;
use crate::effects::{GainMarketCreditsArgs, PlayerSpec, gain_market_credits};
use crate::script::{EngineSink, TriggerDef};
use crate::state::{GameState, find_instance};
use crate::wire::{
    CardDef, CardType, GainedResource, GameEvent, GameEventType, PlayerId, SetName, Tag, opponent_of,
};

/// R7769003 (VG #120 Rivershop): how an aura reshapes the Marketplace's offers to the players it reaches.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct MarketShape {
    /// Offers each roll fills with a random Item first (non-token, of the sets that ship, R380, R1420).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub items: i32,
    /// An Item offer's price, in percent of what it would ask, rounded down ("25% cheaper" is 75).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item_price_percent: Option<i32>,
    /// Sets whose non-token cards join the roll, each a lot weighing as much as the rest of the table, so a
    /// single set's card and the table's come at equal odds.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sets: Vec<SetName>,
    /// Both players' offers, else its controller's alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub both_players: Option<bool>,
}

fn is_zero(value: &i32) -> bool {
    *value == 0
}

impl MarketShape {
    /// Whether it changes nothing: a roll under it draws as one under none.
    pub fn is_empty(&self) -> bool {
        self.items <= 0 && self.item_price_percent.is_none() && self.sets.is_empty()
    }
}

/// R7769000: the declared key of `StaticFlags.credit_bonus_percent` (R386).
pub const CREDIT_BONUS_KEY: &str = "creditBonus";

/// R7769000: the percent `player`'s Credits gains are raised by, every acting source on their side summed.
pub fn credit_bonus_percent_of(state: &GameState, player: PlayerId) -> i32 {
    crate::items::declared_flags(
        state,
        player,
        |flags| flags.credit_bonus_percent,
        CREDIT_BONUS_KEY,
    )
    .into_iter()
    .sum::<i32>()
    .max(0)
}

/// R7769000: a gain of `amount` Credits as `player` receives it: raised by their bonus, rounded down.
pub fn boosted_credits(state: &GameState, player: PlayerId, amount: i32) -> i32 {
    let bonus = credit_bonus_percent_of(state, player);
    if bonus == 0 {
        return amount;
    }
    amount.saturating_add(crate::items::percent_of(amount, bonus))
}

/// R7769003: the shape every acting card's `market_shape` gives `player`'s offers, theirs and (when it reaches
/// both players) the other's: the most Items any guarantees, the lowest Item price, and their sets in field
/// order (R68), each once.
pub fn market_shape_for(state: &GameState, player: PlayerId) -> MarketShape {
    let mut merged = MarketShape::default();
    for side in [player, opponent_of(player)] {
        for card in crate::damage::acting_texts_of(state, side) {
            let Some(shape) = crate::scripts::flags_of(state, &card).market_shape else {
                continue;
            };
            if side != player && shape.both_players != Some(true) {
                continue;
            }
            merged.items = merged.items.max(shape.items);
            merged.item_price_percent = match (merged.item_price_percent, shape.item_price_percent) {
                (Some(held), Some(new)) => Some(held.min(new)),
                (held, new) => held.or(new),
            };
            for set in shape.sets {
                if !merged.sets.contains(&set) {
                    merged.sets.push(set);
                }
            }
        }
    }
    merged
}

/// R7769004: the sets added to `player`'s Marketplace for good, in the order they were added.
pub fn market_sets_of(state: &GameState, player: PlayerId) -> Vec<SetName> {
    state.players[player].market_sets.clone().unwrap_or_default()
}

/// R7769004 (VG #172 Crystal Miner): add `set` to `player`'s Marketplace for the rest of the game; a set
/// added before stays added once. Opens nothing: it rolls in once the Marketplace is open.
pub fn add_market_set(state: &mut GameState, player: PlayerId, set: SetName) {
    let sets = state.players[player].market_sets.get_or_insert_with(Vec::new);
    if !sets.contains(&set) {
        sets.push(set);
    }
}

/// R7769003: whether a definition is an Item (tag "Item", R380).
pub fn is_item(def: &CardDef) -> bool {
    def.tags.contains(&Tag::Item)
}

/// R7769003: every Item a shape's guaranteed offer may be, in catalog order: non-token, of the sets that ship
/// (R380, R1420), never rule-made (R1857001).
pub fn item_offer_ids() -> Vec<String> {
    query_whole(&CatalogQueryArgs {
        tags: Some(vec![Tag::Item]),
        ..CatalogQueryArgs::default()
    })
    .into_iter()
    .filter(|def| !made_by_a_rule(def))
    .map(|def| def.id.clone())
    .collect()
}

/// R7769003: an offer's price under `shape`: an Item's at its percent, rounded down; else as it was.
pub fn shaped_price(def: &CardDef, price: i32, shape: &MarketShape) -> i32 {
    match shape.item_price_percent {
        Some(percent) if is_item(def) => price.saturating_mul(percent.max(0)) / PERCENT,
        _ => price,
    }
}

/// R7769005: whether a card of the game, on either face, answers `resourceGained`: a field, hand, deck or
/// graveyard trigger on it.
pub fn gains_watched(state: &GameState) -> bool {
    let answers = |script: &crate::script::Script| {
        [
            &script.triggers,
            &script.hand_triggers,
            &script.deck_triggers,
            &script.graveyard_triggers,
        ]
        .into_iter()
        .flatten()
        .any(|trigger| trigger.on.contains(&GameEventType::ResourceGained))
    };
    crate::state::every_instance(state).any(|card| {
        crate::scripts::registered_entry(&card.def_id)
            .is_some_and(|entry| answers(&entry.base) || answers(&entry.radiant))
    })
}

/// R7769005: report `player`'s gain of `amount` of `resource` (after any bonus); nothing at 0 or less. In a
/// game where no card answers it, the report is a marker: off the trigger loop's frontier and out of the
/// loop cap's count (R2783000's way), so the game plays and hashes as before.
pub fn report_gain(sink: &mut EngineSink<'_>, player: PlayerId, resource: GainedResource, amount: i32) {
    if amount <= 0 {
        return;
    }
    sink.events.push(GameEvent::ResourceGained {
        player,
        resource,
        amount,
    });
    if !gains_watched(sink.state) {
        let at = sink.events.len() - 1;
        crate::triggers::withhold_report(sink, at);
        crate::loop_cap::leave_uncounted(sink);
    }
}

/// R7769001, R7769002: who an aura's Credits reach.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreditsTo {
    /// Its controller alone.
    Controller,
    /// Either player, on their own turn or for their own kill.
    EachPlayer,
}

impl CreditsTo {
    fn reaches(self, controller: PlayerId, player: PlayerId) -> bool {
        self == CreditsTo::EachPlayer || controller == player
    }
}

/// The effect giving `player` `amount` Credits, said from `controller`'s seat.
fn credits_for(controller: PlayerId, player: PlayerId, amount: i32) -> crate::script::Effect {
    gain_market_credits(GainMarketCreditsArgs {
        amount,
        player: Some(if player == controller {
            PlayerSpec::SelfSide
        } else {
            PlayerSpec::Enemy
        }),
    })
}

/// The declared number `key` of the trigger's card (R386), else `amount`.
fn declared(ctx: &crate::script::EffectContext<'_>, key: &str, amount: i32) -> i32 {
    match ctx.live_self() {
        Some(me) => crate::params::declared_or(ctx.state, me, key, amount),
        None => amount,
    }
}

/// R7769001 (VG #120 Rivershop): "At the start of either player's turn, they gain N Credits": while this card
/// stands, each turn start of a player it reaches gives that player `amount` Credits (its declared `key`).
pub fn credits_at_turn_start(amount: i32, key: &'static str, to: CreditsTo) -> TriggerDef {
    TriggerDef::new(
        "credits-at-turn-start",
        &[GameEventType::TurnStarted],
        move |ctx, event| {
            let GameEvent::TurnStarted { player, .. } = event else {
                return Vec::new();
            };
            if !to.reaches(ctx.controller, *player) {
                return Vec::new();
            }
            let amount = declared(ctx, key, amount);
            vec![credits_for(ctx.controller, *player, amount)]
        },
    )
}

/// R7769002: the player who destroyed the card a `destroyed` reports: the controller of its killer (R42), the
/// card whose hit doomed it, a Spell's caster included, where that card is now; a death with no killer (a
/// destroy, R42) is no one's.
pub fn destroyer_of(state: &GameState, event: &GameEvent) -> Option<PlayerId> {
    let GameEvent::Destroyed { killer_id, .. } = event else {
        return None;
    };
    find_instance(state, killer_id.as_deref()?).map(|killer| killer.controller)
}

/// R7769002: whether a `destroyed` reports a Unit: as it died (R4423000's `diedAs`), else as printed.
pub fn destroyed_a_unit(state: &GameState, event: &GameEvent) -> bool {
    let GameEvent::Destroyed { def_id, died_as, .. } = event else {
        return false;
    };
    died_as.or_else(|| find_def(Some(state), def_id).map(|def| def.type_)) == Some(CardType::Unit)
}

/// R7769002 (VG #120 Rivershop): "When either player destroys a Unit, they gain N Credits": while this card
/// stands, each Unit a player it reaches destroys (`destroyer_of`) gives that player `amount` Credits (its
/// declared `key`).
pub fn credits_per_kill(amount: i32, key: &'static str, to: CreditsTo) -> TriggerDef {
    TriggerDef::new(
        "credits-per-kill",
        &[GameEventType::Destroyed],
        move |ctx, event| {
            if !destroyed_a_unit(ctx.state, event) {
                return Vec::new();
            }
            let Some(player) = destroyer_of(ctx.state, event) else {
                return Vec::new();
            };
            if !to.reaches(ctx.controller, player) {
                return Vec::new();
            }
            let amount = declared(ctx, key, amount);
            vec![credits_for(ctx.controller, player, amount)]
        },
    )
}

/// R7769005 (VG #109 Super Evil GIGAcorp): whether `event` is a gain by `player` of a resource other than mana.
pub fn gained_other_resource(event: &GameEvent, player: PlayerId) -> bool {
    matches!(event, GameEvent::ResourceGained { player: gainer, amount, .. } if *gainer == player && *amount > 0)
}

/// R7769005: a hand or field watcher's `on` for "whenever you gain a resource other than mana".
pub const RESOURCE_GAINED_ON: &[GameEventType] = &[GameEventType::ResourceGained];
