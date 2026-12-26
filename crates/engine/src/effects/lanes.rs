//! Vainglorious wave 1's lane verbs (#7770) over §3.1's lanes: "Attack down this lane" (R7770000, R7770001),
//! summoning where each fits (R7770006), linked pairs (R7770007) and tripwires (R7770008).

use serde::{Deserialize, Serialize};

use super::summon::{SummonPlacement, face_probe, summon_fresh};
use super::targets::{PlayerSpec, TargetSpec, instance_of, player_of};
use crate::damage::DamageTarget;
use crate::resolve::lazy_part;
use crate::script::{Effect, EffectPart, EngineSink};
use crate::state::{CardInstance, GameState};
use crate::wire::{CardType, KeywordKind, PlayerId, Row, ZoneName, ZoneRef, opponent_of};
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
    /// Kept scripts' order before R8974000 (R767000): all but lane-bound cards in turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flexible_in_turn: Option<bool>,
}

/// R8974000: a Flexible Unit (R3543000), no GIGA (R3546000), by its printed face: an aura arriving midway must
/// not reorder a list `lazy_part` rebuilds.
fn fits_either_row(state: &GameState, card: &CardInstance) -> bool {
    let prints = |test: fn(KeywordKind) -> bool| {
        crate::faces::running_face(state, card)
            .keywords
            .iter()
            .any(|keyword| test(keyword.kind()))
    };
    crate::faces::card_type_of(state, card) == CardType::Unit
        && prints(crate::layers::grants_flexible)
        && !prints(|kind| kind == KeywordKind::Giga)
}

/// R7770006, R8974000 (VG #187, #219): summon lane-bound cards (R7770005) first, each in its first open lane,
/// then the cards one row takes, then the Flexible ones (§6.3, R64); no Cry (R1).
pub fn summon_fitting(args: SummonFittingArgs) -> Effect {
    lazy_part("summonFitting", move |ctx, _memo| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let radiant = args.radiant == Some(true);
        let source_id = ctx.self_.as_ref().map(|me| me.id.clone());
        let in_turn = args.flexible_in_turn == Some(true);
        let mut ordered: Vec<(u8, String, Option<Vec<i32>>)> = args
            .def_ids
            .iter()
            .map(|def_id| {
                let probe = face_probe(def_id, player, radiant);
                let lanes = crate::play_choices::bound_lanes(ctx.state, &probe);
                let group = if lanes.is_some() {
                    0
                } else if in_turn || !fits_either_row(ctx.state, &probe) {
                    1
                } else {
                    2
                };
                (group, def_id.clone(), lanes)
            })
            .collect();
        ordered.sort_by_key(|(group, ..)| *group);
        let effects: Vec<Effect> = ordered
            .into_iter()
            .map(|(_, def_id, lanes)| {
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

/// R7770007: as `dead` dies, mark its linked partner destroyed; R1839000: a Dormant partner is not reached.
pub(crate) fn destroy_linked_partner(state: &mut GameState, dead: &CardInstance) {
    if let Some(partner) = linked_partner(state, dead)
        .filter(|partner| !crate::slumber::is_slumbering(partner))
        .cloned()
    {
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

/// R7770008: a card played (§10.5 step 4) into its own side's tripwired zone Locks it, before its Cry;
/// R9304001: each zone of that row it fills, a GIGA's two and a wide Unit's three.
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
    for lane in crate::giga::lanes_of(card) {
        let filled = ZoneSlot { lane, ..slot };
        if crate::zones::is_locked(sink.state, filled) {
            continue;
        }
        crate::zones::lock_zone(sink.state, filled);
        sink.events.push(crate::wire::GameEvent::Locked {
            player: filled.player,
            row: filled.row,
            lane: filled.lane,
        });
    }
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
            // R171, R73 (as a steal or a swap): each card of the moved pile enters its new side this turn.
            for moved in crate::zones::zone_contents(ctx.state, to) {
                crate::combat::enter_new_side(ctx, &moved, from.player);
            }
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
    crate::zones::BOTH_ROWS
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
    /// R8846000: it covers the square around its anchor and reaches Units alone; absent, R7770011's lanes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub square: Option<bool>,
}

/// `raise_bulwark`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct RaiseBulwarkArgs {
    /// How many turn ends it stands for, either player's, the first the end of this turn.
    pub turns: i32,
    /// R8846000: the Units in the eight zones around it, either side's, rather than the cards beside it.
    pub square: bool,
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
                square: args.square.then_some(true),
            });
    })
}

/// R7770011: a bulwark as both seats see it: its anchor, the turn ends left and the zones it covers.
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
    pub zones: Vec<ZoneRef>,
}

/// R7770011: `player`'s standing bulwarks for the view, absent with none.
pub fn bulwark_views(state: &GameState, player: PlayerId) -> Option<Vec<BulwarkView>> {
    let views: Vec<BulwarkView> = state.players[player]
        .bulwarks
        .iter()
        .flatten()
        .map(|bulwark| {
            let zones = bulwark_zones(state, bulwark)
                .into_iter()
                .map(|slot| ZoneRef {
                    player: slot.player,
                    row: slot.row,
                    lane: slot.lane,
                })
                .collect();
            BulwarkView {
                anchor_id: bulwark.anchor_id.clone(),
                turns_left: bulwark.turns_left,
                zones,
            }
        })
        .filter(|view| !view.zones.is_empty())
        .collect();
    (!views.is_empty()).then_some(views)
}

