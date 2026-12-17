//! `jackioh fuzz --daily` on the built binary (#7507): the four plan lines `super.yml` reads, and the failure when `minutes` is too small (R6079000); no game is played.

use std::process::Command;

#[path = "support.rs"]
pub mod support;

use support::BIN;

#[test]
fn fuzz_daily_prints_the_four_plan_lines_and_plays_nothing() {
    let output = Command::new(BIN)
        .args(["fuzz", "--daily", "1/1", "--minutes", "1000000"])
        .output()
        .expect("jackioh runs");
    let out = String::from_utf8_lossy(&output.stdout).into_owned();
    let err = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(
        output.status.success(),
        "exit {:?}:\n{out}{err}",
        output.status.code()
    );
    assert!(err.is_empty(), "stderr is not empty:\n{err}");
    let body = out
        .strip_suffix('\n')
        .unwrap_or_else(|| panic!("stdout does not end in a newline:\n{out:?}"));
    let lines: Vec<&str> = body.split('\n').collect();
    let names = ["from", "seeds", "duos_from", "duos_seeds"];
    assert_eq!(lines.len(), names.len(), "not exactly four lines:\n{out:?}");
    let values: Vec<u32> = lines
        .iter()
        .zip(names)
        .map(|(line, name)| {
            let value = line
                .strip_prefix(name)
                .and_then(|rest| rest.strip_prefix('='))
                .unwrap_or_else(|| panic!("line {line:?} is not `{name}=<integer>`:\n{out:?}"));
            assert!(
                !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit()),
                "`{name}` is not a non-negative integer: {value:?}"
            );
            value
                .parse()
                .unwrap_or_else(|e| panic!("`{name}` {value:?}: {e}"))
        })
        .collect();
    // Shard 1 of 1 starts at seed 1 and plays every seed of both waves.
    assert_eq!(values[0], 1, "`from` of shard 1/1:\n{out}");
    assert!(values[1] >= 1, "`seeds` is zero:\n{out}");
    assert_eq!(values[2], 1, "`duos_from` of shard 1/1:\n{out}");
    assert!(values[3] >= 1, "`duos_seeds` is zero:\n{out}");
}

#[test]
fn fuzz_daily_too_few_minutes_fails_naming_the_shards_or_minutes() {
    let output = Command::new(BIN)
        .args(["fuzz", "--daily", "1/4", "--minutes", "1"])
        .output()
        .expect("jackioh runs");
    let out = String::from_utf8_lossy(&output.stdout).into_owned();
    let err = String::from_utf8_lossy(&output.stderr).into_owned();
    // Exit 1 is the tool's own error; a clap parse error would be 2.
    assert_eq!(output.status.code(), Some(1), "{out}{err}");
    assert!(out.is_empty(), "stdout is not empty:\n{out}");
    assert!(err.contains("of 4 shards would play"), "{err}");
    assert!(
        err.contains("Raise `fuzz` under [shards] in scripts/super-limits.toml"),
        "{err}"
    );
    assert!(
        err.contains("shards fit") || err.contains("raise its `minutes`"),
        "the message names neither the fitting shard count nor `minutes`:\n{err}"
    );
}
