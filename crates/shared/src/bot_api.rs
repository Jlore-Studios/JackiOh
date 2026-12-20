//! The Bot API's wire (SPEC §9.14, #7858): a token's scopes and what each `/api/bot/v1` route answers.
//! The server answers these; a bot's author reads their TypeScript in `apps/web/src/wire/generated/`.
//! Every name starts `BotApi`, apart from the ladder bots' `Bot*` types.

use serde::{Deserialize, Serialize};

use crate::bot_arena::{ArenaTicketStatus, QualifierProgress};
use crate::bot_conduct::{BotStanding, ConductReading};
use crate::bot_people::PeopleQueue;
use crate::economy::bars::BarsSettled;
use crate::economy::math::PityCounters;
use crate::economy::roll::Slot;
use crate::ranked::ladder::Ladder;

/// What a bot token may do. A route names at most one; a person's routes name none (R7858002).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
pub enum BotScope {
    #[serde(rename = "account:read")]
    AccountRead,
    #[serde(rename = "decks:write")]
    DecksWrite,
    #[serde(rename = "economy:write")]
    EconomyWrite,
    #[serde(rename = "play:ranked")]
    PlayRanked,
    /// R7861003, R7861004: the qualifier and the Bot Arena.
    #[serde(rename = "play:arena")]
    PlayArena,
    /// R7862003, R7862008: the unranked queue against opted-in people, and friend challenges.
    #[serde(rename = "play:casual")]
    PlayCasual,
}

impl BotScope {
    pub const ALL: [BotScope; 6] = [
        BotScope::AccountRead,
        BotScope::DecksWrite,
        BotScope::EconomyWrite,
        BotScope::PlayRanked,
        BotScope::PlayArena,
        BotScope::PlayCasual,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            BotScope::AccountRead => "account:read",
            BotScope::DecksWrite => "decks:write",
            BotScope::EconomyWrite => "economy:write",
            BotScope::PlayRanked => "play:ranked",
            BotScope::PlayArena => "play:arena",
            BotScope::PlayCasual => "play:casual",
        }
    }

    pub fn parse(text: &str) -> Option<BotScope> {
        BotScope::ALL.into_iter().find(|scope| scope.as_str() == text)
    }
}

/// `GET /api/bot/v1/me`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BotApiMe {
    pub profile_id: String,
    pub username: String,
    pub token_id: String,
    pub token_name: String,
    pub scopes: Vec<BotScope>,
    pub standing: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub expires_at: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BotApiCardCount {
    pub card_id: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub quantity: i64,
}

/// `GET /api/bot/v1/collection`: every card owned at least once, by id.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BotApiCollection {
    pub catalog_version: String,
    pub cards: Vec<BotApiCardCount>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BotApiPackCount {
    pub pack: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub count: i64,
}

/// `GET /api/bot/v1/wallet`: the Jlore held and the unopened card packs.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BotApiWallet {
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub jlore: i64,
    pub unopened: Vec<BotApiPackCount>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BotApiQuest {
    pub quest_id: String,
    pub title: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub progress: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub target: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub jlore: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub xp: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub arrived_at: i64,
}

/// `GET /api/bot/v1/quests` and what a replace answers.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BotApiQuests {
    pub quests: Vec<BotApiQuest>,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub next_due_at: Option<i64>,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub replaces_left: i64,
}

/// One saved deck, as `PUT /api/bot/v1/decks/:id` takes it (bar the times) and answers it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BotApiDeck {
    pub id: String,
    pub name: String,
    pub cards: Vec<String>,
    pub portrait: Option<String>,
    pub table_cosmetic: Option<String>,
    pub field_cosmetic: Option<String>,
    pub card_back_cosmetic: Option<String>,
    pub catalog_version: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub created_at: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub updated_at: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BotApiDecks {
    pub catalog_version: String,
    pub decks: Vec<BotApiDeck>,
}

/// One saved trio: three deck ids, a slot `null` when empty.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BotApiTrio {
    pub id: String,
    pub name: String,
    pub deck_ids: Vec<Option<String>>,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub created_at: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub updated_at: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BotApiTrios {
    pub trios: Vec<BotApiTrio>,
}

/// `POST /api/bot/v1/packs/open`: one pack's opening.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BotApiOpenedPack {
    pub pack: String,
    pub slots: Vec<Slot>,
    pub pity: PityCounters,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub unopened: i64,
    pub bars: BarsSettled,
}

