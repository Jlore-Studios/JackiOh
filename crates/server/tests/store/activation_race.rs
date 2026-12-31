//! Concurrent activations against both stores (R10423000, R10423002): one account once, and an address's last
//! place to one account.

use std::future::Future;
use std::pin::Pin;
use std::task::Poll;

use jackioh_server::db::store::{ActivateInput, Db};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use sqlx::Row;
use sqlx::postgres::PgPool;

use super::contract::{NEW_ACCOUNTS_ENABLED_SQL, seed_cards};
use crate::support::test_app::test_app;

/// One transaction around one store call made outside `store.tx`: begin, call, commit. Answers the
/// call's value or the first error's text; an error drops the transaction, rolling it back.
macro_rules! once {
    ($db:expr, $sub:expr, |$tx:ident| $call:expr) => {
        async {
            let mut $tx = $db.begin($sub).await.map_err(|error| error.to_string())?;
            let value = $call.await.map_err(|error| error.to_string())?;
            $tx.commit().await.map_err(|error| error.to_string())?;
            Ok::<_, String>(value)
        }
        .await
    };
}

/// Every table the migrations create, children first; `cards` is seeded once and kept. The loadout
/// tables (R254) are emptied too, so a hand-written row leaves nothing behind.
const TRUNCATE: &str = "truncate
  public.game_records, public.tutorial_progress, public.player_settings,
  public.rated_games, public.bot_ratings, public.season_ranks, public.seasons,
  public.series, public.results, public.match_actions, public.tickets, public.matches,
  public.trios, public.decks,
  public.loadout_deck_cards, public.loadout_decks, public.loadouts,
  public.collection_grants, public.collection,
  public.account_activations, public.bots, public.profiles, auth.users
  restart identity cascade";

fn database_url() -> Option<String> {
    std::env::var("DATABASE_URL").ok().filter(|url| !url.is_empty())
}

struct Harness {
    name: &'static str,
    db: Db,
    admin: Option<PgPool>,
}

fn clone_db(db: &Db) -> Db {
    match db {
        Db::Pg(pool, keys) => Db::Pg(pool.clone(), keys.clone()),
        Db::Fake(data) => Db::Fake(data.clone()),
    }
}

/// The in-memory end: the fake the server's own tests run on, fresh per case (the reset).
async fn memory_harness() -> Harness {
    let app = test_app().await;
    Harness { name: "fake store (in memory)", db: clone_db(&app.db), admin: None }
}

async fn postgres_harness(url: &str) -> Harness {
    let admin = PgPool::connect(url).await.expect("the admin connection");
    sqlx::raw_sql(jackioh_server::db::kind::query_text(TRUNCATE)).execute(&admin).await.expect("truncate");
    seed_cards(&admin).await;
    // `app.settings` is not truncated, so the pause on new accounts is lifted by hand.
    sqlx::query(NEW_ACCOUNTS_ENABLED_SQL).bind(true).execute(&admin).await.expect("new accounts open");
    let pool = PgPool::connect(url).await.expect("the store's pool");
    Harness {
        name: "postgres store (src/db/pg.rs)",
        db: Db::Pg(pool, super::test_only_engine_keys()),
        admin: Some(admin),
    }
}

async fn harnesses() -> Vec<Harness> {
    let mut all = vec![memory_harness().await];
    if let Some(url) = database_url() {
        all.push(postgres_harness(&url).await);
    }
    all
}

impl Harness {
    /// Provisions the managed-auth identity a profile needs (§9.4: "managed auth provider"): in
    /// Postgres an `auth.users` row, which `profiles.id` references.
    async fn new_user_id(&self, email: &str) -> String {
        let Some(admin) = &self.admin else { return uuid() };
        let rows = sqlx::query(jackioh_server::db::kind::query_text(
            "insert into auth.users (email, email_confirmed_at) values ($1, now()) returning id",
        ))
        .bind(email)
        .fetch_all(admin)
        .await
        .expect("insert the auth user");
        let id: uuid::Uuid =
            rows.first().expect("auth.users insert returned no id").try_get("id").expect("id");
        // Remove 0001's trigger profile row so the contract tests `profiles.create` directly.
        sqlx::query("delete from public.profiles where id = $1")
            .bind(id)
            .execute(admin)
            .await
            .expect("remove the trigger's profile");
        id.to_string()
    }

    async fn close(self) {
        if let Db::Pg(pool, _) = &self.db {
            pool.close().await;
        }
        if let Some(admin) = &self.admin {
            admin.close().await;
        }
    }
}

/// uuids, because the Postgres store types every id column as `uuid`.
fn uuid() -> String {
    uuid::Uuid::new_v4().to_string()
}

fn must<T>(value: Option<T>, what: &str) -> T {
    value.unwrap_or_else(|| panic!("expected {what}"))
}

fn de<T: DeserializeOwned>(value: Value) -> T {
    serde_json::from_value(value.clone()).unwrap_or_else(|error| panic!("{error}: {value}"))
}

fn js<T: Serialize>(value: &T) -> Value {
    serde_json::to_value(value).expect("a store row serializes")
}

