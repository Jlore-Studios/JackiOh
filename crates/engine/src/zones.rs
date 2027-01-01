//! Zones, lanes, adjacency, rotation rings, locks and Stack piles (SPEC §3): the only places a card changes
//! zone; effects (M3-T1) call them and emit the events. Movers off a zone first update the `&mut
//! CardInstance` to the state's card; `place_on_field` stores the copy handed. Graveyard redirects ask
//! `replacements` (SURFACE §6.6).

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::brittle_count::{drop_spent_brittle, start_brittle_on_field};
use crate::catalog::def_of;
use crate::config::{BACKROW_ZONES, UNIT_ZONES};
use crate::faces::card_type_of;
use crate::giga::Size;
use crate::own_library::show_to_owner;
use crate::script::EngineSink;
use crate::scripts::flags_of;
use crate::state::{
    CardInstance, EngineError, Exertion, GameState, HomeZone, Pile, PlayerState, QueuedTrigger,
    find_instance, find_instance_mut, rename_in_board_history,
};
use crate::stays::{note_field_exit, note_moved, note_uncovered};
use crate::wire::{
    AttackHealth, CardType, Counters, GameEvent, PLAYER_IDS, PlaceAt, PlayerId, Position, RotationDirection,
    Row, Zone, ZoneName, ZoneRef, opponent_of,
};

/// A field zone.
pub type ZoneSlot = ZoneRef;

/// Lets a slot argument take `slot` or `&slot`.
impl From<&ZoneRef> for ZoneRef {
    fn from(slot: &ZoneRef) -> ZoneRef {
        *slot
    }
}

fn lane_index(lane: i32) -> Option<usize> {
    usize::try_from(lane - 1).ok()
}

/// The state's copy of `card` (the caller's may be older).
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

/// The one spelling of a side's two rows (#7970): the acceptance scan fails on a hand-written `[Row::Units,
/// Row::Backrow]`.
pub const BOTH_ROWS: [Row; 2] = [Row::Units, Row::Backrow];

pub fn row_size(row: Row) -> i32 {
    if row == Row::Units {
        UNIT_ZONES
    } else {
        BACKROW_ZONES
    }
}

/// §3.1, Classic #22, R685: the center lane (both when even), Locked or not.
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

/// R685: a player's own midlane lanes (M3-T1).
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

/// §3.1: the lanes beside it, same side and row.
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

/// R14: the rotating player's lanes 1 to 5, then the opponent's 5 to 1.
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
    let _ = crate::views::stir(state);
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

// Backrow piles and carried Units (B5 E21, R446, R447)

/// B5 E21: a backrow zone's dormant cards, top first.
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

/// R10343020: the cards of `beneath`, a pile without its top, that act behind it.
pub fn rears_among(beneath: &[CardInstance]) -> &[CardInstance] {
    let run = beneath
        .iter()
        .take_while(|card| card.two_man == Some(true))
        .count();
    &beneath[..run]
}

/// R10343020: the cards of a pile that act: its top, then its Two-Man rears, left to right.
pub fn acting_in(pile: &[CardInstance]) -> &[CardInstance] {
    match pile.split_first() {
        Some((_, beneath)) if !beneath.is_empty() => &pile[..=rears_among(beneath).len()],
        _ => pile,
    }
}

/// R10343020: the Two-Man rears behind this zone's top, left to right.
pub fn rears_at(state: &GameState, slot: impl Into<ZoneSlot>) -> &[CardInstance] {
    rears_among(beneath_at(state, slot))
}

/// R10343020: every Two-Man rear on `player`'s side, the unit zones' first.
pub fn rears_of(state: &GameState, player: PlayerId) -> impl Iterator<Item = &CardInstance> {
    let side = &state.players[player];
    let units = side.units.iter().take(UNIT_ZONES as usize).flatten();
    let backrow = side.backrow_piles.iter().flatten().take(BACKROW_ZONES as usize);
    units
        .filter_map(|pile| pile.get(1..))
        .chain(backrow.map(Vec::as_slice))
        .flat_map(rears_among)
}

/// `rears_of`'s that are no Unit where they lie.
pub fn rear_cards_of(state: &GameState, player: PlayerId) -> impl Iterator<Item = &CardInstance> {
    rears_of(state, player).filter(|rear| !stands_as_unit(state, rear))
}

/// R10343020: a Two-Man rear's front.
pub fn front_of<'a>(state: &'a GameState, instance: &CardInstance) -> Option<&'a CardInstance> {
    let slot = slot_of(state, instance)?;
    rears_at(state, slot)
        .iter()
        .any(|rear| rear.id == instance.id)
        .then(|| card_at(state, slot))
        .flatten()
}

pub fn is_rear(state: &GameState, instance: &CardInstance) -> bool {
    front_of(state, instance).is_some()
}

/// Is this field card a Unit where it lies, in a unit zone or standing in the backrow (R1081000)?
fn stands_as_unit(state: &GameState, card: &CardInstance) -> bool {
    match card.zone {
        Zone::Field { row: Row::Units, .. } => !lies_on_unit_zone(state, card),
        _ => is_standing_unit(state, card),
    }
}

/// R10343021: who takes a hit on `instance`: its front, no one when that is no Unit, or itself.
pub fn taker_of<'a>(state: &'a GameState, instance: &'a CardInstance) -> Option<&'a CardInstance> {
    match front_of(state, instance) {
        None => Some(instance),
        Some(front) => Some(front).filter(|front| stands_as_unit(state, front)),
    }
}

/// R10343024: does `unit` stand in a Two-Man pair with a card of `def_id`?
pub fn paired_with(state: &GameState, unit: &CardInstance, def_id: &str) -> bool {
    let Some(slot) = slot_of(state, unit) else {
        return false;
    };
    let mut acting: Vec<&CardInstance> = card_at(state, slot).into_iter().collect();
    acting.extend(rears_at(state, slot));
    acting.iter().any(|card| card.id == unit.id)
        && acting
            .iter()
            .any(|card| card.id != unit.id && crate::catalog::identity_of(&card.def_id) == def_id)
}

/// R10343020: the sides a card's Two-Man-L and -R let it take, left first.
pub(crate) fn two_man_sides(state: &GameState, instance: &CardInstance) -> Vec<PairSide> {
    [
        (crate::wire::KeywordKind::TwoManL, PairSide::Left),
        (crate::wire::KeywordKind::TwoManR, PairSide::Right),
    ]
    .into_iter()
    .filter(|(kind, _)| crate::layers::unit_has(state, instance, *kind))
    .map(|(_, side)| side)
    .collect()
}

