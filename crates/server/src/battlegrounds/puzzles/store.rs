//! Migration 0154's three tables and 0156's over Postgres (`pg`) or the fake (`BgTables::puzzles`), as `puzzles/store.rs` is
//! shaped. Times are epoch ms.

use jackioh_run::battlegrounds::BgPuzzleVersion;
use jackioh_shared::ranked::glicko2::Glicko;

use super::{BgAttemptRow, BgPuzzleProfile, BgPuzzleRow};
use crate::db::store::{StoreResult, Tx};
use crate::puzzles::{DailyAttempt, PickQuery, Prior};

/// R9094000: its `log` condition is migration 0154's index predicate word for word.
const LOGS_PURGE_SQL: &str =
    "update public.battlegrounds_puzzle_attempts set log = '[]'::jsonb where at < $1 and log <> '[]'::jsonb";

/// The fake's tables.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BgPuzzleTables {
    pub puzzles: Vec<BgPuzzleRow>,
    pub attempts: Vec<BgAttemptRow>,
    pub profiles: Vec<BgPuzzleProfile>,
    /// Migration 0156's: a profile, a puzzle of the Hall of Fame and when it was solved.
    pub hall_solves: Vec<(String, String, i64)>,
}

macro_rules! bg_puzzles_dispatch {
    ($self:ident, $name:ident ( $($arg:expr),* $(,)? )) => {
        match $self {
            Tx::Pg(t) => pg::$name(t, $($arg),*).await,
            Tx::Fake(f) => fake::$name(f, $($arg),*),
        }
    };
}

impl Tx<'_> {
    /// Stores a new puzzle; false when its id is taken, or its day and tier already hold an unretired one.
    pub async fn bg_puzzles_insert(&mut self, row: &BgPuzzleRow) -> StoreResult<bool> {
        bg_puzzles_dispatch!(self, insert(row))
    }

    pub async fn bg_puzzles_get(&mut self, id: &str) -> StoreResult<Option<BgPuzzleRow>> {
        bg_puzzles_dispatch!(self, get(id, false))
    }

    /// `bg_puzzles_get`, its row locked to the transaction's end.
    pub async fn bg_puzzles_lock(&mut self, id: &str) -> StoreResult<Option<BgPuzzleRow>> {
        bg_puzzles_dispatch!(self, get(id, true))
    }

    /// How many unretired pooled puzzles `pick` may choose from.
    pub async fn bg_puzzles_pick_count(&mut self, pick: &PickQuery) -> StoreResult<i64> {
        bg_puzzles_dispatch!(self, pick_count(pick))
    }

    /// The one `pick` chooses, and how many it chose from, that one included.
    pub async fn bg_puzzles_pick(&mut self, pick: &PickQuery) -> StoreResult<Option<(BgPuzzleRow, i64)>> {
        bg_puzzles_dispatch!(self, pick(pick))
    }

    /// R9973001: the unretired pooled puzzles of any version but `version`, by id.
    pub async fn bg_puzzles_stale(&mut self, version: &BgPuzzleVersion) -> StoreResult<Vec<String>> {
        bg_puzzles_dispatch!(self, stale(version))
    }

    /// R9973001: the version the puzzle was last found to hold under.
    pub async fn bg_puzzles_stamp(&mut self, id: &str, version: &BgPuzzleVersion) -> StoreResult<()> {
        bg_puzzles_dispatch!(self, stamp(id, version))
    }

    /// R9973001: retires a puzzle as `rules_changed`, once.
    pub async fn bg_puzzles_retire(&mut self, id: &str, at: i64) -> StoreResult<()> {
        bg_puzzles_dispatch!(self, retire(id, at))
    }

    /// One stored attempt more, solved or not, and the puzzle's rating after it.
    pub async fn bg_puzzles_count_attempt(
        &mut self,
        id: &str,
        solved: bool,
        glicko: &Glicko,
    ) -> StoreResult<()> {
        bg_puzzles_dispatch!(self, count_attempt(id, solved, glicko))
    }

    /// Every puzzle of `day` (`YYYY-MM-DD`), retired ones included, by id.
    pub async fn bg_puzzles_of_day(&mut self, day: &str) -> StoreResult<Vec<BgPuzzleRow>> {
        bg_puzzles_dispatch!(self, of_day(day))
    }

    /// The account's attempts on any puzzle of `day`, oldest first, ties by puzzle.
    pub async fn bg_puzzle_dailies_of(
        &mut self,
        profile_id: &str,
        day: &str,
    ) -> StoreResult<Vec<DailyAttempt>> {
        bg_puzzles_dispatch!(self, dailies_of(profile_id, day))
    }

    pub async fn bg_puzzle_attempts_insert(&mut self, row: &BgAttemptRow) -> StoreResult<()> {
        bg_puzzles_dispatch!(self, attempt_insert(row))
    }

    /// What the account's earlier attempts on the puzzle settle.
    pub async fn bg_puzzle_attempts_prior(
        &mut self,
        profile_id: &str,
        puzzle_id: &str,
    ) -> StoreResult<Prior> {
        bg_puzzles_dispatch!(self, attempts_prior(profile_id, puzzle_id))
    }

    /// Marks every attempt of the account on the puzzle as having seen its solution; answers how many.
    pub async fn bg_puzzle_attempts_mark_seen(
        &mut self,
        profile_id: &str,
        puzzle_id: &str,
    ) -> StoreResult<u64> {
        bg_puzzles_dispatch!(self, attempts_mark_seen(profile_id, puzzle_id))
    }

    /// R9094000: empties the log of every attempt made before `before` and keeps its row; answers how many held one.
    pub async fn bg_puzzle_attempts_purge_logs(&mut self, before: i64) -> StoreResult<u64> {
        bg_puzzles_dispatch!(self, attempts_purge_logs(before))
    }

    pub async fn bg_puzzle_profiles_get(&mut self, profile_id: &str) -> StoreResult<Option<BgPuzzleProfile>> {
        bg_puzzles_dispatch!(self, profile_get(profile_id))
    }

    /// The player's row, `start` written first when there is none, locked to the transaction's end.
    pub async fn bg_puzzle_profiles_lock(&mut self, start: &BgPuzzleProfile) -> StoreResult<BgPuzzleProfile> {
        bg_puzzles_dispatch!(self, profile_lock(start))
    }

    pub async fn bg_puzzle_profiles_put(&mut self, row: &BgPuzzleProfile) -> StoreResult<()> {
        bg_puzzles_dispatch!(self, profile_put(row))
    }

    /// R9975001: the Hall of Fame's puzzles the account has solved, by id.
    pub async fn bg_puzzle_hall_solves(&mut self, profile_id: &str) -> StoreResult<Vec<String>> {
        bg_puzzles_dispatch!(self, hall_solves(profile_id))
    }

    /// R9975001: keeps a solve; false when the account had solved it before.
    pub async fn bg_puzzle_hall_solved(
        &mut self,
        profile_id: &str,
        puzzle_id: &str,
        at: i64,
    ) -> StoreResult<bool> {
        bg_puzzles_dispatch!(self, hall_solved(profile_id, puzzle_id, at))
    }
}

