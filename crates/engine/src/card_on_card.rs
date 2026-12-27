//! The card-on-card verbs' standing rules (#1850), each a whole step of every state check (§4.5) before death
//! collection, after which the check starts over:
//!
//!  - R1850003: a held card comes back once its holder has left;
//!  - R1865000: a hand card set aside beneath another is exiled instead;
//!  - R1850002: an exile aura exiles every card on the field it reaches;
//!  - R1850005: a `radiant_at_keywords` permanent turns Radiant at N keywords.
//!
//! Each answers true only when it changed something.

use crate::config::{BACKROW_ZONES, UNIT_ZONES};
use crate::effects::move_::matches_cost;
use crate::effects::summon::summon_existing_card;
use crate::effects::targets::cards_in_scope_aimed;
use crate::resolve::{HookOptions, make_context};
use crate::script::EngineSink;
use crate::state::{CardInstance, GameState, HeldCard, find_instance};
use crate::texts::Feature;
use crate::wire::{KeywordKind, TargetAim, ZoneName};

/// R1850003: whether `held`'s holder has left the field since, or never landed; beneath a pile (§3.2) or
/// Dormant (R1839000) it still holds.
fn holder_gone(sink: &EngineSink<'_>, held: &HeldCard) -> bool {
    crate::stays::left_field_after(sink.state, held.holder_mark, &held.holder_id)
        || !find_instance(sink.state, &held.holder_id)
            .is_some_and(|holder| holder.zone.z() == ZoneName::Field)
}

/// R1850003: summon every held card whose holder is gone, in taking order, at R64's placement, sick, no Cry
/// (R1). One with no zone, a set-aside hand card (R1865000) or one only a Death that did not run returns
/// (R5347000) is exiled.
pub fn release_held(sink: &mut EngineSink<'_>) -> bool {
    let Some(held) = sink.state.held.as_ref() else {
        return false;
    };
    let gone: Vec<bool> = held.iter().map(|entry| holder_gone(sink, entry)).collect();
    if !gone.contains(&true) {
        return false;
    }
    let mut released: Vec<HeldCard> = Vec::new();
    let mut kept: Vec<HeldCard> = Vec::new();
    for (entry, gone) in sink.state.held.take().into_iter().flatten().zip(gone) {
        if gone {
            released.push(entry);
        } else {
            kept.push(entry);
        }
    }
    sink.state.held = if kept.is_empty() { None } else { Some(kept) };
    for entry in released {
        // R1865000: exiled as the printed card (R215). R5347000: so is one only its holder's Death returns.
        if entry.exile_on_release == Some(true) || entry.at_death == Some(true) {
            let mut card = entry.card;
            crate::zones::reset_instance(&mut card);
            crate::zones::exile_to_pile(sink, card);
            continue;
        }
        let summoned = {
            let mut ctx = make_context(
                sink,
                None,
                HookOptions {
                    controller: Some(entry.to),
                    ..HookOptions::default()
                },
            );
            summon_existing_card(&mut ctx, &entry.card, entry.to)
        };
        if summoned.is_none() {
            crate::zones::exile_to_pile(sink, entry.card);
        }
    }
    true
}

/// The permanents with an exile aura, and the not-yet-Radiant with a keyword count, in R68's board order.
/// Copies no card: every state check pass walks the whole board here.
fn standing_rules(state: &GameState) -> (Vec<String>, Vec<(String, i32)>) {
    let mut exilers: Vec<String> = Vec::new();
    let mut risers: Vec<(String, i32)> = Vec::new();
    if !state.may_have(Feature::exile_auras) && !state.may_have(Feature::radiant_at_keywords) {
        return (exilers, risers);
    }
    for player in [state.active, state.active.opponent()] {
        let side = &state.players[player];
        let tops = side
            .units
            .iter()
            .take(UNIT_ZONES as usize)
            .filter_map(|pile| pile.as_ref().and_then(|pile| pile.first()));
        let backrow = side
            .backrow
            .iter()
            .take(BACKROW_ZONES as usize)
            .filter_map(Option::as_ref);
        for card in tops.chain(backrow) {
            // R1487000, R1839000: a face-down or Dormant card's lasting text is off.
            if !crate::scripts::read_text(state, card, |text| {
                text.has(Feature::exile_auras) || text.has(Feature::radiant_at_keywords)
            }) || crate::preview::lasting_text_off(state, card)
            {
                continue;
            }
            let script = crate::scripts::script_of(state, card);
            if !script.exile_auras.is_empty() {
                exilers.push(card.id.clone());
            }
            if let Some(needed) = script
                .radiant_at_keywords
                .map(|goal| crate::params::declared_or(state, card, "goal", goal))
                && !card.radiant
            {
                risers.push((card.id.clone(), needed));
            }
        }
    }
    (exilers, risers)
}

