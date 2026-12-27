//! R2173000, R2173001 (R1846003's obligation): the BUSTED and complicated lists (R1846000) read off a
//! tree's card scripts by `jackioh_cards::code_lines`, the counter `build.rs` compiles the build's lists
//! with. `patches ship` keeps each version's in `card_metrics/<version>.json`, and `classify` counts a
//! card moved across a threshold as a change to how those cards play. R5558000: and the Involved and
//! Standard level lists and the simple list (R5239009), by the bounds `config.rs` states. R8784000: a card
//! of a series is read with its series' body, on either reader.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{Context as _, Result, bail};
use jackioh_cards::code_lines::{
    CardCode, SERIES_FOLDER, card_code, code_lines, reads_card_lists, reads_win_rate_record, series_of,
};
use serde::{Deserialize, Serialize};

use crate::classify::script_id;
use crate::patches::patches_io::{Catalog, table_path};

pub(crate) const LISTS_DIR: &str = "card_metrics";

const SCRIPTS_REL: &str = "crates/cards/src/scripts";
const CONFIG_REL: &str = "crates/engine/src/config.rs";

/// A version's `card_metrics/<version>.json`: its BUSTED and complicated catalog ids, each sorted.
/// R5558000: and its Involved, Standard and simple ids where kept; without them it reads and writes as
/// before, byte for byte.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct CardLists {
    pub busted: Vec<String>,
    pub complicated: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub involved: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub standard: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub simple: Option<Vec<String>>,
}

impl CardLists {
    /// R5558000: each list, `None` where not kept (the two are always kept).
    fn each(&self) -> [Option<&Vec<String>>; 5] {
        [
            Some(&self.busted),
            Some(&self.complicated),
            self.involved.as_ref(),
            self.standard.as_ref(),
            self.simple.as_ref(),
        ]
    }

    fn each_mut(&mut self) -> [Option<&mut Vec<String>>; 5] {
        [
            Some(&mut self.busted),
            Some(&mut self.complicated),
            self.involved.as_mut(),
            self.standard.as_mut(),
            self.simple.as_mut(),
        ]
    }

    /// R2173001: only the ids `keep` keeps, in every list kept.
    pub fn retain(&mut self, keep: impl Fn(&str) -> bool) {
        for list in self.each_mut().into_iter().flatten() {
            list.retain(|id| keep(id));
        }
    }

    /// R2173001, R5558000: whether a card moved: a list both sides keep differs.
    pub fn moved_from(&self, before: &CardLists) -> bool {
        self.each()
            .into_iter()
            .zip(before.each())
            .any(|pair| matches!(pair, (Some(after), Some(before)) if after != before))
    }
}

/// R8784000: the module of the series file at `path` (from the repository's root), `None` for any other.
pub(crate) fn series_name(path: &str) -> Option<&str> {
    path.strip_prefix(SCRIPTS_REL)?
        .strip_prefix('/')?
        .strip_prefix(SERIES_FOLDER)?
        .strip_prefix('/')?
        .strip_suffix(".rs")
}

/// One tree's card files and, R8784000, its series files by module name (none before the first).
#[derive(Default)]
pub(crate) struct Sources {
    pub cards: Vec<String>,
    pub series: BTreeMap<String, String>,
}

impl Sources {
    /// `path` runs from the repository's root.
    fn add(&mut self, path: &str, text: String) {
        match series_name(path) {
            Some(name) => {
                self.series.insert(name.to_string(), text);
            }
            None => self.cards.push(text),
        }
    }

    /// The working tree's, each set's folder in turn; none where there is no scripts folder.
    pub fn working(repo_root: &Path) -> Result<Sources> {
        let mut sources = Sources::default();
        let dir = repo_root.join(SCRIPTS_REL);
        if !dir.is_dir() {
            return Ok(sources);
        }
        for set in fs::read_dir(&dir).with_context(|| format!("{} cannot be read", dir.display()))? {
            let set = set?.path();
            if !set.is_dir() {
                continue;
            }
            for file in fs::read_dir(&set).with_context(|| format!("{} cannot be read", set.display()))? {
                let file = file?.path();
                if file.extension().is_some_and(|extension| extension == "rs") {
                    let text = fs::read_to_string(&file)
                        .with_context(|| format!("{} cannot be read", file.display()))?;
                    let path = file.strip_prefix(repo_root).unwrap_or(&file);
                    sources.add(&path.to_string_lossy(), text);
                }
            }
        }
        Ok(sources)
    }

