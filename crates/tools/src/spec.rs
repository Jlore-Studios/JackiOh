//! `cargo jackioh spec check`, `spec index` and `spec fold`: the spec graph's structural checks
//! (SURFACE §15, part 28), and the two files every ruling's branch once wrote.
//!
//! `spec/` is the specification as notes: one per section (`spec/NN-<slug>.md`, its `## N.` and
//! `### N.M` headings the section ids; a long section is its opening there and one note a subsection
//! in `spec/NN-<slug>/`) and one per ruling (`spec/rulings/R<nnnn>.md`), whose front matter is
//!
//! ```text
//! ---
//! id: R195
//! title: When a card glows yellow (`conditionActive`)
//! cards: "§10.8, §10.9, #10, …"
//! proven_in:
//!   - crates/engine/tests/rules/condition_active.rs
//! ---
//! ```
//!
//! `check` holds ten rules:
//!
//! 1. every ruling note's `id` matches its file name (`R195` is `R0195.md`), and ids are unique;
//! 2. every note has a `proven_in` path, and each exists and holds a test of the id that runs (#1718,
//!    `proves`): a Rust `fn` or `mod` named with the token `r<n>`, a TypeScript `it`, `test` or
//!    `describe` titled with `R<n>`, or an SQL `\echo` heading naming it;
//! 3. every `r<n>` token of a Rust `fn` or `mod` name and every `R<n>` cited in `crates`, `apps/web/src`, `apps/edge/src`, `apps/admin/src` or `e2e`
//!    (comments included) has a note;
//! 4. every `[[…]]` link in `spec/` outside code resolves to a ruling note, a section heading or a note,
//!    and a `[[CARDS#…]]` one to a heading `spec/CARDS.md` has as `index` would write it now, not as the
//!    file on disk has it, so a branch that adds a pool links it before the fold (#3804);
//! 5. every note's `title` and `cards` are filled in, and each ruling, section and card `cards` names
//!    exists (#2047);
//! 6. every file in `spec/pending/` is a non-empty `<n>.md`, `n` the issue whose §11 paragraph it
//!    holds: a branch writes there, never `spec/history/` or `spec/INDEX.md`, which every ruling's
//!    branch conflicted on while one page held the history, and both are the daily fold's to keep
//!    (#669);
//! 7. no file rule 3 reads holds an `UNRESOLVED_MARKERS` phrase, which invites a second decision of a
//!    point already ruled (#1243);
//! 8. every ruling marker in §2 to §10 links a ruling before its sentence ends (REVIEW A2.3, #2048);
//! 9. no note is over `NOTE_MAX_BYTES`, what one read of a file returns, but the generated index: the
//!    catalog reached 819 KB and §11's history a megabyte before either was split;
//! 10. every ruling note's body is on the template (`TEMPLATE_LABELS`) and at most
//!     `RULING_BODY_MAX_BYTES`, but the notes `UNREWRITTEN_PATH` lists, a list that only shrinks: it
//!     holds at most `UNREWRITTEN_MAX` notes, and naming one that already passes fails (R5324000).
//!
//! It reads ids, file names, headings, test names and `cards`' references, never the wording but rule
//! 7's and rule 8's markers (#133). `index` rewrites `spec/INDEX.md` from the notes and `spec/CARDS.md`
//! from the catalog and its named pools (`spec_cards.rs`, #3804); `fold` files each pending
//! paragraph under `spec/history/<n>.md`, after what its issue has there already, deletes it from
//! `spec/pending/`, rewrites every history note a line for each fold (R5325000) and runs `index`
//! (`spec-fold.yml`, on `main` daily).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use jackioh_engine::wire::{SET_TABLE, set_row};

use crate::patches::repo_root;

/// `jackioh spec check | index`.
#[derive(clap::Args)]
pub struct Args {
    /// The repository root (default: the workspace this binary was built from, as every other
    /// command reads it).
    #[arg(long)]
    pub root: Option<PathBuf>,
    #[command(subcommand)]
    pub command: SpecCommand,
}

#[derive(clap::Subcommand)]
pub enum SpecCommand {
    /// The nine checks (SURFACE §15, #1243, #2048): ids and file names, proofs, citations, links, titles and cards, the pending paragraphs' names, unresolved-ruling markers, ruling markers without a link, notes too long to read.
    Check,
    /// Rewrite `spec/INDEX.md` from the ruling notes and `spec/CARDS.md` from the catalog and its named pools.
    Index,
    /// File each `spec/pending/<n>.md` under `spec/history/<n>.md`, delete it and rewrite `spec/INDEX.md` and `spec/CARDS.md` (spec-fold.yml, daily).
    Fold,
    /// Print the lowest ruling id free in issue N's block, R(N×1000) to R(N×1000+999) (CLAUDE.md rule 3, #5861).
    Next {
        /// The issue (or pull request) the ruling comes from, a number.
        issue: String,
    },
}

pub fn run(args: Args) -> Result<()> {
    let root = args.root.unwrap_or_else(repo_root);
    match args.command {
        SpecCommand::Check => check(&root),
        SpecCommand::Index => index(&root),
        SpecCommand::Fold => fold(&root),
        SpecCommand::Next { issue } => next(&root, &issue),
    }
}

/// How many ruling ids each issue owns: issue N owns R(N×`RULING_BLOCK`) up to the next block (CLAUDE.md rule 3).
const RULING_BLOCK: u64 = 1000;

/// `spec next <issue>`: print the lowest id in the issue's block that no note in `spec/rulings/` uses.
fn next(root: &Path, issue: &str) -> Result<()> {
    let Ok(issue) = issue.trim_start_matches('#').parse::<u64>() else {
        bail!(
            "usage: cargo jackioh spec next <issue>, where <issue> is an issue's number (5710 or #5710); got `{issue}`"
        );
    };
    let free = lowest_free(issue, &used_ids(root)?).ok_or_else(|| {
        anyhow::anyhow!("issue #{issue}'s block of {RULING_BLOCK} ruling ids is full or out of range")
    })?;
    println!("R{free}");
    Ok(())
}

/// The numbers of every note's `id` under `spec/rulings/`.
fn used_ids(root: &Path) -> Result<BTreeSet<u64>> {
    Ok(read_notes(root)?
        .iter()
        .filter_map(|note| note.id.as_deref().and_then(ruling_number))
        .collect())
}

/// The lowest number in issue `issue`'s block not in `used`, or `None` when the block is full.
fn lowest_free(issue: u64, used: &BTreeSet<u64>) -> Option<u64> {
    let start = issue.checked_mul(RULING_BLOCK)?;
    (start..start.checked_add(RULING_BLOCK)?).find(|n| !used.contains(n))
}

/// The directories `check`'s third rule reads, recursively.
const CITING_ROOTS: &[&str] = &["crates", "apps/web/src", "apps/edge/src", "apps/admin/src", "e2e"];

/// Directories never read: build output, dependencies, test artefacts and generated packages.
const SKIPPED_DIRS: &[&str] = &[
    ".git",
    "target",
    "node_modules",
    "dist",
    "coverage",
    "artifacts",
    "pkg",
    "screenshots",
    "videos",
    "downloads",
];

/// The files whose text counts as code for the third rule. Data (JSON, golden traces) and prose
/// (Markdown) do not cite rulings.
const CODE_EXTENSIONS: &[&str] = &[
    "rs", "sql", "toml", "ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs", "css", "html",
];

/// The file extensions a TypeScript proof may have.
const TS_EXTENSIONS: &[&str] = &["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"];

/// The modifiers that keep a TypeScript test from running (`it.skip(…)`, `test.todo(…)`, Playwright's
/// `.fixme`, and `.only`, which turns off the rest of its file and which vitest refuses under CI):
/// no title under one proves a ruling (#1718).
const SKIPPED_TS_MODIFIERS: &[&str] = &["skip", "todo", "fixme", "only"];

/// The phrases rule 7 refuses: each says the point it annotates still waits for its ruling (#1243).
/// Written with `concat!`, because this file is itself in what `check` reads.
const UNRESOLVED_MARKERS: &[&str] = &[concat!("proposed", " ruling"), concat!("no r-row", " yet")];

/// The catalog rule 5 finds a note's cards in, relative to the root.
const CATALOG_PATH: &str = "crates/cards/catalog.json";

/// The set names a card in a note's `cards` may carry before its `#` (`C+ #12.1`, `Meditative #40`),
/// each with the catalog `set` it names (#2047): every set of the set table, by its name and by its
/// abbreviation, both read from it (R3114000), so a single-player set's cards resolve too (`IA #12`,
/// R4577000). A name of two words (`Training Grounds`) is never the one word before a `#`; its
/// abbreviation (`TG`) is.
fn set_prefixes() -> Vec<(&'static str, &'static str)> {
    SET_TABLE
        .iter()
        .map(|row| row.set)
        .flat_map(|set| {
            let name = set.as_str();
            std::iter::once((name, name))
                .chain(set_row(set).abbreviation.map(|abbreviation| (abbreviation, name)))
        })
        .collect()
}

/// The set of a card in `cards` that neither a set name nor a card before it places: Core's cards
/// are written `#<n>` (`spec/README.md`, Note format).
const DEFAULT_SET: &str = "Core";

/// The word that makes the `#<n>` after it in `cards` an issue's number, not a card: `issue #781`.
const ISSUE_WORD: &str = "issue";

/// The sections whose ruling markers rule 8 holds to a link (REVIEW A2.3): §2 to §10.
const MARKED_SECTIONS: std::ops::RangeInclusive<u32> = 2..=10;

const INDEX_HEADER: &str = "# Rulings index\n\nGenerated by `cargo jackioh spec index` from the notes in `rulings/`, and rewritten on `main` every day by `spec fold` (`.github/workflows/spec-fold.yml`), so a ruling merged since is in `rulings/` and not here yet: edit a note, never this file.\n\nOne line per ruling: its id, its title (the question it answers), its note and what it touches (the note's `cards`: the sections, cards and rulings it affects), so a search of this file for a section or a card lists the rulings on it by title (`README.md`, Looking things up). The tests that prove a ruling are in its note (`proven_in`).\n\n| id | title | note | touches |\n| --- | --- | --- | --- |\n";

/// The folder `fold` files the pending paragraphs under, in `spec/`: `history/<n>.md` is where issue
/// (or pull request) `n`'s rulings came from. One page held them all until it passed a megabyte.
const HISTORY_DIR: &str = "history";

/// The longest a note in `spec/` may be, in bytes: what one read of a file returns (256 KB). A note
/// that passes it is split, a section into one note a subsection (`spec/README.md`, The map).
const NOTE_MAX_BYTES: usize = 256 * 1024;

/// The notes rule 9 leaves alone: the generated index, a table that is searched and never read whole.
const UNBOUNDED_NOTES: &[&str] = &["spec/INDEX.md"];

/// The longest a ruling note's body, what follows its front matter, may be, in bytes (R5324000): about
/// a thousand tokens. The largest notes were four times it before their rewrite.
const RULING_BODY_MAX_BYTES: usize = 4 * 1024;

/// The labels a ruling note's body is written under, in this order, each at most once and `Decision`
/// first (R5324000): a line that opens with a bold label ending in a full stop (`**Why.**`) is one of
/// them. Any but `Decision` is left out when it would be empty.
const TEMPLATE_LABELS: &[&str] = &["Decision", "Why", "Covers", "Example", "Leaves alone"];

/// The ruling notes not yet rewritten on the template, a line each holding the file name and the bytes
/// its body had when listed (`R0113.md 1180`), from the repository root; rule 10 leaves them alone but
/// for growth: a listed body may not pass the larger of those bytes and `RULING_BODY_MAX_BYTES`. A batch removes the notes it rewrites, and the file goes
/// with the last one. With no file, no note is left alone.
const UNREWRITTEN_PATH: &str = "crates/tools/ruling-notes-unrewritten.txt";

/// The most notes `UNREWRITTEN_PATH` may list, so the list only shrinks (rule 15): a batch lowers it to
/// what it leaves, and a new note is written on the template from the start.
const UNREWRITTEN_MAX: usize = 2864;

/// The newest ruling `UNREWRITTEN_PATH` may list off the template: the highest id when it was written.
/// A note numbered after it is new and is written on the template, so swapping a rewritten name for a
/// new one fails too; it may be listed only once on the template, for a body over the cap that no
/// rewrite fits without dropping a case, until a person splits it.
const UNREWRITTEN_NEWEST: u64 = 5_770_000;

/* notes */

/// One ruling note, as its front matter states it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct RulingNote {
    /// The path relative to the root, `spec/rulings/R0195.md`.
    path: String,
    /// The file name without `.md`, `R0195`.
    stem: String,
    id: Option<String>,
    title: Option<String>,
    /// What it affects, as plain text: cards, sections and rulings.
    cards: Option<String>,
    proven_in: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Field {
    Scalar(String),
    List(Vec<String>),
}

/// The front matter of a note: the `---` block it starts with, as `key: value` scalars and
/// `key:` lists of `  - item` lines (or `key: []`). Quoted scalars are unquoted.
fn front_matter(text: &str) -> Result<Vec<(String, Field)>, String> {
    let mut lines = text.lines().map(|line| line.trim_end_matches('\r'));
    if lines.next() != Some("---") {
        return Err("no front matter: the note must start with a `---` line".to_string());
    }
    let mut fields: Vec<(String, Field)> = Vec::new();
    let mut closed = false;
    for line in lines {
        if line == "---" {
            closed = true;
            break;
        }
        if line.trim().is_empty() {
            continue;
        }
        let trimmed = line.trim_start();
        if let Some(item) = trimmed.strip_prefix("- ") {
            match fields.last_mut() {
                Some((_, Field::List(items))) => items.push(unquote(item.trim())),
                _ => return Err(format!("a list item outside a list: `{line}`")),
            }
            continue;
        }
        let Some((key, value)) = line.split_once(':') else {
            return Err(format!("not a `key: value` line: `{line}`"));
        };
        let key = key.trim().to_string();
        let value = value.trim();
        let field = if value.is_empty() {
            Field::List(Vec::new())
        } else if let Some(inner) = value.strip_prefix('[').and_then(|rest| rest.strip_suffix(']')) {
            Field::List(
                inner
                    .split(',')
                    .map(str::trim)
                    .filter(|item| !item.is_empty())
                    .map(unquote)
                    .collect(),
            )
        } else {
            Field::Scalar(unquote(value))
        };
        fields.push((key, field));
    }
    if !closed {
        return Err("the front matter has no closing `---` line".to_string());
    }
    Ok(fields)
}

/// A YAML scalar as written: `"…"` with backslash escapes, `'…'` with `''`, or plain.
fn unquote(value: &str) -> String {
    if value.len() < 2 {
        return value.to_string();
    }
    if let Some(inner) = value.strip_prefix('"').and_then(|rest| rest.strip_suffix('"')) {
        let mut out = String::with_capacity(inner.len());
        let mut chars = inner.chars();
        while let Some(c) = chars.next() {
            if c == '\\' {
                match chars.next() {
                    Some('n') => out.push('\n'),
                    Some('t') => out.push('\t'),
                    Some(other) => out.push(other),
                    None => out.push('\\'),
                }
            } else {
                out.push(c);
            }
        }
        return out;
    }
    if let Some(inner) = value.strip_prefix('\'').and_then(|rest| rest.strip_suffix('\'')) {
        return inner.replace("''", "'");
    }
    value.to_string()
}

fn parse_note(path: String, stem: String, text: &str) -> Result<RulingNote, String> {
    let fields = front_matter(text)?;
    let mut note = RulingNote {
        path,
        stem,
        id: None,
        title: None,
        cards: None,
        proven_in: Vec::new(),
    };
    for (key, field) in fields {
        match (key.as_str(), field) {
            ("id", Field::Scalar(value)) => note.id = Some(value),
            ("title", Field::Scalar(value)) => note.title = Some(value),
            ("cards", Field::Scalar(value)) => note.cards = Some(value),
            ("proven_in", Field::List(items)) => note.proven_in = items,
            ("proven_in", Field::Scalar(value)) => note.proven_in = vec![value],
            _ => {}
        }
    }
    Ok(note)
}

/// Rule 5's findings for one note: each of `title` and `cards` its front matter leaves out or
/// empty (`spec/README.md`, Note format).
fn unfilled_fields(note: &RulingNote) -> Vec<String> {
    [("title", &note.title), ("cards", &note.cards)]
        .into_iter()
        .filter(|(_, value)| value.as_deref().is_none_or(|value| value.trim().is_empty()))
        .map(|(field, _)| format!("{}: `{field}` is missing or empty in the front matter", note.path))
        .collect()
}

