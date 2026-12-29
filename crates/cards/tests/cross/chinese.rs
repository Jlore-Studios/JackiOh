//! ME-CN, R1303: the Chinese tables against the catalog. `chinese.json` holds every card's and token's name
//! and both faces in Simplified Chinese, plus the preview labels (R280) of a card with `preview`, as
//! `crates/tools/tests/export_card_text.rs` writes them from `zh` in `crates/cards/card-text.yaml`;
//! `chinese-terms.json` holds the frame's words. Like `flavour.json` (R660) and as the client draws them
//! (R1301), they are presentation: an edit is no patch.
//!
//! R1302: every face meets the Chinese house style (`card_text::cjk_failures`), params filled in.

use indexmap::{IndexMap, IndexSet};
use jackioh_cards::{CATALOG, chinese_json, scripts_of};
use jackioh_engine::testkit::*;
use jackioh_engine::{FaceKind, Rarity, Tag, fill_params, param_placeholders};
use serde_json::{Map, Value};

use super::card_text::{LABELS, chinese_keyword_label, chinese_terms, cjk_failures};
use super::sidecar;

const FIELDS: &[&str] = &["name", "base", "radiant", "previews"];

const FACES: [FaceKind; 2] = [FaceKind::Base, FaceKind::Radiant];

const HEARTHSTONE_WORDS: &[(&str, &str)] = &[
    ("Cry", "战吼"),
    ("Death", "亡语"),
    ("Taunt", "嘲讽"),
    ("Rush", "突袭"),
    ("Charge", "冲锋"),
    ("Divine Shield", "圣盾"),
    ("Lifesteal", "吸血"),
    ("Reborn", "复生"),
    ("Poisonous", "剧毒"),
    ("Windfury", "风怒"),
    ("Discover", "发现"),
    ("Cast on draw", "抽到时施放"),
    ("Spell Damage", "法术伤害"),
    ("Echo", "回响"),
    ("The Coin", "幸运币"),
];

/// The set's own words: the tuning verbs print as Buff and Nerf (R1320, R386), the library as the deck (R366).
const SET_WORDS: &[(&str, &str)] = &[
    ("Radiant", "光辉"),
    ("Tribute", "献祭"),
    ("deck", "牌库"),
    ("Buff", "强化"),
    ("Nerf", "削弱"),
    ("Lock", "锁定"),
    ("Plague Counter", "瘟疫指示物"),
    ("Brittle", "易碎"),
    ("Animated", "活化"),
    ("Token", "衍生物"),
    ("CN", "中国"),
    ("Felinor", "猫族"),
    ("Human", "人类"),
    ("Allure", "迷惑"),
    ("Allured", "迷惑"),
    ("permanent", "永久物"),
    ("permanents", "永久物"),
    ("Permanents", "永久物"),
    ("Replenish", "复原"),
    ("replenish", "复原"),
    ("Redirect", "转移"),
    ("Steal", "夺取"),
    ("steal", "夺取"),
    ("steals", "夺取"),
    ("stolen", "夺取"),
    ("Vanilla", "白板化"),
    ("Once Per Game", "每局一次"),
    ("End of turn", "回合结束时"),
];

/// Faces whose English uses a term in another sense, so they owe its Chinese word nothing: Astrophage (S+ #86)
/// steals a stat point, not control of a card. An entry whose faces no longer need it fails the test.
const TERM_IN_ANOTHER_SENSE: [(&str, &str); 1] = [("stinkyscapeplus-086", "steal")];

/// R1303: old words no face holds in any clause. A set word's row asks only that a face hold it somewhere, so
/// a face with two clauses could keep the old word in one.
const RETIRED_WORDS: [&str; 3] = ["诱惑", "永久牌", "重定向"];

fn table() -> IndexMap<String, Map<String, Value>> {
    sidecar(chinese_json(), "crates/cards/chinese.json")
}

fn text<'a>(entry: &'a Map<String, Value>, field: &str) -> &'a str {
    entry.get(field).and_then(Value::as_str).unwrap_or("")
}

fn face_field(face: FaceKind) -> &'static str {
    match face {
        FaceKind::Base => "base",
        FaceKind::Radiant => "radiant",
    }
}

