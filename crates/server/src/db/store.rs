//! The persistence port (SPEC §9.1, §9.2; `docs/v0.3.0/SURFACE.md` §4.3, §11.2, §11.3). `api` and `actor`
//! reach the database only through these methods, so the same handlers run on Postgres (`pg`) and on the
//! in-memory fake (`fake`) the unit tests and `E2E=1` use.
//!
//! No traits: `Db` and `Tx` are enums, one variant per implementation, and each store method is one `Tx`
//! method `<substore>_<method>` dispatching to `pg::<name>` or `fake::<name>`. A transaction is
//!
//! ```ignore
//! let mut tx = app.db.begin(Some(profile_id)).await?;
//! // … tx.decks_upsert(&deck, MAX_SAVED_DECKS).await? …
//! tx.commit().await?;
//! ```
//!
//! and a `Tx` dropped without `commit` rolls back (Postgres: sqlx's `Transaction` drop; the fake: its
//! `begin` snapshot). A `Tx` is passed down, so nothing nests.
//!
//! Clocks and limits: `config.rs` (R79; §9.4, §9.5). Epoch ms, counts, caps and sequence numbers are `i64`;
//! ratings, deviations and volatilities `f64` (migration 0022: `double precision`).

use std::ops::{Index, IndexMut};
use std::sync::Arc;

use indexmap::{IndexMap, IndexSet};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use jackioh_engine::WinRateTable;
use jackioh_engine::wire::{
    Action, ActionType, CardStats, CardTotal, EmoteId, GameEventType, GameMode, GameOverReason, GameRecord,
    LeanPick, ListTotal, PlayerId, PortraitId, SourceFilter, Sparse, StatsTotals, TotalsKey,
};
use jackioh_shared::host::daily::{DailyBoard, DailyClock};

use super::{fake, pg};
use crate::bots::cosmetics::BotCosmetics;
use crate::config::PersonaName;
use crate::loadout::{DeckSlots, Loadout};
use crate::ranked::glicko2::Glicko;
use crate::ranked::ladder::{Ladder, RankTier, SeasonRank, VisibleRank};
use crate::ranked::season::{ResetChange, ResetPlayer};
use crate::username::render_username;

/// R417: one card of a last board — the card and its face, never its stats (C+ #29).
pub use jackioh_engine::state::LastBoardEntry;

/// R611: who played a side of a rated game: a person, or one of the AI bots (R610).
pub use jackioh_engine::wire::Pilot;

// Errors

/// A store method's failure. A refusal answered as a value (`RedeemResult`, `UpsertOutcome`, a `false`,
/// a `None`) is never one.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// `results_insert`'s refusal of a second row for one match (§9.5), its own variant because a writer
    /// whose `results_get_by_match` ran before a concurrent first writer committed meets the duplicate
    /// only here, and `results.rs` retries and finds the winner's row. Postgres: `unique_violation`
    /// (23505) on `results_pkey`.
    #[error("result for match {0} is already recorded")]
    Duplicate(String),
    /// R776000: `matches_append_actions` met a seq the log holds under another nonce, or a nonce it holds
    /// at another seq: the log has moved past the actor (a commit whose answer was lost, or a second
    /// writer). A nonce at its own seq is no clash: the log answers it with that row.
    #[error("{0}")]
    SeqClash(String),
    /// R1523000: `seats_fence` found the seat epoch past the one this process booted on. The claiming
    /// transaction writes nothing, and its door answers 503.
    #[error("the seat ledger's epoch has moved on: a newer server holds the seats")]
    Fenced,
    /// The driver's own failure: a lost connection, a constraint, a function's `raise`.
    #[error(transparent)]
    Db(#[from] sqlx::Error),
    /// Anything else: a row not in the port's shape, or the fake's refusal of what Postgres refuses by
    /// constraint.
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

// From `jackioh-shared`, whose frozen decks use it.
pub(crate) use jackioh_shared::absent_or_null;

/// A string-literal union as a Rust enum: one unit variant per literal, serialized as it, with `as_str`
/// (the text the wire, a column or a function holds), `FromStr`, `Display` and `ALL` (declaration order).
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
    /// R1452: a person, or a ladder bot. Server-only (`profiles.kind`, migration 0032, which no client role
    /// may read): no response carries it, so no read tells a bot's seat from a person's.
    #[derive(Default)]
    pub enum ProfileKind {
        #[default]
        Human = "human",
        Bot = "bot",
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub id: String,
    /// R1452: a person's or a ladder bot's. Server-only, like the rating.
    #[serde(default)]
    pub kind: ProfileKind,
    pub user_id: String,
    pub email: String,
    /// R1432, R1434: the base name, NFKC-normalized (`Max` of `Max#3`); written only by the username
    /// routes, and every read that shows a player joins it from here (R1436).
    pub username_base: String,
    /// R1434: the key two base names clash on, `username::username_key` of the base.
    pub username_key: String,
    /// R1434: the tag, 1 or more, when the base was taken; none for a bare name.
    pub username_tag: Option<i64>,
    /// R1435: epoch ms of the last username change, which starts the cooldown; none while the default holds.
    pub username_changed_at: Option<i64>,
    /// R1435: whether the prompt after activation has been answered, by a pick or a skip.
    pub username_prompted: bool,
    pub status: ProfileStatus,
    /// R603: the hidden Glicko-2 rating, deviation and volatility. Server-only: no response carries them
    /// (R612); the queue's rating window reads the first.
    pub rating: f64,
    pub rating_deviation: f64,
    pub rating_volatility: f64,
    /// R2778000: the All Random ladder's hidden Glicko-2 triple (migration 0076); the three above are
    /// Constructed's. Server-only (R612).
    #[serde(default = "rating_start")]
    pub random_rating: f64,
    #[serde(default = "rating_deviation_start")]
    pub random_rating_deviation: f64,
    #[serde(default = "rating_volatility_start")]
    pub random_rating_volatility: f64,
    /// Non-null while the profile is in a match (§9.5: every ending clears it).
    pub in_match_id: Option<String>,
    pub created_at: i64,
}

impl Profile {
    /// The username as shown: `Max`, or `Max#3` when it carries a tag (R1432).
    pub fn username(&self) -> String {
        render_username(&self.username_base, self.username_tag)
    }

    /// R2778000: the hidden rating the profile holds on `ladder`.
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
        }
    }
}

/// A new player's rating, deviation and volatility (R603), for a profile read without the All Random
/// triple (R2778000).
fn rating_start() -> f64 {
    crate::config::RATING_START
}

fn rating_deviation_start() -> f64 {
    crate::config::RATING_DEVIATION_START
}

fn rating_volatility_start() -> f64 {
    crate::config::RATING_VOLATILITY_START
}

/// R2778000: the ladder a ranked game of `mode` moves: All Random its own, the rest Constructed.
pub fn ladder_of_mode(mode: QueueMode) -> Ladder {
    match mode {
        QueueMode::Bo1 | QueueMode::Bo3 => Ladder::Constructed,
        QueueMode::Random => Ladder::Random,
    }
}

/// R1523000: one profile whose in-match flag is set, and the match it names (`profiles_seated`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SeatedProfile {
    pub profile_id: String,
    pub match_id: String,
}

/// `profiles_create`'s argument; the store gives the username, the lowest free `Player#n` (R1434).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProfileCreateInput {
    pub user_id: String,
    pub email: String,
    pub rating: f64,
    pub at: i64,
}

/// R1434, R1435: `profiles_claim_username`'s argument. `base` is `username::normalize_username`'s (NFKC)
/// form and `key` its `username_key`; `expected_tag` is the tag the preview showed, so a claim whose
/// outcome changed since is refused rather than give a tag the player was not shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsernameClaim {
    pub profile_id: String,
    pub base: String,
    pub key: String,
    pub expected_tag: Option<i64>,
    /// Epoch ms of the claim, which the cooldown runs from.
    pub at: i64,
    /// How long after a change the next is allowed (`USERNAME_CHANGE_COOLDOWN_MS`).
    pub cooldown_ms: i64,
}

/// What a claim of a username came to (R1434, R1435).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UsernameClaimOutcome {
    /// The name is the player's now, with this tag.
    Claimed { tag: Option<i64> },
    /// Nothing written: the name would carry this tag now, not the one the player was shown.
    Changed { tag: Option<i64> },
    /// Nothing written: the last change was too recent, and the next is allowed at this epoch ms.
    Cooldown { next_change_at: i64 },
}

// Invite codes (SPEC §9.4: codes stored hashed; §9.8: per-IP-hash limits)

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct InviteCode {
    pub id: String,
    pub code_hash: String,
    pub max_uses: i64,
    pub uses: i64,
    pub revoked: bool,
    /// Epoch ms, or null for "never expires".
    pub expires_at: Option<i64>,
    pub created_at: i64,
}

store_union! {
    pub enum CodeAttemptResult {
        Ok = "ok",
        Rejected = "rejected",
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CodeAttempt {
    pub profile_id: Option<String>,
    pub ip_hash: String,
    pub result: CodeAttemptResult,
    /// A coarse reason for operators; never returned to the client (§9.4).
    pub reason: String,
    pub at: i64,
}

/// §9.8's invite-cluster watch: one IP hash's attempts in a window. `ip_hash` is the stored (peppered)
/// hash in full; only `jackioh-server invite-clusters` shortens it, and no client sees it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct InviteCluster {
    pub ip_hash: String,
    /// Distinct profiles that tried from this hash; attempts with no profile are not counted.
    pub accounts: i64,
    /// Every attempt from this hash, by anyone, however it ended.
    pub attempts: i64,
}

store_union! {
    /// Exactly the strings `app.redeem_invite_code(uuid, text, text)` returns (migration 0001 §6).
    /// `not_pending` covers no such profile, banned and already active: `codes.rs` tells them apart first
    /// (R145), so here it is a race, answered as a conflict (R170). `email_unverified` is the database's
    /// second opinion (R159); `circuit_open` the operator's pause, `app.settings.redemption_enabled` off
    /// (R4131000). Missing, revoked, expired and exhausted codes all answer `invalid_code` (§9.4).
    pub enum RedeemResult {
        Ok = "ok",
        NotPending = "not_pending",
        EmailUnverified = "email_unverified",
        RateLimitedProfile = "rate_limited_profile",
        RateLimitedIp = "rate_limited_ip",
        CircuitOpen = "circuit_open",
        InvalidCode = "invalid_code",
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RedeemInviteCodeInput {
    pub profile_id: String,
    /// The keyed hash of the normalized code (`api::crypto`'s); the store never sees plaintext. `None`
    /// when the string could never be a code (R104), passed down, not refused, because §9.4 logs the
    /// attempt (step 4) before the lookup (step 5), so it still costs a `code_attempts` row. Both stores
    /// answer `invalid_code` for it.
    pub code_hash: Option<String>,
    pub ip_hash: String,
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
    /// The signed change this grant applied, not a total (`collection_grants.delta`, `<> 0`). Not
    /// `quantity`: `CollectionEntry.quantity` is a total, and reading the ledger as totals doubles grants.
    pub delta: i64,
    /// A closed set in the schema: pack, craft, reward, refund, admin, launch, and dev (migration 0046,
    /// R1300000), written only with `dev` set.
    pub reason: String,
    /// §14.10: a row a dev tool wrote for a dev account itself (migration 0045's
    /// `collection_grants.dev`). Written only when true; absent reads as false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub dev: bool,
    pub at: i64,
}

// Saved decks and trios (SPEC §9.4, R250–R256): up to `MAX_SAVED_DECKS` named decks and `MAX_SAVED_TRIOS`
// trios of them. Both are drafts (R250, R252): a save checks structure only; queueing judges legality (R253).

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SavedDeck {
    /// A UUID the client mints (R256), so a save is an idempotent upsert that can be retried.
    pub id: String,
    pub profile_id: String,
    /// 1..`DECK_NAME_MAX_LENGTH` characters, stored as `normalize_name` leaves it (R250).
    pub name: String,
    /// Catalog ids in the order the player put them in; at most `DECK_SIZE` (R250 D2).
    pub cards: Vec<String>,
    /// R641: the deck's hero portrait, or `null` — the default, `vanilla` (D5).
    pub portrait: Option<String>,
    /// R1297000: the deck's playmat, a `table` cosmetics id, or absent (the account's choice, then the
    /// kind's default). Cosmetic only, never in `PlayerView`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub table_cosmetic: Option<String>,
    /// R1297000: the deck's ambient backdrop, a `field` id, or absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field_cosmetic: Option<String>,
    /// R1297000: the deck's card back, a `cardBack` id, or absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_back_cosmetic: Option<String>,
    /// The catalog version at the last save; informational, as the queue re-validates (R253).
    pub catalog_version: String,
    pub created_at: i64,
    pub updated_at: i64,
}

/// A match id and its portrait pair, `None` when the match carries none (`matches_portraits`).
pub type MatchPortraits = (String, Option<(PortraitId, PortraitId)>);

/// A trio's three slots, in order. `None` is an empty slot, which a saved trio may have (R252).
pub type TrioSlots = (Option<String>, Option<String>, Option<String>);

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SavedTrio {
    /// A UUID the client mints (R256).
    pub id: String,
    pub profile_id: String,
    pub name: String,
    pub deck_ids: TrioSlots,
    pub created_at: i64,
    pub updated_at: i64,
}

store_union! {
    /// What an upsert did: `created` / `updated` wrote the row; `limit`: creating would pass the cap
    /// (`MAX_SAVED_DECKS` or `MAX_SAVED_TRIOS`); `not_owner`: the id is another profile's, answered as a
    /// missing id so an id reveals nothing about anyone else. The last two write nothing.
    pub enum UpsertOutcome {
        Created = "created",
        Updated = "updated",
        Limit = "limit",
        NotOwner = "not_owner",
    }
}

store_union! {
    /// `UpsertOutcome`, and `unknown_deck` when a slot names no deck of this profile's.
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

/// R2100000: one earlier version of a saved deck (migration 0066): one save's name and cards, and when;
/// not its portrait or cosmetics.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DeckVersion {
    /// A UUID the server mints.
    pub id: String,
    pub deck_id: String,
    pub profile_id: String,
    pub name: String,
    pub cards: Vec<String>,
    /// Epoch ms of the save, or of the last save of the burst it replaced.
    pub saved_at: i64,
}

store_union! {
    /// R2100000: what keeping a save's version did: `added`, a new newest version (the oldest past the cap
    /// dropped); `merged`, the save fell in the newest's window, which now holds it; `unchanged`, the newest
    /// already holds this name and these cards; `missing`, no such deck. The last two write nothing.
    pub enum DeckVersionOutcome {
        Added = "added",
        Merged = "merged",
        Unchanged = "unchanged",
        Missing = "missing",
    }
}

/// R2100000: what keeping `save` does, given the newest version. A `None` `debounce_ms` (a restore) never
/// merges, so the replaced version stays.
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

// Queue modes (SPEC §9.5, R257) and what a ticket or a room freezes.

store_union! {
    /// R257: a ticket pairs only with a ticket of the same mode.
    pub enum QueueMode {
        Bo1 = "bo1",
        Bo3 = "bo3",
        Random = "random",
    }
}

/// One value per mode, every mode present (as `PerPlayer` is one per seat).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
pub struct PerMode<T> {
    pub bo1: T,
    pub bo3: T,
    pub random: T,
}

impl<T> Index<QueueMode> for PerMode<T> {
    type Output = T;

    fn index(&self, mode: QueueMode) -> &T {
        match mode {
            QueueMode::Bo1 => &self.bo1,
            QueueMode::Bo3 => &self.bo3,
            QueueMode::Random => &self.random,
        }
    }
}

impl<T> IndexMut<QueueMode> for PerMode<T> {
    fn index_mut(&mut self, mode: QueueMode) -> &mut T {
        match mode {
            QueueMode::Bo1 => &mut self.bo1,
            QueueMode::Bo3 => &mut self.bo3,
            QueueMode::Random => &mut self.random,
        }
    }
}

/// A deck and a trio as a match or a series freezes them (R259, R642, R1834002), in `jackioh-shared` for
/// the series rules.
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
    /// Seat order: index 0 is p1, index 1 is p2.
    pub players: (String, String),
    /// The decks frozen into the tickets or the room (§9.4, §9.5).
    pub decks: (Vec<String>, Vec<String>),
    pub catalog_version: String,
    /// R604: a match the queue paired (or a game of a series it paired) is ranked, a room challenge not;
    /// only a ranked game moves a rating or rank. A false flag reads back absent (`matches.ranked`,
    /// migration 0022).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ranked: Option<bool>,
    /// R672: the mode of a rematch or a bot-vs-bot match (R1555000) (migration 0023); absent elsewhere,
    /// where `matches_mode_of` derives it from tickets, room or series.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<QueueMode>,
    /// R672: a double-or-nothing rematch's stakes (migration 0023): absent reads as 1; only 2 is written,
    /// only on a ranked rematch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stake: Option<i64>,
    pub status: MatchStatus,
    pub created_at: i64,
    pub finished_at: Option<i64>,
    /// Deadlines the clients render (§9.5: the grace countdown is stored on the match).
    pub clocks: MatchClocks,
    /// R417: each seat's last board at the start (seat order), a `create_game` input frozen on the row so a
    /// rebuilt actor folds the same game. Absent when both are empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_boards: Option<(Vec<LastBoardEntry>, Vec<LastBoardEntry>)>,
    /// R678: two other players' last server boards a Glitch may put on the field (seat order), sampled at
    /// creation and frozen like `last_boards`. Absent when no other player had a board.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub glitch_boards: Option<(Vec<LastBoardEntry>, Vec<LastBoardEntry>)>,
    /// R642: the hero portraits dealt to the seats, seat order. Cosmetic only: sent in the `portraits`
    /// frame, never in `PlayerView`. Absent before portraits existed, reading as `vanilla`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub portraits: Option<(PortraitId, PortraitId)>,
    /// R1834002: the seats' loadouts frozen at the start, seat order (`matches.loadouts`, migration 0061).
    /// Cosmetic only: sent in the `loadouts` and `cardLoadouts` frames and replay pages, never in
    /// `PlayerView`, the log, a replay hash or a game record. Absent before them: `Loadout::defaults`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loadouts: Option<(Loadout, Loadout)>,
    /// R768: `hash_state` of the final state, written with the result (`matches_record_final_hash`,
    /// migration 0035), never by `matches_create`. Absent before it, on a reaped match (R112) and a live one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub final_hash: Option<String>,
    /// R3049000: the win-rate snapshot handed to the match at its start (`GameState.winRates`), a
    /// `create_game` input frozen on the row (`matches.win_rates`, migration 0085) so every rebuild and
    /// replay folds the same picks. Absent before it: such a match folds its version's table (R1266000).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub win_rates: Option<WinRateTable>,
}

store_union! {
    /// R768: where a match stands, whatever its status: `open` while a claimed room or queue pair holds its
    /// id and no actor plays it, `live` while one does, `over` once ended.
    pub enum MatchPhase {
        Open = "open",
        Live = "live",
        Over = "over",
    }
}

/// R768: a match's phase and who is seated, an `open` one included (`matches_get` reads only live and
/// finished ones).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MatchSeats {
    pub phase: MatchPhase,
    /// The profiles seated so far, seat order, without unfilled or deleted seats.
    pub players: Vec<String>,
}

/// R768: a finished match with a result as its replay reads it: the row, the result and its log's length
/// (none once purged).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ReplayRow {
    #[serde(rename = "match")]
    pub row: MatchRow,
    pub result: ResultRow,
    pub actions: i64,
}

