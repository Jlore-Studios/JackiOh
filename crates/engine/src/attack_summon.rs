//! ME-ATTACKSUMMON (Meditative #91 Windfast, #91.1 Windfurious Prime): two attack-pipeline hooks (§4.2),
//! parked as plain JSON (R113).
//!
//! Replacement (R1202; MD-E14): each attack Windfast makes is made instead by a random Unit from its
//! controller's hand (R831006), summoned to the leftmost open unit zone (R64, no Cry, R1), as a forced attack
//! (R53); failing one, Windfast attacks itself.
//!
//! Rider (R1203; MD-E15): before each attack of the Prime, `joiners` Units drawn from hand and deck are
//! summoned (no Cry) and attack its target as forced attacks, in lane order.

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::combat::AttackTarget;
use crate::script::EngineSink;
use crate::state::{CardInstance, DeclaredAttack, GameState, find_instance};
use crate::wire::{CardType, PlayerId};
use crate::work::engine_resume;

/// R113: the `resume.hook` of a stopped Prime combat or substitute bounce.
pub const ATTACK_SUMMON_HOOK: &str = "@attackSummon";

/// The owed record's key in `resume.data`.
const OWED_KEY: &str = "attackSummon";

/// The bounce a question stopped (`bounce_after`).
const BOUNCE_STEP: &str = "bounce";

/// R9663030: the resummon of a Unit that attacked from its hand, which a question stopped.
const RESUMMON_STEP: &str = "resummon";

/// The combat the joiners stopped (`prime_combat`).
const COMBAT_STEP: &str = "combat";

/// What a paused hook still owes, as plain JSON (R113).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OwedAttackSummon {
    pub attacker_id: String,
    pub target_id: String,
    pub forced: bool,
    pub bounce: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub declared: Option<DeclaredAttack>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instead_of: Option<String>,
    pub since: u32,
}

/// Whether `replace_attacker` swapped in a substitute.
pub enum Replaced {
    No,
    By(Box<CardInstance>),
}

/// Whether `joiners_first` fought at once or parked the Prime's combat.
pub enum JoinOutcome {
    Fight,
    Paused,
}

/// Whether a hand or library card is a Unit, tokens included.
fn is_unit(state: &GameState, card: &CardInstance) -> bool {
    crate::faces::card_type_of(state, card) == CardType::Unit
}

fn hand_units(state: &GameState, controller: PlayerId) -> Vec<CardInstance> {
    state.players[controller]
        .hand
        .iter()
        .filter(|card| is_unit(state, card))
        .cloned()
        .collect()
}

/// Summon a hand Unit into the leftmost open unit zone (R64), no Cry (R1); `None` if it or a zone is gone.
fn summon_hand_unit(
    sink: &mut EngineSink<'_>,
    declarer: &CardInstance,
    pick: &CardInstance,
) -> Option<CardInstance> {
    let controller = declarer.controller;
    if !sink.state.players[controller]
        .hand
        .iter()
        .any(|card| card.id == pick.id)
    {
        return None;
    }
    // The pick is summoned for the declarer.
    let mut ctx = crate::resolve::make_context(sink, Some(declarer), crate::resolve::HookOptions::default());
    crate::effects::summon::summon_existing_card(&mut ctx, pick, controller)
}

/// The owed record, re-read defensively after JSON (§10.1).
fn owed_of(data: &IndexMap<String, Value>) -> Option<OwedAttackSummon> {
    let raw = data.get(OWED_KEY)?;
    serde_json::from_value::<OwedAttackSummon>(raw.clone()).ok()
}

fn owe_record(sink: &mut EngineSink<'_>, step: &str, owed: &OwedAttackSummon) {
    let mut data = IndexMap::new();
    data.insert(
        OWED_KEY.to_string(),
        serde_json::to_value(owed).expect("an owed attack summon is plain JSON (§10.1)"),
    );
    // R113: owed as an engine sequence at the moment it pauses, never in advance (R117).
    crate::work::owe(sink, engine_resume(ATTACK_SUMMON_HOOK, step, data));
}

// The replacement (R1202)

/// R1202, R831006: a random hand Unit attacks for `attacker` if it carries `attack_from_hand` and a Unit has
/// a zone (backrow for Flying, R2248000); one Unit draws no random number (R129).
pub fn replace_attacker(sink: &mut EngineSink<'_>, attacker: &CardInstance) -> Replaced {
    if crate::scripts::flags_of(sink.state, attacker).attack_from_hand != Some(true) {
        return Replaced::No;
    }
    let controller = attacker.controller;
    let units = hand_units(sink.state, controller);
    // R2248000: a Flying Unit lands in the backrow when the unit row is full.
    if !units
        .iter()
        .any(|unit| crate::effects::summon::summon_lands(sink.state, controller, unit))
    {
        return Replaced::No;
    }
    let Some(unit) = sink
        .rng
        .shuffle(&units)
        .first()
        .and_then(|pick| summon_hand_unit(sink, attacker, pick))
    else {
        return Replaced::No;
    };
    Replaced::By(Box::new(unit))
}