mod pg {
    use jackioh_run::battlegrounds::{BgPuzzle, BgPuzzleVersion};
    use jackioh_run::puzzle::Tier;
    use jackioh_shared::ranked::glicko2::Glicko;
    use sqlx::Row;
    use sqlx::postgres::PgRow;
    use sqlx::types::Json;

    use super::super::{BgAttemptRow, BgPuzzleProfile, BgPuzzleRow};
    use crate::db::pg::{PgTx, json, run_as, uuid_text};
    use crate::db::store::StoreError;
    use crate::puzzles::{DailyAttempt, PickQuery, Prior, TierCounts, tier_of, tier_text};

    macro_rules! puzzle_columns {
        () => {
            "id, tier, seed, catalog_version, content_version, position, goal, seeds, solution, lessons, why, rating, \
             deviation, volatility, attempts, solves, created_at, retired_at, to_char(day, 'YYYY-MM-DD') as day"
        };
    }

    fn int(value: i64) -> i32 {
        i32::try_from(value).unwrap_or(i32::MAX)
    }

    fn count(row: &PgRow, column: &str) -> Result<i64, StoreError> {
        Ok(i64::from(row.try_get::<i32, _>(column)?))
    }

    fn tier(row: &PgRow) -> Result<Tier, StoreError> {
        let text: String = row.try_get("tier")?;
        tier_of(&text).ok_or_else(|| StoreError::from(format!("battlegrounds_puzzles: no tier {text:?}")))
    }

    fn glicko(row: &PgRow) -> Result<Glicko, StoreError> {
        Ok(Glicko {
            rating: row.try_get("rating")?,
            deviation: row.try_get("deviation")?,
            volatility: row.try_get("volatility")?,
        })
    }