/// R768: one row of the replays list (`GET /api/replays`) and the recently played list (`GET
/// /api/friends/recent`), read in one query: seats, catalog version, ranked flag, portraits, result, log
/// length and `matches_mode_of`'s answer. Without the decks, boards, loadouts and win rates a fold reads:
/// a list opens no replay, and `replays_get` reads the opened one whole.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ReplayListRow {
    pub id: String,
    /// Seat order, as `MatchRow.players` reads them: a deleted seat is the empty id.
    pub players: (String, String),
    pub catalog_version: String,
    /// As `MatchRow.ranked`: a false flag reads as an absent one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ranked: Option<bool>,
    /// As `MatchRow.portraits`: absent on a match from before portraits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub portraits: Option<(PortraitId, PortraitId)>,
    pub result: ResultRow,
    pub actions: i64,
    pub mode: Option<QueueMode>,
}

impl ReplayListRow {
    /// The list's row of a whole replay and its mode, as both stores read it.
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
        }
    }
}

// The deadlines both clients render and `matches.clocks` stores, the match host clock's.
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

/// A live match's checkpoint (`public.match_checkpoints`, migration 0042): its actor's state after log row
/// `seq`, which a rebuild resumes from if it passes `actor::checkpoint`'s checks. `body` is the serialized
/// `CheckpointBody`, `body_hash` its FNV-1a.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MatchCheckpointRow {
    pub match_id: String,
    /// The log row the checkpoint follows, and its nonce.
    pub seq: i64,
    pub nonce: String,
    pub catalog_version: String,
    /// The build's rules fingerprint (`actor::checkpoint::RULES_FINGERPRINT`).
    pub rules: String,
    /// `config::MATCH_CHECKPOINT_VERSION` as it was written.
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
    /// R264: the room's mode. A joiner plays it or is refused with it.
    pub mode: QueueMode,
    /// The host's frozen Best-of-1 deck; `[]` in the other two modes.
    pub host_deck: Vec<String>,
    /// R642: the host deck's portrait, frozen with it.
    #[serde(default, skip_serializing_if = "Option::is_none", with = "absent_or_null")]
    pub host_portrait: Option<Option<String>>,
    /// R1834002: the host deck's slots, frozen with it (`matches.room_deck_cosmetics`); absent for none
    /// and in other modes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host_deck_slots: Option<DeckSlots>,
    /// The host's frozen trio in a Conquest room; null otherwise.
    pub host_trio: Option<FrozenTrio>,
    /// R1372, R924000: an All Random host's "More cards from" pick for their dealt deck
    /// (`matches.room_lean_set`, migrations 0027 and 0036); none in other modes.
    #[serde(rename = "hostLeanSet", default, skip_serializing_if = "Option::is_none")]
    pub host_lean: Option<LeanPick>,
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
    /// R257: pairs only with a ticket of the same mode.
    pub mode: QueueMode,
    /// §9.4, §9.5: the Best-of-1 deck frozen into the ticket, which a later edit cannot change; `[]` for
    /// Conquest and All Random.
    pub deck: Vec<String>,
    /// R642: the Bo1 deck's portrait, frozen with it (R641's `null` — `vanilla` — otherwise).
    #[serde(default, skip_serializing_if = "Option::is_none", with = "absent_or_null")]
    pub portrait: Option<Option<String>>,
    /// R1834002: the Bo1 deck's slots, frozen with it (`tickets.deck_cosmetics`); absent for none and in
    /// other modes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deck_slots: Option<DeckSlots>,
    /// R259: a Conquest ticket's frozen trio; null in the other two modes.
    pub trio: Option<FrozenTrio>,
    /// R1372, R924000: an All Random ticket's "More cards from" pick for its dealt deck (`tickets.lean_set`,
    /// migrations 0027 and 0036); none in other modes.
    #[serde(rename = "leanSet", default, skip_serializing_if = "Option::is_none")]
    pub lean: Option<LeanPick>,
    pub catalog_version: String,
    pub enqueued_at: i64,
    pub status: TicketStatus,
    pub match_id: Option<String>,
}

/// R640002: how long one claimed ticket waited, from its enqueue to its claim, in ms.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TicketWait {
    pub mode: QueueMode,
    pub waited_ms: i64,
}

// Results

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ResultRow {
    pub match_id: String,
    /// Seat order, matching `MatchRow.players`.
    pub players: (String, String),
    /// null for a draw (R79: the ceiling and an accepted draw are draws).
    pub winner_profile_id: Option<String>,
    pub reason: GameOverReason,
    pub turns: i64,
    pub ended_at: i64,
    pub rating_before: (f64, f64),
    pub rating_after: (f64, f64),
}

/// A profile's finished-match record from `results`. A draw is a row with no winner (the ceiling, a mutual
/// hero death, an accepted draw, §9.5), so wins + losses + draws is every finished match.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct ProfileRecord {
    pub wins: i64,
    pub losses: i64,
    pub draws: i64,
}

// Game records for the card statistics (SPEC §9.11, R376–R378). Server-only (migration 0014).

/// R377, R378: which records a read returns. Pilots are per seat, so `card_stats` applies those.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GameRecordQuery {
    pub source: SourceFilter,
    /// One match type, or null for every mode.
    pub mode: Option<GameMode>,
    /// One patch, or null for every patch.
    pub patch: Option<String>,
}

/// R1044000: which totals a read returns: a `GameRecordQuery`'s sources, mode and patch and, with
/// `drills`, each card's turn and co-played counts, which only the current patch's drill-down reads.
/// R5366000: Postgres reads `card_tallies` alone without them, and `card_totals` too with them. R5368000:
/// a read of every patch that files each play version under its first or merges every patch
/// (`CardRows::reads_rollups`) also reads `card_rollups`, each play version's rows with drills; any other
/// read takes `card_thin_tallies`, each rolled version's breakdowns alone (`thin_stats`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StatsTotalsQuery {
    pub source: SourceFilter,
    /// One match type, or null for every mode.
    pub mode: Option<GameMode>,
    /// One patch, or null for every patch.
    pub patch: Option<String>,
    pub drills: bool,
    /// R4965000: which card totals the read keeps, and under which patch; records and game totals (one row
    /// per key, none per card) are read whole.
    #[serde(default)]
    pub cards: CardRows,
}

/// R4965000: which card totals a read keeps, and the patch each is kept under.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub enum CardRows {
    /// Every card total, under its own patch.
    #[default]
    All,
    /// No card total: the records and game totals alone.
    None,
    /// Every card total under `MERGED_PATCH`: a read summing every patch alike (R1583000's play rates)
    /// holds one total per card and key.
    Merged,
    /// As `CardFiling::file` files them: the kept snapshot's (R3067000) and a dev account's older patch's.
    Filed(CardFiling),
}

/// R4965000: the patch `CardRows::Merged` keeps every card total under, which no version is.
pub const MERGED_PATCH: &str = "*";

impl CardRows {
    /// The patch a total of `card` filed under `patch` is kept under, or `None` when the read drops it.
    pub fn file<'a>(&'a self, patch: &'a str, card: &str) -> Option<&'a str> {
        match self {
            CardRows::All => Some(patch),
            CardRows::None => None,
            CardRows::Merged => Some(MERGED_PATCH),
            CardRows::Filed(filing) => filing.file(patch, card),
        }
    }

    /// SPEC §11 R5174000: the patches whose card totals the read keeps, if a list (none for no card total, a
    /// filing's `CardFiling::patches`); `None` reads every patch's rows. Postgres reads the listed ones by key.
    pub fn patches(&self) -> Option<Vec<String>> {
        match self {
            CardRows::All | CardRows::Merged => None,
            CardRows::None => Some(Vec::new()),
            CardRows::Filed(filing) => filing.patches(),
        }
    }

    /// SPEC §11 R5368000: whether a read of `patch` (`None`: every patch) takes the rolled-up versions from
    /// `card_rollups`, each play version whole under its first: only a read of every patch that files them
    /// so, `Merged`'s and a filing's that folds play versions (`patches` is `None`). Other card-total reads
    /// take each rolled version's breakdowns from `card_thin_tallies` under its own patch, as `All` never
    /// files a rolled play version's later versions under its first.
    pub fn reads_rollups(&self, patch: Option<&str>) -> bool {
        patch.is_none()
            && match self {
                CardRows::Merged => true,
                CardRows::Filed(filing) => filing.patches().is_none(),
                CardRows::All | CardRows::None => false,
            }
    }
}

/// R4965000: the card totals a read keeps by their filed version: a run kept as filed, and before it each
/// card's play versions (R4675000) folded into one total under the play version's first version, so the
/// play versions' table (R4675001) sums what it summed. Every other total is dropped.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct CardFiling {
    /// Every shipped version, in `patches.json`'s order.
    pub versions: IndexSet<String>,
    /// The first and the last of `versions`, by place, whose totals are kept as filed.
    pub kept_from: usize,
    pub kept_to: usize,
    /// Versions `versions` lacks whose totals are kept too: the build's own, when it is none of them.
    pub also_kept: Vec<String>,
    /// Each card's play versions beginning before `kept_from`, as their first and last versions' places.
    pub folded: IndexMap<String, Vec<(usize, usize)>>,
}

impl CardFiling {
    /// Where a total of `card` filed under `patch` is kept: its own in the run, its play version's first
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

    /// SPEC §11 R5174000: every patch `file` keeps a total of, when it folds no play version (the run and
    /// `also_kept`); `None` while it folds any, as a folded total may come from any earlier patch.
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

/// R4965000: `totals`' card totals as `rows` files them, two under one patch summed. The fake's read;
/// Postgres files each row as it arrives, holding no dropped row.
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

/// R4965000: `total` of `card` added into `cards`, beside any total of it already there.
pub fn add_card_total(cards: &mut IndexMap<String, CardTotal>, card: String, total: CardTotal) {
    match cards.get_mut(&card) {
        Some(held) => held.add(&total),
        None => {
            cards.insert(card, total);
        }
    }
}

/// SPEC §11 R5368000: whether `version`'s card totals may be rolled up under `filing` (the kept snapshot's,
/// `api::stats::snapshot_filing`): only a shipped version before its kept run. Any other is an error, so
/// no store deletes a row a reader still reads per version.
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

/// SPEC §11 R5368000: what `card_thin_tallies` keeps of a card's tallies, its fourteen breakdowns: `stats`
/// without the swing tallies (R4552001, R4552002) and choices (R4672003, R4707001), only in `card_rollups`.
pub fn thin_stats(stats: &CardStats) -> CardStats {
    CardStats {
        swing: Sparse::default(),
        created_swing: Sparse::default(),
        choices: Sparse::default(),
        ..stats.clone()
    }
}

/// R1715000: what a fold of the records written before the totals did: how many it folded, and in id
/// order each it set aside as unreadable (marked folded, detail emptied, in no total).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FoldedRecords {
    pub folded: usize,
    pub unreadable: Vec<UnreadableGameRecord>,
}

/// R1715000: a record the fold set aside: its id, and why its detail did not read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnreadableGameRecord {
    pub id: String,
    pub message: String,
}

