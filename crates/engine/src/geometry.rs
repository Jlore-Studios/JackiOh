//! Board geometry (Stinkyscape+, R3554000–R3554004): the Black Hole exiles what stands in the middle lane and
//! pulls permanents toward it each turn start (end for `at_end`, R4440050); the slash voids one lane, halves
//! the rest, and stops rules reaching across.

use serde::{Deserialize, Serialize};

use crate::config::{BLACK_HOLE_CAPACITY, BLACK_HOLE_LANE, UNIT_ZONES};
use crate::script::EngineSink;
use crate::state::{CardInstance, GameState, active_first};
use crate::wire::{PLAYER_IDS, PlayerId, Row, Zone, ZoneRef};
use crate::zones::BOTH_ROWS;
use crate::zones::ZoneSlot;

/// R3554003 (S+ #78 Slashed Dream Cries in Red): a board half.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum Half {
    Left,
    Right,
}

impl Half {
    /// As a prompt option and stored JSON.
    pub fn option(self) -> &'static str {
        match self {
            Half::Left => "left",
            Half::Right => "right",
        }
    }

    /// From an option, if any.
    pub fn from_option(option: &str) -> Option<Half> {
        match option {
            "left" => Some(Half::Left),
            "right" => Some(Half::Right),
            _ => None,
        }
    }
}

/// R3554000 (S+ #77 Black Hole): the open hole; `pulls`: `None` each player, `Some(p)` only `p`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BlackHole {
    pub lane: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub swallowed: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub pulls: Option<PlayerId>,
    /// R3561000: capacity fixed as its card resolved; `None`: `BLACK_HOLE_CAPACITY`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub capacity: Option<i32>,
    /// R4440050: pulls at turn end. Only ever `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub at_end: Option<bool>,
    /// R7905000: swallows and pulls Dormant piles too. Only ever `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub swallows_dormant: Option<bool>,
}

impl BlackHole {
    /// A fresh hole.
    pub fn new(lane: i32, pulls: Option<PlayerId>) -> BlackHole {
        BlackHole {
            lane,
            swallowed: None,
            pulls,
            capacity: None,
            at_end: None,
            swallows_dormant: None,
        }
    }

    /// R4440050: pulls at turn end.
    pub fn pulls_at_end(&self) -> bool {
        self.at_end == Some(true)
    }

    /// R7905000: swallows and pulls Dormant piles too.
    pub fn swallows_dormant(&self) -> bool {
        self.swallows_dormant == Some(true)
    }

    /// Permanents swallowed.
    pub fn swallowed_count(&self) -> i32 {
        self.swallowed.unwrap_or(0)
    }

    /// R3561000: its capacity.
    pub fn closes_at(&self) -> i32 {
        self.capacity.unwrap_or(BLACK_HOLE_CAPACITY)
    }
}

/// R3554007 (S+ #7 Blood Bonder): a stamp's damage chain.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum ChainKind {
    Shared,
    Split,
    Spread,
}

pub fn is_spread_chain(state: &GameState, id: u32) -> bool {
    state
        .spread_chains
        .as_ref()
        .is_some_and(|chains| chains.contains(&id))
}

/// R3554000: reads an `Option` only (perf budget).
pub fn in_hole(state: &GameState, slot: ZoneSlot) -> bool {
    state.black_hole.is_some_and(|hole| slot.lane == hole.lane)
}

/// R3554002: the slash's void lane. Reads an `Option` only.
pub fn is_void(state: &GameState, slot: ZoneSlot) -> bool {
    state.slashed_lane.is_some_and(|lane| slot.lane == lane)
}

/// R5482004: a Radiant S+ #78 marked `player` (`GameState.both_halves`): their Spells cast on both halves.
/// Reads an `Option` only.
pub fn casts_on_both_halves(state: &GameState, player: PlayerId) -> bool {
    state
        .both_halves
        .as_ref()
        .is_some_and(|marked| marked.contains(&player))
}

/// R3554003: `lane`'s half: `None` unslashed or on the slash lane, `Left` below, `Right` above.
pub fn half_of_lane(state: &GameState, lane: i32) -> Option<Half> {
    let slash = state.slashed_lane?;
    if lane == slash {
        None
    } else if lane < slash {
        Some(Half::Left)
    } else {
        Some(Half::Right)
    }
}

/// R3554003: `card`'s half: its first lane's on the field (a GIGA's anchor), its cast's choice while
/// resolving.
pub fn half_of_card(state: &GameState, card: &CardInstance) -> Option<Half> {
    match card.zone {
        Zone::Field { .. } => crate::giga::lanes_of(card)
            .first()
            .copied()
            .and_then(|lane| half_of_lane(state, lane)),
        Zone::Resolving { .. } => card.half,
        _ => None,
    }
}

