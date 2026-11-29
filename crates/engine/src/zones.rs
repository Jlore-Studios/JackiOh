//! Zones, lanes, adjacency, the two rotation rings, locks and Stack piles (SPEC §3).
//! These are the only places a card changes zone; effects (M3-T1) call them and emit the events.
//!
//! A mover that takes a card off its zone (`move_to_zone`, `remove_from_any_zone`, `cease_to_exist`)
//! first brings its `&mut CardInstance` up to date with the state's card under that id, so the caller
//! holds the card as it landed; one that sets a card down (`place_on_field`) stores a copy as handed;
//! one that changes a card where it stands (`step_into_unit_zone`, `flicker_in_place`) works on the
//! state's card under that id. A graveyard redirect is asked of `replacements` (SURFACE §6.6).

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

/// So a slot argument takes `slot` or `&slot` alike (`impl Into<ZoneSlot>`).
impl From<&ZoneRef> for ZoneRef {
    fn from(slot: &ZoneRef) -> ZoneRef {
        *slot
    }
}

fn lane_index(lane: i32) -> Option<usize> {
    usize::try_from(lane - 1).ok()
}

/// The card under `card`'s id as the state holds it (a caller's copy may be older), else `card`.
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

/// §3.1, Classic #22, R685: the midlane, the center lane of `lanes` (both when even), Locked or not.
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

/// R685: the midlane lanes of a player's own board, for card scripts (M3-T1).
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

/// §3.1: lane N-1 and N+1 on the same side and row, never across sides.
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

/// R14: one ring per row. From the rotating player's seat it runs their lane 1 to 5, then the
/// opponent's lane 5 down to 1, and back. "Right" is one step forward along that order.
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

/// B5 E20: clear the flag; its occupant is unaffected. R688: Unlock only re-opens the zone for plays.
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
    // R3546000: a zone a GIGA covers holds no card, but nothing enters it either.
    // R3554002: nor does a zone the slash voided.
    card_at(state, slot).is_none()
        && (slot.row == Row::Units || carried_at(state, slot).is_none())
        && crate::giga::covering(state, slot).is_none()
        && !crate::geometry::is_void(state, slot)
}

// Backrow piles and carried Units (docs/classic-sets.md B5 E21, R446, R447)

/// B5 E21: the dormant cards beneath a backrow zone's top card, top first; empty when none.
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

/// B5 E21, R446: a backrow card whose text lets a Unit be played on top of it (`carrier`, or Classic+
/// #33 Ivory Tower's `fuses_carried`, R653). Vanilla takes it with the text (§6.3, R115).
pub fn is_carrier(state: &GameState, card: &CardInstance) -> bool {
    // R1487000: a face-down card's text sleeps until it is revealed or face-up.
    if crate::preview::lasting_text_dormant(state, card) {
        return false;
    }
    let flags = flags_of(state, card);
    flags.carrier == Some(true) || flags.fuses_carried == Some(true)
}

/// R653: where a `fuses_carried` carrier notes, by id, the Unit stacked onto it this stay. Memory, so
/// R78 clears it as the card leaves the field, and a Fuse that keeps the carrier keeps it (R77).
const STACKED_KEY: &str = "__stacked";

/// R653: the id of the Unit stacked onto this carrier on this stay.
pub fn stacked_onto(card: &CardInstance) -> Option<&str> {
    card.memory.get(STACKED_KEY).and_then(Value::as_str)
}

/// R446: whether this card is a Unit standing on a carrier in a backrow zone.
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

/// R446: the backrow zones a Unit `player` plays may name. `play_choices` offers and checks exactly
/// these (`legal_zones_for`, `refuse_zone`), so the list and the refusal cannot disagree.
pub fn carrier_zones_for(state: &GameState, player: PlayerId) -> Vec<ZoneSlot> {
    slots_of(player, Row::Backrow)
        .into_iter()
        .filter(|slot| why_cannot_carry(state, slot).is_ok())
        .collect()
}

/// R446: why a Unit played now could not name this backrow zone, or `Ok` when it can (SURFACE §4.4.9).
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

/// §3.2, B5 E21: a zone a Stack card may enter although occupied: not one held for a card's return
/// (R64, B3.1 rule 6) or carrying a Unit (R446), nor a Locked one for a play (R688).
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
    // R3546000: nothing stacks onto a GIGA, covered zones included (`equip_host_at` reads this).
    if crate::giga::covering(state, slot).is_some() {
        return false;
    }
    // R3554002, R4221001: nor onto a zone the slash voided, which takes nothing (`place_on_field`): no Stack
    // play is offered it, and a move stacking there (an animated card's return to its voided home) changes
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

