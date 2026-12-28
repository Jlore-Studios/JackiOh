//! Activate abilities (docs/classic-sets.md B3.2, R384), used while the card acts on its controller's side.
//! B3.2's rules: uses per turn, tuned, capped (1, 7, 9, R884000); main phase, sickness and exertion aside (2,
//! R2246000); per ability (3, R1751000, SPEC §6.2); unpayable refuses (4); choices in the action (5, R81,
//! R90; discards random, B5 E5, R450, Classic #89, R682); not a play (6, R70); listed from the refusal (8,
//! §10.2). Heroic Power (Core #98, R752) is abilities; `activatePower` aliases `activate`.
//!
//! Resumable (§9.3, R113): a Tribute's Death hooks can ask, so the effect is owed on `state.work` under the
//! hook `activation:<id>`. A refusal is an `EngineError` (SURFACE §4.4.9).

use std::sync::Arc;

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::combat::{ExertionKind, FROZEN_REFUSAL, attacks_left_in, exertion_unspent_in};
use crate::config::{
    ACTIVATE_BASE_COOLDOWN, ACTIVATE_COOLDOWN_TURNS, ACTIVATE_UNLIMITED_CAP, DURABILITY_PER_USE,
    DURABILITY_SPENT_OUT,
};
use crate::effects::move_::discard_random_cards;
use crate::layers::{AuraTable, unit_view};
use crate::mana::{mana_event, push_mana_spent};
use crate::params::{ParamValueOptions, declared_or, param_decl_of, param_value};
use crate::play_choices::{
    DeclaredChoices, PlayChoices, in_declared_order, play_choice_combinations, targeting_discards_required,
    why_declared_choices_refused,
};
use crate::preview::is_face_down;
use crate::prompts::{HookInstance, HookResumableOptions, run_hook_resumable};
use crate::script::{
    ActivationCost, ActivationDecl, ActivationUses, ConditionContext, ConditionZone, EffectContext,
    EngineSink, HookArgs, activation_decls, activation_hook,
};
use crate::state::{
    CardInstance, EngineError, GameState, Resume, WorkItem, find_instance, find_instance_mut,
};
use crate::state_check::{sacrifice_together, state_check};
use crate::stays::exit_mark;
use crate::targeting::why_targeting_discards_unpayable;
use crate::targeting_point::pay_targeting_discards;
use crate::tuning::tuned_count;
use crate::wire::{
    ActionBody, ActivationSource, ActivationView, CardType, CounterKind, GameEvent, Keyword, KeywordKind,
    ManaSpentFor, Phase, PlayerId, Row, Selection, ZoneName, is_player_id,
};
use crate::work::{paused, push_work};
use crate::zones::{active_units_of, acts_on_field, slot_of};

/// The `activate` action less `playerId` and `nonce`; its JSON is the action's.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[serde(into = "ActionBody", try_from = "ActionBody")]
pub struct ActivateAction {
    pub instance_id: String,
    pub ability: Option<String>,
    pub targets: Option<Vec<Selection>>,
    pub modes: Option<Vec<String>>,
    pub tributes: Option<Vec<String>>,
}

impl ActivateAction {
    pub fn into_body(self) -> ActionBody {
        ActionBody::Activate {
            instance_id: self.instance_id,
            ability: self.ability,
            targets: self.targets,
            modes: self.modes,
            tributes: self.tributes,
        }
    }

    /// The `activate` an action body is, if any.
    pub fn from_body(body: &ActionBody) -> Option<ActivateAction> {
        match body {
            ActionBody::Activate {
                instance_id,
                ability,
                targets,
                modes,
                tributes,
            } => Some(ActivateAction {
                instance_id: instance_id.clone(),
                ability: ability.clone(),
                targets: targets.clone(),
                modes: modes.clone(),
                tributes: tributes.clone(),
            }),
            _ => None,
        }
    }
}

impl From<ActivateAction> for ActionBody {
    fn from(action: ActivateAction) -> ActionBody {
        action.into_body()
    }
}

impl TryFrom<ActionBody> for ActivateAction {
    type Error = String;

    fn try_from(body: ActionBody) -> Result<ActivateAction, String> {
        ActivateAction::from_body(&body).ok_or_else(|| "not an activate action".to_string())
    }
}

/// B3.2 rule 9: the tuning key of "Activate N".
pub const ACTIVATE_TUNING_KEY: &str = "Activate";

/// MD-D9: the cost's mana: `mana_param`'s number off the card as it stands (B3.4), else `mana`, at least 0.
pub fn mana_price(state: &GameState, card: &CardInstance, cost: ActivationCost) -> i32 {
    if let Some(key) = cost.mana_param
        && param_decl_of(state, &card.def_id, key).is_some()
    {
        return param_value(state, Some(card), key, ParamValueOptions::default()).max(0);
    }
    cost.mana.unwrap_or(0).max(0)
}

// The card and its abilities

/// B3.2 rule 2, §3.2, R13, R446, R447: on the field and, in the backrow, face-up.
pub fn is_acting_on_field(state: &GameState, card: &CardInstance) -> bool {
    let Some(at) = slot_of(state, card) else {
        return false;
    };
    // R1839002: a Dormant card acts only to awaken.
    if crate::slumber::acts_to_awaken(state, card) {
        return true;
    }
    if !acts_on_field(state, card) {
        return false;
    }
    !(at.row == Row::Backrow && is_face_down(state, card))
}

/// R783006: a Cloaked-set card in its zone, its Reveal usable face-down.
fn reveals_cloaked(state: &GameState, card: &CardInstance) -> bool {
    crate::alt_play::is_cloaked_set(card) && slot_of(state, card).is_some() && acts_on_field(state, card)
}

/// R783006: the Cloaked Reveal, free, usable while the card can come out whole; `activate_ability` reveals.
fn cloaked_reveal_decl() -> ActivationDecl {
    ActivationDecl {
        id: crate::alt_play::CLOAKED_REVEAL.to_string(),
        label: "Reveal".to_string(),
        uses: ActivationUses::Count(1),
        cost: None,
        targets: Vec::new(),
        modes: Vec::new(),
        can_activate: Some(Arc::new(|ctx: ConditionContext<'_>| {
            crate::alt_play::reveal_can_complete(ctx.state, ctx.self_)
        })),
        has: None,
        run: crate::script::hook(|_ctx| Vec::new()),
    }
}

/// The card's abilities: its face's (none if Vanilla, §6.3), ids unique if fused (R102), less what
/// `ActivationDecl.has` refuses; a Cloaked-set card's Reveal alone (R783006), a Dormant card's `wakesBy` one
/// or none (R1839002).
pub fn abilities_of(state: &GameState, card: &CardInstance) -> Vec<ActivationDecl> {
    sourced_abilities_of(state, card)
        .into_iter()
        .map(|(decl, _)| decl)
        .collect()
}