/// R10343020: the side a Two-Man-L or -R card takes as it lands on `slot`. `None`: it lands on top (§3.2).
fn two_man_side(state: &GameState, instance: &CardInstance, slot: ZoneSlot) -> Option<PairSide> {
    if !pairs_at(state, slot) {
        return None;
    }
    two_man_sides(state, instance).into_iter().next()
}

/// R10343020: has this zone a Unit to pair with?
pub fn pairs_at(state: &GameState, slot: ZoneSlot) -> bool {
    card_at(state, slot)
        .into_iter()
        .chain(rears_at(state, slot))
        .any(|card| card.slumber.is_none() && stands_as_unit(state, card))
}

/// R10343020: a Two-Man pair's two places: the left one is the front.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum PairSide {
    Left,
    Right,
}

impl From<PairSide> for PlaceAt {
    fn from(side: PairSide) -> Self {
        match side {
            PairSide::Left => PlaceAt::Left,
            PairSide::Right => PlaceAt::Right,
        }
    }
}

/// R10343020: only `rears` stand behind a front in this zone, as a restored board had them.
pub(crate) fn set_pairs(state: &mut GameState, slot: ZoneSlot, rears: &[String]) {
    let top = card_at(state, slot).map(|top| top.id.clone());
    for card in zone_contents(state, slot) {
        let rear = rears.contains(&card.id) && top.as_ref() != Some(&card.id);
        if let Some(live) = find_instance_mut(state, &card.id) {
            live.two_man = rear.then_some(true);
        }
    }
}

/// R10343020: a pile lifted and set down whole keeps its pairs.
pub(crate) fn keep_pairs(state: &mut GameState, cards: &[CardInstance]) {
    for card in cards.iter().filter(|card| card.two_man == Some(true)) {
        if let Some(live) = find_instance_mut(state, &card.id) {
            live.two_man = Some(true);
        }
    }
}

/// R446: the Unit a carrier in this zone holds.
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

/// B5 E21, R446: a card a Unit may be played onto (R653 too); Vanilla ends it (§6.3, R115).
pub fn is_carrier(state: &GameState, card: &CardInstance) -> bool {
    // R1487000: a face-down card's text sleeps until revealed.
    if crate::preview::lasting_text_dormant(state, card) {
        return false;
    }
    let flags = flags_of(state, card);
    flags.carrier == Some(true) || flags.fuses_carried == Some(true)
}

/// R653: names the Unit stacked onto a `fuses_carried` carrier; R78 clears it, Fuse keeps it (R77).
const STACKED_KEY: &str = "__stacked";

/// R7619005: the memory key marking Buff and grant state gained in a graveyard or exile pile (S+ #6.2 Stinky
/// Cheese's ripening), kept there as an evolved card kept its Evolve (R3566004) and dropped on reaching a
/// hand or library (R3920000).
pub const PILE_GAINS_KEY: &str = "pileGains";

/// R3566004, R3920000, R7619005: whether a graveyard or exile card lawfully holds gains made in its pile: an
/// Evolve's (replays before issue #7619) or a `PILE_GAINS_KEY` mark's, a fused part's (`key@path`, R102)
/// included.
pub fn holds_pile_gains(card: &CardInstance) -> bool {
    card.evolved == Some(true)
        || card.memory.iter().any(|(key, value)| {
            let marks = key == PILE_GAINS_KEY
                || key
                    .strip_prefix(PILE_GAINS_KEY)
                    .is_some_and(|rest| rest.starts_with('@'));
            marks && *value == Value::Bool(true)
        })
}

/// R653: the Unit stacked onto this carrier on this stay.
pub fn stacked_onto(card: &CardInstance) -> Option<&str> {
    card.memory.get(STACKED_KEY).and_then(Value::as_str)
}

/// R446: a Unit on a backrow carrier.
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

/// R446: every Unit this player's carriers hold, in lane order.
pub fn carried_units_of(state: &GameState, player: PlayerId) -> Vec<&CardInstance> {
    state.players[player]
        .carried
        .iter()
        .flatten()
        .filter_map(Option::as_ref)
        .collect()
}

/// R446: the backrow zones a Unit `player` plays may name.
pub fn carrier_zones_for(state: &GameState, player: PlayerId) -> Vec<ZoneSlot> {
    slots_of(player, Row::Backrow)
        .into_iter()
        .filter(|slot| why_cannot_carry(state, slot).is_ok())
        .collect()
}

/// R446: why a Unit played now cannot name this backrow zone (SURFACE §4.4.9).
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

/// `move_` for a move, not a play.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AcceptsStackCardOptions {
    pub move_: Option<bool>,
}

/// §3.2, B5 E21: can a Stack card top it? Where a card played onto it may enter, bar a wide Unit's zone
/// (R9699000).
pub fn accepts_stack_card(
    state: &GameState,
    slot: impl Into<ZoneSlot>,
    options: AcceptsStackCardOptions,
) -> bool {
    let slot = slot.into();
    accepts_card_onto(state, slot, options) && !crate::giga::is_wide_at(state, slot)
}

/// Whether a card played onto what stands here, a Stack or an Equip, may enter: not if held (R64, B3.1 rule
/// 6), carrying (R446) or Locked to plays (R688), nor, for a play, in the Black Hole's lane (R3554000).
pub fn accepts_card_onto(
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
    // R3546000: nothing stacks onto a GIGA or its covered zones.
    if crate::giga::covering(state, slot).is_some() {
        return false;
    }
    // R3554002, R4221001: nor onto a voided zone; a move there (an animated card going home) does nothing.
    if crate::geometry::is_void(state, slot) {
        return false;
    }
    // R3554000: no play enters the hole; a move into it still lands and is swallowed.
    if options.move_ != Some(true) && crate::geometry::in_hole(state, slot) {
        return false;
    }
    slot.row == Row::Units || carried_at(state, slot).is_none()
}

/// MD-F12, R1281: whether this slot is an active stack base for `player`; R7770002: in the backrow too, a
/// card there that is no standing Unit, the Unit then standing on it (R1081000).
pub fn stack_base_at(state: &GameState, player: PlayerId, slot: &ZoneSlot) -> bool {
    slot.player == player
        && card_at(state, *slot).is_some_and(|card| {
            flags_of(state, card).stack_base == Some(true)
                && (slot.row == Row::Units || !is_standing_unit(state, card))
        })
        && accepts_stack_card(state, slot, Default::default())
}

/// Copies of a zone's cards, top first, a carried Unit included (B5 E21, R446), for a whole-zone move (§3.2).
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

