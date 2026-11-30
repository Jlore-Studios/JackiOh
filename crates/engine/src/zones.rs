//! Zones, lanes, adjacency, the two rotation rings, locks and Stack piles (SPEC §3): the only places a card
//! changes zone; effects (M3-T1) call them and emit the events.
//!
//! A mover taking a card off its zone (`move_to_zone`, `remove_from_any_zone`, `cease_to_exist`) first
//! updates
//! its `&mut CardInstance` to the state's card; `place_on_field` stores a copy as handed;
//! `step_into_unit_zone`
//! and `flicker_in_place` work on the state's card. Graveyard redirects ask `replacements` (SURFACE §6.6).

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::brittle_count::{drop_spent_brittle, start_brittle_on_field};
use crate::catalog::def_of;
use crate::config::{BACKROW_ZONES, UNIT_ZONES};
use crate::faces::card_type_of;
use crate::own_library::show_to_owner;
use crate::script::EngineSink;
use crate::scripts::flags_of;
use crate::state::{
    CardInstance, EngineError, Exertion, GameState, HomeZone, Pile, PlayerState, QueuedTrigger,
    find_instance, find_instance_mut, rename_in_board_history,
};
use crate::stays::{note_field_exit, note_moved, note_uncovered};
use crate::wire::{
    AttackHealth, CardType, Counters, GameEvent, PLAYER_IDS, PlayerId, Position, RotationDirection, Row,
    Zone, ZoneName, ZoneRef, opponent_of,
};

/// A field zone.
pub type ZoneSlot = ZoneRef;

/// Lets a slot argument take `slot` or `&slot` (`impl Into<ZoneSlot>`).
impl From<&ZoneRef> for ZoneRef {
    fn from(slot: &ZoneRef) -> ZoneRef {
        *slot
    }
}

fn lane_index(lane: i32) -> Option<usize> {
    usize::try_from(lane - 1).ok()
}

/// The state's copy of `card` (the caller's may be older), else `card`.
pub(crate) fn live_or(state: &GameState, card: &CardInstance) -> CardInstance {
    find_instance(state, &card.id)
        .cloned()
        .unwrap_or_else(|| card.clone())
}

fn ensure_len<T>(row: &mut Vec<Option<T>>, index: usize) {
    while row.len() <= index {
        row.push(None);
    }
}

pub fn row_size(row: Row) -> i32 {
    if row == Row::Units {
        UNIT_ZONES
    } else {
        BACKROW_ZONES
    }
}

/// §3.1, Classic #22, R685: the center lane of `lanes` (both when even), Locked or not.
pub fn midlane_lanes(lanes: i32) -> Vec<i32> {
    if lanes <= 0 {
        return vec![];
    }
    if lanes % 2 == 1 {
        vec![(lanes + 1) / 2]
    } else {
        vec![lanes / 2, lanes / 2 + 1]
    }
}

/// R685: a player's own midlane lanes, for scripts (M3-T1).
pub fn midlane_lanes_of(state: &GameState, player: PlayerId) -> Vec<i32> {
    midlane_lanes(state.players[player].units.len() as i32)
}

pub fn slots_of(player: PlayerId, row: Row) -> Vec<ZoneSlot> {
    let size = row_size(row);
    let mut slots: Vec<ZoneSlot> = Vec::with_capacity(size.max(0) as usize);
    for lane in 1..=size {
        slots.push(ZoneSlot { player, row, lane });
    }
    slots
}

/// §3.1: lanes N-1 and N+1 on the same side and row.
pub fn adjacent(slot: impl Into<ZoneSlot>) -> Vec<ZoneSlot> {
    let slot = slot.into();
    let size = row_size(slot.row);
    [slot.lane - 1, slot.lane + 1]
        .into_iter()
        .filter(|lane| *lane >= 1 && *lane <= size)
        .map(|lane| ZoneSlot {
            player: slot.player,
            row: slot.row,
            lane,
        })
        .collect()
}

/// R14: per row, the rotating player's lanes 1 to 5, then the opponent's 5 to 1; "right" steps on.
pub fn ring_order(row: Row, perspective: PlayerId) -> Vec<ZoneSlot> {
    let size = row_size(row);
    let mine = (0..size).map(|i| ZoneSlot {
        player: perspective,
        row,
        lane: i + 1,
    });
    let theirs = (0..size).map(|i| ZoneSlot {
        player: opponent_of(perspective),
        row,
        lane: size - i,
    });
    mine.chain(theirs).collect()
}

pub fn ring_neighbor(
    slot: impl Into<ZoneSlot>,
    direction: RotationDirection,
    perspective: PlayerId,
) -> ZoneSlot {
    let slot = slot.into();
    let ring = ring_order(slot.row, perspective);
    let Some(at) = ring
        .iter()
        .position(|other| other.player == slot.player && other.lane == slot.lane)
    else {
        panic!(
            "zone not on the {} ring: {} lane {}",
            slot.row, slot.player, slot.lane
        );
    };
    let step: i32 = if direction == RotationDirection::Right {
        1
    } else {
        -1
    };
    let len = ring.len() as i32;
    let next = (at as i32 + step + len) % len;
    match ring.get(next as usize) {
        Some(found) => *found,
        None => panic!("ring index out of range"),
    }
}

pub fn is_locked(state: &GameState, slot: impl Into<ZoneSlot>) -> bool {
    let slot = slot.into();
    lane_index(slot.lane)
        .and_then(|index| state.players[slot.player].locks.row(slot.row).get(index))
        .copied()
        == Some(true)
}

fn set_lock(state: &mut GameState, slot: ZoneSlot, value: bool) {
    let Some(index) = lane_index(slot.lane) else {
        return;
    };
    let flags = state.players[slot.player].locks.row_mut(slot.row);
    while flags.len() <= index {
        flags.push(false);
    }
    flags[index] = value;
}

pub fn lock_zone(state: &mut GameState, slot: impl Into<ZoneSlot>) {
    set_lock(state, slot.into(), true);
}

/// B5 E20: clear the flag, not the occupant. R688: Unlock only re-opens the zone for plays.
pub fn unlock_zone(state: &mut GameState, slot: impl Into<ZoneSlot>) {
    set_lock(state, slot.into(), false);
}

pub fn pile_at(state: &GameState, slot: impl Into<ZoneSlot>) -> Option<&Pile> {
    let slot = slot.into();
    if slot.row != Row::Units {
        panic!("piles exist in the unit row only");
    }
    lane_index(slot.lane)
        .and_then(|index| state.players[slot.player].units.get(index))
        .and_then(Option::as_ref)
}

pub fn pile_at_mut(state: &mut GameState, slot: impl Into<ZoneSlot>) -> Option<&mut Pile> {
    let slot = slot.into();
    if slot.row != Row::Units {
        panic!("piles exist in the unit row only");
    }
    let index = lane_index(slot.lane)?;
    state.players[slot.player]
        .units
        .get_mut(index)
        .and_then(Option::as_mut)
}

/// The card acting in this zone, its pile's top (§3.2, B5 E21): a carrier, not its Unit (R446).
pub fn card_at(state: &GameState, slot: impl Into<ZoneSlot>) -> Option<&CardInstance> {
    let slot = slot.into();
    if slot.row == Row::Units {
        return pile_at(state, slot).and_then(|pile| pile.first());
    }
    lane_index(slot.lane)
        .and_then(|index| state.players[slot.player].backrow.get(index))
        .and_then(Option::as_ref)
}

pub fn is_empty(state: &GameState, slot: impl Into<ZoneSlot>) -> bool {
    let slot = slot.into();
    // R3546000, R3554002: a GIGA-covered or voided zone holds no card, yet nothing enters it.
    card_at(state, slot).is_none()
        && (slot.row == Row::Units || carried_at(state, slot).is_none())
        && crate::giga::covering(state, slot).is_none()
        && !crate::geometry::is_void(state, slot)
}

// Backrow piles and carried Units (docs/classic-sets.md B5 E21, R446, R447)

/// B5 E21: the dormant cards beneath a backrow zone's top, top first.
pub fn beneath_at(state: &GameState, slot: impl Into<ZoneSlot>) -> &[CardInstance] {
    let slot = slot.into();
    if slot.row != Row::Backrow {
        return pile_at(state, slot).and_then(|pile| pile.get(1..)).unwrap_or(&[]);
    }
    lane_index(slot.lane)
        .and_then(|index| {
            state.players[slot.player]
                .backrow_piles
                .as_ref()
                .and_then(|piles| piles.get(index))
        })
        .map_or(&[], Vec::as_slice)
}

/// R446: the Unit a carrier in this backrow zone holds, or `None`.
pub fn carried_at(state: &GameState, slot: impl Into<ZoneSlot>) -> Option<&CardInstance> {
    let slot = slot.into();
    if slot.row != Row::Backrow {
        return None;
    }
    let index = lane_index(slot.lane)?;
    state.players[slot.player]
        .carried
        .as_ref()
        .and_then(|row| row.get(index))
        .and_then(Option::as_ref)
}

