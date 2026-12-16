//! `golden record` then `golden check` on the built `jackioh` (#1641, #2578): five recorded games replay
//! clean, and a state hash doctored in the first is named by seed, step, hash and action, with exit 1;
//! `--force` puts the cards named in both decks of every game recorded (#559); `golden check` with no file
//! folds the hotseat, co-op, handicapped, run-start, dealt, last-boards, Glitch-boards, classic, meditative and stinkyscape fixtures alone; `--start` and `--format` record a dungeon
//! fight, dealt seats, last boards, Glitch boards or a format game that replays clean and names a doctored hash
//! (#7332); and `golden bless`, retired, fails pointing to `golden record`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

use jackioh_engine::testkit::golden::{DUOS_HASH, HOTSEAT_HASH};

#[path = "fixtures/hashes.rs"]
mod hashes;

use hashes::{HANDICAP_HASH, HANDICAP_SEED};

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
fn golden_check_with_no_file_folds_the_ten_pinned_fixtures_alone_and_exits_0() {
    let output = jackioh(&["golden", "check"]);
    let out = stdout(&output);
    assert!(output.status.success(), "{out}{}", stderr(&output));
    assert!(
        out.contains(&format!("hotseat fixture: folds to {HOTSEAT_HASH}")),
        "{out}"
    );
    assert!(
        out.contains(&format!("duos fixture: folds to {DUOS_HASH}")),
        "{out}"
    );
    assert!(
        out.contains(&format!("handicap fixture: folds to {HANDICAP_HASH}")),
        "{out}"
    );
    assert!(
        out.contains(&format!("run-start fixture: folds to {RUN_START_HASH}")),
        "{out}"
    );
    for fixture in &START_FIXTURES {
        assert!(
            out.contains(&format!("{} fixture: folds to {}", fixture.label, fixture.hash)),
            "{out}"
        );
    }
    assert!(!out.contains("games replayed"), "{out}");
}

const RUN_START_FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/runstart-golden.json");
/// golden.rs's `RUN_START_FIXTURE_SEED` and `RUN_START_HASH`, which a test outside the bin cannot read.
const RUN_START_SEED: &str = "58";
const RUN_START_HASH: &str = "8bd8bdd6";

#[test]
fn golden_check_file_replays_the_run_start_fixture_identically() {
    let output = jackioh(&["golden", "check", "--file", RUN_START_FIXTURE]);
    let out = stdout(&output);
    assert!(output.status.success(), "{out}{}", stderr(&output));
    assert!(out.contains("1 of 1 games replayed identically"), "{out}");
    assert!(
        out.contains(&format!("run-start fixture: folds to {RUN_START_HASH}")),
        "{out}"
    );
}

#[test]
fn golden_record_run_start_core_regenerates_the_run_start_fixture_byte_for_byte() {
    let dir = scratch("run-start-core");
    let file = dir.join("runstart.json");
    let range = format!("{RUN_START_SEED}..{RUN_START_SEED}");
    let output = jackioh(&[
        "golden",
        "record",
        "--seeds",
        &range,
        "--start",
        "run",
        "--core",
        "--out",
        file.to_str().unwrap(),
    ]);
    assert!(output.status.success(), "{}{}", stdout(&output), stderr(&output));
    let recorded = fs::read_to_string(&file).unwrap();
    assert_eq!(
        recorded,
        fs::read_to_string(RUN_START_FIXTURE).unwrap(),
        "regenerate with: cargo jackioh golden record --seeds {range} --start run --core --out crates/tools/tests/fixtures/runstart-golden.json"
    );
    let _ = fs::remove_dir_all(&dir);
}

/// A pinned start or format record: golden.rs's seed and `*_HASH` of each, which a test outside the bin cannot
/// read, the file, and the flags of the `golden record` that regenerates it (#7646, #7751).
struct StartFixture {
    label: &'static str,
    file: &'static str,
    seed: &'static str,
    hash: &'static str,
    flags: &'static [&'static str],
}

/// golden.rs's `START_FIXTURE_SEED`.
const START_FIXTURE_SEED: &str = "1";

/// golden.rs's `STINKYSCAPE_FIXTURE_SEED`.
const STINKYSCAPE_FIXTURE_SEED: &str = "19";

