//! Vainglorious's Credits, more (E20, #7769; R7769000–R7769005; docs/vainglorious-set.md VG3): a Credits bonus
//! (R7769000), Credits per turn start (R7769001) and per Unit destroyed (R7769002), the Marketplace shaped
//! (R7769003) or joined by a set (R7769004), and `resourceGained` (R7769005).

use serde::{Deserialize, Serialize};

use crate::catalog::{CatalogQueryArgs, find_def, made_by_a_rule, query_whole};
use crate::config::PERCENT;
use crate::effects::{GainMarketCreditsArgs, PlayerSpec, gain_market_credits};
use crate::script::{EngineSink, TriggerDef};
use crate::state::{GameState, find_instance};
use crate::wire::{
    CardDef, CardType, GainedResource, GameEvent, GameEventType, PlayerId, SetName, Tag, opponent_of,
};

/// R7769003 (VG #120 Rivershop): how an aura reshapes the Marketplace's offers.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct MarketShape {
    /// Offers each roll fills with a random Item first (R380, R1420).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub items: i32,
    /// An Item offer's price, in percent, rounded down.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item_price_percent: Option<i32>,
    /// Sets that join the roll, each a lot weighing as much as the table.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sets: Vec<SetName>,
    /// Both players' offers, else its controller's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub both_players: Option<bool>,
}

fn is_zero(value: &i32) -> bool {
    *value == 0
}

impl MarketShape {
    /// Whether it changes nothing.
    pub fn is_empty(&self) -> bool {
        self.items <= 0 && self.item_price_percent.is_none() && self.sets.is_empty()
    }
}

/// R7769000: the declared key of `StaticFlags.credit_bonus_percent` (R386).
pub const CREDIT_BONUS_KEY: &str = "creditBonus";

/// R7769000: the percent `player`'s Credits gains are raised by.
pub fn credit_bonus_percent_of(state: &GameState, player: PlayerId) -> i32 {
    crate::items::declared_flags(
        state,
        player,
        crate::texts::Feature::credit_bonus_percent,
        |flags| flags.credit_bonus_percent,
        CREDIT_BONUS_KEY,
    )
    .into_iter()
    .sum::<i32>()
    .max(0)
}

/// R7769000: `amount` Credits raised by `player`'s bonus.
pub fn boosted_credits(state: &GameState, player: PlayerId, amount: i32) -> i32 {
    let bonus = credit_bonus_percent_of(state, player);
    if bonus == 0 {
        return amount;
    }
    amount.saturating_add(crate::items::percent_of(amount, bonus))
}

/// R7769003: `player`'s merged shape, its sets in field order (R68).
pub fn market_shape_for(state: &GameState, player: PlayerId) -> MarketShape {
    let mut merged = MarketShape::default();
    for side in [player, opponent_of(player)] {
        for card in crate::damage::acting_texts_with(state, side, crate::texts::Feature::market_shape) {
            let Some(shape) = crate::scripts::flags_of(state, card).market_shape.clone() else {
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

/// R7769004: the sets added to `player`'s Marketplace, in order.
pub fn market_sets_of(state: &GameState, player: PlayerId) -> Vec<SetName> {
    state.players[player].market_sets.clone().unwrap_or_default()
}

/// R7769004 (VG #172 Crystal Miner): add `set` to `player`'s Marketplace for good, once.
pub fn add_market_set(state: &mut GameState, player: PlayerId, set: SetName) {
    let sets = state.players[player].market_sets.get_or_insert_with(Vec::new);
    if !sets.contains(&set) {
        sets.push(set);
    }
}

/// R7769003: whether `def` is an Item (R380).
pub fn is_item(def: &CardDef) -> bool {
    def.tags.contains(&Tag::Item)
}

/// R7769003: every Item a guaranteed offer may be, in catalog order (R380, R1420, R1857001).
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

/// R7769003: an offer's price under `shape`.
pub fn shaped_price(def: &CardDef, price: i32, shape: &MarketShape) -> i32 {
    match shape.item_price_percent {
        Some(percent) if is_item(def) => price.saturating_mul(percent.max(0)) / PERCENT,
        _ => price,
    }
}

/// R7769005: whether any card of the game answers `resourceGained`, a fused card by every text it runs
/// (R9455000).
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
        let entry = crate::scripts::scripts_ref(state, &card.def_id);
        answers(&entry.base) || answers(&entry.radiant)
    })
}

/// R7769005: report `player`'s gain; unwatched, only as a marker (R2783000's way).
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
    /// Either player, for their own turn or kill.
    EachPlayer,
}

impl CreditsTo {
    fn reaches(self, controller: PlayerId, player: PlayerId) -> bool {
        self == CreditsTo::EachPlayer || controller == player
    }
}