fn with_texts(card: &CardDef, base: &str, radiant: &str) -> CardDef {
    let mut def = card.clone();
    def.base.text = base.to_string();
    def.radiant.text = radiant.to_string();
    def
}

fn chinese_face(card: &CardDef, entry: &Map<String, Value>, face: FaceKind) -> String {
    fill_params(&with_texts(card, text(entry, "base"), text(entry, "radiant")), face, None)
}

fn filled(card: &CardDef, template: &str, face: FaceKind) -> String {
    fill_params(&with_texts(card, template, template), face, None)
}

fn keys_of(text: &str) -> (IndexSet<String>, bool) {
    let placeholders = param_placeholders(text);
    let agreeing = placeholders.iter().any(|p| p.one.is_some() || p.many.is_some());
    let mut keys: IndexSet<String> = placeholders.into_iter().map(|p| p.key).collect();
    keys.sort();
    (keys, agreeing)
}

fn names_word(text: &str, phrase: &str) -> bool {
    let edge = |c: Option<char>| c.is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '\'' || c == '-'));
    text.match_indices(phrase)
        .any(|(at, _)| edge(text[..at].chars().next_back()) && edge(text[at + phrase.len()..].chars().next()))
}

/// R1303, R279: `text` with the names of the cards its card names (`refs`) blanked, each linked as R279
/// does, so a term inside a name ("Shadow Word Death" holds "Death") asks its face for no Chinese term: the
/// name is held to its Chinese name instead (`r1303_each_card_a_text_names_appears_by_its_chinese_name`).
fn without_named_cards(card: &CardDef, text: &str) -> String {
    let mut names: Vec<&str> = card
        .refs
        .iter()
        .flatten()
        .filter_map(|id| CATALOG.get(id.as_str()))
        .flat_map(|named| [named.name.as_str(), named.name.split(" (").next().unwrap_or("")])
        .filter(|name| !name.is_empty())
        .collect();
    names.sort_by_key(|name| std::cmp::Reverse(name.len()));
    let edge = |c: Option<char>| c.is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '\'' || c == '-'));
    let mut out = text.to_string();
    for name in names {
        let mut from = 0;
        while let Some(offset) = out[from..].find(name) {
            let at = from + offset;
            let mut end = at + name.len();
            if out[end..].starts_with('s') && edge(out[end + 1..].chars().next()) {
                end += 1;
            }
            if edge(out[..at].chars().next_back()) && edge(out[end..].chars().next()) {
                out.replace_range(at..end, &" ".repeat(end - at));
            }
            from = end;
        }
    }
    out
}

fn missing_terms(card: &CardDef, english: &str, chinese: &str) -> Vec<(&'static str, &'static str)> {
    let english = without_named_cards(card, english);
    HEARTHSTONE_WORDS
        .iter()
        .chain(SET_WORDS)
        .filter(|(term, word)| names_word(&english, term) && !chinese.contains(word))
        .copied()
        .collect()
}

/// A name with its closing edition cut off, as R279 does: "混沌召唤（核心版）" is "混沌召唤".
fn without_edition(name: &str) -> &str {
    for (open, close) in [('（', '）'), ('(', ')')] {
        if name.ends_with(close)
            && let Some(at) = name.rfind(open)
        {
            return name[..at].trim_end();
        }
    }
    name
}

/// Previewed cards from before R9023000 whose label words its face otherwise ("the Unit stuffed into it" for
/// "this"), so their value prints at the text's end. The list only shrinks: a card whose label is fixed fails it.
const LABEL_NOT_IN_ITS_FACE: [&str; 3] = ["stinkyscape-135-1", "stinkyscapeplus-042", "stinkyscapeplus-123"];

