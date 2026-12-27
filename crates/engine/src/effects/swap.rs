//! Swap (§6.3, R73): Pocket Chaos (#87) exchanges health, the board or the libraries.
//!
//! - Health: not damage, heal or loss (R18); only `swapped` (§10.3).
//! - Board: no card leaves the field, so R78 never runs (R14). The new `controller` is an entry (R171):
//!   `summonedTurn`, a fresh exertion; `owner` stays (R12). Locks stay with zones (R73, §3.2); a Locked zone
//!   takes the card (R5380000). Face-down stays: `view_for` keys on `controller`, not `faceUp` (R33).

use serde::{Deserialize, Serialize};

use crate::combat::enter_new_side;
use crate::own_library::hide_from_owner;
use crate::script::{Effect, EffectContext};
use crate::state::{CardInstance, GameState};
use crate::wire::{GameEvent, PlayerId, Zone, opponent_of};
use crate::zones::{
    BOTH_ROWS, PlaceOnFieldOptions, RemoveFromFieldOptions, ZoneSlot, carried_at, is_empty, is_reserved,
    place_on_field, place_standing_on_field, remove_from_field, slots_of, zone_contents,
};

use super::choose::chosen_options;
use super::move_::bounce_card;

/// The `swapped` event's `what` (§10.3).
pub use crate::wire::SwapWhat;

const SWAP_WHATS: &[SwapWhat] = &[SwapWhat::Health, SwapWhat::Board, SwapWhat::Library];

/// One zone's cards and their destination.
struct SwapEntry {
    to: ZoneSlot,
    cards: Vec<CardInstance>,
    /// R446: a carried Unit goes back on its carrier; all else lands where it lay (R1081000).
    carried: Option<String>,
}

/// Top first; a Stack pile's dormant cards too (§3.2).
fn contents_of(state: &GameState, slot: &ZoneSlot) -> Vec<CardInstance> {
    // B5 E21, R446: piles and carried Units travel whole.
    zone_contents(state, slot)
}

/// R73: same row and lane, other side.
fn mirror_of(slot: &ZoneSlot) -> ZoneSlot {
    ZoneSlot {
        player: opponent_of(slot.player),
        row: slot.row,
        lane: slot.lane,
    }
}

/// R5380000 (over R88, as R831000): a Lock refuses only plays (R688); a zone reserved for a Reborn unit (R64)
/// bounces (R88).
fn can_accept(state: &GameState, slot: &ZoneSlot) -> bool {
    // R3554002: a void slot bounces rather than panics; R9699001: so does one a big Unit's span now fills.
    !is_reserved(state, slot)
        && !crate::geometry::is_void(state, *slot)
        && crate::giga::covering(state, *slot).is_none()
}

/// Bottom up, so the same card stays on top (§3.2).
fn place_contents(state: &mut GameState, cards: &[CardInstance], carried: Option<&str>, to: &ZoneSlot) {
    for (placed, card) in cards.iter().rev().enumerate() {
        // Swapped zones were emptied: a refusal is a broken invariant.
        let options = PlaceOnFieldOptions {
            stack: Some(placed > 0),
        };
        let landed = if carried == Some(card.id.as_str()) {
            place_on_field(state, &mut card.clone(), to, options)
        } else {
            place_standing_on_field(state, &mut card.clone(), to, options)
        };
        if !landed {
            panic!(
                "swap could not place {} in {} {} {}",
                card.id, to.player, to.row, to.lane
            );
        }
    }
}

/// R88's bounce, as §6.3 Bounce's (R747): a full hand burns (§2.4, R4); a unit token ceases (R11).
fn bounce_home(ctx: &mut EffectContext<'_>, card: &CardInstance) {
    bounce_card(ctx, card);
}

/// R73 health: armor stays. #936 B18: in Duos the heroes' own HP; nothing if either is spent.
fn swap_health_now(ctx: &mut EffectContext<'_>) {
    let me = ctx.controller;
    let them = opponent_of(me);
    if !crate::duos_life::heroes_swap_health(&mut *ctx.state, me, them) {
        return;
    }
    ctx.events.push(GameEvent::Swapped {
        what: SwapWhat::Health,
    });
}

