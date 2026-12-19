//! VG #155 to #159 Traces (VG2, E13): end-of-turn random transforms in hand (R7767001), cost kept
//! (R7767002); unplayable (R7767000). As R671, by rarity.

use crate::effects::transform::{TraceTransformArgs, trace_transform};
use crate::script::{Effect, EffectContext, TriggerDef};
use crate::state::{CardInstance, GameState, find_instance_mut};
use crate::wire::{Enchantment, GameEvent, GameEventType, Rarity, ZoneName};

pub const TRACE_TRIGGER_ID: &str = "trace";

/// R7767001: a Trace's hand trigger.
pub fn trace_trigger() -> TriggerDef {
    TriggerDef::new(TRACE_TRIGGER_ID, &[GameEventType::TurnEnded], run_trace)
}

fn run_trace(ctx: &mut EffectContext<'_>, event: &GameEvent) -> Vec<Effect> {
    let Some(self_) = ctx.live_self().cloned() else {
        return vec![];
    };
    if self_.zone.z() != ZoneName::Hand {
        return vec![];
    }
    match event {
        GameEvent::TurnEnded { player, .. } if *player == ctx.controller => {}
        _ => return vec![],
    }
    let rarity = trace_rarity_of(ctx.state, &self_);
    vec![trace_transform(TraceTransformArgs {
        instance_id: self_.id.clone(),
        rarity,
    })]
}

/// R7767001: a card's Trace rarity.
pub fn trace_rarity_of(state: &GameState, card: &CardInstance) -> Rarity {
    trace_of(card)
        .map(|(rarity, _)| rarity)
        .unwrap_or_else(|| crate::catalog::def_of(Some(state), &card.def_id).rarity)
}

/// R7767001: a card's `trace` enchantment.
pub fn trace_of(card: &CardInstance) -> Option<(Rarity, Option<i32>)> {
    card.enchantments.iter().flatten().find_map(|entry| match entry {
        Enchantment::Trace { rarity, cost } => Some((*rarity, *cost)),
        _ => None,
    })
}

/// R7767002: a Trace's kept cost (VG #218).
pub fn trace_kept_cost(card: &CardInstance) -> Option<i32> {
    match trace_of(card) {
        Some((_, cost)) => cost,
        None => card.cost_override,
    }
}

/// R7767001: ends a played card's Trace (§10.5 step 2).
pub fn end_trace_on_play(state: &mut GameState, instance_id: &str) {
    let Some(card) = find_instance_mut(state, instance_id) else {
        return;
    };
    let Some(held) = card.enchantments.as_mut() else {
        return;
    };
    held.retain(|entry| !matches!(entry, Enchantment::Trace { .. }));
    if held.is_empty() {
        card.enchantments = None;
    }
}

/// R7767001: whether a card is traced.
pub fn grants_trace(card: &CardInstance) -> bool {
    trace_of(card).is_some()
}

/// R7767000: whether a card is unplayable.
pub fn never_played(state: &GameState, card: &CardInstance) -> bool {
    crate::scripts::script_of(state, card).flags().unplayable == Some(true)
}

/// R7767000: `never_played` by id.
pub fn never_played_def(def_id: &str) -> bool {
    crate::scripts::registered_entry(def_id)
        .is_some_and(|scripts| scripts.base.flags().unplayable == Some(true))
}
