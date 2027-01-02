//! The persistence port (SPEC §9.1, §9.2; `docs/v0.3.0/SURFACE.md` §4.3, §11.2, §11.3): `api` and `actor`
//! reach the database only here, so one handler runs on Postgres (`pg`) and the fake (`fake`: unit tests,
//! `E2E=1`). Each `Tx` method dispatches to `pg` or `fake`:
//!
//! ```ignore
//! let mut tx = app.db.begin(Some(profile_id)).await?;
//! // … tx.decks_upsert(&deck, MAX_SAVED_DECKS).await? …
//! tx.commit().await?;
//! ```
//!
//! A `Tx` is passed down, so nothing nests. Clocks and limits: `config.rs` (R79; §9.4, §9.5).

use std::collections::{BTreeMap, BTreeSet};
use std::ops::{Index, IndexMut};
use std::sync::Arc;

use indexmap::{IndexMap, IndexSet};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use jackioh_engine::wire::stats::{GameSource, add_stats, card_family, sources_of};
use jackioh_engine::wire::{
    Action, ActionType, CardStats, CardTotal, EmoteId, GameEventType, GameMode, GameOverReason, GameRecord,
    LeanPick, ListTotal, PlayerId, PortraitId, SourceFilter, Sparse, StatsTotals, TotalsKey,
};
use jackioh_engine::{Format, FormatPick, WinRateTable};
use jackioh_shared::host::daily::{DailyBoard, DailyClock};

use super::{fake, pg};
use crate::bots::cosmetics::BotCosmetics;
use crate::config::PersonaName;
use crate::cosmetics::{ProfileFace, face_of, registry};
use crate::loadout::{DeckSlots, Loadout};
use crate::ranked::glicko2::Glicko;
use crate::ranked::ladder::{Ladder, PlacedCounts, RankTier, SeasonRank, VisibleRank};
use crate::ranked::season::{ResetChange, ResetPlayer};
use crate::username::render_username;

/// R417: a card and its face, never its stats.
pub use jackioh_engine::state::LastBoardEntry;

/// R611: who played a rated game's side: a person or an AI bot (R610).
pub use jackioh_engine::wire::Pilot;

// Errors

/// A store method's failure; a refusal answered as a value (`ActivateResult`, a `false`, a `None`) is none.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// `results_insert`'s second row for a match (§9.5): a writer that read before a concurrent first one
    /// committed meets it only here; `results.rs` retries and reads the winner's. Postgres: 23505 on
    /// `results_pkey`.
    #[error("result for match {0} is already recorded")]
    Duplicate(String),
    /// R776000: `matches_append_actions` met a seq held under another nonce, or a nonce at another seq: the
    /// log moved past the actor (a lost commit answer, a second writer). A nonce at its own seq is no clash.
    #[error("{0}")]
    SeqClash(String),
    /// R1523000: `seats_fence` found a newer seat epoch; the transaction writes nothing and its door answers
    /// 503.
    #[error("the seat ledger's epoch has moved on: a newer server holds the seats")]
    Fenced,
    /// R9573000: Postgres ended this transaction to break a deadlock (40P01); it wrote nothing.
    #[error("deadlock detected")]
    Deadlock,
    #[error(transparent)]
    Db(#[from] sqlx::Error),
    /// A row not in the port's shape, or the fake refusing what a Postgres constraint would.
    #[error("{0}")]
    Other(String),
}

impl From<String> for StoreError {
    fn from(message: String) -> StoreError {
        StoreError::Other(message)
    }
}

impl From<&str> for StoreError {
    fn from(message: &str) -> StoreError {
        StoreError::Other(message.to_owned())
    }
}

impl From<serde_json::Error> for StoreError {
    fn from(error: serde_json::Error) -> StoreError {
        StoreError::Other(error.to_string())
    }
}

pub type StoreResult<T> = Result<T, StoreError>;

// Serde helpers and the string unions

pub(crate) use jackioh_shared::absent_or_null;

/// A string-literal union as an enum with `as_str`, `FromStr`, `Display` and `ALL` (declaration order).
macro_rules! store_union {
    (
        $(#[$meta:meta])*
        pub enum $name:ident {
            $( $(#[$vmeta:meta])* $variant:ident = $text:literal ),+ $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum $name {
            $( $(#[$vmeta])* #[serde(rename = $text)] $variant ),+
        }

        impl $name {
            pub const ALL: &'static [$name] = &[ $( $name::$variant ),+ ];

            pub fn as_str(self) -> &'static str {
                match self {
                    $( $name::$variant => $text ),+
                }
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.as_str())
            }
        }

        impl std::str::FromStr for $name {
            type Err = StoreError;

            fn from_str(text: &str) -> Result<Self, Self::Err> {
                match text {
                    $( $text => Ok($name::$variant), )+
                    other => Err(StoreError::Other(format!(
                        "expected {}, got {}",
                        stringify!($name),
                        serde_json::to_string(other).unwrap_or_default()
                    ))),
                }
            }
        }
    };
}

// Profiles

store_union! {
    pub enum ProfileStatus {
        Pending = "pending",
        Active = "active",
        Banned = "banned",
    }
}

store_union! {
    /// R1452, R10417000: a person, a ladder bot or a device account. Server-only (migration 0032: no client role reads `profiles.kind`),
    /// so no response tells a bot's seat from a person's.
    #[derive(Default)]
    pub enum ProfileKind {
        #[default]
        Human = "human",
        Bot = "bot",
        Device = "device",
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub id: String,
    /// Server-only, like the rating.
    #[serde(default)]
    pub kind: ProfileKind,
    pub user_id: String,
    pub email: String,
    /// R1432, R1434: the NFKC base (`Max` of `Max#3`); only the username routes write it, and every read
    /// that shows a player joins it from here (R1436).
    pub username_base: String,
    pub username_key: String,
    /// From 1, when the base was taken; none for a bare name.
    pub username_tag: Option<i64>,
    /// R1435: starts the cooldown; none while the default holds.
    pub username_changed_at: Option<i64>,
    /// The prompt after activation was answered (a pick or a skip).
    pub username_prompted: bool,
    pub status: ProfileStatus,
    /// R603: the hidden Glicko-2 triple, never sent (R612); the queue's window reads the rating.
    pub rating: f64,
    pub rating_deviation: f64,
    pub rating_volatility: f64,
    /// R2778000: All Random's hidden triple; the three above are Constructed's.
    #[serde(default = "rating_start")]
    pub random_rating: f64,
    #[serde(default = "rating_deviation_start")]
    pub random_rating_deviation: f64,
    #[serde(default = "rating_volatility_start")]
    pub random_rating_volatility: f64,
    /// R10375000: Jlore Jlards' hidden triple.
    #[serde(default = "rating_start")]
    pub jlards_rating: f64,
    #[serde(default = "rating_deviation_start")]
    pub jlards_rating_deviation: f64,
    #[serde(default = "rating_volatility_start")]
    pub jlards_rating_volatility: f64,
    /// §9.5: every ending clears it.
    pub in_match_id: Option<String>,
    pub created_at: i64,
    /// Whether they were ever let in: a ban can come before that (R10222009).
    #[serde(default)]
    pub activated: bool,
    /// R10039001: the profile picture and frame picked, as registry ids; none until one is.
    #[serde(default)]
    pub picture: Option<String>,
    #[serde(default)]
    pub frame: Option<String>,
}

/// R10039001: what `profiles_set_face` changes: a slot left `None` keeps its pick, `Some(None)` unpicks it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FacePatch {
    pub picture: Option<Option<String>>,
    pub frame: Option<Option<String>>,
}

impl Profile {
    /// R10039002: the face other players see beside the username; none when it is the default.
    pub fn face(&self) -> Option<ProfileFace> {
        face_of(registry(), self.picture.as_deref(), self.frame.as_deref())
    }

    /// `Max`, or `Max#3` with a tag (R1432).
    pub fn username(&self) -> String {
        render_username(&self.username_base, self.username_tag)
    }

    pub fn glicko(&self, ladder: Ladder) -> Glicko {
        match ladder {
            Ladder::Constructed => Glicko {
                rating: self.rating,
                deviation: self.rating_deviation,
                volatility: self.rating_volatility,
            },
            Ladder::Random => Glicko {
                rating: self.random_rating,
                deviation: self.random_rating_deviation,
                volatility: self.random_rating_volatility,
            },
            Ladder::Jlards => Glicko {
                rating: self.jlards_rating,
                deviation: self.jlards_rating_deviation,
                volatility: self.jlards_rating_volatility,
            },
        }
    }
}

/// A new player's triple (R603), for a row without another ladder's (R2778000, R10375000).
fn rating_start() -> f64 {
    crate::config::RATING_START
}

fn rating_deviation_start() -> f64 {
    crate::config::RATING_DEVIATION_START
}

fn rating_volatility_start() -> f64 {
    crate::config::RATING_VOLATILITY_START
}

/// All Random and Jlore Jlards (R10375000) each move a ladder of their own; other modes, Constructed.
pub fn ladder_of_mode(mode: QueueMode) -> Ladder {
    match mode {
        QueueMode::Bo1 | QueueMode::Bo3 => Ladder::Constructed,
        QueueMode::Random => Ladder::Random,
        QueueMode::Jlards => Ladder::Jlards,
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SeatedProfile {
    pub profile_id: String,
    pub match_id: String,
}

/// The store names it the lowest free `Player#n` (R1434).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProfileCreateInput {
    pub user_id: String,
    pub email: String,
    pub rating: f64,
    pub at: i64,
}

/// `base` is NFKC, `key` its `username_key`; a claim whose tag is no longer `expected_tag` (the preview's)
/// is refused rather than give an unseen tag.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsernameClaim {
    pub profile_id: String,
    pub base: String,
    pub key: String,
    pub expected_tag: Option<i64>,
    /// The cooldown runs from it.
    pub at: i64,
    /// `USERNAME_CHANGE_COOLDOWN_MS`.
    pub cooldown_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UsernameClaimOutcome {
    /// The name is the player's now, with this tag.
    Claimed { tag: Option<i64> },
    /// Nothing written: the name would now carry this tag, not the one shown.
    Changed { tag: Option<i64> },
    /// Nothing written: too soon; the next change is allowed then.
    Cooldown { next_change_at: i64 },
}

// Activation (SPEC §9.4, R10423000; §9.8: the address limit and the cluster watch, R10423002)

/// `public.account_activations`: one account made active.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AccountActivation {
    /// `None` once the account is deleted.
    pub profile_id: Option<String>,
    /// The peppered hash of the address that did it.
    pub ip_hash: String,
    pub at: i64,
}

/// R10638000: how many counted games two players had together, and each of them with anybody.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CountedGames {
    pub pair: i64,
    pub first: i64,
    pub second: i64,
}

/// §9.8: one IP hash's activations in a window. `ip_hash` is the full peppered hash: only `jackioh-server
/// invite-clusters` shortens it, and no client sees it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct InviteCluster {
    pub ip_hash: String,
    /// Distinct profiles; deleted accounts not counted.
    pub accounts: i64,
    /// Every activation, a deleted account's too.
    pub activations: i64,
}

store_union! {
    /// `app.activate_account`'s strings (migration 0151). `not_pending`: no profile, banned, already active, or
    /// a profile with no sign-in. `email_unverified` is the database's second opinion (R159).
    pub enum ActivateResult {
        Ok = "ok",
        NotPending = "not_pending",
        EmailUnverified = "email_unverified",
        RateLimitedIp = "rate_limited_ip",
        RateLimitedIpDay = "rate_limited_ip_day",
        Paused = "paused",
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ActivateInput {
    pub profile_id: String,
    pub ip_hash: String,
    /// R10423002: how many accounts one address makes active in an hour, and in 24.
    pub per_hour: i32,
    pub per_day: i32,
}

// The collection (§9.4: an entitlement ledger)

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CollectionEntry {
    pub card_id: String,
    pub quantity: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CollectionGrant {
    pub profile_id: String,
    pub card_id: String,
    /// The signed change (`<> 0`), not a total: reading the ledger as totals doubles grants.
    pub delta: i64,
    /// A closed set: pack, craft, reward, refund, admin, launch, and dev (R1300000, only with `dev` set).
    pub reason: String,
    /// §14.10: a dev tool's row for a dev account itself; written only when true.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub dev: bool,
    pub at: i64,
}

// Saved decks and trios (SPEC §9.4, R250–R256), capped by `MAX_SAVED_DECKS` and `MAX_SAVED_TRIOS`.
// Drafts (R250, R252): a save checks structure; queueing judges legality (R253).

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SavedDeck {
    /// Client-minted UUID (R256), so a save is a retryable idempotent upsert.
    pub id: String,
    pub profile_id: String,
    /// 1..`DECK_NAME_MAX_LENGTH` chars, `normalize_name`d (R250).
    pub name: String,
    /// Catalog ids in the player's order; at most `DECK_SIZE` (R250 D2).
    pub cards: Vec<String>,
    /// R641: `null` is the default, `vanilla` (D5).
    pub portrait: Option<String>,
    /// R1297000: playmat (a `table` id); absent: the account's choice, then the kind's default. Never in
    /// `PlayerView`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub table_cosmetic: Option<String>,
    /// Backdrop (a `field` id).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field_cosmetic: Option<String>,
    /// A `cardBack` id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_back_cosmetic: Option<String>,
    /// Informational: the queue re-validates (R253).
    pub catalog_version: String,
    pub created_at: i64,
    pub updated_at: i64,
}

pub type MatchPortraits = (String, Option<(PortraitId, PortraitId)>);

/// `None` is an empty slot, which a saved trio may have (R252).
pub type TrioSlots = (Option<String>, Option<String>, Option<String>);

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SavedTrio {
    pub id: String,
    pub profile_id: String,
    pub name: String,
    pub deck_ids: TrioSlots,
    pub created_at: i64,
    pub updated_at: i64,
}

store_union! {
    /// `limit`: a create would pass the cap; `not_owner`: another profile's id, answered as missing so an id
    /// reveals nothing. Both write nothing.
    pub enum UpsertOutcome {
        Created = "created",
        Updated = "updated",
        Limit = "limit",
        NotOwner = "not_owner",
    }
}

store_union! {
    /// `UpsertOutcome` and `unknown_deck`: a slot names no deck of this profile's.
    pub enum TrioUpsertOutcome {
        Created = "created",
        Updated = "updated",
        Limit = "limit",
        NotOwner = "not_owner",
        UnknownDeck = "unknown_deck",
    }
}

impl From<UpsertOutcome> for TrioUpsertOutcome {
    fn from(outcome: UpsertOutcome) -> TrioUpsertOutcome {
        match outcome {
            UpsertOutcome::Created => TrioUpsertOutcome::Created,
            UpsertOutcome::Updated => TrioUpsertOutcome::Updated,
            UpsertOutcome::Limit => TrioUpsertOutcome::Limit,
            UpsertOutcome::NotOwner => TrioUpsertOutcome::NotOwner,
        }
    }
}

/// R2100000: an earlier version of a saved deck: one save's name and cards, no cosmetics.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DeckVersion {
    /// Server-minted.
    pub id: String,
    pub deck_id: String,
    pub profile_id: String,
    pub name: String,
    pub cards: Vec<String>,
    /// The save, or the last save of the burst it replaced.
    pub saved_at: i64,
}

store_union! {
    /// `added`: a new newest (the oldest past the cap dropped); `merged`: into the newest, in its window;
    /// `unchanged`: the newest matches; `missing`: no deck. The last two write nothing.
    pub enum DeckVersionOutcome {
        Added = "added",
        Merged = "merged",
        Unchanged = "unchanged",
        Missing = "missing",
    }
}

/// R2100000: what keeping `save` does. A restore (`None` `debounce_ms`) never merges, so the replaced
/// version stays.
pub fn deck_version_step(
    newest: Option<&DeckVersion>,
    save: &DeckVersion,
    debounce_ms: Option<i64>,
) -> DeckVersionOutcome {
    match (newest, debounce_ms) {
        (Some(newest), _) if newest.name == save.name && newest.cards == save.cards => {
            DeckVersionOutcome::Unchanged
        }
        (Some(newest), Some(window)) if save.saved_at - newest.saved_at < window => {
            DeckVersionOutcome::Merged
        }
        _ => DeckVersionOutcome::Added,
    }
}

// Queue modes (SPEC §9.5, R257) and what tickets and rooms freeze.

store_union! {
    /// R257: a ticket pairs only with one of the same mode.
    pub enum QueueMode {
        Bo1 = "bo1",
        Bo3 = "bo3",
        Random = "random",
        /// R10375000: Jlore Jlards, behind `JLARDS` (`crate::jlards`).
        Jlards = "jlards",
    }
}

impl QueueMode {
    /// Whether neither player brings a deck: All Random deals both (R258), and Jlore Jlards starts both from
    /// its own ten cards (§19).
    pub fn deckless(self) -> bool {
        matches!(self, QueueMode::Random | QueueMode::Jlards)
    }
}

/// One value per mode, as `PerPlayer` is per seat.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
pub struct PerMode<T> {
    pub bo1: T,
    pub bo3: T,
    pub random: T,
    pub jlards: T,
}

impl<T> Index<QueueMode> for PerMode<T> {
    type Output = T;

    fn index(&self, mode: QueueMode) -> &T {
        match mode {
            QueueMode::Bo1 => &self.bo1,
            QueueMode::Bo3 => &self.bo3,
            QueueMode::Random => &self.random,
            QueueMode::Jlards => &self.jlards,
        }
    }
}

impl<T> IndexMut<QueueMode> for PerMode<T> {
    fn index_mut(&mut self, mode: QueueMode) -> &mut T {
        match mode {
            QueueMode::Bo1 => &mut self.bo1,
            QueueMode::Bo3 => &mut self.bo3,
            QueueMode::Random => &mut self.random,
            QueueMode::Jlards => &mut self.jlards,
        }
    }
}

/// R259, R642, R1834002: in `jackioh-shared` for the series rules.
pub use jackioh_shared::deck::{FrozenDeck, FrozenTrio};

// Matches

store_union! {
    pub enum MatchStatus {
        Live = "live",
        Finished = "finished",
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MatchRow {
    pub id: String,
    pub seed: String,
    /// Seat order: (p1, p2).
    pub players: (String, String),
    /// Frozen from the tickets or room (§9.4, §9.5).
    pub decks: (Vec<String>, Vec<String>),
    pub catalog_version: String,
    /// R604: set when the queue (or a series it paired) made it, never for a room; only ranked moves a rating
    /// or rank. False reads back absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ranked: Option<bool>,
    /// R672: a rematch's or bot-vs-bot match's (R1555000); else `matches_mode_of` derives it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<QueueMode>,
    /// R672: a double-or-nothing rematch's; absent is 1, and only a ranked rematch writes 2.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stake: Option<i64>,
    pub status: MatchStatus,
    pub created_at: i64,
    pub finished_at: Option<i64>,
    /// Deadlines clients render, the grace countdown among them (§9.5).
    pub clocks: MatchClocks,
    /// R417: each seat's last board at the start, a `create_game` input frozen so a rebuild folds the same
    /// game. Absent when both are empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_boards: Option<(Vec<LastBoardEntry>, Vec<LastBoardEntry>)>,
    /// R678: two other players' last server boards a Glitch may field, frozen at creation. Absent if none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub glitch_boards: Option<(Vec<LastBoardEntry>, Vec<LastBoardEntry>)>,
    /// R642: the seats' dealt portraits. Cosmetic: in the `portraits` frame, never `PlayerView`. Absent
    /// (older match): `vanilla`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub portraits: Option<(PortraitId, PortraitId)>,
    /// R1834002: the seats' frozen loadouts. Cosmetic: in the `loadouts`/`cardLoadouts` frames and replay
    /// pages, never in `PlayerView`, the log, a replay hash or a game record. Absent: `Loadout::defaults`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loadouts: Option<(Loadout, Loadout)>,
    /// R768: `hash_state` of the final state, written with the result. Absent on a live, reaped (R112) or
    /// older match.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub final_hash: Option<String>,
    /// R3049000: the start's win-rate snapshot (`GameState.winRates`), frozen so rebuilds and replays fold
    /// the same picks. Absent: an older match, folding its version's table (R1266000).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub win_rates: Option<WinRateTable>,
    /// R6370000: the format an All Random match was dealt in (`resolve_format` on its seed), frozen so every
    /// fold generates the cards the game did (R6369000). Absent: every shipped set, and every older match.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<Format>,
    /// R10375001: the edition of the rules a Jlore Jlards match was dealt under (`JlardsSetup`), frozen so
    /// every fold plays the same game. Absent on a match of any other mode.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jlards_edition: Option<u32>,
    /// R10807001: its complexity level (§19.9), frozen with the edition; absent, the whole mode.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jlards_complexity: Option<u8>,
}

store_union! {
    /// R768: `open` while a claimed room or queue pair holds the id and no actor plays it, `live` while one
    /// does, `over` once ended.
    pub enum MatchPhase {
        Open = "open",
        Live = "live",
        Over = "over",
    }
}

/// R768: phase and seats, `open` included (`matches_get` reads only live and finished matches).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MatchSeats {
    pub phase: MatchPhase,
    /// Seat order, without unfilled or deleted seats.
    pub players: Vec<String>,
}

/// B50: `matches_may_watch`'s answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatchWatch {
    /// Friends with neither blocking the other, and a live match seating the friend but not the viewer.
    Allowed,
    /// Not such friends, or the id's 1v1 match (a reservation included) may not be watched: no other mode's
    /// game need be read.
    Refused,
    /// Such friends, and no 1v1 match has the id: another mode's game may.
    NoMatch,
}

/// R768: a finished match's row, result and log length (none once purged).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ReplayRow {
    #[serde(rename = "match")]
    pub row: MatchRow,
    pub result: ResultRow,
    pub actions: i64,
}

/// R768: a replay page open's one matches-row read: the seats in every status, the finished match's
/// replay row with a result (neither while live nor open, nor with no result), and `matches_mode_of`'s
/// answer derived from the same row. `None` for an id nothing holds.
#[derive(Clone, Debug, PartialEq)]
pub struct ReplayPageOpen {
    pub seats: MatchSeats,
    pub replay: Option<ReplayRow>,
    pub mode: Option<QueueMode>,
}

/// R768: a `GET /api/replays` page's edge, the last shown row's end time and match id; the next page
/// holds the rows strictly below it in `(ended_at desc, id desc)` order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplayCursor {
    pub ended_at: i64,
    pub id: String,
}

/// R768: a row of `GET /api/replays`, in one query; a fold reads `replays_get`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ReplayListRow {
    pub id: String,
    /// A deleted seat is the empty id.
    pub players: (String, String),
    pub catalog_version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ranked: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub portraits: Option<(PortraitId, PortraitId)>,
    pub result: ResultRow,
    pub actions: i64,
    pub mode: Option<QueueMode>,
    /// R6370000: as `MatchRow.format`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<Format>,
    /// R8984000: by the seat each account began in, whether a bot token drove it (R7859002).
    #[serde(default)]
    pub automated: (bool, bool),
}