/// R1850002, R1850005: every permanent's standing rules, exile auras first; true when one changed something.
pub fn standing_text(sink: &mut EngineSink<'_>) -> bool {
    let (exilers, risers) = standing_rules(sink.state);
    (!exilers.is_empty() && exile_by_auras(sink, &exilers))
        || (!risers.is_empty() && radiant_by_keywords(sink, &risers))
}

/// R1850002: each of `sources`' exile auras exiles what it reaches, in walk order. Never itself, a face-down
/// card (its cost is hidden) or a keyword kind it spares.
fn exile_by_auras(sink: &mut EngineSink<'_>, sources: &[String]) -> bool {
    let mut changed = false;
    for id in sources {
        let Some(source) = find_instance(sink.state, id).cloned() else {
            continue;
        };
        if !crate::zones::acts_on_field(sink.state, &source) {
            continue;
        }
        let auras = crate::scripts::script_of(sink.state, &source).exile_auras.clone();
        let reached: Vec<CardInstance> = {
            // `make_context` takes the controller from the source.
            let ctx = make_context(sink, Some(&source), HookOptions::default());
            let mut reached: Vec<CardInstance> = Vec::new();
            for aura in &auras {
                for card in cards_in_scope_aimed(&ctx, &aura.scope, TargetAim::Harm) {
                    if card.id == source.id
                        || crate::preview::is_face_down(ctx.state, &card)
                        || reached.iter().any(|other| other.id == card.id)
                        || aura
                            .cost
                            .as_ref()
                            .is_some_and(|filter| !matches_cost(&ctx, &card, filter))
                        || aura
                            .not_keywords
                            .iter()
                            .any(|kind| crate::layers::unit_has(ctx.state, &card, *kind))
                    {
                        continue;
                    }
                    reached.push(card);
                }
            }
            reached
        };
        for card in reached {
            let Some(live) = find_instance(sink.state, &card.id).cloned() else {
                continue;
            };
            // R9131021: else the check starts over for ever on a card that stays.
            if !crate::zones::acts_on_field(sink.state, &live)
                || crate::zones::cant_be_exiled(sink.state, &live)
            {
                continue;
            }
            crate::zones::exile_to_pile(sink, live);
            changed = true;
        }
    }
    changed
}

/// R1850005: `card`'s distinct keywords.
pub fn keyword_kinds(state: &GameState, card: &CardInstance) -> i32 {
    let mut kinds: Vec<KeywordKind> = Vec::new();
    for keyword in crate::layers::keywords_of(state, card) {
        if !kinds.contains(&keyword.kind()) {
            kinds.push(keyword.kind());
        }
    }
    crate::capped_i32(kinds.len())
}

/// R1850005: each of `rising` whose distinct keyword kinds (§10.4) reach its N is made Radiant.
fn radiant_by_keywords(sink: &mut EngineSink<'_>, rising: &[(String, i32)]) -> bool {
    let mut changed = false;
    for (id, needed) in rising {
        let Some(card) = find_instance(sink.state, id).cloned() else {
            continue;
        };
        if keyword_kinds(sink.state, &card) < *needed {
            continue;
        }
        let mut ctx = make_context(sink, Some(&card), HookOptions::default());
        changed |= crate::effects::radiant::make_radiant(&mut ctx, &card);
    }
    changed
}
