//! Board snapshots (docs/classic-sets.md B5 E29; SPEC §2.2, §10.1, §8.7 C+ #35; R419, R562, R563, R566) for
//! C+ #35 Rollback: plain data (§9.3, R383's homes) never in `view_for` (§10.8), renamed with a fresh id
//! (`state::rename_in_board_history`, R227).
//!
//! `restore_board`: R419's steps (R78, §2.4, R11, R747), its only events `rolledBack`, `bounced`/`burned`,
//! `controlChanged` for a card entering the side (R73) and `locked`/`unlocked`; a move along its own side
//! enters nothing (R171).

use indexmap::IndexSet;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::combat::enter_new_side;
use crate::config::BOARD_HISTORY_DEPTH;
use crate::effects::move_::bounce_card;
use crate::effects::radiant::{RadiantTarget, set_radiant};
use crate::preview::is_face_down;
use crate::script::{Effect, EffectContext, EngineSink};
use crate::state::{
    BoardSnapshot, CardInstance, GameState, HomeZone, SideSnapshot, find_instance, find_instance_mut,
    side_snapshot_instances,
};
use crate::wire::{GameEvent, PLAYER_IDS, PerPlayer, PlayerId, Row, RowFlags, Zone, ZoneName};
use crate::zones::{
    BOTH_ROWS, PlaceOnFieldOptions, RemoveFromFieldOptions, ZoneSlot, fresh_face_down_id, place_on_field,
    place_standing_on_field, release_home, remove_from_any_zone, remove_from_field, slots_of, zone_contents,
};

/// R419, §2.2: one side as plain data.
pub(crate) fn side_snapshot_of(state: &GameState, player: PlayerId) -> SideSnapshot {
    let held = &state.players[player];
    let homes: Vec<HomeZone> = state
        .homes
        .iter()
        .flatten()
        .filter(|home| home.zone.player == player)
        .cloned()
        .collect();
    SideSnapshot {
        units: held.units.clone(),
        backrow: held.backrow.clone(),
        locks: held.locks.clone(),
        backrow_piles: held.backrow_piles.clone(),
        carried: held.carried.clone(),
        homes: if homes.is_empty() { None } else { Some(homes) },
    }
}

/// R419, §2.2: before the mana refresh (R62).
pub fn record_board_snapshot(state: &mut GameState) {
    let snapshot = BoardSnapshot {
        turn: state.turn,
        sides: PerPlayer {
            p1: side_snapshot_of(state, PlayerId::P1),
            p2: side_snapshot_of(state, PlayerId::P2),
        },
    };
    let mut history = state.board_history.take().unwrap_or_default();
    history.push(snapshot);
    let depth = BOARD_HISTORY_DEPTH.max(0) as usize;
    if history.len() > depth {
        history.drain(..history.len() - depth);
    }
    state.board_history = Some(history);
}

/// R419, R562: player-turn (this turn − N)'s start, or the oldest held.
pub fn snapshot_for(state: &GameState, turns_ago: i32) -> Option<&BoardSnapshot> {
    state
        .board_history
        .iter()
        .flatten()
        .find(|snapshot| snapshot.turn >= state.turn - turns_ago)
}

/// In `zones::zone_contents`'s order.
fn snapshot_zone(side: &SideSnapshot, slot: &ZoneSlot) -> Vec<CardInstance> {
    let Ok(i) = usize::try_from(slot.lane - 1) else {
        return Vec::new();
    };
    if slot.row == Row::Units {
        return side.units.get(i).cloned().flatten().unwrap_or_default();
    }
    let mut out: Vec<CardInstance> = Vec::new();
    if let Some(carried) = side
        .carried
        .as_ref()
        .and_then(|carried| carried.get(i))
        .cloned()
        .flatten()
    {
        out.push(carried);
    }
    if let Some(top) = side.backrow.get(i).cloned().flatten() {
        out.push(top);
    }
    if let Some(beneath) = side.backrow_piles.as_ref().and_then(|piles| piles.get(i)) {
        out.extend(beneath.iter().cloned());
    }
    out
}

/// R446: a carried Unit goes back on its carrier; the zone's other cards where they lay (R1081000).
fn snapshot_carried<'a>(side: &'a SideSnapshot, slot: &ZoneSlot) -> Option<&'a CardInstance> {
    let i = usize::try_from(slot.lane - 1).ok()?;
    side.carried.as_ref()?.get(i)?.as_ref()
}

