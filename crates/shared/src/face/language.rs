//! A reader's language that is not compiled in (R9596000): one JSON file, written by
//! `crates/tools/tests/export_card_text.rs` from `crates/cards/languages/<tag>.yaml`, that the host downloads
//! for a reader of that language alone and hands in. This crate keeps no copy: a call takes it as an argument
//! (`face::apply_in`, `log::apply_in`).
//!
//! `Tongue` is which words a card is drawn in: English, the compiled Chinese table (a flagged card's for every
//! reader, R1301, and a reader of Chinese's), or a `Language`. A word a `Language` lacks reads in English: a
//! name, a frame word, a sentence or one face's text at a time, never part of one.

use indexmap::IndexMap;
use jackioh_engine::catalog::find_def;
use jackioh_engine::wire::{CardDef, CardType, Keyword, KeywordKind, Tag, keyword_key};
use serde::Deserialize;

use super::chinese;
use super::data::{CHINESE_GLOSSARY, CHINESE_SPELLINGS, find};
use super::fused::{FUSED_LINE, FUSED_NAME};
use super::glossary::row_of;
use super::heroic::HeroicForm;
use super::patterns::{Pattern, patterns_of};
use super::quest::StageForm;
use super::refs::{RADIANT_WORD, RefStyle};
use super::types::{GlossaryEntry, Locale};
use super::words::{Words, fill};

/// The frame's words. Every field may be missing. A template stands where the word order differs by language.
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(deny_unknown_fields, rename_all = "camelCase", default)]
pub struct Terms {
    pub types: IndexMap<String, String>,
    pub tags: IndexMap<String, String>,
    /// What a tag's chip prints on a row of two or more (R5375000); one with none prints its whole word.
    pub tags_short: IndexMap<String, String>,
    pub rarities: IndexMap<String, String>,
    pub keywords: IndexMap<String, String>,
    /// A glossary entry's label by its id; its rule is a sentence.
    pub glossary: IndexMap<String, String>,
    /// R10101000: the other ways its card texts write a glossary entry, by its id ("exilia" for Exile).
    pub spellings: IndexMap<String, Vec<String>>,
    pub all_tribes: Option<String>,
    /// What joins a list of keywords.
    pub comma: Option<String>,
    /// What joins a list of phrases.
    pub separator: Option<String>,
    /// A token's type line, "Token {type}".
    pub token_type: Option<String>,
    /// A Fused token's name (R9157001), "Fused {word}".
    pub fused_name: Option<String>,
    /// How a text names a card's Radiant face (R279), "Radiant {name}".
    pub radiant_name: Option<String>,
    /// How a card text writes a staged Quest's lines (R2450000).
    pub quest: Option<QuestWords>,
    /// How a card text writes its Heroic line (R8395000).
    pub heroic: Option<HeroicWords>,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct QuestWords {
    pub lead: String,
    pub before: String,
    pub middle: String,
    pub stop: String,
    pub reward: String,
    pub count: [String; 2],
}

#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct HeroicWords {
    pub label: String,
    pub stop: String,
    pub split: Vec<String>,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(deny_unknown_fields, default)]
pub struct CardWords {
    pub name: Option<String>,
    pub base: Option<String>,
    pub radiant: Option<String>,
    /// R280: a preview label's English template to its own.
    pub previews: IndexMap<String, String>,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(rename = "//", default)]
    _header: Option<String>,
    locale: Locale,
    #[serde(default)]
    terms: Terms,
    #[serde(default)]
    sentences: IndexMap<String, String>,
    #[serde(default)]
    cards: IndexMap<String, CardWords>,
}

