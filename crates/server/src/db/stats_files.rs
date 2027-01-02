//! SPEC §11 R8150000: the development lanes' card statistics as a directory of gzipped JSON parts, each at
//! most `STATS_FILE_PART_BYTES` before gzip; crates/server/README.md lays it out. `StatsTables` reads one
//! whole, `StatsFilesAt::read` a version at a time, both as `store::totals_read` does, and `TotalsSource`
//! (R8150003) adds the files' development games to the database's live ones.

use std::fmt;
use std::io::{Read, Write};
use std::marker::PhantomData;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use indexmap::{IndexMap, IndexSet};
use serde::de::{
    self, DeserializeOwned, DeserializeSeed, Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor,
};
use serde::{Deserialize, Serialize};

use jackioh_engine::wire::{
    CardStats, CardTotal, CoCount, DrillCount, FaceDrills, GameRecord, GameSource, GameTotal, RecordsKey,
    SourceFilter, Sparse, StatsTotals, TotalsKey, sources_of,
};

use crate::config::{STATS_FILE_PART_BYTES, STATS_FILE_TIMEOUT_SECONDS, STATS_FILES_FORMAT};
use crate::db::store::{
    BatchFolded, CardRows, CardRowsByKey, Db, StatsTotalsQuery, StoreError, add_card_total,
    drop_cards_tab_parts, totals_read,
};
use crate::env::DEV_TOTALS_URL;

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
    pub format: u32,
    /// Bumped by each fold that folds a record, so the kept answers (R5364000) are worked out again.
    pub generation: i64,
    /// Each batch folded (R1976000's SHA-256 of the file or the name) and how many records it folded.
    pub batches: IndexMap<String, usize>,
    pub records: Vec<(RecordsKey, i64)>,
    pub game_totals: Vec<(RecordsKey, GameTotal)>,
    pub versions: IndexMap<String, VersionParts>,
    pub rollups: usize,
}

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

    /// As `write_dir`, in parts of at most `budget` bytes; a version's old parts are taken away first.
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

/// SPEC §11 R8150002: folds `records` into `dir` as `batch` once (`None` if folded before), rewriting only
/// the versions they name; the generation is bumped when a record was folded.
pub fn fold_into_dir(
    dir: &Path,
    batch: &str,
    records: &[GameRecord],
) -> Result<Option<BatchFolded>, StoreError> {
    fold_into_dir_in(dir, batch, records, STATS_FILE_PART_BYTES)
}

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

/// R8150000: a local directory (the commands) or the site's static files (`DEV_TOTALS_URL`, the server).
#[derive(Clone, Debug)]
pub enum StatsFilesAt {
    Dir(PathBuf),
    Url { base: String, client: reqwest::Client },
}

impl StatsFilesAt {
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
                    // Runs until the body is read, so a peer gone quiet mid-file fails the read too.
                    .timeout(Duration::from_secs(STATS_FILE_TIMEOUT_SECONDS))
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

    pub async fn index(&self) -> Result<StatsIndex, StoreError> {
        let index: StatsIndex = serde_json::from_slice(&self.get(INDEX_FILE).await?)?;
        check_format(index.format)?;
        Ok(index)
    }

    /// One part as `keep` keeps it, read off the runtime: gunzipping and parsing one is a CPU's work of a
    /// second.
    async fn part<T: PartRow>(&self, name: String, keep: &Arc<Keep>) -> Result<PartRows<T>, StoreError> {
        let bytes = self.get(&name).await?;
        let keep = Arc::clone(keep);
        tokio::task::spawn_blocking(move || decode_kept::<T>(&bytes, &keep))
            .await
            .map_err(|error| StoreError::from(format!("reading {name} stopped: {error}")))?
    }

