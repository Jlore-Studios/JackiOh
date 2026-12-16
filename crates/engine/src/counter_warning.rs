//! R667: a hand card's warning that playing it now gets it countered (Classic #87); `view_for` sets
//! `counteredOnPlay`, the client only draws it (CLAUDE.md rule 7).
//!
//! It asks the field's `wouldCounter` hooks, the predicate the counter trigger asks, so the two are one rule.
//! Only readable counters count (R33, R97), and only when every price it could be played at now (R65) is
//! countered.

use indexmap::IndexSet;

use crate::play_choices::offered_play_costs;
use crate::preview::backrow_is_public;
use crate::script::WouldCounterArgs;
use crate::state::{CardInstance, GameState};
use crate::triggers::{TriggerHolder, TriggerZone, field_holders_where, triggers_on_event};
use crate::wire::{GameEventType, PlayerId};

/// The readable field cards whose counter would answer a play's announce; only `wouldCounter` holders are
/// built, as a view asks per hand card.
fn readable_counters(state: &GameState, player: PlayerId) -> Vec<TriggerHolder> {
    field_holders_where(state, |card| {
        crate::scripts::script_of(state, card).would_counter.is_some()
    })
    .into_iter()
    .filter(|holder| {
        holder.script.would_counter.is_some()
            && !holder.is_trap
            && (holder.zone == TriggerZone::Field
                || holder.zone == TriggerZone::Artifacts
                || (holder.zone == TriggerZone::Backrow && backrow_is_public(state, &holder.card, player)))
            && !triggers_on_event(holder, GameEventType::CardAnnounced).is_empty()
    })
    .collect()
}

/// R667: `player`'s hand cards countered at every price now, by a field card `player` may read.
pub fn countered_hand_cards(state: &GameState, player: PlayerId) -> IndexSet<String> {
    let counters = readable_counters(state, player);
    if counters.is_empty() {
        return IndexSet::new();
    }
    let countered = |card: &CardInstance| -> bool {
        let costs = offered_play_costs(state, player, card);
        !costs.is_empty()
            && costs.iter().all(|&cost_paid| {
                counters.iter().any(|holder| {
                    holder.script.would_counter.as_ref().is_some_and(|would_counter| {
                        would_counter(WouldCounterArgs {
                            state,
                            self_: &holder.card,
                            controller: holder.controller,
                            player,
                            cost_paid,
                        })
                    })
                })
            })
    };
    state.players[player]
        .hand
        .iter()
        .filter(|card| countered(card))
        .map(|card| card.id.clone())
        .collect()
}
