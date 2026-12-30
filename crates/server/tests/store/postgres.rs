//! Postgres store tests (`Db::Pg`, `src/db/pg.rs`, §9.4, §9.5).

use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::pin::Pin;
use std::task::Poll;

use jackioh_server::battlegrounds::ranked_store::BgTicketRow;
use jackioh_server::config::{STARTER_CARDS, USERNAME_DEFAULT_BASE};
use jackioh_server::db::store::{Db, MatchActionRow, Tx, UsernameClaim, UsernameClaimOutcome};
use jackioh_server::username::username_key;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use sqlx::Row;
use sqlx::postgres::{PgPool, PgPoolOptions};

use super::contract::{CATALOG_VERSION, playable_ids, seed_cards};

/// One store call in its own transaction.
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

// The fixture catalog and the database setup

/// The fixture catalog is `contract.rs`'s.
const DECK_SIZE: usize = jackioh_engine::config::DECK_SIZE as usize;

/// R1310000: the fixture's starter cards (R111's launch grant).
fn starter_count() -> usize {
    playable_ids().iter().filter(|id| STARTER_CARDS.contains(&id.as_str())).count()
}

const TRUNCATE: &str = "truncate
  public.series, public.results, public.match_actions, public.tickets, public.matches,
  public.trios, public.decks,
  public.loadout_deck_cards, public.loadout_decks, public.loadouts,
  public.collection_grants, public.collection,
  public.battlegrounds_lobbies, public.battlegrounds_games, public.battlegrounds_ratings,
  public.battlegrounds_tickets, public.battlegrounds_card_totals, public.battlegrounds_published_stats,
  public.code_attempts, public.invite_codes, public.profiles, auth.users
  restart identity cascade";

fn database_url() -> Option<String> {
    std::env::var("DATABASE_URL").ok().filter(|url| !url.is_empty())
}

// Small helpers

fn uuid() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// An id as a `uuid`: sqlx binds a `String` as `text`, which `uuid = text` refuses.
fn uid(id: &str) -> uuid::Uuid {
    uuid::Uuid::parse_str(id).unwrap_or_else(|error| panic!("{id:?} is not a uuid: {error}"))
}

