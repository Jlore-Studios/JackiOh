//! The mode's turn (§19.1, §19.2): a hand played out and five new cards as a turn ends, a library that comes
//! around, and mana that is only what the drawn cards gave.

use crate::catalog::def_of;
use crate::config::{JLARDS_BUYS_PER_TURN, JLARDS_HAND};
use crate::jlards::{NextBuy, is_jlards, report_buys, side_mut};
use crate::script::EngineSink;
use crate::state::{CardInstance, GameState, PlayerState};
use crate::wire::{GameEvent, PLAYER_IDS, Phase, PlayerId};
use crate::zones::{LibraryPosition, MoveToZoneOptions, OffFieldZone, move_to_zone};

/// Setup: both decks shuffled, five cards each, Player 1 first, no mulligan. Nothing in a starting deck asks a
/// question, so nothing here pauses.
pub(crate) fn deal_opening(sink: &mut EngineSink<'_>) {
    for player in PLAYER_IDS {
        let shuffled = sink.rng.shuffle(&sink.state.players[player].library);
        sink.state.players[player].library = shuffled;
    }
    for player in PLAYER_IDS {
        crate::draw::draw(sink, player, JLARDS_HAND);
    }
}

/// Whether `player` is drawing the hand of their next turn, which no draw limit holds down.
pub(crate) fn deals_hand(state: &GameState, player: PlayerId) -> bool {
    is_jlards(state) && state.active == player && state.phase == Phase::End
}

/// After a turn's cleanup: mana, Buys and what the next purchase was given are lost, the hand goes to the
/// graveyard, and the next turn's hand is drawn, casting what casts on draw.
pub(crate) fn play_out_hand(sink: &mut EngineSink<'_>, player: PlayerId) {
    let side = &mut sink.state.players[player];
    side.resource_mana = Some(0);
    side.mana.current = 0;
    side.mana.max = crate::mana::max_mana_for(side);
    let event = crate::mana::mana_event(player, side);
    sink.events.push(event);
    if let Some(side) = side_mut(sink.state, player) {
        side.buys = JLARDS_BUYS_PER_TURN;
        side.next_buy = NextBuy::default();
    }
    report_buys(sink, player);
    crate::jlards::reward::end_free_costs(sink.state, player);
    sweep_hand(sink, player);
    crate::draw::draw(sink, player, JLARDS_HAND);
}

/// The hand to the graveyard: no discard, so nothing answers it. A token Unit ceases, as it does on its way to
/// any graveyard (R11).
fn sweep_hand(sink: &mut EngineSink<'_>, player: PlayerId) {
    let hand: Vec<CardInstance> = sink.state.players[player].hand.clone();
    if hand.is_empty() {
        return;
    }
    for card in &hand {
        let mut card = card.clone();
        move_to_zone(
            sink.state,
            &mut card,
            OffFieldZone::Graveyard,
            MoveToZoneOptions::default(),
        );
    }
    sink.events.push(GameEvent::HandCleared {
        player,
        instance_ids: hand.into_iter().map(|card| card.id).collect(),
    });
}

/// A draw found the library empty: the graveyard is shuffled into it, but for the cards whose catalog entry is a
/// token, up to the library's room. False when that brought nothing back.
pub(crate) fn recycle_library(sink: &mut EngineSink<'_>, player: PlayerId) -> bool {
    let returning: Vec<CardInstance> = sink.state.players[player]
        .graveyard
        .iter()
        .filter(|card| !def_of(Some(&*sink.state), &card.def_id).token)
        .cloned()
        .collect();
    let mut count = 0;
    for card in sink.rng.shuffle(&returning) {
        if crate::query::room_in(sink.state, player, OffFieldZone::Library) == 0 {
            break;
        }
        let mut card = card;
        move_to_zone(
            sink.state,
            &mut card,
            OffFieldZone::Library,
            MoveToZoneOptions {
                position: Some(LibraryPosition::Bottom),
                ..MoveToZoneOptions::default()
            },
        );
        // R311: its owner saw every one of them in the graveyard.
        if let Some(live) = crate::state::find_instance_mut(sink.state, &card.id) {
            crate::own_library::show_to_owner(live);
        }
        count += 1;
    }
    if count == 0 {
        return false;
    }
    sink.events.push(GameEvent::LibraryRecycled { player, count });
    true
}

/// A turn's start in the mode refreshes nothing: what the hand gave stays, `natural` mana being only what lasting
/// changes to max mana add, and a next-turn rider and "+N mana per turn" (`bonus`) come on top.
pub(crate) fn start_mana(side: &mut PlayerState, natural: bool, bonus: i32) {
    side.mana.max = crate::mana::max_mana_for(side);
    let lasting = if natural {
        side.mana.max - side.resource_mana.unwrap_or(0)
    } else {
        0
    };
    let rider = side.mana.next_turn_mod.saturating_add(bonus);
    side.mana.current = if crate::mana::refresh_is_lost(side) {
        0
    } else {
        crate::mana::held_mana(side.mana.current.saturating_add(lasting).saturating_add(rider))
    };
    side.mana.next_turn_mod = 0;
    crate::credit::take_instalment(side);
}

/// Mana a Currency card gave: this turn's max rises with it, so a Refresh gives it back once spent.
pub(crate) fn gain_currency(side: &mut PlayerState, amount: i32) {
    if let Some(gained) = side.resource_mana.as_mut() {
        *gained = gained.saturating_add(amount.max(0));
        side.mana.max = crate::mana::max_mana_for(side);
    }
    crate::mana::gain_mana(side, amount);
}
