//! Travel the starscape (SPEC §6.3, R1847000, R1847001; Stinkyscape #148); the rest is
//! `subsystems/starscape.rs`'s.

use crate::config::{
    ANCIENT_FLEET_MAP_DEF_ID, STARSCAPE_CHART, STARSCAPE_DRONE_DEF_ID, STARSCAPE_JADE_COMET_DEF_ID,
    STARSCAPE_SPICE_COST, STARSCAPE_SPICE_DEF_ID,
};
use crate::effects::{
    AddToHandArgs, DamageEffectArgs, DamageFlagArgs, DrawArgs, GainManaArgs, GainResourcesArgs, HealArgs,
    SummonArgs, TargetSpec, add_to_hand, damage, draw, gain_mana, gain_resources, heal, summon,
};
use crate::script::Effect;
use crate::state::StarscapeMap;
use crate::subsystems::starscape::{StarscapeChart, can_travel_starscape, chart_with, starscape_amount};
use crate::wire::{GameEvent, StarscapeReward};

/// R1847000, R1847001, R8566017: travel one node, dealing the map if absent (`StarscapeChart::Dealt`), and
/// take its reward (at the edge, an `edge_def_id` card).
pub fn travel_starscape(edge_def_id: &'static str) -> Effect {
    travel_starscape_with(edge_def_id, StarscapeChart::Dealt)
}

/// R1847000, R5347010: charting uniformly from `charted` (`STARSCAPE_CHART`, or
/// `STARSCAPE_CHART_BEFORE_5347` for older replays), as maps were before #8566.
pub fn travel_starscape_charting(edge_def_id: &'static str, charted: &'static [StarscapeReward]) -> Effect {
    travel_starscape_with(edge_def_id, StarscapeChart::Uniform(charted))
}

/// R8566017: `STARSCAPE_CHART` as charted before #8566, for kept replay scripts.
pub fn travel_starscape_before_8566(edge_def_id: &'static str) -> Effect {
    travel_starscape_charting(edge_def_id, STARSCAPE_CHART)
}

/// R1847000, R1847001, R8566017: travel one node, charting the map as `how` if absent.
pub fn travel_starscape_with(edge_def_id: &'static str, how: StarscapeChart) -> Effect {
    Effect::new("travelStarscape", move |ctx| {
        let player = ctx.controller;
        if !can_travel_starscape(ctx.state, player) {
            return;
        }
        if ctx.state.players[player].starscape.is_none() {
            let nodes = chart_with(&mut *ctx.sink.rng, how);
            ctx.sink.state.players[player].starscape = Some(StarscapeMap {
                nodes,
                at: 0,
                travelled_on: 0,
            });
        }
        let turn = ctx.state.turn;
        let Some(map) = ctx.sink.state.players[player].starscape.as_mut() else {
            return;
        };
        map.at += 1;
        map.travelled_on = turn;
        let node = map.at;
        let Some(&reward) = map.nodes.get((node - 1) as usize) else {
            return;
        };
        ctx.sink
            .events
            .push(GameEvent::StarscapeTravelled { player, node, reward });
        let amount = starscape_amount(reward).unwrap_or(0);
        let effect = match reward {
            StarscapeReward::Heal => heal(HealArgs::Amount {
                target: TargetSpec::SelfHero,
                amount,
            }),
            StarscapeReward::Draw => draw(DrawArgs {
                count: amount,
                player: None,
            }),
            StarscapeReward::Mana => gain_mana(GainManaArgs { amount, player: None }),
            StarscapeReward::Damage => damage(DamageEffectArgs {
                to: TargetSpec::EnemyHero,
                amount,
                flags: DamageFlagArgs::default(),
            }),
            // §2.4: a full hand burns it.
            StarscapeReward::Edge => add_card(edge_def_id, None),
            // R8566017: nothing.
            StarscapeReward::Empty => return,
            StarscapeReward::Asteroid => gain_resources(GainResourcesArgs {
                count: amount,
                ..GainResourcesArgs::default()
            }),
            StarscapeReward::FriendlyDrone => summon(SummonArgs {
                def_id: Some(STARSCAPE_DRONE_DEF_ID.to_string()),
                ..SummonArgs::default()
            }),
            StarscapeReward::JadeComet => add_card(STARSCAPE_JADE_COMET_DEF_ID, None),
            StarscapeReward::SpiceCrate => add_card(STARSCAPE_SPICE_DEF_ID, Some(STARSCAPE_SPICE_COST)),
            StarscapeReward::AncientFleet => add_card(ANCIENT_FLEET_MAP_DEF_ID, None),
        };
        (effect.apply)(ctx);
    })
}

/// A node's card into its traveler's hand, at `cost` if named (§2.4: a full hand burns it).
fn add_card(def_id: &str, cost: Option<i32>) -> Effect {
    add_to_hand(AddToHandArgs {
        def_id: Some(def_id.to_string()),
        cost_override: cost,
        ..AddToHandArgs::default()
    })
}
