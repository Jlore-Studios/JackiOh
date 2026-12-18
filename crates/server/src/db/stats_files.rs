//! SPEC §11 R8150000: the development lanes' card statistics as files, so neither database folds or keeps
//! them (#8150). A site's directory holds:
//!
//! ```text
//! index.json                    `StatsIndex`: the format, the generation, the batches folded, every
//!                               records key's records and game totals, and each version's parts
//! stamp.json                    `StatsStamp`: the format and the generation alone, which the server
//!                               reads to key its kept answers (R8150003)
//! cards/<version>.<n>.json.gz   a version's card totals: each card's breakdowns (`CardStats`)
//! drills/<version>.<n>.json.gz  its cards' turn and co-played counts (`Drills`)
//! thin/<version>.<n>.json.gz    a version the database held rolled up: its breakdowns alone (R5368000)
//! rollups.<n>.json.gz           the rolled-up versions' card totals, each in its play version's first
//! ```
//!
//! A part is a JSON array of `[key, {card: value}]` pairs, gzipped, of at most `STATS_FILE_PART_BYTES`
//! before gzip, so Cloudflare serves each as a static asset; a key whose cards pass the budget goes on in
//! the next part. `StatsTables` is a directory read whole (the fold and the export); `StatsFilesAt::read`
//! reads a query's totals a version at a time, as `db::pg::stats_totals_load` reads rows, so a load holds
//! one version's parts beside the totals it files. Both read as `store::totals_read` does.
//!
//! R8150003: `TotalsSource` is where the server and its commands read the totals: the database's, or with
//! a site's files (`DEV_TOTALS_URL`) the live games' from the database and the development lanes' from
//! the files.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use indexmap::{IndexMap, IndexSet};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use jackioh_engine::wire::{
    CardStats, CardTotal, CoCount, DrillCount, FaceDrills, GameRecord, GameSource, GameTotal, RecordsKey,
    SourceFilter, Sparse, StatsTotals, TotalsKey, sources_of,
};

use crate::config::{STATS_FILE_PART_BYTES, STATS_FILES_FORMAT};
use crate::db::store::{
    BatchFolded, CardRows, CardRowsByKey, Db, StatsTotalsQuery, StoreError, add_card_total, totals_read,
};
use crate::env::DEV_TOTALS_URL;

/// The directory's table of contents.
pub const INDEX_FILE: &str = "index.json";

/// R8150003: the directory's format and generation alone, written after the index.
pub const STAMP_FILE: &str = "stamp.json";

/// R8150003: what `STAMP_FILE` holds, so the server keys its kept answers without reading the index.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct StatsStamp {
    pub format: u32,
    pub generation: i64,
}

/// R8150000: what a directory holds besides its parts.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct StatsIndex {
    /// `STATS_FILES_FORMAT` when written.
    pub format: u32,
    /// Bumped by each fold that folds a record, so the kept answers (R5364000) are worked out again.
    pub generation: i64,
    /// Each batch folded (R1976000's SHA-256 of the file or the name) and how many records it folded.
    pub batches: IndexMap<String, usize>,
    pub records: Vec<(RecordsKey, i64)>,
    pub game_totals: Vec<(RecordsKey, GameTotal)>,
    /// Each version's parts, in the order the totals first held it.
    pub versions: IndexMap<String, VersionParts>,
    /// How many `rollups.<n>.json.gz` parts.
    pub rollups: usize,
}

/// How many parts each of a version's files has.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct VersionParts {
    pub cards: usize,
    pub drills: usize,
    pub thin: usize,
}

/// A card's drill-down: its `CardTotal` but the breakdowns, which a read without drills leaves alone.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
pub struct Drills {
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub turns: IndexMap<i32, DrillCount>,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub co: IndexMap<String, CoCount>,
    #[serde(default, skip_serializing_if = "Sparse::is_empty")]
    pub radiant: Sparse<FaceDrills>,
    #[serde(default, skip_serializing_if = "Sparse::is_empty")]
    pub normal: Sparse<FaceDrills>,
}

