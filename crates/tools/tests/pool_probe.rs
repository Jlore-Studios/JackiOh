//! The pool probe (#3117, R380) over the suites that draw from real cards: every random pool rotated one
//! place, as one more card would move every roll, so a test pinning where a roll lands fails here before
//! the pull request that adds a card to its pool does. super.yml's daily tests job runs it (#4181);
//! `sh scripts/pool-probe.sh` runs the same suites by hand, and ci.yml its cards leg in shards (#6114).
//! Its legs there are kept by hand, so tests here hold them to the probe tests below (#6648) and hold the
//! daily legs to every crate with a daily test, once (#8286, #9332).

use std::collections::BTreeSet;
use std::io::Write as _;
use std::path::{Path, PathBuf};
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

/// The string a Python or TOML file's top-level `NAME = "…"` line holds.
fn python_str(source: &str, name: &str) -> String {
    let prefix = format!("{name} = \"");
    let line = source
        .lines()
        .find_map(|line| line.strip_prefix(&prefix))
        .unwrap_or_else(|| panic!("{name} = \"…\" is not in the file"));
    line.strip_suffix('"')
        .unwrap_or_else(|| panic!("{name} is not one plain string"))
        .to_string()
}

// scripts/failures.py slices this report on `PROBE_START` and `PROBE_END`; the test below holds it to both.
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

/// The packages the daily probe runs: the first string argument of each `run_probe("…", …)` call in `source`.
fn probe_suites(source: &str) -> Vec<String> {
    let mut suites: Vec<String> = source
        .lines()
        .filter_map(|line| line.trim_start().strip_prefix("run_probe(\""))
        .filter_map(|rest| Some(rest[..rest.find('"')?].to_string()))
        .collect();
    suites.sort_unstable();
    suites
}

/// What differs between `scripts/pool-probe.sh`'s full-run `cargo test` lines and the daily probe in
/// `source` (this file): the packages (the union of their `-p`s is `source`'s suites), the feature on every
/// line, and the opt-levels, which `CARDS_LIB_OPT_LEVELS` sets for every line but the one building
/// `TEST_PROFILE_PACKAGES`, whose line carries none. `--offline`, `--color` and the target dir stay by hand.
fn full_run_drift(script: &str, source: &str) -> Result<(), String> {
    let joined = script.replace("\\\n", " ");
    let lines: Vec<Vec<&str>> = joined
        .lines()
        .map(str::trim_start)
        .map(|line| line.strip_prefix("exec ").unwrap_or(line))
        .filter(|line| line.starts_with("cargo test") && !line.contains("$CARDS"))
        .map(|line| line.split_whitespace().collect())
        .collect();
    if lines.is_empty() {
        return Err(format!(
            "{SCRIPT} has no full-run `cargo test` line for {THIS_FILE}'s suites to be held against"
        ));
    }
    let mut suites = probe_suites(source);
    let mut problems = Vec::new();
    if suites.len() < 5 {
        problems.push(format!(
            "{THIS_FILE} runs only {suites:?}, fewer than the five suites"
        ));
    }
    let mut packages: Vec<String> = Vec::new();
    let feature = (PROBE_FLAGS[0], PROBE_FLAGS[1]);
    let mut want_levels: Vec<(&str, &str)> = CARDS_LIB_OPT_LEVELS
        .chunks(2)
        .map(|pair| (pair[0], pair[1]))
        .collect();
    want_levels.sort_unstable();
    for tokens in &lines {
        let pairs = |flag: &str| -> Vec<(&str, &str)> {
            tokens
                .windows(2)
                .filter(|pair| pair[0] == flag)
                .map(|pair| (pair[0], pair[1]))
                .collect()
        };
        let line_packages: Vec<&str> = pairs("-p").iter().map(|pair| pair.1).collect();
        packages.extend(line_packages.iter().map(|package| package.to_string()));
        if !pairs(feature.0).contains(&feature) {
            problems.push(format!(
                "{SCRIPT}'s {line_packages:?} run lacks `{} {}`",
                feature.0, feature.1
            ));
        }
        let at_test_profile = line_packages
            .iter()
            .filter(|package| TEST_PROFILE_PACKAGES.contains(package))
            .count();
        let mut got = pairs("--config");
        got.sort_unstable();
        if at_test_profile == line_packages.len() {
            if !got.is_empty() {
                problems.push(format!(
                    "{SCRIPT}'s {line_packages:?} run builds at {got:?} but those packages build at the test profile"
                ));
            }
        } else if at_test_profile != 0 {
            problems.push(format!(
                "{SCRIPT}'s {line_packages:?} run mixes packages built at the test profile with ones built at \
                 CARDS_LIB_OPT_LEVELS"
            ));
        } else if got != want_levels {
            problems.push(format!(
                "{SCRIPT}'s {line_packages:?} run builds at {got:?} but CARDS_LIB_OPT_LEVELS is {want_levels:?}"
            ));
        }
    }
    packages.sort_unstable();
    suites.dedup();
    if packages != suites {
        problems.push(format!(
            "{SCRIPT} runs {packages:?} but {THIS_FILE} runs {suites:?}"
        ));
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "the pool probe's full run drifted between {SCRIPT} and {THIS_FILE}: {}",
            problems.join("; ")
        ))
    }
}