/// `abilities_of`, each with the fused ingredient printing it (R3291000).
fn sourced_abilities_of(
    state: &GameState,
    card: &CardInstance,
) -> Vec<(ActivationDecl, Option<ActivationSource>)> {
    if crate::alt_play::is_cloaked_set(card) {
        return vec![(cloaked_reveal_decl(), None)];
    }
    // R1852003: a Dormant Starship has only the engine's launch; R3539000: unless its text names a `wakesBy`
    // Activate.
    if crate::starship::is_dormant_starship(card) && crate::slumber::wakes_by_of(state, card).is_none() {
        return crate::starship::launch_decl(state, card)
            .map(|decl| (decl, None))
            .into_iter()
            .collect();
    }
    let wakes_by = if crate::slumber::is_slumbering(card) {
        match crate::slumber::wakes_by_of(state, card) {
            Some(id) => Some(id),
            None => return Vec::new(),
        }
    } else {
        None
    };
    let script = crate::scripts::script_of(state, card);
    // The i-th ability is the i-th source's; R5865992's pile rotor after them.
    let sources = &script.activation_sources;
    let rotor = crate::effects::rotate_pile_decl(state, card).filter(|_| wakes_by.is_none());
    // R9663035: and the way back of a card that moved under it.
    let raise = crate::effects::raise_from_pile_decl(state, card).filter(|_| wakes_by.is_none());
    activation_decls(&script)
        .into_iter()
        .enumerate()
        .map(|(at, decl)| (decl, sources.get(at).cloned()))
        .filter(|(decl, _)| wakes_by.as_ref().is_none_or(|id| &decl.id == id))
        .filter(|(decl, _)| {
            decl.has.as_ref().is_none_or(|has| {
                has(HookArgs {
                    state,
                    self_: card,
                    radiant: card.radiant,
                })
            })
        })
        .chain(rotor.into_iter().chain(raise).map(|decl| (decl, None)))
        .collect()
}

/// None named picks the card's only one.
fn find_ability(
    state: &GameState,
    card: &CardInstance,
    ability: Option<&str>,
) -> Result<ActivationDecl, EngineError> {
    let abilities = abilities_of(state, card);
    if abilities.is_empty() {
        return Err("that card has no Activate ability".into());
    }
    let Some(ability) = ability else {
        if abilities.len() > 1 {
            return Err("that card has several abilities: name the one to activate".into());
        }
        return match abilities.into_iter().next() {
            Some(only) => Ok(only),
            None => Err("that card has several abilities: name the one to activate".into()),
        };
    };
    abilities
        .into_iter()
        .find(|decl| decl.id == ability)
        .ok_or_else(|| EngineError::new(format!("that card has no ability \"{ability}\"")))
}

fn declared_of(decl: &ActivationDecl) -> DeclaredChoices {
    DeclaredChoices {
        targets: decl.targets.clone(),
        modes: decl.modes.clone(),
    }
}

/// B5 E5, R450: the discards the declared targets cost (Classic #89).
fn discards_owed(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    decl: &ActivationDecl,
    targets: &[Selection],
    modes: &[String],
) -> i32 {
    targeting_discards_required(state, player, card, targets, modes, Some(decl.targets.as_slice()))
}

/// R450: hand cards the activation picks, which cannot pay its targeting cost.
fn hand_picks(targets: &[Selection]) -> Vec<String> {
    targets
        .iter()
        .filter_map(|selection| match selection {
            Selection::Instance { instance_id } => Some(instance_id.clone()),
            _ => None,
        })
        .collect()
}

// Uses (B3.2 rules 1, 3, 7, 9)

/// R384, SPEC §6.2: an instance's use count, `{ turn, count }`.
pub const ACTIVATIONS_MEMORY_KEY: &str = "activations";

/// R1841000, SPEC §6.2: extra turn cooldowns, `{ <ability>: { player, turn } }`, `turn` the user's
/// `turns_started` at the use, cleared by R78's reset.
pub const COOLDOWNS_MEMORY_KEY: &str = "cooldowns";

/// As numbers back through JSON.
#[derive(Clone, Copy, Debug, PartialEq)]
struct UsesRecord {
    turn: f64,
    count: f64,
}

fn uses_record(card: &CardInstance) -> Option<UsesRecord> {
    let raw = card.memory.get(ACTIVATIONS_MEMORY_KEY)?;
    if !raw.is_object() && !raw.is_array() {
        return None;
    }
    let turn = raw.get("turn").and_then(Value::as_f64)?;
    let count = raw.get("count").and_then(Value::as_f64)?;
    Some(UsesRecord { turn, count })
}

/// Uses this turn, all abilities.
pub fn uses_this_turn(state: &GameState, card: &CardInstance) -> i32 {
    match uses_record(card) {
        Some(record) if record.turn == f64::from(state.turn) => record.count as i32,
        _ => 0,
    }
}

/// R1751000: one ability's uses this turn.
pub fn ability_uses_this_turn(state: &GameState, card: &CardInstance, ability: &str) -> i32 {
    let Some(raw) = card.memory.get(ACTIVATIONS_MEMORY_KEY) else {
        return 0;
    };
    let turn = raw.get("turn").and_then(Value::as_f64).unwrap_or(-1.0);
    if turn != f64::from(state.turn) {
        return 0;
    }
    if let Some(abilities) = raw.get("abilities").and_then(Value::as_object) {
        return abilities.get(ability).and_then(Value::as_f64).unwrap_or(0.0) as i32;
    }
    // A record without "abilities" (an older engine's) is the only ability's.
    let decls = abilities_of(state, card);
    if decls.len() == 1 && decls[0].id == ability {
        raw.get("count").and_then(Value::as_f64).unwrap_or(0.0) as i32
    } else {
        0
    }
}

/// B3.2 rules 1, 7, 9: uses per turn: "Activate N" N tuned within 1 (R386) and `ACTIVATE_UNLIMITED_CAP`
/// (R884000), "Activate ♾️" the cap.
pub fn uses_allowed(card: &CardInstance, decl: &ActivationDecl) -> i32 {
    // R5865208: an Alt-Attack is bounded by the attacks it spends.
    if crate::items::is_attack_ability(decl) {
        return ACTIVATE_UNLIMITED_CAP;
    }
    match decl.uses {
        ActivationUses::Unlimited => ACTIVATE_UNLIMITED_CAP,
        ActivationUses::Count(n) => {
            tuned_count(card, ACTIVATE_TUNING_KEY, n.max(1)).min(ACTIVATE_UNLIMITED_CAP)
        }
    }
}

/// Declared number tuning a "Your Activates +N" aura (R8566009).
pub const ACTIVATE_USES_PARAM: &str = "activateUses";

