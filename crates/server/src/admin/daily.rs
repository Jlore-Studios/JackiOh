//! R6026000: the dev dashboard's figures by UTC day (#6026, migration 0111), one row a day in
//! `public.admin_daily`.
//!
//! ```text
//!   GET  /api/admin/stats/daily?days=<1..ADMIN_DAILY_DAYS_MAX>  -> { rows: [{ day, figures, builtAt, final }] }
//!   POST /api/admin/stats/daily/rebuild  <- { day }            -> { row }
//! ```
//!
//! A build reads a day's rows from the tables that already hold them, each read seeking its time column
//! (`*_SQL`, planned by `tests/store/admin_daily_plans.rs`), and [`figures_of`] counts them, the same code
//! for both stores. The loop ([`run_builds`]) rebuilds today's and yesterday's rows at boot and then
//! hourly; no pass rebuilds an older built day, so an older row is final, and the first pass of a boot
//! ([`backfill_pass`]) builds the older days in range that were never built, a few at a time. A build merges its groups into the
//! stored object, so a group it does not build (R6081000's peaks, on a rebuild) is kept. No figure names a
//! player.
//!
//! R9833000: `GET /dashboard-summary` answers the stored rows with how many people have accounts, for the
//! site's Worker to keep ([`summary_route`]).

use std::sync::Arc;
use std::time::Duration;

use indexmap::{IndexMap, IndexSet};
use serde::Serialize;
use serde_json::{Map, Value, json};
use time::format_description::well_known::Iso8601;
use time::{Date, OffsetDateTime};

use crate::admin::peaks::{DayPeaks, sample};
use jackioh_shared::economy::rewards::utc_day_bounds;

use crate::api::http::{ApiError, ApiResult, Req, log_warn, ok};
use crate::app::{App, now_ms};
use crate::config::{
    ADMIN_DAILY_BACKFILL_MAX, ADMIN_DAILY_BUILD_INTERVAL_SECONDS, ADMIN_DAILY_COHORT_DAYS,
    ADMIN_DAILY_DAYS_MAX, ADMIN_DAILY_HIGH_PERCENT, ADMIN_DAILY_MEDIAN_PERCENT, ADMIN_DAILY_OPEN_DAYS,
    ADMIN_PEAKS_SAMPLE_MINUTES, DASHBOARD_ACCOUNTS_MAX, MS_PER_DAY, MS_PER_SECOND, NANOS_PER_MS,
    SECONDS_PER_MINUTE,
};
use crate::db::store::{StoreResult, Tx};
use crate::loops::FailingStreak;

const PERCENT: i64 = 100;

/// The modes a day's games are split by, `daily` and `other` after the queue's four.
pub const GAME_MODES: [&str; 6] = ["bo1", "bo3", "random", "jlards", "daily", "other"];

/// The UTC day (`YYYY-MM-DD`) of `at`, epoch milliseconds.
pub fn day_of(at: i64) -> String {
    OffsetDateTime::from_unix_timestamp_nanos(i128::from(at) * NANOS_PER_MS)
        .unwrap_or(OffsetDateTime::UNIX_EPOCH)
        .date()
        .to_string()
}

/// The first millisecond of `text`, a UTC day written `YYYY-MM-DD` and nothing else.
pub fn parse_day(text: &str) -> Option<i64> {
    let date = Date::parse(text, &Iso8601::DATE).ok()?;
    (date.to_string() == text).then(|| date.midnight().assume_utc().unix_timestamp() * MS_PER_SECOND)
}

/// Whether the day starting at `start` is final at `now`: older than every day a pass rebuilds.
pub fn is_final(start: i64, now: i64) -> bool {
    start < utc_day_bounds(now).0 - (ADMIN_DAILY_OPEN_DAYS - 1) * MS_PER_DAY
}

/// One row of `public.admin_daily`.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AdminDailyRow {
    pub day: String,
    pub figures: Value,
    pub built_at: i64,
}

/// A day a build reads: its text and its bounds, `[start, end)` in epoch milliseconds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DayBounds {
    pub day: String,
    pub start: i64,
    pub end: i64,
}

impl DayBounds {
    pub fn starting(start: i64) -> DayBounds {
        DayBounds {
            day: day_of(start),
            start,
            end: start + MS_PER_DAY,
        }
    }
}

/// A seat of a finished game: the account, and whether a bot played it: a ladder bot's seat, or (R8984000)
/// one a bot token drove. A deleted account's seat is `None`, a person's (bots are retired, never deleted).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DaySeat {
    pub profile_id: String,
    pub bot: bool,
}

/// One game that ended on the day (`results`), with what its match says of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DayGame {
    pub seats: [Option<DaySeat>; 2],
    pub ranked: bool,
    pub daily: bool,
    /// `matches_mode_of`'s answer, `None` when nothing names one.
    pub mode: Option<String>,
    pub reason: String,
    pub turns: i64,
    pub length_ms: i64,
}

/// The accounts created on one day and how many of them played on the day built.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DayCohort {
    pub created: i64,
    pub played: i64,
}

/// Jlore granted and spent with one reason.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DayJlore {
    pub reason: String,
    pub granted: i64,
    pub spent: i64,
}

/// What a build reads of a day, in both stores alike.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DayRows {
    pub games: Vec<DayGame>,
    /// Each person's queue wait claimed that day, ms.
    pub waits_ms: Vec<i64>,
    /// Each person's turn in a game over that day, ms thought in it.
    pub turns_ms: Vec<i64>,
    /// The accounts created on the day itself, then one per `ADMIN_DAILY_COHORT_DAYS`.
    pub cohorts: Vec<DayCohort>,
    pub practice: Vec<(String, i64)>,
    /// (mode, won, count).
    pub runs: Vec<(String, bool, i64)>,
    pub jlore: Vec<DayJlore>,
    pub packs_opened: i64,
    pub cosmetics_granted: i64,
}

/// The days before the built one whose accounts a build counts, the day itself first.
pub fn cohort_offsets() -> Vec<i64> {
    std::iter::once(0).chain(ADMIN_DAILY_COHORT_DAYS).collect()
}

