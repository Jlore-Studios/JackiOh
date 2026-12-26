//! Stinkyscape's Resources (R1840000–R1840006; R2250000, R2250001): verbs over Resources and Credits fronting
//! `crate::resources`, and `add_market_lot` (`crate::marketplace`).

use serde::{Deserialize, Serialize};

use crate::effects::targets::{PlayerSpec, player_of};
use crate::marketplace::add_fixed_market_lot;
use crate::resources::{add_market_credits, gain_resource, is_resource_card};
use crate::script::Effect;

/// R1855002: memory key of a rider naming the card's own Resource pool (definition ids), replacing its
/// text's.
pub const RESOURCE_POOL_KEY: &str = "resourcePool";

/// `gainResources`' argument (hand default the controller's, pool every Resource); `fill` gains up to the
/// hand's room, ignoring `count`; `repeats` lets one gain roll the same Resource twice (R7203011).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct GainResourcesArgs {
    #[serde(default)]
    pub count: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pool: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeats: Option<bool>,
}

/// R1840002, R2250000: each Resource rolled as it is added: a full hand burns (R4), the next still rolls. A
/// pool with no Resource draws nothing.
pub fn gain_resources(args: GainResourcesArgs) -> Effect {
    gain_resources_with(args, false)
}

/// R5382003 (Stinkyscape #64 to #66): `gain_resources` with each roll Lucky (`query::lucky_on`), keeping the
/// rarest.
pub fn gain_lucky_resources(args: GainResourcesArgs) -> Effect {
    gain_resources_with(args, true)
}

fn gain_resources_with(args: GainResourcesArgs, lucky: bool) -> Effect {
    Effect::new("gainResources", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let count = if args.fill == Some(true) {
            crate::query::room_in(ctx.sink.state, player, crate::zones::OffFieldZone::Hand)
        } else {
            args.count
        };
        let radiant = args.radiant == Some(true);
        // R1855002: a preset card's rider names its own pool.
        let pool: Option<Vec<String>> = ctx
            .self_
            .as_ref()
            .and_then(|card| card.memory.get(RESOURCE_POOL_KEY))
            .and_then(|value| serde_json::from_value(value.clone()).ok())
            .or_else(|| args.pool.clone());
        // R5382003: read once as the gain begins.
        let lucky = if lucky {
            ctx.self_
                .as_ref()
                .map_or(0, |card| crate::query::lucky_on(&*ctx.sink.state, card))
        } else {
            0
        };
        let repeats = args.repeats == Some(true);
        for _ in 0..count.max(0) {
            let sink = &mut ctx.sink;
            // R3563000: through the run's tally, unique while `UNIQUE_RANDOM_DRAWS` holds; R7203011: a gain
            // that repeats rolls each against an empty tally.
            let mut fresh = crate::catalog::DrawTally::new();
            let tally = if repeats { &mut fresh } else { &mut ctx.draw_tally };
            let Some(def_id) =
                crate::resources::roll_resource_lucky(sink.state, sink.rng, pool.as_deref(), tally, lucky)
            else {
                return;
            };
            gain_resource(sink, player, &def_id, radiant);
        }
    })
}

/// `discardResource`'s argument: allowed definitions (any Resource when empty), hand default the
/// controller's.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct DiscardResourceArgs {
    #[serde(default)]
    pub def_ids: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
}

/// R1840004, R2250000: "Discard a Narcor": the longest-held match is discarded (`discarded`), paying its
/// Credits (R2250001). No prompt; no match, no discard.
pub fn discard_resource(args: DiscardResourceArgs) -> Effect {
    Effect::new("discardResource", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let state = &*ctx.sink.state;
        let Some(card) = state.players[player]
            .hand
            .iter()
            .find(|card| {
                is_resource_card(state, card)
                    && (args.def_ids.is_empty()
                        || args
                            .def_ids
                            .iter()
                            .any(|id| crate::catalog::is_card(&card.def_id, id)))
            })
            .cloned()
        else {
            return;
        };
        crate::effects::move_::discard_from_hand(&mut ctx.sink, &card);
    })
}

/// `gainMarketCredits`' argument (default the controller's).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct GainMarketCreditsArgs {
    pub amount: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
}

/// R1840005: "Gain N Credits". 0 or less does nothing.
pub fn gain_market_credits(args: GainMarketCreditsArgs) -> Effect {
    Effect::new("gainMarketCredits", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        add_market_credits(&mut ctx.sink, player, args.amount);
    })
}

/// `addMarketLot`'s argument (default the controller's).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct AddMarketLotArgs {
    pub pool: Vec<String>,
    pub price: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
}

/// R1853005: a permanent lot: one card of `pool`, drawn as added, offered to its player alone at a fixed
/// `price` in Credits, a copy a cycle. Opens the Marketplace.
pub fn add_market_lot(args: AddMarketLotArgs) -> Effect {
    Effect::new("addMarketLot", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        add_fixed_market_lot(&mut ctx.sink, player, &args.pool, args.price);
    })
}

/// `addMarketSet`'s argument: the set, and whose Marketplace (default the controller's; `bothPlayers` both).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct AddMarketSetArgs {
    pub set: crate::wire::SetName,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub both_players: Option<bool>,
}

/// R7769004 (VG #172 Crystal Miner): "The Marketplace now contains <set> cards": the set joins the player's
/// (or both players') Marketplace for the rest of the game, from its next roll. Opens nothing.
pub fn add_market_set(args: AddMarketSetArgs) -> Effect {
    Effect::new("addMarketSet", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        crate::market_auras::add_market_set(ctx.sink.state, player, args.set);
        if args.both_players == Some(true) {
            crate::market_auras::add_market_set(ctx.sink.state, crate::wire::opponent_of(player), args.set);
        }
    })
}

/// `rerollMarket`'s argument: whose offers (default the controller's; `bothPlayers` both).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct RerollMarketArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub both_players: Option<bool>,
}

/// R7769003: reroll an open Marketplace's offers now, as a turn start does (R2250002): the player's (or both
/// players') rolled offers go and new ones come under the shape in force; fixed lots stay. Nothing while
/// closed, and no quote moves.
pub fn reroll_market(args: RerollMarketArgs) -> Effect {
    Effect::new("rerollMarket", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        crate::marketplace::reroll_offers_now(&mut ctx.sink, player);
        if args.both_players == Some(true) {
            crate::marketplace::reroll_offers_now(&mut ctx.sink, crate::wire::opponent_of(player));
        }
    })
}