/// R8566009, R884000: the uses a turn `decl` allows, its side's auras added.
pub fn uses_allowed_now(state: &GameState, card: &CardInstance, decl: &ActivationDecl) -> i32 {
    let printed = uses_allowed(card, decl);
    let numbered = matches!(decl.uses, ActivationUses::Count(_)) && !crate::items::is_attack_ability(decl);
    if !numbered
        || is_engine_ability(card, decl)
        || super::hero_power::power_ability_of(state, card).is_some_and(|power| power.id == decl.id)
    {
        return printed;
    }
    (printed + activate_uses_aura(state, card.controller)).min(ACTIVATE_UNLIMITED_CAP)
}

/// R8566009: the extra uses `player`'s auras grant.
fn activate_uses_aura(state: &GameState, player: PlayerId) -> i32 {
    crate::damage::acting_texts_with(state, player, crate::texts::Feature::activate_uses_aura)
        .iter()
        .flat_map(|acting| {
            crate::scripts::texts_of(state, acting)
                .into_iter()
                .filter_map(|text| text.flags.activate_uses_aura)
                .map(move |amount| {
                    crate::params::declared_or(state, acting, ACTIVATE_USES_PARAM, amount).max(0)
                })
        })
        .sum()
}

/// R384, R1751000: counts a use of `ability` this turn (the action's, or a spending run, R2521003,
/// `spend_use`).
pub fn mark_use(state: &mut GameState, card_id: &str, ability: &str) {
    record_use(state, card_id, ability, 1);
}

/// R8566017: counts a use of `ability` alone (shared travels).
pub fn mark_ability_use(state: &mut GameState, card_id: &str, ability: &str) {
    record_use(state, card_id, ability, 0);
}

fn record_use(state: &mut GameState, card_id: &str, ability: &str, card_uses: i32) {
    let Some(card) = find_instance(state, card_id) else {
        return;
    };
    let count = uses_this_turn(state, card) + card_uses;
    let mut abilities_map = card
        .memory
        .get(ACTIVATIONS_MEMORY_KEY)
        .filter(|raw| raw.get("turn").and_then(Value::as_f64) == Some(f64::from(state.turn)))
        .and_then(|raw| raw.get("abilities"))
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let prev = ability_uses_this_turn(state, card, ability);
    abilities_map.insert(ability.to_string(), json!(prev + 1));
    let record = json!({
        "turn": state.turn,
        "count": count,
        "abilities": abilities_map,
    });
    if let Some(card) = find_instance_mut(state, card_id) {
        card.memory.insert(ACTIVATIONS_MEMORY_KEY.to_string(), record);
    }
}

// Durability (R5236000 to R5236006)

/// R5236000, R5236005: the card's Durability X, its `layers::card_keywords` entries summed (fused R5359002,
/// granted R5359004), never lent by an aura.
fn durability_of(state: &GameState, card: &CardInstance) -> Option<i32> {
    crate::tuning::numbered_sum(
        &crate::layers::card_keywords(state, card),
        KeywordKind::Durability,
    )
}

/// R5236000: Durability X (Buffs and Nerfs too, R5236005) less what this stay spent (R5236004), at least 0.
pub fn durability_left(state: &GameState, card: &CardInstance) -> Option<i32> {
    let n = durability_of(state, card)?;
    Some((n - card.durability_spent.unwrap_or(0)).max(DURABILITY_SPENT_OUT))
}

/// R5236000: one Durability per real use (the action's, countered too, R5236003, or `spend_use`'s), not the
/// engine's abilities; reported as `counterChanged`.
pub fn spend_durability(sink: &mut EngineSink<'_>, card_id: &str) {
    spend_durability_by(sink, card_id, DURABILITY_PER_USE);
}

/// R7774000: the Durability one use of `decl` spends: its cost's `durability`, else `DURABILITY_PER_USE`.
pub fn durability_per_use(decl: &ActivationDecl) -> i32 {
    decl.cost
        .and_then(|cost| cost.durability)
        .unwrap_or(DURABILITY_PER_USE)
        .max(DURABILITY_PER_USE)
}

/// R5236000, R7774000: `spend_durability` of `per_use`, at most what is left, one `counterChanged`.
pub fn spend_durability_by(sink: &mut EngineSink<'_>, card_id: &str, per_use: i32) {
    let Some(card) = find_instance(sink.state, card_id) else {
        return;
    };
    let Some(left) = durability_left(sink.state, card) else {
        return;
    };
    if left <= DURABILITY_SPENT_OUT {
        return;
    }
    let spending = per_use.min(left);
    let spent = card.durability_spent.unwrap_or(0) + spending;
    if let Some(live) = find_instance_mut(sink.state, card_id) {
        live.durability_spent = Some(spent);
    }
    sink.events.push(GameEvent::CounterChanged {
        instance_id: card_id.to_string(),
        counter: CounterKind::Durability,
        value: (left - spending).max(DURABILITY_SPENT_OUT),
        placed: None,
    });
}

/// R5236000: the engine's abilities, which Durability ignores: the Cloaked Reveal (R783006), the launch
/// (R1852003); R9663035: and the one a card lends the card above it.
fn is_engine_ability(card: &CardInstance, decl: &ActivationDecl) -> bool {
    decl.id == crate::alt_play::CLOAKED_REVEAL
        || decl.id == crate::effects::RAISE_FROM_PILE_ABILITY
        || crate::starship::is_launch(card, &decl.id)
}

/// R5236031: `keywords` with the Durability entries as one, showing the count left (as Brittle does, B3.3
/// rule 6).
pub fn with_durability_left(keywords: &[Keyword], card: &CardInstance) -> Vec<Keyword> {
    let Some(n) = crate::tuning::numbered_sum(keywords, KeywordKind::Durability) else {
        return keywords.to_vec();
    };
    let left = (n - card.durability_spent.unwrap_or(0)).max(DURABILITY_SPENT_OUT);
    let mut written = false;
    keywords
        .iter()
        .filter_map(|keyword| {
            if keyword.kind() != KeywordKind::Durability {
                return Some(keyword.clone());
            }
            if written {
                return None;
            }
            written = true;
            Some(Keyword::Durability { n: left })
        })
        .collect()
}

/// R5236002: the settled check's Durability step: a spent non-Unit goes to its owner's graveyard by a plain
/// move (R3044000), no `destroyed` or Death, Indestructible or not; a Unit at 0 stays, Activates barred
/// (R5236001). Not while a prompt is open or a paused sequence names it (an owed activation, R113, or its
/// list's tail), so its last activation resolves on the field. True when one left.
pub fn send_spent_out_to_graveyard(sink: &mut EngineSink<'_>) -> bool {
    if sink.state.pending.is_some() {
        return false;
    }
    let spent: Vec<CardInstance> = crate::state_check::permanents_in_play(sink.state)
        .into_iter()
        .filter(|card| card.zone.z() == ZoneName::Field)
        .filter(|card| crate::faces::card_type_of(sink.state, card) != CardType::Unit)
        .filter(|card| durability_left(sink.state, card).is_some_and(|left| left <= DURABILITY_SPENT_OUT))
        .filter(|card| {
            !sink
                .state
                .work
                .iter()
                .any(|item| item.resume.instance_id.as_deref() == Some(card.id.as_str()))
        })
        .cloned()
        .collect();
    let mut left_the_field = false;
    for card in &spent {
        let mut moving = card.clone();
        let moved = crate::zones::move_to_zone(
            sink.state,
            &mut moving,
            crate::zones::OffFieldZone::Graveyard,
            Default::default(),
        );
        let landed = find_instance(sink.state, &moving.id).cloned().unwrap_or(moving);
        left_the_field |= landed.zone.z() != ZoneName::Field;
        crate::zones::report_graveyard_landing(sink, &landed, moved);
    }
    left_the_field
}