    pub fn at_rev(root: &Path, rev: &str) -> Result<Sources> {
        let names = crate::patches::git(
            root,
            &["ls-tree", "-r", "--name-only", rev, "--", SCRIPTS_REL],
            &[],
        )?;
        let paths: Vec<&str> = names.lines().filter(|path| path.ends_with(".rs")).collect();
        let mut sources = Sources::default();
        if paths.is_empty() {
            return Ok(sources);
        }
        let wanted: Vec<String> = paths.iter().map(|path| format!("{rev}:{path}")).collect();
        for (path, text) in paths.iter().zip(batch(root, &wanted)?) {
            sources.add(path, text);
        }
        Ok(sources)
    }

    /// Each card's id and its code (R8784000).
    pub fn code(&self) -> Result<Vec<(String, CardCode)>> {
        self.cards
            .iter()
            .filter_map(|source| Some((script_id(source)?, source)))
            .map(|(id, source)| match card_code(source, &self.series) {
                Ok(code) => Ok((id, code)),
                Err(problem) => bail!("{id}: {problem}"),
            })
            .collect()
    }

    /// R8784000: the cards that name each series.
    pub fn by_series(&self) -> Result<BTreeMap<String, BTreeSet<String>>> {
        let mut named: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for source in &self.cards {
            let Some(id) = script_id(source) else {
                continue;
            };
            if let Some(name) = series_of(source).map_err(|problem| anyhow::anyhow!("{id}: {problem}"))? {
                named.entry(name).or_default().insert(id);
            }
        }
        Ok(named)
    }
}

/// R8784000: the code of the card file at `path`, its series read beside its set's folder.
pub(crate) fn code_at(path: &Path) -> Result<CardCode> {
    let read =
        |path: &Path| fs::read_to_string(path).with_context(|| format!("{} cannot be read", path.display()));
    let source = read(path)?;
    let named = series_of(&source).map_err(|problem| anyhow::anyhow!("{}: {problem}", path.display()))?;
    let mut series = BTreeMap::new();
    if let Some(name) = named {
        let folder = path.parent().and_then(Path::parent).unwrap_or(Path::new("."));
        let text = read(&folder.join(SERIES_FOLDER).join(format!("{name}.rs")))?;
        series.insert(name, text);
    }
    card_code(&source, &series).map_err(|problem| anyhow::anyhow!("{}: {problem}", path.display()))
}

/// One tree's card scripts as the lists see them: each entry's code lines, the cards whose script reads
/// the lists (and, R3882000, the win rates of record), and the thresholds as that tree states them
/// (R5558000: `None` where `config.rs` does not).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Scripts {
    pub counts: BTreeMap<String, usize>,
    pub readers: BTreeSet<String>,
    pub record_readers: BTreeSet<String>,
    /// R8784000: the cards that name each series.
    pub series: BTreeMap<String, BTreeSet<String>>,
    pub busted_over: usize,
    pub complicated_over: usize,
    /// R5239009: `SIMPLE_CODE_LINES`.
    pub simple_at_most: Option<usize>,
    /// R5558000: `SIMPLE_LEVEL_CODE_LINES`.
    pub simple_level_at_most: Option<usize>,
    /// R5558000: `STANDARD_LEVEL_CODE_LINES`.
    pub standard_at_most: Option<usize>,
}

