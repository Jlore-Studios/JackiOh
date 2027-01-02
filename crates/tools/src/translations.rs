//! `cargo jackioh translations [--lang <tag>] [--out <file>] [--prune]` (R9599000): the cards and sentences
//! each language lacks or has out of date. It fails only on a file it cannot read or write.

use std::collections::BTreeSet;
use std::fs;
use std::io::{ErrorKind, Write as _};
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, bail, ensure};
use indexmap::{IndexMap, IndexSet};
use jackioh_cards::CATALOG;
use jackioh_engine::{CardDef, CardDefs};
use jackioh_shared::face::chinese::is_glitch;
use jackioh_shared::face::data::{
    CHINESE_CARDS, CHINESE_GLOSSARY, GLOSSARY, LONG_TEXTS, SHORT_FORMS, ShortForm, ZH_CN, find,
};
use jackioh_shared::face::{ALL_TRIBES, stamped_sentences};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::languages::{
    Age, Entry, FACES, FOLDER, Source, TERM_GROUPS, TERM_TEMPLATES, chinese_terms, parse, render, stamped,
    unknown_cards, unknown_terms,
};
use crate::patches::repo_root;

/// From the repository root. Only the command reads it: no test does.
const INTERFACE: &str = "apps/web/src/i18n";

/// Where a sentence a card face says is written (R9599000): one with no entry in `ZH_CN` is no leftover.
const SENTENCE_SOURCES: [&str; 3] = [
    concat!(env!("CARGO_MANIFEST_DIR"), "/../engine/src"),
    concat!(env!("CARGO_MANIFEST_DIR"), "/../cards/src"),
    concat!(env!("CARGO_MANIFEST_DIR"), "/../shared/src"),
];

const CHINESE: &str = "zh-CN";

/// Every reader's language but English.
const LANGUAGES: [&str; 14] = [
    CHINESE, "es", "pt-BR", "id", "zh-TW", "ja", "ko", "th", "vi", "tr", "fr", "de", "it", "ru",
];

#[derive(clap::Args)]
pub struct Args {
    /// One language, by tag, with every missing entry listed.
    #[arg(long, value_parser = language)]
    lang: Option<String>,
    /// Writes `--lang`'s missing and outdated entries to this file, the English beside each.
    #[arg(long, requires = "lang")]
    out: Option<PathBuf>,
    /// Removes the entries of cards, terms and sentences there are no more (Chinese's files are left alone).
    #[arg(long)]
    prune: bool,
}

fn language(tag: &str) -> Result<String, String> {
    if LANGUAGES.contains(&tag) {
        Ok(tag.to_string())
    } else {
        Err(format!("one of {}", LANGUAGES.join(", ")))
    }
}

/// An interface sentence's words, plural forms in their order.
#[derive(Deserialize, Serialize, Clone)]
#[serde(untagged)]
enum Said {
    One(String),
    Forms(IndexMap<String, String>),
}

type Interface = IndexMap<String, Said>;

/// What one language has.
#[derive(Default)]
struct Has {
    source: Source,
    interface: Interface,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Card,
    Term,
    Sentence,
    Interface,
}

#[derive(Debug)]
struct Item {
    kind: Kind,
    /// A card's id, a term as `group.id`, or a sentence's English.
    key: String,
    /// The English's.
    words: usize,
}

#[derive(Debug, Default)]
struct Report {
    missing: Vec<Item>,
    outdated: Vec<Item>,
    leftover: Vec<Item>,
}

impl Report {
    fn has(&self, kind: Kind, key: &str) -> bool {
        self.leftover
            .iter()
            .any(|item| item.kind == kind && item.key == key)
    }
}

fn words(text: &str) -> usize {
    text.split_whitespace().count()
}

fn blank(word: Option<&String>) -> bool {
    word.is_none_or(String::is_empty)
}

fn outdated(entry: &Entry, card: &CardDef) -> bool {
    match entry.age(card) {
        Age::Current => false,
        Age::Reworded => entry.has_a_face() || !entry.previews.is_empty(),
        Age::Renamed => true,
    }
}

fn lacks_words(entry: &Entry, card: &CardDef) -> bool {
    blank(entry.name.as_ref())
        || FACES
            .iter()
            .any(|&face| !card.face(face).text.is_empty() && blank(entry.face(face)))
}

/// The sentences a face or the game log says that every language owes: Chinese's and the glossary's rules.
fn required_sentences() -> IndexSet<&'static str> {
    ZH_CN
        .iter()
        .map(|(english, _)| *english)
        .chain(GLOSSARY.iter().map(|row| row.rule))
        .filter(|english| !english.is_empty())
        .collect()
}

