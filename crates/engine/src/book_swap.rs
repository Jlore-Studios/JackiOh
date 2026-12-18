//! Classic #55 Book of Wildfire's swap (SPEC §8.6 row 55, R671): a hand trigger Wildfire prints and grants,
//! by its `swapsBook` enchantment (B5 E39), to every Book it becomes, so the swap repeats while in hand.

use serde_json::json;

use crate::effects::transform::{book_swap_source_of, swap_book};
use crate::prelude::json_as;
use crate::script::{Effect, EffectContext, TriggerDef};
use crate::state::CardInstance;
use crate::wire::{GameEvent, GameEventType, ZoneName};

pub const BOOK_SWAP_TRIGGER_ID: &str = "book-swap";

/// At its controller's turn end, the card in hand becomes a different Book, its enchantment naming the swap's
/// originator.
pub fn book_swap_trigger() -> TriggerDef {
    TriggerDef::new(BOOK_SWAP_TRIGGER_ID, &[GameEventType::TurnEnded], run_book_swap)
}

fn run_book_swap(ctx: &mut EffectContext<'_>, event: &GameEvent) -> Vec<Effect> {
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
    let from = book_swap_source_of(&self_)
        .map(|source| source.to_string())
        .unwrap_or_else(|| self_.def_id.clone());
    vec![swap_book(json_as(
        json!({ "instanceId": self_.id, "from": from }),
    ))]
}

/// R671: the hand triggers a card's enchantments grant it, the swap once unless printed; R7767001: a Trace's
/// likewise.
pub fn granted_hand_triggers(card: &CardInstance, printed: &[TriggerDef]) -> Vec<TriggerDef> {
    let mut out = printed.to_vec();
    if book_swap_source_of(card).is_some() && !printed.iter().any(|def| def.id == BOOK_SWAP_TRIGGER_ID) {
        out.push(book_swap_trigger());
    }
    if crate::trace::grants_trace(card) && !printed.iter().any(|def| def.id == crate::trace::TRACE_TRIGGER_ID)
    {
        out.push(crate::trace::trace_trigger());
    }
    out
}