/// B5 E21, R446: a backrow card a Unit may be played onto (`carrier`, or R653's `fuses_carried`); Vanilla
/// removes it (§6.3, R115).
pub fn is_carrier(state: &GameState, card: &CardInstance) -> bool {
    // R1487000: a face-down card's text sleeps until revealed.
    if crate::preview::lasting_text_dormant(state, card) {
        return false;
    }
    let flags = flags_of(state, card);
    flags.carrier == Some(true) || flags.fuses_carried == Some(true)
}

/// R653: memory naming the Unit stacked onto a `fuses_carried` carrier; R78 clears it, Fuse keeps it (R77).
const STACKED_KEY: &str = "__stacked";

/// R653: the id of the Unit stacked onto this carrier on this stay.
pub fn stacked_onto(card: &CardInstance) -> Option<&str> {
    card.memory.get(STACKED_KEY).and_then(Value::as_str)
}

/// R446: whether this card is a Unit on a backrow carrier.
pub fn is_carried(state: &GameState, card: &CardInstance) -> bool {
    let Zone::Field {
        player,
        row: Row::Backrow,
        lane,
    } = card.zone
    else {
        return false;
    };
    carried_at(
        state,
        ZoneSlot {
            player,
            row: Row::Backrow,
            lane,
        },
    )
    .is_some_and(|carried| carried.id == card.id)
}

/// R446: every Unit a carrier of this player's holds, in lane order.
pub fn carried_units_of(state: &GameState, player: PlayerId) -> Vec<&CardInstance> {
    state.players[player]
        .carried
        .iter()
        .flatten()
        .filter_map(Option::as_ref)
        .collect()
}

/// R446: the backrow zones a Unit `player` plays may name; `play_choices` offers and checks this list.
pub fn carrier_zones_for(state: &GameState, player: PlayerId) -> Vec<ZoneSlot> {
    slots_of(player, Row::Backrow)
        .into_iter()
        .filter(|slot| why_cannot_carry(state, slot).is_ok())
        .collect()
}

/// R446: why a Unit played now cannot name this backrow zone, else `Ok` (SURFACE §4.4.9).
pub fn why_cannot_carry(state: &GameState, slot: impl Into<ZoneSlot>) -> Result<(), EngineError> {
    let slot = slot.into();
    if slot.row != Row::Backrow {
        return Err(EngineError::new("only a backrow zone carries a Unit"));
    }
    let top = match card_at(state, slot) {
        Some(top) if is_carrier(state, top) => top,
        _ => {
            return Err(EngineError::new(
                "that zone holds no card a Unit may be played on top of",
            ));
        }
    };
    if carried_at(state, slot).is_some() {
        return Err(EngineError::new("that card already carries a Unit"));
    }
    if flags_of(state, top).fuses_carried == Some(true) && stacked_onto(top).is_some() {
        return Err(EngineError::new("that card has taken its one Unit"));
    }
    if is_locked(state, slot) {
        return Err(EngineError::new("that zone is Locked"));
    }
    if is_reserved(state, slot) {
        return Err(EngineError::new("that zone is held for a card's return"));
    }
    Ok(())
}

/// `accepts_stack_card`'s options: `move_` for a move rather than a play.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AcceptsStackCardOptions {
    pub move_: Option<bool>,
}

/// §3.2, B5 E21: whether a Stack card may enter this occupied zone: not if held (R64, B3.1 rule 6), carrying
/// (R446) or, for a play, Locked (R688).
pub fn accepts_stack_card(
    state: &GameState,
    slot: impl Into<ZoneSlot>,
    options: AcceptsStackCardOptions,
) -> bool {
    let slot = slot.into();
    if is_reserved(state, slot) {
        return false;
    }
    if options.move_ != Some(true) && is_locked(state, slot) {
        return false;
    }
    // R3546000: nothing stacks onto a GIGA or its covered zones (`equip_host_at` reads this).
    if crate::giga::covering(state, slot).is_some() {
        return false;
    }
    // R3554002, R4221001: nor onto a voided zone; a move there (an animated card's return home) changes
    // nothing.
    if crate::geometry::is_void(state, slot) {
        return false;
    }
    slot.row == Row::Units || carried_at(state, slot).is_none()
}

/// MD-F12, R1281: whether this slot is an active stack base for `player`.
pub fn stack_base_at(state: &GameState, player: PlayerId, slot: &ZoneSlot) -> bool {
    slot.row == Row::Units
        && slot.player == player
        && card_at(state, *slot).is_some_and(|card| flags_of(state, card).stack_base == Some(true))
        && accepts_stack_card(state, slot, Default::default())
}

/// Copies of a zone's cards, top first, a carried Unit included (B5 E21, R446), for a move setting whole
/// zones
/// down whole (#52, #87, §3.2).
pub fn zone_contents(state: &GameState, slot: impl Into<ZoneSlot>) -> Vec<CardInstance> {
    let slot = slot.into();
    if slot.row == Row::Units {
        return pile_at(state, slot).cloned().unwrap_or_default();
    }
    let mut out: Vec<CardInstance> = Vec::new();
    if let Some(carried) = carried_at(state, slot) {
        out.push(carried.clone());
    }
    if let Some(top) = card_at(state, slot) {
        out.push(top.clone());
    }
    out.extend(beneath_at(state, slot).iter().cloned());
    out
}

fn set_beneath(side: &mut PlayerState, lane: i32, cards: Vec<CardInstance>) {
    let Some(index) = lane_index(lane) else {
        return;
    };
    let mut piles = side
        .backrow_piles
        .take()
        .unwrap_or_else(|| vec![Vec::new(); BACKROW_ZONES.max(0) as usize]);
    while piles.len() <= index {
        piles.push(Vec::new());
    }
    piles[index] = cards;
    if piles.iter().all(Vec::is_empty) {
        side.backrow_piles = None;
    } else {
        side.backrow_piles = Some(piles);
    }
}

fn set_carried(side: &mut PlayerState, lane: i32, card: Option<CardInstance>) {
    let Some(index) = lane_index(lane) else {
        return;
    };
    let mut row = side
        .carried
        .take()
        .unwrap_or_else(|| vec![None; BACKROW_ZONES.max(0) as usize]);
    ensure_len(&mut row, index);
    row[index] = card;
    if row.iter().all(Option::is_none) {
        side.carried = None;
    } else {
        side.carried = Some(row);
    }
}

/// Whether a card's face is a Unit's (§5.2, B2.7), the kind a carrier takes (R446); not an animated one
/// (R383).
pub(crate) fn is_unit_face(state: &GameState, instance: &CardInstance) -> bool {
    // R1040: a Unit set face-down by Cloaked is a Field Trap.
    if instance.set_as.is_some() {
        return false;
    }
    let def = def_of(Some(state), &instance.def_id);
    let face = if instance.radiant { &def.radiant } else { &def.base };
    face.type_.unwrap_or(def.type_) == CardType::Unit
}

/// A zone a play may take, and an unaimed summon seeks first: empty, unlocked, unreserved (§3.2); anything
/// else
/// needs only `takes_move` (R688, R5380000).
pub fn is_open(state: &GameState, slot: impl Into<ZoneSlot>) -> bool {
    let slot = slot.into();
    // R3554000: no play enters the hole.
    is_empty(state, slot)
        && !is_locked(state, slot)
        && !is_reserved(state, slot)
        && !crate::geometry::in_hole(state, slot)
}

/// R688: a zone a move may enter: empty and unreserved, Locked or not.
pub fn takes_move(state: &GameState, slot: impl Into<ZoneSlot>) -> bool {
    let slot = slot.into();
    is_empty(state, slot) && !is_reserved(state, slot)
}

/// R64: a dying Reborn unit holds its zone till it returns; B3.1 rule 6: an animated card its backrow zone,
/// till
/// cleanup.
pub fn is_reserved(state: &GameState, slot: impl Into<ZoneSlot>) -> bool {
    let slot = slot.into();
    if state
        .reserved
        .iter()
        .any(|r| r.player == slot.player && r.row == slot.row && r.lane == slot.lane)
    {
        return true;
    }
    state.homes.iter().flatten().any(|home| {
        home.zone.player == slot.player && home.zone.row == slot.row && home.zone.lane == slot.lane
    })
}

/// B3.1 rule 6: the home zone held for this animated card, if any.
pub fn home_of<'a>(state: &'a GameState, instance_id: &str) -> Option<&'a HomeZone> {
    state
        .homes
        .iter()
        .flatten()
        .find(|home| home.instance_id == instance_id)
}

/// B3.1 rule 6: hold a backrow zone for an animated card's return, one per card.
pub fn reserve_home(state: &mut GameState, zone: impl Into<ZoneSlot>, instance_id: &str) {
    let zone = zone.into();
    let mut homes: Vec<HomeZone> = state
        .homes
        .iter()
        .flatten()
        .filter(|home| home.instance_id != instance_id)
        .cloned()
        .collect();
    homes.push(HomeZone {
        instance_id: instance_id.to_string(),
        zone: ZoneRef {
            player: zone.player,
            row: zone.row,
            lane: zone.lane,
        },
    });
    state.homes = Some(homes);
}

/// B3.1 rule 6: release the card's home (it returned or left the field).
pub fn release_home(state: &mut GameState, instance_id: &str) {
    let Some(homes) = state.homes.as_ref() else {
        return;
    };
    let kept: Vec<HomeZone> = homes
        .iter()
        .filter(|home| home.instance_id != instance_id)
        .cloned()
        .collect();
    if kept.is_empty() {
        state.homes = None;
    } else {
        state.homes = Some(kept);
    }
}