/// Those a language may hold and is never asked for: the written short forms, long and stamped texts.
fn optional_sentences() -> BTreeSet<String> {
    let short = SHORT_FORMS
        .iter()
        .flat_map(|(_, (base, radiant))| [base, radiant])
        .filter_map(|form| match form {
            Some(ShortForm::Written { en, .. }) => Some(*en),
            _ => None,
        });
    let long = LONG_TEXTS
        .iter()
        .flat_map(|(_, (base, radiant))| [Some(base.en), radiant.map(|words| words.en)])
        .flatten();
    short
        .chain(long)
        .map(str::to_string)
        .chain(stamped_sentences())
        .collect()
}

fn rust_text(folder: &Path, out: &mut String) -> Result<()> {
    for entry in fs::read_dir(folder).with_context(|| folder.display().to_string())? {
        let path = entry?.path();
        if path.is_dir() {
            rust_text(&path, out)?;
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            let text = fs::read_to_string(&path).with_context(|| path.display().to_string())?;
            // A literal continued with `\` reads as one.
            for (at, part) in text.split("\\\n").enumerate() {
                out.push_str(if at == 0 { part } else { part.trim_start() });
            }
        }
    }
    Ok(())
}

fn sentence_sources() -> Result<String> {
    let mut out = String::new();
    for folder in SENTENCE_SOURCES {
        rust_text(Path::new(folder), &mut out)?;
    }
    Ok(out)
}

fn term_english(group: &str, id: &str) -> String {
    let label = GLOSSARY.iter().find(|row| group == "glossary" && row.id == id);
    label.map_or(id, |row| row.label).to_string()
}

fn own_term<'a>(source: &'a Source, group: &str, id: &str) -> Option<&'a str> {
    source
        .terms
        .get(group)?
        .get(id)?
        .as_str()
        .filter(|own| !own.is_empty())
}

/// Every term, as `(key, English, the language's)`.
fn terms(source: &Source, chinese: bool) -> Vec<(String, String, Option<&str>)> {
    let table = chinese_terms();
    let mut out = Vec::new();
    for group in TERM_GROUPS {
        for id in table[group].as_object().into_iter().flat_map(Map::keys) {
            let english = term_english(group, id);
            out.push((format!("{group}.{id}"), english, own_term(source, group, id)));
        }
    }
    let plain = |name: &str| {
        source
            .terms
            .get(name)
            .and_then(Value::as_str)
            .filter(|own| !own.is_empty())
    };
    out.push((
        "allTribes".to_string(),
        ALL_TRIBES.to_string(),
        plain("allTribes"),
    ));
    // Chinese puts its templates together in code.
    for (name, _, english) in TERM_TEMPLATES.iter().filter(|_| !chinese) {
        out.push(((*name).to_string(), (*english).to_string(), plain(name)));
    }
    out
}

fn card_words(card: &CardDef) -> usize {
    words(&card.name)
        + FACES
            .iter()
            .map(|&face| words(&card.face(face).text))
            .sum::<usize>()
}

/// `interface_keys` are the interface's sentences there are, `sources` the Rust that says card sentences.
fn report(
    catalog: &CardDefs,
    has: &Has,
    chinese: bool,
    interface_keys: &IndexSet<String>,
    sources: &str,
) -> Report {
    let mut out = Report::default();
    let item = |kind, key: &str, words| Item {
        kind,
        key: key.to_string(),
        words,
    };
    for (id, card) in catalog.iter().filter(|(id, _)| !is_glitch(id)) {
        match has.source.cards.get(id) {
            Some(entry) if outdated(entry, card) => {
                out.outdated.push(item(Kind::Card, id, card_words(card)));
            }
            Some(entry) if !lacks_words(entry, card) => {}
            _ => out.missing.push(item(Kind::Card, id, card_words(card))),
        }
    }
    for id in unknown_cards(&has.source, catalog) {
        out.leftover.push(item(Kind::Card, id, 0));
    }

    for (key, english, own) in terms(&has.source, chinese) {
        if own.is_none() {
            out.missing.push(item(Kind::Term, &key, words(&english)));
        }
    }
    for (group, id) in unknown_terms(&has.source) {
        out.leftover.push(item(Kind::Term, &format!("{group}.{id}"), 0));
    }

    let required = required_sentences();
    for english in &required {
        if blank(has.source.sentences.get(*english)) {
            out.missing.push(item(Kind::Sentence, english, words(english)));
        }
    }
    let optional = optional_sentences();
    for english in has.source.sentences.keys() {
        let said = required.contains(english.as_str())
            || optional.contains(english)
            || sources.contains(&format!("{english:?}"));
        if !said {
            out.leftover.push(item(Kind::Sentence, english, 0));
        }
    }

    for english in interface_keys {
        if !has.interface.contains_key(english) {
            out.missing.push(item(Kind::Interface, english, words(english)));
        }
    }
    for english in has.interface.keys() {
        if !interface_keys.contains(english) {
            out.leftover.push(item(Kind::Interface, english, 0));
        }
    }
    out
}

