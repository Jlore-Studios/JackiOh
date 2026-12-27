//! Tradable and the Trade (§6.1, R1838000–R1838003), Hearthstone's Tradeable: in their main phase a player
//! may shuffle a Tradable card from hand into their deck and draw, at `TRADE_COST`, up to their Trades a
//! turn.
//!
//! `why_trade_refused` alone judges a Trade, for `legal_actions`, the reducer and the view's `tradeReason`,
//! so a greyed-out control and a refusal agree (§9.3).
//!
//! The Trade is hidden like a draw (R1838001): `traded` names only the player, and the card goes in through
//! `draw::shuffle_into_library` (slot hidden from both, card from the opponent, R97; shown to its owner,
//! R311) and out through §2.4's draw. It is no play, cast or discard (R1838002).

use serde_json::Value;

use crate::config::{LIBRARY_CAP, TRADE_COST, TRADES_PER_TURN};
use crate::script::{AuraEntry, AuraHook, EffectContext, EngineSink, HookArgs, StatMod};
use crate::state::{CardInstance, DrawCount, EngineError, GameState};
use crate::wire::{GameEvent, Keyword, KeywordKind, Phase, PlayerId, Zone};

/// R1838000, R1864002: whether this card may be Traded from a hand, read through the layers (§10.4): printed,
/// granted or lent by a hand aura.
pub fn is_tradable(state: &GameState, card: &CardInstance) -> bool {
    crate::layers::unit_has(state, card, KeywordKind::Tradable)
}

/// R1838000, R1864004: the Trades `player` may make a turn: their own figure or a field card's, the larger.
pub fn trades_per_turn_of(state: &GameState, player: PlayerId) -> i32 {
    let own = state.players[player].trades_per_turn.unwrap_or(TRADES_PER_TURN);
    trades_given(state, player).map_or(own, |given| own.max(given))
}

/// R1864004: the most Trades a turn a card acting on `player`'s field gives (carried Units too, R446;
/// face-down text sleeps, R1487000).
fn trades_given(state: &GameState, player: PlayerId) -> Option<i32> {
    let mut most: Option<i32> = None;
    for source in crate::zones::acting_with(
        state,
        player,
        crate::zones::StandingAt::ItsLane,
        crate::texts::Feature::trades_per_turn,
    ) {
        if source.controller != player
            || source.vanilla
            || crate::alt_play::is_dormant(source)
            || crate::preview::lasting_text_off(state, source)
        {
            continue;
        }
        let script = crate::scripts::script_of(state, source);
        let Some(hook) = script.trades_per_turn.as_ref() else {
            continue;
        };
        let given = hook(HookArgs {
            state,
            self_: source,
            radiant: source.radiant,
        });
        most = Some(most.map_or(given, |most| most.max(given)));
    }
    most
}

/// R1864002: "Aura: Cards in your hand have Tradable."
pub fn tradable_hand_aura() -> AuraHook {
    crate::script::aura_hook(|args| {
        let controller = args.self_.controller;
        vec![AuraEntry {
            applies: Box::new(
                move |card: &CardInstance| matches!(card.zone, Zone::Hand { player } if player == controller),
            ),
            mod_: StatMod {
                keywords: Some(vec![Keyword::Tradable]),
                ..StatMod::default()
            },
        }]
    })
}

/// R1864003: the data key of the traded card's id in a `traded` trigger.
pub const TRADED_ID_KEY: &str = "tradedId";

/// R1864003: the card the answered Trade put into a deck. `traded` names none (R1838001), but `apply_trade`
/// reports `shuffledIn` right after it, so the next event owed (past a held `drawn`, R58) is that shuffle-in;
/// `None` if a deck at R80's cap turned it away.
pub fn traded_card_after(state: &GameState) -> Option<String> {
    let next = state
        .dispatch
        .iter()
        .find(|item| !crate::draw_complete::held_back(state, &item.event))?;
    match &next.event {
        GameEvent::ShuffledIn { instance_id, .. } => Some(instance_id.clone()),
        _ => None,
    }
}

/// R1864003: in a `traded` trigger, the card that Trade put into a deck.
pub fn traded_card_of(ctx: &EffectContext<'_>) -> Option<String> {
    ctx.data
        .get(TRADED_ID_KEY)
        .and_then(Value::as_str)
        .map(str::to_string)
}

/// R1838000: the Trades `player` made this turn.
pub fn trades_this_turn(state: &GameState, player: PlayerId) -> i32 {
    match state.players[player].trades {
        Some(trades) if trades.turn == state.turn => trades.count,
        _ => 0,
    }
}

