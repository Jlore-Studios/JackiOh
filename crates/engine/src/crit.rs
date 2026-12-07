//! Crit X (Vainglorious, tracker #5865; `docs/vainglorious-set.md` E1). A hit whose source reads Crit above 0
//! rolls once, at §4.4 step 0, to critically strike: `CRIT_MULTIPLIER` times the damage, with Pierce, and
//! `crit` on its `damage` event (R5865000). Bad Luck Protection lowers the bottom of the chance with each
//! miss (R5865001), a sure crit skips the roll (R5865002), and Lucky rolls again (R5865003). No draw is taken
//! at Crit 0 or on a sure crit, so a game with no Crit replays as before.

use crate::config::{CRIT_MULTIPLIER, CRIT_SURE_AT};
use crate::damage::DamageFlags;
use crate::script::EngineSink;
use crate::state::{CardInstance, GameState, find_instance, find_instance_mut};
use crate::wire::{KeywordKind, ZoneName};

/// R5865000: the card's Crit X now, every entry it reads through the layers summed (printed, given, an
/// aura's), 0 without.
pub fn crit_on(state: &GameState, card: &CardInstance) -> i32 {
    let keywords = crate::layers::unit_view(state, card).keywords;
    crate::tuning::numbered_sum(&keywords, KeywordKind::Crit)
        .unwrap_or(0)
        .max(0)
}

/// R5865001: what the card's misses have taken off the bottom of its chance, read where it stands now.
pub fn crit_spent_of(state: &GameState, card: &CardInstance) -> i32 {
    find_instance(state, &card.id)
        .unwrap_or(card)
        .crit_spent
        .unwrap_or(0)
}

/// R5865001: the chance of the card's next roll, out of 1: X over `CRIT_SURE_AT` less what its misses spent,
/// 1 once X reaches that bottom number, 0 at Crit 0.
pub fn crit_chance(state: &GameState, card: &CardInstance) -> f64 {
    let x = crit_on(state, card);
    if x <= 0 {
        return 0.0;
    }
    let bottom = CRIT_SURE_AT - crit_spent_of(state, card);
    if x >= bottom {
        return 1.0;
    }
    f64::from(x) / f64::from(bottom)
}

/// R5865000: whether a hit rolls at all: it has a source and is no Burn or Toxic tick (R3540001's `via`).
fn may_crit(flags: Option<&DamageFlags>) -> bool {
    !flags.is_some_and(|flags| matches!(flags.via, Some(KeywordKind::Burn | KeywordKind::Toxic)))
}

/// R5865001: the roller keeps its count only where it acts: on the field or resolving.
fn keeps_count(card: &CardInstance) -> bool {
    matches!(card.zone.z(), ZoneName::Field | ZoneName::Resolving)
}

/// R5865000: whether a hit's crit is still to settle: not yet settled, and either a sure crit (R5865002) or
/// from a source that reads Crit above 0. A hit from any other source is untouched, so its flags and every
/// game without Crit stay as they were.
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

/// §4.4 step 0 (R5865000): whether a hit `settles_crit` holds for crits, drawing from the match rng only for a
/// chance strictly between 0 and 1. A sure crit (R5865002) crits and leaves the count; a roll's miss adds X
/// to it, a crit clears it (R5865001); Lucky keeps any crit of its extra rolls, Unlucky any miss (R5865003).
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
    let crit = if chance >= 1.0 {
        true
    } else {
        let luck = crate::query::lucky_on(sink.state, source);
        sink.rng.lucky(luck, |rng| rng.chance(chance), |a, b| a || b)
    };
    let spent = crit_spent_of(sink.state, source);
    if let Some(card) = find_instance_mut(sink.state, &source.id)
        && keeps_count(card)
    {
        card.crit_spent = if crit { None } else { Some(spent + x) };
    }
    crit
}

/// R5865000: a crit's amount.
pub fn crit_amount(amount: i32) -> i32 {
    amount.saturating_mul(CRIT_MULTIPLIER)
}
