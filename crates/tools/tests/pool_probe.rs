//! The pool probe (#3117, R380) over the suites that draw from real cards: every random pool rotated one
//! place, as one more card would move every roll, so a test pinning where a roll lands fails here before
//! the pull request that adds a card to its pool does. super.yml's daily tests job runs it (#4181);
//! `sh scripts/pool-probe.sh` runs the same suites by hand, and ci.yml its cards leg in shards (#6114).

use std::io::Write as _;
use std::path::Path;
use std::process::Command;

/// The probe's shared flags: every test run whatever fails, offline, uncoloured; the four probes at
/// `CARDS_LIB_OPT_LEVELS` share one `target/pool-probe` build.
const PROBE_FLAGS: &[&str] = &[
    "--features",
    "jackioh-engine/pool-probe",
    "--no-fail-fast",
    "--offline",
    "--color",
    "never",
];
/// The package's tests at `cards lib`'s opt-levels (.github/ci/rust-test.toml).
const CARDS_LIB_OPT_LEVELS: &[&str] = &[
    "--config",
    "profile.test.package.jackioh-engine.opt-level=1",
    "--config",
    "profile.test.package.jackioh-cards.opt-level=0",
];
/// Built at the test profile instead: the tools' sims ran about 20 times slower at `cards lib`'s levels,
/// past the leg's 90 minutes (#5984).
const TEST_PROFILE_PACKAGES: &[&str] = &["jackioh-tools"];
const TARGET_DIR: &str = "target/pool-probe";
const STDERR_TAIL_LINES: usize = 80;

fn probe_args(package: &str) -> Vec<&'static str> {
    let mut args = PROBE_FLAGS.to_vec();
    if !TEST_PROFILE_PACKAGES.contains(&package) {
        args.extend_from_slice(CARDS_LIB_OPT_LEVELS);
    }
    args
}

fn failed(stdout: &str) -> Vec<&str> {
    stdout
        .lines()
        .filter_map(|line| line.strip_prefix("test ")?.strip_suffix(" ... FAILED"))
        .collect()
}

fn report(stdout: &str, stderr: &str, suite: &str, package: &str) -> String {
    let names = failed(stdout);
    if names.is_empty() {
        let lines: Vec<&str> = stderr.lines().collect();
        let tail = lines[lines.len().saturating_sub(STDERR_TAIL_LINES)..].join("\n");
        return format!("the pool probe failed before any test did:\n{tail}");
    }
    let listed: Vec<String> = names.iter().map(|name| format!("  {name}")).collect();
    format!(
        "the pool probe (every random pool rotated one place, #3117) failed {} of the {} tests: each \
         leans on where a roll lands, so the pull request that next adds a card to its pool would fail it \
         (R380):\n{}\n\
         Convert each as crates/engine/src/testkit/pool_probe.rs's header says: a test of a pool's content \
         or order reads it under `with_pool_shift(0, …)`; a test of a roll searches for it with `seed_where` \
         or `cursor_where` (#848) or builds the position directly. One runs alone with \
         `cargo test -p {package} --features jackioh-engine/pool-probe <name>`.",
        names.len(),
        suite,
        listed.join("\n"),
    )
}

fn run_probe(package: &str, suite: &str) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = Command::new(env!("CARGO"))
        .arg("test")
        .arg("-p")
        .arg(package)
        .args(probe_args(package))
        .arg("--target-dir")
        .arg(root.join(TARGET_DIR))
        .current_dir(&root)
        .output()
        .expect("cargo runs");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    // libtest captures `print!` and `eprint!` alone, so the summaries reach the daily log this way.
    {
        let mut log = std::io::stderr().lock();
        let mut in_failures = false;
        for line in stdout.lines() {
            in_failures |= line == "failures:";
            let summary = line.starts_with("test result:");
            if in_failures || summary {
                let _ = writeln!(log, "{line}");
            }
            in_failures &= !summary;
        }
    }
    assert!(
        output.status.success(),
        "{}",
        report(&stdout, &stderr, suite, package)
    );
}