pub fn reserve_zone(state: &mut GameState, slot: impl Into<ZoneSlot>) {
    let slot = slot.into();
    if !is_reserved(state, slot) {
        state.reserved.push(slot);
    }
}

pub fn release_zone(state: &mut GameState, slot: impl Into<ZoneSlot>) {
    let slot = slot.into();
    state
        .reserved
        .retain(|r| !(r.player == slot.player && r.row == slot.row && r.lane == slot.lane));
}

pub fn open_zones(state: &GameState, player: PlayerId, row: Row) -> Vec<ZoneSlot> {
    slots_of(player, row)
        .into_iter()
        .filter(|slot| is_open(state, slot))
        .collect()
}

/// R64: the leftmost open zone, or `None` when the row is full.
pub fn first_free_zone(state: &GameState, player: PlayerId, row: Row) -> Option<ZoneSlot> {
    open_zones(state, player, row).into_iter().next()
}

/// R64, R688: where an unaimed summon, recruit or move enters: the leftmost open zone, else the leftmost
/// empty
/// Locked one (plays use `first_free_zone`).
pub fn first_entry_zone(state: &GameState, player: PlayerId, row: Row) -> Option<ZoneSlot> {
    first_entry_zone_where(state, player, row, |_| true)
}

/// `first_entry_zone` within the lanes `allow` passes (R3554003: a summon stays on its half).
pub fn first_entry_zone_where(
    state: &GameState,
    player: PlayerId,
    row: Row,
    allow: impl Fn(i32) -> bool,
) -> Option<ZoneSlot> {
    // R3554000: never the hole's lane, open or fallback.
    let hole = |slot: &ZoneSlot| !crate::geometry::in_hole(state, *slot) && allow(slot.lane);
    open_zones(state, player, row)
        .into_iter()
        .find(|slot| hole(slot))
        .or_else(|| {
            slots_of(player, row)
                .into_iter()
                .find(|slot| takes_move(state, slot) && hole(slot))
        })
}

pub fn zone_of(slot: impl Into<ZoneSlot>) -> Zone {
    let slot = slot.into();
    Zone::Field {
        player: slot.player,
        row: slot.row,
        lane: slot.lane,
    }
}

/// Whether this is a unit token (R11), a Cloaked set one included (R783008, R2855000).
pub fn is_unit_token(state: &GameState, instance: &CardInstance) -> bool {
    let def = def_of(Some(state), &instance.def_id);
    def.token && crate::alt_play::priced_type_of(state, instance) == CardType::Unit
}

/// A token's summoned X/X and Armor X, kept past `setStatsAll` (R1185002); Flicker and Reborn read it before
/// R78's reset (R175, R444).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TokenFace {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stats_override: Option<AttackHealth>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub armor_override: Option<i32>,
}

const TOKEN_FACE_MEMORY_KEY: &str = "__tokenFace";

/// The token's summoned face, not a later Set Stats': the saved one, else its override.
pub(crate) fn summoned_token_face(state: &GameState, instance: &CardInstance) -> Option<TokenFace> {
    if !is_unit_token(state, instance) {
        return None;
    }
    if let Some(face) = instance
        .memory
        .get(TOKEN_FACE_MEMORY_KEY)
        .and_then(|value| serde_json::from_value(value.clone()).ok())
    {
        return Some(face);
    }
    if instance.stats_override.is_none() && instance.armor_override.is_none() {
        return None;
    }
    Some(TokenFace {
        stats_override: instance.stats_override,
        armor_override: instance.armor_override,
    })
}

/// Save the summoned face, even an empty one (printed stats), before Set Stats replaces layer 1.
pub(crate) fn remember_summoned_token_face(state: &GameState, instance: &mut CardInstance) {
    if !is_unit_token(state, instance) || instance.memory.contains_key(TOKEN_FACE_MEMORY_KEY) {
        return;
    }
    let face = TokenFace {
        stats_override: instance.stats_override,
        armor_override: instance.armor_override,
    };
    instance.memory.insert(
        TOKEN_FACE_MEMORY_KEY.to_string(),
        serde_json::to_value(face).expect("a token face is plain JSON (§10.1)"),
    );
}

/// R77: Fuse makes a token's face its printed one, so the face saved for R78 goes.
pub(crate) fn forget_summoned_token_face(instance: &mut CardInstance) {
    instance.memory.shift_remove(TOKEN_FACE_MEMORY_KEY);
}

/// R781003, R1185002: drop Set Stats' difference on a doubled X/X face (R349), lest a Radiant Ghoul back at
/// its
/// summoned face (R175, R444) return at the set stats less its doubling.
pub(crate) fn forget_set_stats(instance: &mut CardInstance) {
    if instance.memory.shift_remove(TOKEN_FACE_MEMORY_KEY).is_some() {
        crate::effects::transform::to_printed_stats(instance);
    }
}

/// `place_on_field`'s options: `stack` lets a Stack card top an occupied zone (`json_as` in tests).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PlaceOnFieldOptions {
    pub stack: Option<bool>,
}

/// R4665000: whether this non-Unit card lies positionless on a unit zone (S #9 on a Unit), filling it unseen
/// by
/// unit walks, combat and health; animated, it is a Unit (R383).
pub fn lies_on_unit_zone(state: &GameState, card: &CardInstance) -> bool {
    card.position.is_none()
        && matches!(card.zone, Zone::Field { row: Row::Units, .. })
        && !is_unit_face(state, card)
}

/// R4665000: drop a non-Unit card's position atop a unit zone, so it lies there (`lies_on_unit_zone`).
pub fn lie_down(state: &mut GameState, instance_id: &str) {
    let Some(card) = find_instance(state, instance_id).cloned() else {
        return;
    };
    if !matches!(card.zone, Zone::Field { row: Row::Units, .. }) || is_unit_face(state, &card) {
        return;
    }
    if let Some(live) = find_instance_mut(state, instance_id) {
        live.position = None;
    }
}

/// Where `place_on_field` sets the card down, decided before anything changes.
enum Landing {
    Units,
    Carried { stamp: bool },
    Backrow,
}

/// Put a card on the field; a Stack card may bury a unit zone's card (§3.2). False, changing nothing, if
/// refused.
pub fn place_on_field(
    state: &mut GameState,
    instance: &mut CardInstance,
    slot: impl Into<ZoneSlot>,
    options: PlaceOnFieldOptions,
) -> bool {
    place_with(state, instance, slot, options, false)
}

/// R1081000: `place_on_field` for a Unit standing in a backrow zone: a Flying Unit played there
/// (`play_choices`
/// vets it) or one moved whole from there; any other needs a carrier.
pub fn place_standing_on_field(
    state: &mut GameState,
    instance: &mut CardInstance,
    slot: impl Into<ZoneSlot>,
    options: PlaceOnFieldOptions,
) -> bool {
    place_with(state, instance, slot, options, true)
}

