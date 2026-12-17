//! Pins for `scripts/failures.py`'s cargo, Cypress and Vitest readers (#8076): each reader's
//! patterns read live out of the file and matched against the producer's canonical lines, the way
//! `fuzz.rs`'s `invariant_triage_key_comes_from_the_message_id` pins `FUZZ_INVARIANT` (#7606) and
//! `pool_probe.rs`'s report test pins `PROBE_START`/`PROBE_END` (#6889). Whoever rewords a line or
//! a pattern updates the parser or this pin in the same pull request. The gate reader's pin lives
//! beside its producer (`gate.rs`'s `merge_report_line_matches_gate_wins_reader`): the producer is
//! private to the `jackioh` binary, so an integration test cannot call it.
//!
//! Cypress samples are Cypress 16.5.1's lines (`e2e/package.json`), Vitest's Vitest 5.1.2's
//! (`package.json`), as the readers' own comments describe them. `cargo()`'s two `Running` shapes
//! are cargo's own output and `.github/ci/rust_tests.py`'s `run()` label (`#6040`).

use std::path::Path;

/// The whole triage, read live so a pin fails when its pattern moves or is reworded.
fn triage() -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    std::fs::read_to_string(root.join("scripts/failures.py")).expect("failures.py reads")
}

/// The payload of a single-line `NAME = re.compile(r"…")` pattern, the way `fuzz.rs` slices
/// `FUZZ_INVARIANT`: a copy would not fail when the reader changes, and comparing pattern text
/// would fail on cosmetic edits that still match.
fn live_pattern(triage: &str, name: &str) -> String {
    let line = triage
        .lines()
        .find(|line| line.starts_with(&format!("{name} = ")))
        .unwrap_or_else(|| panic!("{name} is not in scripts/failures.py"));
    line.strip_prefix(&format!("{name} = re.compile(r\""))
        .and_then(|rest| rest.strip_suffix("\")"))
        .unwrap_or_else(|| panic!("{name} is not one raw pattern"))
        .to_string()
}

/// The live pattern's capture groups for a sample it must match, group 1 first.
fn matched_groups(pattern: &str, sample: &str) -> Vec<Option<String>> {
    let reader = regex::Regex::new(pattern).expect("the live pattern compiles");
    reader
        .captures(sample)
        .unwrap_or_else(|| panic!("{pattern:?} matches {sample:?}"))
        .iter()
        .skip(1)
        .map(|group| group.map(|matched| matched.as_str().to_string()))
        .collect()
}

/// Assert the live pattern matches none of the samples.
fn assert_no_match(pattern: &str, samples: &[&str]) {
    let reader = regex::Regex::new(pattern).expect("the live pattern compiles");
    for sample in samples {
        assert!(!reader.is_match(sample), "{pattern:?} matches {sample:?}");
    }
}

/// `COMPILE_ERROR`'s `(?!test failed|…)` guard, which the `regex` crate rejects: the test asserts
/// the live pattern still carries the guard, then matches this guard-free translation and checks
/// the guard by hand on what follows the match.
const COMPILE_ERROR_WITHOUT_GUARD: &str = r"^error(\[E\d+\])?: ";
/// The guard itself, as Python checks it where the translation stopped matching.
const COMPILE_ERROR_GUARDED: &str = r"^(test failed|\d+ targets failed)";

/// `cargo()`'s match on a compile-error line, emulating the live `COMPILE_ERROR`: `Some` groups
/// when the line is a real compile error, `None` for the `test failed` / `N targets failed`
/// summaries the guard excludes.
fn compile_error_match(live: &str, sample: &str) -> Option<Vec<Option<String>>> {
    assert!(
        live.contains("(?!test failed"),
        "COMPILE_ERROR keeps its (?!test failed|…) guard: {live:?}"
    );
    let reader = regex::Regex::new(COMPILE_ERROR_WITHOUT_GUARD).expect("the translation compiles");
    let matched = reader.find(sample)?;
    assert!(
        matched.start() == 0,
        "{COMPILE_ERROR_WITHOUT_GUARD:?} matches {sample:?} at the start"
    );
    let rest = &sample[matched.end()..];
    let guarded = regex::Regex::new(COMPILE_ERROR_GUARDED).expect("the guard translation compiles");
    if guarded.is_match(rest) {
        return None;
    }
    Some(
        reader
            .captures(sample)
            .unwrap_or_else(|| panic!("{COMPILE_ERROR_WITHOUT_GUARD:?} matches {sample:?}"))
            .iter()
            .skip(1)
            .map(|group| group.map(|matched| matched.as_str().to_string()))
            .collect(),
    )
}

