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
use jackioh_engine::config::{JLARDS_GLORY_THRESHOLDS, JLARDS_GOAL};
use jackioh_engine::wire::Tag;
use jackioh_engine::{CardDef, FaceKind, fill_params, param_placeholders};
use jackioh_shared::config::TAG_SHORT_MAX_CHARS;
use jackioh_shared::face::data::ShortForm;
use jackioh_shared::face::glossary::entry;
use jackioh_shared::face::refs::{RADIANT_WORD, RefStyle, find_refs};
use jackioh_shared::face::short::short_form_of;
use jackioh_shared::face::spans::terms_marked;
use jackioh_shared::face::{
    FaceAnswer, FaceCall, FaceModel, Language, Locale, RichText, Tongue, apply, apply_in,
};
use serde_json::{Value, json};

use crate::languages::{
    Age, Entry, FACES, FOLDER, SPELLINGS, Source, TERM_GROUPS, TERM_TEMPLATES, fingerprint, parse, render,
    stamped, unknown_cards, unknown_terms,
};

/// A small made-up language under a real one's tag; `apps/web/src/i18n/language-data.test.ts` reads its JSON.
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

/// Words that once said another rule than their English: the language, its wording, and the English words of which one
/// must stand beside it. With none, the wording is wrong wherever it stands.
const MISREAD: &[(&str, &str, &[&str])] = &[
    // The Rare rarity's own word, not "uncommon", and "rarity" itself is "ความหายาก".
    ("th", "หายาก", &["Rare", "number: rare", "rarity"]),
    ("th", "ต่อรอง", &["haggle"]),
    ("th", "กับคุณ", &["and you", "for you"]),
    (
        "th",
        "ซ้ำ",
        &[
            "again",
            "epeat",
            "ecast",
            "ifferent",
            "Recurs",
            "twice",
            "more time",
            "more X",
            "|times}",
            "loop",
        ],
    ),
    // "This" left out: only those Units could attack at all.
    ("th", "เท่านั้นที่โจมตีได้", &["may attack"]),
    ("th", "แล้วรับอีก", &[]),
    // The table's Permanent reads "card on the field", wrong for one in a deck or a hand.
    ("th", "จั่วการ์ดบนสนาม", &[]),
    ("th", "เกณฑ์พลการ์ดบนสนาม", &[]),
    ("th", "เลือกการ์ดบนสนามหนึ่งใบในมือ", &[]),
    ("th", "เลือกการ์ดบนสนามสองใบในมือ", &[]),
    // "That much" with nothing it counts reads as "only".
    ("th", "ค่าร่ายเท่านั้น", &[]),
    // The cost straight after the excluded word reads as the cost of what is excluded.
    ("th", "ไม่ใช่อาวุธค่าร่าย", &[]),
    // A step up or down from the card's own cost, not a limit: "กว่าเดิม".
    ("th", "ค่าร่ายสูงกว่า ({step})", &[]),
    ("th", "ค่าร่ายต่ำกว่า ({step})", &[]),
    // A discount or an increase on the new card, not a card of another Cost: "กว่าเดิม" again.
    ("th", "ที่ค่าร่ายเพิ่มขึ้น ({step})", &[]),
    ("th", "ที่ค่าร่ายลดลง ({step})", &[]),
    // "ทีละ" misspelled, and that is "at a time": so many from each place is "แห่งละ".
    ("th", "ที่ละ {", &[]),
    // The turn after the next one is "ในเทิร์นถัดจากนั้น".
    ("th", "}) ในเทิร์นถัดไป", &["next turn"]),
    // Short forms: the card alone is Indestructible, the Unit is given Ranged, and only the Frostburn is Radiant.
    ("th", "และทำลายไม่ได้ถ้ามี", &[]),
    ("th", "ถ้ามีระยะไกล", &[]),
    ("th", "ฮริมเธอร์ {giants} ตัวแบบเรืองรอง", &[]),
    // The damage reads as random, not the card: "แบบสุ่ม" goes before the clause.
    ("th", "ที่สร้างความเสียหายแบบสุ่ม", &[]),
    ("th", "เวทมนตร์สร้างความเสียหายแบบสุ่ม", &[]),
    ("th", "พอร่ายแบบสุ่ม", &[]),
    // Any damage counts, not an attack's alone.
    ("th", "โจมตีโดน", &[]),
    // With no subject, "not by itself" can be the ship's own launch: it is the player who has none by hand (R3539000).
    ("th", "ปล่อยยาน ปล่อยเองไม่ได้", &[]),
    // A space alone between the options reads as "do not infuse 40%".
    ("th", "ไม่ถ่าย 40%", &[]),
    // The complexity level, by the name the client gives it: "ง่าย".
    ("th", "แบบเรียบง่าย", &[]),
];

