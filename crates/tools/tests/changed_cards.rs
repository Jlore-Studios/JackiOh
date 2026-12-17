//! `jackioh changed-cards --json` on the built binary (#6752): the object `shard-specs.mjs` parses,
//! or its smoke selection silently stays on the fixed list. Keys and types only, never ids or shas.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

use serde_json::{Map, Value};

#[path = "support.rs"]
pub mod support;

use support::BIN;

const SPEC: &str = "e2e/cypress/e2e/99-a-new-spec.cy.ts";

const FIXTURE: &str = "e2e/fixtures/decks/a-new-deck.json";

/// A scratch git repository, removed on drop.
struct TempRepo(PathBuf);

impl TempRepo {
    fn new() -> TempRepo {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("jackioh-changed-cards-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("a temp dir");
        let repo = TempRepo(path);
        repo.git(&["init", "-q", "-b", "main"]);
        repo
    }

    fn path(&self) -> &Path {
        &self.0
    }

    fn git(&self, args: &[&str]) {
        let output = Command::new("git")
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .current_dir(&self.0)
            .env("GIT_TERMINAL_PROMPT", "0")
            .output()
            .expect("git runs");
        assert!(
            output.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fn write(&self, rel: &str, text: &str) {
        let path = self.0.join(rel);
        fs::create_dir_all(path.parent().expect("a parent")).expect("a folder");
        fs::write(path, text).expect("a fixture file");
    }

    fn commit(&self, message: &str) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", message]);
    }
}

impl Drop for TempRepo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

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

/// The shape `shard-specs.mjs` requires, and no other key.
fn assert_shape(object: &Map<String, Value>) {
    for key in ["ids", "specs", "fixtures", "notes"] {
        strings(object, key);
    }
    match object.get("warning") {
        Some(Value::Null | Value::String(_)) => {}
        other => panic!("`warning` is neither null nor text: {other:?}"),
    }
    let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["fixtures", "ids", "notes", "specs", "warning"]);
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

/// The output of `git args` in `repo`, trimmed.
fn git_out(repo: &TempRepo, args: &[&str], stdin: Option<&str>) -> String {
    use std::io::Write;
    use std::process::Stdio;
    let mut child = Command::new("git")
        .args(args)
        .current_dir(repo.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("git runs");
    child
        .stdin
        .take()
        .expect("a stdin")
        .write_all(stdin.unwrap_or("").as_bytes())
        .expect("git reads");
    let output = child.wait_with_output().expect("git ends");
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("text").trim().to_string()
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
    let tree = git_out(&repo, &["rev-parse", "HEAD^{tree}"], None);
    let head = git_out(&repo, &["rev-parse", "HEAD"], None);
    let text = format!(
        "tree {tree}\nparent {ZEROS}\nparent {head}\nauthor t <t@t> 0 +0000\ncommitter t <t@t> 0 +0000\n\nplanted\n"
    );
    let planted = git_out(
        &repo,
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