impl ReplayListRow {
    pub fn of(replay: ReplayRow, mode: Option<QueueMode>) -> ReplayListRow {
        ReplayListRow {
            id: replay.row.id,
            players: replay.row.players,
            catalog_version: replay.row.catalog_version,
            ranked: replay.row.ranked,
            portraits: replay.row.portraits,
            result: replay.result,
            actions: replay.actions,
            mode,
            format: replay.row.format,
            automated: replay
                .row
                .loadouts
                .as_ref()
                .map_or((false, false), |(p1, p2)| (p1.automated, p2.automated)),
        }
    }
}

/// R8805000: a game `GET /api/friends/recent` reads: unranked, and no bot token drove either seat.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecentGame {
    pub id: String,
    /// The other seat's profile; empty when that account is deleted.
    pub opponent: String,
    pub ended_at: i64,
}

// The match host clock's deadlines (`matches.clocks`).
pub use jackioh_shared::host::clock::MatchClocks;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MatchActionRow {
    pub match_id: String,
    /// 1-based, gapless, append-only.
    pub seq: i64,
    pub action: Action,
    pub at: i64,
}

/// A live match's checkpoint (`public.match_checkpoints`, migration 0042): the actor's state after log row
/// `seq`, resumed from if it passes `actor::checkpoint`'s checks. `body_hash` is `body`'s FNV-1a.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MatchCheckpointRow {
    pub match_id: String,
    /// The log row it follows, and its nonce.
    pub seq: i64,
    pub nonce: String,
    pub catalog_version: String,
    /// `actor::checkpoint::RULES_FINGERPRINT`.
    pub rules: String,
    /// `config::MATCH_CHECKPOINT_VERSION`.
    pub checkpoint_version: i32,
    pub body: String,
    pub body_hash: String,
    pub at: i64,
}

// Rooms and tickets

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Room {
    pub code: String,
    pub host_profile_id: String,
    /// R264: a joiner plays it or is refused with it.
    pub mode: QueueMode,
    /// Frozen Bo1 deck; `[]` in other modes.
    pub host_deck: Vec<String>,
    /// R642: frozen with it.
    #[serde(default, skip_serializing_if = "Option::is_none", with = "absent_or_null")]
    pub host_portrait: Option<Option<String>>,
    /// R1834002: its slots; absent for none and in other modes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host_deck_slots: Option<DeckSlots>,
    /// Frozen, in a Conquest room only.
    pub host_trio: Option<FrozenTrio>,
    /// R1372, R924000: an All Random host's "More cards from" pick.
    #[serde(rename = "hostLeanSet", default, skip_serializing_if = "Option::is_none")]
    pub host_lean: Option<LeanPick>,
    /// R6370000: an All Random host's format pick, which the room plays whatever its joiner asks; `all`
    /// in other modes.
    #[serde(default, skip_serializing_if = "crate::api::decks::every_set")]
    pub host_format: FormatPick,
    /// R10807001: a Jlore Jlards host's complexity level, which the room plays; absent, the whole mode.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host_complexity: Option<u8>,
    pub catalog_version: String,
    pub created_at: i64,
    pub expires_at: i64,
    /// Set once, atomically, by the first joiner.
    pub guest_profile_id: Option<String>,
    pub match_id: Option<String>,
}

store_union! {
    pub enum TicketStatus {
        Open = "open",
        Matched = "matched",
        Canceled = "cancelled",
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Ticket {
    pub id: String,
    pub profile_id: String,
    pub rating: f64,
    pub mode: QueueMode,
    /// §9.4, §9.5: frozen at enqueue, untouched by later edits; Bo1 only.
    pub deck: Vec<String>,
    /// R642: frozen with it (R641's `null` otherwise).
    #[serde(default, skip_serializing_if = "Option::is_none", with = "absent_or_null")]
    pub portrait: Option<Option<String>>,
    /// R1834002: its slots; absent for none and in other modes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deck_slots: Option<DeckSlots>,
    /// R259: frozen; Conquest only.
    pub trio: Option<FrozenTrio>,
    /// R1372, R924000: an All Random ticket's "More cards from" pick.
    #[serde(rename = "leanSet", default, skip_serializing_if = "Option::is_none")]
    pub lean: Option<LeanPick>,
    /// R6370000: an All Random ticket's format pick, paired by `formats_pair`; `all` in other modes.
    #[serde(default, skip_serializing_if = "crate::api::decks::every_set")]
    pub format: FormatPick,
    pub catalog_version: String,
    pub enqueued_at: i64,
    pub status: TicketStatus,
    pub match_id: Option<String>,
}

/// R640002: a claimed ticket's wait from enqueue to claim, in ms.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TicketWait {
    pub mode: QueueMode,
    pub waited_ms: i64,
}

/// R640002: the queue readout's two figures in one round trip: the waits
/// `tickets_recent_waits` would answer for the same bound, oldest claim first
/// and then by id, and the games `results_count_since` would count.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct QueueReadout {
    pub waits: Vec<TicketWait>,
    pub games: i64,
}

// Results

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ResultRow {
    pub match_id: String,
    pub players: (String, String),
    /// Null for a draw (R79).
    pub winner_profile_id: Option<String>,
    pub reason: GameOverReason,
    pub turns: i64,
    pub ended_at: i64,
    pub rating_before: (f64, f64),
    pub rating_after: (f64, f64),
}

/// From `results`. A draw has no winner (the ceiling, a mutual hero death, an accepted draw, §9.5), so
/// wins + losses + draws is every finished match.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct ProfileRecord {
    pub wins: i64,
    pub losses: i64,
    pub draws: i64,
}

// Game records for the card statistics (SPEC §9.11, R376–R378). Server-only (migration 0014).

/// R377, R378: which records a read returns; `card_stats` applies per-seat pilots.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GameRecordQuery {
    pub source: SourceFilter,
    /// Null for every mode.
    pub mode: Option<GameMode>,
    /// Null for every patch.
    pub patch: Option<String>,
}

/// R1044000: which totals a read returns, with `drills` each card's turn and co-played counts (only the
/// current patch's drill-down). R5366000: Postgres reads `card_tallies`, and `card_totals` with drills.
/// R5368000: a `CardRows::reads_rollups` read also reads `card_rollups`; any other, `card_thin_tallies`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StatsTotalsQuery {
    pub source: SourceFilter,
    pub mode: Option<GameMode>,
    pub patch: Option<String>,
    pub drills: bool,
    /// Card totals only; records and game totals are read whole.
    #[serde(default)]
    pub cards: CardRows,
}

/// R4965000: which card totals a read keeps, and under which patch.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub enum CardRows {
    /// Every card total, under its own patch.
    #[default]
    All,
    /// No card total.
    None,
    /// Every card total under `MERGED_PATCH`, for a read summing every patch (R1583000's play rates).
    Merged,
    /// As `CardFiling::file`: the roll-up's filing (R5368000), the card statistics command's.
    Filed(CardFiling),
    /// R7748000: the kept snapshot, another patch's reach.
    Folds(CardFolds),
}

/// `CardRows::Merged`'s patch, which no version is.
pub const MERGED_PATCH: &str = "*";

impl CardRows {
    /// Where a total filed under `patch` is kept; `None` drops it.
    pub fn file<'a>(&'a self, patch: &'a str, card: &str) -> Option<&'a str> {
        match self {
            CardRows::All => Some(patch),
            CardRows::None => None,
            CardRows::Merged => Some(MERGED_PATCH),
            CardRows::Filed(filing) => filing.file(patch, card),
            CardRows::Folds(folds) => folds.file(patch, card),
        }
    }

    /// SPEC §11 R8340001: whether a kept total keeps the parts only the Cards tab reads, R4672003's choices
    /// and R4552002's made cards' turns (`SwingTally::made_acting`): not with the play versions folded in,
    /// which read neither.
    pub fn reads_cards_tab_parts(&self) -> bool {
        !matches!(self, CardRows::Folds(folds) if folds.every_patch())
    }

    /// R5174000: the patches the read keeps, if a list (none for no card total, a filing's
    /// `CardFiling::patches`); `None` reads every patch. Postgres reads the listed ones by key.
    pub fn patches(&self) -> Option<Vec<String>> {
        match self {
            CardRows::All | CardRows::Merged => None,
            CardRows::None => Some(Vec::new()),
            CardRows::Filed(filing) => filing.patches(),
            CardRows::Folds(folds) => folds.patches(),
        }
    }

    /// R5368000: whether a read of `patch` (`None`: all) takes rolled-up versions whole from `card_rollups`
    /// under their play version's first: only an all-patch read filing them so (`Merged`, a filing folding
    /// play versions). Others take breakdowns from `card_thin_tallies` under their own patch.
    pub fn reads_rollups(&self, patch: Option<&str>) -> bool {
        patch.is_none()
            && match self {
                CardRows::Merged => true,
                CardRows::Filed(filing) => filing.patches().is_none(),
                CardRows::Folds(folds) => folds.every_patch(),
                CardRows::All | CardRows::None => false,
            }
    }
}

/// R4965000: totals kept by filed version: a run as filed and, before it, each card's play versions
/// (R4675000) folded under their first, so the play versions' table (R4675001) sums as it did.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct CardFiling {
    /// Every shipped version, in `patches.json`'s order.
    pub versions: IndexSet<String>,
    /// Places in `versions` of the first and last kept as filed.
    pub kept_from: usize,
    pub kept_to: usize,
    /// Kept too: the build's own version, when not in `versions`.
    pub also_kept: Vec<String>,
    /// Each card's play versions beginning before `kept_from`, as first and last places.
    pub folded: IndexMap<String, Vec<(usize, usize)>>,
}

impl CardFiling {
    /// Where a total filed under `patch` is kept: as filed in the run, under its play version's first
    /// before it, or `None`.
    pub fn file<'a>(&'a self, patch: &'a str, card: &str) -> Option<&'a str> {
        if self.also_kept.iter().any(|kept| kept == patch) {
            return Some(patch);
        }
        let at = self.versions.get_index_of(patch)?;
        if at > self.kept_to {
            return None;
        }
        if at >= self.kept_from {
            return Some(patch);
        }
        let (first, _) = self
            .folded
            .get(card)?
            .iter()
            .find(|(first, last)| *first <= at && at <= *last)?;
        self.versions.get_index(*first).map(String::as_str)
    }

    /// R5174000: every patch `file` keeps, if it folds no play version; `None` if it does, as a folded total
    /// may come from any earlier patch.
    pub fn patches(&self) -> Option<Vec<String>> {
        if !self.folded.is_empty() {
            return None;
        }
        let run = self
            .versions
            .iter()
            .skip(self.kept_from)
            .take(self.kept_to.saturating_add(1).saturating_sub(self.kept_from));
        Some(run.chain(&self.also_kept).cloned().collect())
    }
}

/// SPEC §11 R7748000: card totals folded under their span's first version, first and last places in
/// `versions`: the card's spans, else its family's, else `shared`; none drops the row.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct CardFolds {
    pub versions: IndexSet<String>,
    /// Kept as filed.
    pub also_kept: Vec<String>,
    pub shared: Vec<(usize, usize)>,
    pub families: IndexMap<String, Vec<(usize, usize)>>,
    pub cards: IndexMap<String, Vec<(usize, usize)>>,
    /// With the play versions folded in, every patch is read (`CardRows::reads_rollups`), not those spanned,
    /// and only these cards kept (SPEC §11 R8340000).
    pub plays: Option<IndexSet<String>>,
}

impl CardFolds {
    /// SPEC §11 R8340004: each window alone, not the one before it.
    pub fn own_windows(&mut self) {
        for spans in std::iter::once(&mut self.shared).chain(self.families.values_mut()) {
            spans.drain(..spans.len().saturating_sub(1));
        }
    }

    pub fn every_patch(&self) -> bool {
        self.plays.is_some()
    }

    /// Where a total filed under `patch` is kept.
    pub fn file<'a>(&'a self, patch: &'a str, card: &str) -> Option<&'a str> {
        if self.plays.as_ref().is_some_and(|plays| !plays.contains(card)) {
            return None;
        }
        if self.also_kept.iter().any(|kept| kept == patch) {
            return Some(patch);
        }
        let at = self.versions.get_index_of(patch)?;
        let holding = |spans: &[(usize, usize)]| {
            spans
                .iter()
                .find(|(first, last)| *first <= at && at <= *last)
                .map(|(first, _)| *first)
        };
        let first = self
            .cards
            .get(card)
            .and_then(|spans| holding(spans))
            .or_else(|| holding(self.families.get(card_family(card)).unwrap_or(&self.shared)))?;
        self.versions.get_index(first).map(String::as_str)
    }

    /// R5174000: the patches spanned and `also_kept`, unless every patch is read.
    pub fn patches(&self) -> Option<Vec<String>> {
        if self.every_patch() {
            return None;
        }
        let spans = self.shared.iter().chain(self.families.values().flatten());
        let places: IndexSet<usize> = spans.flat_map(|(first, last)| *first..=*last).collect();
        let mut places: Vec<usize> = places.into_iter().collect();
        places.sort_unstable();
        let spanned = places
            .into_iter()
            .filter_map(|place| self.versions.get_index(place));
        Some(spanned.chain(&self.also_kept).cloned().collect())
    }
}