fn nearest_rank(sorted: &[i64], percent: i64) -> Option<i64> {
    let n = i64::try_from(sorted.len()).ok().filter(|n| *n > 0)?;
    let rank = (percent * n + PERCENT - 1) / PERCENT;
    sorted.get(usize::try_from(rank.clamp(1, n) - 1).ok()?).copied()
}

fn spread(mut values: Vec<i64>, unit: i64) -> Value {
    values.sort_unstable();
    let at = |percent| nearest_rank(&values, percent).map(|value| value / unit);
    json!({
        "count": values.len(),
        "median": at(ADMIN_DAILY_MEDIAN_PERCENT),
        "high": at(ADMIN_DAILY_HIGH_PERCENT),
    })
}

fn counts<'a>(pairs: impl Iterator<Item = (&'a str, i64)>) -> Value {
    let mut map = Map::new();
    for (key, count) in pairs {
        let held = map.get(key).and_then(Value::as_i64).unwrap_or(0);
        map.insert(key.to_string(), json!(held + count));
    }
    Value::Object(map)
}

/// R6026000: a day's figures, every group a build writes, from what it read.
pub fn figures_of(rows: &DayRows) -> Value {
    let games = &rows.games;
    let mut by_mode: IndexMap<&str, i64> = GAME_MODES.iter().map(|mode| (*mode, 0)).collect();
    let mut by_seats = [0_i64; 3];
    let mut active: IndexSet<&str> = IndexSet::new();
    let mut lengths = Vec::new();
    let mut game_turns = Vec::new();
    for game in games {
        let mode = if game.daily {
            "daily"
        } else {
            game.mode
                .as_deref()
                .filter(|mode| GAME_MODES.contains(mode))
                .unwrap_or("other")
        };
        *by_mode.entry(mode).or_default() += 1;
        let bots = game.seats.iter().flatten().filter(|seat| seat.bot).count();
        by_seats[bots.min(2)] += 1;
        for seat in game.seats.iter().flatten().filter(|seat| !seat.bot) {
            active.insert(&seat.profile_id);
        }
        if bots < 2 && !game.daily {
            lengths.push(game.length_ms);
            game_turns.push(game.turns);
        }
    }
    let disconnects = |daily: bool| {
        games
            .iter()
            .filter(|game| game.daily == daily && game.reason == "disconnect")
            .count()
    };
    let created = |at: usize| rows.cohorts.get(at).map_or(0, |cohort| cohort.created);
    let cohorts: Vec<Value> = ADMIN_DAILY_COHORT_DAYS
        .iter()
        .enumerate()
        .map(|(at, days)| {
            let cohort = rows.cohorts.get(at + 1);
            json!({
                "days": days,
                "created": cohort.map_or(0, |cohort| cohort.created),
                "played": cohort.map_or(0, |cohort| cohort.played),
            })
        })
        .collect();
    let run_count = |mode: &str, won: Option<bool>| -> i64 {
        rows.runs
            .iter()
            .filter(|(m, w, _)| m == mode && won.is_none_or(|won| *w == won))
            .map(|(_, _, count)| count)
            .sum()
    };
    let runs: Map<String, Value> = ["dungeon", "assault"]
        .iter()
        .map(|mode| {
            let figures = json!({ "finished": run_count(mode, None), "won": run_count(mode, Some(true)) });
            (mode.to_string(), figures)
        })
        .collect();
    json!({
        "games": {
            "total": games.len(),
            "ranked": games.iter().filter(|game| game.ranked).count(),
            "byMode": by_mode,
            "bySeats": {
                "personVsPerson": by_seats[0],
                "personVsAi": by_seats[1],
                "botVsBot": by_seats[2],
            },
            "abandoned": disconnects(false),
            "lostOnTime": disconnects(true),
        },
        "players": {
            "active": active.len(),
            "new": created(0),
            "cohorts": cohorts,
        },
        "times": {
            "percents": { "median": ADMIN_DAILY_MEDIAN_PERCENT, "high": ADMIN_DAILY_HIGH_PERCENT },
            "gameSeconds": spread(lengths, MS_PER_SECOND),
            "gameTurns": spread(game_turns, 1),
            "queueWaitSeconds": spread(rows.waits_ms.clone(), MS_PER_SECOND),
            "turnSeconds": spread(rows.turns_ms.clone(), MS_PER_SECOND),
        },
        "practice": {
            "claims": rows.practice.iter().map(|(_, count)| count).sum::<i64>(),
            "byOutcome": counts(rows.practice.iter().map(|(outcome, count)| (outcome.as_str(), *count))),
        },
        "runs": runs,
        "economy": {
            "jloreGranted": rows.jlore.iter().map(|row| row.granted).sum::<i64>(),
            "jloreSpent": rows.jlore.iter().map(|row| row.spent).sum::<i64>(),
            "jloreGrantedByReason": counts(
                rows.jlore.iter().filter(|row| row.granted > 0).map(|row| (row.reason.as_str(), row.granted))
            ),
            "packsOpened": rows.packs_opened,
            "cosmeticsGranted": rows.cosmetics_granted,
        },
    })
}

/// R6026000: rebuilds the day starting at `start` in `tx`, at `at`: what was stored before (`None` for a
/// day never built) and the row as it is now.
pub async fn build_day(
    tx: &mut Tx<'_>,
    start: i64,
    at: i64,
) -> StoreResult<(Option<AdminDailyRow>, AdminDailyRow)> {
    build(tx, start, at, None).await
}

async fn build(
    tx: &mut Tx<'_>,
    start: i64,
    at: i64,
    held: Option<&DayPeaks>,
) -> StoreResult<(Option<AdminDailyRow>, AdminDailyRow)> {
    let bounds = DayBounds::starting(start);
    let rows = tx.admin_daily_read(&bounds).await?;
    let before = tx.admin_daily_get(&bounds.day).await?;
    let mut figures = figures_of(&rows);
    if let (Some(held), Value::Object(groups)) = (held, &mut figures) {
        groups.insert(
            "peaks".to_string(),
            stored_peaks(before.as_ref()).merged(held).to_value(),
        );
    }
    let after = tx.admin_daily_put(&bounds.day, &figures, at).await?;
    Ok((before, after))
}

