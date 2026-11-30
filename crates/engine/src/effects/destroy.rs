//! Destroy and Sacrifice (SPEC §6.3, §4.5). Destroy only marks; the next state check moves the card
//! (Indestructible, Reborn, the Death order). Sacrifice is immediate. `destroy_all` and `destroy_adjacent_to`
//! mark a scope (§3.1, §3.2), all collected by one state check after the effect (R59).

use serde::{Deserialize, Serialize};

use super::targets::{
    BoardScope, PlayerSpec, TargetSpec, adjacent_to_aimed, cards_in_scope_aimed, instance_of, player_of,
};
use crate::damage::already_killed;
use crate::script::{Effect, EffectContext};
use crate::state::{CardInstance, GameState, find_instance, find_instance_mut};
use crate::state_check::sacrifice_now;
use crate::wire::{Row, TargetAim, ZoneName};
use crate::zones::ZoneSlot;

/// The mark every destroy leaves (§6.3, §4.5 step 1). No damage instance, so an earlier non-lethal hit gets
/// no credit (R42's lethal source, R89's `killerId` read `lastDamagedBy`); a unit already killed keeps its
/// killer (`damage::already_killed`, R42).
fn mark_destroyed(state: &mut GameState, card: &CardInstance) {
    let Some(current) = find_instance(state, &card.id) else {
        return;
    };
    // R1081000: a backrow-standing Unit keeps its killer's credit too.
    let killed = crate::zones::in_units_row_or_standing(state, current) && already_killed(state, current);
    let Some(live) = find_instance_mut(state, &card.id) else {
        return;
    };
    live.marked_destroyed = Some(true);
    if !killed {
        live.last_damaged_by = None;
    }
}

/// `mark_destroyed` by `ctx`'s effect list, which the fuzz monitor keeps against the check's killerless
/// `destroyed` (R5432000).
fn mark_destroyed_by(ctx: &mut EffectContext<'_>, card: &CardInstance) {
    mark_destroyed(&mut *ctx.state, card);
    #[cfg(feature = "testkit")]
    crate::testkit::seams::record_destroy_mark(ctx, &card.id);
}

/// R4205000: a roomless steal's mark (§6.3 Steal): collected by R59's check in R68's order but unpreventable:
/// §4.5 drops no Indestructible mark of it (R46) and offers no "would die"; a destroy-to-exile aura still
/// exiles it (R1849002).
pub(crate) fn mark_destroyed_unpreventably(ctx: &mut EffectContext<'_>, card: &CardInstance) {
    mark_destroyed_by(ctx, card);
    if let Some(live) = find_instance_mut(&mut *ctx.state, &card.id) {
        live.unpreventable_destroy = Some(true);
    }
}

/// `destroy`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct DestroyArgs {
    pub target: TargetSpec,
}

/// §6.3 Destroy: mark only. §4.5 step 1 moves it to its controller's graveyard as theirs (R2618000) and fires
/// Death, Indestructible ignoring the mark (R46); so several destroys die together (R59).
pub fn destroy(args: DestroyArgs) -> Effect {
    Effect::new("destroy", move |ctx| {
        let Some(card) = instance_of(ctx, &args.target) else {
            return;
        };
        if card.zone.z() != ZoneName::Field {
            return;
        }
        // R4586004: a warded face-down card is passed over.
        if crate::face_down::face_down_warded(ctx.state, &card, ctx.controller) {
            return;
        }
        mark_destroyed_by(ctx, &card);
    })
}

/// §6.3 Destroy, board-wide (#2, #17, #43, #88): marks only, so ONE state check (R59) collects the board, no
/// Death firing while others stand. Indestructible is NOT filtered: §4.5 drops its mark, sets Attack
/// Position, suppresses Taunt (R46). `rows` defaults to `["units"]` (§6.3).
pub fn destroy_all(args: BoardScope) -> Effect {
    Effect::new("destroyAll", move |ctx| {
        // MD-B1, R940: harmful — an immune card in a tribal scope is skipped.
        for card in cards_in_scope_aimed(ctx, &args, TargetAim::Harm) {
            // R4586004: a warded face-down card is passed over.
            if crate::face_down::face_down_warded(ctx.state, &card, ctx.controller) {
                continue;
            }
            mark_destroyed_by(ctx, &card);
        }
    })
}

/// `destroy_adjacent_to`'s arguments: `target` beside the scope's fields.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct DestroyAdjacentToArgs {
    pub target: TargetSpec,
    #[serde(flatten)]
    pub scope: BoardScope,
}

