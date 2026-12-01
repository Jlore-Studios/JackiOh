//! How an effect names its target: a script writes a spec and the engine resolves it (CLAUDE.md rule 5). A
//! named card is an owned copy; to change it, look it up by `id` (`state::find_instance_mut`).

use serde::{Deserialize, Serialize};

use crate::damage::DamageTarget;
use crate::faces::card_type_of;
use crate::restrictions::unaffected_by;
use crate::script::EffectContext;
use crate::state::{CardInstance, find_instance};
use crate::stays::{exit_mark, left_field_after};
use crate::wire::{CardType, GameEvent, PlayerId, Row, Selection, Tag, TargetAim, ZoneName, opponent_of};
use crate::zones::{
    ZoneSlot, card_at, carried_units_of, is_buried, is_standing_unit, row_size, slots_of, standing_units_of,
};

/// Which card or hero an effect names (discriminated on `of`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(tag = "of", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum TargetSpec {
    /// The unit running the script.
    #[serde(rename = "self")]
    SelfCard,
    SelfHero,
    EnemyHero,
    /// A card whose id the script holds (a `Resume`'s data, #50 Kpop Fanatic, or an enclosing scope).
    Instance {
        instance_id: String,
    },
    /// The n-th selection the play carried (R81), default the first.
    Chosen {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        index: Option<usize>,
    },
}

/// `"self" | "enemy"`: a player relative to the controller.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum PlayerSpec {
    #[serde(rename = "self")]
    SelfSide,
    #[serde(rename = "enemy")]
    Enemy,
}

pub fn player_of(ctx: &EffectContext<'_>, spec: PlayerSpec) -> PlayerId {
    match spec {
        PlayerSpec::SelfSide => ctx.controller,
        PlayerSpec::Enemy => opponent_of(ctx.controller),
    }
}

pub fn resolve_target(ctx: &EffectContext<'_>, spec: &TargetSpec) -> Option<DamageTarget> {
    let index = match spec {
        TargetSpec::SelfCard => {
            // R1839000: a Dormant "this" is passed by too.
            return self_on_its_stay(ctx)
                .filter(|instance| !crate::slumber::is_slumbering(instance))
                .map(|instance| DamageTarget::Unit { instance });
        }
        TargetSpec::SelfHero => {
            return Some(DamageTarget::Hero {
                player: ctx.controller,
            });
        }
        TargetSpec::EnemyHero => {
            return Some(DamageTarget::Hero {
                player: opponent_of(ctx.controller),
            });
        }
        TargetSpec::Instance { instance_id } => {
            return instance_on_its_stay(ctx, instance_id).map(|instance| DamageTarget::Unit { instance });
        }
        TargetSpec::Chosen { index } => index.unwrap_or(0),
    };

    let selection = ctx.targets.get(index)?;
    match selection {
        Selection::Hero { player } => Some(DamageTarget::Hero { player: *player }),
        Selection::Instance { instance_id } => {
            let instance = find_instance(ctx.state, instance_id)?;
            // R174: a field pick is that stay, gone once an earlier effect took it off (R83, R78, §8
            // Conventions), across a split (R113) or a trap's answer (§10.5 step 4); an answer's pick is its
            // prompt's (`ctx.chosenFrom`, §10.6).
            if left_field_after(ctx.state, stay_mark_of(ctx, &instance.id), &instance.id) {
                return None;
            }
            // R3806001: an off-field pick this run put into a graveyard or exile is gone too (fused S #111
            // taking S+ #23's pick).
            if put_away_since(ctx, instance) {
                return None;
            }
            // §3.2, R13: nor one buried under a Stack pile (§10.5 step 4): #61's copy, #22's meal and #68's
            // damage fizzle.
            if is_buried(ctx.state, instance) {
                return None;
            }
            // B5 E35: nor one since immune to Spells.
            if unaffected_by(ctx, instance) {
                return None;
            }
            // R3554003: nor one across the slash.
            if !crate::geometry::reaches(ctx.state, ctx.self_.as_ref(), instance) {
                return None;
            }
            Some(DamageTarget::Unit {
                instance: instance.clone(),
            })
        }
        _ => None,
    }
}

/// R3806001: whether this run put `instance` in a graveyard or exile (an `enteredGraveyard` or `exiled` event
/// since `ctx.events_from`, R136).
fn put_away_since(ctx: &EffectContext<'_>, instance: &CardInstance) -> bool {
    matches!(instance.zone.z(), ZoneName::Graveyard | ZoneName::Exile)
        && ctx.sink.events.iter().skip(ctx.events_from).any(|event| {
            matches!(
                event,
                GameEvent::EnteredGraveyard { instance_id, .. } | GameEvent::Exiled { instance_id, .. }
                    if *instance_id == instance.id
            )
        })
}

