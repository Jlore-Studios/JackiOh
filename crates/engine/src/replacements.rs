//! Replacement windows (docs/classic-sets.md B5 E5, E8 heal conversion, E9 redirects; SPEC §3.2, §4.2, §4.4,
//! §4.5; R460–R463).
//!
//! Unlike a trap window (R44), each moment sits inside a rule that cannot pause to ask: `lethalHit` (§4.4
//! before step 5, R44; Classic #52), `healed` (E7, R462; Classic+ #22), `wouldDie` (§4.5 step 1; Classic
//! #14), `toGraveyard` (Classic #28, #50, #60), `targeted` (§4.2 step 2, §10.5 step 1; Classic #33). So
//! `Script.replacements` is data, never effects that could ask; anything more is its `then`, a `resume` step
//! (R113).
//!
//! R460: one event's replacements apply one at a time in R68's order, each card once, each re-checking the
//! changed event.
//!
//! A replacing Trap or Field Trap fires (`trapFired`; a Trap is spent, §5.1, R33, R61); none into a graveyard
//! does (`move_to_zone` has no event list), so a face-down Trap offers none there.

use indexmap::{IndexMap, IndexSet};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::catalog::IdHash;
use crate::config::DAMAGE_REDIRECT_CAP;
use crate::damage::{DamageArgs, DamageTarget};
use crate::script::{EffectContext, EngineSink, InsteadLasting, InsteadTo};
use crate::state::{
    CardInstance, GameState, ModifierExpiry, ModifierKind, Resume, active_first, find_instance,
    find_instance_mut,
};
use crate::texts::Feature;
use crate::wire::{CardType, GameEvent, PlayerId, RedirectWhat, Row, ZoneName, opponent_of};
use crate::zones::{GraveyardRedirect, live_or};

// What a card declares

/// Re-exported from `script.rs`.
pub use crate::script::{
    DyingUnit, HealedRef, ReplacedEvent, ReplacementBy, ReplacementContext, ReplacementDef,
    ReplacementMoment, ReplacementWhen, ReplacementWhere, TargetedReplacement, TargetedWhat,
};

/// One unit a `wouldDie` replacement flickered.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub struct FlickeredCard {
    pub instance_id: String,
    pub def_id: String,
    pub radiant: bool,
}

/// What a follow-up (`then`) finds under `REPLACED_KEY`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ReplacementRecord {
    pub event: ReplacedEvent,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub redirected_to: Option<PlayerId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flickered: Option<Vec<FlickeredCard>>,
}

/// The key of a follow-up's `ReplacementRecord`.
pub const REPLACED_KEY: &str = "replaced";
/// R1704001: the turn a card canceled a lethal hit (one a turn).
pub const CANCELED_MEMORY_KEY: &str = "cancelledTurn";

/// The record a follow-up was handed (Classic #14's copies read `flickered`), read defensively.
pub fn replacement_of(ctx: &EffectContext<'_>) -> Option<ReplacementRecord> {
    let raw = ctx.data.get(REPLACED_KEY)?;
    if !raw.is_object() {
        return None;
    }
    raw.get("event")?;
    serde_json::from_value::<ReplacementRecord>(raw.clone()).ok()
}

// The walk (R460, R68)

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CandidateZone {
    Field,
    Backrow,
    Hand,
    Elsewhere,
}

/// A card that could replace, as the walk began.
#[derive(Clone, Debug)]
struct Candidate {
    card: CardInstance,
    controller: PlayerId,
    zone: CandidateZone,
}

fn add_candidate<'a>(
    out: &mut Vec<Candidate>,
    seen: &mut IndexSet<&'a str, IdHash>,
    may_answer: &impl Fn(&CardInstance) -> bool,
    card: &'a CardInstance,
    controller: PlayerId,
    zone: CandidateZone,
) {
    if !seen.insert(card.id.as_str()) || !may_answer(card) {
        return;
    }
    out.push(Candidate {
        card: card.clone(),
        controller,
        zone,
    });
}

