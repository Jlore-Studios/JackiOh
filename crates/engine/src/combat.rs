//! Positions, exertion, attack validation and combat (SPEC §4.1, §4.2, §4.3; BUILD M2-T1, M2-T2, M2-T4),
//! ordering §4.4's damage pipeline and §4.5's state check.
//!
//! Pure (rule 4). §4.2 step 4's trap window can prompt (§9.3), so `declare_attack` resumes: the declaration
//! sits in `state.declared_attack` and a paused window owes step 5 to `state.work` under `ATTACK_WINDOW_WORK`
//! (R113, R117), by ids only, as the window can replace every instance (R44). `work.rs` and `traps.rs` call
//! in directly (SURFACE §6.6).

use std::cell::OnceCell;

use indexmap::IndexMap;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::config::{LANE_RESTRICTED_ATTACKS, WINDFURY_ATTACKS};
use crate::damage::{DamageArgs, DamageFlags, DamageTarget, StrikeAim, deal_damage};
use crate::effects::dead_copy::DeadCopy;
use crate::hand_attack::stands_to_attack;
use crate::layers::AuraTable;
use crate::script::{AttackMod, AttackModArgs, EngineSink, Hook, TargetedWhat};
use crate::state::{
    CardInstance, DeclaredAttack, EngineError, Exertion, GameState, Position, Resume, WorkItem,
    find_instance, find_instance_mut,
};
use crate::wire::{
    GameEvent, HookKind, Keyword, KeywordKind, PLAYER_IDS, PlayerId, has_keyword, opponent_of,
};
use crate::work::{PausedStep, WorkPlan, engine_resume, owe, paused as is_paused, paused_of};
use crate::zones::live_or;

/// What an attack can be declared on (§4.2 step 2).
pub type AttackTarget = DamageTarget;

/// The two halves of a unit's turn (§4.1); Deft has both (R49).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub enum ExertionKind {
    Attack,
    Switch,
}

/// The §4.2 refusal reason, or nothing (SURFACE §4.4.9).
pub type CombatResult = Result<(), EngineError>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct SwitchPositionOptions {
    /// False for an effect's switch (R20).
    pub spend_exertion: Option<bool>,
    /// Where to put the unit; by default it flips.
    pub to: Option<Position>,
}

/// B5 E35: what a forced attack on "a random enemy" draws from.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum AttackAmong {
    Enemies,
    EnemyUnits,
}

// Live reads and private copies of `scripts.rs`'s readers (fullsend rule 5).

/// The card as it stands now, or `None` once it ceased to exist.
fn live_card(state: &GameState, card: &CardInstance) -> Option<CardInstance> {
    find_instance(state, &card.id).cloned()
}

fn live_target_or_given(state: &GameState, target: &AttackTarget) -> AttackTarget {
    match target {
        DamageTarget::Unit { instance } => DamageTarget::Unit {
            instance: live_or(state, instance),
        },
        DamageTarget::Hero { player } => DamageTarget::Hero { player: *player },
    }
}

fn active_now(state: &GameState, id: &str) -> bool {
    find_instance(state, id).is_some_and(|card| is_active_on_field(state, card))
}

fn to_json<T: Serialize>(value: &T) -> Value {
    serde_json::to_value(value).unwrap_or(Value::Null)
}

fn combat_flags() -> Option<DamageFlags> {
    Some(DamageFlags {
        combat: Some(true),
        ..DamageFlags::default()
    })
}

/// The hit's and Cleave's flags: combat, `attacking` (Trample, R1750000) and `poisonous` (MD-D4, R1120).
fn attack_flags(poisonous: bool) -> Option<DamageFlags> {
    Some(DamageFlags {
        combat: Some(true),
        poisonous: if poisonous { Some(true) } else { None },
        attacking: Some(true),
        ..DamageFlags::default()
    })
}

/// R2783001: `flags` with `via`, the hit's route.
fn with_via(flags: Option<DamageFlags>, via: Option<KeywordKind>) -> Option<DamageFlags> {
    match via {
        None => flags,
        Some(_) => Some(DamageFlags {
            via,
            ..flags.unwrap_or_default()
        }),
    }
}

/// R2783001: `id` fell unanswered to First Strike (§4.3 step 1), noted on its `destroyed` unless exiled
/// (R1124).
fn note_first_strike_kill(sink: &mut EngineSink<'_>, id: &str) {
    let dies = find_instance(sink.state, id).is_some_and(|card| card.marked_exiled != Some(true));
    if dies {
        crate::damage::note_death_via(sink, id, KeywordKind::FirstStrike);
    }
}

/// What an attack hook owes while it waits (R113), as JSON under `KEY` in a `WORK` item of step `"hook"`.
trait OwedHook: Serialize + DeserializeOwned {
    const WORK: &'static str;
    const KEY: &'static str;
    /// R5189000: the kind the hook's `hookResolving` marker reports, its `Script` hook's name.
    const MARK: HookKind;
}

/// The `WORK` item holding `owed`, which a pause owes and a hook's question parks under.
fn hook_resume<T: OwedHook>(owed: &T) -> Resume {
    let mut data = IndexMap::new();
    data.insert(T::KEY.to_string(), to_json(owed));
    engine_resume(T::WORK, "hook", data)
}

/// Owes `owed` to `state.work` (R113).
fn owe_engine_hook<T: OwedHook>(sink: &mut EngineSink<'_>, owed: &T) {
    owe(sink, hook_resume(owed));
}

/// The `T` an owed item holds, if any.
fn owed_of<T: OwedHook>(data: &IndexMap<String, Value>) -> Option<T> {
    serde_json::from_value(data.get(T::KEY)?.clone()).ok()
}

/// R113: `card`'s attack hook as `controller`, `facts` as `ctx.data`; a question parks the rest beside
/// `owed`, a split hook (`paused`) getting back only `exits_from` and `summoned`. Reported to the fuzz's I18
/// (R5453000), which reads that and not R5189000's marker (R2783000 keeps markers for presentation).
fn run_engine_hook<T: OwedHook>(
    sink: &mut EngineSink<'_>,
    hook: Hook,
    card: &CardInstance,
    controller: PlayerId,
    owed: &T,
    facts: IndexMap<String, Value>,
    paused: Option<PausedStep>,
) -> crate::prompts::ListStatus {
    #[cfg(feature = "testkit")]
    crate::testkit::seams::record_hook_run(
        sink,
        &card.id,
        crate::testkit::seams::HookRunKind::AttackHook(T::WORK),
    );
    // R5189000: a first run is marked before its effects, outside its R136 window (opened in
    // `run_engine_hook_unreported`); a split hook (`paused`) is a continued run. Frenzy's step (R3543003)
    // runs no hook of the card's and never comes here.
    if paused.is_none() {
        crate::hook_marks::mark_hook(sink, card, controller, T::MARK);
    }
    run_engine_hook_unreported(sink, hook, card, controller, owed, facts, paused)
}

/// `run_engine_hook` unreported and unmarked, for Frenzy's own step (R3543003).
fn run_engine_hook_unreported<T: OwedHook>(
    sink: &mut EngineSink<'_>,
    hook: Hook,
    card: &CardInstance,
    controller: PlayerId,
    owed: &T,
    facts: IndexMap<String, Value>,
    paused: Option<PausedStep>,
) -> crate::prompts::ListStatus {
    let plan = WorkPlan::new(hook_resume(owed), card.controller);
    let mut ctx = crate::resolve::make_context(
        sink,
        Some(card),
        crate::resolve::HookOptions {
            controller: Some(controller),
            data: Some(facts),
            ..crate::resolve::HookOptions::default()
        },
    );
    if let Some(paused) = &paused {
        if let Some(exits_from) = paused.exits_from {
            ctx.exits_from = Some(exits_from);
        }
        if let Some(summoned) = &paused.summoned {
            ctx.summoned = Some(summoned.clone());
        }
    }
    let effects = hook(&mut ctx);
    crate::prompts::run_resumable_list(&mut ctx, &plan, effects, paused)
}

/// R49: Deft gives an attack and a switch, a granted one too (§10.4).
fn has_two_exertions(auras: &AuraTable<'_>, unit: &CardInstance) -> bool {
    auras.unit_has(unit, KeywordKind::Deft)
}

/// R636: attacks a turn, two with Windfury, a mid-turn grant included (§10.4).
pub fn attacks_per_turn(state: &GameState, unit: &CardInstance) -> i32 {
    attacks_per_turn_in(&AuraTable::lazy(state), unit)
}

/// `attacks_per_turn` through a sweep's `AuraTable`.
pub fn attacks_per_turn_in(auras: &AuraTable<'_>, unit: &CardInstance) -> i32 {
    let windfury = if auras.unit_has(unit, KeywordKind::Windfury) {
        WINDFURY_ATTACKS
    } else {
        1
    };
    // R3550001: "Can attack N times per turn" gives N attacks, the larger of N and Windfury's two.
    let printed = crate::scripts::flags_of(auras.state(), unit)
        .attacks_per_turn
        .map_or(1, |n| {
            crate::params::declared_or(auras.state(), unit, "attacks", n)
        });
    // R5865209: and a ramp's.
    let ramped = unit.attack_ramp.map_or(1, |ramp| ramp.attacks);
    windfury.max(printed).max(ramped)
}

/// R3550001 (Stinkyscape+ #37): two Units across each other's lane, on opposite sides.
pub fn stands_across(state: &GameState, a: &CardInstance, b: &CardInstance) -> bool {
    let Some(a_slot) = crate::zones::slot_of(state, a) else {
        return false;
    };
    let Some(b_slot) = crate::zones::slot_of(state, b) else {
        return false;
    };
    // R1081000: a backrow zone's Unit is in its lane; R3546001: a GIGA is in both its lanes.
    crate::zones::in_units_row_or_standing(state, a)
        && crate::zones::in_units_row_or_standing(state, b)
        && a_slot.player != b_slot.player
        && crate::giga::lanes_meet(a, b)
}

/// §4.1: one exertion a turn, attack or switch (R6); Deft has both (R49); Windfury, `attacks_per_turn`
/// (R636).
pub fn has_exertion(state: &GameState, unit: &CardInstance, kind: ExertionKind) -> bool {
    has_exertion_in(&AuraTable::lazy(state), unit, kind)
}

/// `has_exertion` through an `AuraTable`. Frozen (R1174000) or Dormant (R1839000), a card has neither half.
pub fn has_exertion_in(auras: &AuraTable<'_>, unit: &CardInstance, kind: ExertionKind) -> bool {
    unit.frozen.is_none() && unit.slumber.is_none() && exertion_unspent_in(auras, unit, kind)
}

/// R1174000: whether the half is unspent, Frozen or not, for a freeze landing to take.
pub fn exertion_unspent(state: &GameState, unit: &CardInstance, kind: ExertionKind) -> bool {
    exertion_unspent_in(&AuraTable::lazy(state), unit, kind)
}

/// R636: the attacks `spent` counts this turn; only a repeat writes `attacks`.
pub(crate) fn attacks_made(spent: &crate::state::Exertion) -> i32 {
    spent.attacks.unwrap_or(if spent.attacked { 1 } else { 0 })
}

/// R9659001: the attacks left and the attacks a turn of a Unit with more than one, for the view. Off its
/// controller's turn it reads what the next one gives (§4.1); a Dormant Unit has none to show.
pub fn several_attacks_in(auras: &AuraTable<'_>, unit: &CardInstance) -> Option<crate::wire::AttacksView> {
    let of = attacks_per_turn_in(auras, unit);
    if of <= 1 || unit.slumber.is_some() {
        return None;
    }
    let left = if auras.state().active != unit.controller {
        of
    } else if exertion_unspent_in(auras, unit, ExertionKind::Attack) {
        attacks_left_in(auras, unit)
    } else {
        0
    };
    Some(crate::wire::AttacksView { left, of })
}

/// R636: the attacks a Unit has left this turn, `attacks_per_turn_in` less those made, never below 0 (a
/// Windfury lost after its second attack leaves none, not minus one).
pub(crate) fn attacks_left_in(auras: &AuraTable<'_>, unit: &CardInstance) -> i32 {
    if unit.memory.get(ATTACKS_ENDED_TURN_KEY) == Some(&Value::from(auras.state().turn)) {
        return 0;
    }
    (attacks_per_turn_in(auras, unit) - attacks_made(&unit.exertion)).max(0)
}

pub const ATTACKS_ENDED_TURN_KEY: &str = "attacksEndedTurn";

pub fn exertion_unspent_in(auras: &AuraTable<'_>, unit: &CardInstance, kind: ExertionKind) -> bool {
    let spent = &unit.exertion;
    if kind == ExertionKind::Attack {
        if attacks_left_in(auras, unit) <= 0 {
            return false;
        }
        return has_two_exertions(auras, unit) || !spent.switched;
    }
    if has_two_exertions(auras, unit) {
        return !spent.switched;
    }
    !spent.attacked && !spent.switched
}

/// §4.1: entered the field this turn, a Reborn body (R83), new controller (R171) or uncovered card (R1829000)
/// too.
pub fn is_sick(state: &GameState, unit: &CardInstance) -> bool {
    // R9249020: entering a skirmish sickens nobody.
    (unit.summoned_turn == Some(state.turn) && state.skirmish.is_none()) || stays_sick(state, unit)
}

/// R5237004 (FvH #37): its own text keeps it sick while `Script.stays_sick` holds, on the field. Public so the
/// AI reads it for a side's next turn (R5745000).
pub fn stays_sick(state: &GameState, unit: &CardInstance) -> bool {
    if !matches!(unit.zone, crate::wire::Zone::Field { .. }) {
        return false;
    }
    crate::scripts::script_of(state, unit)
        .stays_sick
        .as_ref()
        .is_some_and(|holds| {
            holds(crate::script::HookArgs {
                state,
                self_: unit,
                radiant: unit.radiant,
            })
        })
}

/// §4.1, §6.1: sick with neither Rush nor Charge in `keywords` (§4.2 step 1, `UnitView.sick`, R849000).
pub fn is_asleep(state: &GameState, unit: &CardInstance, keywords: &[Keyword]) -> bool {
    is_sick(state, unit)
        && !has_keyword(keywords, KeywordKind::Rush)
        && !has_keyword(keywords, KeywordKind::Charge)
}

/// R171: a card changing controller entered its new side this turn (§4.1), exertion fresh; every control
/// change on the field calls this, per card. A player modifier it installed and owns (`sourceId`) is its
/// lasting effect (§5.1), "you" being its controller (§8), so it follows the card.
pub fn enter_new_side(sink: &mut EngineSink<'_>, card: &CardInstance, from: PlayerId) {
    let turn = sink.state.turn;
    let mut controller = card.controller;
    if let Some(live) = find_instance_mut(sink.state, &card.id) {
        live.summoned_turn = Some(turn);
        live.exertion = Exertion {
            attacked: false,
            switched: false,
            attacks: None,
        };
        controller = live.controller;
    }
    // R1174000: a Frozen card stays Frozen, its thaw stamped again for its new controller.
    crate::freeze::restamp(sink.state, &card.id);
    crate::modifiers::move_sourced_modifiers(sink, &card.id, from, controller);
}

/// §3.2: a zone's pile top acts; one dormant beneath neither acts nor can be targeted (R13).
pub fn is_active_on_field(state: &GameState, unit: &CardInstance) -> bool {
    // R446: a Unit a carrier holds acts from its backrow zone, with the carrier acting beneath it.
    crate::zones::acts_on_field(state, unit)
}

/// R446: a carried Unit (Classic+ #33) is out of all combat, even forced (R53); its Taunt binds no one (§4.2
/// step 3). The AI's Taunt walk reads it too.
pub fn carried_out_of_combat(state: &GameState, unit: &CardInstance) -> bool {
    crate::zones::is_carried(state, unit)
}

/// §4.1: where the player's own switch puts the unit (none is Attack Position).
pub fn position_after_switch(unit: &CardInstance) -> Position {
    if unit.position.unwrap_or(Position::Atk) == Position::Atk {
        Position::Def
    } else {
        Position::Atk
    }
}

/// §4.1, R49, R1174000: why the unit cannot switch to `to`, for `reduce::can_switch` too; R20 for
/// `spend_exertion`.
pub fn why_cannot_switch(
    state: &GameState,
    unit: &CardInstance,
    to: Position,
    spend_exertion: bool,
) -> CombatResult {
    why_cannot_switch_in(&AuraTable::lazy(state), unit, to, spend_exertion)
}