/// R1976000: what `game_record_batch_fold` did with a claimed file: records folded into totals, and left out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BatchFolded {
    pub folded: usize,
    pub left_out: usize,
}

/// R5364000 (migration 0105's `public.stats_answers`): one kept public answer of the card statistics: its
/// route and query (`key`), the totals' generation read before building it, the builder's catalog version
/// and build, when (epoch ms), and the bytes sent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatsAnswerRow {
    pub key: String,
    pub generation: i64,
    pub catalog_version: String,
    pub build: Option<String>,
    pub built_at: i64,
    pub body: Vec<u8>,
}

// The Conquest series (SPEC §9.5, R330–R338, R262–R264), one row per series so it survives a restart. Its
// types and transitions are `jackioh_shared::series`'s; `series_update` writes each next row.

pub use jackioh_shared::series::{SeriesEnd, SeriesGame, SeriesRow, SeriesSeat, SeriesSide, SeriesStatus};
// A ladder bot's decks and a new bot: `jackioh-shared`'s, which the pool's pure decisions draw.
pub use jackioh_shared::bots::pool::{BotDeck, NewBot};

// The ranked ladder (SPEC §9.12, R603–R612): seasons, players' season rows, bots' ratings and every rated
// game's record. The rules are `ranked/*`, pure; `api/ranked.rs` uses this port.

/// R609: a season and the patch that opened it, and a player's season row with their hidden rating (what
/// percentiles and Jlorious read): `jackioh-shared`'s, which decides over them.
pub use jackioh_shared::ranked::board::SeasonStanding;
pub use jackioh_shared::ranked::season::Season;

/// R610: an AI bot's own Glicko-2 rating. Its ladder rank is a season row like a person's, read
/// against people's ratings and never in Jlorious (R640000).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BotRating {
    pub bot_id: String,
    /// R2778000: the ladder the rating is on; a bot holds one per ladder (migration 0076).
    #[serde(default)]
    pub format: Ladder,
    pub glicko: Glicko,
    pub games: i64,
    pub updated_at: i64,
    /// R1560000: the AI generation (`crates/ai/generation.json`) the bot was last rated on; `None` if not
    /// rated since (migration 0052).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ai_generation: Option<i64>,
}

/// R1453, R1454, R1452: a ladder bot as the queue, the actor and the pool read it: its `bots` row (migration
/// 0032), its profile's `created_at` and `current_match_id`, and its R610 rating. Server-only.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BotRow {
    /// The bot's profile, which is also its R610 bot id.
    pub profile_id: String,
    /// Its index in `BOT_STRENGTHS`.
    pub strength: usize,
    /// Its think times' multiplier (R1452).
    pub speed: f64,
    pub persona: PersonaName,
    /// Its schedule (R1454): on from this hour of the day (UTC) for `active_hours` hours.
    pub active_from_hour: i32,
    pub active_hours: i32,
    /// Its Best-of-1 decks; empty until the pool deals them.
    pub decks: Vec<BotDeck>,
    /// The catalog version its decks were dealt for, or none before they were.
    pub decks_catalog_version: Option<String>,
    /// R641000: its Conquest trio (three decks sharing no card, R253); none until the pool deals it.
    #[serde(default)]
    pub trio: Option<FrozenTrio>,
    /// R641000: the catalog version its trio was dealt for, or none before it was.
    #[serde(default)]
    pub trio_catalog_version: Option<String>,
    /// Epoch ms: when its account reads as made.
    pub created_at: i64,
    /// Epoch ms it was retired (R1454), or none while it is in the pool.
    pub retired_at: Option<i64>,
    /// Its R610 rating (`bot_ratings`) on the Constructed ladder, `RATING_START` before it has a row.
    pub rating: f64,
    /// R2778000: its rating on the All Random ladder, likewise.
    #[serde(default = "rating_start")]
    pub random_rating: f64,
    /// The match it is in, as for a profile (§9.5).
    pub in_match_id: Option<String>,
    /// R1555000: whether it grinds now (migration 0053), set and cleared by the pool's refresh.
    #[serde(default)]
    pub grinding: bool,
    /// R1555000: the rated games it has won since it started grinding or last stepped up.
    #[serde(default)]
    pub grind_wins: i32,
    /// R1834005: its wardrobe and the picks it wears (`bots.cosmetics`, migration 0061), drawn by
    /// the pool; none before the first draw. Never in the ledger or `GET /api/cosmetics`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cosmetics: Option<BotCosmetics>,
}

/// R1555000: what the kickoff reads of a bot before loading any (no decks, trio or cosmetics). Server-only.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BotState {
    /// The bot's profile, which is also its R610 bot id.
    pub profile_id: String,
    /// The match it is in, as for a profile (§9.5).
    pub in_match_id: Option<String>,
    /// Whether it grinds now (migration 0053).
    pub grinding: bool,
    /// Epoch ms it was retired (R1454), or none while it is in the pool.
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

/// R1834006: one person's seat of a match as `cosmetics-fit` reads it: the frozen loadout, the deck played,
/// the match's start and the account's creation (epoch ms). Never a bot's.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LoadoutSample {
    pub profile_id: String,
    pub account_created_at: i64,
    pub match_created_at: i64,
    pub deck: Vec<String>,
    pub loadout: Loadout,
}

/// R611: one side of a rated game, as recorded.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RatedSide {
    /// The player, or null for a bot (and for a player whose account was deleted since).
    pub profile_id: Option<String>,
    pub bot_id: Option<String>,
    pub pilot: Pilot,
    pub before: Glicko,
    pub after: Glicko,
    /// The visible rank before and after; null for a bot, which has none.
    pub rank_before: Option<VisibleRank>,
    pub rank_after: Option<VisibleRank>,
}

store_union! {
    /// `RatedGameRow.kind`: a ranked match, or a ranked series rated once as a whole (R262).
    pub enum RatedGameKind {
        Match = "match",
        Series = "series",
    }
}

/// How a rated game ended: the match's reason, or the series' (R334): `jackioh-shared`'s.
pub use jackioh_shared::ranked::game::RatedReason;

/// R611: the record of one rated game: a ranked match, or a ranked series rated once as a whole (R262).
/// Kept for good (account deletion empties a side's `profile_id`, as for `results`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RatedGameRow {
    pub id: String,
    pub kind: RatedGameKind,
    /// R2778000: the ladder the game moved (migration 0076; a row from before it, Constructed).
    #[serde(default)]
    pub format: Ladder,
    pub season_id: String,
    /// The game's version, the newest patch (R375), and the catalog version it was played on.
    pub patch_version: String,
    pub catalog_version: String,
    pub sides: (RatedSide, RatedSide),
    /// The index of the side that won, or null for a draw.
    pub winner_side: Option<usize>,
    pub reason: RatedReason,
    pub ended_at: i64,
}

// Tutorial progress on the account (SPEC §9.10, R320): the account's half, which only grows; the client
// merges it with the device's (R294, R321).

/// R320, R322: the player's newest explicit choice to hide or show the lesson path, and when (epoch ms,
/// the choosing device's clock, never later than the server's on arrival).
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
    /// Completed lesson ids, each once, in code-point order. Ids the client does not know are kept.
    pub completed: Vec<String>,
    /// Null until the player first hides or shows the path.
    pub hidden_choice: Option<TutorialHiddenChoice>,
}

/// What one write proposes: the device's progress, merged into the account's (R320).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TutorialMergeInput {
    pub profile_id: String,
    /// Already checked by the handler: lesson-id slugs, each once.
    pub completed: Vec<String>,
    pub hidden_choice: Option<TutorialHiddenChoice>,
    /// The server's clock on arrival, which Postgres stamps as `updated_at` (and a new row's `created_at`)
    /// for operators; never read back.
    pub at: i64,
}

/// `merged` with the row as it now stands, or `limit` (nothing written) when the union would pass the cap,
/// which only ids no lesson has can reach.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum TutorialMergeOutcome {
    Merged { progress: TutorialProgressRow },
    Limit,
}

// Player settings on the account (SPEC §9.1, R633, R634): the account's half, merged by the client with the
// device's; a group is replaced only by a newer one.

/// One setting's value. The server keeps flat booleans, numbers and short texts without knowing them; a
/// number stays the JSON it arrived as (`1`, never `1.0`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(untagged)]
pub enum PlayerSettingValue {
    Bool(bool),
    Number(serde_json::Number),
    Text(String),
}

/// R633: one group of settings (gameplay switches, audio volumes, effects, card display) and when it last
/// changed on the writing device (epoch ms, its clock, never later than the server's on arrival).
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
    /// Group id to group. A group the client no longer has is kept and ignored by it.
    pub groups: IndexMap<String, PlayerSettingsGroup>,
}

/// What one write proposes: the groups a device has changed, merged into the account's (R634).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlayerSettingsMergeInput {
    pub profile_id: String,
    /// Already checked by the handler: group ids, each a flat object of values.
    pub groups: IndexMap<String, PlayerSettingsGroup>,
    /// As `TutorialMergeInput.at`: the server's clock, stamped for operators and never read back.
    pub at: i64,
}

/// The caller's caps on the result (`PLAYER_SETTINGS_GROUPS_MAX`, `PLAYER_SETTINGS_BYTES_MAX`).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PlayerSettingsLimits {
    pub max_groups: i64,
    pub max_bytes: i64,
}

/// `merged` with the row as it now stands, or `limit` (nothing written) when the result would pass a cap,
/// which only groups no client has can reach.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum PlayerSettingsMergeOutcome {
    Merged { settings: PlayerSettingsRow },
    Limit,
}

// Last boards (R417, R565, R678)

store_union! {
    /// R417: "your last game" is your last finished game of the same kind: `server` a match's,
    /// `practice` a paid practice game's (R1303003).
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
    /// R757001: how an account came to agree to a version of the terms.
    pub enum TermsSource {
        /// While setting up the account: the sign-up box, or the consent screen of a pending one.
        Signup = "signup",
        /// Again, after the terms changed.
        Reaccept = "reaccept",
        /// Migration 0034's row for an account that existed before the box did.
        Baseline = "baseline",
    }
}

/// One version of the terms an account agreed to (`public.terms_acceptances`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TermsAcceptanceRow {
    pub version: String,
    pub source: TermsSource,
    pub accepted_at: i64,
}

/// What an account has agreed to: its age check (R757000) and every version of the terms
/// (R757001), oldest first. Never a birth date: none is stored.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ConsentRow {
    pub profile_id: String,
    /// When the age check passed, or `None` when the account never answered it.
    pub age_checked_at: Option<i64>,
    pub age_min: Option<i32>,
    pub terms: Vec<TermsAcceptanceRow>,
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
    /// The username as shown (R1436), joined from `profiles` so a rename shows at once, rewriting no row.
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

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct PlayerStatsListOptions {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub search: Option<String>,
    pub limit: i64,
    pub offset: i64,
}

// The retention purge

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RetentionPurgeInput {
    pub code_attempts_before: i64,
    pub match_actions_ended_before: i64,
    /// R1442: the play telemetry of every match that ended before this goes.
    pub play_telemetry_ended_before: i64,
    /// R1044001: the detail of every folded game record written before this goes; its id stays.
    pub game_records_recorded_before: i64,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct RetentionPurgeResult {
    pub code_attempts: i64,
    pub match_actions: i64,
    /// R1442: the rows of the three telemetry tables, together.
    pub play_telemetry: i64,
    /// R1044001: the game records whose detail went.
    pub game_records: i64,
}

// Play telemetry (R1442, migration 0029): server-only, by match and seat, naming no profile. `seat` is the
// seat the account BEGAN in (R677), the one `MatchRow.players` names.

/// R1442: one move a seat made, and how long it took (`public.action_timings`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ActionTimingRow {
    pub match_id: String,
    pub seat: PlayerId,
    /// The move's `match_actions.seq`.
    pub seq: i64,
    pub action_kind: ActionType,
    /// How many actions the seat could have taken instead (`legal_actions` before the move).
    pub legal_count: i32,
    pub turn: i32,
    /// From the push of the view that made it the seat's move to the move, in ms.
    pub think_ms: i64,
    /// The seat's clock as the move arrived; absent when no clock was read (a backfilled row).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clock_left_ms: Option<i64>,
    pub first_in_turn: bool,
    /// The player's ladder tier as the match began; absent when none was read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rank_bucket: Option<RankTier>,
    pub pilot: Pilot,
}

/// R1442: one emote relayed before the result (`public.emote_events`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EmoteEventRow {
    pub match_id: String,
    pub seat: PlayerId,
    /// The emote's place among the match's emotes, from 0.
    pub ordinal: i32,
    pub emote_id: EmoteId,
    pub turn: i32,
    /// The last game event before the emote; absent when the match had none yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trigger_event: Option<GameEventType>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ms_since_trigger: Option<i64>,
    /// When the opponent emoted since this seat last did: how long after it this one came.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply_to_opponent_ms: Option<i64>,
    pub pilot: Pilot,
}

/// R1442: how the match ended for one seat (`public.match_signals`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MatchSignalRow {
    pub match_id: String,
    pub seat: PlayerId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conceded_turn: Option<i32>,
    /// How far behind the seat stood as it conceded: the AI's evaluation of the seat, negated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub concede_eval_deficit: Option<f64>,
    pub draw_offers: i32,
    pub draw_accepted: bool,
    pub rematch_offered: bool,
    pub rematch_accepted: bool,
    pub timeouts: i32,
    pub pilot: Pilot,
}

/// R639000: one seat's signals beside its match's end, which `timing-fit` fits concessions, draws, timeouts
/// and rematches on.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SignalOutcomeRow {
    pub signal: MatchSignalRow,
    /// Whether the account that began in the seat won (the match's seat, as the signals row's is, not the one
    /// credited after a Glitch's swap, R677); `None` without a winner.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub won: Option<bool>,
    pub reason: GameOverReason,
    /// The match's last turn, as its result holds it.
    pub turns: i64,
    /// Whether a rematch could be offered (R672): it was ranked, as every ladder bot's match is, and no
    /// Conquest series holds it.
    pub rematchable: bool,
}

/// R1442: one match's telemetry, as the actor writes it with the result.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct PlayTelemetry {
    pub action_timings: Vec<ActionTimingRow>,
    pub emote_events: Vec<EmoteEventRow>,
    pub match_signals: Vec<MatchSignalRow>,
}

// Live matches: what `queue.rs`, rooms, the series and the rematch hand `actor::registry::Registry::start`.

pub use jackioh_shared::deck::MatchSeat;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StartMatchInput {
    pub match_id: String,
    pub seed: String,
    pub catalog_version: String,
    /// R604: true when the queue paired it, for the match row.
    pub ranked: bool,
    pub seats: (MatchSeat, MatchSeat),
    /// R672: the mode of a rematch or a bot-vs-bot match (R1555000), which no ticket, room or series made,
    /// for the match row; absent elsewhere (`matches_mode_of` derives it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<QueueMode>,
    /// R672: a double-or-nothing rematch's stakes, carried onto the match row. Absent reads as 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stake: Option<i64>,
    /// R3049000: the win-rate snapshot to start with instead of the cached card stats'
    /// (`api::stats::win_rate_snapshot`); absent (every caller but a test), the cache's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub win_rates: Option<WinRateTable>,
}

// The store: Db (a pool or the fake's tables) and Tx (one transaction)

