//! "+N Attack and <keywords> this turn" (R4587000, IA #63): layer-4 Attack and keywords holding while `turn`
//! is `state.turn` (`layers.rs`, `stats_with_buffs`). R78 clears it, a copy keeps it (R57), Vanilla takes the
//! Attack (R781003).

use serde::{Deserialize, Serialize};

use super::targets::{TargetSpec, resolve_target};
use crate::damage::DamageTarget;
use crate::script::Effect;
use crate::state::{CardInstance, GameState, TimedBuff, TurnBuff, find_instance_mut};
use crate::wire::{GameEvent, Keyword, ZoneName};

/// `buffThisTurn`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct BuffThisTurnArgs {
    pub target: TargetSpec,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attack: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keywords: Option<Vec<Keyword>>,
}

/// The live card's this-turn buff, if its turn is now.
pub fn turn_buff_of<'a>(state: &GameState, card: &'a CardInstance) -> Option<&'a TurnBuff> {
    card.turn_buff.as_ref().filter(|buff| buff.turn == state.turn)
}

/// This-turn Attack and missing keywords on a field unit, stacking (R4587000); R5113000: another card's skips
/// Immutable.
pub fn buff_this_turn(args: BuffThisTurnArgs) -> Effect {
    Effect::new("buffThisTurn", move |ctx| {
        let Some(DamageTarget::Unit { instance }) = resolve_target(ctx, &args.target) else {
            return;
        };
        if instance.zone.z() != ZoneName::Field || crate::restrictions::immutable_keeps_off(ctx, &instance) {
            return;
        }
        let attack = args.attack.unwrap_or(0);
        let keywords = args.keywords.clone().unwrap_or_default();
        if attack == 0 && keywords.is_empty() {
            return;
        }
        let now = ctx.state.turn;
        if let Some(live) = find_instance_mut(ctx.sink.state, &instance.id) {
            let mut held = live
                .turn_buff
                .take()
                .filter(|buff| buff.turn == now)
                .unwrap_or(TurnBuff {
                    turn: now,
                    ..TurnBuff::default()
                });
            held.attack += attack;
            for keyword in &keywords {
                if !held.keywords.iter().any(|held| held.kind() == keyword.kind()) {
                    held.keywords.push(keyword.clone());
                }
            }
            live.turn_buff = Some(held);
        }
        if attack != 0 {
            ctx.sink.events.push(GameEvent::Buffed {
                instance_id: instance.id.clone(),
                attack,
                health: 0,
            });
        }
        for keyword in &keywords {
            ctx.sink.events.push(GameEvent::KeywordGranted {
                instance_id: instance.id.clone(),
                keyword: keyword.clone(),
                lost: None,
            });
        }
    })
}

/// `grantForTurns`'s argument (FV2's "for a turn" is `turns` 1).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct GrantForTurnsArgs {
    pub target: TargetSpec,
    pub keywords: Vec<Keyword>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attack: Option<i32>,
    pub turns: i32,
}

/// R5237001: the live card's still-holding N-turn grants; R78's reset removes spent ones.
pub fn timed_buffs_of<'a>(state: &GameState, card: &'a CardInstance) -> Vec<&'a TimedBuff> {
    card.timed_buffs
        .iter()
        .flatten()
        .filter(|buff| state.players[buff.player].turns_started < buff.until_turns_started)
        .collect()
}

/// R5237001: the Attack live N-turn grants add (layer 4, beside `turn_buff_of`).
pub fn timed_attack_of(state: &GameState, card: &CardInstance) -> i32 {
    timed_buffs_of(state, card).iter().map(|buff| buff.attack).sum()
}

/// R5237001 (FvH #7, #8): "for a turn" on a field unit, until the caster (`ctx.controller`) starts `turns`
/// more turns; grants stack as separate records. R5113000: another card's skips Immutable.
pub fn grant_for_turns(args: GrantForTurnsArgs) -> Effect {
    Effect::new("grantForTurns", move |ctx| {
        let Some(DamageTarget::Unit { instance }) = resolve_target(ctx, &args.target) else {
            return;
        };
        if instance.zone.z() != ZoneName::Field || crate::restrictions::immutable_keeps_off(ctx, &instance) {
            return;
        }
        let attack = args.attack.unwrap_or(0);
        if args.turns <= 0 || (attack == 0 && args.keywords.is_empty()) {
            return;
        }
        let caster = ctx.controller;
        let until_turns_started = ctx.sink.state.players[caster].turns_started + args.turns;
        if let Some(live) = find_instance_mut(ctx.sink.state, &instance.id) {
            live.timed_buffs.get_or_insert_with(Vec::new).push(TimedBuff {
                player: caster,
                until_turns_started,
                attack,
                keywords: args.keywords.clone(),
            });
        }
        if attack != 0 {
            ctx.sink.events.push(GameEvent::Buffed {
                instance_id: instance.id.clone(),
                attack,
                health: 0,
            });
        }
        for keyword in &args.keywords {
            ctx.sink.events.push(GameEvent::KeywordGranted {
                instance_id: instance.id.clone(),
                keyword: keyword.clone(),
                lost: None,
            });
        }
    })
}
