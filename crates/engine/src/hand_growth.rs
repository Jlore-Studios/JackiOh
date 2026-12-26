//! VG #150 and #154 (E12): hand growth (R7767009), sooner (R7767010).

use serde::{Deserialize, Serialize};

use crate::effects::add_to_hand::{AddToHandArgs, add_to_hand};
use crate::effects::targets::{PlayerSpec, player_of};
use crate::script::{Effect, EffectContext, TriggerDef};
use crate::state::{CardInstance, GameState, find_instance};
use crate::wire::{AttackHealth, GameEvent, GameEventType, PlayerId, ZoneName};

pub const HAND_GROWTH_TRIGGER_ID: &str = "hand-growth";

/// The declared number a card's hand growth follows (R8906000).
const GROWTH_PARAM: &str = "growth";

/// R7767009, R8906000: a card's hand growth, moved as tunes moved its declared `growth`.
pub fn hand_growth_of(state: &GameState, card: &CardInstance) -> Option<AttackHealth> {
    let script = crate::scripts::script_of(state, card);
    let flags = script.flags();
    let growth = flags.hand_growth?;
    if flags.hand_growth_printed == Some(true) {
        return Some(growth);
    }
    let tuned = |flag| crate::params::declared_or(state, card, GROWTH_PARAM, flag);
    Some(AttackHealth {
        attack: tuned(growth.attack),
        health: tuned(growth.health),
    })
}

/// R7767009: the granted turn-start trigger.
pub fn hand_growth_trigger() -> TriggerDef {
    TriggerDef::new(
        HAND_GROWTH_TRIGGER_ID,
        &[GameEventType::TurnStarted],
        run_hand_growth,
    )
}

fn run_hand_growth(ctx: &mut EffectContext<'_>, event: &GameEvent) -> Vec<Effect> {
    let Some(self_) = ctx.live_self().cloned() else {
        return vec![];
    };
    if self_.zone.z() != ZoneName::Hand {
        return vec![];
    }
    match event {
        GameEvent::TurnStarted { player, .. } if *player == ctx.controller => {}
        _ => return vec![],
    }
    vec![grow_in_hand(GrowInHandArgs {
        instance_id: self_.id.clone(),
        times: 1,
    })]
}

/// R7767009: `triggers` plus the growth trigger.
pub fn with_hand_growth(
    state: &GameState,
    card: &CardInstance,
    mut triggers: Vec<TriggerDef>,
) -> Vec<TriggerDef> {
    if hand_growth_of(state, card).is_some() && !triggers.iter().any(|def| def.id == HAND_GROWTH_TRIGGER_ID) {
        triggers.push(hand_growth_trigger());
    }
    triggers
}

/// `growInHand`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct GrowInHandArgs {
    pub instance_id: String,
    pub times: i32,
}

/// R7767009: grows a hand card `times` times as silent (R440) layer-4 buffs (§10.4); R7619002, R5113000.
pub fn grow_in_hand(args: GrowInHandArgs) -> Effect {
    Effect::new("growInHand", move |ctx| {
        let Some(card) = find_instance(ctx.state, &args.instance_id).cloned() else {
            return;
        };
        if card.zone.z() != ZoneName::Hand {
            return;
        }
        let Some(growth) = hand_growth_of(ctx.state, &card) else {
            return;
        };
        let times = args.times.max(0);
        let attack = growth.attack.saturating_mul(times);
        let health = growth.health.saturating_mul(times);
        crate::effects::buff::buff_silently(ctx, &card, attack, health);
    })
}

/// `growHandSooner`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct GrowHandSoonerArgs {
    /// Whose hand; default "self".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    /// Turns sooner.
    pub times: i32,
    /// Only this definition.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub def_id: Option<String>,
}

/// R7767010: the player's growing hand cards grow `times` more times now.
pub fn grow_hand_sooner(args: GrowHandSoonerArgs) -> Effect {
    Effect::new("growHandSooner", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        grow_hand_now(ctx, player, args.times, args.def_id.as_deref());
    })
}

fn grow_hand_now(ctx: &mut EffectContext<'_>, player: PlayerId, times: i32, def_id: Option<&str>) {
    if times <= 0 {
        return;
    }
    let ids: Vec<String> = ctx.state.players[player]
        .hand
        .iter()
        .filter(|card| def_id.is_none_or(|wanted| crate::catalog::is_card(&card.def_id, wanted)))
        .filter(|card| hand_growth_of(ctx.state, card).is_some())
        .map(|card| card.id.clone())
        .collect();
    for instance_id in ids {
        (grow_in_hand(GrowInHandArgs { instance_id, times }).apply)(ctx);
    }
}

/// `addToHandGrowingSooner`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct AddToHandGrowingSoonerArgs {
    #[serde(flatten)]
    pub add: AddToHandArgs,
    pub count: i32,
}

/// R7767010 (VG #154): `count` adds; each burned (§2.4, R4) grows every X in hand once.
pub fn add_to_hand_growing_sooner(args: AddToHandGrowingSoonerArgs) -> Effect {
    Effect::new("addToHandGrowingSooner", move |ctx| {
        let player = player_of(ctx, args.add.player.unwrap_or(PlayerSpec::SelfSide));
        let from = ctx.sink.events.len();
        for _ in 0..args.count.max(0) {
            (add_to_hand(args.add.clone()).apply)(ctx);
        }
        let def_id = args.add.def_id.clone();
        let burned = ctx
            .sink
            .events
            .iter()
            .skip(from)
            .filter(|event| {
                matches!(event, GameEvent::Burned { owner, def_id: burned, .. }
                    if *owner == player && def_id.as_ref().is_none_or(|wanted| burned == wanted))
            })
            .count();
        let times = i32::try_from(burned).unwrap_or(i32::MAX);
        grow_hand_now(ctx, player, times, def_id.as_deref());
    })
}