    /// R8150000: `query`'s totals as `StatsTables::read` answers them, read a version at a time.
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
        let keep = Arc::new(Keep::of(query));
        let mut rollups: IndexMap<String, CardRowsByKey> = IndexMap::new();
        if reads_rollups {
            for n in 0..index.rollups {
                for (key, cards) in self.part::<CardTotal>(rollups_name(n), &keep).await? {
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
                for (key, cards) in self
                    .part::<CardStats>(part_name("cards", &version, n), &keep)
                    .await?
                {
                    let into = held.cards.entry(key).or_default();
                    for (card, stats) in cards {
                        add_card_total(into, card, with_stats(stats));
                    }
                }
            }
            if query.drills {
                for n in 0..parts.drills {
                    for (key, cards) in self
                        .part::<Drills>(part_name("drills", &version, n), &keep)
                        .await?
                    {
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
                    for (key, cards) in self
                        .part::<CardStats>(part_name("thin", &version, n), &keep)
                        .await?
                    {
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

fn read_index(dir: &Path) -> Result<Option<StatsIndex>, StoreError> {
    let path = dir.join(INDEX_FILE);
    if !path.exists() {
        return Ok(None);
    }
    let index: StatsIndex = serde_json::from_slice(&read_file(&path)?)?;
    check_format(index.format)?;
    Ok(Some(index))
}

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

    /// R8150003: `query`'s totals: the development lanes' from the files, the rest from the database. No key
    /// holds both, so the sum is each side's answer whole.
    pub async fn load(&self, query: &StatsTotalsQuery) -> Result<StatsTotals, StoreError> {
        self.load_with(query, true).await
    }

    /// SPEC §11 R8340004: as `load`, with no card total off the files: their records and game totals whole.
    pub async fn load_live_cards(&self, query: &StatsTotalsQuery) -> Result<StatsTotals, StoreError> {
        self.load_with(query, false).await
    }

    async fn load_with(&self, query: &StatsTotalsQuery, dev_cards: bool) -> Result<StatsTotals, StoreError> {
        let Some(dev) = &self.dev else {
            return self.db_read(query).await;
        };
        let sources = sources_of(query.source);
        let mut totals = if sources.contains(&GameSource::Dev) {
            let cards = if dev_cards {
                query.cards.clone()
            } else {
                CardRows::None
            };
            dev.read(&StatsTotalsQuery {
                cards,
                ..query.clone()
            })
            .await?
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

    /// R8150003 (R5364000): the database's generation plus the files'; each only grows, so the sum moves.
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

fn of_version<'a>(
    rows: &'a CardRowsByKey,
    version: &str,
) -> Vec<(TotalsKey, &'a IndexMap<String, CardTotal>)> {
    rows.iter()
        .filter(|(key, _)| key.patch == version)
        .map(|(key, cards)| (key.clone(), cards))
        .collect()
}

/// `rows` as parts of at most `budget` bytes of JSON (a part holds one card at least), `pick`ing each value.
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

fn decode<T: PartRow>(gzipped: &[u8]) -> Result<PartRows<T>, StoreError> {
    decode_kept(gzipped, &Keep::all())
}

/// SPEC §11 R8340003: a part as `keep` keeps it (`Kept`).
fn decode_kept<T: PartRow>(gzipped: &[u8], keep: &Keep) -> Result<PartRows<T>, StoreError> {
    let mut json = Vec::new();
    // Unmade, the read grows it as it would have.
    let _ = json.try_reserve_exact(gunzipped_len(gzipped));
    GzDecoder::new(gzipped)
        .read_to_end(&mut json)
        .map_err(|error| StoreError::from(format!("gunzip: {error}")))?;
    let mut parsed = serde_json::Deserializer::from_slice(&json);
    let part = Kept {
        keep,
        row: PhantomData,
    }
    .deserialize(&mut parsed)?;
    parsed.end()?;
    Ok(part)
}

/// SPEC §11 R8340003: what a read keeps of a part's rows: the cards `rows` files, and neither the Cards
/// tab's parts (R8340001) unless it reads them nor the drills unless it reads them.
struct Keep {
    rows: CardRows,
    cards_tab: bool,
    drills: bool,
}

impl Keep {
    /// Every row whole, a command's.
    fn all() -> Keep {
        Keep {
            rows: CardRows::All,
            cards_tab: true,
            drills: true,
        }
    }

    fn of(query: &StatsTotalsQuery) -> Keep {
        Keep {
            rows: query.cards.clone(),
            cards_tab: query.cards.reads_cards_tab_parts(),
            drills: query.drills,
        }
    }
}

/// SPEC §11 R8340003: a part's length gunzipped, off gzip's trailer (RFC 1952's ISIZE), so its buffer is
/// made once, never doubled from half of it. Parts run a little past `STATS_FILE_PART_BYTES`.
fn gunzipped_len(gzipped: &[u8]) -> usize {
    let isize = gzipped
        .last_chunk::<4>()
        .map_or(0, |isize| u32::from_le_bytes(*isize));
    usize::try_from(isize).unwrap_or(0)
}

/// A part's row: a card's totals, or its drills.
trait PartRow: DeserializeOwned + Send + 'static {
    fn drop_unkept(&mut self, keep: &Keep);
}

impl PartRow for CardStats {
    fn drop_unkept(&mut self, keep: &Keep) {
        if !keep.cards_tab {
            drop_cards_tab_parts(self);
        }
    }
}

impl PartRow for CardTotal {
    fn drop_unkept(&mut self, keep: &Keep) {
        self.stats.drop_unkept(keep);
        if !keep.drills {
            self.turns = IndexMap::new();
            self.co = IndexMap::new();
            self.radiant = Sparse::default();
            self.normal = Sparse::default();
        }
    }
}

impl PartRow for Drills {
    fn drop_unkept(&mut self, _: &Keep) {}
}

/// SPEC §11 R8340003: a part's rows as `keep` keeps them, each card it drops skipped as it is parsed, so no
/// read holds a part whole.
struct Kept<'a, T> {
    keep: &'a Keep,
    row: PhantomData<T>,
}

impl<T> Kept<'_, T> {
    fn again(&self) -> Kept<'_, T> {
        Kept {
            keep: self.keep,
            row: PhantomData,
        }
    }
}

struct KeptRow<'a, T>(Kept<'a, T>);

struct KeptCards<'a, 'p, T>(Kept<'a, T>, &'p str);

impl<'de, T: PartRow> DeserializeSeed<'de> for Kept<'_, T> {
    type Value = PartRows<T>;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<PartRows<T>, D::Error> {
        deserializer.deserialize_seq(self)
    }
}

impl<'de, T: PartRow> Visitor<'de> for Kept<'_, T> {
    type Value = PartRows<T>;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("a part's rows")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<PartRows<T>, A::Error> {
        let mut rows = Vec::new();
        while let Some(row) = seq.next_element_seed(KeptRow(self.again()))? {
            rows.push(row);
        }
        Ok(rows)
    }
}

impl<'de, T: PartRow> DeserializeSeed<'de> for KeptRow<'_, T> {
    type Value = (TotalsKey, IndexMap<String, T>);

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        deserializer.deserialize_tuple(2, self)
    }
}

