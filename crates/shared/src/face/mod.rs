//! What a card face prints, worked out in Rust (#3106, Part B of #2956), as data a client lays out; called by
//! the browser through `jackioh-wasm-core`'s `face` body (README.md, the host contract).
//!
//! Inputs: the catalog (the engine's, and the match's own definitions the view carries), a `FaceSource` or
//! the cards a `PlayerView` lists, and a locale. The model sees only what `view_for` gives (CLAUDE.md rule
//! 7), so it cannot reveal a hidden card. Output: text as spans (`types::Span`): plain words, keywords with
//! their glossary entry, numbers with their direction from the printed one, card references, the words a
//! Radiant face adds; no HTML, Markdown or CSS. English and Chinese are compiled in (`build.rs`, `data/`); any
//! other language is an argument (`language.rs`).

pub mod chinese;
pub mod data;
pub mod diff;
pub mod fused;
pub mod glitch;
pub mod glossary;
pub mod heroic;
pub(crate) mod known;
pub mod language;
pub mod live;
pub mod long;
pub mod model;
mod patterns;
pub mod power;
pub mod quest;
pub mod refs;
pub mod short;
pub mod spans;
mod stamped;
pub mod state;
pub mod text;
pub mod tuning;
pub mod types;
pub mod words;

use indexmap::IndexMap;
use jackioh_engine::wire::{CardDef, MarketUpgradeView, PlayerView};
use serde::{Deserialize, Serialize};

pub use language::{Language, Tongue};
pub use live::{LiveCard, LiveFacts, NamedCard};
pub use model::{ALL_TRIBES, Lookup, face_model};
pub use stamped::stamped_sentences;
pub use types::{DefMap, FaceModel, FaceSource, Locale, RichText, Span};
pub use words::Words;

/// A stretch of a text by UTF-16 code units, as JavaScript counts them: `end` exclusive.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct Utf16Range {
    pub start: i32,
    pub end: i32,
}

/// One call of the face model: a tagged union in (`FaceCall`), one out (`FaceAnswer`) (README.md, host
/// contract 2).
#[derive(Serialize, Deserialize, Clone, Debug)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "call", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum FaceCall {
    Card {
        source: FaceSource,
        #[serde(default)]
        locale: Locale,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        defs: Option<DefMap>,
    },
    /// One card the view lists: its face in play (R243).
    Live {
        card: LiveCard,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        def: Option<CardDef>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        name: Option<String>,
        #[serde(default)]
        facts: LiveFacts,
        #[serde(default)]
        locale: Locale,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        defs: Option<DefMap>,
    },
    View {
        view: Box<PlayerView>,
        #[serde(default)]
        locale: Locale,
    },
    Named {
        view: Box<PlayerView>,
        named: NamedCard,
        #[serde(default)]
        locale: Locale,
    },
    Text {
        text: String,
        #[serde(default)]
        locale: Locale,
    },
    /// R10100000: a sentence the engine or a card's script wrote, finished: what `t()` asks for one it has no
    /// words for itself.
    Sentence {
        text: String,
        #[serde(default)]
        locale: Locale,
    },
    /// R277, R388: what a newer text adds and an older loses.
    WordDiff { before: String, after: String },
    /// R7580003: a Buffed Marketplace offer's Buffs (`MarketOfferView.upgrades`), a line each.
    Upgrades {
        upgrades: Vec<MarketUpgradeView>,
        #[serde(default)]
        locale: Locale,
    },
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "answer", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum FaceAnswer {
    /// `card` and `live`, and `named` for a card it names.
    Face { face: Box<FaceModel> },
    /// `named` for the sentinel, which names no card: the caller draws a back.
    NoFace,
    /// `view`.
    Faces { faces: IndexMap<String, FaceModel> },
    /// `text`.
    Rich { text: RichText },
    /// `sentence`: `None` where the language lacks the sentence or a part of it.
    Said { text: Option<String> },
    Diff {
        added: Vec<Utf16Range>,
        removed: Vec<Utf16Range>,
    },
    /// `upgrades`.
    Lines { lines: Vec<String> },
}

fn utf16_ranges(chars: &[char], ranges: &[diff::TextRange]) -> Vec<Utf16Range> {
    let mut at = Vec::with_capacity(chars.len() + 1);
    let mut units = 0_i32;
    for c in chars {
        at.push(units);
        units += c.len_utf16() as i32;
    }
    at.push(units);
    ranges
        .iter()
        .map(|range| Utf16Range {
            start: at[range.start.min(chars.len())],
            end: at[range.end.min(chars.len())],
        })
        .collect()
}

impl FaceCall {
    /// The reader's language; `None` for a call that says nothing.
    pub fn locale(&self) -> Option<Locale> {
        match self {
            FaceCall::Card { locale, .. }
            | FaceCall::Live { locale, .. }
            | FaceCall::View { locale, .. }
            | FaceCall::Named { locale, .. }
            | FaceCall::Text { locale, .. }
            | FaceCall::Sentence { locale, .. }
            | FaceCall::Upgrades { locale, .. } => Some(*locale),
            FaceCall::WordDiff { .. } => None,
        }
    }
}

/// `apply_in` with no `Language`: English and Chinese, which are compiled in.
pub fn apply(call: &FaceCall) -> FaceAnswer {
    apply_in(call, None)
}

/// Answers one call, in `language` where it is the call's locale's (R9596000). The one function behind the
/// `face` body (`crates/wasm/core`).
pub fn apply_in(call: &FaceCall, language: Option<&Language>) -> FaceAnswer {
    let words = |locale: &Locale| Words::of(*locale, language);
    let no_defs = DefMap::new();
    match call {
        FaceCall::Card { source, locale, defs } => {
            let defs = defs.as_ref().unwrap_or(&no_defs);
            FaceAnswer::Face {
                face: Box::new(face_model(words(locale), source, &Lookup { defs })),
            }
        }
        FaceCall::Live {
            card,
            def,
            name,
            facts,
            locale,
            defs,
        } => {
            let defs = defs.as_ref().unwrap_or(&no_defs);
            FaceAnswer::Face {
                face: Box::new(live::live_face(
                    words(locale),
                    card,
                    def.clone(),
                    name.clone(),
                    facts,
                    defs,
                )),
            }
        }
        FaceCall::View { view, locale } => FaceAnswer::Faces {
            faces: live::view_faces(words(locale), view),
        },
        FaceCall::Named { view, named, locale } => match live::named_face(words(locale), view, named) {
            Some(face) => FaceAnswer::Face { face: Box::new(face) },
            None => FaceAnswer::NoFace,
        },
        FaceCall::Text { text, locale } => FaceAnswer::Rich {
            text: spans::rich_words(text, words(locale)),
        },
        FaceCall::Sentence { text, locale } => FaceAnswer::Said {
            text: words(locale).said(text),
        },
        FaceCall::Upgrades { upgrades, locale } => FaceAnswer::Lines {
            lines: tuning::upgrade_lines(words(locale), upgrades),
        },
        FaceCall::WordDiff { before, after } => {
            let (before, after): (Vec<char>, Vec<char>) = (before.chars().collect(), after.chars().collect());
            let found = diff::word_diff(&before, &after);
            FaceAnswer::Diff {
                added: utf16_ranges(&after, &found.added),
                removed: utf16_ranges(&before, &found.removed),
            }
        }
    }
}
