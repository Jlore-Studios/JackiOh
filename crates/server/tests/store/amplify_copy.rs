//! R9324007: `db::copy`, from a Supabase-shaped database into an Amplify-shaped one, on the Amplify half alone.

use std::str::FromStr as _;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use jackioh_server::auth::amplify::Admin;
use jackioh_server::aws::{AwsKey, Signer};
use jackioh_server::db::copy::{Copied, copy, parse_keep};
use jackioh_server::db::kind::DatabaseKind;
use jackioh_server::db::migrate::migrate_as;
use jackioh_server::seal::EngineKeys;
use serde_json::{Value, json};
use sqlx::postgres::{PgConnectOptions, PgConnection};
use sqlx::{AssertSqlSafe, Connection as _};

use super::contract::{PG_SERIAL, database_url};

const ALICE: &str = "a11ce000-0000-4000-8000-000000000001";
const BOB: &str = "b0b00000-0000-4000-8000-000000000002";
const BOT: &str = "b0700000-0000-4000-8000-000000000003";
const FIRST: &str = "2026-12-28";

fn named(url: &str, database: &str) -> String {
    let (server, _) = url.rsplit_once('/').expect("a database in the address");
    format!("{server}/{database}")
}

/// The two databases a case makes, named after the suite's own: tests/db/run.sh runs a few suites at once, each
/// on its own.
fn scratch(url: &str) -> [String; 2] {
    let (_, suite) = url.rsplit_once('/').expect("a database in the address");
    ["source", "target"].map(|half| format!("{suite}_copy_{half}"))
}

fn options(url: &str) -> PgConnectOptions {
    PgConnectOptions::from_str(url).expect("an address")
}

/// Amplify's admin API over the target database: it makes the account the call names, as the real one does.
#[derive(Clone)]
struct Backend {
    superuser: String,
    /// Whether it makes its own ids, whatever id a call asks for.
    own_ids: Arc<AtomicBool>,
    made: Arc<Mutex<Vec<Value>>>,
}

