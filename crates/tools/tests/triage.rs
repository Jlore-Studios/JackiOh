//! The failure triage's rotation replays (#8304): `scripts/failures.py` files a
//! forced rotation bucket's own `reproduce:` line as the failure's replay, and
//! keeps the synthesized replay when the bucket carries no usable line.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// A scratch dir for one test's canned logs, removed first when a previous run
/// left it behind. (`support::scratch` would do, but including `support.rs`
/// here trips `dead_code` under `-D warnings` for every helper this file does
/// not use, and an `#[allow]` to quiet it is not an option.)
fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("jackioh-triage-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a scratch dir");
    dir
}

/// Run `scripts/failures.py` on these canned logs (`name: text`, every one a
/// `fuzz-*.log` the collector reads) and return `failures.json` and
/// `findings.json` as parsed JSON.
fn triage(logs: &[(&str, &str)], tag: &str) -> (serde_json::Value, serde_json::Value) {
    let dir = scratch(tag);
    for (name, text) in logs {
        fs::write(dir.join(name), text).expect("write the canned log");
    }
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/failures.py");
    let out = dir.join("failures.json");
    let run = Command::new("python3")
        .arg(&script)
        .arg("--job")
        .arg("t")
        .arg("--out")
        .arg(&out)
        .arg(&dir)
        .output()
        .expect("python3 must be on PATH: scripts/failures.py needs it");
    assert!(
        run.status.success(),
        "failures.py runs on the canned logs: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    let raw = fs::read(&out).expect("failures.json is written");
    assert!(
        raw.len() <= 4096,
        "a forced rotation's longer replay still fits the 4 KB file: {}",
        raw.len()
    );
    let failures: serde_json::Value = serde_json::from_slice(&raw).expect("failures.json parses");
    let findings: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(dir.join("findings.json")).expect("findings.json is written"),
    )
    .expect("findings.json parses");
    (failures, findings)
}

fn text_of(failures: &serde_json::Value) -> &str {
    failures["text"].as_str().expect("failures.json carries text")
}

/// Every `replay:` line of the failures block that names a command: the block's
/// `detail` can hold a signature that starts with `replay:` (the hash-mismatch
/// bucket below), so only command lines count, and each failure carries exactly
/// one, in order.
fn replays(text: &str) -> Vec<&str> {
    text.lines()
        .filter_map(|line| line.strip_prefix("  replay: "))
        .filter(|replay| replay.starts_with("cargo "))
        .collect()
}

fn keys_of(findings: &serde_json::Value) -> Vec<&str> {
    findings["keys"]
        .as_array()
        .expect("findings.json carries keys")
        .iter()
        .map(|key| key.as_str().expect("every key is a string"))
        .collect()
}

/// Twelve forced cards, as a changed rotation's bucket lists for one seed.
const FORCED: &str = "core-001,core-002,core-003,core-004,core-005,core-006,core-007,core-008,core-009,core-010,core-011,core-012";
const FORCED_SPACED: &str = "core-001, core-002, core-003, core-004, core-005, core-006, core-007, core-008, core-009, core-010, core-011, core-012";

/// A 1v1 gate-shaped bucket (fuzz.rs `report`), with this header, seed and
/// `reproduce:` line.
fn bucket(header: &str, seed: u32, signature: &str, message: &str, reproduce: &str) -> String {
    format!(
        "{header}: 1 of 5000 seeds failed (1 distinct failure signature(s), 410s).\n\
         Pool: 1279 deck-legal cards, 12 excluded.\n\
         \n\
         --- signature 1/1 \u{2014} 1 seed(s) ---\n\
         {signature}\n\
           example: seed {seed} (turn 9, 311 actions)\n\
           start: plain\n\
           \"start\": \"plain\",\n\
           \"endings\": false,\n\
           forced: {FORCED_SPACED}\n\
           reproduce: {reproduce}\n\
           message: {message}\n\
           seeds: {seed}\n"
    )
}