fn stored_peaks(row: Option<&AdminDailyRow>) -> DayPeaks {
    row.map(|row| DayPeaks::stored(&row.figures)).unwrap_or_default()
}

/// R6026000: one pass at `now`: today's and yesterday's rows (`ADMIN_DAILY_OPEN_DAYS`), each in a
/// transaction of its own, peaks merged in (R6081000). Answers the days built, newest first.
pub async fn build_pass(app: &App, now: i64) -> StoreResult<Vec<String>> {
    let mut built = Vec::new();
    for back in 0..ADMIN_DAILY_OPEN_DAYS {
        let start = utc_day_bounds(now).0 - back * MS_PER_DAY;
        let held = app.peaks.held(start);
        let mut tx = app.db.begin(None).await?;
        let (_, row) = build(&mut tx, start, now, Some(&held)).await?;
        tx.commit().await?;
        app.peaks.stored(start, &held);
        built.push(row.day);
    }
    Ok(built)
}

/// R6026000: the starts of the days older than the open window, back to `ADMIN_DAILY_DAYS_MAX` days with
/// today, that `stored` holds no figures for, newest first, at most `ADMIN_DAILY_BACKFILL_MAX`. A row that
/// holds only R6081000's peaks (the drain writes one for a day no build reached) is not a built day.
pub fn missing_days(now: i64, stored: &[AdminDailyRow]) -> Vec<i64> {
    let today = utc_day_bounds(now).0;
    (ADMIN_DAILY_OPEN_DAYS..ADMIN_DAILY_DAYS_MAX)
        .map(|back| today - back * MS_PER_DAY)
        .filter(|start| {
            let day = day_of(*start);
            !stored
                .iter()
                .any(|row| row.day == day && row.figures.get("games").is_some())
        })
        .take(ADMIN_DAILY_BACKFILL_MAX)
        .collect()
}

/// R6026000: the boot's second pass at `now`: builds the days `missing_days` names, each in a transaction of
/// its own and with no peaks held (memory keeps only the open days', so a missing peaks group stays missing
/// and a stored one is kept). Answers the days built, newest first. A built day is never named.
pub async fn backfill_pass(app: &App, now: i64) -> StoreResult<Vec<String>> {
    let today = utc_day_bounds(now).0;
    let mut tx = app.db.begin(None).await?;
    let stored = tx
        .admin_daily_range(
            &day_of(today - (ADMIN_DAILY_DAYS_MAX - 1) * MS_PER_DAY),
            &day_of(today - ADMIN_DAILY_OPEN_DAYS * MS_PER_DAY),
        )
        .await?;
    tx.commit().await?;
    let mut built = Vec::new();
    for start in missing_days(now, &stored) {
        let mut tx = app.db.begin(None).await?;
        let (_, row) = build(&mut tx, start, now, None).await?;
        tx.commit().await?;
        built.push(row.day);
    }
    Ok(built)
}

/// R6081000: the drain's write of the peaks memory holds, the rest of each row kept.
pub async fn store_peaks(app: &App, now: i64) -> StoreResult<Vec<String>> {
    let mut written = Vec::new();
    for start in app.peaks.days() {
        let held = app.peaks.held(start);
        let day = day_of(start);
        let mut tx = app.db.begin(None).await?;
        let before = tx.admin_daily_get(&day).await?;
        let peaks = stored_peaks(before.as_ref()).merged(&held).to_value();
        let at = before.as_ref().map_or(now, |row| row.built_at);
        tx.admin_daily_put(&day, &json!({ "peaks": peaks }), at).await?;
        tx.commit().await?;
        app.peaks.stored(start, &held);
        written.push(day);
    }
    Ok(written)
}

/// R9833000: how many people have accounts, and how many of them were last seen within each of
/// `DASHBOARD_SEEN_DAYS`.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AccountCounts {
    pub people: i64,
    pub seen: Vec<SeenWithin>,
}

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct SeenWithin {
    pub days: i64,
    pub people: i64,
}

/// `GET /dashboard-summary`: `{ asOf, accounts, people, rows }`, `rows` as `GET /api/admin/stats/daily` has them;
/// `people` the newest accounts (R9898000), each with whether it is a dev account.
/// Builds the open days first, so what was just played counts; a failed build answers what is stored.
pub async fn summary_route(app: &Arc<App>, _req: Req) -> ApiResult {
    let now = now_ms();
    if let Err(error) = build_pass(app, now).await {
        log_warn(
            "admin.daily.build_failed",
            json!({ "message": error.to_string() }),
        );
    }
    let today = utc_day_bounds(now).0;
    let mut tx = app.db.begin(None).await?;
    let accounts = tx.account_counts(now).await?;
    let newest = tx.accounts_newest(DASHBOARD_ACCOUNTS_MAX).await?;
    let rows = tx
        .admin_daily_range(
            &day_of(today - (ADMIN_DAILY_DAYS_MAX - 1) * MS_PER_DAY),
            &day_of(today),
        )
        .await?;
    tx.commit().await?;
    let accounts = serde_json::to_value(&accounts).map_err(|error| ApiError::internal(error.to_string()))?;
    let rows: Vec<Value> = rows
        .iter()
        .map(|row| json!({ "day": row.day, "figures": row.figures, "builtAt": row.built_at }))
        .collect();
    let people: Vec<Value> = newest
        .iter()
        .map(|account| {
            json!({
                "username": account.username,
                "createdAt": account.created_at,
                "lastSeenAt": account.last_seen_at,
                "games": account.games,
                "admin": app.env.dev_profile_ids.contains(&account.profile_id),
                "synthetic": account.synthetic,
            })
        })
        .collect();
    Ok(ok(
        json!({ "asOf": now, "accounts": accounts, "people": people, "rows": rows }),
    ))
}