fn now_ms() -> i64 {
    (time::OffsetDateTime::now_utc().unix_timestamp_nanos() / 1_000_000) as i64
}

/// Every future started before any is awaited; the answers in order.
async fn join_all<F: Future>(futures: Vec<F>) -> Vec<F::Output> {
    let mut futures: Vec<Pin<Box<F>>> = futures.into_iter().map(Box::pin).collect();
    let mut outputs: Vec<Option<F::Output>> = futures.iter().map(|_| None).collect();
    std::future::poll_fn(|cx| {
        let mut pending = false;
        for (future, output) in futures.iter_mut().zip(outputs.iter_mut()) {
            if output.is_none() {
                match future.as_mut().poll(cx) {
                    Poll::Ready(value) => *output = Some(value),
                    Poll::Pending => pending = true,
                }
            }
        }
        if pending { Poll::Pending } else { Poll::Ready(()) }
    })
    .await;
    outputs.into_iter().map(|output| output.expect("every future finished")).collect()
}

/// Pending, with a verified email (the harness default).
async fn pending_profile(h: &Harness) -> String {
    let email = format!("{}@example.test", uuid());
    let user_id = h.new_user_id(&email).await;
    let existing = once!(h.db, Some(user_id.as_str()), |tx| tx.profiles_get_by_user_id(&user_id))
        .expect("profiles.getByUserId");
    if let Some(profile) = existing {
        return js(&profile)["id"].as_str().expect("a profile id").to_string();
    }
    let input = json!({ "userId": user_id, "email": email, "rating": 1000, "at": now_ms() });
    let created = once!(h.db, Some(user_id.as_str()), |tx| tx.profiles_create(&de(input.clone())))
        .expect("profiles.create");
    js(&created)["id"].as_str().expect("a profile id").to_string()
}

async fn status_of(h: &Harness, profile_id: &str) -> String {
    let profile =
        once!(h.db, Some(profile_id), |tx| tx.profiles_get_by_id(profile_id)).expect("profiles.getById");
    js(&must(profile, "the profile"))["status"].as_str().unwrap_or_default().to_string()
}

const PER_ADDRESS: i32 = 4;

async fn activate(h: &Harness, profile_id: &str, ip_hash: &str) -> String {
    let input = ActivateInput {
        profile_id: profile_id.to_string(),
        ip_hash: ip_hash.to_string(),
        per_hour: PER_ADDRESS,
        per_day: PER_ADDRESS * 2,
    };
    let result = once!(h.db, Some(profile_id), |tx| tx.activate(&input)).expect("activate");
    js(&result).as_str().unwrap_or_default().to_string()
}

fn count(results: &[String], wanted: &str) -> usize {
    results.iter().filter(|result| *result == wanted).count()
}

/// The rows logged for `ip_hash`.
async fn logged(h: &Harness, ip_hash: &str) -> i64 {
    let clusters = once!(h.db, None, |tx| tx.activations_clusters(0)).expect("activations.clusters");
    clusters.into_iter().find(|row| row.ip_hash == ip_hash).map_or(0, |row| row.activations)
}

#[tokio::test]
async fn r10423000_one_account_activated_many_times_at_once_is_activated_and_granted_once() {
    for h in harnesses().await {
        let profile = pending_profile(&h).await;
        let results = join_all((0..4).map(|_| activate(&h, &profile, "ip-race")).collect()).await;
        assert_eq!(
            (count(&results, "ok"), count(&results, "not_pending")),
            (1, 3),
            "{}: {results:?}",
            h.name
        );
        assert_eq!(status_of(&h, &profile).await, "active", "{}", h.name);
        assert_eq!(logged(&h, "ip-race").await, 1, "{}", h.name);
        let grants =
            once!(h.db, Some(profile.as_str()), |tx| tx.collection_get(&profile)).expect("collection");
        assert!(grants.iter().all(|entry| entry.quantity == 1), "{}: {grants:?}", h.name);
        h.close().await;
    }
}

#[tokio::test]
async fn r10423002_accounts_racing_for_an_addresss_last_places_never_pass_its_limit() {
    for h in harnesses().await {
        let ip_hash = format!("ip-class-{}", uuid());
        let mut burst = Vec::new();
        for _ in 0..PER_ADDRESS + 6 {
            burst.push(pending_profile(&h).await);
        }
        let results = join_all(burst.iter().map(|profile| activate(&h, profile, &ip_hash)).collect()).await;
        assert_eq!(count(&results, "ok"), PER_ADDRESS as usize, "{}: {results:?}", h.name);
        assert_eq!(count(&results, "rate_limited_ip"), 6, "{}: {results:?}", h.name);
        assert_eq!(logged(&h, &ip_hash).await, i64::from(PER_ADDRESS), "{}", h.name);
        for (profile, result) in burst.iter().zip(&results) {
            let expected = if result == "ok" { "active" } else { "pending" };
            assert_eq!(status_of(&h, profile).await, expected, "{}", h.name);
        }
        h.close().await;
    }
}