pub fn why_cannot_switch_in(
    auras: &AuraTable<'_>,
    unit: &CardInstance,
    to: Position,
    spend_exertion: bool,
) -> CombatResult {
    // R1839000: a Dormant card switches by nothing, its own action or an effect.
    if crate::slumber::is_slumbering(unit) {
        return Err(EngineError::new(crate::restrictions::SLUMBER_REFUSAL));
    }
    // R4665000: nor does a card lying on a unit zone, which is no Unit and has no position.
    if crate::zones::lies_on_unit_zone(auras.state(), unit) {
        return Err(EngineError::new(crate::restrictions::NOT_A_UNIT_REFUSAL));
    }
    // R1174000: a Frozen Unit's own switch is refused; an effect's (R20) is not.
    if spend_exertion && unit.frozen.is_some() {
        return Err(EngineError::new(FROZEN_REFUSAL));
    }
    if spend_exertion && !has_exertion_in(auras, unit, ExertionKind::Switch) {
        return Err(EngineError::new("that unit has already acted this turn"));
    }
    // §4.1: no switch to Defense under Can't Defend (R2657000), an aura (R1849006), Indestructible
    // (R2179000), Evasive (R3543002), Wide (R10308001).
    if to == Position::Def
        && (crate::scripts::flags_of(auras.state(), unit).never_defense == Some(true)
            || auras.unit_has(unit, KeywordKind::CantDefend)
            || crate::restrictions::defense_barred(auras.state())
            || (auras.unit_has(unit, KeywordKind::Indestructible) && !crate::layers::taunt_works(unit))
            || auras.unit_has(unit, KeywordKind::Evasive)
            || auras.unit_has(unit, KeywordKind::Wide))
    {
        return Err(EngineError::new("that unit cannot be in Defense Position"));
    }
    Ok(())
}

/// Flip a unit's position (§4.1); only the player's action spends the exertion (R20). Defense's buffs are
/// layers (§10.4).
pub fn switch_position(
    sink: &mut EngineSink<'_>,
    unit: &CardInstance,
    options: SwitchPositionOptions,
) -> CombatResult {
    let spend_exertion = options.spend_exertion != Some(false);
    let Some(unit) = live_card(sink.state, unit) else {
        return Err(EngineError::new("that unit is not on the field"));
    };
    // R1839000: told it is Dormant ahead of "not on the field", which it is (it fills its zone).
    if crate::slumber::is_slumbering(&unit) {
        return Err(EngineError::new(crate::restrictions::SLUMBER_REFUSAL));
    }
    if !is_active_on_field(sink.state, &unit) {
        return Err(EngineError::new("that unit is not on the field"));
    }

    let from = unit.position.unwrap_or(Position::Atk);
    let to = options.to.unwrap_or_else(|| position_after_switch(&unit));

    // R91: the position held does nothing, checked before the exertion.
    if to == from {
        return Ok(());
    }

    why_cannot_switch(sink.state, &unit, to, spend_exertion)?;

    if let Some(live) = find_instance_mut(sink.state, &unit.id) {
        live.position = Some(to);
        if spend_exertion {
            live.exertion.switched = true;
        }
    }
    sink.events.push(GameEvent::PositionSwitched {
        instance_id: unit.id.clone(),
        position: to,
    });
    Ok(())
}

/// R1174000: why a Frozen Unit may not attack, switch itself or (R2246000) Activate.
pub const FROZEN_REFUSAL: &str = "that Unit is Frozen";

/// R5865963 (VG #80.3): a Unit given Ignores Taunt, by `rememberOnto`; R78 clears it.
pub const IGNORES_TAUNT_KEY: &str = "ignoresTaunt";

/// §4.2 step 3: whether `attacker` Ignores Taunt, printed (R3560007) or given (R5865963). The AI's Taunt walk
/// reads it too.
pub fn ignores_taunt(state: &GameState, attacker: &CardInstance) -> bool {
    crate::scripts::flags_of(state, attacker).ignores_taunt == Some(true)
        || attacker.memory.get(IGNORES_TAUNT_KEY) == Some(&Value::Bool(true))
}

/// §4.2 step 1 in order, after §3.2's "on the field": the order picks which reason a unit failing several
/// reports (R6).
pub fn why_cannot_declare(state: &GameState, attacker: &CardInstance) -> Result<(), EngineError> {
    why_cannot_declare_in(&AuraTable::lazy(state), attacker)
}

pub fn why_cannot_declare_in(auras: &AuraTable<'_>, attacker: &CardInstance) -> Result<(), EngineError> {
    let state = auras.state();
    // R1839000: a Dormant card is on the field and attacks nothing until it awakens.
    if crate::slumber::is_slumbering(attacker) {
        return Err(EngineError::new(crate::restrictions::SLUMBER_REFUSAL));
    }
    // R9663030: a Unit attacking from its hand.
    if crate::hand_attack::in_own_hand(attacker) {
        return crate::hand_attack::why_cannot_declare_from_hand(auras, attacker);
    }
    if !is_active_on_field(state, attacker) {
        return Err(EngineError::new("that unit is not on the field"));
    }
    if carried_out_of_combat(state, attacker) {
        return Err(EngineError::new("a Unit on a carrier cannot attack"));
    }
    // R1174000: told it is Frozen ahead of what it spent.
    if attacker.frozen.is_some() {
        return Err(EngineError::new(FROZEN_REFUSAL));
    }
    if !has_exertion_in(auras, attacker, ExertionKind::Attack) {
        return Err(EngineError::new("that unit has already acted this turn"));
    }

    let view = auras.unit_view(attacker);
    if view.position != Position::Atk {
        return Err(EngineError::new("only Attack-Position units may attack"));
    }
    if is_asleep(state, attacker, &view.keywords) {
        return Err(EngineError::new("that unit is summoning sick"));
    }
    // R7: a 0-attack unit cannot declare an attack, printed or dragged there (§10.4).
    if view.attack <= 0 {
        return Err(EngineError::new("a unit with 0 attack cannot attack"));
    }
    if has_keyword(&view.keywords, KeywordKind::CantAttack) {
        return Err(EngineError::new("that unit cannot attack"));
    }
    // R4591002: an attack-count limit (IA #152) refuses declared attacks past it.
    crate::effects::firewall::attack_limit_refusal(state, attacker)?;
    Ok(())
}

/// Enemy units whose Taunt forces the target (§4.2 step 3, B5 E35); lane-bound (Classic+ #19.1) or carried
/// (R446) ones may not.
fn taunt_wall<'a>(auras: &AuraTable<'a>, attacker: &CardInstance, enemy: PlayerId) -> Vec<&'a CardInstance> {
    let state = auras.state();
    crate::zones::active_units_of(state, enemy)
        .into_iter()
        .filter(|unit| {
            !carried_out_of_combat(state, unit)
                && auras.unit_has(unit, KeywordKind::Taunt)
                && crate::restrictions::aim_restriction_in(auras, attacker, StrikeAim::Unit(unit)).is_ok()
        })
        .collect()
}

/// R5888001: whether attacking `target` obeys `enemy`'s Taunt (§4.2 step 3), read with no attacker: a Taunt
/// no attack may name (Can't be attacked, Evasive) binds nobody (R3551003, R3543002), as in `taunt_wall`.
pub fn obeys_taunt_wall(state: &GameState, enemy: PlayerId, target: &CardInstance) -> bool {
    let auras = AuraTable::lazy(state);
    let wall: Vec<&CardInstance> = crate::zones::active_units_of(state, enemy)
        .into_iter()
        .filter(|unit| walls_any_attacker(&auras, unit))
        .collect();
    wall.is_empty() || wall.iter().any(|unit| unit.id == target.id)
}

/// §4.2 step 3, attacker unknown: can `unit`'s Taunt bind (R446, R3551003, R3543002).
pub(crate) fn walls_any_attacker(auras: &AuraTable<'_>, unit: &CardInstance) -> bool {
    !carried_out_of_combat(auras.state(), unit)
        && !crate::slumber::is_slumbering(unit)
        && auras.unit_has(unit, KeywordKind::Taunt)
        && !crate::restrictions::no_attack_may_name(auras, unit)
}

/// §4.2 steps 1 to 3's refusal, shared by the `attack` action and `attack_targets` so they agree.
pub fn why_cannot_attack(
    state: &GameState,
    attacker: &CardInstance,
    target: &AttackTarget,
) -> Result<(), EngineError> {
    why_cannot_attack_in(&AuraTable::lazy(state), attacker, target)
}

pub fn why_cannot_attack_in(
    auras: &AuraTable<'_>,
    attacker: &CardInstance,
    target: &AttackTarget,
) -> Result<(), EngineError> {
    why_cannot_declare_in(auras, attacker)?;
    let wall = OnceCell::new();
    why_cannot_aim(auras, attacker, StrikeAim::from(target), &wall)
}

/// `why_cannot_attack_in` past step 1, for an attacker that may declare; `wall` keeps step 3's Taunts, which
/// one attacker's every target shares.
fn why_cannot_aim<'a>(
    auras: &AuraTable<'a>,
    attacker: &CardInstance,
    target: StrikeAim<'_>,
    wall: &OnceCell<Vec<&'a CardInstance>>,
) -> Result<(), EngineError> {
    let state = auras.state();
    // Step 2: an enemy unit, or the enemy hero.
    let enemy = opponent_of(attacker.controller);
    match target {
        StrikeAim::Hero(player) => {
            if player != enemy {
                return Err(EngineError::new("that target is not an enemy"));
            }
        }
        StrikeAim::Unit(instance) => {
            if instance.controller != enemy {
                return Err(EngineError::new("that target is not an enemy"));
            }
            // R1839000: nor is a Dormant card attacked, though it fills its zone.
            if crate::slumber::is_slumbering(instance) {
                return Err(EngineError::new(crate::restrictions::SLUMBER_REFUSAL));
            }
            if !is_active_on_field(state, instance) {
                return Err(EngineError::new("that unit is not on the field"));
            }
            // R10343021: only the front of a pair is named by an attack.
            if crate::zones::is_rear(state, instance) {
                return Err(EngineError::new(crate::restrictions::REAR_REFUSAL));
            }
            if carried_out_of_combat(state, instance) {
                return Err(EngineError::new("a Unit on a carrier cannot be attacked"));
            }
            // R5: attacks are lane-free; the constant restricts a unit to its own lane (§3.1).
            if LANE_RESTRICTED_ATTACKS {
                let from = crate::zones::slot_of(state, attacker);
                let to = crate::zones::slot_of(state, instance);
                if let (Some(from), Some(to)) = (from, to)
                    && from.lane != to.lane
                {
                    return Err(EngineError::new("that target is not in this unit's lane"));
                }
            }
        }
    }
    // B5 E35: the unit restrictions, which a forced attack obeys as well (`force_attack`).
    crate::restrictions::aim_restriction_in(auras, attacker, target)?;

    // §6.1: Rush lifts sickness for units only, Charge for the hero too; step 1 ensured one.
    if matches!(target, StrikeAim::Hero(_))
        && is_sick(state, attacker)
        && !auras.unit_has(attacker, KeywordKind::Charge)
    {
        return Err(EngineError::new("Rush cannot hit the hero on its summon turn"));
    }
    if matches!(target, StrikeAim::Hero(_))
        && attacker.memory.get(crate::effects::NO_HERO_ATTACK_TURN_KEY) == Some(&Value::from(state.turn))
    {
        return Err(EngineError::new("it cannot attack a hero this turn"));
    }

    // Step 3: an attackable Taunt must be the target, unless it Ignores Taunt (R3560007; given, R5865963).
    let wall = wall.get_or_init(|| {
        if ignores_taunt(state, attacker) {
            Vec::new()
        } else {
            taunt_wall(auras, attacker, enemy)
        }
    });
    let in_wall = match target {
        StrikeAim::Unit(instance) => wall.iter().any(|unit| unit.id == instance.id),
        StrikeAim::Hero(_) => false,
    };
    if !wall.is_empty() && !in_wall {
        return Err(EngineError::new("a Taunt unit must be attacked first"));
    }

    Ok(())
}

pub fn can_attack(state: &GameState, attacker: &CardInstance, target: &AttackTarget) -> bool {
    can_attack_in(&AuraTable::lazy(state), attacker, target)
}

pub fn can_attack_in(auras: &AuraTable<'_>, attacker: &CardInstance, target: &AttackTarget) -> bool {
    why_cannot_attack_in(auras, attacker, target).is_ok()
}

/// Every legal target (§4.2), enemy units in lane order then the hero.
pub fn attack_targets(state: &GameState, attacker: &CardInstance) -> Vec<AttackTarget> {
    attack_targets_in(&AuraTable::lazy(state), attacker)
}

pub fn attack_targets_in(auras: &AuraTable<'_>, attacker: &CardInstance) -> Vec<AttackTarget> {
    aims_of(auras, attacker)
        .into_iter()
        .map(|aim| match aim {
            StrikeAim::Unit(unit) => DamageTarget::Unit {
                instance: unit.clone(),
            },
            StrikeAim::Hero(player) => DamageTarget::Hero { player },
        })
        .collect()
}

/// `attack_targets_in`, each read where it stands.
pub(crate) fn aims_of<'a>(auras: &AuraTable<'a>, attacker: &CardInstance) -> Vec<StrikeAim<'a>> {
    if why_cannot_declare_in(auras, attacker).is_err() {
        return Vec::new();
    }
    let enemy = opponent_of(attacker.controller);
    let wall = OnceCell::new();
    crate::zones::active_units_of(auras.state(), enemy)
        .into_iter()
        .map(StrikeAim::Unit)
        .chain([StrikeAim::Hero(enemy)])
        .filter(|aim| why_cannot_aim(auras, attacker, *aim, &wall).is_ok())
        .collect()
}

/// §4.2 step 2's two targets as one id: an enemy unit's instance id or `hero-<player>`.
pub(crate) const HERO_TARGET_PREFIX: &str = "hero-";

/// The seat a `hero-<player>` id names.
pub fn hero_seat_of(target_id: &str) -> Option<PlayerId> {
    let named = target_id.strip_prefix(HERO_TARGET_PREFIX)?;
    PLAYER_IDS.into_iter().find(|seat| seat.as_str() == named)
}

/// The inverse of `attack_target_id`, for `attackDeclared` or `declaredAttack` (§4.2 step 5); only here
/// parses `hero-<player>`.
pub fn attack_target_of(state: &GameState, target_id: &str) -> Option<AttackTarget> {
    if target_id.starts_with(HERO_TARGET_PREFIX) {
        return hero_seat_of(target_id).map(|player| DamageTarget::Hero { player });
    }
    let unit = find_instance(state, target_id)?;
    Some(DamageTarget::Unit {
        instance: unit.clone(),
    })
}

/// §4.3's "destroyed here deals nothing", ahead of §4.5 step 1; Indestructible only at max health 0 or less
/// (R69).
fn has_fallen(state: &GameState, unit: &CardInstance) -> bool {
    // R4205000: nor does a unit a steal had no room for, Indestructible or not.
    if !is_active_on_field(state, unit) || unit.unpreventable_destroy == Some(true) {
        return true;
    }
    let view = crate::layers::unit_view(state, unit);
    if has_keyword(&view.keywords, KeywordKind::Indestructible) {
        return view.max_health <= 0;
    }
    // MD-D31, R1124: marked for exile falls with the destroyed, though no death collects it.
    view.health <= 0 || unit.marked_destroyed == Some(true) || unit.marked_exiled == Some(true)
}

fn has_fallen_now(state: &GameState, id: &str) -> bool {
    match find_instance(state, id) {
        Some(card) => has_fallen(state, card),
        None => true,
    }
}

/// MD-D4, R1120: combat-only `attack_mods` on this strike over §10.4's aura sources. R5113000: Immutable
/// takes only its own.
pub fn attack_mod_for(state: &GameState, attacker: &CardInstance, defender: &CardInstance) -> AttackMod {
    let mut out = AttackMod::default();
    for source in crate::layers::aura_sources_with(state, crate::texts::Feature::attack_mods) {
        if source.vanilla {
            continue;
        }
        let Some(hook) = crate::scripts::script_of(state, source).attack_mods.clone() else {
            continue;
        };
        if source.id != attacker.id && crate::layers::is_immutable(state, attacker) {
            continue;
        }
        let got = hook(AttackModArgs {
            state,
            self_: source,
            radiant: source.radiant,
            attacker,
            defender,
        });
        out.attack += got.attack;
        out.poisonous = out.poisonous || got.poisonous;
    }
    out
}