/// R73 board: all read before any placed. Events (§10.3): `swapped`, then `controlChanged` per card in R68's
/// order.
fn swap_board_now(ctx: &mut EffectContext<'_>) {
    let sides: [PlayerId; 2] = [ctx.controller, opponent_of(ctx.controller)];

    let mut entries: Vec<SwapEntry> = Vec::new();
    for player in sides {
        for row in BOTH_ROWS {
            for from in slots_of(player, row) {
                let cards = contents_of(ctx.state, &from);
                if cards.is_empty() {
                    continue;
                }
                let carried = carried_at(ctx.state, from).map(|unit| unit.id.clone());
                entries.push(SwapEntry {
                    to: mirror_of(&from),
                    cards,
                    carried,
                });
            }
        }
    }

    ctx.events.push(GameEvent::Swapped {
        what: SwapWhat::Board,
    });

    for entry in &entries {
        for card in &entry.cards {
            remove_from_field(
                &mut *ctx.state,
                card,
                RemoveFromFieldOptions {
                    with_pile: Some(true),
                },
            );
        }
    }

    for entry in &entries {
        if !can_accept(ctx.state, &entry.to) {
            for card in &entry.cards {
                bounce_home(ctx, card);
            }
            continue;
        }
        // R3546003, R9699001: a GIGA or a wide Unit swaps whole or bounces, before `place_contents` panics.
        let room = |slot: ZoneSlot| can_accept(ctx.state, &slot) && is_empty(ctx.state, slot);
        let top = entry.cards.first();
        if (top.is_some_and(crate::giga::is_giga) && !crate::giga::fits(entry.to, room))
            || (top.is_some_and(crate::giga::is_wide) && !crate::giga::wide_fits(entry.to, room))
        {
            for card in &entry.cards {
                bounce_home(ctx, card);
            }
            continue;
        }

        let before: Vec<PlayerId> = entry.cards.iter().map(|card| card.controller).collect();
        place_contents(&mut *ctx.state, &entry.cards, entry.carried.as_deref(), &entry.to);

        // R73: each landed card, dormant too, changed controller and entered.
        for (at, card) in entry.cards.iter().enumerate() {
            let landed = crate::zones::live_or(ctx.state, card);
            let from = before.get(at).copied().unwrap_or(card.owner);
            enter_new_side(ctx, &landed, from);
            ctx.events.push(GameEvent::ControlChanged {
                instance_id: card.id.clone(),
                controller: entry.to.player,
                row: entry.to.row,
                lane: entry.to.lane,
                former_id: None,
                how: None,
            });
        }
    }
}

/// R12's exception: a swapped library card becomes its holder's (R78).
fn claim_library(kept: bool, cards: &mut [CardInstance], player: PlayerId) {
    for card in cards {
        crate::origin::note_origin(kept, card);
        card.owner = player;
        card.controller = player;
        card.zone = Zone::Library { player };
        // R312: the new owner was never shown it; the old one's view is not theirs.
        hide_from_owner(card);
    }
}

/// R73 library: piles swap directly, since `move_to_zone` routes to the owner's pile (R12); nothing leaves,
/// so no R11 (#75).
fn swap_library_now(ctx: &mut EffectContext<'_>) {
    let mine = ctx.controller;
    let theirs = opponent_of(mine);

    let was_mine = std::mem::take(&mut ctx.state.players[mine].library);
    let was_theirs = std::mem::take(&mut ctx.state.players[theirs].library);
    ctx.state.players[mine].library = was_theirs;
    ctx.state.players[theirs].library = was_mine;

    // R4592002: starting origins, read before the owner changes.
    let kept = crate::recursion_log::kept(ctx.state);
    claim_library(kept, &mut ctx.state.players[mine].library, mine);
    claim_library(kept, &mut ctx.state.players[theirs].library, theirs);

    // §2.4: fatigue is the player's; `fatigueCount` stays.
    ctx.events.push(GameEvent::Swapped {
        what: SwapWhat::Library,
    });
}