/// `GET /api/bot/v1/standing` (R7860020): the token's standing, its reasons, every signal against its limits
/// and when a suspension ends.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BotApiStanding {
    pub token_id: String,
    pub standing: BotStanding,
    pub strikes: u32,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub suspended_until: Option<i64>,
    /// The readings at watch or breach when the standing was last set.
    pub reasons: Vec<ConductReading>,
    /// Every signal's reading now, over the games since the standing began.
    pub signals: Vec<ConductReading>,
}

/// `POST /api/bot/v1/qualify` (R7861003): the qualifier match to join on `/ws/match` with the token.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BotApiQualifierMatch {
    pub match_id: String,
}

/// `GET /api/bot/v1/qualify` (R7861001): the token's standing and its qualifier progress.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BotApiQualifier {
    pub token_id: String,
    pub standing: BotStanding,
    pub progress: QualifierProgress,
}

/// `POST`, `GET` and `DELETE /api/bot/v1/arena/queue` (R7861004): the token's arena ticket.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BotApiArenaTicket {
    /// `null` when the token holds no ticket.
    pub ticket_id: Option<String>,
    pub status: ArenaTicketStatus,
    /// The match to join on `/ws/match` once paired.
    pub match_id: Option<String>,
}

/// `GET /api/bot/v1/arena/rating` (R7861007): the token's own arena rating, rounded, and its record.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BotApiArenaRating {
    pub token_id: String,
    pub rating: i32,
    pub deviation: i32,
    pub games: u32,
    pub wins: u32,
    pub losses: u32,
    pub draws: u32,
}

/// One row of `GET /api/arena/leaderboard` (R7861009): nothing but these three.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct ArenaLeaderboardEntry {
    pub bot_name: String,
    pub owner_username: String,
    pub rating: i32,
}

/// `GET /api/arena/leaderboard` (R7861009), public: the top `ARENA_LEADERBOARD_SIZE`, best first.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct ArenaLeaderboard {
    pub entries: Vec<ArenaLeaderboardEntry>,
}

/// `POST`, `GET` and `DELETE /api/bot/v1/{ranked,casual}/queue` (R7862000, R7862003): the token's ticket in
/// a human-facing queue. A ticket that pairs answers the match, or for Conquest the series, to play.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BotApiPeopleTicket {
    /// `null` when the token holds no ticket.
    pub ticket_id: Option<String>,
    /// `null` with no ticket.
    pub queue: Option<PeopleQueue>,
    /// `none`, `open`, `matched` or `cancelled`.
    pub status: ArenaTicketStatus,
    pub match_id: Option<String>,
    pub series_id: Option<String>,
}

/// `GET /api/bot/v1/ranked?ladder=` (R7862004): the token's own season row on a ladder, as a person's own
/// rank reads (no hidden rating, R612).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BotApiRank {
    pub token_id: String,
    pub season: String,
    pub ladder: Ladder,
    /// The flat ladder slot (`null` in placements, R605) and the season's floor and peak (R607).
    pub ladder_slot: Option<i32>,
    pub floor: i32,
    pub peak_ladder: Option<i32>,
    pub peak_jlorious: Option<i32>,
    /// Its Jlorious place now, if any (R608).
    pub jlorious: Option<i32>,
    pub games: u32,
    pub wins: u32,
    pub losses: u32,
    pub draws: u32,
}

/// `GET /api/account/bots/:id/standing` (R7863000): one token's health as its person's bots page reads it,
/// through the person's own session: its standing as `GET /api/bot/v1/standing` answers it, its qualifier
/// progress and its arena rating.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BotTokenHealth {
    pub standing: BotApiStanding,
    pub qualifier: QualifierProgress,
    pub arena: BotApiArenaRating,
}

/// R7862005, R7862008: what marks a bot wherever a person sees it: a challenge from a token, a token's
/// leaderboard row. The token's name and its owner's username.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BotBadge {
    pub token_name: String,
    pub owner_username: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_scope_reads_back_as_it_is_written() {
        for scope in BotScope::ALL {
            assert_eq!(BotScope::parse(scope.as_str()), Some(scope));
            let json = serde_json::to_value(scope).expect("a scope serializes");
            assert_eq!(json, serde_json::json!(scope.as_str()));
        }
        assert_eq!(BotScope::parse("admin"), None);
    }
}
