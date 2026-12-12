//! `cargo jackioh classify --json` on the built `jackioh` (#6767): the merge
//! queue reads `.labels` and `.problems` with silent fallbacks and `.unchecked`
//! to decide on the base build (`ci.yml`'s `rust (classify)`), so a renamed
//! field degrades silently. These tests build a tiny scratch git repo, run the
//! built binary with `--root` at it, and assert the printout still carries
//! `labels`, `problems`, `unchecked` and `merge_base` with the shapes CI
//! reads. The `classify.rs` unit tests cover the classifying logic; these cover
//! the wiring. Assertions hold the output shape only, never scores or timing.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const BIN: &str = env!("CARGO_BIN_EXE_jackioh");

/// What `side_at` reads from each side, as text only (never compiled): an
/// empty catalog and an empty shipped list.
const CATALOG_PATH: &str = "crates/cards/catalog.json";
const SETS_PATH: &str = "crates/engine/src/wire/catalog_types.rs";
const CATALOG: &str = "{}\n";
const SETS: &str = "pub const SHIPPED_SETS: &[SetName] = [];\n";

fn scratch(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("jackioh-classify-{test}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("a scratch dir");
    dir
}

fn git_in(dir: &Path, args: &[&str]) -> String {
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
        .current_dir(dir)
        .output()
        .expect("git runs");
    assert!(
        output.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("git prints text")
}

fn write(dir: &Path, rel: &str, text: &str) {
    let path = dir.join(rel);
    fs::create_dir_all(path.parent().expect("a parent")).expect("a folder");
    fs::write(path, text).expect("a fixture file");
}

/// A scratch repo whose head adds one docs-only commit on top of `base`: an
/// `Internal` change, so `unchecked` stays empty and both invocations exit 0
/// (a script-touching fixture would fail the `--claims` run by design).
fn fixture(test: &str) -> (PathBuf, String) {
    let dir = scratch(test);
    git_in(&dir, &["init", "-q", "-b", "main"]);
    write(&dir, CATALOG_PATH, CATALOG);
    write(&dir, SETS_PATH, SETS);
    git_in(&dir, &["add", "-A"]);
    git_in(&dir, &["commit", "-q", "-m", "base"]);
    let base = git_in(&dir, &["rev-parse", "HEAD"]);
    let base = base.trim().to_string();
    write(&dir, "docs/note.md", "# A note.\n");
    git_in(&dir, &["add", "-A"]);
    git_in(&dir, &["commit", "-q", "-m", "a docs-only change"]);
    (dir, base)
}

fn jackioh(args: &[&str]) -> Output {
    Command::new(BIN).args(args).output().expect("jackioh runs")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// The shapes `ci.yml`'s `rust (classify)` reads: three string arrays and a
/// non-empty `merge_base`. `unchecked` reaches the top level through
/// `#[serde(flatten)]` on `Report`, so a rename of any nested field still
/// breaks the top-level name.
fn assert_wire_shape(value: &serde_json::Value) {
    for field in ["labels", "problems", "unchecked"] {
        let items = value
            .get(field)
            .and_then(|field| field.as_array())
            .unwrap_or_else(|| panic!("{field} is an array of strings, got: {value}"));
        for item in items {
            assert!(item.is_string(), "{field} holds strings only, got: {value}");
        }
    }
    let merge_base = value
        .get("merge_base")
        .and_then(|base| base.as_str())
        .unwrap_or_else(|| panic!("merge_base is a string, got: {value}"));
    assert!(!merge_base.is_empty(), "merge_base is non-empty, got: {value}");
}

#[test]
fn classify_json_carries_the_fields_ci_reads() {
    let (dir, base) = fixture("json");
    let root = dir.to_str().expect("a scratch root");
    let output = jackioh(&["classify", "--base", &base, "--root", root, "--json"]);
    let out = stdout(&output);
    let err = stderr(&output);
    assert!(output.status.success(), "{out}{err}");
    let value: serde_json::Value = serde_json::from_str(&out)
        .unwrap_or_else(|_| panic!("classify --json prints one JSON object, got: {out}"));
    assert_wire_shape(&value);
    assert_eq!(value["merge_base"].as_str(), Some(base.as_str()), "{value}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn classify_claims_json_carries_the_fields_ci_reads() {
    let (dir, base) = fixture("claims");
    let root = dir.to_str().expect("a scratch root");
    let output = jackioh(&["classify", "--base", &base, "--root", root, "--claims", "--json"]);
    let out = stdout(&output);
    let err = stderr(&output);
    assert!(output.status.success(), "{out}{err}");
    let value: serde_json::Value = serde_json::from_str(&out)
        .unwrap_or_else(|_| panic!("classify --claims --json prints one JSON object, got: {out}"));
    assert_wire_shape(&value);
    assert_eq!(value["merge_base"].as_str(), Some(base.as_str()), "{value}");
    let _ = fs::remove_dir_all(&dir);
}
