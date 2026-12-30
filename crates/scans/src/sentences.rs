//! R10100000: the sentences the engine, a card's script and the face and log code write, and whether each has an
//! entry in every language that is on. `tests/acceptance.rs` reads the files and hands them in; what is exempt,
//! and what a sentence put together from pieces reads as, is `sentence_rules.rs`.
//!
//! A string literal of those sources is owed an entry unless something says otherwise: no list of the places a
//! sentence is written from can be whole, since labels come through helpers, constants and `if radiant` arms.

use std::collections::{BTreeMap, BTreeSet};

use crate::{
    GivenTo, StringLiteral, blank_code, is_identifier, string_literals, without_line_comments,
    without_test_items,
};

/// A file whose sentences no player reads, and why.
pub type ExemptFile<'a> = (&'a str, &'a str);

/// Literals of one file that no player reads as a sentence, and why.
pub type ExemptLiterals<'a> = (&'a str, &'a [&'a str], &'a str);

/// A file, the literals in it that are parts of a sentence, and every sentence they make.
pub type Composed<'a> = (&'a str, &'a [&'a str], &'a [&'a str]);

/// A script that reads a card's printed text for something no badge says, and why.
pub type ExemptPrinted<'a> = (&'a str, &'a str);

pub struct Rules<'a> {
    pub files: &'a [ExemptFile<'a>],
    pub literals: &'a [ExemptLiterals<'a>],
    pub composed: &'a [Composed<'a>],
    pub printed: &'a [ExemptPrinted<'a>],
}

/// What a language that is on has entries for, by the table's path and its keys.
pub struct Tables {
    pub tag: String,
    /// `t()`'s: the screens.
    pub web: (String, Vec<String>),
    /// The card faces' and the game log's.
    pub shared: (String, Vec<String>),
    /// The cards' own words, which the screens and the log both read a card's text in.
    pub cards: (String, Faces),
}

/// Each card's base and Radiant text by its id, empty for one with no words.
pub type Faces = BTreeMap<String, [String; 2]>;

pub struct Input<'a> {
    /// Each source's path in the repository and its text.
    pub sources: Vec<(String, String)>,
    pub languages: Vec<Tables>,
    /// The catalog's.
    pub cards: Faces,
    /// The preview labels `chinese.json` lists: a card's words, which R1303 and R9599000 hold.
    pub previews: Vec<String>,
    /// A Call to Chaos label to the short names `chaos-names.json` shows in its place.
    pub short_names: BTreeMap<String, BTreeSet<String>>,
    pub rules: Rules<'a>,
}

#[derive(Debug, Default)]
pub struct Report {
    /// How many sentences are owed an entry.
    pub sentences: usize,
    /// `file:line: "sentence" has no <tag> entry in <table>`.
    pub missing: Vec<String>,
    /// A rule that matches nothing.
    pub stale: Vec<String>,
}

/// The macros and calls whose text only a developer reads, or that compare rather than write.
const NOT_WRITTEN: &[&str] = &[
    "#", // an attribute
    "panic!",
    "unreachable!",
    "assert!",
    "assert_eq!",
    "assert_ne!",
    "debug_assert!",
    "debug_assert_eq!",
    "debug_assert_ne!",
    "expect",
    "custom", // a wire value that does not parse
    "starts_with",
    "ends_with",
    "strip_prefix",
    "strip_suffix",
    "contains",
    "find",
];

/// The fewest words of its own a literal has to be a sentence wherever it stands, whatever its letters: with one,
/// `is_one_word` says.
const SENTENCE_WORDS: usize = 2;

/// The fields a screen draws: one word there is a whole label.
const DRAWN_FIELDS: &[&str] = &["label", "prompt", "text", "reason"];

/// The JSON keys of a query or an effect whose value is a word the engine looks up, never one it shows.
const TERM_KEYS: &[&str] = &[
    "\"tags\"",
    "\"anyTags\"",
    "\"notTags\"",
    "\"kind\"",
    "\"set\"",
    "\"type\"",
    "\"types\"",
];