/// Guards `scripts/pool-probe.sh`'s by-hand full run: the daily probe's suites, feature and opt-levels.
#[test]
fn the_script_s_full_run_builds_the_daily_suites_at_the_daily_levels() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let script = std::fs::read_to_string(root.join(SCRIPT)).expect("the script reads");
    let source = std::fs::read_to_string(root.join(THIS_FILE)).expect("this file reads");
    if let Err(drift) = full_run_drift(&script, &source) {
        panic!("{drift}");
    }
}

#[test]
fn a_drifted_full_run_names_both_files() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let script = std::fs::read_to_string(root.join(SCRIPT)).expect("the script reads");
    let source = std::fs::read_to_string(root.join(THIS_FILE)).expect("this file reads");
    let drifted = [
        ("-p jackioh-ai ", ""),
        ("-p jackioh-shared ", "-p jackioh-shared -p jackioh-foo "),
        ("-p jackioh-tools ", ""),
        (
            "  --config profile.test.package.jackioh-engine.opt-level=1 \\\n",
            "",
        ),
        (
            "jackioh-cards.opt-level=0 \"$@\"",
            "jackioh-cards.opt-level=2 \"$@\"",
        ),
        (
            "  --features jackioh-engine/pool-probe --no-fail-fast \\\n",
            "  --features other --no-fail-fast \\\n",
        ),
        (
            "cargo test -p jackioh-tools --features",
            "cargo test -p jackioh-tools --config profile.test.package.jackioh-cards.opt-level=0 --features",
        ),
        ("cargo test -p jackioh-cards", "echo -p jackioh-cards"),
        ("cargo test -p jackioh-tools", "echo -p jackioh-tools"),
    ];
    for (from, to) in drifted {
        let mutated = script.replacen(from, to, 1);
        assert_ne!(mutated, script, "{from} is no longer in {SCRIPT}");
        let drift = full_run_drift(&mutated, &source).expect_err(from);
        assert!(
            drift.contains(SCRIPT) && drift.contains(THIS_FILE),
            "{from}: {drift}"
        );
    }
    let more_source = format!("{source}\n    run_probe(\"jackioh-foo\", \"foo's\");\n");
    let drift = full_run_drift(&script, &more_source).expect_err("a sixth suite");
    assert!(
        drift.contains(SCRIPT) && drift.contains(THIS_FILE) && drift.contains("jackioh-foo"),
        "{drift}"
    );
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
    // The triage's `PROBE_START` and `PROBE_END`, read from scripts/failures.py: its lines' shape.
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let triage = std::fs::read_to_string(root.join("scripts/failures.py")).expect("failures.py reads");
    let (probe_start, probe_end) = (
        python_str(&triage, "PROBE_START"),
        python_str(&triage, "PROBE_END"),
    );
    let lines: Vec<&str> = said.lines().collect();
    assert!(lines[0].contains(&probe_start), "{probe_start:?} not in {said}");
    assert_eq!(
        lines[1..3],
        [
            "  scripts::a::tests::pins_a_roll",
            "  scripts::c::tests::pins_an_order"
        ],
        "{said}"
    );
    assert!(
        lines[3].starts_with(&probe_end),
        "{probe_end:?} does not begin line 3 of {said}"
    );
    assert!(
        lines[3].contains("cargo test -p jackioh-cards --features jackioh-engine/pool-probe"),
        "{said}"
    );
    assert_eq!(lines.len(), 4, "{said}");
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