/// R3554003: whether `lane` is on `half`; every lane is on `None`.
pub fn lane_in_half(state: &GameState, lane: i32, half: Option<Half>) -> bool {
    match half {
        None => true,
        Some(half) => half_of_lane(state, lane) == Some(half),
    }
}

/// R3554003: across the slash only matching halves reach; anything does with no slash, an off-field target, a
/// halfless source or a Heroic Power (a source holding a rolled power that is no Unit, so a fused Unit's attacks
/// and auras stay narrowed). Reads `Option`s only on an unslashed board.
pub fn reaches(state: &GameState, source: Option<&CardInstance>, target: &CardInstance) -> bool {
    if state.slashed_lane.is_none() {
        return true;
    }
    if target.zone.z() != crate::wire::ZoneName::Field {
        return true;
    }
    let Some(source) = source else {
        return true;
    };
    // R3554003: a Heroic Power reaches both halves.
    if crate::subsystems::hero_power::power_of(source).is_some()
        && crate::faces::card_type_of(state, source) != crate::wire::CardType::Unit
    {
        return true;
    }
    let Some(from) = half_of_card(state, source) else {
        return true;
    };
    half_of_card(state, target) == Some(from)
}

/// R3554007: both sides' acting Units in chain `id` of `kind`; Dormant ones join on awakening.
pub fn chain_members(state: &GameState, id: u32, kind: ChainKind) -> Vec<CardInstance> {
    PLAYER_IDS
        .iter()
        .flat_map(|player| crate::zones::active_units_of(state, *player))
        .filter(|unit| !crate::slumber::is_slumbering(unit))
        .filter(|unit| match kind {
            ChainKind::Shared | ChainKind::Spread => unit.shared_chain == Some(id),
            ChainKind::Split => unit.split_chain == Some(id),
        })
        .cloned()
        .collect()
}

/// R3554000: as `move_::exile_board` does; true when something went, not a card that can't be (R9131021).
pub fn exile_zone(sink: &mut EngineSink<'_>, slot: ZoneSlot) -> bool {
    let contents = crate::zones::zone_contents(sink.state, slot);
    let mut any = false;
    for card in contents {
        // A snapshot: exiling a pile uncovers the cards beneath it.
        let Some(live) = crate::state::find_instance(sink.state, &card.id).cloned() else {
            continue;
        };
        any |= !crate::zones::cant_be_exiled(sink.state, &live);
        crate::zones::exile_to_pile(sink, live);
    }
    any
}

/// R4524000: a pile holding a Dormant card, on top or under a Stack card (R1839003), stays: nothing reaches
/// it (R1839000) and a pile moves whole; a hole that `swallows_dormant` passes none by (R7905000).
pub(crate) fn passes_by(state: &GameState, top: &CardInstance) -> bool {
    if state.black_hole.is_some_and(|hole| hole.swallows_dormant()) {
        return false;
    }
    crate::slumber::is_slumbering(top)
        || crate::zones::slot_of(state, top).is_some_and(|at| {
            crate::zones::zone_contents(state, at)
                .iter()
                .any(crate::slumber::is_slumbering)
        })
}

/// R7905000: `exile_zone` for the hole; a hole swallowing Dormant piles opens the fuzz monitor's
/// `GameStep::BlackHole` span around it, which I19 reads as lawful.
fn swallow_zone(sink: &mut EngineSink<'_>, slot: ZoneSlot) -> bool {
    // R8517000
    let swallows = sink.state.black_hole.is_some_and(|hole| hole.swallows_dormant());
    let frame = if swallows {
        crate::causes::open_game(sink, crate::causes::Step::Root)
    } else {
        None
    };
    #[cfg(feature = "testkit")]
    let run_from = swallows.then(|| crate::testkit::seams::open_span(sink)).flatten();
    let swallowed = exile_zone(sink, slot);
    #[cfg(feature = "testkit")]
    crate::testkit::seams::close_game_span(sink, run_from, crate::testkit::seams::GameStep::BlackHole);
    crate::causes::close(sink, frame);
    swallowed
}

/// Closes the hole at `closes_at`; false once closed.
fn count_swallowed(state: &mut GameState) -> bool {
    let Some(mut hole) = state.black_hole else {
        return false;
    };
    let swallowed = hole.swallowed_count() + 1;
    if swallowed >= hole.closes_at() {
        state.black_hole = None;
    } else {
        hole.swallowed = Some(swallowed);
        state.black_hole = Some(hole);
    }
    state.black_hole.is_some()
}

