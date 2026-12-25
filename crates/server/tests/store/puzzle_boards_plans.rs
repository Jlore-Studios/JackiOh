//! R8362001 (#8362): every puzzle leaderboard's page walks the index in its own order (migrations 0124 and
//! 0129), first page and after a cursor, so a page never sorts the players. Planned generically over tables sized
//! so a walk and a sort differ, as `player_stats_plans.rs` plans the players list. Database only
//! (`DATABASE_URL`, `tests/db/run.sh`); without one it returns. R9094000 (#9094): so is the puzzle log purge,
//! which reads migration 0130's index.

use serde_json::Value;
use sqlx::{AssertSqlSafe, Row};

use jackioh_server::puzzles::boards::{BoardKey, board_page_sql, board_standing_sql};
use jackioh_server::puzzles::store::PUZZLE_LOGS_PURGE_SQL;

use super::contract::{PG_SERIAL, TRUNCATE, admin_client, database_url};

/// 20 000 accounts, each with a puzzle row, its counts spread and tied and half its ratings under the minimums.
const SEED: &str = "
set local session_replication_role = replica;
insert into public.profiles (id, kind, username_base, username_key, status, created_at)
  select ('00000000-0000-4000-8000-' || lpad(n::text, 12, '0'))::uuid, 'human',
         'U' || left(md5(n::text), 10), 'u' || left(md5(n::text), 10),
         case when n % 400 = 0 then 'banned' else 'active' end, timestamptz '2026-01-01'
    from generate_series(1, 20000) n;
insert into public.puzzle_profiles (profile_id, puzzle_rating, puzzle_deviation, puzzle_volatility, puzzle_rated,
                                    battle_rating, battle_deviation, battle_volatility, battle_games,
                                    solved_easy, solved_medium, solved_hard, daily_easy, daily_medium, daily_hard,
                                    rush_easy, rush_medium, rush_hard, rush_mixed, updated_at)
  select ('00000000-0000-4000-8000-' || lpad(n::text, 12, '0'))::uuid, 1000 + (n * 7919) % 1500, 80, 0.06, n % 40,
         1000 + (n * 104729) % 1500, 80, 0.06, n % 20,
         n % 300, n % 211, n % 97, n % 60, n % 41, n % 29, n % 31, n % 23, n % 17, n % 37, 1
    from generate_series(1, 20000) n;
analyze public.profiles, public.puzzle_profiles;";

fn nodes(node: &Value, into: &mut Vec<Value>) {
    into.push(node.clone());
    for child in node.get("Plans").and_then(Value::as_array).into_iter().flatten() {
        nodes(child, into);
    }
}

#[tokio::test]
async fn r8362001_a_board_page_walks_its_index() {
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
        .expect("seed profiles and puzzle_profiles");

    let mut failures = Vec::new();
    for key in BoardKey::every() {
        for (name, sql, page) in [
            ("the page", board_page_sql(key, false), true),
            ("the page after a cursor", board_page_sql(key, true), true),
            ("the standing", board_standing_sql(key), false),
        ] {
            let rows = sqlx::raw_sql(AssertSqlSafe(format!("explain (generic_plan, format json) {sql}")))
                .fetch_all(&admin)
                .await
                .unwrap_or_else(|error| panic!("{key:?} {name}: explain: {error}\n{sql}"));
            let plan: Value = rows[0].try_get(0).expect("the plan's JSON");
            let mut all = Vec::new();
            nodes(&plan[0]["Plan"], &mut all);
            let walks = all.iter().any(|node| {
                node["Relation Name"] == "puzzle_profiles"
                    && node["Index Name"].as_str().is_some_and(|index| index != "puzzle_profiles_pkey")
            });
            // An incremental sort only orders one value's ties, so it reads no further than a page.
            let sorts = all.iter().any(|node| node["Node Type"] == "Sort");
            if page && (!walks || sorts) {
                failures.push(format!("{key:?} {name} does not walk its index:\n{plan:#}"));
            }
        }
    }
    sqlx::raw_sql(jackioh_server::db::kind::query_text(TRUNCATE))
        .execute(&admin)
        .await
        .expect("truncate every table");
    admin.close().await;
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

/// 20 000 attempts, one in twenty still holding its log, as a table some passes have been over.
const ATTEMPTS_SEED: &str = "
set local session_replication_role = replica;
insert into public.puzzle_attempts (id, profile_id, puzzle_id, mode, rated, solved, counted, log, client_ms, at)
  select ('00000000-0000-4000-9000-' || lpad(n::text, 12, '0'))::uuid,
         ('00000000-0000-4000-8000-' || lpad(n::text, 12, '0'))::uuid, 'puzzle-' || n, 'infinite', true, false,
         false, case when n % 20 = 0 then '[{\"type\": \"endTurn\"}]'::jsonb else '[]'::jsonb end, 5000, n
    from generate_series(1, 20000) n;
analyze public.puzzle_attempts;";

#[tokio::test]
async fn r9094000_the_purge_reads_its_index() {
    let _one_at_a_time = PG_SERIAL.lock().await;
    let Some(url) = database_url() else {
        return;
    };
    let admin = admin_client(&url).await;
    sqlx::raw_sql(jackioh_server::db::kind::query_text(TRUNCATE))
        .execute(&admin)
        .await
        .expect("truncate every table");
    sqlx::raw_sql(AssertSqlSafe(format!("begin; {ATTEMPTS_SEED} commit;")))
        .execute(&admin)
        .await
        .expect("seed puzzle_attempts");
    let explain = format!("explain (generic_plan, format json) {PUZZLE_LOGS_PURGE_SQL}");
    let rows = sqlx::raw_sql(AssertSqlSafe(explain)).fetch_all(&admin).await.expect("explain");
    let plan: Value = rows[0].try_get(0).expect("the plan's JSON");
    sqlx::raw_sql(jackioh_server::db::kind::query_text(TRUNCATE))
        .execute(&admin)
        .await
        .expect("truncate every table");
    admin.close().await;

    let mut all = Vec::new();
    nodes(&plan[0]["Plan"], &mut all);
    assert!(all.iter().any(|node| node["Index Name"] == "puzzle_attempts_log_idx"), "{plan:#}");
    assert!(all.iter().all(|node| node["Node Type"] != "Seq Scan"), "{plan:#}");
}
