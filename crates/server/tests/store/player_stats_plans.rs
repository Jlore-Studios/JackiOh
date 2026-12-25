//! #6466: the public players list (`player_stats_list_public`, GET /api/stats/players; R654, R3911000,
//! R1436) reads through its indexes, with a search term and without, as #5369's statistics reads are held
//! (`stats_plans.rs`). sqlx prepares its statements and Postgres may keep a generic plan after a few
//! runs, so each statement is planned generically (`explain (generic_plan)`, Postgres 16) over tables
//! sized so a seek and a scan differ: the page with no term must walk 0098's
//! `player_stats_public_games_idx`, and a search must find its names through 0112's
//! `profiles_username_search_trgm_idx`, never read `profiles` whole; each of the two again after a
//! cursor (R6388000). None may leave an `IS NULL` in a plan condition (a catch-all's mark). Database only (`DATABASE_URL`, `tests/db/run.sh`); without one
//! it returns.

use serde_json::Value;
use sqlx::{AssertSqlSafe, PgPool, Row};

use jackioh_server::db::pg::{
    PLAYER_STATS_LIST_PUBLIC_AFTER_SQL, PLAYER_STATS_LIST_PUBLIC_SQL, PLAYER_STATS_SEARCH_PUBLIC_AFTER_SQL,
    PLAYER_STATS_SEARCH_PUBLIC_SQL,
};

use super::contract::{PG_SERIAL, TRUNCATE, admin_client, database_url};

/// 20 000 accounts with names that differ (an md5 prefix, a tenth of them tagged, a few banned) and
/// 16 000 stats rows, one in fifty private. Written with the triggers and foreign keys off (a superuser's
/// `session_replication_role`), so each table takes only the columns the read needs. The rows written
/// after the trigram index was built are moved out of its pending list, which the planner prices as read
/// whole, as a running database's autovacuum moves them.
const SEED: &str = "
set local session_replication_role = replica;
insert into public.profiles (id, kind, username_base, username_key, username_tag, status, created_at)
  select ('00000000-0000-4000-8000-' || lpad(n::text, 12, '0'))::uuid, 'human',
         'U' || left(md5(n::text), 10), 'u' || left(md5(n::text), 10),
         case when n % 10 = 0 then n % 97 + 1 end,
         case when n % 400 = 0 then 'banned' else 'active' end,
         timestamptz '2026-01-01' + (n || ' minutes')::interval
    from generate_series(1, 20000) n;
insert into public.player_stats (profile_id, stats, is_private, updated_at)
  select ('00000000-0000-4000-8000-' || lpad(n::text, 12, '0'))::uuid,
         jsonb_build_object('games', n % 500, 'wins', n % 250),
         n % 50 = 0,
         timestamptz '2026-01-01' + (n || ' seconds')::interval
    from generate_series(1, 16000) n;
select gin_clean_pending_list(indexrelid::regclass)
  from pg_index where indexrelid = to_regclass('public.profiles_username_search_trgm_idx');
analyze public.profiles, public.player_stats;";

const SEEDED_PROFILES: i64 = 20_000;

fn nodes<'a>(node: &'a Value, into: &mut Vec<&'a Value>) {
    into.push(node);
    if let Some(children) = node.get("Plans").and_then(Value::as_array) {
        for child in children {
            nodes(child, into);
        }
    }
}

/// The plan's nodes, as JSON, and its whole text for the failure message.
async fn plan(admin: &PgPool, name: &str, sql: &str) -> (Vec<Value>, String) {
    let rows = sqlx::raw_sql(AssertSqlSafe(format!("explain (generic_plan, format json) {sql}")))
        .fetch_all(admin)
        .await
        .unwrap_or_else(|error| panic!("{name}: explain: {error}\n{sql}"));
    let plan: Value = rows[0].try_get(0).expect("the plan's JSON");
    let mut all = Vec::new();
    nodes(&plan[0]["Plan"], &mut all);
    let text = serde_json::to_string_pretty(&plan).expect("the plan prints");
    (all.into_iter().cloned().collect(), text)
}

fn uses_index(nodes: &[Value], index: &str) -> bool {
    nodes.iter().any(|node| node["Index Name"] == index)
}

fn leaves_is_null(nodes: &[Value]) -> bool {
    nodes.iter().any(|node| {
        ["Filter", "Index Cond", "Recheck Cond", "Join Filter", "Hash Cond"].iter().any(|condition| {
            node.get(condition).and_then(Value::as_str).is_some_and(|text| text.contains("IS NULL"))
        })
    })
}

#[tokio::test]
async fn player_stats_reads_through_their_indexes() {
    let _one_at_a_time = PG_SERIAL.lock().await;
    let Some(url) = database_url() else {
        return;
    };
    let admin = admin_client(&url).await;
    sqlx::raw_sql(jackioh_server::db::kind::query_text(TRUNCATE))
        .execute(&admin)
        .await
        .expect("truncate every table");
    sqlx::raw_sql(AssertSqlSafe(format!("begin; {SEED} commit;")))
        .execute(&admin)
        .await
        .expect("seed profiles and player_stats");
    let seeded: i64 = sqlx::query_scalar("select count(*) from public.profiles")
        .fetch_one(&admin)
        .await
        .expect("count profiles");
    assert_eq!(seeded, SEEDED_PROFILES, "the seed's size is what makes the planner choose");

    let mut failures = Vec::new();
    for (name, sql, searches) in [
        ("the page", PLAYER_STATS_LIST_PUBLIC_SQL, false),
        ("the page after a cursor", PLAYER_STATS_LIST_PUBLIC_AFTER_SQL, false),
        ("the search", PLAYER_STATS_SEARCH_PUBLIC_SQL, true),
        ("the search after a cursor", PLAYER_STATS_SEARCH_PUBLIC_AFTER_SQL, true),
    ] {
        let (nodes, text) = plan(&admin, name, sql).await;
        if searches {
            if !uses_index(&nodes, "profiles_username_search_trgm_idx") {
                failures.push(format!("{name} does not read profiles_username_search_trgm_idx:\n{text}"));
            }
            if nodes.iter().any(|node| node["Node Type"] == "Seq Scan" && node["Relation Name"] == "profiles")
            {
                failures.push(format!("{name} reads profiles whole:\n{text}"));
            }
        } else if !uses_index(&nodes, "player_stats_public_games_idx") {
            failures.push(format!("{name} does not walk player_stats_public_games_idx:\n{text}"));
        }
        if leaves_is_null(&nodes) {
            failures.push(format!("{name} leaves an IS NULL in a condition:\n{text}"));
        }
    }
    sqlx::raw_sql(jackioh_server::db::kind::query_text(TRUNCATE))
        .execute(&admin)
        .await
        .expect("truncate every table");
    admin.close().await;
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}