impl Drills {
    fn of(total: &CardTotal) -> Drills {
        Drills {
            turns: total.turns.clone(),
            co: total.co.clone(),
            radiant: total.radiant.clone(),
            normal: total.normal.clone(),
        }
    }

    fn is_empty(&self) -> bool {
        self.turns.is_empty() && self.co.is_empty() && self.radiant.is_empty() && self.normal.is_empty()
    }
}

/// One part's rows.
type PartRows<T> = Vec<(TotalsKey, IndexMap<String, T>)>;

/// R8150000: a directory read whole: the development lanes' totals as the three totals tables hold them,
/// the rolled-up versions' rows, the batches folded and the generation.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct StatsTables {
    pub totals: StatsTotals,
    pub rollups: CardRowsByKey,
    pub thin: CardRowsByKey,
    pub batches: IndexMap<String, usize>,
    pub generation: i64,
}

impl StatsTables {
    /// `query`'s totals, as the fake reads its tables.
    pub fn read(&self, query: &StatsTotalsQuery) -> StatsTotals {
        if !reads_dev(query) {
            return StatsTotals::default();
        }
        totals_read(&self.totals, &self.rollups, &self.thin, query)
    }

    /// Reads the directory at `dir`; an empty one, with no index yet, is empty tables.
    pub fn read_dir(dir: &Path) -> Result<StatsTables, StoreError> {
        let Some(index) = read_index(dir)? else {
            return Ok(StatsTables::default());
        };
        let mut tables = StatsTables {
            totals: StatsTotals {
                records: index.records.into_iter().collect(),
                game_totals: index.game_totals.into_iter().collect(),
                ..StatsTotals::default()
            },
            batches: index.batches,
            generation: index.generation,
            ..StatsTables::default()
        };
        for (version, parts) in &index.versions {
            read_cards(dir, version, *parts, &mut tables.totals.cards)?;
            for n in 0..parts.thin {
                for (key, cards) in
                    decode::<CardStats>(&read_file(&dir.join(part_name("thin", version, n)))?)?
                {
                    let into = tables.thin.entry(key).or_default();
                    for (card, stats) in cards {
                        add_card_total(into, card, with_stats(stats));
                    }
                }
            }
        }
        for n in 0..index.rollups {
            for (key, cards) in decode::<CardTotal>(&read_file(&dir.join(rollups_name(n)))?)? {
                let into = tables.rollups.entry(key).or_default();
                for (card, total) in cards {
                    add_card_total(into, card, total);
                }
            }
        }
        Ok(tables)
    }

    /// Writes the tables to `dir`, in parts of at most `STATS_FILE_PART_BYTES` before gzip.
    pub fn write_dir(&self, dir: &Path) -> Result<(), StoreError> {
        self.write_dir_in(dir, STATS_FILE_PART_BYTES)
    }