/// Whether a card's face is a Unit's (§5.2, B2.7), as a carrier takes (R446); not an animated one (R383), nor
/// the AI's placeholder (R185), which has no definition and on a unit zone is a face-down Trap (R10742012).
pub(crate) fn is_unit_face(state: &GameState, instance: &CardInstance) -> bool {
    // R1040: a Unit set by Cloaked is a Field Trap.
    if instance.set_as.is_some() {
        return false;
    }
    if let Some(became) = instance.became {
        return became == CardType::Unit;
    }
    crate::catalog::find_def(Some(state), &instance.def_id).is_some_and(|def| {
        let face = if instance.radiant { &def.radiant } else { &def.base };
        face.type_.unwrap_or(def.type_) == CardType::Unit
    })
}

/// Open to a play and first for an unaimed summon: empty, unlocked, unreserved (§3.2); else `takes_move`
/// (R688, R5380000).
pub fn is_open(state: &GameState, slot: impl Into<ZoneSlot>) -> bool {
    let slot = slot.into();
    // R3554000: no play enters the hole.
    is_empty(state, slot)
        && !is_locked(state, slot)
        && !is_reserved(state, slot)
        && !crate::geometry::in_hole(state, slot)
}

/// R688: a zone a move may enter, Locked or not.
pub fn takes_move(state: &GameState, slot: impl Into<ZoneSlot>) -> bool {
    let slot = slot.into();
    is_empty(state, slot) && !is_reserved(state, slot)
}

/// R64: a dying Reborn unit holds its zone till it returns; B3.1 rule 6: an animated card its backrow, till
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

/// B3.1 rule 6: the home held for this animated card.
pub fn home_of<'a>(state: &'a GameState, instance_id: &str) -> Option<&'a HomeZone> {
    state
        .homes
        .iter()
        .flatten()
        .find(|home| home.instance_id == instance_id)
}

/// B3.1 rule 6: hold a zone for an animated card's return, one per card.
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

/// B3.1 rule 6: release it (the card returned or left the field).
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

/// R64: the leftmost open zone.
pub fn first_free_zone(state: &GameState, player: PlayerId, row: Row) -> Option<ZoneSlot> {
    open_zones(state, player, row).into_iter().next()
}

/// R64, R688: an unaimed summon, recruit or move's zone: leftmost open, else leftmost empty Locked.
pub fn first_entry_zone(state: &GameState, player: PlayerId, row: Row) -> Option<ZoneSlot> {
    first_entry_zone_where(state, player, row, |_| true)
}

/// Within the lanes `allow` passes (R3554003: a summon stays on its half).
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

/// A unit token (R11), a Cloaked set one included (R783008, R2855000).
pub fn is_unit_token(state: &GameState, instance: &CardInstance) -> bool {
    let def = def_of(Some(state), &instance.def_id);
    // R5865942: a Unit token wearing another type (an Animated Field Spell) is one still.
    def.token
        && (def.type_ == CardType::Unit || crate::alt_play::priced_type_of(state, instance) == CardType::Unit)
}

/// A token's summoned X/X and Armor X, kept past `setStatsAll` (R1185002) for Flicker and Reborn to read
/// before R78's reset (R175, R444).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct TokenFace {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub stats_override: Option<AttackHealth>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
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

/// R8817000: the summoned face a copy of this dead token wears; `None` for an empty one, saved when Set Stats
/// hit a token of printed stats, so its death reads as any other's.
pub fn copied_token_face(state: &GameState, instance: &CardInstance) -> Option<TokenFace> {
    summoned_token_face(state, instance).filter(|face| *face != TokenFace::default())
}

/// Saves it, even empty, before Set Stats replaces layer 1.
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

/// R781003, R1185002: drop Set Stats' difference on a doubled X/X face (R349), lest a Radiant token back at
/// its summoned face (R175, R444) lose its doubling.
pub(crate) fn forget_set_stats(instance: &mut CardInstance) {
    if instance.memory.shift_remove(TOKEN_FACE_MEMORY_KEY).is_some() {
        crate::effects::transform::to_printed_stats(instance);
    }
}

/// `stack` lets a Stack card top an occupied zone.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PlaceOnFieldOptions {
    pub stack: Option<bool>,
}

/// R4665000: does this non-Unit card lie positionless on a unit zone, unseen by unit walks, combat and
/// health? Animated, it is a Unit (R383).
pub fn lies_on_unit_zone(state: &GameState, card: &CardInstance) -> bool {
    card.position.is_none()
        && matches!(card.zone, Zone::Field { row: Row::Units, .. })
        && !is_unit_face(state, card)
}

/// R4665000: drop a non-Unit card's position atop a unit zone, so it lies there.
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

/// Where a card is set down, decided before anything changes.
enum Landing {
    Units,
    Carried { stamp: bool },
    Backrow,
}

/// Put a card on the field; a Stack card may bury a unit zone's card (§3.2). Refused: false, nothing changed.
pub fn place_on_field(
    state: &mut GameState,
    instance: &mut CardInstance,
    slot: impl Into<ZoneSlot>,
    options: PlaceOnFieldOptions,
) -> bool {
    place_with(state, instance, slot, options, false, Entry::ByKeyword)
}

/// R1081000: for a Unit standing in the backrow (Flying, or moved whole); others need a carrier.
pub fn place_standing_on_field(
    state: &mut GameState,
    instance: &mut CardInstance,
    slot: impl Into<ZoneSlot>,
    options: PlaceOnFieldOptions,
) -> bool {
    place_with(state, instance, slot, options, true, Entry::ByKeyword)
}

/// R10742011: placed the way its player picked, a Unit standing in the backrow as `place_standing_on_field`.
pub(crate) fn place_as(
    state: &mut GameState,
    instance: &mut CardInstance,
    slot: ZoneSlot,
    options: PlaceOnFieldOptions,
    place: PlaceAt,
) -> bool {
    let entry = match place {
        PlaceAt::Stack => Entry::OnTop,
        PlaceAt::Left => Entry::Beside(PairSide::Left),
        PlaceAt::Right => Entry::Beside(PairSide::Right),
    };
    place_with(state, instance, slot, options, slot.row == Row::Backrow, entry)
}

/// R10343020, R10742011: how a card enters a zone something acts in.
#[derive(Clone, Copy)]
enum Entry {
    /// As its Two-Man keyword says, else on top.
    ByKeyword,
    OnTop,
    Beside(PairSide),
}

/// R10343020: the verb Two-Man: `instance` lands on this Unit's zone at `side` of what acts there.
pub(crate) fn place_in_pair(
    state: &mut GameState,
    instance: &mut CardInstance,
    slot: ZoneSlot,
    side: PairSide,
) -> bool {
    pairs_at(state, slot)
        && place_with(
            state,
            instance,
            slot,
            PlaceOnFieldOptions { stack: Some(true) },
            true,
            Entry::Beside(side),
        )
}

