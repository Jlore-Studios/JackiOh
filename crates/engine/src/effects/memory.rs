//! What a card remembers, on its own instance (§10.1).
//!
//! R174, R78: memory is the card's on the run's starting stay: nothing is written onto a card an earlier part
//! took off the field (reset) or one no longer anywhere.
//!
//! R102: fused ingredients remember under their own keys (`work::part_memory_key`, `query::recalled`), moved
//! on a Fuse (`work::reroot_remembered`, R77).

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::damage::DamageTarget;

use crate::script::Effect;
use crate::state::find_instance_mut;
use crate::work::remember_on;

use super::targets::{TargetSpec, resolve_target, self_on_its_stay};

/// R2247000: the memory key of the word a card shows in hand instead of its text (`CardView.label`).
pub const CARD_LABEL_KEY: &str = "cardLabel";

/// `remember`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct RememberArgs {
    pub key: String,
    pub value: Value,
}

pub fn remember(args: RememberArgs) -> Effect {
    Effect::new("remember", move |ctx| {
        let Some(this) = self_on_its_stay(ctx) else {
            return;
        };
        if let Some(card) = find_instance_mut(ctx.sink.state, &this.id) {
            remember_on(&mut card.memory, &ctx.data, &args.key, args.value.clone());
        }
    })
}

/// `rememberOnto`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct RememberOntoArgs {
    pub target: TargetSpec,
    pub key: String,
    pub value: Value,
}

/// R3566006 (Stinkyscape+ #61.1): write one plain key onto the target (`remember_on`), shared by every
/// writer, cleared by R78's reset.
pub fn remember_onto(args: RememberOntoArgs) -> Effect {
    Effect::new("rememberOnto", move |ctx| {
        let Some(DamageTarget::Unit { instance }) = resolve_target(ctx, &args.target) else {
            return;
        };
        if let Some(card) = find_instance_mut(ctx.sink.state, &instance.id) {
            remember_on(&mut card.memory, &IndexMap::new(), &args.key, args.value.clone());
        }
    })
}

/// `rememberRandom`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct RememberRandomArgs {
    pub key: String,
    pub options: Vec<Value>,
}

/// `markOnceAGame`'s argument (R3560000).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct OnceAGameArgs {
    pub key: String,
}

pub fn mark_once_a_game(args: OnceAGameArgs) -> Effect {
    Effect::new("markOnceAGame", move |ctx| {
        let entry = ctx.sink.state.players[ctx.controller]
            .once_a_game
            .get_or_insert_with(Vec::new);
        if !entry.contains(&args.key) {
            entry.push(args.key.clone());
        }
    })
}

/// Remember one of `options`, drawn from the match rng so setup replays (R43).
pub fn remember_random(args: RememberRandomArgs) -> Effect {
    Effect::new("rememberRandom", move |ctx| {
        let Some(this) = self_on_its_stay(ctx) else {
            return;
        };
        if args.options.is_empty() {
            return;
        }
        let value = ctx.sink.rng.pick(&args.options).cloned().unwrap_or(Value::Null);
        if let Some(card) = find_instance_mut(ctx.sink.state, &this.id) {
            remember_on(&mut card.memory, &ctx.data, &args.key, value);
        }
    })
}