const WORKFLOW: &str = ".github/workflows/super.yml";
const PROBE_TEST_PREFIX: &str = "every_";
const PROBE_TEST_SUFFIX: &str = "_passes_with_every_random_pool_rotated";
const PROBE_TARGET: &str = "--test pool_probe";

/// The probe tests this file declares: a `fn every_*_passes_with_every_random_pool_rotated(` at the start
/// of a line, so the strings and comments that name the pattern are not counted.
fn probe_tests(source: &str) -> Vec<String> {
    source
        .lines()
        .filter_map(|line| {
            let name = line.trim_start().strip_prefix("fn ")?.split('(').next()?;
            (name.starts_with(PROBE_TEST_PREFIX) && name.ends_with(PROBE_TEST_SUFFIX))
                .then(|| name.to_string())
        })
        .collect()
}

/// One `daily-tests` leg of super.yml; a leg with no `args` has an empty one.
struct Leg {
    key: String,
    targets: String,
    args: String,
}

/// Every `daily-tests` leg of super.yml.
fn daily_legs(workflow: &str) -> Result<Vec<Leg>, String> {
    let root: yaml_serde::Value =
        yaml_serde::from_str(workflow).map_err(|error| format!("{WORKFLOW}: {error}"))?;
    let legs = root
        .get("jobs")
        .and_then(|jobs| jobs.get("daily-tests"))
        .and_then(|job| job.get("strategy"))
        .and_then(|strategy| strategy.get("matrix"))
        .and_then(|matrix| matrix.get("include"))
        .and_then(|include| include.as_sequence())
        .ok_or_else(|| format!("{WORKFLOW} has no jobs.daily-tests.strategy.matrix.include list"))?;
    let text = |leg: &yaml_serde::Value, field: &str| -> String {
        leg.get(field)
            .and_then(|value| value.as_str())
            .unwrap_or_default()
            .to_string()
    };
    Ok(legs
        .iter()
        .map(|leg| Leg {
            key: text(leg, "key"),
            targets: text(leg, "targets"),
            args: text(leg, "args"),
        })
        .collect())
}

/// The legs that run this file (`--test pool_probe`), each as its `key` and `args`.
fn probe_legs(workflow: &str) -> Result<Vec<(String, String)>, String> {
    Ok(daily_legs(workflow)?
        .into_iter()
        .filter(|leg| leg.targets.contains(PROBE_TARGET))
        .map(|leg| (leg.key, leg.args))
        .collect())
}

/// A package of the workspace, by its manifest's `name` and folder.
struct Package {
    name: String,
    dir: PathBuf,
}

fn workspace_packages() -> Vec<Package> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(&crates)
        .expect("crates/ reads")
        .map(|entry| entry.expect("an entry of crates/").path())
        .filter(|dir| dir.join("Cargo.toml").is_file())
        .collect();
    dirs.push(crates.join("wasm/core"));
    let mut packages: Vec<Package> = dirs
        .into_iter()
        .map(|dir| {
            let text = std::fs::read_to_string(dir.join("Cargo.toml")).expect("the manifest reads");
            Package {
                name: python_str(&text, "name"),
                dir,
            }
        })
        .collect();
    packages.sort_unstable_by(|a, b| a.name.cmp(&b.name));
    packages
}

/// Every Rust source under `dir`, with its text.
fn rust_sources(dir: &Path, out: &mut Vec<(PathBuf, String)>) {
    for entry in std::fs::read_dir(dir).expect("a source folder reads") {
        let path = entry.expect("an entry of a source folder").path();
        if path.is_dir() {
            if !path.ends_with("target") {
                rust_sources(&path, out);
            }
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            let text = std::fs::read_to_string(&path).expect("a source reads");
            out.push((path, text));
        }
    }
}

