//! `jackioh changed-cards --json` on the built binary (#6752): the object `shard-specs.mjs` parses,
//! or its smoke selection silently stays on the fixed list. Keys and types only, never ids or shas.

use std::path::Path;
use std::process::Command;

use jackioh_scans::TempRepo;
use serde_json::{Map, Value};

#[path = "support.rs"]
pub mod support;

use support::{BIN, strings};

const SPEC: &str = "e2e/cypress/e2e/99-a-new-spec.cy.ts";

const FIXTURE: &str = "e2e/fixtures/decks/a-new-deck.json";

/// Exits 0 and prints one JSON object, and nothing else.
fn changed_cards_json(root: &Path) -> Map<String, Value> {
    let output = Command::new(BIN)
        .args(["changed-cards", "--json", "--root"])
        .arg(root)
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()
        .expect("jackioh runs");
    let out = String::from_utf8_lossy(&output.stdout).into_owned();
    let err = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(
        output.status.success(),
        "exit {:?}:\n{out}{err}",
        output.status.code()
    );
    match serde_json::from_str::<Value>(&out) {
        Ok(Value::Object(object)) => object,
        other => panic!("stdout is not one JSON object ({other:?}):\n{out}"),
    }
}

/// The shape `shard-specs.mjs` requires, and no other key: `bg_ids` names the Battlegrounds content
/// ids the change adds or edits (#10255).
fn assert_shape(object: &Map<String, Value>) {
    for key in ["ids", "bg_ids", "specs", "fixtures", "notes"] {
        strings(object, key);
    }
    match object.get("warning") {
        Some(Value::Null | Value::String(_)) => {}
        other => panic!("`warning` is neither null nor text: {other:?}"),
    }
    let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["bg_ids", "fixtures", "ids", "notes", "specs", "warning"]);
}

#[test]
fn changed_cards_json_on_a_plain_commit_has_the_shape_shard_specs_requires() {
    let repo = TempRepo::new();
    repo.write("README.md", "a root commit, no pull request's merge");
    repo.commit("root");
    let object = changed_cards_json(repo.path());
    assert_shape(&object);
    assert!(
        !strings(&object, "notes").is_empty(),
        "a commit that is no merge says so in `notes`: {object:?}"
    );
    assert!(strings(&object, "ids").is_empty(), "{object:?}");
    assert!(strings(&object, "bg_ids").is_empty(), "{object:?}");
    assert!(strings(&object, "specs").is_empty(), "{object:?}");
    assert!(strings(&object, "fixtures").is_empty(), "{object:?}");
}

#[test]
fn changed_cards_json_on_a_merge_commit_lists_specs_and_fixtures_as_arrays() {
    let repo = TempRepo::new();
    repo.write("README.md", "base");
    repo.commit("base");
    repo.git(&["checkout", "-q", "-b", "topic"]);
    repo.write(SPEC, "describe('a new spec', () => {});\n");
    repo.write(FIXTURE, "{ \"id\": \"a-new-deck\" }\n");
    repo.commit("topic");
    repo.git(&["checkout", "-q", "main"]);
    repo.write("main.txt", "main moved on");
    repo.commit("main");
    repo.git(&["merge", "-q", "--no-ff", "-m", "merge", "topic"]);
    let object = changed_cards_json(repo.path());
    assert_shape(&object);
    assert_eq!(object["warning"], Value::Null, "the base reads: {object:?}");
    assert_eq!(strings(&object, "specs"), ["99-a-new-spec.cy.ts"], "{object:?}");
    assert_eq!(strings(&object, "fixtures"), ["a-new-deck.json"], "{object:?}");
    assert!(
        strings(&object, "notes")
            .iter()
            .any(|note| note.starts_with("the base ")),
        "a merge names its base in `notes`: {object:?}"
    );
}

#[test]
fn changed_cards_json_on_an_unreadable_base_keeps_fragment_ids() {
    const ZEROS: &str = "0000000000000000000000000000000000000000";
    let repo = TempRepo::new();
    repo.write("README.md", "base");
    repo.write(
        "crates/cards/patches/pending/a.json",
        r#"{ "title": "t", "sources": "s", "notes": "n", "cards": ["core-002"], "plays": [] }"#,
    );
    repo.commit("pending patch");
    // A merge commit whose first parent no clone holds: the base cannot be read.
    let tree = repo.git_with_stdin(&["rev-parse", "HEAD^{tree}"], None);
    let head = repo.git_with_stdin(&["rev-parse", "HEAD"], None);
    let text = format!(
        "tree {tree}\nparent {ZEROS}\nparent {head}\nauthor t <t@t> 0 +0000\ncommitter t <t@t> 0 +0000\n\nplanted\n"
    );
    let planted = repo.git_with_stdin(
        &["hash-object", "-t", "commit", "-w", "--stdin", "--literally"],
        Some(&text),
    );
    repo.git(&["checkout", "-q", "--detach", &planted]);

    let object = changed_cards_json(repo.path());
    assert_shape(&object);
    assert_eq!(strings(&object, "ids"), ["core-002"], "{object:?}");
    assert!(strings(&object, "specs").is_empty(), "{object:?}");
    assert!(strings(&object, "fixtures").is_empty(), "{object:?}");
    assert_eq!(
        strings(&object, "notes"),
        ["the pending patches claim 1"],
        "{object:?}"
    );
    let warning = object["warning"].as_str().expect("a warning");
    assert!(warning.contains(ZEROS), "{warning}");
    assert!(
        warning.ends_with("; only the pending patches' cards are played"),
        "{warning}"
    );
}