/// R4965000: `totals` filed by `rows`, two under one patch summed.
pub fn file_card_totals(totals: StatsTotals, rows: &CardRows) -> StatsTotals {
    if *rows == CardRows::All {
        return totals;
    }
    let mut filed = StatsTotals {
        records: totals.records,
        cards: IndexMap::new(),
        lists: totals.lists,
        game_totals: totals.game_totals,
    };
    for (key, cards) in totals.cards {
        for (card, total) in cards {
            let Some(patch) = rows.file(&key.patch, &card) else {
                continue;
            };
            let key = TotalsKey {
                patch: patch.to_string(),
                ..key.clone()
            };
            add_card_total(filed.cards.entry(key).or_default(), card, total);
        }
    }
    filed
}

/// Sums `total` into `card`'s in `cards`.
pub fn add_card_total(cards: &mut IndexMap<String, CardTotal>, card: String, total: CardTotal) {
    match cards.get_mut(&card) {
        Some(held) => held.add(&total),
        None => {
            cards.insert(card, total);
        }
    }
}

/// SPEC §11 R8340001: `stats` without the parts only the Cards tab reads, as Postgres reads them, null.
pub fn drop_cards_tab_parts(stats: &mut CardStats) {
    stats.choices = Sparse::default();
    for part in [&mut stats.swing, &mut stats.created_swing] {
        let mut tally = part.take();
        tally.made_acting = IndexMap::new();
        *part = Sparse::from(tally);
    }
}

/// R5368000: rolled versions' card totals by key, card by card: `card_rollups` (each in its play version's
/// first, with drills) or `card_thin_tallies` (each version's breakdowns alone, `thin_stats`).
pub type CardRowsByKey = IndexMap<TotalsKey, IndexMap<String, CardTotal>>;

/// SPEC §11 R8150001: one source's statistics rows as the tables hold them (`Tx::stats_rows_export`): the
/// three totals tables in one, each unrolled version's card totals with their drills, the rolled versions'
/// rows apart, and every batch folded with its records.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct StatsRows {
    pub totals: StatsTotals,
    pub thin: CardRowsByKey,
    pub rollups: CardRowsByKey,
    pub batches: IndexMap<String, usize>,
}

/// R1044000: `query`'s totals out of `held` (the three totals tables in one) and the rolled versions' rows,
/// filed as Postgres files them (#8053; R5174000, R5368000): records and game totals by key, then each
/// card total under the patch `query.cards` files it in, each key's rolled rows after it, turns and
/// co-played counts only with `drills`. The fake and the statistics' files (`stats_files`) read through it.
pub fn totals_read(
    held: &StatsTotals,
    rollups: &CardRowsByKey,
    thin: &CardRowsByKey,
    query: &StatsTotalsQuery,
) -> StatsTotals {
    let sources = sources_of(query.source);
    let wanted = |patch: &str, source: GameSource, mode: GameMode| {
        sources.contains(&source)
            && query.mode.is_none_or(|asked| mode == asked)
            && query.patch.as_deref().is_none_or(|asked| patch == asked)
    };
    let mut totals = StatsTotals {
        records: (held.records.iter())
            .filter(|(key, _)| wanted(&key.patch, key.source, key.mode))
            .map(|(key, records)| (key.clone(), *records))
            .collect(),
        cards: IndexMap::new(),
        lists: IndexMap::new(),
        game_totals: (held.game_totals.iter())
            .filter(|(key, _)| wanted(&key.patch, key.source, key.mode))
            .map(|(key, total)| (key.clone(), total.clone()))
            .collect(),
    };
    if query.cards == CardRows::None {
        return totals;
    }
    // #8053: filed as read, as Postgres files them (R5174000, R5368000), each key's rolled-up rows after it.
    let only: Option<IndexSet<String>> = query.cards.patches().map(|patches| patches.into_iter().collect());
    let read = |key: &TotalsKey| {
        wanted(&key.patch, key.source, key.mode) && only.as_ref().is_none_or(|only| only.contains(&key.patch))
    };
    let rolled = if query.cards.reads_rollups(query.patch.as_deref()) {
        rollups
    } else {
        thin
    };
    let mut file = |key: &TotalsKey, cards: &IndexMap<String, CardTotal>| {
        let mut filed_at: Vec<(&str, usize)> = Vec::new();
        for (card, total) in cards {
            let Some(patch) = query.cards.file(&key.patch, card) else {
                continue;
            };
            let at = match filed_at.iter().find(|(held, _)| *held == patch) {
                Some(&(_, at)) => at,
                None => {
                    let filed = TotalsKey {
                        patch: patch.to_string(),
                        ..key.clone()
                    };
                    let at = match totals.cards.get_index_of(&filed) {
                        Some(at) => at,
                        None => totals.cards.insert_full(filed, IndexMap::new()).0,
                    };
                    filed_at.push((patch, at));
                    at
                }
            };
            let Some((_, into)) = totals.cards.get_index_mut(at) else {
                continue;
            };
            let stats = || {
                let mut stats = total.stats.clone();
                if !query.cards.reads_cards_tab_parts() {
                    drop_cards_tab_parts(&mut stats);
                }
                stats
            };
            match into.get_mut(card) {
                Some(held) if query.drills => held.add(total),
                Some(held) => add_stats(&mut held.stats, &stats()),
                None if query.drills => {
                    into.insert(card.clone(), total.clone());
                }
                None => {
                    let stats = stats();
                    into.insert(
                        card.clone(),
                        CardTotal {
                            stats,
                            ..CardTotal::new(card)
                        },
                    );
                }
            }
        }
    };
    for (key, cards) in &held.cards {
        if !read(key) {
            continue;
        }
        file(key, cards);
        if let Some(cards) = rolled.get(key) {
            file(key, cards);
        }
    }
    for (key, cards) in rolled {
        if read(key) && !held.cards.contains_key(key) {
            file(key, cards);
        }
    }
    totals
}

/// R5368000: whether `version` may be rolled up under `filing` (`api::stats::snapshot_filing`): a shipped
/// version before its kept run; else an error, so no store deletes a row still read per version.
pub fn rollable(version: &str, filing: &CardFiling) -> Result<(), StoreError> {
    if filing
        .versions
        .get_index_of(version)
        .is_some_and(|at| at < filing.kept_from)
    {
        return Ok(());
    }
    Err(StoreError::from(format!(
        "stats_totals_roll_up: {version} is no shipped version before the run kept as filed"
    )))
}

/// R5368000: `card_thin_tallies`' fourteen breakdowns: no swing tallies (R4552001, R4552002) or choices
/// (R4672003, R4707001), which only `card_rollups` holds.
pub fn thin_stats(stats: &CardStats) -> CardStats {
    CardStats {
        swing: Sparse::default(),
        created_swing: Sparse::default(),
        choices: Sparse::default(),
        ..stats.clone()
    }
}

/// R1715000: a fold of records older than the totals: how many, and in id order those set aside unreadable
/// (marked folded, detail emptied, in no total).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FoldedRecords {
    pub folded: usize,
    pub unreadable: Vec<UnreadableGameRecord>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnreadableGameRecord {
    pub id: String,
    pub message: String,
}

/// R1976000: a claimed file's records folded and left out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BatchFolded {
    pub folded: usize,
    pub left_out: usize,
}

/// R5364000 (`public.stats_answers`): one kept public answer at `key` (route and query), with the totals'
/// generation read before building it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatsAnswerRow {
    pub key: String,
    pub generation: i64,
    pub catalog_version: String,
    pub build: Option<String>,
    pub built_at: i64,
    pub body: Vec<u8>,
}

// The Conquest series (SPEC §9.5, R330–R338, R262–R264): one row each, to survive a restart;
// `series_update` writes each next row.

pub use jackioh_shared::series::{SeriesEnd, SeriesGame, SeriesRow, SeriesSeat, SeriesSide, SeriesStatus};
// A ladder bot's decks and a new bot are `jackioh-shared`'s: the pool's decisions draw them, pure.
pub use jackioh_shared::bots::pool::{BotDeck, NewBot};

// The ranked ladder (SPEC §9.12, R603–R612). Rules: `ranked/*`; `api/ranked.rs` uses this port.

/// R609: seasons and season rows, with the hidden rating percentiles and Jlorious read.
pub use jackioh_shared::ranked::board::SeasonStanding;
pub use jackioh_shared::ranked::season::Season;

/// R610: an AI bot's own Glicko-2 rating. Its rank is a season row read against people's ratings, never in
/// Jlorious (R640000).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BotRating {
    pub bot_id: String,
    /// R2778000: a bot holds one per ladder.
    #[serde(default)]
    pub format: Ladder,
    pub glicko: Glicko,
    pub games: i64,
    pub updated_at: i64,
    /// R1560000: the AI generation (`crates/ai/generation.json`) last rated on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ai_generation: Option<i64>,
}

/// R1453, R1454, R1452: a ladder bot, with its profile's `created_at` and `current_match_id` and its R610
/// rating. Server-only.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BotRow {
    /// Also its R610 bot id.
    pub profile_id: String,
    /// Index in `BOT_STRENGTHS`.
    pub strength: usize,
    /// Think-time multiplier (R1452).
    pub speed: f64,
    pub persona: PersonaName,
    /// R1454: on from this UTC hour for `active_hours` hours.
    pub active_from_hour: i32,
    pub active_hours: i32,
    /// Bo1 decks; empty until dealt.
    pub decks: Vec<BotDeck>,
    pub decks_catalog_version: Option<String>,
    /// R641000: three decks sharing no card (R253); none until dealt.
    #[serde(default)]
    pub trio: Option<FrozenTrio>,
    #[serde(default)]
    pub trio_catalog_version: Option<String>,
    /// When its account reads as made.
    pub created_at: i64,
    /// R1454: none while in the pool.
    pub retired_at: Option<i64>,
    /// Constructed (`bot_ratings`), `RATING_START` before a row.
    pub rating: f64,
    /// R2778000: All Random's.
    #[serde(default = "rating_start")]
    pub random_rating: f64,
    /// R10375000: Jlore Jlards'.
    #[serde(default = "rating_start")]
    pub jlards_rating: f64,
    /// As for a profile (§9.5).
    pub in_match_id: Option<String>,
    /// R1555000: set and cleared by the pool's refresh.
    #[serde(default)]
    pub grinding: bool,
    /// Rated wins since it began grinding or last stepped up.
    #[serde(default)]
    pub grind_wins: i32,
    /// R1834005: wardrobe and worn picks, drawn by the pool. Never in the ledger or `GET /api/cosmetics`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cosmetics: Option<BotCosmetics>,
}

/// R1555000: what the kickoff reads before loading any bot. Server-only.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BotState {
    pub profile_id: String,
    pub in_match_id: Option<String>,
    pub grinding: bool,
    pub retired_at: Option<i64>,
}

impl From<&BotRow> for BotState {
    fn from(bot: &BotRow) -> Self {
        BotState {
            profile_id: bot.profile_id.clone(),
            in_match_id: bot.in_match_id.clone(),
            grinding: bot.grinding,
            retired_at: bot.retired_at,
        }
    }
}

/// R1834006: a person's seat as `cosmetics-fit` reads it. Never a bot's.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LoadoutSample {
    pub profile_id: String,
    pub account_created_at: i64,
    pub match_created_at: i64,
    pub deck: Vec<String>,
    pub loadout: Loadout,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RatedSide {
    /// Null for a bot or a since-deleted account.
    pub profile_id: Option<String>,
    pub bot_id: Option<String>,
    pub pilot: Pilot,
    pub before: Glicko,
    pub after: Glicko,
    /// Null for a bot.
    pub rank_before: Option<VisibleRank>,
    pub rank_after: Option<VisibleRank>,
}

store_union! {
    /// A ranked match, or a ranked series rated once as a whole (R262).
    pub enum RatedGameKind {
        Match = "match",
        Series = "series",
    }
}

/// The match's end reason, or the series' (R334).
pub use jackioh_shared::ranked::game::RatedReason;

/// R611: kept for good (account deletion empties a side's `profile_id`, as for `results`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RatedGameRow {
    pub id: String,
    pub kind: RatedGameKind,
    /// R2778000: an older row's is Constructed.
    #[serde(default)]
    pub format: Ladder,
    pub season_id: String,
    /// The newest patch (R375), and the catalog version played on.
    pub patch_version: String,
    pub catalog_version: String,
    pub sides: (RatedSide, RatedSide),
    /// Null for a draw.
    pub winner_side: Option<usize>,
    pub reason: RatedReason,
    pub ended_at: i64,
}

// Tutorial progress on the account (SPEC §9.10, R320): it only grows; the client merges it with the
// device's (R294, R321).

/// R320, R322: the newest explicit hide-or-show choice for the lesson path, at the device's epoch ms, never
/// later than the server's on arrival.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TutorialHiddenChoice {
    pub hidden: bool,
    pub at: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TutorialProgressRow {
    pub profile_id: String,
    /// Each once, in code-point order; unknown ones are kept.
    pub completed: Vec<String>,
    /// Null until first hidden or shown.
    pub hidden_choice: Option<TutorialHiddenChoice>,
}

/// One write, merged into the account's (R320).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TutorialMergeInput {
    pub profile_id: String,
    /// Handler-checked: lesson-id slugs, each once.
    pub completed: Vec<String>,
    pub hidden_choice: Option<TutorialHiddenChoice>,
    /// Server clock on arrival, stamped for operators (`updated_at`, `created_at`); never read.
    pub at: i64,
}

/// `limit` (nothing written) when the union would pass the cap, which only ids no lesson has can reach.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum TutorialMergeOutcome {
    Merged { progress: TutorialProgressRow },
    Limit,
}

// Player settings on the account (SPEC §9.1, R633, R634), merged by the client with the device's; a group
// is replaced only by a newer one.

/// Flat booleans, numbers and short texts the server keeps unread; a number stays its JSON (`1`, not `1.0`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(untagged)]
pub enum PlayerSettingValue {
    Bool(bool),
    Number(serde_json::Number),
    Text(String),
}

/// R633: a group of settings and when it last changed on the device (its epoch ms, never later than the
/// server's on arrival).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlayerSettingsGroup {
    pub at: i64,
    pub values: IndexMap<String, PlayerSettingValue>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlayerSettingsRow {
    pub profile_id: String,
    /// A group the client dropped is kept, and ignored by it.
    pub groups: IndexMap<String, PlayerSettingsGroup>,
    /// R10043000: the cosmetics marked as favorites, by kind. No settings merge touches them.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub favorites: BTreeMap<String, Vec<String>>,
}

/// One write, merged into the account's (R634).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlayerSettingsMergeInput {
    pub profile_id: String,
    /// Handler-checked: group ids, each a flat object.
    pub groups: IndexMap<String, PlayerSettingsGroup>,
    /// As `TutorialMergeInput.at`.
    pub at: i64,
}

/// The caller's caps (`PLAYER_SETTINGS_GROUPS_MAX`, `PLAYER_SETTINGS_BYTES_MAX`).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PlayerSettingsLimits {
    pub max_groups: i64,
    pub max_bytes: i64,
}

/// `limit` (nothing written) when the result would pass a cap, which only groups no client has can reach.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum PlayerSettingsMergeOutcome {
    Merged { settings: PlayerSettingsRow },
    Limit,
}

// Last boards (R417, R565, R678)

store_union! {
    /// R417: "your last game" is the last finished one of the kind: `server` a match, `practice` a paid
    /// practice game (R1303003).
    pub enum LastBoardKind {
        Server = "server",
        Practice = "practice",
    }
}

// Player statistics on the account (SPEC §9.11, R639, R654).

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlayerStatsRow {
    pub profile_id: String,
    pub stats: IndexMap<String, Value>,
    pub is_private: bool,
    pub updated_at: i64,
}

// Consent on the account (SPEC §9.4, R757000, R757001, migration 0034).

store_union! {
    /// R757001: how an account agreed to a terms version.
    pub enum TermsSource {
        /// At setup: the sign-up box, or a pending account's consent screen.
        Signup = "signup",
        /// After the terms changed.
        Reaccept = "reaccept",
        /// Migration 0034's, for an account older than the box.
        Baseline = "baseline",
    }
}

/// `public.terms_acceptances`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TermsAcceptanceRow {
    pub version: String,
    pub source: TermsSource,
    pub accepted_at: i64,
}

/// The age check (R757000) and every terms version agreed to (R757001), oldest first. No birth date is
/// stored.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ConsentRow {
    pub profile_id: String,
    pub age_checked_at: Option<i64>,
    pub age_min: Option<i32>,
    pub terms: Vec<TermsAcceptanceRow>,
}

