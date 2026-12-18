//! The development lanes' statistics as files (`src/db/stats_files.rs`, SPEC §11 R8150000).

use std::path::{Path, PathBuf};

use indexmap::{IndexMap, IndexSet};
use serde_json::{Value, json};

use jackioh_engine::wire::{CardTotal, GameMode, GameRecord, SourceFilter, StatsTotals};
use jackioh_server::config::STATS_FILES_FORMAT;
use jackioh_server::db::stats_files::{INDEX_FILE, StatsFilesAt, StatsIndex, StatsTables};
use jackioh_server::db::store::{
    CardFiling, CardFolds, CardRows, CardRowsByKey, MERGED_PATCH, StatsTotalsQuery, add_card_total,
};

fn record(id: &str, patch: &str, mode: &str, winner: &str, partial: Value) -> GameRecord {
    let mut value = json!({
        "id": id,
        "source": "dev",
        "mode": mode,
        "patch": patch,
        "pilots": { "p1": "ai", "p2": "ai" },
        "game": {
            "first": "p1",
            "winner": winner,
            "reason": "hero-death",
            "turns": 9,
            "seats": {
                "p1": { "deck": ["core-001", "core-003"], "opening": ["core-001"], "drawn": ["core-003"], "played": ["core-001", "core-003"] },
                "p2": { "deck": ["core-002", "core-004"], "opening": [], "drawn": ["core-002"], "played": ["core-004"] }
            }
        }
    });
    if let (Value::Object(into), Value::Object(from)) = (&mut value, partial) {
        for (key, value) in from {
            into.insert(key, value);
        }
    }
    serde_json::from_value(value).expect("a well-formed game record")
}

/// Totals over three versions and two modes, one version rolled up (its breakdowns thin, its whole totals
/// in a rollup under the version before it), as an exported database holds them.
fn tables() -> StatsTables {
    let mut totals = StatsTotals::default();
    let mut rolled = StatsTotals::default();
    let patches = ["v0.2.3", "v0.2.4", "v0.2.5"];
    for (n, patch) in patches.iter().enumerate() {
        for i in 0..6 {
            let mode = if i % 2 == 0 { "random" } else { "bo1" };
            let winner = if i % 3 == 0 { "p2" } else { "p1" };
            let id = format!("dev:{patch}:{i}");
            let held = record(&id, patch, mode, winner, json!({}));
            if n == 0 {
                rolled.fold(&held, true);
                totals.records.entry(records_key(&held)).or_default();
            } else {
                totals.fold(&held, true);
            }
        }
    }
    // v0.2.3's records stay in the totals; its card totals are rolled.
    let mut records_only = StatsTotals::default();
    for i in 0..6 {
        let mode = if i % 2 == 0 { "random" } else { "bo1" };
        records_only.fold(&record(&format!("dev:v0.2.3:{i}"), "v0.2.3", mode, "p1", json!({})), false);
    }
    totals.records.retain(|_, records| *records > 0);
    for (key, records) in &records_only.records {
        *totals.records.entry(key.clone()).or_default() += records;
    }
    for (key, total) in &records_only.game_totals {
        totals.game_totals.entry(key.clone()).or_default().add(total);
    }
    let mut thin = CardRowsByKey::new();
    let mut rollups = CardRowsByKey::new();
    for (key, cards) in &rolled.cards {
        for (card, total) in cards {
            let thin_total = CardTotal {
                stats: jackioh_server::db::store::thin_stats(&total.stats),
                ..CardTotal::new(card)
            };
            add_card_total(thin.entry(key.clone()).or_default(), card.clone(), thin_total);
            let mut under = key.clone();
            under.patch = "v0.2.2".to_owned();
            add_card_total(rollups.entry(under).or_default(), card.clone(), total.clone());
        }
    }
    StatsTables { totals, rollups, thin, batches: IndexMap::from([("ab".repeat(32), 12)]), generation: 4 }
}

fn records_key(record: &GameRecord) -> jackioh_engine::wire::RecordsKey {
    let mut one = StatsTotals::default();
    one.fold(record, false);
    one.records.keys().next().cloned().expect("a folded record's key")
}

fn temp_dir() -> PathBuf {
    std::env::temp_dir().join(format!("jackioh-stats-files-{}", uuid::Uuid::new_v4()))
}

