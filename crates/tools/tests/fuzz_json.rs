//! `jackioh fuzz --json` on the built binary (#6751): the plain and Jlards waves play one seed each,
//! the handicap and Duos waves four each.

use std::process::{Command, Output};

use serde_json::Value;

#[path = "support.rs"]
pub mod support;

use support::{BIN, jackioh, stderr, stdout};

fn assert_failure_location(failure: &Value) {
    assert!(
        failure["stage"].as_str().is_some_and(|s| !s.is_empty()),
        "failure without a `stage`: {failure}"
    );
    assert!(failure["step"].is_i64(), "failure without a `step`: {failure}");
    assert!(failure["turn"].is_i64(), "failure without a `turn`: {failure}");
    if !failure["trace"].is_null() {
        let trace = &failure["trace"];
        assert!(
            trace["label"].as_str().is_some_and(|s| !s.is_empty()),
            "failure without a trace `label`: {failure}"
        );
        assert!(trace["events"].is_array(), "trace without `events`: {failure}");
    }
}

fn assert_every_failure_located(report: &Value) {
    for failure in report["failures"].as_array().expect("failures is a list") {
        assert_failure_location(failure);
    }
}

fn play(flags: &[&str], seeds: u64) -> Value {
    let mut args = vec!["fuzz"];
    args.extend_from_slice(flags);
    let seeds_arg = seeds.to_string();
    args.extend_from_slice(&["--from", "1", "--seeds", &seeds_arg, "--json"]);
    let output: Output = jackioh(&args);
    let out = stdout(&output);
    let err = stderr(&output);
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
    assert_every_failure_located(&play(&[], 1));
}

#[test]
fn fuzz_json_handicap_wave_is_one_object_with_the_queues_fields() {
    // Seeds 1 to 4 rotate over Medium/Hard and over p1/p2 (`handicap_for_seed`'s four-cycle),
    // so a pull request plays every handicap setup through the shipped binary. The dealt-seats
    // dimension stays with the queue slice and the daily run.
    assert_every_failure_located(&play(&["--handicap"], 4));
}

#[test]
fn fuzz_json_duos_wave_is_one_object_with_the_queues_fields() {
    // Seeds 1 to 4 rotate team B through the AI team at Medium, Hard, then people (R3731002), then Easy
    // (`duos_fuzz.rs` pins seeds 1, 2 and 4, and seed 3 as people), so a pull request plays every
    // team-B setup through the shipped binary. The dealt-seats dimension (16 seeds) stays with the
    // queue slice and the daily run.
    let report = play(&["--duos"], 4);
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
fn fuzz_json_jlards_wave_is_one_object_with_the_queues_fields() {
    assert_every_failure_located(&play(&["--jlards"], 1));
}

#[test]
fn fuzz_json_stalled_wave_names_the_seed_and_exits_1() {
    let stalled = || {
        let output: Output = Command::new(BIN)
            .args(["fuzz", "--from", "1", "--seeds", "20", "--json"])
            .env("JACKIOH_SEED_STALL_BOUND_SECS", "0")
            .env("JACKIOH_SEED_HEARTBEAT_SECS", "0.01")
            // Two threads whatever the host's cores, so most of the 20 seeds have not started at the stall.
            .env("RAYON_NUM_THREADS", "2")
            .output()
            .expect("jackioh runs");
        assert_eq!(output.status.code(), Some(1), "a stalled wave exits 1");
        let out = String::from_utf8_lossy(&output.stdout).into_owned();
        let err = String::from_utf8_lossy(&output.stderr).into_owned();
        serde_json::from_str::<Value>(&out)
            .unwrap_or_else(|e| panic!("stdout is not one JSON object ({e}):\n{out}\nstderr:\n{err}"))
    };
    // #7192: only the seeds running past the bound are stalls; the ones the stall stopped short of it are
    // `notRun`, neither passed nor failed, so the queue's judge never replays a healthy seed on the base.
    for report in [stalled(), stalled()] {
        assert_eq!(report["from"], 1, "{report}");
        assert_eq!(report["ran"], 20, "{report}");
        let failures = report["failures"].as_array().expect("failures is a list");
        assert!(
            !failures.is_empty(),
            "the seeds past the bound are stalls:\n{report}"
        );
        let not_run: Vec<u64> = report["notRun"]
            .as_array()
            .expect("the seeds the stall stopped are listed")
            .iter()
            .map(|seed| seed.as_u64().expect("a seed"))
            .collect();
        assert!(
            !not_run.is_empty(),
            "20 seeds outnumber the wave's threads:\n{report}"
        );
        let passed = report["passed"].as_u64().expect("a count");
        assert_eq!(
            failures.len() as u64 + not_run.len() as u64 + passed,
            20,
            "every seed is a stall, not run or passed:\n{report}"
        );
        for failure in failures {
            let seed = failure["seed"].as_u64().expect("a seed");
            assert!(
                !not_run.contains(&seed),
                "seed {seed} is both a stall and not run:\n{report}"
            );
            assert!(
                failure["message"]
                    .as_str()
                    .is_some_and(|message| message.contains("SEED_STALL_BOUND_SECS")),
                "{failure}"
            );
            assert_eq!(
                failure["signature"], failures[0]["signature"],
                "one stall signature:\n{report}"
            );
            assert!(
                failure["signature"]
                    .as_str()
                    .is_some_and(|signature| signature.starts_with("[stall] ")),
                "{failure}"
            );
            assert_failure_location(failure);
            assert_eq!(failure["stage"], "stall", "{failure}");
            assert_eq!(failure["step"], -1, "{failure}");
            assert_eq!(failure["turn"], -1, "{failure}");
            assert!(failure["trace"].is_null(), "{failure}");
        }
    }
}

/// #8518: the 1v1 waves' heaviest actions say how deep their causes ran.
#[test]
fn fuzz_json_heaviest_events_carry_their_chain_depth() {
    let report = play(&[], 1);
    let events = report["heaviest"]["events"].as_array().expect("heaviest events");
    assert!(!events.is_empty(), "{report}");
    for heavy in events {
        assert!(heavy["depth"].is_u64(), "no `depth`: {heavy}");
    }
}