/// Copies of everything in a zone, top first, for a move lifting whole zones (#52, #87) to set down
/// whole (§3.2): a pile, or a carried Unit, top card and the cards beneath (B5 E21, R446).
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

/// Whether a card's own face is a Unit's (§5.2, B2.7), the one kind that stands on a carrier (R446).
/// An animated card is a Unit in a unit zone (R383) but no Unit face, so it never lands on a carrier.
pub(crate) fn is_unit_face(state: &GameState, instance: &CardInstance) -> bool {
    // R1040: a Unit set face-down by its Cloaked stands in the backrow as a Field Trap.
    if instance.set_as.is_some() {
        return false;
    }
    let def = def_of(Some(state), &instance.def_id);
    let face = if instance.radiant { &def.radiant } else { &def.base };
    face.type_.unwrap_or(def.type_) == CardType::Unit
}

/// A zone a play may take, and the one a summon with no named zone looks for first: empty, unlocked
/// and unreserved (§3.2). A Lock refuses only plays: `takes_move` is what anything else may enter (R688,
/// R5380000).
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

/// R64: a dying Reborn unit holds its zone until it comes back. B3.1 rule 6: so does an animated
/// "Animated on your turn" card its backrow zone, for its return at its controller's cleanup.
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

/// B3.1 rule 6: hold a backrow zone for an animated card's return. One home per card.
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

/// B3.1 rule 6: the card's home is no longer held — it returned, or it left the field.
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

/// R64, R688: where a summon, a recruit or a move with no named zone enters: the leftmost open zone,
/// else the leftmost empty Locked one. Plays and casts keep `first_free_zone`.
pub fn first_entry_zone(state: &GameState, player: PlayerId, row: Row) -> Option<ZoneSlot> {
    first_entry_zone_where(state, player, row, |_| true)
}

/// `first_entry_zone` where the zone must also pass `allow` (R3554003: a summon stays on its half).
pub fn first_entry_zone_where(
    state: &GameState,
    player: PlayerId,
    row: Row,
    allow: impl Fn(i32) -> bool,
) -> Option<ZoneSlot> {
    // R3554000: the hole's lane is no entry zone, open or fallback alike.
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

/// True when this def is a unit token, which ceases to exist off the field (R11). A card set face-down
/// by its Cloaked is read as its printed card, so a set Unit token is one still (R783008, R2855000).
pub fn is_unit_token(state: &GameState, instance: &CardInstance) -> bool {
    let def = def_of(Some(state), &instance.def_id);
    def.token && crate::alt_play::priced_type_of(state, instance) == CardType::Unit
}

/// The X/X (and Bread Token Armor X) a token was summoned with, kept while `setStatsAll` replaces
/// `stats_override` (R1185002); Flicker and Reborn read it before R78's reset (R175, R444).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TokenFace {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stats_override: Option<AttackHealth>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub armor_override: Option<i32>,
}

const TOKEN_FACE_MEMORY_KEY: &str = "__tokenFace";

/// The token's summoned face, not a later Set Stats': the one saved, else its current override.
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

/// Save the summoned face before Set Stats replaces layer 1. An empty face is meaningful: a token
/// with printed stats must return to those printed stats, not to the temporary set value.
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

/// R77: Fuse folds a token's current face into a new transient definition, which becomes its printed
/// face. The pre-Fuse face saved for an R78 reset no longer describes that card.
pub(crate) fn forget_summoned_token_face(instance: &mut CardInstance) {
    instance.memory.shift_remove(TOKEN_FACE_MEMORY_KEY);
}

/// R781003, R1185002: Set Stats left, on a token face that wears its X/X doubled (R349), the difference
/// that makes it wear the set stats. That goes with the set, or a Radiant Ghoul back at its summoned
/// face (R175, R444) would come back at the set stats less its doubling.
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

/// R4665000: whether this card lies on a unit zone: a card whose face is no Unit's, on a unit zone's
/// pile with no position (S #9 Ticketed stacked on a Unit). It fills the zone and is a permanent, but no
/// Unit: no unit walk sees it, it neither attacks nor is attacked, and no health judges it. A card that
/// animates there has a position and is a Unit (R383).
pub fn lies_on_unit_zone(state: &GameState, card: &CardInstance) -> bool {
    card.position.is_none()
        && matches!(card.zone, Zone::Field { row: Row::Units, .. })
        && !is_unit_face(state, card)
}