/// The packages whose `sources` hold a daily test, marked as .github/ci/daily_tests.py's `MARK_LINE` reads
/// it. A file is its nearest package's: `crates/wasm/core` is one inside `crates/wasm`.
fn packages_with_daily_tests(sources: &[(PathBuf, String)], workspace: &[Package]) -> BTreeSet<String> {
    sources
        .iter()
        .filter(|(_, text)| {
            text.lines()
                .any(|line| line.trim_start().starts_with("#[ignore = \"daily:"))
        })
        .map(|(path, _)| {
            workspace
                .iter()
                .filter(|package| path.starts_with(&package.dir))
                .max_by_key(|package| package.dir.components().count())
                .unwrap_or_else(|| panic!("{} is in no package", path.display()))
                .name
                .clone()
        })
        .collect()
}

/// The packages a leg's cargo `targets` name: each `-p`, or `--workspace` but each `--exclude`.
fn packages_of(targets: &str, workspace: &[Package]) -> Vec<String> {
    let words: Vec<&str> = targets.split_whitespace().collect();
    let after = |flag: &str| -> Vec<&str> {
        words
            .windows(2)
            .filter(|pair| pair[0] == flag)
            .map(|pair| pair[1])
            .collect()
    };
    if !words.contains(&"--workspace") {
        return after("-p").into_iter().map(str::to_string).collect();
    }
    let excluded = after("--exclude");
    workspace
        .iter()
        .map(|package| package.name.clone())
        .filter(|name| !excluded.contains(&name.as_str()))
        .collect()
}

/// Each package of `workspace` that the wrong number of super.yml's legs runs, the probe's own aside, with
/// the legs that do (#8286): one that holds a `daily` test runs in exactly one, any other in at most one, so a
/// leg need not compile test binaries it has nothing to run in (#9332).
fn daily_leg_gaps(
    workflow: &str,
    workspace: &[Package],
    daily: &BTreeSet<String>,
) -> Result<Vec<String>, String> {
    let legs: Vec<(String, Vec<String>)> = daily_legs(workflow)?
        .into_iter()
        .filter(|leg| !leg.targets.contains(PROBE_TARGET))
        .map(|leg| (leg.key, packages_of(&leg.targets, workspace)))
        .collect();
    Ok(workspace
        .iter()
        .filter_map(|Package { name, .. }| {
            let runs: Vec<&str> = legs
                .iter()
                .filter(|(_, packages)| packages.contains(name))
                .map(|(key, _)| key.as_str())
                .collect();
            let fits = runs.len() == 1 || (runs.is_empty() && !daily.contains(name));
            (!fits).then(|| format!("{name}: {runs:?}"))
        })
        .collect())
}

/// What differs between the probe tests this file declares and the legs super.yml's daily tests job runs
/// them with (#4181): each test must be the `args` of a probe leg and each probe leg's `args` a test, so a
/// dropped or renamed leg cannot leave a suite unprobed with the daily job report-only (#6648).
fn probe_legs_drift(source: &str, workflow: &str) -> Result<(), String> {
    let tests = probe_tests(source);
    let legs = probe_legs(workflow)?;
    let mut problems = Vec::new();
    for test in &tests {
        if !legs.iter().any(|(_, args)| args == test) {
            problems.push(format!("{test} has no `daily-tests` leg whose args name it"));
        }
    }
    for (key, args) in &legs {
        if !tests.contains(args) {
            problems.push(format!(
                "the leg `{key}` runs `{args}`, which is no probe test of {THIS_FILE}"
            ));
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "the pool probe's tests and legs drifted between {THIS_FILE} and {WORKFLOW}: {}",
            problems.join("; ")
        ))
    }
}

fn read_probe_files() -> (String, String) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let source = std::fs::read_to_string(root.join(THIS_FILE)).expect("this file reads");
    let workflow = std::fs::read_to_string(root.join(WORKFLOW)).expect("the workflow reads");
    (source, workflow)
}