    /// As `write_dir`, in parts of at most `budget` bytes before gzip. The parts a version or the rollups
    /// held before are taken away first, so none outlives the index that named it.
    pub fn write_dir_in(&self, dir: &Path, budget: usize) -> Result<(), StoreError> {
        for kind in ["cards", "drills", "thin"] {
            let path = dir.join(kind);
            if path.exists() {
                std::fs::remove_dir_all(&path).map_err(io(&path))?;
            }
            std::fs::create_dir_all(&path).map_err(io(&path))?;
        }
        if dir.exists() {
            for entry in std::fs::read_dir(dir).map_err(io(dir))? {
                let path = entry.map_err(io(dir))?.path();
                let name = path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or_default();
                if name.starts_with("rollups.") {
                    std::fs::remove_file(&path).map_err(io(&path))?;
                }
            }
        }
        let mut versions: IndexMap<String, VersionParts> = IndexMap::new();
        for key in self.totals.cards.keys().chain(self.thin.keys()) {
            versions.entry(key.patch.clone()).or_default();
        }
        for (version, parts) in &mut versions {
            let held = of_version(&self.totals.cards, version);
            parts.cards = write_parts(dir, "cards", version, &held, budget, |total| {
                Some(total.stats.clone())
            })?;
            parts.drills = write_parts(dir, "drills", version, &held, budget, |total| {
                Some(Drills::of(total)).filter(|drills| !drills.is_empty())
            })?;
            let thin = of_version(&self.thin, version);
            parts.thin = write_parts(dir, "thin", version, &thin, budget, |total| {
                Some(total.stats.clone())
            })?;
        }
        let rollups: Vec<(TotalsKey, &IndexMap<String, CardTotal>)> = self
            .rollups
            .iter()
            .map(|(key, cards)| (key.clone(), cards))
            .collect();
        let rollup_parts = split(&rollups, budget, |total| Some(total.clone()))?;
        for (n, part) in rollup_parts.iter().enumerate() {
            write_file(&dir.join(rollups_name(n)), &gzip(part)?)?;
        }
        let index = StatsIndex {
            format: STATS_FILES_FORMAT,
            generation: self.generation,
            batches: self.batches.clone(),
            records: (self.totals.records.iter())
                .map(|(key, records)| (key.clone(), *records))
                .collect(),
            game_totals: (self.totals.game_totals.iter())
                .map(|(key, total)| (key.clone(), total.clone()))
                .collect(),
            versions,
            rollups: rollup_parts.len(),
        };
        write_index(dir, &index)
    }
}

/// SPEC §11 R8150002: folds `records` into the directory at `dir` as `batch` (R1976000's SHA-256), once:
/// `None` if the directory folded `batch` before. Only the versions the records name are read and written
/// again, with the index; a record named twice in the batch is folded once, and the generation is bumped
/// when a record was folded. A directory with no index yet is begun.
pub fn fold_into_dir(
    dir: &Path,
    batch: &str,
    records: &[GameRecord],
) -> Result<Option<BatchFolded>, StoreError> {
    fold_into_dir_in(dir, batch, records, STATS_FILE_PART_BYTES)
}

/// As `fold_into_dir`, in parts of at most `budget` bytes before gzip.
pub fn fold_into_dir_in(
    dir: &Path,
    batch: &str,
    records: &[GameRecord],
    budget: usize,
) -> Result<Option<BatchFolded>, StoreError> {
    let mut index = read_index(dir)?.unwrap_or(StatsIndex {
        format: STATS_FILES_FORMAT,
        ..StatsIndex::default()
    });
    if index.batches.contains_key(batch) {
        return Ok(None);
    }
    let versions: IndexSet<String> = records.iter().map(|record| record.patch.clone()).collect();
    let mut held = StatsTotals {
        records: index.records.drain(..).collect(),
        game_totals: index.game_totals.drain(..).collect(),
        ..StatsTotals::default()
    };
    for version in &versions {
        let parts = index.versions.get(version).copied().unwrap_or_default();
        read_cards(dir, version, parts, &mut held.cards)?;
    }
    let mut seen: IndexSet<&str> = IndexSet::new();
    let mut folded = 0;
    for record in records {
        if !seen.insert(record.id.as_str()) {
            continue;
        }
        held.fold(record, true);
        folded += 1;
    }
    for version in &versions {
        let parts = index.versions.entry(version.clone()).or_default();
        for (kind, count) in [("cards", parts.cards), ("drills", parts.drills)] {
            for n in 0..count {
                let path = dir.join(part_name(kind, version, n));
                if path.exists() {
                    std::fs::remove_file(&path).map_err(io(&path))?;
                }
            }
        }
        let rows = of_version(&held.cards, version);
        parts.cards = write_parts(dir, "cards", version, &rows, budget, |total| {
            Some(total.stats.clone())
        })?;
        parts.drills = write_parts(dir, "drills", version, &rows, budget, |total| {
            Some(Drills::of(total)).filter(|drills| !drills.is_empty())
        })?;
    }
    index.records = held.records.into_iter().collect();
    index.game_totals = held.game_totals.into_iter().collect();
    index.batches.insert(batch.to_string(), folded);
    if folded > 0 {
        index.generation += 1;
    }
    write_index(dir, &index)?;
    Ok(Some(BatchFolded {
        folded,
        left_out: records.len() - folded,
    }))
}

