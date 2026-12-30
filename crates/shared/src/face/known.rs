//! R10100000: what a finished sentence may hold beside the dictionary's own words, and how each reads in the
//! reader's: a card's name, a frame word, a keyword with its number, and the text a card prints, which a script
//! may give a badge as its label. Nothing else is known: a username is no word of the game's.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use indexmap::IndexMap;
use jackioh_engine::catalog::{past_def, past_ids_of, registered_catalog, versioned_name};
use jackioh_engine::config::{CRAFT_ADJECTIVES, CRAFT_NOUNS, STARSHIP_NAMES};
use jackioh_engine::subsystems::field_craft::field_names;
use jackioh_engine::wire::{CardType, KeywordKind, Tag};

use super::chinese::reader_keyword;
use super::glossary::row_of;
use super::refs::RADIANT_WORD;
use super::tuning::fill_params_text;
use super::words::{Words, is_number};

/// What a Potion made of a crafted name adds around it (`CraftRecipe::name`).
const POTION: &str = " Potion";
const HUGE: &str = "HUGE ";

/// What opens the key of a declared number's name in the dictionaries.
const NUMBER: &str = "number: ";

/// A card's name, "Radiant " before it or not, a type, a tag, or a keyword with or without its number.
pub fn name(words: Words<'_>, english: &str) -> Option<String> {
    let tongue = words.tongue(false);
    card(words, english)
        .or_else(|| {
            let style = tongue.ref_style();
            let card = card(words, english.strip_prefix(RADIANT_WORD)?)?;
            Some(format!("{}{card}{}", style.before, style.after))
        })
        .or_else(|| {
            let type_ = english.parse::<CardType>().ok()?;
            Some(tongue.type_word(type_).to_string())
        })
        .or_else(|| {
            let tag = english.parse::<Tag>().ok()?;
            Some(tongue.tag_word(tag).to_string())
        })
        .or_else(|| {
            let kind = english
                .rsplit_once(' ')
                .filter(|(_, number)| is_number(number))
                .map_or(english, |(kind, _)| kind);
            let term = kind.parse::<KeywordKind>().is_ok() || row_of(kind).is_some();
            term.then(|| reader_keyword(words, english))
        })
        .or_else(|| {
            // A prompt offers a card's number under its key ("setCost (0)").
            let (key, value) = english.split_once(" (")?;
            let digits = value.strip_suffix(')').filter(|value| is_number(value))?;
            Some(format!("{} ({digits})", number_label(words, key)?))
        })
}

/// What a card's declared number is called in English: its key as words ("setCost", "set cost").
pub fn number_name(key: &str) -> String {
    let mut out = String::with_capacity(key.len() + 2);
    let mut before: Option<char> = None;
    for c in key.chars() {
        if c.is_ascii_uppercase() && before.is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit()) {
            out.push(' ');
        }
        out.extend(c.to_lowercase());
        before = Some(c);
    }
    out
}

/// Its name in the reader's words, from the entry that says it is a number's: "draw" alone is a tie as well.
pub fn number_words(words: Words<'_>, key: &str) -> Option<String> {
    words
        .entry(&format!("{NUMBER}{}", number_name(key)))
        .map(str::to_string)
}

/// `number_words` opening with a capital, as a label does.
pub fn number_label(words: Words<'_>, key: &str) -> Option<String> {
    number_words(words, key).map(|own| capitalized(&own))
}

pub fn capitalized(text: &str) -> String {
    let mut rest = text.chars();
    rest.next()
        .map(|first| first.to_uppercase().chain(rest).collect())
        .unwrap_or_default()
}

/// What past cards are called that no card is today, each with its past id.
fn past_names() -> &'static BTreeMap<&'static str, String> {
    static NAMES: OnceLock<BTreeMap<&'static str, String>> = OnceLock::new();
    NAMES.get_or_init(|| {
        registered_catalog()
            .iter()
            .flat_map(|(id, now)| past_ids_of(id).into_iter().map(move |past| (now, past)))
            .filter_map(|(now, past)| Some((now, past_def(&past)?.name.as_str(), past)))
            .filter(|(now, name, _)| now.name != *name)
            .map(|(_, name, past)| (name, past))
            .collect()
    })
}