    fn puzzle_of(row: &PgRow) -> Result<BgPuzzleRow, StoreError> {
        Ok(BgPuzzleRow {
            id: uuid_text(row, "id")?,
            seed: row.try_get("seed")?,
            tier: tier(row)?,
            puzzle: BgPuzzle {
                version: BgPuzzleVersion {
                    catalog: row.try_get("catalog_version")?,
                    content: row.try_get("content_version")?,
                },
                position: row.try_get::<Json<_>, _>("position")?.0,
                goal: row.try_get::<Json<_>, _>("goal")?.0,
                seeds: row.try_get::<Json<_>, _>("seeds")?.0,
            },
            solution: row.try_get::<Json<_>, _>("solution")?.0,
            lessons: row.try_get::<Json<_>, _>("lessons")?.0,
            why: row.try_get("why")?,
            glicko: glicko(row)?,
            attempts: count(row, "attempts")?,
            solves: count(row, "solves")?,
            created_at: row.try_get("created_at")?,
            retired_at: row.try_get("retired_at")?,
            day: row.try_get("day")?,
        })
    }

    pub async fn insert(t: &mut PgTx<'_>, row: &BgPuzzleRow) -> Result<bool, StoreError> {
        run_as(t, None).await?;
        let done = sqlx::query(
            "insert into public.battlegrounds_puzzles
               (id, tier, seed, catalog_version, content_version, position, goal, seeds, solution, lessons, why,
                rating, deviation, volatility, attempts, solves, created_at, day)
             values ($1::uuid, $2, $3, $4, $5, $6::jsonb, $7::jsonb, $8::jsonb, $9::jsonb, $10::jsonb, $11, $12, $13,
                     $14, $15, $16, $17, $18::date)
             on conflict do nothing",
        )
        .bind(&row.id)
        .bind(tier_text(row.tier))
        .bind(&row.seed)
        .bind(&row.puzzle.version.catalog)
        .bind(&row.puzzle.version.content)
        .bind(json(&row.puzzle.position)?)
        .bind(json(&row.puzzle.goal)?)
        .bind(json(&row.puzzle.seeds)?)
        .bind(json(&row.solution)?)
        .bind(json(&row.lessons)?)
        .bind(&row.why)
        .bind(row.glicko.rating)
        .bind(row.glicko.deviation)
        .bind(row.glicko.volatility)
        .bind(int(row.attempts))
        .bind(int(row.solves))
        .bind(row.created_at)
        .bind(&row.day)
        .execute(&mut **t)
        .await?;
        Ok(done.rows_affected() == 1)
    }

    pub async fn get(t: &mut PgTx<'_>, id: &str, lock: bool) -> Result<Option<BgPuzzleRow>, StoreError> {
        run_as(t, None).await?;
        let sql = if lock {
            concat!(
                "select ",
                puzzle_columns!(),
                " from public.battlegrounds_puzzles where id = $1::uuid for update"
            )
        } else {
            concat!(
                "select ",
                puzzle_columns!(),
                " from public.battlegrounds_puzzles where id = $1::uuid"
            )
        };
        let row = sqlx::query(sql).bind(id).fetch_optional(&mut **t).await?;
        row.as_ref().map(puzzle_of).transpose()
    }

    macro_rules! pick_where {
        () => {
            " from public.battlegrounds_puzzles p
              where p.day is null and p.retired_at is null and p.tier = $1 and p.rating between $2 and $3
                and ($4::uuid is null or not exists (
                      select 1 from public.battlegrounds_puzzle_attempts a
                       where a.profile_id = $4::uuid and a.puzzle_id = p.id))"
        };
    }

    pub async fn pick_count(t: &mut PgTx<'_>, pick: &PickQuery) -> Result<i64, StoreError> {
        run_as(t, None).await?;
        let (from, to) = pick.window();
        let row = sqlx::query(concat!("select count(*) as n", pick_where!()))
            .bind(tier_text(pick.tier))
            .bind(from)
            .bind(to)
            .bind(&pick.profile)
            .fetch_one(&mut **t)
            .await?;
        Ok(row.try_get("n")?)
    }

    pub async fn pick(t: &mut PgTx<'_>, pick: &PickQuery) -> Result<Option<(BgPuzzleRow, i64)>, StoreError> {
        run_as(t, None).await?;
        let (from, to) = pick.window();
        // With an offset the order is by id alone.
        let found = sqlx::query(concat!(
            "select p.id, count(*) over () as n",
            pick_where!(),
            " order by case when $6::bigint is null then abs(p.rating - $5) end, p.id offset coalesce($6::bigint, 0) limit 1"
        ))
        .bind(tier_text(pick.tier))
        .bind(from)
        .bind(to)
        .bind(&pick.profile)
        .bind(pick.target)
        .bind(pick.offset)
        .fetch_optional(&mut **t)
        .await?;
        let Some(found) = found else {
            return Ok(None);
        };
        let left: i64 = found.try_get("n")?;
        Ok(get(t, &uuid_text(&found, "id")?, false)
            .await?
            .map(|row| (row, left)))
    }

