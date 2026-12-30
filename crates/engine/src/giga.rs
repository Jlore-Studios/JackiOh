//! The size of a permanent (SPEC §3.2, §6.1), the zones it fills from its anchor, lane L of its row: one zone,
//! a wide Unit's three (R5865215), a GIGA's two lanes in both rows (R3546000–R3546004), or its whole side, a
//! wide Unit that is GIGA (R9762000). R5359000: a Fuse that keeps a card on the field with GIGA makes it GIGA
//! where it stands.
//!
//! Never calls `zones::is_empty`: `zones` reads `covering` from its own occupancy.

use crate::config::{GIGA_LANES, UNIT_ZONES, WIDE_LANES};
use crate::state::{CardInstance, GameState};
use crate::wire::{PlayerId, Row, Zone};
use crate::zones::{BOTH_ROWS, ZoneSlot, card_at, is_open, rears_at, row_size, slot_of, takes_move};

/// The zones a card fills on the field, all of them free as it enters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    One,
    /// R5865215: three unit zones side by side.
    Wide,
    /// R3546000: two lanes side by side, in both rows.
    Giga,
    /// R9762000: every lane of its side, in both rows.
    Side,
}

impl Size {
    pub(crate) fn of(giga: bool, wide: bool) -> Self {
        match (giga, wide) {
            (false, false) => Self::One,
            (false, true) => Self::Wide,
            (true, false) => Self::Giga,
            (true, true) => Self::Side,
        }
    }

    pub fn is_giga(self) -> bool {
        matches!(self, Self::Giga | Self::Side)
    }

    pub fn is_wide(self) -> bool {
        matches!(self, Self::Wide | Self::Side)
    }

    fn lanes(self) -> i32 {
        match self {
            Self::One => 1,
            Self::Wide => WIDE_LANES,
            Self::Giga => GIGA_LANES,
            Self::Side => UNIT_ZONES,
        }
    }

    /// The zones filled from `anchor`, it first, then lane by lane with its own row before the other; `None`
    /// where they run past the row's end, or for a wide Unit off the unit row (R5865855).
    pub fn slots(self, anchor: ZoneSlot) -> Option<Vec<ZoneSlot>> {
        let last = anchor.lane + self.lanes() - 1;
        if anchor.lane < 1 || last > row_size(anchor.row) || (self == Self::Wide && anchor.row != Row::Units)
        {
            return None;
        }
        let rows = [Some(anchor.row), self.is_giga().then_some(other_row(anchor.row))];
        Some(
            (anchor.lane..=last)
                .flat_map(|lane| {
                    rows.into_iter()
                        .flatten()
                        .map(move |row| ZoneSlot { row, lane, ..anchor })
                })
                .collect(),
        )
    }

    /// Whether every zone filled from `anchor` passes `room`.
    pub fn fits(self, anchor: ZoneSlot, room: impl Fn(ZoneSlot) -> bool) -> bool {
        self.slots(anchor).is_some_and(|span| span.into_iter().all(room))
    }

    /// R64: the leftmost anchor in `player`'s `row` that fits under `room`.
    pub fn first_anchor(
        self,
        player: PlayerId,
        row: Row,
        room: impl Fn(ZoneSlot) -> bool,
    ) -> Option<ZoneSlot> {
        (1..=row_size(row))
            .map(|lane| ZoneSlot { player, row, lane })
            .find(|anchor| self.fits(*anchor, &room))
    }
}

/// The size `card` stands at, stamped as it entered the field (R3546002).
pub fn size_of(card: &CardInstance) -> Size {
    Size::of(is_giga(card), is_wide(card))
}

/// R3546002, R5865215, R9762000: the size `card` enters the field at in `row`. R5865855: in the backrow a
/// wide Unit is one card in one zone, unless GIGA puts it in both rows.
pub fn entry_size(state: &GameState, card: &CardInstance, row: Row) -> Size {
    let giga = enters_giga(state, card);
    Size::of(giga, (giga || row == Row::Units) && enters_wide(state, card))
}

