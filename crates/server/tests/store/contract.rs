//! Store contract tests on both `Db::Fake` and Postgres `db::pg::PgDb`: SPEC §9.4 and §9.5
//! invariants, wire shapes per SURFACE §5.1.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use indexmap::{IndexMap, IndexSet};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;

use jackioh_engine::wire::{
    CardStats, CardStatsFilter, CardTotal, DrillCount, FaceTally, GAME_SOURCES, GameMode, GameReport,
    GameSource, PatchStep, PatchTier, Pilot, PilotFilter, PlayVersion, SourceFilter, StatsTotals, Tally,
    TotalsKey, card_stats, card_stats_of, game_figures_of, game_report, parse_game_record, sources_of,
};
use jackioh_engine::{Action, DECK_SIZE, FormatPick, GameRecord, LastBoardEntry, PlayerId};
use jackioh_server::api::stats::snapshot_filing;
use jackioh_server::bot_api::arena_store::{ArenaMatchRow, ArenaSeat};
use jackioh_server::config::PersonaName;
use jackioh_server::config::{
    DECK_VERSION_DEBOUNCE_MS, DECK_VERSIONS_KEPT, JLORIOUS_SIZE, PRACTICE_SEEDS_OPEN_MAX, STARTER_CARDS,
    USERNAME_CHANGE_COOLDOWN_MS,
};
use jackioh_server::db::fake::{self, E2eStoreOptions, FakeCatalog, FakeData, NewAccountSettings};
use jackioh_server::db::stats_files::{StatsFilesAt, StatsTables};
use jackioh_server::db::store::{
    AccountActivation, ActivateInput, BatchFolded, BotDeck, BotRating, BotRow, BotState, CardFiling,
    CardRows, CollectionEntry, CollectionGrant, Db, DeckVersion, FacePatch, FoldedRecords, FrozenTrio,
    GameRecordQuery, InviteCluster, LastBoardKind, MatchActionRow, MatchCheckpointRow, MatchClocks,
    MatchPhase, MatchRow, MatchStatus, MatchWatch, NewBot, PlayTelemetry, PlayerSettingsLimits,
    PlayerSettingsMergeInput, PlayerSettingsRow, PlayerStatsListOptions, Profile, ProfileCreateInput,
    ProfileKind, ProfileStatus, RatedGameRow, RecentGame, ReplayCursor, ReplayListRow, ReplayPageOpen,
    ResultRow, RetentionPurgeInput, Room, SavedDeck, SavedTrio, Season, SeasonStanding, SeriesRow,
    StatsAnswerRow, StatsTotalsQuery, StoreError, TermsSource, Ticket, TicketStatus, TutorialMergeInput,
    TutorialProgressRow, Tx, UnreadableGameRecord, UsernameClaim, UsernameClaimOutcome, file_card_totals,
    thin_stats,
};
use jackioh_server::loadout::Loadout;
use jackioh_server::ranked::glicko2::Glicko;
use jackioh_server::ranked::ladder::{
    LADDER_TOP, Ladder, PlacedCounts, SeasonRank, Standing, fresh_rank, jlorious_floor, jlorious_order,
    visible_rank,
};
use jackioh_server::ranked::season::ResetChange;
use jackioh_server::username::{normalize_username, username_key};
use jackioh_shared::bot_arena::ArenaKind;
use jackioh_shared::series::forfeit_series;

/// `call!(h, method(args))` is `call!(h, method(args))`.
macro_rules! call {
    ($h:expr, $method:ident($($arg:expr),* $(,)?)) => {
        call!($h, t => t.$method($($arg),*))
    };
    ($h:expr, $t:ident => $body:expr) => {{
        let mut $t = $h
            .db
            .begin(None)
            .await
            .unwrap_or_else(|error| panic!("{}: begin a transaction: {error}", $h.name));
        let outcome = $body.await;
        if outcome.is_ok() {
            $t.commit()
                .await
                .unwrap_or_else(|error| panic!("{}: commit {}: {error}", $h.name, stringify!($body)));
        }
        outcome
    }};
}

/// `q!(h, method(args))` is `q!(h, method(args))`.
macro_rules! q {
    ($h:expr, $method:ident($($arg:expr),* $(,)?)) => {
        q!($h, t => t.$method($($arg),*))
    };
    ($h:expr, $t:ident => $body:expr) => {
        call!($h, $t => $body).unwrap_or_else(|error| panic!("{}: {}: {error}", $h.name, stringify!($body)))
    };
}

/// Each case runs as `memory::<case>`, and as `postgres::<case>` when `DATABASE_URL` is set.
macro_rules! both_stores {
    ($($case:ident),+ $(,)?) => {
        mod memory {
            $(
                #[tokio::test]
                async fn $case() {
                    let harness = $crate::store::contract::StoreHarness::memory();
                    harness.reset().await;
                    super::$case(&harness).await;
                    harness.close().await;
                }
            )+
        }

        /// Real Postgres, one test at a time on shared tables; skipped without `DATABASE_URL`.
        mod postgres {
            $(
                #[tokio::test]
                async fn $case() {
                    let _one_at_a_time = $crate::store::contract::PG_SERIAL.lock().await;
                    let Some(harness) = $crate::store::contract::StoreHarness::postgres().await else {
                        return;
                    };
                    harness.reset().await;
                    super::$case(&harness).await;
                    harness.close().await;
                }
            )+
        }
    };
}

/// SPEC §9.4 L2 and L1: three decks of 25, so 75 ids is the floor.
pub const CATALOG_VERSION: &str = "core-1";

pub fn playable_ids() -> Vec<String> {
    (1..=80).map(|i| format!("core-{i:03}")).collect()
}

/// §9.4 L3: "no Token-tagged cards", so the R111 launch grant can be seen skipping them.
pub fn token_ids() -> Vec<String> {
    vec!["core-001.1".to_string(), "core-002.1".to_string()]
}

/// Only what the three R111 reads consult.
pub fn fixture_catalog() -> FakeCatalog {
    let all: Vec<String> = playable_ids().into_iter().chain(token_ids()).collect();
    let tokens: IndexSet<String> = token_ids().into_iter().collect();
    FakeCatalog {
        card_ids: all,
        is_token: Arc::new(move |card_id: &str| tokens.contains(card_id)),
        is_banned: Arc::new(|_card_id: &str| false),
    }
}

/// The Postgres runs of every suite in this binary share one database.
pub static PG_SERIAL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

pub struct StoreHarness {
    pub name: &'static str,
    pub db: Db,
    pub playable_ids: Vec<String>,
    pub token_ids: Vec<String>,
    pub catalog_version: String,
    ends: Ends,
}

enum Ends {
    Memory {
        data: Arc<tokio::sync::Mutex<FakeData>>,
        /// What `app.activate_account` reads and the port cannot: the managed-auth verification flag.
        unverified: Arc<std::sync::Mutex<IndexSet<String>>>,
        next_user: AtomicU32,
    },
    Postgres {
        admin: PgPool,
    },
}

impl StoreHarness {
    /// R1310000: the starter cards R111's launch grant gives.
    pub fn starter_ids(&self) -> Vec<String> {
        self.playable_ids.iter().filter(|id| STARTER_CARDS.contains(&id.as_str())).cloned().collect()
    }

    pub fn memory() -> StoreHarness {
        let unverified = Arc::new(std::sync::Mutex::new(IndexSet::<String>::new()));
        let new_accounts = NewAccountSettings {
            email_verified: {
                let unverified = Arc::clone(&unverified);
                Arc::new(move |profile_id: &str| {
                    !unverified.lock().expect("the unverified profiles").contains(profile_id)
                })
            },
            ..fake::default_new_account_settings()
        };
        let db = fake::create_e2e_store(E2eStoreOptions {
            catalog: fixture_catalog(),
            now: Arc::new(now_ms),
            new_accounts: Some(new_accounts),
        });
        let data = match &db {
            Db::Fake(data) => Arc::clone(data),
            Db::Pg(..) => panic!("create_e2e_store answers the in-memory store"),
        };
        StoreHarness {
            name: "fake store (in memory, db/fake.rs)",
            db,
            playable_ids: playable_ids(),
            token_ids: token_ids(),
            catalog_version: CATALOG_VERSION.to_string(),
            ends: Ends::Memory { data, unverified, next_user: AtomicU32::new(1) },
        }
    }

    pub async fn postgres() -> Option<StoreHarness> {
        let url = database_url()?;
        let admin = admin_client(&url).await;
        sqlx::raw_sql(jackioh_server::db::kind::query_text(TRUNCATE))
            .execute(&admin)
            .await
            .expect("truncate every table");
        seed_cards(&admin).await;
        seed_cosmetics(&admin).await;
        seed_starter_cards(&admin).await;
        let pool = PgPoolOptions::new().connect(&url).await.expect("connect the store to DATABASE_URL");
        Some(StoreHarness {
            name: "postgres store (db/pg.rs)",
            db: Db::Pg(pool, super::test_only_engine_keys()),
            playable_ids: playable_ids(),
            token_ids: token_ids(),
            catalog_version: CATALOG_VERSION.to_string(),
            ends: Ends::Postgres { admin },
        })
    }

    pub async fn reset(&self) {
        match &self.ends {
            Ends::Memory { data, unverified, next_user } => {
                data.lock().await.reset();
                unverified.lock().expect("the unverified profiles").clear();
                next_user.store(1, Ordering::SeqCst);
                q!(self, t => t.new_accounts_set_enabled(true));
            }
            Ends::Postgres { admin } => {
                sqlx::raw_sql(jackioh_server::db::kind::query_text(TRUNCATE))
                    .execute(admin)
                    .await
                    .expect("truncate every table");
                // `app.settings` is not truncated, so the pause on new accounts is lifted by hand.
                sqlx::query(NEW_ACCOUNTS_ENABLED_SQL)
                    .bind(true)
                    .execute(admin)
                    .await
                    .expect("open new accounts again");
            }
        }
    }

    /// The managed-auth identity a profile needs (§9.4): in Postgres an `auth.users` row.
    pub async fn new_user_id(&self, email: &str) -> String {
        match &self.ends {
            Ends::Memory { next_user, .. } => {
                let n = next_user.fetch_add(1, Ordering::SeqCst);
                format!("user-{n}")
            }
            Ends::Postgres { admin } => {
                let id: String = sqlx::query_scalar(
                    jackioh_server::db::kind::query_text("insert into auth.users (email, email_confirmed_at) values ($1, now()) returning id::text"),
                )
                .bind(email)
                .fetch_one(admin)
                .await
                .expect("auth.users insert returned no id");
                // 0001's `on_auth_user_created` trigger made the profile row; the contract creates it itself.
                sqlx::query("delete from public.profiles where id = $1::uuid")
                    .bind(&id)
                    .execute(admin)
                    .await
                    .expect("remove the trigger's profile row");
                id
            }
        }
    }

    /// The account's confirmed email (R10423000), which no port method exposes.
    pub async fn set_email_verified(&self, profile_id: &str, verified: bool) {
        match &self.ends {
            Ends::Memory { unverified, .. } => {
                let mut unverified = unverified.lock().expect("the unverified profiles");
                if verified {
                    unverified.shift_remove(profile_id);
                } else {
                    unverified.insert(profile_id.to_string());
                }
            }
            Ends::Postgres { admin } => {
                sqlx::query(
                    jackioh_server::db::kind::query_text("update auth.users set email_confirmed_at = case when $2::boolean then now() else null end
                      where id = $1::uuid"),
                )
                .bind(profile_id)
                .bind(verified)
                .execute(admin)
                .await
                .expect("set email_confirmed_at");
            }
        }
    }

    /// R1044000: every game record as one written before the totals: not folded, totals empty
    /// (R1994000's game_totals, R5366000's card_tallies, R5368000's rollups and thin tallies too).
    pub async fn forget_game_record_folds(&self) {
        match &self.ends {
            Ends::Memory { data, .. } => {
                let mut data = data.lock().await;
                for row in data.tables.game_record_ledger.values_mut() {
                    row.folded = false;
                }
                data.tables.stats_totals = Default::default();
                data.tables.stats_rollups = Default::default();
                data.tables.stats_thin = Default::default();
            }
            Ends::Postgres { admin } => {
                sqlx::raw_sql(
                    "update public.game_records set folded = false;
                     truncate public.record_totals, public.card_tallies, public.card_totals,
                              public.card_rollups, public.card_thin_tallies,
                              public.decklist_totals, public.game_totals;",
                )
                .execute(admin)
                .await
                .expect("forget the folds");
            }
        }
    }

    pub async fn age_game_record(&self, id: &str, by_ms: i64) {
        match &self.ends {
            Ends::Memory { data, .. } => {
                let mut data = data.lock().await;
                let row = data.tables.game_record_ledger.get_mut(id).expect("a game record written");
                row.recorded_at -= by_ms;
            }
            Ends::Postgres { admin } => {
                sqlx::query(
                    "update public.game_records
                        set recorded_at = recorded_at - ($2::double precision / 1000.0) * interval '1 second'
                      where id = $1",
                )
                .bind(id)
                .bind(by_ms)
                .execute(admin)
                .await
                .expect("age a game record");
            }
        }
    }

    pub async fn plant_unreadable_game_record(&self, id: &str) {
        match &self.ends {
            Ends::Memory { data, .. } => {
                let message = parse_game_record(&unreadable_game_record_detail(id))
                    .expect_err("an unreadable detail")
                    .message;
                let mut data = data.lock().await;
                data.tables.unreadable_game_records.insert(id.to_string(), message);
                data.tables.game_record_ledger.insert(
                    id.to_string(),
                    fake::GameRecordLedgerRow { recorded_at: self.now(), folded: false },
                );
            }
            Ends::Postgres { admin } => {
                sqlx::query(
                    "insert into public.game_records (id, source, mode, patch, record, folded)
                     values ($1, 'live', 'bo1', 'v0.1.1', $2::jsonb, false)",
                )
                .bind(id)
                .bind(unreadable_game_record_detail(id).to_string())
                .execute(admin)
                .await
                .expect("plant an unreadable game record");
            }
        }
    }

    pub async fn collection_dev_marks(&self, profile_id: &str) -> Vec<bool> {
        match &self.ends {
            Ends::Memory { data, .. } => {
                data.lock().await.grants_for(profile_id).iter().map(|grant| grant.dev).collect()
            }
            Ends::Postgres { admin } => sqlx::query_scalar(
                "select dev from public.collection_grants where profile_id = $1::uuid order by id",
            )
            .bind(profile_id)
            .fetch_all(admin)
            .await
            .expect("read the collection grants' dev marks"),
        }
    }

    pub async fn close(self) {
        if let Db::Pg(pool, _) = &self.db {
            pool.close().await;
        }
        if let Ends::Postgres { admin } = &self.ends {
            admin.close().await;
        }
    }

    pub fn now(&self) -> i64 {
        now_ms()
    }
}

/// R1715000: a detail no `GameRecord` reads, only what `game_records_copies_check` asks for.
fn unreadable_game_record_detail(id: &str) -> Value {
    json!({ "id": id, "source": "live", "mode": "bo1", "patch": "v0.1.1" })
}

/// Every table the migrations create, children first; `cards` is kept. Loadouts (R254) too.
pub const TRUNCATE: &str = "truncate
  public.game_records, public.game_record_batches, public.record_totals, public.card_tallies,
  public.card_totals, public.card_rollups, public.card_thin_tallies, public.decklist_totals,
  public.game_totals, public.stats_answers,
  public.stats_totals_generation,
  public.battlegrounds_games, public.battlegrounds_card_totals, public.battlegrounds_published_stats,
  public.practice_claim_counts, public.daily_email_days, public.run_daily, public.admin_daily,
  public.bot_hour_counts, public.bot_arena_ratings, public.bot_arena_tickets, public.bot_arena_matches,
  public.puzzle_attempts, public.puzzle_profiles, public.puzzles, public.rush_runs,
  public.rush_battles, public.rush_battle_challenges,
  public.battlegrounds_puzzle_attempts, public.battlegrounds_puzzle_profiles, public.battlegrounds_puzzles,
  public.battlegrounds_puzzle_hall_solves,
  public.tutorial_progress, public.player_settings,
  public.rated_games, public.bot_ratings, public.season_ranks, public.seasons,
  public.series, public.results, public.match_checkpoints, public.match_actions, public.tickets,
  public.matches,
  public.deck_versions, public.trios, public.decks,
  public.loadout_deck_cards, public.loadout_decks, public.loadouts,
  public.collection_grants, public.collection,
  public.account_activations, public.bots, public.profiles, auth.users
  restart identity cascade";

/// Migration 0151 seeds it `true`; `app.activate_account` answers `paused` when false.
pub const NEW_ACCOUNTS_ENABLED_SQL: &str =
    "update app.settings set value = to_jsonb($1::boolean) where key = 'new_accounts_enabled'";

pub fn database_url() -> Option<String> {
    std::env::var("DATABASE_URL").ok().filter(|url| !url.is_empty())
}

pub async fn admin_client(url: &str) -> PgPool {
    PgPoolOptions::new()
        .max_connections(1)
        .connect(url)
        .await
        .expect("connect the admin client to DATABASE_URL")
}

pub async fn seed_cards(admin: &PgPool) {
    sqlx::query(
        "insert into public.cards (id, card_index, name, set_id, type, tags, rarity, token, cost, catalog_version)
     select c.id, c.ord::text, 'Fixture ' || c.id, 'Core', 'Unit', '{}'::text[],
            case when c.token then 'Token' else 'Common' end, c.token, '1'::jsonb, $3::text
       from (
         select t.id, false as token, t.ord from unnest($1::text[]) with ordinality as t(id, ord)
         union all
         select t.id, true, 1000 + t.ord from unnest($2::text[]) with ordinality as t(id, ord)
       ) as c
     on conflict (id) do nothing",
    )
    .bind(playable_ids())
    .bind(token_ids())
    .bind(CATALOG_VERSION)
    .execute(admin)
    .await
    .expect("seed the fixture cards");
}

/// The economy cases' cosmetics (migration 0045, kept by the truncate). The fake keeps none.
pub const FOIL_COSMETIC: &str = "fixture-foil-rare";
pub const BOARD_COSMETIC: &str = "fixture-board-epic";

/// More per-card cosmetics, so that a batch over the fixture cards runs to thousands of pairs.
const BULK_COSMETICS: usize = 100;

fn bulk_cosmetic_ids() -> Vec<String> {
    (1..=BULK_COSMETICS).map(|i| format!("fixture-bulk-{i:03}")).collect()
}

pub async fn seed_cosmetics(admin: &PgPool) {
    sqlx::query(
        "insert into public.cosmetics (id, kind, name, rarity)
         values ($1, 'foil', 'Fixture foil', 'Rare'), ($2, 'board', 'Fixture board', 'Epic')
         on conflict (id) do nothing",
    )
    .bind(FOIL_COSMETIC)
    .bind(BOARD_COSMETIC)
    .execute(admin)
    .await
    .expect("seed the fixture cosmetics");
    sqlx::query(
        "insert into public.cosmetics (id, kind, name, rarity)
         select t.id, 'foil', 'Fixture ' || t.id, 'Rare' from unnest($1::text[]) as t(id)
         on conflict (id) do nothing",
    )
    .bind(bulk_cosmetic_ids())
    .execute(admin)
    .await
    .expect("seed the bulk fixture cosmetics");
}

pub async fn seed_starter_cards(admin: &PgPool) {
    sqlx::query(
        "insert into app.settings (key, value) values ('starter_cards', $1::jsonb)
         on conflict (key) do update set value = excluded.value",
    )
    .bind(serde_json::to_string(STARTER_CARDS).expect("the starter cards serialize"))
    .execute(admin)
    .await
    .expect("seed the starter cards");
}

fn now_ms() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).expect("the clock is after 1970");
    i64::try_from(since.as_millis()).expect("epoch milliseconds fit an i64")
}

fn must<T>(value: Option<T>, what: &str) -> T {
    value.unwrap_or_else(|| panic!("expected {what}"))
}

fn sorted(ids: &[String]) -> Vec<String> {
    let mut ids = ids.to_vec();
    ids.sort();
    ids
}

fn from<T: DeserializeOwned>(value: Value) -> T {
    let shown = value.to_string();
    serde_json::from_value(value)
        .unwrap_or_else(|error| panic!("{} from {shown}: {error}", std::any::type_name::<T>()))
}

fn j<T: Serialize>(value: &T) -> Value {
    serde_json::to_value(value).expect("a port value serializes")
}

fn lit<T: Serialize>(value: &T) -> String {
    must(j(value).as_str().map(str::to_string), "a string literal")
}

fn spread(base: Value, over: Value) -> Value {
    let mut base = base;
    if let (Some(fields), Value::Object(over)) = (base.as_object_mut(), over) {
        for (key, value) in over {
            fields.insert(key, value);
        }
    }
    base
}

fn without(base: Value, key: &str) -> Value {
    let mut base = base;
    if let Some(fields) = base.as_object_mut() {
        fields.remove(key);
    }
    base
}

fn absent(value: &Value, key: &str) -> bool {
    matches!(value.get(key), None | Some(Value::Null))
}

fn ids_of<T: Serialize>(rows: &[T]) -> Vec<String> {
    rows.iter().map(|row| must(j(row)["id"].as_str().map(str::to_string), "an id")).collect()
}

fn status(literal: &str) -> ProfileStatus {
    from(json!(literal))
}

fn board_kind(literal: &str) -> LastBoardKind {
    from(json!(literal))
}

fn deck_of(harness: &StoreHarness, slot: usize) -> Vec<String> {
    let size = usize::try_from(DECK_SIZE).expect("a deck size");
    harness.playable_ids[slot * size..slot * size + size].to_vec()
}

fn clocks(now: i64) -> MatchClocks {
    from(json!({
        "turnDeadline": now + 75_000,
        "promptDeadline": null,
        "graceDeadline": { "p1": null, "p2": null },
        "ceilingAt": now + 3_600_000,
    }))
}

fn match_row(id: &str, p1: &str, p2: &str, harness: &StoreHarness, now: i64) -> MatchRow {
    from(json!({
        "id": id,
        "seed": "seed-1",
        "players": [p1, p2],
        "decks": [deck_of(harness, 0), deck_of(harness, 1)],
        "catalogVersion": harness.catalog_version,
        "status": "live",
        "createdAt": now,
        "finishedAt": null,
        "clocks": j(&clocks(now)),
    }))
}

fn frozen_trio(harness: &StoreHarness, name: Option<&str>) -> FrozenTrio {
    from(json!({
        "name": name.unwrap_or("Ladder"),
        "decks": [
            { "name": "Aggro", "cards": deck_of(harness, 0) },
            { "name": "Control", "cards": deck_of(harness, 1) },
            { "name": "Tempo", "cards": deck_of(harness, 2) },
        ],
    }))
}

fn action(player_id: &str, nonce: &str) -> Action {
    from(json!({ "type": "endTurn", "playerId": player_id, "nonce": nonce }))
}

fn action_row(match_id: &str, seq: i64, player_id: &str, nonce: &str, at: i64) -> MatchActionRow {
    from(json!({ "matchId": match_id, "seq": seq, "action": j(&action(player_id, nonce)), "at": at }))
}

/// Postgres types every id column as a uuid.
fn id() -> String {
    uuid::Uuid::new_v4().to_string()
}

async fn pending_profile(harness: &StoreHarness, email: Option<&str>) -> Profile {
    let email = email.map(str::to_string).unwrap_or_else(|| format!("{}@example.test", id()));
    let user_id = harness.new_user_id(&email).await;
    if let Some(existing) = q!(harness, profiles_get_by_user_id(&user_id)) {
        return existing;
    }
    let input: ProfileCreateInput =
        from(json!({ "userId": user_id, "email": email, "rating": 1000, "at": harness.now() }));
    q!(harness, profiles_create(&input))
}

async fn active_profile(harness: &StoreHarness, email: Option<&str>) -> Profile {
    let profile = pending_profile(harness, email).await;
    q!(harness, profiles_set_status(&profile.id, status("active")));
    must(q!(harness, profiles_get_by_id(&profile.id)), "the profile after activation")
}

/// `N` fresh pending profiles, made in order.
async fn pending_profiles<const N: usize>(harness: &StoreHarness) -> [Profile; N] {
    let mut profiles = Vec::with_capacity(N);
    for _ in 0..N {
        profiles.push(pending_profile(harness, None).await);
    }
    profiles.try_into().unwrap_or_else(|_| panic!("{N} profiles"))
}

/// `N` fresh active profiles, made in order.
async fn active_profiles<const N: usize>(harness: &StoreHarness) -> [Profile; N] {
    let mut profiles = Vec::with_capacity(N);
    for _ in 0..N {
        profiles.push(active_profile(harness, None).await);
    }
    profiles.try_into().unwrap_or_else(|_| panic!("{N} profiles"))
}

fn saved_deck(harness: &StoreHarness, profile_id: &str, over: Value) -> SavedDeck {
    let at = harness.now();
    from(spread(
        json!({
            "id": id(),
            "profileId": profile_id,
            "name": "Aggro",
            "cards": deck_of(harness, 0)[..7].to_vec(),
            "portrait": null,
            "catalogVersion": harness.catalog_version,
            "createdAt": at,
            "updatedAt": at,
        }),
        over,
    ))
}

fn saved_trio(harness: &StoreHarness, profile_id: &str, deck_ids: Value, over: Value) -> SavedTrio {
    let at = harness.now();
    from(spread(
        json!({
            "id": id(),
            "profileId": profile_id,
            "name": "Ladder",
            "deckIds": deck_ids,
            "createdAt": at,
            "updatedAt": at,
        }),
        over,
    ))
}

mod profiles {
    use super::*;

    async fn creates_a_pending_profile_and_reads_it_back_by_id_and_by_user_id(harness: &StoreHarness) {
        let email = "pending@example.test";
        let user_id = harness.new_user_id(email).await;
        let input: ProfileCreateInput =
            from(json!({ "userId": user_id, "email": email, "rating": 1000, "at": harness.now() }));
        let created = q!(harness, profiles_create(&input));

        let shown = j(&created);
        assert_eq!(shown["status"], "pending");
        assert_eq!(shown["rating"].as_f64(), Some(1000.0));
        assert!(shown["inMatchId"].is_null());
        assert_eq!(shown["email"], email);
        assert_eq!(shown["userId"], user_id.as_str());

        assert_eq!(q!(harness, profiles_get_by_id(&created.id)), Some(created.clone()));
        assert_eq!(q!(harness, profiles_get_by_user_id(&user_id)), Some(created));
    }

    async fn returns_null_for_an_unknown_profile(harness: &StoreHarness) {
        assert!(q!(harness, profiles_get_by_id(&id())).is_none());
    }

    async fn reads_many_profiles_at_once(harness: &StoreHarness) {
        let [a, b] = pending_profiles(harness).await;
        let many = q!(harness, profiles_get_many(&[a.id.clone(), b.id.clone(), id()]));
        assert_eq!(sorted(&ids_of(&many)), sorted(&[a.id.clone(), b.id.clone()]));
    }

    /// A deleted seat reads back as the empty id on Postgres (KNOWN DIVERGENCES): not a uuid.
    async fn reads_many_profiles_past_an_id_that_is_not_a_uuid(harness: &StoreHarness) {
        let a = pending_profile(harness, None).await;
        let ids = [String::new(), a.id.clone(), "not-a-uuid".to_string()];
        let many = q!(harness, profiles_get_many(&ids));
        assert_eq!(ids_of(&many), vec![a.id.clone()], "{}", harness.name);
        assert!(q!(harness, profiles_get_many(&[String::new()])).is_empty(), "{}", harness.name);
    }

    async fn moves_the_rating_and_the_in_match_pointer(harness: &StoreHarness) {
        let profile = active_profile(harness, None).await;
        let match_id = id();
        let other = active_profile(harness, None).await;
        q!(harness, matches_create(&match_row(&match_id, &profile.id, &other.id, harness, harness.now())));

        // No rating-only write exists (SURFACE §11.2); see `profiles_set_glicko` (R603).
        let rating: Glicko = from(json!({ "rating": 1032, "deviation": 350, "volatility": 0.06 }));
        q!(harness, profiles_set_glicko(&profile.id, Ladder::Constructed, &rating));
        q!(harness, profiles_set_in_match(&profile.id, Some(match_id.as_str())));
        let rated = j(&must(q!(harness, profiles_get_by_id(&profile.id)), "the rated profile"));
        assert_eq!(rated["rating"].as_f64(), Some(1032.0));
        assert_eq!(rated["inMatchId"], match_id.as_str());

        q!(harness, profiles_set_in_match(&profile.id, None));
        assert!(j(&must(q!(harness, profiles_get_by_id(&profile.id)), "profile"))["inMatchId"].is_null());
    }

    async fn r890000_seat_claim_is_compare_and_set(harness: &StoreHarness) {
        let [profile, other] = active_profiles(harness).await;
        let first = id();
        let second = id();
        q!(harness, matches_create(&match_row(&first, &profile.id, &other.id, harness, harness.now())));
        q!(harness, matches_create(&match_row(&second, &profile.id, &other.id, harness, harness.now())));

        assert!(q!(harness, profiles_set_in_match(&profile.id, Some(first.as_str()))));
        assert!(!q!(harness, profiles_set_in_match(&profile.id, Some(second.as_str()))));
        assert_eq!(
            j(&must(q!(harness, profiles_get_by_id(&profile.id)), "profile"))["inMatchId"],
            first.as_str()
        );

        q!(harness, profiles_clear_in_match(&profile.id, &second));
        assert_eq!(
            j(&must(q!(harness, profiles_get_by_id(&profile.id)), "profile"))["inMatchId"],
            first.as_str()
        );
        q!(harness, profiles_clear_in_match(&profile.id, &first));
        assert!(j(&must(q!(harness, profiles_get_by_id(&profile.id)), "profile"))["inMatchId"].is_null());

        assert!(q!(harness, profiles_set_in_match(&profile.id, Some(second.as_str()))));
        assert!(q!(harness, profiles_set_in_match(&profile.id, None)));
        assert!(j(&must(q!(harness, profiles_get_by_id(&profile.id)), "profile"))["inMatchId"].is_null());

        assert!(call!(harness, profiles_set_in_match(&id(), Some(first.as_str()))).is_err());
        q!(harness, profiles_clear_in_match(&id(), &first));
    }

    async fn r603_round_trips_the_whole_glicko_triple(harness: &StoreHarness) {
        let profile = active_profile(harness, None).await;
        let created = j(&must(q!(harness, profiles_get_by_id(&profile.id)), "the new profile"));
        assert_eq!(created["rating"].as_f64(), Some(1000.0));
        assert_eq!(created["ratingDeviation"].as_f64(), Some(350.0));
        assert_eq!(created["ratingVolatility"].as_f64(), Some(0.06));

        let after: Glicko = from(json!({ "rating": 1016.25, "deviation": 330.5, "volatility": 0.059995 }));
        q!(harness, profiles_set_glicko(&profile.id, Ladder::Constructed, &after));
        let moved = j(&must(q!(harness, profiles_get_by_id(&profile.id)), "the rated profile"));
        assert_eq!(moved["rating"].as_f64(), Some(1016.25));
        assert_eq!(moved["ratingDeviation"].as_f64(), Some(330.5));
        assert_eq!(moved["ratingVolatility"].as_f64(), Some(0.059995));

        assert!(call!(harness, profiles_set_glicko(&id(), Ladder::Constructed, &after)).is_err());
    }

    async fn r10039001_a_face_is_unpicked_until_set_and_a_slot_left_out_is_kept(harness: &StoreHarness) {
        let profile = active_profile(harness, None).await;
        let read = async || {
            let read = must(q!(harness, profiles_get_by_id(&profile.id)), "the profile");
            (read.picture, read.frame)
        };
        assert_eq!(read().await, (None, None));
        let some = |id: &str| Some(id.to_string());
        let steps = [
            (Some(some("picture-lotus")), None, (some("picture-lotus"), None)),
            (None, Some(some("frame-ink")), (some("picture-lotus"), some("frame-ink"))),
            (Some(None), None, (None, some("frame-ink"))),
            (None, None, (None, some("frame-ink"))),
        ];
        for (picture, frame, after) in steps {
            let patch = FacePatch { picture, frame };
            q!(harness, profiles_set_face(&profile.id, &patch));
            assert_eq!(read().await, after, "{}: {patch:?}", harness.name);
        }
        let many = q!(harness, profiles_get_many(std::slice::from_ref(&profile.id)));
        assert_eq!(many[0].frame, some("frame-ink"), "{}", harness.name);
        assert!(call!(harness, profiles_set_face(&id(), &FacePatch::default())).is_err());
    }

    /// R111, R1310000: why `db/fake.rs` carries a trigger at all.
    async fn r111_r1310000_grants_one_copy_of_each_starter_card_on_pending_active_idempotently(
        harness: &StoreHarness,
    ) {
        let profile = pending_profile(harness, None).await;
        assert!(q!(harness, collection_get(&profile.id)).is_empty());

        q!(harness, profiles_set_status(&profile.id, status("active")));
        let granted = q!(harness, collection_get(&profile.id));
        let card_ids: Vec<String> = granted.iter().map(|entry| entry.card_id.clone()).collect();
        assert_eq!(sorted(&card_ids), sorted(&harness.starter_ids()));
        assert!(card_ids.len() < harness.playable_ids.len(), "a card that is not a starter is not granted");
        assert!(granted.iter().all(|entry| entry.quantity == 1));
        for token_id in &harness.token_ids {
            assert!(!granted.iter().any(|entry| entry.card_id == *token_id));
        }

        q!(harness, profiles_set_status(&profile.id, status("active")));
        assert_eq!(q!(harness, collection_get(&profile.id)), granted);
    }

    /// (R264): only named owners in a match, in order.
    async fn scoped_in_match_read_returns_only_busy_owners(harness: &StoreHarness) {
        let [busy_a, idle, busy_b] = active_profiles(harness).await;
        let match_id = id();
        let other = id();
        q!(harness, matches_create(&match_row(&match_id, &busy_a.id, &busy_b.id, harness, harness.now())));
        q!(harness, matches_create(&match_row(&other, &idle.id, &busy_a.id, harness, harness.now())));
        q!(harness, profiles_set_in_match(&busy_a.id, Some(match_id.as_str())));
        q!(harness, profiles_set_in_match(&busy_b.id, Some(match_id.as_str())));
        q!(harness, profiles_set_in_match(&idle.id, Some(other.as_str())));
        q!(harness, profiles_set_in_match(&idle.id, None));

        let named = vec![idle.id.clone(), busy_b.id.clone(), "not-a-uuid".to_string(), busy_a.id.clone()];
        assert_eq!(
            q!(harness, profiles_in_match(&named)),
            vec![busy_b.id.clone(), busy_a.id.clone()],
            "{}",
            harness.name
        );
        assert!(q!(harness, profiles_in_match(&[])).is_empty(), "{}", harness.name);
        assert!(
            q!(harness, profiles_in_match(std::slice::from_ref(&idle.id))).is_empty(),
            "{}",
            harness.name
        );
        let junk = "not-a-uuid".to_string();
        assert!(q!(harness, profiles_in_match(std::slice::from_ref(&junk))).is_empty(), "{}", harness.name);
    }

    /// R1705002: the fixture catalog holds nine of the eleven (core-089 and core-091 lie past it).
    async fn r1705002_an_account_becoming_active_owns_the_added_starter_cards(harness: &StoreHarness) {
        const ADDED: [&str; 11] = [
            "core-002", "core-003", "core-010", "core-031", "core-034", "core-043", "core-047", "core-072",
            "core-080", "core-089", "core-091",
        ];
        assert!(ADDED.iter().all(|id| STARTER_CARDS.contains(id)));
        let held: Vec<&str> =
            ADDED.into_iter().filter(|id| harness.playable_ids.iter().any(|card| card == id)).collect();
        assert_eq!(held.len(), 9);
        let profile = pending_profile(harness, None).await;
        q!(harness, profiles_set_status(&profile.id, status("active")));
        let granted = q!(harness, collection_get(&profile.id));
        for id in held {
            assert_eq!(
                granted.iter().find(|entry| entry.card_id == id).map(|entry| entry.quantity),
                Some(1),
                "{id}"
            );
        }
    }

    both_stores!(
        creates_a_pending_profile_and_reads_it_back_by_id_and_by_user_id,
        returns_null_for_an_unknown_profile,
        reads_many_profiles_at_once,
        reads_many_profiles_past_an_id_that_is_not_a_uuid,
        moves_the_rating_and_the_in_match_pointer,
        r890000_seat_claim_is_compare_and_set,
        r603_round_trips_the_whole_glicko_triple,
        r10039001_a_face_is_unpicked_until_set_and_a_slot_left_out_is_kept,
        r111_r1310000_grants_one_copy_of_each_starter_card_on_pending_active_idempotently,
        r1705002_an_account_becoming_active_owns_the_added_starter_cards,
        scoped_in_match_read_returns_only_busy_owners,
    );
}

mod r1434_usernames {
    use super::*;

    const COOLDOWN_MS: i64 = USERNAME_CHANGE_COOLDOWN_MS;

    fn claim_of(profile_id: &str, base: &str, expected_tag: Option<i64>, at: i64) -> UsernameClaim {
        UsernameClaim {
            profile_id: profile_id.to_string(),
            base: base.to_string(),
            key: username_key(base),
            expected_tag,
            at,
            cooldown_ms: COOLDOWN_MS,
        }
    }

    async fn username_now(harness: &StoreHarness, profile_id: &str) -> String {
        must(q!(harness, profiles_get_by_id(profile_id)), "the profile").username()
    }

    /// Claims `base` at the tag the store would give it now, as a fresh preview's save does.
    pub(super) async fn claim(harness: &StoreHarness, profile_id: &str, base: &str, at: i64) -> Option<i64> {
        let key = username_key(base);
        let tag = q!(harness, profiles_username_tag_for(profile_id, &key));
        let outcome = q!(harness, profiles_claim_username(&claim_of(profile_id, base, tag, at)));
        assert_eq!(outcome, UsernameClaimOutcome::Claimed { tag }, "{}: claim {base}", harness.name);
        tag
    }

    async fn r1434_new_accounts_are_player_1_2_3_in_order(harness: &StoreHarness) {
        let [a, b, c] = pending_profiles(harness).await;
        assert_eq!([a.username(), b.username(), c.username()], ["Player#1", "Player#2", "Player#3"]);
        for profile in [&a, &b, &c] {
            assert_eq!(profile.username_key, "player");
            assert!(!profile.username_prompted);
            assert_eq!(profile.username_changed_at, None);
        }
        assert_eq!(username_now(harness, &b.id).await, "Player#2");
    }

    async fn r1434_a_freed_default_tag_goes_to_the_next_new_account(harness: &StoreHarness) {
        let [a, b, c] = active_profiles(harness).await;
        assert_eq!(c.username(), "Player#3");
        assert_eq!(q!(harness, profiles_default_username_tag()), 4, "{}", harness.name);

        assert_eq!(claim(harness, &b.id, "Bob", harness.now()).await, None);
        assert_eq!(username_now(harness, &b.id).await, "Bob");
        assert_eq!(q!(harness, profiles_default_username_tag()), 2, "{}", harness.name);
        let d = pending_profile(harness, None).await;
        assert_eq!(d.username(), "Player#2", "{}: the rename freed #2", harness.name);

        assert!(q!(harness, profiles_remove(&a.id)));
        assert_eq!(q!(harness, profiles_default_username_tag()), 1, "{}", harness.name);
        let e = pending_profile(harness, None).await;
        assert_eq!(e.username(), "Player#1", "{}: the deletion freed #1", harness.name);
        let f = pending_profile(harness, None).await;
        assert_eq!(f.username(), "Player#4");
    }

    async fn r1434_first_claim_is_bare_then_the_lowest_free_tag_and_freed_tags_are_reused(
        harness: &StoreHarness,
    ) {
        let at = harness.now();
        let [a, b, c, d] = active_profiles(harness).await;
        assert_eq!(claim(harness, &a.id, "Max", at).await, None);
        assert_eq!(claim(harness, &b.id, "Max", at).await, Some(1));
        assert_eq!(claim(harness, &c.id, "Max", at).await, Some(2));
        assert_eq!(
            [
                username_now(harness, &a.id).await,
                username_now(harness, &b.id).await,
                username_now(harness, &c.id).await
            ],
            ["Max", "Max#1", "Max#2"]
        );

        assert_eq!(claim(harness, &b.id, "Zed", at + COOLDOWN_MS).await, None);
        assert_eq!(claim(harness, &d.id, "Max", at).await, Some(1));
        assert_eq!(username_now(harness, &d.id).await, "Max#1");

        assert_eq!(claim(harness, &a.id, "Ann", at + COOLDOWN_MS).await, None);
        let e = active_profile(harness, None).await;
        assert_eq!(claim(harness, &e.id, "Max", at).await, None);
        assert_eq!(username_now(harness, &e.id).await, "Max");
    }

    async fn r1434_names_clash_on_their_nfkc_case_fold(harness: &StoreHarness) {
        let at = harness.now();
        let [a, b, c, d, e] = active_profiles(harness).await;
        assert_eq!(claim(harness, &a.id, "Max", at).await, None);
        assert_eq!(claim(harness, &b.id, "max", at).await, Some(1));
        // R1432: fullwidth `ＭＡＸ` is stored as `MAX`.
        let fullwidth = normalize_username("ＭＡＸ").expect("fullwidth MAX is a name");
        assert_eq!(fullwidth, "MAX");
        assert_eq!(claim(harness, &c.id, &fullwidth, at).await, Some(2));
        assert_eq!(username_now(harness, &c.id).await, "MAX#2");

        assert_eq!(claim(harness, &d.id, "Straße", at).await, None);
        assert_eq!(claim(harness, &e.id, "STRASSE", at).await, Some(1));
        assert_eq!(username_now(harness, &e.id).await, "STRASSE#1");
    }

    async fn r1434_the_callers_own_name_is_not_taken_against_them(harness: &StoreHarness) {
        let at = harness.now();
        let [a, b] = active_profiles(harness).await;
        assert_eq!(claim(harness, &a.id, "Max", at).await, None);
        assert_eq!(q!(harness, profiles_username_tag_for(&a.id, "max")), None);
        assert_eq!(q!(harness, profiles_username_tag_for(&b.id, "max")), Some(1));
        let tag = q!(harness, profiles_username_tag_for(&b.id, "player"));
        assert_eq!(tag, None, "{}: no one else holds bare Player", harness.name);
        assert_eq!(claim(harness, &a.id, "MAX", at + COOLDOWN_MS).await, None);
        assert_eq!(username_now(harness, &a.id).await, "MAX");
    }

    /// R1435.
    async fn r1435_a_claim_whose_outcome_changed_writes_nothing(harness: &StoreHarness) {
        let at = harness.now();
        let [a, b] = active_profiles(harness).await;
        assert_eq!(q!(harness, profiles_username_tag_for(&b.id, "max")), None);
        assert_eq!(claim(harness, &a.id, "Max", at).await, None);
        let stale = q!(harness, profiles_claim_username(&claim_of(&b.id, "Max", None, at)));
        assert_eq!(stale, UsernameClaimOutcome::Changed { tag: Some(1) });
        let unchanged = must(q!(harness, profiles_get_by_id(&b.id)), "b");
        assert_eq!(unchanged.username(), b.username());
        assert_eq!(unchanged.username_changed_at, None);
        assert!(!unchanged.username_prompted);
    }

    async fn r1434_two_concurrent_claims_of_one_name_get_different_tags(harness: &StoreHarness) {
        let at = harness.now();
        let [a, b] = active_profiles(harness).await;
        let (first, second) = tokio::join!(
            async { q!(harness, profiles_claim_username(&claim_of(&a.id, "Max", None, at))) },
            async { q!(harness, profiles_claim_username(&claim_of(&b.id, "Max", None, at))) },
        );
        let mut outcomes = [first.clone(), second.clone()];
        outcomes.sort_by_key(|outcome| matches!(outcome, UsernameClaimOutcome::Changed { .. }));
        assert_eq!(
            outcomes,
            [UsernameClaimOutcome::Claimed { tag: None }, UsernameClaimOutcome::Changed { tag: Some(1) }],
            "{}: one claim lands bare and the other is told the name is taken",
            harness.name
        );
        let loser = if matches!(first, UsernameClaimOutcome::Claimed { .. }) { &b } else { &a };
        assert_eq!(claim(harness, &loser.id, "Max", at).await, Some(1));
        let mut names = [username_now(harness, &a.id).await, username_now(harness, &b.id).await];
        names.sort();
        assert_eq!(names, ["Max", "Max#1"]);
    }

    async fn r1434_two_concurrent_new_accounts_get_different_tags(harness: &StoreHarness) {
        let (a, b) = tokio::join!(pending_profile(harness, None), pending_profile(harness, None));
        let mut names = [a.username(), b.username()];
        names.sort();
        assert_eq!(names, ["Player#1", "Player#2"]);
    }

    /// R1435.
    async fn r1435_a_second_change_inside_the_cooldown_is_refused(harness: &StoreHarness) {
        let at = harness.now();
        let a = active_profile(harness, None).await;
        assert_eq!(a.username_changed_at, None);
        assert_eq!(claim(harness, &a.id, "Max", at).await, None);
        let changed = must(q!(harness, profiles_get_by_id(&a.id)), "a");
        assert_eq!(changed.username_changed_at, Some(at));
        assert!(changed.username_prompted, "{}: a pick answers the prompt", harness.name);

        let early = q!(harness, profiles_claim_username(&claim_of(&a.id, "Ann", None, at + COOLDOWN_MS - 1)));
        assert_eq!(early, UsernameClaimOutcome::Cooldown { next_change_at: at + COOLDOWN_MS });
        assert_eq!(username_now(harness, &a.id).await, "Max");

        assert_eq!(claim(harness, &a.id, "Ann", at + COOLDOWN_MS).await, None);
        assert_eq!(username_now(harness, &a.id).await, "Ann");
    }

    /// R1435: "Skip for now" keeps the default.
    async fn r1435_skipping_answers_the_prompt_and_keeps_the_name(harness: &StoreHarness) {
        let a = active_profile(harness, None).await;
        assert!(!a.username_prompted);
        q!(harness, profiles_answer_username_prompt(&a.id));
        let skipped = must(q!(harness, profiles_get_by_id(&a.id)), "a");
        assert!(skipped.username_prompted);
        assert_eq!(skipped.username(), a.username());
        assert_eq!(skipped.username_changed_at, None);
        assert!(call!(harness, profiles_answer_username_prompt(&id())).is_err());
    }

    /// R1443.
    async fn r1443_reads_a_profile_back_by_its_username(harness: &StoreHarness) {
        let a_email = format!("{}@example.test", id());
        let a = active_profile(harness, Some(&a_email)).await;
        let b = active_profile(harness, None).await;
        assert_eq!(claim(harness, &a.id, "Max", harness.now()).await, None);
        assert_eq!(claim(harness, &b.id, "Max", harness.now()).await, Some(1));

        let found = q!(harness, profiles_get_by_username("max", None));
        let found = must(found, "Max");
        assert_eq!(found.id, a.id, "{}", harness.name);
        assert_eq!(found.email, a_email, "{}: the address it signs in with", harness.name);
        let found = q!(harness, profiles_get_by_username("max", Some(1)));
        assert_eq!(must(found, "Max#1").id, b.id, "{}", harness.name);
        for (key, tag) in [("max", Some(2)), ("player", None), ("max", Some(i64::MAX))] {
            let found = q!(harness, profiles_get_by_username(key, tag));
            assert_eq!(found, None, "{}: {key} {tag:?}", harness.name);
        }
    }

    both_stores!(
        r1434_new_accounts_are_player_1_2_3_in_order,
        r1434_a_freed_default_tag_goes_to_the_next_new_account,
        r1434_first_claim_is_bare_then_the_lowest_free_tag_and_freed_tags_are_reused,
        r1434_names_clash_on_their_nfkc_case_fold,
        r1434_the_callers_own_name_is_not_taken_against_them,
        r1435_a_claim_whose_outcome_changed_writes_nothing,
        r1434_two_concurrent_claims_of_one_name_get_different_tags,
        r1434_two_concurrent_new_accounts_get_different_tags,
        r1435_a_second_change_inside_the_cooldown_is_refused,
        r1435_skipping_answers_the_prompt_and_keeps_the_name,
        r1443_reads_a_profile_back_by_its_username,
    );
}

/// §9.8's watch: `accounts` counts distinct profiles; rows come back ordered by hash.
mod activations {
    use super::*;

    async fn r10423002_lists_one_ip_hash_behind_six_accounts_and_not_six_hashes_behind_one_account_each(
        harness: &StoreHarness,
    ) {
        let now = harness.now();
        let window = 3_600_000;
        let shared = format!("ip-shared-{}", id());
        let log = |profile: Option<&Profile>, ip_hash: &str, at: i64| AccountActivation {
            profile_id: profile.map(|p| p.id.clone()),
            ip_hash: ip_hash.to_owned(),
            at,
        };
        let mut rows = Vec::new();
        for _ in 0..6 {
            rows.push(log(Some(&pending_profile(harness, None).await), &shared, now));
        }
        // A deleted account's, and one from before the window.
        rows.push(log(None, &shared, now - 5));
        rows.push(log(Some(&pending_profile(harness, None).await), &shared, now - window - 1000));
        let solo = pending_profile(harness, None).await;
        let singles: Vec<String> = (0..6).map(|n| format!("ip-solo-{n}-{}", id())).collect();
        rows.extend(singles.iter().map(|ip_hash| log(Some(&solo), ip_hash, now)));
        for row in &rows {
            q!(harness, activations_append(row));
        }

        let cluster = |ip_hash: &str, accounts: i64, activations: i64| InviteCluster {
            ip_hash: ip_hash.to_owned(),
            accounts,
            activations,
        };
        let expected = |shared_row: InviteCluster| {
            let mut rows: Vec<InviteCluster> = singles.iter().map(|hash| cluster(hash, 1, 1)).collect();
            rows.push(shared_row);
            rows.sort_by(|a, b| a.ip_hash.cmp(&b.ip_hash));
            rows
        };

        assert_eq!(q!(harness, activations_clusters(now - window)), expected(cluster(&shared, 6, 7)));
        assert_eq!(q!(harness, activations_clusters(now - window - 2000)), expected(cluster(&shared, 7, 8)));
        assert_eq!(q!(harness, activations_clusters(now + 60_000)), Vec::new());
    }

    both_stores!(r10423002_lists_one_ip_hash_behind_six_accounts_and_not_six_hashes_behind_one_account_each,);
}

/// `Store.activate` in plpgsql and in the fake. `api/activation.rs` runs on the fake, so only this notices a
/// disagreement: every result is exercised.
mod activate {
    use super::*;
    use jackioh_server::device_accounts::store::DeviceAccount;

    const PER_ADDRESS: i32 = 3;
    const PER_DAY: i32 = 7;

    async fn activate_from(harness: &StoreHarness, profile_id: &str, ip_hash: &str) -> String {
        let input = ActivateInput {
            profile_id: profile_id.to_string(),
            ip_hash: ip_hash.to_string(),
            per_hour: PER_ADDRESS,
            per_day: PER_DAY,
        };
        lit(&q!(harness, activate(&input)))
    }

    async fn status_of(harness: &StoreHarness, profile_id: &str) -> String {
        lit(&must(q!(harness, profiles_get_by_id(profile_id)), "the profile").status)
    }

    /// The accounts and rows the log holds for `ip_hash`.
    async fn logged(harness: &StoreHarness, ip_hash: &str) -> (i64, i64) {
        q!(harness, activations_clusters(0))
            .into_iter()
            .find(|row| row.ip_hash == ip_hash)
            .map_or((0, 0), |row| (row.accounts, row.activations))
    }

    async fn r10423000_activates_a_pending_account_grants_its_starter_cards_once_and_logs_it(
        harness: &StoreHarness,
    ) {
        let profile = pending_profile(harness, None).await;
        assert_eq!(activate_from(harness, &profile.id, "ip-ok").await, "ok");
        assert_eq!(status_of(harness, &profile.id).await, "active");
        // R111's launch grant (R1310000).
        assert_eq!(q!(harness, collection_get(&profile.id)).len(), harness.starter_ids().len());
        assert_eq!(logged(harness, "ip-ok").await, (1, 1));

        assert_eq!(activate_from(harness, &profile.id, "ip-ok").await, "not_pending");
        assert_eq!(q!(harness, collection_get(&profile.id)).len(), harness.starter_ids().len());
        assert_eq!(logged(harness, "ip-ok").await, (1, 1));
    }

    async fn r10423000_refuses_every_account_that_is_not_a_persons_pending_one(harness: &StoreHarness) {
        let active = active_profile(harness, None).await;
        let banned = pending_profile(harness, None).await;
        q!(harness, profiles_set_status(&banned.id, status("banned")));
        let device = id();
        q!(
            harness,
            device_accounts_create(&DeviceAccount {
                profile_id: device.clone(),
                key_hash: "ab".repeat(32),
                created_at: 0,
                last_used_at: 0,
            })
        );
        for (profile_id, stays) in [(&active.id, "active"), (&banned.id, "banned"), (&device, "pending")] {
            assert_eq!(activate_from(harness, profile_id, "ip-no").await, "not_pending", "{stays}");
            assert_eq!(status_of(harness, profile_id).await, stays);
        }
        assert_eq!(activate_from(harness, &id(), "ip-no").await, "not_pending");
        assert_eq!(logged(harness, "ip-no").await, (0, 0));
    }

    async fn r10423000_refuses_a_pending_account_whose_email_is_not_verified(harness: &StoreHarness) {
        let profile = pending_profile(harness, None).await;
        harness.set_email_verified(&profile.id, false).await;
        assert_eq!(activate_from(harness, &profile.id, "ip-mail").await, "email_unverified");
        assert_eq!(status_of(harness, &profile.id).await, "pending");
        assert_eq!(logged(harness, "ip-mail").await, (0, 0));

        harness.set_email_verified(&profile.id, true).await;
        assert_eq!(activate_from(harness, &profile.id, "ip-mail").await, "ok");
    }

    /// R10423002: the accounts of the last hour, from this address alone; a refusal is not counted.
    async fn r10423002_an_address_makes_so_many_accounts_active_in_an_hour(harness: &StoreHarness) {
        let ip_hash = format!("ip-{}", id());
        let long_ago = harness.now() - 3_600_000 - 60_000;
        for _ in 0..PER_ADDRESS {
            let row = AccountActivation { profile_id: None, ip_hash: ip_hash.clone(), at: long_ago };
            q!(harness, activations_append(&row));
        }
        for n in 1..=PER_ADDRESS {
            let profile = pending_profile(harness, None).await;
            assert_eq!(activate_from(harness, &profile.id, &ip_hash).await, "ok", "account {n}");
        }
        let next = pending_profile(harness, None).await;
        for _ in 0..2 {
            assert_eq!(activate_from(harness, &next.id, &ip_hash).await, "rate_limited_ip");
        }
        assert_eq!(status_of(harness, &next.id).await, "pending");
        assert_eq!(logged(harness, &ip_hash).await.1, i64::from(PER_ADDRESS) * 2);
        assert_eq!(activate_from(harness, &next.id, "ip-elsewhere").await, "ok");
    }

    /// R10423002: and of the last 24 hours. The day answers first, its wait being the longer.
    async fn r10423002_an_address_makes_so_many_accounts_active_in_a_day(harness: &StoreHarness) {
        let ip_hash = format!("ip-{}", id());
        let hour = 3_600_000;
        let log = async |ago: i64, rows: i32| {
            for _ in 0..rows {
                let at = harness.now() - ago;
                let row = AccountActivation { profile_id: None, ip_hash: ip_hash.clone(), at };
                q!(harness, activations_append(&row));
            }
        };
        log(24 * hour + 60_000, PER_DAY).await;
        log(23 * hour, 1).await;
        log(2 * hour, PER_DAY - 2).await;
        let last = pending_profile(harness, None).await;
        assert_eq!(activate_from(harness, &last.id, &ip_hash).await, "ok", "the day's last place");
        let next = pending_profile(harness, None).await;
        assert_eq!(activate_from(harness, &next.id, &ip_hash).await, "rate_limited_ip_day");
        log(0, PER_ADDRESS).await;
        assert_eq!(activate_from(harness, &next.id, &ip_hash).await, "rate_limited_ip_day", "both spent");
        assert_eq!(status_of(harness, &next.id).await, "pending");
        assert_eq!(activate_from(harness, &next.id, "ip-elsewhere-day").await, "ok");
    }

    async fn r10423003_refuses_every_new_account_while_they_are_paused(harness: &StoreHarness) {
        let profile = pending_profile(harness, None).await;
        assert!(q!(harness, new_accounts_enabled()));
        assert!(q!(harness, new_accounts_set_enabled(false)));
        assert!(!q!(harness, new_accounts_set_enabled(false)));
        assert!(!q!(harness, new_accounts_enabled()));
        assert_eq!(activate_from(harness, &profile.id, "ip-pause").await, "paused");
        assert_eq!(status_of(harness, &profile.id).await, "pending");
        assert_eq!(logged(harness, "ip-pause").await, (0, 0));

        assert!(!q!(harness, new_accounts_set_enabled(true)));
        assert_eq!(activate_from(harness, &profile.id, "ip-pause").await, "ok");
    }

    both_stores!(
        r10423000_activates_a_pending_account_grants_its_starter_cards_once_and_logs_it,
        r10423000_refuses_every_account_that_is_not_a_persons_pending_one,
        r10423000_refuses_a_pending_account_whose_email_is_not_verified,
        r10423002_an_address_makes_so_many_accounts_active_in_an_hour,
        r10423002_an_address_makes_so_many_accounts_active_in_a_day,
        r10423003_refuses_every_new_account_while_they_are_paused,
    );
}

mod collection {
    use super::*;

    fn entry(card_id: &str, quantity: i64) -> CollectionEntry {
        from(json!({ "cardId": card_id, "quantity": quantity }))
    }

    fn grant(profile_id: &str, card_id: &str, delta: i64, at: i64) -> CollectionGrant {
        from(
            json!({ "profileId": profile_id, "cardId": card_id, "delta": delta, "reason": "admin", "at": at }),
        )
    }

    async fn sets_absolute_quantities_and_appends_grants(harness: &StoreHarness) {
        let profile = pending_profile(harness, None).await;
        let first = must(harness.playable_ids.first().cloned(), "a card");
        let second = must(harness.playable_ids.get(1).cloned(), "a card");

        q!(harness, collection_upsert_quantities(&profile.id, &[entry(&first, 2), entry(&second, 1)]));
        q!(
            harness,
            collection_append_grants(&[
                grant(&profile.id, &first, 2, harness.now()),
                grant(&profile.id, &second, 1, harness.now()),
            ])
        );

        let owned = q!(harness, collection_get(&profile.id));
        let card_ids: Vec<String> = owned.iter().map(|entry| entry.card_id.clone()).collect();
        assert_eq!(sorted(&card_ids), sorted(&[first.clone(), second.clone()]));
        assert_eq!(must(owned.iter().find(|entry| entry.card_id == first), "the first card").quantity, 2);

        q!(harness, collection_upsert_quantities(&profile.id, &[entry(&first, 5)]));
        let after = q!(harness, collection_get(&profile.id));
        assert_eq!(must(after.iter().find(|entry| entry.card_id == first), "the first card").quantity, 5);
    }

    async fn rolls_both_ledger_writes_back_when_the_transaction_throws(harness: &StoreHarness) {
        let profile = active_profile(harness, None).await;
        let card_id = must(harness.playable_ids.first().cloned(), "a card");
        let before = q!(harness, collection_get(&profile.id));

        let failed: Result<(), String> = async {
            let mut t = harness.db.begin(None).await.map_err(|error| error.to_string())?;
            t.collection_upsert_quantities(&profile.id, &[entry(&card_id, 9)])
                .await
                .map_err(|error| error.to_string())?;
            t.collection_append_grants(&[grant(&profile.id, &card_id, 8, harness.now())])
                .await
                .map_err(|error| error.to_string())?;
            Err::<(), String>("fault injected after both writes".to_string())
        }
        .await;
        assert!(must(failed.err(), "the injected fault").contains("fault injected"));

        assert_eq!(q!(harness, collection_get(&profile.id)), before);
    }

    async fn commits_what_a_transaction_that_returns_wrote(harness: &StoreHarness) {
        let profile = active_profile(harness, None).await;
        let card_id = must(harness.playable_ids.first().cloned(), "a card");
        let mut t = harness.db.begin(None).await.expect("begin");
        t.collection_upsert_quantities(&profile.id, &[entry(&card_id, 3)]).await.expect("upsert");
        t.commit().await.expect("commit");
        let owned = q!(harness, collection_get(&profile.id));
        assert_eq!(must(owned.iter().find(|entry| entry.card_id == card_id), "the card").quantity, 3);
    }

    async fn a_collection_grant_keeps_its_dev_mark(harness: &StoreHarness) {
        let profile = pending_profile(harness, None).await;
        let card_id = must(harness.playable_ids.first().cloned(), "a card");
        let marked = CollectionGrant { dev: true, ..grant(&profile.id, &card_id, -1, harness.now()) };
        q!(harness, collection_append_grants(&[grant(&profile.id, &card_id, 1, harness.now()), marked]));
        assert_eq!(harness.collection_dev_marks(&profile.id).await, vec![false, true]);
    }

    /// R1300000: `collection_grants_dev_check`.
    async fn r1300000_a_dev_reason_is_written_only_with_the_dev_mark(harness: &StoreHarness) {
        let profile = pending_profile(harness, None).await;
        let card_id = must(harness.playable_ids.first().cloned(), "a card");
        let dev = |dev: bool| CollectionGrant {
            reason: "dev".to_string(),
            dev,
            ..grant(&profile.id, &card_id, 1, harness.now())
        };
        q!(harness, collection_append_grants(&[dev(true)]));
        assert_eq!(harness.collection_dev_marks(&profile.id).await, vec![true]);
        let refused = call!(harness, collection_append_grants(&[dev(false)]));
        assert!(refused.is_err(), "{}: an unmarked dev reason was written", harness.name);
        assert_eq!(harness.collection_dev_marks(&profile.id).await, vec![true]);
    }

    both_stores!(
        sets_absolute_quantities_and_appends_grants,
        rolls_both_ledger_writes_back_when_the_transaction_throws,
        commits_what_a_transaction_that_returns_wrote,
        a_collection_grant_keeps_its_dev_mark,
        r1300000_a_dev_reason_is_written_only_with_the_dev_mark,
    );
}

// Saved decks and trios (R250, R252, R256)
mod decks {
    use super::*;

    async fn r250_lists_nothing_before_anything_is_saved(harness: &StoreHarness) {
        let profile = active_profile(harness, None).await;
        assert!(q!(harness, decks_list(&profile.id)).is_empty());
        assert!(q!(harness, decks_get(&id())).is_none());
    }

    async fn r250_creates_a_draft_deck_and_reads_it_back_exactly_card_order_included(harness: &StoreHarness) {
        let profile = active_profile(harness, None).await;
        let mut cards = deck_of(harness, 0)[..5].to_vec();
        cards.reverse();
        let deck = saved_deck(harness, &profile.id, json!({ "cards": cards }));
        assert_eq!(lit(&q!(harness, decks_upsert(&deck, 10))), "created");
        assert_eq!(q!(harness, decks_get(&deck.id)), Some(deck.clone()));
        assert_eq!(q!(harness, decks_list(&profile.id)), vec![deck]);
    }

    async fn r641_round_trips_the_portrait_null_and_a_known_id_and_re_saves_it_in_place(
        harness: &StoreHarness,
    ) {
        let profile = active_profile(harness, None).await;
        let portraitless = saved_deck(harness, &profile.id, json!({}));
        // One tick later, so "oldest first" asks a real ordering question.
        let later = harness.now() + 1_000;
        let pictured = saved_deck(
            harness,
            &profile.id,
            json!({
                "portrait": "gary",
                "createdAt": later,
                "updatedAt": later,
            }),
        );
        assert!(j(&portraitless)["portrait"].is_null());
        assert_ne!(portraitless, pictured);

        assert_eq!(lit(&q!(harness, decks_upsert(&portraitless, 10))), "created");
        assert_eq!(lit(&q!(harness, decks_upsert(&pictured, 10))), "created");
        assert_eq!(q!(harness, decks_get(&portraitless.id)), Some(portraitless.clone()));
        assert_eq!(q!(harness, decks_get(&pictured.id)), Some(pictured.clone()));
        let portraits: Vec<Value> =
            q!(harness, decks_list(&profile.id)).iter().map(|deck| j(deck)["portrait"].clone()).collect();
        assert_eq!(portraits, vec![Value::Null, json!("gary")]);

        let changed: SavedDeck =
            from(spread(j(&pictured), json!({ "portrait": null, "updatedAt": harness.now() + 1_000 })));
        assert_eq!(lit(&q!(harness, decks_upsert(&changed, 10))), "updated");
        let expected: SavedDeck =
            from(spread(j(&changed), json!({ "createdAt": j(&pictured)["createdAt"] })));
        assert_eq!(q!(harness, decks_get(&pictured.id)), Some(expected));
    }

    async fn r1297000_round_trips_a_deck_s_cosmetics_and_clears_them_in_place(harness: &StoreHarness) {
        let profile = active_profile(harness, None).await;
        let plain = saved_deck(harness, &profile.id, json!({}));
        // R641: one tick later, so not a tie.
        let later = harness.now() + 1_000;
        let dressed = saved_deck(
            harness,
            &profile.id,
            json!({
                "tableCosmetic": "table-felt",
                "fieldCosmetic": "field-rain",
                "cardBackCosmetic": "card-back-blueprint",
                "createdAt": later,
                "updatedAt": later,
            }),
        );
        assert_eq!(plain.table_cosmetic, None);
        assert!(j(&plain).get("tableCosmetic").is_none());
        assert_ne!(plain, dressed);

        assert_eq!(lit(&q!(harness, decks_upsert(&plain, 10))), "created");
        assert_eq!(lit(&q!(harness, decks_upsert(&dressed, 10))), "created");
        assert_eq!(q!(harness, decks_get(&plain.id)), Some(plain.clone()));
        assert_eq!(q!(harness, decks_get(&dressed.id)), Some(dressed.clone()));
        let listed = q!(harness, decks_list(&profile.id));
        assert_eq!(listed, vec![plain.clone(), dressed.clone()]);
        assert_eq!(listed[1].table_cosmetic.as_deref(), Some("table-felt"));
        assert_eq!(listed[1].field_cosmetic.as_deref(), Some("field-rain"));
        assert_eq!(listed[1].card_back_cosmetic.as_deref(), Some("card-back-blueprint"));

        let swapped: SavedDeck = from(spread(
            j(&dressed),
            json!({ "tableCosmetic": "table-wood", "fieldCosmetic": null, "updatedAt": harness.now() + 2_000 }),
        ));
        assert_eq!(lit(&q!(harness, decks_upsert(&swapped, 10))), "updated");
        let kept = must(q!(harness, decks_get(&dressed.id)), "the re-saved deck");
        assert_eq!(kept.table_cosmetic.as_deref(), Some("table-wood"));
        assert_eq!(kept.field_cosmetic, None);
        assert_eq!(kept.card_back_cosmetic.as_deref(), Some("card-back-blueprint"));
        assert_eq!(kept.created_at, dressed.created_at);

        let cleared: SavedDeck = from(spread(
            j(&kept),
            json!({
                "tableCosmetic": null,
                "fieldCosmetic": null,
                "cardBackCosmetic": null,
                "updatedAt": harness.now() + 3_000,
            }),
        ));
        assert_eq!(lit(&q!(harness, decks_upsert(&cleared, 10))), "updated");
        let after = must(q!(harness, decks_get(&dressed.id)), "the cleared deck");
        assert_eq!(
            (after.table_cosmetic, after.field_cosmetic, after.card_back_cosmetic),
            (None, None, None)
        );
    }

    async fn r256_updates_the_name_cards_and_version_in_place_and_keeps_created_at(harness: &StoreHarness) {
        let profile = active_profile(harness, None).await;
        let deck = saved_deck(harness, &profile.id, json!({}));
        q!(harness, decks_upsert(&deck, 10));
        let shown = j(&deck);
        let created_at = must(shown["createdAt"].as_i64(), "createdAt");
        let updated_at = must(shown["updatedAt"].as_i64(), "updatedAt");
        let edited: SavedDeck = from(spread(
            shown.clone(),
            json!({
                "name": "Aggro v2",
                "cards": deck_of(harness, 1),
                "createdAt": created_at + 99_000,
                "updatedAt": updated_at + 5_000,
            }),
        ));
        assert_eq!(lit(&q!(harness, decks_upsert(&edited, 10))), "updated");
        let expected: SavedDeck = from(spread(j(&edited), json!({ "createdAt": created_at })));
        assert_eq!(q!(harness, decks_get(&deck.id)), Some(expected));
    }

    async fn r250_lists_a_profile_s_decks_oldest_first_and_only_its_own(harness: &StoreHarness) {
        let [a, b] = active_profiles(harness).await;
        let now = harness.now();
        let second = saved_deck(
            harness,
            &a.id,
            json!({ "name": "Second", "createdAt": now + 2, "updatedAt": now + 2 }),
        );
        let first = saved_deck(
            harness,
            &a.id,
            json!({ "name": "First", "createdAt": now + 1, "updatedAt": now + 1 }),
        );
        q!(harness, decks_upsert(&second, 10));
        q!(harness, decks_upsert(&first, 10));
        q!(harness, decks_upsert(&saved_deck(harness, &b.id, json!({})), 10));
        let names: Vec<Value> =
            q!(harness, decks_list(&a.id)).iter().map(|deck| j(deck)["name"].clone()).collect();
        assert_eq!(names, vec![json!("First"), json!("Second")]);
    }

    async fn r250_refuses_a_create_past_the_cap_and_still_updates_at_the_cap(harness: &StoreHarness) {
        let profile = active_profile(harness, None).await;
        let decks =
            [saved_deck(harness, &profile.id, json!({})), saved_deck(harness, &profile.id, json!({}))];
        for deck in &decks {
            assert_eq!(lit(&q!(harness, decks_upsert(deck, 2))), "created");
        }
        assert_eq!(lit(&q!(harness, decks_upsert(&saved_deck(harness, &profile.id, json!({})), 2))), "limit");
        assert_eq!(q!(harness, decks_list(&profile.id)).len(), 2);
        let renamed: SavedDeck = from(spread(j(&decks[0]), json!({ "name": "Renamed" })));
        assert_eq!(lit(&q!(harness, decks_upsert(&renamed, 2))), "updated");
    }

    async fn r256_refuses_to_overwrite_another_profile_s_deck_whatever_the_id(harness: &StoreHarness) {
        let [owner, other] = active_profiles(harness).await;
        let deck = saved_deck(harness, &owner.id, json!({}));
        q!(harness, decks_upsert(&deck, 10));
        let theirs: SavedDeck = from(spread(j(&deck), json!({ "profileId": other.id, "name": "Mine now" })));
        assert_eq!(lit(&q!(harness, decks_upsert(&theirs, 10))), "not_owner");
        assert_eq!(j(&must(q!(harness, decks_get(&deck.id)), "the deck"))["name"], "Aggro");
        assert!(!q!(harness, decks_remove(&other.id, &deck.id)));
    }

    async fn r252_removes_a_deck_and_empties_every_trio_slot_that_named_it(harness: &StoreHarness) {
        let profile = active_profile(harness, None).await;
        let x = saved_deck(harness, &profile.id, json!({}));
        let y = saved_deck(harness, &profile.id, json!({}));
        q!(harness, decks_upsert(&x, 10));
        q!(harness, decks_upsert(&y, 10));
        let trio = saved_trio(harness, &profile.id, json!([x.id, null, y.id]), json!({}));
        assert_eq!(lit(&q!(harness, trios_upsert(&trio, 5))), "created");

        assert!(q!(harness, decks_remove(&profile.id, &x.id)));
        assert!(q!(harness, decks_get(&x.id)).is_none());
        assert_eq!(
            j(&must(q!(harness, trios_get(&trio.id)), "the trio"))["deckIds"],
            json!([null, null, y.id])
        );
        assert!(!q!(harness, decks_remove(&profile.id, &x.id)));
    }

    async fn decks_get_many_returns_each_known_deck_whatever_its_owner_and_skips_the_rest(
        harness: &StoreHarness,
    ) {
        let [a, b] = active_profiles(harness).await;
        let own = saved_deck(harness, &a.id, json!({}));
        let theirs = saved_deck(harness, &b.id, json!({}));
        q!(harness, decks_upsert(&own, 10));
        q!(harness, decks_upsert(&theirs, 10));
        let asked = vec![own.id.clone(), theirs.id.clone(), id(), "not-a-uuid".to_string(), own.id.clone()];
        let mut got = q!(harness, decks_get_many(&asked));
        got.sort_by(|x, y| x.id.cmp(&y.id));
        let mut want = vec![own.clone(), theirs.clone()];
        want.sort_by(|x, y| x.id.cmp(&y.id));
        assert_eq!(got, want);
        assert_eq!(
            got.iter().find(|deck| deck.id == own.id).map(|deck| deck.cards.clone()),
            Some(own.cards.clone())
        );
        assert!(q!(harness, decks_get_many(&Vec::<String>::new())).is_empty());
        assert!(q!(harness, decks_get_many(&["not-a-uuid".to_string()])).is_empty());
    }

    both_stores!(
        r250_lists_nothing_before_anything_is_saved,
        r250_creates_a_draft_deck_and_reads_it_back_exactly_card_order_included,
        r641_round_trips_the_portrait_null_and_a_known_id_and_re_saves_it_in_place,
        r1297000_round_trips_a_deck_s_cosmetics_and_clears_them_in_place,
        r256_updates_the_name_cards_and_version_in_place_and_keeps_created_at,
        r250_lists_a_profile_s_decks_oldest_first_and_only_its_own,
        r250_refuses_a_create_past_the_cap_and_still_updates_at_the_cap,
        r256_refuses_to_overwrite_another_profile_s_deck_whatever_the_id,
        r252_removes_a_deck_and_empties_every_trio_slot_that_named_it,
        decks_get_many_returns_each_known_deck_whatever_its_owner_and_skips_the_rest,
    );
}

mod trios {
    use super::*;

    async fn three_decks(harness: &StoreHarness, profile_id: &str) -> [String; 3] {
        let decks = [
            saved_deck(harness, profile_id, json!({})),
            saved_deck(harness, profile_id, json!({})),
            saved_deck(harness, profile_id, json!({})),
        ];
        for deck in &decks {
            q!(harness, decks_upsert(deck, 10));
        }
        [decks[0].id.clone(), decks[1].id.clone(), decks[2].id.clone()]
    }

    async fn r252_creates_a_trio_with_empty_slots_and_reads_it_back(harness: &StoreHarness) {
        let profile = active_profile(harness, None).await;
        let trio = saved_trio(harness, &profile.id, json!([null, null, null]), json!({}));
        assert_eq!(lit(&q!(harness, trios_upsert(&trio, 5))), "created");
        assert_eq!(q!(harness, trios_get(&trio.id)), Some(trio.clone()));
        assert_eq!(q!(harness, trios_list(&profile.id)), vec![trio]);
    }

    async fn r252_updates_slots_and_name_in_place(harness: &StoreHarness) {
        let profile = active_profile(harness, None).await;
        let ids = three_decks(harness, &profile.id).await;
        let trio = saved_trio(harness, &profile.id, json!([ids[0], null, null]), json!({}));
        q!(harness, trios_upsert(&trio, 5));
        let updated_at = must(j(&trio)["updatedAt"].as_i64(), "updatedAt");
        let edited: SavedTrio =
            from(spread(j(&trio), json!({ "name": "Full", "deckIds": ids, "updatedAt": updated_at + 1 })));
        assert_eq!(lit(&q!(harness, trios_upsert(&edited, 5))), "updated");
        assert_eq!(q!(harness, trios_get(&trio.id)), Some(edited));
    }

    async fn r252_refuses_a_slot_naming_a_deck_that_is_not_this_profile_s(harness: &StoreHarness) {
        let [a, b] = active_profiles(harness).await;
        let [theirs, _, _] = three_decks(harness, &b.id).await;
        let borrowed = saved_trio(harness, &a.id, json!([theirs, null, null]), json!({}));
        assert_eq!(lit(&q!(harness, trios_upsert(&borrowed, 5))), "unknown_deck");
        let invented = saved_trio(harness, &a.id, json!([id(), null, null]), json!({}));
        assert_eq!(lit(&q!(harness, trios_upsert(&invented, 5))), "unknown_deck");
        assert!(q!(harness, trios_list(&a.id)).is_empty());
    }

    async fn r252_refuses_one_deck_in_two_slots(harness: &StoreHarness) {
        let profile = active_profile(harness, None).await;
        let [x, _, _] = three_decks(harness, &profile.id).await;
        let twice = saved_trio(harness, &profile.id, json!([x, x, null]), json!({}));
        assert!(call!(harness, trios_upsert(&twice, 5)).is_err());
        assert!(q!(harness, trios_list(&profile.id)).is_empty());
    }

    async fn r252_refuses_a_create_past_the_cap_and_another_profile_s_trio(harness: &StoreHarness) {
        let [owner, other] = active_profiles(harness).await;
        let trio = saved_trio(harness, &owner.id, json!([null, null, null]), json!({}));
        assert_eq!(lit(&q!(harness, trios_upsert(&trio, 1))), "created");
        let second = saved_trio(harness, &owner.id, json!([null, null, null]), json!({}));
        assert_eq!(lit(&q!(harness, trios_upsert(&second, 1))), "limit");
        let theirs: SavedTrio = from(spread(j(&trio), json!({ "profileId": other.id })));
        assert_eq!(lit(&q!(harness, trios_upsert(&theirs, 5))), "not_owner");
        assert!(!q!(harness, trios_remove(&other.id, &trio.id)));
        assert!(q!(harness, trios_remove(&owner.id, &trio.id)));
        assert!(q!(harness, trios_get(&trio.id)).is_none());
    }

    both_stores!(
        r252_creates_a_trio_with_empty_slots_and_reads_it_back,
        r252_updates_slots_and_name_in_place,
        r252_refuses_a_slot_naming_a_deck_that_is_not_this_profile_s,
        r252_refuses_one_deck_in_two_slots,
        r252_refuses_a_create_past_the_cap_and_another_profile_s_trio,
    );
}

// A deck's earlier versions (R2100000; migration 0066)

mod deck_versions {
    use super::*;

    const WINDOW: Option<i64> = Some(DECK_VERSION_DEBOUNCE_MS);
    const KEPT: i64 = DECK_VERSIONS_KEPT as i64;

    /// As the handler builds it; `over` replaces any field.
    fn deck_version(deck: &SavedDeck, over: Value) -> DeckVersion {
        from(spread(
            json!({
                "id": id(),
                "deckId": deck.id,
                "profileId": deck.profile_id,
                "name": deck.name,
                "cards": deck.cards,
                "savedAt": deck.updated_at,
            }),
            over,
        ))
    }

    async fn saved(harness: &StoreHarness, profile_id: &str) -> SavedDeck {
        let deck = saved_deck(harness, profile_id, json!({}));
        q!(harness, decks_upsert(&deck, 10));
        deck
    }

    async fn r2100000_keeps_a_version_per_save_and_lists_them_newest_first(harness: &StoreHarness) {
        let [profile, other] = active_profiles(harness).await;
        let deck = saved(harness, &profile.id).await;
        let first = deck_version(&deck, json!({}));
        assert_eq!(lit(&q!(harness, deck_versions_keep(&first, WINDOW, KEPT))), "added");
        let second = deck_version(
            &deck,
            json!({ "cards": deck_of(harness, 1)[..5].to_vec(), "savedAt": deck.updated_at + DECK_VERSION_DEBOUNCE_MS }),
        );
        assert_eq!(lit(&q!(harness, deck_versions_keep(&second, WINDOW, KEPT))), "added");
        assert_eq!(q!(harness, deck_versions_list(&profile.id, &deck.id)), vec![second, first]);
        assert!(q!(harness, deck_versions_list(&other.id, &deck.id)).is_empty());
    }

    async fn r2100000_a_save_within_the_debounce_replaces_the_newest(harness: &StoreHarness) {
        let profile = active_profile(harness, None).await;
        let deck = saved(harness, &profile.id).await;
        let first = deck_version(&deck, json!({}));
        q!(harness, deck_versions_keep(&first, WINDOW, KEPT));
        let edited_at = deck.updated_at + DECK_VERSION_DEBOUNCE_MS - 1;
        let edit = deck_version(
            &deck,
            json!({ "name": "Aggro II", "cards": deck_of(harness, 1)[..3].to_vec(), "savedAt": edited_at }),
        );
        assert_eq!(lit(&q!(harness, deck_versions_keep(&edit, WINDOW, KEPT))), "merged");
        let merged: DeckVersion = from(spread(j(&edit), json!({ "id": first.id })));
        assert_eq!(q!(harness, deck_versions_list(&profile.id, &deck.id)), vec![merged.clone()]);

        let same =
            deck_version(&deck, json!({ "name": "Aggro II", "cards": edit.cards, "savedAt": edited_at * 2 }));
        assert_eq!(lit(&q!(harness, deck_versions_keep(&same, WINDOW, KEPT))), "unchanged");
        assert_eq!(q!(harness, deck_versions_list(&profile.id, &deck.id)), vec![merged.clone()]);

        let restored = deck_version(&deck, json!({ "savedAt": edited_at + 1 }));
        assert_eq!(lit(&q!(harness, deck_versions_keep(&restored, None, KEPT))), "added");
        assert_eq!(
            q!(harness, deck_versions_list(&profile.id, &deck.id)),
            vec![restored.clone(), merged.clone()]
        );

        let again = deck_version(&deck, json!({ "savedAt": edited_at + 2 }));
        assert_eq!(lit(&q!(harness, deck_versions_keep(&again, None, KEPT))), "unchanged");
        assert_eq!(q!(harness, deck_versions_list(&profile.id, &deck.id)), vec![restored, merged]);
    }

    async fn r2100000_drops_the_oldest_past_the_cap(harness: &StoreHarness) {
        let profile = active_profile(harness, None).await;
        let deck = saved(harness, &profile.id).await;
        let versions: Vec<DeckVersion> = (0..4_i64)
            .map(|n| {
                deck_version(
                    &deck,
                    json!({
                        "cards": deck_of(harness, 0)[..usize::try_from(n + 1).expect("a count")].to_vec(),
                        "savedAt": deck.updated_at + n * DECK_VERSION_DEBOUNCE_MS,
                    }),
                )
            })
            .collect();
        for version in &versions {
            assert_eq!(lit(&q!(harness, deck_versions_keep(version, WINDOW, 3))), "added");
        }
        assert_eq!(
            q!(harness, deck_versions_list(&profile.id, &deck.id)),
            vec![versions[3].clone(), versions[2].clone(), versions[1].clone()]
        );
    }

    async fn r2100000_keeps_nothing_for_a_deck_that_is_not_the_profile_s(harness: &StoreHarness) {
        let [owner, other] = active_profiles(harness).await;
        let deck = saved(harness, &owner.id).await;
        let borrowed = deck_version(&deck, json!({ "profileId": other.id }));
        assert_eq!(lit(&q!(harness, deck_versions_keep(&borrowed, WINDOW, KEPT))), "missing");
        let unsaved = deck_version(&deck, json!({ "deckId": id() }));
        assert_eq!(lit(&q!(harness, deck_versions_keep(&unsaved, WINDOW, KEPT))), "missing");
        assert!(q!(harness, deck_versions_list(&owner.id, &deck.id)).is_empty());
        assert!(q!(harness, deck_versions_list(&other.id, &deck.id)).is_empty());
    }

    async fn r2100000_deleting_a_deck_or_its_account_deletes_its_versions(harness: &StoreHarness) {
        let [gone, other] = active_profiles(harness).await;
        let dropped = saved(harness, &gone.id).await;
        let kept = saved(harness, &gone.id).await;
        let theirs = saved(harness, &other.id).await;
        for deck in [&dropped, &kept, &theirs] {
            q!(harness, deck_versions_keep(&deck_version(deck, json!({})), WINDOW, KEPT));
        }

        assert!(q!(harness, decks_remove(&gone.id, &dropped.id)));
        assert!(q!(harness, deck_versions_list(&gone.id, &dropped.id)).is_empty());
        assert_eq!(q!(harness, deck_versions_list(&gone.id, &kept.id)).len(), 1);

        assert!(q!(harness, profiles_remove(&gone.id)));
        assert!(q!(harness, deck_versions_list(&gone.id, &kept.id)).is_empty());
        assert_eq!(q!(harness, deck_versions_list(&other.id, &theirs.id)).len(), 1);
    }

    both_stores!(
        r2100000_keeps_a_version_per_save_and_lists_them_newest_first,
        r2100000_a_save_within_the_debounce_replaces_the_newest,
        r2100000_drops_the_oldest_past_the_cap,
        r2100000_keeps_nothing_for_a_deck_that_is_not_the_profile_s,
        r2100000_deleting_a_deck_or_its_account_deletes_its_versions,
    );
}

// Tutorial progress on the account (SPEC §9.10, R320)

mod tutorial {
    use super::*;

    fn instant(harness: &StoreHarness, offset: i64) -> i64 {
        harness.now() + offset
    }

    fn merged(outcome: Value) -> TutorialProgressRow {
        if outcome["kind"] != "merged" {
            panic!("expected merged, got {}", outcome["kind"]);
        }
        from(outcome["progress"].clone())
    }

    async fn merge(harness: &StoreHarness, input: Value, max_lessons: usize) -> Value {
        let input: TutorialMergeInput = from(input);
        j(&q!(harness, tutorial_merge(&input, max_lessons as i64)))
    }

    async fn r320_holds_no_row_before_the_first_write_and_the_first_write_makes_one(harness: &StoreHarness) {
        let profile = active_profile(harness, None).await;
        assert!(q!(harness, tutorial_get(&profile.id)).is_none());

        let progress = merged(
            merge(
                harness,
                json!({
                    "profileId": profile.id,
                    "completed": ["spells", "basics"],
                    "hiddenChoice": null,
                    "at": instant(harness, 0),
                }),
                32,
            )
            .await,
        );
        assert_eq!(
            j(&progress),
            json!({ "profileId": profile.id, "completed": ["basics", "spells"], "hiddenChoice": null })
        );
        assert_eq!(q!(harness, tutorial_get(&profile.id)), Some(progress));
    }

    async fn r320_unions_the_lessons_a_write_never_removes_one_and_the_same_write_twice_changes_nothing(
        harness: &StoreHarness,
    ) {
        let profile = active_profile(harness, None).await;
        let write = |completed: Value| {
            merge(
                harness,
                json!({ "profileId": profile.id, "completed": completed, "hiddenChoice": null, "at": instant(harness, 0) }),
                32,
            )
        };
        let completed = |row: TutorialProgressRow| j(&row)["completed"].clone();

        merged(write(json!(["basics", "spells"])).await);
        assert_eq!(completed(merged(write(json!(["basics"])).await)), json!(["basics", "spells"]));
        assert_eq!(completed(merged(write(json!([])).await)), json!(["basics", "spells"]));
        assert_eq!(completed(merged(write(json!(["traps"])).await)), json!(["basics", "spells", "traps"]));
        assert_eq!(
            completed(merged(write(json!(["traps", "traps"])).await)),
            json!(["basics", "spells", "traps"])
        );
        assert_eq!(
            completed(merged(write(json!(["lesson-from-a-newer-client"])).await)),
            json!(["basics", "lesson-from-a-newer-client", "spells", "traps"])
        );
        let row = j(&must(q!(harness, tutorial_get(&profile.id)), "the row"));
        assert_eq!(row["completed"].as_array().map(Vec::len), Some(4));
    }

    async fn r320_keeps_the_newest_hide_show_choice_an_older_one_never_replaces_it_and_a_tie_keeps_the_stored(
        harness: &StoreHarness,
    ) {
        let profile = active_profile(harness, None).await;
        let t0 = instant(harness, 0);
        let choose = |hidden: bool, at: i64| {
            merge(
                harness,
                json!({ "profileId": profile.id, "completed": [], "hiddenChoice": { "hidden": hidden, "at": at }, "at": t0 }),
                32,
            )
        };
        let choice = |row: TutorialProgressRow| j(&row)["hiddenChoice"].clone();

        assert_eq!(choice(merged(choose(true, t0).await)), json!({ "hidden": true, "at": t0 }));
        assert_eq!(
            choice(merged(choose(false, t0 + 5_000).await)),
            json!({ "hidden": false, "at": t0 + 5_000 })
        );
        assert_eq!(
            choice(merged(choose(true, t0 + 1_000).await)),
            json!({ "hidden": false, "at": t0 + 5_000 })
        );
        assert_eq!(
            choice(merged(choose(true, t0 + 5_000).await)),
            json!({ "hidden": false, "at": t0 + 5_000 })
        );
        let lessons_only = merged(
            merge(
                harness,
                json!({ "profileId": profile.id, "completed": ["basics"], "hiddenChoice": null, "at": t0 + 9_000 }),
                32,
            )
            .await,
        );
        assert_eq!(
            j(&lessons_only),
            json!({
                "profileId": profile.id,
                "completed": ["basics"],
                "hiddenChoice": { "hidden": false, "at": t0 + 5_000 },
            })
        );
    }

    async fn r320_refuses_a_union_past_the_cap_and_writes_nothing_and_keeps_each_profile_s_row_apart(
        harness: &StoreHarness,
    ) {
        let [owner, other] = active_profiles(harness).await;
        let write = |profile_id: String, completed: Value| {
            merge(
                harness,
                json!({ "profileId": profile_id, "completed": completed, "hiddenChoice": null, "at": instant(harness, 0) }),
                3,
            )
        };
        let completed_of =
            |row: Option<TutorialProgressRow>| j(&must(row, "the owner's row"))["completed"].clone();

        merged(write(owner.id.clone(), json!(["basics", "spells"])).await);
        assert_eq!(write(owner.id.clone(), json!(["traps", "advanced"])).await, json!({ "kind": "limit" }));
        assert_eq!(completed_of(q!(harness, tutorial_get(&owner.id))), json!(["basics", "spells"]));
        assert_eq!(
            j(&merged(write(owner.id.clone(), json!(["traps"])).await))["completed"],
            json!(["basics", "spells", "traps"])
        );

        assert!(q!(harness, tutorial_get(&other.id)).is_none());
        assert_eq!(
            j(&merged(write(other.id.clone(), json!(["advanced"])).await))["completed"],
            json!(["advanced"])
        );
        assert_eq!(completed_of(q!(harness, tutorial_get(&owner.id))), json!(["basics", "spells", "traps"]));
    }

    both_stores!(
        r320_holds_no_row_before_the_first_write_and_the_first_write_makes_one,
        r320_unions_the_lessons_a_write_never_removes_one_and_the_same_write_twice_changes_nothing,
        r320_keeps_the_newest_hide_show_choice_an_older_one_never_replaces_it_and_a_tie_keeps_the_stored,
        r320_refuses_a_union_past_the_cap_and_writes_nothing_and_keeps_each_profile_s_row_apart,
    );
}

mod player_settings {
    use super::*;

    fn instant(harness: &StoreHarness, offset: i64) -> i64 {
        harness.now() + offset
    }

    fn limits() -> Value {
        json!({ "maxGroups": 8, "maxBytes": 4096 })
    }

    fn merged(outcome: Value) -> PlayerSettingsRow {
        if outcome["kind"] != "merged" {
            panic!("expected merged, got {}", outcome["kind"]);
        }
        from(outcome["settings"].clone())
    }

    async fn write(harness: &StoreHarness, profile_id: &str, groups: Value, limits: Value) -> Value {
        let input: PlayerSettingsMergeInput =
            from(json!({ "profileId": profile_id, "groups": groups, "at": instant(harness, 0) }));
        let limits: PlayerSettingsLimits = from(limits);
        j(&q!(harness, player_settings_merge(&input, &limits)))
    }

    fn group_of(row: &PlayerSettingsRow, group: &str) -> Value {
        j(row)["groups"][group].clone()
    }

    fn group_ids(row: &PlayerSettingsRow) -> Vec<String> {
        must(j(row)["groups"].as_object().map(|groups| groups.keys().cloned().collect()), "the groups")
    }

    async fn r633_holds_no_row_before_the_first_write_and_the_first_write_makes_one(harness: &StoreHarness) {
        let profile = active_profile(harness, None).await;
        assert!(q!(harness, player_settings_get(&profile.id)).is_none());

        let row = merged(
            write(
                harness,
                &profile.id,
                json!({
                    "audio": { "at": 1_000, "values": { "master": 0.5, "muted": false, "station": "tavern" } },
                    "gameplay": { "at": 1_000, "values": { "dragToPlay": true } },
                }),
                limits(),
            )
            .await,
        );
        assert_eq!(
            j(&row),
            json!({
                "profileId": profile.id,
                "groups": {
                    "audio": { "at": 1_000, "values": { "master": 0.5, "muted": false, "station": "tavern" } },
                    "gameplay": { "at": 1_000, "values": { "dragToPlay": true } },
                },
            })
        );
        assert_eq!(q!(harness, player_settings_get(&profile.id)), Some(row));
    }

    async fn r4403000_a_locked_read_answers_what_the_merge_just_left(harness: &StoreHarness) {
        let profile = active_profile(harness, None).await;
        assert!(q!(harness, player_settings_get_for_update(&profile.id)).is_none());

        let row = merged(
            write(
                harness,
                &profile.id,
                json!({ "audio": { "at": 1_000, "values": { "master": 0.5 } } }),
                limits(),
            )
            .await,
        );
        let locked = must(q!(harness, player_settings_get_for_update(&profile.id)), "the locked row");
        assert_eq!(locked, row);
        assert_eq!(q!(harness, player_settings_get(&profile.id)), Some(row));
    }

    async fn r10043000_favorites_round_trip_and_a_settings_merge_keeps_them(harness: &StoreHarness) {
        let profile = active_profile(harness, None).await;
        let ids = |list: &[&str]| list.iter().map(|id| (*id).to_string()).collect::<Vec<_>>();
        let (tables, heroes) = (ids(&["table-wood", "table-felt"]), ids(&["portrait-gary"]));
        // The first write makes the row, with no group in it.
        q!(harness, player_settings_set_favorites(&profile.id, "table", &tables, instant(harness, 0)));
        let row = must(q!(harness, player_settings_get(&profile.id)), "the row");
        assert!(row.groups.is_empty());
        assert_eq!(row.favorites, [("table".to_string(), tables.clone())].into());

        let audio = json!({ "audio": { "at": 1_000, "values": { "master": 0.5 } } });
        let row = merged(write(harness, &profile.id, audio, limits()).await);
        assert_eq!(row.favorites["table"], tables, "a settings save keeps them");

        // One kind's write replaces that kind's list and leaves the rest of the row.
        q!(harness, player_settings_set_favorites(&profile.id, "portrait", &heroes, instant(harness, 1)));
        q!(harness, player_settings_set_favorites(&profile.id, "table", &[], instant(harness, 2)));
        let row = must(q!(harness, player_settings_get(&profile.id)), "the row");
        assert_eq!(group_ids(&row), ["audio"]);
        assert_eq!(
            row.favorites,
            [("portrait".to_string(), heroes), ("table".to_string(), Vec::new())].into()
        );
        assert_eq!(q!(harness, player_settings_get_for_update(&profile.id)), Some(row));
    }

    async fn r634_a_strictly_later_group_replaces_the_stored_one_whole_an_older_or_tied_one_changes_nothing(
        harness: &StoreHarness,
    ) {
        let profile = active_profile(harness, None).await;
        merged(
            write(
                harness,
                &profile.id,
                json!({ "audio": { "at": 2_000, "values": { "master": 0.5, "muted": true } } }),
                limits(),
            )
            .await,
        );

        let later = merged(
            write(
                harness,
                &profile.id,
                json!({ "audio": { "at": 3_000, "values": { "master": 0.9 } } }),
                limits(),
            )
            .await,
        );
        assert_eq!(group_of(&later, "audio"), json!({ "at": 3_000, "values": { "master": 0.9 } }));
        let older = merged(
            write(
                harness,
                &profile.id,
                json!({ "audio": { "at": 2_500, "values": { "master": 0.1 } } }),
                limits(),
            )
            .await,
        );
        assert_eq!(group_of(&older, "audio"), json!({ "at": 3_000, "values": { "master": 0.9 } }));
        let tied = merged(
            write(
                harness,
                &profile.id,
                json!({ "audio": { "at": 3_000, "values": { "master": 0.2 } } }),
                limits(),
            )
            .await,
        );
        assert_eq!(group_of(&tied, "audio"), json!({ "at": 3_000, "values": { "master": 0.9 } }));
        let zero = merged(
            write(harness, &profile.id, json!({ "fx": { "at": 0, "values": { "speed": 1 } } }), limits())
                .await,
        );
        assert_eq!(group_of(&zero, "fx"), json!({ "at": 0, "values": { "speed": 1 } }));
    }

    async fn r634_a_group_a_write_does_not_name_stays_and_one_write_can_win_one_group_and_lose_another(
        harness: &StoreHarness,
    ) {
        let profile = active_profile(harness, None).await;
        merged(
            write(
                harness,
                &profile.id,
                json!({
                    "gameplay": { "at": 5_000, "values": { "dragToPlay": false } },
                    "audio": { "at": 1_000, "values": { "master": 0.4 } },
                }),
                limits(),
            )
            .await,
        );

        let row = merged(
            write(
                harness,
                &profile.id,
                json!({
                    "audio": { "at": 2_000, "values": { "master": 0.7 } },
                    "gameplay": { "at": 4_000, "values": { "dragToPlay": true } },
                    "cards": { "at": 1, "values": { "animatedFoil": false } },
                }),
                limits(),
            )
            .await,
        );
        assert_eq!(
            j(&row)["groups"],
            json!({
                "gameplay": { "at": 5_000, "values": { "dragToPlay": false } },
                "audio": { "at": 2_000, "values": { "master": 0.7 } },
                "cards": { "at": 1, "values": { "animatedFoil": false } },
            })
        );
        assert_eq!(merged(write(harness, &profile.id, json!({}), limits()).await), row);
    }

    async fn r633_refuses_a_result_past_either_cap_and_writes_nothing_and_keeps_each_profile_s_row_apart(
        harness: &StoreHarness,
    ) {
        let [owner, other] = active_profiles(harness).await;
        let small = json!({ "maxGroups": 2, "maxBytes": 4096 });

        merged(
            write(
                harness,
                &owner.id,
                json!({ "a": { "at": 1, "values": { "x": true } }, "b": { "at": 1, "values": { "x": true } } }),
                small.clone(),
            )
            .await,
        );
        assert_eq!(
            write(harness, &owner.id, json!({ "c": { "at": 9, "values": { "x": true } } }), small.clone())
                .await,
            json!({ "kind": "limit" })
        );
        let owners = must(q!(harness, player_settings_get(&owner.id)), "the owner's row");
        assert_eq!(group_ids(&owners), ["a", "b"]);
        let replaced = merged(
            write(harness, &owner.id, json!({ "a": { "at": 9, "values": { "x": false } } }), small).await,
        );
        assert_eq!(group_of(&replaced, "a"), json!({ "at": 9, "values": { "x": false } }));

        let text = "x".repeat(40);
        let wide: serde_json::Map<String, Value> =
            (0..12).map(|at| (format!("key{at}"), json!(text))).collect();
        assert_eq!(
            write(
                harness,
                &other.id,
                json!({ "big": { "at": 1, "values": wide } }),
                json!({ "maxGroups": 8, "maxBytes": 300 })
            )
            .await,
            json!({ "kind": "limit" })
        );
        assert!(q!(harness, player_settings_get(&other.id)).is_none());
        let big = merged(
            write(
                harness,
                &other.id,
                json!({ "big": { "at": 1, "values": wide } }),
                json!({ "maxGroups": 8, "maxBytes": 4096 }),
            )
            .await,
        );
        assert_eq!(group_of(&big, "big"), json!({ "at": 1, "values": wide }));
        let owners = must(q!(harness, player_settings_get(&owner.id)), "the owner's row");
        assert_eq!(group_ids(&owners), ["a", "b"]);
    }

    both_stores!(
        r633_holds_no_row_before_the_first_write_and_the_first_write_makes_one,
        r4403000_a_locked_read_answers_what_the_merge_just_left,
        r10043000_favorites_round_trip_and_a_settings_merge_keeps_them,
        r634_a_strictly_later_group_replaces_the_stored_one_whole_an_older_or_tied_one_changes_nothing,
        r634_a_group_a_write_does_not_name_stays_and_one_write_can_win_one_group_and_lose_another,
        r633_refuses_a_result_past_either_cap_and_writes_nothing_and_keeps_each_profile_s_row_apart,
    );
}

// The Best-of-3 series (SPEC §9.5, R259–R263)

mod last_boards {
    use super::*;

    fn board() -> Vec<LastBoardEntry> {
        from(json!([
            { "defId": "core-012", "radiant": false },
            { "defId": "t-1:core-012+core-025", "radiant": true },
        ]))
    }

    async fn r565_holds_no_board_before_a_profile_s_first_finished_game_then_the_one_written(
        harness: &StoreHarness,
    ) {
        let profile = active_profile(harness, None).await;
        assert!(q!(harness, last_boards_get(&profile.id, board_kind("server"))).is_none());
        q!(harness, last_boards_put(&profile.id, board_kind("server"), &board(), harness.now()));
        assert_eq!(q!(harness, last_boards_get(&profile.id, board_kind("server"))), Some(board()));
    }

    async fn r565_a_later_game_s_board_replaces_it_and_each_kind_is_its_own(harness: &StoreHarness) {
        let profile = active_profile(harness, None).await;
        q!(harness, last_boards_put(&profile.id, board_kind("server"), &board(), harness.now()));
        q!(harness, last_boards_put(&profile.id, board_kind("server"), &[], harness.now()));
        assert_eq!(q!(harness, last_boards_get(&profile.id, board_kind("server"))), Some(Vec::new()));
        q!(harness, last_boards_put(&profile.id, board_kind("practice"), &board(), harness.now()));
        assert_eq!(q!(harness, last_boards_get(&profile.id, board_kind("server"))), Some(Vec::new()));
        assert_eq!(q!(harness, last_boards_get(&profile.id, board_kind("practice"))), Some(board()));
        let other = active_profile(harness, None).await;
        assert!(q!(harness, last_boards_get(&other.id, board_kind("practice"))).is_none());
    }

    async fn r565_goes_with_the_profile(harness: &StoreHarness) {
        let profile = active_profile(harness, None).await;
        q!(harness, last_boards_put(&profile.id, board_kind("server"), &board(), harness.now()));
        assert!(q!(harness, profiles_remove(&profile.id)));
        assert!(q!(harness, last_boards_get(&profile.id, board_kind("server"))).is_none());
    }

    async fn r417_a_match_row_keeps_the_boards_it_started_with(harness: &StoreHarness) {
        let [p1, p2] = active_profiles(harness).await;
        let row: MatchRow = from(spread(
            j(&match_row(&id(), &p1.id, &p2.id, harness, harness.now())),
            json!({ "lastBoards": [j(&board()), []] }),
        ));
        q!(harness, matches_create(&row));
        assert_eq!(q!(harness, matches_get(&row.id)), Some(row.clone()));
        let live = q!(harness, matches_live());
        let found = must(live.iter().find(|candidate| candidate.id == row.id), "the live match");
        assert_eq!(j(found)["lastBoards"], json!([j(&board()), []]));
    }

    async fn r678_samples_other_profiles_non_empty_server_boards_never_an_excluded_one(
        harness: &StoreHarness,
    ) {
        let [a, b, c, d, e, f] = active_profiles(harness).await;
        let board_c: Vec<LastBoardEntry> = from(json!([{ "defId": "core-025", "radiant": false }]));
        let board_f: Vec<LastBoardEntry> = from(json!([{ "defId": "core-012", "radiant": true }]));
        q!(harness, last_boards_put(&a.id, board_kind("server"), &board(), harness.now()));
        q!(harness, last_boards_put(&b.id, board_kind("server"), &board(), harness.now()));
        q!(harness, last_boards_put(&c.id, board_kind("server"), &board_c, harness.now()));
        q!(harness, last_boards_put(&d.id, board_kind("server"), &[], harness.now()));
        q!(harness, last_boards_put(&e.id, board_kind("practice"), &board(), harness.now()));
        q!(harness, last_boards_put(&f.id, board_kind("server"), &board_f, harness.now()));

        let excluded = [a.id.clone(), b.id.clone()];
        // #4712: Postgres draws from a random key and tops up from the lowest id; each board once.
        const DRAWS: usize = 16;
        for _ in 0..DRAWS {
            let two = q!(harness, last_boards_sample_others(&excluded, 2));
            assert_eq!(two.len(), 2);
            assert!(two.contains(&board_c) && two.contains(&board_f));
        }
        assert_eq!(q!(harness, last_boards_sample_others(&excluded, 5)).len(), 2);
        assert_eq!(q!(harness, last_boards_sample_others(&excluded, 1)).len(), 1);
        let all_four = [a.id.clone(), b.id.clone(), c.id.clone(), f.id.clone()];
        assert!(q!(harness, last_boards_sample_others(&all_four, 2)).is_empty());
        assert!(q!(harness, last_boards_sample_others(&excluded, 0)).is_empty());
    }

    async fn r678_a_match_row_keeps_the_glitch_boards_it_started_with(harness: &StoreHarness) {
        let [p1, p2] = active_profiles(harness).await;
        let row: MatchRow = from(spread(
            j(&match_row(&id(), &p1.id, &p2.id, harness, harness.now())),
            json!({ "glitchBoards": [j(&board()), []] }),
        ));
        q!(harness, matches_create(&row));
        assert_eq!(q!(harness, matches_get(&row.id)), Some(row.clone()));
        let live = q!(harness, matches_live());
        let found = must(live.iter().find(|candidate| candidate.id == row.id), "the live match");
        assert_eq!(j(found)["glitchBoards"], json!([j(&board()), []]));
        let plain = match_row(&id(), &p1.id, &p2.id, harness, harness.now());
        q!(harness, matches_create(&plain));
        assert!(absent(&j(&must(q!(harness, matches_get(&plain.id)), "the plain match")), "glitchBoards"));
    }

    both_stores!(
        r565_holds_no_board_before_a_profile_s_first_finished_game_then_the_one_written,
        r565_a_later_game_s_board_replaces_it_and_each_kind_is_its_own,
        r565_goes_with_the_profile,
        r417_a_match_row_keeps_the_boards_it_started_with,
        r678_samples_other_profiles_non_empty_server_boards_never_an_excluded_one,
        r678_a_match_row_keeps_the_glitch_boards_it_started_with,
    );
}

mod win_rate_snapshot {
    use super::*;

    async fn r3049000_a_match_row_keeps_its_win_rate_snapshot(harness: &StoreHarness) {
        let [p1, p2] = active_profiles(harness).await;
        let snapshot = json!({
            "patch": "v-r3049000",
            "source": "live",
            "cards": [
                { "id": "core-001", "wins": 25, "games": 32 },
                { "id": "core-008", "wins": 300, "games": 450 },
            ],
        });
        let row: MatchRow = from(spread(
            j(&match_row(&id(), &p1.id, &p2.id, harness, harness.now())),
            json!({ "winRates": snapshot }),
        ));
        q!(harness, matches_create(&row));
        assert_eq!(q!(harness, matches_get(&row.id)), Some(row.clone()));
        let live = q!(harness, matches_live());
        let found = must(live.iter().find(|candidate| candidate.id == row.id), "the live match");
        assert_eq!(j(found)["winRates"], snapshot);
        let plain = match_row(&id(), &p1.id, &p2.id, harness, harness.now());
        q!(harness, matches_create(&plain));
        assert!(absent(&j(&must(q!(harness, matches_get(&plain.id)), "the plain match")), "winRates"));
    }

    both_stores!(r3049000_a_match_row_keeps_its_win_rate_snapshot);
}

mod player_stats {
    use super::*;

    /// A `Record<string, unknown>` bag (SURFACE §4.3).
    fn bag(value: Value) -> IndexMap<String, Value> {
        from(value)
    }

    fn list_options(value: Value) -> PlayerStatsListOptions {
        from(value)
    }

    async fn r654_holds_no_row_before_the_first_write_and_put_creates_or_updates_a_row(
        harness: &StoreHarness,
    ) {
        let profile = active_profile(harness, None).await;
        assert!(q!(harness, player_stats_get(&profile.id)).is_none());

        let now = harness.now();
        let initial_stats = json!({
            "games": 10,
            "wins": 6,
            "losses": 4,
            "draws": 0,
            "cards": {
                "core:c01": { "played": 8, "defeated": 2, "destroyed": 1 },
            },
        });

        q!(harness, player_stats_put(&profile.id, &bag(initial_stats.clone()), false, now));
        let stored = q!(harness, player_stats_get(&profile.id));
        assert_eq!(
            j(&must(stored, "the stats row")),
            json!({ "profileId": profile.id, "stats": initial_stats, "isPrivate": false, "updatedAt": now })
        );

        let updated_stats = spread(initial_stats, json!({ "games": 11, "wins": 7 }));
        q!(harness, player_stats_put(&profile.id, &bag(updated_stats.clone()), true, now + 1000));
        let updated = q!(harness, player_stats_get(&profile.id));
        assert_eq!(
            j(&must(updated, "the stats row")),
            json!({ "profileId": profile.id, "stats": updated_stats, "isPrivate": true, "updatedAt": now + 1000 })
        );
    }

    async fn r654_list_public_excludes_private_players_respects_search_and_sorts_by_games_descending(
        harness: &StoreHarness,
    ) {
        let [p1, p2, p3] = active_profiles(harness).await;

        // R1436: joined from `profiles`.
        let now = harness.now();
        for (profile, name) in [(&p1, "Alice_Wonderland"), (&p2, "Bob_Builder"), (&p3, "Alice_Secret")] {
            let claim = UsernameClaim {
                profile_id: profile.id.clone(),
                base: name.to_string(),
                key: username_key(name),
                expected_tag: None,
                at: now,
                cooldown_ms: USERNAME_CHANGE_COOLDOWN_MS,
            };
            q!(harness, profiles_claim_username(&claim));
        }

        let stats_1 = bag(json!({
            "games": 50,
            "wins": 30,
            "losses": 20,
            "draws": 0,
            "cards": {
                "c-strike": { "played": 25, "defeated": 5, "destroyed": 2 },
                "c-shield": { "played": 15, "defeated": 1, "destroyed": 0 },
                "c-nemesis": { "playedAgainst": 10 },
            },
        }));
        q!(harness, player_stats_put(&p1.id, &stats_1, false, now));

        let stats_2 = bag(json!({ "games": 100, "wins": 60, "losses": 40, "draws": 0 }));
        q!(harness, player_stats_put(&p2.id, &stats_2, false, now + 500));

        let stats_3 = bag(json!({ "games": 200, "wins": 150, "losses": 50, "draws": 0 }));
        q!(harness, player_stats_put(&p3.id, &stats_3, true, now + 1000));

        let profile_ids =
            |rows: &[Value]| -> Vec<Value> { rows.iter().map(|row| row["profileId"].clone()).collect() };

        let public_all: Vec<Value> =
            q!(harness, player_stats_list_public(&list_options(json!({ "limit": 10, "offset": 0 }))))
                .iter()
                .map(j)
                .collect();
        assert_eq!(profile_ids(&public_all), vec![json!(p2.id), json!(p1.id)]);
        assert_eq!(public_all[0]["username"], "Bob_Builder");
        assert_eq!(public_all[1]["username"], "Alice_Wonderland");
        assert_eq!(
            public_all[1]["favouriteCards"],
            json!([{ "id": "c-strike", "count": 25 }, { "id": "c-shield", "count": 15 }])
        );
        assert_eq!(
            public_all[1]["funStats"],
            json!({ "nemesisCardId": "c-nemesis", "totalDestroyed": 2, "totalDefeated": 6 })
        );

        let search_alice: Vec<Value> = q!(
            harness,
            player_stats_list_public(&list_options(json!({ "search": "Alice", "limit": 10, "offset": 0 })))
        )
        .iter()
        .map(j)
        .collect();
        assert_eq!(profile_ids(&search_alice), vec![json!(p1.id)]);
        // R1436: NFKC case fold (R1434), tag included.
        for term in ["alice_WONDERLAND", "ＢＯＢ", "bob_builder"] {
            let found: Vec<Value> = q!(
                harness,
                player_stats_list_public(&list_options(json!({ "search": term, "limit": 10, "offset": 0 })))
            )
            .iter()
            .map(j)
            .collect();
            assert_eq!(found.len(), 1, "{}: search {term}", harness.name);
        }
        let by_tag: Vec<Value> = q!(
            harness,
            player_stats_list_public(&list_options(json!({ "search": "#1", "limit": 10, "offset": 0 })))
        )
        .iter()
        .map(j)
        .collect();
        assert!(by_tag.is_empty(), "{}: no public player carries a tag", harness.name);

        let page_1: Vec<Value> =
            q!(harness, player_stats_list_public(&list_options(json!({ "limit": 1, "offset": 0 }))))
                .iter()
                .map(j)
                .collect();
        assert_eq!(profile_ids(&page_1), vec![json!(p2.id)]);
        let page_2: Vec<Value> =
            q!(harness, player_stats_list_public(&list_options(json!({ "limit": 1, "offset": 1 }))))
                .iter()
                .map(j)
                .collect();
        assert_eq!(profile_ids(&page_2), vec![json!(p1.id)]);
    }

    async fn r3911000_list_public_excludes_banned_profile_and_restores_on_unban(harness: &StoreHarness) {
        let [p1, p2] = active_profiles(harness).await;
        let now = harness.now();

        for (profile, name) in [(&p1, "Alice_Banned"), (&p2, "Bob_Active")] {
            let claim = UsernameClaim {
                profile_id: profile.id.clone(),
                base: name.to_string(),
                key: username_key(name),
                expected_tag: None,
                at: now,
                cooldown_ms: USERNAME_CHANGE_COOLDOWN_MS,
            };
            q!(harness, profiles_claim_username(&claim));
        }

        let stats_1 = bag(json!({ "games": 200, "wins": 150, "losses": 50, "draws": 0 }));
        let stats_2 = bag(json!({ "games": 100, "wins": 60, "losses": 40, "draws": 0 }));
        q!(harness, player_stats_put(&p1.id, &stats_1, false, now));
        q!(harness, player_stats_put(&p2.id, &stats_2, false, now + 500));

        let profile_ids =
            |rows: &[Value]| -> Vec<Value> { rows.iter().map(|row| row["profileId"].clone()).collect() };

        let initial: Vec<Value> =
            q!(harness, player_stats_list_public(&list_options(json!({ "limit": 10, "offset": 0 }))))
                .iter()
                .map(j)
                .collect();
        assert_eq!(profile_ids(&initial), vec![json!(p1.id), json!(p2.id)]);

        q!(harness, profiles_set_status(&p1.id, status("banned")));

        let while_banned: Vec<Value> =
            q!(harness, player_stats_list_public(&list_options(json!({ "limit": 10, "offset": 0 }))))
                .iter()
                .map(j)
                .collect();
        assert_eq!(profile_ids(&while_banned), vec![json!(p2.id)]);

        let search_banned: Vec<Value> = q!(
            harness,
            player_stats_list_public(&list_options(json!({ "search": "Alice", "limit": 10, "offset": 0 })))
        )
        .iter()
        .map(j)
        .collect();
        assert!(search_banned.is_empty(), "{}: banned profile should not appear in search", harness.name);

        let stored_p1 = q!(harness, player_stats_get(&p1.id));
        assert!(stored_p1.is_some(), "stored stats must remain intact while banned");

        q!(harness, profiles_set_status(&p1.id, status("active")));

        let after_unban: Vec<Value> =
            q!(harness, player_stats_list_public(&list_options(json!({ "limit": 10, "offset": 0 }))))
                .iter()
                .map(j)
                .collect();
        assert_eq!(profile_ids(&after_unban), vec![json!(p1.id), json!(p2.id)]);
    }

    /// #6466: Postgres matches by an escaped `like` (0112's trigram index), the fake by `contains`, so each
    /// term pins the same rows in the same order on both: no term, a common prefix and its page, a rare
    /// substring, a tagged name, one character, the wildcards `%` and `_` taken literally, a trailing
    /// `\`, and a private row and a banned account left out; and a search continued by cursor.
    async fn r1436_a_search_matches_the_same_rows_in_order_on_both_stores(harness: &StoreHarness) {
        let [max, max_tagged, maxine, zo_qa, zoxqa, quokka, private, banned] = active_profiles(harness).await;
        let now = harness.now();
        let mut tags = Vec::new();
        for (profile, name) in [
            (&max, "Max"),
            (&max_tagged, "Max"),
            (&maxine, "Maxine"),
            (&zo_qa, "Zo_Qa"),
            (&zoxqa, "Zoxqa"),
            (&quokka, "Quokkasaurus"),
            (&private, "Maxwell"),
            (&banned, "Maximal"),
        ] {
            let key = username_key(name);
            let tag = q!(harness, profiles_username_tag_for(&profile.id, &key));
            let claim = UsernameClaim {
                profile_id: profile.id.clone(),
                base: name.to_string(),
                key,
                expected_tag: tag,
                at: now,
                cooldown_ms: USERNAME_CHANGE_COOLDOWN_MS,
            };
            q!(harness, profiles_claim_username(&claim));
            tags.push(tag);
        }
        assert_eq!(tags[0], None, "{}: the first Max is bare", harness.name);
        let tag = must(tags[1], "the second Max's tag");

        // Most games first, then the latest update (the two Maxes tie on games), then the id.
        for (profile, games, private_row, at) in [
            (&max, 90, false, now),
            (&max_tagged, 90, false, now + 100),
            (&maxine, 70, false, now),
            (&zo_qa, 60, false, now),
            (&zoxqa, 50, false, now),
            (&quokka, 40, false, now),
            (&private, 200, true, now),
            (&banned, 150, false, now),
        ] {
            let stats = bag(json!({ "games": games, "wins": 0, "losses": games, "draws": 0 }));
            q!(harness, player_stats_put(&profile.id, &stats, private_row, at));
        }
        q!(harness, profiles_set_status(&banned.id, status("banned")));

        let ids = |profiles: &[&Profile]| -> Vec<String> { profiles.iter().map(|p| p.id.clone()).collect() };
        let tagged_term = format!("Max#{tag}");
        let cases: Vec<(Option<&str>, i64, i64, Vec<String>)> = vec![
            (None, 10, 0, ids(&[&max_tagged, &max, &maxine, &zo_qa, &zoxqa, &quokka])),
            (Some("   "), 10, 0, ids(&[&max_tagged, &max, &maxine, &zo_qa, &zoxqa, &quokka])),
            (Some("max"), 10, 0, ids(&[&max_tagged, &max, &maxine])),
            (Some("max"), 2, 1, ids(&[&max, &maxine])),
            (Some("kkasa"), 10, 0, ids(&[&quokka])),
            (Some(tagged_term.as_str()), 10, 0, ids(&[&max_tagged])),
            (Some("q"), 10, 0, ids(&[&zo_qa, &zoxqa, &quokka])),
            (Some("o_q"), 10, 0, ids(&[&zo_qa])),
            (Some("%"), 10, 0, Vec::new()),
            (Some("max\\"), 10, 0, Vec::new()),
            (Some("\\"), 10, 0, Vec::new()),
            (Some("wel"), 10, 0, Vec::new()),
            (Some("imal"), 10, 0, Vec::new()),
        ];
        for (search, limit, offset, expected) in cases {
            let found: Vec<String> = q!(
                harness,
                player_stats_list_public(&list_options(
                    json!({ "search": search, "limit": limit, "offset": offset })
                ))
            )
            .iter()
            .map(|row| j(row)["profileId"].as_str().expect("a profile id").to_string())
            .collect();
            assert_eq!(
                found, expected,
                "{}: search {search:?}, limit {limit}, offset {offset}",
                harness.name
            );
        }

        // R6388000: a search continues by cursor, as its offset page does: after the second Max comes
        // Maxine, then nothing; `o_q` after Zo_Qa still takes no `_` as a wildcard.
        for (search, first_page, after_it) in
            [("max", ids(&[&max_tagged, &max]), ids(&[&maxine])), ("o_q", ids(&[&zo_qa]), Vec::new())]
        {
            let first: Vec<Value> = q!(
                harness,
                player_stats_list_public(&list_options(json!({ "search": search, "limit": 2, "offset": 0 })))
            )
            .iter()
            .map(j)
            .collect();
            assert_eq!(ids_of(&first), first_page, "{}: search {search:?}, first page", harness.name);
            let edge = first.last().expect("a first page");
            let before = json!({ "games": edge["games"], "updatedAt": edge["updatedAt"], "profileId": edge["profileId"] });
            let next: Vec<Value> = q!(
                harness,
                player_stats_list_public(&list_options(
                    json!({ "search": search, "limit": 2, "offset": 0, "before": before })
                ))
            )
            .iter()
            .map(j)
            .collect();
            assert_eq!(ids_of(&next), after_it, "{}: search {search:?} after its cursor", harness.name);
        }
    }

    fn ids_of(rows: &[Value]) -> Vec<String> {
        rows.iter().map(|row| row["profileId"].as_str().expect("a profile id").to_string()).collect()
    }

    /// A public stats row, written at `at`.
    async fn put(harness: &StoreHarness, profile: &Profile, games: i64, at: i64) {
        let stats = bag(json!({ "games": games, "wins": games, "losses": 0, "draws": 0 }));
        q!(harness, player_stats_put(&profile.id, &stats, false, at));
    }

    /// One page of the listing by offset.
    async fn page_by_offset(harness: &StoreHarness, limit: i64, offset: i64) -> Vec<Value> {
        q!(harness, player_stats_list_public(&list_options(json!({ "limit": limit, "offset": offset }))))
            .iter()
            .map(j)
            .collect()
    }

    /// One page by cursor: after `after`'s last row, the first page for `None`.
    async fn page_by_cursor(harness: &StoreHarness, limit: i64, after: Option<&Value>) -> Vec<Value> {
        let before = after.map(|row| {
            json!({ "games": row["games"], "updatedAt": row["updatedAt"], "profileId": row["profileId"] })
        });
        q!(
            harness,
            player_stats_list_public(&list_options(json!({ "limit": limit, "offset": 0, "before": before })))
        )
        .iter()
        .map(j)
        .collect()
    }

    /// R6388000: the cursor continues after the last row shown, ties included; a write between reads
    /// repeats a row under offset and none under the cursor.
    async fn r6388000_paging_by_before_returns_each_public_profile_once_when_stats_move_between_reads(
        harness: &StoreHarness,
    ) {
        let [a, b, c, d, e, f] = active_profiles(harness).await;
        let now = harness.now();
        // a leads; b and c tie fully (profile id breaks it); d ties on games only; e trails.
        put(harness, &a, 9, now).await;
        put(harness, &b, 7, now).await;
        put(harness, &c, 7, now).await;
        put(harness, &d, 7, now - 1).await;
        put(harness, &e, 3, now).await;
        let (tie_first, tie_second) = if b.id < c.id { (&b, &c) } else { (&c, &b) };
        let expected =
            vec![a.id.clone(), tie_first.id.clone(), tie_second.id.clone(), d.id.clone(), e.id.clone()];

        // Undisturbed, the cursor walks the same order as offset.
        let mut walked = Vec::new();
        let mut after: Option<Value> = None;
        loop {
            let page = page_by_cursor(harness, 2, after.as_ref()).await;
            if page.is_empty() {
                break;
            }
            walked.extend(ids_of(&page));
            after = page.last().cloned();
        }
        assert_eq!(walked, expected, "{}: the cursor's walk", harness.name);
        let mut by_offset = Vec::new();
        for offset in [0, 2, 4] {
            by_offset.extend(ids_of(&page_by_offset(harness, 2, offset).await));
        }
        assert_eq!(by_offset, expected, "{}: the offset's walk", harness.name);

        // Page 1 is read; then a new profile with most games shifts every row.
        let first_by_offset = page_by_offset(harness, 2, 0).await;
        let first = page_by_cursor(harness, 2, None).await;
        assert_eq!(ids_of(&first), ids_of(&first_by_offset));
        assert_eq!(ids_of(&first), vec![a.id.clone(), tie_first.id.clone()]);
        put(harness, &f, 50, now + 5).await;

        let second_by_offset = ids_of(&page_by_offset(harness, 2, 2).await);
        assert!(
            second_by_offset.contains(&tie_first.id),
            "{}: the offset page repeats {} after the shift: {second_by_offset:?}",
            harness.name,
            tie_first.id
        );

        let second = page_by_cursor(harness, 2, first.last()).await;
        assert_eq!(ids_of(&second), vec![tie_second.id.clone(), d.id.clone()], "{}", harness.name);
        let third = page_by_cursor(harness, 2, second.last()).await;
        assert_eq!(ids_of(&third), vec![e.id.clone()], "{}", harness.name);
        assert!(page_by_cursor(harness, 2, third.last()).await.is_empty());

        put(harness, &a, 1, now + 6).await;
        let after_drop = page_by_cursor(harness, 2, first.last()).await;
        assert_eq!(ids_of(&after_drop), vec![tie_second.id.clone(), d.id.clone()], "{}", harness.name);
        let tail = page_by_cursor(harness, 5, after_drop.last()).await;
        assert_eq!(ids_of(&tail), vec![e.id.clone(), a.id.clone()], "{}", harness.name);
    }

    /// R3911000, R654: a banned or private profile is listed under neither mode.
    async fn r6388000_a_banned_or_private_profile_is_listed_under_neither_mode(harness: &StoreHarness) {
        let [shown_1, shown_2, banned, private] = active_profiles(harness).await;
        let now = harness.now();
        for (profile, games, is_private) in
            [(&shown_1, 10, false), (&shown_2, 8, false), (&banned, 9, false), (&private, 9, true)]
        {
            let stats = bag(json!({ "games": games, "wins": 1, "losses": 0, "draws": 0 }));
            q!(harness, player_stats_put(&profile.id, &stats, is_private, now));
        }
        q!(harness, profiles_set_status(&banned.id, status("banned")));

        let expected = vec![shown_1.id.clone(), shown_2.id.clone()];
        let offset_page = ids_of(&page_by_offset(harness, 10, 0).await);
        assert_eq!(offset_page, expected, "{}: by offset", harness.name);

        let mut walked = Vec::new();
        let mut after: Option<Value> = None;
        loop {
            let page = page_by_cursor(harness, 1, after.as_ref()).await;
            if page.is_empty() {
                break;
            }
            walked.extend(ids_of(&page));
            after = page.last().cloned();
        }
        assert_eq!(walked, expected, "{}: by cursor", harness.name);

        let on_banned = json!({ "games": 9, "updatedAt": now, "profileId": banned.id });
        let after_banned = page_by_cursor(harness, 10, Some(&on_banned)).await;
        assert_eq!(ids_of(&after_banned), vec![shown_2.id.clone()], "{}", harness.name);
    }

    both_stores!(
        r654_holds_no_row_before_the_first_write_and_put_creates_or_updates_a_row,
        r654_list_public_excludes_private_players_respects_search_and_sorts_by_games_descending,
        r3911000_list_public_excludes_banned_profile_and_restores_on_unban,
        r1436_a_search_matches_the_same_rows_in_order_on_both_stores,
        r6388000_paging_by_before_returns_each_public_profile_once_when_stats_move_between_reads,
        r6388000_a_banned_or_private_profile_is_listed_under_neither_mode,
    );
}

/// R757000, R757001 (migration 0034).
mod consent {
    use super::*;

    async fn r757000_keeps_the_first_age_check(harness: &StoreHarness) {
        let profile = pending_profile(harness, None).await;
        let empty = q!(harness, consent_get(&profile.id));
        assert_eq!(
            j(&empty),
            json!({ "profileId": profile.id, "ageCheckedAt": null, "ageMin": null, "terms": [] })
        );

        let now = harness.now();
        q!(harness, consent_record_age(&profile.id, 13, now));
        q!(harness, consent_record_age(&profile.id, 16, now + 1000));
        let consent = q!(harness, consent_get(&profile.id));
        assert_eq!(consent.age_checked_at, Some(now));
        assert_eq!(consent.age_min, Some(13));
        assert!(consent.terms.is_empty());
        // #6128: `me_reads` reads the consent as `consent_get` does.
        assert_eq!(q!(harness, me_reads(&profile.id)).consent, consent);
    }

    async fn r757001_records_each_version_once_oldest_first(harness: &StoreHarness) {
        let profile = active_profile(harness, None).await;
        let now = harness.now();
        q!(harness, consent_record_terms(&profile.id, "2026-10-13/2026-10-13", TermsSource::Signup, now));
        q!(
            harness,
            consent_record_terms(&profile.id, "2027-01-02/2026-12-30", TermsSource::Reaccept, now + 2000)
        );
        q!(
            harness,
            consent_record_terms(&profile.id, "2026-10-13/2026-10-13", TermsSource::Reaccept, now + 3000)
        );
        let consent = q!(harness, consent_get(&profile.id));
        assert_eq!(
            j(&consent.terms),
            json!([
                { "version": "2026-10-13/2026-10-13", "source": "signup", "acceptedAt": now },
                { "version": "2027-01-02/2026-12-30", "source": "reaccept", "acceptedAt": now + 2000 },
            ])
        );
        assert_eq!(consent.age_checked_at, None);
        // #6128: `me_reads` reads the consent as `consent_get` does.
        assert_eq!(q!(harness, me_reads(&profile.id)).consent, consent);
    }

    async fn r757001_consent_is_per_account(harness: &StoreHarness) {
        let [one, other] = active_profiles(harness).await;
        let now = harness.now();
        q!(harness, consent_record_age(&one.id, 13, now));
        q!(harness, consent_record_terms(&one.id, "v1", TermsSource::Signup, now));
        let theirs = q!(harness, consent_get(&other.id));
        assert_eq!((theirs.age_checked_at, theirs.terms.len()), (None, 0));
        assert_eq!(q!(harness, consent_get(&one.id)).terms.len(), 1);
    }

    both_stores!(
        r757000_keeps_the_first_age_check,
        r757001_records_each_version_once_oldest_first,
        r757001_consent_is_per_account,
    );
}

mod series {
    use super::*;

    pub(super) fn series_row(harness: &StoreHarness, p1: &str, p2: &str, over: Value) -> SeriesRow {
        let now = harness.now();
        from(spread(
            json!({
                "id": id(),
                "sides": [
                    { "profileId": p1, "trio": j(&frozen_trio(harness, Some("Mine"))), "wins": 0, "pick": null },
                    { "profileId": p2, "trio": j(&frozen_trio(harness, Some("Theirs"))), "wins": 0, "pick": null },
                ],
                "catalogVersion": harness.catalog_version,
                "seedBase": "series-seed",
                "status": "picking",
                "games": [],
                "nextMatchId": id(),
                "pickDeadline": now + 60_000,
                "winner": null,
                "endReason": null,
                "ratingBefore": null,
                "ratingAfter": null,
                "createdAt": now,
                "updatedAt": now,
                "endedAt": null,
                "version": 1,
            }),
            over,
        ))
    }

    fn version_of(row: &SeriesRow) -> i64 {
        must(j(row)["version"].as_i64(), "the version")
    }

    async fn r263_round_trips_a_series_row_exactly(harness: &StoreHarness) {
        let [a, b] = active_profiles(harness).await;
        let row = series_row(harness, &a.id, &b.id, json!({}));
        q!(harness, series_create(&row));
        assert_eq!(q!(harness, series_get(&row.id)), Some(row.clone()));
        assert!(q!(harness, series_get(&id())).is_none());
        assert!(call!(harness, series_create(&row)).is_err());
    }

    async fn r263_writes_a_transition_only_over_the_version_it_was_made_from(harness: &StoreHarness) {
        let [a, b] = active_profiles(harness).await;
        let row = series_row(harness, &a.id, &b.id, json!({}));
        q!(harness, series_create(&row));
        let mut picked = j(&row);
        picked["sides"][0]["pick"] = json!(2);
        picked["version"] = json!(version_of(&row) + 1);
        let picked: SeriesRow = from(picked);
        assert!(q!(harness, series_update(&picked)));
        let stale: SeriesRow =
            from(spread(j(&row), json!({ "status": "over", "version": version_of(&row) + 1 })));
        assert!(!q!(harness, series_update(&stale)));
        assert_eq!(q!(harness, series_get(&row.id)), Some(picked));
    }

    /// R604.
    async fn r604_round_trips_the_ranked_flag(harness: &StoreHarness) {
        let [a, b] = active_profiles(harness).await;
        let row = series_row(harness, &a.id, &b.id, json!({ "ranked": true }));
        q!(harness, series_create(&row));
        assert_eq!(q!(harness, series_get(&row.id)), Some(row.clone()));
        let moved: SeriesRow =
            from(without(spread(j(&row), json!({ "version": version_of(&row) + 1 })), "ranked"));
        assert!(q!(harness, series_update(&moved)));
        assert!(absent(&j(&must(q!(harness, series_get(&row.id)), "the series")), "ranked"));
    }

    async fn r263_finds_a_series_by_the_match_it_is_playing_and_only_while_it_is_playing_it(
        harness: &StoreHarness,
    ) {
        let [a, b] = active_profiles(harness).await;
        let row = series_row(harness, &a.id, &b.id, json!({}));
        q!(harness, series_create(&row));
        let next_match_id = must(j(&row)["nextMatchId"].as_str().map(str::to_string), "the next match id");
        assert!(q!(harness, series_by_match(&next_match_id)).is_none());

        let playing: SeriesRow = from(spread(
            j(&row),
            json!({
                "status": "playing",
                "pickDeadline": null,
                "games": [
                    { "gameNo": 1, "matchId": next_match_id, "slots": [0, 1], "first": "p1", "winner": null, "reason": null },
                ],
                "version": version_of(&row) + 1,
            }),
        ));
        assert!(q!(harness, series_update(&playing)));
        assert_eq!(q!(harness, series_by_match(&next_match_id)), Some(playing.clone()));
        assert!(q!(harness, series_by_match(&id())).is_none());
        assert_eq!(q!(harness, series_with_game(&next_match_id)), Some(playing.clone()));

        let next_id = id();
        let shown = j(&playing);
        let mut game = shown["games"][0].clone();
        game["winner"] = json!("p2");
        game["reason"] = json!("concede");
        let mut second_side = shown["sides"][1].clone();
        second_side["wins"] = json!(1);
        let picking: SeriesRow = from(spread(
            shown.clone(),
            json!({
                "status": "picking",
                "nextMatchId": next_id,
                "pickDeadline": harness.now() + 60_000,
                "games": [game],
                "sides": [shown["sides"][0].clone(), second_side],
                "version": version_of(&playing) + 1,
            }),
        ));
        assert!(q!(harness, series_update(&picking)));
        assert!(q!(harness, series_by_match(&next_match_id)).is_none());
        assert_eq!(q!(harness, series_with_game(&next_match_id)), Some(picking));
        assert!(q!(harness, series_with_game(&next_id)).is_none());
    }

    async fn r263_lists_the_series_that_are_not_over_and_each_player_s(harness: &StoreHarness) {
        let [a, b, c] = active_profiles(harness).await;
        let live = series_row(harness, &a.id, &b.id, json!({}));
        let done = series_row(
            harness,
            &c.id,
            &b.id,
            json!({ "status": "over", "winner": "p1", "endReason": "forfeit", "endedAt": harness.now() }),
        );
        q!(harness, series_create(&live));
        q!(harness, series_create(&done));
        assert_eq!(ids_of(&q!(harness, series_active())), vec![live.id.clone()]);
        assert_eq!(q!(harness, series_active_for(&b.id)).map(|row| row.id), Some(live.id.clone()));
        assert!(q!(harness, series_active_for(&c.id)).is_none());
        // #6128: `me_reads` reads each player's series as `series_active_for` does.
        assert_eq!(q!(harness, me_reads(&b.id)).series, q!(harness, series_active_for(&b.id)));
        assert!(q!(harness, me_reads(&c.id)).series.is_none());
    }

    both_stores!(
        r263_round_trips_a_series_row_exactly,
        r263_writes_a_transition_only_over_the_version_it_was_made_from,
        r604_round_trips_the_ranked_flag,
        r263_finds_a_series_by_the_match_it_is_playing_and_only_while_it_is_playing_it,
        r263_lists_the_series_that_are_not_over_and_each_player_s,
    );
}

// Matches (SPEC §9.3's log, §9.5's lifecycle)

mod matches {
    use super::*;

    async fn live_match(harness: &StoreHarness) -> MatchRow {
        let [p1, p2] = active_profiles(harness).await;
        let row = match_row(&id(), &p1.id, &p2.id, harness, harness.now());
        q!(harness, matches_create(&row));
        row
    }

    fn live_ids(rows: &[MatchRow]) -> Vec<String> {
        rows.iter().map(|row| row.id.clone()).collect()
    }

    async fn round_trips_a_match_row_clocks_included(harness: &StoreHarness) {
        let row = live_match(harness).await;
        assert_eq!(q!(harness, matches_get(&row.id)), Some(row.clone()));
        assert!(q!(harness, matches_get(&id())).is_none());
    }

    /// SPEC §9.1: as a missing match, not a database error.
    async fn a_malformed_match_id_is_no_match(harness: &StoreHarness) {
        live_match(harness).await;
        assert!(q!(harness, matches_get("not-a-uuid")).is_none());
    }

    /// #4510: unknown ids, non-uuids and an open room's reserved id are left out; none answers `null`.
    async fn s913_matches_portraits_answers_the_asked_live_and_over_matches_only(harness: &StoreHarness) {
        let [p1, p2] = active_profiles(harness).await;
        let dealt = match_row(&id(), &p1.id, &p2.id, harness, harness.now());
        let dealt: MatchRow = from(spread(j(&dealt), json!({ "portraits": ["gary", "timmy"] })));
        q!(harness, matches_create(&dealt));
        let bare = live_match(harness).await;
        let over = {
            let row = match_row(&id(), &p1.id, &p2.id, harness, harness.now());
            from::<MatchRow>(spread(j(&row), json!({ "portraits": ["dfender", "vanilla"] })))
        };
        q!(harness, matches_create(&over));
        q!(harness, matches_finish(&over.id, harness.now()));

        let host = active_profile(harness, None).await;
        q!(harness, rooms_create(&super::rooms::room(harness, "ABC234", &host.id, json!({}))));
        let open_id = id();
        must(q!(harness, rooms_claim("ABC234", &p1.id, &open_id, harness.now())), "the claim");

        let asked =
            vec![dealt.id.clone(), bare.id.clone(), over.id.clone(), id(), "not-a-uuid".to_string(), open_id];
        let mut answer: Vec<(String, Value)> = q!(harness, matches_portraits(&asked))
            .iter()
            .map(|(match_id, portraits)| (match_id.clone(), j(portraits)))
            .collect();
        answer.sort_by(|a, b| a.0.cmp(&b.0));
        let mut expected = vec![
            (dealt.id.clone(), json!(["gary", "timmy"])),
            (bare.id.clone(), Value::Null),
            (over.id.clone(), json!(["dfender", "vanilla"])),
        ];
        expected.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(answer, expected, "{}", harness.name);
        assert!(q!(harness, matches_portraits(&[])).is_empty());
        assert!(q!(harness, matches_portraits(&["not-a-uuid".to_string()])).is_empty());
    }

    async fn refuses_a_second_match_with_the_same_id(harness: &StoreHarness) {
        let row = live_match(harness).await;
        let again: MatchRow = from(spread(j(&row), json!({ "seed": "other" })));
        assert!(call!(harness, matches_create(&again)).is_err());
    }

    async fn appends_actions_in_order_and_reads_them_back(harness: &StoreHarness) {
        let row = live_match(harness).await;
        q!(harness, matches_append_actions(&[action_row(&row.id, 1, "p1", "n1", harness.now())]));
        q!(
            harness,
            matches_append_actions(&[
                action_row(&row.id, 2, "p2", "n2", harness.now()),
                action_row(&row.id, 3, "p1", "n3", harness.now()),
            ])
        );

        let log: Vec<Value> = q!(harness, matches_actions(&row.id)).iter().map(j).collect();
        let seqs: Vec<Value> = log.iter().map(|entry| entry["seq"].clone()).collect();
        assert_eq!(seqs, vec![json!(1), json!(2), json!(3)]);
        let actions: Vec<Value> = log.iter().map(|entry| entry["action"].clone()).collect();
        assert_eq!(actions, vec![j(&action("p1", "n1")), j(&action("p2", "n2")), j(&action("p1", "n3"))]);
        // Postgres stamps `at` with the database's clock: KNOWN DIVERGENCES (action timestamps).
        assert!(log.iter().all(|entry| entry["at"].is_number()));
    }

    /// §9.3, §9.5: numeric order (Postgres once sorted `seq::text`: 1, 10, 11, …, 2).
    async fn reads_a_log_of_ten_or_more_actions_back_in_seq_order(harness: &StoreHarness) {
        let row = live_match(harness).await;
        for seq in 1..=12 {
            let nonce = format!("n{seq}");
            q!(harness, matches_append_actions(&[action_row(&row.id, seq, "p1", &nonce, harness.now())]));
        }
        let seqs: Vec<i64> = q!(harness, matches_actions(&row.id)).iter().map(|entry| entry.seq).collect();
        assert_eq!(seqs, (1..=12).collect::<Vec<i64>>(), "{}", harness.name);
    }

    /// #1825: the share route's question.
    async fn tells_whether_a_log_holds_an_action_without_reading_it(harness: &StoreHarness) {
        let row = live_match(harness).await;
        assert!(!q!(harness, matches_has_actions(&row.id)), "{}", harness.name);
        q!(harness, matches_append_actions(&[action_row(&row.id, 1, "p1", "n1", harness.now())]));
        assert!(q!(harness, matches_has_actions(&row.id)), "{}", harness.name);
        assert!(!q!(harness, matches_has_actions(&id())), "{}", harness.name);
        assert!(!q!(harness, matches_has_actions("not-a-uuid")), "{}", harness.name);
    }

    async fn refuses_a_seq_that_already_exists(harness: &StoreHarness) {
        let row = live_match(harness).await;
        q!(harness, matches_append_actions(&[action_row(&row.id, 1, "p1", "n1", harness.now())]));
        assert!(
            call!(harness, matches_append_actions(&[action_row(&row.id, 1, "p2", "clash", harness.now())]))
                .is_err()
        );
        assert_eq!(q!(harness, matches_actions(&row.id)).len(), 1);
    }

    /// R776000: a held nonce at its own seq is a resend after a lost answer; any other clash at a seq
    /// raises `StoreError::SeqClash`.
    async fn r776000_answers_a_repeated_nonce_at_its_seq_and_raises_a_seq_clash_otherwise(
        harness: &StoreHarness,
    ) {
        let row = live_match(harness).await;
        q!(harness, matches_append_actions(&[action_row(&row.id, 1, "p1", "n1", harness.now())]));
        q!(harness, matches_append_actions(&[action_row(&row.id, 1, "p1", "n1", harness.now())]));
        assert_eq!(q!(harness, matches_actions(&row.id)).len(), 1);

        let taken =
            call!(harness, matches_append_actions(&[action_row(&row.id, 1, "p1", "other", harness.now())]))
                .expect_err("a new nonce at a taken seq");
        assert!(matches!(taken, StoreError::SeqClash(_)), "{}: {taken}", harness.name);
        let moved =
            call!(harness, matches_append_actions(&[action_row(&row.id, 2, "p1", "n1", harness.now())]))
                .expect_err("a held nonce at another seq");
        assert!(matches!(moved, StoreError::SeqClash(_)), "{}: {moved}", harness.name);
        assert_eq!(q!(harness, matches_actions(&row.id)).len(), 1);

        q!(harness, matches_append_actions(&[action_row(&row.id, 2, "p1", "n2", harness.now())]));
        assert_eq!(q!(harness, matches_actions(&row.id)).len(), 2);
    }

    async fn stores_the_clocks_the_clients_render(harness: &StoreHarness) {
        let row = live_match(harness).await;
        let now = harness.now();
        let next: MatchClocks = from(json!({
            "turnDeadline": now + 1_000,
            "promptDeadline": now + 2_000,
            "graceDeadline": { "p1": now + 3_000, "p2": null },
            "ceilingAt": now + 4_000,
        }));
        q!(harness, matches_set_clocks(&row.id, &next));
        assert_eq!(j(&must(q!(harness, matches_get(&row.id)), "the match"))["clocks"], j(&next));
    }

    /// R604: a room's absence reads unranked.
    async fn r604_round_trips_the_ranked_flag(harness: &StoreHarness) {
        let [a, b] = active_profiles(harness).await;
        let ranked: MatchRow = from(spread(
            j(&match_row(&id(), &a.id, &b.id, harness, harness.now())),
            json!({ "ranked": true }),
        ));
        let unranked = match_row(&id(), &a.id, &b.id, harness, harness.now());
        q!(harness, matches_create(&ranked));
        q!(harness, matches_create(&unranked));
        assert_eq!(j(&must(q!(harness, matches_get(&ranked.id)), "the ranked match"))["ranked"], true);
        assert!(absent(&j(&must(q!(harness, matches_get(&unranked.id)), "the unranked match")), "ranked"));
    }

    /// §9.5: their absence reads as "derive it" and 1.
    async fn round_trips_the_rematch_mode_and_stake(harness: &StoreHarness) {
        let [a, b] = active_profiles(harness).await;
        let rematch: MatchRow = from(spread(
            j(&match_row(&id(), &a.id, &b.id, harness, harness.now())),
            json!({ "mode": "random", "stake": 2 }),
        ));
        let plain = match_row(&id(), &a.id, &b.id, harness, harness.now());
        q!(harness, matches_create(&rematch));
        q!(harness, matches_create(&plain));
        let got = j(&must(q!(harness, matches_get(&rematch.id)), "the rematch"));
        assert_eq!(got["mode"], "random");
        assert_eq!(got["stake"], 2);
        let got_plain = j(&must(q!(harness, matches_get(&plain.id)), "the plain match"));
        assert!(absent(&got_plain, "mode"));
        assert!(absent(&got_plain, "stake"));
        assert_eq!(j(&q!(harness, matches_mode_of(&rematch.id))), json!("random"));
    }

    async fn r263_discards_a_reserved_match_id_without_touching_a_live_match(harness: &StoreHarness) {
        let [a, b] = active_profiles(harness).await;
        let row = match_row(&id(), &a.id, &b.id, harness, harness.now());
        q!(harness, matches_create(&row));
        q!(harness, matches_discard_open(&row.id));
        q!(harness, matches_discard_open(&id()));
        assert_eq!(q!(harness, matches_get(&row.id)), Some(row));
    }

    async fn r679_forgets_a_voided_live_match_its_row_its_log_and_both_players_in_match_flags(
        harness: &StoreHarness,
    ) {
        let [a, b] = active_profiles(harness).await;
        let row = match_row(&id(), &a.id, &b.id, harness, harness.now());
        q!(harness, matches_create(&row));
        q!(harness, profiles_set_in_match(&a.id, Some(row.id.as_str())));
        q!(harness, profiles_set_in_match(&b.id, Some(row.id.as_str())));
        q!(
            harness,
            matches_append_actions(&[
                action_row(&row.id, 1, "p1", "n1", harness.now()),
                action_row(&row.id, 2, "p2", "n2", harness.now()),
            ])
        );

        q!(harness, matches_forget_voided(&row.id));
        assert!(q!(harness, matches_get(&row.id)).is_none());
        assert!(q!(harness, matches_actions(&row.id)).is_empty());
        assert!(!live_ids(&q!(harness, matches_live())).contains(&row.id));
        assert!(j(&must(q!(harness, profiles_get_by_id(&a.id)), "a"))["inMatchId"].is_null());
        assert!(j(&must(q!(harness, profiles_get_by_id(&b.id)), "b"))["inMatchId"].is_null());
        q!(harness, matches_create(&row));
        assert_eq!(q!(harness, matches_get(&row.id)), Some(row.clone()));
        q!(harness, matches_forget_voided(&id()));
    }

    async fn r679_never_forgets_a_finished_match_or_one_with_a_result(harness: &StoreHarness) {
        let [a, b] = active_profiles(harness).await;
        let finished = match_row(&id(), &a.id, &b.id, harness, harness.now());
        q!(harness, matches_create(&finished));
        q!(harness, matches_finish(&finished.id, harness.now()));
        q!(harness, matches_forget_voided(&finished.id));
        assert_eq!(
            j(&must(q!(harness, matches_get(&finished.id)), "the finished match"))["status"],
            "finished"
        );

        let resulted = match_row(&id(), &a.id, &b.id, harness, harness.now());
        q!(harness, matches_create(&resulted));
        let result: ResultRow = from(json!({
            "matchId": resulted.id,
            "players": [a.id, b.id],
            "winnerProfileId": null,
            "reason": "draw-accepted",
            "turns": 3,
            "endedAt": harness.now(),
            "ratingBefore": [1000, 1000],
            "ratingAfter": [1000, 1000],
        }));
        q!(harness, results_insert(&result));
        q!(harness, matches_forget_voided(&resulted.id));
        assert!(q!(harness, matches_get(&resulted.id)).is_some());
    }

    async fn finishes_a_match_and_drops_it_out_of_the_live_set(harness: &StoreHarness) {
        let row = live_match(harness).await;
        assert!(live_ids(&q!(harness, matches_live())).contains(&row.id));

        let at = harness.now();
        q!(harness, matches_finish(&row.id, at));
        let finished = j(&must(q!(harness, matches_get(&row.id)), "the finished match"));
        assert_eq!(finished["status"], "finished");
        assert_eq!(finished["finishedAt"].as_i64(), Some(at));
        assert!(!live_ids(&q!(harness, matches_live())).contains(&row.id));
    }

    /// R768 (migration 0035): `matches_create` never writes one; the first written is kept.
    async fn r768_records_a_final_hash_once(harness: &StoreHarness) {
        let row = live_match(harness).await;
        let hash_of = |row: Option<MatchRow>| j(&must(row, "the match"))["finalHash"].clone();
        assert_eq!(hash_of(q!(harness, matches_get(&row.id))), Value::Null);
        q!(harness, matches_finish(&row.id, harness.now()));
        q!(harness, matches_record_final_hash(&row.id, "hash-1"));
        q!(harness, matches_record_final_hash(&row.id, "hash-2"));
        assert_eq!(hash_of(q!(harness, matches_get(&row.id))), json!("hash-1"));
        q!(harness, matches_record_final_hash(&id(), "hash-3"));

        let [a, b] = active_profiles(harness).await;
        let forged: MatchRow = from(spread(
            j(&match_row(&id(), &a.id, &b.id, harness, harness.now())),
            json!({ "finalHash": "forged" }),
        ));
        q!(harness, matches_create(&forged));
        assert_eq!(hash_of(q!(harness, matches_get(&forged.id))), Value::Null);
    }

    async fn r1450_never_reaps_a_live_or_a_finished_match(harness: &StoreHarness) {
        let now = harness.now();
        let [p1, p2] = active_profiles(harness).await;
        let live = match_row(&id(), &p1.id, &p2.id, harness, now);
        let finished_row = match_row(&id(), &p1.id, &p2.id, harness, now);
        q!(harness, matches_create(&live));
        q!(harness, matches_create(&finished_row));
        q!(harness, matches_finish(&finished_row.id, now));

        assert_eq!(q!(harness, matches_reap_open(now + 86_400_000)), 0);
        assert_eq!(q!(harness, matches_get(&live.id)), Some(live));
        let finished = j(&must(q!(harness, matches_get(&finished_row.id)), "finished match"));
        assert_eq!(finished["status"], "finished");
    }

    /// #1169: body opaque to the store.
    fn checkpoint(match_id: &str, seq: i64, nonce: &str, body: &str, at: i64) -> MatchCheckpointRow {
        from(json!({
            "matchId": match_id,
            "seq": seq,
            "nonce": nonce,
            "catalogVersion": "v-checkpoint",
            "rules": "0123456789abcdef",
            "checkpointVersion": 1,
            "body": body,
            "bodyHash": format!("hash-of-{body}"),
            "at": at,
        }))
    }

    /// Without its `at`, which Postgres keeps as a `timestamptz`.
    fn stored(row: Option<MatchCheckpointRow>) -> Option<Value> {
        row.map(|row| {
            let mut value = j(&row);
            assert!(value["at"].is_number(), "{value}");
            if let Value::Object(map) = &mut value {
                map.remove("at");
            }
            value
        })
    }

    fn written(row: &MatchCheckpointRow) -> Option<Value> {
        stored(Some(row.clone()))
    }

    async fn checkpoint_round_trips_and_only_a_later_seq_replaces_it(harness: &StoreHarness) {
        let row = live_match(harness).await;
        let now = harness.now();
        q!(
            harness,
            matches_append_actions(&[
                action_row(&row.id, 1, "p1", "n1", now),
                action_row(&row.id, 2, "p2", "n2", now),
                action_row(&row.id, 3, "p1", "n3", now),
            ])
        );
        let second = checkpoint(&row.id, 2, "n2", "{\"at\":2}", now);
        assert!(q!(harness, matches_put_checkpoint(&second)));
        assert_eq!(stored(q!(harness, matches_checkpoint(&row.id))), written(&second));

        let earlier = checkpoint(&row.id, 1, "n1", "{\"at\":1}", now);
        assert!(!q!(harness, matches_put_checkpoint(&earlier)));
        let same = checkpoint(&row.id, 2, "n2", "{\"at\":\"again\"}", now);
        assert!(!q!(harness, matches_put_checkpoint(&same)));
        assert_eq!(stored(q!(harness, matches_checkpoint(&row.id))), written(&second));

        let third = checkpoint(&row.id, 3, "n3", "{\"at\":3}", now);
        assert!(q!(harness, matches_put_checkpoint(&third)));
        assert_eq!(stored(q!(harness, matches_checkpoint(&row.id))), written(&third));
    }

    /// #1169.
    async fn checkpoint_is_stored_only_for_a_logged_row_of_a_live_match(harness: &StoreHarness) {
        let row = live_match(harness).await;
        let now = harness.now();
        q!(harness, matches_append_actions(&[action_row(&row.id, 1, "p1", "n1", now)]));
        let wrong_nonce = checkpoint(&row.id, 1, "other", "{}", now);
        assert!(!q!(harness, matches_put_checkpoint(&wrong_nonce)));
        let unlogged = checkpoint(&row.id, 2, "n2", "{}", now);
        assert!(!q!(harness, matches_put_checkpoint(&unlogged)));
        let unknown = checkpoint(&id(), 1, "n1", "{}", now);
        assert!(!q!(harness, matches_put_checkpoint(&unknown)));
        assert!(q!(harness, matches_checkpoint(&row.id)).is_none());

        q!(harness, matches_finish(&row.id, now));
        let finished = checkpoint(&row.id, 1, "n1", "{}", now);
        assert!(!q!(harness, matches_put_checkpoint(&finished)));
        assert!(q!(harness, matches_checkpoint(&row.id)).is_none());
    }

    /// #4291 (C13): a put during the uncommitted ending waits and stores nothing (§9.3: "a match
    /// that ends drops its checkpoint"). Each runs in its own transaction.
    async fn a_checkpoint_written_as_its_match_finishes_never_outlives_the_ending(harness: &StoreHarness) {
        let row = live_match(harness).await;
        let now = harness.now();
        q!(harness, matches_append_actions(&[action_row(&row.id, 1, "p1", "n1", now)]));
        let mut finishing = harness.db.begin(None).await.expect("begin");
        finishing
            .matches_finish(&row.id, now)
            .await
            .unwrap_or_else(|error| panic!("{}: the ending: {error}", harness.name));
        let saved = checkpoint(&row.id, 1, "n1", "{}", now);
        let (stored, ()) = tokio::join!(async { q!(harness, matches_put_checkpoint(&saved)) }, async {
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            finishing.commit().await.expect("commit the ending");
        },);
        assert!(!stored, "{}: the put waits for the ending and stores nothing", harness.name);
        assert!(
            q!(harness, matches_checkpoint(&row.id)).is_none(),
            "{}: the finished match keeps no checkpoint",
            harness.name
        );
    }

    async fn finishing_a_match_drops_its_checkpoint(harness: &StoreHarness) {
        let now = harness.now();
        let ending = live_match(harness).await;
        let other = live_match(harness).await;
        for row in [&ending, &other] {
            q!(harness, matches_append_actions(&[action_row(&row.id, 1, "p1", "n1", now)]));
            let saved = checkpoint(&row.id, 1, "n1", "{}", now);
            assert!(q!(harness, matches_put_checkpoint(&saved)));
        }
        q!(harness, matches_finish(&ending.id, now));
        assert!(q!(harness, matches_checkpoint(&ending.id)).is_none());
        assert_eq!(
            stored(q!(harness, matches_checkpoint(&other.id))),
            written(&checkpoint(&other.id, 1, "n1", "{}", now))
        );
    }

    async fn voiding_a_match_drops_its_checkpoint(harness: &StoreHarness) {
        let row = live_match(harness).await;
        let now = harness.now();
        q!(harness, matches_append_actions(&[action_row(&row.id, 1, "p1", "n1", now)]));
        let saved = checkpoint(&row.id, 1, "n1", "{}", now);
        assert!(q!(harness, matches_put_checkpoint(&saved)));
        q!(harness, matches_forget_voided(&row.id));
        assert!(q!(harness, matches_checkpoint(&row.id)).is_none());
    }

    async fn an_unknown_match_has_no_checkpoint(harness: &StoreHarness) {
        assert!(q!(harness, matches_checkpoint(&id())).is_none());
    }

    /// R112, #4712: whole as `matches_get` reads them; none in play, finished, early, or daily.
    async fn r112_the_reaper_reads_the_live_matches_past_their_ceiling_whole_and_no_other(
        harness: &StoreHarness,
    ) {
        let [a, b] = active_profiles(harness).await;
        let now = harness.now();
        let ceiling = j(&clocks(now))["ceilingAt"].as_i64().expect("a ceiling") - now;
        let snapshot = json!({
            "patch": "v-4712",
            "source": "live",
            "cards": [{ "id": "core-001", "wins": 1, "games": 2 }],
        });
        let board = json!([{ "defId": "core-025", "radiant": false }]);
        let past: MatchRow = from(spread(
            j(&match_row(&id(), &a.id, &b.id, harness, now - ceiling - 1)),
            json!({
                "lastBoards": [board, []],
                "glitchBoards": [[], board],
                "winRates": snapshot,
                "ranked": true,
            }),
        ));
        let at_ceiling = match_row(&id(), &a.id, &b.id, harness, now - ceiling);
        let in_play = match_row(&id(), &a.id, &b.id, harness, now - ceiling + 1);
        let finished = match_row(&id(), &a.id, &b.id, harness, now - ceiling - 1);
        for row in [&past, &at_ceiling, &in_play, &finished] {
            q!(harness, matches_create(row));
        }
        q!(harness, matches_finish(&finished.id, now - 1));

        let mut due = q!(harness, matches_past_ceiling(now));
        due.sort_by(|x, y| x.id.cmp(&y.id));
        let mut expected = vec![
            must(q!(harness, matches_get(&past.id)), "the match past its ceiling"),
            must(q!(harness, matches_get(&at_ceiling.id)), "the match at its ceiling"),
        ];
        expected.sort_by(|x, y| x.id.cmp(&y.id));
        assert_eq!(due, expected, "{}", harness.name);
        assert_eq!(
            j(must(due.iter().find(|row| row.id == past.id), "the match past its ceiling"))["winRates"],
            snapshot
        );
        assert!(q!(harness, matches_past_ceiling(now - ceiling - 2)).is_empty());
        let mut all: Vec<String> =
            q!(harness, matches_past_ceiling(now + ceiling)).iter().map(|row| row.id.clone()).collect();
        all.sort();
        let mut live = vec![past.id.clone(), at_ceiling.id.clone(), in_play.id.clone()];
        live.sort();
        assert_eq!(all, live, "{}", harness.name);
    }

    both_stores!(
        checkpoint_round_trips_and_only_a_later_seq_replaces_it,
        checkpoint_is_stored_only_for_a_logged_row_of_a_live_match,
        a_checkpoint_written_as_its_match_finishes_never_outlives_the_ending,
        finishing_a_match_drops_its_checkpoint,
        voiding_a_match_drops_its_checkpoint,
        an_unknown_match_has_no_checkpoint,
        r768_records_a_final_hash_once,
        round_trips_a_match_row_clocks_included,
        a_malformed_match_id_is_no_match,
        s913_matches_portraits_answers_the_asked_live_and_over_matches_only,
        refuses_a_second_match_with_the_same_id,
        appends_actions_in_order_and_reads_them_back,
        reads_a_log_of_ten_or_more_actions_back_in_seq_order,
        tells_whether_a_log_holds_an_action_without_reading_it,
        refuses_a_seq_that_already_exists,
        r776000_answers_a_repeated_nonce_at_its_seq_and_raises_a_seq_clash_otherwise,
        stores_the_clocks_the_clients_render,
        r604_round_trips_the_ranked_flag,
        round_trips_the_rematch_mode_and_stake,
        r263_discards_a_reserved_match_id_without_touching_a_live_match,
        r679_forgets_a_voided_live_match_its_row_its_log_and_both_players_in_match_flags,
        r679_never_forgets_a_finished_match_or_one_with_a_result,
        finishes_a_match_and_drops_it_out_of_the_live_set,
        r1450_never_reaps_a_live_or_a_finished_match,
        r112_the_reaper_reads_the_live_matches_past_their_ceiling_whole_and_no_other,
    );
}

mod rooms {
    use super::*;

    pub(super) fn room(harness: &StoreHarness, code: &str, host: &str, over: Value) -> Room {
        let now = harness.now();
        from(spread(
            json!({
                "code": code,
                "hostProfileId": host,
                "mode": "bo1",
                "hostDeck": deck_of(harness, 0),
                "hostTrio": null,
                "catalogVersion": harness.catalog_version,
                "createdAt": now,
                "expiresAt": now + 600_000,
                "guestProfileId": null,
                "matchId": null,
            }),
            over,
        ))
    }

    async fn creates_a_room_and_reads_it_back_by_code(harness: &StoreHarness) {
        let host = active_profile(harness, None).await;
        let created = room(harness, "ABC234", &host.id, json!({}));
        assert!(q!(harness, rooms_create(&created)));

        let found = j(&must(q!(harness, rooms_get("ABC234")), "the room"));
        let created = j(&created);
        assert_eq!(found["hostProfileId"], host.id.as_str());
        assert_eq!(found["hostDeck"], created["hostDeck"]);
        assert_eq!(found["catalogVersion"], harness.catalog_version.as_str());
        assert_eq!(found["expiresAt"], created["expiresAt"]);
        assert!(found["guestProfileId"].is_null());
        assert!(found["matchId"].is_null());
        assert!(q!(harness, rooms_get("ZZZ999")).is_none());
    }

    async fn r264_keeps_a_room_s_mode_and_a_best_of_3_host_s_frozen_trio(harness: &StoreHarness) {
        let [host, guest] = active_profiles(harness).await;
        let bo3 = room(
            harness,
            "BCD345",
            &host.id,
            json!({ "mode": "bo3", "hostDeck": [], "hostTrio": j(&frozen_trio(harness, None)) }),
        );
        assert!(q!(harness, rooms_create(&bo3)));
        let found = j(&must(q!(harness, rooms_get("BCD345")), "the room"));
        assert_eq!(found["mode"], "bo3");
        assert_eq!(found["hostDeck"], json!([]));
        assert_eq!(found["hostTrio"], j(&frozen_trio(harness, None)));

        let random = room(harness, "CDE456", &host.id, json!({ "mode": "random", "hostDeck": [] }));
        q!(harness, rooms_create(&random));
        let claimed =
            j(&must(q!(harness, rooms_claim("CDE456", &guest.id, &id(), harness.now())), "the claim"));
        assert_eq!(claimed["mode"], "random");
        assert!(claimed["hostTrio"].is_null());
    }

    /// R1372, R924000: the "More cards from" pick (`matches.room_lean_set`, migration 0036).
    async fn r1372_r924000_keeps_an_all_random_host_s_lean_until_the_room_is_claimed(harness: &StoreHarness) {
        let [host, guest] = active_profiles(harness).await;
        let leaning = room(
            harness,
            "DEF567",
            &host.id,
            json!({ "mode": "random", "hostDeck": [], "hostLeanSet": "newest" }),
        );
        assert!(q!(harness, rooms_create(&leaning)));
        let found = j(&must(q!(harness, rooms_get("DEF567")), "the room"));
        assert_eq!(found["hostLeanSet"], "newest");
        let claimed =
            j(&must(q!(harness, rooms_claim("DEF567", &guest.id, &id(), harness.now())), "the claim"));
        assert_eq!(claimed["hostLeanSet"], "newest");

        let classic_plus = room(
            harness,
            "FGH789",
            &host.id,
            json!({ "mode": "random", "hostDeck": [], "hostLeanSet": "Classic+" }),
        );
        assert!(q!(harness, rooms_create(&classic_plus)));
        let found = j(&must(q!(harness, rooms_get("FGH789")), "the room"));
        assert_eq!(found["hostLeanSet"], "Classic+");

        let plain = room(harness, "EFG678", &host.id, json!({ "mode": "random", "hostDeck": [] }));
        assert!(q!(harness, rooms_create(&plain)));
        let found = j(&must(q!(harness, rooms_get("EFG678")), "the room"));
        assert!(found["hostLeanSet"].is_null(), "{found}");
    }

    async fn refuses_a_code_that_is_already_taken(harness: &StoreHarness) {
        let [host, other] = active_profiles(harness).await;
        assert!(q!(harness, rooms_create(&room(harness, "ABC234", &host.id, json!({})))));
        assert!(!q!(harness, rooms_create(&room(harness, "ABC234", &other.id, json!({})))));
    }

    /// §9.5: the loser of a join race never gets a second match.
    async fn lets_exactly_one_guest_claim_a_room(harness: &StoreHarness) {
        let [host, guest, loser] = active_profiles(harness).await;
        q!(harness, rooms_create(&room(harness, "ABC234", &host.id, json!({}))));

        let match_id = id();
        let claimed =
            j(&must(q!(harness, rooms_claim("ABC234", &guest.id, &match_id, harness.now())), "the claim"));
        assert_eq!(claimed["guestProfileId"], guest.id.as_str());
        assert_eq!(claimed["matchId"], match_id.as_str());
        assert_eq!(claimed["hostDeck"], json!(deck_of(harness, 0)));

        assert!(q!(harness, rooms_claim("ABC234", &loser.id, &id(), harness.now())).is_none());
        assert_eq!(
            j(&must(q!(harness, rooms_get("ABC234")), "the room"))["guestProfileId"],
            guest.id.as_str()
        );
    }

    async fn refuses_a_claim_after_the_room_has_expired(harness: &StoreHarness) {
        let [host, guest] = active_profiles(harness).await;
        let now = harness.now();
        q!(harness, rooms_create(&room(harness, "ABC234", &host.id, json!({ "expiresAt": now + 1_000 }))));
        assert!(q!(harness, rooms_claim("ABC234", &guest.id, &id(), now + 60_000)).is_none());
    }

    async fn becomes_a_live_match_once_the_registry_creates_it(harness: &StoreHarness) {
        let [host, guest] = active_profiles(harness).await;
        q!(harness, rooms_create(&room(harness, "ABC234", &host.id, json!({}))));

        let match_id = id();
        must(q!(harness, rooms_claim("ABC234", &guest.id, &match_id, harness.now())), "the claim");
        let row = match_row(&match_id, &host.id, &guest.id, harness, harness.now());
        q!(harness, matches_create(&row));

        assert_eq!(q!(harness, matches_get(&match_id)), Some(row));
        assert!(q!(harness, matches_live()).iter().any(|live| live.id == match_id));
    }

    /// R768: a claimed room is `open`, then `live`, then `over`; an unknown id is none.
    async fn r768_reads_a_match_s_seats_in_every_status_an_open_one_included(harness: &StoreHarness) {
        let [host, guest] = active_profiles(harness).await;
        q!(harness, rooms_create(&room(harness, "ABC234", &host.id, json!({}))));
        let match_id = id();
        must(q!(harness, rooms_claim("ABC234", &guest.id, &match_id, harness.now())), "the claim");
        let seats = |phase: &str| json!({ "phase": phase, "players": [host.id, guest.id] });
        assert_eq!(j(&q!(harness, matches_seats(&match_id))), seats("open"));

        let row = match_row(&match_id, &host.id, &guest.id, harness, harness.now());
        q!(harness, matches_create(&row));
        assert_eq!(j(&q!(harness, matches_seats(&match_id))), seats("live"));
        q!(harness, matches_finish(&match_id, harness.now()));
        assert_eq!(j(&q!(harness, matches_seats(&match_id))), seats("over"));
        assert!(q!(harness, matches_seats(&id())).is_none());
    }

    async fn r1450_reaps_an_expired_unjoined_room_and_frees_its_code(harness: &StoreHarness) {
        let [host, other] = active_profiles(harness).await;
        let now = harness.now();
        let expires_at = now + 1_000;
        let r = room(harness, "ABC234", &host.id, json!({ "expiresAt": expires_at }));
        assert!(q!(harness, rooms_create(&r)));

        assert_eq!(q!(harness, matches_reap_open(expires_at)), 0);
        assert!(q!(harness, rooms_get("ABC234")).is_some());
        let second = room(harness, "ABC234", &other.id, json!({}));
        assert!(!q!(harness, rooms_create(&second)));

        assert_eq!(q!(harness, matches_reap_open(expires_at + 1)), 1);
        assert!(q!(harness, rooms_get("ABC234")).is_none());
        assert!(q!(harness, rooms_create(&second)));
    }

    async fn r1450_reaps_a_claimed_room_whose_match_never_started_and_lets_both_players_go(
        harness: &StoreHarness,
    ) {
        let [host, guest] = active_profiles(harness).await;
        let now = harness.now();
        let expires_at = now + 1_000;

        let room_a = room(harness, "ABC234", &host.id, json!({ "expiresAt": expires_at }));
        assert!(q!(harness, rooms_create(&room_a)));
        let stranded = id();
        must(q!(harness, rooms_claim("ABC234", &guest.id, &stranded, now)), "claim stranded");
        q!(harness, profiles_set_in_match(&host.id, Some(&stranded)));
        q!(harness, profiles_set_in_match(&guest.id, Some(&stranded)));

        let room_b = room(harness, "BCD345", &host.id, json!({ "expiresAt": expires_at }));
        assert!(q!(harness, rooms_create(&room_b)));
        let started = id();
        must(q!(harness, rooms_claim("BCD345", &guest.id, &started, now)), "claim started");
        let started_row = match_row(&started, &host.id, &guest.id, harness, now);
        q!(harness, matches_create(&started_row));

        assert_eq!(q!(harness, matches_reap_open(now + 1_001)), 1);

        assert!(j(&must(q!(harness, profiles_get_by_id(&host.id)), "host"))["inMatchId"].is_null());
        assert!(j(&must(q!(harness, profiles_get_by_id(&guest.id)), "guest"))["inMatchId"].is_null());
        let reissued = room(harness, "ABC234", &host.id, json!({}));
        assert!(q!(harness, rooms_create(&reissued)));
        assert_eq!(q!(harness, matches_get(&started)), Some(started_row));
    }

    /// R1075000: another host's, a claimed and an expired room are not listed.
    async fn r1075000_lists_a_host_s_open_rooms_newest_first(harness: &StoreHarness) {
        let [host, guest, other] = active_profiles(harness).await;
        let now = harness.now();
        for (code, owner, over) in [
            ("ABC234", &host.id, json!({ "createdAt": now - 2_000 })),
            ("BCD345", &host.id, json!({ "createdAt": now - 1_000 })),
            ("CDE456", &host.id, json!({ "expiresAt": now + 1_000 })),
            ("DEF567", &host.id, json!({})),
            ("EFG678", &other.id, json!({})),
        ] {
            assert!(q!(harness, rooms_create(&room(harness, code, owner, over.clone()))));
        }
        must(q!(harness, rooms_claim("DEF567", &guest.id, &id(), now)), "the claim");

        let codes = |rooms: Vec<Room>| -> Vec<String> { rooms.into_iter().map(|room| room.code).collect() };
        assert_eq!(codes(q!(harness, rooms_open_by_host(&host.id, now + 60_000))), vec!["BCD345", "ABC234"]);
        assert_eq!(codes(q!(harness, rooms_open_by_host(&other.id, now + 60_000))), vec!["EFG678"]);
        assert!(codes(q!(harness, rooms_open_by_host(&guest.id, now + 60_000))).is_empty());
        assert!(codes(q!(harness, rooms_open_by_host("not-a-uuid", now + 60_000))).is_empty());
    }

    /// R890000: the advisory half of `MAX_OPEN_ROOMS_PER_HOST`: unclaimed, unexpired rooms.
    async fn r890000_counts_a_host_s_open_rooms_and_none_for_a_malformed_id(harness: &StoreHarness) {
        let [host, guest, other] = active_profiles(harness).await;
        let now = harness.now();
        assert_eq!(q!(harness, rooms_count_open_by_host(&host.id, now)), 0);

        for (code, owner, over) in [
            ("ABC234", &host.id, json!({})),
            ("BCD345", &host.id, json!({})),
            ("CDE456", &host.id, json!({ "expiresAt": now + 1_000 })),
            ("DEF567", &other.id, json!({})),
        ] {
            assert!(q!(harness, rooms_create(&room(harness, code, owner, over.clone()))));
        }
        must(q!(harness, rooms_claim("BCD345", &guest.id, &id(), now)), "the claim");

        assert_eq!(q!(harness, rooms_count_open_by_host(&host.id, now)), 2);
        assert_eq!(q!(harness, rooms_count_open_by_host(&host.id, now + 60_000)), 1);
        assert_eq!(q!(harness, rooms_count_open_by_host(&other.id, now + 60_000)), 1);
        assert_eq!(q!(harness, rooms_count_open_by_host(&guest.id, now + 60_000)), 0);
        assert_eq!(q!(harness, rooms_count_open_by_host("not-a-uuid", now + 60_000)), 0);
    }

    both_stores!(
        r768_reads_a_match_s_seats_in_every_status_an_open_one_included,
        creates_a_room_and_reads_it_back_by_code,
        r264_keeps_a_room_s_mode_and_a_best_of_3_host_s_frozen_trio,
        r1372_r924000_keeps_an_all_random_host_s_lean_until_the_room_is_claimed,
        refuses_a_code_that_is_already_taken,
        lets_exactly_one_guest_claim_a_room,
        refuses_a_claim_after_the_room_has_expired,
        becomes_a_live_match_once_the_registry_creates_it,
        r1450_reaps_an_expired_unjoined_room_and_frees_its_code,
        r1450_reaps_a_claimed_room_whose_match_never_started_and_lets_both_players_go,
        r1075000_lists_a_host_s_open_rooms_newest_first,
        r890000_counts_a_host_s_open_rooms_and_none_for_a_malformed_id,
    );
}

mod tickets {
    use super::*;

    fn ticket(harness: &StoreHarness, profile_id: &str, over: Value) -> Ticket {
        from(spread(
            json!({
                "id": id(),
                "profileId": profile_id,
                "rating": 1000,
                "mode": "bo1",
                "deck": deck_of(harness, 0),
                // R642: `null` reads as `vanilla`.
                "portrait": null,
                "trio": null,
                "catalogVersion": harness.catalog_version,
                "enqueuedAt": harness.now(),
                "status": "open",
                "matchId": null,
            }),
            over,
        ))
    }

    async fn inserts_a_ticket_and_finds_the_profile_s_open_one(harness: &StoreHarness) {
        let profile = active_profile(harness, None).await;
        let row = ticket(harness, &profile.id, json!({}));
        q!(harness, tickets_insert(&row));

        assert_eq!(q!(harness, tickets_get(&row.id)), Some(row.clone()));
        assert_eq!(q!(harness, tickets_open_for_profile(&profile.id)), Some(row.clone()));
        // #6128: `me_reads` finds the open ticket.
        assert!(q!(harness, me_reads(&profile.id)).queued);
        assert_eq!(q!(harness, tickets_count_open()), 1);
        assert_eq!(ids_of(&q!(harness, tickets_list_open())), vec![row.id.clone()]);
    }

    async fn r257_keeps_a_ticket_s_mode_and_a_best_of_3_ticket_s_trio_and_counts_the_open_tickets(
        harness: &StoreHarness,
    ) {
        let [a, b, c] = active_profiles(harness).await;
        let bo3 = ticket(
            harness,
            &a.id,
            json!({ "mode": "bo3", "deck": [], "trio": j(&frozen_trio(harness, None)) }),
        );
        let random = ticket(harness, &b.id, json!({ "mode": "random", "deck": [] }));
        q!(harness, tickets_insert(&bo3));
        q!(harness, tickets_insert(&random));
        q!(harness, tickets_insert(&ticket(harness, &c.id, json!({}))));

        assert_eq!(q!(harness, tickets_get(&bo3.id)), Some(bo3.clone()));
        assert_eq!(q!(harness, tickets_get(&random.id)), Some(random.clone()));
        assert_eq!(q!(harness, tickets_count_open()), 3);
        q!(harness, tickets_cancel(&random.id, harness.now()));
        assert_eq!(q!(harness, tickets_count_open()), 2);
    }

    async fn r642_keeps_a_best_of_3_ticket_s_per_deck_portraits_and_absence_stays_absent(
        harness: &StoreHarness,
    ) {
        let profile = active_profile(harness, None).await;
        let mut trio = j(&frozen_trio(harness, None));
        trio["decks"][0]["portrait"] = json!("gary");
        trio["decks"][1]["portrait"] = Value::Null;
        trio["decks"][2]["portrait"] = json!("timmy");
        let bo3 = ticket(harness, &profile.id, json!({ "mode": "bo3", "deck": [], "trio": trio }));
        q!(harness, tickets_insert(&bo3));
        assert_eq!(q!(harness, tickets_get(&bo3.id)), Some(bo3.clone()));

        let mut legacy = j(&frozen_trio(harness, None));
        if let Some(deck) = legacy["decks"][0].as_object_mut() {
            deck.remove("portrait");
        }
        let owner = active_profile(harness, None).await;
        let old = ticket(harness, &owner.id, json!({ "mode": "bo3", "deck": [], "trio": legacy }));
        q!(harness, tickets_insert(&old));
        assert_eq!(q!(harness, tickets_get(&old.id)), Some(old.clone()));
    }

    /// `tickets_profile_queued_key`: the race-proof half of §9.5's "not already queued".
    async fn refuses_a_second_open_ticket_for_one_profile(harness: &StoreHarness) {
        let profile = active_profile(harness, None).await;
        q!(harness, tickets_insert(&ticket(harness, &profile.id, json!({}))));
        assert!(call!(harness, tickets_insert(&ticket(harness, &profile.id, json!({})))).is_err());
        assert_eq!(q!(harness, tickets_count_open()), 1);
    }

    async fn cancels_an_open_ticket_and_canceling_twice_is_harmless(harness: &StoreHarness) {
        let profile = active_profile(harness, None).await;
        let row = ticket(harness, &profile.id, json!({}));
        q!(harness, tickets_insert(&row));

        q!(harness, tickets_cancel(&row.id, harness.now()));
        assert_eq!(j(&must(q!(harness, tickets_get(&row.id)), "the ticket"))["status"], "cancelled");
        assert!(q!(harness, tickets_open_for_profile(&profile.id)).is_none());
        // #6128: and no longer once it is cancelled.
        assert!(!q!(harness, me_reads(&profile.id)).queued);
        q!(harness, tickets_cancel(&row.id, harness.now()));
        assert_eq!(q!(harness, tickets_count_open()), 0);
    }

    /// R9565000: `DELETE /api/queue` answers from this.
    async fn r9565000_tickets_cancel_says_whether_it_closed_the_ticket(harness: &StoreHarness) {
        let [a, b, c] = active_profiles(harness).await;
        let open = ticket(harness, &a.id, json!({}));
        let claimed = ticket(harness, &b.id, json!({}));
        let partner = ticket(harness, &c.id, json!({}));
        for row in [&open, &claimed, &partner] {
            q!(harness, tickets_insert(row));
        }
        assert!(q!(harness, tickets_claim_pair(&claimed.id, &partner.id, &id(), harness.now())));

        assert!(q!(harness, tickets_cancel(&open.id, harness.now())), "{}: open", harness.name);
        assert!(!q!(harness, tickets_cancel(&open.id, harness.now())), "{}: canceled", harness.name);
        assert!(!q!(harness, tickets_cancel(&claimed.id, harness.now())), "{}: matched", harness.name);
        assert!(!q!(harness, tickets_cancel(&id(), harness.now())), "{}: missing", harness.name);
        assert_eq!(j(&must(q!(harness, tickets_get(&claimed.id)), "the ticket"))["status"], "matched");
    }

    /// §9.5.
    async fn claims_a_pair_exactly_once(harness: &StoreHarness) {
        let [a, b] = active_profiles(harness).await;
        let ta = ticket(harness, &a.id, json!({}));
        let tb = ticket(harness, &b.id, json!({}));
        q!(harness, tickets_insert(&ta));
        q!(harness, tickets_insert(&tb));

        let match_id = id();
        assert!(q!(harness, tickets_claim_pair(&ta.id, &tb.id, &match_id, harness.now())));
        assert!(!q!(harness, tickets_claim_pair(&ta.id, &tb.id, &id(), harness.now())));

        let claimed = j(&must(q!(harness, tickets_get(&ta.id)), "ticket a"));
        assert_eq!(claimed["status"], "matched");
        assert_eq!(claimed["matchId"], match_id.as_str());
        assert_eq!(q!(harness, tickets_count_open()), 0);
    }

    async fn refuses_to_pair_a_ticket_with_itself(harness: &StoreHarness) {
        let profile = active_profile(harness, None).await;
        let row = ticket(harness, &profile.id, json!({}));
        q!(harness, tickets_insert(&row));
        assert!(!q!(harness, tickets_claim_pair(&row.id, &row.id, &id(), harness.now())));
    }

    /// R1372, R924000: the pick waits in the ticket (`tickets.lean_set`, migration 0036).
    async fn r1372_r924000_keeps_an_all_random_ticket_s_lean_until_it_is_paired(harness: &StoreHarness) {
        use jackioh_engine::{LeanPick, SetName};
        let [a, b, c] = active_profiles(harness).await;
        let leaning = ticket(harness, &a.id, json!({ "mode": "random", "deck": [], "leanSet": "newest" }));
        let plain = ticket(harness, &b.id, json!({ "mode": "random", "deck": [] }));
        let classic = ticket(harness, &c.id, json!({ "mode": "random", "deck": [], "leanSet": "Classic" }));
        q!(harness, tickets_insert(&leaning));
        q!(harness, tickets_insert(&plain));
        q!(harness, tickets_insert(&classic));
        assert_eq!(q!(harness, tickets_get(&leaning.id)), Some(leaning.clone()));
        assert_eq!(q!(harness, tickets_get(&classic.id)), Some(classic.clone()));
        assert_eq!(leaning.lean, Some(LeanPick::Newest));
        assert_eq!(plain.lean, None);
        assert_eq!(classic.lean, Some(LeanPick::Set(SetName::Classic)));
        let open = q!(harness, tickets_list_open());
        let lean_of = |ticket_id: &str| open.iter().find(|row| row.id == ticket_id).map(|row| row.lean);
        assert_eq!(lean_of(&leaning.id), Some(Some(LeanPick::Newest)));
        assert_eq!(lean_of(&plain.id), Some(None));
        assert_eq!(lean_of(&classic.id), Some(Some(LeanPick::Set(SetName::Classic))));
        assert_eq!(
            q!(harness, tickets_open_for_profile(&a.id)).map(|row| row.lean),
            Some(Some(LeanPick::Newest))
        );
    }

    async fn tickets_open_for_many_match_the_singular(harness: &StoreHarness) {
        let [a, b, c] = active_profiles(harness).await;
        let open = ticket(harness, &a.id, json!({}));
        let gone = ticket(harness, &b.id, json!({}));
        q!(harness, tickets_insert(&open));
        q!(harness, tickets_insert(&gone));
        q!(harness, tickets_cancel(&gone.id, harness.now()));
        let nobody = id();

        assert!(q!(harness, tickets_open_for_many(&[])).is_empty());
        let asked = [b.id.as_str(), a.id.as_str(), c.id.as_str(), nobody.as_str(), a.id.as_str(), ""];
        let many = q!(harness, tickets_open_for_many(&asked));
        assert_eq!(many.len(), asked.len());
        for (profile_id, found) in asked.iter().zip(&many) {
            let singular =
                if profile_id.is_empty() { None } else { q!(harness, tickets_open_for_profile(profile_id)) };
            assert_eq!(found, &singular, "profile {profile_id:?}");
        }
        assert_eq!(many[1], Some(open.clone()));
        assert_eq!(many[4], Some(open));
        assert_eq!(many.iter().flatten().count(), 2);
    }

    async fn becomes_a_live_match_once_the_pair_is_claimed_and_the_match_created(harness: &StoreHarness) {
        let [a, b] = active_profiles(harness).await;
        let ta = ticket(harness, &a.id, json!({}));
        let tb = ticket(harness, &b.id, json!({}));
        q!(harness, tickets_insert(&ta));
        q!(harness, tickets_insert(&tb));

        let match_id = id();
        assert!(q!(harness, tickets_claim_pair(&ta.id, &tb.id, &match_id, harness.now())));
        let row = match_row(&match_id, &a.id, &b.id, harness, harness.now());
        q!(harness, matches_create(&row));
        assert_eq!(q!(harness, matches_get(&match_id)), Some(row));
    }

    async fn r1450_reaps_a_pair_s_reservation_claimed_before_the_cutoff_and_lets_both_players_go(
        harness: &StoreHarness,
    ) {
        let [a, b] = active_profiles(harness).await;
        let ta = ticket(harness, &a.id, json!({}));
        let tb = ticket(harness, &b.id, json!({}));
        q!(harness, tickets_insert(&ta));
        q!(harness, tickets_insert(&tb));

        let reserved = id();
        let claimed_at = harness.now();
        assert!(q!(harness, tickets_claim_pair(&ta.id, &tb.id, &reserved, claimed_at)));
        q!(harness, profiles_set_in_match(&a.id, Some(&reserved)));
        q!(harness, profiles_set_in_match(&b.id, Some(&reserved)));

        assert_eq!(q!(harness, matches_reap_open(claimed_at)), 0);
        assert_eq!(j(&must(q!(harness, profiles_get_by_id(&a.id)), "a"))["inMatchId"], reserved.as_str());

        assert_eq!(q!(harness, matches_reap_open(claimed_at + 1)), 1);
        assert!(j(&must(q!(harness, profiles_get_by_id(&a.id)), "a"))["inMatchId"].is_null());
        assert!(j(&must(q!(harness, profiles_get_by_id(&b.id)), "b"))["inMatchId"].is_null());

        let ticket_a = j(&must(q!(harness, tickets_get(&ta.id)), "ticket a"));
        assert_eq!(ticket_a["status"], "matched");
        assert!(ticket_a["matchId"].is_null());
    }

    /// R890000: undoing a pair's start (Postgres's `on delete set null`, 0004): both tickets stay
    /// matched, no match, seats free.
    async fn r890000_discarding_a_claimed_pairs_open_row_unlinks_both_tickets(harness: &StoreHarness) {
        let [a, b] = active_profiles(harness).await;
        let ta = ticket(harness, &a.id, json!({}));
        let tb = ticket(harness, &b.id, json!({}));
        q!(harness, tickets_insert(&ta));
        q!(harness, tickets_insert(&tb));

        let reserved = id();
        assert!(q!(harness, tickets_claim_pair(&ta.id, &tb.id, &reserved, harness.now())));
        q!(harness, profiles_set_in_match(&a.id, Some(&reserved)));
        q!(harness, profiles_set_in_match(&b.id, Some(&reserved)));
        q!(harness, matches_discard_open(&reserved));

        for (ticket_id, profile_id, who) in [(&ta.id, &a.id, "a"), (&tb.id, &b.id, "b")] {
            let row = j(&must(q!(harness, tickets_get(ticket_id)), who));
            assert_eq!(row["status"], "matched", "{who}'s ticket");
            assert!(row["matchId"].is_null(), "{who}'s ticket still names the discarded match: {row}");
            let profile = j(&must(q!(harness, profiles_get_by_id(profile_id)), who));
            assert!(
                profile["inMatchId"].is_null(),
                "{who} is still seated in the discarded match: {profile}"
            );
        }
    }

    /// R640002: enqueue to claim, oldest claim first and a pair's two by id.
    async fn r640002_lists_the_waits_of_tickets_claimed_since_and_no_others(harness: &StoreHarness) {
        let now = harness.now();
        let mut owners = Vec::new();
        for _ in 0..8 {
            owners.push(active_profile(harness, None).await);
        }
        let queued = |owner: &Profile, mode: &str, enqueued_at: i64| {
            let deck = if mode == "bo1" { json!(deck_of(harness, 0)) } else { json!([]) };
            ticket(harness, &owner.id, json!({ "mode": mode, "deck": deck, "enqueuedAt": enqueued_at }))
        };
        let old = [queued(&owners[0], "bo1", now - 60_000), queued(&owners[1], "bo1", now - 50_000)];
        let recent = [queued(&owners[2], "bo1", now - 9_000), queued(&owners[3], "bo1", now - 4_000)];
        let random = [queued(&owners[4], "random", now - 3_000), queued(&owners[5], "random", now - 2_500)];
        let open = queued(&owners[6], "bo1", now - 90_000);
        let gone = queued(&owners[7], "bo1", now - 90_000);
        for row in old.iter().chain(&recent).chain(&random).chain([&open, &gone]) {
            q!(harness, tickets_insert(row));
        }
        for (pair, at) in [(&old, now - 40_000), (&recent, now - 1_000), (&random, now)] {
            assert!(q!(harness, tickets_claim_pair(&pair[0].id, &pair[1].id, &id(), at)));
        }
        q!(harness, tickets_cancel(&gone.id, now));

        let waits_of = |pair: &[Ticket; 2], at: i64| {
            let mut rows: Vec<&Ticket> = pair.iter().collect();
            rows.sort_by(|a, b| a.id.cmp(&b.id));
            rows.into_iter()
                .map(|row| json!({ "mode": row.mode, "waitedMs": at - row.enqueued_at }))
                .collect::<Vec<Value>>()
        };
        let expected: Vec<Value> =
            waits_of(&recent, now - 1_000).into_iter().chain(waits_of(&random, now)).collect();
        let waits: Vec<Value> = q!(harness, tickets_recent_waits(now - 30_000)).iter().map(j).collect();
        assert_eq!(waits, expected);
        let from_recent: Vec<Value> = q!(harness, tickets_recent_waits(now - 1_000)).iter().map(j).collect();
        assert_eq!(from_recent, expected);
        assert_eq!(q!(harness, tickets_recent_waits(now - 60_000)).len(), 6);
        assert!(q!(harness, tickets_recent_waits(now + 1)).is_empty());
    }

    async fn finished(harness: &StoreHarness, p1: &str, p2: &str, ended_at: i64) {
        let match_id = id();
        q!(harness, matches_create(&match_row(&match_id, p1, p2, harness, ended_at)));
        q!(harness, matches_finish(&match_id, ended_at));
        let result: ResultRow = from(json!({
            "matchId": match_id,
            "players": [p1, p2],
            "winnerProfileId": p1,
            "reason": "concede",
            "turns": 4,
            "endedAt": ended_at,
            "ratingBefore": [1000, 1000],
            "ratingAfter": [1000, 1000],
        }));
        q!(harness, results_insert(&result));
    }

    /// R640002: the combined readout answers what the two reads answer, in one
    /// call: the waits of the tickets claimed since the bound and the games that
    /// ended since it, over several bounds. One bound holds tickets with no
    /// games, another an empty ticket window with games in it (the left-join
    /// case); one timeline cannot hold both, so the second phase re-seeds.
    async fn r640002_queue_readout_counts_match_the_two_reads(harness: &StoreHarness) {
        let now = harness.now();

        let empty = q!(harness, queue_readout_counts(now));
        assert!(empty.waits.is_empty(), "{}", harness.name);
        assert_eq!(empty.games, 0, "{}", harness.name);

        let mut owners = Vec::new();
        for _ in 0..10 {
            owners.push(active_profile(harness, None).await);
        }
        let queued = |owner: &Profile, mode: &str, enqueued_at: i64| {
            let deck = if mode == "bo1" { json!(deck_of(harness, 0)) } else { json!([]) };
            ticket(harness, &owner.id, json!({ "mode": mode, "deck": deck, "enqueuedAt": enqueued_at }))
        };
        let old = [queued(&owners[0], "bo1", now - 60_000), queued(&owners[1], "bo1", now - 50_000)];
        let recent = [queued(&owners[2], "bo1", now - 9_000), queued(&owners[3], "bo1", now - 4_000)];
        let random = [queued(&owners[4], "random", now - 3_000), queued(&owners[5], "random", now - 2_500)];
        let late = [queued(&owners[6], "bo1", now - 2_000), queued(&owners[7], "bo1", now - 1_500)];
        let open = queued(&owners[8], "bo1", now - 90_000);
        let gone = queued(&owners[9], "bo1", now - 90_000);
        for row in old.iter().chain(&recent).chain(&random).chain(&late).chain([&open, &gone]) {
            q!(harness, tickets_insert(row));
        }
        for (pair, at) in
            [(&old, now - 40_000), (&recent, now - 1_000), (&random, now - 100), (&late, now - 25)]
        {
            assert!(q!(harness, tickets_claim_pair(&pair[0].id, &pair[1].id, &id(), at)));
        }
        q!(harness, tickets_cancel(&gone.id, now));

        finished(harness, &owners[0].id, &owners[1].id, now - 40_000).await;
        finished(harness, &owners[2].id, &owners[3].id, now - 500).await;
        finished(harness, &owners[4].id, &owners[5].id, now - 50).await;

        // Tickets with no games: the late pair is claimed after the last result ended.
        let tickets_only = q!(harness, queue_readout_counts(now - 30));
        assert_eq!(tickets_only.waits.len(), 2, "{}", harness.name);
        assert_eq!(tickets_only.games, 0, "{}", harness.name);

        for since in [now - 60_000, now - 30_000, now - 750, now - 30, now + 1] {
            let readout = q!(harness, queue_readout_counts(since));
            assert_eq!(readout.waits, q!(harness, tickets_recent_waits(since)), "waits at {since}");
            assert_eq!(readout.games, q!(harness, results_count_since(since)), "games at {since}");
        }

        // An empty ticket window with games in it: the last result ends after the last claim.
        harness.reset().await;
        let now = harness.now();
        let [a, b, c] = active_profiles(harness).await;
        let pair = [queued(&a, "random", now - 3_000), queued(&b, "random", now - 2_500)];
        for row in &pair {
            q!(harness, tickets_insert(row));
        }
        assert!(q!(harness, tickets_claim_pair(&pair[0].id, &pair[1].id, &id(), now - 100)));
        q!(harness, tickets_insert(&queued(&c, "bo1", now - 90_000)));
        finished(harness, &a.id, &b.id, now - 500).await;
        finished(harness, &a.id, &c.id, now - 50).await;

        let games_only = q!(harness, queue_readout_counts(now - 75));
        assert!(games_only.waits.is_empty(), "{}", harness.name);
        assert_eq!(games_only.games, 1, "{}", harness.name);

        for since in [now - 1_000, now - 75, now + 1] {
            let readout = q!(harness, queue_readout_counts(since));
            assert_eq!(readout.waits, q!(harness, tickets_recent_waits(since)), "waits at {since}");
            assert_eq!(readout.games, q!(harness, results_count_since(since)), "games at {since}");
        }
    }

    /// R4446000: a claimed ticket stays, since its match reads its mode from it.
    async fn r4446000_purges_only_the_cancelled_tickets_enqueued_before_the_cutoff(harness: &StoreHarness) {
        let cutoff = harness.now();
        let [queuer, first, second, leaver] = active_profiles(harness).await;
        let old = cutoff - 9_000;

        let queued = ticket(harness, &queuer.id, json!({ "enqueuedAt": old }));
        q!(harness, tickets_insert(&queued));

        let claimers: Vec<Ticket> = [&first, &second]
            .iter()
            .map(|profile| {
                ticket(harness, &profile.id, json!({ "mode": "random", "deck": [], "enqueuedAt": old }))
            })
            .collect();
        for row in &claimers {
            q!(harness, tickets_insert(row));
        }
        let match_id = id();
        assert!(
            q!(harness, tickets_claim_pair(&claimers[0].id, &claimers[1].id, &match_id, cutoff)),
            "{}",
            harness.name
        );
        q!(harness, matches_create(&match_row(&match_id, &first.id, &second.id, harness, cutoff)));

        let mut cancelled = Vec::new();
        for enqueued_at in [cutoff - 1, cutoff, cutoff + 1] {
            let row = ticket(harness, &leaver.id, json!({ "enqueuedAt": enqueued_at }));
            q!(harness, tickets_insert(&row));
            q!(harness, tickets_cancel(&row.id, cutoff));
            cancelled.push(row);
        }

        assert_eq!(q!(harness, tickets_purge(cutoff)), 1, "{}", harness.name);
        assert!(q!(harness, tickets_get(&cancelled[0].id)).is_none(), "{}", harness.name);
        for row in &cancelled[1..] {
            assert_eq!(
                q!(harness, tickets_get(&row.id)).map(|held| held.status),
                Some(TicketStatus::Canceled),
                "{}",
                harness.name
            );
        }
        assert_eq!(q!(harness, tickets_get(&queued.id)), Some(queued.clone()));
        for row in &claimers {
            assert_eq!(
                q!(harness, tickets_get(&row.id)).map(|held| held.status),
                Some(TicketStatus::Matched),
                "{}",
                harness.name
            );
        }
        assert_eq!(j(&q!(harness, matches_mode_of(&match_id))), json!("random"));

        assert_eq!(q!(harness, tickets_purge(cutoff)), 0, "{}", harness.name);
        assert_eq!(q!(harness, tickets_purge(cutoff + 2)), 2, "{}", harness.name);
        assert_eq!(q!(harness, tickets_get(&queued.id)), Some(queued));
        assert!(q!(harness, tickets_get(&claimers[0].id)).is_some());
        assert_eq!(j(&q!(harness, matches_mode_of(&match_id))), json!("random"));
    }

    /// R6370000: a ticket's and a room's format pick, and the format a match was dealt in, read back as
    /// written; a row written without one reads `all` (no format).
    async fn r6370000_keeps_a_ticket_s_and_a_room_s_pick_and_a_match_s_format(harness: &StoreHarness) {
        let [a, b, c] = active_profiles(harness).await;
        let random = ticket(harness, &a.id, json!({ "mode": "random", "deck": [], "format": "random" }));
        let core = ticket(harness, &b.id, json!({ "mode": "random", "deck": [], "format": "core" }));
        let all = ticket(harness, &c.id, json!({ "mode": "random", "deck": [] }));
        for row in [&random, &core, &all] {
            q!(harness, tickets_insert(row));
            assert_eq!(q!(harness, tickets_get(&row.id)), Some(row.clone()), "{}", harness.name);
        }
        assert_eq!(random.format, FormatPick::Random);
        assert_eq!(core.format, FormatPick::Format(jackioh_engine::Format::Core));
        assert_eq!(all.format, FormatPick::All);

        let room = super::rooms::room(
            harness,
            "FGH789",
            &a.id,
            json!({ "mode": "random", "hostDeck": [], "hostFormat": "classic" }),
        );
        assert!(q!(harness, rooms_create(&room)));
        let found = must(q!(harness, rooms_get("FGH789")), "the room");
        assert_eq!(
            found.host_format,
            FormatPick::Format(jackioh_engine::Format::Classic),
            "{}",
            harness.name
        );
        let claimed = must(q!(harness, rooms_claim("FGH789", &b.id, &id(), harness.now())), "the claim");
        assert_eq!(
            claimed.host_format,
            FormatPick::Format(jackioh_engine::Format::Classic),
            "{}",
            harness.name
        );
        let plain = super::rooms::room(harness, "GHJ892", &a.id, json!({ "mode": "random", "hostDeck": [] }));
        assert!(q!(harness, rooms_create(&plain)));
        assert_eq!(must(q!(harness, rooms_get("GHJ892")), "the room").host_format, FormatPick::All);

        let dealt: MatchRow = from(spread(
            j(&match_row(&id(), &a.id, &b.id, harness, harness.now())),
            json!({ "format": "meditative" }),
        ));
        q!(harness, matches_create(&dealt));
        assert_eq!(q!(harness, matches_get(&dealt.id)), Some(dealt.clone()), "{}", harness.name);
        assert_eq!(dealt.format, Some(jackioh_engine::Format::Meditative));
        let every = match_row(&id(), &a.id, &c.id, harness, harness.now());
        q!(harness, matches_create(&every));
        assert_eq!(must(q!(harness, matches_get(&every.id)), "the match").format, None, "{}", harness.name);
    }

    both_stores!(
        r6370000_keeps_a_ticket_s_and_a_room_s_pick_and_a_match_s_format,
        inserts_a_ticket_and_finds_the_profile_s_open_one,
        tickets_open_for_many_match_the_singular,
        r257_keeps_a_ticket_s_mode_and_a_best_of_3_ticket_s_trio_and_counts_the_open_tickets,
        r642_keeps_a_best_of_3_ticket_s_per_deck_portraits_and_absence_stays_absent,
        r1372_r924000_keeps_an_all_random_ticket_s_lean_until_it_is_paired,
        refuses_a_second_open_ticket_for_one_profile,
        cancels_an_open_ticket_and_canceling_twice_is_harmless,
        r9565000_tickets_cancel_says_whether_it_closed_the_ticket,
        claims_a_pair_exactly_once,
        refuses_to_pair_a_ticket_with_itself,
        becomes_a_live_match_once_the_pair_is_claimed_and_the_match_created,
        r1450_reaps_a_pair_s_reservation_claimed_before_the_cutoff_and_lets_both_players_go,
        r890000_discarding_a_claimed_pairs_open_row_unlinks_both_tickets,
        r640002_lists_the_waits_of_tickets_claimed_since_and_no_others,
        r640002_queue_readout_counts_match_the_two_reads,
        r4446000_purges_only_the_cancelled_tickets_enqueued_before_the_cutoff,
    );
}

// Game records for the card statistics (SPEC §9.11, R376–R378)
mod game_records {
    use super::*;

    fn game_record(record_id: &str, partial: Value) -> GameRecord {
        from(spread(
            json!({
                "id": record_id,
                "source": "live",
                "mode": "bo1",
                "patch": "v0.1.1",
                "pilots": { "p1": "human", "p2": "human" },
                "game": {
                    "first": "p1",
                    "winner": "p2",
                    "reason": "concede",
                    "turns": 6,
                    "seats": {
                        "p1": { "deck": ["core-001", "core-002"], "opening": ["core-001"], "drawn": ["core-002"], "played": ["core-001"] },
                        "p2": { "deck": ["core-003"], "opening": ["core-003", "core-t-coin"], "drawn": [], "played": [] },
                    },
                },
            }),
            partial,
        ))
    }

    fn query(value: Value) -> GameRecordQuery {
        from(value)
    }

    /// R1715000: sorts before every id of `mixed_records`, so it heads the fold's queue.
    const UNREADABLE_ID: &str = "a-unreadable";

    /// R376.
    async fn r376_reads_a_match_s_mode_off_its_room_its_queue_tickets_or_its_series(harness: &StoreHarness) {
        let [a, b] = active_profiles(harness).await;
        let now = harness.now();

        for (code, mode) in [("ABC234", "random"), ("BCD345", "bo1")] {
            let room: Room = from(json!({
                "code": code,
                "hostProfileId": a.id,
                "mode": mode,
                "hostDeck": (if mode == "bo1" { deck_of(harness, 0) } else { Vec::new() }),
                "hostTrio": null,
                "catalogVersion": harness.catalog_version,
                "createdAt": now,
                "expiresAt": now + 600_000,
                "guestProfileId": null,
                "matchId": null,
            }));
            q!(harness, rooms_create(&room));
            let room_match = id();
            must(q!(harness, rooms_claim(code, &b.id, &room_match, now)), "the claim");
            q!(harness, matches_create(&match_row(&room_match, &a.id, &b.id, harness, now)));
            assert_eq!(j(&q!(harness, matches_mode_of(&room_match))), json!(mode));
            q!(harness, matches_finish(&room_match, now));
        }

        let tickets: Vec<Ticket> = [&a.id, &b.id]
            .into_iter()
            .map(|profile_id| {
                from(json!({
                    "id": id(),
                    "profileId": profile_id,
                    "rating": 1000,
                    "mode": "random",
                    "deck": [],
                    "trio": null,
                    "catalogVersion": harness.catalog_version,
                    "enqueuedAt": now,
                    "status": "open",
                    "matchId": null,
                }))
            })
            .collect();
        for row in &tickets {
            q!(harness, tickets_insert(row));
        }
        let queue_match = id();
        assert!(q!(harness, tickets_claim_pair(&tickets[0].id, &tickets[1].id, &queue_match, now)));
        q!(harness, matches_create(&match_row(&queue_match, &a.id, &b.id, harness, now)));
        assert_eq!(j(&q!(harness, matches_mode_of(&queue_match))), json!("random"));

        let series_game = id();
        let series: SeriesRow = from(json!({
            "id": id(),
            "sides": [
                { "profileId": a.id, "trio": j(&frozen_trio(harness, Some("Mine"))), "wins": 0, "pick": null },
                { "profileId": b.id, "trio": j(&frozen_trio(harness, Some("Theirs"))), "wins": 0, "pick": null },
            ],
            "catalogVersion": harness.catalog_version,
            "seedBase": "series-seed",
            "status": "playing",
            "games": [{ "gameNo": 2, "matchId": series_game, "slots": [0, 1], "first": "p2", "winner": null, "reason": null }],
            "nextMatchId": series_game,
            "pickDeadline": null,
            "winner": null,
            "endReason": null,
            "ratingBefore": null,
            "ratingAfter": null,
            "createdAt": now,
            "updatedAt": now,
            "endedAt": null,
            "version": 1,
        }));
        q!(harness, series_create(&series));
        q!(harness, matches_create(&match_row(&series_game, &b.id, &a.id, harness, now)));
        assert_eq!(j(&q!(harness, matches_mode_of(&series_game))), json!("bo3"));

        assert!(q!(harness, matches_mode_of(&id())).is_none());
    }

    async fn r376_writes_one_record_per_game_and_refuses_a_second_with_the_same_id(harness: &StoreHarness) {
        let live = game_record(&id(), json!({}));
        assert!(q!(harness, game_records_insert(&live)));
        let again: GameRecord = from(spread(j(&live), json!({ "patch": "v0.2.0" })));
        assert!(!q!(harness, game_records_insert(&again)));
        assert_eq!(
            q!(harness, game_records_list(&query(json!({ "source": "live", "mode": null, "patch": null })))),
            vec![live]
        );
    }

    /// R1367000: a build naming no commit is refused (`game_records_build_check`, 0047).
    async fn r1367000_keeps_a_records_build_and_reads_one_written_without_it(harness: &StoreHarness) {
        let built = game_record(&id(), json!({ "build": { "commit": "0123abc", "aiGeneration": 12 } }));
        let plain = game_record(&id(), json!({}));
        assert_eq!(built.build.as_ref().map(|build| build.ai_generation), Some(Some(12)));
        assert_eq!(plain.build, None);
        assert!(q!(harness, game_records_insert(&built)));
        assert!(q!(harness, game_records_insert(&plain)));
        let mut written = vec![built, plain];
        written.sort_by(|a, b| a.id.cmp(&b.id));
        assert_eq!(
            q!(harness, game_records_list(&query(json!({ "source": "live", "mode": null, "patch": null })))),
            written
        );
        let no_commit = game_record(&id(), json!({ "build": { "commit": "" } }));
        assert!(call!(harness, game_records_insert(&no_commit)).is_err());
    }

    async fn r378_reads_development_records_only_when_asked_and_filters_by_mode_and_patch(
        harness: &StoreHarness,
    ) {
        let records = [
            game_record("a-live", json!({ "mode": "bo1", "patch": "v0.1.1" })),
            game_record("b-live", json!({ "mode": "random", "patch": "v0.2.3" })),
            game_record(
                "dev:c",
                json!({ "source": "dev", "mode": "random", "patch": "v0.2.3", "pilots": { "p1": "ai", "p2": "ai" } }),
            ),
            game_record(
                "dev:d",
                json!({ "source": "dev", "mode": "random", "patch": "v0.1.1", "pilots": { "p1": "ai", "p2": "ai" } }),
            ),
        ];
        for record in records.iter().rev() {
            assert!(q!(harness, game_records_insert(record)));
        }
        async fn ids(harness: &StoreHarness, filter: Value) -> Vec<String> {
            let filter = query(filter);
            ids_of(&q!(harness, game_records_list(&filter)))
        }

        assert_eq!(
            ids(harness, json!({ "source": "live", "mode": null, "patch": null })).await,
            ["a-live", "b-live"]
        );
        assert_eq!(
            ids(harness, json!({ "source": "dev", "mode": null, "patch": null })).await,
            ["dev:c", "dev:d"]
        );
        assert_eq!(
            ids(harness, json!({ "source": "all", "mode": null, "patch": null })).await,
            ["a-live", "b-live", "dev:c", "dev:d"]
        );
        assert_eq!(
            ids(harness, json!({ "source": "all", "mode": "random", "patch": null })).await,
            ["b-live", "dev:c", "dev:d"]
        );
        assert_eq!(
            ids(harness, json!({ "source": "all", "mode": null, "patch": "v0.2.3" })).await,
            ["b-live", "dev:c"]
        );
        assert_eq!(
            ids(harness, json!({ "source": "dev", "mode": "random", "patch": "v0.1.1" })).await,
            ["dev:d"]
        );
        assert!(ids(harness, json!({ "source": "live", "mode": "bo3", "patch": null })).await.is_empty());
        assert_eq!(
            q!(
                harness,
                game_records_list(&query(json!({ "source": "dev", "mode": null, "patch": "v0.2.3" })))
            ),
            vec![records[2].clone()]
        );
    }

    /// R378.
    async fn r378_refuses_a_development_record_under_a_match_id_and_a_live_one_under_a_development_id(
        harness: &StoreHarness,
    ) {
        let dev = json!({ "source": "dev", "pilots": { "p1": "ai", "p2": "ai" } });
        assert!(call!(harness, game_records_insert(&game_record(&id(), dev.clone()))).is_err());
        assert!(call!(harness, game_records_insert(&game_record("dev:forged", json!({})))).is_err());
        assert!(
            q!(harness, game_records_list(&query(json!({ "source": "all", "mode": null, "patch": null }))))
                .is_empty()
        );
    }

    /// Both sources, every mode, two patches, human and AI seats, every result, and one decklist
    /// taken twice in two orders.
    fn mixed_records() -> Vec<GameRecord> {
        let seats = |p1: Value, p2: Value| json!({ "p1": p1, "p2": p2 });
        let seat = |deck: Value, opening: Value, drawn: Value, played: Value, turns: Value| json!({ "deck": deck, "opening": opening, "drawn": drawn, "played": played, "playedTurns": turns });
        let game = |first: &str, winner: &str, seats: Value| json!({ "first": first, "winner": winner, "reason": "hero-death", "turns": 8, "seats": seats });
        let list = json!(["core-001", "core-002", "core-003", "core-004"]);
        let reordered = json!(["core-004", "core-003", "core-002", "core-001"]);
        let other = json!(["core-002", "core-005", "core-006"]);
        vec![
            game_record(
                "m-b",
                json!({ "game": game("p1", "p1", seats(
                    seat(list.clone(), json!(["core-001"]), json!(["core-002"]), json!(["core-001", "core-002"]), json!([1, 3])),
                    seat(other.clone(), json!(["core-005"]), json!([]), json!(["core-005"]), json!([2])),
                )) }),
            ),
            game_record(
                "m-a",
                json!({ "pilots": { "p1": "ai", "p2": "human" }, "game": game("p2", "p2", seats(
                    seat(other.clone(), json!([]), json!(["core-006"]), json!([]), json!([])),
                    seat(reordered.clone(), json!(["core-004"]), json!([]), json!(["core-004"]), json!([2])),
                )) }),
            ),
            game_record(
                "m-c",
                json!({ "mode": "bo3", "game": game("p1", "draw", seats(
                    seat(list.clone(), json!([]), json!([]), json!(["core-003"]), json!([4])),
                    seat(other.clone(), json!([]), json!([]), json!([]), json!([])),
                )) }),
            ),
            game_record(
                "m-d",
                json!({ "mode": "random", "patch": "v0.2.0", "game": game("p2", "p1", seats(
                    seat(other.clone(), json!([]), json!(["core-002"]), json!(["core-002"]), json!([1])),
                    seat(list.clone(), json!([]), json!([]), json!([]), json!([])),
                )) }),
            ),
            game_record(
                "dev:v0.1.1:gather:1",
                json!({ "source": "dev", "mode": "random", "pilots": { "p1": "ai", "p2": "ai" },
                        "game": game("p1", "p2", seats(
                            seat(list.clone(), json!(["core-001"]), json!([]), json!(["core-001"]), json!([1])),
                            seat(other.clone(), json!([]), json!([]), json!([]), json!([])),
                        )) }),
            ),
            game_record(
                "dev:v0.1.1:gather:2",
                json!({ "source": "dev", "mode": "random", "pilots": { "p1": "ai", "p2": "ai" },
                        "game": game("p2", "p1", seats(
                            seat(other, json!([]), json!([]), json!([]), json!([])),
                            seat(list, json!([]), json!(["core-003"]), json!(["core-003"]), json!([2])),
                        )) }),
            ),
        ]
    }

    fn folded(records: &[GameRecord]) -> StatsTotals {
        let mut totals = StatsTotals::default();
        for record in records {
            totals.fold(record, true);
        }
        totals
    }

    /// What `stats_totals_load(&every_total())` answers once folded: no decklists.
    fn loaded(records: &[GameRecord]) -> StatsTotals {
        folded(records).select(GAME_SOURCES, None, None, true)
    }

    fn every_total() -> StatsTotalsQuery {
        StatsTotalsQuery {
            source: SourceFilter::All,
            mode: None,
            patch: None,
            drills: true,
            cards: CardRows::All,
        }
    }

    /// Finished, with a result, a final hash and one logged action unless the flag says otherwise.
    async fn ended_match(
        harness: &StoreHarness,
        (p1, p2): (&str, &str),
        ended_at: i64,
        result: bool,
        hash: bool,
        log: bool,
    ) -> String {
        let match_id = id();
        let now = harness.now();
        q!(harness, matches_create(&match_row(&match_id, p1, p2, harness, now)));
        if log {
            q!(harness, matches_append_actions(&[action_row(&match_id, 1, "p1", "n1", now)]));
        }
        if result {
            let row: ResultRow = from(json!({
                "matchId": match_id,
                "players": [p1, p2],
                "winnerProfileId": p1,
                "reason": "concede",
                "turns": 3,
                "endedAt": ended_at,
                "ratingBefore": [1000, 1000],
                "ratingAfter": [1000, 1000],
            }));
            q!(harness, results_insert(&row));
        }
        q!(harness, matches_finish(&match_id, ended_at));
        if hash {
            q!(harness, matches_record_final_hash(&match_id, "final-hash"));
        }
        match_id
    }

    /// R1596000: no record even an emptied one, in `[ended_after, ended_before)`, earliest first.
    async fn r1596000_lists_the_finished_matches_whose_record_was_never_filed(harness: &StoreHarness) {
        const DAY: i64 = 86_400_000;
        let [a, b] = active_profiles(harness).await;
        let now = harness.now();
        let after = now - 10_000;
        let before = now - 1_000;
        let first = ended_match(harness, (&a.id, &b.id), after, true, true, true).await;
        let second = ended_match(harness, (&a.id, &b.id), before - 1, true, true, true).await;
        let _at_before = ended_match(harness, (&a.id, &b.id), before, true, true, true).await;
        let too_old = ended_match(harness, (&a.id, &b.id), after - 1, true, true, true).await;
        let filed = ended_match(harness, (&a.id, &b.id), after + 1, true, true, true).await;
        q!(harness, game_records_insert(&game_record(&filed, json!({}))));
        let emptied = ended_match(harness, (&a.id, &b.id), after + 2, true, true, true).await;
        q!(harness, game_records_insert(&game_record(&emptied, json!({}))));
        harness.age_game_record(&emptied, 8 * DAY).await;
        let cutoffs: RetentionPurgeInput = from(json!({
            "activationsBefore": now - 30 * DAY,
            "matchActionsEndedBefore": now - 90 * DAY,
            "playTelemetryEndedBefore": now - 365 * DAY,
            "gameRecordsRecordedBefore": now - 7 * DAY,
        }));
        q!(harness, purge_expired(&cutoffs));
        let _no_result = ended_match(harness, (&a.id, &b.id), after + 3, false, true, true).await;
        let _no_hash = ended_match(harness, (&a.id, &b.id), after + 4, true, false, true).await;
        let _no_log = ended_match(harness, (&a.id, &b.id), after + 5, true, true, false).await;
        let live = id();
        q!(harness, matches_create(&match_row(&live, &a.id, &b.id, harness, now)));
        q!(harness, matches_append_actions(&[action_row(&live, 1, "p1", "n1", now)]));

        assert_eq!(q!(harness, game_records_unfiled(after, before)), vec![first.clone(), second.clone()]);
        assert_eq!(q!(harness, game_records_unfiled(0, before)), vec![too_old, first, second]);
    }

    /// R10638000: the unranked games with a record, of a day, by pair and by player; and a match marked as left out,
    /// which the refile never lists.
    async fn r10638000_both_stores_count_mark_and_skip_alike(harness: &StoreHarness) {
        let [a, b] = active_profiles(harness).await;
        let [c, _] = active_profiles(harness).await;
        let (from_at, until) = (harness.now() - 10_000, harness.now() - 1_000);
        let counted = async |match_id: &str, players: (&str, &str)| {
            let found = q!(harness, game_records_counted(match_id, players, from_at, until));
            (found.pair, found.first, found.second)
        };
        let mut ids = Vec::new();
        for (players, ended_at) in [
            ((&a.id, &b.id), from_at),
            ((&b.id, &a.id), until - 1),
            ((&a.id, &c.id), from_at + 1),
            ((&a.id, &b.id), from_at - 1),
            ((&a.id, &b.id), until),
        ] {
            let match_id = ended_match(harness, (players.0, players.1), ended_at, true, true, true).await;
            q!(harness, game_records_insert(&game_record(&match_id, json!({}))));
            ids.push(match_id);
        }
        let ranked = id();
        let mut row = match_row(&ranked, &a.id, &b.id, harness, harness.now());
        row.ranked = Some(true);
        q!(harness, matches_create(&row));
        q!(harness, matches_finish(&ranked, from_at + 2));
        q!(harness, game_records_insert(&game_record(&ranked, json!({}))));
        let arena = id();
        let arena_row = ArenaMatchRow {
            match_id: arena.clone(),
            kind: ArenaKind::Arena,
            seats: (
                Some(ArenaSeat { token_id: id(), owner_id: a.id.clone() }),
                Some(ArenaSeat { token_id: id(), owner_id: b.id.clone() }),
            ),
            house_bot_id: None,
            created_at: from_at,
            finished_at: None,
        };
        let players = (a.id.clone(), b.id.clone());
        q!(harness, bot_arena_matches_insert(&arena_row, &players, "test"));
        q!(harness, matches_create(&match_row(&arena, &a.id, &b.id, harness, harness.now())));
        q!(harness, matches_finish(&arena, from_at + 2));
        q!(harness, game_records_insert(&game_record(&arena, json!({}))));
        let left_out = ended_match(harness, (&a.id, &b.id), from_at + 3, true, true, true).await;

        assert_eq!(counted(&left_out, (&a.id, &b.id)).await, (2, 3, 2));
        assert_eq!(counted(&left_out, (&b.id, &a.id)).await, (2, 2, 3));
        assert_eq!(counted(&ids[0], (&a.id, &b.id)).await, (1, 2, 1), "not the match itself");
        assert_eq!(counted(&left_out, ("", &c.id)).await, (0, 0, 1), "a deleted account");

        assert_eq!(q!(harness, game_records_unfiled(from_at, until)), vec![left_out.clone()]);
        assert!(!q!(harness, game_records_left_out(&left_out)));
        for reason in ["pair", "network"] {
            q!(harness, game_records_leave_out(&left_out, reason));
        }
        assert!(q!(harness, game_records_left_out(&left_out)));
        assert_eq!(q!(harness, game_records_unfiled(from_at, until)), Vec::<String>::new());
    }

    /// R10375001: the edition a match of the mode froze reads back, and with it R10375002: the match is no
    /// one's to file for the card statistics, nor a sample of what people wear.
    async fn r10375001_r10375002_a_jlore_jlards_match_keeps_its_edition_and_no_statistic_lists_it(
        harness: &StoreHarness,
    ) {
        let [a, b] = active_profiles(harness).await;
        let now = harness.now();
        let ended_at = now - 5_000;
        let loadout = Loadout::defaults();
        let mut listed = Vec::new();
        for edition in [None, Some(1)] {
            let match_id = id();
            let mut row = match_row(&match_id, &a.id, &b.id, harness, now);
            row.jlards_edition = edition;
            row.loadouts = Some((loadout.clone(), loadout.clone()));
            if edition.is_some() {
                row.decks = Default::default();
            }
            q!(harness, matches_create(&row));
            assert_eq!(q!(harness, matches_get(&match_id)), Some(row));
            q!(harness, matches_append_actions(&[action_row(&match_id, 1, "p1", "n1", ended_at)]));
            let result: ResultRow = from(json!({
                "matchId": match_id,
                "players": [a.id, b.id],
                "winnerProfileId": a.id,
                "reason": if edition.is_some() { "valor" } else { "concede" },
                "turns": 3,
                "endedAt": ended_at,
                "ratingBefore": [1000, 1000],
                "ratingAfter": [1000, 1000],
            }));
            q!(harness, results_insert(&result));
            q!(harness, matches_finish(&match_id, ended_at));
            q!(harness, matches_record_final_hash(&match_id, "final-hash"));
            if edition.is_none() {
                listed.push(match_id);
            }
        }
        assert_eq!(q!(harness, game_records_unfiled(0, now)), listed);
        assert_eq!(q!(harness, matches_loadout_samples(0)).len(), 2, "the duel's two seats alone");
    }

    /// R1044000: in the transaction that writes it.
    async fn r1044000_folds_each_record_written_once_and_reads_every_report_the_records_give(
        harness: &StoreHarness,
    ) {
        let records = mixed_records();
        assert!(q!(harness, game_records_insert(&records[0])));
        assert!(q!(harness, game_records_insert(&records[1])));
        let mut batch: Vec<GameRecord> = records[2..].to_vec();
        batch.push(records[2].clone());
        let written = q!(harness, game_records_insert_batch(&batch));
        assert_eq!(written, [true, true, true, true, false]);
        assert_eq!(q!(harness, game_records_insert_batch(&records)), vec![false; records.len()]);

        let expected = folded(&records);
        assert_eq!(q!(harness, stats_totals_load(&every_total())), loaded(&records));
        for source in [SourceFilter::Live, SourceFilter::Dev, SourceFilter::All] {
            for mode in [None, Some(GameMode::Bo1), Some(GameMode::Random)] {
                for patch in [None, Some("v0.1.1".to_string())] {
                    let query = StatsTotalsQuery {
                        source,
                        mode,
                        patch: patch.clone(),
                        drills: false,
                        cards: CardRows::All,
                    };
                    let totals = q!(harness, stats_totals_load(&query));
                    assert_eq!(
                        totals,
                        expected.select(&sources_of(source), mode, patch.as_deref(), false),
                        "{query:?}"
                    );
                    for pilot in [PilotFilter::Human, PilotFilter::Ai, PilotFilter::Unified] {
                        let filter = CardStatsFilter { source, mode, patch: patch.clone(), pilot };
                        assert_eq!(
                            card_stats_of(&totals, &filter),
                            card_stats(&records, &filter),
                            "{filter:?}"
                        );
                    }
                }
            }
        }
        let lists = q!(harness, stats_decklists("v0.1.1"));
        assert_eq!(lists, expected.decklists("v0.1.1"));
        assert_eq!(lists.len(), 2);
        assert_eq!(lists[0].first.record, "m-a");
        assert_eq!(lists[0].games, 2);
        assert!(q!(harness, stats_decklists("v9")).is_empty());
    }

    /// R2089000: Created cards share the deck cards' rows, tokens among them; none without them.
    async fn r2089000_folds_the_created_figures_and_loads_them_as_the_records_give(harness: &StoreHarness) {
        let mut records = mixed_records();
        let deck = json!(["core-001", "core-002"]);
        records.push(game_record(
            "m-f",
            json!({ "game": { "first": "p1", "winner": "p1", "reason": "hero-death", "turns": 6, "seats": {
                "p1": { "deck": deck, "opening": ["core-001"], "drawn": [], "played": ["core-001"],
                        "createdUsed": [{ "card": "core-t-rush", "turn": 3, "radiant": true }],
                        "createdUnused": ["core-t-rush"] },
                "p2": { "deck": deck, "opening": [], "drawn": [], "played": [],
                        "createdUnused": ["core-t-coin"] },
            } } }),
        ));
        assert_eq!(q!(harness, game_records_insert_batch(&records)), vec![true; records.len()]);
        let totals = q!(harness, stats_totals_load(&every_total()));
        assert_eq!(totals, loaded(&records));
        let filter = CardStatsFilter {
            source: SourceFilter::Live,
            mode: None,
            patch: None,
            pilot: PilotFilter::Unified,
        };
        let report = card_stats_of(&totals, &filter);
        assert_eq!(report, card_stats(&records, &filter));
        let created: Vec<&str> = report.created.iter().map(|stats| stats.card.as_str()).collect();
        assert_eq!(created, ["core-t-coin", "core-t-rush"]);
        assert!(report.cards.iter().all(|stats| !stats.card.starts_with("core-t-")));
        let rush = &report.created[1];
        assert_eq!((rush.created_played.games, rush.created_played_radiant.games), (1, 1));
        assert_eq!(rush.created_not_played.games, 0);
        let before = mixed_records();
        assert_eq!(report.cards.len(), card_stats(&before, &filter).cards.len());
        assert!(card_stats(&before, &filter).created.is_empty());
    }

    /// R4672003: inside each card's stats, a second record adding to the first.
    async fn r4672003_folds_the_choices_and_loads_them_as_the_records_give(harness: &StoreHarness) {
        let mut records = mixed_records();
        let deck = json!(["core-001", "core-002"]);
        let made_by = json!({ "card": "core-001", "radiant": false });
        for (id, winner) in [("m-g", "p1"), ("m-h", "p2")] {
            records.push(game_record(
                id,
                json!({ "game": { "first": "p1", "winner": winner, "reason": "hero-death", "turns": 6, "seats": {
                    "p1": { "deck": deck, "opening": ["core-001"], "drawn": [], "played": ["core-001", "core-002"],
                            "playedRadiant": [true, false],
                            "playedVariants": [{ "modes": ["one"] }, { "x": 2 }],
                            "createdUsed": [{ "card": "core-t-rush", "turn": 3, "radiant": false, "source": made_by }],
                            "createdUnused": ["core-t-rush", "core-t-coin"],
                            "createdUnusedSources": [made_by, null],
                            "picks": [{ "source": made_by, "offered": ["core-003", "core-004"], "picked": ["core-004"] }] },
                    "p2": { "deck": deck, "opening": [], "drawn": [], "played": [] },
                } } }),
            ));
        }
        assert_eq!(q!(harness, game_records_insert_batch(&records)), vec![true; records.len()]);
        let totals = q!(harness, stats_totals_load(&every_total()));
        assert_eq!(totals, loaded(&records));
        let filter = CardStatsFilter {
            source: SourceFilter::Live,
            mode: None,
            patch: None,
            pilot: PilotFilter::Unified,
        };
        let report = card_stats_of(&totals, &filter);
        assert_eq!(report, card_stats(&records, &filter));
        let cards: Vec<&str> = report.choices.iter().map(|row| row.card.as_str()).collect();
        assert_eq!(cards, ["core-001", "core-002"]);
        let one = &report.choices[0].choices;
        let split = |radiant: (i32, i32), normal: (i32, i32)| FaceTally {
            radiant: Tally { games: radiant.0, wins: radiant.1, draws: 0 },
            normal: Tally { games: normal.0, wins: normal.1, draws: 0 },
        };
        assert_eq!(one.variants["one"], split((2, 1), (0, 0)));
        assert_eq!(one.outputs["core-t-rush"], split((0, 0), (2, 1)));
        assert_eq!(one.outputs.len(), 1, "The Coin names no maker");
        assert_eq!(one.offers["core-003"].offered, split((0, 0), (2, 1)));
        assert_eq!(one.offers["core-003"].picked, FaceTally::default());
        assert_eq!(one.offers["core-004"].picked, split((0, 0), (2, 1)));
        assert_eq!(report.choices[1].choices.variants["X=2"], split((0, 0), (2, 1)));
        assert!(card_stats(&mixed_records(), &filter).choices.is_empty());
    }

    /// R4673001: `turns` and `co` per face, beside the card's own; without face flags, neither.
    async fn r4673001_keeps_each_faces_drills_and_loads_them_as_the_records_give(harness: &StoreHarness) {
        let deck = json!(["core-001", "core-002", "core-003"]);
        let faced = |id: &str, winner: &str, radiant: Value, turns: Value| {
            game_record(
                id,
                json!({ "game": { "first": "p1", "winner": winner, "reason": "hero-death", "turns": 6, "seats": {
                    "p1": { "deck": deck, "opening": ["core-001", "core-002"], "drawn": [],
                            "played": ["core-001", "core-002"], "playedTurns": turns, "playedRadiant": radiant },
                    "p2": { "deck": deck, "opening": ["core-001"], "drawn": [], "played": ["core-001"],
                            "playedTurns": [3] },
                } } }),
            )
        };
        let first = vec![
            faced("m-face-1", "p1", json!([true, false]), json!([2, 2])),
            faced("m-face-2", "p2", json!([false, false]), json!([3, 4])),
        ];
        let mut second = mixed_records();
        second.push(faced("m-face-3", "p1", json!([true, true]), json!([2, 5])));
        assert_eq!(q!(harness, game_records_insert_batch(&first)), vec![true; first.len()]);
        assert_eq!(q!(harness, game_records_insert_batch(&second)), vec![true; second.len()]);
        let records: Vec<GameRecord> = first.into_iter().chain(second).collect();
        let totals = q!(harness, stats_totals_load(&every_total()));
        assert_eq!(totals, loaded(&records));

        let mut card = CardTotal::new("core-001");
        for cards in totals.cards.values() {
            if let Some(total) = cards.get("core-001") {
                card.add(total);
            }
        }
        let game = |games: i64, wins: i64| DrillCount { games, wins };
        let (radiant, normal) = (card.radiant.get().unwrap(), card.normal.get().unwrap());
        assert_eq!(radiant.turns.get(&2), Some(&game(2, 2)));
        assert_eq!(normal.turns.get(&3), Some(&game(1, 0)));
        assert_eq!(radiant.co.get("core-003"), Some(&game(2, 2)));
        assert_eq!(normal.co.get("core-002"), Some(&game(1, 0)));
        assert!(card.turns[&3].games > normal.turns[&3].games);
        let lean = q!(harness, stats_totals_load(&StatsTotalsQuery { drills: false, ..every_total() }));
        assert!(
            lean.cards
                .values()
                .flat_map(|cards| cards.values())
                .all(|total| total.radiant.is_empty() && total.normal.is_empty() && total.turns.is_empty())
        );
    }

    /// R1044000: by `game_records_fold_pending`, in id order.
    async fn r1044000_folds_the_records_written_before_the_totals_once_a_batch_at_a_time(
        harness: &StoreHarness,
    ) {
        let records = mixed_records();
        assert_eq!(q!(harness, game_records_insert_batch(&records)), vec![true; records.len()]);
        harness.forget_game_record_folds().await;
        assert_eq!(q!(harness, stats_totals_load(&every_total())), StatsTotals::default());

        let mut sorted = records.clone();
        sorted.sort_by(|a, b| a.id.cmp(&b.id));
        assert_eq!(q!(harness, game_records_fold_pending(2)).folded, 2);
        assert_eq!(q!(harness, stats_totals_load(&every_total())), loaded(&sorted[..2]));
        assert_eq!(q!(harness, game_records_fold_pending(100)).folded, records.len() - 2);
        assert_eq!(q!(harness, game_records_fold_pending(100)).folded, 0);
        assert_eq!(q!(harness, stats_totals_load(&every_total())), loaded(&records));
        assert_eq!(q!(harness, stats_decklists("v0.1.1")), folded(&records).decklists("v0.1.1"));
    }

    /// R1044001: the kept id means the game is never written or folded again; an unfolded record
    /// keeps its detail.
    async fn r1044001_the_purge_empties_a_folded_records_detail_past_its_cutoff_and_keeps_its_id(
        harness: &StoreHarness,
    ) {
        let records = mixed_records();
        assert_eq!(q!(harness, game_records_insert_batch(&records)), vec![true; records.len()]);
        const DAY: i64 = 86_400_000;
        let now = harness.now();
        harness.age_game_record("m-a", 8 * DAY).await;
        harness.age_game_record("dev:v0.1.1:gather:1", 8 * DAY).await;
        let cutoffs: RetentionPurgeInput = from(json!({
            "activationsBefore": now - 30 * DAY,
            "matchActionsEndedBefore": now - 90 * DAY,
            "playTelemetryEndedBefore": now - 365 * DAY,
            "gameRecordsRecordedBefore": now - 7 * DAY,
        }));
        let purged = q!(harness, purge_expired(&cutoffs));
        assert_eq!(j(&purged)["gameRecords"], json!(2));
        let held =
            q!(harness, game_records_list(&query(json!({ "source": "all", "mode": null, "patch": null }))));
        assert_eq!(ids_of(&held), ["dev:v0.1.1:gather:2", "m-b", "m-c", "m-d"]);
        assert_eq!(q!(harness, stats_totals_load(&every_total())), loaded(&records));
        assert_eq!(q!(harness, game_records_insert_batch(&records)), vec![false; records.len()]);
        assert_eq!(q!(harness, game_records_fold_pending(100)).folded, 0);
        assert_eq!(q!(harness, stats_totals_load(&every_total())), loaded(&records));

        harness.reset().await;
        assert!(q!(harness, game_records_insert(&records[0])));
        harness.forget_game_record_folds().await;
        harness.age_game_record(&records[0].id, 8 * DAY).await;
        assert_eq!(j(&q!(harness, purge_expired(&cutoffs)))["gameRecords"], json!(0));
        assert_eq!(q!(harness, game_records_fold_pending(100)).folded, 1);
        assert_eq!(j(&q!(harness, purge_expired(&cutoffs)))["gameRecords"], json!(1));
        assert_eq!(q!(harness, stats_totals_load(&every_total())), loaded(&records[..1]));
    }

    /// The store reads its totals in no order.
    fn sorted(mut report: GameReport) -> GameReport {
        report.groups.sort_by(|a, b| (&a.patch, a.mode, a.source).cmp(&(&b.patch, b.mode, b.source)));
        report
    }

    /// R1994000: once R1044001's purge has emptied its detail.
    async fn r1994000_a_records_game_figures_read_the_same_once_the_purge_empties_its_detail(
        harness: &StoreHarness,
    ) {
        let mut records = mixed_records();
        // p2 went first and won at the turn cap; R1256000's six counts per seat.
        let seat = |deck: &str, counts: [i32; 6]| {
            let [fatigue_draws, fatigue_damage, traps_set, traps_fired, switches, upgrades] = counts;
            json!({ "deck": [deck], "opening": [], "drawn": [], "played": [],
                    "fatigueDraws": fatigue_draws, "fatigueDamage": fatigue_damage, "trapsSet": traps_set,
                    "trapsFired": traps_fired, "positionSwitches": switches, "radiantUpgrades": upgrades })
        };
        records.push(game_record(
            "m-e",
            json!({ "game": { "first": "p2", "winner": "p2", "reason": "turn-cap", "turns": 12, "seats": {
                "p1": seat("core-001", [2, 3, 1, 1, 2, 0]),
                "p2": seat("core-002", [0, 0, 2, 0, 1, 1]),
            } } }),
        ));
        assert_eq!(q!(harness, game_records_insert_batch(&records)), vec![true; records.len()]);
        let filters = [SourceFilter::Live, SourceFilter::All].map(|source| CardStatsFilter {
            source,
            mode: None,
            patch: None,
            pilot: PilotFilter::Unified,
        });
        let figures = |totals: &StatsTotals| -> Vec<GameReport> {
            filters.iter().map(|filter| sorted(game_figures_of(totals, filter))).collect()
        };
        let expected: Vec<GameReport> =
            filters.iter().map(|filter| sorted(game_report(&records, filter))).collect();
        assert!(expected[1].groups.iter().any(|group| group.figures.counted == 1), "m-e's counts are read");
        assert_eq!(figures(&q!(harness, stats_totals_load(&every_total()))), expected);

        const DAY: i64 = 86_400_000;
        let now = harness.now();
        harness.age_game_record("m-a", 8 * DAY).await;
        harness.age_game_record("m-e", 8 * DAY).await;
        let cutoffs: RetentionPurgeInput = from(json!({
            "activationsBefore": now - 30 * DAY,
            "matchActionsEndedBefore": now - 90 * DAY,
            "playTelemetryEndedBefore": now - 365 * DAY,
            "gameRecordsRecordedBefore": now - 7 * DAY,
        }));
        assert_eq!(j(&q!(harness, purge_expired(&cutoffs)))["gameRecords"], json!(2));
        let held =
            q!(harness, game_records_list(&query(json!({ "source": "all", "mode": null, "patch": null }))));
        assert_eq!(ids_of(&held), ["dev:v0.1.1:gather:1", "dev:v0.1.1:gather:2", "m-b", "m-c", "m-d"]);
        assert_eq!(figures(&q!(harness, stats_totals_load(&every_total()))), expected);
    }

    /// R1715000: marked folded, detail emptied, counted nowhere, answered.
    async fn r1715000_sets_an_unreadable_record_aside_and_folds_every_record_behind_it(
        harness: &StoreHarness,
    ) {
        let records = mixed_records();
        assert_eq!(q!(harness, game_records_insert_batch(&records)), vec![true; records.len()]);
        harness.forget_game_record_folds().await;
        harness.plant_unreadable_game_record(UNREADABLE_ID).await;
        let message = parse_game_record(&unreadable_game_record_detail(UNREADABLE_ID))
            .expect_err("an unreadable detail")
            .message;
        let mut sorted = records.clone();
        sorted.sort_by(|a, b| a.id.cmp(&b.id));

        assert_eq!(
            q!(harness, game_records_fold_pending(2)),
            FoldedRecords {
                folded: 1,
                unreadable: vec![UnreadableGameRecord { id: UNREADABLE_ID.into(), message }],
            }
        );
        assert_eq!(q!(harness, stats_totals_load(&every_total())), loaded(&sorted[..1]));
        assert_eq!(
            q!(harness, game_records_fold_pending(100)),
            FoldedRecords { folded: records.len() - 1, unreadable: Vec::new() }
        );
        assert_eq!(q!(harness, game_records_fold_pending(100)), FoldedRecords::default());
        assert_eq!(q!(harness, stats_totals_load(&every_total())), loaded(&records));
        let held =
            q!(harness, game_records_list(&query(json!({ "source": "all", "mode": null, "patch": null }))));
        assert_eq!(ids_of(&held), ids_of(&sorted));
        assert_eq!(
            q!(harness, game_records_insert_batch(&[game_record(UNREADABLE_ID, json!({}))])),
            vec![false]
        );
        assert_eq!(q!(harness, stats_totals_load(&every_total())), loaded(&records));
    }

    /// R1976000: the claim and the counts land together; repeats in the batch are left out.
    async fn r1976000_folds_a_batch_once_with_no_record_and_leaves_out_the_ids_the_table_holds(
        harness: &StoreHarness,
    ) {
        let records = mixed_records();
        let batch = "a".repeat(64);
        assert_eq!(q!(harness, game_records_insert_batch(&records[..2])), vec![true, true]);
        let mut file: Vec<GameRecord> = records.clone();
        file.push(records[4].clone());
        assert_eq!(
            q!(harness, game_record_batch_fold(&batch, &file)),
            Some(BatchFolded { folded: records.len() - 2, left_out: 3 })
        );
        assert_eq!(q!(harness, stats_totals_load(&every_total())), loaded(&records));
        assert_eq!(q!(harness, game_record_batch_fold(&batch, &records[2..3])), None);
        assert_eq!(q!(harness, stats_totals_load(&every_total())), loaded(&records));
        let held =
            q!(harness, game_records_list(&query(json!({ "source": "all", "mode": null, "patch": null }))));
        let mut written = records[..2].to_vec();
        written.sort_by(|a, b| a.id.cmp(&b.id));
        assert_eq!(ids_of(&held), ids_of(&written));
        assert!(call!(harness, game_record_batch_fold("not-a-sha", &records)).is_err());
        assert_eq!(q!(harness, stats_totals_load(&every_total())), loaded(&records));
    }

    /// R4965000: Postgres files each row as it arrives; the fake files the whole read.
    async fn r4965000_a_filed_read_keeps_what_filing_the_whole_read_keeps(harness: &StoreHarness) {
        let records = mixed_records();
        assert_eq!(q!(harness, game_records_insert_batch(&records)), vec![true; records.len()]);
        let whole = folded(&records).select(GAME_SOURCES, None, None, false);
        let filing = CardFiling {
            versions: ["v0.1.1", "v0.2.0", "v0.2.3"].map(str::to_string).into_iter().collect(),
            kept_from: 2,
            kept_to: 2,
            also_kept: Vec::new(),
            folded: whole
                .cards
                .values()
                .flat_map(|cards| cards.keys())
                .map(|card| (card.clone(), vec![(0, 1)]))
                .collect(),
        };
        for cards in [CardRows::None, CardRows::Merged, CardRows::Filed(filing)] {
            let query = StatsTotalsQuery { cards: cards.clone(), drills: false, ..every_total() };
            assert_eq!(
                q!(harness, stats_totals_load(&query)),
                file_card_totals(whole.clone(), &cards),
                "{cards:?}"
            );
        }
    }

    /// #5129: the patches the every-patch read test folds a record on.
    const SCAN_PATCHES: [&str; 5] = ["v0.1.1", "v0.2.0", "v0.2.3", "v0.3.0", "v0.3.1"];

    /// R5174000: a filing that folds no play version keeps its kept run and the versions beside it.
    async fn r5174000_a_read_of_the_kept_run_keeps_what_filing_the_whole_read_keeps(harness: &StoreHarness) {
        let records: Vec<GameRecord> = SCAN_PATCHES
            .iter()
            .enumerate()
            .map(|(n, patch)| game_record(&format!("m-run-{n}"), json!({ "patch": patch })))
            .collect();
        assert_eq!(q!(harness, game_records_insert_batch(&records)), vec![true; records.len()]);
        let whole = folded(&records).select(GAME_SOURCES, None, None, false);
        let cards = CardRows::Filed(CardFiling {
            versions: SCAN_PATCHES[..4].iter().map(|patch| patch.to_string()).collect(),
            kept_from: 1,
            kept_to: 2,
            also_kept: vec![SCAN_PATCHES[4].to_string()],
            folded: IndexMap::new(),
        });
        assert_eq!(cards.patches(), Some(["v0.2.0", "v0.2.3", "v0.3.1"].map(str::to_string).to_vec()));
        let query = StatsTotalsQuery { cards: cards.clone(), drills: false, ..every_total() };
        let read = q!(harness, stats_totals_load(&query));
        let patches: IndexSet<&str> = read.cards.keys().map(|key| key.patch.as_str()).collect();
        assert_eq!(patches, IndexSet::from(["v0.2.0", "v0.2.3", "v0.3.1"]), "{}", harness.name);
        assert_eq!(read, file_card_totals(whole, &cards), "{}", harness.name);
    }

    /// #5129: `kept_snapshot`'s read (R3067000) scans the totals once, however many patches:
    /// staging upserts scatter each patch's rows, so a read a patch at a time timed /stats out.
    /// R5366000: it reads `card_tallies`, never `card_totals` (drills alone). Postgres counts a
    /// transaction's scans (`pg_stat_xact_user_tables`); the fake has no table.
    async fn r5366000_the_every_patch_read_goes_over_the_tallies_once_and_never_the_card_totals(
        harness: &StoreHarness,
    ) {
        let records: Vec<GameRecord> = SCAN_PATCHES
            .iter()
            .enumerate()
            .map(|(n, patch)| game_record(&format!("m-scan-{n}"), json!({ "patch": patch })))
            .collect();
        assert_eq!(q!(harness, game_records_insert_batch(&records)), vec![true; records.len()]);

        let mut tx =
            harness.db.begin(None).await.unwrap_or_else(|error| panic!("{}: begin: {error}", harness.name));
        let totals = tx
            .stats_totals_load(&StatsTotalsQuery { drills: false, ..every_total() })
            .await
            .unwrap_or_else(|error| panic!("{}: stats_totals_load: {error}", harness.name));
        assert_eq!(totals, folded(&records).select(GAME_SOURCES, None, None, false), "{}", harness.name);
        let patches: IndexSet<&str> = totals.cards.keys().map(|key| key.patch.as_str()).collect();
        assert_eq!(patches.len(), SCAN_PATCHES.len(), "{}: {patches:?}", harness.name);
        if let Tx::Pg(t) = &mut tx {
            for (table, expected) in [("card_tallies", 1), ("card_totals", 0)] {
                let scans: i64 = sqlx::query_scalar(
                    "select coalesce(seq_scan, 0) + coalesce(idx_scan, 0) from pg_stat_xact_user_tables
                      where schemaname = 'public' and relname = $1::text",
                )
                .bind(table)
                .fetch_one(&mut **t)
                .await
                .expect("the transaction's scans of the table");
                assert_eq!(
                    scans, expected,
                    "reading every patch's totals scanned {table} {scans} times: read card_tallies once, as one \
                     stream (#4989), not a patch at a time, and card_totals only for the drills (R5366000)"
                );
            }
        }
        tx.commit().await.unwrap_or_else(|error| panic!("{}: commit: {error}", harness.name));
    }

    /// R5366000: three patches, both modes, every result, an AI seat, and every tally: Radiant
    /// (R1147000, R5054000), Created and makers (R2089000, R4672003), a variant, a roll, a pick
    /// (R4707001), and turn rows (R4552001, R4552002).
    fn tallies_records() -> Vec<GameRecord> {
        let made_by = json!({ "card": "core-001", "radiant": true });
        let rush = json!({ "card": "core-t-rush", "maker": "core-001" });
        let mut records = Vec::new();
        for patch in ["v0.1.1", "v0.1.2", "v0.2.0"] {
            for n in 0..4_i64 {
                let pilots = if n == 3 {
                    json!({ "p1": "human", "p2": "ai" })
                } else {
                    json!({ "p1": "human", "p2": "human" })
                };
                let winner = ["p1", "p2", "draw", "p1"][usize::try_from(n).expect("a small index")];
                let rolled = json!([{ "kind": "effect", "card": "core-002", "picked": [1], "labels": [format!("Gain {n}")], "of": 10 }]);
                records.push(game_record(
                    &format!("m-tally-{patch}-{n}"),
                    json!({
                        "mode": if n % 2 == 0 { "bo1" } else { "random" },
                        "patch": patch,
                        "pilots": pilots,
                        "game": {
                            "first": if n % 2 == 0 { "p1" } else { "p2" },
                            "winner": winner,
                            "reason": "hero-death",
                            "turns": 8,
                            "seats": {
                                "p1": {
                                    "deck": ["core-001", "core-002", "core-003"],
                                    "opening": ["core-001"],
                                    "drawn": ["core-002"],
                                    "played": ["core-001", "core-002"],
                                    "playedTurns": [1, 3],
                                    "playedRadiant": [n % 2 == 0, false],
                                    "heldRadiant": ["core-001"],
                                    "playedVariants": [{ "modes": ["one"] }, { "rolled": rolled }],
                                    "createdUsed": [{ "card": "core-t-rush", "turn": 3, "radiant": n == 1, "source": made_by }],
                                    "createdUnused": ["core-t-rush", "core-t-coin"],
                                    "createdUnusedSources": [made_by, null],
                                    "picks": [{ "source": made_by, "offered": ["core-003", "core-004"], "picked": ["core-004"] }],
                                    "swingTurns": [
                                        { "turn": 1, "eval": 0, "facing": ["core-005"] },
                                        { "turn": 3, "eval": 1_500_000 * (n - 1), "acting": ["core-001", rush], "facing": ["core-005"] },
                                        { "turn": 5, "eval": -400_000 - 10_000 * n, "acting": [rush] },
                                    ],
                                },
                                "p2": {
                                    "deck": ["core-005", "core-006"],
                                    "opening": [],
                                    "drawn": ["core-005"],
                                    "played": ["core-005"],
                                    "playedTurns": [2],
                                    "heldRadiant": [],
                                    "swingTurns": [
                                        { "turn": 2, "eval": 0, "acting": ["core-005"] },
                                        { "turn": 4, "eval": 250_000 * n },
                                    ],
                                },
                            },
                        },
                    }),
                ));
            }
        }
        records
    }

    /// R5366000: merged across patches too (R1583000's play rates).
    async fn r5366000_folds_into_the_tallies_and_reads_back_every_total_the_records_give(
        harness: &StoreHarness,
    ) {
        let records = tallies_records();
        let (first, second): (Vec<GameRecord>, Vec<GameRecord>) = records
            .iter()
            .cloned()
            .partition(|record| record.id.ends_with("-0") || record.id.ends_with("-1"));
        for batch in [&first, &second] {
            assert_eq!(q!(harness, game_records_insert_batch(batch)), vec![true; batch.len()]);
        }
        let totals = q!(harness, stats_totals_load(&every_total()));
        assert_eq!(totals, loaded(&records));
        let whole = folded(&records).select(GAME_SOURCES, None, None, false);
        let lean = StatsTotalsQuery { drills: false, ..every_total() };
        assert_eq!(q!(harness, stats_totals_load(&lean)), whole);
        let merged = StatsTotalsQuery { cards: CardRows::Merged, ..lean };
        assert_eq!(q!(harness, stats_totals_load(&merged)), file_card_totals(whole, &CardRows::Merged));

        let stats: Vec<&CardStats> =
            totals.cards.values().flat_map(|cards| cards.values()).map(|total| &total.stats).collect();
        assert!(stats.iter().any(|stats| stats.swing.get().is_some()), "a swing tally");
        assert!(stats.iter().any(|stats| stats.created_swing.get().is_some()), "a Created swing tally");
        assert!(stats.iter().any(|stats| stats.choices.get().is_some()), "choices");
        assert!(stats.iter().any(|stats| stats.seen_radiant.games > 0), "seen Radiant");
        assert!(stats.iter().any(|stats| stats.created_played.games > 0), "a Created play");
        let key = TotalsKey {
            patch: "v0.1.2".to_string(),
            source: GameSource::Live,
            mode: GameMode::Bo1,
            pilot: Pilot::Human,
        };
        let choices = totals.cards[&key]["core-002"].stats.choices.get().expect("core-002's choices");
        let labels: Vec<&str> = choices
            .rolled
            .values()
            .flat_map(|group| group.outcomes.values())
            .filter_map(|outcome| outcome.label.as_deref())
            .collect();
        assert_eq!(labels, ["Gain 2"]);
    }

    /// R5366000: no scan, one key probe per row written (`pg_stat_xact_user_tables`). No fake table.
    async fn r5366000_a_fold_reads_no_row_of_the_tallies_back(harness: &StoreHarness) {
        let records = tallies_records();
        let (first, rest) = records.split_at(records.len() / 2);
        assert_eq!(q!(harness, game_records_insert_batch(first)), vec![true; first.len()]);
        const COUNTS: &str = "select coalesce(seq_scan, 0), coalesce(idx_scan, 0), n_tup_ins, n_tup_upd
                                from pg_stat_xact_user_tables
                               where schemaname = 'public' and relname = 'card_tallies'";
        let mut tx =
            harness.db.begin(None).await.unwrap_or_else(|error| panic!("{}: begin: {error}", harness.name));
        let mut before = None;
        if let Tx::Pg(t) = &mut tx {
            let counts: (i64, i64, i64, i64) = sqlx::query_as(COUNTS)
                .fetch_one(&mut **t)
                .await
                .expect("the transaction's counts of card_tallies");
            before = Some(counts);
        }
        let written = tx
            .game_records_insert_batch(rest)
            .await
            .unwrap_or_else(|error| panic!("{}: game_records_insert_batch: {error}", harness.name));
        assert_eq!(written, vec![true; rest.len()]);
        if let (Tx::Pg(t), Some((scans, probes, inserted, updated))) = (&mut tx, before) {
            let after: (i64, i64, i64, i64) = sqlx::query_as(COUNTS)
                .fetch_one(&mut **t)
                .await
                .expect("the transaction's counts of card_tallies");
            let (scans, probes, inserted, updated) =
                (after.0 - scans, after.1 - probes, after.2 - inserted, after.3 - updated);
            assert_eq!(scans, 0, "the fold scanned card_tallies");
            assert!(updated > 0, "the fold added to no row it had written before");
            assert_eq!(
                probes,
                inserted + updated,
                "the fold read card_tallies beyond its upsert's own key checks ({inserted} inserted, {updated} \
                 updated)"
            );
        }
        tx.commit().await.unwrap_or_else(|error| panic!("{}: commit: {error}", harness.name));
        assert_eq!(q!(harness, stats_totals_load(&every_total())), loaded(&records));
    }

    /// R5366000: migration 0106's back-fill: tallies written back into `card_totals.stats`,
    /// `card_tallies` emptied, 0106 run again. One transaction, rolled back; not on the fake.
    async fn r5366000_the_back_fill_moves_every_total_the_records_folded_before_it(harness: &StoreHarness) {
        let Db::Pg(..) = &harness.db else {
            return;
        };
        let records = tallies_records();
        assert_eq!(q!(harness, game_records_insert_batch(&records)), vec![true; records.len()]);
        let migration = jackioh_server::db::migrate::MIGRATIONS
            .iter()
            .find(|(file, _)| *file == "0106_card_tallies.sql")
            .map(|(_, text)| *text)
            .expect("migration 0106");
        let engine = folded(&records);
        let mut columns: [Vec<String>; 6] = Default::default();
        for (key, cards) in &engine.cards {
            for (card, total) in cards {
                columns[0].push(key.patch.clone());
                columns[1].push(j(&key.source).as_str().expect("a source").to_string());
                columns[2].push(j(&key.mode).as_str().expect("a mode").to_string());
                columns[3].push(j(&key.pilot).as_str().expect("a pilot").to_string());
                columns[4].push(card.clone());
                columns[5].push(serde_json::to_string(&total.stats).expect("a total's stats as JSON"));
            }
        }
        let rows = columns[0].len();
        let mut tx =
            harness.db.begin(None).await.unwrap_or_else(|error| panic!("{}: begin: {error}", harness.name));
        let Tx::Pg(t) = &mut tx else {
            panic!("a Postgres store begins a Postgres transaction");
        };
        sqlx::raw_sql("set local role none; alter table public.card_totals add column stats jsonb")
            .execute(&mut **t)
            .await
            .expect("card_totals.stats, as before 0106");
        let [patches, sources, modes, pilots, cards, stats] = columns;
        let moved = sqlx::query(
            "update public.card_totals c set stats = k.stats::jsonb
               from unnest($1::text[], $2::text[], $3::text[], $4::text[], $5::text[], $6::text[])
                 as k(patch, source, mode, pilot, card, stats)
              where c.patch = k.patch and c.source = k.source and c.mode = k.mode
                and c.pilot = k.pilot and c.card = k.card",
        )
        .bind(patches)
        .bind(sources)
        .bind(modes)
        .bind(pilots)
        .bind(cards)
        .bind(stats)
        .execute(&mut **t)
        .await
        .expect("each card's stats");
        assert_eq!(usize::try_from(moved.rows_affected()).ok(), Some(rows));
        sqlx::raw_sql("truncate public.card_tallies").execute(&mut **t).await.expect("empty card_tallies");
        sqlx::raw_sql(sqlx::AssertSqlSafe(migration))
            .execute(&mut **t)
            .await
            .expect("migration 0106 over the stats");
        let stats_column: i64 = sqlx::query_scalar(
            "select count(*) from pg_attribute
              where attrelid = 'public.card_totals'::regclass and attname = 'stats' and not attisdropped",
        )
        .fetch_one(&mut **t)
        .await
        .expect("card_totals' columns");
        assert_eq!(stats_column, 0, "0106 left card_totals.stats");
        let drilled = tx
            .stats_totals_load(&every_total())
            .await
            .unwrap_or_else(|error| panic!("{}: stats_totals_load: {error}", harness.name));
        assert_eq!(drilled, loaded(&records));
        let lean = tx
            .stats_totals_load(&StatsTotalsQuery { drills: false, ..every_total() })
            .await
            .unwrap_or_else(|error| panic!("{}: stats_totals_load: {error}", harness.name));
        assert_eq!(lean, engine.select(GAME_SOURCES, None, None, false));
        drop(tx);
    }

    /// R5364000 (migration 0105): keyed by catalog version alone; a second write replaces it; the
    /// clear drops all. A fold of a record moves the generation by one; a fold of none does not.
    async fn r5364000_stored_answers_round_trip_and_every_fold_moves_the_generation(harness: &StoreHarness) {
        let answer = |key: &str, generation: i64, build: Option<&str>, body: &[u8]| StatsAnswerRow {
            key: key.to_string(),
            generation,
            catalog_version: "v0.7.0".to_string(),
            build: build.map(str::to_string),
            built_at: 1_700_000_000_000 + generation,
            body: body.to_vec(),
        };
        assert_eq!(q!(harness, stats_totals_generation()), 0);
        let cards = answer("cards?mode=all&face=all", 0, None, b"{\"cards\":[]}");
        let games = answer("games?mode=all", 0, Some(&"c".repeat(40)), &[0, 159, 146, 150, 255]);
        q!(harness, stats_answers_put(&[cards.clone(), games.clone()]));
        assert_eq!(q!(harness, stats_answers_get(&cards.key, "v0.7.0")), Some(cards.clone()));
        assert_eq!(q!(harness, stats_answers_get(&games.key, "v0.7.0")), Some(games.clone()));
        assert_eq!(q!(harness, stats_answers_get(&cards.key, "v0.6.9")), None);
        assert_eq!(q!(harness, stats_answers_get("play-rates", "v0.7.0")), None);
        let again = answer(&cards.key, 3, Some("abc1234"), b"{\"cards\":[1]}");
        q!(harness, stats_answers_put(std::slice::from_ref(&again)));
        assert_eq!(q!(harness, stats_answers_get(&cards.key, "v0.7.0")), Some(again));

        let records = mixed_records();
        assert_eq!(q!(harness, game_records_insert_batch(&records[..2])), vec![true, true]);
        assert_eq!(q!(harness, stats_totals_generation()), 1);
        assert_eq!(q!(harness, game_records_insert_batch(&records[..2])), vec![false, false]);
        assert_eq!(q!(harness, stats_totals_generation()), 1, "a write of no record moved the generation");
        let batch = "b".repeat(64);
        assert!(q!(harness, game_record_batch_fold(&batch, &records[2..])).is_some());
        assert_eq!(q!(harness, stats_totals_generation()), 2);
        assert_eq!(q!(harness, game_record_batch_fold(&batch, &records[2..])), None);
        let held = "d".repeat(64);
        assert_eq!(
            q!(harness, game_record_batch_fold(&held, &records[..2])),
            Some(BatchFolded { folded: 0, left_out: 2 })
        );
        assert_eq!(
            q!(harness, stats_totals_generation()),
            2,
            "a batch that folded nothing moved the generation"
        );
        harness.forget_game_record_folds().await;
        assert_eq!(q!(harness, game_records_fold_pending(100)).folded, 2);
        assert_eq!(q!(harness, stats_totals_generation()), 3);
        assert_eq!(q!(harness, game_records_fold_pending(100)).folded, 0);
        assert_eq!(q!(harness, stats_totals_generation()), 3);

        q!(harness, stats_answers_clear());
        assert_eq!(q!(harness, stats_answers_get(&cards.key, "v0.7.0")), None);
        assert_eq!(q!(harness, stats_answers_get(&games.key, "v0.7.0")), None);
    }

    /// R5368000: every version with games, so the roll-up's windows open at every major and patch.
    fn roll_up_history() -> Vec<PatchStep> {
        [
            ("v0.1.0", PatchTier::Major),
            ("v0.1.0b", PatchTier::Micro),
            ("v0.1.1", PatchTier::Patch),
            ("v0.1.1b", PatchTier::Micro),
            ("v0.2.0", PatchTier::Major),
            ("v0.2.0b", PatchTier::Micro),
            ("v0.2.1", PatchTier::Patch),
            ("v0.2.2", PatchTier::Patch),
            ("v0.3.0", PatchTier::Major),
            ("v0.3.1", PatchTier::Patch),
            ("v0.3.1b", PatchTier::Micro),
            ("v0.3.2", PatchTier::Patch),
        ]
        .into_iter()
        .map(|(version, tier)| PatchStep { version: version.to_string(), tier, plays: Vec::new() })
        .collect()
    }

    /// R5368000: core-001's first ends at a patch and its second opens at a micro; core-003's opens
    /// at a major.
    fn roll_up_plays(history: &[PatchStep]) -> Vec<PlayVersion> {
        let span = |card: &str, from: usize, to: usize| PlayVersion {
            id: format!("{card}@{}", history[from].version),
            card: card.to_string(),
            name: card.to_string(),
            versions: history[from..=to].iter().map(|step| step.version.clone()).collect(),
            live: to + 1 == history.len(),
            iteration: 1,
            iteration_letters: String::new(),
        };
        vec![
            span("core-001", 0, 2),
            span("core-001", 3, 11),
            span("core-002", 0, 11),
            span("core-003", 0, 7),
            span("core-003", 8, 11),
        ]
    }

    /// R5368000: a live Best-of-1, a live Best-of-3 against an AI and a dev run a version, with
    /// co-plays, a swing tally, a variant, a roll and the token coin. The first dev run holds core-009,
    /// which has no play version.
    fn roll_up_records(history: &[PatchStep]) -> Vec<GameRecord> {
        let rolled =
            json!([{ "kind": "effect", "card": "core-002", "picked": [1], "labels": ["Gain 1"], "of": 10 }]);
        let mut records = Vec::new();
        for (at, step) in history.iter().enumerate() {
            let version = step.version.as_str();
            let sign = if at % 2 == 0 { 1 } else { -1 };
            records.push(game_record(
                &format!("m-{version}-bo1"),
                json!({ "patch": version, "game": {
                    "first": "p1", "winner": if at % 3 == 0 { "p2" } else { "p1" }, "reason": "hero-death", "turns": 8,
                    "seats": {
                        "p1": {
                            "deck": ["core-001", "core-002", "core-003"], "opening": ["core-001"], "drawn": ["core-002"],
                            "played": ["core-001", "core-002"], "playedTurns": [1, 3],
                            "playedRadiant": [at % 2 == 0, false],
                            "playedVariants": [{ "modes": ["one"] }, { "rolled": rolled }],
                            "swingTurns": [
                                { "turn": 1, "eval": 0, "facing": ["core-003"] },
                                { "turn": 3, "eval": sign * 1_500_000, "acting": ["core-001"], "facing": ["core-003"] },
                            ],
                        },
                        "p2": {
                            "deck": ["core-002", "core-003"], "opening": ["core-003", "core-t-coin"], "drawn": [],
                            "played": ["core-003"], "playedTurns": [2],
                            "createdUnused": ["core-t-coin"], "createdUnusedSources": [null],
                        },
                    },
                } }),
            ));
            records.push(game_record(
                &format!("m-{version}-bo3"),
                json!({ "patch": version, "mode": "bo3", "pilots": { "p1": "human", "p2": "ai" }, "game": {
                    "first": "p2", "winner": if at % 4 == 1 { "draw" } else { "p1" }, "reason": "hero-death", "turns": 6,
                    "seats": {
                        "p1": {
                            "deck": ["core-002", "core-003"], "opening": ["core-002"], "drawn": ["core-003"],
                            "played": ["core-003"], "playedTurns": [2],
                        },
                        "p2": {
                            "deck": ["core-001", "core-003"], "opening": ["core-001"], "drawn": [],
                            "played": ["core-001"], "playedTurns": [1],
                        },
                    },
                } }),
            ));
            let dev_deck =
                if at == 0 { json!(["core-001", "core-009"]) } else { json!(["core-001", "core-003"]) };
            records.push(game_record(
                &format!("dev:{version}:gather:1"),
                json!({ "source": "dev", "mode": "random", "patch": version, "pilots": { "p1": "ai", "p2": "ai" }, "game": {
                    "first": "p1", "winner": "p2", "reason": "hero-death", "turns": 8,
                    "seats": {
                        "p1": {
                            "deck": dev_deck, "opening": [dev_deck[1].clone()], "drawn": [],
                            "played": [dev_deck[1].clone()], "playedTurns": [1],
                        },
                        "p2": {
                            "deck": ["core-002", "core-003"], "opening": [], "drawn": ["core-002"],
                            "played": ["core-002"], "playedTurns": [4],
                        },
                    },
                } }),
            ));
        }
        records
    }

    fn without(mut totals: StatsTotals, card: &str) -> StatsTotals {
        for cards in totals.cards.values_mut() {
            cards.shift_remove(card);
        }
        totals.cards.retain(|_, cards| !cards.is_empty());
        totals
    }

    /// R5368000: each card's breakdowns alone (`thin_stats`).
    fn thinned(mut totals: StatsTotals) -> StatsTotals {
        for cards in totals.cards.values_mut() {
            for total in cards.values_mut() {
                total.stats = thin_stats(&total.stats);
            }
        }
        totals
    }

    /// R5368000: at `rolled`'s versions, breakdowns alone (`thin_stats`).
    fn thinned_at(mut totals: StatsTotals, rolled: &[String]) -> StatsTotals {
        for (key, cards) in &mut totals.cards {
            if !rolled.contains(&key.patch) {
                continue;
            }
            for (card, total) in cards.iter_mut() {
                *total = CardTotal { stats: thin_stats(&total.stats), ..CardTotal::new(card) };
            }
        }
        totals
    }

    /// SPEC §11 R5368000: every read stays as it was (but a token's play rates, which no play version
    /// files). A dev account's older patch, and a read of every total under its own patch, read
    /// each rolled version without swing tallies and choices. A second roll moves nothing, a kept
    /// version is refused, and a record folded later under a rolled version is rolled up once.
    async fn r5368000_a_roll_up_answers_every_read_as_before_and_folds_nothing_twice(harness: &StoreHarness) {
        let history = roll_up_history();
        let plays = roll_up_plays(&history);
        let mut records = roll_up_records(&history);
        assert_eq!(q!(harness, game_records_insert_batch(&records)), vec![true; records.len()]);
        let games_only = StatsTotalsQuery { cards: CardRows::None, drills: false, ..every_total() };
        let current = "v0.3.2";
        let filing_now = |records: &StatsTotals| snapshot_filing(&history, records, &plays, current);
        let records_before = q!(harness, stats_totals_load(&games_only));
        let filing = filing_now(&records_before);
        assert_eq!(filing.kept_from, 4, "the kept run begins at v0.2.0");
        let rolled: Vec<String> = filing.versions.iter().take(filing.kept_from).cloned().collect();

        let kept = CardFiling { folded: IndexMap::new(), ..filing.clone() };
        let older = CardFiling {
            kept_from: 0,
            kept_to: 2,
            also_kept: Vec::new(),
            folded: IndexMap::new(),
            ..filing.clone()
        };
        let reads: Vec<(&str, StatsTotalsQuery, bool)> = vec![
            (
                "the kept run",
                StatsTotalsQuery { cards: CardRows::Filed(kept), drills: false, ..every_total() },
                false,
            ),
            (
                "the play versions folded",
                StatsTotalsQuery { cards: CardRows::Filed(filing.clone()), drills: false, ..every_total() },
                false,
            ),
            (
                "the play versions folded, with the drills",
                StatsTotalsQuery { cards: CardRows::Filed(filing.clone()), ..every_total() },
                false,
            ),
            (
                "the play rates' merged read",
                StatsTotalsQuery {
                    source: SourceFilter::Live,
                    cards: CardRows::Merged,
                    drills: false,
                    ..every_total()
                },
                false,
            ),
            (
                "an older patch's reach",
                StatsTotalsQuery { cards: CardRows::Filed(older), drills: false, ..every_total() },
                true,
            ),
            (
                "a rolled version by name",
                StatsTotalsQuery { patch: Some("v0.1.1".to_string()), drills: false, ..every_total() },
                true,
            ),
            (
                "the current patch's drills",
                StatsTotalsQuery { patch: Some(current.to_string()), ..every_total() },
                false,
            ),
            ("the records and game totals", games_only.clone(), false),
            ("every total under its own patch", every_total(), false),
        ];
        let mut before = Vec::new();
        for (what, query, _) in &reads {
            let read = q!(harness, stats_totals_load(query));
            assert!(
                *what == "the records and game totals" || !read.cards.is_empty(),
                "{}: {what} reads no card total",
                harness.name
            );
            before.push(read);
        }
        assert_eq!(
            before[1],
            file_card_totals(
                folded(&records).select(GAME_SOURCES, None, None, false),
                &CardRows::Filed(filing.clone())
            ),
            "{}",
            harness.name
        );
        let rolled_stats: Vec<&CardStats> = before[1]
            .cards
            .iter()
            .filter(|(key, _)| rolled.contains(&key.patch))
            .flat_map(|(_, cards)| cards.values())
            .map(|total| &total.stats)
            .collect();
        assert!(
            rolled_stats.iter().any(|stats| stats.swing.get().is_some()),
            "a rolled play version's swing tally"
        );
        assert!(
            rolled_stats.iter().any(|stats| stats.choices.get().is_some()),
            "a rolled play version's choices"
        );
        let has_coin = |read: &StatsTotals| {
            read.cards
                .iter()
                .any(|(key, cards)| rolled.contains(&key.patch) && cards.contains_key("core-t-coin"))
        };
        assert!(has_coin(&before[5]), "the coin's row at a rolled version");
        let answers_as_before = |after: &[StatsTotals], when: &str| {
            for (((what, _, thin), was), now) in reads.iter().zip(&before).zip(after) {
                let (was, now) = match *what {
                    "the play rates' merged read" => {
                        (without(was.clone(), "core-t-coin"), without(now.clone(), "core-t-coin"))
                    }
                    "every total under its own patch" => (thinned_at(was.clone(), &rolled), now.clone()),
                    _ if *thin => (thinned(was.clone()), now.clone()),
                    _ => (was.clone(), now.clone()),
                };
                assert_eq!(now, was, "{}: {what} {when}", harness.name);
            }
        };

        assert_eq!(q!(harness, stats_card_patches_held(&rolled)), rolled, "{}", harness.name);
        for version in &rolled {
            let moved = q!(harness, stats_totals_roll_up(version, &filing));
            assert!(moved > 0, "{}: {version} moved no row", harness.name);
        }
        assert_eq!(q!(harness, stats_card_patches_held(&rolled)), Vec::<String>::new(), "{}", harness.name);
        let mut after = Vec::new();
        for (_, query, _) in &reads {
            after.push(q!(harness, stats_totals_load(query)));
        }
        answers_as_before(&after, "after the roll-up");
        assert!(has_coin(&after[5]), "the coin's thin row");
        for card in ["core-t-coin", "core-009"] {
            assert!(
                after[8].cards.iter().any(|(key, cards)| key.patch == "v0.1.0" && cards.contains_key(card)),
                "{}: {card}'s row at v0.1.0, under its own patch",
                harness.name
            );
        }

        for version in &rolled {
            assert_eq!(
                q!(harness, stats_totals_roll_up(version, &filing)),
                0,
                "{}: {version} rolled up twice",
                harness.name
            );
        }
        assert!(call!(harness, stats_totals_roll_up("v0.2.0", &filing)).is_err());
        assert!(call!(harness, stats_totals_roll_up("v9.9.9", &filing)).is_err());
        let mut again = Vec::new();
        for (_, query, _) in &reads {
            again.push(q!(harness, stats_totals_load(query)));
        }
        answers_as_before(&again, "after a second roll-up");

        let late = game_record("m-late-v0.1.1", json!({ "patch": "v0.1.1" }));
        assert!(q!(harness, game_records_insert(&late)));
        records.push(late);
        let records_after = q!(harness, stats_totals_load(&games_only));
        assert_eq!(filing_now(&records_after), filing, "the late record moves no run");
        let expected = file_card_totals(
            folded(&records).select(GAME_SOURCES, None, None, false),
            &CardRows::Filed(filing.clone()),
        );
        assert_eq!(
            q!(harness, stats_totals_load(&reads[1].1)),
            expected,
            "{}: the late record, before its roll-up",
            harness.name
        );
        assert_eq!(
            q!(harness, stats_card_patches_held(&rolled)),
            vec!["v0.1.1".to_string()],
            "{}",
            harness.name
        );
        assert!(q!(harness, stats_totals_roll_up("v0.1.1", &filing)) > 0);
        assert_eq!(q!(harness, stats_totals_roll_up("v0.1.1", &filing)), 0);
        assert_eq!(
            q!(harness, stats_totals_load(&reads[1].1)),
            expected,
            "{}: the late record, rolled up",
            harness.name
        );
        assert_eq!(
            q!(harness, stats_totals_load(&reads[5].1)),
            thinned(folded(&records).select(GAME_SOURCES, None, Some("v0.1.1"), false)),
            "{}: the late record's thin row",
            harness.name
        );
    }

    /// SPEC §11 R8150001: a store's development rows, rolled versions and a batch among them, written as
    /// statistics files, answer every development read as the store does, and leave the live games behind.
    async fn r8150001_the_seeded_files_answer_every_development_read_as_the_store_does(
        harness: &StoreHarness,
    ) {
        let history = roll_up_history();
        let plays = roll_up_plays(&history);
        let records = roll_up_records(&history);
        assert_eq!(q!(harness, game_records_insert_batch(&records)), vec![true; records.len()]);
        let games_only = StatsTotalsQuery { cards: CardRows::None, drills: false, ..every_total() };
        let filing =
            snapshot_filing(&history, &q!(harness, stats_totals_load(&games_only)), &plays, "v0.3.2");
        let rolled: Vec<String> = filing.versions.iter().take(filing.kept_from).cloned().collect();
        for version in &rolled {
            assert!(q!(harness, stats_totals_roll_up(version, &filing)) > 0, "{}: {version}", harness.name);
        }
        let batch = "e".repeat(64);
        let late = game_record(
            "dev:v0.3.2:gather:late",
            json!({ "source": "dev", "mode": "random", "patch": "v0.3.2", "pilots": { "p1": "ai", "p2": "ai" } }),
        );
        assert_eq!(
            q!(harness, game_record_batch_fold(&batch, std::slice::from_ref(&late))),
            Some(BatchFolded { folded: 1, left_out: 0 })
        );

        let rows = q!(harness, stats_rows_export(GameSource::Dev));
        assert!(rows.totals.records.keys().all(|key| key.source == GameSource::Dev), "{}", harness.name);
        assert!(rows.totals.cards.keys().all(|key| key.source == GameSource::Dev), "{}", harness.name);
        assert!(!rows.thin.is_empty() && !rows.rollups.is_empty(), "{}: the rolled rows", harness.name);
        assert_eq!(rows.batches.get(&batch), Some(&1), "{}", harness.name);
        let tables = StatsTables {
            totals: rows.totals,
            rollups: rows.rollups,
            thin: rows.thin,
            batches: rows.batches,
            generation: 1,
        };
        let dir = std::env::temp_dir().join(format!("jackioh-seed-{}", uuid::Uuid::new_v4()));
        tables.write_dir(&dir).expect("the files are written");
        let at = StatsFilesAt::Dir(dir.clone());
        let older = CardFiling {
            kept_from: 0,
            kept_to: 2,
            also_kept: Vec::new(),
            folded: IndexMap::new(),
            ..filing.clone()
        };
        let reads = vec![
            every_total(),
            games_only,
            StatsTotalsQuery { cards: CardRows::Filed(filing.clone()), drills: false, ..every_total() },
            StatsTotalsQuery { cards: CardRows::Filed(filing.clone()), ..every_total() },
            StatsTotalsQuery { cards: CardRows::Filed(older), drills: false, ..every_total() },
            StatsTotalsQuery { cards: CardRows::Merged, drills: false, ..every_total() },
            StatsTotalsQuery { patch: Some("v0.1.1".to_string()), drills: false, ..every_total() },
            StatsTotalsQuery { patch: Some("v0.3.2".to_string()), ..every_total() },
            StatsTotalsQuery { mode: Some(GameMode::Random), ..every_total() },
        ];
        for read in reads {
            let dev = StatsTotalsQuery { source: SourceFilter::Dev, ..read };
            let from_files = at.read(&dev).await.expect("the files read");
            assert_eq!(from_files, q!(harness, stats_totals_load(&dev)), "{}: {dev:?}", harness.name);
            let every = StatsTotalsQuery { source: SourceFilter::All, ..dev.clone() };
            assert_eq!(
                at.read(&every).await.expect("the files read"),
                from_files,
                "{}: the live games stay behind",
                harness.name
            );
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    both_stores!(
        r376_reads_a_match_s_mode_off_its_room_its_queue_tickets_or_its_series,
        r376_writes_one_record_per_game_and_refuses_a_second_with_the_same_id,
        r1367000_keeps_a_records_build_and_reads_one_written_without_it,
        r378_reads_development_records_only_when_asked_and_filters_by_mode_and_patch,
        r378_refuses_a_development_record_under_a_match_id_and_a_live_one_under_a_development_id,
        r1044000_folds_each_record_written_once_and_reads_every_report_the_records_give,
        r1044000_folds_the_records_written_before_the_totals_once_a_batch_at_a_time,
        r1044001_the_purge_empties_a_folded_records_detail_past_its_cutoff_and_keeps_its_id,
        r1596000_lists_the_finished_matches_whose_record_was_never_filed,
        r10638000_both_stores_count_mark_and_skip_alike,
        r10375001_r10375002_a_jlore_jlards_match_keeps_its_edition_and_no_statistic_lists_it,
        r1715000_sets_an_unreadable_record_aside_and_folds_every_record_behind_it,
        r1976000_folds_a_batch_once_with_no_record_and_leaves_out_the_ids_the_table_holds,
        r1994000_a_records_game_figures_read_the_same_once_the_purge_empties_its_detail,
        r2089000_folds_the_created_figures_and_loads_them_as_the_records_give,
        r4672003_folds_the_choices_and_loads_them_as_the_records_give,
        r4673001_keeps_each_faces_drills_and_loads_them_as_the_records_give,
        r4965000_a_filed_read_keeps_what_filing_the_whole_read_keeps,
        r5174000_a_read_of_the_kept_run_keeps_what_filing_the_whole_read_keeps,
        r5366000_the_every_patch_read_goes_over_the_tallies_once_and_never_the_card_totals,
        r5364000_stored_answers_round_trip_and_every_fold_moves_the_generation,
        r5366000_folds_into_the_tallies_and_reads_back_every_total_the_records_give,
        r5366000_a_fold_reads_no_row_of_the_tallies_back,
        r5366000_the_back_fill_moves_every_total_the_records_folded_before_it,
        r5368000_a_roll_up_answers_every_read_as_before_and_folds_nothing_twice,
        r8150001_the_seeded_files_answer_every_development_read_as_the_store_does,
    );
}

// Results (SPEC §2.5, §9.5)
mod results {
    use super::*;

    async fn writes_one_result_per_match_and_refuses_a_second(harness: &StoreHarness) {
        let [a, b] = active_profiles(harness).await;
        let match_id = id();
        q!(harness, matches_create(&match_row(&match_id, &a.id, &b.id, harness, harness.now())));

        let row: ResultRow = from(json!({
            "matchId": match_id,
            "players": [a.id, b.id],
            "winnerProfileId": a.id,
            "reason": "concede",
            "turns": 7,
            "endedAt": harness.now(),
            "ratingBefore": [1000, 1000],
            "ratingAfter": [1016, 984],
        }));
        q!(harness, results_insert(&row));
        assert_eq!(q!(harness, results_get_by_match(&match_id)), Some(row.clone()));
        // `api/results.rs` retries on it, so it must arrive typed.
        let refused = must(call!(harness, results_insert(&row)).err(), "the second result's refusal");
        assert!(matches!(refused, StoreError::Duplicate { .. }), "{refused}");
    }

    async fn records_a_draw_as_a_null_winner(harness: &StoreHarness) {
        let [a, b] = active_profiles(harness).await;
        let match_id = id();
        q!(harness, matches_create(&match_row(&match_id, &a.id, &b.id, harness, harness.now())));
        let row: ResultRow = from(json!({
            "matchId": match_id,
            "players": [a.id, b.id],
            "winnerProfileId": null,
            "reason": "match-ceiling",
            "turns": 0,
            "endedAt": harness.now(),
            "ratingBefore": [1000, 1000],
            "ratingAfter": [1000, 1000],
        }));
        q!(harness, results_insert(&row));
        assert!(
            j(&must(q!(harness, results_get_by_match(&match_id)), "the result"))["winnerProfileId"].is_null()
        );
    }

    async fn returns_null_for_a_match_that_has_not_ended(harness: &StoreHarness) {
        assert!(q!(harness, results_get_by_match(&id())).is_none());
    }

    /// R1843005, R1843004: `voted-out` win and loss, `both-voted-out` a draw each, `fled` the fleer's
    /// win and a draw, `fled-decisive` the fleer's win and the other's loss.
    async fn r1843004_the_new_endings_are_results_and_count_for_each_side(harness: &StoreHarness) {
        let [a, b] = active_profiles(harness).await;
        let endings = [
            ("voted-out", Some(a.id.clone())),
            ("both-voted-out", None),
            ("fled", Some(a.id.clone())),
            ("fled-decisive", Some(a.id.clone())),
        ];
        for (reason, winner) in endings {
            let match_id = id();
            q!(harness, matches_create(&match_row(&match_id, &a.id, &b.id, harness, harness.now())));
            let row: ResultRow = from(json!({
                "matchId": match_id,
                "players": [a.id, b.id],
                "winnerProfileId": winner,
                "reason": reason,
                "turns": 12,
                "endedAt": harness.now(),
                "ratingBefore": [1000, 1000],
                "ratingAfter": [1000, 1000],
            }));
            q!(harness, results_insert(&row));
            assert_eq!(q!(harness, results_get_by_match(&match_id)), Some(row), "{reason}");
        }
        assert_eq!(j(&q!(harness, results_record_for(&a.id))), json!({ "wins": 3, "losses": 0, "draws": 1 }));
        assert_eq!(j(&q!(harness, results_record_for(&b.id))), json!({ "wins": 0, "losses": 2, "draws": 2 }));
    }

    /// #4712: Postgres sums one count per seat.
    async fn the_record_counts_each_result_once_from_either_seat(harness: &StoreHarness) {
        let [a, b, c] = active_profiles(harness).await;
        let games = [
            ((&a.id, &b.id), Some(&a.id), "concede"),
            ((&b.id, &a.id), Some(&a.id), "hero-death"),
            ((&b.id, &a.id), Some(&b.id), "concede"),
            ((&a.id, &c.id), Some(&c.id), "hero-death"),
            ((&c.id, &a.id), None, "match-ceiling"),
            ((&c.id, &a.id), Some(&c.id), "fled"),
            ((&a.id, &b.id), None, "both-voted-out"),
        ];
        for ((p1, p2), winner, reason) in games {
            let match_id = id();
            q!(harness, matches_create(&match_row(&match_id, p1, p2, harness, harness.now())));
            let row: ResultRow = from(json!({
                "matchId": match_id,
                "players": [p1, p2],
                "winnerProfileId": winner,
                "reason": reason,
                "turns": 7,
                "endedAt": harness.now(),
                "ratingBefore": [1000, 1000],
                "ratingAfter": [1000, 1000],
            }));
            q!(harness, results_insert(&row));
        }
        for (profile, record) in [
            (&a, json!({ "wins": 2, "losses": 2, "draws": 3 })),
            (&b, json!({ "wins": 1, "losses": 2, "draws": 1 })),
            (&c, json!({ "wins": 2, "losses": 0, "draws": 1 })),
        ] {
            assert_eq!(j(&q!(harness, results_record_for(&profile.id))), record, "{}", harness.name);
        }
        let none = active_profile(harness, None).await;
        assert_eq!(
            j(&q!(harness, results_record_for(&none.id))),
            json!({ "wins": 0, "losses": 0, "draws": 0 })
        );
    }

    both_stores!(
        writes_one_result_per_match_and_refuses_a_second,
        records_a_draw_as_a_null_winner,
        returns_null_for_a_match_that_has_not_ended,
        r1843004_the_new_endings_are_results_and_count_for_each_side,
        the_record_counts_each_result_once_from_either_seat,
    );
}

// The ranked ladder (SPEC §9.12, R603–R612)
mod ranked {
    use super::*;

    fn glicko(rating: f64) -> Glicko {
        from(json!({ "rating": rating, "deviation": 350, "volatility": 0.06 }))
    }

    fn season(id: &str, at: i64) -> Season {
        from(json!({ "id": id, "patchVersion": format!("{id}.1"), "startedAt": at }))
    }

    fn rank_row(harness: &StoreHarness, season_id: &str, profile_id: &str, over: Value) -> SeasonRank {
        from(spread(j(&fresh_rank(season_id, profile_id, harness.now())), over))
    }

    fn rated_game(
        harness: &StoreHarness,
        game_id: &str,
        season_id: &str,
        p1: &Profile,
        p2: &Profile,
        over: Value,
    ) -> RatedGameRow {
        from(spread(
            json!({
                "id": game_id,
                "kind": "match",
                "seasonId": season_id,
                "patchVersion": "v0.1.1",
                "catalogVersion": harness.catalog_version,
                "sides": [
                    {
                        "profileId": p1.id,
                        "botId": null,
                        "pilot": "human",
                        "before": j(&glicko(1000.0)),
                        "after": j(&glicko(1016.0)),
                        "rankBefore": null,
                        "rankAfter": { "tier": "rotten", "division": 3, "pips": 2, "pipsPerDivision": 5, "floor": "rotten" },
                    },
                    {
                        "profileId": p2.id,
                        "botId": null,
                        "pilot": "human",
                        "before": j(&glicko(1000.0)),
                        "after": j(&glicko(984.0)),
                        "rankBefore": null,
                        "rankAfter": { "tier": "rotten", "division": 3, "pips": 1, "pipsPerDivision": 5, "floor": "rotten" },
                    },
                ],
                "winnerSide": 0,
                "reason": "hero-death",
                "endedAt": harness.now(),
            }),
            over,
        ))
    }

    fn peak_jlorious(rank: Option<SeasonRank>) -> Option<i64> {
        j(&must(rank, "the rank"))["peakJlorious"].as_i64()
    }

    async fn r609_opens_a_season_once_and_lists_every_season_oldest_first(harness: &StoreHarness) {
        let now = harness.now();
        let older = season("v0.1", now);
        let newer = season("v0.2", now + 1_000);
        // A no-op with one process owning the store, an advisory lock in Postgres.
        q!(harness, ranked_lock_seasons());
        assert!(q!(harness, ranked_create_season(&newer)));
        assert!(q!(harness, ranked_create_season(&older)));
        let reopened: Season = from(spread(j(&newer), json!({ "patchVersion": "v0.2.4" })));
        assert!(!q!(harness, ranked_create_season(&reopened)));
        assert_eq!(q!(harness, ranked_seasons()), vec![older, newer]);
    }

    async fn r605_keeps_one_rank_row_per_player_per_season_put_rank_replacing_it(harness: &StoreHarness) {
        let [a, b] = active_profiles(harness).await;
        let now = harness.now();
        q!(harness, ranked_create_season(&season("v0.1", now)));

        let first = rank_row(
            harness,
            "v0.1",
            &a.id,
            json!({ "games": 7, "wins": 5, "losses": 2, "ladder": 40, "floor": 1, "streak": 3, "peakLadder": 40 }),
        );
        let other = rank_row(harness, "v0.1", &b.id, json!({ "games": 1, "wins": 1 }));
        q!(harness, ranked_put_rank(&first));
        q!(harness, ranked_put_rank(&other));

        assert_eq!(q!(harness, ranked_rank("v0.1", &a.id, Ladder::Constructed)), Some(first.clone()));
        assert_eq!(q!(harness, ranked_rank("v0.1", &b.id, Ladder::Constructed)), Some(other));
        assert!(q!(harness, ranked_rank("v0.2", &a.id, Ladder::Constructed)).is_none());
        assert!(q!(harness, ranked_rank("v0.1", &id(), Ladder::Constructed)).is_none());

        let moved: SeasonRank = from(spread(
            j(&first),
            json!({ "games": 8, "wins": 6, "ladder": 42, "streak": 4, "updatedAt": now + 1 }),
        ));
        q!(harness, ranked_put_rank(&moved));
        assert_eq!(q!(harness, ranked_rank("v0.1", &a.id, Ladder::Constructed)), Some(moved));
    }

    async fn r605_answers_a_season_s_standings_with_each_player_s_current_rating_in_profile_id_order(
        harness: &StoreHarness,
    ) {
        let [a, b] = active_profiles(harness).await;
        let now = harness.now();
        q!(harness, ranked_create_season(&season("v0.1", now)));
        let rank_a = rank_row(harness, "v0.1", &a.id, json!({ "games": 3, "wins": 3, "ladder": 45 }));
        let rank_b = rank_row(harness, "v0.1", &b.id, json!({ "games": 3, "losses": 3, "ladder": 30 }));
        q!(harness, ranked_put_rank(&rank_a));
        q!(harness, ranked_put_rank(&rank_b));
        q!(harness, profiles_set_glicko(&a.id, Ladder::Constructed, &glicko(1123.5)));
        q!(harness, profiles_set_glicko(&b.id, Ladder::Constructed, &glicko(877.25)));

        let standings: Vec<Value> =
            q!(harness, ranked_standings("v0.1", Ladder::Constructed)).iter().map(j).collect();
        let profile_ids: Vec<String> = standings
            .iter()
            .map(|standing| must(standing["profileId"].as_str().map(str::to_string), "a profile id"))
            .collect();
        assert_eq!(profile_ids, sorted(&[a.id.clone(), b.id.clone()]));
        let of =
            |profile_id: &str| standings.iter().find(|standing| standing["profileId"] == profile_id).cloned();
        assert_eq!(of(&a.id), Some(spread(j(&rank_a), json!({ "rating": 1123.5 }))));
        assert_eq!(of(&b.id), Some(spread(j(&rank_b), json!({ "rating": 877.25 }))));
        assert!(q!(harness, ranked_standings("v0.2", Ladder::Constructed)).is_empty());
    }

    async fn r607_lists_a_profile_s_badges_oldest_season_first(harness: &StoreHarness) {
        let a = active_profile(harness, None).await;
        let now = harness.now();
        q!(harness, ranked_create_season(&season("v0.1", now)));
        q!(harness, ranked_create_season(&season("v0.2", now + 1_000)));
        q!(harness, ranked_put_rank(&rank_row(harness, "v0.2", &a.id, json!({ "games": 2 }))));
        q!(
            harness,
            ranked_put_rank(&rank_row(harness, "v0.1", &a.id, json!({ "games": 9, "peakLadder": 55 })))
        );
        let seasons: Vec<Value> =
            q!(harness, ranked_ranks_of(&a.id)).iter().map(|row| j(row)["seasonId"].clone()).collect();
        assert_eq!(seasons, vec![json!("v0.1"), json!("v0.2")]);
        assert!(q!(harness, ranked_ranks_of(&id())).is_empty());
    }

    async fn r608_keeps_the_best_jlorious_position_the_season_has_held(harness: &StoreHarness) {
        let a = active_profile(harness, None).await;
        let now = harness.now();
        q!(harness, ranked_create_season(&season("v0.1", now)));
        q!(harness, ranked_put_rank(&rank_row(harness, "v0.1", &a.id, json!({}))));
        q!(harness, ranked_note_peak_jlorious("v0.1", Ladder::Constructed, &a.id, 17));
        q!(harness, ranked_note_peak_jlorious("v0.1", Ladder::Constructed, &a.id, 80));
        q!(harness, ranked_note_peak_jlorious("v0.1", Ladder::Constructed, &a.id, 4));
        assert_eq!(peak_jlorious(q!(harness, ranked_rank("v0.1", &a.id, Ladder::Constructed))), Some(4));
        q!(harness, ranked_note_peak_jlorious("v0.1", Ladder::Constructed, &id(), 1));
        q!(harness, ranked_note_peak_jlorious("v0.2", Ladder::Constructed, &a.id, 1));

        // `ranked_put_rank` merges the peak: a bystander's better position survives, a null never
        // erases, and the writer's better position still lands.
        let row = j(&must(q!(harness, ranked_rank("v0.1", &a.id, Ladder::Constructed)), "the rank"));
        let worse: SeasonRank = from(spread(row.clone(), json!({ "peakJlorious": 90 })));
        q!(harness, ranked_put_rank(&worse));
        assert_eq!(peak_jlorious(q!(harness, ranked_rank("v0.1", &a.id, Ladder::Constructed))), Some(4));
        let unknown: SeasonRank = from(spread(row.clone(), json!({ "peakJlorious": null })));
        q!(harness, ranked_put_rank(&unknown));
        assert_eq!(peak_jlorious(q!(harness, ranked_rank("v0.1", &a.id, Ladder::Constructed))), Some(4));
        let better: SeasonRank = from(spread(row, json!({ "peakJlorious": 2 })));
        q!(harness, ranked_put_rank(&better));
        assert_eq!(peak_jlorious(q!(harness, ranked_rank("v0.1", &a.id, Ladder::Constructed))), Some(2));
    }

    async fn r610_keeps_each_bot_s_own_rating_upserted(harness: &StoreHarness) {
        let now = harness.now();
        assert!(q!(harness, ranked_bot("ai-easy", Ladder::Constructed)).is_none());
        let rating: BotRating = from(json!({
            "botId": "ai-easy",
            "glicko": { "rating": 1050.5, "deviation": 300.25, "volatility": 0.06 },
            "games": 3,
            "updatedAt": now,
        }));
        q!(harness, ranked_put_bot(&rating));
        assert_eq!(q!(harness, ranked_bot("ai-easy", Ladder::Constructed)), Some(rating.clone()));
        let mut moved = j(&rating);
        moved["glicko"]["rating"] = json!(1036.25);
        moved["games"] = json!(4);
        moved["updatedAt"] = json!(now + 1);
        let moved: BotRating = from(moved);
        q!(harness, ranked_put_bot(&moved));
        assert_eq!(q!(harness, ranked_bot("ai-easy", Ladder::Constructed)), Some(moved));
        assert!(q!(harness, ranked_bot("ai-hard", Ladder::Constructed)).is_none());
    }

    async fn r1560000_keeps_the_ai_generation_a_bot_was_last_rated_on(harness: &StoreHarness) {
        let now = harness.now();
        let older: BotRating = from(json!({
            "botId": "ai-gen",
            "glicko": { "rating": 1200.0, "deviation": 60.0, "volatility": 0.06 },
            "games": 40,
            "updatedAt": now,
        }));
        q!(harness, ranked_put_bot(&older));
        assert_eq!(
            must(q!(harness, ranked_bot("ai-gen", Ladder::Constructed)), "the row").ai_generation,
            None
        );
        let mut stamped = j(&older);
        stamped["aiGeneration"] = json!(13);
        let stamped: BotRating = from(stamped);
        q!(harness, ranked_put_bot(&stamped));
        assert_eq!(q!(harness, ranked_bot("ai-gen", Ladder::Constructed)), Some(stamped.clone()));
        let mut newer = j(&stamped);
        newer["aiGeneration"] = json!(14);
        let newer: BotRating = from(newer);
        q!(harness, ranked_put_bot(&newer));
        assert_eq!(q!(harness, ranked_bot("ai-gen", Ladder::Constructed)), Some(newer));
    }

    async fn r611_records_a_rated_game_once_and_answers_it_back_whole(harness: &StoreHarness) {
        let [a, b] = active_profiles(harness).await;
        let now = harness.now();
        q!(harness, ranked_create_season(&season("v0.1", now)));
        let row = rated_game(harness, &id(), "v0.1", &a, &b, json!({}));
        q!(harness, ranked_record_game(&row));
        assert_eq!(q!(harness, ranked_game(&row.id)), Some(row.clone()));
        assert!(q!(harness, ranked_game(&id())).is_none());
        // R262's rate-once guard is the row's own id.
        let refused = must(call!(harness, ranked_record_game(&row)).err(), "the second record's refusal");
        assert!(
            refused.to_string().contains(&format!("rated_games already holds a row for {}", row.id)),
            "{refused}"
        );
    }

    /// R1843005: `rated_games_reason_check`, as R1843004 counts it.
    async fn r1843005_records_a_rated_game_each_new_ending_ended(harness: &StoreHarness) {
        let [a, b] = active_profiles(harness).await;
        let now = harness.now();
        q!(harness, ranked_create_season(&season("v0.1", now)));
        for (reason, winner_side) in [
            ("fled", json!(0)),
            ("fled-decisive", json!(1)),
            ("voted-out", json!(0)),
            ("both-voted-out", Value::Null),
        ] {
            let row = rated_game(
                harness,
                &id(),
                "v0.1",
                &a,
                &b,
                json!({ "reason": reason, "winnerSide": winner_side }),
            );
            q!(harness, ranked_record_game(&row));
            assert_eq!(q!(harness, ranked_game(&row.id)), Some(row), "{reason}");
        }
    }

    async fn r611_records_a_bot_side_with_no_profile_and_no_rank(harness: &StoreHarness) {
        let a = active_profile(harness, None).await;
        let now = harness.now();
        q!(harness, ranked_create_season(&season("v0.1", now)));
        let row = rated_game(
            harness,
            &id(),
            "v0.1",
            &a,
            &a,
            json!({
                "kind": "series",
                "reason": "decided",
                "winnerSide": 1,
                "sides": [
                    {
                        "profileId": a.id,
                        "botId": null,
                        "pilot": "human",
                        "before": j(&glicko(1000.0)),
                        "after": j(&glicko(984.0)),
                        "rankBefore": null,
                        "rankAfter": null,
                    },
                    {
                        "profileId": null,
                        "botId": "ai-easy",
                        "pilot": "ai",
                        "before": j(&glicko(1050.0)),
                        "after": j(&glicko(1062.0)),
                        "rankBefore": null,
                        "rankAfter": null,
                    },
                ],
            }),
        );
        q!(harness, ranked_record_game(&row));
        assert_eq!(q!(harness, ranked_game(&row.id)), Some(row));
    }

    async fn r748000_lists_rated_games_with_a_bot_side_since(harness: &StoreHarness) {
        let [a, b] = active_profiles(harness).await;
        let now = harness.now();
        q!(harness, ranked_create_season(&season("v0.1", now)));
        let person = json!({
            "profileId": a.id,
            "botId": null,
            "pilot": "human",
            "before": j(&glicko(1000.0)),
            "after": j(&glicko(984.0)),
            "rankBefore": null,
            "rankAfter": null,
        });
        let bot = json!({
            "profileId": null,
            "botId": "calibrated-bot",
            "pilot": "ai",
            "before": j(&glicko(1050.0)),
            "after": j(&glicko(1062.0)),
            "rankBefore": null,
            "rankAfter": null,
        });
        let people = rated_game(harness, &id(), "v0.1", &a, &b, json!({ "endedAt": now - 3_000 }));
        let old = rated_game(
            harness,
            &id(),
            "v0.1",
            &a,
            &a,
            json!({ "endedAt": now - 7_200_000, "sides": [person.clone(), bot.clone()] }),
        );
        let recent = rated_game(
            harness,
            &id(),
            "v0.1",
            &a,
            &a,
            json!({ "endedAt": now - 2_000, "sides": [person.clone(), bot.clone()] }),
        );
        let latest = rated_game(
            harness,
            &id(),
            "v0.1",
            &a,
            &a,
            json!({ "endedAt": now - 1_000, "sides": [bot, person], "winnerSide": 1 }),
        );
        for row in [&people, &old, &recent, &latest] {
            q!(harness, ranked_record_game(row));
        }

        assert_eq!(
            q!(harness, ranked_bot_games_since(now - 3_600_000)),
            vec![recent.clone(), latest.clone()]
        );
        assert_eq!(q!(harness, ranked_bot_games_since(0)), vec![old, recent, latest]);
        assert!(q!(harness, ranked_bot_games_since(now)).is_empty());
    }

    async fn r609_reset_input_is_everyone_a_rated_game_touched_and_reset_ratings_writes_it(
        harness: &StoreHarness,
    ) {
        let [a, b, c] = active_profiles(harness).await;
        let now = harness.now();
        q!(harness, ranked_create_season(&season("v0.1", now)));
        q!(harness, ranked_record_game(&rated_game(harness, &id(), "v0.1", &a, &b, json!({}))));

        let players: Vec<Value> =
            q!(harness, ranked_rated_players(Ladder::Constructed)).iter().map(j).collect();
        let profile_ids: Vec<String> = players
            .iter()
            .map(|player| must(player["profileId"].as_str().map(str::to_string), "a profile id"))
            .collect();
        assert_eq!(profile_ids, sorted(&[a.id.clone(), b.id.clone()]));
        let ratings: Vec<Value> = players.iter().map(|player| player["glicko"].clone()).collect();
        assert_eq!(ratings, vec![j(&glicko(1000.0)), j(&glicko(1000.0))]);

        let soft_a = glicko(1075.5);
        let soft_b = glicko(1037.75);
        let changes: [ResetChange; 2] = [
            from(json!({ "profileId": a.id, "before": j(&glicko(1000.0)), "after": j(&soft_a) })),
            from(json!({ "profileId": b.id, "before": j(&glicko(1000.0)), "after": j(&soft_b) })),
        ];
        q!(harness, ranked_reset_ratings(Ladder::Constructed, &changes));
        let rated_a = j(&must(q!(harness, profiles_get_by_id(&a.id)), "a"));
        assert_eq!(rated_a["rating"].as_f64(), Some(1075.5));
        assert_eq!(rated_a["ratingDeviation"].as_f64(), Some(350.0));
        assert_eq!(j(&must(q!(harness, profiles_get_by_id(&b.id)), "b"))["rating"].as_f64(), Some(1037.75));
        assert_eq!(j(&must(q!(harness, profiles_get_by_id(&c.id)), "c"))["rating"].as_f64(), Some(1000.0));
        q!(harness, ranked_reset_ratings(Ladder::Constructed, &[]));
    }

    /// R2778000: apart, as migration 0076's keys hold them.
    async fn r2778000_keeps_each_ladder_s_rows_ratings_and_records_apart(harness: &StoreHarness) {
        let [a, b] = active_profiles(harness).await;
        let now = harness.now();
        q!(harness, ranked_create_season(&season("v0.1", now)));
        q!(harness, profiles_set_glicko(&a.id, Ladder::Constructed, &glicko(1111.0)));
        q!(harness, profiles_set_glicko(&a.id, Ladder::Random, &glicko(1234.5)));
        let profile = j(&must(q!(harness, profiles_get_by_id(&a.id)), "a"));
        assert_eq!(profile["rating"].as_f64(), Some(1111.0));
        assert_eq!(profile["randomRating"].as_f64(), Some(1234.5));
        let fresh = j(&must(q!(harness, profiles_get_by_id(&b.id)), "b"));
        assert_eq!(fresh["randomRating"].as_f64(), Some(1000.0));
        assert_eq!(fresh["randomRatingDeviation"].as_f64(), Some(350.0));

        let constructed = rank_row(harness, "v0.1", &a.id, json!({ "games": 5, "ladder": 10 }));
        let random =
            rank_row(harness, "v0.1", &a.id, json!({ "format": "random", "games": 7, "ladder": 20 }));
        q!(harness, ranked_put_rank(&constructed));
        q!(harness, ranked_put_rank(&random));
        assert_eq!(q!(harness, ranked_rank("v0.1", &a.id, Ladder::Constructed)), Some(constructed.clone()));
        assert_eq!(q!(harness, ranked_rank("v0.1", &a.id, Ladder::Random)), Some(random.clone()));
        assert_eq!(
            q!(harness, ranked_ranks_of(&a.id)),
            vec![constructed.clone(), random.clone()],
            "both ladders' rows, Constructed first"
        );

        let on = |standings: Vec<SeasonStanding>| -> Vec<(i64, f64)> {
            standings.iter().map(|standing| (i64::from(standing.rank.games), standing.rating)).collect()
        };
        assert_eq!(on(q!(harness, ranked_standings("v0.1", Ladder::Constructed))), vec![(5, 1111.0)]);
        assert_eq!(on(q!(harness, ranked_standings("v0.1", Ladder::Random))), vec![(7, 1234.5)]);
        assert_eq!(
            on(q!(harness, ranked_standings_subset("v0.1", Ladder::Random, std::slice::from_ref(&a.id), 99))),
            vec![(7, 1234.5)]
        );

        q!(harness, ranked_note_peak_jlorious("v0.1", Ladder::Random, &a.id, 3));
        assert_eq!(peak_jlorious(q!(harness, ranked_rank("v0.1", &a.id, Ladder::Random))), Some(3));
        assert_eq!(peak_jlorious(q!(harness, ranked_rank("v0.1", &a.id, Ladder::Constructed))), None);

        let bot = id();
        for (ladder, rating) in [("constructed", 1500.0), ("random", 900.0)] {
            let row: BotRating = from(json!({
                "botId": bot, "format": ladder, "glicko": j(&glicko(rating)), "games": 1, "updatedAt": now,
            }));
            q!(harness, ranked_put_bot(&row));
        }
        assert_eq!(
            q!(harness, ranked_bot(&bot, Ladder::Constructed)).map(|row| row.glicko.rating),
            Some(1500.0)
        );
        assert_eq!(q!(harness, ranked_bot(&bot, Ladder::Random)).map(|row| row.glicko.rating), Some(900.0));

        let game_id = id();
        let game = rated_game(harness, &game_id, "v0.1", &a, &b, json!({ "format": "random" }));
        q!(harness, ranked_record_game(&game));
        assert_eq!(q!(harness, ranked_game(&game_id)).map(|row| row.format), Some(Ladder::Random));
        let players = q!(harness, ranked_rated_players(Ladder::Random));
        let mine = players.iter().find(|player| player.profile_id == a.id).map(|player| player.glicko.rating);
        assert_eq!(mine, Some(1234.5));
        let change: ResetChange =
            from(json!({ "profileId": a.id, "before": j(&glicko(1234.5)), "after": j(&glicko(1200.0)) }));
        q!(harness, ranked_reset_ratings(Ladder::Random, &[change]));
        let reset = j(&must(q!(harness, profiles_get_by_id(&a.id)), "a"));
        assert_eq!((reset["rating"].as_f64(), reset["randomRating"].as_f64()), (Some(1111.0), Some(1200.0)));
    }

    /// R10375000: as migration 0147 holds them.
    async fn r10375000_keeps_the_jlore_jlards_ladder_apart_from_the_other_two(harness: &StoreHarness) {
        let [a, b] = active_profiles(harness).await;
        let now = harness.now();
        q!(harness, ranked_create_season(&season("v0.1", now)));
        q!(harness, profiles_set_glicko(&a.id, Ladder::Constructed, &glicko(1111.0)));
        q!(harness, profiles_set_glicko(&a.id, Ladder::Random, &glicko(1234.5)));
        q!(harness, profiles_set_glicko(&a.id, Ladder::Jlards, &glicko(987.5)));
        let held = must(q!(harness, profiles_get_by_id(&a.id)), "a");
        assert_eq!(Ladder::ALL.map(|ladder| held.glicko(ladder).rating), [1111.0, 1234.5, 987.5]);
        let fresh = must(q!(harness, profiles_get_by_id(&b.id)), "b").glicko(Ladder::Jlards);
        assert_eq!((fresh.rating, fresh.deviation, fresh.volatility), (1000.0, 350.0, 0.06));

        let mut rows = Vec::new();
        for (ladder, games) in [("constructed", 5), ("random", 7), ("jlards", 9)] {
            let row =
                rank_row(harness, "v0.1", &a.id, json!({ "format": ladder, "games": games, "ladder": 10 }));
            q!(harness, ranked_put_rank(&row));
            rows.push(row);
        }
        assert_eq!(q!(harness, ranked_ranks_of(&a.id)), rows, "in the ladders' order");
        let standings = q!(harness, ranked_standings("v0.1", Ladder::Jlards));
        assert_eq!(
            standings.iter().map(|row| (row.rank.games, row.rating)).collect::<Vec<_>>(),
            [(9, 987.5)]
        );

        let bot: BotRating = from(json!({
            "botId": id(), "format": "jlards", "glicko": j(&glicko(900.0)), "games": 1, "updatedAt": now,
        }));
        q!(harness, ranked_put_bot(&bot));
        assert_eq!(q!(harness, ranked_bot(&bot.bot_id, Ladder::Jlards)), Some(bot.clone()));
        assert_eq!(q!(harness, ranked_bot(&bot.bot_id, Ladder::Random)), None);

        let game_id = id();
        let won = json!({ "format": "jlards", "reason": "valor" });
        let game = rated_game(harness, &game_id, "v0.1", &a, &b, won);
        q!(harness, ranked_record_game(&game));
        assert_eq!(q!(harness, ranked_game(&game_id)), Some(game));
        let change: ResetChange =
            from(json!({ "profileId": a.id, "before": j(&glicko(987.5)), "after": j(&glicko(990.0)) }));
        q!(harness, ranked_reset_ratings(Ladder::Jlards, &[change]));
        let reset = must(q!(harness, profiles_get_by_id(&a.id)), "a");
        assert_eq!(Ladder::ALL.map(|ladder| reset.glicko(ladder).rating), [1111.0, 1234.5, 990.0]);
    }

    both_stores!(
        r609_opens_a_season_once_and_lists_every_season_oldest_first,
        r605_keeps_one_rank_row_per_player_per_season_put_rank_replacing_it,
        r605_answers_a_season_s_standings_with_each_player_s_current_rating_in_profile_id_order,
        r607_lists_a_profile_s_badges_oldest_season_first,
        r608_keeps_the_best_jlorious_position_the_season_has_held,
        r610_keeps_each_bot_s_own_rating_upserted,
        r1560000_keeps_the_ai_generation_a_bot_was_last_rated_on,
        r611_records_a_rated_game_once_and_answers_it_back_whole,
        r1843005_records_a_rated_game_each_new_ending_ended,
        r611_records_a_bot_side_with_no_profile_and_no_rank,
        r748000_lists_rated_games_with_a_bot_side_since,
        r609_reset_input_is_everyone_a_rated_game_touched_and_reset_ratings_writes_it,
        r2778000_keeps_each_ladder_s_rows_ratings_and_records_apart,
        r10375000_keeps_the_jlore_jlards_ladder_apart_from_the_other_two,
    );
}

mod profiles_remove {
    use super::*;
    use jackioh_server::economy::store::GameJloreTotals;

    async fn removes_the_profile_and_its_own_rows_and_keeps_the_other_player_s_finished_match(
        harness: &StoreHarness,
    ) {
        let [gone, other] = active_profiles(harness).await;
        let now = harness.now();
        q!(harness, decks_upsert(&saved_deck(harness, &gone.id, json!({})), 10));
        let lessons: TutorialMergeInput =
            from(json!({ "profileId": gone.id, "completed": ["basics"], "hiddenChoice": null, "at": now }));
        q!(harness, tutorial_merge(&lessons, 32));
        let settings: PlayerSettingsMergeInput = from(json!({
            "profileId": gone.id,
            "groups": { "audio": { "at": 1, "values": { "master": 0.5 } } },
            "at": now,
        }));
        let limits: PlayerSettingsLimits = from(json!({ "maxGroups": 8, "maxBytes": 4096 }));
        q!(harness, player_settings_merge(&settings, &limits));
        let ticket: Ticket = from(json!({
            "id": id(),
            "profileId": gone.id,
            "rating": 1000,
            "mode": "bo1",
            "deck": deck_of(harness, 0),
            "trio": null,
            "catalogVersion": harness.catalog_version,
            "enqueuedAt": now,
            "status": "open",
            "matchId": null,
        }));
        q!(harness, tickets_insert(&ticket));
        let stats: IndexMap<String, Value> = from(json!({ "games": 1 }));
        q!(harness, player_stats_put(&gone.id, &stats, false, now));
        // R757000, R757001: age check and terms acceptance (migration 0034).
        q!(harness, consent_record_age(&gone.id, 13, now));
        q!(harness, consent_record_terms(&gone.id, "v1", TermsSource::Signup, now));
        q!(harness, consent_record_terms(&other.id, "v1", TermsSource::Signup, now));
        let room: Room = from(json!({
            "code": "QWERTZ",
            "hostProfileId": gone.id,
            "mode": "bo1",
            "hostDeck": deck_of(harness, 0),
            "hostTrio": null,
            "catalogVersion": harness.catalog_version,
            "createdAt": now,
            "expiresAt": now + 600_000,
            "guestProfileId": null,
            "matchId": null,
        }));
        q!(harness, rooms_create(&room));
        let activation =
            AccountActivation { profile_id: Some(gone.id.clone()), ip_hash: "ip-gone".to_string(), at: now };
        q!(harness, activations_append(&activation));

        let match_id = id();
        q!(harness, matches_create(&match_row(&match_id, &gone.id, &other.id, harness, now)));
        q!(harness, matches_append_actions(&[action_row(&match_id, 1, "p1", "n1", now)]));
        let result: ResultRow = from(json!({
            "matchId": match_id,
            "players": [gone.id, other.id],
            "winnerProfileId": gone.id,
            "reason": "concede",
            "turns": 3,
            "endedAt": now,
            "ratingBefore": [1000, 1000],
            "ratingAfter": [1016, 984],
        }));
        q!(harness, results_insert(&result));
        q!(harness, matches_finish(&match_id, now));

        let first_season: Season =
            from(json!({ "id": "v0.1", "patchVersion": "v0.1.1", "startedAt": now - 1 }));
        q!(harness, ranked_create_season(&first_season));
        let rated: RatedGameRow = from(json!({
            "id": match_id,
            "kind": "match",
            "seasonId": "v0.1",
            "patchVersion": "v0.1.1",
            "catalogVersion": harness.catalog_version,
            "sides": [
                { "profileId": gone.id, "botId": null, "pilot": "human", "before": { "rating": 1000, "deviation": 350, "volatility": 0.06 }, "after": { "rating": 1016, "deviation": 340, "volatility": 0.06 }, "rankBefore": null, "rankAfter": null },
                { "profileId": other.id, "botId": null, "pilot": "human", "before": { "rating": 1000, "deviation": 350, "volatility": 0.06 }, "after": { "rating": 984, "deviation": 340, "volatility": 0.06 }, "rankBefore": null, "rankAfter": null },
            ],
            "winnerSide": 0,
            "reason": "concede",
            "endedAt": now,
        }));
        q!(harness, ranked_record_game(&rated));

        assert!(q!(harness, profiles_remove(&gone.id)));
        assert!(!q!(harness, profiles_remove(&gone.id)));

        assert!(q!(harness, profiles_get_by_id(&gone.id)).is_none());
        assert!(q!(harness, decks_list(&gone.id)).is_empty());
        assert!(q!(harness, tutorial_get(&gone.id)).is_none());
        assert!(q!(harness, player_settings_get(&gone.id)).is_none());
        assert!(q!(harness, player_stats_get(&gone.id)).is_none());
        let consent = q!(harness, consent_get(&gone.id));
        assert_eq!((consent.age_checked_at, consent.terms.len()), (None, 0));
        assert_eq!(q!(harness, consent_get(&other.id)).terms.len(), 1);
        assert!(q!(harness, collection_get(&gone.id)).is_empty());
        assert!(q!(harness, tickets_open_for_profile(&gone.id)).is_none());
        assert!(q!(harness, rooms_get("QWERTZ")).is_none());
        // Its activation stays, naming nobody.
        assert_eq!(
            q!(harness, activations_clusters(now - 60_000)),
            [InviteCluster { ip_hash: "ip-gone".to_string(), accounts: 0, activations: 1 }]
        );

        assert_eq!(q!(harness, matches_actions(&match_id)).len(), 1);
        assert!(q!(harness, results_get_by_match(&match_id)).is_some());
        assert_eq!(
            j(&q!(harness, results_record_for(&other.id))),
            json!({ "wins": 0, "losses": 1, "draws": 0 })
        );
        assert!(q!(harness, profiles_get_by_id(&other.id)).is_some());

        // R611: Postgres empties the deleted seat (`on delete set null`), the memory store keeps the id
        // (KNOWN DIVERGENCES).
        let kept = j(&must(q!(harness, ranked_game(&match_id)), "the rated-game record"));
        assert_eq!(kept["sides"][1]["profileId"], other.id.as_str());
    }

    /// R1412: an effect win (Meditative #8) always had a winner; Postgres empties that seat once they
    /// delete their account, so `DECISIVE_REASONS` keeps it the other's loss, not a draw.
    async fn r1412_a_won_by_effect_loss_to_a_deleted_winner_stays_a_loss(harness: &StoreHarness) {
        let [gone, other] = active_profiles(harness).await;
        let now = harness.now();
        let match_id = id();
        q!(harness, matches_create(&match_row(&match_id, &gone.id, &other.id, harness, now)));
        q!(harness, matches_append_actions(&[action_row(&match_id, 1, "p1", "n1", now)]));
        let result: ResultRow = from(json!({
            "matchId": match_id,
            "players": [gone.id, other.id],
            "winnerProfileId": gone.id,
            "reason": "won-by-effect",
            "turns": 9,
            "endedAt": now,
            "ratingBefore": [1000, 1000],
            "ratingAfter": [1016, 984],
        }));
        q!(harness, results_insert(&result));
        q!(harness, matches_finish(&match_id, now));
        assert!(q!(harness, profiles_remove(&gone.id)));
        assert_eq!(
            j(&q!(harness, results_record_for(&other.id))),
            json!({ "wins": 0, "losses": 1, "draws": 0 })
        );
    }

    /// R1843004: `DECISIVE_REASONS` keeps `voted-out` and `fled-decisive` a loss, `fled` a draw.
    async fn r1843004_a_deleted_winner_leaves_each_new_ending_as_it_was(harness: &StoreHarness) {
        for (reason, record) in [
            ("voted-out", json!({ "wins": 0, "losses": 1, "draws": 0 })),
            ("fled-decisive", json!({ "wins": 0, "losses": 1, "draws": 0 })),
            ("fled", json!({ "wins": 0, "losses": 0, "draws": 1 })),
        ] {
            let [gone, other] = active_profiles(harness).await;
            let now = harness.now();
            let match_id = id();
            q!(harness, matches_create(&match_row(&match_id, &gone.id, &other.id, harness, now)));
            q!(harness, matches_append_actions(&[action_row(&match_id, 1, "p1", "n1", now)]));
            let result: ResultRow = from(json!({
                "matchId": match_id,
                "players": [gone.id, other.id],
                "winnerProfileId": gone.id,
                "reason": reason,
                "turns": 9,
                "endedAt": now,
                "ratingBefore": [1000, 1000],
                "ratingAfter": [1016, 1000],
            }));
            q!(harness, results_insert(&result));
            q!(harness, matches_finish(&match_id, now));
            assert_eq!(j(&q!(harness, results_record_for(&other.id))), record, "{reason}, before the delete");
            assert!(q!(harness, profiles_remove(&gone.id)));
            assert_eq!(j(&q!(harness, results_record_for(&other.id))), record, "{reason}, after the delete");
        }
    }

    /// Postgres reads a deleted seat as the empty id (migration 0012), the memory store keeps the id
    /// (KNOWN DIVERGENCES, deleted accounts); neither reaches a query as a uuid in the rematch and
    /// ranks routes, the socket's reopen or the refile.
    async fn a_finished_match_reads_back_once_its_second_player_is_deleted(harness: &StoreHarness) {
        let [other, gone] = active_profiles(harness).await;
        let now = harness.now();
        let match_id = id();
        q!(harness, matches_create(&match_row(&match_id, &other.id, &gone.id, harness, now)));
        q!(harness, matches_append_actions(&[action_row(&match_id, 1, "p1", "n1", now)]));
        let result: ResultRow = from(json!({
            "matchId": match_id,
            "players": [other.id, gone.id],
            "winnerProfileId": other.id,
            "reason": "concede",
            "turns": 3,
            "endedAt": now,
            "ratingBefore": [1000, 1000],
            "ratingAfter": [1016, 984],
        }));
        q!(harness, results_insert(&result));
        q!(harness, matches_finish(&match_id, now));
        assert!(q!(harness, profiles_remove(&gone.id)));

        let row = must(q!(harness, matches_get(&match_id)), "the finished match");
        assert_eq!(j(&row)["status"], "finished", "{}", harness.name);
        assert_eq!(row.players.0, other.id, "{}", harness.name);
        assert!(
            row.players.1.is_empty() || row.players.1 == gone.id,
            "{}: the deleted seat reads {:?}",
            harness.name,
            row.players.1
        );
        let seats = [row.players.0.clone(), row.players.1.clone()];
        let profiles = q!(harness, profiles_get_many(&seats));
        assert_eq!(ids_of(&profiles), vec![other.id.clone()], "{}", harness.name);
        // What `game_jlore_caps` asks of each seat when an actor is rebuilt.
        for seat in &seats {
            assert_eq!(
                q!(harness, economy_game_jlore_totals(seat, 0, now + 1, &match_id)),
                GameJloreTotals::default(),
                "{}: seat {seat:?}",
                harness.name
            );
        }
    }

    both_stores!(
        removes_the_profile_and_its_own_rows_and_keeps_the_other_player_s_finished_match,
        r1412_a_won_by_effect_loss_to_a_deleted_winner_stays_a_loss,
        r1843004_a_deleted_winner_leaves_each_new_ending_as_it_was,
        a_finished_match_reads_back_once_its_second_player_is_deleted,
    );
}

mod replays {
    use super::*;

    /// `actions` long, finished at `ended_at` with a result unless `result` is false (no `ended_at`:
    /// live).
    pub(super) async fn a_match(
        harness: &StoreHarness,
        (p1, p2): (&str, &str),
        actions: i64,
        ended_at: Option<i64>,
        result: bool,
    ) -> String {
        a_match_of(harness, (p1, p2), json!({}), actions, ended_at, result).await
    }

    /// `a_match`, `extra` laid over its row.
    async fn a_match_of(
        harness: &StoreHarness,
        (p1, p2): (&str, &str),
        extra: Value,
        actions: i64,
        ended_at: Option<i64>,
        result: bool,
    ) -> String {
        let match_id = id();
        let now = harness.now();
        let row: MatchRow = from(spread(j(&match_row(&match_id, p1, p2, harness, now)), extra));
        q!(harness, matches_create(&row));
        let rows: Vec<MatchActionRow> =
            (1..=actions).map(|seq| action_row(&match_id, seq, "p1", &format!("n{seq}"), now)).collect();
        if !rows.is_empty() {
            q!(harness, matches_append_actions(&rows));
        }
        if result {
            let row: ResultRow = from(json!({
                "matchId": match_id,
                "players": [p1, p2],
                "winnerProfileId": p1,
                "reason": "concede",
                "turns": 3,
                "endedAt": ended_at.unwrap_or(now),
                "ratingBefore": [1000, 1000],
                "ratingAfter": [1000, 1000],
            }));
            q!(harness, results_insert(&row));
        }
        if let Some(at) = ended_at {
            q!(harness, matches_finish(&match_id, at));
        }
        match_id
    }

    /// R768: with a result and a kept log, paged, each with row, result and log length; and one read
    /// by id.
    async fn r768_lists_finished_matches_with_a_kept_log_newest_first(harness: &StoreHarness) {
        let [a, b, c, gone] = active_profiles(harness).await;
        let now = harness.now();
        let older = a_match(harness, (&a.id, &b.id), 2, Some(now - 4_000), true).await;
        let as_p2 = a_match(harness, (&b.id, &a.id), 1, Some(now - 3_000), true).await;
        let newer = a_match(harness, (&a.id, &b.id), 3, Some(now - 1_000), true).await;
        let deleted = a_match(harness, (&a.id, &gone.id), 1, Some(now - 2_000), true).await;
        let no_result = a_match(harness, (&a.id, &b.id), 1, Some(now), false).await;
        let no_log = a_match(harness, (&a.id, &b.id), 0, Some(now), true).await;
        let live = a_match(harness, (&a.id, &b.id), 1, None, false).await;
        let others = a_match(harness, (&b.id, &c.id), 1, Some(now), true).await;
        assert!(q!(harness, profiles_remove(&gone.id)));

        let listed = q!(harness, replays_list_with_modes(&a.id, 10, None));
        let ids: Vec<&str> = listed.iter().map(|replay| replay.id.as_str()).collect();
        assert_eq!(ids, vec![newer.as_str(), deleted.as_str(), as_p2.as_str(), older.as_str()]);
        let actions: Vec<i64> = listed.iter().map(|replay| replay.actions).collect();
        assert_eq!(actions, vec![3, 1, 1, 2]);
        for replay in listed.iter().filter(|replay| replay.id != deleted) {
            let row = must(q!(harness, matches_get(&replay.id)), "the match");
            assert_eq!(
                (&replay.players, &replay.catalog_version, &replay.ranked, &replay.portraits),
                (&row.players, &row.catalog_version, &row.ranked, &row.portraits)
            );
            assert_eq!(Some(&replay.result), q!(harness, results_get_by_match(&replay.id)).as_ref());
        }
        assert_eq!(listed[1].players.0, a.id);
        assert_eq!(listed[1].result.players.0, a.id);

        let cursor_of = |id: &str, ended_at: i64| ReplayCursor { ended_at, id: id.to_string() };
        for (before, expected) in [
            (None, vec![newer.clone(), deleted.clone()]),
            (Some(cursor_of(&deleted, now - 2_000)), vec![as_p2.clone(), older.clone()]),
            (Some(cursor_of(&older, now - 4_000)), Vec::new()),
        ] {
            let page = q!(harness, replays_list_with_modes(&a.id, 2, before));
            let ids: Vec<String> = page.iter().map(|replay| replay.id.clone()).collect();
            assert_eq!(ids, expected);
        }
        let for_c = q!(harness, replays_list_with_modes(&c.id, 10, None));
        let ids: Vec<String> = for_c.iter().map(|replay| replay.id.clone()).collect();
        assert_eq!(ids, vec![others]);

        let read = must(q!(harness, replays_get(&newer)), "the replay");
        let mode = q!(harness, matches_mode_of(&newer));
        assert_eq!(ReplayListRow::of(read, mode), listed[0]);
        let purged = must(q!(harness, replays_get(&no_log)), "the purged replay");
        assert_eq!(purged.actions, 0);
        for missing in [no_result, live, id()] {
            assert!(q!(harness, replays_get(&missing)).is_none(), "{missing}");
        }
    }

    /// The tail `a_match` leaves.
    async fn finish_match(harness: &StoreHarness, match_id: &str, (p1, p2): (&str, &str), ended_at: i64) {
        q!(harness, matches_append_actions(&[action_row(match_id, 1, "p1", "n1", harness.now())]));
        let row: ResultRow = from(json!({
            "matchId": match_id,
            "players": [p1, p2],
            "winnerProfileId": p1,
            "reason": "concede",
            "turns": 3,
            "endedAt": ended_at,
            "ratingBefore": [1000, 1000],
            "ratingAfter": [1000, 1000],
        }));
        q!(harness, results_insert(&row));
        q!(harness, matches_finish(match_id, ended_at));
    }

    /// #10124: the page open's one read answers what the three reads it stands for answer.
    async fn page_open_matches_the_separate_reads(
        harness: &StoreHarness,
        id: &str,
    ) -> Option<ReplayPageOpen> {
        let open = q!(harness, replays_page_open(id));
        let seats = q!(harness, matches_seats(id));
        let replay = q!(harness, replays_get(id));
        let mode = q!(harness, matches_mode_of(id));
        let expected = seats.map(|seats| ReplayPageOpen { seats, replay, mode });
        assert_eq!(open, expected, "{}: {id}", harness.name);
        open
    }

    /// For every limit and offset, each mode (series game, rematch's own, room, tickets, none);
    /// resultless, logless, live and foreign rows are left out. #4712: Postgres reads each seat apart
    /// and merges, the id breaking a tie.
    async fn replays_list_with_modes_matches_the_per_row_reads(harness: &StoreHarness) {
        let [a, b, gone, c] = active_profiles(harness).await;
        let now = harness.now();

        let plain = a_match(harness, (&a.id, &b.id), 2, Some(now - 9_000), true).await;
        let tied = a_match(harness, (&c.id, &a.id), 1, Some(now - 9_000), true).await;

        // R672.
        let rematch_id = id();
        let rematch: MatchRow =
            from(spread(j(&match_row(&rematch_id, &a.id, &b.id, harness, now)), json!({ "mode": "random" })));
        q!(harness, matches_create(&rematch));
        finish_match(harness, &rematch_id, (&a.id, &b.id), now - 8_000).await;

        let room: Room = from(json!({
            "code": "ABC234",
            "hostProfileId": a.id,
            "mode": "bo1",
            "hostDeck": deck_of(harness, 0),
            "hostTrio": null,
            "catalogVersion": harness.catalog_version,
            "createdAt": now,
            "expiresAt": now + 600_000,
            "guestProfileId": null,
            "matchId": null,
        }));
        q!(harness, rooms_create(&room));
        let room_match = id();
        must(q!(harness, rooms_claim("ABC234", &b.id, &room_match, now)), "the claim");
        q!(harness, matches_create(&match_row(&room_match, &a.id, &b.id, harness, now)));
        finish_match(harness, &room_match, (&a.id, &b.id), now - 7_000).await;

        let tickets: Vec<Ticket> = [&a.id, &b.id]
            .into_iter()
            .map(|profile_id| {
                from(json!({
                    "id": id(),
                    "profileId": profile_id,
                    "rating": 1000,
                    "mode": "random",
                    "deck": [],
                    "trio": null,
                    "catalogVersion": harness.catalog_version,
                    "enqueuedAt": now,
                    "status": "open",
                    "matchId": null,
                }))
            })
            .collect();
        for row in &tickets {
            q!(harness, tickets_insert(row));
        }
        let queue_match = id();
        assert!(q!(harness, tickets_claim_pair(&tickets[0].id, &tickets[1].id, &queue_match, now)));
        q!(harness, matches_create(&match_row(&queue_match, &a.id, &b.id, harness, now)));
        finish_match(harness, &queue_match, (&a.id, &b.id), now - 6_000).await;

        let series_game = id();
        let series: SeriesRow = from(json!({
            "id": id(),
            "sides": [
                { "profileId": a.id, "trio": j(&frozen_trio(harness, Some("Mine"))), "wins": 0, "pick": null },
                { "profileId": b.id, "trio": j(&frozen_trio(harness, Some("Theirs"))), "wins": 0, "pick": null },
            ],
            "catalogVersion": harness.catalog_version,
            "seedBase": "series-seed",
            "status": "playing",
            "games": [{ "gameNo": 2, "matchId": series_game, "slots": [0, 1], "first": "p2", "winner": null, "reason": null }],
            "nextMatchId": series_game,
            "pickDeadline": null,
            "winner": null,
            "endReason": null,
            "ratingBefore": null,
            "ratingAfter": null,
            "createdAt": now,
            "updatedAt": now,
            "endedAt": null,
            "version": 1,
        }));
        q!(harness, series_create(&series));
        q!(harness, matches_create(&match_row(&series_game, &b.id, &a.id, harness, now)));
        finish_match(harness, &series_game, (&b.id, &a.id), now - 5_000).await;

        let deleted = a_match(harness, (&a.id, &gone.id), 1, Some(now - 4_000), true).await;
        assert!(q!(harness, profiles_remove(&gone.id)));

        let no_result = a_match(harness, (&a.id, &b.id), 1, Some(now - 3_000), false).await;
        let no_log = a_match(harness, (&a.id, &b.id), 0, Some(now - 2_000), true).await;
        let live = a_match(harness, (&a.id, &b.id), 1, None, false).await;
        let others = a_match(harness, (&b.id, &c.id), 1, Some(now - 1_000), true).await;

        let mut ties = [plain.as_str(), tied.as_str()];
        ties.sort_by(|x, y| y.cmp(x));
        let order = [
            deleted.as_str(),
            series_game.as_str(),
            queue_match.as_str(),
            room_match.as_str(),
            rematch_id.as_str(),
            ties[0],
            ties[1],
        ];
        let mut whole: Vec<ReplayListRow> = Vec::with_capacity(order.len());
        for id in order {
            let replay = must(q!(harness, replays_get(id)), "the replay");
            let mode = q!(harness, matches_mode_of(id));
            whole.push(ReplayListRow::of(replay, mode));
        }
        for (limit, offset) in [
            (10, 0),
            (3, 0),
            (3, 2),
            (2, 4),
            (10, 4),
            (2, 10),
            (7, 0),
            (1, 5),
            (1, 6),
            (2, 5),
            (0, 0),
            (3, i64::MAX),
        ] {
            // The cursor is the edge of the row the offset starts at: none for the top, else the row
            // before it, and the last row's once the offset runs past the end.
            let before = if offset == 0 {
                None
            } else {
                let anchor = usize::try_from(offset)
                    .ok()
                    .and_then(|at| whole.get(at.saturating_sub(1)))
                    .or(whole.last())
                    .expect("a row");
                Some(ReplayCursor { ended_at: anchor.result.ended_at, id: anchor.id.clone() })
            };
            let expected: Vec<ReplayListRow> = whole
                .iter()
                .skip(usize::try_from(offset).unwrap_or(usize::MAX))
                .take(usize::try_from(limit).unwrap_or(0))
                .cloned()
                .collect();
            assert_eq!(
                q!(harness, replays_list_with_modes(&a.id, limit, before)),
                expected,
                "limit {limit} offset {offset}",
            );
        }

        let batched = q!(harness, replays_list_with_modes(&a.id, 10, None));
        let ids: Vec<&str> = batched.iter().map(|entry| entry.id.as_str()).collect();
        assert_eq!(ids, order);
        for missing in [&no_result, &no_log, &live, &others] {
            assert!(!ids.contains(&missing.as_str()), "{missing}");
        }
        let mode_of = |id: &str| batched.iter().find(|entry| entry.id == id).map(|entry| j(&entry.mode));
        assert_eq!(mode_of(&plain), Some(Value::Null));
        assert_eq!(mode_of(&rematch_id), Some(json!("random")));
        assert_eq!(mode_of(&room_match), Some(json!("bo1")));
        assert_eq!(mode_of(&queue_match), Some(json!("random")));
        assert_eq!(mode_of(&series_game), Some(json!("bo3")));
        assert_eq!(mode_of(&deleted), Some(Value::Null));

        // #10124: a page open of each, in one read.
        for id in order {
            let open = must(page_open_matches_the_separate_reads(harness, id).await, "the open");
            assert!(open.replay.is_some(), "{id}");
            assert_eq!(Some(j(&open.mode)), mode_of(id), "{id}");
        }
        let purged = must(page_open_matches_the_separate_reads(harness, &no_log).await, "the open");
        assert_eq!(purged.replay.map(|replay| replay.actions), Some(0));

        let reserved_room: Room = from(spread(j(&room), json!({ "code": "DEF567", "hostProfileId": c.id })));
        q!(harness, rooms_create(&reserved_room));
        let room_reservation = id();
        must(q!(harness, rooms_claim("DEF567", &b.id, &room_reservation, now)), "the claim");
        let waiting: Vec<Ticket> = [&a.id, &c.id]
            .into_iter()
            .map(|profile_id| from(spread(j(&tickets[0]), json!({ "id": id(), "profileId": profile_id }))))
            .collect();
        for row in &waiting {
            q!(harness, tickets_insert(row));
        }
        let queue_reservation = id();
        assert!(q!(harness, tickets_claim_pair(&waiting[0].id, &waiting[1].id, &queue_reservation, now)));
        for (unfinished, phase) in [
            (&no_result, MatchPhase::Over),
            (&live, MatchPhase::Live),
            (&room_reservation, MatchPhase::Open),
            (&queue_reservation, MatchPhase::Open),
        ] {
            let open = must(page_open_matches_the_separate_reads(harness, unfinished).await, "the open");
            assert_eq!((open.seats.phase, open.replay), (phase, None), "{unfinished}");
        }
        for unknown in [id().as_str(), "not-a-match"] {
            assert_eq!(page_open_matches_the_separate_reads(harness, unknown).await, None);
        }

        // Every result column apart from its neighbor, so none can be read as another.
        let rated: ResultRow = from(json!({
            "matchId": no_result,
            "players": [a.id, b.id],
            "winnerProfileId": b.id,
            "reason": "concede",
            "turns": 7,
            "endedAt": now - 2_500,
            "ratingBefore": [1100, 1200],
            "ratingAfter": [1090, 1210],
        }));
        q!(harness, results_insert(&rated));
        let open = must(page_open_matches_the_separate_reads(harness, &no_result).await, "the open");
        assert_eq!(open.replay.map(|replay| replay.result), Some(rated));
    }

    /// R8805000: unranked games with no seat a bot token drove, over with a result and a kept log, newest
    /// first and paged, each seat looking no further than its `lookback` newest finished matches.
    async fn r8805000_the_recent_read_is_the_same_in_both_stores(harness: &StoreHarness) {
        let [a, b, c, gone, d, e] = active_profiles(harness).await;
        let now = harness.now();
        let loadouts = |first: bool, second: bool| {
            let seat = |automated| Loadout { automated, ..Loadout::defaults() };
            json!({ "loadouts": j(&(seat(first), seat(second))) })
        };

        // Listed, in both seats: no frozen loadouts, or loadouts with no token at either seat.
        let oldest = a_match(harness, (&a.id, &b.id), 1, Some(now - 10_000), true).await;
        let as_p2 = a_match(harness, (&b.id, &a.id), 1, Some(now - 9_000), true).await;
        let people =
            a_match_of(harness, (&a.id, &c.id), loadouts(false, false), 1, Some(now - 8_000), true).await;
        let tie_p1 = a_match(harness, (&a.id, &b.id), 1, Some(now - 7_000), true).await;
        let tie_p2 = a_match(harness, (&c.id, &a.id), 1, Some(now - 7_000), true).await;
        let deleted = a_match(harness, (&a.id, &gone.id), 1, Some(now - 6_000), true).await;
        assert!(q!(harness, profiles_remove(&gone.id)));

        // Left out, all newer: a token at either seat or both, ranked, no result, a purged log and a live game.
        for (players, automated, ago) in [
            ((&a, &b), (true, false), 5_000),
            ((&a, &b), (false, true), 4_900),
            ((&c, &a), (true, true), 4_800),
        ] {
            let extra = loadouts(automated.0, automated.1);
            a_match_of(harness, (&players.0.id, &players.1.id), extra, 1, Some(now - ago), true).await;
        }
        let ranked = json!({ "ranked": true });
        a_match_of(harness, (&a.id, &b.id), ranked.clone(), 1, Some(now - 4_000), true).await;
        a_match_of(harness, (&b.id, &a.id), ranked.clone(), 1, Some(now - 3_900), true).await;
        a_match(harness, (&a.id, &b.id), 1, Some(now - 3_000), false).await;
        a_match(harness, (&a.id, &b.id), 0, Some(now - 2_000), true).await;
        a_match(harness, (&a.id, &b.id), 1, None, false).await;
        a_match(harness, (&b.id, &c.id), 1, Some(now - 1_000), true).await;

        let game = |id: &str, opponent: &str, ago: i64| RecentGame {
            id: id.to_string(),
            opponent: opponent.to_string(),
            ended_at: now - ago,
        };
        let mut ties = [game(&tie_p1, &b.id, 7_000), game(&tie_p2, &c.id, 7_000)];
        ties.sort_by(|x, y| y.id.cmp(&x.id));
        let [first_tie, second_tie] = ties;
        let whole = vec![
            game(&deleted, "", 6_000),
            first_tie,
            second_tie,
            game(&people, &c.id, 8_000),
            game(&as_p2, &b.id, 9_000),
            game(&oldest, &b.id, 10_000),
        ];
        // A deleted account's seat reads as the empty id in Postgres; the fake keeps the id (a known
        // divergence), and either names no profile to list.
        let emptied = |mut games: Vec<RecentGame>| {
            for game in &mut games {
                if game.opponent == gone.id {
                    game.opponent = String::new();
                }
            }
            games
        };
        assert_eq!(emptied(q!(harness, replays_recent_people(&a.id, 50, 100, None))), whole);

        // Pages of two, the tie on `ended_at` across the first cursor.
        let mut paged: Vec<RecentGame> = Vec::new();
        let mut before = None;
        for _ in 0..=whole.len() {
            let page = q!(harness, replays_recent_people(&a.id, 2, 100, before.take()));
            let Some(last) = page.last() else {
                break;
            };
            before = Some(ReplayCursor { ended_at: last.ended_at, id: last.id.clone() });
            paged.extend(page);
        }
        assert_eq!(emptied(paged), whole);

        // The lookback counts a seat's finished matches below the cursor, listed or not, in either seat.
        let older = a_match(harness, (&d.id, &e.id), 1, Some(now - 10_000), true).await;
        a_match_of(harness, (&d.id, &e.id), ranked, 1, Some(now - 500), true).await;
        for (me, them) in [(&d, &e), (&e, &d)] {
            let expected = vec![game(&older, &them.id, 10_000)];
            assert!(q!(harness, replays_recent_people(&me.id, 50, 1, None)).is_empty());
            assert_eq!(q!(harness, replays_recent_people(&me.id, 50, 2, None)), expected);
            let past = ReplayCursor { ended_at: now - 501, id: id() };
            assert_eq!(q!(harness, replays_recent_people(&me.id, 50, 1, Some(past))), expected);
        }
    }

    both_stores!(
        r768_lists_finished_matches_with_a_kept_log_newest_first,
        replays_list_with_modes_matches_the_per_row_reads,
        r8805000_the_recent_read_is_the_same_in_both_stores
    );
}

mod purge_expired {
    use super::*;

    async fn deletes_activations_and_finished_logs_older_than_the_cutoffs_and_nothing_newer(
        harness: &StoreHarness,
    ) {
        let [a, b] = active_profiles(harness).await;
        let now = harness.now();
        let day: i64 = 86_400_000;
        for (ip_hash, days) in [("ip-old", 31), ("ip-new", 29)] {
            let row = AccountActivation {
                profile_id: Some(a.id.clone()),
                ip_hash: ip_hash.to_string(),
                at: now - days * day,
            };
            q!(harness, activations_append(&row));
        }

        let (old_match, recent_match, live_match) = (id(), id(), id());
        for match_id in [&old_match, &recent_match, &live_match] {
            q!(harness, matches_create(&match_row(match_id, &a.id, &b.id, harness, now)));
            q!(harness, matches_append_actions(&[action_row(match_id, 1, "p1", "n1", now)]));
        }
        q!(harness, matches_finish(&old_match, now - 91 * day));
        q!(harness, matches_finish(&recent_match, now - 89 * day));

        let cutoffs: RetentionPurgeInput = from(json!({
            "activationsBefore": now - 30 * day,
            "matchActionsEndedBefore": now - 90 * day,
            "playTelemetryEndedBefore": now - 365 * day,
            "gameRecordsRecordedBefore": now - 7 * day,
        }));
        let purged = q!(harness, purge_expired(&cutoffs));
        assert_eq!(
            j(&purged),
            json!({ "activations": 1, "matchActions": 1, "playTelemetry": 0, "gameRecords": 0 })
        );
        assert_eq!(
            q!(harness, activations_clusters(0)),
            [InviteCluster { ip_hash: "ip-new".to_string(), accounts: 1, activations: 1 }]
        );
        assert!(q!(harness, matches_actions(&old_match)).is_empty());
        assert_eq!(q!(harness, matches_actions(&recent_match)).len(), 1);
        assert_eq!(q!(harness, matches_actions(&live_match)).len(), 1);
        assert!(q!(harness, matches_get(&old_match)).is_some());
    }

    both_stores!(deletes_activations_and_finished_logs_older_than_the_cutoffs_and_nothing_newer);
}

/// R1442 (migration 0029): keyed by match and seat, naming no profile.
mod r1442_play_telemetry {
    use super::*;

    const DAY: i64 = 86_400_000;

    /// A timing per seat, an emote, both seats' signals; `think_ms` lets a second write differ.
    fn telemetry(match_id: &str, think_ms: i64) -> PlayTelemetry {
        from(json!({
            "actionTimings": [
                {
                    "matchId": match_id, "seat": "p1", "seq": 1, "actionKind": "mulligan", "legalCount": 2,
                    "turn": 0, "thinkMs": think_ms, "clockLeftMs": 29_000, "firstInTurn": true,
                    "rankBucket": "raisin", "pilot": "human",
                },
                {
                    "matchId": match_id, "seat": "p2", "seq": 2, "actionKind": "endTurn", "legalCount": 5,
                    "turn": 1, "thinkMs": 640, "firstInTurn": false, "pilot": "human",
                },
            ],
            "emoteEvents": [
                {
                    "matchId": match_id, "seat": "p2", "ordinal": 0, "emoteId": "greetings", "turn": 1,
                    "triggerEvent": "drawn", "msSinceTrigger": 250, "replyToOpponentMs": 900,
                    "pilot": "human",
                },
            ],
            "matchSignals": [
                {
                    "matchId": match_id, "seat": "p1", "drawOffers": 1, "drawAccepted": false,
                    "rematchOffered": false, "rematchAccepted": false, "timeouts": 0, "pilot": "human",
                },
                {
                    "matchId": match_id, "seat": "p2", "concededTurn": 3, "concedeEvalDeficit": 12.5,
                    "drawOffers": 0, "drawAccepted": true, "rematchOffered": false,
                    "rematchAccepted": false, "timeouts": 2, "pilot": "ai",
                },
            ],
        }))
    }

    async fn a_match(harness: &StoreHarness, p1: &str, p2: &str, ended_at: Option<i64>) -> String {
        let match_id = id();
        let now = harness.now();
        q!(harness, matches_create(&match_row(&match_id, p1, p2, harness, now)));
        if let Some(at) = ended_at {
            q!(harness, matches_finish(&match_id, at));
        }
        match_id
    }

    async fn seats_of(harness: &StoreHarness, match_id: &str) -> Value {
        let held = j(&q!(harness, play_telemetry_of(match_id)));
        let seats = |table: &str| -> Vec<Value> {
            held[table].as_array().into_iter().flatten().map(|row| row["seat"].clone()).collect()
        };
        json!({
            "timings": seats("actionTimings"),
            "emotes": seats("emoteEvents"),
            "signals": seats("matchSignals"),
        })
    }

    async fn round_trips_and_a_second_write_changes_nothing(harness: &StoreHarness) {
        let [a, b] = active_profiles(harness).await;
        let match_id = a_match(harness, &a.id, &b.id, Some(harness.now())).await;
        let written = telemetry(&match_id, 1_500);
        q!(harness, play_telemetry_insert(&written));
        assert_eq!(j(&q!(harness, play_telemetry_of(&match_id))), j(&written));

        q!(harness, play_telemetry_insert(&telemetry(&match_id, 9_999)));
        assert_eq!(j(&q!(harness, play_telemetry_of(&match_id))), j(&written));
        assert_eq!(j(&q!(harness, play_telemetry_timings())), j(&written.action_timings));
        assert_eq!(j(&q!(harness, play_telemetry_of(&id()))), j(&PlayTelemetry::default()));
    }

    async fn a_rematch_note_marks_only_its_seat(harness: &StoreHarness) {
        let [a, b] = active_profiles(harness).await;
        let match_id = a_match(harness, &a.id, &b.id, Some(harness.now())).await;
        q!(harness, play_telemetry_insert(&telemetry(&match_id, 1_500)));
        let marks = |held: &Value| -> Vec<(bool, bool)> {
            held["matchSignals"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|row| (row["rematchOffered"] == json!(true), row["rematchAccepted"] == json!(true)))
                .collect()
        };

        q!(harness, play_telemetry_note_rematch(&match_id, from(json!("p1")), false));
        let held = j(&q!(harness, play_telemetry_of(&match_id)));
        assert_eq!(marks(&held), vec![(true, false), (false, false)]);

        q!(harness, play_telemetry_note_rematch(&match_id, from(json!("p2")), true));
        q!(harness, play_telemetry_note_rematch(&match_id, from(json!("p2")), false));
        let held = j(&q!(harness, play_telemetry_of(&match_id)));
        assert_eq!(marks(&held), vec![(true, false), (true, true)]);
        assert_eq!(held["matchSignals"][1]["timeouts"], 2);

        q!(harness, play_telemetry_note_rematch(&id(), from(json!("p1")), true));
    }

    async fn rows_for_a_match_the_store_does_not_hold_are_refused_and_the_result_stands(
        harness: &StoreHarness,
    ) {
        let [a, b] = active_profiles(harness).await;
        let now = harness.now();
        let match_id = a_match(harness, &a.id, &b.id, None).await;
        let result: ResultRow = from(json!({
            "matchId": match_id,
            "players": [a.id, b.id],
            "winnerProfileId": a.id,
            "reason": "concede",
            "turns": 3,
            "endedAt": now,
            "ratingBefore": [1000, 1000],
            "ratingAfter": [1016, 984],
        }));
        q!(harness, results_insert(&result));
        q!(harness, matches_finish(&match_id, now));

        let mut stray = telemetry(&match_id, 1_500);
        stray.match_signals[1].match_id = id();
        let refused = call!(harness, play_telemetry_insert(&stray));
        assert!(refused.is_err(), "{}: a row naming no match was written", harness.name);

        assert_eq!(j(&q!(harness, play_telemetry_of(&match_id))), j(&PlayTelemetry::default()));
        assert_eq!(j(&must(q!(harness, results_get_by_match(&match_id)), "the result")), j(&result));
    }

    async fn deleting_an_account_deletes_its_seats_rows_only(harness: &StoreHarness) {
        let [gone, other] = active_profiles(harness).await;
        let now = harness.now();
        let first = a_match(harness, &gone.id, &other.id, Some(now)).await;
        let second = a_match(harness, &other.id, &gone.id, Some(now)).await;
        for match_id in [&first, &second] {
            q!(harness, play_telemetry_insert(&telemetry(match_id, 1_500)));
        }

        assert!(q!(harness, profiles_remove(&gone.id)));

        assert_eq!(
            seats_of(harness, &first).await,
            json!({ "timings": ["p2"], "emotes": ["p2"], "signals": ["p2"] })
        );
        assert_eq!(
            seats_of(harness, &second).await,
            json!({ "timings": ["p1"], "emotes": [], "signals": ["p1"] })
        );
    }

    async fn no_write_after_an_account_is_deleted_puts_its_seats_rows_back(harness: &StoreHarness) {
        let [gone, other, also_gone] = active_profiles(harness).await;
        let now = harness.now();
        let kept = a_match(harness, &gone.id, &other.id, Some(now - DAY)).await;
        let orphaned = a_match(harness, &gone.id, &also_gone.id, Some(now - DAY)).await;
        for match_id in [&kept, &orphaned] {
            q!(harness, matches_append_actions(&[action_row(match_id, 1, "p1", "n1", now)]));
        }
        assert!(q!(harness, profiles_remove(&gone.id)));
        assert!(q!(harness, profiles_remove(&also_gone.id)));

        q!(harness, play_telemetry_insert(&telemetry(&kept, 1_500)));
        assert_eq!(
            seats_of(harness, &kept).await,
            json!({ "timings": ["p2"], "emotes": ["p2"], "signals": ["p2"] })
        );
        q!(harness, play_telemetry_insert(&telemetry(&orphaned, 1_500)));
        assert_eq!(j(&q!(harness, play_telemetry_of(&orphaned))), j(&PlayTelemetry::default()));
    }

    async fn the_purge_deletes_telemetry_past_its_cutoff(harness: &StoreHarness) {
        let [a, b] = active_profiles(harness).await;
        let now = harness.now();
        let old = a_match(harness, &a.id, &b.id, Some(now - 366 * DAY)).await;
        let recent = a_match(harness, &a.id, &b.id, Some(now - 364 * DAY)).await;
        let live = a_match(harness, &a.id, &b.id, None).await;
        for match_id in [&old, &recent, &live] {
            q!(harness, play_telemetry_insert(&telemetry(match_id, 1_500)));
        }

        let cutoffs: RetentionPurgeInput = from(json!({
            "activationsBefore": now - 30 * DAY,
            "matchActionsEndedBefore": now - 90 * DAY,
            "playTelemetryEndedBefore": now - 365 * DAY,
            "gameRecordsRecordedBefore": now - 7 * DAY,
        }));
        let purged = q!(harness, purge_expired(&cutoffs));
        assert_eq!(
            j(&purged),
            json!({ "activations": 0, "matchActions": 0, "playTelemetry": 5, "gameRecords": 0 })
        );
        assert_eq!(j(&q!(harness, play_telemetry_of(&old))), j(&PlayTelemetry::default()));
        for kept in [&recent, &live] {
            assert_eq!(j(&q!(harness, play_telemetry_of(kept))), j(&telemetry(kept, 1_500)));
        }
        assert!(q!(harness, matches_get(&old)).is_some());
    }

    /// Ranked or not, with result and telemetry. A `swapped` one ended after a Glitch's swap (R677),
    /// crediting each seat to the account that began in the other.
    async fn finished_with(
        harness: &StoreHarness,
        players: (&str, &str),
        swapped: bool,
        ranked: bool,
        winner: Option<&str>,
        reason: &str,
        turns: i64,
    ) -> String {
        let match_id = id();
        let now = harness.now();
        let mut row = match_row(&match_id, players.0, players.1, harness, now);
        row.ranked = ranked.then_some(true);
        q!(harness, matches_create(&row));
        q!(harness, matches_finish(&match_id, now));
        let credited = if swapped { [players.1, players.0] } else { [players.0, players.1] };
        let result: ResultRow = from(json!({
            "matchId": match_id,
            "players": credited,
            "winnerProfileId": winner,
            "reason": reason,
            "turns": turns,
            "endedAt": now,
            "ratingBefore": [1000, 1000],
            "ratingAfter": [1000, 1000],
        }));
        q!(harness, results_insert(&result));
        q!(harness, play_telemetry_insert(&telemetry(&match_id, 1_500)));
        match_id
    }

    async fn r639000_the_fit_reads_hold_emotes_and_signals_with_outcomes(harness: &StoreHarness) {
        let [a, b] = active_profiles(harness).await;
        let won = finished_with(harness, (&a.id, &b.id), false, true, Some(&a.id), "concede", 7).await;
        let drawn = finished_with(harness, (&b.id, &a.id), false, false, None, "draw-accepted", 9).await;
        let series_game =
            finished_with(harness, (&b.id, &a.id), false, true, Some(&a.id), "hero-death", 11).await;
        let swapped = finished_with(harness, (&a.id, &b.id), true, true, Some(&a.id), "hero-death", 13).await;
        let now = harness.now();
        let series: SeriesRow = from(json!({
            "id": id(),
            "sides": [
                { "profileId": b.id, "trio": j(&frozen_trio(harness, Some("Mine"))), "wins": 0, "pick": null },
                { "profileId": a.id, "trio": j(&frozen_trio(harness, Some("Theirs"))), "wins": 1, "pick": null },
            ],
            "catalogVersion": harness.catalog_version,
            "seedBase": "series-seed",
            "status": "picking",
            "games": [{
                "gameNo": 1, "matchId": series_game, "slots": [0, 0], "first": "p1",
                "winner": "p2", "reason": "hero-death",
            }],
            "nextMatchId": id(),
            "pickDeadline": now + 60_000,
            "winner": null,
            "endReason": null,
            "ratingBefore": null,
            "ratingAfter": null,
            "createdAt": now,
            "updatedAt": now,
            "endedAt": null,
            "version": 1,
        }));
        q!(harness, series_create(&series));
        let live = a_match(harness, &a.id, &b.id, None).await;
        q!(harness, play_telemetry_insert(&telemetry(&live, 1_500)));

        let mut matches = [won.clone(), drawn.clone(), series_game.clone(), swapped.clone(), live.clone()];
        matches.sort();
        let emotes = q!(harness, play_telemetry_emotes());
        let expected: Vec<Value> = matches
            .iter()
            .flat_map(|match_id| telemetry(match_id, 1_500).emote_events.iter().map(j).collect::<Vec<_>>())
            .collect();
        assert_eq!(emotes.iter().map(j).collect::<Vec<_>>(), expected, "{}", harness.name);

        let outcomes = q!(harness, play_telemetry_outcomes());
        let read: Vec<(String, Value, Value, Value, i64, bool)> = outcomes
            .iter()
            .map(|row| {
                (
                    row.signal.match_id.clone(),
                    j(&row.signal.seat),
                    j(&row.won),
                    j(&row.reason),
                    row.turns,
                    row.rematchable,
                )
            })
            .collect();
        let mut ended = vec![
            (won.clone(), json!("p1"), json!(true), json!("concede"), 7, true),
            (won.clone(), json!("p2"), json!(false), json!("concede"), 7, true),
            (drawn.clone(), json!("p1"), Value::Null, json!("draw-accepted"), 9, false),
            (drawn.clone(), json!("p2"), Value::Null, json!("draw-accepted"), 9, false),
            (series_game.clone(), json!("p1"), json!(false), json!("hero-death"), 11, false),
            (series_game.clone(), json!("p2"), json!(true), json!("hero-death"), 11, false),
            (swapped.clone(), json!("p1"), json!(true), json!("hero-death"), 13, true),
            (swapped.clone(), json!("p2"), json!(false), json!("hero-death"), 13, true),
        ];
        ended.sort_by(|x, y| x.0.cmp(&y.0).then(x.1.to_string().cmp(&y.1.to_string())));
        assert_eq!(read, ended, "{}", harness.name);
        let first = &outcomes[0];
        let written = telemetry(&first.signal.match_id, 1_500);
        assert_eq!(first.signal, written.match_signals[0]);
    }

    both_stores!(
        round_trips_and_a_second_write_changes_nothing,
        a_rematch_note_marks_only_its_seat,
        rows_for_a_match_the_store_does_not_hold_are_refused_and_the_result_stands,
        deleting_an_account_deletes_its_seats_rows_only,
        no_write_after_an_account_is_deleted_puts_its_seats_rows_back,
        r639000_the_fit_reads_hold_emotes_and_signals_with_outcomes,
        the_purge_deletes_telemetry_past_its_cutoff,
    );
}

// The ladder bots (R1453, R1454, R1452, migration 0032)
mod bots {
    use super::*;
    use jackioh_server::bots::cosmetics::BotCosmetics;

    const DAY: i64 = 86_400_000;

    pub(super) fn new_bot(strength: usize, created_at: i64, seed_rating: f64) -> NewBot {
        from(json!({
            "profileId": id(),
            "strength": strength,
            "speed": 1.25,
            "persona": "polite",
            "activeFromHour": 9,
            "activeHours": 12,
            "decks": [],
            "decksCatalogVersion": null,
            "createdAt": created_at,
            "seedRating": seed_rating,
        }))
    }

    fn deck(harness: &StoreHarness) -> BotDeck {
        from(json!({ "cards": deck_of(harness, 0), "portrait": "vanilla" }))
    }

    fn ticket(harness: &StoreHarness, profile_id: &str) -> Ticket {
        from(json!({
            "id": id(),
            "profileId": profile_id,
            "rating": 1000,
            "mode": "bo1",
            "deck": deck_of(harness, 0),
            "portrait": null,
            "trio": null,
            "catalogVersion": harness.catalog_version,
            "enqueuedAt": harness.now(),
            "status": "open",
            "matchId": null,
        }))
    }

    fn conquest_ticket(harness: &StoreHarness, profile_id: &str) -> Ticket {
        from(spread(
            j(&ticket(harness, profile_id)),
            json!({ "mode": "bo3", "deck": [], "trio": j(&frozen_trio(harness, None)) }),
        ))
    }

    async fn played(harness: &StoreHarness, p1: &str, p2: &str, ended_at: i64) -> String {
        let match_id = id();
        q!(harness, matches_create(&match_row(&match_id, p1, p2, harness, ended_at)));
        q!(harness, matches_finish(&match_id, ended_at));
        let result: ResultRow = from(json!({
            "matchId": match_id,
            "players": [p1, p2],
            "winnerProfileId": p1,
            "reason": "concede",
            "turns": 4,
            "endedAt": ended_at,
            "ratingBefore": [1000, 1000],
            "ratingAfter": [1000, 1000],
        }));
        q!(harness, results_insert(&result));
        match_id
    }

    async fn r1454_bots_create_and_list(harness: &StoreHarness) {
        let now = harness.now();
        let older = new_bot(0, now - 3 * DAY, 800.0);
        let newer = new_bot(4, now - DAY, 1200.0);
        q!(harness, bots_create(&newer));
        q!(harness, bots_create(&older));

        let listed = q!(harness, bots_list());
        assert_eq!(
            listed.iter().map(|bot| bot.profile_id.clone()).collect::<Vec<_>>(),
            vec![older.profile_id.clone(), newer.profile_id.clone()],
            "oldest profile first"
        );
        let first = &listed[0];
        assert_eq!(
            (first.strength, first.speed, first.persona, first.active_from_hour, first.active_hours),
            (0, 1.25, PersonaName::Polite, 9, 12)
        );
        assert_eq!(first.created_at, now - 3 * DAY);
        assert_eq!((first.rating, listed[1].rating), (800.0, 1200.0));
        assert!(first.decks.is_empty() && first.decks_catalog_version.is_none());
        assert!(first.retired_at.is_none() && first.in_match_id.is_none());

        let profile = must(q!(harness, profiles_get_by_id(&older.profile_id)), "the bot's profile");
        assert_eq!(profile.kind, ProfileKind::Bot);
        assert_eq!(profile.status, ProfileStatus::Active);
        assert_eq!(profile.username_base, "Player");
        assert!(profile.username_tag.is_some());
        let rating = must(q!(harness, ranked_bot(&older.profile_id, Ladder::Constructed)), "its R610 row");
        assert_eq!((rating.glicko.rating, rating.games), (800.0, 0));

        let person = active_profile(harness, None).await;
        assert_eq!(person.kind, ProfileKind::Human);
    }

    async fn r1454_retire_and_decks(harness: &StoreHarness) {
        let now = harness.now();
        let bot = new_bot(2, now - DAY, 1000.0);
        q!(harness, bots_create(&bot));

        q!(harness, bots_set_retired(&bot.profile_id, Some(now)));
        assert_eq!(q!(harness, bots_list())[0].retired_at, Some(now));
        q!(harness, bots_set_retired(&bot.profile_id, None));
        assert_eq!(q!(harness, bots_list())[0].retired_at, None);

        let decks = vec![deck(harness)];
        q!(harness, bots_set_decks(&bot.profile_id, &decks, "core-9"));
        let listed = q!(harness, bots_list());
        assert_eq!(listed[0].decks, decks);
        assert_eq!(listed[0].decks_catalog_version.as_deref(), Some("core-9"));

        let unknown = id();
        assert!(call!(harness, bots_set_retired(&unknown, Some(now))).is_err());
        assert!(call!(harness, bots_set_decks(&unknown, &decks, "core-9")).is_err());
    }

    async fn r1453_claim_for_bot_is_single_shot(harness: &StoreHarness) {
        let now = harness.now();
        let [a, b] = active_profiles(harness).await;
        let bot = new_bot(2, now - DAY, 1000.0);
        q!(harness, bots_create(&bot));
        let ta = ticket(harness, &a.id);
        let tb = ticket(harness, &b.id);
        q!(harness, tickets_insert(&ta));
        q!(harness, tickets_insert(&tb));

        let match_id = id();
        assert!(q!(harness, tickets_claim_for_bot(&ta.id, &bot.profile_id, &match_id, now)));
        let claimed = j(&must(q!(harness, tickets_get(&ta.id)), "ticket a"));
        assert_eq!(claimed["status"], "matched");
        assert_eq!(claimed["matchId"], match_id.as_str());
        assert_eq!(q!(harness, bots_list())[0].in_match_id.as_deref(), Some(match_id.as_str()));

        assert!(!q!(harness, tickets_claim_for_bot(&ta.id, &bot.profile_id, &id(), now)));
        assert!(!q!(harness, tickets_claim_for_bot(&tb.id, &bot.profile_id, &id(), now)));
        assert_eq!(j(&must(q!(harness, tickets_get(&tb.id)), "ticket b"))["status"], "open");

        let retired = new_bot(2, now - DAY, 1000.0);
        q!(harness, bots_create(&retired));
        q!(harness, bots_set_retired(&retired.profile_id, Some(now)));
        assert!(!q!(harness, tickets_claim_for_bot(&tb.id, &retired.profile_id, &id(), now)));
        assert!(!q!(harness, tickets_claim_for_bot(&tb.id, &a.id, &id(), now)));
        assert_eq!(q!(harness, tickets_count_open()), 1);
    }

    async fn r1453_a_pair_claim_that_lost_to_a_bot_leaves_the_other_ticket_queued(harness: &StoreHarness) {
        let now = harness.now();
        let [a, b] = active_profiles(harness).await;
        let bot = new_bot(2, now - DAY, 1000.0);
        q!(harness, bots_create(&bot));
        let ta = ticket(harness, &a.id);
        let tb = ticket(harness, &b.id);
        q!(harness, tickets_insert(&ta));
        q!(harness, tickets_insert(&tb));

        // A sweep claimed `a` while another listed `a` and `b` as a pair.
        assert!(q!(harness, tickets_claim_for_bot(&ta.id, &bot.profile_id, &id(), now)));
        assert!(!q!(harness, tickets_claim_pair(&ta.id, &tb.id, &id(), now)));
        let left = j(&must(q!(harness, tickets_get(&tb.id)), "ticket b"));
        assert_eq!(left["status"], "open");
        assert!(left["matchId"].is_null());
        assert_eq!(q!(harness, tickets_count_open()), 1);
    }

    async fn r1453_recent_opponents_newest_first(harness: &StoreHarness) {
        let now = harness.now();
        let [a, b, c] = active_profiles(harness).await;
        played(harness, &a.id, &b.id, now - 3 * DAY).await;
        played(harness, &c.id, &a.id, now - 2 * DAY).await;
        played(harness, &a.id, &b.id, now - DAY).await;
        played(harness, &b.id, &c.id, now).await;

        assert_eq!(q!(harness, results_recent_opponents(&a.id, 2)), vec![b.id.clone(), c.id.clone()]);
        assert_eq!(
            q!(harness, results_recent_opponents(&a.id, 5)),
            vec![b.id.clone(), c.id.clone(), b.id.clone()]
        );
        assert!(q!(harness, results_recent_opponents(&id(), 5)).is_empty());
    }

    async fn r1453_recent_opponents_many_match_the_singular_newest_first(harness: &StoreHarness) {
        let now = harness.now();
        let [a, b, c] = active_profiles(harness).await;
        played(harness, &a.id, &b.id, now - 3 * DAY).await;
        played(harness, &c.id, &a.id, now - 2 * DAY).await;
        played(harness, &a.id, &b.id, now - DAY).await;
        played(harness, &b.id, &a.id, now - DAY).await;
        played(harness, &b.id, &c.id, now).await;
        let nobody = id();

        assert!(q!(harness, results_recent_opponents_many(&[], 5)).is_empty());
        for limit in [0, 1, 2, 5] {
            let asked = [a.id.as_str(), nobody.as_str(), b.id.as_str(), a.id.as_str(), "", c.id.as_str()];
            let many = q!(harness, results_recent_opponents_many(&asked, limit));
            assert_eq!(many.len(), asked.len());
            for (profile_id, faced) in asked.iter().zip(&many) {
                let singular = if profile_id.is_empty() {
                    Vec::new()
                } else {
                    q!(harness, results_recent_opponents(profile_id, limit))
                };
                assert_eq!(faced, &singular, "limit {limit}, profile {profile_id:?}");
            }
        }
        assert_eq!(
            q!(harness, results_recent_opponents_many(&[a.id.as_str()], 2)),
            vec![vec![b.id.clone(), b.id.clone()]]
        );
    }

    async fn r1454_active_humans_skip_bots(harness: &StoreHarness) {
        let now = harness.now();
        let [a, b] = active_profiles(harness).await;
        let bot = new_bot(2, now - 30 * DAY, 1000.0);
        q!(harness, bots_create(&bot));
        played(harness, &a.id, &bot.profile_id, now - DAY).await;
        played(harness, &a.id, &b.id, now - 10 * DAY).await;

        assert_eq!(q!(harness, results_count_active_humans(now - 7 * DAY)), 1);
        assert_eq!(q!(harness, results_count_active_humans(now - 11 * DAY)), 2);
        assert_eq!(q!(harness, results_count_active_humans(now)), 0);
    }

    async fn r1454_a_claim_that_never_started_is_released(harness: &StoreHarness) {
        const MINUTE: i64 = 60_000;
        let now = harness.now();
        let cut = new_bot(2, now - DAY, 1000.0);
        let a = active_profile(harness, None).await;
        let going = new_bot(2, now - DAY, 1000.0);
        let b = active_profile(harness, None).await;
        let playing = new_bot(2, now - DAY, 1000.0);
        let c = active_profile(harness, None).await;
        let mut claims = Vec::new();
        for (bot, person, at) in
            [(&cut, &a, now - 2 * MINUTE), (&going, &b, now), (&playing, &c, now - 2 * MINUTE)]
        {
            q!(harness, bots_create(bot));
            let ticket = ticket(harness, &person.id);
            q!(harness, tickets_insert(&ticket));
            let match_id = id();
            assert!(q!(harness, tickets_claim_for_bot(&ticket.id, &bot.profile_id, &match_id, at)));
            q!(harness, profiles_set_in_match(&person.id, Some(&match_id)));
            claims.push((ticket.id, match_id));
        }
        let started = &claims[2].1;
        q!(
            harness,
            matches_create(&match_row(started, &c.id, &playing.profile_id, harness, now - 2 * MINUTE))
        );

        assert_eq!(q!(harness, bots_release_stale_starts(now - MINUTE)), vec![cut.profile_id.clone()]);
        let in_match = |bots: &[BotRow], bot: &NewBot| {
            bots.iter().find(|row| row.profile_id == bot.profile_id).and_then(|row| row.in_match_id.clone())
        };
        let bots = q!(harness, bots_list());
        assert_eq!(in_match(&bots, &cut), None, "the cut-off start's bot is free");
        assert_eq!(in_match(&bots, &going), Some(claims[1].1.clone()), "a start going on keeps its bot");
        assert_eq!(in_match(&bots, &playing), Some(started.clone()), "a match in play keeps its bot");
        let person = must(q!(harness, profiles_get_by_id(&a.id)), "player a");
        assert_eq!(person.in_match_id, None, "its player is let go with it");
        let kept = must(q!(harness, profiles_get_by_id(&b.id)), "player b");
        assert_eq!(kept.in_match_id, Some(claims[1].1.clone()));
        let ticket = j(&must(q!(harness, tickets_get(&claims[0].0)), "the cut-off ticket"));
        assert_eq!(ticket["status"], "matched", "the ticket stays claimed");
        assert!(ticket["matchId"].is_null(), "{ticket}");

        assert!(q!(harness, bots_release_stale_starts(now - MINUTE)).is_empty());
    }

    async fn r1454_r1450_the_reaper_lets_a_bot_claim_go_that_never_started(harness: &StoreHarness) {
        let now = harness.now();
        let bot = new_bot(2, now - DAY, 1000.0);
        q!(harness, bots_create(&bot));
        let person = active_profile(harness, None).await;
        let queued = ticket(harness, &person.id);
        q!(harness, tickets_insert(&queued));
        let match_id = id();
        assert!(q!(harness, tickets_claim_for_bot(&queued.id, &bot.profile_id, &match_id, now)));
        q!(harness, profiles_set_in_match(&person.id, Some(&match_id)));

        assert_eq!(q!(harness, matches_reap_open(now)), 0);
        assert_eq!(q!(harness, matches_reap_open(now + 1)), 1);
        let bots = q!(harness, bots_list());
        let held =
            bots.iter().find(|row| row.profile_id == bot.profile_id).and_then(|row| row.in_match_id.clone());
        assert_eq!(held, None, "the bot is free");
        let person = must(q!(harness, profiles_get_by_id(&person.id)), "the player");
        assert_eq!(person.in_match_id, None, "its player is let go with it");
        let queued = j(&must(q!(harness, tickets_get(&queued.id)), "the ticket"));
        assert_eq!(queued["status"], "matched", "the ticket stays claimed");
        assert!(queued["matchId"].is_null(), "{queued}");
        assert!(q!(harness, bots_release_stale_starts(now + 1)).is_empty());
    }

    /// R639000: no ticket; completed by the match's start, let go when the start never comes.
    async fn r639000_a_rematch_claims_a_free_unretired_bot_once(harness: &StoreHarness) {
        const MINUTE: i64 = 60_000;
        let now = harness.now();
        let person = active_profile(harness, None).await;
        let bot = new_bot(2, now - DAY, 1000.0);
        q!(harness, bots_create(&bot));
        let players = (person.id.clone(), bot.profile_id.clone());
        let version = harness.catalog_version.clone();

        let match_id = id();
        assert!(q!(harness, bots_claim_for_rematch(&bot.profile_id, &players, &match_id, &version, now)));
        assert_eq!(q!(harness, bots_list())[0].in_match_id.as_deref(), Some(match_id.as_str()));
        assert!(!q!(harness, bots_claim_for_rematch(&bot.profile_id, &players, &id(), &version, now)));
        q!(harness, matches_create(&match_row(&match_id, &person.id, &bot.profile_id, harness, now)));
        let started = must(q!(harness, matches_get(&match_id)), "the rematch");
        assert_eq!(started.players, players);
        assert!(q!(harness, bots_release_stale_starts(now + MINUTE)).is_empty());

        let retired = new_bot(2, now - DAY, 1000.0);
        q!(harness, bots_create(&retired));
        q!(harness, bots_set_retired(&retired.profile_id, Some(now)));
        let with_retired = (person.id.clone(), retired.profile_id.clone());
        assert!(!q!(
            harness,
            bots_claim_for_rematch(&retired.profile_id, &with_retired, &id(), &version, now)
        ));
        let other = active_profile(harness, None).await;
        let with_person = (person.id.clone(), other.id.clone());
        assert!(!q!(harness, bots_claim_for_rematch(&other.id, &with_person, &id(), &version, now)));

        let cut = new_bot(2, now - DAY, 1000.0);
        q!(harness, bots_create(&cut));
        let with_cut = (other.id.clone(), cut.profile_id.clone());
        let cut_match = id();
        assert!(q!(
            harness,
            bots_claim_for_rematch(&cut.profile_id, &with_cut, &cut_match, &version, now - 2 * MINUTE)
        ));
        assert_eq!(q!(harness, bots_release_stale_starts(now - MINUTE)), vec![cut.profile_id.clone()]);
        let freed = q!(harness, bots_list());
        assert!(
            freed
                .iter()
                .find(|row| row.profile_id == cut.profile_id)
                .is_some_and(|row| row.in_match_id.is_none()),
            "{freed:?}"
        );
    }

    /// R640002: at or after the cut.
    async fn r640002_counts_the_results_that_ended_since_a_bot_s_game_included(harness: &StoreHarness) {
        let now = harness.now();
        let [a, b] = active_profiles(harness).await;
        let bot = new_bot(2, now - 30 * DAY, 1000.0);
        q!(harness, bots_create(&bot));
        played(harness, &a.id, &bot.profile_id, now - 1_000).await;
        played(harness, &a.id, &b.id, now - 2_000).await;
        played(harness, &b.id, &a.id, now - DAY).await;

        assert_eq!(q!(harness, results_count_since(now - 2_000)), 2);
        assert_eq!(q!(harness, results_count_since(now - 1_999)), 1);
        assert_eq!(q!(harness, results_count_since(now - 2 * DAY)), 3);
        assert_eq!(q!(harness, results_count_since(now + 1)), 0);
    }

    /// R640002: enqueue to claim, as a pair's.
    async fn r640002_a_ticket_claimed_for_a_bot_lists_its_wait(harness: &StoreHarness) {
        let now = harness.now();
        let person = active_profile(harness, None).await;
        let bot = new_bot(2, now - DAY, 1000.0);
        q!(harness, bots_create(&bot));
        let queued: Ticket =
            from(spread(j(&ticket(harness, &person.id)), json!({ "enqueuedAt": now - 25_000 })));
        q!(harness, tickets_insert(&queued));
        assert!(q!(harness, tickets_claim_for_bot(&queued.id, &bot.profile_id, &id(), now - 5_000)));

        let waits: Vec<Value> = q!(harness, tickets_recent_waits(now - 5_000)).iter().map(j).collect();
        assert_eq!(waits, vec![json!({ "mode": "bo1", "waitedMs": 20_000 })]);
        assert!(q!(harness, tickets_recent_waits(now - 4_999)).is_empty());
    }

    /// R640000: the bot's own R610 rating, not its profile's; a person's row carries no mark.
    async fn r640000_standings_mark_a_bot_s_row_and_read_its_own_rating(harness: &StoreHarness) {
        let now = harness.now();
        let person = active_profile(harness, None).await;
        let bot = new_bot(2, now - DAY, 1150.0);
        q!(harness, bots_create(&bot));
        let season: Season = from(json!({ "id": "v0.1", "patchVersion": "v0.1.1", "startedAt": now }));
        q!(harness, ranked_create_season(&season));
        for profile_id in [&person.id, &bot.profile_id] {
            q!(harness, ranked_put_rank(&fresh_rank("v0.1", profile_id, now)));
        }

        let standings: Vec<Value> =
            q!(harness, ranked_standings("v0.1", Ladder::Constructed)).iter().map(j).collect();
        let of = |profile_id: &str| {
            must(standings.iter().find(|standing| standing["profileId"] == profile_id).cloned(), "a standing")
        };
        let bot_row = of(&bot.profile_id);
        assert_eq!(bot_row["bot"], json!(true), "{bot_row}");
        assert_eq!(bot_row["rating"].as_f64(), Some(1150.0), "{bot_row}");
        assert_ne!(
            must(q!(harness, profiles_get_by_id(&bot.profile_id)), "the bot's profile").rating,
            1150.0,
            "premise: the profile's rating is not the bot's own"
        );
        let person_row = of(&person.id);
        assert!(person_row.get("bot").is_none(), "{person_row}");
        assert_eq!(person_row["rating"].as_f64(), Some(person.rating));
    }

    /// #2022: the cut (asked rows, and every row from the Jlorious floor up) answers as the whole
    /// season does (R608): over ladder bots (R640000), ties at the cut, rows below, unplaced rows,
    /// an unknown id, a deleted seat.
    async fn ranked_standings_subset_answers_jlorious_and_every_asked_rank_as_the_whole_season_does(
        harness: &StoreHarness,
    ) {
        let now = harness.now();
        for (season_id, patch_version) in [("v0.1", "v0.1.1"), ("v0.2", "v0.2.0")] {
            let season: Season =
                from(json!({ "id": season_id, "patchVersion": patch_version, "startedAt": now }));
            q!(harness, ranked_create_season(&season));
        }
        let floor = jlorious_floor();
        fn placed(season_id: &str, profile_id: &str, ladder: Option<i32>, at: i64) -> SeasonRank {
            from(spread(j(&fresh_rank(season_id, profile_id, at)), json!({ "games": 10, "ladder": ladder })))
        }
        async fn person(harness: &StoreHarness, ladder: Option<i32>, rating: f64) -> String {
            let profile = active_profile(harness, None).await;
            let glicko: Glicko = from(json!({ "rating": rating, "deviation": 350, "volatility": 0.06 }));
            q!(harness, ranked_put_rank(&placed("v0.1", &profile.id, ladder, harness.now())));
            q!(harness, profiles_set_glicko(&profile.id, Ladder::Constructed, &glicko));
            profile.id
        }
        async fn bot(harness: &StoreHarness, ladder: Option<i32>, seed_rating: f64) -> String {
            let bot = new_bot(2, harness.now() - DAY, seed_rating);
            q!(harness, bots_create(&bot));
            q!(harness, ranked_put_rank(&placed("v0.1", &bot.profile_id, ladder, harness.now())));
            bot.profile_id
        }

        let mut mythic = Vec::new();
        for n in 0..i32::try_from(JLORIOUS_SIZE).expect("a size") + 1 {
            let ladder = floor + n % (LADDER_TOP - floor + 1);
            mythic.push(person(harness, Some(ladder), 1000.0 + f64::from(n / 2)).await);
        }
        let mythic_bot = bot(harness, Some(LADDER_TOP), 5000.0).await;
        let golden = person(harness, Some(floor - 1), 9000.0).await;
        q!(harness, ranked_put_rank(&placed("v0.2", &golden, Some(LADDER_TOP), now)));
        person(harness, Some(0), 1000.0).await;
        bot(harness, Some(floor - 1), 1000.0).await;
        let raisin = person(harness, None, 1000.0).await;
        let unplaced_bot = bot(harness, None, 1000.0).await;

        let asked = vec![
            golden.clone(),
            raisin.clone(),
            unplaced_bot.clone(),
            mythic[0].clone(),
            id(),
            String::new(),
        ];
        let whole = q!(harness, ranked_standings("v0.1", Ladder::Constructed));
        let shown = q!(harness, ranked_standings_subset("v0.1", Ladder::Constructed, &asked, floor));
        let expected: Vec<SeasonStanding> = whole
            .iter()
            .filter(|standing| {
                asked.contains(&standing.rank.profile_id)
                    || standing.rank.ladder.is_some_and(|ladder| ladder >= floor)
            })
            .cloned()
            .collect();
        assert_eq!(shown, expected);
        assert!(shown.len() < whole.len(), "the cut leaves rows out");

        let jlorious_of = |standings: &[SeasonStanding]| {
            let people: Vec<Standing> = standings
                .iter()
                .filter(|standing| !standing.bot)
                .map(|standing| Standing {
                    profile_id: standing.rank.profile_id.clone(),
                    ladder: standing.rank.ladder,
                    rating: standing.rating,
                })
                .collect();
            jlorious_order(&people)
        };
        let jlorious = jlorious_of(&whole);
        assert_eq!(jlorious_of(&shown), jlorious);
        assert_eq!(jlorious.len(), JLORIOUS_SIZE);
        assert!(mythic.len() > JLORIOUS_SIZE, "premise: more Mythic Grape players than Jlorious holds");
        assert!(!jlorious.contains(&mythic_bot), "R640000: a bot takes no Jlorious place");
        let rank_of = |standings: &[SeasonStanding], order: &[String], profile_id: &str| {
            visible_rank(
                standings
                    .iter()
                    .find(|standing| standing.rank.profile_id == profile_id)
                    .map(|standing| &standing.rank),
                order
                    .iter()
                    .position(|candidate| candidate == profile_id)
                    .map(|at| i32::try_from(at + 1).expect("a position")),
            )
        };
        for profile_id in &asked {
            assert_eq!(
                rank_of(&shown, &jlorious_of(&shown), profile_id),
                rank_of(&whole, &jlorious, profile_id),
                "{profile_id:?}"
            );
        }
    }

    /// R641000: its Best-of-1 decks are left as they were.
    async fn r641000_a_bot_s_trio_is_kept_for_its_catalog(harness: &StoreHarness) {
        let now = harness.now();
        let bot = new_bot(2, now - DAY, 1000.0);
        q!(harness, bots_create(&bot));
        let listed = q!(harness, bots_list());
        assert!(listed[0].trio.is_none() && listed[0].trio_catalog_version.is_none());

        let decks = vec![deck(harness)];
        q!(harness, bots_set_decks(&bot.profile_id, &decks, "core-9"));
        let trio: FrozenTrio = from(spread(
            j(&frozen_trio(harness, Some("Conquest"))),
            json!({ "decks": [
                { "name": "Deck 1", "cards": deck_of(harness, 0), "portrait": "vanilla" },
                { "name": "Deck 2", "cards": deck_of(harness, 1), "portrait": "vanilla" },
                { "name": "Deck 3", "cards": deck_of(harness, 2), "portrait": "vanilla" },
            ] }),
        ));
        q!(harness, bots_set_trio(&bot.profile_id, &trio, "core-9"));
        let listed = q!(harness, bots_list());
        assert_eq!(listed[0].trio.as_ref(), Some(&trio));
        assert_eq!(listed[0].trio_catalog_version.as_deref(), Some("core-9"));
        assert_eq!(listed[0].decks, decks, "the decks are left as they were");

        let unknown = id();
        assert!(call!(harness, bots_set_trio(&unknown, &trio, "core-9")).is_err());
    }

    /// R641000: single-shot, the series holds the bot. Another mode's ticket is not a series' to claim.
    async fn r641000_a_series_claim_takes_the_ticket_and_puts_the_bot_in_no_match(harness: &StoreHarness) {
        let now = harness.now();
        let [a, b] = active_profiles(harness).await;
        let bot = new_bot(2, now - DAY, 1000.0);
        q!(harness, bots_create(&bot));
        let conquest = conquest_ticket(harness, &a.id);
        q!(harness, tickets_insert(&conquest));
        let best_of_one = ticket(harness, &b.id);
        q!(harness, tickets_insert(&best_of_one));

        assert!(!q!(harness, tickets_claim_for_bot_series(&best_of_one.id, &bot.profile_id, &id(), now)));
        let match_id = id();
        assert!(q!(harness, tickets_claim_for_bot_series(&conquest.id, &bot.profile_id, &match_id, now)));
        let claimed = j(&must(q!(harness, tickets_get(&conquest.id)), "the Conquest ticket"));
        assert_eq!(claimed["status"], "matched");
        assert_eq!(claimed["matchId"], match_id.as_str());
        assert_eq!(q!(harness, bots_list())[0].in_match_id, None, "the bot is in no match");
        assert!(q!(harness, bots_release_stale_starts(now + DAY)).is_empty());

        assert!(!q!(harness, tickets_claim_for_bot_series(&conquest.id, &bot.profile_id, &id(), now)));
        assert!(!q!(harness, tickets_claim_for_bot_series(&best_of_one.id, &bot.profile_id, &id(), now)));
        assert_eq!(
            j(&must(q!(harness, tickets_get(&best_of_one.id)), "the Best-of-1 ticket"))["status"],
            "open"
        );
    }

    /// R641000.
    async fn r641000_a_bot_in_a_series_not_over_is_claimed_by_nothing_else(harness: &StoreHarness) {
        let now = harness.now();
        let [a, b, c] = active_profiles(harness).await;
        let bot = new_bot(2, now - DAY, 1000.0);
        q!(harness, bots_create(&bot));
        let row = super::series::series_row(harness, &a.id, &bot.profile_id, json!({}));
        q!(harness, series_create(&row));
        let best_of_one = ticket(harness, &b.id);
        q!(harness, tickets_insert(&best_of_one));
        let conquest = conquest_ticket(harness, &c.id);
        q!(harness, tickets_insert(&conquest));
        let players = (b.id.clone(), bot.profile_id.clone());
        let version = harness.catalog_version.clone();

        assert!(!q!(harness, tickets_claim_for_bot(&best_of_one.id, &bot.profile_id, &id(), now)));
        assert!(!q!(harness, tickets_claim_for_bot_series(&conquest.id, &bot.profile_id, &id(), now)));
        assert!(!q!(harness, bots_claim_for_rematch(&bot.profile_id, &players, &id(), &version, now)));
        assert_eq!(q!(harness, tickets_count_open()), 2, "both tickets wait on");

        let over = must(forfeit_series(&row, PlayerId::P1, now).ok(), "a forfeit between games");
        assert!(q!(harness, series_update(&over)));
        assert!(q!(harness, tickets_claim_for_bot(&best_of_one.id, &bot.profile_id, &id(), now)));
    }

    /// R1555000: steps the strength up at the count, to the strongest at most, the count back to 0;
    /// the rating is untouched. A non-grinding bot, or none, counts nothing.
    async fn r1555000_a_grind_counts_its_wins_and_steps_the_strength(harness: &StoreHarness) {
        let now = harness.now();
        let bot = new_bot(3, now - DAY, 1000.0);
        q!(harness, bots_create(&bot));
        let row = |bots: Vec<BotRow>| {
            let bot = must(bots.into_iter().next(), "the bot");
            (bot.grinding, bot.grind_wins, bot.strength)
        };
        assert_eq!(row(q!(harness, bots_list())), (false, 0, 3));
        q!(harness, bots_note_grind_win(&bot.profile_id, 2, 4));
        assert_eq!(row(q!(harness, bots_list())), (false, 0, 3), "not grinding");

        q!(harness, bots_set_grinding(&bot.profile_id, true));
        q!(harness, bots_note_grind_win(&bot.profile_id, 2, 4));
        assert_eq!(row(q!(harness, bots_list())), (true, 1, 3));
        q!(harness, bots_note_grind_win(&bot.profile_id, 2, 4));
        assert_eq!(row(q!(harness, bots_list())), (true, 0, 4), "a step");
        q!(harness, bots_note_grind_win(&bot.profile_id, 2, 4));
        q!(harness, bots_note_grind_win(&bot.profile_id, 2, 4));
        assert_eq!(row(q!(harness, bots_list())), (true, 0, 4), "never past the strongest");
        let rating = must(q!(harness, ranked_bot(&bot.profile_id, Ladder::Constructed)), "its R610 row");
        assert_eq!(rating.glicko.rating, 1000.0, "a step moves no rating");

        q!(harness, bots_note_grind_win(&bot.profile_id, 2, 4));
        q!(harness, bots_set_grinding(&bot.profile_id, false));
        assert_eq!(row(q!(harness, bots_list())), (false, 0, 4), "the step is kept");

        assert!(call!(harness, bots_set_grinding(&id(), true)).is_err());
        assert!(call!(harness, bots_note_grind_win("a-bare-rating", 2, 4)).is_ok());
    }

    /// R1555000: one statement, once; completed by the start, both let go when it never comes.
    async fn r1555000_a_pair_claim_takes_two_free_bots_once(harness: &StoreHarness) {
        const MINUTE: i64 = 60_000;
        let now = harness.now();
        let version = harness.catalog_version.clone();
        let made: [NewBot; 6] = std::array::from_fn(|_| new_bot(2, now - DAY, 1000.0));
        for bot in &made {
            q!(harness, bots_create(bot));
        }
        let [a, b, c, d, retired, in_series] = made.map(|bot| bot.profile_id);
        q!(harness, bots_set_retired(&retired, Some(now)));
        let person = active_profile(harness, None).await;
        let series = super::series::series_row(harness, &person.id, &in_series, json!({}));
        q!(harness, series_create(&series));
        let in_match = |bots: &[BotRow], id: &str| {
            bots.iter().find(|row| row.profile_id == id).and_then(|row| row.in_match_id.clone())
        };

        let match_id = id();
        let pair = (a.clone(), b.clone());
        assert!(q!(harness, bots_claim_pair(&pair, &match_id, &version, now)));
        let bots = q!(harness, bots_list());
        assert_eq!(in_match(&bots, &a), Some(match_id.clone()));
        assert_eq!(in_match(&bots, &b), Some(match_id.clone()));
        assert!(!q!(harness, bots_claim_pair(&pair, &id(), &version, now)));
        assert!(!q!(harness, bots_claim_pair(&(c.clone(), a.clone()), &id(), &version, now)));

        for refused in [
            (c.clone(), retired.clone()),
            (person.id.clone(), c.clone()),
            (in_series.clone(), c.clone()),
            (c.clone(), c.clone()),
        ] {
            assert!(!q!(harness, bots_claim_pair(&refused, &id(), &version, now)), "{refused:?}");
        }
        assert_eq!(in_match(&q!(harness, bots_list()), &c), None);

        q!(harness, matches_create(&match_row(&match_id, &a, &b, harness, now)));
        let started = must(q!(harness, matches_get(&match_id)), "the match");
        assert_eq!(started.players, pair);
        assert!(q!(harness, bots_release_stale_starts(now + MINUTE)).is_empty());

        assert!(q!(harness, bots_claim_pair(&(c.clone(), d.clone()), &id(), &version, now - 2 * MINUTE)));
        let mut released = q!(harness, bots_release_stale_starts(now - MINUTE));
        released.sort();
        let mut both = vec![c.clone(), d.clone()];
        both.sort();
        assert_eq!(released, both);
        let bots = q!(harness, bots_list());
        assert_eq!((in_match(&bots, &c), in_match(&bots, &d)), (None, None));
    }

    /// R1555000: match, grinding and retirement, retired bots included.
    async fn r1555000_bots_states_answers_the_kickoffs_reads_in_the_lists_order(harness: &StoreHarness) {
        let now = harness.now();
        let version = harness.catalog_version.clone();
        assert!(q!(harness, bots_states()).is_empty(), "no bot yet");

        let older = new_bot(1, now - 3 * DAY, 900.0);
        let retired = new_bot(3, now - 2 * DAY, 1000.0);
        let newer = new_bot(2, now - DAY, 1100.0);
        for bot in [&newer, &older, &retired] {
            q!(harness, bots_create(bot));
        }
        q!(harness, bots_set_retired(&retired.profile_id, Some(now)));
        q!(harness, bots_set_grinding(&newer.profile_id, true));
        let match_id = id();
        let pair = (older.profile_id.clone(), newer.profile_id.clone());
        assert!(q!(harness, bots_claim_pair(&pair, &match_id, &version, now)));

        let states = q!(harness, bots_states());
        assert_eq!(
            states,
            vec![
                BotState {
                    profile_id: older.profile_id.clone(),
                    in_match_id: Some(match_id.clone()),
                    grinding: false,
                    retired_at: None,
                },
                BotState {
                    profile_id: retired.profile_id.clone(),
                    in_match_id: None,
                    grinding: false,
                    retired_at: Some(now),
                },
                BotState {
                    profile_id: newer.profile_id.clone(),
                    in_match_id: Some(match_id),
                    grinding: true,
                    retired_at: None,
                },
            ],
            "oldest profile first, retired ones included"
        );
        let listed: Vec<BotState> = q!(harness, bots_list()).iter().map(BotState::from).collect();
        assert_eq!(states, listed, "the list's bots, in the list's order");
    }

    /// The read by id is the list, cut to the bots asked for.
    async fn bots_get_many_answers_the_lists_rows_for_the_ids_asked(harness: &StoreHarness) {
        let now = harness.now();
        let version = harness.catalog_version.clone();
        let person = active_profile(harness, None).await;

        // `twin` and `dressed` share a `created_at`: the tie is on the id.
        let playing = new_bot(1, now - 3 * DAY, 900.0);
        let retired = new_bot(3, now - 2 * DAY, 1000.0);
        let twin = new_bot(0, now - DAY, 800.0);
        let dressed = new_bot(2, now - DAY, 1100.0);
        let unasked = new_bot(4, now - DAY, 1200.0);
        for bot in [&dressed, &unasked, &playing, &twin, &retired] {
            q!(harness, bots_create(bot));
        }
        q!(harness, bots_set_retired(&retired.profile_id, Some(now)));
        q!(harness, bots_set_grinding(&playing.profile_id, true));
        let players = (person.id.clone(), playing.profile_id.clone());
        assert!(q!(harness, bots_claim_for_rematch(&playing.profile_id, &players, &id(), &version, now)));
        q!(harness, bots_set_decks(&dressed.profile_id, &[deck(harness)], &version));
        q!(harness, bots_set_trio(&dressed.profile_id, &frozen_trio(harness, None), &version));
        let drawn: BotCosmetics = from(json!({
            "wardrobe": { "cards": [], "account": ["table-velvet"] },
            "account": { "picks": { "table": "table-felt" }, "fullArt": true },
            "drawnAt": now,
        }));
        q!(harness, bots_set_cosmetics(&dressed.profile_id, &drawn));
        let random: BotRating = from(json!({
            "botId": dressed.profile_id,
            "format": "random",
            "glicko": { "rating": 1337.5, "deviation": 300.25, "volatility": 0.06 },
            "games": 3,
            "updatedAt": now,
        }));
        q!(harness, ranked_put_bot(&random));

        let asked: Vec<String> = [
            &dressed.profile_id,
            &retired.profile_id,
            &id(),
            &"not-a-uuid".to_string(),
            &String::new(),
            &person.id,
            &twin.profile_id,
            &playing.profile_id,
            &dressed.profile_id,
        ]
        .into_iter()
        .cloned()
        .collect();
        let got = q!(harness, bots_get_many(&asked));
        let mut listed = q!(harness, bots_list());
        listed.retain(|bot| bot.profile_id != unasked.profile_id);
        assert_eq!(listed.len(), 4, "every bot asked for, the retired one too");
        assert_eq!(got, listed, "the list's rows, in the list's order, each once");

        assert!(q!(harness, bots_get_many(&[])).is_empty());
        let malformed = ["not-a-uuid".to_string(), String::new()];
        assert!(q!(harness, bots_get_many(&malformed)).is_empty());
    }

    both_stores!(
        bots_get_many_answers_the_lists_rows_for_the_ids_asked,
        r1555000_a_grind_counts_its_wins_and_steps_the_strength,
        r1555000_a_pair_claim_takes_two_free_bots_once,
        r1555000_bots_states_answers_the_kickoffs_reads_in_the_lists_order,
        r1454_bots_create_and_list,
        r1454_retire_and_decks,
        r1453_claim_for_bot_is_single_shot,
        r1453_a_pair_claim_that_lost_to_a_bot_leaves_the_other_ticket_queued,
        r1453_recent_opponents_newest_first,
        r1453_recent_opponents_many_match_the_singular_newest_first,
        r1454_active_humans_skip_bots,
        r1454_a_claim_that_never_started_is_released,
        r1454_r1450_the_reaper_lets_a_bot_claim_go_that_never_started,
        r639000_a_rematch_claims_a_free_unretired_bot_once,
        r640002_counts_the_results_that_ended_since_a_bot_s_game_included,
        r640002_a_ticket_claimed_for_a_bot_lists_its_wait,
        r640000_standings_mark_a_bot_s_row_and_read_its_own_rating,
        ranked_standings_subset_answers_jlorious_and_every_asked_rank_as_the_whole_season_does,
        r641000_a_bot_s_trio_is_kept_for_its_catalog,
        r641000_a_series_claim_takes_the_ticket_and_puts_the_bot_in_no_match,
        r641000_a_bot_in_a_series_not_over_is_claimed_by_nothing_else,
    );
}

/// SPEC S7 (migration 0038): the social tables as `social/*` reads and writes them.
mod social {
    use super::*;
    use jackioh_engine::config::DUOS_HUMAN_TEAM;
    use jackioh_server::db::store::{
        ChallengeRow, ChallengeState, ChatCursor, ChatMessageRow, ChatReportListing, ChatReportRow,
        FriendRequestRow, ReplayShare,
    };
    use jackioh_server::duos::store::DuosMatch;

    fn request(from_profile: &str, to_profile: &str, at: i64) -> FriendRequestRow {
        from(json!({ "id": id(), "fromProfile": from_profile, "toProfile": to_profile, "createdAt": at }))
    }

    fn challenge(from_profile: &str, to_profile: &str, code: &str, at: i64, expires_at: i64) -> ChallengeRow {
        from(json!({
            "id": id(),
            "fromProfile": from_profile,
            "toProfile": to_profile,
            "roomCode": code,
            "mode": "bo1",
            "createdAt": at,
            "expiresAt": expires_at,
            "state": "open",
        }))
    }

    fn message(from_profile: &str, to_profile: &str, body: &str, at: i64) -> ChatMessageRow {
        from(json!({
            "id": id(),
            "fromProfile": from_profile,
            "toProfile": to_profile,
            "body": body,
            "createdAt": at,
            "readAt": null,
        }))
    }

    fn state_of(row: Option<ChallengeRow>) -> ChallengeState {
        must(row, "the challenge").state
    }

    /// B43–B45: never to oneself, oldest first, deleted one at a time or every one between a pair.
    async fn s7_friend_requests_are_one_per_direction_and_go_between_a_pair(harness: &StoreHarness) {
        let [a, b, c] = active_profiles(harness).await;
        let now = harness.now();
        let ab = request(&a.id, &b.id, now - 2_000);
        let ba = request(&b.id, &a.id, now - 1_000);
        let ca = request(&c.id, &a.id, now);
        assert!(q!(harness, friends_request_create(&ab)));
        assert!(!q!(harness, friends_request_create(&request(&a.id, &b.id, now))), "a second request a to b");
        assert!(q!(harness, friends_request_create(&ba)));
        assert!(q!(harness, friends_request_create(&ca)));
        assert!(
            call!(harness, friends_request_create(&request(&a.id, &a.id, now))).is_err(),
            "a request to oneself"
        );

        assert_eq!(q!(harness, friends_request_get(&ab.id)), Some(ab.clone()));
        assert_eq!(q!(harness, friends_request_get(&id())), None);
        assert_eq!(q!(harness, friends_request_between(&a.id, &b.id)), Some(ab.clone()));
        assert_eq!(q!(harness, friends_request_between(&b.id, &a.id)), Some(ba.clone()));
        assert_eq!(q!(harness, friends_request_between(&a.id, &c.id)), None);
        assert_eq!(q!(harness, friends_requests_of(&a.id)), vec![ab.clone(), ba.clone(), ca.clone()]);
        assert_eq!(q!(harness, friends_requests_of(&b.id)), vec![ab.clone(), ba.clone()]);

        assert!(q!(harness, friends_request_delete(&ca.id)));
        assert!(!q!(harness, friends_request_delete(&ca.id)));
        assert_eq!(q!(harness, friends_requests_delete_between(&b.id, &a.id)), 2);
        assert!(q!(harness, friends_requests_of(&a.id)).is_empty());
    }

    /// B44, B45: in the store's order, keeps its first date, counts for MAX_FRIENDS, ends once.
    async fn s7_friendships_are_one_per_pair_and_take_the_requests_with_them(harness: &StoreHarness) {
        let [a, b, c] = active_profiles(harness).await;
        let now = harness.now();
        let made = q!(harness, friends_make(&b.id, &a.id, now - 2_000));
        let (low, high) = if a.id < b.id { (&a.id, &b.id) } else { (&b.id, &a.id) };
        assert_eq!((&made.a, &made.b, made.since), (low, high, now - 2_000));
        assert_eq!(q!(harness, friends_make(&a.id, &b.id, now)), made, "made again, the pair keeps its date");
        assert_eq!(q!(harness, friends_get(&a.id, &b.id)), Some(made.clone()));
        assert_eq!(q!(harness, friends_get(&b.id, &a.id)), Some(made.clone()));
        assert_eq!(q!(harness, friends_get(&a.id, &c.id)), None);

        assert!(q!(harness, friends_request_create(&request(&c.id, &a.id, now))));
        let with_c = q!(harness, friends_make(&a.id, &c.id, now - 1_000));
        assert!(
            q!(harness, friends_request_between(&c.id, &a.id)).is_none(),
            "the friendship took the request"
        );
        assert_eq!(q!(harness, friends_of(&a.id)), vec![made.clone(), with_c.clone()]);
        assert_eq!(q!(harness, friends_count(&a.id)), 2);
        assert_eq!(q!(harness, friends_count(&b.id)), 1);
        assert_eq!(made.other(&a.id), b.id);

        assert!(call!(harness, friends_make(&a.id, &a.id, now)).is_err(), "a friend of oneself");
        assert!(q!(harness, friends_remove(&b.id, &a.id)));
        assert!(!q!(harness, friends_remove(&a.id, &b.id)));
        assert_eq!(q!(harness, friends_count(&a.id)), 1);
    }

    /// B46: keeps its first date, never of oneself, lifted once.
    async fn s7_blocks_are_directed_and_judged_either_way(harness: &StoreHarness) {
        let [a, b, c] = active_profiles(harness).await;
        let now = harness.now();
        q!(harness, blocks_add(&a.id, &b.id, now - 2_000));
        q!(harness, blocks_add(&a.id, &b.id, now));
        q!(harness, blocks_add(&a.id, &c.id, now - 1_000));
        let listed = j(&q!(harness, blocks_of(&a.id)));
        assert_eq!(
            listed,
            json!([
                { "blocker": a.id, "blocked": b.id, "createdAt": now - 2_000 },
                { "blocker": a.id, "blocked": c.id, "createdAt": now - 1_000 },
            ])
        );
        assert!(q!(harness, blocks_of(&b.id)).is_empty());
        assert!(q!(harness, blocks_between(&b.id, &a.id)));
        assert!(!q!(harness, blocks_between(&b.id, &c.id)));
        assert!(call!(harness, blocks_add(&a.id, &a.id, now)).is_err(), "a block of oneself");
        assert!(
            call!(harness, blocks_add(&a.id, &a.id.to_ascii_uppercase(), now)).is_err(),
            "a block of oneself with uppercase id"
        );

        assert!(q!(harness, blocks_remove(&a.id, &b.id)));
        assert!(!q!(harness, blocks_remove(&a.id, &b.id)));
        assert!(!q!(harness, blocks_between(&a.id, &b.id)));
    }

    /// B46: `blocks_with` is `blocks_between` for many at once: either way, spelled as given, a non-uuid id
    /// naming no one.
    async fn s7_blocks_with_judges_either_way_and_ignores_non_uuid_ids(harness: &StoreHarness) {
        let [a, b, c, d] = active_profiles(harness).await;
        let now = harness.now();
        q!(harness, blocks_add(&a.id, &b.id, now));
        q!(harness, blocks_add(&c.id, &a.id, now));
        let candidates =
            [b.id.clone(), c.id.clone(), d.id.clone(), String::new(), "not-a-uuid".to_string(), a.id.clone()];
        let expected: std::collections::BTreeSet<String> = [b.id.clone(), c.id.clone()].into();
        assert_eq!(
            q!(harness, blocks_with(&a.id, &candidates)),
            expected,
            "blocked either way, unblocked kept"
        );
        let from_b = q!(harness, blocks_with(&b.id, &[a.id.clone(), c.id.clone(), d.id.clone()]));
        assert_eq!(from_b, [a.id.clone()].into());
        for who in [&b, &c, &d] {
            for other in [&a, &b, &c, &d] {
                assert_eq!(
                    q!(harness, blocks_with(&who.id, std::slice::from_ref(&other.id))).contains(&other.id),
                    q!(harness, blocks_between(&who.id, &other.id)),
                    "one candidate is blocks_between"
                );
            }
        }
        assert!(q!(harness, blocks_with(&a.id, &[])).is_empty(), "no candidates");
        assert!(q!(harness, blocks_with(&a.id, &[String::new(), "not-a-uuid".to_string()])).is_empty());
        assert!(
            q!(harness, blocks_with("not-a-uuid", &candidates)).is_empty(),
            "a non-uuid blocker names no one"
        );
    }

    /// B46: `blocks_between_many` is `blocks_between` for many at once, in one read: either way,
    /// spelled as given, a non-uuid id naming no one.
    async fn s7_blocks_between_many_matches_repeated_blocks_between(harness: &StoreHarness) {
        let [a, b, c, d] = active_profiles(harness).await;
        let now = harness.now();
        q!(harness, blocks_add(&a.id, &b.id, now));
        q!(harness, blocks_add(&c.id, &a.id, now));
        let pairs = vec![
            (a.id.clone(), b.id.clone()),
            (b.id.clone(), a.id.clone()),
            (a.id.clone(), c.id.clone()),
            (c.id.clone(), a.id.clone()),
            (a.id.clone(), b.id.clone()),
            (a.id.clone(), a.id.clone()),
            (b.id.clone(), c.id.clone()),
            (d.id.clone(), a.id.clone()),
            (a.id.clone(), String::new()),
            (String::new(), "not-a-uuid".to_string()),
        ];
        let expected: std::collections::BTreeSet<(String, String)> = [
            (a.id.clone(), b.id.clone()),
            (b.id.clone(), a.id.clone()),
            (a.id.clone(), c.id.clone()),
            (c.id.clone(), a.id.clone()),
        ]
        .into();
        assert_eq!(
            q!(harness, blocks_between_many(&pairs)),
            expected,
            "blocked either way, spelled as given"
        );
        for who in [&a, &b, &c, &d] {
            for other in [&a, &b, &c, &d] {
                assert_eq!(
                    q!(harness, blocks_between_many(&[(who.id.clone(), other.id.clone())]))
                        .contains(&(who.id.clone(), other.id.clone())),
                    q!(harness, blocks_between(&who.id, &other.id)),
                    "one pair is blocks_between"
                );
            }
        }
        assert!(q!(harness, blocks_between_many(&[])).is_empty(), "no pairs");
    }

    /// B47: a heartbeat never moves back; profiles that never beat are left out.
    async fn s7_presence_and_profiles_find(harness: &StoreHarness) {
        let [a, b, c] = active_profiles(harness).await;
        let now = harness.now();
        q!(harness, presence_touch(&a.id, now));
        q!(harness, presence_touch(&a.id, now - 5_000));
        q!(harness, presence_touch(&b.id, now - 1_000));
        let seen = q!(harness, presence_last_seen(&[a.id.clone(), b.id.clone(), c.id.clone()]));
        assert_eq!(
            seen.into_iter().collect::<Vec<(String, i64)>>(),
            vec![(a.id.clone(), now), (b.id.clone(), now - 1_000)]
        );

        assert_eq!(must(q!(harness, profiles_find(&a.id)), "the profile").id, a.id);
        assert_eq!(
            must(q!(harness, profiles_find(&a.id.to_ascii_uppercase())), "the profile with uppercase id").id,
            a.id
        );
        assert!(q!(harness, profiles_find("urn:uuid:67e55044-10b1-426f-9247-bb680e5fe0c8")).is_none());
        assert!(q!(harness, profiles_find("not-a-uuid")).is_none());
        assert!(q!(harness, profiles_find(&id())).is_none());
    }

    /// B48, B49: one open per challenger and friend; a lapsed one is expired by the next; accepted by
    /// the room's code and the challenged guest; a block closes every one.
    async fn s7_challenges_open_close_accept_and_lapse(harness: &StoreHarness) {
        let [a, b, c] = active_profiles(harness).await;
        let now = harness.now();
        let ab = challenge(&a.id, &b.id, "ABC234", now - 2_000, now + 60_000);
        let ba = challenge(&b.id, &a.id, "BCD345", now - 1_000, now + 60_000);
        assert!(q!(harness, challenges_create(&ab, now)));
        assert!(
            !q!(harness, challenges_create(&challenge(&a.id, &b.id, "CDE456", now, now + 60_000), now)),
            "a second open challenge a to b"
        );
        assert!(q!(harness, challenges_create(&ba, now)));
        assert_eq!(q!(harness, challenges_get(&ab.id)), Some(ab.clone()));
        assert_eq!(q!(harness, challenges_open_of(&a.id, now)), vec![ab.clone(), ba.clone()]);
        assert_eq!(q!(harness, challenges_open_of(&c.id, now)), Vec::new());
        assert_eq!(q!(harness, challenges_open_for_room("ABC234", now)), Some(ab.clone()));
        assert_eq!(q!(harness, challenges_open_for_room("ABC234", now + 60_000)), None);
        assert_eq!(q!(harness, challenges_open_for_room("ZZZ999", now)), None);

        assert!(!q!(harness, challenges_accept_room("ABC234", &c.id, now)));
        assert!(q!(harness, challenges_accept_room("ABC234", &b.id, now)));
        assert_eq!(state_of(q!(harness, challenges_get(&ab.id))), ChallengeState::Accepted);
        assert!(q!(harness, challenges_close(&ab.id, ChallengeState::Declined)).is_none());

        let declined =
            must(q!(harness, challenges_close(&ba.id, ChallengeState::Declined)), "the declined challenge");
        assert_eq!(declined.state, ChallengeState::Declined);
        assert!(q!(harness, challenges_close(&ba.id, ChallengeState::Canceled)).is_none());

        let lapsed = challenge(&a.id, &c.id, "DEF567", now - 10_000, now - 1);
        assert!(q!(harness, challenges_create(&lapsed, now - 10_000)));
        assert!(q!(harness, challenges_open_of(&a.id, now)).is_empty());
        let next = challenge(&a.id, &c.id, "EFG678", now, now + 60_000);
        assert!(q!(harness, challenges_create(&next, now)));
        assert_eq!(state_of(q!(harness, challenges_get(&lapsed.id))), ChallengeState::Expired);

        let closed = q!(harness, challenges_close_between(&c.id, &a.id, ChallengeState::Canceled));
        assert_eq!(ids_of(&closed), vec![next.id.clone()]);
        assert_eq!(state_of(q!(harness, challenges_get(&next.id))), ChallengeState::Canceled);
    }

    /// B49: declined, canceled or blocked, an unjoined room goes, a joined one never.
    async fn s7_a_freed_room_goes_only_while_unjoined(harness: &StoreHarness) {
        let [host, guest] = active_profiles(harness).await;
        q!(harness, rooms_create(&super::rooms::room(harness, "GHJ234", &host.id, json!({}))));
        assert!(q!(harness, rooms_release("GHJ234")));
        assert!(q!(harness, rooms_get("GHJ234")).is_none());
        assert!(!q!(harness, rooms_release("GHJ234")));

        q!(harness, rooms_create(&super::rooms::room(harness, "HJK345", &host.id, json!({}))));
        must(q!(harness, rooms_claim("HJK345", &guest.id, &id(), harness.now())), "the claim");
        assert!(!q!(harness, rooms_release("HJK345")));
        assert!(q!(harness, rooms_get("HJK345")).is_some());
    }

    /// B53: 1 to CHAT_MAX_CHARS characters; newest last; reading marks the reader's own; one report
    /// per reporter; the purge takes old messages with their reports.
    async fn s7_chat_pages_reads_reports_and_purges(harness: &StoreHarness) {
        let [a, b, c] = active_profiles(harness).await;
        let now = harness.now();
        let m1 = message(&a.id, &b.id, "hi", now - 3_000);
        let m2 = message(&b.id, &a.id, "hello", now - 2_000);
        let m3 = message(&a.id, &b.id, "gg?", now - 1_000);
        let m4 = message(&a.id, &c.id, "hey", now);
        for row in [&m1, &m2, &m3, &m4] {
            assert!(q!(harness, chat_insert(row)));
        }
        // R9566000: an id is one message's, whoever sends it again.
        for again in [m1.clone(), ChatMessageRow { id: m1.id.clone(), ..message(&c.id, &a.id, "mine", now) }]
        {
            assert!(!q!(harness, chat_insert(&again)));
        }
        assert!(call!(harness, chat_insert(&message(&a.id, &b.id, "", now))).is_err());
        let too_long = "x".repeat(jackioh_server::config::CHAT_MAX_CHARS + 1);
        assert!(call!(harness, chat_insert(&message(&a.id, &b.id, &too_long, now))).is_err());
        assert_eq!(q!(harness, chat_get(&m1.id)), Some(m1.clone()));
        assert_eq!(q!(harness, chat_get(&id())), None);

        assert_eq!(
            ids_of(&q!(harness, chat_page(&a.id, &b.id, None, 10))),
            vec![m1.id.clone(), m2.id.clone(), m3.id.clone()]
        );
        assert_eq!(
            ids_of(&q!(harness, chat_page(&b.id, &a.id, None, 2))),
            vec![m2.id.clone(), m3.id.clone()]
        );
        assert_eq!(
            ids_of(&q!(harness, chat_page(&a.id, &b.id, Some(&ChatCursor::of(&m3)), 10))),
            vec![m1.id.clone(), m2.id.clone()]
        );
        assert!(
            q!(harness, chat_page("urn:uuid:67e55044-10b1-426f-9247-bb680e5fe0c8", &b.id, None, 10))
                .is_empty()
        );

        let unread = |rows: IndexMap<String, i64>| rows.into_iter().collect::<Vec<(String, i64)>>();
        assert_eq!(unread(q!(harness, chat_unread(&b.id))), vec![(a.id.clone(), 2)]);
        assert_eq!(unread(q!(harness, chat_unread(&a.id))), vec![(b.id.clone(), 1)]);
        let read_at = now + 1_000;
        q!(harness, chat_mark_read(&b.id, &[m1.id.clone(), m2.id.clone(), m3.id.clone()], read_at));
        assert_eq!(must(q!(harness, chat_get(&m1.id)), "m1").read_at, Some(read_at));
        assert_eq!(must(q!(harness, chat_get(&m2.id)), "m2").read_at, None, "b cannot read a's inbox");
        assert!(q!(harness, chat_unread(&b.id)).is_empty());
        assert_eq!(unread(q!(harness, chat_unread(&c.id))), vec![(a.id.clone(), 1)]);

        let report = |reporter: &str, message_id: &str| -> ChatReportRow {
            from(json!({
                "id": id(),
                "messageId": message_id,
                "reporter": reporter,
                "reason": "rude",
                "createdAt": now,
            }))
        };
        assert!(q!(harness, chat_report(&report(&b.id, &m1.id))));
        assert!(!q!(harness, chat_report(&report(&b.id, &m1.id))), "reported once");
        assert!(call!(harness, chat_report(&report(&b.id, &id()))).is_err(), "no such message");

        let later: ChatReportRow = from(json!({
            "id": id(),
            "messageId": m4.id,
            "reporter": c.id,
            "reason": "spam",
            "createdAt": now + 1_000,
        }));
        assert!(q!(harness, chat_report(&later)));
        let listed = |rows: Vec<ChatReportListing>| -> Vec<(ChatMessageRow, String, String, i64)> {
            rows.into_iter()
                .map(|row| (row.message, row.report.reporter, row.report.reason, row.report.created_at))
                .collect()
        };
        let m1_read = must(q!(harness, chat_get(&m1.id)), "m1");
        assert_eq!(
            listed(q!(harness, chat_reports_all())),
            vec![
                (m1_read, b.id.clone(), "rude".to_string(), now),
                (m4.clone(), c.id.clone(), "spam".to_string(), now + 1_000),
            ]
        );

        assert_eq!(q!(harness, chat_purge(m2.created_at + 1)), 2);
        assert_eq!(
            listed(q!(harness, chat_reports_all())),
            vec![(m4.clone(), c.id.clone(), "spam".to_string(), now + 1_000)],
            "a report goes with its message"
        );
        assert!(q!(harness, chat_get(&m1.id)).is_none());
        assert_eq!(ids_of(&q!(harness, chat_page(&a.id, &b.id, None, 10))), vec![m3.id.clone()]);
        assert!(q!(harness, chat_report(&report(&b.id, &m3.id))));
    }

    /// B52: held once with its first date; read only while the sharer held a seat and the two are
    /// friends with neither blocking.
    async fn s7_replay_shares_are_read_while_friends_and_unblocked(harness: &StoreHarness) {
        let [a, b, c] = active_profiles(harness).await;
        let now = harness.now();
        q!(harness, friends_make(&a.id, &b.id, now - 10_000));
        q!(harness, friends_make(&c.id, &b.id, now - 10_000));
        let over = id();
        q!(harness, matches_create(&match_row(&over, &a.id, &c.id, harness, now - 9_000)));
        q!(harness, matches_append_actions(&[action_row(&over, 1, "p1", "n1", now - 8_000)]));
        q!(harness, matches_finish(&over, now - 5_000));
        let live = id();
        q!(harness, matches_create(&match_row(&live, &a.id, &c.id, harness, now - 9_000)));
        let elsewhere = id();
        q!(harness, matches_create(&match_row(&elsewhere, &b.id, &c.id, harness, now - 9_000)));
        q!(harness, matches_append_actions(&[action_row(&elsewhere, 1, "p1", "n1", now - 8_000)]));
        q!(harness, matches_finish(&elsewhere, now - 5_000));

        let share = |match_id: &str, sharer: &str, at: i64| -> ReplayShare {
            from(json!({ "matchId": match_id, "sharer": sharer, "friend": b.id, "createdAt": at }))
        };
        q!(harness, shares_put(&share(&over, &a.id, now - 3_000)));
        q!(harness, shares_put(&share(&over, &a.id, now)));
        q!(harness, shares_put(&share(&live, &a.id, now - 2_000)));
        q!(harness, shares_put(&share(&elsewhere, &a.id, now - 1_000)));
        assert!(
            call!(
                harness,
                shares_put(&from::<ReplayShare>(json!({
                    "matchId": over, "sharer": a.id, "friend": id(), "createdAt": now,
                })))
            )
            .is_err(),
            "a share with no profile"
        );

        assert_eq!(q!(harness, shares_sharers(&over, &b.id)), vec![a.id.clone()]);
        assert!(q!(harness, shares_sharers(&live, &b.id)).is_empty(), "a live match");
        assert!(q!(harness, shares_sharers(&elsewhere, &b.id)).is_empty(), "not a seat");
        assert_eq!(
            j(&q!(harness, shares_for(&b.id, 10))),
            json!([{ "matchId": over, "sharer": a.id, "createdAt": now - 3_000, "endedAt": now - 5_000 }])
        );

        q!(harness, shares_put(&share(&over, &c.id, now - 1_000)));
        assert_eq!(q!(harness, shares_sharers(&over, &b.id)), vec![a.id.clone(), c.id.clone()]);
        assert_eq!(q!(harness, shares_for(&b.id, 10)).len(), 2);

        assert!(q!(harness, friends_remove(&a.id, &b.id)));
        assert_eq!(q!(harness, shares_sharers(&over, &b.id)), vec![c.id.clone()]);
        q!(harness, friends_make(&a.id, &b.id, now));
        q!(harness, blocks_add(&b.id, &a.id, now));
        assert_eq!(q!(harness, shares_sharers(&over, &b.id)), vec![c.id.clone()]);
        assert!(q!(harness, blocks_remove(&b.id, &a.id)));
        assert_eq!(q!(harness, shares_sharers(&over, &b.id)), vec![a.id.clone(), c.id.clone()]);

        q!(harness, shares_remove(&over, &a.id, &b.id));
        q!(harness, shares_remove(&over, &a.id, &b.id));
        assert_eq!(q!(harness, shares_sharers(&over, &b.id)), vec![c.id.clone()]);
        assert!(q!(harness, shares_sharers("not-a-uuid", &b.id)).is_empty());
    }

    /// §9.5's "or the retention purge takes the log".
    async fn s7_replay_shares_hide_a_match_whose_log_the_purge_took(harness: &StoreHarness) {
        let [a, b] = active_profiles(harness).await;
        let now = harness.now();
        let day: i64 = 86_400_000;
        q!(harness, friends_make(&a.id, &b.id, now - 92 * day));
        let over = id();
        q!(harness, matches_create(&match_row(&over, &a.id, &b.id, harness, now - 92 * day)));
        q!(harness, matches_append_actions(&[action_row(&over, 1, "p1", "n1", now - 92 * day)]));
        q!(harness, matches_finish(&over, now - 91 * day));
        let share: ReplayShare = from(json!({
            "matchId": over, "sharer": a.id, "friend": b.id, "createdAt": now - 91 * day,
        }));
        q!(harness, shares_put(&share));

        assert_eq!(q!(harness, shares_sharers(&over, &b.id)), vec![a.id.clone()]);
        assert_eq!(q!(harness, shares_for(&b.id, 10)).len(), 1);

        let cutoffs: RetentionPurgeInput = from(json!({
            "activationsBefore": now - 30 * day,
            "matchActionsEndedBefore": now - 90 * day,
            "playTelemetryEndedBefore": now - 365 * day,
            "gameRecordsRecordedBefore": now - 7 * day,
        }));
        q!(harness, purge_expired(&cutoffs));
        assert!(q!(harness, matches_actions(&over)).is_empty());
        assert!(!q!(harness, matches_has_actions(&over)));
        assert!(q!(harness, shares_sharers(&over, &b.id)).is_empty());
        assert!(q!(harness, shares_for(&b.id, 10)).is_empty());
    }

    /// R4390001: no log row (purged, or never existed) deletes the share; one with a log stays.
    async fn r4390001_shares_of_a_match_with_no_log_left_are_purged(harness: &StoreHarness) {
        let [a, b] = active_profiles(harness).await;
        let now = harness.now();
        let day: i64 = 86_400_000;
        q!(harness, friends_make(&a.id, &b.id, now - 92 * day));
        let old = id();
        q!(harness, matches_create(&match_row(&old, &a.id, &b.id, harness, now - 92 * day)));
        q!(harness, matches_append_actions(&[action_row(&old, 1, "p1", "n1", now - 92 * day)]));
        q!(harness, matches_finish(&old, now - 91 * day));
        let recent = id();
        q!(harness, matches_create(&match_row(&recent, &a.id, &b.id, harness, now - 2 * day)));
        q!(harness, matches_append_actions(&[action_row(&recent, 1, "p1", "n1", now - 2 * day)]));
        q!(harness, matches_finish(&recent, now - day));
        for over in [&old, &recent] {
            let share: ReplayShare = from(json!({
                "matchId": over, "sharer": a.id, "friend": b.id, "createdAt": now - day,
            }));
            q!(harness, shares_put(&share));
        }

        assert_eq!(q!(harness, shares_purge_orphaned()), 0, "{}", harness.name);
        assert_eq!(q!(harness, shares_for(&b.id, 10)).len(), 2);

        let cutoffs: RetentionPurgeInput = from(json!({
            "activationsBefore": now - 30 * day,
            "matchActionsEndedBefore": now - 90 * day,
            "playTelemetryEndedBefore": now - 365 * day,
            "gameRecordsRecordedBefore": now - 7 * day,
        }));
        q!(harness, purge_expired(&cutoffs));
        let never = id();
        let ghost: ReplayShare = from(json!({
            "matchId": never, "sharer": a.id, "friend": b.id, "createdAt": now - day,
        }));
        q!(harness, shares_put(&ghost));

        assert_eq!(q!(harness, shares_purge_orphaned()), 2, "{}", harness.name);
        assert_eq!(q!(harness, shares_purge_orphaned()), 0, "{}", harness.name);
        let kept = q!(harness, shares_for(&b.id, 10));
        assert_eq!(kept.len(), 1, "{}", harness.name);
        assert_eq!(kept[0].match_id, recent);
        assert_eq!(q!(harness, shares_sharers(&recent, &b.id)), vec![a.id.clone()], "{}", harness.name);
    }

    async fn s7_replay_shares_list_the_newest_up_to_the_limit(harness: &StoreHarness) {
        let [a, b] = active_profiles(harness).await;
        let now = harness.now();
        q!(harness, friends_make(&a.id, &b.id, now - 10_000));
        let mut ids = Vec::new();
        for n in 0..3_i64 {
            let over = id();
            q!(harness, matches_create(&match_row(&over, &a.id, &b.id, harness, now - 9_000)));
            q!(harness, matches_append_actions(&[action_row(&over, 1, "p1", "n1", now - 8_000)]));
            q!(harness, matches_finish(&over, now - 5_000));
            let share: ReplayShare = from(json!({
                "matchId": over, "sharer": a.id, "friend": b.id, "createdAt": now - 3_000 + n * 1_000,
            }));
            q!(harness, shares_put(&share));
            ids.push(over);
        }

        let newest_two: Vec<String> =
            q!(harness, shares_for(&b.id, 2)).into_iter().map(|row| row.match_id).collect();
        assert_eq!(newest_two, vec![ids[2].clone(), ids[1].clone()], "{}", harness.name);
        assert_eq!(q!(harness, shares_for(&b.id, 3)).len(), 3, "{}", harness.name);
        assert_eq!(q!(harness, shares_for(&b.id, 10)).len(), 3, "{}", harness.name);
    }

    /// R4391000 (#4391): a held one keeps its first `created_at`.
    async fn r4391000_shares_put_reports_whether_it_wrote_a_row(harness: &StoreHarness) {
        let [a, b] = active_profiles(harness).await;
        let now = harness.now();
        q!(harness, friends_make(&a.id, &b.id, now - 10_000));
        let mut shares = Vec::new();
        for _ in 0..2 {
            let over = id();
            q!(harness, matches_create(&match_row(&over, &a.id, &b.id, harness, now - 9_000)));
            q!(harness, matches_append_actions(&[action_row(&over, 1, "p1", "n1", now - 8_000)]));
            q!(harness, matches_finish(&over, now - 5_000));
            let share: ReplayShare = from(json!({
                "matchId": over, "sharer": a.id, "friend": b.id, "createdAt": now - 3_000,
            }));
            shares.push(share);
        }

        assert!(q!(harness, shares_put(&shares[0])), "{}", harness.name);
        assert!(!q!(harness, shares_put(&shares[0])), "{}", harness.name);
        let later: ReplayShare = from(json!({
            "matchId": shares[0].match_id, "sharer": a.id, "friend": b.id, "createdAt": now - 1_000,
        }));
        assert!(!q!(harness, shares_put(&later)), "{}", harness.name);
        let held = q!(harness, shares_for(&b.id, 10));
        assert_eq!(held.len(), 1, "{}", harness.name);
        assert_eq!(held[0].created_at, now - 3_000, "{}", harness.name);

        assert!(q!(harness, shares_put(&shares[1])), "{}", harness.name);
        q!(harness, shares_remove(&shares[0].match_id, &a.id, &b.id));
        assert!(q!(harness, shares_put(&shares[0])), "{}", harness.name);
    }

    /// B47, B50 (#936 review): one statement each however many profiles: series holds, newest live
    /// co-op, watchable live 1v1s (friends, unblocked, the friend seated; no setting refuses it,
    /// R2615000), and co-op matches seating someone blocked (R2881000).
    async fn s7_presence_reads_many_profiles_at_once(harness: &StoreHarness) {
        let [viewer, rival, watched, ranked, blocked, stranger, picking, coop, idle] =
            active_profiles(harness).await;
        let now = harness.now();
        for friend in [&watched, &ranked, &blocked, &picking, &coop, &idle] {
            q!(harness, friends_make(&viewer.id, &friend.id, now));
        }
        q!(harness, blocks_add(&blocked.id, &viewer.id, now));
        let live = |p1: &str, ranked: bool| -> MatchRow {
            from(spread(j(&match_row(&id(), p1, &rival.id, harness, now)), json!({ "ranked": ranked })))
        };
        for (player, is_ranked) in [(&watched, false), (&ranked, true), (&blocked, false), (&stranger, false)]
        {
            let row = live(&player.id, is_ranked);
            q!(harness, matches_create(&row));
            q!(harness, profiles_set_in_match(&player.id, Some(row.id.as_str())));
        }
        let against = match_row(&id(), &viewer.id, &idle.id, harness, now);
        q!(harness, matches_create(&against));
        q!(harness, profiles_set_in_match(&idle.id, Some(against.id.as_str())));

        let named: Vec<String> = [&idle, &watched, &ranked, &blocked, &stranger, &picking, &coop]
            .iter()
            .map(|profile| profile.id.clone())
            .collect();
        assert_eq!(
            q!(harness, presence_watchable(&viewer.id, &named)),
            vec![watched.id.clone(), ranked.id.clone()]
        );
        assert!(q!(harness, presence_watchable("not-a-uuid", &named)).is_empty());
        assert!(q!(harness, presence_watchable(&viewer.id, &[])).is_empty());

        q!(harness, series_create(&super::series::series_row(harness, &rival.id, &picking.id, json!({}))));
        let finished = super::series::series_row(
            harness,
            &coop.id,
            &idle.id,
            json!({ "status": "over", "winner": "p1", "endReason": "forfeit", "endedAt": now }),
        );
        q!(harness, series_create(&finished));
        assert_eq!(q!(harness, presence_in_series(&named)), vec![picking.id.clone()]);
        assert!(q!(harness, presence_in_series(&[])).is_empty());

        let coop_match = |a1: &str, a2: &str, at: i64| -> DuosMatch {
            from(json!({
                "id": id(),
                "seed": "seed-duos",
                "a1": a1,
                "a2": a2,
                "difficulty": "easy",
                "options": {
                    "decks": { "a1": ["core-001"], "a2": ["core-002"], "b1": ["core-003"], "b2": ["core-004"] },
                    "dealt": [],
                    "teams": { "a": j(&DUOS_HUMAN_TEAM), "b": j(&DUOS_HUMAN_TEAM) },
                    "handicaps": { "a1": null, "a2": null, "b1": null, "b2": null },
                },
                "createdAt": at,
                "endedAt": null,
                "result": null,
            }))
        };
        let older = coop_match(&coop.id, &stranger.id, now - 2_000);
        let newer = coop_match(&rival.id, &coop.id, now - 1_000);
        let ended = coop_match(&idle.id, &rival.id, now - 500);
        for row in [&older, &newer, &ended] {
            q!(harness, duos_matches_create(row));
        }
        assert!(q!(harness, duos_matches_finish(&ended.id, &json!({ "outcome": "draw" }), now)));
        assert_eq!(
            q!(harness, presence_in_duos(&named)).into_iter().collect::<Vec<(String, String)>>(),
            vec![(stranger.id.clone(), older.id.clone()), (coop.id.clone(), newer.id.clone())]
        );
        assert!(q!(harness, presence_in_duos(&[])).is_empty());

        // R2881000: either way: `blocked` blocked the viewer, the viewer blocks `stranger`.
        let teamed = coop_match(&watched.id, &blocked.id, now - 250);
        q!(harness, duos_matches_create(&teamed));
        q!(harness, blocks_add(&viewer.id, &stranger.id, now));
        let games: Vec<String> = [&newer.id, &teamed.id, &"not-a-uuid".to_string(), &older.id]
            .iter()
            .map(|id| id.to_string())
            .collect();
        assert_eq!(
            q!(harness, presence_duos_blocked(&viewer.id, &games)),
            vec![teamed.id.clone(), older.id.clone()]
        );
        assert!(q!(harness, presence_duos_blocked(&viewer.id, &[])).is_empty());
        assert!(q!(harness, presence_duos_blocked("not-a-uuid", &games)).is_empty());
    }

    fn duos_options() -> Value {
        json!({
            "decks": { "a1": ["core-001"], "a2": ["core-002"], "b1": ["core-003"], "b2": ["core-004"] },
            "dealt": [],
            "teams": { "a": j(&DUOS_HUMAN_TEAM), "b": j(&DUOS_HUMAN_TEAM) },
            "handicaps": { "a1": null, "a2": null, "b1": null, "b2": null },
        })
    }

    /// R3731002: a 2v2's options, team B played by people.
    fn duos_options_with_team_b() -> Value {
        let mut options = duos_options();
        options["teamB"] = json!("people");
        options
    }

    /// A live co-op game of `a1` and `a2`; `over` (a 2v2's `b1`/`b2` and `teamB`, an `endedAt`) spreads
    /// extra fields over it.
    fn duos_row(game_id: &str, a1: &str, a2: &str, over: Value) -> DuosMatch {
        from(spread(
            json!({
                "id": game_id,
                "seed": "seed-duos",
                "a1": a1,
                "a2": a2,
                "b1": "",
                "b2": "",
                "difficulty": "easy",
                "options": duos_options(),
                "createdAt": 0,
                "endedAt": null,
                "result": null,
            }),
            over,
        ))
    }

    /// The friendship gate `watchable_in` had before #10759, as its two reads gave it.
    async fn old_friends(harness: &StoreHarness, viewer: &str, friend: &str) -> bool {
        if viewer == friend {
            return false;
        }
        if q!(harness, friends_get(viewer, friend)).is_none() {
            return false;
        }
        !q!(harness, blocks_between(viewer, friend))
    }

    /// The 1v1 checks `watchable_in` made before #10759, as its reads gave them.
    async fn old_1v1(harness: &StoreHarness, viewer: &str, friend: &str, match_id: &str) -> MatchWatch {
        if !old_friends(harness, viewer, friend).await {
            return MatchWatch::Refused;
        }
        let Some(seats) = q!(harness, matches_seats(match_id)) else {
            return MatchWatch::NoMatch;
        };
        if seats.phase != MatchPhase::Live {
            return MatchWatch::Refused;
        }
        let Some(row) = q!(harness, matches_get(match_id)) else {
            return MatchWatch::Refused;
        };
        let seated = |id: &str| row.players.0 == id || row.players.1 == id;
        if row.status == MatchStatus::Live && seated(friend) && !seated(viewer) {
            MatchWatch::Allowed
        } else {
            MatchWatch::Refused
        }
    }

    /// The co-op checks `watchable_in` made before #10759, as its reads gave them.
    async fn old_duos(harness: &StoreHarness, viewer: &str, friend: &str, match_id: &str) -> bool {
        if !old_friends(harness, viewer, friend).await {
            return false;
        }
        let Some(row) = q!(harness, duos_matches_get(match_id)) else {
            return false;
        };
        let Some(seat) = row.seat_of(friend) else {
            return false;
        };
        if row.ended_at.is_some() || row.seat_of(viewer).is_some() {
            return false;
        }
        !q!(harness, blocks_between(viewer, row.profile_at(seat.teammate())))
    }

    async fn watch_1v1_agrees(
        harness: &StoreHarness,
        viewer: &str,
        friend: &str,
        match_id: &str,
        expected: MatchWatch,
        case: &str,
    ) {
        let one = q!(harness, matches_may_watch(viewer, friend, match_id));
        assert_eq!(one, old_1v1(harness, viewer, friend, match_id).await, "agreement: {case}");
        assert_eq!(one, expected, "{case}");
    }

    async fn watch_duos_agrees(
        harness: &StoreHarness,
        viewer: &str,
        friend: &str,
        match_id: &str,
        expected: bool,
        case: &str,
    ) {
        let one = q!(harness, duos_matches_may_watch(viewer, friend, match_id));
        assert_eq!(one, old_duos(harness, viewer, friend, match_id).await, "agreement: {case}");
        assert_eq!(one, expected, "{case}");
    }

    /// #10759: the 1v1 one-read agrees with the reads `watchable_in` made before it on every matrix case,
    /// an open reservation among them.
    async fn matches_may_watch_agrees_with_watchable_in(harness: &StoreHarness) {
        let [viewer, friend, rival, stranger, blocked] = active_profiles(harness).await;
        let now = harness.now();
        for other in [&friend, &rival, &blocked] {
            q!(harness, friends_make(&viewer.id, &other.id, now));
        }
        q!(harness, friends_make(&friend.id, &rival.id, now));
        q!(harness, blocks_add(&viewer.id, &blocked.id, now));

        let live = id();
        q!(harness, matches_create(&match_row(&live, &friend.id, &rival.id, harness, now)));
        watch_1v1_agrees(harness, &viewer.id, &friend.id, &live, MatchWatch::Allowed, "live, friend seated")
            .await;
        watch_1v1_agrees(
            harness,
            &friend.id,
            &viewer.id,
            &live,
            MatchWatch::Refused,
            "the friend is not seated",
        )
        .await;
        watch_1v1_agrees(harness, &rival.id, &friend.id, &live, MatchWatch::Refused, "the watcher is seated")
            .await;
        watch_1v1_agrees(harness, &stranger.id, &friend.id, &live, MatchWatch::Refused, "strangers").await;
        watch_1v1_agrees(harness, &viewer.id, &stranger.id, &live, MatchWatch::Refused, "a stranger watched")
            .await;
        watch_1v1_agrees(harness, &viewer.id, &viewer.id, &live, MatchWatch::Refused, "a self-watch").await;

        let over = id();
        q!(harness, matches_create(&match_row(&over, &friend.id, &rival.id, harness, now)));
        q!(harness, matches_finish(&over, now));
        watch_1v1_agrees(harness, &viewer.id, &friend.id, &over, MatchWatch::Refused, "a finished match")
            .await;

        watch_1v1_agrees(harness, &viewer.id, &friend.id, &id(), MatchWatch::NoMatch, "an unknown match")
            .await;
        watch_1v1_agrees(
            harness,
            &stranger.id,
            &friend.id,
            &id(),
            MatchWatch::Refused,
            "strangers, no match",
        )
        .await;
        // Postgres refuses it unread; the fake finds no match by it.
        let none = q!(harness, matches_may_watch(&viewer.id, &friend.id, "no-id"));
        assert_ne!(none, MatchWatch::Allowed, "a match id that is none");

        // A reservation is a 1v1 match not yet live.
        let open = id();
        q!(harness, rooms_create(&super::rooms::room(harness, "ABC234", &friend.id, json!({}))));
        must(q!(harness, rooms_claim("ABC234", &rival.id, &open, now)), "the claim");
        watch_1v1_agrees(harness, &viewer.id, &friend.id, &open, MatchWatch::Refused, "a reservation").await;
        watch_1v1_agrees(
            harness,
            "no-id",
            &friend.id,
            &live,
            MatchWatch::Refused,
            "a viewer id that is none",
        )
        .await;
        watch_1v1_agrees(
            harness,
            &viewer.id,
            "no-id",
            &live,
            MatchWatch::Refused,
            "a friend id that is none",
        )
        .await;

        // A block either way refuses, and lifting it lets the watcher back in.
        let held = id();
        q!(harness, matches_create(&match_row(&held, &blocked.id, &rival.id, harness, now)));
        watch_1v1_agrees(harness, &viewer.id, &blocked.id, &held, MatchWatch::Refused, "blocked either way")
            .await;
        watch_1v1_agrees(
            harness,
            &blocked.id,
            &viewer.id,
            &held,
            MatchWatch::Refused,
            "blocked the other way",
        )
        .await;
        assert!(q!(harness, blocks_remove(&viewer.id, &blocked.id)));
        watch_1v1_agrees(harness, &viewer.id, &blocked.id, &held, MatchWatch::Allowed, "unblocked").await;

        // A deleted seat answers false, as the empty id no profile holds does; the live match ends
        // first, since no account holding one can be deleted.
        q!(harness, matches_finish(&live, now));
        assert!(q!(harness, profiles_remove(&friend.id)));
        watch_1v1_agrees(harness, &viewer.id, &friend.id, &live, MatchWatch::Refused, "a deleted seat").await;
    }

    /// #10759: the co-op one-read agrees with the reads `watchable_in` made before it on every matrix case,
    /// R2881000's teammate-only block among them (#4685's broader check stays rejected).
    async fn duos_may_watch_agrees_with_watchable_in(harness: &StoreHarness) {
        let [viewer, friend, mate, other, stranger, blocked] = active_profiles(harness).await;
        let now = harness.now();
        for pal in [&friend, &mate, &other, &blocked] {
            q!(harness, friends_make(&viewer.id, &pal.id, now));
        }

        let coop = id();
        q!(harness, duos_matches_create(&duos_row(&coop, &friend.id, &mate.id, json!({}))));
        watch_duos_agrees(harness, &viewer.id, &friend.id, &coop, true, "live, friend seated").await;
        watch_duos_agrees(harness, &friend.id, &viewer.id, &coop, false, "the friend is not seated").await;
        watch_duos_agrees(harness, &stranger.id, &friend.id, &coop, false, "strangers").await;
        watch_duos_agrees(harness, &viewer.id, &stranger.id, &coop, false, "a stranger watched").await;
        watch_duos_agrees(harness, &viewer.id, &viewer.id, &coop, false, "a self-watch").await;

        let elsewhere = id();
        q!(harness, duos_matches_create(&duos_row(&elsewhere, &other.id, &mate.id, json!({}))));
        watch_duos_agrees(harness, &viewer.id, &friend.id, &elsewhere, false, "seated elsewhere").await;

        let over = id();
        q!(harness, duos_matches_create(&duos_row(&over, &friend.id, &mate.id, json!({}))));
        q!(harness, duos_matches_finish(&over, &json!({ "outcome": "draw" }), now));
        watch_duos_agrees(harness, &viewer.id, &friend.id, &over, false, "an ended game").await;

        let sat = id();
        q!(harness, duos_matches_create(&duos_row(&sat, &friend.id, &viewer.id, json!({}))));
        watch_duos_agrees(harness, &viewer.id, &friend.id, &sat, false, "the watcher is seated").await;

        // A block with the teammate either way refuses; one with anyone else is ignored (#4685).
        q!(harness, blocks_add(&viewer.id, &mate.id, now));
        watch_duos_agrees(harness, &viewer.id, &friend.id, &coop, false, "teammate blocked").await;
        assert!(q!(harness, blocks_remove(&viewer.id, &mate.id)));
        q!(harness, blocks_add(&mate.id, &viewer.id, now));
        watch_duos_agrees(harness, &viewer.id, &friend.id, &coop, false, "teammate blocked back").await;
        assert!(q!(harness, blocks_remove(&mate.id, &viewer.id)));
        q!(harness, blocks_add(&viewer.id, &other.id, now));
        watch_duos_agrees(harness, &viewer.id, &friend.id, &coop, true, "another seat blocked").await;
        assert!(q!(harness, blocks_remove(&viewer.id, &other.id)));
        q!(harness, blocks_add(&viewer.id, &blocked.id, now));
        watch_duos_agrees(harness, &viewer.id, &friend.id, &coop, true, "an outsider blocked").await;
        assert!(q!(harness, blocks_remove(&viewer.id, &blocked.id)));

        // R3731002: team B's people are watched as team A's are, teammate-blocked by their own pair.
        let two = id();
        q!(
            harness,
            duos_matches_create(&duos_row(
                &two,
                &other.id,
                &mate.id,
                json!({ "b1": friend.id, "b2": blocked.id, "options": duos_options_with_team_b() }),
            ))
        );
        watch_duos_agrees(harness, &viewer.id, &friend.id, &two, true, "team B seated").await;
        q!(harness, blocks_add(&viewer.id, &blocked.id, now));
        watch_duos_agrees(harness, &viewer.id, &friend.id, &two, false, "team B's pair blocked").await;
        assert!(q!(harness, blocks_remove(&viewer.id, &blocked.id)));
        q!(harness, blocks_add(&viewer.id, &other.id, now));
        watch_duos_agrees(harness, &viewer.id, &friend.id, &two, true, "team A blocked, ignored").await;
        assert!(q!(harness, blocks_remove(&viewer.id, &other.id)));

        watch_duos_agrees(harness, &viewer.id, &friend.id, &id(), false, "an unknown game").await;
        watch_duos_agrees(harness, &viewer.id, &friend.id, "no-id", false, "a game id that is none").await;
        watch_duos_agrees(harness, "no-id", &friend.id, &coop, false, "a viewer id that is none").await;
        watch_duos_agrees(harness, &viewer.id, "no-id", &coop, false, "a friend id that is none").await;

        // A deleted seat answers false; the live games end first, since no account holding one can
        // be deleted.
        let end = json!({ "outcome": "draw" });
        for game in [&coop, &sat, &two] {
            q!(harness, duos_matches_finish(&game, &end, now));
        }
        assert!(q!(harness, profiles_remove(&friend.id)));
        watch_duos_agrees(harness, &viewer.id, &friend.id, &coop, false, "a deleted seat").await;
    }

    /// (R264): only named owners a live series holds.
    async fn scoped_series_membership_ignores_outside_owners(harness: &StoreHarness) {
        let [owner_a, owner_b, idle, out_a, out_b, out_c, out_d, out_e] = active_profiles(harness).await;
        let now = harness.now();
        q!(harness, series_create(&super::series::series_row(harness, &out_a.id, &out_b.id, json!({}))));
        q!(harness, series_create(&super::series::series_row(harness, &owner_a.id, &out_c.id, json!({}))));
        q!(harness, series_create(&super::series::series_row(harness, &out_d.id, &owner_b.id, json!({}))));
        q!(
            harness,
            series_create(&super::series::series_row(
                harness,
                &idle.id,
                &out_e.id,
                json!({ "status": "over", "winner": "p1", "endReason": "forfeit", "endedAt": now }),
            ))
        );

        let named = vec![idle.id.clone(), owner_a.id.clone(), owner_b.id.clone(), "not-a-uuid".to_string()];
        assert_eq!(
            q!(harness, presence_in_series(&named)),
            vec![owner_a.id.clone(), owner_b.id.clone()],
            "{}",
            harness.name
        );
        assert!(q!(harness, presence_in_series(&[])).is_empty(), "{}", harness.name);
        assert!(
            q!(harness, presence_in_series(&[idle.id.clone(), "not-a-uuid".to_string()])).is_empty(),
            "{}",
            harness.name
        );
    }

    /// R1435000: judged as the friend's own read (seat, friends, no block), first shared first.
    async fn r1435000_a_sharers_shares_are_read_while_each_friend_may_read_them(harness: &StoreHarness) {
        let [a, b, c, d] = active_profiles(harness).await;
        let now = harness.now();
        for (x, y) in [(&a, &b), (&a, &d), (&c, &b)] {
            q!(harness, friends_make(&x.id, &y.id, now - 10_000));
        }
        let over = id();
        q!(harness, matches_create(&match_row(&over, &a.id, &c.id, harness, now - 9_000)));
        q!(harness, matches_append_actions(&[action_row(&over, 1, "p1", "n1", now - 8_000)]));
        q!(harness, matches_finish(&over, now - 5_000));
        let live = id();
        q!(harness, matches_create(&match_row(&live, &a.id, &c.id, harness, now - 9_000)));
        let elsewhere = id();
        q!(harness, matches_create(&match_row(&elsewhere, &b.id, &c.id, harness, now - 9_000)));
        q!(harness, matches_append_actions(&[action_row(&elsewhere, 1, "p1", "n1", now - 8_000)]));
        q!(harness, matches_finish(&elsewhere, now - 5_000));

        let share = |match_id: &str, sharer: &str, friend: &str, at: i64| -> ReplayShare {
            from(json!({ "matchId": match_id, "sharer": sharer, "friend": friend, "createdAt": at }))
        };
        q!(harness, shares_put(&share(&over, &a.id, &d.id, now - 2_000)));
        q!(harness, shares_put(&share(&over, &a.id, &b.id, now - 3_000)));
        q!(harness, shares_put(&share(&over, &c.id, &b.id, now - 1_000)));
        q!(harness, shares_put(&share(&live, &a.id, &b.id, now - 1_000)));
        q!(harness, shares_put(&share(&elsewhere, &a.id, &b.id, now - 1_000)));

        assert_eq!(q!(harness, shares_by(&over, &a.id)), vec![b.id.clone(), d.id.clone()]);
        assert_eq!(q!(harness, shares_by(&over, &c.id)), vec![b.id.clone()]);
        assert!(q!(harness, shares_by(&over, &b.id)).is_empty(), "b shared nothing");
        assert!(q!(harness, shares_by(&live, &a.id)).is_empty(), "a live match");
        assert!(q!(harness, shares_by(&elsewhere, &a.id)).is_empty(), "not a seat");

        assert!(q!(harness, friends_remove(&a.id, &d.id)));
        assert_eq!(q!(harness, shares_by(&over, &a.id)), vec![b.id.clone()]);
        q!(harness, blocks_add(&b.id, &a.id, now));
        assert!(q!(harness, shares_by(&over, &a.id)).is_empty());
        assert!(q!(harness, blocks_remove(&b.id, &a.id)));
        assert_eq!(q!(harness, shares_by(&over, &a.id)), vec![b.id.clone()]);

        q!(harness, shares_remove(&over, &a.id, &b.id));
        assert!(q!(harness, shares_by(&over, &a.id)).is_empty());
        assert!(q!(harness, shares_by("not-a-uuid", &a.id)).is_empty());
    }

    /// B46, B52 (#936 review): either way.
    async fn s7_shares_between_a_pair_go_together(harness: &StoreHarness) {
        let [a, b, c] = active_profiles(harness).await;
        let now = harness.now();
        let over = id();
        q!(harness, matches_create(&match_row(&over, &a.id, &b.id, harness, now - 9_000)));
        q!(harness, matches_append_actions(&[action_row(&over, 1, "p1", "n1", now - 8_000)]));
        q!(harness, matches_finish(&over, now - 5_000));
        for (sharer, friend) in [(&a, &b), (&b, &a), (&a, &c), (&b, &c)] {
            q!(harness, friends_make(&sharer.id, &friend.id, now - 10_000));
            let share: ReplayShare = from(json!({
                "matchId": over, "sharer": sharer.id, "friend": friend.id, "createdAt": now,
            }));
            q!(harness, shares_put(&share));
        }

        assert_eq!(q!(harness, shares_remove_between(&b.id, &a.id)), 2);
        assert_eq!(q!(harness, shares_remove_between(&a.id, &b.id)), 0);
        assert!(q!(harness, shares_sharers(&over, &a.id)).is_empty());
        assert!(q!(harness, shares_sharers(&over, &b.id)).is_empty());
        assert_eq!(sorted(&q!(harness, shares_sharers(&over, &c.id))), sorted(&[a.id.clone(), b.id.clone()]));
        assert_eq!(q!(harness, shares_remove_between("not-a-uuid", &a.id)), 0);
    }

    /// B49 (#936 review): open or closed. R9756000: the purge answers the rows it deleted.
    async fn s7_challenges_lapsed_by_now_are_purged_whatever_their_state(harness: &StoreHarness) {
        let [a, b, c] = active_profiles(harness).await;
        let now = harness.now();
        let open = challenge(&a.id, &b.id, "KLM234", now - 3_000, now - 1);
        let declined = challenge(&b.id, &a.id, "LMN345", now - 3_000, now);
        let live = challenge(&a.id, &c.id, "MNP456", now - 3_000, now + 1);
        for row in [&open, &declined, &live] {
            assert!(q!(harness, challenges_create(row, now - 3_000)));
        }
        let declined =
            must(q!(harness, challenges_close(&declined.id, ChallengeState::Declined)), "the decline");
        assert_eq!(declined.state, ChallengeState::Declined);

        // Open or closed: both go, each answered with its state; in no promised order, so by id.
        let mut purged = q!(harness, challenges_purge(now));
        purged.sort_by(|a, b| a.id.cmp(&b.id));
        let mut wanted = [open.clone(), declined.clone()];
        wanted.sort_by(|a, b| a.id.cmp(&b.id));
        assert_eq!(purged, wanted);

        assert!(q!(harness, challenges_get(&open.id)).is_none());
        assert!(q!(harness, challenges_get(&declined.id)).is_none());
        assert_eq!(q!(harness, challenges_get(&live.id)), Some(live.clone()));
        assert!(q!(harness, challenges_purge(now)).is_empty());
    }

    /// R6023000: the Live tab's people online, those seen at `since` or after.
    async fn r6023000_presence_counts_the_profiles_seen_since(harness: &StoreHarness) {
        let [a, b, c] = active_profiles(harness).await;
        let now = harness.now();
        assert_eq!(q!(harness, presence_count_since(now - 10_000)), 0);
        q!(harness, presence_touch(&a.id, now));
        q!(harness, presence_touch(&b.id, now - 10_000));
        q!(harness, presence_touch(&c.id, now - 10_001));
        assert_eq!(q!(harness, presence_count_since(now - 10_000)), 2);
        assert_eq!(q!(harness, presence_count_since(now)), 1);
        assert_eq!(q!(harness, presence_count_since(now + 1)), 0);
        q!(harness, presence_touch(&c.id, now));
        assert_eq!(q!(harness, presence_count_since(now)), 2);
    }

    async fn s7_a_deleted_profile_takes_its_social_rows(harness: &StoreHarness) {
        let [a, b, c] = active_profiles(harness).await;
        let now = harness.now();
        q!(harness, friends_make(&a.id, &b.id, now));
        q!(harness, friends_make(&b.id, &c.id, now));
        assert!(q!(harness, friends_request_create(&request(&c.id, &a.id, now))));
        q!(harness, blocks_add(&c.id, &a.id, now));
        q!(harness, presence_touch(&a.id, now));
        assert!(q!(harness, challenges_create(&challenge(&b.id, &a.id, "JKL456", now, now + 60_000), now)));
        q!(harness, chat_insert(&message(&b.id, &a.id, "bye", now)));
        q!(harness, chat_insert(&message(&b.id, &c.id, "stay", now)));

        assert!(q!(harness, profiles_remove(&a.id)));
        let left = q!(harness, friends_of(&b.id));
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].other(&b.id), c.id);
        assert!(q!(harness, friends_requests_of(&c.id)).is_empty());
        assert!(q!(harness, blocks_of(&c.id)).is_empty());
        assert!(q!(harness, presence_last_seen(std::slice::from_ref(&a.id))).is_empty());
        assert!(q!(harness, challenges_open_of(&b.id, now)).is_empty());
        assert!(q!(harness, chat_page(&b.id, &a.id, None, 10)).is_empty());
        assert_eq!(q!(harness, chat_page(&b.id, &c.id, None, 10)).len(), 1);
    }

    /// R1384000: `(created_at, id)` order reads a burst in one instant once each, wherever a page ends.
    async fn r1384000_chat_pages_run_in_time_then_id_order_across_a_tie(harness: &StoreHarness) {
        const PAGE: i64 = 2;
        let [a, b] = active_profiles(harness).await;
        let now = harness.now();
        let mut rows = vec![message(&a.id, &b.id, "before the tie", now - 2_000)];
        for n in 0..5 {
            let (from, to) = if n % 2 == 0 { (&a, &b) } else { (&b, &a) };
            rows.push(message(&from.id, &to.id, &format!("tied {n}"), now - 1_000));
        }
        rows.push(message(&a.id, &b.id, "after the tie", now));
        for row in &rows {
            q!(harness, chat_insert(row));
        }
        rows.sort_by(|x, y| (x.created_at, &x.id).cmp(&(y.created_at, &y.id)));

        let mut read_back: Vec<String> = Vec::new();
        let mut before: Option<ChatCursor> = None;
        for _ in 0..=rows.len() {
            let page = q!(harness, chat_page(&a.id, &b.id, before.as_ref(), PAGE));
            let Some(oldest) = page.first() else { break };
            before = Some(ChatCursor::of(oldest));
            read_back.splice(0..0, ids_of(&page));
        }
        assert_eq!(read_back, ids_of(&rows));

        assert_eq!(
            ids_of(&q!(harness, chat_page(&b.id, &a.id, Some(&ChatCursor::of(&rows[3])), 10))),
            ids_of(&rows[..3])
        );
    }

    both_stores!(
        s7_friend_requests_are_one_per_direction_and_go_between_a_pair,
        s7_friendships_are_one_per_pair_and_take_the_requests_with_them,
        s7_blocks_are_directed_and_judged_either_way,
        s7_blocks_with_judges_either_way_and_ignores_non_uuid_ids,
        s7_blocks_between_many_matches_repeated_blocks_between,
        s7_presence_and_profiles_find,
        r6023000_presence_counts_the_profiles_seen_since,
        s7_challenges_open_close_accept_and_lapse,
        s7_a_freed_room_goes_only_while_unjoined,
        s7_chat_pages_reads_reports_and_purges,
        r1384000_chat_pages_run_in_time_then_id_order_across_a_tie,
        s7_replay_shares_are_read_while_friends_and_unblocked,
        s7_replay_shares_hide_a_match_whose_log_the_purge_took,
        s7_replay_shares_list_the_newest_up_to_the_limit,
        r4391000_shares_put_reports_whether_it_wrote_a_row,
        r1435000_a_sharers_shares_are_read_while_each_friend_may_read_them,
        s7_a_deleted_profile_takes_its_social_rows,
        s7_presence_reads_many_profiles_at_once,
        matches_may_watch_agrees_with_watchable_in,
        duos_may_watch_agrees_with_watchable_in,
        scoped_series_membership_ignores_outside_owners,
        s7_shares_between_a_pair_go_together,
        s7_challenges_lapsed_by_now_are_purged_whatever_their_state,
        r4390001_shares_of_a_match_with_no_log_left_are_purged,
    );
}

/// SPEC S6 (migration 0039): co-op rooms, co-op matches and their log (`duos/store.rs`).
mod duos {
    use super::*;
    use jackioh_engine::config::DUOS_HUMAN_TEAM;
    use jackioh_server::duos::store::{DuosActionRow, DuosChoice, DuosMatch, DuosRoom, DuosRoomClaimOutcome};

    fn claimed(outcome: DuosRoomClaimOutcome) -> DuosRoom {
        match outcome {
            DuosRoomClaimOutcome::Claimed(room) => *room,
            outcome => panic!("the room was not claimed: {outcome:?}"),
        }
    }

    fn room(code: &str, host: &str, at: i64, expires_at: i64) -> DuosRoom {
        from(json!({
            "code": code,
            "host": host,
            "guest": null,
            "difficulty": "medium",
            "hostChoice": { "kind": "random", "leanNewest": true },
            "guestChoice": null,
            "matchId": null,
            "createdAt": at,
            "expiresAt": expires_at,
        }))
    }

    fn duos_match(a1: &str, a2: &str, at: i64) -> DuosMatch {
        from(json!({
            "id": id(),
            "seed": "seed-duos",
            "a1": a1,
            "a2": a2,
            "difficulty": "hard",
            "options": {
                "decks": { "a1": ["core-001"], "a2": ["core-002"], "b1": ["core-003"], "b2": ["core-004"] },
                "dealt": ["a2"],
                "teams": { "a": j(&DUOS_HUMAN_TEAM), "b": j(&DUOS_HUMAN_TEAM) },
                "handicaps": { "a1": null, "a2": null, "b1": null, "b2": null },
            },
            "createdAt": at,
            "endedAt": null,
            "result": null,
        }))
    }

    fn logged(match_id: &str, seq: i64, nonce: &str, at: i64) -> DuosActionRow {
        from(json!({
            "matchId": match_id,
            "seq": seq,
            "nonce": nonce,
            "action": { "seat": "a1", "nonce": nonce, "body": { "kind": "concede" } },
            "at": at,
        }))
    }

    /// #4169.
    fn checkpoint(match_id: &str, seq: i64, nonce: &str, body: &str, at: i64) -> MatchCheckpointRow {
        from(json!({
            "matchId": match_id,
            "seq": seq,
            "nonce": nonce,
            "catalogVersion": "v-duos-checkpoint",
            "rules": "fedcba9876543210",
            "checkpointVersion": 1,
            "body": body,
            "bodyHash": format!("hash-of-{body}"),
            "at": at,
        }))
    }

    /// Without its `at` (a `timestamptz` in Postgres).
    fn stored(row: Option<MatchCheckpointRow>) -> Option<Value> {
        row.map(|row| {
            let mut value = j(&row);
            assert!(value["at"].is_number(), "{value}");
            if let Value::Object(map) = &mut value {
                map.remove("at");
            }
            value
        })
    }

    async fn logged_match(harness: &StoreHarness, row: &DuosMatch, rows: i64) {
        q!(harness, duos_matches_create(row));
        for seq in 1..=rows {
            q!(harness, duos_actions_append(&logged(&row.id, seq, &format!("n-{seq}"), harness.now())));
        }
    }

    async fn s6_a_coop_checkpoint_round_trips_and_only_a_later_seq_replaces_it(harness: &StoreHarness) {
        let [a1, a2] = active_profiles(harness).await;
        let now = harness.now();
        let row = duos_match(&a1.id, &a2.id, now);
        logged_match(harness, &row, 3).await;
        let second = checkpoint(&row.id, 2, "n-2", "{\"at\":2}", now);
        assert!(q!(harness, duos_matches_put_checkpoint(&second)));
        assert_eq!(stored(q!(harness, duos_matches_checkpoint(&row.id))), stored(Some(second.clone())));

        let earlier = checkpoint(&row.id, 1, "n-1", "{\"at\":1}", now);
        assert!(!q!(harness, duos_matches_put_checkpoint(&earlier)));
        let same = checkpoint(&row.id, 2, "n-2", "{\"at\":\"again\"}", now);
        assert!(!q!(harness, duos_matches_put_checkpoint(&same)));
        assert_eq!(stored(q!(harness, duos_matches_checkpoint(&row.id))), stored(Some(second.clone())));

        let third = checkpoint(&row.id, 3, "n-3", "{\"at\":3}", now);
        assert!(q!(harness, duos_matches_put_checkpoint(&third)));
        assert_eq!(stored(q!(harness, duos_matches_checkpoint(&row.id))), stored(Some(third)));
    }

    /// #4169: nor for a match ended or absent.
    async fn s6_a_coop_checkpoint_is_stored_only_for_a_logged_row_of_a_live_match(harness: &StoreHarness) {
        let [a1, a2] = active_profiles(harness).await;
        let now = harness.now();
        let row = duos_match(&a1.id, &a2.id, now);
        logged_match(harness, &row, 1).await;
        for refused in [
            checkpoint(&row.id, 1, "other", "{}", now),
            checkpoint(&row.id, 2, "n-2", "{}", now),
            checkpoint(&id(), 1, "n-1", "{}", now),
            checkpoint("not-a-uuid", 1, "n-1", "{}", now),
        ] {
            assert!(!q!(harness, duos_matches_put_checkpoint(&refused)), "{refused:?}");
        }
        assert!(q!(harness, duos_matches_checkpoint(&row.id)).is_none());
        assert!(q!(harness, duos_matches_checkpoint(&id())).is_none());
        assert!(q!(harness, duos_matches_checkpoint("not-a-uuid")).is_none());

        let result = json!({ "outcome": "draw", "winner": null, "reason": "turnCap" });
        assert!(q!(harness, duos_matches_finish(&row.id, &result, now + 1_000)));
        let ended = checkpoint(&row.id, 1, "n-1", "{}", now);
        assert!(!q!(harness, duos_matches_put_checkpoint(&ended)));
        assert!(q!(harness, duos_matches_checkpoint(&row.id)).is_none());
    }

    /// #4169: no later write puts it back, and every other match keeps its own.
    async fn s6_finishing_a_coop_or_two_v_two_match_drops_its_checkpoint_and_no_other(
        harness: &StoreHarness,
    ) {
        let [a1, a2, b1, b2] = active_profiles(harness).await;
        let now = harness.now();
        let coop = duos_match(&a1.id, &a2.id, now);
        let made = duos_match(&a1.id, &a2.id, now);
        let two_v_two: DuosMatch = from(spread(
            j(&made),
            json!({ "b1": b1.id, "b2": b2.id, "difficulty": "easy", "options": spread(j(&made.options), json!({ "teamB": "people" })) }),
        ));
        assert_eq!(two_v_two.team_b(), jackioh_shared::host::DuosTeamB::People);
        let other = duos_match(&a1.id, &a2.id, now);
        for row in [&coop, &two_v_two, &other] {
            logged_match(harness, row, 2).await;
            assert!(q!(harness, duos_matches_put_checkpoint(&checkpoint(&row.id, 2, "n-2", "{}", now))));
        }

        let result = json!({ "outcome": "win", "winner": "a", "reason": "concede" });
        for (ended, kept) in [(&coop, vec![&two_v_two, &other]), (&two_v_two, vec![&other])] {
            assert!(q!(harness, duos_matches_finish(&ended.id, &result, now + 1_000)));
            assert!(q!(harness, duos_matches_checkpoint(&ended.id)).is_none());
            assert!(
                !q!(harness, duos_matches_put_checkpoint(&checkpoint(&ended.id, 2, "n-2", "{}", now))),
                "an ended match takes no checkpoint"
            );
            for row in kept {
                assert_eq!(
                    stored(q!(harness, duos_matches_checkpoint(&row.id))),
                    stored(Some(checkpoint(&row.id, 2, "n-2", "{}", now)))
                );
            }
        }
        let ended = must(q!(harness, duos_matches_get(&two_v_two.id)), "the 2v2");
        assert_eq!((ended.b1.as_str(), ended.b2.as_str()), (b1.id.as_str(), b2.id.as_str()));
    }

    /// B33, B34: held once; single-shot, never the host's, never past expiry; only the host deletes an
    /// unjoined room; the reaper keeps a joined one longer.
    async fn s6_rooms_are_claimed_once_and_reaped(harness: &StoreHarness) {
        let [host, guest, third] = active_profiles(harness).await;
        let now = harness.now();
        let made = room("DUOSAB", &host.id, now, now + 600_000);
        assert!(q!(harness, duos_rooms_create(&made)));
        assert!(!q!(harness, duos_rooms_create(&room("DUOSAB", &guest.id, now, now + 600_000))));
        assert_eq!(q!(harness, duos_rooms_get("DUOSAB")), Some(made.clone()));
        assert_eq!(q!(harness, duos_rooms_get("ZZZZZZ")), None);

        let choice = DuosChoice::Random { lean: None };
        let match_id = id();
        assert_eq!(
            q!(harness, duos_rooms_claim("DUOSAB", &host.id, &choice, &id(), now)),
            DuosRoomClaimOutcome::Unavailable
        );
        let claimed = claimed(q!(harness, duos_rooms_claim("DUOSAB", &guest.id, &choice, &match_id, now)));
        assert_eq!(claimed.guest.as_deref(), Some(guest.id.as_str()));
        assert_eq!(claimed.guest_choice, Some(choice.clone()));
        assert_eq!(claimed.match_id.as_deref(), Some(match_id.as_str()));
        assert_eq!(q!(harness, duos_rooms_get("DUOSAB")), Some(claimed.clone()));
        assert_eq!(
            q!(harness, duos_rooms_claim("DUOSAB", &third.id, &choice, &id(), now)),
            DuosRoomClaimOutcome::Unavailable
        );
        assert!(!q!(harness, duos_rooms_delete("DUOSAB", &host.id)), "a joined room stays");

        let lapsed = room("DUOSCD", &host.id, now - 700_000, now - 100_000);
        assert!(q!(harness, duos_rooms_create(&lapsed)));
        assert_eq!(
            q!(harness, duos_rooms_claim("DUOSCD", &guest.id, &choice, &id(), now)),
            DuosRoomClaimOutcome::Unavailable
        );
        let open = room("DUOSEF", &host.id, now, now + 600_000);
        assert!(q!(harness, duos_rooms_create(&open)));
        assert!(!q!(harness, duos_rooms_delete("DUOSEF", &guest.id)), "not the host");
        assert!(!q!(harness, duos_rooms_delete("DUOSEF", "not-a-uuid")));
        assert!(q!(harness, duos_rooms_delete("DUOSEF", &host.id)));
        assert!(q!(harness, duos_rooms_get("DUOSEF")).is_none());

        assert_eq!(q!(harness, duos_rooms_reap(now, now)), 1);
        assert!(q!(harness, duos_rooms_get("DUOSAB")).is_some());
        assert_eq!(q!(harness, duos_rooms_reap(now + 600_000, now + 600_000)), 1);
        assert!(q!(harness, duos_rooms_get("DUOSAB")).is_none());
    }

    /// B40, B42: live until its result is written; gapless by seq, deduped by nonce.
    async fn s6_matches_finish_once_and_the_log_is_append_only(harness: &StoreHarness) {
        let [a1, a2, other] = active_profiles(harness).await;
        let now = harness.now();
        let row = duos_match(&a1.id, &a2.id, now - 1_000);
        q!(harness, duos_matches_create(&row));
        assert!(call!(harness, duos_matches_create(&row)).is_err(), "an id written twice");
        assert_eq!(q!(harness, duos_matches_get(&row.id)), Some(row.clone()));
        assert_eq!(q!(harness, duos_matches_get("not-a-uuid")), None);
        assert_eq!(q!(harness, duos_matches_live_for(&a1.id)), Some(row.id.clone()));
        assert_eq!(q!(harness, duos_matches_live_for(&a2.id)), Some(row.id.clone()));
        assert_eq!(q!(harness, duos_matches_live_for(&other.id)), None);
        // #6128: `me_reads` reads the live co-op match as `duos_matches_live_for` does.
        assert_eq!(q!(harness, me_reads(&a2.id)).duos_match_id, Some(row.id.clone()));
        assert_eq!(q!(harness, me_reads(&other.id)).duos_match_id, None);
        assert_eq!(q!(harness, duos_matches_live()), vec![row.id.clone()]);
        assert_eq!(q!(harness, duos_matches_live_full()), vec![row.clone()]);

        let first = logged(&row.id, 1, "n-1", now);
        q!(harness, duos_actions_append(&first));
        q!(harness, duos_actions_append(&first));
        assert!(matches!(
            call!(harness, duos_actions_append(&logged(&row.id, 1, "n-2", now))),
            Err(StoreError::SeqClash(_))
        ));
        assert!(matches!(
            call!(harness, duos_actions_append(&logged(&row.id, 2, "n-1", now))),
            Err(StoreError::SeqClash(_))
        ));
        let second = logged(&row.id, 2, "n-2", now + 1);
        q!(harness, duos_actions_append(&second));
        assert!(call!(harness, duos_actions_append(&logged(&id(), 1, "n-1", now))).is_err());
        assert_eq!(q!(harness, duos_actions(&row.id)), vec![first.clone(), second.clone()]);

        let result = json!({ "outcome": "win", "winner": "a", "reason": "poolEmptied" });
        assert!(q!(harness, duos_matches_finish(&row.id, &result, now + 5_000)));
        assert!(!q!(harness, duos_matches_finish(&row.id, &json!({ "outcome": "draw" }), now + 6_000)));
        let ended = must(q!(harness, duos_matches_get(&row.id)), "the match");
        assert_eq!((ended.ended_at, ended.result), (Some(now + 5_000), Some(result)));
        assert_eq!(q!(harness, duos_matches_live_for(&a1.id)), None);
        assert_eq!(q!(harness, me_reads(&a1.id)).duos_match_id, None);
        assert!(q!(harness, duos_matches_live()).is_empty());
        assert!(q!(harness, duos_matches_live_full()).is_empty());

        // #6602: the full rows come in `duos_matches_live`'s order (oldest first), the ended one left out.
        let newer = duos_match(&a1.id, &other.id, now + 20_000);
        let older = duos_match(&a2.id, &other.id, now + 10_000);
        q!(harness, duos_matches_create(&newer));
        q!(harness, duos_matches_create(&older));
        assert_eq!(q!(harness, duos_matches_live_full()), vec![older.clone(), newer.clone()]);
        assert_eq!(q!(harness, duos_matches_live()), vec![older.id.clone(), newer.id.clone()]);
    }

    /// 0039's cascade takes the rooms; 0051 empties the seat, result and log kept, read as the empty
    /// id in both stores (R1497000).
    async fn r1497000_a_deleted_profile_takes_its_rooms_and_empties_its_seat_on_a_finished_match(
        harness: &StoreHarness,
    ) {
        let [a1, a2] = active_profiles(harness).await;
        let now = harness.now();
        assert!(q!(harness, duos_rooms_create(&room("DUOSGH", &a2.id, now, now + 600_000))));
        assert!(q!(harness, duos_rooms_create(&room("DUOSJK", &a1.id, now, now + 600_000))));
        let row = duos_match(&a1.id, &a2.id, now);
        q!(harness, duos_matches_create(&row));
        q!(harness, duos_actions_append(&logged(&row.id, 1, "n-1", now)));
        let result = json!({ "outcome": "win", "winner": "a", "reason": "poolEmptied" });
        assert!(q!(harness, duos_matches_finish(&row.id, &result, now + 1_000)));

        assert!(q!(harness, profiles_remove(&a2.id)));
        assert!(q!(harness, duos_rooms_get("DUOSGH")).is_none());
        assert!(q!(harness, duos_rooms_get("DUOSJK")).is_some());
        let kept = must(q!(harness, duos_matches_get(&row.id)), "the finished match stays");
        assert_eq!((kept.a1.as_str(), kept.a2.as_str()), (a1.id.as_str(), ""));
        assert_eq!((kept.ended_at, kept.result), (Some(now + 1_000), Some(result)));
        assert_eq!(q!(harness, duos_actions(&row.id)).len(), 1);
        assert!(q!(harness, profiles_get_by_id(&a1.id)).is_some());

        assert!(q!(harness, profiles_remove(&a1.id)));
        let emptied = must(q!(harness, duos_matches_get(&row.id)), "the match outlives both people");
        assert_eq!((emptied.a1.as_str(), emptied.a2.as_str()), ("", ""));
    }

    /// 0051's check and the fake's refusal; once ended the delete goes through (R1497000).
    async fn r1497000_a_profile_seated_in_a_live_co_op_match_is_not_deleted(harness: &StoreHarness) {
        let [a1, a2] = active_profiles(harness).await;
        let now = harness.now();
        let row = duos_match(&a1.id, &a2.id, now);
        q!(harness, duos_matches_create(&row));
        q!(harness, duos_actions_append(&logged(&row.id, 1, "n-1", now)));

        for seated in [&a1, &a2] {
            assert!(call!(harness, profiles_remove(&seated.id)).is_err(), "a seat of a live co-op match");
            assert!(q!(harness, profiles_get_by_id(&seated.id)).is_some());
        }
        assert_eq!(q!(harness, duos_matches_get(&row.id)), Some(row.clone()));
        assert_eq!(q!(harness, duos_actions(&row.id)).len(), 1);
        assert_eq!(q!(harness, duos_matches_live_for(&a2.id)), Some(row.id.clone()));

        let result = json!({ "outcome": "draw", "winner": null, "reason": "turnCap" });
        assert!(q!(harness, duos_matches_finish(&row.id, &result, now + 1_000)));
        assert!(q!(harness, profiles_remove(&a2.id)));
        let ended = must(q!(harness, duos_matches_get(&row.id)), "the match");
        assert_eq!((ended.a1.as_str(), ended.a2.as_str()), (a1.id.as_str(), ""));
    }

    /// R3731003, migration 0091: each found live by their own seat; the seat empties once ended
    /// (R1497000).
    async fn r3731003_a_two_v_two_match_keeps_team_bs_people(harness: &StoreHarness) {
        let [a1, a2, b1, b2] = active_profiles(harness).await;
        let now = harness.now();
        let made = duos_match(&a1.id, &a2.id, now);
        let row: DuosMatch = from(spread(
            j(&made),
            json!({ "b1": b1.id, "b2": b2.id, "difficulty": "easy", "options": spread(j(&made.options), json!({ "teamB": "people" })) }),
        ));
        assert_eq!(row.team_b(), jackioh_shared::host::DuosTeamB::People);
        q!(harness, duos_matches_create(&row));
        assert_eq!(q!(harness, duos_matches_get(&row.id)), Some(row.clone()));
        for seated in [&b1, &b2] {
            assert_eq!(q!(harness, duos_matches_live_for(&seated.id)), Some(row.id.clone()));
            assert!(call!(harness, profiles_remove(&seated.id)).is_err(), "team B's seat of a live 2v2");
        }
        assert_eq!(q!(harness, duos_matches_get(&row.id)), Some(row.clone()));

        let result = json!({ "outcome": "win", "winner": "a", "reason": "concede" });
        assert!(q!(harness, duos_matches_finish(&row.id, &result, now + 1_000)));
        assert_eq!(q!(harness, duos_matches_live_for(&b1.id)), None);
        assert!(q!(harness, profiles_remove(&b1.id)));
        let ended = must(q!(harness, duos_matches_get(&row.id)), "the match");
        assert_eq!((ended.b1.as_str(), ended.b2.as_str()), ("", b2.id.as_str()));
        assert_eq!(ended.team_b(), jackioh_shared::host::DuosTeamB::People);
    }

    /// §13.9: as a 1v1's; a later or live one keeps its log; the row stays.
    async fn s6_the_purge_takes_the_logs_of_matches_that_ended_before_the_cutoff(harness: &StoreHarness) {
        let [a1, a2] = active_profiles(harness).await;
        let now = harness.now();
        let result = json!({ "outcome": "draw", "winner": null, "reason": "turnCap" });
        let old = duos_match(&a1.id, &a2.id, now - 30_000);
        let recent = duos_match(&a1.id, &a2.id, now - 20_000);
        let live = duos_match(&a1.id, &a2.id, now - 10_000);
        for row in [&old, &recent, &live] {
            q!(harness, duos_matches_create(row));
            q!(harness, duos_actions_append(&logged(&row.id, 1, "n-1", now - 9_000)));
            q!(harness, duos_actions_append(&logged(&row.id, 2, "n-2", now - 8_000)));
        }
        assert!(q!(harness, duos_matches_finish(&old.id, &result, now - 5_000)));
        assert!(q!(harness, duos_matches_finish(&recent.id, &result, now - 1_000)));

        assert_eq!(q!(harness, duos_actions_purge(now - 2_000)), 2);

        assert!(q!(harness, duos_actions(&old.id)).is_empty());
        assert_eq!(q!(harness, duos_actions(&recent.id)).len(), 2);
        assert_eq!(q!(harness, duos_actions(&live.id)).len(), 2);
        let kept = must(q!(harness, duos_matches_get(&old.id)), "the match row stays");
        assert_eq!(kept.result, Some(result));
    }

    /// R890000, R1047002: a claimed or lapsed room is not, and a malformed id holds none.
    async fn r1047002_open_co_op_rooms_are_counted_by_host(harness: &StoreHarness) {
        let [host, guest] = active_profiles(harness).await;
        let now = harness.now();
        assert_eq!(q!(harness, duos_rooms_count_open_by_host(&host.id, now)), 0);

        for (code, owner, made, expires) in [
            ("DUOSLM", &host.id, now, now + 600_000),
            ("DUOSNP", &host.id, now, now + 600_000),
            ("DUOSQR", &host.id, now - 700_000, now - 100_000),
            ("DUOSTV", &guest.id, now, now + 600_000),
        ] {
            assert!(q!(harness, duos_rooms_create(&room(code, owner, made, expires))));
        }
        assert_eq!(q!(harness, duos_rooms_count_open_by_host(&host.id, now)), 2);

        let choice = DuosChoice::Random { lean: None };
        claimed(q!(harness, duos_rooms_claim("DUOSNP", &guest.id, &choice, &id(), now)));
        assert_eq!(q!(harness, duos_rooms_count_open_by_host(&host.id, now)), 1);
        assert_eq!(q!(harness, duos_rooms_count_open_by_host(&guest.id, now)), 1);
        assert_eq!(q!(harness, duos_rooms_count_open_by_host("not-a-uuid", now)), 0);
    }

    /// §13.9: a code is no key past a block; once lifted, the same claim goes through.
    async fn s6_a_block_either_way_defeats_the_claim(harness: &StoreHarness) {
        let [host, guest] = active_profiles(harness).await;
        let now = harness.now();
        let made = room("DUOSWX", &host.id, now, now + 600_000);
        assert!(q!(harness, duos_rooms_create(&made)));
        let choice = DuosChoice::Random { lean: None };
        for (blocker, blocked) in [(&host.id, &guest.id), (&guest.id, &host.id)] {
            q!(harness, blocks_add(blocker, blocked, now));
            assert_eq!(
                q!(harness, duos_rooms_claim("DUOSWX", &guest.id, &choice, &id(), now)),
                DuosRoomClaimOutcome::Blocked
            );
            assert_eq!(
                q!(harness, duos_rooms_get("DUOSWX")),
                Some(made.clone()),
                "a blocked claim writes nothing"
            );
            assert!(q!(harness, blocks_remove(blocker, blocked)));
        }
        let match_id = id();
        let claimed = claimed(q!(harness, duos_rooms_claim("DUOSWX", &guest.id, &choice, &match_id, now)));
        assert_eq!(claimed.guest.as_deref(), Some(guest.id.as_str()));
        assert_eq!(claimed.match_id.as_deref(), Some(match_id.as_str()));
    }

    both_stores!(
        s6_rooms_are_claimed_once_and_reaped,
        s6_a_block_either_way_defeats_the_claim,
        r1047002_open_co_op_rooms_are_counted_by_host,
        s6_matches_finish_once_and_the_log_is_append_only,
        r1497000_a_deleted_profile_takes_its_rooms_and_empties_its_seat_on_a_finished_match,
        r1497000_a_profile_seated_in_a_live_co_op_match_is_not_deleted,
        r3731003_a_two_v_two_match_keeps_team_bs_people,
        s6_the_purge_takes_the_logs_of_matches_that_ended_before_the_cutoff,
        s6_a_coop_checkpoint_round_trips_and_only_a_later_seq_replaces_it,
        s6_a_coop_checkpoint_is_stored_only_for_a_logged_row_of_a_live_match,
        s6_finishing_a_coop_or_two_v_two_match_drops_its_checkpoint_and_no_other,
    );
}

// Battlegrounds (SPEC §18; migrations 0132, 0133, 0137 and 0143; issues #9256, #9258, #9257 and #9962)

mod battlegrounds {
    use super::*;
    use jackioh_run::battlegrounds::BgPace;
    use jackioh_server::battlegrounds::lobby_store::{BgLobby, BgLobbySeat, BgLobbyWrite};
    use jackioh_server::battlegrounds::ranked_store::{BgBoardRow, BgBoardRule, BgRatingRow, BgTicketRow};
    use std::collections::BTreeMap;

    use jackioh_server::battlegrounds::store::{BgGameRow, BgSave, BgSeatRow, BgStanding};
    use jackioh_server::config::BG_LOBBY_TTL_MS;
    use jackioh_server::economy::store::{CosmeticGrant, EconomyReason};
    use jackioh_shared::loadout::CardPicks;

    fn person(id: &str) -> BgSeatRow {
        BgSeatRow { profile_id: Some(id.to_string()), ..BgSeatRow::default() }
    }

    fn game(people: &[&Profile], at: i64) -> BgGameRow {
        let mut seats: Vec<BgSeatRow> = people.iter().map(|who| person(&who.id)).collect();
        seats.push(BgSeatRow { bot: true, ..BgSeatRow::default() });
        BgGameRow {
            id: id(),
            version: 1,
            content_version: "00c0ffee".to_string(),
            state: Some(r#"{"seed":"a-secret-seed"}"#.to_string()),
            created_at: at,
            saved_at: at,
            ended_at: None,
            voided: false,
            ranked: false,
            seats,
        }
    }

    fn save(row: &BgGameRow, state: Option<&str>, at: i64) -> BgSave {
        BgSave {
            id: row.id.clone(),
            held: row.version,
            content_version: row.content_version.clone(),
            state: state.map(str::to_string),
            at,
            voided: false,
            seats: row.seats.clone(),
        }
    }

    async fn r9256002_a_game_is_saved_only_by_the_server_that_last_held_it(harness: &StoreHarness) {
        let [a, b] = active_profiles(harness).await;
        let now = harness.now();
        let mut row = game(&[&a, &b], now - 5_000);
        q!(harness, battlegrounds_create(&row));
        assert_eq!(q!(harness, battlegrounds_get(&row.id)), Some(row.clone()));
        assert_eq!(q!(harness, battlegrounds_get(&id())), None);
        assert!(q!(harness, battlegrounds_stale(now)).contains(&row.id));
        assert!(!q!(harness, battlegrounds_stale(now - 5_000)).contains(&row.id));

        assert!(q!(harness, battlegrounds_claim(&row.id, 1, now)));
        assert!(!q!(harness, battlegrounds_claim(&row.id, 1, now)), "one server takes it");
        assert!(!q!(harness, battlegrounds_save(&save(&row, Some("{}"), now))), "the old one writes nothing");
        (row.version, row.saved_at) = (2, now);
        assert_eq!(q!(harness, battlegrounds_get(&row.id)), Some(row.clone()));

        row.seats[0].hero = Some("a-hero".to_string());
        assert!(q!(harness, battlegrounds_save(&save(&row, Some("{}"), now + 1))));
        (row.version, row.saved_at, row.state) = (3, now + 1, Some("{}".to_string()));
        assert_eq!(q!(harness, battlegrounds_get(&row.id)), Some(row.clone()));

        for (seat, place) in row.seats.iter_mut().zip([2, 1, 3]) {
            (seat.place, seat.over) = (Some(place), true);
        }
        assert!(q!(harness, battlegrounds_save(&save(&row, None, now + 2))));
        (row.version, row.saved_at, row.state, row.ended_at) = (4, now + 2, None, Some(now + 2));
        assert_eq!(q!(harness, battlegrounds_get(&row.id)), Some(row.clone()));
        assert!(!q!(harness, battlegrounds_save(&save(&row, Some("{}"), now + 3))));
        assert!(!q!(harness, battlegrounds_claim(&row.id, 4, now + 3)));
        assert!(!q!(harness, battlegrounds_stale(now + 60_000)).contains(&row.id));
    }

    async fn r9962000_a_seats_loadout_outlives_every_save_and_goes_with_the_game(harness: &StoreHarness) {
        let [a, b] = active_profiles(harness).await;
        let now = harness.now();
        let mut row = game(&[&a, &b], now);
        let mut worn = Loadout::defaults();
        worn.seat.table = "table-felt".to_string();
        worn.cards = vec![CardPicks {
            card_id: "core-001".to_string(),
            border: Some("border-bone".to_string()),
            ..CardPicks::default()
        }];
        row.seats[0].loadout = Some(worn);
        q!(harness, battlegrounds_create(&row));
        assert_eq!(q!(harness, battlegrounds_get(&row.id)), Some(row.clone()));

        let mut written = save(&row, Some("{}"), now + 1);
        written.seats.iter_mut().for_each(|seat| seat.loadout = None);
        (written.seats[0].place, written.seats[0].over) = (Some(3), true);
        assert!(q!(harness, battlegrounds_save(&written)));
        let kept = must(q!(harness, battlegrounds_get(&row.id)), "the game");
        assert_eq!(kept.seats[0].loadout, row.seats[0].loadout);
        (written.held, written.state, written.at) = (2, None, now + 2);
        assert!(q!(harness, battlegrounds_save(&written)));
        let over = must(q!(harness, battlegrounds_get(&row.id)), "the game");
        assert!(over.seats.iter().all(|seat| seat.loadout.is_none()), "{over:?}");
    }

    async fn r9962000_a_lobbys_wardrobes_are_read_together_as_one_is(harness: &StoreHarness) {
        let people: [Profile; 3] = active_profiles(harness).await;
        let limits = PlayerSettingsLimits { max_groups: 8, max_bytes: 8_192 };
        for (who, card, cosmetic) in [(0, None, BOARD_COSMETIC), (1, Some("core-001"), FOIL_COSMETIC)] {
            let id = &people[who].id;
            let grant = CosmeticGrant {
                profile_id: id.clone(),
                card_id: card.map(str::to_string),
                cosmetic_id: cosmetic.to_string(),
                delta: 1,
                reason: EconomyReason::PackOpen,
                reference: None,
                dev: false,
                at: harness.now(),
            };
            assert!(q!(harness, economy_cosmetics_grant(&grant)));
            for card_id in ["core-001", "core-002"] {
                let foil = Some(FOIL_COSMETIC.to_string());
                let picks = CardPicks { card_id: card_id.to_string(), foil, ..CardPicks::default() };
                q!(harness, economy_card_picks_put(id, &picks, 1));
            }
            let input: PlayerSettingsMergeInput = serde_json::from_value(serde_json::json!({
                "profileId": id, "groups": { "cosmetics": { "at": 1, "values": { "table": cosmetic } } }, "at": 1,
            }))
            .expect("a PlayerSettingsMergeInput");
            q!(harness, player_settings_merge(&input, &limits));
        }
        let ids: Vec<String> = [&people[1].id, &people[2].id, &people[0].id].map(String::clone).to_vec();
        let read = q!(harness, economy_wardrobes_get(&ids, &["core-001".to_string()]));
        assert_eq!(read.len(), ids.len());
        for (id, wardrobe) in ids.iter().zip(&read) {
            assert_eq!(wardrobe.owned, q!(harness, economy_cosmetics_get(id)));
            assert_eq!(wardrobe.settings, q!(harness, player_settings_get(id)));
            let mut picks = q!(harness, economy_card_picks_get(id));
            picks.retain(|picks| picks.card_id == "core-001");
            assert_eq!(wardrobe.cards, picks, "the cards asked for");
        }
        assert_eq!((read[0].cards.len(), read[1].cards.len()), (1, 0));
    }

    async fn r9256005_a_person_has_one_live_seat_until_they_are_placed(harness: &StoreHarness) {
        let [a, b, other] = active_profiles(harness).await;
        let now = harness.now();
        let mut row = game(&[&a, &b], now);
        q!(harness, battlegrounds_create(&row));
        let ids = [a.id.clone(), b.id.clone(), other.id.clone()];
        assert_eq!(q!(harness, battlegrounds_live_for(&a.id)), Some(row.id.clone()));
        assert_eq!(q!(harness, battlegrounds_live_for(&other.id)), None);
        assert_eq!(q!(harness, me_reads(&a.id)).battlegrounds_game_id, Some(row.id.clone()));
        let mut playing = vec![a.id.clone(), b.id.clone()];
        playing.sort();
        assert_eq!(q!(harness, battlegrounds_playing(&ids)), playing);
        assert!(call!(harness, battlegrounds_create(&game(&[&a], now))).is_err(), "a second live game");
        assert!(call!(harness, profiles_remove(&a.id)).is_err(), "an account in a live game stays");

        (row.seats[0].place, row.seats[0].over) = (Some(3), true);
        assert!(q!(harness, battlegrounds_save(&save(&row, Some("{}"), now))));
        assert_eq!(q!(harness, battlegrounds_live_for(&a.id)), None);
        assert_eq!(q!(harness, me_reads(&a.id)).battlegrounds_game_id, None);
        assert_eq!(q!(harness, battlegrounds_playing(&ids)), vec![b.id.clone()]);
        let seats = q!(harness, battlegrounds_live_seats());
        let here: Vec<_> = seats.into_iter().filter(|(_, game)| *game == row.id).collect();
        assert_eq!(here, vec![(b.id.clone(), row.id.clone())]);
        let next = game(&[&a], now);
        q!(harness, battlegrounds_create(&next));
        assert_eq!(q!(harness, battlegrounds_live_for(&a.id)), Some(next.id.clone()));

        let mut end = save(&next, None, now);
        end.voided = true;
        end.seats.iter_mut().for_each(|seat| seat.over = true);
        assert!(q!(harness, battlegrounds_save(&end)));
        assert!(q!(harness, profiles_remove(&a.id)));
        let kept = must(q!(harness, battlegrounds_get(&row.id)), "the game");
        assert_eq!((kept.seats[0].profile_id.clone(), kept.seats[0].place), (None, Some(3)));
        let called_off = must(q!(harness, battlegrounds_get(&next.id)), "the voided game");
        assert!(called_off.voided && called_off.seats[0].place.is_none(), "{called_off:?}");
    }

    fn seated(who: &Profile, joined: i64) -> Option<BgLobbySeat> {
        Some(BgLobbySeat::Person { profile_id: who.id.clone(), ready: false, joined })
    }

    fn lobby(host: &Profile, now: i64) -> BgLobby {
        BgLobby {
            code: id()[..8].to_string(),
            seats: vec![seated(host, 0), None, Some(BgLobbySeat::Bot(5))],
            pace: BgPace::Slow,
            rev: 0,
            created_at: now,
            expires_at: now + 60_000,
            game_id: None,
        }
    }

    async fn r9258000_a_lobby_is_written_over_the_revision_read_and_one_a_person(harness: &StoreHarness) {
        let [a, b, c] = active_profiles(harness).await;
        let now = harness.now();
        let first = lobby(&a, now);
        assert_eq!(q!(harness, bg_lobbies_create(&first)), BgLobbyWrite::Done);
        assert_eq!(q!(harness, bg_lobbies_get(&first.code)), Some(first.clone()));
        assert_eq!(q!(harness, bg_lobbies_get("no-such")), None);
        let taken = BgLobby { code: first.code.clone(), ..lobby(&b, now) };
        assert_eq!(q!(harness, bg_lobbies_create(&taken)), BgLobbyWrite::Changed);

        let mut next = first.clone().stamped(now + 5);
        (next.seats, next.pace) = (vec![seated(&b, 1), seated(&a, 0)], BgPace::Fast);
        assert_eq!(q!(harness, bg_lobbies_write(&next)), BgLobbyWrite::Done);
        let read = must(q!(harness, bg_lobbies_get(&first.code)), "the lobby");
        assert_eq!((&read, read.expires_at), (&next, now + 5 + BG_LOBBY_TTL_MS));
        assert_eq!(q!(harness, bg_lobbies_write(&next)), BgLobbyWrite::Changed, "a second write of one read");
        next = next.stamped(now + 6);
        next.seats.swap(0, 1);
        assert_eq!(q!(harness, bg_lobbies_write(&next)), BgLobbyWrite::Done);

        let mut other = lobby(&c, now);
        assert_eq!(q!(harness, bg_lobbies_create(&other)), BgLobbyWrite::Done);
        let both = BgLobby { seats: vec![seated(&c, 0), seated(&b, 1)], ..other.clone() }.stamped(now);
        let refused = call!(harness, t => async {
            let outcome = t.bg_lobbies_write(&both).await?;
            Err::<(), StoreError>(format!("{outcome:?}").into())
        });
        assert_eq!(refused.expect_err("undone").to_string(), "InLobby");
        assert_eq!(q!(harness, bg_lobbies_get(&other.code)), Some(other.clone()));
        let ids = [a.id.clone(), b.id.clone()];
        assert_eq!(q!(harness, bg_lobbies_of(&ids)), vec![next.clone()]);
        assert_eq!(q!(harness, bg_lobbies_lock_of(&c.id)), Some(other.clone()));

        // An account goes and takes its seat; the lobby goes with its time out, or by hand.
        assert!(q!(harness, profiles_remove(&b.id)));
        next.free(&b.id);
        assert_eq!(q!(harness, bg_lobbies_get(&next.code)), Some(next.clone()));
        assert!(!q!(harness, bg_lobbies_delete(&next.code, next.rev - 1)));
        assert!(q!(harness, bg_lobbies_delete(&next.code, next.rev)));
        assert_eq!(q!(harness, bg_lobbies_get(&next.code)), None);
        q!(harness, bg_lobbies_reap(other.expires_at - 1));
        assert_eq!(q!(harness, bg_lobbies_get(&other.code)), Some(other.clone()));
        assert!(q!(harness, bg_lobbies_reap(other.expires_at)) >= 1);
        other.code = id();
        assert_eq!(
            q!(harness, bg_lobbies_create(&other)),
            BgLobbyWrite::Done,
            "the reaped one frees its person"
        );
        assert!(q!(harness, bg_lobbies_delete(&other.code, 0)));
    }

    async fn r9258000_a_lobby_is_read_with_its_peoples_names(harness: &StoreHarness) {
        let [a, b] = active_profiles(harness).await;
        let now = harness.now();
        r1434_usernames::claim(harness, &a.id, "Max", now).await;
        assert_eq!(r1434_usernames::claim(harness, &b.id, "Max", now).await, Some(1));
        let mut held = lobby(&a, now);
        held.seats[1] = seated(&b, 1);
        assert_eq!(q!(harness, bg_lobbies_create(&held)), BgLobbyWrite::Done);
        let names = |pairs: &[(&Profile, &str)]| -> BTreeMap<String, String> {
            pairs.iter().map(|(who, name)| (who.id.clone(), name.to_string())).collect()
        };
        let both = names(&[(&a, "Max"), (&b, "Max#1")]);
        assert_eq!(q!(harness, bg_lobbies_get_named(&held.code)), Some((held.clone(), both)));
        assert_eq!(q!(harness, bg_lobbies_get_named("no-such")), None);

        assert!(q!(harness, profiles_remove(&b.id)));
        held.free(&b.id);
        let left = names(&[(&a, "Max")]);
        assert_eq!(q!(harness, bg_lobbies_get_named(&held.code)), Some((held.clone(), left)));
        assert!(q!(harness, bg_lobbies_delete(&held.code, held.rev)));
    }

    async fn r9258003_r9258005_the_end_of_its_game_opens_a_lobby_again(harness: &StoreHarness) {
        let [a, b] = active_profiles(harness).await;
        let now = harness.now();
        let running = q!(harness, battlegrounds_live_count());
        for (ready, voided) in [(true, false), (false, true)] {
            let row = game(&[&a, &b], now);
            q!(harness, battlegrounds_create(&row));
            assert_eq!(q!(harness, battlegrounds_live_count()), running + 1, "R9258005");
            let mut held = lobby(&a, now);
            assert_eq!(q!(harness, bg_lobbies_create(&held)), BgLobbyWrite::Done);
            held = held.stamped(now);
            held.game_id = Some(row.id.clone());
            held.seats[1] = Some(BgLobbySeat::Person { profile_id: b.id.clone(), ready, joined: 1 });
            assert_eq!(q!(harness, bg_lobbies_write(&held)), BgLobbyWrite::Done);
            q!(harness, bg_lobbies_reap(held.expires_at + 1));
            assert_eq!(q!(harness, bg_lobbies_get(&held.code)), Some(held.clone()), "it has no time out now");

            assert!(q!(harness, battlegrounds_save(&save(&row, Some("{}"), now + 1))));
            assert_eq!(q!(harness, bg_lobbies_get(&held.code)), Some(held.clone()));
            let mut end = save(&row, None, now + 2);
            (end.held, end.voided) = (2, voided);
            end.seats.iter_mut().for_each(|seat| seat.over = true);
            assert!(q!(harness, battlegrounds_save(&end)));
            let mut open = held.clone().stamped(now + 2);
            open.game_id = None;
            open.unready_all();
            assert_eq!(q!(harness, bg_lobbies_get(&held.code)), Some(open.clone()), "voided: {voided}");
            assert_eq!(q!(harness, battlegrounds_live_count()), running);
            assert!(q!(harness, bg_lobbies_delete(&held.code, open.rev)));
        }
    }

    async fn r9257000_a_ticket_is_one_an_account_and_is_taken_once(harness: &StoreHarness) {
        let [a, b] = active_profiles(harness).await;
        let now = harness.now();
        let ticket = |who: &Profile, at: i64| BgTicketRow {
            id: id(),
            profile_id: who.id.clone(),
            rating: 1_012.5,
            enqueued_at: at,
            // R10421000: which queue it waits in comes back.
            ranked: who.id == a.id,
        };
        let (first, second) = (ticket(&a, now), ticket(&b, now - 5));
        assert!(q!(harness, battlegrounds_ticket_insert(&first)));
        assert!(q!(harness, battlegrounds_ticket_insert(&second)));
        assert!(!q!(harness, battlegrounds_ticket_insert(&ticket(&a, now))), "one an account");
        assert_eq!(q!(harness, battlegrounds_ticket_of(&a.id)), Some(first.clone()));
        assert!(q!(harness, me_reads(&a.id)).battlegrounds_queued);
        let mine: Vec<_> = q!(harness, battlegrounds_tickets())
            .into_iter()
            .filter(|row| [&a.id, &b.id].contains(&&row.profile_id))
            .collect();
        assert_eq!(mine, vec![second.clone(), first.clone()], "the oldest first");
        let both = [first.id.clone(), second.id.clone()];
        assert_eq!(q!(harness, battlegrounds_tickets_take(&both[..1])), 1);
        assert_eq!(q!(harness, battlegrounds_tickets_take(&both)), 1, "the first is gone");
        assert!(!q!(harness, me_reads(&a.id)).battlegrounds_queued);
        assert!(q!(harness, battlegrounds_ticket_insert(&first)));
        assert_eq!(q!(harness, battlegrounds_tickets_drop(&[a.id.clone(), b.id.clone()])), 1);
        assert!(q!(harness, battlegrounds_ticket_insert(&first)));
        assert!(q!(harness, profiles_remove(&a.id)));
        assert_eq!(q!(harness, battlegrounds_ticket_of(&a.id)), None, "it goes with the account");
    }

    async fn r9257000_tickets_any_answers_whether_a_ticket_waits(harness: &StoreHarness) {
        let [a, b] = active_profiles(harness).await;
        let now = harness.now();
        assert!(!q!(harness, battlegrounds_tickets_any()), "nobody waits");
        let ticket = BgTicketRow {
            id: id(),
            profile_id: a.id.clone(),
            rating: 1_012.5,
            enqueued_at: now,
            ranked: true,
        };
        assert!(q!(harness, battlegrounds_ticket_insert(&ticket)));
        assert!(q!(harness, battlegrounds_tickets_any()), "one waits");
        assert_eq!(q!(harness, battlegrounds_tickets_take(std::slice::from_ref(&ticket.id))), 1);
        assert!(!q!(harness, battlegrounds_tickets_any()), "taken");
        assert!(q!(harness, battlegrounds_ticket_insert(&ticket)));
        assert!(q!(harness, battlegrounds_tickets_any()), "back again");
        assert_eq!(q!(harness, battlegrounds_tickets_drop(&[a.id.clone(), b.id.clone()])), 1);
        assert!(!q!(harness, battlegrounds_tickets_any()), "dropped");
    }

    async fn r9939001_a_game_is_closed_to_who_sits_in_it_and_to_who_is_blocked_with_anyone_in_it(
        harness: &StoreHarness,
    ) {
        let [a, b, bot, out, fan] = active_profiles(harness).await;
        let now = harness.now();
        let mut row = game(&[&a, &b, &out], now);
        let last = row.seats.len() - 1;
        row.seats[last].bot_profile_id = Some(bot.id.clone());
        q!(harness, battlegrounds_create(&row));
        (row.seats[2].place, row.seats[2].over) = (Some(8), true);
        assert!(q!(harness, battlegrounds_save(&save(&row, Some("{}"), now))));

        let asked = [a.id.clone(), bot.id.clone(), out.id.clone(), fan.id.clone(), "no-id".to_string()];
        let read = |closed: bool| {
            let standing = BgStanding { game_id: row.id.clone(), closed };
            BTreeMap::from([(a.id.clone(), standing.clone()), (bot.id.clone(), standing)])
        };
        assert_eq!(q!(harness, battlegrounds_watchable(&fan.id, &asked)), read(false), "who still plays");
        assert_eq!(q!(harness, battlegrounds_watchable(&b.id, &asked)), read(true), "a seat of its own");
        assert_eq!(q!(harness, battlegrounds_watchable(&out.id, &asked)), read(true), "placed or not");
        for (blocker, blocked) in [(&fan, &b), (&b, &fan), (&fan, &bot), (&out, &fan)] {
            q!(harness, blocks_add(&blocker.id, &blocked.id, now));
            assert_eq!(q!(harness, battlegrounds_watchable(&fan.id, &asked)), read(true), "a block");
            assert!(q!(harness, blocks_remove(&blocker.id, &blocked.id)));
        }
        assert_eq!(q!(harness, battlegrounds_watchable(&fan.id, &asked)), read(false));
        assert!(q!(harness, battlegrounds_watchable(&fan.id, &[])).is_empty());
    }

    /// The watch hello's answer as its two reads gave it before #10709: the game with its seats, then the blocks.
    async fn two_reads(harness: &StoreHarness, viewer: &str, friend: &str, game_id: &str) -> bool {
        let Some(row) = q!(harness, battlegrounds_get(game_id)) else {
            return false;
        };
        let owners: Vec<String> =
            row.seats.iter().filter_map(|seat| seat.owner().map(str::to_string)).collect();
        let dealt = |id: &str| owners.iter().any(|owner| owner == id);
        row.ended_at.is_none()
            && dealt(friend)
            && !dealt(viewer)
            && q!(harness, blocks_with(viewer, &owners)).is_empty()
    }

    async fn watch_answers(harness: &StoreHarness, asked: [&str; 3], expected: bool, case: &str) {
        let [viewer, friend, game_id] = asked;
        let one = q!(harness, battlegrounds_may_watch(viewer, friend, game_id));
        assert_eq!(one, two_reads(harness, viewer, friend, game_id).await, "agreement: {case}");
        assert_eq!(one, expected, "{case}");
    }

    async fn r9939001_a_watch_hellos_one_read_agrees_with_the_two_it_replaced(harness: &StoreHarness) {
        let [a, b, bot, out, fan, gone] = active_profiles(harness).await;
        let now = harness.now();
        let mut row = game(&[&a, &b, &out, &gone], now);
        let last = row.seats.len() - 1;
        row.seats[last].bot_profile_id = Some(bot.id.clone());
        q!(harness, battlegrounds_create(&row));
        for seat in [2, 3] {
            (row.seats[seat].place, row.seats[seat].over) = (Some(8), true);
        }
        assert!(q!(harness, battlegrounds_save(&save(&row, Some("{}"), now))));
        // The seat of someone out keeps no owner once their account is gone.
        assert!(q!(harness, profiles_remove(&gone.id)));
        let game_id = row.id.as_str();

        for friend in [&a, &b, &bot, &out] {
            watch_answers(harness, [&fan.id, &friend.id, game_id], true, "a seat dealt").await;
        }
        let standing = q!(harness, battlegrounds_watchable(&fan.id, std::slice::from_ref(&a.id)));
        assert!(!standing[&a.id].closed, "presence says the same of who still plays");
        watch_answers(harness, [&b.id, &a.id, game_id], false, "the viewer is seated").await;
        watch_answers(harness, [&out.id, &a.id, game_id], false, "the viewer is seated and out").await;
        for other in [&a, &b, &out, &bot] {
            for (blocker, blocked) in [(&fan, other), (other, &fan)] {
                q!(harness, blocks_add(&blocker.id, &blocked.id, now));
                watch_answers(harness, [&fan.id, &a.id, game_id], false, "a block").await;
                let standing = q!(harness, battlegrounds_watchable(&fan.id, std::slice::from_ref(&a.id)));
                assert!(standing[&a.id].closed, "closed to presence too");
                assert!(q!(harness, blocks_remove(&blocker.id, &blocked.id)));
            }
        }
        watch_answers(harness, [&fan.id, &fan.id, game_id], false, "dealt no seat").await;
        watch_answers(harness, [&fan.id, &a.id, &id()], false, "no such game").await;
        watch_answers(harness, [&fan.id, &a.id, "no-id"], false, "a game id that is none").await;
        watch_answers(harness, [&fan.id, "no-id", game_id], false, "a friend id that is none").await;

        assert!(q!(
            harness,
            battlegrounds_save(&{
                let mut end = save(&row, None, now + 1);
                end.held = 2;
                end.seats.iter_mut().for_each(|seat| seat.over = true);
                end
            })
        ));
        watch_answers(harness, [&fan.id, &a.id, game_id], false, "the game ended").await;
    }

    async fn r9257000_a_ladder_bot_holds_its_live_seat_as_a_person_does(harness: &StoreHarness) {
        let [a, bot] = active_profiles(harness).await;
        let now = harness.now();
        let mut row = game(&[&a], now);
        row.ranked = true;
        row.seats[1].bot_profile_id = Some(bot.id.clone());
        q!(harness, battlegrounds_create(&row));
        assert_eq!(q!(harness, battlegrounds_get(&row.id)), Some(row.clone()));
        let mut both = vec![a.id.clone(), bot.id.clone()];
        both.sort();
        assert_eq!(q!(harness, battlegrounds_playing(&both)), both);
        let live = q!(harness, battlegrounds_live_seats());
        assert!(both.iter().all(|id| live.contains(&(id.clone(), row.id.clone()))));
        assert_eq!(q!(harness, battlegrounds_live_for(&bot.id)), None, "no player's game");
        let mut next = game(&[], now);
        next.seats[0].bot_profile_id = Some(bot.id.clone());
        assert!(call!(harness, battlegrounds_create(&next)).is_err(), "a second live seat");

        for (seat, place) in row.seats.iter_mut().zip([2, 1]) {
            (seat.place, seat.over) = (Some(place), true);
        }
        assert!(q!(harness, battlegrounds_save(&save(&row, None, now))));
        q!(harness, battlegrounds_seats_rated(&row.id, &[(1, 1000.0, 1012.25)]));
        let kept = must(q!(harness, battlegrounds_get(&row.id)), "the game");
        assert_eq!((kept.seats[0].rated, kept.seats[1].rated), (None, Some((1000.0, 1012.25))));
        assert_eq!(q!(harness, battlegrounds_playing(&both)), Vec::<String>::new());
        q!(harness, battlegrounds_create(&next));
    }

    async fn r9257001_ratings_are_locked_written_and_listed(harness: &StoreHarness) {
        let people: [Profile; 4] = active_profiles(harness).await;
        let mut ids: Vec<String> = people.iter().map(|who| who.id.clone()).collect();
        ids.sort();
        assert_eq!(q!(harness, battlegrounds_ratings_of(&ids)), Vec::new());
        let mut asked = ids.clone();
        asked.push(id());
        let mut rows = q!(harness, battlegrounds_ratings_lock(&asked));
        let fresh: Vec<BgRatingRow> = ids.iter().map(|id| BgRatingRow::start(id)).collect();
        assert_eq!(rows, fresh, "a row for each account there is, in order");
        // Far above any other test's: two tied to the last digit, one a hair below them, and one hand-set.
        let top = 90_000.0 + 1.0 / 3.0;
        for (row, rating) in rows.iter_mut().zip([top, top, top - 1e-9, top + 1.0]) {
            row.glicko.rating = rating;
            (row.games, row.top_places, row.last_game_at) = (5, 2, Some(harness.now()));
        }
        rows[3].hand_set = true;
        q!(harness, battlegrounds_ratings_put(&rows));
        assert_eq!(q!(harness, battlegrounds_ratings_of(&ids)), rows);
        let all = q!(harness, battlegrounds_ratings_lock_all());
        assert!(rows.iter().all(|row| all.contains(row)));

        let strict = BgBoardRule { min_games: 5, strict: true };
        let loose = BgBoardRule { min_games: 5, strict: false };
        // The database is shared: only these accounts' rows, and whoever is above them, are this case's.
        let mine = |read: &[BgBoardRow]| -> Vec<(String, bool)> {
            read.iter()
                .filter(|one| ids.contains(&one.profile_id))
                .map(|one| (one.profile_id.clone(), one.listed))
                .collect()
        };
        // The hand-set one is rated highest; the two tied go by id, the hair below after them.
        let ordered = [3, 0, 1, 2].map(|at| rows[at].profile_id.clone());
        let marked = |unlisted: &[usize]| -> Vec<(String, bool)> {
            [3, 0, 1, 2]
                .into_iter()
                .zip(ordered.clone())
                .map(|(at, id)| (id, !unlisted.contains(&at)))
                .collect()
        };
        let read = q!(harness, battlegrounds_board_read(strict));
        assert_eq!(mine(&read), marked(&[3]), "a strict server lists no hand-set rating");
        assert_eq!(mine(&q!(harness, battlegrounds_board_read(loose))), marked(&[]));
        let order = |a: &BgBoardRow, b: &BgBoardRow| {
            a.rating > b.rating || (a.rating == b.rating && a.profile_id < b.profile_id)
        };
        assert!(read.is_sorted_by(order), "best first, ties by id");
        let first = must(read.iter().find(|one| one.profile_id == ids[0]), "the first");
        let name = must(people.iter().find(|who| who.id == ids[0]), "the first").username();
        let want = BgBoardRow {
            profile_id: ids[0].clone(),
            username: name,
            rating: top,
            games: 5,
            top_places: 2,
            listed: true,
        };
        assert_eq!(first, &want);
        let more = BgBoardRule { min_games: 6, strict: false };
        let few = q!(harness, battlegrounds_board_read(more));
        assert_eq!(mine(&few), marked(&[0, 1, 2, 3]), "too few games");
        q!(harness, profiles_set_status(&ids[1], status("banned")));
        let banned = q!(harness, battlegrounds_board_read(loose));
        assert_eq!(mine(&banned), marked(&[1]), "a banned account is read and not listed");
        q!(harness, profiles_set_status(&ids[1], status("active")));
        assert!(q!(harness, profiles_remove(&ids[0])));
        assert_eq!(q!(harness, battlegrounds_ratings_of(&ids)), rows[1..], "it goes with the account");
    }

    both_stores!(
        r9258000_a_lobby_is_written_over_the_revision_read_and_one_a_person,
        r9258000_a_lobby_is_read_with_its_peoples_names,
        r9258003_r9258005_the_end_of_its_game_opens_a_lobby_again,
        r9257000_a_ticket_is_one_an_account_and_is_taken_once,
        r9257000_tickets_any_answers_whether_a_ticket_waits,
        r9257000_a_ladder_bot_holds_its_live_seat_as_a_person_does,
        r9257001_ratings_are_locked_written_and_listed,
        r9256002_a_game_is_saved_only_by_the_server_that_last_held_it,
        r9962000_a_seats_loadout_outlives_every_save_and_goes_with_the_game,
        r9962000_a_lobbys_wardrobes_are_read_together_as_one_is,
        r9256005_a_person_has_one_live_seat_until_they_are_placed,
        r9939001_a_game_is_closed_to_who_sits_in_it_and_to_who_is_blocked_with_anyone_in_it,
        r9939001_a_watch_hellos_one_read_agrees_with_the_two_it_replaced,
    );
}

// Private lobbies (SPEC §9.5, §13.9; migration 0090; issue #3730)

mod lobbies {
    use super::*;
    use jackioh_server::lobby::store::{FORMAT_COOP, FORMAT_DUEL, FORMAT_TWO_V_TWO, Lobby};

    fn lobby(code: &str, host: &str, format: &str, at: i64, expires_at: i64) -> Lobby {
        let settings = if format == FORMAT_DUEL {
            json!({ "format": "duel", "mode": "bo1" })
        } else {
            json!({ "format": "coop", "difficulty": "medium" })
        };
        from(json!({
            "code": code,
            "host": host,
            "guest": null,
            "settings": settings,
            "hostPick": null,
            "guestPick": null,
            "hostReady": false,
            "guestReady": false,
            "rev": 0,
            "catalogVersion": CATALOG_VERSION,
            "createdAt": at,
            "expiresAt": expires_at,
            "matchId": null,
            "seriesId": null,
            "startedAt": null,
        }))
    }

    /// R3730000: an update writes only over the revision it read, never the code, host or creation.
    async fn r3730000_creates_reads_updates_by_revision_and_deletes(harness: &StoreHarness) {
        let [host, guest] = active_profiles(harness).await;
        let now = harness.now();
        let made = lobby("LOBBAB", &host.id, FORMAT_DUEL, now, now + 900_000);
        assert!(q!(harness, lobbies_create(&made)));
        assert!(!q!(harness, lobbies_create(&lobby("LOBBAB", &guest.id, FORMAT_COOP, now, now))));
        assert_eq!(q!(harness, lobbies_get("LOBBAB")), Some(made.clone()));
        assert_eq!(q!(harness, lobbies_get("ZZZZZZ")), None);

        let pick = json!({ "choice": { "mode": "random", "leanSet": "newest" }, "frozen": { "mode": "random", "leanSet": "newest" } });
        let next: Lobby = from(spread(
            j(&made),
            json!({
                "guest": guest.id,
                "settings": { "format": "duel", "mode": "random" },
                "hostPick": pick,
                "guestPick": pick,
                "hostReady": true,
                "guestReady": true,
                "rev": 1,
                "expiresAt": now + 1_800_000,
                "matchId": id(),
                "startedAt": now + 1_000,
            }),
        ));
        assert!(q!(harness, lobbies_update(&next, 0)));
        assert_eq!(q!(harness, lobbies_get("LOBBAB")), Some(next.clone()));
        let stale: Lobby = from(spread(j(&made), json!({ "rev": 1 })));
        assert!(!q!(harness, lobbies_update(&stale, 0)));
        assert_eq!(q!(harness, lobbies_get("LOBBAB")), Some(next.clone()));
        let moved: Lobby = from(spread(j(&next), json!({ "rev": 2, "createdAt": now + 5 })));
        assert!(q!(harness, lobbies_update(&moved, 1)));
        assert_eq!(q!(harness, lobbies_get("LOBBAB")).map(|row| row.created_at), Some(now));

        assert!(q!(harness, lobbies_delete("LOBBAB")));
        assert!(!q!(harness, lobbies_delete("LOBBAB")));
        assert_eq!(q!(harness, lobbies_get("LOBBAB")), None);
    }

    /// R3730000 (#7281): many lobbies by code in one call, each present one once.
    async fn r3730000_reads_many_lobbies_by_code_in_one_call(harness: &StoreHarness) {
        let [host, guest] = active_profiles(harness).await;
        let now = harness.now();
        let made = [
            lobby("LOBBMA", &host.id, FORMAT_DUEL, now, now + 900_000),
            lobby("LOBBMB", &guest.id, FORMAT_COOP, now - 1_000, now + 600_000),
            lobby("LOBBMC", &host.id, FORMAT_DUEL, now - 900_000, now - 1),
        ];
        for row in &made {
            assert!(q!(harness, lobbies_create(row)));
        }
        let codes = |codes: &[&str]| codes.iter().map(|code| (*code).to_string()).collect::<Vec<_>>();
        let mut read =
            q!(harness, lobbies_get_many(&codes(&["LOBBMC", "ZZZZZZ", "LOBBMA", "LOBBMC", "LOBBMB"])));
        read.sort_by(|a, b| a.code.cmp(&b.code));
        assert_eq!(read, made.to_vec());
        let one = q!(harness, lobbies_get_many(&codes(&["LOBBMB"])));
        assert_eq!(one, vec![made[1].clone()]);
        assert!(q!(harness, lobbies_get_many(&codes(&["ZZZZZZ"]))).is_empty());
        assert!(q!(harness, lobbies_get_many(&[])).is_empty());
    }

    /// R3730004: per format, unstarted and unexpired; a member's list newest first; a reap returns what it
    /// deleted (#7642).
    async fn r3730004_counts_lists_and_reaps(harness: &StoreHarness) {
        let [host, guest] = active_profiles(harness).await;
        let now = harness.now();
        for (code, format, at, expires_at) in [
            ("LOBBCA", FORMAT_DUEL, now - 2_000, now + 900_000),
            ("LOBBCB", FORMAT_DUEL, now - 1_000, now + 900_000),
            ("LOBBCC", FORMAT_COOP, now, now + 600_000),
            ("LOBBCD", FORMAT_DUEL, now - 900_000, now - 1),
        ] {
            assert!(q!(harness, lobbies_create(&lobby(code, &host.id, format, at, expires_at))));
        }
        let started: Lobby = from(spread(
            j(&lobby("LOBBCB", &host.id, FORMAT_DUEL, now - 1_000, now + 900_000)),
            json!({ "guest": guest.id, "rev": 1, "startedAt": now }),
        ));
        assert!(q!(harness, lobbies_update(&started, 0)));

        assert_eq!(q!(harness, lobbies_count_open_by_host(&host.id, FORMAT_DUEL, now)), 1);
        assert_eq!(q!(harness, lobbies_count_open_by_host(&host.id, FORMAT_COOP, now)), 1);
        assert_eq!(q!(harness, lobbies_count_open_by_host(&guest.id, FORMAT_DUEL, now)), 0);
        assert_eq!(q!(harness, lobbies_count_open_by_host("not-a-uuid", FORMAT_DUEL, now)), 0);

        let codes = |lobbies: Vec<Lobby>| lobbies.into_iter().map(|row| row.code).collect::<Vec<_>>();
        assert_eq!(codes(q!(harness, lobbies_of_member(&host.id, now))), ["LOBBCC", "LOBBCB", "LOBBCA"]);
        assert_eq!(codes(q!(harness, lobbies_of_member(&guest.id, now))), ["LOBBCB"]);

        let reaped = q!(harness, lobbies_reap(now));
        assert_eq!(reaped.iter().map(|row| row.host.as_str()).collect::<Vec<_>>(), [host.id.as_str()]);
        assert_eq!(codes(reaped), ["LOBBCD"]);
        assert_eq!(q!(harness, lobbies_get("LOBBCD")), None);
        assert_eq!(codes(q!(harness, lobbies_reap(now + 600_000))), ["LOBBCC"]);
        assert_eq!(q!(harness, lobbies_get("LOBBCC")), None);
        assert_eq!(codes(q!(harness, lobbies_reap(now + 600_000))), Vec::<String>::new());
        assert!(q!(harness, lobbies_get("LOBBCA")).is_some());
    }

    /// R3732001: unstarted, unexpired, guest seat empty, newest first; an empty set or a non-id name
    /// reads nothing.
    async fn r3732001_lists_open_lobbies_of_hosts(harness: &StoreHarness) {
        let [host, other, outside, guest] = active_profiles(harness).await;
        let now = harness.now();
        for (code, owner, at, expires_at) in [
            ("LOBBEA", &host.id, now - 2_000, now + 900_000),
            ("LOBBEB", &host.id, now - 1_000, now + 900_000),
            ("LOBBEC", &other.id, now - 3_000, now + 600_000),
            ("LOBBED", &host.id, now - 4_000, now + 900_000),
            ("LOBBEE", &host.id, now - 5_000, now + 900_000),
            ("LOBBEF", &host.id, now - 900_000, now - 1),
            ("LOBBEG", &outside.id, now, now + 900_000),
        ] {
            assert!(q!(harness, lobbies_create(&lobby(code, owner, FORMAT_DUEL, at, expires_at))));
        }
        let seated: Lobby = from(spread(
            j(&lobby("LOBBED", &host.id, FORMAT_DUEL, now - 4_000, now + 900_000)),
            json!({ "guest": guest.id, "rev": 1 }),
        ));
        assert!(q!(harness, lobbies_update(&seated, 0)));
        let started: Lobby = from(spread(
            j(&lobby("LOBBEE", &host.id, FORMAT_DUEL, now - 5_000, now + 900_000)),
            json!({ "rev": 1, "startedAt": now }),
        ));
        assert!(q!(harness, lobbies_update(&started, 0)));

        let codes = |lobbies: Vec<Lobby>| lobbies.into_iter().map(|row| row.code).collect::<Vec<_>>();
        let hosts = vec![host.id.clone(), other.id.clone(), "not-a-uuid".to_string()];
        assert_eq!(codes(q!(harness, lobbies_open_of_hosts(&hosts, now))), ["LOBBEB", "LOBBEA", "LOBBEC"]);
        assert_eq!(
            codes(q!(harness, lobbies_open_of_hosts(std::slice::from_ref(&outside.id), now))),
            ["LOBBEG"]
        );
        assert!(q!(harness, lobbies_open_of_hosts(&[], now)).is_empty());
        assert!(q!(harness, lobbies_open_of_hosts(&["not-a-uuid".to_string()], now)).is_empty());
    }

    /// R3732001: a seated 1v1 or co-op lobby (its `others` always empty), a full and a started 2v2
    /// stay unlisted.
    async fn r3732001_lists_two_v_two_lobbies_with_an_empty_seat(harness: &StoreHarness) {
        let [host, guest, second, third, fourth] = active_profiles(harness).await;
        let now = harness.now();
        let two_v_two = |code: &str, at: i64| -> Lobby {
            from(spread(
                j(&lobby(code, &host.id, FORMAT_COOP, at, now + 900_000)),
                json!({ "settings": { "format": "2v2" } }),
            ))
        };
        for (code, at) in [
            ("LOBBFA", now - 1_000),
            ("LOBBFB", now - 2_000),
            ("LOBBFC", now - 3_000),
            ("LOBBFD", now - 4_000),
            ("LOBBFE", now - 5_000),
            ("LOBBFF", now - 6_000),
            ("LOBBFG", now - 7_000),
        ] {
            let made = if code == "LOBBFE" {
                lobby(code, &host.id, FORMAT_DUEL, at, now + 900_000)
            } else if code == "LOBBFF" {
                lobby(code, &host.id, FORMAT_COOP, at, now + 900_000)
            } else {
                two_v_two(code, at)
            };
            assert!(q!(harness, lobbies_create(&made)));
        }
        let seat = |code: &str, at: i64, over: Value| -> Lobby {
            let format = if code == "LOBBFE" {
                lobby(code, &host.id, FORMAT_DUEL, at, now + 900_000)
            } else if code == "LOBBFF" {
                lobby(code, &host.id, FORMAT_COOP, at, now + 900_000)
            } else {
                two_v_two(code, at)
            };
            from(spread(j(&format), over))
        };
        let empty = |profile: Option<String>| json!({ "profile": profile, "pick": null, "ready": false });
        for (code, at, over) in [
            (
                "LOBBFA",
                now - 1_000,
                json!({
                    "guest": guest.id,
                    "others": [empty(Some(second.id.clone())), empty(None)],
                    "rev": 1,
                }),
            ),
            (
                "LOBBFB",
                now - 2_000,
                json!({
                    "guest": guest.id,
                    "others": [empty(None), empty(Some(third.id.clone()))],
                    "rev": 1,
                }),
            ),
            (
                "LOBBFC",
                now - 3_000,
                json!({
                    "guest": guest.id,
                    "others": [empty(Some(second.id.clone())), empty(Some(third.id.clone()))],
                    "rev": 1,
                }),
            ),
            ("LOBBFD", now - 4_000, json!({ "rev": 1, "startedAt": now })),
            ("LOBBFE", now - 5_000, json!({ "guest": guest.id, "rev": 1 })),
            ("LOBBFF", now - 6_000, json!({ "guest": fourth.id, "rev": 1 })),
        ] {
            assert!(q!(harness, lobbies_update(&seat(code, at, over), 0)));
        }

        let codes = |lobbies: Vec<Lobby>| lobbies.into_iter().map(|row| row.code).collect::<Vec<_>>();
        assert_eq!(
            codes(q!(harness, lobbies_open_of_hosts(std::slice::from_ref(&host.id), now))),
            ["LOBBFA", "LOBBFB", "LOBBFG"]
        );
    }

    /// Migration 0090.
    async fn r3730000_a_deleted_profile_takes_its_lobbies(harness: &StoreHarness) {
        let [host, guest, other] = active_profiles(harness).await;
        let now = harness.now();
        assert!(q!(harness, lobbies_create(&lobby("LOBBDA", &host.id, FORMAT_DUEL, now, now + 900_000))));
        assert!(q!(harness, lobbies_create(&lobby("LOBBDB", &other.id, FORMAT_COOP, now, now + 600_000))));
        let seated: Lobby = from(spread(
            j(&lobby("LOBBDB", &other.id, FORMAT_COOP, now, now + 600_000)),
            json!({ "guest": guest.id, "rev": 1 }),
        ));
        assert!(q!(harness, lobbies_update(&seated, 0)));
        assert!(q!(harness, profiles_remove(&host.id)));
        assert!(q!(harness, profiles_remove(&guest.id)));
        assert_eq!(q!(harness, lobbies_get("LOBBDA")), None);
        assert_eq!(q!(harness, lobbies_get("LOBBDB")), None);
    }

    /// R3731000, migration 0091: a 2v2 lobby keeps its other team's seats, picks and Readys; each
    /// finds it as a member; no one sits in two seats; a deleted member of the other team takes it.
    async fn r3731000_a_two_v_two_lobby_keeps_its_other_team(harness: &StoreHarness) {
        let [host, guest, third, fourth] = active_profiles(harness).await;
        let now = harness.now();
        let made: Lobby = from(spread(
            j(&lobby("LOBBTA", &host.id, FORMAT_COOP, now, now + 600_000)),
            json!({ "settings": { "format": "2v2" } }),
        ));
        assert!(q!(harness, lobbies_create(&made)));
        assert_eq!(q!(harness, lobbies_get("LOBBTA")), Some(made.clone()));
        assert_eq!(q!(harness, lobbies_count_open_by_host(&host.id, FORMAT_TWO_V_TWO, now)), 1);
        assert_eq!(q!(harness, lobbies_count_open_by_host(&host.id, FORMAT_COOP, now)), 0);

        let pick = json!({ "choice": { "mode": "random", "leanSet": "newest" }, "frozen": { "mode": "random", "leanSet": "newest" } });
        let next: Lobby = from(spread(
            j(&made),
            json!({
                "guest": guest.id,
                "others": [
                    { "profile": third.id, "pick": pick, "ready": true },
                    { "profile": fourth.id, "pick": null, "ready": false },
                ],
                "rev": 1,
            }),
        ));
        assert!(q!(harness, lobbies_update(&next, 0)));
        assert_eq!(q!(harness, lobbies_get("LOBBTA")), Some(next.clone()));
        for member in [&third, &fourth] {
            let held = q!(harness, lobbies_of_member(&member.id, now));
            assert_eq!(held, vec![next.clone()]);
        }

        let twice: Lobby = from(spread(
            j(&next),
            json!({
                "others": [
                    { "profile": guest.id, "pick": null, "ready": false },
                    { "profile": fourth.id, "pick": null, "ready": false },
                ],
                "rev": 2,
            }),
        ));
        assert!(call!(harness, lobbies_update(&twice, 1)).is_err());
        assert_eq!(q!(harness, lobbies_get("LOBBTA")), Some(next.clone()));

        assert!(q!(harness, profiles_remove(&fourth.id)));
        assert_eq!(q!(harness, lobbies_get("LOBBTA")), None);
    }

    both_stores!(
        r3730000_creates_reads_updates_by_revision_and_deletes,
        r3730000_reads_many_lobbies_by_code_in_one_call,
        r3730004_counts_lists_and_reaps,
        r3732001_lists_open_lobbies_of_hosts,
        r3732001_lists_two_v_two_lobbies_with_an_empty_seat,
        r3730000_a_deleted_profile_takes_its_lobbies,
        r3731000_a_two_v_two_lobby_keeps_its_other_team,
    );
}

mod economy {
    use super::*;
    use jackioh_server::config::{FLEET_TRACK_LEVELS, PROFICIENCY_LEVELS, SET_TRACK_FIRST_LEVEL};
    use jackioh_server::cosmetics::JLORIOUS_STARSHIP;
    use jackioh_server::economy::practice::{ClaimBucket, ClaimRefusal, ClaimedResult};
    use jackioh_server::economy::store::{
        CardProficiency, CosmeticGrant, CounterGrant, EconomyLedger, EconomyReason, FleetGrant, FleetTrack,
        GameJloreTotals, IdempotencyRow, InventoryGrant, JloreGrant, PracticeClaim, PracticeClaimCount,
        PracticeOutcome, PracticeSeed, PracticeSettled, QuestGrant, TrackGrant,
    };

    /// A practice claim as the burn keeps it (R2422000): a loss on a log of no actions.
    fn practice_claim() -> PracticeClaim {
        PracticeClaim { result: ClaimedResult::Loss, log: Vec::new() }
    }

    fn jlore(profile_id: &str, delta: i64, reason: &str, dev: bool, at: i64) -> JloreGrant {
        from(json!({
            "profileId": profile_id, "delta": delta, "reason": reason, "reference": null, "dev": dev, "at": at,
        }))
    }

    fn item(profile_id: &str, item: &str, key: &str, delta: i64, at: i64) -> InventoryGrant {
        from(json!({
            "profileId": profile_id, "item": item, "key": key, "delta": delta, "reason": "pack_open",
            "reference": "pack:1", "dev": false, "at": at,
        }))
    }

    fn counter(profile_id: &str, counter: &str, pack: &str, delta: i64, at: i64) -> CounterGrant {
        from(json!({
            "profileId": profile_id, "counter": counter, "pack": pack, "delta": delta, "reason": "pack_open",
            "reference": null, "dev": false, "at": at,
        }))
    }

    fn track(profile_id: &str, set_id: &str, change: [i64; 3], at: i64) -> TrackGrant {
        let [xp, levels, rewards] = change;
        from(json!({
            "profileId": profile_id, "setId": set_id, "xp": xp, "levels": levels, "rewards": rewards,
            "reason": "game", "reference": null, "dev": false, "at": at,
        }))
    }

    fn quest(profile_id: &str, quest_id: &str, change: &str, progress: i64, at: i64) -> QuestGrant {
        from(json!({
            "profileId": profile_id, "questId": quest_id, "change": change, "progress": progress,
            "reason": "quest", "reference": null, "dev": false, "at": at,
        }))
    }

    fn cosmetic(
        profile_id: &str,
        card_id: Option<&str>,
        cosmetic_id: &str,
        delta: i64,
        at: i64,
    ) -> CosmeticGrant {
        from(json!({
            "profileId": profile_id, "cardId": card_id, "cosmeticId": cosmetic_id, "delta": delta,
            "reason": "pack_open", "reference": null, "dev": false, "at": at,
        }))
    }

    async fn economy_of(harness: &StoreHarness, profile_id: &str) -> Value {
        json!({
            "jlore": q!(harness, economy_jlore_get(profile_id)),
            "inventory": j(&q!(harness, economy_inventory_get(profile_id))),
            "counters": j(&q!(harness, economy_counters_get(profile_id))),
            "tracks": j(&q!(harness, economy_tracks_get(profile_id))),
            "quests": j(&q!(harness, economy_quests_get(profile_id))),
            "cosmetics": j(&q!(harness, economy_cosmetics_get(profile_id))),
            // R3335001: the Fleet track's XP and level, read over an empty day (XP today 0).
            "fleet": j(&q!(harness, economy_fleet_get(profile_id, 0, 0))),
            "ledger": j(&q!(harness, economy_ledger_get(profile_id))),
        })
    }

    fn no_economy() -> Value {
        json!({
            "jlore": 0,
            "inventory": [],
            "counters": [],
            "tracks": [],
            "quests": { "held": [], "nextDueAt": null },
            "cosmetics": { "cards": [], "account": [] },
            "fleet": { "xp": 0, "level": 0, "xpToday": 0 },
            "ledger": { "jlore": [], "inventory": [], "counters": [], "tracks": [], "quests": [], "cosmetics": [], "fleet": [] },
        })
    }

    async fn write_one_of_each(
        t: &mut Tx<'_>,
        harness: &StoreHarness,
        profile_id: &str,
        at: i64,
    ) -> Result<(), String> {
        let card_id = must(harness.playable_ids.first().cloned(), "a card");
        let shown = |error: StoreError| error.to_string();
        t.economy_jlore_grant(&jlore(profile_id, 100, "game", false, at)).await.map_err(shown)?;
        t.economy_inventory_grant(&item(profile_id, "global_pack", "", 1, at)).await.map_err(shown)?;
        t.economy_counters_grant(&counter(profile_id, "pity_epic", "", 1, at)).await.map_err(shown)?;
        t.economy_tracks_grant(&track(profile_id, "Core", [10, 0, 0], at)).await.map_err(shown)?;
        t.economy_quests_change(&quest(profile_id, "win-games", "arrived", 0, at)).await.map_err(shown)?;
        t.economy_quests_set_next_due(profile_id, Some(at + 1)).await.map_err(shown)?;
        t.economy_cosmetics_grant(&cosmetic(profile_id, Some(&card_id), FOIL_COSMETIC, 1, at))
            .await
            .map_err(shown)?;
        t.economy_cosmetics_grant(&cosmetic(profile_id, None, BOARD_COSMETIC, 1, at)).await.map_err(shown)?;
        t.economy_fleet_grant(&fleet(profile_id, [10, 0], "game", at)).await.map_err(shown)?;
        Ok(())
    }

    /// §14.1: Jlore is a whole balance never below zero; a spend the wallet cannot cover is refused
    /// and changes nothing. §14.11: every change is one ledger row.
    async fn jlore_adds_spends_and_refuses_what_the_wallet_cannot_cover(harness: &StoreHarness) {
        let profile = pending_profile(harness, None).await;
        let now = harness.now();
        assert_eq!(q!(harness, economy_jlore_get(&profile.id)), 0);
        assert_eq!(q!(harness, economy_jlore_grant(&jlore(&profile.id, 100, "game", false, now))), Some(100));
        assert_eq!(
            q!(harness, economy_jlore_grant(&jlore(&profile.id, -30, "pack_purchase", false, now + 1))),
            Some(70)
        );
        assert_eq!(
            q!(harness, economy_jlore_grant(&jlore(&profile.id, -71, "pack_purchase", false, now + 2))),
            None
        );
        assert_eq!(q!(harness, economy_jlore_get(&profile.id)), 70);

        let ledger = q!(harness, economy_ledger_get(&profile.id));
        assert_eq!(
            j(&ledger.jlore),
            json!([
                { "profileId": profile.id, "delta": 100, "reason": "game", "reference": null, "dev": false, "at": now },
                { "profileId": profile.id, "delta": -30, "reason": "pack_purchase", "reference": null, "dev": false, "at": now + 1 },
            ])
        );
    }

    /// §14.10: a dev grant is always marked `dev`; §14.11: a grant of nothing is no row. Each refusal
    /// writes nothing.
    async fn a_dev_reason_needs_the_dev_mark_and_a_zero_delta_is_refused(harness: &StoreHarness) {
        let profile = pending_profile(harness, None).await;
        let now = harness.now();
        assert_eq!(q!(harness, economy_jlore_grant(&jlore(&profile.id, 500, "dev", true, now))), Some(500));
        assert_eq!(q!(harness, economy_jlore_grant(&jlore(&profile.id, 10, "quest", true, now))), Some(510));
        assert!(call!(harness, economy_jlore_grant(&jlore(&profile.id, 5, "dev", false, now))).is_err());
        assert!(call!(harness, economy_jlore_grant(&jlore(&profile.id, 0, "game", false, now))).is_err());
        let unmarked =
            InventoryGrant { reason: from(json!("dev")), ..item(&profile.id, "global_pack", "", 1, now) };
        assert!(call!(harness, economy_inventory_grant(&unmarked)).is_err());
        assert!(
            call!(harness, economy_inventory_grant(&item(&profile.id, "global_pack", "", 0, now))).is_err()
        );

        assert_eq!(q!(harness, economy_jlore_get(&profile.id)), 510);
        let ledger = q!(harness, economy_ledger_get(&profile.id));
        let marks: Vec<(String, bool)> =
            ledger.jlore.iter().map(|grant| (lit(&grant.reason), grant.dev)).collect();
        assert_eq!(marks, vec![("dev".to_string(), true), ("quest".to_string(), true)]);
        assert!(ledger.inventory.is_empty());
    }

    /// §14.3, §14.5, §14.6: packs by kind and tokens by rarity, each its own count; a key its item
    /// does not take is refused.
    async fn inventory_counts_packs_and_tokens_by_kind(harness: &StoreHarness) {
        let profile = pending_profile(harness, None).await;
        let now = harness.now();
        let grant = |name: &str, key: &str, delta: i64| item(&profile.id, name, key, delta, now);
        assert_eq!(q!(harness, economy_inventory_grant(&grant("set_pack", "Core", 2))), Some(2));
        assert_eq!(q!(harness, economy_inventory_grant(&grant("set_pack", "Core", -1))), Some(1));
        assert_eq!(q!(harness, economy_inventory_grant(&grant("set_pack", "Core", -1))), Some(0));
        assert_eq!(q!(harness, economy_inventory_grant(&grant("global_pack", "", 1))), Some(1));
        assert_eq!(q!(harness, economy_inventory_grant(&grant("card_token", "", 1))), Some(1));
        assert_eq!(q!(harness, economy_inventory_grant(&grant("cosmetic_token", "Rare", 3))), Some(3));
        assert_eq!(q!(harness, economy_inventory_grant(&grant("cosmetic_pack", "", -1))), None);
        for (name, key) in
            [("global_pack", "Core"), ("cosmetic_token", ""), ("set_pack", ""), ("cosmetic_token", "Token")]
        {
            assert!(
                call!(harness, economy_inventory_grant(&grant(name, key, 1))).is_err(),
                "{name} keyed {key:?}"
            );
        }

        assert_eq!(
            j(&q!(harness, economy_inventory_get(&profile.id))),
            json!([
                { "item": "card_token", "key": "", "count": 1 },
                { "item": "cosmetic_token", "key": "Rare", "count": 3 },
                { "item": "global_pack", "key": "", "count": 1 },
                { "item": "set_pack", "key": "Core", "count": 0 },
            ])
        );
        let ledger = q!(harness, economy_ledger_get(&profile.id));
        let deltas: Vec<i64> = ledger.inventory.iter().map(|row| row.delta).collect();
        assert_eq!(deltas, vec![2, -1, -1, 1, 1, 3]);
        assert_eq!(j(&ledger.inventory[0])["reference"], json!("pack:1"));
    }

    /// §14.4–§14.6: a pity counter per rarity (over all packs or per pack) and the account's bars,
    /// cycle and Chase Shard; none goes below zero, and only a pity counter names a pack.
    async fn counters_keep_pity_per_rarity_and_the_bars(harness: &StoreHarness) {
        let profile = pending_profile(harness, None).await;
        let now = harness.now();
        let grant = |name: &str, pack: &str, delta: i64| counter(&profile.id, name, pack, delta, now);
        assert_eq!(q!(harness, economy_counters_grant(&grant("pity_epic", "", 3))), Some(3));
        assert_eq!(q!(harness, economy_counters_grant(&grant("pity_epic", "", -3))), Some(0));
        assert_eq!(q!(harness, economy_counters_grant(&grant("pity_mythic", "global", 1))), Some(1));
        assert_eq!(q!(harness, economy_counters_grant(&grant("card_token_bar", "", 40))), Some(40));
        assert_eq!(q!(harness, economy_counters_grant(&grant("cosmetic_token_cycle", "", 1))), Some(1));
        assert_eq!(q!(harness, economy_counters_grant(&grant("chase_shard_bar", "", 1))), Some(1));
        assert_eq!(q!(harness, economy_counters_grant(&grant("pity_legendary", "", -1))), None);
        assert!(call!(harness, economy_counters_grant(&grant("card_token_bar", "global", 1))).is_err());

        assert_eq!(
            j(&q!(harness, economy_counters_get(&profile.id))),
            json!([
                { "counter": "card_token_bar", "pack": "", "value": 40 },
                { "counter": "chase_shard_bar", "pack": "", "value": 1 },
                { "counter": "cosmetic_token_cycle", "pack": "", "value": 1 },
                { "counter": "pity_epic", "pack": "", "value": 0 },
                { "counter": "pity_mythic", "pack": "global", "value": 1 },
            ])
        );
        assert_eq!(q!(harness, economy_ledger_get(&profile.id)).counters.len(), 6);
    }

    /// §14.7: a track starts at its first level with no XP; never XP below zero, a level below the
    /// first, or more levels paid than reached.
    async fn a_set_track_gains_xp_levels_and_claims_rewards(harness: &StoreHarness) {
        let profile = pending_profile(harness, None).await;
        let now = harness.now();
        let first = SET_TRACK_FIRST_LEVEL;
        let grant = |set_id: &str, change: [i64; 3]| track(&profile.id, set_id, change, now);
        let core = |xp: i64, level: i64, rewards: i64| json!({ "setId": "Core", "xp": xp, "level": level, "rewardsClaimed": rewards });
        assert_eq!(j(&q!(harness, economy_tracks_grant(&grant("Core", [50, 0, 0])))), core(50, first, 0));
        assert_eq!(j(&q!(harness, economy_tracks_grant(&grant("Core", [0, 1, 2])))), core(50, first + 1, 2));
        for change in [[0, 0, 1], [-60, 0, 0], [0, -2, 0], [0, 0, -3]] {
            assert_eq!(q!(harness, economy_tracks_grant(&grant("Core", change))), None, "{change:?}");
        }
        assert!(call!(harness, economy_tracks_grant(&grant("Core", [0, 0, 0]))).is_err());
        assert_eq!(
            j(&q!(harness, economy_tracks_grant(&grant("Classic", [10, 0, 0])))),
            json!({ "setId": "Classic", "xp": 10, "level": first, "rewardsClaimed": 0 })
        );

        assert_eq!(
            j(&q!(harness, economy_tracks_get(&profile.id))),
            json!([
                { "setId": "Classic", "xp": 10, "level": first, "rewardsClaimed": 0 },
                core(50, first + 1, 2),
            ])
        );
        let ledger = q!(harness, economy_ledger_get(&profile.id));
        let changes: Vec<(String, i64, i64, i64)> =
            ledger.tracks.iter().map(|row| (row.set_id.clone(), row.xp, row.levels, row.rewards)).collect();
        assert_eq!(
            changes,
            vec![
                ("Core".to_string(), 50, 0, 0),
                ("Core".to_string(), 0, 1, 2),
                ("Classic".to_string(), 10, 0, 0),
            ]
        );
    }

    /// §14.9: a quest is held once at a time, its progress never below zero, and it completes once;
    /// the next arrival's time is set and cleared without a ledger row.
    async fn a_quest_arrives_progresses_and_completes_once(harness: &StoreHarness) {
        let profile = pending_profile(harness, None).await;
        let now = harness.now();
        let change = |quest_id: &str, change: &str, progress: i64, at: i64| {
            quest(&profile.id, quest_id, change, progress, at)
        };
        assert!(q!(harness, economy_quests_change(&change("win-games", "arrived", 0, now))));
        assert!(!q!(harness, economy_quests_change(&change("win-games", "arrived", 0, now + 1))));
        assert!(q!(harness, economy_quests_change(&change("win-games", "progressed", 2, now + 2))));
        assert!(!q!(harness, economy_quests_change(&change("win-games", "progressed", -3, now + 3))));
        assert!(!q!(harness, economy_quests_change(&change("play-spells", "progressed", 1, now + 3))));
        assert!(q!(harness, economy_quests_change(&change("play-spells", "arrived", 0, now + 4))));
        assert!(call!(harness, economy_quests_change(&change("win-games", "progressed", 0, now))).is_err());
        assert!(call!(harness, economy_quests_change(&change("deal-damage", "arrived", 1, now))).is_err());

        let book = q!(harness, economy_quests_get(&profile.id));
        assert_eq!(
            j(&book),
            json!({
                "held": [
                    { "questId": "win-games", "progress": 2, "arrivedAt": now },
                    { "questId": "play-spells", "progress": 0, "arrivedAt": now + 4 },
                ],
                "nextDueAt": null,
            })
        );
        q!(harness, economy_quests_set_next_due(&profile.id, Some(now + 60_000)));
        assert_eq!(q!(harness, economy_quests_get(&profile.id)).next_due_at, Some(now + 60_000));
        q!(harness, economy_quests_set_next_due(&profile.id, None));
        assert_eq!(q!(harness, economy_quests_get(&profile.id)).next_due_at, None);

        assert!(q!(harness, economy_quests_change(&change("win-games", "completed", 0, now + 5))));
        assert!(!q!(harness, economy_quests_change(&change("win-games", "completed", 0, now + 6))));
        assert!(q!(harness, economy_quests_change(&change("play-spells", "removed", 0, now + 7))));
        assert_eq!(q!(harness, economy_quests_get(&profile.id)).held, Vec::new());

        let ledger = q!(harness, economy_ledger_get(&profile.id));
        let changes: Vec<(String, String, i64)> =
            ledger.quests.iter().map(|row| (row.quest_id.clone(), lit(&row.change), row.progress)).collect();
        assert_eq!(
            changes,
            vec![
                ("win-games".to_string(), "arrived".to_string(), 0),
                ("win-games".to_string(), "progressed".to_string(), 2),
                ("play-spells".to_string(), "arrived".to_string(), 0),
                ("win-games".to_string(), "completed".to_string(), 0),
                ("play-spells".to_string(), "removed".to_string(), 0),
            ]
        );
    }

    /// §14.2: a per-card cosmetic is owned once on each card, an account cosmetic once on the account.
    async fn a_cosmetic_is_owned_once_per_card_and_per_account(harness: &StoreHarness) {
        let profile = pending_profile(harness, None).await;
        let now = harness.now();
        let first = must(harness.playable_ids.first().cloned(), "a card");
        let second = must(harness.playable_ids.get(1).cloned(), "a card");
        let grant = |card_id: Option<&str>, cosmetic_id: &str, delta: i64| {
            cosmetic(&profile.id, card_id, cosmetic_id, delta, now)
        };
        assert!(q!(harness, economy_cosmetics_grant(&grant(Some(&second), FOIL_COSMETIC, 1))));
        assert!(!q!(harness, economy_cosmetics_grant(&grant(Some(&second), FOIL_COSMETIC, 1))));
        assert!(q!(harness, economy_cosmetics_grant(&grant(Some(&first), FOIL_COSMETIC, 1))));
        assert!(q!(harness, economy_cosmetics_grant(&grant(None, BOARD_COSMETIC, 1))));
        assert!(q!(harness, economy_cosmetics_grant(&grant(None, BOARD_COSMETIC, -1))));
        assert!(!q!(harness, economy_cosmetics_grant(&grant(None, BOARD_COSMETIC, -1))));
        assert!(q!(harness, economy_cosmetics_grant(&grant(None, FOIL_COSMETIC, 1))));
        assert!(call!(harness, economy_cosmetics_grant(&grant(Some(&first), BOARD_COSMETIC, 2))).is_err());

        assert_eq!(
            j(&q!(harness, economy_cosmetics_get(&profile.id))),
            json!({
                "cards": [
                    { "cardId": first, "cosmeticId": FOIL_COSMETIC },
                    { "cardId": second, "cosmeticId": FOIL_COSMETIC },
                ],
                "account": [FOIL_COSMETIC],
            })
        );
        let ledger = q!(harness, economy_ledger_get(&profile.id));
        let rows: Vec<(Option<String>, i64)> =
            ledger.cosmetics.iter().map(|row| (row.card_id.clone(), row.delta)).collect();
        assert_eq!(
            rows,
            vec![(Some(second.clone()), 1), (Some(first.clone()), 1), (None, 1), (None, -1), (None, 1),]
        );
    }

    /// §14.11: a holding and its ledger row are written in the caller's transaction, so a dropped
    /// transaction leaves neither.
    async fn every_economy_write_rolls_back_with_its_transaction(harness: &StoreHarness) {
        let profile = pending_profile(harness, None).await;
        let now = harness.now();
        let failed: Result<(), String> = async {
            let mut t = harness.db.begin(None).await.map_err(|error| error.to_string())?;
            write_one_of_each(&mut t, harness, &profile.id, now).await?;
            Err::<(), String>("fault injected after every write".to_string())
        }
        .await;
        assert!(must(failed.err(), "the injected fault").contains("fault injected"));
        assert_eq!(economy_of(harness, &profile.id).await, no_economy());
    }

    async fn a_deleted_account_takes_its_economy_with_it(harness: &StoreHarness) {
        let [gone, kept] = pending_profiles(harness).await;
        let now = harness.now();
        for profile_id in [&gone.id, &kept.id] {
            let mut t = harness.db.begin(None).await.expect("begin");
            write_one_of_each(&mut t, harness, profile_id, now)
                .await
                .unwrap_or_else(|error| panic!("{}: the writes: {error}", harness.name));
            t.commit().await.expect("commit");
        }
        let before = economy_of(harness, &kept.id).await;
        assert_ne!(before, no_economy());

        assert!(q!(harness, profiles_remove(&gone.id)));
        assert_eq!(economy_of(harness, &gone.id).await, no_economy());
        assert_eq!(economy_of(harness, &kept.id).await, before);
    }

    /// §14.8, R1303001: a practice seed reads back for its own profile alone; a claim burns it once,
    /// keeping the claim (R2422000); a prune deletes the profile's seeds issued before its time,
    /// unclaimed or settled.
    async fn practice_seeds_issue_claim_once_and_prune(harness: &StoreHarness) {
        let [owner, other] = pending_profiles(harness).await;
        let card_id = must(harness.playable_ids.first().cloned(), "a card");
        let now = harness.now();
        let claim = practice_claim();
        let seed = |name: &str, issued_at: i64| -> PracticeSeed {
            from(json!({
                "seed": name, "profileId": owner.id, "issuedAt": issued_at, "claimedAt": null,
                "setup": {
                    "difficulty": "hard", "humanSeat": "p2", "deck": { "kind": "random", "lean": "newest" },
                    "lastBoard": [{ "defId": card_id, "radiant": true }], "catalogVersion": "v-contract",
                },
            }))
        };
        let (old, new) = (seed("seed-old", now - 10), seed("seed-new", now));
        q!(harness, economy_practice_seed_insert(&old));
        q!(harness, economy_practice_seed_insert(&new));
        assert_eq!(q!(harness, economy_practice_seed_get(&owner.id, "seed-new")), Some(new.clone()));
        assert_eq!(q!(harness, economy_practice_seed_get(&other.id, "seed-new")), None);

        assert!(!q!(harness, economy_practice_seed_claim(&other.id, "seed-new", now + 1, &claim)));
        assert!(q!(harness, economy_practice_seed_claim(&owner.id, "seed-new", now + 1, &claim)));
        assert!(!q!(harness, economy_practice_seed_claim(&owner.id, "seed-new", now + 2, &claim)));
        assert_eq!(
            q!(harness, economy_practice_seed_get(&owner.id, "seed-new")),
            Some(PracticeSeed { claimed_at: Some(now + 1), claim: Some(claim.clone()), ..new.clone() })
        );

        q!(harness, economy_practice_seeds_prune(&other.id, now + 100));
        q!(harness, economy_practice_seeds_prune(&owner.id, now));
        assert_eq!(q!(harness, economy_practice_seed_get(&owner.id, "seed-old")), None);
        assert!(q!(harness, economy_practice_seed_get(&owner.id, "seed-new")).is_some());
        assert!(q!(
            harness,
            economy_practice_seed_settle(&owner.id, "seed-new", PracticeOutcome::Refused, now + 2)
        ));
        q!(harness, economy_practice_seeds_prune(&owner.id, now + 1));
        assert_eq!(q!(harness, economy_practice_seed_get(&owner.id, "seed-new")), None);
    }

    /// R9566000: what a claim answered is kept with its own settled seed, once, goes back with the
    /// transaction that wrote it, and reads back as written.
    async fn r9566000_a_practice_answer_is_kept_once_and_only_on_a_settled_seed(harness: &StoreHarness) {
        let [owner, other] = pending_profiles(harness).await;
        let now = harness.now();
        let held: PracticeSeed = from(json!({
            "seed": "seed-answered", "profileId": owner.id, "issuedAt": now, "claimedAt": null,
            "setup": {
                "difficulty": "easy", "humanSeat": "p1", "deck": { "kind": "random", "lean": null },
                "lastBoard": [], "catalogVersion": "v-contract",
            },
        }));
        q!(harness, economy_practice_seed_insert(&held));
        let answer = json!({ "paid": true, "jlore": 5, "tracks": [{ "setId": "core", "levels": [] }] });
        let keep = |profile_id: String, answer: Value| async move {
            q!(harness, economy_practice_seed_answer(&profile_id, "seed-answered", &answer))
        };
        let kept = || async {
            must(q!(harness, economy_practice_seed_get(&owner.id, "seed-answered")), "the seed")
                .settled
                .and_then(|settled| settled.answer)
        };
        assert!(!keep(owner.id.clone(), answer.clone()).await, "{}: an open seed", harness.name);
        let claim = practice_claim();
        assert!(q!(harness, economy_practice_seed_claim(&owner.id, "seed-answered", now, &claim)));
        assert!(!keep(owner.id.clone(), answer.clone()).await, "{}: an unsettled claim", harness.name);
        {
            let mut t = harness.db.begin(None).await.expect("begin");
            let paid = PracticeOutcome::Paid;
            assert!(must(
                t.economy_practice_seed_settle(&owner.id, "seed-answered", paid, now).await.ok(),
                "ok"
            ));
            assert!(must(
                t.economy_practice_seed_answer(&owner.id, "seed-answered", &answer).await.ok(),
                "ok"
            ));
            // Dropped without a commit: the mark and the answer go together.
        }
        assert_eq!(kept().await, None);
        let paid = PracticeOutcome::Paid;
        assert!(q!(harness, economy_practice_seed_settle(&owner.id, "seed-answered", paid, now)));
        assert_eq!(kept().await, None);
        assert!(!keep(other.id.clone(), answer.clone()).await, "{}: another's seed", harness.name);
        assert!(keep(owner.id.clone(), answer.clone()).await);
        assert!(!keep(owner.id.clone(), json!({ "paid": false })).await, "{}: a second answer", harness.name);
        assert_eq!(kept().await, Some(answer));
    }

    /// R1483000: the day's `game` Jlore sums the profile's own `game` rows with `at` in the half-open
    /// window, with one reference's share beside it; a quest's, a track's, a pack's and another
    /// profile's rows are apart.
    async fn r1483000_game_jlore_totals_use_one_window_reason_and_reference(harness: &StoreHarness) {
        let [owner, other] = pending_profiles(harness).await;
        let (day_start, day_end) = (10 * 86_400_000_i64, 11 * 86_400_000_i64);
        let row = |profile_id: &str, delta: i64, reason: &str, reference: &str, at: i64| -> JloreGrant {
            from(json!({
                "profileId": profile_id, "delta": delta, "reason": reason, "reference": reference,
                "dev": false, "at": at,
            }))
        };
        for grant in [
            row(&owner.id, 100, "game", "m1", day_start),
            row(&owner.id, 20, "game", "m2", day_end - 1),
            row(&owner.id, 7, "game", "m3", day_end),
            row(&owner.id, 3, "game", "m0", day_start - 1),
            row(&owner.id, 50, "quest", "m1", day_start + 1),
            row(&owner.id, 40, "track", "m1", day_start + 2),
            row(&owner.id, -30, "pack_purchase", "m1", day_start + 3),
            row(&other.id, 500, "game", "m1", day_start + 4),
        ] {
            q!(harness, economy_jlore_grant(&grant));
        }
        let totals = |profile_id: &str, reference: &str, window: (i64, i64)| {
            let (profile_id, reference) = (profile_id.to_string(), reference.to_string());
            async move { q!(harness, economy_game_jlore_totals(&profile_id, window.0, window.1, &reference)) }
        };
        let window = (day_start, day_end);
        assert_eq!(totals(&owner.id, "m1", window).await, GameJloreTotals { day: 120, reference: 100 });
        assert_eq!(totals(&owner.id, "m2", window).await, GameJloreTotals { day: 120, reference: 20 });
        assert_eq!(totals(&owner.id, "m3", window).await, GameJloreTotals { day: 120, reference: 0 });
        assert_eq!(totals(&other.id, "m1", window).await, GameJloreTotals { day: 500, reference: 500 });
        assert_eq!(
            totals(&owner.id, "m1", (day_end, day_end + 1)).await,
            GameJloreTotals { day: 7, reference: 0 }
        );
        assert_eq!(totals(&owner.id, "m1", (day_start + 5, day_end - 1)).await, GameJloreTotals::default());
    }

    async fn r1483000_game_jlore_totals_many_match_the_singular_on_empty_missing_and_repeated(
        harness: &StoreHarness,
    ) {
        let [owner, other] = pending_profiles(harness).await;
        let (day_start, day_end) = (10 * 86_400_000_i64, 11 * 86_400_000_i64);
        for (profile_id, delta, reason, reference, at) in [
            (&owner.id, 100, "game", "m1", day_start),
            (&owner.id, 20, "game", "m2", day_end - 1),
            (&owner.id, 7, "game", "m3", day_end),
            (&owner.id, 50, "quest", "m1", day_start + 1),
            (&other.id, 500, "game", "m1", day_start + 4),
        ] {
            let grant: JloreGrant = from(json!({
                "profileId": profile_id, "delta": delta, "reason": reason, "reference": reference,
                "dev": false, "at": at,
            }));
            q!(harness, economy_jlore_grant(&grant));
        }
        let nobody = id();

        assert!(q!(harness, economy_game_jlore_totals_many(&[], day_start, day_end, "m1")).is_empty());
        let asked = [owner.id.as_str(), nobody.as_str(), other.id.as_str(), owner.id.as_str(), ""];
        for (from, until, reference) in [
            (day_start, day_end, "m1"),
            (day_start, day_end, "m2"),
            (day_end, day_end + 1, "m3"),
            (0, 1, "m1"),
        ] {
            let many = q!(harness, economy_game_jlore_totals_many(&asked, from, until, reference));
            assert_eq!(many.len(), asked.len());
            for (profile_id, totals) in asked.iter().zip(&many) {
                let singular = q!(harness, economy_game_jlore_totals(profile_id, from, until, reference));
                assert_eq!(*totals, singular, "{from}..{until} {reference}, profile {profile_id:?}");
            }
        }
        assert_eq!(
            q!(harness, economy_game_jlore_totals_many(&asked, day_start, day_end, "m1")),
            vec![
                GameJloreTotals { day: 120, reference: 100 },
                GameJloreTotals::default(),
                GameJloreTotals { day: 500, reference: 500 },
                GameJloreTotals { day: 120, reference: 100 },
                GameJloreTotals::default(),
            ]
        );
    }

    /// R2210000: the quests a profile replaced in a window are its own `removed` rows with the reason
    /// `quest` and `at` in the half-open window; a completed quest or a `launch` row is apart.
    async fn r2210000_removed_quest_count_uses_one_window_change_and_reason(harness: &StoreHarness) {
        let [owner, other] = pending_profiles(harness).await;
        let (day_start, day_end) = (10 * 86_400_000_i64, 11 * 86_400_000_i64);
        let launch = |quest_id: &str, change: &str, at: i64| -> QuestGrant {
            from(json!({
                "profileId": owner.id, "questId": quest_id, "change": change, "progress": 0,
                "reason": "launch", "reference": null, "dev": false, "at": at,
            }))
        };
        for grant in [
            quest(&owner.id, "win-games", "arrived", 0, day_start - 10),
            quest(&owner.id, "play-spells", "arrived", 0, day_start - 9),
            quest(&owner.id, "play-units", "arrived", 0, day_start - 8),
            quest(&owner.id, "play-traps", "arrived", 0, day_start - 7),
            launch("play-cards", "arrived", day_start - 6),
            quest(&other.id, "win-games", "arrived", 0, day_start - 5),
            quest(&owner.id, "win-games", "removed", 0, day_start),
            quest(&owner.id, "play-spells", "removed", 0, day_end - 1),
            quest(&owner.id, "play-units", "removed", 0, day_end),
            quest(&owner.id, "play-traps", "completed", 0, day_start + 1),
            launch("play-cards", "removed", day_start + 2),
            quest(&other.id, "win-games", "removed", 0, day_start + 3),
        ] {
            assert!(q!(harness, economy_quests_change(&grant)));
        }
        let count = |profile_id: &str, window: (i64, i64)| {
            let profile_id = profile_id.to_string();
            async move { q!(harness, economy_quests_removed_count(&profile_id, window.0, window.1)) }
        };
        assert_eq!(count(&owner.id, (day_start, day_end)).await, 2);
        assert_eq!(count(&owner.id, (day_end, day_end + 1)).await, 1);
        assert_eq!(count(&owner.id, (day_start + 1, day_end - 1)).await, 0);
        assert_eq!(count(&other.id, (day_start, day_end)).await, 1);
    }

    /// R1483000: a profile's open seeds are its own unclaimed ones issued at or after the time given;
    /// a settled or lapsed seed does not count (R3500001: an unsettled claim counts).
    async fn r1483000_open_practice_seed_count_excludes_settled_expired_and_other_accounts(
        harness: &StoreHarness,
    ) {
        let [owner, other] = pending_profiles(harness).await;
        let now = harness.now();
        let seed = |name: &str, profile_id: &str, issued_at: i64| -> PracticeSeed {
            from(json!({
                "seed": name, "profileId": profile_id, "issuedAt": issued_at, "claimedAt": null,
                "setup": {
                    "difficulty": "easy", "humanSeat": "p1", "deck": { "kind": "random", "lean": null },
                    "lastBoard": [], "catalogVersion": "v-contract",
                },
            }))
        };
        for held in [
            seed("seed-open-new", &owner.id, now),
            seed("seed-open-old", &owner.id, now - 5),
            seed("seed-claimed", &owner.id, now),
            seed("seed-lapsed", &owner.id, now - 1000),
            seed("seed-theirs", &other.id, now),
        ] {
            q!(harness, economy_practice_seed_insert(&held));
        }
        let claim = practice_claim();
        assert!(q!(harness, economy_practice_seed_claim(&owner.id, "seed-claimed", now + 1, &claim)));
        assert!(q!(
            harness,
            economy_practice_seed_settle(&owner.id, "seed-claimed", PracticeOutcome::Paid, now + 2)
        ));
        let open = |profile_id: &str, since: i64| {
            let profile_id = profile_id.to_string();
            async move { q!(harness, economy_practice_seeds_open(&profile_id, since)) }
        };
        assert_eq!(open(&owner.id, now - 100).await, 2);
        assert_eq!(open(&owner.id, now - 5).await, 2, "a seed issued at the time counts");
        assert_eq!(open(&owner.id, now).await, 1);
        assert_eq!(open(&owner.id, now + 1).await, 0);
        assert_eq!(open(&other.id, now - 100).await, 1);
    }

    /// R3500001: a claimed, unsettled seed counts toward the open seeds, so a claim waiting for its
    /// check keeps its place (`PRACTICE_SEEDS_OPEN_MAX` refuse another seed); a settle frees it, and
    /// a claim whose settle never came stops counting when its seed lapses. Another profile's never count.
    async fn r3500001_a_claimed_unsettled_practice_seed_counts_until_it_settles_or_lapses(
        harness: &StoreHarness,
    ) {
        let [owner, other] = pending_profiles(harness).await;
        let now = harness.now();
        let seed = |name: &str, profile_id: &str, issued_at: i64| -> PracticeSeed {
            from(json!({
                "seed": name, "profileId": profile_id, "issuedAt": issued_at, "claimedAt": null,
                "setup": {
                    "difficulty": "easy", "humanSeat": "p1", "deck": { "kind": "random", "lean": null },
                    "lastBoard": [], "catalogVersion": "v-contract",
                },
            }))
        };
        for held in [
            seed("seed-a", &owner.id, now),
            seed("seed-b", &owner.id, now),
            seed("seed-c", &owner.id, now),
            seed("seed-lapsed", &owner.id, now - 1000),
            seed("seed-theirs", &other.id, now),
        ] {
            q!(harness, economy_practice_seed_insert(&held));
        }
        let claim = practice_claim();
        for (profile_id, name) in [
            (&owner.id, "seed-a"),
            (&owner.id, "seed-b"),
            (&owner.id, "seed-c"),
            (&owner.id, "seed-lapsed"),
            (&other.id, "seed-theirs"),
        ] {
            assert!(q!(harness, economy_practice_seed_claim(profile_id, name, now + 1, &claim)));
        }
        let open = |profile_id: &str, since: i64| {
            let profile_id = profile_id.to_string();
            async move { q!(harness, economy_practice_seeds_open(&profile_id, since)) }
        };
        let settle = |profile_id: &str, name: &str, outcome: PracticeOutcome| {
            let (profile_id, name) = (profile_id.to_string(), name.to_string());
            async move {
                assert!(
                    q!(harness, economy_practice_seed_settle(&profile_id, &name, outcome, now + 2)),
                    "{name} settles"
                );
            }
        };

        assert_eq!(open(&owner.id, now - 100).await, 3);
        assert!(open(&owner.id, now - 100).await >= PRACTICE_SEEDS_OPEN_MAX);
        assert_eq!(open(&owner.id, now - 2000).await, 4);
        assert_eq!(open(&other.id, now - 100).await, 1);

        settle(&owner.id, "seed-a", PracticeOutcome::Paid).await;
        assert_eq!(open(&owner.id, now - 100).await, 2);
        settle(&owner.id, "seed-b", PracticeOutcome::Refused).await;
        assert_eq!(open(&owner.id, now - 100).await, 1);
        settle(&owner.id, "seed-lapsed", PracticeOutcome::Paid).await;
        assert_eq!(open(&owner.id, now - 100).await, 1);
        assert_eq!(open(&owner.id, now - 2000).await, 1);

        q!(harness, economy_practice_seed_insert(&seed("seed-d", &owner.id, now)));
        assert_eq!(open(&owner.id, now - 100).await, 2);
        assert_eq!(open(&other.id, now - 100).await, 1, "another profile's unsettled claim stays its own");
    }

    /// R2379000: a release deletes the owner's unclaimed seed alone: another profile's release, the
    /// owner's of a claimed or never-issued one, and a second release answer false and change nothing.
    async fn r2379000_a_practice_seed_release_deletes_only_the_owners_unclaimed_seed(harness: &StoreHarness) {
        let [owner, other] = pending_profiles(harness).await;
        let card_id = must(harness.playable_ids.first().cloned(), "a card");
        let now = harness.now();
        let seed = |name: &str| -> PracticeSeed {
            from(json!({
                "seed": name, "profileId": owner.id, "issuedAt": now, "claimedAt": null,
                "setup": {
                    "difficulty": "hard", "humanSeat": "p2", "deck": { "kind": "random", "lean": "newest" },
                    "lastBoard": [{ "defId": card_id, "radiant": true }], "catalogVersion": "v-contract",
                },
            }))
        };
        let (open, claimed) = (seed("seed-open"), seed("seed-claimed"));
        let claim = practice_claim();
        q!(harness, economy_practice_seed_insert(&open));
        q!(harness, economy_practice_seed_insert(&claimed));
        assert!(q!(harness, economy_practice_seed_claim(&owner.id, "seed-claimed", now + 1, &claim)));

        assert!(!q!(harness, economy_practice_seed_release(&other.id, "seed-open")));
        assert_eq!(q!(harness, economy_practice_seed_get(&owner.id, "seed-open")), Some(open.clone()));
        assert!(!q!(harness, economy_practice_seed_release(&owner.id, "seed-claimed")));
        assert_eq!(
            q!(harness, economy_practice_seed_get(&owner.id, "seed-claimed")),
            Some(PracticeSeed { claimed_at: Some(now + 1), claim: Some(claim.clone()), ..claimed.clone() })
        );
        assert!(!q!(harness, economy_practice_seed_release(&owner.id, "seed-never")));

        assert!(q!(harness, economy_practice_seed_release(&owner.id, "seed-open")));
        assert_eq!(q!(harness, economy_practice_seed_get(&owner.id, "seed-open")), None);
        assert!(!q!(harness, economy_practice_seed_release(&owner.id, "seed-open")));
    }

    async fn r2422000_a_practice_claim_is_kept_until_it_settles_once(harness: &StoreHarness) {
        let [owner, other] = pending_profiles(harness).await;
        let now = harness.now();
        let claim = practice_claim();
        let seed = |name: &str, profile_id: &str, claimed_at: Option<i64>| -> PracticeSeed {
            from(json!({
                "seed": name, "profileId": profile_id, "issuedAt": now - 100, "claimedAt": claimed_at,
                "setup": {
                    "difficulty": "easy", "humanSeat": "p1", "deck": { "kind": "random", "lean": null },
                    "lastBoard": [], "catalogVersion": "v-contract",
                },
            }))
        };
        for held in [
            seed("seed-mine", &owner.id, None),
            seed("seed-open", &owner.id, None),
            seed("seed-legacy", &owner.id, Some(now - 50)),
            seed("seed-theirs", &other.id, None),
        ] {
            q!(harness, economy_practice_seed_insert(&held));
        }
        assert!(q!(harness, economy_practice_seed_claim(&owner.id, "seed-mine", now - 20, &claim)));
        assert!(q!(harness, economy_practice_seed_claim(&other.id, "seed-theirs", now - 10, &claim)));
        let unsettled = |claimed_before: i64| async move {
            q!(harness, economy_practice_seeds_unsettled(claimed_before))
                .into_iter()
                .map(|held| (held.seed, held.profile_id, held.claim))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            unsettled(now).await,
            vec![
                ("seed-mine".to_string(), owner.id.clone(), Some(claim.clone())),
                ("seed-theirs".to_string(), other.id.clone(), Some(claim.clone())),
            ]
        );
        assert_eq!(
            unsettled(now - 10).await,
            vec![("seed-mine".to_string(), owner.id.clone(), Some(claim.clone()))],
            "a claim made at the time is not before it"
        );

        let paid = PracticeOutcome::Paid;
        assert!(!q!(harness, economy_practice_seed_settle(&other.id, "seed-mine", paid, now)));
        assert!(!q!(harness, economy_practice_seed_settle(&owner.id, "seed-open", paid, now)));
        q!(harness, economy_practice_seeds_prune(&owner.id, now));
        let held = |name: &'static str| {
            let profile_id = owner.id.clone();
            async move { q!(harness, economy_practice_seed_get(&profile_id, name)) }
        };
        assert_eq!(
            held("seed-mine").await.map(|held| (held.claim, held.settled)),
            Some((Some(claim.clone()), None)),
            "{}: the prune keeps an unsettled claim",
            harness.name
        );
        assert_eq!(held("seed-legacy").await, None);
        assert_eq!(held("seed-open").await, None);

        {
            let mut t = harness.db.begin(None).await.expect("begin");
            assert!(
                t.economy_practice_seed_settle(&owner.id, "seed-mine", paid, now)
                    .await
                    .unwrap_or_else(|error| panic!("{}: the settle: {error}", harness.name))
            );
            // Dropped without a commit: the rollback takes the mark with it.
        }
        assert_eq!(held("seed-mine").await.and_then(|held| held.settled), None);

        // Two settles at once, each paying only when it marked the seed: one pays.
        let settle = |at: i64| {
            let profile_id = owner.id.clone();
            async move {
                let mut t = harness.db.begin(None).await.expect("begin");
                let marked = t
                    .economy_practice_seed_settle(&profile_id, "seed-mine", paid, at)
                    .await
                    .unwrap_or_else(|error| panic!("{}: the settle: {error}", harness.name));
                if marked {
                    t.economy_jlore_grant(&jlore(&profile_id, 10, "game", false, at))
                        .await
                        .unwrap_or_else(|error| panic!("{}: the pay: {error}", harness.name));
                }
                t.commit().await.expect("commit");
                marked
            }
        };
        let (first, second) = tokio::join!(settle(now + 1), settle(now + 2));
        assert!(first != second, "{}: exactly one settle marks the seed ({first}, {second})", harness.name);
        let ledger = q!(harness, economy_ledger_get(&owner.id));
        assert_eq!(ledger.jlore.iter().map(|grant| grant.delta).collect::<Vec<_>>(), vec![10]);
        let at = if first { now + 1 } else { now + 2 };
        let settled = must(held("seed-mine").await, "seed-mine");
        assert_eq!(
            (settled.claim, settled.settled),
            (None, Some(PracticeSettled { outcome: PracticeOutcome::Paid, at, answer: None }))
        );
        assert!(!q!(
            harness,
            economy_practice_seed_settle(&owner.id, "seed-mine", PracticeOutcome::Refused, now + 3)
        ));
        assert_eq!(
            unsettled(now + 100).await,
            vec![("seed-theirs".to_string(), other.id.clone(), Some(claim.clone()))]
        );

        q!(harness, economy_practice_seeds_prune(&owner.id, now));
        assert_eq!(held("seed-mine").await, None, "a settled claim goes with the prune");
    }

    /// R4317001: answers how many; keeps a later seed and an unsettled claim.
    async fn r4317001_the_practice_seeds_purge_deletes_every_accounts_lapsed_unclaimed_and_settled_seeds(
        harness: &StoreHarness,
    ) {
        let [owner, other] = pending_profiles(harness).await;
        let now = harness.now();
        let claim = practice_claim();
        let seed = |name: &str, profile_id: &str, issued_at: i64, claimed_at: Option<i64>| -> PracticeSeed {
            from(json!({
                "seed": name, "profileId": profile_id, "issuedAt": issued_at, "claimedAt": claimed_at,
                "setup": {
                    "difficulty": "easy", "humanSeat": "p1", "deck": { "kind": "random", "lean": null },
                    "lastBoard": [], "catalogVersion": "v-contract",
                },
            }))
        };
        for held in [
            seed("mine-open", &owner.id, now - 100, None),
            seed("mine-settled", &owner.id, now - 100, None),
            seed("mine-claimed", &owner.id, now - 100, None),
            seed("mine-legacy", &owner.id, now - 100, Some(now - 50)),
            seed("mine-fresh", &owner.id, now + 1, None),
            seed("theirs-open", &other.id, now - 100, None),
            seed("theirs-fresh", &other.id, now + 10, None),
        ] {
            q!(harness, economy_practice_seed_insert(&held));
        }
        for name in ["mine-settled", "mine-claimed"] {
            assert!(q!(harness, economy_practice_seed_claim(&owner.id, name, now - 20, &claim)));
        }
        assert!(q!(
            harness,
            economy_practice_seed_settle(&owner.id, "mine-settled", PracticeOutcome::Paid, now - 10)
        ));
        let held = |profile_id: &str, name: &'static str| {
            let profile_id = profile_id.to_string();
            async move { q!(harness, economy_practice_seed_get(&profile_id, name)).is_some() }
        };

        assert_eq!(
            q!(harness, economy_practice_seeds_purge(now)),
            4,
            "{}: mine-open, mine-settled, mine-legacy and theirs-open",
            harness.name
        );
        for name in ["mine-open", "mine-settled", "mine-legacy"] {
            assert!(!held(&owner.id, name).await, "{}: {name} is purged", harness.name);
        }
        assert!(
            !held(&other.id, "theirs-open").await,
            "{}: another account's seed is purged too",
            harness.name
        );
        for (profile_id, name) in
            [(&owner.id, "mine-claimed"), (&owner.id, "mine-fresh"), (&other.id, "theirs-fresh")]
        {
            assert!(held(profile_id, name).await, "{}: {name} stays", harness.name);
        }
        assert_eq!(q!(harness, economy_practice_seeds_purge(now)), 0);

        assert!(q!(
            harness,
            economy_practice_seed_settle(&owner.id, "mine-claimed", PracticeOutcome::Refused, now)
        ));
        assert_eq!(q!(harness, economy_practice_seeds_purge(now)), 1);
        assert!(!held(&owner.id, "mine-claimed").await);
        assert!(held(&owner.id, "mine-fresh").await);
        assert!(held(&other.id, "theirs-fresh").await);
    }

    /// R1301003: each gets it in turn, a rolled-back one lets it go, and it writes no row.
    async fn r1301003_the_economy_lock_is_taken_per_transaction(harness: &StoreHarness) {
        let profile = pending_profile(harness, None).await;
        let now = harness.now();
        let rolled_back: Result<(), String> = async {
            let mut t = harness.db.begin(None).await.map_err(|error| error.to_string())?;
            t.economy_lock_account(&profile.id).await.map_err(|error| error.to_string())?;
            t.economy_jlore_grant(&jlore(&profile.id, 100, "game", false, now))
                .await
                .map_err(|error| error.to_string())?;
            // `t` dropped without a commit: the rollback releases the lock.
            Err::<(), String>("the opening failed".to_string())
        }
        .await;
        assert!(must(rolled_back.err(), "the failure").contains("the opening failed"));
        for (delta, at) in [(30, now + 1), (20, now + 2)] {
            let mut t = harness.db.begin(None).await.expect("begin");
            t.economy_lock_account(&profile.id)
                .await
                .unwrap_or_else(|error| panic!("{}: the lock: {error}", harness.name));
            t.economy_jlore_grant(&jlore(&profile.id, delta, "game", false, at))
                .await
                .unwrap_or_else(|error| panic!("{}: the grant: {error}", harness.name));
            t.commit().await.expect("commit");
        }
        assert_eq!(q!(harness, economy_jlore_get(&profile.id)), 50);
        let ledger = q!(harness, economy_ledger_get(&profile.id));
        assert_eq!(ledger.jlore.iter().map(|grant| grant.delta).collect::<Vec<_>>(), vec![30, 20]);
        let mut rest = ledger;
        rest.jlore.clear();
        assert_eq!(rest, EconomyLedger::default());
    }

    /// R1827000: after migration 0057's grant none is owned (vanilla needs no row) until granted on no
    /// card, with a ledger row.
    async fn r1827000_a_new_account_owns_no_portrait_until_one_is_granted_on_no_card(harness: &StoreHarness) {
        let profile = active_profile(harness, None).await;
        let now = harness.now();
        assert_eq!(
            j(&q!(harness, economy_cosmetics_get(&profile.id))),
            json!({ "cards": [], "account": [] })
        );
        assert!(q!(harness, economy_cosmetics_grant(&cosmetic(&profile.id, None, "portrait-gary", 1, now))));
        assert!(!q!(harness, economy_cosmetics_grant(&cosmetic(&profile.id, None, "portrait-gary", 1, now))));
        assert_eq!(
            j(&q!(harness, economy_cosmetics_get(&profile.id))),
            json!({ "cards": [], "account": ["portrait-gary"] })
        );
        let ledger = q!(harness, economy_ledger_get(&profile.id));
        let rows: Vec<(Option<String>, String, i64)> = ledger
            .cosmetics
            .iter()
            .map(|row| (row.card_id.clone(), row.cosmetic_id.clone(), row.delta))
            .collect();
        assert_eq!(rows, vec![(None, "portrait-gary".to_string(), 1)]);
    }

    /// R2124000: the owner reads back route, hash, status and body; another account reads nothing and
    /// may reuse the key; a second write is refused; the sweep and a deleted account take keys.
    async fn r2124000_an_idempotency_key_keeps_one_answer_per_account_and_sweeps(harness: &StoreHarness) {
        let [owner, other] = pending_profiles(harness).await;
        let key = id();
        let now = harness.now();
        let row = |profile_id: &str, created_at: i64| -> IdempotencyRow {
            from(json!({
                "profileId": profile_id, "key": key, "route": "/api/packs/buy", "bodyHash": "ab".repeat(32),
                "status": 200, "body": { "pack": "Core", "jlore": 50, "unopened": 1, "nested": { "z": [1, 2] } },
                "createdAt": created_at,
            }))
        };
        let kept = row(&owner.id, now - 10);
        q!(harness, economy_idempotency_put(&kept));
        assert_eq!(q!(harness, economy_idempotency_get(&owner.id, &key)), Some(kept.clone()));
        assert_eq!(q!(harness, economy_idempotency_get(&other.id, &key)), None);
        assert_eq!(q!(harness, economy_idempotency_get(&owner.id, &id())), None);
        assert!(
            call!(harness, economy_idempotency_put(&kept)).is_err(),
            "{}: a second write of one key",
            harness.name
        );
        for refused in [
            IdempotencyRow { status: 404, ..row(&owner.id, now) },
            IdempotencyRow { body_hash: "AB".repeat(32), ..row(&owner.id, now) },
            IdempotencyRow { body_hash: "ab".repeat(31), ..row(&owner.id, now) },
        ] {
            let refused = IdempotencyRow { key: id(), ..refused };
            assert!(
                call!(harness, economy_idempotency_put(&refused)).is_err(),
                "{}: {refused:?}",
                harness.name
            );
        }
        let theirs = row(&other.id, now);
        q!(harness, economy_idempotency_put(&theirs));
        assert_eq!(q!(harness, economy_idempotency_get(&other.id, &key)), Some(theirs.clone()));

        let edge = IdempotencyRow { key: id(), ..row(&owner.id, now - 5) };
        q!(harness, economy_idempotency_put(&edge));

        assert_eq!(q!(harness, economy_idempotency_sweep(now - 5)), 1);
        assert_eq!(q!(harness, economy_idempotency_get(&owner.id, &key)), None);
        assert!(q!(harness, economy_idempotency_get(&other.id, &key)).is_some());
        assert_eq!(q!(harness, economy_idempotency_get(&owner.id, &edge.key)), Some(edge.clone()));
        assert_eq!(q!(harness, economy_idempotency_sweep(now - 5)), 0);

        assert!(q!(harness, profiles_remove(&other.id)));
        assert_eq!(q!(harness, economy_idempotency_get(&other.id, &key)), None);
    }

    /// R2875000: a repeat answers false and writes nothing; a non-slug id is refused; the reward's
    /// ledgers take the reason `news` (migration 0077); a deleted account takes its claims.
    async fn r2875000_a_news_claim_is_kept_once_per_account_and_entry(harness: &StoreHarness) {
        let [owner, other] = pending_profiles(harness).await;
        let now = harness.now();
        assert_eq!(q!(harness, economy_news_claims_get(&owner.id)), Vec::<String>::new());
        assert!(q!(harness, economy_news_claim(&owner.id, "patch-v0-5-11d", now)));
        assert!(!q!(harness, economy_news_claim(&owner.id, "patch-v0-5-11d", now + 1)));
        assert!(q!(harness, economy_news_claim(&owner.id, "an-alert", now + 2)));
        assert_eq!(
            q!(harness, economy_news_claims_get(&owner.id)),
            vec!["an-alert".to_string(), "patch-v0-5-11d".to_string()]
        );
        assert_eq!(q!(harness, economy_news_claims_get(&other.id)), Vec::<String>::new());
        assert!(q!(harness, economy_news_claim(&other.id, "patch-v0-5-11d", now)));
        for refused in ["Patch-V0", "", "9-lives", "a b"] {
            assert!(
                call!(harness, economy_news_claim(&owner.id, refused, now)).is_err(),
                "{}: {refused:?}",
                harness.name
            );
        }

        let news = JloreGrant {
            reference: Some("an-alert".to_string()),
            ..jlore(&owner.id, 20, "news", false, now)
        };
        assert_eq!(q!(harness, economy_jlore_grant(&news)), Some(20));
        let pack = InventoryGrant {
            reason: from(json!("news")),
            reference: Some("patch-v0-5-11d".to_string()),
            ..item(&owner.id, "global_pack", "", 1, now)
        };
        assert_eq!(q!(harness, economy_inventory_grant(&pack)), Some(1));
        let ledger = q!(harness, economy_ledger_get(&owner.id));
        assert_eq!(j(&ledger.jlore)[0]["reason"], json!("news"));
        assert_eq!(j(&ledger.inventory)[0]["reason"], json!("news"));

        assert!(q!(harness, profiles_remove(&other.id)));
        assert_eq!(q!(harness, economy_news_claims_get(&other.id)), Vec::<String>::new());
        assert_eq!(q!(harness, economy_news_claims_get(&owner.id)).len(), 2);
    }

    /// R3191000: claims answer the ids not held, in order; a duplicate or non-slug id is refused; one
    /// ledger row per grant, in order; a spend, a second account or a misfit key is refused, writing
    /// nothing; an empty batch writes nothing.
    async fn r3191000_batch_news_claims_and_payouts_write_what_one_at_a_time_would(harness: &StoreHarness) {
        let [owner, other] = pending_profiles(harness).await;
        let now = harness.now();
        let ids = |list: &[&str]| list.iter().map(|id| (*id).to_string()).collect::<Vec<String>>();

        assert!(q!(harness, economy_news_claim(&owner.id, "held", now)));
        assert_eq!(
            q!(harness, economy_news_claim_all(&owner.id, &ids(&["zeta", "held", "alpha"]), now + 1)),
            ids(&["zeta", "alpha"])
        );
        assert_eq!(
            q!(harness, economy_news_claim_all(&owner.id, &ids(&["zeta"]), now + 2)),
            Vec::<String>::new()
        );
        assert_eq!(q!(harness, economy_news_claim_all(&owner.id, &[], now + 2)), Vec::<String>::new());
        for refused in [ids(&["fine", "fine"]), ids(&["fine", "Not-A-Slug"])] {
            assert!(
                call!(harness, economy_news_claim_all(&owner.id, &refused, now)).is_err(),
                "{}: {refused:?}",
                harness.name
            );
        }
        assert_eq!(q!(harness, economy_news_claims_get(&owner.id)), ids(&["alpha", "held", "zeta"]));
        assert_eq!(q!(harness, economy_news_claims_get(&other.id)), Vec::<String>::new());

        let news_jlore = |delta: i64, reference: &str, at: i64| JloreGrant {
            reference: Some(reference.to_string()),
            ..jlore(&owner.id, delta, "news", false, at)
        };
        q!(harness, economy_jlore_grant_all(&[news_jlore(20, "a", now), news_jlore(30, "b", now + 1)]));
        q!(harness, economy_jlore_grant_all(&[news_jlore(5, "c", now + 2)]));
        q!(harness, economy_jlore_grant_all(&[]));
        assert_eq!(q!(harness, economy_jlore_get(&owner.id)), 55);

        let news_item = |name: &str, key: &str, delta: i64, reference: &str| InventoryGrant {
            reason: from(json!("news")),
            reference: Some(reference.to_string()),
            ..item(&owner.id, name, key, delta, now)
        };
        q!(
            harness,
            economy_inventory_grant_all(&[
                news_item("global_pack", "", 1, "d"),
                news_item("cosmetic_token", "Epic", 1, "e"),
                news_item("global_pack", "", 2, "f"),
            ])
        );
        q!(harness, economy_inventory_grant_all(&[news_item("global_pack", "", 1, "g")]));
        q!(harness, economy_inventory_grant_all(&[]));
        assert_eq!(
            j(&q!(harness, economy_inventory_get(&owner.id))),
            json!([
                { "item": "cosmetic_token", "key": "Epic", "count": 1 },
                { "item": "global_pack", "key": "", "count": 4 },
            ])
        );
        let ledger = q!(harness, economy_ledger_get(&owner.id));
        let rows = |refs: Vec<(Option<String>, i64)>| refs;
        assert_eq!(
            rows(ledger.jlore.iter().map(|row| (row.reference.clone(), row.delta)).collect()),
            [("a", 20), ("b", 30), ("c", 5)].map(|(id, delta)| (Some(id.to_string()), delta))
        );
        assert_eq!(
            rows(ledger.inventory.iter().map(|row| (row.reference.clone(), row.delta)).collect()),
            [("d", 1), ("e", 1), ("f", 2), ("g", 1)].map(|(id, delta)| (Some(id.to_string()), delta))
        );
        assert!(ledger.jlore.iter().all(|row| j(&row.reason) == json!("news")));
        assert!(ledger.inventory.iter().all(|row| j(&row.reason) == json!("news")));

        let before = economy_of(harness, &owner.id).await;
        let theirs = JloreGrant { profile_id: other.id.clone(), ..news_jlore(10, "h", now) };
        for (what, refused) in [
            ("a spend", vec![news_jlore(10, "h", now), news_jlore(-1, "i", now)]),
            ("two accounts", vec![news_jlore(10, "h", now), theirs]),
        ] {
            assert!(call!(harness, economy_jlore_grant_all(&refused)).is_err(), "{}: {what}", harness.name);
        }
        for (what, refused) in [
            ("a spend", news_item("global_pack", "", -1, "j")),
            ("a key the item does not take", news_item("global_pack", "Core", 1, "k")),
        ] {
            assert!(
                call!(
                    harness,
                    economy_inventory_grant_all(&[news_item("card_token", "", 1, "l"), refused.clone()])
                )
                .is_err(),
                "{}: {what}",
                harness.name
            );
        }
        assert_eq!(economy_of(harness, &owner.id).await, before, "a refused batch writes nothing");
        assert_eq!(q!(harness, economy_jlore_get(&other.id)), 0);
    }

    /// R3212000: each grant writes its ledger row; a count going below 0 where its grant falls, or a
    /// cosmetic already owned, answers false and writes nothing; a cosmetic listed twice, a clear, a
    /// grant of 0 and a second account are refused.
    async fn r3212000_batch_writes_with_spends_write_what_one_at_a_time_would(harness: &StoreHarness) {
        let [owner, other] = pending_profiles(harness).await;
        let now = harness.now();
        let card = must(harness.playable_ids.first().cloned(), "a card");
        let second = must(harness.playable_ids.get(1).cloned(), "a second card");
        let tagged = |name: &str, key: &str, delta: i64, reference: &str| InventoryGrant {
            reference: Some(reference.to_string()),
            ..item(&owner.id, name, key, delta, now)
        };

        q!(harness, economy_inventory_grant(&tagged("set_pack", "Core", 3, "bought")));
        assert!(q!(
            harness,
            economy_inventory_write_all(&[
                tagged("set_pack", "Core", -1, "a"),
                tagged("card_token", "", 2, "b"),
                tagged("set_pack", "Core", -1, "c"),
                tagged("global_pack", "", 1, "d"),
            ])
        ));
        assert_eq!(
            j(&q!(harness, economy_inventory_get(&owner.id))),
            json!([
                { "item": "card_token", "key": "", "count": 2 },
                { "item": "global_pack", "key": "", "count": 1 },
                { "item": "set_pack", "key": "Core", "count": 1 },
            ])
        );
        q!(harness, economy_counters_grant(&counter(&owner.id, "pity_epic", "", 2, now)));
        assert!(q!(
            harness,
            economy_counters_write_all(&[
                counter(&owner.id, "pity_epic", "", -2, now),
                counter(&owner.id, "card_token_bar", "", 5, now),
                counter(&owner.id, "pity_epic", "", 1, now),
            ])
        ));
        assert_eq!(
            j(&q!(harness, economy_counters_get(&owner.id))),
            json!([
                { "counter": "card_token_bar", "pack": "", "value": 5 },
                { "counter": "pity_epic", "pack": "", "value": 1 },
            ])
        );
        assert!(q!(
            harness,
            economy_cosmetics_grant_all(&[
                cosmetic(&owner.id, Some(&card), FOIL_COSMETIC, 1, now),
                cosmetic(&owner.id, None, BOARD_COSMETIC, 1, now),
            ])
        ));
        assert_eq!(
            j(&q!(harness, economy_cosmetics_get(&owner.id))),
            json!({ "cards": [{ "cardId": card, "cosmeticId": FOIL_COSMETIC }], "account": [BOARD_COSMETIC] })
        );
        for empty in [
            q!(harness, economy_inventory_write_all(&[])),
            q!(harness, economy_counters_write_all(&[])),
            q!(harness, economy_cosmetics_grant_all(&[])),
        ] {
            assert!(empty, "{}: an empty batch fits", harness.name);
        }
        let ledger = q!(harness, economy_ledger_get(&owner.id));
        assert_eq!(
            ledger.inventory.iter().map(|row| (row.reference.clone(), row.delta)).collect::<Vec<_>>(),
            [("bought", 3), ("a", -1), ("b", 2), ("c", -1), ("d", 1)]
                .map(|(reference, delta)| (Some(reference.to_string()), delta))
        );
        assert_eq!(ledger.counters.iter().map(|row| row.delta).collect::<Vec<_>>(), [2, -2, 5, 1]);
        assert_eq!(ledger.cosmetics.len(), 2);

        let before = economy_of(harness, &owner.id).await;
        for (what, fits) in [
            (
                "two spends of one pack held",
                q!(
                    harness,
                    economy_inventory_write_all(&[
                        tagged("card_token", "", 1, "e"),
                        tagged("set_pack", "Core", -1, "f"),
                        tagged("set_pack", "Core", -1, "g"),
                    ])
                ),
            ),
            (
                "a spend before the grant that covers it",
                q!(
                    harness,
                    economy_inventory_write_all(&[
                        tagged("global_pack", "", -2, "h"),
                        tagged("global_pack", "", 5, "i"),
                    ])
                ),
            ),
            (
                "a counter below 0",
                q!(
                    harness,
                    economy_counters_write_all(&[
                        counter(&owner.id, "pity_mythic", "", 1, now),
                        counter(&owner.id, "card_token_bar", "", -6, now),
                    ])
                ),
            ),
            (
                "a cosmetic owned already",
                q!(
                    harness,
                    economy_cosmetics_grant_all(&[
                        cosmetic(&owner.id, Some(&second), FOIL_COSMETIC, 1, now),
                        cosmetic(&owner.id, Some(&card), FOIL_COSMETIC, 1, now),
                    ])
                ),
            ),
        ] {
            assert!(!fits, "{}: {what}", harness.name);
            assert_eq!(economy_of(harness, &owner.id).await, before, "{}: {what}", harness.name);
        }
        let theirs = InventoryGrant { profile_id: other.id.clone(), ..tagged("card_token", "", 1, "j") };
        for (what, refused) in [
            (
                "two accounts' inventory",
                call!(
                    harness,
                    economy_inventory_write_all(&[tagged("card_token", "", 1, "k"), theirs.clone()])
                )
                .is_err(),
            ),
            (
                "a grant of 0",
                call!(harness, economy_inventory_write_all(&[tagged("card_token", "", 0, "l")])).is_err(),
            ),
            (
                "two accounts' counters",
                call!(
                    harness,
                    economy_counters_write_all(&[
                        counter(&owner.id, "pity_mythic", "", 1, now),
                        counter(&other.id, "pity_mythic", "", 1, now),
                    ])
                )
                .is_err(),
            ),
            (
                "a cosmetic listed twice",
                call!(
                    harness,
                    economy_cosmetics_grant_all(&[
                        cosmetic(&owner.id, Some(&second), FOIL_COSMETIC, 1, now),
                        cosmetic(&owner.id, Some(&second), FOIL_COSMETIC, 1, now),
                    ])
                )
                .is_err(),
            ),
            (
                "a clear",
                call!(
                    harness,
                    economy_cosmetics_grant_all(&[cosmetic(&owner.id, Some(&card), FOIL_COSMETIC, -1, now),])
                )
                .is_err(),
            ),
            (
                "two accounts' cosmetics",
                call!(
                    harness,
                    economy_cosmetics_grant_all(&[
                        cosmetic(&owner.id, Some(&second), FOIL_COSMETIC, 1, now),
                        cosmetic(&other.id, Some(&second), FOIL_COSMETIC, 1, now),
                    ])
                )
                .is_err(),
            ),
        ] {
            assert!(refused, "{}: {what}", harness.name);
        }
        assert_eq!(economy_of(harness, &owner.id).await, before, "a refused batch writes nothing");
        assert_eq!(economy_of(harness, &other.id).await, no_economy());
    }

    /// R1300000: `economy_cosmetics_clear_all` against a second account cleared one grant at a time. A
    /// pair not owned answers false and writes nothing; an own, a pair listed twice and a second account
    /// are refused.
    async fn r1300000_a_batch_clear_writes_what_one_clear_at_a_time_would(harness: &StoreHarness) {
        let [batch, single] = pending_profiles(harness).await;
        let now = harness.now();
        let card = must(harness.playable_ids.first().cloned(), "a card");
        let second = must(harness.playable_ids.get(1).cloned(), "a second card");
        for owner in [&batch.id, &single.id] {
            for (card_id, cosmetic_id) in [
                (Some(card.as_str()), FOIL_COSMETIC),
                (Some(second.as_str()), FOIL_COSMETIC),
                (None, BOARD_COSMETIC),
            ] {
                let grant = cosmetic(owner, card_id, cosmetic_id, 1, now);
                assert!(q!(harness, economy_cosmetics_grant(&grant)));
            }
        }
        // The account's first, then a card's: the ledger takes them as listed, not as they are held.
        let cleared = |owner: &str| {
            [
                cosmetic(owner, None, BOARD_COSMETIC, -1, now + 1),
                cosmetic(owner, Some(&second), FOIL_COSMETIC, -1, now + 1),
            ]
        };

        let theirs = economy_of(harness, &single.id).await;
        assert!(q!(harness, economy_cosmetics_clear_all(&cleared(&batch.id))));
        assert_eq!(economy_of(harness, &single.id).await, theirs, "another account keeps the same cosmetics");
        for grant in cleared(&single.id) {
            assert!(q!(harness, economy_cosmetics_grant(&grant)));
        }
        assert_eq!(holdings_of(harness, &batch.id).await, holdings_of(harness, &single.id).await);
        assert_eq!(
            j(&q!(harness, economy_cosmetics_get(&batch.id))),
            json!({ "cards": [{ "cardId": card, "cosmeticId": FOIL_COSMETIC }], "account": [] })
        );
        assert!(q!(harness, economy_cosmetics_clear_all(&[])), "{}: an empty batch", harness.name);

        let before = economy_of(harness, &batch.id).await;
        let held = cosmetic(&batch.id, Some(&card), FOIL_COSMETIC, -1, now);
        for (what, unheld) in [
            ("a card cosmetic", cosmetic(&batch.id, Some(&second), FOIL_COSMETIC, -1, now)),
            ("an account cosmetic", cosmetic(&batch.id, None, BOARD_COSMETIC, -1, now)),
        ] {
            assert!(
                !q!(harness, economy_cosmetics_clear_all(&[held.clone(), unheld])),
                "{}: {what} not owned",
                harness.name
            );
            assert_eq!(economy_of(harness, &batch.id).await, before, "{}: {what}", harness.name);
        }
        for (what, grants) in [
            ("an own", vec![cosmetic(&batch.id, Some(&second), FOIL_COSMETIC, 1, now)]),
            ("a pair listed twice", vec![held.clone(), held.clone()]),
            ("two accounts", vec![held.clone(), cosmetic(&single.id, Some(&card), FOIL_COSMETIC, -1, now)]),
        ] {
            assert!(
                call!(harness, economy_cosmetics_clear_all(&grants)).is_err(),
                "{}: {what}",
                harness.name
            );
        }
        assert_eq!(economy_of(harness, &batch.id).await, before, "a refused batch writes nothing");
    }

    /// R3212000: a batch of thousands of pairs is owned whole and cleared whole, each way writing its
    /// ledger rows in the order listed.
    async fn r3212000_a_large_batch_of_cosmetics_is_owned_and_cleared_whole(harness: &StoreHarness) {
        let [owner, other] = pending_profiles(harness).await;
        let now = harness.now();
        let foils: Vec<String> = bulk_cosmetic_ids().into_iter().chain([FOIL_COSMETIC.to_string()]).collect();
        // Backwards from the order the holdings read in, so the ledger's order is the batch's own.
        let mut pairs: Vec<(Option<&str>, &str)> = harness
            .playable_ids
            .iter()
            .rev()
            .flat_map(|card| foils.iter().map(|foil| (Some(card.as_str()), foil.as_str())))
            .collect();
        pairs.push((None, BOARD_COSMETIC));
        let grants = |delta: i64| -> Vec<CosmeticGrant> {
            pairs
                .iter()
                .map(|&(card_id, cosmetic_id)| cosmetic(&owner.id, card_id, cosmetic_id, delta, now))
                .collect()
        };
        let kept = cosmetic(&other.id, pairs[0].0, pairs[0].1, 1, now);
        assert!(q!(harness, economy_cosmetics_grant(&kept)));

        assert!(q!(harness, economy_cosmetics_grant_all(&grants(1))));
        let held = q!(harness, economy_cosmetics_get(&owner.id));
        assert_eq!(held.cards.len(), pairs.len() - 1);
        assert_eq!(held.account, [BOARD_COSMETIC]);

        assert!(q!(harness, economy_cosmetics_clear_all(&grants(-1))));
        assert_eq!(j(&q!(harness, economy_cosmetics_get(&owner.id))), json!({ "cards": [], "account": [] }));
        let rows = q!(harness, economy_ledger_get(&owner.id)).cosmetics;
        let listed: Vec<CosmeticGrant> = grants(1).into_iter().chain(grants(-1)).collect();
        assert_eq!(rows.len(), listed.len());
        let differs = rows.iter().zip(&listed).position(|(row, grant)| row != grant);
        assert_eq!(differs, None, "{}: the ledger, row for row", harness.name);
        let theirs = q!(harness, economy_cosmetics_get(&other.id));
        assert_eq!(theirs.cards.len(), 1, "{}: another account keeps its own", harness.name);
    }

    /// Its id written as `ID`, so two accounts compare.
    async fn holdings_of(harness: &StoreHarness, profile_id: &str) -> String {
        json!({
            "economy": economy_of(harness, profile_id).await,
            "collection": j(&q!(harness, collection_get(profile_id))),
        })
        .to_string()
        .replace(profile_id, "ID")
    }

    /// R3212000: `open_packs_in` against `open_pack_in` from the same seeds and records. More seeds
    /// than packs held is refused, writing nothing.
    async fn r3212000_open_all_of_n_writes_what_n_openings_one_at_a_time_write(harness: &StoreHarness) {
        use jackioh_engine::SetName;
        use jackioh_engine::wire::PrintedRarity;
        use jackioh_server::cosmetics::{Cosmetic, CosmeticKind, CosmeticRarity};
        use jackioh_server::economy::packs::{open_pack_in, open_packs_in};
        use jackioh_shared::economy::open::PackInputs;
        use jackioh_shared::economy::roll::{PackKind, PoolCard, SlotGrant};

        let fixture = |id: &str, kind: CosmeticKind, rarity: CosmeticRarity| Cosmetic {
            id: id.to_string(),
            kind,
            name: id.to_string(),
            rarity,
            default: false,
            starter: false,
            chase: rarity.is_chase(),
            jlorious: false,
            card: None,
            offer: Vec::new(),
            level: None,
            track: None,
            track_level: None,
        };
        let rarities = [
            PrintedRarity::Common,
            PrintedRarity::Common,
            PrintedRarity::Rare,
            PrintedRarity::Rare,
            PrintedRarity::Epic,
            PrintedRarity::Legendary,
        ];
        let inputs = PackInputs {
            pack: PackKind::Set(SetName::Core),
            pool: harness
                .playable_ids
                .iter()
                .zip(rarities)
                .map(|(id, rarity)| PoolCard { id: id.clone(), rarity })
                .collect(),
            registry: vec![
                fixture(FOIL_COSMETIC, CosmeticKind::Foil, CosmeticRarity::Rare),
                fixture(BOARD_COSMETIC, CosmeticKind::Table, CosmeticRarity::Epic),
            ],
            catalog: CATALOG_VERSION.to_string(),
        };
        let packs = 6;
        let [one, all, short] = pending_profiles(harness).await;
        let at = harness.now();
        for profile in [&one, &all, &short] {
            q!(
                harness,
                economy_inventory_grant(&InventoryGrant {
                    reason: from(json!("pack_purchase")),
                    reference: None,
                    ..item(&profile.id, "set_pack", "Core", packs, at)
                })
            );
        }
        let seeds: Vec<String> = (0..packs).map(|n| format!("r3212000-{n}")).collect();

        let mut opened = Vec::new();
        for seed in &seeds {
            opened.push(q!(harness, t => async {
                t.economy_lock_account(&one.id).await?;
                open_pack_in(&mut t, &one.id, &inputs, seed, at).await
            }));
        }
        let batch = q!(harness, t => async {
            t.economy_lock_account(&all.id).await?;
            open_packs_in(&mut t, &all.id, &inputs, &seeds, at).await
        });
        assert_eq!(batch, opened, "{}", harness.name);
        let slots: Vec<_> = opened.iter().flat_map(|opened| &opened.slots).collect();
        assert!(slots.iter().any(|slot| slot.grant == SlotGrant::Card));
        assert!(slots.iter().any(|slot| matches!(slot.grant, SlotGrant::Cosmetic { .. })));
        assert!(slots.iter().any(|slot| matches!(slot.grant, SlotGrant::Bars { .. })));
        assert_eq!(opened.last().map(|opened| opened.unopened), Some(0));
        assert_eq!(
            holdings_of(harness, &all.id).await,
            holdings_of(harness, &one.id).await,
            "{}",
            harness.name
        );

        let before = holdings_of(harness, &short.id).await;
        let more: Vec<String> = (0..=packs).map(|n| format!("r3212000-{n}")).collect();
        assert!(
            call!(harness, t => async {
                t.economy_lock_account(&short.id).await?;
                open_packs_in(&mut t, &short.id, &inputs, &more, at).await
            })
            .is_err(),
            "{}",
            harness.name
        );
        assert_eq!(holdings_of(harness, &short.id).await, before, "{}", harness.name);
    }

    /// #2884, migration 0078: on Postgres every bucket taken, by the outcome check too; a rolled-back
    /// count adds nothing; oldest day first, outcomes in byte order.
    async fn practice_claims_count_once_per_bucket_and_utc_day(harness: &StoreHarness) {
        let day = 86_400_000_i64;
        assert_eq!(q!(harness, economy_practice_claim_counts()), Vec::new());
        for bucket in ClaimBucket::ALL {
            q!(harness, economy_practice_claim_count(*bucket, 10 * day));
        }
        q!(harness, economy_practice_claim_count(ClaimBucket::Paid, 11 * day - 1));
        q!(harness, economy_practice_claim_count(ClaimBucket::Refused(ClaimRefusal::Expired), 11 * day));
        {
            let mut t = harness.db.begin(None).await.expect("begin");
            t.economy_practice_claim_count(ClaimBucket::Paid, 10 * day)
                .await
                .unwrap_or_else(|error| panic!("{}: the count: {error}", harness.name));
        }
        let row = |day: &str, outcome: &str, count: i64| PracticeClaimCount {
            day: day.to_string(),
            outcome: outcome.to_string(),
            count,
        };
        assert_eq!(
            q!(harness, economy_practice_claim_counts()),
            vec![
                row("1970-01-11", "already_claimed", 1),
                row("1970-01-11", "does_not_fold", 1),
                row("1970-01-11", "economy_off", 1),
                row("1970-01-11", "expired", 1),
                row("1970-01-11", "not_finished", 1),
                row("1970-01-11", "paid", 2),
                row("1970-01-11", "result_mismatch", 1),
                row("1970-01-11", "unknown_seed", 1),
                row("1970-01-11", "voided", 1),
                row("1970-01-12", "expired", 1),
            ],
            "{}",
            harness.name
        );
    }

    fn proficiency(card_id: &str, plays: i64, level: i64, stamp: Option<i64>) -> CardProficiency {
        CardProficiency { card_id: card_id.to_string(), plays, level, stamp }
    }

    /// R3013000: by card (`collate "C"`); what migration 0081's checks refuse (non-slug id, no play,
    /// level past the curve, repeated card) writes nothing; a deleted account takes its rows.
    async fn r3013000_proficiency_rows_are_the_accounts_own_and_go_with_it(harness: &StoreHarness) {
        let [owner, other] = pending_profiles(harness).await;
        let now = harness.now();
        assert_eq!(q!(harness, economy_card_proficiency_get(&owner.id)), Vec::new());
        q!(
            harness,
            economy_card_proficiency_put(
                &owner.id,
                &[proficiency("core-009", 2, 0, None), proficiency("core-008", 3, 1, None)],
                now
            )
        );
        q!(
            harness,
            economy_card_proficiency_put(&owner.id, &[proficiency("core-009", 15, 2, None)], now + 1)
        );
        assert_eq!(
            q!(harness, economy_card_proficiency_get(&owner.id)),
            vec![proficiency("core-008", 3, 1, None), proficiency("core-009", 15, 2, None)]
        );
        assert_eq!(q!(harness, economy_card_proficiency_get(&other.id)), Vec::new());
        let top = i64::try_from(PROFICIENCY_LEVELS).expect("a few levels");
        for refused in [
            vec![proficiency("Core-008", 3, 1, None)],
            vec![proficiency("", 3, 1, None)],
            vec![proficiency(&"a".repeat(41), 3, 1, None)],
            vec![proficiency("core-008", 0, 0, None)],
            vec![proficiency("core-008", 3, -1, None)],
            vec![proficiency("core-008", 3, top + 1, None)],
            vec![proficiency("core-001", 3, 1, None), proficiency("core-001", 4, 1, None)],
            vec![proficiency("core-001", 3, 1, None), proficiency("core-002", 0, 0, None)],
        ] {
            assert!(
                call!(harness, economy_card_proficiency_put(&owner.id, &refused, now)).is_err(),
                "{}: {refused:?}",
                harness.name
            );
        }
        assert_eq!(q!(harness, economy_card_proficiency_get(&owner.id)).len(), 2);
        q!(harness, economy_card_proficiency_put(&other.id, &[], now));
        q!(harness, economy_card_proficiency_put(&other.id, &[proficiency("core-008", 1, 0, None)], now));

        assert!(q!(harness, profiles_remove(&other.id)));
        assert_eq!(q!(harness, economy_card_proficiency_get(&other.id)), Vec::new());
        assert_eq!(q!(harness, economy_card_proficiency_get(&owner.id)).len(), 2);
    }

    fn fleet(profile_id: &str, change: [i64; 2], reason: &str, at: i64) -> FleetGrant {
        let [xp, levels] = change;
        from(json!({
            "profileId": profile_id, "xp": xp, "levels": levels, "reason": reason, "reference": "m-3335",
            "dev": reason == "dev", "at": at,
        }))
    }

    /// R3335001: starts at level 0; the day's XP is the account's own `game` rows in the window; a
    /// grant of nothing or of a reason migration 0086 refuses is refused, and one leaving no track
    /// (XP below zero, a level below 0 or past `FLEET_TRACK_LEVELS`) answers false.
    async fn r3335001_a_fleet_grant_moves_the_row_and_sums_by_day(harness: &StoreHarness) {
        let [owner, other] = pending_profiles(harness).await;
        let now = harness.now();
        let (from_ms, until_ms) = (now - 1000, now + 1000);
        let track = |xp: i64, level: i64, xp_today: i64| FleetTrack { xp, level, xp_today };
        assert_eq!(q!(harness, economy_fleet_get(&owner.id, from_ms, until_ms)), FleetTrack::default());
        assert!(q!(harness, economy_fleet_grant(&fleet(&owner.id, [100, 0], "game", now))));
        assert!(q!(harness, economy_fleet_grant(&fleet(&owner.id, [50, 0], "dev", now))));
        assert!(q!(harness, economy_fleet_grant(&fleet(&owner.id, [30, 0], "game", now - 5000))));
        assert!(q!(harness, economy_fleet_grant(&fleet(&owner.id, [0, 1], "game", now))));
        assert!(q!(harness, economy_fleet_grant(&fleet(&other.id, [70, 0], "game", now))));
        assert_eq!(q!(harness, economy_fleet_get(&owner.id, from_ms, until_ms)), track(180, 1, 100));
        assert_eq!(q!(harness, economy_fleet_get(&other.id, from_ms, until_ms)), track(70, 0, 70));
        let top = i64::from(FLEET_TRACK_LEVELS);
        for change in [[-181, 0], [0, -2], [0, top]] {
            assert!(
                !q!(harness, economy_fleet_grant(&fleet(&owner.id, change, "game", now))),
                "{}: {change:?}",
                harness.name
            );
        }
        assert!(call!(harness, economy_fleet_grant(&fleet(&owner.id, [0, 0], "game", now))).is_err());
        assert!(call!(harness, economy_fleet_grant(&fleet(&owner.id, [10, 0], "track", now))).is_err());
        assert_eq!(q!(harness, economy_fleet_get(&owner.id, from_ms, until_ms)), track(180, 1, 100));
        let ledger = q!(harness, economy_ledger_get(&owner.id));
        let rows: Vec<(i64, i64, EconomyReason, bool)> =
            ledger.fleet.iter().map(|row| (row.xp, row.levels, row.reason, row.dev)).collect();
        assert_eq!(
            rows,
            vec![
                (100, 0, EconomyReason::Game, false),
                (50, 0, EconomyReason::Dev, true),
                (30, 0, EconomyReason::Game, false),
                (0, 1, EconomyReason::Game, false),
            ]
        );
        assert!(ledger.fleet.iter().all(|row| row.reference.as_deref() == Some("m-3335")));

        assert!(q!(harness, profiles_remove(&other.id)));
        assert_eq!(q!(harness, economy_fleet_get(&other.id, from_ms, until_ms)), FleetTrack::default());
        assert_eq!(q!(harness, economy_ledger_get(&owner.id)).fleet.len(), 4);
    }

    /// R10042001, R10042002: both ledgers take the Shop's reason (migration 0144), a purchase's cost and what it
    /// granted under one `ref`.
    async fn r10042001_both_ledgers_take_a_shop_purchase(harness: &StoreHarness) {
        let profile = pending_profile(harness, None).await;
        let now = harness.now();
        assert_eq!(q!(harness, economy_jlore_grant(&jlore(&profile.id, 100, "game", false, now))), Some(100));
        let spend = jlore(&profile.id, -60, "shop", false, now + 1);
        assert_eq!(q!(harness, economy_jlore_grant(&spend)), Some(40));
        let grant: CosmeticGrant = from(json!({
            "profileId": profile.id, "cardId": null, "cosmeticId": BOARD_COSMETIC, "delta": 1,
            "reason": "shop", "reference": "bundle-gary", "dev": false, "at": now + 1,
        }));
        assert!(q!(harness, economy_cosmetics_grant(&grant)));
        let ledger = q!(harness, economy_ledger_get(&profile.id));
        assert_eq!(j(&ledger.jlore)[1]["reason"], json!("shop"));
        assert_eq!(j(&ledger.cosmetics)[0]["reason"], json!("shop"));
        assert_eq!(j(&ledger.cosmetics)[0]["reference"], json!("bundle-gary"));
    }

    /// R3335003: a registry row both stores take (migration 0086), its ledger reason `jlorious`.
    async fn r3335003_the_jlorious_starship_is_owned_once(harness: &StoreHarness) {
        let profile = pending_profile(harness, None).await;
        let now = harness.now();
        let grant: CosmeticGrant = from(json!({
            "profileId": profile.id, "cardId": null, "cosmeticId": JLORIOUS_STARSHIP, "delta": 1,
            "reason": "jlorious", "reference": "j-1", "dev": false, "at": now,
        }));
        assert!(q!(harness, economy_cosmetics_grant(&grant)));
        assert!(!q!(harness, economy_cosmetics_grant(&grant)));
        assert_eq!(
            q!(harness, economy_cosmetics_get(&profile.id)).account,
            vec![JLORIOUS_STARSHIP.to_string()]
        );
        let rows: Vec<(String, EconomyReason, Option<String>)> = q!(harness, economy_ledger_get(&profile.id))
            .cosmetics
            .into_iter()
            .map(|row| (row.cosmetic_id, row.reason, row.reference))
            .collect();
        assert_eq!(
            rows,
            vec![(JLORIOUS_STARSHIP.to_string(), EconomyReason::Jlorious, Some("j-1".to_string()))]
        );
    }

    /// R3013001: cleared with `None`; above the level or with no row answers false; outside
    /// `1..=PROFICIENCY_LEVELS` is refused; a put drops a stamp it would leave above the level.
    async fn r3013001_a_stamp_is_kept_only_at_or_below_its_level(harness: &StoreHarness) {
        let owner = pending_profile(harness, None).await;
        let now = harness.now();
        q!(harness, economy_card_proficiency_put(&owner.id, &[proficiency("core-008", 15, 2, None)], now));
        assert!(!q!(harness, economy_card_proficiency_stamp(&owner.id, "core-008", Some(3), now)));
        assert!(!q!(harness, economy_card_proficiency_stamp(&owner.id, "core-009", Some(1), now)));
        assert!(!q!(harness, economy_card_proficiency_stamp(&owner.id, "core-009", None, now)));
        assert_eq!(
            q!(harness, economy_card_proficiency_get(&owner.id)),
            vec![proficiency("core-008", 15, 2, None)]
        );
        let top = i64::try_from(PROFICIENCY_LEVELS).expect("a few levels");
        for refused in [0, -1, top + 1] {
            assert!(
                call!(harness, economy_card_proficiency_stamp(&owner.id, "core-008", Some(refused), now))
                    .is_err(),
                "{}: {refused}",
                harness.name
            );
        }
        assert!(q!(harness, economy_card_proficiency_stamp(&owner.id, "core-008", Some(2), now)));
        assert!(q!(harness, economy_card_proficiency_stamp(&owner.id, "core-008", Some(1), now + 1)));
        q!(
            harness,
            economy_card_proficiency_put(&owner.id, &[proficiency("core-008", 16, 2, None)], now + 2)
        );
        assert_eq!(
            q!(harness, economy_card_proficiency_get(&owner.id)),
            vec![proficiency("core-008", 16, 2, Some(1))]
        );
        assert!(
            call!(
                harness,
                economy_card_proficiency_put(&owner.id, &[proficiency("core-008", 16, 0, None)], now + 3)
            )
            .is_err(),
            "{}",
            harness.name
        );
        assert!(q!(harness, economy_card_proficiency_stamp(&owner.id, "core-008", None, now + 4)));
        assert_eq!(
            q!(harness, economy_card_proficiency_get(&owner.id)),
            vec![proficiency("core-008", 16, 2, None)]
        );
    }

    both_stores!(
        r1301003_the_economy_lock_is_taken_per_transaction,
        jlore_adds_spends_and_refuses_what_the_wallet_cannot_cover,
        a_dev_reason_needs_the_dev_mark_and_a_zero_delta_is_refused,
        inventory_counts_packs_and_tokens_by_kind,
        counters_keep_pity_per_rarity_and_the_bars,
        a_set_track_gains_xp_levels_and_claims_rewards,
        a_quest_arrives_progresses_and_completes_once,
        a_cosmetic_is_owned_once_per_card_and_per_account,
        every_economy_write_rolls_back_with_its_transaction,
        a_deleted_account_takes_its_economy_with_it,
        practice_seeds_issue_claim_once_and_prune,
        r1483000_game_jlore_totals_use_one_window_reason_and_reference,
        r1483000_game_jlore_totals_many_match_the_singular_on_empty_missing_and_repeated,
        r2210000_removed_quest_count_uses_one_window_change_and_reason,
        r1483000_open_practice_seed_count_excludes_settled_expired_and_other_accounts,
        r3500001_a_claimed_unsettled_practice_seed_counts_until_it_settles_or_lapses,
        r2379000_a_practice_seed_release_deletes_only_the_owners_unclaimed_seed,
        r2422000_a_practice_claim_is_kept_until_it_settles_once,
        r9566000_a_practice_answer_is_kept_once_and_only_on_a_settled_seed,
        r4317001_the_practice_seeds_purge_deletes_every_accounts_lapsed_unclaimed_and_settled_seeds,
        r1827000_a_new_account_owns_no_portrait_until_one_is_granted_on_no_card,
        r2124000_an_idempotency_key_keeps_one_answer_per_account_and_sweeps,
        r2875000_a_news_claim_is_kept_once_per_account_and_entry,
        r3191000_batch_news_claims_and_payouts_write_what_one_at_a_time_would,
        r3212000_batch_writes_with_spends_write_what_one_at_a_time_would,
        r3212000_open_all_of_n_writes_what_n_openings_one_at_a_time_write,
        r1300000_a_batch_clear_writes_what_one_clear_at_a_time_would,
        r3212000_a_large_batch_of_cosmetics_is_owned_and_cleared_whole,
        practice_claims_count_once_per_bucket_and_utc_day,
        r3013000_proficiency_rows_are_the_accounts_own_and_go_with_it,
        r3013001_a_stamp_is_kept_only_at_or_below_its_level,
        r3335001_a_fleet_grant_moves_the_row_and_sums_by_day,
        r10042001_both_ledgers_take_a_shop_purchase,
        r3335003_the_jlorious_starship_is_owned_once,
    );
}

// Cosmetic loadouts (SPEC §14.2, #1834; migration 0061)

/// Migration 0061: an account's own picks for its cards (R1834000), what a ticket, room, trio and
/// match freeze (R1834002), a ladder bot's wardrobe and picks and what people own (R1834005), and
/// the people's seats `cosmetics-fit` reads (R1834006).
mod cosmetic_loadouts {
    use super::*;
    use jackioh_server::bots::cosmetics::BotCosmetics;
    use jackioh_server::cli::cosmetics_fit::read_samples;
    use jackioh_server::economy::store::{CardPicks, CosmeticGrant};
    use jackioh_server::loadout::Loadout;

    const DAY: i64 = 86_400_000;
    const HOUR: i64 = 3_600_000;
    const MINUTE: i64 = 60_000;

    fn picks(value: Value) -> CardPicks {
        from(value)
    }

    async fn picks_of(harness: &StoreHarness, profile_id: &str) -> Value {
        j(&q!(harness, economy_card_picks_get(profile_id)))
    }

    fn new_bot(created_at: i64) -> NewBot {
        from(json!({
            "profileId": id(),
            "strength": 1,
            "speed": 1.0,
            "persona": "balanced",
            "activeFromHour": 0,
            "activeHours": 24,
            "decks": [],
            "decksCatalogVersion": null,
            "createdAt": created_at,
            "seedRating": 1000,
        }))
    }

    fn grant(
        profile_id: &str,
        card_id: Option<&str>,
        cosmetic_id: &str,
        delta: i64,
        at: i64,
    ) -> CosmeticGrant {
        from(json!({
            "profileId": profile_id, "cardId": card_id, "cosmeticId": cosmetic_id, "delta": delta,
            "reason": "pack_open", "reference": null, "dev": false, "at": at,
        }))
    }

    /// `table` on the playmat, every other slot its kind's default, and `cards`.
    fn loadout(table: &str, cards: Value) -> Loadout {
        from(json!({
            "seat": {
                "table": table, "field": "field-none", "cardBack": "card-back-standard",
                "foil": "foil-none", "finish": "finish-plain", "border": "border-standard",
            },
            "cards": cards,
        }))
    }

    fn ticket(harness: &StoreHarness, profile_id: &str, over: Value) -> Ticket {
        from(spread(
            json!({
                "id": id(),
                "profileId": profile_id,
                "rating": 1000,
                "mode": "bo1",
                "deck": deck_of(harness, 0),
                "portrait": null,
                "trio": null,
                "catalogVersion": harness.catalog_version,
                "enqueuedAt": harness.now(),
                "status": "open",
                "matchId": null,
            }),
            over,
        ))
    }

    /// R1834000: an empty put deletes the row; the one-time upload writes only cards with no row and
    /// answers how many; an unknown id is kept as written; deleting the account takes its rows.
    async fn r1834000_card_picks_put_upload_get_cascade(harness: &StoreHarness) {
        let [profile, other] = active_profiles(harness).await;
        let now = harness.now();
        assert_eq!(picks_of(harness, &profile.id).await, json!([]));

        q!(
            harness,
            economy_card_picks_put(
                &profile.id,
                &picks(json!({ "cardId": "core-002", "foil": "foil-rainbow" })),
                now
            )
        );
        assert_eq!(
            picks_of(harness, &profile.id).await,
            json!([{ "cardId": "core-002", "foil": "foil-rainbow" }])
        );
        let second = json!({ "cardId": "core-002", "finish": "finish-linen", "border": "border-wood", "fullArt": false });
        q!(harness, economy_card_picks_put(&profile.id, &picks(second.clone()), now + 1));
        assert_eq!(picks_of(harness, &profile.id).await, json!([second]));
        let newer = json!({ "cardId": "core-001", "foil": "foil-from-a-newer-client" });
        q!(harness, economy_card_picks_put(&profile.id, &picks(newer.clone()), now + 2));
        assert_eq!(picks_of(harness, &profile.id).await, json!([newer, second]));
        q!(harness, economy_card_picks_put(&profile.id, &picks(json!({ "cardId": "core-001" })), now + 3));
        q!(harness, economy_card_picks_put(&profile.id, &picks(json!({ "cardId": "core-009" })), now + 3));
        assert_eq!(picks_of(harness, &profile.id).await, json!([second]));

        let upload = vec![
            picks(json!({ "cardId": "core-002", "foil": "foil-cracked-ice" })),
            picks(json!({ "cardId": "core-005", "fullArt": true })),
            picks(json!({ "cardId": "core-004" })),
            picks(json!({ "cardId": "core-003", "border": "border-bone" })),
        ];
        assert_eq!(q!(harness, economy_card_picks_upload(&profile.id, &upload, now + 4)), 2);
        let held = json!([
            second,
            { "cardId": "core-003", "border": "border-bone" },
            { "cardId": "core-005", "fullArt": true },
        ]);
        assert_eq!(picks_of(harness, &profile.id).await, held);
        assert_eq!(q!(harness, economy_card_picks_upload(&profile.id, &upload, now + 5)), 0);
        assert_eq!(picks_of(harness, &profile.id).await, held);

        assert_eq!(picks_of(harness, &other.id).await, json!([]));
        assert_eq!(q!(harness, economy_card_picks_upload(&other.id, &upload[..1], now + 6)), 1);
        let others = json!([{ "cardId": "core-002", "foil": "foil-cracked-ice" }]);
        assert_eq!(picks_of(harness, &other.id).await, others);
        assert_eq!(picks_of(harness, &profile.id).await, held);

        assert!(q!(harness, profiles_remove(&profile.id)));
        assert_eq!(picks_of(harness, &profile.id).await, json!([]));
        assert_eq!(picks_of(harness, &other.id).await, others);
    }

    /// R2655000: migration 0072's `full_art_id`; a put of a switch takes the id away.
    async fn r2655000_card_picks_keep_a_full_art_id(harness: &StoreHarness) {
        let profile = active_profile(harness, None).await;
        let now = harness.now();
        let signed =
            json!({ "cardId": "core-008", "foil": "foil-rainbow", "fullArt": "full-art-mr-vanilla-signed" });
        q!(harness, economy_card_picks_put(&profile.id, &picks(signed.clone()), now));
        assert_eq!(picks_of(harness, &profile.id).await, json!([signed]));
        let off = json!({ "cardId": "core-008", "fullArt": false });
        q!(harness, economy_card_picks_put(&profile.id, &picks(off.clone()), now + 1));
        assert_eq!(picks_of(harness, &profile.id).await, json!([off]));
        let epic = json!({ "cardId": "core-008", "fullArt": true });
        q!(harness, economy_card_picks_put(&profile.id, &picks(epic.clone()), now + 2));
        assert_eq!(picks_of(harness, &profile.id).await, json!([epic]));
        let upload = vec![
            picks(json!({ "cardId": "core-004", "fullArt": "full-art-gary-the-gambler-animated" })),
            picks(json!({ "cardId": "core-011", "fullArt": "full-art-from-a-newer-client" })),
        ];
        assert_eq!(q!(harness, economy_card_picks_upload(&profile.id, &upload, now + 3)), 2);
        assert_eq!(
            picks_of(harness, &profile.id).await,
            json!([
                { "cardId": "core-004", "fullArt": "full-art-gary-the-gambler-animated" },
                epic,
                { "cardId": "core-011", "fullArt": "full-art-from-a-newer-client" },
            ])
        );
    }

    /// R2715000: migration 0075 widens 0072's check to `animated-…`; `true` takes it away.
    async fn r2715000_card_picks_keep_an_animated_art_id(harness: &StoreHarness) {
        let profile = active_profile(harness, None).await;
        let now = harness.now();
        let animated = json!({ "cardId": "core-008", "fullArt": "animated-mr-vanilla" });
        q!(harness, economy_card_picks_put(&profile.id, &picks(animated.clone()), now));
        assert_eq!(picks_of(harness, &profile.id).await, json!([animated]));
        let epic = json!({ "cardId": "core-008", "fullArt": true });
        q!(harness, economy_card_picks_put(&profile.id, &picks(epic.clone()), now + 1));
        assert_eq!(picks_of(harness, &profile.id).await, json!([epic]));
        let upload = vec![picks(json!({ "cardId": "core-004", "fullArt": "animated-gary-the-gambler" }))];
        assert_eq!(q!(harness, economy_card_picks_upload(&profile.id, &upload, now + 2)), 1);
        assert_eq!(
            picks_of(harness, &profile.id).await,
            json!([
                { "cardId": "core-004", "fullArt": "animated-gary-the-gambler" },
                epic,
            ])
        );
    }

    /// R2725000: migration 0079's `augments`, `full_art_id` widened to `version-…`; a put with none
    /// takes them away.
    async fn r2725000_card_picks_keep_augments(harness: &StoreHarness) {
        let profile = active_profile(harness, None).await;
        let now = harness.now();
        let both = json!({
            "cardId": "core-022",
            "fullArt": "version-full-art",
            "augments": ["augment-signature", "augment-animated"],
        });
        q!(harness, economy_card_picks_put(&profile.id, &picks(both.clone()), now));
        assert_eq!(picks_of(harness, &profile.id).await, json!([both]));
        let version = json!({ "cardId": "core-022", "fullArt": "version-full-art" });
        q!(harness, economy_card_picks_put(&profile.id, &picks(version.clone()), now + 1));
        assert_eq!(picks_of(harness, &profile.id).await, json!([version]));
        let alone = json!({ "cardId": "core-008", "augments": ["augment-animated"] });
        q!(harness, economy_card_picks_put(&profile.id, &picks(alone.clone()), now + 2));
        let upload =
            vec![picks(json!({ "cardId": "core-004", "augments": ["augment-from-a-newer-client"] }))];
        assert_eq!(q!(harness, economy_card_picks_upload(&profile.id, &upload, now + 3)), 1);
        assert_eq!(
            picks_of(harness, &profile.id).await,
            json!([
                { "cardId": "core-004", "augments": ["augment-from-a-newer-client"] },
                alone,
                version,
            ])
        );
        let none = json!({ "cardId": "core-008", "augments": [] });
        q!(harness, economy_card_picks_put(&profile.id, &picks(none), now + 4));
        assert_eq!(
            picks_of(harness, &profile.id).await,
            json!([
                { "cardId": "core-004", "augments": ["augment-from-a-newer-client"] },
                version,
            ])
        );
    }

    /// R3015005: within migration 0079's check; the route holds ownership and offer, not the store.
    async fn r3015005_card_picks_keep_every_level_id(harness: &StoreHarness) {
        use jackioh_server::cosmetics::registry;
        let profile = active_profile(harness, None).await;
        let mut at = harness.now();
        let levels: Vec<&str> = registry()
            .iter()
            .filter(|cosmetic| cosmetic.level.is_some())
            .map(|cosmetic| cosmetic.id.as_str())
            .collect();
        // #3015's 26 and #3017's twelve (R3017000).
        assert_eq!(levels.len(), 38);
        let mut last = Value::Null;
        for id in levels {
            at += 1;
            last = json!({ "cardId": "core-022", "fullArt": id });
            q!(harness, economy_card_picks_put(&profile.id, &picks(last.clone()), at));
            assert_eq!(picks_of(harness, &profile.id).await, json!([last]), "{id}");
        }
        let signed = json!({ "cardId": "core-004", "fullArt": "version-full-art-signed" });
        let upload = vec![picks(signed.clone()), picks(json!({ "cardId": "core-022", "fullArt": false }))];
        assert_eq!(q!(harness, economy_card_picks_upload(&profile.id, &upload, at + 1)), 1);
        assert_eq!(picks_of(harness, &profile.id).await, json!([signed, last]));
    }

    /// R1834002: tickets, rooms, trios, matches and bots; each reads back as written, or without.
    async fn r1834002_frozen_slots_and_loadouts_round_trip(harness: &StoreHarness) {
        let now = harness.now();
        let slots = json!({ "table": "table-felt", "cardBack": "card-back-lacquer" });
        let every =
            json!({ "table": "table-neon-grid", "field": "field-rain", "cardBack": "card-back-starfield" });

        let [queued, plain, conquest] = active_profiles(harness).await;
        let bo1 = ticket(harness, &queued.id, json!({ "deckSlots": slots }));
        let bare = ticket(harness, &plain.id, json!({}));
        let mut trio = j(&frozen_trio(harness, None));
        trio["decks"][0]["slots"] = every.clone();
        trio["decks"][2]["slots"] = json!({ "field": "field-embers" });
        let bo3 = ticket(harness, &conquest.id, json!({ "mode": "bo3", "deck": [], "trio": trio }));
        for row in [&bo1, &bare, &bo3] {
            q!(harness, tickets_insert(row));
            assert_eq!(q!(harness, tickets_get(&row.id)), Some(row.clone()));
        }
        assert!(absent(&j(&bare), "deckSlots"));

        let [host, guest] = active_profiles(harness).await;
        let room = super::rooms::room(harness, "SLT234", &host.id, json!({ "hostDeckSlots": slots }));
        assert!(q!(harness, rooms_create(&room)));
        let found = j(&must(q!(harness, rooms_get("SLT234")), "the room"));
        assert_eq!(found["hostDeckSlots"], slots);
        let claimed = j(&must(q!(harness, rooms_claim("SLT234", &guest.id, &id(), now)), "the claim"));
        assert_eq!(claimed["hostDeckSlots"], slots);
        let unpicked = super::rooms::room(harness, "SLT345", &host.id, json!({}));
        assert!(q!(harness, rooms_create(&unpicked)));
        assert!(absent(&j(&must(q!(harness, rooms_get("SLT345")), "the room")), "hostDeckSlots"));

        let frozen = (
            loadout(
                "table-felt",
                json!([{ "cardId": "core-002", "foil": "foil-rainbow" }, { "cardId": "core-001", "fullArt": true }]),
            ),
            loadout("table-tavern", json!([])),
        );
        let dressed = id();
        let mut row = match_row(&dressed, &queued.id, &plain.id, harness, now);
        row.loadouts = Some(frozen.clone());
        q!(harness, matches_create(&row));
        assert_eq!(must(q!(harness, matches_get(&dressed)), "the match").loadouts, Some(frozen));
        let undressed = id();
        q!(harness, matches_create(&match_row(&undressed, &conquest.id, &host.id, harness, now)));
        assert_eq!(must(q!(harness, matches_get(&undressed)), "the match").loadouts, None);

        let bot = new_bot(now - DAY);
        q!(harness, bots_create(&bot));
        let decks: Vec<BotDeck> = from(json!([
            { "cards": deck_of(harness, 0), "portrait": "vanilla", "slots": every },
            { "cards": deck_of(harness, 1), "portrait": "gary" },
        ]));
        q!(harness, bots_set_decks(&bot.profile_id, &decks, "core-9"));
        let bot_trio: FrozenTrio = from(json!({
            "name": "Conquest",
            "decks": [
                { "name": "Deck 1", "cards": deck_of(harness, 0), "portrait": "vanilla", "slots": every },
                { "name": "Deck 2", "cards": deck_of(harness, 1), "portrait": "gary" },
                { "name": "Deck 3", "cards": deck_of(harness, 2), "portrait": "vanilla", "slots": slots },
            ],
        }));
        q!(harness, bots_set_trio(&bot.profile_id, &bot_trio, "core-9"));
        let listed = q!(harness, bots_list());
        let row = must(listed.iter().find(|row| row.profile_id == bot.profile_id), "the bot");
        assert_eq!(row.decks, decks);
        assert_eq!(row.trio.as_ref(), Some(&bot_trio));
    }

    /// R1834005: nowhere in the ledger; a missing bot takes no write.
    async fn r1834005_bots_keep_their_cosmetics(harness: &StoreHarness) {
        let now = harness.now();
        let bot = new_bot(now - DAY);
        q!(harness, bots_create(&bot));
        assert_eq!(q!(harness, bots_list())[0].cosmetics, None);

        let drawn: BotCosmetics = from(json!({
            "wardrobe": {
                "cards": [{ "cardId": "core-001", "cosmeticId": "full-art-big-d-fender" }],
                "account": ["table-velvet"],
            },
            "account": {
                "picks": { "cardBack": "card-back-lacquer", "foil": "foil-rainbow", "table": "table-felt" },
                "fullArt": true,
            },
            "cards": [{ "cardId": "core-001", "fullArt": false }, { "cardId": "core-002", "border": "border-wood" }],
            "drawnAt": now,
        }));
        q!(harness, bots_set_cosmetics(&bot.profile_id, &drawn));
        assert_eq!(q!(harness, bots_list())[0].cosmetics.as_ref(), Some(&drawn));

        let aged: BotCosmetics = from(json!({
            "wardrobe": { "cards": [], "account": [] },
            "account": { "picks": { "table": "table-wood" }, "fullArt": true },
            "drawnAt": now + 7 * DAY,
        }));
        q!(harness, bots_set_cosmetics(&bot.profile_id, &aged));
        let listed = q!(harness, bots_list());
        assert_eq!(listed[0].cosmetics.as_ref(), Some(&aged));
        assert!(listed[0].decks.is_empty(), "the rest of the row is as it was");

        let unknown = id();
        assert!(call!(harness, bots_set_cosmetics(&unknown, &aged)).is_err());
        assert_eq!(
            j(&q!(harness, economy_cosmetics_get(&bot.profile_id))),
            json!({ "cards": [], "account": [] })
        );
        assert!(q!(harness, economy_ledger_get(&bot.profile_id)).cosmetics.is_empty());
        assert_eq!(picks_of(harness, &bot.profile_id).await, json!([]));
    }

    /// R1834005: a bot's holdings and a grant since taken back count for nothing.
    async fn r1834005_cosmetic_owners_count_people_and_their_first_grant(harness: &StoreHarness) {
        let now = harness.now();
        let [anna, boris] = active_profiles(harness).await;
        let bot = new_bot(now - 30 * DAY);
        q!(harness, bots_create(&bot));
        let card = must(harness.playable_ids.first().cloned(), "a card");
        let other_card = must(harness.playable_ids.get(1).cloned(), "a second card");
        for row in [
            grant(&bot.profile_id, Some(&card), FOIL_COSMETIC, 1, now - 9 * DAY),
            grant(&bot.profile_id, None, BOARD_COSMETIC, 1, now - 9 * DAY),
            grant(&anna.id, Some(&card), FOIL_COSMETIC, 1, now - 5 * DAY),
            grant(&anna.id, None, BOARD_COSMETIC, 1, now - 2 * DAY),
            grant(&boris.id, Some(&card), FOIL_COSMETIC, 1, now - 3 * DAY),
            grant(&boris.id, Some(&other_card), FOIL_COSMETIC, 1, now - 4 * DAY),
            grant(&boris.id, Some(&other_card), FOIL_COSMETIC, -1, now - DAY),
        ] {
            assert!(q!(harness, economy_cosmetics_grant(&row)));
        }
        assert_eq!(
            j(&q!(harness, economy_cosmetic_owners())),
            json!([
                { "cosmeticId": BOARD_COSMETIC, "cardId": null, "owners": 1, "firstGrantedAt": now - 2 * DAY },
                { "cosmeticId": FOIL_COSMETIC, "cardId": card, "owners": 2, "firstGrantedAt": now - 5 * DAY },
            ])
        );
    }

    /// R1834006: at or after the cutoff, oldest first; a bot's seat, an older match and one with no
    /// loadouts give none. `read_samples` adds what those people own.
    async fn r1834006_samples_are_people_only(harness: &StoreHarness) {
        let now = harness.now();
        let [anna, boris] = active_profiles(harness).await;
        let bot = new_bot(now - DAY);
        q!(harness, bots_create(&bot));
        let card = must(harness.playable_ids.first().cloned(), "a card");
        assert!(q!(harness, economy_cosmetics_grant(&grant(&anna.id, Some(&card), FOIL_COSMETIC, 1, now))));

        let anna_wore = loadout("table-felt", json!([{ "cardId": "core-002", "foil": "foil-rainbow" }]));
        let boris_wore = loadout("table-neon-grid", json!([]));
        let boris_later = loadout("table-wood", json!([]));
        let bot_wore = loadout("table-tavern", json!([]));
        let create = |match_id: &str, p1: &str, p2: &str, at: i64, loadouts: Option<(Loadout, Loadout)>| {
            let mut row = match_row(match_id, p1, p2, harness, at);
            row.loadouts = loadouts;
            row
        };
        let (old, people, against_bot, bare) = (id(), id(), id(), id());
        for row in [
            create(&old, &anna.id, &boris.id, now - 2 * HOUR, Some((boris_wore.clone(), anna_wore.clone()))),
            create(
                &people,
                &anna.id,
                &boris.id,
                now - 20 * MINUTE,
                Some((anna_wore.clone(), boris_wore.clone())),
            ),
            create(
                &against_bot,
                &boris.id,
                &bot.profile_id,
                now - 10 * MINUTE,
                Some((boris_later.clone(), bot_wore)),
            ),
            create(&bare, &boris.id, &anna.id, now - 5 * MINUTE, None),
        ] {
            q!(harness, matches_create(&row));
        }

        let seat = |profile: &Profile, at: i64, slot: usize, wore: &Loadout| {
            json!({
                "profileId": profile.id, "accountCreatedAt": profile.created_at, "matchCreatedAt": at,
                "deck": deck_of(harness, slot), "loadout": j(wore),
            })
        };
        let recent = json!([
            seat(&anna, now - 20 * MINUTE, 0, &anna_wore),
            seat(&boris, now - 20 * MINUTE, 1, &boris_wore),
            seat(&boris, now - 10 * MINUTE, 0, &boris_later),
        ]);
        let since = now - HOUR;
        assert_eq!(j(&q!(harness, matches_loadout_samples(since))), recent);
        let mut all =
            vec![seat(&anna, now - 2 * HOUR, 0, &boris_wore), seat(&boris, now - 2 * HOUR, 1, &anna_wore)];
        all.extend(recent.as_array().cloned().unwrap_or_default());
        assert_eq!(j(&q!(harness, matches_loadout_samples(now - 3 * HOUR))), Value::Array(all));
        assert_eq!(j(&q!(harness, matches_loadout_samples(now))), json!([]));

        let (samples, owned) = read_samples(&harness.db, since)
            .await
            .unwrap_or_else(|error| panic!("{}: read_samples: {error}", harness.name));
        assert_eq!(j(&samples), recent);
        assert_eq!(
            j(&owned),
            json!({
                anna.id.clone(): { "cards": [{ "cardId": card, "cosmeticId": FOIL_COSMETIC }], "account": [] },
                boris.id.clone(): { "cards": [], "account": [] },
            })
        );
    }

    /// R8803000: a seat a bot token drove gives no sample, whichever seat; the person across from it does.
    async fn r8803000_loadout_samples_leave_out_an_automated_seat(harness: &StoreHarness) {
        let now = harness.now();
        let [anna, boris] = active_profiles(harness).await;
        let persons = loadout("table-felt", json!([]));
        let tokens = Loadout { automated: true, ..loadout("table-wood", json!([])) };
        for (minutes, loadouts) in [
            (30, (tokens.clone(), persons.clone())),
            (20, (persons.clone(), tokens.clone())),
            (10, (tokens.clone(), tokens.clone())),
        ] {
            let mut row = match_row(&id(), &anna.id, &boris.id, harness, now - minutes * MINUTE);
            row.loadouts = Some(loadouts);
            q!(harness, matches_create(&row));
        }
        let samples = q!(harness, matches_loadout_samples(now - HOUR));
        let seats: Vec<(&str, i64)> =
            samples.iter().map(|sample| (sample.profile_id.as_str(), sample.match_created_at)).collect();
        assert_eq!(
            seats,
            [(boris.id.as_str(), now - 30 * MINUTE), (anna.id.as_str(), now - 20 * MINUTE)],
            "{}",
            harness.name
        );
        assert!(samples.iter().all(|sample| sample.loadout == persons), "{}", harness.name);
    }

    both_stores!(
        r1834000_card_picks_put_upload_get_cascade,
        r2655000_card_picks_keep_a_full_art_id,
        r2715000_card_picks_keep_an_animated_art_id,
        r2725000_card_picks_keep_augments,
        r3015005_card_picks_keep_every_level_id,
        r1834002_frozen_slots_and_loadouts_round_trip,
        r1834005_bots_keep_their_cosmetics,
        r1834005_cosmetic_owners_count_people_and_their_first_grant,
        r1834006_samples_are_people_only,
        r8803000_loadout_samples_leave_out_an_automated_seat,
    );
}

/// R1523000: migration 0054's `app.seat_epoch`. Once a newer server's bump moves the epoch on, a
/// claim fenced on the old one writes nothing.
mod r1523000_seat_epoch {
    use super::*;

    /// A claim's transaction, as every door writes one: the fence first, then its seat.
    async fn claim(
        harness: &StoreHarness,
        epoch: i64,
        profile_id: &str,
        match_id: &str,
    ) -> Result<bool, StoreError> {
        let mut t = harness.db.begin(None).await?;
        t.seats_fence(epoch).await?;
        let seated = t.profiles_set_in_match(profile_id, Some(match_id)).await?;
        t.commit().await?;
        Ok(seated)
    }

    fn flag_of(profile: Option<Profile>) -> Value {
        j(&must(profile, "the profile"))["inMatchId"].clone()
    }

    async fn r1523000_a_fence_on_an_older_epoch_refuses_and_its_transaction_writes_nothing(
        harness: &StoreHarness,
    ) {
        let [profile, other] = active_profiles(harness).await;
        let match_id = id();
        q!(harness, matches_create(&match_row(&match_id, &profile.id, &other.id, harness, harness.now())));

        let older = q!(harness, seats_bump_epoch());
        let current = q!(harness, seats_bump_epoch());
        assert_eq!(current, older + 1, "{}: a bump moves the epoch on by one", harness.name);

        let fenced = claim(harness, older, &profile.id, &match_id).await;
        assert!(matches!(fenced, Err(StoreError::Fenced)), "{}: {fenced:?}", harness.name);
        assert!(
            flag_of(q!(harness, profiles_get_by_id(&profile.id))).is_null(),
            "{}: the fenced claim wrote nothing",
            harness.name
        );

        // The control: the newest epoch lets the same claim land.
        let landed = claim(harness, current, &profile.id, &match_id).await;
        assert!(matches!(landed, Ok(true)), "{}: {landed:?}", harness.name);
        assert_eq!(flag_of(q!(harness, profiles_get_by_id(&profile.id))), match_id.as_str());
    }

    async fn r1523000_lists_every_profile_seated_in_a_match(harness: &StoreHarness) {
        let [a, b, free] = active_profiles(harness).await;
        let match_id = id();
        q!(harness, matches_create(&match_row(&match_id, &a.id, &b.id, harness, harness.now())));
        q!(harness, profiles_set_in_match(&a.id, Some(match_id.as_str())));
        q!(harness, profiles_set_in_match(&b.id, Some(match_id.as_str())));

        let seated = q!(harness, profiles_seated());
        let mut expected = vec![a.id.clone(), b.id.clone()];
        expected.sort();
        assert_eq!(
            seated.iter().map(|row| row.profile_id.clone()).collect::<Vec<_>>(),
            expected,
            "{}: by profile id, the free one left out",
            harness.name
        );
        assert!(seated.iter().all(|row| row.match_id == match_id));
        assert!(!seated.iter().any(|row| row.profile_id == free.id));
    }

    both_stores!(
        r1523000_a_fence_on_an_older_epoch_refuses_and_its_transaction_writes_nothing,
        r1523000_lists_every_profile_seated_in_a_match,
    );
}

mod tx {
    use super::*;

    /// The inner transaction: a Rust transaction is one `Tx` handle, so a nested one is the outer
    /// handle passed down and can only join.
    async fn inner(t: &mut Tx<'_>, profile_id: &str) -> Result<(), String> {
        let rating: Glicko = from(json!({ "rating": 1234, "deviation": 350, "volatility": 0.06 }));
        t.profiles_set_glicko(profile_id, Ladder::Constructed, &rating)
            .await
            .map_err(|error| error.to_string())
    }

    async fn joins_a_nested_transaction_rather_than_opening_a_second_one(harness: &StoreHarness) {
        let profile = active_profile(harness, None).await;
        let failed: Result<(), String> = async {
            let mut t = harness.db.begin(None).await.map_err(|error| error.to_string())?;
            inner(&mut t, &profile.id).await?;
            Err::<(), String>("outer fails after the inner one returned".to_string())
        }
        .await;
        assert!(must(failed.err(), "the outer failure").contains("outer fails"));

        let after = j(&must(q!(harness, profiles_get_by_id(&profile.id)), "the profile"));
        assert_eq!(after["rating"].as_f64(), Some(1000.0));
    }

    async fn returns_the_callback_s_value(harness: &StoreHarness) {
        let t = harness.db.begin(None).await.expect("begin");
        let value = 42;
        t.commit().await.expect("commit");
        assert_eq!(value, 42);
    }

    both_stores!(joins_a_nested_transaction_rather_than_opening_a_second_one, returns_the_callback_s_value,);
}

mod ping {
    use super::*;

    async fn answers_while_the_store_is_up(harness: &StoreHarness) {
        harness.db.ping().await.expect("the store answers");
    }

    both_stores!(answers_while_the_store_is_up);
}

/// Migration 0080 (SPEC §14.10, §14.13): the audit of every dev and admin action (R3074000), the
/// hand-set ratings and their ledger (R3074001), and the news posts (R3074003).
mod dev_dashboard {
    use super::*;
    use jackioh_server::admin::store::{
        AdminActionFilter, HandSetRating, NewAdminAction, NewsPost, RatingChange, RatingGrant,
    };

    fn action(profile_id: &str, route: &str, at: i64) -> NewAdminAction {
        NewAdminAction {
            profile_id: Some(profile_id.to_string()),
            route: route.to_string(),
            request: json!({ "jlore": 5, "note": "kept as sent" }),
            before: json!({ "jlore": 0 }),
            after: json!({ "jlore": 5 }),
            at,
        }
    }

    /// R3074000: an audit row is appended with a growing id and read newest first; a route that is no
    /// dev or admin route is refused; a deleted account's rows stay and forget who.
    async fn r3074000_an_audit_row_is_kept_newest_first_and_outlives_its_account(harness: &StoreHarness) {
        let [dev, other] = active_profiles(harness).await;
        let now = harness.now();
        let first = q!(harness, admin_actions_append(&action(&dev.id, "POST /api/dev/jlore", now)));
        let second = q!(harness, admin_actions_append(&action(&dev.id, "PUT /api/admin/rating", now)));
        let third = q!(harness, admin_actions_append(&action(&other.id, "POST /api/admin/news", now - 1)));
        assert!(first < second && first != third, "{}: {first} {second} {third}", harness.name);
        let recent = q!(harness, admin_actions_page(&AdminActionFilter::default(), 10));
        let order: Vec<(i64, &str)> = recent.iter().map(|row| (row.id, row.route.as_str())).collect();
        assert_eq!(
            order,
            vec![
                (second, "PUT /api/admin/rating"),
                (first, "POST /api/dev/jlore"),
                (third, "POST /api/admin/news"),
            ],
            "{}",
            harness.name
        );
        assert_eq!(recent[0].profile_id.as_deref(), Some(dev.id.as_str()));
        assert_eq!(recent[0].request, json!({ "jlore": 5, "note": "kept as sent" }));
        assert_eq!(recent[0].before, json!({ "jlore": 0 }));
        assert_eq!(recent[0].after, json!({ "jlore": 5 }));
        assert_eq!(recent[0].at, now);
        assert_eq!(q!(harness, admin_actions_page(&AdminActionFilter::default(), 1)).len(), 1);
        for refused in ["GET /api/news", "POST /api/dev", "FETCH /api/dev/jlore", "/api/admin/me"] {
            assert!(
                call!(harness, admin_actions_append(&action(&dev.id, refused, now))).is_err(),
                "{}: {refused}",
                harness.name
            );
        }

        assert!(q!(harness, profiles_remove(&dev.id)));
        let kept = q!(harness, admin_actions_page(&AdminActionFilter::default(), 10));
        assert_eq!(kept.len(), 3, "{}: the rows outlive the account", harness.name);
        let owners: Vec<Option<&str>> = kept.iter().map(|row| row.profile_id.as_deref()).collect();
        assert_eq!(owners, vec![None, None, Some(other.id.as_str())], "{}", harness.name);
    }

    /// Pages newest first with no gaps or repeats; `profile_id` and `route` narrow to exact matches.
    async fn audit_pages_by_cursor_and_filter(harness: &StoreHarness) {
        let [dev, other] = active_profiles(harness).await;
        let now = harness.now();
        let jlore = "POST /api/dev/jlore";
        let rating = "PUT /api/admin/rating";
        let wrote = [
            (dev.id.as_str(), jlore, now),
            (other.id.as_str(), jlore, now + 1),
            (dev.id.as_str(), rating, now + 2),
            (other.id.as_str(), rating, now + 3),
            (dev.id.as_str(), jlore, now + 4),
        ];
        let mut ids = Vec::new();
        for (who, route, at) in wrote {
            ids.push(q!(harness, admin_actions_append(&action(who, route, at))));
        }
        let order = |rows: Vec<jackioh_server::admin::store::AdminAction>| -> Vec<i64> {
            rows.into_iter().map(|row| row.id).collect()
        };
        let first = q!(harness, admin_actions_page(&AdminActionFilter::default(), 2));
        assert_eq!(order(first.clone()), vec![ids[4], ids[3]], "{}", harness.name);
        let second = q!(
            harness,
            admin_actions_page(
                &AdminActionFilter { before_id: Some(first[1].id), ..AdminActionFilter::default() },
                2
            )
        );
        assert_eq!(order(second.clone()), vec![ids[2], ids[1]], "{}", harness.name);
        let third = q!(
            harness,
            admin_actions_page(
                &AdminActionFilter { before_id: Some(second[1].id), ..AdminActionFilter::default() },
                2
            )
        );
        assert_eq!(order(third), vec![ids[0]], "{}", harness.name);

        let of_dev = q!(
            harness,
            admin_actions_page(
                &AdminActionFilter { profile_id: Some(dev.id.clone()), ..AdminActionFilter::default() },
                2
            )
        );
        assert_eq!(order(of_dev), vec![ids[4], ids[2]], "{}", harness.name);
        let of_rating = q!(
            harness,
            admin_actions_page(
                &AdminActionFilter { route: Some(rating.to_string()), ..AdminActionFilter::default() },
                2
            )
        );
        assert_eq!(order(of_rating), vec![ids[3], ids[2]], "{}", harness.name);
        let of_dev_rating = q!(
            harness,
            admin_actions_page(
                &AdminActionFilter {
                    profile_id: Some(dev.id.clone()),
                    route: Some(rating.to_string()),
                    ..AdminActionFilter::default()
                },
                2
            )
        );
        assert_eq!(order(of_dev_rating), vec![ids[2]], "{}", harness.name);
        let past_oldest = q!(
            harness,
            admin_actions_page(
                &AdminActionFilter { before_id: Some(ids[0]), ..AdminActionFilter::default() },
                2
            )
        );
        assert!(past_oldest.is_empty(), "{}: nothing older", harness.name);
        let unknown = q!(
            harness,
            admin_actions_page(
                &AdminActionFilter {
                    profile_id: Some("no such account".to_string()),
                    ..AdminActionFilter::default()
                },
                2
            )
        );
        assert!(unknown.is_empty(), "{}", harness.name);
    }

    /// Every row appears once when `at` and `id` disagree: `before_id` follows the `(at desc, id desc)`
    /// sort key, not the row id.
    async fn audit_pages_when_at_and_id_disagree(harness: &StoreHarness) {
        let dev = active_profile(harness, None).await;
        let now = harness.now();
        let mut ids = Vec::new();
        for at in [now + 1, now, now + 2] {
            ids.push(q!(harness, admin_actions_append(&action(dev.id.as_str(), "POST /api/dev/jlore", at))));
        }
        let first = q!(harness, admin_actions_page(&AdminActionFilter::default(), 2));
        let second = q!(
            harness,
            admin_actions_page(
                &AdminActionFilter { before_id: Some(first[1].id), ..AdminActionFilter::default() },
                2
            )
        );
        let mut seen: Vec<i64> = first.iter().chain(second.iter()).map(|row| row.id).collect();
        seen.sort_unstable();
        let mut all = ids.clone();
        all.sort_unstable();
        assert_eq!(seen, all, "{}: every row exactly once", harness.name);
    }

    /// `since` and `until` bound `at` inclusively, compose with the other filters and `before_id`
    /// paging, newest first.
    async fn audit_pages_by_since_and_until(harness: &StoreHarness) {
        let [dev, other] = active_profiles(harness).await;
        let now = harness.now();
        let jlore = "POST /api/dev/jlore";
        let rating = "PUT /api/admin/rating";
        let wrote = [
            (dev.id.as_str(), jlore, now),
            (other.id.as_str(), jlore, now + 1),
            (dev.id.as_str(), rating, now + 2),
            (other.id.as_str(), rating, now + 2),
            (dev.id.as_str(), jlore, now + 4),
        ];
        let mut ids = Vec::new();
        for (who, route, at) in wrote {
            ids.push(q!(harness, admin_actions_append(&action(who, route, at))));
        }
        let order = |rows: Vec<jackioh_server::admin::store::AdminAction>| -> Vec<i64> {
            rows.into_iter().map(|row| row.id).collect()
        };
        let window = |since: Option<i64>, until: Option<i64>| AdminActionFilter {
            since,
            until,
            ..AdminActionFilter::default()
        };
        let middle = q!(harness, admin_actions_page(&window(Some(now + 1), Some(now + 2)), 10));
        assert_eq!(order(middle), vec![ids[3], ids[2], ids[1]], "{}", harness.name);
        let point = q!(harness, admin_actions_page(&window(Some(now + 2), Some(now + 2)), 10));
        assert_eq!(order(point), vec![ids[3], ids[2]], "{}", harness.name);
        let from = q!(harness, admin_actions_page(&window(Some(now + 2), None), 10));
        assert_eq!(order(from), vec![ids[4], ids[3], ids[2]], "{}", harness.name);
        let to = q!(harness, admin_actions_page(&window(None, Some(now + 1)), 10));
        assert_eq!(order(to), vec![ids[1], ids[0]], "{}", harness.name);
        let of_dev = q!(
            harness,
            admin_actions_page(
                &AdminActionFilter {
                    profile_id: Some(dev.id.clone()),
                    ..window(Some(now + 1), Some(now + 2))
                },
                10
            )
        );
        assert_eq!(order(of_dev), vec![ids[2]], "{}", harness.name);
        let of_jlore = q!(
            harness,
            admin_actions_page(
                &AdminActionFilter { route: Some(jlore.to_string()), ..window(Some(now + 1), Some(now + 2)) },
                10
            )
        );
        assert_eq!(order(of_jlore), vec![ids[1]], "{}", harness.name);
        let first = q!(harness, admin_actions_page(&window(Some(now + 1), Some(now + 2)), 2));
        assert_eq!(order(first.clone()), vec![ids[3], ids[2]], "{}", harness.name);
        let second = q!(
            harness,
            admin_actions_page(
                &AdminActionFilter { before_id: Some(first[1].id), ..window(Some(now + 1), Some(now + 2)) },
                2
            )
        );
        assert_eq!(order(second.clone()), vec![ids[1]], "{}", harness.name);
        let past_oldest = q!(
            harness,
            admin_actions_page(
                &AdminActionFilter { before_id: Some(second[0].id), ..window(Some(now + 1), Some(now + 2)) },
                2
            )
        );
        assert!(past_oldest.is_empty(), "{}: nothing older in the window", harness.name);
        let empty = q!(harness, admin_actions_page(&window(Some(now + 10), Some(now + 20)), 10));
        assert!(empty.is_empty(), "{}", harness.name);
    }

    fn glicko(rating: f64) -> Glicko {
        Glicko { rating, deviation: 120.0, volatility: 0.06 }
    }

    /// R3074001: a ladder is hand-set once, keeping the first earned rating; a second keep writes
    /// nothing; a clear answers the row once; the rating ledger keeps every change marked `dev` and
    /// refuses an unmarked one; both go with their account.
    async fn r3074001_a_hand_set_rating_keeps_the_first_earned_one_and_clears_once(harness: &StoreHarness) {
        let dev = active_profile(harness, None).await;
        let now = harness.now();
        let held = |ladder: Ladder, rating: f64| HandSetRating {
            profile_id: dev.id.clone(),
            ladder,
            earned: glicko(rating),
            set_at: now,
        };
        assert!(q!(harness, admin_hand_set_get(&dev.id)).is_empty());
        assert!(q!(harness, admin_hand_set_keep(&held(Ladder::Random, 1100.0))));
        assert!(q!(harness, admin_hand_set_keep(&held(Ladder::Constructed, 1000.0))));
        assert!(!q!(harness, admin_hand_set_keep(&held(Ladder::Constructed, 2500.0))));
        assert_eq!(
            q!(harness, admin_hand_set_get(&dev.id)),
            vec![held(Ladder::Constructed, 1000.0), held(Ladder::Random, 1100.0)],
            "{}: Constructed first, the first earned rating kept",
            harness.name
        );
        assert_eq!(
            q!(harness, admin_hand_set_clear(&dev.id, Ladder::Constructed)),
            Some(held(Ladder::Constructed, 1000.0))
        );
        assert_eq!(q!(harness, admin_hand_set_clear(&dev.id, Ladder::Constructed)), None);
        assert_eq!(q!(harness, admin_hand_set_get(&dev.id)).len(), 1);

        let grant = |change: RatingChange, before: f64, after: f64, at: i64| RatingGrant {
            profile_id: dev.id.clone(),
            ladder: Ladder::Constructed,
            change,
            before: glicko(before),
            after: glicko(after),
            dev: true,
            at,
        };
        q!(harness, admin_rating_grants_append(&grant(RatingChange::Set, 1000.0, 2000.0, now)));
        q!(harness, admin_rating_grants_append(&grant(RatingChange::Reset, 2000.0, 1000.0, now + 1)));
        assert_eq!(
            q!(harness, admin_rating_grants_of(&dev.id)),
            vec![
                grant(RatingChange::Set, 1000.0, 2000.0, now),
                grant(RatingChange::Reset, 2000.0, 1000.0, now + 1),
            ]
        );
        let unmarked = RatingGrant { dev: false, ..grant(RatingChange::Set, 1.0, 2.0, now) };
        assert!(call!(harness, admin_rating_grants_append(&unmarked)).is_err());

        assert!(q!(harness, profiles_remove(&dev.id)));
        assert!(q!(harness, admin_hand_set_get(&dev.id)).is_empty());
        assert!(q!(harness, admin_rating_grants_of(&dev.id)).is_empty());
    }

    /// R606, #9579: the counts are the whole season's by the shared `counts`, for each rating: over bots
    /// (R640000), a banned account (R3290000), a hand-set rating on each kind of server, rows still placing,
    /// a rating level with another, ids left out, and the other ladder's rows.
    async fn r606_the_placed_counts_are_the_whole_seasons(harness: &StoreHarness) {
        let people: [Profile; 7] = active_profiles(harness).await;
        let now = harness.now();
        let season: Season = from(json!({ "id": "v9.9", "patchVersion": "v9.9.1", "startedAt": now }));
        q!(harness, ranked_create_season(&season));
        let row = |profile_id: &str, format: Ladder, ladder: Option<i32>| SeasonRank {
            format,
            games: 10,
            ladder,
            ..fresh_rank(&season.id, profile_id, now)
        };
        for (n, person) in people.iter().enumerate() {
            // The last is still placing.
            let ladder = (n < 6).then_some(20);
            q!(harness, ranked_put_rank(&row(&person.id, Ladder::Constructed, ladder)));
            let rating = 1000.0 + 100.0 * (n / 2) as f64;
            q!(harness, profiles_set_glicko(&person.id, Ladder::Constructed, &glicko(rating)));
            q!(harness, profiles_set_glicko(&person.id, Ladder::Random, &glicko(3000.0)));
        }
        q!(harness, ranked_put_rank(&row(&people[0].id, Ladder::Random, Some(20))));
        q!(harness, profiles_set_status(&people[1].id, status("banned")));
        q!(
            harness,
            admin_hand_set_keep(&HandSetRating {
                profile_id: people[2].id.clone(),
                ladder: Ladder::Constructed,
                earned: glicko(1000.0),
                set_at: now,
            })
        );
        let bot = super::bots::new_bot(2, now - 1_000, 1000.0);
        q!(harness, bots_create(&bot));
        q!(harness, ranked_put_rank(&row(&bot.profile_id, Ladder::Constructed, Some(20))));

        let out = vec![people[5].id.clone(), id(), String::new()];
        for ladder in Ladder::ALL {
            let whole = q!(harness, ranked_standings(&season.id, ladder));
            for strict in [false, true] {
                for excluding in [&[] as &[String], &out] {
                    let placed: Vec<f64> = whole
                        .iter()
                        .filter(|standing| {
                            standing.rank.ladder.is_some()
                                && jackioh_server::ranked::board::counts(standing, strict)
                                && !excluding.contains(&standing.rank.profile_id)
                        })
                        .map(|standing| standing.rating)
                        .collect();
                    let ratings = [1100.0, 1150.0];
                    let counted =
                        q!(harness, ranked_placed_counts(&season.id, ladder, ratings, excluding, strict));
                    let expected = ratings.map(|rating| PlacedCounts::of(rating, &placed));
                    assert_eq!(counted, expected, "{}: {ladder:?}, strict {strict}", harness.name);
                }
            }
        }
        let every =
            q!(harness, ranked_placed_counts(&season.id, Ladder::Constructed, [1100.0, 1150.0], &[], false));
        assert_eq!(every[0], PlacedCounts { total: 5, below: 1, level: 2 }, "{}", harness.name);
        assert_eq!(every[1], PlacedCounts { total: 5, below: 3, level: 0 }, "{}", harness.name);
    }

    async fn r3074001_standings_mark_a_hand_set_ladder(harness: &StoreHarness) {
        let [dev, other] = active_profiles(harness).await;
        let now = harness.now();
        let season: Season = from(json!({ "id": "v9.9", "patchVersion": "v9.9.1", "startedAt": now }));
        q!(harness, ranked_create_season(&season));
        for ladder in Ladder::ALL {
            for profile in [&dev, &other] {
                let row = SeasonRank { format: ladder, ..fresh_rank(&season.id, &profile.id, now) };
                q!(harness, ranked_put_rank(&row));
            }
        }
        let marked = |standings: Vec<SeasonStanding>| -> Vec<(String, bool)> {
            standings.into_iter().map(|standing| (standing.rank.profile_id, standing.hand_set)).collect()
        };
        let mut expected = vec![(dev.id.clone(), false), (other.id.clone(), false)];
        expected.sort();
        assert_eq!(marked(q!(harness, ranked_standings(&season.id, Ladder::Constructed))), expected);

        q!(
            harness,
            admin_hand_set_keep(&HandSetRating {
                profile_id: dev.id.clone(),
                ladder: Ladder::Constructed,
                earned: glicko(1000.0),
                set_at: now,
            })
        );
        let mut expected = vec![(dev.id.clone(), true), (other.id.clone(), false)];
        expected.sort();
        assert_eq!(
            marked(q!(harness, ranked_standings(&season.id, Ladder::Constructed))),
            expected,
            "{}",
            harness.name
        );
        assert_eq!(
            marked(q!(
                harness,
                ranked_standings_subset(
                    &season.id,
                    Ladder::Constructed,
                    std::slice::from_ref(&dev.id),
                    i32::MAX
                )
            )),
            vec![(dev.id.clone(), true)]
        );
        assert!(
            q!(harness, ranked_standings(&season.id, Ladder::Random))
                .iter()
                .all(|standing| !standing.hand_set),
            "{}: the other ladder is its own",
            harness.name
        );
    }

    fn post(id: &str, posted_at: i64, posted_by: &str) -> NewsPost {
        NewsPost {
            id: id.to_string(),
            title: format!("Title of {id}"),
            summary: "Plain text.".to_string(),
            posted_at,
            posted_by: Some(posted_by.to_string()),
            taken_down_at: None,
        }
    }

    /// R3074003: a post is kept under a free `post-` id, listed newest first, standing only inside its
    /// window and until taken down, once; a deleted author's posts stay and forget who.
    async fn r3074003_posts_are_kept_listed_and_taken_down_once(harness: &StoreHarness) {
        let dev = active_profile(harness, None).await;
        let now = harness.now();
        let older = post("post-older", now - 10, &dev.id);
        let b = post("post-b", now, &dev.id);
        let a = post("post-a", now, &dev.id);
        for written in [&older, &b, &a] {
            q!(harness, admin_posts_create(written));
        }
        assert!(call!(harness, admin_posts_create(&post("post-a", now, &dev.id))).is_err(), "a taken id");
        for refused in ["news-1", "post-", "post-Upper", "post--x", "post-a b", "patch-v0-5-11d"] {
            assert!(
                call!(harness, admin_posts_create(&post(refused, now, &dev.id))).is_err(),
                "{}: {refused}",
                harness.name
            );
        }
        let blank = NewsPost { title: "  ".to_string(), ..post("post-blank", now, &dev.id) };
        assert!(call!(harness, admin_posts_create(&blank)).is_err());

        assert_eq!(q!(harness, admin_posts_get("post-a")), Some(a.clone()));
        assert_eq!(q!(harness, admin_posts_get("post-none")), None);
        let ids = |posts: Vec<NewsPost>| -> Vec<String> { posts.into_iter().map(|post| post.id).collect() };
        assert_eq!(
            ids(q!(harness, admin_posts_recent(10))),
            vec!["post-a", "post-b", "post-older"],
            "{}",
            harness.name
        );
        assert_eq!(ids(q!(harness, admin_posts_recent(1))), vec!["post-a"]);
        assert_eq!(ids(q!(harness, admin_posts_standing(now - 5, now))), vec!["post-a", "post-b"]);
        assert_eq!(
            ids(q!(harness, admin_posts_standing(now - 10, now - 10))),
            vec!["post-older"],
            "{}: both ends inside",
            harness.name
        );

        let down = q!(harness, admin_posts_take_down("post-a", now + 5));
        assert_eq!(down, Some(NewsPost { taken_down_at: Some(now + 5), ..a.clone() }));
        assert_eq!(q!(harness, admin_posts_take_down("post-a", now + 6)), None, "once");
        assert_eq!(q!(harness, admin_posts_take_down("post-none", now)), None);
        assert_eq!(ids(q!(harness, admin_posts_standing(now - 5, now + 10))), vec!["post-b"]);
        assert_eq!(q!(harness, admin_posts_recent(10)).len(), 3, "a post taken down stays");

        assert!(q!(harness, profiles_remove(&dev.id)));
        let kept = q!(harness, admin_posts_recent(10));
        assert_eq!(kept.len(), 3, "{}", harness.name);
        assert!(kept.iter().all(|post| post.posted_by.is_none()), "{}: {kept:?}", harness.name);
    }

    both_stores!(
        r3074000_an_audit_row_is_kept_newest_first_and_outlives_its_account,
        audit_pages_by_cursor_and_filter,
        audit_pages_when_at_and_id_disagree,
        audit_pages_by_since_and_until,
        r3074001_a_hand_set_rating_keeps_the_first_earned_one_and_clears_once,
        r3074001_standings_mark_a_hand_set_ladder,
        r606_the_placed_counts_are_the_whole_seasons,
        r3074003_posts_are_kept_listed_and_taken_down_once,
    );
}

mod moderate_audit {
    //! #4141: each moderation lever (`cli::moderate`) that changes something writes one audit row with
    //! no profile, through both stores; one that changes nothing writes none.

    use super::*;
    use jackioh_server::admin::store::{
        AdminAction, AdminActionFilter, MODERATE_BAN_ROUTE, MODERATE_NEW_ACCOUNTS_ROUTE, MODERATE_ROUTES,
        MODERATE_UNBAN_ROUTE, NewAdminAction,
    };
    use jackioh_server::cli::moderate::{ban_profile, set_new_accounts, unban_profile};

    /// A profile id no account has: a uuid, since Postgres binds the id as one.
    const UNKNOWN_PROFILE: &str = "d0000000-0000-4000-8000-000000414100";

    async fn audit(harness: &StoreHarness) -> Vec<AdminAction> {
        q!(harness, admin_actions_page(&AdminActionFilter::default(), 10))
    }

    /// `row` is a lever's: no profile, `route`, and the request and the states before and after.
    fn assert_lever_row(
        harness: &StoreHarness,
        row: &AdminAction,
        route: &str,
        request: Value,
        before: Value,
        after: Value,
    ) {
        assert_eq!(
            (row.profile_id.as_deref(), row.route.as_str(), &row.request, &row.before, &row.after),
            (None, route, &request, &before, &after),
            "{}",
            harness.name
        );
    }

    /// A ban and an unban that change the status each write a row naming the account and the status
    /// before and after; an `already …`, an unknown profile and a pending account's unban write none.
    async fn ban_and_unban_write_a_row_each_and_a_no_op_none(harness: &StoreHarness) {
        let profile = active_profile(harness, None).await;
        let id = profile.id.as_str();
        let request = json!({ "profileId": id });

        assert_eq!(ban_profile(&harness.db, id).await.expect("the ban lands"), format!("banned {id}"));
        let rows = audit(harness).await;
        assert_eq!(rows.len(), 1, "{}: {rows:?}", harness.name);
        assert_lever_row(
            harness,
            &rows[0],
            MODERATE_BAN_ROUTE,
            request.clone(),
            json!({ "status": "active" }),
            json!({ "status": "banned" }),
        );

        assert_eq!(
            ban_profile(&harness.db, id).await.expect("the second ban answers"),
            format!("already banned {id}")
        );
        let error = ban_profile(&harness.db, UNKNOWN_PROFILE)
            .await
            .expect_err("an unknown profile is refused")
            .to_string();
        assert_eq!(error, format!("no such profile {UNKNOWN_PROFILE}"));
        assert_eq!(audit(harness).await.len(), 1, "{}", harness.name);

        assert_eq!(unban_profile(&harness.db, id).await.expect("the unban lands"), format!("unbanned {id}"));
        let rows = audit(harness).await;
        assert_eq!(rows.len(), 2, "{}: {rows:?}", harness.name);
        assert_lever_row(
            harness,
            &rows[0],
            MODERATE_UNBAN_ROUTE,
            request,
            json!({ "status": "banned" }),
            json!({ "status": "active" }),
        );

        assert_eq!(
            unban_profile(&harness.db, id).await.expect("the second unban answers"),
            format!("already active {id}")
        );
        let pending = pending_profile(harness, None).await;
        let error = unban_profile(&harness.db, &pending.id)
            .await
            .expect_err("a pending account is refused")
            .to_string();
        assert!(error.contains("pending"), "{}: {error}", harness.name);
        let error = unban_profile(&harness.db, UNKNOWN_PROFILE)
            .await
            .expect_err("an unknown profile is refused")
            .to_string();
        assert_eq!(error, format!("no such profile {UNKNOWN_PROFILE}"));
        assert_eq!(audit(harness).await.len(), 2, "{}", harness.name);

        assert_eq!(
            ban_profile(&harness.db, &pending.id).await.expect("the pending ban lands"),
            format!("banned {}", pending.id)
        );
        let rows = audit(harness).await;
        assert_eq!(rows.len(), 3, "{}: {rows:?}", harness.name);
        assert_lever_row(
            harness,
            &rows[0],
            MODERATE_BAN_ROUTE,
            json!({ "profileId": pending.id }),
            json!({ "status": "pending" }),
            json!({ "status": "banned" }),
        );
    }

    async fn r10423003_the_pause_writes_a_row_only_when_the_switch_moves(harness: &StoreHarness) {
        assert_eq!(
            set_new_accounts(&harness.db, false).await.expect("the switch flips"),
            "new accounts paused"
        );
        assert_eq!(
            set_new_accounts(&harness.db, false).await.expect("the switch answers"),
            "new accounts already paused"
        );
        let rows = audit(harness).await;
        assert_eq!(rows.len(), 1, "{}: {rows:?}", harness.name);
        assert_lever_row(
            harness,
            &rows[0],
            MODERATE_NEW_ACCOUNTS_ROUTE,
            json!({ "enabled": false }),
            json!({ "enabled": true }),
            json!({ "enabled": false }),
        );

        assert_eq!(
            set_new_accounts(&harness.db, true).await.expect("the switch flips"),
            "new accounts resumed"
        );
        assert_eq!(
            set_new_accounts(&harness.db, true).await.expect("the switch answers"),
            "new accounts already resumed"
        );
        let rows = audit(harness).await;
        assert_eq!(rows.len(), 2, "{}: {rows:?}", harness.name);
        assert_lever_row(
            harness,
            &rows[0],
            MODERATE_NEW_ACCOUNTS_ROUTE,
            json!({ "enabled": true }),
            json!({ "enabled": false }),
            json!({ "enabled": true }),
        );
    }

    /// The route guard takes each lever's route, with no profile, and refuses every name near one
    /// (an allow list, not a prefix).
    async fn the_route_guard_takes_each_lever_and_no_name_near_one(harness: &StoreHarness) {
        for route in MODERATE_ROUTES {
            q!(
                harness,
                admin_actions_append(&NewAdminAction::lever(
                    route,
                    json!({}),
                    json!({}),
                    json!({}),
                    harness.now(),
                ))
            );
        }
        for near in [
            "CLI moderate ban ",
            " CLI moderate ban",
            "cli moderate ban",
            "CLI moderate",
            "CLI moderate ban extra",
            "CLI moderate chat-reports",
            "CLI moderate new-accounts on",
            "CLI moderate new-accounts on",
            "CLI mint-code",
        ] {
            let outcome = call!(
                harness,
                admin_actions_append(&NewAdminAction::lever(
                    near,
                    json!({}),
                    json!({}),
                    json!({}),
                    harness.now(),
                ))
            );
            assert!(outcome.is_err(), "{}: {near:?} was taken", harness.name);
        }
        let routes: Vec<String> = audit(harness).await.into_iter().map(|row| row.route).collect();
        let mut levers: Vec<String> = MODERATE_ROUTES.iter().map(|route| route.to_string()).collect();
        levers.reverse();
        assert_eq!(routes, levers, "{}", harness.name);
    }

    both_stores!(
        ban_and_unban_write_a_row_each_and_a_no_op_none,
        r10423003_the_pause_writes_a_row_only_when_the_switch_moves,
        the_route_guard_takes_each_lever_and_no_name_near_one,
    );
}

mod r3290000_banned_standings {
    use super::*;

    /// R3290000: a season row reads `banned` from its player's `profiles.status`, on every ladder and
    /// in both standings reads, and `false` again once the ban is lifted.
    async fn r3290000_standings_mark_a_banned_account(harness: &StoreHarness) {
        let [banned, other] = active_profiles(harness).await;
        let now = harness.now();
        let season: Season = from(json!({ "id": "v9.8", "patchVersion": "v9.8.1", "startedAt": now }));
        q!(harness, ranked_create_season(&season));
        for ladder in Ladder::ALL {
            for profile in [&banned, &other] {
                let row = SeasonRank { format: ladder, ..fresh_rank(&season.id, &profile.id, now) };
                q!(harness, ranked_put_rank(&row));
            }
        }
        let marked = |standings: Vec<SeasonStanding>| -> Vec<(String, bool)> {
            standings.into_iter().map(|standing| (standing.rank.profile_id, standing.banned)).collect()
        };
        for (account, is_banned) in [("active", false), ("banned", true), ("active", false)] {
            q!(harness, profiles_set_status(&banned.id, status(account)));
            let mut whole = vec![(banned.id.clone(), is_banned), (other.id.clone(), false)];
            whole.sort();
            for ladder in Ladder::ALL {
                assert_eq!(
                    marked(q!(harness, ranked_standings(&season.id, ladder))),
                    whole,
                    "{}: {account}, {ladder:?}",
                    harness.name
                );
                assert_eq!(
                    marked(q!(
                        harness,
                        ranked_standings_subset(
                            &season.id,
                            ladder,
                            std::slice::from_ref(&banned.id),
                            i32::MAX
                        )
                    )),
                    vec![(banned.id.clone(), is_banned)],
                    "{}: {account}, {ladder:?}, the subset",
                    harness.name
                );
            }
        }
    }

    both_stores!(r3290000_standings_mark_a_banned_account);
}

/// SPEC §9.13 (migration 0089, #3727): daily games beside their matches, their invites, their notice
/// settings and the browsers' push subscriptions.
mod daily {
    use super::*;
    use jackioh_engine::PerPlayer;
    use jackioh_server::config::DAILY_MAX_ACTIVE_GAMES;
    use jackioh_server::db::store::{
        DailyGameRow, DailyInviteKind, DailyInviteRow, DailyInviteState, DailyNotifyRow, PushSubRow,
        QueueMode,
    };
    use jackioh_shared::config::MS_PER_DAY;
    use jackioh_shared::host::daily::{DailyBoard, DailyClock, DailyHold};

    const DAYS: i32 = 3;

    fn clock(days: i32, holder: PlayerId, since: i64) -> DailyClock {
        DailyClock {
            per_move_days: days,
            holds: vec![DailyHold {
                player: holder,
                key: format!("1:{}", holder.as_str()),
                since,
                deadline: since + i64::from(days) * MS_PER_DAY,
            }],
        }
    }

    fn board(turn: i32) -> DailyBoard {
        DailyBoard { turn, life: PerPlayer::new(30, 28), seats_swapped: false, result: None }
    }

    /// The match row first (`daily_games.match_id` is its foreign key).
    async fn daily_game(
        harness: &StoreHarness,
        p1: &str,
        p2: &str,
        created_at: i64,
        next_deadline_at: Option<i64>,
    ) -> DailyGameRow {
        let row = match_row(&id(), p1, p2, harness, created_at);
        q!(harness, matches_create(&row));
        let game = DailyGameRow {
            match_id: row.id.clone(),
            players: (p1.to_string(), p2.to_string()),
            mode: QueueMode::Bo1,
            per_move_days: DAYS,
            clock: clock(DAYS, PlayerId::P1, created_at),
            board: board(1),
            next_deadline_at,
            seq: 0,
            created_at,
            ended_at: None,
        };
        q!(harness, daily_games_create(&game));
        game
    }

    fn invite(
        kind: DailyInviteKind,
        from_profile: &str,
        to_profile: Option<&str>,
        mode: QueueMode,
        days: i32,
        at: i64,
        expires_at: i64,
    ) -> DailyInviteRow {
        DailyInviteRow {
            id: id(),
            kind,
            from_profile: from_profile.to_string(),
            to_profile: to_profile.map(str::to_string),
            mode,
            per_move_days: days,
            choice: json!({ "deck": { "name": "Aggro", "cards": ["core-001", "core-002"] } }),
            state: DailyInviteState::Open,
            match_id: None,
            created_at: at,
            expires_at,
        }
    }

    fn challenge(from_profile: &str, to_profile: &str, at: i64, expires_at: i64) -> DailyInviteRow {
        invite(
            DailyInviteKind::Challenge,
            from_profile,
            Some(to_profile),
            QueueMode::Bo1,
            DAYS,
            at,
            expires_at,
        )
    }

    fn seek(from_profile: &str, mode: QueueMode, days: i32, at: i64, expires_at: i64) -> DailyInviteRow {
        invite(DailyInviteKind::Seek, from_profile, None, mode, days, at, expires_at)
    }

    fn match_ids(rows: &[DailyGameRow]) -> Vec<String> {
        rows.iter().map(|row| row.match_id.clone()).collect()
    }

    fn state_of(row: Option<DailyInviteRow>) -> DailyInviteState {
        must(row, "the invite").state
    }

    /// R5440000: what `seek` does in two statements: the oldest fitting seek is read, then claimed by
    /// its id. `None` when none fits or the claim is refused.
    async fn take(
        harness: &StoreHarness,
        mode: QueueMode,
        days: i32,
        me: &str,
        match_id: &str,
        now: i64,
    ) -> Option<DailyInviteRow> {
        let waiting = q!(harness, daily_seek_peek(mode, days, FormatPick::All, me, now))?;
        q!(harness, daily_seek_claim(&waiting.id, (mode, days, FormatPick::All), me, match_id, now))
    }

    fn push_sub(profile_id: &str, endpoint: &str, at: i64) -> PushSubRow {
        PushSubRow {
            id: id(),
            profile_id: profile_id.to_string(),
            endpoint: endpoint.to_string(),
            p256dh: format!("p256dh-{endpoint}"),
            auth: format!("auth-{endpoint}"),
            created_at: at,
        }
    }

    /// §9.13: a daily game is one row beside its match; a player's list is the running games either
    /// seat, oldest first, then the newest ended up to the count; a move writes a running game only.
    async fn s913_daily_games_round_trip_list_and_end(harness: &StoreHarness) {
        let [a, b, c] = active_profiles(harness).await;
        let now = harness.now();
        let first = daily_game(harness, &a.id, &b.id, now - 3_000, Some(now + 1_000)).await;
        let second = daily_game(harness, &c.id, &a.id, now - 2_000, Some(now + 2_000)).await;
        let third = daily_game(harness, &a.id, &c.id, now - 1_000, Some(now + 3_000)).await;

        assert!(
            call!(harness, daily_games_create(&first)).is_err(),
            "{}: a second daily game for one match",
            harness.name
        );
        let orphan = DailyGameRow { match_id: id(), ..first.clone() };
        assert!(
            call!(harness, daily_games_create(&orphan)).is_err(),
            "{}: a daily game with no match row",
            harness.name
        );
        let bo3 = DailyGameRow { match_id: id(), mode: QueueMode::Bo3, ..first.clone() };
        q!(harness, matches_create(&match_row(&bo3.match_id, &a.id, &b.id, harness, now)));
        assert!(
            call!(harness, daily_games_create(&bo3)).is_err(),
            "{}: a Best-of-3 daily game",
            harness.name
        );
        let two_days = DailyGameRow { per_move_days: 2, ..bo3.clone() };
        assert!(
            call!(harness, daily_games_create(&DailyGameRow { mode: QueueMode::Bo1, ..two_days })).is_err(),
            "{}: two days per move",
            harness.name
        );

        assert_eq!(q!(harness, daily_games_get(&first.match_id)), Some(first.clone()));
        assert_eq!(q!(harness, daily_games_get(&id())), None);
        assert_eq!(q!(harness, daily_games_get("not-a-uuid")), None);
        assert_eq!(
            match_ids(&q!(harness, daily_games_of(&a.id, 10))),
            match_ids(&[first.clone(), second.clone(), third.clone()]),
            "{}",
            harness.name
        );
        assert_eq!(match_ids(&q!(harness, daily_games_of(&b.id, 10))), vec![first.match_id.clone()]);
        assert!(q!(harness, daily_games_of("not-a-uuid", 10)).is_empty());

        let moved = clock(DAYS, PlayerId::P2, now);
        assert!(q!(harness, daily_games_put(&first.match_id, 0, &moved, &board(2), Some(now + 9_000), None)));
        let read = must(q!(harness, daily_games_get(&first.match_id)), "the moved game");
        assert_eq!(
            (read.clock.clone(), read.board.clone(), read.next_deadline_at, read.seq, read.ended_at),
            (moved.clone(), board(2), Some(now + 9_000), 1, None),
            "{}",
            harness.name
        );
        // Two requests that read one seq: the second writes nothing, so the clock stays the logged move's.
        assert!(
            !q!(harness, daily_games_put(&first.match_id, 0, &DailyClock::new(DAYS), &board(7), None, None)),
            "{}: a write after a seq already moved on",
            harness.name
        );
        assert!(
            !q!(harness, daily_games_put(&first.match_id, 5, &DailyClock::new(DAYS), &board(7), None, None)),
            "{}: a write after a seq not yet reached",
            harness.name
        );
        assert_eq!(q!(harness, daily_games_get(&first.match_id)), Some(read), "{}", harness.name);
        let over = DailyClock::new(DAYS);
        let ended =
            DailyBoard { result: Some(from(json!({ "winner": "p1", "reason": "concede" }))), ..board(4) };
        assert!(q!(harness, daily_games_put(&second.match_id, 0, &over, &ended, None, Some(now - 500))));
        assert!(q!(harness, daily_games_put(&third.match_id, 0, &over, &ended, None, Some(now - 100))));
        assert!(
            !q!(harness, daily_games_put(&third.match_id, 1, &moved, &board(9), Some(now), None)),
            "{}: an ended game is written again",
            harness.name
        );
        assert!(!q!(harness, daily_games_put(&id(), 0, &moved, &board(9), None, None)));
        let third_read = must(q!(harness, daily_games_get(&third.match_id)), "the ended game");
        assert_eq!(
            (third_read.board, third_read.ended_at, third_read.next_deadline_at),
            (ended.clone(), Some(now - 100), None)
        );

        assert_eq!(
            match_ids(&q!(harness, daily_games_of(&a.id, 10))),
            match_ids(&[first.clone(), third.clone(), second.clone()]),
            "{}",
            harness.name
        );
        assert_eq!(
            match_ids(&q!(harness, daily_games_of(&a.id, 1))),
            match_ids(&[first.clone(), third.clone()])
        );
        assert_eq!(match_ids(&q!(harness, daily_games_of(&a.id, 0))), vec![first.match_id.clone()]);
        assert_eq!(match_ids(&q!(harness, daily_games_running())), vec![first.match_id.clone()]);
    }

    /// §9.13: the sweep reads running games past their earliest deadline, and games over whose match
    /// is still `live` (a failed result write), earliest first; `matches_live` (the reaper's and a
    /// restart's read) leaves every daily match out.
    async fn s913_daily_games_due_by_deadline_and_left_out_of_the_live_matches(harness: &StoreHarness) {
        let [a, b] = active_profiles(harness).await;
        let now = harness.now();
        let live = match_row(&id(), &a.id, &b.id, harness, now);
        q!(harness, matches_create(&live));
        let late = daily_game(harness, &a.id, &b.id, now - 5_000, Some(now - 10)).await;
        let later = daily_game(harness, &b.id, &a.id, now - 4_000, Some(now + 60_000)).await;
        let ended = daily_game(harness, &a.id, &b.id, now - 3_000, Some(now - 20)).await;
        let unheld = daily_game(harness, &b.id, &a.id, now - 2_000, None).await;
        let latest = daily_game(harness, &a.id, &b.id, now - 1_000, Some(now - 30)).await;
        let at_now = daily_game(harness, &b.id, &a.id, now - 500, Some(now)).await;
        let finished = daily_game(harness, &a.id, &b.id, now - 400, Some(now - 40)).await;
        assert!(q!(
            harness,
            daily_games_put(
                &ended.match_id,
                0,
                &DailyClock::new(DAYS),
                &board(3),
                Some(now - 20),
                Some(now - 1)
            )
        ));
        assert!(q!(
            harness,
            daily_games_put(&finished.match_id, 0, &DailyClock::new(DAYS), &board(3), None, Some(now - 2))
        ));
        q!(harness, matches_finish(&finished.match_id, now));
        let unwritten = daily_game(harness, &b.id, &a.id, now - 300, None).await;
        assert!(q!(
            harness,
            daily_games_put(&unwritten.match_id, 0, &DailyClock::new(DAYS), &board(3), None, Some(now - 25))
        ));
        let written = daily_game(harness, &a.id, &b.id, now - 200, None).await;
        assert!(q!(
            harness,
            daily_games_put(&written.match_id, 0, &DailyClock::new(DAYS), &board(3), None, Some(now - 5))
        ));
        q!(harness, matches_finish(&written.match_id, now));
        let unwritten_later = daily_game(harness, &b.id, &a.id, now - 100, None).await;
        assert!(q!(
            harness,
            daily_games_put(
                &unwritten_later.match_id,
                0,
                &DailyClock::new(DAYS),
                &board(3),
                None,
                Some(now + 60_000)
            )
        ));
        let next = daily_game(harness, &a.id, &b.id, now - 50, Some(now + 1)).await;

        assert_eq!(
            q!(harness, daily_games_due(now)),
            vec![
                latest.match_id.clone(),
                unwritten.match_id.clone(),
                late.match_id.clone(),
                ended.match_id.clone(),
                at_now.match_id.clone()
            ],
            "{}",
            harness.name
        );
        assert!(q!(harness, daily_games_due(now - 1_000)).is_empty());
        assert_eq!(
            q!(harness, daily_games_due(now + 1)),
            vec![
                latest.match_id.clone(),
                unwritten.match_id.clone(),
                late.match_id.clone(),
                ended.match_id.clone(),
                at_now.match_id.clone(),
                next.match_id.clone()
            ],
            "{}",
            harness.name
        );
        let mut tied = [unwritten_later.match_id.clone(), later.match_id.clone()];
        tied.sort();
        let due_late = q!(harness, daily_games_due(now + 60_000));
        assert_eq!(due_late.len(), 8, "{}", harness.name);
        assert_eq!(due_late[6..], tied[..], "{}", harness.name);
        assert_eq!(
            match_ids(&q!(harness, daily_games_running())),
            match_ids(&[late, later, unheld, latest, at_now, next]),
            "{}",
            harness.name
        );
        let live_ids: Vec<String> = q!(harness, matches_live()).iter().map(|row| row.id.clone()).collect();
        assert_eq!(live_ids, vec![live.id.clone()], "{}", harness.name);
        let ceiling = live.clocks.ceiling_at;
        let due_ids: Vec<String> =
            q!(harness, matches_past_ceiling(ceiling)).iter().map(|row| row.id.clone()).collect();
        assert_eq!(due_ids, vec![live.id.clone()], "{}", harness.name);
    }

    /// §9.13's cap: running games either seat, and the open seeks and challenges sent, unlapsed.
    async fn s913_daily_active_count_counts_running_games_and_open_sends(harness: &StoreHarness) {
        let [a, b, c] = active_profiles(harness).await;
        let now = harness.now();
        daily_game(harness, &a.id, &b.id, now - 5_000, Some(now + 1_000)).await;
        let ended = daily_game(harness, &b.id, &a.id, now - 4_000, Some(now + 1_000)).await;
        assert!(q!(
            harness,
            daily_games_put(&ended.match_id, 0, &DailyClock::new(DAYS), &board(3), None, Some(now))
        ));
        assert!(q!(
            harness,
            daily_invites_create(&seek(&a.id, QueueMode::Bo1, DAYS, now, now + 60_000), now)
        ));
        assert!(q!(
            harness,
            daily_invites_create(&seek(&a.id, QueueMode::Random, DAYS, now - 9_000, now - 1), now - 9_000)
        ));
        assert!(q!(harness, daily_invites_create(&challenge(&a.id, &c.id, now, now + 60_000), now)));
        assert!(q!(harness, daily_invites_create(&challenge(&b.id, &a.id, now, now + 60_000), now)));
        let declined = challenge(&a.id, &b.id, now, now + 60_000);
        assert!(q!(harness, daily_invites_create(&declined, now)));
        assert!(q!(harness, daily_invites_close(&declined.id, DailyInviteState::Declined, None)).is_some());

        assert_eq!(q!(harness, daily_active_count(&a.id, now)), 3, "{}", harness.name);
        assert_eq!(q!(harness, daily_active_count(&b.id, now)), 2, "{}", harness.name);
        assert_eq!(q!(harness, daily_active_count(&c.id, now)), 0, "{}", harness.name);
        assert_eq!(q!(harness, daily_active_count(&a.id, now + 60_000)), 1, "{}", harness.name);
    }

    /// R3727004, #3842: two sends racing for an account's twentieth place, each counting under
    /// `daily_lock_account` and writing only while the count leaves room. The first has counted and
    /// holds its transaction open as the second begins: the second's lock waits for the commit, so it
    /// counts the first's seek and is refused; without the lock both count nineteen and both write.
    async fn r3727004_two_sends_racing_for_the_last_daily_place_write_one(harness: &StoreHarness) {
        let [a, b] = active_profiles(harness).await;
        let now = harness.now();
        let cap = i64::from(DAILY_MAX_ACTIVE_GAMES);
        let (a_id, b_id) = (a.id.as_str(), b.id.as_str());
        for n in 1..cap {
            daily_game(harness, a_id, b_id, now - 10_000 + n, Some(now + 60_000)).await;
        }
        assert_eq!(q!(harness, daily_active_count(a_id, now)), cap - 1, "{}", harness.name);

        let mut first = harness.db.begin(None).await.expect("begin");
        first
            .daily_lock_account(a_id)
            .await
            .unwrap_or_else(|error| panic!("{}: the first's lock: {error}", harness.name));
        let first_held = first
            .daily_active_count(a_id, now)
            .await
            .unwrap_or_else(|error| panic!("{}: the first's count: {error}", harness.name));
        assert_eq!(first_held, cap - 1, "{}: the first's count", harness.name);
        let second = async {
            let mut t = harness.db.begin(None).await.expect("begin");
            t.daily_lock_account(a_id)
                .await
                .unwrap_or_else(|error| panic!("{}: the second's lock: {error}", harness.name));
            let held = t
                .daily_active_count(a_id, now)
                .await
                .unwrap_or_else(|error| panic!("{}: the second's count: {error}", harness.name));
            let written = if held < cap {
                t.daily_invites_create(&seek(a_id, QueueMode::Random, DAYS, now, now + 60_000), now)
                    .await
                    .unwrap_or_else(|error| panic!("{}: the second's seek: {error}", harness.name))
            } else {
                false
            };
            t.commit().await.expect("commit");
            written
        };
        let rest_of_first = async move {
            let written = first
                .daily_invites_create(&seek(a_id, QueueMode::Bo1, DAYS, now, now + 60_000), now)
                .await
                .unwrap_or_else(|error| panic!("{}: the first's seek: {error}", harness.name));
            first.commit().await.expect("commit");
            written
        };
        let (second_written, first_written) = tokio::join!(second, rest_of_first);

        assert!(first_written, "{}: the first send is written", harness.name);
        assert!(!second_written, "{}: the second send counts the first's and is refused", harness.name);
        assert_eq!(
            q!(harness, daily_active_count(a_id, now)),
            cap,
            "{}: the account holds the cap, no more",
            harness.name
        );
    }

    /// R9592000: two seekers at once for one mode and time, neither holding a seek yet. The first
    /// holds the mode and time's seeks lock as the second begins: the second's lock waits for its
    /// commit, and its peek then returns the first's seek, so the two never both wait. Shaped like
    /// `r3727004_two_sends_racing_for_the_last_daily_place_write_one`.
    async fn r9592000_two_seekers_at_once_the_second_sees_the_firsts_seek(harness: &StoreHarness) {
        let [a, b] = active_profiles(harness).await;
        let now = harness.now();
        let (a_id, b_id) = (a.id.as_str(), b.id.as_str());

        let mut first = harness.db.begin(None).await.expect("begin");
        first
            .daily_lock_seeks(QueueMode::Bo1, DAYS)
            .await
            .unwrap_or_else(|error| panic!("{}: the first's lock: {error}", harness.name));
        let second = async {
            let mut t = harness.db.begin(None).await.expect("begin");
            t.daily_lock_seeks(QueueMode::Bo1, DAYS)
                .await
                .unwrap_or_else(|error| panic!("{}: the second's lock: {error}", harness.name));
            let found = t
                .daily_seek_peek(QueueMode::Bo1, DAYS, FormatPick::All, b_id, now)
                .await
                .unwrap_or_else(|error| panic!("{}: the second's peek: {error}", harness.name));
            t.commit().await.expect("commit");
            found.map(|row| row.id)
        };
        let rest_of_first = async move {
            let made = seek(a_id, QueueMode::Bo1, DAYS, now, now + 60_000);
            let made_id = made.id.clone();
            assert!(
                first
                    .daily_invites_create(&made, now)
                    .await
                    .unwrap_or_else(|error| panic!("{}: the first's seek: {error}", harness.name)),
                "{}: the first's seek is written",
                harness.name
            );
            first.commit().await.expect("commit");
            made_id
        };
        let (found, made_id) = tokio::join!(second, rest_of_first);

        assert_eq!(found, Some(made_id), "{}: the second sees the first's seek", harness.name);
    }

    /// §9.13: one open challenge per sender and friend, one open seek per sender, mode and days; a
    /// lapsed one is expired as the next is sent; closed from open only; the schema's checks refuse
    /// what no invite may be.
    async fn s913_daily_invites_one_open_per_key_close_and_expire(harness: &StoreHarness) {
        let [a, b, c] = active_profiles(harness).await;
        let now = harness.now();
        let ab = challenge(&a.id, &b.id, now - 6_000, now + 60_000);
        let ba = challenge(&b.id, &a.id, now - 5_000, now + 60_000);
        let seek_bo1 = seek(&a.id, QueueMode::Bo1, DAYS, now - 4_000, now + 60_000);
        let seek_week = seek(&a.id, QueueMode::Bo1, 7, now - 3_000, now + 60_000);
        let seek_random = seek(&a.id, QueueMode::Random, DAYS, now - 2_000, now + 60_000);
        for row in [&ab, &ba, &seek_bo1, &seek_week, &seek_random] {
            assert!(q!(harness, daily_invites_create(row, now)), "{}", harness.name);
        }
        assert!(
            !q!(harness, daily_invites_create(&challenge(&a.id, &b.id, now, now + 60_000), now)),
            "{}: a second open challenge a to b",
            harness.name
        );
        assert!(
            !q!(harness, daily_invites_create(&seek(&a.id, QueueMode::Bo1, DAYS, now, now + 60_000), now)),
            "{}: a second open seek of one mode and time",
            harness.name
        );
        let reused =
            DailyInviteRow { id: ab.id.clone(), ..seek(&c.id, QueueMode::Bo1, DAYS, now, now + 60_000) };
        assert!(call!(harness, daily_invites_create(&reused, now)).is_err(), "{}: a reused id", harness.name);
        let refused = [
            ("a challenge to oneself", challenge(&a.id, &a.id, now, now + 60_000)),
            (
                "a challenge to nobody",
                invite(DailyInviteKind::Challenge, &a.id, None, QueueMode::Bo1, DAYS, now, now + 60_000),
            ),
            (
                "a seek to somebody",
                invite(DailyInviteKind::Seek, &a.id, Some(&c.id), QueueMode::Bo1, DAYS, now, now + 60_000),
            ),
            ("a Best-of-3 seek", seek(&c.id, QueueMode::Bo3, DAYS, now, now + 60_000)),
            ("two days per move", seek(&c.id, QueueMode::Bo1, 2, now, now + 60_000)),
        ];
        for (what, row) in &refused {
            assert!(call!(harness, daily_invites_create(row, now)).is_err(), "{}: {what}", harness.name);
        }

        assert_eq!(q!(harness, daily_invites_get(&ab.id)), Some(ab.clone()));
        assert_eq!(q!(harness, daily_invites_get(&id())), None);
        assert_eq!(q!(harness, daily_invites_get("not-a-uuid")), None);
        assert_eq!(
            q!(harness, daily_invites_open_of(&a.id, now)),
            vec![ab.clone(), ba.clone(), seek_bo1.clone(), seek_week.clone(), seek_random.clone()],
            "{}",
            harness.name
        );
        assert_eq!(q!(harness, daily_invites_open_of(&b.id, now)), vec![ab.clone(), ba.clone()]);
        assert!(q!(harness, daily_invites_open_of(&c.id, now)).is_empty());
        assert!(q!(harness, daily_invites_open_of(&a.id, now + 60_000)).is_empty());

        let lapsed = challenge(&a.id, &c.id, now - 10_000, now - 1);
        assert!(q!(harness, daily_invites_create(&lapsed, now - 10_000)));
        assert!(!ids_of(&q!(harness, daily_invites_open_of(&c.id, now))).contains(&lapsed.id));
        let next = challenge(&a.id, &c.id, now, now + 60_000);
        assert!(q!(harness, daily_invites_create(&next, now)));
        assert_eq!(state_of(q!(harness, daily_invites_get(&lapsed.id))), DailyInviteState::Expired);

        let made = id();
        let accepted = must(
            q!(harness, daily_invites_close(&ab.id, DailyInviteState::Accepted, Some(&made))),
            "the accepted challenge",
        );
        assert_eq!(
            (accepted.state, accepted.match_id.clone()),
            (DailyInviteState::Accepted, Some(made.clone())),
            "{}",
            harness.name
        );
        assert_eq!(q!(harness, daily_invites_get(&ab.id)), Some(accepted.clone()));
        assert!(q!(harness, daily_invites_close(&ab.id, DailyInviteState::Declined, None)).is_none());
        let cancelled = must(
            q!(harness, daily_invites_close(&seek_week.id, DailyInviteState::Cancelled, None)),
            "the cancelled seek",
        );
        assert_eq!((cancelled.state, cancelled.match_id), (DailyInviteState::Cancelled, None));

        let closed = q!(harness, daily_invites_close_between(&c.id, &a.id, DailyInviteState::Cancelled));
        assert_eq!(ids_of(&closed), vec![next.id.clone()], "{}", harness.name);
        assert!(closed.iter().all(|row| row.state == DailyInviteState::Cancelled));
        assert!(
            q!(harness, daily_invites_close_between(&c.id, &a.id, DailyInviteState::Cancelled)).is_empty()
        );
        assert_eq!(state_of(q!(harness, daily_invites_get(&ba.id))), DailyInviteState::Open);

        assert!(q!(harness, daily_invites_expire(now)).is_empty());
        let expired = q!(harness, daily_invites_expire(now + 60_000));
        assert_eq!(
            ids_of(&expired),
            vec![ba.id.clone(), seek_bo1.id.clone(), seek_random.id.clone()],
            "{}",
            harness.name
        );
        assert!(expired.iter().all(|row| row.state == DailyInviteState::Expired));
        assert_eq!(state_of(q!(harness, daily_invites_get(&ab.id))), DailyInviteState::Accepted);
        assert!(q!(harness, daily_invites_expire(now + 60_000)).is_empty());
    }

    /// §9.13: a seek is taken by the oldest open one of the same mode and days, not lapsed, from
    /// another profile with no block either way, and moved to paired naming the match.
    async fn s913_daily_seek_claim_takes_the_oldest_fitting_unblocked_seek(harness: &StoreHarness) {
        let [me, blocked_by_me, blocking_me, fits, other] = active_profiles(harness).await;
        let now = harness.now();
        let lapsed = seek(&other.id, QueueMode::Bo1, DAYS, now - 9_000, now - 1);
        let first = seek(&blocked_by_me.id, QueueMode::Bo1, DAYS, now - 8_000, now + 60_000);
        let second = seek(&blocking_me.id, QueueMode::Bo1, DAYS, now - 7_000, now + 60_000);
        let mine = seek(&me.id, QueueMode::Bo1, DAYS, now - 6_000, now + 60_000);
        let third = seek(&fits.id, QueueMode::Bo1, DAYS, now - 5_000, now + 60_000);
        let random = seek(&other.id, QueueMode::Random, DAYS, now - 4_000, now + 60_000);
        let week = seek(&other.id, QueueMode::Bo1, 7, now - 3_000, now + 60_000);
        let to_me = challenge(&other.id, &me.id, now - 10_000, now + 60_000);
        for row in [&lapsed, &first, &second, &mine, &third, &random, &week, &to_me] {
            assert!(q!(harness, daily_invites_create(row, now - 10_000)), "{}", harness.name);
        }
        q!(harness, blocks_add(&me.id, &blocked_by_me.id, now));
        q!(harness, blocks_add(&blocking_me.id, &me.id, now));

        let match_one = id();
        let paired =
            must(take(harness, QueueMode::Bo1, DAYS, &me.id, &match_one, now).await, "the seek that fits");
        assert_eq!(paired.id, third.id, "{}", harness.name);
        assert_eq!(
            (paired.state, paired.match_id.clone()),
            (DailyInviteState::Paired, Some(match_one.clone()))
        );
        assert_eq!(q!(harness, daily_invites_get(&third.id)), Some(paired));
        assert_eq!(
            take(harness, QueueMode::Bo1, DAYS, &me.id, &id(), now).await,
            None,
            "{}: only blocked, lapsed and own seeks are left",
            harness.name
        );
        assert_eq!(state_of(q!(harness, daily_invites_get(&mine.id))), DailyInviteState::Open);

        assert!(q!(harness, blocks_remove(&me.id, &blocked_by_me.id)));
        let match_two = id();
        let next =
            must(take(harness, QueueMode::Bo1, DAYS, &me.id, &match_two, now).await, "the unblocked seek");
        assert_eq!((next.id, next.match_id), (first.id.clone(), Some(match_two)));
        assert_eq!(take(harness, QueueMode::Bo1, DAYS, &me.id, &id(), now).await, None);
        let took =
            must(take(harness, QueueMode::Random, DAYS, &me.id, &id(), now).await, "the All Random seek");
        assert_eq!(took.id, random.id);
        assert_eq!(
            must(take(harness, QueueMode::Bo1, 7, &me.id, &id(), now).await, "the week's seek").id,
            week.id
        );
        assert_eq!(state_of(q!(harness, daily_invites_get(&lapsed.id))), DailyInviteState::Open);
        assert_eq!(state_of(q!(harness, daily_invites_get(&to_me.id))), DailyInviteState::Open);
    }

    /// R5440000, §9.13: the read claims nothing; the claim by id moves that seek to paired once and a
    /// second claim is refused with the first's match id kept; a seek that no longer fits is refused
    /// and left open.
    async fn r5440000_a_seek_claim_by_id_is_refused_the_second_time_and_when_the_seek_no_longer_fits(
        harness: &StoreHarness,
    ) {
        let me = active_profile(harness, None).await;
        let seekers: Vec<_> = {
            let mut v = Vec::new();
            for _ in 0..7 {
                v.push(active_profile(harness, None).await);
            }
            v
        };
        let now = harness.now();
        let first = seek(&seekers[0].id, QueueMode::Bo1, DAYS, now - 9_000, now + 60_000);
        let later = seek(&seekers[1].id, QueueMode::Bo1, DAYS, now - 8_000, now + 60_000);
        let canceled = seek(&seekers[2].id, QueueMode::Bo1, DAYS, now - 7_000, now + 60_000);
        let blocked_by_me = seek(&seekers[3].id, QueueMode::Bo1, DAYS, now - 6_000, now + 60_000);
        let blocking_me = seek(&seekers[4].id, QueueMode::Bo1, DAYS, now - 5_000, now + 60_000);
        let lapsed = seek(&seekers[5].id, QueueMode::Bo1, DAYS, now - 4_000, now + 1_000);
        let banned = seek(&seekers[6].id, QueueMode::Bo1, DAYS, now - 3_000, now + 60_000);
        let mine = seek(&me.id, QueueMode::Bo1, DAYS, now - 2_000, now + 60_000);
        let all = [&first, &later, &canceled, &blocked_by_me, &blocking_me, &lapsed, &banned, &mine];
        for row in all {
            assert!(q!(harness, daily_invites_create(row, now - 10_000)), "{}", harness.name);
        }

        let peeked = must(
            q!(harness, daily_seek_peek(QueueMode::Bo1, DAYS, FormatPick::All, &me.id, now)),
            "the oldest fitting seek",
        );
        assert_eq!(peeked.id, first.id, "{}", harness.name);
        assert_eq!(peeked.state, DailyInviteState::Open);
        assert_eq!(state_of(q!(harness, daily_invites_get(&first.id))), DailyInviteState::Open);

        let match_one = id();
        let paired = must(
            q!(
                harness,
                daily_seek_claim(&first.id, (QueueMode::Bo1, DAYS, FormatPick::All), &me.id, &match_one, now)
            ),
            "the first claim",
        );
        assert_eq!(
            (paired.id.clone(), paired.state, paired.match_id.clone()),
            (first.id.clone(), DailyInviteState::Paired, Some(match_one.clone()))
        );
        assert_eq!(
            q!(
                harness,
                daily_seek_claim(&first.id, (QueueMode::Bo1, DAYS, FormatPick::All), &me.id, &id(), now)
            ),
            None,
            "{}: the second claim of one seek",
            harness.name
        );
        assert_eq!(q!(harness, daily_invites_get(&first.id)).and_then(|row| row.match_id), Some(match_one));

        q!(harness, daily_invites_close(&canceled.id, DailyInviteState::Cancelled, None));
        q!(harness, blocks_add(&me.id, &seekers[3].id, now));
        q!(harness, blocks_add(&seekers[4].id, &me.id, now));
        q!(harness, profiles_set_status(&seekers[6].id, status("banned")));
        let refused = |row: &DailyInviteRow, mode: QueueMode, days: i32, at: i64| {
            let (row_id, claimer) = (row.id.clone(), me.id.clone());
            async move {
                q!(harness, daily_seek_claim(&row_id, (mode, days, FormatPick::All), &claimer, &id(), at))
            }
        };
        assert_eq!(refused(&canceled, QueueMode::Bo1, DAYS, now).await, None);
        assert_eq!(refused(&blocked_by_me, QueueMode::Bo1, DAYS, now).await, None);
        assert_eq!(refused(&blocking_me, QueueMode::Bo1, DAYS, now).await, None);
        assert_eq!(refused(&lapsed, QueueMode::Bo1, DAYS, now + 1_000).await, None);
        assert_eq!(refused(&banned, QueueMode::Bo1, DAYS, now).await, None);
        assert_eq!(refused(&mine, QueueMode::Bo1, DAYS, now).await, None);
        assert_eq!(refused(&later, QueueMode::Random, DAYS, now).await, None);
        assert_eq!(refused(&later, QueueMode::Bo1, 7, now).await, None);
        for (row, open) in [
            (&canceled, false),
            (&blocked_by_me, true),
            (&blocking_me, true),
            (&lapsed, true),
            (&banned, true),
            (&mine, true),
            (&later, true),
        ] {
            let state = state_of(q!(harness, daily_invites_get(&row.id)));
            assert_eq!(
                state == DailyInviteState::Open,
                open,
                "{}: {:?} stays as it was",
                harness.name,
                row.id
            );
        }
        assert!(
            q!(
                harness,
                daily_seek_claim(&later.id, (QueueMode::Bo1, DAYS, FormatPick::All), &me.id, &id(), now)
            )
            .is_some(),
            "{}",
            harness.name
        );
    }

    /// R4019000: a banned profile's open seek is passed over by `daily_seek_claim`, and its open
    /// challenge stays out of `daily_invites_open_of`; both work again once the ban is lifted.
    async fn r4019000_banned_seeks_and_challenges_wait_out_the_ban(harness: &StoreHarness) {
        let [me, banned, other] = active_profiles(harness).await;
        let now = harness.now();
        q!(harness, profiles_set_status(&banned.id, status("banned")));
        let banned_seek = seek(&banned.id, QueueMode::Bo1, DAYS, now - 8_000, now + 60_000);
        let other_seek = seek(&other.id, QueueMode::Bo1, DAYS, now - 7_000, now + 60_000);
        let challenge = challenge(&banned.id, &me.id, now - 6_000, now + 60_000);
        for row in [&banned_seek, &other_seek, &challenge] {
            assert!(q!(harness, daily_invites_create(row, now - 10_000)), "{}", harness.name);
        }

        let match_one = id();
        let paired =
            must(take(harness, QueueMode::Bo1, DAYS, &me.id, &match_one, now).await, "the active seek");
        assert_eq!(paired.id, other_seek.id, "{}", harness.name);
        assert!(
            !ids_of(&q!(harness, daily_invites_open_of(&me.id, now))).contains(&challenge.id),
            "{}: no banned challenge in the inbox",
            harness.name
        );

        q!(harness, profiles_set_status(&other.id, status("banned")));
        assert_eq!(
            take(harness, QueueMode::Bo1, DAYS, &me.id, &id(), now).await,
            None,
            "{}: only banned seeks are left",
            harness.name
        );

        q!(harness, profiles_set_status(&banned.id, status("active")));
        q!(harness, profiles_set_status(&other.id, status("active")));
        let match_two = id();
        let next =
            must(take(harness, QueueMode::Bo1, DAYS, &me.id, &match_two, now).await, "the unbanned seek");
        assert_eq!(next.id, banned_seek.id, "{}", harness.name);
        assert!(
            ids_of(&q!(harness, daily_invites_open_of(&me.id, now))).contains(&challenge.id),
            "{}: the challenge is back",
            harness.name
        );
    }

    /// §9.13, RFC 8058: notice settings start at email on with a token of their own, keep it, take
    /// each time sent, and an unsubscribe by the token turns email off.
    async fn s913_daily_notify_defaults_settings_and_unsubscribe(harness: &StoreHarness) {
        let [a, b, c] = active_profiles(harness).await;
        let now = harness.now();
        let first = q!(harness, daily_notify_get(&a.id));
        assert_eq!(
            (first.profile_id.clone(), first.email_on, first.last_email_at, first.last_push_at),
            (a.id.clone(), true, None, None),
            "{}",
            harness.name
        );
        assert!(uuid::Uuid::parse_str(&first.unsubscribe_token).is_ok(), "{}", harness.name);
        assert_eq!(q!(harness, daily_notify_get(&a.id)), first);

        let off = q!(harness, daily_notify_put(&a.id, false));
        assert_eq!(off, DailyNotifyRow { email_on: false, ..first.clone() });
        assert_eq!(q!(harness, daily_notify_put(&a.id, true)), first);

        q!(harness, daily_notify_sent(&a.id, Some(now - 2_000), None));
        q!(harness, daily_notify_sent(&a.id, None, Some(now - 1_000)));
        q!(harness, daily_notify_sent(&a.id, None, None));
        assert_eq!(
            q!(harness, daily_notify_get(&a.id)),
            DailyNotifyRow {
                last_email_at: Some(now - 2_000),
                last_push_at: Some(now - 1_000),
                ..first.clone()
            },
            "{}",
            harness.name
        );

        let b_off = q!(harness, daily_notify_put(&b.id, false));
        assert_eq!((b_off.email_on, b_off.last_email_at), (false, None));
        q!(harness, daily_notify_sent(&c.id, None, Some(now)));
        let c_row = q!(harness, daily_notify_get(&c.id));
        assert_eq!((c_row.email_on, c_row.last_email_at, c_row.last_push_at), (true, None, Some(now)));
        let tokens: IndexSet<String> =
            [&first, &b_off, &c_row].iter().map(|row| row.unsubscribe_token.clone()).collect();
        assert_eq!(tokens.len(), 3, "{}: each account's token is its own", harness.name);

        assert!(q!(harness, daily_notify_unsubscribe(&first.unsubscribe_token)));
        assert!(!q!(harness, daily_notify_get(&a.id)).email_on);
        assert!(q!(harness, daily_notify_unsubscribe(&first.unsubscribe_token)));
        assert!(q!(harness, daily_notify_get(&c.id)).email_on);
        assert!(!q!(harness, daily_notify_unsubscribe(&id())));
        assert!(!q!(harness, daily_notify_unsubscribe("not-a-token")));
        assert!(!q!(harness, daily_notify_unsubscribe("urn:uuid:67e55044-10b1-426f-9247-bb680e5fe0c8")));
        assert!(
            call!(harness, daily_notify_get(&id())).is_err(),
            "{}: notice settings for no account",
            harness.name
        );
    }

    /// §9.13: one subscription per endpoint; a re-subscription keeps its row's id and takes the rest;
    /// a delete with an account deletes only that account's.
    async fn s913_push_subscriptions_are_one_per_endpoint(harness: &StoreHarness) {
        let [a, b] = active_profiles(harness).await;
        let now = harness.now();
        let one = push_sub(&a.id, "https://push.example.test/one", now - 3_000);
        let two = push_sub(&a.id, "https://push.example.test/two", now - 2_000);
        let three = push_sub(&b.id, "https://push.example.test/three", now - 1_000);
        for row in [&one, &two, &three] {
            q!(harness, push_subs_add(row));
        }
        assert_eq!(q!(harness, push_subs_of(&a.id)), vec![one.clone(), two.clone()], "{}", harness.name);
        assert_eq!(q!(harness, push_subs_of(&b.id)), vec![three.clone()]);
        assert!(q!(harness, push_subs_of("not-a-uuid")).is_empty());

        let again = PushSubRow {
            p256dh: "p256dh-again".to_string(),
            auth: "auth-again".to_string(),
            created_at: now,
            ..push_sub(&b.id, &one.endpoint, now)
        };
        q!(harness, push_subs_add(&again));
        assert_eq!(q!(harness, push_subs_of(&a.id)), vec![two.clone()], "{}", harness.name);
        assert_eq!(
            q!(harness, push_subs_of(&b.id)),
            vec![three.clone(), PushSubRow { id: one.id.clone(), ..again.clone() }],
            "{}",
            harness.name
        );
        assert!(
            call!(
                harness,
                push_subs_add(&PushSubRow {
                    id: two.id.clone(),
                    ..push_sub(&a.id, "https://push.example.test/four", now)
                })
            )
            .is_err(),
            "{}: a reused id under another endpoint",
            harness.name
        );
        assert!(
            call!(harness, push_subs_add(&push_sub(&id(), "https://push.example.test/five", now))).is_err(),
            "{}: a subscription for no account",
            harness.name
        );

        assert!(!q!(harness, push_subs_delete(&two.endpoint, Some(&b.id))), "{}", harness.name);
        assert!(q!(harness, push_subs_delete(&two.endpoint, Some(&a.id))));
        assert!(!q!(harness, push_subs_delete(&two.endpoint, Some(&a.id))));
        assert!(q!(harness, push_subs_delete(&three.endpoint, None)));
        assert!(!q!(harness, push_subs_delete(&three.endpoint, None)));
        assert!(!q!(harness, push_subs_delete(&one.endpoint, Some("not-a-uuid"))));
        assert!(q!(harness, push_subs_of(&a.id)).is_empty());
        assert_eq!(ids_of(&q!(harness, push_subs_of(&b.id))), vec![one.id.clone()]);
    }

    /// §9.13: the device count answers what the subscription read holds, without its rows.
    async fn s913_push_subs_count_matches_the_single_reads(harness: &StoreHarness) {
        let [a, b] = active_profiles(harness).await;
        let now = harness.now();
        // None held yet, and neither a non-uuid id nor an unknown one holds any.
        assert_eq!(q!(harness, push_subs_count(&a.id)), 0, "{}", harness.name);
        assert_eq!(q!(harness, push_subs_count("not-a-uuid")), 0, "{}", harness.name);
        assert_eq!(q!(harness, push_subs_count(&id())), 0, "{}", harness.name);
        let mut held = Vec::new();
        for n in 0..10 {
            let row = push_sub(&a.id, &format!("https://push.example.test/{n}"), now + i64::from(n));
            q!(harness, push_subs_add(&row));
            held.push(row);
            assert_eq!(
                q!(harness, push_subs_count(&a.id)),
                q!(harness, push_subs_of(&a.id)).len(),
                "{}: {n} held",
                harness.name
            );
        }
        assert_eq!(q!(harness, push_subs_count(&a.id)), 10, "{}", harness.name);
        let other = push_sub(&b.id, "https://push.example.test/other", now);
        q!(harness, push_subs_add(&other));
        assert_eq!(q!(harness, push_subs_count(&a.id)), 10, "{}", harness.name);
        assert_eq!(q!(harness, push_subs_count(&b.id)), 1, "{}", harness.name);
        let moved = PushSubRow { profile_id: b.id.clone(), ..held[0].clone() };
        q!(harness, push_subs_add(&moved));
        assert_eq!(q!(harness, push_subs_count(&a.id)), 9, "{}", harness.name);
        assert_eq!(q!(harness, push_subs_count(&b.id)), 2, "{}", harness.name);
        assert_eq!(
            q!(harness, push_subs_count(&b.id)),
            q!(harness, push_subs_of(&b.id)).len(),
            "{}",
            harness.name
        );
        assert!(q!(harness, push_subs_delete(&held[1].endpoint, Some(&a.id))), "{}", harness.name);
        assert_eq!(q!(harness, push_subs_count(&a.id)), 8, "{}", harness.name);
        assert_eq!(
            q!(harness, push_subs_count(&a.id)),
            q!(harness, push_subs_of(&a.id)).len(),
            "{}",
            harness.name
        );
    }

    /// §9.13: the batch reads answer, for each profile, exactly what the single reads answer.
    async fn s913_daily_notify_and_push_subs_batch_reads_match_the_single_reads(harness: &StoreHarness) {
        let [a, b, c] = active_profiles(harness).await;
        let now = harness.now();
        let first = push_sub(&b.id, "https://push.example.test/one", now - 3_000);
        let second = push_sub(&b.id, "https://push.example.test/two", now - 2_000);
        let third = push_sub(&b.id, "https://push.example.test/three", now - 1_000);
        for row in [&first, &second, &third] {
            q!(harness, push_subs_add(row));
        }
        // `a` has no `daily_notify` row yet: the batch writes it, and the single read after agrees.
        let ids = vec![a.id.clone(), b.id.clone(), c.id.clone(), "not-a-uuid".to_string()];
        let settings = q!(harness, daily_notify_get_many(&ids));
        assert_eq!(
            settings.keys().cloned().collect::<Vec<_>>(),
            vec![a.id.clone(), b.id.clone(), c.id.clone()],
            "{}: the batch answers in order, skipping what is not a uuid",
            harness.name
        );
        for profile in [&a, &b, &c] {
            assert_eq!(
                settings.get(profile.id.as_str()),
                Some(&q!(harness, daily_notify_get(&profile.id))),
                "{}: {}'s settings match the single read",
                harness.name,
                profile.id
            );
        }
        let subs = q!(harness, push_subs_of_many(&ids));
        assert_eq!(
            subs.keys().cloned().collect::<Vec<_>>(),
            vec![a.id.clone(), b.id.clone(), c.id.clone()],
            "{}: the batch answers in order, skipping what is not a uuid",
            harness.name
        );
        for profile in [&a, &b, &c] {
            assert_eq!(
                subs.get(profile.id.as_str()),
                Some(&q!(harness, push_subs_of(&profile.id))),
                "{}: {}'s subscriptions match the single read",
                harness.name,
                profile.id
            );
        }
        assert_eq!(
            subs.get(b.id.as_str()),
            Some(&vec![first.clone(), second.clone(), third.clone()]),
            "{}: several devices stay oldest first",
            harness.name
        );
        assert_eq!(subs.get(a.id.as_str()), Some(&Vec::new()), "{}", harness.name);
        // A missing profile errors on the settings, as the single read does; subscriptions stay
        // empty either way.
        let missing = id();
        assert!(
            call!(harness, daily_notify_get(&missing)).is_err(),
            "{}: notice settings for no account",
            harness.name
        );
        assert!(
            call!(harness, daily_notify_get_many(std::slice::from_ref(&missing))).is_err(),
            "{}: the batch errors for no account too",
            harness.name
        );
        assert!(q!(harness, push_subs_of(&missing)).is_empty(), "{}", harness.name);
        assert_eq!(
            q!(harness, push_subs_of_many(std::slice::from_ref(&missing))).get(missing.as_str()),
            Some(&Vec::new()),
            "{}: no devices for no account",
            harness.name
        );
    }

    /// R4621000: a deleted account empties its seat on a daily game once its match is over (0012's
    /// rule, migration 0100); the game stays for the other player; it takes its invites, notice
    /// settings and subscriptions, and nobody else's.
    async fn r4621000_a_deleted_profile_empties_its_daily_seats_and_takes_its_other_daily_rows(
        harness: &StoreHarness,
    ) {
        let [a, b, c] = active_profiles(harness).await;
        let now = harness.now();
        let gone = daily_game(harness, &a.id, &b.id, now - 2_000, None).await;
        let stays = daily_game(harness, &b.id, &c.id, now - 1_000, None).await;
        for game in [&gone, &stays] {
            assert!(q!(
                harness,
                daily_games_put(&game.match_id, 0, &DailyClock::new(DAYS), &board(5), None, Some(now))
            ));
            q!(harness, matches_finish(&game.match_id, now));
        }
        let to_a = challenge(&b.id, &a.id, now, now + 60_000);
        let from_a = seek(&a.id, QueueMode::Bo1, DAYS, now, now + 60_000);
        let b_c = challenge(&b.id, &c.id, now, now + 60_000);
        for row in [&to_a, &from_a, &b_c] {
            assert!(q!(harness, daily_invites_create(row, now)));
        }
        let token = q!(harness, daily_notify_get(&a.id)).unsubscribe_token;
        q!(harness, daily_notify_get(&b.id));
        q!(harness, push_subs_add(&push_sub(&a.id, "https://push.example.test/a", now)));
        q!(harness, push_subs_add(&push_sub(&b.id, "https://push.example.test/b", now)));
        let before = must(q!(harness, daily_games_get(&gone.match_id)), "the finished game");

        assert!(q!(harness, profiles_remove(&a.id)));
        assert_eq!(
            q!(harness, daily_games_get(&gone.match_id)),
            Some(DailyGameRow { players: (String::new(), b.id.clone()), ..before }),
            "{}: the finished game stays, its deleted seat empty",
            harness.name
        );
        let mut listed = match_ids(&q!(harness, daily_games_of(&b.id, 10)));
        listed.sort();
        let mut both = vec![gone.match_id.clone(), stays.match_id.clone()];
        both.sort();
        assert_eq!(listed, both, "{}", harness.name);
        assert!(q!(harness, daily_games_of(&a.id, 10)).is_empty(), "{}", harness.name);
        assert_eq!(q!(harness, daily_invites_get(&to_a.id)), None);
        assert_eq!(q!(harness, daily_invites_get(&from_a.id)), None);
        assert_eq!(ids_of(&q!(harness, daily_invites_open_of(&b.id, now))), vec![b_c.id.clone()]);
        assert!(!q!(harness, daily_notify_unsubscribe(&token)), "{}", harness.name);
        assert!(q!(harness, daily_notify_get(&b.id)).email_on);
        assert_eq!(q!(harness, push_subs_of(&b.id)).len(), 1);
        assert!(!q!(harness, push_subs_delete("https://push.example.test/a", None)));
    }

    /// R3727008: 0012's `matches_seats_filled_unless_over_check` on a daily game's match, and the
    /// fake's refusal of it: a profile seated in a running daily game is not deleted; once over, it is.
    async fn r3727008_a_profile_seated_in_a_running_daily_game_is_not_deleted(harness: &StoreHarness) {
        let [a, b] = active_profiles(harness).await;
        let now = harness.now();
        let game = daily_game(harness, &a.id, &b.id, now, Some(now + 1_000)).await;

        for seated in [&a, &b] {
            assert!(
                call!(harness, profiles_remove(&seated.id)).is_err(),
                "{}: a seat of a running daily game",
                harness.name
            );
            assert!(q!(harness, profiles_get_by_id(&seated.id)).is_some());
        }
        assert_eq!(q!(harness, daily_games_get(&game.match_id)), Some(game.clone()));
        assert_eq!(match_ids(&q!(harness, daily_games_running())), vec![game.match_id.clone()]);

        assert!(q!(
            harness,
            daily_games_put(&game.match_id, 0, &DailyClock::new(DAYS), &board(5), None, Some(now))
        ));
        q!(harness, matches_finish(&game.match_id, now));
        assert!(q!(harness, profiles_remove(&b.id)));
        assert_eq!(q!(harness, profiles_get_by_id(&b.id)), None);
    }

    /// R679's void forgets a live match as if it never was, its daily game with it.
    async fn s913_a_voided_match_takes_its_daily_game(harness: &StoreHarness) {
        let [a, b] = active_profiles(harness).await;
        let now = harness.now();
        let game = daily_game(harness, &a.id, &b.id, now, Some(now + 1_000)).await;
        q!(harness, matches_forget_voided(&game.match_id));
        assert_eq!(q!(harness, daily_games_get(&game.match_id)), None, "{}", harness.name);
        assert!(q!(harness, daily_games_running()).is_empty());
    }

    /// #3843: migration 0092's count of the player mail. Each UTC day takes `cap` claims and refuses
    /// the next, takes one more after a release, never goes below 0, and a cap of 0 takes none.
    async fn s913_daily_email_claims_stop_at_each_days_cap(harness: &StoreHarness) {
        let today = 20_000 * MS_PER_DAY;
        let tomorrow = today + MS_PER_DAY;
        let claims = [
            (today, 2, true, "the first of two"),
            (today, 2, true, "the second of two"),
            (today, 2, false, "a third past the cap"),
            (tomorrow, 2, true, "each day counts its own"),
        ];
        for (day, cap, taken, what) in claims {
            assert_eq!(q!(harness, daily_email_claim(day, cap)), taken, "{}: {what}", harness.name);
        }
        q!(harness, daily_email_release(today));
        assert!(q!(harness, daily_email_claim(today, 2)), "{}: one given back is taken again", harness.name);
        assert!(!q!(harness, daily_email_claim(today, 2)), "{}: and the day is full again", harness.name);

        let after = tomorrow + MS_PER_DAY;
        assert!(q!(harness, daily_email_claim(after, 1)), "{}", harness.name);
        q!(harness, daily_email_release(after));
        q!(harness, daily_email_release(after));
        assert!(q!(harness, daily_email_claim(after, 1)), "{}: two releases of one claim", harness.name);
        assert!(!q!(harness, daily_email_claim(after, 1)), "{}: the count never went below 0", harness.name);
        assert!(
            !q!(harness, daily_email_claim(after + MS_PER_DAY, 0)),
            "{}: a cap of 0 takes none",
            harness.name
        );
    }

    /// R4390000: every invite lapsed by `now` (`expires_at <= now`) is deleted whatever its kind or
    /// state; one not yet lapsed stays, and a second pass takes nothing.
    async fn r4390000_daily_invites_lapsed_by_now_are_purged_whatever_their_state(harness: &StoreHarness) {
        let [a, b, c] = active_profiles(harness).await;
        let now = harness.now();
        let made = now - 10_000;
        let mut gone: Vec<String> = Vec::new();

        for state in [
            DailyInviteState::Accepted,
            DailyInviteState::Declined,
            DailyInviteState::Cancelled,
            DailyInviteState::Expired,
        ] {
            let row = challenge(&a.id, &b.id, made, now);
            assert!(q!(harness, daily_invites_create(&row, made)), "{}", harness.name);
            let matched = matches!(state, DailyInviteState::Accepted).then(id);
            must(
                q!(harness, daily_invites_close(&row.id, state, matched.as_deref())),
                "the closed challenge",
            );
            gone.push(row.id);
        }
        for state in [DailyInviteState::Paired, DailyInviteState::Cancelled, DailyInviteState::Expired] {
            let row = seek(&a.id, QueueMode::Bo1, DAYS, made, now);
            assert!(q!(harness, daily_invites_create(&row, made)), "{}", harness.name);
            let matched = matches!(state, DailyInviteState::Paired).then(id);
            must(q!(harness, daily_invites_close(&row.id, state, matched.as_deref())), "the closed seek");
            gone.push(row.id);
        }
        for row in [challenge(&a.id, &b.id, made, now - 1), seek(&a.id, QueueMode::Bo1, DAYS, made, now - 1)]
        {
            assert!(q!(harness, daily_invites_create(&row, made)), "{}", harness.name);
            gone.push(row.id);
        }

        let open_challenge = challenge(&a.id, &c.id, made, now + 1);
        let accepted = challenge(&c.id, &a.id, made, now + 1);
        let open_seek = seek(&b.id, QueueMode::Random, DAYS, made, now + 1);
        for row in [&open_challenge, &accepted, &open_seek] {
            assert!(q!(harness, daily_invites_create(row, made)), "{}", harness.name);
        }
        let matched = id();
        must(
            q!(harness, daily_invites_close(&accepted.id, DailyInviteState::Accepted, Some(&matched))),
            "the accepted challenge",
        );
        let kept = [open_challenge.id, accepted.id, open_seek.id];

        assert_eq!(
            q!(harness, daily_invites_purge(now)),
            i64::try_from(gone.len()).unwrap_or(i64::MAX),
            "{}",
            harness.name
        );
        for invite_id in &gone {
            assert_eq!(
                q!(harness, daily_invites_get(invite_id)),
                None,
                "{}: {invite_id} is deleted",
                harness.name
            );
        }
        for invite_id in &kept {
            assert!(
                q!(harness, daily_invites_get(invite_id)).is_some(),
                "{}: {invite_id} is kept",
                harness.name
            );
        }
        assert_eq!(q!(harness, daily_invites_purge(now)), 0, "{}", harness.name);
        // R4691000: the next to lapse, whatever its state, is what the sweep is next due for.
        assert_eq!(q!(harness, daily_invites_next_lapse()), Some(now + 1), "{}", harness.name);
        assert_eq!(q!(harness, daily_invites_purge(now + 1)), 3, "{}", harness.name);
        assert_eq!(q!(harness, daily_invites_next_lapse()), None, "{}", harness.name);
    }

    /// R6370000: a seek pairs only with a waiting seek whose format pick `formats_pair` admits; a stored
    /// choice with no format is `all`, as every seek stored before it.
    async fn r6370000_a_seek_pairs_only_with_a_seek_whose_format_pairs(harness: &StoreHarness) {
        use jackioh_engine::Format;
        let [me, core, classic, random, all] = active_profiles(harness).await;
        let now = harness.now();
        let picking = |from: &str, at: i64, format: Option<&str>| {
            let mut row = seek(from, QueueMode::Random, DAYS, at, now + 60_000);
            row.choice = json!({ "mode": "random" });
            if let Some(format) = format {
                row.choice["format"] = json!(format);
            }
            row
        };
        let core_seek = picking(&core.id, now - 5_000, Some("core"));
        let classic_seek = picking(&classic.id, now - 4_000, Some("classic"));
        let random_seek = picking(&random.id, now - 3_000, Some("random"));
        let all_seek = picking(&all.id, now - 2_000, None);
        for row in [&core_seek, &classic_seek, &random_seek, &all_seek] {
            assert!(q!(harness, daily_invites_create(row, now - 10_000)), "{}", harness.name);
        }
        async fn peek(harness: &StoreHarness, format: FormatPick, me: &str, now: i64) -> Option<String> {
            q!(harness, daily_seek_peek(QueueMode::Random, DAYS, format, me, now)).map(|row| row.id)
        }
        let peek = |format| peek(harness, format, &me.id, now);
        let core_pick = FormatPick::Format(Format::Core);
        assert_eq!(peek(FormatPick::All).await, Some(all_seek.id.clone()), "{}: all with all", harness.name);
        assert_eq!(
            peek(core_pick).await,
            Some(core_seek.id.clone()),
            "{}: a format with itself",
            harness.name
        );
        assert_eq!(
            peek(FormatPick::Format(Format::Stinkyscape)).await,
            Some(random_seek.id.clone()),
            "{}: a format with random",
            harness.name
        );
        assert_eq!(
            peek(FormatPick::Random).await,
            Some(core_seek.id.clone()),
            "{}: random with the oldest",
            harness.name
        );
        assert_eq!(
            q!(
                harness,
                daily_seek_claim(&classic_seek.id, (QueueMode::Random, DAYS, core_pick), &me.id, &id(), now)
            ),
            None,
            "{}: Classic is not Core",
            harness.name
        );
        assert_eq!(
            q!(
                harness,
                daily_seek_claim(
                    &all_seek.id,
                    (QueueMode::Random, DAYS, FormatPick::Random),
                    &me.id,
                    &id(),
                    now
                )
            ),
            None,
            "{}: all never pairs with random",
            harness.name
        );
        let classic_pick = FormatPick::Format(Format::Classic);
        let claimed = q!(
            harness,
            daily_seek_claim(&classic_seek.id, (QueueMode::Random, DAYS, classic_pick), &me.id, &id(), now)
        );
        assert_eq!(claimed.map(|row| row.id), Some(classic_seek.id.clone()), "{}", harness.name);
    }

    async fn s913_push_claim_and_release(harness: &StoreHarness) {
        let [a, b] = active_profiles(harness).await;
        let now = harness.now();
        assert!(q!(harness, daily_notify_push_claim(&a.id, None, now)), "{}", harness.name);
        assert_eq!(q!(harness, daily_notify_get(&a.id)).last_push_at, Some(now), "{}", harness.name);
        assert!(!q!(harness, daily_notify_push_claim(&a.id, None, now + 1)), "{}", harness.name);
        assert!(!q!(harness, daily_notify_push_claim(&a.id, Some(now + 1), now + 1)), "{}", harness.name);
        assert_eq!(q!(harness, daily_notify_get(&a.id)).last_push_at, Some(now), "{}", harness.name);
        assert!(q!(harness, daily_notify_push_claim(&a.id, Some(now), now + 1)), "{}", harness.name);
        assert_eq!(q!(harness, daily_notify_get(&a.id)).last_push_at, Some(now + 1), "{}", harness.name);
        assert!(!q!(harness, daily_notify_push_release(&a.id, now, Some(now))), "{}", harness.name);
        assert!(q!(harness, daily_notify_push_release(&a.id, now + 1, Some(now))), "{}", harness.name);
        assert_eq!(q!(harness, daily_notify_get(&a.id)).last_push_at, Some(now), "{}", harness.name);
        assert!(q!(harness, daily_notify_push_claim(&b.id, None, now)), "{}", harness.name);
        assert!(q!(harness, daily_notify_push_release(&b.id, now, None)), "{}", harness.name);
        assert_eq!(q!(harness, daily_notify_get(&b.id)).last_push_at, None, "{}", harness.name);
        assert!(!q!(harness, daily_notify_push_release(&b.id, now, None)), "{}", harness.name);
        assert!(
            call!(harness, daily_notify_push_claim(&id(), None, now)).is_err(),
            "{}: a claim for no account",
            harness.name
        );
    }

    both_stores!(
        r6370000_a_seek_pairs_only_with_a_seek_whose_format_pairs,
        s913_daily_games_round_trip_list_and_end,
        s913_daily_games_due_by_deadline_and_left_out_of_the_live_matches,
        s913_daily_active_count_counts_running_games_and_open_sends,
        r3727004_two_sends_racing_for_the_last_daily_place_write_one,
        r9592000_two_seekers_at_once_the_second_sees_the_firsts_seek,
        s913_daily_invites_one_open_per_key_close_and_expire,
        s913_daily_seek_claim_takes_the_oldest_fitting_unblocked_seek,
        r5440000_a_seek_claim_by_id_is_refused_the_second_time_and_when_the_seek_no_longer_fits,
        r4019000_banned_seeks_and_challenges_wait_out_the_ban,
        s913_daily_notify_defaults_settings_and_unsubscribe,
        s913_push_subscriptions_are_one_per_endpoint,
        s913_push_subs_count_matches_the_single_reads,
        s913_daily_notify_and_push_subs_batch_reads_match_the_single_reads,
        r4621000_a_deleted_profile_empties_its_daily_seats_and_takes_its_other_daily_rows,
        r3727008_a_profile_seated_in_a_running_daily_game_is_not_deleted,
        s913_a_voided_match_takes_its_daily_game,
        s913_daily_email_claims_stop_at_each_days_cap,
        r4390000_daily_invites_lapsed_by_now_are_purged_whatever_their_state,
        s913_push_claim_and_release,
    );
}

// The in-game notification feed (SPEC §9.4, §9.13; migration 0093; R4039000; issue #4039)

mod r4039000_notifications {
    use super::*;
    use jackioh_server::notifications::store::{NewNotification, NotificationKind, NotificationRow};

    fn notice(
        to: &str,
        kind: NotificationKind,
        actor: Option<&str>,
        subject: &str,
        at: i64,
    ) -> NewNotification {
        NewNotification {
            profile_id: to.to_string(),
            kind,
            actor_id: actor.map(str::to_string),
            subject: Some(subject.to_string()),
            payload: json!({ "outcome": "win", "reason": "concede" }),
            created_at: at,
            read: false,
        }
    }

    fn subjects(rows: &[NotificationRow]) -> Vec<String> {
        rows.iter().map(|row| row.subject.clone().unwrap_or_default()).collect()
    }

    fn answered(
        to: &str,
        actor: Option<&str>,
        subject: &str,
        match_id: Option<&str>,
        at: i64,
    ) -> NewNotification {
        NewNotification {
            profile_id: to.to_string(),
            kind: NotificationKind::DailyAnswered,
            actor_id: actor.map(str::to_string),
            subject: Some(subject.to_string()),
            payload: match match_id {
                Some(match_id) => json!({ "answer": "accepted", "matchId": match_id }),
                None => json!({ "answer": "declined" }),
            },
            created_at: at,
            read: false,
        }
    }

    /// R4039000: a new row replaces its account's unread row of the same kind, actor and subject
    /// (never a read one, nor another's); past `keep` an account loses only its own oldest.
    async fn r4039000_add_replaces_an_unread_row_and_keeps_the_newest(harness: &StoreHarness) {
        let [ana, bo, cy] = active_profiles(harness).await;
        let at = harness.now();
        let first = q!(
            harness,
            notifications_add(&notice(&ana.id, NotificationKind::DailyMove, Some(&bo.id), "game-1", at), 10)
        );
        assert_eq!(
            first,
            NotificationRow {
                id: first.id,
                profile_id: ana.id.clone(),
                kind: NotificationKind::DailyMove,
                actor_id: Some(bo.id.clone()),
                subject: Some("game-1".to_string()),
                payload: json!({ "outcome": "win", "reason": "concede" }),
                created_at: at,
                read_at: None,
            },
            "{}",
            harness.name
        );
        q!(
            harness,
            notifications_add(&notice(&ana.id, NotificationKind::DailyMove, Some(&cy.id), "game-1", at), 10)
        );
        q!(
            harness,
            notifications_add(&notice(&ana.id, NotificationKind::DailyEnded, Some(&bo.id), "game-1", at), 10)
        );
        q!(
            harness,
            notifications_add(&notice(&cy.id, NotificationKind::DailyMove, Some(&bo.id), "game-1", at), 10)
        );
        let second = q!(
            harness,
            notifications_add(
                &notice(&ana.id, NotificationKind::DailyMove, Some(&bo.id), "game-1", at + 1),
                10
            )
        );
        assert!(second.id > first.id, "{}: a newer row has the larger id", harness.name);
        let anas = q!(harness, notifications_page(&ana.id, None, 10));
        assert_eq!(anas.len(), 3, "{}: {anas:?}", harness.name);
        assert_eq!(anas[0], second, "{}", harness.name);
        assert!(!anas.iter().any(|row| row.id == first.id), "{}", harness.name);
        assert_eq!(q!(harness, notifications_page(&cy.id, None, 10)).len(), 1, "{}", harness.name);

        q!(harness, notifications_mark_read(&ana.id, Some(second.id), at + 2));
        q!(
            harness,
            notifications_add(
                &notice(&ana.id, NotificationKind::DailyMove, Some(&bo.id), "game-1", at + 3),
                10
            )
        );
        assert_eq!(q!(harness, notifications_page(&ana.id, None, 10)).len(), 4, "{}", harness.name);

        for n in 0..3 {
            q!(
                harness,
                notifications_add(
                    &notice(
                        &ana.id,
                        NotificationKind::ReplayShared,
                        Some(&bo.id),
                        &format!("replay-{n}"),
                        at + 4
                    ),
                    3
                )
            );
        }
        assert_eq!(
            subjects(&q!(harness, notifications_page(&ana.id, None, 10))),
            vec!["replay-2", "replay-1", "replay-0"],
            "{}",
            harness.name
        );
        assert_eq!(q!(harness, notifications_page(&cy.id, None, 10)).len(), 1, "{}", harness.name);
    }

    async fn r4039000_page_reads_newest_first_before_an_id(harness: &StoreHarness) {
        let [ana, bo] = active_profiles(harness).await;
        let at = harness.now();
        let mut ids = Vec::new();
        // `friendAccepted` counts without a request behind it (R5535000).
        for n in 0..5 {
            let row = q!(
                harness,
                notifications_add(
                    &notice(
                        &ana.id,
                        NotificationKind::FriendAccepted,
                        Some(&bo.id),
                        &format!("request-{n}"),
                        at + n
                    ),
                    100
                )
            );
            ids.push(row.id);
        }
        q!(
            harness,
            notifications_add(
                &notice(&bo.id, NotificationKind::FriendAccepted, Some(&ana.id), "request-x", at),
                100
            )
        );
        assert_eq!(
            subjects(&q!(harness, notifications_page(&ana.id, None, 2))),
            vec!["request-4", "request-3"],
            "{}",
            harness.name
        );
        assert_eq!(
            subjects(&q!(harness, notifications_page(&ana.id, Some(ids[3]), 2))),
            vec!["request-2", "request-1"],
            "{}",
            harness.name
        );
        assert_eq!(
            subjects(&q!(harness, notifications_page(&ana.id, Some(ids[1]), 2))),
            vec!["request-0"],
            "{}",
            harness.name
        );
        assert_eq!(q!(harness, notifications_page(&ana.id, Some(ids[0]), 2)), Vec::new(), "{}", harness.name);
        assert_eq!(q!(harness, notifications_page("not-a-uuid", None, 2)), Vec::new(), "{}", harness.name);
        assert_eq!(q!(harness, notifications_unread(&ana.id, at)), 5, "{}", harness.name);
    }

    /// R4039000: marking read touches only its own account's unread rows, up to an id inclusive or
    /// all, stamping each once; a delete takes only its own account's rows.
    async fn r4039000_mark_read_touches_only_its_profile_up_to_an_id(harness: &StoreHarness) {
        use jackioh_server::db::store::ReplayShare;
        let [ana, bo] = active_profiles(harness).await;
        let at = harness.now();
        // R5604000: each row counts while its share is held, one match per row.
        let mut ids = Vec::new();
        for _ in 0..3 {
            let over = id();
            q!(
                harness,
                shares_put(&ReplayShare {
                    match_id: over.clone(),
                    sharer: bo.id.clone(),
                    friend: ana.id.clone(),
                    created_at: at,
                })
            );
            let row = q!(
                harness,
                notifications_add(
                    &notice(&ana.id, NotificationKind::ReplayShared, Some(&bo.id), &over, at),
                    100
                )
            );
            ids.push(row.id);
        }
        let bos_match = id();
        q!(
            harness,
            shares_put(&ReplayShare {
                match_id: bos_match.clone(),
                sharer: ana.id.clone(),
                friend: bo.id.clone(),
                created_at: at,
            })
        );
        let bos = q!(
            harness,
            notifications_add(
                &notice(&bo.id, NotificationKind::ReplayShared, Some(&ana.id), &bos_match, at),
                100
            )
        );
        assert_eq!(
            q!(harness, notifications_mark_read(&ana.id, Some(ids[1]), at + 5)),
            2,
            "{}",
            harness.name
        );
        assert_eq!(q!(harness, notifications_unread(&ana.id, at)), 1, "{}", harness.name);
        assert_eq!(q!(harness, notifications_unread(&bo.id, at)), 1, "{}", harness.name);
        assert_eq!(q!(harness, notifications_mark_read(&ana.id, None, at + 6)), 1, "{}", harness.name);
        assert_eq!(q!(harness, notifications_mark_read(&ana.id, None, at + 7)), 0, "{}", harness.name);
        let anas = q!(harness, notifications_page(&ana.id, None, 10));
        assert_eq!(
            anas.iter().map(|row| row.read_at).collect::<Vec<_>>(),
            vec![Some(at + 6), Some(at + 5), Some(at + 5)],
            "{}",
            harness.name
        );
        assert_eq!(q!(harness, notifications_unread(&bo.id, at)), 1, "{}", harness.name);

        assert_eq!(q!(harness, notifications_delete(&ana.id, &[ids[0], bos.id])), 1, "{}", harness.name);
        assert_eq!(q!(harness, notifications_page(&ana.id, None, 10)).len(), 2, "{}", harness.name);
        assert_eq!(q!(harness, notifications_page(&bo.id, None, 10)), vec![bos], "{}", harness.name);
    }

    /// R4039000: the purge takes every row written before its cutoff, read or not.
    async fn r4039000_purge_drops_rows_before_its_cutoff(harness: &StoreHarness) {
        let [ana, bo] = active_profiles(harness).await;
        let at = harness.now();
        for (n, written) in [at - 10, at - 1, at, at + 1].into_iter().enumerate() {
            q!(
                harness,
                notifications_add(
                    &notice(
                        &ana.id,
                        NotificationKind::LobbyInvite,
                        Some(&bo.id),
                        &format!("lobby-{n}"),
                        written
                    ),
                    100
                )
            );
        }
        q!(harness, notifications_mark_read(&ana.id, None, at));
        q!(
            harness,
            notifications_add(
                &notice(&bo.id, NotificationKind::LobbyInvite, Some(&ana.id), "lobby-b", at - 10),
                100
            )
        );
        // R4691000: the oldest row, whoever it tells, is what the purge is next due for.
        assert_eq!(q!(harness, notifications_oldest_at()), Some(at - 10), "{}", harness.name);
        assert_eq!(q!(harness, notifications_purge(at)), 3, "{}", harness.name);
        assert_eq!(q!(harness, notifications_oldest_at()), Some(at), "{}", harness.name);
        assert_eq!(
            subjects(&q!(harness, notifications_page(&ana.id, None, 10))),
            vec!["lobby-3", "lobby-2"],
            "{}",
            harness.name
        );
        assert_eq!(q!(harness, notifications_page(&bo.id, None, 10)), Vec::new(), "{}", harness.name);
        assert_eq!(q!(harness, notifications_purge(at)), 0, "{}", harness.name);
    }

    /// Migration 0093: a deleted profile takes the rows that tell it and those it is the actor of.
    async fn r4039000_a_deleted_profile_takes_its_rows_both_ways(harness: &StoreHarness) {
        let [ana, bo, gone] = active_profiles(harness).await;
        let at = harness.now();
        q!(
            harness,
            notifications_add(
                &notice(&ana.id, NotificationKind::DailyMove, Some(&gone.id), "game-1", at),
                100
            )
        );
        q!(
            harness,
            notifications_add(
                &notice(&gone.id, NotificationKind::DailyMove, Some(&ana.id), "game-1", at),
                100
            )
        );
        let kept = q!(
            harness,
            notifications_add(&notice(&ana.id, NotificationKind::DailyMove, Some(&bo.id), "game-2", at), 100)
        );
        assert!(q!(harness, profiles_remove(&gone.id)), "{}", harness.name);
        assert_eq!(q!(harness, notifications_page(&ana.id, None, 10)), vec![kept], "{}", harness.name);
        assert_eq!(q!(harness, notifications_page(&gone.id, None, 10)), Vec::new(), "{}", harness.name);
    }

    /// R4233000: `notifications_mark_subject` marks only its account's unread rows of one of the
    /// kinds about the subject (by the actor when given); a second call marks nothing.
    async fn r4233000_mark_subject_marks_only_matching_kind_subject_and_actor(harness: &StoreHarness) {
        let [ana, bo, cy] = active_profiles(harness).await;
        let at = harness.now();
        // `dailyAnswered` counts without a challenge behind it (R5535000).
        // A read row of the same kind, actor and subject stays read, never replaced.
        q!(
            harness,
            notifications_add(
                &notice(&ana.id, NotificationKind::DailyAnswered, Some(&bo.id), "ch-0", at),
                100
            )
        );
        q!(harness, notifications_mark_read(&ana.id, None, at + 1));
        q!(
            harness,
            notifications_add(
                &notice(&ana.id, NotificationKind::DailyAnswered, Some(&bo.id), "ch-0", at + 2),
                100
            )
        );
        assert_eq!(q!(harness, notifications_page(&ana.id, None, 10)).len(), 2, "{}", harness.name);
        q!(
            harness,
            notifications_add(
                &notice(&ana.id, NotificationKind::DailyAnswered, Some(&bo.id), "ch-1", at),
                100
            )
        );
        q!(
            harness,
            notifications_add(
                &notice(&ana.id, NotificationKind::DailyAnswered, Some(&bo.id), "ch-2", at),
                100
            )
        );
        q!(
            harness,
            notifications_add(&notice(&ana.id, NotificationKind::DailyMove, Some(&bo.id), "ch-1", at), 100)
        );
        q!(
            harness,
            notifications_add(
                &notice(&ana.id, NotificationKind::DailyAnswered, Some(&cy.id), "ch-1", at),
                100
            )
        );
        q!(
            harness,
            notifications_add(
                &notice(&cy.id, NotificationKind::DailyAnswered, Some(&bo.id), "ch-1", at),
                100
            )
        );
        assert_eq!(q!(harness, notifications_page(&ana.id, None, 10)).len(), 6, "{}", harness.name);

        assert_eq!(
            q!(
                harness,
                notifications_mark_subject(
                    &ana.id,
                    &[NotificationKind::DailyAnswered],
                    "ch-1",
                    Some(&bo.id),
                    at + 3
                )
            ),
            1,
            "{}",
            harness.name
        );
        let anas = q!(harness, notifications_page(&ana.id, None, 10));
        assert_eq!(
            anas.iter()
                .find(|row| row.subject.as_deref() == Some("ch-1")
                    && row.kind == NotificationKind::DailyAnswered
                    && row.actor_id.as_deref() == Some(bo.id.as_str()))
                .and_then(|row| row.read_at),
            Some(at + 3),
            "{}: {anas:?}",
            harness.name
        );
        assert_eq!(q!(harness, notifications_unread(&ana.id, at + 3)), 4, "{}", harness.name);
        assert_eq!(
            q!(
                harness,
                notifications_mark_subject(
                    &ana.id,
                    &[NotificationKind::DailyAnswered],
                    "ch-1",
                    Some(&bo.id),
                    at + 4
                )
            ),
            0,
            "{}",
            harness.name
        );
        assert_eq!(q!(harness, notifications_unread(&cy.id, at + 4)), 1, "{}", harness.name);
        assert_eq!(
            q!(harness, notifications_page(&ana.id, None, 10)).len(),
            6,
            "{}: nothing deleted",
            harness.name
        );

        assert_eq!(
            q!(
                harness,
                notifications_mark_subject(
                    &ana.id,
                    &[NotificationKind::DailyAnswered, NotificationKind::DailyMove],
                    "ch-1",
                    None,
                    at + 5
                )
            ),
            2,
            "{}",
            harness.name
        );
        assert_eq!(q!(harness, notifications_unread(&ana.id, at + 5)), 2, "{}", harness.name);
        assert_eq!(
            subjects(&q!(harness, notifications_page(&ana.id, None, 10)))
                .into_iter()
                .filter(|subject| subject == "ch-2")
                .count(),
            1,
            "{}",
            harness.name
        );
    }

    /// R5638000: `notifications_mark_game` marks only its account's unread rows about that daily
    /// game: `dailyMove` and `dailyEnded` by subject, the accepted `dailyAnswered` by its payload's
    /// `matchId`. A declined answer, other kinds, other games', other accounts' and read rows stay.
    async fn r5638000_mark_game_marks_only_its_games_move_ended_and_accept_rows(harness: &StoreHarness) {
        let [ana, bo, cy] = active_profiles(harness).await;
        let at = harness.now();
        q!(
            harness,
            notifications_add(&notice(&ana.id, NotificationKind::DailyMove, Some(&bo.id), "game-1", at), 100)
        );
        q!(harness, notifications_mark_read(&ana.id, None, at + 1));
        q!(
            harness,
            notifications_add(
                &notice(&ana.id, NotificationKind::DailyMove, Some(&bo.id), "game-1", at + 2),
                100
            )
        );
        q!(
            harness,
            notifications_add(
                &notice(&ana.id, NotificationKind::DailyEnded, Some(&bo.id), "game-1", at + 2),
                100
            )
        );
        q!(harness, notifications_add(&answered(&ana.id, Some(&bo.id), "ch-9", Some("game-1"), at + 2), 100));
        q!(harness, notifications_add(&answered(&ana.id, Some(&bo.id), "ch-8", None, at + 2), 100));
        q!(
            harness,
            notifications_add(
                &notice(&ana.id, NotificationKind::ReplayShared, Some(&bo.id), "game-1", at + 2),
                100
            )
        );
        q!(
            harness,
            notifications_add(
                &notice(&ana.id, NotificationKind::DailyChallenge, Some(&bo.id), "ch-7", at + 2),
                100
            )
        );
        q!(
            harness,
            notifications_add(
                &notice(&ana.id, NotificationKind::FriendRequest, Some(&bo.id), "req-1", at + 2),
                100
            )
        );
        q!(
            harness,
            notifications_add(
                &notice(&ana.id, NotificationKind::FriendAccepted, Some(&bo.id), "fr-1", at + 2),
                100
            )
        );
        q!(
            harness,
            notifications_add(
                &notice(&ana.id, NotificationKind::LobbyInvite, Some(&bo.id), "lobby-1", at + 2),
                100
            )
        );
        q!(
            harness,
            notifications_add(
                &notice(&ana.id, NotificationKind::DailyMove, Some(&bo.id), "game-2", at + 2),
                100
            )
        );
        q!(harness, notifications_add(&answered(&ana.id, Some(&bo.id), "ch-6", Some("game-2"), at + 2), 100));
        q!(
            harness,
            notifications_add(
                &notice(&cy.id, NotificationKind::DailyMove, Some(&bo.id), "game-1", at + 2),
                100
            )
        );
        q!(harness, notifications_add(&answered(&cy.id, Some(&bo.id), "ch-5", Some("game-1"), at + 2), 100));
        assert_eq!(q!(harness, notifications_page(&ana.id, None, 20)).len(), 12, "{}", harness.name);

        assert_eq!(q!(harness, notifications_mark_game(&ana.id, "game-1", at + 3)), 3, "{}", harness.name);
        let anas = q!(harness, notifications_page(&ana.id, None, 20));
        let read_at = |kind: NotificationKind, subject: &str| {
            anas.iter()
                .filter(|row| row.kind == kind && row.subject.as_deref() == Some(subject))
                .map(|row| row.read_at)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            read_at(NotificationKind::DailyMove, "game-1"),
            vec![Some(at + 3), Some(at + 1)],
            "{}: {anas:?}",
            harness.name
        );
        assert_eq!(
            read_at(NotificationKind::DailyEnded, "game-1"),
            vec![Some(at + 3)],
            "{}: {anas:?}",
            harness.name
        );
        let accept = anas
            .iter()
            .find(|row| row.kind == NotificationKind::DailyAnswered && row.subject.as_deref() == Some("ch-9"))
            .expect("the accepted answer");
        assert_eq!(accept.read_at, Some(at + 3), "{}: {anas:?}", harness.name);
        for (kind, subject) in [
            (NotificationKind::DailyAnswered, "ch-8"),
            (NotificationKind::ReplayShared, "game-1"),
            (NotificationKind::DailyChallenge, "ch-7"),
            (NotificationKind::FriendRequest, "req-1"),
            (NotificationKind::FriendAccepted, "fr-1"),
            (NotificationKind::LobbyInvite, "lobby-1"),
            (NotificationKind::DailyMove, "game-2"),
            (NotificationKind::DailyAnswered, "ch-6"),
        ] {
            assert_eq!(read_at(kind, subject), vec![None], "{}: {kind:?} {subject}", harness.name);
        }
        let cys = q!(harness, notifications_page(&cy.id, None, 10));
        assert!(cys.iter().all(|row| row.read_at.is_none()), "{}: {cys:?}", harness.name);
        assert_eq!(q!(harness, notifications_mark_game(&ana.id, "game-1", at + 4)), 0, "{}", harness.name);
        assert_eq!(
            q!(harness, notifications_page(&ana.id, None, 20)).len(),
            12,
            "{}: nothing deleted",
            harness.name
        );
    }

    /// R4233000: `notifications_unread` leaves out a `lobbyInvite` whose lobby is gone, started or
    /// expired; other kinds count and the rows stay listed.
    async fn r4233000_unread_leaves_out_a_dead_lobby_invite(harness: &StoreHarness) {
        use jackioh_server::lobby::store::Lobby;

        let [ana, bo] = active_profiles(harness).await;
        let at = harness.now();
        fn lobby(code: &str, host: &str, at: i64, expires_at: i64, started_at: Option<i64>) -> Lobby {
            from(json!({
                "code": code,
                "host": host,
                "guest": null,
                "settings": { "format": "duel", "mode": "bo1" },
                "hostPick": null,
                "guestPick": null,
                "hostReady": false,
                "guestReady": false,
                "rev": 0,
                "catalogVersion": CATALOG_VERSION,
                "createdAt": at,
                "expiresAt": expires_at,
                "matchId": null,
                "seriesId": null,
                "startedAt": started_at,
            }))
        }
        assert!(q!(harness, lobbies_create(&lobby("LOBBAB", &bo.id, at, at + 900_000, None))));
        q!(
            harness,
            notifications_add(
                &notice(&ana.id, NotificationKind::LobbyInvite, Some(&bo.id), "LOBBAB", at),
                100
            )
        );
        q!(
            harness,
            notifications_add(&notice(&ana.id, NotificationKind::DailyMove, Some(&bo.id), "game-1", at), 100)
        );
        assert_eq!(
            q!(harness, notifications_unread(&ana.id, at)),
            2,
            "{}: an open lobby's invite counts",
            harness.name
        );

        let started: Lobby = from(spread(
            j(&lobby("LOBBAB", &bo.id, at, at + 900_000, None)),
            json!({ "rev": 1, "startedAt": at + 1 }),
        ));
        assert!(q!(harness, lobbies_update(&started, 0)));
        assert_eq!(
            q!(harness, notifications_unread(&ana.id, at + 1)),
            1,
            "{}: a started lobby's invite counts nowhere",
            harness.name
        );

        let expired: Lobby =
            from(spread(j(&started), json!({ "rev": 2, "startedAt": null, "expiresAt": at - 1 })));
        assert!(q!(harness, lobbies_update(&expired, 1)));
        assert_eq!(
            q!(harness, notifications_unread(&ana.id, at)),
            1,
            "{}: an expired lobby's invite counts nowhere",
            harness.name
        );
        assert!(q!(harness, lobbies_delete("LOBBAB")));
        assert_eq!(
            q!(harness, notifications_unread(&ana.id, at)),
            1,
            "{}: a gone lobby's invite counts nowhere",
            harness.name
        );

        assert_eq!(
            subjects(&q!(harness, notifications_page(&ana.id, None, 10))),
            vec!["game-1", "LOBBAB"],
            "{}",
            harness.name
        );
    }

    /// R4348000: `notifications_delete_between` deletes only rows whose recipient is one of the two
    /// and whose actor is the other, either way, read or not; a second call deletes nothing.
    async fn r4348000_delete_between_removes_only_the_pairs_rows_either_way(harness: &StoreHarness) {
        let [ana, bo, cy] = active_profiles(harness).await;
        let at = harness.now();
        // `friendAccepted` counts without a request behind it (R5535000).
        q!(
            harness,
            notifications_add(
                &notice(&ana.id, NotificationKind::FriendAccepted, Some(&bo.id), "ab", at),
                100
            )
        );
        q!(
            harness,
            notifications_add(
                &notice(&bo.id, NotificationKind::FriendAccepted, Some(&ana.id), "ba", at),
                100
            )
        );
        q!(
            harness,
            notifications_add(
                &notice(&ana.id, NotificationKind::FriendAccepted, Some(&cy.id), "ac", at),
                100
            )
        );
        q!(
            harness,
            notifications_add(&notice(&bo.id, NotificationKind::FriendAccepted, Some(&cy.id), "bc", at), 100)
        );
        q!(
            harness,
            notifications_add(&notice(&cy.id, NotificationKind::FriendAccepted, Some(&bo.id), "cb", at), 100)
        );
        q!(harness, notifications_add(&notice(&ana.id, NotificationKind::DailyEnded, None, "sys", at), 100));
        assert_eq!(q!(harness, notifications_unread(&ana.id, at)), 3, "{}", harness.name);
        assert_eq!(q!(harness, notifications_unread(&bo.id, at)), 2, "{}", harness.name);
        assert_eq!(q!(harness, notifications_delete_between(&ana.id, &bo.id)), 2, "{}", harness.name);
        assert_eq!(
            subjects(&q!(harness, notifications_page(&ana.id, None, 10))),
            vec!["sys", "ac"],
            "{}",
            harness.name
        );
        assert_eq!(
            subjects(&q!(harness, notifications_page(&bo.id, None, 10))),
            vec!["bc"],
            "{}",
            harness.name
        );
        assert_eq!(
            subjects(&q!(harness, notifications_page(&cy.id, None, 10))),
            vec!["cb"],
            "{}",
            harness.name
        );
        assert_eq!(q!(harness, notifications_unread(&ana.id, at)), 2, "{}", harness.name);
        assert_eq!(q!(harness, notifications_unread(&bo.id, at)), 1, "{}", harness.name);
        assert_eq!(q!(harness, notifications_delete_between(&ana.id, &bo.id)), 0, "{}", harness.name);
        q!(
            harness,
            notifications_add(&notice(&ana.id, NotificationKind::DailyMove, Some(&bo.id), "game-9", at), 100)
        );
        q!(harness, notifications_mark_read(&ana.id, None, at + 1));
        assert_eq!(q!(harness, notifications_delete_between(&ana.id, &bo.id)), 1, "{}", harness.name);
    }

    /// R5476000: `notifications_invitees` lists every profile whose feed holds a `lobbyInvite` about
    /// one lobby code, read or not, and none holding another kind or code.
    async fn r5476000_invitees_lists_every_profile_holding_an_invite_for_its_lobby(harness: &StoreHarness) {
        let [ana, bo, cy] = active_profiles(harness).await;
        let at = harness.now();
        q!(
            harness,
            notifications_add(
                &notice(&ana.id, NotificationKind::LobbyInvite, Some(&cy.id), "LOBBAB", at),
                100
            )
        );
        q!(
            harness,
            notifications_add(
                &notice(&bo.id, NotificationKind::LobbyInvite, Some(&cy.id), "LOBBAB", at),
                100
            )
        );
        q!(harness, notifications_mark_read(&bo.id, None, at + 1));
        q!(
            harness,
            notifications_add(
                &notice(&ana.id, NotificationKind::DailyMove, Some(&cy.id), "LOBBAB", at + 2),
                100
            )
        );
        q!(
            harness,
            notifications_add(
                &notice(&ana.id, NotificationKind::LobbyInvite, Some(&cy.id), "OTHER", at + 3),
                100
            )
        );
        let mut holding = vec![ana.id.clone(), bo.id.clone()];
        holding.sort();
        assert_eq!(q!(harness, notifications_invitees("LOBBAB")), holding, "{}", harness.name);
        assert_eq!(q!(harness, notifications_invitees("OTHER")), vec![ana.id.clone()], "{}", harness.name);
        assert_eq!(q!(harness, notifications_invitees("MISSING")), Vec::<String>::new(), "{}", harness.name);
    }

    /// R5535000: `notifications_unread` counts a `friendRequest` only while its request to the row's
    /// owner is there, and a `dailyChallenge` only while its challenge is open and unlapsed at `now`;
    /// a subject that is no id or names another account's counts nowhere. Other kinds count.
    async fn r5535000_unread_counts_a_request_or_challenge_only_while_it_waits(harness: &StoreHarness) {
        use jackioh_server::db::store::{
            DailyInviteKind, DailyInviteRow, DailyInviteState, FriendRequestRow, QueueMode,
        };
        let [ana, bo, cy] = active_profiles(harness).await;
        let at = harness.now();
        let request = FriendRequestRow {
            id: id(),
            from_profile: bo.id.clone(),
            to_profile: ana.id.clone(),
            created_at: at,
        };
        assert!(q!(harness, friends_request_create(&request)), "{}", harness.name);
        let challenge = DailyInviteRow {
            id: id(),
            kind: DailyInviteKind::Challenge,
            from_profile: bo.id.clone(),
            to_profile: Some(ana.id.clone()),
            mode: QueueMode::Bo1,
            per_move_days: 3,
            choice: json!({ "deck": { "name": "Aggro", "cards": ["core-001", "core-002"] } }),
            state: DailyInviteState::Open,
            match_id: None,
            created_at: at,
            expires_at: at + 60_000,
        };
        assert!(q!(harness, daily_invites_create(&challenge, at)), "{}", harness.name);
        q!(
            harness,
            notifications_add(
                &notice(&ana.id, NotificationKind::FriendRequest, Some(&bo.id), &request.id, at),
                100
            )
        );
        q!(
            harness,
            notifications_add(
                &notice(&ana.id, NotificationKind::DailyChallenge, Some(&bo.id), &challenge.id, at),
                100
            )
        );
        q!(
            harness,
            notifications_add(
                &notice(&ana.id, NotificationKind::FriendRequest, Some(&bo.id), "not-a-request", at),
                100
            )
        );
        q!(
            harness,
            notifications_add(
                &notice(&ana.id, NotificationKind::DailyChallenge, Some(&bo.id), "not-a-challenge", at),
                100
            )
        );
        q!(
            harness,
            notifications_add(&notice(&ana.id, NotificationKind::DailyMove, Some(&bo.id), "game-1", at), 100)
        );
        q!(
            harness,
            notifications_add(
                &notice(&cy.id, NotificationKind::FriendRequest, Some(&bo.id), &request.id, at),
                100
            )
        );
        q!(
            harness,
            notifications_add(
                &notice(&cy.id, NotificationKind::DailyChallenge, Some(&bo.id), &challenge.id, at),
                100
            )
        );

        assert_eq!(q!(harness, notifications_unread(&ana.id, at)), 3, "{}", harness.name);
        assert_eq!(q!(harness, notifications_unread(&cy.id, at)), 0, "{}", harness.name);
        assert_eq!(q!(harness, notifications_unread(&ana.id, at + 60_000)), 2, "{}", harness.name);
        assert!(q!(harness, friends_request_delete(&request.id)), "{}", harness.name);
        assert_eq!(q!(harness, notifications_unread(&ana.id, at)), 2, "{}", harness.name);
        assert!(
            q!(harness, daily_invites_close(&challenge.id, DailyInviteState::Cancelled, None)).is_some(),
            "{}",
            harness.name
        );
        assert_eq!(q!(harness, notifications_unread(&ana.id, at)), 1, "{}", harness.name);
        let anas = q!(harness, notifications_page(&ana.id, None, 10));
        assert_eq!(anas.len(), 5, "{}: {anas:?}", harness.name);
        assert!(anas.iter().all(|row| row.read_at.is_none()), "{}: {anas:?}", harness.name);
    }

    /// R5604000: `notifications_unread` counts a `replayShared` only while its share is held: a
    /// take-back, an unfriending and the purge of a logless match's share each stop it, while the
    /// other seat's row keeps counting; a subject naming no share counts nowhere.
    async fn r5604000_unread_counts_a_share_only_while_it_is_held(harness: &StoreHarness) {
        use jackioh_server::db::store::ReplayShare;
        let [ana, bo, cy] = active_profiles(harness).await;
        let at = harness.now();
        let over = id();
        q!(harness, matches_create(&match_row(&over, &ana.id, &bo.id, harness, at)));
        q!(harness, matches_append_actions(&[action_row(&over, 1, "p1", "n1", at)]));
        let logless = id();
        let share = |match_id: &str, sharer: &str| ReplayShare {
            match_id: match_id.to_string(),
            sharer: sharer.to_string(),
            friend: ana.id.clone(),
            created_at: at,
        };
        q!(harness, shares_put(&share(&over, &bo.id)));
        q!(harness, shares_put(&share(&logless, &bo.id)));
        q!(
            harness,
            notifications_add(&notice(&ana.id, NotificationKind::ReplayShared, Some(&bo.id), &over, at), 100)
        );
        q!(
            harness,
            notifications_add(
                &notice(&ana.id, NotificationKind::ReplayShared, Some(&bo.id), &logless, at),
                100
            )
        );
        q!(
            harness,
            notifications_add(
                &notice(&ana.id, NotificationKind::ReplayShared, Some(&bo.id), "not-a-share", at),
                100
            )
        );
        q!(
            harness,
            notifications_add(&notice(&cy.id, NotificationKind::ReplayShared, Some(&bo.id), &over, at), 100)
        );

        assert_eq!(q!(harness, notifications_unread(&ana.id, at)), 2, "{}", harness.name);
        assert_eq!(q!(harness, notifications_unread(&cy.id, at)), 0, "{}", harness.name);
        q!(harness, shares_remove(&over, &bo.id, &ana.id));
        assert_eq!(q!(harness, notifications_unread(&ana.id, at)), 1, "{}", harness.name);
        assert_eq!(q!(harness, shares_purge_orphaned()), 1, "{}", harness.name);
        assert_eq!(q!(harness, notifications_unread(&ana.id, at)), 0, "{}", harness.name);
        q!(harness, shares_put(&share(&over, &bo.id)));
        assert_eq!(q!(harness, notifications_unread(&ana.id, at)), 1, "{}", harness.name);
        q!(harness, shares_remove_between(&bo.id, &ana.id));
        assert_eq!(q!(harness, notifications_unread(&ana.id, at)), 0, "{}", harness.name);
        q!(harness, shares_put(&share(&over, &bo.id)));
        q!(harness, shares_put(&share(&over, &cy.id)));
        q!(
            harness,
            notifications_add(&notice(&ana.id, NotificationKind::ReplayShared, Some(&cy.id), &over, at), 100)
        );
        assert_eq!(q!(harness, notifications_unread(&ana.id, at)), 2, "{}", harness.name);
        q!(harness, shares_remove(&over, &bo.id, &ana.id));
        assert_eq!(q!(harness, notifications_unread(&ana.id, at)), 1, "{}", harness.name);
        let anas = q!(harness, notifications_page(&ana.id, None, 10));
        assert_eq!(anas.len(), 4, "{}: {anas:?}", harness.name);
        assert!(anas.iter().all(|row| row.read_at.is_none()), "{}: {anas:?}", harness.name);
    }

    both_stores!(
        r4039000_add_replaces_an_unread_row_and_keeps_the_newest,
        r4039000_page_reads_newest_first_before_an_id,
        r4039000_mark_read_touches_only_its_profile_up_to_an_id,
        r4039000_purge_drops_rows_before_its_cutoff,
        r4039000_a_deleted_profile_takes_its_rows_both_ways,
        r4233000_mark_subject_marks_only_matching_kind_subject_and_actor,
        r5638000_mark_game_marks_only_its_games_move_ended_and_accept_rows,
        r4233000_unread_leaves_out_a_dead_lobby_invite,
        r4348000_delete_between_removes_only_the_pairs_rows_either_way,
        r5476000_invitees_lists_every_profile_holding_an_invite_for_its_lobby,
        r5535000_unread_counts_a_request_or_challenge_only_while_it_waits,
        r5604000_unread_counts_a_share_only_while_it_is_held,
    );
}

mod r6080000_player_lookup {
    use super::bots::new_bot;
    use super::r1434_usernames::claim;
    use super::replays::a_match;
    use super::*;

    async fn found(harness: &StoreHarness, prefix: &str, limit: i64) -> Vec<String> {
        q!(harness, profiles_search_username(prefix, limit)).into_iter().map(|profile| profile.id).collect()
    }

    async fn page(
        harness: &StoreHarness,
        profile_id: &str,
        limit: i64,
        before: Option<ReplayCursor>,
    ) -> Vec<String> {
        q!(harness, matches_of_profile(profile_id, limit, before)).into_iter().map(|row| row.id).collect()
    }

    /// R6080000: a prefix of keys in byte order (the C collation: `max_z` before `maximus`, where a
    /// language's collation, ignoring the `_`, puts it last), a bare name before its tags, people only;
    /// an account's matches newest first, its purged log among them, paged strictly below a cursor whose
    /// time another match shares.
    async fn r6080000_a_prefix_and_a_match_page_read_the_same_in_both_stores(harness: &StoreHarness) {
        let [max, max_1, maxine, maximus, max_z, mia] = active_profiles(harness).await;
        let at = harness.now();
        assert_eq!(claim(harness, &max.id, "Max", at).await, None);
        assert_eq!(claim(harness, &max_1.id, "Max", at).await, Some(1));
        claim(harness, &maxine.id, "Maxine", at).await;
        claim(harness, &maximus.id, "MAXIMUS", at).await;
        claim(harness, &max_z.id, "Max_z", at).await;
        claim(harness, &mia.id, "Mia", at).await;
        let bot = new_bot(0, at, 1000.0);
        q!(harness, bots_create(&bot));
        claim(harness, &bot.profile_id, "Maxbot", at).await;

        let every =
            vec![max.id.clone(), max_1.id.clone(), max_z.id.clone(), maximus.id.clone(), maxine.id.clone()];
        assert_eq!(found(harness, "max", 10).await, every, "{}", harness.name);
        assert_eq!(found(harness, "max", 2).await, every[..2].to_vec(), "{}", harness.name);
        assert_eq!(found(harness, "maxi", 10).await, every[3..].to_vec(), "{}", harness.name);
        assert_eq!(found(harness, "mi", 10).await, vec![mia.id.clone()], "{}", harness.name);
        assert!(found(harness, "maxb", 10).await.is_empty(), "{}: a bot is never found", harness.name);
        assert!(found(harness, "mb", 10).await.is_empty(), "{}", harness.name);

        let (a, b, c) = (&max.id, &mia.id, &maxine.id);
        let now = harness.now();
        let oldest = a_match(harness, (a, b), 2, Some(now - 4_000), true).await;
        let purged = a_match(harness, (b, a), 0, Some(now - 3_000), true).await;
        let tied_one = a_match(harness, (a, c), 1, Some(now - 1_000), true).await;
        let tied_two = a_match(harness, (c, a), 1, Some(now - 1_000), true).await;
        a_match(harness, (a, b), 1, None, false).await;
        a_match(harness, (a, b), 1, Some(now), false).await;
        a_match(harness, (b, c), 1, Some(now), true).await;
        let (high, low) = if tied_one > tied_two { (tied_one, tied_two) } else { (tied_two, tied_one) };

        let listed = q!(harness, matches_of_profile(a, 10, None));
        let ids: Vec<&str> = listed.iter().map(|row| row.id.as_str()).collect();
        assert_eq!(
            ids,
            vec![high.as_str(), low.as_str(), purged.as_str(), oldest.as_str()],
            "{}",
            harness.name
        );
        let actions: Vec<i64> = listed.iter().map(|row| row.actions).collect();
        assert_eq!(actions, vec![1, 1, 0, 2], "{}", harness.name);
        let kept = q!(harness, replays_list_with_modes(a, 10, None));
        assert_eq!(kept.len(), 3, "{}: the replays list leaves the purged log out", harness.name);

        let cursor = |id: &str, ended_at: i64| Some(ReplayCursor { ended_at, id: id.to_string() });
        assert_eq!(page(harness, a, 1, None).await, vec![high.clone()]);
        assert_eq!(page(harness, a, 2, cursor(&high, now - 1_000)).await, vec![low.clone(), purged.clone()]);
        assert_eq!(page(harness, a, 2, cursor(&purged, now - 3_000)).await, vec![oldest.clone()]);
        assert!(page(harness, a, 2, cursor(&oldest, now - 4_000)).await.is_empty());
        assert!(page(harness, &id(), 2, None).await.is_empty(), "{}", harness.name);
    }

    both_stores!(r6080000_a_prefix_and_a_match_page_read_the_same_in_both_stores);
}

mod r7858000_bot_tokens {
    //! SPEC §9.14 (migration 0117): a bot token is kept as its SHA-256 only, every ledger row a token's
    //! transaction writes records it, and a ban revokes every live token, through both stores.

    use super::*;
    use jackioh_server::bot_api::store::BotToken;
    use jackioh_server::bot_api::{mint_token, token_hash};
    use jackioh_server::cli::moderate::ban_profile;
    use jackioh_server::economy::store::{EconomyReason, InventoryGrant, InventoryItem};
    use jackioh_shared::bot_api::BotScope;

    fn token_row(id: &str, profile_id: &str, token: &str, revoked_at: Option<i64>) -> BotToken {
        BotToken {
            id: id.to_string(),
            profile_id: profile_id.to_string(),
            name: "runner".to_string(),
            token_hash: token_hash(token),
            scopes: vec![BotScope::AccountRead, BotScope::EconomyWrite],
            created_at: 1_000,
            expires_at: now_ms() + 86_400_000,
            revoked_at,
            last_used_at: None,
            last_ip_hash: None,
            standing: "probation".to_string(),
        }
    }

    fn pack(profile_id: &str) -> InventoryGrant {
        InventoryGrant {
            profile_id: profile_id.to_string(),
            item: InventoryItem::GlobalPack,
            key: String::new(),
            delta: 1,
            reason: EconomyReason::Dev,
            reference: None,
            dev: true,
            at: now_ms(),
        }
    }

    async fn r7858000_a_minted_token_is_stored_as_its_sha256_only(harness: &StoreHarness) {
        let profile = active_profile(harness, None).await;
        let token = mint_token();
        let id = "b0000000-0000-4000-8000-000000785800";
        q!(harness, bot_tokens_insert(&token_row(id, &profile.id, &token, None)));
        let found = must(q!(harness, bot_tokens_by_hash(&token_hash(&token))), "the token by its hash");
        assert_eq!((found.id.as_str(), found.token_hash.len()), (id, 64), "{}", harness.name);
        assert!(!format!("{found:?}").contains(&token), "{}: {found:?}", harness.name);
        assert_eq!(q!(harness, bot_tokens_by_hash(&token_hash(&mint_token()))), None, "{}", harness.name);
        assert_eq!(q!(harness, bot_tokens_list(&profile.id)), vec![found], "{}", harness.name);

        q!(harness, t => async {
            t.bot_tokens_stamp(id).await?;
            t.economy_inventory_grant(&pack(&profile.id)).await
        });
        q!(harness, economy_inventory_grant(&pack(&profile.id)));
        assert_eq!(
            q!(harness, bot_tokens_ledger_rows(id)),
            vec![("inventory_grants".to_string(), 1)],
            "{}: only the stamped transaction's row",
            harness.name
        );

        assert!(q!(harness, bot_tokens_revoke(&profile.id, id, 5_000)), "{}", harness.name);
        assert!(q!(harness, bot_tokens_revoke(&profile.id, id, 6_000)), "{}", harness.name);
        let other = active_profile(harness, None).await;
        assert!(!q!(harness, bot_tokens_revoke(&other.id, id, 7_000)), "{}", harness.name);
        assert!(!q!(harness, bot_tokens_revoke(&profile.id, "not-a-uuid", 7_000)), "{}", harness.name);
        let listed = q!(harness, bot_tokens_list(&profile.id));
        assert_eq!(listed[0].revoked_at, Some(5_000), "{}: the first revoke stands", harness.name);
    }

    async fn r7858004_banning_revokes_live_tokens(harness: &StoreHarness) {
        let profile = active_profile(harness, None).await;
        let live = "b0000000-0000-4000-8000-000000785801";
        let revoked = "b0000000-0000-4000-8000-000000785802";
        q!(harness, bot_tokens_insert(&token_row(live, &profile.id, &mint_token(), None)));
        q!(harness, bot_tokens_insert(&token_row(revoked, &profile.id, &mint_token(), Some(5_000))));
        ban_profile(&harness.db, &profile.id).await.expect("the ban lands");
        let rows = q!(harness, bot_tokens_list(&profile.id));
        let revoked_at = |id: &str| rows.iter().find(|row| row.id == id).and_then(|row| row.revoked_at);
        assert!(revoked_at(live).is_some(), "{}: {rows:?}", harness.name);
        assert_eq!(revoked_at(revoked), Some(5_000), "{}: an earlier revoke stands", harness.name);
    }

    /// One batched read answers what a `bot_tokens_list` per owner does: the same tokens, in the same order.
    async fn bot_tokens_list_of_groups_what_a_list_per_owner_reads(harness: &StoreHarness) {
        let [many, one, none] = active_profiles::<3>(harness).await;
        let rows = [
            ("b0000000-0000-4000-8000-000000785811", &many.id, 1_000, None),
            ("b0000000-0000-4000-8000-000000785812", &many.id, 1_000, Some(5_000)),
            ("b0000000-0000-4000-8000-000000785813", &many.id, 3_000, None),
            ("b0000000-0000-4000-8000-000000785814", &one.id, 2_000, None),
        ];
        for (id, owner, created_at, revoked_at) in rows {
            let token = BotToken {
                created_at,
                last_ip_hash: Some(format!("ip-{id}")),
                ..token_row(id, owner, &mint_token(), revoked_at)
            };
            q!(harness, bot_tokens_insert(&token));
        }
        let asked = vec![many.id.clone(), one.id.clone(), none.id.clone(), "not-a-uuid".to_string()];
        let grouped = q!(harness, bot_tokens_list_of(&asked));
        assert_eq!(grouped.len(), 2, "{}: the owner with none is left out: {grouped:?}", harness.name);
        for owner in [&many, &one] {
            assert_eq!(
                grouped.get(&owner.id),
                Some(&q!(harness, bot_tokens_list(&owner.id))),
                "{}",
                harness.name
            );
        }
        assert_eq!(grouped[&many.id].len(), 3, "{}", harness.name);
        let only_one = q!(harness, bot_tokens_list_of(std::slice::from_ref(&one.id)));
        assert_eq!(only_one.keys().collect::<Vec<_>>(), vec![&one.id], "{}", harness.name);
        assert!(q!(harness, bot_tokens_list_of(&[])).is_empty(), "{}", harness.name);
        assert!(
            q!(harness, bot_tokens_list_of(std::slice::from_ref(&none.id))).is_empty(),
            "{}",
            harness.name
        );
    }

    both_stores!(
        r7858000_a_minted_token_is_stored_as_its_sha256_only,
        r7858004_banning_revokes_live_tokens,
        bot_tokens_list_of_groups_what_a_list_per_owner_reads
    );
}

mod r7859005_bot_conduct {
    //! SPEC §9.14 (migration 0118): a bot seat's conduct in a match is one row per (match, home seat,
    //! token); recording the same key again adds the counts and keeps the later time, through both stores.

    use super::*;
    use jackioh_server::bot_api::store::BotConductRow;

    const TOKEN: &str = "b0000000-0000-4000-8000-000007859005";
    const OTHER_TOKEN: &str = "b0000000-0000-4000-8000-000007859006";

    fn conduct(
        match_id: &str,
        seat: PlayerId,
        token_id: &str,
        counts: [i32; 4],
        recorded_at: i64,
    ) -> BotConductRow {
        let [refused, too_fast, expired, malformed] = counts;
        BotConductRow {
            match_id: match_id.to_string(),
            seat,
            token_id: token_id.to_string(),
            refused,
            too_fast,
            expired,
            malformed,
            recorded_at,
            actions_sent: 0,
            turns: 0,
            clock_turns: 0,
            idle_turns: 0,
            ending: None,
            ended_turn: None,
            vs_person: false,
            objected: false,
        }
    }

    async fn r7859005_bot_conduct_rows_round_trip(harness: &StoreHarness) {
        let [p1, p2] = active_profiles::<2>(harness).await;
        let (first, second) = (id(), id());
        let now = harness.now();
        q!(harness, matches_create(&match_row(&first, &p1.id, &p2.id, harness, now)));
        q!(harness, matches_create(&match_row(&second, &p1.id, &p2.id, harness, now)));

        q!(
            harness,
            bot_conduct_record(&[
                conduct(&first, PlayerId::P1, TOKEN, [1, 0, 2, 0], 100),
                conduct(&second, PlayerId::P2, TOKEN, [0, 3, 0, 1], 200),
                conduct(&first, PlayerId::P2, OTHER_TOKEN, [5, 5, 5, 5], 300),
            ])
        );
        // The same key again: the counts add and the later time stands, whichever order they come in.
        q!(
            harness,
            bot_conduct_record(&[
                conduct(&first, PlayerId::P1, TOKEN, [2, 1, 0, 4], 150),
                conduct(&second, PlayerId::P1, TOKEN, [0, 0, 1, 0], 200),
            ])
        );
        q!(harness, bot_conduct_record(&[conduct(&first, PlayerId::P1, TOKEN, [0, 0, 0, 1], 120)]));

        let rows = q!(harness, bot_conduct_for_token(TOKEN));
        assert_eq!(
            rows,
            vec![
                conduct(&second, PlayerId::P1, TOKEN, [0, 0, 1, 0], 200),
                conduct(&second, PlayerId::P2, TOKEN, [0, 3, 0, 1], 200),
                conduct(&first, PlayerId::P1, TOKEN, [3, 1, 2, 5], 150),
            ],
            "{}: newest first, then by match and seat",
            harness.name
        );
        assert_eq!(
            q!(harness, bot_conduct_for_token(OTHER_TOKEN)),
            vec![conduct(&first, PlayerId::P2, OTHER_TOKEN, [5, 5, 5, 5], 300)],
            "{}",
            harness.name
        );
        assert_eq!(q!(harness, bot_conduct_for_token("not-a-uuid")), Vec::new(), "{}", harness.name);

        let unknown =
            call!(harness, bot_conduct_record(&[conduct(&id(), PlayerId::P1, TOKEN, [1, 0, 0, 0], 400)]));
        assert!(unknown.is_err(), "{}: a row names a match", harness.name);
        let negative =
            call!(harness, bot_conduct_record(&[conduct(&first, PlayerId::P2, TOKEN, [-1, 0, 0, 0], 400)]));
        assert!(negative.is_err(), "{}: no count is negative", harness.name);
        assert_eq!(q!(harness, bot_conduct_for_token(TOKEN)).len(), 3, "{}: neither wrote", harness.name);
    }

    both_stores!(r7859005_bot_conduct_rows_round_trip);
}

mod r7860000_bot_standing {
    //! SPEC §9.14, Conduct (migration 0119): a conduct row's new columns, the window a judgement reads, a
    //! block's objection, a token's standing and the moderation list, and the hour counts, through both
    //! stores.

    use super::*;
    use jackioh_server::bot_api::store::{
        BotConductRow, BotHourCountsRow, BotRecordsPurged, BotStandingUpdate, BotToken,
    };
    use jackioh_server::bot_api::{mint_token, token_hash};
    use jackioh_shared::bot_api::BotScope;
    use jackioh_shared::bot_conduct::{BotStanding, ConductLevel, ConductReading, ConductSignal, GameEnding};

    const TOKEN: &str = "b0000000-0000-4000-8000-000007860000";
    const OTHER_TOKEN: &str = "b0000000-0000-4000-8000-000007860009";

    fn token_row(id: &str, profile_id: &str) -> BotToken {
        BotToken {
            id: id.to_string(),
            profile_id: profile_id.to_string(),
            name: "runner".to_string(),
            token_hash: token_hash(&mint_token()),
            scopes: vec![BotScope::PlayRanked],
            created_at: 1_000,
            expires_at: now_ms() + 86_400_000,
            revoked_at: None,
            last_used_at: None,
            last_ip_hash: None,
            standing: BotStanding::Probation.as_str().to_string(),
        }
    }

    fn game(match_id: &str, token_id: &str, recorded_at: i64, vs_person: bool) -> BotConductRow {
        BotConductRow {
            match_id: match_id.to_string(),
            seat: PlayerId::P1,
            token_id: token_id.to_string(),
            refused: 1,
            too_fast: 2,
            expired: 3,
            malformed: 4,
            recorded_at,
            actions_sent: 40,
            turns: 10,
            clock_turns: 2,
            idle_turns: 1,
            ending: Some(GameEnding::Concede),
            ended_turn: Some(7),
            vs_person,
            objected: false,
        }
    }

    fn reading() -> ConductReading {
        ConductReading {
            signal: ConductSignal::ClockTurns,
            value: 45,
            of: Some(100),
            watch: Some(200),
            limit: 400,
            judged: true,
            level: ConductLevel::Breach,
        }
    }

    async fn r7860000_conduct_rows_window_and_objection_read_the_same_in_both_stores(harness: &StoreHarness) {
        let [owner, rival] = active_profiles::<2>(harness).await;
        let [stranger] = active_profiles::<1>(harness).await;
        q!(harness, bot_tokens_insert(&token_row(TOKEN, &owner.id)));
        let now = harness.now();
        let (older, newer, arena, other) = (id(), id(), id(), id());
        for match_id in [&older, &newer, &arena] {
            q!(harness, matches_create(&match_row(match_id, &owner.id, &rival.id, harness, now)));
        }
        q!(harness, matches_create(&match_row(&other, &owner.id, &stranger.id, harness, now)));
        let mut legacy = game(&other, TOKEN, 400, true);
        legacy.ending = None;
        legacy.ended_turn = None;
        q!(
            harness,
            bot_conduct_record(&[
                game(&older, TOKEN, 100, true),
                game(&newer, TOKEN, 200, true),
                game(&arena, TOKEN, 300, false),
                legacy.clone(),
            ])
        );
        let all = q!(harness, bot_conduct_for_token(TOKEN));
        assert_eq!(all.len(), 4, "{}", harness.name);
        assert_eq!(all[1], game(&arena, TOKEN, 300, false), "{}: every column reads back", harness.name);
        assert_eq!(all[0], legacy, "{}: a row before 0119 reads back with no ending", harness.name);

        // The window: after `since`, never a row with no ending, newest first, at most `limit`.
        let window = q!(harness, bot_conduct_window(TOKEN, 100, 10));
        let at: Vec<i64> = window.iter().map(|row| row.recorded_at).collect();
        assert_eq!(at, vec![300, 200], "{}", harness.name);
        assert_eq!(q!(harness, bot_conduct_window(TOKEN, 0, 1)).len(), 1, "{}", harness.name);
        assert_eq!(q!(harness, bot_conduct_window("not-a-uuid", 0, 10)), Vec::new(), "{}", harness.name);
        assert_eq!(q!(harness, bot_conduct_arena_since(TOKEN, 0)), 1, "{}", harness.name);
        assert_eq!(q!(harness, bot_conduct_arena_since(TOKEN, 301)), 0, "{}", harness.name);

        // A block by the rival marks its newest game; the stranger's only game has no ending, so it marks none.
        assert_eq!(
            q!(harness, bot_conduct_object(&owner.id, &rival.id, 0)),
            Some(TOKEN.to_string()),
            "{}",
            harness.name
        );
        assert_eq!(q!(harness, bot_conduct_object(&owner.id, &stranger.id, 0)), None, "{}", harness.name);
        assert_eq!(
            q!(harness, bot_conduct_object(&owner.id, &rival.id, 250)),
            None,
            "{}: too old",
            harness.name
        );
        let objected: Vec<(i64, bool)> = q!(harness, bot_conduct_for_token(TOKEN))
            .iter()
            .map(|row| (row.recorded_at, row.objected))
            .collect();
        assert_eq!(objected, vec![(400, false), (300, false), (200, true), (100, false)], "{}", harness.name);
    }

    async fn r7860012_a_tokens_standing_and_the_moderation_list_read_the_same_in_both_stores(
        harness: &StoreHarness,
    ) {
        let [owner] = active_profiles::<1>(harness).await;
        q!(harness, bot_tokens_insert(&token_row(TOKEN, &owner.id)));
        q!(harness, bot_tokens_insert(&token_row(OTHER_TOKEN, &owner.id)));
        let fresh = must(q!(harness, bot_standing_get(TOKEN)), "the token's standing");
        assert_eq!(
            (fresh.standing, fresh.strikes, fresh.suspended_until, fresh.standing_since, fresh.reasons.len()),
            (BotStanding::Probation, 0, None, 1_000, 0),
            "{}: a minted token's standing began at its mint",
            harness.name
        );
        assert_eq!(q!(harness, bot_standing_get("not-a-uuid")), None, "{}", harness.name);
        assert!(q!(harness, bot_standing_disabled(10)).is_empty(), "{}", harness.name);

        let suspended = BotStandingUpdate {
            standing: BotStanding::Suspended,
            strikes: 2,
            suspended_until: Some(9_000),
            standing_since: 5_000,
            reasons: vec![reading()],
        };
        q!(harness, bot_standing_set(TOKEN, &suspended));
        let read = must(q!(harness, bot_standing_get(TOKEN)), "the token's standing");
        assert_eq!(
            (read.standing, read.strikes, read.suspended_until, read.standing_since, read.reasons),
            (BotStanding::Suspended, 2, Some(9_000), 5_000, vec![reading()]),
            "{}",
            harness.name
        );
        assert_eq!(
            q!(harness, bot_tokens_list(&owner.id))
                .iter()
                .find(|token| token.id == TOKEN)
                .map(|token| token.standing.clone()),
            Some("suspended".to_string()),
            "{}: the token's own standing column",
            harness.name
        );
        for (token, since) in [(TOKEN, 6_000), (OTHER_TOKEN, 7_000)] {
            let disabled = BotStandingUpdate {
                standing: BotStanding::Disabled,
                strikes: 3,
                suspended_until: None,
                standing_since: since,
                reasons: vec![reading()],
            };
            q!(harness, bot_standing_set(token, &disabled));
        }
        let listed: Vec<String> =
            q!(harness, bot_standing_disabled(10)).into_iter().map(|row| row.token_id).collect();
        assert_eq!(
            listed,
            vec![OTHER_TOKEN.to_string(), TOKEN.to_string()],
            "{}: newest first",
            harness.name
        );
        assert_eq!(q!(harness, bot_standing_disabled(1)).len(), 1, "{}", harness.name);
    }

    async fn r7860010_hour_counts_add_up_in_both_stores(harness: &StoreHarness) {
        let row = |refusals, queue_churn| BotHourCountsRow {
            token_id: TOKEN.to_string(),
            hour_start: 3_600_000,
            refusals,
            queue_churn,
        };
        assert_eq!(q!(harness, bot_hour_counts_get(TOKEN, 3_600_000)), row(0, 0), "{}", harness.name);
        q!(harness, bot_hour_counts_add(&row(2, 1)));
        q!(harness, bot_hour_counts_add(&row(3, 0)));
        assert_eq!(q!(harness, bot_hour_counts_get(TOKEN, 3_600_000)), row(5, 1), "{}", harness.name);
        assert_eq!(
            q!(harness, bot_hour_counts_get(TOKEN, 0)).refusals,
            0,
            "{}: another hour is its own row",
            harness.name
        );
        assert!(
            call!(harness, bot_hour_counts_add(&row(-1, 0))).is_err(),
            "{}: no count is negative",
            harness.name
        );
    }

    async fn r7860022_a_lapse_clears_its_hours_counts_alone_in_both_stores(harness: &StoreHarness) {
        let row = |hour_start| BotHourCountsRow {
            token_id: TOKEN.to_string(),
            hour_start,
            refusals: 4,
            queue_churn: 2,
        };
        q!(harness, bot_hour_counts_add(&row(0)));
        q!(harness, bot_hour_counts_add(&row(3_600_000)));
        q!(harness, bot_hour_counts_clear(TOKEN, 3_600_000));
        let cleared = q!(harness, bot_hour_counts_get(TOKEN, 3_600_000));
        assert_eq!((cleared.refusals, cleared.queue_churn), (0, 0), "{}", harness.name);
        assert_eq!(
            q!(harness, bot_hour_counts_get(TOKEN, 0)),
            row(0),
            "{}: another hour stays",
            harness.name
        );
        q!(harness, bot_hour_counts_clear(TOKEN, 3_600_000));
    }

    /// R7865001: the bot step deletes old conduct and hour rows, and a token's rows once its `bot_tokens` row
    /// is gone (`OTHER_TOKEN` has none), and keeps the rest.
    async fn r7865001_the_bot_records_purge_reads_the_same_in_both_stores(harness: &StoreHarness) {
        let [owner, rival] = active_profiles::<2>(harness).await;
        q!(harness, bot_tokens_insert(&token_row(TOKEN, &owner.id)));
        let now = harness.now();
        let (old, fresh, orphan) = (id(), id(), id());
        for match_id in [&old, &fresh, &orphan] {
            q!(harness, matches_create(&match_row(match_id, &owner.id, &rival.id, harness, now)));
        }
        q!(
            harness,
            bot_conduct_record(&[
                game(&old, TOKEN, 100, true),
                game(&fresh, TOKEN, 900, true),
                game(&orphan, OTHER_TOKEN, 900, true),
            ])
        );
        let hour = |token_id: &str, hour_start| BotHourCountsRow {
            token_id: token_id.to_string(),
            hour_start,
            refusals: 4,
            queue_churn: 2,
        };
        for row in [hour(TOKEN, 0), hour(TOKEN, 3_600_000), hour(OTHER_TOKEN, 3_600_000)] {
            q!(harness, bot_hour_counts_add(&row));
        }

        let purged = q!(harness, bot_records_purge(500, 3_600_000));
        assert_eq!(purged, BotRecordsPurged { conduct: 2, hours: 2 }, "{}", harness.name);
        let kept: Vec<String> =
            q!(harness, bot_conduct_for_token(TOKEN)).into_iter().map(|row| row.match_id).collect();
        assert_eq!(kept, vec![fresh], "{}: the fresh row stays", harness.name);
        assert_eq!(q!(harness, bot_conduct_for_token(OTHER_TOKEN)), Vec::new(), "{}", harness.name);
        assert_eq!(
            q!(harness, bot_hour_counts_get(TOKEN, 3_600_000)),
            hour(TOKEN, 3_600_000),
            "{}",
            harness.name
        );
        assert_eq!(
            q!(harness, bot_hour_counts_get(TOKEN, 0)).refusals,
            0,
            "{}: the old hour goes",
            harness.name
        );
        assert_eq!(q!(harness, bot_hour_counts_get(OTHER_TOKEN, 3_600_000)).refusals, 0, "{}", harness.name);
        assert_eq!(
            q!(harness, bot_records_purge(500, 3_600_000)),
            BotRecordsPurged::default(),
            "{}: a second pass finds nothing",
            harness.name
        );
    }

    both_stores!(
        r7860000_conduct_rows_window_and_objection_read_the_same_in_both_stores,
        r7860012_a_tokens_standing_and_the_moderation_list_read_the_same_in_both_stores,
        r7860010_hour_counts_add_up_in_both_stores,
        r7860022_a_lapse_clears_its_hours_counts_alone_in_both_stores,
        r7865001_the_bot_records_purge_reads_the_same_in_both_stores
    );
}

mod r7861000_bot_arena {
    //! SPEC §9.14, The qualifier and The Bot Arena (migration 0120): a qualifier or arena match's row and what
    //! an owner holds and started, the qualifier window, the arena tickets' single-shot claim, the arena
    //! ratings and the leaderboard, through both stores.

    use super::*;
    use jackioh_server::bot_api::arena_store::{
        ArenaMatchRow, ArenaRatingRow, ArenaSeat, ArenaTicketRow, ArenaTicketsPurged,
    };
    use jackioh_server::bot_api::store::{BotConductRow, BotToken};
    use jackioh_server::bot_api::{mint_token, token_hash};
    use jackioh_shared::bot_api::BotScope;
    use jackioh_shared::bot_arena::{ARENA_START, ArenaKind, ArenaTicketStatus};
    use jackioh_shared::bot_conduct::GameEnding;
    use jackioh_shared::deck::FrozenDeck;

    fn token_row(id: &str, profile_id: &str, name: &str, revoked_at: Option<i64>) -> BotToken {
        BotToken {
            id: id.to_string(),
            profile_id: profile_id.to_string(),
            name: name.to_string(),
            token_hash: token_hash(&mint_token()),
            scopes: vec![BotScope::PlayArena],
            created_at: 1_000,
            expires_at: now_ms() + 86_400_000,
            revoked_at,
            last_used_at: None,
            last_ip_hash: None,
            standing: "good".to_string(),
        }
    }

    fn seat(token_id: &str, owner_id: &str) -> ArenaSeat {
        ArenaSeat { token_id: token_id.to_string(), owner_id: owner_id.to_string() }
    }

    fn arena_row(
        match_id: &str,
        kind: ArenaKind,
        seats: (Option<ArenaSeat>, Option<ArenaSeat>),
        at: i64,
    ) -> ArenaMatchRow {
        ArenaMatchRow {
            match_id: match_id.to_string(),
            kind,
            seats,
            house_bot_id: None,
            created_at: at,
            finished_at: None,
        }
    }

    fn won(match_id: &str, token_id: &str, recorded_at: i64) -> BotConductRow {
        BotConductRow {
            match_id: match_id.to_string(),
            seat: PlayerId::P1,
            token_id: token_id.to_string(),
            refused: 0,
            too_fast: 0,
            expired: 0,
            malformed: 0,
            recorded_at,
            actions_sent: 40,
            turns: 10,
            clock_turns: 0,
            idle_turns: 0,
            ending: Some(GameEnding::Win),
            ended_turn: Some(20),
            vs_person: false,
            objected: false,
        }
    }

    fn ticket(harness: &StoreHarness, id: &str, token_id: &str, owner_id: &str, at: i64) -> ArenaTicketRow {
        ArenaTicketRow {
            id: id.to_string(),
            token_id: token_id.to_string(),
            profile_id: owner_id.to_string(),
            rating: 1_000.0,
            deck: FrozenDeck {
                name: "Arena".to_string(),
                cards: deck_of(harness, 0),
                portrait: None,
                slots: None,
            },
            catalog_version: "v-arena".to_string(),
            ip_hash: Some("ip-a".to_string()),
            enqueued_at: at,
            status: ArenaTicketStatus::Open,
            match_id: None,
            closed_at: None,
        }
    }

    async fn r7861003_arena_matches_round_trip_and_count_for_their_owners(harness: &StoreHarness) {
        let [owner, house, rival] = active_profiles::<3>(harness).await;
        let token = id();
        let now = harness.now();
        let (qualifier, arena, plain) = (id(), id(), id());
        let mut row =
            arena_row(&qualifier, ArenaKind::Qualifier, (Some(seat(&token, &owner.id)), None), 5_000);
        row.house_bot_id = Some(house.id.clone());
        // Before its start: the row writes the skeleton the start promotes.
        q!(
            harness,
            bot_arena_matches_insert(&row, &(owner.id.clone(), house.id.clone()), &harness.catalog_version)
        );
        q!(harness, matches_create(&match_row(&qualifier, &owner.id, &house.id, harness, now)));
        let other = arena_row(&arena, ArenaKind::Arena, (None, Some(seat(&id(), &owner.id))), 6_000);
        q!(
            harness,
            bot_arena_matches_insert(&other, &(rival.id.clone(), owner.id.clone()), &harness.catalog_version)
        );
        q!(harness, matches_create(&match_row(&arena, &rival.id, &owner.id, harness, now)));
        q!(harness, matches_create(&match_row(&plain, &owner.id, &rival.id, harness, now)));

        assert_eq!(q!(harness, bot_arena_matches_get(&qualifier)), Some(row.clone()), "{}", harness.name);
        assert_eq!(q!(harness, bot_arena_matches_get(&plain)), None, "{}", harness.name);
        assert_eq!(q!(harness, bot_arena_matches_get("not-a-uuid")), None, "{}", harness.name);
        assert_eq!(q!(harness, bot_arena_held(&owner.id)), 2, "{}", harness.name);
        assert_eq!(q!(harness, bot_arena_held(&rival.id)), 0, "{}: no token of theirs sits", harness.name);
        assert_eq!(q!(harness, bot_arena_started_since(&owner.id, 5_000)), 2, "{}", harness.name);
        assert_eq!(q!(harness, bot_arena_started_since(&owner.id, 5_001)), 1, "{}", harness.name);

        q!(harness, bot_arena_matches_finish(&qualifier, 7_000));
        q!(harness, bot_arena_matches_finish(&qualifier, 8_000));
        let finished = must(q!(harness, bot_arena_matches_get(&qualifier)), "the finished row");
        assert_eq!(finished.finished_at, Some(7_000), "{}: the first finish stands", harness.name);
        assert_eq!(q!(harness, bot_arena_held(&owner.id)), 1, "{}", harness.name);
        assert_eq!(
            q!(harness, bot_arena_started_since(&owner.id, 5_000)),
            2,
            "{}: started stays",
            harness.name
        );

        let again = call!(
            harness,
            bot_arena_matches_insert(&row, &(owner.id.clone(), house.id.clone()), &harness.catalog_version)
        );
        assert!(again.is_err(), "{}: one row per match", harness.name);
        let seatless = arena_row(&id(), ArenaKind::Arena, (None, None), 9_000);
        let refused = call!(
            harness,
            bot_arena_matches_insert(
                &seatless,
                &(owner.id.clone(), rival.id.clone()),
                &harness.catalog_version
            )
        );
        assert!(refused.is_err(), "{}: a token drives a seat", harness.name);

        // The qualifier window: the token's qualifier games after `since` only, newest first.
        q!(harness, bot_conduct_record(&[won(&qualifier, &token, 100), won(&plain, &token, 200)]));
        let window = q!(harness, bot_arena_qualifier_window(&token, 0, 10));
        assert_eq!(window, vec![won(&qualifier, &token, 100)], "{}", harness.name);
        assert!(q!(harness, bot_arena_qualifier_window(&token, 100, 10)).is_empty(), "{}", harness.name);
        assert!(q!(harness, bot_arena_qualifier_window("not-a-uuid", 0, 10)).is_empty(), "{}", harness.name);
    }

    /// #8870 (state 39): Postgres's `on delete cascade` (0120, 0121) on the reaper's delete.
    async fn r1450_a_reaped_match_takes_its_arena_row_its_bound_seats_and_its_reports(
        harness: &StoreHarness,
    ) {
        use jackioh_server::bot_api::people_store::{BotReportRow, PeopleSeatKind, PeopleSeatRow};
        let [owner, rival] = active_profiles::<2>(harness).await;
        let (token, game) = (id(), id());
        q!(harness, bot_tokens_insert(&token_row(&token, &owner.id, "reaped", None)));
        // Reserved, and its start never came. No other case reserves a match this old.
        let reserved_at = 10;
        let row = arena_row(&game, ArenaKind::Arena, (Some(seat(&token, &owner.id)), None), reserved_at);
        q!(
            harness,
            bot_arena_matches_insert(&row, &(owner.id.clone(), rival.id.clone()), &harness.catalog_version)
        );
        q!(
            harness,
            bot_people_seats_insert(&PeopleSeatRow {
                match_id: Some(game.clone()),
                series_id: None,
                profile_id: owner.id.clone(),
                token_id: token.clone(),
                kind: PeopleSeatKind::Casual,
                created_at: reserved_at,
            })
        );
        let report = BotReportRow {
            match_id: game.clone(),
            reporter_id: rival.id.clone(),
            token_id: token.clone(),
            created_at: reserved_at,
        };
        assert!(q!(harness, bot_reports_insert(&report)), "{}", harness.name);

        q!(harness, matches_reap_open(reserved_at + 1));
        assert_eq!(q!(harness, bot_arena_matches_get(&game)), None, "{}", harness.name);
        assert_eq!(q!(harness, bot_arena_held(&owner.id)), 0, "{}: it holds no place", harness.name);
        assert!(q!(harness, bot_people_seats_of_match(&game)).is_empty(), "{}", harness.name);
        // The report is gone when the same one may be made again of a new match row.
        q!(harness, matches_create(&match_row(&game, &owner.id, &rival.id, harness, harness.now())));
        assert!(q!(harness, bot_reports_insert(&report)), "{}", harness.name);
    }

    async fn r7861006_an_open_ticket_counts_as_a_start_for_its_owner(harness: &StoreHarness) {
        let [owner, rival] = active_profiles::<2>(harness).await;
        let (mine, theirs, ticket_id) = (id(), id(), id());
        q!(harness, bot_tokens_insert(&token_row(&mine, &owner.id, "mine", None)));
        q!(harness, bot_tokens_insert(&token_row(&theirs, &rival.id, "theirs", None)));
        let since = harness.now() + 1_000_000;
        assert_eq!(q!(harness, bot_arena_started_since(&owner.id, since)), 0, "{}", harness.name);
        q!(harness, bot_arena_tickets_insert(&ticket(harness, &ticket_id, &mine, &owner.id, 100)));
        assert_eq!(
            q!(harness, bot_arena_started_since(&owner.id, since)),
            1,
            "{}: an open ticket is a start, whatever the day",
            harness.name
        );
        assert_eq!(
            q!(harness, bot_arena_started_since(&rival.id, since)),
            0,
            "{}: not another owner's",
            harness.name
        );
        assert!(q!(harness, bot_arena_tickets_cancel(&ticket_id, 200)), "{}", harness.name);
        assert_eq!(
            q!(harness, bot_arena_started_since(&owner.id, since)),
            0,
            "{}: a closed ticket is no start",
            harness.name
        );
    }

    async fn r7861004_arena_tickets_are_claimed_once_and_one_open_per_token(harness: &StoreHarness) {
        let [a, b] = active_profiles::<2>(harness).await;
        let (a1, a2, b1) = (id(), id(), id());
        q!(harness, bot_tokens_insert(&token_row(&a1, &a.id, "first", None)));
        q!(harness, bot_tokens_insert(&token_row(&a2, &a.id, "second", None)));
        q!(harness, bot_tokens_insert(&token_row(&b1, &b.id, "rival", None)));
        let (ta1, ta2, tb1) = (id(), id(), id());
        q!(harness, bot_arena_tickets_insert(&ticket(harness, &ta1, &a1, &a.id, 100)));
        let second = call!(harness, bot_arena_tickets_insert(&ticket(harness, &id(), &a1, &a.id, 150)));
        assert!(second.is_err(), "{}: one open ticket per token", harness.name);
        q!(harness, bot_arena_tickets_insert(&ticket(harness, &tb1, &b1, &b.id, 200)));
        q!(harness, bot_arena_tickets_insert(&ticket(harness, &ta2, &a2, &a.id, 300)));
        let open: Vec<String> = q!(harness, bot_arena_tickets_open()).into_iter().map(|t| t.id).collect();
        assert_eq!(open, vec![ta1.clone(), tb1.clone(), ta2.clone()], "{}: oldest first", harness.name);
        assert_eq!(q!(harness, bot_arena_held(&a.id)), 2, "{}: open tickets are held", harness.name);
        assert_eq!(
            q!(harness, bot_arena_tickets_latest(&a1)),
            Some(ticket(harness, &ta1, &a1, &a.id, 100)),
            "{}: every column reads back",
            harness.name
        );

        let match_id = id();
        assert!(q!(harness, bot_arena_tickets_cancel(&ta2, 400)), "{}", harness.name);
        assert!(!q!(harness, bot_arena_tickets_cancel(&ta2, 450)), "{}: once", harness.name);
        assert!(
            !q!(harness, bot_arena_tickets_claim(&[ta1.clone(), ta2.clone()], &match_id, 500)),
            "{}: one not open claims neither",
            harness.name
        );
        assert_eq!(
            must(q!(harness, bot_arena_tickets_latest(&a1)), "a1's").status,
            ArenaTicketStatus::Open,
            "{}",
            harness.name
        );
        assert!(
            q!(harness, bot_arena_tickets_claim(&[ta1.clone(), tb1.clone()], &match_id, 500)),
            "{}",
            harness.name
        );
        assert!(
            !q!(harness, bot_arena_tickets_claim(&[ta1.clone(), tb1.clone()], &match_id, 600)),
            "{}",
            harness.name
        );
        let claimed = must(q!(harness, bot_arena_tickets_latest(&b1)), "b1's");
        assert_eq!(
            (claimed.status, claimed.match_id.as_deref(), claimed.closed_at),
            (ArenaTicketStatus::Matched, Some(match_id.as_str()), Some(500)),
            "{}",
            harness.name
        );
        let cancelled = must(q!(harness, bot_arena_tickets_latest(&a2)), "a2's");
        assert_eq!(
            (cancelled.status, cancelled.closed_at),
            (ArenaTicketStatus::Cancelled, Some(400)),
            "{}",
            harness.name
        );
        assert!(q!(harness, bot_arena_tickets_open()).is_empty(), "{}", harness.name);
        assert_eq!(q!(harness, bot_arena_held(&a.id)), 0, "{}", harness.name);
        q!(harness, bot_arena_tickets_insert(&ticket(harness, &id(), &a1, &a.id, 700)));
    }

    async fn r7861009_arena_ratings_and_the_leaderboard(harness: &StoreHarness) {
        let [a, b, banned] = active_profiles::<3>(harness).await;
        let (best, second, revoked, unplayed, outlawed) = (id(), id(), id(), id(), id());
        q!(harness, bot_tokens_insert(&token_row(&best, &a.id, "best", None)));
        q!(harness, bot_tokens_insert(&token_row(&second, &b.id, "second", None)));
        q!(harness, bot_tokens_insert(&token_row(&revoked, &a.id, "gone", Some(5_000))));
        q!(harness, bot_tokens_insert(&token_row(&unplayed, &b.id, "fresh", None)));
        q!(harness, bot_tokens_insert(&token_row(&outlawed, &banned.id, "outlaw", None)));
        let rating = |token: &str, owner: &str, value: f64, games: i32| ArenaRatingRow {
            token_id: token.to_string(),
            profile_id: owner.to_string(),
            glicko: Glicko { rating: value, ..ARENA_START },
            games,
            wins: games,
            losses: 0,
            draws: 0,
            updated_at: 9_000,
        };
        assert_eq!(q!(harness, bot_arena_ratings_get(&best)), None, "{}", harness.name);
        for row in [
            rating(&best, &a.id, 1_400.0, 3),
            rating(&second, &b.id, 1_100.0, 1),
            rating(&revoked, &a.id, 2_000.0, 5),
            rating(&unplayed, &b.id, 1_900.0, 0),
            rating(&outlawed, &banned.id, 2_100.0, 4),
        ] {
            q!(harness, bot_arena_ratings_put(&row));
        }
        q!(harness, bot_arena_ratings_put(&rating(&best, &a.id, 1_500.0, 4)));
        assert_eq!(
            q!(harness, bot_arena_ratings_get(&best)),
            Some(rating(&best, &a.id, 1_500.0, 4)),
            "{}: the later write stands",
            harness.name
        );
        let negative = call!(harness, bot_arena_ratings_put(&rating(&second, &b.id, 1_000.0, -1)));
        assert!(negative.is_err(), "{}: no count is negative", harness.name);
        q!(harness, profiles_set_status(&banned.id, status("banned")));

        let board = q!(harness, bot_arena_leaderboard(now_ms(), 10));
        let shown: Vec<(String, f64)> =
            board.iter().map(|row| (row.token_name.clone(), row.rating.glicko.rating)).collect();
        assert_eq!(
            shown,
            vec![("best".to_string(), 1_500.0), ("second".to_string(), 1_100.0)],
            "{}: live tokens that have played, of accounts not banned, best first",
            harness.name
        );
        assert_eq!(q!(harness, bot_arena_leaderboard(now_ms(), 1)).len(), 1, "{}", harness.name);
    }

    /// R8776000: a ticket closed at `closed_at`, matched or cancelled.
    fn closed(mut row: ArenaTicketRow, status: ArenaTicketStatus, closed_at: i64) -> ArenaTicketRow {
        row.status = status;
        row.match_id = (status == ArenaTicketStatus::Matched).then(id);
        row.closed_at = Some(closed_at);
        row
    }

    async fn r8776000_the_arena_ticket_purge_keeps_each_tokens_newest_and_every_open_ticket(
        harness: &StoreHarness,
    ) {
        use ArenaTicketStatus::{Cancelled, Matched};
        let [owner, rival] = active_profiles::<2>(harness).await;
        let tokens: [String; 5] = std::array::from_fn(|_| id());
        for (n, token) in tokens.iter().enumerate() {
            let profile = if n == 2 { &rival.id } else { &owner.id };
            q!(harness, bot_tokens_insert(&token_row(token, profile, &format!("t{n}"), None)));
        }
        let [spent, queued, alone, tied, waiting] = &tokens;
        let cutoff = 10_000;
        let of = |token: &str, at: i64| ticket(harness, &id(), token, &owner.id, at);

        // Two old closed tickets, one closed at the cutoff, and the newest, closed long ago.
        let matched = closed(of(spent, 100), Matched, 200);
        let cancelled = closed(of(spent, 300), Cancelled, 400);
        let at_cutoff = closed(of(spent, 500), Cancelled, cutoff);
        let newest = closed(of(spent, 600), Matched, 700);
        // An old closed ticket under a newer open one.
        let under_open = closed(of(queued, 100), Cancelled, 200);
        let open = of(queued, 300);
        let only = closed(ticket(harness, &id(), alone, &rival.id, 50), Cancelled, 60);
        // Two enqueued at once: the id decides which is newest.
        let twins = [closed(of(tied, 100), Cancelled, 200), closed(of(tied, 100), Cancelled, 200)];
        let old_open = of(waiting, 10);
        let after_it = closed(of(waiting, 20), Cancelled, 30);

        let all = [
            &matched,
            &cancelled,
            &at_cutoff,
            &newest,
            &under_open,
            &open,
            &only,
            &twins[0],
            &twins[1],
            &after_it,
            &old_open,
        ];
        for row in all {
            q!(harness, bot_arena_tickets_insert(row));
        }

        let mut latest = Vec::new();
        for token in &tokens {
            latest.push(must(q!(harness, bot_arena_tickets_latest(token)), "the newest ticket"));
        }
        let caps =
            (q!(harness, bot_arena_held(&owner.id)), q!(harness, bot_arena_started_since(&owner.id, 0)));

        assert_eq!(
            q!(harness, bot_arena_tickets_purge(cutoff)),
            ArenaTicketsPurged { tickets: 4, addresses: 4 },
            "{}",
            harness.name
        );

        for (token, before) in tokens.iter().zip(&latest) {
            let mut expected = before.clone();
            if before.status != ArenaTicketStatus::Open {
                expected.ip_hash = None;
            }
            assert_eq!(
                q!(harness, bot_arena_tickets_latest(token)),
                Some(expected),
                "{}: the newest stays, a closed one without its hash",
                harness.name
            );
        }
        assert_eq!(
            (q!(harness, bot_arena_held(&owner.id)), q!(harness, bot_arena_started_since(&owner.id, 0)),),
            caps,
            "{}: the caps read the same",
            harness.name
        );
        let open_now = q!(harness, bot_arena_tickets_open());
        assert_eq!(open_now, vec![old_open.clone(), open.clone()], "{}: open ones untouched", harness.name);

        // Which rows are left: a gone ticket's id inserts again, a kept one's clashes.
        for row in [&matched, &cancelled, &under_open] {
            assert!(
                call!(harness, bot_arena_tickets_insert(row)).is_ok(),
                "{}: {} was deleted",
                harness.name,
                row.id
            );
        }
        let newer_twin = latest[3].id.clone();
        for twin in &twins {
            assert_eq!(
                call!(harness, bot_arena_tickets_insert(twin)).is_ok(),
                twin.id != newer_twin,
                "{}: only the older of the tied pair was deleted",
                harness.name
            );
        }
        for row in [&at_cutoff, &newest, &only, &after_it] {
            assert!(
                call!(harness, bot_arena_tickets_insert(row)).is_err(),
                "{}: {} stays",
                harness.name,
                row.id
            );
        }
        assert_eq!(
            q!(harness, bot_arena_tickets_purge(cutoff)),
            ArenaTicketsPurged { tickets: 4, addresses: 0 },
            "{}: the ticket at the cutoff keeps its hash",
            harness.name
        );
        assert_eq!(
            q!(harness, bot_arena_tickets_purge(cutoff)),
            ArenaTicketsPurged::default(),
            "{}: a second pass takes nothing",
            harness.name
        );
        assert_eq!(
            q!(harness, bot_arena_tickets_purge(cutoff + 1)),
            ArenaTicketsPurged { tickets: 1, addresses: 0 },
            "{}: past the cutoff the ticket closed at it goes",
            harness.name
        );
    }

    /// R8923000: 0012's `matches_seats_filled_unless_over_check` on an arena match, and the fake's refusal
    /// of it: neither seat's profile is deleted while the match is live; once it is over, each is.
    async fn r8923000_a_profile_seated_in_a_running_arena_match_is_not_deleted(harness: &StoreHarness) {
        let [a, b] = active_profiles::<2>(harness).await;
        let now = harness.now();
        let game = id();
        let row =
            arena_row(&game, ArenaKind::Arena, (Some(seat(&id(), &a.id)), Some(seat(&id(), &b.id))), now);
        q!(harness, bot_arena_matches_insert(&row, &(a.id.clone(), b.id.clone()), &harness.catalog_version));
        q!(harness, matches_create(&match_row(&game, &a.id, &b.id, harness, now)));
        let before = must(q!(harness, matches_get(&game)), "the live match");

        for seated in [&a, &b] {
            assert!(
                call!(harness, profiles_remove(&seated.id)).is_err(),
                "{}: a seat of a running arena match",
                harness.name
            );
            assert!(q!(harness, profiles_get_by_id(&seated.id)).is_some(), "{}", harness.name);
        }
        assert_eq!(q!(harness, matches_get(&game)), Some(before), "{}", harness.name);
        assert_eq!(q!(harness, bot_arena_matches_get(&game)), Some(row), "{}", harness.name);

        q!(harness, matches_finish(&game, now));
        for seated in [&a, &b] {
            assert!(q!(harness, profiles_remove(&seated.id)), "{}: the match is over", harness.name);
            assert_eq!(q!(harness, profiles_get_by_id(&seated.id)), None, "{}", harness.name);
        }
    }

    /// R8923000: a token's account is playing only while a match it sits in is live: not for an open
    /// ticket, an unstarted skeleton or an opponent with no token, and no longer once the match is over,
    /// whether or not its arena row was stamped.
    async fn r8923000_bot_arena_playing_counts_live_matches_only(harness: &StoreHarness) {
        let [owner, house, rival] = active_profiles::<3>(harness).await;
        let (token, theirs, ticket_id) = (id(), id(), id());
        let now = harness.now();
        q!(harness, bot_tokens_insert(&token_row(&token, &owner.id, "mine", None)));
        q!(harness, bot_arena_tickets_insert(&ticket(harness, &ticket_id, &token, &owner.id, 100)));
        assert!(!q!(harness, bot_arena_playing(&owner.id)), "{}: an open ticket", harness.name);

        let (qualifier, arena) = (id(), id());
        let mut row = arena_row(&qualifier, ArenaKind::Qualifier, (Some(seat(&token, &owner.id)), None), now);
        row.house_bot_id = Some(house.id.clone());
        q!(
            harness,
            bot_arena_matches_insert(&row, &(owner.id.clone(), house.id.clone()), &harness.catalog_version)
        );
        assert!(!q!(harness, bot_arena_playing(&owner.id)), "{}: not started", harness.name);
        q!(harness, matches_create(&match_row(&qualifier, &owner.id, &house.id, harness, now)));
        assert!(q!(harness, bot_arena_playing(&owner.id)), "{}: the first seat", harness.name);
        assert!(!q!(harness, bot_arena_playing(&house.id)), "{}: no token of its own", harness.name);
        assert!(!q!(harness, bot_arena_playing("not-a-uuid")), "{}", harness.name);
        q!(harness, matches_finish(&qualifier, now));
        assert!(!q!(harness, bot_arena_playing(&owner.id)), "{}: the match is over", harness.name);
        assert_eq!(
            must(q!(harness, bot_arena_matches_get(&qualifier)), "the arena row").finished_at,
            None,
            "{}: never stamped",
            harness.name
        );

        let second = arena_row(&arena, ArenaKind::Arena, (None, Some(seat(&theirs, &rival.id))), now);
        q!(
            harness,
            bot_arena_matches_insert(
                &second,
                &(owner.id.clone(), rival.id.clone()),
                &harness.catalog_version
            )
        );
        q!(harness, matches_create(&match_row(&arena, &owner.id, &rival.id, harness, now)));
        assert!(q!(harness, bot_arena_playing(&rival.id)), "{}: the second seat", harness.name);
        assert!(!q!(harness, bot_arena_playing(&owner.id)), "{}: that seat names no token", harness.name);
    }

    both_stores!(
        r8776000_the_arena_ticket_purge_keeps_each_tokens_newest_and_every_open_ticket,
        r7861003_arena_matches_round_trip_and_count_for_their_owners,
        r1450_a_reaped_match_takes_its_arena_row_its_bound_seats_and_its_reports,
        r7861006_an_open_ticket_counts_as_a_start_for_its_owner,
        r7861004_arena_tickets_are_claimed_once_and_one_open_per_token,
        r7861009_arena_ratings_and_the_leaderboard,
        r8923000_a_profile_seated_in_a_running_arena_match_is_not_deleted,
        r8923000_bot_arena_playing_counts_live_matches_only,
    );
}

mod r7862000_bot_people {
    //! SPEC §9.14, Meeting people and Ranked (migration 0121): a ticket's terms, a seat's binding, a token's own
    //! ladder rows and standings, Report bot's one row and its objection, and a challenge's token, through both
    //! stores.

    use super::*;
    use jackioh_server::bot_api::people_store::{
        BotChallengeRow, BotReportRow, PeopleRankRow, PeopleRatingRow, PeopleSeatKind, PeopleSeatRow,
        QueueTerms,
    };
    use jackioh_server::bot_api::store::{BotConductRow, BotToken};
    use jackioh_server::bot_api::{mint_token, token_hash};
    use jackioh_server::db::store::ChallengeRow;
    use jackioh_server::ranked::glicko2::START_GLICKO;
    use jackioh_shared::bot_api::BotScope;
    use jackioh_shared::bot_conduct::GameEnding;

    fn token_row(id: &str, profile_id: &str, name: &str, revoked_at: Option<i64>) -> BotToken {
        BotToken {
            id: id.to_string(),
            profile_id: profile_id.to_string(),
            name: name.to_string(),
            token_hash: token_hash(&mint_token()),
            scopes: vec![BotScope::PlayRanked, BotScope::PlayCasual],
            created_at: 1_000,
            expires_at: now_ms() + 86_400_000,
            revoked_at,
            last_used_at: None,
            last_ip_hash: None,
            standing: "good".to_string(),
        }
    }

    fn played(match_id: &str, token_id: &str, vs_person: bool) -> BotConductRow {
        BotConductRow {
            match_id: match_id.to_string(),
            seat: PlayerId::P1,
            token_id: token_id.to_string(),
            refused: 0,
            too_fast: 0,
            expired: 0,
            malformed: 0,
            recorded_at: 100,
            actions_sent: 40,
            turns: 10,
            clock_turns: 0,
            idle_turns: 0,
            ending: Some(GameEnding::Loss),
            ended_turn: Some(20),
            vs_person,
            objected: false,
        }
    }

    async fn r7862009_seat_bindings_and_ticket_terms_round_trip(harness: &StoreHarness) {
        let [owner, rival] = active_profiles::<2>(harness).await;
        let (token, game) = (id(), id());
        let now = harness.now();
        q!(harness, bot_tokens_insert(&token_row(&token, &owner.id, "runner", None)));
        q!(harness, matches_create(&match_row(&game, &owner.id, &rival.id, harness, now)));
        let bound = PeopleSeatRow {
            match_id: Some(game.clone()),
            series_id: None,
            profile_id: owner.id.clone(),
            token_id: token.clone(),
            kind: PeopleSeatKind::Ranked,
            created_at: 5_000,
        };
        q!(harness, bot_people_seats_insert(&bound));
        assert_eq!(q!(harness, bot_people_seats_of_match(&game)), vec![bound.clone()], "{}", harness.name);
        assert!(q!(harness, bot_people_seats_of_match(&id())).is_empty(), "{}", harness.name);
        assert!(q!(harness, bot_people_seats_of_match("not-a-uuid")).is_empty(), "{}", harness.name);
        let again =
            call!(harness, bot_people_seats_insert(&PeopleSeatRow { created_at: 6_000, ..bound.clone() }));
        assert!(again.is_err(), "{}: one binding per seat", harness.name);

        // A ticket's terms: none for a person's ranked one, a row for a token's or the unranked queue's.
        assert_eq!(q!(harness, queue_terms_latest_for_token(&token)), None, "{}", harness.name);
        let (first, second) = (id(), id());
        for (ticket_id, at) in [(&first, 1_000), (&second, 2_000)] {
            let ticket: Ticket = from(json!({
                "id": ticket_id,
                "profileId": owner.id,
                "rating": 1000,
                "mode": "random",
                "deck": [],
                "portrait": null,
                "trio": null,
                "catalogVersion": harness.catalog_version,
                "enqueuedAt": at,
                "status": "open",
                "matchId": null,
            }));
            q!(harness, tickets_insert(&ticket));
            let terms = QueueTerms {
                ticket_id: ticket_id.clone(),
                ranked: false,
                token_id: Some(token.clone()),
                ip_hash: Some("ip-a".to_string()),
            };
            q!(harness, queue_terms_insert(&terms));
            q!(harness, tickets_cancel(ticket_id, at + 1));
        }
        let held = q!(harness, queue_terms_of(&[first.clone(), id()]));
        assert_eq!(held.len(), 1, "{}", harness.name);
        assert_eq!((held[0].ranked, held[0].ip_hash.as_deref()), (false, Some("ip-a")), "{}", harness.name);
        let latest = must(q!(harness, queue_terms_latest_for_token(&token)), "the newest terms");
        assert_eq!(latest.ticket_id, second, "{}: the newest ticket's", harness.name);
    }

    async fn r8776000_closed_queue_tickets_forget_their_address_and_keep_their_terms(harness: &StoreHarness) {
        let people = active_profiles::<7>(harness).await;
        let token = id();
        q!(harness, bot_tokens_insert(&token_row(&token, &people[0].id, "runner", None)));
        let cutoff = harness.now();
        let old = cutoff - 9_000;
        let tickets: Vec<Ticket> = people
            .iter()
            .enumerate()
            .map(|(n, person)| {
                from(json!({
                    "id": id(),
                    "profileId": person.id,
                    "rating": 1000,
                    "mode": "random",
                    "deck": [],
                    "portrait": null,
                    "trio": null,
                    "catalogVersion": harness.catalog_version,
                    // The last two enqueued at the cutoff.
                    "enqueuedAt": if n >= 5 { cutoff } else { old },
                    "status": "open",
                    "matchId": null,
                }))
            })
            .collect();
        let terms: Vec<QueueTerms> = tickets
            .iter()
            .enumerate()
            .map(|(n, ticket)| QueueTerms {
                ticket_id: ticket.id.clone(),
                ranked: n % 2 == 0,
                token_id: (n % 2 == 1).then(|| token.clone()),
                // One with no address: nothing to clear.
                ip_hash: (n != 3).then(|| "ip-a".to_string()),
            })
            .collect();
        for (ticket, row) in tickets.iter().zip(&terms) {
            q!(harness, tickets_insert(ticket));
            q!(harness, queue_terms_insert(row));
        }
        // 0 and 1 claimed, 2 and 3 cancelled, 4 still waiting, 5 and 6 claimed at the cutoff.
        for (first, second) in [(0, 1), (5, 6)] {
            let match_id = id();
            let claimed =
                q!(harness, tickets_claim_pair(&tickets[first].id, &tickets[second].id, &match_id, cutoff));
            assert!(claimed, "{}", harness.name);
            q!(
                harness,
                matches_create(&match_row(&match_id, &people[first].id, &people[second].id, harness, cutoff))
            );
        }
        for n in [2, 3] {
            q!(harness, tickets_cancel(&tickets[n].id, cutoff));
        }

        assert_eq!(q!(harness, queue_terms_forget_addresses(cutoff)), 3, "{}", harness.name);
        let ids: Vec<String> = tickets.iter().map(|ticket| ticket.id.clone()).collect();
        let mut held = q!(harness, queue_terms_of(&ids));
        let mut expected = terms.clone();
        for row in &mut expected[..4] {
            row.ip_hash = None;
        }
        held.sort_by(|a, b| a.ticket_id.cmp(&b.ticket_id));
        expected.sort_by(|a, b| a.ticket_id.cmp(&b.ticket_id));
        assert_eq!(held, expected, "{}: only the hash of an old closed ticket goes", harness.name);
        assert_eq!(q!(harness, queue_terms_forget_addresses(cutoff)), 0, "{}", harness.name);
    }

    async fn r7862004_a_tokens_ladder_rows_and_standings(harness: &StoreHarness) {
        let [owner, other] = active_profiles::<2>(harness).await;
        let (live, revoked) = (id(), id());
        q!(harness, bot_tokens_insert(&token_row(&live, &owner.id, "live", None)));
        q!(harness, bot_tokens_insert(&token_row(&revoked, &other.id, "gone", Some(5_000))));
        let rating = |token: &str, owner: &str, value: f64, games: i32| PeopleRatingRow {
            token_id: token.to_string(),
            ladder: Ladder::Random,
            profile_id: owner.to_string(),
            glicko: Glicko { rating: value, ..START_GLICKO },
            games,
            updated_at: 9_000,
        };
        assert_eq!(q!(harness, bot_people_rating_get(&live, Ladder::Random)), None, "{}", harness.name);
        q!(harness, bot_people_rating_put(&rating(&live, &owner.id, 1_100.0, 1)));
        q!(harness, bot_people_rating_put(&rating(&live, &owner.id, 1_200.0, 2)));
        q!(harness, bot_people_rating_put(&rating(&revoked, &other.id, 1_300.0, 1)));
        assert_eq!(
            q!(harness, bot_people_rating_get(&live, Ladder::Random)),
            Some(rating(&live, &owner.id, 1_200.0, 2)),
            "{}: the later write stands",
            harness.name
        );
        assert_eq!(q!(harness, bot_people_rating_get(&live, Ladder::Constructed)), None, "{}", harness.name);
        assert_eq!(q!(harness, bot_people_ratings_of_ladder(Ladder::Random)).len(), 2, "{}", harness.name);

        let season = "s-7862";
        let rank = |token: &str, owner: &str| {
            let mut rank = fresh_rank(season, token, 0);
            rank.format = Ladder::Random;
            PeopleRankRow { rank, profile_id: owner.to_string() }
        };
        q!(harness, bot_people_rank_put(&rank(&live, &owner.id)));
        q!(harness, bot_people_rank_put(&rank(&revoked, &other.id)));
        assert_eq!(
            q!(harness, bot_people_rank_get(season, Ladder::Random, &live)),
            Some(rank(&live, &owner.id)),
            "{}",
            harness.name
        );
        assert_eq!(
            q!(harness, bot_people_rank_get(season, Ladder::Constructed, &live)),
            None,
            "{}",
            harness.name
        );
        let standings = q!(harness, bot_people_standings(season, Ladder::Random, now_ms(), None));
        let shown: Vec<(String, String, Option<f64>)> = standings
            .iter()
            .map(|row| (row.row.rank.profile_id.clone(), row.token_name.clone(), row.rating))
            .collect();
        assert_eq!(
            shown,
            vec![(live.clone(), "live".to_string(), Some(1_200.0))],
            "{}: a live token's row, its name and rating",
            harness.name
        );

        // R8983000: with a minimum position, a row below it or still placing is left out, one at it kept.
        let floor = 30;
        let listed_at = |ladder: Option<i32>| {
            let mut row = rank(&live, &owner.id);
            row.rank.ladder = ladder;
            row
        };
        for (held, kept) in [(None, false), (Some(floor - 1), false), (Some(floor), true)] {
            q!(harness, bot_people_rank_put(&listed_at(held)));
            let above = q!(harness, bot_people_standings(season, Ladder::Random, now_ms(), Some(floor)));
            assert_eq!(above.len(), usize::from(kept), "{}: at {held:?}", harness.name);
            let all = q!(harness, bot_people_standings(season, Ladder::Random, now_ms(), None));
            assert_eq!(all.len(), 1, "{}: with no minimum, {held:?}", harness.name);
        }
    }

    /// R608, R9579000: a noted peak keeps the better of the two and leaves the row's other fields as they
    /// were; the token's own row, written from an older read, keeps it too.
    async fn r7862004_a_tokens_noted_peak_keeps_the_best_and_nothing_else_moves(harness: &StoreHarness) {
        let [owner] = active_profiles::<1>(harness).await;
        let token = id();
        q!(harness, bot_tokens_insert(&token_row(&token, &owner.id, "runner", None)));
        let season = "s-9579";
        let row = PeopleRankRow {
            rank: SeasonRank { games: 7, wins: 7, ladder: Some(100), ..fresh_rank(season, &token, 5) },
            profile_id: owner.id.clone(),
        };
        let ladder = Ladder::Constructed;
        q!(harness, bot_people_note_peak_jlorious(season, ladder, &token, 9));
        assert_eq!(q!(harness, bot_people_rank_get(season, ladder, &token)), None, "{}", harness.name);
        q!(harness, bot_people_rank_put(&row));
        assert_eq!(
            q!(harness, bot_people_rank_get(season, ladder, &token)),
            Some(row.clone()),
            "{}: no peak on either side stays none",
            harness.name
        );
        let with_peak = |peak: i32| PeopleRankRow {
            rank: SeasonRank { peak_jlorious: Some(peak), ..row.rank.clone() },
            ..row.clone()
        };
        for (noted, kept) in [(9, 9), (4, 4), (30, 4)] {
            q!(harness, bot_people_note_peak_jlorious(season, ladder, &token, noted));
            let held = q!(harness, bot_people_rank_get(season, ladder, &token));
            assert_eq!(held, Some(with_peak(kept)), "{}: {noted} noted", harness.name);
        }
        for (written, kept) in [(row.clone(), 4), (with_peak(12), 4), (with_peak(2), 2)] {
            q!(harness, bot_people_rank_put(&written));
            let held = q!(harness, bot_people_rank_get(season, ladder, &token));
            assert_eq!(held, Some(with_peak(kept)), "{}", harness.name);
        }
    }

    async fn r7862007_one_report_per_match_and_reporter_and_its_objection(harness: &StoreHarness) {
        let [owner, reporter] = active_profiles::<2>(harness).await;
        let (token, game, other_game) = (id(), id(), id());
        let now = harness.now();
        q!(harness, bot_tokens_insert(&token_row(&token, &owner.id, "runner", None)));
        q!(harness, matches_create(&match_row(&game, &owner.id, &reporter.id, harness, now)));
        q!(harness, matches_create(&match_row(&other_game, &owner.id, &reporter.id, harness, now)));
        let report = BotReportRow {
            match_id: game.clone(),
            reporter_id: reporter.id.clone(),
            token_id: token.clone(),
            created_at: 5_000,
        };
        assert!(q!(harness, bot_reports_insert(&report)), "{}", harness.name);
        assert!(!q!(harness, bot_reports_insert(&report)), "{}: once per match and reporter", harness.name);

        q!(harness, bot_conduct_record(&[played(&game, &token, true), played(&other_game, &token, false)]));
        assert!(q!(harness, bot_conduct_object_match(&token, &game)), "{}", harness.name);
        assert!(
            !q!(harness, bot_conduct_object_match(&token, &other_game)),
            "{}: a game against no person is never objected",
            harness.name
        );
        assert!(!q!(harness, bot_conduct_object_match(&token, &id())), "{}", harness.name);
    }

    async fn r7862008_a_challenges_token(harness: &StoreHarness) {
        let [owner, friend] = active_profiles::<2>(harness).await;
        let token = id();
        let now = harness.now();
        q!(harness, bot_tokens_insert(&token_row(&token, &owner.id, "runner", None)));
        let challenge: ChallengeRow = from(json!({
            "id": id(),
            "fromProfile": owner.id,
            "toProfile": friend.id,
            "roomCode": "BOT786",
            "mode": "random",
            "createdAt": now,
            "expiresAt": now + 60_000,
            "state": "open",
        }));
        assert!(q!(harness, challenges_create(&challenge, now)), "{}", harness.name);
        let row =
            BotChallengeRow { challenge_id: challenge.id.clone(), token_id: token.clone(), created_at: now };
        q!(harness, bot_challenges_insert(&row));
        assert_eq!(
            q!(harness, bot_challenges_of(&[challenge.id.clone(), id()])),
            vec![row],
            "{}",
            harness.name
        );
        assert!(q!(harness, bot_challenges_of(&["not-a-uuid".to_string()])).is_empty(), "{}", harness.name);
        assert!(q!(harness, bot_challenges_of(&[])).is_empty(), "{}", harness.name);
    }

    async fn r8982000_me_reads_names_the_bot_of_the_current_game(harness: &StoreHarness) {
        let [owner, rival, other] = active_profiles::<3>(harness).await;
        let name = harness.name;
        let now = harness.now();
        let (token, idle) = (id(), id());
        q!(harness, bot_tokens_insert(&token_row(&token, &owner.id, "runner", Some(now))));
        q!(harness, bot_tokens_insert(&token_row(&idle, &owner.id, "idle", None)));
        let bind = |match_id: Option<&str>, series_id: Option<&str>| PeopleSeatRow {
            match_id: match_id.map(str::to_string),
            series_id: series_id.map(str::to_string),
            profile_id: owner.id.clone(),
            token_id: token.clone(),
            kind: PeopleSeatKind::Ranked,
            created_at: now,
        };

        // A bound match, for its owner alone; then one of the owner's own, the old binding still there.
        let (botted, own) = (id(), id());
        for game in [&botted, &own] {
            q!(harness, matches_create(&match_row(game, &owner.id, &rival.id, harness, now)));
        }
        q!(harness, bot_people_seats_insert(&bind(Some(&botted), None)));
        assert_eq!(q!(harness, me_reads(&owner.id)).bot, None, "{name}: not in the match yet");
        for profile in [&owner, &rival] {
            assert!(q!(harness, profiles_set_in_match(&profile.id, Some(&botted))), "{name}");
        }
        let read = q!(harness, me_reads(&owner.id));
        assert_eq!((read.match_id.as_ref(), read.bot.as_deref()), (Some(&botted), Some("runner")), "{name}");
        let read = q!(harness, me_reads(&rival.id));
        assert_eq!((read.match_id.as_ref(), read.bot), (Some(&botted), None), "{name}: the other seat");
        q!(harness, profiles_clear_in_match(&owner.id, &botted));
        assert!(q!(harness, profiles_set_in_match(&owner.id, Some(&own))), "{name}");
        let read = q!(harness, me_reads(&owner.id));
        assert_eq!((read.match_id.as_ref(), read.bot), (Some(&own), None), "{name}: a finished game's");
        q!(harness, profiles_clear_in_match(&owner.id, &own));

        // A bound series, between games.
        let series = super::series::series_row(harness, &other.id, &owner.id, json!({}));
        q!(harness, series_create(&series));
        assert_eq!(q!(harness, me_reads(&owner.id)).bot, None, "{name}: the owner's own series");
        q!(harness, bot_people_seats_insert(&bind(None, Some(&series.id))));
        let read = q!(harness, me_reads(&owner.id));
        assert_eq!(read.series.map(|row| row.id), Some(series.id.clone()), "{name}");
        assert_eq!((read.match_id, read.bot.as_deref()), (None, Some("runner")), "{name}");
        assert_eq!(q!(harness, me_reads(&other.id)).bot, None, "{name}: the series' other side");

        // An open ticket counts unless a token queued it: no terms, terms with no token, a token's.
        for (terms, queued) in [(None, true), (Some(None), true), (Some(Some(token.clone())), false)] {
            let ticket: Ticket = from(json!({
                "id": id(),
                "profileId": owner.id,
                "rating": 1000,
                "mode": "random",
                "deck": [],
                "portrait": null,
                "trio": null,
                "catalogVersion": harness.catalog_version,
                "enqueuedAt": now,
                "status": "open",
                "matchId": null,
            }));
            q!(harness, tickets_insert(&ticket));
            if let Some(token_id) = terms.clone() {
                let row = QueueTerms { ticket_id: ticket.id.clone(), ranked: false, token_id, ip_hash: None };
                q!(harness, queue_terms_insert(&row));
            }
            assert_eq!(q!(harness, me_reads(&owner.id)).queued, queued, "{name}: {terms:?}");
            q!(harness, tickets_cancel(&ticket.id, now + 1));
            assert!(!q!(harness, me_reads(&owner.id)).queued, "{name}: canceled");
        }
    }

    both_stores!(
        r8982000_me_reads_names_the_bot_of_the_current_game,
        r7862009_seat_bindings_and_ticket_terms_round_trip,
        r8776000_closed_queue_tickets_forget_their_address_and_keep_their_terms,
        r7862004_a_tokens_ladder_rows_and_standings,
        r7862004_a_tokens_noted_peak_keeps_the_best_and_nothing_else_moves,
        r7862007_one_report_per_match_and_reporter_and_its_objection,
        r7862008_a_challenges_token,
    );
}

mod r8356000_puzzles {
    //! SPEC §17.8-§17.13 (migrations 0124 to 0129): the puzzles, their attempts and each player's row, through
    //! both stores: the pick, the buckets, one rated and one counted attempt, the cascade with a profile, and
    //! the Daily puzzle's slot and its account's day.

    use super::*;
    use jackioh_run::puzzle::{Goal, Puzzle, PuzzleSolution, Tier};
    use jackioh_server::puzzles::battles::{Battle, BattleChallenge, BattleKind, Ghost, Rival, Winner};
    use jackioh_server::puzzles::boards::{Board, BoardCursor, BoardKey, BoardTab, Standing};
    use jackioh_server::puzzles::rush::{RushCandidate, RushKind, RushRun, choose};
    use jackioh_server::puzzles::{
        AttemptMode, AttemptRow, PickQuery, Prior, PuzzleKind, PuzzleProfile, PuzzleRow, RushBests,
        TierCounts,
    };
    use jackioh_shared::puzzle::ghost::GhostAnswer;

    fn puzzle(id: &str, tier: Tier, rating: f64) -> PuzzleRow {
        let puzzle = Puzzle {
            id: id.to_string(),
            catalog_version: "v-test".to_string(),
            generator_version: 1,
            policy_version: jackioh_engine::puzzle::PuzzlePolicy::V1,
            tier,
            goal: Goal::ReachHealth { n: 7 },
            position: from(json!({ "seed": "r8356000", "turn": 9, "active": "p1", "p2": { "health": 4 } })),
            rating: rating.round() as i32,
            solution: Some(PuzzleSolution { log: Vec::new(), final_hash: "hash".to_string() }),
        };
        let mut row = PuzzleRow::generated(puzzle, "seed", 10);
        row.glicko.rating = rating;
        row
    }

    fn attempt(profile_id: &str, puzzle_id: &str, rated: bool, counted: bool) -> AttemptRow {
        AttemptRow {
            id: id(),
            profile_id: profile_id.to_string(),
            puzzle_id: puzzle_id.to_string(),
            mode: AttemptMode::Infinite,
            rated,
            solved: counted,
            counted,
            solution_seen: false,
            log: Vec::new(),
            client_ms: 5_000,
            at: 20,
            rush_run: None,
        }
    }

    fn pick(profile: Option<&str>, offset: Option<i64>) -> PickQuery {
        PickQuery {
            tier: Tier::Easy,
            profile: profile.map(str::to_string),
            target: 1000.0,
            low: 400.0,
            high: 1000.0,
            spread: 150.0,
            offset,
        }
    }

    fn picked(found: Option<(PuzzleRow, i64)>) -> Option<String> {
        found.map(|(row, _)| row.puzzle.id)
    }

    fn counted(found: Option<(PuzzleRow, i64)>) -> Option<i64> {
        found.map(|(_, left)| left)
    }

    async fn r9411000_pick_counts_what_the_account_has_left(harness: &StoreHarness) {
        let [p1, p2] = active_profiles::<2>(harness).await;
        for row in [
            puzzle("c-990", Tier::Easy, 990.0),
            puzzle("c-950", Tier::Easy, 950.0),
            puzzle("c-900", Tier::Easy, 900.0),
            puzzle("c-retired", Tier::Easy, 960.0),
            puzzle("c-far", Tier::Easy, 500.0),
            puzzle("c-medium", Tier::Medium, 990.0),
        ] {
            assert!(q!(harness, puzzles_insert(&row)), "{}", harness.name);
        }
        q!(harness, puzzles_retire("c-retired", 30, "rules_changed"));
        q!(harness, puzzle_profiles_lock(&PuzzleProfile::start(&p1.id, 10)));
        q!(harness, puzzle_attempts_insert(&attempt(&p1.id, "c-950", true, false)));
        let name = &harness.name;
        assert_eq!(counted(q!(harness, puzzles_pick(&pick(Some(&p1.id), None)))), Some(2), "{name}");
        assert_eq!(counted(q!(harness, puzzles_pick(&pick(Some(&p2.id), None)))), Some(3), "{name}");
        assert_eq!(counted(q!(harness, puzzles_pick(&pick(None, Some(2))))), Some(3), "{name}");
        assert_eq!(counted(q!(harness, puzzles_pick(&pick(None, Some(3))))), None, "{name}");
        for id in ["c-990", "c-900"] {
            q!(harness, puzzle_attempts_insert(&attempt(&p1.id, id, true, false)));
        }
        assert_eq!(counted(q!(harness, puzzles_pick(&pick(Some(&p1.id), None)))), None, "{name}");
    }

    async fn r8356000_pick_skips_attempted_and_retired(harness: &StoreHarness) {
        let [p1, p2] = active_profiles::<2>(harness).await;
        for row in [
            puzzle("p-990", Tier::Easy, 990.0),
            puzzle("p-950", Tier::Easy, 950.0),
            puzzle("p-900", Tier::Easy, 900.0),
            puzzle("p-800", Tier::Easy, 800.0),
            puzzle("p-medium", Tier::Medium, 1000.0),
        ] {
            assert!(q!(harness, puzzles_insert(&row)), "{}", harness.name);
        }
        let again = puzzle("p-990", Tier::Easy, 400.0);
        assert!(!q!(harness, puzzles_insert(&again)), "{}: an id is taken once", harness.name);
        let kept = q!(harness, puzzles_get("p-990")).expect("stored");
        assert_eq!(kept, puzzle("p-990", Tier::Easy, 990.0), "{}: a row round-trips", harness.name);
        assert_eq!(q!(harness, puzzles_get("p-none")), None, "{}", harness.name);

        assert_eq!(picked(q!(harness, puzzles_pick(&pick(None, None)))), Some("p-990".to_string()));
        assert_eq!(q!(harness, puzzles_pick_count(&pick(None, None))), 3, "{}", harness.name);
        q!(harness, puzzles_retire("p-990", 30, "rules_changed"));
        q!(harness, puzzles_retire("p-990", 40, "earlier_patch"));
        let retired = q!(harness, puzzles_get("p-990")).expect("stored");
        assert_eq!(
            (retired.retired_at, retired.retired_reason.as_deref()),
            (Some(30), Some("rules_changed"))
        );
        assert_eq!(picked(q!(harness, puzzles_pick(&pick(Some(&p1.id), None)))), Some("p-950".to_string()));
        q!(harness, puzzle_profiles_lock(&PuzzleProfile::start(&p1.id, 10)));
        q!(harness, puzzle_attempts_insert(&attempt(&p1.id, "p-950", true, false)));
        assert_eq!(picked(q!(harness, puzzles_pick(&pick(Some(&p1.id), None)))), Some("p-900".to_string()));
        assert_eq!(picked(q!(harness, puzzles_pick(&pick(Some(&p2.id), None)))), Some("p-950".to_string()));
        assert_eq!(q!(harness, puzzles_pick_count(&pick(Some(&p1.id), None))), 1, "{}", harness.name);
        assert_eq!(picked(q!(harness, puzzles_pick(&pick(None, Some(1))))), Some("p-950".to_string()));
        assert_eq!(picked(q!(harness, puzzles_pick(&pick(None, Some(2))))), None, "{}", harness.name);

        q!(harness, puzzles_set_hash("p-950", "rehashed"));
        let rehashed = q!(harness, puzzles_get("p-950")).and_then(|row| row.puzzle.solution);
        assert_eq!(rehashed.map(|solution| solution.final_hash), Some("rehashed".to_string()));

        let mut daily = puzzle("p-daily", Tier::Medium, 1200.0);
        daily.kind = PuzzleKind::Daily;
        daily.day = Some("2026-12-20".to_string());
        daily.daily_tier = Some(Tier::Medium);
        assert!(q!(harness, puzzles_insert(&daily)));
        assert_eq!(q!(harness, puzzles_get("p-daily")), Some(daily.clone()), "{}", harness.name);
        daily.puzzle.id = "p-daily-2".to_string();
        assert!(!q!(harness, puzzles_insert(&daily)), "{}: one per day and tier", harness.name);
    }

    fn daily(id: &str, day: &str, tier: Tier) -> PuzzleRow {
        let mut row = puzzle(id, tier, 1200.0);
        row.kind = PuzzleKind::Daily;
        row.day = Some(day.to_string());
        row.daily_tier = Some(tier);
        row
    }

    async fn r8357000_a_slot_holds_one_unretired_daily(harness: &StoreHarness) {
        const DAY: &str = "2026-12-20";
        assert!(q!(harness, puzzles_insert(&daily("s-b", DAY, Tier::Easy))), "{}", harness.name);
        assert!(!q!(harness, puzzles_insert(&daily("s-c", DAY, Tier::Easy))), "{}", harness.name);
        assert_eq!(q!(harness, puzzles_get("s-c")), None, "{}", harness.name);
        assert!(q!(harness, puzzles_insert(&daily("s-d", DAY, Tier::Hard))), "{}", harness.name);
        assert!(q!(harness, puzzles_insert(&daily("s-e", "2026-12-21", Tier::Easy))), "{}", harness.name);
        assert!(q!(harness, puzzles_insert(&puzzle("s-pool", Tier::Easy, 900.0))), "{}", harness.name);
        q!(harness, puzzles_retire("s-b", 30, "rules_changed"));
        assert!(q!(harness, puzzles_insert(&daily("s-a", DAY, Tier::Easy))), "{}", harness.name);
        assert!(!q!(harness, puzzles_insert(&daily("s-c", DAY, Tier::Easy))), "{}", harness.name);
        let rows = q!(harness, puzzles_of_day(DAY));
        let ids: Vec<&str> = rows.iter().map(|row| row.puzzle.id.as_str()).collect();
        assert_eq!(ids, ["s-a", "s-b", "s-d"], "{}: a day's rows, retired ones among them", harness.name);
        assert_eq!(rows[0], daily("s-a", DAY, Tier::Easy), "{}", harness.name);
        assert_eq!(rows[1].retired_at, Some(30), "{}", harness.name);
        assert!(q!(harness, puzzles_of_day("2026-12-19")).is_empty(), "{}", harness.name);
    }

    async fn r8357000_the_accounts_day_by_tier(harness: &StoreHarness) {
        const DAY: &str = "2026-12-20";
        let [p1, p2] = active_profiles::<2>(harness).await;
        for row in [
            daily("t-easy", DAY, Tier::Easy),
            daily("t-hard", DAY, Tier::Hard),
            daily("t-next", "2026-12-21", Tier::Easy),
            puzzle("t-pool", Tier::Easy, 900.0),
        ] {
            assert!(q!(harness, puzzles_insert(&row)), "{}", harness.name);
        }
        for profile in [&p1, &p2] {
            q!(harness, puzzle_profiles_lock(&PuzzleProfile::start(&profile.id, 10)));
        }
        let at = |puzzle_id: &str, profile: &str, counted: bool, at: i64| AttemptRow {
            mode: AttemptMode::Daily,
            at,
            ..attempt(profile, puzzle_id, false, counted)
        };
        for row in [
            at("t-hard", &p1.id, false, 20),
            at("t-easy", &p1.id, true, 30),
            at("t-next", &p1.id, true, 40),
            at("t-pool", &p1.id, true, 50),
            at("t-easy", &p2.id, true, 60),
        ] {
            q!(harness, puzzle_attempts_insert(&row));
        }
        let found = q!(harness, puzzle_dailies_of(&p1.id, DAY));
        let read: Vec<(&str, Tier, bool, bool, i64)> = found
            .iter()
            .map(|held| (held.puzzle_id.as_str(), held.tier, held.solved, held.counted, held.at))
            .collect();
        assert_eq!(
            read,
            [("t-hard", Tier::Hard, false, false, 20), ("t-easy", Tier::Easy, true, true, 30)],
            "{}",
            harness.name
        );
        assert!(q!(harness, puzzle_dailies_of(&p2.id, "2026-12-21")).is_empty(), "{}", harness.name);
    }

    async fn r8366000_hall_puzzles_are_put_again_and_solves_listed(harness: &StoreHarness) {
        let name = harness.name;
        let [p1, p2] = active_profiles::<2>(harness).await;
        let hall = |id: &str, rating: f64| {
            let mut row = puzzle(id, Tier::HallOfFame, rating);
            row.kind = PuzzleKind::Hall;
            row
        };
        for row in [hall("h-2", 1300.0), hall("h-1", 1200.0), hall("h-3", 1400.0)] {
            q!(harness, puzzles_put_hall(&row));
        }
        assert!(q!(harness, puzzles_insert(&puzzle("h-pool", Tier::Easy, 900.0))), "{name}");
        q!(harness, puzzles_count_attempt("h-1", true, &hall("h-1", 1200.0).glicko));
        q!(harness, puzzles_retire("h-1", 30, "rules_changed"));
        let mut changed = hall("h-1", 1250.0);
        changed.puzzle.goal = Goal::ClearBoard;
        changed.created_at = 99;
        q!(harness, puzzles_put_hall(&changed));
        let held = q!(harness, puzzles_get("h-1")).expect("stored");
        assert_eq!(held.puzzle.goal, Goal::ClearBoard, "{name}");
        assert_eq!(
            (held.glicko.rating, held.retired_at, held.retired_reason),
            (1250.0, None, None),
            "{name}"
        );
        assert_eq!((held.attempts, held.solves), (1, 1), "{name}: its attempts are kept");
        assert_ne!(held.created_at, 99, "{name}");
        q!(harness, puzzles_put_hall(&hall("h-pool", 2000.0)));
        let pool = q!(harness, puzzles_get("h-pool")).expect("stored");
        assert_eq!((pool.kind, pool.glicko.rating), (PuzzleKind::Generated, 900.0), "{name}");

        for profile in [&p1, &p2] {
            q!(harness, puzzle_profiles_lock(&PuzzleProfile::start(&profile.id, 10)));
        }
        let at = |profile: &str, puzzle_id: &str, mode: AttemptMode, counted: bool| AttemptRow {
            mode,
            ..attempt(profile, puzzle_id, false, counted)
        };
        for row in [
            at(&p1.id, "h-3", AttemptMode::Hall, true),
            at(&p1.id, "h-1", AttemptMode::Hall, true),
            at(&p1.id, "h-2", AttemptMode::Hall, false),
            at(&p1.id, "h-pool", AttemptMode::Infinite, true),
            at(&p2.id, "h-2", AttemptMode::Hall, true),
        ] {
            q!(harness, puzzle_attempts_insert(&row));
        }
        assert_eq!(q!(harness, puzzle_hall_solves(&p1.id)), ["h-1", "h-3"], "{name}");
    }

    async fn r8356003_bucket_counts(harness: &StoreHarness) {
        let mut retired = puzzle("b-retired", Tier::Easy, 450.0);
        retired.retired_at = Some(1);
        retired.retired_reason = Some("rules_changed".to_string());
        let mut hall = puzzle("b-hall", Tier::Easy, 450.0);
        hall.kind = PuzzleKind::Hall;
        for row in [
            puzzle("b-400", Tier::Easy, 400.0),
            puzzle("b-499", Tier::Easy, 499.9),
            puzzle("b-500", Tier::Easy, 500.0),
            puzzle("b-1000", Tier::Easy, 1000.0),
            puzzle("b-1001", Tier::Easy, 1001.0),
            puzzle("b-medium", Tier::Medium, 450.0),
            retired,
            hall,
        ] {
            assert!(q!(harness, puzzles_insert(&row)));
        }
        assert_eq!(
            q!(harness, puzzles_bucket_counts(Tier::Easy, 400, 1000, 100)),
            vec![2, 1, 0, 0, 0, 1],
            "{}",
            harness.name
        );
    }

    async fn r8356001_one_rated_attempt_per_account_and_puzzle(harness: &StoreHarness) {
        let [p1] = active_profiles::<1>(harness).await;
        assert!(q!(harness, puzzles_insert(&puzzle("a-1", Tier::Easy, 900.0))));
        assert_eq!(q!(harness, puzzle_profiles_get(&p1.id)), None, "{}", harness.name);
        let start = PuzzleProfile::start(&p1.id, 10);
        assert_eq!(q!(harness, puzzle_profiles_lock(&start)), start, "{}", harness.name);
        let mut moved = start.clone();
        moved.puzzle = Glicko { rating: 1010.5, deviation: 300.0, volatility: 0.059 };
        moved.puzzle_rated = 1;
        moved.solved.easy = 2;
        moved.dailies.hard = 1;
        moved.rush_best.mixed = 9;
        moved.streak = 3;
        moved.streak_day = Some("2026-12-19".to_string());
        moved.hall_solved = 1;
        moved.updated_at = 11;
        q!(harness, puzzle_profiles_put(&moved));
        assert_eq!(
            q!(harness, puzzle_profiles_lock(&start)),
            moved,
            "{}: a lock keeps the row",
            harness.name
        );
        assert_eq!(q!(harness, puzzle_profiles_get(&p1.id)), Some(moved), "{}", harness.name);

        assert_eq!(q!(harness, puzzle_attempts_prior(&p1.id, "a-1")), Prior::default());
        let first = attempt(&p1.id, "a-1", true, true);
        q!(harness, puzzle_attempts_insert(&first));
        assert!(call!(harness, puzzle_attempts_insert(&attempt(&p1.id, "a-1", true, false))).is_err());
        assert!(call!(harness, puzzle_attempts_insert(&attempt(&p1.id, "a-1", false, true))).is_err());
        let later = attempt(&p1.id, "a-1", false, false);
        q!(harness, puzzle_attempts_insert(&later));
        assert_eq!(
            q!(harness, puzzle_attempts_prior(&p1.id, "a-1")),
            Prior { attempted: true, counted: true, solution_seen: false },
            "{}",
            harness.name
        );
        assert_eq!(q!(harness, puzzle_attempts_mark_seen(&p1.id, "a-1")), 2, "{}", harness.name);
        assert!(q!(harness, puzzle_attempts_prior(&p1.id, "a-1")).solution_seen);
        // R8358000: another puzzle's seen solution is told apart from the one asked about.
        let unseen = Prior::default();
        for (next, seen) in [(Some("a-1"), true), (Some("a-2"), false), (None, false)] {
            let read = q!(harness, puzzle_attempts_prior_and_next(&p1.id, "a-2", next));
            assert_eq!(read, (unseen, seen), "{}: {next:?}", harness.name);
        }
        let (own, next_seen) = q!(harness, puzzle_attempts_prior_and_next(&p1.id, "a-1", Some("a-2")));
        assert!(own.solution_seen && !next_seen, "{}", harness.name);
        let mut kept = q!(harness, puzzle_attempts_of(&p1.id));
        kept.sort_by_key(|a| a.rated);
        assert_eq!(kept.len(), 2, "{}", harness.name);
        assert!(kept.iter().all(|row| row.solution_seen && row.client_ms == 5_000), "{kept:?}");

        let glicko = Glicko { rating: 880.25, deviation: 320.0, volatility: 0.0601 };
        q!(harness, puzzles_count_attempt("a-1", true, &glicko));
        q!(harness, puzzles_count_attempt("a-1", false, &glicko));
        let counted = q!(harness, puzzles_get("a-1")).expect("stored");
        assert_eq!((counted.attempts, counted.solves, counted.glicko), (2, 1, glicko), "{}", harness.name);
    }

    async fn r9094000_the_purge_empties_an_old_attempts_log_and_nothing_else(harness: &StoreHarness) {
        const CUTOFF: i64 = 1_000;
        let name = harness.name;
        let [p1] = active_profiles::<1>(harness).await;
        for (id, rating) in
            [("l-old", 990.0), ("l-at", 950.0), ("l-new", 940.0), ("l-bare", 930.0), ("l-left", 900.0)]
        {
            assert!(q!(harness, puzzles_insert(&puzzle(id, Tier::Easy, rating))), "{name}");
        }
        q!(harness, puzzle_profiles_lock(&PuzzleProfile::start(&p1.id, 10)));
        let made = |puzzle_id: &str, at: i64, log: Vec<Action>| AttemptRow {
            solution_seen: true,
            log,
            at,
            ..attempt(&p1.id, puzzle_id, true, true)
        };
        let mut rows = [
            made("l-bare", CUTOFF - 2, Vec::new()),
            made("l-old", CUTOFF - 1, vec![action("p1", "n-old")]),
            made("l-at", CUTOFF, vec![action("p1", "n-at")]),
            made("l-new", CUTOFF + 1, vec![action("p1", "n-new")]),
        ];
        for row in &rows {
            q!(harness, puzzle_attempts_insert(row));
        }
        assert_eq!(q!(harness, puzzle_attempts_of(&p1.id)), rows, "{name}: the logs are stored");

        assert_eq!(q!(harness, puzzle_attempts_purge_logs(CUTOFF)), 1, "{name}");
        rows[1].log.clear();
        assert_eq!(q!(harness, puzzle_attempts_of(&p1.id)), rows, "{name}: only the old log went");
        assert_eq!(q!(harness, puzzle_attempts_purge_logs(CUTOFF)), 0, "{name}: a second pass");
        assert_eq!(q!(harness, puzzle_attempts_of(&p1.id)), rows, "{name}: a second pass");

        // The emptied attempt still settles what its account may do with the puzzle.
        assert_eq!(
            q!(harness, puzzle_attempts_prior(&p1.id, "l-old")),
            Prior { attempted: true, counted: true, solution_seen: true },
            "{name}"
        );
        assert_eq!(picked(q!(harness, puzzles_pick(&pick(Some(&p1.id), None)))), Some("l-left".to_string()));
        assert!(
            call!(harness, puzzle_attempts_insert(&attempt(&p1.id, "l-old", false, true))).is_err(),
            "{name}: counted once"
        );
    }

    async fn r8356001_account_deletion_drops_puzzle_rows(harness: &StoreHarness) {
        let [gone, stays] = active_profiles::<2>(harness).await;
        assert!(q!(harness, puzzles_insert(&puzzle("d-1", Tier::Easy, 900.0))));
        for profile in [&gone, &stays] {
            q!(harness, puzzle_profiles_lock(&PuzzleProfile::start(&profile.id, 10)));
            q!(harness, puzzle_attempts_insert(&attempt(&profile.id, "d-1", true, true)));
        }
        assert!(q!(harness, profiles_remove(&gone.id)));
        assert!(q!(harness, puzzle_attempts_of(&gone.id)).is_empty(), "{}", harness.name);
        assert_eq!(q!(harness, puzzle_profiles_get(&gone.id)), None, "{}", harness.name);
        assert_eq!(q!(harness, puzzle_attempts_of(&stays.id)).len(), 1, "{}", harness.name);
        assert!(q!(harness, puzzles_get("d-1")).is_some(), "{}: the puzzle stays", harness.name);
    }

    fn rush(profile_id: &str, puzzles: &[&str]) -> RushRun {
        RushRun {
            id: id(),
            profile_id: profile_id.to_string(),
            rush: RushKind::Mixed,
            battle: None,
            seed: "rush-seed".to_string(),
            started_at: 1_000,
            deadline: 301_000,
            puzzles: puzzles.iter().map(|id| (*id).to_string()).collect(),
            served_at: 1_000,
            score: 0,
            strikes: 0,
            last_solve_at: None,
            finished_at: None,
        }
    }

    fn battle(a: &str, b: Rival) -> Battle {
        Battle {
            id: id(),
            kind: BattleKind::Rated,
            seed: "battle-seed".to_string(),
            puzzles: vec!["b-1".to_string(), "b-2".to_string()],
            starts_at: 1_000,
            deadline: 301_000,
            a: Some(a.to_string()),
            b,
            settled_at: None,
            winner: None,
            a_move: None,
            b_move: None,
        }
    }

    async fn r8359001_a_battle_its_runs_and_its_one_settling(harness: &StoreHarness) {
        let name = harness.name;
        let [p1, p2] = active_profiles::<2>(harness).await;
        let held = battle(&p1.id, Rival::Player(Some(p2.id.clone())));
        let orphan = RushRun { battle: Some(held.id.clone()), ..rush(&p1.id, &[]) };
        assert!(call!(harness, rush_insert(&orphan)).is_err(), "{name}: a run of no battle");
        q!(harness, battles_insert(&held));
        assert_eq!(q!(harness, battles_get(&held.id, true)), Some(held.clone()), "{name}");
        assert_eq!(q!(harness, battles_get(&id(), false)), None, "{name}");
        let mut runs =
            [&p1, &p2].map(|player| RushRun { battle: Some(held.id.clone()), ..rush(&player.id, &["b-1"]) });
        for run in &runs {
            q!(harness, rush_insert(run));
        }
        let second = RushRun { battle: Some(held.id.clone()), ..rush(&p1.id, &[]) };
        assert!(call!(harness, rush_insert(&second)).is_err(), "{name}: one open battle run an account");
        q!(harness, rush_insert(&rush(&p1.id, &["b-1"])));
        runs[0].score = 1;
        runs[0].last_solve_at = Some(9_000);
        q!(harness, rush_put(&runs[0]));
        runs.sort_by(|a, b| a.profile_id.cmp(&b.profile_id));
        assert_eq!(q!(harness, battles_runs(&held.id, true)), runs, "{name}: by account, no other run");

        let ghost = Ghost {
            name: "Ghosty#4".to_string(),
            rating: 1_012.5,
            timeline: vec![GhostAnswer { ms: 4_000, solved: true }, GhostAnswer { ms: 9_000, solved: false }],
        };
        let haunted = Battle { deadline: 300_000, ..battle(&p1.id, Rival::Ghost(ghost)) };
        q!(harness, battles_insert(&haunted));
        assert_eq!(q!(harness, battles_get(&haunted.id, false)), Some(haunted.clone()), "{name}");
        assert_eq!(q!(harness, battles_due(301_000)), std::slice::from_ref(&haunted.id), "{name}");
        assert_eq!(q!(harness, battles_due(301_001)), [haunted.id.clone(), held.id.clone()], "{name}");

        let settled = Battle {
            settled_at: Some(301_500),
            winner: Some(Winner::B),
            a_move: Some((1_000.0, 990.25)),
            b_move: Some((1_000.0, 1_009.75)),
            ..held.clone()
        };
        assert!(q!(harness, battles_settle(&settled)), "{name}");
        let again = Battle { winner: Some(Winner::A), ..settled.clone() };
        assert!(!q!(harness, battles_settle(&again)), "{name}: once");
        assert_eq!(q!(harness, battles_get(&held.id, false)), Some(settled), "{name}");
        assert_eq!(q!(harness, battles_due(i64::MAX)), [haunted.id], "{name}");
    }

    async fn r8359001_a_deleted_player_leaves_the_others_battle(harness: &StoreHarness) {
        let name = harness.name;
        let [gone, stays] = active_profiles::<2>(harness).await;
        let first = battle(&gone.id, Rival::Player(Some(stays.id.clone())));
        let second = battle(&stays.id, Rival::Player(Some(gone.id.clone())));
        for held in [&first, &second] {
            q!(harness, battles_insert(held));
        }
        for player in [&gone, &stays] {
            q!(harness, rush_insert(&RushRun { battle: Some(first.id.clone()), ..rush(&player.id, &[]) }));
        }
        let challenge = BattleChallenge {
            id: id(),
            from_profile: stays.id.clone(),
            to_profile: gone.id.clone(),
            created_at: 1_000,
            expires_at: 2_000,
        };
        assert!(q!(harness, battle_challenges_insert(&challenge)), "{name}");
        assert!(q!(harness, profiles_remove(&gone.id)));
        let left = q!(harness, battles_get(&first.id, false)).expect("the battle stays");
        assert_eq!(left, Battle { a: None, ..first.clone() }, "{name}");
        let left = q!(harness, battles_get(&second.id, false)).expect("the battle stays");
        assert_eq!(left, Battle { b: Rival::Player(None), ..second }, "{name}");
        let runs = q!(harness, battles_runs(&first.id, false));
        assert_eq!(runs.len(), 1, "{name}");
        assert_eq!(runs[0].profile_id, stays.id, "{name}");
        assert_eq!(q!(harness, battle_challenges_get(&challenge.id)), None, "{name}");
    }

    async fn r8359002_one_open_challenge_a_pair_and_direction(harness: &StoreHarness) {
        let name = harness.name;
        let [p1, p2, p3] = active_profiles::<3>(harness).await;
        let made = |from: &str, to: &str, at: i64| BattleChallenge {
            id: id(),
            from_profile: from.to_string(),
            to_profile: to.to_string(),
            created_at: at,
            expires_at: at + 1_000,
        };
        let first = made(&p1.id, &p2.id, 1_000);
        assert!(q!(harness, battle_challenges_insert(&first)), "{name}");
        assert!(!q!(harness, battle_challenges_insert(&made(&p1.id, &p2.id, 1_999))), "{name}: still open");
        let back = made(&p2.id, &p1.id, 1_500);
        assert!(q!(harness, battle_challenges_insert(&back)), "{name}: the other way is another");
        assert_eq!(q!(harness, battle_challenges_of(&p1.id, 1_999)), [first.clone(), back.clone()], "{name}");
        assert_eq!(
            q!(harness, battle_challenges_of(&p1.id, 2_000)),
            std::slice::from_ref(&back),
            "{name}: the first lapsed"
        );
        assert!(q!(harness, battle_challenges_of(&p3.id, 0)).is_empty(), "{name}");
        let next = made(&p1.id, &p2.id, 2_000);
        assert!(q!(harness, battle_challenges_insert(&next)), "{name}: in the lapsed one's place");
        assert_eq!(q!(harness, battle_challenges_get(&first.id)), None, "{name}");
        assert_eq!(q!(harness, battle_challenges_get(&next.id)), Some(next.clone()), "{name}");
        assert!(q!(harness, battle_challenges_close(&next.id)), "{name}");
        assert!(!q!(harness, battle_challenges_close(&next.id)), "{name}: once");
        assert!(q!(harness, battle_challenges_insert(&made(&p1.id, &p2.id, 2_100))), "{name}");
        let other = made(&p1.id, &p3.id, 2_100);
        assert!(q!(harness, battle_challenges_insert(&other)), "{name}");
        assert_eq!(q!(harness, battle_challenges_close_between(&p2.id, &p1.id)), 2, "{name}: both ways");
        assert!(q!(harness, battle_challenges_purge(3_099)).is_empty(), "{name}");
        let purged = q!(harness, battle_challenges_purge(3_100));
        assert_eq!(purged.len(), 1, "{name}");
        assert_eq!(purged[0], other, "{name}");
        assert_eq!(q!(harness, battle_challenges_get(&other.id)), None, "{name}");
    }

    async fn r8358000_rush_candidates(harness: &StoreHarness) {
        let [p1, p2] = active_profiles::<2>(harness).await;
        for row in [
            puzzle("r-easy", Tier::Easy, 410.5),
            puzzle("r-hard", Tier::Hard, 1700.0),
            puzzle("r-missed", Tier::Easy, 420.0),
            puzzle("r-seen", Tier::Easy, 430.0),
            puzzle("r-retired", Tier::Easy, 440.0),
            daily("r-daily", "2026-12-20", Tier::Easy),
        ] {
            assert!(q!(harness, puzzles_insert(&row)), "{}", harness.name);
        }
        q!(harness, puzzles_retire("r-retired", 30, "rules_changed"));
        for held in ["r-missed", "r-seen", "r-seen"] {
            q!(harness, puzzle_attempts_insert(&attempt(&p1.id, held, false, false)));
        }
        q!(harness, puzzle_attempts_mark_seen(&p1.id, "r-seen"));
        let of = async |profile: &str| -> Vec<(String, f64, bool)> {
            q!(harness, rush_candidates(profile))
                .into_iter()
                .map(|found| (found.id, found.rating, found.attempted))
                .collect()
        };
        let row = |id: &str, rating: f64, attempted: bool| (id.to_string(), rating, attempted);
        assert_eq!(
            of(&p1.id).await,
            [row("r-easy", 410.5, false), row("r-hard", 1700.0, false), row("r-missed", 420.0, true)],
            "{}",
            harness.name
        );
        assert_eq!(of(&p2.id).await.len(), 4, "{}: another account's attempts are its own", harness.name);
    }

    /// R8358000: the narrowed read deals what the full one does: over every aim, dealt list and seed,
    /// `choose` over `rush_candidates_near` equals `choose` over `rush_candidates`, and the narrowed
    /// list is exactly the full list's undealt puzzles in the least-distance buckets.
    async fn r8358000_the_narrowed_read_deals_what_the_full_one_does(harness: &StoreHarness) {
        use std::collections::BTreeSet;

        let name = harness.name;
        let [p1] = active_profiles::<1>(harness).await;
        // Buckets are 100 wide from Easy's floor of 400, so bucket 0 is 400 to 500 and bucket -1 300
        // to 400. Inserted out of id order, so the reads answer in id order whatever was stored first.
        let mut stored: Vec<PuzzleRow> = vec![
            puzzle("n-a02", Tier::Easy, 420.0),
            puzzle("n-edge-high", Tier::Easy, 500.0),
            puzzle("n-a01", Tier::Easy, 410.0),
            puzzle("n-edge-low", Tier::Easy, 499.99),
            puzzle("n-below", Tier::Easy, 350.0),
            puzzle("n-bucket2-b", Tier::Easy, 620.0),
            puzzle("n-bucket2-a", Tier::Easy, 610.0),
            puzzle("n-bucket4-b", Tier::Easy, 840.0),
            puzzle("n-bucket4-a", Tier::Easy, 830.0),
            puzzle("n-bucket5", Tier::Easy, 950.0),
            puzzle("n-tried-b", Tier::Easy, 1050.0),
            puzzle("n-tried-a", Tier::Easy, 1010.0),
            puzzle("n-bucket7", Tier::Easy, 1150.0),
            puzzle("n-high", Tier::Easy, 2250.0),
            puzzle("n-retired", Tier::Easy, 1450.0),
            puzzle("n-seen", Tier::Easy, 1650.0),
        ];
        stored.push(daily("n-daily", "2026-12-20", Tier::Easy));
        for row in &stored {
            assert!(q!(harness, puzzles_insert(row)), "{name}: {}", row.puzzle.id);
        }
        // Bucket 10 holds only a retired puzzle, bucket 8 only a daily and bucket 12 only a
        // solution-seen one; bucket 6 only attempted ones, which still beat a farther bucket.
        q!(harness, puzzles_retire("n-retired", 30, "rules_changed"));
        for id in ["n-tried-a", "n-tried-b", "n-seen"] {
            q!(harness, puzzle_attempts_insert(&attempt(&p1.id, id, false, false)));
        }
        q!(harness, puzzle_attempts_mark_seen(&p1.id, "n-seen"));

        let width = 100.0f64;
        let base = 400.0f64;
        let bucket_of = |rating: f64| ((rating - base) / width).floor();
        let distance = |bucket: f64, aim: i32| {
            let low = base + bucket * width;
            let aim = f64::from(aim);
            (low - aim).max(aim - (low + width)).max(0.0)
        };

        let mut aims = BTreeSet::new();
        for kind in RushKind::ALL {
            for k in 0..=60usize {
                aims.insert(kind.aim(k));
            }
        }
        // A stocked bucket's lowest rating (800, and 600, which ties the stocked bucket below), an
        // empty bucket's lowest (700), and the exact midpoint between two stocked buckets (750) with
        // one aim either side of it.
        aims.extend([600, 700, 749, 750, 751, 800]);

        let all: Vec<String> = stored.iter().map(|row| row.puzzle.id.clone()).collect();
        let dealt_lists: Vec<Vec<String>> = vec![
            Vec::new(),
            vec!["n-a01".to_string()],
            vec!["n-bucket2-a".to_string(), "n-bucket2-b".to_string()],
            all.clone(),
        ];
        let seeds = ["seed-1", "seed-2", "draw-a", "draw-b"];
        for aim in aims {
            for dealt in &dealt_lists {
                let full = q!(harness, rush_candidates(&p1.id));
                let narrow = q!(harness, rush_candidates_near(Some(&p1.id), aim, dealt));
                // A read that answers everything would still deal the same; this would catch it.
                let mut expected: Vec<RushCandidate> =
                    full.iter().filter(|found| !dealt.contains(&found.id)).cloned().collect();
                match expected
                    .iter()
                    .map(|found| distance(bucket_of(found.rating), aim))
                    .min_by(|a, b| a.total_cmp(b))
                {
                    Some(least) => {
                        expected.retain(|found| distance(bucket_of(found.rating), aim) == least);
                    }
                    None => expected.clear(),
                }
                assert_eq!(narrow, expected, "{name}: aim {aim} dealt {dealt:?}");
                if dealt == &all {
                    assert!(narrow.is_empty(), "{name}: aim {aim}: every puzzle dealt");
                }
                for seed in seeds {
                    assert_eq!(
                        choose(&full, dealt, aim, seed),
                        choose(&narrow, dealt, aim, seed),
                        "{name}: aim {aim} dealt {dealt:?} seed {seed}"
                    );
                }
            }
        }
        // The midpoint between the stocked buckets 2 and 4, over the empty bucket 3, returns both,
        // and the draw comes from the lower of the two as near.
        let mid = q!(harness, rush_candidates_near(Some(&p1.id), 750, &[]));
        let ids: Vec<&str> = mid.iter().map(|found| found.id.as_str()).collect();
        assert_eq!(ids, ["n-bucket2-a", "n-bucket2-b", "n-bucket4-a", "n-bucket4-b"], "{name}");
        let picked = choose(&mid, &[], 750, "seed-1").unwrap_or_else(|| panic!("{name}: the midpoint deals"));
        assert!(["n-bucket2-a", "n-bucket2-b"].contains(&picked.id.as_str()), "{name}");

        // R10637004: with no account the one whose solution p1 has seen is dealt, and nothing is attempted.
        for (aim, expected) in [(1650, vec!["n-seen"]), (1050, vec!["n-tried-a", "n-tried-b"])] {
            let guest = q!(harness, rush_candidates_near(None, aim, &[]));
            let ids: Vec<&str> = guest.iter().map(|found| found.id.as_str()).collect();
            assert_eq!(ids, expected, "{name}: aim {aim}");
            assert!(guest.iter().all(|found| !found.attempted), "{name}: aim {aim}");
        }
    }

    async fn r8358001_one_open_solo_run_per_account(harness: &StoreHarness) {
        let [p1, p2] = active_profiles::<2>(harness).await;
        let mut first = rush(&p1.id, &["r-1"]);
        q!(harness, rush_insert(&first));
        assert_eq!(q!(harness, rush_get(&first.id, false)), Some(first.clone()), "{}", harness.name);
        assert_eq!(q!(harness, rush_get(&id(), true)), None, "{}", harness.name);
        assert!(call!(harness, rush_insert(&rush(&p1.id, &["r-1"]))).is_err(), "{}", harness.name);
        let fought = battle(&p1.id, Rival::Player(None));
        q!(harness, battles_insert(&fought));
        let battle = RushRun { battle: Some(fought.id), started_at: 2_000, ..rush(&p1.id, &["r-1"]) };
        q!(harness, rush_insert(&battle));
        q!(harness, rush_insert(&rush(&p2.id, &["r-1"])));
        assert_eq!(q!(harness, rush_open(&p1.id)), [first.clone(), battle.clone()], "{}", harness.name);
        first.score = 2;
        assert!(call!(harness, rush_put(&first)).is_err(), "{}", harness.name);
        first.puzzles = vec!["r-1".to_string(), "r-2".to_string(), "r-3".to_string()];
        first.strikes = 1;
        first.served_at = 9_000;
        q!(harness, rush_put(&first));
        assert_eq!(q!(harness, rush_get(&first.id, true)), Some(first.clone()), "{}", harness.name);
        assert!(q!(harness, rush_due(301_000)).is_empty(), "{}", harness.name);
        assert_eq!(q!(harness, rush_due(301_001)).len(), 3, "{}", harness.name);
        first.finished_at = Some(301_000);
        q!(harness, rush_put(&first));
        assert_eq!(q!(harness, rush_open(&p1.id)), [battle], "{}", harness.name);
        assert!(!q!(harness, rush_due(301_001)).contains(&(first.id.clone(), p1.id.clone())));
        q!(harness, rush_insert(&rush(&p1.id, &["r-1"])));
    }

    async fn r8358002_a_runs_counted_solves_by_tier(harness: &StoreHarness) {
        let [p1] = active_profiles::<1>(harness).await;
        let run = rush(&p1.id, &["c-1", "c-2", "c-3", "c-4"]);
        q!(harness, rush_insert(&run));
        assert_eq!(q!(harness, rush_solves(&run.id)), TierCounts::default(), "{}", harness.name);
        for (held, tier, counted, own) in [
            ("c-1", Tier::Easy, true, true),
            ("c-2", Tier::Easy, true, true),
            ("c-3", Tier::Hard, true, true),
            ("c-4", Tier::Medium, false, true),
            ("c-5", Tier::Medium, true, false),
        ] {
            assert!(q!(harness, puzzles_insert(&puzzle(held, tier, 900.0))), "{}", harness.name);
            let row = AttemptRow {
                mode: AttemptMode::Rush,
                rush_run: own.then(|| run.id.clone()),
                ..attempt(&p1.id, held, false, counted)
            };
            q!(harness, puzzle_attempts_insert(&row));
        }
        assert_eq!(
            q!(harness, rush_solves(&run.id)),
            TierCounts { easy: 2, medium: 0, hard: 1 },
            "{}",
            harness.name
        );
        let stray = AttemptRow { rush_run: Some(id()), ..attempt(&p1.id, "c-4", false, false) };
        assert!(call!(harness, puzzle_attempts_insert(&stray)).is_err(), "{}: no such run", harness.name);
    }

    async fn r8358002_account_deletion_drops_rush_runs(harness: &StoreHarness) {
        let [gone, stays] = active_profiles::<2>(harness).await;
        assert!(q!(harness, puzzles_insert(&puzzle("x-1", Tier::Easy, 900.0))));
        let [mine, theirs] = [rush(&gone.id, &["x-1"]), rush(&stays.id, &["x-1"])];
        for run in [&mine, &theirs] {
            q!(harness, rush_insert(run));
            let row =
                AttemptRow { rush_run: Some(run.id.clone()), ..attempt(&run.profile_id, "x-1", false, true) };
            q!(harness, puzzle_attempts_insert(&row));
        }
        assert!(q!(harness, profiles_remove(&gone.id)));
        assert_eq!(q!(harness, rush_get(&mine.id, false)), None, "{}", harness.name);
        assert_eq!(q!(harness, rush_get(&theirs.id, false)), Some(theirs), "{}", harness.name);
        assert_eq!(q!(harness, puzzle_attempts_of(&stays.id)).len(), 1, "{}", harness.name);
    }

    /// R8362000, R8362001: every board and tab reads the same players in the same order through both stores.
    async fn r8362001_boards_page_and_place(harness: &StoreHarness) {
        let mut players = active_profiles::<6>(harness).await;
        players.sort_by(|a, b| a.id.cmp(&b.id));
        for (at, profile) in players.iter().enumerate() {
            let at = at as i64;
            let mut row = q!(harness, puzzle_profiles_lock(&PuzzleProfile::start(&profile.id, 10)));
            // Two by two tied, so an order needs the id; the last player has no count and too few games.
            let n = if at == 5 { 0 } else { 3 - at / 2 };
            row.solved = TierCounts { easy: n, medium: n, hard: n };
            row.dailies = TierCounts { easy: n, medium: n, hard: n };
            row.rush_best = RushBests { easy: n, medium: n, hard: n, mixed: n };
            (row.puzzle.rating, row.battle.rating) = (1000.25 + n as f64, 900.5 + n as f64);
            (row.puzzle_rated, row.battle_games) = if n > 0 { (20, 10) } else { (19, 9) };
            q!(harness, puzzle_profiles_put(&row));
        }
        let [dev, a, b, c, banned, _] = &players;
        q!(harness, profiles_set_status(&banned.id, ProfileStatus::Banned));
        let hidden = vec![dev.id.clone()];
        for key in BoardKey::every() {
            let ids = |rows: Vec<jackioh_server::puzzles::boards::Listed>| {
                rows.into_iter().map(|row| row.profile_id).collect::<Vec<_>>()
            };
            let page = q!(harness, puzzle_board_page(key, &hidden, None, 10));
            let edge = BoardCursor { value: page[0].value, profile_id: page[0].profile_id.clone() };
            let c_value = page[2].value;
            assert_eq!(page[0].username, a.username(), "{}: {key:?}", harness.name);
            assert_eq!(ids(page), [&a.id, &b.id, &c.id].map(String::clone), "{}: {key:?}", harness.name);
            let rest = q!(harness, puzzle_board_page(key, &hidden, Some(&edge), 1));
            assert_eq!(ids(rest), std::slice::from_ref(&b.id), "{}: {key:?}", harness.name);
            let at_c = BoardCursor { value: c_value, profile_id: c.id.clone() };
            let standing = q!(harness, puzzle_board_standing(key, &hidden, &at_c));
            let unhidden = q!(harness, puzzle_board_standing(key, &[], &at_c));
            assert_eq!(standing, Standing { better: 1, ahead: 2 }, "{}: {key:?}", harness.name);
            assert_eq!(unhidden, Standing { better: 2, ahead: 3 }, "{}: {key:?}", harness.name);
        }
        let key = BoardKey::new(Board::Solved, BoardTab::All).expect("a board");
        assert_eq!(q!(harness, puzzle_board_page(key, &[], None, 1))[0].value, 9.0, "{}", harness.name);
    }

    both_stores!(
        r8362001_boards_page_and_place,
        r8359001_a_battle_its_runs_and_its_one_settling,
        r8359001_a_deleted_player_leaves_the_others_battle,
        r8359002_one_open_challenge_a_pair_and_direction,
        r8358000_rush_candidates,
        r8358000_the_narrowed_read_deals_what_the_full_one_does,
        r8358001_one_open_solo_run_per_account,
        r8358002_a_runs_counted_solves_by_tier,
        r8358002_account_deletion_drops_rush_runs,
        r8356000_pick_skips_attempted_and_retired,
        r9411000_pick_counts_what_the_account_has_left,
        r8356003_bucket_counts,
        r8356001_one_rated_attempt_per_account_and_puzzle,
        r8356001_account_deletion_drops_puzzle_rows,
        r9094000_the_purge_empties_an_old_attempts_log_and_nothing_else,
        r8357000_a_slot_holds_one_unretired_daily,
        r8357000_the_accounts_day_by_tier,
        r8366000_hall_puzzles_are_put_again_and_solves_listed,
    );
}

mod r9973000_battlegrounds_puzzles {
    //! SPEC §18.15 (migration 0154): Battlegrounds puzzles, their attempts and each player's row, through both stores.

    use super::*;
    use jackioh_run::battlegrounds::{
        BgAction, BgLessonKind, BgPuzzle, BgPuzzleGoal, BgPuzzleLesson, BgPuzzlePosition, BgPuzzleVersion,
    };
    use jackioh_run::puzzle::Tier;
    use jackioh_server::battlegrounds::puzzles::{BgAttemptRow, BgPuzzleProfile, BgPuzzleRow};
    use jackioh_server::puzzles::{PickQuery, Prior, TierCounts};

    const DAY: &str = "2026-12-20";

    fn version(content: &str) -> BgPuzzleVersion {
        BgPuzzleVersion { catalog: "v-test".to_string(), content: content.to_string() }
    }

    /// The puzzle whose id ends in `n`.
    fn puzzle(n: u32, tier: Tier, rating: f64) -> BgPuzzleRow {
        BgPuzzleRow {
            id: format!("00000000-0000-4000-8000-{n:012}"),
            seed: format!("seed-{n}"),
            tier,
            puzzle: BgPuzzle {
                version: version("now"),
                position: BgPuzzlePosition { round: 4, gold: 7, ..BgPuzzlePosition::default() },
                goal: BgPuzzleGoal::WinWith { units: 2 },
                seeds: vec!["1-a".to_string(), "2-a".to_string()],
            },
            solution: vec![BgAction::Buy { uid: 3 }, BgAction::Play { uid: 3, lane: Some(1), target: None }],
            lessons: vec![BgPuzzleLesson { kind: BgLessonKind::Lanes, why: "A lane.".to_string() }],
            why: "Why.".to_string(),
            glicko: Glicko { rating, deviation: 350.0, volatility: 0.06 },
            attempts: 0,
            solves: 0,
            created_at: 10,
            retired_at: None,
            day: None,
        }
    }

    fn daily(n: u32, day: &str, tier: Tier) -> BgPuzzleRow {
        BgPuzzleRow { day: Some(day.to_string()), ..puzzle(n, tier, 900.0) }
    }

    fn attempt(profile_id: &str, puzzle: &BgPuzzleRow, rated: bool, counted: bool) -> BgAttemptRow {
        BgAttemptRow {
            id: id(),
            profile_id: profile_id.to_string(),
            puzzle_id: puzzle.id.clone(),
            rated,
            solved: counted,
            counted,
            solution_seen: false,
            log: puzzle.solution.clone(),
            client_ms: 5_000,
            at: 20,
        }
    }

    async fn stored(harness: &StoreHarness, rows: &[BgPuzzleRow]) {
        for row in rows {
            assert!(q!(harness, bg_puzzles_insert(row)), "{}", harness.name);
        }
    }

    async fn r9973000_the_pick_and_the_stock(harness: &StoreHarness) {
        let name = harness.name;
        let [p1, p2] = active_profiles::<2>(harness).await;
        let rows = [
            puzzle(1, Tier::Easy, 700.0),
            puzzle(2, Tier::Easy, 900.0),
            puzzle(3, Tier::Easy, 700.0),
            puzzle(4, Tier::Easy, 1_200.0),
            puzzle(5, Tier::Medium, 900.0),
            daily(6, DAY, Tier::Easy),
            puzzle(7, Tier::Easy, 800.0),
        ];
        stored(harness, &rows).await;
        assert!(!q!(harness, bg_puzzles_insert(&rows[0])), "{name}: an id is taken once");
        assert_eq!(q!(harness, bg_puzzles_get(&rows[0].id)), Some(rows[0].clone()), "{name}: it round-trips");
        q!(harness, bg_puzzles_retire(&rows[6].id, 30));
        q!(harness, bg_puzzles_retire(&rows[6].id, 40));
        assert_eq!(q!(harness, bg_puzzles_lock(&rows[6].id)).expect("stored").retired_at, Some(30), "{name}");

        let pick = |profile: Option<&str>, target: f64, spread: f64, offset: Option<i64>| PickQuery {
            tier: Tier::Easy,
            profile: profile.map(str::to_string),
            target,
            low: 400.0,
            high: 1_000.0,
            spread,
            offset,
        };
        let chosen = |found: Option<(BgPuzzleRow, i64)>| found.map(|(row, left)| (row.id, left));
        let is = |n: usize, left: i64| Some((rows[n].id.clone(), left));
        assert_eq!(q!(harness, bg_puzzles_pick_count(&pick(None, 1_000.0, 600.0, None))), 3, "{name}");
        assert_eq!(q!(harness, bg_puzzles_pick_count(&pick(None, 1_000.0, 150.0, None))), 1, "{name}");
        let near = q!(harness, bg_puzzles_pick(&pick(Some(&p1.id), 1_000.0, 600.0, None)));
        assert_eq!(chosen(near), is(1, 3), "{name}");
        q!(harness, bg_puzzle_attempts_insert(&attempt(&p1.id, &rows[1], true, false)));
        let near = q!(harness, bg_puzzles_pick(&pick(Some(&p1.id), 1_000.0, 600.0, None)));
        assert_eq!(chosen(near), is(0, 2), "{name}: a tie goes by id");
        let others = q!(harness, bg_puzzles_pick(&pick(Some(&p2.id), 1_000.0, 600.0, None)));
        assert_eq!(chosen(others), is(1, 3), "{name}");
        for (offset, expected) in [(0, is(0, 3)), (1, is(1, 3)), (2, is(2, 3)), (3, None)] {
            let found = q!(harness, bg_puzzles_pick(&pick(None, 1_000.0, 600.0, Some(offset))));
            assert_eq!(chosen(found), expected, "{name}: {offset}");
        }
    }

    async fn r9973000_a_slot_holds_one_unretired_daily(harness: &StoreHarness) {
        let name = harness.name;
        let [p1, p2] = active_profiles::<2>(harness).await;
        let easy = daily(2, DAY, Tier::Easy);
        let hard = daily(4, DAY, Tier::Hard);
        let pooled = puzzle(6, Tier::Easy, 900.0);
        let next_day = daily(5, "2026-12-21", Tier::Easy);
        stored(harness, &[easy.clone(), hard.clone(), next_day.clone(), pooled.clone()]).await;
        let again = daily(1, DAY, Tier::Easy);
        assert!(!q!(harness, bg_puzzles_insert(&again)), "{name}: its slot is taken");
        q!(harness, bg_puzzles_retire(&easy.id, 30));
        assert!(q!(harness, bg_puzzles_insert(&again)), "{name}: a retired one is replaced");
        let retired = BgPuzzleRow { retired_at: Some(30), ..easy.clone() };
        assert_eq!(q!(harness, bg_puzzles_of_day(DAY)), [again, retired, hard.clone()], "{name}");
        assert!(q!(harness, bg_puzzles_of_day("2026-12-19")).is_empty(), "{name}");

        for (who, puzzle, at) in
            [(&p1, &hard, 50), (&p1, &easy, 40), (&p1, &next_day, 30), (&p1, &pooled, 30), (&p2, &easy, 30)]
        {
            let row = BgAttemptRow { at, ..attempt(&who.id, puzzle, true, true) };
            q!(harness, bg_puzzle_attempts_insert(&row));
        }
        let dailies = q!(harness, bg_puzzle_dailies_of(&p1.id, DAY));
        let read: Vec<_> =
            dailies.iter().map(|row| (row.puzzle_id.as_str(), row.tier, row.counted, row.at)).collect();
        assert_eq!(
            read,
            [(easy.id.as_str(), Tier::Easy, true, 40), (hard.id.as_str(), Tier::Hard, true, 50)],
            "{name}"
        );
    }

    async fn r9973001_stale_puzzles_are_listed_and_stamped(harness: &StoreHarness) {
        let name = harness.name;
        let mut rows = [
            puzzle(3, Tier::Easy, 700.0),
            puzzle(2, Tier::Hard, 1_900.0),
            puzzle(1, Tier::Easy, 700.0),
            puzzle(4, Tier::Easy, 700.0),
            daily(5, DAY, Tier::Easy),
        ];
        for row in &mut rows[1..] {
            row.puzzle.version = version("before");
        }
        rows[2].puzzle.version = BgPuzzleVersion { catalog: "v-before".to_string(), ..version("now") };
        stored(harness, &rows).await;
        q!(harness, bg_puzzles_retire(&rows[3].id, 30));
        let stale = q!(harness, bg_puzzles_stale(&version("now")));
        assert_eq!(stale, [rows[2].id.clone(), rows[1].id.clone()], "{name}: either half of the version");
        q!(harness, bg_puzzles_stamp(&rows[1].id, &version("now")));
        assert_eq!(q!(harness, bg_puzzles_stale(&version("now"))), [rows[2].id.clone()], "{name}");
        rows[1].puzzle.version = version("now");
        assert_eq!(q!(harness, bg_puzzles_get(&rows[1].id)), Some(rows[1].clone()), "{name}: nothing else");
    }

    async fn r9973002_attempts_and_the_players_row(harness: &StoreHarness) {
        let name = harness.name;
        let [p1, p2] = active_profiles::<2>(harness).await;
        let rows = [puzzle(1, Tier::Easy, 900.0), puzzle(2, Tier::Easy, 900.0)];
        stored(harness, &rows).await;
        let start = BgPuzzleProfile::start(&p1.id, 10);
        assert_eq!(q!(harness, bg_puzzle_profiles_get(&p1.id)), None, "{name}");
        assert_eq!(q!(harness, bg_puzzle_profiles_lock(&start)), start, "{name}");
        let moved = BgPuzzleProfile {
            glicko: Glicko { rating: 1_050.5, deviation: 300.0, volatility: 0.061 },
            rated: 3,
            solved: TierCounts { easy: 1, medium: 2, hard: 3 },
            dailies: TierCounts { easy: 4, medium: 5, hard: 6 },
            streak: 7,
            streak_day: Some(DAY.to_string()),
            updated_at: 11,
            ..start.clone()
        };
        q!(harness, bg_puzzle_profiles_put(&moved));
        assert_eq!(q!(harness, bg_puzzle_profiles_lock(&start)), moved, "{name}: a lock keeps the row");

        assert_eq!(q!(harness, bg_puzzle_attempts_prior(&p1.id, &rows[0].id)), Prior::default(), "{name}");
        q!(harness, bg_puzzle_attempts_insert(&attempt(&p1.id, &rows[0], true, true)));
        for (rated, counted) in [(true, false), (false, true)] {
            let twice = attempt(&p1.id, &rows[0], rated, counted);
            assert!(call!(harness, bg_puzzle_attempts_insert(&twice)).is_err(), "{name}: {rated} {counted}");
        }
        q!(harness, bg_puzzle_attempts_insert(&attempt(&p1.id, &rows[0], false, false)));
        q!(harness, bg_puzzle_attempts_insert(&attempt(&p1.id, &rows[1], true, false)));
        q!(harness, bg_puzzle_attempts_insert(&attempt(&p2.id, &rows[0], true, false)));
        let mut prior = Prior { attempted: true, counted: true, solution_seen: false };
        assert_eq!(q!(harness, bg_puzzle_attempts_prior(&p1.id, &rows[0].id)), prior, "{name}");
        assert_eq!(q!(harness, bg_puzzle_attempts_mark_seen(&p1.id, &rows[0].id)), 2, "{name}");
        prior.solution_seen = true;
        assert_eq!(q!(harness, bg_puzzle_attempts_prior(&p1.id, &rows[0].id)), prior, "{name}");
        for (who, row) in [(&p1, &rows[1]), (&p2, &rows[0])] {
            let other = q!(harness, bg_puzzle_attempts_prior(&who.id, &row.id));
            assert_eq!(other, Prior { attempted: true, ..Prior::default() }, "{name}");
        }

        let glicko = Glicko { rating: 880.25, deviation: 320.0, volatility: 0.0601 };
        q!(harness, bg_puzzles_count_attempt(&rows[0].id, true, &glicko));
        q!(harness, bg_puzzles_count_attempt(&rows[0].id, false, &glicko));
        let counted = q!(harness, bg_puzzles_get(&rows[0].id)).expect("stored");
        assert_eq!((counted.attempts, counted.solves, counted.glicko), (2, 1, glicko), "{name}");
    }

    async fn r9973002_the_purge_empties_old_logs_and_a_deletion_takes_the_rows(harness: &StoreHarness) {
        let name = harness.name;
        let [gone, stays] = active_profiles::<2>(harness).await;
        let row = puzzle(1, Tier::Easy, 900.0);
        stored(harness, std::slice::from_ref(&row)).await;
        for (who, at) in [(&gone, 99), (&stays, 100)] {
            q!(harness, bg_puzzle_profiles_lock(&BgPuzzleProfile::start(&who.id, 10)));
            q!(
                harness,
                bg_puzzle_attempts_insert(&BgAttemptRow { at, ..attempt(&who.id, &row, true, true) })
            );
        }
        assert_eq!(q!(harness, bg_puzzle_attempts_purge_logs(100)), 1, "{name}");
        assert_eq!(q!(harness, bg_puzzle_attempts_purge_logs(100)), 0, "{name}: a second pass");
        let kept = Prior { attempted: true, counted: true, solution_seen: false };
        assert_eq!(q!(harness, bg_puzzle_attempts_prior(&gone.id, &row.id)), kept, "{name}: its row stays");

        assert!(q!(harness, profiles_remove(&gone.id)));
        assert_eq!(q!(harness, bg_puzzle_attempts_prior(&gone.id, &row.id)), Prior::default(), "{name}");
        assert_eq!(q!(harness, bg_puzzle_profiles_get(&gone.id)), None, "{name}");
        assert_eq!(q!(harness, bg_puzzle_attempts_prior(&stays.id, &row.id)), kept, "{name}");
        assert!(q!(harness, bg_puzzles_get(&row.id)).is_some(), "{name}: the puzzle stays");
    }

    async fn r9975001_a_hall_solve_is_kept_once_and_goes_with_its_account(harness: &StoreHarness) {
        let name = harness.name;
        let [gone, stays] = active_profiles::<2>(harness).await;
        assert!(q!(harness, bg_puzzle_hall_solves(&gone.id)).is_empty(), "{name}");
        for (who, puzzle, new) in [
            (&gone, "bg-hof-02", true),
            (&gone, "bg-hof-01", true),
            (&gone, "bg-hof-02", false),
            (&stays, "bg-hof-02", true),
        ] {
            assert_eq!(q!(harness, bg_puzzle_hall_solved(&who.id, puzzle, 10)), new, "{name}: {puzzle}");
        }
        assert_eq!(q!(harness, bg_puzzle_hall_solves(&gone.id)), ["bg-hof-01", "bg-hof-02"], "{name}");
        assert!(q!(harness, profiles_remove(&gone.id)));
        assert!(q!(harness, bg_puzzle_hall_solves(&gone.id)).is_empty(), "{name}");
        assert_eq!(q!(harness, bg_puzzle_hall_solves(&stays.id)), ["bg-hof-02"], "{name}");
    }

    both_stores!(
        r9973000_the_pick_and_the_stock,
        r9973000_a_slot_holds_one_unretired_daily,
        r9973001_stale_puzzles_are_listed_and_stamped,
        r9973002_attempts_and_the_players_row,
        r9973002_the_purge_empties_old_logs_and_a_deletion_takes_the_rows,
        r9975001_a_hall_solve_is_kept_once_and_goes_with_its_account,
    );
}

mod r8984000_own_games {
    //! R8984000: a game a bot token drove the account's seat of is not the account's own, in the record,
    //! the recent opponents, the active people and the replay rows, through both stores.

    use super::*;
    use jackioh_server::bot_api::arena_store::{ArenaMatchRow, ArenaSeat};
    use jackioh_server::bot_api::people_store::{PeopleSeatKind, PeopleSeatRow};
    use jackioh_server::bot_api::store::BotToken;
    use jackioh_server::bot_api::{mint_token, token_hash};
    use jackioh_shared::bot_api::BotScope;
    use jackioh_shared::bot_arena::ArenaKind;

    const MINUTE: i64 = 60_000;

    async fn a_token(harness: &StoreHarness, owner_id: &str, name: &str) -> String {
        let token = BotToken {
            id: id(),
            profile_id: owner_id.to_string(),
            name: name.to_string(),
            token_hash: token_hash(&mint_token()),
            scopes: vec![BotScope::PlayRanked, BotScope::PlayArena],
            created_at: 1_000,
            expires_at: now_ms() + 86_400_000,
            revoked_at: None,
            last_used_at: None,
            last_ip_hash: None,
            standing: "good".to_string(),
        };
        q!(harness, bot_tokens_insert(&token));
        token.id
    }

    /// A match of `seats` in the order they began, `automated` frozen with its loadouts, whose result at
    /// `at` seats `ended` (the seats as it ended, R677).
    async fn a_game(
        harness: &StoreHarness,
        seats: (&str, &str),
        ended: (&str, &str),
        automated: (bool, bool),
        (winner, reason): (Option<&str>, &str),
        at: i64,
    ) -> String {
        let match_id = id();
        a_game_as(harness, &match_id, seats, ended, automated, (winner, reason), at).await;
        match_id
    }

    async fn a_game_as(
        harness: &StoreHarness,
        match_id: &str,
        seats: (&str, &str),
        ended: (&str, &str),
        automated: (bool, bool),
        (winner, reason): (Option<&str>, &str),
        at: i64,
    ) {
        let seat = |automated| Loadout { automated, ..Loadout::defaults() };
        let extra = json!({ "loadouts": j(&(seat(automated.0), seat(automated.1))) });
        let row: MatchRow = from(spread(j(&match_row(match_id, seats.0, seats.1, harness, at)), extra));
        q!(harness, matches_create(&row));
        let result: ResultRow = from(json!({
            "matchId": match_id,
            "players": [ended.0, ended.1],
            "winnerProfileId": winner,
            "reason": reason,
            "turns": 5,
            "endedAt": at,
            "ratingBefore": [1000, 1000],
            "ratingAfter": [1000, 1000],
        }));
        q!(harness, results_insert(&result));
    }

    /// An arena game between two owners' tokens, the row written before its start as the pairing does.
    async fn an_arena_game(
        harness: &StoreHarness,
        (p1, t1): (&str, &str),
        (p2, t2): (&str, &str),
        winner: Option<&str>,
        reason: &str,
        at: i64,
    ) -> String {
        let match_id = id();
        let row = ArenaMatchRow {
            match_id: match_id.clone(),
            kind: ArenaKind::Arena,
            seats: (
                Some(ArenaSeat { token_id: t1.to_string(), owner_id: p1.to_string() }),
                Some(ArenaSeat { token_id: t2.to_string(), owner_id: p2.to_string() }),
            ),
            house_bot_id: None,
            created_at: at,
            finished_at: None,
        };
        q!(
            harness,
            bot_arena_matches_insert(&row, &(p1.to_string(), p2.to_string()), &harness.catalog_version)
        );
        a_game_as(harness, &match_id, (p1, p2), (p1, p2), (true, true), (winner, reason), at).await;
        match_id
    }

    async fn bind(
        harness: &StoreHarness,
        match_id: Option<&str>,
        series_id: Option<&str>,
        profile_id: &str,
        token_id: &str,
    ) {
        q!(
            harness,
            bot_people_seats_insert(&PeopleSeatRow {
                match_id: match_id.map(str::to_string),
                series_id: series_id.map(str::to_string),
                profile_id: profile_id.to_string(),
                token_id: token_id.to_string(),
                kind: PeopleSeatKind::Ranked,
                created_at: 1_000,
            })
        );
    }

    async fn r8984000_the_record_leaves_out_games_a_token_drove(harness: &StoreHarness) {
        let [o, p, other] = active_profiles(harness).await;
        let mine = a_token(harness, &o.id, "mine").await;
        let theirs = a_token(harness, &other.id, "theirs").await;
        let now = harness.now();
        let (o_id, p_id) = (o.id.as_str(), p.id.as_str());
        let off = (false, false);

        // Played by o: a win, a loss, a draw, a win over someone else's bot, and a win after a swap.
        a_game(harness, (o_id, p_id), (o_id, p_id), off, (Some(o_id), "concede"), now).await;
        a_game(harness, (p_id, o_id), (p_id, o_id), off, (Some(p_id), "hero-death"), now).await;
        a_game(harness, (o_id, p_id), (o_id, p_id), off, (None, "match-ceiling"), now).await;
        let x = other.id.as_str();
        let challenge =
            a_game(harness, (x, o_id), (x, o_id), (true, false), (Some(o_id), "concede"), now).await;
        bind(harness, Some(&challenge), None, x, &theirs).await;
        a_game(harness, (o_id, p_id), (p_id, o_id), off, (Some(o_id), "concede"), now).await;

        an_arena_game(harness, (o_id, &mine), (x, &theirs), Some(o_id), "hero-death", now).await;
        an_arena_game(harness, (x, &theirs), (o_id, &mine), None, "match-ceiling", now).await;

        // Bound by match: a loss, and a `fled` each way (a win, and a draw, for o).
        for (seats, winner, reason) in
            [((o_id, p_id), p_id, "hero-death"), ((o_id, p_id), o_id, "fled"), ((p_id, o_id), p_id, "fled")]
        {
            let automated = (seats.0 == o_id, seats.1 == o_id);
            let game = a_game(harness, seats, seats, automated, (Some(winner), reason), now).await;
            bind(harness, Some(&game), None, o_id, &mine).await;
        }
        // A Glitch's swap: the token began in p1 and its result seats it p2.
        let swapped =
            a_game(harness, (o_id, p_id), (p_id, o_id), (true, false), (Some(p_id), "concede"), now).await;
        bind(harness, Some(&swapped), None, o_id, &mine).await;

        // Bound by series: no game of it has a row of its own.
        let first =
            a_game(harness, (o_id, p_id), (o_id, p_id), (true, false), (Some(o_id), "concede"), now).await;
        let second =
            a_game(harness, (p_id, o_id), (p_id, o_id), (false, true), (Some(p_id), "concede"), now).await;
        let games: Vec<Value> = [&first, &second]
            .iter()
            .zip(1..)
            .map(|(match_id, game_no)| {
                json!({
                    "gameNo": game_no, "matchId": match_id, "slots": [0, 0], "first": "p1",
                    "winner": "p1", "reason": "concede",
                })
            })
            .collect();
        let series = super::series::series_row(harness, o_id, p_id, json!({ "games": games }));
        q!(harness, series_create(&series));
        bind(harness, None, Some(&series.id), o_id, &mine).await;

        for (who, record) in [
            (&o, json!({ "wins": 3, "losses": 1, "draws": 1 })),
            (&p, json!({ "wins": 5, "losses": 3, "draws": 2 })),
            (&other, json!({ "wins": 0, "losses": 0, "draws": 0 })),
        ] {
            assert_eq!(j(&q!(harness, results_record_for(&who.id))), record, "{}", harness.name);
        }
    }

    async fn r8984000_recent_opponents_skip_five_arena_games(harness: &StoreHarness) {
        let [o, first, second, other] = active_profiles(harness).await;
        let mine = a_token(harness, &o.id, "mine").await;
        let theirs = a_token(harness, &other.id, "theirs").await;
        let now = harness.now();
        let off = (false, false);
        for (them, ago) in [(&first, 30), (&second, 20)] {
            let seats = (o.id.as_str(), them.id.as_str());
            a_game(harness, seats, seats, off, (Some(&o.id), "concede"), now - ago * MINUTE).await;
        }
        for ago in 1..=5 {
            let at = now - ago * MINUTE;
            an_arena_game(harness, (&o.id, &mine), (&other.id, &theirs), None, "match-ceiling", at).await;
        }

        let faced = vec![second.id.clone(), first.id.clone()];
        assert_eq!(q!(harness, results_recent_opponents(&o.id, 5)), faced, "{}", harness.name);
        assert_eq!(q!(harness, results_recent_opponents(&o.id, 1)), faced[..1], "{}", harness.name);
        assert!(q!(harness, results_recent_opponents(&other.id, 5)).is_empty(), "{}", harness.name);

        // `first` met o as a person, so its own list keeps o: each account's driven games are its own.
        let asked = [o.id.as_str(), other.id.as_str(), first.id.as_str()];
        for limit in [5, 1] {
            let kept = faced[..limit.min(faced.len())].to_vec();
            assert_eq!(
                q!(harness, results_recent_opponents_many(&asked, limit)),
                vec![kept, Vec::new(), vec![o.id.clone()]],
                "{}, limit {limit}",
                harness.name
            );
        }
    }

    async fn r8984000_active_people_skip_an_owner_whose_bot_alone_played(harness: &StoreHarness) {
        let [o, p, other] = active_profiles(harness).await;
        let mine = a_token(harness, &o.id, "mine").await;
        let theirs = a_token(harness, &other.id, "theirs").await;
        let now = harness.now();
        let since = now - 60 * MINUTE;
        an_arena_game(harness, (&o.id, &mine), (&other.id, &theirs), None, "match-ceiling", now).await;
        assert_eq!(q!(harness, results_count_active_humans(since)), 0, "{}", harness.name);

        // The token began in p1; a swap ends it p2. The person it met is active, its owner not.
        let seats = (o.id.as_str(), p.id.as_str());
        a_game(harness, seats, (&p.id, &o.id), (true, false), (Some(&p.id), "concede"), now).await;
        assert_eq!(q!(harness, results_count_active_humans(since)), 1, "{}", harness.name);

        a_game(harness, seats, seats, (false, false), (Some(&o.id), "concede"), now).await;
        assert_eq!(q!(harness, results_count_active_humans(since)), 2, "{}", harness.name);
    }

    async fn r8984000_the_replay_list_carries_the_mark(harness: &StoreHarness) {
        let [o, p] = active_profiles(harness).await;
        let now = harness.now();
        let mut ids = Vec::new();
        for (seats, automated, ago) in
            [((&o, &p), (false, false), 3), ((&o, &p), (true, false), 2), ((&p, &o), (false, true), 1)]
        {
            let at = now - ago * MINUTE;
            let seats = (seats.0.id.as_str(), seats.1.id.as_str());
            let game = a_game(harness, seats, seats, automated, (Some(&o.id), "concede"), at).await;
            q!(harness, matches_append_actions(&[action_row(&game, 1, "p1", "n1", at)]));
            q!(harness, matches_finish(&game, at));
            ids.push(game);
        }
        ids.reverse();

        let listed = q!(harness, replays_list_with_modes(&o.id, 10, None));
        let marks: Vec<(bool, bool)> = listed.iter().map(|row| row.automated).collect();
        assert_eq!(marks, vec![(false, true), (true, false), (false, false)], "{}", harness.name);
        assert_eq!(q!(harness, matches_of_profile(&o.id, 10, None)), listed, "{}", harness.name);
        for (match_id, row) in ids.iter().zip(&listed) {
            let read = must(q!(harness, replays_get(match_id)), "the replay");
            let mode = q!(harness, matches_mode_of(match_id));
            assert_eq!(&ReplayListRow::of(read, mode), row, "{}", harness.name);
        }
    }

    both_stores!(
        r8984000_the_record_leaves_out_games_a_token_drove,
        r8984000_recent_opponents_skip_five_arena_games,
        r8984000_active_people_skip_an_owner_whose_bot_alone_played,
        r8984000_the_replay_list_carries_the_mark,
    );
}

/// Device accounts (migration 0148, #10417).
mod r10417000_device_accounts {
    use super::*;
    use jackioh_server::device_accounts::store::DeviceAccount;

    fn row(n: u32, last_used_at: i64) -> DeviceAccount {
        DeviceAccount {
            profile_id: format!("10417000-0000-4000-8000-{n:012}"),
            key_hash: format!("{n:064x}"),
            created_at: 1_700_000_000_000,
            last_used_at,
        }
    }

    async fn r10417000_a_device_account_is_named_guest_and_found_by_its_hash(harness: &StoreHarness) {
        let first = row(1, 1_700_000_000_000);
        let made = q!(harness, device_accounts_create(&first));
        assert_eq!(made.id, first.profile_id, "{}", harness.name);
        assert_eq!(
            (made.kind, made.status),
            (ProfileKind::Device, ProfileStatus::Pending),
            "{}",
            harness.name
        );
        assert_eq!((made.username().as_str(), made.username_prompted), ("Guest#1", true), "{}", harness.name);
        let person = active_profile(harness, None).await;
        assert!(person.username().starts_with("Player#"), "{}: {}", harness.name, person.username());
        let second = row(2, 1_700_000_000_005);
        assert_eq!(q!(harness, device_accounts_create(&second)).username(), "Guest#2", "{}", harness.name);

        let found = q!(harness, device_accounts_by_hash(&first.key_hash));
        assert_eq!(found, Some(first.clone()), "{}", harness.name);
        assert_eq!(q!(harness, device_accounts_by_hash(&"f".repeat(64))), None, "{}", harness.name);

        let taken = DeviceAccount { key_hash: first.key_hash.clone(), ..row(3, 0) };
        assert!(
            call!(harness, device_accounts_create(&taken)).is_err(),
            "{}: one key, one account",
            harness.name
        );
    }

    async fn r10639000_guest_places_are_kept_read_and_dropped(harness: &StoreHarness) {
        let [first, second] = [row(1, 100), row(2, 100)];
        for account in [&first, &second] {
            q!(harness, device_accounts_create(account));
        }
        let (person, pending) = (active_profile(harness, None).await, active_profile(harness, None).await);
        q!(harness, profiles_set_status(&pending.id, ProfileStatus::Pending));
        let asked: Vec<String> =
            [&person.id, &pending.id, &second.profile_id, &first.profile_id].map(Clone::clone).to_vec();
        let visitors = async || q!(harness, guest_places_visitors(&asked));
        let mut everyone = vec![first.profile_id.clone(), second.profile_id.clone(), pending.id.clone()];
        everyone.sort();
        let found = visitors().await;
        assert_eq!(
            found.keys().cloned().collect::<Vec<_>>(),
            everyone,
            "{}: not the active one",
            harness.name
        );
        assert!(found.values().all(Option::is_none), "{}", harness.name);

        let [home, school] = ["a".repeat(64), "b".repeat(64)];
        for (who, at) in [(&first.profile_id, 10), (&second.profile_id, 10), (&pending.id, 30)] {
            q!(harness, guest_places_keep(who, &home, at));
        }
        q!(harness, guest_places_keep(&first.profile_id, &school, 10));
        let found = visitors().await;
        assert_eq!(found[&first.profile_id].as_deref(), Some(school.as_str()), "{}: the later", harness.name);

        // Not a seated one's, nor one kept since the read the seats are from.
        q!(harness, guest_places_drop(std::slice::from_ref(&first.profile_id), 30));
        let found = visitors().await;
        assert!(found[&first.profile_id].is_some() && found[&pending.id].is_some(), "{}", harness.name);
        assert_eq!(found[&second.profile_id], None, "{}", harness.name);
        q!(harness, guest_places_drop(&[], 31));
        assert!(visitors().await.values().all(Option::is_none), "{}", harness.name);
        assert!(q!(harness, guest_places_visitors(&[person.id])).is_empty(), "{}", harness.name);
    }

    async fn r10417004_a_device_account_is_deleted_only_while_unused(harness: &StoreHarness) {
        let [old, used, newer] = [row(1, 100), row(2, 50), row(3, 200)];
        for account in [&old, &used, &newer] {
            q!(harness, device_accounts_create(account));
        }
        q!(harness, consent_record_age(&old.profile_id, 13, 1));
        let listed = q!(harness, device_accounts_unused(200));
        assert_eq!(listed, [used.profile_id.clone(), old.profile_id.clone()], "{}", harness.name);

        assert!(q!(harness, device_accounts_touch(&used.profile_id, 300)), "{}", harness.name);
        assert!(!q!(harness, device_accounts_delete_unused(&used.profile_id, 200)), "{}", harness.name);
        assert!(q!(harness, device_accounts_delete_unused(&old.profile_id, 200)), "{}", harness.name);
        assert_eq!(q!(harness, profiles_get_by_id(&old.profile_id)), None, "{}", harness.name);
        assert_eq!(q!(harness, device_accounts_by_hash(&old.key_hash)), None, "{}", harness.name);
        assert!(!q!(harness, device_accounts_touch(&old.profile_id, 300)), "{}: it is gone", harness.name);
        assert!(q!(harness, device_accounts_unused(200)).is_empty(), "{}", harness.name);
    }

    both_stores!(
        r10417000_a_device_account_is_named_guest_and_found_by_its_hash,
        r10417004_a_device_account_is_deleted_only_while_unused,
        r10639000_guest_places_are_kept_read_and_dropped,
    );
}
