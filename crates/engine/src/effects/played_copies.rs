//! `summonPlayedCopies` (R4594009; IA #229, #230): copies of Units the opponent played.
//!
//! The pool: the recursion log's Units (`recursion_log::units_played_by`, R4589000) with a definition
//! (`find_def`). With `fill`, one `pick_generated_unique` per `fill_board_zones` slot, distinct and balanced
//! (R4594009); else one pick `copies` times. No pool or no room: no draw (R129). R6510001: `unique` draws the
//! fill without replacement, each played Unit once at most, and `stats` sets each copy's base stats.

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
    /// R6510001: with `fill`, each played Unit is drawn once at most, so a short pool leaves zones open.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unique: Option<bool>,
    /// R6510001: each copy's base stats (`SummonPlacement.stats_override`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stats: Option<AttackHealth>,
}

fn played_unit_pool(state: &crate::state::GameState, opponent: PlayerId) -> Vec<CardDef> {
    crate::recursion_log::units_played_by(state, opponent)
        .iter()
        .filter_map(|def_id| find_def(Some(state), def_id))
        .filter(|def| def.type_ == CardType::Unit)
        .cloned()
        .collect()
}

/// R4594009: new copies of the opponent's played Units on the controller's board (Radiant if `radiant`).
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
                    // R6510001: without replacement; an empty pool ends the fill.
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
