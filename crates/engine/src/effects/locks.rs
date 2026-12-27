//! The Lock variants and Unlock (docs/classic-sets.md B5 E20; SPEC §3.2 Lock). A Lock lives on the zone,
//! evicting nothing; the zone takes no play until Unlocked, though summons, moves and returns enter (R688,
//! R5380000).

use serde::{Deserialize, Serialize};

use crate::giga::filled_slots;
use crate::script::{Effect, EffectContext, EngineSink};
use crate::state::find_instance;
use crate::stays::{event_mark, left_field_after};
use crate::wire::{GameEvent, Row, ZoneName};
use crate::work::EVENT_KEY;
use crate::zones::{BOTH_ROWS, ZoneSlot, is_locked, lock_zone, row_size, slot_of, slots_of, unlock_zone};

use super::targets::{ScopeSide, TargetSpec, instance_of, sides_of};

/// Sides and rows a zone-wide Lock or Unlock covers; default all.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ZoneScope {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side: Option<ScopeSide>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rows: Option<Vec<Row>>,
}

/// R68's walk: side by side, units then backrow, lane 1 upward.
fn zones_in_scope(ctx: &EffectContext<'_>, scope: &ZoneScope) -> Vec<ZoneSlot> {
    let rows: Vec<Row> = scope.rows.clone().unwrap_or_else(|| BOTH_ROWS.to_vec());
    sides_of(ctx, scope.side)
        .into_iter()
        .flat_map(|player| {
            rows.iter()
                .flat_map(move |row| slots_of(player, *row))
                .collect::<Vec<ZoneSlot>>()
        })
        .collect()
}

/// Locks each of `slots` in order, one `locked` event each; a zone Locked already gives none.
pub(crate) fn lock_slots(sink: &mut EngineSink<'_>, slots: &[ZoneSlot]) {
    for slot in slots {
        if is_locked(sink.state, slot) {
            continue;
        }
        lock_zone(sink.state, slot);
        sink.events.push(GameEvent::Locked {
            player: slot.player,
            row: slot.row,
            lane: slot.lane,
        });
    }
}

/// Unlocks each of `slots` in order, one `unlocked` event each; an open zone gives none.
pub(crate) fn unlock_slots(sink: &mut EngineSink<'_>, slots: &[ZoneSlot]) {
    for slot in slots {
        if !is_locked(sink.state, slot) {
            continue;
        }
        unlock_zone(sink.state, slot);
        sink.events.push(GameEvent::Unlocked {
            player: slot.player,
            row: slot.row,
            lane: slot.lane,
        });
    }
}

/// Which lane: the one a card stands in (default `self`), or a number.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(untagged)]
pub enum LaneSpec {
    Lane(i32),
    Card(TargetSpec),
}

/// R3546001: the named lane, or every lane the card stands in (both for a GIGA).
fn lane_of(ctx: &EffectContext<'_>, spec: &LaneSpec) -> Vec<i32> {
    let card = match spec {
        LaneSpec::Lane(lane) => {
            return if *lane >= 1 && *lane <= row_size(Row::Units) {
                vec![*lane]
            } else {
                Vec::new()
            };
        }
        LaneSpec::Card(TargetSpec::SelfCard) => ctx.live_self().cloned(),
        LaneSpec::Card(other) => instance_of(ctx, other),
    };
    card.map(|card| crate::giga::lanes_of(&card)).unwrap_or_default()
}

/// `lockLane`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct LockLaneArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lane: Option<LaneSpec>,
    #[serde(flatten)]
    pub scope: ZoneScope,
}

/// B5 E20, §3.1: Lock every scoped zone of a lane, "this lane" the running card's; the locker stays.
pub fn lock_lane(args: LockLaneArgs) -> Effect {
    Effect::new("lockLane", move |ctx| {
        let spec = args.lane.clone().unwrap_or(LaneSpec::Card(TargetSpec::SelfCard));
        let lanes = lane_of(ctx, &spec);
        if lanes.is_empty() {
            return;
        }
        let mut zones = zones_in_scope(ctx, &args.scope);
        zones.retain(|slot| lanes.contains(&slot.lane));
        lock_slots(ctx, &zones);
    })
}