    pub async fn stale(t: &mut PgTx<'_>, version: &BgPuzzleVersion) -> Result<Vec<String>, StoreError> {
        run_as(t, None).await?;
        let rows = sqlx::query(
            "select id from public.battlegrounds_puzzles
              where day is null and retired_at is null and (catalog_version, content_version) <> ($1, $2)
              order by id",
        )
        .bind(&version.catalog)
        .bind(&version.content)
        .fetch_all(&mut **t)
        .await?;
        rows.iter().map(|row| uuid_text(row, "id")).collect()
    }

    pub async fn stamp(t: &mut PgTx<'_>, id: &str, version: &BgPuzzleVersion) -> Result<(), StoreError> {
        run_as(t, None).await?;
        sqlx::query(
            "update public.battlegrounds_puzzles set catalog_version = $2, content_version = $3 where id = $1::uuid",
        )
        .bind(id)
        .bind(&version.catalog)
        .bind(&version.content)
        .execute(&mut **t)
        .await?;
        Ok(())
    }

    pub async fn retire(t: &mut PgTx<'_>, id: &str, at: i64) -> Result<(), StoreError> {
        run_as(t, None).await?;
        sqlx::query(
            "update public.battlegrounds_puzzles set retired_at = $2, retired_reason = 'rules_changed'
              where id = $1::uuid and retired_at is null",
        )
        .bind(id)
        .bind(at)
        .execute(&mut **t)
        .await?;
        Ok(())
    }

    pub async fn count_attempt(
        t: &mut PgTx<'_>,
        id: &str,
        solved: bool,
        glicko: &Glicko,
    ) -> Result<(), StoreError> {
        run_as(t, None).await?;
        sqlx::query(
            "update public.battlegrounds_puzzles
                set attempts = attempts + 1, solves = solves + $2::int, rating = $3, deviation = $4, volatility = $5
              where id = $1::uuid",
        )
        .bind(id)
        .bind(i32::from(solved))
        .bind(glicko.rating)
        .bind(glicko.deviation)
        .bind(glicko.volatility)
        .execute(&mut **t)
        .await?;
        Ok(())
    }

    pub async fn of_day(t: &mut PgTx<'_>, day: &str) -> Result<Vec<BgPuzzleRow>, StoreError> {
        run_as(t, None).await?;
        let rows = sqlx::query(concat!(
            "select ",
            puzzle_columns!(),
            " from public.battlegrounds_puzzles where day = $1::date order by id"
        ))
        .bind(day)
        .fetch_all(&mut **t)
        .await?;
        rows.iter().map(puzzle_of).collect()
    }

    pub async fn dailies_of(
        t: &mut PgTx<'_>,
        profile_id: &str,
        day: &str,
    ) -> Result<Vec<DailyAttempt>, StoreError> {
        run_as(t, None).await?;
        let rows = sqlx::query(
            "select a.puzzle_id, p.tier, a.solved, a.counted, a.at
               from public.battlegrounds_puzzle_attempts a
               join public.battlegrounds_puzzles p on p.id = a.puzzle_id
              where a.profile_id = $1::uuid and p.day = $2::date
              order by a.at, a.puzzle_id",
        )
        .bind(profile_id)
        .bind(day)
        .fetch_all(&mut **t)
        .await?;
        rows.iter()
            .map(|row| {
                Ok(DailyAttempt {
                    puzzle_id: uuid_text(row, "puzzle_id")?,
                    tier: tier(row)?,
                    solved: row.try_get("solved")?,
                    counted: row.try_get("counted")?,
                    at: row.try_get("at")?,
                })
            })
            .collect()
    }

    pub async fn attempt_insert(t: &mut PgTx<'_>, row: &BgAttemptRow) -> Result<(), StoreError> {
        run_as(t, None).await?;
        sqlx::query(
            "insert into public.battlegrounds_puzzle_attempts
               (id, profile_id, puzzle_id, rated, solved, counted, solution_seen, log, client_ms, at)
             values ($1::uuid, $2::uuid, $3::uuid, $4, $5, $6, $7, $8::jsonb, $9, $10)",
        )
        .bind(&row.id)
        .bind(&row.profile_id)
        .bind(&row.puzzle_id)
        .bind(row.rated)
        .bind(row.solved)
        .bind(row.counted)
        .bind(row.solution_seen)
        .bind(json(&row.log)?)
        .bind(row.client_ms)
        .bind(row.at)
        .execute(&mut **t)
        .await?;
        Ok(())
    }

