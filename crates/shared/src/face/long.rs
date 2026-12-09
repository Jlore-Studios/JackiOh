//! Long descriptions (issue #5693, R5693000): a card whose catalog text is shorthand, cut to fit its face (#1017,
//! R1017000), spells its rules out in whole sentences in its detail view, under its faces and above its glossary.
//! The words are `data/long-texts.json`'s, by card id: its base face's, and its Radiant face's where they differ.
//! They hold the card's declared numbers as `{key}`s, filled as its whole text's are (R386), a Radiant face
//! marking what its base face's long description lacks (R277); a reference stays a reference (R279). Only a
//! collection face printing the build's catalog text has one, in the reader's language: none in play, none for
//! an older text and none for a Chinese face without `zh`. No rule reads them (R366, CLAUDE.md rule 7).
//!
//! A card gets one when its text, on either face: (1) names an effect without its target or recipient; (2) uses
//! a variable (X, "per", "for each") without saying what it counts; (3) moves a card without naming where it
//! comes from or goes to; (4) gives a trigger or duration without saying whose turn or which event; (5) prints
//! a short form or clamps, when its whole text also fails 1 to 4.
//!
//! How to write one: second person ("you", "your"); every target, what X counts, both zones of a move and whose
//! turn a trigger waits for named; each mode of a choice listed; a keyword by its glossary label (§5); a declared
//! number as its `{key}`, every one its face prints (the check below holds it to that); `\n` between paragraphs.
//! The facts are the card's §8 row's, and its script's where the row is silent.

use std::fmt;

use jackioh_engine::CardDefs;
use serde::de::{DeserializeSeed, Deserializer, MapAccess, SeqAccess, Visitor};

use super::data::{LONG_TEXTS, LongPair, LongWords, find};
use super::tuning::placeholder_keys;

/// The long description of a card's face in the reader's language, `{key}`s unfilled: a Radiant face's own words
/// where it has them, else its base face's. `None` for a card without one, or without words in that language.
pub fn long_words(def_id: &str, radiant: bool, chinese: bool) -> Option<&'static str> {
    let (base, on_radiant) = find(LONG_TEXTS, def_id)?;
    let face: &LongWords = match on_radiant {
        Some(own) if radiant => own,
        _ => base,
    };
    if chinese { face.zh } else { Some(face.en) }
}

/// What is wrong with `table` against `catalog`, one line a problem: an id no card has, a `{key}` that is no
/// number of its card, a number a face prints that its long description leaves out, and faces whose texts
/// differ under one long description.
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

/// The long descriptions' file as written, for `repeated_keys`: a JSON object keeps the last of two equal keys,
/// so a card written twice would lose its first words without a word from `build.rs`.
pub const LONG_TEXTS_JSON: &str = include_str!("../../data/long-texts.json");

/// Every key an object of `json` repeats, by its path (`texts.core-024`), in the order met; `None` when `json` is
/// not JSON.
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

/// The card ids `json`'s `texts` holds, in the order written; `None` when it is not the long descriptions' shape.
pub fn written_ids(json: &str) -> Option<Vec<String>> {
    #[derive(serde::Deserialize)]
    struct File {
        texts: indexmap::IndexMap<String, serde::de::IgnoredAny>,
    }
    let file: File = serde_json::from_str(json).ok()?;
    Some(file.texts.into_keys().collect())
}

/// What is wrong with the order of `ids` against `catalog`, one line a problem: the file keeps the catalog's
/// order, so a set's cards sit together and each id is checked against the set it is filed under. An id no
/// card has is `long_text_problems`'s to name.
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
