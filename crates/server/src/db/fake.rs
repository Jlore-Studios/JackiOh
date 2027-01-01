//! The in-memory store (SURFACE §11.1, §11.2) behind `Db::Fake`, for the unit tests and `E2E=1` (BUILD M8's
//! end-to-end mode, [`create_e2e_store`]), reseeded at boot (R144); `src/env.rs` refuses `E2E` in production.
//!
//! Strict wherever Postgres is (SPEC §9.4, §9.5), or a real bug would pass: a transaction snapshots every
//! table, restores it unless committed and runs alone; `redeem` runs §9.4's six steps; claims are
//! single-shot (§9.4 step 6, §9.5); the log is append-only (§9.3, R776000); one open ticket per profile; so
//! for decks, trios, series, tutorial, settings, deck versions, ranked (R608, R611) and game records.
//!
//! R111 IS A DATABASE TRIGGER, so `profiles_set_status` carries it (SPEC §11 R111). Each store method is a
//! synchronous free function of the same name, taking the transaction first.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use indexmap::{IndexMap, IndexSet};
use serde_json::Value;
use tokio::sync::{Mutex, MutexGuard};

use jackioh_engine::FormatPick;
use jackioh_engine::wire::PlayerId;
use jackioh_engine::wire::stats::{
    CardStatsFilter, CardTotal, DEV_RECORD_ID_PREFIX, GameRecord, GameSource, ListTotal, PilotFilter,
    StatsTotals, TotalsKey, record_matches,
};

use crate::api::collection::{LAUNCH_COPIES, LAUNCH_GRANT_REASON};
use crate::bots::cosmetics::BotCosmetics;
use crate::config::PersonaName;
use crate::config::{
    CODE_ATTEMPT_WINDOW_SECONDS, CODE_ATTEMPTS_PER_IP_PER_HOUR, CODE_ATTEMPTS_PER_PROFILE_PER_HOUR,
    DEVICE_USERNAME_BASE, MIN_ACCOUNT_AGE_YEARS, RATING_DEVIATION_START, RATING_START,
    RATING_VOLATILITY_START, STARTER_CARDS, TERMS_VERSION, USERNAME_DEFAULT_BASE,
};
use crate::db::store::{
    ActionTimingRow, BatchFolded, BotDeck, BotRating, BotRow, BotState, CardFiling, CardRows, CardRowsByKey,
    CodeAttempt, CodeAttemptResult, CollectionEntry, CollectionGrant, ConsentRow, Db, DeckVersion,
    DeckVersionOutcome, EmoteEventRow, FacePatch, FavoriteCard, FoldedRecords, FrozenTrio, FunStats,
    GameRecordQuery, InviteCluster, InviteCode, LastBoardEntry, LastBoardKind, LoadoutSample, MatchActionRow,
    MatchCheckpointRow, MatchClocks, MatchPhase, MatchPortraits, MatchRow, MatchSeats, MatchSignalRow,
    MatchStatus, NewBot, PlayTelemetry, PlayerSettingsLimits, PlayerSettingsMergeInput,
    PlayerSettingsMergeOutcome, PlayerSettingsRow, PlayerStatsListOptions, PlayerStatsRow, Profile,
    ProfileCreateInput, ProfileKind, ProfileRecord, ProfileStatus, PublicPlayerSummary, QueueMode,
    QueueReadout, RatedGameRow, RecentGame, RedeemInviteCodeInput, RedeemResult, ReplayCursor, ReplayListRow,
    ReplayPageOpen, ReplayRow, ResultRow, RetentionPurgeInput, RetentionPurgeResult, Room, SavedDeck,
    SavedTrio, Season, SeasonStanding, SeatedProfile, SeriesRow, SeriesStatus, SignalOutcomeRow,
    StatsAnswerRow, StatsRows, StatsTotalsQuery, StoreError, TermsAcceptanceRow, TermsSource, Ticket,
    TicketStatus, TicketWait, TrioUpsertOutcome, TutorialMergeInput, TutorialMergeOutcome,
    TutorialProgressRow, UnreadableGameRecord, UpsertOutcome, UsernameClaim, UsernameClaimOutcome,
    add_card_total, deck_version_step, rollable, thin_stats, totals_read,
};
use crate::ranked::board::counts;
use crate::ranked::glicko2::Glicko;
use crate::ranked::ladder::{Ladder, PlacedCounts, SeasonRank};
use crate::ranked::season::{ResetChange, ResetPlayer};
use crate::username::{handle_key, username_key};

// The tables

/// `public.collection`: a profile's quantity of one card.
#[derive(serde::Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CollectionRow {
    pub profile_id: String,
    pub card_id: String,
    pub quantity: i64,
}

/// `public.game_records`' ledger: written when, folded or not (R1044000, R1044001).
#[derive(Clone, Debug, PartialEq)]
pub struct GameRecordLedgerRow {
    pub recorded_at: i64,
    pub folded: bool,
}

/// `public.last_boards`: one per profile and kind (R565).
#[derive(serde::Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LastBoardRow {
    pub profile_id: String,
    pub kind: LastBoardKind,
    pub board: Vec<LastBoardEntry>,
}

/// `public.player_stats` (R639, R654).
#[derive(Clone, Debug, PartialEq)]
pub struct PlayerStatsTableRow {
    pub profile_id: String,
    pub stats: IndexMap<String, Value>,
    pub is_private: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

/// `public.age_checks` (R757000).
#[derive(Clone, Debug, PartialEq)]
pub struct AgeCheckTableRow {
    pub profile_id: String,
    pub min_age: i32,
    pub passed_at: i64,
}

/// `public.terms_acceptances` (R757001): one version an account agreed to.
#[derive(Clone, Debug, PartialEq)]
pub struct TermsAcceptanceTableRow {
    pub profile_id: String,
    pub version: String,
    pub source: TermsSource,
    pub accepted_at: i64,
}

/// `public.bots` (R1453, R1454, R1452), beside the bot's profile.
#[derive(Clone, Debug, PartialEq)]
pub struct BotTableRow {
    pub profile_id: String,
    pub strength: usize,
    pub speed: f64,
    pub persona: PersonaName,
    pub active_from_hour: i32,
    pub active_hours: i32,
    pub decks: Vec<BotDeck>,
    pub decks_catalog_version: Option<String>,
    /// R641000: its Conquest trio and the catalog version it was dealt for.
    pub trio: Option<FrozenTrio>,
    pub trio_catalog_version: Option<String>,
    pub retired_at: Option<i64>,
    /// R1555000: grinding now, and its grinding wins since the last step.
    pub grinding: bool,
    pub grind_wins: i32,
    /// R1834005: its wardrobe and picks.
    pub cosmetics: Option<BotCosmetics>,
}

/// R1450: a reserved id (`tickets_claim_pair`) and its claim time, Postgres's `open` row's `ceiling_at`.
#[derive(Clone, Debug, PartialEq)]
pub struct ReservedMatch {
    pub match_id: String,
    pub claimed_at: i64,
}

/// Every table, public for tests' asserts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FakeTables {
    pub profiles: Vec<Profile>,
    pub codes: Vec<InviteCode>,
    pub attempts: Vec<CodeAttempt>,
    pub collection: Vec<CollectionRow>,
    pub grants: Vec<CollectionGrant>,
    pub decks: Vec<SavedDeck>,
    pub trios: Vec<SavedTrio>,
    // R2100000: `public.deck_versions`.
    pub deck_versions: Vec<DeckVersion>,
    pub series: Vec<SeriesRow>,
    pub matches: Vec<MatchRow>,
    pub match_actions: Vec<MatchActionRow>,
    // `public.match_checkpoints`: at most one per live match.
    pub match_checkpoints: Vec<MatchCheckpointRow>,
    pub rooms: Vec<Room>,
    pub reserved: Vec<ReservedMatch>,
    pub tickets: Vec<Ticket>,
    /// R640002: `tickets.claimed_at`, by ticket id.
    pub ticket_claims: IndexMap<String, i64>,
    pub results: Vec<ResultRow>,
    // R320's `public.tutorial_progress`: one row per profile.
    pub tutorial: Vec<TutorialProgressRow>,
    // R633's `public.player_settings`: one row per profile.
    pub player_settings: Vec<PlayerSettingsRow>,
    pub last_boards: Vec<LastBoardRow>,
    pub player_stats: Vec<PlayerStatsTableRow>,
    // R376's `public.game_records`; R1044001: a purged record stays, emptied, as does its ledger row.
    pub game_records: Vec<GameRecord>,
    // R1044000, R1044001: each record id ever written, when, and whether folded.
    pub game_record_ledger: IndexMap<String, GameRecordLedgerRow>,
    // R1715000: by id, why a row's detail does not read (an older format); only tests plant one.
    pub unreadable_game_records: IndexMap<String, String>,
    // R1044000: Postgres's three totals tables in one, copied only on a write (#8053).
    pub stats_totals: Arc<StatsTotals>,
    // R5368000 (`public.card_rollups`): rolled versions' card totals, in their play version's, with drills.
    pub stats_rollups: IndexMap<TotalsKey, IndexMap<String, CardTotal>>,
    // R5368000 (`public.card_thin_tallies`): each rolled version's breakdowns alone (`thin_stats`).
    pub stats_thin: IndexMap<TotalsKey, IndexMap<String, CardTotal>>,
    // R1976000 (`public.game_record_batches`): each totals-only file folded, by SHA-256, and its count.
    pub game_record_batches: IndexMap<String, usize>,
    // R5364000 (`public.stats_totals_generation`): bumped by each fold into `stats_totals`.
    pub stats_totals_generation: i64,
    // R5364000 (`public.stats_answers`): the kept answers, by key.
    pub stats_answers: IndexMap<String, StatsAnswerRow>,
    pub seasons: Vec<Season>,
    pub season_ranks: Vec<SeasonRank>,
    pub bots: Vec<BotRating>,
    pub rated_games: Vec<RatedGameRow>,
    // The three tables R1442 adds, keyed by match and seat.
    pub action_timings: Vec<ActionTimingRow>,
    pub emote_events: Vec<EmoteEventRow>,
    pub match_signals: Vec<MatchSignalRow>,
    pub ladder_bots: Vec<BotTableRow>,
    // R757000, R757001: one age check per profile, one acceptance per profile and version.
    pub age_checks: Vec<AgeCheckTableRow>,
    pub terms_acceptances: Vec<TermsAcceptanceTableRow>,
    pub social: SocialTables,
    /// R9898000: the profiles whose `synthetic` is set (migration 0140).
    pub synthetic: IndexSet<String>,
    // Shared replays; friendships and blocks are `social`'s.
    pub replay_shares: Vec<ReplayShare>,
    /// Duos co-op (Fullsend SPEC S6); store methods in `crate::duos::store`.
    pub duos: crate::duos::store::DuosTables,
    pub battlegrounds: crate::battlegrounds::store::BgTables,
    /// Private lobbies (R3730000); store methods in `crate::lobby::store`.
    pub lobbies: Vec<crate::lobby::store::Lobby>,
    /// Economy (SPEC §14, §14.11); store methods in `crate::economy::store`.
    pub economy: crate::economy::store::EconomyTables,
    /// The dev dashboard; store methods in `crate::admin::store`.
    pub admin: crate::admin::store::AdminTables,
    /// R1523000: `app.seat_epoch`'s one row (0 in an empty store).
    pub seat_epoch: i64,
    /// Daily games (SPEC §9.13).
    pub daily: DailyTables,
    /// The notification feed (R4039000); store methods in `crate::notifications::store`.
    pub notifications: crate::notifications::store::NotificationTables,
    /// R6027000: finished runs counted per day; store methods in `crate::runs`.
    pub runs: crate::runs::RunTables,
    /// R8356000: migration 0124's puzzles, attempts and players; store methods in `crate::puzzles::store`.
    pub puzzles: crate::puzzles::store::PuzzleTables,
    /// R10417000: `public.device_accounts`; store methods in `crate::device_accounts::store`.
    pub device_accounts: Vec<crate::device_accounts::store::DeviceAccount>,
    /// R10639000: `public.guest_places`, by the same store.
    pub guest_places: Vec<crate::device_accounts::store::GuestPlace>,
    /// SPEC §9.14: `public.bot_tokens`; store methods in `crate::bot_api::store`.
    pub bot_tokens: Vec<crate::bot_api::store::BotToken>,
    /// What Postgres keeps as each ledger row's `bot_token_id`: rows a token's transactions wrote.
    pub bot_ledger_stamps: Vec<BotLedgerStamp>,
    /// R7859005: `public.bot_conduct`, in insert order; store methods in `crate::bot_api::store`.
    pub bot_conduct: Vec<crate::bot_api::store::BotConductRow>,
    /// R7860012: 0119's columns of `public.bot_tokens` (its `standing` stays on the token), by token.
    pub bot_standings: Vec<crate::bot_api::store::FakeBotStanding>,
    /// R7860010: `public.bot_hour_counts`.
    pub bot_hour_counts: Vec<crate::bot_api::store::BotHourCountsRow>,
    /// R7861003: `public.bot_arena_matches`; store methods in `crate::bot_api::arena_store`.
    pub bot_arena_matches: Vec<crate::bot_api::arena_store::ArenaMatchRow>,
    /// R7861004: `public.bot_arena_tickets`.
    pub bot_arena_tickets: Vec<crate::bot_api::arena_store::ArenaTicketRow>,
    /// R7861007: `public.bot_arena_ratings`.
    pub bot_arena_ratings: Vec<crate::bot_api::arena_store::ArenaRatingRow>,
    /// R7862003: `public.queue_ticket_terms`; store methods in `crate::bot_api::people_store`.
    pub queue_ticket_terms: Vec<crate::bot_api::people_store::QueueTerms>,
    /// R7862009: `public.bot_people_seats`.
    pub bot_people_seats: Vec<crate::bot_api::people_store::PeopleSeatRow>,
    /// R7862004: `public.bot_people_ratings` and `public.bot_people_ranks`.
    pub bot_people_ratings: Vec<crate::bot_api::people_store::PeopleRatingRow>,
    pub bot_people_ranks: Vec<crate::bot_api::people_store::PeopleRankRow>,
    /// R7862007: `public.bot_reports`.
    pub bot_reports: Vec<crate::bot_api::people_store::BotReportRow>,
    /// R7862008: `public.bot_challenges`.
    pub bot_challenges: Vec<crate::bot_api::people_store::BotChallengeRow>,
}

/// `rows` rows of the ledger `table` that one commit of the token `token_id`'s request wrote.
#[derive(Clone, Debug, PartialEq)]
pub struct BotLedgerStamp {
    pub table: &'static str,
    pub token_id: String,
    pub rows: i64,
}

/// Each of `bot_api::store::STAMPED_LEDGERS`' fake rows, counted.
fn ledger_lengths(t: &FakeTables) -> [usize; 11] {
    [
        t.grants.len(),
        t.economy.jlore_grants.len(),
        t.economy.inventory_grants.len(),
        t.economy.counter_grants.len(),
        t.economy.track_grants.len(),
        t.economy.quest_grants.len(),
        t.economy.cosmetic_grants.len(),
        t.economy.news_claims.len(),
        t.admin.rating_grants.len(),
        t.economy.fleet_grants.len(),
        t.admin.actions.len(),
    ]
}

pub fn empty_tables() -> FakeTables {
    FakeTables::default()
}

/// Epoch milliseconds; a test on a virtual clock hands its own.
pub type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;

/// Fault injection: called with the method's name (`"decks.list"`, `"redeem"`, …) before each operation;
/// an `Err` fails it and rolls it back.
pub type OnCall = Arc<dyn Fn(&str) -> Result<(), StoreError> + Send + Sync>;

/// A `before_call` hook's verdict.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallOutcome {
    /// The method runs on the tables as the hook left them.
    Proceed,
    /// A compare-and-set (`series.update`) writes nothing and answers `false`; other methods proceed.
    Lose,
}

/// The race seam: called with the method's name and its tables before each operation, inside its
/// transaction; it may change them (a rival writer) or make a compare-and-set lose.
pub type BeforeCall = Arc<dyn Fn(&str, &mut FakeTables) -> CallOutcome + Send + Sync>;

/// The slow-database seam: once armed, the next transaction to begin waits at its door, outside the store's
/// lock, until `go`, while every other one runs.
#[derive(Default)]
pub struct HeldBegin {
    pub armed: std::sync::atomic::AtomicBool,
    pub reached: tokio::sync::Notify,
    pub go: tokio::sync::Notify,
}

/// The wall clock in epoch milliseconds, the default `now`.
pub fn system_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

/// What R111's launch grant reads of the catalog: the non-token, unbanned ids (§9.4 L3, L6).
#[derive(Clone)]
pub struct FakeCatalog {
    pub card_ids: Vec<String>,
    pub is_token: Arc<dyn Fn(&str) -> bool + Send + Sync>,
    pub is_banned: Arc<dyn Fn(&str) -> bool + Send + Sync>,
}

/// The tables, which a transaction snapshots, and the build inputs, which a rollback leaves.
pub struct FakeData {
    pub tables: FakeTables,
    /// `profile-<n>`'s next `n`.
    pub next_profile: u32,
    /// The clock `redeem` and R111's grant read.
    pub now: Clock,
    /// Public, so a test can flip it.
    pub redemption: RedemptionSettings,
    /// Set (`E2E=1`), R111's launch grant runs on `pending → active`.
    pub catalog: Option<FakeCatalog>,
    pub on_call: Option<OnCall>,
    pub before_call: Option<BeforeCall>,
    pub held_begin: Option<Arc<HeldBegin>>,
    /// The ids each `profiles.getMany` was asked for, in call order, as it received them; a test reads
    /// what a batched request held, which the returned rows cannot show.
    pub profile_reads: Vec<Vec<String>>,
    /// How many times each store method ran since the last drain, by its `call` name
    /// (`"results.recentOpponentsMany"`), and how many transactions began. The budget tests drain
    /// these after fixture setup and assert on the measured legs alone.
    pub call_counts: IndexMap<String, usize>,
    pub begin_count: usize,
}

pub struct E2eStoreOptions {
    pub catalog: FakeCatalog,
    pub now: Clock,
    pub redemption: Option<RedemptionSettings>,
}

impl std::fmt::Debug for FakeData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FakeData")
            .field("tables", &self.tables)
            .field("next_profile", &self.next_profile)
            .field(
                "catalog",
                &self.catalog.as_ref().map(|catalog| catalog.card_ids.len()),
            )
            .field("on_call", &self.on_call.is_some())
            .field("before_call", &self.before_call.is_some())
            .finish_non_exhaustive()
    }
}

/// The unit tests' empty store (`Db::fake()`): wall clock, default redemption, no launch grant.
impl Default for FakeData {
    fn default() -> FakeData {
        FakeData::new(Arc::new(system_now), default_redemption_settings(), None)
    }
}

impl FakeData {
    pub fn new(now: Clock, redemption: RedemptionSettings, catalog: Option<FakeCatalog>) -> FakeData {
        FakeData {
            tables: empty_tables(),
            next_profile: 1,
            now,
            redemption,
            catalog,
            on_call: None,
            before_call: None,
            held_begin: None,
            profile_reads: Vec::new(),
            call_counts: IndexMap::new(),
            begin_count: 0,
        }
    }

    /// R144's reseed wipes and rewrites, so each run starts alike; the seat epoch stays, as `app.seat_epoch`
    /// survives Postgres's truncate: a server fences on it from boot (R1523000).
    pub fn reset(&mut self) {
        let seat_epoch = self.tables.seat_epoch;
        self.tables = empty_tables();
        self.tables.seat_epoch = seat_epoch;
        self.next_profile = 1;
        self.call_counts.clear();
        self.begin_count = 0;
    }

    /// Drains the store round-trip counters, answering what ran since the last drain: the per-method
    /// call counts and the transaction begins. Each budget test drains after fixture setup so the
    /// measured legs alone are counted; each test owns its app and store, so no counts leak.
    pub fn take_counts(&mut self) -> (IndexMap<String, usize>, usize) {
        (
            std::mem::take(&mut self.call_counts),
            std::mem::take(&mut self.begin_count),
        )
    }

    /// The append-only grant ledger (§9.4), no store method's read: for the boot log and R111's tests.
    pub fn grants_for(&self, profile_id: &str) -> Vec<CollectionGrant> {
        self.tables
            .grants
            .iter()
            .filter(|grant| grant.profile_id == profile_id)
            .cloned()
            .collect()
    }

    /// R1435: an e2e fixture's fixed username, `base` bare, prompt answered, no cooldown, as `seed-accounts`
    /// names Postgres's; false with no such profile.
    pub fn name_fixture(&mut self, profile_id: &str, base: &str) -> bool {
        let Some(row) = profile_of(&mut self.tables, profile_id) else {
            return false;
        };
        row.username_base = base.to_string();
        row.username_key = username_key(base);
        row.username_tag = None;
        row.username_changed_at = None;
        row.username_prompted = true;
        true
    }

    /// Seeds a profile from camelCase JSON of `Profile`'s fields, all but `id` optional: no `username` takes
    /// the lowest free `Player#n` (R1434), else that base, tagged `usernameTag` or as a claim would be.
    /// `consent` (default true) seeds the age check and `TERMS_VERSION` at `createdAt` (R757000, R757001).
    pub fn seed_profile(&mut self, input: Value) -> Profile {
        let id = input
            .get("id")
            .and_then(Value::as_str)
            .expect("seed_profile needs an id")
            .to_string();
        let text = |key: &str| input.get(key).and_then(Value::as_str).map(str::to_string);
        let number = |key: &str| input.get(key).and_then(Value::as_f64);
        let status = input
            .get("status")
            .map(|value| serde_json::from_value::<ProfileStatus>(value.clone()).expect("a profile status"))
            .unwrap_or(ProfileStatus::Active);
        let kind = input
            .get("kind")
            .map(|value| serde_json::from_value::<ProfileKind>(value.clone()).expect("a profile kind"))
            .unwrap_or_default();
        let (username_base, key, tag) = match text("username") {
            Some(base) => {
                let key = match base.split_once(" @") {
                    Some((_, handle)) => handle_key(handle),
                    None => username_key(&base),
                };
                let tag = match input.get("usernameTag").and_then(Value::as_i64) {
                    Some(tag) => Some(tag),
                    None => username_tag_for(&self.tables.profiles, &id, &key),
                };
                (base, key, tag)
            }
            None => default_username(&self.tables.profiles, kind),
        };
        let profile = Profile {
            id: id.clone(),
            kind,
            user_id: text("userId").unwrap_or_else(|| format!("user-{id}")),
            email: text("email").unwrap_or_else(|| format!("{id}@example.test")),
            username_base,
            username_key: key,
            username_tag: tag,
            username_changed_at: input.get("usernameChangedAt").and_then(Value::as_i64),
            username_prompted: input
                .get("usernamePrompted")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            status,
            rating: number("rating").unwrap_or(RATING_START),
            rating_deviation: number("ratingDeviation").unwrap_or(RATING_DEVIATION_START),
            rating_volatility: number("ratingVolatility").unwrap_or(RATING_VOLATILITY_START),
            random_rating: number("randomRating").unwrap_or(RATING_START),
            random_rating_deviation: number("randomRatingDeviation").unwrap_or(RATING_DEVIATION_START),
            random_rating_volatility: number("randomRatingVolatility").unwrap_or(RATING_VOLATILITY_START),
            jlards_rating: number("jlardsRating").unwrap_or(RATING_START),
            jlards_rating_deviation: number("jlardsRatingDeviation").unwrap_or(RATING_DEVIATION_START),
            jlards_rating_volatility: number("jlardsRatingVolatility").unwrap_or(RATING_VOLATILITY_START),
            in_match_id: text("inMatchId"),
            created_at: input.get("createdAt").and_then(Value::as_i64).unwrap_or(0),
            activated: status == ProfileStatus::Active,
            picture: text("picture"),
            frame: text("frame"),
        };
        if input.get("consent").and_then(Value::as_bool).unwrap_or(true) {
            self.tables.age_checks.push(AgeCheckTableRow {
                profile_id: id.clone(),
                min_age: MIN_ACCOUNT_AGE_YEARS,
                passed_at: profile.created_at,
            });
            self.tables.terms_acceptances.push(TermsAcceptanceTableRow {
                profile_id: id.clone(),
                version: TERMS_VERSION.to_string(),
                source: TermsSource::Signup,
                accepted_at: profile.created_at,
            });
        }
        self.tables.profiles.push(profile.clone());
        self.next_profile += 1;
        profile
    }
}

/// The `E2E=1` server's store, with R111's launch grant.
pub fn create_e2e_store(options: E2eStoreOptions) -> Db {
    let redemption = options.redemption.unwrap_or_else(default_redemption_settings);
    Db::Fake(Arc::new(Mutex::new(FakeData::new(
        options.now,
        redemption,
        Some(options.catalog),
    ))))
}

// Transactions

/// One transaction: the lock, held until it ends, and the snapshot taken at begin. Dropped without
/// [`commit`], it puts the snapshot back.
pub struct FakeTx<'a> {
    guard: MutexGuard<'a, FakeData>,
    snapshot: Option<Box<FakeTables>>,
    bot_token: Option<String>,
}

impl<'a> FakeTx<'a> {
    /// A transaction over a held lock, snapshotting the tables as they are.
    pub fn new(guard: MutexGuard<'a, FakeData>) -> FakeTx<'a> {
        let snapshot = Some(Box::new(guard.tables.clone()));
        FakeTx {
            guard,
            snapshot,
            bot_token: None,
        }
    }

    /// `Tx::bot_tokens_stamp`: the commit stamps the ledger rows written since begin.
    pub fn stamp_bot_token(&mut self, token_id: &str) {
        self.bot_token = Some(token_id.to_string());
    }

    pub fn tables(&mut self) -> &mut FakeTables {
        &mut self.guard.tables
    }
}

impl std::fmt::Debug for FakeTx<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FakeTx")
            .field("committed", &self.snapshot.is_none())
            .finish_non_exhaustive()
    }
}

impl Drop for FakeTx<'_> {
    fn drop(&mut self) {
        if let Some(snapshot) = self.snapshot.take() {
            self.guard.tables = *snapshot;
        }
    }
}

/// `Db::begin`: wait for the lock, then snapshot every table.
pub async fn begin(data: &Arc<Mutex<FakeData>>) -> FakeTx<'_> {
    let guard = data.lock().await;
    let held = guard
        .held_begin
        .clone()
        .filter(|held| held.armed.swap(false, std::sync::atomic::Ordering::SeqCst));
    let mut guard = match held {
        None => guard,
        Some(held) => {
            drop(guard);
            held.reached.notify_one();
            held.go.notified().await;
            data.lock().await
        }
    };
    guard.begin_count += 1;
    FakeTx::new(guard)
}

/// `Tx::commit`: keep what was written and let the next one in.
pub fn commit(mut f: FakeTx<'_>) {
    let snapshot = f.snapshot.take();
    if let (Some(token_id), Some(before)) = (f.bot_token.take(), snapshot) {
        let tables = &mut f.guard.tables;
        let grown = ledger_lengths(&before)
            .into_iter()
            .zip(ledger_lengths(tables))
            .zip(crate::bot_api::store::STAMPED_LEDGERS);
        for ((before, after), table) in grown {
            if after > before {
                tables.bot_ledger_stamps.push(BotLedgerStamp {
                    table,
                    token_id: token_id.clone(),
                    rows: (after - before) as i64,
                });
            }
        }
    }
}

/// Charges `method` to `on_call`, then runs `before_call`, if set; the admin, duos and economy fakes' too.
/// The count lands in `call_cas`, so the two direct compare-and-set callers count as well.
pub(crate) fn call(f: &mut FakeTx<'_>, method: &str) -> Result<(), StoreError> {
    call_cas(f, method).map(|_| ())
}

/// `call` for a compare-and-set, which the race hook may make lose.
fn call_cas(f: &mut FakeTx<'_>, method: &str) -> Result<CallOutcome, StoreError> {
    *f.guard.call_counts.entry(method.to_string()).or_insert(0) += 1;
    if let Some(hook) = f.guard.on_call.clone() {
        hook(method)?;
    }
    Ok(match f.guard.before_call.clone() {
        Some(hook) => hook(method, &mut f.guard.tables),
        None => CallOutcome::Proceed,
    })
}

fn duplicate_result(match_id: &str) -> StoreError {
    StoreError::Duplicate(match_id.to_string())
}

// SPEC §9.4's redemption, in memory (`redeem`)

/// What `app.redeem_invite_code` reads that no port method reaches, and §9.4's three numbers. Defaults are
/// `src/config.rs`'s, as `default_limits()` copies them, so fixture and deployment agree.
#[derive(Clone)]
pub struct RedemptionSettings {
    /// §9.4 step 2: "more than 5 attempts in the last hour".
    pub attempts_per_profile_per_hour: i64,
    /// §9.4 step 3: "more than 20 failed attempts" (R9578000).
    pub attempts_per_ip_per_hour: i64,
    /// The window both counters are taken over.
    pub attempt_window_ms: i64,
    /// `app.settings.redemption_enabled`, the kill switch the SQL checks before the lookup (`circuit_open`);
    /// a hook, so the store contract can flip it.
    pub enabled: Arc<dyn Fn() -> bool + Send + Sync>,
    /// `auth.users.email_confirmed_at is not null` (§9.4 step 1), not in `Profile` (KNOWN DIVERGENCES). True
    /// by default: BUILD M8's fixture accounts are verified (`src/api/e2e.rs`); R159 refuses others.
    pub email_verified: Arc<dyn Fn(&str) -> bool + Send + Sync>,
}

