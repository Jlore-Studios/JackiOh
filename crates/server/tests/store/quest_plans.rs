//! #7237: `replaces_left`'s count of the day's quest replaces (R2210000) reads migration 0116's
//! `quest_grants_profile_change_reason_at_idx` with both of the day's bounds in its `Index Cond`, in the generic
//! plan the server prepares, as `notifications_plans.rs` holds #7238's lookup. `quest_grants_profile_idx`
//! (0045) would serve the read without a `Seq Scan` too, filtering every row the account ever wrote by day, so
//! this test asks for the seek itself. Database only (`DATABASE_URL`, `tests/db/run.sh`); without one it
//! returns.

use serde_json::Value;
use sqlx::{AssertSqlSafe, PgPool, Row};

use jackioh_server::economy::store::QUESTS_REMOVED_COUNT_SQL;

use super::contract::{PG_SERIAL, TRUNCATE, admin_client, database_url};

const ACCOUNTS: i64 = 20;
const ROWS: i64 = 3_000;
/// One row in 100 is a replace (`removed`, reason `quest`): a few among each account's thousands of
/// `progressed` and `arrived` rows, three hours apart over 375 days, where a seek of one day and a walk of the
/// account's history differ.
const REMOVED: i64 = ACCOUNTS * ROWS / 100;
const INDEX: &str = "quest_grants_profile_change_reason_at_idx";

const SEED: &str = "
insert into auth.users (id, email, email_confirmed_at)
  select gen_random_uuid(), format('plan-7237-%s@example.test', n), now() from generate_series(1, 20) n;
insert into public.quest_grants (profile_id, quest_id, change, progress, reason, at)
  select p.id, format('q7237-%s', n % 7),
         case when n % 100 = 0 then 'removed' when n % 3 = 0 then 'arrived' else 'progressed' end,
         case when n % 100 <> 0 and n % 3 <> 0 then 1 else 0 end,
         case when n % 100 = 0 then 'quest' else 'game' end,
         timestamptz '2026-01-01' + n * interval '3 hours'
    from public.profiles p
   cross join generate_series(1, 3000) as n;
analyze auth.users, public.profiles, public.quest_grants;";

fn nodes<'a>(node: &'a Value, into: &mut Vec<&'a Value>) {
    into.push(node);
    if let Some(children) = node.get("Plans").and_then(Value::as_array) {
        for child in children {
            nodes(child, into);
        }
    }
}

async fn plan_failures(admin: &PgPool) -> Vec<String> {
    let rows = sqlx::raw_sql(AssertSqlSafe(format!(
        "explain (generic_plan, format json) {QUESTS_REMOVED_COUNT_SQL}"
    )))
    .fetch_all(admin)
    .await
    .unwrap_or_else(|error| panic!("explain: {error}\n{QUESTS_REMOVED_COUNT_SQL}"));
    let plan: Value = rows[0].try_get(0).expect("the plan's JSON");
    let mut all = Vec::new();
    nodes(&plan[0]["Plan"], &mut all);
    let mut failures = Vec::new();
    for node in &all {
        if node["Node Type"] == "Seq Scan" {
            failures.push(format!("a Seq Scan of {}", node["Relation Name"]));
        }
        // A bitmap heap scan repeats its index's conditions as `Recheck Cond`, which is no filter.
        if let Some(filter) = node.get("Filter").and_then(Value::as_str)
            && (filter.contains("at >") || filter.contains("at <"))
        {
            failures.push(format!("a day bound filtered, not sought: {filter}"));
        }
    }
    let seeks = all.iter().any(|node| {
        node["Index Name"] == INDEX
            && node
                .get("Index Cond")
                .and_then(Value::as_str)
                .is_some_and(|cond| cond.contains("at >= ") && cond.contains("at < "))
    });
    if !seeks {
        failures.push(format!("never reads {INDEX} with both day bounds in its Index Cond"));
    }
    if !failures.is_empty() {
        failures.push(format!("the replaces count's plan: {:#}", plan[0]["Plan"]));
    }
    failures
}

/// Not `enable_seqscan = off`: with it off a scan's plan passes as an index scan (R5369000).
#[tokio::test]
async fn quests_removed_count_reads_one_day_through_its_index() {
    let _one_at_a_time = PG_SERIAL.lock().await;
    let Some(url) = database_url() else {
        return;
    };
    let admin = admin_client(&url).await;
    sqlx::raw_sql(TRUNCATE).execute(&admin).await.expect("truncate every table");
    sqlx::raw_sql(SEED).execute(&admin).await.expect("seed the accounts and their quest ledgers");
    let counted: (i64, i64) = sqlx::query_as(
        "select (select count(*) from public.quest_grants),
                (select count(*) from public.quest_grants where change = 'removed' and reason = 'quest')",
    )
    .fetch_one(&admin)
    .await
    .expect("count the seed");
    assert_eq!(counted, (ACCOUNTS * ROWS, REMOVED), "the seed's shape is what makes the planner choose");

    let failures = plan_failures(&admin).await;
    sqlx::raw_sql(TRUNCATE).execute(&admin).await.expect("truncate every table");
    admin.close().await;
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}