/// One reference a note's `cards` makes, as rule 5 resolves it (#2047).
#[derive(Debug, Clone, PartialEq, Eq)]
enum CardsRef {
    /// `R113`.
    Ruling(u64),
    /// `§10.3`, or `§8` for a top-level section.
    Section(String),
    /// `C+ #12.1`: the catalog `set` the card is in and its `index` there.
    Card { set: &'static str, index: String },
}

/// The rulings (`R<n>` as a word, as `citations` reads code), sections (`§<n>`, `§<n>.<m>`) and
/// cards (`#<n>`, `#<n>.<k>`) a note's `cards` names, in that order. A card's set is the
/// `set_prefixes` name written right before its `#` (`C+ #12.1`), else that of the card before it in
/// the same `cards` (`C+ #12.1–#12.8`), else `DEFAULT_SET`; an `ISSUE_WORD` before the `#` makes it
/// an issue's number, no card. The rest is prose and names nothing (`B47`, `CLAUDE.md rule 4`).
fn cards_refs(cards: &str) -> Vec<CardsRef> {
    let mut refs: Vec<CardsRef> = citations(cards)
        .into_iter()
        .map(|(_, number)| CardsRef::Ruling(number))
        .collect();
    for (at, sign) in cards.match_indices('§') {
        let id: String = cards[at + sign.len()..]
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect();
        let id = id.trim_end_matches('.');
        if !id.is_empty() {
            refs.push(CardsRef::Section(id.to_string()));
        }
    }
    let prefixes = set_prefixes();
    let mut set = DEFAULT_SET;
    for (at, _) in cards.match_indices('#') {
        if at > 0 && is_word_byte(cards.as_bytes()[at - 1]) {
            continue;
        }
        let rest = &cards[at + 1..];
        let whole = rest.bytes().take_while(u8::is_ascii_digit).count();
        if whole == 0 {
            continue;
        }
        let part = rest[whole..]
            .strip_prefix('.')
            .map_or(0, |after| after.bytes().take_while(u8::is_ascii_digit).count());
        let index = if part == 0 {
            &rest[..whole]
        } else {
            &rest[..whole + 1 + part]
        };
        let before = cards[..at].strip_suffix(' ').unwrap_or("");
        let word_start = before
            .char_indices()
            .rev()
            .find(|(_, c)| !(c.is_ascii_alphanumeric() || *c == '+'))
            .map_or(0, |(i, c)| i + c.len_utf8());
        let word = &before[word_start..];
        if word == ISSUE_WORD {
            continue;
        }
        if let Some(&(_, named)) = prefixes.iter().find(|(prefix, _)| *prefix == word) {
            set = named;
        }
        refs.push(CardsRef::Card {
            set,
            index: index.to_string(),
        });
    }
    refs
}

/// Each set's card `index`es in a catalog's text (`catalog.json`: `"51.1"`, `"T-AI-1"`), tokens
/// included, for rule 5's card references.
fn catalog_indices(text: &str) -> Result<BTreeMap<String, BTreeSet<String>>> {
    let catalog: serde_json::Value = serde_json::from_str(text).context("parsing the catalog")?;
    let Some(cards) = catalog.as_object() else {
        bail!("the catalog is not a JSON object keyed by card id");
    };
    let mut indices: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for card in cards.values() {
        if let (Some(set), Some(index)) = (card["set"].as_str(), card["index"].as_str()) {
            indices
                .entry(set.to_string())
                .or_default()
                .insert(index.to_string());
        }
    }
    Ok(indices)
}

/// Rule 5's findings for one note's `cards`: each ruling it names with no note (`ids`), each
/// section with no heading (`sections`) and each card no set of the catalog holds (`catalog`, as
/// `catalog_indices` reads it) (#2047).
fn unresolved_cards_refs(
    note: &RulingNote,
    ids: &BTreeMap<u64, String>,
    sections: &BTreeSet<String>,
    catalog: &BTreeMap<String, BTreeSet<String>>,
) -> Vec<String> {
    let path = &note.path;
    cards_refs(note.cards.as_deref().unwrap_or(""))
        .into_iter()
        .filter_map(|reference| match reference {
            CardsRef::Ruling(number) => (!ids.contains_key(&number)).then(|| {
                format!("{path}: `cards` names R{number}, which has no note in spec/rulings/")
            }),
            CardsRef::Section(id) => (!sections.contains(&id))
                .then(|| format!("{path}: `cards` names §{id}, which no heading in spec/ defines")),
            CardsRef::Card { set, index } => (!catalog
                .get(set)
                .is_some_and(|indices| indices.contains(&index)))
            .then(|| {
                format!("{path}: `cards` names {set} #{index}, which is no card in {CATALOG_PATH} (an issue is written `issue #<n>`)")
            }),
        })
        .collect()
}

/// Every ruling note under `spec/rulings/`, in file-name order.
fn read_notes(root: &Path) -> Result<Vec<RulingNote>> {
    let dir = root.join("spec").join("rulings");
    let mut files: Vec<PathBuf> = fs::read_dir(&dir)
        .with_context(|| format!("reading {}", dir.display()))?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|ext| ext == "md"))
        .collect();
    files.sort();
    let mut notes = Vec::with_capacity(files.len());
    for file in files {
        let text = fs::read_to_string(&file).with_context(|| format!("reading {}", file.display()))?;
        let stem = file
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let path = relative(root, &file);
        let note =
            parse_note(path.clone(), stem, &text).map_err(|error| anyhow::anyhow!("{path}: {error}"))?;
        notes.push(note);
    }
    Ok(notes)
}

/// `R195` → 195.
fn ruling_number(id: &str) -> Option<u64> {
    let digits = id.strip_prefix('R')?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

/// The file name a ruling's note must have, without `.md`: zero-padded to four digits at least (`R0195`, `R690000`).
fn note_stem(number: u64) -> String {
    format!("R{number:04}")
}

/* the scanners */

fn is_word_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

pub(crate) fn is_ident_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Every `R<n>` cited as a word in a text, with its byte offset: `R113`, `(R113)`, `R113's`, not
/// `XR113` or `R113a`.
fn citations(text: &str) -> Vec<(usize, u64)> {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'R' && (i == 0 || !is_word_byte(bytes[i - 1])) {
            let start = i + 1;
            let mut end = start;
            while end < bytes.len() && bytes[end].is_ascii_digit() {
                end += 1;
            }
            if end > start && (end == bytes.len() || !is_word_byte(bytes[end])) {
                if let Ok(number) = text[start..end].parse::<u64>() {
                    found.push((i, number));
                }
                i = end;
                continue;
            }
        }
        i += 1;
    }
    found
}

/// Rule 7's findings for one file: each line where an `UNRESOLVED_MARKERS` phrase starts a word,
/// in any ASCII case.
fn unresolved_markers(path: &str, text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let lower = line.to_ascii_lowercase();
        for marker in UNRESOLVED_MARKERS {
            let starts_a_word = lower
                .match_indices(marker)
                .any(|(at, _)| at == 0 || !is_word_byte(lower.as_bytes()[at - 1]));
            if starts_a_word {
                found.push(format!(
                    "{path}:{}: `{marker}` says a ruling is still to be written: cite its note in spec/rulings/, or write one (CLAUDE.md rule 3)",
                    index + 1
                ));
            }
        }
    }
    found
}

/// Whether `path` (relative to the root) is a note of one of `MARKED_SECTIONS`:
/// `spec/02-core-systems.md` to `spec/10-engine-guide.md`, and the notes of a section that is one
/// note a subsection (`spec/08-catalog/8.10-stinkyscape.md`).
fn is_marked_section(path: &str) -> bool {
    path.strip_prefix("spec/")
        .and_then(|name| name.split_once('-'))
        .and_then(|(number, _)| number.parse::<u32>().ok())
        .is_some_and(|number| MARKED_SECTIONS.contains(&number))
}

/// Whether the word `ruling` at `at..end` of a lowercased line is a ruling marker: one that opens a
/// parenthesis (`(ruling)`, `(Ruling, Hearthstone convention)`) or is followed by a colon, directly
/// (`Ruling:`) or after a parenthesis (`Ruling (rotation topology):`, `Ruling ([[R58]]):`). Prose
/// (`a ruling or a section`, `rulings`) is not one.
fn is_ruling_marker(lower: &str, at: usize, end: usize) -> bool {
    let bytes = lower.as_bytes();
    if (at > 0 && is_word_byte(bytes[at - 1])) || bytes.get(end).is_some_and(|b| is_word_byte(*b)) {
        return false;
    }
    let rest = &lower[end..];
    let colon_after_parenthesis = rest
        .strip_prefix(" (")
        .and_then(|inner| inner.find(')').map(|close| &inner[close + 1..]))
        .is_some_and(|after| after.starts_with(':'));
    (at > 0 && bytes[at - 1] == b'(') || rest.starts_with(':') || colon_after_parenthesis
}

/// Rule 8's findings for one note of §2–§10 (REVIEW A2.3): each ruling marker (`is_ruling_marker`,
/// emphasis such as `**Ruling:**` read through) whose sentence links no ruling between the marker
/// and its end: the first `. `, a table cell's closing ` |` or the line's end. Code is not read,
/// as `wiki_links` reads none; rule 4 holds each `[[R<n>]]` to its note.
fn unlinked_markers(path: &str, text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut fenced = false;
    for (index, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        let prose = without_code_spans(line).replace('*', "");
        let lower = prose.to_ascii_lowercase();
        for (at, word) in lower.match_indices("ruling") {
            let end = at + word.len();
            if !is_ruling_marker(&lower, at, end) {
                continue;
            }
            let rest = &prose[end..];
            let sentence = [". ", " |"]
                .iter()
                .filter_map(|stop| rest.find(stop))
                .min()
                .map_or(rest, |stop| &rest[..stop]);
            let linked = wiki_links(sentence)
                .iter()
                .any(|(_, _, target)| ruling_number(target).is_some());
            if !linked {
                found.push(format!(
                    "{path}:{}: a ruling marker whose sentence links no ruling: add the `[[R<n>]]` of the note that decides it (REVIEW A2.3)",
                    index + 1
                ));
            }
        }
    }
    found
}

/// Rust source with its comments, string literals and char literals blanked out, so a name in a
/// comment or a string is not a test. Each blanked character reads as a space and line breaks are
/// kept, so a character's index here is its index in the source and line numbers still hold.
pub(crate) fn rust_code_only(src: &str) -> String {
    let chars: Vec<char> = src.chars().collect();
    let mut out = String::with_capacity(src.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        let end = if c == '/' && next == Some('/') {
            let mut j = i;
            while j < chars.len() && chars[j] != '\n' {
                j += 1;
            }
            j
        } else if c == '/' && next == Some('*') {
            block_comment_end(&chars, i)
        } else if c == '"' || (c == 'r' && raw_string_start(&chars, i)) {
            string_end(&chars, i)
        } else if c == '\'' {
            // A char literal ('x', '\n', '"') is blanked; a lifetime ('a) is one quote.
            char_literal_end(&chars, i).unwrap_or(i + 1)
        } else {
            out.push(c);
            i += 1;
            continue;
        };
        // What was skipped reads as one space per character, its line breaks kept.
        let end = end.max(i + 1);
        out.extend(chars[i..end].iter().map(|c| if *c == '\n' { '\n' } else { ' ' }));
        i = end;
    }
    out
}

/// The index just past the (possibly nested) block comment that starts at `i`.
fn block_comment_end(chars: &[char], i: usize) -> usize {
    let mut depth = 0usize;
    let mut j = i;
    while j < chars.len() {
        if chars[j] == '/' && chars.get(j + 1) == Some(&'*') {
            depth += 1;
            j += 2;
        } else if chars[j] == '*' && chars.get(j + 1) == Some(&'/') {
            depth = depth.saturating_sub(1);
            j += 2;
            if depth == 0 {
                return j;
            }
        } else {
            j += 1;
        }
    }
    chars.len()
}

/// Whether `r` at `i` opens a raw string (`r"…"`, `r#"…"#`, `br"…"`) rather than being part of an
/// identifier.
fn raw_string_start(chars: &[char], i: usize) -> bool {
    if i > 0 {
        let before = chars[i - 1];
        let byte_prefix = before == 'b' && (i < 2 || !is_ident_char(chars[i - 2]));
        if is_ident_char(before) && !byte_prefix {
            return false;
        }
    }
    let mut j = i + 1;
    while j < chars.len() && chars[j] == '#' {
        j += 1;
    }
    j < chars.len() && chars[j] == '"'
}

/// The index just past the string literal that starts at `i` (`"…"` or a raw string).
fn string_end(chars: &[char], i: usize) -> usize {
    if chars[i] == '"' {
        let mut j = i + 1;
        while j < chars.len() {
            match chars[j] {
                '\\' => j += 2,
                '"' => return j + 1,
                _ => j += 1,
            }
        }
        return chars.len();
    }
    let mut j = i + 1;
    let mut hashes = 0;
    while j < chars.len() && chars[j] == '#' {
        hashes += 1;
        j += 1;
    }
    j += 1; // the opening quote
    while j < chars.len() {
        if chars[j] == '"' && (0..hashes).all(|k| chars.get(j + 1 + k) == Some(&'#')) {
            return j + 1 + hashes;
        }
        j += 1;
    }
    chars.len()
}

/// The index just past a char literal starting at `i`, or `None` for a lifetime.
fn char_literal_end(chars: &[char], i: usize) -> Option<usize> {
    match chars.get(i + 1) {
        // '\n', '\'', '\\', '\u{1F600}': the escape's first character is never the closing quote.
        Some('\\') => (i + 3..chars.len().min(i + 14))
            .find(|j| chars[*j] == '\'')
            .map(|j| j + 1),
        Some(_) if chars.get(i + 2) == Some(&'\'') => Some(i + 3),
        _ => None,
    }
}

/// A `fn` or `mod` in Rust source.
#[derive(Debug, Clone, PartialEq, Eq)]
struct RustItem {
    line: usize,
    name: String,
    /// Whether it is a test that runs (#1718): a `fn` marked `#[test]` or `#[<path>::test]`
    /// (`#[tokio::test]`) and not `#[ignore]`d but for a `daily:` reason, which super.yml runs; a
    /// `fn` a call of a test macro of the same file lists (one whose `macro_rules!` marks a
    /// `fn $…` as a test, as `both_stores!` does); or a `mod` whose body holds either.
    runs: bool,
}

/// Every `fn` and `mod` in Rust source (comments and strings excluded), with its line and whether
/// it is a test that runs.
fn rust_item_names(src: &str) -> Vec<RustItem> {
    let source: Vec<char> = src.chars().collect();
    let code: Vec<char> = rust_code_only(src).chars().collect();
    let mut items: Vec<RustItem> = Vec::new();
    // The outer attributes read since the last item, `;`, `{` or `}`, as written between `#[` and `]`.
    let mut attributes: Vec<String> = Vec::new();
    // The `mod` just named, until its `{` or `;`.
    let mut pending_mod: Option<usize> = None;
    // Each open `mod` body: the mod's index in `items` and the brace depth inside it.
    let mut open_mods: Vec<(usize, usize)> = Vec::new();
    // The macros this file defines whose body marks a `fn $…` as a test, the `macro_rules!` just
    // named until its `{`, the one being read with the brace depth inside it, and the names its
    // calls list.
    let mut test_macros: Vec<String> = Vec::new();
    let mut pending_macro: Option<String> = None;
    let mut current_macro: Option<(String, usize)> = None;
    let mut macro_tests: Vec<String> = Vec::new();
    let mut depth = 0usize;
    let mut previous: Option<String> = None;
    let mut line = 1;
    let mut i = 0;
    while i < code.len() {
        let c = code[i];
        if is_ident_char(c) {
            let start = i;
            while i < code.len() && is_ident_char(code[i]) {
                i += 1;
            }
            let word: String = code[start..i].iter().collect();
            match previous.as_deref() {
                Some("fn") => {
                    let runs = attributes.iter().any(|a| is_test_attribute(a))
                        && !attributes.iter().any(|a| ignored_but_not_daily(a));
                    if runs {
                        for (index, _) in &open_mods {
                            items[*index].runs = true;
                        }
                    }
                    items.push(RustItem {
                        line,
                        name: word.clone(),
                        runs,
                    });
                    attributes.clear();
                }
                Some("mod") => {
                    pending_mod = Some(items.len());
                    items.push(RustItem {
                        line,
                        name: word.clone(),
                        runs: false,
                    });
                    attributes.clear();
                }
                _ => {}
            }
            if word == "macro_rules" {
                pending_macro = ident_after_bang(&code, i);
            } else if test_macros.contains(&word)
                && let Some(names) = macro_arguments(&code, i)
            {
                for (index, _) in &open_mods {
                    items[*index].runs = true;
                }
                macro_tests.extend(names);
            }
            previous = Some(word);
            continue;
        }
        if c == '#'
            && let Some((inner, start, end)) = attribute_at(&code, i)
        {
            if !inner {
                attributes.push(source[start..end].iter().collect());
            }
            line += code[i..end].iter().filter(|c| **c == '\n').count();
            previous = None;
            i = end + 1;
            continue;
        }
        match c {
            '$' if previous.as_deref() == Some("fn") && attributes.iter().any(|a| is_test_attribute(a)) => {
                if let Some((name, _)) = &current_macro {
                    test_macros.push(name.clone());
                }
            }
            '{' => {
                depth += 1;
                if let Some(index) = pending_mod.take() {
                    open_mods.push((index, depth));
                }
                if let Some(name) = pending_macro.take() {
                    current_macro = Some((name, depth));
                }
                attributes.clear();
            }
            '}' => {
                if open_mods.last().is_some_and(|(_, inside)| *inside == depth) {
                    open_mods.pop();
                }
                if current_macro.as_ref().is_some_and(|(_, inside)| *inside == depth) {
                    current_macro = None;
                }
                depth = depth.saturating_sub(1);
                attributes.clear();
            }
            ';' => {
                pending_mod = None;
                attributes.clear();
            }
            '\n' => line += 1,
            _ => {}
        }
        if !c.is_whitespace() {
            previous = None;
        }
        i += 1;
    }
    for item in &mut items {
        item.runs |= macro_tests.contains(&item.name);
    }
    items
}

