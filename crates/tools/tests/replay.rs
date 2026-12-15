//! `jackioh replay` on the built binary (SPEC §9.2, §9.3; SURFACE §12): pipes a recorded game through
//! the binary and holds stdout to the single answer line the log checks read, one shape per kind of
//! game: `{hash, errors}` for a head-to-head game and `{hash, refusedAt}` for a co-op one. The unit
//! tests in `replay.rs` guard the folding function; this file guards the bytes, so a stray `println!`
//! or a renamed field fails here, not in a Cypress spec (`replay_check.rs` does the same for
//! `replay-check`, which refuses co-op input and so needs its own pin).

use std::io::Write as _;
use std::process::{Command, Output, Stdio};

use jackioh_engine::testkit::golden::{DUOS_HASH, HOTSEAT_HASH};
use serde_json::{Value, json};

#[path = "fixtures/hashes.rs"]
mod hashes;

use hashes::{HANDICAP_HASH, HANDICAP_SEED};

const BIN: &str = env!("CARGO_BIN_EXE_jackioh");

/// The hotseat game e2e spec 01 recorded.
const HOTSEAT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../engine/tests/golden/01-hotseat-full-game.json"
);

/// The recorded co-op game `golden.rs` folds.
const DUOS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/duos-golden.json");

/// The pinned handicapped 1v1 record `golden.rs` folds.
const HANDICAP: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/handicap-golden.json");

fn replay(stdin: &str) -> Output {
    let mut child = Command::new(BIN)
        .arg("replay")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("start `jackioh replay`");
    child
        .stdin
        .take()
        .expect("replay has a stdin")
        .write_all(stdin.as_bytes())
        .expect("write the game to replay");
    child.wait_with_output().expect("wait on replay")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// Pipes a fixture to `replay` and parses stdout as exactly one JSON object whose key set is
/// exactly `keys` (sorted).
fn answer(fixture: &str, keys: &[&str]) -> Value {
    let game = std::fs::read_to_string(fixture).expect("read the fixture");
    let output = replay(&game);
    let out = stdout(&output);
    let err = stderr(&output);
    assert!(output.status.success(), "replay exits 0:\n{out}{err}");
    assert_eq!(
        out.trim().lines().count(),
        1,
        "stdout is one answer line:\n{out}\nstderr:\n{err}"
    );
    let answer: Value = serde_json::from_str(out.trim())
        .unwrap_or_else(|e| panic!("stdout parses as one JSON object ({e}):\n{out}\nstderr:\n{err}"));
    let object = answer
        .as_object()
        .unwrap_or_else(|| panic!("the answer is an object:\n{out}\nstderr:\n{err}"));
    let mut names: Vec<&str> = object.keys().map(String::as_str).collect();
    names.sort_unstable();
    assert_eq!(names, keys, "the answer names exactly these fields:\n{out}");
    answer
}

#[test]
fn replay_hotseat_game_prints_one_line_with_hash_and_errors_only() {
    let answer = answer(HOTSEAT, &["errors", "hash"]);
    assert_eq!(
        answer["errors"],
        json!([]),
        "the hotseat game folds with no refused action: {answer}"
    );
    assert_eq!(
        answer,
        json!({"hash": HOTSEAT_HASH, "errors": []}),
        "the hotseat game folds to its pinned hash"
    );
}

#[test]
fn replay_duos_game_prints_one_line_with_hash_and_refused_at_only() {
    let answer = answer(DUOS, &["hash", "refusedAt"]);
    assert_eq!(
        answer["refusedAt"],
        Value::Null,
        "the co-op game refuses no action: {answer}"
    );
    assert_eq!(
        answer,
        json!({"hash": DUOS_HASH, "refusedAt": null}),
        "the co-op game folds to its pinned hash"
    );
}

#[test]
fn replay_handicapped_game_prints_pinned_hash() {
    let record: Value =
        serde_json::from_str(&std::fs::read_to_string(HANDICAP).expect("read the handicap fixture"))
            .expect("parse the handicap fixture");
    let want = format!("jackioh-fuzz-handicap-{HANDICAP_SEED}");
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
    let output = replay(&input.to_string());
    let out = stdout(&output);
    let err = stderr(&output);
    assert!(output.status.success(), "replay exits 0:\n{out}{err}");
    assert_eq!(
        out.trim().lines().count(),
        1,
        "stdout is one answer line:\n{out}\nstderr:\n{err}"
    );
    let answer: Value = serde_json::from_str(out.trim())
        .unwrap_or_else(|e| panic!("stdout parses as one JSON object ({e}):\n{out}\nstderr:\n{err}"));
    let object = answer
        .as_object()
        .unwrap_or_else(|| panic!("the answer is an object:\n{out}\nstderr:\n{err}"));
    let mut names: Vec<&str> = object.keys().map(String::as_str).collect();
    names.sort_unstable();
    assert_eq!(
        names,
        ["errors", "hash"],
        "the answer names exactly these fields:\n{out}"
    );
    assert_eq!(
        answer,
        json!({"hash": HANDICAP_HASH, "errors": []}),
        "the handicapped game folds to its pinned hash"
    );
}

#[test]
fn replay_garbage_stdin_exits_nonzero() {
    for stdin in ["this is not json", "{}"] {
        let output = replay(stdin);
        assert!(
            !output.status.success(),
            "stdin {stdin:?} exits non-zero:\n{}{}",
            stdout(&output),
            stderr(&output)
        );
    }
}

#[test]
fn replay_refuses_custom_cards_and_unknown_catalog_at_the_binary_boundary() {
    let game = std::fs::read_to_string(HOTSEAT).expect("read the fixture");

    let mut custom: Value = serde_json::from_str(&game).expect("parse the fixture");
    custom["customCards"] = json!([{
        "id": "custom-burner",
        "version": 1,
        "frame": { "name": "Burner", "type": "Spell", "cost": 0, "rarity": "Common" },
        "source": "return Card {}"
    }]);
    let output = replay(&custom.to_string());
    let out = stdout(&output);
    let err = stderr(&output);
    assert!(
        !output.status.success(),
        "a game carrying custom cards exits non-zero:\n{out}{err}"
    );
    assert!(
        out.trim().is_empty(),
        "a refused game prints no one-line answer object:\n{out}\nstderr:\n{err}"
    );
    assert!(
        err.contains("custom cards"),
        "the refusal names custom cards:\n{out}{err}"
    );

    let mut versioned: Value = serde_json::from_str(&game).expect("parse the fixture");
    versioned["catalogVersion"] = json!("v-gone");
    let output = replay(&versioned.to_string());
    let out = stdout(&output);
    let err = stderr(&output);
    assert!(
        !output.status.success(),
        "a game on an uncarried catalog exits non-zero:\n{out}{err}"
    );
    assert!(
        out.trim().is_empty(),
        "a refused game prints no one-line answer object:\n{out}\nstderr:\n{err}"
    );
    assert!(
        err.contains("earlier_patch"),
        "the refusal names earlier_patch:\n{out}{err}"
    );
}
