//! R5698000: every Call to Chaos edition's table names what each entry is (`ChaosEffectDef::group`), and its script
//! names the table (`Script::chaos_table`), so its statistics line every edition up row for row. A new edition
//! fails here until both are set.

use jackioh_cards::{CATALOG, register_all};
use jackioh_engine::subsystems::{ChaosGroup, chaos_table_of};
use jackioh_engine::wire::catalog_types::Tag;

/// Each edition: its Golem's place, its More Call to Chaos's place and how many Unique entries it has; every
/// edition's Other Call to Chaos is its last entry, place 9 (issue #5698's table).
const EDITIONS: [(&str, Option<usize>, Option<usize>, usize); 8] = [
    ("core-095", Some(7), None, 8),
    ("classicplus-073", Some(7), Some(8), 7),
    ("meditative-095", Some(7), Some(8), 7),
    ("stinkyscape-150", Some(8), Some(7), 7),
    ("stinkyscape-151", None, Some(8), 8),
    ("stinkyscapeplus-142", Some(8), Some(7), 7),
    ("traininggrounds-039", Some(7), Some(8), 7),
    ("felinorsvshumans-100", Some(8), Some(7), 7),
];

fn places(id: &str, group: ChaosGroup) -> Vec<usize> {
    chaos_table_of(id)
        .unwrap_or_else(|| panic!("{id} names no Call to Chaos table"))
        .iter()
        .enumerate()
        .filter(|(_, entry)| entry.group == group)
        .map(|(at, _)| at)
        .collect()
}

#[test]
fn r5698000_every_call_to_chaos_table_has_one_other_entry_and_at_most_one_golem_and_one_more() {
    register_all();
    // Every card a recast can cast rolls a table of its own, and no other card names one.
    let mut tagged: Vec<&str> = CATALOG
        .iter()
        .filter(|(_, def)| def.tags.contains(&Tag::CallToChaos))
        .map(|(id, _)| id.as_str())
        .collect();
    tagged.sort_unstable();
    let mut named: Vec<&str> = CATALOG
        .keys()
        .map(String::as_str)
        .filter(|id| chaos_table_of(id).is_some())
        .collect();
    named.sort_unstable();
    assert_eq!(tagged, named);
    for id in &tagged {
        assert_eq!(
            places(id, ChaosGroup::Other).len(),
            1,
            "{id}: one Other Call to Chaos"
        );
        assert!(
            places(id, ChaosGroup::Golem).len() <= 1,
            "{id}: at most one Golem"
        );
        assert!(
            places(id, ChaosGroup::More).len() <= 1,
            "{id}: at most one More Call to Chaos"
        );
    }
    let mut editions: Vec<&str> = EDITIONS.iter().map(|(id, ..)| *id).collect();
    editions.sort_unstable();
    assert_eq!(tagged, editions);
    for (id, golem, more, unique) in EDITIONS {
        assert_eq!(
            places(id, ChaosGroup::Golem),
            Vec::from_iter(golem),
            "{id}'s Golem"
        );
        assert_eq!(
            places(id, ChaosGroup::More),
            Vec::from_iter(more),
            "{id}'s More Call to Chaos"
        );
        assert_eq!(places(id, ChaosGroup::Other), [9], "{id}'s Other Call to Chaos");
        assert_eq!(
            places(id, ChaosGroup::Unique).len(),
            unique,
            "{id}'s Unique entries"
        );
    }
}