/// Guards super.yml's hand-kept probe legs, which only a person may edit: each probe test has its leg.
#[test]
fn every_probe_test_has_its_daily_leg_and_every_probe_leg_its_test() {
    let (source, workflow) = read_probe_files();
    assert!(
        probe_tests(&source).len() >= 5,
        "{THIS_FILE} declares fewer than the five probe tests it did"
    );
    if let Err(drift) = probe_legs_drift(&source, &workflow) {
        panic!("{drift}");
    }
}

#[test]
fn a_drifted_probe_leg_names_the_unpaired_test_or_leg() {
    let (source, workflow) = read_probe_files();
    let tests = probe_tests(&source);
    assert_eq!(probe_legs(&workflow).expect("legs read").len(), tests.len());
    probe_legs_drift(&source, &workflow).expect("paired on main");

    // A leg's `args` line deleted: its test is named.
    let first = &tests[0];
    let args_line = format!("            args: \"{first}\"\n");
    let dropped = workflow.replacen(&args_line, "", 1);
    assert_ne!(
        dropped, workflow,
        "{first}'s args line is no longer in {WORKFLOW}"
    );
    let drift = probe_legs_drift(&source, &dropped).expect_err("an unpaired test");
    assert!(
        drift.contains(first.as_str()) && drift.contains(WORKFLOW),
        "{drift}"
    );

    // A test renamed: the leg that ran it is named.
    let renamed = format!("{PROBE_TEST_PREFIX}renamed{PROBE_TEST_SUFFIX}");
    let declaration = format!("fn {first}(");
    let moved = source.replacen(&declaration, &format!("fn {renamed}("), 1);
    assert_ne!(moved, source, "{declaration} is no longer in {THIS_FILE}");
    let drift = probe_legs_drift(&moved, &workflow).expect_err("an unpaired leg");
    assert!(
        drift.contains(&format!("runs `{first}`")) && drift.contains(&renamed),
        "{drift}"
    );

    // A sixth test with its leg: no edit of the guard.
    let sixth = format!("{PROBE_TEST_PREFIX}sixth{PROBE_TEST_SUFFIX}");
    let more_source = format!("{source}\n#[test]\nfn {sixth}() {{}}\n");
    let last = &tests[tests.len() - 1];
    let last_args = format!("            args: \"{last}\"\n");
    let leg = format!(
        "{last_args}          - leg: pool probe, sixth\n            key: pool-probe-sixth\n            \
         targets: \"-p jackioh-tools {PROBE_TARGET}\"\n            args: \"{sixth}\"\n"
    );
    let more_workflow = workflow.replacen(&last_args, &leg, 1);
    assert_ne!(
        more_workflow, workflow,
        "{last}'s args line is no longer in {WORKFLOW}"
    );
    probe_legs_drift(&more_source, &more_workflow).expect("a sixth pair passes");
    let drift = probe_legs_drift(&more_source, &workflow).expect_err("a sixth test without its leg");
    assert!(drift.contains(&sixth), "{drift}");
}

/// Each of `sources` whose daily test no leg builds (#10803): its package's leg names one of the package's
/// `tests/` binaries (`--test`), and the file is outside that folder.
fn unbuilt_daily_sources(
    workflow: &str,
    workspace: &[Package],
    sources: &[(PathBuf, String)],
) -> Result<Vec<String>, String> {
    let legs = daily_legs(workflow)?;
    let narrow = legs
        .iter()
        .filter(|leg| leg.targets.contains(" --test ") && !leg.targets.contains(PROBE_TARGET));
    Ok(narrow
        .flat_map(|leg| packages_of(&leg.targets, workspace))
        .flat_map(|name| {
            let package = workspace.iter().find(|package| package.name == name);
            let dir = &package.unwrap_or_else(|| panic!("no package {name}")).dir;
            sources
                .iter()
                .filter(|(path, _)| path.starts_with(dir) && !path.starts_with(dir.join("tests")))
                .filter(|source| {
                    !packages_with_daily_tests(std::slice::from_ref(source), workspace).is_empty()
                })
                .map(|(path, _)| path.display().to_string())
                .collect::<Vec<_>>()
        })
        .collect())
}