#[derive(Clone, Debug)]
pub struct Language {
    pub locale: Locale,
    pub terms: Terms,
    pub sentences: IndexMap<String, String>,
    pub cards: IndexMap<String, CardWords>,
    /// The sentences that match a finished one, in matching order.
    pub(super) patterns: Vec<Pattern>,
    /// R10101000: every label and spelling with its term, longest first.
    spellings: Vec<(String, &'static str)>,
}

fn spellings_of(terms: &Terms) -> Vec<(String, &'static str)> {
    let more = terms
        .spellings
        .iter()
        .flat_map(|(id, all)| all.iter().map(move |spelling| (id, spelling)));
    let mut out: Vec<(String, &'static str)> = terms
        .glossary
        .iter()
        .chain(more)
        .filter(|(_, spelling)| !spelling.is_empty())
        .filter_map(|(id, spelling)| Some((spelling.clone(), row_of(id)?.id)))
        .collect();
    out.sort_by_key(|(spelling, _)| std::cmp::Reverse(spelling.chars().count()));
    out
}

/// A word that is there: an empty one is missing, so no face or sentence is ever blank.
fn there(word: Option<&String>) -> Option<&str> {
    word.map(String::as_str).filter(|word| !word.is_empty())
}

fn english_text(def: &CardDef, radiant: bool) -> &str {
    if radiant {
        &def.radiant.text
    } else {
        &def.base.text
    }
}

impl Language {
    pub fn parse(json: &str) -> Result<Language, String> {
        let file: File = serde_json::from_str(json).map_err(|error| error.to_string())?;
        let patterns = patterns_of(file.sentences.keys().map(String::as_str));
        Ok(Language {
            spellings: spellings_of(&file.terms),
            locale: file.locale,
            terms: file.terms,
            sentences: file.sentences,
            cards: file.cards,
            patterns,
        })
    }

    pub fn sentence(&self, english: &str) -> Option<&str> {
        there(self.sentences.get(english))
    }

    fn card_name(&self, def_id: &str) -> Option<&str> {
        there(self.cards.get(def_id)?.name.as_ref())
    }

    fn face(&self, def_id: &str, radiant: bool) -> Option<&str> {
        let card = self.cards.get(def_id)?;
        there(if radiant {
            card.radiant.as_ref()
        } else {
            card.base.as_ref()
        })
    }
}

fn borrowed_name(own: &Language, naming: chinese::BorrowedNaming<'_>) -> Option<String> {
    match naming {
        chinese::BorrowedNaming::Card(id) => own.card_name(id).map(str::to_string),
        chinese::BorrowedNaming::Tag(tag) => {
            let word = there(own.terms.tags.get(tag.as_str()))?;
            Some(fill(
                there(own.terms.fused_name.as_ref())?,
                &[(FUSED_NAME, word.to_string())],
            ))
        }
        chinese::BorrowedNaming::Type(type_) => {
            let word = there(own.terms.types.get(type_.as_str()))?;
            Some(fill(
                there(own.terms.fused_name.as_ref())?,
                &[(FUSED_NAME, word.to_string())],
            ))
        }
    }
}

/// Which words a card, or a text of it, is drawn in.
#[derive(Clone, Copy, Debug, Default)]
pub enum Tongue<'a> {
    #[default]
    English,
    Chinese,
    Other(&'a Language),
}

impl<'a> Tongue<'a> {
    pub fn is_english(self) -> bool {
        matches!(self, Tongue::English)
    }

    pub fn is_chinese(self) -> bool {
        matches!(self, Tongue::Chinese)
    }

    pub fn is_other(self) -> bool {
        matches!(self, Tongue::Other(_))
    }

    pub fn type_word(self, type_: CardType) -> &'a str {
        match self {
            Tongue::Chinese => chinese::type_word(type_),
            Tongue::Other(own) => there(own.terms.types.get(type_.as_str())).unwrap_or(type_.as_str()),
            Tongue::English => type_.as_str(),
        }
    }

    pub fn tag_word(self, tag: Tag) -> &'a str {
        match self {
            Tongue::Chinese => chinese::tag_word(tag),
            Tongue::Other(own) => there(own.terms.tags.get(tag.as_str())).unwrap_or(tag.as_str()),
            Tongue::English => tag.as_str(),
        }
    }

