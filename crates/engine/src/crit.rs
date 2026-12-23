//! Crit X, §4.4 step 0 (R5865000 to R5865003). No draw at Crit 0 or on a sure crit.

use crate::config::{CRIT_MULTIPLIER, CRIT_SURE_AT, ROLL_EXPECTED_SCALE};
use crate::damage::DamageFlags;
use crate::script::EngineSink;
use crate::state::{CardInstance, GameState, find_instance, find_instance_mut};
use crate::wire::{GameEvent, Keyword, KeywordKind, ZoneName};

/// R5865000: the card's Crit X through the layers, 0 without.
pub fn crit_on(state: &GameState, card: &CardInstance) -> i32 {
    crit_on_in(&crate::layers::unit_view(state, card).keywords)
}

/// `crit_on` over the card's layered keywords, already read.
pub fn crit_on_in(keywords: &[Keyword]) -> i32 {
    crate::tuning::numbered_sum(keywords, KeywordKind::Crit)
        .unwrap_or(0)
        .max(0)
}

/// R5865001: what its misses took off the bottom of its chance.
pub fn crit_spent_of(state: &GameState, card: &CardInstance) -> i32 {
    find_instance(state, &card.id)
        .unwrap_or(card)
        .crit_spent
        .unwrap_or(0)
}

/// R5865001: the next roll's chance, out of 1.
pub fn crit_chance(state: &GameState, card: &CardInstance) -> f64 {
    crit_chance_in(state, card, &crate::layers::unit_view(state, card).keywords)
}

/// `crit_chance` over the card's layered keywords, already read.
pub fn crit_chance_in(state: &GameState, card: &CardInstance, keywords: &[Keyword]) -> f64 {
    let x = crit_on_in(keywords);
    if x <= 0 {
        return 0.0;
    }
    let bottom = CRIT_SURE_AT - crit_spent_of(state, card);
    if x >= bottom {
        return 1.0;
    }
    f64::from(x) / f64::from(bottom)
}

/// No Burn or Toxic tick rolls (R3540001's `via`).
fn may_crit(flags: Option<&DamageFlags>) -> bool {
    !flags.is_some_and(|flags| matches!(flags.via, Some(KeywordKind::Burn | KeywordKind::Toxic)))
}

/// R5865001: the count is kept on the field or resolving.
fn keeps_count(card: &CardInstance) -> bool {
    matches!(card.zone.z(), ZoneName::Field | ZoneName::Resolving)
}

/// Whether a hit's crit is still to settle: a sure crit (R5865002) or a source with Crit above 0.
pub(crate) fn settles_crit(
    state: &GameState,
    source: Option<&CardInstance>,
    flags: Option<&DamageFlags>,
) -> bool {
    if flags.is_some_and(|flags| flags.crit_rolled) {
        return false;
    }
    if flags.is_some_and(|flags| flags.crit == Some(true)) {
        return true;
    }
    may_crit(flags) && source.is_some_and(|source| crit_on(state, source) > 0)
}

/// Whether the hit crits, drawing only for a chance strictly between 0 and 1 (R5865001, R5865003).
pub(crate) fn rolls_crit(
    sink: &mut EngineSink<'_>,
    source: Option<&CardInstance>,
    flags: Option<&DamageFlags>,
) -> bool {
    if flags.is_some_and(|flags| flags.crit == Some(true)) {
        return true;
    }
    let Some(source) = source else {
        return false;
    };
    let x = crit_on(sink.state, source);
    if x <= 0 {
        return false;
    }
    let chance = crit_chance(sink.state, source);
    // R8850000: the odds this hit crits.
    let mut odds = 1.0;
    // R5865312: infinite luck crits without a roll.
    let crit = if chance >= 1.0 || crate::query::has_infinite_luck(sink.state, source.controller) {
        true
    } else {
        let luck = crate::query::lucky_on(sink.state, source);
        odds = crate::wire::stats::lucky_chance(chance, luck);
        let crit = sink.rng.lucky(luck, |rng| rng.chance(chance), |a, b| a || b);
        // R5865402: a drawn miss is an Unlucky outcome.
        if !crit {
            crate::unlucky::note_unlucky(sink, source.controller, Some(source));
        }
        crit
    };
    let spent = crit_spent_of(sink.state, source);
    if let Some(card) = find_instance_mut(sink.state, &source.id)
        && keeps_count(card)
    {
        card.crit_spent = if crit { None } else { Some(spent + x) };
    }
    // R7781009.
    sink.events.push(GameEvent::CritRolled {
        player: source.controller,
        instance_id: source.id.clone(),
        def_id: source.def_id.clone(),
        crit,
        odds: (x < CRIT_SURE_AT).then_some((odds * ROLL_EXPECTED_SCALE as f64).round() as i32),
    });
    crit
}

/// A crit's amount.
pub fn crit_amount(amount: i32) -> i32 {
    amount.saturating_mul(CRIT_MULTIPLIER)
}