/// R3554008 (S+ #107): `striker`'s sweep weight on an opposing `struck`: `sweepLane`, `sweepAdjacent`
/// (default 1) or none.
pub fn sweep_weight(state: &GameState, striker: &CardInstance, struck: &CardInstance) -> Option<i32> {
    let flags = crate::scripts::flags_of(state, striker);
    let lane = flags.sweep_lane?;
    let striker_slot = crate::zones::slot_of(state, striker)?;
    let struck_slot = crate::zones::slot_of(state, struck)?;
    if striker_slot.player == struck_slot.player {
        return None;
    }
    if !crate::zones::in_units_row_or_standing(state, striker)
        || !crate::zones::in_units_row_or_standing(state, struck)
    {
        return None;
    }
    let striker_lanes = crate::giga::lanes_of(striker);
    let struck_lanes = crate::giga::lanes_of(struck);
    if striker_lanes.iter().any(|lane| struck_lanes.contains(lane)) {
        Some(crate::params::declared_or(state, striker, "sweepLane", lane))
    } else if striker_lanes
        .iter()
        .any(|a| struck_lanes.iter().any(|b| (a - b).abs() == 1))
    {
        Some(crate::params::declared_or(
            state,
            striker,
            "sweepAdjacent",
            flags.sweep_adjacent.unwrap_or(1),
        ))
    } else {
        None
    }
}

/// MD-F14, R1283, R3554008: the multiplier on an attacker's strike, a sweep's weight else lane strike's.
pub fn lane_multiplier_for(state: &GameState, striker: &CardInstance, struck: &CardInstance) -> i32 {
    // R3554008: a sweep's weight first, so `lethal.rs` and `query.rs` agree with combat.
    if let Some(weight) = sweep_weight(state, striker, struck) {
        return weight;
    }
    strike_back_multiplier_for(state, striker, struck)
}

/// R4156000: a strike back's multiplier, lane strike's (MD-F14, R1283), never a sweep's weight (R3554008).
pub fn strike_back_multiplier_for(state: &GameState, striker: &CardInstance, struck: &CardInstance) -> i32 {
    let Some(printed) = crate::scripts::flags_of(state, striker).lane_multiplier else {
        return 1;
    };
    let Some(striker_slot) = crate::zones::slot_of(state, striker) else {
        return 1;
    };
    let Some(struck_slot) = crate::zones::slot_of(state, struck) else {
        return 1;
    };
    // R1081000: a backrow zone's Unit is in its lane; R3546001: a GIGA is in both its lanes.
    if crate::zones::in_units_row_or_standing(state, striker)
        && crate::zones::in_units_row_or_standing(state, struck)
        && striker_slot.player != struck_slot.player
        && crate::giga::lanes_meet(striker, struck)
    {
        crate::params::declared_or(state, striker, "multiplier", printed)
    } else {
        1
    }
}

/// §4.4 step 10: Cleave hits each unit beside the target, even if the hit was stopped (R63); never across
/// sides (§3.1).
fn cleave(
    sink: &mut EngineSink<'_>,
    attacker: &CardInstance,
    target: &AttackTarget,
    amount: i32,
    poisonous: bool,
) {
    let DamageTarget::Unit { instance } = target else {
        return;
    };
    if !has_keyword(
        &crate::layers::unit_view(sink.state, attacker).keywords,
        KeywordKind::Cleave,
    ) {
        return;
    }

    let Some(defender) = live_card(sink.state, instance) else {
        return;
    };
    // R3546001: beside a GIGA in either of its lanes, in both; a GIGA beside the target is hit once.
    let mut met: Vec<String> = vec![defender.id.clone()];
    for slot in crate::giga::adjacent_slots(sink.state, &defender) {
        let Some(neighbour) = crate::giga::occupant_at(sink.state, slot).cloned() else {
            continue;
        };
        if met.contains(&neighbour.id) {
            continue;
        }
        met.push(neighbour.id.clone());
        // R1081000: beside a Unit standing in the backrow, only a Unit standing there is adjacent.
        if !crate::zones::is_adjacent_card(sink.state, &defender, &neighbour) {
            continue;
        }
        deal_damage(
            sink,
            DamageArgs {
                source: Some(attacker.clone()),
                target: DamageTarget::Unit { instance: neighbour },
                amount,
                // R2783001: each neighbour hit is Cleave's.
                flags: with_via(attack_flags(poisonous), Some(KeywordKind::Cleave)),
            },
        );
    }
}

/// The attacker's hit and Cleave, read as it strikes; `via` routes the main hit only (R2783001).
fn strike(
    sink: &mut EngineSink<'_>,
    attacker: &CardInstance,
    target: &AttackTarget,
    hit: i32,
    cleave_amount: i32,
    poisonous: bool,
    via: Option<KeywordKind>,
) {
    let source = live_or(sink.state, attacker);
    // R5865217: a first-attack rider's damage and sure crit.
    let rider = crate::items::take_attack_rider(sink.state, attacker);
    let hit = hit + rider.as_ref().and_then(|rider| rider.damage).unwrap_or(0);
    let mut flags = with_via(attack_flags(poisonous), via);
    if let Some(flags) = flags.as_mut()
        && rider.is_some_and(|rider| rider.crit == Some(true))
    {
        flags.crit = Some(true);
    }
    let dealt = deal_damage(
        sink,
        DamageArgs {
            source: Some(source),
            target: target.clone(),
            amount: hit,
            flags,
        },
    );
    // R5865214: an attack whose damage chains jumps on.
    if dealt > 0 {
        let source = live_or(sink.state, attacker);
        crate::items::chain_attack_damage(sink, &source, target, hit);
    }
    let source = live_or(sink.state, attacker);
    cleave(sink, &source, target, cleave_amount, poisonous);
    let source = live_or(sink.state, attacker);
    sweep(sink, &source, target, cleave_amount, poisonous);
}

/// R3554008: each other weighted enemy Unit takes `cleave_amount * weight`, among `active_units_of`
/// (R3554003).
fn sweep(
    sink: &mut EngineSink<'_>,
    attacker: &CardInstance,
    target: &AttackTarget,
    cleave_amount: i32,
    poisonous: bool,
) {
    if crate::scripts::flags_of(sink.state, attacker)
        .sweep_lane
        .is_none()
    {
        return;
    }
    let enemy = opponent_of(attacker.controller);
    let struck = match target {
        DamageTarget::Unit { instance } => Some(instance.id.clone()),
        DamageTarget::Hero { .. } => None,
    };
    let units: Vec<CardInstance> = crate::zones::active_units_of(sink.state, enemy)
        .into_iter()
        .cloned()
        .collect();
    for unit in &units {
        if struck.as_deref() == Some(unit.id.as_str()) {
            continue;
        }
        let Some(weight) = sweep_weight(sink.state, attacker, unit) else {
            continue;
        };
        deal_damage(
            sink,
            DamageArgs {
                source: Some(attacker.clone()),
                target: DamageTarget::Unit {
                    instance: unit.clone(),
                },
                amount: cleave_amount * weight,
                flags: attack_flags(poisonous),
            },
        );
    }
}

/// The defender's strike back; `via` as on `strike`.
fn strike_back(
    sink: &mut EngineSink<'_>,
    defender: &CardInstance,
    attacker: &CardInstance,
    attack: i32,
    via: Option<KeywordKind>,
) {
    let source = live_or(sink.state, defender);
    let target = DamageTarget::Unit {
        instance: live_or(sink.state, attacker),
    };
    let dealt = deal_damage(
        sink,
        DamageArgs {
            source: Some(source),
            target: target.clone(),
            amount: attack,
            flags: with_via(combat_flags(), via),
        },
    );
    // R5865857: a strike back's damage chains too.
    if dealt > 0 {
        let source = live_or(sink.state, defender);
        crate::items::chain_attack_damage(sink, &source, &target, attack);
    }
}

/// R783000: always, unless `attacker` is Ranged and the defender is not; read once per combat, beside R94's.
pub fn takes_strike_back(state: &GameState, attacker: &CardInstance, defender: &CardInstance) -> bool {
    // R9663030: nothing strikes back at a card in a hand.
    if crate::hand_attack::in_own_hand(attacker) {
        return false;
    }
    let keywords = |card| crate::layers::unit_view(state, card).keywords;
    let mine = keywords(attacker);
    // The defender is read only for a Ranged attacker: no other asks what it has.
    !has_keyword(&mine, KeywordKind::Ranged) || takes_strike_back_in(&mine, &keywords(defender))
}

/// `takes_strike_back` over both Units' layered keywords, already read.
pub fn takes_strike_back_in(attacker: &[Keyword], defender: &[Keyword]) -> bool {
    !has_keyword(attacker, KeywordKind::Ranged) || has_keyword(defender, KeywordKind::Ranged)
}

/// §4.3's exchange, unvalidated: First Strike step then simultaneous step, both attacks read before either
/// lands; a Defense defender strikes back in full. The caller's check comes after both (R59).
pub fn resolve_combat(sink: &mut EngineSink<'_>, attacker: &CardInstance, target: &AttackTarget) {
    let Some(attacker) = live_card(sink.state, attacker) else {
        return;
    };
    if !stands_to_attack(sink.state, &attacker) {
        return;
    }
    let defender = match target {
        DamageTarget::Unit { instance } => {
            let Some(defender) = live_card(sink.state, instance) else {
                return;
            };
            if !is_active_on_field(sink.state, &defender) {
                return;
            }
            Some(defender)
        }
        DamageTarget::Hero { .. } => None,
    };

    // R7771002: VG #209's fight by rank; the combat goes on only if neither Unit falls to it.
    if let Some(defender) = &defender
        && crate::ranks::fight(sink, &attacker, defender)
        && (has_fallen_now(sink.state, &attacker.id) || has_fallen_now(sink.state, &defender.id))
    {
        return;
    }

    // R5865209: a ramp's rise for each attack made before this one this turn.
    let attack = crate::layers::unit_view(sink.state, &attacker).attack
        + crate::items::ramp_bonus(sink.state, &attacker);

    // §4.3: when the defender is a hero, only the attacker deals damage.
    let Some(defender) = defender else {
        strike(sink, &attacker, target, attack, attack, false, None);
        return;
    };

    // R94: both read before either lands: a First Strike survivor strikes back with its pre-hit attack.
    let strike_back_attack = crate::layers::unit_view(sink.state, &defender).attack;
    // MD-D4, R1120: combat-only modifiers, read once beside R94's; never on the strike back.
    let bonus = attack_mod_for(sink.state, &attacker, &defender);
    let attack = attack + bonus.attack;

    let hit = attack * lane_multiplier_for(sink.state, &attacker, &defender);
    // R4156000: lane strike's multiplier alone, never a sweep's weight.
    let strike_back_attack =
        strike_back_attack * strike_back_multiplier_for(sink.state, &defender, &attacker);

    // R783000: a Ranged attacker takes no strike back unless the defender is Ranged; its Cleave still
    // splashes (R783001).
    if !takes_strike_back(sink.state, &attacker, &defender) {
        strike(sink, &attacker, target, hit, attack, bonus.poisonous, None);
        return;
    }

    let attacker_first = has_keyword(
        &crate::layers::unit_view(sink.state, &attacker).keywords,
        KeywordKind::FirstStrike,
    );
    let defender_first = has_keyword(
        &crate::layers::unit_view(sink.state, &defender).keywords,
        KeywordKind::FirstStrike,
    );

    // Step 1: a lone First Strike hits first, answered in step 2 only by a survivor; its kill says so
    // (R2783001).
    let first = Some(KeywordKind::FirstStrike);
    if attacker_first && !defender_first {
        strike(sink, &attacker, target, hit, attack, bonus.poisonous, first);
        if has_fallen_now(sink.state, &defender.id) {
            note_first_strike_kill(sink, &defender.id);
        } else {
            strike_back(sink, &defender, &attacker, strike_back_attack, None);
        }
        return;
    }
    if defender_first && !attacker_first {
        strike_back(sink, &defender, &attacker, strike_back_attack, first);
        if has_fallen_now(sink.state, &attacker.id) {
            note_first_strike_kill(sink, &attacker.id);
        } else {
            strike(sink, &attacker, target, hit, attack, bonus.poisonous, None);
        }
        return;
    }

    // Two First Strikers strike together in step 1, others in step 2; the first death cancels nothing (R59).
    strike(sink, &attacker, target, hit, attack, bonus.poisonous, None);
    strike_back(sink, &defender, &attacker, strike_back_attack, None);
}

// §4.2 step 4: the trap window before the damage (R44, R100, R113, R117)

/// R113: the `resume.hook` of an attack whose step 4 window a prompt interrupted; no `Script` can hold the
/// name. `work::run_work_item` raises on an unknown hook, as the exertion was spent.
pub const ATTACK_WINDOW_WORK: &str = "@attackWindow";

/// The window's one owed step: §4.2 step 5's combat.
const ATTACK_COMBAT_STEP: &str = "combat";

/// R100: the window delivers `attackDeclared` itself, so §10.3's frontier skips it lest a Field Trap answer
/// twice; a forced attack opens no window (R121). A test's sink may lag the event: moving it would drop the
/// events between.
fn withhold_from_frontier(sink: &mut EngineSink<'_>, at: usize) {
    // Every sink over the action's list shares the frontier, so a nested loop (R70) sees the move.
    if crate::triggers::dispatched(sink) == at {
        crate::triggers::set_dispatched(sink, at + 1);
    }
}

/// The declaration's ordinary triggers in R68's order (the window replaces `triggers::dispatch_event`'s first
/// half), popping after combat. R212: the board is read after the window, so moved cards are on new stays
/// (R174), changed controllers answer (R171).
fn queue_declaration_triggers(sink: &mut EngineSink<'_>, event: &GameEvent, since: &[GameEvent]) {
    let mut later: Option<crate::stays::LaterMoves> = None;
    for holder in crate::triggers::holders_answering(sink.state, event.event_type()) {
        if holder.is_trap {
            continue;
        }
        let defs = crate::triggers::triggers_on_event(&holder, event.event_type());
        if defs.is_empty() {
            continue;
        }
        let moves = later.get_or_insert_with(|| crate::stays::moves_in(since, Some(&*sink.state)));
        if moves.moved.contains(&holder.card.id) {
            continue;
        }
        let controller = moves
            .controller_before
            .get(&holder.card.id)
            .copied()
            .unwrap_or(holder.controller);
        let mut answering = holder.clone();
        answering.controller = controller;
        for def in &defs {
            crate::triggers::queue_trigger(sink, &answering, def, event);
        }
    }
}

/// Park the attack's rest (R113) by id at `state.work_cursor` past the window's traps. R117: only when the
/// window pauses, so a loop inside can neither take nor re-run combat; pre-parking fired a Cry twice (R1).
fn owe_declared_attack(sink: &mut EngineSink<'_>, id: &str) {
    let mut data = IndexMap::new();
    data.insert("declaredAttack".to_string(), json!(id));
    owe(sink, engine_resume(ATTACK_WINDOW_WORK, ATTACK_COMBAT_STEP, data));
}

fn close_window(state: &mut GameState, id: &str) -> Option<DeclaredAttack> {
    if state.declared_attack.as_ref().is_some_and(|open| open.id == id) {
        state.declared_attack.take()
    } else {
        None
    }
}

/// R220: whether a declaration stands, for §4.2 step 5 and later traps: the declared stays (R174, so not a
/// Reborn body, R83), the attacker still the declarer's and the target its enemy (R173). Else it is over,
/// exertion spent (R44).
pub fn declared_attack_stands(state: &GameState, open: &DeclaredAttack) -> bool {
    if open.cancelled {
        return false;
    }
    let mark = open.exits_from.unwrap_or_else(|| crate::stays::exit_mark(state));
    let Some(attacker) = find_instance(state, &open.attacker_id) else {
        return false;
    };
    if !stands_to_attack(state, attacker) {
        return false;
    }
    if crate::stays::left_field_after(state, mark, &attacker.id) {
        return false;
    }
    if let Some(by) = open.by
        && attacker.controller != by
    {
        return false;
    }
    let Some(target) = attack_target_of(state, &open.target_id) else {
        return false;
    };
    if let DamageTarget::Unit { instance } = &target {
        if !is_active_on_field(state, instance) {
            return false;
        }
        if crate::stays::left_field_after(state, mark, &instance.id) {
            return false;
        }
    }
    // MD-D19, R1122: a redirected attack fights its ally; anything else must be an enemy (R173).
    if open.redirected == Some(true)
        && matches!(&target, DamageTarget::Unit { instance } if instance.controller == attacker.controller)
    {
        return true;
    }
    is_enemy_of(attacker, &target)
}