/// R4665000: lay a card that is no Unit, just placed on top of a unit zone's pile, down there: it takes
/// no position, so it lies on the zone rather than standing in it (`lies_on_unit_zone`).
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

/// Put a card on the field; a Stack card may top an occupied unit zone, the one beneath keeping its
/// damage and ceasing to act (§3.2). False, changing nothing, when the zone cannot take it.
pub fn place_on_field(
    state: &mut GameState,
    instance: &mut CardInstance,
    slot: impl Into<ZoneSlot>,
    options: PlaceOnFieldOptions,
) -> bool {
    place_with(state, instance, slot, options, false)
}

/// R1081000: `place_on_field` for a Unit that stands in a backrow zone itself: a Flying Unit played
/// into one (vetted by `play_choices`), or one standing or dormant there that is moved whole (a
/// steal, a swap, a rotation, a restore, Reborn's return). Any other placement there needs a carrier.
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
    // R688: a Lock refuses plays, never placements — summons, moves, rotations and restores all land.
    // Plays never reach here unvetted (`play_choices` offers and `play_steps` assigns unlocked zones only).
    if is_reserved(state, slot) {
        return false;
    }
    // R3554002: a void zone takes nothing, whatever lands there.
    if crate::geometry::is_void(state, slot) {
        return false;
    }
    // R3546000: a GIGA's covered zones take nothing, whatever lands there.
    if let Some(found) = crate::giga::covering(state, slot)
        && found.id != instance.id
    {
        return false;
    }
    // R3546002: the size is stamped as the card enters the field — printed, granted in the hand or
    // embiggened alike — and a move keeps the size it has.
    let giga = if instance.zone.z() == ZoneName::Field {
        crate::giga::is_giga(instance)
    } else {
        crate::giga::enters_giga(state, instance)
    };
    // R3546000: a GIGA lands only where all four zones are free (or made free by its own placement
    // rules, as Crater does — the caller empties those first).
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
        // R446: a Unit enters a backrow zone only on top of a carrier, which stays beneath it and keeps
        // acting; a whole-zone move (`zone_contents`) puts its Unit back on it whatever its text says.
        // R1081000: a standing Unit may also stand in the zone itself (an occupied one only with `stack`
        // and no carried Unit there), but a carrier still takes it, so a play onto one lands carried.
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
        // B5 E21: a Stack card may top an occupied backrow zone as it may a unit zone; the card beneath
        // goes dormant (§3.2). A zone carrying a Unit takes nothing more (R446).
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
    // R4665000: a card lying on a unit zone keeps lying there as its pile moves whole (`lie_down` lays
    // it there first).
    let lies = slot.row == Row::Units && lies_on_unit_zone(state, instance);
    instance.controller = slot.player;
    instance.zone = zone_of(slot);
    if (slot.row == Row::Units || is_unit_face(state, instance)) && instance.position.is_none() && !lies {
        instance.position = Some(Position::Atk);
    }
    // B3.3 rule 1, R385, R638: a printed Brittle starts as its card enters the field, and a held count starts ticking.
    start_brittle_on_field(state, instance, from_off_field);
    // R1839000, R3556000: a Unit or a face-up Field Spell printing Dormant enters the field Dormant
    // (a carried Unit included, R446).
    let as_unit = (slot.row == Row::Units && !lies) || is_unit_face(state, instance);
    crate::slumber::start_slumber_on_field(state, instance, from_off_field);
    // R1852000: and a Starship's hull starts its memory as it does.
    crate::starship::start_starship_on_field(state, instance, from_off_field, as_unit);
    // R3546000: stamp the size the checks above read, so the stored card carries it.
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

/// R638, R13: place a card beneath the top of a unit pile, or of a Unit standing in a backrow zone
/// (R1081000): no arrival, and the card lies dormant.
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

/// R227: whether a card placed in this row lands face-down — a Trap or a Field Trap in a backrow
/// (§3.2, R33). A Field Spell lands face-up, and a Unit standing in the backrow (R1081000) face-up too.
pub fn lands_face_down(state: &GameState, instance: &CardInstance, row: Row) -> bool {
    if row != Row::Backrow {
        return false;
    }
    let kind = card_type_of(state, instance);
    kind == CardType::Trap || kind == CardType::FieldTrap
}