/// R1841000: "has an extra turn cooldown".
fn has_cooldown(state: &GameState, card: &CardInstance, decl: &ActivationDecl) -> bool {
    cooldown_sits_out(state, card, decl) > 0
}

/// R3550003: the user's turns it sits out after a use: a designer's cooldown N sits out N-1 (extra-turn is
/// 2). Refresh leaves it (R3548003). The AI spaces a staying card's uses by it (R9458000).
pub fn cooldown_sits_out(state: &GameState, card: &CardInstance, decl: &ActivationDecl) -> i32 {
    if let Some(n) = decl.cost.and_then(|cost| cost.cooldown_turns) {
        (declared_or(state, card, "cooldown", n) - ACTIVATE_BASE_COOLDOWN).max(0)
    } else if decl
        .cost
        .is_some_and(|cost| cost.extra_turn_cooldown == Some(true))
    {
        ACTIVATE_COOLDOWN_TURNS
    } else {
        0
    }
}

/// R1841000: on its user's turn count.
fn start_cooldown(state: &mut GameState, card_id: &str, ability: &str, player: PlayerId) {
    let turns = state.players[player].turns_started;
    let Some(card) = find_instance_mut(state, card_id) else {
        return;
    };
    let mut cooldowns = card
        .memory
        .get(COOLDOWNS_MEMORY_KEY)
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    cooldowns.insert(ability.to_string(), json!({ "player": player, "turn": turns }));
    card.memory
        .insert(COOLDOWNS_MEMORY_KEY.to_string(), Value::Object(cooldowns));
}

/// R1841000: it is its last user's turn, within `sits_out` of theirs after the use (an extra turn counts).
fn cooling_down(state: &GameState, card: &CardInstance, ability: &str, sits_out: i32) -> bool {
    let Some(record) = card
        .memory
        .get(COOLDOWNS_MEMORY_KEY)
        .and_then(|cooldowns| cooldowns.get(ability))
    else {
        return false;
    };
    let by = record
        .get("player")
        .and_then(|player| serde_json::from_value::<PlayerId>(player.clone()).ok());
    let (Some(by), Some(turn)) = (by, record.get("turn").and_then(Value::as_i64)) else {
        return false;
    };
    state.active == by
        && (1..=i64::from(sits_out)).contains(&(i64::from(state.players[by].turns_started) - turn))
}

/// R3550003: the user's turns the ability still sits out, for the view, the running one served on the user's
/// own turn.
pub fn cooldown_turns_left(state: &GameState, card: &CardInstance, decl: &ActivationDecl) -> Option<i32> {
    let sits_out = cooldown_sits_out(state, card, decl);
    if sits_out <= 0 {
        return None;
    }
    let record = card
        .memory
        .get(COOLDOWNS_MEMORY_KEY)
        .and_then(|cooldowns| cooldowns.get(&decl.id))?;
    let by = record
        .get("player")
        .and_then(|player| serde_json::from_value::<PlayerId>(player.clone()).ok())?;
    let t0 = record.get("turn").and_then(Value::as_i64)?;
    let elapsed = i64::from(state.players[by].turns_started) - t0;
    let left = if state.active == by && elapsed >= 1 {
        i64::from(sits_out) - elapsed + 1
    } else {
        i64::from(sits_out) - elapsed
    };
    (left > 0).then_some(left as i32)
}

/// R757, R1751000: the record with one use of `ability` refunded, or `None`; a fusion's other abilities keep
/// theirs.
pub fn uses_record_after_refund(
    state: &GameState,
    card: &CardInstance,
    ability: Option<&str>,
) -> Option<Value> {
    let count = uses_this_turn(state, card);
    if count == 0 {
        return None;
    }
    let mut abilities_map = card
        .memory
        .get(ACTIVATIONS_MEMORY_KEY)
        .and_then(|raw| raw.get("abilities"))
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    if let Some(ability) = ability {
        let prev = ability_uses_this_turn(state, card, ability);
        if prev > 0 {
            abilities_map.insert(ability.to_string(), json!(prev - 1));
        }
    }
    Some(json!({
        "turn": state.turn,
        "count": count - 1,
        "abilities": abilities_map,
    }))
}

// Refusal and list (B3.2 rules 2, 4, 8)

/// B3.2 rule 4: the units a Tribute cost may take, the card too.
fn tribute_units_for(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    decl: &ActivationDecl,
) -> Vec<CardInstance> {
    let mut units: Vec<CardInstance> = active_units_of(state, player).into_iter().cloned().collect();
    // R9280004
    units.extend(
        crate::play_choices::tributed_like_units(state, player)
            .into_iter()
            .cloned(),
    );
    // "Tribute this" pays with the card, a self-excluding cost (R683, Classic #21) never lists it, and no
    // cost lists an Untributable card (R1220).
    let cost = decl.cost.unwrap_or_default();
    if cost.tribute_self == Some(true) || cost.tribute_excludes_self == Some(true) {
        return units
            .into_iter()
            .filter(|unit| unit.id != card.id && !crate::query::is_untributable(state, unit))
            .collect();
    }
    units
        .into_iter()
        .filter(|unit| !crate::query::is_untributable(state, unit))
        .collect()
}

fn plural(count: i32, one: &str) -> String {
    if count == 1 {
        format!("a {one}")
    } else {
        format!("{count} {one}s")
    }
}

/// R5236001: the refusal with no Durability left (FV2's words).
pub const DURABILITY_REFUSAL: &str = "No Durability left";

