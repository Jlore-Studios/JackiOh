//! The keyword glossary, and rules text as tokens: plain text, and glossary terms the face prints in
//! bold (https://github.com/Jlore-Studios/JackiOh/blob/6d2a8ce687c8b72771ce77d1dd2c4516ea3f955f/docs/polish/6-cards.md, Surface B "Tokenizer"; R2098000, R5722000 for the tooltips).
//!
//! Every `rule` is reviewed data in a player's words (#133, `data/glossary.json`); each entry names its spec
//! `section` (§6.1 unit keywords, §6.2 triggers, §6.3 verbs, §5.2 Radiant, §19 Jlore Jlards' counts) and, if
//! the spec row is spelled differently, its `row`. `label` is what the tokenizer matches; `aliases` are other
//! spellings.
//!
//! A `"tip": false` row is a term whose label says what it does: matched and bold, but with no tooltip and
//! no glossary line. `entry` returns it with `tip` false; `glossary_for` leaves it out (R5722000).
//!
//! Matching is case-sensitive and longest-first over labels, aliases and plain spellings (which match like
//! terms but print plain, R910000), at a word boundary only ("Locking", "taunt" stay plain). A match extends
//! over a following ` <digits|X|♾️>` and then a `:`: "Cry:", "Armor 2", "Combo 2:", "Activate ♾️:" (R384).
//!
//! A text in another language (R10101000) matches its own spellings (`Tongue::spellings`) of the terms its
//! English marks, and no other word: "Elige una Unidad" is no Choose one. Its number may follow with no space
//! and its colon may be full-width ("护甲7", "战吼："); a script that writes no space between words has no
//! word boundary.
//!
//! Rules a player reads a ruling in: Flashback's play spends it (R783013, upheld by R3039001); Starship is a
//! tag since #3038 but the keyword kind stays for shipped snapshots (R3038000, R3038001), so its term keeps
//! its §6.1 row; Dormant is a status no effect reaches until the card awakens (R1839000), never again after
//! (R3039000). "Start of game" is no term: Heroic Power's Cry took its place (R3134002).

use jackioh_engine::wire::{Enchantment, KeywordKind};

use super::data::{GLOSSARY, GlossaryRow, PATTERNS};
use super::language::Tongue;
use super::refs::is_spaced;
use super::types::{FaceTuning, GlossaryEntry, TuneChange, Way};

pub fn row_of(id: &str) -> Option<&'static GlossaryRow> {
    GLOSSARY.iter().find(|row| row.id == id)
}

fn entry_of(row: &GlossaryRow) -> GlossaryEntry {
    GlossaryEntry {
        id: row.id.to_string(),
        label: row.label.to_string(),
        rule: row.rule.to_string(),
        section: row.section.to_string(),
        row: row.row.map(str::to_string),
        tip: row.tip,
    }
}