/// §4.2 step 5 after the window, if the declaration stands (R220), by id as the window can replace instances
/// (R44); R94 reads after it.
fn resolve_declared_attack(sink: &mut EngineSink<'_>, id: &str) {
    // A window opened inside this one owns the field and this declaration is over (R44: My Pawn's AI
    // hand-off).
    let Some(open) = close_window(sink.state, id) else {
        return;
    };
    // R1202: the substitute goes home even when its attack never fought.
    let bounce = open.bounce_after == Some(true);
    let since = open
        .exits_from
        .unwrap_or_else(|| crate::stays::exit_mark(sink.state));
    if open.cancelled {
        attacker_becomes(sink, &open);
        if bounce {
            crate::attack_summon::bounce_after(sink, &open.attacker_id, since);
        }
        return;
    }
    if sink.state.result.is_some() {
        return;
    }
    // R7759004: its side's "When one of your Units attacks", then (R2285000) the attacker's own "When this
    // attacks", before any damage.
    if declared_attack_stands(sink.state, &open) {
        run_ally_attacks(sink, &open.attacker_id, &open.target_id, false);
    }
    let open = if declared_attack_stands(sink.state, &open)
        && find_instance(sink.state, &open.attacker_id).is_some_and(|card| has_when_attacks(sink.state, card))
    {
        let owed = OwedWhenAttacks {
            attacker_id: open.attacker_id.clone(),
            target_id: open.target_id.clone(),
            declared: Some(open),
            since,
            stage: None,
            on_ally: None,
        };
        match answer_when_attacks(sink, &owed, None).and_then(|owed| owed.declared) {
            Some(open) => open,
            None => return,
        }
    } else {
        open
    };
    defend_and_fight(sink, open, since, bounce);
}

/// §4.2 step 5 after the attacker's hook (R2285000): the defender's side's hooks (R1849008), then the combat.
fn defend_and_fight(sink: &mut EngineSink<'_>, open: DeclaredAttack, since: u32, bounce: bool) {
    // R1849008: the defender's side answers "one of your Units is attacked" before the combat.
    if declared_attack_stands(sink.state, &open) {
        let holders = ally_attacked_holders(sink.state, &open);
        if !holders.is_empty() {
            let owed = OwedAllyAttacked {
                declared: open.clone(),
                holders,
                check_only: None,
            };
            if !answer_ally_attacked(sink, owed, None) {
                return;
            }
        }
    }
    fight_declared(sink, open, since, bounce);
}

/// §4.2 step 5 after the window and R1849008's hooks: the combat if it stands (R220), else only the bounce.
fn fight_declared(sink: &mut EngineSink<'_>, open: DeclaredAttack, since: u32, bounce: bool) {
    if sink.state.result.is_some() {
        return;
    }
    if !declared_attack_stands(sink.state, &open) {
        crate::items::drop_attack_rider(sink.state, &open.attacker_id);
        crate::hand_attack::stay_in_hand(sink.state, &open.attacker_id);
        // R1203, MD-E15: a Prime whose target left in the window is canceled before any joiner musters.
        if let Some(prime) = find_instance(sink.state, &open.attacker_id)
            && is_active_on_field(sink.state, prime)
            && crate::scripts::flags_of(sink.state, prime).attack_joiners == Some(true)
        {
            sink.events.push(GameEvent::AttackCancelled {
                attacker_id: open.attacker_id.clone(),
                target_id: open.target_id.clone(),
                by_instance_id: open.attacker_id.clone(),
            });
        }
        attacker_becomes(sink, &open);
        if bounce {
            crate::attack_summon::bounce_after(sink, &open.attacker_id, since);
        }
        return;
    }

    let Some(attacker) = find_instance(sink.state, &open.attacker_id).cloned() else {
        return;
    };
    let Some(target) = attack_target_of(sink.state, &open.target_id) else {
        return;
    };

    // R1203: the Prime's joiners attack first; anything else fights at once, a substitute's bounce after.
    if crate::scripts::flags_of(sink.state, &attacker).attack_joiners != Some(true) {
        fight(sink, &attacker, &target, false, open.copies_for);
        attacker_becomes(sink, &open);
        if bounce {
            crate::attack_summon::bounce_after(sink, &attacker.id, since);
        }
        crate::attack_summon::resummon_after(sink, &attacker.id);
        return;
    }
    match crate::attack_summon::joiners_first(sink, &attacker, &target, since) {
        crate::attack_summon::JoinOutcome::Paused => {
            crate::attack_summon::owe_combat(
                sink,
                &crate::attack_summon::OwedAttackSummon {
                    attacker_id: attacker.id.clone(),
                    target_id: crate::reduce::attack_target_id(&target),
                    forced: false,
                    bounce,
                    declared: Some(open),
                    instead_of: None,
                    since,
                },
            );
        }
        crate::attack_summon::JoinOutcome::Fight => {
            prime_combat(
                sink,
                &crate::attack_summon::OwedAttackSummon {
                    attacker_id: attacker.id.clone(),
                    target_id: crate::reduce::attack_target_id(&target),
                    forced: false,
                    bounce,
                    declared: Some(open),
                    instead_of: None,
                    since,
                },
            );
        }
    }
}

/// R1202, R1203: a parked combat (`attack_summon::run_owed`): a declared attack fights if it stands, else is
/// canceled (MD-E15); a forced one fights if both act since `since`. Then any substitute's bounce.
pub(crate) fn prime_combat(sink: &mut EngineSink<'_>, owed: &crate::attack_summon::OwedAttackSummon) {
    if let Some(open) = &owed.declared {
        if declared_attack_stands(sink.state, open) {
            let attacker = find_instance(sink.state, &open.attacker_id).cloned();
            let target = attack_target_of(sink.state, &open.target_id);
            if let (Some(attacker), Some(target)) = (attacker, target) {
                fight(sink, &attacker, &target, false, open.copies_for);
                crate::attack_summon::resummon_after(sink, &attacker.id);
            }
        } else {
            crate::items::drop_attack_rider(sink.state, &open.attacker_id);
            crate::hand_attack::stay_in_hand(sink.state, &open.attacker_id);
            sink.events.push(GameEvent::AttackCancelled {
                attacker_id: open.attacker_id.clone(),
                target_id: open.target_id.clone(),
                by_instance_id: open.attacker_id.clone(),
            });
        }
        attacker_becomes(sink, open);
    } else {
        let attacker = find_instance(sink.state, &owed.attacker_id).cloned();
        let target = attack_target_of(sink.state, &owed.target_id);
        match (attacker, target) {
            (Some(attacker), Some(target))
                if is_active_on_field(sink.state, &attacker)
                    && !crate::stays::left_field_after(sink.state, owed.since, &attacker.id)
                    && target_acts_since(sink.state, &target, owed.since) =>
            {
                // R7167000: declared and spent as the Prime's unpaused attack is (R1203).
                force_attack_instead(sink, &attacker, &target, owed.instead_of.as_deref());
            }
            _ => {}
        }
    }
    if owed.bounce {
        crate::attack_summon::bounce_after(sink, &owed.attacker_id, owed.since);
    }
}

/// R113: the `resume.hook` of an attacker's Transform (R9254007) that a question in its attack stopped.
pub const ATTACKER_BECOMES_WORK: &str = "@attackerBecomes";

const ATTACKER_BECOMES_KEY: &str = "declared";

/// R9254007: `open.becomes`, for an attacker on its declaring stay (R174); behind an open question, owed.
fn attacker_becomes(sink: &mut EngineSink<'_>, open: &DeclaredAttack) {
    let Some(def_id) = open.becomes.as_ref().filter(|_| sink.state.result.is_none()) else {
        return;
    };
    if is_paused(sink) {
        let data = IndexMap::from([(ATTACKER_BECOMES_KEY.to_string(), to_json(open))]);
        owe(sink, engine_resume(ATTACKER_BECOMES_WORK, "becomes", data));
        return;
    }
    let since = open
        .exits_from
        .unwrap_or_else(|| crate::stays::exit_mark(sink.state));
    let stands = find_instance(sink.state, &open.attacker_id)
        .is_some_and(|attacker| is_active_on_field(sink.state, attacker))
        && !crate::stays::left_field_after(sink.state, since, &open.attacker_id);
    if !stands {
        return;
    }
    let mut ctx = crate::resolve::make_context(sink, None, crate::resolve::HookOptions::default());
    let effect = crate::effects::transform(crate::effects::TransformArgs {
        target: crate::effects::TransformTarget {
            instance_id: Some(open.attacker_id.clone()),
            target: None,
        },
        def_id: def_id.clone(),
        radiant: None,
        cost_override: None,
        chinese: None,
        upgrade: None,
    });
    (effect.apply)(&mut ctx);
}

/// `work.rs`'s handler for an owed `attacker_becomes`.
pub fn run_owed_attacker_becomes(sink: &mut EngineSink<'_>, item: &WorkItem) {
    let raw = item.resume.data.get(ATTACKER_BECOMES_KEY);
    if let Some(Ok(open)) = raw.map(|raw| serde_json::from_value::<DeclaredAttack>(raw.clone())) {
        attacker_becomes(sink, &open);
    }
}

/// Whether a forced attack's target still acts since `since`: a unit on its stay, a hero always.
fn target_acts_since(state: &GameState, target: &AttackTarget, since: u32) -> bool {
    match target {
        DamageTarget::Hero { .. } => true,
        DamageTarget::Unit { instance } => find_instance(state, &instance.id).is_some_and(|live| {
            is_active_on_field(state, live) && !crate::stays::left_field_after(state, since, &live.id)
        }),
    }
}

/// §10.3, §4.2 step 4: the traps answer before step 5, their events reaching the traps at once (an attacker
/// destroyed leaves no step 5, R220); ordinary triggers wait for combat. A trap that asks pauses again
/// (R113). False when combat must not resolve now.
fn window_answered(sink: &mut EngineSink<'_>, id: &str) -> bool {
    crate::triggers::dispatch_pending(sink);
    if sink.state.result.is_some() {
        close_window(sink.state, id);
        return false;
    }
    if sink.state.pending.is_some() {
        owe_declared_attack(sink, id);
        return false;
    }
    true
}

/// `work.rs`'s handler for a parked attack (R113), the window's own events answered first.
pub fn run_owed_attack(sink: &mut EngineSink<'_>, item: &WorkItem) {
    let Some(id) = item
        .resume
        .data
        .get("declaredAttack")
        .and_then(Value::as_str)
        .map(str::to_string)
    else {
        return;
    };
    if !window_answered(sink, &id) {
        return;
    }
    resolve_declared_attack(sink, &id);
}

/// The player's attack, §4.2 steps 1 to 5, or its Windfast substitute's (R1202). `state.declared_attack`
/// (§6.3, R44) is set before `traps::run_trap_window` (§2.2) offers it in R68's order. A paused window (R117)
/// owes combat behind its traps, which must pre-empt the damage (R113).
/// R5865208: an Alt-Attack's cost spends one of the card's attacks, as `spend_attack` does (R636), counted
/// toward no attack limit: it declares no attack.
pub fn spend_attack_cost(state: &mut GameState, id: &str) {
    if let Some(live) = find_instance_mut(state, id) {
        let attacks = live
            .exertion
            .attacks
            .unwrap_or(if live.exertion.attacked { 1 } else { 0 })
            + 1;
        live.exertion.attacked = true;
        if attacks > 1 {
            live.exertion.attacks = Some(attacks);
        }
    }
}

pub fn declare_attack(
    sink: &mut EngineSink<'_>,
    attacker: &CardInstance,
    chosen: &AttackTarget,
) -> CombatResult {
    let attacker = live_or(sink.state, attacker);
    let chosen = live_target_or_given(sink.state, chosen);
    why_cannot_attack(sink.state, &attacker, &chosen)?;
    // R5646000: the allowance just judged, for the fuzz monitor's I2.
    #[cfg(feature = "testkit")]
    crate::testkit::seams::record_attack_allowance(sink, &attacker);

    // B5 E5, E9: before the trap window, a defender's hand card answering "a friendly unit is targeted"
    // interposes; with no source card, an attack never meets a `by: "spell"` one (Classic #33, R651).
    let interposer = match &chosen {
        DamageTarget::Unit { instance } => {
            crate::replacements::answer_targeting(sink, instance, attacker.controller, TargetedWhat::Attack)
        }
        DamageTarget::Hero { .. } => None,
    };
    let target: AttackTarget = match interposer {
        None => chosen,
        Some(instance) => DamageTarget::Unit { instance },
    };

    // Step 4's first sentence (R44). R1202: Windfast's substitute declares nothing.
    let from_hand = crate::hand_attack::in_own_hand(&attacker);
    if from_hand {
        crate::hand_attack::spend_hand_attack(sink.state, &attacker);
    } else {
        spend_attack(sink.state, &attacker, false);
    }
    if matches!(target, DamageTarget::Hero { .. }) {
        spend_every_attack_on_hero(sink.state, &attacker);
    }
    // R5865217: the first attack its side declares this turn takes its riders.
    crate::items::ride_first_attack(sink, &attacker);
    // R9663030: a Windfast attacking from a hand makes its own attack.
    if from_hand {
        return declare_instead(sink, &attacker, &target, None, false);
    }

    // R1202, R831006: a random Unit summoned from its controller's hand makes Windfast's attack instead.
    match crate::attack_summon::replace_attacker(sink, &attacker) {
        crate::attack_summon::Replaced::By(unit) => {
            // R5865217: it never strikes, and its substitute takes no rider.
            crate::items::drop_attack_rider(sink.state, &attacker.id);
            let bounce = crate::scripts::flags_of(sink.state, &attacker).bounce_attacker == Some(true);
            return declare_instead(sink, &unit, &target, Some(&attacker.id), bounce);
        }
        crate::attack_summon::Replaced::No => {}
    }

    declare_instead(sink, &attacker, &target, None, false)
}

fn spend_every_attack_on_hero(state: &mut GameState, unit: &CardInstance) {
    let Some(live) = find_instance(state, &unit.id) else {
        return;
    };
    if live.attack_ramp.and_then(|ramp| ramp.ends_on_hero) != Some(true) {
        return;
    }
    let turn = state.turn;
    if let Some(live) = find_instance_mut(state, &unit.id) {
        live.memory
            .insert(ATTACKS_ENDED_TURN_KEY.to_string(), Value::from(turn));
    }
}

/// §4.2 step 4: `unit` spends one attack (R44), declared or forced (R7167000: only while attacks are left,
/// never refused). R636: only a repeat writes `attacks`. R4591002, R7167001: either counts toward a limit.
pub(crate) fn spend_attack(state: &mut GameState, unit: &CardInstance, forced: bool) {
    let allowance = find_instance(state, &unit.id).map(|live| attacks_per_turn(state, live));
    if let (Some(allowance), Some(live)) = (allowance, find_instance_mut(state, &unit.id)) {
        let spent = live
            .exertion
            .attacks
            .unwrap_or(if live.exertion.attacked { 1 } else { 0 });
        live.exertion.attacked = true;
        let attacks = spent + 1;
        if attacks > 1 && !(forced && spent >= allowance) {
            live.exertion.attacks = Some(attacks);
        }
    }
    crate::effects::firewall::note_limited_attacker(state, unit);
}

/// R1202: `declare_attack` past its exertion for a possible substitute, which attacks only as restrictions
/// allow (`substitute_barred`), carrying `bounce_after`, `exits_from`, `instead_of` and `forced: false`.
pub(crate) fn declare_instead(
    sink: &mut EngineSink<'_>,
    attacker: &CardInstance,
    target: &AttackTarget,
    instead_of: Option<&str>,
    bounce: bool,
) -> CombatResult {
    let attacker = live_or(sink.state, attacker);
    let target = live_target_or_given(sink.state, target);
    let since = crate::stays::exit_mark(sink.state);
    if instead_of.is_some() && substitute_barred(sink, &attacker, &target, bounce, since) {
        return Ok(());
    }

    let target_id = crate::reduce::attack_target_id(&target);
    let declared = DeclaredAttack {
        id: format!("d{}", sink.state.next_seq),
        attacker_id: attacker.id.clone(),
        target_id: target_id.clone(),
        cancelled: false,
        // R220: whose attack it is, and the stays it was declared on.
        by: Some(attacker.controller),
        exits_from: Some(crate::stays::exit_mark(sink.state)),
        bounce_after: if bounce { Some(true) } else { None },
        redirected: None,
        copies_for: None,
        becomes: None,
    };
    sink.state.next_seq += 1;
    let declared_id = declared.id.clone();
    sink.state.declared_attack = Some(declared);

    let event = GameEvent::AttackDeclared {
        attacker_id: attacker.id.clone(),
        target_id,
        forced: false,
        instead_of: instead_of.map(str::to_string),
    };
    let at = sink.events.len();
    sink.events.push(event.clone());
    // R8517000: inside a Combat step, the attack's events answer its declaration.
    crate::causes::declared(sink, at);
    withhold_from_frontier(sink, at);
    // The interposer's events stay on the frontier (R100), the declaration the window's alone. Marked always:
    // where a replacement parked behind a prompt (`attack_summon`) the cursor no longer stands at it;
    // elsewhere the mark changes nothing.
    let declaration = sink.events[at].clone();
    crate::triggers::mark_dispatched(sink, &[declaration]);

    // R3550005: a counter cancels a declared Ranged attack before the window.
    crate::countering::counter_declared_attack(sink, &attacker);
    // Step 4's second sentence: the traps answer the declaration, before any damage.
    crate::traps::run_trap_window(sink, &event);
    let since: Vec<GameEvent> = sink
        .events
        .get(at + 1..)
        .map(<[GameEvent]>::to_vec)
        .unwrap_or_default();
    queue_declaration_triggers(sink, &event, &since);

    if sink.state.result.is_some() {
        // The window ended the game; no step 5.
        close_window(sink.state, &declared_id);
        return Ok(());
    }
    if sink.state.pending.is_some() {
        owe_declared_attack(sink, &declared_id);
        return Ok(());
    }

    if !window_answered(sink, &declared_id) {
        return Ok(());
    }
    resolve_declared_attack(sink, &declared_id);
    Ok(())
}