/// §6.3 Choose one: from `ctx.targets` or `ctx.modes` (§10.6, R81).
fn chosen_what(ctx: &EffectContext<'_>) -> Option<SwapWhat> {
    for option in chosen_options(ctx) {
        if let Some(what) = SWAP_WHATS.iter().find(|candidate| candidate.as_str() == option) {
            return Some(*what);
        }
    }
    None
}

/// `swap`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SwapArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub what: Option<SwapWhat>,
}

/// §6.3 Swap (#87). With no `what`, the Choose one answer (CLAUDE.md rule 5); naming none fizzles.
pub fn swap(args: SwapArgs) -> Effect {
    Effect::new("swap", move |ctx| {
        let Some(what) = args.what.or_else(|| chosen_what(ctx)) else {
            return;
        };
        match what {
            SwapWhat::Health => swap_health_now(ctx),
            SwapWhat::Board => swap_board_now(ctx),
            SwapWhat::Library => swap_library_now(ctx),
        }
    })
}

/// R73: libraries swap whole, owners with them (R12).
pub fn swap_library() -> Effect {
    Effect::new("swapLibrary", swap_library_now)
}

/// `swapHands`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SwapHandsArgs {
    /// R4586008: extra `costMod` on the cards the controller takes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_mod: Option<i32>,
    /// R5238013: at the end of the swapper's turn (or next), cards still in their new hand go back, a taken
    /// one returning its `costMod`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until_end_of_turn: Option<bool>,
}

/// R5238013: the engine-run hook of an `untilEndOfTurn` return (`effects::delay::run_engine_delayed`).
pub const DELAYED_SWAP_BACK_HOOK: &str = "@delayedSwapBack";
/// R5238013: `data` key: `[instanceId, seat]` per card, its seat before, in hand order, swapper's first.
pub const SWAP_BACK_FROM_KEY: &str = "from";
/// R5238013: `data` key for the `costMod` to give back.
pub const SWAP_BACK_COST_KEY: &str = "costMod";

/// R5238013: a delayed entry due at the end of `mine`'s turn, watching each card's stay in its new hand
/// (`DelayedEffect.handWatch`, R1140). No mark.
fn schedule_swap_back(
    ctx: &mut EffectContext<'_>,
    mine: PlayerId,
    was_mine: &[CardInstance],
    was_theirs: &[CardInstance],
    cost_mod: Option<i32>,
) {
    let theirs = opponent_of(mine);
    let mut from: Vec<serde_json::Value> = Vec::new();
    let mut ids: Vec<String> = Vec::new();
    for (seat, cards) in [(mine, was_mine), (theirs, was_theirs)] {
        for card in cards {
            from.push(serde_json::Value::Array(vec![
                serde_json::Value::String(card.id.clone()),
                serde_json::Value::String(seat.as_str().to_string()),
            ]));
            ids.push(card.id.clone());
        }
    }
    if ids.is_empty() {
        return;
    }
    let mut data: indexmap::IndexMap<String, serde_json::Value> = indexmap::IndexMap::new();
    data.insert(SWAP_BACK_FROM_KEY.to_string(), serde_json::Value::Array(from));
    if let Some(discount) = cost_mod {
        data.insert(SWAP_BACK_COST_KEY.to_string(), serde_json::Value::from(discount));
    }
    let def_id = ctx
        .def_id
        .clone()
        .or_else(|| ctx.self_.as_ref().map(|card| card.def_id.clone()))
        .unwrap_or_default();
    let resume = crate::state::Resume {
        def_id,
        hook: DELAYED_SWAP_BACK_HOOK.to_string(),
        step: "back".to_string(),
        radiant: ctx.radiant,
        instance_id: None,
        data,
    };
    let at = crate::state::DelayedAt {
        phase: crate::wire::Phase::End,
        player: mine,
    };
    let entry = crate::modifiers::schedule_delayed(ctx, mine, at, resume, None, None);
    if let Some(stored) = ctx.state.delayed.iter_mut().find(|due| due.id == entry.id) {
        stored.hand_watch = Some(ids);
    }
}