/// #6128: what `GET /api/auth/me` reads of its own profile (`Tx::me_reads`): its unfinished series, its
/// consent, whether it holds an open queue ticket and its live co-op match.
#[derive(Clone, Debug)]
pub struct MeReads {
    /// §9.5: its in-match flag, read with `bot` so the two are of one moment (R8982000).
    pub match_id: Option<String>,
    pub series: Option<SeriesRow>,
    pub consent: ConsentRow,
    /// R8982000: an open ticket of its person's; a bot token's does not count.
    pub queued: bool,
    pub duos_match_id: Option<String>,
    pub battlegrounds_game_id: Option<String>,
    /// R9257000: a ticket in Battlegrounds' own queue.
    pub battlegrounds_queued: bool,
    /// R8982000: the name of the bot token that drives its seat in that match or series, if one does.
    pub bot: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FavoriteCard {
    pub id: String,
    pub count: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FunStats {
    pub nemesis_card_id: Option<String>,
    pub total_destroyed: i64,
    pub total_defeated: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PublicPlayerSummary {
    pub profile_id: String,
    /// R1436: joined from `profiles`, so a rename shows at once and rewrites no row.
    pub username: String,
    pub games: i64,
    pub wins: i64,
    pub losses: i64,
    pub draws: i64,
    pub win_rate: Option<f64>,
    pub favourite_cards: Vec<FavoriteCard>,
    pub fun_stats: FunStats,
    pub updated_at: i64,
}

/// R6388000: a players page's edge, its last row's sort key; the next page starts after it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PlayerStatsCursor {
    pub games: i64,
    pub updated_at: i64,
    pub profile_id: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct PlayerStatsListOptions {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub search: Option<String>,
    pub limit: i64,
    pub offset: i64,
    /// R6388000: start after this row; `offset` is 0 with it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<PlayerStatsCursor>,
}

// The retention purge

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RetentionPurgeInput {
    /// `account_activations` made before this go.
    pub activations_before: i64,
    pub match_actions_ended_before: i64,
    /// R1442: ended matches' telemetry before this goes.
    pub play_telemetry_ended_before: i64,
    /// R1044001: folded records' detail before this goes; ids stay.
    pub game_records_recorded_before: i64,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct RetentionPurgeResult {
    pub activations: i64,
    pub match_actions: i64,
    /// The three telemetry tables' rows.
    pub play_telemetry: i64,
    pub game_records: i64,
}

// Play telemetry (R1442, migration 0029): server-only, by match and seat, naming no profile. `seat` is the
// one the account BEGAN in (R677), as `MatchRow.players` names it.

/// `public.action_timings`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ActionTimingRow {
    pub match_id: String,
    pub seat: PlayerId,
    /// `match_actions.seq`.
    pub seq: i64,
    pub action_kind: ActionType,
    /// Actions the seat could have taken (`legal_actions` before the move).
    pub legal_count: i32,
    pub turn: i32,
    /// Ms from the push of the view that made it the seat's move.
    pub think_ms: i64,
    /// The seat's clock on arrival; absent if unread (a backfilled row).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clock_left_ms: Option<i64>,
    pub first_in_turn: bool,
    /// Ladder tier at the start, if read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rank_bucket: Option<RankTier>,
    pub pilot: Pilot,
}

/// An emote relayed before the result (`public.emote_events`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EmoteEventRow {
    pub match_id: String,
    pub seat: PlayerId,
    /// Its place among the match's emotes, from 0.
    pub ordinal: i32,
    pub emote_id: EmoteId,
    pub turn: i32,
    /// The last game event before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trigger_event: Option<GameEventType>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ms_since_trigger: Option<i64>,
    /// How long after the opponent's emote (since this seat's last) this one came.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply_to_opponent_ms: Option<i64>,
    pub pilot: Pilot,
}

/// How the match ended for one seat (`public.match_signals`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MatchSignalRow {
    pub match_id: String,
    pub seat: PlayerId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conceded_turn: Option<i32>,
    /// How far behind the seat stood as it conceded: the AI's evaluation, negated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub concede_eval_deficit: Option<f64>,
    pub draw_offers: i32,
    pub draw_accepted: bool,
    pub rematch_offered: bool,
    pub rematch_accepted: bool,
    pub timeouts: i32,
    pub pilot: Pilot,
}

/// R639000: one seat's signals beside its match's end, for `timing-fit`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SignalOutcomeRow {
    pub signal: MatchSignalRow,
    /// Whether the account that began in the seat won (not the one credited after a Glitch's swap, R677).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub won: Option<bool>,
    pub reason: GameOverReason,
    /// The match's last turn, from its result.
    pub turns: i64,
    /// R672: ranked (as every ladder bot's match is) and in no Conquest series.
    pub rematchable: bool,
}

/// Written by the actor with the result.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct PlayTelemetry {
    pub action_timings: Vec<ActionTimingRow>,
    pub emote_events: Vec<EmoteEventRow>,
    pub match_signals: Vec<MatchSignalRow>,
}

// Live matches, as `queue.rs`, rooms, the series and the rematch hand `actor::registry::Registry::start`.

pub use jackioh_shared::deck::MatchSeat;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StartMatchInput {
    pub match_id: String,
    pub seed: String,
    pub catalog_version: String,
    /// R604: true when the queue paired it.
    pub ranked: bool,
    pub seats: (MatchSeat, MatchSeat),
    /// As `MatchRow.mode`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<QueueMode>,
    /// As `MatchRow.stakes`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stake: Option<i64>,
    /// R3049000: a win-rate snapshot instead of the kept one (`api::stats::match_win_rates`); tests only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub win_rates: Option<WinRateTable>,
    /// R6370000: the format both seats were dealt in, as `MatchRow.format`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<Format>,
    /// R10807001: a Jlore Jlards game's complexity level; `None` for the whole mode, and for any other.
    pub jlards_complexity: Option<u8>,
    /// R7859002: by engine seat, whether a bot token drives the seat, frozen into the loadouts
    /// (`Loadout.automated`). No queue sets it yet (#7857's part 5); every caller passes `(false, false)`.
    #[serde(default)]
    pub automated: (bool, bool),
}

// The store: Db and Tx

/// Postgres behind a pool with the keys a game's seed and checkpoints are sealed under (#5717, R5717000), or
/// the fake's tables behind one lock, which hold them in memory only. Clones share them.
#[derive(Clone)]
pub enum Db {
    Pg(sqlx::PgPool, Arc<crate::seal::EngineKeys>),
    Fake(Arc<tokio::sync::Mutex<fake::FakeData>>),
}

/// Dropped without `commit`, it rolls back.
pub enum Tx<'a> {
    Pg(pg::PgTx<'a>),
    Fake(fake::FakeTx<'a>),
}

impl Db {
    pub fn fake() -> Db {
        Db::Fake(Arc::new(tokio::sync::Mutex::new(fake::FakeData::default())))
    }

    /// The only way to a `Tx`. Postgres (`pg::begin`): `BEGIN` as `service_role` with
    /// `request.jwt.claim.sub` = `claim_sub`, the profile the call is about (`""` for nobody), in one round
    /// trip for a uuid subject or none (else bound after `BEGIN`). The fake: its lock and an undo snapshot.
    /// R7858000: inside a bot token's request (`bot_api::acting_token`) it is stamped with the token.
    pub async fn begin(&self, claim_sub: Option<&str>) -> Result<Tx<'_>, StoreError> {
        let mut tx = match self {
            Db::Pg(pool, keys) => Tx::Pg(pg::begin(pool, keys, claim_sub).await?),
            Db::Fake(data) => Tx::Fake(fake::begin(data).await),
        };
        if let Some(token_id) = crate::bot_api::acting_token() {
            tx.bot_tokens_stamp(&token_id).await?;
        }
        Ok(tx)
    }

    /// Drops the pool's connections (an exiting CLI, `app::serve_until`'s drain).
    pub async fn close(&self) {
        if let Db::Pg(pool, _) = self {
            pg::close(pool).await;
        }
    }

    /// `/readyz`'s check. The pool connects lazily, so this finds a database that died after boot; the fake
    /// answers once its lock is free.
    pub async fn ping(&self) -> Result<(), StoreError> {
        match self {
            Db::Pg(pool, _) => {
                sqlx::query("select 1").execute(pool).await?;
                Ok(())
            }
            Db::Fake(data) => {
                drop(data.lock().await);
                Ok(())
            }
        }
    }
}

/// One method body: `pg::PgTx`'s async call, or the fake's plain one.
macro_rules! dispatch {
    ($self:ident, $name:ident ( $($arg:expr),* $(,)? )) => {
        match $self {
            Tx::Pg(t) => pg::$name(t, $($arg),*).await,
            Tx::Fake(f) => fake::$name(f, $($arg),*),
        }
    };
}

