//! R9596000: the card words of every reader's language but English and Chinese. `crates/cards/languages/<tag>.yaml`
//! is the one file a person writes; the export makes `<tag>.json` beside it, which the client downloads for a
//! reader of that language alone. Every key of the YAML may be missing, and what is missing reads in English:
//!
//!   terms      the frame's words and templates (`Terms`, crates/shared/src/face/language.rs)
//!   sentences  English to translation: the keys of crates/shared/data/zh-CN.json, the glossary's rules, the
//!              written short forms, the long texts and the stamped texts
//!   cards      by catalog id: name, base, radiant, previews, and `from`
//!
//! `from` is the hash of the English face texts an entry translates. Nobody writes it: the export stamps an
//! entry without one. Once the card's English is another, the export leaves the entry's faces out, so the card
//! reads in English until someone translates it again and deletes the old `from`. A pull request that changes a
//! card therefore writes no translation; it commits the regenerated JSON.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use indexmap::IndexMap;
use jackioh_cards::{CATALOG, chinese_json, chinese_terms_json};
use jackioh_engine::replay::fnv1a32_utf16;
use jackioh_engine::{CardDef, FaceKind, fill_params, param_placeholders};
use jackioh_shared::face::data::GLOSSARY;
use jackioh_shared::face::{FaceAnswer, FaceCall, FaceModel, Language, Locale, apply, apply_in};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const FOLDER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../cards/languages");

/// A small made-up language under a hidden tag; `apps/web/src/i18n/language-data.test.ts` reads its JSON.
const MADE_UP: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/language.yaml");
const MADE_UP_TAG: &str = "pt-BR";

const HEADER: &str = "Generated from the YAML beside it by crates/tools/tests/export_card_text.rs. Do not edit: change the YAML, then run cargo test -p jackioh-tools --test export_card_text.";

/// A record per card (R5289000), one below `"cards"`.
const DEPTH: usize = 2;

const FACES: [FaceKind; 2] = [FaceKind::Base, FaceKind::Radiant];

/// The groups of `terms` keyed as `chinese-terms.json`'s are, and its templates with the part each fills.
const TERM_GROUPS: [&str; 5] = ["types", "tags", "rarities", "keywords", "glossary"];
const TERM_TEMPLATES: [(&str, &str); 3] = [
    ("tokenType", "{type}"),
    ("fusedName", "{word}"),
    ("radiantName", "{name}"),
];

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields, default)]
struct Source {
    terms: IndexMap<String, Value>,
    sentences: IndexMap<String, String>,
    cards: IndexMap<String, Entry>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(deny_unknown_fields, default)]
struct Entry {
    from: Option<String>,
    name: Option<String>,
    base: Option<String>,
    radiant: Option<String>,
    previews: IndexMap<String, String>,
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
    fn face(&self, face: FaceKind) -> Option<&String> {
        match face {
            FaceKind::Base => self.base.as_ref(),
            FaceKind::Radiant => self.radiant.as_ref(),
        }
    }

    fn has_a_face(&self) -> bool {
        self.base.is_some() || self.radiant.is_some()
    }

    /// Whether its faces translate the card as it reads now.
    fn current(&self, card: &CardDef) -> bool {
        self.from.as_deref().is_none_or(|from| from == english_hash(card))
    }
}

fn english_hash(card: &CardDef) -> String {
    fnv1a32_utf16(&format!("{}\n\n{}", card.base.text, card.radiant.text))
}

fn parse(tag: &str, yaml: &str) -> Result<Source, String> {
    yaml_serde::from_str(yaml).map_err(|error| format!("{tag}.yaml: {error}"))
}

/// The YAML with a `from` under the id of each entry that translates a face and has none.
fn stamped(yaml: &str, source: &Source) -> String {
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
            && entry.has_a_face()
            && let Some(card) = CATALOG.get(id)
        {
            out.push_str(&format!("    from: \"{}\"\n", english_hash(card)));
        }
    }
    out
}

