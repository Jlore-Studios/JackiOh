//! `summonPlayedCopies` (R4594009; IA #229, #230): copies of Units the opponent played.
//!
//! The pool: the recursion log's Units (`recursion_log::units_played_by`, R4589000) with a definition
//! (`find_def`). With `fill`, one `pick_generated_unique` per `fill_board_zones` slot, distinct and balanced
//! (R4594009); else one pick `copies` times. No pool or no room: no draw (R129).

use serde::{Deserialize, Serialize};

use crate::catalog::{find_def, pick_generated_unique, without_format};
use crate::effects::summon::{SummonPlacement, summon_fresh};
use crate::script::Effect;
use crate::wire::{AttackHealth, CardDef, CardType, PlayerId, opponent_of};
use crate::zones::fill_board_zones;

/// `summonPlayedCopies`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SummonPlayedCopiesArgs {
    /// Copies of the one pick, without `fill`. Default 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copies: Option<i32>,
    /// One copy per open unit zone instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<bool>,
    /// The copies are Radiant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
    /// R6510001: no repeats.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unique: Option<bool>,
    /// R6510001: base stats.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stats: Option<AttackHealth>,
}

/// R4594009: the distinct Units `opponent` played that a copy can be made of.
pub fn played_unit_pool(state: &crate::state::GameState, opponent: PlayerId) -> Vec<CardDef> {
    crate::recursion_log::units_played_by(state, opponent)
        .iter()
        .filter_map(|def_id| find_def(Some(state), def_id))
        .filter(|def| def.type_ == CardType::Unit)
        .cloned()
        .collect()
}

/// R4594009: copies of the opponent's played Units on the controller's board.
pub fn summon_played_copies(args: SummonPlayedCopiesArgs) -> Effect {
    Effect::new("summonPlayedCopies", move |ctx| {
        let player = ctx.controller;
        let pool: Vec<CardDef> = played_unit_pool(ctx.state, opponent_of(player));
        if pool.is_empty() {
            return;
        }
        let mut pool_refs: Vec<&CardDef> = pool.iter().collect();
        let slots = fill_board_zones(ctx.state, player);
        if slots.is_empty() {
            return;
        }
        if args.fill == Some(true) {
            for slot in slots {
                // R6369000: a pool of played cards, not the catalog's, so the format is not preferred.
                let Some(def_id) = without_format(|| {
                    pick_generated_unique(ctx.sink.rng, &pool_refs, None, &mut ctx.draw_tally)
                        .map(|def| def.id.clone())
                }) else {
                    return;
                };
                if args.unique == Some(true) {
                    pool_refs.retain(|def| def.id != def_id);
                }
                let at = SummonPlacement {
                    lane: Some(slot.lane),
                    radiant: args.radiant,
                    stats_override: args.stats,
                    ..Default::default()
                };
                summon_fresh(ctx, &def_id, player, &at);
            }
            return;
        }
        let copies = args.copies.unwrap_or(1).max(0);
        if copies <= 0 {
            return;
        }
        let Some(def_id) = without_format(|| {
            pick_generated_unique(ctx.sink.rng, &pool_refs, None, &mut ctx.draw_tally)
                .map(|def| def.id.clone())
        }) else {
            return;
        };
        for _ in 0..copies {
            let at = SummonPlacement {
                radiant: args.radiant,
                stats_override: args.stats,
                ..Default::default()
            };
            summon_fresh(ctx, &def_id, player, &at);
        }
    })
}

/// `summonFromDeaths`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SummonFromDeathsArgs {
    /// The strongest first (printed Attack plus Health, then cost) instead of at random.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strongest: Option<bool>,
    /// Given each one summoned (#81.5 Radiant's +2/+2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub buff: Option<AttackHealth>,
}

/// R5865310: a death's printed Attack plus Health on the face it died with, a token's summoned X/X (R8817000),
/// then its cost.
fn strength_of(state: &crate::state::GameState, death: &crate::recursion_log::DeathRecord) -> (i32, i32) {
    let def = crate::catalog::def_of(Some(state), &death.def_id);
    let face = if death.radiant { &def.radiant } else { &def.base };
    let cost = match def.cost {
        crate::wire::CardCost::Fixed(cost) => cost,
        crate::wire::CardCost::Embiggen { base, .. } => base,
        crate::wire::CardCost::X => 0,
    };
    let summoned = death.token_face.and_then(|face| face.stats_override);
    let stats = match summoned {
        Some(stats) => crate::layers::worn_summon_stats(def, death.radiant, stats),
        None => AttackHealth {
            attack: face.attack.unwrap_or(0),
            health: face.health.unwrap_or(0),
        },
    };
    (stats.attack + stats.health, cost)
}

/// R5865310: `player`'s deaths this game that can come back as Units.
pub fn dead_unit_pool(
    state: &crate::state::GameState,
    player: PlayerId,
) -> Vec<crate::recursion_log::DeathRecord> {
    crate::recursion_log::deaths_this_game(state, player)
        .into_iter()
        .filter(|death| find_def(Some(state), &death.def_id).is_some_and(|def| def.type_ == CardType::Unit))
        .collect()
}

/// R5865310 (VG #81.5 Mimicked Bloodreaver): "Fill your board (front spaces only) with random friendly Units
/// that died this game": one death of the controller's (the recursion log's, R4589000) per open unit zone, left
/// to right, each death used once, on the face it died with; `strongest` takes them strongest first. Tokens
/// come back as any death does; no deaths or no room: nothing (R129).
pub fn summon_from_deaths(args: SummonFromDeathsArgs) -> Effect {
    Effect::new("summonFromDeaths", move |ctx| {
        let player = ctx.controller;
        let mut pool = dead_unit_pool(ctx.state, player);
        if args.strongest == Some(true) {
            // A stable sort: among equals, the earlier death first.
            let state: &crate::state::GameState = ctx.state;
            pool.sort_by_key(|death| std::cmp::Reverse(strength_of(state, death)));
        }
        for slot in fill_board_zones(ctx.state, player) {
            if pool.is_empty() {
                return;
            }
            let index = if args.strongest == Some(true) {
                0
            } else {
                let indices: Vec<usize> = (0..pool.len()).collect();
                ctx.rng.pick(&indices).copied().unwrap_or(0)
            };
            let death = pool.remove(index);
            let at = SummonPlacement {
                lane: Some(slot.lane),
                radiant: death.radiant.then_some(true),
                stats_override: death.token_face.and_then(|face| face.stats_override),
                armor_override: death.token_face.and_then(|face| face.armor_override),
                ..Default::default()
            };
            let Some(summoned) = summon_fresh(ctx, &death.def_id, player, &at) else {
                continue;
            };
            if let Some(buff) = args.buff
                && let Some(live) = crate::state::find_instance_mut(ctx.state, &summoned.id)
            {
                live.buffs.attack += buff.attack;
                live.buffs.health += buff.health;
            }
        }
    })
}