fn zones_of(player: PlayerId) -> Vec<ZoneSlot> {
    BOTH_ROWS.iter().flat_map(|row| slots_of(player, *row)).collect()
}

fn same_slot(a: &ZoneSlot, b: &ZoneSlot) -> bool {
    a.player == b.player && a.row == b.row && a.lane == b.lane
}

fn row_flags(locks: &RowFlags, row: Row) -> &Vec<bool> {
    match row {
        Row::Units => &locks.units,
        Row::Backrow => &locks.backrow,
    }
}

fn locked_at(locks: &RowFlags, slot: &ZoneSlot) -> bool {
    usize::try_from(slot.lane - 1)
        .ok()
        .and_then(|at| row_flags(locks, slot.row).get(at))
        .copied()
        == Some(true)
}

/// A held card's copy and its place just before.
#[derive(Clone, Debug)]
struct Placement {
    card: CardInstance,
    slot: ZoneSlot,
    live: Option<CardInstance>,
    from: Option<PlayerId>,
    was_face_down: bool,
    /// R1081000: not on a carrier.
    stands: bool,
}

/// R566: a card on the same side just before, same id, entered nothing (R171), keeping sickness, exertion and
/// freeze (R1174000); others entered this turn (R83).
fn stamp_turn_state(sink: &mut EngineSink<'_>, placement: &Placement, card_id: &str, renamed: bool) -> bool {
    let Some(card) = find_instance_mut(sink.state, card_id) else {
        return false;
    };
    card.summoned_turn = None;
    card.taunt_suppressed_turn = None;
    if let Some(live) = &placement.live
        && placement.from == Some(placement.slot.player)
        && !renamed
    {
        card.exertion = live.exertion;
        // R1174000: Frozen is exertion lost, kept with it.
        card.frozen = live.frozen;
        card.frozen_turns = live.frozen_turns;
        if live.summoned_turn.is_some() {
            card.summoned_turn = live.summoned_turn;
        }
        if live.taunt_suppressed_turn.is_some() {
            card.taunt_suppressed_turn = live.taunt_suppressed_turn;
        }
        return false;
    }
    let card = card.clone();
    enter_new_side(sink, &card, placement.from.unwrap_or(placement.slot.player));
    true
}

/// R419: returns `only`'s sides `turns_ago` turns (R562); how far it went.
pub fn restore_board(
    sink: &mut EngineSink<'_>,
    by: PlayerId,
    turns_ago: i32,
    only: &[PlayerId],
) -> Option<i32> {
    let sides: Vec<PlayerId> = PLAYER_IDS
        .into_iter()
        .filter(|player| only.contains(player))
        .collect();
    // SURFACE §4.4.8: fresh ids rename the stored history (R227), not this copy.
    let snapshot: BoardSnapshot = snapshot_for(sink.state, turns_ago)?.clone();
    if sides.is_empty() {
        return None;
    }
    let back = sink.state.turn - snapshot.turn;
    sink.events.push(GameEvent::RolledBack {
        player: by,
        turns_ago: back,
        sides: sides.clone(),
    });
    rebuild_sides(sink, &snapshot, &sides, None);
    Some(back)
}

