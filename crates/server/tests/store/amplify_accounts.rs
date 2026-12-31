//! #9323: `db::amplify::account_seen`, on the Amplify half alone: Supabase has no such table.

use jackioh_server::config::SECOND_FACTOR_PROOF_SECONDS;
use jackioh_server::db::amplify::{Accounts, SeenAccount, account_seen};
use jackioh_server::db::kind::query_text;
use sqlx::postgres::{PgPool, PgPoolOptions};

use super::contract::{PG_SERIAL, TRUNCATE, database_url};

const AT_ONCE: usize = 8;
const ACCOUNTS: usize = 25;

pub(super) async fn emptied(url: &str) -> PgPool {
    let pool = PgPoolOptions::new().max_connections(AT_ONCE as u32).connect(url).await.expect("the pool");
    sqlx::raw_sql(query_text(TRUNCATE)).execute(&pool).await.expect("truncate every table");
    pool
}

/// The account as Amplify holds it, which only Amplify writes.
pub(super) async fn in_amplify(url: &str, auth_id: &str) {
    super::as_superuser(
        url,
        format!(
            "insert into auth.\"user\" (id, name, email) values ('{auth_id}', 'n', '{auth_id}@example.test')"
        ),
    )
    .await;
}

pub(super) async fn not_in_amplify(url: &str, like: &str) {
    super::as_superuser(url, format!("delete from auth.\"user\" where id like '{like}'")).await;
}

fn seen(auth_id: &str, email: &str, email_verified: bool) -> SeenAccount {
    SeenAccount { auth_id: auth_id.to_string(), email: Some(email.to_string()), email_verified }
}

async fn counts(pool: &PgPool) -> (i64, i64) {
    sqlx::query_as("select (select count(*) from app.auth_users), (select count(*) from public.profiles)")
        .fetch_one(pool)
        .await
        .expect("the counts")
}

#[tokio::test]
async fn first_requests_at_the_same_moment_make_one_row_one_id_and_one_profile() {
    let _one_at_a_time = PG_SERIAL.lock().await;
    let Some(url) = database_url().filter(|_| super::on_amplify()) else { return };
    not_in_amplify(&url, "zRace%").await;
    let pool = emptied(&url).await;
    // Every connection open first, so the calls really run side by side.
    let warm: Vec<_> = futures_util::future::join_all((0..AT_ONCE).map(|_| pool.acquire())).await;
    drop(warm);
    for n in 0..ACCOUNTS {
        let auth_id = format!("zRace{n:027}");
        in_amplify(&url, &auth_id).await;
        let account = seen(&auth_id, "race@example.test", n % 2 == 0);
        let ids = futures_util::future::join_all((0..AT_ONCE).map(|_| account_seen(&pool, &account))).await;
        let ids: std::collections::BTreeSet<String> =
            ids.into_iter().map(|id| id.expect("the write").expect("a live account")).collect();
        assert_eq!(ids.len(), 1, "{auth_id}: {ids:?}");
    }
    assert_eq!(counts(&pool).await, (ACCOUNTS as i64, ACCOUNTS as i64));
    not_in_amplify(&url, "zRace%").await;
    assert_eq!(counts(&pool).await, (0, 0), "deleted in Amplify, nothing stays");
    pool.close().await;
}

/// The same race held still: the second request arrives while the first's row is written and not committed.
#[tokio::test]
async fn a_second_first_request_waits_for_the_firsts_row_and_answers_its_id() {
    let _one_at_a_time = PG_SERIAL.lock().await;
    let Some(url) = database_url().filter(|_| super::on_amplify()) else { return };
    not_in_amplify(&url, "zHeld%").await;
    let pool = emptied(&url).await;
    let auth_id = "zHeld000000000000000000000000000";
    in_amplify(&url, auth_id).await;
    let mut first = pool.begin().await.expect("the first request");
    let made: String = sqlx::query_scalar(
        "insert into app.auth_users (auth_id, email) values ($1, 'held@example.test') returning id::text",
    )
    .bind(auth_id)
    .fetch_one(&mut *first)
    .await
    .expect("the first request's row");
    let account = seen(auth_id, "held@example.test", false);
    let mut second = Box::pin(account_seen(&pool, &account));
    assert!(
        tokio::time::timeout(std::time::Duration::from_millis(300), &mut second).await.is_err(),
        "the second request waits"
    );
    first.commit().await.expect("the first request commits");
    assert_eq!(second.await.expect("the second request"), Some(made));
    assert_eq!(counts(&pool).await, (1, 1));
    not_in_amplify(&url, "zHeld%").await;
    pool.close().await;
}

