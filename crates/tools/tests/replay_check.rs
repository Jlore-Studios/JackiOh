//! `jackioh replay-check` on the built binary (SPEC §9.2, §9.3; SURFACE §12): pipes the
//! hotseat game plus its in-process folded `state` through the binary exactly as
//! `e2e/support/tasks/replay.ts` does, and holds stdout to the single three-field answer object
//! the browser parses. The unit tests in `replay.rs` guard the folding function; this file guards
//! the bytes the browser reads, so a stray `println!` or a renamed field fails here, not in Cypress.

use std::io::Write as _;
use std::process::{Command, Output, Stdio};

use jackioh_engine::replay::{FoldArgs, fold};
use jackioh_engine::testkit::golden::HOTSEAT_HASH;
use serde_json::{Value, json};

#[path = "fixtures/hashes.rs"]
pub mod hashes;

#[path = "support.rs"]
pub mod support;

use hashes::{DEALT_HASH, HANDICAP_HASH, HANDICAP_SEED};
use support::{BIN, DUOS, HOTSEAT, handicap_fold_input, stderr, stdout};

/// The pinned dealt-seats 1v1 record `golden.rs` folds.
const DEALT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/dealt-golden.json");

fn hotseat_game() -> Value {
    serde_json::from_str(&std::fs::read_to_string(HOTSEAT).expect("read the hotseat fixture"))
        .expect("parse the hotseat fixture")
}

/// The hotseat game plus its `state` folded in-process, the shape `replay.rs` builds inside its
/// unit tests before feeding the real binary boundary.
fn hotseat_check_input() -> Value {
    jackioh_cards::register_all();
    let mut input = hotseat_game();
    let args: FoldArgs = serde_json::from_value(input.clone()).expect("fold the hotseat fixture");
    let state = serde_json::to_value(fold(&args).state).expect("serialize the folded state");
    input["state"] = state;
    input
}

/// The handicapped game plus its `state` folded in-process. The golden record holds
/// `{v, seed, args, begin, steps, end}` while `replay-check` reads
/// `{seed, decks, log, state, handicaps?, dealt?}`, so the input is derived from the record
/// (setup from `args`, the log from `steps[].a`) and folded like `hotseat_check_input`.
fn handicap_check_input() -> Value {
    jackioh_cards::register_all();
    let mut input = handicap_fold_input(HANDICAP_SEED);
    let args: FoldArgs = serde_json::from_value(input.clone()).expect("fold the handicapped game");
    let state = serde_json::to_value(fold(&args).state).expect("serialize the folded state");
    input["state"] = state;
    input
}

/// The dealt-seats game plus its `state` folded in-process. The golden record holds
/// `{v, seed, args, begin, steps, end}` while `replay-check` reads
/// `{seed, decks, log, state, handicaps?, dealt?}`, so the input is derived from the record
/// (setup from `args`, the log from `steps[].a`) and folded like `handicap_check_input`.
/// `handicaps` is omitted, matching what the browser sends (its conditional spread in
/// `e2e/support/tasks/replay.ts` forwards only defined fields).
fn dealt_check_input() -> Value {
    jackioh_cards::register_all();
    let record: Value =
        serde_json::from_str(&std::fs::read_to_string(DEALT).expect("read the dealt fixture"))
            .expect("parse the dealt fixture");
    assert_eq!(
        record["args"]["seed"].as_str(),
        Some("jackioh-fuzz-58"),
        "the dealt fixture is the pinned seed's record"
    );
    assert_eq!(
        record["args"]["dealt"],
        json!(["p1"]),
        "the dealt fixture carries its dealt seats"
    );
    let log: Vec<Value> = record["steps"]
        .as_array()
        .expect("the dealt record holds steps")
        .iter()
        .map(|step| step["a"].clone())
        .collect();
    let mut input = json!({
        "seed": record["args"]["seed"].clone(),
        "decks": record["args"]["decks"].clone(),
        "dealt": record["args"]["dealt"].clone(),
        "log": log,
    });
    assert_eq!(
        input["dealt"],
        json!(["p1"]),
        "the dealt input carries its dealt seats"
    );
    let args: FoldArgs = serde_json::from_value(input.clone()).expect("fold the dealt game");
    let state = serde_json::to_value(fold(&args).state).expect("serialize the folded state");
    input["state"] = state;
    input
}