/// `VI_FAIL`'s `(?=\S*[/.])` guard, which the `regex` crate rejects: the test asserts the live
/// pattern still carries the guard, then matches this guard-free translation and checks the guard
/// by hand. The guard only sees the file token (`\S*` never crosses a space), so the emulation
/// rejects a bare-word project whose file holds neither `/` nor `.`, exactly what the guard
/// excludes.
const VI_FAIL_WITHOUT_GUARD: &str =
    r"^\s*FAIL\s+(?:\|([^|]+)\|\s+|([\w-]+)\s+)?(\S+)(?: > (.+?))?(?:\s+\[.*\])?\s*$";

/// `vitest()`'s match on a `FAIL` line, emulating the live `VI_FAIL`: `Some` groups (pipe project,
/// bare-word project, file, title) when Python would match, `None` for what its guard excludes.
fn vi_fail_match(live: &str, sample: &str) -> Option<Vec<Option<String>>> {
    assert!(live.contains("(?="), "VI_FAIL keeps its (?=…) guard: {live:?}");
    let reader = regex::Regex::new(VI_FAIL_WITHOUT_GUARD).expect("the translation compiles");
    let groups: Vec<Option<String>> = reader
        .captures(sample)?
        .iter()
        .skip(1)
        .map(|group| group.map(|matched| matched.as_str().to_string()))
        .collect();
    let bare = groups.get(1).and_then(|group| group.as_deref());
    let file = groups.get(2).and_then(|group| group.as_deref()).unwrap_or("");
    if bare.is_some() && !file.contains('/') && !file.contains('.') {
        return None;
    }
    Some(groups)
}

#[test]
fn cargo_running_shapes_match_both_producers() {
    let source = triage();
    let running = live_pattern(&source, "RUNNING");
    // Cargo's own lines (`cargo test` prints `Running unittests …` / `Running tests/…`).
    for (sample, target, binary) in [
        (
            "     Running unittests src/lib.rs (target/debug/deps/jackioh_engine-0f2a1b3c4d5e6f78)",
            "src/lib.rs",
            "target/debug/deps/jackioh_engine-0f2a1b3c4d5e6f78",
        ),
        (
            "     Running tests/pool_probe.rs (target/debug/deps/pool_probe-1a2b3c4d5e6f7a8b)",
            "tests/pool_probe.rs",
            "target/debug/deps/pool_probe-1a2b3c4d5e6f7a8b",
        ),
    ] {
        assert_eq!(
            matched_groups(&running, sample),
            [Some(target.to_string()), Some(binary.to_string())],
            "{sample}"
        );
    }
    // `.github/ci/rust_tests.py`'s `run()` label (`Running <kind> <target> (<binary>)`, #6040),
    // which `RUNNING` cannot match: one sample per `built_target` kind.
    let built = live_pattern(&source, "BUILT");
    for (sample, kind, name, binary) in [
        (
            "     Running test cards (target/debug/deps/cards-2b3c4d5e6f7a8b9c)",
            "test",
            "cards",
            "target/debug/deps/cards-2b3c4d5e6f7a8b9c",
        ),
        (
            "     Running bin jackioh (target/debug/deps/jackioh-3c4d5e6f7a8b9c0d)",
            "bin",
            "jackioh",
            "target/debug/deps/jackioh-3c4d5e6f7a8b9c0d",
        ),
        (
            "     Running lib jackioh-engine (target/debug/deps/jackioh_engine-4d5e6f7a8b9c0d1e)",
            "lib",
            "jackioh-engine",
            "target/debug/deps/jackioh_engine-4d5e6f7a8b9c0d1e",
        ),
    ] {
        assert_eq!(
            matched_groups(&built, sample),
            [
                Some(kind.to_string()),
                Some(name.to_string()),
                Some(binary.to_string())
            ],
            "{sample}"
        );
    }
}

#[test]
fn cargo_failure_markers_match_and_extract() {
    let source = triage();
    let failed = live_pattern(&source, "FAILED");
    assert_eq!(
        matched_groups(&failed, "test engine::r58_holds ... FAILED"),
        [Some("engine::r58_holds".to_string())],
    );
    let stdout = live_pattern(&source, "STDOUT");
    assert_eq!(
        matched_groups(&stdout, "---- engine::r58_holds stdout ----"),
        [Some("engine::r58_holds".to_string())],
    );
    let doc_tests = live_pattern(&source, "DOC_TESTS");
    assert_eq!(
        matched_groups(&doc_tests, "   Doc-tests jackioh-engine"),
        [Some("jackioh-engine".to_string())],
    );
    // `COMPILE_ERROR` needs its guard emulated: the two summaries it excludes must not match.
    let live = live_pattern(&source, "COMPILE_ERROR");
    assert_eq!(
        compile_error_match(&live, "error[E0308]: mismatched types").expect("a rustc error matches"),
        [Some("[E0308]".to_string())],
    );
    assert_eq!(
        compile_error_match(
            &live,
            "error: could not compile `jackioh-cards` (lib test) due to 1 previous error"
        )
        .expect("cargo's compile error matches"),
        [None],
    );
    for sample in [
        "error: test failed, to rerun pass `--lib`",
        "error: 2 targets failed",
    ] {
        assert!(
            compile_error_match(&live, sample).is_none(),
            "{sample:?} is not a compile error"
        );
    }
}

