//! SPEC §11 R6080000: the dev dashboard's two player lookups each read through the index meant for them,
//! as R5369000's statistics reads are held (`stats_plans.rs`): planned generically (`explain
//! (generic_plan)`, Postgres 16), as sqlx's prepared statements may come to be, over tables sized so a
//! seek and a scan differ, failing on any `Seq Scan` and on an `IS NULL` left in a plan condition. The
//! player search must walk 0111's `profiles_username_key_c_idx` in its own order, sorting nothing; each
//! page of an account's matches must walk both seats' indexes of finished matches (0101). Database only
//! (`DATABASE_URL`, `tests/db/run.sh`); without one it returns.

use serde_json::Value;
use sqlx::{AssertSqlSafe, PgPool, Row};

use jackioh_server::db::pg::{
    MATCHES_OF_PROFILE_BEFORE_SQL, MATCHES_OF_PROFILE_SQL, PROFILES_SEARCH_USERNAME_SQL,
};

use super::contract::{PG_SERIAL, TRUNCATE, admin_client, database_url};

/// Accounts seeded, each with a username of its own, and matches among the first `PLAYERS` of them (500
/// in each seat, an account that plays a lot), each with a result, an action, a queue ticket and, for one
/// in ten, a series: thousands of rows in every relation the reads touch, where the planner prices a scan
/// above a seek, and an ordered walk of a seat's index above sorting the account's every match.
const ACCOUNTS: i64 = 5_000;
const MATCHES: i64 = 20_000;
const PLAYERS: i64 = 40;

const SEED: &str = "
insert into auth.users (id, email, email_confirmed_at)
  select gen_random_uuid(), format('plan-6080-%s@example.test', n), now() from generate_series(1, 5000) n;
update public.profiles p
   set username_base = 'Name' || q.n, username_key = 'name' || q.n, username_tag = null
  from (select id, row_number() over (order by id) as n from public.profiles) q
 where q.id = p.id;
with seats as (select id, row_number() over (order by id) as k from public.profiles)
insert into public.matches (id, status, seed, p1_profile_id, p2_profile_id, p1_deck, p2_deck,
                            catalog_version, ceiling_at, started_at, ended_at)
  select gen_random_uuid(), 'over', convert_to('p6080-' || n, 'UTF8'), a.id, b.id, '[]', '[]', 'core-1',
         now() - make_interval(mins => n), now() - make_interval(mins => n + 60), now() - make_interval(mins => n)
    from generate_series(1, 20000) as n
    join seats a on a.k = n % 40 + 1
    join seats b on b.k = (n + 7) % 40 + 1;
insert into public.results (match_id, p1_profile_id, p2_profile_id, winner_profile_id, reason, turns,
                            p1_rating_before, p1_rating_after, p2_rating_before, p2_rating_after, ended_at)
  select id, p1_profile_id, p2_profile_id, p1_profile_id, 'concede', 5, 1000, 1000, 1000, 1000, ended_at
    from public.matches;
insert into public.match_actions (match_id, seq, player_id, player_seat, nonce, action)
  select id, 1, p1_profile_id, 'p1', 'p6080', '{\"type\":\"endTurn\"}' from public.matches;
insert into public.tickets (profile_id, slot, rating, frozen_deck, catalog_version, status, match_id)
  select p1_profile_id, 1, 1000, '[]', 'core-1', 'claimed', id from public.matches;
insert into public.series (id, p1_profile_id, p2_profile_id, status, next_match_id, version, catalog_version,
                           state)
  select gen_random_uuid(), p1_profile_id, p2_profile_id, 'over', gen_random_uuid(), 0, 'core-1',
         jsonb_build_object('games', jsonb_build_array(jsonb_build_object('matchId', id::text)))
    from (select id, p1_profile_id, p2_profile_id, row_number() over (order by id) as n from public.matches) m
   where n % 10 = 0;
analyze auth.users, public.profiles, public.matches, public.results, public.match_actions, public.tickets,
  public.series;";