/// Every preview label a previewed card's view carries, by face: in hand and, for a permanent, face up in
/// play (Combo-Index's grade shows on the field only, R372).
fn preview_labels(id: &str) -> Vec<(FaceKind, String)> {
    let card = &CATALOG[id];
    let mut out: Vec<(FaceKind, String)> = Vec::new();
    for face in FACES {
        let radiant = face == FaceKind::Radiant;
        let libraries = json!(["core-019", "core-019", "core-019"]);
        let mut views: Vec<Value> = Vec::new();
        let s = super::scenario(json!({
            "p1": { "hand": [{ "def": id, "radiant": radiant }, "core-010"], "library": libraries },
            "p2": { "library": libraries, "field": ["core-019"] },
        }));
        let view = serde_json::to_value(s.view(PlayerId::P1)).expect("a view serializes");
        views.extend(view["you"]["hand"].as_array().cloned().unwrap_or_default());
        if card.type_ != CardType::Spell {
            let row = if card.type_ == CardType::Unit { "field" } else { "backrow" };
            let s = super::scenario(json!({
                "p1": { row: [{ "def": id, "radiant": radiant, "faceUp": true }], "library": libraries },
                "p2": { "library": libraries, "field": ["core-019"] },
            }));
            let view = serde_json::to_value(s.view(PlayerId::P1)).expect("a view serializes");
            for pile in ["units", "backrow"] {
                views.extend(view["you"][pile].as_array().cloned().unwrap_or_default());
            }
        }
        for shown in views {
            for entry in shown["preview"].as_array().cloned().unwrap_or_default() {
                let label = entry["label"].as_str().unwrap_or("").to_string();
                if !out.contains(&(face, label.clone())) {
                    out.push((face, label));
                }
            }
        }
    }
    out
}

mod r1303_the_chinese_tables {
    use super::*;

    #[test]
    fn r1303_every_key_is_a_catalog_entry_and_every_entry_has_a_key() {
        let sidecar = table();
        let strangers: Vec<&String> =
            sidecar.keys().filter(|id| !CATALOG.contains_key(id.as_str())).collect();
        assert_eq!(strangers, Vec::<&String>::new());
        let without: Vec<&String> = CATALOG.keys().filter(|id| !sidecar.contains_key(id.as_str())).collect();
        assert_eq!(without, Vec::<&String>::new());
        assert!(sidecar.keys().eq(CATALOG.keys()));
    }

    #[test]
    fn r1303_an_entry_is_a_name_and_two_faces_with_previews_exactly_where_the_script_declares_preview() {
        jackioh_cards::register_all();
        let previewed: Vec<String> = scripts_of()
            .into_iter()
            .filter(|(_, scripts)| scripts.base.preview.is_some() || scripts.radiant.preview.is_some())
            .map(|(id, _)| id)
            .collect();
        let mut problems: Vec<String> = Vec::new();
        for (id, entry) in table() {
            let Some(card) = CATALOG.get(id.as_str()) else {
                continue;
            };
            for field in entry.keys() {
                if !FIELDS.contains(&field.as_str()) {
                    problems.push(format!("{id}: unknown field \"{field}\""));
                }
            }
            for field in ["name", "base", "radiant"] {
                match entry.get(field).and_then(Value::as_str) {
                    None => problems.push(format!("{id}: {field} is not a string")),
                    Some(value) if value.trim() != value => {
                        problems.push(format!("{id}: {field} has space at an end"))
                    }
                    Some(_) => {}
                }
            }
            if text(&entry, "name").is_empty() {
                problems.push(format!("{id}: the name is empty"));
            }
            for face in FACES {
                let english = &card.face(face).text;
                let chinese = text(&entry, face_field(face));
                if english.is_empty() != chinese.is_empty() {
                    problems.push(format!("{id} {face}: empty on one side only"));
                }
                if english.split('\n').count() != chinese.split('\n').count() {
                    problems.push(format!("{id} {face}: not one Chinese line per English line"));
                }
            }
            let previews = entry.get("previews");
            if previews.is_some() != previewed.contains(&id) {
                problems.push(format!(
                    "{id}: previews {:?}, preview declared {}",
                    previews.is_some(),
                    previewed.contains(&id)
                ));
            }
            if let Some(previews) = previews {
                match previews.as_object() {
                    None => problems.push(format!("{id}: previews is not an object")),
                    Some(previews) => {
                        for (label, chinese) in previews {
                            if !chinese
                                .as_str()
                                .is_some_and(|value| !value.is_empty() && value.trim() == value)
                            {
                                problems
                                    .push(format!("{id}: the preview \"{label}\" is not a trimmed string"));
                            }
                        }
                    }
                }
            }
        }
        assert_eq!(problems, Vec::<String>::new());
    }