fn skip_whitespace(code: &[char], i: usize) -> usize {
    i + code[i..].iter().take_while(|c| c.is_whitespace()).count()
}

/// The name after the `!` that follows index `i`, whitespace aside: `macro_rules! both_stores`.
fn ident_after_bang(code: &[char], i: usize) -> Option<String> {
    let at = skip_whitespace(code, i);
    if code.get(at) != Some(&'!') {
        return None;
    }
    let start = skip_whitespace(code, at + 1);
    let name: String = code[start..].iter().take_while(|c| is_ident_char(**c)).collect();
    (!name.is_empty()).then_some(name)
}

/// The identifiers inside the macro call whose `!` follows index `i`, whitespace aside:
/// `both_stores!(a, b)` gives `a` and `b`. `None` when no `!(…)`, `![…]` or `!{…}` follows.
fn macro_arguments(code: &[char], i: usize) -> Option<Vec<String>> {
    let at = skip_whitespace(code, i);
    if code.get(at) != Some(&'!') {
        return None;
    }
    let open_at = skip_whitespace(code, at + 1);
    let open = *code.get(open_at)?;
    let close = match open {
        '(' => ')',
        '[' => ']',
        '{' => '}',
        _ => return None,
    };
    let mut depth = 0usize;
    let mut names = Vec::new();
    let mut word = String::new();
    for &c in &code[open_at..] {
        if is_ident_char(c) {
            word.push(c);
            continue;
        }
        if !word.is_empty() {
            names.push(std::mem::take(&mut word));
        }
        if c == open {
            depth += 1;
        } else if c == close {
            depth -= 1;
            if depth == 0 {
                return Some(names);
            }
        }
    }
    None
}

/// The attribute `#[…]` or `#![…]` that starts at `i`: whether it is an inner one (`#!`), and the
/// indices its contents start and end at, between its brackets. `None` when `#` opens none.
fn attribute_at(code: &[char], i: usize) -> Option<(bool, usize, usize)> {
    let inner = code.get(i + 1) == Some(&'!');
    let open = if inner { i + 2 } else { i + 1 };
    if code.get(open) != Some(&'[') {
        return None;
    }
    let mut depth = 0usize;
    for (at, c) in code.iter().enumerate().skip(open) {
        match c {
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    return Some((inner, open + 1, at));
                }
            }
            _ => {}
        }
    }
    None
}

/// Whether an attribute, as written between its brackets, marks a test: `test`, or a path ending
/// in `::test` (`tokio::test(flavor = "multi_thread")`).
fn is_test_attribute(attribute: &str) -> bool {
    let path = attribute.split(['(', '=']).next().unwrap_or("").trim();
    path == "test" || path.ends_with("::test")
}

/// Whether an attribute, as written between its brackets, ignores a test for any reason but a
/// daily run: `ignore`, or `ignore = "…"` whose reason does not start with `daily:`.
fn ignored_but_not_daily(attribute: &str) -> bool {
    let (path, reason) = attribute.split_once('=').unwrap_or((attribute, ""));
    path.trim() == "ignore" && !reason.trim().trim_start_matches('"').starts_with("daily:")
}

/// The ruling numbers a Rust item name carries as `_`-delimited `r<n>` tokens: `r90_r81_x` → 90, 81.
fn name_tokens(name: &str) -> Vec<u64> {
    name.split('_')
        .filter_map(|token| {
            let digits = token.strip_prefix('r')?;
            if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            digits.parse().ok()
        })
        .collect()
}

/// The title of every `it(…)`, `test(…)` and `describe(…)` in TypeScript source that runs, as
/// written between its quotes: `.concurrent` and the like may stand between the name and the
/// parenthesis, but a call marked with one of `SKIPPED_TS_MODIFIERS` is left out, along with every
/// call inside it (#1718). Comments, string and template literals and regex literals hold no
/// titles: a test named in any of them is no test that runs.
fn ts_test_titles(src: &str, jsx: bool) -> Vec<String> {
    let bytes = src.as_bytes();
    let mut scan = TsScan {
        titles: Vec::new(),
        regex_ok: true,
        jsx,
        jsx_depth: 0,
    };
    scan.code(bytes, src, 0, bytes.len(), None);
    scan.titles
}

/// What the scan of TypeScript source remembers while reading it: the titles it has read, whether
/// a `/` opens a regex literal (it does after an operator or an expression keyword such as
/// `return`, never after a value, as in valid code a `/` there always divides), and, in a
/// TSX file, how many JSX elements hold the current position.
struct TsScan {
    titles: Vec<String>,
    regex_ok: bool,
    jsx: bool,
    jsx_depth: usize,
}

/// The words a `/` may still follow as a regex literal's start: the expression keywords, which a
/// value's word is not (`return /re/` is a regex, `x / 2` is division).
const TS_EXPR_KEYWORDS: &[&str] = &[
    "await",
    "case",
    "delete",
    "do",
    "else",
    "in",
    "instanceof",
    "new",
    "of",
    "return",
    "throw",
    "typeof",
    "void",
    "yield",
];

impl TsScan {
    /// A value ended: a `/` after it divides.
    fn value(&mut self) {
        self.regex_ok = false;
    }

    /// An operator ended: a `/` after it opens a regex literal.
    fn operator(&mut self) {
        self.regex_ok = true;
    }

    /// The titles of the test calls in `bytes[i..end]`, stopping just past `closer` when one
    /// closes a `${ … }` hole, whose braces nest (`None` reads to `end`). Returns the index to
    /// read next.
    fn code(&mut self, bytes: &[u8], src: &str, mut i: usize, end: usize, closer: Option<u8>) -> usize {
        let mut depth = 0usize;
        while i < end {
            if bytes[i] == b'{' {
                if closer == Some(b'}') {
                    depth += 1;
                }
                self.operator();
                i += 1;
                continue;
            }
            if bytes[i] == b'}' {
                if closer == Some(b'}') {
                    if depth == 0 {
                        self.value();
                        return i + 1;
                    }
                    depth -= 1;
                }
                self.value();
                i += 1;
                continue;
            }
            let rest = &bytes[i..];
            if rest.starts_with(b"//") {
                while i < end && bytes[i] != b'\n' {
                    i += 1;
                }
                continue;
            }
            if rest.starts_with(b"/*") {
                i += 2;
                while i < end && !bytes[i..].starts_with(b"*/") {
                    i += 1;
                }
                i = (i + 2).min(end);
                continue;
            }
            if matches!(bytes[i], b'"' | b'\'') {
                i = ts_string_end(bytes, i, end);
                self.value();
                continue;
            }
            if bytes[i] == b'`' {
                i = self.template(bytes, src, i, end);
                self.value();
                continue;
            }
            if self.jsx && self.regex_ok && bytes[i] == b'<' {
                let next = bytes.get(i + 1).copied().unwrap_or(0);
                if (next == b'>' || is_word_byte(next))
                    && let Some(after) = self.jsx_open(bytes, src, i, end)
                {
                    i = after;
                    self.value();
                    continue;
                }
            }
            if bytes[i] == b'/' {
                i = if self.regex_ok {
                    ts_regex_end(bytes, i, end)
                } else {
                    i + 1
                };
                self.operator();
                continue;
            }
            if matches!(bytes[i], b'+' | b'-') && !self.regex_ok && bytes.get(i + 1) == Some(&bytes[i]) {
                // Postfix `++` and `--` keep their value a value (`n++ / 2` divides).
                i += 2;
                continue;
            }
            if is_word_byte(bytes[i]) {
                let start = i;
                while i < end && is_word_byte(bytes[i]) {
                    i += 1;
                }
                let word = &src[start..i];
                if !matches!(word, "it" | "test" | "describe") {
                    self.regex_ok = TS_EXPR_KEYWORDS.contains(&word);
                    continue;
                }
                let mut j = i;
                // `.concurrent`, `.each`, …, or one of SKIPPED_TS_MODIFIERS.
                let mut skipped = false;
                while j < end && bytes[j] == b'.' {
                    let mut k = j + 1;
                    while k < end && is_word_byte(bytes[k]) {
                        k += 1;
                    }
                    if k == j + 1 {
                        break;
                    }
                    skipped |= SKIPPED_TS_MODIFIERS.contains(&&src[j + 1..k]);
                    j = k;
                }
                if j >= end || bytes[j] != b'(' {
                    // A bare `it` with no call names a value, as any other word does.
                    self.value();
                    continue;
                }
                if skipped {
                    // Nothing inside a skipped call runs either: a `describe.skip(…)`'s tests among it.
                    i = ts_call_end(bytes, j);
                    self.value();
                    continue;
                }
                j += 1;
                while j < end && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                if j >= end || !matches!(bytes[j], b'"' | b'\'' | b'`') {
                    i = j;
                    self.operator();
                    continue;
                }
                let quote = bytes[j];
                let start = j + 1;
                let mut k = start;
                while k < end && bytes[k] != quote {
                    if bytes[k] == b'\\' {
                        k += 1;
                    }
                    k += 1;
                }
                let title_end = k.min(end);
                self.titles.push(src[start..title_end].to_string());
                i = title_end + 1;
                self.value();
                continue;
            }
            // A `)`, `]` or `}` closes a value; a `.` or whitespace continues one (`a.b / 2`
            // and `a / b` divide, and so does `...` spreading or a `.5`: none opens an expression,
            // where ASI still starts one after `return`); every other byte opens an expression.
            if matches!(bytes[i], b')' | b']' | b'}') {
                self.value();
            } else if bytes[i] != b'.' && !bytes[i].is_ascii_whitespace() {
                self.operator();
            }
            i += 1;
        }
        end
    }

    /// The index just past the template literal at `open` (its backtick): a `\`` escapes nothing's
    /// end, and each `${ … }` hole holds code, which may nest templates.
    fn template(&mut self, bytes: &[u8], src: &str, mut i: usize, end: usize) -> usize {
        i += 1; // the opening backtick
        while i < end {
            match bytes[i] {
                b'\\' => i += 2,
                b'`' => return i + 1,
                b'$' if bytes.get(i + 1) == Some(&b'{') => {
                    // A hole holds an expression, whatever stood before the template.
                    self.operator();
                    i = self.code(bytes, src, i + 2, end, Some(b'}'));
                }
                _ => i += 1,
            }
        }
        end
    }

    /// The JSX element at `open` (its `<`), or `None` when it is no element: in a TSX file `<`
    /// opens one where an expression may start (never after a value, where it compares), and the
    /// tag's name runs to whitespace, `/` or `>` (a `<T,>` generic bails out here). Returns the
    /// index to read next: past `/>` for a self-closed element, or past the text its close tag
    /// ends, whose quotes and slashes are literal and whose `{ … }` holes hold code.
    fn jsx_open(&mut self, bytes: &[u8], src: &str, mut i: usize, end: usize) -> Option<usize> {
        i += 1; // the opening bracket
        if bytes.get(i) == Some(&b'>') {
            self.jsx_depth += 1;
            return Some(self.jsx_text(bytes, src, i + 1, end));
        }
        while i < end && (is_word_byte(bytes[i]) || matches!(bytes[i], b'.' | b'-' | b':')) {
            i += 1;
        }
        if !matches!(
            bytes.get(i),
            Some(b' ') | Some(b'\t') | Some(b'\n') | Some(b'\r') | Some(b'\x0c') | Some(b'/') | Some(b'>')
        ) {
            return None;
        }
        loop {
            if i >= end {
                return Some(end);
            }
            match bytes[i] {
                b'"' | b'\'' => i = ts_string_end(bytes, i, end),
                b'`' => i = self.template(bytes, src, i, end),
                // A hole holds an expression, whatever the tag read before it.
                b'{' => {
                    self.operator();
                    i = self.code(bytes, src, i + 1, end, Some(b'}'));
                }
                b'/' if bytes.get(i + 1) == Some(&b'>') => return Some(i + 2),
                b'>' => {
                    self.jsx_depth += 1;
                    return Some(self.jsx_text(bytes, src, i + 1, end));
                }
                _ => i += 1,
            }
        }
    }

    /// The JSX text at `i`: every byte is literal but `{ … }` holes, which hold code, and tags,
    /// which nest or, closing one this call opened, return past their `>`. Stops at the end of
    /// the text, when the depth falls back to `depth`.
    fn jsx_text(&mut self, bytes: &[u8], src: &str, mut i: usize, end: usize) -> usize {
        let depth = self.jsx_depth - 1;
        while i < end {
            match bytes[i] {
                // A hole holds an expression, whatever the text read before it.
                b'{' => {
                    self.operator();
                    i = self.code(bytes, src, i + 1, end, Some(b'}'));
                }
                b'<' => {
                    let next = bytes.get(i + 1).copied().unwrap_or(0);
                    if next == b'/'
                        && (is_word_byte(bytes.get(i + 2).copied().unwrap_or(0))
                            || bytes.get(i + 2) == Some(&b'>'))
                    {
                        i += 2;
                        while i < end && bytes[i] != b'>' {
                            i += 1;
                        }
                        i = (i + 1).min(end);
                        self.jsx_depth -= 1;
                        if self.jsx_depth == depth {
                            return i;
                        }
                    } else if next == b'>' || is_word_byte(next) {
                        match self.jsx_open(bytes, src, i, end) {
                            Some(after) => {
                                i = after;
                                if self.jsx_depth == depth {
                                    return i;
                                }
                            }
                            None => i += 1,
                        }
                    } else {
                        i += 1;
                    }
                }
                _ => i += 1,
            }
        }
        end
    }
}

/// The index just past the string literal at `open` (its quote), `\` escapes aside.
fn ts_string_end(bytes: &[u8], open: usize, end: usize) -> usize {
    let quote = bytes[open];
    let mut i = open + 1;
    while i < end && bytes[i] != quote {
        if bytes[i] == b'\\' {
            i += 1;
        }
        i += 1;
    }
    (i + 1).min(end)
}

/// The index just past the regex literal at `open` (its slash): `\` escapes end nothing, a `/`
/// inside `[ … ]` closes nothing, and a `]` first in its class is literal (`/[]]/`). A newline
/// ends it instead: a regex never spans lines, so a `/` reaching one divided.
fn ts_regex_end(bytes: &[u8], open: usize, end: usize) -> usize {
    let mut i = open + 1; // the opening slash
    let mut klass = false;
    while i < end {
        match bytes[i] {
            b'\\' => i += 2,
            b'\n' => return i,
            b'[' if !klass => {
                klass = true;
                i += 1;
                if bytes.get(i) == Some(&b']') {
                    i += 1;
                }
            }
            b']' if klass => {
                klass = false;
                i += 1;
            }
            b'/' if !klass => {
                i += 1;
                while i < end && is_word_byte(bytes[i]) {
                    i += 1;
                } // its flags
                return i;
            }
            _ => i += 1,
        }
    }
    end
}

/// The index just past the `)` that closes the call whose `(` is at `open`, string literals and
/// comments skipped (the end of the source if none closes it).
fn ts_call_end(bytes: &[u8], open: usize) -> usize {
    let mut depth = 0usize;
    let mut i = open;
    while i < bytes.len() {
        match bytes[i] {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return i + 1;
                }
            }
            quote @ (b'"' | b'\'' | b'`') => {
                i += 1;
                while i < bytes.len() && bytes[i] != quote {
                    if bytes[i] == b'\\' {
                        i += 1;
                    }
                    i += 1;
                }
            }
            b'/' if bytes.get(i + 1) == Some(&b'/') => {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
            }
            b'/' if bytes.get(i + 1) == Some(&b'*') => {
                i += 2;
                while i < bytes.len() && !bytes[i..].starts_with(b"*/") {
                    i += 1;
                }
                i += 1;
            }
            _ => {}
        }
        i += 1;
    }
    bytes.len()
}

/// The headings an SQL evidence script announces its checks with: `\echo '### … ###'` or
/// `\echo '=== … ==='`, as the text between the delimiters. Prose between checks is not read.
fn sql_headings(src: &str) -> Vec<String> {
    let mut headings = Vec::new();
    let mut rest = src;
    while let Some(at) = rest.find("\\echo") {
        // A heading commented out with `--` is no proof (#1718): an `\echo` whose line
        // starts with `--` before it never runs.
        let start = src.len() - rest.len() + at;
        rest = &rest[at + "\\echo".len()..];
        let line_start = src[..start].rfind('\n').map(|p| p + 1).unwrap_or(0);
        if src[line_start..start].trim_start().starts_with("--") {
            continue;
        }
        let after = rest.trim_start();
        let Some(quoted) = after.strip_prefix('\'') else {
            continue;
        };
        let quoted = quoted.trim_start();
        let Some(body) = quoted.strip_prefix("###").or_else(|| quoted.strip_prefix("===")) else {
            continue;
        };
        let Some(close) = body.find('\'') else { continue };
        let heading = body[..close].trim();
        let heading = heading
            .strip_suffix("###")
            .or_else(|| heading.strip_suffix("==="))
            .unwrap_or(heading);
        headings.push(heading.trim().to_string());
    }
    headings
}

/// Whether an SQL heading names ruling `number` where a name goes: `R104: …` or `(R105): …`.
fn sql_heading_names(heading: &str, number: u64) -> bool {
    citations(heading).into_iter().any(|(at, cited)| {
        if cited != number {
            return false;
        }
        let digits = heading[at + 1..].bytes().take_while(u8::is_ascii_digit).count();
        let after = heading[at + 1 + digits..].trim_start();
        after.starts_with(':') || after.starts_with(')')
    })
}

