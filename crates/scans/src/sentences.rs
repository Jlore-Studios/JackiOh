//! R10100000: the sentences the engine, a card's script and the face and log code write, and whether each has
//! words in the dictionary the reader's lookup reads (`crates/shared/src/face/words.rs`). `tests/acceptance.rs`
//! reads the files and hands them in; what is exempt, and what a sentence put together from pieces reads as, is
//! `sentence_rules.rs`.
//!
//! A string literal is owed words unless something says otherwise: no list of the places a sentence is written
//! from can be whole, since labels come through helpers, constants and `if radiant` arms. What no literal shows,
//! a sentence finished while a game runs, is `crates/shared/tests/sentences.rs`'s to find.

use std::collections::{BTreeMap, BTreeSet};

use crate::literals::{StringLiteral, blank_code, string_literals};

/// A file or a folder, the items in it (a function, a constant, an `impl`, a macro call as `name!`) no player
/// reads a sentence of, and why.
pub type ExemptItems<'a> = (&'a str, &'a [&'a str], &'a str);

/// Literals of one file that no player reads as a sentence, and why.
pub type ExemptLiterals<'a> = (&'a str, &'a [&'a str], &'a str);

/// A file, the literals in it that are parts of a sentence, and every sentence they make.
pub type Composed<'a> = (&'a str, &'a [&'a str], &'a [&'a str]);

pub struct Rules<'a> {
    pub items: &'a [ExemptItems<'a>],
    pub literals: &'a [ExemptLiterals<'a>],
    pub composed: &'a [Composed<'a>],
}

/// The item that stands for every one of a file or folder: test code alone, since a game's file gains a label
/// one day.
pub const WHOLE: &str = "*";

pub struct Input<'a> {
    /// Each source's path in the repository and its text.
    pub sources: Vec<(String, String)>,
    /// The Chinese dictionary's keys, which every sentence needs one of.
    pub chinese: BTreeSet<String>,
    /// The keys of each other language that is on, by its tag: each needs all of Chinese's.
    pub others: BTreeMap<String, BTreeSet<String>>,
    /// The preview labels `chinese.json` lists: a card's words, which R1303 and R9599000 hold.
    pub previews: Vec<String>,
    pub rules: Rules<'a>,
}

#[derive(Debug, Default)]
pub struct Report {
    /// How many sentences are owed words.
    pub sentences: usize,
    /// `file:line: "sentence" has no words`, and `"key" has no <tag> words`.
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
    field_of(literal).is_some_and(|field| DRAWN_FIELDS.contains(&field))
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

pub fn scan(input: &Input<'_>) -> Report {
    let rules = &input.rules;
    let mut report = Report::default();
    let mut used_items = BTreeSet::new();
    let mut used_literals = BTreeSet::new();
    let mut owed: Vec<(String, String)> = Vec::new();
    let previews: BTreeSet<String> = input
        .previews
        .iter()
        .flat_map(|label| forms(label))
        .map(|form| shape(&form))
        .collect();
    for (path, text) in &input.sources {
        let is_here = |file: &str| path == file || (file.ends_with('/') && path.starts_with(file));
        let mut made: BTreeMap<usize, usize> = BTreeMap::new();
        for literal in string_literals(text) {
            let not_written = literal
                .inside
                .iter()
                .any(|name| NOT_WRITTEN.contains(&name.as_str()));
            if not_written || is_term(&literal) {
                continue;
            }
            let mut piece = false;
            for (row, (file, pieces, _)) in rules.composed.iter().enumerate() {
                if is_here(file) && pieces.contains(&literal.text.as_str()) {
                    used_literals.insert((*file, literal.text.clone()));
                    made.entry(row).or_insert(literal.line);
                    piece = true;
                }
            }
            for (file, texts, _) in rules.literals {
                if is_here(file) && texts.contains(&literal.text.as_str()) {
                    used_literals.insert((*file, literal.text.clone()));
                    piece = true;
                }
            }
            let own = own_words(&literal.text);
            let sentence =
                (own >= SENTENCE_WORDS && literal.text.contains(' ')) || is_one_word(&literal.text);
            if piece || !(sentence || (own > 0 && is_drawn(&literal))) {
                continue;
            }
            let macros = literal.inside.iter().filter(|name| name.ends_with('!'));
            let within: Vec<&String> = literal.items.iter().chain(macros).collect();
            let holds = |item: &str| item == WHOLE || within.iter().any(|name| *name == item);
            let exempt =
                rules
                    .items
                    .iter()
                    .filter(|(file, ..)| is_here(file))
                    .find_map(|(file, items, _)| {
                        items.iter().find(|item| holds(item)).map(|item| (*file, *item))
                    });
            if let Some(exempt) = exempt {
                used_items.insert(exempt);
                continue;
            }
            for form in forms(&literal.text) {
                if !previews.contains(&shape(&form)) {
                    owed.push((format!("{path}:{}", literal.line), form));
                }
            }
        }
        for (row, line) in made {
            let whole = rules.composed[row].2;
            owed.extend(
                whole
                    .iter()
                    .map(|one| (format!("{path}:{line}"), (*one).to_string())),
            );
        }
    }
    let shapes: BTreeSet<String> = owed.iter().map(|(_, sentence)| shape(sentence)).collect();
    report.sentences = shapes.len();
    // A key with a `{n|one|many}` answers only the call that names it: the finished sentence has the word.
    let known: BTreeSet<String> = input
        .chinese
        .iter()
        .filter(|key| !has_counted_word(key))
        .map(|key| shape(key))
        .collect();
    let mut told = BTreeSet::new();
    for (at, sentence) in &owed {
        if !known.contains(&shape(sentence)) && told.insert(sentence) {
            report.missing.push(format!("{at}: {sentence:?} has no words"));
        }
    }
    for (tag, keys) in &input.others {
        for key in input.chinese.difference(keys) {
            report.missing.push(format!("{key:?} has no {tag} words"));
        }
    }
    for (file, items, _) in rules.items {
        for item in *items {
            if !used_items.contains(&(*file, *item)) {
                report.stale.push(format!("{file}: {item} writes no sentence"));
            }
        }
    }
    let exempt = rules.literals.iter().map(|(file, texts, _)| (*file, *texts));
    let pieces = rules.composed.iter().map(|(file, texts, _)| (*file, *texts));
    for (file, texts) in exempt.chain(pieces) {
        for text in texts {
            if !used_literals.contains(&(file, text.to_string())) {
                report
                    .stale
                    .push(format!("{file}: {text:?} is not written there"));
            }
        }
    }
    report
}