/// Each `MISREAD` wording `own` holds without its English beside it.
fn misread(tag: &str, english: &str, own: &str) -> Vec<&'static str> {
    MISREAD
        .iter()
        .filter(|(of, wording, _)| *of == tag && own.contains(wording))
        .filter(|(_, _, beside)| !beside.iter().any(|word| english.contains(word)))
        .map(|(_, wording, _)| *wording)
        .collect()
}

/// Short forms that name a card in other words all the same: the language and the card. Each declines the name ("two
/// Coins") or says a word two names share once ("Scout Mine or Trap").
const SHORTENED: &[(&str, &str)] = &[
    ("es", "meditativeplus-024"),
    ("es", "stinkyscape-121"),
    ("es", "vainglorious-081"),
    ("es", "vainglorious-116"),
    ("fr", "meditativeplus-024"),
    ("fr", "stinkyscape-121"),
    ("fr", "vainglorious-081"),
    ("id", "stinkyscape-121"),
    ("id", "vainglorious-081"),
    ("id", "vainglorious-116"),
    ("ko", "stinkyscapeplusplus-042"),
    ("pt-BR", "meditativeplus-024"),
    ("pt-BR", "stinkyscape-121"),
    ("pt-BR", "vainglorious-081"),
    ("pt-BR", "vaingloriousplus-004-2"),
];