fn render(tag: &str, source: &Source) -> String {
    let cards: IndexMap<&String, Shipped<'_>> = source
        .cards
        .iter()
        .map(|(id, entry)| {
            let current = CATALOG.get(id.as_str()).is_some_and(|card| entry.current(card));
            let shipped = Shipped {
                name: entry.name.as_ref(),
                base: entry.base.as_ref().filter(|_| current),
                radiant: entry.radiant.as_ref().filter(|_| current),
                previews: entry.previews.iter().filter(|_| current).collect(),
            };
            (id, shipped)
        })
        .collect();
    let file = json!({
        "//": HEADER,
        "locale": tag,
        "terms": source.terms,
        "sentences": source.sentences,
        "cards": cards,
    });
    super::records(&file, DEPTH)
}

/// Each `<tag>.yaml` there is, by tag; an orphaned `<tag>.json` is an error.
fn sources() -> Vec<(String, PathBuf)> {
    let Ok(folder) = std::fs::read_dir(FOLDER) else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = folder.map(|entry| entry.expect("an entry").path()).collect();
    paths.sort();
    let stem = |path: &Path| path.file_stem().unwrap_or_default().to_string_lossy().to_string();
    for path in &paths {
        let made = path.extension().is_some_and(|ext| ext == "json");
        assert!(
            !made || path.with_extension("yaml").is_file(),
            "{}: no YAML beside it",
            path.display()
        );
    }
    paths
        .iter()
        .filter(|path| path.extension().is_some_and(|ext| ext == "yaml"))
        .map(|path| (stem(path), path.clone()))
        .collect()
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// Writes what is stale of one language and names it.
fn export(tag: &str, path: &Path) -> Vec<String> {
    let yaml = read(path);
    let source = parse(tag, &yaml).unwrap_or_else(|error| panic!("{error}"));
    let mut stale = Vec::new();
    for (path, text) in [
        (path.to_path_buf(), stamped(&yaml, &source)),
        (path.with_extension("json"), render(tag, &source)),
    ] {
        if std::fs::read_to_string(&path).unwrap_or_default() != text {
            std::fs::write(&path, text).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
            stale.push(path.display().to_string());
        }
    }
    stale
}

fn keys_of(text: &str) -> BTreeSet<String> {
    param_placeholders(text)
        .into_iter()
        .map(|found| found.key)
        .collect()
}

/// A name with its closing edition cut off, as R279 does.
fn bare(name: &str) -> &str {
    for (open, close) in [('（', '）'), ('(', ')')] {
        if name.ends_with(close)
            && let Some(at) = name.rfind(open)
        {
            return name[..at].trim_end();
        }
    }
    name
}

fn untidy(text: &str) -> bool {
    text.is_empty() || text.trim() != text
}

fn filled(card: &CardDef, template: &str, face: FaceKind) -> String {
    let mut def = card.clone();
    def.base.text = template.to_string();
    def.radiant.text = template.to_string();
    fill_params(&def, face, None)
}

/// What is wrong with a language's file, a line a problem.
fn problems(tag: &str, source: &Source) -> Vec<String> {
    let mut problems = Vec::new();
    match Language::parse(&render(tag, source)) {
        Err(error) => problems.push(format!("{tag}: {error}")),
        Ok(own) if matches!(own.locale, Locale::En | Locale::ZhCn) => {
            problems.push(format!("{tag}: is compiled in"));
        }
        Ok(_) => {}
    }
    term_problems(source, &mut problems);
    for (english, own) in &source.sentences {
        if untidy(own) && own.trim() != english.trim() {
            problems.push(format!(
                "the sentence {english:?} is blank or has space at an end"
            ));
        }
        if keys_of(english) != keys_of(own) {
            problems.push(format!("the sentence {english:?} has other {{key}}s in {own:?}"));
        }
    }
    let chinese: IndexMap<String, Value> = serde_json::from_str(chinese_json()).expect("chinese.json");
    let mut names: IndexMap<&str, &str> = IndexMap::new();
    for (id, entry) in &source.cards {
        let Some(card) = CATALOG.get(id.as_str()) else {
            problems.push(format!("{id}: no card or token has this id"));
            continue;
        };
        if let Some(name) = &entry.name {
            if untidy(name) {
                problems.push(format!("{id}: the name is blank or has space at an end"));
            }
            // R9249053: a Battlegrounds rewrite shares its original's name.
            let original = card.look_of.as_ref().map(|of| source.cards.get(of.as_str()));
            match original {
                Some(original) => {
                    if original.and_then(|entry| entry.name.as_ref()) != Some(name) {
                        problems.push(format!("{id}: its name is not its original's"));
                    }
                }
                None => {
                    if let Some(other) = names.insert(name, id) {
                        problems.push(format!("{id}: shares its name with {other}"));
                    }
                }
            }
        }
        if entry.current(card) {
            card_problems(id, card, entry, source, chinese.get(id), &mut problems);
        }
    }
    problems
}

fn term_problems(source: &Source, problems: &mut Vec<String>) {
    let chinese: Value = serde_json::from_str(chinese_terms_json()).expect("chinese-terms.json");
    for group in TERM_GROUPS {
        for (term, own) in source
            .terms
            .get(group)
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            if chinese[group].get(term).is_none() {
                problems.push(format!("terms.{group}: there is no {term:?}"));
            }
            if own.as_str().is_none_or(untidy) {
                problems.push(format!("terms.{group}: {term:?} is blank or has space at an end"));
            }
        }
    }
    for (name, part) in TERM_TEMPLATES {
        if let Some(template) = source.terms.get(name)
            && template
                .as_str()
                .is_none_or(|text| text.matches(part).count() != 1)
        {
            problems.push(format!("terms.{name}: does not write {part} once"));
        }
    }
    for entry in GLOSSARY.iter().filter(|entry| entry.tip) {
        let label = source
            .terms
            .get("glossary")
            .and_then(|own| own.get(entry.id))
            .is_some();
        if label && !source.sentences.contains_key(entry.rule) {
            problems.push(format!("terms.glossary: {:?} has no rule in sentences", entry.id));
        }
    }
}