/// Cards whose text could replace at `moment`, in R68's order: active side first, each side's units then
/// backrow by lane, hand, then `about` (the event's card if elsewhere). No graveyard card replaces.
fn candidates(state: &GameState, about: Option<&CardInstance>, moment: ReplacementMoment) -> Vec<Candidate> {
    // Most cards replace nothing, so only one whose text might is copied (#9284).
    let may_answer = |card: &CardInstance| {
        if !crate::scripts::read_text(state, card, |text| {
            text.has(Feature::replacements)
                || (moment == ReplacementMoment::Healed && text.has(Feature::heal_to_damage))
        }) {
            return false;
        }
        let script = crate::scripts::script_of(state, card);
        script.replacements.iter().any(|def| def.on == moment)
            || (moment == ReplacementMoment::Healed && script.flags().heal_to_damage == Some(true))
    };
    let mut out: Vec<Candidate> = Vec::new();
    let mut seen: IndexSet<&str, IdHash> = IndexSet::default();
    for player in active_first(state) {
        for card in crate::zones::acting_units_of(state, player) {
            add_candidate(
                &mut out,
                &mut seen,
                &may_answer,
                card,
                player,
                CandidateZone::Field,
            );
        }
        for card in crate::zones::backrow_and_lying_of(state, player)
            .into_iter()
            .chain(crate::zones::rear_cards_of(state, player))
        {
            // R1839000: a Dormant Unit replaces nothing until it awakens.
            if !crate::slumber::is_slumbering(card) {
                add_candidate(
                    &mut out,
                    &mut seen,
                    &may_answer,
                    card,
                    player,
                    CandidateZone::Backrow,
                );
            }
        }
        for card in &state.players[player].hand {
            add_candidate(
                &mut out,
                &mut seen,
                &may_answer,
                card,
                player,
                CandidateZone::Hand,
            );
        }
        if let Some(about) = about
            && about.owner == player
        {
            add_candidate(
                &mut out,
                &mut seen,
                &may_answer,
                about,
                about.controller,
                CandidateZone::Elsewhere,
            );
        }
    }
    out
}

fn is_trap_card(state: &GameState, card: &CardInstance) -> bool {
    let card_type = crate::faces::card_type_of(state, card);
    crate::catalog::TRAP_TYPES.contains(&card_type)
}

/// A backrow Trap still hidden (R33), its text asleep (R1487000).
fn face_down_trap(state: &GameState, cand: &Candidate) -> bool {
    cand.zone == CandidateZone::Backrow && crate::preview::lasting_text_dormant(state, &cand.card)
}

/// Whether the event is about this card ("self").
fn event_names(event: &ReplacedEvent, id: &str) -> bool {
    match event {
        ReplacedEvent::LethalHit { .. } => false,
        ReplacedEvent::Healed { target, .. } => {
            matches!(target, HealedRef::Unit { instance_id, .. } if instance_id == id)
        }
        ReplacedEvent::WouldDie { units } => units.iter().any(|unit| unit.instance_id == id),
        ReplacedEvent::ToGraveyard { instance_id, .. } | ReplacedEvent::Targeted { instance_id, .. } => {
            instance_id == id
        }
    }
}

/// Whether the card stands where its replacement says: a backrow Trap face-down (it fires, §5.1), a Field
/// Trap either way, into a graveyard (no firing) only face-up.
fn stands_where(
    state: &GameState,
    cand: &Candidate,
    where_: ReplacementWhere,
    event: &ReplacedEvent,
) -> bool {
    if where_ == ReplacementWhere::SelfCard {
        return event_names(event, &cand.card.id);
    }
    if where_ == ReplacementWhere::Hand {
        return cand.zone == CandidateZone::Hand;
    }
    if cand.zone == CandidateZone::Field {
        return true;
    }
    if cand.zone != CandidateZone::Backrow {
        return false;
    }
    if !is_trap_card(state, &cand.card) {
        return true;
    }
    if event.moment() == ReplacementMoment::ToGraveyard {
        return cand.card.face_up == Some(true);
    }
    crate::faces::card_type_of(state, &cand.card) == CardType::FieldTrap || cand.card.face_up != Some(true)
}

