//! GIGA permanents (SPEC §3, §6.1; issue #3546, R3546000–R3546004): a permanent two lanes
//! wide in both rows. It stands in its anchor (lane L of its row) and covers the other row's lane L
//! and both rows' lane L+1, four zones nothing else enters. Lane rules read it in both its lanes.
//! R5359000: a Fuse that keeps a card on the field and leaves it with GIGA makes it GIGA where it
//! stands (`grown_anchor`), its own lane or the one to its left.
//!
//! The geometry here never calls `zones::is_empty`: `zones` reads `covering` from its own
//! occupancy, so this module stays on `card_at` and the caller's `room` predicate.

use crate::config::GIGA_LANES;
use crate::state::{CardInstance, GameState};
use crate::wire::{PlayerId, Row, Zone};
use crate::zones::{ZoneSlot, card_at, is_open, row_size, slot_of, takes_move};

/// R3546000: whether this card fills four zones.
pub fn is_giga(card: &CardInstance) -> bool {
    card.giga == Some(true)
}

/// R3546002: whether this card enters the field GIGA: it prints the keyword where it is (§10.4),
/// granted in the hand or lent by an embiggened conditional keyword alike.
pub fn enters_giga(state: &GameState, card: &CardInstance) -> bool {
    crate::layers::unit_has(state, card, crate::wire::KeywordKind::Giga)
}

/// R3546001: the lanes this card is in for every rule that reads a lane in its row: both lanes
/// when GIGA on the field, its own lane otherwise, none off the field.
pub fn lanes_of(card: &CardInstance) -> Vec<i32> {
    let Zone::Field { lane, .. } = card.zone else {
        return Vec::new();
    };
    if is_giga(card) {
        (lane..lane + GIGA_LANES).collect()
    } else {
        vec![lane]
    }
}

pub(crate) fn other_row(row: Row) -> Row {
    if row == Row::Units {
        Row::Backrow
    } else {
        Row::Units
    }
}

/// R3546000: the four zones a GIGA anchored at `anchor` fills: the anchor, the other row's same
/// lane, and both rows of the next lane. `None` past the row's end.
pub fn spanned_slots(anchor: ZoneSlot) -> Option<Vec<ZoneSlot>> {
    let next = anchor.lane + 1;
    if anchor.lane < 1 || next > row_size(anchor.row) {
        return None;
    }
    let other = other_row(anchor.row);
    Some(vec![
        anchor,
        ZoneSlot {
            player: anchor.player,
            row: other,
            lane: anchor.lane,
        },
        ZoneSlot {
            player: anchor.player,
            row: anchor.row,
            lane: next,
        },
        ZoneSlot {
            player: anchor.player,
            row: other,
            lane: next,
        },
    ])
}

/// R3546000: the GIGA permanent whose span holds `slot`, if any: among the tops of `slot.player`'s
/// both rows at lanes `max(1, lane − GIGA_LANES + 1)..=lane`, the GIGA whose span holds it.
pub fn covering(state: &GameState, slot: ZoneSlot) -> Option<&CardInstance> {
    let first = (slot.lane - GIGA_LANES + 1).max(1);
    for lane in first..=slot.lane {
        for row in [Row::Units, Row::Backrow] {
            let at = ZoneSlot {
                player: slot.player,
                row,
                lane,
            };
            if let Some(top) = card_at(state, at)
                && is_giga(top)
                && let Some(anchor) = slot_of(state, top)
                && let Some(span) = spanned_slots(anchor)
                && span.contains(&slot)
            {
                return Some(top);
            }
        }
    }
    None
}

/// R3546001: the card a lane read in `slot`'s row meets there: the zone's own top, else a GIGA
/// covering it whose own row is this row (a GIGA Field Spell is no unit-zone occupant, and a GIGA
/// Unit none in the backrow).
pub fn occupant_at(state: &GameState, slot: ZoneSlot) -> Option<&CardInstance> {
    if let Some(top) = card_at(state, slot) {
        return Some(top);
    }
    covering(state, slot).filter(|found| slot_of(state, found).is_some_and(|anchor| anchor.row == slot.row))
}