/// R8150000: where a site's directory is read from: a local one (the commands) or the site's own static
/// assets (`DEV_TOTALS_URL`, the server).
#[derive(Clone, Debug)]
pub enum StatsFilesAt {
    Dir(PathBuf),
    Url { base: String, client: reqwest::Client },
}

impl StatsFilesAt {
    /// The files under `base`, an address ending in `/`, fetched with `client`.
    pub fn url(base: &str, client: reqwest::Client) -> StatsFilesAt {
        let base = if base.ends_with('/') {
            base.to_string()
        } else {
            format!("{base}/")
        };
        StatsFilesAt::Url { base, client }
    }

    /// R8150003: the files a setting names: an `http://` or `https://` address, else a local directory.
    pub fn at(setting: &str, client: reqwest::Client) -> StatsFilesAt {
        if setting.starts_with("https://") || setting.starts_with("http://") {
            StatsFilesAt::url(setting, client)
        } else {
            StatsFilesAt::Dir(PathBuf::from(setting))
        }
    }

    async fn get(&self, name: &str) -> Result<Vec<u8>, StoreError> {
        match self {
            StatsFilesAt::Dir(dir) => {
                let path = dir.join(name);
                tokio::fs::read(&path).await.map_err(io(&path))
            }
            StatsFilesAt::Url { base, client } => {
                let address = format!("{base}{name}");
                let answer = client
                    .get(&address)
                    .send()
                    .await
                    .and_then(reqwest::Response::error_for_status)
                    .map_err(|error| StoreError::from(format!("the statistics file {address}: {error}")))?;
                let body = answer
                    .bytes()
                    .await
                    .map_err(|error| StoreError::from(format!("the statistics file {address}: {error}")))?;
                Ok(body.to_vec())
            }
        }
    }

    /// R8150003: the directory's generation, off its stamp, checked for its format.
    pub async fn generation(&self) -> Result<i64, StoreError> {
        let stamp: StatsStamp = serde_json::from_slice(&self.get(STAMP_FILE).await?)?;
        check_format(stamp.format)?;
        Ok(stamp.generation)
    }

    /// The directory's index, checked for its format.
    pub async fn index(&self) -> Result<StatsIndex, StoreError> {
        let index: StatsIndex = serde_json::from_slice(&self.get(INDEX_FILE).await?)?;
        check_format(index.format)?;
        Ok(index)
    }