fn files_under(dir: &Path, kind: &str) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir.join(kind))
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .filter_map(|entry| entry.file_name().to_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

fn query(patch: Option<&str>, drills: bool, cards: CardRows) -> StatsTotalsQuery {
    StatsTotalsQuery { source: SourceFilter::All, mode: None, patch: patch.map(str::to_owned), drills, cards }
}

fn versions() -> IndexSet<String> {
    ["v0.2.2", "v0.2.3", "v0.2.4", "v0.2.5"].into_iter().map(str::to_owned).collect()
}

/// Every read the server and the commands make: records alone, one patch with and without drills, every
/// patch, the play rates' merge, a roll-up's filing and the snapshot's folds over every patch and a span.
fn queries() -> Vec<StatsTotalsQuery> {
    let folds = |every_patch: bool| CardFolds {
        versions: versions(),
        also_kept: Vec::new(),
        shared: vec![(0, 1), (2, 3)],
        families: IndexMap::new(),
        cards: IndexMap::from([("core-001".to_owned(), vec![(0, 3)])]),
        every_patch,
    };
    let filing = CardFiling {
        versions: versions(),
        kept_from: 2,
        kept_to: 3,
        also_kept: Vec::new(),
        folded: IndexMap::from([("core-003".to_owned(), vec![(0, 1)])]),
    };
    vec![
        query(None, false, CardRows::None),
        query(Some("v0.2.4"), false, CardRows::All),
        query(Some("v0.2.4"), true, CardRows::All),
        query(Some("v0.2.3"), false, CardRows::All),
        query(None, false, CardRows::All),
        query(None, true, CardRows::All),
        query(None, false, CardRows::Merged),
        query(None, false, CardRows::Filed(filing)),
        query(None, false, CardRows::Folds(folds(true))),
        query(None, false, CardRows::Folds(folds(false))),
        StatsTotalsQuery { mode: Some(GameMode::Bo1), ..query(None, true, CardRows::All) },
    ]
}

#[test]
fn r8150000_a_directory_reads_back_the_tables_it_was_written_from_in_parts() {
    let tables = tables();
    let dir = temp_dir();
    // A budget of a few cards a part, so every version's files come in several parts.
    tables.write_dir_in(&dir, 2_000).expect("the tables are written");
    let cards = files_under(&dir, "cards");
    assert!(
        cards.iter().filter(|name| name.starts_with("v0.2.4.")).count() > 1,
        "v0.2.4's cards come in parts: {cards:?}"
    );
    assert!(cards.iter().all(|name| name.ends_with(".json.gz")));
    assert!(
        files_under(&dir, "cards").iter().all(|name| !name.starts_with("v0.2.3.")),
        "a rolled version has no cards"
    );
    assert!(!files_under(&dir, "thin").is_empty());
    assert_eq!(StatsTables::read_dir(&dir).expect("the directory reads"), tables);

    // Written again with fewer parts, none of the old ones outlives the index that named it.
    tables.write_dir(&dir).expect("written again");
    assert_eq!(files_under(&dir, "cards"), vec!["v0.2.4.0.json.gz", "v0.2.5.0.json.gz"]);
    assert_eq!(StatsTables::read_dir(&dir).expect("the directory reads"), tables);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn r8150000_a_directory_with_no_index_reads_as_empty_tables() {
    let dir = temp_dir();
    assert_eq!(StatsTables::read_dir(&dir).expect("no directory reads"), StatsTables::default());
}

#[tokio::test]
async fn r8150000_the_files_answer_every_read_as_the_tables_do() {
    let tables = tables();
    let dir = temp_dir();
    tables.write_dir_in(&dir, 2_000).expect("the tables are written");
    let at = StatsFilesAt::Dir(dir.clone());
    for asked in queries() {
        let read = at.read(&asked).await.expect("the files read");
        assert_eq!(read, tables.read(&asked), "{asked:?}");
        if asked.cards != CardRows::None {
            assert!(!read.cards.is_empty(), "{asked:?} files card totals");
        }
    }
    let merged = at.read(&query(None, false, CardRows::Merged)).await.expect("the merge reads");
    assert!(merged.cards.keys().all(|key| key.patch == MERGED_PATCH));
    std::fs::remove_dir_all(&dir).ok();
}

#[tokio::test]
async fn r8150000_the_files_hold_no_live_game() {
    let tables = tables();
    let dir = temp_dir();
    tables.write_dir(&dir).expect("the tables are written");
    let live = StatsTotalsQuery { source: SourceFilter::Live, ..query(None, true, CardRows::All) };
    assert_eq!(StatsFilesAt::Dir(dir.clone()).read(&live).await.expect("read"), StatsTotals::default());
    assert_eq!(tables.read(&live), StatsTotals::default());
    let dev = StatsTotalsQuery { source: SourceFilter::Dev, ..query(None, true, CardRows::All) };
    assert_eq!(StatsFilesAt::Dir(dir.clone()).read(&dev).await.expect("read"), tables.read(&dev));
    std::fs::remove_dir_all(&dir).ok();
}

#[tokio::test]
async fn r8150000_a_directory_in_another_format_is_refused() {
    let dir = temp_dir();
    StatsTables::default().write_dir(&dir).expect("written");
    let index = StatsIndex { format: STATS_FILES_FORMAT + 1, ..StatsIndex::default() };
    std::fs::write(dir.join(INDEX_FILE), serde_json::to_vec(&index).expect("an index")).expect("the index");
    let refused = StatsTables::read_dir(&dir).expect_err("another format is refused");
    assert!(refused.to_string().contains("R8150000"), "{refused}");
    let refused = StatsFilesAt::Dir(dir.clone())
        .read(&query(None, false, CardRows::None))
        .await
        .expect_err("another format is refused");
    assert!(refused.to_string().contains("format"), "{refused}");
    std::fs::remove_dir_all(&dir).ok();
}