fn place_with(
    state: &mut GameState,
    instance: &mut CardInstance,
    slot: impl Into<ZoneSlot>,
    options: PlaceOnFieldOptions,
    stands: bool,
    entry: Entry,
) -> bool {
    let slot = slot.into();
    let stack = options.stack == Some(true);
    crate::texts::note_card_text(state, instance);
    // R688: a Lock refuses plays, not placements; `play_choices` sends plays only to unlocked zones.
    if is_reserved(state, slot) {
        return false;
    }
    // R3554002: a void zone takes nothing.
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
    let size = if instance.zone.z() != ZoneName::Field {
        crate::giga::entry_size(state, instance, slot.row)
    } else if slot.row == Row::Backrow && !crate::giga::is_giga(instance) {
        // R5865855: a wide Unit is one card in one backrow zone.
        Size::One
    } else {
        crate::giga::size_of(instance)
    };
    // R3546000, R5865215, R9762000: a bigger card lands only on zones all free (a caller such as Crater
    // empties them); a wide Unit's own zone is read below, as for a card of one zone.
    if size.is_multi_zone()
        && !size.fits(slot, |s| {
            (size == Size::Wide && s == slot) || (is_empty(state, s) && !is_reserved(state, s))
        })
    {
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
        // R446, R1081000: a Unit enters a backrow zone carried atop a carrier (which keeps acting), or stands
        // there itself (if occupied, only with `stack` and nothing carried).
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
                    // R653: the first Unit to stand on it this stay.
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

    // R638: a move between field zones (a steal, a swap, a rotation) is no arrival.
    let from_off_field = instance.zone.z() != ZoneName::Field;
    // R10343020: it lands alone; a pile that moves whole takes its pairs along (`keep_pairs`).
    let pair = match entry {
        Entry::ByKeyword => two_man_side(state, instance, slot).filter(|_| from_off_field),
        Entry::OnTop => None,
        Entry::Beside(side) => pairs_at(state, slot).then_some(side),
    };
    // R4665000: a lying card keeps lying as its pile moves; R10742011: one that pairs lies beside its Unit.
    let lies = slot.row == Row::Units
        && (lies_on_unit_zone(state, instance)
            || (!is_unit_face(state, instance)
                && ((from_off_field && pair.is_some()) || crate::layers::lies_flexibly(state, instance))));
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
    // R3546000: the size checked above.
    instance.giga = size.is_giga().then_some(true);
    instance.wide = size.is_wide().then_some(true);
    instance.two_man = (pair == Some(PairSide::Right)).then_some(true);
    if pair == Some(PairSide::Left)
        && let Some(front) = card_at(state, slot).map(|front| front.id.clone())
        && let Some(front) = find_instance_mut(state, &front)
    {
        front.two_man = Some(true);
    }

    let placed = instance.clone();
    let behind = pair == Some(PairSide::Right);
    match landing {
        Landing::Units => {
            let side = &mut state.players[slot.player];
            ensure_len(&mut side.units, index);
            let mut pile = side.units[index].take().unwrap_or_default();
            let at = if behind { acting_in(&pile).len() } else { 0 };
            pile.insert(at, placed);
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
        Landing::Backrow if behind => {
            let mut beneath: Vec<CardInstance> = beneath_at(state, slot).to_vec();
            beneath.insert(rears_at(state, slot).len(), placed);
            set_beneath(&mut state.players[slot.player], slot.lane, beneath);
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
        // R10343020: under the top's whole pair.
        let at = rears_at(state, slot).len();
        let mut beneath = beneath_at(state, slot).to_vec();
        beneath.insert(at, instance.clone());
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
    // R10343020: under the top's whole pair.
    let at = acting_in(pile).len();
    pile.insert(at, instance.clone());
    true
}

/// R9663035: move a card to the top or the bottom of its pile, wherever it lies there; the card a move
/// uncovers is stamped (R1829000). Nothing for a card alone in its zone, or in one carrying a Unit (R446).
pub fn move_in_pile(state: &mut GameState, instance_id: &str, to_top: bool) -> bool {
    let Some(slot) = find_instance(state, instance_id).and_then(|card| slot_of(state, card)) else {
        return false;
    };
    if carried_at(state, slot).is_some() {
        return false;
    }
    let mut pile = zone_contents(state, slot);
    let (Some(from), Some(index)) = (
        pile.iter().position(|card| card.id == instance_id),
        lane_index(slot.lane),
    ) else {
        return false;
    };
    let to = if to_top { 0 } else { pile.len() - 1 };
    if from == to {
        return false;
    }
    let old_top = pile[0].id.clone();
    let mut moved = pile.remove(from);
    moved.two_man = None;
    pile.insert(to, moved);
    let new_top = pile[0].id.clone();
    let side = &mut state.players[slot.player];
    if slot.row == Row::Units {
        side.units[index] = Some(pile);
    } else {
        side.backrow[index] = Some(pile.remove(0));
        set_beneath(side, slot.lane, pile);
    }
    if new_top != old_top {
        stamp_uncovered(state, &new_top);
    }
    true
}

/// R227: does a set card land face-down? A Trap or Field Trap does (§3.2, R33), on a unit zone too
/// (R10742012), not a Field Spell or standing Unit (R1081000).
pub fn lands_face_down(state: &GameState, instance: &CardInstance) -> bool {
    let kind = card_type_of(state, instance);
    crate::catalog::TRAP_TYPES.contains(&kind)
}

/// R227: a card going face-down takes a fresh unseen id, its one protocol handle (R177); the flip is public
/// (§10.8), so the number leaks nothing. Call with the card in no pile; returns the old id (R97).
pub fn fresh_face_down_id(state: &mut GameState, instance: &mut CardInstance) -> String {
    let former = instance.id.clone();
    instance.id = format!("c{}", state.next_id);
    state.next_id += 1;
    // R419: for C+ #35's history.
    rename_in_board_history(state, &former, &instance.id);
    crate::generators::rename_generator(state, &former, &instance.id);
    // R7774010: while a Scout watches, the Pareto judgement of its play follows it, so the Scout reads the
    // card it judged; Pareto Optimality's reading (R1125) is left as it was.
    let scouted = crate::subsystems::pareto::scouting(state, opponent_of(instance.controller));
    if let Some(judgement) = state.play_judgement.as_mut()
        && scouted
        && judgement.instance_id == former
    {
        judgement.instance_id = instance.id.clone();
    }
    former
}

/// Where `replace_in_zone` finds the old card.
enum OldPlace {
    Units,
    Backrow,
    Carried,
    Beneath,
}

/// §6.3 Replace on the field: the new card takes the old one's zone, pile place and controller; no Lock
/// (§3.2) or R64 reservation refuses it. False if the old card is off the field; else the caller retires it.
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
            // R446: on its carrier.
            OldPlace::Carried
        } else {
            // B5 E21: in a backrow pile, dormant.
            if !beneath_at(state, slot).iter().any(|card| card.id == old.id) {
                return false;
            }
            OldPlace::Beneath
        }
    };

    replacement.controller = player;
    replacement.zone = old.zone.clone();
    // R3546002: a Transform keeps the size, as Flicker does; R10343020: and the place behind its front.
    replacement.giga = old.giga;
    replacement.two_man = find_instance(state, &old.id).and_then(|live| live.two_man);
    let lies = row == Row::Units
        && !is_unit_face(state, replacement)
        && crate::layers::lies_flexibly(state, replacement);
    if lies {
        replacement.position = None;
    }
    let as_unit = (row == Row::Units && !lies) || is_unit_face(state, replacement);
    if as_unit && replacement.position.is_none() {
        replacement.position = Some(Position::Atk);
    }
    // B3.3 rule 1, R385, R4816000: an arrival, so as in `place_with` its printed Brittle, Dormant (R1839000,
    // R3556000) and hull memory (R1852000) start.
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

/// `with_pile` is a move that lifts whole piles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RemoveFromFieldOptions {
    pub with_pile: Option<bool>,
}

/// Take a card off the field; the one beneath resumes sick (§3.2, R1829000), silently (R212), bar
/// `with_pile`.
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
            let mut rest: Vec<CardInstance> = pile
                .iter()
                .filter(|card| card.id != instance.id)
                .cloned()
                .collect();
            // R10343020: a front leaving from beneath a covered pile leaves its rear no pair.
            if at > 0
                && pile[at].two_man.is_none()
                && let Some(next) = rest.get_mut(at)
            {
                next.two_man = None;
            }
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
                // B5 E21: the next card resumes, as in a unit pile (§3.2, R212).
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

/// R1829000: an uncovered card is sick as if it entered this turn (§4.1, R83), keeping its exertion; it never
/// left (R175). No event (R212). A Two-Man rear was acting, so it is not (R10343020).
pub(crate) fn stamp_uncovered(state: &mut GameState, instance_id: &str) {
    let turn = state.turn;
    let Some(card) = find_instance_mut(state, instance_id) else {
        return;
    };
    if card.two_man.take().is_some() {
        return;
    }
    card.summoned_turn = Some(turn);
    // R10343020: a pair that lay covered comes back together.
    let slot = find_instance(state, instance_id).and_then(|card| slot_of(state, card));
    let rears: Vec<String> = slot.map_or(Vec::new(), |slot| {
        rears_at(state, slot).iter().map(|rear| rear.id.clone()).collect()
    });
    for rear in rears {
        if let Some(card) = find_instance_mut(state, &rear) {
            card.summoned_turn = Some(turn);
        }
    }
}

/// R1829000: the card under `card` atop a unit or backrow pile (a carried Unit too, R446).
fn next_beneath(state: &GameState, card: &CardInstance) -> Option<String> {
    let at = slot_of(state, card)?;
    if card_at(state, at).is_none_or(|top| top.id != card.id) {
        return None;
    }
    beneath_at(state, at).first().map(|below| below.id.clone())
}

/// No `wire::string_union!`, which would export this non-wire type (SURFACE §5.1).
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
    /// In `remove_from_any_zone`'s search order.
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

/// The owner's pile a card lands in (R12); its keeper's if graveyard-bound from field or play (R2618000).
fn pile_for(side: &mut PlayerState, zone: OffFieldZone) -> &mut Vec<CardInstance> {
    match zone {
        OffFieldZone::Hand => &mut side.hand,
        OffFieldZone::Library => &mut side.library,
        OffFieldZone::Graveyard => &mut side.graveyard,
        OffFieldZone::Exile => &mut side.exile,
    }
}

/// Take a card out of its zone, updating `instance` as it left.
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
            // R212: moving a card that left a pile's top ends that removal's Stack note.
            note_moved(state, &instance.id);
            // R1140: leaving a hand ends the stay a hand watch aimed at.
            if zone == OffFieldZone::Hand {
                forget_hand_watch(state, &instance.id);
                crate::heroic::end_hand_stay(instance);
            }
            // R155: §5.1's end-of-turn return is for a Spell its play landed there (§10.5 step 7); leaving
            // spends it, so one put back stays (R153).
            if zone == OffFieldZone::Graveyard {
                instance.return_to_hand_at_end_of_turn = None;
                // R429, R766: and the return's noted price.
                crate::resolve::forget_return_price(instance);
            }
            return;
        }
        // §10.5 step 4 parks a card here mid-play; unsearched, a Spell sent to a graveyard is in both piles.
        let resolving = &mut state.players[player].resolving;
        if let Some(at) = resolving.iter().position(|card| card.id == instance.id) {
            resolving.remove(at);
            note_moved(state, &instance.id);
            return;
        }
    }
}