impl<'de, T: PartRow> Visitor<'de> for KeptRow<'_, T> {
    type Value = (TotalsKey, IndexMap<String, T>);

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("a key and its cards")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        let key: TotalsKey = seq
            .next_element()?
            .ok_or_else(|| de::Error::invalid_length(0, &self))?;
        let cards = seq
            .next_element_seed(KeptCards(self.0.again(), &key.patch))?
            .ok_or_else(|| de::Error::invalid_length(1, &self))?;
        Ok((key, cards))
    }
}

impl<'de, T: PartRow> DeserializeSeed<'de> for KeptCards<'_, '_, T> {
    type Value = IndexMap<String, T>;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        deserializer.deserialize_map(self)
    }
}

impl<'de, T: PartRow> Visitor<'de> for KeptCards<'_, '_, T> {
    type Value = IndexMap<String, T>;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("cards' totals by card")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let KeptCards(kept, patch) = self;
        let mut cards = IndexMap::new();
        while let Some(card) = map.next_key::<String>()? {
            if kept.keep.rows.file(patch, &card).is_none() {
                map.next_value::<IgnoredAny>()?;
                continue;
            }
            let mut row: T = map.next_value()?;
            row.drop_unkept(kept.keep);
            cards.insert(card, row);
        }
        Ok(cards)
    }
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

#[cfg(test)]
mod tests {
    use jackioh_engine::wire::{FaceTally, GameMode, Pilot, Tally};

    use super::*;
    use crate::db::store::CardFolds;

    fn key() -> TotalsKey {
        TotalsKey {
            patch: "v0.2.4".to_owned(),
            source: GameSource::Dev,
            mode: GameMode::Random,
            pilot: Pilot::Ai,
        }
    }

    /// A total holding every part a read may drop: choices, a made card's turns and drills.
    fn total(card: &str) -> CardTotal {
        let mut total = CardTotal::new(card);
        let tally = Tally {
            games: 4,
            wins: 2,
            draws: 1,
        };
        total.stats.played = tally;
        total.stats.choices.get_mut().variants.insert(
            "first".to_owned(),
            FaceTally {
                radiant: tally,
                normal: tally,
            },
        );
        total
            .stats
            .swing
            .get_mut()
            .made_acting
            .insert("core-002".to_owned(), 3);
        total.turns.insert(5, DrillCount { games: 2, wins: 1 });
        total
    }

    fn folded(drills: bool) -> StatsTotalsQuery {
        StatsTotalsQuery {
            source: SourceFilter::All,
            mode: None,
            patch: None,
            drills,
            cards: CardRows::Folds(CardFolds {
                versions: ["v0.2.4".to_owned()].into_iter().collect(),
                shared: vec![(0, 0)],
                plays: Some(["core-001".to_owned()].into_iter().collect()),
                ..CardFolds::default()
            }),
        }
    }

    #[test]
    fn r8340003_a_part_parses_as_the_read_keeps_it() {
        let part: PartRows<CardTotal> = vec![(
            key(),
            ["core-001", "t-1:core-001"]
                .into_iter()
                .map(|card| (card.to_owned(), total(card)))
                .collect(),
        )];
        let gzipped = gzip(&serde_json::to_vec(&part).expect("a part")).expect("gzipped");
        assert_eq!(decode::<CardTotal>(&gzipped).expect("whole"), part);

        let kept = decode_kept::<CardTotal>(&gzipped, &Keep::of(&folded(false))).expect("kept");
        let mut only = total("core-001");
        drop_cards_tab_parts(&mut only.stats);
        only.turns = IndexMap::new();
        assert_eq!(
            kept,
            vec![(key(), IndexMap::from([("core-001".to_owned(), only.clone())]))]
        );
        assert!(
            only.stats.choices.is_empty()
                && only
                    .stats
                    .swing
                    .get()
                    .is_none_or(|swing| swing.made_acting.is_empty())
        );

        let with_drills = decode_kept::<CardTotal>(&gzipped, &Keep::of(&folded(true))).expect("kept");
        assert_eq!(with_drills[0].1["core-001"].turns, total("core-001").turns);
    }
}
