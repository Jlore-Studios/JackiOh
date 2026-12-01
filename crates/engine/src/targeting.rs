//! Who may be targeted, at what cost (docs/classic-sets.md B5 E5, E35; R450): pure reads that declarations,
//! prompts and attack interception (§4.2 step 2) share, so greying and refusal are one rule (§10.2).
//!
//! Targeting is choosing (R450): a declared `target` or a `target` prompt's answer; random, "all", Tribute,
//! hand and zone picks are not.
//!
//! These reads take the state (SURFACE §4), which scripts are looked up through (`scripts::script_of`,
//! SURFACE §6.6).

use crate::script::{HookArgs, ReplacementMoment, ReplacementWhere, Script, TargetedReplacement};
use crate::state::{CardInstance, EngineError, GameState, find_instance};
use crate::wire::{CardType, PlayerId, Selection, TargetAim, TargetDecl, opponent_of};

/// One face's cost, the card as "this" (§10.9).
fn face_cost(script: &Script, state: &GameState, self_: &CardInstance) -> i32 {
    let Some(hook) = &script.targeting_discards else {
        return 0;
    };
    let count = hook(HookArgs {
        state,
        self_,
        radiant: self_.radiant,
    });
    count.max(0)
}

/// R102: a fusion takes its strictest cost; `radiant`: the text's face (R1850000).
fn fused_cost(state: &GameState, self_: &CardInstance, def_id: &str, radiant: bool) -> i32 {
    let Some(parts) = crate::catalog::fused_id_parts(Some(state), def_id) else {
        let entry = crate::scripts::scripts_ref(state, def_id);
        return face_cost(if radiant { &entry.radiant } else { &entry.base }, state, self_);
    };
    parts
        .iter()
        .map(|part| fused_cost(state, self_, part, radiant))
        .fold(0, i32::max)
}

/// B5 E5, Classic #89: discards to target this field card now; Vanilla (§6.3, R115) and face-down (R1487000)
/// cost none.
pub fn targeting_discards_of(state: &GameState, card: &CardInstance) -> i32 {
    if card.vanilla
        || !crate::zones::acts_on_field(state, card)
        || crate::preview::lasting_text_dormant(state, card)
    {
        return 0;
    }
    // R102, R1850000, R2271001: the run text's cost.
    let (text_def_id, text_radiant) = crate::subsystems::unit_text::text_def_of(card);
    if crate::catalog::fused_id_parts(Some(state), text_def_id).is_some() {
        return fused_cost(state, card, text_def_id, text_radiant);
    }
    face_cost(&crate::scripts::script_of(state, card), state, card)
}

/// R450: `chooser` can pay outside `leaving` (the played card); binds both players.
pub fn can_pay_to_target(
    state: &GameState,
    chooser: PlayerId,
    card: &CardInstance,
    leaving: Option<&str>,
) -> bool {
    let cost = targeting_discards_of(state, card);
    if cost == 0 {
        return true;
    }
    let others = state.players[chooser]
        .hand
        .iter()
        .filter(|held| Some(held.id.as_str()) != leaving)
        .count() as i32;
    others >= cost
}

/// R450, E35: whether `source` may target `candidate` at all.
pub fn may_target(
    state: &GameState,
    chooser: PlayerId,
    source: Option<&CardInstance>,
    candidate: &CardInstance,
    leaving: Option<&str>,
) -> bool {
    if crate::restrictions::spell_cannot_reach(state, source, candidate) {
        return false;
    }
    can_pay_to_target(state, chooser, candidate, leaving)
}

/// Hand-answering "targeted" replacements.
fn hand_interpositions(state: &GameState, card: &CardInstance) -> Vec<TargetedReplacement> {
    crate::scripts::script_of(state, card)
        .replacements
        .iter()
        .filter(|entry| {
            entry.on == ReplacementMoment::Targeted && entry.where_ == Some(ReplacementWhere::Hand)
        })
        .cloned()
        .collect()
}

/// Classic #33 Joro, R450: answers from hand (§4.2 step 2 reads it too).
pub fn interposes_from_hand(state: &GameState, card: &CardInstance) -> bool {
    !hand_interpositions(state, card).is_empty()
}

/// R651: answers this source; `by: "spell"` only Spells.
fn answers_source(state: &GameState, card: &CardInstance, source: Option<CardType>) -> bool {
    hand_interpositions(state, card)
        .iter()
        .any(|def| def.by.is_none() || source == Some(CardType::Spell))
}

/// Classic #33 Joro, R450: the first hand card answering this source (R651) when `targeted` is the opponent's
/// field unit, with room (`giga::summon_anchor`, R4990000).
pub fn interceptor_for<'a>(
    state: &'a GameState,
    chooser: PlayerId,
    targeted: &CardInstance,
    source: Option<CardType>,
) -> Option<&'a CardInstance> {
    // R1081000: a backrow-standing Unit counts.
    if !crate::zones::in_units_row_or_standing(state, targeted) || crate::zones::is_buried(state, targeted) {
        return None;
    }
    let defender = targeted.controller;
    if defender != opponent_of(chooser) {
        return None;
    }
    state.players[defender].hand.iter().find(|card| {
        interposes_from_hand(state, card)
            && answers_source(state, card, source)
            && crate::giga::summon_anchor(state, defender, card).is_some()
    })
}

/// R450: discards `picks` cost (repeats count).
pub fn targeting_discards_for(
    state: &GameState,
    picks: &[Selection],
    targeting: Option<&dyn Fn(usize) -> bool>,
) -> i32 {
    let mut total = 0;
    for (index, pick) in picks.iter().enumerate() {
        if let Some(targeting) = targeting
            && !targeting(index)
        {
            continue;
        }
        let Selection::Instance { instance_id } = pick else {
            continue;
        };
        if let Some(card) = find_instance(state, instance_id) {
            total += targeting_discards_of(state, card);
        }
    }
    total
}

/// R450, R682: `required` discards are payable outside `keep` (the played card, §10.5 step 1, hand picks);
/// `Err`: refusal (SURFACE §4.4.9). Random at pay time.
pub fn why_targeting_discards_unpayable(
    state: &GameState,
    player: PlayerId,
    required: i32,
    keep: &[String],
) -> Result<(), EngineError> {
    if required <= 0 {
        return Ok(());
    }
    let held = state.players[player]
        .hand
        .iter()
        .filter(|card| !keep.contains(&card.id))
        .count() as i32;
    if held >= required {
        return Ok(());
    }
    Err(EngineError::new(format!(
        "targeting that costs {required} discard{}, and you hold {held} card{}",
        if required == 1 { "" } else { "s" },
        if held == 1 { "" } else { "s" },
    )))
}

/// R656: a declaration's aim, "help" or "harm".
pub fn target_aim(decl: &TargetDecl) -> TargetAim {
    decl.aim.unwrap_or(TargetAim::Harm)
}
