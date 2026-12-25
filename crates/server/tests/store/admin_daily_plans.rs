//! SPEC §11 R6026000: each read a day's build makes (`src/admin/daily.rs`) seeks the index meant for it,
//! as #5369's statistics reads do (`stats_plans.rs`): each is planned generically (`explain
//! (generic_plan)`, Postgres 16) over tables sized so a seek and a scan differ, failing on any `Seq Scan`.
//! Database only (`DATABASE_URL`, `tests/db/run.sh`); without one it returns.

use serde_json::Value;
use sqlx::{AssertSqlSafe, PgPool, Row};

use jackioh_server::admin::daily::{
    COHORT_SQL, COSMETICS_SQL, GAMES_SQL, JLORE_SQL, PACKS_SQL, PRACTICE_SQL, RUNS_SQL, TURNS_SQL, WAITS_SQL,
};

use super::contract::{PG_SERIAL, TRUNCATE, admin_client, database_url};

/// 20 000 accounts and 60 000 games over 400 days, each game with its ticket, four timings and its
/// ledger rows; a day holds a few hundred of each. Written with the triggers and foreign keys off (a
/// superuser's `session_replication_role`), so each table takes only the columns its read needs.
const SEED: &str = "
set local session_replication_role = replica;
insert into public.profiles (id, kind, username_base, username_key, created_at)
  select ('00000000-0000-4000-8000-' || lpad(n::text, 12, '0'))::uuid,
         case when n % 50 = 0 then 'bot' else 'human' end, 'P' || n, 'p' || n,
         timestamptz '2026-01-01' + (n || ' minutes')::interval * 30
    from generate_series(1, 20000) n;
insert into public.matches (id, status, seed, p1_profile_id, p2_profile_id, p1_deck, catalog_version, ceiling_at,
                            created_at, started_at, ended_at, mode, loadouts)
  select ('10000000-0000-4000-8000-' || lpad(n::text, 12, '0'))::uuid, 'over', 'seed', 
         ('00000000-0000-4000-8000-' || lpad((n % 20000 + 1)::text, 12, '0'))::uuid,
         ('00000000-0000-4000-8000-' || lpad(((n + 1 + n % 7) % 20000 + 1)::text, 12, '0'))::uuid,
         '[]', 'v1', timestamptz '2026-01-01' + (n || ' minutes')::interval * 10,
         timestamptz '2026-01-01' + (n || ' minutes')::interval * 10,
         timestamptz '2026-01-01' + (n || ' minutes')::interval * 10,
         timestamptz '2026-01-01' + (n || ' minutes')::interval * 10 + interval '10 minutes',
         case when n % 3 = 0 then 'bo1' end,
         jsonb_build_array(jsonb_build_object('automated', n % 20 = 0), jsonb_build_object('automated', false))
    from generate_series(1, 60000) n;
insert into public.results (match_id, p1_profile_id, p2_profile_id, reason, turns, p1_rating_before, p1_rating_after,
                            p2_rating_before, p2_rating_after, ended_at)
  select id, p1_profile_id, p2_profile_id, 'concede', 10, 1000, 1000, 1000, 1000, ended_at from public.matches;
insert into public.tickets (profile_id, rating, frozen_deck, catalog_version, status, enqueued_at, claimed_at, match_id, mode)
  select p1_profile_id, 1000, '[]', 'v1', 'claimed', created_at - interval '1 minute', created_at, id, 'bo1'
    from public.matches;
insert into public.queue_ticket_terms (ticket_id, ranked, token_id)
  select id, true, gen_random_uuid() from public.tickets where random() < 0.05;
insert into public.action_timings (match_id, seq, seat, action_kind, legal_count, turn, think_ms, first_in_turn, pilot)
  select m.id, s, case when s % 2 = 0 then 'p1' else 'p2' end, 'endTurn', 2, s / 2, 1000, true,
         case when s % 5 = 0 then 'ai' else 'human' end
    from public.matches m, generate_series(1, 4) s;
insert into public.daily_games (match_id, p1_profile_id, p2_profile_id, mode, per_move_days, clock, board, created_at)
  select id, p1_profile_id, p2_profile_id, 'bo1', 1, '{}', '{}', 0 from public.matches where mode is null and random() < 0.05;