/// R419's steps side by side (unheld to hand, R78, §2.4, R11, R747; held back; Locks). `keep` (R4589006) is
/// passed by and never lifted.
fn rebuild_sides(
    sink: &mut EngineSink<'_>,
    snapshot: &BoardSnapshot,
    sides: &[PlayerId],
    keep: Option<&str>,
) {
    // Step 1.
    let held: IndexSet<String> = sides
        .iter()
        .flat_map(|player| side_snapshot_instances(&snapshot.sides[*player]))
        .map(|card| card.id.clone())
        .collect();
    for player in sides {
        let standing: Vec<String> = zones_of(*player)
            .iter()
            .flat_map(|slot| {
                zone_contents(sink.state, slot)
                    .iter()
                    .map(|card| card.id.clone())
                    .collect::<Vec<String>>()
            })
            .collect();
        for id in standing {
            if held.contains(&id) {
                continue;
            }
            if keep.is_some_and(|kept| kept == id) {
                continue;
            }
            if let Some(card) = find_instance(sink.state, &id).cloned() {
                bounce_card(sink, &card);
            }
        }
    }

    // Step 2: lift held cards out, rebuild zones bottom first.
    let mut placements: Vec<Placement> = Vec::new();
    for player in sides {
        for slot in zones_of(*player) {
            for card in snapshot_zone(&snapshot.sides[*player], &slot) {
                let live = find_instance(sink.state, &card.id).cloned();
                // R566: a mid-play card stays its play's (§10.5).
                if live
                    .as_ref()
                    .is_some_and(|live| live.zone.z() == ZoneName::Resolving)
                {
                    continue;
                }
                let (from, was_face_down) = match &live {
                    Some(
                        standing @ CardInstance {
                            zone: Zone::Field { player, row, .. },
                            ..
                        },
                    ) => (
                        Some(*player),
                        *row == Row::Backrow && is_face_down(sink.state, standing),
                    ),
                    _ => (None, false),
                };
                let stands = slot.row == Row::Backrow
                    && snapshot_carried(&snapshot.sides[*player], &slot)
                        .is_none_or(|carried| carried.id != card.id);
                placements.push(Placement {
                    card,
                    slot,
                    live,
                    from,
                    was_face_down,
                    stands,
                });
            }
        }
    }
    // R1850003: it leaves its holder too (R419), summoning nothing.
    if let Some(held) = sink.state.held.as_mut() {
        held.retain(|entry| {
            !placements
                .iter()
                .any(|placement| placement.card.id == entry.card.id)
        });
        if held.is_empty() {
            sink.state.held = None;
        }
    }
    for placement in &placements {
        let Some(live) = &placement.live else {
            continue;
        };
        let Some(from) = placement.from else {
            remove_from_any_zone(sink.state, &mut live.clone());
            continue;
        };
        // Restored piles are rebuilt whole; elsewhere the card beneath resumes (§3.2). No departure (R174); a
        // moved card's home goes (R563).
        remove_from_field(
            sink.state,
            live,
            RemoveFromFieldOptions {
                with_pile: Some(sides.contains(&from)),
            },
        );
        release_home(sink.state, &live.id);
    }
    // R563: holds on restored sides go; cards return whatever is Locked.
    sink.state.reserved.retain(|zone| !sides.contains(&zone.player));
    let homes_now: Vec<HomeZone> = sink
        .state
        .homes
        .iter()
        .flatten()
        .filter(|home| !sides.contains(&home.zone.player))
        .cloned()
        .collect();
    sink.state.homes = Some(homes_now);
    let locks_before: Vec<RowFlags> = sides
        .iter()
        .map(|player| sink.state.players[*player].locks.clone())
        .collect();
    for player in sides {
        let locks = &mut sink.state.players[*player].locks;
        locks.units = locks.units.iter().map(|_| false).collect();
        locks.backrow = locks.backrow.iter().map(|_| false).collect();
    }
    for player in sides {
        for slot in zones_of(*player) {
            let mut zone: Vec<&Placement> = placements
                .iter()
                .filter(|placement| same_slot(&placement.slot, &slot))
                .collect();
            zone.reverse();
            // R10343020: the pairs as they stood.
            let rears: Vec<String> = zone
                .iter()
                .filter(|placement| placement.card.two_man == Some(true))
                .map(|placement| placement.card.id.clone())
                .collect();
            let mut entered: Vec<GameEvent> = Vec::new();
            for (at, placement) in zone.into_iter().enumerate() {
                let mut card = placement.card.clone();
                let brittle = card.brittle;
                // R227: face-down from a face-up place takes a fresh id.
                let former_id = if slot.row == Row::Backrow
                    && is_face_down(sink.state, &card)
                    && !placement.was_face_down
                {
                    Some(fresh_face_down_id(sink.state, &mut card))
                } else {
                    None
                };
                // A carried Unit whose carrier is mid-play goes to hand.
                let options = PlaceOnFieldOptions { stack: Some(at > 0) };
                let landed = if placement.stands {
                    place_standing_on_field(sink.state, &mut card, slot, options)
                } else {
                    place_on_field(sink.state, &mut card, slot, options)
                };
                if !landed {
                    // R227: one the restore cannot set face-down keeps its id, and the events naming it
                    // (R3554002).
                    if let Some(former) = &former_id {
                        crate::state::rename_in_board_history(sink.state, &card.id, former);
                        crate::generators::rename_generator(sink.state, &card.id, former);
                        card.id = former.clone();
                    }
                    bounce_card(sink, &card);
                    continue;
                }
                // The snapshot's Brittle count (placement starts one, R385).
                if brittle.is_none()
                    && let Some(placed) = find_instance_mut(sink.state, &card.id)
                {
                    placed.brittle = None;
                }
                if !stamp_turn_state(sink, placement, &card.id, former_id.is_some()) {
                    continue;
                }
                entered.insert(
                    0,
                    GameEvent::ControlChanged {
                        instance_id: card.id.clone(),
                        controller: slot.player,
                        row: slot.row,
                        lane: slot.lane,
                        former_id,
                        how: None,
                    },
                );
            }
            sink.events.extend(entered);
            crate::zones::set_pairs(sink.state, slot, &rears);
        }
    }
    // R563: the snapshot's holds return for cards back there; `state.homes` reread, as the bounce released
    // homes.
    let regained: Vec<HomeZone> = sides
        .iter()
        .flat_map(|player| snapshot.sides[*player].homes.clone().unwrap_or_default())
        .filter(|home| {
            find_instance(sink.state, &home.instance_id).is_some_and(|card| card.zone.z() == ZoneName::Field)
        })
        .collect();
    let mut homes: Vec<HomeZone> = sink.state.homes.clone().unwrap_or_default();
    homes.extend(regained);
    sink.state.homes = if homes.is_empty() { None } else { Some(homes) };

    // Step 3.
    for (at, player) in sides.iter().enumerate() {
        let after = snapshot.sides[*player].locks.clone();
        sink.state.players[*player].locks = after.clone();
        for slot in zones_of(*player) {
            let now = locked_at(&after, &slot);
            if now
                != locks_before
                    .get(at)
                    .is_some_and(|before| locked_at(before, &slot))
            {
                sink.events.push(if now {
                    GameEvent::Locked {
                        player: *player,
                        row: slot.row,
                        lane: slot.lane,
                    }
                } else {
                    GameEvent::Unlocked {
                        player: *player,
                        row: slot.row,
                        lane: slot.lane,
                    }
                });
            }
        }
    }
}

