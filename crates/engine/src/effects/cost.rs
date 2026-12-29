//! Cost changes on one card instance, R65's two inputs before discounts (§6.3 Cost). Both survive hand,
//! library and leaving the field (R78), not a graveyard or exile (R766). R1848006: Inflation (`inflate`).

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::chance::{ChanceRoll, tell_own_chance};
use crate::config::{INFLATION_CHANCE, INFLATION_CHANCE_STEP, INFLATION_COST, INFLATION_ROLL_SIDES};
use crate::damage::DamageTarget;
use crate::effects::targets::{PlayerSpec, TargetSpec, player_of, resolve_target};
use crate::mana::effective_cost;
use crate::script::{Effect, EffectContext};
use crate::state::{CardInstance, find_instance, find_instance_mut};
use crate::wire::{GameEvent, PLAYER_IDS, ZoneName};

/// A card instance in any zone, never a hero.
fn card_of(ctx: &EffectContext<'_>, spec: &TargetSpec) -> Option<CardInstance> {
    match resolve_target(ctx, spec) {
        Some(DamageTarget::Unit { instance }) => Some(instance),
        _ => None,
    }
}

/// R4: a price given as a card returns to hand (#31, …) is its hand price; with a full hand (§2.4) R78 would
/// carry it on, hence `inHandOnly`.
fn priced(card: &CardInstance, in_hand_only: Option<bool>) -> bool {
    in_hand_only != Some(true) || card.zone.z() == ZoneName::Hand
}

/// R65: reports `effectiveCost`. R177: a library change is `hiddenFrom` both (§3), or #95's ordered events
/// would give away card places.
fn emit_cost(ctx: &mut EffectContext<'_>, card: &CardInstance) {
    let cost = effective_cost(ctx.sink.state, card, Default::default());
    let hidden_from = if card.zone.z() == ZoneName::Library {
        Some(PLAYER_IDS.to_vec())
    } else {
        None
    };
    ctx.sink.events.push(GameEvent::CostChanged {
        instance_id: card.id.clone(),
        cost,
        hidden_from,
    });
}

/// R4, R4589008: add `amount` to `id`'s `costMod` while in a hand, reporting its price.
pub(crate) fn price_in_hand(ctx: &mut EffectContext<'_>, id: &str, amount: i32) {
    if amount == 0 {
        return;
    }
    let Some(live) = find_instance_mut(ctx.sink.state, id) else {
        return;
    };
    if live.zone.z() != ZoneName::Hand {
        return;
    }
    live.cost_mod += amount;
    let card = live.clone();
    emit_cost(ctx, &card);
}

/// R4, R9994007: set `id`'s `costOverride` while in a hand, reporting its price.
pub(crate) fn override_in_hand(ctx: &mut EffectContext<'_>, id: &str, cost: i32) {
    let Some(live) = find_instance_mut(ctx.sink.state, id).filter(|live| live.zone.z() == ZoneName::Hand)
    else {
        return;
    };
    live.cost_override = Some(cost.max(0));
    let card = live.clone();
    emit_cost(ctx, &card);
}

/// The card as it stands after a write, or the copy if in no pile.
fn as_it_stands(ctx: &EffectContext<'_>, card: CardInstance) -> CardInstance {
    find_instance(ctx.sink.state, &card.id).cloned().unwrap_or(card)
}

/// `setCostMod`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SetCostModArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<TargetSpec>,
    pub amount: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub in_hand_only: Option<bool>,
    /// R429, R766: the price the card's own end-of-turn return gives (#31), noted as
    /// `resolve::RETURN_PRICE_KEY` so its next return gives back just this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub return_price: Option<bool>,
}

/// Add to this instance's `costMod`, for good (R78).
pub fn set_cost_mod(args: SetCostModArgs) -> Effect {
    Effect::new("setCostMod", move |ctx| {
        let spec = args.target.clone().unwrap_or(TargetSpec::SelfCard);
        let Some(mut card) = card_of(ctx, &spec) else {
            return;
        };
        if !priced(&card, args.in_hand_only) {
            return;
        }
        let amount = args.amount;
        if amount == 0 {
            return;
        }
        match find_instance_mut(ctx.sink.state, &card.id) {
            Some(live) => {
                live.cost_mod += amount;
                if args.return_price == Some(true) {
                    crate::resolve::add_return_price(live, amount);
                }
            }
            None => card.cost_mod += amount,
        }
        let card = as_it_stands(ctx, card);
        emit_cost(ctx, &card);
    })
}

/// `setCostOverride`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SetCostOverrideArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<TargetSpec>,
    pub cost: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub in_hand_only: Option<bool>,
}

/// `setCostOverrideRandom`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SetCostOverrideRandomArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<TargetSpec>,
    pub low: i32,
    pub high: i32,
}