/// The files whose sentences both the screens and the game log or a face print, where nothing beside the literal
/// says so.
const BOTH_TABLES: &[&str] = &[
    "crates/cards/src/history.rs",
    "crates/cards/src/scripts/classic/c019_lizards_breath.rs",
    "crates/cards/src/scripts/meditative_plus/c004_supply_drop.rs",
    "crates/cards/src/scripts/puzzle_box/c027_weighted_coin.rs",
    "crates/cards/src/scripts/stinkyscape/c007_the_greatest_heist.rs",
    "crates/cards/src/scripts/stinkyscape_plus_plus/c042_5_year_plan.rs",
    "crates/cards/src/scripts/vainglorious/c177_malene.rs",
    "crates/engine/src/cost_rules.rs",
    "crates/engine/src/view_for.rs",
    "crates/engine/src/win_conditions.rs",
];

/// The file whose labels the statistics page alone prints, though its constants are named as a badge's are.
const STATS_PAGE: &str = "crates/engine/src/wire/stats.rs";

/// What fills a hole of a template.
const HOLE: &str = "{}";

/// The template's plain forms, one for each word a `{n|one|many}` may print, every other `{…}` kept as it is.
pub fn forms(text: &str) -> Vec<String> {
    let Some(open) = text.find('{') else {
        return vec![text.to_string()];
    };
    let braces = text[open..].chars().take_while(|c| *c == '{').count();
    let Some(close) = text[open..].find('}').map(|at| open + at) else {
        return vec![text.to_string()];
    };
    let closing = text[close..]
        .chars()
        .take_while(|c| *c == '}')
        .count()
        .min(braces);
    // `{{key}}` is a card's own `{key}`, written through `format!`; `{{{key}}}` one whose name is filled in.
    let inner = &text[open + braces..close];
    let mut parts = inner.split('|');
    let name = parts
        .next()
        .unwrap_or_default()
        .split(':')
        .next()
        .unwrap_or_default();
    let words: Vec<&str> = parts.collect();
    let holes: Vec<String> = if words.is_empty() {
        vec![format!("{{{name}}}")]
    } else {
        words.iter().map(|word| format!("{{{name}}} {word}")).collect()
    };
    let rest = forms(&text[close + closing..]);
    holes
        .iter()
        .flat_map(|hole| {
            rest.iter()
                .map(move |rest| format!("{}{hole}{rest}", &text[..open]))
        })
        .collect()
}

/// `text` with each `{…}` reduced to the same hole, so a literal and the key that translates it compare equal.
fn shape(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        let Some(close) = rest[open..].find('}') else {
            break;
        };
        out.push_str(&rest[..open]);
        out.push_str(HOLE);
        rest = &rest[open + close + 1..];
    }
    out + rest
}

/// The words a template has beside what fills it.
fn own_words(text: &str) -> usize {
    shape(text)
        .split(|c: char| !c.is_alphabetic())
        .filter(|word| !word.is_empty())
        .count()
}

/// Whether a literal with one word of its own reads as words, not as an id or a key: a word with a capital
/// ("Unchanged", "Cast: {name}"), or a word set apart from what fills the template ("{turns} turns").
fn is_one_word(text: &str) -> bool {
    let words = shape(text);
    let mut letters = words.chars().skip_while(|c| !c.is_alphabetic());
    let capital = letters.next().is_some_and(char::is_uppercase);
    let rest: Vec<char> = letters.take_while(|c| c.is_alphabetic()).collect();
    let titled = capital && !rest.is_empty() && rest.iter().all(|c| c.is_lowercase());
    own_words(text) == 1 && (titled || (words.contains(HOLE) && words.contains(' ')))
}

/// Whether a key holds a `{n|one|many}` the finished sentence no longer has: `t()` is asked for the words it becomes.
fn has_counted_word(key: &str) -> bool {
    key.split('{')
        .skip(1)
        .filter_map(|rest| rest.split_once('}'))
        .any(|(token, _)| token.contains('|'))
}

/// Whether the literal is the value of a field, or of a JSON key, that a screen or a face draws.
fn is_drawn(literal: &StringLiteral) -> bool {
    is_display(literal) || field_of(literal).is_some_and(|field| DRAWN_FIELDS.contains(&field))
}