/// R651: `by: "spell"` (Classic #33) answers only a Spell's targeting.
fn targeted_source_matches(def: &TargetedReplacement, event: &ReplacedEvent) -> bool {
    if def.by.is_none() {
        return true;
    }
    matches!(
        event,
        ReplacedEvent::Targeted {
            source: Some(CardType::Spell),
            ..
        }
    )
}

/// The card's first replacement here whose place and `when` hold.
fn answering(
    state: &GameState,
    cand: &Candidate,
    moment: ReplacementMoment,
    event: &ReplacedEvent,
) -> Option<ReplacementDef> {
    let defs: Vec<ReplacementDef> = crate::scripts::script_of(state, &cand.card)
        .replacements
        .iter()
        .filter(|def| def.on == moment)
        .cloned()
        .collect();
    defs.into_iter().find(|def| {
        if !stands_where(state, cand, def.where_.unwrap_or(ReplacementWhere::Field), event) {
            return false;
        }
        if moment == ReplacementMoment::Targeted && !targeted_source_matches(def, event) {
            return false;
        }
        let Some(when) = &def.when else {
            return true;
        };
        when(ReplacementContext {
            state,
            self_: &cand.card,
            controller: cand.controller,
            radiant: cand.card.radiant,
            event,
        })
    })
}

/// A backrow Trap fires as it replaces (§5.1, R33); returns whether it did.
fn fire(sink: &mut EngineSink<'_>, cand: &mut Candidate) -> bool {
    if cand.zone != CandidateZone::Backrow || !is_trap_card(sink.state, &cand.card) {
        return false;
    }
    let at = crate::zones::slot_of(sink.state, &cand.card);
    sink.events.push(GameEvent::TrapFired {
        instance_id: cand.card.id.clone(),
        def_id: cand.card.def_id.clone(),
        controller: cand.controller,
        row: at.map_or(Row::Backrow, |slot| slot.row),
        lane: at.map_or(0, |slot| slot.lane),
        // R2657001: a face-up Field Trap replacing again reveals nothing.
        again: crate::traps::fires_again(sink.state, &cand.card),
        // R4586007: answers no attack.
        attacker_id: None,
    });
    // R783011: a Crater Trap Locks its zone, as `traps::fire_trap` does.
    crate::crater::lock_on_firing(sink, &cand.card, at);
    cand.card.face_up = Some(true);
    if let Some(card) = find_instance_mut(sink.state, &cand.card.id) {
        card.face_up = Some(true);
    }
    true
}

/// Spend a fired Trap (a Field Trap stays, §5.1) and owe the follow-up (R113).
fn finish(
    sink: &mut EngineSink<'_>,
    cand: &Candidate,
    def: &ReplacementDef,
    record: &ReplacementRecord,
    fired: bool,
) {
    let Some(resume) = spend(sink, cand, def, record, fired) else {
        return;
    };
    // R462: owed as the card's continuation (R113's cursor), before any queued trigger.
    crate::work::push_work(sink, resume, Some(cand.controller));
}

/// `finish`'s first half.
fn spend(
    sink: &mut EngineSink<'_>,
    cand: &Candidate,
    def: &ReplacementDef,
    record: &ReplacementRecord,
    fired: bool,
) -> Option<Resume> {
    let mut card = live_or(sink.state, &cand.card);
    if fired
        && crate::faces::card_type_of(sink.state, &card) == CardType::Trap
        && card.zone.z() == ZoneName::Field
    {
        let result = crate::zones::move_to_zone(
            sink.state,
            &mut card,
            crate::zones::OffFieldZone::Graveyard,
            Default::default(),
        );
        card = live_or(sink.state, &card);
        crate::zones::report_graveyard_landing(sink, &card, result);
    }
    let then = def.then.as_ref()?;
    let mut data: IndexMap<String, Value> = IndexMap::new();
    data.insert(
        REPLACED_KEY.to_string(),
        serde_json::to_value(record).expect("a replacement record is plain JSON (§10.1)"),
    );
    Some(Resume {
        def_id: card.def_id.clone(),
        hook: "resume".to_string(),
        step: then.clone(),
        radiant: card.radiant,
        instance_id: Some(card.id.clone()),
        data,
    })
}

