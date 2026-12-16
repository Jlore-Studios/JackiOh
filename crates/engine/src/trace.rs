//! VG #155 to #159 Traces (VG2, E13): a hand card's end-of-turn transform into a random card of a rarity,
//! carried by the `trace` enchantment to each card it becomes until that card is played (R7767001), with a
//! set cost kept through each (R7767002); the Trace itself can't be played (`StaticFlags.unplayable`,
//! R7767000). Book of Wildfire's swap (`book_swap.rs`, R671), generalized to a rarity pool.

use crate::effects::transform::{TraceTransformArgs, trace_transform};
use crate::script::{Effect, EffectContext, TriggerDef};
use crate::state::{CardInstance, GameState, find_instance_mut};
use crate::wire::{Enchantment, GameEvent, GameEventType, Rarity, ZoneName};

pub const TRACE_TRIGGER_ID: &str = "trace";

/// R7767001: the hand trigger a Trace prints (`hand_triggers: vec![trace_trigger()]`) and its `trace`
/// enchantment grants: at its controller's turn end, the card in hand becomes a random card of the rarity.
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

/// R7767001: the rarity a card's Trace draws from: its `trace` enchantment's, else (the printed Trace) its
/// own printed rarity.
pub fn trace_rarity_of(state: &GameState, card: &CardInstance) -> Rarity {
    trace_of(card)
        .map(|(rarity, _)| rarity)
        .unwrap_or_else(|| crate::catalog::def_of(Some(state), &card.def_id).rarity)
}

/// R7767001: a card's `trace` enchantment, as its rarity and kept cost, or `None`.
pub fn trace_of(card: &CardInstance) -> Option<(Rarity, Option<i32>)> {
    card.enchantments.iter().flatten().find_map(|entry| match entry {
        Enchantment::Trace { rarity, cost } => Some((*rarity, *cost)),
        _ => None,
    })
}

/// R7767002: the cost a Trace's transform keeps: its enchantment's, else (the printed Trace) the set cost it
/// was given (`costOverride`, "it always costs (0)", VG #218).
pub fn trace_kept_cost(card: &CardInstance) -> Option<i32> {
    match trace_of(card) {
        Some((_, cost)) => cost,
        None => card.cost_override,
    }
}

/// R7767001: a played card's Trace ends ("until played"); §10.5 step 2 calls it as the play is paid.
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

/// R7767001: whether a card's enchantments grant it the Trace's hand trigger.
pub fn grants_trace(card: &CardInstance) -> bool {
    trace_of(card).is_some()
}

/// R7767000: a card that can't be played as itself (`StaticFlags.unplayable`).
pub fn never_played(state: &GameState, card: &CardInstance) -> bool {
    crate::scripts::script_of(state, card).flags().unplayable == Some(true)
}

/// R7767000: `never_played` by catalog id, for a pool (the registered script's base face).
pub fn never_played_def(def_id: &str) -> bool {
    crate::scripts::registered_entry(def_id)
        .is_some_and(|scripts| scripts.base.flags().unplayable == Some(true))
}
