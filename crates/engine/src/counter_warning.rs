//! The warnings on a hand card, that playing it now gets it countered (R667, Classic #87) or Allured
//! (R10176000, Stinkyscape #37); `view_for` sets `counteredOnPlay` and `alluredOnPlay`, the client only draws
//! them (CLAUDE.md rule 7).
//!
//! They ask the field's `wouldCounter` and `wouldAllure` hooks, the predicates the triggers ask, so warning and
//! trigger are one rule. Only readable cards count (R33, R97), and only when every price it could be played at
//! now (R65) is countered, or Allured.

use indexmap::IndexSet;

use crate::play_choices::offered_play_costs;
use crate::preview::backrow_is_public;
use crate::script::{Script, WouldAllureArgs, WouldCounterArgs};
use crate::state::{CardInstance, GameState};
use crate::triggers::{TriggerHolder, TriggerZone, field_holders_where, triggers_on_event};
use crate::wire::{GameEventType, PlayerId};

/// The field cards `player` may read whose script has the hook and whose trigger would answer `event`; only
/// the hook's holders are built, as a view asks per hand card.
fn readable_holders(
    state: &GameState,
    player: PlayerId,
    event: GameEventType,
    has_hook: fn(&Script) -> bool,
) -> Vec<TriggerHolder> {
    field_holders_where(state, |card| has_hook(&crate::scripts::script_of(state, card)))
        .into_iter()
        .filter(|holder| {
            has_hook(&holder.script)
                && !holder.is_trap
                && (holder.zone == TriggerZone::Field
                    || (holder.zone == TriggerZone::Backrow
                        && backrow_is_public(state, &holder.card, player)))
                && !triggers_on_event(holder, event).is_empty()
        })
        .collect()
}

/// The readable field cards whose counter would answer a play's announce.
fn readable_counters(state: &GameState, player: PlayerId) -> Vec<TriggerHolder> {
    readable_holders(state, player, GameEventType::CardAnnounced, |script| {
        script.would_counter.is_some()
    })
}

/// R667: one of `counters` would counter `player`'s play paying `cost_paid`.
fn price_countered(state: &GameState, counters: &[TriggerHolder], player: PlayerId, cost_paid: i32) -> bool {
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
}

/// `player`'s hand cards with an offered price (R65, R455), each of which passes `warns`.
fn hand_cards_at_every_price(
    state: &GameState,
    player: PlayerId,
    warns: impl Fn(&CardInstance, i32) -> bool,
) -> IndexSet<String> {
    state.players[player]
        .hand
        .iter()
        .filter(|card| {
            let costs = offered_play_costs(state, player, card);
            !costs.is_empty() && costs.iter().all(|&cost_paid| warns(card, cost_paid))
        })
        .map(|card| card.id.clone())
        .collect()
}

/// R667: `player`'s hand cards countered at every price now, by a field card `player` may read.
pub fn countered_hand_cards(state: &GameState, player: PlayerId) -> IndexSet<String> {
    let counters = readable_counters(state, player);
    if counters.is_empty() {
        return IndexSet::new();
    }
    hand_cards_at_every_price(state, player, |_card, cost_paid| {
        price_countered(state, &counters, player, cost_paid)
    })
}

/// R10176000: `player`'s hand cards Allured at every price now, by a field card `player` may read. A price a
/// readable counter takes never reaches the field (R667), and a card entering Dormant is passed by (R1839000).
pub fn allured_hand_cards(state: &GameState, player: PlayerId) -> IndexSet<String> {
    let allurers = readable_holders(state, player, GameEventType::CardPlayed, |script| {
        script.would_allure.is_some()
    });
    if allurers.is_empty() {
        return IndexSet::new();
    }
    let counters = readable_counters(state, player);
    hand_cards_at_every_price(state, player, |card, cost_paid| {
        crate::slumber::slumber_on_entry(state, card).is_none()
            && !price_countered(state, &counters, player, cost_paid)
            && allurers.iter().any(|holder| {
                holder.script.would_allure.as_ref().is_some_and(|would_allure| {
                    would_allure(WouldAllureArgs {
                        state,
                        self_: &holder.card,
                        controller: holder.controller,
                        player,
                        card,
                        cost_paid,
                    })
                })
            })
    })
}