// §4.4: would take lethal damage (E5, E9)

/// What `lethal_hit_window`'s replacement did with the hit.
#[derive(Clone, Debug, PartialEq)]
pub enum LethalHitTo {
    /// The hit goes here instead, a new instance from the same source.
    Target(Box<DamageTarget>),
    /// R1704001: canceled; deals nothing.
    Canceled,
}

/// §4.4 between the caps and step 5: a hit of `amount` would bring a hero or (R1204, ME-LETHALGUARD) a Unit
/// to 0 or less. Returns its new destination (dealt through its Armor, divisor and caps), a cancel (R1704001)
/// or `None`; only the target's controller answers. R4599005: `source` reaches no guard Immune to Spells.
pub fn lethal_hit_window(
    sink: &mut EngineSink<'_>,
    target: &DamageTarget,
    amount: i32,
    source: Option<&CardInstance>,
    caught: &[String],
) -> Option<LethalHitTo> {
    let source_id = source.map(|card| card.id.clone());
    let controller = match target {
        DamageTarget::Hero { player } => *player,
        DamageTarget::Unit { instance } => instance.controller,
    };
    let target_id = crate::reduce::attack_target_id(target);
    let event = ReplacedEvent::LethalHit {
        player: controller,
        amount,
        source_id,
        instance_id: match target {
            DamageTarget::Hero { .. } => None,
            DamageTarget::Unit { instance } => Some(instance.id.clone()),
        },
    };
    for mut cand in candidates(sink.state, None, ReplacementMoment::LethalHit) {
        if cand.controller != controller {
            continue;
        }
        let Some(def) = answering(sink.state, &cand, ReplacementMoment::LethalHit, &event) else {
            continue;
        };
        // R1704001: only for its own hero, and once a turn from a card that stays (a Field Trap, a fusion),
        // lest its follow-up's own fatigue be canceled for ever.
        if def.instead.cancel == Some(true) {
            let turn = sink.state.turn;
            let canceled_this_turn = live_or(sink.state, &cand.card)
                .memory
                .get(CANCELED_MEMORY_KEY)
                .and_then(Value::as_i64)
                == Some(i64::from(turn));
            if !matches!(target, DamageTarget::Hero { .. }) || canceled_this_turn {
                continue;
            }
            let fired = fire(sink, &mut cand);
            // R5453000: for I18 (testkit::seams).
            #[cfg(feature = "testkit")]
            crate::testkit::seams::record_hook_run(
                sink,
                &cand.card.id,
                crate::testkit::seams::HookRunKind::LethalHit,
            );
            let record = ReplacementRecord {
                event: event.clone(),
                redirected_to: None,
                flickered: None,
            };
            finish(sink, &cand, &def, &record, fired);
            if let Some(card) = find_instance_mut(sink.state, &cand.card.id)
                && card.zone.z() == ZoneName::Field
            {
                card.memory
                    .insert(CANCELED_MEMORY_KEY.to_string(), Value::from(turn));
            }
            return Some(LethalHitTo::Canceled);
        }
        // R1204: a `self` redirect takes the hit as a Unit for its side's hero and other Units (once, R460);
        // any other only for the enemy hero.
        let destination: DamageTarget =
            if def.instead.redirect == Some(crate::script::InsteadRedirect::SelfCard) {
                let instance = live_or(sink.state, &cand.card);
                // R4599005: a Unit Immune to Spells never takes a Spell's hit.
                if cand.card.id == target_id
                    || caught.contains(&cand.card.id)
                    || (instance.zone.z() == ZoneName::Field
                        && crate::restrictions::spell_cannot_reach(sink.state, source, &instance))
                {
                    continue;
                }
                DamageTarget::Unit { instance }
            } else {
                if !matches!(target, DamageTarget::Hero { .. }) {
                    continue;
                }
                DamageTarget::Hero {
                    player: opponent_of(cand.controller),
                }
            };
        let fired = fire(sink, &mut cand);
        // R5453000: for I18 (testkit::seams).
        #[cfg(feature = "testkit")]
        crate::testkit::seams::record_hook_run(
            sink,
            &cand.card.id,
            crate::testkit::seams::HookRunKind::LethalHit,
        );
        let to_id = crate::reduce::attack_target_id(&destination);
        sink.events.push(GameEvent::Redirected {
            what: RedirectWhat::Damage,
            from_id: target_id.clone(),
            to_id,
            by_instance_id: Some(cand.card.id.clone()),
        });
        let record = ReplacementRecord {
            event: event.clone(),
            redirected_to: match &destination {
                DamageTarget::Hero { player } => Some(*player),
                DamageTarget::Unit { .. } => None,
            },
            flickered: None,
        };
        finish(sink, &cand, &def, &record, fired);
        // R460: the new instance meets its destination's replacements in its own walk.
        return Some(LethalHitTo::Target(Box::new(destination)));
    }
    None
}

