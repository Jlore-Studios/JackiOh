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

// R7770009 to R7770011 (VG #106 Lyra): a move to any open unit zone, a lane sigil and a bulwark.

/// R7770009: the unit zones of either side a move of `card` may take: open to a move (R688: Locked ones
/// included), outside the Black Hole's void and any GIGA's span, never its own; none for a GIGA, wide,
/// carried or Dormant card, or one beneath a pile.
pub fn move_zones_for(state: &GameState, card: &CardInstance) -> Vec<crate::wire::ZoneRef> {
    let Some(from) = crate::zones::slot_of(state, card) else {
        return Vec::new();
    };
    let on_top = crate::zones::card_at(state, from).is_some_and(|top| top.id == card.id);
    if !on_top
        || crate::giga::is_giga(card)
        || crate::giga::is_wide(card)
        || crate::zones::is_carried(state, card)
        || crate::slumber::is_slumbering(card)
    {
        return Vec::new();
    }
    let own = card.controller;
    [own, opponent_of(own)]
        .into_iter()
        .flat_map(|player| crate::zones::slots_of(player, Row::Units))
        .filter(|slot| {
            *slot != from
                && crate::zones::takes_move(state, *slot)
                && !crate::geometry::is_void(state, *slot)
                && crate::giga::covering(state, *slot).is_none()
        })
        .map(|slot| crate::wire::ZoneRef {
            player: slot.player,
            row: slot.row,
            lane: slot.lane,
        })
        .collect()
}

/// `ask_move_zone`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct AskMoveZoneArgs {
    pub target: TargetSpec,
    /// The resume step the answer runs, where `move_to_any_zone` with no `zone` reads it.
    pub step: String,
}

/// R7770009: ask the controller for one of `move_zones_for`'s zones, a `cell` prompt; nothing with none.
pub fn ask_move_zone(args: AskMoveZoneArgs) -> Effect {
    Effect::new("askMoveZone", move |ctx| {
        let Some(card) = instance_of(ctx, &args.target) else {
            return;
        };
        let chooser = ctx.controller;
        let options: Vec<crate::state::PromptOption> = move_zones_for(ctx.state, &card)
            .into_iter()
            .map(|zone| {
                let selection = crate::wire::Selection::Zone {
                    player: zone.player,
                    row: zone.row,
                    lane: zone.lane,
                };
                crate::state::PromptOption {
                    key: crate::prompts::option_key(&selection),
                    label: crate::prompts::cell_option_label(zone.player, zone.row, zone.lane, chooser),
                    selection,
                    cost: None,
                    radiant: None,
                }
            })
            .collect();
        if options.is_empty() {
            return;
        }
        let resume = crate::prompts::resume_self(ctx, &args.step, indexmap::IndexMap::new());
        crate::prompts::open_prompt(
            ctx,
            crate::prompts::OpenPromptArgs {
                player: chooser,
                kind: crate::wire::PromptKind::Cell,
                aim: None,
                prompt: MOVE_ZONE_PROMPT.to_string(),
                options,
                min: None,
                max: None,
                budget: None,
                owner: None,
                resume,
            },
        );
    })
}

/// R7770009: the move's question.
pub const MOVE_ZONE_PROMPT: &str = "Move it to a zone";

/// `move_to_any_zone`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct MoveToAnyZoneArgs {
    pub target: TargetSpec,
    /// The zone; absent, the first zone the answered prompt chose (`ask_move_zone`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zone: Option<crate::wire::ZoneRef>,
}