impl Tx<'_> {
    pub async fn commit(self) -> Result<(), StoreError> {
        match self {
            Tx::Pg(t) => pg::commit(t).await,
            Tx::Fake(f) => {
                fake::commit(f);
                Ok(())
            }
        }
    }

    /// R10423000: makes a pending account with a confirmed email active and logs it, or says why not, writing
    /// nothing (Postgres: `app.activate_account`, migration 0151). A refusal is RETURNED, not thrown. R111's
    /// grant is the activation's own.
    pub async fn activate(&mut self, input: &ActivateInput) -> StoreResult<ActivateResult> {
        dispatch!(self, activate(input))
    }

    /// The retention purge (`api/retention.rs`): activations, ended matches' logs and telemetry (R1442),
    /// and folded records' detail (ids kept, R1044001), each before its cutoff. Results, so ratings, stay.
    /// Postgres: `app.purge_expired_rows`, the one delete `match_actions`'s guard allows.
    pub async fn purge_expired(&mut self, input: &RetentionPurgeInput) -> StoreResult<RetentionPurgeResult> {
        dispatch!(self, purge_expired(input))
    }

    // profiles

    pub async fn profiles_get_by_id(&mut self, profile_id: &str) -> StoreResult<Option<Profile>> {
        dispatch!(self, profiles_get_by_id(profile_id))
    }

    pub async fn profiles_get_by_user_id(&mut self, user_id: &str) -> StoreResult<Option<Profile>> {
        dispatch!(self, profiles_get_by_user_id(user_id))
    }

    pub async fn profiles_get_many(&mut self, profile_ids: &[String]) -> StoreResult<Vec<Profile>> {
        dispatch!(self, profiles_get_many(profile_ids))
    }

    /// `profiles_get_many`, each row locked to the transaction's end in id order (R9579000), so two ranked
    /// results that share a player run in turn, the second reading what the first wrote.
    pub async fn profiles_lock_many(&mut self, profile_ids: &[String]) -> StoreResult<Vec<Profile>> {
        dispatch!(self, profiles_lock_many(profile_ids))
    }

    /// R1443: by key and tag (unique, R1434), for a sign-in by username.
    pub async fn profiles_get_by_username(
        &mut self,
        key: &str,
        tag: Option<i64>,
    ) -> StoreResult<Option<Profile>> {
        dispatch!(self, profiles_get_by_username(key, tag))
    }

    /// R6080000: people whose key starts with `prefix_key`, in byte order, then by tag.
    pub async fn profiles_search_username(
        &mut self,
        prefix_key: &str,
        limit: i64,
    ) -> StoreResult<Vec<Profile>> {
        dispatch!(self, profiles_search_username(prefix_key, limit))
    }

    /// At `rating`, with a new player's deviation and volatility (R603).
    pub async fn profiles_create(&mut self, input: &ProfileCreateInput) -> StoreResult<Profile> {
        dispatch!(self, profiles_create(input))
    }

    pub async fn profiles_set_status(&mut self, profile_id: &str, status: ProfileStatus) -> StoreResult<()> {
        dispatch!(self, profiles_set_status(profile_id, status))
    }

    /// R10039001: writes the profile picture and frame `patch` names; the ownership check is the caller's.
    pub async fn profiles_set_face(&mut self, profile_id: &str, patch: &FacePatch) -> StoreResult<()> {
        dispatch!(self, profiles_set_face(profile_id, patch))
    }

    pub async fn profiles_set_glicko(
        &mut self,
        profile_id: &str,
        ladder: Ladder,
        glicko: &Glicko,
    ) -> StoreResult<()> {
        dispatch!(self, profiles_set_glicko(profile_id, ladder, glicko))
    }

    /// R1434: the tag `key` gets now: none if the bare name is free, else the lowest free; reserves nothing.
    pub async fn profiles_username_tag_for(
        &mut self,
        profile_id: &str,
        key: &str,
    ) -> StoreResult<Option<i64>> {
        dispatch!(self, profiles_username_tag_for(profile_id, key))
    }

    /// R1434: the tag a new account's default `Player#n` gets now, the lowest free from 1 whether or not anyone
    /// holds the bare name; reserves nothing.
    pub async fn profiles_default_username_tag(&mut self) -> StoreResult<i64> {
        dispatch!(self, profiles_default_username_tag())
    }

    /// R1434, R1435: under a transaction lock on the key, so two simultaneous claims of a name get different
    /// tags. Refused in the cooldown (never on the first change from the default) and when the tag is not
    /// `claim.expected_tag`. A landed claim starts the cooldown and answers the prompt.
    pub async fn profiles_claim_username(
        &mut self,
        claim: &UsernameClaim,
    ) -> StoreResult<UsernameClaimOutcome> {
        dispatch!(self, profiles_claim_username(claim))
    }

    /// R1435: "Skip for now": answers the prompt, keeping the name.
    pub async fn profiles_answer_username_prompt(&mut self, profile_id: &str) -> StoreResult<()> {
        dispatch!(self, profiles_answer_username_prompt(profile_id))
    }

    /// Compare-and-set (R890000): `Some` seats only a free profile, else answers `false`, so nothing seats a
    /// player twice. `None` clears unconditionally. `Err` only for a missing profile.
    pub async fn profiles_set_in_match(
        &mut self,
        profile_id: &str,
        match_id: Option<&str>,
    ) -> StoreResult<bool> {
        dispatch!(self, profiles_set_in_match(profile_id, match_id))
    }

    /// Clears only while the seat names `match_id` (R890000), so a start-failure cleanup or a late result
    /// (every ending clears through it, §9.5) never wipes a newer match's (R1896000). Always `Ok`.
    pub async fn profiles_clear_in_match(&mut self, profile_id: &str, match_id: &str) -> StoreResult<()> {
        dispatch!(self, profiles_clear_in_match(profile_id, match_id))
    }

    /// R1523000: seated profiles and their matches, for the seat ledger's boot and reconcile.
    pub async fn profiles_seated(&mut self) -> StoreResult<Vec<SeatedProfile>> {
        dispatch!(self, profiles_seated())
    }

    /// (R264): those named in a match, in order.
    pub async fn profiles_in_match(&mut self, profile_ids: &[String]) -> StoreResult<Vec<String>> {
        dispatch!(self, profiles_in_match(profile_ids))
    }

    /// Deletes the profile and all only its own: collection and ledger, decks, trios, tutorial, age check and
    /// terms (R757000, R757001), tickets, unjoined rooms, its activation's link. Finished matches, results
    /// and series stay for the other player, the seat emptied, as co-op ones do for the teammate (R1497000).
    /// The caller first refuses a profile in a live match, series or co-op match, or in a running daily or
    /// bot arena game; the store refuses a live match's seat behind it (R3727008, R8923000).
    pub async fn profiles_remove(&mut self, profile_id: &str) -> StoreResult<bool> {
        dispatch!(self, profiles_remove(profile_id))
    }

    // seats (R1523000): the seat ledger's epoch

    /// `Err(Fenced)` unless `app.seat_epoch` still holds this process's boot `epoch`; every claiming
    /// transaction runs it before writing a seat. Postgres reads the row `for share`: no claim blocks, but a
    /// newer process's `seats_bump_epoch` waits for this transaction.
    pub async fn seats_fence(&mut self, epoch: i64) -> StoreResult<()> {
        dispatch!(self, seats_fence(epoch))
    }

    /// A booting process's first write: the epoch plus one, fencing an older process's later claims.
    pub async fn seats_bump_epoch(&mut self) -> StoreResult<i64> {
        dispatch!(self, seats_bump_epoch())
    }

    // activations

    /// One activation at a time of the caller's choosing; the server writes its own through `activate`.
    pub async fn activations_append(&mut self, row: &AccountActivation) -> StoreResult<()> {
        dispatch!(self, activations_append(row))
    }

    /// §9.8: per IP hash with an activation since `since`, its distinct accounts and activations; only the
    /// operator's `invite-clusters` reads it.
    pub async fn activations_clusters(&mut self, since: i64) -> StoreResult<Vec<InviteCluster>> {
        dispatch!(self, activations_clusters(since))
    }

    /// R10423003: false while the operator pauses new accounts (`app.settings.new_accounts_enabled`).
    pub async fn new_accounts_enabled(&mut self) -> StoreResult<bool> {
        dispatch!(self, new_accounts_enabled())
    }

    /// Flips that pause, which `activate` reads too; answers the old value.
    pub async fn new_accounts_set_enabled(&mut self, enabled: bool) -> StoreResult<bool> {
        dispatch!(self, new_accounts_set_enabled(enabled))
    }

    // collection (§9.4: an entitlement ledger): every mutation makes both writes,
    // `collection_upsert_quantities` and `collection_append_grants`, in one transaction.

    pub async fn collection_get(&mut self, profile_id: &str) -> StoreResult<Vec<CollectionEntry>> {
        dispatch!(self, collection_get(profile_id))
    }

    /// SETS each quantity to the given total, never adds: the caller read and computed it in this
    /// transaction (`set quantity = excluded.quantity`).
    pub async fn collection_upsert_quantities(
        &mut self,
        profile_id: &str,
        entries: &[CollectionEntry],
    ) -> StoreResult<()> {
        dispatch!(self, collection_upsert_quantities(profile_id, entries))
    }

    /// Append-only (§9.4); each `delta` is a change, so the ledger sums to the total.
    pub async fn collection_append_grants(&mut self, grants: &[CollectionGrant]) -> StoreResult<()> {
        dispatch!(self, collection_append_grants(grants))
    }

    // decks

    /// Oldest first: `created_at`, then `id`.
    pub async fn decks_list(&mut self, profile_id: &str) -> StoreResult<Vec<SavedDeck>> {
        dispatch!(self, decks_list(profile_id))
    }

    /// Whoever owns it; the caller checks `profile_id`.
    pub async fn decks_get(&mut self, deck_id: &str) -> StoreResult<Option<SavedDeck>> {
        dispatch!(self, decks_get(deck_id))
    }

    /// Whoever owns them, unordered, one row per stored deck; the caller checks `profile_id` and
    /// rebuilds slot order, so a deck named twice is looked up twice. Missing and malformed ids
    /// are left out, and an empty input reads nothing.
    pub async fn decks_get_many(&mut self, deck_ids: &[String]) -> StoreResult<Vec<SavedDeck>> {
        dispatch!(self, decks_get_many(deck_ids))
    }

    /// Inserts, or replaces the profile's own deck (keeping `created_at`). The cap is checked under a lock on
    /// the profile, so two concurrent creates cannot both pass it (`app.upsert_deck`).
    pub async fn decks_upsert(&mut self, deck: &SavedDeck, max_decks: i64) -> StoreResult<UpsertOutcome> {
        dispatch!(self, decks_upsert(deck, max_decks))
    }

    /// Deletes the profile's own deck, nulling every trio slot naming it in the same statement (R252).
    pub async fn decks_remove(&mut self, profile_id: &str, deck_id: &str) -> StoreResult<bool> {
        dispatch!(self, decks_remove(profile_id, deck_id))
    }

    // deck versions (R2100000)

    /// The profile's own deck's versions, newest first (`saved_at`, then `id`).
    pub async fn deck_versions_list(
        &mut self,
        profile_id: &str,
        deck_id: &str,
    ) -> StoreResult<Vec<DeckVersion>> {
        dispatch!(self, deck_versions_list(profile_id, deck_id))
    }

    /// Keeps `save` by `deck_version_step`, dropping the oldest past `max_versions`. Two saves of one deck
    /// run in turn (Postgres locks the deck's row).
    pub async fn deck_versions_keep(
        &mut self,
        save: &DeckVersion,
        debounce_ms: Option<i64>,
        max_versions: i64,
    ) -> StoreResult<DeckVersionOutcome> {
        dispatch!(self, deck_versions_keep(save, debounce_ms, max_versions))
    }

    // trios

    /// Oldest first: `created_at`, then `id`.
    pub async fn trios_list(&mut self, profile_id: &str) -> StoreResult<Vec<SavedTrio>> {
        dispatch!(self, trios_list(profile_id))
    }

    pub async fn trios_get(&mut self, trio_id: &str) -> StoreResult<Option<SavedTrio>> {
        dispatch!(self, trios_get(trio_id))
    }

    /// As `decks_upsert`, plus `unknown_deck` for a slot naming another's deck. The caller checked T1–T3
    /// (`check_trio_draft`); a constraint refuses a deck twice.
    pub async fn trios_upsert(&mut self, trio: &SavedTrio, max_trios: i64) -> StoreResult<TrioUpsertOutcome> {
        dispatch!(self, trios_upsert(trio, max_trios))
    }

    pub async fn trios_remove(&mut self, profile_id: &str, trio_id: &str) -> StoreResult<bool> {
        dispatch!(self, trios_remove(profile_id, trio_id))
    }

    // matches

    pub async fn matches_create(&mut self, row: &MatchRow) -> StoreResult<()> {
        dispatch!(self, matches_create(row))
    }

    pub async fn matches_get(&mut self, match_id: &str) -> StoreResult<Option<MatchRow>> {
        dispatch!(self, matches_get(match_id))
    }

    /// Each asked `live` or `over` match's portraits, in one primary-key read, unordered; unknown ids,
    /// non-uuids and `open` reservations are left out.
    pub async fn matches_portraits(&mut self, match_ids: &[String]) -> StoreResult<Vec<MatchPortraits>> {
        dispatch!(self, matches_portraits(match_ids))
    }

    /// Append-only (§9.3); rejects a held seq.
    pub async fn matches_append_actions(&mut self, rows: &[MatchActionRow]) -> StoreResult<()> {
        dispatch!(self, matches_append_actions(rows))
    }

    pub async fn matches_actions(&mut self, match_id: &str) -> StoreResult<Vec<MatchActionRow>> {
        dispatch!(self, matches_actions(match_id))
    }

    /// Without reading the log; false once purged or unknown.
    pub async fn matches_has_actions(&mut self, match_id: &str) -> StoreResult<bool> {
        dispatch!(self, matches_has_actions(match_id))
    }

    /// Stores only while the match is live, its log holds `row.seq` under `row.nonce`, and any held
    /// checkpoint is of an earlier seq. Answers whether it stored.
    pub async fn matches_put_checkpoint(&mut self, row: &MatchCheckpointRow) -> StoreResult<bool> {
        dispatch!(self, matches_put_checkpoint(row))
    }

    pub async fn matches_checkpoint(&mut self, match_id: &str) -> StoreResult<Option<MatchCheckpointRow>> {
        dispatch!(self, matches_checkpoint(match_id))
    }

    pub async fn matches_set_clocks(&mut self, match_id: &str, clocks: &MatchClocks) -> StoreResult<()> {
        dispatch!(self, matches_set_clocks(match_id, clocks))
    }

    /// Ends the match and drops its checkpoint.
    pub async fn matches_finish(&mut self, match_id: &str, at: i64) -> StoreResult<()> {
        dispatch!(self, matches_finish(match_id, at))
    }

    /// Every `live` match but daily games (§9.5); only the store suites read it all: the reaper reads
    /// `matches_past_ceiling`, and a restart rebuilds a match on its first socket (R744).
    pub async fn matches_live(&mut self) -> StoreResult<Vec<MatchRow>> {
        dispatch!(self, matches_live())
    }

    /// The reaper's read (§9.5, R112): live matches past `clocks.ceiling_at` at `now`.
    pub async fn matches_past_ceiling(&mut self, now: i64) -> StoreResult<Vec<MatchRow>> {
        dispatch!(self, matches_past_ceiling(now))
    }

    /// R257, R376: the mode a match was made in: a rematch's own row (R672) first, then `bo3` for a Conquest
    /// game (`series_with_game`), the room's, the paired tickets'; else `None`.
    pub async fn matches_mode_of(&mut self, match_id: &str) -> StoreResult<Option<QueueMode>> {
        dispatch!(self, matches_mode_of(match_id))
    }

    /// R263: forgets an unstarted reserved id (a Conquest series' first game when the series ended first).
    /// In Postgres an `open` row (`tickets_claim_pair`'s skeleton or a claimed room), whose drop frees a room
    /// code (R110). Never touches a live or finished match.
    pub async fn matches_discard_open(&mut self, match_id: &str) -> StoreResult<()> {
        dispatch!(self, matches_discard_open(match_id))
    }

    /// R679: a Glitch voided this live match: the row, its log and any in-match flag naming it go, as if it
    /// never existed. Never touches a finished match or one with a result.
    pub async fn matches_forget_voided(&mut self, match_id: &str) -> StoreResult<()> {
        dispatch!(self, matches_forget_voided(match_id))
    }

    /// R1450: the reaper's sweep of unstarted `open` rows with `ceiling_at` before `before` (expired rooms,
    /// claimed or not, and stale queue reservations), freeing room codes (R110), in-match flags and ticket
    /// links. Never touches a live or finished match.
    pub async fn matches_reap_open(&mut self, before: i64) -> StoreResult<u64> {
        dispatch!(self, matches_reap_open(before))
    }

    /// R768: written once with the result; a no-op if held or unknown.
    pub async fn matches_record_final_hash(&mut self, match_id: &str, final_hash: &str) -> StoreResult<()> {
        dispatch!(self, matches_record_final_hash(match_id, final_hash))
    }

    /// R768: phase and seats in every status, `open` included; `None` for an id nothing holds.
    pub async fn matches_seats(&mut self, match_id: &str) -> StoreResult<Option<MatchSeats>> {
        dispatch!(self, matches_seats(match_id))
    }

    /// B50 (#10759): what 1v1 `match_id` says to `viewer` watching `friend`, as one read. Watching oneself is
    /// refused unread, as no friendship joins an account to itself.
    pub async fn matches_may_watch(
        &mut self,
        viewer: &str,
        friend: &str,
        match_id: &str,
    ) -> StoreResult<MatchWatch> {
        if viewer == friend {
            return Ok(MatchWatch::Refused);
        }
        dispatch!(self, matches_may_watch(viewer, friend, match_id))
    }

    // replays (R768)

    /// A finished match with a result, whatever is left of its log.
    pub async fn replays_get(&mut self, match_id: &str) -> StoreResult<Option<ReplayRow>> {
        dispatch!(self, replays_get(match_id))
    }

    /// R768: a replay page open's one matches-row read (`ReplayPageOpen`): the seats, the replay row and
    /// the mode inputs in a single query, as `replays_list_with_modes` reads its page in one.
    pub async fn replays_page_open(&mut self, match_id: &str) -> StoreResult<Option<ReplayPageOpen>> {
        dispatch!(self, replays_page_open(match_id))
    }

    /// The finished matches with a result and an unpurged log `profile_id` sat in, newest ended first (the
    /// id breaks ties), at most `limit` rows strictly below `before` (`None` starts at the top), with
    /// `matches_mode_of`'s answer, in one query.
    pub async fn replays_list_with_modes(
        &mut self,
        profile_id: &str,
        limit: i64,
        before: Option<ReplayCursor>,
    ) -> StoreResult<Vec<ReplayListRow>> {
        dispatch!(self, replays_list_with_modes(profile_id, limit, before))
    }

    /// R8805000: the games between people `profile_id` sat in: over, with a result and an unpurged log,
    /// not ranked, and no seat a bot token drove (`Loadout::automated`). Newest ended first (the id breaks
    /// ties), at most `limit` rows strictly below `before`. Each seat looks no further than its newest
    /// `lookback` finished matches below `before`, whatever they are.
    pub async fn replays_recent_people(
        &mut self,
        profile_id: &str,
        limit: i64,
        lookback: i64,
        before: Option<ReplayCursor>,
    ) -> StoreResult<Vec<RecentGame>> {
        dispatch!(self, replays_recent_people(profile_id, limit, lookback, before))
    }

    /// R6080000: as `replays_list_with_modes`, purged logs included.
    pub async fn matches_of_profile(
        &mut self,
        profile_id: &str,
        limit: i64,
        before: Option<ReplayCursor>,
    ) -> StoreResult<Vec<ReplayListRow>> {
        dispatch!(self, matches_of_profile(profile_id, limit, before))
    }

    // rooms

    /// False when the code is taken.
    pub async fn rooms_create(&mut self, room: &Room) -> StoreResult<bool> {
        dispatch!(self, rooms_create(room))
    }

    pub async fn rooms_get(&mut self, code: &str) -> StoreResult<Option<Room>> {
        dispatch!(self, rooms_get(code))
    }

    /// One-shot: sets guest and match only while unclaimed and unexpired; `None` if someone got there first.
    pub async fn rooms_claim(
        &mut self,
        code: &str,
        guest_profile_id: &str,
        match_id: &str,
        at: i64,
    ) -> StoreResult<Option<Room>> {
        dispatch!(self, rooms_claim(code, guest_profile_id, match_id, at))
    }

    /// Unclaimed unexpired rooms (R890000): the advisory half of the per-host cap; the seat compare-and-set
    /// is the guard.
    pub async fn rooms_count_open_by_host(&mut self, host_profile_id: &str, at: i64) -> StoreResult<i64> {
        dispatch!(self, rooms_count_open_by_host(host_profile_id, at))
    }

    /// R1075000: those rooms (at most `MAX_OPEN_ROOMS_PER_HOST`), newest first (`created_at`, then code).
    pub async fn rooms_open_by_host(&mut self, host_profile_id: &str, at: i64) -> StoreResult<Vec<Room>> {
        dispatch!(self, rooms_open_by_host(host_profile_id, at))
    }

    // tickets

    pub async fn tickets_insert(&mut self, ticket: &Ticket) -> StoreResult<()> {
        dispatch!(self, tickets_insert(ticket))
    }

    pub async fn tickets_get(&mut self, ticket_id: &str) -> StoreResult<Option<Ticket>> {
        dispatch!(self, tickets_get(ticket_id))
    }

    pub async fn tickets_open_for_profile(&mut self, profile_id: &str) -> StoreResult<Option<Ticket>> {
        dispatch!(self, tickets_open_for_profile(profile_id))
    }

    pub async fn tickets_open_for_many(&mut self, profile_ids: &[&str]) -> StoreResult<Vec<Option<Ticket>>> {
        if profile_ids.is_empty() {
            return Ok(Vec::new());
        }
        dispatch!(self, tickets_open_for_many(profile_ids))
    }

    pub async fn tickets_list_open(&mut self) -> StoreResult<Vec<Ticket>> {
        dispatch!(self, tickets_list_open())
    }

    pub async fn tickets_count_open(&mut self) -> StoreResult<i64> {
        dispatch!(self, tickets_count_open())
    }

    /// R640002: waits of tickets claimed since `since` (people's and bots'), oldest claim first, then by id.
    pub async fn tickets_recent_waits(&mut self, since: i64) -> StoreResult<Vec<TicketWait>> {
        dispatch!(self, tickets_recent_waits(since))
    }

    /// R640002: the queue readout's two figures from one statement: the waits of
    /// tickets claimed since `since` and the games that ended since it. Answers
    /// exactly what `tickets_recent_waits(since)` and `results_count_since(since)`
    /// would, in one round trip instead of two.
    pub async fn queue_readout_counts(&mut self, since: i64) -> StoreResult<QueueReadout> {
        dispatch!(self, queue_readout_counts(since))
    }

    /// §9.5: "both tickets are claimed in one atomic statement": false unless both were open, so two
    /// matchers cannot pair one ticket twice.
    pub async fn tickets_claim_pair(
        &mut self,
        a_id: &str,
        b_id: &str,
        match_id: &str,
        at: i64,
    ) -> StoreResult<bool> {
        dispatch!(self, tickets_claim_pair(a_id, b_id, match_id, at))
    }

    /// Cancels the ticket if it is still open. R9565000: false when it was not (claimed, canceled or
    /// missing), so a caller learns that nothing was canceled.
    pub async fn tickets_cancel(&mut self, ticket_id: &str, at: i64) -> StoreResult<bool> {
        dispatch!(self, tickets_cancel(ticket_id, at))
    }

    /// R4446000: deletes cancelled tickets enqueued before `cutoff`, deck copies nothing reads again. Queued
    /// and claimed ones stay: `matches_mode_of` reads a match's mode from its claimed tickets.
    pub async fn tickets_purge(&mut self, cutoff: i64) -> StoreResult<i64> {
        dispatch!(self, tickets_purge(cutoff))
    }

    // results

    /// One row per match (§9.5); a second is `StoreError::Duplicate`.
    pub async fn results_insert(&mut self, row: &ResultRow) -> StoreResult<()> {
        dispatch!(self, results_insert(row))
    }

    pub async fn results_get_by_match(&mut self, match_id: &str) -> StoreResult<Option<ResultRow>> {
        dispatch!(self, results_get_by_match(match_id))
    }

    /// The games `profile_id` played: every result that seats it, less (R8984000) those a bot token drove its
    /// seat of.
    pub async fn results_record_for(&mut self, profile_id: &str) -> StoreResult<ProfileRecord> {
        dispatch!(self, results_record_for(profile_id))
    }

    // series

    pub async fn series_create(&mut self, series: &SeriesRow) -> StoreResult<()> {
        dispatch!(self, series_create(series))
    }

    pub async fn series_get(&mut self, series_id: &str) -> StoreResult<Option<SeriesRow>> {
        dispatch!(self, series_get(series_id))
    }

    /// Compare-and-set: writes only when the stored `version` is `next.version - 1`; false when another
    /// writer got there first, and the caller re-reads and re-applies.
    pub async fn series_update(&mut self, next: &SeriesRow) -> StoreResult<bool> {
        dispatch!(self, series_update(next))
    }

    /// The series whose game in play is this match (`status = 'playing'`, `next_match_id`).
    pub async fn series_by_match(&mut self, match_id: &str) -> StoreResult<Option<SeriesRow>> {
        dispatch!(self, series_by_match(match_id))
    }

    /// The series one of whose `games` is or was this match, any status; the banner reads it after a game.
    pub async fn series_with_game(&mut self, match_id: &str) -> StoreResult<Option<SeriesRow>> {
        dispatch!(self, series_with_game(match_id))
    }

    /// A profile is in at most one series that is not over.
    pub async fn series_active_for(&mut self, profile_id: &str) -> StoreResult<Option<SeriesRow>> {
        dispatch!(self, series_active_for(profile_id))
    }

    /// The sweeper's input (R263).
    pub async fn series_active(&mut self) -> StoreResult<Vec<SeriesRow>> {
        dispatch!(self, series_active())
    }

    // ranked

    /// Serializes season opens: `open_season_in_tx` takes it once the season is found missing and reads
    /// `ranked_seasons()` again under it, so racing opens, even of different ids, run in turn and the second
    /// sees the first's row (never soft-resetting off an older snapshot). It also waits for every ranked
    /// result being saved (`ranked_share_seasons`). Held to the transaction's end; a no-op where one process
    /// owns the store.
    pub async fn ranked_lock_seasons(&mut self) -> StoreResult<()> {
        dispatch!(self, ranked_lock_seasons())
    }

    /// R9579000: a ranked result's half of that lock, shared, so results never wait on each other, only on a
    /// season being opened, whose reset would otherwise overwrite a rating saved beside it. It also gives
    /// every later lock wait of the transaction `RANKED_LOCK_TIMEOUT_MS`. Taken only once the season exists:
    /// two holders that then asked for the exclusive lock would deadlock.
    pub async fn ranked_share_seasons(&mut self) -> StoreResult<()> {
        dispatch!(self, ranked_share_seasons())
    }

    /// Oldest first.
    pub async fn ranked_seasons(&mut self) -> StoreResult<Vec<Season>> {
        dispatch!(self, ranked_seasons())
    }

    /// False, writing nothing, when that id exists (another process opened it).
    pub async fn ranked_create_season(&mut self, season: &Season) -> StoreResult<bool> {
        dispatch!(self, ranked_create_season(season))
    }

    /// R609: the soft reset's input: every profile with a rated game and its rating on `ladder`, never a
    /// bot. R2778000: a rated game on either ladder makes a rated player of both.
    pub async fn ranked_rated_players(&mut self, ladder: Ladder) -> StoreResult<Vec<ResetPlayer>> {
        dispatch!(self, ranked_rated_players(ladder))
    }

    /// R609: a soft reset's ratings, in one statement.
    pub async fn ranked_reset_ratings(&mut self, ladder: Ladder, changes: &[ResetChange]) -> StoreResult<()> {
        dispatch!(self, ranked_reset_ratings(ladder, changes))
    }

    /// A season's `ladder` rows with current ratings, in profile-id order.
    pub async fn ranked_standings(
        &mut self,
        season_id: &str,
        ladder: Ladder,
    ) -> StoreResult<Vec<SeasonStanding>> {
        dispatch!(self, ranked_standings(season_id, ladder))
    }

    /// `ranked_standings` cut to what a rank read shows: the rows of `profile_ids` and every row at or above
    /// `min_ladder` (`ladder::jlorious_floor()`, all Jlorious draws from). `jlorious_order` over it, and the
    /// rank of any profile asked for, answer as over the whole season.
    pub async fn ranked_standings_subset(
        &mut self,
        season_id: &str,
        ladder: Ladder,
        profile_ids: &[String],
        min_ladder: i32,
    ) -> StoreResult<Vec<SeasonStanding>> {
        dispatch!(
            self,
            ranked_standings_subset(season_id, ladder, profile_ids, min_ladder)
        )
    }

    /// R606: how each of `ratings` compares to the season's placed rows on `ladder` that
    /// `ranked::board::counts` keeps, those of `excluding` left out: what `ranked_standings_subset` did not
    /// return, counted in the database.
    pub async fn ranked_placed_counts(
        &mut self,
        season_id: &str,
        ladder: Ladder,
        ratings: [f64; 2],
        excluding: &[String],
        strict: bool,
    ) -> StoreResult<[PlacedCounts; 2]> {
        dispatch!(
            self,
            ranked_placed_counts(season_id, ladder, ratings, excluding, strict)
        )
    }

    pub async fn ranked_rank(
        &mut self,
        season_id: &str,
        profile_id: &str,
        ladder: Ladder,
    ) -> StoreResult<Option<SeasonRank>> {
        dispatch!(self, ranked_rank(season_id, profile_id, ladder))
    }

    /// The profile's badges (R607, R2778000): its rows on every ladder, oldest season first, Constructed
    /// first within one.
    pub async fn ranked_ranks_of(&mut self, profile_id: &str) -> StoreResult<Vec<SeasonRank>> {
        dispatch!(self, ranked_ranks_of(profile_id))
    }

    /// Inserts or replaces a season row; only the player's own rated games call it. `peak_jlorious` keeps the
    /// better (lower) of stored and written, as a bystander's `ranked_note_peak_jlorious` can land between
    /// this writer's read and its write.
    pub async fn ranked_put_rank(&mut self, row: &SeasonRank) -> StoreResult<()> {
        dispatch!(self, ranked_put_rank(row))
    }

    /// R608: keeps the player's best Jlorious position in one targeted write, so it cannot undo a game the
    /// player just finished elsewhere.
    pub async fn ranked_note_peak_jlorious(
        &mut self,
        season_id: &str,
        ladder: Ladder,
        profile_id: &str,
        position: i64,
    ) -> StoreResult<()> {
        dispatch!(
            self,
            ranked_note_peak_jlorious(season_id, ladder, profile_id, position)
        )
    }

    /// R610: `None` before the bot's first rated game on `ladder`.
    pub async fn ranked_bot(&mut self, bot_id: &str, ladder: Ladder) -> StoreResult<Option<BotRating>> {
        dispatch!(self, ranked_bot(bot_id, ladder))
    }

    pub async fn ranked_put_bot(&mut self, bot: &BotRating) -> StoreResult<()> {
        dispatch!(self, ranked_put_bot(bot))
    }

    // bots (R1453, R1454, R1451, R1452)

    /// Retired ones included, oldest profile first (ties on id).
    pub async fn bots_list(&mut self) -> StoreResult<Vec<BotRow>> {
        dispatch!(self, bots_list())
    }

    /// `bots_list`'s rows for these profiles, in its order, retired ones included, each bot once; an id
    /// that names no bot adds nothing.
    pub async fn bots_get_many(&mut self, profile_ids: &[String]) -> StoreResult<Vec<BotRow>> {
        dispatch!(self, bots_get_many(profile_ids))
    }

    /// R1555000: in `bots_list`'s order.
    pub async fn bots_states(&mut self) -> StoreResult<Vec<BotState>> {
        dispatch!(self, bots_states())
    }

    /// One write: an `active` `bot` profile made at `created_at`, named the lowest free `Player#n` (R1434),
    /// no auth user; its `bots` row; its `bot_ratings` row at `seed_rating`, a new player's deviation and
    /// volatility, no games (R610).
    pub async fn bots_create(&mut self, bot: &NewBot) -> StoreResult<()> {
        dispatch!(self, bots_create(bot))
    }

    /// `None` puts it back in the pool; a retired bot finishes the match it is in.
    pub async fn bots_set_retired(&mut self, profile_id: &str, at: Option<i64>) -> StoreResult<()> {
        dispatch!(self, bots_set_retired(profile_id, at))
    }

    pub async fn bots_set_decks(
        &mut self,
        profile_id: &str,
        decks: &[BotDeck],
        catalog_version: &str,
    ) -> StoreResult<()> {
        dispatch!(self, bots_set_decks(profile_id, decks, catalog_version))
    }

    pub async fn bots_set_cosmetics(
        &mut self,
        profile_id: &str,
        cosmetics: &BotCosmetics,
    ) -> StoreResult<()> {
        dispatch!(self, bots_set_cosmetics(profile_id, cosmetics))
    }

    /// R1834006, R8803000: the frozen-loadout seats people played in matches begun since `since`, oldest first, in seat order.
    pub async fn matches_loadout_samples(&mut self, since: i64) -> StoreResult<Vec<LoadoutSample>> {
        dispatch!(self, matches_loadout_samples(since))
    }

    pub async fn bots_set_trio(
        &mut self,
        profile_id: &str,
        trio: &FrozenTrio,
        catalog_version: &str,
    ) -> StoreResult<()> {
        dispatch!(self, bots_set_trio(profile_id, trio, catalog_version))
    }

    /// R1453: claims an open ticket for a bot, one-shot as `tickets_claim_pair`: false unless the bot is free
    /// (in no match, no series not over (R641000), not retired) and the ticket open. On true the ticket
    /// names `match_id`, the `open` skeleton is written with the bot in it; the caller seats the owner.
    pub async fn tickets_claim_for_bot(
        &mut self,
        ticket_id: &str,
        bot_id: &str,
        match_id: &str,
        at: i64,
    ) -> StoreResult<bool> {
        dispatch!(self, tickets_claim_for_bot(ticket_id, bot_id, match_id, at))
    }

    /// `tickets_claim_for_bot` for a `bo3` ticket, the bot in no match: `match_id` is game 1's reserved id,
    /// and the series the caller writes in this transaction holds the bot between games. False otherwise.
    pub async fn tickets_claim_for_bot_series(
        &mut self,
        ticket_id: &str,
        bot_id: &str,
        match_id: &str,
        at: i64,
    ) -> StoreResult<bool> {
        dispatch!(
            self,
            tickets_claim_for_bot_series(ticket_id, bot_id, match_id, at)
        )
    }

    /// R639000: a one-shot claim of a free bot (as `tickets_claim_for_bot`) for the rematch `match_id`,
    /// whatever its schedule, with no ticket. On true the `open` skeleton is written for `players` with the
    /// bot in it; the caller seats the person.
    pub async fn bots_claim_for_rematch(
        &mut self,
        bot_id: &str,
        players: &(String, String),
        match_id: &str,
        catalog_version: &str,
        at: i64,
    ) -> StoreResult<bool> {
        dispatch!(
            self,
            bots_claim_for_rematch(bot_id, players, match_id, catalog_version, at)
        )
    }

    /// Resets its grinding wins to 0; an unknown bot is an error.
    pub async fn bots_set_grinding(&mut self, profile_id: &str, grinding: bool) -> StoreResult<()> {
        dispatch!(self, bots_set_grinding(profile_id, grinding))
    }

    /// A grinding bot's rated win: at `step_games` its strength steps up one (to `strongest` at most) and the
    /// count resets. Otherwise nothing changes.
    pub async fn bots_note_grind_win(
        &mut self,
        bot_id: &str,
        step_games: i32,
        strongest: usize,
    ) -> StoreResult<()> {
        dispatch!(self, bots_note_grind_win(bot_id, step_games, strongest))
    }

    /// `bots_claim_for_rematch` for two bots (`players`): false, writing nothing, unless both are free and
    /// different. On true the `open` skeleton is written with both in it.
    pub async fn bots_claim_pair(
        &mut self,
        players: &(String, String),
        match_id: &str,
        catalog_version: &str,
        at: i64,
    ) -> StoreResult<bool> {
        dispatch!(self, bots_claim_pair(players, match_id, catalog_version, at))
    }

    /// Frees bots whose match, claimed before `before`, never started (a crash or restart cut off its `open`
    /// skeleton): the skeleton and both profiles' in-match state go, as in `matches_discard_open`; the
    /// ticket stays claimed.
    pub async fn bots_release_stale_starts(&mut self, before: i64) -> StoreResult<Vec<String>> {
        dispatch!(self, bots_release_stale_starts(before))
    }

    /// R1453: newest first. R8984000: games a token drove `profile_id`'s seat of are not among them.
    pub async fn results_recent_opponents(
        &mut self,
        profile_id: &str,
        limit: usize,
    ) -> StoreResult<Vec<String>> {
        dispatch!(self, results_recent_opponents(profile_id, limit))
    }

    /// `results_recent_opponents` for each of `profile_ids`, in their order (R8984000's exclusion included).
    pub async fn results_recent_opponents_many(
        &mut self,
        profile_ids: &[&str],
        limit: usize,
    ) -> StoreResult<Vec<Vec<String>>> {
        if profile_ids.is_empty() {
            return Ok(Vec::new());
        }
        dispatch!(self, results_recent_opponents_many(profile_ids, limit))
    }

    /// People only, bots left out, and (R8984000) a seat a token drove.
    pub async fn results_count_active_humans(&mut self, since: i64) -> StoreResult<i64> {
        dispatch!(self, results_count_active_humans(since))
    }

    /// R640002: games against a bot included.
    pub async fn results_count_since(&mut self, since: i64) -> StoreResult<i64> {
        dispatch!(self, results_count_since(since))
    }

    /// R611: rejects a second row for one id.
    pub async fn ranked_record_game(&mut self, row: &RatedGameRow) -> StoreResult<()> {
        dispatch!(self, ranked_record_game(row))
    }

    pub async fn ranked_game(&mut self, id: &str) -> StoreResult<Option<RatedGameRow>> {
        dispatch!(self, ranked_game(id))
    }

    /// R748000: rated games with a bot side ended since `since`, oldest first, ties on id.
    pub async fn ranked_bot_games_since(&mut self, since: i64) -> StoreResult<Vec<RatedGameRow>> {
        dispatch!(self, ranked_bot_games_since(since))
    }

    // tutorial (R320)

    pub async fn tutorial_get(&mut self, profile_id: &str) -> StoreResult<Option<TutorialProgressRow>> {
        dispatch!(self, tutorial_get(profile_id))
    }

    /// One atomic merge: the lessons become the union (a write never removes one), and the choice is replaced
    /// only by a strictly newer one. `max_lessons` caps the union (`TUTORIAL_LESSONS_MAX`).
    pub async fn tutorial_merge(
        &mut self,
        input: &TutorialMergeInput,
        max_lessons: i64,
    ) -> StoreResult<TutorialMergeOutcome> {
        dispatch!(self, tutorial_merge(input, max_lessons))
    }

    // playerSettings (R633)

    pub async fn player_settings_get(&mut self, profile_id: &str) -> StoreResult<Option<PlayerSettingsRow>> {
        dispatch!(self, player_settings_get(profile_id))
    }

    /// R4403000: `put_settings`' read before its keep-out filter, locked until commit, so the later
    /// `player_settings_merge` cannot commit over a row this read did not see.
    pub async fn player_settings_get_for_update(
        &mut self,
        profile_id: &str,
    ) -> StoreResult<Option<PlayerSettingsRow>> {
        dispatch!(self, player_settings_get_for_update(profile_id))
    }

    /// R634: one atomic merge: a sent group replaces the stored one only when its `at` is strictly later.
    pub async fn player_settings_merge(
        &mut self,
        input: &PlayerSettingsMergeInput,
        limits: &PlayerSettingsLimits,
    ) -> StoreResult<PlayerSettingsMergeOutcome> {
        dispatch!(self, player_settings_merge(input, limits))
    }

    /// R10043000: replaces one kind's favorites, creating the row where there is none, and leaves every other
    /// kind's and the groups as they are.
    pub async fn player_settings_set_favorites(
        &mut self,
        profile_id: &str,
        kind: &str,
        ids: &[String],
        at: i64,
    ) -> StoreResult<()> {
        dispatch!(self, player_settings_set_favorites(profile_id, kind, ids, at))
    }

    // lastBoards (R417, R565): each profile's last finished game's board, per kind

    pub async fn last_boards_get(
        &mut self,
        profile_id: &str,
        kind: LastBoardKind,
    ) -> StoreResult<Option<Vec<LastBoardEntry>>> {
        dispatch!(self, last_boards_get(profile_id, kind))
    }

    /// R565: replaces it as a game of that kind ends.
    pub async fn last_boards_put(
        &mut self,
        profile_id: &str,
        kind: LastBoardKind,
        board: &[LastBoardEntry],
        at: i64,
    ) -> StoreResult<()> {
        dispatch!(self, last_boards_put(profile_id, kind, board, at))
    }

    /// R678: up to `count` non-empty `server` boards of distinct profiles not in `exclude_profile_ids`, at
    /// random (Postgres: from a random key on, in profile order, as uneven as `pg::last_boards_sample_others`
    /// says; the fake: table order).
    pub async fn last_boards_sample_others(
        &mut self,
        exclude_profile_ids: &[String],
        count: i64,
    ) -> StoreResult<Vec<Vec<LastBoardEntry>>> {
        dispatch!(self, last_boards_sample_others(exclude_profile_ids, count))
    }

    // gameRecords (R376)

    /// R376: false, writing nothing, when this id is held, even emptied by the purge (R1044001). R1044000: a
    /// written record is folded into the totals in this transaction, and only then.
    pub async fn game_records_insert(&mut self, record: &GameRecord) -> StoreResult<bool> {
        Ok(self
            .game_records_insert_batch(std::slice::from_ref(record))
            .await?
            .first()
            .copied()
            .unwrap_or(false))
    }

    /// `game_records_insert` for each, answering each; those written fold into the totals together.
    pub async fn game_records_insert_batch(&mut self, records: &[GameRecord]) -> StoreResult<Vec<bool>> {
        dispatch!(self, game_records_insert_batch(records))
    }

    /// The query's records whose detail is held (R1044001), in id order (code points).
    pub async fn game_records_list(&mut self, query: &GameRecordQuery) -> StoreResult<Vec<GameRecord>> {
        dispatch!(self, game_records_list(query))
    }

    /// Folds up to `limit` records older than the totals (first in id order), marking each folded; answers
    /// how many, and each set aside unread (R1715000). A newer record was folded as it was written.
    pub async fn game_records_fold_pending(&mut self, limit: usize) -> StoreResult<FoldedRecords> {
        dispatch!(self, game_records_fold_pending(limit))
    }

    /// R1976000: a development run's file folded with no row per record. `batch` (the file's SHA-256, lower
    /// hex) is claimed in `game_record_batches` first: `None`, folding nothing, if held. Records whose id
    /// `game_records` holds, or a file named before, are left out.
    pub async fn game_record_batch_fold(
        &mut self,
        batch: &str,
        records: &[GameRecord],
    ) -> StoreResult<Option<BatchFolded>> {
        dispatch!(self, game_record_batch_fold(batch, records))
    }

    /// R10638000: the unranked games with a record, even an emptied one, that ended in `[from, until)`, `match_id`
    /// and the Bot Arena's and qualifiers left out. A blank id, a deleted account's, has none.
    pub async fn game_records_counted(
        &mut self,
        match_id: &str,
        players: (&str, &str),
        from: i64,
        until: i64,
    ) -> StoreResult<CountedGames> {
        dispatch!(self, game_records_counted(match_id, players, from, until))
    }

    /// R10638000: marks the match as left out of the card statistics, once.
    pub async fn game_records_leave_out(&mut self, match_id: &str, reason: &str) -> StoreResult<()> {
        dispatch!(self, game_records_leave_out(match_id, reason))
    }

    pub async fn game_records_left_out(&mut self, match_id: &str) -> StoreResult<bool> {
        dispatch!(self, game_records_left_out(match_id))
    }

    /// R1596000: finished matches ended in `[ended_after, ended_before)` with a result, a final hash (R768;
    /// none on a ceiling draw, R112, R1253000), an unpurged log and no game record, even an emptied one, nor left
    /// out (R10638000).
    /// Earliest ended first, then by id.
    pub async fn game_records_unfiled(
        &mut self,
        ended_after: i64,
        ended_before: i64,
    ) -> StoreResult<Vec<String>> {
        dispatch!(self, game_records_unfiled(ended_after, ended_before))
    }

    /// No decklists: `stats_decklists` reads those.
    pub async fn stats_totals_load(&mut self, query: &StatsTotalsQuery) -> StoreResult<StatsTotals> {
        dispatch!(self, stats_totals_load(query))
    }

    /// R1044000 (R1454, R750000): the patch's live Best-of-1 human decklists, in first-recorded order.
    pub async fn stats_decklists(&mut self, patch: &str) -> StoreResult<Vec<ListTotal>> {
        dispatch!(self, stats_decklists(patch))
    }

    /// SPEC §11 R5368000: rolls up `version` (`rollable`, else an error): each card's row is added into its
    /// play version's `card_rollups` row under its first (`CardFiling::file`), co-played kept to
    /// `CO_PLAYED_KEPT` (R5387000), and its breakdowns into `card_thin_tallies` (alone, for a row `file`
    /// drops). Then its `card_tallies` and `card_totals` rows go. Answers the `card_tallies` rows moved (0
    /// once rolled up, until a record folds under it again). The totals' generation stays: no figure moves.
    pub async fn stats_totals_roll_up(&mut self, version: &str, filing: &CardFiling) -> StoreResult<u64> {
        dispatch!(self, stats_totals_roll_up(version, filing))
    }

    /// SPEC §11 R8150001: `source`'s rows of the statistics tables, read whole and kept apart as they are
    /// held, for `stats-export`.
    pub async fn stats_rows_export(&mut self, source: GameSource) -> StoreResult<StatsRows> {
        dispatch!(self, stats_rows_export(source))
    }

    /// R5368000: those of `patches`, in order, with a `card_tallies` or `card_totals` row to roll up.
    pub async fn stats_card_patches_held(&mut self, patches: &[String]) -> StoreResult<Vec<String>> {
        dispatch!(self, stats_card_patches_held(patches))
    }

    // statsAnswers (R5364000)

    /// Bumped by every fold into the totals, in its own transaction; 0 before the first.
    pub async fn stats_totals_generation(&mut self) -> StoreResult<i64> {
        dispatch!(self, stats_totals_generation())
    }

    /// The answer at `key` built under `catalog_version`; none if absent or built under another.
    pub async fn stats_answers_get(
        &mut self,
        key: &str,
        catalog_version: &str,
    ) -> StoreResult<Option<StatsAnswerRow>> {
        dispatch!(self, stats_answers_get(key, catalog_version))
    }

    /// Each written over the row at its key.
    pub async fn stats_answers_put(&mut self, answers: &[StatsAnswerRow]) -> StoreResult<()> {
        dispatch!(self, stats_answers_put(answers))
    }

    /// Drops every kept answer (a dev account's Fetch live, R5274000).
    pub async fn stats_answers_clear(&mut self) -> StoreResult<()> {
        dispatch!(self, stats_answers_clear())
    }

    // playerStats (R654): statistics and privacy setting

    pub async fn player_stats_get(&mut self, profile_id: &str) -> StoreResult<Option<PlayerStatsRow>> {
        dispatch!(self, player_stats_get(profile_id))
    }

    pub async fn player_stats_put(
        &mut self,
        profile_id: &str,
        stats: &IndexMap<String, Value>,
        is_private: bool,
        at: i64,
    ) -> StoreResult<()> {
        dispatch!(self, player_stats_put(profile_id, stats, is_private, at))
    }

    pub async fn player_stats_list_public(
        &mut self,
        options: &PlayerStatsListOptions,
    ) -> StoreResult<Vec<PublicPlayerSummary>> {
        dispatch!(self, player_stats_list_public(options))
    }

    // consent (R757000, R757001)

    /// A row with neither when nothing is stored.
    pub async fn consent_get(&mut self, profile_id: &str) -> StoreResult<ConsentRow> {
        dispatch!(self, consent_get(profile_id))
    }

    /// #6128: `series_active_for`, `consent_get`, `tickets_open_for_profile` (is there one) and
    /// `duos_matches_live_for` for one profile, with its in-match flag and the bot token playing for it
    /// (R8982000), in one statement on Postgres (`pg::me_reads`), so `GET /api/auth/me` waits on one round
    /// trip for them all, in its caller lookup's transaction (#9580). The fake, and a profile id that is no
    /// uuid, read them one by one.
    pub async fn me_reads(&mut self, profile_id: &str) -> StoreResult<MeReads> {
        if let Tx::Pg(t) = self
            && crate::auth::is_uuid(profile_id)
        {
            return pg::me_reads(t, profile_id).await;
        }
        let match_id = self
            .profiles_get_by_id(profile_id)
            .await?
            .and_then(|profile| profile.in_match_id);
        let series = self.series_active_for(profile_id).await?;
        let queued = match self.tickets_open_for_profile(profile_id).await? {
            Some(ticket) => self
                .queue_terms_of(&[ticket.id])
                .await?
                .iter()
                .all(|terms| terms.token_id.is_none()),
            None => false,
        };
        let mut seats = Vec::new();
        if let Some(id) = &match_id {
            seats.extend(self.bot_people_seats_of_match(id).await?);
        }
        if let Some(series) = &series {
            seats.extend(self.bot_people_seats_of_series(&series.id).await?);
        }
        let bot = match seats.into_iter().find(|seat| seat.profile_id == profile_id) {
            Some(seat) => self
                .bot_tokens_list(profile_id)
                .await?
                .into_iter()
                .find(|token| token.id == seat.token_id)
                .map(|token| token.name),
            None => None,
        };
        Ok(MeReads {
            match_id,
            series,
            consent: self.consent_get(profile_id).await?,
            queued,
            duos_match_id: self.duos_matches_live_for(profile_id).await?,
            battlegrounds_game_id: self.battlegrounds_live_for(profile_id).await?,
            battlegrounds_queued: self.battlegrounds_ticket_of(profile_id).await?.is_some(),
            bot,
        })
    }

    /// R757000: the first record stands.
    pub async fn consent_record_age(&mut self, profile_id: &str, min_age: i32, at: i64) -> StoreResult<()> {
        dispatch!(self, consent_record_age(profile_id, min_age, at))
    }

    /// R757001: once per version; a repeat changes nothing.
    pub async fn consent_record_terms(
        &mut self,
        profile_id: &str,
        version: &str,
        source: TermsSource,
        at: i64,
    ) -> StoreResult<()> {
        dispatch!(self, consent_record_terms(profile_id, version, source, at))
    }

    // playTelemetry (R1442)

    /// A held key stays as is, so a repeat changes nothing; a deleted account's seat is left out, so no write
    /// restores what the deletion removed. Refused, writing nothing, for an unstored match (foreign key).
    pub async fn play_telemetry_insert(&mut self, telemetry: &PlayTelemetry) -> StoreResult<()> {
        dispatch!(self, play_telemetry_insert(telemetry))
    }

    /// R672: the account that began in `seat` offered a rematch (`made` if one was made). A no-op while the
    /// seat has no signals row.
    pub async fn play_telemetry_note_rematch(
        &mut self,
        match_id: &str,
        seat: PlayerId,
        made: bool,
    ) -> StoreResult<()> {
        dispatch!(self, play_telemetry_note_rematch(match_id, seat, made))
    }

    /// Timings by seq, emotes by ordinal, signals p1 first.
    pub async fn play_telemetry_of(&mut self, match_id: &str) -> StoreResult<PlayTelemetry> {
        dispatch!(self, play_telemetry_of(match_id))
    }

    /// By match id then seq, for `timing-fit`.
    pub async fn play_telemetry_timings(&mut self) -> StoreResult<Vec<ActionTimingRow>> {
        dispatch!(self, play_telemetry_timings())
    }

    /// R639000: by match id then ordinal, for `timing-fit`.
    pub async fn play_telemetry_emotes(&mut self) -> StoreResult<Vec<EmoteEventRow>> {
        dispatch!(self, play_telemetry_emotes())
    }

    /// Signals rows beside their match's result, by match id then seat, for `timing-fit`; none without one.
    pub async fn play_telemetry_outcomes(&mut self) -> StoreResult<Vec<SignalOutcomeRow>> {
        dispatch!(self, play_telemetry_outcomes())
    }
}