// Heals: would be healed (E5), into damage (E8)

// `EngineSink::converting` stops two Lifesteal converters looping (SURFACE §3, §6.5).

fn healed_ref_of(target: &DamageTarget) -> HealedRef {
    match target {
        DamageTarget::Hero { player } => HealedRef::Hero { player: *player },
        DamageTarget::Unit { instance } => HealedRef::Unit {
            instance_id: instance.id.clone(),
            controller: instance.controller,
        },
    }
}

/// E8: converts heals by its text now (a Trap face-up, R1487000).
fn converts_by_text(state: &GameState, cand: &Candidate) -> bool {
    if crate::scripts::flags_of(state, &cand.card).heal_to_damage != Some(true) {
        return false;
    }
    if cand.zone != CandidateZone::Field && cand.zone != CandidateZone::Backrow {
        return false;
    }
    !face_down_trap(state, cand)
}

/// E8: the heal becomes Pierce damage from the converter.
fn convert(sink: &mut EngineSink<'_>, converter: Option<CardInstance>, target: &DamageTarget, amount: i32) {
    sink.converting += 1;
    // R7346000: the hit is the converter's in the fuzz monitor's run record, a Trap's or a Field Spell's,
    // not the effect list of the Spell whose heal it replaced.
    // R8517000
    let frame = crate::causes::open_card(sink, converter.as_ref().map(|card| card.id.clone()), None);
    #[cfg(feature = "testkit")]
    let run_from = crate::testkit::seams::open_span(sink);
    #[cfg(feature = "testkit")]
    let judge = converter.clone();
    crate::damage::deal_damage(
        sink,
        DamageArgs {
            source: converter,
            target: target.clone(),
            amount,
            flags: Some(crate::damage::DamageFlags {
                ignore_armor: Some(true),
                ..Default::default()
            }),
        },
    );
    #[cfg(feature = "testkit")]
    crate::testkit::seams::close_source_span(sink, run_from, judge.as_ref());
    crate::causes::close(sink, frame);
    sink.converting -= 1;
}