fn shown(catalog: &CardDefs, item: &Item) -> String {
    let key = &item.key;
    match item.kind {
        Kind::Card => match catalog.get(key) {
            Some(card) => format!("card {key} {:?}", card.name),
            None => format!("card {key}"),
        },
        Kind::Term => format!("term {key}"),
        Kind::Sentence => format!("sentence {key:?}"),
        Kind::Interface => format!("interface sentence {key:?}"),
    }
}

fn total(items: &[Item]) -> usize {
    items.iter().map(|item| item.words).sum()
}

/// A language's counts, then a line each for what is outdated and left over, and with `all` what is missing.
fn listing(catalog: &CardDefs, tag: &str, report: &Report, started: bool, all: bool) -> String {
    let Report {
        missing,
        outdated,
        leftover,
    } = report;
    let file = if started { "" } else { "no file yet; " };
    if missing.is_empty() && outdated.is_empty() && leftover.is_empty() {
        return format!("{tag}: nothing missing or outdated\n");
    }
    let count = |kind| missing.iter().filter(|item| item.kind == kind).count();
    let mut out = format!(
        "{tag}: {file}{} missing ({} cards, {} terms, {} card sentences, {} interface sentences; {} words), {} outdated ({} words), {} leftover\n",
        missing.len(),
        count(Kind::Card),
        count(Kind::Term),
        count(Kind::Sentence),
        count(Kind::Interface),
        total(missing),
        outdated.len(),
        total(outdated),
        leftover.len(),
    );
    let mut lines = |label: &str, items: &[Item]| {
        for item in items {
            out.push_str(&format!("  {label} {}\n", shown(catalog, item)));
        }
    };
    lines("outdated", outdated);
    lines("leftover", leftover);
    if all {
        lines("missing", missing);
    }
    out
}

/// A JSON string is a YAML one.
fn quoted(text: &str) -> String {
    Value::from(text).to_string()
}

fn comment(out: &mut String, indent: &str, label: &str, english: &str) {
    for (at, line) in english.split('\n').enumerate() {
        let lead = if at == 0 {
            label.to_string()
        } else {
            " ".repeat(label.len())
        };
        out.push_str(&format!("{indent}# {lead}{line}\n"));
    }
}

fn work_terms(out: &mut String, items: &[&Item], source: &Source, chinese: bool) {
    let english: IndexMap<String, String> = terms(source, chinese)
        .into_iter()
        .map(|(key, english, _)| (key, english))
        .collect();
    let mut group = "";
    out.push_str("terms:\n");
    for item in items {
        let (of, id) = item.key.split_once('.').unwrap_or(("", &item.key));
        if of != group && !of.is_empty() {
            out.push_str(&format!("  {of}:\n"));
        }
        group = of;
        let indent = if of.is_empty() { "  " } else { "    " };
        comment(out, indent, "", &english[&item.key]);
        out.push_str(&format!("{indent}{}: \"\"\n", quoted(id)));
    }
}

fn work_card(out: &mut String, id: &str, card: &CardDef, entry: Option<&Entry>, old: bool) {
    out.push_str(&format!("  {id}:\n"));
    if old {
        out.push_str("    # outdated: the English here is the card as it reads now\n");
    }
    let empty = Entry::default();
    let entry = entry.unwrap_or(&empty);
    comment(out, "    ", "name: ", &card.name);
    out.push_str(&format!(
        "    name: {}\n",
        quoted(entry.name.as_deref().unwrap_or(""))
    ));
    for (face, label) in FACES.iter().zip(["base", "radiant"]) {
        let english = &card.face(*face).text;
        if !english.is_empty() {
            comment(out, "    ", &format!("{label}: "), english);
            let own = entry.face(*face).map_or("", String::as_str);
            out.push_str(&format!("    {label}: {}\n", quoted(own)));
        }
    }
    let previews = find(CHINESE_CARDS, id).map_or(&[][..], |row| row.previews);
    if !previews.is_empty() {
        out.push_str("    previews:\n");
        for (english, _) in previews {
            let own = entry.previews.get(*english).map_or("", String::as_str);
            out.push_str(&format!("      {}: {}\n", quoted(english), quoted(own)));
        }
    }
}