/// R227: a card going face-down takes a fresh id, so its one protocol handle (a play's target, a
/// prompt answer, R177) is an id no player has seen; going face-down is public (§10.8), so the next
/// number says nothing. Call it just before placing a card in no pile; it returns the old id (R97).
pub fn fresh_face_down_id(state: &mut GameState, instance: &mut CardInstance) -> String {
    let former = instance.id.clone();
    instance.id = format!("c{}", state.next_id);
    state.next_id += 1;
    // R419: C+ #35's history names the card by the id it has now.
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

/// §6.3 Replace on the field: the new card takes the old one's zone and pile place under the same
/// controller. No summon, so neither a Lock (§3.2) nor R64's reservation refuses it. False when the
/// old card is off the field; else it is left pointing at its zone for the caller to retire.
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
    // R3546002: a Transform keeps the size (Flicker does too, `flicker_in_place`).
    replacement.giga = old.giga;
    let as_unit = row == Row::Units || is_unit_face(state, replacement);
    if as_unit && replacement.position.is_none() {
        replacement.position = Some(Position::Atk);
    }
    // B3.3 rule 1, R385, R4816000: the new card has entered the field, so it starts what every arrival
    // from off it starts (`place_with`): its printed Brittle, its printed Dormant (R1839000, R3556000)
    // and a hull's memory (R1852000).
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

/// Take a card off the field; the card beneath a Stack resumes acting (§3.2), noted against the card
/// that left (`stays::note_uncovered`; no event reports it, R212) and summoning sick (R1829000). With
/// `with_pile` (#87's board swap, #52's rotation) each pile is set down whole, so nothing resumes.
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

/// R1829000: a card a pile uncovers is summoning sick as one that entered the field this turn (§4.1,
/// R83's Reborn body), keeping its exertion; it never left its zone (R175). No event says so (R212).
fn stamp_uncovered(state: &mut GameState, instance_id: &str) {
    let turn = state.turn;
    if let Some(card) = find_instance_mut(state, instance_id) {
        card.summoned_turn = Some(turn);
    }
}

/// R1829000: the card directly beneath `card` when `card` tops a unit pile or a backrow pile; `None`
/// otherwise, a Unit a carrier holds included (R446).
fn next_beneath(state: &GameState, card: &CardInstance) -> Option<String> {
    let at = slot_of(state, card)?;
    if card_at(state, at).is_none_or(|top| top.id != card.id) {
        return None;
    }
    beneath_at(state, at).first().map(|below| below.id.clone())
}

/// The off-field zones a card can be moved to ("hand" | "library" | "graveyard" | "exile"). Written
/// by hand rather than with `wire::string_union!`: it is no wire type, and the macro
/// would export it to the web's generated types (SURFACE §5.1).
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

/// The pile a card lands in; off the field it always belongs to its owner (R12), who is the player whose
/// graveyard a card from the field or a play reaches (R2618000).
fn pile_for(side: &mut PlayerState, zone: OffFieldZone) -> &mut Vec<CardInstance> {
    match zone {
        OffFieldZone::Hand => &mut side.hand,
        OffFieldZone::Library => &mut side.library,
        OffFieldZone::Graveyard => &mut side.graveyard,
        OffFieldZone::Exile => &mut side.exile,
    }
}

/// Take a card out of wherever it is, bringing `instance` up to date with it (a card leaving a graveyard
/// loses its end-of-turn return), so the caller holds the card as it left.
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
            // R1140: and a card leaving a hand ends its stay there, which a hand watch was aimed at.
            if zone == OffFieldZone::Hand {
                forget_hand_watch(state, &instance.id);
            }
            // R155: §5.1's end-of-turn return belongs to the Spell its own play landed in the graveyard
            // (§10.5 step 7). A card that leaves the graveyard has spent that landing, so whatever puts
            // it back there this turn — a discard (#76), a burn — is no play of its, and it stays (R153).
            if zone == OffFieldZone::Graveyard {
                instance.return_to_hand_at_end_of_turn = None;
                // R429, R766: and the price noted for that return goes with it.
                crate::resolve::forget_return_price(instance);
            }
            return;
        }
        // §10.5 step 4 parks a card here between its play and its destination; unsearched, a Spell
        // moved to the graveyard would be left in both piles, two live copies of one instance.
        let resolving = &mut state.players[player].resolving;
        if let Some(at) = resolving.iter().position(|card| card.id == instance.id) {
            resolving.remove(at);
            note_moved(state, &instance.id);
            return;
        }
    }
}