/// Postgres behind a pool, or the fake's tables behind one lock (unit tests and `E2E=1`). Clones share them.
#[derive(Clone)]
pub enum Db {
    Pg(sqlx::PgPool),
    Fake(Arc<tokio::sync::Mutex<fake::FakeData>>),
}

/// One transaction on the store. Dropped without `commit`, it rolls back.
pub enum Tx<'a> {
    Pg(pg::PgTx<'a>),
    Fake(fake::FakeTx<'a>),
}

impl Db {
    /// An empty fake store (the unit tests' and `E2E=1`'s).
    pub fn fake() -> Db {
        Db::Fake(Arc::new(tokio::sync::Mutex::new(fake::FakeData::default())))
    }

    /// Opens one transaction, the only way to a `Tx`. Postgres (`pg::begin`): `BEGIN`, switched to
    /// `service_role` with `request.jwt.claim.sub` set to `claim_sub`, the profile the call is about (`""`
    /// for nobody); one round trip for a uuid subject or none, else the subject bound after `BEGIN`. The
    /// fake: takes the tables' lock and a snapshot to restore if dropped uncommitted.
    pub async fn begin(&self, claim_sub: Option<&str>) -> Result<Tx<'_>, StoreError> {
        match self {
            Db::Pg(pool) => Ok(Tx::Pg(pg::begin(pool, claim_sub).await?)),
            Db::Fake(data) => Ok(Tx::Fake(fake::begin(data).await)),
        }
    }

    /// Lets the pool's connections go, for an exiting CLI and `app::serve_until`'s drain; a no-op on the fake.
    pub async fn close(&self) {
        if let Db::Pg(pool) = self {
            pg::close(pool).await;
        }
    }

    /// `/readyz`'s question: whether the store answers. The pool connects lazily, so this finds a database
    /// that died after boot; the fake answers once its lock is free.
    pub async fn ping(&self) -> Result<(), StoreError> {
        match self {
            Db::Pg(pool) => {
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

/// One method body: the same call on whichever store this is: Postgres's async over the open transaction
/// (`pg::PgTx`), the fake's plain functions over the locked tables.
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

    /// SPEC §9.4's redemption, whole: one transaction over `profiles`, `invite_codes` and `code_attempts`
    /// (Postgres: `app.redeem_invite_code`, migration 0001 §6). Steps 2 and 3's limits run in the database
    /// (`config.rs` has the fake's copy; `pg.rs`'s KNOWN DIVERGENCES, "redemption limits") and reject
    /// BEFORE step 4, so retrying over the limit cannot pin one's own counter; a rejection is RETURNED,
    /// never thrown, so step 4's attempt row stays. §9.4's "identical time" is R107's floor in `codes.rs`.
    pub async fn redeem(&mut self, input: &RedeemInviteCodeInput) -> StoreResult<RedeemResult> {
        dispatch!(self, redeem(input))
    }

    /// The retention purge (`api/retention.rs`): deletes code attempts, the action log and play telemetry
    /// (R1442) of ended matches, and folded game records' detail (keeping ids, R1044001), each before its
    /// input's cutoff (epoch ms). Results, and so ratings, stay. Answers each table's count. Postgres:
    /// `app.purge_expired_rows`, the one delete `match_actions`'s append-only guard lets through.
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

    /// R1443: the profile with this key (`username::username_key` of its base) and tag, unique by R1434;
    /// a sign-in by username reads its address.
    pub async fn profiles_get_by_username(
        &mut self,
        key: &str,
        tag: Option<i64>,
    ) -> StoreResult<Option<Profile>> {
        dispatch!(self, profiles_get_by_username(key, tag))
    }

    /// A new profile, at `rating` with a new player's deviation and volatility (R603).
    pub async fn profiles_create(&mut self, input: &ProfileCreateInput) -> StoreResult<Profile> {
        dispatch!(self, profiles_create(input))
    }

    pub async fn profiles_set_status(&mut self, profile_id: &str, status: ProfileStatus) -> StoreResult<()> {
        dispatch!(self, profiles_set_status(profile_id, status))
    }

    /// R603: one profile's hidden rating after a rated game.
    pub async fn profiles_set_glicko(
        &mut self,
        profile_id: &str,
        ladder: Ladder,
        glicko: &Glicko,
    ) -> StoreResult<()> {
        dispatch!(self, profiles_set_glicko(profile_id, ladder, glicko))
    }

    /// R1434: the tag a claim of base key `key` would carry now: none while no other profile holds the
    /// bare name, else the lowest free tag from 1. Reserves nothing.
    pub async fn profiles_username_tag_for(
        &mut self,
        profile_id: &str,
        key: &str,
    ) -> StoreResult<Option<i64>> {
        dispatch!(self, profiles_username_tag_for(profile_id, key))
    }

    /// R1434, R1435: claims a username for `claim.profile_id` under a transaction lock on the key, so two
    /// simultaneous claims of one name get different tags. Refused during the cooldown (never on the first
    /// change from the default) and when the tag would not be `claim.expected_tag`. A landed claim starts
    /// the cooldown and answers the prompt.
    pub async fn profiles_claim_username(
        &mut self,
        claim: &UsernameClaim,
    ) -> StoreResult<UsernameClaimOutcome> {
        dispatch!(self, profiles_claim_username(claim))
    }

    /// R1435: answers the prompt after activation without changing the name ("Skip for now").
    pub async fn profiles_answer_username_prompt(&mut self, profile_id: &str) -> StoreResult<()> {
        dispatch!(self, profiles_answer_username_prompt(profile_id))
    }

    /// Seats the profile in `match_id`, compare-and-set (R890000): `Some` writes only while the seat is
    /// free, else answers `false`, so no queue pair, room join, rematch or series game seats a player
    /// twice: the first writer wins. `Err` only for a missing profile. `None` clears unconditionally.
    pub async fn profiles_set_in_match(
        &mut self,
        profile_id: &str,
        match_id: Option<&str>,
    ) -> StoreResult<bool> {
        dispatch!(self, profiles_set_in_match(profile_id, match_id))
    }

    /// Clears the seat only while it points at `match_id` (R890000), so neither a start-failure cleanup
    /// nor a late result (every ending clears both flags through it, §9.5) wipes a newer match's
    /// (R1896000). Always `Ok`, even when it points elsewhere or the profile is missing.
    pub async fn profiles_clear_in_match(&mut self, profile_id: &str, match_id: &str) -> StoreResult<()> {
        dispatch!(self, profiles_clear_in_match(profile_id, match_id))
    }

    /// R1523000: every profile with its in-match flag set, with its match, by profile id, for the seat
    /// ledger's boot and reconcile.
    pub async fn profiles_seated(&mut self) -> StoreResult<Vec<SeatedProfile>> {
        dispatch!(self, profiles_seated())
    }

    /// Deletes the profile and all only its own: collection and ledger, decks, trios, tutorial progress,
    /// age check and terms acceptances (R757000, R757001), tickets, unjoined rooms it opened, and its code
    /// attempts' link. Finished matches, results and series stay for the other player, the seat emptied
    /// (migration 0012), as finished co-op matches do for the teammate (migration 0051, R1497000). False
    /// for no such profile. The caller first refuses a profile in a live match, series or co-op match.
    pub async fn profiles_remove(&mut self, profile_id: &str) -> StoreResult<bool> {
        dispatch!(self, profiles_remove(profile_id))
    }

    // seats (R1523000, migration 0054): the seat ledger's epoch

    /// The fence every claiming transaction runs before writing a seat: `Err(Fenced)` unless
    /// `app.seat_epoch` still holds this process's boot `epoch`. Postgres takes the row `for share`, which
    /// blocks no claim but makes a newer process's `seats_bump_epoch` wait for this transaction.
    pub async fn seats_fence(&mut self, epoch: i64) -> StoreResult<()> {
        dispatch!(self, seats_fence(epoch))
    }

    /// Moves the epoch on by one and answers it: a booting process's first write, fencing every later
    /// claim of an older one.
    pub async fn seats_bump_epoch(&mut self) -> StoreResult<i64> {
        dispatch!(self, seats_bump_epoch())
    }

    // codes

    pub async fn codes_insert(&mut self, code: &InviteCode) -> StoreResult<()> {
        dispatch!(self, codes_insert(code))
    }

    pub async fn codes_find_by_hash(&mut self, code_hash: &str) -> StoreResult<Option<InviteCode>> {
        dispatch!(self, codes_find_by_hash(code_hash))
    }

    /// §9.4 step 6, one atomic statement: increments `uses` only while the code is unrevoked, unexpired
    /// and unexhausted, else false, so two concurrent callers cannot both win the last use. `redeem` does
    /// not call it; it stays because the fake builds step 6 from it and the contract suite drives it.
    pub async fn codes_claim(&mut self, code_id: &str, now: i64) -> StoreResult<bool> {
        dispatch!(self, codes_claim(code_id, now))
    }

    /// Sets `revoked_at` on the code carrying `code_hash`, so §9.4 step 5 rejects it as an exhausted one.
    /// True when a live row was newly revoked; false for no such row or one already revoked.
    pub async fn codes_revoke_by_hash(&mut self, code_hash: &str) -> StoreResult<bool> {
        dispatch!(self, codes_revoke_by_hash(code_hash))
    }

    /// §9.4 step 4: the attempt is logged either way. Written by `redeem`.
    pub async fn codes_log_attempt(&mut self, attempt: &CodeAttempt) -> StoreResult<()> {
        dispatch!(self, codes_log_attempt(attempt))
    }

    pub async fn codes_count_attempts_by_profile(
        &mut self,
        profile_id: &str,
        since: i64,
    ) -> StoreResult<i64> {
        dispatch!(self, codes_count_attempts_by_profile(profile_id, since))
    }

    /// When this profile's oldest attempt at or after `since` was made (epoch ms), or `None`. R192: `GET
    /// /api/codes/status` adds the window to say when §9.4 step 2's used-up tries give one back.
    pub async fn codes_oldest_attempt_at_by_profile(
        &mut self,
        profile_id: &str,
        since: i64,
    ) -> StoreResult<Option<i64>> {
        dispatch!(self, codes_oldest_attempt_at_by_profile(profile_id, since))
    }

    pub async fn codes_count_attempts_by_ip(&mut self, ip_hash: &str, since: i64) -> StoreResult<i64> {
        dispatch!(self, codes_count_attempts_by_ip(ip_hash, since))
    }

    /// §9.8: one row per IP hash with an attempt at or after `since`, by `ip_hash`: its distinct accounts
    /// and attempts. Only the operator's `invite-clusters` report reads it.
    pub async fn codes_invite_clusters(&mut self, since: i64) -> StoreResult<Vec<InviteCluster>> {
        dispatch!(self, codes_invite_clusters(since))
    }

    /// Flips the operator's redemption pause (R4131000, `app.settings.redemption_enabled`), which step 5's
    /// lookup reads and `Tx::redeem` answers `CircuitOpen` from; answers the previous value.
    pub async fn redemption_set_enabled(&mut self, enabled: bool) -> StoreResult<bool> {
        dispatch!(self, redemption_set_enabled(enabled))
    }

    // collection (§9.4: an entitlement ledger): every mutation makes both writes,
    // `collection_upsert_quantities` and `collection_append_grants`, in one transaction.

    pub async fn collection_get(&mut self, profile_id: &str) -> StoreResult<Vec<CollectionEntry>> {
        dispatch!(self, collection_get(profile_id))
    }

    /// SETS each card's quantity to the absolute value given, never adds: the caller read the total in
    /// this transaction and computed the new one (`set quantity = excluded.quantity`).
    pub async fn collection_upsert_quantities(
        &mut self,
        profile_id: &str,
        entries: &[CollectionEntry],
    ) -> StoreResult<()> {
        dispatch!(self, collection_upsert_quantities(profile_id, entries))
    }

    /// Append-only (§9.4). Each row's `delta` is the change, so the ledger sums to the total.
    pub async fn collection_append_grants(&mut self, grants: &[CollectionGrant]) -> StoreResult<()> {
        dispatch!(self, collection_append_grants(grants))
    }

    // decks

    /// A profile's decks, oldest first: `created_at`, then `id`.
    pub async fn decks_list(&mut self, profile_id: &str) -> StoreResult<Vec<SavedDeck>> {
        dispatch!(self, decks_list(profile_id))
    }

    /// One deck by id, whoever owns it; the caller checks `profile_id`.
    pub async fn decks_get(&mut self, deck_id: &str) -> StoreResult<Option<SavedDeck>> {
        dispatch!(self, decks_get(deck_id))
    }

    /// Inserts a deck with a new id, or replaces the profile's own deck's `name`, `cards`,
    /// `catalog_version` and `updated_at` (keeping `created_at`). The cap is checked under a lock on the
    /// profile, so two concurrent creates cannot both pass it (`app.upsert_deck`, migration 0007).
    pub async fn decks_upsert(&mut self, deck: &SavedDeck, max_decks: i64) -> StoreResult<UpsertOutcome> {
        dispatch!(self, decks_upsert(deck, max_decks))
    }

    /// Deletes the profile's own deck, nulling every trio slot naming it in the same statement (R252).
    /// False when the profile has no such deck.
    pub async fn decks_remove(&mut self, profile_id: &str, deck_id: &str) -> StoreResult<bool> {
        dispatch!(self, decks_remove(profile_id, deck_id))
    }

    // deck versions (R2100000, migration 0066)

    /// R2100000: the profile's own deck's versions, newest first by `saved_at` then `id`; none of another's.
    pub async fn deck_versions_list(
        &mut self,
        profile_id: &str,
        deck_id: &str,
    ) -> StoreResult<Vec<DeckVersion>> {
        dispatch!(self, deck_versions_list(profile_id, deck_id))
    }

    /// R2100000: keeps `save` as its deck's newest version by `deck_version_step`, dropping the oldest
    /// past `max_versions`. Two saves of one deck run in turn (Postgres locks the deck's row).
    pub async fn deck_versions_keep(
        &mut self,
        save: &DeckVersion,
        debounce_ms: Option<i64>,
        max_versions: i64,
    ) -> StoreResult<DeckVersionOutcome> {
        dispatch!(self, deck_versions_keep(save, debounce_ms, max_versions))
    }

    // trios

    /// A profile's trios, oldest first: `created_at`, then `id`.
    pub async fn trios_list(&mut self, profile_id: &str) -> StoreResult<Vec<SavedTrio>> {
        dispatch!(self, trios_list(profile_id))
    }

    pub async fn trios_get(&mut self, trio_id: &str) -> StoreResult<Option<SavedTrio>> {
        dispatch!(self, trios_get(trio_id))
    }

    /// As `decks_upsert`, plus `unknown_deck` when a slot names a deck not this profile's. The caller
    /// checked T1–T3 (`check_trio_draft`); a constraint also refuses a deck twice.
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

    /// The portrait pair of each asked `live` or `over` match, in one primary-key read, in no set order;
    /// unknown ids, non-uuids and `open` reservations are left out, and a match without portraits has `None`.
    pub async fn matches_portraits(&mut self, match_ids: &[String]) -> StoreResult<Vec<MatchPortraits>> {
        dispatch!(self, matches_portraits(match_ids))
    }

    /// Append-only (§9.3). Rejects a seq that already exists.
    pub async fn matches_append_actions(&mut self, rows: &[MatchActionRow]) -> StoreResult<()> {
        dispatch!(self, matches_append_actions(rows))
    }

    pub async fn matches_actions(&mut self, match_id: &str) -> StoreResult<Vec<MatchActionRow>> {
        dispatch!(self, matches_actions(match_id))
    }

    /// Whether the match's log holds any action, without reading it: false once purged and for an unknown id.
    pub async fn matches_has_actions(&mut self, match_id: &str) -> StoreResult<bool> {
        dispatch!(self, matches_has_actions(match_id))
    }

    /// Stores the checkpoint only while the match is live and its log holds `row.seq` under `row.nonce`,
    /// and only over an earlier seq's. Answers whether it was stored.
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

    /// Every `live` match but a daily game's (§9.5). No server path reads the whole set (the reaper reads
    /// `matches_past_ceiling`; a restart rebuilds a match on its first socket, R744); the store suites do.
    pub async fn matches_live(&mut self) -> StoreResult<Vec<MatchRow>> {
        dispatch!(self, matches_live())
    }

    /// The reaper's read (§9.5, R112): `matches_live`'s matches whose `clocks.ceiling_at` is at or before `now`.
    pub async fn matches_past_ceiling(&mut self, now: i64) -> StoreResult<Vec<MatchRow>> {
        dispatch!(self, matches_past_ceiling(now))
    }

    /// R257, R376: the mode a match was made in, from what made it: `bo3` for a Conquest series' game
    /// (`series_with_game`), else the room's, else its paired tickets'; `None` if none did. A rematch's
    /// row records it (R672), read first; no other row does.
    pub async fn matches_mode_of(&mut self, match_id: &str) -> StoreResult<Option<QueueMode>> {
        dispatch!(self, matches_mode_of(match_id))
    }

    /// R263: forgets a reserved match id never started: a Conquest series' first game when the series
    /// ended (forfeit, abandoned) before it. In Postgres it is an `open` row (`tickets_claim_pair`'s
    /// skeleton, or a claimed room), dropping which frees a room code (R110). A no-op for any other id;
    /// never touches a live or finished match.
    pub async fn matches_discard_open(&mut self, match_id: &str) -> StoreResult<()> {
        dispatch!(self, matches_discard_open(match_id))
    }

    /// R679: a Glitch voided this live match, so it goes as if it never existed: the row, its action log,
    /// and any in-match flag pointing at it (both players can queue again). Never touches a finished
    /// match or one with a result; a no-op for an unknown id.
    pub async fn matches_forget_voided(&mut self, match_id: &str) -> StoreResult<()> {
        dispatch!(self, matches_forget_voided(match_id))
    }

    /// R1450: the reaper's open-row sweep: deletes every never-started `open` row whose `ceiling_at` is
    /// before `before` (an expired room, claimed or not, and a queue pair's reservation claimed before
    /// then), freeing its room code (R110) and the in-match flags and ticket links naming it. Never touches
    /// a live or finished match. Answers how many went.
    pub async fn matches_reap_open(&mut self, before: i64) -> StoreResult<u64> {
        dispatch!(self, matches_reap_open(before))
    }

    /// R768: the final state's hash, written once with the result: a no-op on a match that has one and on
    /// an unknown id.
    pub async fn matches_record_final_hash(&mut self, match_id: &str, final_hash: &str) -> StoreResult<()> {
        dispatch!(self, matches_record_final_hash(match_id, final_hash))
    }

    /// R768: the match's phase and seated profiles in every status, an `open` reservation included; `None`
    /// for an id no match, room or queue pair holds.
    pub async fn matches_seats(&mut self, match_id: &str) -> StoreResult<Option<MatchSeats>> {
        dispatch!(self, matches_seats(match_id))
    }

    // replays (R768)

    /// One finished match with a result, whatever is left of its log; `None` for any other id.
    pub async fn replays_get(&mut self, match_id: &str) -> StoreResult<Option<ReplayRow>> {
        dispatch!(self, replays_get(match_id))
    }

    /// R768: the finished matches with a result and an unpurged log that `profile_id` sat in, newest ended
    /// first (the id breaks ties), `limit` from `offset`, each as `ReplayListRow` with `matches_mode_of`'s
    /// answer, in one query rather than one per row.
    pub async fn replays_list_with_modes(
        &mut self,
        profile_id: &str,
        limit: i64,
        offset: i64,
    ) -> StoreResult<Vec<ReplayListRow>> {
        dispatch!(self, replays_list_with_modes(profile_id, limit, offset))
    }

    // rooms

    /// False when the code is already taken.
    pub async fn rooms_create(&mut self, room: &Room) -> StoreResult<bool> {
        dispatch!(self, rooms_create(room))
    }

    pub async fn rooms_get(&mut self, code: &str) -> StoreResult<Option<Room>> {
        dispatch!(self, rooms_get(code))
    }

    /// Atomic single claim: sets guest and match id only while the room is unclaimed and unexpired; `None`
    /// when someone else got there first.
    pub async fn rooms_claim(
        &mut self,
        code: &str,
        guest_profile_id: &str,
        match_id: &str,
        at: i64,
    ) -> StoreResult<Option<Room>> {
        dispatch!(self, rooms_claim(code, guest_profile_id, match_id, at))
    }

    /// The host's unclaimed unexpired open rooms (R890000), the advisory half of the per-host cap; the seat
    /// compare-and-set is the guard.
    pub async fn rooms_count_open_by_host(&mut self, host_profile_id: &str, at: i64) -> StoreResult<i64> {
        dispatch!(self, rooms_count_open_by_host(host_profile_id, at))
    }

    /// R1075000: the rooms `rooms_count_open_by_host` counts (at most `MAX_OPEN_ROOMS_PER_HOST`), newest
    /// first (`created_at`, then the code).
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

    pub async fn tickets_list_open(&mut self) -> StoreResult<Vec<Ticket>> {
        dispatch!(self, tickets_list_open())
    }

    pub async fn tickets_count_open(&mut self) -> StoreResult<i64> {
        dispatch!(self, tickets_count_open())
    }

    /// R640002: the wait of every ticket claimed at or after `since` (epoch ms), by a person or a bot,
    /// oldest claim first, ties by ticket id.
    pub async fn tickets_recent_waits(&mut self, since: i64) -> StoreResult<Vec<TicketWait>> {
        dispatch!(self, tickets_recent_waits(since))
    }

    /// §9.5: "both tickets are claimed in one atomic statement". False unless both were still open, so two
    /// concurrent matchers cannot pair one ticket twice.
    pub async fn tickets_claim_pair(
        &mut self,
        a_id: &str,
        b_id: &str,
        match_id: &str,
        at: i64,
    ) -> StoreResult<bool> {
        dispatch!(self, tickets_claim_pair(a_id, b_id, match_id, at))
    }

    pub async fn tickets_cancel(&mut self, ticket_id: &str, at: i64) -> StoreResult<()> {
        dispatch!(self, tickets_cancel(ticket_id, at))
    }

    /// R4446000: deletes every cancelled ticket enqueued before `cutoff` (epoch ms), a deck copy nothing
    /// reads again, answering how many. Queued and claimed ones stay: `matches_mode_of` reads a match's
    /// mode from its claimed tickets.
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

    /// Every finished match this profile played, as wins/losses/draws.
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

    /// Compare-and-set: writes `next` only when the stored `version` is `next.version - 1`; false when
    /// another writer got there first, and the caller re-reads and re-applies.
    pub async fn series_update(&mut self, next: &SeriesRow) -> StoreResult<bool> {
        dispatch!(self, series_update(next))
    }

    /// The series whose game in play is this match (`status = 'playing'`, `next_match_id`), or `None`.
    pub async fn series_by_match(&mut self, match_id: &str) -> StoreResult<Option<SeriesRow>> {
        dispatch!(self, series_by_match(match_id))
    }

    /// The series one of whose `games` is or was this match, in any status, or `None`; the board's series
    /// banner reads it after a game ends.
    pub async fn series_with_game(&mut self, match_id: &str) -> StoreResult<Option<SeriesRow>> {
        dispatch!(self, series_with_game(match_id))
    }

    /// The profile's series that is not over, or `None`. A profile is in at most one.
    pub async fn series_active_for(&mut self, profile_id: &str) -> StoreResult<Option<SeriesRow>> {
        dispatch!(self, series_active_for(profile_id))
    }

    /// Every series that is not over: the sweeper's input (R263).
    pub async fn series_active(&mut self) -> StoreResult<Vec<SeriesRow>> {
        dispatch!(self, series_active())
    }

    // ranked

    /// Serializes season opens: `open_season_in_tx` takes it before reading `ranked_seasons()`, so two
    /// racing opens, even under different season ids, run in turn and the second sees the first's row
    /// (never soft-resetting off an older snapshot). Released at the transaction's end; a no-op where one
    /// process owns the store.
    pub async fn ranked_lock_seasons(&mut self) -> StoreResult<()> {
        dispatch!(self, ranked_lock_seasons())
    }

    /// Every season, oldest first.
    pub async fn ranked_seasons(&mut self) -> StoreResult<Vec<Season>> {
        dispatch!(self, ranked_seasons())
    }

    /// False, writing nothing, when a season of that id exists already (another process opened it).
    pub async fn ranked_create_season(&mut self, season: &Season) -> StoreResult<bool> {
        dispatch!(self, ranked_create_season(season))
    }

    /// R609: every profile that has played a rated game, with its hidden rating on `ladder`: the soft
    /// reset's input, never a bot. R2778000: a rated game on either ladder makes a rated player of both,
    /// each triple reset.
    pub async fn ranked_rated_players(&mut self, ladder: Ladder) -> StoreResult<Vec<ResetPlayer>> {
        dispatch!(self, ranked_rated_players(ladder))
    }

    /// R609: writes a soft reset's ratings on `ladder`, every one in one statement.
    pub async fn ranked_reset_ratings(&mut self, ladder: Ladder, changes: &[ResetChange]) -> StoreResult<()> {
        dispatch!(self, ranked_reset_ratings(ladder, changes))
    }

    /// Every row of a season's `ladder`, each with the player's current rating on it, in profile-id
    /// order.
    pub async fn ranked_standings(
        &mut self,
        season_id: &str,
        ladder: Ladder,
    ) -> StoreResult<Vec<SeasonStanding>> {
        dispatch!(self, ranked_standings(season_id, ladder))
    }

    /// `ranked_standings` cut to what a rank read shows (#2022): the season's rows of `profile_ids`, plus
    /// every row whose ladder is at least `min_ladder` (`ladder::jlorious_floor()`: every row Jlorious is
    /// drawn from), each with the player's current rating, in profile-id order. `jlorious_order` over it,
    /// and the rank of any profile asked for, answer as over the whole season.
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

    pub async fn ranked_rank(
        &mut self,
        season_id: &str,
        profile_id: &str,
        ladder: Ladder,
    ) -> StoreResult<Option<SeasonRank>> {
        dispatch!(self, ranked_rank(season_id, profile_id, ladder))
    }

    /// Every season row this profile has on both ladders, oldest season first (Constructed before All
    /// Random within a season): the profile's badges (R607, R2778000).
    pub async fn ranked_ranks_of(&mut self, profile_id: &str) -> StoreResult<Vec<SeasonRank>> {
        dispatch!(self, ranked_ranks_of(profile_id))
    }

    /// Insert or replace one player's season row. Only that player's own rated games call it.
    /// `peak_jlorious` merges rather than replaces — keeps the better (lower) of the stored and
    /// written positions — because a bystander's `ranked_note_peak_jlorious` can land between this
    /// writer's read of the row and its write.
    pub async fn ranked_put_rank(&mut self, row: &SeasonRank) -> StoreResult<()> {
        dispatch!(self, ranked_put_rank(row))
    }

    /// R608: records that a player has held this Jlorious position, keeping the best. One targeted
    /// write, so it cannot undo a game the same player has just finished elsewhere.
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

    /// R610: a bot's rating on `ladder` (R2778000), or `None` before its first rated game there.
    pub async fn ranked_bot(&mut self, bot_id: &str, ladder: Ladder) -> StoreResult<Option<BotRating>> {
        dispatch!(self, ranked_bot(bot_id, ladder))
    }

    pub async fn ranked_put_bot(&mut self, bot: &BotRating) -> StoreResult<()> {
        dispatch!(self, ranked_put_bot(bot))
    }

    // bots (R1453, R1454, R1451, R1452, migration 0032): the ladder bots

    /// R1454: every ladder bot, retired ones included, oldest profile first (ties on id).
    pub async fn bots_list(&mut self) -> StoreResult<Vec<BotRow>> {
        dispatch!(self, bots_list())
    }

    /// R1555000: every ladder bot's `BotState`, retired ones included, in `bots_list`'s order.
    pub async fn bots_states(&mut self) -> StoreResult<Vec<BotState>> {
        dispatch!(self, bots_states())
    }

    /// R1454: a new bot in one write: an `active` profile of kind `bot` made at `created_at`, with
    /// the default username a new account gets (the lowest free `Player#n`, R1434) and no auth user;
    /// its `bots` row; and its `bot_ratings` row at `seed_rating` with a new player's deviation and
    /// volatility and no games (R610).
    pub async fn bots_create(&mut self, bot: &NewBot) -> StoreResult<()> {
        dispatch!(self, bots_create(bot))
    }

    /// R1454: retires the bot at `at`, or puts it back in the pool with `None`. A retired bot
    /// finishes the match it is in.
    pub async fn bots_set_retired(&mut self, profile_id: &str, at: Option<i64>) -> StoreResult<()> {
        dispatch!(self, bots_set_retired(profile_id, at))
    }

    /// R1454: the bot's Best-of-1 decks, dealt for `catalog_version`.
    pub async fn bots_set_decks(
        &mut self,
        profile_id: &str,
        decks: &[BotDeck],
        catalog_version: &str,
    ) -> StoreResult<()> {
        dispatch!(self, bots_set_decks(profile_id, decks, catalog_version))
    }

    /// R1834005: the bot's wardrobe and picks, as the pool drew them.
    pub async fn bots_set_cosmetics(
        &mut self,
        profile_id: &str,
        cosmetics: &BotCosmetics,
    ) -> StoreResult<()> {
        dispatch!(self, bots_set_cosmetics(profile_id, cosmetics))
    }

    /// R1834006: every person's seat of a match begun at or after `since` (epoch ms) that froze a
    /// loadout, oldest match first, its seats in seat order. A bot's seat is never one.
    pub async fn matches_loadout_samples(&mut self, since: i64) -> StoreResult<Vec<LoadoutSample>> {
        dispatch!(self, matches_loadout_samples(since))
    }

    /// R641000: the bot's Conquest trio, dealt for `catalog_version`.
    pub async fn bots_set_trio(
        &mut self,
        profile_id: &str,
        trio: &FrozenTrio,
        catalog_version: &str,
    ) -> StoreResult<()> {
        dispatch!(self, bots_set_trio(profile_id, trio, catalog_version))
    }

    /// R1453: claims one open ticket for a bot, single-shot as `tickets_claim_pair` is: false unless the bot
    /// is free (in no match, a side of no series that is not over (R641000), and not retired) and the ticket
    /// still open. On true the ticket is matched to `match_id`, the `open` skeleton is written and the bot is
    /// put in it; the ticket's owner is the caller's to put in the match.
    pub async fn tickets_claim_for_bot(
        &mut self,
        ticket_id: &str,
        bot_id: &str,
        match_id: &str,
        at: i64,
    ) -> StoreResult<bool> {
        dispatch!(self, tickets_claim_for_bot(ticket_id, bot_id, match_id, at))
    }

    /// R641000: `tickets_claim_for_bot` for a Conquest (`bo3`) ticket, but the bot is put in no
    /// match: `match_id` is game 1's reserved id, and the series the caller writes in the same
    /// transaction is what holds the bot between games. False for a ticket of another mode.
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

    /// R639000: claims a bot for the rematch `match_id` of a match `players` played, single-shot as
    /// `tickets_claim_for_bot` is, with no ticket: false unless the bot is free (as there, R641000), whatever
    /// its schedule. On true the `open` match skeleton is written for `players` and the bot is put in it; the
    /// person is the caller's to put in the match.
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

    /// R1555000: sets the bot grinding or not, its count of grinding wins back to 0 either way. An
    /// unknown bot is an error.
    pub async fn bots_set_grinding(&mut self, profile_id: &str, grinding: bool) -> StoreResult<()> {
        dispatch!(self, bots_set_grinding(profile_id, grinding))
    }

    /// R1555000: counts one rated win for the bot while it grinds: at `step_games` wins its
    /// strength steps up one, to `strongest` at most, and the count goes back to 0. A bot that is
    /// not grinding, or an id that is no bot, changes nothing.
    pub async fn bots_note_grind_win(
        &mut self,
        bot_id: &str,
        step_games: i32,
        strongest: usize,
    ) -> StoreResult<()> {
        dispatch!(self, bots_note_grind_win(bot_id, step_games, strongest))
    }

    /// R1555000: `bots_claim_for_rematch` for a match between two bots, `players` p1 and p2: false,
    /// writing nothing, unless the two are different bots and both are free (in no match, a side of
    /// no series that is not over, and not retired). On true the `open` match skeleton is written
    /// and both are put in it.
    pub async fn bots_claim_pair(
        &mut self,
        players: &(String, String),
        match_id: &str,
        catalog_version: &str,
        at: i64,
    ) -> StoreResult<bool> {
        dispatch!(self, bots_claim_pair(players, match_id, catalog_version, at))
    }

    /// R1454: lets go every bot still in a match it was claimed for before `before` (epoch ms) that
    /// never started (still the claim's `open` skeleton: a start a crash or a restart cut off). The
    /// skeleton goes, and with it the in-match state of both its profiles, as `matches_discard_open`
    /// lets a failed start's go; the ticket stays claimed. Answers the bots let go.
    pub async fn bots_release_stale_starts(&mut self, before: i64) -> StoreResult<Vec<String>> {
        dispatch!(self, bots_release_stale_starts(before))
    }

    /// R1453: the profiles `profile_id` faced in its last `limit` finished matches, newest first.
    pub async fn results_recent_opponents(
        &mut self,
        profile_id: &str,
        limit: usize,
    ) -> StoreResult<Vec<String>> {
        dispatch!(self, results_recent_opponents(profile_id, limit))
    }

    /// R1454: how many people (bots left out) finished a match at or after `since` (epoch ms).
    pub async fn results_count_active_humans(&mut self, since: i64) -> StoreResult<i64> {
        dispatch!(self, results_count_active_humans(since))
    }

    /// R640002: how many matches ended at or after `since` (epoch ms), games against a bot included.
    pub async fn results_count_since(&mut self, since: i64) -> StoreResult<i64> {
        dispatch!(self, results_count_since(since))
    }

    /// R611: one row per rated game. Rejects a second row for the same id.
    pub async fn ranked_record_game(&mut self, row: &RatedGameRow) -> StoreResult<()> {
        dispatch!(self, ranked_record_game(row))
    }

    pub async fn ranked_game(&mut self, id: &str) -> StoreResult<Option<RatedGameRow>> {
        dispatch!(self, ranked_game(id))
    }

    /// R748000: every rated game with a bot side that ended at or after `since` (epoch ms), oldest
    /// first, ties on id.
    pub async fn ranked_bot_games_since(&mut self, since: i64) -> StoreResult<Vec<RatedGameRow>> {
        dispatch!(self, ranked_bot_games_since(since))
    }

    // tutorial (R320: tutorial progress kept on the account)

    /// The profile's row, or `None` before its first write.
    pub async fn tutorial_get(&mut self, profile_id: &str) -> StoreResult<Option<TutorialProgressRow>> {
        dispatch!(self, tutorial_get(profile_id))
    }

    /// R320: one atomic merge. The stored lessons become the union of the stored and the sent (a
    /// write never removes one), and the stored choice is replaced only by a strictly newer one. A
    /// profile with no row gets one. `max_lessons` is the caller's cap on the union
    /// (`TUTORIAL_LESSONS_MAX`).
    pub async fn tutorial_merge(
        &mut self,
        input: &TutorialMergeInput,
        max_lessons: i64,
    ) -> StoreResult<TutorialMergeOutcome> {
        dispatch!(self, tutorial_merge(input, max_lessons))
    }

    // playerSettings (R633: the player's game settings kept on the account)

    /// The profile's row, or `None` before its first write.
    pub async fn player_settings_get(&mut self, profile_id: &str) -> StoreResult<Option<PlayerSettingsRow>> {
        dispatch!(self, player_settings_get(profile_id))
    }

    /// R4403000 (#4418): the locked read `put_settings` uses before its keep-out filter. The
    /// profile's row, or `None` before its first write, exactly as `player_settings_get`; the lock
    /// is held until the transaction commits, so the later `player_settings_merge` in the same
    /// transaction cannot commit over a row this read did not see.
    pub async fn player_settings_get_for_update(
        &mut self,
        profile_id: &str,
    ) -> StoreResult<Option<PlayerSettingsRow>> {
        dispatch!(self, player_settings_get_for_update(profile_id))
    }

    /// R634: one atomic merge. For each group sent, the stored group becomes the sent one only when
    /// the sent one's `at` is strictly later; a group the write does not name is left as it was. A
    /// profile with no row gets one.
    pub async fn player_settings_merge(
        &mut self,
        input: &PlayerSettingsMergeInput,
        limits: &PlayerSettingsLimits,
    ) -> StoreResult<PlayerSettingsMergeOutcome> {
        dispatch!(self, player_settings_merge(input, limits))
    }

    // lastBoards (R417, R565: each profile's last finished game's board, per kind, C+ #29)

    /// The profile's last board of this kind, or `None` before its first finished game of it.
    pub async fn last_boards_get(
        &mut self,
        profile_id: &str,
        kind: LastBoardKind,
    ) -> StoreResult<Option<Vec<LastBoardEntry>>> {
        dispatch!(self, last_boards_get(profile_id, kind))
    }

    /// R565: replace it, or write the first one, as a game of that kind ends (epoch ms `at`).
    pub async fn last_boards_put(
        &mut self,
        profile_id: &str,
        kind: LastBoardKind,
        board: &[LastBoardEntry],
        at: i64,
    ) -> StoreResult<()> {
        dispatch!(self, last_boards_put(profile_id, kind, board, at))
    }

    /// R678: up to `count` non-empty `server` boards of profiles NOT in `exclude_profile_ids`, each
    /// from a different profile, chosen at random (Postgres: the boards from a random key on in profile
    /// order, `pg::last_boards_sample_others` says what that costs in evenness; the fake takes them in
    /// table order). Fewer when fewer exist.
    pub async fn last_boards_sample_others(
        &mut self,
        exclude_profile_ids: &[String],
        count: i64,
    ) -> StoreResult<Vec<Vec<LastBoardEntry>>> {
        dispatch!(self, last_boards_sample_others(exclude_profile_ids, count))
    }

    // gameRecords (R376: the card statistics' game records)

    /// R376: one record per id. False, and nothing written, when a record with this id exists, even
    /// one whose detail the purge has gone through (R1044001). R1044000: a record written is folded
    /// into the totals in the same transaction, and only then.
    pub async fn game_records_insert(&mut self, record: &GameRecord) -> StoreResult<bool> {
        Ok(self
            .game_records_insert_batch(std::slice::from_ref(record))
            .await?
            .first()
            .copied()
            .unwrap_or(false))
    }

    /// `game_records_insert` for each record in turn, answering for each whether it was written; the
    /// ones written are folded into the totals together, in this transaction.
    pub async fn game_records_insert_batch(&mut self, records: &[GameRecord]) -> StoreResult<Vec<bool>> {
        dispatch!(self, game_records_insert_batch(records))
    }

    /// The records of the query's sources, mode and patch whose detail is still held (R1044001), in
    /// id order (code points).
    pub async fn game_records_list(&mut self, query: &GameRecordQuery) -> StoreResult<Vec<GameRecord>> {
        dispatch!(self, game_records_list(query))
    }

    /// R1044000: folds into the totals up to `limit` records written before the totals were (the
    /// first in id order), marking each folded, and answers how many it folded, and each it set aside
    /// unread (R1715000). A record is folded once: one written since is folded as it is written.
    pub async fn game_records_fold_pending(&mut self, limit: usize) -> StoreResult<FoldedRecords> {
        dispatch!(self, game_records_fold_pending(limit))
    }

    /// R1976000: a development run's file folded into the totals with no row per record. `batch` (the SHA-256
    /// of the file's contents, lowercase hex) is claimed in `game_record_batches` first: `None`, and nothing
    /// folded, when it is held already. Otherwise records whose id `game_records` holds, or the file named
    /// before, are left out and the rest are folded, in this transaction.
    pub async fn game_record_batch_fold(
        &mut self,
        batch: &str,
        records: &[GameRecord],
    ) -> StoreResult<Option<BatchFolded>> {
        dispatch!(self, game_record_batch_fold(batch, records))
    }

    /// R1596000: the finished matches that ended in `[ended_after, ended_before)` (epoch ms) with a
    /// result, a final hash (R768; a ceiling draw has none, R112, R1253000), a log the purge has not
    /// taken and no game record, even an emptied one (R1044001). Earliest ended first, then by id.
    pub async fn game_records_unfiled(
        &mut self,
        ended_after: i64,
        ended_before: i64,
    ) -> StoreResult<Vec<String>> {
        dispatch!(self, game_records_unfiled(ended_after, ended_before))
    }

    /// R1044000: the totals the query reads. No decklists: `stats_decklists` reads those.
    pub async fn stats_totals_load(&mut self, query: &StatsTotalsQuery) -> StoreResult<StatsTotals> {
        dispatch!(self, stats_totals_load(query))
    }

    /// R1044000 (R1454, R750000): the patch's live Best-of-1 human decklists, in the order the
    /// records first held them.
    pub async fn stats_decklists(&mut self, patch: &str) -> StoreResult<Vec<ListTotal>> {
        dispatch!(self, stats_decklists(patch))
    }

    /// SPEC §11 R5368000: rolls up `version`'s card totals, a version before the run `filing` keeps as filed
    /// (`rollable`; any other is an error): each card's row is added into its play version's in `card_rollups`,
    /// under the play version's first version (`CardFiling::file`), its co-played counts kept to
    /// `CO_PLAYED_KEPT` (R5387000), and into the version's own row of `card_thin_tallies`, its breakdowns alone;
    /// a row `file` drops (a token's, a card with no play version there) goes to the thin table alone. Then the
    /// version's rows of `card_tallies` and `card_totals` are deleted, in this transaction. Answers how many
    /// `card_tallies` rows it moved: 0 once a version is rolled up, until a record is folded under it again.
    /// The totals' generation stays: no figure moves.
    pub async fn stats_totals_roll_up(&mut self, version: &str, filing: &CardFiling) -> StoreResult<u64> {
        dispatch!(self, stats_totals_roll_up(version, filing))
    }

    /// SPEC §11 R5368000: those of `patches`, in their order, of which `card_tallies` or `card_totals` holds a
    /// row: the versions a roll-up has rows to move of.
    pub async fn stats_card_patches_held(&mut self, patches: &[String]) -> StoreResult<Vec<String>> {
        dispatch!(self, stats_card_patches_held(patches))
    }

    // statsAnswers (R5364000, migration 0105)

    /// R5364000: the totals' generation, which every fold into them bumps by one in its own transaction; 0
    /// before the first.
    pub async fn stats_totals_generation(&mut self) -> StoreResult<i64> {
        dispatch!(self, stats_totals_generation())
    }

    /// R5364000: the kept answer at `key` built under `catalog_version`; none when no row is held, or the
    /// one held was built under another catalog version.
    pub async fn stats_answers_get(
        &mut self,
        key: &str,
        catalog_version: &str,
    ) -> StoreResult<Option<StatsAnswerRow>> {
        dispatch!(self, stats_answers_get(key, catalog_version))
    }

    /// R5364000: each of `answers` written over the row at its key, in this transaction.
    pub async fn stats_answers_put(&mut self, answers: &[StatsAnswerRow]) -> StoreResult<()> {
        dispatch!(self, stats_answers_put(answers))
    }

    /// R5364000: every kept answer dropped (a dev account's Fetch live, R5274000).
    pub async fn stats_answers_clear(&mut self) -> StoreResult<()> {
        dispatch!(self, stats_answers_clear())
    }

    // playerStats (R654: each profile's player statistics and privacy setting)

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

    // consent (R757000, R757001: the age check and the terms agreed to, migration 0034)

    /// The account's age check and terms acceptances; a row with neither when nothing is stored.
    pub async fn consent_get(&mut self, profile_id: &str) -> StoreResult<ConsentRow> {
        dispatch!(self, consent_get(profile_id))
    }

    /// R757000: records that the account passed the age check against `min_age`. The first record
    /// stands: a second call changes nothing.
    pub async fn consent_record_age(&mut self, profile_id: &str, min_age: i32, at: i64) -> StoreResult<()> {
        dispatch!(self, consent_record_age(profile_id, min_age, at))
    }

    /// R757001: records that the account agreed to `version`. Each version is recorded once; a
    /// second call for it changes nothing.
    pub async fn consent_record_terms(
        &mut self,
        profile_id: &str,
        version: &str,
        source: TermsSource,
        at: i64,
    ) -> StoreResult<()> {
        dispatch!(self, consent_record_terms(profile_id, version, source, at))
    }

    // playTelemetry (R1442: how each seat played a match, migration 0029)

    /// Writes one match's telemetry. A row whose key is already held is left as it stands, so a
    /// repeated write changes nothing, and a row of a seat whose account has been deleted is left
    /// out, so no write after the deletion puts back what it removed. Refused, with nothing written,
    /// when a row names a match the store does not hold (the foreign key on `matches`).
    pub async fn play_telemetry_insert(&mut self, telemetry: &PlayTelemetry) -> StoreResult<()> {
        dispatch!(self, play_telemetry_insert(telemetry))
    }

    /// R672: the account that began the match in `seat` offered a rematch; `made` when that offer
    /// made one. A no-op when the seat has no signals row yet.
    pub async fn play_telemetry_note_rematch(
        &mut self,
        match_id: &str,
        seat: PlayerId,
        made: bool,
    ) -> StoreResult<()> {
        dispatch!(self, play_telemetry_note_rematch(match_id, seat, made))
    }

    /// One match's telemetry: its timings by seq, its emotes by ordinal, its signals p1 first.
    pub async fn play_telemetry_of(&mut self, match_id: &str) -> StoreResult<PlayTelemetry> {
        dispatch!(self, play_telemetry_of(match_id))
    }

    /// Every action timing held, by match id then seq, for `timing-fit`.
    pub async fn play_telemetry_timings(&mut self) -> StoreResult<Vec<ActionTimingRow>> {
        dispatch!(self, play_telemetry_timings())
    }

    /// R639000: every emote event held, by match id then ordinal, for `timing-fit`.
    pub async fn play_telemetry_emotes(&mut self) -> StoreResult<Vec<EmoteEventRow>> {
        dispatch!(self, play_telemetry_emotes())
    }

    /// R639000: every signals row held beside its match's result, by match id then seat (p1 first),
    /// for `timing-fit`. A row whose match has no result yet is left out.
    pub async fn play_telemetry_outcomes(&mut self) -> StoreResult<Vec<SignalOutcomeRow>> {
        dispatch!(self, play_telemetry_outcomes())
    }

    /// The finished matches whose action log is still held, that have no action timing yet and
    /// whose accounts are not both deleted, by when they ended and then by id: what
    /// `timing-backfill` folds.
    pub async fn play_telemetry_unfolded(&mut self) -> StoreResult<Vec<String>> {
        dispatch!(self, play_telemetry_unfolded())
    }
}

// Social: friends, presence, challenges, chat (#937, #938, #941)
// SPEC S7 (migration 0038): friend requests, friendships, blocks, presence, challenges and chat,
// and the spectator setting on the profile. The rules are `social/*`; these are their rows, and
// the methods below the one `impl Tx` they need.

/// B43: a pending friend request (`public.friend_requests`), one per direction and pair.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FriendRequestRow {
    pub id: String,
    pub from_profile: String,
    pub to_profile: String,
    pub created_at: i64,
}

/// B45: two friends (`public.friendships`), the pair in the store's order (`a < b`), and since when.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FriendshipRow {
    pub a: String,
    pub b: String,
    pub since: i64,
}

impl FriendshipRow {
    /// The friend of `profile_id` in this pair.
    pub fn other(&self, profile_id: &str) -> &str {
        if self.a == profile_id { &self.b } else { &self.a }
    }
}

/// B46: one block (`public.blocks`): `blocker` blocked `blocked`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BlockRow {
    pub blocker: String,
    pub blocked: String,
    pub created_at: i64,
}