/// R9131003: the declared percent more of its own Credits a card gives its controller ("You gain X% more
/// Credits from this card"), rounded down as R7769000's bonus is.
pub const OWN_CREDIT_BONUS_KEY: &str = "creditBonus";

fn own_bonus(ctx: &crate::script::EffectContext<'_>, player: PlayerId, amount: i32, bonus: i32) -> i32 {
    if bonus == 0 || player != ctx.controller {
        return amount;
    }
    let percent = declared(ctx, OWN_CREDIT_BONUS_KEY, bonus).max(0);
    amount.saturating_add(crate::items::percent_of(amount, percent))
}

/// `amount` Credits for `player`, from `controller`'s seat.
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

/// R7769001 (VG #120 Rivershop): `amount` Credits (declared `key`) at a reached player's turn start.
pub fn credits_at_turn_start(amount: i32, key: &'static str, to: CreditsTo) -> TriggerDef {
    credits_at_turn_start_with_bonus(amount, key, to, 0)
}

/// R9131003.
pub fn credits_at_turn_start_with_bonus(
    amount: i32,
    key: &'static str,
    to: CreditsTo,
    bonus: i32,
) -> TriggerDef {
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
            let amount = own_bonus(ctx, *player, declared(ctx, key, amount), bonus);
            vec![credits_for(ctx.controller, *player, amount)]
        },
    )
}

/// R7769002: who destroyed the card a `destroyed` reports: its killer's controller (R42), if any, as it died in
/// the same check (R8974001), else as it is now.
pub fn destroyer_of(state: &GameState, event: &GameEvent) -> Option<PlayerId> {
    match event {
        GameEvent::Destroyed {
            killer_controller: Some(player),
            ..
        } => Some(*player),
        _ => destroyer_as_it_is_now(state, event),
    }
}

/// `destroyer_of` before R8974001, for kept scripts (R767000).
pub fn destroyer_as_it_is_now(state: &GameState, event: &GameEvent) -> Option<PlayerId> {
    let GameEvent::Destroyed { killer_id, .. } = event else {
        return None;
    };
    find_instance(state, killer_id.as_deref()?).map(|killer| killer.controller)
}

/// R7769002: whether a `destroyed` reports a Unit, as it died (R4423000's `diedAs`).
pub fn destroyed_a_unit(state: &GameState, event: &GameEvent) -> bool {
    let GameEvent::Destroyed { def_id, died_as, .. } = event else {
        return false;
    };
    died_as.or_else(|| find_def(Some(state), def_id).map(|def| def.type_)) == Some(CardType::Unit)
}

/// R7769002 (VG #120 Rivershop's kept script, R767000): `amount` Credits (declared `key`) per Unit a reached
/// player destroys.
pub fn credits_per_kill(amount: i32, key: &'static str, to: CreditsTo) -> TriggerDef {
    TriggerDef::new(
        "credits-per-kill",
        &[GameEventType::Destroyed],
        move |ctx, event| {
            if !destroyed_a_unit(ctx.state, event) {
                return Vec::new();
            }
            let Some(player) = destroyer_as_it_is_now(ctx.state, event) else {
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

/// R8566012: `amount` Credits (declared `key`) per enemy Unit death.
pub fn credits_per_enemy_death(amount: i32, key: &'static str, to: CreditsTo) -> TriggerDef {
    credits_per_enemy_death_with_bonus(amount, key, to, 0)
}

/// R9131003.
pub fn credits_per_enemy_death_with_bonus(
    amount: i32,
    key: &'static str,
    to: CreditsTo,
    bonus: i32,
) -> TriggerDef {
    TriggerDef::new(
        "credits-per-enemy-death",
        &[GameEventType::Destroyed],
        move |ctx, event| {
            let GameEvent::Destroyed { controller, .. } = event else {
                return Vec::new();
            };
            if !destroyed_a_unit(ctx.state, event) {
                return Vec::new();
            }
            let player = opponent_of(*controller);
            if !to.reaches(ctx.controller, player) {
                return Vec::new();
            }
            let amount = own_bonus(ctx, player, declared(ctx, key, amount), bonus);
            vec![credits_for(ctx.controller, player, amount)]
        },
    )
}

/// R7769005 (VG #109 Super Evil GIGAcorp): whether `event` is `player` gaining a non-mana resource.
pub fn gained_other_resource(event: &GameEvent, player: PlayerId) -> bool {
    matches!(event, GameEvent::ResourceGained { player: gainer, amount, .. } if *gainer == player && *amount > 0)
}

/// R7769005: a watcher's `on` for a non-mana resource gained.
pub const RESOURCE_GAINED_ON: &[GameEventType] = &[GameEventType::ResourceGained];
