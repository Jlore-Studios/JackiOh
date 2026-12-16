//! Vainglorious wave 1's lane verbs (#7770) over §3.1's lanes: "Attack down this lane" (R7770000, R7770001),
//! summoning where each fits (R7770006), linked pairs (R7770007) and tripwires (R7770008).

use serde::{Deserialize, Serialize};

use super::summon::{SummonPlacement, face_probe, summon_fresh};
use super::targets::{PlayerSpec, TargetSpec, instance_of, player_of};
use crate::damage::DamageTarget;
use crate::resolve::lazy_part;
use crate::script::{Effect, EffectPart};
use crate::state::{CardInstance, GameState};
use crate::wire::{PlayerId, Row, ZoneName, opponent_of};
use crate::zones::ZoneSlot;

/// What "Attack down this lane" meets first (R7770000).
#[derive(Clone, Debug, PartialEq)]
pub enum LaneTarget {
    /// An enemy Unit in the lane, either row.
    Unit(CardInstance),
    /// An enemy backrow non-Unit, destroyed.
    Backrow(CardInstance),
    /// The enemy hero.
    Hero(PlayerId),
}

/// R7770000: the lane `attacker` attacks down (a GIGA's anchor), or `None` off the field.
pub fn attack_lane_of(state: &GameState, attacker: &CardInstance) -> Option<i32> {
    crate::zones::slot_of(state, attacker).map(|slot| slot.lane)
}

/// R7770000: what `attacker` would hit down its lane now, passing over cards it may not attack (§4.2 step 2)
/// or destroy (R4586004); Taunt binds nothing (R53).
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

/// R7770000 (VG #149, #189): a forced attack (R53) on `lane_target`'s Unit or hero, or destroy its backrow
/// card (§4.5, R46).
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
    /// The cards to summon, in text order.
    pub def_ids: Vec<String>,
    /// Whose side; default the controller's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    /// Every card Radiant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
}

/// R7770006 (VG #187, #219): summon lane-bound cards (R7770005) first, each in its first open lane, then the
/// rest (§6.3, R64); no Cry (R1).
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

/// R7770007: the memory key holding a linked card's partner id.
pub const LINKED_PAIR_KEY: &str = "linkedPair";

/// One card of `link_deaths`' pair: a target, or an id remembered under a key.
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

/// R7770007 (VG #169): link two Units on the field so either's death destroys the other (§4.5, R46); R78's
/// reset ends it.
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

/// R7770007: `dead`'s mutually linked partner on the field.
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

/// R7770007: as `dead` dies, mark its linked partner destroyed.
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
    /// The rows it is stretched across.
    pub rows: Vec<Row>,
    /// Whose side; default the enemy's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
}

/// R7770008 (VG #127): stretch a tripwire across `rows` of a side for the rest of the game.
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

/// R7770008: a card played (§10.5 step 4) into its own side's tripwired zone Locks it, before its Cry.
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