pub fn default_redemption_settings() -> RedemptionSettings {
    RedemptionSettings {
        attempts_per_profile_per_hour: CODE_ATTEMPTS_PER_PROFILE_PER_HOUR,
        attempts_per_ip_per_hour: CODE_ATTEMPTS_PER_IP_PER_HOUR,
        attempt_window_ms: CODE_ATTEMPT_WINDOW_SECONDS * 1000,
        enabled: Arc::new(|| true),
        email_verified: Arc::new(|_profile_id| true),
    }
}

/// §9.4 step 4's attempt row.
fn log_redeem_attempt(
    f: &mut FakeTx<'_>,
    input: &RedeemInviteCodeInput,
    now: i64,
    result: CodeAttemptResult,
    reason: &str,
) -> Result<(), StoreError> {
    codes_log_attempt(
        f,
        &CodeAttempt {
            profile_id: Some(input.profile_id.clone()),
            ip_hash: input.ip_hash.clone(),
            result,
            reason: reason.to_string(),
            at: now,
        },
    )
}

/// Steps 4 and 5's refusal: log the attempt, answer `invalid_code`.
fn reject_redeem(
    f: &mut FakeTx<'_>,
    input: &RedeemInviteCodeInput,
    now: i64,
    reason: &str,
) -> Result<RedeemResult, StoreError> {
    log_redeem_attempt(f, input, now, CodeAttemptResult::Rejected, reason)?;
    Ok(RedeemResult::InvalidCode)
}

/// SPEC §9.4's redemption over this store's own methods, so `codes_claim`'s single shot and R111's grant
/// hold. Calls run one at a time (the one lock), or one pending profile could spend two codes.
///
/// STRICTER than Postgres, which serializes two redemptions only on what it locks: the profile row (step 1),
/// the IP hash (an advisory lock before step 3) and the code row (step 5); a race this fixture cannot lose
/// still needs `tests/store/redeem_race.rs`.
pub fn redeem(f: &mut FakeTx<'_>, input: &RedeemInviteCodeInput) -> Result<RedeemResult, StoreError> {
    call(f, "redeem")?;
    let settings = f.guard.redemption.clone();
    // Read under the lock, as the database reads its clock inside the transaction.
    let now = (f.guard.now)();
    let profile_id = input.profile_id.as_str();

    // Step 1: one answer for no profile, banned and active, as the SQL's `is distinct from 'pending'`.
    let profile = profiles_get_by_id(f, profile_id)?;
    match profile {
        Some(profile) if profile.status == ProfileStatus::Pending => {}
        _ => return Ok(RedeemResult::NotPending),
    }
    if !(settings.email_verified)(profile_id) {
        return Ok(RedeemResult::EmailUnverified);
    }

    let since = now - settings.attempt_window_ms;

    // Step 2: strictly `>`, and step 4 logs this attempt below, so the SEVENTH is the first refused
    // (`src/config.rs` says why).
    if codes_count_attempts_by_profile(f, profile_id, since)? > settings.attempts_per_profile_per_hour {
        return Ok(RedeemResult::RateLimitedProfile);
    }

    // Step 3: the IP hash's failed attempts (R9578000).
    if codes_count_failed_attempts_by_ip(f, &input.ip_hash, since)? > settings.attempts_per_ip_per_hour {
        return Ok(RedeemResult::RateLimitedIp);
    }

    // The kill switch, where the SQL checks it: after the cheap refusals, before the lookup; unlike steps 2
    // and 3 it logs the attempt (the caller got that far).
    if !(settings.enabled)() {
        log_redeem_attempt(f, input, now, CodeAttemptResult::Rejected, "circuit_open")?;
        return Ok(RedeemResult::CircuitOpen);
    }

    // Steps 4 and 5: log the attempt either way, with its outcome (`log_attempt` cannot change a row); both
    // orders commit alike.

    // A code that could never exist (§9.4's alphabet and length) takes the same path: no oracle.
    let Some(code_hash) = input.code_hash.as_deref() else {
        return reject_redeem(f, input, now, "malformed");
    };

    let Some(code) = codes_find_by_hash(f, code_hash)? else {
        return reject_redeem(f, input, now, "missing");
    };
    if code.revoked {
        return reject_redeem(f, input, now, "revoked");
    }
    if code.expires_at.is_some_and(|expires_at| expires_at <= now) {
        return reject_redeem(f, input, now, "expired");
    }
    if code.uses >= code.max_uses {
        return reject_redeem(f, input, now, "exhausted");
    }

    // Step 6: `claim` is the atomic increment, so false is a code that ran out since the check above.
    if !codes_claim(f, &code.id, now)? {
        return reject_redeem(f, input, now, "exhausted");
    }
    profiles_set_status(f, profile_id, ProfileStatus::Active)?;
    log_redeem_attempt(f, input, now, CodeAttemptResult::Ok, "redeemed")?;
    Ok(RedeemResult::Ok)
}

// R111's trigger

fn profile_of<'t>(tables: &'t mut FakeTables, profile_id: &str) -> Option<&'t mut Profile> {
    tables.profiles.iter_mut().find(|row| row.id == profile_id)
}

/// R1434: the lowest tag from 1 that no profile but `profile_id` holds under `key`.
fn lowest_free_tag(profiles: &[Profile], profile_id: &str, key: &str) -> i64 {
    let held: IndexSet<i64> = profiles
        .iter()
        .filter(|profile| profile.id != profile_id && profile.username_key == key)
        .filter_map(|profile| profile.username_tag)
        .collect();
    (1..).find(|tag| !held.contains(tag)).unwrap_or(1)
}

/// R1434: `Tx::profiles_username_tag_for`, as pg.rs's `USERNAME_TAG_FOR_SQL`.
fn username_tag_for(profiles: &[Profile], profile_id: &str, key: &str) -> Option<i64> {
    let bare_taken = profiles.iter().any(|profile| {
        profile.id != profile_id && profile.username_key == key && profile.username_tag.is_none()
    });
    bare_taken.then(|| lowest_free_tag(profiles, profile_id, key))
}

/// R1434: a new account's lowest free `Player#n`, as `app.assign_default_username`; not in `profiles` yet.
/// R10417000: a device account's `Guest#n`.
fn default_username(profiles: &[Profile], kind: ProfileKind) -> (String, String, Option<i64>) {
    let base = match kind {
        ProfileKind::Device => DEVICE_USERNAME_BASE,
        ProfileKind::Human | ProfileKind::Bot => USERNAME_DEFAULT_BASE,
    };
    let key = username_key(base);
    let tag = lowest_free_tag(profiles, "", &key);
    (base.to_string(), key, Some(tag))
}

fn collection_row<'t>(
    tables: &'t mut FakeTables,
    profile_id: &str,
    card_id: &str,
) -> Option<&'t mut CollectionRow> {
    tables
        .collection
        .iter_mut()
        .find(|row| row.profile_id == profile_id && row.card_id == card_id)
}

/// One copy of each non-token, unbanned starter card (R1310000, `STARTER_CARDS`), as a delta against what
/// the profile owns, writing both tables as `grant_cards` does, so a second activation writes no row; no
/// catalog, no grant.
fn apply_launch_grant(f: &mut FakeTx<'_>, profile_id: &str) {
    let Some(catalog) = f.guard.catalog.clone() else {
        return;
    };
    let at = (f.guard.now)();
    let tables = f.tables();
    let mut quantities: Vec<CollectionEntry> = Vec::new();
    let mut grants: Vec<CollectionGrant> = Vec::new();

    for card_id in &catalog.card_ids {
        if (catalog.is_token)(card_id)
            || (catalog.is_banned)(card_id)
            || !STARTER_CARDS.contains(&card_id.as_str())
        {
            continue;
        }
        let owned = collection_row(tables, profile_id, card_id)
            .map(|row| row.quantity)
            .unwrap_or(0);
        let delta = LAUNCH_COPIES - owned;
        if delta <= 0 {
            continue;
        }
        quantities.push(CollectionEntry {
            card_id: card_id.clone(),
            quantity: owned + delta,
        });
        grants.push(CollectionGrant {
            profile_id: profile_id.to_string(),
            card_id: card_id.clone(),
            delta,
            reason: LAUNCH_GRANT_REASON.to_string(),
            dev: false,
            at,
        });
    }

    if quantities.is_empty() {
        return;
    }
    for entry in &quantities {
        match collection_row(tables, profile_id, &entry.card_id) {
            Some(row) => row.quantity = entry.quantity,
            None => tables.collection.push(CollectionRow {
                profile_id: profile_id.to_string(),
                card_id: entry.card_id.clone(),
                quantity: entry.quantity,
            }),
        }
    }
    tables.grants.extend(grants);
}

pub fn purge_expired(
    f: &mut FakeTx<'_>,
    input: &RetentionPurgeInput,
) -> Result<RetentionPurgeResult, StoreError> {
    call(f, "purgeExpired")?;
    Ok(purge_expired_rows(f.tables(), input))
}

// Profiles

pub fn profiles_get_by_id(f: &mut FakeTx<'_>, profile_id: &str) -> Result<Option<Profile>, StoreError> {
    call(f, "profiles.getById")?;
    Ok(f.tables()
        .profiles
        .iter()
        .find(|row| row.id == profile_id)
        .cloned())
}

pub fn profiles_get_by_user_id(f: &mut FakeTx<'_>, user_id: &str) -> Result<Option<Profile>, StoreError> {
    call(f, "profiles.getByUserId")?;
    Ok(f.tables()
        .profiles
        .iter()
        .find(|profile| profile.user_id == user_id)
        .cloned())
}

pub fn profiles_get_many(f: &mut FakeTx<'_>, profile_ids: &[String]) -> Result<Vec<Profile>, StoreError> {
    call(f, "profiles.getMany")?;
    f.guard.profile_reads.push(profile_ids.to_vec());
    Ok(f.tables()
        .profiles
        .iter()
        .filter(|profile| profile_ids.contains(&profile.id))
        .cloned()
        .collect())
}

/// The transaction's one lock holds every row already.
pub fn profiles_lock_many(f: &mut FakeTx<'_>, profile_ids: &[String]) -> Result<Vec<Profile>, StoreError> {
    call(f, "profiles.lockMany")?;
    let mut rows: Vec<Profile> = f
        .tables()
        .profiles
        .iter()
        .filter(|profile| profile_ids.contains(&profile.id))
        .cloned()
        .collect();
    rows.sort_by(|a, b| by_profile_id(&a.id, &b.id));
    Ok(rows)
}

pub fn profiles_get_by_username(
    f: &mut FakeTx<'_>,
    key: &str,
    tag: Option<i64>,
) -> Result<Option<Profile>, StoreError> {
    call(f, "profiles.getByUsername")?;
    Ok(f.tables()
        .profiles
        .iter()
        .find(|profile| profile.username_key == key && profile.username_tag == tag)
        .cloned())
}

/// R6080000: Postgres's C-collation order is byte order, which `str`'s `Ord` is.
pub fn profiles_search_username(
    f: &mut FakeTx<'_>,
    prefix_key: &str,
    limit: i64,
) -> Result<Vec<Profile>, StoreError> {
    call(f, "profiles.searchUsername")?;
    let mut found: Vec<Profile> = f
        .tables()
        .profiles
        .iter()
        .filter(|profile| profile.kind == ProfileKind::Human && profile.username_key.starts_with(prefix_key))
        .cloned()
        .collect();
    found.sort_by(|a, b| {
        a.username_key
            .cmp(&b.username_key)
            .then_with(|| a.username_tag.unwrap_or(0).cmp(&b.username_tag.unwrap_or(0)))
    });
    found.truncate(usize::try_from(limit).unwrap_or(0));
    Ok(found)
}

pub fn profiles_create(f: &mut FakeTx<'_>, input: &ProfileCreateInput) -> Result<Profile, StoreError> {
    call(f, "profiles.create")?;
    if f.tables()
        .profiles
        .iter()
        .any(|profile| profile.user_id == input.user_id)
    {
        return Err(StoreError::from(format!(
            "profiles.user_id is unique: {} already has a profile",
            input.user_id
        )));
    }
    // §9.4: an account exists once auth says so, pending until it redeems a code (`resolve_caller`).
    let n = f.guard.next_profile;
    let profile = Profile {
        user_id: input.user_id.clone(),
        email: input.email.clone(),
        ..new_profile(
            f,
            &format!("profile-{n}"),
            ProfileKind::Human,
            input.rating,
            input.at,
        )
    };
    f.guard.next_profile += 1;
    f.tables().profiles.push(profile.clone());
    Ok(profile)
}

/// A new account's row, not yet in the table: pending, named, with no email.
pub(crate) fn new_profile(f: &mut FakeTx<'_>, id: &str, kind: ProfileKind, rating: f64, at: i64) -> Profile {
    let (username_base, key, tag) = default_username(&f.tables().profiles, kind);
    Profile {
        id: id.to_string(),
        kind,
        user_id: id.to_string(),
        email: String::new(),
        username_base,
        username_key: key,
        username_tag: tag,
        username_changed_at: None,
        username_prompted: false,
        status: ProfileStatus::Pending,
        rating,
        rating_deviation: RATING_DEVIATION_START,
        rating_volatility: RATING_VOLATILITY_START,
        random_rating: rating,
        random_rating_deviation: RATING_DEVIATION_START,
        random_rating_volatility: RATING_VOLATILITY_START,
        jlards_rating: rating,
        jlards_rating_deviation: RATING_DEVIATION_START,
        jlards_rating_volatility: RATING_VOLATILITY_START,
        in_match_id: None,
        created_at: at,
        activated: false,
        picture: None,
        frame: None,
    }
}

pub fn profiles_set_face(f: &mut FakeTx<'_>, profile_id: &str, patch: &FacePatch) -> Result<(), StoreError> {
    call(f, "profiles.setFace")?;
    let Some(row) = profile_of(f.tables(), profile_id) else {
        return Err(StoreError::from(format!("no profile {profile_id}")));
    };
    if let Some(picture) = &patch.picture {
        row.picture.clone_from(picture);
    }
    if let Some(frame) = &patch.frame {
        row.frame.clone_from(frame);
    }
    Ok(())
}

pub fn profiles_set_status(
    f: &mut FakeTx<'_>,
    profile_id: &str,
    status: ProfileStatus,
) -> Result<(), StoreError> {
    call(f, "profiles.setStatus")?;
    let Some(row) = profile_of(f.tables(), profile_id) else {
        return Err(StoreError::from(format!("no profile {profile_id}")));
    };
    let was_pending = row.status == ProfileStatus::Pending;
    let banned_now = row.status != ProfileStatus::Banned && status == ProfileStatus::Banned;
    row.status = status;
    row.activated |= status == ProfileStatus::Active;
    // R7858004: migration 0117's trigger: a ban revokes every live token.
    if banned_now {
        let at = (f.guard.now)();
        for token in f.tables().bot_tokens.iter_mut() {
            if token.profile_id == profile_id {
                token.revoked_at.get_or_insert(at);
            }
        }
    }
    // R111: the trigger fires on `pending → active` only.
    if was_pending && status == ProfileStatus::Active {
        apply_launch_grant(f, profile_id);
    }
    Ok(())
}

/// R603, R2778000: as `Tx::profiles_set_glicko`.
pub fn profiles_set_glicko(
    f: &mut FakeTx<'_>,
    profile_id: &str,
    ladder: Ladder,
    glicko: &Glicko,
) -> Result<(), StoreError> {
    call(f, "profiles.setGlicko")?;
    let Some(row) = profile_of(f.tables(), profile_id) else {
        return Err(StoreError::from(format!("no profile {profile_id}")));
    };
    set_glicko_on(row, ladder, glicko);
    Ok(())
}

fn set_glicko_on(row: &mut Profile, ladder: Ladder, glicko: &Glicko) {
    match ladder {
        Ladder::Constructed => {
            row.rating = glicko.rating;
            row.rating_deviation = glicko.deviation;
            row.rating_volatility = glicko.volatility;
        }
        Ladder::Random => {
            row.random_rating = glicko.rating;
            row.random_rating_deviation = glicko.deviation;
            row.random_rating_volatility = glicko.volatility;
        }
        Ladder::Jlards => {
            row.jlards_rating = glicko.rating;
            row.jlards_rating_deviation = glicko.deviation;
            row.jlards_rating_volatility = glicko.volatility;
        }
    }
}

pub fn profiles_username_tag_for(
    f: &mut FakeTx<'_>,
    profile_id: &str,
    key: &str,
) -> Result<Option<i64>, StoreError> {
    call(f, "profiles.usernameTagFor")?;
    Ok(username_tag_for(&f.tables().profiles, profile_id, key))
}

pub fn profiles_default_username_tag(f: &mut FakeTx<'_>) -> Result<i64, StoreError> {
    call(f, "profiles.defaultUsernameTag")?;
    let key = username_key(USERNAME_DEFAULT_BASE);
    Ok(lowest_free_tag(&f.tables().profiles, "", &key))
}

/// R1434, R1435: the store's one lock stands in for Postgres's lock on the key.
pub fn profiles_claim_username(
    f: &mut FakeTx<'_>,
    claim: &UsernameClaim,
) -> Result<UsernameClaimOutcome, StoreError> {
    call(f, "profiles.claimUsername")?;
    let profile_id = claim.profile_id.as_str();
    let Some(row) = f.tables().profiles.iter().find(|row| row.id == profile_id) else {
        return Err(StoreError::from(format!("no profile {profile_id}")));
    };
    if let Some(changed_at) = row.username_changed_at {
        let next_change_at = changed_at + claim.cooldown_ms;
        if next_change_at > claim.at {
            return Ok(UsernameClaimOutcome::Cooldown { next_change_at });
        }
    }
    let tag = username_tag_for(&f.tables().profiles, profile_id, &claim.key);
    if tag != claim.expected_tag {
        return Ok(UsernameClaimOutcome::Changed { tag });
    }
    let Some(row) = profile_of(f.tables(), profile_id) else {
        return Err(StoreError::from(format!("no profile {profile_id}")));
    };
    row.username_base = claim.base.clone();
    row.username_key = claim.key.clone();
    row.username_tag = tag;
    row.username_changed_at = Some(claim.at);
    row.username_prompted = true;
    Ok(UsernameClaimOutcome::Claimed { tag })
}

pub fn profiles_answer_username_prompt(f: &mut FakeTx<'_>, profile_id: &str) -> Result<(), StoreError> {
    call(f, "profiles.answerUsernamePrompt")?;
    let Some(row) = profile_of(f.tables(), profile_id) else {
        return Err(StoreError::from(format!("no profile {profile_id}")));
    };
    row.username_prompted = true;
    Ok(())
}

/// Postgres's compare-and-set (R890000), via `call_cas` so a race hook's `CallOutcome::Lose` loses it.
pub fn profiles_set_in_match(
    f: &mut FakeTx<'_>,
    profile_id: &str,
    match_id: Option<&str>,
) -> Result<bool, StoreError> {
    if call_cas(f, "profiles.setInMatch")? == CallOutcome::Lose {
        return Ok(false);
    }
    let Some(row) = profile_of(f.tables(), profile_id) else {
        return Err(StoreError::from(format!("no profile {profile_id}")));
    };
    if match_id.is_some() && row.in_match_id.is_some() {
        return Ok(false);
    }
    row.in_match_id = match_id.map(str::to_string);
    Ok(true)
}

/// R890000, R1896000: as `Tx::profiles_clear_in_match`.
pub fn profiles_clear_in_match(
    f: &mut FakeTx<'_>,
    profile_id: &str,
    match_id: &str,
) -> Result<(), StoreError> {
    call(f, "profiles.clearInMatch")?;
    if let Some(row) = profile_of(f.tables(), profile_id)
        && row.in_match_id.as_deref() == Some(match_id)
    {
        row.in_match_id = None;
    }
    Ok(())
}

pub fn profiles_seated(f: &mut FakeTx<'_>) -> Result<Vec<SeatedProfile>, StoreError> {
    call(f, "profiles.seated")?;
    let mut rows: Vec<SeatedProfile> = f
        .tables()
        .profiles
        .iter()
        .filter_map(|profile| {
            profile.in_match_id.as_ref().map(|match_id| SeatedProfile {
                profile_id: profile.id.clone(),
                match_id: match_id.clone(),
            })
        })
        .collect();
    rows.sort_by(|a, b| by_profile_id(&a.profile_id, &b.profile_id));
    Ok(rows)
}

/// (R264): those named in a match, in order.
pub fn profiles_in_match(f: &mut FakeTx<'_>, profile_ids: &[String]) -> Result<Vec<String>, StoreError> {
    call(f, "profiles.inMatch")?;
    let tables = f.tables();
    Ok(profile_ids
        .iter()
        .filter(|id| {
            tables
                .profiles
                .iter()
                .any(|profile| &profile.id == *id && profile.in_match_id.is_some())
        })
        .cloned()
        .collect())
}

/// R1523000: the one lock keeps a bump out mid-claim; a claim begun after one sees it, as in Postgres.
pub fn seats_fence(f: &mut FakeTx<'_>, epoch: i64) -> Result<(), StoreError> {
    call(f, "seats.fence")?;
    if f.tables().seat_epoch == epoch {
        Ok(())
    } else {
        Err(StoreError::Fenced)
    }
}

pub fn seats_bump_epoch(f: &mut FakeTx<'_>) -> Result<i64, StoreError> {
    call(f, "seats.bumpEpoch")?;
    let tables = f.tables();
    tables.seat_epoch += 1;
    Ok(tables.seat_epoch)
}

/// [`remove_profile_rows`], first refusing a profile in a live co-op match or a live match's seat, as
/// Postgres (R1497000, R8923000).
pub fn profiles_remove(f: &mut FakeTx<'_>, profile_id: &str) -> Result<bool, StoreError> {
    call(f, "profiles.remove")?;
    let tables = f.tables();
    if tables.profiles.iter().any(|row| row.id == profile_id) {
        crate::duos::store::refuse_live_seat(&tables.duos, profile_id)?;
        crate::battlegrounds::store::refuse_live_seat(&tables.battlegrounds, profile_id)?;
        refuse_live_match_seat(tables, profile_id)?;
    }
    Ok(remove_profile_rows(tables, profile_id))
}

// Invite codes (§9.4)

pub fn codes_insert(f: &mut FakeTx<'_>, code: &InviteCode) -> Result<(), StoreError> {
    call(f, "codes.insert")?;
    if f.tables().codes.iter().any(|row| row.code_hash == code.code_hash) {
        return Err(StoreError::from("invite_codes.code_hash is unique".to_string()));
    }
    f.tables().codes.push(code.clone());
    Ok(())
}

pub fn codes_find_by_hash(f: &mut FakeTx<'_>, code_hash: &str) -> Result<Option<InviteCode>, StoreError> {
    call(f, "codes.findByHash")?;
    Ok(f.tables()
        .codes
        .iter()
        .find(|code| code.code_hash == code_hash)
        .cloned())
}

pub fn codes_claim(f: &mut FakeTx<'_>, code_id: &str, now: i64) -> Result<bool, StoreError> {
    call(f, "codes.claim")?;
    let Some(row) = f.tables().codes.iter_mut().find(|code| code.id == code_id) else {
        return Ok(false);
    };
    if row.revoked {
        return Ok(false);
    }
    if row.expires_at.is_some_and(|expires_at| expires_at <= now) {
        return Ok(false);
    }
    if row.uses >= row.max_uses {
        return Ok(false);
    }
    row.uses += 1;
    Ok(true)
}

pub fn codes_revoke_by_hash(f: &mut FakeTx<'_>, code_hash: &str) -> Result<bool, StoreError> {
    call(f, "codes.revokeByHash")?;
    let Some(row) = f
        .tables()
        .codes
        .iter_mut()
        .find(|code| code.code_hash == code_hash)
    else {
        return Ok(false);
    };
    if row.revoked {
        return Ok(false);
    }
    row.revoked = true;
    Ok(true)
}

pub fn codes_log_attempt(f: &mut FakeTx<'_>, attempt: &CodeAttempt) -> Result<(), StoreError> {
    call(f, "codes.logAttempt")?;
    f.tables().attempts.push(attempt.clone());
    Ok(())
}

pub fn codes_count_attempts_by_profile(
    f: &mut FakeTx<'_>,
    profile_id: &str,
    since: i64,
) -> Result<i64, StoreError> {
    call(f, "codes.countAttemptsByProfile")?;
    let count = f
        .tables()
        .attempts
        .iter()
        .filter(|a| a.profile_id.as_deref() == Some(profile_id) && a.at >= since)
        .count();
    Ok(count as i64)
}

/// R192: as `Tx::codes_oldest_attempt_at_by_profile`.
pub fn codes_oldest_attempt_at_by_profile(
    f: &mut FakeTx<'_>,
    profile_id: &str,
    since: i64,
) -> Result<Option<i64>, StoreError> {
    call(f, "codes.oldestAttemptAtByProfile")?;
    Ok(f.tables()
        .attempts
        .iter()
        .filter(|a| a.profile_id.as_deref() == Some(profile_id) && a.at >= since)
        .map(|a| a.at)
        .min())
}

pub fn codes_count_failed_attempts_by_ip(
    f: &mut FakeTx<'_>,
    ip_hash: &str,
    since: i64,
) -> Result<i64, StoreError> {
    call(f, "codes.countFailedAttemptsByIp")?;
    let count = f
        .tables()
        .attempts
        .iter()
        .filter(|a| a.ip_hash == ip_hash && a.result == CodeAttemptResult::Rejected && a.at >= since)
        .count();
    Ok(count as i64)
}

/// §9.8: `accounts` counts distinct profiles, an attempt with no profile adding to `attempts` only,
/// as `count(distinct profile_id)` does.
pub fn codes_invite_clusters(f: &mut FakeTx<'_>, since: i64) -> Result<Vec<InviteCluster>, StoreError> {
    call(f, "codes.inviteClusters")?;
    let mut by_hash: IndexMap<&str, (IndexSet<&str>, i64)> = IndexMap::new();
    for attempt in f.tables().attempts.iter().filter(|a| a.at >= since) {
        let (accounts, attempts) = by_hash.entry(attempt.ip_hash.as_str()).or_default();
        if let Some(profile_id) = attempt.profile_id.as_deref() {
            accounts.insert(profile_id);
        }
        *attempts += 1;
    }
    by_hash.sort_keys();
    Ok(by_hash
        .into_iter()
        .map(|(ip_hash, (accounts, attempts))| InviteCluster {
            ip_hash: ip_hash.to_owned(),
            accounts: accounts.len() as i64,
            attempts,
        })
        .collect())
}

/// Flips the `enabled` hook (`app.settings.redemption_enabled`); answers the previous value.
pub fn redemption_set_enabled(f: &mut FakeTx<'_>, enabled: bool) -> Result<bool, StoreError> {
    call(f, "redemption.setEnabled")?;
    let previous = (f.guard.redemption.enabled)();
    f.guard.redemption.enabled = Arc::new(move || enabled);
    Ok(previous)
}

// Collection (§9.4's entitlement ledger)

pub fn collection_get(f: &mut FakeTx<'_>, profile_id: &str) -> Result<Vec<CollectionEntry>, StoreError> {
    call(f, "collection.get")?;
    Ok(f.tables()
        .collection
        .iter()
        .filter(|row| row.profile_id == profile_id)
        .map(|row| CollectionEntry {
            card_id: row.card_id.clone(),
            quantity: row.quantity,
        })
        .collect())
}

pub fn collection_upsert_quantities(
    f: &mut FakeTx<'_>,
    profile_id: &str,
    entries: &[CollectionEntry],
) -> Result<(), StoreError> {
    call(f, "collection.upsertQuantities")?;
    let tables = f.tables();
    for entry in entries {
        match collection_row(tables, profile_id, &entry.card_id) {
            Some(row) => row.quantity = entry.quantity,
            None => tables.collection.push(CollectionRow {
                profile_id: profile_id.to_string(),
                card_id: entry.card_id.clone(),
                quantity: entry.quantity,
            }),
        }
    }
    Ok(())
}

pub fn collection_append_grants(f: &mut FakeTx<'_>, grants: &[CollectionGrant]) -> Result<(), StoreError> {
    call(f, "collection.appendGrants")?;
    for grant in grants {
        // `collection_grants.delta <> 0`.
        if grant.delta == 0 {
            return Err(StoreError::from(
                "collection_grants.delta must not be 0".to_string(),
            ));
        }
        // `collection_grants_dev_check` (R1300000).
        if grant.reason == crate::api::dev::DEV_GRANT_REASON && !grant.dev {
            return Err(StoreError::from(
                "collection_grants_dev_check: a dev reason needs the dev mark".to_string(),
            ));
        }
    }
    f.tables().grants.extend(grants.iter().cloned());
    Ok(())
}

// Matches (§9.3, §9.5)

pub fn matches_create(f: &mut FakeTx<'_>, row: &MatchRow) -> Result<(), StoreError> {
    call(f, "matches.create")?;
    if f.tables().matches.iter().any(|existing| existing.id == row.id) {
        return Err(StoreError::from(format!("matches.id is unique: {}", row.id)));
    }
    // R768: as in Postgres, only `matches_record_final_hash` writes the hash.
    f.tables().matches.push(MatchRow {
        final_hash: None,
        ..row.clone()
    });
    keep_only(&mut f.tables().reserved, |reserved| reserved.match_id != row.id);
    Ok(())
}