fn replay_check(stdin: &str) -> Output {
    let mut child = Command::new(BIN)
        .arg("replay-check")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("start `jackioh replay-check`");
    child
        .stdin
        .take()
        .expect("replay-check has a stdin")
        .write_all(stdin.as_bytes())
        .expect("write the game to replay-check");
    child.wait_with_output().expect("wait on replay-check")
}

/// Parses stdout as exactly one JSON object whose key set is exactly the three fields the browser
/// reads (`replay.ts`'s `isCheckAnswer` plus the exactness a stray line or an added field breaks).
fn answer(output: &Output) -> Value {
    let out = stdout(output);
    let err = stderr(output);
    assert!(output.status.success(), "replay-check exits 0:\n{out}{err}");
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
    let keys: Vec<&str> = object.keys().map(String::as_str).collect();
    assert_eq!(
        keys,
        ["browserHash", "errors", "replayHash"],
        "the answer names exactly the three fields the browser reads:\n{out}"
    );
    assert!(answer["replayHash"].is_string(), "replayHash is a string:\n{out}");
    assert!(
        answer["browserHash"].is_string(),
        "browserHash is a string:\n{out}"
    );
    assert!(answer["errors"].is_array(), "errors is an array:\n{out}");
    answer
}

#[test]
fn replay_check_clean_game_prints_one_answer_object_with_the_three_typed_fields() {
    let input = hotseat_check_input();
    let output = replay_check(&input.to_string());
    let answer = answer(&output);
    assert_eq!(
        answer,
        json!({"replayHash": HOTSEAT_HASH, "browserHash": HOTSEAT_HASH, "errors": []}),
        "the clean game folds to its pinned hash with no errors"
    );
}

#[test]
fn replay_check_handicapped_game_folds_to_pinned_hash() {
    let input = handicap_check_input();
    let output = replay_check(&input.to_string());
    let answer = answer(&output);
    assert_eq!(
        answer,
        json!({"replayHash": HANDICAP_HASH, "browserHash": HANDICAP_HASH, "errors": []}),
        "the handicapped game folds to its pinned hash with no errors"
    );
}

#[test]
fn replay_check_dealt_seats_game_folds_to_pinned_hash() {
    let input = dealt_check_input();
    let output = replay_check(&input.to_string());
    let answer = answer(&output);
    assert_eq!(
        answer,
        json!({"replayHash": DEALT_HASH, "browserHash": DEALT_HASH, "errors": []}),
        "the dealt-seats game folds to its pinned hash with no errors"
    );
}

#[test]
fn replay_check_refused_action_exits_0_and_names_the_nonce() {
    let mut input = hotseat_check_input();
    input["log"].as_array_mut().unwrap().push(json!({
        "type": "attack", "attackerId": "no-such-card", "targetId": "hero-p2",
        "playerId": "p1", "nonce": "refused-1"
    }));
    let output = replay_check(&input.to_string());
    let answer = answer(&output);
    assert_eq!(answer["replayHash"], HOTSEAT_HASH, "{answer}");
    assert_eq!(answer["browserHash"], HOTSEAT_HASH, "{answer}");
    let errors = answer["errors"].as_array().unwrap();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0]["nonce"], "refused-1", "{errors:?}");
    assert!(
        errors[0]["error"].as_str().is_some_and(|error| !error.is_empty()),
        "{errors:?}"
    );
}

#[test]
fn replay_check_doctored_state_exits_0_with_diverging_hashes() {
    let mut input = hotseat_check_input();
    input["state"]["turn"] = json!(input["state"]["turn"].as_i64().unwrap() + 1);
    let output = replay_check(&input.to_string());
    let answer = answer(&output);
    assert_eq!(answer["replayHash"], HOTSEAT_HASH, "{answer}");
    assert_ne!(answer["browserHash"], answer["replayHash"], "{answer}");
    assert_eq!(answer["errors"], json!([]), "{answer}");
}