#[tokio::test]
async fn an_imported_player_keeps_their_uuid_and_a_new_one_gets_a_uuid_of_ours() {
    let _one_at_a_time = PG_SERIAL.lock().await;
    let Some(url) = database_url().filter(|_| super::on_amplify()) else { return };
    let (imported, new) = ("5b0e0f0e-77aa-4c0b-9a55-0d2f7a1c9323", "zNew0000000000000000000000000000");
    for auth_id in [imported, new] {
        not_in_amplify(&url, auth_id).await;
    }
    let pool = emptied(&url).await;
    for auth_id in [imported, new] {
        in_amplify(&url, auth_id).await;
    }
    let kept = account_seen(&pool, &seen(imported, "old@example.test", true)).await.expect("the write");
    assert_eq!(kept.as_deref(), Some(imported));
    let made = account_seen(&pool, &seen(new, "new@example.test", false)).await.expect("the write");
    let made = made.expect("a live account");
    assert!(uuid::Uuid::parse_str(&made).is_ok() && made != new, "{made}");
    let again = account_seen(&pool, &seen(new, "new@example.test", false)).await.expect("the read");
    assert_eq!(again, Some(made));
    for auth_id in [imported, new] {
        not_in_amplify(&url, auth_id).await;
    }
    pool.close().await;
}

#[tokio::test]
async fn a_later_session_check_brings_the_address_and_its_verification_up_to_date() {
    let _one_at_a_time = PG_SERIAL.lock().await;
    let Some(url) = database_url().filter(|_| super::on_amplify()) else { return };
    let auth_id = "zMail000000000000000000000000000";
    not_in_amplify(&url, auth_id).await;
    let pool = emptied(&url).await;
    in_amplify(&url, auth_id).await;
    let mut ids = std::collections::BTreeSet::new();
    // Signs up, verifies, changes address, verifies that, and comes back unchanged.
    for (email, verified) in [
        ("a@example.test", false),
        ("a@example.test", true),
        ("b@example.test", false),
        ("b@example.test", true),
        ("b@example.test", true),
    ] {
        ids.insert(account_seen(&pool, &seen(auth_id, email, verified)).await.expect("the write"));
        let held: (Option<String>, bool) = sqlx::query_as(
            "select email, email_confirmed_at is not null from app.auth_users where auth_id = $1",
        )
        .bind(auth_id)
        .fetch_one(&pool)
        .await
        .expect("the row");
        assert_eq!(held, (Some(email.to_string()), verified));
    }
    assert_eq!(ids.len(), 1, "one id throughout");
    not_in_amplify(&url, auth_id).await;
    pool.close().await;
}

#[tokio::test]
async fn an_account_amplify_no_longer_holds_makes_no_row() {
    let _one_at_a_time = PG_SERIAL.lock().await;
    let Some(url) = database_url().filter(|_| super::on_amplify()) else { return };
    let pool = emptied(&url).await;
    let gone =
        account_seen(&pool, &seen("zGone000000000000000000000000000", "gone@example.test", true)).await;
    assert_eq!(gone.expect("no error"), None);
    assert_eq!(counts(&pool).await, (0, 0));
    pool.close().await;
}

#[tokio::test]
async fn amplifys_data_api_can_read_write_and_call_nothing_of_ours() {
    let _one_at_a_time = PG_SERIAL.lock().await;
    let Some(url) = database_url().filter(|_| super::on_amplify()) else { return };
    let pool = PgPoolOptions::new().max_connections(1).connect(&url).await.expect("the pool");
    let (tables, open): (i64, Vec<String>) = sqlx::query_as(
        "with ours as (
           select c.oid, c.relname::text as name from pg_class c
            where c.relnamespace = 'public'::regnamespace and c.relkind in ('r', 'p', 'v', 'm')
         ), roles(name) as (values ('anon'), ('authenticated'))
         select (select count(*) from ours), array(
           select r.name || ' ' || o.name from ours o, roles r
            where has_any_column_privilege(r.name, o.oid, 'select, insert, update')
               or has_table_privilege(r.name, o.oid, 'delete, truncate')
           union all
           select r.name || ' ' || p.oid::regprocedure::text from pg_proc p, roles r
            where p.pronamespace = 'public'::regnamespace and has_function_privilege(r.name, p.oid, 'execute')
         )",
    )
    .fetch_one(&pool)
    .await
    .expect("the grants");
    assert!(tables > 50, "{tables} tables");
    assert_eq!(open, Vec::<String>::new());
    pool.close().await;
}