/// R7770009 (VG #106 Lyra's Arcane Passage): the target's pile steps whole into the zone if it is one of
/// `move_zones_for`'s, no arrival (R638); onto the other side its controller becomes that side's player, as a
/// rotation's step across does (R14), reported `controlChanged`.
pub fn move_to_any_zone(args: MoveToAnyZoneArgs) -> Effect {
    Effect::new("moveToAnyZone", move |ctx| {
        let Some(card) = instance_of(ctx, &args.target) else {
            return;
        };
        let chosen = args.zone.or_else(|| {
            ctx.targets.iter().find_map(|selection| match selection {
                crate::wire::Selection::Zone { player, row, lane } => Some(crate::wire::ZoneRef {
                    player: *player,
                    row: *row,
                    lane: *lane,
                }),
                _ => None,
            })
        });
        let Some(zone) = chosen else {
            return;
        };
        if !move_zones_for(ctx.state, &card).contains(&zone) {
            return;
        }
        let Some(from) = crate::zones::slot_of(ctx.state, &card) else {
            return;
        };
        let to = ZoneSlot {
            player: zone.player,
            row: zone.row,
            lane: zone.lane,
        };
        if !crate::geometry::move_pile(ctx.state, from, &to) {
            return;
        }
        if to.player == from.player {
            ctx.events.push(crate::wire::GameEvent::UnitMoved {
                instance_id: card.id.clone(),
                player: from.player,
                row: from.row,
                from_lane: from.lane,
                to_lane: to.lane,
            });
        } else {
            ctx.events.push(crate::wire::GameEvent::ControlChanged {
                instance_id: card.id.clone(),
                controller: to.player,
                row: to.row,
                lane: to.lane,
                former_id: None,
                how: None,
            });
        }
    })
}

/// R7770010: a lane sigil its thrower keeps (`PlayerState.lane_sigils`): at each turn's end, `damage` to each
/// enemy Unit in `lane` and `heal` to each of its thrower's, `turns_left` more times.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct LaneSigil {
    pub lane: i32,
    pub damage: i32,
    pub heal: i32,
    pub turns_left: i32,
}

/// `throw_lane_sigil`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ThrowLaneSigilArgs {
    /// The lane; absent, the lane of the first zone the answered prompt chose.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lane: Option<i32>,
    pub damage: i32,
    pub heal: i32,
    /// How many turn ends it pulses at, either player's, the first the end of this turn.
    pub turns: i32,
}

/// R7770010 (VG #106 Lyra's Imperial Sigil): throw a sigil at a lane on its controller's behalf.
pub fn throw_lane_sigil(args: ThrowLaneSigilArgs) -> Effect {
    Effect::new("throwLaneSigil", move |ctx| {
        let lane = args.lane.or_else(|| {
            ctx.targets.iter().find_map(|selection| match selection {
                crate::wire::Selection::Zone { lane, .. } => Some(*lane),
                _ => None,
            })
        });
        let Some(lane) = lane.filter(|lane| (1..=crate::config::UNIT_ZONES).contains(lane)) else {
            return;
        };
        if args.turns <= 0 {
            return;
        }
        let player = ctx.controller;
        ctx.sink.state.players[player]
            .lane_sigils
            .get_or_insert_with(Vec::new)
            .push(LaneSigil {
                lane,
                damage: args.damage.max(0),
                heal: args.heal.max(0),
                turns_left: args.turns,
            });
    })
}

/// R7770010: the Units of `player`'s side in `lane`, its unit zone's top and a Unit standing in its backrow zone.
fn units_in_lane(state: &GameState, player: PlayerId, lane: i32) -> Vec<CardInstance> {
    [Row::Units, Row::Backrow]
        .into_iter()
        .filter_map(|row| crate::giga::occupant_at(state, ZoneSlot { player, row, lane }))
        .filter(|card| {
            crate::zones::in_units_row_or_standing(state, card) && crate::zones::acts_on_field(state, card)
        })
        .cloned()
        .collect()
}

