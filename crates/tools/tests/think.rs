//! `cargo jackioh think` on the built `jackioh` (#6700): two pinned 1v1
//! positions (the hotseat game, and a Stinkyscape++ game, #6741) and one pinned Duos position print their report shape, the Duos
//! full-budget refusal fails, and two 1v1 and one Duos `--json` runs parse. The point is the
//! wiring (`--file` parses, the flags still exist, the print is non-empty),
//! which the `think.rs` unit tests on `inspect()` cannot catch. Assertions
//! hold the output shape and the deterministic fields (`at`, `seat`) only,
//! never exact scores: `think_is_deterministic_mid_game` pins determinism at
//! the unit level.

use std::process::{Command, Output};

const BIN: &str = env!("CARGO_BIN_EXE_jackioh");

/// The hotseat game e2e spec 01 recorded, read by the `think.rs` unit tests.
const HOTSEAT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../engine/tests/golden/01-hotseat-full-game.json"
);
/// #6741: a 1v1 game whose decks hold Stinkyscape++ cards, the newest set, cut at the position
/// `crates/ai/tests/fixtures/pinned-spp-1v1-t10.json` pins (turn 10, p2 to act).
const SPP_GAME: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/spp-1v1-think.json");
/// The pinned co-op game read by the `think.rs` Duos unit tests.
const DUOS_GAME: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/duos-think-pass.json");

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
fn think_hotseat_at_11_reports_position_and_decision() {
    let output = jackioh(&["think", "--file", HOTSEAT, "--at", "11"]);
    let out = stdout(&output);
    let err = stderr(&output);
    assert!(output.status.success(), "{out}{err}");
    let first = out.lines().next().unwrap_or_default();
    assert!(
        first.starts_with("at 11/"),
        "first line names the position, got: {out}"
    );
    for needle in ["seatToAct ", "legal ", "decision search: "] {
        assert!(out.contains(needle), "{needle:?} missing from:\n{out}");
    }
}

#[test]
fn think_stinkyscape_plus_plus_at_36_reports_position_and_decision() {
    let output = jackioh(&["think", "--file", SPP_GAME, "--at", "36"]);
    let out = stdout(&output);
    let err = stderr(&output);
    assert!(output.status.success(), "{out}{err}");
    let first = out.lines().next().unwrap_or_default();
    assert!(
        first.starts_with("at 36/"),
        "first line names the position, got: {out}"
    );
    for needle in ["seatToAct p2", "legal ", "decision search: "] {
        assert!(out.contains(needle), "{needle:?} missing from:\n{out}");
    }
}

#[test]
fn think_duos_at_16_reports_both_seats() {
    let output = jackioh(&["think", "--duos", "--file", DUOS_GAME, "--at", "16"]);
    let out = stdout(&output);
    let err = stderr(&output);
    assert!(output.status.success(), "{out}{err}");
    let first = out.lines().next().unwrap_or_default();
    assert!(
        first.starts_with("at 16/"),
        "first line names the position, got: {out}"
    );
    assert!(out.contains("seatToAct b1, b2"), "missing from:\n{out}");
    for needle in [
        "--- b1 duel ",
        "--- b2 duel ",
        "legal ",
        "poolLoss ",
        "decision search: ",
    ] {
        assert!(out.contains(needle), "{needle:?} missing from:\n{out}");
    }
}

#[test]
fn think_duos_full_budget_is_refused() {
    let output = jackioh(&["think", "--duos", "--file", DUOS_GAME, "--budget", "full"]);
    let err = stderr(&output);
    assert!(!output.status.success(), "{}{err}", stdout(&output));
    assert!(
        err.contains("--budget full is for 1v1 think only"),
        "refusal names the 1v1-only budget, got: {err}"
    );
}

#[test]
fn think_json_parses() {
    let output = jackioh(&["think", "--file", HOTSEAT, "--at", "11", "--json"]);
    let out = stdout(&output);
    let err = stderr(&output);
    assert!(output.status.success(), "{out}{err}");
    let value: serde_json::Value = serde_json::from_str(&out)
        .unwrap_or_else(|_| panic!("think --json prints one JSON object, got: {out}"));
    assert_eq!(value["at"], 11, "{value}");
    assert_eq!(value["seat"], "p2", "{value}");
}

#[test]
fn think_1v1_full_budget_json_parses() {
    let output = jackioh(&[
        "think", "--file", HOTSEAT, "--at", "11", "--budget", "full", "--json",
    ]);
    let out = stdout(&output);
    let err = stderr(&output);
    assert!(output.status.success(), "{out}{err}");
    let value: serde_json::Value = serde_json::from_str(&out)
        .unwrap_or_else(|_| panic!("think --budget full --json prints one JSON object, got: {out}"));
    assert_eq!(value["at"], 11, "{value}");
    assert_eq!(value["seat"], "p2", "{value}");
}

#[test]
fn think_duos_json_parses() {
    let output = jackioh(&["think", "--duos", "--file", DUOS_GAME, "--at", "16", "--json"]);
    let out = stdout(&output);
    let err = stderr(&output);
    assert!(output.status.success(), "{out}{err}");
    let value: serde_json::Value = serde_json::from_str(&out)
        .unwrap_or_else(|_| panic!("think --duos --json prints one JSON object, got: {out}"));
    assert_eq!(value["at"], 16, "{value}");
    assert_eq!(value["seatsToAct"], serde_json::json!(["b1", "b2"]), "{value}");
    let seats: Vec<&serde_json::Value> = value["seats"]
        .as_array()
        .unwrap_or_else(|| panic!("seats is an array, got: {value}"))
        .iter()
        .map(|inspection| &inspection["seat"])
        .collect();
    assert_eq!(seats, ["b1", "b2"], "{value}");
}
