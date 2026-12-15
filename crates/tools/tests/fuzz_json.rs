//! `jackioh fuzz --json` on the built binary (#6751): one seed per wave `scripts/fuzz-slice.sh` plays.

use std::process::{Command, Output};

use serde_json::Value;

const BIN: &str = env!("CARGO_BIN_EXE_jackioh");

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
    let report = play(&["--duos"]);
    // #7331: a failure carries its stage, step, turn and the step's trace, as the 1v1 waves' do.
    for failure in report["failures"].as_array().expect("failures is a list") {
        assert!(
            failure["stage"].as_str().is_some_and(|s| !s.is_empty()),
            "{failure}"
        );
        if failure["message"]
            .as_str()
            .is_some_and(|m| m.starts_with("panic: "))
        {
            continue;
        }
        assert!(failure["step"].is_u64(), "failure without a `step`: {failure}");
        assert!(failure["turn"].is_i64(), "failure without a `turn`: {failure}");
        let trace = &failure["trace"];
        assert!(
            trace["label"].as_str().is_some_and(|s| !s.is_empty()),
            "failure without a trace `label`: {failure}"
        );
        assert!(trace["events"].is_array(), "trace without `events`: {failure}");
    }
}

#[test]
fn fuzz_json_stalled_wave_names_the_seed_and_exits_1() {
    let stalled = || {
        let output: Output = Command::new(BIN)
            .args(["fuzz", "--from", "1", "--seeds", "20", "--json"])
            .env("JACKIOH_SEED_STALL_BOUND_SECS", "0")
            .env("JACKIOH_SEED_HEARTBEAT_SECS", "0.01")
            .output()
            .expect("jackioh runs");
        assert_eq!(output.status.code(), Some(1), "a stalled wave exits 1");
        let out = String::from_utf8_lossy(&output.stdout).into_owned();
        let err = String::from_utf8_lossy(&output.stderr).into_owned();
        serde_json::from_str::<Value>(&out)
            .unwrap_or_else(|e| panic!("stdout is not one JSON object ({e}):\n{out}\nstderr:\n{err}"))
    };
    let first = stalled();
    let second = stalled();
    for report in [&first, &second] {
        assert_eq!(report["from"], 1, "{report}");
        assert_eq!(report["ran"], 20, "{report}");
        let failures = report["failures"].as_array().expect("failures is a list");
        assert_eq!(failures.len(), 20, "no game finished before the stall:\n{report}");
        assert_eq!(report["passed"], 0, "{report}");
        for failure in failures {
            assert!(failure["seed"].is_u64(), "{failure}");
            assert!(
                failure["message"]
                    .as_str()
                    .is_some_and(|message| message.contains("SEED_STALL_BOUND_SECS")),
                "{failure}"
            );
            assert!(
                failure["signature"]
                    .as_str()
                    .is_some_and(|signature| signature.starts_with("[stall] ")),
                "{failure}"
            );
        }
    }
    assert_eq!(first["failures"], second["failures"]);
}