/// R1834006: as `Tx::matches_loadout_samples` (ties on id), without bots', tokens' (R8803000) or deleted
/// accounts' seats, or a Jlore Jlards game's (R10375002).
pub fn matches_loadout_samples(f: &mut FakeTx<'_>, since: i64) -> Result<Vec<LoadoutSample>, StoreError> {
    call(f, "matches.loadoutSamples")?;
    let tables = f.tables();
    let mut matches: Vec<&MatchRow> = tables
        .matches
        .iter()
        .filter(|row| row.created_at >= since && row.loadouts.is_some() && row.jlards_edition.is_none())
        .collect();
    matches.sort_by(|a, b| a.created_at.cmp(&b.created_at).then_with(|| a.id.cmp(&b.id)));
    let mut samples = Vec::new();
    for row in matches {
        let Some((first, second)) = &row.loadouts else {
            continue;
        };
        for (profile_id, deck, loadout) in [
            (&row.players.0, &row.decks.0, first),
            (&row.players.1, &row.decks.1, second),
        ] {
            if loadout.automated {
                continue;
            }
            let Some(profile) = tables
                .profiles
                .iter()
                .find(|profile| profile.id == *profile_id && profile.kind == ProfileKind::Human)
            else {
                continue;
            };
            samples.push(LoadoutSample {
                profile_id: profile_id.clone(),
                account_created_at: profile.created_at,
                match_created_at: row.created_at,
                deck: deck.clone(),
                loadout: loadout.clone(),
            });
        }
    }
    Ok(samples)
}

pub fn matches_get(f: &mut FakeTx<'_>, match_id: &str) -> Result<Option<MatchRow>, StoreError> {
    call(f, "matches.get")?;
    Ok(f.tables().matches.iter().find(|row| row.id == match_id).cloned())
}

/// As `Tx::matches_portraits`; the fake holds no `open` reservation.
pub fn matches_portraits(
    f: &mut FakeTx<'_>,
    match_ids: &[String],
) -> Result<Vec<MatchPortraits>, StoreError> {
    call(f, "matches.portraits")?;
    Ok(f.tables()
        .matches
        .iter()
        .filter(|row| match_ids.contains(&row.id))
        .map(|row| (row.id.clone(), row.portraits))
        .collect())
}

/// Append-only (§9.3), as `app.append_match_action` (R776000): a nonce at its own seq answers that row,
/// writing nothing (a lost answer can be resent); a seq under another nonce, or a nonce elsewhere, clashes.
pub fn matches_append_actions(f: &mut FakeTx<'_>, rows: &[MatchActionRow]) -> Result<(), StoreError> {
    call(f, "matches.appendActions")?;
    let tables = f.tables();
    for row in rows {
        let logged = tables
            .match_actions
            .iter()
            .find(|existing| {
                existing.match_id == row.match_id
                    && (existing.seq == row.seq || existing.action.nonce == row.action.nonce)
            })
            .map(|existing| (existing.seq, existing.action.nonce == row.action.nonce));
        match logged {
            None => tables.match_actions.push(row.clone()),
            // The same row again: answered, as Postgres answers a repeated nonce.
            Some((seq, true)) if seq == row.seq => {}
            Some((seq, true)) => {
                return Err(StoreError::SeqClash(format!(
                    "match_actions is append-only: nonce {} is logged at seq {seq}, not {}",
                    row.action.nonce, row.seq
                )));
            }
            Some(_) => {
                return Err(StoreError::SeqClash(format!(
                    "match_actions is append-only: seq {} exists",
                    row.seq
                )));
            }
        }
    }
    Ok(())
}

pub fn matches_actions(f: &mut FakeTx<'_>, match_id: &str) -> Result<Vec<MatchActionRow>, StoreError> {
    call(f, "matches.actions")?;
    let mut rows: Vec<MatchActionRow> = f
        .tables()
        .match_actions
        .iter()
        .filter(|row| row.match_id == match_id)
        .cloned()
        .collect();
    rows.sort_by_key(|a| a.seq);
    Ok(rows)
}

/// As Postgres's `exists`.
pub fn matches_has_actions(f: &mut FakeTx<'_>, match_id: &str) -> Result<bool, StoreError> {
    call(f, "matches.hasActions")?;
    Ok(f.tables()
        .match_actions
        .iter()
        .any(|row| row.match_id == match_id))
}

pub fn matches_put_checkpoint(f: &mut FakeTx<'_>, row: &MatchCheckpointRow) -> Result<bool, StoreError> {
    call(f, "matches.putCheckpoint")?;
    let tables = f.tables();
    let live = tables
        .matches
        .iter()
        .any(|existing| existing.id == row.match_id && existing.status == MatchStatus::Live);
    let logged = tables.match_actions.iter().any(|logged| {
        logged.match_id == row.match_id && logged.seq == row.seq && logged.action.nonce == row.nonce
    });
    if !live || !logged {
        return Ok(false);
    }
    Ok(put_newer_checkpoint(&mut tables.match_checkpoints, row))
}

/// Stores `row` unless its match holds one as new or newer (`seq`), then false, as Postgres's upsert; the
/// match and co-op (`duos::store`) fakes share it.
pub(crate) fn put_newer_checkpoint(rows: &mut Vec<MatchCheckpointRow>, row: &MatchCheckpointRow) -> bool {
    match rows.iter_mut().find(|existing| existing.match_id == row.match_id) {
        None => rows.push(row.clone()),
        Some(existing) if existing.seq < row.seq => *existing = row.clone(),
        Some(_) => return false,
    }
    true
}

pub fn matches_checkpoint(
    f: &mut FakeTx<'_>,
    match_id: &str,
) -> Result<Option<MatchCheckpointRow>, StoreError> {
    call(f, "matches.checkpoint")?;
    Ok(f.tables()
        .match_checkpoints
        .iter()
        .find(|row| row.match_id == match_id)
        .cloned())
}

pub fn matches_set_clocks(
    f: &mut FakeTx<'_>,
    match_id: &str,
    clocks: &MatchClocks,
) -> Result<(), StoreError> {
    call(f, "matches.setClocks")?;
    let Some(row) = f.tables().matches.iter_mut().find(|row| row.id == match_id) else {
        return Err(StoreError::from(format!("no match {match_id}")));
    };
    row.clocks = clocks.clone();
    Ok(())
}

pub fn matches_finish(f: &mut FakeTx<'_>, match_id: &str, at: i64) -> Result<(), StoreError> {
    call(f, "matches.finish")?;
    let Some(row) = f.tables().matches.iter_mut().find(|row| row.id == match_id) else {
        return Err(StoreError::from(format!("no match {match_id}")));
    };
    row.status = MatchStatus::Finished;
    row.finished_at = Some(at);
    // As Postgres's `matches_finish`, the ending drops the checkpoint.
    keep_only(&mut f.tables().match_checkpoints, |row| row.match_id != match_id);
    Ok(())
}

/// A daily game's match is left out, as in `app.live_matches()`: no actor holds it.
pub fn matches_live(f: &mut FakeTx<'_>) -> Result<Vec<MatchRow>, StoreError> {
    call(f, "matches.live")?;
    let tables: &FakeTables = f.tables();
    Ok(tables
        .matches
        .iter()
        .filter(|row| row.status == MatchStatus::Live && !is_daily_match(tables, &row.id))
        .cloned()
        .collect())
}

/// The reaper's read, in the order made.
pub fn matches_past_ceiling(f: &mut FakeTx<'_>, now: i64) -> Result<Vec<MatchRow>, StoreError> {
    call(f, "matches.pastCeiling")?;
    let tables: &FakeTables = f.tables();
    Ok(tables
        .matches
        .iter()
        .filter(|row| {
            row.status == MatchStatus::Live
                && row.clocks.ceiling_at <= now
                && !is_daily_match(tables, &row.id)
        })
        .cloned()
        .collect())
}

pub fn matches_mode_of(f: &mut FakeTx<'_>, match_id: &str) -> Result<Option<QueueMode>, StoreError> {
    call(f, "matches.modeOf")?;
    Ok(match_mode_in(f.tables(), match_id))
}

/// No `open` rows here (R263): this forgets the id's claim time (R1450) and an unstarted room claimed for it
/// (R890000), then clears each ticket's match and profile's seat in it, as `on delete set null` (0004).
pub fn matches_discard_open(f: &mut FakeTx<'_>, match_id: &str) -> Result<(), StoreError> {
    call(f, "matches.discardOpen")?;
    let tables = f.tables();
    keep_only(&mut tables.reserved, |reserved| reserved.match_id != match_id);
    if !tables.matches.iter().any(|row| row.id == match_id) {
        // R7861003: an arena row on the skeleton goes with it (`on delete cascade`).
        keep_only(&mut tables.bot_arena_matches, |row| row.match_id != match_id);
        keep_only(&mut tables.bot_people_seats, |row| {
            row.match_id.as_deref() != Some(match_id)
        });
        keep_only(&mut tables.bot_reports, |row| row.match_id != match_id);
        keep_only(&mut tables.rooms, |room| {
            room.match_id.as_deref() != Some(match_id)
        });
        for profile in tables.profiles.iter_mut() {
            if profile.in_match_id.as_deref() == Some(match_id) {
                profile.in_match_id = None;
            }
        }
        for ticket in tables.tickets.iter_mut() {
            if ticket.match_id.as_deref() == Some(match_id) {
                ticket.match_id = None;
            }
        }
    }
    Ok(())
}

pub fn matches_forget_voided(f: &mut FakeTx<'_>, match_id: &str) -> Result<(), StoreError> {
    call(f, "matches.forgetVoided")?;
    forget_voided_rows(f.tables(), match_id);
    Ok(())
}

/// R1450: as Postgres's `matches_reap_open` (unstarted rooms and reservations), then `on delete set null`.
pub fn matches_reap_open(f: &mut FakeTx<'_>, before: i64) -> Result<u64, StoreError> {
    call(f, "matches.reapOpen")?;
    let tables = f.tables();
    let started: IndexSet<String> = tables.matches.iter().map(|row| row.id.clone()).collect();
    let unstarted = |match_id: Option<&str>| match_id.is_none_or(|id| !started.contains(id));
    let reaped_room = |room: &Room| room.expires_at < before && unstarted(room.match_id.as_deref());
    let reaped_reservation = |reserved: &ReservedMatch| {
        reserved.claimed_at < before && unstarted(Some(reserved.match_id.as_str()))
    };
    let released: Vec<String> = tables
        .rooms
        .iter()
        .filter(|room| reaped_room(room))
        .filter_map(|room| room.match_id.clone())
        .chain(
            tables
                .reserved
                .iter()
                .filter(|reserved| reaped_reservation(reserved))
                .map(|reserved| reserved.match_id.clone()),
        )
        .collect();
    // 0120, 0121: `on delete cascade`, as `matches_discard_open` does for one.
    keep_only(&mut tables.bot_arena_matches, |row| {
        !released.contains(&row.match_id)
    });
    keep_only(&mut tables.bot_people_seats, |row| {
        row.match_id.as_ref().is_none_or(|id| !released.contains(id))
    });
    keep_only(&mut tables.bot_reports, |row| !released.contains(&row.match_id));
    let reaped = keep_only(&mut tables.rooms, |room| !reaped_room(room))
        + keep_only(&mut tables.reserved, |reserved| !reaped_reservation(reserved));
    for profile in tables.profiles.iter_mut() {
        if profile
            .in_match_id
            .as_ref()
            .is_some_and(|id| released.contains(id))
        {
            profile.in_match_id = None;
        }
    }
    for ticket in tables.tickets.iter_mut() {
        if ticket.match_id.as_ref().is_some_and(|id| released.contains(id)) {
            ticket.match_id = None;
        }
    }
    Ok(reaped as u64)
}

pub fn matches_record_final_hash(
    f: &mut FakeTx<'_>,
    match_id: &str,
    final_hash: &str,
) -> Result<(), StoreError> {
    call(f, "matches.recordFinalHash")?;
    if let Some(row) = f
        .tables()
        .matches
        .iter_mut()
        .find(|row| row.id == match_id && row.final_hash.is_none())
    {
        row.final_hash = Some(final_hash.to_string());
    }
    Ok(())
}

/// R768: a match row is `live` or `over`; an id a claimed room or ticket holds with no row is `open`. A bot
/// rematch's reservation (`bots_claim_for_rematch`) reads as `None`.
pub fn matches_seats(f: &mut FakeTx<'_>, match_id: &str) -> Result<Option<MatchSeats>, StoreError> {
    call(f, "matches.seats")?;
    let tables: &FakeTables = f.tables();
    if let Some(row) = tables.matches.iter().find(|row| row.id == match_id) {
        return Ok(Some(MatchSeats {
            phase: if row.status == MatchStatus::Finished {
                MatchPhase::Over
            } else {
                MatchPhase::Live
            },
            players: vec![row.players.0.clone(), row.players.1.clone()],
        }));
    }
    if let Some(room) = tables
        .rooms
        .iter()
        .find(|room| room.match_id.as_deref() == Some(match_id))
    {
        let mut players = vec![room.host_profile_id.clone()];
        players.extend(room.guest_profile_id.clone());
        return Ok(Some(MatchSeats {
            phase: MatchPhase::Open,
            players,
        }));
    }
    let players: Vec<String> = tables
        .tickets
        .iter()
        .filter(|ticket| ticket.match_id.as_deref() == Some(match_id))
        .map(|ticket| ticket.profile_id.clone())
        .collect();
    if players.is_empty() {
        return Ok(None);
    }
    Ok(Some(MatchSeats {
        phase: MatchPhase::Open,
        players,
    }))
}

/// R768: one finished match with a result, and its log's length.
fn replay_row_in(tables: &FakeTables, row: &MatchRow) -> Option<ReplayRow> {
    if row.status != MatchStatus::Finished {
        return None;
    }
    let result = tables.results.iter().find(|result| result.match_id == row.id)?;
    let actions = tables
        .match_actions
        .iter()
        .filter(|action| action.match_id == row.id)
        .count();
    Some(ReplayRow {
        row: row.clone(),
        result: result.clone(),
        actions: actions as i64,
    })
}

pub fn replays_list_with_modes(
    f: &mut FakeTx<'_>,
    profile_id: &str,
    limit: i64,
    before: Option<ReplayCursor>,
) -> Result<Vec<ReplayListRow>, StoreError> {
    call(f, "replays.listWithModes")?;
    let tables: &FakeTables = f.tables();
    Ok(replay_page_in(tables, profile_id, limit, before.as_ref(), true))
}

/// The finished matches with a result `profile_id` sat in, newest ended first, at most `limit` strictly
/// below `before`, each with its mode; only those whose log is kept when `kept_only`.
fn replay_page_in(
    tables: &FakeTables,
    profile_id: &str,
    limit: i64,
    before: Option<&ReplayCursor>,
    kept_only: bool,
) -> Vec<ReplayListRow> {
    let mut rows: Vec<ReplayRow> = tables
        .matches
        .iter()
        .filter(|row| row.players.0 == profile_id || row.players.1 == profile_id)
        .filter_map(|row| replay_row_in(tables, row))
        .filter(|replay| !kept_only || replay.actions > 0)
        .collect();
    rows.sort_by(|a, b| {
        b.row
            .finished_at
            .cmp(&a.row.finished_at)
            .then_with(|| b.row.id.cmp(&a.row.id))
    });
    if let Some(cursor) = before {
        // Strictly below the cursor in the sort's order, as the Postgres arm predicate reads it; a
        // finished row always carries `finished_at`, and a null one answers no page, as SQL's null
        // comparison selects nothing.
        rows.retain(|replay| match replay.row.finished_at {
            Some(finished) => {
                finished < cursor.ended_at || (finished == cursor.ended_at && replay.row.id < cursor.id)
            }
            None => false,
        });
    }
    rows.into_iter()
        .take(usize::try_from(limit).unwrap_or(0))
        .map(|replay| {
            let mode = match_mode_in(tables, &replay.row.id);
            ReplayListRow::of(replay, mode)
        })
        .collect()
}

/// R8805000: as Postgres's read: each seat looks at its newest `lookback` finished matches below `before`,
/// then drops those with no result or log, ranked ones and those a bot token drove a seat of.
pub fn replays_recent_people(
    f: &mut FakeTx<'_>,
    profile_id: &str,
    limit: i64,
    lookback: i64,
    before: Option<ReplayCursor>,
) -> Result<Vec<RecentGame>, StoreError> {
    call(f, "replays.recentPeople")?;
    let tables: &FakeTables = f.tables();
    let limit = usize::try_from(limit).unwrap_or(0);
    let lookback = usize::try_from(lookback).unwrap_or(0);
    let mut found: Vec<RecentGame> = Vec::new();
    for first_seat in [true, false] {
        let mut seat: Vec<(i64, &MatchRow)> = tables
            .matches
            .iter()
            .filter(|row| row.status == MatchStatus::Finished)
            .filter(|row| {
                let held = if first_seat {
                    &row.players.0
                } else {
                    &row.players.1
                };
                held == profile_id
            })
            .filter_map(|row| Some((row.finished_at?, row)))
            .filter(|(ended_at, row)| {
                before
                    .as_ref()
                    .is_none_or(|cursor| (*ended_at, row.id.as_str()) < (cursor.ended_at, cursor.id.as_str()))
            })
            .collect();
        seat.sort_by(|a, b| (b.0, &b.1.id).cmp(&(a.0, &a.1.id)));
        found.extend(
            seat.into_iter()
                .take(lookback)
                .filter(|(_, row)| row.ranked != Some(true))
                .filter(|(_, row)| {
                    !row.loadouts
                        .as_ref()
                        .is_some_and(|(a, b)| a.automated || b.automated)
                })
                .filter(|(_, row)| replay_row_in(tables, row).is_some_and(|replay| replay.actions > 0))
                .take(limit)
                .map(|(ended_at, row)| RecentGame {
                    id: row.id.clone(),
                    opponent: if first_seat {
                        row.players.1.clone()
                    } else {
                        row.players.0.clone()
                    },
                    ended_at,
                }),
        );
    }
    found.sort_by(|a, b| (b.ended_at, &b.id).cmp(&(a.ended_at, &a.id)));
    found.truncate(limit);
    Ok(found)
}

/// R6080000: `replays_list_with_modes` with the purged logs kept.
pub fn matches_of_profile(
    f: &mut FakeTx<'_>,
    profile_id: &str,
    limit: i64,
    before: Option<ReplayCursor>,
) -> Result<Vec<ReplayListRow>, StoreError> {
    call(f, "matches.ofProfile")?;
    let tables: &FakeTables = f.tables();
    Ok(replay_page_in(tables, profile_id, limit, before.as_ref(), false))
}

pub fn replays_get(f: &mut FakeTx<'_>, match_id: &str) -> Result<Option<ReplayRow>, StoreError> {
    call(f, "replays.get")?;
    let tables: &FakeTables = f.tables();
    Ok(tables
        .matches
        .iter()
        .find(|row| row.id == match_id)
        .and_then(|row| replay_row_in(tables, row)))
}

/// R768 (#10124): the page open's one matches-row read, as Postgres answers it: the seats in every
/// status (open reservations held by a room or tickets included, as `matches_seats`), the finished
/// match's replay row with a result, and `match_mode_in`'s answer from the same tables.
pub fn replays_page_open(f: &mut FakeTx<'_>, match_id: &str) -> Result<Option<ReplayPageOpen>, StoreError> {
    call(f, "replays.pageOpen")?;
    let tables: &FakeTables = f.tables();
    if let Some(row) = tables.matches.iter().find(|row| row.id == match_id) {
        let seats = MatchSeats {
            phase: if row.status == MatchStatus::Finished {
                MatchPhase::Over
            } else {
                MatchPhase::Live
            },
            players: vec![row.players.0.clone(), row.players.1.clone()],
        };
        let replay = replay_row_in(tables, row);
        let mode = match_mode_in(tables, match_id);
        return Ok(Some(ReplayPageOpen { seats, replay, mode }));
    }
    if let Some(room) = tables
        .rooms
        .iter()
        .find(|room| room.match_id.as_deref() == Some(match_id))
    {
        let mut players = vec![room.host_profile_id.clone()];
        players.extend(room.guest_profile_id.clone());
        return Ok(Some(ReplayPageOpen {
            seats: MatchSeats {
                phase: MatchPhase::Open,
                players,
            },
            replay: None,
            mode: match_mode_in(tables, match_id),
        }));
    }
    let players: Vec<String> = tables
        .tickets
        .iter()
        .filter(|ticket| ticket.match_id.as_deref() == Some(match_id))
        .map(|ticket| ticket.profile_id.clone())
        .collect();
    if players.is_empty() {
        return Ok(None);
    }
    Ok(Some(ReplayPageOpen {
        seats: MatchSeats {
            phase: MatchPhase::Open,
            players,
        },
        replay: None,
        mode: match_mode_in(tables, match_id),
    }))
}

// Rooms (§9.5)

pub fn rooms_create(f: &mut FakeTx<'_>, room: &Room) -> Result<bool, StoreError> {
    call(f, "rooms.create")?;
    if f.tables().rooms.iter().any(|existing| existing.code == room.code) {
        return Ok(false);
    }
    f.tables().rooms.push(room.clone());
    Ok(true)
}

pub fn rooms_get(f: &mut FakeTx<'_>, code: &str) -> Result<Option<Room>, StoreError> {
    call(f, "rooms.get")?;
    Ok(f.tables().rooms.iter().find(|room| room.code == code).cloned())
}

pub fn rooms_claim(
    f: &mut FakeTx<'_>,
    code: &str,
    guest_profile_id: &str,
    match_id: &str,
    at: i64,
) -> Result<Option<Room>, StoreError> {
    call(f, "rooms.claim")?;
    let Some(row) = f.tables().rooms.iter_mut().find(|room| room.code == code) else {
        return Ok(None);
    };
    if row.guest_profile_id.is_some() {
        return Ok(None);
    }
    if row.expires_at <= at {
        return Ok(None);
    }
    row.guest_profile_id = Some(guest_profile_id.to_string());
    row.match_id = Some(match_id.to_string());
    Ok(Some(row.clone()))
}

pub fn rooms_count_open_by_host(
    f: &mut FakeTx<'_>,
    host_profile_id: &str,
    at: i64,
) -> Result<i64, StoreError> {
    call(f, "rooms.countOpenByHost")?;
    Ok(f.tables()
        .rooms
        .iter()
        .filter(|room| {
            room.host_profile_id == host_profile_id && room.guest_profile_id.is_none() && room.expires_at > at
        })
        .count() as i64)
}

/// R1075000: as `Tx::rooms_open_by_host`, the code breaking a tie.
pub fn rooms_open_by_host(
    f: &mut FakeTx<'_>,
    host_profile_id: &str,
    at: i64,
) -> Result<Vec<Room>, StoreError> {
    call(f, "rooms.openByHost")?;
    let mut rooms: Vec<Room> = f
        .tables()
        .rooms
        .iter()
        .filter(|room| {
            room.host_profile_id == host_profile_id && room.guest_profile_id.is_none() && room.expires_at > at
        })
        .cloned()
        .collect();
    rooms.sort_by(|a, b| b.created_at.cmp(&a.created_at).then_with(|| a.code.cmp(&b.code)));
    Ok(rooms)
}

// Tickets (§9.5)

pub fn tickets_insert(f: &mut FakeTx<'_>, ticket: &Ticket) -> Result<(), StoreError> {
    call(f, "tickets.insert")?;
    let queued = f
        .tables()
        .tickets
        .iter()
        .any(|row| row.profile_id == ticket.profile_id && row.status == TicketStatus::Open);
    if queued {
        return Err(StoreError::from(
            "tickets_profile_queued_key: this profile is already queued".to_string(),
        ));
    }
    f.tables().tickets.push(ticket.clone());
    Ok(())
}

pub fn tickets_get(f: &mut FakeTx<'_>, ticket_id: &str) -> Result<Option<Ticket>, StoreError> {
    call(f, "tickets.get")?;
    Ok(f.tables()
        .tickets
        .iter()
        .find(|ticket| ticket.id == ticket_id)
        .cloned())
}

pub fn tickets_open_for_profile(f: &mut FakeTx<'_>, profile_id: &str) -> Result<Option<Ticket>, StoreError> {
    call(f, "tickets.openForProfile")?;
    Ok(f.tables()
        .tickets
        .iter()
        .find(|ticket| ticket.profile_id == profile_id && ticket.status == TicketStatus::Open)
        .cloned())
}

pub fn tickets_open_for_many(
    f: &mut FakeTx<'_>,
    profile_ids: &[&str],
) -> Result<Vec<Option<Ticket>>, StoreError> {
    call(f, "tickets.openForMany")?;
    let tickets = &f.tables().tickets;
    Ok(profile_ids
        .iter()
        .map(|profile_id| {
            tickets
                .iter()
                .find(|ticket| ticket.profile_id == *profile_id && ticket.status == TicketStatus::Open)
                .cloned()
        })
        .collect())
}

pub fn tickets_list_open(f: &mut FakeTx<'_>) -> Result<Vec<Ticket>, StoreError> {
    call(f, "tickets.listOpen")?;
    let mut rows: Vec<Ticket> = f
        .tables()
        .tickets
        .iter()
        .filter(|ticket| ticket.status == TicketStatus::Open)
        .cloned()
        .collect();
    rows.sort_by_key(|a| a.enqueued_at);
    Ok(rows)
}

pub fn tickets_count_open(f: &mut FakeTx<'_>) -> Result<i64, StoreError> {
    call(f, "tickets.countOpen")?;
    Ok(f.tables()
        .tickets
        .iter()
        .filter(|ticket| ticket.status == TicketStatus::Open)
        .count() as i64)
}

fn recent_waits_since(tables: &FakeTables, since: i64) -> Vec<TicketWait> {
    let mut claimed: Vec<(i64, &Ticket)> = tables
        .tickets
        .iter()
        .filter(|ticket| ticket.status == TicketStatus::Matched)
        .filter_map(|ticket| {
            let claimed_at = *tables.ticket_claims.get(&ticket.id)?;
            (claimed_at >= since).then_some((claimed_at, ticket))
        })
        .collect();
    claimed.sort_by(|(a_at, a), (b_at, b)| a_at.cmp(b_at).then_with(|| a.id.cmp(&b.id)));
    claimed
        .into_iter()
        .map(|(claimed_at, ticket)| TicketWait {
            mode: ticket.mode,
            waited_ms: (claimed_at - ticket.enqueued_at).max(0),
        })
        .collect()
}

fn results_since(tables: &FakeTables, since: i64) -> i64 {
    tables.results.iter().filter(|row| row.ended_at >= since).count() as i64
}

pub fn tickets_recent_waits(f: &mut FakeTx<'_>, since: i64) -> Result<Vec<TicketWait>, StoreError> {
    call(f, "tickets.recentWaits")?;
    Ok(recent_waits_since(f.tables(), since))
}

/// R640002: the queue readout's two figures in one `call`: what
/// `tickets_recent_waits` and `results_count_since` answer for `since`.
pub fn queue_readout_counts(f: &mut FakeTx<'_>, since: i64) -> Result<QueueReadout, StoreError> {
    call(f, "queue.readoutCounts")?;
    let tables = f.tables();
    Ok(QueueReadout {
        waits: recent_waits_since(tables, since),
        games: results_since(tables, since),
    })
}

pub fn tickets_claim_pair(
    f: &mut FakeTx<'_>,
    a_id: &str,
    b_id: &str,
    match_id: &str,
    at: i64,
) -> Result<bool, StoreError> {
    call(f, "tickets.claimPair")?;
    if a_id == b_id {
        return Ok(false);
    }
    let tables = f.tables();
    let a = tables.tickets.iter().position(|ticket| ticket.id == a_id);
    let b = tables.tickets.iter().position(|ticket| ticket.id == b_id);
    let (Some(a), Some(b)) = (a, b) else {
        return Ok(false);
    };
    // §9.5: one atomic statement. Either both were open or nothing changes.
    if tables.tickets[a].status != TicketStatus::Open || tables.tickets[b].status != TicketStatus::Open {
        return Ok(false);
    }
    for idx in [a, b] {
        let ticket = &mut tables.tickets[idx];
        ticket.status = TicketStatus::Matched;
        ticket.match_id = Some(match_id.to_string());
    }
    tables.ticket_claims.insert(a_id.to_string(), at);
    tables.ticket_claims.insert(b_id.to_string(), at);
    tables.reserved.push(ReservedMatch {
        match_id: match_id.to_string(),
        claimed_at: at,
    });
    Ok(true)
}

pub fn tickets_cancel(f: &mut FakeTx<'_>, ticket_id: &str, _at: i64) -> Result<bool, StoreError> {
    call(f, "tickets.cancel")?;
    let Some(row) = f
        .tables()
        .tickets
        .iter_mut()
        .find(|ticket| ticket.id == ticket_id)
    else {
        return Ok(false);
    };
    if row.status != TicketStatus::Open {
        return Ok(false);
    }
    row.status = TicketStatus::Canceled;
    Ok(true)
}

/// R4446000: as `Tx::tickets_purge`.
pub fn tickets_purge(f: &mut FakeTx<'_>, cutoff: i64) -> Result<i64, StoreError> {
    call(f, "tickets.purge")?;
    let tables = f.tables();
    let gone = keep_only(&mut tables.tickets, |row| {
        row.status != TicketStatus::Canceled || row.enqueued_at >= cutoff
    });
    // R7862003: a ticket's terms go with it (`on delete cascade`).
    let kept: Vec<String> = tables.tickets.iter().map(|row| row.id.clone()).collect();
    keep_only(&mut tables.queue_ticket_terms, |row| {
        kept.contains(&row.ticket_id)
    });
    Ok(gone as i64)
}