impl Scripts {
    pub fn read(sources: &Sources, catalog: &Catalog, config: &str) -> Result<Scripts> {
        let mut scripts = Scripts {
            busted_over: threshold(config, "BUSTED_CODE_LINES")?,
            complicated_over: threshold(config, "COMPLICATED_CODE_LINES")?,
            simple_at_most: threshold(config, "SIMPLE_CODE_LINES").ok(),
            simple_level_at_most: threshold(config, "SIMPLE_LEVEL_CODE_LINES").ok(),
            standard_at_most: threshold(config, "STANDARD_LEVEL_CODE_LINES").ok(),
            series: sources.by_series()?,
            ..Scripts::default()
        };
        for (id, code) in sources.code()? {
            if !catalog.contains_key(&id) {
                continue;
            }
            scripts.counts.insert(id.clone(), code_lines(&code.body));
            if reads_win_rate_record(&code.flagged) {
                scripts.record_readers.insert(id.clone());
            }
            if reads_card_lists(&code.flagged) {
                scripts.readers.insert(id);
            }
        }
        Ok(scripts)
    }

    /// The lists these counts make: more code lines than each threshold (R1846000). R5558000: and, where
    /// stated, the Involved and Standard levels and the simple cards (at most `SIMPLE_CODE_LINES`).
    pub fn lists(&self) -> CardLists {
        let between = |over: usize, at_most: usize| -> Vec<String> {
            self.counts
                .iter()
                .filter(|(_, count)| **count > over && **count <= at_most)
                .map(|(id, _)| id.clone())
                .collect()
        };
        let levels = self.simple_level_at_most.zip(self.standard_at_most);
        CardLists {
            busted: between(self.busted_over, usize::MAX),
            complicated: between(self.complicated_over, usize::MAX),
            involved: levels.map(|(_, standard)| between(standard, self.complicated_over)),
            standard: levels.map(|(simple, standard)| between(simple, standard)),
            simple: self.simple_at_most.map(|at_most| self.at_most(at_most)),
        }
    }

    pub fn at_most(&self, lines: usize) -> Vec<String> {
        self.counts
            .iter()
            .filter(|(_, count)| **count <= lines)
            .map(|(id, _)| id.clone())
            .collect()
    }
}

/// R5558000: the first version whose lists keep the simple list (R5239009): the first holding FvH #114
/// Kethspiracy, which reads it.
pub(crate) const SIMPLE_LISTS_FROM: &str = "v0.7.0";

/// R5558000, R646, R5289000: a lists file's text as it shipped, the BUSTED and complicated lists alone,
/// which the blob `shipped.json` holds hashes (either of R5289000's forms) once the simple list is added.
#[cfg(test)]
pub(crate) fn shipped_form(text: &str) -> Result<String> {
    let lists: CardLists = serde_json::from_str(text).context("a lists file is { busted, complicated }")?;
    Ok(crate::patches::js::stringify_records(
        &CardLists {
            busted: lists.busted,
            complicated: lists.complicated,
            ..CardLists::default()
        },
        crate::format_json::CARD_LISTS_DEPTH,
    ))
}

/// One of the engine's `pub const NAME: usize = N;` lines in a `config.rs`.
fn threshold(config: &str, name: &str) -> Result<usize> {
    let head = format!("pub const {name}: usize =");
    config
        .lines()
        .find_map(|line| {
            let rest = line.trim().strip_prefix(head.as_str())?;
            rest.trim()
                .strip_suffix(';')?
                .trim()
                .replace('_', "")
                .parse()
                .ok()
        })
        .with_context(|| format!("{CONFIG_REL} has no `pub const {name}: usize = N;` line"))
}

/// The file holding the lists `version` shipped with, through `card_metrics/versions.json` (R5268001).
pub(crate) fn lists_path(version: &str, dir: &Path) -> Result<PathBuf> {
    table_path(version, &dir.join(LISTS_DIR))
}

pub(crate) fn read_lists(path: &Path) -> Result<Option<CardLists>> {
    let Ok(text) = fs::read_to_string(path) else {
        return Ok(None);
    };
    serde_json::from_str(&text)
        .map(Some)
        .with_context(|| format!("{} is not {{ busted, complicated }}", path.display()))
}