/// The build's loop: a sample every `ADMIN_PEAKS_SAMPLE_MINUTES` (R6081000), and a pass at once, since the
/// server sleeps when idle and a boot is what finishes yesterday on a quiet day, then one every
/// `ADMIN_DAILY_BUILD_INTERVAL_SECONDS`.
pub async fn run_builds(app: Arc<App>) {
    let mut building = FailingStreak::new("admin.daily");
    let mut next_pass = None;
    let mut backfilled = false;
    loop {
        let now = now_ms();
        match sample(&app, now).await {
            Ok(taken) => app.peaks.record(&taken, now),
            Err(error) => log_warn(
                "admin.peaks.sample_failed",
                json!({ "message": error.to_string() }),
            ),
        }
        if next_pass.is_none_or(|due| now >= due) {
            let passed = build_pass(&app, now).await;
            let window_built = passed.is_ok();
            if let Err(error) = building.track(passed) {
                log_warn(
                    "admin.daily.build_failed",
                    json!({ "message": error.to_string() }),
                );
            }
            // Once a boot, after the first window pass that worked: a failed one would otherwise skip it.
            if window_built && !backfilled {
                match backfill_pass(&app, now).await {
                    Ok(_) => backfilled = true,
                    Err(error) => log_warn(
                        "admin.daily.backfill_failed",
                        json!({ "message": error.to_string() }),
                    ),
                }
            }
            next_pass = Some(now + ADMIN_DAILY_BUILD_INTERVAL_SECONDS * MS_PER_SECOND);
        }
        tokio::time::sleep(Duration::from_secs(
            (ADMIN_PEAKS_SAMPLE_MINUTES * SECONDS_PER_MINUTE).unsigned_abs(),
        ))
        .await;
    }
}

macro_rules! daily_dispatch {
    ($self:ident, $name:ident ( $($arg:expr),* $(,)? )) => {
        match $self {
            Tx::Pg(t) => pg::$name(t, $($arg),*).await,
            Tx::Fake(f) => fake::$name(f, $($arg),*),
        }
    };
}

impl Tx<'_> {
    /// R6026000: what a build reads of the day `bounds` names.
    pub async fn admin_daily_read(&mut self, bounds: &DayBounds) -> StoreResult<DayRows> {
        daily_dispatch!(self, read(bounds))
    }

    pub async fn admin_daily_get(&mut self, day: &str) -> StoreResult<Option<AdminDailyRow>> {
        daily_dispatch!(self, get(day))
    }

    /// R6026000: stores the day's figures, merged into what it held (each group replaced whole, the
    /// others kept), and answers the row.
    pub async fn admin_daily_put(
        &mut self,
        day: &str,
        figures: &Value,
        at: i64,
    ) -> StoreResult<AdminDailyRow> {
        daily_dispatch!(self, put(day, figures, at))
    }

    /// The rows of the days `from` to `to`, inclusive, oldest first.
    pub async fn admin_daily_range(&mut self, from: &str, to: &str) -> StoreResult<Vec<AdminDailyRow>> {
        daily_dispatch!(self, range(from, to))
    }

    /// R9833000: the people with accounts at `now`, bots left out.
    pub async fn account_counts(&mut self, now: i64) -> StoreResult<AccountCounts> {
        daily_dispatch!(self, account_counts(now))
    }
}

/// `$1` and `$2` are a day's bounds in epoch milliseconds.
macro_rules! ms {
    ($param:literal) => {
        concat!("to_timestamp(", $param, "::double precision / 1000.0)")
    };
}

/// R6026000: the games that ended on the day, each with its seats and its mode, the precedence of
/// `matches_mode_of` (a series' game, the match's own mode, a room's, the first ticket's). Each lookup is
/// a scalar subquery, never a join or an `exists`, so the planner seeks each row's key rather than hash a
/// whole table or scan one for its first match (`tests/store/admin_daily_plans.rs`). R8984000: whether a
/// token drove each seat is the match's frozen mark, held by the seat the account began in (R677).
pub const GAMES_SQL: &str = concat!(
    "select r.p1_profile_id::text as p1, r.p2_profile_id::text as p2,
            (select a.kind from public.profiles a where a.id = r.p1_profile_id) as p1_kind,
            (select b.kind from public.profiles b where b.id = r.p2_profile_id) as p2_kind,
            (m.loadouts -> (case when r.p1_profile_id = m.p1_profile_id then 0 else 1 end) -> 'automated')
              is not distinct from 'true'::jsonb as p1_automated,
            (m.loadouts -> (case when r.p2_profile_id = m.p1_profile_id then 0 else 1 end) -> 'automated')
              is not distinct from 'true'::jsonb as p2_automated,
            m.ranked, r.reason, r.turns::bigint as turns, r.ended_at,
            coalesce(m.started_at, m.created_at) as started_at,
            (select count(*) from public.daily_games d where d.match_id = r.match_id) > 0 as daily,
            case
              when (select count(*) from public.series s
                     where s.state -> 'games' @> jsonb_build_array(jsonb_build_object('matchId', r.match_id::text))) > 0
                then 'bo3'
              when m.mode is not null then m.mode
              when m.room_code is not null then coalesce(m.room_mode, 'bo1')
              else (select t.mode from public.tickets t where t.match_id = r.match_id
                     order by t.enqueued_at, t.id limit 1)
            end as mode
       from public.results r
       join public.matches m on m.id = r.match_id
      where r.ended_at >= ",
    ms!("$1"),
    " and r.ended_at < ",
    ms!("$2")
);

/// R6026000: people's queue tickets claimed on the day. R8984000: a token's ticket is not a person's.
pub const WAITS_SQL: &str = concat!(
    "select t.enqueued_at, t.claimed_at
       from public.tickets t
      where t.status = 'claimed'
        and (select p.kind from public.profiles p where p.id = t.profile_id) = 'human'
        and (select q.token_id from public.queue_ticket_terms q where q.ticket_id = t.id) is null
        and t.claimed_at >= ",
    ms!("$1"),
    " and t.claimed_at < ",
    ms!("$2")
);

