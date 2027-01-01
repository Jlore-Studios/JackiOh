//! R9596000, R9599000: the language files, as `cargo jackioh translations` (translations.rs) and the export
//! (`tests/export_card_text.rs`) read them. Both include this file, so it holds only what both use.

use indexmap::IndexMap;
use jackioh_cards::chinese_terms_json;
use jackioh_engine::replay::fnv1a32_utf16;
use jackioh_engine::{CardDef, CardDefs, FaceKind};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const FOLDER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../cards/languages");

const HEADER: &str = "Generated from the YAML beside it by crates/tools/tests/export_card_text.rs. Do not edit: change the YAML, then run cargo test -p jackioh-tools --test export_card_text.";

/// A record per card (R5289000), one below `"cards"`.
const DEPTH: usize = 2;

pub const FACES: [FaceKind; 2] = [FaceKind::Base, FaceKind::Radiant];

/// The groups of `terms` keyed as `chinese-terms.json`'s are.
pub const TERM_GROUPS: [&str; 5] = ["types", "tags", "rarities", "keywords", "glossary"];

/// R10101000: the group of `terms` that lists how the card texts write a glossary entry, by its id.
pub const SPELLINGS: &str = "spellings";

/// Each template of `terms`, the part it fills, and its English.
pub const TERM_TEMPLATES: [(&str, &str, &str); 3] = [
    ("tokenType", "{type}", "Token {type}"),
    ("fusedName", "{word}", "Fused {word}"),
    ("radiantName", "{name}", "Radiant {name}"),
];

#[derive(Deserialize, Default, Clone, PartialEq)]
#[serde(deny_unknown_fields, default)]
pub struct Source {
    pub terms: IndexMap<String, Value>,
    pub sentences: IndexMap<String, String>,
    pub cards: IndexMap<String, Entry>,
}

#[derive(Deserialize, Default, Clone, PartialEq)]
#[serde(deny_unknown_fields, default)]
pub struct Entry {
    pub from: Option<String>,
    pub name: Option<String>,
    pub base: Option<String>,
    pub radiant: Option<String>,
    pub previews: IndexMap<String, String>,
}

/// How an entry's English compares with its card's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Age {
    Current,
    /// A face's text, or the cards it names, changed.
    Reworded,
    Renamed,
}

#[derive(Serialize)]
struct Shipped<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<&'a String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    base: Option<&'a String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    radiant: Option<&'a String>,
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    previews: IndexMap<&'a String, &'a String>,
}

impl Entry {
    pub fn face(&self, face: FaceKind) -> Option<&String> {
        match face {
            FaceKind::Base => self.base.as_ref(),
            FaceKind::Radiant => self.radiant.as_ref(),
        }
    }

    pub fn has_a_face(&self) -> bool {
        self.base.is_some() || self.radiant.is_some()
    }

    /// An entry with no `from` translates the card as it reads now; one with no dash in it, an older text.
    pub fn age(&self, card: &CardDef) -> Age {
        let Some(from) = &self.from else {
            return Age::Current;
        };
        match from.split_once('-') {
            Some((name, _)) if name != fnv1a32_utf16(&card.name) => Age::Renamed,
            _ if *from == fingerprint(card) => Age::Current,
            _ => Age::Reworded,
        }
    }
}

/// R9599000: `from`, the name's hash and that of the faces' English and the cards they name.
pub fn fingerprint(card: &CardDef) -> String {
    let refs = card.refs.as_deref().unwrap_or_default().join(" ");
    let faces = format!("{}\n\n{}\n\n{refs}", card.base.text, card.radiant.text);
    format!("{}-{}", fnv1a32_utf16(&card.name), fnv1a32_utf16(&faces))
}

/// Reads a `Value` first: it refuses a key written twice, where a map would keep the last one unsaid.
pub fn parse(tag: &str, yaml: &str) -> Result<Source, String> {
    yaml_serde::from_str::<yaml_serde::Value>(yaml)
        .and_then(|_| yaml_serde::from_str(yaml))
        .map_err(|error| format!("{tag}.yaml: {error}"))
}

/// The YAML with a `from` under the id of each entry that translates a name or a face and has none.
pub fn stamped(yaml: &str, source: &Source, catalog: &CardDefs) -> String {
    let mut in_cards = false;
    let mut out = String::new();
    for line in yaml.lines() {
        out.push_str(line);
        out.push('\n');
        if !line.starts_with([' ', '#']) && !line.is_empty() {
            in_cards = line.trim_end() == "cards:";
        }
        let id = line
            .strip_prefix("  ")
            .filter(|rest| in_cards && !rest.starts_with([' ', '#']))
            .and_then(|rest| rest.split(':').next());
        let Some((id, entry)) = id.and_then(|id| Some((id, source.cards.get(id)?))) else {
            continue;
        };
        if entry.from.is_none()
            && (entry.name.is_some() || entry.has_a_face())
            && let Some(card) = catalog.get(id)
        {
            out.push_str(&format!("    from: \"{}\"\n", fingerprint(card)));
        }
    }
    out
}

/// `chinese-terms.json`, whose keys are the terms there are.
pub fn chinese_terms() -> Value {
    serde_json::from_str(chinese_terms_json()).expect("chinese-terms.json")
}

/// The ids of the card entries no card or token has.
pub fn unknown_cards<'a>(source: &'a Source, catalog: &CardDefs) -> Vec<&'a str> {
    source
        .cards
        .keys()
        .filter(|id| !catalog.contains_key(id.as_str()))
        .map(String::as_str)
        .collect()
}

/// The `(group, term)` entries there is no term for.
pub fn unknown_terms(source: &Source) -> Vec<(&'static str, &str)> {
    let known = chinese_terms();
    let mut unknown = Vec::new();
    let groups = TERM_GROUPS.map(|group| (group, group));
    for (group, named_in) in groups.into_iter().chain([(SPELLINGS, "glossary")]) {
        let own = source.terms.get(group).and_then(Value::as_object);
        for term in own.into_iter().flat_map(serde_json::Map::keys) {
            if known[named_in].get(term).is_none() {
                unknown.push((group, term.as_str()));
            }
        }
    }
    unknown
}

/// `<tag>.json`: the entries of cards and terms there are, without what translates an older English (R9599000).
pub fn render(tag: &str, source: &Source, catalog: &CardDefs) -> String {
    let mut terms = source.terms.clone();
    for (group, gone) in unknown_terms(source) {
        if let Some(Value::Object(own)) = terms.get_mut(group) {
            own.retain(|term, _| term != gone);
        }
    }
    let cards: IndexMap<&String, Shipped<'_>> = source
        .cards
        .iter()
        .filter_map(|(id, entry)| {
            let age = entry.age(catalog.get(id.as_str())?);
            let current = age == Age::Current;
            let shipped = Shipped {
                name: entry.name.as_ref(),
                base: entry.base.as_ref().filter(|_| current),
                radiant: entry.radiant.as_ref().filter(|_| current),
                previews: entry.previews.iter().filter(|_| current).collect(),
            };
            (age != Age::Renamed).then_some((id, shipped))
        })
        .collect();
    let file = json!({
        "//": HEADER,
        "locale": tag,
        "terms": terms,
        "sentences": source.sentences,
        "cards": cards,
    });
    crate::json_layout::layout(&file.to_string(), DEPTH)
}