#[test]
fn the_tools_probe_builds_at_the_test_profile_and_the_rest_at_cards_lib_s_levels() {
    let tools = probe_args("jackioh-tools");
    assert!(tools.iter().all(|arg| !arg.contains("opt-level")), "{tools:?}");
    for package in ["jackioh-cards", "jackioh-ai", "jackioh-server", "jackioh-shared"] {
        let args = probe_args(package);
        for level in CARDS_LIB_OPT_LEVELS
            .iter()
            .filter(|arg| arg.contains("opt-level"))
        {
            assert!(args.contains(level), "{package}: {args:?}");
        }
    }
    for package in [
        "jackioh-tools",
        "jackioh-cards",
        "jackioh-ai",
        "jackioh-server",
        "jackioh-shared",
    ] {
        let args = probe_args(package);
        for flag in ["jackioh-engine/pool-probe", "--offline"] {
            assert!(args.contains(&flag), "{package}: {args:?}");
        }
    }
}

const SCRIPT: &str = "scripts/pool-probe.sh";
const THIS_FILE: &str = "crates/tools/tests/pool_probe.rs";

/// What differs between `scripts/pool-probe.sh`'s `CARDS=` assignment (the cards leg of ci.yml's
/// `rust (pool probe, cards k/K)`, #6114) and this file's feature and `CARDS_LIB_OPT_LEVELS`, which the
/// daily probe builds at. Only those two are compared: the script's `CARDS` leaves out `--no-fail-fast`,
/// `--offline` and `--color`, which its shard run and `--list` do not all carry.
fn cards_leg_drift(script: &str) -> Result<(), String> {
    let line = script
        .lines()
        .find_map(|line| line.strip_prefix("CARDS=\""))
        .and_then(|rest| rest.strip_suffix('"'))
        .ok_or_else(|| {
            format!("{SCRIPT} has no `CARDS=\"…\"` line for {THIS_FILE}'s flags to be held against")
        })?;
    let tokens: Vec<&str> = line.split_whitespace().collect();
    let pairs = |flag: &str| -> Vec<(&str, &str)> {
        tokens
            .windows(2)
            .filter(|pair| pair[0] == flag)
            .map(|pair| (pair[0], pair[1]))
            .collect()
    };
    let mut problems = Vec::new();
    let feature = (PROBE_FLAGS[0], PROBE_FLAGS[1]);
    if !pairs(feature.0).contains(&feature) {
        problems.push(format!("{SCRIPT}'s CARDS lacks `{} {}`", feature.0, feature.1));
    }
    let mut want: Vec<(&str, &str)> = CARDS_LIB_OPT_LEVELS
        .chunks(2)
        .map(|pair| (pair[0], pair[1]))
        .collect();
    let mut got = pairs("--config");
    want.sort_unstable();
    got.sort_unstable();
    if want != got {
        problems.push(format!(
            "{SCRIPT}'s CARDS builds at {got:?} but CARDS_LIB_OPT_LEVELS is {want:?}"
        ));
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "the pool probe's cards leg drifted between {SCRIPT} and {THIS_FILE}: {}",
            problems.join("; ")
        ))
    }
}

/// Guards `scripts/pool-probe.sh`'s `CARDS=` line, which its header says runs at this file's opt-levels.
#[test]
fn the_script_s_cards_leg_builds_at_cards_lib_s_levels() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let script = std::fs::read_to_string(root.join(SCRIPT)).expect("the script reads");
    if let Err(drift) = cards_leg_drift(&script) {
        panic!("{drift}");
    }
}

#[test]
fn a_drifted_cards_leg_names_both_files() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let script = std::fs::read_to_string(root.join(SCRIPT)).expect("the script reads");
    let drifted = [
        ("jackioh-engine.opt-level=1", "jackioh-engine.opt-level=2"),
        ("jackioh-cards.opt-level=0", "jackioh-cards.opt-level=1"),
        ("--features jackioh-engine/pool-probe", "--features other"),
        (" --config profile.test.package.jackioh-cards.opt-level=0\"", "\""),
        (
            "jackioh-cards.opt-level=0\"",
            "jackioh-cards.opt-level=0 --config profile.test.package.jackioh-tools.opt-level=0\"",
        ),
        ("CARDS=\"", "LEG=\""),
    ];
    for (from, to) in drifted {
        let mutated = script.replacen(from, to, 1);
        assert_ne!(mutated, script, "{from} is no longer in {SCRIPT}");
        let drift = cards_leg_drift(&mutated).expect_err(from);
        assert!(
            drift.contains(SCRIPT) && drift.contains(THIS_FILE),
            "{from}: {drift}"
        );
    }
}