/// R4586000: set this instance's `costOverride` to a match-rng draw in `low..=high` (clamped, floor 0) as the
/// effect applies.
pub fn set_cost_override_random(args: SetCostOverrideRandomArgs) -> Effect {
    Effect::new("setCostOverrideRandom", move |ctx| {
        let spec = args.target.clone().unwrap_or(TargetSpec::SelfCard);
        let Some(mut card) = card_of(ctx, &spec) else {
            return;
        };
        if !priced(&card, None) {
            return;
        }
        let low = args.low.max(0);
        let high = args.high.max(low);
        let cost = low + ctx.sink.rng.int(high - low + 1);
        tell_own_chance(
            ctx,
            ChanceRoll::range(cost, 0, low, high, |cost| format!("Costs ({cost})")),
        );
        match find_instance_mut(ctx.sink.state, &card.id) {
            Some(live) => live.cost_override = Some(cost),
            None => card.cost_override = Some(cost),
        }
        let card = as_it_stands(ctx, card);
        emit_cost(ctx, &card);
    })
}

/// Set this instance's `costOverride` (#54, R77), where R65 starts before `costMod` and discounts.
pub fn set_cost_override(args: SetCostOverrideArgs) -> Effect {
    Effect::new("setCostOverride", move |ctx| {
        let spec = args.target.clone().unwrap_or(TargetSpec::SelfCard);
        let Some(mut card) = card_of(ctx, &spec) else {
            return;
        };
        if !priced(&card, args.in_hand_only) {
            return;
        }
        let cost = args.cost.max(0);
        match find_instance_mut(ctx.sink.state, &card.id) {
            Some(live) => live.cost_override = Some(cost),
            None => card.cost_override = Some(cost),
        }
        let card = as_it_stands(ctx, card);
        emit_cost(ctx, &card);
    })
}

/// R1848006: the `memory` key of a card's own Inflation chance, in percent.
pub const INFLATION_CHANCE_KEY: &str = "inflationChance";

/// R1848006: the chance a card carries, else `printed`.
pub fn inflation_chance_of(card: Option<&CardInstance>, printed: i32) -> i32 {
    card.and_then(|card| card.memory.get(INFLATION_CHANCE_KEY))
        .and_then(Value::as_i64)
        .map_or(printed, |carried| carried as i32)
        .clamp(0, INFLATION_ROLL_SIDES)
}

/// R1848006, R3142000: a Stimmycheck copy's chance, capped at a sure hit.
pub fn next_inflation_chance(chance: i32) -> i32 {
    next_inflation_chance_by(chance, INFLATION_CHANCE_STEP)
}

/// R3142000, R767000: at `step`, for the Stimmycheck kept through v0.5.11r.
pub fn next_inflation_chance_by(chance: i32, step: i32) -> i32 {
    chance.saturating_add(step).clamp(0, INFLATION_ROLL_SIDES)
}

/// `inflate`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct InflateArgs {
    /// Printed chance in percent (default `INFLATION_CHANCE`), unless the card carries its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chance: Option<i32>,
    /// Whose hand and deck; default "self".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
}

/// R1848006: one match-rng roll per card, hand then deck; a hit adds `INFLATION_COST` to `costMod` (R766);
/// X-cost cards skip (R65). Luck (§6.1) keeps a miss on own cards, a hit on the opponent's. Hidden, so
/// unannounced (R440).
pub fn inflate(args: InflateArgs) -> Effect {
    Effect::new("inflate", move |ctx| {
        let chance = inflation_chance_of(ctx.self_.as_ref(), args.chance.unwrap_or(INFLATION_CHANCE));
        if chance <= 0 {
            return;
        }
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let own = player == ctx.controller;
        let lucky = ctx
            .self_
            .as_ref()
            .map_or(0, |card| crate::query::lucky_on(ctx.sink.state, card))
            + crate::query::luck_of(ctx.sink.state, ctx.controller);
        let side = &ctx.sink.state.players[player];
        let rolled: Vec<String> = side
            .hand
            .iter()
            .chain(side.library.iter())
            .filter(|card| !crate::mana::is_x_cost(ctx.sink.state, card))
            .map(|card| card.id.clone())
            .collect();
        for id in rolled {
            let hit = chance >= INFLATION_ROLL_SIDES
                || ctx.sink.rng.lucky(
                    lucky,
                    |rng| rng.int(INFLATION_ROLL_SIDES) < chance,
                    |kept, next| if own { kept && next } else { kept || next },
                );
            let odds = f64::from(chance) / f64::from(INFLATION_ROLL_SIDES);
            let told = if own {
                ChanceRoll::of(!hit, 1.0 - odds, lucky, "Same cost", "Costs (1) more")
            } else {
                ChanceRoll::of(hit, odds, lucky, "Costs (1) more", "Same cost")
            };
            tell_own_chance(ctx, told);
            if hit && let Some(card) = find_instance_mut(ctx.sink.state, &id) {
                card.cost_mod += INFLATION_COST;
            }
        }
    })
}