fn card_problems(
    id: &str,
    card: &CardDef,
    entry: &Entry,
    source: &Source,
    chinese: Option<&Value>,
    problems: &mut Vec<String>,
) {
    if entry.radiant.is_some() && entry.base.is_none() && !card.base.text.is_empty() {
        problems.push(format!(
            "{id}: a Radiant face without its base face is never read"
        ));
    }
    for face in FACES {
        let Some(own) = entry.face(face) else { continue };
        let english = &card.face(face).text;
        if own.is_empty() && english.is_empty() {
            continue;
        }
        if english.is_empty() || own.split('\n').any(untidy) {
            problems.push(format!(
                "{id} {face}: empty on one side only, or space at a line's end"
            ));
        }
        if keys_of(own) != keys_of(english) {
            problems.push(format!(
                "{id} {face}: writes {:?}, its English {:?}",
                keys_of(own),
                keys_of(english)
            ));
        }
        if own.split('\n').count() != english.split('\n').count() {
            problems.push(format!("{id} {face}: not one line for each English line"));
        }
        for named in card
            .refs
            .iter()
            .flatten()
            .filter_map(|named| CATALOG.get(named.as_str()))
        {
            let translated = source
                .cards
                .get(&named.id)
                .and_then(|entry| entry.name.as_deref());
            let shown = bare(translated.unwrap_or(&named.name));
            if english.contains(bare(&named.name)) && !own.contains(shown) {
                problems.push(format!("{id} {face}: names {} but not as {shown:?}", named.name));
            }
        }
    }
    // The Chinese labels are held to every view a card's preview reaches (R1303), so theirs are the keys.
    let labels = chinese
        .and_then(|entry| entry.get("previews"))
        .and_then(Value::as_object);
    let known = |label: &str| labels.is_some_and(|labels| labels.contains_key(label));
    for (label, own) in &entry.previews {
        if !known(label) {
            problems.push(format!("{id}: no preview has the label {label:?}"));
        }
        let printed = FACES.iter().any(|&face| {
            let text = entry.face(face).map(|text| filled(card, text, face));
            text.is_some_and(|text| text.contains(&filled(card, own, face)))
        });
        if untidy(own) || !printed {
            problems.push(format!("{id}: the preview {own:?} is in no face"));
        }
    }
    if entry.base.is_some() && entry.radiant.is_some() {
        for label in labels.into_iter().flat_map(|labels| labels.keys()) {
            if !entry.previews.contains_key(label) {
                problems.push(format!("{id}: no words for the preview {label:?}"));
            }
        }
    }
}