/// §3.1 Adjacent destroy: mark lanes N-1 and N+1 on the target's side and row, not the target (#16 radiant
/// pairs a `destroy`, all dying under R59). No target or neighbours: fizzles.
pub fn destroy_adjacent_to(args: DestroyAdjacentToArgs) -> Effect {
    Effect::new("destroyAdjacentTo", move |ctx| {
        let DestroyAdjacentToArgs { target, scope } = &args;
        for card in adjacent_to_aimed(ctx, target, scope, TargetAim::Harm) {
            mark_destroyed_by(ctx, &card);
        }
    })
}

/// `crush`'s arguments: the zone, its side relative to the controller.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct CrushArgs {
    pub player: PlayerSpec,
    /// The zone's row; default units.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub row: Option<Row>,
    pub lane: i32,
    /// R5238003: only Units beneath the running card in that pile (none if it is not there). Absent: every
    /// Unit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beneath_only: Option<bool>,
}

/// R5238003: ids beneath the running card in `slot` (`zones::zone_contents`, top first); none if absent.
fn beneath_running(ctx: &crate::script::EffectContext<'_>, slot: ZoneSlot) -> Vec<String> {
    let Some(me) = ctx.self_.as_ref().map(|card| card.id.clone()) else {
        return Vec::new();
    };
    let contents = crate::zones::zone_contents(&*ctx.state, slot);
    match contents.iter().position(|card| card.id == me) {
        Some(at) => contents[at + 1..].iter().map(|card| card.id.clone()).collect(),
        None => Vec::new(),
    }
}

/// R5048000: a crush's Units: the zone's Unit cards (a pile, a backrow-standing Unit; R4665000: not one lying
/// on a unit zone), else the covering GIGA Unit. No Trap, Field Spell or other non-Unit.
pub fn crushed_in(state: &GameState, slot: ZoneSlot) -> Vec<CardInstance> {
    let mut below = crate::zones::zone_contents(state, slot);
    if below.is_empty()
        && let Some(giga) = crate::giga::covering(state, slot)
    {
        below.push(giga.clone());
    }
    below
        .into_iter()
        .filter(|card| crate::zones::in_units_row_or_standing(state, card))
        .collect()
}

/// R5048000 Crush (S+ #121): destroy every Unit in the zone (`crushed_in`) as §6.3 Destroy does (R59, R46),
/// so a card summoned there after the check finds it free. A text, no keyword. R5117000: a Spell's skips
/// Units Immune to Spells (R4453000).
pub fn crush(args: CrushArgs) -> Effect {
    Effect::new("crush", move |ctx| {
        let slot = ZoneSlot {
            player: player_of(ctx, args.player),
            row: args.row.unwrap_or(Row::Units),
            lane: args.lane,
        };
        // R5238003: with `beneath_only`, the running card and those above stand.
        let beneath: Option<Vec<String>> =
            (args.beneath_only == Some(true)).then(|| beneath_running(ctx, slot));
        for card in crushed_in(ctx.state, slot) {
            if beneath.as_ref().is_some_and(|ids| !ids.contains(&card.id)) {
                continue;
            }
            if crate::restrictions::unaffected_by(ctx, &card) {
                continue;
            }
            if beneath.is_some() {
                crush_dormant(ctx, card);
                continue;
            }
            mark_destroyed_by(ctx, &card);
        }
    })
}

/// R5238003: a card beneath lies dormant, off the field for §4.5 (R13), so no check would collect it: it goes
/// to the graveyard at once via `send_to_graveyard`, text dormant, no Death. Indestructible stays (R46).
fn crush_dormant(ctx: &mut crate::script::EffectContext<'_>, mut card: CardInstance) {
    if crate::layers::unit_has(ctx.state, &card, crate::wire::KeywordKind::Indestructible) {
        return;
    }
    let moved = crate::zones::move_to_zone(
        ctx.state,
        &mut card,
        crate::zones::OffFieldZone::Graveyard,
        Default::default(),
    );
    let landed = find_instance(ctx.state, &card.id).cloned().unwrap_or(card);
    crate::zones::report_graveyard_landing(ctx, &landed, moved);
}

/// `sacrifice`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SacrificeArgs {
    pub target: TargetSpec,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allow_enemy: Option<bool>,
}

/// §6.3 Sacrifice: your card goes straight to the graveyard past Indestructible, a full death (R55's counter,
/// Death reading it as it was, R78, §6.1's Reborn): §4.5's pass for one card (`sacrifice_now`). A token
/// vanishes (R11). `allowEnemy`: Tribute's enemy aim (#55).
pub fn sacrifice(args: SacrificeArgs) -> Effect {
    Effect::new("sacrifice", move |ctx| {
        let Some(card) = instance_of(ctx, &args.target) else {
            return;
        };
        if card.zone.z() != ZoneName::Field {
            return;
        }
        if card.controller != ctx.controller && args.allow_enemy != Some(true) {
            return;
        }
        sacrifice_now(ctx, &card);
    })
}