// Results (§9.5)

pub fn results_insert(f: &mut FakeTx<'_>, row: &ResultRow) -> Result<(), StoreError> {
    call(f, "results.insert")?;
    if f.tables()
        .results
        .iter()
        .any(|existing| existing.match_id == row.match_id)
    {
        return Err(duplicate_result(&row.match_id));
    }
    f.tables().results.push(row.clone());
    Ok(())
}

pub fn results_get_by_match(f: &mut FakeTx<'_>, match_id: &str) -> Result<Option<ResultRow>, StoreError> {
    call(f, "results.getByMatch")?;
    Ok(f.tables()
        .results
        .iter()
        .find(|result| result.match_id == match_id)
        .cloned())
}

/// R8984000: the matches a bot token drove `profile_id`'s seat of, from the same bot tables Postgres reads.
fn token_driven_matches<'a>(tables: &'a FakeTables, profile_id: &str) -> IndexSet<&'a str> {
    let arena = tables
        .bot_arena_matches
        .iter()
        .filter(|row| row.holds(profile_id))
        .map(|row| row.match_id.as_str());
    let people = tables
        .bot_people_seats
        .iter()
        .filter(|row| row.profile_id == profile_id);
    let games = people.clone().filter_map(|row| row.match_id.as_deref());
    let series = people
        .filter_map(|row| row.series_id.as_deref())
        .flat_map(|series_id| tables.series.iter().filter(move |series| series.id == series_id))
        .flat_map(|series| series.games.iter().map(|game| game.match_id.as_str()));
    arena.chain(games).chain(series).collect()
}

/// The results that seat `profile_id` and that it played (R8984000).
fn played_results<'a>(tables: &'a FakeTables, profile_id: &str) -> Vec<&'a ResultRow> {
    let driven = token_driven_matches(tables, profile_id);
    tables
        .results
        .iter()
        .filter(|row| row.players.0 == profile_id || row.players.1 == profile_id)
        .filter(|row| !driven.contains(row.match_id.as_str()))
        .collect()
}

/// As Postgres counts: a winnerless row is a draw (§9.5), and (R1843004) one whose ending leaves the loser a
/// draw (`LOSER_DRAWS_REASONS`, `fled`) is a draw for them.
pub fn results_record_for(f: &mut FakeTx<'_>, profile_id: &str) -> Result<ProfileRecord, StoreError> {
    call(f, "results.recordFor")?;
    let mine: Vec<&ResultRow> = played_results(f.tables(), profile_id);
    let loser_draws = |row: &ResultRow| jackioh_engine::config::LOSER_DRAWS_REASONS.contains(&row.reason);
    let wins = mine
        .iter()
        .filter(|row| row.winner_profile_id.as_deref() == Some(profile_id))
        .count();
    let beaten = |row: &ResultRow| {
        row.winner_profile_id
            .as_deref()
            .is_some_and(|winner| winner != profile_id)
    };
    let losses = mine.iter().filter(|row| beaten(row) && !loser_draws(row)).count();
    let draws = mine
        .iter()
        .filter(|row| row.winner_profile_id.is_none() || (beaten(row) && loser_draws(row)))
        .count();
    Ok(ProfileRecord {
        wins: wins as i64,
        losses: losses as i64,
        draws: draws as i64,
    })
}

// Saved decks, trios and the Conquest series (R250–R263)

/// Oldest first, ties on id, as `decks_list` and `trios_list` promise.
fn by_creation(a_created: i64, a_id: &str, b_created: i64, b_id: &str) -> std::cmp::Ordering {
    a_created.cmp(&b_created).then_with(|| a_id.cmp(b_id))
}

pub fn decks_list(f: &mut FakeTx<'_>, profile_id: &str) -> Result<Vec<SavedDeck>, StoreError> {
    call(f, "decks.list")?;
    let mut rows: Vec<SavedDeck> = f
        .tables()
        .decks
        .iter()
        .filter(|deck| deck.profile_id == profile_id)
        .cloned()
        .collect();
    rows.sort_by(|a, b| by_creation(a.created_at, &a.id, b.created_at, &b.id));
    Ok(rows)
}

pub fn decks_get(f: &mut FakeTx<'_>, deck_id: &str) -> Result<Option<SavedDeck>, StoreError> {
    call(f, "decks.get")?;
    Ok(f.tables().decks.iter().find(|deck| deck.id == deck_id).cloned())
}

/// As `Tx::decks_get_many`: one pass over the table, whoever owns the rows. Stored ids are uuids,
/// so a malformed id matches nothing, as the Postgres filter leaves it out.
pub fn decks_get_many(f: &mut FakeTx<'_>, deck_ids: &[String]) -> Result<Vec<SavedDeck>, StoreError> {
    call(f, "decks.get_many")?;
    if deck_ids.is_empty() {
        return Ok(Vec::new());
    }
    Ok(f.tables()
        .decks
        .iter()
        .filter(|deck| deck_ids.contains(&deck.id))
        .cloned()
        .collect())
}

/// As `Tx::decks_upsert`, with `portrait` and the three cosmetic picks (R1297000).
pub fn decks_upsert(
    f: &mut FakeTx<'_>,
    deck: &SavedDeck,
    max_decks: i64,
) -> Result<UpsertOutcome, StoreError> {
    let max_decks = usize::try_from(max_decks).unwrap_or(0);
    call(f, "decks.upsert")?;
    let rows = &mut f.tables().decks;
    if let Some(existing) = rows.iter_mut().find(|row| row.id == deck.id) {
        if existing.profile_id != deck.profile_id {
            return Ok(UpsertOutcome::NotOwner);
        }
        existing.name = deck.name.clone();
        existing.cards = deck.cards.clone();
        existing.portrait = deck.portrait.clone();
        existing.table_cosmetic = deck.table_cosmetic.clone();
        existing.field_cosmetic = deck.field_cosmetic.clone();
        existing.card_back_cosmetic = deck.card_back_cosmetic.clone();
        existing.catalog_version = deck.catalog_version.clone();
        existing.updated_at = deck.updated_at;
        return Ok(UpsertOutcome::Updated);
    }
    let count = rows
        .iter()
        .filter(|row| row.profile_id == deck.profile_id)
        .count();
    if count >= max_decks {
        return Ok(UpsertOutcome::Limit);
    }
    rows.push(deck.clone());
    Ok(UpsertOutcome::Created)
}

/// R252: as `Tx::decks_remove`.
pub fn decks_remove(f: &mut FakeTx<'_>, profile_id: &str, deck_id: &str) -> Result<bool, StoreError> {
    call(f, "decks.remove")?;
    let t = f.tables();
    let Some(at) = t
        .decks
        .iter()
        .position(|deck| deck.id == deck_id && deck.profile_id == profile_id)
    else {
        return Ok(false);
    };
    t.decks.remove(at);
    // R2100000: `on delete cascade`.
    t.deck_versions.retain(|version| version.deck_id != deck_id);
    // `on delete set null (deckN_id)`: the trio keeps its other slots.
    for trio in t.trios.iter_mut() {
        if trio.profile_id != profile_id {
            continue;
        }
        for slot in [&mut trio.deck_ids.0, &mut trio.deck_ids.1, &mut trio.deck_ids.2] {
            if slot.as_deref() == Some(deck_id) {
                *slot = None;
            }
        }
    }
    Ok(true)
}

pub fn trios_list(f: &mut FakeTx<'_>, profile_id: &str) -> Result<Vec<SavedTrio>, StoreError> {
    call(f, "trios.list")?;
    let mut rows: Vec<SavedTrio> = f
        .tables()
        .trios
        .iter()
        .filter(|trio| trio.profile_id == profile_id)
        .cloned()
        .collect();
    rows.sort_by(|a, b| by_creation(a.created_at, &a.id, b.created_at, &b.id));
    Ok(rows)
}

pub fn trios_get(f: &mut FakeTx<'_>, trio_id: &str) -> Result<Option<SavedTrio>, StoreError> {
    call(f, "trios.get")?;
    Ok(f.tables().trios.iter().find(|trio| trio.id == trio_id).cloned())
}

pub fn trios_upsert(
    f: &mut FakeTx<'_>,
    trio: &SavedTrio,
    max_trios: i64,
) -> Result<TrioUpsertOutcome, StoreError> {
    let max_trios = usize::try_from(max_trios).unwrap_or(0);
    call(f, "trios.upsert")?;
    let t = f.tables();
    let existing = t.trios.iter().position(|row| row.id == trio.id);
    if let Some(at) = existing
        && t.trios[at].profile_id != trio.profile_id
    {
        return Ok(TrioUpsertOutcome::NotOwner);
    }

    let filled: Vec<&String> = [&trio.deck_ids.0, &trio.deck_ids.1, &trio.deck_ids.2]
        .into_iter()
        .flatten()
        .collect();
    let distinct: IndexSet<&String> = filled.iter().copied().collect();
    if distinct.len() != filled.len() {
        return Err(StoreError::from(
            "trios_decks_distinct: a trio cannot hold the same deck twice".to_string(),
        ));
    }
    let mine = |deck_id: &String| {
        t.decks
            .iter()
            .any(|deck| &deck.id == deck_id && deck.profile_id == trio.profile_id)
    };
    if !filled.iter().all(|&deck_id| mine(deck_id)) {
        return Ok(TrioUpsertOutcome::UnknownDeck);
    }

    if let Some(at) = existing {
        let row = &mut t.trios[at];
        row.name = trio.name.clone();
        row.deck_ids = trio.deck_ids.clone();
        row.updated_at = trio.updated_at;
        return Ok(TrioUpsertOutcome::Updated);
    }
    let count = t
        .trios
        .iter()
        .filter(|row| row.profile_id == trio.profile_id)
        .count();
    if count >= max_trios {
        return Ok(TrioUpsertOutcome::Limit);
    }
    t.trios.push(trio.clone());
    Ok(TrioUpsertOutcome::Created)
}

pub fn trios_remove(f: &mut FakeTx<'_>, profile_id: &str, trio_id: &str) -> Result<bool, StoreError> {
    call(f, "trios.remove")?;
    let t = f.tables();
    let Some(at) = t
        .trios
        .iter()
        .position(|trio| trio.id == trio_id && trio.profile_id == profile_id)
    else {
        return Ok(false);
    };
    t.trios.remove(at);
    Ok(true)
}

// A deck's earlier versions (R2100000)

/// `saved_at`, then `id`, descending, as Postgres's index orders them.
fn newest_first(a: &DeckVersion, b: &DeckVersion) -> std::cmp::Ordering {
    b.saved_at.cmp(&a.saved_at).then_with(|| b.id.cmp(&a.id))
}

pub fn deck_versions_list(
    f: &mut FakeTx<'_>,
    profile_id: &str,
    deck_id: &str,
) -> Result<Vec<DeckVersion>, StoreError> {
    call(f, "deckVersions.list")?;
    let mut rows: Vec<DeckVersion> = f
        .tables()
        .deck_versions
        .iter()
        .filter(|version| version.profile_id == profile_id && version.deck_id == deck_id)
        .cloned()
        .collect();
    rows.sort_by(newest_first);
    Ok(rows)
}

pub fn deck_versions_keep(
    f: &mut FakeTx<'_>,
    save: &DeckVersion,
    debounce_ms: Option<i64>,
    max_versions: i64,
) -> Result<DeckVersionOutcome, StoreError> {
    let max_versions = usize::try_from(max_versions).unwrap_or(0);
    call(f, "deckVersions.keep")?;
    let t = f.tables();
    if !t
        .decks
        .iter()
        .any(|deck| deck.id == save.deck_id && deck.profile_id == save.profile_id)
    {
        return Ok(DeckVersionOutcome::Missing);
    }
    let of_deck =
        |version: &DeckVersion| version.profile_id == save.profile_id && version.deck_id == save.deck_id;
    let mut held: Vec<&DeckVersion> = t
        .deck_versions
        .iter()
        .filter(|version| of_deck(version))
        .collect();
    held.sort_by(|a, b| newest_first(a, b));
    let newest_id = held.first().map(|version| version.id.clone());
    let outcome = deck_version_step(held.first().copied(), save, debounce_ms);
    match outcome {
        DeckVersionOutcome::Merged => {
            if let Some(newest) = t
                .deck_versions
                .iter_mut()
                .find(|version| Some(&version.id) == newest_id.as_ref())
            {
                newest.name = save.name.clone();
                newest.cards = save.cards.clone();
                newest.saved_at = save.saved_at;
            }
        }
        DeckVersionOutcome::Added => {
            t.deck_versions.push(save.clone());
            let mut kept: Vec<&DeckVersion> = t
                .deck_versions
                .iter()
                .filter(|version| of_deck(version))
                .collect();
            kept.sort_by(|a, b| newest_first(a, b));
            let dropped: IndexSet<String> = kept
                .iter()
                .skip(max_versions)
                .map(|version| version.id.clone())
                .collect();
            t.deck_versions.retain(|version| !dropped.contains(&version.id));
        }
        DeckVersionOutcome::Unchanged | DeckVersionOutcome::Missing => {}
    }
    Ok(outcome)
}

pub fn series_create(f: &mut FakeTx<'_>, row: &SeriesRow) -> Result<(), StoreError> {
    call(f, "series.create")?;
    if f.tables().series.iter().any(|existing| existing.id == row.id) {
        return Err(StoreError::from(format!("series.id is unique: {}", row.id)));
    }
    f.tables().series.push(row.clone());
    Ok(())
}

pub fn series_get(f: &mut FakeTx<'_>, series_id: &str) -> Result<Option<SeriesRow>, StoreError> {
    call(f, "series.get")?;
    Ok(f.tables()
        .series
        .iter()
        .find(|existing| existing.id == series_id)
        .cloned())
}

pub fn series_update(f: &mut FakeTx<'_>, next: &SeriesRow) -> Result<bool, StoreError> {
    if call_cas(f, "series.update")? == CallOutcome::Lose {
        return Ok(false);
    }
    let t = f.tables();
    let Some(current) = t.series.iter_mut().find(|existing| existing.id == next.id) else {
        return Ok(false);
    };
    if current.version != next.version - 1 {
        return Ok(false);
    }
    *current = next.clone();
    Ok(true)
}

pub fn series_by_match(f: &mut FakeTx<'_>, match_id: &str) -> Result<Option<SeriesRow>, StoreError> {
    call(f, "series.byMatch")?;
    Ok(f.tables()
        .series
        .iter()
        .find(|existing| existing.status == SeriesStatus::Playing && existing.next_match_id == match_id)
        .cloned())
}

pub fn series_with_game(f: &mut FakeTx<'_>, match_id: &str) -> Result<Option<SeriesRow>, StoreError> {
    call(f, "series.withGame")?;
    Ok(f.tables()
        .series
        .iter()
        .find(|existing| existing.games.iter().any(|game| game.match_id == match_id))
        .cloned())
}

pub fn series_active_for(f: &mut FakeTx<'_>, profile_id: &str) -> Result<Option<SeriesRow>, StoreError> {
    call(f, "series.activeFor")?;
    Ok(f.tables()
        .series
        .iter()
        .find(|existing| {
            existing.status != SeriesStatus::Over
                && (existing.sides.0.profile_id == profile_id || existing.sides.1.profile_id == profile_id)
        })
        .cloned())
}

pub fn series_active(f: &mut FakeTx<'_>) -> Result<Vec<SeriesRow>, StoreError> {
    call(f, "series.active")?;
    let mut rows: Vec<SeriesRow> = f
        .tables()
        .series
        .iter()
        .filter(|existing| existing.status != SeriesStatus::Over)
        .cloned()
        .collect();
    rows.sort_by(|a, b| by_creation(a.created_at, &a.id, b.created_at, &b.id));
    Ok(rows)
}

// Tutorial progress on the account (SPEC §9.10, R320)

/// R320, as `app.merge_tutorial_progress`: lessons in code-point order (`collate "C"`); `None` past the cap.
pub fn merge_tutorial_row(
    existing: Option<&TutorialProgressRow>,
    input: &TutorialMergeInput,
    max_lessons: usize,
) -> Option<TutorialProgressRow> {
    let mut completed: Vec<String> = existing
        .map(|row| row.completed.clone())
        .unwrap_or_default()
        .into_iter()
        .chain(input.completed.iter().cloned())
        .collect::<IndexSet<String>>()
        .into_iter()
        .collect();
    completed.sort();
    if completed.len() > max_lessons {
        return None;
    }
    let stored = existing.and_then(|row| row.hidden_choice);
    let incoming = input.hidden_choice;
    let hidden_choice = match (incoming, stored) {
        (Some(incoming), None) => Some(incoming),
        (Some(incoming), Some(stored)) if incoming.at > stored.at => Some(incoming),
        (_, stored) => stored,
    };
    Some(TutorialProgressRow {
        profile_id: input.profile_id.clone(),
        completed,
        hidden_choice,
    })
}

/// Laxer than Postgres (KNOWN DIVERGENCES): writes for an inactive profile, checks no id's shape.
pub fn tutorial_get(f: &mut FakeTx<'_>, profile_id: &str) -> Result<Option<TutorialProgressRow>, StoreError> {
    call(f, "tutorial.get")?;
    Ok(f.tables()
        .tutorial
        .iter()
        .find(|existing| existing.profile_id == profile_id)
        .cloned())
}

pub fn tutorial_merge(
    f: &mut FakeTx<'_>,
    input: &TutorialMergeInput,
    max_lessons: i64,
) -> Result<TutorialMergeOutcome, StoreError> {
    let max_lessons = usize::try_from(max_lessons).unwrap_or(0);
    call(f, "tutorial.merge")?;
    let rows = &mut f.tables().tutorial;
    let at = rows
        .iter()
        .position(|existing| existing.profile_id == input.profile_id);
    let Some(merged) = merge_tutorial_row(at.map(|i| &rows[i]), input, max_lessons) else {
        return Ok(TutorialMergeOutcome::Limit);
    };
    match at {
        None => rows.push(merged.clone()),
        Some(i) => rows[i] = merged.clone(),
    }
    Ok(TutorialMergeOutcome::Merged { progress: merged })
}

// Player settings on the account (SPEC §9.1, R633, R634)

/// `JSON.stringify` of a scalar: an integral number as `1`, not serde's `1.0`.
fn js_scalar(node: &Value) -> String {
    match node {
        Value::Number(number) => {
            if let Some(i) = number.as_i64() {
                i.to_string()
            } else if let Some(u) = number.as_u64() {
                u.to_string()
            } else {
                let x = number.as_f64().unwrap_or(0.0);
                if x == 0.0 {
                    "0".to_string()
                } else if x.fract() == 0.0 && x.abs() < 1e21 {
                    format!("{x:.0}")
                } else {
                    x.to_string()
                }
            }
        }
        other => serde_json::to_string(other).unwrap_or_default(),
    }
}

/// Postgres's byte-cap size, `octet_length(groups::text)`: as jsonb prints it, keys shorter first, then
/// bytewise, a space after each colon and comma.
pub fn jsonb_text_bytes(value: &Value) -> usize {
    fn text(node: &Value) -> String {
        match node {
            Value::Array(items) => {
                format!("[{}]", items.iter().map(text).collect::<Vec<String>>().join(", "))
            }
            Value::Object(map) => {
                let mut keys: Vec<&String> = map.keys().collect();
                keys.sort_by(|a, b| a.len().cmp(&b.len()).then_with(|| a.as_bytes().cmp(b.as_bytes())));
                let pairs: Vec<String> = keys
                    .iter()
                    .map(|key| {
                        format!(
                            "{}: {}",
                            serde_json::to_string(key).unwrap_or_default(),
                            text(&map[key.as_str()])
                        )
                    })
                    .collect();
                format!("{{{}}}", pairs.join(", "))
            }
            scalar => js_scalar(scalar),
        }
    }
    text(value).len()
}

/// R634, as `app.merge_player_settings` (the stored group wins a tie); `None` past a cap.
pub fn merge_player_settings_row(
    existing: Option<&PlayerSettingsRow>,
    input: &PlayerSettingsMergeInput,
    limits: &PlayerSettingsLimits,
) -> Option<PlayerSettingsRow> {
    let mut groups = existing.map(|row| row.groups.clone()).unwrap_or_default();
    for (id, sent) in &input.groups {
        let replace = match groups.get(id) {
            None => true,
            Some(held) => sent.at > held.at,
        };
        if replace {
            groups.insert(id.clone(), sent.clone());
        }
    }
    let bytes = jsonb_text_bytes(&serde_json::to_value(&groups).unwrap_or(Value::Null));
    if groups.len() as i64 > limits.max_groups || bytes as i64 > limits.max_bytes {
        return None;
    }
    Some(PlayerSettingsRow {
        profile_id: input.profile_id.clone(),
        groups,
        favorites: existing.map(|row| row.favorites.clone()).unwrap_or_default(),
    })
}

/// Laxer than Postgres as `tutorial_get` is.
pub fn player_settings_get(
    f: &mut FakeTx<'_>,
    profile_id: &str,
) -> Result<Option<PlayerSettingsRow>, StoreError> {
    call(f, "playerSettings.get")?;
    Ok(f.tables()
        .player_settings
        .iter()
        .find(|existing| existing.profile_id == profile_id)
        .cloned())
}

/// R4403000: `put_settings`' locked read: `player_settings_get` under the fake's one lock.
pub fn player_settings_get_for_update(
    f: &mut FakeTx<'_>,
    profile_id: &str,
) -> Result<Option<PlayerSettingsRow>, StoreError> {
    call(f, "playerSettings.getForUpdate")?;
    Ok(f.tables()
        .player_settings
        .iter()
        .find(|existing| existing.profile_id == profile_id)
        .cloned())
}

pub fn player_settings_merge(
    f: &mut FakeTx<'_>,
    input: &PlayerSettingsMergeInput,
    limits: &PlayerSettingsLimits,
) -> Result<PlayerSettingsMergeOutcome, StoreError> {
    call(f, "playerSettings.merge")?;
    let rows = &mut f.tables().player_settings;
    let at = rows
        .iter()
        .position(|existing| existing.profile_id == input.profile_id);
    let Some(merged) = merge_player_settings_row(at.map(|i| &rows[i]), input, limits) else {
        return Ok(PlayerSettingsMergeOutcome::Limit);
    };
    match at {
        None => rows.push(merged.clone()),
        Some(i) => rows[i] = merged.clone(),
    }
    Ok(PlayerSettingsMergeOutcome::Merged { settings: merged })
}

pub fn player_settings_set_favorites(
    f: &mut FakeTx<'_>,
    profile_id: &str,
    kind: &str,
    ids: &[String],
    _at: i64,
) -> Result<(), StoreError> {
    call(f, "playerSettings.setFavorites")?;
    let rows = &mut f.tables().player_settings;
    let at = match rows.iter().position(|row| row.profile_id == profile_id) {
        Some(at) => at,
        None => {
            rows.push(PlayerSettingsRow {
                profile_id: profile_id.to_owned(),
                groups: IndexMap::new(),
                favorites: BTreeMap::new(),
            });
            rows.len() - 1
        }
    };
    rows[at].favorites.insert(kind.to_owned(), ids.to_vec());
    Ok(())
}

// Last boards (R417, R565)

pub fn last_boards_get(
    f: &mut FakeTx<'_>,
    profile_id: &str,
    kind: LastBoardKind,
) -> Result<Option<Vec<LastBoardEntry>>, StoreError> {
    call(f, "lastBoards.get")?;
    Ok(f.tables()
        .last_boards
        .iter()
        .find(|row| row.profile_id == profile_id && row.kind == kind)
        .map(|row| row.board.clone()))
}

pub fn last_boards_put(
    f: &mut FakeTx<'_>,
    profile_id: &str,
    kind: LastBoardKind,
    board: &[LastBoardEntry],
    _at: i64,
) -> Result<(), StoreError> {
    call(f, "lastBoards.put")?;
    let rows = &mut f.tables().last_boards;
    match rows
        .iter_mut()
        .find(|row| row.profile_id == profile_id && row.kind == kind)
    {
        Some(row) => row.board = board.to_vec(),
        None => rows.push(LastBoardRow {
            profile_id: profile_id.to_string(),
            kind,
            board: board.to_vec(),
        }),
    }
    Ok(())
}

/// R678: in table order; Postgres draws at random.
pub fn last_boards_sample_others(
    f: &mut FakeTx<'_>,
    exclude_profile_ids: &[String],
    count: i64,
) -> Result<Vec<Vec<LastBoardEntry>>, StoreError> {
    let count = usize::try_from(count).unwrap_or(0);
    call(f, "lastBoards.sampleOthers")?;
    let excluded: IndexSet<&String> = exclude_profile_ids.iter().collect();
    Ok(f.tables()
        .last_boards
        .iter()
        .filter(|row| {
            row.kind == LastBoardKind::Server && !row.board.is_empty() && !excluded.contains(&row.profile_id)
        })
        .take(count)
        .map(|row| row.board.clone())
        .collect())
}

// Game records for the card statistics (SPEC §9.11, R376)

/// As Postgres answers `matches_mode_of`.
pub fn match_mode_in(tables: &FakeTables, match_id: &str) -> Option<QueueMode> {
    if tables
        .series
        .iter()
        .any(|row| row.games.iter().any(|game| game.match_id == match_id))
    {
        return Some(QueueMode::Bo3);
    }
    // R672: a rematch states its own mode; no ticket, room or series made it.
    if let Some(own) = tables
        .matches
        .iter()
        .find(|row| row.id == match_id)
        .and_then(|row| row.mode)
    {
        return Some(own);
    }
    if let Some(room) = tables
        .rooms
        .iter()
        .find(|row| row.match_id.as_deref() == Some(match_id))
    {
        return Some(room.mode);
    }
    tables
        .tickets
        .iter()
        .find(|row| row.match_id.as_deref() == Some(match_id))
        .map(|row| row.mode)
}

/// R376, R1044000, R1044001: as `Tx::game_records_insert_batch`, one record per id (the primary key).
pub fn game_records_insert_batch(
    f: &mut FakeTx<'_>,
    records: &[GameRecord],
) -> Result<Vec<bool>, StoreError> {
    call(f, "gameRecords.insert")?;
    let now = (f.guard.now)();
    let tables = f.tables();
    let mut written = Vec::with_capacity(records.len());
    for record in records {
        // R378: `game_records_dev_id_check` (0014): only a development id begins "dev:".
        if (record.source == GameSource::Dev) != record.id.starts_with(DEV_RECORD_ID_PREFIX) {
            return Err(StoreError::from(format!(
                "game_records_dev_id_check: a {} record cannot have the id {}",
                record.source, record.id
            )));
        }
        // R1367000: `game_records_build_check` (0048). A build names a commit.
        if record.build.as_ref().is_some_and(|build| build.commit.is_empty()) {
            return Err(StoreError::from(format!(
                "game_records_build_check: the record {} names a build with no commit",
                record.id
            )));
        }
        if tables.game_record_ledger.contains_key(&record.id)
            || tables
                .game_records
                .iter()
                .any(|existing| existing.id == record.id)
        {
            written.push(false);
            continue;
        }
        tables.game_records.push(record.clone());
        tables.game_record_ledger.insert(
            record.id.clone(),
            GameRecordLedgerRow {
                recorded_at: now,
                folded: true,
            },
        );
        Arc::make_mut(&mut tables.stats_totals).fold(record, true);
        written.push(true);
    }
    // R5364000: the totals moved, so their generation moves, once.
    if written.contains(&true) {
        tables.stats_totals_generation += 1;
    }
    Ok(written)
}

/// R1976000: as `Tx::game_record_batch_fold`, the ledger's ids (emptied too) left out. Reading no detail, it
/// never fails half-way: claim and counts land together, as in Postgres's one transaction.
pub fn game_record_batch_fold(
    f: &mut FakeTx<'_>,
    batch: &str,
    records: &[GameRecord],
) -> Result<Option<BatchFolded>, StoreError> {
    call(f, "gameRecordBatches.fold")?;
    // `game_record_batches_batch_check` (0060).
    if batch.len() != 64
        || !batch
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(StoreError::from(format!(
            "game_record_batches_batch_check: {batch} is not a SHA-256 in lowercase hex"
        )));
    }
    let tables = f.tables();
    if tables.game_record_batches.contains_key(batch) {
        return Ok(None);
    }
    let mut seen: IndexSet<&str> = IndexSet::new();
    let mut folded = 0;
    for record in records {
        if tables.game_record_ledger.contains_key(&record.id) || !seen.insert(record.id.as_str()) {
            continue;
        }
        Arc::make_mut(&mut tables.stats_totals).fold(record, true);
        folded += 1;
    }
    tables.game_record_batches.insert(batch.to_string(), folded);
    // R5364000: as `game_records_insert_batch`.
    if folded > 0 {
        tables.stats_totals_generation += 1;
    }
    Ok(Some(BatchFolded {
        folded,
        left_out: records.len() - folded,
    }))
}

/// Filtered exactly as `card_stats` does.
pub fn game_records_list(f: &mut FakeTx<'_>, query: &GameRecordQuery) -> Result<Vec<GameRecord>, StoreError> {
    call(f, "gameRecords.list")?;
    let filter = CardStatsFilter {
        source: query.source,
        mode: query.mode,
        patch: query.patch.clone(),
        pilot: PilotFilter::Unified,
    };
    let mut rows: Vec<GameRecord> = f
        .tables()
        .game_records
        .iter()
        .filter(|record| record_matches(record, &filter))
        .cloned()
        .collect();
    rows.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(rows)
}