store_union! {
    /// B48, B49: where a challenge stands (`challenges.state`). Only an open one may be answered.
    pub enum ChallengeState {
        Open = "open",
        Accepted = "accepted",
        Declined = "declined",
        Canceled = "cancelled",
        Expired = "expired",
    }
}

/// B48: a challenge to a friend and the room it opened (`public.challenges`). The room expires
/// with the challenge (`expires_at`), and `mode` is the room's.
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

/// B53: one chat message (`public.chat_messages`), its body as stored (trimmed and filtered), and
/// when its recipient read it.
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

/// R1384000: a chat page's edge, the time and id of its oldest message; the page before it holds
/// the messages that come before that one in `(created_at, id)` order.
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

/// B53: one report of a chat message (`public.chat_reports`), one per message and reporter.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ChatReportRow {
    pub id: String,
    pub message_id: String,
    pub reporter: String,
    pub reason: String,
    pub created_at: i64,
}

/// B53, #970: a stored report and the message it reports, as `moderate chat-reports` lists it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ChatReportListing {
    pub report: ChatReportRow,
    pub message: ChatMessageRow,
}

impl Tx<'_> {
    // friends (B43–B45)

    /// Every pending request `profile_id` sent or received, oldest first, the id breaking a tie.
    pub async fn friends_requests_of(&mut self, profile_id: &str) -> StoreResult<Vec<FriendRequestRow>> {
        dispatch!(self, friends_requests_of(profile_id))
    }

    pub async fn friends_request_get(&mut self, request_id: &str) -> StoreResult<Option<FriendRequestRow>> {
        dispatch!(self, friends_request_get(request_id))
    }

    /// The request `from` sent `to`, if any (this direction only).
    pub async fn friends_request_between(
        &mut self,
        from: &str,
        to: &str,
    ) -> StoreResult<Option<FriendRequestRow>> {
        dispatch!(self, friends_request_between(from, to))
    }

    /// B43: writes the request. False, and nothing written, when its sender already has one to its
    /// recipient (the unique key).
    pub async fn friends_request_create(&mut self, row: &FriendRequestRow) -> StoreResult<bool> {
        dispatch!(self, friends_request_create(row))
    }

    /// B45: deletes one request; false when there was none.
    pub async fn friends_request_delete(&mut self, request_id: &str) -> StoreResult<bool> {
        dispatch!(self, friends_request_delete(request_id))
    }

    /// B46: deletes every request between the two, either way; answers how many went.
    pub async fn friends_requests_delete_between(&mut self, x: &str, y: &str) -> StoreResult<i64> {
        dispatch!(self, friends_requests_delete_between(x, y))
    }

    /// Every friendship `profile_id` is in, oldest first.
    pub async fn friends_of(&mut self, profile_id: &str) -> StoreResult<Vec<FriendshipRow>> {
        dispatch!(self, friends_of(profile_id))
    }

    /// B43: how many friends `profile_id` holds, for `MAX_FRIENDS`.
    pub async fn friends_count(&mut self, profile_id: &str) -> StoreResult<i64> {
        dispatch!(self, friends_count(profile_id))
    }

    /// The two's friendship, whichever order they are named in, or `None`.
    pub async fn friends_get(&mut self, x: &str, y: &str) -> StoreResult<Option<FriendshipRow>> {
        dispatch!(self, friends_get(x, y))
    }

    /// B44, B45: makes the two friends from `at` (a pair already friends keeps its row and its
    /// date) and deletes every request between them, either way. Answers the friendship.
    pub async fn friends_make(&mut self, x: &str, y: &str, at: i64) -> StoreResult<FriendshipRow> {
        dispatch!(self, friends_make(x, y, at))
    }

    /// B45, B46: ends the two's friendship; false when they were not friends.
    pub async fn friends_remove(&mut self, x: &str, y: &str) -> StoreResult<bool> {
        dispatch!(self, friends_remove(x, y))
    }

    // blocks (B46)

    /// The blocks `blocker` made, oldest first.
    pub async fn blocks_of(&mut self, blocker: &str) -> StoreResult<Vec<BlockRow>> {
        dispatch!(self, blocks_of(blocker))
    }

    /// B46: whether either of the two blocked the other.
    pub async fn blocks_between(&mut self, x: &str, y: &str) -> StoreResult<bool> {
        dispatch!(self, blocks_between(x, y))
    }

    /// B46: records the block; a block already made keeps its date.
    pub async fn blocks_add(&mut self, blocker: &str, blocked: &str, at: i64) -> StoreResult<()> {
        dispatch!(self, blocks_add(blocker, blocked, at))
    }

    /// Lifts `blocker`'s block of `blocked`; false when there was none.
    pub async fn blocks_remove(&mut self, blocker: &str, blocked: &str) -> StoreResult<bool> {
        dispatch!(self, blocks_remove(blocker, blocked))
    }

    // presence (B47)

    /// A heartbeat: `profile_id` was seen at `at` (a later beat never moves it back).
    pub async fn presence_touch(&mut self, profile_id: &str, at: i64) -> StoreResult<()> {
        dispatch!(self, presence_touch(profile_id, at))
    }

    /// Each named profile's last heartbeat, by profile id; one that never beat is left out.
    pub async fn presence_last_seen(&mut self, profile_ids: &[String]) -> StoreResult<IndexMap<String, i64>> {
        dispatch!(self, presence_last_seen(profile_ids))
    }

    /// B47, one read for a whole friends list: those of the named profiles a Conquest series that
    /// is not over holds (either side), in the order named.
    pub async fn presence_in_series(&mut self, profile_ids: &[String]) -> StoreResult<Vec<String>> {
        dispatch!(self, presence_in_series(profile_ids))
    }

    /// B47, one read for a whole friends list: the live co-op match holding each named profile (the
    /// newest, as `duos_matches_live_for` answers one), by profile id in the order named; a profile
    /// in none is left out.
    pub async fn presence_in_duos(
        &mut self,
        profile_ids: &[String],
    ) -> StoreResult<IndexMap<String, String>> {
        dispatch!(self, presence_in_duos(profile_ids))
    }

    /// B50, one read for a whole friends list: those of the named profiles whose live 1v1 match (their
    /// in-match flag) `viewer` may watch as the store judges it: the two are friends, neither blocking the
    /// other, the match is live, ranked or not, and seats the friend and not `viewer` (no setting of the
    /// friend's refuses it, R2615000). In the order named. Room (`SPECTATORS_PER_MATCH`) is the actor's to
    /// judge.
    pub async fn presence_watchable(
        &mut self,
        viewer: &str,
        profile_ids: &[String],
    ) -> StoreResult<Vec<String>> {
        dispatch!(self, presence_watchable(viewer, profile_ids))
    }

    /// R2881000, one read for a whole friends list: those of the named co-op matches in which
    /// `viewer` and a person seated (a1 or a2, and a 2v2's b1 or b2, R3731002) stand blocked, either
    /// way, in the order named. A watcher of one seat is shown the other's duel (§13.6), so a block
    /// with either refuses it; a 2v2's hint is the stricter, for the match and not the friend.
    pub async fn presence_duos_blocked(
        &mut self,
        viewer: &str,
        match_ids: &[String],
    ) -> StoreResult<Vec<String>> {
        dispatch!(self, presence_duos_blocked(viewer, match_ids))
    }

    // profiles (B46)

    /// The profile a client named by id, or `None`: `profiles_get_by_id` for an id that came off
    /// the wire, which may be no id at all (Postgres answers `None` for a text that is not a UUID
    /// rather than failing the cast).
    pub async fn profiles_find(&mut self, profile_id: &str) -> StoreResult<Option<Profile>> {
        dispatch!(self, profiles_find(profile_id))
    }

    // challenges (B48, B49)

    /// B48: writes the open challenge. A challenge of the same pair (this direction) still open
    /// but lapsed by `now` is marked expired first; one still open and live makes this false, with
    /// nothing written (`challenges_open_pair_key`).
    pub async fn challenges_create(&mut self, row: &ChallengeRow, now: i64) -> StoreResult<bool> {
        dispatch!(self, challenges_create(row, now))
    }

    /// One challenge, whatever its state, or `None`.
    pub async fn challenges_get(&mut self, challenge_id: &str) -> StoreResult<Option<ChallengeRow>> {
        dispatch!(self, challenges_get(challenge_id))
    }

    /// B48: the open challenges `profile_id` sent or received that have not lapsed by `now`,
    /// oldest first.
    pub async fn challenges_open_of(&mut self, profile_id: &str, now: i64) -> StoreResult<Vec<ChallengeRow>> {
        dispatch!(self, challenges_open_of(profile_id, now))
    }

    /// B49: the open challenge, not lapsed by `now`, that opened the room `code`, if any.
    pub async fn challenges_open_for_room(
        &mut self,
        code: &str,
        now: i64,
    ) -> StoreResult<Option<ChallengeRow>> {
        dispatch!(self, challenges_open_for_room(code, now))
    }

    /// B49: moves an open challenge to `state` (declined or canceled) and answers it as it now
    /// stands; `None`, and nothing written, when it is not open.
    pub async fn challenges_close(
        &mut self,
        challenge_id: &str,
        state: ChallengeState,
    ) -> StoreResult<Option<ChallengeRow>> {
        dispatch!(self, challenges_close(challenge_id, state))
    }

    /// B46: moves every open challenge between the two, either way, to `state`; answers them.
    pub async fn challenges_close_between(
        &mut self,
        x: &str,
        y: &str,
        state: ChallengeState,
    ) -> StoreResult<Vec<ChallengeRow>> {
        dispatch!(self, challenges_close_between(x, y, state))
    }

    /// B49: the room `code` was joined by `guest`: the open challenge to `guest` that opened it,
    /// not lapsed by `now`, is accepted. False when no such challenge exists.
    pub async fn challenges_accept_room(&mut self, code: &str, guest: &str, now: i64) -> StoreResult<bool> {
        dispatch!(self, challenges_accept_room(code, guest, now))
    }

    /// B49: deletes every challenge lapsed by `now` (`expires_at <= now`), open or closed, so none
    /// outlives its `CHALLENGE_TTL_MS`; answers how many went.
    pub async fn challenges_purge(&mut self, now: i64) -> StoreResult<i64> {
        dispatch!(self, challenges_purge(now))
    }

    // rooms

    /// B49: frees an unjoined room: its code is open to the next room at once, and joining it is
    /// the miss an unknown code is. A room someone has joined is never touched. False when there
    /// was no unjoined room under the code.
    pub async fn rooms_release(&mut self, code: &str) -> StoreResult<bool> {
        dispatch!(self, rooms_release(code))
    }

    // chat (B53)

    pub async fn chat_insert(&mut self, row: &ChatMessageRow) -> StoreResult<()> {
        dispatch!(self, chat_insert(row))
    }

    pub async fn chat_get(&mut self, message_id: &str) -> StoreResult<Option<ChatMessageRow>> {
        dispatch!(self, chat_get(message_id))
    }

    /// B53, R1384000: the newest `limit` messages between the two (either way) that come before
    /// `before` in `(created_at, id)` order (every one when `None`), newest LAST.
    pub async fn chat_page(
        &mut self,
        x: &str,
        y: &str,
        before: Option<&ChatCursor>,
        limit: i64,
    ) -> StoreResult<Vec<ChatMessageRow>> {
        dispatch!(self, chat_page(x, y, before, limit))
    }

    /// B53: `reader` read these messages at `at`: each one sent to `reader` and not yet read.
    pub async fn chat_mark_read(&mut self, reader: &str, message_ids: &[String], at: i64) -> StoreResult<()> {
        dispatch!(self, chat_mark_read(reader, message_ids, at))
    }

    /// B53: how many unread messages each sender has sent `profile_id`, by sender id.
    pub async fn chat_unread(&mut self, profile_id: &str) -> StoreResult<IndexMap<String, i64>> {
        dispatch!(self, chat_unread(profile_id))
    }

    /// B53: stores the report; false, and nothing written, when its reporter already reported the
    /// message.
    pub async fn chat_report(&mut self, row: &ChatReportRow) -> StoreResult<bool> {
        dispatch!(self, chat_report(row))
    }

    /// B53: deletes every message sent before `before` (epoch ms), and their reports; answers how
    /// many messages went.
    pub async fn chat_purge(&mut self, before: i64) -> StoreResult<i64> {
        dispatch!(self, chat_purge(before))
    }

    /// B53, #970: every report the store holds, each with its message, oldest report first, the
    /// report's id breaking a tie. A report lasts as long as its message (`chat_purge`).
    pub async fn chat_reports_all(&mut self) -> StoreResult<Vec<ChatReportListing>> {
        dispatch!(self, chat_reports_all())
    }
}
// Social: watching and shared replays (#939, #940)
// Migration 0038's `friendships`, `blocks` and `replay_shares`, as watching a friend's game (B50) and
// sharing a replay with one (B52) read and write them. Friends may always watch (R2615000): migration
// 0073 drops 0038's watching setting from `profiles`.