async fn create_user(
    State(backend): State<Backend>,
    headers: HeaderMap,
    Json(asked): Json<Value>,
) -> (StatusCode, Json<Value>) {
    if !headers.contains_key("user-agent") {
        return (StatusCode::FORBIDDEN, Json(json!("Request blocked because it has no User-Agent header.")));
    }
    let signed = headers.get("authorization").and_then(|held| held.to_str().ok()).unwrap_or_default();
    if !signed.contains("/us-east-2/amplifygen3/aws4_request") {
        return (StatusCode::UNAUTHORIZED, Json(json!({ "code": "UNAUTHORIZED" })));
    }
    let id = if backend.own_ids.load(Ordering::Relaxed) {
        format!("z{}", backend.made.lock().expect("the calls").len())
    } else {
        asked["data"]["id"].as_str().expect("an id").to_string()
    };
    let mut database = PgConnection::connect(&backend.superuser).await.expect("the target");
    sqlx::query(r#"insert into auth."user" (id, name, email, "emailVerified") values ($1, $2, $3, $4)"#)
        .bind(&id)
        .bind(asked["name"].as_str())
        .bind(asked["email"].as_str())
        .bind(asked["data"]["emailVerified"].as_bool())
        .execute(&mut database)
        .await
        .expect("the account");
    database.close().await.expect("it closes");
    backend.made.lock().expect("the calls").push(asked);
    (StatusCode::OK, Json(json!({ "user": { "id": id } })))
}

struct Pair {
    from: String,
    to: String,
    /// The target's superuser, who alone may write Amplify's own tables.
    managed: String,
    admin: Admin,
    made: Arc<Mutex<Vec<Value>>>,
    own_ids: Arc<AtomicBool>,
}

impl Pair {
    /// Both databases, migrated, with nothing of a player's in either.
    async fn new(url: &str) -> Pair {
        let superuser = super::superuser_url(url);
        let [source, target] = scratch(url);
        for (database, managed) in [
            (&source, include_str!("../db/bootstrap.sql")),
            (&target, include_str!("../sql/00_amplify_stub.sql")),
        ] {
            super::as_superuser(url, format!("drop database if exists {database} with (force)")).await;
            super::as_superuser(url, format!("create database {database}")).await;
            run(&named(&superuser, database), managed).await;
        }
        let pair_admin = |address: String| {
            let key = AwsKey { id: "AKID".to_string(), secret: "secret".to_string(), session: None };
            Admin::new(&address, Signer::new("us-east-2", key))
        };
        let made = Arc::new(Mutex::new(Vec::new()));
        let own_ids = Arc::new(AtomicBool::new(false));
        let backend =
            Backend { superuser: named(&superuser, &target), made: made.clone(), own_ids: own_ids.clone() };
        let app = axum::Router::new()
            .route("/auth/admin/create-user", axum::routing::post(create_user))
            .with_state(backend);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("a port");
        let address = format!("http://{}", listener.local_addr().expect("the address"));
        tokio::spawn(async move { axum::serve(listener, app).await });
        let pair = Pair {
            from: named(&superuser, &source),
            to: named(url, &target),
            managed: named(&superuser, &target),
            admin: pair_admin(address),
            made,
            own_ids,
        };
        for (kind, url) in [(DatabaseKind::Supabase, &pair.from), (DatabaseKind::Amplify, &pair.to)] {
            migrate_as(kind, &options(url), &EngineKeys::default()).await.expect("the migrations");
        }
        pair
    }

    /// The copy, keeping both of `players`.
    async fn copy(&self, label: &str) -> anyhow::Result<Option<Copied>> {
        self.copy_keeping(&[ALICE, BOB], label).await
    }

    async fn copy_keeping(&self, keep: &[&str], label: &str) -> anyhow::Result<Option<Copied>> {
        let keep = parse_keep(&keep.join(", "))?;
        copy(&options(&self.from), &options(&self.to), &self.admin, &EngineKeys::default(), &keep, label)
            .await
    }

    async fn close(self, url: &str) {
        for database in scratch(url) {
            super::as_superuser(url, format!("drop database {database} with (force)")).await;
        }
    }
}

async fn run(url: &str, sql: &str) {
    let mut database = PgConnection::connect(url).await.expect("a connection");
    sqlx::raw_sql(AssertSqlSafe(sql)).execute(&mut database).await.expect("the statements");
    database.close().await.expect("it closes");
}

async fn text(url: &str, sql: &str) -> String {
    let mut database = PgConnection::connect(url).await.expect("a connection");
    let held: Option<String> =
        sqlx::query_scalar(AssertSqlSafe(sql)).fetch_one(&mut database).await.expect("the answer");
    database.close().await.expect("it closes");
    held.unwrap_or_default()
}

/// Every row of `table`, whatever its order.
fn rows_of(table: &str) -> String {
    format!("select string_agg(t::text, E'\\n' order by t::text) from {table} t")
}

/// What no copy may leave behind it: a trigger off, a key unchecked or put off until the commit.
const LEFT_OPEN: &str = "select concat_ws(' ',
    (select count(*) from pg_trigger where not tgisinternal and tgenabled <> 'O'),
    (select count(*) from pg_constraint where contype = 'f' and (condeferrable or not convalidated)))";

const MATCH: &str = "c0de0000-0000-4000-8000-000000000004";

/// Two players in a match that names them and that they name, a bot with no account, text that needs
/// escaping, and a changed setting.
fn players() -> String {
    format!(
        r#"insert into auth.users (id, email, email_confirmed_at) values
             ('{ALICE}', 'alice@example.test', '2026-08-01 10:00:00+00'), ('{BOB}', 'bob@example.test', null);
           insert into public.profiles (id, kind, username_base, username_key)
             values ('{BOT}', 'bot', 'Copybot', 'copybot');
           insert into public.matches (id, status, p1_profile_id, p2_profile_id, p1_deck, p2_deck,
                                       catalog_version, ceiling_at, seed)
             values ('{MATCH}', 'live', '{ALICE}', '{BOB}', '["a"]', '["b"]', 'core-1', now(), '\x00ff5c');
           update public.profiles set current_match_id = '{MATCH}' where id in ('{ALICE}', '{BOB}');
           update public.profiles set display_name = E'tab\t back\\slash\nline é' where id = '{ALICE}';
           update public.profiles set status = 'active' where kind = 'human';
           update app.settings set value = to_jsonb(7) where key = 'launch_quantity';"#
    )
}