/// R1044000: as `Tx::game_records_fold_pending`; no ledger row (put in by hand) means pending. R1715000:
/// an unreadable record is marked folded, emptied and counted nowhere, holding back none behind.
pub fn game_records_fold_pending(f: &mut FakeTx<'_>, limit: usize) -> Result<FoldedRecords, StoreError> {
    call(f, "gameRecords.foldPending")?;
    let now = (f.guard.now)();
    let tables = f.tables();
    let mut pending: Vec<(String, Result<GameRecord, String>)> = tables
        .game_records
        .iter()
        .map(|record| (record.id.clone(), Ok(record.clone())))
        .chain(
            tables
                .unreadable_game_records
                .iter()
                .map(|(id, message)| (id.clone(), Err(message.clone()))),
        )
        .filter(|(id, _)| tables.game_record_ledger.get(id).is_none_or(|row| !row.folded))
        .collect();
    pending.sort_by(|a, b| a.0.cmp(&b.0));
    pending.truncate(limit);
    let mut batch = FoldedRecords::default();
    for (id, read) in pending {
        match read {
            Ok(record) => {
                Arc::make_mut(&mut tables.stats_totals).fold(&record, true);
                batch.folded += 1;
            }
            Err(message) => {
                tables.unreadable_game_records.shift_remove(&id);
                batch.unreadable.push(UnreadableGameRecord {
                    id: id.clone(),
                    message,
                });
            }
        }
        tables
            .game_record_ledger
            .entry(id)
            .or_insert(GameRecordLedgerRow {
                recorded_at: now,
                folded: false,
            })
            .folded = true;
    }
    // R5364000: as `game_records_insert_batch`; a record set aside folds nothing.
    if batch.folded > 0 {
        tables.stats_totals_generation += 1;
    }
    Ok(batch)
}

/// R1596000: as `Tx::game_records_unfiled`.
pub fn game_records_unfiled(
    f: &mut FakeTx<'_>,
    ended_after: i64,
    ended_before: i64,
) -> Result<Vec<String>, StoreError> {
    call(f, "gameRecords.unfiled")?;
    let tables: &FakeTables = f.tables();
    let mut unfiled: Vec<(i64, String)> = tables
        .matches
        .iter()
        .filter(|row| {
            row.status == MatchStatus::Finished
                && row.final_hash.is_some()
                && row.jlards_edition.is_none()
                && row
                    .finished_at
                    .is_some_and(|at| ended_after <= at && at < ended_before)
                && tables.results.iter().any(|result| result.match_id == row.id)
                && tables
                    .match_actions
                    .iter()
                    .any(|logged| logged.match_id == row.id)
                && !tables.game_record_ledger.contains_key(&row.id)
                && !tables.game_records.iter().any(|record| record.id == row.id)
        })
        .filter_map(|row| row.finished_at.map(|at| (at, row.id.clone())))
        .collect();
    unfiled.sort();
    Ok(unfiled.into_iter().map(|(_, id)| id).collect())
}

pub fn stats_totals_load(f: &mut FakeTx<'_>, query: &StatsTotalsQuery) -> Result<StatsTotals, StoreError> {
    // R4965000: records and game totals alone, one row per key, are no card-total load R3067000 counts.
    if query.cards == CardRows::None {
        call(f, "statsTotals.loadRecords")?;
    } else {
        call(f, "statsTotals.load")?;
    }
    if query.patch.is_none() && query.cards != CardRows::None {
        // R3067000: every patch's totals, counted apart from one patch's load.
        call(f, "statsTotals.loadAllPatches")?;
        // R5174000: and of those, a read no patch list bounds: on Postgres, every version's card totals.
        if query.cards.patches().is_none() {
            call(f, "statsTotals.loadWholeTable")?;
        }
    }
    let tables = f.tables();
    Ok(totals_read(
        &tables.stats_totals,
        &tables.stats_rollups,
        &tables.stats_thin,
        query,
    ))
}

/// SPEC §11 R5368000: as `Tx::stats_totals_roll_up`, into `stats_thin` and `stats_rollups` (R5387000).
pub fn stats_totals_roll_up(
    f: &mut FakeTx<'_>,
    version: &str,
    filing: &CardFiling,
) -> Result<u64, StoreError> {
    call(f, "statsTotals.rollUp")?;
    rollable(version, filing)?;
    let tables = f.tables();
    let keys: Vec<TotalsKey> = tables
        .stats_totals
        .cards
        .keys()
        .filter(|key| key.patch == version)
        .cloned()
        .collect();
    let mut moved = 0;
    for key in keys {
        let Some(cards) = Arc::make_mut(&mut tables.stats_totals).cards.shift_remove(&key) else {
            continue;
        };
        for (card, mut total) in cards {
            moved += 1;
            let thin = CardTotal {
                stats: thin_stats(&total.stats),
                ..CardTotal::new(&card)
            };
            add_card_total(
                tables.stats_thin.entry(key.clone()).or_default(),
                card.clone(),
                thin,
            );
            if let Some(first) = filing.file(version, &card) {
                // R5387000: a total folded before the bound holds every card it met, as the load cuts it.
                total.keep_co();
                let rolled = TotalsKey {
                    patch: first.to_string(),
                    ..key.clone()
                };
                add_card_total(tables.stats_rollups.entry(rolled).or_default(), card, total);
            }
        }
    }
    Ok(moved)
}

/// SPEC §11 R8150001: as `Tx::stats_rows_export`.
pub fn stats_rows_export(f: &mut FakeTx<'_>, source: GameSource) -> Result<StatsRows, StoreError> {
    call(f, "statsTotals.export")?;
    let tables = f.tables();
    let of = |rows: &CardRowsByKey| -> CardRowsByKey {
        rows.iter()
            .filter(|(key, _)| key.source == source)
            .map(|(key, cards)| (key.clone(), cards.clone()))
            .collect()
    };
    let held = &tables.stats_totals;
    Ok(StatsRows {
        totals: StatsTotals {
            records: (held.records.iter())
                .filter(|(key, _)| key.source == source)
                .map(|(key, records)| (key.clone(), *records))
                .collect(),
            cards: of(&held.cards),
            lists: IndexMap::new(),
            game_totals: (held.game_totals.iter())
                .filter(|(key, _)| key.source == source)
                .map(|(key, total)| (key.clone(), total.clone()))
                .collect(),
        },
        thin: of(&tables.stats_thin),
        rollups: of(&tables.stats_rollups),
        batches: tables.game_record_batches.clone(),
    })
}

pub fn stats_card_patches_held(f: &mut FakeTx<'_>, patches: &[String]) -> Result<Vec<String>, StoreError> {
    call(f, "statsTotals.patchesHeld")?;
    let held = &f.tables().stats_totals.cards;
    Ok(patches
        .iter()
        .filter(|patch| held.keys().any(|key| key.patch == **patch))
        .cloned()
        .collect())
}

/// R1044000 (R1454, R750000): the patch's live Best-of-1 human decklists, first held first.
pub fn stats_decklists(f: &mut FakeTx<'_>, patch: &str) -> Result<Vec<ListTotal>, StoreError> {
    call(f, "statsTotals.decklists")?;
    Ok(f.tables().stats_totals.decklists(patch))
}

// The card statistics' kept answers (R5364000)

pub fn stats_totals_generation(f: &mut FakeTx<'_>) -> Result<i64, StoreError> {
    call(f, "statsTotals.generation")?;
    Ok(f.tables().stats_totals_generation)
}

pub fn stats_answers_get(
    f: &mut FakeTx<'_>,
    key: &str,
    catalog_version: &str,
) -> Result<Option<StatsAnswerRow>, StoreError> {
    call(f, "statsAnswers.get")?;
    Ok(f.tables()
        .stats_answers
        .get(key)
        .filter(|row| row.catalog_version == catalog_version)
        .cloned())
}

pub fn stats_answers_put(f: &mut FakeTx<'_>, answers: &[StatsAnswerRow]) -> Result<(), StoreError> {
    call(f, "statsAnswers.put")?;
    let rows = &mut f.tables().stats_answers;
    for answer in answers {
        rows.insert(answer.key.clone(), answer.clone());
    }
    Ok(())
}

pub fn stats_answers_clear(f: &mut FakeTx<'_>) -> Result<(), StoreError> {
    call(f, "statsAnswers.clear")?;
    f.tables().stats_answers.clear();
    Ok(())
}

// Play telemetry (SPEC §9.11, R1442)

/// R1442: whether `seat`'s account in `match_id` is still held; the fake keeps a deleted account's id where
/// Postgres empties the seat.
fn telemetry_seat_held(tables: &FakeTables, match_id: &str, seat: PlayerId) -> bool {
    tables.matches.iter().any(|row| {
        row.id == match_id && {
            let profile_id = if seat == PlayerId::P1 {
                &row.players.0
            } else {
                &row.players.1
            };
            tables.profiles.iter().any(|profile| &profile.id == profile_id)
        }
    })
}

pub fn play_telemetry_insert(f: &mut FakeTx<'_>, telemetry: &PlayTelemetry) -> Result<(), StoreError> {
    call(f, "playTelemetry.insert")?;
    let tables = f.tables();
    let named = telemetry
        .action_timings
        .iter()
        .map(|row| &row.match_id)
        .chain(telemetry.emote_events.iter().map(|row| &row.match_id))
        .chain(telemetry.match_signals.iter().map(|row| &row.match_id));
    for match_id in named {
        if !tables.matches.iter().any(|row| &row.id == match_id) {
            return Err(StoreError::from(format!(
                "play telemetry names no match {match_id}"
            )));
        }
    }
    for row in &telemetry.action_timings {
        if telemetry_seat_held(tables, &row.match_id, row.seat)
            && !tables
                .action_timings
                .iter()
                .any(|held| held.match_id == row.match_id && held.seq == row.seq)
        {
            tables.action_timings.push(row.clone());
        }
    }
    for row in &telemetry.emote_events {
        if telemetry_seat_held(tables, &row.match_id, row.seat)
            && !tables
                .emote_events
                .iter()
                .any(|held| held.match_id == row.match_id && held.ordinal == row.ordinal)
        {
            tables.emote_events.push(row.clone());
        }
    }
    for row in &telemetry.match_signals {
        if telemetry_seat_held(tables, &row.match_id, row.seat)
            && !tables
                .match_signals
                .iter()
                .any(|held| held.match_id == row.match_id && held.seat == row.seat)
        {
            tables.match_signals.push(row.clone());
        }
    }
    Ok(())
}

/// R672, R1442: marks the seat's offer and whether it made the rematch; a made offer stays.
pub fn play_telemetry_note_rematch(
    f: &mut FakeTx<'_>,
    match_id: &str,
    seat: PlayerId,
    made: bool,
) -> Result<(), StoreError> {
    call(f, "playTelemetry.noteRematch")?;
    if let Some(row) = f
        .tables()
        .match_signals
        .iter_mut()
        .find(|row| row.match_id == match_id && row.seat == seat)
    {
        row.rematch_offered = true;
        row.rematch_accepted = row.rematch_accepted || made;
    }
    Ok(())
}

pub fn play_telemetry_of(f: &mut FakeTx<'_>, match_id: &str) -> Result<PlayTelemetry, StoreError> {
    call(f, "playTelemetry.of")?;
    let tables = f.tables();
    let mut action_timings: Vec<ActionTimingRow> = tables
        .action_timings
        .iter()
        .filter(|row| row.match_id == match_id)
        .cloned()
        .collect();
    action_timings.sort_by_key(|row| row.seq);
    let mut emote_events: Vec<EmoteEventRow> = tables
        .emote_events
        .iter()
        .filter(|row| row.match_id == match_id)
        .cloned()
        .collect();
    emote_events.sort_by_key(|row| row.ordinal);
    let mut match_signals: Vec<MatchSignalRow> = tables
        .match_signals
        .iter()
        .filter(|row| row.match_id == match_id)
        .cloned()
        .collect();
    match_signals.sort_by_key(|row| row.seat);
    Ok(PlayTelemetry {
        action_timings,
        emote_events,
        match_signals,
    })
}

pub fn play_telemetry_timings(f: &mut FakeTx<'_>) -> Result<Vec<ActionTimingRow>, StoreError> {
    call(f, "playTelemetry.timings")?;
    let mut rows = f.tables().action_timings.clone();
    rows.sort_by(|a, b| a.match_id.cmp(&b.match_id).then(a.seq.cmp(&b.seq)));
    Ok(rows)
}

pub fn play_telemetry_emotes(f: &mut FakeTx<'_>) -> Result<Vec<EmoteEventRow>, StoreError> {
    call(f, "playTelemetry.emotes")?;
    let mut rows = f.tables().emote_events.clone();
    rows.sort_by(|a, b| a.match_id.cmp(&b.match_id).then(a.ordinal.cmp(&b.ordinal)));
    Ok(rows)
}

/// As `Tx::play_telemetry_outcomes`: a win reads the match's seats, not the credited ones (R677); a rematch
/// could follow when ranked and in no series.
pub fn play_telemetry_outcomes(f: &mut FakeTx<'_>) -> Result<Vec<SignalOutcomeRow>, StoreError> {
    call(f, "playTelemetry.outcomes")?;
    let tables = f.tables();
    let mut rows: Vec<SignalOutcomeRow> = tables
        .match_signals
        .iter()
        .filter_map(|signal| {
            let result = tables
                .results
                .iter()
                .find(|row| row.match_id == signal.match_id)?;
            let found = tables.matches.iter().find(|row| row.id == signal.match_id)?;
            let profile = match signal.seat {
                PlayerId::P1 => &found.players.0,
                PlayerId::P2 => &found.players.1,
            };
            let in_series = tables
                .series
                .iter()
                .any(|series| series.games.iter().any(|game| game.match_id == signal.match_id));
            Some(SignalOutcomeRow {
                signal: signal.clone(),
                won: result.winner_profile_id.as_ref().map(|winner| winner == profile),
                reason: result.reason,
                turns: result.turns,
                rematchable: found.ranked == Some(true) && !in_series,
            })
        })
        .collect();
    rows.sort_by(|a, b| {
        a.signal
            .match_id
            .cmp(&b.signal.match_id)
            .then(a.signal.seat.cmp(&b.signal.seat))
    });
    Ok(rows)
}

// Player statistics on the account (SPEC §9.11, R639, R654)

/// A counter as the summary counts it: a positive safe integer, or 0.
fn count_number(value: Option<&Value>) -> i64 {
    const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;
    match value.and_then(Value::as_f64) {
        Some(x) if x.fract() == 0.0 && x.abs() <= MAX_SAFE_INTEGER && x > 0.0 => x as i64,
        _ => 0,
    }
}

/// `Object.entries` of a stats bag's member: an object's members, an array's items by index, else nothing.
fn object_entries(value: Option<&Value>) -> Vec<(String, &Value)> {
    match value {
        Some(Value::Object(map)) => map.iter().map(|(key, item)| (key.clone(), item)).collect(),
        Some(Value::Array(items)) => items
            .iter()
            .enumerate()
            .map(|(i, item)| (i.to_string(), item))
            .collect(),
        _ => Vec::new(),
    }
}

/// A profile's public summary, read off its stats bag (R654).
pub fn to_public_player_summary(
    profile_id: &str,
    username: &str,
    stats: &IndexMap<String, Value>,
    updated_at: i64,
) -> PublicPlayerSummary {
    let games = count_number(stats.get("games"));
    let wins = count_number(stats.get("wins"));
    let losses = count_number(stats.get("losses"));
    let draws = count_number(stats.get("draws"));
    let win_rate = if games == 0 {
        None
    } else {
        Some(wins as f64 / games as f64)
    };

    let mut played_counts: Vec<FavoriteCard> = Vec::new();
    let mut nemesis_counts: Vec<FavoriteCard> = Vec::new();
    let mut total_destroyed = 0;
    let mut total_defeated = 0;

    for (id, counters) in object_entries(stats.get("cards")) {
        if !(counters.is_object() || counters.is_array()) {
            continue;
        }
        let played = count_number(counters.get("played"));
        let played_against = count_number(counters.get("playedAgainst"));
        let destroyed = count_number(counters.get("destroyed"));
        let defeated = count_number(counters.get("defeated"));

        if played > 0 {
            played_counts.push(FavoriteCard {
                id: id.clone(),
                count: played,
            });
        }
        if played_against > 0 {
            nemesis_counts.push(FavoriteCard {
                id: id.clone(),
                count: played_against,
            });
        }
        total_destroyed += destroyed;
        total_defeated += defeated;
    }

    played_counts.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.id.cmp(&b.id)));
    nemesis_counts.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.id.cmp(&b.id)));

    PublicPlayerSummary {
        profile_id: profile_id.to_string(),
        username: username.to_string(),
        games,
        wins,
        losses,
        draws,
        win_rate,
        favourite_cards: played_counts.into_iter().take(3).collect(),
        fun_stats: FunStats {
            nemesis_card_id: nemesis_counts.first().map(|card| card.id.clone()),
            total_destroyed,
            total_defeated,
        },
        updated_at,
    }
}

pub fn player_stats_get(f: &mut FakeTx<'_>, profile_id: &str) -> Result<Option<PlayerStatsRow>, StoreError> {
    call(f, "playerStats.get")?;
    Ok(f.tables()
        .player_stats
        .iter()
        .find(|r| r.profile_id == profile_id)
        .map(|row| PlayerStatsRow {
            profile_id: row.profile_id.clone(),
            stats: row.stats.clone(),
            is_private: row.is_private,
            updated_at: row.updated_at,
        }))
}

pub fn player_stats_put(
    f: &mut FakeTx<'_>,
    profile_id: &str,
    stats: &IndexMap<String, Value>,
    is_private: bool,
    at: i64,
) -> Result<(), StoreError> {
    call(f, "playerStats.put")?;
    let rows = &mut f.tables().player_stats;
    match rows.iter().position(|r| r.profile_id == profile_id) {
        Some(index) => {
            let created_at = rows[index].created_at;
            rows[index] = PlayerStatsTableRow {
                profile_id: profile_id.to_string(),
                stats: stats.clone(),
                is_private,
                created_at,
                updated_at: at,
            };
        }
        None => rows.push(PlayerStatsTableRow {
            profile_id: profile_id.to_string(),
            stats: stats.clone(),
            is_private,
            created_at: at,
            updated_at: at,
        }),
    }
    Ok(())
}

// Consent on the account (R757000, R757001)

pub fn consent_get(f: &mut FakeTx<'_>, profile_id: &str) -> Result<ConsentRow, StoreError> {
    call(f, "consent.get")?;
    let tables = f.tables();
    let age = tables.age_checks.iter().find(|row| row.profile_id == profile_id);
    let mut terms: Vec<TermsAcceptanceRow> = tables
        .terms_acceptances
        .iter()
        .filter(|row| row.profile_id == profile_id)
        .map(|row| TermsAcceptanceRow {
            version: row.version.clone(),
            source: row.source,
            accepted_at: row.accepted_at,
        })
        .collect();
    // `order by accepted_at, terms_version`, as pg.rs (code-point text order).
    terms.sort_by(|a, b| (a.accepted_at, &a.version).cmp(&(b.accepted_at, &b.version)));
    Ok(ConsentRow {
        profile_id: profile_id.to_string(),
        age_checked_at: age.map(|row| row.passed_at),
        age_min: age.map(|row| row.min_age),
        terms,
    })
}

pub fn consent_record_age(
    f: &mut FakeTx<'_>,
    profile_id: &str,
    min_age: i32,
    at: i64,
) -> Result<(), StoreError> {
    call(f, "consent.recordAge")?;
    let rows = &mut f.tables().age_checks;
    if !rows.iter().any(|row| row.profile_id == profile_id) {
        rows.push(AgeCheckTableRow {
            profile_id: profile_id.to_string(),
            min_age,
            passed_at: at,
        });
    }
    Ok(())
}

pub fn consent_record_terms(
    f: &mut FakeTx<'_>,
    profile_id: &str,
    version: &str,
    source: TermsSource,
    at: i64,
) -> Result<(), StoreError> {
    call(f, "consent.recordTerms")?;
    let rows = &mut f.tables().terms_acceptances;
    if !rows
        .iter()
        .any(|row| row.profile_id == profile_id && row.version == version)
    {
        rows.push(TermsAcceptanceTableRow {
            profile_id: profile_id.to_string(),
            version: version.to_string(),
            source,
            accepted_at: at,
        });
    }
    Ok(())
}

pub fn player_stats_list_public(
    f: &mut FakeTx<'_>,
    options: &PlayerStatsListOptions,
) -> Result<Vec<PublicPlayerSummary>, StoreError> {
    call(f, "playerStats.listPublic")?;
    // R1436: matched by the clash key (R1434) plus its tag, as pg.rs matches it.
    let term = username_key(options.search.clone().unwrap_or_default().trim());
    let all = f.tables();
    // Each profile's shown username and searched text; R3911000: banned ones drop off list and search.
    let profile_map: IndexMap<&str, (String, String)> = all
        .profiles
        .iter()
        .filter(|p| p.status != ProfileStatus::Banned)
        .map(|p| {
            let searched = match p.username_tag {
                Some(tag) => format!("{}#{tag}", p.username_key),
                None => p.username_key.clone(),
            };
            (p.id.as_str(), (p.username(), searched))
        })
        .collect();

    let mut public_rows: Vec<(&PlayerStatsTableRow, &str)> = all
        .player_stats
        .iter()
        .filter(|r| !r.is_private)
        .filter_map(|r| {
            let (username, searched) = profile_map.get(r.profile_id.as_str())?;
            (term.is_empty() || searched.contains(&term)).then_some((r, username.as_str()))
        })
        .collect();

    let order = |a: (i64, i64, &str), b: (i64, i64, &str)| {
        b.0.cmp(&a.0)
            .then_with(|| b.1.cmp(&a.1))
            .then_with(|| a.2.cmp(b.2))
    };
    fn key_of(row: &PlayerStatsTableRow) -> (i64, i64, &str) {
        (
            count_number(row.stats.get("games")),
            row.updated_at,
            row.profile_id.as_str(),
        )
    }
    public_rows.sort_by(|a, b| order(key_of(a.0), key_of(b.0)));
    // R6388000: keep the rows strictly after the cursor's.
    if let Some(cursor) = &options.before {
        let edge = (cursor.games, cursor.updated_at, cursor.profile_id.as_str());
        public_rows.retain(|(row, _)| order(edge, key_of(row)).is_lt());
    }

    Ok(public_rows
        .into_iter()
        .skip(usize::try_from(options.offset).unwrap_or(usize::MAX))
        .take(usize::try_from(options.limit).unwrap_or(0))
        .map(|(row, username)| {
            to_public_player_summary(&row.profile_id, username, &row.stats, row.updated_at)
        })
        .collect())
}

// Account deletion and the retention purge

/// Drops the rows `wanted` refuses; answers how many.
fn keep_only<T>(rows: &mut Vec<T>, wanted: impl FnMut(&T) -> bool) -> usize {
    let before = rows.len();
    rows.retain(wanted);
    before - rows.len()
}

/// `Tx::profiles_remove`, as Postgres, telemetry too (R1442); a finished match keeps the id where Postgres
/// empties the seat (`db/pg.rs`, KNOWN DIVERGENCES), and a read of it finds no profile.
pub fn remove_profile_rows(tables: &mut FakeTables, profile_id: &str) -> bool {
    if keep_only(&mut tables.profiles, |row| row.id != profile_id) == 0 {
        return false;
    }
    keep_only(&mut tables.device_accounts, |row| row.profile_id != profile_id);
    keep_only(&mut tables.guest_places, |row| row.profile_id != profile_id);
    // A bot's row too.
    keep_only(&mut tables.ladder_bots, |row| row.profile_id != profile_id);
    let tokens: Vec<String> = tables
        .bot_tokens
        .iter()
        .filter(|token| token.profile_id == profile_id)
        .map(|token| token.id.clone())
        .collect();
    keep_only(&mut tables.bot_tokens, |token| token.profile_id != profile_id);
    keep_only(&mut tables.bot_ledger_stamps, |stamp| {
        !tokens.contains(&stamp.token_id)
    });
    keep_only(&mut tables.bot_standings, |kept| !tokens.contains(&kept.token_id));
    // R7861004, R7861007: its arena tickets and ratings (`on delete cascade`).
    keep_only(&mut tables.bot_arena_tickets, |row| row.profile_id != profile_id);
    keep_only(&mut tables.bot_arena_ratings, |row| row.profile_id != profile_id);
    // R7862004, R7862007, R7862009: its tokens' ladder rows, reports and seats (`on delete cascade`).
    keep_only(&mut tables.bot_people_ratings, |row| row.profile_id != profile_id);
    keep_only(&mut tables.bot_people_ranks, |row| row.profile_id != profile_id);
    keep_only(&mut tables.bot_people_seats, |row| row.profile_id != profile_id);
    keep_only(&mut tables.bot_reports, |row| row.reporter_id != profile_id);
    // R8356001, R8358001: its puzzle attempts, Rush runs and row (`on delete cascade`); the puzzles stay.
    keep_only(&mut tables.puzzles.attempts, |row| row.profile_id != profile_id);
    keep_only(&mut tables.puzzles.profiles, |row| row.profile_id != profile_id);
    keep_only(&mut tables.puzzles.rushes, |row| row.profile_id != profile_id);
    // R8359001: its battles stand without it (`on delete set null`); R8359002: its challenges go.
    for battle in &mut tables.puzzles.battles {
        battle.forget(profile_id);
    }
    keep_only(&mut tables.puzzles.challenges, |row| {
        row.from_profile != profile_id && row.to_profile != profile_id
    });
    // R1442: the telemetry of every seat the profile held goes; the opponent's stays.
    let held: IndexSet<(String, PlayerId)> = tables
        .matches
        .iter()
        .flat_map(|row| {
            [
                (row.players.0 == profile_id).then(|| (row.id.clone(), PlayerId::P1)),
                (row.players.1 == profile_id).then(|| (row.id.clone(), PlayerId::P2)),
            ]
        })
        .flatten()
        .collect();
    let seat_held = |match_id: &str, seat: PlayerId| held.contains(&(match_id.to_string(), seat));
    keep_only(&mut tables.action_timings, |row| {
        !seat_held(&row.match_id, row.seat)
    });
    keep_only(&mut tables.emote_events, |row| {
        !seat_held(&row.match_id, row.seat)
    });
    keep_only(&mut tables.match_signals, |row| {
        !seat_held(&row.match_id, row.seat)
    });
    for attempt in tables.attempts.iter_mut() {
        if attempt.profile_id.as_deref() == Some(profile_id) {
            attempt.profile_id = None;
        }
    }
    keep_only(&mut tables.collection, |row| row.profile_id != profile_id);
    keep_only(&mut tables.grants, |row| row.profile_id != profile_id);
    keep_only(&mut tables.decks, |row| row.profile_id != profile_id);
    keep_only(&mut tables.trios, |row| row.profile_id != profile_id);
    // R2100000: deck versions cascade.
    keep_only(&mut tables.deck_versions, |row| row.profile_id != profile_id);
    keep_only(&mut tables.tutorial, |row| row.profile_id != profile_id);
    keep_only(&mut tables.player_settings, |row| row.profile_id != profile_id);
    keep_only(&mut tables.last_boards, |row| row.profile_id != profile_id);
    keep_only(&mut tables.player_stats, |row| row.profile_id != profile_id);
    // Age check and terms acceptances cascade.
    keep_only(&mut tables.age_checks, |row| row.profile_id != profile_id);
    keep_only(&mut tables.terms_acceptances, |row| row.profile_id != profile_id);
    // Social rows cascade too.
    remove_social_rows(tables, profile_id);
    keep_only(&mut tables.tickets, |row| row.profile_id != profile_id);
    keep_only(&mut tables.rooms, |row| {
        !(row.host_profile_id == profile_id && row.guest_profile_id.is_none())
    });
    // Season rows go; its rated games stay for the other player, this side emptied (`on delete set null`).
    keep_only(&mut tables.season_ranks, |row| row.profile_id != profile_id);
    for game in tables.rated_games.iter_mut() {
        for side in [&mut game.sides.0, &mut game.sides.1] {
            if side.profile_id.as_deref() == Some(profile_id) {
                side.profile_id = None;
            }
        }
    }
    // So do its replay shares.
    remove_watch_rows(tables, profile_id);
    // Duos co-op (R1497000): rooms cascade with either person; their seat on each co-op match empties.
    crate::duos::store::remove_duos_rows(&mut tables.duos, profile_id);
    crate::battlegrounds::store::remove_rows(&mut tables.battlegrounds, profile_id);
    // Lobbies cascade with host or guest.
    crate::lobby::store::remove_lobby_rows(&mut tables.lobbies, profile_id);
    // Economy holdings and ledgers cascade with the profile.
    crate::economy::store::remove_economy_rows(&mut tables.economy, profile_id);
    // Hand-set ratings and their ledger cascade; audit rows and posts forget it (`on delete set null`).
    crate::admin::store::remove_admin_rows(&mut tables.admin, profile_id);
    // Daily rows cascade; its daily seats empty, each game staying for the other player (R4621000).
    remove_daily_rows(&mut tables.daily, profile_id);
    // Notifications cascade with the profile they tell or name.
    crate::notifications::store::remove_notification_rows(&mut tables.notifications, profile_id);
    true
}