/// The work file: what is missing or outdated, in the shapes of the language's two files.
fn work(catalog: &CardDefs, tag: &str, report: &Report, has: &Has) -> String {
    let mut out = format!(
        "# {tag}: every missing and outdated entry. Fill in each value and move it into crates/cards/languages/{tag}.yaml\n# (`interface` into apps/web/src/i18n/{tag}.json), with no `from`: the export writes it (R9599000).\n"
    );
    let items = || report.outdated.iter().chain(&report.missing);
    let of = |kind| items().filter(move |item| item.kind == kind).collect::<Vec<_>>();
    let terms = of(Kind::Term);
    if !terms.is_empty() {
        work_terms(&mut out, &terms, &has.source, tag == CHINESE);
    }
    let sentences = of(Kind::Sentence);
    if !sentences.is_empty() {
        out.push_str("sentences:\n");
        for item in sentences {
            out.push_str(&format!("  {}: \"\"\n", quoted(&item.key)));
        }
    }
    let cards = of(Kind::Card);
    if !cards.is_empty() {
        out.push_str("cards:\n");
        for item in cards {
            let old = report.outdated.iter().any(|other| other.key == item.key);
            if let Some(card) = catalog.get(&item.key) {
                work_card(&mut out, &item.key, card, has.source.cards.get(&item.key), old);
            }
        }
    }
    let interface = of(Kind::Interface);
    if !interface.is_empty() {
        out.push_str("interface:\n");
        for item in interface {
            out.push_str(&format!("  {}: \"\"\n", quoted(&item.key)));
        }
    }
    out
}

/// The key a line of YAML opens, quoted or plain.
fn key_of(line: &str) -> Option<String> {
    let text = line.trim_start();
    let quote = text.chars().next().filter(|c| matches!(c, '"' | '\''));
    let Some(quote) = quote else {
        let end = text.find(": ").or_else(|| text.strip_suffix(':').map(str::len))?;
        return Some(text[..end].to_string());
    };
    let mut chars = text.char_indices().skip(1).peekable();
    while let Some((at, c)) = chars.next() {
        if c == '\\' && quote == '"' {
            chars.next();
        } else if c == quote {
            // `''` is a quote inside single quotes.
            if quote == '\'' && chars.next_if(|(_, next)| *next == '\'').is_some() {
                continue;
            }
            return yaml_serde::from_str(&text[..=at]).ok();
        }
    }
    None
}

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

fn is_content(line: &str) -> bool {
    !line.trim().is_empty() && !line.trim_start().starts_with('#')
}

/// `yaml` without the leftovers' lines, comments and the rest as they were. An error if that is not exactly
/// the source less its leftovers.
fn pruned(tag: &str, yaml: &str, source: &Source, report: &Report) -> Result<String> {
    let mut lines: Vec<&str> = Vec::new();
    let mut held: Vec<&str> = Vec::new();
    let (mut section, mut group) = (String::new(), String::new());
    let mut skipping = None;
    for line in yaml.lines() {
        if let Some(at) = skipping {
            // A blank line is the entry's only if more of the entry follows it.
            if line.trim().is_empty() {
                held.push(line);
                continue;
            }
            if indent_of(line) > at {
                held.clear();
                continue;
            }
            skipping = None;
            lines.append(&mut held);
        }
        if is_content(line) {
            let indent = indent_of(line);
            let key = key_of(line).unwrap_or_default();
            if indent == 0 {
                section = key.clone();
            } else if indent == 2 {
                group = key.clone();
            }
            let gone = match (section.as_str(), indent) {
                ("cards", 2) => report.has(Kind::Card, &key),
                ("sentences", 2) => report.has(Kind::Sentence, &key),
                ("terms", 4) => report.has(Kind::Term, &format!("{group}.{key}")),
                _ => false,
            };
            if gone {
                skipping = Some(indent);
                continue;
            }
        }
        lines.push(line);
    }
    lines.append(&mut held);

    // A map left with no entry is `{}`, not null.
    let mut out = String::new();
    let mut section = "";
    for (at, line) in lines.iter().enumerate() {
        let indent = indent_of(line);
        if is_content(line) && indent == 0 {
            section = line.trim_end();
        }
        out.push_str(line);
        let header =
            is_content(line) && line.ends_with(':') && (indent == 0 || (indent == 2 && section == "terms:"));
        let childless = lines[at + 1..]
            .iter()
            .find(|next| is_content(next))
            .is_none_or(|next| indent_of(next) <= indent);
        if header && childless {
            out.push_str(" {}");
        }
        out.push('\n');
    }

    let mut wanted = source.clone();
    wanted.cards.retain(|id, _| !report.has(Kind::Card, id));
    wanted
        .sentences
        .retain(|english, _| !report.has(Kind::Sentence, english));
    for (group, terms) in &mut wanted.terms {
        if let Value::Object(terms) = terms {
            terms.retain(|id, _| !report.has(Kind::Term, &format!("{group}.{id}")));
        }
    }
    let got = parse(tag, &out).map_err(anyhow::Error::msg);
    ensure!(
        got.is_ok_and(|got| got == wanted),
        "{tag}.yaml: removing the leftovers' lines would change more than them; remove them by hand"
    );
    Ok(out)
}