/// E5's "would be healed" and E8's conversion, asked by every heal (`damage.rs`): true when replaced by its
/// stated amount as damage. A conversion in force first (active player's, then the other's), then the R68
/// walk over the target's enemies, by text or replacing now (a `lasting` may convert the rest of the turn).
pub fn healing_replaced(sink: &mut EngineSink<'_>, target: &DamageTarget, amount: i32) -> bool {
    if amount <= 0 || sink.converting >= DAMAGE_REDIRECT_CAP {
        return false;
    }
    if let DamageTarget::Unit { instance } = target
        && !crate::zones::acts_on_field(sink.state, instance)
    {
        return false;
    }
    let healed = match target {
        DamageTarget::Hero { player } => *player,
        DamageTarget::Unit { instance } => instance.controller,
    };

    for player in active_first(sink.state) {
        if player == healed {
            continue;
        }
        let state: &GameState = &*sink.state;
        let found = state.players[player]
            .mods
            .iter()
            .find(|each| {
                matches!(each.kind, ModifierKind::HealToDamage { .. })
                    && crate::mana::modifier_is_live(state, each)
            })
            .cloned();
        let Some(modifier) = found else {
            continue;
        };
        let ModifierKind::HealToDamage { converter_id } = &modifier.kind else {
            continue;
        };
        let converter = find_instance(sink.state, converter_id).cloned();
        convert(sink, converter, target, amount);
        return true;
    }

    let event = ReplacedEvent::Healed {
        target: healed_ref_of(target),
        amount,
    };
    let about = match target {
        DamageTarget::Unit { instance } => Some(instance.clone()),
        DamageTarget::Hero { .. } => None,
    };
    for mut cand in candidates(sink.state, about.as_ref(), ReplacementMoment::Healed) {
        if cand.controller == healed {
            continue;
        }
        if converts_by_text(sink.state, &cand) {
            let converter = live_or(sink.state, &cand.card);
            convert(sink, Some(converter), target, amount);
            return true;
        }
        let Some(def) = answering(sink.state, &cand, ReplacementMoment::Healed, &event) else {
            continue;
        };
        let fired = fire(sink, &mut cand);
        if def.instead.lasting == Some(InsteadLasting::ThisTurn) {
            let turn = sink.state.turn;
            crate::modifiers::add_modifier(
                sink,
                cand.controller,
                ModifierExpiry::ThisTurn { turn },
                ModifierKind::HealToDamage {
                    converter_id: cand.card.id.clone(),
                },
            );
        }
        let converter = live_or(sink.state, &cand.card);
        convert(sink, Some(converter), target, amount);
        let record = ReplacementRecord {
            event: event.clone(),
            redirected_to: None,
            flickered: None,
        };
        finish(sink, &cand, &def, &record, fired);
        return true;
    }
    false
}

// §4.5 step 1: would die (E5), flicker (E22)

/// R1081000: a Unit in the backrow dies as from a unit zone.
fn in_unit_zone(state: &GameState, card: &CardInstance) -> bool {
    crate::zones::in_units_row_or_standing(state, card)
}

/// R1875006 (Stinkyscape #138): `card` was killed (R42's credit) by combat damage, Cleave's included, in this
/// interaction (R5762001).
fn killed_in_combat(sink: &EngineSink<'_>, card: &CardInstance) -> bool {
    card.last_damaged_by.is_some()
        && crate::loop_cap::interaction_events(sink)
            .iter()
            .rev()
            .find_map(|event| match event {
                GameEvent::Damage {
                    target_id, combat, ..
                } if *target_id == card.id => Some(*combat),
                _ => None,
            })
            .unwrap_or(false)
}

/// What the would-die window leaves the state check.
pub enum WouldDie {
    /// The cards that still die.
    Die(Vec<CardInstance>),
    /// R1875006: a `resolveFirst` follow-up resolved first; the check starts over (R460).
    StartOver,
}