/// `roll_back`'s sides, from the controller's seat.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum RollBackSides {
    #[serde(rename = "self")]
    SelfSide,
    #[serde(rename = "enemy")]
    Enemy,
    #[serde(rename = "both")]
    Both,
}

/// `roll_back`'s argument.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct RollBackArgs {
    pub turns_ago: i32,
    pub sides: RollBackSides,
}

/// The seats `sides` names from `controller`'s.
fn rolled_sides(controller: PlayerId, sides: RollBackSides) -> Vec<PlayerId> {
    PLAYER_IDS
        .into_iter()
        .filter(|player| {
            sides == RollBackSides::Both || (*player == controller) == (sides == RollBackSides::SelfSide)
        })
        .collect()
}

/// C+ #35's verb (R419).
pub fn roll_back(args: RollBackArgs) -> Effect {
    Effect::new("rollBack", move |ctx| {
        let controller = ctx.controller;
        let sides = rolled_sides(controller, args.sides);
        restore_board(ctx, controller, args.turns_ago, &sides);
    })
}

/// R7203050: the board `roll_back` would leave for `by`, worked out on a copy: `state`, its Rng cursor and
/// so its hash stay as they were. `None` with no snapshot to go back to (R562).
pub fn roll_back_preview(state: &GameState, by: PlayerId, args: RollBackArgs) -> Option<GameState> {
    let sides = rolled_sides(by, args.sides);
    let mut copy = state.clone();
    let mut events: Vec<GameEvent> = Vec::new();
    let mut rng = crate::rng::Rng::new(&state.seed, state.rng_cursor);
    let went = {
        let mut sink = EngineSink::new(&mut copy, &mut events, &mut rng);
        sink.dry_running = true;
        restore_board(&mut sink, by, args.turns_ago, &sides)
    };
    went.map(|_| copy)
}

/// R7203050: how a face-down card reads in a preview, which shows only what both seats see (§10.8, R33).
pub const FACE_DOWN_PREVIEW: &str = "?";