/// The zones an arrival's permanent just entered, every one it fills in its row (R9386000): a `cardPlayed`
/// card's still on the play's stay (R174, R212), or a `summoned`'s, the event's one zone once its card stands
/// elsewhere.
fn zones_played_into(ctx: &EffectContext<'_>, event: &GameEvent) -> Vec<ZoneSlot> {
    match event {
        GameEvent::Summoned {
            player,
            row,
            lane,
            instance_id,
            ..
        } => {
            let named = ZoneSlot {
                player: *player,
                row: *row,
                lane: *lane,
            };
            find_instance(ctx.state, instance_id)
                .filter(|card| slot_of(ctx.state, card) == Some(named))
                .map_or_else(|| vec![named], |card| filled_slots(ctx.state, card))
        }
        GameEvent::CardPlayed { instance_id, .. } | GameEvent::CardResolved { instance_id, .. } => {
            find_instance(ctx.state, instance_id)
                .filter(|card| card.zone.z() == ZoneName::Field)
                .filter(|card| {
                    event_mark(event).is_none_or(|mark| !left_field_after(ctx.state, mark, &card.id))
                })
                .map(|card| filled_slots(ctx.state, card))
                .unwrap_or_default()
        }
        _ => Vec::new(),
    }
}

/// Whether [`lock_played_zone`] finds a zone to Lock for `event`: a trigger's `when`, so a play that fills no
/// zone queues nothing.
pub fn fills_a_zone(ctx: &EffectContext<'_>, event: &GameEvent) -> bool {
    !zones_played_into(ctx, event).is_empty()
}

/// `lockPlayedZone`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct LockPlayedZoneArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event: Option<GameEvent>,
}

/// B5 E20: Lock the zones a permanent was just played into (`event`, default the captured one; R9386000); a
/// Spell or a moved permanent locks nothing.
pub fn lock_played_zone(args: LockPlayedZoneArgs) -> Effect {
    Effect::new("lockPlayedZone", move |ctx| {
        // Captured events are JSON in the data bag (SURFACE §4.4.10).
        let event = match &args.event {
            Some(event) => Some(event.clone()),
            None => ctx
                .data
                .get(EVENT_KEY)
                .and_then(|value| serde_json::from_value::<GameEvent>(value.clone()).ok()),
        };
        let Some(event) = event else {
            return;
        };
        let zones = zones_played_into(ctx, &event);
        lock_slots(ctx, &zones);
    })
}

/// B5 E20: Lock one random unlocked scoped zone, occupied or not (one draw, R60).
pub fn lock_random_zone(args: ZoneScope) -> Effect {
    Effect::new("lockRandomZone", move |ctx| {
        let open: Vec<ZoneSlot> = zones_in_scope(ctx, &args)
            .into_iter()
            .filter(|slot| !is_locked(ctx.state, slot))
            .collect();
        if open.is_empty() {
            return;
        }
        let at = ctx.rng.int(open.len() as i32);
        if let Some(slot) = open.get(at as usize) {
            lock_slots(ctx, &[*slot]);
        }
    })
}

/// R900: Unlock one random Locked zone (R60), none if none (R129).
pub fn unlock_random_zone(args: ZoneScope) -> Effect {
    Effect::new("unlockRandomZone", move |ctx| {
        let locked: Vec<ZoneSlot> = zones_in_scope(ctx, &args)
            .into_iter()
            .filter(|slot| is_locked(ctx.state, slot))
            .collect();
        if locked.is_empty() {
            return;
        }
        let at = ctx.rng.int(locked.len() as i32);
        if let Some(slot) = locked.get(at as usize) {
            unlock_slots(ctx, &[*slot]);
        }
    })
}

/// B5 E20: Unlock every Locked zone the scope covers, in R68's walk.
pub fn unlock_all(args: ZoneScope) -> Effect {
    Effect::new("unlockAll", move |ctx| {
        let zones = zones_in_scope(ctx, &args);
        unlock_slots(ctx, &zones);
    })
}