/// What a deletion asks Amplify to remove (`auth::amplify`): its own id for our player.
#[tokio::test]
async fn r9324000_our_player_is_found_again_by_our_id() {
    let _one_at_a_time = PG_SERIAL.lock().await;
    let Some(url) = database_url().filter(|_| super::on_amplify()) else { return };
    not_in_amplify(&url, "zOurs%").await;
    let pool = emptied(&url).await;
    let auth_id = "zOurs000000000000000000000000000";
    in_amplify(&url, auth_id).await;
    let accounts = Accounts::Pg(pool.clone());
    let ours =
        accounts.seen(&seen(auth_id, "ours@example.test", true)).await.expect("the write").expect("our id");
    assert_eq!(accounts.auth_id_of(&ours).await.expect("the read").as_deref(), Some(auth_id));
    let nobody = "00000000-0000-4000-8000-000000000000";
    assert_eq!(accounts.auth_id_of(nobody).await.expect("the read"), None);
    not_in_amplify(&url, "zOurs%").await;
    assert_eq!(accounts.auth_id_of(&ours).await.expect("the read"), None, "deleted in Amplify");
    pool.close().await;
}

/// R9324002's rows: a secret confirmed by its first code, each code good once, and all of it gone with the
/// app or the account.
#[tokio::test]
async fn r9324002_a_proof_is_one_sessions_and_a_code_is_used_once() {
    let _one_at_a_time = PG_SERIAL.lock().await;
    let Some(url) = database_url().filter(|_| super::on_amplify()) else { return };
    not_in_amplify(&url, "zApp%").await;
    let pool = emptied(&url).await;
    let auth_id = "zApp0000000000000000000000000000";
    in_amplify(&url, auth_id).await;
    let accounts = Accounts::Pg(pool.clone());
    let user =
        accounts.seen(&seen(auth_id, "app@example.test", true)).await.expect("the write").expect("our id");
    let (one, two) = ([1u8; 32], [2u8; 32]);
    let now = 1_800_000_000_000;
    let state = async |session, now| {
        let state = accounts.factor_state(&user, session, now).await.expect("the read");
        (state.on, state.proved)
    };

    assert!(accounts.start_factor(&user, b"first").await.expect("the write"));
    assert!(
        accounts.start_factor(&user, b"second").await.expect("the write"),
        "never confirmed, so replaced"
    );
    assert_eq!(state(&one, now).await, (false, false));
    assert!(
        !accounts.prove_factor(&user, b"first", 9, &one, now).await.expect("the write"),
        "a replaced secret"
    );
    assert!(accounts.prove_factor(&user, b"second", 9, &one, now).await.expect("the write"));
    assert_eq!((state(&one, now).await, state(&two, now).await), ((true, true), (true, false)));
    assert!(!accounts.start_factor(&user, b"third").await.expect("the write"), "confirmed, so kept");
    assert_eq!(accounts.factor_secret(&user).await.expect("the read").as_deref(), Some(&b"second"[..]));

    let (first, second) = tokio::join!(
        accounts.prove_factor(&user, b"second", 10, &two, now),
        accounts.prove_factor(&user, b"second", 10, &two, now),
    );
    assert_ne!(first.expect("the write"), second.expect("the write"), "one use of a code, not two at once");

    let later = now + SECOND_FACTOR_PROOF_SECONDS * 1000;
    assert_eq!(state(&one, later).await, (true, false), "out of date");
    assert!(accounts.prove_factor(&user, b"second", 11, &one, later).await.expect("the write"));
    let kept: i64 = sqlx::query_scalar("select count(*) from app.session_proofs")
        .fetch_one(&pool)
        .await
        .expect("a count");
    assert_eq!(kept, 1, "the proofs out of date went");

    accounts.remove_factor(&user).await.expect("the delete");
    assert_eq!(state(&one, later).await, (false, false));
    assert!(accounts.start_factor(&user, b"again").await.expect("the write"));
    assert!(accounts.prove_factor(&user, b"again", 12, &one, later).await.expect("the write"));
    not_in_amplify(&url, "zApp%").await;
    let left: i64 = sqlx::query_scalar(
        "select (select count(*) from app.second_factors) + (select count(*) from app.session_proofs)",
    )
    .fetch_one(&pool)
    .await
    .expect("a count");
    assert_eq!(left, 0, "gone with the account");
    pool.close().await;
}