const START_FIXTURES: [StartFixture; 6] = [
    StartFixture {
        label: "dealt",
        file: "dealt-golden.json",
        seed: START_FIXTURE_SEED,
        hash: "a6ed2258",
        flags: &["--start", "dealt", "--core"],
    },
    StartFixture {
        label: "last-boards",
        file: "lastboards-golden.json",
        seed: START_FIXTURE_SEED,
        hash: "63a497f0",
        flags: &["--start", "last-boards", "--core"],
    },
    StartFixture {
        label: "glitch-boards",
        file: "glitchboards-golden.json",
        seed: START_FIXTURE_SEED,
        hash: "f06a77f3",
        flags: &["--start", "glitch-boards", "--core"],
    },
    StartFixture {
        label: "classic",
        file: "classic-golden.json",
        seed: START_FIXTURE_SEED,
        hash: "bbc33b0e",
        flags: &["--format", "classic", "--core"],
    },
    StartFixture {
        label: "meditative",
        file: "meditative-golden.json",
        seed: START_FIXTURE_SEED,
        hash: "56508b9c",
        flags: &["--format", "meditative", "--core"],
    },
    StartFixture {
        label: "stinkyscape",
        file: "stinkyscape-golden.json",
        seed: STINKYSCAPE_FIXTURE_SEED,
        hash: "6724939e",
        flags: &["--format", "stinkyscape"],
    },
];

fn start_fixture_path(fixture: &StartFixture) -> String {
    format!("{}/tests/fixtures/{}", env!("CARGO_MANIFEST_DIR"), fixture.file)
}

#[test]
fn golden_check_file_replays_each_start_fixture_identically() {
    for fixture in &START_FIXTURES {
        let output = jackioh(&["golden", "check", "--file", &start_fixture_path(fixture)]);
        let out = stdout(&output);
        assert!(
            output.status.success(),
            "{}: {out}{}",
            fixture.label,
            stderr(&output)
        );
        assert!(
            out.contains("1 of 1 games replayed identically"),
            "{}: {out}",
            fixture.label
        );
        assert!(
            out.contains(&format!("{} fixture: folds to {}", fixture.label, fixture.hash)),
            "{}: {out}",
            fixture.label
        );
        if let Some(at) = fixture.flags.iter().position(|flag| *flag == "--format") {
            let game: Value =
                serde_json::from_str(fs::read_to_string(start_fixture_path(fixture)).unwrap().trim())
                    .unwrap();
            assert_eq!(
                game["args"]["format"].as_str(),
                Some(fixture.flags[at + 1]),
                "{}",
                fixture.label
            );
        }
    }
}

#[test]
fn golden_record_each_start_core_regenerates_its_fixture_byte_for_byte() {
    for fixture in &START_FIXTURES {
        let dir = scratch(&format!("start-fixture-{}", fixture.label));
        let file = dir.join(fixture.file);
        let range = format!("{}..{}", fixture.seed, fixture.seed);
        let mut args = vec!["golden", "record", "--seeds", &range];
        args.extend(fixture.flags);
        args.extend(["--out", file.to_str().unwrap()]);
        let output = jackioh(&args);
        assert!(
            output.status.success(),
            "{}: {}{}",
            fixture.label,
            stdout(&output),
            stderr(&output)
        );
        let recorded = fs::read_to_string(&file).unwrap();
        assert_eq!(
            recorded,
            fs::read_to_string(start_fixture_path(fixture)).unwrap(),
            "regenerate with: cargo jackioh golden record --seeds {range} {} --out crates/tools/tests/fixtures/{}",
            fixture.flags.join(" "),
            fixture.file
        );
        let _ = fs::remove_dir_all(&dir);
    }
}

/// The `args` keys a start or a format adds to a record, which a plain game's line holds none of.
const START_KEYS: [&str; 4] = ["dealt", "lastBoards", "glitchBoards", "format"];

/// One start of `golden record`: its flags, the seeds recorded and the `args` keys its line must carry.
struct StartCase {
    name: &'static str,
    flags: &'static [&'static str],
    seeds: &'static str,
    keys: &'static [&'static str],
}

/// Each start of the gate, a format game, and a start and format over the handicapped wave's seed 224.
const START_CASES: [StartCase; 6] = [
    StartCase {
        name: "run",
        flags: &["--start", "run", "--core"],
        seeds: "58..58",
        keys: &["deckMarks", "handicaps"],
    },
    StartCase {
        name: "dealt",
        flags: &["--start", "dealt", "--core"],
        seeds: "1..1",
        keys: &["dealt"],
    },
    StartCase {
        name: "last-boards",
        flags: &["--start", "last-boards", "--core"],
        seeds: "2..2",
        keys: &["lastBoards"],
    },
    StartCase {
        name: "glitch-boards",
        flags: &["--start", "glitch-boards", "--core"],
        seeds: "3..3",
        keys: &["glitchBoards"],
    },
    StartCase {
        name: "format",
        flags: &["--format", "classic"],
        seeds: "4..4",
        keys: &["format"],
    },
    StartCase {
        name: "handicapped-dealt-core-format",
        flags: &["--start", "dealt", "--format", "core", "--core"],
        seeds: "224..224",
        keys: &["dealt", "format", "handicaps"],
    },
];

fn record_case(case: &StartCase, out: &Path) {
    let mut args = vec!["golden", "record", "--seeds", case.seeds];
    args.extend(case.flags);
    args.extend(["--out", out.to_str().unwrap()]);
    let output = jackioh(&args);
    assert!(
        output.status.success(),
        "{}: {}{}",
        case.name,
        stdout(&output),
        stderr(&output)
    );
}