/// The working tree's scripts under `repo_root`; a tree with no scripts folder has no reader.
pub(crate) fn working(repo_root: &Path, catalog: &Catalog) -> Result<Scripts> {
    if !repo_root.join(SCRIPTS_REL).is_dir() {
        return Ok(Scripts::default());
    }
    let sources = Sources::working(repo_root)?;
    let config_path = repo_root.join(CONFIG_REL);
    let config = fs::read_to_string(&config_path)
        .with_context(|| format!("{} cannot be read", config_path.display()))?;
    Scripts::read(&sources, catalog, &config)
}

/// R5558000: the working tree's `SIMPLE_CODE_LINES` (R5239009), for a backfill when a commit states none.
pub(crate) fn working_simple_at_most(repo_root: &Path) -> Result<usize> {
    let config_path = repo_root.join(CONFIG_REL);
    let config = fs::read_to_string(&config_path)
        .with_context(|| format!("{} cannot be read", config_path.display()))?;
    threshold(&config, "SIMPLE_CODE_LINES")
}

pub(crate) fn at_rev(root: &Path, rev: &str, catalog: &Catalog) -> Result<Scripts> {
    let sources = Sources::at_rev(root, rev)?;
    if sources.cards.is_empty() {
        return Ok(Scripts::default());
    }
    let config = batch(root, &[format!("{rev}:{CONFIG_REL}")])?
        .pop()
        .with_context(|| format!("{rev} has no {CONFIG_REL}"))?;
    Scripts::read(&sources, catalog, &config)
}

