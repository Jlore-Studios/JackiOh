//! Lanes and stacks, Vainglorious wave 1's engine F (issue #7770): "Attack down this lane" (R7770000,
//! R7770001), the summon of many cards where each fits (R7770006), the linked pair (R7770007) and tripwires
//! (R7770008).
//!
//! The verbs here read §3.1's lanes: the zones of one column, a side's unit zone, then its backrow zone,
//! then its hero behind them.

use serde::{Deserialize, Serialize};

use super::summon::{SummonPlacement, face_probe, summon_fresh};
use super::targets::{PlayerSpec, TargetSpec, instance_of, player_of};
use crate::damage::DamageTarget;
use crate::resolve::lazy_part;
use crate::script::{Effect, EffectPart};
use crate::state::{CardInstance, GameState};
use crate::wire::{PlayerId, Row, ZoneName, opponent_of};
use crate::zones::ZoneSlot;

/// What "Attack down this lane" meets first (R7770000), read before it attacks.
#[derive(Clone, Debug, PartialEq)]
pub enum LaneTarget {
    /// The enemy Unit across, or a Unit standing in the enemy backrow zone of the lane: a forced attack.
    Unit(CardInstance),
    /// The enemy backrow card of the lane that is no Unit: the hit destroys it.
    Backrow(CardInstance),
    /// Nothing in the lane it may hit: the enemy hero.
    Hero(PlayerId),
}

/// R7770000: the lane `attacker` attacks down, its zone's lane (a GIGA's anchor lane), or `None` off the field.
pub fn attack_lane_of(state: &GameState, attacker: &CardInstance) -> Option<i32> {
    crate::zones::slot_of(state, attacker).map(|slot| slot.lane)
}

/// R7770000: what `attacker` would hit attacking down its lane now: the enemy Unit across that it may attack,
/// else the enemy backrow card in the lane (a Unit standing there is attacked as a Unit), else the enemy hero.
/// A card it may not attack (§4.2 step 2's restrictions, a Dormant card) or may not destroy (a warded
/// face-down card, R4586004) is passed over; Taunt binds nothing, as for every forced attack (R53).
pub fn lane_target(state: &GameState, attacker: &CardInstance) -> Option<LaneTarget> {
    let lane = attack_lane_of(state, attacker)?;
    let enemy = opponent_of(attacker.controller);
    let may_attack = |unit: &CardInstance| {
        crate::combat::is_active_on_field(state, unit)
            && crate::restrictions::attack_restriction(
                state,
                attacker,
                &DamageTarget::Unit {
                    instance: unit.clone(),
                },
            )
            .is_ok()
    };
    let units = ZoneSlot {
        player: enemy,
        row: Row::Units,
        lane,
    };
    if let Some(across) = crate::giga::occupant_at(state, units)
        && crate::zones::in_units_row_or_standing(state, across)
        && may_attack(across)
    {
        return Some(LaneTarget::Unit(across.clone()));
    }
    let backrow = ZoneSlot {
        player: enemy,
        row: Row::Backrow,
        lane,
    };
    if let Some(card) = crate::giga::occupant_at(state, backrow) {
        if crate::zones::is_standing_unit(state, card) {
            if may_attack(card) {
                return Some(LaneTarget::Unit(card.clone()));
            }
        } else if crate::zones::acts_on_field(state, card)
            && !crate::face_down::face_down_warded(state, card, attacker.controller)
        {
            return Some(LaneTarget::Backrow(card.clone()));
        }
    }
    Some(LaneTarget::Hero(enemy))
}

/// `attack_down_lane`'s argument: the Unit that attacks.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct AttackDownLaneArgs {
    pub attacker: TargetSpec,
}

