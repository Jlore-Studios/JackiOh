//! R5268000: each shipped snapshot as `patches/deltas/` fold to it, for tests holding the build's
//! history to the files (`history.rs`, `tests/cross/card_text.rs` via `#[path]`). Only tests include
//! it; `build.rs` writes `$OUT_DIR/deltas.rs`.

use indexmap::IndexMap;
use serde::Deserialize;
use serde_json::Value;

include!(concat!(env!("OUT_DIR"), "/deltas.rs"));

pub type Entry = IndexMap<String, Value>;

pub type Snapshot = IndexMap<String, Entry>;

#[derive(Deserialize)]
struct Delta {
    #[serde(default)]
    set: Snapshot,
    #[serde(default)]
    unset: Vec<String>,
}

/// The snapshot `version` shipped: the fold of its delta and every one before it.
pub fn snapshot(version: &str) -> Snapshot {
    let order: Vec<String> = serde_json::from_str(ORDER).expect("patches/order.json is a list of ids");
    let mut folded = Snapshot::new();
    for (shipped, raw) in DELTAS {
        let delta: Delta = serde_json::from_str(raw)
            .unwrap_or_else(|error| panic!("patches/deltas/{shipped}.json is not a delta: {error}"));
        for id in &delta.unset {
            folded.shift_remove(id);
        }
        folded.extend(delta.set);
        if *shipped == version {
            return order
                .iter()
                .filter_map(|id| folded.get(id).map(|entry| (id.clone(), entry.clone())))
                .collect();
        }
    }
    panic!("{version} is no shipped version in patches/patches.json")
}