fn place_with(
    state: &mut GameState,
    instance: &mut CardInstance,
    slot: impl Into<ZoneSlot>,
    options: PlaceOnFieldOptions,
    stands: bool,
) -> bool {
    let slot = slot.into();
    let stack = options.stack == Some(true);
    // R688: a Lock refuses plays, not placements; `play_choices` sends plays here only to unlocked zones.
    if is_reserved(state, slot) {
        return false;
    }
    // R3554002: a void zone takes nothing, whatever lands there.
    if crate::geometry::is_void(state, slot) {
        return false;
    }
    // R3546000: nor do a GIGA's covered zones.
    if let Some(found) = crate::giga::covering(state, slot)
        && found.id != instance.id
    {
        return false;
    }
    // R3546002: the size is stamped on entering the field (printed, granted or embiggened); a move keeps it.
    let giga = if instance.zone.z() == ZoneName::Field {
        crate::giga::is_giga(instance)
    } else {
        crate::giga::enters_giga(state, instance)
    };
    // R3546000: a GIGA lands only on four free zones (a caller such as Crater empties them first).
    if giga && !crate::giga::fits(slot, |s| is_empty(state, s) && !is_reserved(state, s)) {
        return false;
    }
    let Some(index) = lane_index(slot.lane) else {
        return false;
    };

    let landing = if slot.row == Row::Units {
        let existing = state.players[slot.player]
            .units
            .get(index)
            .is_some_and(Option::is_some);
        if existing && !stack {
            return false;
        }
        Landing::Units
    } else if is_unit_face(state, instance) {
        // R446: a Unit enters a backrow zone only atop a carrier, which keeps acting, textless too on a
        // whole-zone
        // move (`zone_contents`). R1081000: a standing Unit may stand there itself (occupied: only with
        // `stack`,
        // nothing carried); onto a carrier it lands carried.
        match state.players[slot.player]
            .backrow
            .get(index)
            .and_then(Option::as_ref)
        {
            None => {
                if !stands {
                    return false;
                }
                Landing::Backrow
            }
            Some(top) => {
                if carried_at(state, slot).is_some() {
                    return false;
                }
                if is_carrier(state, top) {
                    // R653: a fusing carrier takes the first Unit to stand on it this stay.
                    let stamp =
                        flags_of(state, top).fuses_carried == Some(true) && stacked_onto(top).is_none();
                    Landing::Carried { stamp }
                } else if stands && stack {
                    Landing::Backrow
                } else if !stands && stack {
                    Landing::Carried { stamp: false }
                } else {
                    return false;
                }
            }
        }
    } else {
        // B5 E21: a Stack card may top an occupied backrow zone (§3.2), unless it carries a Unit (R446).
        let existing = state.players[slot.player]
            .backrow
            .get(index)
            .is_some_and(Option::is_some);
        if existing && (!stack || carried_at(state, slot).is_some()) {
            return false;
        }
        Landing::Backrow
    };

    // R638: a move from one field zone to another (a steal, a swap, a rotation) is no arrival.
    let from_off_field = instance.zone.z() != ZoneName::Field;
    // R4665000: a card lying on a unit zone keeps lying as its pile moves whole.
    let lies = slot.row == Row::Units && lies_on_unit_zone(state, instance);
    instance.controller = slot.player;
    instance.zone = zone_of(slot);
    if (slot.row == Row::Units || is_unit_face(state, instance)) && instance.position.is_none() && !lies {
        instance.position = Some(Position::Atk);
    }
    // B3.3 rule 1, R385, R638: a printed Brittle starts on entering the field; a held count ticks on.
    start_brittle_on_field(state, instance, from_off_field);
    // R1839000, R3556000: a Unit (carried too, R446) or face-up Field Spell printing Dormant enters Dormant.
    let as_unit = (slot.row == Row::Units && !lies) || is_unit_face(state, instance);
    crate::slumber::start_slumber_on_field(state, instance, from_off_field);
    // R1852000: a Starship's hull starts its memory.
    crate::starship::start_starship_on_field(state, instance, from_off_field, as_unit);
    // R3546000: the stored card carries the size checked above.
    instance.giga = giga.then_some(true);

    let placed = instance.clone();
    match landing {
        Landing::Units => {
            let side = &mut state.players[slot.player];
            ensure_len(&mut side.units, index);
            let pile = match side.units[index].take() {
                None => vec![placed],
                Some(existing) => {
                    let mut pile = Vec::with_capacity(existing.len() + 1);
                    pile.push(placed);
                    pile.extend(existing);
                    pile
                }
            };
            side.units[index] = Some(pile);
        }
        Landing::Carried { stamp } => {
            let id = placed.id.clone();
            let side = &mut state.players[slot.player];
            set_carried(side, slot.lane, Some(placed));
            if stamp && let Some(Some(top)) = side.backrow.get_mut(index) {
                top.memory.insert(STACKED_KEY.to_string(), Value::String(id));
            }
        }
        Landing::Backrow => {
            let beneath: Vec<CardInstance> = beneath_at(state, slot).to_vec();
            let side = &mut state.players[slot.player];
            ensure_len(&mut side.backrow, index);
            if let Some(existing) = side.backrow[index].take() {
                let mut pile = Vec::with_capacity(beneath.len() + 1);
                pile.push(existing);
                pile.extend(beneath);
                set_beneath(side, slot.lane, pile);
            }
            side.backrow[index] = Some(placed);
        }
    }
    true
}

/// R638, R13: place a card dormant under a unit pile's top or a standing backrow Unit (R1081000); no arrival.
pub fn place_beneath_top(state: &mut GameState, instance: &mut CardInstance, slot: ZoneSlot) -> bool {
    if slot.row == Row::Backrow {
        if !card_at(state, slot).is_some_and(|top| is_standing_unit(state, top)) {
            return false;
        }
        instance.controller = slot.player;
        instance.zone = zone_of(slot);
        let mut beneath = beneath_at(state, slot).to_vec();
        beneath.insert(0, instance.clone());
        set_beneath(&mut state.players[slot.player], slot.lane, beneath);
        return true;
    }
    let Some(pile) = pile_at_mut(state, slot) else {
        return false;
    };
    if pile.is_empty() {
        return false;
    }
    instance.controller = slot.player;
    instance.zone = zone_of(slot);
    pile.insert(1, instance.clone());
    true
}

/// R227: whether a card set in this row lands face-down: a backrow Trap or Field Trap (§3.2, R33), not a
/// Field
/// Spell or standing Unit (R1081000).
pub fn lands_face_down(state: &GameState, instance: &CardInstance, row: Row) -> bool {
    if row != Row::Backrow {
        return false;
    }
    let kind = card_type_of(state, instance);
    kind == CardType::Trap || kind == CardType::FieldTrap
}

/// R227: a card going face-down takes a fresh unseen id, its one protocol handle (R177); going face-down is
/// public (§10.8), so the number leaks nothing. Call it while the card is in no pile; returns the old id
/// (R97).
pub fn fresh_face_down_id(state: &mut GameState, instance: &mut CardInstance) -> String {
    let former = instance.id.clone();
    instance.id = format!("c{}", state.next_id);
    state.next_id += 1;
    // R419: C+ #35's history names the card by its new id.
    rename_in_board_history(state, &former, &instance.id);
    crate::generators::rename_generator(state, &former, &instance.id);
    former
}

/// Where `replace_in_zone` finds the old card.
enum OldPlace {
    Units,
    Backrow,
    Carried,
    Beneath,
}

/// §6.3 Replace on the field: the new card takes the old one's zone, pile place and controller; no summon, so
/// no
/// Lock (§3.2) or R64 reservation refuses it. False if the old card is off the field, else the caller retires
/// it.
pub fn replace_in_zone(state: &mut GameState, old: &CardInstance, replacement: &mut CardInstance) -> bool {
    let old = &live_or(state, old);
    let Zone::Field { player, row, lane } = old.zone else {
        return false;
    };
    let Some(index) = lane_index(lane) else {
        return false;
    };
    let slot = ZoneSlot {
        player,
        row: Row::Backrow,
        lane,
    };
    let place = {
        let side = &state.players[player];
        if row == Row::Units {
            let Some(pile) = side.units.get(index).and_then(Option::as_ref) else {
                return false;
            };
            if !pile.iter().any(|card| card.id == old.id) {
                return false;
            }
            OldPlace::Units
        } else if side
            .backrow
            .get(index)
            .and_then(Option::as_ref)
            .is_some_and(|card| card.id == old.id)
        {
            OldPlace::Backrow
        } else if side
            .carried
            .as_ref()
            .and_then(|carried| carried.get(index))
            .and_then(Option::as_ref)
            .is_some_and(|card| card.id == old.id)
        {
            // R446: the carried Unit's place on its carrier.
            OldPlace::Carried
        } else {
            // B5 E21: a dormant card's place in a backrow pile.
            if !beneath_at(state, slot).iter().any(|card| card.id == old.id) {
                return false;
            }
            OldPlace::Beneath
        }
    };

    replacement.controller = player;
    replacement.zone = old.zone.clone();
    // R3546002: a Transform keeps the size, as Flicker does.
    replacement.giga = old.giga;
    let as_unit = row == Row::Units || is_unit_face(state, replacement);
    if as_unit && replacement.position.is_none() {
        replacement.position = Some(Position::Atk);
    }
    // B3.3 rule 1, R385, R4816000: an arrival from off the field, so as in `place_with` its printed Brittle,
    // Dormant (R1839000, R3556000) and hull memory (R1852000) start.
    start_brittle_on_field(state, replacement, true);
    crate::slumber::start_slumber_on_field(state, replacement, true);
    crate::starship::start_starship_on_field(state, replacement, true, as_unit);

    let placed = replacement.clone();
    match place {
        OldPlace::Units => {
            if let Some(Some(pile)) = state.players[player].units.get_mut(index) {
                for card in pile.iter_mut() {
                    if card.id == old.id {
                        *card = placed.clone();
                    }
                }
            }
        }
        OldPlace::Backrow => {
            state.players[player].backrow[index] = Some(placed);
        }
        OldPlace::Carried => {
            set_carried(&mut state.players[player], lane, Some(placed));
        }
        OldPlace::Beneath => {
            let beneath: Vec<CardInstance> = beneath_at(state, slot)
                .iter()
                .map(|card| {
                    if card.id == old.id {
                        placed.clone()
                    } else {
                        card.clone()
                    }
                })
                .collect();
            set_beneath(&mut state.players[player], lane, beneath);
        }
    }
    true
}

/// `remove_from_field`'s options: `with_pile` is a move that lifts whole piles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RemoveFromFieldOptions {
    pub with_pile: Option<bool>,
}