/// R78: leaving the field resets an instance, as R215 does a hand, library or resolved card reaching a
/// graveyard or exile; the price is `reset_price`'s (R766). Radiant, cost changes, `tuning`, `brittle`,
/// `enchantments` (R385, R386, B5 E39), `chinese` (R1300) and granted tags (R923) persist, bar a crumbled
/// Brittle count (R441).
pub fn reset_instance(instance: &mut CardInstance) {
    drop_spent_brittle(instance);
    instance.damage = 0;
    instance.buffs = AttackHealth { attack: 0, health: 0 };
    instance.granted_keywords = Vec::new();
    // R6554000: what a given Lucky or Unlucky cancelled goes with it.
    instance.given_luck_cancelled = None;
    // ME-GRANT (MD-D13): granted Death abilities (R78).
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
    // R4587000: a this-turn buff is the stay's (R78).
    instance.turn_buff = None;
    // R5237001: so is a grant for N turns.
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
    // B5 E35: Berserk too (R78).
    instance.berserk = None;
    // R3536000: a card back may evolve again.
    instance.evolved = None;
    // R3546000: a card back enters at its new size.
    instance.giga = None;
    instance.wide = None;
    // R10343020: a card back stands alone.
    instance.two_man = None;
    // R10742016: back to its index's.
    instance.element = None;
    // R1174000: Frozen too.
    instance.frozen = None;
    instance.frozen_turns = None;
    // R3548001: a card back is stamped again.
    instance.woozy = None;
    // R5238001: a secret grant's disguise and keyword.
    instance.shown_to_opponent = None;
    // R5236004: a card back has full Durability.
    instance.durability_spent = None;
    // R5865001: a card back rolls its crits afresh.
    instance.crit_spent = None;
    instance.damaged_on_turn = None;
    instance.attack_ramp = None;
    instance.attack_rider = None;
    instance.became = None;
    // R1839000: a printing card starts Dormant again on its next entry.
    instance.slumber = None;
    // R1852000: its hull restarts a Starship's memory on its next entry.
    instance.starship = None;
    // R1040, R1045: a card set as a Trap is its printed card again.
    instance.set_as = None;
    // R3554003, R3554007: its slash half and damage chains.
    instance.half = None;
    instance.shared_chain = None;
    instance.split_chain = None;
    // R4591000, R4591001: a set Attack and Containment.
    instance.attack_this_turn = None;
    instance.contained = None;
    // R5865314: a card back tracks afresh.
    instance.tracked_plays = None;
    // R5865401, R5865403: Mighty progress and the options kept.
    instance.heroic = None;
    // R7771004: its rank shifts are the stay's; its natural rank stays (R7771000).
    instance.rank_shift = None;
}

