//! R9596000: the card words of every reader's language but English and Chinese. `crates/cards/languages/<tag>.yaml`
//! is the one file a person writes; the export makes `<tag>.json` beside it, which the client downloads for a
//! reader of that language alone. Every key of the YAML may be missing, and what is missing reads in English:
//!
//!   terms      the frame's words and templates (`Terms`, crates/shared/src/face/language.rs)
//!   sentences  English to translation: the keys of crates/shared/data/zh-CN.json, the glossary's rules, the
//!              written short forms, the long texts and the stamped texts
//!   cards      by catalog id: name, base, radiant, previews, and `from`
//!
//! `from` fingerprints the English name and face texts an entry translates (R9599000). Nobody writes it: the
//! export stamps an entry without one. A pull request that changes a card writes no translation; it commits the
//! regenerated JSON. `cargo jackioh translations` lists what each language lacks.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use indexmap::IndexMap;
use jackioh_cards::CATALOG;
use jackioh_engine::{CardDef, FaceKind, fill_params, param_placeholders};
use jackioh_shared::config::TAG_SHORT_MAX_CHARS;
use jackioh_shared::face::refs::{RADIANT_WORD, RefStyle, find_refs};
use jackioh_shared::face::{FaceAnswer, FaceCall, FaceModel, Language, Locale, apply, apply_in};
use serde_json::{Value, json};

use crate::languages::{
    Age, Entry, FACES, FOLDER, Source, TERM_GROUPS, TERM_TEMPLATES, fingerprint, parse, render, stamped,
    unknown_cards, unknown_terms,
};

/// A small made-up language under a hidden tag; `apps/web/src/i18n/language-data.test.ts` reads its JSON.
const MADE_UP: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/language.yaml");
const MADE_UP_TAG: &str = "pt-BR";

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
        (path.to_path_buf(), stamped(&yaml, &source, &CATALOG)),
        (path.with_extension("json"), render(tag, &source, &CATALOG)),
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

/// R9602000: the cards a face's template links, and whether each link opens the Radiant face: read as the
/// English, or as a language's file whose names it writes.
fn linked(
    card: &CardDef,
    template: &str,
    face: FaceKind,
    source: Option<&Source>,
) -> BTreeSet<(String, bool)> {
    let named = card
        .refs
        .iter()
        .flatten()
        .filter_map(|id| CATALOG.get(id.as_str()));
    let defs: Vec<CardDef> = named
        .map(|def| {
            let own = source.and_then(|source| source.cards.get(&def.id)?.name.clone());
            let mut def = def.clone();
            def.name = own.unwrap_or(def.name);
            def
        })
        .collect();
    let radiant = source.map(|source| source.terms.get("radiantName").and_then(Value::as_str));
    let style = match radiant {
        None => RefStyle::exact(RADIANT_WORD),
        Some(template) => {
            let (before, after) = template
                .and_then(|template| template.split_once("{name}"))
                .unwrap_or((RADIANT_WORD, ""));
            RefStyle {
                before,
                after,
                suffixed: true,
            }
        }
    };
    let text: Vec<char> = filled(card, template, face).chars().collect();
    find_refs(&text, &defs, style)
        .into_iter()
        .map(|found| (found.id, found.radiant))
        .collect()
}

/// What is wrong with a language's file, a line a problem.
fn problems(tag: &str, source: &Source) -> Vec<String> {
    let mut problems = Vec::new();
    match Language::parse(&render(tag, source, &CATALOG)) {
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
    let mut names: IndexMap<&str, &str> = IndexMap::new();
    for (id, entry) in &source.cards {
        // R9599000: a leftover is no fault.
        let Some(card) = CATALOG.get(id.as_str()) else {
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
        if entry.age(card) == Age::Current {
            card_problems(id, card, entry, source, &mut problems);
        }
    }
    problems
}

fn term_problems(source: &Source, problems: &mut Vec<String>) {
    for group in TERM_GROUPS {
        for (term, own) in source
            .terms
            .get(group)
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            if own.as_str().is_none_or(untidy) {
                problems.push(format!("terms.{group}: {term:?} is blank or has space at an end"));
            }
        }
    }
    // R5375000: every chip of a crowded row fits, and no two read alike.
    let mut seen = BTreeSet::new();
    for (tag, own) in source
        .terms
        .get("tagsShort")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        let short = own.as_str().unwrap_or_default();
        if untidy(short) || short.chars().count() > TAG_SHORT_MAX_CHARS || !seen.insert(short) {
            problems.push(format!(
                "terms.tagsShort: {tag:?} is blank, longer than {TAG_SHORT_MAX_CHARS} characters or another tag's"
            ));
        }
    }
    for (name, part, _) in TERM_TEMPLATES {
        if let Some(template) = source.terms.get(name)
            && template
                .as_str()
                .is_none_or(|text| text.matches(part).count() != 1)
        {
            problems.push(format!("terms.{name}: does not write {part} once"));
        }
    }
}