/// Take a card off the field; the card beneath resumes acting (§3.2), summoning sick (R1829000) and noted
/// against the leaver, with no event (R212). With `with_pile` (#87, #52) nothing resumes.
pub fn remove_from_field(
    state: &mut GameState,
    instance: &CardInstance,
    options: RemoveFromFieldOptions,
) -> bool {
    let with_pile = options.with_pile == Some(true);
    for player in PLAYER_IDS {
        let units = state.players[player].units.len();
        for i in 0..units {
            let Some(pile) = state.players[player].units[i].as_ref() else {
                continue;
            };
            let Some(at) = pile.iter().position(|card| card.id == instance.id) else {
                continue;
            };
            let rest: Vec<CardInstance> = pile
                .iter()
                .filter(|card| card.id != instance.id)
                .cloned()
                .collect();
            let resumed = if at == 0 && !with_pile {
                rest.first().map(|card| card.id.clone())
            } else {
                None
            };
            state.players[player].units[i] = if rest.is_empty() { None } else { Some(rest) };
            if let Some(id) = &resumed {
                stamp_uncovered(state, id);
            }
            note_uncovered(state, &instance.id, resumed.as_deref());
            return true;
        }
        let backrow = state.players[player].backrow.len();
        for i in 0..backrow {
            let lane = i as i32 + 1;
            let slot = ZoneSlot {
                player,
                row: Row::Backrow,
                lane,
            };
            if state.players[player].backrow[i]
                .as_ref()
                .is_some_and(|card| card.id == instance.id)
            {
                // B5 E21: the card beneath a backrow pile's top resumes, as in a unit pile (§3.2, R212).
                let mut beneath: Vec<CardInstance> = beneath_at(state, slot).to_vec();
                let resumed = if beneath.is_empty() {
                    None
                } else {
                    Some(beneath.remove(0))
                };
                let resumed_id = resumed.as_ref().map(|card| card.id.clone());
                let side = &mut state.players[player];
                side.backrow[i] = resumed;
                set_beneath(side, lane, beneath);
                let noted = if with_pile { None } else { resumed_id };
                if let Some(id) = &noted {
                    stamp_uncovered(state, id);
                }
                note_uncovered(state, &instance.id, noted.as_deref());
                return true;
            }
            if state.players[player]
                .carried
                .as_ref()
                .and_then(|carried| carried.get(i))
                .and_then(Option::as_ref)
                .is_some_and(|card| card.id == instance.id)
            {
                set_carried(&mut state.players[player], lane, None);
                note_uncovered(state, &instance.id, None);
                return true;
            }
            let beneath = beneath_at(state, slot);
            if beneath.iter().any(|card| card.id == instance.id) {
                let kept: Vec<CardInstance> = beneath
                    .iter()
                    .filter(|card| card.id != instance.id)
                    .cloned()
                    .collect();
                set_beneath(&mut state.players[player], lane, kept);
                note_uncovered(state, &instance.id, None);
                return true;
            }
        }
    }
    false
}

/// R1829000: a card a pile uncovers is summoning sick as if it entered this turn (§4.1, R83's Reborn body),
/// keeping its exertion; it never left its zone (R175). No event (R212).
fn stamp_uncovered(state: &mut GameState, instance_id: &str) {
    let turn = state.turn;
    if let Some(card) = find_instance_mut(state, instance_id) {
        card.summoned_turn = Some(turn);
    }
}

/// R1829000: the card under `card` when it tops a unit or backrow pile, else `None` (a carried Unit too,
/// R446).
fn next_beneath(state: &GameState, card: &CardInstance) -> Option<String> {
    let at = slot_of(state, card)?;
    if card_at(state, at).is_none_or(|top| top.id != card.id) {
        return None;
    }
    beneath_at(state, at).first().map(|below| below.id.clone())
}

/// The off-field zones a card can move to ("hand" | "library" | "graveyard" | "exile"), not a
/// `wire::string_union!`, which would export this non-wire type to the web (SURFACE §5.1).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum OffFieldZone {
    Hand,
    Library,
    Graveyard,
    Exile,
}

impl OffFieldZone {
    /// Every off-field zone, in the order `remove_from_any_zone` searches them.
    pub const ALL: &'static [OffFieldZone] = &[
        OffFieldZone::Hand,
        OffFieldZone::Library,
        OffFieldZone::Graveyard,
        OffFieldZone::Exile,
    ];

    /// The literal, as serde writes it.
    pub fn as_str(self) -> &'static str {
        match self {
            OffFieldZone::Hand => "hand",
            OffFieldZone::Library => "library",
            OffFieldZone::Graveyard => "graveyard",
            OffFieldZone::Exile => "exile",
        }
    }

    pub fn zone_name(self) -> ZoneName {
        match self {
            OffFieldZone::Hand => ZoneName::Hand,
            OffFieldZone::Library => ZoneName::Library,
            OffFieldZone::Graveyard => ZoneName::Graveyard,
            OffFieldZone::Exile => ZoneName::Exile,
        }
    }

    pub fn zone_for(self, player: PlayerId) -> Zone {
        match self {
            OffFieldZone::Hand => Zone::Hand { player },
            OffFieldZone::Library => Zone::Library { player },
            OffFieldZone::Graveyard => Zone::Graveyard { player },
            OffFieldZone::Exile => Zone::Exile { player },
        }
    }
}

/// The owner's pile a card lands in (R12); one reaching a graveyard from the field or a play was made its
/// keeper's first (R2618000).
fn pile_for(side: &mut PlayerState, zone: OffFieldZone) -> &mut Vec<CardInstance> {
    match zone {
        OffFieldZone::Hand => &mut side.hand,
        OffFieldZone::Library => &mut side.library,
        OffFieldZone::Graveyard => &mut side.graveyard,
        OffFieldZone::Exile => &mut side.exile,
    }
}

/// Take a card out of wherever it is, updating `instance` to the card as it left (one leaving a graveyard
/// loses
/// its end-of-turn return).
pub fn remove_from_any_zone(state: &mut GameState, instance: &mut CardInstance) {
    *instance = live_or(state, instance);
    if remove_from_field(state, instance, RemoveFromFieldOptions::default()) {
        return;
    }
    for player in PLAYER_IDS {
        for zone in OffFieldZone::ALL.iter().copied() {
            let pile = pile_for(&mut state.players[player], zone);
            let Some(at) = pile.iter().position(|card| card.id == instance.id) else {
                continue;
            };
            pile.remove(at);
            // R212: a move of a card that left a pile's top ends that removal's Stack note.
            note_moved(state, &instance.id);
            // R1140: a card leaving a hand ends the stay a hand watch aimed at.
            if zone == OffFieldZone::Hand {
                forget_hand_watch(state, &instance.id);
            }
            // R155: §5.1's end-of-turn return belongs to a Spell its own play landed in the graveyard
            // (§10.5 step 7); leaving spends it, so one put back this turn (by a discard, #76) stays (R153).
            if zone == OffFieldZone::Graveyard {
                instance.return_to_hand_at_end_of_turn = None;
                // R429, R766: and so does the return's noted price.
                crate::resolve::forget_return_price(instance);
            }
            return;
        }
        // §10.5 step 4 parks a card here mid-play; unsearched, a Spell sent to the graveyard would be in both
        // piles.
        let resolving = &mut state.players[player].resolving;
        if let Some(at) = resolving.iter().position(|card| card.id == instance.id) {
            resolving.remove(at);
            note_moved(state, &instance.id);
            return;
        }
    }
}

/// R78: leaving the field resets an instance (costMod, costOverride and radiant persist), as R215 does a hand
/// or
/// library card reaching a graveyard or exile, or one done resolving; the price is `reset_price`'s (R766).
/// `tuning`, `brittle`, `enchantments` (R385, R386, B5 E39), `chinese` (R1300) and granted tags (R923)
/// persist,
/// save a Brittle count that crumbled its card (R441).
pub fn reset_instance(instance: &mut CardInstance) {
    drop_spent_brittle(instance);
    instance.damage = 0;
    instance.buffs = AttackHealth { attack: 0, health: 0 };
    instance.granted_keywords = Vec::new();
    // ME-GRANT (MD-D13): granted Death abilities go as it leaves the field (R78).
    instance.grants = None;
    instance.vanilla = false;
    instance.counters = Counters::default();
    instance.memory = Default::default();
    instance.exertion = Exertion {
        attacked: false,
        switched: false,
        attacks: None,
    };
    instance.controller = instance.owner;
    instance.position = None;
    instance.summoned_turn = None;
    instance.stats_override = None;
    instance.armor_override = None;
    instance.taunt_suppressed_turn = None;
    // R4587000: a this-turn buff is the stay's, gone with R78's reset.
    instance.turn_buff = None;
    // R5237001: and so is a grant for N turns.
    instance.timed_buffs = None;
    instance.face_up = None;
    instance.revealed = None;
    instance.last_damaged_by = None;
    instance.x = None;
    instance.embiggened = None;
    instance.divine_shield_spent = None;
    instance.marked_destroyed = None;
    instance.marked_exiled = None;
    instance.unpreventable_destroy = None;
    instance.reborn_spent = None;
    // B5 E35: Berserk too goes as it leaves (R78).
    instance.berserk = None;
    // R3536000: so is Evolved; a card back may evolve again.
    instance.evolved = None;
    // R3546000: so is GIGA; a card back enters at its new size.
    instance.giga = None;
    // R1174000: so is Frozen.
    instance.frozen = None;
    // R3548001: so is the Woozy stamp; a card back is stamped again.
    instance.woozy = None;
    // R5238001: and a secret grant's disguise, with its hidden keyword.
    instance.shown_to_opponent = None;
    // R5236004: and spent Durability; a card back is full.
    instance.durability_spent = None;
    // R1839000: and Dormant, which a printing card starts again on its next entry.
    instance.slumber = None;
    // R1852000: and a Starship's memory, which its hull restarts on its next entry.
    instance.starship = None;
    // R1040, R1045: a card set as a Trap is its printed card again.
    instance.set_as = None;
    // R3554003, R3554007: so are its slash half and its damage chains.
    instance.half = None;
    instance.shared_chain = None;
    instance.split_chain = None;
    // R4591000, R4591001: and a set Attack and Containment.
    instance.attack_this_turn = None;
    instance.contained = None;
}