/// R7203050: what both seats see of `player`'s side, lane by lane: each Unit atop its zone as
/// "Name attack/health", a face-up backrow card by name, a face-down one as `FACE_DOWN_PREVIEW`; nothing is
/// `preview::NOTHING_REMEMBERED`.
pub fn public_side_text(state: &GameState, player: PlayerId) -> String {
    let named = |card: &CardInstance| -> String {
        let name = crate::catalog::find_def(Some(state), &card.def_id)
            .map_or_else(|| card.def_id.clone(), |def| def.name.clone());
        let name = if card.radiant {
            format!("Radiant {name}")
        } else {
            name
        };
        match crate::numbers::current_stats(state, card) {
            Some(stats) => format!("{name} {}/{}", stats.attack, stats.health),
            None => name,
        }
    };
    let mut seen: Vec<String> = Vec::new();
    for slot in slots_of(player, Row::Units) {
        let pile = zone_contents(state, slot);
        seen.extend(crate::zones::acting_in(&pile).iter().map(&named));
    }
    for slot in slots_of(player, Row::Backrow) {
        for card in zone_contents(state, slot) {
            if crate::zones::is_buried(state, &card) {
                continue;
            }
            seen.push(if is_face_down(state, &card) {
                FACE_DOWN_PREVIEW.to_string()
            } else {
                named(&card)
            });
        }
    }
    if seen.is_empty() {
        crate::preview::NOTHING_REMEMBERED.to_string()
    } else {
        seen.join(", ")
    }
}

/// R7203050: both sides as `viewer` reads them, theirs first, the opponent's after `ROLLBACK_PREVIEW_SIDES`.
pub fn public_board_text(state: &GameState, viewer: PlayerId) -> String {
    format!(
        "{}{ROLLBACK_PREVIEW_SIDES}{}",
        public_side_text(state, viewer),
        public_side_text(state, viewer.opponent())
    )
}

/// R7203050: between the two sides in `public_board_text`.
pub const ROLLBACK_PREVIEW_SIDES: &str = " | ";

/// R3550007 (Stinkyscape+ #84 Bogos Binted): a Cry's `{ turn, side }` snapshot, in instance memory, so no
/// view or AI sees it (§10.8).
pub const SIDE_SNAPSHOT_KEY: &str = "@sideSnapshot";

/// Drops the running card from the snapshot; an emptied pile is `None`.
fn side_without(side: &mut SideSnapshot, self_id: &str) {
    for pile in side.units.iter_mut() {
        if let Some(cards) = pile {
            cards.retain(|card| card.id != self_id);
            if cards.is_empty() {
                *pile = None;
            }
        }
    }
    for slot in side.backrow.iter_mut() {
        if slot.as_ref().is_some_and(|card| card.id == self_id) {
            *slot = None;
        }
    }
    if let Some(piles) = side.backrow_piles.as_mut() {
        for pile in piles.iter_mut() {
            pile.retain(|card| card.id != self_id);
        }
    }
    if let Some(carried) = side.carried.as_mut() {
        for slot in carried.iter_mut() {
            if slot.as_ref().is_some_and(|card| card.id == self_id) {
                *slot = None;
            }
        }
    }
    if let Some(homes) = side.homes.as_mut() {
        homes.retain(|home| home.instance_id != self_id);
    }
    if side.homes.as_ref().is_some_and(Vec::is_empty) {
        side.homes = None;
    }
}

/// R3550007: Bogos Binted's Cry: its side without itself, for its Death.
pub fn snapshot_side() -> Effect {
    Effect::new("snapshotSide", move |ctx: &mut EffectContext<'_>| {
        let controller = ctx.controller;
        let self_id = ctx.self_.as_ref().map(|card| card.id.clone());
        let mut side = side_snapshot_of(ctx.state, controller);
        if let Some(self_id) = &self_id {
            side_without(&mut side, self_id);
        }
        let turn = ctx.sink.state.turn;
        let record = serde_json::json!({ "turn": turn, "side": side });
        if let Some(self_id) = self_id
            && let Some(live) = find_instance_mut(ctx.sink.state, &self_id)
        {
            live.memory.insert(SIDE_SNAPSHOT_KEY.to_string(), record);
        }
    })
}

/// `restore_side_snapshot`'s argument.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct RestoreSideArgs {
    /// Radiant: rebuild Radiant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
}

/// R3550007: the running card's note.
fn noted_side(card: &CardInstance) -> Option<(i32, SideSnapshot)> {
    let note = card.memory.get(SIDE_SNAPSHOT_KEY)?;
    let turn = note.get("turn").and_then(Value::as_i64)? as i32;
    let side = note
        .get("side")
        .and_then(|side| serde_json::from_value::<SideSnapshot>(side.clone()).ok())?;
    Some((turn, side))
}

