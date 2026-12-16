//! Rotation: Silly Silas (#52) turns both rings, units and backrow, one step (SPEC §3.1, R14): the rotating
//! player's lanes 1 to 5, then the opponent's 5 to 1 (§3.1), in the declared direction (R81).
//!
//! Cards never leave the field, so R78's reset never runs (R14). Crossing the center line changes
//! `controller` and is an entry (R171, summoning sick); the owner never changes (R12, R747); a face-down trap
//! keeps `face_up` (R33).

use std::borrow::Borrow;

use serde::{Deserialize, Serialize};

use crate::config::ROTATION_RING;
use crate::script::EngineSink;
use crate::state::{CardInstance, GameState, find_instance, find_instance_mut};
use crate::wire::{GameEvent, PlayerId, Row, ZoneName};
use crate::zones::ZoneSlot;

pub use crate::wire::RotationDirection;

/// R14: two rings, rotated together.
pub const ROTATION_ROWS: &[Row] = &[Row::Units, Row::Backrow];

// R14: `ROTATION_RING` must match.
const _: () = assert!(
    matches!(ROTATION_RING.as_bytes(), b"two-rings"),
    "R14: subsystems/rotation.rs turns two independent rings, the units and the backrow"
);

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RotationArgs {
    pub direction: RotationDirection,
    /// The rotating player (§3.1, §8 #52).
    pub perspective: PlayerId,
    /// #52 radiant: a card crossing away from `perspective` bounces home at cost 0 instead (R14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct RotationResult {
    /// Cards that moved, unit ring first.
    pub moved: Vec<String>,
    /// Cards that crossed (R12), entering this turn (R171).
    pub crossed: Vec<String>,
    /// Cards sent home: reserved destination or radiant bounce (R14).
    pub bounced: Vec<String>,
}

/// One zone's cards and destination; a pile travels whole (§3.2).
struct RingEntry {
    from: ZoneSlot,
    to: ZoneSlot,
    cards: Vec<CardInstance>,
    /// R446: a carrier's Unit here, put back on its carrier; others land as they lay (R1081000).
    carried: Option<String>,
}

/// A zone's cards, top first, dormant ones included (§3.2).
fn contents_of(state: &GameState, slot: &ZoneSlot) -> Vec<CardInstance> {
    // B5 E21, R446.
    crate::zones::zone_contents(state, slot)
        .into_iter()
        .map(|card| Borrow::<CardInstance>::borrow(&card).clone())
        .collect()
}

/// A Locked zone takes a rotating card (R831000, R688); one reserved for a dying Reborn unit does not (§3.2,
/// R64).
fn can_accept(state: &GameState, slot: &ZoneSlot) -> bool {
    // R3554002: a void destination bounces instead.
    !crate::zones::is_reserved(state, slot) && !crate::geometry::is_void(state, *slot)
}

/// Rebuilt bottom up, keeping the top card (§3.2).
fn place_contents(state: &mut GameState, cards: &[CardInstance], carried: Option<&str>, to: &ZoneSlot) {
    for (placed, card) in cards.iter().rev().enumerate() {
        // Every ring zone was emptied first, so this cannot refuse.
        let options = crate::zones::PlaceOnFieldOptions {
            stack: Some(placed > 0),
        };
        let landed = if carried == Some(card.id.as_str()) {
            crate::zones::place_on_field(state, &mut card.clone(), to, options)
        } else {
            crate::zones::place_standing_on_field(state, &mut card.clone(), to, options)
        };
        if !landed {
            panic!(
                "rotation could not place {} in {} {} {}",
                card.id, to.player, to.row, to.lane
            );
        }
    }
}

/// R14: to its controller's hand (R747, §6.3); a full hand burns it (§2.4, R4), a token vanishes (R11).
/// `cost_override`: the radiant 0.
fn bounce_home(sink: &mut EngineSink<'_>, card: &CardInstance, cost_override: Option<i32>) {
    crate::effects::move_::bounce_card(sink, card);
    // §8 #52 radiant: the 0 rides only a card in hand (R78).
    let Some(cost_override) = cost_override else {
        return;
    };
    let Some(landed) = find_instance_mut(sink.state, &card.id) else {
        return;
    };
    if landed.zone.z() != ZoneName::Hand {
        return;
    }
    landed.cost_override = Some(cost_override);
    let landed = landed.clone();
    // §10.3: as #31's +1, announced once landed (R215) as its cost now (R65), redacted for the other seat
    // (R177).
    let cost = crate::mana::effective_cost(sink.state, &landed, Default::default());
    sink.events.push(GameEvent::CostChanged {
        instance_id: landed.id.clone(),
        cost,
        hidden_from: None,
    });
}

