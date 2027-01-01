//! `golden record` then `golden check` on the built `jackioh` (#1641, #2578): five recorded games replay
//! clean, and a state hash doctored in the first is named by seed, step, hash and action, with exit 1;
//! `--force` puts the cards named in both decks of every game recorded (#559); `golden check` with no file
//! folds the hotseat, co-op, handicapped, run-start, dealt, last-boards, Glitch-boards, core, classic, meditative, stinkyscape, vainglorious, played co-op, endings, Jlards, Battlegrounds and Assault fixtures alone; `--start` and `--format` record a dungeon
//! fight, dealt seats, last boards, Glitch boards or a format game that replays clean and names a doctored hash
//! (#7332); `--endings` and `--duos-seed` regenerate the endings-channel and played co-op fixtures byte for
//! byte (#8559), `--jlards-seed` the Jlards one (#10521); `--radiant` needs `--force`, and `check --seed` fails naming each seed the file lacks
//! (#8781); `--bg-seed` and `--assault-date` regenerate the Battlegrounds and Assault fixtures byte for byte, which
//! replay clean and name a doctored hash (#10819); and `golden bless`, retired, fails pointing to `golden record`.

use std::fs;
use std::path::Path;

use serde_json::Value;

use jackioh_engine::testkit::golden::{DUOS_HASH, HOTSEAT_HASH};

#[path = "fixtures/hashes.rs"]
pub mod hashes;

#[path = "support.rs"]
pub mod support;

use hashes::{
    ASSAULT_DATE, ASSAULT_HASH, BG_HASH, BG_SEED, CLASSIC_HASH, CORE_HASH, DEALT_HASH, DUOS_PLAYED_HASH,
    DUOS_PLAYED_SEED, ENDINGS_HASH, ENDINGS_SEED, GLITCH_BOARDS_HASH, HANDICAP_HASH, HANDICAP_SEED,
    JLARDS_HASH, JLARDS_SEED, LAST_BOARDS_HASH, MEDITATIVE_HASH, RUN_START_HASH, RUN_START_SEED,
    START_FIXTURE_SEED, STINKYSCAPE_FIXTURE_SEED, STINKYSCAPE_HASH, VAINGLORIOUS_FIXTURE_SEED,
    VAINGLORIOUS_HASH,
};
use support::{DUOS, HANDICAP, jackioh, scratch, stderr, stdout};

const FORCED: [&str; 2] = ["core-055", "core-024"];