/// R3546000: whether this card is GIGA, in both rows.
pub fn is_giga(card: &CardInstance) -> bool {
    card.giga == Some(true)
}

/// R3546002: whether this card enters the field GIGA, printed where it is (§10.4), granted or lent.
pub fn enters_giga(state: &GameState, card: &CardInstance) -> bool {
    crate::layers::unit_has(state, card, crate::wire::KeywordKind::Giga)
}

/// R3546001: the lanes every lane rule reads this card in: all it fills, none off the field.
pub fn lanes_of(card: &CardInstance) -> Vec<i32> {
    let Zone::Field { row, lane, .. } = card.zone else {
        return Vec::new();
    };
    let last = lane + size_of(card).lanes() - 1;
    (lane..=last.min(row_size(row)).max(lane)).collect()
}

/// R9386000: the zones this card fills in the row it stands in, left to right, none off the field.
pub fn filled_slots(state: &GameState, card: &CardInstance) -> Vec<ZoneSlot> {
    let Some(anchor) = slot_of(state, card) else {
        return Vec::new();
    };
    lanes_of(card)
        .into_iter()
        .map(|lane| ZoneSlot { lane, ..anchor })
        .collect()
}

pub(crate) fn other_row(row: Row) -> Row {
    if row == Row::Units {
        Row::Backrow
    } else {
        Row::Units
    }
}

/// R5865215: whether this Unit is wide: three unit zones, or its whole side once GIGA too (R9762000).
pub fn is_wide(card: &CardInstance) -> bool {
    card.wide == Some(true)
}

/// R5865215, R10308000: whether this card enters the field wide: it has Wide, as `enters_giga` reads GIGA, or
/// its script, kept for a game from before the keyword (R767000), sets `stands_wide`.
pub fn enters_wide(state: &GameState, card: &CardInstance) -> bool {
    crate::layers::unit_has(state, card, crate::wire::KeywordKind::Wide)
        || crate::scripts::flags_of(state, card).stands_wide == Some(true)
}

/// R9699000: whether a wide Unit tops this zone, its anchor: nothing stacks onto it.
pub fn is_wide_at(state: &GameState, slot: ZoneSlot) -> bool {
    card_at(state, slot).is_some_and(is_wide)
}

/// R3546000, R5865215, R9762000: the card of more than one zone that fills `slot`, if any: a GIGA from its
/// anchor on, a wide Unit from the zone beside its own.
pub fn covering(state: &GameState, slot: ZoneSlot) -> Option<&CardInstance> {
    for lane in (1..=slot.lane).rev() {
        for row in BOTH_ROWS {
            let anchor = ZoneSlot { row, lane, ..slot };
            // R10343020: a Two-Man rear keeps its zones behind its front.
            for card in card_at(state, anchor).into_iter().chain(rears_at(state, anchor)) {
                let size = size_of(card);
                let reaches = slot.lane < lane + size.lanes();
                let fills = match size {
                    Size::One => false,
                    Size::Wide => reaches && row == slot.row && row == Row::Units && lane != slot.lane,
                    Size::Giga | Size::Side => reaches,
                };
                if fills && slot_of(state, card) == Some(anchor) {
                    return Some(card);
                }
            }
        }
    }
    None
}

/// R3546001: the card a lane read in `slot`'s row meets: the zone's top, else a bigger card of this row
/// covering it.
pub fn occupant_at(state: &GameState, slot: ZoneSlot) -> Option<&CardInstance> {
    if let Some(top) = card_at(state, slot) {
        return Some(top);
    }
    covering(state, slot).filter(|found| slot_of(state, found).is_some_and(|anchor| anchor.row == slot.row))
}

