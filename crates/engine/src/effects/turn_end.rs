//! Ending a turn from an effect (B5 E10, R456): Classic+ #26 Tommy Tempo (and its Radiant's one more action)
//! and the AI card Rate Limit.
//!
//! Neither ends anything itself: each puts a `turnEnds` rider on the active player
//! (`modifiers::cut_turn_short`), and `reduce.rs` ends the turn once the effect list and the §10.3 loop
//! resolve, as if End turn were pressed: every end-of-turn step runs (§2.2, R62), after `turnCutShort`. "One
//! more action" counts main-phase actions and ends after the last resolves; ending the turn uses it up. On
//! the other player's turn nothing happens.

use serde::{Deserialize, Serialize};

use crate::modifiers::cut_turn_short;
use crate::script::Effect;

use super::targets::{PlayerSpec, player_of};

/// `endTurn`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct EndTurnArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
}

/// B5 E10, R456: `player`'s turn ends once what is resolving has resolved: "self" (default, Tommy Tempo) or
/// "enemy" (Rate Limit: the triggering play resolves first).
pub fn end_turn(args: EndTurnArgs) -> Effect {
    Effect::new("endTurn", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let by = ctx.self_.as_ref().map(|this| this.id.clone());
        cut_turn_short(ctx, player, 0, by);
    })
}

/// `endTurnAfterActions`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct EndTurnAfterActionsArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actions: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
}

/// B5 E10, R456: `player` takes `actions` more main-phase actions (default 1), then the turn ends after the
/// last resolves, prompts included. An earlier rider's sooner end holds.
pub fn end_turn_after_actions(args: EndTurnAfterActionsArgs) -> Effect {
    Effect::new("endTurnAfterActions", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let by = ctx.self_.as_ref().map(|this| this.id.clone());
        cut_turn_short(ctx, player, args.actions.unwrap_or(1).max(0), by);
    })
}
