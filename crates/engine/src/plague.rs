//! Plague Counters (§6.3 Plague Counter; docs/classic-sets.md B5 E19; R471): `instance.counters.plague`
//! (§10.1; R78 clears it off the field). Every write and read lives here, so no caller can disagree:
//! - `place_plague_on`: tokens times the multiplier (Classic #27 Pestilent Slime), one `counterChanged` with
//!   `placed`, answered once (R471); every gain, Core #91 Fed Fauci's included;
//! - `remove_plague`, no `placed` (Classic #78 Mutate Spell, Classic #74 Corpse Plantation);
//! - the reads, re-exported by `query.rs`.
//!
//! Only a permanent on the field carries tokens (R471, R446, R1824000), never a card dormant under a Stack
//! (R13).

use crate::config::PLAGUE_MULTIPLIER_NONE;
use crate::script::{EngineSink, HookArgs};
use crate::scripts::script_of;
use crate::state::{CardInstance, GameState, find_instance_mut};
use crate::wire::{CounterKind, GameEvent, PlayerId, ZoneName, opponent_of};
use crate::zones::{StandingAt, acting_on, is_buried, lies_on_unit_zone, lying_on_unit_zones_of};

/// Tokens on the card (§6.3).
pub fn plague_on(card: &CardInstance) -> i32 {
    card.counters.plague.unwrap_or(0).max(0)
}

/// Every permanent on the field in R68's order: the given side (default the active player's), then the other,
/// each as units lane 1 up with the Units carriers hold (R446, R1824000), backrow lane 1 up, then cards lying
/// on unit zones (R4665000); a unit pile's top only (R13).
pub fn permanents_on_field(state: &GameState, first: impl Into<Option<PlayerId>>) -> Vec<&CardInstance> {
    let first = first.into().unwrap_or(state.active);
    let mut out: Vec<&CardInstance> = Vec::new();
    for player in [first, opponent_of(first)] {
        // R4665000: after the backrow.
        out.extend(
            acting_on(state, player, StandingAt::ItsLane)
                .into_iter()
                .filter(|card| !lies_on_unit_zone(state, card)),
        );
        out.extend(lying_on_unit_zones_of(state, player));
    }
    out
}

/// R4322000: `permanents_on_field` less Dormant cards, which no effect reaches (§6.1 Dormant, R1839000), so
/// random picks skip them.
pub fn reachable_permanents_on_field(
    state: &GameState,
    first: impl Into<Option<PlayerId>>,
) -> Vec<&CardInstance> {
    permanents_on_field(state, first)
        .into_iter()
        .filter(|card| !crate::slumber::is_slumbering(card))
        .collect()
}

/// Classic #59 Plague Doctor: every token on the field, face-down cards included; one side's with `player`.
pub fn plague_on_field(state: &GameState, player: impl Into<Option<PlayerId>>) -> i32 {
    let player: Option<PlayerId> = player.into();
    permanents_on_field(state, None)
        .into_iter()
        .filter(|card| player.is_none_or(|player| card.controller == player))
        .map(plague_on)
        .sum()
}

/// On the field and not dormant (R13).
pub fn carries_plague(state: &GameState, card: &CardInstance) -> bool {
    card.zone.z() == ZoneName::Field && !is_buried(state, card)
}

/// R471: one placement's multiplier, its face's `plague_multiplier` (Classic #27); else 1, Vanilla (§6.3) and
/// face-down (R1487000) included. Never below 1.
pub fn plague_multiplier_of(state: &GameState, card: &CardInstance) -> i32 {
    if crate::preview::lasting_text_dormant(state, card) {
        return PLAGUE_MULTIPLIER_NONE;
    }
    let script = script_of(state, card);
    let Some(hook) = script.plague_multiplier.as_ref() else {
        return PLAGUE_MULTIPLIER_NONE;
    };
    let value = hook(HookArgs {
        state,
        self_: card,
        radiant: card.radiant,
    });
    PLAGUE_MULTIPLIER_NONE.max(value)
}

/// R471: place `amount` times the multiplier; returns how many went on (0, reporting nothing, off the field
/// or for `amount` <= 0).
pub fn place_plague_on(sink: &mut EngineSink<'_>, card: &CardInstance, amount: i32) -> i32 {
    let base = amount;
    if base <= 0 || !carries_plague(sink.state, card) {
        return 0;
    }
    // R3542000: the first counter may give a card its stat line (R2280001).
    let was = crate::animated::ready_to_animate(sink.state, &card.id);
    let placed = base * plague_multiplier_of(sink.state, card);
    let live_plague =
        crate::state::find_instance(sink.state, &card.id).map_or_else(|| plague_on(card), plague_on);
    let value = live_plague + placed;
    if let Some(live) = find_instance_mut(sink.state, &card.id) {
        live.counters.plague = Some(value);
    }
    crate::animated::owe_animation(sink.state, &card.id, was);
    sink.events.push(GameEvent::CounterChanged {
        instance_id: card.id.clone(),
        counter: CounterKind::Plague,
        value,
        placed: Some(placed),
    });
    placed
}

/// Takes up to `amount` off; returns how many came off, reporting nothing for 0.
pub fn remove_plague(sink: &mut EngineSink<'_>, card: &CardInstance, amount: i32) -> i32 {
    let had = crate::state::find_instance(sink.state, &card.id).map_or_else(|| plague_on(card), plague_on);
    let removed = had.min(amount.max(0));
    if removed == 0 {
        return 0;
    }
    let value = had - removed;
    if let Some(live) = find_instance_mut(sink.state, &card.id) {
        live.counters.plague = if value == 0 { None } else { Some(value) };
    }
    sink.events.push(GameEvent::CounterChanged {
        instance_id: card.id.clone(),
        counter: CounterKind::Plague,
        value,
        placed: None,
    });
    removed
}