    /// R280's labels in Chinese. A key is the English label with the face's `{key}`s for numbers, its value the
    /// Chinese label the same way (R386: a tuned number moves in both).
    #[test]
    fn r1303_every_preview_label_a_view_carries_has_a_chinese_label_in_the_chinese_face() {
        jackioh_cards::register_all();
        let sidecar = table();
        let mut problems: Vec<String> = Vec::new();
        for (id, entry) in &sidecar {
            let Some(previews) = entry.get("previews").and_then(Value::as_object) else {
                continue;
            };
            let card = &CATALOG[id.as_str()];
            let mut unused: IndexSet<&String> = previews.keys().collect();
            for (face, label) in preview_labels(id) {
                let found = previews.iter().find(|(key, _)| filled(card, key, face) == label);
                let Some((key, chinese)) = found else {
                    problems.push(format!("{id} {face}: no Chinese for the label \"{label}\""));
                    continue;
                };
                unused.shift_remove(key);
                let chinese = filled(card, chinese.as_str().unwrap_or(""), face);
                if !chinese_face(card, entry, face).contains(&chinese) {
                    problems.push(format!("{id} {face}: \"{chinese}\" is not in the Chinese face"));
                }
            }
            // R2476000: a label shown only in a state the plain views never reach (Classic+ #34's chosen line,
            // an Asteroid's pool rider) is held to the same two texts on some face.
            for key in unused {
                let chinese = previews[key.as_str()].as_str().unwrap_or("");
                let faithful = FACES.iter().any(|&face| {
                    fill_params(card, face, None).contains(&filled(card, key, face))
                        && chinese_face(card, entry, face).contains(&filled(card, chinese, face))
                });
                if !faithful {
                    problems.push(format!("{id}: no view carries the label \"{key}\""));
                }
            }
            // A Chinese label may print a number its English leaves out (C+ #74's "每打出{plays}张牌"), if declared.
            let declared: Vec<&str> = card.params.iter().flatten().map(|param| param.key.as_str()).collect();
            for (key, chinese) in previews {
                let written = keys_of(key).0.into_iter().chain(keys_of(chinese.as_str().unwrap_or("")).0);
                for written in written.filter(|written| !declared.contains(&written.as_str())) {
                    problems.push(format!(
                        "{id}: \"{key}\" writes {{{written}}}, which the card does not declare"
                    ));
                }
            }
        }
        assert_eq!(problems, Vec::<String>::new());
    }

    /// R280: a label its face never prints, one letter's case apart included, puts its value at the text's end.
    /// The labels no plain view reaches are held to the English face by the test above.
    #[test]
    fn r9023000_every_preview_label_a_view_carries_is_in_its_english_face() {
        jackioh_cards::register_all();
        let mut problems: Vec<String> = Vec::new();
        for (id, entry) in table() {
            if !entry.contains_key("previews") {
                continue;
            }
            let mut strays = preview_labels(&id);
            strays.retain(|(face, label)| {
                !fill_params(&CATALOG[id.as_str()], *face, None).contains(label.as_str())
            });
            if LABEL_NOT_IN_ITS_FACE.contains(&id.as_str()) {
                if strays.is_empty() {
                    problems.push(format!("{id}: its label is in its face now: take it off the list"));
                }
                continue;
            }
            for (face, label) in strays {
                problems.push(format!("{id} {face}: \"{label}\" is not in the English face"));
            }
        }
        assert_eq!(problems, Vec::<String>::new());
    }

    #[test]
    fn r1303_each_face_writes_exactly_its_english_faces_keys_and_no_agreeing_form() {
        let mut problems: Vec<String> = Vec::new();
        for (id, entry) in table() {
            let Some(card) = CATALOG.get(id.as_str()) else {
                continue;
            };
            for face in FACES {
                let (english, _) = keys_of(&card.face(face).text);
                let (chinese, agreeing) = keys_of(text(&entry, face_field(face)));
                if english != chinese {
                    problems.push(format!("{id} {face}: writes {chinese:?}, its English {english:?}"));
                }
                if agreeing {
                    problems.push(format!("{id} {face}: writes an agreeing form"));
                }
            }
        }
        assert_eq!(problems, Vec::<String>::new());
    }

