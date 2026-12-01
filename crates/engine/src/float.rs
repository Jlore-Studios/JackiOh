//! Float (§6.2, R1563000): mana left when a turn ends (`turnEnded`'s `unspentMana`, §2.2). "Reveals when any
//! player Floats" is a trap trigger (#18); "Float reduces cost" and "Float reduces Tribute requirement by 1"
//! (R1841003) are here, as hand and deck triggers (R464) under their own ids (#29, M #49.1).
//! `float_cuts_in_hand` is the AI's read (R3695000).

use serde_json::{Value, json};

use crate::config::FLOAT_TRIBUTE_REDUCTION;
use crate::effects::set_cost_mod;
use crate::prelude::json_as;
use crate::script::{Effect, EffectContext, TriggerDef};
use crate::state::{CardInstance, GameState, find_instance_mut};
use crate::wire::{GameEvent, GameEventType, PlayerId};

/// R1841003: the `memory` key of what Floats took off its Tribute X.
pub const TRIBUTE_LOWERED_KEY: &str = "tributeLowered";

/// An event's Float: who ended the turn and the unspent mana; `None` otherwise or at 0.
pub fn float_of(event: &GameEvent) -> Option<(PlayerId, i32)> {
    match event {
        GameEvent::TurnEnded {
            player, unspent_mana, ..
        } if *unspent_mana > 0 => Some((*player, *unspent_mana)),
        _ => None,
    }
}

/// "Float reduces cost" (R1563000): the owner's Float takes itself off the card's `costMod`, kept in hand and
/// deck until a graveyard or exile resets it (R766); the price floors at 0. The opponent's does nothing.
pub fn float_reduces_cost(id: &str) -> TriggerDef {
    TriggerDef::new(id, &[GameEventType::TurnEnded], discount)
        .with_when(|ctx, event| float_of(event).is_some_and(|(player, _)| player == ctx.controller))
        .lowers_cost_on_float()
}

fn discount(ctx: &mut EffectContext<'_>, event: &GameEvent) -> Vec<Effect> {
    match float_of(event) {
        Some((player, float)) if player == ctx.controller => vec![set_cost_mod(json_as(json!({
            "target": { "of": "self" },
            "amount": -float,
        })))],
        _ => vec![],
    }
}

/// R3695000: the `costMod` change a Float of `float` makes to each of `player`'s hand cards with a "Float
/// reduces cost" trigger (R1563000; unfloored); none for 0 or less.
pub fn float_cuts_in_hand(state: &GameState, player: PlayerId, float: i32) -> Vec<(&CardInstance, i32)> {
    if float <= 0 {
        return Vec::new();
    }
    state.players[player]
        .hand
        .iter()
        .filter_map(|card| {
            let marks = crate::scripts::script_of(state, card)
                .hand_triggers
                .iter()
                .filter(|trigger| trigger.lowers_cost_on_float)
                .count();
            let marks = i32::try_from(marks).unwrap_or(0);
            (marks > 0).then_some((card, float * marks))
        })
        .collect()
}

/// R1841003: what Floats took off the Tribute X so far, which `play_choices::tribute_cost_of` subtracts,
/// floor 0.
pub fn tribute_lowered(card: &CardInstance) -> i32 {
    card.memory
        .get(TRIBUTE_LOWERED_KEY)
        .and_then(Value::as_i64)
        .map_or(0, |lowered| i32::try_from(lowered).unwrap_or(0).max(0))
}

/// "Float reduces Tribute requirement by 1" (R1841003): each owner Float lowers Tribute X by
/// `FLOAT_TRIBUTE_REDUCTION`, kept in `memory` in hand and deck until a graveyard, exile or field reset (R78,
/// R215).
pub fn float_lowers_tribute(id: &str) -> TriggerDef {
    TriggerDef::new(id, &[GameEventType::TurnEnded], lower_tribute)
        .with_when(|ctx, event| float_of(event).is_some_and(|(player, _)| player == ctx.controller))
}

fn lower_tribute(ctx: &mut EffectContext<'_>, event: &GameEvent) -> Vec<Effect> {
    match float_of(event) {
        Some((player, _)) if player == ctx.controller => vec![Effect::new("lowerTribute", |ctx| {
            let Some(id) = ctx.self_.as_ref().map(|card| card.id.clone()) else {
                return;
            };
            if let Some(card) = find_instance_mut(ctx.sink.state, &id) {
                let lowered = tribute_lowered(card) + FLOAT_TRIBUTE_REDUCTION;
                card.memory
                    .insert(TRIBUTE_LOWERED_KEY.to_string(), json!(lowered));
            }
        })],
        _ => vec![],
    }
}
