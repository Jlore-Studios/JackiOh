//! A state another build saved: whether this one can play it on.

use std::collections::BTreeMap;

use jackioh_engine::replay::fnv1a32_utf16;

use super::bot::is_strength;
use super::combat::Warband;
use super::content::{BgContent, BgEffect, BgRule};
use super::fights::bodies_of;
use super::{BgCard, BgSeat, BgState};

/// Names what `content` says, for a host to keep beside the state it saves.
pub fn bg_content_version(content: &BgContent) -> String {
    fnv1a32_utf16(&serde_json::to_string(content).unwrap_or_default())
}

/// R9256003: whether a lobby saved under the content `saved` plays on. Counted rules and held effects are kept by
/// place and by value, so one saved with any plays on only under the content it was saved with.
pub fn bg_resumes(state: &BgState, saved: &str, content: &BgContent) -> bool {
    bg_knows(state, content)
        && (saved == bg_content_version(content) || state.seats.iter().all(counts_nothing))
}

fn counts_nothing(own: &BgSeat) -> bool {
    own.power_counts.is_empty()
        && own.later.is_empty()
        && own.next_combat.is_empty()
        && own.augments.iter().all(|held| held.counts.is_empty())
        && own.cards().all(|card| card.counts.is_empty())
}

/// Whether this build has every card, hero, augment, counted rule and bot strength `state` holds. A host asks it of a lobby saved
/// by an earlier build and voids the lobby on `false`: rules read an entry that is gone as one that does nothing.
pub fn bg_knows(state: &BgState, content: &BgContent) -> bool {
    state.pool.keys().all(|id| content.units.contains_key(id))
        && state.seats.iter().all(|own| knows_seat(own, content))
        && state
            .fights
            .iter()
            .all(|fight| knows_warband(&fight.input.p1, content) && knows_warband(&fight.input.p2, content))
}

fn knows_seat(own: &BgSeat, content: &BgContent) -> bool {
    let hero = match &own.hero {
        Some(id) => content
            .heroes
            .get(id)
            .is_some_and(|hero| counted(&own.power_counts, &hero.power.rules)),
        None => own.hero_offer.iter().all(|id| content.heroes.contains_key(id)),
    };
    hero && own.bot.is_none_or(is_strength)
        && own.cards().all(|card| knows_card(card, content))
        && own.augments.iter().all(|held| {
            content
                .augments
                .get(&held.id)
                .is_some_and(|augment| counted(&held.counts, &augment.rules))
        })
        && own
            .offer
            .iter()
            .flat_map(|offer| &offer.options)
            .all(|id| content.augments.contains_key(id))
        && own.foe_units.iter().all(|id| content.units.contains_key(id))
        && own
            .later
            .iter()
            .flat_map(|later| &later.effects)
            .chain(&own.next_combat)
            .all(|effect| knows_effect(effect, content))
        && own
            .fielded
            .iter()
            .all(|fielded| knows_warband(&fielded.warband, content))
}

fn knows_card(card: &BgCard, content: &BgContent) -> bool {
    if !card.worn.iter().all(|worn| content.units.contains_key(&worn.id)) {
        return false;
    }
    if card.will.iter().any(|will| !content.spells.contains_key(will)) {
        return false;
    }
    if card
        .eaten
        .iter()
        .any(|meal| !content.units.contains_key(&meal.id))
    {
        return false;
    }
    if let Some(unit) = content.units.get(&card.id) {
        return counted(&card.counts, unit.rules_of(card.radiant));
    }
    if let Some(entry) = content.backrow.get(&card.id) {
        // Either face: its owner's augments say which one it shows (`BgPassive::RadiantFields`).
        return [false, true]
            .into_iter()
            .any(|radiant| counted(&card.counts, entry.rules_of(radiant)));
    }
    content.spells.contains_key(&card.id)
}

/// Whether each count is still of a rule that counts.
fn counted(counts: &BTreeMap<usize, i32>, rules: &[BgRule]) -> bool {
    counts
        .keys()
        .all(|index| rules.get(*index).is_some_and(BgRule::counts))
}

fn knows_effect(effect: &BgEffect, content: &BgContent) -> bool {
    match effect {
        BgEffect::Add { card, .. } => content.units.contains_key(card) || content.spells.contains_key(card),
        BgEffect::Will { card, .. } => content.spells.contains_key(card),
        BgEffect::Opening { card, .. } => is_a_spells(card, content),
        BgEffect::Later { effects, .. }
        | BgEffect::NextCombat { effects }
        | BgEffect::Letter { effects, .. } => effects.iter().all(|effect| knows_effect(effect, content)),
        BgEffect::CastOne { cards } => cards.iter().all(|card| content.spells.contains_key(card)),
        _ => true,
    }
}

/// A warband names catalog cards, each the body of an entry.
fn knows_warband(warband: &Warband, content: &BgContent) -> bool {
    bodies_of(warband).all(|card| content.unit_of_def(card).is_some())
        && warband
            .backrow
            .iter()
            .all(|card| content.backrow.values().any(|entry| entry.def == card.card))
        && warband
            .opening
            .iter()
            .all(|spell| is_a_spells(&spell.card, content))
}

/// Whether the catalog card `def` is the body of a tavern spell.
fn is_a_spells(def: &str, content: &BgContent) -> bool {
    content.spells.values().any(|spell| spell.def == def)
}