/// Turn, uses, its condition, costs.
fn why_ability_unusable(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    decl: &ActivationDecl,
) -> Result<(), EngineError> {
    if state.result.is_some() {
        return Err("the game is over".into());
    }
    if state.pending.is_some() {
        return Err("answer the open prompt first".into());
    }
    if state.active != player {
        return Err("it is not your turn".into());
    }
    if state.phase != Phase::Main {
        return Err("an ability is activated in the main phase".into());
    }

    // R1876000: an Activate barred on its own card (Stinkyscape #26 ZolarKeth's University).
    if card
        .memory
        .get(crate::effects::activations::OWN_ACTIVATE_REFUSED_KEY)
        == Some(&Value::Bool(true))
    {
        return Err("that card can't use its own Activate".into());
    }
    // R2246000: a Frozen card uses no Activate, though an effect may run one (S #26 ZolarKeth's, R20).
    if card.frozen.is_some() {
        return Err(FROZEN_REFUSAL.into());
    }
    // R5236001: spent Durability bars every Activate but the engine's (R5236000).
    if !is_engine_ability(card, decl)
        && durability_left(state, card).is_some_and(|left| left <= DURABILITY_SPENT_OUT)
    {
        return Err(DURABILITY_REFUSAL.into());
    }
    // R7774000: an Activate that spends more than one Durability needs that much left.
    let per_use = durability_per_use(decl);
    if !is_engine_ability(card, decl) && durability_left(state, card).is_some_and(|left| left < per_use) {
        return Err(EngineError::new(format!(
            "that ability needs {per_use} Durability"
        )));
    }

    // R5865208: an Alt-Attack needs an attack it may declare now.
    if crate::items::is_attack_ability(decl) {
        crate::combat::why_cannot_declare(state, card)?;
    }
    let allowed = uses_allowed_now(state, card, decl);
    if ability_uses_this_turn(state, card, &decl.id) >= allowed {
        return Err(if allowed == 1 {
            EngineError::new("that ability has already been used this turn")
        } else {
            EngineError::new(format!("that ability has been used {allowed} times this turn"))
        });
    }
    // R1841000: the extra turn cooldown.
    if cooling_down(state, card, &decl.id, cooldown_sits_out(state, card, decl)) {
        return Err("that ability is cooling down this turn".into());
    }
    if let Some(can_activate) = &decl.can_activate
        && !can_activate(ConditionContext {
            state,
            self_: card,
            controller: player,
            radiant: card.radiant,
            zone: ConditionZone::Field,
            your_turn: true,
        })
    {
        return Err("that ability can't be activated now".into());
    }

    let side = &state.players[player];
    let cost = decl.cost.unwrap_or_default();
    let mana = mana_price(state, card, cost);
    // R1223, R3548004: borrowed, or paid on infinite mana.
    if !crate::credit::can_pay(state, player, mana) {
        return Err(EngineError::new(format!(
            "that ability costs {mana}, more than your mana"
        )));
    }
    let discards = cost.discard_random.unwrap_or(0).max(0);
    if discards > side.hand.len() as i32 {
        return Err(EngineError::new(format!(
            "that ability needs {} in your hand to discard",
            plural(discards, "card")
        )));
    }
    // R1220: an Untributable "Tribute this".
    if cost.tribute_self == Some(true) && crate::query::is_untributable(state, card) {
        return Err("that card can't be Tributed".into());
    }
    let tributes = cost.tribute.unwrap_or(0).max(0);
    if tributes > tribute_units_for(state, player, card, decl).len() as i32 {
        return Err(EngineError::new(format!(
            "that ability needs {} to Tribute",
            plural(tributes, "Unit")
        )));
    }
    Ok(())
}

/// MD-D9: a non-controller may activate the named ability if the card acts, the ability exists and its cost
/// opens it to either player.
fn opponent_may_activate(state: &GameState, card: &CardInstance, ability: Option<&str>) -> bool {
    if card.zone.z() != ZoneName::Field || !is_acting_on_field(state, card) {
        return false;
    }
    find_ability(state, card, ability)
        .is_ok_and(|decl| decl.cost.is_some_and(|cost| cost.either_player == Some(true)))
}

/// R384: why `player` cannot activate that ability (of several, B3.2 rule 5) now; `legal_actions` lists only
/// what this accepts and `offered_actions` keeps (§10.2, R3061000).
pub fn why_cannot_activate_ability(
    state: &GameState,
    player: PlayerId,
    instance_id: &str,
    ability: Option<&str>,
) -> Result<(), EngineError> {
    let Some(card) = find_instance(state, instance_id) else {
        return Err(EngineError::new(format!("no card {instance_id}")));
    };
    if card.controller != player && !opponent_may_activate(state, card, ability) {
        return Err("that card is not yours".into());
    }
    if card.zone.z() != ZoneName::Field {
        return Err("that card is not on the field".into());
    }
    // R4524003: a carried Unit (R446) uses no Activate, launch included: the listing walks zones' own cards.
    if crate::zones::is_carried(state, card) {
        return Err("a carried Unit uses no ability".into());
    }
    // R783006: a Cloaked-set card still has its Reveal.
    if !is_acting_on_field(state, card) && !reveals_cloaked(state, card) {
        return Err(if is_face_down(state, card) {
            "a face-down card has no ability to use".into()
        } else {
            "that card is under a pile and does not act".into()
        });
    }
    let decl = find_ability(state, card, ability)?;
    why_ability_unusable(state, player, card, &decl)
}

/// B3.2 rule 4: the tributed units, exactly the cost's number, each once.
fn refuse_tributes(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    decl: &ActivationDecl,
    picked: &[String],
) -> Result<(), EngineError> {
    let need = decl.cost.and_then(|cost| cost.tribute).unwrap_or(0).max(0);
    if need == 0 {
        return if picked.is_empty() {
            Ok(())
        } else {
            Err("that ability needs no Tribute".into())
        };
    }
    let legal: Vec<String> = tribute_units_for(state, player, card, decl)
        .into_iter()
        .map(|unit| unit.id)
        .collect();
    let mut seen: Vec<&str> = Vec::new();
    for id in picked {
        if !legal.contains(id) {
            return Err(EngineError::new(format!(
                "{id} cannot be tributed for that ability"
            )));
        }
        if seen.contains(&id.as_str()) {
            return Err("that ability cannot tribute the same Unit twice".into());
        }
        seen.push(id);
    }
    if picked.len() as i32 == need {
        Ok(())
    } else {
        Err(EngineError::new(format!(
            "that ability tributes {}",
            plural(need, "Unit")
        )))
    }
}

/// §9.3 "reduce refuses illegal actions itself": the card, ability, targets and modes (R81, R90) and tributes
/// an `activate` carries.
pub fn why_activate_refused(
    state: &GameState,
    player: PlayerId,
    action: &ActivateAction,
) -> Result<(), EngineError> {
    why_cannot_activate_ability(state, player, &action.instance_id, action.ability.as_deref())?;
    let Some(card) = find_instance(state, &action.instance_id) else {
        return Err(EngineError::new(format!("no card {}", action.instance_id)));
    };
    let decl = find_ability(state, card, action.ability.as_deref())?;
    let targets: &[Selection] = action.targets.as_deref().unwrap_or(&[]);
    let modes: &[String] = action.modes.as_deref().unwrap_or(&[]);
    why_declared_choices_refused(state, player, card, &declared_of(&decl), targets, modes)?;
    refuse_tributes(
        state,
        player,
        card,
        &decl,
        action.tributes.as_deref().unwrap_or(&[]),
    )?;
    // B5 E5, R450, R682: discards are random at pay time, carried by no action.
    why_targeting_discards_unpayable(
        state,
        player,
        discards_owed(state, player, card, &decl, targets, modes),
        &hand_picks(targets),
    )
}

