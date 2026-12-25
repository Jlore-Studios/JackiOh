//! R5476000 (#7238): a lobby's close or start finds its invited friends through migration 0115's
//! `notifications_lobby_invite_subject_idx`, in the generic plan the server prepares, as `admin_plans.rs`
//! holds R6080000's lookups. Database only (`DATABASE_URL`, `tests/db/run.sh`); without one it returns.

use serde_json::Value;
use sqlx::{AssertSqlSafe, PgPool, Row};

use jackioh_server::notifications::store::INVITEES_SQL;

use jackioh_server::db::kind::query_text;

use super::contract::{PG_SERIAL, TRUNCATE, admin_client, database_url};

const ACCOUNTS: i64 = 1_000;
const FEED: i64 = 40;
/// One row in 20 is an invite, spread over 200 lobby codes: a few invite rows among many of other kinds,
/// where a seek of one code and a walk of every feed differ.
const INVITES: i64 = ACCOUNTS * FEED / 20;
const CODES: i64 = 200;

const SEED: &str = "
insert into auth.users (id, email, email_confirmed_at)
  select gen_random_uuid(), format('plan-7238-%s@example.test', n), now() from generate_series(1, 1000) n;
insert into public.notifications (profile_id, kind, subject, created_at)
  select u.id,
         case when n % 20 = 0 then 'lobbyInvite'
              else (array['dailyMove', 'dailyEnded', 'dailyChallenge', 'dailyAnswered', 'friendRequest',
                          'friendAccepted', 'replayShared'])[n % 7 + 1] end,
         case when n % 20 = 0 then format('L7238-%s', (u.k * 2 + n / 20) % 200)
              else format('p7238-%s-%s', u.k, n) end,
         1000000000000 + n
    from (select id, row_number() over (order by id) as k from public.profiles) u
   cross join generate_series(1, 40) as n;
analyze auth.users, public.profiles, public.notifications;";

fn nodes<'a>(node: &'a Value, into: &mut Vec<&'a Value>) {
    into.push(node);
    if let Some(children) = node.get("Plans").and_then(Value::as_array) {
        for child in children {
            nodes(child, into);
        }
    }
}

async fn plan_failures(admin: &PgPool) -> Vec<String> {
    let rows = sqlx::raw_sql(AssertSqlSafe(format!("explain (generic_plan, format json) {INVITEES_SQL}")))
        .fetch_all(admin)
        .await
        .unwrap_or_else(|error| panic!("explain: {error}\n{INVITEES_SQL}"));
    let plan: Value = rows[0].try_get(0).expect("the plan's JSON");
    let mut all = Vec::new();
    nodes(&plan[0]["Plan"], &mut all);
    let mut failures = Vec::new();
    for node in &all {
        if node["Node Type"] == "Seq Scan" {
            failures.push(format!("a Seq Scan of {}", node["Relation Name"]));
        }
    }
    // `is not distinct from` still implies the index's predicate, so the planner may walk the whole index
    // and filter it: only a seek on `subject =` reads one lobby's invites.
    let seeks = all.iter().any(|node| {
        node["Index Name"] == "notifications_lobby_invite_subject_idx"
            && node.get("Index Cond").and_then(Value::as_str).is_some_and(|cond| cond.contains("subject = "))
    });
    if !seeks {
        failures.push("never seeks notifications_lobby_invite_subject_idx on `subject =`".to_string());
    }
    if !failures.is_empty() {
        failures.push(format!("the invitees read's plan: {:#}", plan[0]["Plan"]));
    }
    failures
}

/// Not `enable_seqscan = off`: with it off a scan's plan passes as an index scan (R5369000).
#[tokio::test]
async fn r5476000_the_invitees_lookup_reads_one_lobbys_invites_through_its_index() {
    let _one_at_a_time = PG_SERIAL.lock().await;
    let Some(url) = database_url() else {
        return;
    };
    let admin = admin_client(&url).await;
    sqlx::raw_sql(query_text(TRUNCATE)).execute(&admin).await.expect("truncate every table");
    sqlx::raw_sql(query_text(SEED)).execute(&admin).await.expect("seed the accounts and their feeds");
    let counted: (i64, i64, i64) = sqlx::query_as(
        "select (select count(*) from public.notifications),
                (select count(*) from public.notifications where kind = 'lobbyInvite'),
                (select count(distinct subject) from public.notifications where kind = 'lobbyInvite')",
    )
    .fetch_one(&admin)
    .await
    .expect("count the seed");
    assert_eq!(
        counted,
        (ACCOUNTS * FEED, INVITES, CODES),
        "the seed's shape is what makes the planner choose"
    );

    let failures = plan_failures(&admin).await;
    sqlx::raw_sql(query_text(TRUNCATE)).execute(&admin).await.expect("truncate every table");
    admin.close().await;
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}
