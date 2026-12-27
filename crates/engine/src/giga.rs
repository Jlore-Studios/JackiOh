//! GIGA permanents (SPEC §3, §6.1; issue #3546, R3546000–R3546004): two lanes wide in both rows, anchored at
//! lane L of its row. R5359000: a Fuse that keeps a card on the field with GIGA makes it GIGA where it
//! stands.
//!
//! Never calls `zones::is_empty`: `zones` reads `covering` from its own occupancy.

use crate::config::{GIGA_LANES, WIDE_LANES};
use crate::state::{CardInstance, GameState};
use crate::wire::{PlayerId, Row, Zone};
use crate::zones::{BOTH_ROWS, ZoneSlot, card_at, is_open, row_size, slot_of, takes_move};

/// R3546000: whether this card fills four zones.
pub fn is_giga(card: &CardInstance) -> bool {
    card.giga == Some(true)
}

/// R3546002: whether this card enters the field GIGA, printed where it is (§10.4), granted or lent.
pub fn enters_giga(state: &GameState, card: &CardInstance) -> bool {
    crate::layers::unit_has(state, card, crate::wire::KeywordKind::Giga)
}

/// R3546001: the lanes every lane rule reads this card in: both when GIGA, none off the field.
pub fn lanes_of(card: &CardInstance) -> Vec<i32> {
    let Zone::Field { lane, .. } = card.zone else {
        return Vec::new();
    };
    if is_giga(card) {
        (lane..lane + GIGA_LANES).collect()
    } else if is_wide(card) {
        (lane..lane + WIDE_LANES).collect()
    } else {
        vec![lane]
    }
}

/// R9386000: the zones this card fills in the row it stands in, left to right: a GIGA's two, a wide Unit's
/// three, any other card's one, none off the field.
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

/// R3546000: the four zones a GIGA at `anchor` fills, `None` past the row's end.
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

/// R5865215: whether this Unit stands in three unit zones.
pub fn is_wide(card: &CardInstance) -> bool {
    card.wide == Some(true)
}

/// R5865215: whether this card enters the field wide.
pub fn enters_wide(state: &GameState, card: &CardInstance) -> bool {
    crate::scripts::flags_of(state, card).stands_wide == Some(true)
}

/// R5865215: the three unit zones a wide Unit at `anchor` stands in, `None` past the row's end.
pub fn wide_slots(anchor: ZoneSlot) -> Option<Vec<ZoneSlot>> {
    let last = anchor.lane + WIDE_LANES - 1;
    if anchor.row != Row::Units || anchor.lane < 1 || last > row_size(anchor.row) {
        return None;
    }
    Some(
        (anchor.lane..=last)
            .map(|lane| ZoneSlot { lane, ..anchor })
            .collect(),
    )
}

/// R5865215: whether every zone a wide Unit at `anchor` stands in passes `room`.
pub fn wide_fits(anchor: ZoneSlot, room: impl Fn(ZoneSlot) -> bool) -> bool {
    wide_slots(anchor).is_some_and(|span| span.into_iter().all(room))
}

/// R5865215: the leftmost anchor of `player`'s unit zones a wide Unit fits in under `room`.
pub fn first_wide_anchor(player: PlayerId, room: impl Fn(ZoneSlot) -> bool) -> Option<ZoneSlot> {
    (1..=row_size(Row::Units))
        .map(|lane| ZoneSlot {
            player,
            row: Row::Units,
            lane,
        })
        .find(|anchor| wide_fits(*anchor, &room))
}

fn wide_covering(state: &GameState, slot: ZoneSlot) -> Option<&CardInstance> {
    if slot.row != Row::Units {
        return None;
    }
    ((slot.lane - WIDE_LANES + 1).max(1)..slot.lane).find_map(|lane| {
        card_at(state, ZoneSlot { lane, ..slot })
            .filter(|top| is_wide(top) && slot_of(state, top).is_some_and(|anchor| anchor.lane == lane))
    })
}

/// R9699000: whether a wide Unit tops this zone, its anchor: nothing stacks onto it.
pub fn is_wide_at(state: &GameState, slot: ZoneSlot) -> bool {
    card_at(state, slot).is_some_and(is_wide)
}

/// R3546000: the GIGA permanent whose span holds `slot`, if any; R5865215: or the wide Unit beside it.
pub fn covering(state: &GameState, slot: ZoneSlot) -> Option<&CardInstance> {
    if let Some(wide) = wide_covering(state, slot) {
        return Some(wide);
    }
    let first = (slot.lane - GIGA_LANES + 1).max(1);
    for lane in first..=slot.lane {
        for row in BOTH_ROWS {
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

/// R3546001: the card a lane read in `slot`'s row meets: the zone's top, else a GIGA from this row covering
/// it.
pub fn occupant_at(state: &GameState, slot: ZoneSlot) -> Option<&CardInstance> {
    if let Some(top) = card_at(state, slot) {
        return Some(top);
    }
    covering(state, slot).filter(|found| slot_of(state, found).is_some_and(|anchor| anchor.row == slot.row))
}

/// R3546000: whether every zone a GIGA at `anchor` fills passes `room`.
pub fn fits(anchor: ZoneSlot, room: impl Fn(ZoneSlot) -> bool) -> bool {
    spanned_slots(anchor).is_some_and(|span| span.into_iter().all(room))
}

/// R5359000: where a card a Fuse kept on the field anchors as GIGA: its lane when the four zones from there
/// exist and none is void (R3554002), the hole's (R3554000) or held (R64, B3.1 rule 6), else the lane to its
/// left. `None` otherwise, and for a carried Unit (R446) or one beneath a pile (§3.2, R13).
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

/// R3546000: where a GIGA with no named lane enters: the leftmost fit for a play (R64), else a move (R688).
pub fn entry_anchor(state: &GameState, player: PlayerId, row: Row) -> Option<ZoneSlot> {
    entry_anchor_where(state, player, row, |_| true)
}

/// `entry_anchor` with `allow` on the anchor lane (R3554003: a summon's half; R3554000: not the hole's).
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

/// R4990000: where `card` is summoned with no lane named (R64, R688): a GIGA fit if it enters GIGA
/// (R3546002).
pub fn summon_anchor(state: &GameState, player: PlayerId, card: &CardInstance) -> Option<ZoneSlot> {
    if enters_giga(state, card) {
        entry_anchor(state, player, Row::Units)
    } else {
        crate::zones::first_entry_zone(state, player, Row::Units)
    }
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
    if crate::layers::holds_lasting_giga(state, player) {
        entry_anchor(state, player, Row::Units).is_some()
    } else {
        crate::zones::first_entry_zone(state, player, Row::Units).is_some()
    }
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