    /// One part, read off the runtime: gunzipping and parsing one is a CPU's work of a second.
    async fn part<T: DeserializeOwned + Send + 'static>(
        &self,
        name: String,
    ) -> Result<PartRows<T>, StoreError> {
        let bytes = self.get(&name).await?;
        tokio::task::spawn_blocking(move || decode::<T>(&bytes))
            .await
            .map_err(|error| StoreError::from(format!("reading {name} stopped: {error}")))?
    }

    /// R8150000: `query`'s totals, as `StatsTables::read` answers them, a version at a time: its parts are
    /// read, filed into the answer and let go before the next version's.
    pub async fn read(&self, query: &StatsTotalsQuery) -> Result<StatsTotals, StoreError> {
        if !reads_dev(query) {
            return Ok(StatsTotals::default());
        }
        let index = self.index().await?;
        let records = StatsTotals {
            records: index.records.iter().cloned().collect(),
            game_totals: index.game_totals.iter().cloned().collect(),
            ..StatsTotals::default()
        };
        let none = CardRowsByKey::new();
        let mut totals = totals_read(
            &records,
            &none,
            &none,
            &StatsTotalsQuery {
                cards: CardRows::None,
                ..query.clone()
            },
        );
        if query.cards == CardRows::None {
            return Ok(totals);
        }
        let reads_rollups = query.cards.reads_rollups(query.patch.as_deref());
        let mut rollups: IndexMap<String, CardRowsByKey> = IndexMap::new();
        if reads_rollups {
            for n in 0..index.rollups {
                for (key, cards) in self.part::<CardTotal>(rollups_name(n)).await? {
                    let into = rollups
                        .entry(key.patch.clone())
                        .or_default()
                        .entry(key)
                        .or_default();
                    for (card, total) in cards {
                        add_card_total(into, card, total);
                    }
                }
            }
        }
        let only: Option<IndexSet<String>> =
            query.cards.patches().map(|patches| patches.into_iter().collect());
        let versions: IndexSet<String> = index.versions.keys().chain(rollups.keys()).cloned().collect();
        for version in versions {
            if query.patch.as_deref().is_some_and(|asked| asked != version)
                || only.as_ref().is_some_and(|only| !only.contains(&version))
            {
                continue;
            }
            let parts = index.versions.get(&version).copied().unwrap_or_default();
            let mut held = StatsTotals::default();
            for n in 0..parts.cards {
                for (key, cards) in self.part::<CardStats>(part_name("cards", &version, n)).await? {
                    let into = held.cards.entry(key).or_default();
                    for (card, stats) in cards {
                        add_card_total(into, card, with_stats(stats));
                    }
                }
            }
            if query.drills {
                for n in 0..parts.drills {
                    for (key, cards) in self.part::<Drills>(part_name("drills", &version, n)).await? {
                        let into = held.cards.entry(key).or_default();
                        for (card, drills) in cards {
                            put_drills(into, card, drills);
                        }
                    }
                }
            }
            let mut thin = CardRowsByKey::new();
            if !reads_rollups {
                for n in 0..parts.thin {
                    for (key, cards) in self.part::<CardStats>(part_name("thin", &version, n)).await? {
                        let into = thin.entry(key).or_default();
                        for (card, stats) in cards {
                            add_card_total(into, card, with_stats(stats));
                        }
                    }
                }
            }
            let rolled = rollups.shift_remove(&version).unwrap_or_default();
            let filed = totals_read(&held, &rolled, &thin, query);
            for (key, cards) in filed.cards {
                let into = totals.cards.entry(key).or_default();
                for (card, total) in cards {
                    add_card_total(into, card, total);
                }
            }
        }
        Ok(totals)
    }
}

/// The directory's index, checked for its format; `None` with none yet.
fn read_index(dir: &Path) -> Result<Option<StatsIndex>, StoreError> {
    let path = dir.join(INDEX_FILE);
    if !path.exists() {
        return Ok(None);
    }
    let index: StatsIndex = serde_json::from_slice(&read_file(&path)?)?;
    check_format(index.format)?;
    Ok(Some(index))
}

/// Adds a version's card totals, breakdowns and drills, into `into`.
fn read_cards(
    dir: &Path,
    version: &str,
    parts: VersionParts,
    into: &mut CardRowsByKey,
) -> Result<(), StoreError> {
    for n in 0..parts.cards {
        for (key, cards) in decode::<CardStats>(&read_file(&dir.join(part_name("cards", version, n)))?)? {
            let held = into.entry(key).or_default();
            for (card, stats) in cards {
                add_card_total(held, card, with_stats(stats));
            }
        }
    }
    for n in 0..parts.drills {
        for (key, cards) in decode::<Drills>(&read_file(&dir.join(part_name("drills", version, n)))?)? {
            let held = into.entry(key).or_default();
            for (card, drills) in cards {
                put_drills(held, card, drills);
            }
        }
    }
    Ok(())
}

fn read_file(path: &Path) -> Result<Vec<u8>, StoreError> {
    std::fs::read(path).map_err(io(path))
}