/// Whether a file holds a proof of ruling `number`, in its own idiom for a test name.
fn proves(path: &str, src: &str, number: u64) -> Result<bool, String> {
    let extension = Path::new(path)
        .extension()
        .map(|ext| ext.to_string_lossy().into_owned())
        .unwrap_or_default();
    if extension == "rs" {
        return Ok(rust_item_names(src)
            .iter()
            .any(|item| item.runs && name_tokens(&item.name).contains(&number)));
    }
    if extension == "sql" {
        return Ok(sql_headings(src)
            .iter()
            .any(|heading| sql_heading_names(heading, number)));
    }
    if TS_EXTENSIONS.contains(&extension.as_str()) {
        // In a TSX file `<` may open a JSX element, whose text holds no titles.
        let jsx = extension == "tsx" || extension == "jsx";
        return Ok(ts_test_titles(src, jsx)
            .iter()
            .any(|title| citations(title).iter().any(|(_, cited)| *cited == number)));
    }
    Err("is not a Rust, TypeScript or SQL test file".to_string())
}

/* the walk */

fn relative(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

/// Every file under `dir`, recursively and in name order, skipping SKIPPED_DIRS.
fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .collect();
    paths.sort();
    for path in paths {
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        if path.is_dir() {
            if !SKIPPED_DIRS.contains(&name.as_str()) {
                walk(&path, out);
            }
        } else {
            out.push(path);
        }
    }
}

fn line_of(text: &str, offset: usize) -> usize {
    text[..offset].bytes().filter(|b| *b == b'\n').count() + 1
}

/* the links */

/// Every `[[…]]` link outside code in a Markdown note, with its line number and its target (the
/// part before any `|alias` or `#heading`).
fn wiki_links(text: &str) -> Vec<(usize, String, String)> {
    let mut links = Vec::new();
    let mut fenced = false;
    for (index, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        let prose = without_code_spans(line);
        let mut rest = prose.as_str();
        while let Some(open) = rest.find("[[") {
            let after = &rest[open + 2..];
            let Some(close) = after.find("]]") else { break };
            let inner = &after[..close];
            let target = inner
                .split('|')
                .next()
                .unwrap_or("")
                .split('#')
                .next()
                .unwrap_or("")
                .trim();
            links.push((index + 1, inner.to_string(), target.to_string()));
            rest = &after[close + 2..];
        }
    }
    links
}

/// The heading a link's inner text names after its `#`, before any `|alias`: `Pools` in
/// `[[CARDS#Pools|the pools]]`, none in `[[CARDS]]`.
fn cards_heading(inner: &str) -> Option<&str> {
    let target = inner.split('|').next().unwrap_or("");
    target.split_once('#').map(|(_, heading)| heading.trim())
}

/// A line with its inline code spans (`…`) removed.
fn without_code_spans(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(open) = rest.find('`') {
        out.push_str(&rest[..open]);
        let ticks = rest[open..].bytes().take_while(|b| *b == b'`').count();
        let fence = &rest[open..open + ticks];
        let after = &rest[open + ticks..];
        match after.find(fence) {
            Some(close) => rest = &after[close + ticks..],
            None => {
                out.push_str(&rest[open..]);
                return out;
            }
        }
    }
    out.push_str(rest);
    out
}

/// The section ids a note's headings define: `## 10.` is `10`, `### 10.3 …` is `10.3`.
fn section_ids(text: &str) -> Vec<String> {
    let mut ids = Vec::new();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("### ") {
            let id: String = rest
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == '.')
                .collect();
            let id = id.trim_end_matches('.');
            if !id.is_empty() && rest[id.len()..].starts_with([' ', '.']) {
                ids.push(id.to_string());
            }
        } else if let Some(rest) = line.strip_prefix("## ") {
            let id: String = rest.chars().take_while(char::is_ascii_digit).collect();
            if !id.is_empty() && rest[id.len()..].starts_with('.') {
                ids.push(id);
            }
        }
    }
    ids
}

/* the checks */

/// The counts `problems` returns for `check`'s ok line.
struct SpecCounts {
    rulings: usize,
    proofs: usize,
    cited: usize,
    citing_files: usize,
    links: usize,
}

/// The problem lines `check` fails on, with the counts for its ok line, so tests can pin each
/// line without reading stdout.
fn problems(root: &Path) -> Result<(Vec<String>, SpecCounts)> {
    let notes = read_notes(root)?;
    let mut problems: Vec<String> = Vec::new();

    // 1. Every note's id matches its file name, and ids are unique.
    let mut ids: BTreeMap<u64, String> = BTreeMap::new();
    for note in &notes {
        let Some(id) = note.id.as_deref() else {
            problems.push(format!("{}: no `id` in the front matter", note.path));
            continue;
        };
        let Some(number) = ruling_number(id) else {
            problems.push(format!("{}: `id: {id}` is not a ruling id (R<n>)", note.path));
            continue;
        };
        if note.stem != note_stem(number) {
            problems.push(format!(
                "{}: `id: {id}` belongs in {}.md",
                note.path,
                note_stem(number)
            ));
        }
        if let Some(other) = ids.get(&number) {
            problems.push(format!("{}: R{number} is also the id of {other}", note.path));
        } else {
            ids.insert(number, note.path.clone());
        }
    }

    // 2. Every note is proved, and every proof path exists and names the ruling.
    let mut proofs = 0usize;
    let mut sources: BTreeMap<String, Option<String>> = BTreeMap::new();
    for note in &notes {
        let Some(number) = note.id.as_deref().and_then(ruling_number) else {
            continue;
        };
        if note.proven_in.is_empty() {
            problems.push(format!("{}: R{number} lists no `proven_in` file", note.path));
        }
        for proof in &note.proven_in {
            let src = sources
                .entry(proof.clone())
                .or_insert_with(|| fs::read_to_string(root.join(proof)).ok());
            let Some(src) = src.as_deref() else {
                problems.push(format!("{}: `proven_in` {proof} does not exist", note.path));
                continue;
            };
            match proves(proof, src, number) {
                Ok(true) => proofs += 1,
                Ok(false) => problems.push(format!(
                    "{}: `proven_in` {proof} has no test that runs named after R{number} (a #[test] fn, a fn a test macro lists or a mod holding one, with the token r{number}; an it/test/describe title with R{number} and no .skip, .todo, .fixme or .only; or an SQL `### R{number}: …` heading)",
                    note.path
                )),
                Err(why) => problems.push(format!("{}: `proven_in` {proof} {why}", note.path)),
            }
        }
    }

    // 3. Every r<n> test token and every R<n> cited in code has a note.
    let mut files = Vec::new();
    for dir in CITING_ROOTS {
        walk(&root.join(dir), &mut files);
    }
    let mut cited = 0usize;
    let mut citing_files = 0usize;
    for file in &files {
        let extension = file
            .extension()
            .map(|ext| ext.to_string_lossy().into_owned())
            .unwrap_or_default();
        if !CODE_EXTENSIONS.contains(&extension.as_str()) {
            continue;
        }
        let Ok(text) = fs::read_to_string(file) else {
            continue;
        };
        let path = relative(root, file);
        // 7. No unresolved-ruling marker, in the same files.
        problems.extend(unresolved_markers(&path, &text));
        let found = citations(&text);
        if !found.is_empty() {
            citing_files += 1;
        }
        for (offset, number) in found {
            cited += 1;
            if !ids.contains_key(&number) {
                problems.push(format!(
                    "{path}:{}: R{number} has no note in spec/rulings/",
                    line_of(&text, offset)
                ));
            }
        }
        if extension == "rs" {
            for item in rust_item_names(&text) {
                for number in name_tokens(&item.name) {
                    if !ids.contains_key(&number) {
                        problems.push(format!(
                            "{path}:{}: `{}` names r{number}, which has no note in spec/rulings/",
                            item.line, item.name
                        ));
                    }
                }
            }
        }
    }

    // 4. Every [[…]] link in spec/ resolves to a note or a section.
    let mut spec_files = Vec::new();
    walk(&root.join("spec"), &mut spec_files);
    spec_files.retain(|path| path.extension().is_some_and(|ext| ext == "md"));
    let mut texts: Vec<(String, String)> = Vec::new();
    let mut sections: BTreeSet<String> = BTreeSet::new();
    let mut stems: BTreeSet<String> = BTreeSet::new();
    for file in &spec_files {
        let text = fs::read_to_string(file).with_context(|| format!("reading {}", file.display()))?;
        sections.extend(section_ids(&text));
        if let Some(stem) = file.file_stem() {
            stems.insert(stem.to_string_lossy().into_owned());
        }
        texts.push((relative(root, file), text));
    }
    let mut links = 0usize;
    let card_headings = crate::spec_cards::headings();
    for (path, text) in &texts {
        for (line, inner, target) in wiki_links(text) {
            links += 1;
            let resolves = if let Some(number) = ruling_number(&target) {
                ids.contains_key(&number)
            } else if let Some(section) = target.strip_prefix('§') {
                sections.contains(section)
            } else if target == crate::spec_cards::CARDS_STEM {
                // #3804: the index is the fold's to write, so a link holds to what it would write now.
                cards_heading(&inner).is_none_or(|heading| card_headings.contains(heading))
            } else {
                stems.contains(&target)
            };
            if !resolves {
                problems.push(format!(
                    "{path}:{line}: [[{inner}]] resolves to no note or section"
                ));
            }
        }
    }

    // 5. Every note fills in its `title` and `cards`, and every ruling, section and card its
    // `cards` names exists (#2047).
    problems.extend(notes.iter().flat_map(unfilled_fields));
    let catalog_path = root.join(CATALOG_PATH);
    let catalog =
        fs::read_to_string(&catalog_path).with_context(|| format!("reading {}", catalog_path.display()))?;
    let catalog = catalog_indices(&catalog).with_context(|| CATALOG_PATH.to_string())?;
    for note in &notes {
        problems.extend(unresolved_cards_refs(note, &ids, &sections, &catalog));
    }

    // 6. Every pending §11 paragraph is named for its issue and holds text.
    problems.extend(pending_problems(root, &read_pending(root)?));

    // 8. Every ruling marker in §2–§10 links its ruling in its sentence.
    for (path, text) in texts.iter().filter(|(path, _)| is_marked_section(path)) {
        problems.extend(unlinked_markers(path, text));
    }

    // 9. No note is longer than one read returns.
    for (path, text) in &texts {
        if let Some(problem) = oversized_note(path, text.len()) {
            problems.push(problem);
        }
    }

    // 10. Every ruling note but those not yet rewritten is on the template and under the cap.
    let unrewritten = fs::read_to_string(root.join(UNREWRITTEN_PATH)).unwrap_or_default();
    problems.extend(template_problems(&texts, &unrewritten));

    Ok((
        problems,
        SpecCounts {
            rulings: notes.len(),
            proofs,
            cited,
            citing_files,
            links,
        },
    ))
}

fn check(root: &Path) -> Result<()> {
    let (problems, counts) = problems(root)?;
    for problem in &problems {
        println!("{problem}");
    }
    if !problems.is_empty() {
        bail!("spec check: {} problem(s)", problems.len());
    }
    let SpecCounts {
        rulings,
        proofs,
        cited,
        citing_files,
        links,
    } = counts;
    println!(
        "spec check: {} rulings, {proofs} proofs, {cited} citations in {citing_files} files, {links} links: ok",
        rulings
    );
    Ok(())
}

/* the index */

/// `spec/INDEX.md`: one row per ruling in number order, its id, title, note and what it touches (its
/// `cards`), so one search of the file for a section or a card lists the rulings on it by title. The
/// proofs stay in the note: a row that repeated `proven_in` was nearly half the file and answered no
/// lookup.
fn render_index(notes: &[RulingNote]) -> Result<String> {
    let mut rows: Vec<(u64, &RulingNote)> = Vec::with_capacity(notes.len());
    for note in notes {
        let id = note
            .id
            .as_deref()
            .with_context(|| format!("{}: no `id` in the front matter", note.path))?;
        let number =
            ruling_number(id).with_context(|| format!("{}: `id: {id}` is not a ruling id", note.path))?;
        rows.push((number, note));
    }
    rows.sort_by_key(|(number, _)| *number);
    let mut out = String::from(INDEX_HEADER);
    for (_, note) in rows {
        let id = note.id.as_deref().unwrap_or("");
        let title = note.title.as_deref().unwrap_or("").replace('|', "\\|");
        let stem = &note.stem;
        let touches = note.cards.as_deref().unwrap_or("").replace('|', "\\|");
        writeln!(
            out,
            "| {id} | {title} | [{stem}](rulings/{stem}.md) | {touches} |"
        )?;
    }
    Ok(out)
}

fn index(root: &Path) -> Result<()> {
    let notes = read_notes(root)?;
    let out = render_index(&notes)?;
    let path = root.join("spec").join("INDEX.md");
    fs::write(&path, out).with_context(|| format!("writing {}", path.display()))?;
    println!("spec index: wrote spec/INDEX.md ({} rulings)", notes.len());
    // #3804: the cards by keyword, tag and pool, from the catalog this build compiles.
    let cards = crate::spec_cards::render(root)?;
    let path = root.join("spec").join(crate::spec_cards::CARDS_NOTE);
    fs::write(&path, cards).with_context(|| format!("writing {}", path.display()))?;
    println!("spec index: wrote spec/{}", crate::spec_cards::CARDS_NOTE);
    Ok(())
}

/* the pending */