    /// R1303, R2511000: no two cards share a Chinese name; a Legacy card (Training Grounds #41–#60)
    /// is its Core card's name after the Legacy tag's word and a full-width colon.
    #[test]
    fn r1303_r2511000_names_are_unique() {
        let mut seen: IndexMap<String, IndexSet<String>> = IndexMap::new();
        for (id, entry) in table() {
            let name = text(&entry, "name").to_string();
            // R9249053: a Battlegrounds rewrite shares its original's name.
            if let Some(original) = CATALOG.get(id.as_str()).and_then(|def| def.look_of.as_ref()) {
                assert_eq!(name, text(&table()[original.as_str()], "name"), "{id}");
                continue;
            }
            seen.entry(name).or_default().insert(id);
        }
        let shared: Vec<(String, IndexSet<String>)> =
            seen.into_iter().filter(|(_, ids)| ids.len() > 1).collect();
        assert_eq!(shared, Vec::<(String, IndexSet<String>)>::new());
        assert_eq!(
            text(&table()["traininggrounds-041"], "name"),
            format!(
                "{}：{}",
                chinese_terms()["tags"]["Legacy"].as_str().unwrap(),
                text(&table()["core-002"], "name")
            )
        );
    }

    #[test]
    fn r1303_hearthstone_s_terms_are_used_where_it_has_them() {
        let terms = chinese_terms();
        for (path, word) in [
            (["keywords", "Taunt"], "嘲讽"),
            (["keywords", "Rush"], "突袭"),
            (["keywords", "Charge"], "冲锋"),
            (["keywords", "Divine Shield"], "圣盾"),
            (["keywords", "Lifesteal"], "吸血"),
            (["keywords", "Reborn"], "复生"),
            (["keywords", "Poisonous"], "剧毒"),
            (["keywords", "Windfury"], "风怒"),
            (["keywords", "Spell Damage"], "法术伤害"),
            (["labels", "Cry:"], "战吼："),
            (["labels", "Death:"], "亡语："),
            (["labels", "Cast on draw:"], "抽到时施放："),
        ] {
            assert_eq!(terms[path[0]][path[1]], word, "{path:?}");
        }
        for (term, word) in [("Discover", "发现"), ("Echo", "回响")] {
            assert_eq!(terms["glossary"][term]["label"], word, "{term}");
        }
        let sidecar = table();
        let coin = &sidecar["core-t-coin"];
        assert_eq!(CATALOG["core-t-coin"].name, "The Coin");
        assert_eq!(text(coin, "name"), "幸运币");
        let mut problems: Vec<String> = Vec::new();
        for (id, entry) in &sidecar {
            let Some(card) = CATALOG.get(id.as_str()) else {
                continue;
            };
            for face in FACES {
                let english = &card.face(face).text;
                let chinese = text(entry, face_field(face));
                for (term, word) in missing_terms(card, english, chinese) {
                    if !TERM_IN_ANOTHER_SENSE.contains(&(id.as_str(), term)) {
                        problems.push(format!("{id} {face}: says {term} but not {word}"));
                    }
                }
                for word in RETIRED_WORDS.iter().filter(|word| chinese.contains(*word)) {
                    problems.push(format!("{id} {face}: holds the old word {word}"));
                }
                for keyword in &card.face(face).keywords {
                    let word = chinese_keyword_label(keyword, &terms);
                    if !chinese.contains(&word) {
                        problems.push(format!("{id} {face}: prints {keyword:?} but not {word}"));
                    }
                }
            }
        }
        for (id, term) in TERM_IN_ANOTHER_SENSE {
            let needed = FACES.iter().any(|&face| {
                let english = &CATALOG[id].face(face).text;
                let chinese = text(&sidecar[id], face_field(face));
                missing_terms(&CATALOG[id], english, chinese).iter().any(|(missing, _)| *missing == term)
            });
            if !needed {
                problems.push(format!("{id}: no face needs its exemption from {term}: take it off the list"));
            }
        }
        assert_eq!(problems, Vec::<String>::new());
    }

