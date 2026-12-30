//! The reader's words: `t()`, as the web's `i18n.ts` did it for a face. The English stays the key; a
//! language is a dictionary, Chinese's compiled in (`data/zh-CN.json`, English sentence to words) and any other's
//! handed in (`language.rs`); English needs none.
//! The engine's sentences arrive complete from Rust (a quest's goal, an aura), so a key holding `{name}`
//! tokens also matches a finished sentence, each value looked up in turn.

use std::cell::Cell;

use indexmap::IndexMap;
use jackioh_engine::catalog::registered_catalog;

use super::chinese::{is_reader_keyword, reader_keyword};
use super::data::{ZH_CN, ZH_CN_PATTERNS, find};
use super::language::{Language, Tongue};
use super::pattern_keys::own_words;
use super::refs::RADIANT_WORD;
use super::tuning::fill_params_text;
use super::types::Locale;

/// The fewest words of its own a captured value holds to count as a sentence no entry translates (R9596000).
const SENTENCE_WORDS: usize = 2;

/// The fewest words of its own a key needs for its tokens to stand for any words, as `i18n.ts` has it: with fewer
/// ("{n} cards") it would half-translate any sentence that ends the same way, so each value has to be a number or
/// known to the language.
const MIN_PATTERN_WORDS: usize = 2;

/// What stands between the names of a list the engine writes (`plays_preview`).
const LISTED: &str = ", ";

#[derive(Clone, Copy, Debug)]
pub struct Words<'l> {
    pub locale: Locale,
    /// R9596000: the reader's, where it is not compiled in and its host has loaded it.
    pub language: Option<&'l Language>,
    /// Set once `language` lacked a sentence asked of it (`tried`).
    missed: Option<&'l Cell<bool>>,
}

pub type Param<'a> = (&'a str, String);

