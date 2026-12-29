//! R6080000: the player lookups' generic plans read through their indexes, as `stats_plans.rs` holds
//! R5369000's, and so do Recently played's read (R8805000), the record's and recent opponents' (R8984000)
//! and a replay page open's (R768). Database only (`DATABASE_URL`).

use serde_json::Value;
use sqlx::{AssertSqlSafe, PgPool, Row};

use jackioh_server::db::pg::{
    MATCHES_OF_PROFILE_BEFORE_SQL, MATCHES_OF_PROFILE_SQL, PROFILES_SEARCH_USERNAME_SQL,
    REPLAYS_PAGE_OPEN_SQL, REPLAYS_RECENT_PEOPLE_BEFORE_SQL, REPLAYS_RECENT_PEOPLE_SQL,
    RESULTS_RECENT_OPPONENTS_MANY_SQL, RESULTS_RECENT_OPPONENTS_SQL, RESULTS_RECORD_SQL,
};

use jackioh_server::db::kind::query_text;

use super::contract::{PG_SERIAL, TRUNCATE, admin_client, database_url};

/// Matches among few accounts, so a seat's ordered index walk beats sorting.
const ACCOUNTS: i64 = 5_000;
const MATCHES: i64 = 20_000;
const PLAYERS: i64 = 40;

/// A transaction holds one lock per account it signs up (R1434), so all of them in one could fill the lock
/// table the shards share.
const SIGN_UPS_PER_TRANSACTION: i64 = 500;
const SIGN_UPS: &str = "
insert into auth.users (id, email, email_confirmed_at)
  select gen_random_uuid(), format('plan-6080-%s@example.test', n), now()
    from generate_series($1::bigint, $2::bigint) n";

const SEED: &str = "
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
-- R8984000: the bot tables' rows spread over every account, as most accounts run no bot.
insert into public.bot_tokens (id, profile_id, name, token_hash, scopes, created_at, expires_at)
  select gen_random_uuid(), id, 'p8984', encode(sha256(convert_to(id::text, 'UTF8')), 'hex'), '{play:ranked}', 0, 1
    from public.profiles;
create temp table p8984 on commit drop as
  select id, profile_id, row_number() over (order by id) as k from public.bot_tokens;
insert into public.bot_arena_matches (match_id, kind, p1_token_id, p1_owner_id, p2_token_id, p2_owner_id, created_at)
  select m.id, 'arena', a.id, a.profile_id, b.id, b.profile_id, 0
    from (select id, row_number() over (order by id) as n from public.matches) m
    join p8984 a on a.k = m.n % 5000 + 1
    join p8984 b on b.k = (m.n + 7) % 5000 + 1;
insert into public.bot_people_seats (match_id, profile_id, token_id, kind, created_at)
  select m.id, t.profile_id, t.id, 'ranked', 0
    from (select id, row_number() over (order by id) as n from public.matches) m
    join p8984 t on t.k = m.n % 5000 + 1;
insert into public.bot_people_seats (series_id, profile_id, token_id, kind, created_at)
  select s.id, t.profile_id, t.id, 'ranked', 0
    from (select id, row_number() over (order by id) as n from public.series) s
    join p8984 t on t.k = s.n;
analyze auth.users, public.profiles, public.matches, public.results, public.match_actions, public.tickets,
  public.series, public.bot_tokens, public.bot_arena_matches, public.bot_people_seats;";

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

/// R8805000: each seat's arm walks its index in order and stops at the lookback, so nothing sorts.
const RECENT_PEOPLE_READS: &[Read] = &[
    Read {
        name: "the first page of games between people",
        sql: REPLAYS_RECENT_PEOPLE_SQL,
        indexes: &["matches_p1_over_ended_idx", "matches_p2_over_ended_idx"],
        unsorted: true,
    },
    Read {
        name: "a page of games between people before a cursor",
        sql: REPLAYS_RECENT_PEOPLE_BEFORE_SQL,
        indexes: &["matches_p1_over_ended_idx", "matches_p2_over_ended_idx"],
        unsorted: true,
    },
];

/// #10124: every page turn runs it, for a stranger's probe too, so no table's size may show in it.
const REPLAY_PAGE_READS: &[Read] = &[Read {
    name: "a replay page open",
    sql: REPLAYS_PAGE_OPEN_SQL,
    indexes: &["matches_pkey", "series_games_idx"],
    unsorted: false,
}];

/// R8984000: the games a token drove are found by the bot tables' own indexes and taken away. The seat counts'
/// covering indexes are CHECK 29's (`tests/sql/`): a generic plan reads them only once the visibility map is
/// set, which another shard's open transaction holds back.
const OWN_GAMES_READS: &[Read] = &[
    Read {
        name: "an account's record",
        sql: RESULTS_RECORD_SQL,
        indexes: &[
            "bot_arena_matches_p1_owner_idx",
            "bot_arena_matches_p2_owner_idx",
            "bot_people_seats_profile_idx",
        ],
        unsorted: false,
    },
    Read {
        name: "an account's recent opponents",
        sql: RESULTS_RECENT_OPPONENTS_SQL,
        indexes: &[
            "bot_arena_matches_p1_owner_idx",
            "bot_arena_matches_p2_owner_idx",
            "bot_people_seats_profile_idx",
        ],
        unsorted: false,
    },
    Read {
        name: "several accounts' recent opponents",
        sql: RESULTS_RECENT_OPPONENTS_MANY_SQL,
        indexes: &[
            "bot_arena_matches_p1_owner_idx",
            "bot_arena_matches_p2_owner_idx",
            "bot_people_seats_profile_idx",
        ],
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
    let rows = sqlx::raw_sql(AssertSqlSafe(format!(
        "explain (generic_plan, format json) {}",
        jackioh_server::db::kind::current().sql(read.sql)
    )))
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
    plans_hold(READS).await;
}

#[tokio::test]
async fn r8805000_the_recent_read_walks_each_seats_index() {
    plans_hold(RECENT_PEOPLE_READS).await;
}

#[tokio::test]
async fn r8984000_the_record_and_recent_opponents_read_through_their_indexes() {
    plans_hold(OWN_GAMES_READS).await;
}

#[tokio::test]
async fn a_replay_page_open_reads_through_its_indexes() {
    plans_hold(REPLAY_PAGE_READS).await;
}

/// Seeds the accounts and their matches, then holds each read's generic plan to its `Read`.
async fn plans_hold(reads: &[Read]) {
    let _one_at_a_time = PG_SERIAL.lock().await;
    let Some(url) = database_url() else {
        return;
    };
    let admin = admin_client(&url).await;
    sqlx::raw_sql(query_text(TRUNCATE)).execute(&admin).await.expect("truncate every table");
    for signed_up in (0..ACCOUNTS).step_by(SIGN_UPS_PER_TRANSACTION as usize) {
        sqlx::query(query_text(SIGN_UPS))
            .bind(signed_up + 1)
            .bind(signed_up + SIGN_UPS_PER_TRANSACTION)
            .execute(&admin)
            .await
            .expect("sign up the accounts");
    }
    sqlx::raw_sql(query_text(SEED)).execute(&admin).await.expect("seed the accounts and their matches");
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
    for read in reads {
        failures.extend(plan_failures(&admin, read).await);
    }
    sqlx::raw_sql(query_text(TRUNCATE)).execute(&admin).await.expect("truncate every table");
    admin.close().await;
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}
