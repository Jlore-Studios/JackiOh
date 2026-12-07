//! SPEC §11 R5369000: each read of the statistics' tables is served by the key or index meant for it,
//! in every shape of filters. sqlx prepares its statements and Postgres may keep a generic plan after
//! a few runs, which cannot seek a patch only known at run time: a read of one patch through
//! `($n::text is null or patch = $n::text)` scans the table. So each read is planned generically
//! (`explain (generic_plan)`, Postgres 16) over tables sized so a seek and a scan differ, failing on
//! a `Seq Scan` where a read naming a patch should seek, and on an `IS NULL` left in any plan
//! condition. Database only (`DATABASE_URL`, `tests/db/run.sh`); without one it returns.

use serde_json::Value;
use sqlx::{AssertSqlSafe, PgPool, Row};

use jackioh_server::db::migrate::MIGRATIONS;
use jackioh_server::db::pg::{
    Beside, GAME_RECORDS_FOLD_PENDING_SQL, STATS_DECKLISTS_SQL, StatsFilters, card_tallies_load_sql,
    game_records_list_sql, game_totals_load_sql, record_totals_load_sql,
};

use super::contract::{PG_SERIAL, admin_client, database_url};

const STATS_TABLES: &str = "truncate public.game_records, public.record_totals, public.game_totals,
  public.card_tallies, public.card_totals, public.card_rollups, public.card_thin_tallies,
  public.decklist_totals";

/// 40 patches of 100 cards in each source, mode and pilot: 48 000 rows a table, where a seek of one
/// patch and a scan are told apart. The thin and rollup tables hold other patch names than
/// `card_tallies`, as a rolled-up table does.
const CARDS_SEEDED: i64 = 48_000;

const SEED: &str = "
insert into public.card_tallies (patch, source, mode, pilot, card)
  select 'v' || p, s, m, pl, 'card-' || c
    from generate_series(1, 40) p, generate_series(1, 100) c, unnest(array['live', 'dev']) s,
         unnest(array['bo1', 'bo3', 'random']) m, unnest(array['human', 'ai']) pl;
insert into public.card_totals (patch, source, mode, pilot, card)
  select patch, source, mode, pilot, card from public.card_tallies;
insert into public.card_thin_tallies (patch, source, mode, pilot, card)
  select 'w' || p, s, m, pl, 'card-' || c
    from generate_series(1, 40) p, generate_series(1, 100) c, unnest(array['live', 'dev']) s,
         unnest(array['bo1', 'bo3', 'random']) m, unnest(array['human', 'ai']) pl;
insert into public.card_rollups (patch, source, mode, pilot, card)
  select 'r' || p, s, m, pl, 'card-' || c
    from generate_series(1, 40) p, generate_series(1, 100) c, unnest(array['live', 'dev']) s,
         unnest(array['bo1', 'bo3', 'random']) m, unnest(array['human', 'ai']) pl;
insert into public.record_totals (patch, source, mode, p1_pilot, p2_pilot, records)
  select 'v' || p, s, m, a, b, 5
    from generate_series(1, 300) p, unnest(array['live', 'dev']) s, unnest(array['bo1', 'bo3', 'random']) m,
         unnest(array['human', 'ai']) a, unnest(array['human', 'ai']) b;
insert into public.game_totals (patch, source, mode, p1_pilot, p2_pilot, total)
  select 'v' || p, s, m, a, b, '{\"games\": 5}'::jsonb
    from generate_series(1, 300) p, unnest(array['live', 'dev']) s, unnest(array['bo1', 'bo3', 'random']) m,
         unnest(array['human', 'ai']) a, unnest(array['human', 'ai']) b;
insert into public.decklist_totals (patch, list, deck, games, wins, first_record, first_seat)
  select 'v' || p, 'list-' || n, '[\"core-001\"]'::jsonb, 1, 1, 'rec-' || n, 0
    from generate_series(1, 40) p, generate_series(1, 1000) n;
insert into public.game_records (id, source, mode, patch, record, folded, recorded_at)
  select id, s, m, patch,
         case when n % 20 = 0 or n > 195
              then jsonb_build_object('id', id, 'source', s, 'mode', m, 'patch', patch) end,
         n <= 195, now() - (n || ' hours')::interval
    from (select case when s = 'dev' then 'dev:' else '' end || 'v' || p || ':' || m || ':' || n as id,
                 s, m, 'v' || p as patch, n
            from generate_series(1, 40) p, unnest(array['live', 'dev']) s,
                 unnest(array['bo1', 'bo3', 'random']) m, generate_series(1, 200) n) q;
analyze public.game_records, public.record_totals, public.game_totals, public.card_tallies,
  public.card_totals, public.card_rollups, public.card_thin_tallies, public.decklist_totals;";

struct Read {
    name: String,
    sql: String,
    served: bool,
}

