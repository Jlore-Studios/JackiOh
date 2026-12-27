//! The Warhero Token's worth (SPEC §6.3, Stinkyscape+ E5; R3548002): one game-wide Credit value, paid
//! through the Resource's own rules (`resources.rs`, `marketplace.rs`).

use crate::config::{
    WARHERO_GROWTH_MAX, WARHERO_GROWTH_MIN, WARHERO_RADIANT_MULTIPLIER, WARHERO_TAG_DEF_ID,
    WARHERO_TOKEN_DEF_ID,
};
use crate::script::EngineSink;
use crate::state::{CardInstance, GameState};
use crate::wire::{CounterKind, GameEvent};

/// The `counterChanged` id the worth travels under: a game-wide count, not a card's.
pub const WARHERO_WORTH_COUNTER_ID: &str = "warhero";

/// R3548002: whether this definition is a Warhero Token; R8190005: a Warhero Token Tag is one too; R9455000:
/// and either with a card fused into it.
pub fn is_warhero_token(def_id: &str) -> bool {
    let def_id = crate::catalog::identity_of(def_id);
    def_id == WARHERO_TOKEN_DEF_ID || def_id == WARHERO_TAG_DEF_ID
}

/// R3548002: the first Warhero Token minted starts the game-wide worth at 0; a later mint changes nothing.
pub fn note_minted(state: &mut GameState, def_id: &str) {
    if is_warhero_token(def_id) && state.warhero_worth.is_none() {
        state.warhero_worth = Some(0);
    }
}

/// R3548002: this card's Credits: the worth, doubled on its Radiant face, 0 before any mint; `None` for a
/// card that is no Warhero Token.
pub fn worth_of(state: &GameState, card: &CardInstance) -> Option<i32> {
    if !is_warhero_token(&card.def_id) {
        return None;
    }
    let worth = state.warhero_worth.unwrap_or(0);
    Some(if card.radiant {
        worth * WARHERO_RADIANT_MULTIPLIER
    } else {
        worth
    })
}

/// R3548002: at each turn's end after the first mint, the worth grows by a random `WARHERO_GROWTH_MIN` to
/// `WARHERO_GROWTH_MAX` from the match rng, reported as a `warhero` `counterChanged`; before it, nothing
/// is drawn or reported.
pub fn grow_at_cleanup(sink: &mut EngineSink<'_>) {
    let Some(worth) = sink.state.warhero_worth else {
        return;
    };
    let growth = WARHERO_GROWTH_MIN + sink.rng.int(WARHERO_GROWTH_MAX - WARHERO_GROWTH_MIN + 1);
    let value = worth + growth;
    sink.state.warhero_worth = Some(value);
    sink.events.push(GameEvent::CounterChanged {
        instance_id: WARHERO_WORTH_COUNTER_ID.to_string(),
        counter: CounterKind::Warhero,
        value,
        placed: Some(growth),
    });
}