/// Whether the literal names a tag, a type, a set or a keyword for the engine to look up (`"tags": ["Fruit"]`), or
/// is a tag's short form (`Tag::Human => "Hmn"`): each language's `terms` hold those words.
fn is_term(literal: &StringLiteral) -> bool {
    let before = literal.before.trim_end();
    if let Some(arm) = before.strip_suffix("=>") {
        let pattern = arm.trim_end().rsplit(char::is_whitespace).next();
        return pattern.is_some_and(|pattern| pattern.starts_with("Tag::"));
    }
    let list = before
        .rfind('[')
        .filter(|open| !before[*open..].contains([']', '{']));
    let key = before[..list.unwrap_or(before.len())].trim_end();
    TERM_KEYS.iter().any(|term| {
        key.strip_suffix(':')
            .is_some_and(|key| key.trim_end().ends_with(term))
    })
}

/// The field or JSON key the literal is given to.
fn field_of(literal: &StringLiteral) -> Option<&str> {
    let before = literal.before.trim_end_matches('&').trim_end();
    let before = before.strip_suffix("Some(").unwrap_or(before).trim_end();
    let name = before.strip_suffix(':')?.trim_end().trim_end_matches('"');
    let start = name
        .rfind(|c: char| !crate::is_identifier(c))
        .map_or(0, |at| at + 1);
    Some(&name[start..])
}

/// Whether the literal is part of a card preview's `display` (R280), which a face alone prints.
fn is_display(literal: &StringLiteral) -> bool {
    if literal.inside.iter().any(|opener| opener == "worded") {
        return true;
    }
    const FIELD: &str = "display:";
    let Some(at) = literal.before.rfind(FIELD) else {
        return false;
    };
    // Up to the comma that ends the field, outside every bracket it opens.
    let mut depth = 0_i32;
    for c in literal.before[at + FIELD.len()..].chars() {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            _ => {}
        }
        if depth < 0 || (depth == 0 && matches!(c, ',' | ';')) {
            return false;
        }
    }
    true
}