/// R3554000: exile all in the hole's lane, Units row then backrow per side, `active_first`: a pile or GIGA
/// once, a Dormant pile passed by unless the hole swallows them (R4524000, R7905000). True if it swallowed
/// anything.
pub fn swallow_standing(sink: &mut EngineSink<'_>) -> bool {
    if sink.state.black_hole.is_none() {
        return false;
    }
    let lane = sink
        .state
        .black_hole
        .map(|hole| hole.lane)
        .unwrap_or(BLACK_HOLE_LANE);
    let mut swallowed_any = false;
    let mut met: Vec<String> = Vec::new();
    for player in active_first(sink.state) {
        for row in BOTH_ROWS {
            let slot = ZoneSlot { player, row, lane };
            let Some(top) = crate::giga::occupant_at(sink.state, slot).cloned() else {
                continue;
            };
            // R4524000, R7905000: Dormant piles may stay; GIGAs once.
            if passes_by(sink.state, &top) || met.contains(&top.id) {
                continue;
            }
            met.push(top.id.clone());
            let Some(at) = crate::zones::slot_of(sink.state, &top) else {
                continue;
            };
            if swallow_zone(sink, at) {
                swallowed_any = true;
                if !count_swallowed(sink.state) {
                    return true;
                }
            }
        }
    }
    swallowed_any
}

/// Nearest the hole first: `hole - 1` down to 1, then `hole + 1` up to 5.
fn pull_order(hole: i32) -> Vec<i32> {
    let mut lanes: Vec<i32> = (1..hole).rev().collect();
    lanes.extend((hole + 1)..=UNIT_ZONES);
    lanes
}

/// R3554001, R5865990: lift `from`'s pile whole and set it down in `to`, its carried Unit kept; false, and
/// nothing moved, if empty or if a card of it cannot land there (a wide or GIGA one beneath its top, #8559).
pub(crate) fn move_pile(state: &mut GameState, from: ZoneSlot, to: &ZoneSlot) -> bool {
    let contents = crate::zones::zone_contents(state, from);
    let carried = crate::zones::carried_at(state, from).map(|unit| unit.id.clone());
    if contents.is_empty() {
        return false;
    }
    let mut moved = state.clone();
    for card in &contents {
        let options = crate::zones::RemoveFromFieldOptions {
            with_pile: Some(true),
        };
        crate::zones::remove_from_field(&mut moved, card, options);
    }
    if !place_contents(&mut moved, &contents, carried.as_deref(), to) {
        return false;
    }
    *state = moved;
    true
}

/// R8364002: every pile of `player`'s unit row steps one lane right, the last lane's to the first, all lifted
/// before any lands; the lanes each came from and stands in. Nothing moves if one of them cannot land.
pub(crate) fn step_row_right(state: &mut GameState, player: PlayerId) -> Vec<(String, i32, i32)> {
    let mut stepped = state.clone();
    let mut lifted = Vec::new();
    for lane in 1..=UNIT_ZONES {
        let from = ZoneSlot {
            player,
            row: Row::Units,
            lane,
        };
        let contents = crate::zones::zone_contents(state, from);
        let Some(top) = contents.first().map(|card| card.id.clone()) else {
            continue;
        };
        let carried = crate::zones::carried_at(state, from).map(|unit| unit.id.clone());
        for card in &contents {
            let options = crate::zones::RemoveFromFieldOptions {
                with_pile: Some(true),
            };
            crate::zones::remove_from_field(&mut stepped, card, options);
        }
        let to = ZoneSlot {
            lane: lane % UNIT_ZONES + 1,
            ..from
        };
        lifted.push((top, contents, carried, from, to));
    }
    let mut moved = Vec::new();
    for (top, contents, carried, from, to) in lifted {
        let takes = !is_void(state, to)
            && !crate::zones::is_reserved(state, to)
            && crate::zones::is_empty(&stepped, to)
            && !contents
                .iter()
                .any(|card| crate::giga::is_giga(card) || crate::giga::is_wide(card));
        if !takes || !place_contents(&mut stepped, &contents, carried.as_deref(), &to) {
            return Vec::new();
        }
        moved.push((top, from.lane, to.lane));
    }
    *state = stepped;
    moved
}

/// Set a moved pile down bottom-up, as `rotation::rotate_rings` does; false at the first card that cannot land.
fn place_contents(
    state: &mut GameState,
    cards: &[CardInstance],
    carried: Option<&str>,
    to: &ZoneSlot,
) -> bool {
    cards.iter().rev().enumerate().all(|(placed, card)| {
        let options = crate::zones::PlaceOnFieldOptions {
            stack: Some(placed > 0),
        };
        if carried == Some(card.id.as_str()) {
            crate::zones::place_on_field(state, &mut card.clone(), to, options)
        } else {
            crate::zones::place_standing_on_field(state, &mut card.clone(), to, options)
        }
    })
}

/// R3554001: at `player`'s turn start, unless the hole pulls at turn end (`pull_at_turn_end`).
pub fn pull_at_turn_start(sink: &mut EngineSink<'_>, player: PlayerId) {
    if sink.state.black_hole.is_some_and(|hole| !hole.pulls_at_end()) {
        pull(sink, player);
    }
}

