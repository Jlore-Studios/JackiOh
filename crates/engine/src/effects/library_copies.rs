//! T-AI-3 Hallucination's verb (SPEC §8.7 row T-AI-3; R57, R60, R129, R385): copies of `count` random
//! distinct cards of a deck into the caster's hand, each R57's copy (R386; no Brittle count or cost rider),
//! the source staying. A copy reaching the hand gets Brittle `brittle` (B3.3), a burned one not (§2.4, R586).
//!
//! R586: hand order is draw order, hiding the deck's (§9.1); a deck of at most `count` gives one each by
//! definition id (R129). The opponent sees `addedToHand` under the sentinel (R97).

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::draw::{AddToHandOutcome, add_to_hand};
use crate::effects::brittle::give_brittle;
use crate::effects::stamp::{numbers_of, print_on_copy};
use crate::effects::targets::{PlayerSpec, player_of};
use crate::prelude::json_as;
use crate::script::Effect;
use crate::state::{CardInstance, new_instance};
use crate::wire::Zone;

/// `addLibraryCopies`'s arguments: whose deck, how many, the Brittle given.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct AddLibraryCopiesArgs {
    pub of: PlayerSpec,
    pub count: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brittle: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_mod: Option<i32>,
}

pub fn add_library_copies(args: AddLibraryCopiesArgs) -> Effect {
    Effect::new("addLibraryCopies", move |ctx| {
        let whose = player_of(ctx, args.of);
        let count = args.count.max(0);
        let library = ctx.sink.state.players[whose].library.clone();
        let picked: Vec<CardInstance> = if library.len() <= count as usize {
            // R586, R129: all cards, no draw, stable-sorted by definition id.
            let mut sorted = library;
            sorted.sort_by(|a, b| a.def_id.cmp(&b.def_id));
            sorted
        } else {
            ctx.sink
                .rng
                .shuffle(&library)
                .into_iter()
                .take(count as usize)
                .collect()
        };
        let controller = ctx.controller;
        for source in &picked {
            let mut copy = new_instance(
                &mut *ctx.state,
                &source.def_id,
                controller,
                Zone::Hand { player: controller },
            );
            copy.radiant = source.radiant;
            // ME-CN, R1300: a copy of a Chinese card is Chinese.
            copy.chinese = source.chinese;
            // MD-B15, R923: granted tags carry over.
            copy.granted_tags = source.granted_tags.clone();
            if let Some(stats) = source.stats_override {
                copy.stats_override = Some(stats);
            }
            if let Some(tuning) = source.tuning.clone() {
                copy.tuning = Some(tuning);
            }
            // R8973000: and the numbers printed on it.
            print_on_copy(ctx.state, &mut copy, numbers_of(source));
            crate::generators::record_generator(ctx, &copy);
            if let Some(cost_mod) = args.cost_mod {
                copy.cost_mod += cost_mod;
            }
            let landed = add_to_hand(ctx, &mut copy);
            if matches!(landed, AddToHandOutcome::Hand)
                && let Some(brittle) = args.brittle
            {
                let effect = give_brittle(json_as(json!({ "instanceId": copy.id, "n": brittle })));
                (effect.apply)(ctx);
            }
        }
    })
}
