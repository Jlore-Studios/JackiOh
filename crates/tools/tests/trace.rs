//! `cargo jackioh trace` on the built `jackioh` (#6500): the default tuning-aid
//! invocation plays one gate-budget game and reports its result line, and an
//! unknown matchup fails, so a future breakage of the command fails the PR.

use std::process::{Command, Output};

const BIN: &str = env!("CARGO_BIN_EXE_jackioh");

fn jackioh(args: &[&str]) -> Output {
    Command::new(BIN).args(args).output().expect("jackioh runs")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn trace_ai_vs_greedy_game_reports_result_line() {
    let output = jackioh(&["trace", "ai-vs-greedy", "1"]);
    let out = stdout(&output);
    assert!(output.status.success(), "{out}{}", stderr(&output));
    let last = out
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .unwrap_or_default();
    assert!(
        last.starts_with("result ") && last.contains("turns "),
        "trace ends with `result <outcome> turns <n>`, got: {out}"
    );
}

#[test]
fn trace_unknown_matchup_exits_nonzero() {
    let output = jackioh(&["trace", "bogus-matchup", "1"]);
    assert!(!output.status.success(), "{}{}", stdout(&output), stderr(&output));
}