/// R766 (#473): a card reaching a graveyard or exile costs its printed cost again (R65), a fused card its
/// fused
/// definition's (R77): `costMod`, `costOverride`, the Embiggened price (R1181003) and the no-premium mark
/// (R4350000) go; Radiant, `tuning`, counts, enchantments and tags (R1300, R923) stay.
pub fn reset_price(instance: &mut CardInstance) {
    instance.cost_mod = 0;
    instance.cost_override = None;
    instance.embiggen_cost_override = None;
    instance.no_embiggen_premium = None;
    // R1848003: and a set X, part of the price.
    instance.fixed_x = None;
}

/// R174: drop the delayed effects watching a card leaving the field (`DelayedEffect.watch`): what returns
/// under
/// its id is new (R78, R83), and one aimed at the old fizzles (R76).
fn forget_watchers(state: &mut GameState, instance_id: &str) {
    if !state
        .delayed
        .iter()
        .any(|effect| effect.watch.as_deref() == Some(instance_id))
    {
        return;
    }
    state
        .delayed
        .retain(|effect| effect.watch.as_deref() != Some(instance_id));
}

/// R1140: a card leaving a hand ends its stay there: each `DelayedEffect.handWatch` on it (Meditative #76)
/// stops and one left watching nothing is dropped, so a card back in hand is an unwatched new stay (R174)
/// whose
/// mark goes at the next `marks::sweep_marks`. Every hand removal calls it,
/// `play_steps::take_from_play_source`
/// included.
pub fn forget_hand_watch(state: &mut GameState, instance_id: &str) {
    if !state.delayed.iter().any(|effect| {
        effect
            .hand_watch
            .as_ref()
            .is_some_and(|ids| ids.iter().any(|id| id == instance_id))
    }) {
        return;
    }
    for effect in &mut state.delayed {
        if let Some(ids) = effect.hand_watch.as_mut() {
            ids.retain(|id| id != instance_id);
        }
    }
    state
        .delayed
        .retain(|effect| effect.hand_watch.as_ref().is_none_or(|ids| !ids.is_empty()));
}

/// The zones a queue entry names when the card answered from the field (`triggers::queue_trigger`).
const FIELD_TRIGGER_ZONES: &[&str] = &["field", "backrow"];

/// R174: drop the triggers and turn hooks this card queued on the field: what returns under its id is reset
/// (R78, R83), so an entry queued before it left (#91, #37's start-of-turn hook) never acts on it, as a
/// graveyard card answers none (R153).
fn forget_queued_triggers(state: &mut GameState, instance_id: &str) {
    let owned = |entry: &QueuedTrigger| {
        entry.instance_id == instance_id
            && entry
                .resume
                .data
                .get("zone")
                .and_then(Value::as_str)
                .is_some_and(|zone| FIELD_TRIGGER_ZONES.contains(&zone))
    };
    if !state.trigger_queue.iter().any(owned) {
        return;
    }
    state.trigger_queue.retain(|entry| !owned(entry));
}

/// R86: a card ceases to exist (a Transform, R35; fused away, R77; a unit token off the field, R11), in no
/// pile
/// after (`{ z: "gone" }`). Doing so on the field is leaving it (R174): the departure counts, so a later trap
/// in
/// the dispatch sees a play Sheepish made a Sheep as out of play (`traps::standing_event`), and its stay's
/// delayed effects and triggers end.
pub fn cease_to_exist(state: &mut GameState, instance: &mut CardInstance) {
    *instance = live_or(state, instance);
    let was_on_field = instance.zone.z() == ZoneName::Field;
    remove_from_any_zone(state, instance);
    if was_on_field {
        left_the_field(state, &instance.id);
    }
    instance.zone = Zone::Gone {
        player: instance.owner,
    };
}

/// R174: what leaving the field ends: the stay, delayed effects watching it, triggers it queued and an
/// animated
/// card's home zone (B3.1 rule 6).
fn left_the_field(state: &mut GameState, instance_id: &str) {
    note_field_exit(state, instance_id);
    forget_watchers(state, instance_id);
    forget_queued_triggers(state, instance_id);
    release_home(state, instance_id);
}

/// §2.3: X and the embiggen price are chosen at play and stored on the instance; outside play an X card costs
/// 0
/// and an embiggen card its base price (R65). So a Spell leaving the resolving zone drops them, as R78's
/// reset
/// does a permanent's, or #24 would return to hand at its last X.
fn end_play_choices(instance: &mut CardInstance) {
    instance.x = None;
    instance.embiggened = None;
    // R3554003: and the half its cast chose, as R78's reset does.
    instance.half = None;
}

/// What `move_to_zone` did. `Replaced` (B5 E5, R460): a replacement sent a graveyard-bound card to exile or
/// its
/// library's bottom (`report_graveyard_landing` says which).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub enum MoveResult {
    Moved,
    Vanished,
    Replaced,
}

// B5 E5: "would go to a graveyard" (damage and combat)

/// Where a replacement sends a card that would go to a graveyard (B5 E5; Classic #28, #50, #60).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GraveyardRedirect {
    Exile,
    LibraryBottom,
}

/// Exile one card, the step every exile shares (§6.3 Exile): a card reaching the pile feeds the exile counter
/// (R55), a unit token ceases to exist uncounted (R11), and `exiled` reports either; no Death trigger (§6.3's
/// Exile row).
pub fn exile_to_pile(sink: &mut EngineSink<'_>, mut card: CardInstance) {
    if move_to_zone(
        sink.state,
        &mut card,
        OffFieldZone::Exile,
        MoveToZoneOptions::default(),
    ) == MoveResult::Moved
    {
        sink.state.counters.exiled += 1;
    }
    sink.events.push(GameEvent::Exiled {
        instance_id: card.id,
        def_id: card.def_id,
        owner: card.owner,
    });
}

/// B5 E5: the event a graveyard-bound move reports once landed: `enteredGraveyard`, `exiled` (replaced) or
/// `shuffledIn` (library bottom), none for a vanished token (R11). Every path to a graveyard reports here.
pub fn report_graveyard_landing(sink: &mut EngineSink<'_>, instance: &CardInstance, result: MoveResult) {
    if result == MoveResult::Vanished {
        return;
    }
    let instance_id = instance.id.clone();
    let def_id = instance.def_id.clone();
    let owner = instance.owner;
    match instance.zone.z() {
        ZoneName::Graveyard => sink.events.push(GameEvent::EnteredGraveyard {
            instance_id,
            def_id,
            owner,
        }),
        ZoneName::Exile => sink.events.push(GameEvent::Exiled {
            instance_id,
            def_id,
            owner,
        }),
        ZoneName::Library => {
            let position = sink.state.players[owner]
                .library
                .iter()
                .position(|card| card.id == instance.id)
                .map_or(-1, |at| at as i32);
            sink.events.push(GameEvent::ShuffledIn {
                player: owner,
                instance_id,
                def_id,
                position,
                creator: None,
            });
        }
        _ => {}
    }
}

/// Where `move_to_zone` puts a card in a library.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LibraryPosition {
    Top,
    Bottom,
    /// An index from the top, clamped to the library.
    At(i32),
}

/// `move_to_zone`'s options: where in a library, `hand_left` for a hand's left end (R3558000), `keep_state`
/// to
/// skip R78's reset.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MoveToZoneOptions {
    pub position: Option<LibraryPosition>,
    pub hand_left: Option<bool>,
    pub keep_state: Option<bool>,
}

/// R2618000: whose graveyard a card lands in when not its owner's: its controller's, leaving the field (the
/// side
/// it was on) or the resolving zone (its player, or the thief who took it off the stack, E2, whose full hand
/// burns it). It lands as theirs, as a Bounce makes a card its controller's (R747), so a replacement (B5 E5,
/// R460) reads that player's card. `None` for any other move: the owner's pile (R12).
fn graveyard_keeper(instance: &CardInstance, zone: OffFieldZone) -> Option<PlayerId> {
    match (zone, &instance.zone) {
        (OffFieldZone::Graveyard, Zone::Field { .. } | Zone::Resolving { .. }) => Some(instance.controller),
        _ => None,
    }
}

