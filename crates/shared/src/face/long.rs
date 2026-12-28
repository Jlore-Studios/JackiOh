//! Long descriptions (#5693, R5693000): a card whose catalog text is shorthand, cut to fit its face (R1017000),
//! spells its rules out in whole sentences in its detail view, under its faces and above its glossary. The words
//! are `data/long-texts.json`'s by card id (base face, and Radiant face where they differ), with the declared
//! numbers as `{key}`s filled as the whole text's are (R386), a Radiant face marking what its base lacks (R277);
//! a reference stays a reference (R279). Only a collection face printing the build's catalog text has one, in
//! the reader's language. No rule reads them (R366, CLAUDE.md rule 7).
//!
//! A card gets one when its text, on either face: (1) names an effect without its target or recipient; (2) uses
//! a variable (X, "per", "for each") without saying what it counts; (3) moves a card without naming both zones;
//! (4) gives a trigger or duration without saying whose turn or which event; (5) gives a trigger a limit or a
//! stop condition it doesn't state; (6) prints a short form or clamps, when its whole text also fails 1 to 5.
//!
//! How to write one: second person; name every target, what X counts, both zones of a move and whose turn a
//! trigger waits for; list each mode of a choice; a keyword by its glossary label (§5); every declared number
//! its face prints as its `{key}` (the check below holds it); `\n` between paragraphs. The facts are the card's
//! §8 row's, and its script's where the row is silent.

use std::fmt;

use jackioh_engine::CardDefs;
use serde::de::{DeserializeSeed, Deserializer, MapAccess, SeqAccess, Visitor};

use super::data::{LONG_TEXTS, LongPair, LongWords, find};
use super::language::Tongue;
use super::tuning::placeholder_keys;

/// A face's long description in the reader's language, `{key}`s unfilled: a Radiant face's own words, else its
/// base face's. `None` without one, or without words in that language.
pub fn long_words<'a>(def_id: &str, radiant: bool, tongue: Tongue<'a>) -> Option<&'a str> {
    let (base, on_radiant) = find(LONG_TEXTS, def_id)?;
    let face: &LongWords = match on_radiant {
        Some(own) if radiant => own,
        _ => base,
    };
    tongue.written(face.en, face.zh)
}

/// What is wrong with `table` against `catalog`, a line a problem: an unknown id, a `{key}` that is no number
/// of its card, a printed number the description leaves out, faces whose texts differ under one description.
pub fn long_text_problems(table: &[(&str, LongPair)], catalog: &CardDefs) -> Vec<String> {
    let mut problems = Vec::new();
    for (id, (base, radiant)) in table {
        let Some(def) = catalog.get(*id) else {
            problems.push(format!("{id}: no card in the catalog has this id"));
            continue;
        };
        let declared: Vec<&str> = def
            .params
            .iter()
            .flatten()
            .map(|param| param.key.as_str())
            .collect();
        let all_words = [Some(base), radiant.as_ref()]
            .into_iter()
            .flatten()
            .flat_map(|words| [Some(words.en), words.zh])
            .flatten();
        for words in all_words {
            for key in placeholder_keys(words) {
                if !declared.contains(&key) {
                    problems.push(format!("{id}: {{{key}}} is no number {} declares", def.name));
                }
            }
        }
        let radiant_en = radiant.as_ref().map_or(base.en, |words| words.en);
        for (face, text, en) in [
            ("base face", &def.base.text, base.en),
            ("Radiant face", &def.radiant.text, radiant_en),
        ] {
            let written = placeholder_keys(en);
            for key in placeholder_keys(text) {
                if !written.contains(&key) {
                    problems.push(format!(
                        "{id}: its {face} prints {{{key}}}, which its long description leaves out"
                    ));
                }
            }
        }
        if radiant.is_none() && def.base.text != def.radiant.text {
            problems.push(format!(
                "{id}: its faces' texts differ, so its long description needs Radiant words of its own"
            ));
        }
    }
    problems
}

/// The file as written, for `repeated_keys`: JSON keeps the last of two equal keys, so a card written twice
/// would silently lose its first words in `build.rs`.
pub const LONG_TEXTS_JSON: &str = include_str!("../../data/long-texts.json");

/// Every key an object of `json` repeats, by path (`texts.core-024`), in order; `None` when it is not JSON.
pub fn repeated_keys(json: &str) -> Option<Vec<String>> {
    let mut found = Vec::new();
    let mut reader = serde_json::Deserializer::from_str(json);
    Walk {
        path: String::new(),
        found: &mut found,
    }
    .deserialize(&mut reader)
    .ok()?;
    reader.end().ok()?;
    Some(found)
}

/// One value of `repeated_keys`'s walk, at `path`.
struct Walk<'f> {
    path: String,
    found: &'f mut Vec<String>,
}

impl<'de> DeserializeSeed<'de> for Walk<'_> {
    type Value = ();

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> {
        deserializer.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Walk<'_> {
    type Value = ();

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("JSON")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        let mut seen: Vec<String> = Vec::new();
        while let Some(key) = map.next_key::<String>()? {
            let path = format!("{}{key}", self.path);
            if seen.contains(&key) {
                self.found.push(path.clone());
            } else {
                seen.push(key);
            }
            map.next_value_seed(Walk {
                path: format!("{path}."),
                found: &mut *self.found,
            })?;
        }
        Ok(())
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<(), A::Error> {
        while seq
            .next_element_seed(Walk {
                path: self.path.clone(),
                found: &mut *self.found,
            })?
            .is_some()
        {}
        Ok(())
    }

    fn visit_str<E>(self, _: &str) -> Result<(), E> {
        Ok(())
    }

    fn visit_bool<E>(self, _: bool) -> Result<(), E> {
        Ok(())
    }

    fn visit_i64<E>(self, _: i64) -> Result<(), E> {
        Ok(())
    }

    fn visit_u64<E>(self, _: u64) -> Result<(), E> {
        Ok(())
    }

    fn visit_f64<E>(self, _: f64) -> Result<(), E> {
        Ok(())
    }

    fn visit_unit<E>(self) -> Result<(), E> {
        Ok(())
    }
}

/// The ids in `json`'s `texts`, in order; `None` when it is not the long descriptions' shape.
pub fn written_ids(json: &str) -> Option<Vec<String>> {
    #[derive(serde::Deserialize)]
    struct File {
        texts: indexmap::IndexMap<String, serde::de::IgnoredAny>,
    }
    let file: File = serde_json::from_str(json).ok()?;
    Some(file.texts.into_keys().collect())
}

/// One line per place `ids` breaks the catalog's order, each id checked against the set it is filed under.
/// An unknown id is `long_text_problems`'s to name.
pub fn long_text_order_problems(ids: &[String], catalog: &CardDefs) -> Vec<String> {
    let mut problems = Vec::new();
    let mut last: Option<(usize, &str)> = None;
    for id in ids {
        let Some((at, _, def)) = catalog.get_full(id.as_str()) else {
            continue;
        };
        if let Some((before, previous)) = last
            && at < before
        {
            problems.push(format!(
                "{id}: a card of {:?} filed after {previous}, which the catalog lists later",
                def.set
            ));
        }
        last = Some((at, id.as_str()));
    }
    problems
}