/// R4440050: at `player`'s turn end, for an `at_end` hole.
pub fn pull_at_turn_end(sink: &mut EngineSink<'_>, player: PlayerId) {
    if sink.state.black_hole.is_some_and(|hole| hole.pulls_at_end()) {
        pull(sink, player);
    }
}

/// R3554001: pull `player`'s permanents one lane toward the hole, nearest first: one reaching it is exiled
/// and counted as in `swallow_standing`; one whose new slots all take the move steps whole; others stay. No
/// state check. Dormant piles (`passes_by`) and covered zones stay.
fn pull(sink: &mut EngineSink<'_>, player: PlayerId) {
    if sink.state.result.is_some() {
        return;
    }
    let Some(hole) = sink.state.black_hole else {
        return;
    };
    if hole.pulls.is_some_and(|pulls| pulls != player) {
        return;
    }
    let lane = hole.lane;
    let mut met: Vec<String> = Vec::new();
    for row in BOTH_ROWS {
        for from in pull_order(lane) {
            if sink.state.black_hole.is_none() {
                return;
            }
            let slot = ZoneSlot {
                player,
                row,
                lane: from,
            };
            // A covered zone holds nothing of its own.
            if crate::giga::covering(sink.state, slot).is_some()
                && crate::zones::card_at(sink.state, slot).is_none()
            {
                continue;
            }
            let Some(top) = crate::giga::occupant_at(sink.state, slot).cloned() else {
                continue;
            };
            if passes_by(sink.state, &top) || met.contains(&top.id) {
                continue;
            }
            met.push(top.id.clone());
            let Some(from_slot) = crate::zones::slot_of(sink.state, &top) else {
                continue;
            };
            // A GIGA steps whole from its anchor; anything else from the lane it was met in.
            let anchor = if crate::giga::is_giga(&top) {
                from_slot.lane
            } else {
                from
            };
            let step = if anchor < lane { 1 } else { -1 };
            let before: Vec<i32> = crate::giga::lanes_of(&top);
            let shifted: Vec<i32> = before.iter().map(|lane| lane + step).collect();
            if shifted.contains(&lane) {
                if swallow_zone(sink, from_slot) {
                    count_swallowed(sink.state);
                }
                continue;
            }
            // The destination must take it, bar slots the card covers.
            let to_slot = ZoneSlot {
                player,
                row: from_slot.row,
                lane: anchor + step,
            };
            let entry_ok = if crate::giga::is_giga(&top) {
                crate::giga::spanned_slots(to_slot).is_some_and(|span| {
                    span.into_iter().all(|slot| {
                        crate::zones::takes_move(sink.state, slot)
                            || crate::giga::covering(sink.state, slot).is_some_and(|found| found.id == top.id)
                    })
                })
            } else {
                crate::zones::takes_move(sink.state, to_slot)
            };
            if !entry_ok {
                continue;
            }
            move_pile(sink.state, from_slot, &to_slot);
        }
    }
}

/// R3554005: lattice cells from `from` to `to`: `from + k·(dx/g, dy/g)`, `k` in `1..=g`, `g = gcd(|dx|,
/// |dy|)`: the points papaya's curve meets. Rows: p1 backrow 0, p1 Units 1, p2 Units 2, p2 backrow 3.
pub fn line_cells(from: &ZoneRef, to: &ZoneRef) -> Vec<ZoneRef> {
    fn height(cell: &ZoneRef) -> i32 {
        match (cell.player, cell.row) {
            (PlayerId::P1, Row::Backrow) => 0,
            (PlayerId::P1, Row::Units) => 1,
            (PlayerId::P2, Row::Units) => 2,
            (PlayerId::P2, Row::Backrow) => 3,
        }
    }
    fn cell_of(lane: i32, height: i32) -> Option<ZoneRef> {
        let (player, row) = match height {
            0 => (PlayerId::P1, Row::Backrow),
            1 => (PlayerId::P1, Row::Units),
            2 => (PlayerId::P2, Row::Units),
            3 => (PlayerId::P2, Row::Backrow),
            _ => return None,
        };
        if !(1..=UNIT_ZONES).contains(&lane) {
            return None;
        }
        Some(ZoneRef { player, row, lane })
    }
    fn gcd(mut a: i32, mut b: i32) -> i32 {
        while b != 0 {
            let rest = a % b;
            a = b;
            b = rest;
        }
        a.abs()
    }
    let dx = to.lane - from.lane;
    let dy = height(to) - height(from);
    let steps = gcd(dx, dy);
    if steps <= 0 {
        return Vec::new();
    }
    (1..=steps)
        .filter_map(|k| cell_of(from.lane + k * dx / steps, height(from) + k * dy / steps))
        .collect()
}