/// Move a card to one of its owner's off-field zones; a unit token ceases to exist instead (R11). One
/// graveyard-bound from the field or resolving zone is its keeper's first (R2618000).
///
/// R151's arrival hook is not here: its roll needs the match rng, which a mid-action rebuild from seed and
/// cursor would repeat. It lives in the sink-holding funnels, `draw::add_to_hand` and
/// `draw::shuffle_into_library`.
pub fn move_to_zone(
    state: &mut GameState,
    instance: &mut CardInstance,
    zone: OffFieldZone,
    options: MoveToZoneOptions,
) -> MoveResult {
    *instance = live_or(state, instance);
    let from = instance.zone.z();
    let was_on_field = from == ZoneName::Field;
    let token = is_unit_token(state, instance);
    let keeper = graveyard_keeper(instance, zone);
    remove_from_any_zone(state, instance);
    // R174: leaving the field ends the stay.
    if was_on_field {
        left_the_field(state, &instance.id);
    }
    if from == ZoneName::Resolving {
        end_play_choices(instance);
    }

    // R11: a unit token ceases to exist off the field, and a unit-token card when it would reach a graveyard
    // or
    // exile or leave a hand or library (#75) "other than by being drawn or played" (neither comes here). A
    // copy
    // shuffled into the library it was made in stays put and lives (R34).
    let left_hand_or_library = (from == ZoneName::Hand || from == ZoneName::Library)
        && zone.zone_name() != from
        && !(from == ZoneName::Library && zone == OffFieldZone::Hand);
    if token
        && (was_on_field
            || from == ZoneName::Resolving
            || zone == OffFieldZone::Graveyard
            || zone == OffFieldZone::Exile
            || left_hand_or_library)
    {
        // R86: it ceased to exist: "gone", not exiled.
        instance.zone = Zone::Gone {
            player: instance.owner,
        };
        return MoveResult::Vanished;
    }

    // R215: a hand or library card reaching a graveyard or exile gets R78's reset too, coming back printed
    // (#89's
    // hand buffs, #98's rolled power, R151); so does one landing from the resolving zone (§10.5 step 7):
    // a #95
    // cast (R87) carries no link of its chain (R28) into a play of its own.
    // R2618000: it lands as its keeper's own, before R78's reset returns control to its owner.
    if let Some(keeper) = keeper {
        crate::origin::note_origin(crate::recursion_log::kept(state), instance);
        instance.owner = keeper;
    }
    let to_graveyard_or_exile = zone == OffFieldZone::Graveyard || zone == OffFieldZone::Exile;
    let pile_to_pile = (from == ZoneName::Hand || from == ZoneName::Library) && to_graveyard_or_exile;
    let landed = from == ZoneName::Resolving;
    // R3920000: a card evolved in a pile (R3566004) reaches a hand or library printed, its Evolve left
    // behind.
    let evolved_back = (from == ZoneName::Graveyard || from == ZoneName::Exile)
        && (zone == OffFieldZone::Hand || zone == OffFieldZone::Library)
        && instance.evolved == Some(true);
    if (was_on_field || pile_to_pile || landed || evolved_back) && options.keep_state != Some(true) {
        reset_instance(instance);
    }
    // R766 (#473): one reaching a graveyard or exile from elsewhere costs its printed cost again
    // (`reset_price`);
    // a price given on the way to a hand or library stays (R215, R742's gift, R78's bounce); a redirected
    // card
    // lands as the graveyard would have it.
    if to_graveyard_or_exile && from != zone.zone_name() && options.keep_state != Some(true) {
        reset_price(instance);
    }

    let owner = instance.owner;
    // B5 E5, R460: a graveyard-bound card may be redirected once off its zone, landing reset as above; an
    // exile
    // counts (R55), and no unit token gets here (R11).
    let redirect = if zone == OffFieldZone::Graveyard {
        crate::replacements::graveyard_redirect_for(state, instance)
    } else {
        None
    };
    if let Some(redirect) = redirect {
        match redirect {
            GraveyardRedirect::Exile => {
                instance.zone = Zone::Exile { player: owner };
                state.players[owner].exile.push(instance.clone());
                state.counters.exiled += 1;
            }
            GraveyardRedirect::LibraryBottom => {
                instance.zone = Zone::Library { player: owner };
                // R311: openly, into a pile both players read.
                show_to_owner(instance);
                state.players[owner].library.push(instance.clone());
            }
        }
        return MoveResult::Replaced;
    }

    instance.zone = zone.zone_for(owner);
    let placed = instance.clone();
    let pile = pile_for(&mut state.players[owner], zone);
    match (zone, options.position) {
        (OffFieldZone::Library, Some(at)) if at != LibraryPosition::Top => {
            let index = match at {
                LibraryPosition::At(n) => n.clamp(0, pile.len() as i32) as usize,
                _ => pile.len(),
            };
            pile.insert(index, placed);
        }
        (OffFieldZone::Library, _) => pile.insert(0, placed),
        // R3558000: a card sent to the left end goes first.
        (OffFieldZone::Hand, _) if options.hand_left == Some(true) => pile.insert(0, placed),
        _ => pile.push(placed),
    }
    MoveResult::Moved
}

/// Every unit acting for this player: unit zone tops in lane order (§3.2), carried Units (R446), then those
/// standing in its backrow (R1081000). A Dormant card is none (R1839000): it fills its zone
/// (`units_on_field_of`), unseen by Unit reads until it awakens.
pub fn active_units_of(state: &GameState, player: PlayerId) -> Vec<&CardInstance> {
    let mut units = units_on_field_of(state, player);
    // R1839000: the one walk dropping Dormant cards, only when a board has one.
    if units.iter().any(|unit| unit.slumber.is_some()) {
        units.retain(|unit| unit.slumber.is_none());
    }
    units
}

/// R1839000: `active_units_of` with Dormant cards kept, for rules that see them (the countdown,
/// `slumber::awaken_at_turn_start`). Room is read off the zone (`is_open`, `takes_move`) either way.
pub fn units_on_field_of(state: &GameState, player: PlayerId) -> Vec<&CardInstance> {
    // Read off the rows, not via `slots_of` and `card_at`: the auras ask on every unit read
    // (`layers::aura_sources`), so it builds only what it returns (#188).
    let side = &state.players[player];
    let mut units: Vec<&CardInstance> = Vec::new();
    for lane in 1..=UNIT_ZONES {
        let top = lane_index(lane)
            .and_then(|index| side.units.get(index))
            .and_then(Option::as_ref)
            .and_then(|pile| pile.first());
        // R4665000: a card lying on a unit zone is no Unit.
        if let Some(top) = top
            && !lies_on_unit_zone(state, top)
        {
            units.push(top);
        }
    }
    units.extend(side.carried.iter().flatten().filter_map(Option::as_ref));
    units.extend(standing_units_of(state, player));
    units
}

/// R1081000: whether a backrow zone's top card is a Unit standing there (a Flying Unit played into it). A
/// field
/// Unit has a position and a face-down card none, so position is checked first: this read, on every unit
/// walk,
/// stays off Trap definitions and a redacted state's `ai:hidden` placeholder. A set Cloaked Unit is its Trap
/// (`card_type_of`).
pub fn is_standing_unit(state: &GameState, card: &CardInstance) -> bool {
    card.position.is_some() && card_type_of(state, card) == CardType::Unit
}

/// R1081000: whether `card` is a Unit standing in a backrow zone, not a carried one (`is_standing_unit` alone
/// cannot tell), for a mover to set it down standing again.
pub fn stands_in_backrow(state: &GameState, card: &CardInstance) -> bool {
    match card.zone {
        Zone::Field {
            player,
            row: Row::Backrow,
            ..
        } => standing_units_of(state, player)
            .iter()
            .any(|standing| standing.id == card.id),
        _ => false,
    }
}

/// R1081000: whether `card` is a Unit in its own field zone (a unit zone, or standing in the backrow), as
/// "your
/// Units" reads ask; a carried Unit is not (R446).
pub fn in_units_row_or_standing(state: &GameState, card: &CardInstance) -> bool {
    // R4665000: a card lying on a unit zone is no Unit.
    (matches!(card.zone, Zone::Field { row: Row::Units, .. }) && !lies_on_unit_zone(state, card))
        || stands_in_backrow(state, card)
}

/// R1081000: whether `neighbour` is adjacent to `origin` for an effect or a Cleave: beside a Unit standing in
/// the backrow, only another standing Unit, never a Trap or Field Spell (§3.1 Adjacent, §4.4 step 10).
/// R4665000: never a card lying on a unit zone; "the permanents beside" a pick read `is_adjacent_permanent`.
/// `adjacent` only names zones.
pub fn is_adjacent_card(state: &GameState, origin: &CardInstance, neighbour: &CardInstance) -> bool {
    !lies_on_unit_zone(state, neighbour) && is_adjacent_permanent(state, origin, neighbour)
}

/// §3.1, R2198003: whether `neighbour` is among "the permanents beside" `origin` (Core #34's Radiant, a
/// Spell's
/// Cleave on a board pick): R1081000's rule beside a standing Unit; a card lying on a unit zone counts, as
/// the
/// Field Spell it is (R4665000).
pub fn is_adjacent_permanent(state: &GameState, origin: &CardInstance, neighbour: &CardInstance) -> bool {
    !stands_in_backrow(state, origin) || is_standing_unit(state, neighbour)
}

/// R1081000: the Units standing in `player`'s backrow, in lane order, walked after unit zones' and carriers'.
pub fn standing_units_of(state: &GameState, player: PlayerId) -> Vec<&CardInstance> {
    let side = &state.players[player];
    (1..=BACKROW_ZONES)
        .filter_map(|lane| {
            lane_index(lane)
                .and_then(|index| side.backrow.get(index))
                .and_then(Option::as_ref)
        })
        .filter(|top| is_standing_unit(state, top))
        .collect()
}