#[test]
fn a_forced_rotation_bucket_files_its_reproduce_line() {
    let reproduce = format!("cargo jackioh fuzz --from 1207 --seeds 1 --cards {FORCED}");
    let log = bucket(
        "M4 fuzz gate",
        1207,
        "  invariant: I7 a unit's health is above its max",
        "I7: unit u42 has health 9 > max 8",
        &reproduce,
    );
    let (failures, findings) = triage(&[("fuzz-plain.log", &log)], "forced-rotation");
    let text = text_of(&failures);
    assert_eq!(
        replays(text),
        [reproduce.as_str()],
        "the replay is the printed line, not the synthesized one: {text}"
    );
    assert!(
        text.contains("--cards core-001,core-002"),
        "the replay forces the changed cards: {text}"
    );
    assert_eq!(keys_of(&findings), ["fuzz plain seed 1207 (I7)"]);
}

#[test]
fn a_radiant_rotation_bucket_files_its_radiant_reproduce_line() {
    let reproduce = format!("cargo jackioh fuzz --from 1207 --seeds 1 --cards {FORCED} --radiant");
    let log = bucket(
        "M4 fuzz gate",
        1207,
        "  invariant: I7 a unit's health is above its max",
        "I7: unit u42 has health 9 > max 8",
        &reproduce,
    );
    let (failures, findings) = triage(&[("fuzz-plain.log", &log)], "radiant-rotation");
    let text = text_of(&failures);
    assert_eq!(
        replays(text),
        [reproduce.as_str()],
        "the replay keeps --radiant: {text}"
    );
    assert_eq!(keys_of(&findings), ["fuzz plain seed 1207 (I7)"]);

    let handicapped = "cargo jackioh fuzz --from 2222 --seeds 1 --handicap --cards core-090,core-101";
    let log = bucket(
        "fuzz-handicap",
        2222,
        "  invariant: I11 a token in the graveyard",
        "I11: token t9 in p1's graveyard",
        handicapped,
    );
    let (failures, findings) = triage(&[("fuzz-handicap.log", &log)], "radiant-handicap");
    let text = text_of(&failures);
    assert_eq!(
        replays(text),
        [handicapped],
        "the handicapped replay keeps --handicap --cards: {text}"
    );
    assert_eq!(keys_of(&findings), ["fuzz handicap seed 2222 (I11)"]);
}

#[test]
fn a_forced_duos_report_files_its_reproduce_line() {
    let reproduce = "cargo jackioh fuzz --duos --from 77 --seeds 1 --cards core-090,core-101";
    let log = format!(
        "Duos wave: 500 seeds from 1, 499 passed\n\
         seed 77: the pool went negative at step 12\n\
           setup: plain\n\
           options: {{}}\n\
           forced: core-090, core-101\n\
           reproduce: {reproduce}\n\
           seed 77 p0 deck: core-090, core-101, core-003\n\
           seed 77 p1 deck: core-090, core-004, core-005\n"
    );
    let (failures, findings) = triage(&[("fuzz-duos.log", &log)], "forced-duos");
    let text = text_of(&failures);
    assert_eq!(
        replays(text),
        [reproduce],
        "the replay is the printed line, not the synthesized one: {text}"
    );
    assert_eq!(keys_of(&findings), ["fuzz duos seed 77"]);
}