fn purge_scan_sql() -> String {
    let (_, migration) = MIGRATIONS
        .iter()
        .find(|(name, _)| *name == "0041_card_totals.sql")
        .expect("migration 0041");
    let from = migration
        .find("update public.game_records g")
        .expect("the purge's update");
    let statement = &migration[from..];
    statement[..statement.find(';').expect("the update's end")]
        .replace("p_game_records_before", "$1::timestamptz")
}

/// Every read of the statistics' tables in every shape of filters. Not `stats_card_patches_held`'s
/// probe (R5368000): it names no filter, and its `Seq Scan` under each `exists` stops at its first
/// row, which the planner prices below a seek when a patch holds a few of every hundred rows.
fn reads() -> Vec<Read> {
    let mut reads = Vec::new();
    for filters in StatsFilters::shapes(false) {
        let shape = format!("{filters:?}");
        reads.push(Read {
            name: format!("record_totals {shape}"),
            sql: record_totals_load_sql(filters),
            served: filters.patch,
        });
        reads.push(Read {
            name: format!("game_totals {shape}"),
            sql: game_totals_load_sql(filters),
            served: filters.patch,
        });
        reads.push(Read {
            name: format!("game_records_list {shape}"),
            sql: game_records_list_sql(filters),
            served: filters.patch,
        });
    }
    for drills in [false, true] {
        for filters in StatsFilters::shapes(true) {
            // Drills are read for one patch only (`StatsTotalsQuery::drills`); a list's drill join
            // reads `card_totals` whole.
            if drills && filters.patches {
                continue;
            }
            for beside in [Beside::Thin, Beside::Rollups] {
                reads.push(Read {
                    name: format!("card totals {beside:?} drills={drills} {filters:?}"),
                    sql: card_tallies_load_sql(drills, filters, beside),
                    served: filters.patch || filters.patches,
                });
            }
        }
    }
    for (name, sql) in [
        ("the fold's scan", GAME_RECORDS_FOLD_PENDING_SQL.to_string()),
        ("decklists", STATS_DECKLISTS_SQL.to_string()),
        ("the purge's scan", purge_scan_sql()),
    ] {
        reads.push(Read {
            name: name.to_string(),
            sql,
            served: true,
        });
    }
    reads
}

fn nodes<'a>(node: &'a Value, into: &mut Vec<&'a Value>) {
    into.push(node);
    if let Some(children) = node.get("Plans").and_then(Value::as_array) {
        for child in children {
            nodes(child, into);
        }
    }
}

async fn plan_failures(admin: &PgPool, read: &Read) -> Vec<String> {
    let rows = sqlx::raw_sql(AssertSqlSafe(format!(
        "explain (generic_plan, format json) {}",
        read.sql
    )))
    .fetch_all(admin)
    .await
    .unwrap_or_else(|error| panic!("{}: explain: {error}\n{}", read.name, read.sql));
    let plan: Value = rows[0].try_get(0).expect("the plan's JSON");
    let mut all = Vec::new();
    nodes(&plan[0]["Plan"], &mut all);
    let mut failures = Vec::new();
    for node in all {
        if read.served && node["Node Type"] == "Seq Scan" {
            failures.push(format!(
                "{}: a Seq Scan of {}\n{}",
                read.name, node["Relation Name"], read.sql
            ));
        }
        for condition in ["Filter", "Index Cond", "Recheck Cond"] {
            if let Some(text) = node.get(condition).and_then(Value::as_str)
                && text.contains("IS NULL")
            {
                failures.push(format!(
                    "{}: a catch-all in the {condition}: {text}\n{}",
                    read.name, read.sql
                ));
            }
        }
    }
    failures
}

/// Not `enable_seqscan = off`: with it off the catch-all's plan is an index scan too, and passes.
#[tokio::test]
async fn r5369000_every_statistics_read_is_served_by_its_key() {
    let _one_at_a_time = PG_SERIAL.lock().await;
    let Some(url) = database_url() else {
        return;
    };
    let admin = admin_client(&url).await;
    sqlx::raw_sql(STATS_TABLES)
        .execute(&admin)
        .await
        .expect("empty the statistics' tables");
    sqlx::raw_sql(SEED)
        .execute(&admin)
        .await
        .expect("seed the statistics' tables");
    let seeded: i64 = sqlx::query_scalar("select count(*) from public.card_tallies")
        .fetch_one(&admin)
        .await
        .expect("count card_tallies");
    assert_eq!(
        seeded, CARDS_SEEDED,
        "the seed's size is what makes the planner choose"
    );

    let mut failures = Vec::new();
    for read in reads() {
        failures.extend(plan_failures(&admin, &read).await);
    }
    sqlx::raw_sql(STATS_TABLES)
        .execute(&admin)
        .await
        .expect("empty the statistics' tables");
    admin.close().await;
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}
