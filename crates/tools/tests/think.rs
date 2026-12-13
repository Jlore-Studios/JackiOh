//! `cargo jackioh think` on the built `jackioh` (#6700): two pinned 1v1 positions (the hotseat game and
//! a dungeon-fight run start, #6826), a Stinkyscape++ game (#6741) the greedy baseline plays in this
//! process, and one pinned Duos position print their report shape, the Duos full-budget refusal fails,
//! and three 1v1 and one Duos `--json` runs parse. The point is the
//! wiring (`--file` parses, the flags still exist, the print is non-empty),
//! which the `think.rs` unit tests on `inspect()` cannot catch. Assertions
//! hold the output shape and the deterministic fields (`at`, `seat`, and the Stinkyscape++ position's
//! hash, which this process folds too) only, never exact scores: `think_is_deterministic_mid_game` pins
//! determinism at the unit level.

use std::process::{Command, Output};

const BIN: &str = env!("CARGO_BIN_EXE_jackioh");

/// The hotseat game e2e spec 01 recorded, read by the `think.rs` unit tests.
const HOTSEAT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../engine/tests/golden/01-hotseat-full-game.json"
);
/// #6741: the seed and decks of a 1v1 game whose decks hold Stinkyscape++ cards, the newest set. The test
/// plays it here (`spp_game`) rather than replay a recorded log, so it holds whatever a random pool holds.
const SPP_GAME: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/spp-1v1-think.json");
/// How far the Stinkyscape++ game is played, and the position `think` inspects.
const SPP_ACTIONS: usize = 36;
/// #6826: the gate wave's first dungeon-fight start whose decks are all shipped cards (seed 22), cut after
/// 14 actions, with the `handicaps` (drawn hero health and Armor, extra opening cards and crystals) and
/// `deckMarks` (Radiant and Buffed cards) the wave drew for it, as `cargo jackioh fuzz` prints them for a
/// failing run-start game. Its decks are 17 and 41 cards, so only its handicaps make it a legal game.
const RUN_START_GAME: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/runstart-1v1-think.json"
);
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

/// The Stinkyscape++ game: `SPP_GAME`'s seed and decks played by the greedy baseline at both seats for
/// `SPP_ACTIONS` actions, in this process. A recorded log would hold only while every random pool rolls
/// where it did when it was recorded (R380): the pool probe, or a card joining a pool, re-deals the rolls
/// and leaves the log's later actions naming cards nobody holds.
fn spp_game() -> jackioh_engine::replay::ReplayInput {
    jackioh_cards::register_all();
    let text = std::fs::read_to_string(SPP_GAME).expect("the fixture reads");
    let fixture: serde_json::Value = serde_json::from_str(&text).expect("the fixture parses");
    let deck = |at: usize| -> Vec<String> {
        serde_json::from_value(fixture["decks"][at].clone()).expect("a deck is a list of card ids")
    };
    let config = jackioh_ai::MatchConfig {
        seed: fixture["seed"]
            .as_str()
            .expect("the fixture names a seed")
            .to_string(),
        decks: (deck(0), deck(1)),
        handicaps: None,
        controllers: jackioh_engine::PerPlayer {
            p1: jackioh_ai::SeatController::Greedy,
            p2: jackioh_ai::SeatController::Greedy,
        },
        max_actions: Some(SPP_ACTIONS),
        setup: jackioh_ai::MatchSetup::default(),
    };
    let record = jackioh_ai::play_match(&config, &mut jackioh_ai::MatchHooks::default());
    assert_eq!(
        record.log.len(),
        SPP_ACTIONS,
        "the greedy game reaches {SPP_ACTIONS} actions"
    );
    assert!(record.rejected.is_empty(), "{:?}", record.rejected);
    config.fold_args(record.log)
}