/// R3546000: whether every zone a GIGA anchored at `anchor` would fill passes `room`.
pub fn fits(anchor: ZoneSlot, room: impl Fn(ZoneSlot) -> bool) -> bool {
    spanned_slots(anchor).is_some_and(|span| span.into_iter().all(room))
}

/// R5359000: where a card a Fuse kept on the field anchors as the fusion makes it GIGA, in its own row:
/// its lane when the four zones from there are on the board and none is void (R3554002), the hole's
/// (R3554000) or held (R64, B3.1 rule 6), else the lane to its left on the same terms (its row's last
/// lane always takes that one). `None` when neither fits, or when the card tops no zone, a Unit a carrier
/// holds (R446) or a card beneath a pile (§3.2, R13); it keeps its one zone then.
pub fn grown_anchor(state: &GameState, card: &CardInstance) -> Option<ZoneSlot> {
    let own = slot_of(state, card)?;
    if card_at(state, own).is_none_or(|top| top.id != card.id) {
        return None;
    }
    let room = |slot: ZoneSlot| {
        !crate::geometry::is_void(state, slot)
            && !crate::geometry::in_hole(state, slot)
            && !crate::zones::is_reserved(state, slot)
    };
    [own.lane, own.lane - 1]
        .into_iter()
        .map(|lane| ZoneSlot {
            player: own.player,
            row: own.row,
            lane,
        })
        .find(|anchor| fits(*anchor, room))
}

/// R3546000: the leftmost lane of `row` a GIGA fits in under `room`, if any.
pub fn first_anchor(player: PlayerId, row: Row, room: impl Fn(ZoneSlot) -> bool) -> Option<ZoneSlot> {
    (1..=row_size(row))
        .map(|lane| ZoneSlot { player, row, lane })
        .find(|anchor| fits(*anchor, &room))
}

/// R3546000: where a GIGA with no named lane enters: the leftmost fit a play may take (R64), else
/// the leftmost a move may (R688).
pub fn entry_anchor(state: &GameState, player: PlayerId, row: Row) -> Option<ZoneSlot> {
    entry_anchor_where(state, player, row, |_| true)
}

/// `entry_anchor` where the anchor lane must also pass `allow` (R3554003: a summon stays on its
/// half; R3554000: never the hole's lane).
pub fn entry_anchor_where(
    state: &GameState,
    player: PlayerId,
    row: Row,
    allow: impl Fn(i32) -> bool,
) -> Option<ZoneSlot> {
    let room = |slot: ZoneSlot| allow(slot.lane) && !crate::geometry::in_hole(state, slot);
    first_anchor(player, row, |slot| room(slot) && is_open(state, slot))
        .or_else(|| first_anchor(player, row, |slot| room(slot) && takes_move(state, slot)))
}

/// R4990000: where `card` is summoned into `player`'s unit row with no lane named (R64, R688): the
/// leftmost GIGA fit for a card that enters GIGA (R3546002), else the leftmost entry zone.
pub fn summon_anchor(state: &GameState, player: PlayerId, card: &CardInstance) -> Option<ZoneSlot> {
    if enters_giga(state, card) {
        entry_anchor(state, player, Row::Units)
    } else {
        crate::zones::first_entry_zone(state, player, Row::Units)
    }
}

/// R3546001: the zones beside this card in its own row: its side and row at one past either end
/// of its lanes, those on the board. A GIGA beside the target is met once, by id.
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

/// R3546001: whether `a`'s lane meets `b`: some lane of `a` is in `b`'s lanes.
pub fn lanes_meet(a: &CardInstance, b: &CardInstance) -> bool {
    let lanes = lanes_of(b);
    lanes_of(a).iter().any(|lane| lanes.contains(lane))
}
