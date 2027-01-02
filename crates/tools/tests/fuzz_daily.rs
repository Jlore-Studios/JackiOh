//! `jackioh fuzz --daily` on the built binary (#7507): the eight plan lines `super.yml` reads, the failure when `minutes` is too small (R6079000) and `--week` (R9227000); no game is played.

#[path = "support.rs"]
pub mod support;

use support::{jackioh, stderr, stdout};

#[test]
fn fuzz_daily_prints_the_eight_plan_lines_and_plays_nothing() {
    let output = jackioh(&["fuzz", "--daily", "1/1", "--minutes", "1000000"]);
    let out = stdout(&output);
    let err = stderr(&output);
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
    let names = [
        "from",
        "seeds",
        "duos_from",
        "duos_seeds",
        "jlards_from",
        "jlards_seeds",
        "bg_from",
        "bg_seeds",
    ];
    assert_eq!(lines.len(), names.len(), "not exactly eight lines:\n{out:?}");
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
    // Shard 1 of 1 starts at seed 1 and plays every seed of each wave.
    assert_eq!(values[0], 1, "`from` of shard 1/1:\n{out}");
    assert!(values[1] >= 1, "`seeds` is zero:\n{out}");
    assert_eq!(values[2], 1, "`duos_from` of shard 1/1:\n{out}");
    assert!(values[3] >= 1, "`duos_seeds` is zero:\n{out}");
    assert_eq!(values[4], 1, "`jlards_from` of shard 1/1:\n{out}");
    assert!(values[5] >= 1, "`jlards_seeds` is zero:\n{out}");
    assert_eq!(values[6], 1, "`bg_from` of shard 1/1:\n{out}");
    assert!(values[7] >= 1, "`bg_seeds` is zero:\n{out}");
}

#[test]
fn fuzz_daily_too_few_minutes_fails_naming_the_shards_or_minutes() {
    let output = jackioh(&["fuzz", "--daily", "1/4", "--minutes", "1"]);
    let out = stdout(&output);
    let err = stderr(&output);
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

#[test]
fn r9227000_week_prints_that_weeks_plan() {
    let plan = |week: &str| {
        let output = jackioh(&["fuzz", "--daily", "2/7", "--minutes", "1000000", "--week", week]);
        assert!(output.status.success(), "week {week}: {}", stderr(&output));
        assert!(stderr(&output).is_empty(), "week {week}: {}", stderr(&output));
        let out = stdout(&output);
        let lines: Vec<String> = out.lines().map(String::from).collect();
        <[String; 8]>::try_from(lines).unwrap_or_else(|_| panic!("not exactly eight lines:\n{out}"))
    };
    let [third, fourth] = [plan("3"), plan("4")];
    assert_eq!(plan("3"), third);
    for (at, moves) in [true, false].into_iter().cycle().take(8).enumerate() {
        assert_eq!(third[at] != fourth[at], moves, "{third:?} {fourth:?}");
    }
    let alone = jackioh(&["fuzz", "--week", "3"]);
    assert_eq!(alone.status.code(), Some(2), "{}", stderr(&alone));
    assert!(stderr(&alone).contains("--daily"), "{}", stderr(&alone));
}