/// R7770010, R7770011: at a turn's end, before its End of turn hooks: each sigil pulses, the active player's
/// first, each its damage then its heal, and every sigil and bulwark counts one turn down, the spent ones
/// gone. Its deaths wait for the settle that follows.
pub(crate) fn pulse_at_turn_end(sink: &mut crate::script::EngineSink<'_>) {
    let active = sink.state.active;
    for player in [active, opponent_of(active)] {
        let sigils = sink.state.players[player].lane_sigils.clone().unwrap_or_default();
        for sigil in &sigils {
            let enemies = units_in_lane(sink.state, opponent_of(player), sigil.lane);
            let allies = units_in_lane(sink.state, player, sigil.lane);
            let target = |card: &CardInstance| TargetSpec::Instance {
                instance_id: card.id.clone(),
            };
            let mut effects: Vec<Effect> = Vec::new();
            if sigil.damage > 0 {
                effects.extend(enemies.iter().map(|card| {
                    super::damage(super::DamageEffectArgs {
                        to: target(card),
                        amount: sigil.damage,
                        flags: super::DamageFlagArgs::default(),
                    })
                }));
            }
            if sigil.heal > 0 {
                effects.extend(allies.iter().map(|card| {
                    super::heal(super::HealArgs::Amount {
                        target: target(card),
                        amount: sigil.heal,
                    })
                }));
            }
            if effects.is_empty() {
                continue;
            }
            let mut ctx = crate::resolve::make_context(
                sink,
                None,
                crate::resolve::HookOptions {
                    controller: Some(player),
                    ..Default::default()
                },
            );
            crate::resolve::apply_effects(&effects, &mut ctx);
        }
        let side = &mut sink.state.players[player];
        if let Some(sigils) = side.lane_sigils.as_mut() {
            for sigil in sigils.iter_mut() {
                sigil.turns_left -= 1;
            }
            sigils.retain(|sigil| sigil.turns_left > 0);
            if sigils.is_empty() {
                side.lane_sigils = None;
            }
        }
        if let Some(bulwarks) = side.bulwarks.as_mut() {
            for bulwark in bulwarks.iter_mut() {
                bulwark.turns_left -= 1;
            }
            bulwarks.retain(|bulwark| bulwark.turns_left > 0);
            if bulwarks.is_empty() {
                side.bulwarks = None;
            }
        }
    }
}

/// R7770011: a bulwark its card raised (`PlayerState.bulwarks`), standing while `anchor_id` acts on the field
/// and `turns_left` turn ends remain.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct Bulwark {
    pub anchor_id: String,
    pub turns_left: i32,
}

/// `raise_bulwark`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct RaiseBulwarkArgs {
    /// How many turn ends it stands for, either player's, the first the end of this turn.
    pub turns: i32,
}

/// R7770011 (VG #106 Lyra's Bright Bulwark): the running card raises a bulwark around itself.
pub fn raise_bulwark(args: RaiseBulwarkArgs) -> Effect {
    Effect::new("raiseBulwark", move |ctx| {
        let Some(anchor) = ctx.live_self().cloned() else {
            return;
        };
        if anchor.zone.z() != ZoneName::Field || args.turns <= 0 {
            return;
        }
        ctx.sink.state.players[anchor.controller]
            .bulwarks
            .get_or_insert_with(Vec::new)
            .push(Bulwark {
                anchor_id: anchor.id.clone(),
                turns_left: args.turns,
            });
    })
}

/// R7770011: a bulwark as both seats see it: its anchor, the turn ends left and the lanes it covers.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BulwarkView {
    pub anchor_id: String,
    pub turns_left: i32,
    pub lanes: Vec<i32>,
}

/// R7770011: `player`'s standing bulwarks for the view, absent with none.
pub fn bulwark_views(state: &GameState, player: PlayerId) -> Option<Vec<BulwarkView>> {
    let views: Vec<BulwarkView> = state.players[player]
        .bulwarks
        .iter()
        .flatten()
        .map(|bulwark| {
            let mut lanes: Vec<i32> = bulwark_zones(state, &bulwark.anchor_id)
                .into_iter()
                .map(|slot| slot.lane)
                .collect();
            lanes.dedup();
            BulwarkView {
                anchor_id: bulwark.anchor_id.clone(),
                turns_left: bulwark.turns_left,
                lanes,
            }
        })
        .filter(|view| !view.lanes.is_empty())
        .collect();
    (!views.is_empty()).then_some(views)
}

/// R7770011: the memory key marking a card a bulwark made Vanilla, so its end gives back only what it took.
pub const BULWARK_KEY: &str = "bulwarked";

