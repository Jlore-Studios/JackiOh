//! The development lanes' statistics as files (`src/db/stats_files.rs`, SPEC §11 R8150000).

use std::path::{Path, PathBuf};
use std::time::Duration;

use indexmap::{IndexMap, IndexSet};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use jackioh_engine::wire::stats::{PatchStep, PatchTier};
use jackioh_engine::wire::{CardTotal, GameMode, GameRecord, GameSource, SourceFilter, StatsTotals};
use jackioh_server::cli::import_dev_records::{batch_named, import_dev_records_totals_as};
use jackioh_server::cli::stats_files::{
    FoldArgs, FoldReport, SeedReport, fold_file, fold_lines, parse_fold_args, seed,
};
use jackioh_server::config::{STATS_FILE_TIMEOUT_SECONDS, STATS_FILES_FORMAT};
use jackioh_server::db::stats_files::{
    INDEX_FILE, STAMP_FILE, StatsFilesAt, StatsIndex, StatsStamp, StatsTables, TotalsSource,
};
use jackioh_server::db::store::{
    CardFiling, CardFolds, CardRows, CardRowsByKey, Db, MERGED_PATCH, StatsRows, StatsTotalsQuery,
    add_card_total,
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
    let folds = |plays: Option<IndexSet<String>>| CardFolds {
        versions: versions(),
        also_kept: Vec::new(),
        shared: vec![(0, 1), (2, 3)],
        families: IndexMap::new(),
        cards: IndexMap::from([("core-001".to_owned(), vec![(0, 3)])]),
        plays,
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
        query(None, false, CardRows::Folds(folds(Some(["core-001".to_owned()].into_iter().collect())))),
        query(None, false, CardRows::Folds(folds(None))),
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

/// A record file as the build writes one, each line marked (R1371000).
fn lines(records: &[GameRecord]) -> String {
    records.iter().map(jackioh_cards::versions::game_record_line).collect::<Vec<_>>().join("\n")
}

fn day(patch: &str, games: usize) -> Vec<GameRecord> {
    (0..games)
        .map(|i| {
            let mode = if i % 2 == 0 { "random" } else { "bo1" };
            let winner = if i % 3 == 0 { "p2" } else { "p1" };
            record(&format!("dev:{patch}:gather:{i}"), patch, mode, winner, json!({}))
        })
        .collect()
}

async fn stored(db: &Db, query: &StatsTotalsQuery) -> StatsTotals {
    let mut tx = db.begin(None).await.expect("a transaction");
    let totals = tx.stats_totals_load(query).await.expect("the store reads");
    tx.commit().await.expect("committed");
    totals
}

fn index_of(dir: &Path) -> StatsIndex {
    serde_json::from_slice(&std::fs::read(dir.join(INDEX_FILE)).expect("the index")).expect("an index")
}

#[tokio::test]
async fn r8150002_days_folded_into_the_files_read_as_the_store_folds_them_and_each_folds_once() {
    let db = Db::fake();
    let dir = temp_dir();
    let mut second = day("v0.2.5", 7);
    second.push(second[2].clone());
    let days = [("gather-day:2026-12-16:v0.2.4", day("v0.2.4", 8)), ("gather-day:2026-12-17:v0.2.5", second)];
    for (name, records) in &days {
        let text = lines(records);
        let report = fold_file(&dir, &text, batch_named(name), false, &[]).expect("the day folds");
        let into_store =
            import_dev_records_totals_as(&db, &text, batch_named(name)).await.expect("the store folds");
        let outcome = report.outcome.expect("a batch");
        assert_eq!(
            (outcome.read, outcome.folded, outcome.left_out, outcome.again),
            (into_store.read, into_store.folded, into_store.left_out, false),
            "{name}"
        );
    }
    let at = StatsFilesAt::Dir(dir.clone());
    for asked in queries() {
        assert_eq!(at.read(&asked).await.expect("the files read"), stored(&db, &asked).await, "{asked:?}");
    }
    let index = index_of(&dir);
    assert_eq!((index.generation, index.batches.len()), (2, 2));

    let again = fold_file(&dir, &lines(&days[0].1), batch_named(days[0].0), false, &[]).expect("read again");
    let outcome = again.outcome.clone().expect("the batch is named");
    assert_eq!((outcome.folded, outcome.left_out, outcome.again), (0, 8, true));
    assert_eq!(index_of(&dir), index, "a batch folded again changes nothing");
    assert_eq!(
        fold_lines(&again),
        vec![format!(
            "stats:fold: read 8 records; this file (batch {}) was folded before, so nothing was folded",
            batch_named(days[0].0)
        )]
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn r8150002_a_fold_rewrites_only_the_versions_its_records_name() {
    let dir = temp_dir();
    fold_file(&dir, &lines(&day("v0.2.4", 6)), batch_named("a"), false, &[]).expect("folds");
    let part = dir.join("cards/v0.2.4.0.json.gz");
    let before = std::fs::read(&part).expect("v0.2.4's part");
    let report = fold_file(&dir, &lines(&day("v0.2.5", 6)), batch_named("b"), false, &[]).expect("folds");
    assert_eq!(std::fs::read(&part).expect("v0.2.4's part"), before, "an untouched version's part");
    assert_eq!(
        fold_lines(&report),
        vec![format!(
            "stats:fold: read 6 records, folded 6 into the totals, left out 0 already folded (batch {})",
            batch_named("b")
        )]
    );
    let tables = StatsTables::read_dir(&dir).expect("reads");
    let versions: IndexSet<&str> = tables.totals.cards.keys().map(|key| key.patch.as_str()).collect();
    assert_eq!(versions, IndexSet::from(["v0.2.4", "v0.2.5"]));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn r8150002_staging_s_fold_leaves_out_the_versions_before_the_newest_major() {
    let history: Vec<PatchStep> = [("v0.2.4", PatchTier::Major), ("v0.3.0", PatchTier::Major)]
        .into_iter()
        .map(|(version, tier)| PatchStep { version: version.to_owned(), tier, plays: Vec::new() })
        .collect();
    let dir = temp_dir();
    let older = fold_file(&dir, &lines(&day("v0.2.4", 3)), batch_named("old"), true, &history).expect("read");
    assert_eq!(older, FoldReport { left: 3, outcome: None });
    assert_eq!(
        fold_lines(&older),
        vec![
            "stats:fold: left out 3 records of versions before the newest major (R6008000)".to_owned(),
            "stats:fold: nothing is left to fold, so no batch was claimed".to_owned(),
        ]
    );
    assert!(!dir.join(INDEX_FILE).exists(), "no batch was claimed");
    let mut both = day("v0.2.4", 3);
    both.extend(day("v0.3.0", 4));
    let report = fold_file(&dir, &lines(&both), batch_named("both"), true, &history).expect("folds");
    assert_eq!((report.left, report.outcome.map(|outcome| outcome.folded)), (3, Some(4)));
    assert!(index_of(&dir).versions.keys().eq(["v0.3.0"]));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn r8150002_stats_fold_needs_a_directory_and_a_file() {
    let argv = |words: &[&str]| words.iter().map(|word| (*word).to_owned()).collect::<Vec<_>>();
    assert_eq!(
        parse_fold_args(&argv(&[
            "--dir",
            "stats",
            "--batch-name",
            "gather-day:d:v",
            "--newest-major-only",
            "day.jsonl"
        ]))
        .expect("staging's fold"),
        FoldArgs {
            dir: "stats".to_owned(),
            path: "day.jsonl".to_owned(),
            batch_name: Some("gather-day:d:v".to_owned()),
            newest_major_only: true,
        }
    );
    for refused in [
        vec!["day.jsonl"],
        vec!["--dir", "stats"],
        vec!["--dir", "--batch-name", "x", "day.jsonl"],
        vec!["--dir", "stats", "a.jsonl", "b.jsonl"],
        vec!["--dir", "stats", "--totals-only", "day.jsonl"],
    ] {
        assert!(parse_fold_args(&argv(&refused)).is_err(), "{refused:?}");
    }
}

#[test]
fn r8150002_a_fold_refuses_what_stats_import_refuses_and_writes_nothing() {
    let dir = temp_dir();
    let live =
        record("5f0c3c1e-0000-4000-8000-000000000001", "v0.2.4", "bo1", "p1", json!({ "source": "live" }));
    assert!(fold_file(&dir, &lines(&[live]), batch_named("live"), false, &[]).is_err());
    assert!(!dir.exists(), "a refused file writes nothing");
}

#[tokio::test]
async fn r8150001_a_seed_writes_the_store_s_development_games_to_a_new_directory_only() {
    let db = Db::fake();
    let text = lines(&day("v0.2.4", 6));
    import_dev_records_totals_as(&db, &text, batch_named("gather-day:d:v0.2.4"))
        .await
        .expect("the store folds");
    let dir = temp_dir();
    let report = seed(&db, &dir).await.expect("the seed writes");
    assert_eq!(report, SeedReport { versions: 1, rolled: 0, batches: 1 });
    let every = query(None, true, CardRows::All);
    assert_eq!(StatsFilesAt::Dir(dir.clone()).read(&every).await.expect("read"), stored(&db, &every).await);
    let again = fold_file(&dir, &text, batch_named("gather-day:d:v0.2.4"), false, &[]).expect("read");
    assert!(again.outcome.is_some_and(|outcome| outcome.again));
    let refused = seed(&db, &dir).await.expect_err("a directory with an index is refused");
    assert!(refused.to_string().contains("R8150001"), "{refused}");
    std::fs::remove_dir_all(&dir).ok();
}

fn live_games(patch: &str, games: usize) -> Vec<GameRecord> {
    (0..games)
        .map(|i| {
            let winner = if i % 2 == 0 { "p1" } else { "p2" };
            let live = json!({ "source": "live", "pilots": { "p1": "human", "p2": "ai" } });
            record(&format!("live-{patch}-{i}"), patch, "bo1", winner, live)
        })
        .collect()
}

async fn insert(db: &Db, records: &[GameRecord]) {
    let mut tx = db.begin(None).await.expect("a transaction");
    for record in records {
        tx.game_records_insert(record).await.expect("gameRecords.insert");
    }
    tx.commit().await.expect("committed");
}

/// R8150003: the development games in a site's files and the live games in the database read as one
/// database holding both, every read of every source alike; the generation is the two added.
#[tokio::test]
async fn r8150003_the_files_and_the_live_rows_read_as_one_database_holding_both() {
    let dev: Vec<GameRecord> = day("v0.2.4", 8).into_iter().chain(day("v0.2.5", 5)).collect();
    let live: Vec<GameRecord> = live_games("v0.2.4", 4).into_iter().chain(live_games("v0.2.5", 3)).collect();
    let both = Db::fake();
    import_dev_records_totals_as(&both, &lines(&dev), batch_named("gather-day:d"))
        .await
        .expect("the store folds");
    insert(&both, &live).await;
    let live_only = Db::fake();
    insert(&live_only, &live).await;
    let dir = temp_dir();
    fold_file(&dir, &lines(&dev), batch_named("gather-day:d"), false, &[]).expect("the files fold");
    let files = TotalsSource { db: live_only.clone(), dev: Some(StatsFilesAt::Dir(dir.clone())) };
    let whole = TotalsSource::db(both.clone());
    for query in queries() {
        for source in [SourceFilter::All, SourceFilter::Live, SourceFilter::Dev] {
            let query = StatsTotalsQuery { source, ..query.clone() };
            let read = files.load(&query).await.expect("the split read");
            assert_eq!(read, stored(&both, &query).await, "{query:?}");
            assert_eq!(read, whole.load(&query).await.expect("the database's read"), "{query:?}");
        }
    }
    let held_live = stored(&live_only, &query(None, false, CardRows::All)).await;
    assert!(!held_live.cards.is_empty(), "the live games' cards are in the database");
    assert!(held_live.cards.keys().all(|key| key.source == jackioh_engine::wire::GameSource::Live));
    // The generation: the database's plus the files', so a fold on either side moves it.
    let held = TotalsSource::db(live_only.clone()).generation().await.expect("the database's generation");
    let before = files.generation().await.expect("the generation");
    assert_eq!(before, held + index_of(&dir).generation);
    fold_file(&dir, &lines(&day("v0.2.5", 2)), batch_named("gather-day:e"), false, &[]).expect("folds");
    assert!(files.generation().await.expect("the generation") > before);
    let after_files = files.generation().await.expect("the generation");
    insert(&live_only, &live_games("v0.2.6", 1)).await;
    assert!(files.generation().await.expect("the generation") > after_files, "a live fold moves it too");
    std::fs::remove_dir_all(&dir).ok();
}

/// R8150003: `DEV_TOTALS_URL` names an address or, for a command, a local directory.
#[test]
fn r8150003_a_setting_names_an_address_or_a_directory() {
    let client = reqwest::Client::new();
    match StatsFilesAt::at("https://jackioh.com/stats/dev", client.clone()) {
        StatsFilesAt::Url { base, .. } => assert_eq!(base, "https://jackioh.com/stats/dev/"),
        other => panic!("an address read as {other:?}"),
    }
    assert!(matches!(StatsFilesAt::at("http://127.0.0.1:8080/", client.clone()), StatsFilesAt::Url { .. }));
    match StatsFilesAt::at("stats/dev", client) {
        StatsFilesAt::Dir(dir) => assert_eq!(dir, PathBuf::from("stats/dev")),
        other => panic!("a directory read as {other:?}"),
    }
}

/// R8150003: the stamp holds the index's format and generation, so the server reads it alone.
#[test]
fn r8150003_the_stamp_holds_the_index_s_format_and_generation() {
    let dir = temp_dir();
    tables().write_dir(&dir).expect("written");
    let stamp: StatsStamp =
        serde_json::from_slice(&std::fs::read(dir.join(STAMP_FILE)).expect("the stamp")).expect("a stamp");
    assert_eq!(stamp, StatsStamp { format: STATS_FILES_FORMAT, generation: index_of(&dir).generation });
    fold_file(&dir, &lines(&day("v0.2.4", 3)), batch_named("gather-day:f"), false, &[]).expect("folds");
    let stamp: StatsStamp =
        serde_json::from_slice(&std::fs::read(dir.join(STAMP_FILE)).expect("the stamp")).expect("a stamp");
    assert_eq!(stamp.generation, index_of(&dir).generation);
    std::fs::remove_dir_all(&dir).ok();
}

/// A peer that reads each request, sends `sends` and then holds the connection open in silence.
async fn quiet_peer(sends: &'static str) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let address = format!("http://{}", listener.local_addr().expect("its address"));
    tokio::spawn(async move {
        let mut held = Vec::new();
        loop {
            let (mut stream, _) = listener.accept().await.expect("a connection");
            let mut request = [0; 1024];
            assert!(stream.read(&mut request).await.expect("the request") > 0);
            stream.write_all(sends.as_bytes()).await.expect("sent");
            held.push(stream);
        }
    });
    address
}

/// R8150003: a file that never arrives, whole or in part, fails the read rather than holding its readers.
#[tokio::test(start_paused = true)]
async fn r8150003_a_site_that_never_answers_fails_the_read_within_its_timeout() {
    let bound = Duration::from_secs(STATS_FILE_TIMEOUT_SECONDS);
    for sends in ["", "HTTP/1.1 200 OK\r\ncontent-length: 64\r\n\r\n{\"format\""] {
        let files = StatsFilesAt::at(&quiet_peer(sends).await, reqwest::Client::new());
        let asked = tokio::time::Instant::now();
        let read = tokio::time::timeout(bound * 2, files.generation()).await;
        assert!(read.expect("the read ends by itself").is_err(), "{sends:?}");
        assert!(asked.elapsed() >= bound, "{sends:?} failed early: {:?}", asked.elapsed());
    }
}

/// R8150003: a site's files answer over HTTP as their directory does.
#[tokio::test]
async fn r8150003_files_served_over_http_read_as_their_directory_does() {
    let dir = temp_dir();
    tables().write_dir(&dir).expect("written");
    let served = dir.clone();
    let app = axum::Router::new().fallback(move |uri: axum::http::Uri| {
        let path = served.join(uri.path().trim_start_matches('/'));
        async move { std::fs::read(path).map_err(|_| axum::http::StatusCode::NOT_FOUND) }
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let address = format!("http://{}", listener.local_addr().expect("its address"));
    tokio::spawn(async move { axum::serve(listener, app).await });

    let over_http = StatsFilesAt::at(&address, reqwest::Client::new());
    let local = StatsFilesAt::Dir(dir.clone());
    assert_eq!(
        over_http.generation().await.expect("the generation"),
        local.generation().await.expect("the generation")
    );
    for query in queries() {
        assert_eq!(
            over_http.read(&query).await.expect("over HTTP"),
            local.read(&query).await.expect("off the disk"),
            "{query:?}"
        );
    }
    std::fs::remove_dir_all(&dir).ok();
}

const DROP_DEV_STATS: &str = "0122_drop_dev_stats.sql";

/// The tables a migration up to `last` gives a live and a development `source`, less those dropped.
fn source_tables_through(last: &str) -> IndexSet<String> {
    let check = "_source_check check (source in ('live', 'dev'))";
    let mut tables = IndexSet::new();
    for (_, text) in jackioh_server::db::migrate::MIGRATIONS.iter().filter(|(name, _)| *name <= last) {
        for line in text.lines().map(str::trim) {
            if let Some(table) = line
                .strip_suffix(&format!("{check},"))
                .or_else(|| line.strip_suffix(check))
                .and_then(|head| head.strip_prefix("constraint "))
            {
                tables.insert(table.to_owned());
            }
            if let Some(rest) = line.strip_prefix("drop table if exists public.") {
                let dropped: String =
                    rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
                tables.shift_remove(&dropped);
            }
        }
    }
    tables
}

async fn exported(db: &Db, source: GameSource) -> StatsRows {
    let mut tx = db.begin(None).await.expect("a transaction");
    let rows = tx.stats_rows_export(source).await.expect("the store exports");
    tx.commit().await.expect("committed");
    rows
}

/// R8150005: migration 0122 deletes the development rows of every table holding both sources, and every
/// batch, and keeps the live rows as they were. Against Postgres when DATABASE_URL names one.
#[tokio::test]
async fn r8150005_the_migration_deletes_every_development_row_and_keeps_the_live_ones() {
    let (_, sql) = jackioh_server::db::migrate::MIGRATIONS
        .iter()
        .find(|(name, _)| *name == DROP_DEV_STATS)
        .expect("0122 is embedded");
    let start = sql.find("array['").expect("0122 names its tables") + "array[".len();
    let named: IndexSet<String> = sql[start..start + sql[start..].find(']').expect("the list closes")]
        .split(',')
        .map(|table| table.trim().trim_matches('\'').to_owned())
        .collect();
    let mut wanted: Vec<String> = source_tables_through(DROP_DEV_STATS).into_iter().collect();
    let mut named: Vec<String> = named.into_iter().collect();
    wanted.sort();
    named.sort();
    assert_eq!(named, wanted, "0122 names every table a migration gives both sources");

    let Some(url) = crate::store::contract::database_url() else { return };
    let admin = crate::store::contract::admin_client(&url).await;
    let mut tables = wanted.clone();
    tables.push("game_record_batches".to_owned());
    let truncate =
        format!("truncate {}", tables.iter().map(|t| format!("public.{t}")).collect::<Vec<_>>().join(", "));
    sqlx::raw_sql(sqlx::AssertSqlSafe(truncate)).execute(&admin).await.expect("truncate");
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .connect(&url)
        .await
        .expect("the store's pool");
    let db = Db::Pg(pool.clone(), super::test_only_engine_keys());
    import_dev_records_totals_as(&db, &lines(&day("v0.2.4", 6)), batch_named("gather-day:r8150005"))
        .await
        .expect("the store folds");
    insert(&db, &day("v0.2.5", 2)).await;
    insert(&db, &live_games("v0.2.4", 4)).await;
    // The batches are no source's: every export holds them all, and 0122 empties them.
    let live = StatsRows { batches: IndexMap::new(), ..exported(&db, GameSource::Live).await };
    let dev = exported(&db, GameSource::Dev).await;
    assert!(!live.totals.cards.is_empty(), "live games to keep");
    assert!(
        !dev.totals.cards.is_empty() && !dev.batches.is_empty(),
        "development games and a batch to delete"
    );
    let records = |source: &'static str| {
        let admin = admin.clone();
        async move {
            sqlx::query_scalar::<_, i64>("select count(*) from public.game_records where source = $1")
                .bind(source)
                .fetch_one(&admin)
                .await
                .expect("the records count")
        }
    };
    assert_eq!((records("dev").await, records("live").await), (2, 4));

    for _ in 0..2 {
        sqlx::raw_sql(sqlx::AssertSqlSafe(sql.to_string())).execute(&admin).await.expect("0122 applies");
        assert_eq!(exported(&db, GameSource::Dev).await, StatsRows::default());
        assert_eq!(exported(&db, GameSource::Live).await, live);
        assert_eq!((records("dev").await, records("live").await), (0, 4));
    }
    pool.close().await;
    admin.close().await;
}