/// R679, as `app.forget_voided_match`: a live match with no result goes with its log; what pointed at it
/// lets go (`on delete set null`).
pub fn forget_voided_rows(tables: &mut FakeTables, match_id: &str) {
    let Some(row) = tables.matches.iter().find(|row| row.id == match_id) else {
        return;
    };
    if row.status != MatchStatus::Live {
        return;
    }
    if tables.results.iter().any(|row| row.match_id == match_id) {
        return;
    }
    keep_only(&mut tables.matches, |row| row.id != match_id);
    keep_only(&mut tables.match_actions, |row| row.match_id != match_id);
    // The checkpoint goes too (`on delete cascade`).
    keep_only(&mut tables.match_checkpoints, |row| row.match_id != match_id);
    // So does its daily game.
    keep_only(&mut tables.daily.games, |row| row.match_id != match_id);
    // And its bot conduct, had any been written (R7859005, `on delete cascade`).
    keep_only(&mut tables.bot_conduct, |row| row.match_id != match_id);
    // And its arena row (R7861003, `on delete cascade`).
    keep_only(&mut tables.bot_arena_matches, |row| row.match_id != match_id);
    keep_only(&mut tables.bot_people_seats, |row| {
        row.match_id.as_deref() != Some(match_id)
    });
    keep_only(&mut tables.bot_reports, |row| row.match_id != match_id);
    for profile in tables.profiles.iter_mut() {
        if profile.in_match_id.as_deref() == Some(match_id) {
            profile.in_match_id = None;
        }
    }
    for ticket in tables.tickets.iter_mut() {
        if ticket.match_id.as_deref() == Some(match_id) {
            ticket.match_id = None;
        }
    }
}

/// The root `purge_expired`.
pub fn purge_expired_rows(tables: &mut FakeTables, input: &RetentionPurgeInput) -> RetentionPurgeResult {
    let code_attempts = keep_only(&mut tables.attempts, |row| row.at >= input.code_attempts_before);
    let expired: IndexSet<String> = tables
        .matches
        .iter()
        .filter(|row| {
            row.status == MatchStatus::Finished
                && row
                    .finished_at
                    .is_some_and(|finished_at| finished_at < input.match_actions_ended_before)
        })
        .map(|row| row.id.clone())
        .collect();
    let match_actions = keep_only(&mut tables.match_actions, |row| !expired.contains(&row.match_id));
    // R1442: the play telemetry, on its own cutoff.
    let telemetry_expired: IndexSet<String> = tables
        .matches
        .iter()
        .filter(|row| {
            row.status == MatchStatus::Finished
                && row
                    .finished_at
                    .is_some_and(|finished_at| finished_at < input.play_telemetry_ended_before)
        })
        .map(|row| row.id.clone())
        .collect();
    let play_telemetry = keep_only(&mut tables.action_timings, |row| {
        !telemetry_expired.contains(&row.match_id)
    }) + keep_only(&mut tables.emote_events, |row| {
        !telemetry_expired.contains(&row.match_id)
    }) + keep_only(&mut tables.match_signals, |row| {
        !telemetry_expired.contains(&row.match_id)
    });
    // R1044001: a folded record's detail, on its own cutoff; its ledger row stays.
    let ledger = &tables.game_record_ledger;
    let game_records = keep_only(&mut tables.game_records, |record| {
        !ledger
            .get(&record.id)
            .is_some_and(|row| row.folded && row.recorded_at < input.game_records_recorded_before)
    });
    RetentionPurgeResult {
        code_attempts: code_attempts as i64,
        match_actions: match_actions as i64,
        play_telemetry: play_telemetry as i64,
        game_records: game_records as i64,
    }
}

// The ranked ladder (SPEC §9.12), reading `profiles` for ratings as Postgres joins `public.profiles`.

fn by_profile_id(a: &str, b: &str) -> std::cmp::Ordering {
    a.cmp(b)
}

/// The transaction's one lock serializes everything already.
pub fn ranked_lock_seasons(f: &mut FakeTx<'_>) -> Result<(), StoreError> {
    call(f, "ranked.lockSeasons")?;
    Ok(())
}

pub fn ranked_share_seasons(f: &mut FakeTx<'_>) -> Result<(), StoreError> {
    call(f, "ranked.shareSeasons")?;
    Ok(())
}

pub fn ranked_seasons(f: &mut FakeTx<'_>) -> Result<Vec<Season>, StoreError> {
    call(f, "ranked.seasons")?;
    let mut rows = f.tables().seasons.clone();
    rows.sort_by(|a, b| a.started_at.cmp(&b.started_at).then_with(|| a.id.cmp(&b.id)));
    Ok(rows)
}

pub fn ranked_create_season(f: &mut FakeTx<'_>, season: &Season) -> Result<bool, StoreError> {
    call(f, "ranked.createSeason")?;
    if f.tables().seasons.iter().any(|row| row.id == season.id) {
        return Ok(false);
    }
    f.tables().seasons.push(season.clone());
    Ok(true)
}

/// R609, R2778000: as `Tx::ranked_rated_players`; bots are not profiles, so never in it.
pub fn ranked_rated_players(f: &mut FakeTx<'_>, ladder: Ladder) -> Result<Vec<ResetPlayer>, StoreError> {
    call(f, "ranked.ratedPlayers")?;
    let tables = f.tables();
    let mut ids: IndexSet<String> = IndexSet::new();
    for game in &tables.rated_games {
        for side in [&game.sides.0, &game.sides.1] {
            if let (Some(profile_id), None) = (&side.profile_id, &side.bot_id) {
                ids.insert(profile_id.clone());
            }
        }
    }
    let mut players: Vec<ResetPlayer> = ids
        .into_iter()
        .filter_map(|profile_id| {
            let profile = tables.profiles.iter().find(|row| row.id == profile_id)?;
            Some(ResetPlayer {
                glicko: profile.glicko(ladder),
                profile_id,
            })
        })
        .collect();
    players.sort_by(|a, b| by_profile_id(&a.profile_id, &b.profile_id));
    Ok(players)
}

pub fn ranked_reset_ratings(
    f: &mut FakeTx<'_>,
    ladder: Ladder,
    changes: &[ResetChange],
) -> Result<(), StoreError> {
    call(f, "ranked.resetRatings")?;
    let tables = f.tables();
    for change in changes {
        let Some(profile) = profile_of(tables, &change.profile_id) else {
            continue;
        };
        set_glicko_on(profile, ladder, &change.after);
    }
    Ok(())
}

/// R640000: a bot's row carries its own rating (R610), as Postgres's join reads it, marked `bot`; R2778000:
/// `ladder`'s rows.
pub fn ranked_standings(
    f: &mut FakeTx<'_>,
    season_id: &str,
    ladder: Ladder,
) -> Result<Vec<SeasonStanding>, StoreError> {
    call(f, "ranked.standings")?;
    Ok(season_standings(f.tables(), season_id, ladder, |_| true))
}

/// As Postgres's filter cuts it (`Tx::ranked_standings_subset`).
pub fn ranked_standings_subset(
    f: &mut FakeTx<'_>,
    season_id: &str,
    ladder: Ladder,
    profile_ids: &[String],
    min_ladder: i32,
) -> Result<Vec<SeasonStanding>, StoreError> {
    call(f, "ranked.standingsSubset")?;
    Ok(season_standings(f.tables(), season_id, ladder, |row| {
        profile_ids.contains(&row.profile_id) || row.ladder.is_some_and(|ladder| ladder >= min_ladder)
    }))
}

/// As `Tx::ranked_placed_counts`, through the shared `counts` Postgres's filter copies.
pub fn ranked_placed_counts(
    f: &mut FakeTx<'_>,
    season_id: &str,
    ladder: Ladder,
    ratings: [f64; 2],
    excluding: &[String],
    strict: bool,
) -> Result<[PlacedCounts; 2], StoreError> {
    call(f, "ranked.placedCounts")?;
    let placed: Vec<f64> = season_standings(f.tables(), season_id, ladder, |row| {
        row.ladder.is_some() && !excluding.contains(&row.profile_id)
    })
    .iter()
    .filter(|standing| counts(standing, strict))
    .map(|standing| standing.rating)
    .collect();
    Ok(ratings.map(|rating| PlacedCounts::of(rating, &placed)))
}

/// The season's rows `keep` keeps, with the rating and `bot`, `hand_set` (R3074001) and `banned` (R3290000)
/// flags, by profile id: what both standings reads answer.
fn season_standings(
    tables: &FakeTables,
    season_id: &str,
    ladder: Ladder,
    keep: impl Fn(&SeasonRank) -> bool,
) -> Vec<SeasonStanding> {
    let mut rows: Vec<SeasonStanding> = tables
        .season_ranks
        .iter()
        .filter(|row| row.season_id == season_id && row.format == ladder)
        .filter(|row| keep(row))
        .filter_map(|row| {
            let profile = tables.profiles.iter().find(|p| p.id == row.profile_id)?;
            let bot = profile.kind == ProfileKind::Bot;
            let own = bot
                .then(|| {
                    tables
                        .bots
                        .iter()
                        .find(|rating| rating.bot_id == profile.id && rating.format == ladder)
                })
                .flatten();
            let hand_set = tables
                .admin
                .hand_set
                .iter()
                .any(|held| held.profile_id == profile.id && held.ladder == ladder);
            Some(SeasonStanding {
                rank: row.clone(),
                rating: own.map_or(profile.glicko(ladder).rating, |rating| rating.glicko.rating),
                bot,
                hand_set,
                banned: profile.status == ProfileStatus::Banned,
            })
        })
        .collect();
    rows.sort_by(|a, b| by_profile_id(&a.rank.profile_id, &b.rank.profile_id));
    rows
}

pub fn ranked_rank(
    f: &mut FakeTx<'_>,
    season_id: &str,
    profile_id: &str,
    ladder: Ladder,
) -> Result<Option<SeasonRank>, StoreError> {
    call(f, "ranked.rank")?;
    Ok(f.tables()
        .season_ranks
        .iter()
        .find(|rank| rank.season_id == season_id && rank.profile_id == profile_id && rank.format == ladder)
        .cloned())
}

/// R607: as `Tx::ranked_ranks_of`.
pub fn ranked_ranks_of(f: &mut FakeTx<'_>, profile_id: &str) -> Result<Vec<SeasonRank>, StoreError> {
    call(f, "ranked.ranksOf")?;
    let tables = f.tables();
    let order: IndexMap<&str, i64> = tables
        .seasons
        .iter()
        .map(|season| (season.id.as_str(), season.started_at))
        .collect();
    let started = |season_id: &str| order.get(season_id).copied().unwrap_or(0);
    let mut rows: Vec<SeasonRank> = tables
        .season_ranks
        .iter()
        .filter(|row| row.profile_id == profile_id)
        .cloned()
        .collect();
    rows.sort_by_key(|a| {
        (
            started(&a.season_id),
            Ladder::ALL.iter().position(|ladder| *ladder == a.format),
        )
    });
    Ok(rows)
}

pub fn ranked_put_rank(f: &mut FakeTx<'_>, row: &SeasonRank) -> Result<(), StoreError> {
    call(f, "ranked.putRank")?;
    let rows = &mut f.tables().season_ranks;
    match rows.iter_mut().find(|rank| {
        rank.season_id == row.season_id && rank.profile_id == row.profile_id && rank.format == row.format
    }) {
        None => rows.push(row.clone()),
        Some(existing) => {
            // As Postgres's upsert merges it: a `note_peak_jlorious` landing since the read is not lost.
            let peak = existing.peak_jlorious;
            *existing = row.clone();
            existing.peak_jlorious = match (peak, row.peak_jlorious) {
                (None, written) => written,
                (Some(stored), None) => Some(stored),
                (Some(stored), Some(written)) => Some(stored.min(written)),
            };
        }
    }
    Ok(())
}

pub fn ranked_note_peak_jlorious(
    f: &mut FakeTx<'_>,
    season_id: &str,
    ladder: Ladder,
    profile_id: &str,
    position: i64,
) -> Result<(), StoreError> {
    let position = i32::try_from(position).unwrap_or(i32::MAX);
    call(f, "ranked.notePeakJlorious")?;
    let Some(row) =
        f.tables().season_ranks.iter_mut().find(|rank| {
            rank.season_id == season_id && rank.profile_id == profile_id && rank.format == ladder
        })
    else {
        return Ok(());
    };
    row.peak_jlorious = Some(match row.peak_jlorious {
        None => position,
        Some(peak) => peak.min(position),
    });
    Ok(())
}

pub fn ranked_bot(f: &mut FakeTx<'_>, bot_id: &str, ladder: Ladder) -> Result<Option<BotRating>, StoreError> {
    call(f, "ranked.bot")?;
    Ok(f.tables()
        .bots
        .iter()
        .find(|bot| bot.bot_id == bot_id && bot.format == ladder)
        .cloned())
}

pub fn ranked_put_bot(f: &mut FakeTx<'_>, bot: &BotRating) -> Result<(), StoreError> {
    call(f, "ranked.putBot")?;
    let rows = &mut f.tables().bots;
    match rows
        .iter()
        .position(|row| row.bot_id == bot.bot_id && row.format == bot.format)
    {
        None => rows.push(bot.clone()),
        Some(at) => rows[at] = bot.clone(),
    }
    Ok(())
}

// The ladder bots (R1453, R1454, R1451, R1452)

pub fn bots_list(f: &mut FakeTx<'_>) -> Result<Vec<BotRow>, StoreError> {
    call(f, "bots.list")?;
    Ok(bot_rows(f, |_| true))
}

pub fn bots_get_many(f: &mut FakeTx<'_>, profile_ids: &[String]) -> Result<Vec<BotRow>, StoreError> {
    if profile_ids.is_empty() {
        return Ok(Vec::new());
    }
    call(f, "bots.getMany")?;
    Ok(bot_rows(f, |id| profile_ids.iter().any(|asked| asked == id)))
}

/// The joined rows of the bots `wanted` holds, in `bots_list`'s order. Records no call.
fn bot_rows(f: &mut FakeTx<'_>, wanted: impl Fn(&str) -> bool) -> Vec<BotRow> {
    let tables = f.tables();
    let mut rows: Vec<BotRow> = tables
        .ladder_bots
        .iter()
        .filter(|bot| wanted(&bot.profile_id))
        .filter_map(|bot| {
            let profile = tables.profiles.iter().find(|row| row.id == bot.profile_id)?;
            let rating = |ladder: Ladder| {
                tables
                    .bots
                    .iter()
                    .find(|row| row.bot_id == bot.profile_id && row.format == ladder)
                    .map_or(RATING_START, |row| row.glicko.rating)
            };
            Some(BotRow {
                profile_id: bot.profile_id.clone(),
                strength: bot.strength,
                speed: bot.speed,
                persona: bot.persona,
                active_from_hour: bot.active_from_hour,
                active_hours: bot.active_hours,
                decks: bot.decks.clone(),
                decks_catalog_version: bot.decks_catalog_version.clone(),
                trio: bot.trio.clone(),
                trio_catalog_version: bot.trio_catalog_version.clone(),
                created_at: profile.created_at,
                retired_at: bot.retired_at,
                rating: rating(Ladder::Constructed),
                random_rating: rating(Ladder::Random),
                jlards_rating: rating(Ladder::Jlards),
                in_match_id: profile.in_match_id.clone(),
                grinding: bot.grinding,
                grind_wins: bot.grind_wins,
                cosmetics: bot.cosmetics.clone(),
            })
        })
        .collect();
    rows.sort_by(|a, b| {
        a.created_at
            .cmp(&b.created_at)
            .then_with(|| a.profile_id.cmp(&b.profile_id))
    });
    rows
}

/// R1555000: `bots_list`'s join and order, without the decks, trio, cosmetics or ratings.
pub fn bots_states(f: &mut FakeTx<'_>) -> Result<Vec<BotState>, StoreError> {
    call(f, "bots.states")?;
    let tables = f.tables();
    let mut rows: Vec<(i64, BotState)> = tables
        .ladder_bots
        .iter()
        .filter_map(|bot| {
            let profile = tables.profiles.iter().find(|row| row.id == bot.profile_id)?;
            Some((
                profile.created_at,
                BotState {
                    profile_id: bot.profile_id.clone(),
                    in_match_id: profile.in_match_id.clone(),
                    grinding: bot.grinding,
                    retired_at: bot.retired_at,
                },
            ))
        })
        .collect();
    rows.sort_by(|(a_created, a), (b_created, b)| {
        a_created
            .cmp(b_created)
            .then_with(|| a.profile_id.cmp(&b.profile_id))
    });
    Ok(rows.into_iter().map(|(_, state)| state).collect())
}

/// R1454: an id that is taken is refused, as the primary key would.
pub fn bots_create(f: &mut FakeTx<'_>, bot: &NewBot) -> Result<(), StoreError> {
    call(f, "bots.create")?;
    let now = (f.guard.now)();
    let tables = f.tables();
    if tables.profiles.iter().any(|row| row.id == bot.profile_id) {
        return Err(StoreError::from(format!(
            "profiles.id is unique: {} is taken",
            bot.profile_id
        )));
    }
    let (username_base, key, tag) = default_username(&tables.profiles, ProfileKind::Bot);
    tables.profiles.push(Profile {
        id: bot.profile_id.clone(),
        kind: ProfileKind::Bot,
        user_id: bot.profile_id.clone(),
        email: String::new(),
        username_base,
        username_key: key,
        username_tag: tag,
        username_changed_at: None,
        username_prompted: false,
        status: ProfileStatus::Active,
        rating: RATING_START,
        rating_deviation: RATING_DEVIATION_START,
        rating_volatility: RATING_VOLATILITY_START,
        random_rating: RATING_START,
        random_rating_deviation: RATING_DEVIATION_START,
        random_rating_volatility: RATING_VOLATILITY_START,
        jlards_rating: RATING_START,
        jlards_rating_deviation: RATING_DEVIATION_START,
        jlards_rating_volatility: RATING_VOLATILITY_START,
        in_match_id: None,
        created_at: bot.created_at,
        activated: true,
        picture: None,
        frame: None,
    });
    tables.ladder_bots.push(BotTableRow {
        profile_id: bot.profile_id.clone(),
        strength: bot.strength,
        speed: bot.speed,
        persona: bot.persona,
        active_from_hour: bot.active_from_hour,
        active_hours: bot.active_hours,
        decks: bot.decks.clone(),
        decks_catalog_version: bot.decks_catalog_version.clone(),
        trio: None,
        trio_catalog_version: None,
        retired_at: None,
        grinding: false,
        grind_wins: 0,
        cosmetics: None,
    });
    // R2778000: the seed rating on every ladder.
    for ladder in Ladder::ALL {
        let rating = BotRating {
            bot_id: bot.profile_id.clone(),
            format: ladder,
            glicko: Glicko {
                rating: bot.seed_rating,
                deviation: RATING_DEVIATION_START,
                volatility: RATING_VOLATILITY_START,
            },
            games: 0,
            updated_at: now,
            ai_generation: None,
        };
        match tables
            .bots
            .iter()
            .position(|row| row.bot_id == rating.bot_id && row.format == ladder)
        {
            None => tables.bots.push(rating),
            Some(at) => tables.bots[at] = rating,
        }
    }
    Ok(())
}

fn bot_row_of<'t>(tables: &'t mut FakeTables, profile_id: &str) -> Result<&'t mut BotTableRow, StoreError> {
    tables
        .ladder_bots
        .iter_mut()
        .find(|row| row.profile_id == profile_id)
        .ok_or_else(|| StoreError::from(format!("no bot {profile_id}")))
}

pub fn bots_set_retired(f: &mut FakeTx<'_>, profile_id: &str, at: Option<i64>) -> Result<(), StoreError> {
    call(f, "bots.setRetired")?;
    bot_row_of(f.tables(), profile_id)?.retired_at = at;
    Ok(())
}

pub fn bots_set_decks(
    f: &mut FakeTx<'_>,
    profile_id: &str,
    decks: &[BotDeck],
    catalog_version: &str,
) -> Result<(), StoreError> {
    call(f, "bots.setDecks")?;
    let row = bot_row_of(f.tables(), profile_id)?;
    row.decks = decks.to_vec();
    row.decks_catalog_version = Some(catalog_version.to_string());
    Ok(())
}

pub fn bots_set_cosmetics(
    f: &mut FakeTx<'_>,
    profile_id: &str,
    cosmetics: &BotCosmetics,
) -> Result<(), StoreError> {
    call(f, "bots.setCosmetics")?;
    bot_row_of(f.tables(), profile_id)?.cosmetics = Some(cosmetics.clone());
    Ok(())
}

pub fn bots_set_trio(
    f: &mut FakeTx<'_>,
    profile_id: &str,
    trio: &FrozenTrio,
    catalog_version: &str,
) -> Result<(), StoreError> {
    call(f, "bots.setTrio")?;
    let row = bot_row_of(f.tables(), profile_id)?;
    row.trio = Some(trio.clone());
    row.trio_catalog_version = Some(catalog_version.to_string());
    Ok(())
}

/// R1453, R641000: the bot is free (`Tx::tickets_claim_for_bot`), as Postgres's `lock_free_bot` reads it.
fn bot_is_free(tables: &FakeTables, bot_id: &str) -> bool {
    tables
        .ladder_bots
        .iter()
        .any(|row| row.profile_id == bot_id && row.retired_at.is_none())
        && tables
            .profiles
            .iter()
            .any(|row| row.id == bot_id && row.kind == ProfileKind::Bot && row.in_match_id.is_none())
        && !in_open_series(tables, bot_id)
}

fn in_open_series(tables: &FakeTables, profile_id: &str) -> bool {
    tables.series.iter().any(|series| {
        series.status != SeriesStatus::Over
            && (series.sides.0.profile_id == profile_id || series.sides.1.profile_id == profile_id)
    })
}

/// No `open` skeleton here (`matches_discard_open`): the bot points at the reserved id.
pub fn tickets_claim_for_bot(
    f: &mut FakeTx<'_>,
    ticket_id: &str,
    bot_id: &str,
    match_id: &str,
    at: i64,
) -> Result<bool, StoreError> {
    call(f, "tickets.claimForBot")?;
    let tables = f.tables();
    if !bot_is_free(tables, bot_id) {
        return Ok(false);
    }
    let Some(ticket) = tables
        .tickets
        .iter_mut()
        .find(|ticket| ticket.id == ticket_id && ticket.status == TicketStatus::Open)
    else {
        return Ok(false);
    };
    ticket.status = TicketStatus::Matched;
    ticket.match_id = Some(match_id.to_string());
    tables.ticket_claims.insert(ticket_id.to_string(), at);
    if let Some(bot) = profile_of(tables, bot_id) {
        bot.in_match_id = Some(match_id.to_string());
    }
    tables.reserved.push(ReservedMatch {
        match_id: match_id.to_string(),
        claimed_at: at,
    });
    Ok(true)
}

pub fn tickets_claim_for_bot_series(
    f: &mut FakeTx<'_>,
    ticket_id: &str,
    bot_id: &str,
    match_id: &str,
    at: i64,
) -> Result<bool, StoreError> {
    call(f, "tickets.claimForBotSeries")?;
    let tables = f.tables();
    if !bot_is_free(tables, bot_id) {
        return Ok(false);
    }
    let Some(ticket) = tables.tickets.iter_mut().find(|ticket| {
        ticket.id == ticket_id && ticket.status == TicketStatus::Open && ticket.mode == QueueMode::Bo3
    }) else {
        return Ok(false);
    };
    ticket.status = TicketStatus::Matched;
    ticket.match_id = Some(match_id.to_string());
    tables.ticket_claims.insert(ticket_id.to_string(), at);
    tables.reserved.push(ReservedMatch {
        match_id: match_id.to_string(),
        claimed_at: at,
    });
    Ok(true)
}

/// R639000: as `tickets_claim_for_bot`, no skeleton: the bot points at the reserved id.
pub fn bots_claim_for_rematch(
    f: &mut FakeTx<'_>,
    bot_id: &str,
    _players: &(String, String),
    match_id: &str,
    _catalog_version: &str,
    at: i64,
) -> Result<bool, StoreError> {
    call(f, "bots.claimForRematch")?;
    let tables = f.tables();
    if !bot_is_free(tables, bot_id) {
        return Ok(false);
    }
    if let Some(bot) = profile_of(tables, bot_id) {
        bot.in_match_id = Some(match_id.to_string());
    }
    tables.reserved.push(ReservedMatch {
        match_id: match_id.to_string(),
        claimed_at: at,
    });
    Ok(true)
}

pub fn bots_set_grinding(f: &mut FakeTx<'_>, profile_id: &str, grinding: bool) -> Result<(), StoreError> {
    call(f, "bots.setGrinding")?;
    let row = bot_row_of(f.tables(), profile_id)?;
    row.grinding = grinding;
    row.grind_wins = 0;
    Ok(())
}

pub fn bots_note_grind_win(
    f: &mut FakeTx<'_>,
    bot_id: &str,
    step_games: i32,
    strongest: usize,
) -> Result<(), StoreError> {
    call(f, "bots.noteGrindWin")?;
    let Some(row) = f
        .tables()
        .ladder_bots
        .iter_mut()
        .find(|row| row.profile_id == bot_id && row.grinding)
    else {
        return Ok(());
    };
    if row.grind_wins + 1 >= step_games {
        row.strength = (row.strength + 1).min(strongest);
        row.grind_wins = 0;
    } else {
        row.grind_wins += 1;
    }
    Ok(())
}

/// R1555000: no skeleton, so both bots point at the reserved id.
pub fn bots_claim_pair(
    f: &mut FakeTx<'_>,
    players: &(String, String),
    match_id: &str,
    _catalog_version: &str,
    at: i64,
) -> Result<bool, StoreError> {
    call(f, "bots.claimPair")?;
    let tables = f.tables();
    if players.0 == players.1 || !bot_is_free(tables, &players.0) || !bot_is_free(tables, &players.1) {
        return Ok(false);
    }
    for bot_id in [&players.0, &players.1] {
        if let Some(bot) = profile_of(tables, bot_id) {
            bot.in_match_id = Some(match_id.to_string());
        }
    }
    tables.reserved.push(ReservedMatch {
        match_id: match_id.to_string(),
        claimed_at: at,
    });
    Ok(true)
}

/// R1454: as `Tx::bots_release_stale_starts`; a start that never ran left no match, so dropping the
/// reservation in `reserved` stands in for deleting the skeleton.
pub fn bots_release_stale_starts(f: &mut FakeTx<'_>, before: i64) -> Result<Vec<String>, StoreError> {
    call(f, "bots.releaseStaleStarts")?;
    let tables = f.tables();
    let stale: Vec<(String, String)> = tables
        .ladder_bots
        .iter()
        .filter_map(|row| {
            let profile = tables
                .profiles
                .iter()
                .find(|profile| profile.id == row.profile_id)?;
            let match_id = profile.in_match_id.clone()?;
            let claimed_before = tables
                .reserved
                .iter()
                .any(|reserved| reserved.match_id == match_id && reserved.claimed_at < before);
            let started = tables.matches.iter().any(|existing| existing.id == match_id);
            (claimed_before && !started).then(|| (row.profile_id.clone(), match_id))
        })
        .collect();
    for (_, match_id) in &stale {
        keep_only(&mut tables.reserved, |reserved| &reserved.match_id != match_id);
        for profile in tables.profiles.iter_mut() {
            if profile.in_match_id.as_deref() == Some(match_id.as_str()) {
                profile.in_match_id = None;
            }
        }
        for ticket in tables.tickets.iter_mut() {
            if ticket.match_id.as_deref() == Some(match_id.as_str()) {
                ticket.match_id = None;
            }
        }
    }
    Ok(stale.into_iter().map(|(bot_id, _)| bot_id).collect())
}

pub fn results_recent_opponents(
    f: &mut FakeTx<'_>,
    profile_id: &str,
    limit: usize,
) -> Result<Vec<String>, StoreError> {
    call(f, "results.recentOpponents")?;
    let mut mine: Vec<&ResultRow> = played_results(f.tables(), profile_id);
    mine.sort_by(|a, b| {
        b.ended_at
            .cmp(&a.ended_at)
            .then_with(|| b.match_id.cmp(&a.match_id))
    });
    Ok(mine
        .into_iter()
        .take(limit)
        .map(|row| {
            if row.players.0 == profile_id {
                row.players.1.clone()
            } else {
                row.players.0.clone()
            }
        })
        .collect())
}

pub fn results_recent_opponents_many(
    f: &mut FakeTx<'_>,
    profile_ids: &[&str],
    limit: usize,
) -> Result<Vec<Vec<String>>, StoreError> {
    call(f, "results.recentOpponentsMany")?;
    let tables = f.tables();
    Ok(profile_ids
        .iter()
        .map(|profile_id| {
            let mut mine: Vec<&ResultRow> = played_results(tables, profile_id);
            mine.sort_by(|a, b| {
                b.ended_at
                    .cmp(&a.ended_at)
                    .then_with(|| b.match_id.cmp(&a.match_id))
            });
            mine.into_iter()
                .take(limit)
                .map(|row| {
                    if row.players.0 == *profile_id {
                        row.players.1.clone()
                    } else {
                        row.players.0.clone()
                    }
                })
                .collect()
        })
        .collect())
}

/// R8984000: the profiles of a result's two seats that a person held: the match's seats and frozen loadouts,
/// as Postgres reads them; a result with no match row has no mark.
pub(crate) fn person_seats<'a>(tables: &'a FakeTables, result: &'a ResultRow) -> Vec<&'a str> {
    let Some(row) = tables.matches.iter().find(|row| row.id == result.match_id) else {
        return vec![result.players.0.as_str(), result.players.1.as_str()];
    };
    let automated = row
        .loadouts
        .as_ref()
        .map_or((false, false), |(p1, p2)| (p1.automated, p2.automated));
    [(&row.players.0, automated.0), (&row.players.1, automated.1)]
        .into_iter()
        .filter(|(_, automated)| !automated)
        .map(|(id, _)| id.as_str())
        .collect()
}

