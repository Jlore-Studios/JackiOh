//! The failure triage's rotation replays (#8304, #8815): `scripts/failures.py`
//! files a changed card's or Battlegrounds lobby's (#10683) failure under its own
//! `reproduce:` line, and keeps the
//! synthesized replay when a 1v1 bucket or a Duos wave carries no usable one. A signature
//! with more seeds than it keys marks its list cut (#9181), so `scripts/findings.py`
//! clears nothing on it.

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
    triage_with(logs, tag, &[])
}

/// Run the script on these canned logs and return the scratch dir it wrote into and what it
/// printed. It writes no file when it finds no failure.
fn run_triage(logs: &[(&str, &str)], tag: &str, flags: &[&str]) -> (PathBuf, String) {
    let dir = scratch(tag);
    for (name, text) in logs {
        fs::write(dir.join(name), text).expect("write the canned log");
    }
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/failures.py");
    let run = Command::new("python3")
        .arg(&script)
        .arg("--job")
        .arg("t")
        .args(flags)
        .arg("--out")
        .arg(dir.join("failures.json"))
        .arg(&dir)
        .output()
        .expect("python3 must be on PATH: scripts/failures.py needs it");
    assert!(
        run.status.success(),
        "failures.py runs on the canned logs: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    let printed = String::from_utf8_lossy(&run.stdout).into_owned();
    (dir, printed)
}

/// These logs name no failure: the script says so and writes no `failures.json`.
fn files_nothing(log: &str, tag: &str) {
    let (dir, printed) = run_triage(&[("fuzz-plain.log", log)], tag, &[]);
    assert!(printed.contains("no failing test found"), "{log}: {printed}");
    assert!(!dir.join("failures.json").exists(), "{log}");
}

/// [`triage`] with more of the script's flags; `logs` may then be of any kind it reads.
fn triage_with(logs: &[(&str, &str)], tag: &str, flags: &[&str]) -> (serde_json::Value, serde_json::Value) {
    let (dir, _) = run_triage(logs, tag, flags);
    let out = dir.join("failures.json");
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

/// A Jlards wave's report (fuzz.rs `report` with a Jlards start): no forced
/// cards, so no per-bucket `reproduce:` line, and the triage files it as a
/// `jlards wave` failure whose synthesized replay keeps `--jlards`.
const UNFORCED_JLARDS: &str = "fuzz-jlards: 2 of 100 seeds failed (2 distinct failure signature(s), 41s).\n\
Pool: 1279 deck-legal cards, 12 excluded.\n\
\n\
--- signature 1/2 \u{2014} 1 seed(s) ---\n\
  invariant: I7 a unit's health is above its max\n\
  example: seed 12 (turn 9, 311 actions)\n\
  start: jlards\n\
  \"start\": \"jlards\",\n\
  \"endings\": false,\n\
  message: I7: unit u42 has health 9 > max 8\n\
  seeds: 12\n\
--- signature 2/2 \u{2014} 1 seed(s) ---\n\
  replay: the hash differs\n\
  example: seed 13 (turn 3, 50 actions)\n\
  start: jlards\n\
  \"start\": \"jlards\",\n\
  \"endings\": false,\n\
  message: replay hash mismatch at step 50\n\
  seeds: 13\n";

#[test]
fn a_jlards_bucket_files_its_jlards_replay() {
    let (failures, findings) = triage(&[("fuzz-jlards.log", UNFORCED_JLARDS)], "jlards-bucket");
    let text = text_of(&failures);
    assert_eq!(
        replays(text),
        [
            "cargo jackioh fuzz --from 12 --seeds 1 --jlards",
            "cargo jackioh fuzz --from 13 --seeds 1 --jlards",
        ],
        "a Jlards failure replays the Jlards game, not the gate's: {text}"
    );
    assert_eq!(
        keys_of(&findings),
        [
            "fuzz jlards seed 12 (I7)",
            "fuzz jlards seed 13 (replay: the hash differs)",
        ],
        "{text}"
    );

    let reproduce = "cargo jackioh fuzz --from 12 --seeds 1 --jlards";
    let log = format!(
        "fuzz-jlards: 1 of 100 seeds failed (1 distinct failure signature(s), 41s).\n\
         Pool: 1279 deck-legal cards, 12 excluded.\n\
         \n\
         --- signature 1/1 \u{2014} 1 seed(s) ---\n\
           invariant: I7 a unit's health is above its max\n\
           example: seed 12 (turn 9, 311 actions)\n\
           start: jlards\n\
           \"start\": \"jlards\",\n\
           \"endings\": false,\n\
           reproduce: {reproduce}\n\
           message: I7: unit u42 has health 9 > max 8\n\
           seeds: 12\n"
    );
    let (failures, findings) = triage(&[("fuzz-jlards.log", &log)], "jlards-filed");
    assert_eq!(
        replays(text_of(&failures)),
        [reproduce],
        "a filed Jlards reproduce line is kept: {log}"
    );
    assert_eq!(keys_of(&findings), ["fuzz jlards seed 12 (I7)"]);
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

/// `jackioh gate merge`'s lines (gate.rs `report_line`): a short matchup
/// carrying the live full-run suffix, a passing one in gate.rs's pinned shape, one that counts no wins,
/// and the merge's shard-mismatch bail line, which files nothing.
const GATE_MERGE: &str = "[gate ai-vs-greedy] 4 wins and 0 turn-cap draws of 10; 8 wins needed; 0 search panics (12.3s)\n\
[gate ai-vs-greedy] 7 wins and 1 turn-cap draws of 10; 6 wins needed\n\
[gate hard-vs-easy] 4 games, held to clean play alone; no win counts\n\
hard-vs-easy: shard 2 played a run of 8, not 10\n";

#[test]
fn a_short_gate_matchup_files_its_replay_and_key() {
    let (failures, findings) = triage(&[("gate-merge.log", GATE_MERGE)], "short-gate");
    assert_eq!(failures["count"], 1);
    assert_eq!(replays(text_of(&failures)), ["cargo jackioh gate --full"]);
    assert_eq!(keys_of(&findings), ["gate ai-vs-greedy (needs 8 wins)"]);
}

/// The pool probe's report (pool_probe.rs `report`) as the daily log holds it:
/// the probe test's stdout block names two leaning tests and the cards rerun,
/// beside a passing probe test that files nothing.
const PROBE_CARGO: &str = "     Running tests/pool_probe.rs (target/debug/deps/pool_probe-0123abcd)\n\
\n\
running 2 tests\n\
test every_cards_test_passes_with_every_random_pool_rotated ... FAILED\n\
test every_ai_test_passes_with_every_random_pool_rotated ... ok\n\
\n\
failures:\n\
\n\
---- every_cards_test_passes_with_every_random_pool_rotated stdout ----\n\
\n\
thread 'every_cards_test_passes_with_every_random_pool_rotated' panicked at crates/tools/tests/pool_probe.rs:89:5:\n\
the pool probe (every random pool rotated one place, #3117) failed 2 of the cards' tests: each leans on where a roll lands, so the pull request that next adds a card to its pool would fail it (R380):\n  scripts::a::tests::pins_a_roll\n  scripts::c::tests::pins_an_order\nConvert each as crates/engine/src/testkit/pool_probe.rs's header says: a test of a pool's content or order reads it under `with_pool_shift(0, …)`; a test of a roll searches for it with `seed_where` or `cursor_where` (#848) or builds the position directly. One runs alone with `cargo test -p jackioh-cards --features jackioh-engine/pool-probe <name>`.\n\
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace\n\
\n\
\n\
failures:\n\
    every_cards_test_passes_with_every_random_pool_rotated\n\
\n\
test result: FAILED. 1 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s\n";

#[test]
fn a_pool_probe_report_files_one_finding_per_leaning_test() {
    let (failures, findings) = triage(&[("cargo-test.log", PROBE_CARGO)], "pool-probe");
    assert_eq!(failures["count"], 1);
    assert_eq!(
        keys_of(&findings),
        [
            "pool probe, one place: jackioh-cards scripts::a::tests::pins_a_roll",
            "pool probe, one place: jackioh-cards scripts::c::tests::pins_an_order",
        ]
    );
}

/// A changed card's Duos rotation failure as the bare gate prints it (#8815).
fn duos_block(seed: u32, error: &str, reproduced: u32) -> String {
    format!(
        "seed {seed}: {error}\n  setup: plain\n  options: {{}}\n  forced: core-090\n  \
         reproduce: cargo jackioh fuzz --duos --from {reproduced} --seeds 1 --cards core-090\n  \
         seed {seed} A1 deck: core-090, core-003\n"
    )
}

const DUOS_REPLAY: &str = "cargo jackioh fuzz --duos --from 3 --seeds 1 --cards core-090";
const PAIR: &str = concat!(
    "fused pair core-001 + classic-039 (seed \"jackioh-fused-pair-core-001+classic-039\"): play: ",
    "panic: assertion `left == right` failed\n",
    "  left: 1\n",
    " right: 2\n",
    "  reproduce: cargo jackioh fused-pairs --pair core-001+classic-039\n",
);
const PAIR_REPLAY: &str = "cargo jackioh fused-pairs --pair core-001+classic-039";
const ERA: &str = concat!(
    "carried v0.4.5 classic-039: fold: the replay pinned to it folds to hash deadbeef\n",
    "  reproduce: cargo jackioh carried --catalog v0.4.5 --card classic-039\n",
);
const ERA_THROUGH: &str = concat!(
    "carried v0.4.5 core-023 (its era through v0.4.7): step bound: no end\n",
    "  reproduce: cargo jackioh carried --catalog v0.4.5 --card core-023\n",
);
const ERA_REPLAY: &str = "cargo jackioh carried --catalog v0.4.5 --card classic-039";

#[test]
fn a_duos_rotation_failure_in_the_plain_log_files_its_replay() {
    let log = duos_block(3, "at step 4: duel 0: I1 sick attack by c1", 3);
    let (failures, findings) = triage(&[("fuzz-plain.log", &log)], "plain-duos");
    assert_eq!(failures["count"], 1);
    assert_eq!(replays(text_of(&failures)), [DUOS_REPLAY]);
    assert_eq!(keys_of(&findings), ["fuzz duos seed 3 (I1)"]);
}

#[test]
fn a_fused_pair_failure_files_its_replay() {
    let (failures, findings) = triage(&[("fuzz-plain.log", PAIR)], "fused-pair");
    assert_eq!(failures["count"], 1);
    assert_eq!(replays(text_of(&failures)), [PAIR_REPLAY]);
    assert_eq!(keys_of(&findings), ["fuzz fused pair core-001+classic-039"]);
}

#[test]
fn a_carried_era_failure_files_its_replay() {
    let log = format!("{ERA}{ERA_THROUGH}");
    let (failures, findings) = triage(&[("fuzz-plain.log", &log)], "carried-era");
    assert_eq!(failures["count"], 2);
    assert_eq!(
        replays(text_of(&failures)),
        [
            ERA_REPLAY,
            "cargo jackioh carried --catalog v0.4.5 --card core-023",
        ]
    );
    assert_eq!(
        keys_of(&findings),
        ["fuzz carried v0.4.5 classic-039", "fuzz carried v0.4.5 core-023",]
    );
}

#[test]
fn every_changed_card_failure_is_filed_with_its_own_replay() {
    let plain = "cargo jackioh fuzz --from 3 --seeds 1 --cards core-090";
    let handicapped = "cargo jackioh fuzz --from 9 --seeds 1 --handicap --cards core-090";
    let log = [
        bucket("M4 fuzz gate", 3, "  invariant: I1", "I1 sick attack", plain),
        duos_block(3, "at step 4: duel 0: I1 sick attack by c1", 3),
        PAIR.to_string(),
        ERA.to_string(),
    ]
    .concat();
    let (failures, findings) = triage(&[("fuzz-plain.log", &log)], "every-changed");
    assert_eq!(failures["count"], 4);
    assert_eq!(
        replays(text_of(&failures)),
        [plain, DUOS_REPLAY, PAIR_REPLAY, ERA_REPLAY]
    );
    assert_eq!(
        keys_of(&findings),
        [
            "fuzz plain seed 3 (I1)",
            "fuzz duos seed 3 (I1)",
            "fuzz fused pair core-001+classic-039",
            "fuzz carried v0.4.5 classic-039",
        ]
    );

    // The handicap rotation prints after the Duos one: its header ends that block and names the wave.
    let log = [
        duos_block(3, "growth: too big", 3),
        bucket("fuzz-handicap", 9, "  invariant: I7", "I7 health", handicapped),
    ]
    .concat();
    let (failures, findings) = triage(&[("fuzz-plain.log", &log)], "duos-then-handicap");
    assert_eq!(replays(text_of(&failures)), [DUOS_REPLAY, handicapped]);
    assert_eq!(
        keys_of(&findings),
        ["fuzz duos seed 3", "fuzz handicap seed 9 (I7)"]
    );
}

#[test]
fn a_duos_key_names_its_invariant() {
    for (error, key) in [
        ("at step 4: duel 0: I1 sick attack", "fuzz duos seed 77 (I1)"),
        (
            "at step 4: duel 1 (seat B1): I9 wrong mana",
            "fuzz duos seed 77 (I9)",
        ),
        ("at step 0: I6 duos leak: it quotes I9", "fuzz duos seed 77 (I6)"),
        ("checkpoint: I1 moved", "fuzz duos seed 77"),
    ] {
        let log = duos_block(77, error, 77);
        for name in ["fuzz-plain.log", "fuzz-duos.log"] {
            let (_, findings) = triage(&[(name, &log)], "duos-key");
            assert_eq!(keys_of(&findings), [key], "{name}: {error}");
        }
    }
}

#[test]
fn a_line_without_its_own_command_is_no_failure() {
    let real = bucket(
        "M4 fuzz gate",
        5,
        "  invariant: I7",
        "I7 health\nseed 9: a message line\nfused pair a + b (seed x): y: z",
        "cargo jackioh fuzz --duos --from 5 --seeds 1 --cards core-090",
    );
    let others = [
        duos_block(3, "at step 4: I1", 30),
        "fused pair core-001 + core-002 (seed x): play: boom\n  reproduce: rm -rf /\n".to_string(),
        "carried v0.4.5 core-023: fold: boom\n".to_string(),
    ]
    .concat();
    let log = format!("{real}{others}");
    let (failures, findings) = triage(&[("fuzz-plain.log", &log)], "no-command");
    assert_eq!(failures["count"], 1);
    assert_eq!(
        replays(text_of(&failures)),
        ["cargo jackioh fuzz --from 5 --seeds 1"]
    );
    assert_eq!(keys_of(&findings), ["fuzz plain seed 5 (I7)"]);
}

/// The `seeds:` line's list of these seeds (fuzz.rs `report`).
fn listed(seeds: impl IntoIterator<Item = u32>) -> String {
    seeds
        .into_iter()
        .map(|seed| seed.to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

/// A plain wave's report with one signature for each `(invariant, seeds)`, the seeds as its
/// `seeds:` line lists them.
fn seeds_log(signatures: &[(&str, &str)]) -> String {
    let mut log =
        "M4 fuzz gate: 13 of 5000 seeds failed (1 distinct failure signature(s), 410s).\n".to_string();
    for (invariant, seeds) in signatures {
        log += &format!(
            "--- signature 1/1 \u{2014} 1 seed(s) ---\n  invariant: {invariant}\n  \
             message: {invariant}: broken\n  seeds: {seeds}\n"
        );
    }
    log
}

#[test]
fn a_signature_past_twelve_seeds_counts_the_ones_with_no_key() {
    let (thirteen, twelve) = (listed(1..=13), listed(1..=12));
    for (signatures, keys, more) in [
        (vec![("I21", thirteen.as_str())], 12, 1),
        (vec![("I21", twelve.as_str())], 12, 0),
        (vec![("I21", thirteen.as_str()), ("I7", thirteen.as_str())], 24, 2),
    ] {
        let log = seeds_log(&signatures);
        let (_, findings) = triage(&[("fuzz-plain.log", &log)], "past-twelve");
        assert_eq!(keys_of(&findings).len(), keys, "{log}");
        assert_eq!(findings["more"], more, "{log}");
    }
}

#[test]
fn a_signature_the_report_itself_cut_counts_its_total() {
    let seeds = format!("{}, \u{2026} (45 total)", listed(1..=40));
    let log = seeds_log(&[("I21", &seeds)]);
    let (failures, findings) = triage(&[("fuzz-plain.log", &log)], "report-cut");
    assert_eq!(keys_of(&findings).len(), 12);
    assert_eq!(findings["more"], 33);
    let text = text_of(&failures);
    assert!(
        text.contains("(40 listed)"),
        "the report's tail is no seed: {text}"
    );
}

/// Run `scripts/findings.py update` on one run whose only job, `t`, failed and left `findings`, with
/// `body` as the report issue's, and return what it wrote.
fn update(dir: &Path, run: u32, findings: &serde_json::Value, body: &str) -> serde_json::Value {
    update_from("failures/failures-t", dir, run, findings, body)
}

/// `update`, with `t`'s artifact extracted at `artifact` under the run's folder.
fn update_from(
    artifact: &str,
    dir: &Path,
    run: u32,
    findings: &serde_json::Value,
    body: &str,
) -> serde_json::Value {
    let dir = dir.join(format!("run{run}"));
    let artifact = dir.join(artifact);
    fs::create_dir_all(&artifact).expect("the run's artifact folder");
    fs::write(artifact.join("findings.json"), findings.to_string()).expect("write findings.json");
    for (name, text) in [("jobs", "failure\tt\n"), ("failed", "t\n"), ("body", body)] {
        fs::write(dir.join(name), text).expect("write findings.py's input");
    }
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/findings.py");
    let out = dir.join("out.json");
    let done = Command::new("python3")
        .arg(&script)
        .arg("update")
        .arg("--body")
        .arg(dir.join("body"))
        .arg("--failures")
        .arg(dir.join("failures"))
        .arg("--jobs")
        .arg(dir.join("jobs"))
        .arg("--failed")
        .arg(dir.join("failed"))
        .args(["--run-id", &run.to_string()])
        .args(["--date", &format!("2026-12-{run:02}")])
        .args(["--runs-url", "https://example.invalid/runs"])
        .arg("--out")
        .arg(&out)
        .output()
        .expect("python3 must be on PATH: scripts/findings.py needs it");
    assert!(
        done.status.success(),
        "findings.py updates the table: {}",
        String::from_utf8_lossy(&done.stderr)
    );
    serde_json::from_slice(&fs::read(&out).expect("--out is written")).expect("--out parses")
}

#[test]
fn a_seed_past_the_twelfth_stays_in_the_table_until_it_stops() {
    const KEY: &str = "fuzz plain seed 500 (I21)";
    let dir = scratch("kept-table");
    let alone = listed([500]);
    let cut = listed((1..=12).chain([500]));
    let whole = listed(1..=12);
    // Seed 500 fails alone, then as the thirteenth of its signature, then stops.
    let runs = [&alone, &cut, &cut, &cut, &cut, &whole, &whole, &whole];
    let mut body = String::new();
    for (run, seeds) in (1u32..).zip(runs) {
        let log = seeds_log(&[("I21", seeds)]);
        let (_, findings) = triage(&[("fuzz-plain.log", &log)], "kept-run");
        let after = update(&dir, run, &findings, &body);
        body = after["section"].as_str().expect("a section").to_string();
        // The three whole lists without it are runs 6 to 8: the cut ones count for nothing.
        let stops = run == 8;
        let cleared: &[&str] = if stops { &[KEY] } else { &[] };
        assert_eq!(after["cleared"], serde_json::json!(cleared), "run {run}");
        assert_eq!(body.contains(KEY), !stops, "run {run}: {body}");
    }
}

/// #9657: actions/download-artifact puts a run's only artifact straight into `--failures`, with no folder of
/// its own, and the table still names the job's seed.
#[test]
fn a_lone_failed_jobs_findings_are_read_without_an_artifact_folder() {
    const KEY: &str = "fuzz handicap seed 15724 (I32)";
    let log = bucket(
        "fuzz-handicap",
        15724,
        "  invariant: I32 heroic spelled drift",
        "I32 heroic spelled drift: c110 is not spelled",
        "cargo jackioh fuzz --from 15724 --seeds 1 --handicap",
    );
    let (_, findings) = triage(&[("fuzz-handicap.log", &log)], "lone-artifact");
    assert_eq!(keys_of(&findings), [KEY]);
    let after = update_from("failures", &scratch("lone-table"), 1, &findings, "");
    assert_eq!(after["new"], serde_json::json!([KEY]));
    let section = after["section"].as_str().expect("a section");
    assert!(section.contains(KEY), "{section}");
    assert!(!section.contains("job t"), "{section}");
}

/// The end of `deckable.cy.tsx` and the start of `dungeon-tiles.cy.tsx`, as super run 52215491811's
/// `e2e component (3/4)` printed them (#9791).
fn stopped_in_dungeon_tiles() -> String {
    let row = |text: &str| format!("  \u{2502} {text:<94} \u{2502}\n");
    let rows: String = [
        "Tests:        2",
        "Passing:      2",
        "Failing:      0",
        "Pending:      0",
        "Skipped:      0",
        "Screenshots:  0",
        "Video:        false",
        "Duration:     0 seconds",
        "Spec Ran:     deckable.cy.tsx",
    ]
    .map(row)
    .concat();
    format!(
        "  Running:  deckable.cy.tsx    (12 of 31)\n\n  (Results)\n\n{rows}  \u{2514}{}\u{2518}\n\n\n{}\n\n  \
         Running:  dungeon-tiles.cy.tsx    (13 of 31)\n\n\n  #9338 the dungeon's shop and campfire on a phone\n",
        "\u{2500}".repeat(96),
        "\u{2500}".repeat(100),
    )
}

#[test]
fn a_job_out_of_time_shows_the_newest_lines_of_its_log() {
    let (failures, _) = triage_with(
        &[("cypress-component.log", &stopped_in_dungeon_tiles())],
        "out-of-time",
        &["--component", "--status", "cancelled"],
    );
    let text = text_of(&failures);
    assert!(
        text.contains("Running:  dungeon-tiles.cy.tsx"),
        "the spec it was in: {text}"
    );
    assert!(
        text.ends_with("#9338 the dungeon's shop and campfire on a phone"),
        "the last line it printed: {text}"
    );
}

#[test]
fn a_killed_page_is_a_finding_that_names_its_spec() {
    let crash = "We detected that the Chrome for Testing Renderer process just crashed.\n\n\
                 We have failed the current spec but will continue running the next spec.\n";
    let stall = "[e2e] stalled: dungeon-tiles.cy.tsx did not end within 300 s; killing its page \
                 (CPU over 1 s: renderer 4242 used 0.06 s)";
    let next = "  Running:  friends-screen.cy.tsx    (14 of 31)\n\n  1 passing (1s)\n";
    let stopped = stopped_in_dungeon_tiles();
    for (tag, log, what) in [
        (
            "killed-page",
            format!("{stopped}{stall}\n\n{crash}{next}"),
            "the page never returned and was killed",
        ),
        (
            "crashed-page",
            format!("{stopped}\n{crash}{next}"),
            "the page or the browser crashed",
        ),
    ] {
        let (failures, findings) = triage_with(
            &[("cypress-component.log", &log)],
            tag,
            &["--component", "--status", "failure"],
        );
        let text = text_of(&failures);
        assert_eq!(failures["count"], 1, "one finding: {text}");
        assert!(
            text.starts_with(&format!("dungeon-tiles.cy.tsx: {what}")),
            "{text}"
        );
        assert!(
            text.contains("#9338 the dungeon's shop and campfire on a phone"),
            "where it was: {text}"
        );
        assert_eq!(
            text.contains("renderer 4242 used 0.06 s"),
            tag == "killed-page",
            "{text}"
        );
        assert!(
            text.contains(
                "replay: pnpm --dir e2e exec cypress run --component --browser chrome \
                 --spec 'cypress/**/dungeon-tiles.cy.tsx'"
            ),
            "{text}"
        );
        assert_eq!(keys_of(&findings), [format!("spec dungeon-tiles.cy.tsx: {what}")]);
    }
}

/// The command a changed Battlegrounds lobby prints (fuzz.rs `bg_lobby_args`).
fn bg_command(lobby: u32) -> String {
    format!(
        "cargo jackioh battlegrounds fuzz --seed changed-bg --from {lobby} --seeds 1 --augments bg-aug-stimmycheck"
    )
}

/// A failed lobby as the rotation prints it: the fault under the lobby's seed, then its command.
fn bg_block(lobby: u32, fault: &str) -> String {
    format!(
        "changed-bg-{lobby}: {fault}\n  reproduce: {}\n",
        bg_command(lobby)
    )
}

const BG_FAULT: &str = "round 3, EndPhase refused: no such augment";
const BG_PASSED: &str =
    "changed battlegrounds passed over: bg-no-such-piece (unknown to Battlegrounds content)";

#[test]
fn a_battlegrounds_rotation_failure_files_its_replay() {
    let log = format!(
        "changed battlegrounds: 1 forced (1 a lobby) over seeds 1..2: bg-aug-stimmycheck\n\
         {}Error: the changed Battlegrounds rotation: 1 of 2 lobbies failed\n",
        bg_block(1, BG_FAULT)
    );
    for (log, tag) in [
        (log, "bg-refused"),
        (bg_block(1, "its log folds to another state"), "bg-fold"),
    ] {
        let (failures, findings) = triage(&[("fuzz-plain.log", &log)], tag);
        assert_eq!(failures["count"], 1, "{log}");
        assert_eq!(replays(text_of(&failures)), [bg_command(1)]);
        assert_eq!(keys_of(&findings), ["fuzz battlegrounds lobby 1"]);
    }
}

#[test]
fn each_failed_lobby_files_its_own_replay() {
    let log = format!(
        "{UNFORCED_JLARDS}{}{}{BG_PASSED}\n",
        bg_block(1, BG_FAULT),
        bg_block(10, "no end after 9 steps, in round 40")
    );
    let (failures, findings) = triage(&[("fuzz-plain.log", &log)], "bg-lobbies");
    let text = text_of(&failures);
    assert_eq!(failures["count"], 4, "{text}");
    assert_eq!(replays(text)[2..], [bg_command(1), bg_command(10)]);
    assert_eq!(
        keys_of(&findings)[2..],
        ["fuzz battlegrounds lobby 1", "fuzz battlegrounds lobby 10"]
    );
    assert_eq!(text.matches("bg-no-such-piece").count(), 1, "{text}");
    let last = text
        .split("battlegrounds rotation, lobby 10")
        .nth(1)
        .expect("lobby 10 is filed");
    assert!(last.contains(BG_PASSED), "{text}");
}

#[test]
fn a_lobby_without_its_own_command_is_no_failure() {
    for (command, tag) in [
        (bg_command(10), "bg-other-lobby"),
        ("rm -rf /".to_string(), "bg-not-ours"),
    ] {
        files_nothing(
            &format!("changed-bg-1: {BG_FAULT}\n  reproduce: {command}\n"),
            tag,
        );
    }
}

#[test]
fn a_clean_battlegrounds_rotation_files_nothing() {
    files_nothing(
        &format!(
            "changed battlegrounds: 1 forced (1 a lobby) over seeds 1..2: bg-aug-stimmycheck\n{BG_PASSED}\n"
        ),
        "bg-clean",
    );
}