/// Every `size`-unit set of `units`, in board order (§6.3's Tribute, listed whole, R90).
fn unit_sets(units: &[CardInstance], size: i32) -> Vec<Vec<String>> {
    if size <= 0 {
        return vec![Vec::new()];
    }
    fn walk(
        units: &[CardInstance],
        size: usize,
        from: usize,
        chosen: &mut Vec<String>,
        out: &mut Vec<Vec<String>>,
    ) {
        if chosen.len() == size {
            out.push(chosen.clone());
            return;
        }
        for (at, unit) in units.iter().enumerate().skip(from) {
            chosen.push(unit.id.clone());
            walk(units, size, at + 1, chosen, out);
            chosen.pop();
        }
    }
    let mut out: Vec<Vec<String>> = Vec::new();
    let mut chosen: Vec<String> = Vec::new();
    walk(units, size as usize, 0, &mut chosen, &mut out);
    out
}

/// B3.2 rule 8, R384: every `activate` this card offers `player` now, bounded as a play's (R90).
pub fn activate_actions_for(state: &GameState, player: PlayerId, card: &CardInstance) -> Vec<ActivateAction> {
    let mut out: Vec<ActivateAction> = Vec::new();
    for decl in abilities_of(state, card) {
        if why_cannot_activate_ability(state, player, &card.id, Some(&decl.id)).is_err() {
            continue;
        }
        out.extend(offered_actions(state, player, card, &decl));
    }
    out
}

/// R90, R8353002: whether R90's bound cut the choice combinations of one of `card`'s abilities `player` may
/// use now, as `activate_actions_for` crosses them.
pub fn activation_choices_truncated(state: &GameState, player: PlayerId, card: &CardInstance) -> bool {
    abilities_of(state, card).iter().any(|decl| {
        why_cannot_activate_ability(state, player, &card.id, Some(&decl.id)).is_ok()
            && crate::play_choices::listed_play_choices(state, player, card, Some(&declared_of(decl)))
                .truncated
    })
}

/// R384, R3061000: one usable ability's Tribute sets crossed with its choice combinations (R90), less those
/// whose discards the hand cannot pay (B5 E5, R450, R682); the listing and `usable` read it.
fn offered_actions(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    decl: &ActivationDecl,
) -> Vec<ActivateAction> {
    let mut out: Vec<ActivateAction> = Vec::new();
    let tribute_sets = unit_sets(
        &tribute_units_for(state, player, card, decl),
        decl.cost.and_then(|cost| cost.tribute).unwrap_or(0).max(0),
    );
    let choices = play_choice_combinations(state, player, card, Some(&declared_of(decl)));
    for tributes in &tribute_sets {
        for choice in &choices {
            // B5 E5, R450, R682: only when its discards can be paid.
            let targets: Vec<Selection> = choice.targets.clone().unwrap_or_default();
            let modes: Vec<String> = choice.modes.clone().unwrap_or_default();
            let owed = discards_owed(state, player, card, decl, &targets, &modes);
            if why_targeting_discards_unpayable(state, player, owed, &hand_picks(&targets)).is_err() {
                continue;
            }
            let mut pushed = ActivateAction {
                instance_id: card.id.clone(),
                ability: Some(decl.id.clone()),
                tributes: if tributes.is_empty() {
                    None
                } else {
                    Some(tributes.clone())
                },
                targets: choice.targets.clone(),
                modes: choice.modes.clone(),
            };
            // R1200: under a Mayor the reducer draws targets: one action.
            if crate::random_targets::targets_random(state) {
                pushed.targets = crate::play_choices::without_target_picks(
                    state,
                    player,
                    card,
                    &declared_of(decl).targets,
                    &targets,
                    &modes,
                );
                if out.contains(&pushed) {
                    continue;
                }
            }
            out.push(pushed);
        }
    }
    out
}

/// R3061000: why a usable ability lists no `activate`, in the reducer's words: the first
/// `why_activate_refused` over its choice combinations with the first Tribute set, or, with none (R703), on
/// the ability sent bare.
fn why_no_action_listed(
    state: &GameState,
    player: PlayerId,
    card: &CardInstance,
    decl: &ActivationDecl,
) -> Option<String> {
    let tributes: Option<Vec<String>> = unit_sets(
        &tribute_units_for(state, player, card, decl),
        decl.cost.and_then(|cost| cost.tribute).unwrap_or(0).max(0),
    )
    .into_iter()
    .next()
    .filter(|set| !set.is_empty());
    let mut picks: Vec<PlayChoices> = play_choice_combinations(state, player, card, Some(&declared_of(decl)));
    if picks.is_empty() {
        let modes: Vec<String> = decl
            .modes
            .iter()
            .filter_map(|mode| mode.options.first().cloned())
            .collect();
        picks.push(PlayChoices {
            targets: None,
            modes: (!decl.modes.is_empty()).then_some(modes),
        });
    }
    let mut refusal: Option<String> = None;
    for choice in picks {
        let probe = ActivateAction {
            instance_id: card.id.clone(),
            ability: Some(decl.id.clone()),
            targets: choice.targets,
            modes: choice.modes,
            tributes: tributes.clone(),
        };
        match why_activate_refused(state, player, &probe) {
            Ok(()) => return None,
            Err(error) => {
                refusal.get_or_insert(error.message);
            }
        }
    }
    refusal
}

// Activating (B3.2 rules 3, 4, 6)

/// R384, R78: a tributed unit as it stood before it died (Classic #21 Turtinator; R89).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct TributedUnit {
    pub instance_id: String,
    pub def_id: String,
    pub radiant: bool,
    pub attack: i32,
    pub health: i32,
    pub max_health: i32,
}

/// Where an ability's list finds what its activation paid.
pub const ACTIVATION_DATA_KEY: &str = "__activation";

/// What an ability's list reads of its activation.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ActivationPaid {
    pub ability: String,
    pub tributed: Vec<TributedUnit>,
}

/// The units a JSON list holds, read defensively.
fn tributed_from(raw: Option<&Value>) -> Vec<TributedUnit> {
    match raw {
        Some(list @ Value::Array(_)) => {
            serde_json::from_value::<Vec<TributedUnit>>(list.clone()).unwrap_or_default()
        }
        _ => Vec::new(),
    }
}

/// R384: what the running activation paid, kept in the run's data for a re-entered step; empty outside one.
pub fn activation_paid(ctx: &EffectContext<'_>) -> ActivationPaid {
    let Some(raw) = ctx.data.get(ACTIVATION_DATA_KEY) else {
        return ActivationPaid::default();
    };
    if !raw.is_object() && !raw.is_array() {
        return ActivationPaid::default();
    }
    ActivationPaid {
        ability: raw
            .get("ability")
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_default(),
        tributed: tributed_from(raw.get("tributed")),
    }
}