/// R4665000: the cards (Field Spells, no Units) lying on `player`'s unit zones in lane order, walked after
/// the
/// backrow lanes.
pub fn lying_on_unit_zones_of(state: &GameState, player: PlayerId) -> Vec<&CardInstance> {
    slots_of(player, Row::Units)
        .into_iter()
        .filter_map(|slot| card_at(state, slot))
        .filter(|top| lies_on_unit_zone(state, top))
        .collect()
}

/// Where `acting_on` lists a Unit standing in a backrow zone (R1081000).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StandingAt {
    /// Among the side's Units, after its carriers' (R68's trigger order, `triggers::holder_sites`).
    AmongUnits,
    /// At its own backrow lane, the slot order counts, picks and offers walk.
    ItsLane,
}

/// R68, R446, R1081000, R1824000: every card acting on `player`'s side once: unit zone tops in lane order,
/// carried Units, then backrow tops, a standing Unit where `standing` puts it; never a dormant card (§3.2,
/// R13). It reads no text (callers drop what sleeps); `layers::aura_sources` walks the same `ItsLane` order
/// off
/// the rows (#188).
pub fn acting_on(state: &GameState, player: PlayerId, standing: StandingAt) -> Vec<&CardInstance> {
    let side = &state.players[player];
    let among_units = standing == StandingAt::AmongUnits;
    let mut out: Vec<&CardInstance> = Vec::new();
    for lane in 1..=UNIT_ZONES {
        if let Some(top) = lane_index(lane)
            .and_then(|index| side.units.get(index))
            .and_then(Option::as_ref)
            .and_then(|pile| pile.first())
        {
            out.push(top);
        }
    }
    out.extend(side.carried.iter().flatten().filter_map(Option::as_ref));
    if among_units {
        out.extend(standing_units_of(state, player));
    }
    for lane in 1..=BACKROW_ZONES {
        if let Some(top) = lane_index(lane)
            .and_then(|index| side.backrow.get(index))
            .and_then(Option::as_ref)
            && !(among_units && is_standing_unit(state, top))
        {
            out.push(top);
        }
    }
    out
}

/// §3.2, R13: the Units dormant beneath `player`'s pile tops, unit zones' lane by lane, then backrow zones'
/// (a
/// standing Unit a Stack card buried, R1081000).
pub fn dormant_units_of(state: &GameState, player: PlayerId) -> Vec<&CardInstance> {
    let side = &state.players[player];
    side.units
        .iter()
        .flatten()
        .flat_map(|pile| pile.iter().skip(1))
        .chain(
            side.backrow_piles
                .iter()
                .flatten()
                .flatten()
                .filter(|beneath| is_standing_unit(state, beneath)),
        )
        .collect()
}

/// §3.2, R13: a card dormant under a pile's top: nothing targets it, and an effect aimed at it fizzles
/// (R174).
pub fn is_buried(state: &GameState, instance: &CardInstance) -> bool {
    let Zone::Field { player, row, lane } = instance.zone else {
        return false;
    };
    let slot = ZoneSlot { player, row, lane };
    // B5 E21: a backrow pile's dormant cards are buried the same way; the top and a carrier's Unit act.
    if row == Row::Backrow {
        return beneath_at(state, slot).iter().any(|card| card.id == instance.id);
    }
    card_at(state, slot).is_none_or(|top| top.id != instance.id)
}

/// §3.2, R446: whether a card acts on the field: a pile's top or a carried Unit, never one beneath; a Dormant
/// card acts only to awaken (R1839000, `slumber::acts_to_awaken`).
pub fn acts_on_field(state: &GameState, instance: &CardInstance) -> bool {
    instance.zone.z() == ZoneName::Field && instance.slumber.is_none() && !is_buried(state, instance)
}

/// R64, R1136000: "fill your board" takes every unit zone a move may (`takes_move`), left to right.
pub fn fill_board_zones(state: &GameState, player: PlayerId) -> Vec<ZoneSlot> {
    slots_of(player, Row::Units)
        .into_iter()
        .filter(|slot| takes_move(state, slot) && !crate::geometry::in_hole(state, *slot))
        .collect()
}

pub fn slot_of(_state: &GameState, instance: &CardInstance) -> Option<ZoneSlot> {
    match instance.zone {
        Zone::Field { player, row, lane } => Some(ZoneSlot { player, row, lane }),
        _ => None,
    }
}

// Moves inside the field: Animated (B3.1, R383), a carrier's Unit (R446), Flicker (B5 E22, R444)

/// B3.1 rules 2 and 5, R446: move a card acting in its side's backrow (Animated, or a carried Unit) into an
/// open
/// unit zone there without leaving the field (no R78 reset or departure, R174); a card beneath resumes
/// (§3.2).
/// False, changing nothing, if it cannot.
pub fn step_into_unit_zone(state: &mut GameState, card: &CardInstance, to: impl Into<ZoneSlot>) -> bool {
    let to = to.into();
    let mut moving = live_or(state, card);
    // R3546003: a GIGA never steps rows; it moves only whole.
    if crate::giga::is_giga(&moving) {
        return false;
    }
    let Some(from) = slot_of(state, &moving) else {
        return false;
    };
    if from.row != Row::Backrow || to.row != Row::Units {
        return false;
    }
    if from.player != to.player || !acts_on_field(state, &moving) || !takes_move(state, to) {
        return false;
    }
    // R1829000: stepping out alone uncovers the card beneath.
    let uncovered = next_beneath(state, &moving);
    remove_from_field(
        state,
        &moving,
        RemoveFromFieldOptions {
            with_pile: Some(true),
        },
    );
    if let Some(id) = &uncovered {
        stamp_uncovered(state, id);
    }
    place_on_field(state, &mut moving, to, PlaceOnFieldOptions::default())
}

/// B3.1 rule 6: move a card acting in a unit zone into its side's backrow without leaving the field. `to`
/// must
/// be unheld and empty or, with `stack`, a zone a Stack card may top (B5 E21), Locked or not (R688); the
/// caller
/// first releases the card's home. False, changing nothing, if not.
pub fn step_into_backrow(
    state: &mut GameState,
    card: &CardInstance,
    to: impl Into<ZoneSlot>,
    stack: bool,
) -> bool {
    let to = to.into();
    let mut moving = live_or(state, card);
    // R3546003: a GIGA never steps rows; it moves only whole.
    if crate::giga::is_giga(&moving) {
        return false;
    }
    let Some(from) = slot_of(state, &moving) else {
        return false;
    };
    if from.row != Row::Units || to.row != Row::Backrow {
        return false;
    }
    if from.player != to.player || !acts_on_field(state, &moving) {
        return false;
    }
    let takes = if is_empty(state, to) {
        takes_move(state, to)
    } else {
        stack && accepts_stack_card(state, to, AcceptsStackCardOptions { move_: Some(true) })
    };
    if !takes {
        return false;
    }
    // R1829000: stepping out alone uncovers the card beneath.
    let uncovered = next_beneath(state, &moving);
    remove_from_field(
        state,
        &moving,
        RemoveFromFieldOptions {
            with_pile: Some(true),
        },
    );
    if let Some(id) = &uncovered {
        stamp_uncovered(state, id);
    }
    place_on_field(state, &mut moving, to, PlaceOnFieldOptions { stack: Some(stack) })
}

/// B5 E22: the card leaves the field and re-enters its zone at once, in the same pile place. Leaving is
/// leaving
/// (R174, home released, R78's reset); re-entering is entering: summoning sick (R83), in Attack Position, its
/// Brittle starting (R441). Passing through no other pile, a unit token comes back (R444, R175). The caller
/// emits the events; false for a card not acting on the field.
pub fn flicker_in_place(state: &mut GameState, card: &CardInstance) -> bool {
    let current = live_or(state, card);
    let Zone::Field { player, row, .. } = current.zone else {
        return false;
    };
    if !acts_on_field(state, &current) {
        return false;
    }
    left_the_field(state, &current.id);
    let turn = state.turn;
    let unit_face = row == Row::Units || is_unit_face(state, &current);
    // R1040: a card set as a Trap re-enters as one; no Unit or Spell face stands there alone.
    let set_as = current.set_as.filter(|_| row == Row::Backrow);
    // R444, R175: an X/X token's summoned face survives the reset; R1185002's later Set Stats does not.
    let token_face = summoned_token_face(state, &current);
    if let Some(live) = find_instance_mut(state, &current.id) {
        forget_set_stats(live);
        reset_instance(live);
        // R3546002: Flicker keeps the size R78's reset takes off.
        live.giga = current.giga;
        if let Some(face) = token_face {
            live.stats_override = face.stats_override;
            live.armor_override = face.armor_override;
        }
        live.set_as = set_as;
        live.controller = player;
        live.summoned_turn = Some(turn);
        if unit_face {
            live.position = Some(Position::Atk);
        }
    }
    // B3.3 rule 1, R441: re-entering is entering: a printed Brittle starts afresh, a held count's cycle
    // restarts
    // (`place_with`).
    let mut back = live_or(state, &current);
    start_brittle_on_field(state, &mut back, true);
    if let Some(live) = find_instance_mut(state, &current.id) {
        live.brittle = back.brittle;
    }
    true
}