/// R1202: a substitute barred by §4.2 step 2 makes no attack (Windfast's spent) and bounces home. True when
/// barred.
fn substitute_barred(
    sink: &mut EngineSink<'_>,
    substitute: &CardInstance,
    target: &AttackTarget,
    bounce: bool,
    since: u32,
) -> bool {
    let substitute = live_or(sink.state, substitute);
    let target = live_target_or_given(sink.state, target);
    if crate::restrictions::attack_restriction(sink.state, &substitute, &target).is_ok() {
        return false;
    }
    if bounce {
        crate::attack_summon::bounce_after(sink, &substitute.id, since);
    }
    true
}

/// A forced attack (§4.2's last paragraph, R53) skips steps 1 to 3 and, once it happens, spends its attacker's
/// exertion as a declared attack does, one already spent never stopping it (R7167000); the target strikes
/// back and a check follows. R121: no trap window, so `state.declared_attack` stays null, nothing cancels it
/// (§6.3) and no prompt splits an effect list (§10.3); `attackDeclared` still reaches the immediate check.
pub fn force_attack(sink: &mut EngineSink<'_>, attacker: &CardInstance, target: &AttackTarget) {
    force_attack_with(sink, attacker, target, false);
}

/// `force_attack` with `allies` for R1848005's melee, its one change to R173, and R5238012's `forced_attack`
/// on an ally.
pub(crate) fn force_attack_with(
    sink: &mut EngineSink<'_>,
    attacker: &CardInstance,
    target: &AttackTarget,
    allies: bool,
) {
    // R5432000: what an attack pushes is the game's, in the fuzz monitor's run record (R4508002).
    let frame = crate::causes::open_game(sink, crate::causes::Step::Combat);
    #[cfg(feature = "testkit")]
    let run_from = crate::testkit::seams::open_span(sink);
    force_attack_with_now(sink, attacker, target, allies);
    #[cfg(feature = "testkit")]
    crate::testkit::seams::close_game_span(sink, run_from, crate::testkit::seams::GameStep::Combat);
    crate::causes::close(sink, frame);
}

fn force_attack_with_now(
    sink: &mut EngineSink<'_>,
    attacker: &CardInstance,
    target: &AttackTarget,
    allies: bool,
) {
    if sink.state.result.is_some() {
        return;
    }
    let Some(attacker) = live_card(sink.state, attacker) else {
        return;
    };
    if !is_active_on_field(sink.state, &attacker) {
        return;
    }
    let target = match target {
        DamageTarget::Unit { instance } => {
            let Some(defender) = live_card(sink.state, instance) else {
                return;
            };
            if !is_active_on_field(sink.state, &defender) {
                return;
            }
            DamageTarget::Unit { instance: defender }
        }
        DamageTarget::Hero { player } => DamageTarget::Hero { player: *player },
    };
    // R446: nor a carried Unit's, which neither attacks nor is attacked.
    if carried_out_of_combat(sink.state, &attacker) {
        return;
    }
    if let DamageTarget::Unit { instance } = &target
        && carried_out_of_combat(sink.state, instance)
    {
        return;
    }
    // R173: R53 waives position, sickness and Taunt, never sides; a non-enemy target is passed over, as R96
    // passes one gone.
    if !allies && !is_enemy_of(&attacker, &target) {
        return;
    }
    // B5 E35: nor the unit restrictions, passed over the same way.
    if crate::restrictions::attack_restriction(sink.state, &attacker, &target).is_err() {
        return;
    }

    // R1202: a forced attack Windfast would make, its substitute makes instead.
    let since = crate::stays::exit_mark(sink.state);
    let (attacker, instead_of, bounce) = match crate::attack_summon::replace_attacker(sink, &attacker) {
        crate::attack_summon::Replaced::By(unit) => {
            let bounce = crate::scripts::flags_of(sink.state, &attacker).bounce_attacker == Some(true);
            // R1202, R1849005: the substitute faces §4.2 step 2 before a Prime's joiners, so `prime_combat`
            // resumes checked combat.
            if substitute_barred(sink, &unit, &target, bounce, since) {
                return;
            }
            (*unit, Some(attacker.id.clone()), bounce)
        }
        crate::attack_summon::Replaced::No => (attacker, None, false),
    };

    // R1203: the Prime's joiners attack first, then its own combat.
    if crate::scripts::flags_of(sink.state, &attacker).attack_joiners == Some(true) {
        match crate::attack_summon::joiners_first(sink, &attacker, &target, since) {
            crate::attack_summon::JoinOutcome::Paused => {
                crate::attack_summon::owe_combat(
                    sink,
                    &crate::attack_summon::OwedAttackSummon {
                        attacker_id: attacker.id.clone(),
                        target_id: crate::reduce::attack_target_id(&target),
                        forced: true,
                        bounce,
                        declared: None,
                        instead_of: instead_of.clone(),
                        since,
                    },
                );
                return;
            }
            crate::attack_summon::JoinOutcome::Fight => {}
        }
    }

    force_attack_instead(sink, &attacker, &target, instead_of.as_deref());
    if bounce {
        crate::attack_summon::bounce_after(sink, &attacker.id, since);
    }
}

/// R1202: a forced attack past the replacement, declared with `instead_of`, then its combat and state check.
/// R7167000: it happens, so it spends an attack, Windfast's for its substitute (R1202).
pub(crate) fn force_attack_instead(
    sink: &mut EngineSink<'_>,
    attacker: &CardInstance,
    target: &AttackTarget,
    instead_of: Option<&str>,
) {
    let spender = match instead_of {
        Some(id) => find_instance(sink.state, id).cloned(),
        None => Some(attacker.clone()),
    };
    if let Some(spender) = spender {
        // R5646000: for the fuzz monitor's I2.
        #[cfg(feature = "testkit")]
        crate::testkit::seams::record_attack_allowance(sink, &spender);
        spend_attack(sink.state, &spender, true);
    }
    sink.events.push(GameEvent::AttackDeclared {
        attacker_id: attacker.id.clone(),
        target_id: crate::reduce::attack_target_id(target),
        forced: true,
        instead_of: instead_of.map(str::to_string),
    });
    // R8517000
    let declared_at = sink.events.len() - 1;
    crate::causes::declared(sink, declared_at);

    forced_combat(sink, attacker, target);
}

/// A forced attack's combat and check (R53) after "When this attacks" (R2285000), while both act on their
/// starting stays (R174). A question in the hook owes the rest (R113), a run's behind it.
fn forced_combat(sink: &mut EngineSink<'_>, attacker: &CardInstance, target: &AttackTarget) {
    run_ally_attacks(sink, &attacker.id, &crate::reduce::attack_target_id(target), true);
    if !has_when_attacks(sink.state, attacker) {
        fight(sink, attacker, target, true, None);
        return;
    }
    let owed = OwedWhenAttacks {
        attacker_id: attacker.id.clone(),
        target_id: crate::reduce::attack_target_id(target),
        declared: None,
        since: crate::stays::exit_mark(sink.state),
        stage: None,
        on_ally: (!is_enemy_of(attacker, target)).then_some(true),
    };
    if let Some(owed) = answer_when_attacks(sink, &owed, None) {
        fight_forced_after(sink, &owed);
    }
}

/// R2285000: a forced attack's combat once its attacker's hook has run.
fn fight_forced_after(sink: &mut EngineSink<'_>, owed: &OwedWhenAttacks) {
    let attacker = find_instance(sink.state, &owed.attacker_id).cloned();
    let target = attack_target_of(sink.state, &owed.target_id);
    let (Some(attacker), Some(target)) = (attacker, target) else {
        return;
    };
    if !is_active_on_field(sink.state, &attacker)
        || crate::stays::left_field_after(sink.state, owed.since, &attacker.id)
        || !target_acts_since(sink.state, &target, owed.since)
        // R9663011: a target the hook stole is no enemy to attack (R173).
        || (owed.on_ally != Some(true) && !is_enemy_of(&attacker, &target))
    {
        return;
    }
    fight(sink, &attacker, &target, true, None);
}

/// §4.2 step 2: an attack is made on an enemy unit or the enemy hero, forced or not (R173).
pub(crate) fn is_enemy_of(attacker: &CardInstance, target: &AttackTarget) -> bool {
    let enemy = opponent_of(attacker.controller);
    match target {
        DamageTarget::Hero { player } => *player == enemy,
        DamageTarget::Unit { instance } => instance.controller == enemy,
    }
}

/// R53: the units attack the target one at a time in lane order, each with its own check, until it leaves;
/// R174 counts a returned target (R83) as gone, and R96 passes over a returned attacker. `since: None` is
/// now.
pub fn force_attacks_on(
    sink: &mut EngineSink<'_>,
    attackers: &[CardInstance],
    target: &AttackTarget,
    since: Option<u32>,
) {
    // R5432000: the events are the game's, in the fuzz monitor's run record (R4508002).
    let frame = crate::causes::open_game(sink, crate::causes::Step::Combat);
    #[cfg(feature = "testkit")]
    let run_from = crate::testkit::seams::open_span(sink);
    force_attacks_on_now(sink, attackers, target, since);
    #[cfg(feature = "testkit")]
    crate::testkit::seams::close_game_span(sink, run_from, crate::testkit::seams::GameStep::Combat);
    crate::causes::close(sink, frame);
}

fn force_attacks_on_now(
    sink: &mut EngineSink<'_>,
    attackers: &[CardInstance],
    target: &AttackTarget,
    since: Option<u32>,
) {
    let since = since.unwrap_or_else(|| crate::stays::exit_mark(sink.state));
    for (at, attacker) in attackers.iter().enumerate() {
        if sink.state.result.is_some() {
            return;
        }
        if let DamageTarget::Unit { instance } = target {
            if !active_now(sink.state, &instance.id) {
                return;
            }
            if crate::stays::left_field_after(sink.state, since, &instance.id) {
                return;
            }
        }
        // R53, R113: the last check (R59) collected a Death that asks; the attackers still to come are owed.
        if is_paused(sink) {
            owe_forced_run(sink, &attackers[at..], target, since);
            return;
        }
        if crate::stays::left_field_after(sink.state, since, &attacker.id) {
            continue;
        }
        force_attack(sink, attacker, target);
    }
}

/// R113: the `resume.hook` of a forced run a Death's prompt stopped, held by id (R44).
pub const FORCED_RUN_WORK: &str = "@forcedRun";

/// Park the rest of a run with its starting mark, so the answer's departures count too (R174).
fn owe_forced_run(sink: &mut EngineSink<'_>, rest: &[CardInstance], target: &AttackTarget, since: u32) {
    if sink.state.result.is_some() {
        return;
    }
    if let DamageTarget::Unit { instance } = target
        && crate::stays::left_field_after(sink.state, since, &instance.id)
    {
        return;
    }
    let attackers: Vec<String> = rest
        .iter()
        .filter(|unit| !crate::stays::left_field_after(sink.state, since, &unit.id))
        .map(|unit| unit.id.clone())
        .collect();
    if attackers.is_empty() {
        return;
    }
    let owed_target = match target {
        DamageTarget::Unit { instance } => json!({ "unit": instance.id }),
        DamageTarget::Hero { player } => json!({ "hero": player }),
    };
    let owed = json!({ "attackers": attackers, "target": owed_target, "since": since });
    let mut data = IndexMap::new();
    data.insert("run".to_string(), owed);
    owe(sink, engine_resume(FORCED_RUN_WORK, "run", data));
}

/// `work.rs`'s handler for a stopped forced run, resumed where it stopped (R53).
pub fn run_owed_forced_run(sink: &mut EngineSink<'_>, item: &WorkItem) {
    let Some(owed) = item.resume.data.get("run").and_then(Value::as_object) else {
        return;
    };
    let Some(ids) = owed.get("attackers").and_then(Value::as_array) else {
        return;
    };
    let Some(owed_target) = owed.get("target").and_then(Value::as_object) else {
        return;
    };
    let target = if let Some(unit) = owed_target.get("unit") {
        let Some(instance) = unit.as_str().and_then(|id| find_instance(sink.state, id)) else {
            return;
        };
        DamageTarget::Unit {
            instance: instance.clone(),
        }
    } else {
        let Some(player) = owed_target
            .get("hero")
            .and_then(|hero| serde_json::from_value::<PlayerId>(hero.clone()).ok())
        else {
            return;
        };
        DamageTarget::Hero { player }
    };
    let attackers: Vec<CardInstance> = ids
        .iter()
        .filter_map(|id| id.as_str().and_then(|id| find_instance(sink.state, id)).cloned())
        .collect();
    let since = owed
        .get("since")
        .and_then(Value::as_u64)
        .map(|since| since as u32);
    force_attacks_on(sink, &attackers, &target, since);
}

// B5 E35: forced attacks on "a random enemy" and on the unit's own hero

/// B5 E35: enemy units in lane order, then the hero for "an enemy"; R53 waives Taunt, but restrictions and
/// R446 narrow it.
pub fn random_attack_targets(
    state: &GameState,
    attacker: &CardInstance,
    among: AttackAmong,
) -> Vec<AttackTarget> {
    if carried_out_of_combat(state, attacker) {
        return Vec::new();
    }
    let enemy = opponent_of(attacker.controller);
    let mut candidates: Vec<AttackTarget> = crate::zones::active_units_of(state, enemy)
        .into_iter()
        .filter(|instance| !carried_out_of_combat(state, instance))
        .cloned()
        .map(|instance| DamageTarget::Unit { instance })
        .collect();
    if among == AttackAmong::Enemies {
        candidates.push(DamageTarget::Hero { player: enemy });
    }
    candidates
        .into_iter()
        .filter(|target| crate::restrictions::attack_restriction(state, attacker, target).is_ok())
        .collect()
}

/// B5 E35: `times` forced attacks (R53) on targets drawn from the match rng (Classic #78, Classic+ #19.2),
/// each with its own check, until the attacker leaves or has no target. A Death that asks owes the rest
/// (R113).
pub fn force_attacks_random(
    sink: &mut EngineSink<'_>,
    attacker: &CardInstance,
    among: AttackAmong,
    times: i32,
    since: Option<u32>,
) {
    // R5432000: the events are the game's, in the fuzz monitor's run record (R4508002).
    let frame = crate::causes::open_game(sink, crate::causes::Step::Combat);
    #[cfg(feature = "testkit")]
    let run_from = crate::testkit::seams::open_span(sink);
    force_attacks_random_now(sink, attacker, among, times, since);
    #[cfg(feature = "testkit")]
    crate::testkit::seams::close_game_span(sink, run_from, crate::testkit::seams::GameStep::Combat);
    crate::causes::close(sink, frame);
}

fn force_attacks_random_now(
    sink: &mut EngineSink<'_>,
    attacker: &CardInstance,
    among: AttackAmong,
    times: i32,
    since: Option<u32>,
) {
    let since = since.unwrap_or_else(|| crate::stays::exit_mark(sink.state));
    let mut made = 0;
    while made < times {
        if sink.state.result.is_some() {
            return;
        }
        let Some(live) = live_card(sink.state, attacker) else {
            return;
        };
        if !is_active_on_field(sink.state, &live)
            || crate::stays::left_field_after(sink.state, since, &live.id)
        {
            return;
        }
        if is_paused(sink) {
            owe_forced_random(sink, &live.id, among, times - made, since);
            return;
        }
        let targets = random_attack_targets(sink.state, &live, among);
        let Some(target) = sink.rng.pick(&targets).cloned() else {
            return;
        };
        force_attack(sink, &live, &target);
        made += 1;
    }
}

/// R113: the `resume.hook` of a random forced run a Death's question stopped.
pub const FORCED_RANDOM_WORK: &str = "@forcedRandom";

