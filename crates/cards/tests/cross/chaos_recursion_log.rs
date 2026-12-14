//! R7087000: each live and kept chaos entry casting log readers is in `RECURSION_LOG_CHAOS_ENTRIES`.

use jackioh_cards::{CATALOG, KEPT_SCRIPTS, card_def, register_all};
use jackioh_engine::config::{RECURSION_LOG_CHAOS_ENTRIES, RECURSION_LOG_TAGS};
use jackioh_engine::recursion_log::{casts_log_readers, kept};
use jackioh_engine::subsystems::{ChaosEffectDef, chaos_table_of};
use jackioh_engine::testkit::{json, scenario};
use jackioh_engine::wire::SetName;
use jackioh_engine::wire::catalog_types::Tag;

fn tables() -> Vec<(String, &'static [ChaosEffectDef])> {
    let mut tables: Vec<(String, &'static [ChaosEffectDef])> =
        CATALOG.keys().filter_map(|id| chaos_table_of(id).map(|table| (id.clone(), table))).collect();
    for (id, version, script) in KEPT_SCRIPTS {
        let scripts = script();
        for (face, table) in [("base", scripts.base.chaos_table), ("radiant", scripts.radiant.chaos_table)] {
            if let Some(table) = table {
                tables.push((format!("{id} kept for {version}, {face}"), table));
            }
        }
    }
    tables
}

/// A clause naming a `RECURSION_LOG_TAGS` tag or the Infinite Assault.
fn names_log_readers(label: &str) -> bool {
    RECURSION_LOG_TAGS.iter().any(|tag| label.contains(tag.as_str()))
        || label.contains(SetName::InfiniteAssault.as_str())
}

#[test]
fn r7087000_every_chaos_entry_casting_log_readers_keeps_the_log() {
    register_all();
    let tables = tables();
    assert!(!tables.is_empty());
    for (at, table) in &tables {
        for entry in table.iter() {
            let listed = RECURSION_LOG_CHAOS_ENTRIES.contains(&entry.name);
            assert_eq!(
                names_log_readers(entry.label),
                listed,
                "{at}: entry {:?} ({:?}) names log readers exactly when RECURSION_LOG_CHAOS_ENTRIES lists it",
                entry.name,
                entry.label
            );
        }
        let holds_one = table.iter().any(|entry| RECURSION_LOG_CHAOS_ENTRIES.contains(&entry.name));
        assert_eq!(casts_log_readers(table), holds_one, "{at}: the keep reads the table");
    }
    for name in RECURSION_LOG_CHAOS_ENTRIES {
        assert!(
            tables.iter().any(|(_, table)| table.iter().any(|entry| entry.name == *name)),
            "{name} is in no Call to Chaos table"
        );
    }
}

#[test]
fn r7087000_each_card_whose_table_casts_log_readers_keeps_the_log_from_the_library() {
    register_all();
    let makers: Vec<&String> =
        CATALOG.keys().filter(|id| chaos_table_of(id).is_some_and(casts_log_readers)).collect();
    assert!(!makers.is_empty(), "FvH #100 is one");
    for id in makers {
        assert!(card_def(id).tags.contains(&Tag::CallToChaos), "{id} carries the Call to Chaos tag");
        let s = scenario(json!({
            "p1": { "hand": ["core-005"], "library": [id, "core-005", "core-005"] },
            "p2": { "hand": ["core-005"], "library": ["core-005", "core-005", "core-005"] },
        }));
        assert!(kept(s.state()), "{id} in a library keeps the log");
    }
}