fn made_up() -> (String, Source) {
    let yaml = read(Path::new(MADE_UP));
    let source = parse(MADE_UP_TAG, &yaml).unwrap_or_else(|error| panic!("{error}"));
    (yaml, source)
}

fn read_face(source: Value) -> FaceModel {
    jackioh_cards::register_all();
    let language = Language::parse(&render(MADE_UP_TAG, &made_up().1)).expect("the made-up language");
    face_of(
        &json!({ "call": "card", "locale": MADE_UP_TAG, "source": source }),
        Some(&language),
    )
}

fn face_of(call: &Value, language: Option<&Language>) -> FaceModel {
    let call: FaceCall = serde_json::from_value(call.clone()).expect("a FaceCall");
    match apply_in(&call, language) {
        FaceAnswer::Face { face } => *face,
        other => panic!("not a face: {other:?}"),
    }
}

#[test]
fn r9596000_every_languages_card_words_are_exported() {
    let mut stale = export(MADE_UP_TAG, Path::new(MADE_UP));
    for (tag, path) in sources() {
        stale.extend(export(&tag, &path));
    }
    assert!(
        stale.is_empty(),
        "{stale:?} differed from what the languages' YAML generates; this run rewrote them: commit the result"
    );
}

#[test]
fn r9596000_every_language_file_meets_the_checks() {
    let (_, source) = made_up();
    assert_eq!(problems(MADE_UP_TAG, &source), Vec::<String>::new());
    for (tag, path) in sources() {
        let source = parse(&tag, &read(&path)).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(
            problems(&tag, &source),
            Vec::<String>::new(),
            "{}",
            path.display()
        );
    }
}

#[test]
fn r9596000_each_check_catches_a_bad_entry() {
    for (tag, yaml, why) in [
        ("xx", "cards: {}", "unknown variant"),
        ("zh-CN", "cards: {}", "is compiled in"),
        ("es", "terms:\n  colour: x", "unknown field"),
        ("es", "terms:\n  tags:\n    Hooman: x", "there is no \"Hooman\""),
        ("es", "terms:\n  tokenType: Ficha", "does not write {type} once"),
        ("es", "terms:\n  glossary:\n    Taunt: Provocar", "has no rule"),
        ("es", "sentences:\n  \"{who} won\": gana", "other {key}s"),
        ("es", "sentences:\n  Loss: \"\"", "is blank"),
        ("es", "cards:\n  core-000:\n    name: x", "no card or token"),
        (
            "es",
            "cards:\n  core-001:\n    name: x\n  core-002:\n    name: x",
            "shares its name",
        ),
        (
            "es",
            "cards:\n  battlegrounds-001:\n    name: x",
            "not its original's",
        ),
        (
            "es",
            "cards:\n  core-001:\n    base: Aura +{attack}",
            "its English",
        ),
        ("es", "cards:\n  core-019:\n    base: Provocar", "not one line"),
        ("es", "cards:\n  core-008:\n    base: x", "empty on one side"),
        (
            "es",
            "cards:\n  core-019:\n    radiant: \"a\\nb\"",
            "without its base",
        ),
        (
            "es",
            "cards:\n  classicplus-060:\n    base: \"Suma {apples}.\"",
            "names All Purpose Apple",
        ),
        (
            "es",
            "cards:\n  core-076:\n    previews:\n      as it folds: x",
            "no preview has the label",
        ),
        (
            "es",
            "cards:\n  core-076:\n    base: \"Reminisce.\"\n    previews:\n      as it holds: x",
            "is in no face",
        ),
        (
            "es",
            "cards:\n  core-076:\n    base: \"Reminisce.\"\n    radiant: \"Reminisce.\"",
            "no words for the preview",
        ),
    ] {
        let source = parse(tag, yaml).unwrap_or_else(|error| panic!("{error}"));
        let found = problems(tag, &source);
        assert!(
            found.iter().any(|line| line.contains(why)),
            "{yaml:?}: {why:?} not in {found:?}"
        );
    }
    let misspelled = parse("es", "cards:\n  core-001:\n    nombre: x")
        .err()
        .unwrap_or_default();
    assert!(misspelled.contains("unknown field `nombre`"), "{misspelled}");
}