/// §4.5 step 1, before any card moves: a `wouldDie` replacement takes its controller's dying units in one
/// firing, flickering them (Classic #14's Radiant face) or resolving its follow-up first (`resolveFirst`,
/// Stinkyscape #138, R1875006), once a check (`resolved_first`, R460). R462: no Sacrifice (§6.3).
pub fn would_die_window(
    sink: &mut EngineSink<'_>,
    dying: &[CardInstance],
    resolved_first: &mut Vec<String>,
) -> WouldDie {
    let mut left: Vec<CardInstance> = dying.to_vec();
    if !left.iter().any(|card| in_unit_zone(sink.state, card)) {
        return WouldDie::Die(left);
    }
    for mut cand in candidates(sink.state, None, ReplacementMoment::WouldDie) {
        // R1884001: nor one resolving up this call: its follow-up's check (R460) would ask it again, for ever
        // if it is never spent.
        if resolved_first.contains(&cand.card.id) || sink.dying_replaced_by.contains(&cand.card.id) {
            continue;
        }
        let theirs: Vec<CardInstance> = left
            .iter()
            .filter(|card| in_unit_zone(sink.state, card) && card.controller == cand.controller)
            .cloned()
            .collect();
        if theirs.is_empty() {
            continue;
        }
        let event = ReplacedEvent::WouldDie {
            units: left
                .iter()
                .filter(|card| in_unit_zone(sink.state, card))
                .map(|card| DyingUnit {
                    instance_id: card.id.clone(),
                    controller: card.controller,
                    combat: killed_in_combat(sink, card).then_some(true),
                })
                .collect(),
        };
        let Some(def) = answering(sink.state, &cand, ReplacementMoment::WouldDie, &event) else {
            continue;
        };
        let fired = fire(sink, &mut cand);
        // R5453000: for I18 (testkit::seams).
        #[cfg(feature = "testkit")]
        crate::testkit::seams::record_hook_run(
            sink,
            &cand.card.id,
            crate::testkit::seams::HookRunKind::WouldDie,
        );
        if def.instead.resolve_first == Some(true) {
            resolved_first.push(cand.card.id.clone());
            let record = ReplacementRecord {
                event,
                redirected_to: None,
                flickered: None,
            };
            if let Some(resume) = spend(sink, &cand, &def, &record, fired) {
                sink.dying_replaced_by.push(cand.card.id.clone());
                crate::prompts::run_resume(
                    sink,
                    &resume,
                    crate::prompts::ResumeOptions {
                        controller: Some(cand.controller),
                        ..crate::prompts::ResumeOptions::default()
                    },
                );
                sink.dying_replaced_by.pop();
            }
            return WouldDie::StartOver;
        }
        let mut flickered: Vec<FlickeredCard> = Vec::new();
        for unit in &theirs {
            let record = FlickeredCard {
                instance_id: unit.id.clone(),
                def_id: unit.def_id.clone(),
                radiant: unit.radiant,
            };
            // B5 E22, R444: the `flicker` verb's flicker.
            if crate::effects::flicker::flicker_card(sink, unit) {
                flickered.push(record);
            }
        }
        // R460: these units no longer die.
        left.retain(|card| !theirs.iter().any(|theirs| theirs.id == card.id));
        // R460, R1884001: once a check, so an unspent card does not flicker a unit on every pass.
        resolved_first.push(cand.card.id.clone());
        let record = ReplacementRecord {
            event,
            redirected_to: None,
            flickered: Some(flickered),
        };
        finish(sink, &cand, &def, &record, fired);
    }
    WouldDie::Die(left)
}

/// R1849002 (Stinkyscape #105): whether this collected card is exiled instead, still destroyed (R4207000), by
/// a card acting on either side or, Radiant, its opponent's. Read before any card moves: a dying aura card
/// exiles itself too.
pub fn destroy_exiles(state: &GameState, card: &CardInstance) -> bool {
    if !state.may_have(crate::texts::Feature::destroyed_exiled)
        && !state.may_have(crate::texts::Feature::enemy_destroyed_exiled)
    {
        return false;
    }
    crate::wire::PLAYER_IDS.into_iter().any(|side| {
        crate::damage::acting_texts_of(state, side).iter().any(|source| {
            let flags = crate::scripts::flags_of(state, source);
            flags.destroyed_exiled == Some(true)
                || (flags.enemy_destroyed_exiled == Some(true) && source.controller != card.controller)
        })
    })
}

// Every move into a graveyard (E5)

fn redirect_to(exile: bool) -> GraveyardRedirect {
    if exile {
        GraveyardRedirect::Exile
    } else {
        GraveyardRedirect::LibraryBottom
    }
}

