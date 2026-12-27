//! R9533000, R9533001: `top_win_rates.json`, the cards with the highest adjusted win rates of the two major
//! lines before a game's own, which Stinkyscape #109 xxFreshJack casts from.
//!
//! `cargo jackioh winrates --top` adds one table to it once a major, from production's play versions
//! (`jackioh-server stats-cards --versions --past-lines --json`). A table is never edited once shipped: it
//! starts with the version its fragment ships as, and a game reads the newest table its own version had, so
//! it folds to the same cards.

use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

use crate::history::{begun_by, card_as_of};

/// R9533000: how many cards a table holds.
pub const TOP_WIN_RATE_CARDS: usize = 10;

/// R9533000: how many major lines before the newest a table reads.
pub const TOP_WIN_RATE_LINES: usize = 2;

/// One of a table's cards, as it stood at `at`, with its adjusted win rate (R2777000, R4082000).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct TopCard {
    pub card: String,
    pub at: String,
    pub rate: f64,
}

/// One major's table.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct TopTable {
    /// The fragment it ships with, a `FRAGMENT_KEY` (R4779000).
    pub since: String,
    /// The major lines it reads, oldest first (`v0.8`).
    pub lines: Vec<String>,
    /// Highest rate first.
    pub cards: Vec<TopCard>,
}

static TABLES: LazyLock<Vec<TopTable>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../top_win_rates.json"))
        .unwrap_or_else(|error| panic!("crates/cards/top_win_rates.json: {error}"))
});

/// Every table, oldest first.
pub fn top_win_rate_tables() -> &'static [TopTable] {
    &TABLES
}

/// R9533001: the newest of `tables` begun by `version`; before the first, the first.
fn table_at<'a>(tables: &'a [TopTable], version: &str) -> Option<&'a TopTable> {
    tables
        .iter()
        .rev()
        .find(|table| begun_by(&table.since, version))
        .or(tables.first())
}

/// R9533000: the ids the cards of `version`'s table go by in a game of `version`, highest rate first: a card
/// that still plays as it did is itself, any other a past id.
pub fn top_win_rate_ids(version: &str) -> Vec<String> {
    table_at(&TABLES, version)
        .into_iter()
        .flat_map(|table| &table.cards)
        .filter_map(|top| card_as_of(&top.card, &top.at, version))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(since: &str) -> TopTable {
        TopTable {
            since: since.to_string(),
            lines: Vec::new(),
            cards: Vec::new(),
        }
    }

    #[test]
    fn r9533000_every_table_holds_ten_cards_once_each_and_the_two_lines_before_its_major() {
        let majors: Vec<String> = crate::patch_history()
            .into_iter()
            .filter(|step| step.tier == jackioh_engine::wire::PatchTier::Major)
            .map(|step| step.version)
            .collect();
        assert!(!top_win_rate_tables().is_empty());
        for table in top_win_rate_tables() {
            assert_eq!(table.cards.len(), TOP_WIN_RATE_CARDS, "{}", table.since);
            assert_eq!(table.lines.len(), TOP_WIN_RATE_LINES, "{}", table.since);
            assert!(
                table.cards.is_sorted_by(|a, b| a.rate >= b.rate),
                "{}",
                table.since
            );
            let lines: Vec<String> = table.lines.iter().map(|line| format!("{line}.0")).collect();
            let at = majors
                .iter()
                .position(|major| *major == lines[0])
                .expect("a major line");
            assert_eq!(majors[at..at + TOP_WIN_RATE_LINES], lines);
            for (n, top) in table.cards.iter().enumerate() {
                assert!(
                    table
                        .lines
                        .iter()
                        .any(|line| top.at.starts_with(&format!("{line}."))),
                    "{top:?}"
                );
                assert!(
                    table.cards[..n].iter().all(|other| other.card != top.card),
                    "{} twice",
                    top.card
                );
                assert_ne!(top.card, "stinkyscape-109", "never xxFreshJack");
            }
        }
    }

    #[test]
    fn r9533000_every_card_of_the_newest_table_is_one_a_game_can_cast() {
        crate::register_all();
        let ids = top_win_rate_ids(crate::CATALOG_VERSION);
        assert_eq!(ids.len(), TOP_WIN_RATE_CARDS, "{ids:?}");
        for id in &ids {
            assert!(jackioh_engine::catalog::find_def(None, id).is_some(), "{id}");
        }
    }

    /// R9533001: a table added later moves no game played before it.
    #[test]
    fn r9533001_a_game_reads_the_newest_table_its_own_version_had() {
        let tables = [table("v0.8.0"), table("v0.9.0")];
        let since = |version: &str| table_at(&tables, version).map(|table| table.since.as_str());
        assert_eq!(since("v0.7.0"), Some("v0.8.0"), "before the first, the first");
        assert_eq!(
            since("v0.9.0"),
            Some("v0.8.0"),
            "a key is the last version before its table"
        );
        assert_eq!(since("v0.9.0b"), Some("v0.9.0"));
        assert_eq!(since(crate::CATALOG_VERSION), Some("v0.9.0"));
        let pending = [table("v0.8.0"), table("fragment:no-version-ships-this")];
        assert_eq!(
            table_at(&pending, "v0.9.0").map(|table| table.since.as_str()),
            Some("v0.8.0")
        );
        assert_eq!(
            table_at(&pending, crate::CATALOG_VERSION).map(|table| table.since.as_str()),
            Some("fragment:no-version-ships-this"),
            "the build plays its own"
        );
    }

    /// R9533001: a card changed since is its past version; one that plays as it did is the card.
    #[test]
    fn r9533001_a_card_changed_since_is_its_past_version() {
        const JACK: &str = "stinkyscape-109";
        let past = card_as_of(JACK, "v0.9.5", crate::CATALOG_VERSION).expect("xxFreshJack of v0.9.5");
        assert!(past.starts_with("stinkyscape-109@v0.9."), "{past}");
        assert_eq!(
            card_as_of(JACK, "v0.9.5", "v0.9.5").as_deref(),
            Some(JACK),
            "in its own version, itself"
        );
        assert_eq!(
            card_as_of("core-008", "no such version", crate::CATALOG_VERSION),
            None
        );
    }
}