/// R174: a card named by id, on its stay from the run's start (`stay_mark_of`), as when chosen (R83, R113).
pub fn instance_on_its_stay(ctx: &EffectContext<'_>, instance_id: &str) -> Option<CardInstance> {
    let instance = find_instance(ctx.state, instance_id)?;
    // §3.2, R13: buried under a Stack pile is off the field.
    if is_buried(ctx.state, instance) {
        return None;
    }
    // B5 E35: immune to Spells, by id as when chosen.
    if unaffected_by(ctx, instance) {
        return None;
    }
    // R3554003: across the slash.
    if !crate::geometry::reaches(ctx.state, ctx.self_.as_ref(), instance) {
        return None;
    }
    if left_field_after(ctx.state, stay_mark_of(ctx, &instance.id), &instance.id) {
        None
    } else {
        Some(instance.clone())
    }
}

/// R174: the running card (`EffectContext::live_self`) while on its stay from the run's start: once off the
/// field (#22's sacrifice, radiant #52's bounce) it is gone, even back. A card never on the field has no stay
/// to lose; a Death hook's snapshot (R89) died first.
pub fn self_on_its_stay(ctx: &EffectContext<'_>) -> Option<CardInstance> {
    let this = ctx.live_self()?;
    if left_field_since(ctx, &this.id) {
        None
    } else {
        Some(this.clone())
    }
}

/// R174: whether a card stands on its stay from the script's start (`stay_mark_of`).
pub fn stands_since_script_began(ctx: &EffectContext<'_>, instance_id: &str) -> bool {
    let Some(card) = find_instance(ctx.state, instance_id) else {
        return false;
    };
    if card.zone.z() != ZoneName::Field {
        return false;
    }
    !left_field_after(ctx.state, stay_mark_of(ctx, instance_id), instance_id)
}

/// R174: whether a card has left the field since the script began (`ctx.exits_from`).
fn left_field_since(ctx: &EffectContext<'_>, instance_id: &str) -> bool {
    let mark = ctx.exits_from.unwrap_or_else(|| exit_mark(ctx.state));
    left_field_after(ctx.state, mark, instance_id)
}

/// R174, §10.6: the departure mark a stay is judged from: an answered pick's prompt (`ctx.chosen_from`, #50's
/// shape), a queued trigger's event (`ctx.event_stay`, R212), else the run's start (`ctx.exits_from`).
fn stay_mark_of(ctx: &EffectContext<'_>, instance_id: &str) -> u32 {
    let picked = ctx.chosen_from.is_some()
        && ctx.targets.iter().any(
            |selection| matches!(selection, Selection::Instance { instance_id: id } if id == instance_id),
        );
    if picked && let Some(chosen_from) = ctx.chosen_from {
        return chosen_from;
    }
    if let Some(stay) = &ctx.event_stay
        && stay.ids.iter().any(|id| id == instance_id)
    {
        return stay.from;
    }
    ctx.exits_from.unwrap_or_else(|| exit_mark(ctx.state))
}

/// The instance a `TargetSpec` names; `None` for a hero or nothing.
pub fn instance_of(ctx: &EffectContext<'_>, spec: &TargetSpec) -> Option<CardInstance> {
    match resolve_target(ctx, spec)? {
        DamageTarget::Unit { instance } => Some(instance),
        _ => None,
    }
}

/// A one-card verb's card (`setRadiant`, `steal`, …): by id on its stay (R174, `instance_on_its_stay`), else
/// `target`'s unit.
pub fn instance_by_id_or_spec(
    ctx: &EffectContext<'_>,
    instance_id: Option<&str>,
    target: Option<&TargetSpec>,
) -> Option<CardInstance> {
    if let Some(instance_id) = instance_id {
        return instance_on_its_stay(ctx, instance_id);
    }
    instance_of(ctx, target.unwrap_or(&TargetSpec::Chosen { index: None }))
}

// Board scope: cards nobody chose

/// `BoardScope["side"]` (and `ZoneScope.side`, `CardScope.side`), relative to `ctx.controller`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum ScopeSide {
    #[serde(rename = "any")]
    Any,
    #[serde(rename = "self")]
    SelfSide,
    #[serde(rename = "enemy")]
    Enemy,
}

