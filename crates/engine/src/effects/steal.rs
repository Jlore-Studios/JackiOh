//! Steal (SPEC §6.3): control is field-only, so the card keeps its owner's library or exile (R12, §3.2), but
//! goes to its controller's hand when bounced (R747) and graveyard when it dies (R2618000). It lands by R15,
//! keeping damage, buffs, counters and position (R78). R171: summoning sick (§4.1) with a fresh exertion. A
//! no-op steal (R13, R76) changes neither; one with no room destroys the card, unpreventably (R15, R4205000).

use serde::{Deserialize, Serialize};

use crate::combat::{enter_new_side, is_active_on_field};
use crate::effects::destroy::mark_destroyed_unpreventably;
use crate::effects::health::{SetStatsArgs, set_stats};
use crate::effects::radiant::{RadiantTarget, set_radiant};
use crate::effects::targets::{TargetSpec, instance_by_id_or_spec, instance_on_its_stay};
use crate::giga::{Size, entry_anchor, size_of};
use crate::script::{Effect, EffectContext};
use crate::state::{CardInstance, find_instance};
use crate::wire::{ControlHow, GameEvent, PlayerId, Row, opponent_of};
use crate::zones::{
    PlaceOnFieldOptions, ZoneSlot, in_units_row_or_standing, is_open, place_beneath_top, place_on_field,
    place_standing_on_field, remove_from_field, slot_of,
};

/// Which card: a pick (R81) or a captured id (K-Pop Fanatic's delayed steal, R76); plain data (CLAUDE.md rule
/// 5).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct StealTarget {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<TargetSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance_id: Option<String>,
    /// R282, R4205000: `steal` makes the card it took Radiant (#49's, M #97.4's Radiant faces).
    /// `give_control` ignores it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
    /// R9994008 (#49): `steal` then sets the Attack and Health of the Unit it took to this (R2198000).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stats: Option<i32>,
}

/// What `move_control` did with one card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MoveOutcome {
    /// It changed sides.
    Moved,
    /// Off the field, beneath a Stack pile or Dormant (R13, R1839000), or already the receiver's (R76).
    Unreached,
    /// No destination on the receiver's side (R15, R3546003).
    NoRoom,
}

/// R15: the same lane on the stealer's side if free, else its first free zone. R3546003, R7619009, R9762001: a
/// GIGA or a wide Unit takes the same lane whole (R64), else the leftmost fit (R64, R688), else nothing
/// (destroyed, R4205000). R4599016: a carried Unit (`carried`) crosses to the unit row (§5.1).
fn destination_for(
    ctx: &EffectContext<'_>,
    thief: PlayerId,
    card: &CardInstance,
    from: &ZoneSlot,
    carried: bool,
) -> Option<ZoneSlot> {
    // R9948000: or a Unit from a backrow to one with no room for another.
    let crowded = from.row == Row::Backrow
        && crate::zones::stands_in_backrow(ctx.state, card)
        && !crate::skirmish::backrow_has_room(ctx.state, thief);
    let row = if carried || crowded { Row::Units } else { from.row };
    let same_lane = ZoneSlot {
        player: thief,
        row,
        lane: from.lane,
    };
    let size = size_of(card);
    if size.fits(same_lane, |slot| is_open(ctx.state, slot)) {
        return Some(same_lane);
    }
    entry_anchor(ctx.state, thief, size, row)
}

/// One card to `ctx.controller`'s side; with no room destroyed in place, unpreventably (R4205000): no
/// `controlChanged`, R171 entry or R1854002 step; R59's check collects it.
fn take_control(ctx: &mut EffectContext<'_>, card: &CardInstance) -> MoveOutcome {
    let receiver = ctx.controller;
    let moved = move_control(ctx, card, receiver, ControlHow::Steal);
    if moved == MoveOutcome::NoRoom {
        mark_destroyed_unpreventably(ctx, card);
    }
    moved
}