/// Rotate both rings one step (§3.1, R14, §8 #52), Silas included; all cards leave before any lands. Events
/// (§10.3): `rotated`, then `controlChanged` and `bounced` in ring order.
pub fn rotate_rings(sink: &mut EngineSink<'_>, args: &RotationArgs) -> RotationResult {
    let radiant = args.radiant == Some(true);

    let entries: Vec<RingEntry> = {
        let state: &GameState = sink.state;
        ROTATION_ROWS
            .iter()
            .flat_map(|row| {
                crate::zones::ring_order(*row, args.perspective)
                    .into_iter()
                    .map(|from| RingEntry {
                        to: crate::zones::ring_neighbor(from, args.direction, args.perspective),
                        cards: contents_of(state, &from),
                        carried: crate::zones::carried_at(state, from).map(|unit| unit.id.clone()),
                        from,
                    })
                    .collect::<Vec<_>>()
            })
            .filter(|entry| !entry.cards.is_empty())
            .collect()
    };

    sink.events.push(GameEvent::Rotated {
        direction: args.direction,
    });

    for entry in &entries {
        for card in &entry.cards {
            let options = crate::zones::RemoveFromFieldOptions {
                with_pile: Some(true),
            };
            crate::zones::remove_from_field(sink.state, card, options);
        }
    }

    let mut result = RotationResult::default();

    // R3546003, R5865946: plain tops land first, so a GIGA or a wide Unit fits around them.
    let whole = |card: &CardInstance| crate::giga::is_giga(card) || crate::giga::is_wide(card);
    let (plain, giga): (Vec<&RingEntry>, Vec<&RingEntry>) = entries
        .iter()
        .partition(|entry| !entry.cards.first().is_some_and(whole));
    for entry in plain.into_iter().chain(giga) {
        let crosses = entry.to.player != entry.from.player;

        // #52 radiant: leaving the rotating side bounces home at 0 (R747); crossing onto it is plain (R14,
        // R171).
        if radiant && crosses && entry.from.player == args.perspective {
            for card in &entry.cards {
                bounce_home(sink, card, Some(0));
                result.bounced.push(card.id.clone());
            }
            continue;
        }

        // R14, R88: reserved bounces home; Locked accepts (R831000).
        if !can_accept(sink.state, &entry.to) {
            for card in &entry.cards {
                bounce_home(sink, card, None);
                result.bounced.push(card.id.clone());
            }
            continue;
        }
        // R3546003, R5865946: a GIGA or a wide Unit rotates whole or bounces, before `place_contents` panics.
        let room = |slot: ZoneSlot| can_accept(sink.state, &slot) && crate::zones::is_empty(sink.state, slot);
        let top = entry.cards.first();
        if (top.is_some_and(crate::giga::is_giga) && !crate::giga::fits(entry.to, room))
            || (top.is_some_and(crate::giga::is_wide) && !crate::giga::wide_fits(entry.to, room))
        {
            for card in &entry.cards {
                bounce_home(sink, card, None);
                result.bounced.push(card.id.clone());
            }
            continue;
        }

        let before: Vec<PlayerId> = entry.cards.iter().map(|card| card.controller).collect();
        place_contents(sink.state, &entry.cards, entry.carried.as_deref(), &entry.to);

        for (at, card) in entry.cards.iter().enumerate() {
            result.moved.push(card.id.clone());
            let Some(previous) = before.get(at).copied() else {
                continue;
            };
            let Some(placed) = find_instance(sink.state, &card.id).cloned() else {
                continue;
            };
            if placed.controller == previous {
                continue;
            }
            crate::combat::enter_new_side(sink, &placed, previous);
            result.crossed.push(card.id.clone());
            sink.events.push(GameEvent::ControlChanged {
                instance_id: card.id.clone(),
                controller: placed.controller,
                row: entry.to.row,
                lane: entry.to.lane,
                former_id: None,
                how: None,
            });
        }
    }

    result
}