/// R5238013: each still-watched card goes back (`ownership::change_owner`, then the move) to its old hand's
/// right end, in order, uncapped; a taken card returns the `costMod`.
pub(crate) fn swap_back(ctx: &mut EffectContext<'_>, effect: &crate::state::DelayedEffect) {
    let watched: Vec<String> = effect.hand_watch.clone().unwrap_or_default();
    let swapper = effect.owner;
    let discount = effect
        .resume
        .data
        .get(SWAP_BACK_COST_KEY)
        .and_then(serde_json::Value::as_i64)
        .map(|discount| i32::try_from(discount).unwrap_or(0));
    let from: Vec<(String, PlayerId)> = effect
        .resume
        .data
        .get(SWAP_BACK_FROM_KEY)
        .and_then(serde_json::Value::as_array)
        .map(|pairs| {
            pairs
                .iter()
                .filter_map(|pair| {
                    let pair = pair.as_array()?;
                    let id = pair.first()?.as_str()?;
                    let seat = pair.get(1)?.as_str()?;
                    let seat = crate::wire::PLAYER_IDS
                        .into_iter()
                        .find(|player| player.as_str() == seat)?;
                    Some((id.to_string(), seat))
                })
                .collect()
        })
        .unwrap_or_default();
    for (id, origin) in from {
        if !watched.contains(&id) {
            continue;
        }
        let Some(card) = crate::state::find_instance(ctx.state, &id).cloned() else {
            continue;
        };
        let Zone::Hand { player: holder } = card.zone else {
            continue;
        };
        if holder == origin {
            continue;
        }
        crate::ownership::change_owner(&mut ctx.sink, &card, origin);
        let mut card = card;
        crate::zones::remove_from_any_zone(ctx.state, &mut card);
        crate::zones::end_play_choices(&mut card);
        card.zone = Zone::Hand { player: origin };
        if origin != swapper
            && let Some(discount) = discount
        {
            card.cost_mod -= discount;
        }
        ctx.state.players[origin].hand.push(card);
    }
}

/// R4586008 (Infinite Assault #48 Ego Death): the hands change holders at once (`ownership::change_owner`,
/// R466), then taken cards carry `costMod`. No cap burns (§2.4's is a draw's), no `entersHand`.
pub fn swap_hands(args: SwapHandsArgs) -> Effect {
    Effect::new("swapHands", move |ctx| {
        let mine = ctx.controller;
        let theirs = opponent_of(mine);
        let was_mine: Vec<CardInstance> = ctx.state.players[mine].hand.clone();
        let was_theirs: Vec<CardInstance> = ctx.state.players[theirs].hand.clone();
        for card in was_mine.iter().chain(was_theirs.iter()) {
            let thief = if card.owner == mine { theirs } else { mine };
            crate::ownership::change_owner(&mut ctx.sink, card, thief);
        }
        let mut mine_hand = std::mem::take(&mut ctx.state.players[mine].hand);
        let mut theirs_hand = std::mem::take(&mut ctx.state.players[theirs].hand);
        // R5865401, R1140: every swapped card is taken into a new hand, so its Mighty stay ends, as any
        // other steal's does (`take_into_hand` clears it through `remove_from_any_zone`).
        for card in mine_hand.iter_mut().chain(theirs_hand.iter_mut()) {
            crate::heroic::end_hand_stay(card);
            // R226: nor is one swapped away mid-play still played.
            crate::zones::end_play_choices(card);
        }
        std::mem::swap(&mut mine_hand, &mut theirs_hand);
        ctx.state.players[mine].hand = mine_hand;
        ctx.state.players[theirs].hand = theirs_hand;
        // R7599000: no card is seen where it now sits.
        crate::revealed_hand::forget_both(ctx.state);
        for player in [mine, theirs] {
            for card in ctx.state.players[player].hand.clone() {
                if let Some(live) = crate::state::find_instance_mut(ctx.sink.state, &card.id) {
                    live.zone = Zone::Hand { player };
                }
            }
        }
        if let Some(discount) = args.cost_mod {
            for card in ctx.state.players[mine].hand.clone() {
                if let Some(live) = crate::state::find_instance_mut(ctx.sink.state, &card.id) {
                    live.cost_mod += discount;
                }
            }
        }
        // R5238013: the return.
        if args.until_end_of_turn == Some(true) {
            schedule_swap_back(ctx, mine, &was_mine, &was_theirs, args.cost_mod);
        }
    })
}