/// R1454: distinct people (no bot or deleted account) on a result ended at or after `since`, a seat a token
/// drove not one of them (R8984000).
pub fn results_count_active_humans(f: &mut FakeTx<'_>, since: i64) -> Result<i64, StoreError> {
    call(f, "results.countActiveHumans")?;
    let tables: &FakeTables = f.tables();
    let humans: IndexSet<&str> = tables
        .profiles
        .iter()
        .filter(|row| row.kind == ProfileKind::Human)
        .map(|row| row.id.as_str())
        .collect();
    let active: IndexSet<&str> = tables
        .results
        .iter()
        .filter(|row| row.ended_at >= since)
        .flat_map(|row| person_seats(tables, row))
        .filter(|id| humans.contains(id))
        .collect();
    Ok(active.len() as i64)
}

pub fn results_count_since(f: &mut FakeTx<'_>, since: i64) -> Result<i64, StoreError> {
    call(f, "results.countSince")?;
    Ok(results_since(f.tables(), since))
}

pub fn ranked_record_game(f: &mut FakeTx<'_>, row: &RatedGameRow) -> Result<(), StoreError> {
    call(f, "ranked.recordGame")?;
    if f.tables().rated_games.iter().any(|game| game.id == row.id) {
        return Err(StoreError::from(format!(
            "rated_games already holds a row for {}",
            row.id
        )));
    }
    f.tables().rated_games.push(row.clone());
    Ok(())
}

pub fn ranked_game(f: &mut FakeTx<'_>, id: &str) -> Result<Option<RatedGameRow>, StoreError> {
    call(f, "ranked.game")?;
    Ok(f.tables().rated_games.iter().find(|game| game.id == id).cloned())
}

pub fn ranked_bot_games_since(f: &mut FakeTx<'_>, since: i64) -> Result<Vec<RatedGameRow>, StoreError> {
    call(f, "ranked.botGamesSince")?;
    let mut games: Vec<RatedGameRow> = f
        .tables()
        .rated_games
        .iter()
        .filter(|game| {
            game.ended_at >= since && (game.sides.0.bot_id.is_some() || game.sides.1.bot_id.is_some())
        })
        .cloned()
        .collect();
    games.sort_by(|a, b| (a.ended_at, &a.id).cmp(&(b.ended_at, &b.id)));
    Ok(games)
}

// Social (SPEC S7), strict where Postgres is: unique keys (`challenges_open_pair_key` among them), no
// request to oneself, a message 1 to `CHAT_MAX_CHARS` long; rows cascade with either profile.

use crate::config::CHAT_MAX_CHARS;
use crate::db::store::{
    BlockRow, ChallengeRow, ChallengeState, ChatCursor, ChatMessageRow, ChatReportListing, ChatReportRow,
    FriendRequestRow, FriendshipRow,
};

/// Postgres's social tables; friends may always watch (R2615000), so no watching setting.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SocialTables {
    pub friend_requests: Vec<FriendRequestRow>,
    pub friendships: Vec<FriendshipRow>,
    pub blocks: Vec<BlockRow>,
    /// `public.presence`: each profile's last heartbeat, by profile id.
    pub presence: IndexMap<String, i64>,
    pub challenges: Vec<ChallengeRow>,
    pub chat_messages: Vec<ChatMessageRow>,
    pub chat_reports: Vec<ChatReportRow>,
}

/// The pair in the store's order, as `friendships`' check holds it (`a < b`).
fn friend_pair(x: &str, y: &str) -> (String, String) {
    if x < y {
        (x.to_string(), y.to_string())
    } else {
        (y.to_string(), x.to_string())
    }
}

/// Whether a `from` → `to` row joins `x` and `y`, either way.
fn joins(from: &str, to: &str, x: &str, y: &str) -> bool {
    (from == x && to == y) || (from == y && to == x)
}

/// Every social row naming the profile (`on delete cascade`), a deleted message's reports with it, and the
/// profile's own synthetic mark (R9898000).
pub fn remove_social_rows(tables: &mut FakeTables, profile_id: &str) {
    tables.synthetic.shift_remove(profile_id);
    let social = &mut tables.social;
    keep_only(&mut social.friend_requests, |row| {
        row.from_profile != profile_id && row.to_profile != profile_id
    });
    keep_only(&mut social.friendships, |row| {
        row.a != profile_id && row.b != profile_id
    });
    keep_only(&mut social.blocks, |row| {
        row.blocker != profile_id && row.blocked != profile_id
    });
    social.presence.shift_remove(profile_id);
    keep_only(&mut social.challenges, |row| {
        row.from_profile != profile_id && row.to_profile != profile_id
    });
    let gone: IndexSet<String> = social
        .chat_messages
        .iter()
        .filter(|row| row.from_profile == profile_id || row.to_profile == profile_id)
        .map(|row| row.id.clone())
        .collect();
    keep_only(&mut social.chat_messages, |row| !gone.contains(&row.id));
    keep_only(&mut social.chat_reports, |row| {
        row.reporter != profile_id && !gone.contains(&row.message_id)
    });
}

// friends (B43–B45)

pub fn friends_requests_of(
    f: &mut FakeTx<'_>,
    profile_id: &str,
) -> Result<Vec<FriendRequestRow>, StoreError> {
    call(f, "friends.requestsOf")?;
    let mut rows: Vec<FriendRequestRow> = f
        .tables()
        .social
        .friend_requests
        .iter()
        .filter(|row| row.from_profile == profile_id || row.to_profile == profile_id)
        .cloned()
        .collect();
    rows.sort_by(|a, b| (a.created_at, &a.id).cmp(&(b.created_at, &b.id)));
    Ok(rows)
}

pub fn friends_request_get(
    f: &mut FakeTx<'_>,
    request_id: &str,
) -> Result<Option<FriendRequestRow>, StoreError> {
    call(f, "friends.requestGet")?;
    Ok(f.tables()
        .social
        .friend_requests
        .iter()
        .find(|row| row.id == request_id)
        .cloned())
}

pub fn friends_request_between(
    f: &mut FakeTx<'_>,
    from: &str,
    to: &str,
) -> Result<Option<FriendRequestRow>, StoreError> {
    call(f, "friends.requestBetween")?;
    Ok(f.tables()
        .social
        .friend_requests
        .iter()
        .find(|row| row.from_profile == from && row.to_profile == to)
        .cloned())
}

/// As Postgres: the unique key answers false; a request to oneself or a reused id raises.
pub fn friends_request_create(f: &mut FakeTx<'_>, row: &FriendRequestRow) -> Result<bool, StoreError> {
    call(f, "friends.requestCreate")?;
    if row.from_profile == row.to_profile {
        return Err(StoreError::from(
            "friend_requests_check: a friend request to oneself".to_string(),
        ));
    }
    let requests = &mut f.tables().social.friend_requests;
    if requests.iter().any(|existing| existing.id == row.id) {
        return Err(StoreError::from(format!(
            "friend_requests.id is unique: {}",
            row.id
        )));
    }
    if requests
        .iter()
        .any(|existing| existing.from_profile == row.from_profile && existing.to_profile == row.to_profile)
    {
        return Ok(false);
    }
    requests.push(row.clone());
    Ok(true)
}

pub fn friends_request_delete(f: &mut FakeTx<'_>, request_id: &str) -> Result<bool, StoreError> {
    call(f, "friends.requestDelete")?;
    Ok(keep_only(&mut f.tables().social.friend_requests, |row| row.id != request_id) > 0)
}

pub fn friends_requests_delete_between(f: &mut FakeTx<'_>, x: &str, y: &str) -> Result<i64, StoreError> {
    call(f, "friends.requestsDeleteBetween")?;
    let gone = keep_only(&mut f.tables().social.friend_requests, |row| {
        !joins(&row.from_profile, &row.to_profile, x, y)
    });
    Ok(gone as i64)
}

pub fn friends_of(f: &mut FakeTx<'_>, profile_id: &str) -> Result<Vec<FriendshipRow>, StoreError> {
    call(f, "friends.of")?;
    let mut rows: Vec<FriendshipRow> = f
        .tables()
        .social
        .friendships
        .iter()
        .filter(|row| row.a == profile_id || row.b == profile_id)
        .cloned()
        .collect();
    rows.sort_by(|x, y| (x.since, &x.a, &x.b).cmp(&(y.since, &y.a, &y.b)));
    Ok(rows)
}

pub fn friends_count(f: &mut FakeTx<'_>, profile_id: &str) -> Result<i64, StoreError> {
    call(f, "friends.count")?;
    Ok(f.tables()
        .social
        .friendships
        .iter()
        .filter(|row| row.a == profile_id || row.b == profile_id)
        .count() as i64)
}

pub fn friends_get(f: &mut FakeTx<'_>, x: &str, y: &str) -> Result<Option<FriendshipRow>, StoreError> {
    call(f, "friends.get")?;
    let (a, b) = friend_pair(x, y);
    Ok(f.tables()
        .social
        .friendships
        .iter()
        .find(|row| row.a == a && row.b == b)
        .cloned())
}

/// The check `a < b` makes a friendship with oneself raise, as in Postgres.
pub fn friends_make(f: &mut FakeTx<'_>, x: &str, y: &str, at: i64) -> Result<FriendshipRow, StoreError> {
    call(f, "friends.make")?;
    if x == y {
        return Err(StoreError::from(
            "friendships_check: a friendship with oneself".to_string(),
        ));
    }
    let (a, b) = friend_pair(x, y);
    let social = &mut f.tables().social;
    keep_only(&mut social.friend_requests, |row| {
        !joins(&row.from_profile, &row.to_profile, x, y)
    });
    if let Some(existing) = social.friendships.iter().find(|row| row.a == a && row.b == b) {
        return Ok(existing.clone());
    }
    let row = FriendshipRow { a, b, since: at };
    social.friendships.push(row.clone());
    Ok(row)
}

pub fn friends_remove(f: &mut FakeTx<'_>, x: &str, y: &str) -> Result<bool, StoreError> {
    call(f, "friends.remove")?;
    let (a, b) = friend_pair(x, y);
    Ok(keep_only(&mut f.tables().social.friendships, |row| {
        !(row.a == a && row.b == b)
    }) > 0)
}

// blocks (B46)

pub fn blocks_of(f: &mut FakeTx<'_>, blocker: &str) -> Result<Vec<BlockRow>, StoreError> {
    call(f, "blocks.of")?;
    let mut rows: Vec<BlockRow> = f
        .tables()
        .social
        .blocks
        .iter()
        .filter(|row| row.blocker == blocker)
        .cloned()
        .collect();
    rows.sort_by(|x, y| (x.created_at, &x.blocked).cmp(&(y.created_at, &y.blocked)));
    Ok(rows)
}

pub fn blocks_between(f: &mut FakeTx<'_>, x: &str, y: &str) -> Result<bool, StoreError> {
    call(f, "blocks.between")?;
    Ok(f.tables()
        .social
        .blocks
        .iter()
        .any(|row| joins(&row.blocker, &row.blocked, x, y)))
}

pub fn blocks_between_many(
    f: &mut FakeTx<'_>,
    pairs: &[(String, String)],
) -> Result<BTreeSet<(String, String)>, StoreError> {
    call(f, "blocks.between_many")?;
    let blocks = &f.tables().social.blocks;
    Ok(pairs
        .iter()
        .filter(|(x, y)| blocks.iter().any(|row| joins(&row.blocker, &row.blocked, x, y)))
        .cloned()
        .collect())
}

pub fn blocks_with(
    f: &mut FakeTx<'_>,
    blocker: &str,
    candidates: &[String],
) -> Result<BTreeSet<String>, StoreError> {
    call(f, "blocks.with")?;
    let blocks = &f.tables().social.blocks;
    Ok(candidates
        .iter()
        .filter(|id| {
            blocks
                .iter()
                .any(|row| joins(&row.blocker, &row.blocked, blocker, id))
        })
        .cloned()
        .collect())
}

pub fn blocks_add(f: &mut FakeTx<'_>, blocker: &str, blocked: &str, at: i64) -> Result<(), StoreError> {
    call(f, "blocks.add")?;
    if blocker.eq_ignore_ascii_case(blocked) {
        return Err(StoreError::from("blocks_check: a block of oneself".to_string()));
    }
    let blocks = &mut f.tables().social.blocks;
    if !blocks
        .iter()
        .any(|row| row.blocker == blocker && row.blocked == blocked)
    {
        blocks.push(BlockRow {
            blocker: blocker.to_string(),
            blocked: blocked.to_string(),
            created_at: at,
        });
    }
    Ok(())
}

pub fn blocks_remove(f: &mut FakeTx<'_>, blocker: &str, blocked: &str) -> Result<bool, StoreError> {
    call(f, "blocks.remove")?;
    Ok(keep_only(&mut f.tables().social.blocks, |row| {
        !(row.blocker == blocker && row.blocked == blocked)
    }) > 0)
}

// presence (B47)

pub fn presence_touch(f: &mut FakeTx<'_>, profile_id: &str, at: i64) -> Result<(), StoreError> {
    call(f, "presence.touch")?;
    let seen = f
        .tables()
        .social
        .presence
        .entry(profile_id.to_string())
        .or_insert(at);
    *seen = (*seen).max(at);
    Ok(())
}

pub fn presence_last_seen(
    f: &mut FakeTx<'_>,
    profile_ids: &[String],
) -> Result<IndexMap<String, i64>, StoreError> {
    call(f, "presence.lastSeen")?;
    let presence = &f.tables().social.presence;
    Ok(profile_ids
        .iter()
        .filter_map(|id| presence.get(id).map(|seen| (id.clone(), *seen)))
        .collect())
}

pub fn presence_count_since(f: &mut FakeTx<'_>, since: i64) -> Result<i64, StoreError> {
    call(f, "presence.countSince")?;
    let presence = &f.tables().social.presence;
    Ok(presence.values().filter(|seen| **seen >= since).count() as i64)
}

pub fn presence_in_series(f: &mut FakeTx<'_>, profile_ids: &[String]) -> Result<Vec<String>, StoreError> {
    call(f, "presence.inSeries")?;
    let series = &f.tables().series;
    Ok(profile_ids
        .iter()
        .filter(|id| {
            series.iter().any(|row| {
                row.status != SeriesStatus::Over
                    && (row.sides.0.profile_id == **id || row.sides.1.profile_id == **id)
            })
        })
        .cloned()
        .collect())
}

/// The newest live match, the lower id on a tie, as `duos::store`'s `matches_live_for`.
pub fn presence_in_duos(
    f: &mut FakeTx<'_>,
    profile_ids: &[String],
) -> Result<IndexMap<String, String>, StoreError> {
    call(f, "presence.inDuos")?;
    let matches = &f.tables().duos.matches;
    Ok(profile_ids
        .iter()
        .filter_map(|id| {
            matches
                .iter()
                .filter(|row| row.ended_at.is_none() && row.seat_of(id).is_some())
                .max_by(|a, b| a.created_at.cmp(&b.created_at).then_with(|| b.id.cmp(&a.id)))
                .map(|row| (id.clone(), row.id.clone()))
        })
        .collect())
}

pub fn presence_watchable(
    f: &mut FakeTx<'_>,
    viewer: &str,
    profile_ids: &[String],
) -> Result<Vec<String>, StoreError> {
    call(f, "presence.watchable")?;
    let tables: &FakeTables = f.tables();
    Ok(profile_ids
        .iter()
        .filter(|id| {
            let Some(profile) = tables.profiles.iter().find(|row| row.id == **id) else {
                return false;
            };
            let Some(match_id) = profile.in_match_id.as_deref() else {
                return false;
            };
            let Some(row) = tables.matches.iter().find(|row| row.id == match_id) else {
                return false;
            };
            let seated = |who: &str| row.players.0 == who || row.players.1 == who;
            row.status == MatchStatus::Live
                && seated(id.as_str())
                && !seated(viewer)
                && friends_unblocked_in(tables, viewer, id.as_str())
        })
        .cloned()
        .collect())
}

pub fn presence_duos_blocked(
    f: &mut FakeTx<'_>,
    viewer: &str,
    match_ids: &[String],
) -> Result<Vec<String>, StoreError> {
    call(f, "presence.duosBlocked")?;
    let tables: &FakeTables = f.tables();
    Ok(match_ids
        .iter()
        .filter(|id| {
            tables.duos.matches.iter().any(|row| {
                row.id == **id
                    && tables.social.blocks.iter().any(|block| {
                        row.people()
                            .into_iter()
                            .any(|(_, person)| joins(&block.blocker, &block.blocked, viewer, person))
                    })
            })
        })
        .cloned()
        .collect())
}

// profiles (B46, B50)

pub fn profiles_find(f: &mut FakeTx<'_>, profile_id: &str) -> Result<Option<Profile>, StoreError> {
    call(f, "profiles.find")?;
    Ok(f.tables()
        .profiles
        .iter()
        .find(|row| row.id.eq_ignore_ascii_case(profile_id))
        .cloned())
}

// challenges (B48, B49)

/// A lapsed open row is marked expired before the insert, as `pg::challenges_create` does.
pub fn challenges_create(f: &mut FakeTx<'_>, row: &ChallengeRow, now: i64) -> Result<bool, StoreError> {
    call(f, "challenges.create")?;
    let challenges = &mut f.tables().social.challenges;
    if challenges.iter().any(|existing| existing.id == row.id) {
        return Err(StoreError::from(format!("challenges.id is unique: {}", row.id)));
    }
    let same_pair = |existing: &ChallengeRow| {
        existing.from_profile == row.from_profile
            && existing.to_profile == row.to_profile
            && existing.state == ChallengeState::Open
    };
    for existing in challenges.iter_mut() {
        if same_pair(&*existing) && existing.expires_at <= now {
            existing.state = ChallengeState::Expired;
        }
    }
    if challenges.iter().any(same_pair) {
        return Ok(false);
    }
    challenges.push(row.clone());
    Ok(true)
}

pub fn challenges_get(f: &mut FakeTx<'_>, challenge_id: &str) -> Result<Option<ChallengeRow>, StoreError> {
    call(f, "challenges.get")?;
    Ok(f.tables()
        .social
        .challenges
        .iter()
        .find(|row| row.id == challenge_id)
        .cloned())
}

pub fn challenges_open_of(
    f: &mut FakeTx<'_>,
    profile_id: &str,
    now: i64,
) -> Result<Vec<ChallengeRow>, StoreError> {
    call(f, "challenges.openOf")?;
    let mut rows: Vec<ChallengeRow> = f
        .tables()
        .social
        .challenges
        .iter()
        .filter(|row| {
            (row.from_profile == profile_id || row.to_profile == profile_id)
                && row.state == ChallengeState::Open
                && row.expires_at > now
        })
        .cloned()
        .collect();
    rows.sort_by(|a, b| (a.created_at, &a.id).cmp(&(b.created_at, &b.id)));
    Ok(rows)
}

/// The newest, should a code freed and minted again ever name two.
pub fn challenges_open_for_room(
    f: &mut FakeTx<'_>,
    code: &str,
    now: i64,
) -> Result<Option<ChallengeRow>, StoreError> {
    call(f, "challenges.openForRoom")?;
    Ok(f.tables()
        .social
        .challenges
        .iter()
        .filter(|row| row.room_code == code && row.state == ChallengeState::Open && row.expires_at > now)
        .max_by(|a, b| (a.created_at, &a.id).cmp(&(b.created_at, &b.id)))
        .cloned())
}

pub fn challenges_close(
    f: &mut FakeTx<'_>,
    challenge_id: &str,
    state: ChallengeState,
) -> Result<Option<ChallengeRow>, StoreError> {
    call(f, "challenges.close")?;
    let Some(row) = f
        .tables()
        .social
        .challenges
        .iter_mut()
        .find(|row| row.id == challenge_id && row.state == ChallengeState::Open)
    else {
        return Ok(None);
    };
    row.state = state;
    Ok(Some(row.clone()))
}

pub fn challenges_close_between(
    f: &mut FakeTx<'_>,
    x: &str,
    y: &str,
    state: ChallengeState,
) -> Result<Vec<ChallengeRow>, StoreError> {
    call(f, "challenges.closeBetween")?;
    let mut closed = Vec::new();
    for row in f.tables().social.challenges.iter_mut() {
        if row.state == ChallengeState::Open && joins(&row.from_profile, &row.to_profile, x, y) {
            row.state = state;
            closed.push(row.clone());
        }
    }
    Ok(closed)
}

pub fn challenges_accept_room(
    f: &mut FakeTx<'_>,
    code: &str,
    guest: &str,
    now: i64,
) -> Result<bool, StoreError> {
    call(f, "challenges.acceptRoom")?;
    let mut accepted = false;
    for row in f.tables().social.challenges.iter_mut() {
        if row.room_code == code
            && row.to_profile == guest
            && row.state == ChallengeState::Open
            && row.expires_at > now
        {
            row.state = ChallengeState::Accepted;
            accepted = true;
        }
    }
    Ok(accepted)
}

pub fn challenges_purge(f: &mut FakeTx<'_>, now: i64) -> Result<Vec<ChallengeRow>, StoreError> {
    call(f, "challenges.purge")?;
    let mut gone = Vec::new();
    f.tables().social.challenges.retain(|row| {
        if row.expires_at > now {
            true
        } else {
            gone.push(row.clone());
            false
        }
    });
    Ok(gone)
}

// rooms

/// An unjoined room's row goes; a joined one stays.
pub fn rooms_release(f: &mut FakeTx<'_>, code: &str) -> Result<bool, StoreError> {
    call(f, "rooms.release")?;
    Ok(keep_only(&mut f.tables().rooms, |room| {
        !(room.code == code && room.guest_profile_id.is_none())
    }) > 0)
}

// chat (B53)

/// `chat_messages`' check holds the body to 1..`CHAT_MAX_CHARS` characters (`char_length`).
pub fn chat_insert(f: &mut FakeTx<'_>, row: &ChatMessageRow) -> Result<bool, StoreError> {
    call(f, "chat.insert")?;
    let length = row.body.chars().count();
    if length == 0 || length > CHAT_MAX_CHARS {
        return Err(StoreError::from(format!(
            "chat_messages_body_check: a body of {length} characters"
        )));
    }
    let messages = &mut f.tables().social.chat_messages;
    if messages.iter().any(|existing| existing.id == row.id) {
        return Ok(false);
    }
    messages.push(row.clone());
    Ok(true)
}

pub fn chat_get(f: &mut FakeTx<'_>, message_id: &str) -> Result<Option<ChatMessageRow>, StoreError> {
    call(f, "chat.get")?;
    Ok(f.tables()
        .social
        .chat_messages
        .iter()
        .find(|row| row.id == message_id)
        .cloned())
}

pub fn chat_page(
    f: &mut FakeTx<'_>,
    x: &str,
    y: &str,
    before: Option<&ChatCursor>,
    limit: i64,
) -> Result<Vec<ChatMessageRow>, StoreError> {
    call(f, "chat.page")?;
    let mut rows: Vec<ChatMessageRow> = f
        .tables()
        .social
        .chat_messages
        .iter()
        .filter(|row| joins(&row.from_profile, &row.to_profile, x, y))
        .filter(|row| {
            before.is_none_or(|before| {
                (row.created_at, row.id.as_str()) < (before.created_at, before.id.as_str())
            })
        })
        .cloned()
        .collect();
    // Newest first to take the page, then newest last as the port answers.
    rows.sort_by(|a, b| (b.created_at, &b.id).cmp(&(a.created_at, &a.id)));
    rows.truncate(usize::try_from(limit).unwrap_or(0));
    rows.reverse();
    Ok(rows)
}

pub fn chat_mark_read(
    f: &mut FakeTx<'_>,
    reader: &str,
    message_ids: &[String],
    at: i64,
) -> Result<(), StoreError> {
    call(f, "chat.markRead")?;
    for row in f.tables().social.chat_messages.iter_mut() {
        if row.to_profile == reader && row.read_at.is_none() && message_ids.contains(&row.id) {
            row.read_at = Some(at);
        }
    }
    Ok(())
}

/// By sender id, as Postgres's `order by from_profile`.
pub fn chat_unread(f: &mut FakeTx<'_>, profile_id: &str) -> Result<IndexMap<String, i64>, StoreError> {
    call(f, "chat.unread")?;
    let mut unread: IndexMap<String, i64> = IndexMap::new();
    for row in f.tables().social.chat_messages.iter() {
        if row.to_profile == profile_id && row.read_at.is_none() {
            *unread.entry(row.from_profile.clone()).or_insert(0) += 1;
        }
    }
    unread.sort_keys();
    Ok(unread)
}

pub fn chat_report(f: &mut FakeTx<'_>, row: &ChatReportRow) -> Result<bool, StoreError> {
    call(f, "chat.report")?;
    let social = &mut f.tables().social;
    if !social
        .chat_messages
        .iter()
        .any(|message| message.id == row.message_id)
    {
        return Err(StoreError::from(format!(
            "chat_reports_message_id_fkey: no message {}",
            row.message_id
        )));
    }
    if social
        .chat_reports
        .iter()
        .any(|existing| existing.message_id == row.message_id && existing.reporter == row.reporter)
    {
        return Ok(false);
    }
    social.chat_reports.push(row.clone());
    Ok(true)
}

pub fn chat_purge(f: &mut FakeTx<'_>, before: i64) -> Result<i64, StoreError> {
    call(f, "chat.purge")?;
    let social = &mut f.tables().social;
    let gone: IndexSet<String> = social
        .chat_messages
        .iter()
        .filter(|row| row.created_at < before)
        .map(|row| row.id.clone())
        .collect();
    keep_only(&mut social.chat_messages, |row| !gone.contains(&row.id));
    keep_only(&mut social.chat_reports, |row| !gone.contains(&row.message_id));
    Ok(gone.len() as i64)
}

pub fn chat_reports_all(f: &mut FakeTx<'_>) -> Result<Vec<ChatReportListing>, StoreError> {
    call(f, "chat.reportsAll")?;
    let social = &f.tables().social;
    let mut listed: Vec<ChatReportListing> = social
        .chat_reports
        .iter()
        .filter_map(|report| {
            let message = social
                .chat_messages
                .iter()
                .find(|message| message.id == report.message_id)?;
            Some(ChatReportListing {
                report: report.clone(),
                message: message.clone(),
            })
        })
        .collect();
    listed.sort_by(|a, b| (a.report.created_at, &a.report.id).cmp(&(b.report.created_at, &b.report.id)));
    Ok(listed)
}
// Watching a friend (B50) and sharing a replay (B52), strict where Postgres is: a share's two profiles
// exist, one row per match, sharer and friend.

use crate::db::store::{ReplayShare, SharedReplayRow};

/// Friends (either order of the pair), and neither blocking the other.
fn friends_unblocked_in(tables: &FakeTables, a: &str, b: &str) -> bool {
    a != b
        && tables
            .social
            .friendships
            .iter()
            .any(|row| (row.a == a && row.b == b) || (row.a == b && row.b == a))
        && !tables
            .social
            .blocks
            .iter()
            .any(|row| (row.blocker == a && row.blocked == b) || (row.blocker == b && row.blocked == a))
}

/// A share its friend may read now: its finished match seats the sharer and keeps its log (unpurged), and
/// the two are still friends, neither blocking.
fn share_readable(tables: &FakeTables, share: &ReplayShare) -> Option<Option<i64>> {
    let row = tables.matches.iter().find(|row| row.id == share.match_id)?;
    let seated = row.players.0 == share.sharer || row.players.1 == share.sharer;
    let log_kept = tables
        .match_actions
        .iter()
        .any(|logged| logged.match_id == share.match_id);
    (row.status == MatchStatus::Finished
        && seated
        && log_kept
        && friends_unblocked_in(tables, &share.sharer, &share.friend))
    .then_some(row.finished_at)
}

/// The shares' cascade, either side (friendships and blocks: `remove_social_rows`).
fn remove_watch_rows(tables: &mut FakeTables, profile_id: &str) {
    keep_only(&mut tables.replay_shares, |row| {
        row.sharer != profile_id && row.friend != profile_id
    });
}

pub fn shares_put(f: &mut FakeTx<'_>, share: &ReplayShare) -> Result<bool, StoreError> {
    call(f, "shares.put")?;
    let tables = f.tables();
    let exists = |id: &str| tables.profiles.iter().any(|row| row.id == id);
    // The foreign keys to `profiles`.
    if !exists(&share.sharer) || !exists(&share.friend) {
        return Err(StoreError::from(format!(
            "a replay share names a profile that does not exist: {} or {}",
            share.sharer, share.friend
        )));
    }
    let held = tables.replay_shares.iter().any(|row| {
        row.match_id == share.match_id && row.sharer == share.sharer && row.friend == share.friend
    });
    if held {
        return Ok(false);
    }
    tables.replay_shares.push(share.clone());
    Ok(true)
}

pub fn shares_remove(
    f: &mut FakeTx<'_>,
    match_id: &str,
    sharer: &str,
    friend: &str,
) -> Result<bool, StoreError> {
    call(f, "shares.remove")?;
    let gone = keep_only(&mut f.tables().replay_shares, |row| {
        !(row.match_id == match_id && row.sharer == sharer && row.friend == friend)
    });
    Ok(gone > 0)
}