/// SPEC §11 R8150003: where the totals are read: the database's alone, or with `dev` a site's files, the
/// development lanes' from them and the live games' from the database.
#[derive(Clone)]
pub struct TotalsSource {
    pub db: Db,
    pub dev: Option<StatsFilesAt>,
}

impl From<&Db> for TotalsSource {
    fn from(db: &Db) -> TotalsSource {
        TotalsSource::db(db.clone())
    }
}

impl TotalsSource {
    /// The database's totals alone, every source among them.
    pub fn db(db: Db) -> TotalsSource {
        TotalsSource { db, dev: None }
    }

    /// R8150003: `query`'s totals. With files, the development lanes' are read from them first and the live
    /// games' (and decklists') from the database added in: no key holds both, so the sum is each side's
    /// answer whole. A read of one source reads only its side.
    pub async fn load(&self, query: &StatsTotalsQuery) -> Result<StatsTotals, StoreError> {
        let Some(dev) = &self.dev else {
            return self.db_read(query).await;
        };
        let sources = sources_of(query.source);
        let mut totals = if sources.contains(&GameSource::Dev) {
            dev.read(query).await?
        } else {
            StatsTotals::default()
        };
        if sources.contains(&GameSource::Live) {
            let live = self
                .db_read(&StatsTotalsQuery {
                    source: SourceFilter::Live,
                    ..query.clone()
                })
                .await?;
            totals.add(&live);
        }
        Ok(totals)
    }

    /// R8150003 (R5364000): the generation the kept answers are keyed by: the database's, plus the files'
    /// when they are read. Each only grows, so a fold on either side changes the sum and no sum comes back.
    pub async fn generation(&self) -> Result<i64, StoreError> {
        let mut tx = self.db.begin(None).await?;
        let held = tx.stats_totals_generation().await?;
        tx.commit().await?;
        match &self.dev {
            Some(dev) => Ok(held + dev.generation().await?),
            None => Ok(held),
        }
    }

    /// R8150003: a command's source: the database, and the files `DEV_TOTALS_URL` names when it is set.
    pub fn with_env(db: Db) -> TotalsSource {
        let dev = std::env::var(DEV_TOTALS_URL)
            .ok()
            .map(|setting| setting.trim().to_string())
            .filter(|setting| !setting.is_empty())
            .map(|setting| StatsFilesAt::at(&setting, reqwest::Client::new()));
        TotalsSource { db, dev }
    }

    async fn db_read(&self, query: &StatsTotalsQuery) -> Result<StatsTotals, StoreError> {
        let mut tx = self.db.begin(None).await?;
        let totals = tx.stats_totals_load(query).await?;
        tx.commit().await?;
        Ok(totals)
    }
}

/// Whether `query` reads development games at all: the files hold no live game.
fn reads_dev(query: &StatsTotalsQuery) -> bool {
    sources_of(query.source).contains(&GameSource::Dev)
}

fn check_format(format: u32) -> Result<(), StoreError> {
    if format == STATS_FILES_FORMAT {
        Ok(())
    } else {
        Err(StoreError::from(format!(
            "the statistics files are in format {format}, and this build reads format {STATS_FILES_FORMAT} (R8150000)"
        )))
    }
}

fn part_name(kind: &str, version: &str, n: usize) -> String {
    format!("{kind}/{version}.{n}.json.gz")
}

fn rollups_name(n: usize) -> String {
    format!("rollups.{n}.json.gz")
}

/// A card's total holding `stats` and no drill-down.
fn with_stats(stats: CardStats) -> CardTotal {
    CardTotal {
        stats,
        ..CardTotal::new("")
    }
}

/// Puts `drills` into `card`'s total in `into`, made with empty breakdowns if absent.
fn put_drills(into: &mut IndexMap<String, CardTotal>, card: String, drills: Drills) {
    let total = into.entry(card.clone()).or_insert_with(|| CardTotal::new(&card));
    total.turns = drills.turns;
    total.co = drills.co;
    total.radiant = drills.radiant;
    total.normal = drills.normal;
}