fn card_problems(id: &str, card: &CardDef, entry: &Entry, source: &Source, problems: &mut Vec<String>) {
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
        let (said, told) = (
            linked(card, english, face, None),
            linked(card, own, face, Some(source)),
        );
        for (named, radiant) in said.difference(&told) {
            // The English link is to the plain face where a word stands between ("Radiant Cloaked Ayy").
            let nearer = !radiant && english.contains(RADIANT_WORD) && told.contains(&(named.clone(), true));
            if nearer {
                continue;
            }
            let shown = source.cards.get(named).and_then(|entry| entry.name.as_deref());
            let shown = bare(shown.unwrap_or(&CATALOG[named.as_str()].name));
            let as_radiant = if *radiant { ", as Radiant" } else { "" };
            problems.push(format!(
                "{id} {face}: names {} but not as {shown:?}{as_radiant}",
                CATALOG[named.as_str()].name
            ));
        }
    }
    // A label no preview of the card has is never read, and one missing leaves its value after the text: the card
    // changed since, which owes this file nothing.
    for own in entry.previews.values() {
        let printed = FACES.iter().any(|&face| {
            let text = entry.face(face).map(|text| filled(card, text, face));
            text.is_some_and(|text| text.contains(&filled(card, own, face)))
        });
        if untidy(own) || !printed {
            problems.push(format!("{id}: the preview {own:?} is in no face"));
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
    let language =
        Language::parse(&render(MADE_UP_TAG, &made_up().1, &CATALOG)).expect("the made-up language");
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
        ("es", "terms:\n  tokenType: Ficha", "does not write {type} once"),
        ("es", "terms:\n  tagsShort:\n    Human: Human", "longer than 4"),
        (
            "es",
            "terms:\n  tagsShort:\n    Item: Obj\n    Trace: Obj",
            "another tag's",
        ),
        ("es", "sentences:\n  \"{who} won\": gana", "other {key}s"),
        ("es", "sentences:\n  Loss: \"\"", "is blank"),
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
            "cards:\n  core-076:\n    base: \"Reminisce.\"\n    previews:\n      as it holds: x",
            "is in no face",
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

/// R9602000: a face links the cards its English links, a Radiant one as Radiant, by a name that may be plural.
#[test]
fn r9602000_a_face_names_the_cards_its_english_links() {
    let of = |radiant: &str| -> Vec<String> {
        let yaml = format!(
            "terms:\n  radiantName: \"{{name}} Radiante\"\ncards:\n  core-076:\n    base: Reminisce.\n    radiant: {radiant}."
        );
        let source = parse("es", &yaml).expect("a language");
        problems("es", &source)
            .into_iter()
            .filter(|line| line.contains("names Reminisce"))
            .collect()
    };
    assert_eq!(of("Dos Reminisces Radiantes"), Vec::<String>::new());
    let [plain] = of("Reminisce").try_into().expect("one problem");
    assert!(
        plain.ends_with("names Reminisce but not as \"Reminisce\", as Radiant"),
        "{plain}"
    );
}

/// A card or glossary change leaves every language's file sound: here core-076 without the preview label its
/// script gained, with one it lost, and Taunt with a rule in the words it had before.
#[test]
fn r9596000_a_new_preview_label_and_a_reworded_rule_owe_no_language_a_word() {
    let yaml = |previews: &str| {
        format!(
            "terms:\n  glossary:\n    Taunt: Provocar\nsentences:\n  Its rule of old: Su regla\ncards:\n  core-076:\n    base: Reminisce nuevo.\n    radiant: Radiant Reminisce nuevo.\n{previews}"
        )
    };
    for previews in ["", "    previews:\n      as it folds: nuevo\n"] {
        let source = parse("es", &yaml(previews)).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(problems("es", &source), Vec::<String>::new());
    }
    let source = parse("es", &yaml("")).unwrap_or_else(|error| panic!("{error}"));
    let language = Language::parse(&render("es", &source, &CATALOG)).expect("a language");
    let english = jackioh_shared::face::glossary::entry("Taunt").expect("a term");
    let read = jackioh_shared::face::Tongue::Other(&language).glossary(english.clone());
    assert_eq!(
        read, english,
        "an entry without its rule is English, label and all"
    );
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
    assert!(
        bones(1).starts_with("Miksu 1 karton Osta Ŝtormo en"),
        "{}",
        bones(1)
    );
    assert!(
        bones(3).starts_with("Miksu 3 kartojn Osta Ŝtormo en"),
        "{}",
        bones(3)
    );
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
    let from = fingerprint(&CATALOG["core-001"]);
    assert!(
        yaml.contains(&format!("  core-001:\n    from: \"{from}\"\n")),
        "the export stamped it"
    );
    let shipped = |source: &Source| -> Value {
        serde_json::from_str(&render(MADE_UP_TAG, source, &CATALOG)).expect("JSON")
    };
    assert!(shipped(&source)["cards"]["core-001"]["base"].is_string());
    let name = from.split_once('-').expect("two hashes").0;
    source.cards["core-001"].from = Some(format!("{name}-00000000"));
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
    let fresh = yaml.replacen(&format!("    from: \"{from}\"\n"), "", 1);
    assert_eq!(
        stamped(&fresh, &source, &CATALOG),
        yaml,
        "an entry without a stamp gets one"
    );
}

#[test]
fn r9599000_a_leftover_entry_fails_no_check_and_is_not_exported() {
    let yaml = "terms:\n  tags:\n    Hooman: x\n    Human: Homo\ncards:\n  core-000:\n    name: x\n";
    let source = parse("es", yaml).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(problems("es", &source), Vec::<String>::new());
    assert_eq!(unknown_cards(&source, &CATALOG), ["core-000"]);
    assert_eq!(unknown_terms(&source), [("tags", "Hooman")]);
    let shipped: Value = serde_json::from_str(&render("es", &source, &CATALOG)).expect("JSON");
    assert_eq!(shipped["cards"], json!({}));
    assert_eq!(shipped["terms"], json!({ "tags": { "Human": "Homo" } }));
}