/// One card to `receiver`'s side: R15's zone, R171's entry and `controlChanged` (`how`, R1366). Nothing moves
/// when off the field, dormant (R13), already `receiver`'s (R76) or roomless (R15): a steal destroys
/// (R4205000), a give leaves it (R803).
fn move_control(
    ctx: &mut EffectContext<'_>,
    card: &CardInstance,
    receiver: PlayerId,
    how: ControlHow,
) -> MoveOutcome {
    let Some(from) = slot_of(ctx.state, card) else {
        return MoveOutcome::Unreached;
    };
    // R13: a card dormant under a pile (#50's) is not taken.
    if !is_active_on_field(ctx.state, card) {
        return MoveOutcome::Unreached;
    }
    if card.controller == receiver {
        return MoveOutcome::Unreached;
    }
    let previous = card.controller;

    let carried = crate::zones::is_carried(ctx.state, card);
    let Some(to) = destination_for(ctx, receiver, card, &from, carried) else {
        return MoveOutcome::NoRoom;
    };

    let mut moving = card.clone();
    // R1081000: a Unit standing in a backrow zone is stolen standing.
    let stood = crate::zones::stands_in_backrow(ctx.state, card);
    let stands = stood && to.row == Row::Backrow;
    remove_from_field(ctx.state, &moving, Default::default());
    let landed = if stands {
        place_standing_on_field(ctx.state, &mut moving, to, Default::default())
    } else {
        place_on_field(ctx.state, &mut moving, to, Default::default())
    };
    if !landed {
        // Cannot happen (`to` was open); putting it back keeps the board legal.
        let options = PlaceOnFieldOptions { stack: Some(true) };
        if stood {
            place_standing_on_field(ctx.state, &mut moving, from, options);
        } else {
            place_on_field(ctx.state, &mut moving, from, options);
        }
        return MoveOutcome::Unreached;
    }

    // R171: entered its new side this turn.
    let placed = find_instance(ctx.state, &moving.id).cloned().unwrap_or(moving);
    enter_new_side(ctx, &placed, previous);

    // R33: a stolen face-down trap stays face-down, read by its new controller.
    ctx.events.push(GameEvent::ControlChanged {
        instance_id: placed.id.clone(),
        controller: to.player,
        row: to.row,
        lane: to.lane,
        former_id: None,
        how: Some(how),
    });
    // R1854002: a steal moves the thief's steal quests; a give does not.
    if how == ControlHow::Steal {
        crate::subsystems::quests::note_steal(ctx, to.player);
    }
    MoveOutcome::Moved
}

/// §6.3 Steal (#36 radiant, #49, #50): with no room, destroy it in place (R4205000; R963's Allure); `radiant`
/// makes it Radiant (R282).
pub fn steal(args: StealTarget) -> Effect {
    Effect::new("steal", move |ctx| {
        let Some(card) = instance_by_id_or_spec(ctx, args.instance_id.as_deref(), args.target.as_ref())
        else {
            return;
        };
        if take_control(ctx, &card) != MoveOutcome::Moved {
            return;
        }
        if args.radiant == Some(true) {
            let target = RadiantTarget {
                instance_id: Some(card.id.clone()),
                target: None,
            };
            (set_radiant(target).apply)(ctx);
        }
        if let Some(stats) = args.stats {
            let target = TargetSpec::Instance {
                instance_id: card.id.clone(),
            };
            (set_stats(SetStatsArgs {
                target,
                attack: stats,
                health: stats,
            })
            .apply)(ctx);
        }
    })
}

/// R1423: `steal`'s mirror to the opponent (R13, R15, R171; Meditative #6, #30), but a roomless card stays
/// (R803), not destroyed (R4205000).
pub fn give_control(args: StealTarget) -> Effect {
    Effect::new("giveControl", move |ctx| {
        let Some(card) = instance_by_id_or_spec(ctx, args.instance_id.as_deref(), args.target.as_ref())
        else {
            return;
        };
        let receiver = opponent_of(card.controller);
        move_control(ctx, &card, receiver, ControlHow::Give);
    })
}

/// `swapControl`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SwapControlArgs {
    /// The enemy Unit, on its stay (R174).
    pub instance_id: String,
}

