//! `jackioh fuzz --json` on the built binary (#6751): one seed of each wave the
//! merge queue plays (`scripts/fuzz-slice.sh`'s plain, handicap and Duos
//! waves) prints exactly one JSON object carrying the fields the queue reads
//! (`.failures[].seed`, `.signature`, the `message` it shows). The slice's jq
//! reads that stdout and its `judge` step compares signatures across builds,
//! and the in-process `wave.json()` unit tests cannot catch a stray printed
//! line or a flag that stopped selecting the wave. Assertions hold the shape
//! only, never a timing or a score, so card-content drift cannot flake them.

use std::process::{Command, Output};

use serde_json::Value;

const BIN: &str = env!("CARGO_BIN_EXE_jackioh");

/// Plays seed 1 of the wave `flags` select, as `fuzz-slice.sh` does (`--from`
/// and `--json` both set, so no "changed by this pull request" lines print),
/// and returns the report parsed from the whole of stdout.
fn play(flags: &[&str]) -> Value {
    let mut args = vec!["fuzz"];
    args.extend_from_slice(flags);
    args.extend_from_slice(&["--from", "1", "--seeds", "1", "--json"]);
    let output: Output = Command::new(BIN).args(&args).output().expect("jackioh runs");
    let out = String::from_utf8_lossy(&output.stdout).into_owned();
    let err = String::from_utf8_lossy(&output.stderr).into_owned();
    let report: Value = serde_json::from_str(&out)
        .unwrap_or_else(|e| panic!("stdout is not one JSON object ({e}):\n{out}\nstderr:\n{err}"));
    assert!(report.is_object(), "stdout is not an object:\n{out}");
    assert_eq!(report["from"], 1, "{out}{err}");
    assert_eq!(report["ran"], 1, "{out}{err}");
    let failures = report["failures"]
        .as_array()
        .unwrap_or_else(|| panic!("`failures` is not an array:\n{out}{err}"));
    // The slice branches on the exit status and on a failure to read: a clean
    // exit carries no failure, a failed exit names the seed it failed on.
    assert_eq!(
        output.status.success(),
        failures.is_empty(),
        "exit {:?} disagrees with the failures:\n{out}{err}",
        output.status.code()
    );
    assert_eq!(
        report["passed"].as_u64(),
        Some(1 - failures.len() as u64),
        "`passed` is not ran minus the failures:\n{out}{err}"
    );
    for failure in failures {
        assert!(failure["seed"].is_u64(), "failure without a `seed`: {failure}");
        assert!(
            failure["message"].is_string(),
            "failure without a `message`: {failure}"
        );
        assert!(
            failure["signature"].as_str().is_some_and(|s| !s.is_empty()),
            "failure without a `signature`: {failure}"
        );
    }
    report
}

#[test]
fn fuzz_json_plain_wave_is_one_object_with_the_queues_fields() {
    play(&[]);
}

#[test]
fn fuzz_json_handicap_wave_is_one_object_with_the_queues_fields() {
    play(&["--handicap"]);
}

#[test]
fn fuzz_json_duos_wave_is_one_object_with_the_queues_fields() {
    play(&["--duos"]);
}
