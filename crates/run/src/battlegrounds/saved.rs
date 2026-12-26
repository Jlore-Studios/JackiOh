//! A state another build saved: whether this one can play it on.

use std::collections::BTreeMap;

use super::bot::is_strength;
use super::combat::Warband;
use super::content::{BgContent, BgEffect, BgRule};
use super::{BgCard, BgSeat, BgState};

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
    counts.keys().all(|index| {
        rules
            .get(*index)
            .is_some_and(|rule| rule.every.is_some() || rule.once.is_some())
    })
}

fn knows_effect(effect: &BgEffect, content: &BgContent) -> bool {
    match effect {
        BgEffect::Add { card, .. } => content.units.contains_key(card) || content.spells.contains_key(card),
        BgEffect::Later { effects, .. }
        | BgEffect::NextCombat { effects }
        | BgEffect::Letter { effects, .. } => effects.iter().all(|effect| knows_effect(effect, content)),
        _ => true,
    }
}

/// A warband names catalog cards, each the body of an entry.
fn knows_warband(warband: &Warband, content: &BgContent) -> bool {
    warband
        .units
        .iter()
        .all(|unit| content.unit_of_def(&unit.card).is_some())
        && warband
            .backrow
            .iter()
            .all(|card| content.backrow.values().any(|entry| entry.def == card.card))
}