/// The constant the literal is the value of.
fn constant_of(literal: &StringLiteral) -> Option<&str> {
    let (name, _) = literal.before.strip_suffix("&str =")?.rsplit_once(':')?;
    name.rsplit([' ', '\n']).next()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Drawn {
    web: bool,
    shared: bool,
}

/// The names a source gives a badge as its label, through `"label": <name>`.
fn badge_names(source: &str) -> BTreeSet<String> {
    const LABEL: &str = "\"label\":";
    source
        .split(LABEL)
        .skip(1)
        .map(|rest| {
            rest.trim_start()
                .chars()
                .take_while(|c| is_identifier(*c))
                .collect()
        })
        .filter(|name: &String| !name.is_empty())
        .collect()
}

/// Who draws the sentence. A badge and a Quest's lines are read by the screens and by the face or the log.
fn drawn_by(path: &str, literal: &StringLiteral, badges: &BTreeSet<String>) -> Drawn {
    if path.starts_with("crates/shared/src/") {
        return Drawn {
            web: false,
            shared: true,
        };
    }
    if is_display(literal) {
        return Drawn {
            web: false,
            shared: true,
        };
    }
    if path == STATS_PAGE {
        return Drawn {
            web: true,
            shared: false,
        };
    }
    let given_to_badge = match &literal.given_to {
        Some(GivenTo::Key(key)) => key == "text" || key == "label",
        Some(GivenTo::Name(name)) => badges.contains(name),
        _ => false,
    };
    let badge = constant_of(literal).is_some_and(|name| name.contains("LABEL") || name.contains("BADGE"))
        || literal
            .inside
            .iter()
            .any(|opener| opener.starts_with("Watch") && opener.ends_with("Args"));
    let both = badge
        || BOTH_TABLES.contains(&path)
        || path.contains("call_to_chaos")
        || given_to_badge
        || literal
            .inside
            .iter()
            .any(|opener| matches!(opener.as_str(), "quest" | "reward"));
    Drawn {
        web: true,
        shared: both,
    }
}

/// The languages `apps/web/src/i18n/i18n.ts`'s `LOCALES` turns on, English aside.
pub fn languages_on(i18n: &str) -> Vec<String> {
    const TABLE: &str = "export const LOCALES = {";
    let code = blank_code(i18n);
    let Some(from) = code
        .find(TABLE)
        .map(|at| code[..at + TABLE.len()].chars().count())
    else {
        return Vec::new();
    };
    // The blanked code keeps each character's place, not its bytes, so both are read by character.
    let source: Vec<char> = i18n.chars().collect();
    let code: Vec<char> = code.chars().collect();
    let mut at = from;
    let mut on = Vec::new();
    let mut depth = 0_i32;
    let mut name_from = at;
    let mut entry_from = at;
    while at < code.len() && depth >= 0 {
        match code[at] {
            '{' | '(' | '[' => {
                if depth == 0 {
                    entry_from = at;
                }
                depth += 1;
            }
            '}' | ')' | ']' => {
                depth -= 1;
                if depth == 0 {
                    let tag: String = source[name_from..entry_from]
                        .iter()
                        .filter(|c| c.is_alphanumeric() || **c == '-')
                        .collect();
                    let entry: String = code[entry_from..at].iter().collect();
                    if tag != "en" && !entry.contains("hidden: true") {
                        on.push(tag);
                    }
                    name_from = at + 1;
                }
            }
            _ => {}
        }
        at += 1;
    }
    on
}

/// What reads a card's own text: a script gives it to a badge, so no literal holds the words.
const PRINTED: &[&str] = &["fill_params(", ".base.text", ".radiant.text"];

/// The scripts that read a card's printed text, and each language that lacks a text of that script's card, whole
/// or in as many lines as its English: a badge may be one line of it.
fn printed_faces(input: &Input<'_>, report: &mut Report) {
    let mut used = BTreeSet::new();
    for (path, text) in input
        .sources
        .iter()
        .filter(|(path, _)| path.contains("/scripts/"))
    {
        let code = without_test_items(&without_line_comments(text));
        let Some(line) = code
            .lines()
            .position(|line| PRINTED.iter().any(|read| line.contains(read)))
        else {
            continue;
        };
        if let Some((file, _)) = input.rules.printed.iter().find(|(file, _)| file == path) {
            used.insert(*file);
            continue;
        }
        let at = format!("{path}:{}", line + 1);
        let id = string_literals(text)
            .into_iter()
            .find(|literal| constant_of(literal) == Some("ID"))
            .map(|literal| literal.text);
        let Some((id, english)) =
            id.and_then(|id| Some((input.cards.get(&id)?, id)).map(|(faces, id)| (id, faces)))
        else {
            report
                .missing
                .push(format!("{at}: reads a printed text of no card its `ID` names"));
            continue;
        };
        for language in &input.languages {
            let (table, faces) = &language.cards;
            for (at_face, face) in ["base", "radiant"].into_iter().enumerate() {
                let own = faces.get(&id).map_or("", |own| own[at_face].as_str());
                if !english[at_face].is_empty()
                    && (own.is_empty() || own.lines().count() != english[at_face].lines().count())
                {
                    report.missing.push(format!(
                        "{at}: {id}'s {face} text, which a badge says, has no {} words in {table}, line for line",
                        language.tag
                    ));
                }
            }
        }
    }
    for (file, _) in input.rules.printed {
        if !used.contains(file) {
            report.stale.push(format!("{file}: reads no printed text"));
        }
    }
}

struct Owed {
    at: String,
    sentence: String,
    drawn: Drawn,
}

pub fn scan(input: &Input<'_>) -> Report {
    let rules = &input.rules;
    let mut report = Report::default();
    let mut used_files = BTreeSet::new();
    let mut used_literals = BTreeSet::new();
    let mut owed: Vec<Owed> = Vec::new();
    let previews: BTreeSet<String> = input
        .previews
        .iter()
        .flat_map(|label| forms(label))
        .map(|form| shape(&form))
        .collect();
    for (path, text) in &input.sources {
        let is_here = |file: &str| path == file || (file.ends_with('/') && path.starts_with(file));
        // What each piece of a sentence put together is drawn by, for the sentences it makes.
        let mut made: BTreeMap<usize, (usize, Drawn)> = BTreeMap::new();
        let badges = badge_names(&without_test_items(text));
        for literal in string_literals(text) {
            if literal
                .inside
                .iter()
                .any(|name| NOT_WRITTEN.contains(&name.as_str()))
                || is_term(&literal)
            {
                continue;
            }
            let drawn = drawn_by(path, &literal, &badges);
            let mut piece = false;
            for (row, (_, pieces, _)) in rules
                .composed
                .iter()
                .enumerate()
                .filter(|(_, row)| is_here(row.0))
            {
                if pieces.contains(&literal.text.as_str()) {
                    used_literals.insert((path.clone(), literal.text.clone()));
                    let entry = made.entry(row).or_insert((literal.line, drawn));
                    entry.1.web |= drawn.web;
                    entry.1.shared |= drawn.shared;
                    piece = true;
                }
            }
            for (_, texts, _) in rules.literals.iter().filter(|row| is_here(row.0)) {
                if texts.contains(&literal.text.as_str()) {
                    used_literals.insert((path.clone(), literal.text.clone()));
                    piece = true;
                }
            }
            let own = own_words(&literal.text);
            let sentence =
                (own >= SENTENCE_WORDS && literal.text.contains(' ')) || is_one_word(&literal.text);
            if piece || !(sentence || (own > 0 && is_drawn(&literal))) {
                continue;
            }
            if let Some((file, _)) = rules.files.iter().find(|(file, _)| is_here(file)) {
                used_files.insert(*file);
                continue;
            }
            let at = format!("{path}:{}", literal.line);
            for form in forms(&literal.text) {
                if previews.contains(&shape(&form)) {
                    continue;
                }
                let shown = input
                    .short_names
                    .get(&form)
                    .filter(|_| path.contains("call_to_chaos"))
                    .map_or_else(|| vec![form.clone()], |names| names.iter().cloned().collect());
                owed.extend(shown.into_iter().map(|sentence| Owed {
                    at: at.clone(),
                    sentence,
                    drawn,
                }));
            }
        }
        for (row, (line, drawn)) in made {
            owed.extend(rules.composed[row].2.iter().map(|whole| Owed {
                at: format!("{path}:{line}"),
                sentence: (*whole).to_string(),
                drawn,
            }));
        }
    }
    report.sentences = owed
        .iter()
        .map(|one| shape(&one.sentence))
        .collect::<BTreeSet<_>>()
        .len();
    for language in &input.languages {
        let tables = [(&language.web, true), (&language.shared, false)];
        for ((table, keys), web) in tables {
            let known: BTreeSet<String> = keys
                .iter()
                .filter(|key| !has_counted_word(key))
                .map(|key| shape(key))
                .collect();
            let mut told = BTreeSet::new();
            for one in &owed {
                let wants = if web { one.drawn.web } else { one.drawn.shared };
                if wants && !known.contains(&shape(&one.sentence)) && told.insert(&one.sentence) {
                    report.missing.push(format!(
                        "{}: {:?} has no {} entry in {table}",
                        one.at, one.sentence, language.tag
                    ));
                }
            }
        }
    }
    for (file, _) in rules.files {
        if !used_files.contains(file) {
            report
                .stale
                .push(format!("{file}: an exempt file with no sentence in it"));
        }
    }
    let rows = rules
        .literals
        .iter()
        .map(|(file, texts, _)| (file, texts))
        .chain(rules.composed.iter().map(|(file, texts, _)| (file, texts)));
    for (file, texts) in rows {
        for text in *texts {
            let used = used_literals.iter().any(|(path, known)| {
                known == text && (path == file || (file.ends_with('/') && path.starts_with(file)))
            });
            if !used {
                report
                    .stale
                    .push(format!("{file}: {text:?} is not written there"));
            }
        }
    }
    printed_faces(input, &mut report);
    report
}
