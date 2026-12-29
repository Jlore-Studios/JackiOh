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
        let keywords = crate::skirmish::had_here(ctx.sink.state, keywords);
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
        .filter(|buff| {
            let started = state.players[buff.player].turns_started;
            // R9663032: "until the end of" that turn.
            let last_turn = buff.through == Some(true)
                && started == buff.until_turns_started
                && state.active == buff.player;
            started < buff.until_turns_started || last_turn
        })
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
        let keywords = crate::skirmish::had_here(ctx.sink.state, args.keywords.clone());
        if args.turns <= 0 || (attack == 0 && keywords.is_empty()) {
            return;
        }
        let caster = ctx.controller;
        let until_turns_started = ctx.sink.state.players[caster].turns_started + args.turns;
        if let Some(live) = find_instance_mut(ctx.sink.state, &instance.id) {
            live.timed_buffs.get_or_insert_with(Vec::new).push(TimedBuff {
                player: caster,
                until_turns_started,
                attack,
                keywords: keywords.clone(),
                through: None,
            });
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

/// `grant_combat_keywords_next_turn`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct GrantCombatKeywordsArgs {
    pub target: TargetSpec,
}

/// R9663032 (VG+ #5): every combat keyword a field Unit does not hold (R21's pool, no Taunt beside
/// Indestructible, R347), until the end of the caster's next turn. What earlier grants of a number of turns
/// lend is granted afresh, so a second one lasts its own whole time.
pub fn grant_combat_keywords_next_turn(args: GrantCombatKeywordsArgs) -> Effect {
    Effect::new("grantCombatKeywordsNextTurn", move |ctx| {
        let Some(DamageTarget::Unit { instance }) = resolve_target(ctx, &args.target) else {
            return;
        };
        if instance.zone.z() != ZoneName::Field || crate::restrictions::immutable_keeps_off(ctx, &instance) {
            return;
        }
        let mut lasting = instance.clone();
        lasting.timed_buffs = None;
        let held = crate::layers::unit_view(ctx.sink.state, &lasting).keywords;
        let keywords = super::buff::candidates_beside(super::buff::random_pool_in(ctx.sink.state), &held);
        if keywords.is_empty() {
            return;
        }
        let caster = ctx.controller;
        let until_turns_started = ctx.sink.state.players[caster].turns_started + 1;
        if let Some(live) = find_instance_mut(ctx.sink.state, &instance.id) {
            live.timed_buffs.get_or_insert_with(Vec::new).push(TimedBuff {
                player: caster,
                until_turns_started,
                attack: 0,
                keywords: keywords.clone(),
                through: Some(true),
            });
            // §6.1: a gained Divine Shield is whole again.
            live.divine_shield_spent = None;
        }
        for keyword in keywords {
            ctx.sink.events.push(GameEvent::KeywordGranted {
                instance_id: instance.id.clone(),
                keyword,
                lost: None,
            });
        }
    })
}
