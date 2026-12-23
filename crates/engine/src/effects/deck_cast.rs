//! "Cast this on a random Unit in your deck" (R7867001; S+ #44 to #50, the Minerals' Disenchant): the running
//! card's own effects, aimed at one Unit card of its controller's deck instead of a declared target.

use std::sync::Arc;

use crate::faces::card_type_of;
use crate::query::zone_cards;
use crate::script::{Effect, EffectContext};
use crate::wire::{CardType, GameEvent};
use crate::zones::OffFieldZone;

/// `on_random_deck_unit`'s effects, built for the picked card's id (`{ "of": "instance", "instanceId": id }`).
pub type DeckUnitEffects = Arc<dyn Fn(&mut EffectContext<'_>, &str) -> Vec<Effect> + Send + Sync>;

/// Whether `event` names `id` as its card.
fn names_card(event: &GameEvent, id: &str) -> bool {
    serde_json::to_value(event)
        .ok()
        .and_then(|value| {
            value
                .get("instanceId")
                .and_then(|named| named.as_str().map(|named| named == id))
        })
        .unwrap_or(false)
}

/// R7867001: one uniform pick by the match rng (R60) of the Unit cards (as each is now, §5.1) in the
/// controller's deck, drawn as the effect resolves; `effects` built for it apply there at once, in order, and
/// the events they report on it are dropped, since no one reads a deck card (R440). A deck with no Unit draws
/// nothing and changes nothing. Each of `effects` is a plain verb (no prompt, no lazily built part).
pub fn on_random_deck_unit(effects: DeckUnitEffects) -> Effect {
    Effect::new("onRandomDeckUnit", move |ctx| {
        let pool: Vec<String> = zone_cards(ctx.sink.state, ctx.controller, OffFieldZone::Library)
            .iter()
            .filter(|card| card_type_of(ctx.sink.state, card) == CardType::Unit)
            .map(|card| card.id.clone())
            .collect();
        let Some(id) = ctx.sink.rng.pick(&pool).cloned() else {
            return;
        };
        let from = ctx.sink.events.len();
        for effect in effects(ctx, &id) {
            (effect.apply)(ctx);
        }
        // R8517000: the causes follow the events kept.
        crate::causes::stamp(&mut ctx.sink);
        let reported: Vec<GameEvent> = ctx.sink.events.split_off(from.min(ctx.sink.events.len()));
        let kept: Vec<bool> = reported.iter().map(|event| !names_card(event, &id)).collect();
        ctx.sink.events.extend(
            reported
                .into_iter()
                .zip(kept.iter())
                .filter(|(_, keep)| **keep)
                .map(|(event, _)| event),
        );
        crate::causes::retain_since(&mut ctx.sink, from, &kept);
    })
}