/// `jackioh fuzz`'s report of a failed plain wave and a failed handicapped one
/// (fuzz.rs `report`), copied from `bot/tests/test_failures.py`'s `FUZZ`, which
/// this change leaves alone.
const UNFORCED: &str = "M4 fuzz gate: 3 of 5000 seeds failed (2 distinct failure signature(s), 410s).\n\
Pool: 1279 deck-legal cards, 12 excluded.\n\
\n\
--- signature 1/2 \u{2014} 2 seed(s) ---\n\
  invariant: I7 a unit's health is above its max\n\
  example: seed 1207 (turn 9, 311 actions)\n\
  start: plain\n\
  \"start\": \"plain\",\n\
  \"endings\": false,\n\
  message: I7: unit u42 has health 9 > max 8\n\
  seeds: 1207, 3311\n\
--- signature 2/2 \u{2014} 1 seed(s) ---\n\
  replay: the hash differs\n\
  example: seed 4100 (turn 3, 50 actions)\n\
  message: replay hash mismatch at step 50\n\
  seeds: 4100\n\
fuzz-handicap: 1 of 5000 seeds failed (1 distinct failure signature(s), 400s).\n\
\n\
--- signature 1/1 \u{2014} 1 seed(s) ---\n\
  invariant: I11 a token in the graveyard\n\
  example: seed 2222 (veteran p1, turn 4, 90 actions)\n\
  message: I11: token t9 in p1's graveyard\n\
  seeds: 2222\n";

/// `jackioh fuzz --duos`'s failure lines (duos_fuzz.rs `failure_report`),
/// copied from `bot/tests/test_failures.py`'s `DUOS`.
const UNFORCED_DUOS: &str = "Duos wave: 500 seeds from 1, 499 passed\n\
seed 77: the pool went negative at step 12\n\
  setup: plain\n\
  options: {}\n";

#[test]
fn unforced_logs_keep_the_synthesized_replays() {
    let (failures, _) = triage(
        &[("fuzz-plain.log", UNFORCED), ("fuzz-duos.log", UNFORCED_DUOS)],
        "unforced",
    );
    let text = text_of(&failures);
    assert_eq!(
        replays(text),
        [
            "cargo jackioh fuzz --duos --from 77 --seeds 1",
            "cargo jackioh fuzz --from 1207 --seeds 1",
            "cargo jackioh fuzz --from 4100 --seeds 1",
            "cargo jackioh fuzz --from 2222 --seeds 1 --handicap",
        ],
        "today's synthesized replays are unchanged: {text}"
    );

    let log = "M4 fuzz gate: 2 of 5000 seeds failed (2 distinct failure signature(s), 410s).\n\
        Pool: 1279 deck-legal cards, 12 excluded.\n\
        \n\
        --- signature 1/2 \u{2014} 1 seed(s) ---\n\
          invariant: I7 a unit's health is above its max\n\
          example: seed 5150 (turn 9, 311 actions)\n\
          start: plain\n\
          \"start\": \"plain\",\n\
          \"endings\": false,\n\
          forced: core-090\n\
          reproduce: cargo jackioh fuzz --from 9999 --seeds 1 --cards core-090\n\
          message: I7: unit u42 has health 9 > max 8\n\
          seeds: 5150\n\
        --- signature 2/2 \u{2014} 1 seed(s) ---\n\
          replay: the hash differs\n\
          example: seed 5151 (turn 3, 50 actions)\n\
          reproduce: shuffle harder and try again\n\
          message: replay hash mismatch at step 50\n\
          seeds: 5151\n";
    let (failures, _) = triage(&[("fuzz-plain.log", log)], "unforced-fallback");
    let text = text_of(&failures);
    assert_eq!(
        replays(text),
        [
            "cargo jackioh fuzz --from 5150 --seeds 1",
            "cargo jackioh fuzz --from 5151 --seeds 1",
        ],
        "an unusable line falls back to the synthesized replay: {text}"
    );
    assert!(
        !text.contains("--cards"),
        "no fallback replay forces cards: {text}"
    );
}

#[test]
fn rotation_findings_keys_are_the_same_as_before() {
    let (failures, findings) = triage(
        &[("fuzz-plain.log", UNFORCED), ("fuzz-duos.log", UNFORCED_DUOS)],
        "rotation-keys",
    );
    assert_eq!(failures["count"], 4);
    assert_eq!(
        keys_of(&findings),
        [
            "fuzz duos seed 77",
            "fuzz plain seed 1207 (I7)",
            "fuzz plain seed 3311 (I7)",
            "fuzz plain seed 4100 (replay: the hash differs)",
            "fuzz handicap seed 2222 (I11)",
        ]
    );
}
