//! Lost refreshes and extra turns (§2.2, §2.3, ME-TURN, R844–R847), Meditative #18, #19, #19.1.

use serde::{Deserialize, Serialize};

use crate::effects::targets::{PlayerSpec, player_of};
use crate::script::Effect;
use crate::turn::EXTRA_TURN_MODIFIER_ID;
use crate::wire::GameEvent;

/// `loseRefreshes`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct LoseRefreshesArgs {
    pub turns: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
}

/// R844: the next N refreshes give 0 (riders spent, `mana::refreshed_mana`), stored as a `turns_started`
/// index so overlaps keep the latest end; no change, no event.
pub fn lose_refreshes(args: LoseRefreshesArgs) -> Effect {
    Effect::new("loseRefreshes", move |ctx| {
        if args.turns <= 0 {
            return;
        }
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let side = &mut ctx.sink.state.players[player];
        let through = side.turns_started + args.turns.max(0);
        if side.lost_refresh_through.is_some_and(|old| old >= through) {
            return;
        }
        side.lost_refresh_through = Some(through);
        ctx.sink.events.push(GameEvent::ModifierChanged {
            player,
            modifier_id: crate::mana::LOST_REFRESH_MODIFIER_ID.to_string(),
            added: true,
        });
    })
}

/// `takeExtraTurn`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct TakeExtraTurnArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    /// R847: Temporal Rift: once per player per game.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rift: Option<bool>,
}

/// R845–R847: owe one extra turn. With `rift` and the flag already set, nothing; else `rift` sets it. Never
/// stored at 0.
pub fn take_extra_turn(args: TakeExtraTurnArgs) -> Effect {
    Effect::new("takeExtraTurn", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        if args.rift == Some(true) {
            let side = &ctx.sink.state.players[player];
            if side.rift_extra_turn == Some(true) {
                return;
            }
            ctx.sink.state.players[player].rift_extra_turn = Some(true);
        }
        let side = &mut ctx.sink.state.players[player];
        side.extra_turns = Some(side.extra_turns.unwrap_or(0) + 1);
        ctx.sink.events.push(GameEvent::ModifierChanged {
            player,
            modifier_id: EXTRA_TURN_MODIFIER_ID.to_string(),
            added: true,
        });
    })
}

/// R5865313 (VG #38 Miho's Unguarded): every effect the controller set to happen in a future turn happens a
/// turn sooner (`hasten::hasten_future_effects`): one due next turn happens now.
pub fn bring_effects_forward() -> Effect {
    Effect::new("bringEffectsForward", move |ctx| {
        let player = ctx.controller;
        crate::hasten::hasten_future_effects(&mut ctx.sink, player);
    })
}
