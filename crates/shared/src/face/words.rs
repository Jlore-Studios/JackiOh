//! The reader's words: `t()`, as the web's `i18n.ts` did it for a face. The English stays the key; a
//! language is a dictionary, Chinese's compiled in (`data/zh-CN.json`, English sentence to words) and any other's
//! handed in (`language.rs`); English needs none.
//! The engine's sentences arrive complete from Rust (a quest's goal, an aura, a badge), so a key holding
//! `{name}` tokens also matches a finished sentence, each value looked up in turn. `said` is that lookup, strict:
//! it answers only where every value is known (R10100000). The screens ask it too (`FaceCall::Sentence`), so a
//! sentence reads the same wherever it is drawn.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::OnceLock;

use super::data::{ZH_CN, find};
use super::known;
use super::language::{Language, Tongue};
use super::patterns::{Pattern, own_words, patterns_of};
use super::types::Locale;

/// The fewest words of its own a captured value holds to count as a sentence no entry translates (R9596000).
const SENTENCE_WORDS: usize = 2;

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
        self.said(english)
            .or_else(|| self.matched(english))
            .unwrap_or_else(|| {
                // A number or a sign reads the same in every language.
                if own_words(english) > 0 {
                    self.miss();
                }
                english.to_string()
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

    fn patterns(self) -> &'l [Pattern] {
        static CHINESE: OnceLock<Vec<Pattern>> = OnceLock::new();
        match self.locale {
            Locale::ZhCn => CHINESE.get_or_init(|| patterns_of(ZH_CN.iter().map(|(key, _)| *key))),
            _ => self.language.map_or(&[], |own| &own.patterns),
        }
    }

    /// R10100000: the reader's words for a finished English sentence, `None` where the language lacks it or any
    /// part of it: a username is no part anyone translates. English has none to look up.
    pub fn said(self, english: &str) -> Option<String> {
        if self.tongue(false).is_english() {
            return None;
        }
        Saying {
            words: self,
            memo: BTreeMap::new(),
        }
        .said(english)
    }

    /// A `{name}` key that matches a complete English sentence looks each value up in turn; values are
    /// shorter than the sentence, so the lookup ends. R9596000: in a `Language`, a value that is a sentence
    /// with no entry leaves the whole in English, so none reads half translated.
    fn matched(self, english: &str) -> Option<String> {
        for pattern in self.patterns().iter().filter(|pattern| pattern.wide) {
            let Some(values) = pattern.values(english, &mut |_| true) else {
                continue;
            };
            let entry = self.entry(&pattern.key)?;
            let mut said: Vec<Param<'_>> = Vec::with_capacity(values.len());
            for (name, value) in values {
                let own = self.said(value).or_else(|| self.matched(value));
                if own.is_none() && self.language.is_some() && own_words(value) >= SENTENCE_WORDS {
                    return None;
                }
                said.push((name, own.unwrap_or_else(|| value.to_string())));
            }
            return Some(fill(entry, &said));
        }
        None
    }
}

/// A number, a sign or a formula ("+2/+2") reads the same in every language. One that ends as a sentence or a part
/// of it does has taken a mark that is its key's to place ("Armor 3.").
pub(super) fn is_number(text: &str) -> bool {
    own_words(text) == 0 && !text.ends_with(['.', ',', ':', ';'])
}

/// One `said`: what each text in the sentence reads as, kept while it runs, since the ways to split a sentence
/// share their parts.
struct Saying<'l> {
    words: Words<'l>,
    memo: BTreeMap<String, Option<String>>,
}

impl Saying<'_> {
    fn said(&mut self, english: &str) -> Option<String> {
        if let Some(own) = self.words.entry(english) {
            return Some(own.to_string());
        }
        if is_number(english) {
            return Some(english.to_string());
        }
        if let Some(found) = self.memo.get(english) {
            return found.clone();
        }
        // A key with words of its own comes before a card's printed text, which comes before a key that only
        // joins: "Deal 2 damage. Draw 1." may be a card's whole text and two crafted effects as well.
        let words = self.words;
        let found = known::name(words, english)
            .or_else(|| self.keyed(english, true))
            .or_else(|| known::printed(words, english))
            .or_else(|| self.keyed(english, false));
        self.memo.insert(english.to_string(), found.clone());
        found
    }

    fn keyed(&mut self, english: &str, wide: bool) -> Option<String> {
        self.words
            .patterns()
            .iter()
            .filter(|pattern| pattern.wide == wide)
            .find_map(|pattern| {
                let values = pattern.values(english, &mut |value| self.said(value).is_some())?;
                let said: Vec<Param<'_>> = values
                    .into_iter()
                    .map(|(name, value)| Some((name, self.said(value)?)))
                    .collect::<Option<_>>()?;
                Some(fill(self.words.entry(&pattern.key)?, &said))
            })
    }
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
    }

    #[test]
    fn a_chinese_sentence_is_read_through_its_pattern() {
        let zh = Words::new(Locale::ZhCn);
        assert_eq!(zh.say("Stage 2 of 3, Comradery"), "第2/3阶段，同袍之谊");
    }
}