fn read(path: &Path) -> Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => bail!("{}: {error}", path.display()),
    }
}

fn write(path: &Path, text: &str) -> Result<()> {
    fs::write(path, text).with_context(|| path.display().to_string())
}

fn interface_path(root: &Path, tag: &str) -> PathBuf {
    root.join(INTERFACE).join(format!("{tag}.json"))
}

fn interface_of(root: &Path, tag: &str) -> Result<Option<Interface>> {
    let path = interface_path(root, tag);
    let Some(text) = read(&path)? else {
        return Ok(None);
    };
    serde_json::from_str(&text)
        .map(Some)
        .with_context(|| path.display().to_string())
}

/// Simplified Chinese's tables as compiled in, in the shape of a language's file. It has no `from`.
fn chinese_source() -> Source {
    let table = chinese_terms();
    let mut source = Source::default();
    for group in TERM_GROUPS {
        let terms: Map<String, Value> = table[group]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(id, own)| (id.clone(), own.get("label").unwrap_or(own).clone()))
            .collect();
        source.terms.insert(group.to_string(), Value::Object(terms));
    }
    source
        .terms
        .insert("allTribes".to_string(), table["allTribes"].clone());
    let rules = GLOSSARY
        .iter()
        .filter_map(|row| Some((row.rule, find(CHINESE_GLOSSARY, row.id)?.1)));
    source.sentences = ZH_CN
        .iter()
        .copied()
        .chain(rules)
        .map(|(english, own)| (english.to_string(), own.to_string()))
        .collect();
    source.cards = CHINESE_CARDS
        .iter()
        .map(|(id, row)| {
            let entry = Entry {
                from: None,
                name: Some(row.name.to_string()),
                base: Some(row.base.to_string()),
                radiant: Some(row.radiant.to_string()),
                previews: row
                    .previews
                    .iter()
                    .map(|(english, own)| ((*english).to_string(), (*own).to_string()))
                    .collect(),
            };
            ((*id).to_string(), entry)
        })
        .collect();
    source
}

/// `<tag>.json` of the interface without its leftovers, in its order.
fn pruned_interface(interface: &Interface, report: &Report) -> Result<String> {
    let mut kept = interface.clone();
    kept.retain(|english, _| !report.has(Kind::Interface, english));
    Ok(format!("{}\n", serde_json::to_string_pretty(&kept)?))
}

/// Removes a language's leftovers from its YAML, the JSON made from it and its interface sentences.
fn prune(root: &Path, tag: &str, has: &Has, report: &Report) -> Result<()> {
    if report.leftover.iter().any(|item| item.kind != Kind::Interface) {
        let path = Path::new(FOLDER).join(format!("{tag}.yaml"));
        let yaml = read(&path)?.unwrap_or_default();
        let text = pruned(tag, &yaml, &has.source, report)?;
        let source = parse(tag, &text).map_err(anyhow::Error::msg)?;
        write(&path, &stamped(&text, &source, &CATALOG))?;
        write(&path.with_extension("json"), &render(tag, &source, &CATALOG))?;
    }
    if report.leftover.iter().any(|item| item.kind == Kind::Interface) {
        let path = interface_path(root, tag);
        write(&path, &pruned_interface(&has.interface, report)?)?;
    }
    Ok(())
}

/// Prints, where a reader that stopped early (`| head`) is no failure.
fn say(text: &str) -> Result<()> {
    match std::io::stdout().write_all(text.as_bytes()) {
        Err(error) if error.kind() != ErrorKind::BrokenPipe => Err(error.into()),
        _ => Ok(()),
    }
}

