//! The game log's lines, written in Rust (#3108, Part B of #2956): the events a player's view gives, as
//! readable lines in the reader's words, for the browser and Roblox alike through `jackioh-wasm-core`'s `log`
//! body; neither writes or translates a line (README.md, the host contract).
//!
//! Input: a `PlayerView`, whose `events` are the window the viewer was sent (SPEC §10.8, R168), and a locale.
//! Output: per event its line, or none, as spans (`face::types::Span`): plain words, and a glossary term
//! where a line is about one. A line about a card says which, as the `NamedCard` a client resolves
//! (`FaceCall::Named`). The log sees only what `view_for` gives (CLAUDE.md rule 7), and never names a hidden
//! card (R97): it is "a card" or "a hidden card", an id is never printed, the sentinel opens nothing.
//!
//! The sentences are English keys that `data/zh-CN.json` translates. Keeping the lines of events that have
//! left the window (R745) is the client's.

pub mod chaos;
pub mod curve;
pub mod fights;
pub mod lines;
pub mod names;
pub mod say;

use std::cell::Cell;

use indexmap::IndexMap;
use jackioh_engine::wire::PlayerView;
use serde::{Deserialize, Serialize};

use crate::face::language::Language;
use crate::face::live::NamedCard;
use crate::face::types::{DefMap, Locale, RichText, Span};
use crate::face::words::Words;

use names::{Names, announced_aims};
use say::{opening_capital, plain_words, rich};

pub const GAP_EVENT: &str = "gap";

/// R745: what the log says in place of events a window never carried.
const GAP_TEXT: &str = "Some events may be missing here";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct LogLine {
    pub event: String,
    /// The line's words: `full` the plain sentence, `spans` the same with its glossary term.
    pub text: RichText,
    /// The card the line is about, if the viewer may read it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub card: Option<NamedCard>,
}

/// One call of the log: a tagged union in, one out (README.md, host contract 2).
#[derive(Serialize, Deserialize, Clone, Debug)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "call", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum LogCall {
    View {
        view: Box<PlayerView>,
        #[serde(default)]
        locale: Locale,
        /// Whose words: a board of a Battlegrounds fight is told in the mode's (`fights.rs`).
        #[serde(default)]
        #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
        battlegrounds: bool,
    },
    /// The line a history keeps where it cannot join a window to the one before (R745).
    Gap {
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
pub enum LogAnswer {
    /// `view`: one entry per window event, `null` for an event with no line.
    Lines { lines: Vec<Option<LogLine>> },
    /// `gap`.
    Line { line: LogLine },
}

pub fn view_lines(words: Words, view: &PlayerView, battlegrounds: bool) -> Vec<Option<LogLine>> {
    let describe = if battlegrounds {
        fights::describe
    } else {
        lines::describe
    };
    let no_defs: DefMap = IndexMap::new();
    let defs = view.defs.as_ref().unwrap_or(&no_defs);
    let missed = Cell::new(false);
    let names = Names::new(view, words.noting(&missed), defs);
    // R9596000: a line one of whose sentences the reader's `Language` lacks is in English whole.
    let english = words
        .language
        .map(|_| Names::new(view, Words::new(Locale::En), defs));
    let aims = announced_aims(&view.events);
    view.events
        .iter()
        .zip(aims)
        .map(|(event, aims)| {
            missed.set(false);
            let own: Vec<Span> = describe(&names, event, aims)?;
            let spans = match &english {
                Some(english) if missed.get() => describe(english, event, aims)?,
                Some(_) if !names.opens_with_card(event, &plain_words(&own)) => {
                    opening_capital(words.locale, own)
                }
                _ => own,
            };
            Some(LogLine {
                event: event.event_type().as_str().to_string(),
                text: rich(spans),
                card: names.card_of(event),
            })
        })
        .collect()
}

pub fn gap_line(words: Words) -> LogLine {
    LogLine {
        event: GAP_EVENT.to_string(),
        text: rich(vec![Span::Text {
            text: words.say(GAP_TEXT),
        }]),
        card: None,
    }
}

impl LogCall {
    pub fn locale(&self) -> Locale {
        match self {
            LogCall::View { locale, .. } | LogCall::Gap { locale } => *locale,
        }
    }
}

/// `apply_in` with no `Language`: English and Chinese, which are compiled in.
pub fn apply(call: &LogCall) -> LogAnswer {
    apply_in(call, None)
}

/// Answers one call, in `language` where it is the call's locale's (R9596000). The one function behind the
/// `log` body (`crates/wasm/core`).
pub fn apply_in(call: &LogCall, language: Option<&Language>) -> LogAnswer {
    let words = Words::of(call.locale(), language);
    match call {
        LogCall::View {
            view, battlegrounds, ..
        } => LogAnswer::Lines {
            lines: view_lines(words, view, *battlegrounds),
        },
        LogCall::Gap { .. } => LogAnswer::Line {
            line: gap_line(words),
        },
    }
}