/// R7770000 (VG #149 The Kraken, #189 Blackclaw): "Attack down this lane": one forced attack (R53) on
/// `lane_target`'s Unit or hero, Can't attack, Taunt and position passed by; on a backrow card that is no Unit,
/// one hit that destroys it (§4.5, Indestructible holding, R46), no combat. Nothing off the field.
pub fn attack_down_lane(args: AttackDownLaneArgs) -> Effect {
    Effect::new("attackDownLane", move |ctx| {
        let Some(attacker) = instance_of(ctx, &args.attacker) else {
            return;
        };
        if attacker.zone.z() != ZoneName::Field || !crate::combat::is_active_on_field(ctx.state, &attacker) {
            return;
        }
        match lane_target(ctx.state, &attacker) {
            None => {}
            Some(LaneTarget::Unit(unit)) => {
                crate::combat::force_attack(&mut ctx.sink, &attacker, &DamageTarget::Unit { instance: unit });
            }
            Some(LaneTarget::Backrow(card)) => super::destroy::mark_destroyed_by(ctx, &card),
            Some(LaneTarget::Hero(player)) => {
                crate::combat::force_attack(&mut ctx.sink, &attacker, &DamageTarget::Hero { player });
            }
        }
    })
}

/// `summon_fitting`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SummonFittingArgs {
    /// The cards to summon, in the order the text lists them.
    pub def_ids: Vec<String>,
    /// Whose side; default the controller's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    /// Every card Radiant ("Radiant summons").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
}

/// R7770006 (VG #187 Halcyon Fold, #219 Sovereigns Rise): summon `def_ids` "where each fits best": first each
/// lane-bound card (R7770005) in the first of its lanes open in its row, in list order, then the rest, each
/// a plain summon (§6.3, R64). A card with no zone it may take is not summoned; no Cry (R1).
pub fn summon_fitting(args: SummonFittingArgs) -> Effect {
    lazy_part("summonFitting", move |ctx, _memo| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let radiant = args.radiant == Some(true);
        let source_id = ctx.self_.as_ref().map(|me| me.id.clone());
        let bound: Vec<(String, Option<Vec<i32>>)> = args
            .def_ids
            .iter()
            .map(|def_id| {
                let probe = face_probe(def_id, player, radiant);
                (
                    def_id.clone(),
                    crate::play_choices::bound_lanes(ctx.state, &probe),
                )
            })
            .collect();
        let ordered = bound
            .iter()
            .filter(|(_, lanes)| lanes.is_some())
            .chain(bound.iter().filter(|(_, lanes)| lanes.is_none()));
        let effects: Vec<Effect> = ordered
            .cloned()
            .map(|(def_id, lanes)| {
                let at = SummonPlacement {
                    radiant: args.radiant,
                    source_id: source_id.clone(),
                    ..SummonPlacement::default()
                };
                Effect::new("summonFittingCard", move |ctx| match &lanes {
                    None => {
                        summon_fresh(ctx, &def_id, player, &at);
                    }
                    Some(lanes) => {
                        for lane in lanes {
                            let named = SummonPlacement {
                                lane: Some(*lane),
                                ..at.clone()
                            };
                            if summon_fresh(ctx, &def_id, player, &named).is_some() {
                                return;
                            }
                        }
                    }
                })
            })
            .collect();
        EffectPart { effects, memo: None }
    })
}

/// R7770007: the memory key each card of a linked pair holds, its partner's instance id.
pub const LINKED_PAIR_KEY: &str = "linkedPair";

/// One card of `link_deaths`' pair: a target, or the id the running card remembered under a key (a summon's
/// `remember_as`), read as the effect applies.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum LinkedCard {
    Target(TargetSpec),
    Remembered(String),
}

/// `link_deaths`' arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct LinkDeathsArgs {
    pub a: LinkedCard,
    pub b: LinkedCard,
}

fn linked_card(ctx: &crate::script::EffectContext<'_>, card: &LinkedCard) -> Option<CardInstance> {
    match card {
        LinkedCard::Target(spec) => instance_of(ctx, spec),
        LinkedCard::Remembered(key) => {
            let id = crate::query::recalled(ctx, key)?;
            crate::state::find_instance(ctx.state, id.as_str()?).cloned()
        }
    }
}