fn card(words: Words<'_>, english: &str) -> Option<String> {
    let tongue = words.tongue(false);
    if let Some((name, version)) = english.strip_suffix(']').and_then(|own| own.split_once(" [")) {
        return Some(versioned_name(&card(words, name)?, version));
    }
    if let Some((id, def)) = registered_catalog().iter().find(|(_, def)| def.name == english) {
        return Some(tongue.name(id, english, Some(def)));
    }
    if let Some(id) = past_names().get(english) {
        return Some(tongue.name(id, english, past_def(id)));
    }
    // A crafted card's name and a launched Starship's are English on their faces too.
    if is_crafted(english) || STARSHIP_NAMES.iter().any(|(ship, _)| *ship == english) {
        return Some(english.to_string());
    }
    tongue.fused_name(english)
}

fn is_crafted(name: &str) -> bool {
    let plain = name
        .strip_suffix(POTION)
        .map_or(name, |potion| potion.strip_prefix(HUGE).unwrap_or(potion));
    let coded = plain
        .split_once(' ')
        .is_some_and(|(first, last)| CRAFT_ADJECTIVES.contains(&first) && CRAFT_NOUNS.contains(&last));
    coded || field_names().iter().any(|field| field == name)
}

/// The words of a card whose printed face, or a line of it, fills to `english`. A card's text is a sentence, so
/// one without a stop is not looked for.
pub fn printed(words: Words<'_>, english: &str) -> Option<String> {
    let tongue = words.tongue(false);
    if !english.contains('.') {
        return None;
    }
    registered_catalog().iter().find_map(|(id, def)| {
        [(false, &def.base.text), (true, &def.radiant.text)]
            .into_iter()
            .find_map(|(radiant, text)| {
                let filled = |template: &str, own: &dyn Fn() -> Option<String>| {
                    let numbers = numbers_in(template, english)?;
                    Some(fill_params_text(def, &own()?, radiant, Some(&numbers)))
                };
                let face = || tongue.template(id, radiant).map(str::to_string);
                filled(text, &face).or_else(|| {
                    text.lines().enumerate().find_map(|(at, line)| {
                        filled(line, &|| {
                            let own = face()?;
                            // A face laid out otherwise has no line that is this one.
                            (own.lines().count() == text.lines().count())
                                .then(|| own.lines().nth(at).map(str::to_string))?
                        })
                    })
                })
            })
    })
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_numbers_key_reads_as_words() {
        assert_eq!(number_name("drawLimit"), "draw limit");
        assert_eq!(number_name("x2Damage"), "x2 damage");
        assert_eq!(number_name("maxHP"), "max hp");
        assert_eq!(capitalized("élan"), "Élan");
        assert_eq!(capitalized(""), "");
    }

    #[test]
    fn the_numbers_of_a_filled_text_are_read_back() {
        let read = |text: &str| {
            numbers_in("Draw {draw|card|cards}. Deal {damage} damage.", text)
                .map(|numbers| numbers.into_values().collect::<Vec<_>>())
        };
        assert_eq!(read("Draw 1 card. Deal 12 damage."), Some(vec![1, 12]));
        assert_eq!(read("Draw 3 cards. Deal 2 damage."), Some(vec![3, 2]));
        assert_eq!(read("Draw 1 cards. Deal 2 damage."), None);
        assert_eq!(read("Draw 3 cards. Deal 2 damage. Win."), None);
        assert_eq!(read("Draw X cards. Deal 2 damage."), None);
    }

    #[test]
    fn a_crafted_name_is_known_with_or_without_its_potion() {
        assert!(is_crafted("Pure Closure"));
        assert!(is_crafted("HUGE Lazy Enum Potion"));
        assert!(is_crafted("The Fountain"));
        assert!(!is_crafted("Pure Evil"));
    }
}