    /// R1303: each set word's old Chinese is caught, and a row whose term has a glossary entry asks for the
    /// word the rule list is titled with, so the check and the list cannot part.
    #[test]
    fn r1303_a_set_word_s_old_chinese_is_caught() {
        let card = &CATALOG["core-001"];
        for (term, english, old, new) in [
            ("Allure", "Allure it.", "诱惑它。", "迷惑它。"),
            ("Allured", "It is Allured.", "它被诱惑。", "它被迷惑。"),
            ("permanent", "Freeze a permanent.", "冻结一个永久牌。", "冻结一个永久物。"),
            ("permanents", "Freeze your permanents.", "冻结你的永久牌。", "冻结你的永久物。"),
            ("Replenish", "Replenish your mana.", "回复你的法力值。", "复原你的法力值。"),
            ("replenish", "Draw and replenish 2.", "抽牌并回复2点。", "抽牌并复原2点。"),
            ("Redirect", "Redirect the attack.", "将该攻击重定向。", "将该攻击转移。"),
            ("Steal", "Steal a card.", "偷取一张牌。", "夺取一张牌。"),
            ("steal", "Mark it and steal it.", "标记并偷取它。", "标记并夺取它。"),
            ("Vanilla", "Vanilla all enemies.", "白板所有敌人。", "白板化所有敌人。"),
            ("Once Per Game", "Once Per Game.", "每局对战一次。", "每局一次。"),
            ("End of turn", "End of turn: draw 1.", "回合结束：抽1张牌。", "回合结束时：抽1张牌。"),
        ] {
            let terms: Vec<&str> = missing_terms(card, english, old).iter().map(|(term, _)| *term).collect();
            assert_eq!(terms, [term], "{english} {old}");
            assert_eq!(missing_terms(card, english, new), Vec::new(), "{english} {new}");
        }
        let terms = chinese_terms();
        for (term, word) in SET_WORDS {
            if let Some(label) = terms["glossary"][*term]["label"].as_str() {
                assert_eq!(label, *word, "{term}");
            }
        }
    }

    #[test]
    fn r1303_the_terms_name_every_type_tag_rarity_keyword_and_label() {
        let terms = chinese_terms();
        let named = |group: &str| -> Vec<String> {
            let mut names: Vec<String> =
                terms[group].as_object().map(|words| words.keys().cloned().collect()).unwrap_or_default();
            names.sort();
            names
        };
        let all = |names: Vec<&str>| -> Vec<String> {
            let mut names: Vec<String> = names.into_iter().map(str::to_string).collect();
            names.sort();
            names
        };
        assert_eq!(named("types"), all(CardType::ALL.iter().map(|t| t.as_str()).collect()));
        assert_eq!(named("tags"), all(Tag::ALL.iter().map(|t| t.as_str()).collect()));
        assert_eq!(named("rarities"), all(Rarity::ALL.iter().map(|r| r.as_str()).collect()));
        let live: Vec<KeywordKind> =
            KeywordKind::ALL.iter().copied().filter(|kind| !KeywordKind::RETIRED.contains(kind)).collect();
        assert_eq!(named("keywords"), all(live.iter().map(|k| k.as_str()).collect()));
        assert_eq!(named("labels"), all(LABELS.to_vec()));
        let mut problems: Vec<String> = Vec::new();
        let plain =
            |value: &Value| value.as_str().is_some_and(|word| !word.is_empty() && word.trim() == word);
        for group in ["types", "tags", "rarities", "keywords", "labels"] {
            for (english, word) in terms[group].as_object().into_iter().flatten() {
                if !plain(word) {
                    problems.push(format!("{group} {english}"));
                }
            }
        }
        for word in ["radiant", "created", "allTribes"] {
            if !plain(&terms[word]) {
                problems.push(word.to_string());
            }
        }
        for (term, entry) in terms["glossary"].as_object().into_iter().flatten() {
            // R10101000: the other ways the card texts write the term, never its label again.
            let aliases = entry.get("aliases").map(|aliases| aliases.as_array().cloned().unwrap_or_default());
            let mut seen = IndexSet::from([&entry["label"]]);
            let fields = 2 + usize::from(aliases.is_some());
            if !plain(&entry["label"])
                || !plain(&entry["rule"])
                || entry.as_object().is_none_or(|e| e.len() != fields)
                || aliases.iter().any(Vec::is_empty)
                || aliases.iter().flatten().any(|alias| !plain(alias) || !seen.insert(alias))
            {
                problems.push(format!("glossary {term}"));
            }
        }
        for (english, label) in terms["labels"].as_object().into_iter().flatten() {
            if !label.as_str().is_some_and(|label| label.ends_with('：')) || !english.ends_with(':') {
                problems.push(format!("the label {english} does not end with \"：\""));
            }
        }
        let unique: IndexSet<&str> =
            terms["keywords"].as_object().into_iter().flatten().filter_map(|(_, w)| w.as_str()).collect();
        assert_eq!(unique.len(), live.len(), "two keywords share a word");
        assert_eq!(problems, Vec::<String>::new());
    }

