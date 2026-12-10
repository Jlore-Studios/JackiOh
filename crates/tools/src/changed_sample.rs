//! A capped per-family sample over a changed cards' items (#6385): `fused_pairs::changed_pairs` and
//! `carried::play_changed` capped their lists with a stride over the whole walk, so once the stride and
//! a family's run shared a factor that family could vanish from the sample. Each changed family instead
//! gets an equal share of the cap (any remainder to the first families in id order), at least one item
//! while the families number no more than the cap, and each family's items are spaced evenly within it,
//! as the old stride spaced them. An item holding two changed families counts toward each family's share
//! but is emitted once. The sample keeps the list's original order, so play stays deterministic with no
//! RNG. With one family the sample is one stride over the same list, exactly what the old cap gave.

use std::collections::{BTreeMap, BTreeSet};

/// At most `max` of `items` (each with the changed families it holds, in the list's order), shared out
/// among the families, and the sorted families that kept no item: the ones a wider change's sample
/// leaves out.
pub(crate) fn sample<T>(items: Vec<(T, Vec<String>)>, max: usize) -> (Vec<T>, Vec<String>) {
    let families: Vec<String> = items
        .iter()
        .flat_map(|(_, held)| held.iter().cloned())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    if items.is_empty() || max == 0 || families.is_empty() {
        return (Vec::new(), families);
    }
    let slots = |at: usize| max / families.len() + usize::from(at < max % families.len());
    let mut members: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (at, (_, held)) in items.iter().enumerate() {
        for family in held {
            members.entry(family.as_str()).or_default().push(at);
        }
    }
    let mut picked = vec![false; items.len()];
    for (at, family) in families.iter().enumerate() {
        let quota = slots(at);
        if quota == 0 {
            continue;
        }
        let Some(run) = members.get(family.as_str()) else {
            continue;
        };
        if run.len() <= quota {
            for index in run {
                picked[*index] = true;
            }
        } else {
            for index in run.iter().step_by(run.len().div_ceil(quota)) {
                picked[*index] = true;
            }
        }
    }
    let mut covered = BTreeSet::new();
    let mut sample = Vec::new();
    for (at, (item, held)) in items.into_iter().enumerate() {
        if picked[at] {
            covered.extend(held.iter().cloned());
            sample.push(item);
        }
    }
    let omitted: Vec<String> = families
        .into_iter()
        .filter(|family| !covered.contains(family))
        .collect();
    (sample, omitted)
}

/// The tail of a changed-cards summary line naming the families the sample left out, empty when every
/// family kept an item, so the line's prefix never moves.
pub(crate) fn omitted_suffix(omitted: &[String]) -> String {
    if omitted.is_empty() {
        String::new()
    } else {
        format!("; omitted families: {}", omitted.join(", "))
    }
}