    pub async fn attempts_prior(
        t: &mut PgTx<'_>,
        profile_id: &str,
        puzzle_id: &str,
    ) -> Result<Prior, StoreError> {
        run_as(t, None).await?;
        let row = sqlx::query(
            "select count(*) > 0 as attempted, coalesce(bool_or(counted), false) as counted,
                    coalesce(bool_or(solution_seen), false) as seen
               from public.battlegrounds_puzzle_attempts where profile_id = $1::uuid and puzzle_id = $2::uuid",
        )
        .bind(profile_id)
        .bind(puzzle_id)
        .fetch_one(&mut **t)
        .await?;
        Ok(Prior {
            attempted: row.try_get("attempted")?,
            counted: row.try_get("counted")?,
            solution_seen: row.try_get("seen")?,
        })
    }

    pub async fn attempts_mark_seen(
        t: &mut PgTx<'_>,
        profile_id: &str,
        puzzle_id: &str,
    ) -> Result<u64, StoreError> {
        run_as(t, None).await?;
        let done = sqlx::query(
            "update public.battlegrounds_puzzle_attempts set solution_seen = true
              where profile_id = $1::uuid and puzzle_id = $2::uuid",
        )
        .bind(profile_id)
        .bind(puzzle_id)
        .execute(&mut **t)
        .await?;
        Ok(done.rows_affected())
    }

    pub async fn attempts_purge_logs(t: &mut PgTx<'_>, before: i64) -> Result<u64, StoreError> {
        run_as(t, None).await?;
        let done = sqlx::query(super::LOGS_PURGE_SQL)
            .bind(before)
            .execute(&mut **t)
            .await?;
        Ok(done.rows_affected())
    }

    macro_rules! profile_columns {
        () => {
            "profile_id, rating, deviation, volatility, rated, solved_easy, solved_medium, solved_hard, daily_easy, \
             daily_medium, daily_hard, streak, to_char(streak_day, 'YYYY-MM-DD') as streak_day, updated_at"
        };
    }

    fn profile_of(row: &PgRow) -> Result<BgPuzzleProfile, StoreError> {
        Ok(BgPuzzleProfile {
            profile_id: uuid_text(row, "profile_id")?,
            glicko: glicko(row)?,
            rated: count(row, "rated")?,
            solved: TierCounts {
                easy: count(row, "solved_easy")?,
                medium: count(row, "solved_medium")?,
                hard: count(row, "solved_hard")?,
            },
            dailies: TierCounts {
                easy: count(row, "daily_easy")?,
                medium: count(row, "daily_medium")?,
                hard: count(row, "daily_hard")?,
            },
            streak: count(row, "streak")?,
            streak_day: row.try_get("streak_day")?,
            updated_at: row.try_get("updated_at")?,
        })
    }

    pub async fn profile_get(
        t: &mut PgTx<'_>,
        profile_id: &str,
    ) -> Result<Option<BgPuzzleProfile>, StoreError> {
        run_as(t, None).await?;
        let row = sqlx::query(concat!(
            "select ",
            profile_columns!(),
            " from public.battlegrounds_puzzle_profiles where profile_id = $1::uuid"
        ))
        .bind(profile_id)
        .fetch_optional(&mut **t)
        .await?;
        row.as_ref().map(profile_of).transpose()
    }

    pub async fn profile_lock(
        t: &mut PgTx<'_>,
        start: &BgPuzzleProfile,
    ) -> Result<BgPuzzleProfile, StoreError> {
        run_as(t, None).await?;
        sqlx::query(
            "insert into public.battlegrounds_puzzle_profiles (profile_id, rating, deviation, volatility, updated_at)
             values ($1::uuid, $2, $3, $4, $5)
             on conflict (profile_id) do nothing",
        )
        .bind(&start.profile_id)
        .bind(start.glicko.rating)
        .bind(start.glicko.deviation)
        .bind(start.glicko.volatility)
        .bind(start.updated_at)
        .execute(&mut **t)
        .await?;
        let row = sqlx::query(concat!(
            "select ",
            profile_columns!(),
            " from public.battlegrounds_puzzle_profiles where profile_id = $1::uuid for update"
        ))
        .bind(&start.profile_id)
        .fetch_one(&mut **t)
        .await?;
        profile_of(&row)
    }