/// R78: leaving the field resets an instance, while costMod, costOverride and radiant persist; R215
/// resets a hand or library card reaching a graveyard or exile, and a card done resolving. The price
/// is `reset_price`'s (R766). `tuning`, `brittle`, `enchantments` (R385, R386, B5 E39), the `chinese`
/// flag (R1300) and granted tags (R923) persist, save a Brittle count that crumbled its card (R441).
pub fn reset_instance(instance: &mut CardInstance) {
    drop_spent_brittle(instance);
    instance.damage = 0;
    instance.buffs = AttackHealth { attack: 0, health: 0 };
    instance.granted_keywords = Vec::new();
    // ME-GRANT (MD-D13): granted Death abilities are lost with the card leaving the field (R78).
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
    // R4587000: a this-turn buff is a status of the stay on the field, gone with R78's reset.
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
    // B5 E35: Berserk is a status of the unit on the field, lost as it leaves (R78).
    instance.berserk = None;
    // R3536000: so is Evolved; a card back after leaving the field may evolve again.
    instance.evolved = None;
    // R3546000: so is GIGA; a card back after leaving the field enters at its new size.
    instance.giga = None;
    // R1174000: so is Frozen, which a Bounce, a death or an exile takes off with it.
    instance.frozen = None;
    // R3548001: so is the Woozy stamp; a card back after leaving the field is stamped again.
    instance.woozy = None;
    // R5238001: and a secret grant's disguise, with the granted keyword it hid.
    instance.shown_to_opponent = None;
    // R5236004: and so is the Durability its uses spent; a card back after leaving the field is full.
    instance.durability_spent = None;
    // R1839000: and so is Dormant; a card printing it starts it again as it next enters the field.
    instance.slumber = None;
    // R1852000: and so is a Starship's memory, which its hull starts again as it next enters the field.
    instance.starship = None;
    // R1040, R1045: a card set face-down as a Trap is its printed card again once it leaves the field.
    instance.set_as = None;
    // R3554003, R3554007: so are its slash half and its damage chains.
    instance.half = None;
    instance.shared_chain = None;
    instance.split_chain = None;
    // R4591000, R4591001: so are a set Attack and Containment, stamped on the Unit on the field.
    instance.attack_this_turn = None;
    instance.contained = None;
}

/// R766 (#473): a card that reaches a graveyard or exile costs its printed cost again (R65), a
/// fused card its fused definition's (R77): `costMod`, `costOverride`, the Embiggened price
/// (R1181003) and the no-premium mark (R4350000) go. Radiant, `tuning`, counts, enchantments and tags
/// (R1300, R923) stay.
pub fn reset_price(instance: &mut CardInstance) {
    instance.cost_mod = 0;
    instance.cost_override = None;
    instance.embiggen_cost_override = None;
    instance.no_embiggen_premium = None;
    // R1848003: and so does a set X, which is the card's price.
    instance.fixed_x = None;
}

/// R174: drop the delayed effects aimed at a card leaving the field (`DelayedEffect.watch`): what
/// comes back under its id is new (R78, R83), and an effect aimed at the old one fizzles (R76).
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

/// R1140: a card leaving a hand ends its stay there: every delayed effect watching it there
/// (`DelayedEffect.handWatch`, Meditative #76) stops, and one left watching nothing is dropped, so a
/// card back in a hand is a new stay nobody watches (R174) and its mark goes at the next sweep
/// (`marks::sweep_marks`). Every hand removal calls it, `play_steps::take_from_play_source` included.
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

/// R174: drop the triggers and turn hooks this card queued on the field: a Reborn or replayed card
/// under its id is a reset instance (R78, R83), so an entry queued before it left (#91's Plague
/// Counter, #37's start-of-turn hook) never acts on it, as a card in a graveyard answers none (R153).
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

/// R86: a card ceases to exist (a Transform, R35; fused away, R77; a unit token off the field, R11)
/// and is in no pile afterwards (`{ z: "gone" }`). One that does so ON the field has left it (R174):
/// the departure is counted, so a later trap in the same dispatch meets a play Sheepish turned into a
/// Sheep as out of play (`traps::standing_event`), and its stay's delayed effects and triggers end.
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