fn owe_forced_random(sink: &mut EngineSink<'_>, attacker: &str, among: AttackAmong, left: i32, since: u32) {
    if left <= 0 || sink.state.result.is_some() {
        return;
    }
    let owed = json!({ "attacker": attacker, "among": among, "left": left, "since": since });
    let mut data = IndexMap::new();
    data.insert("run".to_string(), owed);
    owe(sink, engine_resume(FORCED_RANDOM_WORK, "run", data));
}

/// `work.rs`'s handler for a stopped random forced run.
pub fn run_owed_forced_random(sink: &mut EngineSink<'_>, item: &WorkItem) {
    let Some(owed) = item.resume.data.get("run").and_then(Value::as_object) else {
        return;
    };
    let Some(attacker) = owed.get("attacker").and_then(Value::as_str) else {
        return;
    };
    let Some(left) = owed.get("left").and_then(Value::as_i64) else {
        return;
    };
    let Some(since) = owed.get("since").and_then(Value::as_u64) else {
        return;
    };
    let among = match owed.get("among").and_then(Value::as_str) {
        Some("enemies") => AttackAmong::Enemies,
        Some("enemyUnits") => AttackAmong::EnemyUnits,
        _ => return,
    };
    let Some(attacker) = find_instance(sink.state, attacker).cloned() else {
        return;
    };
    force_attacks_random(sink, &attacker, among, left as i32, Some(since as u32));
}

/// B5 E35: a forced attack on its OWN hero (Classic+ #19.5), excepting R173 under R53; no strike back (§4.3),
/// restrictions hold.
pub fn force_attack_own_hero(sink: &mut EngineSink<'_>, attacker: &CardInstance) {
    // R5432000: the events are the game's, in the fuzz monitor's run record (R4508002).
    let frame = crate::causes::open_game(sink, crate::causes::Step::Combat);
    #[cfg(feature = "testkit")]
    let run_from = crate::testkit::seams::open_span(sink);
    force_attack_own_hero_now(sink, attacker);
    #[cfg(feature = "testkit")]
    crate::testkit::seams::close_game_span(sink, run_from, crate::testkit::seams::GameStep::Combat);
    crate::causes::close(sink, frame);
}

fn force_attack_own_hero_now(sink: &mut EngineSink<'_>, attacker: &CardInstance) {
    if sink.state.result.is_some() {
        return;
    }
    let Some(attacker) = live_card(sink.state, attacker) else {
        return;
    };
    if !is_active_on_field(sink.state, &attacker) {
        return;
    }
    let target: AttackTarget = DamageTarget::Hero {
        player: attacker.controller,
    };
    if crate::restrictions::attack_restriction(sink.state, &attacker, &target).is_err() {
        return;
    }
    force_attack_instead(sink, &attacker, &target, None);
}

// R1848005: the melee, Units attacking each other until one is left

/// R1848005 (Stinkyscape #120): up to `attacks` forced attacks (R53) between pairs drawn from the match rng
/// among acting Units (none beneath a Stack, R13, nor carried, R446), never a hero, each with its own check;
/// a question owes the rest (R113).
pub fn run_melee(sink: &mut EngineSink<'_>, attacks: i32) {
    // R5432000: the events are the game's, in the fuzz monitor's run record (R4508002).
    let frame = crate::causes::open_game(sink, crate::causes::Step::Combat);
    #[cfg(feature = "testkit")]
    let run_from = crate::testkit::seams::open_span(sink);
    run_melee_now(sink, attacks);
    #[cfg(feature = "testkit")]
    crate::testkit::seams::close_game_span(sink, run_from, crate::testkit::seams::GameStep::Combat);
    crate::causes::close(sink, frame);
}

fn run_melee_now(sink: &mut EngineSink<'_>, attacks: i32) {
    let mut left = attacks;
    while left > 0 {
        if sink.state.result.is_some() {
            return;
        }
        if is_paused(sink) {
            owe_melee(sink, left);
            return;
        }
        let Some((attacker, target)) = melee_pair(sink) else {
            return;
        };
        force_attack_with(sink, &attacker, &target, true);
        left -= 1;
    }
}

/// R1848005: an attacker drawn among those with a target, then its target; two draws per attack, none without
/// a pair.
fn melee_pair(sink: &mut EngineSink<'_>) -> Option<(CardInstance, AttackTarget)> {
    let pairs: Vec<(CardInstance, Vec<AttackTarget>)> = {
        let state = &*sink.state;
        let first = state.active;
        let fighters: Vec<CardInstance> = crate::zones::active_units_of(state, first)
            .into_iter()
            .chain(crate::zones::active_units_of(state, opponent_of(first)))
            .filter(|unit| !carried_out_of_combat(state, unit))
            .cloned()
            .collect();
        if fighters.len() <= 1 {
            return None;
        }
        fighters
            .iter()
            .filter_map(|attacker| {
                let targets: Vec<AttackTarget> = fighters
                    .iter()
                    .filter(|other| other.id != attacker.id)
                    .map(|other| DamageTarget::Unit {
                        instance: other.clone(),
                    })
                    .filter(|target| crate::restrictions::attack_restriction(state, attacker, target).is_ok())
                    .collect();
                (!targets.is_empty()).then(|| (attacker.clone(), targets))
            })
            .collect()
    };
    let (attacker, targets) = sink.rng.pick(&pairs)?.clone();
    let target = sink.rng.pick(&targets)?.clone();
    Some((attacker, target))
}

/// R113: the `resume.hook` of a melee a question stopped.
pub const MELEE_WORK: &str = "@melee";

/// (`{ left }`: the attacks the melee may still make.)
fn owe_melee(sink: &mut EngineSink<'_>, left: i32) {
    if left <= 0 || sink.state.result.is_some() {
        return;
    }
    let mut data = IndexMap::new();
    data.insert("left".to_string(), json!(left));
    owe(sink, engine_resume(MELEE_WORK, "run", data));
}

/// `work.rs`'s handler for a stopped melee, with the attacks it has left.
pub fn run_owed_melee(sink: &mut EngineSink<'_>, item: &WorkItem) {
    let Some(left) = item.resume.data.get("left").and_then(Value::as_i64) else {
        return;
    };
    run_melee(sink, left as i32);
}

// "When this attacks": `whenAttacks`, before any damage (R2285000)

/// R113: the `resume.hook` of a `whenAttacks` owed before combat (its rest, or its check), then the attack's
/// rest.
pub const WHEN_ATTACKS_WORK: &str = "@whenAttacks";

/// `ctx.data` for a `whenAttacks` hook: the target (unit id or `hero-<player>`) and whether forced (R53).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WhenAttacksFacts {
    pub target_id: String,
    pub forced: bool,
}

/// The facts a `whenAttacks` hook was handed, or `None` outside one.
pub fn when_attacks_of(ctx: &crate::script::EffectContext<'_>) -> Option<WhenAttacksFacts> {
    let data = &ctx.data;
    let target_id = data.get("targetId")?.as_str()?.to_string();
    let forced = data.get("forced")?.as_bool()?;
    Some(WhenAttacksFacts { target_id, forced })
}

/// An owed `@whenAttacks`: the declaration, or a forced attack's (`declared: None`) ids and starting stays
/// (R44).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
struct OwedWhenAttacks {
    attacker_id: String,
    target_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    declared: Option<DeclaredAttack>,
    since: u32,
    /// How far it got: `None` mid-hook, `"check"` with only its check owed, `"attack"` with only the
    /// attack's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    stage: Option<String>,
    /// R9663011: a forced attack aimed at an ally from the start (R5238012). Only `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    on_ally: Option<bool>,
}

const WHEN_ATTACKS_KEY: &str = "whenAttacks";
const CHECK_STAGE: &str = "check";
const ATTACK_STAGE: &str = "attack";

impl OwedHook for OwedWhenAttacks {
    const WORK: &'static str = WHEN_ATTACKS_WORK;
    const KEY: &'static str = WHEN_ATTACKS_KEY;
    const MARK: HookKind = HookKind::WhenAttacks;
}

fn has_when_attacks(state: &GameState, card: &CardInstance) -> bool {
    crate::scripts::script_of(state, card).when_attacks.is_some()
}

/// R2285000: the hook (from `paused` if split), then its check (R59). Returns the attack to go on with,
/// retargeted after a Transform (R2285002); `None` when the game ended or a question stopped it (R113).
fn answer_when_attacks(
    sink: &mut EngineSink<'_>,
    owed: &OwedWhenAttacks,
    paused: Option<PausedStep>,
) -> Option<OwedWhenAttacks> {
    if sink.state.result.is_some() {
        return None;
    }
    match owed.stage.as_deref() {
        Some(ATTACK_STAGE) => return Some(owed.clone()),
        Some(CHECK_STAGE) => return check_after_when_attacks(sink, owed),
        _ => {}
    }
    let card = find_instance(sink.state, &owed.attacker_id)
        .filter(|card| paused.is_some() || stands_to_attack(sink.state, card))
        .cloned();
    let hook = card
        .as_ref()
        .and_then(|card| crate::scripts::script_of(sink.state, card).when_attacks.clone());
    let (Some(card), Some(hook)) = (card, hook) else {
        return Some(owed.clone());
    };
    let from = sink.events.len();
    let mut data: IndexMap<String, Value> = IndexMap::new();
    data.insert("targetId".to_string(), json!(owed.target_id));
    data.insert("forced".to_string(), json!(owed.declared.is_none()));
    let status = run_engine_hook(sink, hook, &card, card.controller, owed, data, paused);
    let mut followed = retargeted(owed, &followed_target(sink, &owed.target_id, from));
    match status {
        crate::prompts::ListStatus::Done => check_after_when_attacks(sink, &followed),
        // Asked: the check waits for the answer.
        crate::prompts::ListStatus::Asked => {
            followed.stage = Some(CHECK_STAGE.to_string());
            owe_engine_hook(sink, &followed);
            None
        }
        // Parked: the hook's rest is on `state.work`, with the transformed target.
        crate::prompts::ListStatus::Parked => {
            if followed.target_id != owed.target_id {
                repark_retargeted(sink, owed, &followed);
            }
            None
        }
        crate::prompts::ListStatus::Over => None,
    }
}

/// The check after the hook (R59); a Death's question owes the rest.
fn check_after_when_attacks(sink: &mut EngineSink<'_>, owed: &OwedWhenAttacks) -> Option<OwedWhenAttacks> {
    crate::state_check::state_check(sink);
    if is_paused(sink) {
        if sink.state.result.is_none() {
            let mut rest = owed.clone();
            rest.stage = Some(ATTACK_STAGE.to_string());
            owe_engine_hook(sink, &rest);
        }
        return None;
    }
    Some(owed.clone())
}

/// R2285002: the Unit the target became, following each `transformed` since `from` (§6.3).
fn followed_target(sink: &EngineSink<'_>, target_id: &str, from: usize) -> String {
    let mut id = target_id.to_string();
    for event in sink.events.get(from..).unwrap_or(&[]) {
        if let GameEvent::Transformed {
            instance_id,
            new_instance_id,
            ..
        } = event
            && *instance_id == id
        {
            id = new_instance_id.clone();
        }
    }
    id
}

fn retargeted(owed: &OwedWhenAttacks, target_id: &str) -> OwedWhenAttacks {
    let mut owed = owed.clone();
    if let Some(open) = owed.declared.as_mut() {
        open.target_id = target_id.to_string();
    }
    owed.target_id = target_id.to_string();
    owed
}

/// R2285002: re-park a mid-hook item against the target's new instance.
fn repark_retargeted(sink: &mut EngineSink<'_>, was: &OwedWhenAttacks, now: &OwedWhenAttacks) {
    let parked = sink.state.work.iter_mut().find(|item| {
        item.resume.hook == WHEN_ATTACKS_WORK
            && owed_of::<OwedWhenAttacks>(&item.resume.data).is_some_and(|owed| owed == *was)
    });
    if let Some(item) = parked {
        item.resume
            .data
            .insert(WHEN_ATTACKS_KEY.to_string(), to_json(now));
    }
}

/// `work.rs`'s handler: the hook, rest or check where it paused, then the attack's rest (R113).
pub fn run_owed_when_attacks(sink: &mut EngineSink<'_>, item: &WorkItem) {
    let Some(owed) = owed_of::<OwedWhenAttacks>(&item.resume.data) else {
        return;
    };
    let Some(owed) = answer_when_attacks(sink, &owed, paused_of(&item.resume.data)) else {
        return;
    };
    match owed.declared {
        Some(open) => {
            let since = open
                .exits_from
                .unwrap_or_else(|| crate::stays::exit_mark(sink.state));
            let bounce = open.bounce_after == Some(true);
            defend_and_fight(sink, open, since, bounce);
        }
        None => fight_forced_after(sink, &owed),
    }
}

// "After this attacks": `afterAttack`, once the combat's check has closed

/// R113: the `resume.hook` of an `afterAttack` owed behind its combat's check, or its rest after its
/// question.
pub const AFTER_ATTACK_WORK: &str = "@afterAttack";

/// `ctx.data` for an `afterAttack` hook: the target, the attacker's kills (R42, Cleave's too), whether it
/// still stands (false only for "Whenever this attacks", R2396000; R2285001), and `forced` (R53).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AfterAttackFacts {
    pub target_id: String,
    pub destroyed_ids: Vec<String>,
    pub survived: bool,
    pub forced: bool,
}

/// The facts an `afterAttack` hook was handed.
pub fn after_attack_of(ctx: &crate::script::EffectContext<'_>) -> Option<AfterAttackFacts> {
    let data = &ctx.data;
    let target_id = data.get("targetId")?.as_str()?.to_string();
    let destroyed_ids = data.get("destroyedIds")?.as_array()?;
    let survived = data.get("survived")?.as_bool()?;
    let forced = data.get("forced")?.as_bool()?;
    Some(AfterAttackFacts {
        target_id,
        destroyed_ids: destroyed_ids
            .iter()
            .filter_map(|id| id.as_str().map(str::to_string))
            .collect(),
        survived,
        forced,
    })
}

/// What an owed `afterAttack` carries: the facts and the attacker as it fought.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
struct OwedAfterAttack {
    attacker_id: String,
    /// The attacker before its combat's closing check (R78, R89).
    snapshot: CardInstance,
    target_id: String,
    destroyed_ids: Vec<String>,
    forced: bool,
    /// Departures before that check, to tell a survivor from a Reborn body (R174).
    since: u32,
    /// Judged once, as the hook first runs, when the check has closed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    survived: Option<bool>,
    /// R3543003: whether Frenzy answers, judged once with survived.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    frenzy: Option<bool>,
    /// Only its check is owed. Only ever `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    check_only: Option<bool>,
}

const AFTER_ATTACK_KEY: &str = "attack";

impl OwedHook for OwedAfterAttack {
    const WORK: &'static str = AFTER_ATTACK_WORK;
    const KEY: &'static str = AFTER_ATTACK_KEY;
    const MARK: HookKind = HookKind::AfterAttack;
}

/// R113: the `resume.hook` of a combat's Radiant copies (MD-D20, R1123) a Death's question stopped.
pub const COMBAT_COPIES_WORK: &str = "@combatCopies";

/// What an owed `@combatCopies` carries.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
struct OwedCombatCopies {
    player: PlayerId,
    copies: Vec<DeadCopy>,
}

const COMBAT_COPIES_KEY: &str = "copies";

/// MD-D20, R1123: copies owed `player`, one per `Destroyed` since `from` by a combatant, none for a Death
/// hook's.
fn combat_copies(
    sink: &EngineSink<'_>,
    attacker_id: &str,
    target: &AttackTarget,
    from: usize,
) -> Vec<DeadCopy> {
    let target_id = match target {
        DamageTarget::Unit { instance } => Some(instance.id.as_str()),
        DamageTarget::Hero { .. } => None,
    };
    sink.events
        .get(from.min(sink.events.len())..)
        .unwrap_or(&[])
        .iter()
        .filter_map(|event| match event {
            GameEvent::Destroyed {
                killer_id: Some(killer),
                ..
            } if killer == attacker_id || target_id == Some(killer.as_str()) => DeadCopy::of_event(event),
            _ => None,
        })
        .collect()
}

/// MD-D20, R1123: summon the copies left to right (R64) as room allows: fresh, no Cry, sick (R409, R8817000).
fn apply_combat_copies(sink: &mut EngineSink<'_>, player: PlayerId, copies: &[DeadCopy]) {
    use crate::effects::summon::{SummonArgs, summon};
    use crate::effects::targets::PlayerSpec;
    for copy in copies {
        let mut ctx = crate::resolve::make_context(
            sink,
            None,
            crate::resolve::HookOptions {
                controller: Some(player),
                ..crate::resolve::HookOptions::default()
            },
        );
        let effect = summon(SummonArgs {
            player: Some(PlayerSpec::SelfSide),
            ..copy.summon_args()
        });
        (effect.apply)(&mut ctx);
    }
}