#[test]
fn think_stinkyscape_plus_plus_at_36_reports_position_and_decision() {
    let input = spp_game();
    let folded = jackioh_engine::replay::fold(&input);
    assert!(folded.errors.is_empty(), "{:?}", folded.errors);
    assert!(
        folded.state.result.is_none(),
        "the game is still on at {SPP_ACTIONS}"
    );
    let seat = jackioh_engine::seat_to_act(&folded.state).expect("a seat is to act");
    let hash = jackioh_engine::replay::hash_state(&folded.state);

    let path = std::env::temp_dir().join(format!("jackioh-think-spp-{}.json", std::process::id()));
    std::fs::write(&path, serde_json::to_string(&input).expect("the game serializes"))
        .expect("the game writes");
    let path_text = path.to_string_lossy().into_owned();
    let at = SPP_ACTIONS.to_string();
    let output = jackioh(&["think", "--file", &path_text, "--at", &at]);
    std::fs::remove_file(&path).ok();
    let out = stdout(&output);
    let err = stderr(&output);
    assert!(output.status.success(), "{out}{err}");
    let first = out.lines().next().unwrap_or_default();
    assert!(
        first.starts_with(&format!("at {SPP_ACTIONS}/{SPP_ACTIONS} ")),
        "first line names the position, got: {out}"
    );
    // The binary folds the same game this process did.
    assert!(
        first.contains(&format!(" hash {hash}")),
        "the binary's position is not this process's ({hash}), got: {out}"
    );
    for needle in [
        format!("seatToAct {seat} "),
        "legal ".to_string(),
        "decision search: ".to_string(),
    ] {
        assert!(out.contains(&needle), "{needle:?} missing from:\n{out}");
    }
    assert!(!out.contains("foldErrors"), "the log folds whole, got: {out}");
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

#[test]
fn think_run_start_at_14_reports_position_and_decision() {
    let output = jackioh(&["think", "--file", RUN_START_GAME, "--at", "14"]);
    let out = stdout(&output);
    let err = stderr(&output);
    assert!(output.status.success(), "{out}{err}");
    let first = out.lines().next().unwrap_or_default();
    assert!(
        first.starts_with("at 14/"),
        "first line names the position, got: {out}"
    );
    // p1's drawn hero health is 28, not the 30 a game without the run start's handicaps gives.
    for needle in ["seatToAct p1", "p1 hp 28 ", "legal ", "decision search: "] {
        assert!(out.contains(needle), "{needle:?} missing from:\n{out}");
    }
}

#[test]
fn think_run_start_json_parses() {
    let output = jackioh(&["think", "--file", RUN_START_GAME, "--at", "14", "--json"]);
    let out = stdout(&output);
    let err = stderr(&output);
    assert!(output.status.success(), "{out}{err}");
    let value: serde_json::Value = serde_json::from_str(&out)
        .unwrap_or_else(|_| panic!("think --json prints one JSON object, got: {out}"));
    assert_eq!(value["at"], 14, "{value}");
    assert_eq!(value["seat"], "p1", "{value}");
    assert_eq!(value["seatToAct"], "p1", "{value}");
    assert!(
        value["legalCount"].as_u64().is_some_and(|count| count > 0),
        "{value}"
    );
}

/// The report's position hash, for the fixture with `edit` applied to its JSON. The text report prints
/// neither Armor nor marks, so a field the CLI dropped or misread shows only as another position.
fn run_start_hash(label: &str, edit: impl FnOnce(&mut serde_json::Value)) -> String {
    let text = std::fs::read_to_string(RUN_START_GAME).expect("the fixture reads");
    let mut game: serde_json::Value = serde_json::from_str(&text).expect("the fixture parses");
    edit(&mut game);
    let path = std::env::temp_dir().join(format!(
        "jackioh-think-runstart-{}-{label}.json",
        std::process::id()
    ));
    std::fs::write(&path, game.to_string()).expect("the edited fixture writes");
    let path_text = path.to_string_lossy().into_owned();
    let output = jackioh(&["think", "--file", &path_text, "--json"]);
    std::fs::remove_file(&path).ok();
    let out = stdout(&output);
    assert!(output.status.success(), "{out}{}", stderr(&output));
    let value: serde_json::Value = serde_json::from_str(&out)
        .unwrap_or_else(|_| panic!("think --json prints one JSON object, got: {out}"));
    value["hash"]
        .as_str()
        .unwrap_or_else(|| panic!("the report holds a hash, got: {value}"))
        .to_string()
}

#[test]
fn think_run_start_reads_its_armor_and_marks() {
    let whole = run_start_hash("whole", |_| {});
    let unarmored = run_start_hash("unarmored", |game| {
        for seat in ["p1", "p2"] {
            let handicap = game["handicaps"][seat]
                .as_object_mut()
                .expect("a seat's handicap");
            assert!(
                handicap.remove("heroArmor").is_some(),
                "the fixture's {seat} drew Armor"
            );
        }
    });
    let unmarked = run_start_hash("unmarked", |game| {
        assert!(
            game.as_object_mut()
                .expect("an object")
                .remove("deckMarks")
                .is_some()
        );
    });
    assert_ne!(
        whole, unarmored,
        "dropping the drawn Armor must change the position"
    );
    assert_ne!(
        whole, unmarked,
        "dropping the deck marks must change the position"
    );
}