/// R7770011: the memory key marking a card a bulwark made Vanilla, so its end gives back only what it took.
pub const BULWARK_KEY: &str = "bulwarked";

/// R7770011: the zones a bulwark covers: its anchor's side, the lanes beside the anchor's, both rows; or
/// the square around the anchor (`square_around`).
pub fn bulwark_zones(state: &GameState, bulwark: &Bulwark) -> Vec<ZoneSlot> {
    let Some(anchor) = crate::state::find_instance(state, &bulwark.anchor_id) else {
        return Vec::new();
    };
    if !crate::zones::acts_on_field(state, anchor) {
        return Vec::new();
    }
    let Some(at) = crate::zones::slot_of(state, anchor) else {
        return Vec::new();
    };
    if bulwark.square == Some(true) {
        return square_around(state, anchor, at);
    }
    [at.lane - 1, at.lane + 1]
        .into_iter()
        .filter(|lane| (1..=crate::config::UNIT_ZONES).contains(lane))
        .flat_map(|lane| {
            crate::zones::BOTH_ROWS.map(|row| ZoneSlot {
                player: at.player,
                row,
                lane,
            })
        })
        .collect()
}

/// R8846000: the zones touching `anchor`'s own, corners included, on the board's four rows laid out as the
/// table shows them, so a Unit in its unit row reaches the enemy's unit row. A GIGA's or a wide Unit's own
/// zones count as one body, and a slash (R3554003) stops the square at the anchor's half.
fn square_around(state: &GameState, anchor: &CardInstance, at: ZoneSlot) -> Vec<ZoneSlot> {
    let own = if crate::giga::is_giga(anchor) {
        crate::giga::spanned_slots(at)
    } else if crate::giga::is_wide(anchor) {
        crate::giga::wide_slots(at)
    } else {
        None
    }
    .unwrap_or_else(|| vec![at]);
    let foe = opponent_of(at.player);
    let table = [
        (at.player, Row::Backrow),
        (at.player, Row::Units),
        (foe, Row::Units),
        (foe, Row::Backrow),
    ];
    let depth = |slot: &ZoneSlot| {
        table
            .iter()
            .position(|(player, row)| *player == slot.player && *row == slot.row)
    };
    let half = crate::geometry::half_of_card(state, anchor);
    let mut zones: Vec<ZoneSlot> = Vec::new();
    for (row_at, (player, row)) in table.into_iter().enumerate() {
        for slot in crate::zones::slots_of(player, row) {
            let touches = own.iter().any(|mine| {
                (mine.lane - slot.lane).abs() <= 1 && depth(mine).is_some_and(|at| at.abs_diff(row_at) <= 1)
            });
            if touches && !own.contains(&slot) && crate::geometry::lane_in_half(state, slot.lane, half) {
                zones.push(slot);
            }
        }
    }
    zones
}

/// R7770011: the card `bulwark` meets in a zone it covers: its top card, or for a square (R8846000) the Unit
/// there, a GIGA or wide Unit reaching into it included.
fn bulwarked_card<'a>(state: &'a GameState, bulwark: &Bulwark, slot: ZoneSlot) -> Option<&'a CardInstance> {
    let top = crate::zones::card_at(state, slot);
    if bulwark.square != Some(true) {
        return top;
    }
    top.or_else(|| crate::giga::covering(state, slot))
        .filter(|card| crate::zones::in_units_row_or_standing(state, card))
}

/// R7770011: the ids of the cards standing bulwarks make Vanilla now: each covered zone's `bulwarked_card`,
/// never an anchor, an Immutable card (R23) or one Vanilla already by other means.
fn bulwarked_ids(state: &GameState) -> Vec<String> {
    let bulwarks: Vec<&Bulwark> = crate::wire::PLAYER_IDS
        .into_iter()
        .flat_map(|player| state.players[player].bulwarks.iter().flatten())
        .collect();
    let mut ids: Vec<String> = Vec::new();
    for bulwark in &bulwarks {
        for slot in bulwark_zones(state, bulwark) {
            if let Some(card) = bulwarked_card(state, bulwark, slot)
                && !bulwarks.iter().any(|other| other.anchor_id == card.id)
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
pub(crate) fn sync_bulwarks(sink: &mut EngineSink<'_>) -> bool {
    let state = &mut *sink.state;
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
            .filter(|bulwark| !bulwark_zones(state, bulwark).is_empty())
            .collect();
        let side = &mut state.players[player];
        if side.bulwarks.as_ref().map_or(0, Vec::len) != standing.len() {
            side.bulwarks = (!standing.is_empty()).then_some(standing);
        }
    }
    #[cfg(feature = "testkit")]
    for id in covered.iter().filter(|id| !marked.contains(id)) {
        crate::testkit::seams::record_vanilla(sink, id);
    }
    changed
}