impl<'l> Words<'l> {
    /// A compiled-in language's words; English for any other.
    pub fn new(locale: Locale) -> Words<'l> {
        Words {
            locale,
            language: None,
            missed: None,
        }
    }

    /// R9596000: `locale`'s words, from `language` when it is that locale's.
    pub fn of(locale: Locale, language: Option<&'l Language>) -> Words<'l> {
        Words {
            locale,
            language: language
                .filter(|own| own.locale == locale && !matches!(locale, Locale::En | Locale::ZhCn)),
            missed: None,
        }
    }

    /// These words, setting `missed` when their `Language` lacks a sentence.
    pub fn noting<'s>(self, missed: &'s Cell<bool>) -> Words<'s>
    where
        'l: 's,
    {
        Words {
            missed: Some(missed),
            ..self
        }
    }

    /// R9596000: what `say` puts together from several sentences; `None` where a `Language` lacks one of them, so
    /// that no two languages meet in it. English and Chinese always answer.
    pub fn tried<T>(self, say: impl Fn(Words<'_>) -> T) -> Option<T> {
        if self.language.is_none() {
            return Some(say(self));
        }
        let missed = Cell::new(false);
        let said = say(self.noting(&missed));
        if missed.get() {
            self.miss();
            return None;
        }
        Some(said)
    }

    /// `tried`, the whole of it in English where a sentence is missing.
    pub fn whole<T>(self, say: impl Fn(Words<'_>) -> T) -> T {
        self.tried(&say).unwrap_or_else(|| say(Words::new(Locale::En)))
    }

    fn miss(self) {
        if let Some(missed) = self.missed {
            missed.set(true);
        }
    }

    /// The words the reader's cards are drawn in (R711000); a card the view flags is Chinese to every reader
    /// (R1301).
    pub fn tongue(self, flagged: bool) -> Tongue<'l> {
        match self.language {
            _ if flagged || self.locale == Locale::ZhCn => Tongue::Chinese,
            Some(own) => Tongue::Other(own),
            None => Tongue::English,
        }
    }

    pub fn entry(self, english: &str) -> Option<&'l str> {
        match self.locale {
            Locale::ZhCn => find(ZH_CN, english).copied(),
            _ => self.language?.sentence(english),
        }
    }

    pub fn say(self, english: &str) -> String {
        if let Some(found) = self.entry(english) {
            return found.to_string();
        }
        self.matched(english).unwrap_or_else(|| {
            // A number or a sign reads the same in every language.
            if own_words(english) > 0 {
                self.miss();
            }
            english.to_string()
        })
    }

    /// R10100000: what a card's preview shows in place of a number (`PreviewValue.display`): a sentence, a card's name
    /// or several ("Restock, Redline, the Overclocked"), each in the reader's words. A list holding a name the
    /// language lacks stays in English whole.
    pub fn shown(self, display: &str) -> String {
        if own_words(display) == 0 {
            return display.to_string();
        }
        self.entry(display)
            .map(str::to_string)
            .or_else(|| self.named(display))
            .or_else(|| display.contains(LISTED).then(|| self.listed(display)).flatten())
            .unwrap_or_else(|| self.say(display))
    }

    /// The names `english` lists, comma-separated, in the reader's words; a name may hold a comma of its own, so the
    /// longest known one is read first.
    fn listed(self, english: &str) -> Option<String> {
        let separator = if self.locale == Locale::ZhCn {
            "、"
        } else {
            LISTED
        };
        let mut ends = vec![english.len()];
        ends.extend(english.rmatch_indices(LISTED).map(|(at, _)| at));
        ends.into_iter().find_map(|end| {
            let first = self.named(&english[..end])?;
            match english.get(end + LISTED.len()..) {
                None => Some(first),
                Some(rest) => Some(format!("{first}{separator}{}", self.listed(rest)?)),
            }
        })
    }

    pub fn say_with(self, english: &str, params: &[Param<'_>]) -> String {
        match self.entry(english) {
            Some(found) => fill(found, params),
            None => {
                self.miss();
                fill(english, params)
            }
        }
    }

    /// A `{name}` key that matches a complete English sentence looks each value up in turn; values are
    /// shorter than the sentence, so the lookup ends. R9596000: in a `Language`, a value that is a sentence
    /// with no entry leaves the whole in English, so none reads half translated. A key whose every value is known
    /// goes before a longer one that leaves a value as it is, and so does a card's own text (R10100000).
    fn matched(self, english: &str) -> Option<String> {
        if self.locale == Locale::ZhCn {
            return self.matched_among(ZH_CN_PATTERNS.iter().copied(), english);
        }
        self.matched_among(self.language?.patterns.iter().map(String::as_str), english)
    }

    fn matched_among<'k>(self, keys: impl Iterator<Item = &'k str>, english: &str) -> Option<String> {
        // Several sentences are a card's text before they are any key's: no key is that long, and each would be tried
        // on it.
        if (english.contains(". ") || english.contains('\n'))
            && let Some(own) = self.printed(english)
        {
            return Some(own);
        }
        let text: Vec<char> = english.chars().collect();
        let mut partly: Option<Option<String>> = None;
        for key in keys {
            let pattern = Pattern::of(key);
            let Some(values) = pattern.matches(&text) else {
                continue;
            };
            let entry = self.entry(key)?;
            let (mut said, mut unknown) = self.values_in(values);
            if !unknown.is_empty() && pattern.tokens.len() > 1 {
                // The text between two tokens may stand in a value too ("Plagiarized: Doomsday Clock: 20 damage"):
                // the last place it stands is read where every value is known so.
                let last = pattern.matches_last(&text).map(|values| self.values_in(values));
                if let Some(other) = last.filter(|(_, unknown)| unknown.is_empty()) {
                    (said, unknown) = other;
                }
            }
            if !unknown.is_empty() && pattern.is_narrow() {
                continue;
            }
            let whole =
                self.language.is_none() || unknown.iter().all(|value| own_words(value) < SENTENCE_WORDS);
            let own = whole.then(|| fill(entry, &said));
            if unknown.is_empty() {
                return own;
            }
            partly.get_or_insert(own);
        }
        self.printed(english).or(partly.flatten())
    }

    /// What a pattern's tokens stand for in the reader's words, and the values that are neither a number nor known
    /// to the language.
    fn values_in<'k>(self, values: Vec<Param<'k>>) -> (Vec<Param<'k>>, Vec<String>) {
        let mut unknown = Vec::new();
        let said = values
            .into_iter()
            .map(|(name, value)| {
                let own = self
                    .entry(&value)
                    .map(str::to_string)
                    .or_else(|| self.matched(&value))
                    .or_else(|| self.named(&value));
                if own.is_none() && !is_number(&value) {
                    unknown.push(value.clone());
                }
                (name, own.unwrap_or(value))
            })
            .collect();
        (said, unknown)
    }

    /// R10100000: the words for a card's filled face, or a line of one, which a script gives a rest-of-game badge as
    /// its label. A card's text is a sentence, so one without a stop is not looked for.
    fn printed(self, english: &str) -> Option<String> {
        let tongue = self.tongue(false);
        if tongue.is_english() || !english.contains('.') {
            return None;
        }
        registered_catalog().iter().find_map(|(id, def)| {
            [(false, &def.base.text), (true, &def.radiant.text)]
                .into_iter()
                .find_map(|(radiant, text)| {
                    let own = |line: Option<usize>, printed: &str| {
                        let numbers = numbers_in(printed, english)?;
                        let words = tongue.template(id, radiant)?;
                        let words = match line {
                            None => words,
                            Some(_) if words.lines().count() != text.lines().count() => return None,
                            Some(line) => words.lines().nth(line)?,
                        };
                        Some(fill_params_text(def, words, radiant, Some(&numbers)))
                    };
                    own(None, text).or_else(|| {
                        text.lines()
                            .enumerate()
                            .find_map(|(line, printed)| own(Some(line), printed))
                    })
                })
        })
    }

    /// R10100000: a card's English name, "Radiant " before it or not, or a keyword with its number, that a finished
    /// sentence holds, in the reader's words; `None` for any other value (a username) and for a card with no words.
    fn named(self, value: &str) -> Option<String> {
        let own_name = |english: &str| {
            let (id, def) = registered_catalog().iter().find(|(_, def)| def.name == english)?;
            // "" where the language has none: a name that reads the same in both ("Tommy Tempo") is still known.
            Some(self.tongue(false).name(id, "", Some(def))).filter(|name| !name.is_empty())
        };
        let radiant = |english: &str| {
            let style = self.tongue(false).ref_style();
            own_name(english).map(|name| format!("{}{name}{}", style.before, style.after))
        };
        own_name(value)
            .or_else(|| radiant(value.strip_prefix(RADIANT_WORD)?))
            .or_else(|| {
                let keyword = value
                    .rsplit_once(' ')
                    .filter(|(_, count)| is_number(count))
                    .map_or(value, |(keyword, _)| keyword);
                is_reader_keyword(self, keyword).then(|| reader_keyword(self, value))
            })
    }
}

