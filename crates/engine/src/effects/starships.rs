//! Starships a card makes and launches (SPEC §6.3 Launch; R3539000–R3539004): S+ #80 The Last Voyage, S+ #155
//! The Far Vagabond and S+ #157 Phantom Shipyard.

use serde::{Deserialize, Serialize};

use crate::config::DORMANT_STARSHIP_DEF_ID;
use crate::effects::summon::{SummonPlacement, summon_fresh, summon_fresh_standing};
use crate::effects::targets::{PlayerSpec, player_of};
use crate::script::{Effect, EffectContext};
use crate::state::find_instance_mut;
use crate::wire::{PlayerId, Row, Zone};
use crate::zones::{ZoneSlot, exile_to_pile, takes_move};

/// One Starship `summon_starships` may make: its hull and pieces, oldest first.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct StarshipBlueprint {
    pub def_id: String,
    pub pieces: Vec<String>,
}

/// `summonStarships`' arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SummonStarshipsArgs {
    pub blueprints: Vec<StarshipBlueprint>,
    /// How many; fewer when zones run out.
    pub count: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
    /// R3539000: each one's hand-launch price, on its memory; absent is `launch_cost`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub price: Option<i32>,
}

/// Into `slot`, standing in a backrow zone (R1081000) or the unit zone; `None` if it fizzles.
fn summon_hull(
    ctx: &mut EffectContext<'_>,
    def_id: &str,
    player: PlayerId,
    slot: ZoneSlot,
    radiant: Option<bool>,
    source_id: Option<String>,
) -> Option<String> {
    let at = SummonPlacement {
        lane: Some(slot.lane),
        radiant,
        source_id,
        ..SummonPlacement::default()
    };
    let made = if slot.row == Row::Backrow {
        summon_fresh_standing(ctx, def_id, player, &at)
    } else {
        summon_fresh(ctx, def_id, player, &at)
    };
    made.map(|card| card.id.clone())
}

/// R3539001: `count` Dormant hulls holding their blueprints' pieces, each into `open_starship_zone`
/// (R5380001), the rest dropped when zones run out. A shuffled round, so none repeats until all are out; no
/// blueprint or zone draws nothing (R129). No Cry (R1).
pub fn summon_starships(args: SummonStarshipsArgs) -> Effect {
    Effect::new("summonStarships", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let radiant = args.radiant;
        let source_id = ctx.self_.as_ref().map(|me| me.id.clone());
        let len = args.blueprints.len();
        if len == 0 {
            return;
        }
        let mut order: Vec<usize> = Vec::new();
        for _ in 0..args.count.max(0) {
            let Some(slot) = crate::starship::open_starship_zone(ctx.sink.state, player) else {
                break;
            };
            if order.is_empty() {
                order = ctx.sink.rng.shuffle(&(0..len).collect::<Vec<_>>());
            }
            let next = order.pop().unwrap_or(0);
            let blueprint = &args.blueprints[next];
            let Some(id) = summon_hull(ctx, &blueprint.def_id, player, slot, radiant, source_id.clone())
            else {
                continue;
            };
            if let Some(live) = find_instance_mut(ctx.sink.state, &id)
                && let Some(memory) = live.starship.as_mut()
            {
                memory.price = args.price;
            }
            // R5344000: the hull is this summon's, so an Immutable piece refuses none after it.
            for piece in &blueprint.pieces {
                crate::starship::fuse_fresh_piece_into(
                    &mut ctx.sink,
                    &id,
                    piece,
                    radiant == Some(true),
                    true,
                );
            }
        }
    })
}

/// `launchRandomStarship`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct LaunchRandomStarshipArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    /// The hull definitions to pick from (`hull_def_of`).
    pub hulls: Vec<String>,
    /// R6216004: only the weakest of them, by `starship::held_mana`, the pick random among those tied.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weakest: Option<bool>,
}

/// R3539002: launch a random Dormant Starship of `player`'s whose hull is in `hulls`, free (R1852006); a
/// buried one stays (R1839003); none draws nothing (R129). R6216004: with `weakest`, a random one of the
/// weakest.
pub fn launch_random_starship(args: LaunchRandomStarshipArgs) -> Effect {
    Effect::new("launchRandomStarship", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let state = &*ctx.sink.state;
        let ships: Vec<&crate::state::CardInstance> = crate::starship::dormant_starships_of(state, player)
            .into_iter()
            .filter(|card| !crate::zones::is_buried(state, card))
            .filter(|card| {
                args.hulls
                    .contains(&crate::starship::hull_def_of(state, &card.def_id))
            })
            .collect();
        let least = ships
            .iter()
            .map(|card| crate::starship::held_mana(state, card))
            .min();
        let ids: Vec<String> = ships
            .into_iter()
            .filter(|card| {
                args.weakest != Some(true) || Some(crate::starship::held_mana(state, card)) == least
            })
            .map(|card| card.id.clone())
            .collect();
        let Some(picked) = ctx.sink.rng.pick(&ids) else {
            return;
        };
        let id = picked.clone();
        crate::slumber::awaken_card(&mut ctx.sink, &id);
    })
}

/// R3539004: exile the shipyard and launch as a Starship of its fused pieces, oldest first, into its zone if
/// still empty, Locked or not (R5380001), else `open_starship_zone`. Free (R1852006).
pub fn launch_as_starship() -> Effect {
    Effect::new("launchAsStarship", move |ctx| {
        let Some(this) = ctx.live_self().cloned() else {
            return;
        };
        if !crate::starship::is_dormant_starship(&this) {
            return;
        }
        let Zone::Field { player, row, lane } = this.zone.clone() else {
            return;
        };
        let pieces = this
            .starship
            .as_ref()
            .map(|memory| memory.pieces.clone())
            .unwrap_or_default();
        let source_id = ctx.self_.as_ref().map(|me| me.id.clone());
        let left = ZoneSlot { player, row, lane };
        exile_to_pile(ctx, this);
        // R5380001: a Locked zone (R688) yes; a reserved one or the hole no.
        let slot = if takes_move(ctx.sink.state, left) && !crate::geometry::in_hole(ctx.sink.state, left) {
            Some(left)
        } else {
            crate::starship::open_starship_zone(ctx.sink.state, player)
        };
        let Some(slot) = slot else {
            return;
        };
        let Some(id) = summon_hull(ctx, DORMANT_STARSHIP_DEF_ID, player, slot, None, source_id) else {
            return;
        };
        // R5344000: the hull is this launch's, so it takes every piece, an Immutable first included.
        for piece in &pieces {
            crate::starship::fuse_fresh_piece_into(
                &mut ctx.sink,
                &id,
                &piece.def_id,
                piece.radiant == Some(true),
                true,
            );
        }
        crate::slumber::awaken_card(&mut ctx.sink, &id);
    })
}