/// `zones::move_to_zone`'s check (SURFACE §6.6), after the card left its zone, so a dying Voidwalker takes
/// its own aura (Classic #50). A unit token never reaches a graveyard (R11, R462).
pub fn graveyard_redirect_for(state: &GameState, card: &CardInstance) -> Option<GraveyardRedirect> {
    if crate::zones::is_unit_token(state, card) {
        return None;
    }
    let event = ReplacedEvent::ToGraveyard {
        instance_id: card.id.clone(),
        def_id: card.def_id.clone(),
        owner: card.owner,
        from: card.zone.z().as_str().to_string(),
    };
    for cand in candidates(state, Some(card), ReplacementMoment::ToGraveyard) {
        let Some(def) = answering(state, &cand, ReplacementMoment::ToGraveyard, &event) else {
            continue;
        };
        // R80: a full library refuses the card, which goes on toward later ones.
        if def.instead.to == Some(InsteadTo::BottomOfLibrary)
            && crate::query::room_in(state, card.owner, crate::zones::OffFieldZone::Library) == 0
        {
            continue;
        }
        // R460: the first that applies wins.
        return Some(redirect_to(def.instead.to == Some(InsteadTo::Exile)));
    }
    None
}

// "A friendly unit is targeted" (E5, E9)

/// B5 E5, E9: `by` has chosen `target`, an enemy unit, to attack (§4.2 step 2) or pick (§10.5 step 1). Its
/// controller's first interposer (Classic #33 Joro, from the hand) is summoned (no Cry, summoning sick; GIGA
/// per R4990000) and takes it. A random pick, "all" effect or forced attack (R121) never comes.
pub fn answer_targeting(
    sink: &mut EngineSink<'_>,
    target: &CardInstance,
    by: PlayerId,
    what: TargetedWhat,
) -> Option<CardInstance> {
    let defender = target.controller;
    if by == defender || !crate::zones::acts_on_field(sink.state, target) {
        return None;
    }
    let event = ReplacedEvent::Targeted {
        instance_id: target.id.clone(),
        controller: defender,
        by,
        what,
        source: None,
    };
    for cand in candidates(sink.state, Some(target), ReplacementMoment::Targeted) {
        if cand.controller != defender {
            continue;
        }
        let Some(def) = answering(sink.state, &cand, ReplacementMoment::Targeted, &event) else {
            continue;
        };
        let mut card = cand.card.clone();
        // §3.2, R64, R688: summoned, not played, into the leftmost empty, unreserved unit zone (unlocked
        // first); R4990000: a GIGA one's leftmost fit.
        let Some(slot) = crate::giga::summon_anchor(sink.state, defender, &card) else {
            continue;
        };
        let held_at = sink.state.players[defender]
            .hand
            .iter()
            .position(|held| held.id == card.id);
        let seen = crate::revealed_hand::is_marked(sink.state, defender, &card.id);
        crate::zones::remove_from_any_zone(sink.state, &mut card);
        if !crate::zones::place_on_field(sink.state, &mut card, slot, Default::default()) {
            // R4990000: a refused placement answers nothing; a card from the hand goes back.
            if let Some(at) = held_at {
                // R7599000: seen where it was, it stays seen.
                if seen {
                    crate::revealed_hand::remark(sink.state, defender, &card.id);
                }
                sink.state.players[defender].hand.insert(at, card);
            }
            continue;
        }
        let turn = sink.state.turn;
        if let Some(placed) = find_instance_mut(sink.state, &card.id) {
            placed.summoned_turn = Some(turn);
        }
        sink.events.push(GameEvent::Summoned {
            player: defender,
            instance_id: card.id.clone(),
            def_id: card.def_id.clone(),
            row: slot.row,
            lane: slot.lane,
            former_id: None,
            source_id: None,
            arrived_during: None,
            exits_from: None,
            creator: None,
            via: None,
        });
        // R783010: a Crater Joro Locks its zone.
        crate::crater::lock_on_arrival(sink, &card.id);
        sink.events.push(GameEvent::Redirected {
            what: match what {
                TargetedWhat::Attack => RedirectWhat::Attack,
                TargetedWhat::Target => RedirectWhat::Target,
            },
            from_id: target.id.clone(),
            to_id: card.id.clone(),
            by_instance_id: Some(card.id.clone()),
        });
        let record = ReplacementRecord {
            event: event.clone(),
            redirected_to: None,
            flickered: None,
        };
        finish(sink, &cand, &def, &record, false);
        return Some(live_or(sink.state, &card));
    }
    None
}
