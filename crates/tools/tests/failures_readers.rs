use std::path::Path;

fn triage() -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    std::fs::read_to_string(root.join("scripts/failures.py")).expect("failures.py reads")
}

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

fn assert_no_match(pattern: &str, samples: &[&str]) {
    let reader = regex::Regex::new(pattern).expect("the live pattern compiles");
    for sample in samples {
        assert!(!reader.is_match(sample), "{pattern:?} matches {sample:?}");
    }
}

fn split_negative_guard(live: &str) -> (String, Option<String>) {
    let Some(start) = live.find("(?!") else {
        return (live.to_string(), None);
    };
    let Some(close) = live[start + 3..].find(')') else {
        return (live.to_string(), None);
    };
    let end = start + 3 + close;
    let mut without = String::with_capacity(live.len());
    without.push_str(&live[..start]);
    without.push_str(&live[end + 1..]);
    (without, Some(live[start + 3..end].to_string()))
}

fn split_positive_guard(live: &str) -> (String, Option<String>) {
    let Some(start) = live.find("(?=") else {
        return (live.to_string(), None);
    };
    let Some(close) = live[start + 3..].find(')') else {
        return (live.to_string(), None);
    };
    let end = start + 3 + close;
    let mut without = String::with_capacity(live.len());
    without.push_str(&live[..start]);
    without.push_str(&live[end + 1..]);
    (without, Some(live[start + 3..end].to_string()))
}

fn compile_error_match(live: &str, sample: &str) -> Option<Vec<Option<String>>> {
    let (without, guard) = split_negative_guard(live);
    assert!(
        guard.is_some(),
        "COMPILE_ERROR keeps its (?!test failed|…) guard: {live:?}"
    );
    let reader = regex::Regex::new(&without).expect("the translation compiles");
    let matched = reader.find(sample)?;
    assert!(
        matched.start() == 0,
        "{without:?} matches {sample:?} at the start"
    );
    let rest = &sample[matched.end()..];
    if let Some(guarded) = guard {
        let guarded = regex::Regex::new(&format!("^(?:{guarded})")).expect("the guard translation compiles");
        if guarded.is_match(rest) {
            return None;
        }
    }
    Some(
        reader
            .captures(sample)
            .unwrap_or_else(|| panic!("{without:?} matches {sample:?}"))
            .iter()
            .skip(1)
            .map(|group| group.map(|matched| matched.as_str().to_string()))
            .collect(),
    )
}

fn vi_fail_match(live: &str, sample: &str) -> Option<Vec<Option<String>>> {
    let (without, guard) = split_positive_guard(live);
    assert!(guard.is_some(), "VI_FAIL keeps its (?=…) guard: {live:?}");
    let reader = regex::Regex::new(&without).expect("the translation compiles");
    let captures = reader.captures(sample)?;
    let groups: Vec<Option<String>> = captures
        .iter()
        .skip(1)
        .map(|group| group.map(|matched| matched.as_str().to_string()))
        .collect();
    let bare = groups.get(1).and_then(|group| group.as_deref());
    if bare.is_some()
        && let Some(guarded_text) = guard.as_ref()
    {
        let guarded =
            regex::Regex::new(&format!("^(?:{guarded_text})")).expect("the guard translation compiles");
        let file_start = captures.get(3).expect("the file group matches").start();
        if !guarded.is_match(&sample[file_start..]) {
            return None;
        }
    }
    Some(groups)
}

#[test]
fn fuzz_header_matches_jlards() {
    let source = triage();
    let live = live_pattern(&source, "FUZZ_HEADER");
    assert_eq!(
        matched_groups(&live, "fuzz-jlards: 2 of 100 seeds failed"),
        [Some("fuzz-jlards".to_string())],
    );
    assert_eq!(
        matched_groups(&live, "M4 fuzz gate: 3 of 5000 seeds failed"),
        [Some("M4 fuzz gate".to_string())],
    );
    assert_eq!(
        matched_groups(&live, "fuzz-handicap: 1 of 5000 seeds failed"),
        [Some("fuzz-handicap".to_string())],
    );
}

#[test]
fn cargo_running_shapes_match_both_producers() {
    let source = triage();
    let running = live_pattern(&source, "RUNNING");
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
    for pattern in [&running, &failing, &numbered, &end, &error] {
        assert_no_match(pattern, &["      ✓ renders the board (120ms)"]);
    }
}

#[test]
fn vitest_markers_match_pinned_runner() {
    let source = triage();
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
        vi_fail_match(&live, " FAIL  web board.test.ts > setup > places traps")
            .expect("the dot-only form matches"),
        [
            None,
            Some("web".to_string()),
            Some("board.test.ts".to_string()),
            Some("setup > places traps".to_string())
        ],
    );
    assert_eq!(
        vi_fail_match(&live, " FAIL  web src/game/board > setup > places traps")
            .expect("the slash-only form matches"),
        [
            None,
            Some("web".to_string()),
            Some("src/game/board".to_string()),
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