#[tokio::test]
async fn r9324007_every_row_and_account_moves_once_and_a_new_label_moves_them_again() {
    let _one_at_a_time = PG_SERIAL.lock().await;
    let Some(url) = database_url().filter(|_| super::on_amplify()) else { return };
    let pair = Pair::new(&url).await;
    run(&pair.from, &players()).await;

    let copied = pair.copy(FIRST).await.expect("the copy").expect("one was due");
    assert_eq!(copied.accounts, 2);
    assert!(copied.rows > 3, "{copied:?}");
    for table in ["public.profiles", "public.matches", "app.settings", "public.cards"] {
        assert_eq!(text(&pair.to, &rows_of(table)).await, text(&pair.from, &rows_of(table)).await, "{table}");
    }
    let accounts = "select string_agg(concat_ws(' ', a.id::text = u.id, a.email, u.\"emailVerified\",
                      a.email_confirmed_at at time zone 'utc'), '; ' order by a.email)
                      from app.auth_users a join auth.\"user\" u on u.id = a.auth_id";
    assert_eq!(
        text(&pair.managed, accounts).await,
        "t alice@example.test t 2026-08-01 10:00:00; t bob@example.test f"
    );
    assert_eq!(text(&pair.to, LEFT_OPEN).await, text(&pair.from, LEFT_OPEN).await);
    assert!(!pair.made.lock().expect("the calls").iter().any(|asked| asked.get("password").is_some()));

    // Played on Amplify since: the next boot under the same label leaves it.
    run(&pair.managed, &format!("update public.profiles set display_name = 'Later' where id = '{ALICE}'"))
        .await;
    assert_eq!(pair.copy(FIRST).await.expect("the next boot"), None);
    let name = format!("select display_name from public.profiles where id = '{ALICE}'");
    assert_eq!(text(&pair.to, &name).await, "Later");

    // Back on Supabase for a while, then over again: a new label takes what Supabase holds by then.
    run(&pair.from, &format!("update public.profiles set display_name = 'Latest' where id = '{ALICE}'"))
        .await;
    assert!(pair.copy("2026-12-29").await.expect("the second copy").is_some());
    assert_eq!(text(&pair.to, &name).await, "Latest");
    assert_eq!(pair.made.lock().expect("the calls").len(), 2, "no account is made twice");

    // A new row's number follows the copied ones.
    let numbers = "select string_agg(sequencename || last_value, ' ' order by sequencename) from pg_sequences
                    where schemaname = 'public'";
    assert_eq!(text(&pair.to, numbers).await, text(&pair.from, numbers).await);

    // Amplify's deletion of the account still takes the player with it, triggers and keys back in place.
    run(&pair.managed, "update public.matches set status = 'over'").await;
    run(&pair.managed, &format!("delete from auth.\"user\" where id = '{ALICE}'")).await;
    assert_eq!(text(&pair.to, "select count(*)::text from public.profiles").await, "2");
    pair.close(&url).await;
}

#[tokio::test]
async fn r9324007_a_player_who_signed_in_first_keeps_their_new_account_and_an_unproved_one_stops_the_copy() {
    let _one_at_a_time = PG_SERIAL.lock().await;
    let Some(url) = database_url().filter(|_| super::on_amplify()) else { return };
    let pair = Pair::new(&url).await;
    run(&pair.from, &players()).await;
    let early = "zEarly00000000000000000000000000";
    let signed_up = |verified: bool| {
        format!(
            "insert into auth.\"user\" (id, name, email, \"emailVerified\")
             values ('{early}', 'n', 'alice@example.test', {verified})
             on conflict (id) do update set \"emailVerified\" = excluded.\"emailVerified\""
        )
    };
    run(&pair.managed, &signed_up(false)).await;
    let refused = pair.copy(FIRST).await.expect_err("an unproved address is no claim").to_string();
    assert!(refused.contains(ALICE) && !refused.contains("alice@example.test"), "{refused}");
    assert_eq!(text(&pair.to, "select count(*)::text from app.auth_users").await, "0");

    run(&pair.managed, &signed_up(true)).await;
    assert!(pair.copy(FIRST).await.expect("the copy").is_some());
    let paired = format!("select id::text from app.auth_users where auth_id = '{early}'");
    assert_eq!(text(&pair.to, &paired).await, ALICE);
    pair.close(&url).await;
}

