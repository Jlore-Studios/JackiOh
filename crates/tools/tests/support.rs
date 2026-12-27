//! Shared plumbing for the integration tests that drive the built `jackioh`
//! binary: the binary path, a scratch-dir helper, the one-shot runner and its
//! output readers, the shared recorded games' paths, the handicap fold input
//! and the JSON string-array reader.
//! Each binary-driving test file includes this with
//! `#[path = "support.rs"] mod support;` instead of carrying its own copies,
//! so the next change to that plumbing lands in one place. Files whose driver
//! genuinely differs keep their own: the piped-stdin binary drivers
//! (`agent.rs`, `replay.rs`, `replay_check.rs`) and `changed_cards_json`'s
//! extra-path driver. The scratch git repository is `jackioh_scans::TempRepo`.

use std::path::PathBuf;
use std::process::{Command, Output};

use serde_json::{Map, Value, json};

pub const BIN: &str = env!("CARGO_BIN_EXE_jackioh");

/// The hotseat game e2e spec 01 recorded.
pub const HOTSEAT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../engine/tests/golden/01-hotseat-full-game.json"
);

/// The recorded co-op game `golden.rs` folds.
pub const DUOS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/duos-golden.json");

/// The pinned handicapped 1v1 record `golden.rs` folds.
pub const HANDICAP: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/handicap-golden.json");

/// The handicapped record reshaped into the `{seed, decks, handicaps, log}` input the replay
/// commands read: the record holds `{v, seed, args, begin, steps, end}`, so the setup comes from
/// `args` and the log from `steps[].a`. `seed` is the pinned handicap seed (`hashes.rs`), which the
/// record's own seed must match.
pub fn handicap_fold_input(seed: &str) -> Value {
    let record: Value =
        serde_json::from_str(&std::fs::read_to_string(HANDICAP).expect("read the handicap fixture"))
            .expect("parse the handicap fixture");
    let want = format!("jackioh-fuzz-handicap-{seed}");
    assert_eq!(
        record["args"]["seed"].as_str(),
        Some(want.as_str()),
        "the handicapped fixture is the pinned seed's record"
    );
    let log: Vec<Value> = record["steps"]
        .as_array()
        .expect("the handicap record holds steps")
        .iter()
        .map(|step| step["a"].clone())
        .collect();
    let input = json!({
        "seed": record["args"]["seed"].clone(),
        "decks": record["args"]["decks"].clone(),
        "handicaps": record["args"]["handicaps"].clone(),
        "log": log,
    });
    assert!(
        input["handicaps"].is_object(),
        "the handicapped input carries its handicaps"
    );
    input
}

pub fn scratch(prefix: &str, test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("jackioh-{prefix}-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a scratch dir");
    dir
}

pub fn jackioh(args: &[&str]) -> Output {
    Command::new(BIN).args(args).output().expect("jackioh runs")
}

pub fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

pub fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// The array of strings under `key`.
pub fn strings<'a>(object: &'a Map<String, Value>, key: &str) -> Vec<&'a str> {
    let Some(Value::Array(items)) = object.get(key) else {
        panic!("`{key}` is no array in {object:?}");
    };
    items
        .iter()
        .map(|item| {
            item.as_str()
                .unwrap_or_else(|| panic!("`{key}` holds a non-string: {item:?}"))
        })
        .collect()
}