pub fn run(args: Args) -> Result<()> {
    let root = repo_root();
    let interface_keys: IndexSet<String> = interface_of(&root, CHINESE)?
        .context("zh-CN.json lists the interface's sentences")?
        .into_keys()
        .collect();
    let sources = sentence_sources()?;
    let one = args.lang.as_deref();
    for tag in LANGUAGES
        .into_iter()
        .filter(|tag| one.is_none_or(|one| one == *tag))
    {
        let chinese = tag == CHINESE;
        let yaml = read(&Path::new(FOLDER).join(format!("{tag}.yaml")))?;
        let interface = interface_of(&root, tag)?;
        let started = chinese || yaml.is_some() || interface.is_some();
        let source = match yaml {
            _ if chinese => chinese_source(),
            Some(yaml) => parse(tag, &yaml).map_err(anyhow::Error::msg)?,
            None => Source::default(),
        };
        let has = Has {
            source,
            interface: interface.unwrap_or_default(),
        };
        let found = report(&CATALOG, &has, chinese, &interface_keys, &sources);
        if let Some(out) = &args.out {
            write(out, &work(&CATALOG, tag, &found, &has))?;
        }
        if args.prune && !chinese {
            prune(&root, tag, &has, &found)?;
        }
        say(&listing(&CATALOG, tag, &found, started, one.is_some()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use jackioh_shared::face::{FaceAnswer, FaceCall, Language, apply_in};
    use serde_json::json;

    use super::*;

    const ENTRY: &str =
        "cards:\n  core-001:\n    name: D grande\n    base: \"Uno.\"\n    radiant: \"Dos.\"\n";

    /// Cards of the catalog with words of the test's own, so no patch changes what a test reads.
    fn catalog(cards: &[(&str, &str, &str, &str)]) -> CardDefs {
        cards
            .iter()
            .map(|&(id, name, base, radiant)| {
                let mut card = CATALOG[id].clone();
                card.name = name.to_string();
                card.base.text = base.to_string();
                card.radiant.text = radiant.to_string();
                (id.to_string(), card)
            })
            .collect()
    }

    fn one_card() -> CardDefs {
        catalog(&[("core-001", "Big D", "One two three.", "Four five.")])
    }

    fn has(yaml: &str) -> Has {
        Has {
            source: parse("es", yaml).unwrap_or_else(|error| panic!("{error}")),
            interface: Interface::new(),
        }
    }

    fn translated(yaml: &str, catalog: &CardDefs) -> String {
        stamped(yaml, &has(yaml).source, catalog)
    }

    fn found(catalog: &CardDefs, has: &Has) -> Report {
        report(catalog, has, false, &IndexSet::new(), "")
    }

    fn keys(items: &[Item], kind: Kind) -> Vec<&str> {
        let of = items.iter().filter(|item| item.kind == kind);
        of.map(|item| item.key.as_str()).collect()
    }

    fn shipped(yaml: &str, catalog: &CardDefs) -> Value {
        let file = render("es", &has(yaml).source, catalog);
        serde_json::from_str::<Value>(&file).expect("JSON")["cards"].clone()
    }

    /// core-001's name and base text, drawn from the language's file.
    fn drawn(yaml: &str, catalog: &CardDefs) -> (String, String) {
        jackioh_cards::register_all();
        let file = render("es", &has(yaml).source, catalog);
        let language = Language::parse(&file).expect("a language");
        let source = json!({ "defId": "core-001", "def": catalog["core-001"], "radiant": false });
        let call: FaceCall =
            serde_json::from_value(json!({ "call": "card", "locale": "es", "source": source }))
                .expect("a FaceCall");
        match apply_in(&call, Some(&language)) {
            FaceAnswer::Face { face } => (face.name, face.text.full),
            other => panic!("not a face: {other:?}"),
        }
    }

    #[test]
    fn r9599000_a_card_whose_english_changed_is_outdated_and_reads_in_english_until_retranslated() {
        let mut catalog = one_card();
        let yaml = translated(ENTRY, &catalog);
        assert!(found(&catalog, &has(&yaml)).outdated.is_empty());
        assert_eq!(drawn(&yaml, &catalog), ("D grande".into(), "Uno.".into()));

        catalog["core-001"].base.text = "One four.".to_string();
        let report = found(&catalog, &has(&yaml));
        assert_eq!(keys(&report.outdated, Kind::Card), ["core-001"]);
        assert!(keys(&report.missing, Kind::Card).is_empty(), "listed once");
        let listed = listing(&catalog, "es", &report, true, false);
        assert!(
            listed.contains("  outdated card core-001 \"Big D\"\n"),
            "{listed}"
        );
        assert_eq!(drawn(&yaml, &catalog), ("D grande".into(), "One four.".into()));

        let words = translated(&ENTRY.replace("Uno.", "Tres."), &catalog);
        assert!(found(&catalog, &has(&words)).outdated.is_empty());
        assert_eq!(drawn(&words, &catalog), ("D grande".into(), "Tres.".into()));
    }

    #[test]
    fn r10100000_a_language_file_that_writes_a_key_twice_is_refused() {
        for (twice, key) in [
            (
                "sentences:\n  \"{card} left\": a\n  \"{card} left\": b\n",
                "{card} left",
            ),
            (
                "cards:\n  core-001:\n    name: a\n  core-001:\n    name: b\n",
                "core-001",
            ),
            ("terms:\n  types:\n    Unit: a\n    Unit: b\n", "Unit"),
        ] {
            let error = parse("es", twice).err().unwrap_or_default();
            assert!(
                error.starts_with("es.yaml: ") && error.contains(key),
                "R10100000: {key} written twice: {error:?}"
            );
        }
    }

    /// `.github/hygiene/translations.py` reads this text (#9617); `bot/tests/test_translations.py` holds the same.
    #[test]
    fn r9599000_the_listing_is_as_the_weekly_job_reads_it() {
        let item = |kind, key: &str, words| Item {
            kind,
            key: key.to_string(),
            words,
        };
        let report = Report {
            missing: vec![
                item(Kind::Card, "core-002", 28),
                item(Kind::Interface, "Go back", 2),
            ],
            outdated: vec![item(Kind::Card, "core-001", 12)],
            leftover: vec![item(Kind::Card, "core-000", 0)],
        };
        let catalog = catalog(&[("core-001", "Big D", "", ""), ("core-002", "Speciesist", "", "")]);
        assert_eq!(
            listing(&catalog, "es", &report, true, true),
            "es: 2 missing (1 cards, 0 terms, 0 card sentences, 1 interface sentences; 30 words), 1 outdated (12 words), 1 leftover\n  outdated card core-001 \"Big D\"\n  leftover card core-000\n  missing card core-002 \"Speciesist\"\n  missing interface sentence \"Go back\"\n"
        );
    }

    #[test]
    fn r9599000_a_renamed_card_leaves_the_table_whole() {
        let mut catalog = one_card();
        let yaml = translated(ENTRY, &catalog);
        catalog["core-001"].radiant.text = "Six.".to_string();
        assert_eq!(
            shipped(&yaml, &catalog),
            json!({ "core-001": { "name": "D grande" } })
        );
        catalog["core-001"].name = "Bigger D".to_string();
        assert_eq!(shipped(&yaml, &catalog), json!({}));
        assert_eq!(
            keys(&found(&catalog, &has(&yaml)).outdated, Kind::Card),
            ["core-001"]
        );

        // A name alone is stamped too.
        let name = translated("cards:\n  core-001:\n    name: D grande\n", &catalog);
        assert!(name.contains("    from: "), "{name}");
        catalog["core-001"].name = "Big D".to_string();
        assert_eq!(shipped(&name, &catalog), json!({}));
    }

    #[test]
    fn r9599000_simplified_chinese_lists_nothing() {
        let has = Has {
            source: chinese_source(),
            interface: Interface::from([("Back".to_string(), Said::One("返回".to_string()))]),
        };
        let interface = IndexSet::from(["Back".to_string()]);
        let sources = sentence_sources().expect("the crates' sources");
        let report = report(&CATALOG, &has, true, &interface, &sources);
        assert_eq!(
            listing(&CATALOG, CHINESE, &report, true, true),
            "zh-CN: nothing missing or outdated\n"
        );
    }

    #[test]
    fn r9599000_leftovers_are_listed_and_pruned() {
        let short = SHORT_FORMS
            .iter()
            .find_map(|(_, (base, _))| match base {
                Some(ShortForm::Written { en, .. }) => Some(*en),
                _ => None,
            })
            .expect("a written short form");
        let stamp = stamped_sentences().remove(0);
        // `Cast on Discard` has no Chinese entry: the source that says it keeps it.
        let kept = format!(
            "sentences:\n  {}: a\n  {}: b\n  Cast on Discard: c\n",
            quoted(short),
            quoted(&stamp)
        );
        let yaml = format!(
            "# A comment.\nterms:\n  tags:\n    # Ours.\n    Hooman: x\n  spellings:\n    Exlie: [x]\n    Exile: [y]\n{kept}  \"A sentence nobody says: {{n}}\": \"{{n}},\n    on two lines\"\n  'It''s gone: too': |-\n    a block\n\n    of two\n\n  # The last.\n  You: Vi\ncards:\n  core-000:\n    name: x\n    previews:\n      a: b\n  core-001:\n    name: D grande\n"
        );
        let has = Has {
            source: has(&yaml).source,
            interface: serde_json::from_str(
                r#"{ "Gone": "x", "{count} cards": { "other": "{count}", "one": "{count}" }, "Back": "y" }"#,
            )
            .expect("interface sentences"),
        };
        let interface = IndexSet::from(["Back".to_string(), "{count} cards".to_string()]);
        let sources = sentence_sources().expect("the crates' sources");
        let report = report(&one_card(), &has, false, &interface, &sources);
        assert_eq!(keys(&report.leftover, Kind::Card), ["core-000"]);
        assert_eq!(
            keys(&report.leftover, Kind::Term),
            ["tags.Hooman", "spellings.Exlie"]
        );
        assert_eq!(
            keys(&report.leftover, Kind::Sentence),
            ["A sentence nobody says: {n}", "It's gone: too"]
        );
        assert_eq!(keys(&report.leftover, Kind::Interface), ["Gone"]);
        assert_eq!(
            pruned("es", &yaml, &has.source, &report).expect("pruned"),
            format!(
                "# A comment.\nterms:\n  tags: {{}}\n    # Ours.\n  spellings:\n    Exile: [y]\n{kept}\n  # The last.\n  You: Vi\ncards:\n  core-001:\n    name: D grande\n"
            )
        );
        assert_eq!(
            pruned_interface(&has.interface, &report).expect("JSON"),
            "{\n  \"{count} cards\": {\n    \"other\": \"{count}\",\n    \"one\": \"{count}\"\n  },\n  \"Back\": \"y\"\n}\n"
        );
        let narrow = "cards:\n    core-000:\n        name: x\n";
        let report = found(&one_card(), &self::has(narrow));
        assert!(
            pruned("es", narrow, &self::has(narrow).source, &report).is_err(),
            "lines it cannot find are not guessed at"
        );
    }

    #[test]
    fn r9599000_the_work_file_holds_each_missing_and_outdated_entry_with_its_english() {
        let (labelled, row) = CHINESE_CARDS
            .iter()
            .find(|(id, row)| !row.previews.is_empty() && CATALOG.contains_key(*id) && *id != "core-001")
            .expect("a card with a preview label");
        let mut catalog = catalog(&[
            ("core-001", "Big D", "One two three.", "Four five."),
            (labelled, "Two", "Line one\nline two", ""),
        ]);
        let yaml = translated(ENTRY, &catalog);
        catalog["core-001"].base.text = "One two six.".to_string();
        let interface = IndexSet::from(["Go back".to_string()]);
        let has = has(&yaml);
        let report = report(&catalog, &has, false, &interface, "");
        assert_eq!(report.outdated[0].words, 7, "the name and both faces");
        let card = report.missing.iter().find(|item| item.key == *labelled);
        assert_eq!(card.expect("listed").words, 5);
        let sentence = report.missing.iter().find(|item| item.kind == Kind::Interface);
        assert_eq!(sentence.expect("listed").words, 2);

        let file = work(&catalog, "es", &report, &has);
        yaml_serde::from_str::<yaml_serde::Value>(&file).expect("YAML");
        let held = |part: &str| assert!(file.contains(part), "{part:?} not in {file}");
        held(
            "  core-001:\n    # outdated: the English here is the card as it reads now\n    # name: Big D\n    name: \"D grande\"\n    # base: One two six.\n    base: \"Uno.\"\n    # radiant: Four five.\n    radiant: \"Dos.\"\n",
        );
        held(&format!(
            "  {labelled}:\n    # name: Two\n    name: \"\"\n    # base: Line one\n    #       line two\n    base: \"\"\n    previews:\n      {}: \"\"\n",
            quoted(row.previews[0].0)
        ));
        held("  tags:\n");
        held("    # Human\n    \"Human\": \"\"\n");
        held("  # Token {type}\n  \"tokenType\": \"\"\n");
        held("sentences:\n  \"");
        held("interface:\n  \"Go back\": \"\"\n");
    }
}
