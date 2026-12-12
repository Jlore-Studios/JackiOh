//! `jackioh sweep --due` on the built binary (#6849): the object
//! `.github/workflows/sweep.yml`'s `due` job reads with `jq` (`.ids`,
//! `.generation`, `.baseGeneration`, `.newSets`). The unit tests in `sweep.rs`
//! guard the `due_ids`/`due_since` logic; this file guards the bytes the
//! workflow reads, so a renamed, added or dropped key fails here, not in the
//! nightly run. Keys and types only, never ids or generations: those drift as
//! the AI and the catalog move.

use std::process::{Command, Output};

use serde_json::{Map, Value};

const BIN: &str = env!("CARGO_BIN_EXE_jackioh");

/// `sweep --due ""` (empty base: no git history, no games) exits 0 and prints
/// exactly one JSON object on one line, and nothing else.
fn due_empty_base() -> Map<String, Value> {
    let output: Output = Command::new(BIN)
        .args(["sweep", "--due", ""])
        .output()
        .expect("jackioh runs");
    let out = String::from_utf8_lossy(&output.stdout).into_owned();
    let err = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(
        output.status.success(),
        "exit {:?}:\n{out}{err}",
        output.status.code()
    );
    assert_eq!(
        out.trim().lines().count(),
        1,
        "stdout is one answer line:\n{out}\nstderr:\n{err}"
    );
    match serde_json::from_str::<Value>(out.trim()) {
        Ok(Value::Object(object)) => object,
        other => panic!("stdout is not one JSON object ({other:?}):\n{out}\nstderr:\n{err}"),
    }
}

/// A value that is null or an integer, the shape `jq -r .generation` needs.
fn assert_null_or_integer(object: &Map<String, Value>, key: &str) {
    match object.get(key) {
        Some(Value::Null) => {}
        Some(Value::Number(number)) if number.is_i64() || number.is_u64() => {}
        other => panic!("`{key}` is neither null nor an integer: {other:?}"),
    }
}

/// The array of strings under `key`.
fn strings<'a>(object: &'a Map<String, Value>, key: &str) -> Vec<&'a str> {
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

#[test]
fn sweep_due_empty_base_prints_one_object_with_the_exact_five_keys() {
    let object = due_empty_base();
    assert!(object["base"].is_string(), "`base` is a string: {object:?}");
    assert_null_or_integer(&object, "baseGeneration");
    assert_null_or_integer(&object, "generation");
    strings(&object, "newSets");
    strings(&object, "ids");
    let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        ["base", "baseGeneration", "generation", "ids", "newSets"],
        "the answer names exactly the five fields the workflow reads: {object:?}"
    );
}