#[test]
fn golden_record_each_start_replays_clean_and_carries_only_its_own_inputs() {
    for case in &START_CASES {
        let dir = scratch(&format!("start-{}", case.name));
        let file = dir.join("start.jsonl");
        record_case(case, &file);
        let text = fs::read_to_string(&file).unwrap();
        let games: Vec<Value> = text
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(games.len(), 1, "{}", case.name);
        let args = &games[0]["args"];
        for key in case.keys {
            assert!(!args[key].is_null(), "{}: no {key} in {args}", case.name);
        }
        for key in START_KEYS {
            assert_eq!(
                !args[key].is_null(),
                case.keys.contains(&key),
                "{}: {key} in {args}",
                case.name
            );
        }
        let checked = jackioh(&["golden", "check", "--file", file.to_str().unwrap()]);
        assert!(
            checked.status.success(),
            "{}: {}{}",
            case.name,
            stdout(&checked),
            stderr(&checked)
        );
        assert!(
            stdout(&checked).contains("1 of 1 games replayed identically"),
            "{}: {}",
            case.name,
            stdout(&checked)
        );
        let _ = fs::remove_dir_all(&dir);
    }
}

#[test]
fn golden_record_a_plain_game_carries_none_of_the_start_inputs() {
    let dir = scratch("plain-keys");
    let file = dir.join("plain.jsonl");
    let output = jackioh(&[
        "golden",
        "record",
        "--seeds",
        "1..1",
        "--out",
        file.to_str().unwrap(),
    ]);
    assert!(output.status.success(), "{}{}", stdout(&output), stderr(&output));
    let game: Value = serde_json::from_str(fs::read_to_string(&file).unwrap().trim()).unwrap();
    for key in START_KEYS.into_iter().chain(["deckMarks"]) {
        assert!(game["args"].get(key).is_none(), "{key} in {}", game["args"]);
    }
    assert!(game["args"]["handicaps"].is_null());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn golden_check_names_the_seed_step_hash_and_action_of_a_doctored_hash_in_each_start() {
    for case in &START_CASES {
        let dir = scratch(&format!("doctor-{}", case.name));
        let file = dir.join("start.jsonl");
        record_case(case, &file);
        let mut game: Value = serde_json::from_str(fs::read_to_string(&file).unwrap().trim()).unwrap();
        let seed = game["seed"].as_str().unwrap().to_string();
        let hash = game["steps"][2]["s"].as_str().unwrap().to_string();
        game["steps"][2]["s"] = Value::from("00000000");
        let action = game["steps"][2]["a"].to_string();
        fs::write(&file, serde_json::to_string(&game).unwrap() + "\n").unwrap();

        let output = jackioh(&["golden", "check", "--file", file.to_str().unwrap()]);
        let out = stdout(&output);
        assert_eq!(
            output.status.code(),
            Some(1),
            "{}: {out}{}",
            case.name,
            stderr(&output)
        );
        let named =
            format!("seed {seed} step 2: `s` expected 00000000, Rust has {hash}\n    action: {action}\n");
        assert!(out.contains(&named), "{}: {out}", case.name);
        assert!(out.contains("1 diverged"), "{}: {out}", case.name);
        let _ = fs::remove_dir_all(&dir);
    }
}

#[test]
fn golden_record_start_conflicts_with_duos_and_radiant_and_a_bad_start_or_format_names_the_choices() {
    let dir = scratch("start-conflicts");
    let file = dir.join("x.json");
    let out = file.to_str().unwrap();
    for stray in [
        vec!["--duos", "--start", "run"],
        vec!["--duos", "--format", "core"],
        vec!["--seeds", "1..1", "--start", "run", "--radiant"],
    ] {
        let mut args = vec!["golden", "record", "--out", out];
        args.extend(stray.iter());
        let output = jackioh(&args);
        assert!(!output.status.success(), "{stray:?}: {}", stdout(&output));
        assert!(
            stderr(&output).contains("cannot be used with"),
            "{stray:?}: {}",
            stderr(&output)
        );
    }
    for (flag, bad, choices) in [
        ("--start", "plain", "run, dealt, last-boards, glitch-boards"),
        ("--format", "nope", "core, classic, meditative, stinkyscape"),
    ] {
        let output = jackioh(&["golden", "record", "--seeds", "1..1", flag, bad, "--out", out]);
        assert!(!output.status.success(), "{flag} {bad}: {}", stdout(&output));
        assert!(
            stderr(&output).contains(choices),
            "{flag} {bad}: {}",
            stderr(&output)
        );
    }
    assert!(!file.exists());
    let _ = fs::remove_dir_all(&dir);
}

const HANDICAP_FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/handicap-golden.json");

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
