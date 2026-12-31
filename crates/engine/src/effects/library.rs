//! Library exiles by position, random or bottom (§6.3 Exile; #34, #40, #42, #65), and a whole library to the
//! graveyard (R3951001). `library[0]` is the TOP; the BOTTOM is last (a test counting cards misses it
//! reversed).

use serde::{Deserialize, Serialize};

use crate::draw::put_into_library;
use crate::effects::targets::{PlayerSpec, player_of};
use crate::ownership::LibraryEnd;
use crate::script::{Effect, EngineSink};
use crate::state::{CardInstance, find_instance};
use crate::wire::{PLAYER_IDS, Selection};
use crate::zones::{OffFieldZone, exile_to_pile, move_to_zone, report_graveyard_landing};

/// `exileRandomFromLibrary`'s arguments: `count` defaults to 1, `player` to "self".
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ExileRandomFromLibraryArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
}

/// §6.3 Exile: `count` distinct random library cards (R60), or all; the loop walks `shuffle`'s copy. No
/// fatigue.
pub fn exile_random_from_library(args: ExileRandomFromLibraryArgs) -> Effect {
    Effect::new("exileRandomFromLibrary", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let count = args.count.unwrap_or(1).max(0);
        if count == 0 || ctx.state.players[player].library.is_empty() {
            return;
        }

        let picks = ctx.sink.rng.shuffle(&ctx.sink.state.players[player].library);
        for card in picks.iter().take(count as usize) {
            exile_to_pile(ctx, card.clone());
        }
    })
}

/// `exileBottomOfLibrary`'s arguments: `player` defaults to "self", `count` to 1.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ExileBottomOfLibraryArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<i32>,
}

/// §6.3 Exile: a library's bottom `count` cards; no draw, no fatigue (§2.4).
pub fn exile_bottom_of_library(args: ExileBottomOfLibraryArgs) -> Effect {
    Effect::new("exileBottomOfLibrary", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let count = args.count.unwrap_or(1).max(0);

        for _ in 0..count {
            let Some(card) = ctx.state.players[player].library.last().cloned() else {
                return;
            };
            exile_to_pile(ctx, card);
        }
    })
}

/// `discardLibrary`'s arguments: `player` defaults to "self".
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct DiscardLibraryArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    /// R5238007: only these, in library order; ids not in it skipped. Absent: all.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance_ids: Option<Vec<String>>,
}

/// `putOnLibraryBottom`'s arguments: none.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct PutOnLibraryBottomArgs {}

/// R4586005 (Infinite Assault #31): picked cards still in a library go to its bottom in pick order; no event,
/// as nobody reads a library (R177).
pub fn put_on_library_bottom(_args: PutOnLibraryBottomArgs) -> Effect {
    Effect::new("putOnLibraryBottom", move |ctx| {
        let ids: Vec<String> = ctx
            .targets
            .iter()
            .filter_map(|selection| match selection {
                Selection::Instance { instance_id } => Some(instance_id.clone()),
                _ => None,
            })
            .collect();
        for id in ids {
            for player in PLAYER_IDS {
                let Some(at) = ctx.state.players[player]
                    .library
                    .iter()
                    .position(|card| card.id == id)
                else {
                    continue;
                };
                let card = ctx.state.players[player].library.remove(at);
                ctx.state.players[player].library.push(card);
                break;
            }
        }
    })
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ReturnToLibraryTopArgs {}

/// JJ #33 Harbinger: the picked graveyard cards, the first picked on top.
pub fn return_to_library_top(_args: ReturnToLibraryTopArgs) -> Effect {
    Effect::new("returnToLibraryTop", move |ctx| {
        let graveyard = &ctx.state.players[ctx.controller].graveyard;
        let picked: Vec<CardInstance> = ctx
            .targets
            .iter()
            .filter_map(|selection| match selection {
                Selection::Instance { instance_id } => graveyard.iter().find(|card| card.id == *instance_id),
                _ => None,
            })
            .cloned()
            .collect();
        for card in picked.iter().rev() {
            let mut card = card.clone();
            put_into_library(&mut ctx.sink, &mut card, true, None, LibraryEnd::Top);
        }
    })
}

/// R3951001: "discard your deck" (Classic #28 Radiant): each card to the graveyard, top first, reported as it
/// lands (or where a replacement sends it, B5 E5; tokens cease, R11). Not a draw (no fatigue, §2.4) nor a
/// hand discard (no `discarded`, no guard R800).
pub fn discard_library(args: DiscardLibraryArgs) -> Effect {
    Effect::new("discardLibrary", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let mut pile: Vec<CardInstance> = ctx.state.players[player].library.clone();
        // R5238007: named cards only, in library order.
        if let Some(ids) = &args.instance_ids {
            pile.retain(|card| ids.contains(&card.id));
        }
        discard_from_library(ctx, pile);
    })
}

/// R3951001: `pile`'s cards from their library to the graveyard, in order, each reported as it lands.
pub(crate) fn discard_from_library(ctx: &mut EngineSink<'_>, pile: Vec<CardInstance>) {
    for mut card in pile {
        let moved = move_to_zone(ctx.state, &mut card, OffFieldZone::Graveyard, Default::default());
        let landed = find_instance(ctx.state, &card.id).cloned().unwrap_or(card);
        report_graveyard_landing(ctx, &landed, moved);
    }
}