fn deck_of(slot: usize) -> Vec<String> {
    playable_ids()[slot * DECK_SIZE..slot * DECK_SIZE + DECK_SIZE].to_vec()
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

fn assert_refused<T>(result: Result<T, String>, wanted: &str) {
    match result {
        Ok(_) => panic!("expected a refusal matching {wanted:?}, but the call succeeded"),
        Err(error) => assert!(error.contains(wanted), "expected {wanted:?} in {error:?}"),
    }
}

/// Starts every future before awaiting any.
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

/// Records each `public.code_attempts` row's `current_user` and `auth.uid()`.
const PROBE_SETUP: &str = "
create schema if not exists probe;
create table if not exists probe.session_log (
  who text not null, role_setting text, uid uuid, ip_hash text, at timestamptz not null default now());
create or replace function probe.record_session() returns trigger
language plpgsql as $$
begin
  insert into probe.session_log (who, role_setting, uid, ip_hash)
  values (current_user, current_setting('role', true), auth.uid(), new.ip_hash);
  return new;
end $$;
drop trigger if exists code_attempts_session_probe on public.code_attempts;
create trigger code_attempts_session_probe after insert on public.code_attempts
  for each row execute function probe.record_session();
grant usage on schema probe to service_role;
grant insert on probe.session_log to service_role;
";

const PROBE_TEARDOWN: &str = "
drop trigger if exists code_attempts_session_probe on public.code_attempts;
drop schema if exists probe cascade;
";

#[derive(Debug)]
struct ProbeRow {
    who: String,
    role_setting: Option<String>,
    uid: Option<String>,
}

/// Each case stands alone.
struct Ctx {
    url: String,
    admin: PgPool,
    pool: PgPool,
    db: Db,
}

async fn setup() -> Option<Ctx> {
    let url = database_url()?;
    let admin = PgPool::connect(&url).await.expect("the admin connection");
    sqlx::raw_sql(jackioh_server::db::kind::query_text(TRUNCATE)).execute(&admin).await.expect("truncate");
    seed_cards(&admin).await;
    crate::store::contract::seed_starter_cards(&admin).await;
    sqlx::raw_sql(jackioh_server::db::kind::query_text(PROBE_SETUP))
        .execute(&admin)
        .await
        .expect("the session probe");
    sqlx::raw_sql("truncate probe.session_log").execute(&admin).await.expect("truncate the probe");
    // One pooled connection, so "the role and the claim do not leak" is measured on the SAME
    // connection, not a lucky second one.
    let pool = PgPoolOptions::new().max_connections(1).connect(&url).await.expect("the store's pool");
    let db = Db::Pg(pool.clone(), super::test_only_engine_keys());
    Some(Ctx { url, admin, pool, db })
}

impl Ctx {
    async fn finish(self) {
        self.pool.close().await;
        sqlx::raw_sql(PROBE_TEARDOWN).execute(&self.admin).await.expect("drop the probe");
        self.admin.close().await;
    }

    /// A store over its own pool of `max` connections, for calls at once.
    async fn racing(&self, max: u32) -> PgPool {
        PgPoolOptions::new().max_connections(max).connect(&self.url).await.expect("the racing pool")
    }

    async fn probe_rows(&self) -> Vec<ProbeRow> {
        let rows = sqlx::query("select who, role_setting, uid from probe.session_log order by at, who")
            .fetch_all(&self.admin)
            .await
            .expect("read the probe");
        rows.iter()
            .map(|row| ProbeRow {
                who: row.try_get("who").expect("who"),
                role_setting: row.try_get("role_setting").expect("role_setting"),
                uid: row.try_get::<Option<uuid::Uuid>, _>("uid").expect("uid").map(|id| id.to_string()),
            })
            .collect()
    }

    /// Each probed row's `auth.uid()`, by `ip_hash`, which names the call.
    async fn probe_uids_by_ip(&self) -> BTreeMap<String, Option<String>> {
        let rows = sqlx::query("select ip_hash, uid from probe.session_log")
            .fetch_all(&self.admin)
            .await
            .expect("read the probe");
        rows.iter()
            .map(|row| {
                let ip: String = row.try_get("ip_hash").expect("ip_hash");
                let uid = row.try_get::<Option<uuid::Uuid>, _>("uid").expect("uid").map(|id| id.to_string());
                (ip, uid)
            })
            .collect()
    }

    /// A signed-up, email-verified identity and its profile (0001's trigger).
    async fn sign_up(&self) -> String {
        self.sign_up_as(&format!("{}@example.test", uuid())).await
    }

    async fn sign_up_as(&self, email: &str) -> String {
        let rows = sqlx::query(jackioh_server::db::kind::query_text(
            "insert into auth.users (email, email_confirmed_at) values ($1, now()) returning id",
        ))
        .bind(email)
        .fetch_all(&self.admin)
        .await
        .expect("insert the auth user");
        let id = must(rows.first(), "the new auth user id")
            .try_get::<uuid::Uuid, _>("id")
            .expect("the new auth user id");
        id.to_string()
    }

    async fn active_profile(&self) -> String {
        let user_id = self.sign_up().await;
        once!(self.db, Some(user_id.as_str()), |tx| tx.profiles_set_status(&user_id, de(json!("active"))))
            .expect("profiles.setStatus");
        user_id
    }
}

fn attempt(profile_id: Option<&str>, ip_hash: &str, result: &str, reason: &str, at: i64) -> Value {
    json!({ "profileId": profile_id, "ipHash": ip_hash, "result": result, "reason": reason, "at": at })
}

async fn log_attempt(db: &Db, attempt: Value) {
    let profile = attempt["profileId"].as_str().map(str::to_string);
    once!(db, profile.as_deref(), |tx| tx.codes_log_attempt(&de(attempt.clone()))).expect("codes.logAttempt");
}

/// `Store.redeem`: one of `app.redeem_invite_code`'s seven strings.
async fn redeem(db: &Db, profile_id: &str, code_hash: Option<&str>, ip_hash: &str) -> Value {
    let input = json!({ "profileId": profile_id, "codeHash": code_hash, "ipHash": ip_hash });
    js(&once!(db, Some(profile_id), |tx| tx.redeem(&de(input.clone()))).expect("redeem"))
}

async fn profile(db: &Db, profile_id: &str) -> Value {
    js(&must(
        once!(db, Some(profile_id), |tx| tx.profiles_get_by_id(profile_id)).expect("profiles.getById"),
        "the profile",
    ))
}

async fn code_by_hash(db: &Db, code_hash: &str) -> Value {
    js(&must(once!(db, None, |tx| tx.codes_find_by_hash(code_hash)).expect("codes.findByHash"), "the code"))
}

fn clocks(now: i64) -> Value {
    json!({ "turnDeadline": null, "promptDeadline": null, "graceDeadline": { "p1": null, "p2": null }, "ceilingAt": now + 1000 })
}

fn match_row(id: &str, seed: &str, p1: &str, p2: &str, now: i64) -> Value {
    json!({
        "id": id,
        "seed": seed,
        "players": [p1, p2],
        "decks": [deck_of(0), deck_of(1)],
        "catalogVersion": CATALOG_VERSION,
        "status": "live",
        "createdAt": now,
        "finishedAt": null,
        "clocks": clocks(now),
    })
}

async fn create_match(db: &Db, row: Value) {
    once!(db, None, |tx| tx.matches_create(&de(row.clone()))).expect("matches.create");
}

// SET LOCAL outside a transaction, which bit this project before

mod the_acting_role {
    use super::*;

    /// `current_user` and the `role` setting inside a store transaction.
    fn acting() -> (&'static str, &'static str) {
        if crate::store::on_amplify() { ("amplify_admin", "none") } else { ("service_role", "service_role") }
    }

    #[tokio::test]
    async fn runs_its_statements_as_service_role_with_auth_uid_set_to_the_profile_in_hand() {
        let Some(ctx) = setup().await else { return };
        let user_id = ctx.sign_up().await;
        log_attempt(&ctx.db, attempt(Some(user_id.as_str()), "ip-1", "rejected", "missing", now_ms())).await;

        let rows = ctx.probe_rows().await;
        assert_eq!(rows.len(), 1);
        // The connection is made as the migration owner; not one statement runs as it.
        let (who, role) = acting();
        assert_eq!(rows[0].who, who);
        assert_eq!(rows[0].role_setting.as_deref(), Some(role));
        // `app.current_profile_id()` is `auth.uid()`, which every RLS policy in 0002-0004 reads.
        assert_eq!(rows[0].uid.as_deref(), Some(user_id.as_str()));
        ctx.finish().await;
    }

    #[tokio::test]
    async fn does_not_leak_the_role_or_the_claim_into_the_next_transaction_on_the_same_connection() {
        let Some(ctx) = setup().await else { return };
        let user_id = ctx.sign_up().await;
        let at = now_ms();
        log_attempt(&ctx.db, attempt(Some(user_id.as_str()), "ip-1", "ok", "redeemed", at)).await;
        // Pool size 1: SET LOCAL undone at commit so next transaction starts fresh.
        log_attempt(&ctx.db, attempt(None, "ip-2", "rejected", "missing", at)).await;

        let rows = ctx.probe_rows().await;
        assert_eq!(rows.len(), 2);
        let uids: Vec<Option<String>> = rows.iter().map(|row| row.uid.clone()).collect();
        assert_eq!(uids, vec![Some(user_id.clone()), None]);
        assert!(rows.iter().all(|row| row.who == acting().0));
        ctx.finish().await;
    }

    #[tokio::test]
    async fn stamps_each_statements_own_subject_inside_one_transaction() {
        let Some(ctx) = setup().await else { return };
        let (a, b) = (ctx.sign_up().await, ctx.sign_up().await);
        let at = now_ms();
        {
            let mut tx = ctx.db.begin(None).await.expect("store.tx");
            tx.codes_log_attempt(&de(attempt(Some(a.as_str()), "ip", "rejected", "x", at)))
                .await
                .expect("logAttempt a");
            tx.codes_log_attempt(&de(attempt(Some(b.as_str()), "ip", "rejected", "x", at)))
                .await
                .expect("logAttempt b");
            tx.commit().await.expect("commit");
        }
        let rows = ctx.probe_rows().await;
        assert_eq!(rows.len(), 2);
        // `auth.uid()` follows each statement's profile, not whoever opened the transaction.
        let uids: BTreeSet<Option<String>> = rows.iter().map(|row| row.uid.clone()).collect();
        assert_eq!(uids, BTreeSet::from([Some(a.clone()), Some(b.clone())]));
        assert!(rows.iter().all(|row| row.who == acting().0));
        ctx.finish().await;
    }

    /// `run_as` stamps a subject only when it differs from the transaction's, back included.
    #[tokio::test]
    async fn stamps_a_methods_subject_only_when_it_changes_and_again_when_it_changes_back() {
        let Some(ctx) = setup().await else { return };
        let (a, b) = (ctx.sign_up().await, ctx.sign_up().await);
        let at = now_ms();
        {
            let mut tx = ctx.db.begin(Some(a.as_str())).await.expect("store.tx");
            for (profile, ip) in [
                (Some(a.as_str()), "ip-a1"),
                (Some(a.as_str()), "ip-a2"),
                (Some(b.as_str()), "ip-b"),
                (Some(a.as_str()), "ip-a3"),
                (None, "ip-none"),
            ] {
                tx.codes_log_attempt(&de(attempt(profile, ip, "rejected", "x", at)))
                    .await
                    .expect("logAttempt");
            }
            tx.commit().await.expect("commit");
        }
        let uids = ctx.probe_uids_by_ip().await;
        assert_eq!(
            uids,
            BTreeMap::from([
                ("ip-a1".to_string(), Some(a.clone())),
                ("ip-a2".to_string(), Some(a.clone())),
                ("ip-b".to_string(), Some(b.clone())),
                ("ip-a3".to_string(), Some(a.clone())),
                ("ip-none".to_string(), None),
            ])
        );
        let rows = ctx.probe_rows().await;
        assert_eq!(rows.len(), 5);
        assert!(rows.iter().all(|row| row.who == acting().0));
        ctx.finish().await;
    }

    #[tokio::test]
    async fn a_subject_that_is_no_uuid_is_bound_never_written_into_the_statement() {
        let Some(ctx) = setup().await else { return };
        let subject = "x'); select 1; --";
        {
            let mut tx = ctx.db.begin(Some(subject)).await.expect("store.tx");
            let Tx::Pg(t) = &mut tx else {
                panic!("the Postgres store opens a Postgres transaction");
            };
            let row =
                sqlx::query("select current_setting($1, true) as sub, current_setting('role', true) as role")
                    .bind(jackioh_server::db::kind::current().subject_setting())
                    .fetch_one(&mut **t)
                    .await
                    .expect("read the session");
            assert_eq!(row.try_get::<String, _>("sub").expect("sub"), subject);
            assert_eq!(row.try_get::<String, _>("role").expect("role"), acting().1);
            // Dropped uncommitted: rolled back.
        }
        ctx.finish().await;
    }

    #[tokio::test]
    async fn acts_inside_one_transaction_per_call_a_failed_write_leaves_nothing_behind() {
        let Some(ctx) = setup().await else { return };
        let user_id = ctx.sign_up().await;
        // `profiles.current_match_id` references `public.matches`, so this raises.
        let missing = uuid();
        let refused = once!(ctx.db, Some(user_id.as_str()), |tx| tx
            .profiles_set_in_match(&user_id, Some(missing.as_str())));
        assert!(refused.is_err(), "setInMatch to a match that does not exist must fail");
        let rows = sqlx::query("select current_match_id from public.profiles where id = $1")
            .bind(uid(&user_id))
            .fetch_all(&ctx.admin)
            .await
            .expect("read the profile");
        let current: Option<uuid::Uuid> =
            must(rows.first(), "the profile row").try_get("current_match_id").expect("current_match_id");
        assert_eq!(current, None);
        // The connection is still usable: no failed transaction is left.
        let again =
            once!(ctx.db, Some(user_id.as_str()), |tx| tx.profiles_get_by_id(&user_id)).expect("getById");
        assert!(again.is_some());
        ctx.finish().await;
    }
}

// Migration 0001's signup trigger and R111's launch-grant trigger

mod triggers_the_application_never_sees {
    use super::*;

    #[tokio::test]
    async fn provisions_a_pending_profile_for_a_new_auth_user_0001_on_auth_user_created() {
        let Some(ctx) = setup().await else { return };
        let user_id = ctx.sign_up().await;
        let found = once!(ctx.db, Some(user_id.as_str()), |tx| tx.profiles_get_by_user_id(&user_id))
            .expect("profiles.getByUserId");
        let profile = js(&must(found, "the auto-provisioned profile"));
        assert_eq!(profile["status"], "pending");
        assert_eq!(profile["id"], user_id.as_str());
        assert_eq!(profile["rating"].as_f64(), Some(1000.0));
        ctx.finish().await;
    }

    #[tokio::test]
    async fn r111_the_launch_grant_writes_both_ledger_tables_through_app_grant_cards() {
        let Some(ctx) = setup().await else { return };
        let user_id = ctx.sign_up().await;
        once!(ctx.db, Some(user_id.as_str()), |tx| tx.profiles_set_status(&user_id, de(json!("active"))))
            .expect("profiles.setStatus");

        let owned =
            once!(ctx.db, Some(user_id.as_str()), |tx| tx.collection_get(&user_id)).expect("collection.get");
        // R1310000: the fixture's starter cards.
        assert_eq!(owned.len(), starter_count());

        let rows = sqlx::query(
            "select count(*)::text as n, min(reason) as reason
           from public.collection_grants where profile_id = $1 group by reason",
        )
        .bind(uid(&user_id))
        .fetch_all(&ctx.admin)
        .await
        .expect("read the grants");
        assert_eq!(rows.len(), 1);
        let reason: String = rows[0].try_get("reason").expect("reason");
        let n: String = rows[0].try_get("n").expect("n");
        assert_eq!(reason, "launch");
        assert_eq!(n.parse::<usize>().expect("a count"), starter_count());
        ctx.finish().await;
    }
}

// SPEC §9.4's redemption, one database transaction

mod app_redeem_invite_code {
    use super::*;

    async fn mint(db: &Db, max_uses: i64, expires_at: Option<i64>, revoked: bool) -> Value {
        let code = json!({
            "id": uuid(),
            "codeHash": format!("hash-{}", uuid()),
            "maxUses": max_uses,
            "uses": 0,
            "revoked": revoked,
            "expiresAt": expires_at,
            "createdAt": now_ms(),
        });
        once!(db, None, |tx| tx.codes_insert(&de(code.clone()))).expect("codes.insert");
        code
    }

    fn hash_of(code: &Value) -> String {
        code["codeHash"].as_str().expect("a code hash").to_string()
    }

    #[tokio::test]
    async fn flips_pending_to_active_and_consumes_one_use_in_one_call() {
        let Some(ctx) = setup().await else { return };
        let user_id = ctx.sign_up().await;
        let code = mint(&ctx.db, 1, None, false).await;

        assert_eq!(redeem(&ctx.db, &user_id, Some(hash_of(&code).as_str()), "ip").await, "ok");

        assert_eq!(profile(&ctx.db, &user_id).await["status"], "active");
        assert_eq!(code_by_hash(&ctx.db, &hash_of(&code)).await["uses"].as_i64(), Some(1));
        // §9.4 step 4, and R111's trigger: both ledgers written, the starter cards (R1310000).
        let owned =
            once!(ctx.db, Some(user_id.as_str()), |tx| tx.collection_get(&user_id)).expect("collection.get");
        assert_eq!(owned.len(), starter_count());
        ctx.finish().await;
    }

    #[tokio::test]
    async fn gives_missing_expired_revoked_and_exhausted_codes_the_same_answer() {
        let Some(ctx) = setup().await else { return };
        let expired = mint(&ctx.db, 1, Some(now_ms() - 60_000), false).await;
        let revoked = mint(&ctx.db, 1, None, true).await;
        let exhausted = mint(&ctx.db, 1, None, false).await;
        let exhausted_id = exhausted["id"].as_str().expect("an id").to_string();
        once!(ctx.db, None, |tx| tx.codes_claim(&exhausted_id, now_ms())).expect("codes.claim");

        for code_hash in
            ["no-such-hash".to_string(), hash_of(&expired), hash_of(&revoked), hash_of(&exhausted)]
        {
            let user_id = ctx.sign_up().await;
            assert_eq!(
                redeem(&ctx.db, &user_id, Some(code_hash.as_str()), "ip").await,
                "invalid_code",
                "{code_hash}"
            );
            assert_eq!(profile(&ctx.db, &user_id).await["status"], "pending");
        }
        ctx.finish().await;
    }

    #[tokio::test]
    async fn refuses_an_account_that_is_not_pending_and_one_with_an_unverified_email() {
        let Some(ctx) = setup().await else { return };
        let code = mint(&ctx.db, 5, None, false).await;

        let active = ctx.active_profile().await;
        assert_eq!(redeem(&ctx.db, &active, Some(hash_of(&code).as_str()), "ip").await, "not_pending");

        let unverified = ctx.sign_up().await;
        sqlx::query(jackioh_server::db::kind::query_text(
            "update auth.users set email_confirmed_at = null where id = $1",
        ))
        .bind(uid(&unverified))
        .execute(&ctx.admin)
        .await
        .expect("unverify the email");
        assert_eq!(
            redeem(&ctx.db, &unverified, Some(hash_of(&code).as_str()), "ip").await,
            "email_unverified"
        );
        ctx.finish().await;
    }

    /// §9.4 step 2.
    #[tokio::test]
    async fn rate_limits_a_profile_past_5_attempts_in_the_hour() {
        let Some(ctx) = setup().await else { return };
        let user_id = ctx.sign_up().await;
        let code = mint(&ctx.db, 99, None, false).await;
        for _ in 0..6 {
            log_attempt(&ctx.db, attempt(Some(user_id.as_str()), "ip", "rejected", "missing", now_ms()))
                .await;
        }
        assert_eq!(
            redeem(&ctx.db, &user_id, Some(hash_of(&code).as_str()), "ip").await,
            "rate_limited_profile"
        );
        ctx.finish().await;
    }

    /// §9.4 step 4.
    #[tokio::test]
    async fn logs_the_attempt_either_way() {
        let Some(ctx) = setup().await else { return };
        let user_id = ctx.sign_up().await;
        redeem(&ctx.db, &user_id, Some("no-such-hash"), "ip-1").await;
        let since = now_ms() - 60_000;
        let by_profile = once!(ctx.db, Some(user_id.as_str()), |tx| tx
            .codes_count_attempts_by_profile(&user_id, since))
        .expect("codes.countAttemptsByProfile");
        assert_eq!(by_profile, 1);
        ctx.finish().await;
    }
}

// app.upsert_deck / app.upsert_trio: the SQL is stricter than the port, on purpose

mod r250_r252_app_upsert_deck_and_app_upsert_trio {
    use super::*;

    /// Five fixture cards; `over` replaces any of its fields.
    fn deck(profile_id: &str, over: Value) -> Value {
        let at = now_ms();
        let mut deck = json!({
            "id": uuid(),
            "profileId": profile_id,
            "name": "Aggro",
            "cards": deck_of(0)[..5].to_vec(),
            "portrait": null,
            "catalogVersion": CATALOG_VERSION,
            "createdAt": at,
            "updatedAt": at,
        });
        if let (Some(fields), Some(base)) = (over.as_object(), deck.as_object_mut()) {
            for (key, value) in fields {
                base.insert(key.clone(), value.clone());
            }
        }
        deck
    }

    /// `decks.upsert` in its own transaction.
    async fn upsert(db: &Db, deck: Value, cap: i64) -> Result<Value, String> {
        let profile_id = deck["profileId"].as_str().unwrap_or_default().to_string();
        once!(db, Some(profile_id.as_str()), |tx| tx.decks_upsert(&de(deck.clone()), cap))
            .map(|outcome| js(&outcome))
    }

    async fn listed(db: &Db, profile_id: &str) -> Vec<Value> {
        let decks = once!(db, Some(profile_id), |tx| tx.decks_list(profile_id)).expect("decks.list");
        decks.iter().map(js).collect()
    }

    /// Concurrent creates checked under lock on profile.
    #[tokio::test]
    async fn r250_lets_exactly_as_many_concurrent_creates_through_as_the_cap_has_room_for() {
        let Some(ctx) = setup().await else { return };
        let profile_id = ctx.active_profile().await;
        let racing_pool = ctx.racing(6).await;
        let racing = Db::Pg(racing_pool.clone(), super::super::test_only_engine_keys());
        upsert(&racing, deck(&profile_id, json!({})), 3).await.expect("the first create");
        upsert(&racing, deck(&profile_id, json!({})), 3).await.expect("the second create");
        let outcomes =
            join_all((0..6).map(|_| upsert(&racing, deck(&profile_id, json!({})), 3)).collect()).await;
        racing_pool.close().await;

        let outcomes: Vec<Value> =
            outcomes.into_iter().map(|outcome| outcome.expect("decks.upsert")).collect();
        assert_eq!(outcomes.iter().filter(|outcome| **outcome == "created").count(), 1);
        assert_eq!(outcomes.iter().filter(|outcome| **outcome == "limit").count(), 5);
        assert_eq!(listed(&ctx.db, &profile_id).await.len(), 3);
        ctx.finish().await;
    }

    /// R256: a retried save, sent twice at once.
    #[tokio::test]
    async fn r256_turns_two_simultaneous_saves_of_one_new_id_into_one_create_and_one_update() {
        let Some(ctx) = setup().await else { return };
        let profile_id = ctx.active_profile().await;
        let racing_pool = ctx.racing(2).await;
        let racing = Db::Pg(racing_pool.clone(), super::super::test_only_engine_keys());
        let draft = deck(&profile_id, json!({}));
        let (first, second) =
            tokio::join!(upsert(&racing, draft.clone(), 10), upsert(&racing, draft.clone(), 10));
        racing_pool.close().await;

        let mut outcomes = vec![
            first.expect("decks.upsert").as_str().unwrap_or_default().to_string(),
            second.expect("decks.upsert").as_str().unwrap_or_default().to_string(),
        ];
        outcomes.sort();
        assert_eq!(outcomes, vec!["created", "updated"]);
        assert_eq!(listed(&ctx.db, &profile_id).await.len(), 1);
        ctx.finish().await;
    }

    /// 0007's `max_saved_decks`.
    #[tokio::test]
    async fn r250_applies_app_settings_cap_when_the_callers_is_larger() {
        let Some(ctx) = setup().await else { return };
        let profile_id = ctx.active_profile().await;
        sqlx::raw_sql("update app.settings set value = to_jsonb(2) where key = 'max_saved_decks'")
            .execute(&ctx.admin)
            .await
            .expect("lower the cap");
        let mut outcomes = Vec::new();
        for _ in 0..3 {
            outcomes.push(upsert(&ctx.db, deck(&profile_id, json!({})), 10).await);
        }
        sqlx::raw_sql("update app.settings set value = to_jsonb(10) where key = 'max_saved_decks'")
            .execute(&ctx.admin)
            .await
            .expect("restore the cap");

        let outcomes: Vec<Value> =
            outcomes.into_iter().map(|outcome| outcome.expect("decks.upsert")).collect();
        assert_eq!(outcomes, vec![json!("created"), json!("created"), json!("limit")]);
        ctx.finish().await;
    }

    /// KNOWN DIVERGENCES (deck and trio strictness): refused here, accepted by the fake.
    #[tokio::test]
    async fn r250_refuses_a_deck_the_servers_d1_d2_and_d4_would_have_refused() {
        let Some(ctx) = setup().await else { return };
        let profile_id = ctx.active_profile().await;
        let mut oversized = deck_of(0);
        oversized.push("core-061".to_string());
        assert_refused(
            upsert(&ctx.db, deck(&profile_id, json!({ "cards": oversized })), 10).await,
            "deck: D2",
        );
        assert_refused(
            upsert(&ctx.db, deck(&profile_id, json!({ "cards": ["core-001", "core-001"] })), 10).await,
            "deck: D4",
        );
        assert_refused(
            upsert(&ctx.db, deck(&profile_id, json!({ "name": "   " })), 10).await,
            "needs a name",
        );
        assert_refused(
            upsert(&ctx.db, deck(&profile_id, json!({ "name": "x".repeat(41) })), 10).await,
            "at most 40",
        );
        assert_eq!(listed(&ctx.db, &profile_id).await, Vec::<Value>::new());
        ctx.finish().await;
    }

    /// §9.4's gate.
    #[tokio::test]
    async fn r250_refuses_a_deck_or_a_trio_for_a_profile_that_is_not_active() {
        let Some(ctx) = setup().await else { return };
        let pending = ctx.sign_up().await;
        assert_refused(upsert(&ctx.db, deck(&pending, json!({})), 10).await, "not active");
        let at = now_ms();
        let trio = json!({
            "id": uuid(), "profileId": pending, "name": "Ladder", "deckIds": [null, null, null],
            "createdAt": at, "updatedAt": at,
        });
        assert_refused(
            once!(ctx.db, Some(pending.as_str()), |tx| tx.trios_upsert(&de(trio.clone()), 5))
                .map(|outcome| js(&outcome)),
            "not active",
        );
        ctx.finish().await;
    }

    /// The composite foreign key, not just the function, keeps a slot inside its profile.
    #[tokio::test]
    async fn r252_refuses_a_raw_trio_row_naming_another_profiles_deck() {
        let Some(ctx) = setup().await else { return };
        let (owner, other) = (ctx.active_profile().await, ctx.active_profile().await);
        let theirs = deck(&other, json!({}));
        upsert(&ctx.db, theirs.clone(), 10).await.expect("their deck");
        let raw = sqlx::query(
            "insert into public.trios (id, profile_id, name, deck1_id) values ($1, $2, 'Stolen', $3)",
        )
        .bind(uid(&uuid()))
        .bind(uid(&owner))
        .bind(uid(theirs["id"].as_str().expect("a deck id")))
        .execute(&ctx.admin)
        .await
        .map_err(|error| error.to_string());
        assert_refused(raw, "trios_deck1_fk");
        ctx.finish().await;
    }

    #[tokio::test]
    async fn r252_answers_unknown_deck_for_a_slot_that_is_not_a_deck_id_at_all() {
        let Some(ctx) = setup().await else { return };
        let profile_id = ctx.active_profile().await;
        let at = now_ms();
        let trio = json!({
            "id": uuid(), "profileId": profile_id, "name": "Ladder", "deckIds": ["not-a-uuid", null, null],
            "createdAt": at, "updatedAt": at,
        });
        let outcome = once!(ctx.db, Some(profile_id.as_str()), |tx| tx.trios_upsert(&de(trio.clone()), 5))
            .expect("trios.upsert");
        assert_eq!(js(&outcome), "unknown_deck");
        let got = once!(ctx.db, None, |tx| tx.decks_get("not-a-uuid")).expect("decks.get");
        assert!(got.is_none());
        let removed = once!(ctx.db, Some(profile_id.as_str()), |tx| tx
            .decks_remove(&profile_id, "not-a-uuid"))
        .expect("decks.remove");
        assert!(!removed);
        ctx.finish().await;
    }
}

// R263: a reserved match id is a row here, and discarding it releases what it held

mod r263_matches_discard_open {
    use super::*;

    fn trio() -> Value {
        json!({
            "name": "Ladder",
            "decks": [
                { "name": "A", "cards": deck_of(0) },
                { "name": "B", "cards": deck_of(1) },
                { "name": "C", "cards": deck_of(2) },
            ],
        })
    }

    fn ticket(profile_id: &str) -> Value {
        json!({
            "id": uuid(),
            "profileId": profile_id,
            "rating": 1000,
            "mode": "bo3",
            "deck": [],
            "trio": trio(),
            "catalogVersion": CATALOG_VERSION,
            "enqueuedAt": now_ms(),
            "status": "open",
            "matchId": null,
        })
    }

    #[tokio::test]
    async fn r263_deletes_a_claimed_pairs_reservation_and_unlinks_both_tickets() {
        let Some(ctx) = setup().await else { return };
        let (a, b) = (ctx.active_profile().await, ctx.active_profile().await);
        let (ta, tb) = (ticket(&a), ticket(&b));
        let (ta_id, tb_id) = (
            ta["id"].as_str().unwrap_or_default().to_string(),
            tb["id"].as_str().unwrap_or_default().to_string(),
        );
        once!(ctx.db, Some(a.as_str()), |tx| tx.tickets_insert(&de(ta.clone()))).expect("tickets.insert a");
        once!(ctx.db, Some(b.as_str()), |tx| tx.tickets_insert(&de(tb.clone()))).expect("tickets.insert b");
        let reserved = uuid();
        let claimed = once!(ctx.db, None, |tx| tx.tickets_claim_pair(&ta_id, &tb_id, &reserved, now_ms()))
            .expect("claimPair");
        assert!(claimed);
        let before = once!(ctx.db, None, |tx| tx.tickets_get(&ta_id)).expect("tickets.get");
        assert_eq!(js(&must(before, "ticket a"))["matchId"], reserved.as_str());

        once!(ctx.db, None, |tx| tx.matches_discard_open(&reserved)).expect("matches.discardOpen");

        let rows = sqlx::query("select 1 from public.matches where id = $1")
            .bind(uid(&reserved))
            .fetch_all(&ctx.admin)
            .await
            .expect("read the matches");
        assert_eq!(rows.len(), 0);
        // `tickets.match_id` is `on delete set null` (0004): the tickets stay matched.
        let after =
            js(&must(once!(ctx.db, None, |tx| tx.tickets_get(&ta_id)).expect("tickets.get"), "ticket a"));
        assert_eq!(after["status"], "matched");
        assert_eq!(after["matchId"], Value::Null);
        ctx.finish().await;
    }

    /// R110.
    #[tokio::test]
    async fn r263_frees_a_claimed_rooms_code_for_the_next_room() {
        let Some(ctx) = setup().await else { return };
        let (host, guest, next) =
            (ctx.active_profile().await, ctx.active_profile().await, ctx.active_profile().await);
        let now = now_ms();
        let room = json!({
            "code": "BCD345",
            "hostProfileId": host,
            "mode": "bo3",
            "hostDeck": [],
            "hostTrio": trio(),
            "catalogVersion": CATALOG_VERSION,
            "createdAt": now,
            "expiresAt": now + 600_000,
            "guestProfileId": null,
            "matchId": null,
        });
        let mut next_room = room.clone();
        next_room["hostProfileId"] = json!(next);

        assert!(
            once!(ctx.db, Some(host.as_str()), |tx| tx.rooms_create(&de(room.clone())))
                .expect("rooms.create")
        );
        let reserved = uuid();
        let claimed = once!(ctx.db, Some(guest.as_str()), |tx| tx
            .rooms_claim("BCD345", &guest, &reserved, now))
        .expect("rooms.claim");
        must(claimed, "the claim");
        assert!(
            !once!(ctx.db, Some(next.as_str()), |tx| tx.rooms_create(&de(next_room.clone())))
                .expect("rooms.create")
        );

        once!(ctx.db, None, |tx| tx.matches_discard_open(&reserved)).expect("matches.discardOpen");

        assert!(once!(ctx.db, None, |tx| tx.rooms_get("BCD345")).expect("rooms.get").is_none());
        assert!(
            once!(ctx.db, Some(next.as_str()), |tx| tx.rooms_create(&de(next_room.clone())))
                .expect("rooms.create")
        );
        ctx.finish().await;
    }

    #[tokio::test]
    async fn r263_never_touches_a_finished_match() {
        let Some(ctx) = setup().await else { return };
        let (a, b) = (ctx.active_profile().await, ctx.active_profile().await);
        let match_id = uuid();
        let now = now_ms();
        create_match(&ctx.db, match_row(&match_id, "seed-1", &a, &b, now)).await;
        once!(ctx.db, None, |tx| tx.matches_finish(&match_id, now + 1)).expect("matches.finish");
        once!(ctx.db, None, |tx| tx.matches_discard_open(&match_id)).expect("matches.discardOpen");
        let row = once!(ctx.db, None, |tx| tx.matches_get(&match_id)).expect("matches.get");
        assert_eq!(js(&must(row, "the match"))["status"], "finished");
        ctx.finish().await;
    }
}

mod r672_profiles_current_match_id {
    use super::*;

    #[tokio::test]
    async fn r672_refuses_the_flags_ahead_of_the_row_and_takes_them_once_the_row_exists() {
        let Some(ctx) = setup().await else { return };
        let (a, b) = (ctx.active_profile().await, ctx.active_profile().await);
        let match_id = uuid();
        let now = now_ms();
        // Flagging before the row exists breaks the foreign key (0004), so a rematch starts its game
        // first (`src/api/rematch.rs`).
        assert_refused(
            once!(ctx.db, Some(a.as_str()), |tx| tx.profiles_set_in_match(&a, Some(match_id.as_str()))),
            "current_match_id",
        );
        create_match(&ctx.db, match_row(&match_id, "seed-rematch", &a, &b, now)).await;
        once!(ctx.db, Some(a.as_str()), |tx| tx.profiles_set_in_match(&a, Some(match_id.as_str())))
            .expect("setInMatch a");
        once!(ctx.db, Some(b.as_str()), |tx| tx.profiles_set_in_match(&b, Some(match_id.as_str())))
            .expect("setInMatch b");
        let both = once!(ctx.db, None, |tx| tx.profiles_get_many(&[a.clone(), b.clone()]))
            .expect("profiles.getMany");
        let both: Vec<Value> = both.iter().map(js).collect();
        let in_match = |id: &str| {
            both.iter().find(|profile| profile["id"] == id).map(|profile| profile["inMatchId"].clone())
        };
        assert_eq!(in_match(a.as_str()), Some(json!(match_id)));
        assert_eq!(in_match(b.as_str()), Some(json!(match_id)));
        ctx.finish().await;
    }
}

// app.append_match_action: the nonce dedupe the port cannot express

mod app_append_match_action {
    use super::*;

    struct Live {
        id: String,
        p2: String,
    }

    async fn live_match(ctx: &Ctx) -> Live {
        let (p1, p2) = (ctx.active_profile().await, ctx.active_profile().await);
        let match_id = uuid();
        create_match(&ctx.db, match_row(&match_id, "seed-1", &p1, &p2, now_ms())).await;
        Live { id: match_id, p2 }
    }

    fn action_row(match_id: &str, seq: i64, player_id: &str, nonce: &str) -> MatchActionRow {
        de(json!({
            "matchId": match_id,
            "seq": seq,
            "action": { "type": "endTurn", "playerId": player_id, "nonce": nonce },
            "at": now_ms(),
        }))
    }

    async fn append(db: &Db, row: MatchActionRow) -> Result<(), String> {
        once!(db, None, |tx| tx.matches_append_actions(std::slice::from_ref(&row)))
    }

    #[tokio::test]
    async fn keeps_matches_last_seq_in_step_with_the_seq_the_actor_assigns() {
        let Some(ctx) = setup().await else { return };
        let live = live_match(&ctx).await;
        for seq in 1..=3 {
            append(&ctx.db, action_row(&live.id, seq, "p1", &format!("n{seq}")))
                .await
                .expect("appendActions");
        }
        let rows = sqlx::query("select last_seq::text from public.matches where id = $1")
            .bind(uid(&live.id))
            .fetch_all(&ctx.admin)
            .await
            .expect("read the match");
        let last: String = must(rows.first(), "the match row").try_get("last_seq").expect("last_seq");
        assert_eq!(last.parse::<i64>().expect("a seq"), 3);
        ctx.finish().await;
    }

    #[tokio::test]
    async fn records_the_seats_profile_id_alongside_the_action() {
        let Some(ctx) = setup().await else { return };
        let live = live_match(&ctx).await;
        append(&ctx.db, action_row(&live.id, 1, "p2", "n1")).await.expect("appendActions");
        let rows = sqlx::query("select player_id, player_seat from public.match_actions where match_id = $1")
            .bind(uid(&live.id))
            .fetch_all(&ctx.admin)
            .await
            .expect("read the actions");
        let row = must(rows.first(), "the action row");
        let seat: String = row.try_get("player_seat").expect("player_seat");
        let player: uuid::Uuid = row.try_get("player_id").expect("player_id");
        assert_eq!(seat, "p2");
        assert_eq!(player.to_string(), live.p2);
        ctx.finish().await;
    }

    #[tokio::test]
    async fn raises_rather_than_double_writing_when_a_nonce_is_replayed() {
        let Some(ctx) = setup().await else { return };
        let live = live_match(&ctx).await;
        append(&ctx.db, action_row(&live.id, 1, "p1", "same")).await.expect("appendActions");
        assert_refused(append(&ctx.db, action_row(&live.id, 2, "p1", "same")).await, "append-only");
        let logged = once!(ctx.db, None, |tx| tx.matches_actions(&live.id)).expect("matches.actions");
        assert_eq!(logged.len(), 1);
        ctx.finish().await;
    }

    #[tokio::test]
    async fn cannot_edit_or_delete_a_logged_action_app_deny_row_mutation() {
        let Some(ctx) = setup().await else { return };
        let live = live_match(&ctx).await;
        append(&ctx.db, action_row(&live.id, 1, "p1", "n1")).await.expect("appendActions");
        let edited = sqlx::query("update public.match_actions set nonce = 'edited' where match_id = $1")
            .bind(uid(&live.id))
            .execute(&ctx.admin)
            .await
            .map_err(|error| error.to_string());
        assert_refused(edited, "append-only");
        ctx.finish().await;
    }
}

// §9.5's two atomic claims, under real concurrency

mod concurrency {
    use super::*;
    use jackioh_server::config::QUEST_REPLACES_PER_DAY;
    use jackioh_server::economy::quests::{ReplaceOutcome, quest_interval_ms, replace_quest, top_up_quests};
    use jackioh_server::economy::store::QuestGrant;
    use sqlx::postgres::PgConnection;

    async fn claim_room(db: &Db, code: &str, guest: &str, match_id: String, at: i64) -> bool {
        once!(db, Some(guest), |tx| tx.rooms_claim(code, guest, &match_id, at))
            .expect("rooms.claim")
            .is_some()
    }

    async fn claim_pair(db: &Db, a: &str, b: &str, match_id: String) -> bool {
        once!(db, None, |tx| tx.tickets_claim_pair(a, b, &match_id, now_ms())).expect("tickets.claimPair")
    }

    async fn claim_code(db: &Db, code_id: &str) -> bool {
        once!(db, None, |tx| tx.codes_claim(code_id, now_ms())).expect("codes.claim")
    }

    async fn top_up(db: &Db, profile_id: &str, now: i64) -> usize {
        once!(db, Some(profile_id), |tx| top_up_quests(&mut tx, profile_id, now))
            .expect("quests.topUp")
            .held
            .len()
    }

    async fn replace(db: &Db, profile_id: &str, quest_id: &str, now: i64) -> ReplaceOutcome {
        once!(db, Some(profile_id), |tx| replace_quest(&mut tx, profile_id, quest_id, now))
            .expect("quests.replace")
    }

    /// R2210000.
    #[tokio::test]
    async fn r2210000_two_simultaneous_replaces_land_at_most_one() {
        let Some(ctx) = setup().await else { return };
        let profile_id = ctx.active_profile().await;
        let now = now_ms();
        once!(ctx.db, Some(profile_id.as_str()), |tx| tx
            .economy_quests_set_next_due(&profile_id, Some(now + 1_000 * quest_interval_ms())))
        .expect("economy.quests.setNextDue");
        let held = ["win-3", "traps-3", "units-10"];
        for (at, quest_id) in (now - 1_000..).zip(held) {
            let arrived: QuestGrant = de(json!({
                "profileId": profile_id, "questId": quest_id, "change": "arrived", "progress": 0,
                "reason": "quest", "reference": null, "dev": false, "at": at,
            }));
            assert!(
                once!(ctx.db, Some(profile_id.as_str()), |tx| tx.economy_quests_change(&arrived))
                    .expect("economy.quests.change")
            );
        }
        // The day's other replaces go on the newest quest, so the first two stay held.
        let others = usize::try_from(QUEST_REPLACES_PER_DAY - 1).unwrap_or(0);
        for _ in 0..others {
            let newest = once!(ctx.db, Some(profile_id.as_str()), |tx| tx.economy_quests_get(&profile_id))
                .expect("economy.quests.get")
                .held
                .pop()
                .expect("a held quest")
                .quest_id;
            let outcome = replace(&ctx.db, &profile_id, &newest, now).await;
            assert!(matches!(outcome, ReplaceOutcome::Replaced(_)), "{outcome:?}");
        }

        let racing_pool = ctx.racing(2).await;
        // Both connections open before the race: a replace waiting on a connect would start after
        // the other committed.
        let warm = (
            racing_pool.acquire().await.expect("a racing connection"),
            racing_pool.acquire().await.expect("a second racing connection"),
        );
        drop(warm);
        let racing = Db::Pg(racing_pool.clone(), super::super::test_only_engine_keys());
        let outcomes = join_all(vec![
            replace(&racing, &profile_id, held[0], now),
            replace(&racing, &profile_id, held[1], now),
        ])
        .await;
        racing_pool.close().await;
        let landed = outcomes.iter().filter(|outcome| matches!(outcome, ReplaceOutcome::Replaced(_))).count();
        assert_eq!(landed, 1, "{outcomes:?}");
        assert!(outcomes.contains(&ReplaceOutcome::Spent), "{outcomes:?}");
        let ledger = once!(ctx.db, Some(profile_id.as_str()), |tx| tx.economy_ledger_get(&profile_id))
            .expect("economy.ledger.get");
        let removed = ledger
            .quests
            .iter()
            .filter(|row| row.change == jackioh_server::economy::store::QuestChange::Removed)
            .count();
        assert_eq!(removed, usize::try_from(QUEST_REPLACES_PER_DAY).expect("a count"));
        let book = once!(ctx.db, Some(profile_id.as_str()), |tx| tx.economy_quests_get(&profile_id))
            .expect("economy.quests.get");
        assert_eq!(book.held.len(), 3);
        ctx.finish().await;
    }

    /// R1304000.
    #[tokio::test]
    async fn r1304000_two_simultaneous_top_ups_bring_a_quest_that_fell_due_once() {
        let Some(ctx) = setup().await else { return };
        let profile_id = ctx.active_profile().await;
        let now = now_ms();
        let due = now - 1;
        once!(ctx.db, Some(profile_id.as_str()), |tx| tx.economy_quests_set_next_due(&profile_id, Some(due)))
            .expect("economy.quests.setNextDue");

        let racing_pool = ctx.racing(2).await;
        // Both connections open before the race, as above.
        let warm = (
            racing_pool.acquire().await.expect("a racing connection"),
            racing_pool.acquire().await.expect("a second racing connection"),
        );
        drop(warm);
        let racing = Db::Pg(racing_pool.clone(), super::super::test_only_engine_keys());
        let held = join_all(vec![top_up(&racing, &profile_id, now), top_up(&racing, &profile_id, now)]).await;
        racing_pool.close().await;
        assert_eq!(held, vec![1, 1]);
        let book = once!(ctx.db, Some(profile_id.as_str()), |tx| tx.economy_quests_get(&profile_id))
            .expect("economy.quests.get");
        assert_eq!(book.held.len(), 1);
        assert_eq!(book.next_due_at, Some(due + quest_interval_ms()));
        ctx.finish().await;
    }

    #[tokio::test]
    async fn lets_only_one_of_two_simultaneous_joiners_claim_a_room() {
        let Some(ctx) = setup().await else { return };
        let host = ctx.active_profile().await;
        let (a, b) = (ctx.active_profile().await, ctx.active_profile().await);
        let now = now_ms();
        let room = json!({
            "code": "ABC234",
            "hostProfileId": host,
            "mode": "bo1",
            "hostDeck": deck_of(0),
            "hostTrio": null,
            "catalogVersion": CATALOG_VERSION,
            "createdAt": now,
            "expiresAt": now + 600_000,
            "guestProfileId": null,
            "matchId": null,
        });
        once!(ctx.db, Some(host.as_str()), |tx| tx.rooms_create(&de(room.clone()))).expect("rooms.create");

        // Two connections, so the two claims really overlap.
        let racing_pool = ctx.racing(2).await;
        let racing = Db::Pg(racing_pool.clone(), super::super::test_only_engine_keys());
        let results = join_all(vec![
            claim_room(&racing, "ABC234", &a, uuid(), now),
            claim_room(&racing, "ABC234", &b, uuid(), now),
        ])
        .await;
        racing_pool.close().await;
        assert_eq!(results.iter().filter(|claimed| **claimed).count(), 1);
        ctx.finish().await;
    }

    #[tokio::test]
    async fn lets_only_one_of_two_simultaneous_matchers_claim_the_same_ticket_pair() {
        let Some(ctx) = setup().await else { return };
        let (a, b) = (ctx.active_profile().await, ctx.active_profile().await);
        let mut ids = Vec::new();
        for profile_id in [&a, &b] {
            let ticket = json!({
                "id": uuid(),
                "profileId": profile_id,
                "rating": 1000,
                "mode": "bo1",
                "deck": deck_of(0),
                "trio": null,
                "catalogVersion": CATALOG_VERSION,
                "enqueuedAt": now_ms(),
                "status": "open",
                "matchId": null,
            });
            once!(ctx.db, Some(profile_id.as_str()), |tx| tx.tickets_insert(&de(ticket.clone())))
                .expect("tickets.insert");
            ids.push(ticket["id"].as_str().unwrap_or_default().to_string());
        }
        let (ta, tb) = (must(ids.first(), "ticket a"), must(ids.get(1), "ticket b"));

        let racing_pool = ctx.racing(2).await;
        let racing = Db::Pg(racing_pool.clone(), super::super::test_only_engine_keys());
        let won =
            join_all(vec![claim_pair(&racing, ta, tb, uuid()), claim_pair(&racing, ta, tb, uuid())]).await;
        racing_pool.close().await;
        assert_eq!(won.iter().filter(|claimed| **claimed).count(), 1);
        ctx.finish().await;
    }

    /// Two open tickets, the higher id written first, so a scan of the table meets it first: `(lower, higher)`.
    async fn two_tickets(ctx: &Ctx) -> (String, String) {
        let mut ids = [uuid(), uuid()];
        ids.sort();
        let [lower, higher] = ids;
        for id in [&higher, &lower] {
            let profile_id = ctx.active_profile().await;
            let ticket = json!({
                "id": id,
                "profileId": profile_id,
                "rating": 1000,
                "mode": "bo1",
                "deck": deck_of(0),
                "trio": null,
                "catalogVersion": CATALOG_VERSION,
                "enqueuedAt": now_ms(),
                "status": "open",
                "matchId": null,
            });
            once!(ctx.db, Some(profile_id.as_str()), |tx| tx.tickets_insert(&de(ticket.clone())))
                .expect("tickets.insert");
        }
        (lower, higher)
    }

    const LOCK_TICKET: &str = "select id from public.tickets where id = $1 for update";

    /// Resolves once a connection waits for a lock another holds.
    async fn until_waiting(ctx: &Ctx) {
        for _ in 0..200 {
            let waiting: i64 = sqlx::query_scalar(
                "select count(*) from pg_stat_activity
                  where datname = current_database() and wait_event_type = 'Lock'",
            )
            .fetch_one(&ctx.admin)
            .await
            .expect("pg_stat_activity");
            if waiting > 0 {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        panic!("nothing waits for a lock");
    }

    /// The claim of `(higher, lower)` on a connection of its own.
    fn claiming(
        db: &Db,
        lower: &str,
        higher: &str,
    ) -> tokio::task::JoinHandle<Result<bool, jackioh_server::db::store::StoreError>> {
        let (db, lower, higher) = (db.clone(), lower.to_string(), higher.to_string());
        tokio::spawn(async move {
            let mut tx = db.begin(None).await?;
            let won = tx.tickets_claim_pair(&higher, &lower, &uuid(), now_ms()).await?;
            tx.commit().await?;
            Ok(won)
        })
    }

    /// A sign-up on `conn`, in whatever transaction it has open: the `Player#n` it was given.
    async fn sign_up_on(conn: &mut PgConnection) -> i32 {
        let id: uuid::Uuid = sqlx::query_scalar(jackioh_server::db::kind::query_text(
            "insert into auth.users (email, email_confirmed_at) values ($1, now()) returning id",
        ))
        .bind(format!("{}@example.test", uuid()))
        .fetch_one(&mut *conn)
        .await
        .expect("insert the auth user");
        sqlx::query_scalar("select username_tag from public.profiles where id = $1")
            .bind(id)
            .fetch_one(conn)
            .await
            .expect("the new account's number")
    }

    fn player_claim(profile_id: &str, expected_tag: Option<i64>) -> UsernameClaim {
        UsernameClaim {
            profile_id: profile_id.to_string(),
            base: USERNAME_DEFAULT_BASE.to_string(),
            key: username_key(USERNAME_DEFAULT_BASE),
            expected_tag,
            at: now_ms(),
            cooldown_ms: 0,
        }
    }

    /// Bare `Player` held by the first account, which frees `#1`; answers the second account, `Player#2`.
    async fn beside_a_bare_player(ctx: &Ctx) -> String {
        let (first, second) = (ctx.active_profile().await, ctx.active_profile().await);
        let bare = once!(ctx.db, Some(first.as_str()), |tx| tx
            .profiles_claim_username(&player_claim(&first, None)))
        .expect("profiles.claimUsername");
        assert_eq!(bare, UsernameClaimOutcome::Claimed { tag: None });
        second
    }

    #[tokio::test]
    async fn r1434_many_sign_ups_at_once_get_different_numbers() {
        const CONNECTIONS: u32 = 16;
        const EACH: usize = 25;
        let Some(ctx) = setup().await else { return };
        let racing_pool = ctx.racing(CONNECTIONS).await;
        let taken = join_all(
            (0..CONNECTIONS)
                .map(|_| async {
                    let mut conn = racing_pool.acquire().await.expect("a connection");
                    let mut tags = Vec::new();
                    for _ in 0..EACH {
                        tags.push(sign_up_on(&mut conn).await);
                    }
                    tags
                })
                .collect(),
        )
        .await;
        let mut tags: Vec<i32> = taken.into_iter().flatten().collect();
        tags.sort_unstable();
        // Each number stepped over was being taken, so none is left out.
        assert_eq!(tags, (1..=400).collect::<Vec<i32>>());
        racing_pool.close().await;
        ctx.finish().await;
    }

    #[tokio::test]
    async fn r1434_a_claim_waits_for_the_sign_up_taking_its_number() {
        let Some(ctx) = setup().await else { return };
        let claimer = beside_a_bare_player(&ctx).await;
        let racing_pool = ctx.racing(2).await;
        let racing = Db::Pg(racing_pool.clone(), super::super::test_only_engine_keys());

        let mut signing_up = racing_pool.begin().await.expect("a second connection");
        assert_eq!(sign_up_on(&mut signing_up).await, 1);
        let claim = tokio::spawn(async move {
            once!(racing, Some(claimer.as_str()), |tx| tx
                .profiles_claim_username(&player_claim(&claimer, Some(1))))
        });
        until_waiting(&ctx).await;
        assert!(!claim.is_finished(), "the claim answered before the sign-up ended");
        signing_up.commit().await.expect("the sign-up commits");

        // `#2` is the claimer's own, so it is free to them.
        let outcome = claim.await.expect("the claim's task").expect("the claim");
        assert_eq!(outcome, UsernameClaimOutcome::Changed { tag: Some(2) });
        racing_pool.close().await;
        ctx.finish().await;
    }

    #[tokio::test]
    async fn r1434_a_sign_up_steps_over_a_number_being_claimed() {
        let Some(ctx) = setup().await else { return };
        let claimer = beside_a_bare_player(&ctx).await;

        let mut claiming = ctx.db.begin(Some(claimer.as_str())).await.expect("the claim's transaction");
        let outcome = claiming
            .profiles_claim_username(&player_claim(&claimer, Some(1)))
            .await
            .expect("profiles.claimUsername");
        assert_eq!(outcome, UsernameClaimOutcome::Claimed { tag: Some(1) });

        let mut signing_up = ctx.admin.begin().await.expect("a second connection");
        sqlx::query("set local lock_timeout = '2s'").execute(&mut *signing_up).await.expect("lock_timeout");
        // `#1` is being claimed, and `#2` is the claimer's until the claim commits.
        assert_eq!(sign_up_on(&mut signing_up).await, 3);
        signing_up.commit().await.expect("the sign-up commits beside the open claim");
        claiming.commit().await.expect("the claim commits");
        ctx.finish().await;
    }

    /// R9257000: a join looks at the other queue under the account's lock, so it sees the ticket another left.
    #[tokio::test]
    async fn a_join_of_either_queue_waits_for_the_accounts_other_one() {
        let Some(ctx) = setup().await else { return };
        let who = beside_a_bare_player(&ctx).await;
        let racing_pool = ctx.racing(2).await;
        let racing = Db::Pg(racing_pool.clone(), super::super::test_only_engine_keys());
        let ticket = BgTicketRow { id: uuid(), profile_id: who.clone(), rating: 1000.0, enqueued_at: 0 };

        let mut first = ctx.db.begin(None).await.expect("the first join");
        first.queue_lock_account(&who).await.expect("its lock");
        let second = tokio::spawn({
            let who = who.clone();
            async move {
                once!(racing, Some(who.as_str()), |tx| async {
                    tx.queue_lock_account(&who).await?;
                    tx.battlegrounds_ticket_of(&who).await
                })
            }
        });
        until_waiting(&ctx).await;
        assert!(first.battlegrounds_ticket_insert(&ticket).await.expect("its ticket"));
        assert!(!second.is_finished(), "the second join looked before the first was in");
        first.commit().await.expect("the first join commits");
        let seen = second.await.expect("the second join's task").expect("the second join");
        assert_eq!(seen.map(|held| held.id), Some(ticket.id));
        racing_pool.close().await;
        ctx.finish().await;
    }

    /// R9573000: so two claims of overlapping pairs meet at the same ticket first.
    #[tokio::test]
    async fn r9573000_a_pair_claim_locks_the_lower_id_first() {
        let Some(ctx) = setup().await else { return };
        let (lower, higher) = two_tickets(&ctx).await;
        let racing_pool = ctx.racing(2).await;
        let racing = Db::Pg(racing_pool.clone(), super::super::test_only_engine_keys());

        let mut holder = racing_pool.begin().await.expect("a second connection");
        sqlx::query(LOCK_TICKET).bind(uid(&lower)).execute(&mut *holder).await.expect("the lower ticket");
        let claim = claiming(&racing, &lower, &higher);
        until_waiting(&ctx).await;
        sqlx::query("select id from public.tickets where id = $1 for update nowait")
            .bind(uid(&higher))
            .execute(&mut *holder)
            .await
            .expect("the waiting claim holds no lock on the higher ticket");
        holder.commit().await.expect("the holder lets go");

        assert!(claim.await.expect("the claim's task").expect("the claim"), "neither ticket was taken");
        racing_pool.close().await;
        ctx.finish().await;
    }

    #[tokio::test]
    async fn r9573000_a_deadlocked_claim_is_named_as_one() {
        let Some(ctx) = setup().await else { return };
        let (lower, higher) = two_tickets(&ctx).await;
        let racing_pool = ctx.racing(2).await;
        let racing = Db::Pg(racing_pool.clone(), super::super::test_only_engine_keys());

        let mut rival = racing_pool.begin().await.expect("a second connection");
        sqlx::query(LOCK_TICKET).bind(uid(&higher)).execute(&mut *rival).await.expect("the higher ticket");
        let claim = claiming(&racing, &lower, &higher);
        until_waiting(&ctx).await;
        // The claim has waited longer, so its `deadlock_timeout` ends first and Postgres cancels it.
        sqlx::query(LOCK_TICKET)
            .bind(uid(&lower))
            .execute(&mut *rival)
            .await
            .expect("the rival gets the lower ticket");
        let lost = claim.await.expect("the claim's task");
        assert!(matches!(lost, Err(jackioh_server::db::store::StoreError::Deadlock)), "{lost:?}");
        rival.rollback().await.expect("the rival lets go");

        assert!(claim_pair(&racing, &lower, &higher, uuid()).await, "both tickets are still open");
        racing_pool.close().await;
        ctx.finish().await;
    }

    #[tokio::test]
    async fn lets_only_one_of_two_simultaneous_redemptions_consume_the_last_use() {
        let Some(ctx) = setup().await else { return };
        let code = json!({
            "id": uuid(), "codeHash": format!("hash-{}", uuid()), "maxUses": 1, "uses": 0, "revoked": false,
            "expiresAt": null, "createdAt": now_ms(),
        });
        once!(ctx.db, None, |tx| tx.codes_insert(&de(code.clone()))).expect("codes.insert");
        let code_id = code["id"].as_str().unwrap_or_default().to_string();

        let racing_pool = ctx.racing(2).await;
        let racing = Db::Pg(racing_pool.clone(), super::super::test_only_engine_keys());
        let claims = join_all(vec![claim_code(&racing, &code_id), claim_code(&racing, &code_id)]).await;
        racing_pool.close().await;
        assert_eq!(claims.iter().filter(|claimed| **claimed).count(), 1);
        let hash = code["codeHash"].as_str().unwrap_or_default().to_string();
        assert_eq!(code_by_hash(&ctx.db, &hash).await["uses"].as_i64(), Some(1));
        ctx.finish().await;
    }

    /// The second claim and the first's commit together: far past a claim's time, short of a hang.
    const SEEK_CLAIM_PATIENCE: std::time::Duration = std::time::Duration::from_secs(10);

    /// How long the first claim stays open while the second waits on its row.
    const SEEK_CLAIM_HOLD: std::time::Duration = std::time::Duration::from_millis(300);

    /// R5440000, §9.13: the second waits on the first's row, then is refused as no longer open; the
    /// next seek is still claimable.
    #[tokio::test]
    async fn r5440000_the_second_of_two_seek_claims_by_id_at_once_is_refused() {
        use jackioh_server::db::store::{DailyInviteKind, DailyInviteRow, DailyInviteState, QueueMode};

        let Some(ctx) = setup().await else { return };
        let now = now_ms();
        let mut seeks = Vec::new();
        for at in [now - 2_000, now - 1_000] {
            let seeker = ctx.active_profile().await;
            let seek = DailyInviteRow {
                id: uuid(),
                kind: DailyInviteKind::Seek,
                from_profile: seeker.clone(),
                to_profile: None,
                mode: QueueMode::Bo1,
                per_move_days: 3,
                choice: json!({}),
                state: DailyInviteState::Open,
                match_id: None,
                created_at: at,
                expires_at: now + 60_000,
            };
            assert!(
                once!(ctx.db, Some(seeker.as_str()), |tx| tx.daily_invites_create(&seek, now))
                    .expect("dailyInvites.create")
            );
            seeks.push(seek.id);
        }
        let (me, you) = (ctx.active_profile().await, ctx.active_profile().await);

        let racing_pool = ctx.racing(2).await;
        let racing = Db::Pg(racing_pool.clone(), super::super::test_only_engine_keys());
        let mut first = racing.begin(Some(me.as_str())).await.expect("the first claim's transaction");
        let peeked = first
            .daily_seek_peek(QueueMode::Bo1, 3, jackioh_engine::FormatPick::All, &me, now)
            .await
            .expect("the peek")
            .map(|row| row.id);
        assert_eq!(peeked.as_deref(), Some(seeks[0].as_str()));
        let first_match = uuid();
        let took = first
            .daily_seek_claim(
                &seeks[0],
                (QueueMode::Bo1, 3, jackioh_engine::FormatPick::All),
                &me,
                &first_match,
                now,
            )
            .await
            .expect("the first claim")
            .map(|row| row.id);
        let mut second = racing.begin(Some(you.as_str())).await.expect("the second claim's transaction");
        let second_match = uuid();
        let (refused, committed) = tokio::time::timeout(SEEK_CLAIM_PATIENCE, async {
            tokio::join!(
                second.daily_seek_claim(
                    &seeks[0],
                    (QueueMode::Bo1, 3, jackioh_engine::FormatPick::All),
                    &you,
                    &second_match,
                    now
                ),
                async {
                    tokio::time::sleep(SEEK_CLAIM_HOLD).await;
                    first.commit().await
                }
            )
        })
        .await
        .expect("the second claim waited on the first's row, then answered");
        committed.expect("the first claim commits");
        let refused = refused.expect("the second claim");
        let next = second
            .daily_seek_claim(
                &seeks[1],
                (QueueMode::Bo1, 3, jackioh_engine::FormatPick::All),
                &you,
                &uuid(),
                now,
            )
            .await
            .expect("the claim of the next seek")
            .map(|row| row.id);
        second.commit().await.expect("the second claim commits");
        racing_pool.close().await;
        assert_eq!(took, Some(seeks[0].clone()));
        assert!(refused.is_none(), "the second claim of one seek is refused");
        assert_eq!(next, Some(seeks[1].clone()));
        ctx.finish().await;
    }

    /// How long a leave holds its lobby while the game's end waits for it.
    const LEAVE_HOLD: std::time::Duration = std::time::Duration::from_millis(300);

    /// R9258003: a leave writes every seat again, and the game's end that waited for it still leaves nobody Ready.
    #[tokio::test]
    async fn r9258003_a_game_that_ends_during_a_leave_reopens_its_lobby_with_nobody_ready() {
        use jackioh_run::battlegrounds::BgPace;
        use jackioh_server::battlegrounds::lobby_store::{BgLobby, BgLobbySeat, BgLobbyWrite};
        use jackioh_server::battlegrounds::store::{BgGameRow, BgSave, BgSeatRow};
        use jackioh_server::config::BG_LOBBY_TTL_MS;

        let Some(ctx) = setup().await else { return };
        let now = now_ms();
        let people = [ctx.active_profile().await, ctx.active_profile().await, ctx.active_profile().await];
        let mut game = BgGameRow {
            id: uuid(),
            version: 1,
            content_version: "v".to_string(),
            state: Some("{}".to_string()),
            created_at: now,
            saved_at: now,
            ended_at: None,
            voided: false,
            ranked: false,
            seats: people
                .iter()
                .map(|id| BgSeatRow { profile_id: Some(id.clone()), ..BgSeatRow::default() })
                .collect(),
        };
        once!(ctx.db, None, |tx| tx.battlegrounds_create(&game)).expect("the game");
        let made = BgLobby {
            code: "BGLEAVE".to_string(),
            seats: (0..)
                .zip(&people)
                .map(|(joined, id)| Some(BgLobbySeat::Person { profile_id: id.clone(), ready: true, joined }))
                .collect(),
            pace: BgPace::Normal,
            rev: 0,
            created_at: now,
            expires_at: now + BG_LOBBY_TTL_MS,
            game_id: None,
        };
        let created = once!(ctx.db, None, |tx| tx.bg_lobbies_create(&made)).expect("the lobby");
        assert_eq!(created, BgLobbyWrite::Done);
        let mut started = made.stamped(now);
        started.game_id = Some(game.id.clone());
        let written = once!(ctx.db, None, |tx| tx.bg_lobbies_write(&started)).expect("the start");
        assert_eq!(written, BgLobbyWrite::Done);

        let racing_pool = ctx.racing(2).await;
        let racing = Db::Pg(racing_pool.clone(), super::super::test_only_engine_keys());
        let mut leave = racing.begin(None).await.expect("the leave's transaction");
        let held = must(leave.bg_lobbies_lock_of(&people[0]).await.expect("the lock"), "the lobby");
        let mut left = held.stamped(now + 1);
        left.free(&people[0]);
        assert_eq!(leave.bg_lobbies_write(&left).await.expect("the leave"), BgLobbyWrite::Done);

        game.seats.iter_mut().for_each(|seat| seat.over = true);
        let end = BgSave {
            id: game.id.clone(),
            held: game.version,
            content_version: game.content_version.clone(),
            state: None,
            at: now + 2,
            voided: false,
            seats: game.seats.clone(),
        };
        let mut ending = Box::pin(async { once!(racing, None, |tx| tx.battlegrounds_save(&end)) });
        assert!(
            tokio::time::timeout(LEAVE_HOLD, &mut ending).await.is_err(),
            "the game's end waits for the leave"
        );
        leave.commit().await.expect("the leave commits");
        assert!(ending.await.expect("the game's end"));

        let mut open = left.stamped(now + 2);
        open.game_id = None;
        open.unready_all();
        let read = once!(ctx.db, None, |tx| tx.bg_lobbies_get(&open.code)).expect("the read");
        assert_eq!(read, Some(open));
        racing_pool.close().await;
        ctx.finish().await;
    }
}

// The reaper's input (§9.5)

#[tokio::test]
async fn app_live_matches_backs_matches_live_and_an_open_room_is_not_one() {
    let Some(ctx) = setup().await else { return };
    let host = ctx.active_profile().await;
    let guest = ctx.active_profile().await;
    let now = now_ms();
    let room = json!({
        "code": "ABC234",
        "hostProfileId": host,
        "mode": "bo1",
        "hostDeck": deck_of(0),
        "hostTrio": null,
        "catalogVersion": CATALOG_VERSION,
        "createdAt": now,
        "expiresAt": now + 600_000,
        "guestProfileId": null,
        "matchId": null,
    });
    once!(ctx.db, Some(host.as_str()), |tx| tx.rooms_create(&de(room.clone()))).expect("rooms.create");
    assert!(once!(ctx.db, None, |tx| tx.matches_live()).expect("matches.live").is_empty());

    let match_id = uuid();
    once!(ctx.db, Some(guest.as_str()), |tx| tx.rooms_claim("ABC234", &guest, &match_id, now))
        .expect("rooms.claim");
    // Claimed but not created by the registry: not a match anyone can fold.
    assert!(once!(ctx.db, None, |tx| tx.matches_live()).expect("matches.live").is_empty());
    assert!(once!(ctx.db, None, |tx| tx.matches_get(&match_id)).expect("matches.get").is_none());

    create_match(&ctx.db, match_row(&match_id, "seed-1", &host, &guest, now)).await;
    let live = once!(ctx.db, None, |tx| tx.matches_live()).expect("matches.live");
    let ids: Vec<Value> = live.iter().map(|row| js(row)["id"].clone()).collect();
    assert_eq!(ids, vec![json!(match_id)]);
    ctx.finish().await;
}

// R1435: the usernames `seed-accounts` gives its accounts

mod r1435_seed_accounts {
    use super::*;
    use jackioh_server::cli::seed_accounts::name_seeded_account;

    /// One profile's username columns: base, key, tag, prompt answered, no cooldown started.
    async fn username_row(admin: &PgPool, profile_id: &str) -> (String, String, Option<i32>, bool, bool) {
        let row = sqlx::query(
            "select username_base, username_key, username_tag, username_prompted,
                    username_changed_at is null as no_cooldown
               from public.profiles where id = $1",
        )
        .bind(uid(profile_id))
        .fetch_one(admin)
        .await
        .expect("the profile's username");
        (
            row.try_get("username_base").expect("username_base"),
            row.try_get("username_key").expect("username_key"),
            row.try_get("username_tag").expect("username_tag"),
            row.try_get("username_prompted").expect("username_prompted"),
            row.try_get("no_cooldown").expect("no_cooldown"),
        )
    }

    #[tokio::test]
    async fn r1435_seed_accounts_names_its_accounts_bare_and_prompted() {
        let Some(ctx) = setup().await else { return };
        let first = ctx.active_profile().await;
        let second = ctx.active_profile().await;
        // Each starts as its sign-up's default, owing the prompt (R1434).
        assert_eq!(
            username_row(&ctx.admin, &first).await,
            ("Player".to_string(), "player".to_string(), Some(1), false, true)
        );

        let mut conn = ctx.admin.acquire().await.expect("a connection");
        name_seeded_account(&mut conn, &first, 1).await.expect("the first account named");
        name_seeded_account(&mut conn, &second, 2).await.expect("the second account named");
        // A second run writes the same name over itself.
        name_seeded_account(&mut conn, &first, 1).await.expect("the first account named again");
        drop(conn);

        assert_eq!(
            username_row(&ctx.admin, &first).await,
            ("Fixture1".to_string(), "fixture1".to_string(), None, true, true)
        );
        assert_eq!(
            username_row(&ctx.admin, &second).await,
            ("Fixture2".to_string(), "fixture2".to_string(), None, true, true)
        );
        // R9898000: a seeded account is synthetic from the start.
        let was = once!(ctx.db, None, |tx| tx.profiles_set_synthetic(&first, true)).expect("the mark");
        assert_eq!(was, Some(true));
        // Read as `/api/auth/me` does: no prompt owed, a change allowed.
        let profile = once!(ctx.db, Some(first.as_str()), |tx| tx.profiles_get_by_id(&first))
            .expect("profiles.getById");
        let profile = must(profile, "the seeded profile");
        assert_eq!(profile.username(), "Fixture1");
        assert!(profile.username_prompted);
        assert_eq!(profile.username_changed_at, None);
        ctx.finish().await;
    }
}

/// A wake with nothing pending reads the ledger once; a pending or edited file takes the locked way.
/// The case counts commits in a database of its own.
mod migrate_on_a_wake {
    use std::time::Duration;

    use super::*;
    use jackioh_server::db::migrate::{LOCK_ID, MIGRATIONS, checksum, migrate, rewritten};
    use sqlx::Connection;
    use sqlx::postgres::PgConnection;

    /// The case's database, made and dropped.
    macro_rules! probe {
        () => {
            "jackioh_wake_probe"
        };
    }
    const PROBE: &str = probe!();
    const DROP_STALE_PROBE: &str = concat!("drop database if exists ", probe!(), " with (force)");
    const CREATE_PROBE: &str = concat!("create database ", probe!());
    const DROP_PROBE: &str = concat!("drop database ", probe!(), " with (force)");
    /// Safe to re-apply, so the case takes it out of the ledger.
    const REAPPLIED: &str = "0077_news_claims.sql";
    const REWRITTEN_FILE: &str = "0013_retention_purge.sql";
    const EDITED_FILE: &str = "0001_profiles_and_invites.sql";

    fn url_for(url: &str, database: &str) -> String {
        let (base, query) = match url.split_once('?') {
            Some((base, query)) => (base, format!("?{query}")),
            None => (url, String::new()),
        };
        let (server, _) = base.rsplit_once('/').expect("a database url names its database");
        format!("{server}/{database}{query}")
    }

    /// The probe database's commits, once idle and settled. It needs autovacuum off (tests/db/run.sh):
    /// a worker's visit commits too.
    async fn commits(admin: &PgPool) -> i64 {
        let mut last = None;
        for _ in 0..100 {
            let (backends, committed): (i32, i64) =
                sqlx::query_as("select numbackends, xact_commit from pg_stat_database where datname = $1")
                    .bind(PROBE)
                    .fetch_one(admin)
                    .await
                    .expect("the probe database's statistics read");
            if backends == 0 && last == Some(committed) {
                return committed;
            }
            last = Some(committed);
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        panic!("the probe database's commit count never settled");
    }

    async fn set_checksum(probe: &mut PgConnection, filename: &str, checksum: &str) {
        sqlx::query("update app.migrations set checksum = $2 where filename = $1")
            .bind(filename)
            .bind(checksum)
            .execute(probe)
            .await
            .expect("a ledger row is edited");
    }

    #[tokio::test]
    async fn a_second_migrate_reads_the_ledger_once_and_a_pending_or_edited_file_still_takes_the_locked_way()
    {
        let Some(url) = database_url() else {
            return;
        };
        let probe_url = url_for(&url, PROBE);
        let superuser_url = crate::store::superuser_url(&url);
        let admin = PgPool::connect(&superuser_url).await.expect("the superuser's connection");
        sqlx::raw_sql(DROP_STALE_PROBE)
            .execute(&admin)
            .await
            .expect("an earlier run's probe database is dropped");
        sqlx::raw_sql(CREATE_PROBE).execute(&admin).await.expect("the probe database is made");
        let mut probe =
            PgConnection::connect(&url_for(&superuser_url, PROBE)).await.expect("the probe connection");
        sqlx::raw_sql(crate::store::managed_pieces()).execute(&mut probe).await.expect("the managed pieces");
        probe.close().await.expect("the probe connection closes");

        let mut every_file: Vec<String> = MIGRATIONS.iter().map(|(name, _)| name.to_string()).collect();
        if crate::store::on_amplify() {
            every_file.push(jackioh_server::db::kind::AMPLIFY_FIRST_NAME.to_string());
        }
        every_file.sort();
        assert_eq!(
            migrate(&probe_url, &jackioh_server::seal::EngineKeys::default()).await.expect("a first migrate"),
            every_file
        );

        // A connection's own cost, then a second run with nothing pending: at most two more.
        let before = commits(&admin).await;
        PgConnection::connect(&probe_url).await.expect("a bare connection").close().await.expect("it closes");
        let after_connection = commits(&admin).await;
        let opening = after_connection - before;
        assert_eq!(
            migrate(&probe_url, &jackioh_server::seal::EngineKeys::default())
                .await
                .expect("a second migrate"),
            Vec::<String>::new(),
            "nothing is pending"
        );
        let used = commits(&admin).await - after_connection - opening;
        assert!(
            used <= 2,
            "a second migrate committed {used} transactions beyond its connection's {opening}; \
             the per-file loop took {}",
            MIGRATIONS.len() + 1
        );

        // A file rewritten after it was applied keeps its checksum, as the loop accepts it.
        let mut probe = PgConnection::connect(&probe_url).await.expect("the probe connection");
        set_checksum(&mut probe, REWRITTEN_FILE, rewritten(REWRITTEN_FILE)[0]).await;
        assert_eq!(
            migrate(&probe_url, &jackioh_server::seal::EngineKeys::default())
                .await
                .expect("a migrate over a rewritten file"),
            Vec::<String>::new()
        );

        // A file missing from the ledger is applied under the lock: a second runner waits, then
        // applies that file alone.
        sqlx::query("delete from app.migrations where filename = $1")
            .bind(REAPPLIED)
            .execute(&mut probe)
            .await
            .expect("a ledger row is removed");
        let mut holder = PgConnection::connect(&probe_url).await.expect("the lock holder");
        let mut lock = holder.begin().await.expect("the holder's transaction");
        sqlx::query("select pg_advisory_xact_lock($1)")
            .bind(LOCK_ID)
            .execute(&mut *lock)
            .await
            .expect("the holder takes the lock");
        let no_key = jackioh_server::seal::EngineKeys::default();
        let mut waiting = Box::pin(migrate(&probe_url, &no_key));
        assert!(
            tokio::time::timeout(Duration::from_millis(500), &mut waiting).await.is_err(),
            "a runner waits for the lock a pending file needs"
        );
        lock.commit().await.expect("the holder lets go");
        assert_eq!(waiting.await.expect("the waiting migrate"), vec![REAPPLIED.to_string()]);
        holder.close().await.expect("the holder closes");

        // An applied file that was edited still fails with today's message.
        set_checksum(&mut probe, EDITED_FILE, "deadbeef").await;
        let sum = checksum(
            MIGRATIONS
                .iter()
                .find(|(name, _)| *name == EDITED_FILE)
                .expect("the edited file is a migration")
                .1,
        );
        let refused = migrate(&probe_url, &jackioh_server::seal::EngineKeys::default())
            .await
            .expect_err("an edited file is refused");
        assert_eq!(
            refused.to_string(),
            format!(
                "{EDITED_FILE} was already applied but its contents changed (deadbeef -> {sum}). \
                 Migrations are append-only: add a new file instead of editing this one."
            )
        );

        probe.close().await.expect("the probe connection closes");
        sqlx::raw_sql(DROP_PROBE).execute(&admin).await.expect("the probe database is dropped");
        admin.close().await;
    }
}

/// #5717: R5717000, R5717001, R5717002.
mod r5717000_sealed_at_rest {
    use std::sync::Arc;

    use super::*;
    use crate::store::{test_only_engine_key, test_only_engine_keys};
    use jackioh_server::db::kind::{AMPLIFY_FIRST, AMPLIFY_FIRST_NAME, query_text};
    use jackioh_server::db::migrate::{
        LEDGER, MIGRATIONS, SEAL_BEFORE, check_sealing_keys, checksum, migrate,
    };
    use jackioh_server::db::store::MatchCheckpointRow;
    use jackioh_server::seal::{self, EngineKeys, sealed_key_id};
    use sqlx::Connection;
    use sqlx::postgres::PgConnection;

    const SEED: &str = "seed-r5717-plain";
    const BODY: &str = "{\"hands\":\"r5717-hidden-hand\"}";

    fn keys(current: [u8; 32], old: Vec<[u8; 32]>) -> Arc<EngineKeys> {
        Arc::new(EngineKeys::new(Some(current), old).expect("the keys"))
    }

    fn contains(haystack: &[u8], needle: &str) -> bool {
        haystack.windows(needle.len()).any(|window| window == needle.as_bytes())
    }

    async fn live_match(ctx: &Ctx, db: &Db) -> String {
        let (p1, p2) = (ctx.active_profile().await, ctx.active_profile().await);
        let match_id = uuid();
        create_match(db, match_row(&match_id, SEED, &p1, &p2, now_ms())).await;
        let action = de(json!({
            "matchId": match_id,
            "seq": 1,
            "action": { "type": "endTurn", "playerId": "p1", "nonce": "n1" },
            "at": now_ms(),
        }));
        once!(db, None, |tx| tx.matches_append_actions(std::slice::from_ref(&action))).expect("the log row");
        match_id
    }

    fn checkpoint(match_id: &str, seq: i64) -> MatchCheckpointRow {
        MatchCheckpointRow {
            match_id: match_id.to_string(),
            seq,
            nonce: format!("n{seq}"),
            catalog_version: CATALOG_VERSION.to_string(),
            rules: "rules".to_string(),
            checkpoint_version: 1,
            body: BODY.to_string(),
            body_hash: "hash".to_string(),
            at: now_ms(),
        }
    }

    async fn raw(ctx: &Ctx, match_id: &str) -> (Vec<u8>, Option<Vec<u8>>) {
        let seed: Vec<u8> = sqlx::query_scalar("select seed from public.matches where id = $1")
            .bind(uid(match_id))
            .fetch_one(&ctx.admin)
            .await
            .expect("the raw seed");
        let body: Option<Vec<u8>> =
            sqlx::query_scalar("select body from public.match_checkpoints where match_id = $1")
                .bind(uid(match_id))
                .fetch_optional(&ctx.admin)
                .await
                .expect("the raw checkpoint");
        (seed, body)
    }

    #[tokio::test]
    async fn r5717000_the_raw_rows_hold_no_seed_or_checkpoint_in_the_clear_and_a_moved_value_does_not_open() {
        let Some(ctx) = setup().await else { return };
        let match_id = live_match(&ctx, &ctx.db).await;
        assert!(
            once!(ctx.db, None, |tx| tx.matches_put_checkpoint(&checkpoint(&match_id, 1))).expect("the put")
        );

        let (seed, body) = raw(&ctx, &match_id).await;
        let body = body.expect("the checkpoint row");
        assert!(!contains(&seed, SEED), "the seed is in the clear");
        assert!(!contains(&body, "r5717-hidden-hand"), "the checkpoint is in the clear");

        let row =
            must(once!(ctx.db, None, |tx| tx.matches_get(&match_id)).expect("matches.get"), "the match");
        assert_eq!(row.seed, SEED);
        let back = must(
            once!(ctx.db, None, |tx| tx.matches_checkpoint(&match_id)).expect("the checkpoint"),
            "the checkpoint",
        );
        assert_eq!(back.body, BODY);

        // A sealed seed copied onto another match does not open there.
        let other = live_match(&ctx, &ctx.db).await;
        sqlx::query("update public.matches set seed = $2 where id = $1")
            .bind(uid(&other))
            .bind(&seed)
            .execute(&ctx.admin)
            .await
            .expect("the copy");
        let refused = once!(ctx.db, None, |tx| tx.matches_get(&other)).expect_err("a moved seed opens");
        assert!(refused.contains("does not open"), "{refused}");
        ctx.finish().await;
    }

    #[tokio::test]
    async fn r5717001_an_old_key_opens_the_next_write_and_boot_reseal_and_a_missing_key_refuses_the_boot() {
        let Some(ctx) = setup().await else { return };
        let (old, new) = (test_only_engine_key(), test_only_engine_key());
        let before = Db::Pg(ctx.pool.clone(), keys(old, Vec::new()));
        let match_id = live_match(&ctx, &before).await;
        assert!(
            once!(before, None, |tx| tx.matches_put_checkpoint(&checkpoint(&match_id, 1))).expect("the put")
        );
        let old_id = seal::key_id(&old);
        let (seed, body) = raw(&ctx, &match_id).await;
        assert_eq!(sealed_key_id(&seed), Some(old_id));

        // Rotated: the old key, listed as old, still opens both.
        let rotated = keys(new, vec![old]);
        let after = Db::Pg(ctx.pool.clone(), rotated.clone());
        let row = must(once!(after, None, |tx| tx.matches_get(&match_id)).expect("matches.get"), "the match");
        assert_eq!(row.seed, SEED);
        // The next write seals under the new key.
        let mut second = checkpoint(&match_id, 2);
        second.nonce = "n2".to_string();
        let action = de(json!({
            "matchId": match_id,
            "seq": 2,
            "action": { "type": "endTurn", "playerId": "p2", "nonce": "n2" },
            "at": now_ms(),
        }));
        once!(after, None, |tx| tx.matches_append_actions(std::slice::from_ref(&action)))
            .expect("the log row");
        assert!(once!(after, None, |tx| tx.matches_put_checkpoint(&second)).expect("the second put"));
        let (_, resealed) = raw(&ctx, &match_id).await;
        assert_eq!(sealed_key_id(&resealed.expect("the checkpoint")), rotated.current_id());
        assert_ne!(body, raw(&ctx, &match_id).await.1);

        // The boot without the old key refuses, naming it; with it, it re-seals the seed the old key sealed.
        let mut tx = ctx.admin.begin().await.expect("a transaction");
        let refused = check_sealing_keys(
            &mut tx,
            jackioh_server::db::kind::current(),
            &EngineKeys::new(Some(new), Vec::new()).expect("the new key"),
        )
        .await
        .expect_err("a value under a key it does not hold");
        assert!(refused.to_string().contains("ENGINE_SECRET_KEYS_OLD"), "{refused}");
        drop(tx);
        let mut tx = ctx.admin.begin().await.expect("a transaction");
        check_sealing_keys(&mut tx, jackioh_server::db::kind::current(), &rotated)
            .await
            .expect("the old key is held");
        tx.commit().await.expect("the re-seal commits");
        let (seed, _) = raw(&ctx, &match_id).await;
        assert_eq!(sealed_key_id(&seed), rotated.current_id());
        // Now the old key may go.
        let mut tx = ctx.admin.begin().await.expect("a transaction");
        check_sealing_keys(
            &mut tx,
            jackioh_server::db::kind::current(),
            &EngineKeys::new(Some(new), Vec::new()).expect("the new key"),
        )
        .await
        .expect("no value names the old key");
        drop(tx);
        let new_only = Db::Pg(ctx.pool.clone(), keys(new, Vec::new()));
        let row =
            must(once!(new_only, None, |tx| tx.matches_get(&match_id)).expect("matches.get"), "the match");
        assert_eq!(row.seed, SEED);
        ctx.finish().await;
    }

    /// The saved lobby holds every hand and the seed: sealed at rest, and re-sealed at boot as a seed is.
    #[tokio::test]
    async fn r9256002_a_saved_lobby_is_sealed_and_a_boot_reseals_it_under_the_new_key() {
        use jackioh_server::battlegrounds::store::{BgGameRow, BgSeatRow};
        let Some(ctx) = setup().await else { return };
        let (old, new) = (test_only_engine_key(), test_only_engine_key());
        let game = BgGameRow {
            id: uuid(),
            version: 1,
            content_version: "v".to_string(),
            state: Some(format!("{{\"seed\":\"{SEED}\"}}")),
            created_at: now_ms(),
            saved_at: now_ms(),
            ended_at: None,
            voided: false,
            ranked: false,
            seats: vec![BgSeatRow { bot: true, ..BgSeatRow::default() }],
        };
        let before = Db::Pg(ctx.pool.clone(), keys(old, Vec::new()));
        once!(before, None, |tx| tx.battlegrounds_create(&game)).expect("the game");
        let sealed = async || -> Vec<u8> {
            sqlx::query_scalar("select state from public.battlegrounds_games where id = $1")
                .bind(uid(&game.id))
                .fetch_one(&ctx.admin)
                .await
                .expect("the raw state")
        };
        let raw = sealed().await;
        assert!(!contains(&raw, SEED));
        assert_eq!(sealed_key_id(&raw), Some(seal::key_id(&old)));

        let rotated = keys(new, vec![old]);
        let mut tx = ctx.admin.begin().await.expect("a transaction");
        check_sealing_keys(&mut tx, jackioh_server::db::kind::current(), &rotated)
            .await
            .expect("the old key is held");
        tx.commit().await.expect("the re-seal commits");
        assert_eq!(sealed_key_id(&sealed().await), rotated.current_id());
        let new_only = Db::Pg(ctx.pool.clone(), keys(new, Vec::new()));
        assert_eq!(once!(new_only, None, |tx| tx.battlegrounds_get(&game.id)).expect("the read"), Some(game));
        ctx.finish().await;
    }

    macro_rules! probe {
        () => {
            "jackioh_seal_probe"
        };
    }

    fn url_for(url: &str, database: &str) -> String {
        let (base, query) = match url.split_once('?') {
            Some((base, query)) => (base, format!("?{query}")),
            None => (url, String::new()),
        };
        let (server, _) = base.rsplit_once('/').expect("a database url names its database");
        format!("{server}/{database}{query}")
    }

    /// Before 0110: seeds and a checkpoint in the clear.
    const PLAIN_ROWS: &str = "
insert into auth.users (id, email, email_confirmed_at) values
  ('a5717000-0000-4000-8000-000000000001', 'r5717-1@example.test', now()),
  ('a5717000-0000-4000-8000-000000000002', 'r5717-2@example.test', now());
insert into public.matches (id, status, seed, p1_profile_id, p2_profile_id, p1_deck, p2_deck,
                            catalog_version, ceiling_at, started_at)
values ('e5717000-0000-4000-8000-000000000001', 'live', 'seed-r5717-plain',
        'a5717000-0000-4000-8000-000000000001', 'a5717000-0000-4000-8000-000000000002',
        '[]', '[]', 'core-1', now(), now());
insert into public.match_checkpoints (match_id, seq, nonce, catalog_version, rules, checkpoint_version, body, body_hash)
values ('e5717000-0000-4000-8000-000000000001', 1, 'n1', 'core-1', 'rules', 1, 'r5717-hidden-hand', 'hash');
insert into public.duos_matches (id, seed, a1, a2, difficulty, options)
values ('e5717000-0000-4000-8000-000000000002', 'duos-r5717-plain',
        'a5717000-0000-4000-8000-000000000001', 'a5717000-0000-4000-8000-000000000002', 'easy', '{}');
";

    #[tokio::test]
    async fn r5717002_the_migration_seals_the_rows_in_the_clear_and_drops_the_plain_columns() {
        let Some(url) = database_url() else {
            return;
        };
        let probe_url = url_for(&url, probe!());
        let superuser_url = crate::store::superuser_url(&url);
        let admin = PgPool::connect(&superuser_url).await.expect("the superuser's connection");
        sqlx::raw_sql(concat!("drop database if exists ", probe!(), " with (force)"))
            .execute(&admin)
            .await
            .expect("an earlier run's probe is dropped");
        sqlx::raw_sql(concat!("create database ", probe!()))
            .execute(&admin)
            .await
            .expect("the probe database");
        let mut managed = PgConnection::connect(&url_for(&superuser_url, probe!()))
            .await
            .expect("the superuser's probe connection");
        sqlx::raw_sql(crate::store::managed_pieces())
            .execute(&mut managed)
            .await
            .expect("the managed pieces");
        let mut probe = PgConnection::connect(&probe_url).await.expect("the probe connection");
        sqlx::raw_sql(LEDGER).execute(&mut probe).await.expect("the ledger");
        if crate::store::on_amplify() {
            sqlx::raw_sql(AMPLIFY_FIRST).execute(&mut probe).await.expect("Amplify's first file");
            sqlx::query("insert into app.migrations (filename, checksum) values ($1, $2)")
                .bind(AMPLIFY_FIRST_NAME)
                .bind(checksum(AMPLIFY_FIRST))
                .execute(&mut probe)
                .await
                .expect("its ledger row");
            sqlx::raw_sql(include_str!("../sql/00_amplify_accounts.sql"))
                .execute(&mut managed)
                .await
                .expect("the tests' accounts");
        }
        managed.close().await.expect("the superuser's probe connection closes");
        let mut files: Vec<(&str, &str)> = MIGRATIONS.to_vec();
        files.sort_by(|a, b| a.0.cmp(b.0));
        let from_seal: Vec<String> = files
            .iter()
            .skip_while(|(name, _)| *name != SEAL_BEFORE)
            .map(|(name, _)| name.to_string())
            .collect();
        assert_eq!(from_seal.first().map(String::as_str), Some(SEAL_BEFORE));
        for (name, sql) in files.into_iter().take_while(|(name, _)| *name != SEAL_BEFORE) {
            sqlx::raw_sql(query_text(sql))
                .execute(&mut probe)
                .await
                .unwrap_or_else(|error| panic!("{name}: {error}"));
            sqlx::query("insert into app.migrations (filename, checksum) values ($1, $2)")
                .bind(name)
                .bind(checksum(sql))
                .execute(&mut probe)
                .await
                .expect("the ledger row");
        }
        sqlx::raw_sql(jackioh_server::db::kind::query_text(PLAIN_ROWS))
            .execute(&mut probe)
            .await
            .expect("the plain rows");

        let refused = migrate(&probe_url, &EngineKeys::default()).await.expect_err("no key");
        assert!(refused.to_string().contains("ENGINE_SECRET_KEY"), "{refused}");

        let filenodes = "select array_agg(pg_relation_filenode(t)::text order by t) from unnest(array[
            'public.matches', 'public.duos_matches', 'public.match_checkpoints',
            'public.duos_match_checkpoints']::regclass[]) t";
        let before: Vec<String> =
            sqlx::query_scalar(filenodes).fetch_one(&mut probe).await.expect("the files");

        // A server still running writes a checkpoint as the migration starts: it waits, and seals the newer.
        let mut writer = PgConnection::connect(&probe_url).await.expect("the writer");
        let mut write = writer.begin().await.expect("the writer's transaction");
        sqlx::query("update public.match_checkpoints set body = 'r5717-newer-hand', seq = 2")
            .execute(&mut *write)
            .await
            .expect("the newer checkpoint");
        let keys = test_only_engine_keys();
        let mut migrating = Box::pin(migrate(&probe_url, &keys));
        assert!(
            tokio::time::timeout(std::time::Duration::from_millis(500), &mut migrating).await.is_err(),
            "the migration waits for the write"
        );
        write.commit().await.expect("the write commits");
        assert_eq!(migrating.await.expect("the migration"), from_seal);
        writer.close().await.expect("the writer closes");
        // Rewritten: the dropped plain columns' bytes are in no data file.
        let after: Vec<String> =
            sqlx::query_scalar(filenodes).fetch_one(&mut probe).await.expect("the files");
        assert!(before.iter().zip(&after).all(|(old, new)| old != new), "{before:?} -> {after:?}");
        let types: Vec<(String, String, String)> = sqlx::query_as(
            "select table_name::text, column_name::text, data_type::text from information_schema.columns
              where table_schema = 'public'
                and (table_name, column_name) in (('matches', 'seed'), ('duos_matches', 'seed'),
                     ('match_checkpoints', 'body'), ('duos_match_checkpoints', 'body'),
                     ('matches', 'seed_sealed'), ('match_checkpoints', 'body_sealed'))
              order by 1, 2",
        )
        .fetch_all(&mut probe)
        .await
        .expect("the columns");
        assert_eq!(
            types,
            [
                ("duos_match_checkpoints", "body"),
                ("duos_matches", "seed"),
                ("match_checkpoints", "body"),
                ("matches", "seed"),
            ]
            .map(|(table, column)| (table.to_string(), column.to_string(), "bytea".to_string()))
        );
        let (seed, body, duos): (Vec<u8>, Vec<u8>, Vec<u8>) = sqlx::query_as(
            "select m.seed, c.body, d.seed from public.matches m, public.match_checkpoints c, public.duos_matches d
              where m.id = 'e5717000-0000-4000-8000-000000000001' and c.match_id = m.id
                and d.id = 'e5717000-0000-4000-8000-000000000002'",
        )
        .fetch_one(&mut probe)
        .await
        .expect("the sealed rows");
        assert!(!contains(&seed, "seed-r5717-plain") && !contains(&body, "r5717-hidden-hand"));
        assert!(!contains(&duos, "duos-r5717-plain"));
        let live = "e5717000-0000-4000-8000-000000000001";
        assert_eq!(
            keys.open_text(seal::MATCH_SEED, live, &seed).expect("the seed opens"),
            "seed-r5717-plain"
        );
        assert_eq!(
            keys.open_text(seal::MATCH_CHECKPOINT, live, &body).expect("the body opens"),
            "r5717-newer-hand"
        );
        assert_eq!(
            keys.open_text(seal::DUOS_MATCH_SEED, "e5717000-0000-4000-8000-000000000002", &duos)
                .expect("the co-op seed opens"),
            "duos-r5717-plain"
        );
        // The next boot, without the key, refuses: the database holds values sealed under it.
        let refused = migrate(&probe_url, &EngineKeys::default()).await.expect_err("no key, sealed rows");
        assert!(refused.to_string().contains("ENGINE_SECRET_KEY"), "{refused}");

        probe.close().await.expect("the probe connection closes");
        sqlx::raw_sql(concat!("drop database ", probe!(), " with (force)"))
            .execute(&admin)
            .await
            .expect("the probe is dropped");
        admin.close().await;
    }
}
