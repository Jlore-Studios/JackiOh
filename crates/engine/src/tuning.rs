//! Degrade and Upgrade's lasting changes to a card (B3.4, R386), written by `effects::tune` and kept through
//! every zone (R78 leaves them). Echo, Activate, Tribute and X are read through `tuned_count`, the numbered
//! `Keyword`s in the layers (§10.4, `tuned_keywords`).
//!
//! `attack`/`health` are deltas beside the layer-4 buffs (max health on the field, the entering face
//! elsewhere, B3.4 rule 6); `x` and `numbers` count steps per keyword, X or declared number (each
//! `TUNE_X_STEP` or the number's own); `set` is KY's Constant's; `taken` what End Times' countdown took off
//! its price since last use (R4828000). Number keys are camelCase, keyword keys capitalised, so never shared.
//! The cost change is `costMod` (R65).

use indexmap::IndexMap;

use crate::config::{TUNE_MIN_AMOUNT, UNLUCKY_TUNED_FLOOR};
use crate::state::CardInstance;
use crate::wire::{Keyword, KeywordKind, Tuning};

/// B3.4: the least a tuned number may come to.
pub const TUNED_FLOOR: i32 = TUNE_MIN_AMOUNT;

/// B3.4 rule 3: the tuning key of an X-cost card's X (`x_of`).
pub const X_KEY: &str = "X";

/// B3.4 rule 3: the numbered `Keyword`s the layers tune. Brittle is also a count once started; Spell Damage
/// is E6's; R5236005 Durability's X and R5236021 Unlucky's, alone tuned from 0.
pub const LAYERED_NUMBERED_KEYWORDS: &[KeywordKind] = &[
    KeywordKind::Armor,
    KeywordKind::Lucky,
    KeywordKind::Brittle,
    KeywordKind::SpellDamage,
    KeywordKind::Durability,
    KeywordKind::Unlucky,
    KeywordKind::Crit,
];

/// R5236020, R5236021: the kinds whose entries sum across sources (§6.1, §10.4): Armor, Lucky, Unlucky (which
/// Lucky offsets), Durability (R5359004) and Crit (R5865000); a fusion sums each too (R5359002).
pub fn sums_across_sources(kind: KeywordKind) -> bool {
    matches!(
        kind,
        KeywordKind::Armor
            | KeywordKind::Lucky
            | KeywordKind::Unlucky
            | KeywordKind::Durability
            | KeywordKind::Crit
    )
}

/// R5236021: a card's Unlucky now: printed (or set by KY's Constant) moved by its steps, a Nerf adding one to
/// a card printing none, never below `UNLUCKY_TUNED_FLOOR`.
pub fn unlucky_of(instance: &CardInstance, printed: i32) -> i32 {
    let key = KeywordKind::Unlucky.as_str();
    let tuning = instance.tuning.as_ref();
    let set = tuning
        .and_then(|t| t.set.as_ref())
        .and_then(|set| set.get(key))
        .copied();
    let step = tuning
        .and_then(|t| t.x.as_ref())
        .and_then(|x| x.get(key))
        .copied()
        .unwrap_or(0);
    UNLUCKY_TUNED_FLOOR.max(set.unwrap_or(printed) + step)
}

/// B3.4, R386: a numbered keyword or X now: printed (or `tuning.set`) moved by its `key` steps, at least
/// `TUNED_FLOOR`; an unprinted (0) number stays 0.
pub fn tuned_count(instance: &CardInstance, key: &str, printed: i32) -> i32 {
    tuned_count_with_min(instance, key, printed, TUNED_FLOOR)
}

/// `tuned_count` with the floor given.
pub fn tuned_count_with_min(instance: &CardInstance, key: &str, printed: i32, min: i32) -> i32 {
    if printed <= 0 {
        return printed;
    }
    let tuning = instance.tuning.as_ref();
    let set = tuning
        .and_then(|t| t.set.as_ref())
        .and_then(|set| set.get(key))
        .copied();
    let step = tuning
        .and_then(|t| t.x.as_ref())
        .and_then(|x| x.get(key))
        .copied()
        .unwrap_or(0);
    if set.is_none() && step == 0 {
        return printed;
    }
    min.max(set.unwrap_or(printed) + step)
}

/// B2.7, B3.4: an X-cost card's X on the field and resolving, moved by its steps, at least 1 (R348); 0 with
/// no chosen X (a Recruit, a copy), per R65. R1848003: a set X (`fixed_x`) counts where no play chose one. At
/// most `MANA_CEILING` (R5148000).
pub fn x_of(instance: &CardInstance) -> i32 {
    match instance.x.or(instance.fixed_x) {
        None => 0,
        Some(x) => tuned_count(instance, X_KEY, x),
    }
}