/// R5359000, R9762000: where a card a Fuse kept on the field anchors at `size`: its lane when every zone from
/// there exists and none is void (R3554002), the hole's (R3554000) or held (R64, B3.1 rule 6), else the nearest
/// such lane to its left that still fills its own. `None` otherwise, and for a carried Unit (R446) or one
/// beneath a pile (§3.2, R13).
pub fn grown_anchor(state: &GameState, card: &CardInstance, size: Size) -> Option<ZoneSlot> {
    let own = slot_of(state, card)?;
    if card_at(state, own).is_none_or(|top| top.id != card.id) {
        return None;
    }
    let room = |slot: ZoneSlot| {
        !crate::geometry::is_void(state, slot)
            && !crate::geometry::in_hole(state, slot)
            && !crate::zones::is_reserved(state, slot)
    };
    (0..size.lanes())
        .map(|back| ZoneSlot {
            lane: own.lane - back,
            ..own
        })
        .find(|anchor| size.fits(*anchor, room))
}

/// R64, R688: where a card of `size` enters with no lane named: the leftmost open fit, else the leftmost a
/// move takes, Locked zones included.
pub fn entry_anchor(state: &GameState, player: PlayerId, size: Size, row: Row) -> Option<ZoneSlot> {
    entry_anchor_where(state, player, size, row, |_| true)
}

/// `entry_anchor` with `allow` on each lane filled (R3554003: a summon's half; R3554000: not the hole's).
pub fn entry_anchor_where(
    state: &GameState,
    player: PlayerId,
    size: Size,
    row: Row,
    allow: impl Fn(i32) -> bool,
) -> Option<ZoneSlot> {
    let room = |slot: ZoneSlot| allow(slot.lane) && !crate::geometry::in_hole(state, slot);
    size.first_anchor(player, row, |slot| room(slot) && is_open(state, slot))
        .or_else(|| size.first_anchor(player, row, |slot| room(slot) && takes_move(state, slot)))
}

/// R4990000: where `card` is summoned with no lane named (R64, R688), at its size (R3546002).
pub fn summon_anchor(state: &GameState, player: PlayerId, card: &CardInstance) -> Option<ZoneSlot> {
    entry_anchor(state, player, entry_size(state, card, Row::Units), Row::Units)
}

/// R64, R5966000: where a play, a cast or a hand-over of `card` lands in `row` with no lane named, at its size:
/// the leftmost open fit.
pub fn open_anchor(state: &GameState, player: PlayerId, card: &CardInstance, row: Row) -> Option<ZoneSlot> {
    entry_size(state, card, row).first_anchor(player, row, |slot| is_open(state, slot))
}

/// R5966000: whether a laneless summon of a fresh `def_id` finds its whole fit now.
pub fn summon_lands_for(state: &GameState, player: PlayerId, def_id: &str, radiant: bool) -> bool {
    crate::effects::summon::fresh_lands(state, player, def_id, radiant, None)
}

/// R5966000: `summon_lands_for` for `card` as it stands.
pub fn card_summon_lands(state: &GameState, player: PlayerId, card: &CardInstance) -> bool {
    crate::effects::summon::summon_lands(state, player, card)
}

/// R5966000: `summon_lands_for` for a random pool, before any draw: under R5700060 every member is GIGA.
pub fn pool_summon_lands(state: &GameState, player: PlayerId) -> bool {
    let size = Size::of(crate::layers::holds_lasting_giga(state, player), false);
    entry_anchor(state, player, size, Row::Units).is_some()
}

/// R3546001: the on-board zones beside this card's lanes in its row, a GIGA met once.
pub fn adjacent_slots(_state: &GameState, card: &CardInstance) -> Vec<ZoneSlot> {
    let Zone::Field { player, row, .. } = card.zone else {
        return Vec::new();
    };
    let lanes = lanes_of(card);
    let Some(first) = lanes.iter().min() else {
        return Vec::new();
    };
    let Some(last) = lanes.iter().max() else {
        return Vec::new();
    };
    [*first - 1, *last + 1]
        .into_iter()
        .filter(|lane| *lane >= 1 && *lane <= row_size(row))
        .map(|lane| ZoneSlot { player, row, lane })
        .collect()
}

/// R3546001: whether some lane of `a` is in `b`'s lanes.
pub fn lanes_meet(a: &CardInstance, b: &CardInstance) -> bool {
    let lanes = lanes_of(b);
    lanes_of(a).iter().any(|lane| lanes.contains(lane))
}
