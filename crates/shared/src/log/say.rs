//! A log line's words as spans: a sentence in the reader's language with its `{name}`s filled from parts, as
//! the web's `t(english, params)` did (`i18n.ts`), and the capital a line opens with.

use crate::face::tuning::MINUS;
use crate::face::types::{Locale, RichText, Span};
use crate::face::words::Words;

pub enum Part {
    Text(String),
    Spans(Vec<Span>),
}

impl From<&str> for Part {
    fn from(text: &str) -> Part {
        Part::Text(text.to_string())
    }
}

impl From<String> for Part {
    fn from(text: String) -> Part {
        Part::Text(text)
    }
}

impl From<i32> for Part {
    fn from(number: i32) -> Part {
        Part::Text(number.to_string())
    }
}

impl From<usize> for Part {
    fn from(number: usize) -> Part {
        Part::Text(number.to_string())
    }
}

pub fn signed(number: i32) -> String {
    if number < 0 {
        format!("{MINUS}{}", number.unsigned_abs())
    } else {
        format!("+{number}")
    }
}

impl From<Vec<Span>> for Part {
    fn from(spans: Vec<Span>) -> Part {
        Part::Spans(spans)
    }
}

/// A sentence as the line's words; a `{name}` with no part stays as written, as `fill` left it.
pub fn sentence(words: Words, english: &str, parts: &[(&str, Part)]) -> Vec<Span> {
    let template: Vec<char> = words.say_with(english, &[]).chars().collect();
    let mut out: Vec<Span> = Vec::new();
    let mut plain = String::new();
    let mut at = 0;
    while at < template.len() {
        if template[at] == '{' {
            let mut to = at + 1;
            while to < template.len() && (template[to].is_ascii_alphanumeric() || template[to] == '_') {
                to += 1;
            }
            if to > at + 1 && template.get(to) == Some(&'}') {
                let name: String = template[at + 1..to].iter().collect();
                if let Some((_, part)) = parts.iter().find(|(known, _)| *known == name) {
                    match part {
                        Part::Text(text) => plain.push_str(text),
                        Part::Spans(spans) => {
                            flush(&mut out, &mut plain);
                            out.extend(spans.iter().cloned());
                        }
                    }
                    at = to + 1;
                    continue;
                }
            }
        }
        plain.push(template[at]);
        at += 1;
    }
    flush(&mut out, &mut plain);
    out
}

fn flush(out: &mut Vec<Span>, plain: &mut String) {
    if !plain.is_empty() {
        out.push(Span::Text {
            text: std::mem::take(plain),
        });
    }
}

pub fn plain_words(spans: &[Span]) -> String {
    spans
        .iter()
        .map(|span| match span {
            Span::Text { text } | Span::Number { text, .. } | Span::Value { text, .. } => text.clone(),
            Span::Keyword { children, .. } | Span::Card { children, .. } | Span::Mark { children } => {
                plain_words(children)
            }
        })
        .collect()
}

const OWN_WORDS: [&str; 4] = ["a", "an", "your", "the"];

fn opens_with_own_words(text: &str) -> bool {
    OWN_WORDS.iter().any(|word| {
        text.strip_prefix(word)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
    })
}

/// An English phrase as a line opens with it. In a `Language` the phrase stays as written: its words may
/// stand anywhere in the line, which `opening_capital` opens (R9596000).
pub fn capitalised(words: Words, text: &str) -> String {
    if words.language.is_some() || !opens_with_own_words(text) {
        return text.to_string();
    }
    opening(words.locale, text)
}

/// `capitalised`, of a line's spans.
pub fn capitalised_spans(words: Words, mut spans: Vec<Span>) -> Vec<Span> {
    if words.language.is_none() && opens_with_own_words(&plain_words(&spans)) {
        capitalise_first(words.locale, &mut spans);
    }
    spans
}

/// R9596000: a finished line opening with a capital, by the letters of `locale`.
pub fn opening_capital(locale: Locale, mut spans: Vec<Span>) -> Vec<Span> {
    capitalise_first(locale, &mut spans);
    spans
}

/// `text` with its first letter a capital: a Turkish "i" is "İ".
fn opening(locale: Locale, text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some('i') if locale == Locale::Tr => format!("İ{}", chars.as_str()),
        Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
        None => String::new(),
    }
}

fn capitalise_first(locale: Locale, spans: &mut [Span]) -> bool {
    for span in spans {
        match span {
            Span::Text { text } | Span::Number { text, .. } | Span::Value { text, .. } => {
                if !text.is_empty() {
                    *text = opening(locale, text);
                    return true;
                }
            }
            Span::Keyword { children, .. } | Span::Card { children, .. } | Span::Mark { children } => {
                if capitalise_first(locale, children) {
                    return true;
                }
            }
        }
    }
    false
}

pub fn rich(spans: Vec<Span>) -> RichText {
    RichText {
        full: plain_words(&spans),
        spans,
        unlinked: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sentence_fills_its_tokens_in_the_readers_words() {
        let parts = [
            ("seat", Part::from("You")),
            ("card", Part::from("Pointmaster")),
            ("cost", Part::from(3)),
        ];
        let spans = sentence(Words::new(Locale::En), "{seat} played {card} for {cost}", &parts);
        assert_eq!(plain_words(&spans), "You played Pointmaster for 3");
        let zh = sentence(
            Words::new(Locale::ZhCn),
            "{seat} played {card} for {cost}",
            &parts,
        );
        assert_eq!(plain_words(&zh), "You打出了Pointmaster，花费3");
    }

    #[test]
    fn a_token_with_no_part_stays_as_written() {
        let spans = sentence(
            Words::new(Locale::En),
            "{seat} did {what}",
            &[("seat", Part::from("You"))],
        );
        assert_eq!(plain_words(&spans), "You did {what}");
    }

    /// As `fill` read a token (`\{(\w+)\}`): an empty brace pair or a never-closed name is no token.
    #[test]
    fn an_empty_or_unclosed_brace_is_no_token() {
        let parts = [("", Part::from("nothing")), ("card", Part::from("Pointmaster"))];
        let said = |template: &str| plain_words(&sentence(Words::new(Locale::En), template, &parts));
        assert_eq!(said("{} hit"), "{} hit");
        assert_eq!(said("Hit {card"), "Hit {card");
        assert_eq!(said("{card hit"), "{card hit");
    }

    #[test]
    fn a_term_stands_as_its_own_span() {
        let term = vec![Span::Text { text: "Taunt".into() }];
        let spans = sentence(
            Words::new(Locale::En),
            "{target} gained {keyword}",
            &[("target", Part::from("It")), ("keyword", Part::from(term))],
        );
        assert_eq!(spans.len(), 2);
        assert_eq!(plain_words(&spans), "It gained Taunt");
    }

    #[test]
    fn only_the_logs_own_words_take_a_capital() {
        let english = Words::new(Locale::En);
        let cap = |text: &str| capitalised(english, text);
        assert_eq!(cap("your hero"), "Your hero");
        assert_eq!(cap("the opponent's lane 1"), "The opponent's lane 1");
        assert_eq!(cap("a unit"), "A unit");
        assert_eq!(cap("an effect"), "An effect");
        assert_eq!(cap("a"), "A");
        assert_eq!(cap("another card"), "another card");
        assert_eq!(cap("theatre"), "theatre");
        assert_eq!(cap("Pointmaster"), "Pointmaster");
        let spans = capitalised_spans(
            english,
            vec![
                Span::Text { text: "your".into() },
                Span::Text { text: " hero".into() },
            ],
        );
        assert_eq!(plain_words(&spans), "Your hero");
    }
}