/// Amplify documents no way to choose an account's id, so the copy joins whichever one it answers with.
#[tokio::test]
async fn r9324010_an_id_amplify_makes_itself_is_joined_to_the_player_it_was_made_for() {
    let _one_at_a_time = PG_SERIAL.lock().await;
    let Some(url) = database_url().filter(|_| super::on_amplify()) else { return };
    let pair = Pair::new(&url).await;
    run(&pair.from, &players()).await;
    pair.own_ids.store(true, Ordering::Relaxed);
    assert!(pair.copy(FIRST).await.expect("the copy").is_some());
    let paired = "select string_agg(concat_ws(' ', a.id, u.id, u.email), '; ' order by u.id)
                    from app.auth_users a join auth.\"user\" u on u.id = a.auth_id";
    assert_eq!(
        text(&pair.managed, paired).await,
        format!("{ALICE} z0 alice@example.test; {BOB} z1 bob@example.test")
    );
    pair.close(&url).await;
}

#[tokio::test]
async fn r9324007_a_copy_that_cannot_be_whole_leaves_amplify_as_it_was() {
    let _one_at_a_time = PG_SERIAL.lock().await;
    let Some(url) = database_url().filter(|_| super::on_amplify()) else { return };
    let pair = Pair::new(&url).await;
    run(&pair.from, &players()).await;
    // Staging's Supabase has it and no migration makes it: it is left behind, and stops nothing.
    run(&pair.from, "create table public.keepalive (id int primary key, pinged_at timestamptz not null)")
        .await;
    let everything = [rows_of("public.cards"), rows_of("app.settings"), LEFT_OPEN.to_string()];
    let mut before = Vec::new();
    for sql in &everything {
        before.push(text(&pair.to, sql).await);
    }
    for (broken, mended, said) in [
        (
            "alter table public.profiles add column extra int",
            "alter table public.profiles drop column extra",
            "public.profiles is not the same table",
        ),
        (
            "create table public.unheard_of (id int)",
            "drop table public.unheard_of",
            "public.unheard_of is not the same table",
        ),
        (
            "alter table auth.users add column banned_until timestamptz;
             update auth.users set banned_until = now() + interval '1 day' where email = 'bob@example.test'",
            "update auth.users set banned_until = null",
            "1 are banned",
        ),
        (
            "update auth.users set email = null where email = 'bob@example.test'",
            "update auth.users set email = 'bob@example.test' where email is null",
            "1 of the accounts to keep have no address",
        ),
    ] {
        run(&pair.from, broken).await;
        let refused = pair.copy(FIRST).await.expect_err(said).to_string();
        assert!(refused.contains(said), "{refused}");
        for (sql, before) in everything.iter().zip(&before) {
            assert_eq!(&text(&pair.to, sql).await, before, "after: {said}");
        }
        run(&pair.from, mended).await;
    }
    assert!(pair.copy(FIRST).await.expect("mended").is_some());
    pair.close(&url).await;
}

const CAROL: &str = "ca401000-0000-4000-8000-000000000005";

