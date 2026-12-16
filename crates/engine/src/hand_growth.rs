//! VG #150 Munion Seed and #154 Petal (E12): a hand card's start-of-turn growth (`StaticFlags.handGrowth`,
//! R7767009) and growth a turn sooner (R7767010).

use serde::{Deserialize, Serialize};

use crate::effects::add_to_hand::{AddToHandArgs, add_to_hand};
use crate::effects::targets::{PlayerSpec, player_of};
use crate::script::{Effect, EffectContext, TriggerDef};
use crate::state::{CardInstance, GameState, find_instance};
use crate::wire::{AttackHealth, GameEvent, GameEventType, PlayerId, ZoneName};

pub const HAND_GROWTH_TRIGGER_ID: &str = "hand-growth";

/// R7767009: a card's growth in hand on the face it shows, or `None`.
pub fn hand_growth_of(state: &GameState, card: &CardInstance) -> Option<AttackHealth> {
    crate::scripts::script_of(state, card).flags().hand_growth
}

/// R7767009: the hand trigger the engine grants a card with `handGrowth`, at its controller's turn start.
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

/// R7767009: `triggers` with the growth trigger added for a card whose face grows in hand, unless printed.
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

/// R7767009: the hand card takes its growth `times` times, as layer-4 buffs (§10.4) kept for good, multiplied
/// as any gain in a hand is (R7619002), Immutable refusing (R5113000). Silent, as a buff in a pile the
/// opponent can't read (R440): the holder's view shows the stats.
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
    /// How many turns sooner.
    pub times: i32,
    /// Only cards of this definition; absent, every growing card.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub def_id: Option<String>,
}

/// R7767010: "accelerate the growth of the cards in your hand by N turns": each growing hand card of the
/// player (of `defId`, if given) takes its growth `times` more times now, in hand order.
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
        .filter(|card| def_id.is_none_or(|wanted| card.def_id == wanted))
        .filter(|card| hand_growth_of(ctx.state, card).is_some())
        .map(|card| card.id.clone())
        .collect();
    for instance_id in ids {
        (grow_in_hand(GrowInHandArgs { instance_id, times }).apply)(ctx);
    }
}

/// `addToHandGrowingSooner`'s argument: `addToHand`'s, `count` times.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct AddToHandGrowingSoonerArgs {
    #[serde(flatten)]
    pub add: AddToHandArgs,
    pub count: i32,
}

/// R7767010 (VG #154 Petal): "Add N X to your hand. Each excess burned accelerates the growth of X in your
/// hand by a turn": `count` adds, then each of the player's cards of that definition burned by them (§2.4,
/// R4) makes every X in their hand grow once more, now.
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