    pub async fn profile_put(t: &mut PgTx<'_>, row: &BgPuzzleProfile) -> Result<(), StoreError> {
        run_as(t, None).await?;
        sqlx::query(
            "update public.battlegrounds_puzzle_profiles
                set rating = $2, deviation = $3, volatility = $4, rated = $5, solved_easy = $6, solved_medium = $7,
                    solved_hard = $8, daily_easy = $9, daily_medium = $10, daily_hard = $11, streak = $12,
                    streak_day = $13::date, updated_at = $14
              where profile_id = $1::uuid",
        )
        .bind(&row.profile_id)
        .bind(row.glicko.rating)
        .bind(row.glicko.deviation)
        .bind(row.glicko.volatility)
        .bind(int(row.rated))
        .bind(int(row.solved.easy))
        .bind(int(row.solved.medium))
        .bind(int(row.solved.hard))
        .bind(int(row.dailies.easy))
        .bind(int(row.dailies.medium))
        .bind(int(row.dailies.hard))
        .bind(int(row.streak))
        .bind(&row.streak_day)
        .bind(row.updated_at)
        .execute(&mut **t)
        .await?;
        Ok(())
    }

    pub async fn hall_solves(t: &mut PgTx<'_>, profile_id: &str) -> Result<Vec<String>, StoreError> {
        run_as(t, None).await?;
        let rows = sqlx::query(
            "select puzzle_id from public.battlegrounds_puzzle_hall_solves where profile_id = $1::uuid order by puzzle_id",
        )
        .bind(profile_id)
        .fetch_all(&mut **t)
        .await?;
        rows.iter().map(|row| Ok(row.try_get("puzzle_id")?)).collect()
    }

    pub async fn hall_solved(
        t: &mut PgTx<'_>,
        profile_id: &str,
        puzzle_id: &str,
        at: i64,
    ) -> Result<bool, StoreError> {
        run_as(t, None).await?;
        let done = sqlx::query(
            "insert into public.battlegrounds_puzzle_hall_solves (profile_id, puzzle_id, solved_at)
             values ($1::uuid, $2, $3) on conflict do nothing",
        )
        .bind(profile_id)
        .bind(puzzle_id)
        .bind(at)
        .execute(&mut **t)
        .await?;
        Ok(done.rows_affected() == 1)
    }
}

mod fake {
    use jackioh_run::battlegrounds::BgPuzzleVersion;
    use jackioh_shared::ranked::glicko2::Glicko;

    use super::super::{BgAttemptRow, BgPuzzleProfile, BgPuzzleRow};
    use super::BgPuzzleTables;
    use crate::db::fake::FakeTx;
    use crate::db::store::StoreError;
    use crate::puzzles::{DailyAttempt, PickQuery, Prior};

    fn call<'t>(f: &'t mut FakeTx<'_>, method: &str) -> Result<&'t mut BgPuzzleTables, StoreError> {
        crate::db::fake::call(f, method)?;
        Ok(&mut f.tables().battlegrounds.puzzles)
    }