/// R4589006: clears a slot so a card left standing keeps it.
fn clear_slot(side: &mut SideSnapshot, slot: &ZoneSlot) {
    let Ok(i) = usize::try_from(slot.lane - 1) else {
        return;
    };
    if slot.row == Row::Units {
        if let Some(pile) = side.units.get_mut(i) {
            *pile = None;
        }
        return;
    }
    if let Some(carried) = side.carried.as_mut()
        && let Some(entry) = carried.get_mut(i)
    {
        *entry = None;
    }
    if let Some(top) = side.backrow.get_mut(i) {
        *top = None;
    }
    if let Some(piles) = side.backrow_piles.as_mut()
        && let Some(pile) = piles.get_mut(i)
    {
        pile.clear();
    }
}

/// R3550007: how many cards the note holds, `None` before its Cry.
pub fn noted_count(card: &CardInstance) -> Option<usize> {
    noted_side(card).map(|(_, noted)| side_snapshot_instances(&noted).len())
}

/// R4589006 (IA #119 Snapshot Lich): fewer cards on its side now, itself aside, than its note holds.
pub fn side_shrank(state: &GameState, card: &CardInstance) -> bool {
    let Some(noted) = noted_count(card) else {
        return false;
    };
    let mut now = side_snapshot_of(state, card.controller);
    side_without(&mut now, &card.id);
    side_snapshot_instances(&now).len() < noted
}

/// R4589006 (IA #119 Snapshot Lich): R3550007's restore, the running card left standing and its note kept. No
/// Radiant rebuild (its script draws).
pub fn reset_side_keeping_self() -> Effect {
    Effect::new("resetSideKeepingSelf", move |ctx: &mut EffectContext<'_>| {
        let player = ctx.controller;
        let Some(self_id) = ctx.self_.as_ref().map(|card| card.id.clone()) else {
            return;
        };
        let Some(live) = find_instance(ctx.state, &self_id).cloned() else {
            return;
        };
        let Some((turn, mut side)) = noted_side(&live) else {
            return;
        };
        if let Some(slot) = crate::zones::slot_of(ctx.state, &live) {
            clear_slot(&mut side, &slot);
        }
        ctx.sink.events.push(GameEvent::RolledBack {
            player,
            turns_ago: ctx.sink.state.turn - turn,
            sides: vec![player],
        });
        let mut sides = PerPlayer {
            p1: side_snapshot_of(ctx.state, PlayerId::P1),
            p2: side_snapshot_of(ctx.state, PlayerId::P2),
        };
        sides[player] = side;
        let snapshot = BoardSnapshot { turn, sides };
        rebuild_sides(ctx, &snapshot, &[player], Some(&self_id));
    })
}

/// R3550007: Bogos Binted's Death: R419's restore on its side alone (no Cry), off the Cry's note on the
/// hook's snapshot; Radiant makes it Radiant.
pub fn restore_side_snapshot(args: RestoreSideArgs) -> Effect {
    Effect::new("restoreSideSnapshot", move |ctx: &mut EffectContext<'_>| {
        let player = ctx.controller;
        let Some((turn, side)) = ctx.self_.as_ref().and_then(noted_side) else {
            return;
        };
        ctx.sink.events.push(GameEvent::RolledBack {
            player,
            turns_ago: ctx.sink.state.turn - turn,
            sides: vec![player],
        });
        let mut sides = PerPlayer {
            p1: side_snapshot_of(ctx.state, PlayerId::P1),
            p2: side_snapshot_of(ctx.state, PlayerId::P2),
        };
        sides[player] = side;
        let snapshot = BoardSnapshot { turn, sides };
        rebuild_sides(ctx, &snapshot, &[player], None);
        // Radiant: the whole side.
        if args.radiant == Some(true) {
            let ids: Vec<String> = zones_of(player)
                .iter()
                .flat_map(|slot| {
                    zone_contents(ctx.state, slot)
                        .iter()
                        .map(|card| card.id.clone())
                        .collect::<Vec<String>>()
                })
                .collect();
            for id in ids {
                (set_radiant(RadiantTarget {
                    instance_id: Some(id),
                    target: None,
                })
                .apply)(ctx);
            }
        }
    })
}