/// Each card a written short form names by its whole name and its translation does not, by the name the language gives
/// that card: a line a problem.
fn short_name_problems(tag: &str, source: &Source) -> Vec<String> {
    let mut problems = Vec::new();
    for (id, card) in CATALOG.iter() {
        if SHORTENED.contains(&(tag, id.as_str())) {
            continue;
        }
        for face in FACES {
            let Some(ShortForm::Written { en, .. }) = short_form_of(id, face == FaceKind::Radiant) else {
                continue;
            };
            let Some(own) = source.sentences.get(en) else {
                continue;
            };
            let ids = |links: BTreeSet<(String, bool)>| -> BTreeSet<String> {
                links.into_iter().map(|(named, _)| named).collect()
            };
            let told = ids(linked(card, own, face, Some(source)));
            for named in ids(linked(card, en, face, None)).difference(&told) {
                if let Some(name) = source.cards.get(named).and_then(|entry| entry.name.as_deref()) {
                    problems.push(format!(
                        "{tag} {id} {face}: its short form names {} but not as {:?}",
                        CATALOG[named.as_str()].name,
                        bare(name)
                    ));
                }
            }
        }
    }
    problems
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
        for wording in misread(tag, english, own) {
            problems.push(format!("the sentence {english:?} does not say {wording:?}"));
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
            for face in FACES {
                let own = entry.face(face).map_or("", String::as_str);
                for wording in misread(tag, &card.face(face).text, own) {
                    problems.push(format!("{id} {face}: its English does not say {wording:?}"));
                }
            }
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
    // R10101000: a label is matched already, so a spelling that repeats it says nothing.
    let labels = source.terms.get("glossary");
    for (term, own) in source
        .terms
        .get(SPELLINGS)
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        let mut seen: BTreeSet<&str> = labels
            .and_then(|labels| labels.get(term)?.as_str())
            .into_iter()
            .collect();
        for spelling in own.as_array().into_iter().flatten() {
            let spelling = spelling.as_str().unwrap_or_default();
            if untidy(spelling) || !seen.insert(spelling) {
                problems.push(format!(
                    "terms.spellings: {term:?} has {spelling:?} twice, or blank, or with space at an end"
                ));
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

/// R2450000: each Quest and Reward line of a Quest card stands in `terms.quest`'s form, or its box prints every
/// stage at once.
fn quest_line_problems(english: &str, own: &str, source: &Source) -> Vec<String> {
    let part = |key: &str| Some(source.terms.get("quest")?.get(key)?.as_str()?.to_string());
    let form = || {
        Some((
            part("lead")?,
            part("before")?,
            part("middle")?,
            part("stop")?,
            part("reward")?,
        ))
    };
    let fits = |said: &str, told: &str| {
        let (quest, reward) = (said.strip_prefix("Quest: "), said.starts_with("Reward: "));
        if quest.is_none() && !reward {
            return true;
        }
        let Some((lead, before, middle, stop, reward)) = form() else {
            return false;
        };
        let Some(quest) = quest else {
            return told.starts_with(&reward);
        };
        let Some((number, _)) = quest
            .strip_prefix("Stage ")
            .and_then(|rest| rest.split_once(", "))
        else {
            return told.starts_with(&lead);
        };
        told.strip_prefix(&format!("{lead}{before}{number}{middle}"))
            .and_then(|rest| rest.split_once(&stop))
            .is_some_and(|(_, goal)| goal.contains(&reward))
    };
    english
        .split('\n')
        .zip(own.split('\n'))
        .filter(|(said, told)| !fits(said, told))
        .map(|(_, told)| format!("the line {told:?} is not in the form of terms.quest"))
        .collect()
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
        if card.tags.contains(&Tag::Quest) {
            let found = quest_line_problems(english, own, source);
            problems.extend(found.iter().map(|problem| format!("{id} {face}: {problem}")));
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
        // R9602000: a name is found inside a longer word where a language writes no spaces (Thai).
        for (named, _) in &told {
            let written = bare(&CATALOG[named.as_str()].name);
            if !english.contains(written) && !(written == "The Coin" && english.contains("Coin")) {
                problems.push(format!(
                    "{id} {face}: links {written}, which its English does not name"
                ));
            }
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

/// `text` with its numbers out: what a sentence that differs only in them still says.
fn without_numbers(text: &str) -> String {
    text.chars().filter(|c| !c.is_ascii_digit()).collect()
}

fn numbers(text: &str) -> BTreeSet<i32> {
    text.split(|c: char| !c.is_ascii_digit())
        .filter_map(|digits| digits.parse().ok())
        .collect()
}

#[test]
fn r10379001_every_languages_glossary_states_the_engines_glory_thresholds() {
    let glory: BTreeSet<i32> = JLARDS_GLORY_THRESHOLDS.iter().copied().collect();
    let mut valor = glory.clone();
    valor.insert(JLARDS_GOAL);
    let languages: Vec<(String, Language)> = sources()
        .into_iter()
        .map(|(tag, path)| {
            let source = parse(&tag, &read(&path)).unwrap_or_else(|error| panic!("{error}"));
            let language = Language::parse(&render(&tag, &source, &CATALOG)).expect("a language");
            (tag, language)
        })
        .collect();
    assert!(!languages.is_empty(), "no language file was read");
    let mut tongues = vec![("en", Tongue::English), ("zh-CN", Tongue::Chinese)];
    tongues.extend(
        languages
            .iter()
            .map(|(tag, own)| (tag.as_str(), Tongue::Other(own))),
    );
    for (tag, tongue) in tongues {
        for (id, stated) in [("Valor", &valor), ("Glory", &glory)] {
            let rule = tongue.glossary(entry(id).expect("a glossary row")).rule;
            assert_eq!(&numbers(&rule), stated, "{tag}: {id}: {rule}");
            // A sentence keyed by an older rule reads as English, whose numbers are right.
            if let Tongue::Other(own) = &tongue {
                let english = &entry(id).expect("a glossary row").rule;
                let stale: Vec<&String> = own
                    .sentences
                    .keys()
                    .filter(|key| *key != english && without_numbers(key) == without_numbers(english))
                    .collect();
                assert!(stale.is_empty(), "{tag}: {id}: keyed by older numbers: {stale:?}");
            }
        }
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
        (
            "es",
            "terms:\n  quest: {lead: \"Misión: \", before: \"Etapa \", middle: \", \", stop: \". \", reward: \"Premio: \", count: [\" (\", \")\"]}\ncards:\n  stinkyscape-007:\n    base: \"x\\nMisión: etapa 1, A. B. Premio: C.\\nMisión: Etapa 2, A. B. Premio: {finds}.\\nMisión: Etapa 3, A. B. Premio: C.\"",
            "\"Misión: etapa 1, A. B. Premio: C.\" is not in the form of terms.quest",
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

/// R9602000: a name that is part of another word would link a card the English does not name. A plural the English
/// spells without linking ("Corrupted Processes") names its card all the same.
#[test]
fn r9602000_a_face_links_no_card_its_english_does_not_name() {
    let of = |card: &str, name: &str, own: &str, other: &str| -> Vec<String> {
        let yaml = format!(
            "terms:\n  radiantName: \"{{name}}เรืองรอง\"\ncards:\n  {other}:\n    name: {name}\n  {card}:\n    base: \"{own}\""
        );
        let source = parse("th", &yaml).expect("a language");
        problems("th", &source)
            .into_iter()
            .filter(|line| line.contains("which its English does not name"))
            .collect()
    };
    let armored = "เปิดใช้: ฮีโร่ของคุณได้รับพลังชีวิต";
    assert_eq!(
        of("infiniteassault-143", "พลัง", armored, "infiniteassault-143-1"),
        Vec::<String>::new(),
        "its English spells the plural"
    );
    let [inside] = of("classic-032", "พลัง", armored, "core-t-felinor")
        .try_into()
        .expect("one problem");
    assert!(inside.contains("links Felinor Token"), "{inside}");
}

#[test]
fn a_short_form_names_cards_as_the_language_does() {
    let mut problems = Vec::new();
    for (tag, path) in sources() {
        let source = parse(&tag, &read(&path)).expect("a language");
        problems.extend(short_name_problems(&tag, &source));
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));

    let english = "Costs ({discount}) less each turn.\nSummon {turrets|Radiant Turret|Radiant Turrets}, {armories|Radiant Armory|Radiant Armories}, a Radiant Vain Crystal, Blackclaw and Ghostwing where each fits best.";
    let of = |own: &str| {
        let sentences = json!({ english: own });
        let yaml = format!("sentences: {sentences}\ncards:\n  vainglorious-188:\n    name: ปีกผี\n");
        short_name_problems("th", &parse("th", &yaml).expect("a language"))
    };
    assert_eq!(of("อัญเชิญปีกผี"), Vec::<String>::new());
    let [other] = of("อัญเชิญปีกวิญญาณ").try_into().expect("one problem");
    assert!(other.contains("names Ghostwing but not as"), "{other}");
}

/// Wordings a review of the Thai corrected stay corrected, and stand where the English does say them.
#[test]
fn a_wording_that_said_another_rule_is_caught() {
    for (card, face, own, caught) in [
        ("classicplus-t-ai-09", FaceKind::Base, "ที่เล็งยูนิตฝ่ายเรากับคุณ", true),
        ("vainglorious-101", FaceKind::Radiant, "คุณต่อรองราคาได้", true),
        (
            "classicplus-019-1",
            FaceKind::Base,
            "เฉพาะยูนิตในเลนนี้เท่านั้นที่โจมตีได้",
            true,
        ),
        (
            "stinkyscapeplus-099",
            FaceKind::Base,
            "จั่วการ์ดบนสนามที่ค่าร่ายสูงที่สุด",
            true,
        ),
        ("felinorsvshumans-111", FaceKind::Radiant, "แล้วรับอีกหนึ่งอย่าง", true),
        ("vainglorious-080-3", FaceKind::Base, "โดยเลือกใบหายากก่อน", true),
        (
            "classicplus-019",
            FaceKind::Base,
            "ทำเสียงคำรามศึกของขี้แพ้เลนกลางซ้ำ",
            true,
        ),
        ("stinkyscape-081", FaceKind::Base, "ค้นพบอาวุธหายาก", false),
        ("classic-018", FaceKind::Base, "การ์ดทุกใบบนสนามที่มีค่าร่ายเท่านั้น", true),
        ("classic-064", FaceKind::Base, "จั่วจำนวนเท่านั้น", false),
        (
            "stinkyscapeplusplus-003",
            FaceKind::Base,
            "ชิ้นส่วนยานอวกาศที่ไม่ใช่อาวุธค่าร่าย ({cost})",
            true,
        ),
        (
            "stinkyscapeplus-104",
            FaceKind::Base,
            "เป็นใบที่ค่าร่ายสูงกว่า ({step})",
            true,
        ),
        (
            "infiniteassault-234",
            FaceKind::Base,
            "ที่ค่าร่ายต่ำกว่า ({step})",
            true,
        ),
        (
            "infiniteassault-234",
            FaceKind::Base,
            "ที่ค่าร่ายต่ำกว่าเดิม ({step})",
            false,
        ),
        (
            "vainglorious-185",
            FaceKind::Base,
            "ยูนิตมีเกราะ +{armor} และทำลายไม่ได้ถ้ามีเพื่อนในเลน",
            true,
        ),
        (
            "vaingloriousplus-006",
            FaceKind::Radiant,
            "ถ้ามีระยะไกล มันโจมตีจากมือได้หนึ่งครั้ง",
            true,
        ),
        (
            "meditativeplus-009",
            FaceKind::Base,
            "เพิ่มเวทมนตร์ที่สร้างความเสียหายแบบสุ่มหนึ่งใบและเวทมนตร์สนามแบบสุ่มหนึ่งใบเข้ามือ",
            true,
        ),
        (
            "meditative-069",
            FaceKind::Base,
            "เนรเทศการ์ดแบบสุ่มที่ละ {exiles} ใบ",
            true,
        ),
        (
            "felinorsvshumans-061",
            FaceKind::Base,
            "เป็นตัวที่ค่าร่ายลดลง ({step})",
            true,
        ),
        (
            "stinkyscapeplus-103",
            FaceKind::Base,
            "เป็นใบที่ค่าร่ายเพิ่มขึ้น ({step})",
            true,
        ),
        (
            "meditative-019",
            FaceKind::Base,
            "แล้ว ({lossAfter}) ในเทิร์นถัดไป",
            true,
        ),
        (
            "meditative-019",
            FaceKind::Base,
            "แล้ว ({lossAfter}) ในเทิร์นถัดจากนั้น",
            false,
        ),
        (
            "vainglorious-201",
            FaceKind::Base,
            "เพิ่มเวทมนตร์สร้างความเสียหายแบบสุ่มหนึ่งใบเข้ามือ",
            true,
        ),
        (
            "felinorsvshumans-103",
            FaceKind::Base,
            "เพิ่มเวทมนตร์ที่คุณมีมานาพอร่ายแบบสุ่มหนึ่งใบเข้ามือ",
            true,
        ),
        (
            "stinkyscape-136",
            FaceKind::Base,
            "เพิ่มเวทมนตร์แบบสุ่ม {spells} ใบที่สร้างความเสียหายได้เข้ามือ",
            false,
        ),
        (
            "stinkyscapeplus-t-terminus-starship-ark-of-ashes",
            FaceKind::Base,
            "จำศีลจนกว่าจะปล่อยยาน ปล่อยเองไม่ได้",
            true,
        ),
        (
            "stinkyscapeplus-t-terminus-starship-ark-of-ashes",
            FaceKind::Base,
            "จำศีลจนกว่าจะปล่อยยาน คุณสั่งปล่อยเองไม่ได้",
            false,
        ),
        ("vainglorious-191", FaceKind::Base, "ไม่ถ่าย 40% หรือทั้งหมด", true),
        (
            "felinorsvshumans-114",
            FaceKind::Base,
            "การ์ดมนุษย์และเผ่าแมวแบบเรียบง่ายทุกใบ",
            true,
        ),
    ] {
        let english = &CATALOG[card].face(face).text;
        assert_eq!(!misread("th", english, own).is_empty(), caught, "{card}: {own}");
        assert_eq!(misread("es", english, own), Vec::<&str>::new());
    }
}

/// Spanish and French wrote a few lines two ways before this was checked, and French agrees with what a line is on:
/// "Colossal" or "Colossale", and "{damage|dégât|dégâts}" only where the damage can be 1.
const TWO_WORDINGS: &[&str] = &["es", "fr"];

/// Each English line of a face that `source` says in more than one way (docs/i18n.md: the same English phrase is
/// always the same translation).
fn reworded(source: &Source) -> Vec<String> {
    let mut said: IndexMap<&str, (&str, &str)> = IndexMap::new();
    let mut found = Vec::new();
    for (id, entry) in &source.cards {
        let Some(card) = CATALOG.get(id).filter(|card| entry.age(card) == Age::Current) else {
            continue;
        };
        for face in FACES {
            let own = entry.face(face).map_or("", String::as_str);
            for (english, own) in card.face(face).text.split('\n').zip(own.split('\n')) {
                if own.is_empty() {
                    continue;
                }
                let (first, wording) = *said.entry(english).or_insert((id, own));
                if wording != own {
                    found.push(format!(
                        "{id} {face}: says {english:?} as {own:?}, {first} as {wording:?}"
                    ));
                }
            }
        }
    }
    found
}

#[test]
fn a_line_with_the_same_english_reads_the_same_on_every_card() {
    for (tag, path) in sources() {
        if TWO_WORDINGS.contains(&tag.as_str()) {
            continue;
        }
        let source = parse(&tag, &read(&path)).expect("a language");
        assert_eq!(reworded(&source), Vec::<String>::new(), "{tag}");
    }
    let yaml = "cards:\n  stinkyscapeplusplus-002:\n    base: \"ก\\nข\"\n  stinkyscapeplusplus-003:\n    base: \"ก\\nค\"";
    let two = reworded(&parse("th", yaml).expect("a language"));
    assert_eq!(two.len(), 1, "{two:?}");
    assert!(two[0].starts_with("stinkyscapeplusplus-003 base"), "{two:?}");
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

/// R10101000: a term a translation has no word for, so it cannot be bold there: the language, the card, the
/// term and why. A spelling comes before a row here, and a row before other words on the card.
const UNMARKED: &[(&str, &str, &str, &str)] = &[
    (
        "zh-CN",
        "battlegrounds-029",
        "Fuse",
        "it counts the Pieces in your Starship, with no verb",
    ),
    (
        "zh-CN",
        "stinkyscape-133",
        "Fuse",
        "it counts the Pieces in your Starship, with no verb",
    ),
    (
        "zh-CN",
        "stinkyscapeplus-086",
        "Steal",
        "a stat point is taken, not control of a card (R1303)",
    ),
    (
        "zh-TW",
        "stinkyscapeplus-086",
        "Steal",
        "a stat point is taken, not control of a card (R1303)",
    ),
    (
        "es",
        "meditativeplus-004",
        "Choose one",
        "its short form lists the choices alone",
    ),
    (
        "th",
        "stinkyscape-131",
        "Starship",
        "launching a Starship is one word in Thai, bold as Launch",
    ),
    (
        "th",
        "stinkyscape-144",
        "Starship",
        "launching a Starship is one word in Thai, bold as Launch",
    ),
    (
        "th",
        "stinkyscape-t-ai-05",
        "Starship",
        "launching a Starship is one word in Thai, bold as Launch",
    ),
    (
        "th",
        "stinkyscapeplus-075",
        "Starship",
        "launching a Starship is one word in Thai, bold as Launch",
    ),
    (
        "th",
        "stinkyscapeplus-087",
        "Starship",
        "launching a Starship is one word in Thai, bold as Launch",
    ),
    (
        "th",
        "stinkyscapeplus-142",
        "Starship",
        "launching a Starship is one word in Thai, bold as Launch",
    ),
];

/// A term the English of a face marks and its translation does not.
#[derive(Debug, PartialEq, Eq)]
struct Gap {
    card: String,
    term: String,
    /// The face and its text, for whoever reads the failure.
    at: String,
}

fn drawn(id: &str, face: FaceKind, tag: &str, language: Option<&Language>) -> FaceModel {
    let source = json!({ "defId": id, "radiant": face == FaceKind::Radiant });
    face_of(
        &json!({ "call": "card", "locale": tag, "source": source }),
        language,
    )
}

/// Every gap on the cards of `ids`, whose faces `tongue` draws. A face that reads in English, and a term the
/// language has no label or rule for, are none (R9599000).
fn gaps<'a>(
    tag: &str,
    ids: impl Iterator<Item = &'a String>,
    tongue: Tongue<'_>,
    language: Option<&Language>,
) -> Vec<Gap> {
    let mut out = Vec::new();
    for id in ids {
        for face in FACES {
            let (english, own) = (drawn(id, face, "en", None), drawn(id, face, tag, language));
            let texts: [(&str, Option<&RichText>, Option<&RichText>); 2] = [
                ("text", Some(&english.text), Some(&own.text)),
                ("short", english.short.as_ref(), own.short.as_ref()),
            ];
            for (part, english, own) in texts {
                let (Some(english), Some(own)) = (english, own) else {
                    continue;
                };
                if english.full == own.full {
                    continue;
                }
                let marked = terms_marked(&own.spans);
                for term in terms_marked(&english.spans) {
                    let words = entry(term).expect("a term");
                    if !marked.contains(&term) && tongue.glossary(words.clone()) != words {
                        out.push(Gap {
                            card: id.clone(),
                            term: term.to_string(),
                            at: format!("{face} {part}: {:?} for {:?}", own.full, english.full),
                        });
                    }
                }
            }
        }
    }
    out
}

fn language_gaps(tag: &str, source: &Source) -> Vec<Gap> {
    jackioh_cards::register_all();
    let language = Language::parse(&render(tag, source, &CATALOG)).expect("a language");
    let ids = source.cards.keys().filter(|id| CATALOG.contains_key(id.as_str()));
    gaps(tag, ids, Tongue::Other(&language), Some(&language))
}

/// The gaps with no row in `rows`, then the rows with no gap. A card whose words are out of date reads in
/// English and proves nothing of its rows.
fn unexplained(
    tag: &str,
    source: Option<&Source>,
    gaps: &[Gap],
    rows: &[(&str, &str, &str, &str)],
) -> Vec<String> {
    let rows: Vec<_> = rows.iter().filter(|(of, ..)| *of == tag).collect();
    let missing = gaps
        .iter()
        .filter(|gap| {
            !rows
                .iter()
                .any(|(_, card, term, _)| gap.card == *card && gap.term == *term)
        })
        .map(|gap| format!("{tag} {}: {} is not marked on the {}", gap.card, gap.term, gap.at));
    let current = |id: &str| {
        let age = |source: &Source| Some(source.cards.get(id)?.age(CATALOG.get(id)?));
        source.is_none_or(|source| age(source) == Some(Age::Current))
    };
    let spare = rows
        .iter()
        .filter(|(_, card, term, _)| {
            current(card) && !gaps.iter().any(|gap| gap.card == *card && gap.term == *term)
        })
        .map(|(_, card, term, _)| format!("{tag} {card}: {term} is marked, so its row in UNMARKED goes"));
    missing.chain(spare).collect()
}

#[test]
fn r10101000_every_keyword_the_english_marks_is_marked_in_every_language() {
    jackioh_cards::register_all();
    let chinese = gaps("zh-CN", CATALOG.keys(), Tongue::Chinese, None);
    let mut problems = unexplained("zh-CN", None, &chinese, UNMARKED);
    for (tag, path) in sources() {
        let source = parse(&tag, &read(&path)).unwrap_or_else(|error| panic!("{error}"));
        let gaps = language_gaps(&tag, &source);
        problems.extend(unexplained(&tag, Some(&source), &gaps, UNMARKED));
    }
    assert!(
        problems.is_empty(),
        "{} to fix: list the words the card uses under terms.spellings (zh-CN: the term's aliases), or a row with \
         its reason in UNMARKED\n{}",
        problems.len(),
        problems.join("\n")
    );
}

/// R9599000: a card whose English changed, and a term with no label or no rule here, ask for no spelling.
#[test]
fn r10101000_an_outdated_entry_or_a_term_without_words_owes_no_spelling() {
    let rule = "Enemies must attack Taunt units first";
    let of = |terms: &str, from: &str| -> Source {
        let yaml = format!(
            "terms:\n  glossary: {{ {terms} }}\nsentences:\n  {rule}: Atacala primero\ncards:\n  core-019:\n{from}    base: \"Desafía\\nAl final del turno: Cúrala.\"\n"
        );
        parse("es", &yaml).unwrap_or_else(|error| panic!("{error}"))
    };
    let found = |source: &Source| -> Vec<(String, String)> {
        language_gaps("es", source)
            .into_iter()
            .map(|gap| (gap.card, gap.term))
            .collect()
    };
    let current = of("Taunt: Provocar", "");
    let taunt = ("core-019".to_string(), "Taunt".to_string());
    assert!(found(&current).contains(&taunt), "{:?}", found(&current));
    assert!(
        found(&current).iter().all(|gap| *gap == taunt),
        "End of turn has no label"
    );
    assert!(
        found(&of("End of turn: Al terminar", "")).is_empty(),
        "nor a rule here"
    );
    let old = of("Taunt: Provocar", "    from: \"00000000-00000000\"\n");
    assert!(found(&old).is_empty(), "its card reads in English");

    let row = [("es", "core-019", "Taunt", "a reason")];
    let gaps = language_gaps("es", &current);
    assert!(unexplained("es", Some(&current), &gaps, &row).is_empty());
    assert!(!unexplained("es", Some(&current), &gaps, &[]).is_empty());
    let [spare] = unexplained("es", Some(&current), &[], &row)
        .try_into()
        .expect("one problem");
    assert!(spare.contains("its row in UNMARKED goes"), "{spare}");
    assert!(
        unexplained("es", Some(&old), &[], &row).is_empty(),
        "nor does its row fail"
    );
    assert!(
        unexplained("tr", Some(&current), &[], &row).is_empty(),
        "another language's"
    );
}

#[test]
fn r10101000_a_spelling_that_is_blank_or_repeated_is_a_fault() {
    let of = |list: &str| {
        let yaml = format!("terms:\n  glossary:\n    Exile: Exiliar\n  spellings:\n    Exile: {list}\n");
        problems(
            "es",
            &parse("es", &yaml).unwrap_or_else(|error| panic!("{error}")),
        )
    };
    assert_eq!(of("[exilia, Exilia]"), Vec::<String>::new());
    for bad in ["[\"\"]", "[\"exilia \"]", "[exilia, exilia]", "[Exiliar]"] {
        let found = of(bad);
        assert!(
            found.iter().any(|line| line.contains("terms.spellings")),
            "{bad}: {found:?}"
        );
    }
    assert!(!of("exilia").is_empty(), "a word where a list belongs");
    // R9599000: a term there no longer is keeps its spellings in the file, and out of the export.
    let gone = parse("es", "terms:\n  spellings:\n    Exlie: [x]\n    Exile: [y]").expect("a language");
    assert_eq!(problems("es", &gone), Vec::<String>::new());
    assert_eq!(unknown_terms(&gone), [(SPELLINGS, "Exlie")]);
    let shipped: Value = serde_json::from_str(&render("es", &gone, &CATALOG)).expect("JSON");
    assert_eq!(shipped["terms"], json!({ "spellings": { "Exile": ["y"] } }));
}