    fn row_mut<'t>(
        f: &'t mut FakeTx<'_>,
        method: &str,
        id: &str,
    ) -> Result<Option<&'t mut BgPuzzleRow>, StoreError> {
        Ok(call(f, method)?.puzzles.iter_mut().find(|row| row.id == id))
    }

    fn many(count: usize) -> i64 {
        i64::try_from(count).unwrap_or(i64::MAX)
    }

    pub fn insert(f: &mut FakeTx<'_>, row: &BgPuzzleRow) -> Result<bool, StoreError> {
        let tables = call(f, "bgPuzzles.insert")?;
        let taken = tables.puzzles.iter().any(|held| {
            held.id == row.id
                || (row.day.is_some()
                    && held.day == row.day
                    && held.tier == row.tier
                    && held.retired_at.is_none())
        });
        if !taken {
            tables.puzzles.push(row.clone());
        }
        Ok(!taken)
    }

    pub fn get(f: &mut FakeTx<'_>, id: &str, _lock: bool) -> Result<Option<BgPuzzleRow>, StoreError> {
        Ok(row_mut(f, "bgPuzzles.get", id)?.map(|row| row.clone()))
    }

    fn candidates<'t>(tables: &'t BgPuzzleTables, pick: &PickQuery) -> Vec<&'t BgPuzzleRow> {
        let (from, to) = pick.window();
        let attempted = |id: &str| {
            let mut attempts = tables.attempts.iter();
            attempts.any(|row| Some(&row.profile_id) == pick.profile.as_ref() && row.puzzle_id == id)
        };
        tables
            .puzzles
            .iter()
            .filter(|row| {
                row.day.is_none()
                    && row.retired_at.is_none()
                    && row.tier == pick.tier
                    && (from..=to).contains(&row.glicko.rating)
                    && !attempted(&row.id)
            })
            .collect()
    }

    pub fn pick_count(f: &mut FakeTx<'_>, pick: &PickQuery) -> Result<i64, StoreError> {
        Ok(many(candidates(call(f, "bgPuzzles.pickCount")?, pick).len()))
    }

    pub fn pick(f: &mut FakeTx<'_>, pick: &PickQuery) -> Result<Option<(BgPuzzleRow, i64)>, StoreError> {
        let mut found = candidates(call(f, "bgPuzzles.pick")?, pick);
        let far = |row: &BgPuzzleRow| match pick.offset {
            None => (row.glicko.rating - pick.target).abs(),
            Some(_) => 0.0,
        };
        found.sort_by(|a, b| far(a).total_cmp(&far(b)).then_with(|| a.id.cmp(&b.id)));
        let at = usize::try_from(pick.offset.unwrap_or(0)).unwrap_or(usize::MAX);
        Ok(found.get(at).map(|row| ((*row).clone(), many(found.len()))))
    }

    pub fn stale(f: &mut FakeTx<'_>, version: &BgPuzzleVersion) -> Result<Vec<String>, StoreError> {
        let tables = call(f, "bgPuzzles.stale")?;
        let mut ids: Vec<String> = tables
            .puzzles
            .iter()
            .filter(|row| row.day.is_none() && row.retired_at.is_none() && row.puzzle.version != *version)
            .map(|row| row.id.clone())
            .collect();
        ids.sort();
        Ok(ids)
    }

    pub fn stamp(f: &mut FakeTx<'_>, id: &str, version: &BgPuzzleVersion) -> Result<(), StoreError> {
        if let Some(row) = row_mut(f, "bgPuzzles.stamp", id)? {
            row.puzzle.version = version.clone();
        }
        Ok(())
    }

    pub fn retire(f: &mut FakeTx<'_>, id: &str, at: i64) -> Result<(), StoreError> {
        if let Some(row) = row_mut(f, "bgPuzzles.retire", id)? {
            row.retired_at.get_or_insert(at);
        }
        Ok(())
    }

    pub fn count_attempt(
        f: &mut FakeTx<'_>,
        id: &str,
        solved: bool,
        glicko: &Glicko,
    ) -> Result<(), StoreError> {
        if let Some(row) = row_mut(f, "bgPuzzles.countAttempt", id)? {
            row.attempts += 1;
            row.solves += i64::from(solved);
            row.glicko = *glicko;
        }
        Ok(())
    }

    pub fn of_day(f: &mut FakeTx<'_>, day: &str) -> Result<Vec<BgPuzzleRow>, StoreError> {
        let tables = call(f, "bgPuzzles.ofDay")?;
        let of_day = tables
            .puzzles
            .iter()
            .filter(|row| row.day.as_deref() == Some(day));
        let mut rows: Vec<BgPuzzleRow> = of_day.cloned().collect();
        rows.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(rows)
    }

    pub fn dailies_of(
        f: &mut FakeTx<'_>,
        profile_id: &str,
        day: &str,
    ) -> Result<Vec<DailyAttempt>, StoreError> {
        let tables = call(f, "bgPuzzleAttempts.dailiesOf")?;
        let mut found: Vec<DailyAttempt> = tables
            .attempts
            .iter()
            .filter(|row| row.profile_id == profile_id)
            .filter_map(|row| {
                let mut puzzles = tables.puzzles.iter();
                let puzzle =
                    puzzles.find(|held| held.id == row.puzzle_id && held.day.as_deref() == Some(day))?;
                Some(DailyAttempt {
                    puzzle_id: row.puzzle_id.clone(),
                    tier: puzzle.tier,
                    solved: row.solved,
                    counted: row.counted,
                    at: row.at,
                })
            })
            .collect();
        found.sort_by(|a, b| (a.at, &a.puzzle_id).cmp(&(b.at, &b.puzzle_id)));
        Ok(found)
    }

    pub fn attempt_insert(f: &mut FakeTx<'_>, row: &BgAttemptRow) -> Result<(), StoreError> {
        let tables = call(f, "bgPuzzleAttempts.insert")?;
        let clash = tables.attempts.iter().any(|held| {
            held.profile_id == row.profile_id
                && held.puzzle_id == row.puzzle_id
                && ((held.rated && row.rated) || (held.counted && row.counted))
        });
        if clash {
            return Err(StoreError::from(
                "battlegrounds_puzzle_attempts: rated or counted twice",
            ));
        }
        tables.attempts.push(row.clone());
        Ok(())
    }

    fn of<'t>(
        tables: &'t mut BgPuzzleTables,
        profile_id: &str,
        puzzle_id: &str,
    ) -> impl Iterator<Item = &'t mut BgAttemptRow> {
        tables
            .attempts
            .iter_mut()
            .filter(move |row| row.profile_id == profile_id && row.puzzle_id == puzzle_id)
    }

    pub fn attempts_prior(
        f: &mut FakeTx<'_>,
        profile_id: &str,
        puzzle_id: &str,
    ) -> Result<Prior, StoreError> {
        let mut prior = Prior::default();
        for row in of(call(f, "bgPuzzleAttempts.prior")?, profile_id, puzzle_id) {
            prior.attempted = true;
            prior.counted |= row.counted;
            prior.solution_seen |= row.solution_seen;
        }
        Ok(prior)
    }

    pub fn attempts_mark_seen(
        f: &mut FakeTx<'_>,
        profile_id: &str,
        puzzle_id: &str,
    ) -> Result<u64, StoreError> {
        let mut marked = 0;
        for row in of(call(f, "bgPuzzleAttempts.markSeen")?, profile_id, puzzle_id) {
            row.solution_seen = true;
            marked += 1;
        }
        Ok(marked)
    }

    pub fn attempts_purge_logs(f: &mut FakeTx<'_>, before: i64) -> Result<u64, StoreError> {
        let mut purged = 0;
        for row in &mut call(f, "bgPuzzleAttempts.purgeLogs")?.attempts {
            if row.at < before && !row.log.is_empty() {
                row.log.clear();
                purged += 1;
            }
        }
        Ok(purged)
    }

    pub fn profile_get(f: &mut FakeTx<'_>, profile_id: &str) -> Result<Option<BgPuzzleProfile>, StoreError> {
        let tables = call(f, "bgPuzzleProfiles.get")?;
        Ok(tables
            .profiles
            .iter()
            .find(|row| row.profile_id == profile_id)
            .cloned())
    }

    pub fn profile_lock(f: &mut FakeTx<'_>, start: &BgPuzzleProfile) -> Result<BgPuzzleProfile, StoreError> {
        let known = f.tables().profiles.iter().any(|row| row.id == start.profile_id);
        let tables = call(f, "bgPuzzleProfiles.lock")?;
        let mut held = tables.profiles.iter();
        if let Some(row) = held.find(|row| row.profile_id == start.profile_id) {
            return Ok(row.clone());
        }
        if !known {
            return Err(StoreError::from(
                "battlegrounds_puzzle_profiles.profile_id: no such profile",
            ));
        }
        tables.profiles.push(start.clone());
        Ok(start.clone())
    }

    pub fn profile_put(f: &mut FakeTx<'_>, row: &BgPuzzleProfile) -> Result<(), StoreError> {
        let tables = call(f, "bgPuzzleProfiles.put")?;
        let mut held = tables.profiles.iter_mut();
        if let Some(held) = held.find(|held| held.profile_id == row.profile_id) {
            *held = row.clone();
        }
        Ok(())
    }

    pub fn hall_solves(f: &mut FakeTx<'_>, profile_id: &str) -> Result<Vec<String>, StoreError> {
        let solves = call(f, "bgPuzzleHall.solves")?.hall_solves.iter();
        let mut ids: Vec<String> = solves
            .filter(|(profile, _, _)| profile == profile_id)
            .map(|(_, puzzle, _)| puzzle.clone())
            .collect();
        ids.sort();
        Ok(ids)
    }

    pub fn hall_solved(
        f: &mut FakeTx<'_>,
        profile_id: &str,
        puzzle_id: &str,
        at: i64,
    ) -> Result<bool, StoreError> {
        let solves = &mut call(f, "bgPuzzleHall.solved")?.hall_solves;
        let new = !solves
            .iter()
            .any(|(profile, puzzle, _)| profile == profile_id && puzzle == puzzle_id);
        if new {
            solves.push((profile_id.to_string(), puzzle_id.to_string(), at));
        }
        Ok(new)
    }
}