// Social (SPEC S7): friend requests, friendships, blocks, presence, challenges, chat and the spectator
// setting. The rules are `social/*`.

/// B43: a pending friend request (`public.friend_requests`), one per direction and pair.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FriendRequestRow {
    pub id: String,
    pub from_profile: String,
    pub to_profile: String,
    pub created_at: i64,
}

/// B45: two friends (`public.friendships`), ordered `a < b`, and since when.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FriendshipRow {
    pub a: String,
    pub b: String,
    pub since: i64,
}

impl FriendshipRow {
    pub fn other(&self, profile_id: &str) -> &str {
        if self.a == profile_id { &self.b } else { &self.a }
    }
}

/// B46: one block (`public.blocks`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BlockRow {
    pub blocker: String,
    pub blocked: String,
    pub created_at: i64,
}

store_union! {
    /// B48, B49: `challenges.state`. Only an open one may be answered.
    pub enum ChallengeState {
        Open = "open",
        Accepted = "accepted",
        Declined = "declined",
        Canceled = "cancelled",
        Expired = "expired",
    }
}

/// B48: a challenge to a friend and the room it opened (`public.challenges`); the room expires with it, and
/// `mode` is the room's.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ChallengeRow {
    pub id: String,
    pub from_profile: String,
    pub to_profile: String,
    pub room_code: String,
    pub mode: QueueMode,
    pub created_at: i64,
    pub expires_at: i64,
    pub state: ChallengeState,
}

