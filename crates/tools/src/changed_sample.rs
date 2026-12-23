//! Per-family cap for changed cards' items (#6385): each family gets an equal share of `max`, spread
//! evenly over its items (#8816); dual-family items count twice but emit once.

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
            for pick in 0..quota {
                picked[run[pick * run.len() / quota]] = true;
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

#[cfg(test)]
mod tests {
    use std::ops::Range;

    use super::*;

    fn held_by(items: Range<usize>, families: &[&str]) -> Vec<(usize, Vec<String>)> {
        let held: Vec<String> = families.iter().map(|family| family.to_string()).collect();
        items.map(|item| (item, held.clone())).collect()
    }

    #[test]
    fn a_family_over_its_share_plays_exactly_its_share_evenly_spaced() {
        for (len, share) in [(601, 600), (698, 600), (1_217, 600), (1_800, 600), (11, 4)] {
            let (picks, omitted) = sample(held_by(0..len, &["a"]), share);
            assert!(omitted.is_empty(), "{omitted:?}");
            assert_eq!(picks.len(), share, "{len} items");
            assert_eq!(picks[0], 0, "{len} items");
            // The last gap runs to the end of the family.
            let ends = picks.iter().skip(1).copied().chain([len]);
            let gaps: BTreeSet<usize> = ends
                .zip(&picks)
                .map(|(next, at)| {
                    assert!(next > *at, "{len} items: {next} after {at}");
                    next - at
                })
                .collect();
            let spread = gaps.last().zip(gaps.first()).map(|(wide, narrow)| wide - narrow);
            assert!(spread <= Some(1), "{len} items: gaps {gaps:?}");
        }
    }

    #[test]
    fn a_family_within_its_share_plays_every_item() {
        for (len, share) in [(1, 6), (5, 6), (6, 6), (6, usize::MAX)] {
            let (picks, omitted) = sample(held_by(0..len, &["a"]), share);
            assert!(omitted.is_empty(), "{omitted:?}");
            assert_eq!(picks, (0..len).collect::<Vec<_>>(), "share {share}");
        }
    }

    #[test]
    fn families_over_their_shares_fill_the_cap() {
        let mut items = held_by(0..20, &["a"]);
        items.extend(held_by(100..130, &["b"]));
        let (picks, omitted) = sample(items, 9);
        assert!(omitted.is_empty(), "{omitted:?}");
        assert_eq!(picks, [0, 4, 8, 12, 16, 100, 107, 115, 122]);
    }

    #[test]
    fn an_item_of_two_families_plays_once_within_the_cap() {
        let mut items = held_by(0..10, &["a", "b"]);
        items.extend(held_by(10..15, &["a"]));
        items.extend(held_by(15..20, &["b"]));
        let (picks, omitted) = sample(items, 8);
        assert!(omitted.is_empty(), "{omitted:?}");
        assert!(picks.len() <= 8, "{picks:?}");
        assert!(picks.windows(2).all(|two| two[0] < two[1]), "{picks:?}");
    }
}