/// §10.4 layer 1 with B3.4 on top: a face's printed keywords as tuned; one kind's entries (a fused Armor 7
/// and 3) tune as their sum, printing as one.
pub fn tuned_keywords(keywords: &[Keyword], instance: &CardInstance) -> Vec<Keyword> {
    let Some(tuning) = instance.tuning.as_ref() else {
        return keywords.to_vec();
    };
    let removed: &[KeywordKind] = tuning.remove_keywords.as_deref().unwrap_or(&[]);
    let mut out: Vec<Keyword> = keywords
        .iter()
        .filter(|keyword| !removed.contains(&keyword.kind()))
        .cloned()
        .collect();

    for &kind in LAYERED_NUMBERED_KEYWORDS {
        let key = kind.as_str();
        let set = tuning.set.as_ref().and_then(|set| set.get(key));
        let step = tuning.x.as_ref().and_then(|x| x.get(key)).copied().unwrap_or(0);
        if set.is_none() && step == 0 {
            continue;
        }
        // R5236021: Unlucky tunes from 0 (a Nerf gives Unlucky 1), and a Buff to 0 takes it off.
        if kind == KeywordKind::Unlucky {
            let value = unlucky_of(instance, numbered_sum(&out, kind).unwrap_or(0));
            let first = out.iter().position(|keyword| keyword.kind() == kind);
            out.retain(|keyword| keyword.kind() != kind);
            if value > 0 {
                let at = first.unwrap_or(out.len()).min(out.len());
                out.insert(at, Keyword::Unlucky { n: value });
            }
            continue;
        }
        let Some(printed) = numbered_sum(&out, kind) else {
            continue;
        };
        let Some(first) = out.iter().position(|keyword| keyword.kind() == kind) else {
            continue;
        };
        let value = tuned_count(instance, key, printed);
        let mut at = 0;
        out.retain(|keyword| {
            let keep = keyword.kind() != kind || at == first;
            at += 1;
            keep
        });
        out[first] = Keyword::of_kind(kind, value);
    }

    for keyword in tuning.add_keywords.iter().flatten() {
        if sums_across_sources(keyword.kind()) || !out.iter().any(|held| held.kind() == keyword.kind()) {
            out.push(keyword.clone());
        }
    }
    out
}

/// The sum of a numbered keyword's entries in a list, if any.
pub fn numbered_sum(keywords: &[Keyword], kind: KeywordKind) -> Option<i32> {
    let mut found = false;
    let mut sum = 0;
    for keyword in keywords {
        if keyword.kind() != kind {
            continue;
        }
        let Some(n) = keyword.n() else {
            continue;
        };
        found = true;
        sum += n;
    }
    if found { Some(sum) } else { None }
}

/// B3.4: whether the card carries any tuning; a cancellation alone (R6554000) is none.
pub fn is_tuned(instance: &CardInstance) -> bool {
    let Some(tuning) = instance.tuning.as_ref() else {
        return false;
    };
    tuning.attack.unwrap_or(0) != 0
        || tuning.health.unwrap_or(0) != 0
        || tuning.add_keywords.as_ref().is_some_and(|list| !list.is_empty())
        || tuning
            .remove_keywords
            .as_ref()
            .is_some_and(|list| !list.is_empty())
        || tuning.x.iter().flat_map(|x| x.values()).any(|step| *step != 0)
        || tuning
            .numbers
            .iter()
            .flat_map(|n| n.values())
            .any(|step| *step != 0)
        || tuning.set.as_ref().is_some_and(|set| !set.is_empty())
}

/// The card's tuning record, made on first write.
pub fn tuning_of(instance: &mut CardInstance) -> &mut Tuning {
    instance.tuning.get_or_insert_with(Tuning::default)
}

/// R4828000: what the card's countdown has taken off its number `key` since its last use, else 0.
pub fn taken_of(instance: &CardInstance, key: &str) -> i32 {
    instance
        .tuning
        .as_ref()
        .and_then(|tuning| tuning.taken.as_ref())
        .and_then(|taken| taken.get(key))
        .copied()
        .unwrap_or(0)
}

/// R4828000: writes `Tuning.taken` for `key`, dropped at 0 so it hashes as never banked (§9.3).
pub fn set_taken(instance: &mut CardInstance, key: &str, value: i32) {
    let tuning = tuning_of(instance);
    let mut taken = tuning.taken.clone().unwrap_or_default();
    if value == 0 {
        taken.shift_remove(key);
    } else {
        taken.insert(key.to_string(), value);
    }
    tuning.taken = Some(taken);
    tidy_tuning(instance);
}

