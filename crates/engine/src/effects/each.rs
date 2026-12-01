//! One effect for each card of a set a clause reads off the board (R113, R66).
//!
//! A rebuilt list skipping its done part goes wrong once its head moved its cards (#94 skipped one by index),
//! so the clause is a lazy part (`resolve::lazy_part`) memoing the set it read, which a pause resumes over.

use std::sync::Arc;

use serde_json::{Value, json};

use crate::resolve::lazy_part;
use crate::script::{Effect, EffectContext, EffectPart};

/// The set `forEachCard` reads once: the cards' ids, in order.
pub type ForEachCardCards = Arc<dyn Fn(&mut EffectContext<'_>) -> Vec<String> + Send + Sync>;

/// The effect `forEachCard` makes for one card, by its id.
pub type ForEachCardEach = Arc<dyn Fn(&str) -> Effect + Send + Sync>;

/// `forEachCard`'s argument.
#[derive(Clone)]
pub struct ForEachCardArgs {
    pub cards: ForEachCardCards,
    pub each: ForEachCardEach,
}

/// `each(id)` for every card `cards` names, read once (R113): for a board-dependent list (#94; #30 radiant)
/// instead of a spread `.map`.
pub fn for_each_card(args: ForEachCardArgs) -> Effect {
    lazy_part("forEachCard", move |ctx, memo| {
        let ids: Vec<String> = match memo {
            Some(Value::Array(items)) => items
                .iter()
                .filter_map(|id| id.as_str().map(str::to_string))
                .collect(),
            _ => (args.cards)(ctx),
        };
        EffectPart {
            effects: ids.iter().map(|id| (args.each)(id)).collect(),
            memo: Some(json!(ids)),
        }
    })
}
