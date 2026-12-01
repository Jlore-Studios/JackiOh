//! "Trigger your End of turn effects" (M5, ME-TRIG (c); R824), Meditative #12:
//! `triggers::queue_turn_hook_rounds` queues the controller's end-of-turn hooks after this list, in R68's
//! order. No turn end, trap window or delayed effects (R62, §2.2); each round queues once the last popped.

use serde::{Deserialize, Serialize};

use crate::script::Effect;

/// `trigger_turn_hooks`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct TriggerTurnHooksArgs {
    /// Rounds; 0 or less, none.
    pub times: i32,
}

/// R824: queue the controller's End of turn effects `times` times.
pub fn trigger_turn_hooks(args: TriggerTurnHooksArgs) -> Effect {
    Effect::new("triggerTurnHooks", move |ctx| {
        let controller = ctx.controller;
        crate::triggers::queue_turn_hook_rounds(ctx, controller, args.times);
    })
}