/// R7770007 (VG #169 Meta Plays): link two Units on the field, so that when either dies the other is
/// destroyed (§4.5, Indestructible holding, R46). A link replaces an earlier one of either card, and R78's
/// reset ends it as either leaves the field.
pub fn link_deaths(args: LinkDeathsArgs) -> Effect {
    Effect::new("linkDeaths", move |ctx| {
        let (Some(a), Some(b)) = (linked_card(ctx, &args.a), linked_card(ctx, &args.b)) else {
            return;
        };
        let on_field = |card: &CardInstance| crate::zones::in_units_row_or_standing(ctx.state, card);
        if a.id == b.id || !on_field(&a) || !on_field(&b) {
            return;
        }
        for (card, partner) in [(&a, &b), (&b, &a)] {
            if let Some(live) = crate::state::find_instance_mut(ctx.sink.state, &card.id) {
                live.memory.insert(
                    LINKED_PAIR_KEY.to_string(),
                    serde_json::Value::String(partner.id.clone()),
                );
            }
        }
    })
}

/// R7770007: the live partner `dead` was linked to, while the link is still mutual.
pub fn linked_partner<'a>(state: &'a GameState, dead: &CardInstance) -> Option<&'a CardInstance> {
    let id = dead.memory.get(LINKED_PAIR_KEY)?.as_str()?;
    let partner = crate::state::find_instance(state, id)?;
    let mutual = partner
        .memory
        .get(LINKED_PAIR_KEY)
        .and_then(serde_json::Value::as_str)
        == Some(dead.id.as_str());
    (mutual && partner.zone.z() == ZoneName::Field).then_some(partner)
}

/// R7770007: as `dead` dies (its snapshot), mark its linked partner destroyed, collected by the state check's
/// next pass.
pub(crate) fn destroy_linked_partner(state: &mut GameState, dead: &CardInstance) {
    if let Some(partner) = linked_partner(state, dead).cloned() {
        super::destroy::mark_destroyed(state, &partner);
    }
}

/// `stretch_tripwire`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct StretchTripwireArgs {
    /// The rows it is stretched across: the unit row, the backrow, or both.
    pub rows: Vec<Row>,
    /// Whose side; default the enemy's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
}

/// R7770008 (VG #127 Silvernail): stretch a tripwire across `rows` of a side for the rest of the game; a row
/// already wired stays as it is.
pub fn stretch_tripwire(args: StretchTripwireArgs) -> Effect {
    Effect::new("stretchTripwire", move |ctx| {
        let side = player_of(ctx, args.player.unwrap_or(PlayerSpec::Enemy));
        let wires = ctx.sink.state.players[side]
            .tripwires
            .get_or_insert_with(Vec::new);
        for row in &args.rows {
            if !wires.contains(row) {
                wires.push(*row);
            }
        }
        if wires.is_empty() {
            ctx.sink.state.players[side].tripwires = None;
        }
    })
}

/// R7770008: whether a tripwire is stretched across `row` of `side`.
pub fn tripwired(state: &GameState, side: PlayerId, row: Row) -> bool {
    state.players[side]
        .tripwires
        .as_ref()
        .is_some_and(|wires| wires.contains(&row))
}

/// R7770008: a card `player` has just played (§10.5 step 4) into a zone of their own side that a tripwire
/// crosses Locks that zone (`locked`), before its Cry; a cast places nothing by play.
pub(crate) fn trip_on_play(sink: &mut crate::script::EngineSink<'_>, player: PlayerId, card_id: &str) {
    let Some(card) = crate::state::find_instance(sink.state, card_id) else {
        return;
    };
    let Some(slot) = crate::zones::slot_of(sink.state, card) else {
        return;
    };
    if slot.player != player || !tripwired(sink.state, slot.player, slot.row) {
        return;
    }
    if crate::zones::is_locked(sink.state, slot) {
        return;
    }
    crate::zones::lock_zone(sink.state, slot);
    sink.events.push(crate::wire::GameEvent::Locked {
        player: slot.player,
        row: slot.row,
        lane: slot.lane,
    });
}