/// B52: one replay share (`public.replay_shares`): `sharer`, who held a seat in the finished match
/// `match_id`, shares its replay with `friend`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ReplayShare {
    pub match_id: String,
    pub sharer: String,
    pub friend: String,
    pub created_at: i64,
}

/// B52: a share its friend may read now, as `GET /api/replays/shared` lists it: the sharer held a
/// seat in the match, which is over (`ended_at` its end, when the row has one), and the two are still
/// friends with neither blocking the other.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SharedReplayRow {
    pub match_id: String,
    pub sharer: String,
    pub created_at: i64,
    pub ended_at: Option<i64>,
}

impl Tx<'_> {
    /// B52: records a share and answers whether it wrote a row; one already held is left as it was
    /// (its first `created_at`) and answers false.
    pub async fn shares_put(&mut self, share: &ReplayShare) -> StoreResult<bool> {
        dispatch!(self, shares_put(share))
    }

    /// B52: removes `sharer`'s share of `match_id` with `friend` and answers whether a row
    /// went; a share never held is a no-op answering false.
    pub async fn shares_remove(&mut self, match_id: &str, sharer: &str, friend: &str) -> StoreResult<bool> {
        dispatch!(self, shares_remove(match_id, sharer, friend))
    }

    /// B46, B52: deletes every share between the two, either way: an unfriend or a block ends them
    /// for good, so making friends again restores none. Answers how many went.
    pub async fn shares_remove_between(&mut self, x: &str, y: &str) -> StoreResult<i64> {
        dispatch!(self, shares_remove_between(x, y))
    }

    /// R4390001: deletes every replay share whose match holds no action-log row (the retention purge
    /// took it): `readable_share!`'s `exists` test, negated; answers how many.
    pub async fn shares_purge_orphaned(&mut self) -> StoreResult<i64> {
        dispatch!(self, shares_purge_orphaned())
    }

    /// B52: who shared the finished match `match_id` with `friend` and may still be read through: each
    /// held a seat in it and is still `friend`'s friend, neither blocking the other. First shared
    /// first.
    pub async fn shares_sharers(&mut self, match_id: &str, friend: &str) -> StoreResult<Vec<String>> {
        dispatch!(self, shares_sharers(match_id, friend))
    }

    /// B52: every share `friend` may read now (as `shares_sharers` judges each), newest first, at most
    /// `limit` of them (#1825).
    pub async fn shares_for(&mut self, friend: &str, limit: i64) -> StoreResult<Vec<SharedReplayRow>> {
        dispatch!(self, shares_for(friend, limit))
    }

    /// R1435000: the friends `sharer` shared the finished match `match_id` with who may still read
    /// it (as `shares_sharers` judges each), first shared first.
    pub async fn shares_by(&mut self, match_id: &str, sharer: &str) -> StoreResult<Vec<String>> {
        dispatch!(self, shares_by(match_id, sharer))
    }
}