#[test]
fn the_report_names_every_failed_test_and_both_fixes() {
    let stdout = "\
running 3 tests
test scripts::a::tests::pins_a_roll ... FAILED
test scripts::b::tests::holds ... ok
test scripts::c::tests::pins_an_order ... FAILED

failures:

---- scripts::a::tests::pins_a_roll stdout ----
assertion failed

failures:
    scripts::a::tests::pins_a_roll
    scripts::c::tests::pins_an_order

test result: FAILED. 1 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
";
    assert_eq!(
        failed(stdout),
        [
            "scripts::a::tests::pins_a_roll",
            "scripts::c::tests::pins_an_order"
        ]
    );
    let said = report(stdout, "", "cards'", "jackioh-cards");
    assert!(said.contains("failed 2 of the cards' tests"), "{said}");
    assert!(
        said.contains("cargo test -p jackioh-cards --features jackioh-engine/pool-probe"),
        "{said}"
    );
    for part in [
        "scripts::a::tests::pins_a_roll",
        "scripts::c::tests::pins_an_order",
        "with_pool_shift(0, …)",
        "seed_where",
        "cursor_where",
    ] {
        assert!(said.contains(part), "{part} missing from: {said}");
    }
    assert!(!said.contains("scripts::b::"), "{said}");
    let ai = report(stdout, "", "AI's", "jackioh-ai");
    assert!(ai.contains("failed 2 of the AI's tests"), "{ai}");
    assert!(
        ai.contains("cargo test -p jackioh-ai --features jackioh-engine/pool-probe"),
        "{ai}"
    );
    let shared = report(stdout, "", "shared's", "jackioh-shared");
    assert!(shared.contains("failed 2 of the shared's tests"), "{shared}");
    assert!(
        shared.contains("cargo test -p jackioh-shared --features jackioh-engine/pool-probe"),
        "{shared}"
    );
    let broken = report(
        "",
        "error: could not compile `jackioh-cards` (lib test) due to 1 previous error",
        "cards'",
        "jackioh-cards",
    );
    assert!(broken.contains("could not compile"), "{broken}");
}

#[test]
#[ignore = "daily: rebuilds the cards' tests under the pool-probe feature and runs them, about five minutes; the engine's pool_probe canary keeps the rotation itself per pull request"]
fn every_cards_test_passes_with_every_random_pool_rotated() {
    run_probe("jackioh-cards", "cards'");
}

#[test]
#[ignore = "daily: rebuilds the AI's tests under the pool-probe feature and runs them; the engine's pool_probe canary keeps the rotation itself per pull request"]
fn every_ai_test_passes_with_every_random_pool_rotated() {
    run_probe("jackioh-ai", "AI's");
}

#[test]
#[ignore = "daily: rebuilds the server's tests under the pool-probe feature and runs them; the engine's pool_probe canary keeps the rotation itself per pull request"]
fn every_server_test_passes_with_every_random_pool_rotated() {
    run_probe("jackioh-server", "server's");
}

#[test]
#[ignore = "daily: rebuilds the tools' tests under the pool-probe feature and runs them; the engine's pool_probe canary keeps the rotation itself per pull request"]
fn every_tools_test_passes_with_every_random_pool_rotated() {
    run_probe("jackioh-tools", "tools'");
}

#[test]
#[ignore = "daily: rebuilds the shared logic's tests under the pool-probe feature and runs them; the engine's pool_probe canary keeps the rotation itself per pull request"]
fn every_shared_test_passes_with_every_random_pool_rotated() {
    run_probe("jackioh-shared", "shared's");
}