struct Read {
    name: &'static str,
    sql: &'static str,
    /// Each index the plan must name.
    indexes: &'static [&'static str],
    /// Whether a `Sort` anywhere in the plan fails it.
    unsorted: bool,
}

const READS: &[Read] = &[
    Read {
        name: "the player search",
        sql: PROFILES_SEARCH_USERNAME_SQL,
        indexes: &["profiles_username_key_c_idx"],
        unsorted: true,
    },
    Read {
        name: "an account's first page of matches",
        sql: MATCHES_OF_PROFILE_SQL,
        indexes: &["matches_p1_over_ended_idx", "matches_p2_over_ended_idx"],
        unsorted: false,
    },
    Read {
        name: "an account's page of matches before a cursor",
        sql: MATCHES_OF_PROFILE_BEFORE_SQL,
        indexes: &["matches_p1_over_ended_idx", "matches_p2_over_ended_idx"],
        unsorted: false,
    },
];

fn nodes<'a>(node: &'a Value, into: &mut Vec<&'a Value>) {
    into.push(node);
    if let Some(children) = node.get("Plans").and_then(Value::as_array) {
        for child in children {
            nodes(child, into);
        }
    }
}

async fn plan_failures(admin: &PgPool, read: &Read) -> Vec<String> {
    let rows = sqlx::raw_sql(AssertSqlSafe(format!("explain (generic_plan, format json) {}", read.sql)))
        .fetch_all(admin)
        .await
        .unwrap_or_else(|error| panic!("{}: explain: {error}\n{}", read.name, read.sql));
    let plan: Value = rows[0].try_get(0).expect("the plan's JSON");
    let mut all = Vec::new();
    nodes(&plan[0]["Plan"], &mut all);
    let mut failures = Vec::new();
    for node in &all {
        if node["Node Type"] == "Seq Scan" {
            failures.push(format!("{}: a Seq Scan of {}", read.name, node["Relation Name"]));
        }
        if read.unsorted && node["Node Type"].as_str().is_some_and(|kind| kind.ends_with("Sort")) {
            failures.push(format!("{}: a {} on {}", read.name, node["Node Type"], node["Sort Key"]));
        }
        for condition in ["Filter", "Index Cond", "Recheck Cond"] {
            if let Some(text) = node.get(condition).and_then(Value::as_str)
                && text.contains("IS NULL")
            {
                failures.push(format!("{}: a catch-all in the {condition}: {text}", read.name));
            }
        }
    }
    for index in read.indexes {
        if !all.iter().any(|node| node["Index Name"] == *index) {
            failures.push(format!("{}: never reads {index}", read.name));
        }
    }
    if !failures.is_empty() {
        failures.push(format!("{}'s plan: {:#}", read.name, plan[0]["Plan"]));
    }
    failures
}

/// Not `enable_seqscan = off`: with it off a scan's plan passes as an index scan.
#[tokio::test]
async fn r6080000_the_player_lookups_read_through_their_indexes() {
    let _one_at_a_time = PG_SERIAL.lock().await;
    let Some(url) = database_url() else {
        return;
    };
    let admin = admin_client(&url).await;
    sqlx::raw_sql(TRUNCATE).execute(&admin).await.expect("truncate every table");
    sqlx::raw_sql(SEED).execute(&admin).await.expect("seed the accounts and their matches");
    let counted: (i64, i64, i64) = sqlx::query_as(
        "select (select count(*) from public.profiles where username_key like 'name%'),
                (select count(*) from public.matches),
                (select count(distinct p1_profile_id) from public.matches)",
    )
    .fetch_one(&admin)
    .await
    .expect("count the seed");
    assert_eq!(counted, (ACCOUNTS, MATCHES, PLAYERS), "the seed's shape is what makes the planner choose");

    let mut failures = Vec::new();
    for read in READS {
        failures.extend(plan_failures(&admin, read).await);
    }
    sqlx::raw_sql(TRUNCATE).execute(&admin).await.expect("truncate every table");
    admin.close().await;
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}