// Daily games (SPEC §9.13, #3727)
// Migration 0089: a 1v1 match played at days per move beside its row in `matches`, its invites (a
// challenge to a friend, a seek any other player may take), and how its players are told it is
// their move (an email setting and its unsubscribe token, the browsers' push subscriptions). The
// rules are `daily/*` and `jackioh_shared::host::daily`; these are their rows. Every time is epoch ms.

store_union! {
    /// §9.13: a challenge names one friend; a seek waits for any other player (`daily_invites.kind`).
    pub enum DailyInviteKind {
        Challenge = "challenge",
        Seek = "seek",
    }
}

store_union! {
    /// §9.13: where an invite stands (`daily_invites.state`). Only an open one may be answered; a
    /// challenge closes accepted, declined, cancelled or expired, a seek paired, cancelled or expired.
    pub enum DailyInviteState {
        Open = "open",
        Accepted = "accepted",
        Declined = "declined",
        Cancelled = "cancelled",
        Expired = "expired",
        Paired = "paired",
    }
}

/// §9.13: a daily game beside its match (`public.daily_games`): the accounts at p1 and p2 as the
/// game began (seat order, like `MatchRow.players`), its mode (`bo1` or `random`) and days per
/// move, its clock and its public board, the earliest deadline its clock holds, and when it began
/// and ended. Running while `ended_at` is `None`. A seat whose account was deleted after the game
/// ended reads back as the empty id in both stores (migration 0100, R4621000).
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
    /// The seq of the log's last row the clock and board are of (0 before the first action), which a
    /// move's write is conditional on ([`Tx::daily_games_put`]).
    pub seq: i64,
    pub created_at: i64,
    pub ended_at: Option<i64>,
}