/// R1838000: the Trades `player` has left this turn.
pub fn trades_left(state: &GameState, player: PlayerId) -> i32 {
    (trades_per_turn_of(state, player) - trades_this_turn(state, player)).max(0)
}

/// R1838000, R1853003: why `player` may not take a main-phase deal (a Trade, a Marketplace buy or sale) now.
pub fn why_not_in_main_phase(state: &GameState, player: PlayerId) -> Result<(), EngineError> {
    if state.result.is_some() {
        return Err(EngineError::new("the game is over"));
    }
    if state.pending.is_some() || state.mulligan.is_some() {
        return Err(EngineError::new("a prompt is open: answer it first"));
    }
    if state.active != player || state.phase != Phase::Main {
        return Err(EngineError::new("it is not your turn"));
    }
    Ok(())
}

/// R1838000: why `player` may not Trade `instance_id` now; last, the deck must have room (R80) and the card
/// be no unit token, which R11 ends (R4821001).
pub fn why_trade_refused(state: &GameState, player: PlayerId, instance_id: &str) -> Result<(), EngineError> {
    why_not_in_main_phase(state, player)?;
    let side = &state.players[player];
    let Some(card) = side.hand.iter().find(|card| card.id == instance_id) else {
        return Err(EngineError::new(format!("no card {instance_id} in your hand")));
    };
    if !is_tradable(state, card) {
        let name = &crate::catalog::def_of(Some(state), &card.def_id).name;
        return Err(EngineError::new(format!("{name} is not Tradable")));
    }
    if trades_left(state, player) <= 0 {
        let limit = trades_per_turn_of(state, player);
        let noun = if limit == 1 { "Trade" } else { "Trades" };
        return Err(EngineError::new(format!(
            "you have made this turn's {limit} {noun}"
        )));
    }
    let mana = side.mana.current;
    if mana < TRADE_COST {
        return Err(EngineError::new(format!(
            "a Trade costs {TRADE_COST} mana and you have {mana}"
        )));
    }
    if crate::query::room_in(state, player, crate::zones::OffFieldZone::Library) == 0 {
        return Err(EngineError::new(format!(
            "your deck is full ({LIBRARY_CAP} cards)"
        )));
    }
    if crate::zones::is_unit_token(state, card) {
        let name = &crate::catalog::def_of(Some(state), &card.def_id).name;
        return Err(EngineError::new(format!(
            "{name} is a Unit token, which would cease to exist instead of going into your deck"
        )));
    }
    Ok(())
}

/// R1838000, R1838001: the Trade: pay `TRADE_COST`, count it, report `traded`, shuffle the card in under the
/// top card (R2657003) and draw for `player` (§2.4, R1838002).
pub fn apply_trade(
    sink: &mut EngineSink<'_>,
    player: PlayerId,
    instance_id: &str,
) -> Result<(), EngineError> {
    why_trade_refused(sink.state, player, instance_id)?;
    let Some(mut card) = sink.state.players[player]
        .hand
        .iter()
        .find(|card| card.id == instance_id)
        .cloned()
    else {
        return Err(EngineError::new(format!("no card {instance_id} in your hand")));
    };
    if TRADE_COST != 0 {
        let side = &mut sink.state.players[player];
        crate::mana::spend_mana(side, TRADE_COST);
        let paid = crate::mana::mana_event(player, side);
        sink.events.push(paid);
    }
    let count = trades_this_turn(sink.state, player) + 1;
    sink.state.players[player].trades = Some(DrawCount {
        turn: sink.state.turn,
        count,
    });
    sink.events.push(GameEvent::Traded { player });
    // R7203031: a Trade discount rides the card into the deck (R766), never pricing it below 0. It goes on
    // the card in hand, which the move to the library reads back (`zones::move_to_zone`).
    if let Some(drop) = crate::scripts::script_of(sink.state, &card).cost_drop_when_traded {
        let left = (crate::mana::printed_cost(sink.state, &card) + card.cost_mod).max(0);
        card.cost_mod -= drop.min(left);
        if let Some(held) = sink.state.players[player]
            .hand
            .iter_mut()
            .find(|held| held.id == card.id)
        {
            held.cost_mod = card.cost_mod;
        }
    }
    // R2657003: never on top, so the draw brings another card.
    crate::draw::shuffle_into_library_below_top(sink, &mut card);
    crate::draw::draw(sink, player, 1);
    Ok(())
}