#[test]
fn cypress_markers_match_pinned_runner() {
    let source = triage();
    let running = live_pattern(&source, "CY_RUNNING");
    assert_eq!(
        matched_groups(&running, "Running: 01-hotseat-full-game.cy.ts (1 of 3)"),
        [Some("01-hotseat-full-game.cy.ts".to_string())],
    );
    let failing = live_pattern(&source, "CY_FAILING");
    let reader = regex::Regex::new(&failing).expect("CY_FAILING compiles");
    assert!(reader.is_match("  3 failing"), "CY_FAILING matches {failing:?}");
    let numbered = live_pattern(&source, "CY_NUMBERED");
    assert_eq!(
        matched_groups(&numbered, "  1) hotseat plays a full game:"),
        [
            Some("1".to_string()),
            Some("hotseat plays a full game:".to_string())
        ],
    );
    // Every `CY_END` shape: the two parenthesized markers, a `Running:` line (which also ends a
    // block) and each box-drawing character the runner draws its tables with.
    let end = live_pattern(&source, "CY_END");
    let end_reader = regex::Regex::new(&end).expect("CY_END compiles");
    for sample in [
        "  (Results)",
        "  (Run Finished)",
        "Running: 02-practice.cy.ts (2 of 3)",
        "  ┌────────────────────────────────────┐",
        "  │ 1) hotseat plays a full game       │",
        "  └────────────────────────────────────┘",
        "  ╔════════════════════════════════════╗",
        "  ║  passing                           ║",
        "  ╚════════════════════════════════════╝",
    ] {
        assert!(end_reader.is_match(sample), "CY_END matches {sample:?}");
    }
    let error = live_pattern(&source, "CY_ERROR");
    assert_eq!(
        matched_groups(&error, "      AssertionError: expected 1 to equal 2"),
        [Some("AssertionError".to_string()), Some("Error".to_string())],
    );
    assert_eq!(
        matched_groups(&error, "      Error: the board never rendered"),
        [Some("Error".to_string()), Some("Error".to_string())],
    );
    // An ordinary passing line is none of the five.
    for pattern in [&running, &failing, &numbered, &end, &error] {
        assert_no_match(pattern, &["      ✓ renders the board (120ms)"]);
    }
}

#[test]
fn vitest_markers_match_pinned_runner() {
    let source = triage();
    // Pipe project, bare-word project (coloured output) and no project: project is group 1 or 2.
    let live = live_pattern(&source, "VI_FAIL");
    assert_eq!(
        vi_fail_match(
            &live,
            " FAIL  |web| src/game/board.test.ts > setup > places traps"
        )
        .expect("the |web| form matches"),
        [
            Some("web".to_string()),
            None,
            Some("src/game/board.test.ts".to_string()),
            Some("setup > places traps".to_string())
        ],
    );
    assert_eq!(
        vi_fail_match(&live, " FAIL  web src/game/board.test.ts > setup > places traps")
            .expect("the bare-word form matches"),
        [
            None,
            Some("web".to_string()),
            Some("src/game/board.test.ts".to_string()),
            Some("setup > places traps".to_string())
        ],
    );
    assert_eq!(
        vi_fail_match(&live, " FAIL  src/game/board.test.ts > setup > places traps")
            .expect("the project-less form matches"),
        [
            None,
            None,
            Some("src/game/board.test.ts".to_string()),
            Some("setup > places traps".to_string())
        ],
    );
    // The guard's exclusion: a bare word before a file-less continuation is no failure line.
    assert!(
        vi_fail_match(&live, " FAIL  web scratch").is_none(),
        "a bare word with no file is not a failure line"
    );
    let foreign = live_pattern(&source, "VI_FOREIGN");
    let foreign_reader = regex::Regex::new(&foreign).expect("VI_FOREIGN compiles");
    assert!(
        foreign_reader.is_match(" ❯ node_modules/.pnpm/vitest@5.1.2/node_modules/vitest/dist/index.js"),
        "VI_FOREIGN matches {foreign:?}"
    );
    assert_no_match(&foreign, &[" ❯ src/game/board.test.ts:42:7"]);
    let rule = live_pattern(&source, "VI_RULE");
    let rule_reader = regex::Regex::new(&rule).expect("VI_RULE compiles");
    assert!(
        rule_reader.is_match(" ⎯⎯⎯⎯⎯⎯⎯⎯ Failed Tests 2 ⎯⎯⎯⎯⎯⎯⎯⎯"),
        "VI_RULE matches {rule:?}"
    );
    assert_no_match(&rule, &[" ✓ src/game/board.test.ts (3 tests) 45ms"]);
}