/// Which field cards a board-wide verb acts on (§3.1, §3.2); `TargetSpec` names one (`resolve_target`), so
/// each such verb walks `cards_in_scope`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct BoardScope {
    /// Sides; default "any".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub side: Option<ScopeSide>,
    /// Rows, default `["units"]` (§6.3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rows: Option<Vec<Row>>,
    /// Card types to keep; absent keeps all.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub types: Option<Vec<CardType>>,
    /// Tags to keep (#61's "Human unit").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<Tag>>,
    /// Tags to reject (#2's "non-Human", #43's "non-Felinor").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_tags: Option<Vec<Tag>>,
    /// Spare the running card (#100 "all *other* permanents").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exclude_self: Option<bool>,
    /// R3538007 (S+ #164 KPIs): only cards with a lower rate than the named card's
    /// (`win_rates::lower_win_rate`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub win_rate_below: Option<String>,
}

/// R68's order: active side first. Public for sweeps hitting heroes (#13), which `cards_in_scope` cannot
/// order on a cleared board.
pub fn sides_of(ctx: &EffectContext<'_>, side: Option<ScopeSide>) -> Vec<PlayerId> {
    match side {
        Some(ScopeSide::SelfSide) => vec![ctx.controller],
        Some(ScopeSide::Enemy) => vec![opponent_of(ctx.controller)],
        _ => {
            let active = ctx.state.active;
            vec![active, opponent_of(active)]
        }
    }
}

/// MD-B1, R940: `matches_scope` under an aim: harmful walks naming a tribal tag skip immune cards.
pub fn matches_scope_aimed(
    ctx: &EffectContext<'_>,
    card: &CardInstance,
    scope: &BoardScope,
    aim: TargetAim,
) -> bool {
    matches_scope(ctx, card, scope)
        && !(aim == TargetAim::Harm
            && crate::restrictions::tribal_hate_cannot_reach(
                ctx.state,
                card,
                scope.tags.as_deref(),
                scope.not_tags.as_deref(),
            ))
        // R3554003: never a card of the other half.
        && crate::geometry::reaches(ctx.state, ctx.self_.as_ref(), card)
}

/// Whether a card passes a scope's filters, zone aside.
pub fn matches_scope(ctx: &EffectContext<'_>, card: &CardInstance, scope: &BoardScope) -> bool {
    if scope.exclude_self == Some(true)
        && let Some(this) = &ctx.self_
        && card.id == this.id
    {
        return false;
    }
    // B5 E35: Spell-immune units, "all Units" included.
    if unaffected_by(ctx, card) {
        return false;
    }
    if let Some(types) = &scope.types
        && !types.contains(&card_type_of(ctx.state, card))
    {
        return false;
    }
    // MD-B15, R923: granted tags count.
    let tags = crate::query::tags_of(ctx.state, card);
    if let Some(wanted) = &scope.tags
        && !wanted.iter().any(|tag| tags.contains(tag))
    {
        return false;
    }
    if let Some(not_tags) = &scope.not_tags
        && not_tags.iter().any(|tag| tags.contains(tag))
    {
        return false;
    }
    if let Some(bar) = &scope.win_rate_below
        && !crate::win_rates::lower_win_rate(&card.def_id, bar)
    {
        return false;
    }
    true
}

/// A scope's slots in R68 order.
fn slots_in_scope(ctx: &EffectContext<'_>, scope: &BoardScope) -> Vec<ZoneSlot> {
    let rows: Vec<Row> = scope.rows.clone().unwrap_or_else(|| vec![Row::Units]);
    sides_of(ctx, scope.side)
        .into_iter()
        .flat_map(|player| {
            rows.iter()
                .flat_map(move |row| slots_of(player, *row))
                .collect::<Vec<ZoneSlot>>()
        })
        .collect()
}

/// Every field card a scope matches, in R68 order: never one buried under a Stack pile (§3.2, R13); a card
/// lying on a unit zone is backrow (R4665000).
pub fn cards_in_scope(ctx: &EffectContext<'_>, scope: &BoardScope) -> Vec<CardInstance> {
    cards_in_scope_with(ctx, scope, TargetAim::Help)
}

/// MD-B1, R940: `cards_in_scope` under an aim.
pub fn cards_in_scope_aimed(
    ctx: &EffectContext<'_>,
    scope: &BoardScope,
    aim: TargetAim,
) -> Vec<CardInstance> {
    cards_in_scope_with(ctx, scope, aim)
}