/// One activation between costs and effect, JSON so a pause can owe it (R113).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
struct ActivationRun {
    player: PlayerId,
    instance_id: String,
    def_id: String,
    radiant: bool,
    ability: String,
    targets: Vec<Selection>,
    modes: Vec<String>,
    tributed: Vec<TributedUnit>,
    /// R174: departures at the choices' check, so a target the costs took is gone.
    exits_from: u32,
}

/// R113: the `resume.hook` of an activation whose cost paused.
pub const ACTIVATION_WORK: &str = "@activate";

const RUN_DATA_KEY: &str = "run";

fn snapshot_of(state: &GameState, unit: &CardInstance) -> TributedUnit {
    let view = unit_view(state, unit);
    TributedUnit {
        instance_id: unit.id.clone(),
        def_id: unit.def_id.clone(),
        radiant: unit.radiant,
        attack: view.attack,
        health: view.health,
        max_health: view.max_health,
    }
}

/// B3.2 rule 4: costs in order: mana, targets' discards (B5 E5, R450), a random discard, the Tribute (one
/// payment, §6.3, R101), a death in full (§4.5).
fn pay_costs(
    sink: &mut EngineSink<'_>,
    run: &mut ActivationRun,
    card: &CardInstance,
    decl: &ActivationDecl,
    tributes: &[String],
) {
    let cost = decl.cost.unwrap_or_default();
    // R5865208: an Alt-Attack spends one of the card's attacks.
    if cost.attack == Some(true) {
        crate::combat::spend_attack_cost(sink.state, &card.id);
    }

    let mana = mana_price(sink.state, card, cost);
    if mana > 0 {
        let before = sink.state.players[run.player].mana.current;
        // R1223: borrowed mana is spent too.
        let borrowed = crate::credit::pay_mana(sink.state, run.player, mana);
        let event = mana_event(run.player, &sink.state.players[run.player]);
        sink.events.push(event);
        // MD-D26: the mana taken, for `manaSpent` listeners.
        let taken = before - sink.state.players[run.player].mana.current + borrowed;
        push_mana_spent(sink, run.player, taken, ManaSpentFor::Activate);
    }

    // B5 E5, R450, R682: random at pay time, never one the activation picks.
    let owed = discards_owed(sink.state, run.player, card, decl, &run.targets, &run.modes);
    if owed > 0 {
        pay_targeting_discards(sink, run.player, owed, &hand_picks(&run.targets));
    }

    // R800: a price, so no discard guard stops it.
    let random = cost.discard_random.unwrap_or(0).max(0);
    if random > 0 {
        discard_random_cards(sink, run.player, random);
    }

    let units: Vec<CardInstance> = tributes
        .iter()
        .filter_map(|id| {
            find_instance(sink.state, id)
                .filter(|unit| unit.zone.z() == ZoneName::Field)
                .cloned()
        })
        .collect();
    run.tributed = units.iter().map(|unit| snapshot_of(sink.state, unit)).collect();
    let mut paying = units;
    if cost.tribute_self == Some(true)
        && let Some(live) =
            find_instance(sink.state, &card.id).filter(|live| live.zone.z() == ZoneName::Field)
    {
        paying.push(live.clone());
    }
    if !paying.is_empty() {
        sacrifice_together(sink, &paying);
    }
}

/// The ability's effect, run as the card's list (R113), its `self` wherever it is (even the graveyard), on
/// its activated face. R59: the state check follows the whole ability.
fn run_effect(sink: &mut EngineSink<'_>, run: &ActivationRun) {
    let paid = ActivationPaid {
        ability: run.ability.clone(),
        tributed: run.tributed.clone(),
    };
    let mut data: IndexMap<String, Value> = IndexMap::new();
    data.insert(
        ACTIVATION_DATA_KEY.to_string(),
        serde_json::to_value(&paid).unwrap_or(Value::Null),
    );
    // R8517000: the ability's effects answer its `activated`.
    let activated = crate::causes::latest(
        sink,
        |event| matches!(event, GameEvent::Activated { instance_id, .. } if *instance_id == run.instance_id),
    );
    run_hook_resumable(
        sink,
        HookInstance {
            id: run.instance_id.clone(),
            def_id: run.def_id.clone(),
            controller: run.player,
            radiant: run.radiant,
        },
        &activation_hook(&run.ability),
        HookResumableOptions {
            controller: Some(run.player),
            targets: Some(run.targets.clone()),
            modes: Some(run.modes.clone()),
            data: Some(data),
            exits_from: Some(run.exits_from),
            parent: activated,
        },
    );
    if !paused(sink) {
        state_check(sink);
    }
}

/// R113, R117: owe a paused activation's effect as it pauses.
fn owe_effect(sink: &mut EngineSink<'_>, run: &ActivationRun) {
    let mut data: IndexMap<String, Value> = IndexMap::new();
    data.insert(
        RUN_DATA_KEY.to_string(),
        serde_json::to_value(run).unwrap_or(Value::Null),
    );
    let resume = Resume {
        def_id: run.def_id.clone(),
        hook: ACTIVATION_WORK.to_string(),
        step: run.ability.clone(),
        radiant: run.radiant,
        instance_id: Some(run.instance_id.clone()),
        data,
    };
    push_work(sink, resume, Some(run.player));
}

/// The run an owed item carries, read defensively off JSON (§10.1).
fn run_from(data: &IndexMap<String, Value>) -> Option<ActivationRun> {
    let raw = data.get(RUN_DATA_KEY)?;
    if !raw.is_object() && !raw.is_array() {
        return None;
    }
    let player = is_player_id(raw.get("player"))?;
    let instance_id = raw.get("instanceId").and_then(Value::as_str)?.to_string();
    let def_id = raw.get("defId").and_then(Value::as_str)?.to_string();
    let ability = raw.get("ability").and_then(Value::as_str)?.to_string();
    let exits_from = raw.get("exitsFrom").and_then(Value::as_f64)? as u32;
    let targets: Vec<Selection> = match raw.get("targets") {
        Some(list @ Value::Array(_)) => serde_json::from_value(list.clone()).unwrap_or_default(),
        _ => Vec::new(),
    };
    let modes: Vec<String> = match raw.get("modes") {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(|mode| mode.as_str().map(str::to_string))
            .collect(),
        _ => Vec::new(),
    };
    Some(ActivationRun {
        player,
        instance_id,
        def_id,
        radiant: raw.get("radiant") == Some(&Value::Bool(true)),
        ability,
        targets,
        modes,
        tributed: tributed_from(raw.get("tributed")),
        exits_from,
    })
}

/// R113: runs a paused `"@activate"` item's effect; `work.rs` dispatches it (SURFACE §6.6).
pub fn run_owed_activation(sink: &mut EngineSink<'_>, item: &WorkItem) {
    if let Some(run) = run_from(&item.resume.data) {
        // R3550005: a counter answers the owed effect too.
        if crate::countering::counter_activation(sink, run.player) {
            return;
        }
        run_effect(sink, &run);
    }
}