pub fn entry(id: &str) -> Option<GlossaryEntry> {
    row_of(id).map(entry_of)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Token {
    Text(String),
    Term { text: String, term: &'static str },
}

fn is_word_char(c: Option<&char>) -> bool {
    c.is_some_and(|c| c.is_ascii_alphanumeric())
}

/// ` 3`, ` 10`, ` X` or ` ♾️` (Activate's "any number of times", with or without its emoji selector).
fn number_suffix(rest: &[char]) -> Option<usize> {
    if rest.first() != Some(&' ') {
        return None;
    }
    number_at(&rest[1..]).map(|length| 1 + length)
}

/// The length of the number `body` opens with.
fn number_at(body: &[char]) -> Option<usize> {
    let digits = body.iter().take_while(|c| c.is_ascii_digit()).count();
    if digits > 0 {
        return (!is_word_char(body.get(digits))).then_some(digits);
    }
    match body.first() {
        Some('X') => (!is_word_char(body.get(1))).then_some(1),
        Some('\u{267E}') => {
            if body.get(1) == Some(&'\u{FE0F}') && !is_word_char(body.get(2)) {
                Some(2)
            } else {
                (!is_word_char(body.get(1))).then_some(1)
            }
        }
        _ => None,
    }
}

fn spelled_at(text: &[char], at: usize, spelling: &str) -> Option<usize> {
    let mut i = at;
    for c in spelling.chars() {
        if text.get(i) != Some(&c) {
            return None;
        }
        i += 1;
    }
    Some(i - at)
}

/// Where a match ends, and its term; `None` for a plain spelling.
type Match = (usize, Option<&'static str>);

fn match_at(text: &[char], start: usize) -> Option<Match> {
    if start > 0 && is_word_char(text.get(start - 1)) {
        return None;
    }
    for (spelling, term) in PATTERNS {
        let Some(length) = spelled_at(text, start, spelling) else {
            continue;
        };
        let mut end = start + length;
        if is_word_char(text.get(end)) {
            continue;
        }
        let Some(term) = term else {
            return Some((end, None));
        };
        if let Some(taken) = number_suffix(&text[end..]) {
            end += taken;
        }
        if text.get(end) == Some(&':') {
            end += 1;
        }
        return Some((end, Some(term)));
    }
    None
}

/// R10101000: `match_at` in another language's `spellings`, longest first.
fn own_match_at(text: &[char], start: usize, spellings: &[(&str, &'static str)]) -> Option<Match> {
    let before = start.checked_sub(1).and_then(|at| text.get(at));
    for (spelling, term) in spellings {
        let Some(length) = spelled_at(text, start, spelling).filter(|length| *length > 0) else {
            continue;
        };
        let mut end = start + length;
        let inside_a_word = (is_spaced(before) && is_spaced(text.get(start)))
            || (is_spaced(text.get(end - 1)) && is_spaced(text.get(end)));
        if inside_a_word {
            continue;
        }
        let space = usize::from(text.get(end) == Some(&' '));
        if let Some(number) = number_at(&text[end + space..]) {
            end += space + number;
        }
        if matches!(text.get(end), Some(':' | '：')) {
            end += 1;
        }
        return Some((end, Some(term)));
    }
    None
}

pub fn tokenize(text: &[char]) -> Vec<Token> {
    tokens_of(text, |index| match_at(text, index))
}

/// R10101000: a text in another language, matched against `spellings` (`Tongue::spellings`).
pub fn tokenize_own(text: &[char], spellings: &[(&str, &'static str)]) -> Vec<Token> {
    tokens_of(text, |index| own_match_at(text, index, spellings))
}

fn tokens_of(text: &[char], match_at: impl Fn(usize) -> Option<Match>) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut plain = String::new();
    let mut index = 0;
    while index < text.len() {
        match match_at(index) {
            None => {
                plain.push(text[index]);
                index += 1;
            }
            Some((end, None)) => {
                plain.extend(&text[index..end]);
                index = end;
            }
            Some((end, Some(term))) => {
                if !plain.is_empty() {
                    tokens.push(Token::Text(std::mem::take(&mut plain)));
                }
                tokens.push(Token::Term {
                    text: text[index..end].iter().collect(),
                    term,
                });
                index = end;
            }
        }
    }
    if !plain.is_empty() {
        tokens.push(Token::Text(plain));
    }
    tokens
}

pub fn terms_in(text: &[char]) -> Vec<&'static str> {
    let mut seen: Vec<&'static str> = Vec::new();
    for token in tokenize(text) {
        if let Token::Term { term, .. } = token
            && !seen.contains(&term)
        {
            seen.push(term);
        }
    }
    seen
}

/// The terms a face in play's states name: a Brittle count (R385), a Buff's or Nerf's changes and keywords
/// (R386, R1320), Cast on draw (E39), a Unit (R383).
pub fn state_terms(
    brittle: Option<i32>,
    tuning: Option<&FaceTuning>,
    enchantments: &[Enchantment],
    animated: Option<Option<i32>>,
) -> Vec<String> {
    let mut ids = Vec::new();
    if brittle.is_some() {
        ids.push("Brittle".to_string());
    }
    if let Some(tuning) = tuning {
        let moved = |way: Way| {
            tuning
                .changes
                .iter()
                .any(|change| !matches!(change, TuneChange::Set { .. }) && way_of(change) == Some(way))
        };
        if moved(Way::Better) {
            ids.push("Buff".to_string());
        }
        if moved(Way::Worse) {
            ids.push("Nerf".to_string());
        }
        for keyword in &tuning.added {
            ids.push(keyword.kind().as_str().to_string());
        }
    }
    if enchantments
        .iter()
        .any(|entry| matches!(entry, Enchantment::CastOnDraw))
    {
        ids.push("Cast on draw".to_string());
    }
    if let Some(home) = animated {
        ids.push(
            if home.is_none() {
                "Animated"
            } else {
                "Animated on your turn"
            }
            .to_string(),
        );
    }
    ids
}

fn way_of(change: &TuneChange) -> Option<Way> {
    match change {
        TuneChange::Stat { way, .. }
        | TuneChange::Keyword { way, .. }
        | TuneChange::Count { way, .. }
        | TuneChange::Number { way, .. } => Some(*way),
        TuneChange::Set { .. } => None,
    }
}

/// The entries a face names: text terms, keywords, states'. ME-CN, R1301: a translated face's terms are
/// found in its English text and read in its words (R1303). R5722000: a term whose `tip` is false has no line here.
pub fn glossary_for(
    text: &[char],
    keywords: &[KeywordKind],
    states: &[String],
    tongue: Tongue<'_>,
) -> Vec<GlossaryEntry> {
    let mut ids: Vec<String> = Vec::new();
    let mut add = |id: &str| {
        if !ids.iter().any(|known| known == id) {
            ids.push(id.to_string());
        }
    };
    for id in terms_in(text) {
        add(id);
    }
    for kind in keywords {
        add(kind.as_str());
    }
    for id in states {
        add(id);
    }
    ids.iter()
        .filter_map(|id| entry(id))
        .filter(|entry| entry.tip)
        .map(|entry| tongue.glossary(entry))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::face::language::Language;

    fn tokens(text: &str) -> Vec<Token> {
        tokenize(&text.chars().collect::<Vec<_>>())
    }

    fn term(text: &str, term: &'static str) -> Token {
        Token::Term {
            text: text.to_string(),
            term,
        }
    }

    #[test]
    fn a_term_takes_its_number_and_its_colon() {
        assert_eq!(
            tokens("Cry: Armor 2"),
            vec![
                term("Cry:", "Cry"),
                Token::Text(" ".into()),
                term("Armor 2", "Armor")
            ]
        );
        assert_eq!(
            tokens("Combo 2: draw"),
            vec![term("Combo 2:", "Combo"), Token::Text(" draw".into())]
        );
        assert_eq!(
            tokens("Activate \u{267E}\u{FE0F}: x"),
            vec![
                term("Activate \u{267E}\u{FE0F}:", "Activate"),
                Token::Text(" x".into())
            ]
        );
    }

    /// R384: a term's number is X too, and Activate's ♾ takes either emoji selector.
    #[test]
    fn r384_a_term_takes_an_x_or_a_bare_infinity_sign() {
        assert_eq!(tokens("Armor X"), vec![term("Armor X", "Armor")]);
        assert_eq!(
            tokens("Activate \u{267E}: x"),
            vec![term("Activate \u{267E}:", "Activate"), Token::Text(" x".into())]
        );
        assert_eq!(
            tokens("Activate \u{267E}"),
            vec![term("Activate \u{267E}", "Activate")]
        );
    }

    #[test]
    fn r10101000_another_languages_term_has_its_own_edges_number_and_colon() {
        let own = |text: &str, spellings: &[(&str, &'static str)]| -> Vec<String> {
            tokenize_own(&text.chars().collect::<Vec<_>>(), spellings)
                .into_iter()
                .filter_map(|token| match token {
                    Token::Term { text, .. } => Some(text),
                    Token::Text(_) => None,
                })
                .collect()
        };
        let chinese = [("战吼", "Cry"), ("护甲", "Armor"), ("激活", "Activate")];
        assert_eq!(own("战吼：获得护甲7。", &chinese), ["战吼：", "护甲7"]);
        assert_eq!(own("触发战吼", &chinese), ["战吼"], "no space, no edge");
        assert_eq!(own("激活♾️：护甲X", &chinese), ["激活♾️：", "护甲X"]);
        let spanish = [("exilia", "Exile"), ("Armadura", "Armor")];
        assert_eq!(own("Armadura 2: exilia.", &spanish), ["Armadura 2:", "exilia"]);
        assert!(
            own("exiliará", &spanish).is_empty(),
            "an accented letter is a letter"
        );
        assert!(own("éxexilia Armadura2", &spanish).is_empty());
        assert_eq!(own("Armadura Xi", &spanish), ["Armadura"], "no number");
        assert!(own("text", &[("", "Cry")]).is_empty(), "a blank spelling");
    }

    #[test]
    fn r10101000_a_cyrillic_term_has_word_edges() {
        let russian = [("Перегрузк", "Overload"), ("Броня", "Armor"), ("Яд", "Poisonous")];
        let own = |text: &str| -> Vec<String> {
            tokenize_own(&text.chars().collect::<Vec<_>>(), &russian)
                .into_iter()
                .filter_map(|token| match token {
                    Token::Term { text, .. } => Some(text),
                    Token::Text(_) => None,
                })
                .collect()
        };
        assert_eq!(own("Ядро дрона. Яд, Броня 2"), ["Яд", "Броня 2"]);
        assert!(own("Перегрузка (1)").is_empty(), "a stem is no word");
    }

    #[test]
    fn r10101000_a_shared_spelling_goes_to_the_term_the_english_marks() {
        let own = Language::parse(
            r#"{ "locale": "es", "terms": { "glossary": { "Freeze": "Hielo", "Frozen": "Hielo", "Gone": "Nada" },
                "spellings": { "Freeze": ["hielo eterno"], "Gone": ["nada"] } } }"#,
        )
        .expect("a language");
        let tongue = Tongue::Other(&own);
        assert_eq!(
            tongue.spellings(&["Freeze"]),
            [("hielo eterno", "Freeze"), ("Hielo", "Freeze")]
        );
        assert_eq!(tongue.spellings(&["Frozen"]), [("Hielo", "Frozen")]);
        assert!(
            tongue.spellings(&["Gone", "Cry"]).is_empty(),
            "no such term, and no words for it"
        );
    }

    #[test]
    fn a_term_inside_a_word_stays_plain() {
        assert_eq!(tokens("Locking taunt"), vec![Token::Text("Locking taunt".into())]);
        assert_eq!(tokens("AntiTaunt"), vec![Token::Text("AntiTaunt".into())]);
    }

    /// ME-CN, R1301, R1303: a Chinese entry takes its label and rule from the terms table.
    #[test]
    fn r1303_a_chinese_entry_takes_the_tables_label_and_rule() {
        let taunt = Tongue::Chinese.glossary(entry("Taunt").expect("Taunt"));
        assert_eq!(
            (taunt.label.as_str(), taunt.rule.as_str(), taunt.section.as_str()),
            ("嘲讽", "敌人必须先攻击具有嘲讽的单位", "§6.1")
        );
    }

    fn tuning(changes: Vec<TuneChange>) -> FaceTuning {
        FaceTuning {
            verdict: crate::face::types::TuneVerdict::Tuned,
            glyph: String::new(),
            word: String::new(),
            changes,
            change_words: Vec::new(),
            summary: String::new(),
            attack: None,
            health: None,
            added: Vec::new(),
            removed: Vec::new(),
        }
    }

    /// R386, R1320: a Buff where a change made it better, a Nerf where worse, both where both.
    #[test]
    fn r386_a_better_change_names_buff_a_worse_one_nerf_and_a_set_number_neither() {
        let stat = |way| TuneChange::Stat {
            stat: "attack".into(),
            delta: 1,
            way,
        };
        let set = TuneChange::Set {
            key: "x".into(),
            value: 3,
        };
        let badges = |changes: Vec<TuneChange>| state_terms(None, Some(&tuning(changes)), &[], None);
        assert_eq!(badges(vec![stat(Way::Better)]), vec!["Buff"]);
        assert_eq!(badges(vec![stat(Way::Worse)]), vec!["Nerf"]);
        assert_eq!(
            badges(vec![stat(Way::Better), stat(Way::Worse)]),
            vec!["Buff", "Nerf"]
        );
        assert!(badges(vec![set]).is_empty());
    }

    #[test]
    fn the_exile_pile_is_plain_and_the_verb_bold() {
        assert_eq!(tokens("from exile"), vec![Token::Text("from exile".into())]);
        assert_eq!(
            tokens("Exile a unit"),
            vec![term("Exile", "Exile"), Token::Text(" a unit".into())]
        );
    }

    #[test]
    fn the_terms_of_a_text_are_listed_once_in_order() {
        assert_eq!(
            terms_in(&"Rush, Taunt. Rush".chars().collect::<Vec<_>>()),
            vec!["Rush", "Taunt"]
        );
    }
}