/// The numbers that fill a card's `template` to make `text` (`fill_params`), or `None` when none do.
fn numbers_in(template: &str, text: &str) -> Option<IndexMap<String, i32>> {
    let mut numbers = IndexMap::new();
    let (mut template, mut text) = (template, text);
    while let Some((before, rest)) = template.split_once('{') {
        let (token, after) = rest.split_once('}')?;
        text = text.strip_prefix(before)?;
        let sign = usize::from(text.starts_with('-'));
        let digits = text[sign..].bytes().take_while(u8::is_ascii_digit).count();
        let (number, left) = text.split_at(sign + digits);
        let number: i32 = number.parse().ok()?;
        let mut words = token.split('|');
        let key = words.next()?;
        text = match (words.next(), words.next()) {
            (Some(one), Some(many)) => {
                left.strip_prefix(' ')?
                    .strip_prefix(if number == 1 { one } else { many })?
            }
            _ => left,
        };
        numbers.insert(key.to_string(), number);
        template = after;
    }
    (text == template).then_some(numbers)
}

/// "3", "+2", "1,000" or "0.5".
fn is_number(value: &str) -> bool {
    value.contains(|c: char| c.is_ascii_digit())
        && value
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '+' | '-'))
}

pub fn fill(text: &str, params: &[Param<'_>]) -> String {
    let mut out = String::with_capacity(text.len());
    let chars: Vec<char> = text.chars().collect();
    let mut at = 0;
    while at < chars.len() {
        if chars[at] == '{' {
            let mut to = at + 1;
            while to < chars.len() && (chars[to].is_ascii_alphanumeric() || chars[to] == '_') {
                to += 1;
            }
            if to > at + 1 && chars.get(to) == Some(&'}') {
                let name: String = chars[at + 1..to].iter().collect();
                match params.iter().find(|(known, _)| *known == name) {
                    Some((_, value)) => out.push_str(value),
                    None => out.extend(&chars[at..=to]),
                }
                at = to + 1;
                continue;
            }
        }
        out.push(chars[at]);
        at += 1;
    }
    out
}

/// A dictionary key as a pattern: literal stretches around its tokens. A token in parentheses stands for one
/// or more non-parenthesis characters, any other for one or more of anything, as few as lets the rest match.
struct Pattern<'a> {
    literals: Vec<Vec<char>>,
    tokens: Vec<(&'a str, bool)>,
}

impl<'a> Pattern<'a> {
    fn of(key: &'a str) -> Pattern<'a> {
        let bytes = key.as_bytes();
        let mut literals = Vec::new();
        let mut tokens = Vec::new();
        let mut last = 0;
        let mut at = 0;
        while at < bytes.len() {
            if bytes[at] == b'{' {
                let mut to = at + 1;
                while to < bytes.len() && (bytes[to].is_ascii_alphanumeric() || bytes[to] == b'_') {
                    to += 1;
                }
                if to > at + 1 && bytes.get(to) == Some(&b'}') {
                    literals.push(key[last..at].chars().collect());
                    let enclosed = key[..at].ends_with('(') && key[to + 1..].starts_with(')');
                    tokens.push((&key[at + 1..to], enclosed));
                    last = to + 1;
                }
            }
            at += 1;
        }
        literals.push(key[last..].chars().collect());
        Pattern { literals, tokens }
    }

    /// Whether the key has too few words of its own for a value that is neither a number nor in the language's words.
    fn is_narrow(&self) -> bool {
        let own: usize = self
            .literals
            .iter()
            .map(|literal| own_words(&literal.iter().collect::<String>()))
            .sum();
        own < MIN_PATTERN_WORDS && !self.tokens.iter().all(|(_, enclosed)| *enclosed)
    }

    /// The values, each as short as lets the rest match.
    fn matches(&self, text: &[char]) -> Option<Vec<(&'a str, String)>> {
        self.read(text, false)
    }

    /// The values, each as long as lets the rest match.
    fn matches_last(&self, text: &[char]) -> Option<Vec<(&'a str, String)>> {
        self.read(text, true)
    }

    fn read(&self, text: &[char], last: bool) -> Option<Vec<(&'a str, String)>> {
        let first = self.literals.first()?;
        if !text.starts_with(first) {
            return None;
        }
        let mut found = Vec::with_capacity(self.tokens.len());
        self.go(text, 0, first.len(), last, &mut found).then_some(found)
    }

    fn go(&self, text: &[char], i: usize, at: usize, last: bool, found: &mut Vec<(&'a str, String)>) -> bool {
        let Some(&(name, enclosed)) = self.tokens.get(i) else {
            return at == text.len();
        };
        let literal = &self.literals[i + 1];
        // An enclosed value stops before the first parenthesis.
        let most = match text[at..].iter().position(|c| matches!(c, '(' | ')')) {
            Some(to) if enclosed => at + to,
            _ => text.len(),
        };
        let mut fits = |end: usize| {
            if !text[end..].starts_with(literal) {
                return false;
            }
            found.push((name, text[at..end].iter().collect()));
            if self.go(text, i + 1, end + literal.len(), last, found) {
                return true;
            }
            found.pop();
            false
        };
        if last {
            (at + 1..=most).rev().any(&mut fits)
        } else {
            (at + 1..=most).any(&mut fits)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_tokens_and_keeps_the_unknown() {
        assert_eq!(
            fill("{a} of {b} and {c}", &[("a", "1".into()), ("b", "2".into())]),
            "1 of 2 and {c}"
        );
        assert_eq!(fill("no tokens {", &[]), "no tokens {");
    }

    #[test]
    fn a_pattern_matches_lazily_and_anchored() {
        let pattern = Pattern::of("Stage {n} of {of}, {name}");
        let text: Vec<char> = "Stage 2 of 3, Comradery, Ltd".chars().collect();
        let values = pattern.matches(&text).expect("matches");
        assert_eq!(
            values,
            vec![
                ("n", "2".to_string()),
                ("of", "3".to_string()),
                ("name", "Comradery, Ltd".to_string())
            ]
        );
        assert!(pattern.matches(&"Stage".chars().collect::<Vec<_>>()).is_none());
    }

    #[test]
    fn a_token_in_parentheses_takes_no_parenthesis() {
        let pattern = Pattern::of("costs ({cost}) now");
        assert!(
            pattern
                .matches(&"costs (3) now".chars().collect::<Vec<_>>())
                .is_some()
        );
        assert!(
            pattern
                .matches(&"costs ((3)) now".chars().collect::<Vec<_>>())
                .is_none()
        );
    }

    #[test]
    fn english_reads_as_itself_and_chinese_looks_the_sentence_up() {
        assert_eq!(Words::new(Locale::En).say("Cast on draw"), "Cast on draw");
        assert_eq!(Words::new(Locale::ZhCn).say("Cast on draw"), "抽到时施放");
        assert_eq!(
            Words::new(Locale::ZhCn).say("A sentence nobody wrote"),
            "A sentence nobody wrote"
        );
        assert_eq!(
            Words::new(Locale::ZhCn).say_with("Brittle {n}: crumbles at 0", &[("n", "3".into())]),
            "易碎3：降至0时碎裂"
        );
        assert_eq!(
            Words::new(Locale::En).say_with("Brittle {n}: crumbles at 0", &[("n", "3".into())]),
            "Brittle 3: crumbles at 0"
        );
    }

    /// An empty `{}` and an unclosed one are no token; a token is in parentheses only between both.
    #[test]
    fn an_empty_or_unclosed_brace_is_no_token() {
        assert_eq!(
            fill("{} and {a}", &[("", "X".into()), ("a", "1".into())]),
            "{} and 1"
        );
        assert_eq!(fill("{a and", &[("a", "1".into())]), "{a and");
        assert!(Pattern::of("a {} b").tokens.is_empty());
        assert!(Pattern::of("a {b c").tokens.is_empty());
        assert!(Pattern::of("ends with {a").tokens.is_empty());
        assert_eq!(Pattern::of("costs ({n} now").tokens, vec![("n", false)]);
        assert_eq!(Pattern::of("costs {n}) now").tokens, vec![("n", false)]);
    }

    #[test]
    fn r10100000_a_key_with_one_word_of_its_own_stands_for_what_the_language_knows() {
        let zh = Words::new(Locale::ZhCn);
        assert_eq!(zh.say("Trade offer now"), "本回合：交易提议");
        assert_eq!(zh.say("Echo now"), "本回合：回响");
        assert_eq!(zh.say("Echo of thunder now"), "Echo of thunder now");
        assert_eq!(zh.say("Nobody wrote this now"), "Nobody wrote this now");
        assert_eq!(zh.say("Misses 67"), "未掷出67");
        assert_eq!(zh.say("Misses the bus"), "Misses the bus");
        assert_eq!(zh.say("Lands 1–33"), "掷出1–33");
    }

    #[test]
    fn r10100000_a_pattern_also_reads_from_the_last_place_its_text_stands() {
        let pattern = Pattern::of("{name}: {n} damage");
        let text: Vec<char> = "Copied: Clock: 20 damage".chars().collect();
        let value = |values: Option<Vec<Param<'_>>>| values.map(|values| values[0].1.clone());
        assert_eq!(value(pattern.matches(&text)).as_deref(), Some("Copied"));
        assert_eq!(
            value(pattern.matches_last(&text)).as_deref(),
            Some("Copied: Clock")
        );
    }

    #[test]
    fn r10100000_a_filled_text_gives_its_numbers_back() {
        let numbers = |text: &str| {
            numbers_in("Add {cards|card|cards}. It costs ({less}) less, or 2.", text)
                .map(|found| found.into_iter().collect::<Vec<_>>())
        };
        let found = |cards, less| Some(vec![("cards".to_string(), cards), ("less".to_string(), less)]);
        assert_eq!(numbers("Add 1 card. It costs (3) less, or 2."), found(1, 3));
        assert_eq!(numbers("Add 12 cards. It costs (-1) less, or 2."), found(12, -1));
        for other in [
            "Add 2 card. It costs (3) less, or 2.",
            "Add 1 card. It costs (3) less, or 3.",
            "Add a card. It costs (3) less, or 2.",
            "Add 1 card. It costs (3) less, or 2. More.",
        ] {
            assert_eq!(numbers(other), None, "{other}");
        }
    }

    #[test]
    fn a_chinese_sentence_is_read_through_its_pattern() {
        let zh = Words::new(Locale::ZhCn);
        assert_eq!(zh.say("Stage 2 of 3, Comradery"), "第2/3阶段，同袍之谊");
    }
}