    /// R5375000: a tag's short form in the reader's language; `None` where its chip prints the whole word.
    pub fn tag_short(self, tag: Tag) -> Option<&'a str> {
        match self {
            Tongue::Chinese => None,
            Tongue::Other(own) => there(own.terms.tags_short.get(tag.as_str())),
            Tongue::English => Some(super::model::tag_short(tag)),
        }
    }

    pub fn all_tribes(self) -> &'a str {
        match self {
            Tongue::Chinese => chinese::all_tribes_word(),
            Tongue::Other(own) => there(own.terms.all_tribes.as_ref()).unwrap_or(super::model::ALL_TRIBES),
            Tongue::English => super::model::ALL_TRIBES,
        }
    }

    pub fn keyword_kind(self, kind: KeywordKind) -> &'a str {
        match self {
            Tongue::Chinese => chinese::keyword_kind_word(kind),
            Tongue::Other(own) => there(own.terms.keywords.get(kind.as_str())).unwrap_or(kind.as_str()),
            Tongue::English => kind.as_str(),
        }
    }

    pub fn keyword(self, keyword: &Keyword) -> String {
        match (self, keyword.n()) {
            (Tongue::Chinese, _) => chinese::chinese_keyword(keyword),
            (Tongue::Other(own), Some(n)) => {
                let space = own.locale.number_space();
                format!("{}{space}{n}", self.keyword_kind(keyword.kind()))
            }
            (Tongue::Other(_), None) => self.keyword_kind(keyword.kind()).to_string(),
            (Tongue::English, _) => keyword_key(keyword),
        }
    }

    pub fn comma(self) -> &'a str {
        match self {
            Tongue::Chinese => chinese::CHINESE_COMMA,
            Tongue::Other(own) => there(own.terms.comma.as_ref()).unwrap_or(", "),
            Tongue::English => ", ",
        }
    }

    pub fn type_line(self, type_: CardType, token: bool) -> String {
        let word = self.type_word(type_);
        if !token {
            return word.to_string();
        }
        match self {
            Tongue::Chinese => format!("{}{word}", self.tag_word(Tag::Token)),
            Tongue::Other(Language { terms, .. })
                if terms.token_type.is_some() && terms.types.contains_key(type_.as_str()) =>
            {
                let template = terms.token_type.as_deref().unwrap_or_default();
                fill(template, &[("type", word.to_string())])
            }
            _ => format!("Token {}", type_.as_str()),
        }
    }

    /// The entry with its label and rule in these words; as is unless both are there.
    pub fn glossary(self, entry: GlossaryEntry) -> GlossaryEntry {
        let found = match self {
            Tongue::English => None,
            Tongue::Chinese => find(CHINESE_GLOSSARY, &entry.id).copied(),
            Tongue::Other(own) => there(own.terms.glossary.get(&entry.id)).zip(own.sentence(&entry.rule)),
        };
        match found {
            Some((label, rule)) => GlossaryEntry {
                label: label.to_string(),
                rule: rule.to_string(),
                ..entry
            },
            None => entry,
        }
    }

    /// R10101000: how a text in these words writes the terms `ids`, longest first. English has its own table.
    pub fn spellings(self, ids: &[&str]) -> Vec<(&'a str, &'static str)> {
        let named = |id: &str| ids.contains(&id);
        match self {
            Tongue::English => Vec::new(),
            Tongue::Chinese => CHINESE_SPELLINGS
                .iter()
                .filter(|(_, id)| named(id))
                .copied()
                .collect(),
            Tongue::Other(own) => own
                .spellings
                .iter()
                .filter(|(_, id)| named(id))
                .map(|(spelling, id)| (spelling.as_str(), *id))
                .collect(),
        }
    }

    /// R1301, R5049000: a face's template in these words; `None` for English, a card with no entry, and Glitch.
    pub fn template(self, def_id: &str, radiant: bool) -> Option<&'a str> {
        match self {
            Tongue::English => None,
            Tongue::Chinese => chinese::chinese_template(def_id, radiant),
            Tongue::Other(_) if chinese::is_glitch(def_id) => None,
            Tongue::Other(own) => own.face(def_id, radiant),
        }
    }

    /// An ingredient's template: empty for a face that prints no text (Mr. Vanilla), which lacks no words.
    fn part_text(self, def_id: &str, radiant: bool) -> Option<&'a str> {
        let blank = find_def(None, def_id).is_some_and(|part| english_text(part, radiant).is_empty());
        if blank {
            Some("")
        } else {
            self.template(def_id, radiant)
        }
    }

    /// A definition's text on a face: its own, or a fused one's ingredients' joined (R468, R469), and `None`
    /// where any part has none, so a joined text is never in two languages. A face with no English text has
    /// none to translate.
    fn text(self, def: &CardDef, radiant: bool) -> Option<String> {
        if english_text(def, radiant).is_empty() {
            return Some(String::new());
        }
        if let Some(own) = self.template(&def.id, radiant) {
            return Some(own.to_string());
        }
        let parts = def.ingredients.as_ref().filter(|parts| !parts.is_empty())?;
        let parts: Vec<&str> = parts
            .iter()
            .map(|part| self.part_text(&part.def_id, radiant || part.radiant == Some(true)))
            .collect::<Option<_>>()?;
        Some(parts.join(FUSED_LINE))
    }

    /// Whether `def` prints this face in these words. English and Chinese always do (R1301). A Radiant face
    /// needs its base face's words too: its marks are what the base lacks (R277).
    pub fn words_face(self, def: &CardDef, radiant: bool) -> bool {
        !self.is_other() || (self.text(def, false).is_some() && (!radiant || self.text(def, true).is_some()))
    }

    /// R1301: `def` with its name and both faces' texts in these words, each as it is where it has none.
    pub fn def(self, def: &CardDef) -> CardDef {
        match self {
            Tongue::English => def.clone(),
            Tongue::Chinese => chinese::chinese_def(def),
            Tongue::Other(_) => {
                let mut out = def.clone();
                out.name = self.name(&def.id, &def.name, Some(def));
                if let Some(text) = self.text(def, false) {
                    out.base.text = text;
                }
                if let Some(text) = self.text(def, true) {
                    out.radiant.text = text;
                }
                out
            }
        }
    }

    pub fn name(self, def_id: &str, english: &str, def: Option<&CardDef>) -> String {
        match self {
            Tongue::English => english.to_string(),
            Tongue::Chinese => chinese::chinese_name(def_id, english, def),
            Tongue::Other(_) if chinese::is_glitch(def_id) => english.to_string(),
            Tongue::Other(own) => own
                .card_name(def_id)
                .map(str::to_string)
                .or_else(|| borrowed_name(own, chinese::borrowed_naming(def?)?))
                .unwrap_or_else(|| english.to_string()),
        }
    }

    /// R9157001: a Fused token's name ("Fused Dragon"); `None` for any other name, and in English.
    pub fn fused_name(self, english: &str) -> Option<String> {
        let naming = chinese::fused_naming(english)?;
        match self {
            Tongue::English => None,
            Tongue::Chinese => chinese::chinese_borrowed_name(naming),
            Tongue::Other(own) => borrowed_name(own, naming),
        }
    }

    /// R280: a preview label's templates, the card's own or an ingredient's: English to these words.
    pub fn previews(self, def_id: &str) -> Vec<(&'a str, &'a str)> {
        match self {
            Tongue::English => Vec::new(),
            Tongue::Chinese => chinese::chinese_previews(def_id).to_vec(),
            Tongue::Other(own) => own
                .cards
                .get(def_id)
                .into_iter()
                .flat_map(|card| &card.previews)
                .map(|(english, own)| (english.as_str(), own.as_str()))
                .collect(),
        }
    }

    pub fn ref_style(self) -> RefStyle<'a> {
        match self {
            Tongue::English => RefStyle::exact(RADIANT_WORD),
            Tongue::Chinese => RefStyle::exact(chinese::radiant_word()),
            Tongue::Other(own) => {
                let (before, after) = there(own.terms.radiant_name.as_ref())
                    .and_then(|template| template.split_once("{name}"))
                    .unwrap_or((RADIANT_WORD, ""));
                RefStyle {
                    before,
                    after,
                    suffixed: true,
                    italian: own.locale == Locale::It,
                }
            }
        }
    }

    /// Words compiled in beside a card's English: that, its Chinese, or the sentence's own entry.
    pub fn written(self, en: &'static str, zh: Option<&'static str>) -> Option<&'a str> {
        match self {
            Tongue::English => Some(en),
            Tongue::Chinese => zh,
            Tongue::Other(own) => own.sentence(en),
        }
    }

    pub fn stage_form(self) -> Option<StageForm<'a>> {
        let Tongue::Other(own) = self else { return None };
        own.terms.quest.as_ref().map(|form| StageForm {
            lead: &form.lead,
            before: &form.before,
            middle: &form.middle,
            stop: &form.stop,
            reward: &form.reward,
            count: [&form.count[0], &form.count[1]],
        })
    }

    pub fn heroic_form(self) -> Option<HeroicForm<'a>> {
        let Tongue::Other(own) = self else { return None };
        own.terms.heroic.as_ref().map(|form| HeroicForm {
            label: &form.label,
            stop: &form.stop,
            split: form.split.iter().map(String::as_str).collect(),
        })
    }

    /// The words the sentences said on this card are in: the reader's, but English for a text that is in
    /// English to a reader of a `Language`.
    pub fn words(self, reader: Words<'a>) -> Words<'a> {
        if self.is_english() && reader.language.is_some() {
            Words::new(Locale::En)
        } else {
            reader
        }
    }
}
