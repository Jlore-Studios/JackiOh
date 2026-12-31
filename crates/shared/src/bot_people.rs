//! Bots meeting people (SPEC §9.14, #7862): the server reads the rows; these decide.

use serde::{Deserialize, Serialize};

use crate::bot_conduct::{BotPlayMode, BotStanding, admits};
use crate::config::{BOT_HUMAN_QUEUE_MIN_ARENA_GAMES, BOT_HUMAN_QUEUE_MIN_RATING};
use crate::ranked::ladder::SeasonRank;

/// R7862003: the opt-in's settings group and key; absent reads `false`.
pub const MATCH_PLAYER_BOTS_GROUP: &str = "gameplay";
pub const MATCH_PLAYER_BOTS_KEY: &str = "matchPlayerBots";

/// A human-facing queue.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "lowercase")]
pub enum PeopleQueue {
    Ranked,
    Casual,
}

impl PeopleQueue {
    pub fn as_str(self) -> &'static str {
        match self {
            PeopleQueue::Ranked => "ranked",
            PeopleQueue::Casual => "casual",
        }
    }

    pub fn ranked(self) -> bool {
        self == PeopleQueue::Ranked
    }
}

/// R7862000: why a token may not meet people, or `None`.
pub fn entry_refusal(standing: BotStanding, arena_games: u32, arena_rating: f64) -> Option<&'static str> {
    if let Err(reason) = admits(standing, BotPlayMode::Human, 0) {
        return Some(reason);
    }
    if arena_games < BOT_HUMAN_QUEUE_MIN_ARENA_GAMES {
        return Some("this token has not played enough arena games to meet people");
    }
    if arena_rating < BOT_HUMAN_QUEUE_MIN_RATING {
        return Some("this token's arena rating is below the bar for meeting people");
    }
    None
}

/// One open ticket of a human-facing queue as pairing reads it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PeopleTicket {
    pub owner_id: String,
    pub token_id: Option<String>,
    /// R7862001: the account's tokens' last addresses and the ticket's own.
    pub ip_hashes: Vec<String>,
    pub ranked: bool,
    /// R7862003: a person's opt-in.
    pub match_player_bots: bool,
    /// R10418000: a device account, or an account that has not redeemed its code yet.
    pub visitor: bool,
}

impl PeopleTicket {
    pub fn automated(&self) -> bool {
        self.token_id.is_some()
    }
}

/// R7862001, R7862002, R7862003, R10418001: whether two open tickets may be paired, rating aside.
pub fn may_meet(a: &PeopleTicket, b: &PeopleTicket) -> bool {
    if a.ranked != b.ranked || a.owner_id == b.owner_id {
        return false;
    }
    if !a.automated() && !b.automated() {
        return true;
    }
    if a.visitor || b.visitor {
        return false;
    }
    if a.ip_hashes.iter().any(|hash| b.ip_hashes.contains(hash)) {
        return false;
    }
    if a.ranked {
        return true;
    }
    let consents = |person: &PeopleTicket| person.automated() || person.match_player_bots;
    consents(a) && consents(b)
}

/// R7862006: an account's best finish among its own row and its tokens'.
pub fn best_finish(rows: &[SeasonRank]) -> Option<&SeasonRank> {
    rows.iter().min_by(|a, b| {
        let place = |row: &SeasonRank| row.peak_jlorious.unwrap_or(i32::MAX);
        let peak = |row: &SeasonRank| row.peak_ladder.unwrap_or(i32::MIN);
        place(a)
            .cmp(&place(b))
            .then_with(|| peak(b).cmp(&peak(a)))
            .then_with(|| a.profile_id.cmp(&b.profile_id))
    })
}

/// What a Report bot request knows about its match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReportCase {
    pub seated: bool,
    pub finished: bool,
    pub other_automated: bool,
    pub own_person: bool,
    pub reported: bool,
}

/// R7862007: why a Report bot is refused, or `None`.
pub fn report_refusal(case: ReportCase) -> Option<&'static str> {
    if !case.seated || !case.own_person {
        Some("only the person who played this match may report its bot")
    } else if !case.finished {
        Some("a bot may be reported once its match has ended")
    } else if !case.other_automated {
        Some("the other seat of this match was not a bot")
    } else if case.reported {
        Some("you have already reported this match's bot")
    } else {
        None
    }
}