/// B53: one chat message (`public.chat_messages`), its body trimmed and filtered, and when it was read.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ChatMessageRow {
    pub id: String,
    pub from_profile: String,
    pub to_profile: String,
    pub body: String,
    pub created_at: i64,
    pub read_at: Option<i64>,
}

/// R1384000: a chat page's edge, its oldest message's time and id; the page before holds the messages before
/// it in `(created_at, id)` order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatCursor {
    pub created_at: i64,
    pub id: String,
}

impl ChatCursor {
    pub fn of(row: &ChatMessageRow) -> ChatCursor {
        ChatCursor {
            created_at: row.created_at,
            id: row.id.clone(),
        }
    }
}

/// B53: a chat report (`public.chat_reports`), one per message and reporter.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ChatReportRow {
    pub id: String,
    pub message_id: String,
    pub reporter: String,
    pub reason: String,
    pub created_at: i64,
}

/// A report and its message, as `moderate chat-reports` lists it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ChatReportListing {
    pub report: ChatReportRow,
    pub message: ChatMessageRow,
}

impl Tx<'_> {
    // friends (B43–B45)

    /// Sent or received, oldest first, the id breaking a tie.
    pub async fn friends_requests_of(&mut self, profile_id: &str) -> StoreResult<Vec<FriendRequestRow>> {
        dispatch!(self, friends_requests_of(profile_id))
    }

    pub async fn friends_request_get(&mut self, request_id: &str) -> StoreResult<Option<FriendRequestRow>> {
        dispatch!(self, friends_request_get(request_id))
    }

    /// This direction only.
    pub async fn friends_request_between(
        &mut self,
        from: &str,
        to: &str,
    ) -> StoreResult<Option<FriendRequestRow>> {
        dispatch!(self, friends_request_between(from, to))
    }

    /// False, writing nothing, when the sender already has one to the recipient (the unique key).
    pub async fn friends_request_create(&mut self, row: &FriendRequestRow) -> StoreResult<bool> {
        dispatch!(self, friends_request_create(row))
    }

    /// B45: false when there was none.
    pub async fn friends_request_delete(&mut self, request_id: &str) -> StoreResult<bool> {
        dispatch!(self, friends_request_delete(request_id))
    }

    /// B46: either way; answers how many went.
    pub async fn friends_requests_delete_between(&mut self, x: &str, y: &str) -> StoreResult<i64> {
        dispatch!(self, friends_requests_delete_between(x, y))
    }

    /// Oldest first.
    pub async fn friends_of(&mut self, profile_id: &str) -> StoreResult<Vec<FriendshipRow>> {
        dispatch!(self, friends_of(profile_id))
    }

    /// For `MAX_FRIENDS`.
    pub async fn friends_count(&mut self, profile_id: &str) -> StoreResult<i64> {
        dispatch!(self, friends_count(profile_id))
    }

    /// Either order.
    pub async fn friends_get(&mut self, x: &str, y: &str) -> StoreResult<Option<FriendshipRow>> {
        dispatch!(self, friends_get(x, y))
    }

    /// B44: friends from `at` (an existing pair keeps its row and date), deleting every request between
    /// them, either way.
    pub async fn friends_make(&mut self, x: &str, y: &str, at: i64) -> StoreResult<FriendshipRow> {
        dispatch!(self, friends_make(x, y, at))
    }

    /// False when they were not friends.
    pub async fn friends_remove(&mut self, x: &str, y: &str) -> StoreResult<bool> {
        dispatch!(self, friends_remove(x, y))
    }

    // blocks (B46)

    /// Oldest first.
    pub async fn blocks_of(&mut self, blocker: &str) -> StoreResult<Vec<BlockRow>> {
        dispatch!(self, blocks_of(blocker))
    }

    /// Either way.
    pub async fn blocks_between(&mut self, x: &str, y: &str) -> StoreResult<bool> {
        dispatch!(self, blocks_between(x, y))
    }

    /// Either way, in one read: the `pairs` a block stands between, spelled as given. A pair naming
    /// a non-uuid id is never blocked.
    pub async fn blocks_between_many(
        &mut self,
        pairs: &[(String, String)],
    ) -> StoreResult<BTreeSet<(String, String)>> {
        dispatch!(self, blocks_between_many(pairs))
    }

    /// The `candidates` a block stands between and `blocker`, either way, in one read, spelled as given.
    /// A non-uuid id names no one.
    pub async fn blocks_with(
        &mut self,
        blocker: &str,
        candidates: &[String],
    ) -> StoreResult<BTreeSet<String>> {
        dispatch!(self, blocks_with(blocker, candidates))
    }

    /// A block already made keeps its date.
    pub async fn blocks_add(&mut self, blocker: &str, blocked: &str, at: i64) -> StoreResult<()> {
        dispatch!(self, blocks_add(blocker, blocked, at))
    }

    /// False when there was none.
    pub async fn blocks_remove(&mut self, blocker: &str, blocked: &str) -> StoreResult<bool> {
        dispatch!(self, blocks_remove(blocker, blocked))
    }

    // presence (B47)

    /// A heartbeat; a later beat never moves it back.
    pub async fn presence_touch(&mut self, profile_id: &str, at: i64) -> StoreResult<()> {
        dispatch!(self, presence_touch(profile_id, at))
    }

    /// By profile id; one that never beat is left out.
    pub async fn presence_last_seen(&mut self, profile_ids: &[String]) -> StoreResult<IndexMap<String, i64>> {
        dispatch!(self, presence_last_seen(profile_ids))
    }

    /// R6023000: how many profiles beat at `since` or after.
    pub async fn presence_count_since(&mut self, since: i64) -> StoreResult<i64> {
        dispatch!(self, presence_count_since(since))
    }

    /// B47, one read for a friends list: those named that a Conquest series not over holds, in order named.
    pub async fn presence_in_series(&mut self, profile_ids: &[String]) -> StoreResult<Vec<String>> {
        dispatch!(self, presence_in_series(profile_ids))
    }

    /// One read for a friends list: each named profile's newest live co-op match (as
    /// `duos_matches_live_for`), in order named.
    pub async fn presence_in_duos(
        &mut self,
        profile_ids: &[String],
    ) -> StoreResult<IndexMap<String, String>> {
        dispatch!(self, presence_in_duos(profile_ids))
    }

    /// B50, one read for a friends list: those named whose live 1v1 match `viewer` may watch: friends, no
    /// block either way, seating the friend and not `viewer`, ranked or not (no setting refuses it,
    /// R2615000). In order named. Room (`SPECTATORS_PER_MATCH`) is the actor's to judge.
    pub async fn presence_watchable(
        &mut self,
        viewer: &str,
        profile_ids: &[String],
    ) -> StoreResult<Vec<String>> {
        dispatch!(self, presence_watchable(viewer, profile_ids))
    }

    /// R2881000, one read for a friends list: the named co-op matches where `viewer` and a seated person (a1,
    /// a2, and a 2v2's b1, b2, R3731002) stand blocked either way, in order named. A watcher of one seat sees
    /// the other's duel (§13.6), so a block with either refuses it; a 2v2's hint is the stricter.
    pub async fn presence_duos_blocked(
        &mut self,
        viewer: &str,
        match_ids: &[String],
    ) -> StoreResult<Vec<String>> {
        dispatch!(self, presence_duos_blocked(viewer, match_ids))
    }

    // profiles

    /// `profiles_get_by_id` for an id off the wire, which may be no id at all (Postgres answers `None` for a
    /// non-UUID rather than failing the cast).
    pub async fn profiles_find(&mut self, profile_id: &str) -> StoreResult<Option<Profile>> {
        dispatch!(self, profiles_find(profile_id))
    }

    // challenges (B48, B49)

    /// One of the same pair and direction still open but lapsed by `now` is marked expired first; one open
    /// and live makes this false, writing nothing (`challenges_open_pair_key`).
    pub async fn challenges_create(&mut self, row: &ChallengeRow, now: i64) -> StoreResult<bool> {
        dispatch!(self, challenges_create(row, now))
    }

    pub async fn challenges_get(&mut self, challenge_id: &str) -> StoreResult<Option<ChallengeRow>> {
        dispatch!(self, challenges_get(challenge_id))
    }

    /// Sent or received, not lapsed by `now`, oldest first.
    pub async fn challenges_open_of(&mut self, profile_id: &str, now: i64) -> StoreResult<Vec<ChallengeRow>> {
        dispatch!(self, challenges_open_of(profile_id, now))
    }

    /// B49: the live open challenge that opened the room `code`.
    pub async fn challenges_open_for_room(
        &mut self,
        code: &str,
        now: i64,
    ) -> StoreResult<Option<ChallengeRow>> {
        dispatch!(self, challenges_open_for_room(code, now))
    }

    /// Moves an open challenge to `state` (declined or canceled) and answers it; `None`, writing nothing,
    /// when it is not open.
    pub async fn challenges_close(
        &mut self,
        challenge_id: &str,
        state: ChallengeState,
    ) -> StoreResult<Option<ChallengeRow>> {
        dispatch!(self, challenges_close(challenge_id, state))
    }

    /// Either way; answers them.
    pub async fn challenges_close_between(
        &mut self,
        x: &str,
        y: &str,
        state: ChallengeState,
    ) -> StoreResult<Vec<ChallengeRow>> {
        dispatch!(self, challenges_close_between(x, y, state))
    }

    /// `guest` joined the room `code`: accepts the live open challenge to `guest` that opened it, if any.
    pub async fn challenges_accept_room(&mut self, code: &str, guest: &str, now: i64) -> StoreResult<bool> {
        dispatch!(self, challenges_accept_room(code, guest, now))
    }

    /// Deletes every challenge lapsed by `now`, open or closed, so none outlives its `CHALLENGE_TTL_MS`;
    /// answers the rows that went, in no promised order (R9756000).
    pub async fn challenges_purge(&mut self, now: i64) -> StoreResult<Vec<ChallengeRow>> {
        dispatch!(self, challenges_purge(now))
    }

    // rooms

    /// Frees an unjoined room: its code is open to the next room at once, and joining it misses as an unknown
    /// code does. A joined room is never touched.
    pub async fn rooms_release(&mut self, code: &str) -> StoreResult<bool> {
        dispatch!(self, rooms_release(code))
    }

    // chat (B53)

    /// R9566000: false, writing nothing, when a message holds the id already, whoever's it is.
    pub async fn chat_insert(&mut self, row: &ChatMessageRow) -> StoreResult<bool> {
        dispatch!(self, chat_insert(row))
    }

    pub async fn chat_get(&mut self, message_id: &str) -> StoreResult<Option<ChatMessageRow>> {
        dispatch!(self, chat_get(message_id))
    }

    /// R1384000: the newest `limit` messages between the two (either way) before `before` in `(created_at,
    /// id)` order (all when `None`), newest LAST.
    pub async fn chat_page(
        &mut self,
        x: &str,
        y: &str,
        before: Option<&ChatCursor>,
        limit: i64,
    ) -> StoreResult<Vec<ChatMessageRow>> {
        dispatch!(self, chat_page(x, y, before, limit))
    }

    /// Marks those sent to `reader` and unread as read at `at`.
    pub async fn chat_mark_read(&mut self, reader: &str, message_ids: &[String], at: i64) -> StoreResult<()> {
        dispatch!(self, chat_mark_read(reader, message_ids, at))
    }

    /// Unread messages sent to `profile_id`, by sender id.
    pub async fn chat_unread(&mut self, profile_id: &str) -> StoreResult<IndexMap<String, i64>> {
        dispatch!(self, chat_unread(profile_id))
    }

    /// False, writing nothing, when the reporter already reported the message.
    pub async fn chat_report(&mut self, row: &ChatReportRow) -> StoreResult<bool> {
        dispatch!(self, chat_report(row))
    }

    /// Deletes messages sent before `before`, and their reports; answers how many messages.
    pub async fn chat_purge(&mut self, before: i64) -> StoreResult<i64> {
        dispatch!(self, chat_purge(before))
    }

    /// Oldest first, the report's id breaking a tie. A report lasts as long as its message (`chat_purge`).
    pub async fn chat_reports_all(&mut self) -> StoreResult<Vec<ChatReportListing>> {
        dispatch!(self, chat_reports_all())
    }
}
// Social: watching a friend's game (B50) and sharing a replay with one (B52). Friends may always watch
// (R2615000): no profile setting refuses it.