fn owe_combat_copies(sink: &mut EngineSink<'_>, player: PlayerId, copies: &[DeadCopy]) {
    let owed = OwedCombatCopies {
        player,
        copies: copies.to_vec(),
    };
    let mut data = IndexMap::new();
    data.insert(COMBAT_COPIES_KEY.to_string(), to_json(&owed));
    owe(sink, engine_resume(COMBAT_COPIES_WORK, "copies", data));
}

/// `work.rs`'s handler for owed Radiant copies (R113).
pub fn run_owed_combat_copies(sink: &mut EngineSink<'_>, item: &WorkItem) {
    let Some(raw) = item.resume.data.get(COMBAT_COPIES_KEY) else {
        return;
    };
    let Ok(owed) = serde_json::from_value::<OwedCombatCopies>(raw.clone()) else {
        return;
    };
    if owed.copies.is_empty() || sink.state.result.is_some() {
        return;
    }
    apply_combat_copies(sink, owed.player, &owed.copies);
}

/// The check closing a combat (§4.2 step 5, §4.3 step 3, R53), then `afterAttack` (Classic+ #73.1) for an
/// attacker still on its stay (R2285001) or any "Whenever this attacks" (Core #32, R2396000); not for a
/// called-off attack (R44, R220). A check follows the hook (R59); a question owes the rest (R113).
///
/// MD-D20, R1123: `copies_for`'s copies follow the check. R4591003: one event window, so `afterAttacked` sums
/// the hits.
fn fight(
    sink: &mut EngineSink<'_>,
    attacker: &CardInstance,
    target: &AttackTarget,
    forced: bool,
    copies_for: Option<PlayerId>,
) {
    let fought_from = sink.events.len();
    burn_stacked_attacked(sink, target);
    resolve_combat(sink, attacker, target);
    // R5865217: a rank fight (R7771002) or a First Strike defender can end it before the attacker strikes.
    if !forced {
        crate::items::drop_attack_rider(sink.state, &attacker.id);
    }
    close_combat(sink, attacker, target, forced, copies_for, fought_from);
}

/// R7770004 (VG #151.1 Goo Puddle): a Unit attacked while it tops a pile gets the Burn each card beneath it
/// with `stacked_attacked_burn` gives (`burn` declared), before the combat's first blow.
fn burn_stacked_attacked(sink: &mut EngineSink<'_>, target: &AttackTarget) {
    let DamageTarget::Unit { instance } = target else {
        return;
    };
    let Some(live) = live_card(sink.state, instance) else {
        return;
    };
    let Some(slot) = crate::zones::slot_of(sink.state, &live) else {
        return;
    };
    let burns: Vec<i32> = crate::zones::beneath_at(sink.state, slot)
        .iter()
        .filter_map(|base| {
            crate::scripts::flags_of(sink.state, base)
                .stacked_attacked_burn
                .map(|n| crate::params::declared_or(sink.state, base, "burn", n))
        })
        .collect();
    for amount in burns {
        crate::afflictions::afflict(
            sink,
            &DamageTarget::Unit {
                instance: live.clone(),
            },
            crate::afflictions::Affliction::Burn,
            amount,
        );
    }
}

fn close_combat(
    sink: &mut EngineSink<'_>,
    attacker: &CardInstance,
    target: &AttackTarget,
    forced: bool,
    copies_for: Option<PlayerId>,
    fought_from: usize,
) {
    let snapshot = live_or(sink.state, attacker);
    // MD-C26: the defender before the check; a pure read (no rng), so replays hold.
    let defender_snapshot = match target {
        DamageTarget::Unit { instance } => Some(live_or(sink.state, instance)),
        DamageTarget::Hero { .. } => None,
    };
    let since = crate::stays::exit_mark(sink.state);
    let from = sink.events.len();
    crate::state_check::state_check(sink);
    if let Some(player) = copies_for {
        let copies = combat_copies(sink, &snapshot.id, target, from);
        if !copies.is_empty() {
            if is_paused(sink) {
                owe_combat_copies(sink, player, &copies);
            } else {
                apply_combat_copies(sink, player, &copies);
            }
        }
    }
    if sink.state.result.is_some() {
        return;
    }
    // R2199000: "after one of your Units attacks", read at the check, run after the combatants' hooks.
    let allies = OwedAllyAttack {
        attacker_id: snapshot.id.clone(),
        target_id: crate::reduce::attack_target_id(target),
        forced,
        since,
        holders: ally_attack_holders(sink.state, snapshot.controller),
        survived: None,
        destroyed_enemy: destroyed_an_enemy(sink, &snapshot, from).then_some(true),
        following: snapshot.memory.contains_key(FOLLOWING_KEY).then_some(true),
        target_gone: None,
        check_only: None,
    };
    combatant_hooks(
        sink,
        snapshot,
        defender_snapshot,
        target,
        forced,
        since,
        fought_from..from,
    );
    if !allies.holders.is_empty() && sink.state.result.is_none() {
        if is_paused(sink) {
            owe_engine_hook(sink, &allies);
        } else {
            answer_ally_attack(sink, allies, None);
        }
    }
}

/// R4591003 (IA #156): `Damage` in `window` on the defender after Armor; `None` if none, owing no new JSON
/// (D14).
fn damage_taken_in(sink: &EngineSink<'_>, defender_id: &str, window: &std::ops::Range<usize>) -> Option<i32> {
    let end = window.end.min(sink.events.len());
    let taken: i32 = sink.events[window.start.min(end)..end]
        .iter()
        .filter_map(|event| match event {
            GameEvent::Damage {
                target_id, amount, ..
            } if target_id == defender_id => Some(*amount),
            _ => None,
        })
        .sum();
    (taken > 0).then_some(taken)
}

/// MD-C26: `afterAttack`, then `afterAttacked`; `fought` spans the fight (R4591003) to the check.
fn combatant_hooks(
    sink: &mut EngineSink<'_>,
    snapshot: CardInstance,
    defender_snapshot: Option<CardInstance>,
    target: &AttackTarget,
    forced: bool,
    since: u32,
    fought: std::ops::Range<usize>,
) {
    let from = fought.end;
    let attacker_id = snapshot.id.clone();
    let hooked = crate::scripts::script_of(sink.state, &snapshot)
        .after_attack
        .is_some();
    // R3543003: a Frenzy Unit answers its combat as an `afterAttack` hook does, judged when it runs.
    if hooked || crate::layers::unit_has(sink.state, &snapshot, KeywordKind::Frenzy) {
        let destroyed_ids: Vec<String> = sink.events[from.min(sink.events.len())..]
            .iter()
            .filter_map(|event| match event {
                GameEvent::Destroyed {
                    instance_id,
                    killer_id: Some(killer),
                    ..
                } if *killer == snapshot.id => Some(instance_id.clone()),
                _ => None,
            })
            .collect();
        let owed = OwedAfterAttack {
            attacker_id: snapshot.id.clone(),
            target_id: crate::reduce::attack_target_id(target),
            snapshot,
            destroyed_ids,
            forced,
            since,
            survived: None,
            frenzy: None,
            check_only: None,
        };
        if is_paused(sink) {
            // R1026, R113: owed behind the check, the defender's owed after it.
            owe_engine_hook(sink, &owed);
        } else {
            run_after_attack(sink, &owed, None);
        }
    }
    // MD-C26: the defender's `afterAttacked`, once per combat (never a hero).
    if let Some(defender) = defender_snapshot
        && crate::scripts::script_of(sink.state, &defender)
            .after_attacked
            .is_some()
    {
        // R4591003: only in an Infinite Assault game (`recursion_log::kept`), so no other game's data moves
        // (D14).
        let damage_taken = crate::recursion_log::kept(sink.state)
            .then(|| damage_taken_in(sink, &defender.id, &fought))
            .flatten();
        let owed = OwedAfterAttacked {
            defender_id: defender.id.clone(),
            attacker_id,
            snapshot: defender,
            forced,
            since,
            defender_survived: None,
            attacker_survived: None,
            damage_taken,
            check_only: None,
        };
        if is_paused(sink) {
            owe_engine_hook(sink, &owed);
            return;
        }
        run_after_attacked(sink, &owed, None);
    }
}

/// The attacker's hook (from `paused` if split), then its check.
fn run_after_attack(sink: &mut EngineSink<'_>, owed: &OwedAfterAttack, paused: Option<PausedStep>) {
    let script = crate::scripts::script_of(sink.state, &owed.snapshot);
    let hook = script.after_attack.clone();
    if sink.state.result.is_some() {
        return;
    }
    let live = find_instance(sink.state, &owed.attacker_id).cloned();
    let survived = owed.survived.unwrap_or_else(|| {
        live.as_ref().is_some_and(|live| {
            stands_to_attack(sink.state, live)
                && !crate::stays::left_field_after(sink.state, owed.since, &live.id)
        })
    });
    // R3543003: judged once, as `survived` is, with its target among its kills.
    let frenzy = owed.frenzy.unwrap_or_else(|| {
        survived
            && owed.destroyed_ids.contains(&owed.target_id)
            && live
                .as_ref()
                .is_some_and(|live| crate::layers::unit_has(sink.state, live, KeywordKind::Frenzy))
    });
    if hook.is_none() && !frenzy {
        return;
    }
    // R5453000: Frenzy's step alone runs none of the card's text.
    let own_text = hook.is_some();
    // R2285001, R2396000: "After this attacks" needs a live attacker; "Whenever this attacks" runs once as
    // its snapshot.
    let self_card = match (live, survived) {
        (Some(live), true) => live,
        _ if script.after_attack_even_if_gone => owed.snapshot.clone(),
        _ => return,
    };
    let mut judged = OwedAfterAttack {
        survived: Some(survived),
        frenzy: Some(frenzy),
        ..owed.clone()
    };
    // `{ ...facts, ...(survived ? {} : { [SELF_KEY]: snapshot }) }`, in that key order.
    let mut data: IndexMap<String, Value> = IndexMap::new();
    data.insert("targetId".to_string(), json!(owed.target_id));
    data.insert("destroyedIds".to_string(), json!(owed.destroyed_ids));
    data.insert("survived".to_string(), json!(survived));
    data.insert("forced".to_string(), json!(owed.forced));
    if !survived {
        data.insert(crate::prompts::SELF_KEY.to_string(), to_json(&owed.snapshot));
    }
    // R426: its controller in that combat, though a Death took it since.
    let controller = owed.snapshot.controller;
    // R3543003: Frenzy's "may attack again" runs before the card's own text.
    let hook: Hook = std::sync::Arc::new(move |ctx: &mut crate::script::EffectContext<'_>| {
        let mut effects = Vec::new();
        if frenzy {
            effects.push(crate::effects::may_attack_again(
                crate::effects::MayAttackAgainArgs {
                    target: crate::effects::targets::TargetSpec::SelfCard,
                    keep_sick: Some(true),
                    lift_sick: None,
                },
            ));
        }
        if let Some(hook) = &hook {
            effects.extend(hook(ctx));
        }
        effects
    });
    let status = if own_text {
        run_engine_hook(sink, hook, &self_card, controller, &judged, data, paused)
    } else {
        run_engine_hook_unreported(sink, hook, &self_card, controller, &judged, data, paused)
    };
    match status {
        crate::prompts::ListStatus::Done => crate::state_check::state_check(sink),
        // Asked: the check waits for the answer.
        crate::prompts::ListStatus::Asked => {
            judged.check_only = Some(true);
            owe_engine_hook(sink, &judged);
        }
        _ => {}
    }
}

/// `work.rs`'s handler: the hook or rest, then the check (R113).
pub fn run_owed_after_attack(sink: &mut EngineSink<'_>, item: &WorkItem) {
    let Some(owed) = owed_of::<OwedAfterAttack>(&item.resume.data) else {
        return;
    };
    if owed.check_only == Some(true) {
        crate::state_check::state_check(sink);
        return;
    }
    run_after_attack(sink, &owed, paused_of(&item.resume.data));
}

// "After this is attacked": `afterAttacked` (Meditative #49.3, MD-C26, R1026)

/// R113: the `resume.hook` of an `afterAttacked` owed behind its combat's check, or its rest after its
/// question.
pub const AFTER_ATTACKED_WORK: &str = "@afterAttacked";

/// `ctx.data` for `afterAttacked`: attacker id, `forced` (R53), attacker survived, damage taken (R4591003);
/// after MD-C26's.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AfterAttackedFacts {
    pub attacker_id: String,
    pub forced: bool,
    pub attacker_survived: bool,
    pub damage_taken: i32,
}

/// The facts an `afterAttacked` hook was handed.
pub fn after_attacked_of(ctx: &crate::script::EffectContext<'_>) -> Option<AfterAttackedFacts> {
    let data = &ctx.data;
    let attacker_id = data.get("attackerId")?.as_str()?.to_string();
    let forced = data.get("forced")?.as_bool()?;
    let attacker_survived = data.get("attackerSurvived")?.as_bool()?;
    let damage_taken = data.get("damageTaken").and_then(Value::as_i64).unwrap_or(0) as i32;
    Some(AfterAttackedFacts {
        attacker_id,
        forced,
        attacker_survived,
        damage_taken,
    })
}

/// What an owed `afterAttacked` carries: the facts and the defender as it fought.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
struct OwedAfterAttacked {
    defender_id: String,
    /// The defender before the closing check (R78, R89): its self if it died.
    snapshot: CardInstance,
    attacker_id: String,
    forced: bool,
    /// Departures before that check, to tell a survivor from a Reborn body (R174).
    since: u32,
    /// Judged once, as the hook first runs, when the check has closed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    defender_survived: Option<bool>,
    /// Judged beside it: whether the attacker is still where it attacked from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    attacker_survived: Option<bool>,
    /// R4591003: damage taken, judged as the hook first runs; only above 0, so no new JSON (D14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    damage_taken: Option<i32>,
    /// Only its check is owed. Only ever `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    check_only: Option<bool>,
}

const AFTER_ATTACKED_KEY: &str = "attacked";

impl OwedHook for OwedAfterAttacked {
    const WORK: &'static str = AFTER_ATTACKED_WORK;
    const KEY: &'static str = AFTER_ATTACKED_KEY;
    const MARK: HookKind = HookKind::AfterAttacked;
}

/// Whether this card still stands on its stay since the check's mark.
fn fought_on(state: &GameState, since: u32, id: &str) -> bool {
    find_instance(state, id).is_some_and(|live| {
        is_active_on_field(state, live) && !crate::stays::left_field_after(state, since, &live.id)
    })
}

/// The defender's hook (from `paused` if split), then its check.
fn run_after_attacked(sink: &mut EngineSink<'_>, owed: &OwedAfterAttacked, paused: Option<PausedStep>) {
    let Some(hook) = crate::scripts::script_of(sink.state, &owed.snapshot)
        .after_attacked
        .clone()
    else {
        return;
    };
    if sink.state.result.is_some() {
        return;
    }
    let live = find_instance(sink.state, &owed.defender_id).cloned();
    let defender_survived = owed
        .defender_survived
        .unwrap_or_else(|| fought_on(sink.state, owed.since, &owed.defender_id));
    let attacker_survived = owed
        .attacker_survived
        .unwrap_or_else(|| fought_on(sink.state, owed.since, &owed.attacker_id));
    let mut judged = OwedAfterAttacked {
        defender_survived: Some(defender_survived),
        attacker_survived: Some(attacker_survived),
        ..owed.clone()
    };
    // A survivor is itself; a dead one its snapshot, read back by a continuation (`prompts::SELF_KEY`, R89).
    let self_card = match (&live, defender_survived) {
        (Some(live), true) => live.clone(),
        _ => owed.snapshot.clone(),
    };
    // The facts, then `SELF_KEY` for a defender that died, in that key order.
    let mut data: IndexMap<String, Value> = IndexMap::new();
    data.insert("attackerId".to_string(), json!(owed.attacker_id));
    data.insert("forced".to_string(), json!(owed.forced));
    data.insert("attackerSurvived".to_string(), json!(attacker_survived));
    if let Some(damage_taken) = owed.damage_taken {
        data.insert("damageTaken".to_string(), json!(damage_taken));
    }
    if !defender_survived {
        data.insert(crate::prompts::SELF_KEY.to_string(), to_json(&owed.snapshot));
    }
    // MD-C26: its controller in that combat, though a Death took it since.
    let controller = owed.snapshot.controller;
    let status = run_engine_hook(sink, hook, &self_card, controller, &judged, data, paused);
    match status {
        crate::prompts::ListStatus::Done => crate::state_check::state_check(sink),
        // Asked: the check waits for the answer.
        crate::prompts::ListStatus::Asked => {
            judged.check_only = Some(true);
            owe_engine_hook(sink, &judged);
        }
        _ => {}
    }
}