/// The owner's call of 2026-12-27: only the accounts named move, and the statistics move whole.
#[tokio::test]
async fn r9324008_a_player_not_kept_leaves_what_a_deleted_one_does_and_a_kept_one_can_play() {
    let _one_at_a_time = PG_SERIAL.lock().await;
    let Some(url) = database_url().filter(|_| super::on_amplify()) else { return };
    let pair = Pair::new(&url).await;
    let finished = "c0de0000-0000-4000-8000-000000000006";
    run(&pair.from, &players()).await;
    run(
        &pair.from,
        &format!(
            "insert into public.matches (id, status, p1_profile_id, p2_profile_id, p1_deck, p2_deck,
                                         catalog_version, ceiling_at, seed)
               values ('{finished}', 'over', '{ALICE}', '{BOB}', '[\"a\"]', '[\"b\"]', 'core-1', now(), '\\x00');
             insert into public.match_actions (match_id, seq, player_id, player_seat, nonce, action, at)
               values ('{MATCH}', 1, '{ALICE}', 'p1', 'n1', '{{}}', now()),
                      ('{MATCH}', 2, '{BOB}', 'p2', 'n2', '{{}}', now()),
                      ('{finished}', 1, '{BOB}', 'p2', 'n1', '{{}}', now());
             insert into public.admin_actions (profile_id, route, request, before_value, after_value, at)
               values ('{BOB}', 'GET /api/admin/audit', '{{}}', '{{}}', '{{}}', now());"
        ),
    )
    .await;
    let statistics =
        ["public.card_totals", "public.card_tallies", "public.card_rollups", "public.game_records"];

    for wrong in ["", " , ", "alice@example.test"] {
        let refused = parse_keep(wrong).expect_err("no list").to_string();
        assert!(refused.starts_with("COPY_KEEP_ACCOUNTS") && !refused.contains("alice"), "{refused}");
    }
    let refused =
        pair.copy_keeping(&[ALICE, BOT], FIRST).await.expect_err("a bot has no account").to_string();
    assert!(refused.contains(&format!("no account {BOT}")), "{refused}");

    // Carol waits on her invite code, and no screen has made her a player yet.
    run(
        &pair.from,
        &format!(
            "insert into auth.users (id, email, email_confirmed_at) values ('{CAROL}', 'carol@example.test', now());
             delete from public.profiles where id = '{CAROL}'"
        ),
    )
    .await;
    let keep = [ALICE, CAROL];
    let copied = pair.copy_keeping(&keep, FIRST).await.expect("the copy").expect("one was due");
    assert_eq!(copied.accounts, 2);
    let players =
        "select string_agg(concat_ws(' ', id, kind, status), '; ' order by id) from public.profiles";
    assert_eq!(
        text(&pair.to, players).await,
        format!("{ALICE} human active; {BOT} bot pending; {CAROL} human active")
    );
    let matches = "select string_agg(concat_ws(' ', id, status, p1_profile_id, p2_profile_id), '; ')
                     from public.matches";
    assert_eq!(text(&pair.to, matches).await, format!("{finished} over {ALICE}"));
    let moves = "select string_agg(concat_ws(' ', match_id, seq, player_seat, player_id), '; ') from public.match_actions";
    assert_eq!(text(&pair.to, moves).await, format!("{finished} 1 p2"), "the finished game keeps its moves");
    let playing = format!("select current_match_id::text from public.profiles where id = '{ALICE}'");
    assert_eq!(text(&pair.to, &playing).await, "", "her unfinished game left with its other player");
    assert_eq!(text(&pair.to, "select count(*)::text from public.admin_actions").await, "1");
    for table in statistics {
        assert_eq!(text(&pair.to, &rows_of(table)).await, text(&pair.from, &rows_of(table)).await, "{table}");
    }
    let made = "select string_agg(concat_ws(' ', id, email, \"emailVerified\"), '; ' order by email) from auth.\"user\"";
    assert_eq!(
        text(&pair.managed, made).await,
        format!("{ALICE} alice@example.test t; {CAROL} carol@example.test t")
    );
    assert_eq!(text(&pair.to, LEFT_OPEN).await, text(&pair.from, LEFT_OPEN).await);
    assert_eq!(
        text(&pair.from, "select count(*)::text from public.profiles").await,
        "3",
        "Supabase keeps all"
    );
    pair.close(&url).await;
}

/// `app` holds what each database keeps for itself, so a table added there has to be decided on: copied, as
/// `app.settings` is, or named here.
#[tokio::test]
async fn r9324007_every_table_outside_public_is_copied_or_known_to_stay() {
    let _one_at_a_time = PG_SERIAL.lock().await;
    let Some(url) = database_url().filter(|_| super::on_amplify()) else { return };
    let held = "select string_agg(relname, ' ' order by relname) from pg_class
                 where relnamespace = 'app'::regnamespace and relkind in ('r', 'p')";
    assert_eq!(
        text(&url, held).await,
        "auth_users migrations seat_epoch second_factors session_proofs settings"
    );
}