#[test]
fn golden_record_then_check_file_replays_clean_and_a_doctored_state_hash_is_named_and_exits_1() {
    let dir = scratch("golden", "doctored");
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
    let dir = scratch("golden", "record");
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
    let dir = scratch("golden", "radiant");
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
fn golden_record_radiant_without_force_is_a_usage_error_and_writes_nothing() {
    let dir = scratch("golden", "radiant-alone");
    let file = dir.join("radiant.jsonl");
    let path = file.to_str().unwrap();
    let output = jackioh(&["golden", "record", "--seeds", "1..1", "--radiant", "--out", path]);
    assert_eq!(output.status.code(), Some(2), "{}", stdout(&output));
    assert!(stderr(&output).contains("--force"), "{}", stderr(&output));
    assert!(!file.exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn golden_check_fails_naming_each_seed_the_file_lacks_and_still_replays_the_rest() {
    let dir = scratch("golden", "missing-seed");
    let file = dir.join("recorded.jsonl");
    let path = file.to_str().unwrap();
    record("1..2", &FORCED.join(","), &file);
    let check = |seeds: &[&str]| {
        let mut args = vec!["golden", "check", "--file", path];
        for seed in seeds {
            args.extend(["--seed", seed]);
        }
        jackioh(&args)
    };

    let output = check(&["1", "200", "200", "7"]);
    let (out, err) = (stdout(&output), stderr(&output));
    assert_eq!(output.status.code(), Some(1), "{out}{err}");
    assert!(err.contains("matches --seed [7, 200]\n"), "{err}");
    assert!(out.contains("1 of 1 games replayed identically"), "{out}");

    let both = check(&["1", "2"]);
    assert!(both.status.success(), "{}{}", stdout(&both), stderr(&both));
    assert!(
        stdout(&both).contains("2 of 2 games replayed identically"),
        "{}",
        stdout(&both)
    );

    // A divergence in a found game is printed, and does not hide the missing seed.
    let text = fs::read_to_string(&file).unwrap();
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let mut game: Value = serde_json::from_str(&lines[0]).unwrap();
    game["steps"][0]["s"] = Value::from("00000000");
    lines[0] = serde_json::to_string(&game).unwrap();
    fs::write(&file, lines.join("\n") + "\n").unwrap();
    let output = check(&["1", "200"]);
    let (out, err) = (stdout(&output), stderr(&output));
    assert_eq!(output.status.code(), Some(1), "{out}{err}");
    assert!(out.contains("seed jackioh-fuzz-1 step 0: "), "{out}");
    assert!(err.contains("matches --seed [200]\n"), "{err}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn golden_check_does_not_take_a_line_number_for_a_seed() {
    let dir = scratch("golden", "line-number");
    let file = dir.join("recorded.jsonl");
    let path = file.to_str().unwrap();
    record("1..2", &FORCED.join(","), &file);
    let text = fs::read_to_string(&file).unwrap();
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let mut game: Value = serde_json::from_str(&lines[1]).unwrap();
    game.as_object_mut().unwrap().remove("seed");
    lines[1] = serde_json::to_string(&game).unwrap();
    fs::write(&file, lines.join("\n") + "\n").unwrap();

    let output = jackioh(&["golden", "check", "--file", path, "--seed", "1", "--seed", "2"]);
    let (out, err) = (stdout(&output), stderr(&output));
    assert_eq!(output.status.code(), Some(1), "{out}{err}");
    assert!(err.contains("matches --seed [2]\n"), "{err}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn golden_check_names_a_record_outside_the_golden_seed_range_and_exits_1() {
    let dir = scratch("golden", "outside-range");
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
fn golden_check_with_no_file_folds_the_seventeen_pinned_fixtures_alone_and_exits_0() {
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
    assert!(
        out.contains(&format!("duos-played fixture: folds to {DUOS_PLAYED_HASH}")),
        "{out}"
    );
    assert!(
        out.contains(&format!("endings fixture: folds to {ENDINGS_HASH}")),
        "{out}"
    );
    assert!(
        out.contains(&format!("jlards fixture: folds to {JLARDS_HASH}")),
        "{out}"
    );
    assert!(
        out.contains(&format!("battlegrounds fixture: folds to {BG_HASH}")),
        "{out}"
    );
    assert!(
        out.contains(&format!("assault fixture: folds to {ASSAULT_HASH}")),
        "{out}"
    );
    assert_eq!(out.matches(" fixture: folds to ").count(), 17, "{out}");
    // Every pinned file and the hotseat game, which the engine holds: a fixture `check` drops fails here.
    let pinned = fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures"))
        .unwrap()
        .filter(|entry| {
            let name = entry.as_ref().unwrap().file_name();
            name.to_str().is_some_and(|name| name.ends_with("-golden.json"))
        })
        .count();
    assert_eq!(pinned + 1, 17, "{out}");
    assert!(!out.contains("games replayed"), "{out}");
}

const RUN_START_FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/runstart-golden.json");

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
    let dir = scratch("golden", "run-start-core");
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

/// A pinned start or format record: its seed and `*_HASH` from `hashes`, the file, and the flags of the
/// `golden record` that regenerates it (#7646, #7751).
struct StartFixture {
    label: &'static str,
    file: &'static str,
    seed: &'static str,
    hash: &'static str,
    flags: &'static [&'static str],
}

const START_FIXTURES: [StartFixture; 8] = [
    StartFixture {
        label: "dealt",
        file: "dealt-golden.json",
        seed: START_FIXTURE_SEED,
        hash: DEALT_HASH,
        flags: &["--start", "dealt", "--core"],
    },
    StartFixture {
        label: "last-boards",
        file: "lastboards-golden.json",
        seed: START_FIXTURE_SEED,
        hash: LAST_BOARDS_HASH,
        flags: &["--start", "last-boards", "--core"],
    },
    StartFixture {
        label: "glitch-boards",
        file: "glitchboards-golden.json",
        seed: START_FIXTURE_SEED,
        hash: GLITCH_BOARDS_HASH,
        flags: &["--start", "glitch-boards", "--core"],
    },
    StartFixture {
        label: "core",
        file: "core-golden.json",
        seed: START_FIXTURE_SEED,
        hash: CORE_HASH,
        flags: &["--format", "core"],
    },
    StartFixture {
        label: "classic",
        file: "classic-golden.json",
        seed: START_FIXTURE_SEED,
        hash: CLASSIC_HASH,
        flags: &["--format", "classic", "--core"],
    },
    StartFixture {
        label: "meditative",
        file: "meditative-golden.json",
        seed: START_FIXTURE_SEED,
        hash: MEDITATIVE_HASH,
        flags: &["--format", "meditative", "--core"],
    },
    StartFixture {
        label: "stinkyscape",
        file: "stinkyscape-golden.json",
        seed: STINKYSCAPE_FIXTURE_SEED,
        hash: STINKYSCAPE_HASH,
        flags: &["--format", "stinkyscape"],
    },
    StartFixture {
        label: "vainglorious",
        file: "vainglorious-golden.json",
        seed: VAINGLORIOUS_FIXTURE_SEED,
        hash: VAINGLORIOUS_HASH,
        flags: &["--format", "vainglorious"],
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
        let dir = scratch("golden", &format!("start-fixture-{}", fixture.label));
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
        let dir = scratch("golden", &format!("start-{}", case.name));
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
    let dir = scratch("golden", "plain-keys");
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
        let dir = scratch("golden", &format!("doctor-{}", case.name));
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
    let dir = scratch("golden", "start-conflicts");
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
        (
            "--format",
            "nope",
            "core, classic, meditative, stinkyscape, vainglorious",
        ),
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

#[test]
fn golden_check_file_replays_the_handicap_fixture_identically() {
    let output = jackioh(&["golden", "check", "--file", HANDICAP]);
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
    let dir = scratch("golden", "handicap-core");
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
        fs::read_to_string(HANDICAP).unwrap(),
        "regenerate with: cargo jackioh golden record --seeds {range} --core --out crates/tools/tests/fixtures/handicap-golden.json"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn golden_record_duos_regenerates_the_duos_fixture_byte_for_byte() {
    let dir = scratch("golden", "duos-record");
    let file = dir.join("duos.json");
    let output = jackioh(&["golden", "record", "--duos", "--out", file.to_str().unwrap()]);
    assert!(output.status.success(), "{}{}", stdout(&output), stderr(&output));
    let recorded = fs::read_to_string(&file).unwrap();
    assert_eq!(
        recorded,
        fs::read_to_string(DUOS).unwrap(),
        "regenerate with: cargo jackioh golden record --duos --out crates/tools/tests/fixtures/duos-golden.json"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn golden_record_duos_conflicts_with_the_1v1_flags_and_a_record_needs_one_of_seeds_or_duos() {
    let dir = scratch("golden", "duos-conflicts");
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

/// The pinned endings-channel record (#8559).
const ENDINGS_FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/endings-golden.json");

/// The pinned played co-op record (#8559).
const DUOS_PLAYED_FIXTURE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/duos-played-golden.json"
);

/// The endings the channel alone reaches (`ENDINGS_TERMINAL_REASONS` in `fuzz.rs`).
const CHANNEL_ENDINGS: [&str; 4] = ["concede", "draw-accepted", "disconnect", "match-ceiling"];

#[test]
fn golden_check_file_replays_the_endings_fixture_identically() {
    let output = jackioh(&["golden", "check", "--file", ENDINGS_FIXTURE]);
    let out = stdout(&output);
    assert!(output.status.success(), "{out}{}", stderr(&output));
    assert!(out.contains("1 of 1 games replayed identically"), "{out}");
    assert!(
        out.contains(&format!("endings fixture: folds to {ENDINGS_HASH}")),
        "{out}"
    );
    let game: Value = serde_json::from_str(fs::read_to_string(ENDINGS_FIXTURE).unwrap().trim()).unwrap();
    assert_eq!(
        game["seed"].as_str(),
        Some(format!("jackioh-fuzz-{ENDINGS_SEED}").as_str())
    );
    let reason = game["end"]["reason"].as_str().unwrap_or_default();
    assert!(CHANNEL_ENDINGS.contains(&reason), "ends on {reason}");
    let steps = game["steps"].as_array().unwrap();
    assert_eq!(steps.last().unwrap()["s"].as_str(), Some(ENDINGS_HASH));
    let sent = |kind: &str| steps.iter().any(|step| step["a"]["type"].as_str() == Some(kind));
    assert!(sent("play"), "the endings record plays no card");
    assert!(
        ["offerDraw", "answerDraw", "emote", "timeout", "setAutoEndTurn"]
            .iter()
            .any(|kind| sent(kind)),
        "the channel sends nothing before the ending"
    );
    let decks = &game["args"]["decks"];
    for deck in [&decks[0], &decks[1]] {
        let deck = deck.as_array().unwrap();
        assert!(
            deck.iter().all(|id| id.as_str().unwrap().starts_with("core-")),
            "{deck:?}"
        );
    }
}

#[test]
fn golden_record_endings_regenerates_the_endings_fixture_byte_for_byte() {
    let dir = scratch("golden", "endings-record");
    let file = dir.join("endings.json");
    let range = format!("{ENDINGS_SEED}..{ENDINGS_SEED}");
    let output = jackioh(&[
        "golden",
        "record",
        "--seeds",
        &range,
        "--endings",
        "--core",
        "--out",
        file.to_str().unwrap(),
    ]);
    assert!(output.status.success(), "{}{}", stdout(&output), stderr(&output));
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        fs::read_to_string(ENDINGS_FIXTURE).unwrap(),
        "regenerate with: cargo jackioh golden record --seeds {range} --endings --core --out crates/tools/tests/fixtures/endings-golden.json"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn golden_record_without_endings_records_the_same_seed_with_no_channel_action() {
    let dir = scratch("golden", "endings-off");
    let file = dir.join("plain.json");
    let range = format!("{ENDINGS_SEED}..{ENDINGS_SEED}");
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
    let game: Value = serde_json::from_str(fs::read_to_string(&file).unwrap().trim()).unwrap();
    let channel = [
        "offerDraw",
        "answerDraw",
        "emote",
        "timeout",
        "setAutoEndTurn",
        "concede",
        "disconnectExpired",
        "ceilingReached",
    ];
    for step in game["steps"].as_array().unwrap() {
        let kind = step["a"]["type"].as_str().unwrap_or_default();
        assert!(!channel.contains(&kind), "a plain record sent {kind}");
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn golden_check_names_the_seed_step_hash_and_action_of_a_doctored_hash_in_the_endings_record() {
    let dir = scratch("golden", "endings-doctor");
    let file = dir.join("endings.jsonl");
    let mut game: Value = serde_json::from_str(fs::read_to_string(ENDINGS_FIXTURE).unwrap().trim()).unwrap();
    let seed = game["seed"].as_str().unwrap().to_string();
    // The last step: the channel's ending, whose hash is the pinned one.
    let last = game["steps"].as_array().unwrap().len() - 1;
    let hash = game["steps"][last]["s"].as_str().unwrap().to_string();
    assert_eq!(hash, ENDINGS_HASH);
    game["steps"][last]["s"] = Value::from("00000000");
    let action = game["steps"][last]["a"].to_string();
    fs::write(&file, serde_json::to_string(&game).unwrap() + "\n").unwrap();

    let output = jackioh(&["golden", "check", "--file", file.to_str().unwrap()]);
    let out = stdout(&output);
    assert_eq!(output.status.code(), Some(1), "{out}{}", stderr(&output));
    let named =
        format!("seed {seed} step {last}: `s` expected 00000000, Rust has {hash}\n    action: {action}\n");
    assert!(out.contains(&named), "{out}");
    assert!(out.contains("1 diverged"), "{out}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn golden_record_duos_seed_regenerates_the_played_duos_fixture_byte_for_byte() {
    let dir = scratch("golden", "duos-played-record");
    let file = dir.join("duos-played.json");
    let output = jackioh(&[
        "golden",
        "record",
        "--duos-seed",
        DUOS_PLAYED_SEED,
        "--out",
        file.to_str().unwrap(),
    ]);
    let out = stdout(&output);
    assert!(output.status.success(), "{out}{}", stderr(&output));
    assert!(out.contains(&format!("folds to {DUOS_PLAYED_HASH}")), "{out}");
    assert!(!out.contains("note:"), "{out}");
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        fs::read_to_string(DUOS_PLAYED_FIXTURE).unwrap(),
        "regenerate with: cargo jackioh golden record --duos-seed {DUOS_PLAYED_SEED} --out crates/tools/tests/fixtures/duos-played-golden.json"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn golden_record_duos_seed_and_endings_conflict_with_the_other_shapes_flags() {
    let dir = scratch("golden", "shape-conflicts");
    let file = dir.join("x.json");
    let out = file.to_str().unwrap();
    for stray in [
        vec!["--duos-seed", "2", "--seeds", "1..1"],
        vec!["--duos-seed", "2", "--duos"],
        vec!["--duos-seed", "2", "--force", "core-001"],
        vec!["--duos-seed", "2", "--core"],
        vec!["--duos-seed", "2", "--radiant"],
        vec!["--duos-seed", "2", "--start", "dealt"],
        vec!["--duos-seed", "2", "--format", "core"],
        vec!["--duos-seed", "2", "--endings"],
        vec!["--duos", "--endings"],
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
    assert!(!file.exists());
    let _ = fs::remove_dir_all(&dir);
}

/// The pinned Jlards record (#10521).
const JLARDS_FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/jlards-golden.json");

#[test]
fn golden_check_file_replays_the_jlards_fixture_identically() {
    let output = jackioh(&["golden", "check", "--file", JLARDS_FIXTURE]);
    let out = stdout(&output);
    assert!(output.status.success(), "{out}{}", stderr(&output));
    assert!(out.contains("1 of 1 games replayed identically"), "{out}");
    assert!(
        out.contains(&format!("jlards fixture: folds to {JLARDS_HASH}")),
        "{out}"
    );
    let game: Value = serde_json::from_str(fs::read_to_string(JLARDS_FIXTURE).unwrap().trim()).unwrap();
    assert!(game["args"]["jlards"].is_object(), "{}", game["args"]);
    assert_eq!(game["args"]["decks"], serde_json::json!([[], []]));
    let steps = game["steps"].as_array().unwrap();
    assert!(
        steps.iter().any(|step| step["a"]["type"].as_str() == Some("buy")),
        "the Jlards record buys no card"
    );
    assert!(!game["end"]["reason"].is_null(), "the Jlards record does not end");
}

/// R10807001: a record written before the levels names none, and folds as the whole mode to the hash it had.
#[test]
fn r10807001_an_old_record_folds_as_level_4() {
    let old = fs::read_to_string(JLARDS_FIXTURE).unwrap();
    assert!(
        !old.contains("complexity"),
        "the fixture is from before the levels"
    );
    let mut game: Value = serde_json::from_str(old.trim()).unwrap();
    let dir = scratch("golden", "jlards-level");
    let file = dir.join("jlards.json");
    let mut folds = |complexity: u8| {
        game["args"]["jlards"]["complexity"] = complexity.into();
        fs::write(&file, format!("{game}\n")).unwrap();
        jackioh(&["golden", "check", "--file", file.to_str().unwrap()])
            .status
            .success()
    };
    assert!(folds(4), "named, level 4 is the game it was");
    assert!(!folds(1), "level 1 is another game");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn golden_record_jlards_seed_regenerates_the_jlards_fixture_byte_for_byte() {
    let dir = scratch("golden", "jlards-record");
    let file = dir.join("jlards.json");
    let output = jackioh(&[
        "golden",
        "record",
        "--jlards-seed",
        JLARDS_SEED,
        "--out",
        file.to_str().unwrap(),
    ]);
    assert!(output.status.success(), "{}{}", stdout(&output), stderr(&output));
    assert!(!stdout(&output).contains("note:"), "{}", stdout(&output));
    let recorded = fs::read_to_string(&file).unwrap();
    assert_eq!(recorded.lines().count(), 1);
    assert_eq!(
        recorded,
        fs::read_to_string(JLARDS_FIXTURE).unwrap(),
        "regenerate with: cargo jackioh golden record --jlards-seed {JLARDS_SEED} --out crates/tools/tests/fixtures/jlards-golden.json"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn golden_check_names_the_seed_step_hash_and_action_of_a_doctored_hash_in_the_jlards_record() {
    let dir = scratch("golden", "doctor-jlards");
    let file = dir.join("jlards.json");
    let mut game: Value = serde_json::from_str(fs::read_to_string(JLARDS_FIXTURE).unwrap().trim()).unwrap();
    let seed = game["seed"].as_str().unwrap().to_string();
    let hash = game["steps"][2]["s"].as_str().unwrap().to_string();
    game["steps"][2]["s"] = Value::from("00000000");
    let action = game["steps"][2]["a"].to_string();
    fs::write(&file, serde_json::to_string(&game).unwrap() + "\n").unwrap();

    let output = jackioh(&["golden", "check", "--file", file.to_str().unwrap()]);
    let out = stdout(&output);
    assert_eq!(output.status.code(), Some(1), "{out}{}", stderr(&output));
    let named = format!("seed {seed} step 2: `s` expected 00000000, Rust has {hash}\n    action: {action}\n");
    assert!(out.contains(&named), "{out}");
    assert!(out.contains("1 diverged"), "{out}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn golden_record_jlards_seed_conflicts_with_the_other_shapes_flags() {
    let dir = scratch("golden", "jlards-conflicts");
    let file = dir.join("x.json");
    let out = file.to_str().unwrap();
    for stray in [
        vec!["--seeds", "1..1"],
        vec!["--duos"],
        vec!["--duos-seed", "2"],
        vec!["--force", "core-001"],
        vec!["--core"],
        vec!["--radiant"],
        vec!["--start", "dealt"],
        vec!["--format", "core"],
        vec!["--endings"],
    ] {
        let mut args = vec!["golden", "record", "--jlards-seed", "2", "--out", out];
        args.extend(stray.iter());
        let output = jackioh(&args);
        assert!(!output.status.success(), "{stray:?}: {}", stdout(&output));
        assert!(
            stderr(&output).contains("cannot be used with"),
            "{stray:?}: {}",
            stderr(&output)
        );
    }
    assert!(!file.exists());
    let _ = fs::remove_dir_all(&dir);
}

/// A pinned Battlegrounds or Assault record (#10819): `check`'s label for it, its file, the flag and value that
/// record it, and the hash it ends on.
struct ModeFixture {
    label: &'static str,
    path: &'static str,
    flag: [&'static str; 2],
    hash: &'static str,
}

const BG: ModeFixture = ModeFixture {
    label: "battlegrounds",
    path: concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/bg-golden.json"),
    flag: ["--bg-seed", BG_SEED],
    hash: BG_HASH,
};

const ASSAULT: ModeFixture = ModeFixture {
    label: "assault",
    path: concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/assault-golden.json"),
    flag: ["--assault-date", ASSAULT_DATE],
    hash: ASSAULT_HASH,
};

fn regenerates_byte_for_byte(fixture: &ModeFixture) {
    let dir = scratch("golden", &format!("{}-record", fixture.label));
    let file = dir.join("record.json");
    let [flag, value] = fixture.flag;
    let output = jackioh(&["golden", "record", flag, value, "--out", file.to_str().unwrap()]);
    let out = stdout(&output);
    assert!(output.status.success(), "{out}{}", stderr(&output));
    assert!(!out.contains("note:"), "{out}");
    let recorded = fs::read_to_string(&file).unwrap();
    assert_eq!(recorded.lines().count(), 1);
    assert_eq!(
        recorded,
        fs::read_to_string(fixture.path).unwrap(),
        "regenerate with: cargo jackioh golden record {flag} {value} --out {}",
        fixture.path
    );
    let _ = fs::remove_dir_all(&dir);
}

fn replays_identically(fixture: &ModeFixture) {
    let output = jackioh(&["golden", "check", "--file", fixture.path]);
    let out = stdout(&output);
    assert!(output.status.success(), "{out}{}", stderr(&output));
    assert!(out.contains("1 of 1 games replayed identically"), "{out}");
    assert!(
        out.contains(&format!("{} fixture: folds to {}", fixture.label, fixture.hash)),
        "{out}"
    );
}

fn names_a_doctored_hash(fixture: &ModeFixture) {
    let dir = scratch("golden", &format!("doctor-{}", fixture.label));
    let file = dir.join("record.json");
    let mut game: Value = serde_json::from_str(fs::read_to_string(fixture.path).unwrap().trim()).unwrap();
    let seed = game["seed"].as_str().unwrap().to_string();
    let hash = game["steps"][2]["s"].as_str().unwrap().to_string();
    game["steps"][2]["s"] = Value::from("00000000");
    let action = game["steps"][2]["a"].to_string();
    fs::write(&file, serde_json::to_string(&game).unwrap() + "\n").unwrap();

    let output = jackioh(&["golden", "check", "--file", file.to_str().unwrap()]);
    let out = stdout(&output);
    assert_eq!(output.status.code(), Some(1), "{out}{}", stderr(&output));
    let named = format!("seed {seed} step 2: `s` expected 00000000, Rust has {hash}\n    action: {action}\n");
    assert!(out.contains(&named), "{out}");
    assert!(out.contains(&format!("{seed}-2-s.json")), "{out}");
    assert!(out.contains("1 diverged"), "{out}");
    assert!(!out.contains("TS side"), "{out}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn golden_record_bg_seed_regenerates_the_bg_fixture_byte_for_byte() {
    regenerates_byte_for_byte(&BG);
}

#[test]
fn golden_record_assault_date_regenerates_the_assault_fixture_byte_for_byte() {
    regenerates_byte_for_byte(&ASSAULT);
}

#[test]
fn golden_check_file_replays_the_bg_fixture_identically() {
    replays_identically(&BG);
}

#[test]
fn golden_check_file_replays_the_assault_fixture_identically() {
    replays_identically(&ASSAULT);
}

#[test]
fn golden_check_names_the_seed_step_hash_and_action_of_a_doctored_hash_in_the_bg_record() {
    names_a_doctored_hash(&BG);
}

#[test]
fn golden_check_names_the_seed_step_hash_and_action_of_a_doctored_hash_in_the_assault_record() {
    names_a_doctored_hash(&ASSAULT);
}

#[test]
fn golden_record_bg_seed_and_assault_date_conflict_with_the_other_shapes_flags() {
    let dir = scratch("golden", "mode-conflicts");
    let file = dir.join("x.json");
    let out = file.to_str().unwrap();
    let others = [
        vec!["--seeds", "1..1"],
        vec!["--duos"],
        vec!["--duos-seed", "2"],
        vec!["--jlards-seed", "2"],
        vec!["--force", "core-001"],
        vec!["--core"],
        vec!["--radiant"],
        vec!["--start", "dealt"],
        vec!["--format", "core"],
        vec!["--endings"],
    ];
    let both = [vec!["--bg-seed", "1", "--assault-date", ASSAULT_DATE]];
    let strays = [BG.flag, ASSAULT.flag]
        .iter()
        .flat_map(|flag| others.iter().map(|other| [flag.to_vec(), other.clone()].concat()))
        .chain(both)
        .collect::<Vec<_>>();
    for stray in strays {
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
    let no_day = jackioh(&["golden", "record", "--assault-date", "2026-13-01", "--out", out]);
    assert!(!no_day.status.success(), "{}", stdout(&no_day));
    assert!(stderr(&no_day).contains("is not a day"), "{}", stderr(&no_day));
    assert!(!file.exists());
    let _ = fs::remove_dir_all(&dir);
}