/// Add `delta` to a step count, dropping a 0 so an untuned card stores nothing.
pub fn add_step(record: Option<&IndexMap<String, i32>>, key: &str, delta: i32) -> IndexMap<String, i32> {
    let mut out = record.cloned().unwrap_or_default();
    let next = out.get(key).copied().unwrap_or(0) + delta;
    if next == 0 {
        out.shift_remove(key);
    } else {
        out.insert(key.to_string(), next);
    }
    out
}

/// Drop every empty field of a record; true when nothing is left.
fn tidy(tuning: &mut Tuning) -> bool {
    if tuning.attack.unwrap_or(0) == 0 {
        tuning.attack = None;
    }
    if tuning.health.unwrap_or(0) == 0 {
        tuning.health = None;
    }
    if tuning.add_keywords.as_ref().is_none_or(|list| list.is_empty()) {
        tuning.add_keywords = None;
    }
    if tuning.remove_keywords.as_ref().is_none_or(|list| list.is_empty()) {
        tuning.remove_keywords = None;
    }
    for record in [
        &mut tuning.x,
        &mut tuning.numbers,
        &mut tuning.set,
        &mut tuning.taken,
        &mut tuning.luck_cancelled,
    ] {
        if record.as_ref().is_some_and(|map| map.is_empty()) {
            *record = None;
        }
    }
    tuning.attack.is_none()
        && tuning.health.is_none()
        && tuning.add_keywords.is_none()
        && tuning.remove_keywords.is_none()
        && tuning.x.is_none()
        && tuning.numbers.is_none()
        && tuning.set.is_none()
        && tuning.taken.is_none()
        && tuning.luck_cancelled.is_none()
}

/// Drop every empty field, and the record once empty, so canceled-out changes hash as none (§9.3).
pub fn tidy_tuning(instance: &mut CardInstance) {
    let Some(tuning) = instance.tuning.as_mut() else {
        return;
    };
    if tidy(tuning) {
        instance.tuning = None;
    }
}

/// A deep copy, sharing nothing with its source (R57, B3.4 rule 4).
pub fn copy_tuning(tuning: Option<&Tuning>) -> Option<Tuning> {
    tuning.cloned()
}

/// R102, B3.4 rule 4: a Fuse sums its ingredients' tuning; the first ingredient's KY's Constant set is kept,
/// with its bank (`taken`, R4828000).
pub fn sum_tunings(tunings: &[Option<Tuning>]) -> Option<Tuning> {
    let mut out = Tuning::default();
    for tuning in tunings.iter().flatten() {
        out.attack = Some(out.attack.unwrap_or(0) + tuning.attack.unwrap_or(0));
        out.health = Some(out.health.unwrap_or(0) + tuning.health.unwrap_or(0));
        for keyword in tuning.add_keywords.iter().flatten() {
            let stacking = sums_across_sources(keyword.kind());
            let held = out
                .add_keywords
                .iter()
                .flatten()
                .any(|held| held.kind() == keyword.kind());
            if stacking || !held {
                out.add_keywords
                    .get_or_insert_with(Vec::new)
                    .push(keyword.clone());
            }
        }
        for kind in tuning.remove_keywords.iter().flatten() {
            if !out.remove_keywords.iter().flatten().any(|held| held == kind) {
                out.remove_keywords.get_or_insert_with(Vec::new).push(*kind);
            }
        }
        for (key, step) in tuning.x.iter().flatten() {
            out.x = Some(add_step(out.x.as_ref(), key, *step));
        }
        for (key, step) in tuning.numbers.iter().flatten() {
            out.numbers = Some(add_step(out.numbers.as_ref(), key, *step));
        }
        // R6554000: what cancelled off a face sums as its tuning does.
        for (key, amount) in tuning.luck_cancelled.iter().flatten() {
            out.luck_cancelled = Some(add_step(out.luck_cancelled.as_ref(), key, *amount));
        }
        for (key, value) in tuning.set.iter().flatten() {
            let held = out.set.as_ref().is_some_and(|set| set.contains_key(key));
            if !held {
                out.set
                    .get_or_insert_with(IndexMap::new)
                    .insert(key.clone(), *value);
                if let Some(bank) = tuning.taken.as_ref().and_then(|taken| taken.get(key)) {
                    out.taken
                        .get_or_insert_with(IndexMap::new)
                        .insert(key.clone(), *bank);
                }
            }
        }
    }
    if tidy(&mut out) { None } else { Some(out) }
}
