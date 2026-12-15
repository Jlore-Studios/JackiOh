//! `jackioh fuzz --json` on the built binary (#6751): the plain and handicap waves play one seed each, the Duos wave four.

use std::process::{Command, Output};

use serde_json::Value;

const BIN: &str = env!("CARGO_BIN_EXE_jackioh");

fn play(flags: &[&str], seeds: u64) -> Value {
    let mut args = vec!["fuzz"];
    args.extend_from_slice(flags);
    let seeds_arg = seeds.to_string();
    args.extend_from_slice(&["--from", "1", "--seeds", &seeds_arg, "--json"]);
    let output: Output = Command::new(BIN).args(&args).output().expect("jackioh runs");
    let out = String::from_utf8_lossy(&output.stdout).into_owned();
    let err = String::from_utf8_lossy(&output.stderr).into_owned();
    let report: Value = serde_json::from_str(&out)
        .unwrap_or_else(|e| panic!("stdout is not one JSON object ({e}):\n{out}\nstderr:\n{err}"));
    assert!(report.is_object(), "stdout is not an object:\n{out}");
    assert_eq!(report["from"], 1, "{out}{err}");
    assert_eq!(report["ran"], seeds, "{out}{err}");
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
        Some(seeds - failures.len() as u64),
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
    play(&[], 1);
}

#[test]
fn fuzz_json_handicap_wave_is_one_object_with_the_queues_fields() {
    play(&["--handicap"], 1);
}

#[test]
fn fuzz_json_duos_wave_is_one_object_with_the_queues_fields() {
    // Seeds 1 to 4 rotate team B through the AI team at Medium, Hard, then people (R3731002), then Easy
    // (`duos_fuzz.rs` pins seeds 1, 2 and 4, and seed 3 as people), so a pull request plays every
    // team-B setup through the shipped binary. The dealt-seats dimension (16 seeds) stays with the
    // queue slice and the daily run.
    play(&["--duos"], 4);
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