    /// R1303, R279: a term inside a named card's name asks for no Chinese term, and outside a name still does.
    #[test]
    fn r1303_a_term_inside_a_name_the_face_names_asks_for_no_chinese_term_and_outside_one_it_does() {
        assert_eq!(CATALOG["core-t-rush"].name, "Rush Token");
        let mut naming = CATALOG["core-001"].clone();
        naming.refs = Some(vec!["core-t-rush".to_string()]);
        let mut plain = naming.clone();
        plain.refs = None;
        let chinese = "召唤一个冲锋兵。";
        let none: Vec<(&str, &str)> = Vec::new();
        assert_eq!(missing_terms(&naming, "Summon a Rush Token.", chinese), none);
        assert_eq!(
            missing_terms(&plain, "Summon a Rush Token.", chinese),
            [("Rush", "突袭"), ("Token", "衍生物")]
        );
        assert_eq!(missing_terms(&naming, "Summon a Rush Token. Give it Rush.", chinese), [("Rush", "突袭")]);
        assert!(!without_named_cards(&naming, "Summon two Rush Tokens.").contains("Rush"));
        assert_eq!(without_named_cards(&naming, "A Rush Tokenizer has Rush."), "A Rush Tokenizer has Rush.");
    }

    /// R279 in Chinese: a card the text names (`refs`) appears by its Chinese name.
    #[test]
    fn r1303_each_card_a_text_names_appears_by_its_chinese_name() {
        let sidecar = table();
        let mut problems: Vec<String> = Vec::new();
        for (id, card) in CATALOG.iter() {
            let entry = &sidecar[id.as_str()];
            for named in card.refs.iter().flatten() {
                let chinese = without_edition(text(&sidecar[named.as_str()], "name"));
                let english = CATALOG[named.as_str()].name.split(" (").next().unwrap_or("");
                let faces: Vec<FaceKind> = FACES
                    .into_iter()
                    .filter(|face| text(entry, face_field(*face)).contains(chinese))
                    .collect();
                if faces.is_empty() {
                    problems.push(format!("{id}: names {named} but no face says {chinese}"));
                }
                for face in FACES {
                    if card.face(face).text.contains(english) && !faces.contains(&face) {
                        problems.push(format!("{id} {face}: names {english} but not {chinese}"));
                    }
                }
            }
        }
        assert_eq!(problems, Vec::<String>::new());
    }

    #[test]
    fn r1302_every_chinese_face_meets_the_chinese_house_style() {
        let mut problems: Vec<String> = Vec::new();
        for (id, entry) in table() {
            let Some(card) = CATALOG.get(id.as_str()) else {
                continue;
            };
            for face in FACES {
                let chinese = chinese_face(card, &entry, face);
                for why in cjk_failures(&chinese, &card.face(face).keywords) {
                    problems.push(format!("{id} {face} {why}: {chinese}"));
                }
            }
        }
        assert_eq!(problems, Vec::<String>::new());
    }
}