/// R766: a card reaching a graveyard or exile costs its printed cost again (R65), a fused card its fused
/// definition's (R77): cost changes, the Embiggened price (R1181003) and the no-premium mark (R4350000) go;
/// Radiant, `tuning`, counts, enchantments and tags (R1300, R923) stay.
pub fn reset_price(instance: &mut CardInstance) {
    instance.cost_mod = 0;
    instance.cost_override = None;
    instance.embiggen_cost_override = None;
    instance.no_embiggen_premium = None;
    // R1848003: a set X is part of the price.
    instance.fixed_x = None;
}

/// R174: drop the delayed effects watching a card leaving the field: what returns under its id is new (R78,
/// R83); one aimed at the old fizzles (R76).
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

/// R1140: leaving a hand ends a card's stay: its `handWatch`es stop, and back in hand it is a new stay
/// (R174), its mark dropped at the next sweep. Every hand removal calls it.
pub fn forget_hand_watch(state: &mut GameState, instance_id: &str) {
    // R5865300: a revealed card leaving is hidden again should it come back.
    crate::revealed_hand::forget_revealed(state, instance_id);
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

/// What a queue entry names for a card that answered from the field.
const FIELD_TRIGGER_ZONES: &[&str] = &["field", "backrow"];

/// R174: drop the triggers and turn hooks this card queued on the field, as what returns under its id is
/// reset (R78, R83); a graveyard card answers none (R153).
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

/// R86: a card ceases to exist (Transformed, R35; fused away, R77; a unit token off the field, R11), in no
/// pile after; on the field this is leaving (R174), so a later trap sees its play out of play and the stay's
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

/// R174: leaving ends the stay, its delayed effects and triggers, and an animated card's home (B3.1 rule 6).
fn left_the_field(state: &mut GameState, instance_id: &str) {
    note_field_exit(state, instance_id);
    forget_watchers(state, instance_id);
    forget_queued_triggers(state, instance_id);
    release_home(state, instance_id);
}

/// §2.3: X, the embiggen price and a face-down play (R783004) are chosen at play (else X is 0 and embiggen
/// the base price, R65), so a card leaving the resolving zone, or its hand or graveyard before step 4 places
/// it (R226), drops them, as R78's reset does.
pub(crate) fn end_play_choices(instance: &mut CardInstance) {
    instance.x = None;
    instance.embiggened = None;
    // R3554003: and its cast's half, as R78's reset does.
    instance.half = None;
    instance.set_as = None;
}

/// `Replaced` (B5 E5, R460): a graveyard-bound card went to exile or its library's bottom.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub enum MoveResult {
    Moved,
    Vanished,
    Replaced,
}

// B5 E5: "would go to a graveyard" (damage and combat)

/// Where a replacement sends it instead (B5 E5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GraveyardRedirect {
    Exile,
    LibraryBottom,
}

/// R7781010: "Can't be Exiled".
pub fn cant_be_exiled(state: &GameState, card: &CardInstance) -> bool {
    crate::scripts::flags_of(state, card).cant_be_exiled == Some(true)
}

/// Exile one card (§6.3 Exile): a card reaching the pile counts (R55), a unit token ceases uncounted (R11),
/// `exiled` reports either; no Death trigger (§6.3). R7781010.
pub fn exile_to_pile(sink: &mut EngineSink<'_>, mut card: CardInstance) {
    if cant_be_exiled(sink.state, &live_or(sink.state, &card)) {
        return;
    }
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

/// B5 E5: the event a graveyard-bound move reports once landed (none for a vanished token, R11); every such
/// path reports here.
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

/// Where a card enters a library.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LibraryPosition {
    Top,
    Bottom,
    /// From the top, clamped to the library.
    At(i32),
}

/// Library place, `hand_left` (R3558000), `keep_state` to skip R78's reset.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MoveToZoneOptions {
    pub position: Option<LibraryPosition>,
    pub hand_left: Option<bool>,
    pub keep_state: Option<bool>,
}

/// R2618000: whose graveyard a card lands in if not its owner's: its controller's, from the field or the
/// resolving zone (its player, or a thief, E2), landing as theirs (as a Bounce does, R747) so a replacement
/// (B5 E5, R460) reads that player's card. `None`: the owner's (R12), always so in Jlore Jlards (R10370002).
fn graveyard_keeper(state: &GameState, instance: &CardInstance, zone: OffFieldZone) -> Option<PlayerId> {
    if crate::jlards::is_jlards(state) {
        return None;
    }
    match (zone, &instance.zone) {
        (OffFieldZone::Graveyard, Zone::Field { .. } | Zone::Resolving { .. }) => Some(instance.controller),
        _ => None,
    }
}