fn batch(root: &Path, objects: &[String]) -> Result<Vec<String>> {
    let mut child = Command::new("git")
        .args(["cat-file", "--batch"])
        .current_dir(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .context("git cat-file --batch did not start")?;
    let mut stdin = child.stdin.take().context("git cat-file's stdin")?;
    let request = objects
        .iter()
        .map(|object| format!("{object}\n"))
        .collect::<String>();
    let writer = std::thread::spawn(move || stdin.write_all(request.as_bytes()));
    let mut out = Vec::new();
    child
        .stdout
        .take()
        .context("git cat-file's stdout")?
        .read_to_end(&mut out)?;
    writer
        .join()
        .map_err(|_| anyhow::anyhow!("git cat-file's writer panicked"))??;
    if !child.wait()?.success() {
        bail!("git cat-file --batch failed");
    }
    let mut texts = Vec::with_capacity(objects.len());
    let mut at = 0;
    for object in objects {
        let end = at
            + out[at..]
                .iter()
                .position(|b| *b == b'\n')
                .context("git cat-file's header")?;
        let header = String::from_utf8_lossy(&out[at..end]).to_string();
        let size: usize = match header.rsplit(' ').next().map(str::parse) {
            Some(Ok(size)) if !header.ends_with(" missing") => size,
            _ => bail!("{object}: {header}"),
        };
        let start = end + 1;
        texts.push(String::from_utf8_lossy(&out[start..start + size]).to_string());
        at = start + size + 1;
    }
    Ok(texts)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    impl Sources {
        pub(crate) fn of_cards(cards: &[String]) -> Sources {
            Sources {
                cards: cards.to_vec(),
                ..Sources::default()
            }
        }
    }

    pub(crate) fn script(id: &str, lines: usize, reads: bool) -> String {
        let mut text = format!("//! A fixture.\n\npub const ID: &str = \"{id}\";\n");
        let body = if reads {
            "let pool = json!({ \"busted\": true });"
        } else {
            "let x = 1;"
        };
        for _ in 1..lines {
            text.push_str(body);
            text.push('\n');
        }
        text.push_str("\n#[cfg(test)]\nmod tests {\n    fn long() {}\n}\n");
        text
    }

    const CONFIG: &str =
        "pub const BUSTED_CODE_LINES: usize = 100;\npub const COMPLICATED_CODE_LINES: usize = 60;\n";

    #[test]
    fn r2173000_counts_lists_and_readers_as_the_build_does() {
        let catalog: Catalog = ["core-001", "core-002", "core-003"]
            .into_iter()
            .map(|id| (id.to_string(), Default::default()))
            .collect();
        let sources = vec![
            script("core-001", 101, false),
            script("core-002", 61, true),
            script("core-003", 60, false),
            script("held-001", 500, false),
        ];
        let scripts = Scripts::read(&Sources::of_cards(&sources), &catalog, CONFIG).expect("read");
        assert_eq!(scripts.counts["core-001"], 101);
        assert!(!scripts.counts.contains_key("held-001"), "not in the catalog");
        assert_eq!(scripts.readers, BTreeSet::from(["core-002".to_string()]));
        assert_eq!(
            scripts.lists(),
            CardLists {
                busted: vec!["core-001".to_string()],
                complicated: vec!["core-001".to_string(), "core-002".to_string()],
                ..CardLists::default()
            }
        );
    }

    /// R5558000: a tree stating the level and simple bounds lists each level between its bounds; one
    /// stating none lists the two alone.
    #[test]
    fn r5558000_counts_each_level_and_the_simple_list() {
        let lines = [10, 11, 20, 21, 40, 41, 60, 61, 100, 101];
        let id = |n: usize| format!("core-{n:03}");
        let catalog: Catalog = lines.iter().map(|n| (id(*n), Default::default())).collect();
        let sources: Vec<String> = lines.iter().map(|n| script(&id(*n), *n, false)).collect();
        let config = format!(
            "{CONFIG}pub const SIMPLE_CODE_LINES: usize = 10;\npub const SIMPLE_LEVEL_CODE_LINES: usize = 20;\npub const STANDARD_LEVEL_CODE_LINES: usize = 40;\n"
        );
        let scripts = Scripts::read(&Sources::of_cards(&sources), &catalog, &config).expect("read");
        let ids = |ns: &[usize]| ns.iter().map(|n| id(*n)).collect::<Vec<_>>();
        assert_eq!(
            scripts.lists(),
            CardLists {
                busted: ids(&[101]),
                complicated: ids(&[61, 100, 101]),
                involved: Some(ids(&[41, 60])),
                standard: Some(ids(&[21, 40])),
                simple: Some(ids(&[10])),
            }
        );
        assert_eq!(scripts.at_most(20), ids(&[10, 11, 20]));
        let laid =
            crate::patches::js::stringify_records(&scripts.lists(), crate::format_json::CARD_LISTS_DEPTH);
        let keys: Vec<&str> = laid
            .lines()
            .filter_map(|line| line.trim().strip_prefix('"')?.split('"').next())
            .collect();
        assert_eq!(keys, ["busted", "complicated", "involved", "standard", "simple"]);

        let old = Scripts::read(&Sources::of_cards(&sources), &catalog, CONFIG).expect("read");
        assert_eq!(
            (old.simple_at_most, old.simple_level_at_most, old.standard_at_most),
            (None, None, None)
        );
        let two = old.lists();
        assert_eq!((&two.involved, &two.standard, &two.simple), (&None, &None, &None));
        assert_eq!(
            crate::patches::js::stringify_records(&two, crate::format_json::CARD_LISTS_DEPTH),
            format!(
                "{{\n  \"busted\": [\"core-101\"],\n  \"complicated\": [\"core-061\",\"core-100\",\"core-101\"]\n}}\n"
            )
        );
    }

    /// R5558000, R646: a backfilled file's blob is its two lists alone as shipped.
    #[test]
    fn r5558000_the_shipped_form_blob_is_the_two_lists_alone() {
        let two = CardLists {
            busted: vec!["core-101".to_string()],
            complicated: vec!["core-061".to_string(), "core-101".to_string()],
            ..CardLists::default()
        };
        let shipped = crate::patches::js::stringify_records(&two, crate::format_json::CARD_LISTS_DEPTH);
        let backfilled = crate::patches::js::stringify_records(
            &CardLists {
                simple: Some(vec!["core-001".to_string()]),
                ..two.clone()
            },
            crate::format_json::CARD_LISTS_DEPTH,
        );
        assert_ne!(backfilled, shipped);
        assert_eq!(shipped_form(&backfilled).expect("a lists file"), shipped);
        assert_eq!(shipped_form(&shipped).expect("a lists file"), shipped);
        let moved = crate::patches::js::stringify_records(
            &CardLists {
                busted: Vec::new(),
                ..two
            },
            crate::format_json::CARD_LISTS_DEPTH,
        );
        assert_ne!(shipped_form(&moved).expect("a lists file"), shipped);
    }

    #[test]
    fn r2173001_the_shipped_readers_are_the_level_readers_and_the_simplest_fuses() {
        jackioh_cards::register_all();
        let root = crate::patches::repo_root();
        let catalog: Catalog = serde_json::from_str(jackioh_cards::catalog_json()).expect("the catalog");
        let scripts = working(&root, &catalog).expect("the working scripts");
        // R5558000: FvH #114 Kethspiracy reads the simple cards. R5560000: the eight random fuses that
        // draw the simplest cards read the levels too (M+ #2 NA Tech). VG+ #15 Jel Japo smuggles BUSTED cards.
        assert_eq!(
            scripts.readers,
            BTreeSet::from(
                [
                    "classicplus-031",
                    "classicplus-043",
                    "felinorsvshumans-114",
                    "meditative-059",
                    "stinkyscape-109",
                    "stinkyscape-111",
                    "stinkyscapeplus-005",
                    "stinkyscapeplus-006-1",
                    "stinkyscapeplus-017",
                    "stinkyscapeplus-018",
                    // R5677000: S++ #42 5 Year Plan's Year 4 fuse, since the set ships.
                    "stinkyscapeplusplus-042",
                    "vaingloriousplus-015",
                ]
                .map(String::from)
            )
        );
        let built: BTreeSet<String> = jackioh_cards::LIST_READERS
            .iter()
            .map(|id| id.to_string())
            .collect();
        assert_eq!(scripts.readers, built);
        let counted: Vec<(&str, usize)> = scripts.counts.iter().map(|(id, n)| (id.as_str(), *n)).collect();
        assert_eq!(counted, jackioh_cards::CODE_LINES);
        assert_eq!(scripts.lists().busted, jackioh_cards::BUSTED);
        assert_eq!(scripts.lists().complicated, jackioh_cards::COMPLICATED);
        let level_of = |level: jackioh_engine::Complexity| -> Vec<String> {
            jackioh_cards::CODE_LINES
                .iter()
                .filter(|(_, lines)| jackioh_engine::complexity_of_lines(*lines) == level)
                .map(|(id, _)| (*id).to_string())
                .collect()
        };
        let lists = scripts.lists();
        assert_eq!(
            lists.involved,
            Some(level_of(jackioh_engine::Complexity::Involved))
        );
        assert_eq!(
            lists.standard,
            Some(level_of(jackioh_engine::Complexity::Standard))
        );
        let simple: Vec<String> = jackioh_cards::CODE_LINES
            .iter()
            .filter(|(id, _)| jackioh_engine::is_simple(id))
            .map(|(id, _)| (*id).to_string())
            .collect();
        assert_eq!(lists.simple, Some(simple));
    }

    /// R3882000: the win-rate readers are the four tier pools (R3538001) and KPIs (R3538007).
    #[test]
    fn r3882000_the_shipped_record_readers_are_the_tier_pools_and_kpis() {
        let root = crate::patches::repo_root();
        let catalog: Catalog = serde_json::from_str(jackioh_cards::catalog_json()).expect("the catalog");
        let scripts = working(&root, &catalog).expect("the working scripts");
        let readers: Vec<&str> = scripts.record_readers.iter().map(String::as_str).collect();
        assert_eq!(
            readers,
            [
                "stinkyscapeplus-095",
                "stinkyscapeplus-096",
                "stinkyscapeplus-097",
                "stinkyscapeplus-164",
            ]
        );
        // R9533001: xxFreshJack reads it in the games before its table alone.
        assert!(!scripts.record_readers.contains("stinkyscape-109"));
        // M #50 CN Tech and M+ #2 NA Tech read each game's snapshot, never the record (R3049000).
        assert!(!scripts.record_readers.contains("meditative-050"));
        assert!(!scripts.record_readers.contains("meditativeplus-002"));
    }
}