/// R4590003 (IA #138 Social Engineer): both move at once, placed by R15 with their old zones counted free, so
/// nothing is destroyed; both sick (R171). Both must be active on the field (R13), controllers differing. The
/// taken is a `ControlHow::Steal`, the given a `ControlHow::Give`.
pub fn swap_control(args: SwapControlArgs) -> Effect {
    Effect::new("swapControl", move |ctx| {
        let Some(mine) = ctx
            .self_
            .as_ref()
            .and_then(|this| find_instance(ctx.state, &this.id))
        else {
            return;
        };
        let Some(theirs) = instance_on_its_stay(ctx, &args.instance_id) else {
            return;
        };
        let Some(my_slot) = slot_of(ctx.state, mine) else {
            return;
        };
        let Some(their_slot) = slot_of(ctx.state, &theirs) else {
            return;
        };
        if !is_active_on_field(ctx.state, mine) || !is_active_on_field(ctx.state, &theirs) {
            return;
        }
        if mine.controller == theirs.controller {
            return;
        }
        let mine_stands = crate::zones::stands_in_backrow(ctx.state, mine);
        let theirs_stands = crate::zones::stands_in_backrow(ctx.state, &theirs);
        // R4599016: read before both leave, for `destination_for`.
        let mine_carried = crate::zones::is_carried(ctx.state, mine);
        let theirs_carried = crate::zones::is_carried(ctx.state, &theirs);
        let mut mine = mine.clone();
        let mut theirs = theirs.clone();
        remove_from_field(ctx.state, &mine, Default::default());
        remove_from_field(ctx.state, &theirs, Default::default());
        // Both zones counted free (R15, R4590003).
        let mine_to = destination_for(ctx, theirs.controller, &mine, &my_slot, mine_carried);
        let theirs_to = destination_for(ctx, mine.controller, &theirs, &their_slot, theirs_carried);
        let (Some(mine_to), Some(theirs_to)) = (mine_to, theirs_to) else {
            // Cannot happen (`to` was open); putting both back keeps the board legal.
            let options = PlaceOnFieldOptions { stack: Some(true) };
            if mine_stands {
                place_standing_on_field(ctx.state, &mut mine, my_slot, options);
            } else {
                place_on_field(ctx.state, &mut mine, my_slot, options);
            }
            if theirs_stands {
                place_standing_on_field(ctx.state, &mut theirs, their_slot, options);
            } else {
                place_on_field(ctx.state, &mut theirs, their_slot, options);
            }
            return;
        };
        let mine_previous = mine.controller;
        let theirs_previous = theirs.controller;
        if mine_stands {
            place_standing_on_field(ctx.state, &mut mine, mine_to, Default::default());
        } else {
            place_on_field(ctx.state, &mut mine, mine_to, Default::default());
        }
        if theirs_stands {
            place_standing_on_field(ctx.state, &mut theirs, theirs_to, Default::default());
        } else {
            place_on_field(ctx.state, &mut theirs, theirs_to, Default::default());
        }
        // R171: entered their new sides this turn.
        let placed_mine = find_instance(ctx.state, &mine.id).cloned().unwrap_or(mine);
        enter_new_side(ctx, &placed_mine, mine_previous);
        let placed_theirs = find_instance(ctx.state, &theirs.id).cloned().unwrap_or(theirs);
        enter_new_side(ctx, &placed_theirs, theirs_previous);
        ctx.events.push(GameEvent::ControlChanged {
            instance_id: placed_mine.id.clone(),
            controller: mine_to.player,
            row: mine_to.row,
            lane: mine_to.lane,
            former_id: None,
            how: Some(ControlHow::Give),
        });
        ctx.events.push(GameEvent::ControlChanged {
            instance_id: placed_theirs.id.clone(),
            controller: theirs_to.player,
            row: theirs_to.row,
            lane: theirs_to.lane,
            former_id: None,
            how: Some(ControlHow::Steal),
        });
        // R1854002: the taken Unit is a steal.
        crate::subsystems::quests::note_steal(ctx, theirs_to.player);
    })
}

/// MD-F16, R1284: capture an opponent's card, dormant beneath the holder under its controller.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct CaptureArgs {
    pub instance_id: String,
}

pub fn capture(args: CaptureArgs) -> Effect {
    Effect::new("capture", move |ctx| {
        let Some(holder_live) = ctx.self_.as_ref().and_then(|c| find_instance(ctx.state, &c.id)) else {
            return;
        };
        let Some(holder_slot) = slot_of(ctx.state, holder_live) else {
            return;
        };
        // R1081000: a captor standing in the backrow counts.
        if !in_units_row_or_standing(ctx.state, holder_live) || !is_active_on_field(ctx.state, holder_live) {
            return;
        }
        let Some(target_card) = instance_on_its_stay(ctx, &args.instance_id) else {
            return;
        };
        // R1081000: likewise a target.
        if !in_units_row_or_standing(ctx.state, &target_card) || !is_active_on_field(ctx.state, &target_card)
        {
            return;
        }
        if target_card.id == holder_live.id || target_card.controller == holder_live.controller {
            return;
        }
        // R3546000, R9699000: no GIGA or wide captor or captive.
        let whole = |card: &CardInstance| size_of(card) != Size::One;
        if whole(holder_live) || whole(&target_card) {
            return;
        }

        let previous = target_card.controller;
        let mut moving = target_card.clone();
        remove_from_field(ctx.state, &moving, Default::default());
        if !place_beneath_top(ctx.state, &mut moving, holder_slot) {
            return;
        }

        let placed = find_instance(ctx.state, &moving.id).cloned().unwrap_or(moving);
        enter_new_side(ctx, &placed, previous);

        ctx.events.push(GameEvent::ControlChanged {
            instance_id: placed.id.clone(),
            controller: holder_slot.player,
            row: holder_slot.row,
            lane: holder_slot.lane,
            former_id: None,
            how: Some(ControlHow::Steal),
        });
        // R1854002: a capture is a steal.
        crate::subsystems::quests::note_steal(ctx, holder_slot.player);
    })
}