fn cards_in_scope_with(ctx: &EffectContext<'_>, scope: &BoardScope, aim: TargetAim) -> Vec<CardInstance> {
    let mut out: Vec<CardInstance> = Vec::new();
    for slot in slots_in_scope(ctx, scope) {
        // R1081000: a Unit standing in a backrow zone counts as a unit (as an animated one, §6.1 Animated);
        // R4665000: a card lying on a unit zone counts as backrow. Each is met below.
        if let Some(card) = card_at(ctx.state, slot)
            && !(slot.row == Row::Backrow && is_standing_unit(ctx.state, card))
            && !(slot.row == Row::Units && crate::zones::lies_on_unit_zone(ctx.state, card))
            && matches_scope_aimed(ctx, card, scope, aim)
        {
            out.push(card.clone());
        }
        // R446: a carried Unit is its side's unit after the lanes; a backrow scope finds only the carrier.
        if slot.row == Row::Units && slot.lane == row_size(Row::Units) {
            for unit in carried_units_of(ctx.state, slot.player) {
                if matches_scope_aimed(ctx, unit, scope, aim) {
                    out.push(unit.clone());
                }
            }
            // R1081000: then Units standing in the backrow.
            for unit in standing_units_of(ctx.state, slot.player) {
                if matches_scope_aimed(ctx, unit, scope, aim) {
                    out.push(unit.clone());
                }
            }
        }
        // R4665000: after that side's backrow lanes (as `state_check`), once for both rows.
        if slot.row == Row::Backrow && slot.lane == row_size(Row::Backrow) {
            for card in crate::zones::lying_on_unit_zones_of(ctx.state, slot.player) {
                if matches_scope_aimed(ctx, card, scope, aim) {
                    out.push(card.clone());
                }
            }
        }
    }
    out
}

/// MD-B1, R940: `adjacent_to` under an aim.
pub fn adjacent_to_aimed(
    ctx: &EffectContext<'_>,
    spec: &TargetSpec,
    scope: &BoardScope,
    aim: TargetAim,
) -> Vec<CardInstance> {
    adjacent_to_with(ctx, spec, scope, aim, Beside::Units)
}

/// §3.1 Adjacent: lanes N-1 and N+1, same side and row. Empty or dormant adds nothing (§3.2, R13); a card
/// lying on a unit zone is no Unit (R4665000, `zones::is_adjacent_card`).
pub fn adjacent_to(ctx: &EffectContext<'_>, spec: &TargetSpec, scope: &BoardScope) -> Vec<CardInstance> {
    adjacent_to_with(ctx, spec, scope, TargetAim::Help, Beside::Units)
}

/// §3.1, R2198003: "the permanents beside": `adjacent_to` plus a card lying on a unit zone (R4665000;
/// Core #34's Radiant, a Spell's Cleave, C+ #65.4 Golden Grape).
pub fn adjacent_permanents_to(
    ctx: &EffectContext<'_>,
    spec: &TargetSpec,
    scope: &BoardScope,
) -> Vec<CardInstance> {
    adjacent_to_with(ctx, spec, scope, TargetAim::Help, Beside::Permanents)
}

/// `adjacent_permanents_to` under an aim (MD-B1, R940).
pub fn adjacent_permanents_to_aimed(
    ctx: &EffectContext<'_>,
    spec: &TargetSpec,
    scope: &BoardScope,
    aim: TargetAim,
) -> Vec<CardInstance> {
    adjacent_to_with(ctx, spec, scope, aim, Beside::Permanents)
}

/// R4665000: Units, or every permanent.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Beside {
    Units,
    Permanents,
}

fn adjacent_to_with(
    ctx: &EffectContext<'_>,
    spec: &TargetSpec,
    scope: &BoardScope,
    aim: TargetAim,
    beside: Beside,
) -> Vec<CardInstance> {
    let Some(card) = instance_of(ctx, spec) else {
        return Vec::new();
    };
    if card.zone.z() != ZoneName::Field {
        return Vec::new();
    }

    // R3546001: a GIGA's neighbours in both lanes; a GIGA neighbour once.
    let mut out: Vec<CardInstance> = Vec::new();
    let mut met: Vec<String> = vec![card.id.clone()];
    for neighbour in crate::giga::adjacent_slots(ctx.state, &card) {
        let Some(found) = crate::giga::occupant_at(ctx.state, neighbour) else {
            continue;
        };
        if met.contains(&found.id) {
            continue;
        }
        met.push(found.id.clone());
        // R1081000: a backrow-standing Unit neighbours only another; R4665000: a card lying on a unit zone is
        // a permanent, not a Unit.
        let adjacent = match beside {
            Beside::Units => crate::zones::is_adjacent_card(ctx.state, &card, found),
            Beside::Permanents => crate::zones::is_adjacent_permanent(ctx.state, &card, found),
        };
        if !adjacent {
            continue;
        }
        if !matches_scope_aimed(ctx, found, scope, aim) {
            continue;
        }
        out.push(found.clone());
    }
    out
}