/// Every file in `spec/pending/`, in name order: its path, the number its name gives (`2198.md` is
/// 2198, anything else `None`) and its text. No directory is no paragraph.
fn read_pending(root: &Path) -> Result<Vec<(PathBuf, Option<u64>, String)>> {
    let mut files = Vec::new();
    walk(&root.join("spec").join("pending"), &mut files);
    files
        .into_iter()
        .map(|file| {
            let text = fs::read_to_string(&file).with_context(|| format!("reading {}", file.display()))?;
            let number = file
                .file_name()
                .and_then(|name| name.to_str())
                .and_then(|name| name.strip_suffix(".md"))
                .filter(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
                .and_then(|digits| digits.parse().ok());
            Ok((file, number, text))
        })
        .collect()
}

/// Rule 6's findings: a pending file `fold` could not place (its name gives no number) or that
/// holds nothing.
fn pending_problems(root: &Path, pending: &[(PathBuf, Option<u64>, String)]) -> Vec<String> {
    pending
        .iter()
        .filter_map(|(path, number, text)| {
            let name = relative(root, path);
            if number.is_none() {
                Some(format!(
                    "{name}: a pending paragraph is `spec/pending/<n>.md`, n the number of its issue or pull request"
                ))
            } else if text.trim().is_empty() {
                Some(format!("{name}: a pending paragraph is empty"))
            } else {
                None
            }
        })
        .collect()
}

/// Rule 9's finding: a note of `bytes` bytes that is over `NOTE_MAX_BYTES` and not one of
/// `UNBOUNDED_NOTES`.
fn oversized_note(path: &str, bytes: usize) -> Option<String> {
    (bytes > NOTE_MAX_BYTES && !UNBOUNDED_NOTES.contains(&path)).then(|| {
        format!(
            "{path}: {} KB, and a note is {} KB at most, what one read returns: split it, a section into one note a subsection (spec/README.md, The map)",
            bytes / 1024,
            NOTE_MAX_BYTES / 1024
        )
    })
}

/// A ruling note's body: what follows the `---` line that closes its front matter.
fn note_body(text: &str) -> &str {
    text.strip_prefix("---\n")
        .and_then(|rest| rest.find("\n---\n").map(|end| &rest[end + "\n---\n".len()..]))
        .unwrap_or(text)
}

/// Rule 10's findings for one ruling note's `body` (R5324000): over `RULING_BODY_MAX_BYTES`, not
/// opening with `**Decision.**`, or a label that is not one of `TEMPLATE_LABELS`, repeats one or
/// comes out of their order.
fn off_template(path: &str, body: &str) -> Vec<String> {
    let mut found = Vec::new();
    if body.len() > RULING_BODY_MAX_BYTES {
        found.push(format!(
            "{path}: its body is {} bytes, and a ruling note's is {RULING_BODY_MAX_BYTES} at most (R5324000): say each decision once, on the template",
            body.len()
        ));
    }
    if !body.trim_start().starts_with("**Decision.**") {
        found.push(format!(
            "{path}: its body does not open with `**Decision.**` (R5324000, spec/README.md, Note format)"
        ));
    }
    let mut last: Option<usize> = None;
    for (number, line) in body.lines().enumerate() {
        let Some(label) = line
            .strip_prefix("**")
            .and_then(|rest| rest.split_once("**"))
            .and_then(|(label, _)| label.strip_suffix('.'))
        else {
            continue;
        };
        match TEMPLATE_LABELS.iter().position(|known| *known == label) {
            Some(at) if last.is_none_or(|last| at > last) => last = Some(at),
            Some(_) => found.push(format!(
                "{path}: body line {}: `**{label}.**` repeats a label or comes out of the template's order ({})",
                number + 1,
                TEMPLATE_LABELS.join(", ")
            )),
            None => found.push(format!(
                "{path}: body line {}: `**{label}.**` is not a template label ({})",
                number + 1,
                TEMPLATE_LABELS.join(", ")
            )),
        }
    }
    found
}

/// Rule 10's findings over the spec's `texts` (path, text), `unrewritten` being `UNREWRITTEN_PATH`'s
/// text: each ruling note it does not list that is off the template, each name it lists that is no
/// note or is already on the template (stale: take it out), and a list longer than `UNREWRITTEN_MAX`.
fn template_problems(texts: &[(String, String)], unrewritten: &str) -> Vec<String> {
    let mut found = Vec::new();
    // The listed notes numbered after `UNREWRITTEN_NEWEST`: each must be on the template already.
    let mut newer: BTreeSet<&str> = BTreeSet::new();
    // Each line is a note's file name and the bytes its body had when it was listed.
    let mut listed: BTreeMap<&str, usize> = BTreeMap::new();
    for line in unrewritten.lines().map(str::trim).filter(|line| !line.is_empty()) {
        let (name, bytes) = line.split_once(' ').unwrap_or((line, ""));
        let Ok(bytes) = bytes.trim().parse::<usize>() else {
            found.push(format!(
                "{UNREWRITTEN_PATH}: `{line}` is not `<note> <body bytes>` (R5324000)"
            ));
            continue;
        };
        if name
            .strip_suffix(".md")
            .and_then(ruling_number)
            .is_none_or(|number| number > UNREWRITTEN_NEWEST)
        {
            newer.insert(name);
        }
        listed.insert(name, bytes);
    }
    if listed.len() > UNREWRITTEN_MAX {
        found.push(format!(
            "{UNREWRITTEN_PATH}: {} notes, and it may list {UNREWRITTEN_MAX} at most: it only shrinks, so write a new note on the template (R5324000)",
            listed.len()
        ));
    }
    let mut notes: BTreeSet<&str> = BTreeSet::new();
    for (path, text) in texts {
        let Some(name) = path.strip_prefix("spec/rulings/") else {
            continue;
        };
        notes.insert(name);
        let body = note_body(text);
        let off = off_template(path, body);
        if newer.contains(name) && off.iter().any(|problem| !problem.contains(": its body is ")) {
            found.push(format!(
                "{UNREWRITTEN_PATH}: {name} is newer than the list (R{UNREWRITTEN_NEWEST}): a new note is written on the template and listed only while its body is over the cap (R5324000)"
            ));
        }
        match listed.get(name) {
            None => found.extend(off),
            Some(_) if off.is_empty() => found.push(format!(
                "{UNREWRITTEN_PATH}: {name} is on the template now: take it off the list (R5324000)"
            )),
            Some(&was) if body.len() > was.max(RULING_BODY_MAX_BYTES) => found.push(format!(
                "{path}: its body grew to {} bytes, past {} (listed at {was}, the cap {RULING_BODY_MAX_BYTES}): rewrite it on the template and take it off the list (R5324000)",
                body.len(),
                was.max(RULING_BODY_MAX_BYTES)
            )),
            Some(_) => {}
        }
    }
    for name in listed.keys() {
        if !notes.contains(name) {
            found.push(format!("{UNREWRITTEN_PATH}: {name} is no note in spec/rulings/"));
        }
    }
    found
}

/// `history` with `paragraphs` after it as their own, a blank line before them, and one newline at
/// the end; `paragraphs` alone when the note is new.
fn filed(history: &str, paragraphs: &str) -> String {
    let mut out = history.trim_end().to_string();
    if !out.is_empty() {
        out.push_str("\n\n");
    }
    out.push_str(paragraphs.trim());
    out.push('\n');
    out
}

/// One fold in `spec/history/<n>.md`'s short form (R5325000): an issue, the day it was folded for
/// (or, with no date in its paragraph, the patch it names) and the rulings it filed, as inclusive
/// spans of numbers (`[[R1010000]] to [[R1010002]]`).
#[derive(Debug, Clone, PartialEq)]
struct Fold {
    issue: u64,
    when: String,
    spans: Vec<(u64, u64)>,
}

/// A `[[R<n>]]` at the start of `s`: `n` and what follows it.
fn ruling_link(s: &str) -> Option<(u64, &str)> {
    let rest = s.strip_prefix("[[R")?;
    let (digits, after) = rest.split_once("]]")?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some((digits.parse().ok()?, after))
}

/// The rulings a paragraph's header opens with: one link, or links joined by `to` (a range), `and`
/// or commas.
fn leading_spans(header: &str) -> Option<Vec<(u64, u64)>> {
    let (first, mut rest) = ruling_link(header)?;
    let mut spans = vec![(first, first)];
    loop {
        if let Some((last, after)) = rest.strip_prefix(" to ").and_then(ruling_link) {
            let span = spans.last_mut()?;
            if last < span.1 {
                return None;
            }
            span.1 = last;
            rest = after;
            continue;
        }
        let joined = [", and ", ", ", " and "]
            .iter()
            .find_map(|joiner| rest.strip_prefix(joiner).and_then(ruling_link));
        match joined {
            Some((n, after)) => {
                spans.push((n, n));
                rest = after;
            }
            None => return Some(spans),
        }
    }
}

/// The fold a §11 paragraph is, when it is of the form `**[[R<n>]] <title> (issue #<n>, <date>)**: …`
/// (what the notes of `history/` close their header with) and both ends of every span have a ruling
/// note under `root`; `None` for any other text, which stays as written.
fn paragraph_fold(root: &Path, paragraph: &str) -> Option<Fold> {
    let header = paragraph.strip_prefix("**")?;
    let header = &header[..header.find("**")?];
    let spans = leading_spans(header)?;
    let inner = header[header.rfind("(issue #")? + "(issue #".len()..].strip_suffix(')')?;
    if inner.contains(['(', ')', ';']) {
        return None;
    }
    let mut parts = inner.split(", ");
    let issue: u64 = parts.next()?.parse().ok()?;
    let rest: Vec<&str> = parts.collect();
    let is_date = |part: &str| {
        part.len() == 10
            && part.bytes().enumerate().all(|(i, b)| {
                if i == 4 || i == 7 {
                    b == b'-'
                } else {
                    b.is_ascii_digit()
                }
            })
    };
    let when = rest
        .iter()
        .find(|part| is_date(part))
        .map_or_else(|| rest.join(", "), |date| (*date).to_string());
    let noted = |n: u64| {
        root.join("spec")
            .join("rulings")
            .join(format!("R{n:04}.md"))
            .is_file()
    };
    spans
        .iter()
        .all(|&(a, b)| noted(a) && noted(b))
        .then_some(Fold { issue, when, spans })
}

/// `[[R1]] to [[R3]], [[R5]]`: the spans as the short form writes them.
fn render_spans(spans: &[(u64, u64)]) -> String {
    spans
        .iter()
        .map(|&(a, b)| {
            if a == b {
                format!("[[R{a}]]")
            } else {
                format!("[[R{a}]] to [[R{b}]]")
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn render_fold(fold: &Fold) -> String {
    let when = if fold.when.is_empty() {
        String::new()
    } else {
        format!(", {}", fold.when)
    };
    format!("Issue #{}{when}: {}", fold.issue, render_spans(&fold.spans))
}

/// A line `render_fold` wrote, read back (what keeps `normalized` idempotent).
fn line_fold(line: &str) -> Option<Fold> {
    let rest = line.strip_prefix("Issue #")?;
    let (head, mut text) = rest.split_once(": ")?;
    let (issue, when) = match head.split_once(", ") {
        Some((issue, when)) => (issue, when.to_string()),
        None => (head, String::new()),
    };
    let mut spans = Vec::new();
    loop {
        let (a, after) = ruling_link(text)?;
        let (b, after) = after
            .strip_prefix(" to ")
            .and_then(ruling_link)
            .unwrap_or((a, after));
        spans.push((a, b));
        match after.strip_prefix(", ") {
            Some(next) => text = next,
            None if after.is_empty() => break,
            None => return None,
        }
    }
    Some(Fold {
        issue: issue.parse().ok()?,
        when,
        spans,
    })
}

/// `folds` with each fold that follows another of the same issue and day joined to it, and a span
/// that starts where the one before it ends joined to that.
fn merged(folds: Vec<Fold>) -> Vec<Fold> {
    let mut out: Vec<Fold> = Vec::new();
    for fold in folds {
        match out.last_mut() {
            Some(last) if last.issue == fold.issue && last.when == fold.when => {
                for span in fold.spans {
                    match last.spans.last_mut() {
                        Some(end) if span.0 == end.1 + 1 => end.1 = span.1,
                        Some(end) if span.0 >= end.0 && span.1 <= end.1 => {}
                        _ => last.spans.push(span),
                    }
                }
            }
            _ => out.push(fold),
        }
    }
    out
}

/// A history note with every §11 paragraph that is a fold (`paragraph_fold`) as one line of the short
/// form (R5325000), the lines of one issue and day joined; every other block (a paragraph that is
/// not of that form, a heading, a list) as it was. The note itself when nothing in it changes, so a
/// note already short comes back byte for byte.
fn normalized(root: &Path, text: &str) -> String {
    enum Block {
        Folds(Vec<Fold>),
        Text(String),
    }
    let mut blocks: Vec<Block> = Vec::new();
    let mut converted = false;
    let mut lines: Vec<&str> = Vec::new();
    for line in text.lines().map(Some).chain([None]) {
        if let Some(line) = line.filter(|line| !line.trim().is_empty()) {
            lines.push(line);
            continue;
        }
        if lines.is_empty() {
            continue;
        }
        let joined = lines.join("\n");
        let short: Option<Vec<Fold>> = lines.iter().map(|line| line_fold(line)).collect();
        blocks.push(match (short, paragraph_fold(root, &joined)) {
            (Some(folds), _) => Block::Folds(folds),
            (None, Some(fold)) => {
                converted = true;
                Block::Folds(vec![fold])
            }
            (None, None) => Block::Text(joined),
        });
        lines.clear();
    }
    if !converted {
        return text.to_string();
    }
    let flush = |run: &mut Vec<Fold>, out: &mut Vec<String>| {
        if !run.is_empty() {
            let folds = merged(std::mem::take(run));
            out.push(folds.iter().map(render_fold).collect::<Vec<_>>().join("\n"));
        }
    };
    let mut out: Vec<String> = Vec::new();
    let mut run: Vec<Fold> = Vec::new();
    for block in blocks {
        match block {
            Block::Folds(folds) => run.extend(folds),
            Block::Text(block) => {
                flush(&mut run, &mut out);
                out.push(block);
            }
        }
    }
    flush(&mut run, &mut out);
    out.join("\n\n") + "\n"
}

/// Rewrite every `spec/history/<n>.md` in the short form (`normalized`): how many notes changed and
/// the bytes they held before and after.
fn shorten_history(root: &Path) -> Result<(usize, usize, usize)> {
    let mut files = Vec::new();
    walk(&root.join("spec").join(HISTORY_DIR), &mut files);
    let (mut changed, mut before, mut after) = (0, 0, 0);
    for path in files {
        let text = fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
        let short = normalized(root, &text);
        if short != text {
            fs::write(&path, &short).with_context(|| format!("writing {}", path.display()))?;
            changed += 1;
            before += text.len();
            after += short.len();
        }
    }
    Ok((changed, before, after))
}

fn fold(root: &Path) -> Result<()> {
    let mut pending = Vec::new();
    for (path, number, text) in read_pending(root)? {
        let number = number.with_context(|| {
            format!(
                "{}: not `<n>.md`, so it has no place (`spec check` rule 6)",
                relative(root, &path)
            )
        })?;
        pending.push((number, path, text));
    }
    pending.sort_by_key(|(number, _, _)| *number);
    let history = root.join("spec").join(HISTORY_DIR);
    for (number, file, text) in &pending {
        fs::create_dir_all(&history).with_context(|| format!("creating {}", history.display()))?;
        let path = history.join(format!("{number}.md"));
        // An issue folded before (a second pull request of its) keeps what it has.
        let before = if path.exists() {
            fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?
        } else {
            String::new()
        };
        fs::write(&path, filed(&before, text)).with_context(|| format!("writing {}", path.display()))?;
        fs::remove_file(file).with_context(|| format!("removing {}", file.display()))?;
    }
    // R5325000: every note, the ones just filed among them, in the short form.
    let (changed, before, after) = shorten_history(root)?;
    if changed > 0 {
        println!("spec fold: {changed} history note(s) in the short form, {before} bytes to {after}");
    }
    let numbers: Vec<String> = pending
        .iter()
        .map(|(number, _, _)| format!("#{number}"))
        .collect();
    println!(
        "spec fold: {} pending paragraph(s) into spec/{HISTORY_DIR}/{}",
        pending.len(),
        if numbers.is_empty() {
            String::new()
        } else {
            format!(" ({})", numbers.join(", "))
        }
    );
    index(root)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_skips_the_used_ids_of_its_own_block_only() {
        let used = BTreeSet::from([5_709_000, 5_710_000, 5_710_001, 5_710_003, 5_711_000]);
        assert_eq!(lowest_free(5710, &used), Some(5_710_002));
        assert_eq!(lowest_free(5710, &BTreeSet::new()), Some(5_710_000));
        assert_eq!(lowest_free(5709, &used), Some(5_709_001));
        assert_eq!(lowest_free(7, &BTreeSet::from([7000])), Some(7001));
    }

    #[test]
    fn next_finds_nothing_in_a_full_block() {
        let full: BTreeSet<u64> = (5_861_000..5_862_000).collect();
        assert_eq!(lowest_free(5861, &full), None);
        assert_eq!(lowest_free(u64::MAX, &BTreeSet::new()), None);
    }

    #[test]
    fn next_reads_the_notes_on_disk() {
        let root = std::env::temp_dir().join(format!("jackioh-spec-next-{}", std::process::id()));
        let rulings = root.join("spec").join("rulings");
        fs::create_dir_all(&rulings).unwrap();
        // Built from numbers, so `spec check` reads no ruling cited here.
        for number in [5_710_000u64, 5_710_001, 5_711_000] {
            let id = note_stem(number);
            fs::write(
                rulings.join(format!("{id}.md")),
                format!("---\nid: {id}\ntitle: t\ncards: c\n---\n"),
            )
            .unwrap();
        }
        let used = used_ids(&root).unwrap();
        fs::remove_dir_all(&root).unwrap();
        assert_eq!(lowest_free(5710, &used), Some(5_710_002));
        assert!(next(&root, "abc").unwrap_err().to_string().starts_with("usage: "));
    }

    const NOTE: &str = "---\nid: R195\ntitle: When a card glows yellow (`conditionActive`)\ncards: \"§10.8, §10.9, #10\"\nproven_in:\n  - crates/engine/tests/rules/condition_active.rs\n  - crates/cards/tests/cross/condition_active.rs\n---\nThe ruling ([[R113]], [[§10.8]]).\n";

    #[test]
    fn reads_a_ruling_notes_front_matter() {
        let note = parse_note("spec/rulings/R0195.md".into(), "R0195".into(), NOTE).unwrap();
        assert_eq!(note.id.as_deref(), Some("R195"));
        assert_eq!(
            note.title.as_deref(),
            Some("When a card glows yellow (`conditionActive`)")
        );
        assert_eq!(
            note.proven_in,
            vec![
                "crates/engine/tests/rules/condition_active.rs".to_string(),
                "crates/cards/tests/cross/condition_active.rs".to_string()
            ]
        );
        assert_eq!(note.cards.as_deref(), Some("§10.8, §10.9, #10"));
    }

    #[test]
    fn names_a_note_without_a_title_or_cards() {
        let path = "spec/rulings/R0195.md";
        let note = |text: &str| parse_note(path.into(), "R0195".into(), text).unwrap();
        let no_title = format!("{path}: `title` is missing or empty in the front matter");
        let no_cards = format!("{path}: `cards` is missing or empty in the front matter");

        assert!(unfilled_fields(&note(NOTE)).is_empty());
        assert_eq!(
            unfilled_fields(&note("---\nid: R195\nproven_in: []\n---\n")),
            vec![no_title.clone(), no_cards.clone()]
        );
        assert_eq!(
            unfilled_fields(&note(
                "---\nid: R195\ntitle: \"  \"\ncards:\nproven_in: []\n---\n"
            )),
            vec![no_title, no_cards.clone()]
        );
        assert_eq!(
            unfilled_fields(&note(
                "---\nid: R195\ntitle: Glow\ncards: \"\"\nproven_in: []\n---\n"
            )),
            vec![no_cards]
        );
    }

    #[test]
    fn reads_the_rulings_sections_and_cards_a_notes_cards_names() {
        let card = |set: &'static str, index: &str| CardsRef::Card {
            set,
            index: index.to_string(),
        };
        assert_eq!(
            cards_refs(
                "§10.8, §9, §2.6., R113–R195; #10, #25r, C+ #12.1–C+ #12.8, #13, Meditative #40 Feng Shui, #41; Core #98, issue #781 (issue #1836), B47, CLAUDE.md rule 4, S20, XR5, C#7"
            ),
            vec![
                CardsRef::Ruling(113),
                CardsRef::Ruling(195),
                CardsRef::Section("10.8".to_string()),
                CardsRef::Section("9".to_string()),
                CardsRef::Section("2.6".to_string()),
                card("Core", "10"),
                card("Core", "25"),
                card("Classic+", "12.1"),
                card("Classic+", "12.8"),
                card("Classic+", "13"),
                card("Meditative", "40"),
                card("Meditative", "41"),
                card("Core", "98"),
            ]
        );
    }

    #[test]
    fn flags_a_ruling_section_or_card_that_cards_names_and_nothing_holds() {
        let path = "spec/rulings/R0195.md";
        let note = |cards: &str| {
            parse_note(
                path.into(),
                "R0195".into(),
                &format!("---\nid: R195\ntitle: Glow\ncards: \"{cards}\"\nproven_in: []\n---\n"),
            )
            .unwrap()
        };
        let ids = BTreeMap::from([(113, "spec/rulings/R0113.md".to_string())]);
        let sections = BTreeSet::from(["10.3".to_string()]);
        let catalog = catalog_indices(
            r#"{"core-010": {"set": "Core", "index": "10"}, "meditativeplus-001-1": {"set": "Meditative+", "index": "1.1"}}"#,
        )
        .unwrap();
        assert!(
            unresolved_cards_refs(
                &note("R113, §10.3, #10, Meditative+ #1.1, issue #781"),
                &ids,
                &sections,
                &catalog
            )
            .is_empty()
        );
        assert_eq!(
            unresolved_cards_refs(
                &note("R113, R195, §10.3, §10.99, #10, #11, M+ #1.1, #1.2"),
                &ids,
                &sections,
                &catalog
            ),
            vec![
                format!("{path}: `cards` names R195, which has no note in spec/rulings/"),
                format!("{path}: `cards` names §10.99, which no heading in spec/ defines"),
                format!(
                    "{path}: `cards` names Core #11, which is no card in crates/cards/catalog.json (an issue is written `issue #<n>`)"
                ),
                format!(
                    "{path}: `cards` names Meditative+ #1.2, which is no card in crates/cards/catalog.json (an issue is written `issue #<n>`)"
                ),
            ]
        );
    }

    #[test]
    fn reads_each_sets_card_indices_from_the_catalog() {
        assert_eq!(
            catalog_indices(r#"{"core-051-1": {"set": "Core", "index": "51.1"}, "core-t-coin": {"set": "Core", "index": "T-coin"}, "classicplus-t-ai-01": {"set": "Classic+", "index": "T-AI-1"}}"#).unwrap(),
            BTreeMap::from([
                (
                    "Classic+".to_string(),
                    BTreeSet::from(["T-AI-1".to_string()])
                ),
                (
                    "Core".to_string(),
                    BTreeSet::from(["51.1".to_string(), "T-coin".to_string()])
                ),
            ])
        );
        assert!(catalog_indices("[]").is_err());
        assert!(catalog_indices("{").is_err());
    }

    #[test]
    fn folds_the_pending_paragraphs_into_their_issues_history_and_rewrites_the_index() {
        let root = std::env::temp_dir().join(format!("jackioh-spec-fold-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("spec").join("rulings")).unwrap();
        fs::create_dir_all(root.join("spec").join("pending")).unwrap();
        fs::create_dir_all(root.join("spec").join(HISTORY_DIR)).unwrap();
        fs::write(root.join("spec").join("rulings").join("R0195.md"), NOTE).unwrap();
        let history = |n: u32| root.join("spec").join(HISTORY_DIR).join(format!("{n}.md"));
        // Issue #31 was folded once already; issue #2198 never was.
        fs::write(history(31), "**[[R195]] is old.**\n").unwrap();
        fs::write(root.join("spec").join("INDEX.md"), "stale").unwrap();
        fs::write(
            root.join("spec").join("pending").join("2198.md"),
            "**[[R195]] is later.**\n",
        )
        .unwrap();
        fs::write(
            root.join("spec").join("pending").join("31.md"),
            "\n**[[R195]] is earlier.**\n\n",
        )
        .unwrap();

        fold(&root).unwrap();
        assert_eq!(
            fs::read_to_string(history(31)).unwrap(),
            "**[[R195]] is old.**\n\n**[[R195]] is earlier.**\n"
        );
        assert_eq!(
            fs::read_to_string(history(2198)).unwrap(),
            "**[[R195]] is later.**\n"
        );
        assert!(read_pending(&root).unwrap().is_empty());
        let note = parse_note("spec/rulings/R0195.md".into(), "R0195".into(), NOTE).unwrap();
        assert_eq!(
            fs::read_to_string(root.join("spec").join("INDEX.md")).unwrap(),
            render_index(&[note]).unwrap()
        );
        // #3804: and the cards by keyword, tag and pool beside it.
        assert_eq!(
            fs::read_to_string(root.join("spec").join(crate::spec_cards::CARDS_NOTE)).unwrap(),
            crate::spec_cards::render(&root).unwrap()
        );

        // Nothing pending changes nothing but the index.
        fold(&root).unwrap();
        assert_eq!(
            fs::read_to_string(history(31)).unwrap(),
            "**[[R195]] is old.**\n\n**[[R195]] is earlier.**\n"
        );

        // A name with no number has no place: `fold` refuses it and leaves every file as it was.
        fs::write(root.join("spec").join("pending").join("temp-spec-2198.md"), "x").unwrap();
        assert!(fold(&root).is_err());
        assert_eq!(read_pending(&root).unwrap().len(), 1);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn r5325000_a_history_note_is_one_line_a_fold_and_stays_so() {
        let root = std::env::temp_dir().join(format!("jackioh-spec-short-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let rulings = root.join("spec").join("rulings");
        fs::create_dir_all(&rulings).unwrap();
        for id in [58, 1006000, 1010000, 1010001, 1010002] {
            fs::write(rulings.join(format!("R{id:04}.md")), "x").unwrap();
        }
        let missing = 1010009;
        let long = format!(
            "**[[R1010000]] to [[R1010002]] put the learned evaluation behind a switch (issue #1010, part 5 of #466, 2026-10-17)**: the paragraph\nrestating them over two lines ([[R1010001]]).\n\n\
                    **[[R1006000]] is later (issue #1010, 2026-10-17)**: more.\n\n\
                    **[[R58]] and [[R1006000]] are patched (issue #1010, patch v0.3.Y)**: undated.\n\n\
                    **An unlinked ruling has no link (issue #1010, 2026-10-18)**: kept as written.\n\n\
                    **[[R{missing}]] has no note (issue #1010, 2026-10-18)**: kept as written.\n\n\
                    - **[[R1010000]] a list item (issue #1010, 2026-10-18)**: kept as written.\n"
        );
        let short = normalized(&root, &long);
        assert_eq!(
            short,
            format!(
                "Issue #1010, 2026-10-17: [[R1010000]] to [[R1010002]], [[R1006000]]\n\
             Issue #1010, patch v0.3.Y: [[R58]], [[R1006000]]\n\n\
             **An unlinked ruling has no link (issue #1010, 2026-10-18)**: kept as written.\n\n\
             **[[R{missing}]] has no note (issue #1010, 2026-10-18)**: kept as written.\n\n\
             - **[[R1010000]] a list item (issue #1010, 2026-10-18)**: kept as written.\n"
            )
        );
        assert!(
            !short.contains("restating"),
            "a fold's paragraph is not written again"
        );
        // Idempotent, and what a later fold files after a short note joins it.
        assert_eq!(normalized(&root, &short), short);
        let later = filed(
            &short,
            "**[[R1010001]] is again (issue #1010, 2026-10-18)**: more.",
        );
        assert!(normalized(&root, &later).contains("**An unlinked"));
        assert!(normalized(&root, &later).contains("\nIssue #1010, 2026-10-18: [[R1010001]]\n"));
        // A note with nothing to shorten is returned byte for byte.
        let kept = "# Pending\n\n\n- not a fold\n";
        assert_eq!(normalized(&root, kept), kept);

        // `fold` shortens the notes already filed, with nothing pending.
        fs::create_dir_all(root.join("spec").join(HISTORY_DIR)).unwrap();
        fs::create_dir_all(root.join("spec").join("pending")).unwrap();
        let path = root.join("spec").join(HISTORY_DIR).join("1010.md");
        fs::write(&path, &long).unwrap();
        let (changed, before, after) = shorten_history(&root).unwrap();
        assert_eq!(
            (changed, before, after),
            (1, long.len(), fs::read_to_string(&path).unwrap().len())
        );
        assert!(after < before);
        assert_eq!(fs::read_to_string(&path).unwrap(), short);
        assert_eq!(shorten_history(&root).unwrap().0, 0);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_note_longer_than_one_read_returns_is_refused_and_the_index_is_not() {
        assert_eq!(
            oversized_note("spec/08-catalog/8.10-stinkyscape.md", NOTE_MAX_BYTES),
            None
        );
        assert_eq!(
            oversized_note("spec/08-catalog/8.10-stinkyscape.md", NOTE_MAX_BYTES + 1),
            Some("spec/08-catalog/8.10-stinkyscape.md: 256 KB, and a note is 256 KB at most, what one read returns: split it, a section into one note a subsection (spec/README.md, The map)".to_string())
        );
        assert_eq!(oversized_note("spec/INDEX.md", 4 * NOTE_MAX_BYTES), None);

        // `check` reads the notes' sizes: a section's note that has outgrown the limit fails it.
        let root = passing_tree(&format!("jackioh-spec-oversized-{}", std::process::id()));
        fs::write(
            root.join("spec").join("02-core-systems.md"),
            "## 2. Core systems\n",
        )
        .unwrap();
        assert_eq!(problems(&root).unwrap().0, Vec::<String>::new());
        let long = format!("## 2. Core systems\n{}", "word ".repeat(NOTE_MAX_BYTES / 5));
        fs::write(root.join("spec").join("02-core-systems.md"), long).unwrap();
        let found = problems(&root).unwrap().0;
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].starts_with("spec/02-core-systems.md: 256 KB, and a note is 256 KB at most"),
            "{found:?}"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn r5324000_a_ruling_note_is_on_the_template_and_its_body_under_the_cap() {
        let path = "spec/rulings/R0003.md";
        let good = "**Decision.** Nth empty draw deals N damage.\n**Why.** Hearthstone's Fatigue.\n**Covers.**\n- **C #7 Vanilla** (a list item's bold is no label): the same.\n**Leaves alone.** Overdraw.\n";
        assert_eq!(off_template(path, good), Vec::<String>::new());
        assert_eq!(
            off_template(path, "**Decision.** Only the rule.\n"),
            Vec::<String>::new()
        );

        // No `Decision` first, a label not on the template, one out of order, one repeated.
        assert_eq!(off_template(path, "Nth empty draw deals N damage.\n").len(), 1);
        let unknown = off_template(path, "**Decision.** X.\n**How it plays.** Y.\n");
        assert_eq!(unknown.len(), 1, "{unknown:?}");
        assert!(
            unknown[0].contains("`**How it plays.**` is not a template label"),
            "{unknown:?}"
        );
        let order = off_template(path, "**Decision.** X.\n**Covers.** Y.\n**Why.** Z.\n");
        assert_eq!(order.len(), 1, "{order:?}");
        assert!(
            order[0].contains("body line 3: `**Why.**` repeats a label or comes out"),
            "{order:?}"
        );
        assert_eq!(
            off_template(path, "**Decision.** X.\n**Decision.** Y.\n").len(),
            1
        );

        // The cap counts the body's bytes.
        let at_cap = format!(
            "**Decision.** {}",
            "x".repeat(RULING_BODY_MAX_BYTES - "**Decision.** ".len())
        );
        assert_eq!(off_template(path, &at_cap), Vec::<String>::new());
        let over = off_template(path, &format!("{at_cap}x"));
        assert_eq!(over.len(), 1, "{over:?}");
        assert!(
            over[0].contains(&format!("{} bytes", RULING_BODY_MAX_BYTES + 1)),
            "{over:?}"
        );

        // The list leaves an old note alone, and fails a stale name, a missing one and growth.
        let note = |body: &str| (path.to_string(), format!("---\nid: R3\n---\n{body}"));
        let old = [note("Nth empty draw deals N damage.\n")];
        let new = [note("**Decision.** Nth empty draw deals N damage.\n")];
        assert_eq!(template_problems(&old, "").len(), 1);
        assert_eq!(template_problems(&old, "R0003.md 31\n"), Vec::<String>::new());
        assert_eq!(template_problems(&new, ""), Vec::<String>::new());
        assert_eq!(
            template_problems(&new, "R0003.md 31\n"),
            vec![format!(
                "{UNREWRITTEN_PATH}: R0003.md is on the template now: take it off the list (R5324000)"
            )]
        );
        assert_eq!(
            template_problems(&new, "R0004.md 31\n"),
            vec![format!(
                "{UNREWRITTEN_PATH}: R0004.md is no note in spec/rulings/"
            )]
        );
        let grown: String = (0..=UNREWRITTEN_MAX).map(|n| format!("R{n:04}.md 1\n")).collect();
        assert!(
            template_problems(&old, &grown)[0].contains("it only shrinks"),
            "{:?}",
            template_problems(&old, &grown)[0]
        );

        // A listed note may grow to the cap, or to its listed size when over it, and no further.
        let long = |bytes: usize| [note(&"x".repeat(bytes))];
        assert_eq!(
            template_problems(&long(RULING_BODY_MAX_BYTES), "R0003.md 31\n"),
            Vec::<String>::new()
        );
        let grew = template_problems(&long(RULING_BODY_MAX_BYTES + 1), "R0003.md 31\n");
        assert_eq!(grew.len(), 1, "{grew:?}");
        assert!(grew[0].contains("its body grew to 4097 bytes"), "{grew:?}");
        assert_eq!(
            template_problems(&long(9000), "R0003.md 9000\n"),
            Vec::<String>::new()
        );
        assert_eq!(template_problems(&long(9001), "R0003.md 9000\n").len(), 1);
        assert!(template_problems(&old, "R0003.md\n")[0].contains("is not `<note> <body bytes>`"));

        // A note newer than the list is never listed off the template, even in a rewritten note's place.
        let newer = format!("R{}", UNREWRITTEN_NEWEST + 1);
        let fresh = [(
            format!("spec/rulings/{newer}.md"),
            "---\nid: X\n---\nOld style.\n".to_string(),
        )];
        let refused = template_problems(&fresh, &format!("{newer}.md 11\n"));
        assert_eq!(refused.len(), 1, "{refused:?}");
        assert!(refused[0].contains("is newer than the list"), "{refused:?}");
        // ... but one on the template whose body no rewrite fits under the cap may wait there.
        let big = format!("**Decision.** {}", "x".repeat(RULING_BODY_MAX_BYTES));
        let over = [(
            format!("spec/rulings/{newer}.md"),
            format!("---\nid: X\n---\n{big}"),
        )];
        let listed = format!("{newer}.md {}\n", big.len());
        assert_eq!(template_problems(&over, &listed), Vec::<String>::new());

        // `check` reads the list from the repository root.
        let root = passing_tree(&format!("jackioh-spec-template-{}", std::process::id()));
        assert_eq!(problems(&root).unwrap().0, Vec::<String>::new());
        let rulings = root.join("spec").join("rulings").join("R0003.md");
        let text = fs::read_to_string(&rulings)
            .unwrap()
            .replace("**Decision.** ", "");
        fs::write(&rulings, text).unwrap();
        assert_eq!(problems(&root).unwrap().0.len(), 1);
        fs::create_dir_all(root.join("crates").join("tools")).unwrap();
        fs::write(root.join(UNREWRITTEN_PATH), "R0003.md 43\n").unwrap();
        assert_eq!(problems(&root).unwrap().0, Vec::<String>::new());
        let _ = fs::remove_dir_all(&root);
    }

    /// A tree `problems` passes: one R3 note proved by one Rust test. Each test passes its
    /// own `name`, since tests run in parallel under one process id.
    fn passing_tree(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("spec").join("rulings")).unwrap();
        fs::create_dir_all(root.join("crates").join("cards")).unwrap();
        fs::create_dir_all(root.join("apps").join("edge").join("src")).unwrap();
        fs::create_dir_all(root.join("apps").join("admin").join("src")).unwrap();
        fs::write(root.join(CATALOG_PATH), "{}").unwrap();
        fs::write(
            root.join("crates").join("fatigue.rs"),
            "#[test]\nfn r3_fatigue() {}\n",
        )
        .unwrap();
        fs::write(
            root.join("spec").join("rulings").join("R0003.md"),
            "---\nid: R3\ntitle: Fatigue effect\ncards: \"R3\"\nproven_in:\n  - crates/fatigue.rs\n---\n**Decision.** Nth empty draw deals N damage to your hero\n",
        )
        .unwrap();
        root
    }

    #[test]
    fn check_holds_the_pending_paragraphs_to_their_names_and_never_the_index_to_the_notes() {
        let root = passing_tree(&format!("jackioh-spec-pending-{}", std::process::id()));
        fs::create_dir_all(root.join("spec").join("pending")).unwrap();
        // No index at all and a paragraph pending: a branch writes neither file every branch shares.
        fs::write(
            root.join("spec").join("pending").join("2198.md"),
            "**[[R3]] is new.**\n",
        )
        .unwrap();
        let (clean, _) = problems(&root).unwrap();

        fs::write(root.join("spec").join("pending").join("2199.md"), " \n").unwrap();
        fs::write(
            root.join("spec").join("pending").join("temp-spec-2200.md"),
            "**[[R3]]**\n",
        )
        .unwrap();
        let (named, _) = problems(&root).unwrap();
        let pending = pending_problems(&root, &read_pending(&root).unwrap());
        let _ = fs::remove_dir_all(&root);
        assert!(clean.is_empty(), "{clean:?}");
        assert_eq!(
            named,
            vec![
                "spec/pending/2199.md: a pending paragraph is empty".to_string(),
                "spec/pending/temp-spec-2200.md: a pending paragraph is `spec/pending/<n>.md`, n the number of its issue or pull request".to_string(),
            ]
        );
        assert_eq!(named, pending);
    }

    #[test]
    fn check_reads_edge_workers_citations() {
        let root = passing_tree(&format!("jackioh-spec-edge-{}", std::process::id()));
        let edge = root.join("apps").join("edge").join("src").join("edge.ts");
        fs::write(&edge, "// R3 ok\n").unwrap();
        let (clean, _) = problems(&root).unwrap();
        // Built dynamically: this file is itself what `check` reads (rule 3).
        let bogus = 999_999;
        fs::write(&edge, format!("// R{bogus} bogus\n")).unwrap();
        let (broken, _) = problems(&root).unwrap();
        fs::write(&edge, "// R3 ok\n").unwrap();
        let (restored, _) = problems(&root).unwrap();
        let _ = fs::remove_dir_all(&root);
        assert!(clean.is_empty(), "{clean:?}");
        assert_eq!(
            broken,
            vec![format!(
                "apps/edge/src/edge.ts:1: R{bogus} has no note in spec/rulings/"
            )]
        );
        assert!(restored.is_empty(), "{restored:?}");
        assert!(proves("apps/edge/src/routing.test.ts", "it(\"R3 ok\", () => {});", 3).unwrap());
    }

    #[test]
    fn unquotes_yaml_scalars() {
        assert_eq!(unquote("\"\\\"Lose health\\\"\""), "\"Lose health\"");
        assert_eq!(unquote("'it''s'"), "it's");
        assert_eq!(unquote("C #15 Nose Hunter"), "C #15 Nose Hunter");
        let fields = front_matter("---\nproven_in: []\ncards: \"\"\n---\n").unwrap();
        assert_eq!(fields[0], ("proven_in".to_string(), Field::List(Vec::new())));
        assert_eq!(fields[1], ("cards".to_string(), Field::Scalar(String::new())));
    }

    #[test]
    fn refuses_a_note_without_front_matter() {
        assert!(front_matter("id: R1\n").is_err());
        assert!(front_matter("---\nid: R1\n").is_err());
    }

    #[test]
    fn names_a_rulings_file_with_four_digits() {
        assert_eq!(note_stem(1), "R0001");
        assert_eq!(note_stem(195), "R0195");
        assert_eq!(ruling_number("R195"), Some(195));
        assert_eq!(ruling_number("R"), None);
        assert_eq!(ruling_number("§10.3"), None);
    }

    #[test]
    fn r690000_a_block_number_names_its_note_proof_and_index_row() {
        let text = "---\nid: R690000\ntitle: A new ruling takes a number from its issue's block (issue #690)\ncards: \"§11\"\nproven_in:\n  - crates/tools/src/spec.rs\n---\n";
        let block = parse_note("spec/rulings/R690000.md".into(), "R690000".into(), text).unwrap();
        let number = block.id.as_deref().and_then(ruling_number).unwrap();
        assert_eq!(number, 690_000);
        assert_eq!(note_stem(number), block.stem);
        assert!(unfilled_fields(&block).is_empty());
        assert_eq!(name_tokens("r690000_x"), vec![690_000]);
        let sequential = parse_note("spec/rulings/R0195.md".into(), "R0195".into(), NOTE).unwrap();
        let out = render_index(&[block, sequential]).unwrap();
        assert_eq!(
            &out[INDEX_HEADER.len()..],
            "| R195 | When a card glows yellow (`conditionActive`) | [R0195](rulings/R0195.md) | §10.8, §10.9, #10 |\n| R690000 | A new ruling takes a number from its issue's block (issue #690) | [R690000](rulings/R690000.md) | §11 |\n"
        );
    }

    #[test]
    fn finds_citations_as_words_only() {
        // Only ids with a note here: this file is itself in what `check` reads (rule 3).
        let found: Vec<u64> = citations("R1, (R113), R113's, R244–R245; XR5, R5a, R_6, R0195")
            .into_iter()
            .map(|(_, n)| n)
            .collect();
        assert_eq!(found, vec![1, 113, 113, 244, 245, 195]);
    }

    #[test]
    fn refuses_an_unresolved_ruling_marker_and_passes_ordinary_prose() {
        // Built from UNRESOLVED_MARKERS: this file is itself in what `check` reads (rule 7).
        let proposed = UNRESOLVED_MARKERS[0];
        let unwritten = UNRESOLVED_MARKERS[1];
        let path = "crates/server/src/api/x.rs";
        let stale = format!(
            "// NOT IN SPEC, and {} — {} for §11:\nfn f() {{}}\n/// {}{} for §11: a ban is server state.\n",
            unwritten.replace("r-row", "R-row"),
            proposed.to_uppercase(),
            proposed[..1].to_uppercase(),
            &proposed[1..],
        );
        let found = unresolved_markers(path, &stale);
        assert_eq!(found.len(), 3);
        assert!(found[0].starts_with(&format!("{path}:1: `{proposed}`")));
        assert!(found[1].starts_with(&format!("{path}:1: `{unwritten}`")));
        assert!(found[2].starts_with(&format!("{path}:3: `{proposed}`")));

        let prose = format!(
            "// Not in SPEC, and no R-row: wording only.\n// R159: only the positive answer is remembered.\n/// Proposed R82 excludes the play.\n//! the checks a proposed name passes\n// un{proposed}, pia{unwritten}\n"
        );
        assert!(unresolved_markers(path, &prose).is_empty());
    }

    #[test]
    fn refuses_a_ruling_marker_whose_sentence_links_no_ruling() {
        let path = "spec/02-core-systems.md";
        let text = [
            "**Ruling:** the Nth empty draw deals N damage. It is reported ([[R3]]).",
            "| Hand | Cap 10 (ruling) | [[R4]] |",
            "5. Player 1 draws on turn 1 (**Ruling**, Hearthstone convention).",
            "**Ruling (rotation topology):** a ring.",
            "**Ruling:** attacks are not lane-restricted ([[R5]]). Lanes matter for adjacency.",
            "| Hand | Cap 10 (ruling, [[R4]]) |",
            "**Ruling ([[R58]]):** one draw casts at most one.",
            "**Ruling (rotation topology, [[R14]]):** a ring.",
            "A ruling or a section written before the rename, and the rulings of §11.",
            "`(ruling)` is code, and a link before a marker ([[R3]]) is not its link (ruling).",
            "```text",
            "**Ruling:** inside a fence.",
            "```",
        ]
        .join("\n");
        let found = unlinked_markers(path, &text);
        let lines: Vec<&str> = found.iter().map(|f| f.split(':').nth(1).unwrap_or("")).collect();
        assert_eq!(lines, vec!["1", "2", "3", "4", "10"]);
        assert!(found[0].starts_with(&format!(
            "{path}:1: a ruling marker whose sentence links no ruling"
        )));
    }

    #[test]
    fn holds_only_the_notes_of_sections_two_to_ten_to_their_markers() {
        for path in [
            "spec/02-core-systems.md",
            "spec/08-catalog.md",
            "spec/08-catalog/8.10-stinkyscape.md",
            "spec/10-engine-guide.md",
            "spec/10-engine-guide/10.8-viewfor.md",
        ] {
            assert!(is_marked_section(path), "{path}");
        }
        for path in [
            "spec/01-overview.md",
            "spec/11-rulings.md",
            "spec/history/2198.md",
            "spec/pending/2198.md",
            "spec/13-duos.md",
            "spec/README.md",
            "spec/INDEX.md",
            "spec/rulings/R0003.md",
        ] {
            assert!(!is_marked_section(path), "{path}");
        }
    }

    #[test]
    fn check_fails_on_an_unlinked_ruling_marker_until_it_links_its_ruling() {
        let root = passing_tree(&format!("jackioh-spec-markers-{}", std::process::id()));
        index(&root).unwrap();
        let section = root.join("spec").join("02-core-systems.md");
        fs::write(
            &section,
            "## 2. Core systems\n\n**Ruling:** the Nth empty draw deals N damage.\n",
        )
        .unwrap();
        let (unlinked, _) = problems(&root).unwrap();
        fs::write(
            &section,
            "## 2. Core systems\n\n**Ruling:** the Nth empty draw deals N damage ([[R3]]).\n",
        )
        .unwrap();
        let (linked, _) = problems(&root).unwrap();
        let _ = fs::remove_dir_all(&root);
        assert_eq!(
            unlinked,
            vec![
                "spec/02-core-systems.md:3: a ruling marker whose sentence links no ruling: add the `[[R<n>]]` of the note that decides it (REVIEW A2.3)".to_string()
            ]
        );
        assert!(linked.is_empty(), "{linked:?}");
    }

    #[test]
    fn problems_rejects_a_note_whose_id_belongs_elsewhere() {
        let root = passing_tree("jackioh-spec-id-elsewhere");
        let note = root.join("spec").join("rulings").join("R0003.md");
        fs::write(
            &note,
            "---\nid: R4\ntitle: Fatigue effect\ncards: \"R3\"\nproven_in:\n  - crates/fatigue.rs\n---\n**Decision.** Nth empty draw deals N damage to your hero\n",
        )
        .unwrap();
        let (found, _) = problems(&root).unwrap();
        assert_eq!(
            found,
            vec![
                "spec/rulings/R0003.md: `id: R4` belongs in R0004.md".to_string(),
                "spec/rulings/R0003.md: `proven_in` crates/fatigue.rs has no test that runs named after R4 (a #[test] fn, a fn a test macro lists or a mod holding one, with the token r4; an it/test/describe title with R4 and no .skip, .todo, .fixme or .only; or an SQL `### R4: …` heading)".to_string(),
                "crates/fatigue.rs:2: `r3_fatigue` names r3, which has no note in spec/rulings/".to_string(),
                "spec/rulings/R0003.md: `cards` names R3, which has no note in spec/rulings/".to_string(),
            ]
        );
        fs::write(
            &note,
            "---\nid: R3\ntitle: Fatigue effect\ncards: \"R3\"\nproven_in:\n  - crates/fatigue.rs\n---\n**Decision.** Nth empty draw deals N damage to your hero\n",
        )
        .unwrap();
        let (restored, _) = problems(&root).unwrap();
        let _ = fs::remove_dir_all(&root);
        assert!(restored.is_empty(), "{restored:?}");
    }

    #[test]
    fn problems_rejects_a_duplicate_ruling_id() {
        let root = passing_tree("jackioh-spec-duplicate-id");
        let note = root.join("spec").join("rulings").join("R0003.md");
        let text = fs::read_to_string(&note).unwrap();
        fs::write(root.join("spec").join("rulings").join("R0004.md"), text).unwrap();
        let (found, _) = problems(&root).unwrap();
        assert_eq!(
            found,
            vec![
                "spec/rulings/R0004.md: `id: R3` belongs in R0003.md".to_string(),
                "spec/rulings/R0004.md: R3 is also the id of spec/rulings/R0003.md".to_string(),
            ]
        );
        fs::remove_file(root.join("spec").join("rulings").join("R0004.md")).unwrap();
        let (restored, _) = problems(&root).unwrap();
        let _ = fs::remove_dir_all(&root);
        assert!(restored.is_empty(), "{restored:?}");
    }

    #[test]
    fn problems_rejects_a_note_with_no_id() {
        let root = passing_tree("jackioh-spec-no-id");
        let note = root.join("spec").join("rulings").join("R0003.md");
        fs::write(
            &note,
            "---\ntitle: Fatigue effect\ncards: \"R3\"\nproven_in:\n  - crates/fatigue.rs\n---\n**Decision.** Nth empty draw deals N damage to your hero\n",
        )
        .unwrap();
        let (found, _) = problems(&root).unwrap();
        assert_eq!(
            found,
            vec![
                "spec/rulings/R0003.md: no `id` in the front matter".to_string(),
                "crates/fatigue.rs:2: `r3_fatigue` names r3, which has no note in spec/rulings/".to_string(),
                "spec/rulings/R0003.md: `cards` names R3, which has no note in spec/rulings/".to_string(),
            ]
        );
        fs::write(
            &note,
            "---\nid: R3\ntitle: Fatigue effect\ncards: \"R3\"\nproven_in:\n  - crates/fatigue.rs\n---\n**Decision.** Nth empty draw deals N damage to your hero\n",
        )
        .unwrap();
        let (restored, _) = problems(&root).unwrap();
        let _ = fs::remove_dir_all(&root);
        assert!(restored.is_empty(), "{restored:?}");
    }

    #[test]
    fn problems_rejects_a_note_with_a_non_ruling_id() {
        let root = passing_tree("jackioh-spec-non-ruling-id");
        let note = root.join("spec").join("rulings").join("R0003.md");
        fs::write(
            &note,
            "---\nid: X3\ntitle: Fatigue effect\ncards: \"R3\"\nproven_in:\n  - crates/fatigue.rs\n---\n**Decision.** Nth empty draw deals N damage to your hero\n",
        )
        .unwrap();
        let (found, _) = problems(&root).unwrap();
        assert_eq!(
            found,
            vec![
                "spec/rulings/R0003.md: `id: X3` is not a ruling id (R<n>)".to_string(),
                "crates/fatigue.rs:2: `r3_fatigue` names r3, which has no note in spec/rulings/".to_string(),
                "spec/rulings/R0003.md: `cards` names R3, which has no note in spec/rulings/".to_string(),
            ]
        );
        fs::write(
            &note,
            "---\nid: R3\ntitle: Fatigue effect\ncards: \"R3\"\nproven_in:\n  - crates/fatigue.rs\n---\n**Decision.** Nth empty draw deals N damage to your hero\n",
        )
        .unwrap();
        let (restored, _) = problems(&root).unwrap();
        let _ = fs::remove_dir_all(&root);
        assert!(restored.is_empty(), "{restored:?}");
    }

    #[test]
    fn problems_rejects_an_empty_proven_in() {
        let root = passing_tree("jackioh-spec-empty-proven-in");
        let note = root.join("spec").join("rulings").join("R0003.md");
        fs::write(
            &note,
            "---\nid: R3\ntitle: Fatigue effect\ncards: \"R3\"\nproven_in: []\n---\n**Decision.** Nth empty draw deals N damage to your hero\n",
        )
        .unwrap();
        let (found, _) = problems(&root).unwrap();
        assert_eq!(
            found,
            vec!["spec/rulings/R0003.md: R3 lists no `proven_in` file".to_string()]
        );
        fs::write(
            &note,
            "---\nid: R3\ntitle: Fatigue effect\ncards: \"R3\"\nproven_in:\n  - crates/fatigue.rs\n---\n**Decision.** Nth empty draw deals N damage to your hero\n",
        )
        .unwrap();
        let (restored, _) = problems(&root).unwrap();
        let _ = fs::remove_dir_all(&root);
        assert!(restored.is_empty(), "{restored:?}");
    }

    #[test]
    fn problems_rejects_a_missing_proof_file() {
        let root = passing_tree("jackioh-spec-missing-proof");
        let note = root.join("spec").join("rulings").join("R0003.md");
        fs::write(
            &note,
            "---\nid: R3\ntitle: Fatigue effect\ncards: \"R3\"\nproven_in:\n  - crates/missing.rs\n---\n**Decision.** Nth empty draw deals N damage to your hero\n",
        )
        .unwrap();
        let (found, _) = problems(&root).unwrap();
        assert_eq!(
            found,
            vec!["spec/rulings/R0003.md: `proven_in` crates/missing.rs does not exist".to_string()]
        );
        fs::write(
            &note,
            "---\nid: R3\ntitle: Fatigue effect\ncards: \"R3\"\nproven_in:\n  - crates/fatigue.rs\n---\n**Decision.** Nth empty draw deals N damage to your hero\n",
        )
        .unwrap();
        let (restored, _) = problems(&root).unwrap();
        let _ = fs::remove_dir_all(&root);
        assert!(restored.is_empty(), "{restored:?}");
    }

    #[test]
    fn problems_rejects_a_renamed_proving_test() {
        let root = passing_tree("jackioh-spec-renamed-test");
        let proof = root.join("crates").join("fatigue.rs");
        fs::write(&proof, "#[test]\nfn fatigue() {}\n").unwrap();
        let (found, _) = problems(&root).unwrap();
        assert_eq!(
            found,
            vec!["spec/rulings/R0003.md: `proven_in` crates/fatigue.rs has no test that runs named after R3 (a #[test] fn, a fn a test macro lists or a mod holding one, with the token r3; an it/test/describe title with R3 and no .skip, .todo, .fixme or .only; or an SQL `### R3: …` heading)".to_string()]
        );
        fs::write(&proof, "#[test]\nfn r3_fatigue() {}\n").unwrap();
        let (restored, _) = problems(&root).unwrap();
        let _ = fs::remove_dir_all(&root);
        assert!(restored.is_empty(), "{restored:?}");
    }

    #[test]
    fn problems_rejects_a_bare_ignored_proving_test() {
        let root = passing_tree("jackioh-spec-ignored-test");
        let proof = root.join("crates").join("fatigue.rs");
        fs::write(&proof, "#[test]\n#[ignore]\nfn r3_fatigue() {}\n").unwrap();
        let (found, _) = problems(&root).unwrap();
        assert_eq!(
            found,
            vec!["spec/rulings/R0003.md: `proven_in` crates/fatigue.rs has no test that runs named after R3 (a #[test] fn, a fn a test macro lists or a mod holding one, with the token r3; an it/test/describe title with R3 and no .skip, .todo, .fixme or .only; or an SQL `### R3: …` heading)".to_string()]
        );
        fs::write(&proof, "#[test]\nfn r3_fatigue() {}\n").unwrap();
        let (restored, _) = problems(&root).unwrap();
        let _ = fs::remove_dir_all(&root);
        assert!(restored.is_empty(), "{restored:?}");
    }

    #[test]
    fn problems_rejects_a_proof_that_is_not_a_test_file() {
        let root = passing_tree("jackioh-spec-nontest-proof");
        let note = root.join("spec").join("rulings").join("R0003.md");
        fs::write(
            &note,
            "---\nid: R3\ntitle: Fatigue effect\ncards: \"R3\"\nproven_in:\n  - crates/proof.md\n---\n**Decision.** Nth empty draw deals N damage to your hero\n",
        )
        .unwrap();
        fs::write(root.join("crates").join("proof.md"), "# proof\n").unwrap();
        let (found, _) = problems(&root).unwrap();
        assert_eq!(
            found,
            vec!["spec/rulings/R0003.md: `proven_in` crates/proof.md is not a Rust, TypeScript or SQL test file".to_string()]
        );
        fs::remove_file(root.join("crates").join("proof.md")).unwrap();
        fs::write(
            &note,
            "---\nid: R3\ntitle: Fatigue effect\ncards: \"R3\"\nproven_in:\n  - crates/fatigue.rs\n---\n**Decision.** Nth empty draw deals N damage to your hero\n",
        )
        .unwrap();
        let (restored, _) = problems(&root).unwrap();
        let _ = fs::remove_dir_all(&root);
        assert!(restored.is_empty(), "{restored:?}");
    }

    #[test]
    fn problems_rejects_an_orphan_rust_test_name() {
        let root = passing_tree("jackioh-spec-orphan-name");
        let proof = root.join("crates").join("fatigue.rs");
        // Built dynamically: this file is itself what `check` reads (rule 3).
        let bogus = 999_999;
        fs::write(
            &proof,
            format!("#[test]\nfn r3_fatigue() {{}}\n#[test]\nfn r{bogus}_x() {{}}\n"),
        )
        .unwrap();
        let (found, _) = problems(&root).unwrap();
        assert_eq!(
            found,
            vec![format!(
                "crates/fatigue.rs:4: `r{bogus}_x` names r{bogus}, which has no note in spec/rulings/"
            )]
        );
        fs::write(&proof, "#[test]\nfn r3_fatigue() {}\n").unwrap();
        let (restored, _) = problems(&root).unwrap();
        let _ = fs::remove_dir_all(&root);
        assert!(restored.is_empty(), "{restored:?}");
    }

    #[test]
    fn problems_resolves_spec_links_both_ways() {
        let root = passing_tree("jackioh-spec-links");
        let overview = root.join("spec").join("01-overview.md");
        // The unknown id is built dynamically: this file is itself what `check` reads (rule 3).
        let bogus = 999_999;
        fs::write(
            &overview,
            format!(
                "## 1. Overview\n\nGood: [[R3]] and [[§1]] and [[CARDS#Pools]].\nBad: [[R{bogus}]] and [[§99.9]] and [[no-such-note]] and [[CARDS#Nothing]].\n"
            ),
        )
        .unwrap();
        let (found, _) = problems(&root).unwrap();
        assert_eq!(
            found,
            vec![
                format!("spec/01-overview.md:4: [[R{bogus}]] resolves to no note or section"),
                "spec/01-overview.md:4: [[§99.9]] resolves to no note or section".to_string(),
                "spec/01-overview.md:4: [[no-such-note]] resolves to no note or section".to_string(),
                "spec/01-overview.md:4: [[CARDS#Nothing]] resolves to no note or section".to_string(),
            ]
        );
        fs::write(
            &overview,
            "## 1. Overview\n\nGood: [[R3]] and [[§1]] and [[CARDS#Pools]].\n",
        )
        .unwrap();
        let (restored, _) = problems(&root).unwrap();
        let _ = fs::remove_dir_all(&root);
        assert!(restored.is_empty(), "{restored:?}");
    }

    #[test]
    fn problems_refuses_an_unresolved_marker_in_code() {
        let root = passing_tree("jackioh-spec-unresolved-marker");
        let stale = root.join("crates").join("stale.rs");
        // Built from UNRESOLVED_MARKERS: this file is itself what `check` reads (rule 7).
        let marker = UNRESOLVED_MARKERS[0];
        fs::write(&stale, format!("// {marker} for §11\n")).unwrap();
        let (found, _) = problems(&root).unwrap();
        assert_eq!(
            found,
            vec![format!(
                "crates/stale.rs:1: `{marker}` says a ruling is still to be written: cite its note in spec/rulings/, or write one (CLAUDE.md rule 3)"
            )]
        );
        fs::remove_file(&stale).unwrap();
        let (restored, _) = problems(&root).unwrap();
        let _ = fs::remove_dir_all(&root);
        assert!(restored.is_empty(), "{restored:?}");
    }

    #[test]
    fn problems_reads_dashboard_citations() {
        let root = passing_tree("jackioh-spec-dashboard");
        let stale = root.join("apps").join("admin").join("src").join("stale.ts");
        // Built dynamically: this file is itself what `check` reads (rule 3).
        let bogus = 999_999;
        fs::write(&stale, format!("// R{bogus} bogus\n")).unwrap();
        let (found, _) = problems(&root).unwrap();
        assert_eq!(
            found,
            vec![format!(
                "apps/admin/src/stale.ts:1: R{bogus} has no note in spec/rulings/"
            )]
        );
        fs::write(&stale, "// R3 ok\n").unwrap();
        let (restored, _) = problems(&root).unwrap();
        let _ = fs::remove_dir_all(&root);
        assert!(restored.is_empty(), "{restored:?}");
    }

    #[test]
    fn reads_ruling_tokens_from_rust_item_names() {
        let src = "#[test]\nfn r90_r81_no_legal_target() {}\nmod r195_glow {\n    fn plain() {}\n}\n// fn r999_commented() {}\nfn arr195_not() {}\nlet s = \"fn r998_in_a_string\";\n";
        let names: Vec<String> = rust_item_names(src).into_iter().map(|item| item.name).collect();
        assert_eq!(
            names,
            vec!["r90_r81_no_legal_target", "r195_glow", "plain", "arr195_not"]
        );
        assert_eq!(name_tokens("r90_r81_no_legal_target"), vec![90, 81]);
        assert_eq!(name_tokens("arr195_not"), Vec::<u64>::new());
        assert_eq!(name_tokens("glows_r195"), vec![195]);
        // A `mod` holding only a plain `fn` is no proof (#1718).
        assert!(!proves("x.rs", src, 195).unwrap());
        assert!(proves("x.rs", src, 90).unwrap());
        assert!(proves("x.rs", src, 81).unwrap());
        assert!(!proves("x.rs", src, 999).unwrap());
        assert!(!proves("x.rs", src, 998).unwrap());
    }

    #[test]
    fn keeps_line_numbers_through_comments() {
        let src = "/* a\nblock */\nfn r7_x() {}\n";
        assert_eq!(
            rust_item_names(src),
            vec![RustItem {
                line: 3,
                name: "r7_x".to_string(),
                runs: false
            }]
        );
        let lifetimes = "fn r8_y<'a>(x: &'a str) -> char { '\"' }\nfn r9_z() {}\n";
        let names: Vec<String> = rust_item_names(lifetimes)
            .into_iter()
            .map(|item| item.name)
            .collect();
        assert_eq!(names, vec!["r8_y", "r9_z"]);
        let attributed = "#[tokio::test(\n    flavor = \"multi_thread\"\n)]\nasync fn r8_y() {}\n";
        assert_eq!(
            rust_item_names(attributed),
            vec![RustItem {
                line: 4,
                name: "r8_y".to_string(),
                runs: true
            }]
        );
    }

    #[test]
    fn credits_only_a_rust_test_that_runs() {
        let src = "fn r58_helper() {}\n#[test]\n#[ignore = \"daily: a sweep\"]\nfn r90_daily() {}\n#[test]\n#[ignore]\nfn r81_bare_ignore() {}\n#[ignore = \"slow\"]\n#[test]\nfn r112_slow() {}\n#[tokio::test(flavor = \"multi_thread\")]\npub async fn r143_async() {}\n#[cfg(test)]\nmod r195_tests {\n    #[test]\n    fn plain() {}\n}\nmod r191_helpers {\n    fn plain() {}\n}\n";
        let items: Vec<(String, bool)> = rust_item_names(src)
            .into_iter()
            .map(|item| (item.name, item.runs))
            .collect();
        let expected = [
            ("r58_helper", false),
            ("r90_daily", true),
            ("r81_bare_ignore", false),
            ("r112_slow", false),
            ("r143_async", true),
            ("r195_tests", true),
            ("plain", true),
            ("r191_helpers", false),
            ("plain", false),
        ];
        assert_eq!(
            items,
            expected
                .iter()
                .map(|(name, runs)| (name.to_string(), *runs))
                .collect::<Vec<_>>()
        );
        for number in [90, 143, 195] {
            assert!(proves("x.rs", src, number).unwrap(), "{number}");
        }
        for number in [58, 81, 112, 191] {
            assert!(!proves("x.rs", src, number).unwrap(), "{number}");
        }
    }

    #[test]
    fn credits_the_cases_a_test_macro_lists() {
        let src = "macro_rules! both_stores {\n    ($($case:ident),+) => {\n        mod memory {\n            $(\n                #[tokio::test]\n                async fn $case() {}\n            )+\n        }\n    };\n}\nmacro_rules! helpers {\n    ($($case:ident),+) => { $(fn $case() {})+ };\n}\nmod decks {\n    async fn r256_case(harness: &Harness) {}\n    async fn r250_case(harness: &Harness) {}\n    both_stores!(r256_case);\n    helpers!(r250_case);\n}\n";
        let items: Vec<(String, bool)> = rust_item_names(src)
            .into_iter()
            .map(|item| (item.name, item.runs))
            .collect();
        let expected = [
            ("memory", false),
            ("decks", true),
            ("r256_case", true),
            ("r250_case", false),
        ];
        assert_eq!(
            items,
            expected
                .iter()
                .map(|(name, runs)| (name.to_string(), *runs))
                .collect::<Vec<_>>()
        );
        assert!(proves("x.rs", src, 256).unwrap());
        assert!(!proves("x.rs", src, 250).unwrap());
    }

    #[test]
    fn reads_typescript_test_titles() {
        let src = "describe(\"R143 — the optional seed\", () => {\n  it(\"plays (R112)\", () => {});\n  it.skip('R5 skipped', () => {});\n  test(`R191 B5 ${row.name}`, () => {});\n  submit(\"R7 not a test\");\n});\n";
        assert_eq!(
            ts_test_titles(src, false),
            vec!["R143 — the optional seed", "plays (R112)", "R191 B5 ${row.name}"]
        );
        assert!(proves("a.test.ts", src, 112).unwrap());
        assert!(proves("a.test.tsx", src, 191).unwrap());
        assert!(!proves("a.test.ts", src, 5).unwrap());
        assert!(!proves("a.test.ts", src, 7).unwrap());
        assert!(!proves("a.test.ts", src, 11).unwrap());
    }

    #[test]
    fn refuses_a_typescript_title_that_does_not_run() {
        // Only ids with a note here: this file is itself in what `check` reads (rule 3).
        let src = "describe.skip(\"R143 group (a paren: ')')\", () => {\n  // a stray ) in a comment\n  it(\"R112 inside a skipped group\", () => {});\n});\nit.todo(\"R191 later\");\ntest.only(\"R195 focused\", () => {});\ntest.fixme(\"R58 broken\", () => {});\nit.concurrent(\"R7 runs\", () => {});\ndescribe(\"R1 after\", () => {});\n";
        assert_eq!(ts_test_titles(src, false), vec!["R7 runs", "R1 after"]);
        for number in [143, 112, 191, 195, 58] {
            assert!(!proves("a.test.ts", src, number).unwrap(), "{number}");
        }
        for number in [7, 1] {
            assert!(proves("a.test.ts", src, number).unwrap(), "{number}");
        }
    }

    #[test]
    fn refuses_a_typescript_proof_in_comments_and_strings() {
        // Only ids with a note here: this file is itself in what `check` reads (rule 3).
        let dead = [
            "// it(\"R1 line commented\", () => {});\n",
            "/* it(\"R1 block commented\", () => {}); */",
            "/*\nit(\"R1 block commented\", () => {});\n*/\n",
            "export const todo = 'write it(\"R1 one day\") someday';\n",
            "export const todo = \"write it('R1 one day') someday\";\n",
            "export const todo = `write it(\"R1 one day\") someday`;\n",
            // A title inside a regex literal is no test either, though the regex may hold
            // quotes and comment sequences of its own.
            "const re = /it\\(\"R1 dead\"\\)/;\n",
            "const re = /\\bSet a hero's health\\b/i; // it(\"R1 dead\", () => {});\n",
        ];
        for src in dead {
            assert!(ts_test_titles(src, false).is_empty(), "{src}");
            assert!(!proves("a.test.ts", src, 1).unwrap(), "{src}");
        }
        // A comment ends at its line, and neither division, a regex holding an apostrophe nor
        // a template hole hides the live test after it.
        let live = [
            "// a note\nit(\"R1 live\", () => {});\n",
            "const half = n / 2;\nit(\"R1 live\", () => {});\n",
            "const re = /hero's \\b/;\nit(\"R1 live\", () => {});\n",
            "const re = /\\//;\nit(\"R1 live\", () => {});\n",
            "it(`R1 live ${label}`, () => {});\n",
        ];
        for src in live {
            assert!(!ts_test_titles(src, false).is_empty(), "{src}");
            assert!(proves("a.test.ts", src, 1).unwrap(), "{src}");
        }
        // In a TSX file the text of an element holds no test, though it holds quotes: an
        // apostrophe, a slur of attributes, holes and nested elements among them.
        let dead_tsx = "<p>Max is taken, so you'd be <b>fine</b></p>;\n// it(\"R1 dead\", () => {});\n";
        assert!(ts_test_titles(dead_tsx, true).is_empty());
        assert!(!proves("a.test.tsx", dead_tsx, 1).unwrap());
        let live_tsx = "const el = <p>Max is taken, so you'd be <Username name=\"Max\" /></p>;\nit(\"R1 live\", () => {});\n";
        assert_eq!(ts_test_titles(live_tsx, true), vec!["R1 live"]);
        assert!(proves("a.test.tsx", live_tsx, 1).unwrap());
    }

    #[test]
    fn refuses_an_sql_heading_that_is_commented_out() {
        // Only ids with a note here: this file is itself in what `check` reads (rule 3).
        for src in [
            "-- \\echo '### R1: the fixture ###'\n",
            "  -- \\echo '### R1: the fixture ###'\n",
        ] {
            assert!(!proves("x.sql", src, 1).unwrap(), "{src}");
        }
        let live = "\\echo '### R1: the fixture ###'\n";
        assert!(proves("x.sql", live, 1).unwrap());
    }

    #[test]
    fn credits_an_sql_proof_only_from_a_heading() {
        let src = "-- R107, R108 and R109 are not proved here\n\\echo '### R104: the alphabet ###'\n\\echo '=== CHECK 15 (R105): stale version ==='\n\\echo '### R110: reusable (R142) ###'\n\\echo '-- R109 prose'\n";
        assert!(proves("x.sql", src, 104).unwrap());
        assert!(proves("x.sql", src, 105).unwrap());
        assert!(proves("x.sql", src, 142).unwrap());
        assert!(!proves("x.sql", src, 107).unwrap());
        assert!(!proves("x.sql", src, 109).unwrap());
        assert!(!proves("x.sql", src, 10).unwrap());
    }

    #[test]
    fn refuses_a_proof_that_is_not_a_test_file() {
        assert!(proves("notes.md", "R1", 1).is_err());
    }

    #[test]
    fn finds_links_outside_code() {
        let text = "See [[R113]] and [[§10.3]], `[[R1]]` is code.\n```\n[[R2]]\n```\n[[INDEX|the index]] [[11-rulings#provenance]]\n";
        let targets: Vec<String> = wiki_links(text)
            .into_iter()
            .map(|(_, _, target)| target)
            .collect();
        assert_eq!(targets, vec!["R113", "§10.3", "INDEX", "11-rulings"]);
        assert_eq!(wiki_links(text)[2].0, 5);
    }

    #[test]
    fn reads_section_ids_from_headings() {
        let text = "## 10. Engine implementation guide\n\n### 10.3 Events and triggers\n### 10.10 Client rendering\n## Not a section\n#### 10.3.1 too deep\n";
        assert_eq!(section_ids(text), vec!["10", "10.3", "10.10"]);
    }

    #[test]
    fn renders_the_index_in_id_order() {
        let notes = vec![
            parse_note(
                "spec/rulings/R0010.md".into(),
                "R0010".into(),
                "---\nid: R10\ntitle: a | b\ncards: \"#7 | #8\"\nproven_in: []\n---\n",
            )
            .unwrap(),
            parse_note(
                "spec/rulings/R0002.md".into(),
                "R0002".into(),
                "---\nid: R2\ntitle: Two\nproven_in:\n  - x.rs\n  - y.ts\n---\n",
            )
            .unwrap(),
        ];
        let out = render_index(&notes).unwrap();
        assert!(out.starts_with(INDEX_HEADER));
        assert_eq!(
            &out[INDEX_HEADER.len()..],
            "| R2 | Two | [R0002](rulings/R0002.md) |  |\n| R10 | a \\| b | [R0010](rulings/R0010.md) | #7 \\| #8 |\n"
        );
    }
}