#[test]
fn replay_check_garbage_stdin_exits_nonzero() {
    let output = replay_check("this is not json");
    assert!(
        !output.status.success(),
        "non-JSON stdin exits non-zero:\n{}{}",
        stdout(&output),
        stderr(&output)
    );

    let output = replay_check(&hotseat_game().to_string());
    assert!(
        !output.status.success(),
        "a game without `state` exits non-zero:\n{}{}",
        stdout(&output),
        stderr(&output)
    );
}

#[test]
fn replay_check_refuses_co_op_bad_state_and_custom_cards_at_the_binary_boundary() {
    let duos = std::fs::read_to_string(DUOS).expect("read the co-op fixture");
    let output = replay_check(&duos);
    let out = stdout(&output);
    let err = stderr(&output);
    assert!(
        !output.status.success(),
        "a co-op game exits non-zero:\n{out}{err}"
    );
    assert!(
        out.trim().is_empty(),
        "a refused game prints no answer object:\n{out}\nstderr:\n{err}"
    );
    assert!(
        err.contains("co-op"),
        "the refusal names co-op input:\n{out}{err}"
    );

    let mut bad_state = hotseat_check_input();
    bad_state["state"] = json!({"seed": "x"});
    let output = replay_check(&bad_state.to_string());
    let out = stdout(&output);
    let err = stderr(&output);
    assert!(
        !output.status.success(),
        "a game with an undecodable state exits non-zero:\n{out}{err}"
    );
    assert!(
        out.trim().is_empty(),
        "a refused game prints no answer object:\n{out}\nstderr:\n{err}"
    );
    assert!(
        err.contains("state object"),
        "the refusal names the state object:\n{out}{err}"
    );

    let mut custom = hotseat_check_input();
    custom["customCards"] = json!([{
        "id": "custom-burner",
        "version": 1,
        "frame": { "name": "Burner", "type": "Spell", "cost": 0, "rarity": "Common" },
        "source": "return Card {}"
    }]);
    let output = replay_check(&custom.to_string());
    let out = stdout(&output);
    let err = stderr(&output);
    assert!(
        !output.status.success(),
        "a game carrying custom cards exits non-zero:\n{out}{err}"
    );
    assert!(
        out.trim().is_empty(),
        "a refused game prints no answer object:\n{out}\nstderr:\n{err}"
    );
    assert!(
        err.contains("custom cards"),
        "the refusal names custom cards:\n{out}{err}"
    );
}

/// R767000: a game recorded on a catalog this build does not carry is refused before anything is
/// folded, at the bytes the browser reads: exit 1, no answer object, the reason on stderr.
#[test]
fn replay_check_refuses_unknown_and_non_string_catalog_at_the_binary_boundary() {
    let mut gone = hotseat_check_input();
    gone["catalogVersion"] = json!("v-gone");
    let output = replay_check(&gone.to_string());
    let out = stdout(&output);
    let err = stderr(&output);
    assert_eq!(
        output.status.code(),
        Some(1),
        "a game on an uncarried catalog exits 1:\n{out}{err}"
    );
    assert!(
        out.trim().is_empty(),
        "a refused game prints no answer object:\n{out}\nstderr:\n{err}"
    );
    assert!(
        err.contains("earlier_patch"),
        "the refusal names `earlier_patch`:\n{out}{err}"
    );

    let mut non_string = hotseat_check_input();
    non_string["catalogVersion"] = json!(7);
    let output = replay_check(&non_string.to_string());
    let out = stdout(&output);
    let err = stderr(&output);
    assert_eq!(
        output.status.code(),
        Some(1),
        "a non-string catalogVersion exits 1:\n{out}{err}"
    );
    assert!(
        out.trim().is_empty(),
        "a refused game prints no answer object:\n{out}\nstderr:\n{err}"
    );
    assert!(
        err.contains("catalogVersion") && err.contains("not a string"),
        "the refusal names the non-string catalogVersion:\n{out}{err}"
    );
}
