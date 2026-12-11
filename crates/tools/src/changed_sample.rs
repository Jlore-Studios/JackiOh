//! Per-family cap for changed cards' items (#6385): each family gets an equal share of `max`, its
//! items spaced as the old stride spaced them; dual-family items count twice but emit once.

use std::collections::{BTreeMap, BTreeSet};

/// At most `max` of `items` shared among the families they hold, and the sorted families left out.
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

/// Tail naming the sample's omitted families, empty when none kept out.
pub(crate) fn omitted_suffix(omitted: &[String]) -> String {
    if omitted.is_empty() {
        String::new()
    } else {
        format!("; omitted families: {}", omitted.join(", "))
    }
}
