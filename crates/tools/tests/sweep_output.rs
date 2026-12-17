//! #6849: `sweep --due` shape the workflow reads with `jq`.

use std::process::{Command, Output};

use serde_json::{Map, Value};

#[path = "support.rs"]
pub mod support;

use support::BIN;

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

fn assert_null_or_integer(object: &Map<String, Value>, key: &str) {
    match object.get(key) {
        Some(Value::Null) => {}
        Some(Value::Number(number)) if number.is_i64() || number.is_u64() => {}
        other => panic!("`{key}` is neither null nor an integer: {other:?}"),
    }
}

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

fn due_with_base(base: &str) -> Map<String, Value> {
    let output: Output = Command::new(BIN)
        .args(["sweep", "--due", base])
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

#[test]
fn sweep_due_head_base_reports_nothing_due() {
    let object = due_with_base("HEAD");
    assert_eq!(
        object.get("base"),
        Some(&Value::String("HEAD".to_string())),
        "`base` echoes the base argument verbatim: {object:?}"
    );
    assert_eq!(
        object.get("baseGeneration"),
        object.get("generation"),
        "a clean checkout reads its own generation back from HEAD: {object:?}"
    );
    assert_eq!(
        object.get("newSets"),
        Some(&Value::Array(Vec::new())),
        "HEAD ships the same sets this build does: {object:?}"
    );
    assert_eq!(
        object.get("ids"),
        Some(&Value::Array(Vec::new())),
        "nothing is due against an unchanged base: {object:?}"
    );
    let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        ["base", "baseGeneration", "generation", "ids", "newSets"],
        "the answer names exactly the five fields the workflow reads: {object:?}"
    );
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
