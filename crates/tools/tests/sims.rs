//! The simulator commands that machines read, on the built `jackioh`, one quick game or lobby each (#10684):
//! `jlards-sim --json` (the Jlards balance screen: `analysis/jackioh_records/__init__.py`), `jlards-compare`
//! (training/improve.md) and `battlegrounds sim`, `add` and `fuzz` (`.github/workflows/battlegrounds.yml`
//! runs the first two daily). They hold the wiring: exit codes, flags and the fields those readers refuse to
//! do without, never a score or a winner.

#[path = "support.rs"]
pub mod support;

use std::process::Output;

use serde_json::Value;
use support::{jackioh, scratch, stderr, stdout};

/// The kinds of pile the analysis loader knows (`JLARDS_PURCHASE_KINDS`).
const KINDS: [&str; 4] = ["resource", "valor", "draft", "prophet"];

fn succeeded(output: &Output) -> String {
    let out = stdout(output);
    assert!(output.status.success(), "{out}{}", stderr(output));
    out
}

fn parsed(output: &Output) -> Value {
    let out = succeeded(output);
    serde_json::from_str(&out)
        .unwrap_or_else(|error| panic!("--json prints one JSON value ({error}), got: {out}"))
}

fn counts(value: &Value, keys: &[&str]) {
    for key in keys {
        assert!(value[key].is_u64(), "`{key}` is no count in {value}");
    }
}

fn numbers(value: &Value, keys: &[&str]) {
    for key in keys {
        assert!(value[key].is_number(), "`{key}` is no number in {value}");
    }
}

fn strings(value: &Value, keys: &[&str]) {
    for key in keys {
        assert!(value[key].is_string(), "`{key}` is no string in {value}");
    }
}

fn entries<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    match value[key].as_array() {
        Some(entries) if !entries.is_empty() => entries,
        _ => panic!("`{key}` is no filled array in {value}"),
    }
}

/// Everything `_jlards_report_figures`, `_jlards_game_row`, `_jlards_decision_row` and `_jlards_card_row`
/// refuse a one-game report without.
fn holds_what_the_loader_reads(report: &Value) {
    counts(report, &["draws", "mostNodes", "decisions", "faults"]);
    numbers(report, &["turnsEach", "finalValor", "nodes"]);
    numbers(&report["a"], &["won", "of"]);
    let purchases = report["purchases"]
        .as_object()
        .unwrap_or_else(|| panic!("`purchases` is no object in {report}"));
    for (kind, bought) in purchases {
        assert!(KINDS.contains(&kind.as_str()), "unknown kind {kind} bought");
        assert!(bought.is_number(), "`purchases.{kind}` is {bought}");
    }

    let games = entries(report, "gameRows");
    assert_eq!(games.len(), 1, "one game was asked for");
    for game in games {
        counts(game, &["game", "actions"]);
        strings(game, &["seed", "aSeat", "winner", "reason"]);
        for decision in entries(game, "decisions") {
            counts(decision, &["turn", "nodes", "determinizations", "simPanics"]);
            assert!(
                matches!(decision["seat"].as_str(), Some("p1" | "p2")),
                "{decision}"
            );
            assert!(decision["fallback"].is_boolean(), "{decision}");
            // Null is an answer (none given, no reason); a missing field is not.
            let reason = decision.get("reason");
            assert!(
                reason.is_some_and(|reason| reason.is_string() || reason.is_null()),
                "{decision}"
            );
            let action = decision
                .get("action")
                .unwrap_or_else(|| panic!("no `action` in {decision}"));
            if !action.is_null() {
                strings(action, &["type"]);
                if action["type"] == "buy" {
                    strings(action, &["pile"]);
                }
            }
        }
    }

    for card in entries(report, "cards") {
        strings(card, &["id", "name", "kind"]);
        assert!(
            card["kind"].as_str().is_some_and(|kind| KINDS.contains(&kind)),
            "{card}"
        );
        counts(card, &["offered", "bought", "radiant"]);
        numbers(card, &["inWinners", "firstTurn", "played"]);
        numbers(&card["boughtBy"], &["won", "of"]);
        numbers(&card["alone"], &["won", "of"]);
    }
}

#[test]
fn jlards_sim_json_holds_what_the_analysis_loader_reads_and_compare_pairs_it() {
    let dir = scratch("sims", "jlards");
    // One seed on both sides, or `jlards-compare` has nothing to pair.
    let run = |b: &str, name: &str| {
        let output = jackioh(&[
            "jlards-sim",
            "--games",
            "1",
            "--a",
            "ai@quick",
            "--b",
            b,
            "--seed",
            "sims",
            "--json",
        ]);
        holds_what_the_loader_reads(&parsed(&output));
        let path = dir.join(name);
        std::fs::write(&path, &output.stdout).expect("the run writes");
        path.to_string_lossy().into_owned()
    };
    let before = run("ai@quick", "before.json");
    let after = run("money@quick", "after.json");

    let out = succeeded(&jackioh(&[
        "jlards-compare",
        "--before",
        &before,
        "--after",
        &after,
    ]));
    assert!(out.contains("1 on both sides"), "one game is paired, got: {out}");
    assert!(out.contains("verdict: "), "no verdict in: {out}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn battlegrounds_sim_save_feeds_battlegrounds_add() {
    let dir = scratch("sims", "battlegrounds");
    let saved = dir.join("lobby.jsonl").to_string_lossy().into_owned();
    // The daily workflow's dealt job, at one lobby.
    let simmed = parsed(&jackioh(&[
        "battlegrounds",
        "sim",
        "--quick",
        "--games",
        "1",
        "--seed",
        "sims",
        "--deal",
        "--lean",
        "80",
        "--save",
        &saved,
        "--json",
    ]));
    assert_eq!(simmed["games"], 1, "{simmed}");
    assert_eq!(simmed["faults"], serde_json::json!([]), "{simmed}");
    let added = parsed(&jackioh(&["battlegrounds", "add", &saved, "--json"]));
    assert_eq!(
        added, simmed,
        "the saved run reports as it did when it was played"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn battlegrounds_fuzz_plays_one_lobby() {
    let out = succeeded(&jackioh(&["battlegrounds", "fuzz", "--seeds", "1"]));
    let summary = out.lines().last().unwrap_or_default();
    assert!(
        summary.starts_with("battlegrounds fuzz: 1 lobbies, ") && summary.ends_with(", 0 faults"),
        "got: {out}"
    );
}

#[test]
fn battlegrounds_fuzz_json_lists_seeds_with_signatures() {
    let report = parsed(&jackioh(&["battlegrounds", "fuzz", "--seeds", "2", "--json"]));
    assert_eq!(report["from"], serde_json::json!(0));
    assert_eq!(report["ran"], serde_json::json!(2));
    counts(&report, &["passed"]);
    let Some(failures) = report["failures"].as_array() else {
        panic!("`failures` is no array in {report}");
    };
    for failure in failures {
        counts(failure, &["seed"]);
        strings(failure, &["message", "signature", "stage"]);
        let signature = failure["signature"].as_str().expect("a string signature");
        assert!(!signature.is_empty(), "{failure}");
        assert!(signature.starts_with("[bg] "), "{failure}");
    }
}
