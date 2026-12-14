//! `golden record` then `golden check` on the built `jackioh` (#1641, #2578): five recorded games replay
//! clean, and a state hash doctored in the first is named by seed, step, hash and action, with exit 1;
//! `--force` puts the cards named in both decks of every game recorded (#559); `golden check` with no file
//! folds the hotseat, co-op and handicapped fixtures alone; and `golden bless`, retired, fails pointing to `golden record`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

use jackioh_engine::testkit::golden::HOTSEAT_HASH;

const BIN: &str = env!("CARGO_BIN_EXE_jackioh");

const FORCED: [&str; 2] = ["core-055", "core-024"];

fn scratch(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("jackioh-golden-{test}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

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
fn golden_record_then_check_file_replays_clean_and_a_doctored_state_hash_is_named_and_exits_1() {
    let dir = scratch("doctored");
    let file = dir.join("recorded.jsonl");
    let path = file.to_str().unwrap();

    let recorded = jackioh(&["golden", "record", "--seeds", "1..5", "--out", path]);
    assert!(
        recorded.status.success(),
        "{}{}",
        stdout(&recorded),
        stderr(&recorded)
    );
    let clean = jackioh(&["golden", "check", "--file", path]);
    assert!(clean.status.success(), "{}{}", stdout(&clean), stderr(&clean));
    assert!(
        stdout(&clean).contains("5 of 5 games replayed identically"),
        "{}",
        stdout(&clean)
    );

    let text = fs::read_to_string(&file).unwrap();
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    assert_eq!(lines.len(), 5, "{text}");
    let mut game: Value = serde_json::from_str(&lines[0]).unwrap();
    assert_eq!(game["seed"].as_str(), Some("jackioh-fuzz-1"));
    let hash = game["steps"][0]["s"].as_str().unwrap().to_string();
    let doctored = if hash == "00000000" {
        "ffffffff"
    } else {
        "00000000"
    };
    game["steps"][0]["s"] = Value::from(doctored);
    let action = game["steps"][0]["a"].to_string();
    lines[0] = serde_json::to_string(&game).unwrap();
    fs::write(&file, lines.join("\n") + "\n").unwrap();

    let output = jackioh(&["golden", "check", "--file", path]);
    let out = stdout(&output);

    assert_eq!(output.status.code(), Some(1), "{out}{}", stderr(&output));
    let named = format!(
        "seed jackioh-fuzz-1 step 0: `s` expected {doctored}, Rust has {hash}\n    action: {action}\n"
    );
    assert!(out.contains(&named), "{out}");
    assert!(out.contains("jackioh-fuzz-1-0-s.json"), "{out}");
    assert!(out.contains("4 of 5 games replayed identically"), "{out}");
    assert!(out.contains("1 diverged"), "{out}");

    let _ = fs::remove_dir_all(&dir);
}

fn record(seeds: &str, force: &str, out: &Path) {
    let output = jackioh(&[
        "golden",
        "record",
        "--seeds",
        seeds,
        "--force",
        force,
        "--out",
        out.to_str().unwrap(),
    ]);
    assert!(output.status.success(), "{}{}", stdout(&output), stderr(&output));
}

#[test]
fn golden_record_forces_the_cards_into_both_decks_of_every_game_and_replays_clean() {
    let dir = scratch("record");
    let file = dir.join("forced.jsonl");
    record("200..202", &FORCED.join(","), &file);

    let text = fs::read_to_string(&file).unwrap();
    let games: Vec<Value> = text
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(games.len(), 3);
    for game in &games {
        for seat in 0..2 {
            let deck: Vec<&str> = game["args"]["decks"][seat]
                .as_array()
                .unwrap()
                .iter()
                .map(|id| id.as_str().unwrap())
                .collect();
            for id in FORCED {
                assert!(
                    deck.contains(&id),
                    "{} seat {seat}: no {id} in {deck:?}",
                    game["seed"]
                );
            }
            let mut sorted = deck.clone();
            sorted.sort_unstable();
            sorted.dedup();
            assert_eq!(
                sorted.len(),
                deck.len(),
                "{} seat {seat}: a card twice",
                game["seed"]
            );
        }
    }

    let checked = jackioh(&["golden", "check", "--file", file.to_str().unwrap()]);
    assert!(
        checked.status.success(),
        "{}{}",
        stdout(&checked),
        stderr(&checked)
    );
    assert!(
        stdout(&checked).contains("3 of 3 games replayed identically"),
        "{}",
        stdout(&checked)
    );
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn r4850000_golden_record_radiant_pins_the_forced_cards_and_replays_clean() {
    let dir = scratch("radiant");
    let file = dir.join("radiant.jsonl");
    let path = file.to_str().unwrap();
    let recorded = jackioh(&[
        "golden",
        "record",
        "--seeds",
        "1..5",
        "--force",
        &FORCED.join(","),
        "--radiant",
        "--out",
        path,
    ]);
    assert!(
        recorded.status.success(),
        "{}{}",
        stdout(&recorded),
        stderr(&recorded)
    );
    let text = fs::read_to_string(&file).unwrap();
    let games: Vec<Value> = text
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(games.len(), 5);
    for game in &games {
        assert!(
            game["args"].get("deckMarks").is_some(),
            "{}: no deckMarks in {}",
            game["seed"],
            game["args"]
        );
    }
    let checked = jackioh(&["golden", "check", "--file", path]);
    assert!(
        checked.status.success(),
        "{}{}",
        stdout(&checked),
        stderr(&checked)
    );
    assert!(
        stdout(&checked).contains("5 of 5 games replayed identically"),
        "{}",
        stdout(&checked)
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn golden_check_names_a_record_outside_the_golden_seed_range_and_exits_1() {
    let dir = scratch("outside-range");
    let file = dir.join("recorded.jsonl");
    let path = file.to_str().unwrap();
    record("1..2", &FORCED.join(","), &file);

    let text = fs::read_to_string(&file).unwrap();
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    assert_eq!(lines.len(), 2, "{text}");
    let mut game: Value = serde_json::from_str(&lines[1]).unwrap();
    // A record outside the golden seeds still replays, so doctor a hash for it to diverge.
    game["seed"] = Value::from("jackioh-fuzz-9999");
    game["steps"][0]["s"] = Value::from("00000000");
    lines[1] = serde_json::to_string(&game).unwrap();
    fs::write(&file, lines.join("\n") + "\n").unwrap();

    let output = jackioh(&["golden", "check", "--file", path]);
    let out = stdout(&output);

    assert_eq!(output.status.code(), Some(1), "{out}{}", stderr(&output));
    assert!(out.contains("seed jackioh-fuzz-9999 step "), "{out}");
    assert!(
        out.contains("golden check: 1 of 2 games replayed identically"),
        "{out}"
    );
    assert!(out.contains("1 diverged"), "{out}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn golden_check_with_no_file_folds_the_hotseat_duos_and_handicap_fixtures_alone_and_exits_0() {
    let output = jackioh(&["golden", "check"]);
    let out = stdout(&output);
    assert!(output.status.success(), "{out}{}", stderr(&output));
    assert!(
        out.contains(&format!("hotseat fixture: folds to {HOTSEAT_HASH}")),
        "{out}"
    );
    assert!(out.contains("duos fixture: folds to a6017df9"), "{out}");
    assert!(
        out.contains(&format!("handicap fixture: folds to {HANDICAP_HASH}")),
        "{out}"
    );
    assert!(!out.contains("games replayed"), "{out}");
}

const HANDICAP_FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/handicap-golden.json");
/// golden.rs's `HANDICAP_FIXTURE_SEED` and `HANDICAP_HASH`, which a test outside the bin cannot read.
const HANDICAP_SEED: &str = "224";
const HANDICAP_HASH: &str = "a3eb4b0b";

#[test]
fn golden_check_file_replays_the_handicap_fixture_identically() {
    let output = jackioh(&["golden", "check", "--file", HANDICAP_FIXTURE]);
    let out = stdout(&output);
    assert!(output.status.success(), "{out}{}", stderr(&output));
    assert!(out.contains("1 of 1 games replayed identically"), "{out}");
    assert!(
        out.contains(&format!("handicap fixture: folds to {HANDICAP_HASH}")),
        "{out}"
    );
}

#[test]
fn golden_record_core_regenerates_the_handicap_fixture_byte_for_byte() {
    let dir = scratch("handicap-core");
    let file = dir.join("handicap.json");
    let range = format!("{HANDICAP_SEED}..{HANDICAP_SEED}");
    let output = jackioh(&[
        "golden",
        "record",
        "--seeds",
        &range,
        "--core",
        "--out",
        file.to_str().unwrap(),
    ]);
    assert!(output.status.success(), "{}{}", stdout(&output), stderr(&output));
    let recorded = fs::read_to_string(&file).unwrap();
    assert_eq!(
        recorded,
        fs::read_to_string(HANDICAP_FIXTURE).unwrap(),
        "regenerate with: cargo jackioh golden record --seeds {range} --core --out crates/tools/tests/fixtures/handicap-golden.json"
    );
    let _ = fs::remove_dir_all(&dir);
}

const DUOS_FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/duos-golden.json");

#[test]
fn golden_record_duos_regenerates_the_duos_fixture_byte_for_byte() {
    let dir = scratch("duos-record");
    let file = dir.join("duos.json");
    let output = jackioh(&["golden", "record", "--duos", "--out", file.to_str().unwrap()]);
    assert!(output.status.success(), "{}{}", stdout(&output), stderr(&output));
    let recorded = fs::read_to_string(&file).unwrap();
    assert_eq!(
        recorded,
        fs::read_to_string(DUOS_FIXTURE).unwrap(),
        "regenerate with: cargo jackioh golden record --duos --out crates/tools/tests/fixtures/duos-golden.json"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn golden_record_duos_conflicts_with_the_1v1_flags_and_a_record_needs_one_of_seeds_or_duos() {
    let dir = scratch("duos-conflicts");
    let file = dir.join("x.json");
    let out = file.to_str().unwrap();
    for stray in [
        ["--seeds", "1..2"],
        ["--force", "core-001"],
        ["--core", ""],
        ["--radiant", ""],
    ] {
        let mut args = vec!["golden", "record", "--duos", "--out", out];
        args.extend(stray.iter().filter(|a| !a.is_empty()));
        let output = jackioh(&args);
        assert!(!output.status.success(), "{stray:?}: {}", stdout(&output));
        assert!(
            stderr(&output).contains("cannot be used with"),
            "{stray:?}: {}",
            stderr(&output)
        );
    }
    let neither = jackioh(&["golden", "record", "--out", out]);
    assert!(!neither.status.success(), "{}", stdout(&neither));
    assert!(stderr(&neither).contains("--seeds"), "{}", stderr(&neither));
    assert!(!file.exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn golden_bless_is_retired_and_points_to_golden_record() {
    let output = jackioh(&["golden", "bless", "--seeds", "200"]);
    let err = stderr(&output);
    assert_eq!(output.status.code(), Some(1), "{}{err}", stdout(&output));
    assert!(err.contains("golden record"), "{err}");
    assert!(err.contains("#2578"), "{err}");
}