/// R174: what a card leaving the field ends: its stay, the delayed effects watching it, the
/// triggers it queued there and (B3.1 rule 6) an animated card's held home zone.
fn left_the_field(state: &mut GameState, instance_id: &str) {
    note_field_exit(state, instance_id);
    forget_watchers(state, instance_id);
    forget_queued_triggers(state, instance_id);
    release_home(state, instance_id);
}

/// §2.3: X and the embiggen price are chosen at play time and stored on the played instance; outside
/// play an X-cost card costs 0 and an embiggen card its base price (R65). So a Spell leaving the
/// resolving zone drops the choice, as R78's reset does for a permanent leaving the field, or #24
/// Efficiency Dividend would return to hand at the X it was last played for.
fn end_play_choices(instance: &mut CardInstance) {
    instance.x = None;
    instance.embiggened = None;
    // R3554003: a Spell leaving the resolving zone drops the half its cast chose, as R78's reset
    // does for a permanent leaving the field.
    instance.half = None;
}

/// What `move_to_zone` did. `Replaced` (B5 E5, R460): a replacement sent a card bound for a graveyard
/// to its exile pile or its library's bottom; `report_graveyard_landing` names where it went.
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

/// One card to the exile pile, the step every exile shares (§6.3 Exile): a card that reaches the pile
/// feeds the exile counter (R55), a unit token ceases to exist uncounted (R11), and `exiled` reports
/// the card leaving either way. §6.3's Exile row gives no Death trigger, so none is dispatched.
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

/// B5 E5: the event a move toward a graveyard reports once the card has landed: `enteredGraveyard`,
/// `exiled` (a replacement exiled it) or `shuffledIn` (its library's bottom), none for a vanished
/// token (R11). Every engine path that sends a card to a graveyard reports its landing here.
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

/// `move_to_zone`'s options: where in a library, `hand_left` to put a card at the left end of a
/// hand (R3558000), and `keep_state` to skip R78's reset.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MoveToZoneOptions {
    pub position: Option<LibraryPosition>,
    pub hand_left: Option<bool>,
    pub keep_state: Option<bool>,
}

/// R2618000: whose graveyard a card bound for one lands in, when that is not simply its owner's: its
/// controller's, for a card leaving the field (the side it was on) or the resolving zone (the player who
/// played or cast it, or the thief who took it off the stack, E2, whose full hand burns it). It lands
/// there as theirs, its owner becoming that player, as a Bounce makes a card its controller's for the
/// hand (R747), so a replacement of the landing (B5 E5, R460) is read for that player's card. `None` for
/// every other move, which goes to the owner's pile as R12 has it.
fn graveyard_keeper(instance: &CardInstance, zone: OffFieldZone) -> Option<PlayerId> {
    match (zone, &instance.zone) {
        (OffFieldZone::Graveyard, Zone::Field { .. } | Zone::Resolving { .. }) => Some(instance.controller),
        _ => None,
    }
}