/// #8286: splitting a leg can leave a crate's daily tests in none, or in two.
#[test]
fn every_crates_daily_tests_run_in_exactly_one_leg() {
    let (_, workflow) = read_probe_files();
    let workspace = workspace_packages();
    let mut sources = Vec::new();
    rust_sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join(".."), &mut sources);
    let daily = packages_with_daily_tests(&sources, &workspace);
    for name in [
        "jackioh-ai",
        "jackioh-cards",
        "jackioh-run",
        "jackioh-server",
        "jackioh-shared",
        "jackioh-tools",
    ] {
        assert!(daily.contains(name), "{name}: {daily:?}");
    }
    assert_eq!(
        daily_leg_gaps(&workflow, &workspace, &daily).expect("legs read"),
        Vec::<String>::new()
    );
    let unbuilt = |sources: &[(PathBuf, String)]| {
        unbuilt_daily_sources(&workflow, &workspace, sources).expect("legs read")
    };
    assert_eq!(unbuilt(&sources), Vec::<String>::new());
    // The first daily test among the cards' unit tests, which their leg does not build.
    let cards = Path::new(env!("CARGO_MANIFEST_DIR")).join("../cards/src/a.rs");
    sources.push((cards.clone(), "#[ignore = \"daily: a sweep\"]".to_string()));
    assert_eq!(unbuilt(&sources), [cards.display().to_string()]);
}

/// A workflow of the AI's, the tools' and one more daily leg, whose cargo targets are `crates`.
fn workflow_with(crates: &str) -> String {
    let mut workflow = "jobs:\n  daily-tests:\n    strategy:\n      matrix:\n        include:\n".to_string();
    for (key, targets) in [
        ("ai", "-p jackioh-ai --tests"),
        ("crates", crates),
        ("tools", "-p jackioh-tools --tests"),
    ] {
        workflow.push_str(&format!(
            "          - key: {key}\n            targets: \"{targets}\"\n"
        ));
    }
    workflow
}

#[test]
fn a_leg_gap_names_the_package_and_its_legs() {
    const WHOLE: &str = "--workspace --exclude jackioh-ai --exclude jackioh-tools --tests";
    const NARROW: &str = "-p jackioh-run -p jackioh-shared -p jackioh-server --tests";
    let workspace = workspace_packages();
    let holding = |files: &[&str]| {
        let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let sources: Vec<(PathBuf, String)> = files
            .iter()
            .map(|file| {
                (
                    crates.join(file),
                    "#[test]\n    #[ignore = \"daily: a sweep\"]\nfn a() {}\n".to_string(),
                )
            })
            .collect();
        packages_with_daily_tests(&sources, &workspace)
    };
    let today = [
        "ai/src/a.rs",
        "run/src/a.rs",
        "server/tests/a.rs",
        "shared/tests/a.rs",
        "tools/src/a.rs",
    ];
    let gaps = |targets: &str, planted: &[&str]| {
        let files = [&today[..], planted].concat();
        daily_leg_gaps(&workflow_with(targets), &workspace, &holding(&files)).expect("legs read")
    };
    assert_eq!(gaps(WHOLE, &[]), Vec::<String>::new());
    assert_eq!(gaps(NARROW, &[]), Vec::<String>::new());
    assert_eq!(
        gaps(&WHOLE.replace("--exclude jackioh-ai ", ""), &[]),
        [r#"jackioh-ai: ["ai", "crates"]"#]
    );
    assert_eq!(
        gaps(&NARROW.replace("-p jackioh-shared ", ""), &[]),
        ["jackioh-shared: []"]
    );
    // The first daily test of a package no leg runs, and of the package inside `crates/wasm`.
    assert_eq!(gaps(NARROW, &["cards/src/a.rs"]), ["jackioh-cards: []"]);
    assert_eq!(gaps(NARROW, &["wasm/core/src/a.rs"]), ["jackioh-wasm-core: []"]);
}