/// The `activate` action (B3.2, R384): validate, count the use, announce, pay, run; the use counts before any
/// pause, so an answer cannot buy another (as R43's power). Not a play (rule 6).
pub fn activate_ability(
    sink: &mut EngineSink<'_>,
    player: PlayerId,
    action: &ActivateAction,
) -> Result<(), EngineError> {
    // R1200: under a Mayor, draw targets before any check or payment; a missing card or ability is
    // validation's to refuse.
    let mut owned = action.clone();
    if crate::random_targets::targets_random(sink.state)
        && let Some(card) = find_instance(sink.state, &owned.instance_id).cloned()
        && let Ok(decl) = find_ability(sink.state, &card, owned.ability.as_deref())
    {
        let given = owned.targets.clone().unwrap_or_default();
        let modes = owned.modes.clone().unwrap_or_default();
        let declared = declared_of(&decl);
        let drawn = crate::play_choices::with_drawn_target_picks(
            sink.state,
            &mut *sink.rng,
            player,
            &card,
            &declared.targets,
            &given,
            &modes,
        )?;
        owned.targets = Some(drawn);
    }
    let action: &ActivateAction = &owned;
    why_activate_refused(sink.state, player, action)?;
    let Some(card) = find_instance(sink.state, &action.instance_id).cloned() else {
        return Err(EngineError::new(format!("no card {}", action.instance_id)));
    };
    let decl = find_ability(sink.state, &card, action.ability.as_deref())?;

    let modes: Vec<String> = action.modes.clone().unwrap_or_default();
    // R1850000: a copier runs the copied text's abilities.
    let (text_def_id, text_radiant) = crate::subsystems::unit_text::text_def_of(&card);
    let mut run = ActivationRun {
        player,
        instance_id: card.id.clone(),
        def_id: text_def_id.to_string(),
        radiant: text_radiant,
        ability: decl.id.clone(),
        // R221, R90: each declaration's picks are a set, in its offered order.
        targets: in_declared_order(
            sink.state,
            player,
            &card,
            action.targets.as_deref().unwrap_or(&[]),
            &modes,
            Some(decl.targets.as_slice()),
        ),
        modes,
        tributed: Vec::new(),
        exits_from: exit_mark(sink.state),
    };

    // R783006: a Cloaked card's Reveal is its reveal, spending no face-up use.
    if crate::alt_play::is_cloaked_set(&card) {
        let activated = GameEvent::Activated {
            player,
            instance_id: card.id.clone(),
            def_id: card.def_id.clone(),
            ability: decl.id.clone(),
        };
        sink.events.push(activated.clone());
        crate::alt_play::fire_cloaked_reveal(sink, &card, &activated);
        return Ok(());
    }
    mark_use(sink.state, &card.id, &decl.id);
    if has_cooldown(sink.state, &card, &decl) {
        start_cooldown(sink.state, &card.id, &decl.id, player);
    }
    sink.events.push(GameEvent::Activated {
        player,
        instance_id: card.id.clone(),
        def_id: card.def_id.clone(),
        ability: decl.id.clone(),
    });
    // R5236000: before any pause or counter (R5236003); the engine's own spend none.
    if !is_engine_ability(&card, &decl) {
        spend_durability_by(sink, &card.id, durability_per_use(&decl));
    }
    pay_costs(
        sink,
        &mut run,
        &card,
        &decl,
        action.tributes.as_deref().unwrap_or(&[]),
    );
    if paused(sink) {
        if sink.state.result.is_none() {
            owe_effect(sink, &run);
        }
        return Ok(());
    }
    // R3550005: a counter answers the action here, use and costs spent. Activates open no trap window, which
    // would retime Wishing Well and Tommy Tempo.
    if crate::countering::counter_activation(sink, player) {
        if !paused(sink) {
            state_check(sink);
        }
        return Ok(());
    }
    // R1852003, R1852006: the launch is the engine's: paid, it spends its price rules and awakens the
    // Starship; then the check (R59).
    if crate::starship::is_launch(&card, &decl.id) {
        crate::starship::pay_launch(sink, player, &card.id);
        if !paused(sink) {
            state_check(sink);
        }
        return Ok(());
    }
    run_effect(sink, &run);
    Ok(())
}

// The view (§10.8)

/// What the view's `usesLeft` shows, `None` for ♾️. R5865208: an Alt-Attack shows the attacks its Unit
/// has left, none once a switch took them (R49), and no more than its own uses, which a spending run takes
/// with no attack (R2521003).
fn uses_left_shown(state: &GameState, card: &CardInstance, decl: &ActivationDecl) -> Option<i32> {
    let attack = crate::items::is_attack_ability(decl);
    if !attack && matches!(decl.uses, ActivationUses::Unlimited) {
        return None;
    }
    let left = (uses_allowed_now(state, card, decl) - ability_uses_this_turn(state, card, &decl.id)).max(0);
    if !attack {
        return Some(left);
    }
    let auras = AuraTable::lazy(state);
    if !exertion_unspent_in(&auras, card, ExertionKind::Attack) {
        return Some(0);
    }
    Some(left.min(attacks_left_in(&auras, card)))
}

/// R384: abilities on the controller's view of a card on the field; MD-D9: other viewers see those either
/// player may use. `usable` is whether `legal_actions` lists it; `reason`, when not, the refusal, else
/// `why_no_action_listed`'s (R3061000).
pub fn activation_views_for(
    state: &GameState,
    viewer: PlayerId,
    card: &CardInstance,
) -> Option<Vec<ActivationView>> {
    if !is_acting_on_field(state, card) && !reveals_cloaked(state, card) {
        return None;
    }
    let abilities: Vec<(ActivationDecl, Option<ActivationSource>)> = sourced_abilities_of(state, card)
        .into_iter()
        .filter(|(decl, _)| {
            card.controller == viewer || decl.cost.is_some_and(|cost| cost.either_player == Some(true))
        })
        .collect();
    if abilities.is_empty() {
        return None;
    }
    Some(
        abilities
            .into_iter()
            .map(|(decl, printed_on)| {
                let gate = why_cannot_activate_ability(state, viewer, &card.id, Some(&decl.id))
                    .err()
                    .map(|error| error.message);
                let usable = gate.is_none() && !offered_actions(state, viewer, card, &decl).is_empty();
                let reason = if usable {
                    None
                } else {
                    gate.or_else(|| why_no_action_listed(state, viewer, card, &decl))
                };
                let uses_left = uses_left_shown(state, card, &decl);
                ActivationView {
                    ability: decl.id.clone(),
                    label: decl.label.clone(),
                    uses_left,
                    usable,
                    reason,
                    printed_on,
                    cooldown_turns_left: cooldown_turns_left(state, card, &decl),
                    // R5236001: shared by its Activates.
                    durability_left: if is_engine_ability(card, &decl) {
                        None
                    } else {
                        durability_left(state, card)
                    },
                }
            })
            .collect(),
    )
}