insert into public.series (id, status, next_match_id, version, catalog_version, state)
  select gen_random_uuid(), 'over', id, 1, 'v1', jsonb_build_object('games', jsonb_build_array(jsonb_build_object('matchId', id::text)))
    from public.matches where mode is null and random() < 0.1;
insert into public.jlore_grants (profile_id, delta, reason, dev, at)
  select p1_profile_id, case when n % 4 = 0 then -30 else 50 end, case when n % 4 = 0 then 'pack_purchase' else 'game' end,
         false, created_at
    from public.matches, generate_series(1, 1) n;
insert into public.inventory_grants (profile_id, item, key, delta, reason, dev, at)
  select p1_profile_id, 'global_pack', '', case when n = 1 then 1 else -1 end,
         case when n = 1 then 'pack_purchase' else 'pack_open' end, false, created_at
    from public.matches, generate_series(1, 2) n;
insert into public.cosmetic_grants (profile_id, cosmetic_id, delta, reason, dev, at)
  select p1_profile_id, (select id from public.cosmetics limit 1), 1, 'pack_open', false, created_at from public.matches;
insert into public.practice_claim_counts (day, outcome, count)
  select date '2026-01-01' + d, o, 3 from generate_series(0, 400) d,
    unnest(array['paid', 'expired', 'unknown_seed', 'already_claimed']) o;
insert into public.run_daily (day, mode, floor, won, catalog, count)
  select date '2026-01-01' + d, m, f, w, 'v1', 2 from generate_series(0, 400) d, unnest(array['dungeon', 'assault']) m,
    generate_series(1, 10) f, unnest(array[true, false]) w;
analyze public.results, public.matches, public.tickets, public.action_timings, public.daily_games, public.series,
  public.jlore_grants, public.inventory_grants, public.cosmetic_grants, public.practice_claim_counts, public.run_daily,
  public.profiles, public.queue_ticket_terms;";

const SEEDED_RESULTS: i64 = 60_000;

const READS: [(&str, &str); 9] = [
    ("games", GAMES_SQL),
    ("waits", WAITS_SQL),
    ("turns", TURNS_SQL),
    ("cohort", COHORT_SQL),
    ("practice", PRACTICE_SQL),
    ("runs", RUNS_SQL),
    ("jlore", JLORE_SQL),
    ("packs", PACKS_SQL),
    ("cosmetics", COSMETICS_SQL),
];

fn nodes<'a>(node: &'a Value, into: &mut Vec<&'a Value>) {
    into.push(node);
    if let Some(children) = node.get("Plans").and_then(Value::as_array) {
        for child in children {
            nodes(child, into);
        }
    }
}

async fn scans(admin: &PgPool, name: &str, sql: &str) -> Vec<String> {
    let rows = sqlx::raw_sql(AssertSqlSafe(format!("explain (generic_plan, format json) {sql}")))
        .fetch_all(admin)
        .await
        .unwrap_or_else(|error| panic!("{name}: explain: {error}\n{sql}"));
    let plan: Value = rows[0].try_get(0).expect("the plan's JSON");
    let mut all = Vec::new();
    nodes(&plan[0]["Plan"], &mut all);
    all.into_iter()
        .filter(|node| node["Node Type"] == "Seq Scan")
        .map(|node| format!("{name}: a Seq Scan of {}\n{sql}", node["Relation Name"]))
        .collect()
}

#[tokio::test]
async fn r6026000_every_daily_figure_read_is_served_by_its_index() {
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
        .expect("seed the tables a build reads");
    let seeded: i64 = sqlx::query_scalar("select count(*) from public.results")
        .fetch_one(&admin)
        .await
        .expect("count results");
    assert_eq!(seeded, SEEDED_RESULTS, "the seed's size is what makes the planner choose");

    let mut failures = Vec::new();
    for (name, sql) in READS {
        failures.extend(scans(&admin, name, sql).await);
    }
    sqlx::raw_sql(jackioh_server::db::kind::query_text(TRUNCATE))
        .execute(&admin)
        .await
        .expect("truncate every table");
    admin.close().await;
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}