/// Move a card to one of its owner's off-field zones; a unit token ceases to exist instead (R11). A card
/// bound for a graveyard from the field or the resolving zone is its keeper's first (R2618000).
///
/// R151's arrival hook is deliberately NOT here: its roll needs the match rng, which one rebuilt from
/// the state's seed and cursor mid-action would repeat. It lives on the sink-holding funnels every hand
/// and library arrival passes through: `draw::add_to_hand` and `draw::shuffle_into_library`.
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
    // R174: leaving the field ends the card's stay, whatever comes back.
    if was_on_field {
        left_the_field(state, &instance.id);
    }
    if from == ZoneName::Resolving {
        end_play_choices(instance);
    }

    // R11: a unit token ceases to exist off the field, and a unit-token card when it would reach a
    // graveyard or exile, or leave a hand or library (#75) "other than by being drawn or played": a
    // draw is library to hand and a play never comes here. Staying put is not leaving, so a copy
    // shuffled into the library it was made in lives (R34).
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
        // R86: it ceased to exist, so it goes to "gone" rather than looking like an exiled card.
        instance.zone = Zone::Gone {
            player: instance.owner,
        };
        return MoveResult::Vanished;
    }

    // R215: a card that reaches a graveyard or an exile pile from a hand or a library gets R78's reset
    // too, so what comes back is the printed card (#89's hand buffs, #98's rolled power, R151). So does
    // a card landing from the resolving zone (§10.5 step 7), whose play is over: a #95 Call to Chaos cast
    // (R87) carries no link of its chain (R28) into a play of its own.
    // R2618000: it lands as its keeper's own card, before R78's reset hands control back to its owner.
    if let Some(keeper) = keeper {
        crate::origin::note_origin(crate::recursion_log::kept(state), instance);
        instance.owner = keeper;
    }
    let to_graveyard_or_exile = zone == OffFieldZone::Graveyard || zone == OffFieldZone::Exile;
    let pile_to_pile = (from == ZoneName::Hand || from == ZoneName::Library) && to_graveyard_or_exile;
    let landed = from == ZoneName::Resolving;
    // R3920000: a card that evolved in a pile (R3566004) and goes on to a hand or a library leaves the
    // Evolve behind: what arrives is the printed card.
    let evolved_back = (from == ZoneName::Graveyard || from == ZoneName::Exile)
        && (zone == OffFieldZone::Hand || zone == OffFieldZone::Library)
        && instance.evolved == Some(true);
    if (was_on_field || pile_to_pile || landed || evolved_back) && options.keep_state != Some(true) {
        reset_instance(instance);
    }
    // R766 (#473): and a card that reaches a graveyard or an exile pile from elsewhere costs its printed
    // cost again (`reset_price`). A price given on the way to a hand or a library stays (R215's hand
    // prices, R742's gift, R78's bounce); a redirected card (below) lands as the graveyard would have it.
    if to_graveyard_or_exile && from != zone.zone_name() && options.keep_state != Some(true) {
        reset_price(instance);
    }

    let owner = instance.owner;
    // B5 E5, R460: a card bound for a graveyard may be sent elsewhere, asked once it has left its zone;
    // it lands as reset above, and an exile counts (R55). A unit token never gets here (R11).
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
                // R311: it goes in openly, on its way to a pile both players read.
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
        // R3558000: a card its effect sends to the left end goes first, ahead of the hand's order.
        (OffFieldZone::Hand, _) if options.hand_left == Some(true) => pile.insert(0, placed),
        _ => pile.push(placed),
    }
    MoveResult::Moved
}

/// Every unit that acts for this player: each unit zone's top in lane order (§3.2), then its carried
/// Units (R446), then those standing in its backrow (R1081000). A Dormant card is none (R1839000): it
/// fills its zone (`units_on_field_of`), but no rule that reads Units sees it until it awakens.
pub fn active_units_of(state: &GameState, player: PlayerId) -> Vec<&CardInstance> {
    let mut units = units_on_field_of(state, player);
    // R1839000: the one walk that drops a Dormant card; nothing is dropped on a board without one.
    if units.iter().any(|unit| unit.slumber.is_some()) {
        units.retain(|unit| unit.slumber.is_none());
    }
    units
}

/// R1839000: `active_units_of` with the Dormant cards kept, for a rule that sees a Dormant card
/// where it lies (its countdown, `slumber::awaken_at_turn_start`). A zone's room is read off the
/// zone itself (`is_open`, `takes_move`), so a Dormant card fills its zone either way.
pub fn units_on_field_of(state: &GameState, player: PlayerId) -> Vec<&CardInstance> {
    // Read straight off the rows, not through `slots_of` and `card_at`: the auras ask for this on every
    // unit read (`layers::aura_sources`), so it builds nothing it does not return (#188).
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

/// R1081000: whether the top card of a backrow zone is a Unit standing there (a Flying Unit played
/// into it). A Unit on the field has a position (`place_on_field`) and a face-down card none, so the
/// position goes first: this read, which every unit walk makes, stays off the Traps' definitions and
/// off a redacted state's `ai:hidden` placeholder. A set Cloaked Unit is its Trap (`card_type_of`).
pub fn is_standing_unit(state: &GameState, card: &CardInstance) -> bool {
    card.position.is_some() && card_type_of(state, card) == CardType::Unit
}

/// R1081000: whether `card` is a Unit standing in a backrow zone itself, never a carried one (which
/// `is_standing_unit` alone cannot tell apart): a mover reads it to set the card down standing again.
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

/// R1081000: whether `card` is a Unit in a zone of its own on the field (a unit zone, or standing in a
/// backrow zone), as a "your Units" or "a Unit on the field" read asks. A carried Unit is not (R446).
pub fn in_units_row_or_standing(state: &GameState, card: &CardInstance) -> bool {
    // R4665000: a card lying on a unit zone is no Unit.
    (matches!(card.zone, Zone::Field { row: Row::Units, .. }) && !lies_on_unit_zone(state, card))
        || stands_in_backrow(state, card)
}

/// R1081000: whether `neighbour` is adjacent to `origin` in the sense an effect or a Cleave reads: beside a
/// Unit standing in the backrow, only another Unit standing there, never a Trap or a Field Spell (§3.1
/// Adjacent, §4.4 step 10 hit "units adjacent"). R4665000: and never a card lying on a unit zone, which is
/// no Unit; "the permanents beside" a pick read `is_adjacent_permanent`. `adjacent` itself only names the
/// zones.
pub fn is_adjacent_card(state: &GameState, origin: &CardInstance, neighbour: &CardInstance) -> bool {
    !lies_on_unit_zone(state, neighbour) && is_adjacent_permanent(state, origin, neighbour)
}

/// §3.1, R2198003: whether `neighbour` is among "the permanents beside" `origin` (Core #34 Collateral
/// Damage's Radiant, a Spell's Cleave on a board pick): R1081000's rule beside a Unit standing in the
/// backrow, and a card lying on a unit zone is one, the Field Spell it is (R4665000).
pub fn is_adjacent_permanent(state: &GameState, origin: &CardInstance, neighbour: &CardInstance) -> bool {
    !stands_in_backrow(state, origin) || is_standing_unit(state, neighbour)
}

/// R1081000: the Units standing in `player`'s backrow zones, in lane order; every walk of the
/// player's Units reads these after their unit zones' and their carriers'.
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

/// R4665000: the cards lying on `player`'s unit zones, in lane order: backrow cards (Field Spells) there,
/// no Units, which every backrow walk reads after the side's backrow lanes.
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
    /// At its own backrow lane: the slot order a count, a pick or an offer has always walked.
    ItsLane,
}