/// B52: `sharer`, who held a seat in the finished match `match_id`, shares its replay with `friend`
/// (`public.replay_shares`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ReplayShare {
    pub match_id: String,
    pub sharer: String,
    pub friend: String,
    pub created_at: i64,
}

/// A share its friend may read now (`GET /api/replays/shared`): the sharer held a seat in the match, which
/// is over (`ended_at` its end, if held), and the two are still friends, neither blocking.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SharedReplayRow {
    pub match_id: String,
    pub sharer: String,
    pub created_at: i64,
    pub ended_at: Option<i64>,
}

impl Tx<'_> {
    /// Answers whether it wrote; a held share keeps its first `created_at`.
    pub async fn shares_put(&mut self, share: &ReplayShare) -> StoreResult<bool> {
        dispatch!(self, shares_put(share))
    }

    /// Answers whether a row went.
    pub async fn shares_remove(&mut self, match_id: &str, sharer: &str, friend: &str) -> StoreResult<bool> {
        dispatch!(self, shares_remove(match_id, sharer, friend))
    }

    /// B46: deletes every share between the two, either way: an unfriend or a block ends them for good.
    pub async fn shares_remove_between(&mut self, x: &str, y: &str) -> StoreResult<i64> {
        dispatch!(self, shares_remove_between(x, y))
    }

    /// R4390001: deletes shares whose match has no action-log row (purged): `readable_share!`'s `exists`
    /// test, negated.
    pub async fn shares_purge_orphaned(&mut self) -> StoreResult<i64> {
        dispatch!(self, shares_purge_orphaned())
    }

    /// Who shared the finished match `match_id` with `friend` and may still be read through: each held a
    /// seat in it and is still `friend`'s friend, neither blocking. First shared first.
    pub async fn shares_sharers(&mut self, match_id: &str, friend: &str) -> StoreResult<Vec<String>> {
        dispatch!(self, shares_sharers(match_id, friend))
    }

    /// Every share `friend` may read now (as `shares_sharers`), newest first, at most `limit`.
    pub async fn shares_for(&mut self, friend: &str, limit: i64) -> StoreResult<Vec<SharedReplayRow>> {
        dispatch!(self, shares_for(friend, limit))
    }

    /// R1435000: the friends `sharer` shared `match_id` with who may still read it (as `shares_sharers`),
    /// first shared first.
    pub async fn shares_by(&mut self, match_id: &str, sharer: &str) -> StoreResult<Vec<String>> {
        dispatch!(self, shares_by(match_id, sharer))
    }
}

// Daily games (SPEC §9.13): a 1v1 match at days per move beside its `matches` row, its invites (challenges,
// seeks) and move notices (email, push). Rules: `daily/*`, `jackioh_shared::host::daily`. Times: epoch ms.

store_union! {
    /// A challenge names one friend; a seek waits for any other player.
    pub enum DailyInviteKind {
        Challenge = "challenge",
        Seek = "seek",
    }
}

store_union! {
    /// Only an open one may be answered; a challenge closes accepted, declined, cancelled or expired, a seek
    /// paired, cancelled or expired.
    pub enum DailyInviteState {
        Open = "open",
        Accepted = "accepted",
        Declined = "declined",
        Cancelled = "cancelled",
        Expired = "expired",
        Paired = "paired",
    }
}

/// §9.13: a daily game beside its match (`public.daily_games`): `players` as it began (seat order), mode
/// `bo1` or `random`. A seat whose account was deleted after the game ended reads back as the empty id in
/// both stores (R4621000).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DailyGameRow {
    pub match_id: String,
    pub players: (String, String),
    pub mode: QueueMode,
    pub per_move_days: i32,
    pub clock: DailyClock,
    pub board: DailyBoard,
    pub next_deadline_at: Option<i64>,
    /// The log row the clock and board are of (0 before the first action); a move's write is conditional
    /// on it ([`Tx::daily_games_put`]).
    pub seq: i64,
    pub created_at: i64,
    pub ended_at: Option<i64>,
}

/// A daily challenge or seek (`public.daily_invites`): `to_profile` is `None` for a seek; `choice` is the
/// sender's deck or deal as the server froze it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DailyInviteRow {
    pub id: String,
    pub kind: DailyInviteKind,
    pub from_profile: String,
    pub to_profile: Option<String>,
    pub mode: QueueMode,
    pub per_move_days: i32,
    pub choice: Value,
    pub state: DailyInviteState,
    pub match_id: Option<String>,
    pub created_at: i64,
    pub expires_at: i64,
}

/// An account's daily notice settings (`public.daily_notify`), with its unsubscribe token (RFC 8058).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DailyNotifyRow {
    pub profile_id: String,
    pub email_on: bool,
    pub unsubscribe_token: String,
    pub last_email_at: Option<i64>,
    pub last_push_at: Option<i64>,
}

/// One browser's Web Push subscription (`public.push_subscriptions`), one per endpoint.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PushSubRow {
    pub id: String,
    pub profile_id: String,
    pub endpoint: String,
    pub p256dh: String,
    pub auth: String,
    pub created_at: i64,
}

impl Tx<'_> {
    // daily games

    /// Its `matches` row was written first, in this transaction or an earlier one. A second row is an error.
    pub async fn daily_games_create(&mut self, row: &DailyGameRow) -> StoreResult<()> {
        dispatch!(self, daily_games_create(row))
    }

    /// Running or ended; `None` for a non-uuid id too.
    pub async fn daily_games_get(&mut self, match_id: &str) -> StoreResult<Option<DailyGameRow>> {
        dispatch!(self, daily_games_get(match_id))
    }

    /// A player's list: every running game `profile_id` sits in, oldest first, then the newest
    /// `recent_finished` ended ones, newest ended first (the match id breaking ties).
    pub async fn daily_games_of(
        &mut self,
        profile_id: &str,
        recent_finished: i64,
    ) -> StoreResult<Vec<DailyGameRow>> {
        dispatch!(self, daily_games_of(profile_id, recent_finished))
    }

    /// After the move logged at `after + 1` (or the end), the running game's clock, board, earliest deadline
    /// and `ended_at`, its `seq` moved to `after + 1`. Only a running row still at `after` is written: false,
    /// writing nothing, when the game ended, a move was written after `after` (another request read the same
    /// seq; its row stands in the log, even under the same nonce), or there is none.
    pub async fn daily_games_put(
        &mut self,
        match_id: &str,
        after: i64,
        clock: &DailyClock,
        board: &DailyBoard,
        next_deadline_at: Option<i64>,
        ended_at: Option<i64>,
    ) -> StoreResult<bool> {
        dispatch!(
            self,
            daily_games_put(match_id, after, clock, board, next_deadline_at, ended_at)
        )
    }

    /// The sweep: running games due by `now`, and games ended by `now` whose match is still `live` (their
    /// result's write failed, so the sweep writes it again), by deadline or end, then match id. The first
    /// come through `daily_games_due_idx`, the second from live matches: finished games cost no read.
    pub async fn daily_games_due(&mut self, now: i64) -> StoreResult<Vec<String>> {
        dispatch!(self, daily_games_due(now))
    }

    /// Oldest first (the match id breaking a tie).
    pub async fn daily_games_running(&mut self) -> StoreResult<Vec<DailyGameRow>> {
        dispatch!(self, daily_games_running())
    }

    /// §9.13's cap: running games `profile_id` sits in, plus its open seeks and challenges live at `now`.
    pub async fn daily_active_count(&mut self, profile_id: &str, now: i64) -> StoreResult<i64> {
        dispatch!(self, daily_active_count(profile_id, now))
    }

    /// R3727004: locks the account's daily games, seeks and challenges to the transaction's end, so two
    /// requests at once count and write in turn (Postgres: an advisory lock; the fake runs one at a time).
    pub async fn daily_lock_account(&mut self, profile_id: &str) -> StoreResult<()> {
        dispatch!(self, daily_lock_account(profile_id))
    }

    /// R9592000: locks the mode and days per move's seeks to the transaction's end, so two seeks at once
    /// open in turn: the second's peek, a statement of its own after the lock, sees what the first's
    /// opening transaction committed (Postgres: an advisory lock; the fake runs one at a time). The key
    /// names no format pick, since different picks can pair (R6370000). Taken after
    /// [`Tx::daily_lock_account`], never across `prepare_between`.
    pub async fn daily_lock_seeks(&mut self, mode: QueueMode, per_move_days: i32) -> StoreResult<()> {
        dispatch!(self, daily_lock_seeks(mode, per_move_days))
    }

    // daily invites

    /// One of the same key (challenge: sender and friend; seek: sender, mode, days per move) open but lapsed
    /// by `now` is expired first; one open and live makes this false, writing nothing
    /// (`daily_invites_open_challenge_key`, `daily_invites_open_seek_key`).
    pub async fn daily_invites_create(&mut self, row: &DailyInviteRow, now: i64) -> StoreResult<bool> {
        dispatch!(self, daily_invites_create(row, now))
    }

    pub async fn daily_invites_get(&mut self, invite_id: &str) -> StoreResult<Option<DailyInviteRow>> {
        dispatch!(self, daily_invites_get(invite_id))
    }

    /// Sent or received, not lapsed by `now`, oldest first (the id breaking a tie).
    pub async fn daily_invites_open_of(
        &mut self,
        profile_id: &str,
        now: i64,
    ) -> StoreResult<Vec<DailyInviteRow>> {
        dispatch!(self, daily_invites_open_of(profile_id, now))
    }

    /// Moves an open invite to `state`, naming `match_id` if given, and answers it; `None`, writing nothing,
    /// when it is not open.
    pub async fn daily_invites_close(
        &mut self,
        invite_id: &str,
        state: DailyInviteState,
        match_id: Option<&str>,
    ) -> StoreResult<Option<DailyInviteRow>> {
        dispatch!(self, daily_invites_close(invite_id, state, match_id))
    }

    /// B46: moves every open challenge between the two, either way, to `state`; answers them, oldest first.
    pub async fn daily_invites_close_between(
        &mut self,
        x: &str,
        y: &str,
        state: DailyInviteState,
    ) -> StoreResult<Vec<DailyInviteRow>> {
        dispatch!(self, daily_invites_close_between(x, y, state))
    }

    /// R5440000: the oldest open seek of `mode` and `per_move_days`, live at `now`, from another profile,
    /// with no block either way and an active seeker, whose format pick pairs with `format` (R6370000,
    /// `formats_pair`; a stored choice with none is `all`). Claims and locks nothing.
    pub async fn daily_seek_peek(
        &mut self,
        mode: QueueMode,
        per_move_days: i32,
        format: FormatPick,
        me: &str,
        now: i64,
    ) -> StoreResult<Option<DailyInviteRow>> {
        dispatch!(self, daily_seek_peek(mode, per_move_days, format, me, now))
    }

    /// R5440000: `me` takes `seek_id` (to `paired`, naming `match_id`) and gets it back, only if it still
    /// fits `daily_seek_peek`'s read; else `None`. Of two claims of one seek the second is refused
    /// (Postgres: it waits on the first's row, then finds the seek no longer open).
    pub async fn daily_seek_claim(
        &mut self,
        seek_id: &str,
        (mode, per_move_days, format): (QueueMode, i32, FormatPick),
        me: &str,
        match_id: &str,
        now: i64,
    ) -> StoreResult<Option<DailyInviteRow>> {
        dispatch!(
            self,
            daily_seek_claim(seek_id, (mode, per_move_days, format), me, match_id, now)
        )
    }

    /// The sweep: every open invite lapsed by `now` moved to `expired`; answers them, oldest first.
    pub async fn daily_invites_expire(&mut self, now: i64) -> StoreResult<Vec<DailyInviteRow>> {
        dispatch!(self, daily_invites_expire(now))
    }

    /// R4390000: deletes every daily invite with `expires_at <= now`, whatever its state.
    pub async fn daily_invites_purge(&mut self, now: i64) -> StoreResult<i64> {
        dispatch!(self, daily_invites_purge(now))
    }

    /// R4691000: the least `expires_at`, whatever the state (the sweep deletes it then), if any.
    pub async fn daily_invites_next_lapse(&mut self) -> StoreResult<Option<i64>> {
        dispatch!(self, daily_invites_next_lapse())
    }

    // daily notices

    /// Writes a missing row first: email on, a fresh unsubscribe token, never emailed or pushed.
    pub async fn daily_notify_get(&mut self, profile_id: &str) -> StoreResult<DailyNotifyRow> {
        dispatch!(self, daily_notify_get(profile_id))
    }

    /// [`Tx::daily_notify_get`] for every id: one insert-if-missing and one select. A missing
    /// profile errors; an id that is no uuid and names no profile is skipped.
    pub async fn daily_notify_get_many(
        &mut self,
        profile_ids: &[String],
    ) -> StoreResult<IndexMap<String, DailyNotifyRow>> {
        dispatch!(self, daily_notify_get_many(profile_ids))
    }

    /// Sets whether the account is emailed (writing the default row first if none).
    pub async fn daily_notify_put(
        &mut self,
        profile_id: &str,
        email_on: bool,
    ) -> StoreResult<DailyNotifyRow> {
        dispatch!(self, daily_notify_put(profile_id, email_on))
    }

    /// Writes each `Some` of `email_at` and `push_at`, leaving each `None` (the default row written first).
    pub async fn daily_notify_sent(
        &mut self,
        profile_id: &str,
        email_at: Option<i64>,
        push_at: Option<i64>,
    ) -> StoreResult<()> {
        dispatch!(self, daily_notify_sent(profile_id, email_at, push_at))
    }

    pub async fn daily_notify_push_claim(
        &mut self,
        profile_id: &str,
        old: Option<i64>,
        claimed: i64,
    ) -> StoreResult<bool> {
        dispatch!(self, daily_notify_push_claim(profile_id, old, claimed))
    }

    pub async fn daily_notify_push_release(
        &mut self,
        profile_id: &str,
        claimed: i64,
        old: Option<i64>,
    ) -> StoreResult<bool> {
        dispatch!(self, daily_notify_push_release(profile_id, claimed, old))
    }

    /// RFC 8058: turns email off for the token's account: false for an unknown or malformed token, else true.
    pub async fn daily_notify_unsubscribe(&mut self, token: &str) -> StoreResult<bool> {
        dispatch!(self, daily_notify_unsubscribe(token))
    }

    // the player mail's days

    /// Takes one of the `cap` "your move" emails of the UTC day at `day` (`utc_day_bounds(..).0`): false
    /// once all are taken or `cap` <= 0. One statement, so two senders never take more than `cap`.
    pub async fn daily_email_claim(&mut self, day: i64, cap: i32) -> StoreResult<bool> {
        dispatch!(self, daily_email_claim(day, cap))
    }

    /// Gives back one email [`Tx::daily_email_claim`] took, for a failed send; never below 0.
    pub async fn daily_email_release(&mut self, day: i64) -> StoreResult<()> {
        dispatch!(self, daily_email_release(day))
    }

    // push subscriptions

    /// A held endpoint keeps its id and takes the rest of `row`, so a re-subscribing browser is one row.
    pub async fn push_subs_add(&mut self, row: &PushSubRow) -> StoreResult<()> {
        dispatch!(self, push_subs_add(row))
    }

    /// Oldest first (the id breaking a tie).
    pub async fn push_subs_of(&mut self, profile_id: &str) -> StoreResult<Vec<PushSubRow>> {
        dispatch!(self, push_subs_of(profile_id))
    }

    /// How many subscriptions [`Tx::push_subs_of`] would return, without reading their secrets.
    pub async fn push_subs_count(&mut self, profile_id: &str) -> StoreResult<usize> {
        dispatch!(self, push_subs_count(profile_id))
    }

    /// [`Tx::push_subs_of`] for every id in one select; an empty [`Vec`] where none, no entry for an
    /// id that is no uuid and names no profile.
    pub async fn push_subs_of_many(
        &mut self,
        profile_ids: &[String],
    ) -> StoreResult<IndexMap<String, Vec<PushSubRow>>> {
        dispatch!(self, push_subs_of_many(profile_ids))
    }

    /// With `Some(profile_id)` only while it is that account's (its own unsubscribe), with `None` whoever's
    /// (the push service said it is gone). False when nothing went.
    pub async fn push_subs_delete(&mut self, endpoint: &str, profile_id: Option<&str>) -> StoreResult<bool> {
        dispatch!(self, push_subs_delete(endpoint, profile_id))
    }
}