/// R6026000: each person's turn in a game over on the day, daily games left out, as the ms thought in it.
pub const TURNS_SQL: &str = concat!(
    "select sum(a.think_ms)::bigint as think_ms
       from public.matches m
       join public.action_timings a on a.match_id = m.id
      where m.status = 'over' and a.pilot = 'human'
        and (select count(*) from public.daily_games d where d.match_id = m.id) = 0
        and m.ended_at >= ",
    ms!("$1"),
    " and m.ended_at < ",
    ms!("$2"),
    " group by a.match_id, a.seat, a.turn"
);

/// A seat of `results r` that `p` played: (R8984000) no token drove it, by the match's frozen mark.
macro_rules! person_played {
    () => {
        "(select m.loadouts -> (case when m.p1_profile_id = p.id then 0 else 1 end) -> 'automated'
                                               from public.matches m where m.id = r.match_id)
                                             is distinct from 'true'::jsonb"
    };
}

/// R6026000: the people whose accounts were created in `[$3, $4)`, and how many played in `[$1, $2)`, one
/// arm a seat so each seeks its own index.
pub const COHORT_SQL: &str = concat!(
    "select count(*) as created,
            count(*) filter (where exists (select 1 from public.results r
                                            where r.p1_profile_id = p.id and r.ended_at >= ",
    ms!("$1"),
    " and r.ended_at < ",
    ms!("$2"),
    "
                                              and ",
    person_played!(),
    ")
                                 or exists (select 1 from public.results r
                                            where r.p2_profile_id = p.id and r.ended_at >= ",
    ms!("$1"),
    " and r.ended_at < ",
    ms!("$2"),
    "
                                              and ",
    person_played!(),
    ")) as played
       from public.profiles p
      where p.kind = 'human' and p.created_at >= ",
    ms!("$3"),
    " and p.created_at < ",
    ms!("$4")
);

/// R6026000: the day's practice claims by outcome; `$1` is the day.
pub const PRACTICE_SQL: &str = "select outcome, count from public.practice_claim_counts where day = $1::date order by outcome collate \"C\"";

/// R6026000: the day's finished runs by mode and outcome; `$1` is the day.
pub const RUNS_SQL: &str = "select mode, won, sum(count)::bigint as count
       from public.run_daily where day = $1::date
      group by mode, won order by mode collate \"C\", won";

/// R6026000: the day's Jlore granted and spent by reason, dev rows (§14.11) left out.
pub const JLORE_SQL: &str = concat!(
    "select reason,
            coalesce(sum(delta) filter (where delta > 0), 0)::bigint as granted,
            coalesce(sum(-delta) filter (where delta < 0), 0)::bigint as spent
       from public.jlore_grants
      where not dev and at >= ",
    ms!("$1"),
    " and at < ",
    ms!("$2"),
    " group by reason order by reason collate \"C\""
);

/// R6026000: the packs opened on the day, each a held pack's `pack_open` spend, dev rows left out.
pub const PACKS_SQL: &str = concat!(
    "select coalesce(sum(-delta), 0)::bigint
       from public.inventory_grants
      where reason = 'pack_open' and delta < 0 and not dev and at >= ",
    ms!("$1"),
    " and at < ",
    ms!("$2")
);

/// R6026000: the cosmetics granted on the day, dev rows left out.
pub const COSMETICS_SQL: &str = concat!(
    "select count(*)
       from public.cosmetic_grants
      where delta = 1 and not dev and at >= ",
    ms!("$1"),
    " and at < ",
    ms!("$2")
);

/// R9833000: the people with accounts, and the same last seen at or after `$1`. Reads `profiles` whole, once
/// a sleep.
pub const ACCOUNTS_SQL: &str = concat!(
    "select count(*) as people,
            count(*) filter (where s.last_seen >= ",
    ms!("$1"),
    ") as seen
       from public.profiles p
       left join public.presence s on s.profile_id = p.id
      where p.kind = 'human'"
);

mod pg {
    use serde_json::Value;
    use sqlx::Row;
    use sqlx::postgres::PgRow;
    use sqlx::types::Json;
    use time::OffsetDateTime;

    use super::{
        ACCOUNTS_SQL, AccountCounts, AdminDailyRow, COHORT_SQL, COSMETICS_SQL, DayBounds, DayCohort, DayGame,
        DayJlore, DayRows, DaySeat, GAMES_SQL, JLORE_SQL, PACKS_SQL, PRACTICE_SQL, RUNS_SQL, SeenWithin,
        TURNS_SQL, WAITS_SQL, cohort_offsets,
    };
    use crate::config::{DASHBOARD_SEEN_DAYS, MS_PER_DAY};
    use crate::db::pg::{PgTx, ms_of, run_as};
    use crate::db::store::StoreError;

    fn seat(row: &PgRow, id: &str, kind: &str, automated: &str) -> Result<Option<DaySeat>, StoreError> {
        let profile_id: Option<String> = row.try_get(id)?;
        let kind: Option<String> = row.try_get(kind)?;
        let automated: bool = row.try_get(automated)?;
        Ok(profile_id.zip(kind).map(|(profile_id, kind)| DaySeat {
            profile_id,
            bot: automated || kind == "bot",
        }))
    }

    fn game(row: &PgRow) -> Result<DayGame, StoreError> {
        let ended: OffsetDateTime = row.try_get("ended_at")?;
        let started: OffsetDateTime = row.try_get("started_at")?;
        Ok(DayGame {
            seats: [
                seat(row, "p1", "p1_kind", "p1_automated")?,
                seat(row, "p2", "p2_kind", "p2_automated")?,
            ],
            ranked: row.try_get("ranked")?,
            daily: row.try_get("daily")?,
            mode: row.try_get("mode")?,
            reason: row.try_get("reason")?,
            turns: row.try_get("turns")?,
            length_ms: ms_of(ended) - ms_of(started),
        })
    }

    pub async fn read(t: &mut PgTx<'_>, bounds: &DayBounds) -> Result<DayRows, StoreError> {
        run_as(t, None).await?;
        let (start, end) = (bounds.start, bounds.end);
        let games = sqlx::query(GAMES_SQL)
            .bind(start)
            .bind(end)
            .fetch_all(&mut **t)
            .await?;
        let waits = sqlx::query(WAITS_SQL)
            .bind(start)
            .bind(end)
            .fetch_all(&mut **t)
            .await?;
        let turns_ms: Vec<i64> = sqlx::query_scalar(TURNS_SQL)
            .bind(start)
            .bind(end)
            .fetch_all(&mut **t)
            .await?;
        let mut cohorts = Vec::new();
        for back in cohort_offsets() {
            let created_from = start - back * MS_PER_DAY;
            let row = sqlx::query(COHORT_SQL)
                .bind(start)
                .bind(end)
                .bind(created_from)
                .bind(created_from + MS_PER_DAY)
                .fetch_one(&mut **t)
                .await?;
            cohorts.push(DayCohort {
                created: row.try_get("created")?,
                played: row.try_get("played")?,
            });
        }
        let practice = sqlx::query(PRACTICE_SQL)
            .bind(&bounds.day)
            .fetch_all(&mut **t)
            .await?;
        let runs = sqlx::query(RUNS_SQL)
            .bind(&bounds.day)
            .fetch_all(&mut **t)
            .await?;
        let jlore = sqlx::query(JLORE_SQL)
            .bind(start)
            .bind(end)
            .fetch_all(&mut **t)
            .await?;
        let packs_opened: i64 = sqlx::query_scalar(PACKS_SQL)
            .bind(start)
            .bind(end)
            .fetch_one(&mut **t)
            .await?;
        let cosmetics_granted: i64 = sqlx::query_scalar(COSMETICS_SQL)
            .bind(start)
            .bind(end)
            .fetch_one(&mut **t)
            .await?;
        Ok(DayRows {
            games: games.iter().map(game).collect::<Result<_, _>>()?,
            waits_ms: waits
                .iter()
                .map(|row| -> Result<i64, StoreError> {
                    let enqueued: OffsetDateTime = row.try_get("enqueued_at")?;
                    let claimed: OffsetDateTime = row.try_get("claimed_at")?;
                    Ok(ms_of(claimed) - ms_of(enqueued))
                })
                .collect::<Result<_, _>>()?,
            turns_ms,
            cohorts,
            practice: practice
                .iter()
                .map(|row| Ok((row.try_get("outcome")?, row.try_get("count")?)))
                .collect::<Result<_, StoreError>>()?,
            runs: runs
                .iter()
                .map(|row| Ok((row.try_get("mode")?, row.try_get("won")?, row.try_get("count")?)))
                .collect::<Result<_, StoreError>>()?,
            jlore: jlore
                .iter()
                .map(|row| {
                    Ok(DayJlore {
                        reason: row.try_get("reason")?,
                        granted: row.try_get("granted")?,
                        spent: row.try_get("spent")?,
                    })
                })
                .collect::<Result<_, StoreError>>()?,
            packs_opened,
            cosmetics_granted,
        })
    }

    fn row_of(row: &PgRow) -> Result<AdminDailyRow, StoreError> {
        Ok(AdminDailyRow {
            day: row.try_get("day")?,
            figures: row.try_get::<Json<Value>, _>("figures")?.0,
            built_at: ms_of(row.try_get("built_at")?),
        })
    }

    /// The day reads back through `to_char`, since `date::text` follows the session's DateStyle.
    macro_rules! columns {
        () => {
            "to_char(day, 'YYYY-MM-DD') as day, figures, built_at"
        };
    }

    pub async fn get(t: &mut PgTx<'_>, day: &str) -> Result<Option<AdminDailyRow>, StoreError> {
        run_as(t, None).await?;
        let row = sqlx::query(concat!(
            "select ",
            columns!(),
            " from public.admin_daily where day = $1::date"
        ))
        .bind(day)
        .fetch_optional(&mut **t)
        .await?;
        row.as_ref().map(row_of).transpose()
    }

    pub async fn put(
        t: &mut PgTx<'_>,
        day: &str,
        figures: &Value,
        at: i64,
    ) -> Result<AdminDailyRow, StoreError> {
        run_as(t, None).await?;
        let row = sqlx::query(concat!(
            "insert into public.admin_daily as kept (day, figures, built_at)
             values ($1::date, $2::jsonb, to_timestamp($3::double precision / 1000.0))
             on conflict (day) do update
               set figures = kept.figures || excluded.figures, built_at = excluded.built_at
             returning ",
            columns!()
        ))
        .bind(day)
        .bind(Json(figures))
        .bind(at)
        .fetch_one(&mut **t)
        .await?;
        row_of(&row)
    }

    pub async fn range(t: &mut PgTx<'_>, from: &str, to: &str) -> Result<Vec<AdminDailyRow>, StoreError> {
        run_as(t, None).await?;
        let rows = sqlx::query(concat!(
            "select ",
            columns!(),
            " from public.admin_daily where day >= $1::date and day <= $2::date order by day"
        ))
        .bind(from)
        .bind(to)
        .fetch_all(&mut **t)
        .await?;
        rows.iter().map(row_of).collect()
    }

    pub async fn account_counts(t: &mut PgTx<'_>, now: i64) -> Result<AccountCounts, StoreError> {
        run_as(t, None).await?;
        let mut counts = AccountCounts {
            people: 0,
            seen: Vec::new(),
        };
        for days in DASHBOARD_SEEN_DAYS {
            let row = sqlx::query(ACCOUNTS_SQL)
                .bind(now - days * MS_PER_DAY)
                .fetch_one(&mut **t)
                .await?;
            counts.people = row.try_get("people")?;
            counts.seen.push(SeenWithin {
                days,
                people: row.try_get("seen")?,
            });
        }
        Ok(counts)
    }
}

mod fake {
    use indexmap::IndexMap;
    use serde_json::Value;

    use super::{
        AccountCounts, AdminDailyRow, DayBounds, DayCohort, DayGame, DayJlore, DayRows, DaySeat, SeenWithin,
        cohort_offsets,
    };
    use crate::config::{DASHBOARD_SEEN_DAYS, MS_PER_DAY};
    use crate::db::fake::{FakeTables, FakeTx, match_mode_in, person_seats};
    use crate::db::store::{MatchStatus, ProfileKind, ResultRow, StoreError, TicketStatus};
    use crate::economy::store::EconomyReason;

    fn seat(tables: &FakeTables, result: &ResultRow, profile_id: &str) -> Option<DaySeat> {
        let profile = tables.profiles.iter().find(|profile| profile.id == profile_id)?;
        Some(DaySeat {
            profile_id: profile.id.clone(),
            bot: profile.kind == ProfileKind::Bot || !person_seats(tables, result).contains(&profile_id),
        })
    }

    fn is_daily(tables: &FakeTables, match_id: &str) -> bool {
        tables.daily.games.iter().any(|game| game.match_id == match_id)
    }

    fn text<T: serde::Serialize>(value: &T) -> String {
        serde_json::to_value(value)
            .ok()
            .and_then(|value| value.as_str().map(str::to_string))
            .unwrap_or_default()
    }

    pub fn read(f: &mut FakeTx<'_>, bounds: &DayBounds) -> Result<DayRows, StoreError> {
        crate::db::fake::call(f, "admin.daily.read")?;
        let tables: &FakeTables = f.tables();
        let within = |at: i64| (bounds.start..bounds.end).contains(&at);
        let games = tables
            .results
            .iter()
            .filter(|result| within(result.ended_at))
            .filter_map(|result| {
                let row = tables.matches.iter().find(|row| row.id == result.match_id)?;
                Some(DayGame {
                    seats: [
                        seat(tables, result, &result.players.0),
                        seat(tables, result, &result.players.1),
                    ],
                    ranked: row.ranked.unwrap_or(false),
                    daily: is_daily(tables, &row.id),
                    mode: match_mode_in(tables, &row.id).map(|mode| mode.as_str().to_string()),
                    reason: text(&result.reason),
                    turns: result.turns,
                    length_ms: result.ended_at - row.created_at,
                })
            })
            .collect();
        let human = |profile_id: &str| {
            tables
                .profiles
                .iter()
                .any(|profile| profile.id == profile_id && profile.kind == ProfileKind::Human)
        };
        let waits_ms = tables
            .tickets
            .iter()
            .filter(|ticket| ticket.status == TicketStatus::Matched && human(&ticket.profile_id))
            .filter(|ticket| {
                !tables
                    .queue_ticket_terms
                    .iter()
                    .any(|terms| terms.ticket_id == ticket.id && terms.token_id.is_some())
            })
            .filter_map(|ticket| {
                let claimed = *tables.ticket_claims.get(&ticket.id)?;
                within(claimed).then_some(claimed - ticket.enqueued_at)
            })
            .collect();
        let mut turns: IndexMap<(String, String, i32), i64> = IndexMap::new();
        for timing in &tables.action_timings {
            let over = tables.matches.iter().any(|row| {
                row.id == timing.match_id
                    && row.status == MatchStatus::Finished
                    && row.finished_at.is_some_and(within)
            });
            if over && text(&timing.pilot) == "human" && !is_daily(tables, &timing.match_id) {
                let key = (timing.match_id.clone(), text(&timing.seat), timing.turn);
                *turns.entry(key).or_default() += timing.think_ms;
            }
        }
        let played = |profile_id: &str| {
            tables
                .results
                .iter()
                .any(|result| within(result.ended_at) && person_seats(tables, result).contains(&profile_id))
        };
        let cohorts = cohort_offsets()
            .into_iter()
            .map(|back| {
                let from = bounds.start - back * MS_PER_DAY;
                let made: Vec<&str> = tables
                    .profiles
                    .iter()
                    .filter(|profile| {
                        profile.kind == ProfileKind::Human
                            && (from..from + MS_PER_DAY).contains(&profile.created_at)
                    })
                    .map(|profile| profile.id.as_str())
                    .collect();
                DayCohort {
                    created: made.len() as i64,
                    played: made.iter().filter(|id| played(id)).count() as i64,
                }
            })
            .collect();
        let economy = &tables.economy;
        let mut jlore: IndexMap<String, (i64, i64)> = IndexMap::new();
        for grant in economy
            .jlore_grants
            .iter()
            .filter(|grant| !grant.dev && within(grant.at))
        {
            let held = jlore.entry(text(&grant.reason)).or_default();
            if grant.delta > 0 {
                held.0 += grant.delta;
            } else {
                held.1 -= grant.delta;
            }
        }
        jlore.sort_keys();
        let mut practice: Vec<(String, i64)> = economy
            .practice_claim_counts
            .iter()
            .filter(|row| row.day == bounds.day)
            .map(|row| (row.outcome.clone(), row.count))
            .collect();
        practice.sort();
        let mut runs: IndexMap<(String, bool), i64> = IndexMap::new();
        for row in tables.runs.daily.iter().filter(|row| row.day == bounds.day) {
            *runs.entry((row.mode.clone(), row.won)).or_default() += row.count;
        }
        runs.sort_keys();
        Ok(DayRows {
            games,
            waits_ms,
            turns_ms: turns.into_values().collect(),
            cohorts,
            practice,
            runs: runs
                .into_iter()
                .map(|((mode, won), count)| (mode, won, count))
                .collect(),
            jlore: jlore
                .into_iter()
                .map(|(reason, (granted, spent))| DayJlore {
                    reason,
                    granted,
                    spent,
                })
                .collect(),
            packs_opened: economy
                .inventory_grants
                .iter()
                .filter(|grant| {
                    grant.reason == EconomyReason::PackOpen
                        && grant.delta < 0
                        && !grant.dev
                        && within(grant.at)
                })
                .map(|grant| -grant.delta)
                .sum(),
            cosmetics_granted: economy
                .cosmetic_grants
                .iter()
                .filter(|grant| grant.delta == 1 && !grant.dev && within(grant.at))
                .count() as i64,
        })
    }

    fn rows<'t>(f: &'t mut FakeTx<'_>, method: &str) -> Result<&'t mut Vec<AdminDailyRow>, StoreError> {
        crate::db::fake::call(f, method)?;
        Ok(&mut f.tables().admin.daily)
    }

    pub fn get(f: &mut FakeTx<'_>, day: &str) -> Result<Option<AdminDailyRow>, StoreError> {
        Ok(rows(f, "admin.daily.get")?
            .iter()
            .find(|row| row.day == day)
            .cloned())
    }

    /// Postgres's `kept.figures || excluded.figures`: each top-level key replaced, the others kept.
    pub fn put(f: &mut FakeTx<'_>, day: &str, figures: &Value, at: i64) -> Result<AdminDailyRow, StoreError> {
        let rows = rows(f, "admin.daily.put")?;
        let Some(at_row) = rows.iter().position(|row| row.day == day) else {
            let row = AdminDailyRow {
                day: day.to_string(),
                figures: figures.clone(),
                built_at: at,
            };
            rows.push(row.clone());
            return Ok(row);
        };
        let row = &mut rows[at_row];
        if let (Value::Object(kept), Value::Object(new)) = (&mut row.figures, figures) {
            for (key, value) in new {
                kept.insert(key.clone(), value.clone());
            }
        } else {
            row.figures = figures.clone();
        }
        row.built_at = at;
        Ok(row.clone())
    }

    pub fn range(f: &mut FakeTx<'_>, from: &str, to: &str) -> Result<Vec<AdminDailyRow>, StoreError> {
        let mut kept: Vec<AdminDailyRow> = rows(f, "admin.daily.range")?
            .iter()
            .filter(|row| row.day.as_str() >= from && row.day.as_str() <= to)
            .cloned()
            .collect();
        kept.sort_by(|a, b| a.day.cmp(&b.day));
        Ok(kept)
    }

    pub fn account_counts(f: &mut FakeTx<'_>, now: i64) -> Result<AccountCounts, StoreError> {
        crate::db::fake::call(f, "admin.daily.accounts")?;
        let tables: &FakeTables = f.tables();
        let people: Vec<&str> = tables
            .profiles
            .iter()
            .filter(|profile| profile.kind == ProfileKind::Human)
            .map(|profile| profile.id.as_str())
            .collect();
        let seen_since = |since: i64| {
            let seen = |id: &&&str| tables.social.presence.get(**id).is_some_and(|at| *at >= since);
            people.iter().filter(seen).count() as i64
        };
        Ok(AccountCounts {
            people: people.len() as i64,
            seen: DASHBOARD_SEEN_DAYS
                .iter()
                .map(|days| SeenWithin {
                    days: *days,
                    people: seen_since(now - days * MS_PER_DAY),
                })
                .collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn r6026000_a_percentile_is_the_nearest_rank_and_none_of_nothing() {
        assert_eq!(nearest_rank(&[], 50), None);
        assert_eq!(nearest_rank(&[7], 90), Some(7));
        assert_eq!(nearest_rank(&[1, 2, 3, 4], 50), Some(2));
        assert_eq!(nearest_rank(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10], 90), Some(9));
        assert_eq!(nearest_rank(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11], 90), Some(10));
    }

    #[test]
    fn r6026000_a_day_is_its_utc_text_and_only_that_text_parses() {
        let start = parse_day("2026-12-08").expect("a day");
        assert_eq!(day_of(start), "2026-12-08");
        assert_eq!(utc_day_bounds(start + MS_PER_DAY - 1).0, start);
        for bad in [
            "2026-12-8",
            "20261208",
            "2026-12-08T00:00:00Z",
            "2026-02-30",
            " 2026-12-08",
            "",
        ] {
            assert_eq!(parse_day(bad), None, "{bad:?}");
        }
        let now = start + MS_PER_DAY / 2;
        assert!(!is_final(start, now), "today is open");
        assert!(!is_final(start - MS_PER_DAY, now), "yesterday is open");
        assert!(is_final(start - 2 * MS_PER_DAY, now), "the day before is final");
    }

    #[test]
    fn r6026000_the_days_a_pass_rebuilds_are_within_the_most_days_a_read_answers() {
        use crate::config::ADMIN_DAILY_DAYS_MAX;
        const { assert!(ADMIN_DAILY_OPEN_DAYS >= 1 && ADMIN_DAILY_OPEN_DAYS <= ADMIN_DAILY_DAYS_MAX) };
    }

    #[test]
    fn r6026000_missing_days_skip_built_ones_and_stop_at_the_cap_and_the_range() {
        use crate::config::ADMIN_DAILY_BACKFILL_MAX;
        let now = parse_day("2026-12-20").expect("a day") + MS_PER_DAY / 2;
        let today = utc_day_bounds(now).0;
        let row = |back: i64, figures: Value| AdminDailyRow {
            day: day_of(today - back * MS_PER_DAY),
            figures,
            built_at: 0,
        };
        let all = missing_days(now, &[]);
        assert_eq!(all.len(), ADMIN_DAILY_BACKFILL_MAX);
        assert_eq!(all[0], today - ADMIN_DAILY_OPEN_DAYS * MS_PER_DAY);
        let stored = [
            row(ADMIN_DAILY_OPEN_DAYS, json!({ "games": {} })),
            row(ADMIN_DAILY_OPEN_DAYS + 1, json!({ "peaks": {} })),
        ];
        let some = missing_days(now, &stored);
        assert_eq!(some[0], today - (ADMIN_DAILY_OPEN_DAYS + 1) * MS_PER_DAY);
        let full: Vec<AdminDailyRow> = (ADMIN_DAILY_OPEN_DAYS..ADMIN_DAILY_DAYS_MAX)
            .map(|back| row(back, json!({ "games": {} })))
            .collect();
        assert!(missing_days(now, &full).is_empty());
    }
}