/// `rows`' keys of `version`.
fn of_version<'a>(
    rows: &'a CardRowsByKey,
    version: &str,
) -> Vec<(TotalsKey, &'a IndexMap<String, CardTotal>)> {
    rows.iter()
        .filter(|(key, _)| key.patch == version)
        .map(|(key, cards)| (key.clone(), cards))
        .collect()
}

/// `rows` as parts of at most `budget` bytes of JSON, each card's value `pick` gives (none: left out). A
/// key whose cards pass the budget goes on in the next part; a part holds one card at least.
fn split<T: Serialize>(
    rows: &[(TotalsKey, &IndexMap<String, CardTotal>)],
    budget: usize,
    pick: impl Fn(&CardTotal) -> Option<T>,
) -> Result<Vec<Vec<u8>>, StoreError> {
    let mut parts: Vec<Vec<u8>> = Vec::new();
    let mut part: PartRows<T> = Vec::new();
    let mut bytes = 0;
    for (key, cards) in rows {
        let key_bytes = serde_json::to_vec(key)?.len();
        for (card, total) in cards.iter() {
            let Some(value) = pick(total) else {
                continue;
            };
            let card_bytes = serde_json::to_vec(&value)?.len() + card.len();
            if bytes > 0 && bytes + card_bytes > budget {
                parts.push(serde_json::to_vec(&part)?);
                part.clear();
                bytes = 0;
            }
            if part.last().is_none_or(|(held, _)| held != key) {
                part.push((key.clone(), IndexMap::new()));
                bytes += key_bytes;
            }
            if let Some((_, into)) = part.last_mut() {
                into.insert(card.clone(), value);
            }
            bytes += card_bytes;
        }
    }
    if !part.is_empty() {
        parts.push(serde_json::to_vec(&part)?);
    }
    Ok(parts)
}

/// Writes one version's file of `kind` as parts; answers how many.
fn write_parts<T: Serialize>(
    dir: &Path,
    kind: &str,
    version: &str,
    rows: &[(TotalsKey, &IndexMap<String, CardTotal>)],
    budget: usize,
    pick: impl Fn(&CardTotal) -> Option<T>,
) -> Result<usize, StoreError> {
    let parts = split(rows, budget, pick)?;
    for (n, part) in parts.iter().enumerate() {
        write_file(&dir.join(part_name(kind, version, n)), &gzip(part)?)?;
    }
    Ok(parts.len())
}

fn gzip(json: &[u8]) -> Result<Vec<u8>, StoreError> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder
        .write_all(json)
        .and_then(|()| encoder.finish())
        .map_err(|error| StoreError::from(format!("gzip: {error}")))
}

fn decode<T: DeserializeOwned>(gzipped: &[u8]) -> Result<PartRows<T>, StoreError> {
    let mut json = Vec::new();
    GzDecoder::new(gzipped)
        .read_to_end(&mut json)
        .map_err(|error| StoreError::from(format!("gunzip: {error}")))?;
    Ok(serde_json::from_slice(&json)?)
}

/// The index, then its stamp (R8150003), last of a directory's files.
fn write_index(dir: &Path, index: &StatsIndex) -> Result<(), StoreError> {
    write_file(&dir.join(INDEX_FILE), &serde_json::to_vec(index)?)?;
    let stamp = StatsStamp {
        format: index.format,
        generation: index.generation,
    };
    write_file(&dir.join(STAMP_FILE), &serde_json::to_vec(&stamp)?)
}

fn write_file(path: &Path, bytes: &[u8]) -> Result<(), StoreError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(io(parent))?;
    }
    std::fs::write(path, bytes).map_err(io(path))
}

fn io(path: &Path) -> impl Fn(std::io::Error) -> StoreError + '_ {
    move |error| StoreError::from(format!("{}: {error}", path.display()))
}