/// Move a card to one of its owner's off-field zones; a unit token ceases instead (R11); one graveyard-bound
/// from the field or resolving zone is its keeper's first (R2618000). R151's arrival hook is in the `draw`
/// funnels, which hold the sink: its roll needs the match rng, which a rebuild here would repeat.
pub fn move_to_zone(
    state: &mut GameState,
    instance: &mut CardInstance,
    zone: OffFieldZone,
    options: MoveToZoneOptions,
) -> MoveResult {
    *instance = live_or(state, instance);
    crate::texts::note_card_text(state, instance);
    let (from, held_by) = (instance.zone.z(), instance.zone.player());
    let was_on_field = from == ZoneName::Field;
    let token = is_unit_token(state, instance);
    let keeper = graveyard_keeper(state, instance, zone);
    remove_from_any_zone(state, instance);
    // R174: leaving the field ends the stay.
    if was_on_field {
        left_the_field(state, &instance.id);
    }
    // R226, R454: a card a Tribute's Death or a hook moves out of the pile it is played from is not played. A
    // pile is its owner's, so one its new owner did not hold goes to another pile, hand to hand too.
    if !was_on_field && (from != zone.zone_name() || held_by != instance.owner) {
        end_play_choices(instance);
    }

    // R11: a unit token ceases off the field, and a unit-token card reaching a graveyard or exile or leaving
    // a hand or library save by a draw or play; a copy shuffled into the library it was made in lives (R34).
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

    // R215: a hand, library or resolving (§10.5 step 7) card reaching a graveyard or exile gets R78's reset
    // too, coming back printed (R151); a cast (R87) carries no link of its chain (R28) into a play of its
    // own. R2618000: it lands as its keeper's, before R78's reset returns control to its owner.
    if let Some(keeper) = keeper {
        crate::origin::note_origin(crate::recursion_log::kept(state), instance);
        instance.owner = keeper;
    }
    // R9686001: a card bound for a full hand is no longer Bound.
    if zone != OffFieldZone::Hand {
        crate::bind::unbind(instance);
    }
    let to_graveyard_or_exile = zone == OffFieldZone::Graveyard || zone == OffFieldZone::Exile;
    let pile_to_pile = (from == ZoneName::Hand || from == ZoneName::Library) && to_graveyard_or_exile;
    let landed = from == ZoneName::Resolving;
    // R3920000: a card evolved in a pile (R3566004) reaches a hand or library printed, without its Evolve;
    // so does one holding gains it marked there (R7619005).
    let evolved_back = (from == ZoneName::Graveyard || from == ZoneName::Exile)
        && (zone == OffFieldZone::Hand || zone == OffFieldZone::Library)
        && holds_pile_gains(instance);
    if (was_on_field || pile_to_pile || landed || evolved_back) && options.keep_state != Some(true) {
        reset_instance(instance);
    }
    // R766: one reaching a graveyard or exile from elsewhere costs its printed cost again; a price given on
    // the way to a hand or library stays (R215, R742, R78); a redirected card lands as a graveyard's would.
    if to_graveyard_or_exile && from != zone.zone_name() && options.keep_state != Some(true) {
        reset_price(instance);
    }

    let owner = instance.owner;
    // B5 E5, R460: a graveyard-bound card may be redirected once, landing reset as above; an exile counts
    // (R55); no unit token gets here (R11).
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
/// standing in its backrow (R1081000). A Dormant card (R1839000) fills its zone, unseen here.
pub fn active_units_of(state: &GameState, player: PlayerId) -> Vec<&CardInstance> {
    let mut units = units_on_field_of(state, player);
    // R1839000: the one walk dropping Dormant cards, only when the board has one.
    if units.iter().any(|unit| unit.slumber.is_some()) {
        units.retain(|unit| unit.slumber.is_none());
    }
    units
}

/// R10343020: the Units that may attack or switch position: `active_units_of`, then the Two-Man rears.
pub fn acting_units_of(state: &GameState, player: PlayerId) -> Vec<&CardInstance> {
    let mut units = active_units_of(state, player);
    units.extend(rear_units_of(state, player));
    units
}

pub fn rear_units_of(state: &GameState, player: PlayerId) -> impl Iterator<Item = &CardInstance> {
    rears_of(state, player).filter(|rear| rear.slumber.is_none() && stands_as_unit(state, rear))
}

/// R1839000: `active_units_of` keeping Dormant cards, for rules that see them; room is read off the zone
/// either way.
pub fn units_on_field_of(state: &GameState, player: PlayerId) -> Vec<&CardInstance> {
    // Read off the rows, not `slots_of` and `card_at`: auras ask on every unit read, so build only what is
    // returned.
    let side = &state.players[player];
    let mut units: Vec<&CardInstance> = Vec::with_capacity(UNIT_ZONES as usize);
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

/// R1081000: is a backrow zone's top card a Unit standing there? Position is checked first (a face-down card
/// has none), keeping this per-unit-walk read off Trap definitions and a redacted state's `ai:hidden`
/// placeholder. A set Cloaked Unit is a Trap.
pub fn is_standing_unit(state: &GameState, card: &CardInstance) -> bool {
    card.position.is_some() && card_type_of(state, card) == CardType::Unit
}

/// R1081000: does `card` stand, not carried, in a backrow zone? For a mover to set it down standing again.
pub fn stands_in_backrow(state: &GameState, card: &CardInstance) -> bool {
    match card.zone {
        Zone::Field {
            player,
            row: Row::Backrow,
            ..
        } => {
            standing_units_of(state, player)
                .iter()
                .any(|standing| standing.id == card.id)
                || (is_rear(state, card) && is_standing_unit(state, card))
        }
        _ => false,
    }
}

/// R1081000: is `card` in its own unit zone or standing in the backrow ("your Units")? Not if carried (R446).
pub fn in_units_row_or_standing(state: &GameState, card: &CardInstance) -> bool {
    // R4665000: a card lying on a unit zone is no Unit.
    (matches!(card.zone, Zone::Field { row: Row::Units, .. }) && !lies_on_unit_zone(state, card))
        || stands_in_backrow(state, card)
}

/// R1081000: is `neighbour` adjacent to `origin` for an effect or a Cleave? Beside a standing backrow Unit,
/// only another standing Unit is (§3.1 Adjacent, §4.4 step 10); never a card lying on a unit zone (R4665000).
pub fn is_adjacent_card(state: &GameState, origin: &CardInstance, neighbour: &CardInstance) -> bool {
    !lies_on_unit_zone(state, neighbour) && is_adjacent_permanent(state, origin, neighbour)
}

/// §3.1, R2198003: is `neighbour` among "the permanents beside" `origin` (a Spell's Cleave on a board pick)?
/// R1081000's rule, but a card lying on a unit zone counts (R4665000).
pub fn is_adjacent_permanent(state: &GameState, origin: &CardInstance, neighbour: &CardInstance) -> bool {
    !stands_in_backrow(state, origin) || is_standing_unit(state, neighbour)
}

/// R1081000: the Units standing in `player`'s backrow, in lane order.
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

/// R4665000: the cards lying on `player`'s unit zones in lane order, a zone's Two-Man rears after its top
/// (R10742011), walked after the backrow lanes.
pub fn lying_on_unit_zones_of(state: &GameState, player: PlayerId) -> Vec<&CardInstance> {
    slots_of(player, Row::Units)
        .into_iter()
        .flat_map(|slot| card_at(state, slot).into_iter().chain(rears_at(state, slot)))
        .filter(|card| lies_on_unit_zone(state, card))
        .collect()
}

/// R10014000: `player`'s backrow tops in lane order, then its Flexible Field Spells lying on unit zones,
/// whose text acts as a backrow card's. Ticketed (R4665000) is not among them: past games fold without it
/// (R767000).
pub fn backrow_and_lying_of(state: &GameState, player: PlayerId) -> Vec<&CardInstance> {
    let mut cards: Vec<&CardInstance> = slots_of(player, Row::Backrow)
        .into_iter()
        .filter_map(|slot| card_at(state, slot))
        .collect();
    cards.extend(
        lying_on_unit_zones_of(state, player)
            .into_iter()
            // Ticketed alone is left out.
            .filter(|card| flags_of(state, card).stacks_on_target != Some(true)),
    );
    cards
}

/// Where `acting_on` lists a standing backrow Unit (R1081000).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StandingAt {
    /// Among the side's Units, after its carriers' (R68's trigger order).
    AmongUnits,
    /// At its own lane, as counts, picks and offers walk.
    ItsLane,
}

/// R68, R446, R1081000, R1824000: every card acting on `player`'s side once: unit zone tops in lane order,
/// carried Units, then backrow tops, a standing Unit where `standing` says, each pile's Two-Man rears after its
/// top (R10343020); never a dormant card (§3.2, R13).
/// Reads no text; `layers::aura_sources` walks the same `ItsLane` order.
pub fn acting_on(state: &GameState, player: PlayerId, standing: StandingAt) -> Vec<&CardInstance> {
    let side = &state.players[player];
    let among_units = standing == StandingAt::AmongUnits;
    let mut out: Vec<&CardInstance> = Vec::with_capacity((UNIT_ZONES + BACKROW_ZONES) as usize);
    for lane in 1..=UNIT_ZONES {
        if let Some(pile) = lane_index(lane)
            .and_then(|index| side.units.get(index))
            .and_then(Option::as_ref)
        {
            out.extend(acting_in(pile));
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
        out.extend(rears_at(
            state,
            ZoneSlot {
                player,
                row: Row::Backrow,
                lane,
            },
        ));
    }
    out
}

/// `acting_on`'s cards whose text may declare `feature`. A game holding none walks no board.
pub(crate) fn acting_with(
    state: &GameState,
    player: PlayerId,
    standing: StandingAt,
    feature: crate::texts::Feature,
) -> Vec<&CardInstance> {
    if !state.may_have(feature) {
        return Vec::new();
    }
    let mut out = acting_on(state, player, standing);
    out.retain(|card| crate::scripts::may_declare(state, card, feature));
    out
}

/// §3.2, R13: the Units dormant beneath `player`'s pile tops, unit zones then backrow (R1081000), by lane.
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

/// §3.2, R13: a card dormant under a pile's top: nothing targets it; an effect aimed at it fizzles (R174).
pub fn is_buried(state: &GameState, instance: &CardInstance) -> bool {
    let Zone::Field { player, row, lane } = instance.zone else {
        return false;
    };
    let slot = ZoneSlot { player, row, lane };
    // R10343020: a Two-Man rear acts.
    if rears_at(state, slot).iter().any(|rear| rear.id == instance.id) {
        return false;
    }
    // B5 E21: the top and a carrier's Unit act.
    if row == Row::Backrow {
        return beneath_at(state, slot).iter().any(|card| card.id == instance.id);
    }
    card_at(state, slot).is_none_or(|top| top.id != instance.id)
}

/// §3.2, R446: does a card act on the field? A pile's top or carried Unit does; Dormant, only to wake
/// (R1839000); so does a Two-Man rear (R10343020).
pub fn acts_on_field(state: &GameState, instance: &CardInstance) -> bool {
    instance.zone.z() == ZoneName::Field && instance.slumber.is_none() && !is_buried(state, instance)
}

/// R64, R1136000: "fill your board" takes every unit zone a move may, left to right.
pub fn fill_board_zones(state: &GameState, player: PlayerId) -> Vec<ZoneSlot> {
    slots_of(player, Row::Units)
        .into_iter()
        .filter(|slot| takes_move(state, slot) && !crate::geometry::in_hole(state, *slot))
        .collect()
}

/// R2248000, R6299000: a flier's "fill your board" backrow pass takes every backrow zone a move may, Locked
/// included, left to right, outside the Black Hole's lane, as `fill_board_zones` does (R3554000, R4985000).
pub fn fill_backrow_zones(state: &GameState, player: PlayerId) -> Vec<ZoneSlot> {
    slots_of(player, Row::Backrow)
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

/// B3.1 rules 2 and 5, R446: move a card acting in its backrow (Animated or carried) into an open unit zone,
/// staying on the field (no R78 reset or departure, R174); a card beneath resumes (§3.2). False, unchanged,
/// if it cannot.
pub fn step_into_unit_zone(state: &mut GameState, card: &CardInstance, to: impl Into<ZoneSlot>) -> bool {
    let to = to.into();
    let mut moving = live_or(state, card);
    // R3546003: a GIGA moves only whole.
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
    // R1829000: this uncovers the card beneath.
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

/// B3.1 rule 6: move a card acting in a unit zone into its side's backrow, staying on the field. `to` must be
/// unheld and empty or, with `stack`, a zone a Stack card may top (B5 E21), Locked or not (R688); the caller
/// first releases its home. False, unchanged, if not.
pub fn step_into_backrow(
    state: &mut GameState,
    card: &CardInstance,
    to: impl Into<ZoneSlot>,
    stack: bool,
) -> bool {
    let to = to.into();
    let mut moving = live_or(state, card);
    // R3546003: a GIGA moves only whole.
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
    // R1829000: this uncovers the card beneath.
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

/// B5 E22: the card leaves the field (R174, home released, R78's reset) and at once re-enters its zone and
/// pile place summoning sick (R83), in Attack Position, its Brittle starting (R441); via no other pile, a
/// unit token comes back (R444, R175). The caller emits the events; false for a card not acting on the field.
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
    // R10742011: a card that paired there keeps lying; only R4665000's stackers stand up.
    let lies = lies_on_unit_zone(state, &current)
        && (crate::layers::lies_flexibly(state, &current)
            || flags_of(state, &current).stacks_on_target != Some(true));
    let unit_face = (row == Row::Units && !lies) || is_unit_face(state, &current);
    // R1040: a card set as a Trap re-enters as one; no Unit or Spell face stands there alone.
    let set_as = current.set_as.filter(|_| row == Row::Backrow);
    // R444, R175: an X/X token's summoned face survives the reset; R1185002's later Set Stats does not.
    let token_face = summoned_token_face(state, &current);
    if let Some(live) = find_instance_mut(state, &current.id) {
        forget_set_stats(live);
        reset_instance(live);
        // R3546002, R9762000: Flicker keeps the size R78's reset takes off.
        live.giga = current.giga;
        live.wide = current.wide;
        live.two_man = current.two_man;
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
    // B3.3 rule 1, R441: as an entry: a printed Brittle starts afresh, a held count's cycle restarts.
    let mut back = live_or(state, &current);
    start_brittle_on_field(state, &mut back, true);
    if let Some(live) = find_instance_mut(state, &current.id) {
        live.brittle = back.brittle;
    }
    true
}
