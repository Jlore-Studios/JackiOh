//! `cargo jackioh trace` on the built `jackioh` (#6500): the default tuning-aid
//! invocation plays one gate-budget game of every matchup and reports its result
//! line, and an unknown matchup fails, so a future breakage of the command fails
//! the PR. The loop reads the matchup list from the tool's own refusal line, so
//! a new matchup is covered with no test edit (#6616).

use std::process::{Command, Output};

const BIN: &str = env!("CARGO_BIN_EXE_jackioh");

/// A name the tool must never accept as a matchup; the loop asserts it stays
/// absent from the advertised list so the refusal probe stays unknown.
const UNKNOWN_MATCHUP: &str = "bogus-matchup";

fn jackioh(args: &[&str]) -> Output {
    Command::new(BIN).args(args).output().expect("jackioh runs")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// Every matchup the tool advertises, read from its own unknown-matchup refusal
/// (`expected one of a, b, c`) rather than restated here, so adding a matchup
/// covers it with no test edit.
fn supported_matchups() -> Vec<String> {
    let output = jackioh(&["trace", UNKNOWN_MATCHUP, "1"]);
    let err = stderr(&output);
    assert!(
        !output.status.success(),
        "refusal probe must fail, got: {}{err}",
        stdout(&output)
    );
    const MARKER: &str = "expected one of ";
    let at = err
        .find(MARKER)
        .unwrap_or_else(|| panic!("refusal names its matchups, got: {err}"));
    let list = err[at + MARKER.len()..].lines().next().unwrap_or_default().trim();
    let matchups: Vec<String> = list
        .split(',')
        .map(|name| name.trim().trim_end_matches('.').to_string())
        .filter(|name| !name.is_empty())
        .collect();
    assert!(!matchups.is_empty(), "refusal names its matchups, got: {err}");
    assert!(
        !matchups.iter().any(|name| name == UNKNOWN_MATCHUP),
        "probe {UNKNOWN_MATCHUP:?} must stay unknown, got: {err}"
    );
    matchups
}

#[test]
fn trace_each_matchup_reports_result_line() {
    for matchup in supported_matchups() {
        let output = jackioh(&["trace", &matchup, "1"]);
        let out = stdout(&output);
        assert!(output.status.success(), "{matchup}: {out}{}", stderr(&output));
        let last = out
            .lines()
            .rev()
            .find(|line| !line.trim().is_empty())
            .unwrap_or_default();
        assert!(
            last.starts_with("result ") && last.contains("turns "),
            "{matchup}: trace ends with `result <outcome> turns <n>`, got: {out}"
        );
    }
}

#[test]
fn trace_unknown_matchup_exits_nonzero() {
    let output = jackioh(&["trace", UNKNOWN_MATCHUP, "1"]);
    assert!(!output.status.success(), "{}{}", stdout(&output), stderr(&output));
}
