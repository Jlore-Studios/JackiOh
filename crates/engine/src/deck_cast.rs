//! Casts from the deck (Stinkyscape+ E8, R3558007): a card whose `castFromDeckWhen` holds at a settled state
//! check is cast from the library. The owner chooses (R453); a cast, not a play (R3920001). No rng; the
//! per-action cap stops endless recasts. R10343007: a card flagged `deckCastFromHand` is cast from its owner's hand
//! by the same check.

use crate::config::DECK_CAST_ACTION_CAP;
use crate::script::{EngineSink, HookArgs};
use crate::state::QueuedTrigger;
use crate::state::{CardInstance, active_first, find_instance, find_instance_mut};
use crate::texts::Feature;
use crate::triggers::{DECK_CAST, queue_deck_cast};
use crate::wire::ZoneName;

/// R3558007: whether `card` may be deck-cast now (R452's random-cast chain included). R6630000: and room.
fn deck_cast_ready(state: &crate::state::GameState, card: &CardInstance) -> bool {
    if !crate::scripts::declares(state, card, Feature::cast_from_deck_when) {
        return false;
    }
    let script = crate::scripts::script_of(state, card);
    let Some(when) = script.cast_from_deck_when.as_ref() else {
        return false;
    };
    when(HookArgs {
        state,
        self_: card,
        radiant: card.radiant,
    }) && crate::random_cast::may_cast_now(state, card.owner)
        && crate::draw::room_to_cast(state, card.owner, card)
}

/// R10343007: whether `card`'s deck cast works in its owner's hand.
fn casts_from_hand(state: &crate::state::GameState, card: &CardInstance) -> bool {
    crate::scripts::script_of(state, card).flags().deck_cast_from_hand == Some(true)
}

/// R3558007: queue ready deck casts, active side first, at most `DECK_CAST_ACTION_CAP` an action.
pub fn queue_deck_casts(sink: &mut EngineSink<'_>) {
    if !sink.state.may_have(Feature::cast_from_deck_when) {
        return;
    }
    let mut ready: Vec<CardInstance> = Vec::new();
    for player in active_first(sink.state) {
        let ready_now = |card: &CardInstance| deck_cast_ready(sink.state, card);
        let mut waiting = crate::triggers::library_in_creation_order(sink.state, player, ready_now);
        waiting.extend(
            sink.state.players[player]
                .hand
                .iter()
                .filter(|card| casts_from_hand(sink.state, card) && ready_now(card)),
        );
        for card in waiting {
            if sink
                .state
                .trigger_queue
                .iter()
                .any(|entry| entry.hook == DECK_CAST && entry.instance_id == card.id)
            {
                continue;
            }
            if !ready.iter().any(|queued| queued.id == card.id) {
                ready.push(card.clone());
            }
        }
    }
    for card in &ready {
        if sink.frontier.get().deck_casts >= DECK_CAST_ACTION_CAP {
            return;
        }
        queue_deck_cast(sink, card);
        sink.frontier.get_mut().deck_casts += 1;
    }
}

/// R3558007: run a queued deck cast if the card is still castable where it lies; the owner answers (R453).
pub fn run_deck_cast(sink: &mut EngineSink<'_>, entry: &QueuedTrigger) {
    let Some(card) = find_instance(sink.state, &entry.instance_id).cloned() else {
        return;
    };
    let castable_here = match card.zone.z() {
        ZoneName::Library => true,
        ZoneName::Hand => casts_from_hand(sink.state, &card),
        _ => false,
    };
    if !castable_here {
        return;
    }
    if !crate::random_cast::may_cast_now(sink.state, card.owner) {
        return;
    }
    if !deck_cast_ready(sink.state, &card) {
        return;
    }
    if let Some(live) = find_instance_mut(sink.state, &card.id) {
        live.controller = live.owner;
    }
    let Some(card) = find_instance(sink.state, &entry.instance_id).cloned() else {
        return;
    };
    crate::resolve::cast_card(
        sink,
        &card,
        crate::resolve::CastOptions {
            from_deck: Some(true),
            ..Default::default()
        },
    );
}