/// §9.13: a daily challenge or seek (`public.daily_invites`): the sender, the friend a challenge
/// names (`None` for a seek), the mode and days per move, the sender's frozen choice (its deck or
/// deal, as the server froze it), where it stands, the match it made, and when it lapses.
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

/// §9.13: an account's daily notice settings (`public.daily_notify`): whether it is emailed when a
/// game waits on it, the token its unsubscribe link carries (RFC 8058), and when it was last
/// emailed and pushed.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DailyNotifyRow {
    pub profile_id: String,
    pub email_on: bool,
    pub unsubscribe_token: String,
    pub last_email_at: Option<i64>,
    pub last_push_at: Option<i64>,
}

/// §9.13: one browser's Web Push subscription (`public.push_subscriptions`), one per endpoint.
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

    /// §9.13: writes the daily game beside its match, whose `matches` row this transaction (or an
    /// earlier one) wrote first. A second row for one match is an error.
    pub async fn daily_games_create(&mut self, row: &DailyGameRow) -> StoreResult<()> {
        dispatch!(self, daily_games_create(row))
    }

    /// One daily game, running or ended, or `None` (an id that is not a uuid among them).
    pub async fn daily_games_get(&mut self, match_id: &str) -> StoreResult<Option<DailyGameRow>> {
        dispatch!(self, daily_games_get(match_id))
    }

    /// §9.13, a player's list: every running game `profile_id` holds either seat in, oldest first,
    /// then the newest `recent_finished` ended ones, newest ended first (the match id breaking a tie
    /// in both).
    pub async fn daily_games_of(
        &mut self,
        profile_id: &str,
        recent_finished: i64,
    ) -> StoreResult<Vec<DailyGameRow>> {
        dispatch!(self, daily_games_of(profile_id, recent_finished))
    }

    /// §9.13: after the move logged at `after + 1` (or the game's end), the running game's clock,
    /// board, earliest deadline and `ended_at`, and its `seq` moved to `after + 1`. Only a running row
    /// still at `after` is written: false, and nothing written, when the game has ended already, a
    /// move was written after `after` (another request read the same seq, and its row stands in the
    /// log, even under the same nonce), or there is none.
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

    /// §9.13, the sweep: the running games whose earliest deadline is at or before `now`, and the
    /// games that ended by `now` whose match is still `live` (their result's write failed, so the
    /// sweep writes it again), by that deadline or end (the match id breaking a tie). #4510: the
    /// first kind is read through `daily_games_due_idx`, the second from the live matches, so the
    /// finished games a store holds do not cost the sweep a read.
    pub async fn daily_games_due(&mut self, now: i64) -> StoreResult<Vec<String>> {
        dispatch!(self, daily_games_due(now))
    }

    /// Every running daily game, oldest first (the match id breaking a tie).
    pub async fn daily_games_running(&mut self) -> StoreResult<Vec<DailyGameRow>> {
        dispatch!(self, daily_games_running())
    }

    /// §9.13's cap: the running games `profile_id` holds either seat in, plus the open seeks and
    /// challenges it sent that have not lapsed by `now`.
    pub async fn daily_active_count(&mut self, profile_id: &str, now: i64) -> StoreResult<i64> {
        dispatch!(self, daily_active_count(profile_id, now))
    }

    /// R3727004, #3842: a lock on the account's daily games, seeks and challenges until the
    /// transaction ends, so two requests at once count and write one after the other (Postgres: a
    /// transaction-level advisory lock; the fake runs one transaction at a time). A lock, no row.
    pub async fn daily_lock_account(&mut self, profile_id: &str) -> StoreResult<()> {
        dispatch!(self, daily_lock_account(profile_id))
    }

    // daily invites

    /// §9.13: writes the open invite. One of the same key (a challenge: the same sender and friend;
    /// a seek: the same sender, mode and days per move) still open but lapsed by `now` is marked
    /// expired first; one open and live makes this false, with nothing written
    /// (`daily_invites_open_challenge_key`, `daily_invites_open_seek_key`).
    pub async fn daily_invites_create(&mut self, row: &DailyInviteRow, now: i64) -> StoreResult<bool> {
        dispatch!(self, daily_invites_create(row, now))
    }

    /// One invite, whatever its state, or `None`.
    pub async fn daily_invites_get(&mut self, invite_id: &str) -> StoreResult<Option<DailyInviteRow>> {
        dispatch!(self, daily_invites_get(invite_id))
    }

    /// §9.13: the open invites `profile_id` sent or received that have not lapsed by `now`, oldest
    /// first (the id breaking a tie).
    pub async fn daily_invites_open_of(
        &mut self,
        profile_id: &str,
        now: i64,
    ) -> StoreResult<Vec<DailyInviteRow>> {
        dispatch!(self, daily_invites_open_of(profile_id, now))
    }

    /// §9.13: moves an open invite to `state`, naming `match_id` as the match it made (when one is
    /// given), and answers it as it now stands; `None`, and nothing written, when it is not open.
    pub async fn daily_invites_close(
        &mut self,
        invite_id: &str,
        state: DailyInviteState,
        match_id: Option<&str>,
    ) -> StoreResult<Option<DailyInviteRow>> {
        dispatch!(self, daily_invites_close(invite_id, state, match_id))
    }

    /// B46, §9.13: moves every open challenge between the two, either way, to `state`; answers them,
    /// oldest first.
    pub async fn daily_invites_close_between(
        &mut self,
        x: &str,
        y: &str,
        state: DailyInviteState,
    ) -> StoreResult<Vec<DailyInviteRow>> {
        dispatch!(self, daily_invites_close_between(x, y, state))
    }

    /// R5440000, §9.13: the oldest open seek of `mode` and `per_move_days`, not lapsed by `now`, that
    /// another profile sent, that no block stands between (either way) and whose seeker is active;
    /// `None` when there is none. Claims nothing and locks nothing.
    pub async fn daily_seek_peek(
        &mut self,
        mode: QueueMode,
        per_move_days: i32,
        me: &str,
        now: i64,
    ) -> StoreResult<Option<DailyInviteRow>> {
        dispatch!(self, daily_seek_peek(mode, per_move_days, me, now))
    }

    /// R5440000, §9.13: `me` takes the seek `seek_id`, moving it to `paired`, naming `match_id`, and
    /// answers it as it now stands, only if it still fits what `daily_seek_peek` reads (open, not
    /// lapsed by `now`, of `mode` and `per_move_days`, another profile's, no block either way, an
    /// active seeker); `None` when it no longer does. Of two claims of one seek the second is refused
    /// (Postgres: it waits on the first's row, then finds the seek no longer open).
    pub async fn daily_seek_claim(
        &mut self,
        seek_id: &str,
        mode: QueueMode,
        per_move_days: i32,
        me: &str,
        match_id: &str,
        now: i64,
    ) -> StoreResult<Option<DailyInviteRow>> {
        dispatch!(
            self,
            daily_seek_claim(seek_id, mode, per_move_days, me, match_id, now)
        )
    }

    /// §9.13, the sweep: every open invite lapsed by `now` (`expires_at <= now`) moved to `expired`;
    /// answers them, oldest first.
    pub async fn daily_invites_expire(&mut self, now: i64) -> StoreResult<Vec<DailyInviteRow>> {
        dispatch!(self, daily_invites_expire(now))
    }

    /// R4390000: deletes every daily invite, challenge or seek, whose `expires_at <= now`, whatever
    /// its state; answers how many.
    pub async fn daily_invites_purge(&mut self, now: i64) -> StoreResult<i64> {
        dispatch!(self, daily_invites_purge(now))
    }

    /// R4691000: when the next invite lapses, whatever its state (the sweep deletes it then,
    /// R4390000): the least `expires_at`, or `None` while there is none.
    pub async fn daily_invites_next_lapse(&mut self) -> StoreResult<Option<i64>> {
        dispatch!(self, daily_invites_next_lapse())
    }

    // daily notices

    /// §9.13: the account's notice settings. A missing row is written first, with the defaults:
    /// email on, a fresh unsubscribe token, never emailed or pushed.
    pub async fn daily_notify_get(&mut self, profile_id: &str) -> StoreResult<DailyNotifyRow> {
        dispatch!(self, daily_notify_get(profile_id))
    }

    /// §9.13: sets whether the account is emailed (writing the row with the defaults first, when it
    /// has none) and answers the row.
    pub async fn daily_notify_put(
        &mut self,
        profile_id: &str,
        email_on: bool,
    ) -> StoreResult<DailyNotifyRow> {
        dispatch!(self, daily_notify_put(profile_id, email_on))
    }

    /// §9.13: the account was emailed at `email_at` and pushed at `push_at`; each `Some` is written,
    /// each `None` left as it was (the row written with the defaults first, when it has none).
    pub async fn daily_notify_sent(
        &mut self,
        profile_id: &str,
        email_at: Option<i64>,
        push_at: Option<i64>,
    ) -> StoreResult<()> {
        dispatch!(self, daily_notify_sent(profile_id, email_at, push_at))
    }

    /// §9.13, RFC 8058: turns email off for the account whose unsubscribe token is `token`. False
    /// for a token no row holds, a malformed one among them; true for a known one, off already or not.
    pub async fn daily_notify_unsubscribe(&mut self, token: &str) -> StoreResult<bool> {
        dispatch!(self, daily_notify_unsubscribe(token))
    }

    // the player mail's days

    /// §9.13, #3843: takes one of the `cap` "your move" emails of the UTC day starting at `day`
    /// (`utc_day_bounds(..).0`): true when one was left, false once all are taken and for a `cap` of 0
    /// or below. One statement, so two senders at once never take more than `cap` between them.
    pub async fn daily_email_claim(&mut self, day: i64, cap: i32) -> StoreResult<bool> {
        dispatch!(self, daily_email_claim(day, cap))
    }

    /// §9.13, #3843: gives back one email [`Tx::daily_email_claim`] took on `day`, for a send that
    /// failed; never below 0.
    pub async fn daily_email_release(&mut self, day: i64) -> StoreResult<()> {
        dispatch!(self, daily_email_release(day))
    }

    // push subscriptions

    /// §9.13: keeps the subscription. A row already under its endpoint keeps its id and takes the
    /// rest of `row` (its account, keys and time), so a browser re-subscribing is one row.
    pub async fn push_subs_add(&mut self, row: &PushSubRow) -> StoreResult<()> {
        dispatch!(self, push_subs_add(row))
    }

    /// The account's subscriptions, oldest first (the id breaking a tie).
    pub async fn push_subs_of(&mut self, profile_id: &str) -> StoreResult<Vec<PushSubRow>> {
        dispatch!(self, push_subs_of(profile_id))
    }

    /// Deletes the subscription under `endpoint`: with `Some(profile_id)` only while it is that
    /// account's (a client's own unsubscribe), with `None` whoever's it is (the push service said
    /// it is gone). False when nothing went.
    pub async fn push_subs_delete(&mut self, endpoint: &str, profile_id: Option<&str>) -> StoreResult<bool> {
        dispatch!(self, push_subs_delete(endpoint, profile_id))
    }
}
