//! Shuffle random catalog cards into a library (§6.3, §5.1; Classic+ #40, E39): `count` picks (repeats
//! allowed, R60; not the running card, R387), each made Radiant and enchanted first; R80 caps; an empty pool
//! draws nothing (R129).

use serde::{Deserialize, Serialize};

use crate::catalog::{CatalogQueryArgs, excluding_def_id, pick_generated_unique, query_whole};
use crate::draw::shuffle_into_library;
use crate::effects::targets::{PlayerSpec, player_of};
use crate::script::Effect;
use crate::state::new_instance;
use crate::wire::{Enchantment, Zone};

/// `shuffleRandomFromCatalog`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ShuffleRandomFromCatalogArgs {
    pub query: CatalogQueryArgs,
    pub count: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enchantments: Option<Vec<Enchantment>>,
}

pub fn shuffle_random_from_catalog(args: ShuffleRandomFromCatalogArgs) -> Effect {
    Effect::new("shuffleRandomFromCatalog", move |ctx| {
        let own = ctx
            .self_
            .as_ref()
            .map(|me| me.def_id.clone())
            .or_else(|| ctx.def_id.clone());
        // R6369000: every set's, the pick preferring the format.
        let pool = query_whole(&excluding_def_id(Some(&*ctx.state), &args.query, own.as_deref()));
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let mut at = 0;
        while at < args.count && !pool.is_empty() {
            // R673: may be Glitch. R3563000: through the run's tally, unique while `UNIQUE_RANDOM_DRAWS`
            // holds.
            let Some(def_id) =
                pick_generated_unique(ctx.sink.rng, &pool, Some(&*ctx.sink.state), &mut ctx.draw_tally)
                    .map(|def| def.id.clone())
            else {
                return;
            };
            let mut card = new_instance(&mut *ctx.state, &def_id, player, Zone::Library { player });
            if args.radiant == Some(true) {
                card.radiant = true;
            }
            for enchantment in args.enchantments.iter().flatten() {
                crate::enchantments::add_enchantment(&mut card, enchantment);
            }
            crate::generators::record_generator(ctx, &card);
            shuffle_into_library(ctx, &mut card, false, None);
            crate::generators::credit_creator(ctx, &card.id);
            at += 1;
        }
    })
}
