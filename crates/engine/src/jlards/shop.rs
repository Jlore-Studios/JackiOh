//! Buying (§19.3): one check for `legal_actions`, the reducer and the view, and the purchase.

use crate::config::{JLARDS_RADIANT_PRICE_MULTIPLIER, JLARDS_RADIANT_PRICE_STEP};
use crate::jlards::{BoughtCard, NextBuy, Pile, PileKind, report_buys, side_mut, side_of};
use crate::script::EngineSink;
use crate::state::{CardInstance, EngineError, GameState, new_instance};
use crate::wire::{GameEvent, PlayerId, Zone};
use crate::zones::OffFieldZone;

/// A Radiant copy's price: twice the pile's, and at least (3) more.
pub fn radiant_price_of(price: i32) -> i32 {
    (price * JLARDS_RADIANT_PRICE_MULTIPLIER).max(price + JLARDS_RADIANT_PRICE_STEP)
}

/// What a copy from `pile` costs `player` now, their discount (`NextBuy`) off a price in mana.
pub fn price_for(state: &GameState, player: PlayerId, pile: &Pile, radiant: bool) -> i32 {
    let listed = if radiant {
        radiant_price_of(pile.price)
    } else {
        pile.price
    };
    if pile.kind == PileKind::Prophet {
        return listed;
    }
    let discount = side_of(state, player).map_or(0, |side| side.next_buy.discount);
    (listed - discount).max(0)
}

pub fn pile_by_id<'a>(state: &'a GameState, pile: &str) -> Option<&'a Pile> {
    state.jlards.as_ref()?.piles.iter().find(|entry| entry.id == pile)
}

/// Whether `pile` is Locked on the turn being played.
pub fn is_locked(state: &GameState, pile: &Pile) -> bool {
    pile.locked_through.is_some_and(|through| state.turn <= through)
}

/// Why `player` cannot buy from the pile `pile` now: the turn, then the pile, then the price.
pub fn why_buy_refused(
    state: &GameState,
    player: PlayerId,
    pile: &str,
    radiant: bool,
) -> Result<(), EngineError> {
    let Some(side) = side_of(state, player) else {
        return Err(EngineError::new("this game has no shop"));
    };
    crate::trade::why_not_in_main_phase(state, player)?;
    let Some(pile) = pile_by_id(state, pile) else {
        return Err(EngineError::new(format!("the shop has no pile \"{pile}\"")));
    };
    if pile.left <= 0 {
        return Err(EngineError::new("this pile is empty"));
    }
    if is_locked(state, pile) {
        return Err(EngineError::new("this pile is Locked"));
    }
    let price = price_for(state, player, pile, radiant);
    if pile.kind == PileKind::Prophet {
        if side.prophet < price {
            return Err(EngineError::new(format!(
                "it costs {price} Prophet and you have {}",
                side.prophet
            )));
        }
        return Ok(());
    }
    if side.buys <= 0 {
        return Err(EngineError::new("you have no Buys left this turn"));
    }
    let mana = state.players[player].mana.current;
    if mana < price {
        return Err(EngineError::new(format!(
            "it costs ({price}) and you have {mana} mana"
        )));
    }
    Ok(())
}

/// The purchase, after `why_buy_refused`: the price and the Buy are paid, a copy is made, and it goes to the
/// buyer's graveyard, or to their hand from a Prophet pile or by `NextBuy.to_hand`. Public, and nothing is
/// played, so nothing but `bought` is answered on the way to the graveyard.
pub fn apply_buy(
    sink: &mut EngineSink<'_>,
    player: PlayerId,
    pile: &str,
    radiant: bool,
) -> Result<(), EngineError> {
    why_buy_refused(sink.state, player, pile, radiant)?;
    let Some(pile) = pile_by_id(sink.state, pile).cloned() else {
        return Err(EngineError::new("the shop has no such pile"));
    };
    let price = price_for(sink.state, player, &pile, radiant);
    let prophet = pile.kind == PileKind::Prophet;
    let mut card = made_card(sink.state, &pile.def_id, player, radiant);
    // Bought into the deck, as a dealt card is in it: not a Created one (R943).
    card.created = None;
    let turn = sink.state.turn;
    let mut to_hand = prophet;
    if let Some(entry) = sink
        .state
        .jlards
        .as_mut()
        .and_then(|jlards| jlards.piles.iter_mut().find(|entry| entry.id == pile.id))
    {
        entry.left -= 1;
    }
    if let Some(side) = side_mut(sink.state, player) {
        side.bought.push(BoughtCard {
            def_id: pile.def_id.clone(),
            radiant,
            turn,
        });
        if !prophet {
            side.buys -= 1;
            to_hand = side.next_buy.to_hand;
            side.next_buy = NextBuy::default();
        }
    }
    sink.events.push(GameEvent::Bought {
        player,
        pile: pile.id.clone(),
        instance_id: card.id.clone(),
        def_id: card.def_id.clone(),
        radiant,
        price,
    });
    if prophet {
        crate::jlards::glory::change_prophet(sink, player, -price);
    } else {
        report_buys(sink, player);
        let side = &mut sink.state.players[player];
        crate::mana::spend_mana(side, price);
        let event = crate::mana::mana_event(player, side);
        sink.events.push(event);
    }
    if to_hand {
        crate::draw::add_to_hand(sink, &mut card);
    } else {
        crate::zones::move_to_zone(sink.state, &mut card, OffFieldZone::Graveyard, Default::default());
    }
    Ok(())
}

/// A new card of the shop's or an effect's making, in no pile yet.
pub(crate) fn made_card(
    state: &mut GameState,
    def_id: &str,
    player: PlayerId,
    radiant: bool,
) -> CardInstance {
    let mut card = new_instance(state, def_id, player, Zone::Gone { player });
    card.radiant = radiant;
    card
}
