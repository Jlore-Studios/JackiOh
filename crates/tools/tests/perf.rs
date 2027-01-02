//! `perf` on the built `jackioh` (#3429): once per pull request, so the harness keeps working and the work
//! budget, which needs no clock, is held (#4196), and daily with every median held to the test profile's
//! budgets.

use std::fs;
use std::io::Write as _;

use serde_json::Value;

use jackioh_engine::testkit::golden::HOTSEAT;

#[path = "support.rs"]
pub mod support;

use support::{jackioh, stderr, stdout};
/// The pinned games' records (#4924).
const PERF_CORPUS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/perf-corpus");

const MEASURES: [&str; 12] = [
    "reduce",
    "view_for",
    "combat_forecast",
    "legal_actions",
    "hash_state",
    "fold",
    "duos_reduce",
    "duos_view_for",
    "duos_combat_forecast",
    "duos_legal_actions",
    "duos_fold",
    "view_for bytes",
];

fn pinned_records() -> (Vec<(String, Value)>, Vec<String>) {
    let mut names: Vec<String> = fs::read_dir(PERF_CORPUS)
        .expect("perf-corpus/ reads")
        .map(|entry| {
            entry
                .expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .filter(|name| name.ends_with(".json"))
        .collect();
    names.sort();
    let mut live = Vec::new();
    let mut retired = Vec::new();
    for name in names {
        let text = fs::read_to_string(format!("{PERF_CORPUS}/{name}")).expect("a record reads");
        let record: Value = serde_json::from_str(&text).unwrap_or_else(|error| panic!("{name}: {error}"));
        if record.get("retired").is_some() {
            retired.push(name);
        } else {
            live.push((name, record));
        }
    }
    (live, retired)
}

fn names(value: &Value) -> Vec<String> {
    let mut names: Vec<String> = value
        .as_array()
        .unwrap_or_else(|| panic!("{value} is no list"))
        .iter()
        .map(|name| {
            name.as_str()
                .unwrap_or_else(|| panic!("{name} is no name"))
                .to_string()
        })
        .collect();
    names.sort();
    names
}

/// The richest co-op position's forecast-attack count must clear this floor, so the Duos
/// combat-forecast timing always measures a real fight: half the measured peak (2), rounded down.
const MIN_DUOS_FORECAST_ATTACKS: u64 = 1;

fn assert_duos_forecast_floor(corpus: &Value, floor: u64) {
    assert!(
        corpus["maxDuosForecastAttacks"].as_u64() >= Some(floor),
        "maxDuosForecastAttacks {} is under its floor of {floor}: {corpus:#}",
        corpus["maxDuosForecastAttacks"]
    );
}

#[test]
fn perf_smoke_times_the_corpus_once() {
    const MIN_FORECAST_ATTACKS: u64 = 10;

    let output = jackioh(&["perf", "--smoke", "--json"]);
    assert!(output.status.success(), "{}{}", stdout(&output), stderr(&output));
    let report: Value = serde_json::from_str(&stdout(&output)).expect("--json prints one JSON object");
    assert_eq!(report["smoke"], true, "{report:#}");
    assert_eq!(report["passes"], 1, "{report:#}");
    assert_eq!(report["failures"], Value::Array(Vec::new()), "{report:#}");

    let hotseat: Value = serde_json::from_str(HOTSEAT).expect("the hotseat fixture is JSON");
    let log = hotseat["log"].as_array().expect("the fixture's log").len();
    let corpus = &report["corpus"];
    assert_eq!(corpus["hotseat"].as_u64(), Some(log as u64 + 1), "{report:#}");
    assert_eq!(corpus["wide"], 2, "{report:#}");
    assert!(corpus["plain"].as_u64() >= Some(1), "{report:#}");
    assert!(corpus["handicapped"].as_u64() >= Some(1), "{report:#}");
    assert!(corpus["runStart"].as_u64() >= Some(1), "{report:#}");
    assert!(corpus["coop"].as_u64() >= Some(1), "{report:#}");
    assert!(corpus["shapes"].as_u64() >= Some(1), "{report:#}");
    assert!(corpus["forecastAttacks"].as_u64().is_some(), "{report:#}");
    assert!(corpus["duosForecastAttacks"].as_u64().is_some(), "{report:#}");
    assert!(
        corpus["maxForecastAttacks"].as_u64() >= Some(MIN_FORECAST_ATTACKS),
        "{report:#}"
    );
    assert_duos_forecast_floor(corpus, MIN_DUOS_FORECAST_ATTACKS);
    assert!(report["fold"]["actions"].as_u64() >= Some(1), "{report:#}");
    assert!(report["duosFold"]["actions"].as_u64() >= Some(1), "{report:#}");

    // #4924: the games played are the pinned records, every live one and no retired one.
    let (live, retired) = pinned_records();
    let live_names: Vec<String> = live.iter().map(|(name, _)| name.clone()).collect();
    assert_eq!(names(&corpus["games"]), live_names, "{report:#}");
    assert_eq!(names(&corpus["retired"]), retired, "{report:#}");
    for kind in [
        "plain",
        "handicapped",
        "run-start",
        "coop",
        "dealt",
        "last-boards",
        "glitch-boards",
        "format",
        "bg",
        "jlards",
        "assault",
        "run",
    ] {
        assert!(
            live.iter()
                .any(|(name, record)| record["kind"] == kind && name.starts_with(&format!("{kind}-"))),
            "no live {kind} record in perf-corpus/: {live_names:#?}"
        );
    }

    // #8676: one live endings record per wave; a missing or retired one drops the count below two.
    let endings: Vec<&(String, Value)> = live
        .iter()
        .filter(|(_, record)| record.get("endings") == Some(&Value::Bool(true)))
        .collect();
    assert_eq!(endings.len(), 2, "{live_names:#?}");
    for kind in ["plain", "coop"] {
        assert!(
            endings
                .iter()
                .any(|(name, record)| record["kind"] == kind && name.starts_with(&format!("{kind}-"))),
            "no live {kind} endings record in perf-corpus/: {live_names:#?}"
        );
    }
    assert_eq!(
        corpus["endings"].as_u64(),
        Some(endings.len() as u64),
        "{report:#}"
    );
    // The channel's own sends are timed, not only its games played: each wave must have sent one.
    assert!(corpus["endingsSteps"].as_u64() >= Some(1), "{report:#}");
    assert!(corpus["endingsCoopSteps"].as_u64() >= Some(1), "{report:#}");
    let played = names(&corpus["games"]);
    for (name, _) in &endings {
        assert!(played.contains(name), "{report:#}");
    }
    let plain_seeds: Vec<u64> = live
        .iter()
        .filter(|(_, record)| record["kind"] == "plain")
        .filter_map(|(_, record)| record["seed"].as_u64())
        .collect();
    let lowest = plain_seeds.iter().min().copied();
    let highest = plain_seeds.iter().max().copied();
    assert_eq!(corpus["seeds"][0].as_u64(), lowest, "{report:#}");
    assert_eq!(corpus["seeds"][1].as_u64(), highest, "{report:#}");

    let rows = report["measures"].as_array().expect("the measures");
    let names: Vec<&str> = rows.iter().filter_map(|row| row["measure"].as_str()).collect();
    assert_eq!(names, MEASURES, "{report:#}");
    for row in rows {
        let number = |key: &str| row[key].as_f64().unwrap_or(f64::NAN);
        assert!(row["samples"].as_u64() >= Some(1), "{row}");
        assert!(number("p95") >= number("median"), "{row}");
        assert!(number("median") >= 0.0, "{row}");
        assert!(number("budget") > 0.0, "{row}");
    }

    let row = rows
        .iter()
        .find(|row| row["measure"] == "view_for bytes")
        .unwrap_or_else(|| panic!("no view_for bytes row: {report:#}"));
    let number = |key: &str| row[key].as_f64().unwrap_or(f64::NAN);
    assert!(
        number("median") <= number("budget"),
        "view_for bytes is over its budget: {row}"
    );

    // The fold is timed per folded action, so a longer game does not use up its budget.
    let row = rows
        .iter()
        .find(|row| row["measure"] == "fold")
        .unwrap_or_else(|| panic!("no fold row: {report:#}"));
    assert_eq!(row["unit"], "us/action", "{row}");

    let row = rows
        .iter()
        .find(|row| row["measure"] == "duos_fold")
        .unwrap_or_else(|| panic!("no duos_fold row: {report:#}"));
    assert_eq!(row["unit"], "us/action", "{row}");
}

#[test]
fn a_duos_peak_under_its_floor_fails_naming_the_floor() {
    let corpus = serde_json::json!({"maxDuosForecastAttacks": MIN_DUOS_FORECAST_ATTACKS - 1});
    let result = std::panic::catch_unwind(|| assert_duos_forecast_floor(&corpus, MIN_DUOS_FORECAST_ATTACKS));
    let Err(payload) = result else {
        panic!("a co-op peak under its floor must fail the smoke test");
    };
    let message = payload
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| payload.downcast_ref::<&str>().map(|s| s.to_string()))
        .expect("the failure names the floor");
    assert!(message.contains("maxDuosForecastAttacks"), "{message}");
    assert!(
        message.contains(&MIN_DUOS_FORECAST_ATTACKS.to_string()),
        "{message}"
    );
}

#[test]
#[ignore = "daily: ten timed passes over the corpus held to the test profile's budgets; perf_smoke_times_the_corpus_once holds the work budget on every pull request"]
fn perf_holds_every_budget() {
    let output = jackioh(&["perf"]);
    // libtest captures `print!` and `eprint!` alone.
    let _ = writeln!(std::io::stderr().lock(), "{}", stdout(&output));
    assert!(output.status.success(), "{}{}", stdout(&output), stderr(&output));
    let table = stdout(&output);
    let row = table
        .lines()
        .find(|line| line.starts_with("battlegrounds"))
        .unwrap_or_else(|| panic!("no battlegrounds row: {table}"));
    assert!(row.contains("us/step"), "{row}");
    let row = table
        .lines()
        .find(|line| line.starts_with("jlards"))
        .unwrap_or_else(|| panic!("no jlards row: {table}"));
    assert!(row.contains("us/action"), "{row}");
    let row = table
        .lines()
        .find(|line| line.starts_with("assault"))
        .unwrap_or_else(|| panic!("no assault row: {table}"));
    assert!(row.contains("us/step"), "{row}");
    let row = table
        .lines()
        .find(|line| line.starts_with("run"))
        .unwrap_or_else(|| panic!("no run row: {table}"));
    assert!(row.contains("us/step"), "{row}");
}