/// `work.rs`'s handler: the hook or rest, then the check (R113).
pub fn run_owed_after_attacked(sink: &mut EngineSink<'_>, item: &WorkItem) {
    let Some(owed) = owed_of::<OwedAfterAttacked>(&item.resume.data) else {
        return;
    };
    if owed.check_only == Some(true) {
        crate::state_check::state_check(sink);
        return;
    }
    run_after_attacked(sink, &owed, paused_of(&item.resume.data));
}

// "When one of your Units is attacked": `allyAttacked` (Stinkyscape #14, R1849008)

/// R113: the `resume.hook` of `allyAttacked` hooks a declared attack owes before its combat, and the combat.
pub const ALLY_ATTACKED_WORK: &str = "@allyAttacked";

/// `ctx.data` for an `allyAttacked` hook: the attacker's and attacked Unit's ids after the trap window.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AllyAttackedFacts {
    pub attacker_id: String,
    pub defender_id: String,
}

/// The facts an `allyAttacked` hook was handed.
pub fn ally_attacked_of(ctx: &crate::script::EffectContext<'_>) -> Option<AllyAttackedFacts> {
    let data = &ctx.data;
    let attacker_id = data.get("attackerId")?.as_str()?.to_string();
    let defender_id = data.get("defenderId")?.as_str()?.to_string();
    Some(AllyAttackedFacts {
        attacker_id,
        defender_id,
    })
}

/// An owed `@allyAttacked`'s declaration and the holders still to answer, in R68's order.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
struct OwedAllyAttacked {
    declared: DeclaredAttack,
    holders: Vec<String>,
    /// The first holder's hook is done; only its check is owed. Only ever `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    check_only: Option<bool>,
}

const ALLY_ATTACKED_KEY: &str = "allyAttacked";

impl OwedHook for OwedAllyAttacked {
    const WORK: &'static str = ALLY_ATTACKED_WORK;
    const KEY: &'static str = ALLY_ATTACKED_KEY;
    const MARK: HookKind = HookKind::AllyAttacked;
}

/// R7759004: the work an `allyAttacks` run is reported to the fuzz's I18 as (R5453000).
pub const ALLY_ATTACKS_WORK: &str = "@allyAttacks";

/// R7759004: each card acting on the attacker's side with an `allyAttacks` hook, in R68's order, run at once
/// with `whenAttacks`' facts and the attacker's id; nothing once the game has ended or the attacker is off
/// the field. Each run is reported to the fuzz's I18 as the other attack hooks are (R5453000), since the
/// forecast reads no hook.
fn run_ally_attacks(sink: &mut EngineSink<'_>, attacker_id: &str, target_id: &str, forced: bool) {
    let Some(attacker) = find_instance(sink.state, attacker_id).cloned() else {
        return;
    };
    let holders: Vec<CardInstance> = crate::damage::acting_texts_with(
        sink.state,
        attacker.controller,
        crate::texts::Feature::ally_attacks,
    )
    .into_iter()
    .filter(|card| {
        crate::scripts::script_of(sink.state, *card)
            .ally_attacks
            .is_some()
    })
    .cloned()
    .collect();
    for holder in holders {
        if sink.state.result.is_some()
            || !find_instance(sink.state, attacker_id).is_some_and(|card| stands_to_attack(sink.state, card))
        {
            return;
        }
        let Some(hook) = crate::scripts::script_of(sink.state, &holder)
            .ally_attacks
            .clone()
        else {
            continue;
        };
        #[cfg(feature = "testkit")]
        crate::testkit::seams::record_hook_run(
            sink,
            &holder.id,
            crate::testkit::seams::HookRunKind::AttackHook(ALLY_ATTACKS_WORK),
        );
        let mut data: IndexMap<String, Value> = IndexMap::new();
        data.insert("attackerId".to_string(), json!(attacker_id));
        data.insert("targetId".to_string(), json!(target_id));
        data.insert("forced".to_string(), json!(forced));
        let mut ctx = crate::resolve::make_context(
            sink,
            Some(&holder),
            crate::resolve::HookOptions {
                controller: Some(holder.controller),
                data: Some(data),
                ..crate::resolve::HookOptions::default()
            },
        );
        let effects = hook(&mut ctx);
        crate::resolve::apply_effects(&effects, &mut ctx);
    }
}

/// R7759004: the attacker an `allyAttacks` hook was handed, or `None` outside one.
pub fn ally_attacks_attacker(ctx: &crate::script::EffectContext<'_>) -> Option<String> {
    ctx.data.get("attackerId")?.as_str().map(str::to_string)
}

/// R1849008: cards acting on the attacked Unit's side with an `allyAttacked` hook, in R68's order; none for a
/// hero.
fn ally_attacked_holders(state: &GameState, open: &DeclaredAttack) -> Vec<String> {
    let Some(DamageTarget::Unit { instance }) = attack_target_of(state, &open.target_id) else {
        return Vec::new();
    };
    crate::damage::acting_texts_with(state, instance.controller, crate::texts::Feature::ally_attacked)
        .into_iter()
        .filter(|card| crate::scripts::script_of(state, *card).ally_attacked.is_some())
        .map(|card| card.id.clone())
        .collect()
}

/// R1849008: each holder's hook then check (R59), from `paused` if split, skipping non-acting holders and
/// stopping once the declaration falls (R220). False when the game ended or a question stopped it (R113).
fn answer_ally_attacked(
    sink: &mut EngineSink<'_>,
    mut owed: OwedAllyAttacked,
    mut paused: Option<PausedStep>,
) -> bool {
    if owed.check_only.take() == Some(true) && !owed.holders.is_empty() {
        owed.holders.remove(0);
        crate::state_check::state_check(sink);
        if is_paused(sink) {
            if sink.state.result.is_none() {
                owe_engine_hook(sink, &owed);
            }
            return false;
        }
    }
    while let Some(id) = owed.holders.first().cloned() {
        if sink.state.result.is_some() {
            return false;
        }
        // A split hook finishes regardless; a new one starts only while the attack stands.
        let resumed = paused.take();
        if resumed.is_none() && !declared_attack_stands(sink.state, &owed.declared) {
            return true;
        }
        let card = find_instance(sink.state, &id)
            .filter(|card| resumed.is_some() || is_active_on_field(sink.state, card))
            .cloned();
        let hook = card
            .as_ref()
            .and_then(|card| crate::scripts::script_of(sink.state, card).ally_attacked.clone());
        let (Some(card), Some(hook)) = (card, hook) else {
            owed.holders.remove(0);
            continue;
        };
        let mut data: IndexMap<String, Value> = IndexMap::new();
        data.insert("attackerId".to_string(), json!(owed.declared.attacker_id));
        data.insert("defenderId".to_string(), json!(owed.declared.target_id));
        let status = run_engine_hook(sink, hook, &card, card.controller, &owed, data, resumed);
        match status {
            crate::prompts::ListStatus::Done => {
                owed.holders.remove(0);
                crate::state_check::state_check(sink);
                if is_paused(sink) {
                    if sink.state.result.is_none() {
                        owe_engine_hook(sink, &owed);
                    }
                    return false;
                }
            }
            // Asked: the check waits for the answer.
            crate::prompts::ListStatus::Asked => {
                owed.check_only = Some(true);
                owe_engine_hook(sink, &owed);
                return false;
            }
            // Parked: the hook's rest is on `state.work` as this sequence's item.
            crate::prompts::ListStatus::Parked | crate::prompts::ListStatus::Over => return false,
        }
    }
    true
}

/// `work.rs`'s handler: the hooks still owed, then the combat (R113).
pub fn run_owed_ally_attacked(sink: &mut EngineSink<'_>, item: &WorkItem) {
    let Some(owed) = owed_of::<OwedAllyAttacked>(&item.resume.data) else {
        return;
    };
    let declared = owed.declared.clone();
    if !answer_ally_attacked(sink, owed, paused_of(&item.resume.data)) {
        return;
    }
    let since = declared
        .exits_from
        .unwrap_or_else(|| crate::stays::exit_mark(sink.state));
    let bounce = declared.bounce_after == Some(true);
    fight_declared(sink, declared, since, bounce);
}

// "After one of your Units attacks": `allyAttack` (Training Grounds #31, R2199000)

/// R113: the `resume.hook` of `allyAttack` hooks a combat owes after its check and combatants' hooks.
pub const ALLY_ATTACK_WORK: &str = "@allyAttack";

/// `ctx.data` for `allyAttack`: attacker id, target, `forced` (R53), whether it stands, and its kill
/// (R3951000).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AllyAttackFacts {
    pub attacker_id: String,
    pub target_id: String,
    pub forced: bool,
    pub survived: bool,
    /// R3951000: the check destroyed an opposing Unit, the attacker its killer (R42), by hit or Cleave.
    pub destroyed_enemy: bool,
    /// R9663052: the attack is one a "this attacks its target" line made (`effects::follow_attacks`).
    pub following: bool,
    /// R9663052, R174: the attacked Unit no longer stands where it was attacked; never a hero.
    pub target_gone: bool,
}

/// R9663052: the memory key of a Unit while the attacks of its "this attacks its target" line are made.
pub(crate) const FOLLOWING_KEY: &str = "@following";

/// The facts an `allyAttack` hook was handed.
pub fn ally_attack_of(ctx: &crate::script::EffectContext<'_>) -> Option<AllyAttackFacts> {
    let data = &ctx.data;
    Some(AllyAttackFacts {
        attacker_id: data.get("attackerId")?.as_str()?.to_string(),
        target_id: data.get("targetId")?.as_str()?.to_string(),
        forced: data.get("forced")?.as_bool()?,
        survived: data.get("survived")?.as_bool()?,
        destroyed_enemy: data.get(DESTROYED_ENEMY_KEY).and_then(Value::as_bool) == Some(true),
        following: data.get(FOLLOWING_FACT).and_then(Value::as_bool) == Some(true),
        target_gone: data.get(TARGET_GONE_FACT).and_then(Value::as_bool) == Some(true),
    })
}

/// R3951000: the key of `AllyAttackFacts::destroyed_enemy`, written only when true.
const DESTROYED_ENEMY_KEY: &str = "destroyedEnemy";

/// R9663052: the keys of `AllyAttackFacts::following` and `target_gone`, written only when true.
const FOLLOWING_FACT: &str = "following";
const TARGET_GONE_FACT: &str = "targetGone";

/// R3951000: an opposing Unit died since `from` with `attacker` its R42 killer.
fn destroyed_an_enemy(sink: &EngineSink<'_>, attacker: &CardInstance, from: usize) -> bool {
    sink.events
        .get(from.min(sink.events.len())..)
        .unwrap_or(&[])
        .iter()
        .any(|event| {
            matches!(event, GameEvent::Destroyed { controller, killer_id: Some(killer), .. }
                if *killer == attacker.id && *controller != attacker.controller)
        })
}

/// An owed `@allyAttack`'s facts and the holders still to answer, in R68's order.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
struct OwedAllyAttack {
    attacker_id: String,
    target_id: String,
    forced: bool,
    /// Departures before the check, to tell a survivor from a Reborn body (R174).
    since: u32,
    holders: Vec<String>,
    /// The first holder's `survived`, judged once so a pause re-reads it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    survived: Option<bool>,
    /// R3951000: read as the check ends. Only ever `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    destroyed_enemy: Option<bool>,
    /// R9663052: read as the combat ends, for an attacker the check destroys. Only ever `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    following: Option<bool>,
    /// R9663052: read as the first holder's hook starts, so a resumed one reads the same. Only ever `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    target_gone: Option<bool>,
    /// The first holder's hook is done; only its check is owed. Only ever `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    check_only: Option<bool>,
}

const ALLY_ATTACK_KEY: &str = "allyAttack";

impl OwedHook for OwedAllyAttack {
    const WORK: &'static str = ALLY_ATTACK_WORK;
    const KEY: &'static str = ALLY_ATTACK_KEY;
    const MARK: HookKind = HookKind::AllyAttack;
}

/// R2199000: cards acting on `player`'s side with an `allyAttack` hook, the attacker too, in R68's order;
/// R9983004: then those across that hear enemy attacks.
fn ally_attack_holders(state: &GameState, player: PlayerId) -> Vec<String> {
    let own = crate::damage::acting_texts_with(state, player, crate::texts::Feature::ally_attack);
    let across = crate::damage::acting_texts_with(
        state,
        opponent_of(player),
        crate::texts::Feature::hears_enemy_attacks,
    )
    .into_iter()
    .filter(|card| crate::scripts::flags_of(state, card).hears_enemy_attacks == Some(true));
    own.into_iter()
        .chain(across)
        .filter(|card| crate::scripts::script_of(state, *card).ally_attack.is_some())
        .map(|card| card.id.clone())
        .collect()
}

/// R2199000: each holder's hook then check (R59), from `paused` if split, skipping non-acting ones (R113).
fn answer_ally_attack(sink: &mut EngineSink<'_>, mut owed: OwedAllyAttack, mut paused: Option<PausedStep>) {
    if owed.check_only.take() == Some(true) && !owed.holders.is_empty() {
        owed.holders.remove(0);
        owed.survived = None;
        crate::state_check::state_check(sink);
        if is_paused(sink) {
            if sink.state.result.is_none() {
                owe_engine_hook(sink, &owed);
            }
            return;
        }
    }
    while let Some(id) = owed.holders.first().cloned() {
        if sink.state.result.is_some() {
            return;
        }
        let resumed = paused.take();
        let card = find_instance(sink.state, &id)
            .filter(|card| resumed.is_some() || is_active_on_field(sink.state, card))
            .cloned();
        let hook = card
            .as_ref()
            .and_then(|card| crate::scripts::script_of(sink.state, card).ally_attack.clone());
        let (Some(card), Some(hook)) = (card, hook) else {
            owed.holders.remove(0);
            owed.survived = None;
            continue;
        };
        let survived = *owed.survived.get_or_insert_with(|| {
            find_instance(sink.state, &owed.attacker_id).is_some_and(|live| {
                stands_to_attack(sink.state, live)
                    && !crate::stays::left_field_after(sink.state, owed.since, &live.id)
            })
        });
        let mut data: IndexMap<String, Value> = IndexMap::new();
        data.insert("attackerId".to_string(), json!(owed.attacker_id));
        data.insert("targetId".to_string(), json!(owed.target_id));
        data.insert("forced".to_string(), json!(owed.forced));
        data.insert("survived".to_string(), json!(survived));
        if owed.destroyed_enemy == Some(true) {
            data.insert(DESTROYED_ENEMY_KEY.to_string(), json!(true));
        }
        if owed.following == Some(true) {
            data.insert(FOLLOWING_FACT.to_string(), json!(true));
        }
        if resumed.is_none() {
            let gone = hero_seat_of(&owed.target_id).is_none()
                && !fought_on(sink.state, owed.since, &owed.target_id);
            owed.target_gone = gone.then_some(true);
        }
        if owed.target_gone == Some(true) {
            data.insert(TARGET_GONE_FACT.to_string(), json!(true));
        }
        let status = run_engine_hook(sink, hook, &card, card.controller, &owed, data, resumed);
        match status {
            crate::prompts::ListStatus::Done => {
                owed.holders.remove(0);
                owed.survived = None;
                crate::state_check::state_check(sink);
                if is_paused(sink) {
                    if sink.state.result.is_none() {
                        owe_engine_hook(sink, &owed);
                    }
                    return;
                }
            }
            // Asked: the check waits for the answer.
            crate::prompts::ListStatus::Asked => {
                owed.check_only = Some(true);
                owe_engine_hook(sink, &owed);
                return;
            }
            // Parked: the hook's rest is on `state.work` as this sequence's item.
            crate::prompts::ListStatus::Parked | crate::prompts::ListStatus::Over => return,
        }
    }
}

/// `work.rs`'s handler: the hooks still owed (R113).
pub fn run_owed_ally_attack(sink: &mut EngineSink<'_>, item: &WorkItem) {
    let Some(owed) = owed_of::<OwedAllyAttack>(&item.resume.data) else {
        return;
    };
    answer_ally_attack(sink, owed, paused_of(&item.resume.data));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hero_target_ids_round_trip() {
        for seat in PLAYER_IDS {
            let id = crate::reduce::attack_target_id(&DamageTarget::Hero { player: seat });
            assert_eq!(id, format!("hero-{seat}"));
            assert_eq!(hero_seat_of(&id), Some(seat));
        }
        for other in ["hero-", "hero-p3", "p1", ""] {
            assert_eq!(hero_seat_of(other), None, "{other:?}");
        }
    }
}