#[test]
fn r9596000_a_language_from_data_alone_reads_a_card_a_sentence_and_a_plural() {
    let face = read_face(json!({ "defId": "core-001", "radiant": false, "inPlay": { "brittle": 2 } }));
    assert_eq!(face.name, "Granda D");
    assert_eq!(face.type_line, "Ulo");
    assert_eq!(
        face.text.full,
        "Aŭro: Viaj Uloj en Defendo havas +2 Atakon kaj +2 Armaĵon."
    );
    assert_eq!(face.badges[0].words, "Rompiĝema 2: falas je 0");
    let bones = |count: i32| {
        let play = json!({ "params": { "count": count } });
        read_face(json!({ "defId": "classicplus-036", "radiant": false, "inPlay": play }))
            .text
            .full
    };
    assert!(bones(1).starts_with("Miksu 1 Osta Ŝtormo en"), "{}", bones(1));
    assert!(bones(3).starts_with("Miksu 3 Ostaj Ŝtormoj en"), "{}", bones(3));
}

#[test]
fn r9596000_a_missing_card_face_term_or_sentence_reads_in_english_whole() {
    jackioh_cards::register_all();
    let english = |id: &str, radiant: bool| {
        let call = json!({ "call": "card", "source": { "defId": id, "radiant": radiant } });
        match apply(&serde_json::from_value(call).expect("a FaceCall")) {
            FaceAnswer::Face { face } => *face,
            other => panic!("not a face: {other:?}"),
        }
    };
    let read = |id: &str, radiant: bool| read_face(json!({ "defId": id, "radiant": radiant }));
    let half = read("core-019", true);
    assert_eq!(half.name, "Meza Minaco", "its name is there");
    assert_eq!(
        half.text,
        english("core-019", true).text,
        "its Radiant face is not"
    );
    let none = read("core-010", false);
    assert_eq!(
        (none.name, none.text),
        ("Rapid Replenish".to_string(), english("core-010", false).text)
    );
    assert_eq!(none.type_line, "Spell", "no term for a Spell");
    let frozen = read_face(json!({ "defId": "core-001", "radiant": false, "inPlay": { "frozen": true } }));
    assert!(
        frozen.badges[0].words.starts_with("Frozen: can't attack"),
        "{}",
        frozen.badges[0].words
    );
}

#[test]
fn r9596000_a_face_whose_english_changed_is_left_out_of_the_export() {
    let (yaml, mut source) = made_up();
    let hash = english_hash(&CATALOG["core-001"]);
    assert!(
        yaml.contains(&format!("  core-001:\n    from: \"{hash}\"\n")),
        "the export stamped it"
    );
    let shipped =
        |source: &Source| -> Value { serde_json::from_str(&render(MADE_UP_TAG, source)).expect("JSON") };
    assert!(shipped(&source)["cards"]["core-001"]["base"].is_string());
    source.cards["core-001"].from = Some("00000000".to_string());
    let old = shipped(&source);
    assert_eq!(
        old["cards"]["core-001"],
        json!({ "name": "Granda D" }),
        "the name still reads"
    );
    assert_eq!(
        problems(MADE_UP_TAG, &source),
        Vec::<String>::new(),
        "and nothing asks for a translation"
    );
    source.cards["core-001"].from = None;
    let fresh = yaml.replacen(&format!("    from: \"{hash}\"\n"), "", 1);
    assert_eq!(
        stamped(&fresh, &source),
        yaml,
        "an entry without a stamp gets one"
    );
}