/// R68, R446, R1081000, R1824000: every card acting on `player`'s side of the field, each once: each unit
/// zone's top in lane order, then the Units its carriers hold, then each backrow zone's top, a Unit
/// standing there where `standing` puts it; never a dormant card (§3.2, R13). It reads no text: each
/// caller drops what sleeps. `layers::aura_sources` walks the same `ItsLane` order off the rows (#188).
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

/// §3.2, R13: the Units dormant beneath the tops of `player`'s piles: a unit zone's, lane by lane, then
/// a backrow zone's, where a Unit that stood there lies once a Stack card is played onto it (R1081000).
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

/// §3.2, R13: a card dormant under a Stack pile — in a unit zone and not the top of its pile. It is
/// "not on the field for effects": nothing targets it, and an effect aimed at it fizzles (R174).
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

/// §3.2, R446: whether a card acts on the field: the top of a unit or backrow pile, or a carried Unit,
/// never one beneath; a Dormant card acts only to awaken (R1839000, `slumber::acts_to_awaken`).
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

/// B3.1 rules 2 and 5, R446: move a card acting in one of its side's backrow zones (an Animated card,
/// or a carried Unit) into an open unit zone of that side without leaving the field (no R78 reset, no
/// departure, R174); a card beneath it resumes (§3.2). False, changing nothing, if it cannot go.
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
    // R1829000: the card beneath it in its pile is uncovered as it steps out alone.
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

/// B3.1 rule 6: move a card acting in a unit zone into a backrow zone of its side without leaving the
/// field. `to` must be unheld and empty, or, with `stack`, a zone a Stack card may top (B5 E21), Locked
/// or not (R688). The caller releases the card's own home first. False, changing nothing, if not.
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
    // R1829000: the card beneath it in its pile is uncovered as it steps out alone.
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

/// B5 E22: the card leaves the field and re-enters its zone at once, in the same place in its pile.
/// Leaving is leaving (R174, its home released) and R78 resets it; re-entering is entering: summoning
/// sick (R83), in Attack Position; its Brittle starts as on any arrival (R441). Passing through no other
/// pile, a unit token comes back (R444, R175).
/// The caller emits the events. False for a card not acting on the field.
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
    // R1040: a card set as a Trap re-enters as it, since no Unit or Spell face stands there alone.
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
    // B3.3 rule 1, R441: re-entering is entering, so a printed Brittle starts afresh and a held count's
    // turn cycle restarts, as on every arrival from off the field (`place_with`).
    let mut back = live_or(state, &current);
    start_brittle_on_field(state, &mut back, true);
    if let Some(live) = find_instance_mut(state, &current.id) {
        live.brittle = back.brittle;
    }
    true
}