// The rider (R1203)

/// R1203: the joiners attack first; `Fight` at once without `attack_joiners` or a pool with a zone
/// (R2248000), `Paused` if a joiner's Death asked something.
pub fn joiners_first(
    sink: &mut EngineSink<'_>,
    prime: &CardInstance,
    target: &AttackTarget,
    since: u32,
) -> JoinOutcome {
    if crate::scripts::flags_of(sink.state, prime).attack_joiners != Some(true) {
        return JoinOutcome::Fight;
    }
    let controller = prime.controller;
    let mut pool: Vec<CardInstance> = hand_units(sink.state, controller);
    pool.extend(
        sink.state.players[controller]
            .library
            .iter()
            .filter(|card| is_unit(sink.state, card))
            .cloned(),
    );
    // R2248000: a Flying joiner lands in the backrow when the unit row is full.
    if !pool
        .iter()
        .any(|unit| crate::effects::summon::summon_lands(sink.state, controller, unit))
    {
        return JoinOutcome::Fight;
    }
    let count = crate::params::param_value(
        sink.state,
        Some(prime),
        "joiners",
        crate::params::ParamValueOptions {
            def_id: None,
            radiant: None,
        },
    )
    .max(0) as usize;
    let mut joiners: Vec<CardInstance> = Vec::new();
    for pick in sink.rng.shuffle(&pool).into_iter().take(count) {
        // The Prime controls the context.
        let mut ctx = crate::resolve::make_context(sink, Some(prime), crate::resolve::HookOptions::default());
        if let Some(unit) = crate::effects::summon::summon_existing_card(&mut ctx, &pick, controller) {
            joiners.push(unit);
        }
    }
    if joiners.is_empty() {
        return JoinOutcome::Fight;
    }
    joiners.sort_by_key(|unit| {
        crate::zones::slot_of(sink.state, unit)
            .map(|slot| slot.lane)
            .unwrap_or(i32::MAX)
    });
    crate::combat::force_attacks_on(sink, &joiners, target, Some(since));
    if crate::work::paused(sink) {
        JoinOutcome::Paused
    } else {
        JoinOutcome::Fight
    }
}

// Afterwards (R1202)

/// R1202: bounce the substitute after its combat if still on the field on the same stay; an open prompt owes
/// it behind.
pub fn bounce_after(sink: &mut EngineSink<'_>, id: &str, since: u32) {
    if sink.state.result.is_some() {
        return;
    }
    if sink.state.pending.is_some() {
        let Some(card) = find_instance(sink.state, id).cloned() else {
            return;
        };
        owe_record(
            sink,
            BOUNCE_STEP,
            &OwedAttackSummon {
                attacker_id: card.id.clone(),
                target_id: String::new(),
                forced: false,
                bounce: true,
                declared: None,
                instead_of: None,
                since,
            },
        );
        return;
    }
    let Some(card) = find_instance(sink.state, id).cloned() else {
        return;
    };
    if !crate::zones::acts_on_field(sink.state, &card) {
        return;
    }
    if crate::stays::left_field_after(sink.state, since, id) {
        return;
    }
    crate::effects::move_::bounce_card(sink, &card);
}

/// R9663030: a Unit that attacked from its hand is summoned once its combat closed; an open prompt owes it
/// behind.
pub(crate) fn resummon_after(sink: &mut EngineSink<'_>, id: &str) {
    if sink.state.result.is_some() || !crate::hand_attack::owes_resummon(sink.state, id) {
        return;
    }
    if sink.state.pending.is_none() {
        crate::hand_attack::resummon(sink, id);
        return;
    }
    let since = crate::stays::exit_mark(sink.state);
    owe_record(
        sink,
        RESUMMON_STEP,
        &OwedAttackSummon {
            attacker_id: id.to_string(),
            target_id: String::new(),
            forced: false,
            bounce: false,
            declared: None,
            instead_of: None,
            since,
        },
    );
}

/// Owe the Prime's combat behind the joiners' run (R113's order).
pub fn owe_combat(sink: &mut EngineSink<'_>, owed: &OwedAttackSummon) {
    owe_record(sink, COMBAT_STEP, owed);
}

/// R113: the `"@attackSummon"` work item.
pub fn run_owed(sink: &mut EngineSink<'_>, item: &crate::state::WorkItem) {
    let Some(owed) = owed_of(&item.resume.data) else {
        return;
    };
    if item.resume.step == BOUNCE_STEP {
        bounce_after(sink, &owed.attacker_id, owed.since);
        return;
    }
    if item.resume.step == RESUMMON_STEP {
        crate::hand_attack::resummon(sink, &owed.attacker_id);
        return;
    }
    if item.resume.step == COMBAT_STEP {
        crate::combat::prime_combat(sink, &owed);
    }
}