/// R7770011: the zones a bulwark covers: its anchor's side, the lanes beside the anchor's, both rows.
pub fn bulwark_zones(state: &GameState, anchor_id: &str) -> Vec<ZoneSlot> {
    let Some(anchor) = crate::state::find_instance(state, anchor_id) else {
        return Vec::new();
    };
    if !crate::zones::acts_on_field(state, anchor) {
        return Vec::new();
    }
    let Some(at) = crate::zones::slot_of(state, anchor) else {
        return Vec::new();
    };
    [at.lane - 1, at.lane + 1]
        .into_iter()
        .filter(|lane| (1..=crate::config::UNIT_ZONES).contains(lane))
        .flat_map(|lane| {
            [Row::Units, Row::Backrow].map(|row| ZoneSlot {
                player: at.player,
                row,
                lane,
            })
        })
        .collect()
}

/// R7770011: the ids of the cards standing bulwarks make Vanilla now: each covered zone's top card, never an
/// anchor, an Immutable card (R23) or one Vanilla already by other means.
fn bulwarked_ids(state: &GameState) -> Vec<String> {
    let anchors: Vec<String> = crate::wire::PLAYER_IDS
        .into_iter()
        .flat_map(|player| state.players[player].bulwarks.clone().unwrap_or_default())
        .map(|bulwark| bulwark.anchor_id)
        .collect();
    let mut ids: Vec<String> = Vec::new();
    for anchor in &anchors {
        for slot in bulwark_zones(state, anchor) {
            if let Some(card) = crate::zones::card_at(state, slot)
                && !anchors.contains(&card.id)
                && !ids.contains(&card.id)
                && (card.memory.contains_key(BULWARK_KEY)
                    || (!card.vanilla
                        && !crate::layers::is_immutable(state, card)
                        && !crate::slumber::is_slumbering(card)))
            {
                ids.push(card.id.clone());
            }
        }
    }
    ids
}

/// R7770011: the field cards a bulwark marked, beneath a pile too.
fn marked_on_field(state: &GameState) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for player in crate::wire::PLAYER_IDS {
        let side = &state.players[player];
        let piles = side.units.iter().flatten().flatten();
        let backrow = side.backrow.iter().flatten();
        let beneath = side.backrow_piles.iter().flatten().flatten();
        for card in piles.chain(backrow).chain(beneath) {
            if card.memory.contains_key(BULWARK_KEY) {
                out.push(card.id.clone());
            }
        }
    }
    out
}

/// R7770011: at the settled state check, make Vanilla each card a standing bulwark covers and give its text
/// back to each it no longer does (its anchor gone, its turns spent, the card moved out); true when a card
/// changed, so the check runs again.
pub(crate) fn sync_bulwarks(state: &mut GameState) -> bool {
    let covered = bulwarked_ids(state);
    let marked = marked_on_field(state);
    let mut changed = false;
    for id in &marked {
        if !covered.contains(id)
            && let Some(card) = crate::state::find_instance_mut(state, id)
            && !crate::slumber::is_slumbering(card)
        {
            card.memory.shift_remove(BULWARK_KEY);
            card.vanilla = false;
            changed = true;
        }
    }
    for id in &covered {
        if !marked.contains(id)
            && let Some(card) = crate::state::find_instance_mut(state, id)
        {
            card.memory
                .insert(BULWARK_KEY.to_string(), serde_json::Value::Bool(true));
            card.vanilla = true;
            changed = true;
        }
    }
    // Spent or anchorless bulwarks go.
    for player in crate::wire::PLAYER_IDS {
        let standing: Vec<Bulwark> = state.players[player]
            .bulwarks
            .clone()
            .unwrap_or_default()
            .into_iter()
            .filter(|bulwark| !bulwark_zones(state, &bulwark.anchor_id).is_empty())
            .collect();
        let side = &mut state.players[player];
        if side.bulwarks.as_ref().map_or(0, Vec::len) != standing.len() {
            side.bulwarks = (!standing.is_empty()).then_some(standing);
        }
    }
    changed
}