pub fn shares_remove_between(f: &mut FakeTx<'_>, x: &str, y: &str) -> Result<i64, StoreError> {
    call(f, "shares.removeBetween")?;
    let gone = keep_only(&mut f.tables().replay_shares, |row| {
        !((row.sharer == x && row.friend == y) || (row.sharer == y && row.friend == x))
    });
    Ok(gone as i64)
}

/// R4390001: a share survives only while its match holds an action-log row.
pub fn shares_purge_orphaned(f: &mut FakeTx<'_>) -> Result<i64, StoreError> {
    call(f, "shares.purgeOrphaned")?;
    let tables = f.tables();
    let logs = &tables.match_actions;
    let gone = keep_only(&mut tables.replay_shares, |share| {
        logs.iter().any(|row| row.match_id == share.match_id)
    });
    Ok(gone as i64)
}

pub fn shares_sharers(f: &mut FakeTx<'_>, match_id: &str, friend: &str) -> Result<Vec<String>, StoreError> {
    call(f, "shares.sharers")?;
    let tables: &FakeTables = f.tables();
    let mut shares: Vec<&ReplayShare> = tables
        .replay_shares
        .iter()
        .filter(|row| row.match_id == match_id && row.friend == friend)
        .filter(|row| share_readable(tables, row).is_some())
        .collect();
    shares.sort_by(|a, b| (a.created_at, &a.sharer).cmp(&(b.created_at, &b.sharer)));
    Ok(shares.into_iter().map(|row| row.sharer.clone()).collect())
}

pub fn shares_for(f: &mut FakeTx<'_>, friend: &str, limit: i64) -> Result<Vec<SharedReplayRow>, StoreError> {
    call(f, "shares.for")?;
    let tables: &FakeTables = f.tables();
    let mut shared: Vec<SharedReplayRow> = tables
        .replay_shares
        .iter()
        .filter(|row| row.friend == friend)
        .filter_map(|row| {
            share_readable(tables, row).map(|ended_at| SharedReplayRow {
                match_id: row.match_id.clone(),
                sharer: row.sharer.clone(),
                created_at: row.created_at,
                ended_at,
            })
        })
        .collect();
    shared
        .sort_by(|a, b| (b.created_at, &b.match_id, &b.sharer).cmp(&(a.created_at, &a.match_id, &a.sharer)));
    shared.truncate(usize::try_from(limit).unwrap_or(0));
    Ok(shared)
}

pub fn shares_by(f: &mut FakeTx<'_>, match_id: &str, sharer: &str) -> Result<Vec<String>, StoreError> {
    call(f, "shares.by")?;
    let tables: &FakeTables = f.tables();
    let mut shares: Vec<&ReplayShare> = tables
        .replay_shares
        .iter()
        .filter(|row| row.match_id == match_id && row.sharer == sharer)
        .filter(|row| share_readable(tables, row).is_some())
        .collect();
    shares.sort_by(|a, b| (a.created_at, &a.friend).cmp(&(b.created_at, &b.friend)));
    Ok(shares.into_iter().map(|row| row.friend.clone()).collect())
}

// Daily games (SPEC §9.13), strict where Postgres is: one game per match row, the open invites' two keys,
// each table's checks, one subscription per endpoint, and the cascades of `remove_daily_rows`.

use crate::db::store::{
    DailyGameRow, DailyInviteKind, DailyInviteRow, DailyInviteState, DailyNotifyRow, PushSubRow,
};
use jackioh_shared::host::daily::{DailyBoard, DailyClock, is_daily_time};

/// Postgres's daily tables.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DailyTables {
    pub games: Vec<DailyGameRow>,
    pub invites: Vec<DailyInviteRow>,
    pub notify: Vec<DailyNotifyRow>,
    pub push_subs: Vec<PushSubRow>,
    /// `daily_email_days`: the player emails taken each UTC day, by its start.
    pub email_days: IndexMap<i64, i32>,
}

/// Every daily row naming the profile goes (`on delete cascade`) but a game's seat (R4621000).
pub fn remove_daily_rows(daily: &mut DailyTables, profile_id: &str) {
    // The seat empties; the game stays for the other player.
    for row in daily.games.iter_mut() {
        for seat in [&mut row.players.0, &mut row.players.1] {
            if *seat == profile_id {
                seat.clear();
            }
        }
    }
    keep_only(&mut daily.invites, |row| {
        row.from_profile != profile_id && row.to_profile.as_deref() != Some(profile_id)
    });
    keep_only(&mut daily.notify, |row| row.profile_id != profile_id);
    keep_only(&mut daily.push_subs, |row| row.profile_id != profile_id);
}

/// `matches_seats_filled_unless_over_check` (R3727008, R8923000): a profile seated in a live match, a
/// daily or a bot's arena game among them, is not deleted, as its seat would empty mid-game.
fn refuse_live_match_seat(tables: &FakeTables, profile_id: &str) -> Result<(), StoreError> {
    let live = tables.matches.iter().find(|row| {
        row.status == MatchStatus::Live && (row.players.0 == profile_id || row.players.1 == profile_id)
    });
    match live {
        Some(row) => Err(StoreError::from(format!(
            "matches_seats_filled_unless_over_check: profile {profile_id} holds a seat in live match {}",
            row.id
        ))),
        None => Ok(()),
    }
}

/// Whether a match is a daily game's (`matches_live` leaves those out, as `app.live_matches()`).
fn is_daily_match(tables: &FakeTables, match_id: &str) -> bool {
    tables.daily.games.iter().any(|row| row.match_id == match_id)
}

/// `daily_games_mode_check` and `daily_invites_mode_check`: a daily game is Best-of-1 or All Random.
fn check_daily_mode(table: &str, mode: QueueMode) -> Result<(), StoreError> {
    match mode {
        QueueMode::Bo1 | QueueMode::Random => Ok(()),
        QueueMode::Bo3 | QueueMode::Jlards => Err(StoreError::from(format!("{table}_mode_check: {mode}"))),
    }
}

/// `daily_games_per_move_days_check` and `daily_invites_per_move_days_check`.
fn check_daily_days(table: &str, days: i32) -> Result<(), StoreError> {
    if is_daily_time(days) {
        Ok(())
    } else {
        Err(StoreError::from(format!("{table}_per_move_days_check: {days}")))
    }
}

/// The ids Postgres's uuid filter keeps, plus the fake's own non-uuid profile ids.
fn batch_profile_ids(tables: &FakeTables, profile_ids: &[String]) -> IndexSet<String> {
    profile_ids
        .iter()
        .filter(|id| crate::auth::is_uuid(id) || tables.profiles.iter().any(|row| &row.id == *id))
        .cloned()
        .collect()
}

/// `daily_notify.profile_id` and `push_subscriptions.profile_id` reference the profile.
fn check_daily_profile(tables: &FakeTables, table: &str, profile_id: &str) -> Result<(), StoreError> {
    if tables.profiles.iter().any(|row| row.id == profile_id) {
        Ok(())
    } else {
        Err(StoreError::from(format!(
            "{table}_profile_id_fkey: no profile {profile_id}"
        )))
    }
}

/// Whether two invites share an open key (`daily_invites_open_challenge_key`, `daily_invites_open_seek_key`).
fn same_invite_key(a: &DailyInviteRow, b: &DailyInviteRow) -> bool {
    a.kind == b.kind
        && a.from_profile == b.from_profile
        && match a.kind {
            DailyInviteKind::Challenge => a.to_profile == b.to_profile,
            DailyInviteKind::Seek => a.mode == b.mode && a.per_move_days == b.per_move_days,
        }
}

fn by_age(rows: &mut [DailyInviteRow]) {
    rows.sort_by(|a, b| (a.created_at, &a.id).cmp(&(b.created_at, &b.id)));
}

/// The row with the table's defaults: email on, a fresh token, never emailed or pushed.
fn daily_notify_row<'t>(
    tables: &'t mut FakeTables,
    profile_id: &str,
) -> Result<&'t mut DailyNotifyRow, StoreError> {
    check_daily_profile(tables, "daily_notify", profile_id)?;
    let notify = &mut tables.daily.notify;
    let at = match notify.iter().position(|row| row.profile_id == profile_id) {
        Some(at) => at,
        None => {
            notify.push(DailyNotifyRow {
                profile_id: profile_id.to_string(),
                email_on: true,
                unsubscribe_token: uuid::Uuid::new_v4().to_string(),
                last_email_at: None,
                last_push_at: None,
            });
            notify.len() - 1
        }
    };
    Ok(&mut notify[at])
}

// daily games

pub fn daily_games_create(f: &mut FakeTx<'_>, row: &DailyGameRow) -> Result<(), StoreError> {
    call(f, "dailyGames.create")?;
    check_daily_mode("daily_games", row.mode)?;
    check_daily_days("daily_games", row.per_move_days)?;
    if row.players.0 == row.players.1 {
        return Err(StoreError::from(format!(
            "daily_games_seats_check: {} in both seats",
            row.players.0
        )));
    }
    let tables = f.tables();
    if !tables.matches.iter().any(|existing| existing.id == row.match_id) {
        return Err(StoreError::from(format!(
            "daily_games_match_id_fkey: no match {}",
            row.match_id
        )));
    }
    if is_daily_match(tables, &row.match_id) {
        return Err(StoreError::from(format!(
            "daily_games.match_id is unique: {}",
            row.match_id
        )));
    }
    tables.daily.games.push(row.clone());
    Ok(())
}

pub fn daily_games_get(f: &mut FakeTx<'_>, match_id: &str) -> Result<Option<DailyGameRow>, StoreError> {
    call(f, "dailyGames.get")?;
    Ok(f.tables()
        .daily
        .games
        .iter()
        .find(|row| row.match_id == match_id)
        .cloned())
}

pub fn daily_games_of(
    f: &mut FakeTx<'_>,
    profile_id: &str,
    recent_finished: i64,
) -> Result<Vec<DailyGameRow>, StoreError> {
    call(f, "dailyGames.of")?;
    let seated = |row: &&DailyGameRow| row.players.0 == profile_id || row.players.1 == profile_id;
    let games = &f.tables().daily.games;
    let mut running: Vec<DailyGameRow> = games
        .iter()
        .filter(seated)
        .filter(|row| row.ended_at.is_none())
        .cloned()
        .collect();
    running.sort_by(|a, b| (a.created_at, &a.match_id).cmp(&(b.created_at, &b.match_id)));
    let mut ended: Vec<DailyGameRow> = games
        .iter()
        .filter(seated)
        .filter(|row| row.ended_at.is_some())
        .cloned()
        .collect();
    ended.sort_by(|a, b| (b.ended_at, &b.match_id).cmp(&(a.ended_at, &a.match_id)));
    ended.truncate(usize::try_from(recent_finished).unwrap_or(0));
    running.extend(ended);
    Ok(running)
}

pub fn daily_games_put(
    f: &mut FakeTx<'_>,
    match_id: &str,
    after: i64,
    clock: &DailyClock,
    board: &DailyBoard,
    next_deadline_at: Option<i64>,
    ended_at: Option<i64>,
) -> Result<bool, StoreError> {
    call(f, "dailyGames.put")?;
    let Some(row) = f
        .tables()
        .daily
        .games
        .iter_mut()
        .find(|row| row.match_id == match_id && row.ended_at.is_none() && row.seq == after)
    else {
        return Ok(false);
    };
    row.seq = after + 1;
    row.clock = clock.clone();
    row.board = board.clone();
    row.next_deadline_at = next_deadline_at;
    row.ended_at = ended_at;
    Ok(true)
}

// As Postgres merges its two reads (running, finished) in this order.
pub fn daily_games_due(f: &mut FakeTx<'_>, now: i64) -> Result<Vec<String>, StoreError> {
    call(f, "dailyGames.due")?;
    let tables = f.tables();
    // A game over whose match is still `live`: its result's write failed, and the sweep writes it.
    let live: IndexSet<&str> = tables
        .matches
        .iter()
        .filter(|row| row.status == MatchStatus::Live)
        .map(|row| row.id.as_str())
        .collect();
    let mut due: Vec<(i64, String)> = tables
        .daily
        .games
        .iter()
        .filter_map(|row| match row.ended_at {
            None => row
                .next_deadline_at
                .filter(|deadline| *deadline <= now)
                .map(|deadline| (deadline, row.match_id.clone())),
            Some(ended) => {
                (ended <= now && live.contains(row.match_id.as_str())).then(|| (ended, row.match_id.clone()))
            }
        })
        .collect();
    due.sort();
    Ok(due.into_iter().map(|(_, match_id)| match_id).collect())
}

pub fn daily_games_running(f: &mut FakeTx<'_>) -> Result<Vec<DailyGameRow>, StoreError> {
    call(f, "dailyGames.running")?;
    let mut running: Vec<DailyGameRow> = f
        .tables()
        .daily
        .games
        .iter()
        .filter(|row| row.ended_at.is_none())
        .cloned()
        .collect();
    running.sort_by(|a, b| (a.created_at, &a.match_id).cmp(&(b.created_at, &b.match_id)));
    Ok(running)
}

pub fn daily_active_count(f: &mut FakeTx<'_>, profile_id: &str, now: i64) -> Result<i64, StoreError> {
    call(f, "daily.activeCount")?;
    let daily = &f.tables().daily;
    let games = daily
        .games
        .iter()
        .filter(|row| row.ended_at.is_none() && (row.players.0 == profile_id || row.players.1 == profile_id))
        .count();
    let invites = daily
        .invites
        .iter()
        .filter(|row| {
            row.from_profile == profile_id && row.state == DailyInviteState::Open && row.expires_at > now
        })
        .count();
    Ok((games + invites) as i64)
}

/// A fake transaction runs alone, so it holds the account's daily lock already; charged like every call.
pub fn daily_lock_account(f: &mut FakeTx<'_>, _profile_id: &str) -> Result<(), StoreError> {
    call(f, "daily.lock")?;
    Ok(())
}

/// R9592000: a fake transaction runs alone, so it holds the mode and days' seeks lock already; charged
/// like every call, under its own name so a test can hook each lock.
pub fn daily_lock_seeks(f: &mut FakeTx<'_>, _mode: QueueMode, _per_move_days: i32) -> Result<(), StoreError> {
    call(f, "daily.lockSeeks")?;
    Ok(())
}

// daily invites

/// A lapsed open row of the key is marked expired first, as `pg::daily_invites_create` does.
pub fn daily_invites_create(f: &mut FakeTx<'_>, row: &DailyInviteRow, now: i64) -> Result<bool, StoreError> {
    call(f, "dailyInvites.create")?;
    check_daily_mode("daily_invites", row.mode)?;
    check_daily_days("daily_invites", row.per_move_days)?;
    if (row.kind == DailyInviteKind::Challenge) != row.to_profile.is_some() {
        return Err(StoreError::from(format!(
            "daily_invites_to_check: a {} with to_profile {:?}",
            row.kind, row.to_profile
        )));
    }
    if row.to_profile.as_deref() == Some(row.from_profile.as_str()) {
        return Err(StoreError::from(
            "daily_invites_self_check: a challenge to oneself".to_string(),
        ));
    }
    if !row.choice.is_object() {
        return Err(StoreError::from(
            "daily_invites_choice_check: a choice that is no object".to_string(),
        ));
    }
    let invites = &mut f.tables().daily.invites;
    let open_of_key = |existing: &DailyInviteRow| {
        existing.state == DailyInviteState::Open && same_invite_key(existing, row)
    };
    for existing in invites.iter_mut() {
        if open_of_key(existing) && existing.expires_at <= now {
            existing.state = DailyInviteState::Expired;
        }
    }
    // The open key first, as Postgres's `on conflict` checks its arbiter before the primary key.
    if row.state == DailyInviteState::Open && invites.iter().any(open_of_key) {
        return Ok(false);
    }
    if invites.iter().any(|existing| existing.id == row.id) {
        return Err(StoreError::from(format!(
            "daily_invites.id is unique: {}",
            row.id
        )));
    }
    invites.push(row.clone());
    Ok(true)
}

pub fn daily_invites_get(f: &mut FakeTx<'_>, invite_id: &str) -> Result<Option<DailyInviteRow>, StoreError> {
    call(f, "dailyInvites.get")?;
    Ok(f.tables()
        .daily
        .invites
        .iter()
        .find(|row| row.id == invite_id)
        .cloned())
}

pub fn daily_invites_open_of(
    f: &mut FakeTx<'_>,
    profile_id: &str,
    now: i64,
) -> Result<Vec<DailyInviteRow>, StoreError> {
    call(f, "dailyInvites.openOf")?;
    let tables = f.tables();
    // R4019000: a banned challenger's challenge waits out the ban, off every inbox.
    let challenger_active = |from: &str| {
        tables
            .profiles
            .iter()
            .any(|p| p.id == from && p.status == ProfileStatus::Active)
    };
    let mut rows: Vec<DailyInviteRow> = tables
        .daily
        .invites
        .iter()
        .filter(|row| {
            (row.from_profile == profile_id || row.to_profile.as_deref() == Some(profile_id))
                && row.state == DailyInviteState::Open
                && row.expires_at > now
                && (row.kind != DailyInviteKind::Challenge || challenger_active(&row.from_profile))
        })
        .cloned()
        .collect();
    by_age(&mut rows);
    Ok(rows)
}

pub fn daily_invites_close(
    f: &mut FakeTx<'_>,
    invite_id: &str,
    state: DailyInviteState,
    match_id: Option<&str>,
) -> Result<Option<DailyInviteRow>, StoreError> {
    call(f, "dailyInvites.close")?;
    let Some(row) = f
        .tables()
        .daily
        .invites
        .iter_mut()
        .find(|row| row.id == invite_id && row.state == DailyInviteState::Open)
    else {
        return Ok(None);
    };
    row.state = state;
    if let Some(match_id) = match_id {
        row.match_id = Some(match_id.to_string());
    }
    Ok(Some(row.clone()))
}

pub fn daily_invites_close_between(
    f: &mut FakeTx<'_>,
    x: &str,
    y: &str,
    state: DailyInviteState,
) -> Result<Vec<DailyInviteRow>, StoreError> {
    call(f, "dailyInvites.closeBetween")?;
    let mut closed = Vec::new();
    for row in f.tables().daily.invites.iter_mut() {
        let Some(to_profile) = row.to_profile.as_deref() else {
            continue;
        };
        if row.kind == DailyInviteKind::Challenge
            && row.state == DailyInviteState::Open
            && joins(&row.from_profile, to_profile, x, y)
        {
            row.state = state;
            closed.push(row.clone());
        }
    }
    by_age(&mut closed);
    Ok(closed)
}

/// The filter `daily_seek_peek` and `daily_seek_claim` share (R5440000): `pg.rs`'s `seek_fits!`.
fn seek_fits(
    tables: &FakeTables,
    row: &DailyInviteRow,
    (mode, per_move_days, format): (QueueMode, i32, FormatPick),
    me: &str,
    now: i64,
) -> bool {
    row.kind == DailyInviteKind::Seek
        && row.state == DailyInviteState::Open
        && row.mode == mode
        && row.per_move_days == per_move_days
        // R6370000: the waiting seek's format pick (none stored is `all`) pairs with the seeker's.
        && jackioh_shared::formats::formats_pair(seek_format(row), format)
        && row.from_profile != me
        && row.expires_at > now
        && !tables
            .social
            .blocks
            .iter()
            .any(|block| joins(&block.blocker, &block.blocked, &row.from_profile, me))
        // R4019000: a banned account's open seeks pair with no one, until an unban.
        && tables
            .profiles
            .iter()
            .any(|p| p.id == row.from_profile && p.status == ProfileStatus::Active)
}

/// R6370000: a stored seek's format pick, `pg.rs`'s `coalesce(i.choice->>'format', 'all')`; one this build
/// cannot read pairs as nothing does.
fn seek_format(row: &DailyInviteRow) -> FormatPick {
    match row.choice.get("format") {
        None | Some(serde_json::Value::Null) => FormatPick::All,
        Some(format) => serde_json::from_value(format.clone()).unwrap_or(FormatPick::All),
    }
}

pub fn daily_seek_peek(
    f: &mut FakeTx<'_>,
    mode: QueueMode,
    per_move_days: i32,
    format: FormatPick,
    me: &str,
    now: i64,
) -> Result<Option<DailyInviteRow>, StoreError> {
    call(f, "daily.seekPeek")?;
    let tables = f.tables();
    Ok(tables
        .daily
        .invites
        .iter()
        .filter(|row| seek_fits(tables, row, (mode, per_move_days, format), me, now))
        .min_by(|a, b| (a.created_at, &a.id).cmp(&(b.created_at, &b.id)))
        .cloned())
}

pub fn daily_seek_claim(
    f: &mut FakeTx<'_>,
    seek_id: &str,
    (mode, per_move_days, format): (QueueMode, i32, FormatPick),
    me: &str,
    match_id: &str,
    now: i64,
) -> Result<Option<DailyInviteRow>, StoreError> {
    call(f, "daily.seekClaim")?;
    let tables = f.tables();
    let Some(at) =
        tables.daily.invites.iter().position(|row| {
            row.id == seek_id && seek_fits(tables, row, (mode, per_move_days, format), me, now)
        })
    else {
        return Ok(None);
    };
    let row = &mut tables.daily.invites[at];
    row.state = DailyInviteState::Paired;
    row.match_id = Some(match_id.to_string());
    Ok(Some(row.clone()))
}

pub fn daily_invites_expire(f: &mut FakeTx<'_>, now: i64) -> Result<Vec<DailyInviteRow>, StoreError> {
    call(f, "dailyInvites.expire")?;
    let mut expired = Vec::new();
    for row in f.tables().daily.invites.iter_mut() {
        if row.state == DailyInviteState::Open && row.expires_at <= now {
            row.state = DailyInviteState::Expired;
            expired.push(row.clone());
        }
    }
    by_age(&mut expired);
    Ok(expired)
}

/// R4390000: every invite lapsed by `now`, in any state.
pub fn daily_invites_purge(f: &mut FakeTx<'_>, now: i64) -> Result<i64, StoreError> {
    call(f, "dailyInvites.purge")?;
    let gone = keep_only(&mut f.tables().daily.invites, |row| row.expires_at > now);
    Ok(gone as i64)
}

/// R4691000: the least `expires_at` of any invite.
pub fn daily_invites_next_lapse(f: &mut FakeTx<'_>) -> Result<Option<i64>, StoreError> {
    call(f, "dailyInvites.nextLapse")?;
    Ok(f.tables().daily.invites.iter().map(|row| row.expires_at).min())
}

// daily notices

pub fn daily_notify_get(f: &mut FakeTx<'_>, profile_id: &str) -> Result<DailyNotifyRow, StoreError> {
    call(f, "dailyNotify.get")?;
    Ok(daily_notify_row(f.tables(), profile_id)?.clone())
}

/// [`daily_notify_get`] for every id in one call; a missing profile errors.
pub fn daily_notify_get_many(
    f: &mut FakeTx<'_>,
    profile_ids: &[String],
) -> Result<IndexMap<String, DailyNotifyRow>, StoreError> {
    call(f, "dailyNotify.getMany")?;
    let ids = batch_profile_ids(f.tables(), profile_ids);
    let mut out = IndexMap::new();
    for id in &ids {
        out.insert(id.clone(), daily_notify_row(f.tables(), id)?.clone());
    }
    Ok(out)
}

pub fn daily_notify_put(
    f: &mut FakeTx<'_>,
    profile_id: &str,
    email_on: bool,
) -> Result<DailyNotifyRow, StoreError> {
    call(f, "dailyNotify.put")?;
    let row = daily_notify_row(f.tables(), profile_id)?;
    row.email_on = email_on;
    Ok(row.clone())
}

pub fn daily_notify_sent(
    f: &mut FakeTx<'_>,
    profile_id: &str,
    email_at: Option<i64>,
    push_at: Option<i64>,
) -> Result<(), StoreError> {
    call(f, "dailyNotify.sent")?;
    let row = daily_notify_row(f.tables(), profile_id)?;
    if email_at.is_some() {
        row.last_email_at = email_at;
    }
    if push_at.is_some() {
        row.last_push_at = push_at;
    }
    Ok(())
}

pub fn daily_notify_push_claim(
    f: &mut FakeTx<'_>,
    profile_id: &str,
    old: Option<i64>,
    claimed: i64,
) -> Result<bool, StoreError> {
    call(f, "dailyNotify.pushClaim")?;
    let row = daily_notify_row(f.tables(), profile_id)?;
    if row.last_push_at != old {
        return Ok(false);
    }
    row.last_push_at = Some(claimed);
    Ok(true)
}

pub fn daily_notify_push_release(
    f: &mut FakeTx<'_>,
    profile_id: &str,
    claimed: i64,
    old: Option<i64>,
) -> Result<bool, StoreError> {
    call(f, "dailyNotify.pushRelease")?;
    let row = daily_notify_row(f.tables(), profile_id)?;
    if row.last_push_at != Some(claimed) {
        return Ok(false);
    }
    row.last_push_at = old;
    Ok(true)
}

pub fn daily_notify_unsubscribe(f: &mut FakeTx<'_>, token: &str) -> Result<bool, StoreError> {
    call(f, "dailyNotify.unsubscribe")?;
    if !crate::auth::is_uuid(token) {
        return Ok(false);
    }
    let Some(row) = f
        .tables()
        .daily
        .notify
        .iter_mut()
        .find(|row| row.unsubscribe_token.eq_ignore_ascii_case(token))
    else {
        return Ok(false);
    };
    row.email_on = false;
    Ok(true)
}

// the player mail's days

/// One-statement claim: one more on the day's count while it is under `cap`.
pub fn daily_email_claim(f: &mut FakeTx<'_>, day: i64, cap: i32) -> Result<bool, StoreError> {
    call(f, "dailyEmail.claim")?;
    let days = &mut f.tables().daily.email_days;
    let sent = days.get(&day).copied().unwrap_or(0);
    if sent >= cap {
        return Ok(false);
    }
    days.insert(day, sent + 1);
    Ok(true)
}

/// One back on the day's count, never below 0.
pub fn daily_email_release(f: &mut FakeTx<'_>, day: i64) -> Result<(), StoreError> {
    call(f, "dailyEmail.release")?;
    if let Some(sent) = f.tables().daily.email_days.get_mut(&day) {
        *sent = (*sent - 1).max(0);
    }
    Ok(())
}

// push subscriptions

/// As `Tx::push_subs_add`; a reused id under another endpoint raises, as the primary key does.
pub fn push_subs_add(f: &mut FakeTx<'_>, row: &PushSubRow) -> Result<(), StoreError> {
    call(f, "pushSubs.add")?;
    let tables = f.tables();
    check_daily_profile(tables, "push_subscriptions", &row.profile_id)?;
    let subs = &mut tables.daily.push_subs;
    if subs
        .iter()
        .any(|existing| existing.id == row.id && existing.endpoint != row.endpoint)
    {
        return Err(StoreError::from(format!(
            "push_subscriptions.id is unique: {}",
            row.id
        )));
    }
    match subs.iter_mut().find(|existing| existing.endpoint == row.endpoint) {
        Some(existing) => {
            *existing = PushSubRow {
                id: existing.id.clone(),
                ..row.clone()
            };
        }
        None => subs.push(row.clone()),
    }
    Ok(())
}

pub fn push_subs_of(f: &mut FakeTx<'_>, profile_id: &str) -> Result<Vec<PushSubRow>, StoreError> {
    call(f, "pushSubs.of")?;
    let mut rows: Vec<PushSubRow> = f
        .tables()
        .daily
        .push_subs
        .iter()
        .filter(|row| row.profile_id == profile_id)
        .cloned()
        .collect();
    rows.sort_by(|a, b| (a.created_at, &a.id).cmp(&(b.created_at, &b.id)));
    Ok(rows)
}

/// How many subscriptions [`push_subs_of`] would return, without reading their secrets.
pub fn push_subs_count(f: &mut FakeTx<'_>, profile_id: &str) -> Result<usize, StoreError> {
    call(f, "pushSubs.count")?;
    Ok(f.tables()
        .daily
        .push_subs
        .iter()
        .filter(|row| row.profile_id == profile_id)
        .count())
}

/// [`push_subs_of`] for every kept id in one call.
pub fn push_subs_of_many(
    f: &mut FakeTx<'_>,
    profile_ids: &[String],
) -> Result<IndexMap<String, Vec<PushSubRow>>, StoreError> {
    call(f, "pushSubs.ofMany")?;
    let ids = batch_profile_ids(f.tables(), profile_ids);
    let mut out: IndexMap<String, Vec<PushSubRow>> = ids.iter().map(|id| (id.clone(), Vec::new())).collect();
    let mut rows: Vec<PushSubRow> = f
        .tables()
        .daily
        .push_subs
        .iter()
        .filter(|row| out.contains_key(row.profile_id.as_str()))
        .cloned()
        .collect();
    rows.sort_by(|a, b| (a.created_at, &a.id).cmp(&(b.created_at, &b.id)));
    for row in rows {
        if let Some(entry) = out.get_mut(row.profile_id.as_str()) {
            entry.push(row);
        }
    }
    Ok(out)
}

pub fn push_subs_delete(
    f: &mut FakeTx<'_>,
    endpoint: &str,
    profile_id: Option<&str>,
) -> Result<bool, StoreError> {
    call(f, "pushSubs.delete")?;
    Ok(keep_only(&mut f.tables().daily.push_subs, |row| {
        !(row.endpoint == endpoint && profile_id.is_none_or(|id| row.profile_id == id))
    }) > 0)
}
