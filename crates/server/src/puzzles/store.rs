//! Migrations 0124's to 0129's tables over Postgres (`pg`) or the fake (`FakeTables::puzzles`), each method a
//! `Tx` method `puzzles_*`, `puzzle_profiles_*`, `puzzle_attempts_*` or `rush_*`, as `runs.rs` is shaped. Times are epoch ms.

use jackioh_run::puzzle::Tier;
use jackioh_shared::ranked::glicko2::Glicko;

use super::battles::{Battle, BattleChallenge};
use super::boards::{BoardCursor, BoardKey, Listed, Standing};
use super::rush::{RushCandidate, RushRun};
use super::{AttemptRow, DailyAttempt, PickQuery, Prior, PuzzleProfile, PuzzleRow, TierCounts};
use crate::db::store::{StoreResult, Tx};

/// R9094000: empties the logs of the attempts before `$1`. Its `log` condition is migration 0130's index
/// predicate word for word, without which the update scans the table (`tests/store/puzzle_boards_plans.rs`).
pub const PUZZLE_LOGS_PURGE_SQL: &str =
    "update public.puzzle_attempts set log = '[]'::jsonb where at < $1 and log <> '[]'::jsonb";

/// The fake's tables.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PuzzleTables {
    pub puzzles: Vec<PuzzleRow>,
    pub attempts: Vec<AttemptRow>,
    pub profiles: Vec<PuzzleProfile>,
    pub rushes: Vec<RushRun>,
    pub battles: Vec<Battle>,
    pub challenges: Vec<BattleChallenge>,
}

macro_rules! puzzles_dispatch {
    ($self:ident, $name:ident ( $($arg:expr),* $(,)? )) => {
        match $self {
            Tx::Pg(t) => pg::$name(t, $($arg),*).await,
            Tx::Fake(f) => fake::$name(f, $($arg),*),
        }
    };
}

impl Tx<'_> {
    /// R8356003, R8357000: stores a new puzzle; false when its id is taken, or its day and tier already
    /// hold an unretired one.
    pub async fn puzzles_insert(&mut self, row: &PuzzleRow) -> StoreResult<bool> {
        puzzles_dispatch!(self, insert(row))
    }

    /// R8366000: stores a Hall of Fame puzzle, or brings the stored one up to `row` and unretired, keeping
    /// its attempts.
    pub async fn puzzles_put_hall(&mut self, row: &PuzzleRow) -> StoreResult<()> {
        puzzles_dispatch!(self, put_hall(row))
    }

    pub async fn puzzles_get(&mut self, id: &str) -> StoreResult<Option<PuzzleRow>> {
        puzzles_dispatch!(self, get(id, false))
    }

    /// `puzzles_get`, its row locked to the transaction's end.
    pub async fn puzzles_lock(&mut self, id: &str) -> StoreResult<Option<PuzzleRow>> {
        puzzles_dispatch!(self, get(id, true))
    }

    /// R8356000: how many puzzles `pick` may choose from.
    pub async fn puzzles_pick_count(&mut self, pick: &PickQuery) -> StoreResult<i64> {
        puzzles_dispatch!(self, pick_count(pick))
    }

    /// R8356000: the puzzle `pick` chooses, and how many it chose from, that one included, whatever the
    /// offset (R9411000): none chosen from an account is none left to it.
    pub async fn puzzles_pick(&mut self, pick: &PickQuery) -> StoreResult<Option<(PuzzleRow, i64)>> {
        puzzles_dispatch!(self, pick(pick))
    }

    /// R8354003: the hash the serve check folded the stored solution to.
    pub async fn puzzles_set_hash(&mut self, id: &str, final_hash: &str) -> StoreResult<()> {
        puzzles_dispatch!(self, set_hash(id, final_hash))
    }

    /// R8356000: retires a puzzle the serve check refused, once.
    pub async fn puzzles_retire(&mut self, id: &str, at: i64, reason: &str) -> StoreResult<()> {
        puzzles_dispatch!(self, retire(id, at, reason))
    }

    /// R8356001: one stored attempt more, solved or not, and the puzzle's rating after it.
    pub async fn puzzles_count_attempt(
        &mut self,
        id: &str,
        solved: bool,
        glicko: &Glicko,
    ) -> StoreResult<()> {
        puzzles_dispatch!(self, count_attempt(id, solved, glicko))
    }

    /// R8356003: unretired generated puzzles of `tier` by rating bucket of `width` from `low`, `buckets` of
    /// them; a rating outside `low..=high` is in none, `high` in the last.
    pub async fn puzzles_bucket_counts(
        &mut self,
        tier: Tier,
        low: i32,
        high: i32,
        width: i32,
    ) -> StoreResult<Vec<i64>> {
        puzzles_dispatch!(self, bucket_counts(tier, low, high, width))
    }

    pub async fn puzzle_profiles_get(&mut self, profile_id: &str) -> StoreResult<Option<PuzzleProfile>> {
        puzzles_dispatch!(self, profile_get(profile_id))
    }

    /// R8356001: the player's row, `start` written first when there is none, locked to the transaction's end.
    pub async fn puzzle_profiles_lock(&mut self, start: &PuzzleProfile) -> StoreResult<PuzzleProfile> {
        puzzles_dispatch!(self, profile_lock(start))
    }

    pub async fn puzzle_profiles_put(&mut self, row: &PuzzleProfile) -> StoreResult<()> {
        puzzles_dispatch!(self, profile_put(row))
    }

    /// R8362000, R8362001: up to `limit` players a board lists strictly after `after`, best first, ties by profile
    /// id; never a banned account, nor one of `hidden`.
    pub async fn puzzle_board_page(
        &mut self,
        key: BoardKey,
        hidden: &[String],
        after: Option<&BoardCursor>,
        limit: i64,
    ) -> StoreResult<Vec<Listed>> {
        puzzles_dispatch!(self, board_page(key, hidden, after, limit))
    }

    /// R8362000: how many players a board lists above `at`'s value, and before `at` in its order.
    pub async fn puzzle_board_standing(
        &mut self,
        key: BoardKey,
        hidden: &[String],
        at: &BoardCursor,
    ) -> StoreResult<Standing> {
        puzzles_dispatch!(self, board_standing(key, hidden, at))
    }

    pub async fn puzzle_attempts_insert(&mut self, row: &AttemptRow) -> StoreResult<()> {
        puzzles_dispatch!(self, attempt_insert(row))
    }

    /// R8356001: what the account's earlier attempts on the puzzle settle.
    pub async fn puzzle_attempts_prior(&mut self, profile_id: &str, puzzle_id: &str) -> StoreResult<Prior> {
        Ok(self
            .puzzle_attempts_prior_and_next(profile_id, puzzle_id, None)
            .await?
            .0)
    }

    /// `puzzle_attempts_prior`, and whether the account has seen `next`'s solution (R8358000), in one statement.
    pub async fn puzzle_attempts_prior_and_next(
        &mut self,
        profile_id: &str,
        puzzle_id: &str,
        next: Option<&str>,
    ) -> StoreResult<(Prior, bool)> {
        puzzles_dispatch!(self, attempt_prior(profile_id, puzzle_id, next))
    }

    /// R8356001: marks every attempt of the account on the puzzle as having seen its solution; answers how many.
    pub async fn puzzle_attempts_mark_seen(&mut self, profile_id: &str, puzzle_id: &str) -> StoreResult<u64> {
        puzzles_dispatch!(self, attempt_mark_seen(profile_id, puzzle_id))
    }

    /// R8357000: every puzzle of `day` (`YYYY-MM-DD`), retired ones included, by id.
    pub async fn puzzles_of_day(&mut self, day: &str) -> StoreResult<Vec<PuzzleRow>> {
        puzzles_dispatch!(self, of_day(day))
    }

    /// R8357000, R8357001: the account's attempts on any puzzle of `day`, oldest first, ties by puzzle.
    pub async fn puzzle_dailies_of(&mut self, profile_id: &str, day: &str) -> StoreResult<Vec<DailyAttempt>> {
        puzzles_dispatch!(self, dailies_of(profile_id, day))
    }

    /// R8366000: the Hall of Fame puzzles the account has a counted solve of, by id.
    pub async fn puzzle_hall_solves(&mut self, profile_id: &str) -> StoreResult<Vec<String>> {
        puzzles_dispatch!(self, hall_solves(profile_id))
    }

    /// The account's attempts, oldest first.
    pub async fn puzzle_attempts_of(&mut self, profile_id: &str) -> StoreResult<Vec<AttemptRow>> {
        puzzles_dispatch!(self, attempts_of(profile_id))
    }

    /// R9094000: empties the log of every attempt made before `before` and keeps its row; answers how many held one.
    pub async fn puzzle_attempts_purge_logs(&mut self, before: i64) -> StoreResult<u64> {
        puzzles_dispatch!(self, attempts_purge_logs(before))
    }

    /// R8358000: every unretired generated puzzle whose solution the account has not seen, by id.
    pub async fn rush_candidates(&mut self, profile_id: &str) -> StoreResult<Vec<RushCandidate>> {
        puzzles_dispatch!(self, rush_candidates(profile_id))
    }

    /// R8358000: `rush_candidates` in the rating bucket or buckets at the least distance from `aim`
    /// (at most two: an aim on a bucket's lowest rating is as near the bucket below), `dealt` left
    /// out, still by id; with no account, nothing counts as attempted or seen (R10637004). What `pick` chooses
    /// from; battles deal a hundred at once and keep the full list.
    pub async fn rush_candidates_near(
        &mut self,
        profile_id: Option<&str>,
        aim: i32,
        dealt: &[String],
    ) -> StoreResult<Vec<RushCandidate>> {
        puzzles_dispatch!(self, rush_candidates_near(profile_id, aim, dealt))
    }

    /// R8358001, R8359001: a new run; an error when the account holds another open solo one, or, for a battle's
    /// run, another open battle one.
    pub async fn rush_insert(&mut self, run: &RushRun) -> StoreResult<()> {
        puzzles_dispatch!(self, rush_insert(run))
    }

    /// The run, its row locked to the transaction's end when `lock`.
    pub async fn rush_get(&mut self, id: &str, lock: bool) -> StoreResult<Option<RushRun>> {
        puzzles_dispatch!(self, rush_get(id, lock))
    }

    /// The run's puzzles, score, strikes and end, as they stand now.
    pub async fn rush_put(&mut self, run: &RushRun) -> StoreResult<()> {
        puzzles_dispatch!(self, rush_put(run))
    }

    /// The account's runs not over yet, a battle's among them.
    pub async fn rush_open(&mut self, profile_id: &str) -> StoreResult<Vec<RushRun>> {
        puzzles_dispatch!(self, rush_open(profile_id))
    }

    /// R8358002: the open runs whose deadline is before `before`, as (run, account), the oldest first.
    pub async fn rush_due(&mut self, before: i64) -> StoreResult<Vec<(String, String)>> {
        puzzles_dispatch!(self, rush_due(before))
    }

    /// R8358002: the run's counted solves by the tier of their puzzles.
    pub async fn rush_solves(&mut self, id: &str) -> StoreResult<TierCounts> {
        puzzles_dispatch!(self, rush_solves(id))
    }

    /// R8359001: a new battle, not settled; its runs are inserted after it.
    pub async fn battles_insert(&mut self, battle: &Battle) -> StoreResult<()> {
        puzzles_dispatch!(self, battle_insert(battle))
    }

    /// The battle, its row locked to the transaction's end when `lock`.
    pub async fn battles_get(&mut self, id: &str, lock: bool) -> StoreResult<Option<Battle>> {
        puzzles_dispatch!(self, battle_get(id, lock))
    }

    /// R8359001: how the battle ended, once: false when it was settled before.
    pub async fn battles_settle(&mut self, battle: &Battle) -> StoreResult<bool> {
        puzzles_dispatch!(self, battle_settle(battle))
    }

    /// The battle's runs, by account, their rows locked to the transaction's end when `lock`.
    pub async fn battles_runs(&mut self, id: &str, lock: bool) -> StoreResult<Vec<RushRun>> {
        puzzles_dispatch!(self, battle_runs(id, lock))
    }

    /// R8359001: the battles not settled whose deadline is before `before`, the oldest first.
    pub async fn battles_due(&mut self, before: i64) -> StoreResult<Vec<String>> {
        puzzles_dispatch!(self, battles_due(before))
    }

    /// R8359002: a new challenge, one of the pair's that lapsed by its making deleted first; false when an open
    /// one stands.
    pub async fn battle_challenges_insert(&mut self, row: &BattleChallenge) -> StoreResult<bool> {
        puzzles_dispatch!(self, challenge_insert(row))
    }

    pub async fn battle_challenges_get(&mut self, id: &str) -> StoreResult<Option<BattleChallenge>> {
        puzzles_dispatch!(self, challenge_get(id))
    }

    /// R8359002: takes the challenge away, answered or canceled; false when it was gone.
    pub async fn battle_challenges_close(&mut self, id: &str) -> StoreResult<bool> {
        puzzles_dispatch!(self, challenge_close(id))
    }

    /// R8359002: the challenges the account sent or received that have not lapsed by `now`, oldest first.
    pub async fn battle_challenges_of(
        &mut self,
        profile_id: &str,
        now: i64,
    ) -> StoreResult<Vec<BattleChallenge>> {
        puzzles_dispatch!(self, challenges_of(profile_id, now))
    }

    /// R8359002: takes every challenge between the two away, either way; answers how many.
    pub async fn battle_challenges_close_between(&mut self, x: &str, y: &str) -> StoreResult<u64> {
        puzzles_dispatch!(self, challenges_close_between(x, y))
    }

    /// R8359002: deletes the challenges lapsed by `now`; answers the rows that went, in no promised
    /// order (R9756000). Every row is still open: an answered one is deleted, not closed.
    pub async fn battle_challenges_purge(&mut self, now: i64) -> StoreResult<Vec<BattleChallenge>> {
        puzzles_dispatch!(self, challenges_purge(now))
    }
}

/// The bucket a rating falls in, if any.
fn bucket_of(rating: f64, low: i32, high: i32, width: i32) -> Option<usize> {
    if rating < f64::from(low) || rating > f64::from(high) || width <= 0 {
        return None;
    }
    let last = bucket_count(low, high, width).saturating_sub(1);
    Some((((rating - f64::from(low)) / f64::from(width)).floor() as usize).min(last))
}

fn bucket_count(low: i32, high: i32, width: i32) -> usize {
    usize::try_from((high - low).max(0) / width.max(1))
        .unwrap_or(0)
        .max(1)
}

mod pg {
    use jackioh_engine::wire::Action;
    use jackioh_run::puzzle::{PuzzleSolution, Tier, band};
    use jackioh_shared::ranked::glicko2::Glicko;
    use sqlx::postgres::PgRow;
    use sqlx::types::Json;
    use sqlx::{AssertSqlSafe, Row};

    use super::super::battles::{Battle, BattleChallenge, BattleKind, Ghost, Rival, Winner};
    use super::super::boards::{BoardCursor, BoardKey, Listed, Standing, board_page_sql, board_standing_sql};
    use super::super::rush::{RushCandidate, RushKind, RushRun};
    use super::super::{
        AttemptMode, AttemptRow, DailyAttempt, PickQuery, Prior, PuzzleKind, PuzzleProfile, PuzzleRow,
        RushBests, TierCounts, tier_of, tier_text,
    };
    use super::{bucket_count, bucket_of};
    use crate::config::PUZZLE_POOL_BUCKET_WIDTH;
    use crate::db::pg::{PgTx, json, run_as, uuid_text};
    use crate::db::store::StoreError;
    use crate::username::render_username;

    macro_rules! puzzle_columns {
        () => {
            "id, kind, tier, goal, seed, rating, deviation, volatility, attempts, solves, catalog_version, \
             generator_version, policy_version, position, solution, final_hash, created_at, retired_at, \
             retired_reason, to_char(day, 'YYYY-MM-DD') as day, daily_tier"
        };
    }

    fn bad(what: &str, text: &str) -> StoreError {
        StoreError::from(format!("puzzles: no {what} {text:?}"))
    }

    fn puzzle_of(row: &PgRow) -> Result<PuzzleRow, StoreError> {
        let kind: String = row.try_get("kind")?;
        let tier: String = row.try_get("tier")?;
        let policy: String = row.try_get("policy_version")?;
        let daily_tier: Option<String> = row.try_get("daily_tier")?;
        let solution: Option<Json<Vec<Action>>> = row.try_get("solution")?;
        let final_hash: Option<String> = row.try_get("final_hash")?;
        let glicko = Glicko {
            rating: row.try_get("rating")?,
            deviation: row.try_get("deviation")?,
            volatility: row.try_get("volatility")?,
        };
        let generator_version: i32 = row.try_get("generator_version")?;
        let puzzle = jackioh_run::puzzle::Puzzle {
            id: row.try_get("id")?,
            catalog_version: row.try_get("catalog_version")?,
            generator_version: u32::try_from(generator_version).map_err(|_| bad("generator", "negative"))?,
            policy_version: serde_json::from_value(serde_json::Value::String(policy.clone()))
                .map_err(|_| bad("policy", &policy))?,
            tier: tier_of(&tier).ok_or_else(|| bad("tier", &tier))?,
            goal: row.try_get::<Json<_>, _>("goal")?.0,
            position: row.try_get::<Json<_>, _>("position")?.0,
            rating: super::super::whole(glicko.rating),
            solution: solution.zip(final_hash).map(|(log, final_hash)| PuzzleSolution {
                log: log.0,
                final_hash,
            }),
        };
        let attempts: i32 = row.try_get("attempts")?;
        let solves: i32 = row.try_get("solves")?;
        Ok(PuzzleRow {
            puzzle,
            kind: PuzzleKind::parse(&kind).ok_or_else(|| bad("kind", &kind))?,
            seed: row.try_get("seed")?,
            glicko,
            attempts: i64::from(attempts),
            solves: i64::from(solves),
            created_at: row.try_get("created_at")?,
            retired_at: row.try_get("retired_at")?,
            retired_reason: row.try_get("retired_reason")?,
            day: row.try_get("day")?,
            daily_tier: daily_tier
                .map(|text| tier_of(&text).ok_or_else(|| bad("daily tier", &text)))
                .transpose()?,
        })
    }

    pub async fn insert(t: &mut PgTx<'_>, row: &PuzzleRow) -> Result<bool, StoreError> {
        run_as(t, None).await?;
        let puzzle = &row.puzzle;
        let policy = serde_json::to_value(puzzle.policy_version)
            .map_err(|error| StoreError::from(error.to_string()))?;
        let done = sqlx::query(
            "insert into public.puzzles (id, kind, tier, goal, seed, rating, deviation, volatility, attempts, solves,
                                         catalog_version, generator_version, policy_version, position, solution,
                                         final_hash, created_at, retired_at, retired_reason, day, daily_tier)
             values ($1, $2, $3, $4::jsonb, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14::jsonb, $15::jsonb, $16,
                     $17, $18, $19, $20::date, $21)
             on conflict do nothing",
        )
        .bind(&puzzle.id)
        .bind(row.kind.name())
        .bind(tier_text(puzzle.tier))
        .bind(json(&puzzle.goal)?)
        .bind(&row.seed)
        .bind(row.glicko.rating)
        .bind(row.glicko.deviation)
        .bind(row.glicko.volatility)
        .bind(i32::try_from(row.attempts).unwrap_or(i32::MAX))
        .bind(i32::try_from(row.solves).unwrap_or(i32::MAX))
        .bind(&puzzle.catalog_version)
        .bind(i32::try_from(puzzle.generator_version).unwrap_or(i32::MAX))
        .bind(policy.as_str().unwrap_or_default().to_string())
        .bind(json(&puzzle.position)?)
        .bind(puzzle.solution.as_ref().map(|solution| json(&solution.log)).transpose()?)
        .bind(puzzle.solution.as_ref().map(|solution| solution.final_hash.clone()))
        .bind(row.created_at)
        .bind(row.retired_at)
        .bind(&row.retired_reason)
        .bind(&row.day)
        .bind(row.daily_tier.map(tier_text))
        .execute(&mut **t)
        .await?;
        Ok(done.rows_affected() == 1)
    }

    pub async fn put_hall(t: &mut PgTx<'_>, row: &PuzzleRow) -> Result<(), StoreError> {
        if insert(t, row).await? {
            return Ok(());
        }
        let puzzle = &row.puzzle;
        let policy = serde_json::to_value(puzzle.policy_version)
            .map_err(|error| StoreError::from(error.to_string()))?;
        sqlx::query(
            "update public.puzzles
                set goal = $2::jsonb, rating = $3, catalog_version = $4, generator_version = $5,
                    policy_version = $6, position = $7::jsonb, solution = $8::jsonb, final_hash = $9,
                    retired_at = null, retired_reason = null
              where id = $1 and kind = 'hall'",
        )
        .bind(&puzzle.id)
        .bind(json(&puzzle.goal)?)
        .bind(row.glicko.rating)
        .bind(&puzzle.catalog_version)
        .bind(i32::try_from(puzzle.generator_version).unwrap_or(i32::MAX))
        .bind(policy.as_str().unwrap_or_default().to_string())
        .bind(json(&puzzle.position)?)
        .bind(
            puzzle
                .solution
                .as_ref()
                .map(|solution| json(&solution.log))
                .transpose()?,
        )
        .bind(
            puzzle
                .solution
                .as_ref()
                .map(|solution| solution.final_hash.clone()),
        )
        .execute(&mut **t)
        .await?;
        Ok(())
    }

    pub async fn get(t: &mut PgTx<'_>, id: &str, lock: bool) -> Result<Option<PuzzleRow>, StoreError> {
        run_as(t, None).await?;
        let sql = if lock {
            concat!(
                "select ",
                puzzle_columns!(),
                " from public.puzzles where id = $1 for update"
            )
        } else {
            concat!("select ", puzzle_columns!(), " from public.puzzles where id = $1")
        };
        let row = sqlx::query(sql).bind(id).fetch_optional(&mut **t).await?;
        row.as_ref().map(puzzle_of).transpose()
    }

    macro_rules! pick_where {
        () => {
            " from public.puzzles p
              where p.kind = 'generated' and p.retired_at is null and p.tier = $1
                and p.rating between $2 and $3
                and ($4::uuid is null or not exists (
                      select 1 from public.puzzle_attempts a where a.profile_id = $4::uuid and a.puzzle_id = p.id))"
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

    pub async fn pick(t: &mut PgTx<'_>, pick: &PickQuery) -> Result<Option<(PuzzleRow, i64)>, StoreError> {
        run_as(t, None).await?;
        let (from, to) = pick.window();
        let query = match pick.offset {
            None => sqlx::query(concat!(
                "select p.id, count(*) over () as n",
                pick_where!(),
                " order by abs(p.rating - $5), p.id collate \"C\" limit 1"
            ))
            .bind(tier_text(pick.tier))
            .bind(from)
            .bind(to)
            .bind(&pick.profile)
            .bind(pick.target),
            Some(offset) => sqlx::query(concat!(
                "select p.id, count(*) over () as n",
                pick_where!(),
                " order by p.id collate \"C\" offset $5 limit 1"
            ))
            .bind(tier_text(pick.tier))
            .bind(from)
            .bind(to)
            .bind(&pick.profile)
            .bind(offset),
        };
        let Some(found) = query.fetch_optional(&mut **t).await? else {
            return Ok(None);
        };
        let id: String = found.try_get("id")?;
        let left: i64 = found.try_get("n")?;
        Ok(get(t, &id, false).await?.map(|row| (row, left)))
    }

    pub async fn set_hash(t: &mut PgTx<'_>, id: &str, final_hash: &str) -> Result<(), StoreError> {
        run_as(t, None).await?;
        sqlx::query("update public.puzzles set final_hash = $2 where id = $1 and solution is not null")
            .bind(id)
            .bind(final_hash)
            .execute(&mut **t)
            .await?;
        Ok(())
    }

    pub async fn retire(t: &mut PgTx<'_>, id: &str, at: i64, reason: &str) -> Result<(), StoreError> {
        run_as(t, None).await?;
        sqlx::query(
            "update public.puzzles set retired_at = $2, retired_reason = $3 where id = $1 and retired_at is null",
        )
        .bind(id)
        .bind(at)
        .bind(reason)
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
            "update public.puzzles
                set attempts = attempts + 1, solves = solves + $2::int, rating = $3, deviation = $4, volatility = $5
              where id = $1",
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

    pub async fn bucket_counts(
        t: &mut PgTx<'_>,
        tier: Tier,
        low: i32,
        high: i32,
        width: i32,
    ) -> Result<Vec<i64>, StoreError> {
        run_as(t, None).await?;
        let rows = sqlx::query(
            "select rating from public.puzzles
              where kind = 'generated' and retired_at is null and tier = $1 and rating between $2 and $3",
        )
        .bind(tier_text(tier))
        .bind(f64::from(low))
        .bind(f64::from(high))
        .fetch_all(&mut **t)
        .await?;
        let mut counts = vec![0; bucket_count(low, high, width)];
        for row in &rows {
            if let Some(at) = bucket_of(row.try_get("rating")?, low, high, width) {
                counts[at] += 1;
            }
        }
        Ok(counts)
    }

    macro_rules! profile_columns {
        () => {
            "profile_id::text, puzzle_rating, puzzle_deviation, puzzle_volatility, puzzle_rated, battle_rating,
             battle_deviation, battle_volatility, battle_games, solved_easy, solved_medium, solved_hard, daily_easy,
             daily_medium, daily_hard, rush_easy, rush_medium, rush_hard, rush_mixed, streak,
             to_char(streak_day, 'YYYY-MM-DD') as streak_day, hall_solved, updated_at"
        };
    }

    fn count(row: &PgRow, column: &str) -> Result<i64, StoreError> {
        Ok(i64::from(row.try_get::<i32, _>(column)?))
    }

    fn profile_of(row: &PgRow) -> Result<PuzzleProfile, StoreError> {
        Ok(PuzzleProfile {
            profile_id: row.try_get("profile_id")?,
            puzzle: Glicko {
                rating: row.try_get("puzzle_rating")?,
                deviation: row.try_get("puzzle_deviation")?,
                volatility: row.try_get("puzzle_volatility")?,
            },
            puzzle_rated: count(row, "puzzle_rated")?,
            battle: Glicko {
                rating: row.try_get("battle_rating")?,
                deviation: row.try_get("battle_deviation")?,
                volatility: row.try_get("battle_volatility")?,
            },
            battle_games: count(row, "battle_games")?,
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
            rush_best: RushBests {
                easy: count(row, "rush_easy")?,
                medium: count(row, "rush_medium")?,
                hard: count(row, "rush_hard")?,
                mixed: count(row, "rush_mixed")?,
            },
            streak: count(row, "streak")?,
            streak_day: row.try_get("streak_day")?,
            hall_solved: count(row, "hall_solved")?,
            updated_at: row.try_get("updated_at")?,
        })
    }

    pub async fn profile_get(
        t: &mut PgTx<'_>,
        profile_id: &str,
    ) -> Result<Option<PuzzleProfile>, StoreError> {
        run_as(t, None).await?;
        let row = sqlx::query(concat!(
            "select ",
            profile_columns!(),
            " from public.puzzle_profiles where profile_id = $1::uuid"
        ))
        .bind(profile_id)
        .fetch_optional(&mut **t)
        .await?;
        row.as_ref().map(profile_of).transpose()
    }

    pub async fn profile_lock(t: &mut PgTx<'_>, start: &PuzzleProfile) -> Result<PuzzleProfile, StoreError> {
        run_as(t, None).await?;
        sqlx::query(
            "insert into public.puzzle_profiles (profile_id, puzzle_rating, puzzle_deviation, puzzle_volatility,
                                                 battle_rating, battle_deviation, battle_volatility, updated_at)
             values ($1::uuid, $2, $3, $4, $5, $6, $7, $8)
             on conflict (profile_id) do nothing",
        )
        .bind(&start.profile_id)
        .bind(start.puzzle.rating)
        .bind(start.puzzle.deviation)
        .bind(start.puzzle.volatility)
        .bind(start.battle.rating)
        .bind(start.battle.deviation)
        .bind(start.battle.volatility)
        .bind(start.updated_at)
        .execute(&mut **t)
        .await?;
        let row = sqlx::query(concat!(
            "select ",
            profile_columns!(),
            " from public.puzzle_profiles where profile_id = $1::uuid for update"
        ))
        .bind(&start.profile_id)
        .fetch_one(&mut **t)
        .await?;
        profile_of(&row)
    }

    fn int(value: i64) -> i32 {
        i32::try_from(value).unwrap_or(i32::MAX)
    }

    pub async fn profile_put(t: &mut PgTx<'_>, row: &PuzzleProfile) -> Result<(), StoreError> {
        run_as(t, None).await?;
        sqlx::query(
            "update public.puzzle_profiles
                set puzzle_rating = $2, puzzle_deviation = $3, puzzle_volatility = $4, puzzle_rated = $5,
                    battle_rating = $6, battle_deviation = $7, battle_volatility = $8, battle_games = $9,
                    solved_easy = $10, solved_medium = $11, solved_hard = $12,
                    daily_easy = $13, daily_medium = $14, daily_hard = $15,
                    rush_easy = $16, rush_medium = $17, rush_hard = $18, rush_mixed = $19,
                    streak = $20, streak_day = $21::date, hall_solved = $22, updated_at = $23
              where profile_id = $1::uuid",
        )
        .bind(&row.profile_id)
        .bind(row.puzzle.rating)
        .bind(row.puzzle.deviation)
        .bind(row.puzzle.volatility)
        .bind(int(row.puzzle_rated))
        .bind(row.battle.rating)
        .bind(row.battle.deviation)
        .bind(row.battle.volatility)
        .bind(int(row.battle_games))
        .bind(int(row.solved.easy))
        .bind(int(row.solved.medium))
        .bind(int(row.solved.hard))
        .bind(int(row.dailies.easy))
        .bind(int(row.dailies.medium))
        .bind(int(row.dailies.hard))
        .bind(int(row.rush_best.easy))
        .bind(int(row.rush_best.medium))
        .bind(int(row.rush_best.hard))
        .bind(int(row.rush_best.mixed))
        .bind(int(row.streak))
        .bind(&row.streak_day)
        .bind(int(row.hall_solved))
        .bind(row.updated_at)
        .execute(&mut **t)
        .await?;
        Ok(())
    }

    pub async fn board_page(
        t: &mut PgTx<'_>,
        key: BoardKey,
        hidden: &[String],
        after: Option<&BoardCursor>,
        limit: i64,
    ) -> Result<Vec<Listed>, StoreError> {
        run_as(t, None).await?;
        let mut query = sqlx::query(AssertSqlSafe(board_page_sql(key, after.is_some())))
            .bind(hidden)
            .bind(limit);
        if let Some(cursor) = after {
            query = query.bind(cursor.value).bind(&cursor.profile_id);
        }
        let rows = query.fetch_all(&mut **t).await?;
        rows.iter()
            .map(|row| {
                Ok(Listed {
                    profile_id: row.try_get("profile_id")?,
                    username: render_username(
                        &row.try_get::<String, _>("username_base")?,
                        row.try_get::<Option<i32>, _>("username_tag")?.map(i64::from),
                    ),
                    value: row.try_get("value")?,
                })
            })
            .collect()
    }

    pub async fn board_standing(
        t: &mut PgTx<'_>,
        key: BoardKey,
        hidden: &[String],
        at: &BoardCursor,
    ) -> Result<Standing, StoreError> {
        run_as(t, None).await?;
        let row = sqlx::query(AssertSqlSafe(board_standing_sql(key)))
            .bind(hidden)
            .bind(at.value)
            .bind(&at.profile_id)
            .fetch_one(&mut **t)
            .await?;
        Ok(Standing {
            better: row.try_get("better")?,
            ahead: row.try_get("ahead")?,
        })
    }

    pub async fn attempt_insert(t: &mut PgTx<'_>, row: &AttemptRow) -> Result<(), StoreError> {
        run_as(t, None).await?;
        sqlx::query(
            "insert into public.puzzle_attempts (id, profile_id, puzzle_id, mode, rated, solved, counted,
                                                 solution_seen, log, client_ms, at, rush_run)
             values ($1::uuid, $2::uuid, $3, $4, $5, $6, $7, $8, $9::jsonb, $10, $11, $12::uuid)",
        )
        .bind(&row.id)
        .bind(&row.profile_id)
        .bind(&row.puzzle_id)
        .bind(row.mode.name())
        .bind(row.rated)
        .bind(row.solved)
        .bind(row.counted)
        .bind(row.solution_seen)
        .bind(json(&row.log)?)
        .bind(row.client_ms)
        .bind(row.at)
        .bind(&row.rush_run)
        .execute(&mut **t)
        .await?;
        Ok(())
    }

    pub async fn attempt_prior(
        t: &mut PgTx<'_>,
        profile_id: &str,
        puzzle_id: &str,
        next: Option<&str>,
    ) -> Result<(Prior, bool), StoreError> {
        run_as(t, None).await?;
        let row = sqlx::query(
            "select count(*) filter (where puzzle_id = $2) > 0 as attempted,
                    coalesce(bool_or(counted) filter (where puzzle_id = $2), false) as counted,
                    coalesce(bool_or(solution_seen) filter (where puzzle_id = $2), false) as seen,
                    coalesce(bool_or(solution_seen) filter (where puzzle_id = $3), false) as next_seen
               from public.puzzle_attempts where profile_id = $1::uuid and puzzle_id in ($2, $3)",
        )
        .bind(profile_id)
        .bind(puzzle_id)
        .bind(next)
        .fetch_one(&mut **t)
        .await?;
        let prior = Prior {
            attempted: row.try_get("attempted")?,
            counted: row.try_get("counted")?,
            solution_seen: row.try_get("seen")?,
        };
        Ok((prior, row.try_get("next_seen")?))
    }

    pub async fn attempt_mark_seen(
        t: &mut PgTx<'_>,
        profile_id: &str,
        puzzle_id: &str,
    ) -> Result<u64, StoreError> {
        run_as(t, None).await?;
        let done = sqlx::query(
            "update public.puzzle_attempts set solution_seen = true where profile_id = $1::uuid and puzzle_id = $2",
        )
        .bind(profile_id)
        .bind(puzzle_id)
        .execute(&mut **t)
        .await?;
        Ok(done.rows_affected())
    }

    pub async fn of_day(t: &mut PgTx<'_>, day: &str) -> Result<Vec<PuzzleRow>, StoreError> {
        run_as(t, None).await?;
        let rows = sqlx::query(concat!(
            "select ",
            puzzle_columns!(),
            " from public.puzzles where day = $1::date order by id collate \"C\""
        ))
        .bind(day)
        .fetch_all(&mut **t)
        .await?;
        rows.iter().map(puzzle_of).collect()
    }

    pub async fn hall_solves(t: &mut PgTx<'_>, profile_id: &str) -> Result<Vec<String>, StoreError> {
        run_as(t, None).await?;
        let rows = sqlx::query(
            "select puzzle_id from public.puzzle_attempts
              where profile_id = $1::uuid and mode = 'hall' and counted
              order by puzzle_id collate \"C\"",
        )
        .bind(profile_id)
        .fetch_all(&mut **t)
        .await?;
        rows.iter().map(|row| Ok(row.try_get("puzzle_id")?)).collect()
    }

    pub async fn dailies_of(
        t: &mut PgTx<'_>,
        profile_id: &str,
        day: &str,
    ) -> Result<Vec<DailyAttempt>, StoreError> {
        run_as(t, None).await?;
        let rows = sqlx::query(
            "select a.puzzle_id, p.daily_tier, a.solved, a.counted, a.at
               from public.puzzle_attempts a join public.puzzles p on p.id = a.puzzle_id
              where a.profile_id = $1::uuid and p.day = $2::date
              order by a.at, a.puzzle_id collate \"C\"",
        )
        .bind(profile_id)
        .bind(day)
        .fetch_all(&mut **t)
        .await?;
        rows.iter()
            .map(|row| {
                let tier: String = row.try_get("daily_tier")?;
                Ok(DailyAttempt {
                    puzzle_id: row.try_get("puzzle_id")?,
                    tier: tier_of(&tier).ok_or_else(|| bad("daily tier", &tier))?,
                    solved: row.try_get("solved")?,
                    counted: row.try_get("counted")?,
                    at: row.try_get("at")?,
                })
            })
            .collect()
    }

    pub async fn attempts_of(t: &mut PgTx<'_>, profile_id: &str) -> Result<Vec<AttemptRow>, StoreError> {
        run_as(t, None).await?;
        let rows = sqlx::query(
            "select id, profile_id, puzzle_id, mode, rated, solved, counted, solution_seen, log, client_ms, at,
                    rush_run::text
               from public.puzzle_attempts where profile_id = $1::uuid order by at, id",
        )
        .bind(profile_id)
        .fetch_all(&mut **t)
        .await?;
        rows.iter()
            .map(|row| {
                let mode: String = row.try_get("mode")?;
                Ok(AttemptRow {
                    id: uuid_text(row, "id")?,
                    profile_id: uuid_text(row, "profile_id")?,
                    puzzle_id: row.try_get("puzzle_id")?,
                    mode: AttemptMode::parse(&mode).ok_or_else(|| bad("mode", &mode))?,
                    rated: row.try_get("rated")?,
                    solved: row.try_get("solved")?,
                    counted: row.try_get("counted")?,
                    solution_seen: row.try_get("solution_seen")?,
                    log: row.try_get::<Json<_>, _>("log")?.0,
                    client_ms: row.try_get("client_ms")?,
                    at: row.try_get("at")?,
                    rush_run: row.try_get("rush_run")?,
                })
            })
            .collect()
    }

    pub async fn attempts_purge_logs(t: &mut PgTx<'_>, before: i64) -> Result<u64, StoreError> {
        run_as(t, None).await?;
        let done = sqlx::query(super::PUZZLE_LOGS_PURGE_SQL)
            .bind(before)
            .execute(&mut **t)
            .await?;
        Ok(done.rows_affected())
    }

    fn candidate_of(row: &PgRow) -> Result<RushCandidate, StoreError> {
        let tier: String = row.try_get("tier")?;
        Ok(RushCandidate {
            id: row.try_get("id")?,
            tier: tier_of(&tier).ok_or_else(|| bad("tier", &tier))?,
            rating: row.try_get("rating")?,
            attempted: row.try_get("attempted")?,
        })
    }

    pub async fn rush_candidates(
        t: &mut PgTx<'_>,
        profile_id: &str,
    ) -> Result<Vec<RushCandidate>, StoreError> {
        run_as(t, None).await?;
        let rows = sqlx::query(
            "select p.id, p.tier, p.rating, a.puzzle_id is not null as attempted
               from public.puzzles p
               left join (select puzzle_id, bool_or(solution_seen) as seen
                            from public.puzzle_attempts where profile_id = $1::uuid group by puzzle_id) a
                 on a.puzzle_id = p.id
              where p.kind = 'generated' and p.retired_at is null and not coalesce(a.seen, false)
              order by p.id collate \"C\"",
        )
        .bind(profile_id)
        .fetch_all(&mut **t)
        .await?;
        rows.iter().map(candidate_of).collect()
    }

    /// R8358000: `rush_candidates` in the bucket or buckets at the least distance from `aim`
    /// (`rush::rush_bucket`, `rush::rush_bucket_distance`), `dealt` left out, still by id: one statement,
    /// so `pick` costs no more round trips. An empty `dealt` excludes nothing (`<> all` of no ids).
    pub async fn rush_candidates_near(
        t: &mut PgTx<'_>,
        profile_id: Option<&str>,
        aim: i32,
        dealt: &[String],
    ) -> Result<Vec<RushCandidate>, StoreError> {
        run_as(t, None).await?;
        let rows = sqlx::query(
            "with filtered as (
                select p.id, p.tier, p.rating, a.puzzle_id is not null as attempted,
                       floor((p.rating - $3) / $4) as bucket
                  from public.puzzles p
                  left join (select puzzle_id, bool_or(solution_seen) as seen
                               from public.puzzle_attempts where profile_id = $1::uuid group by puzzle_id) a
                    on a.puzzle_id = p.id
                 where p.kind = 'generated' and p.retired_at is null and not coalesce(a.seen, false)
                   and p.id <> all($5::text[])
             ),
             distances as (
                select id, tier, rating, attempted,
                       greatest($2 - ($3 + bucket * $4 + $4), ($3 + bucket * $4) - $2, 0::float8) as distance
                  from filtered
             )
             select id, tier, rating, attempted from distances
              where distance = (select min(distance) from distances)
              order by id collate \"C\"",
        )
        .bind(profile_id)
        .bind(f64::from(aim))
        .bind(f64::from(band(Tier::Easy).0))
        .bind(f64::from(PUZZLE_POOL_BUCKET_WIDTH))
        .bind(dealt)
        .fetch_all(&mut **t)
        .await?;
        rows.iter().map(candidate_of).collect()
    }

    macro_rules! rush_select {
        ($rest:literal) => {
            concat!(
                "select id::text, profile_id::text, rush, battle::text, seed, started_at, deadline, puzzles,
                        served_at, score, strikes, last_solve_at, finished_at
                   from public.rush_runs ",
                $rest
            )
        };
    }

    fn rush_of(row: &PgRow) -> Result<RushRun, StoreError> {
        let rush: String = row.try_get("rush")?;
        Ok(RushRun {
            id: row.try_get("id")?,
            profile_id: row.try_get("profile_id")?,
            rush: RushKind::parse(&rush).ok_or_else(|| bad("rush", &rush))?,
            battle: row.try_get("battle")?,
            seed: row.try_get("seed")?,
            started_at: row.try_get("started_at")?,
            deadline: row.try_get("deadline")?,
            puzzles: row.try_get::<Json<_>, _>("puzzles")?.0,
            served_at: row.try_get("served_at")?,
            score: count(row, "score")?,
            strikes: count(row, "strikes")?,
            last_solve_at: row.try_get("last_solve_at")?,
            finished_at: row.try_get("finished_at")?,
        })
    }

    pub async fn rush_insert(t: &mut PgTx<'_>, run: &RushRun) -> Result<(), StoreError> {
        run_as(t, None).await?;
        sqlx::query(
            "insert into public.rush_runs (id, profile_id, rush, battle, seed, started_at, deadline, puzzles,
                                           served_at, score, strikes, finished_at, last_solve_at)
             values ($1::uuid, $2::uuid, $3, $4::uuid, $5, $6, $7, $8::jsonb, $9, $10, $11, $12, $13)",
        )
        .bind(&run.id)
        .bind(&run.profile_id)
        .bind(run.rush.name())
        .bind(&run.battle)
        .bind(&run.seed)
        .bind(run.started_at)
        .bind(run.deadline)
        .bind(json(&run.puzzles)?)
        .bind(run.served_at)
        .bind(int(run.score))
        .bind(int(run.strikes))
        .bind(run.finished_at)
        .bind(run.last_solve_at)
        .execute(&mut **t)
        .await?;
        Ok(())
    }

    pub async fn rush_get(t: &mut PgTx<'_>, id: &str, lock: bool) -> Result<Option<RushRun>, StoreError> {
        run_as(t, None).await?;
        let sql = if lock {
            rush_select!("where id = $1::uuid for update")
        } else {
            rush_select!("where id = $1::uuid")
        };
        let row = sqlx::query(sql).bind(id).fetch_optional(&mut **t).await?;
        row.as_ref().map(rush_of).transpose()
    }

    pub async fn rush_put(t: &mut PgTx<'_>, run: &RushRun) -> Result<(), StoreError> {
        run_as(t, None).await?;
        sqlx::query(
            "update public.rush_runs
                set puzzles = $2::jsonb, served_at = $3, score = $4, strikes = $5, finished_at = $6,
                    last_solve_at = $7
              where id = $1::uuid",
        )
        .bind(&run.id)
        .bind(json(&run.puzzles)?)
        .bind(run.served_at)
        .bind(int(run.score))
        .bind(int(run.strikes))
        .bind(run.finished_at)
        .bind(run.last_solve_at)
        .execute(&mut **t)
        .await?;
        Ok(())
    }

    pub async fn rush_open(t: &mut PgTx<'_>, profile_id: &str) -> Result<Vec<RushRun>, StoreError> {
        run_as(t, None).await?;
        let rows = sqlx::query(rush_select!(
            "where profile_id = $1::uuid and finished_at is null order by started_at, id"
        ))
        .bind(profile_id)
        .fetch_all(&mut **t)
        .await?;
        rows.iter().map(rush_of).collect()
    }

    pub async fn rush_due(t: &mut PgTx<'_>, before: i64) -> Result<Vec<(String, String)>, StoreError> {
        run_as(t, None).await?;
        let rows = sqlx::query(
            "select id::text, profile_id::text from public.rush_runs
              where finished_at is null and deadline < $1 order by deadline, id",
        )
        .bind(before)
        .fetch_all(&mut **t)
        .await?;
        rows.iter()
            .map(|row| Ok((row.try_get("id")?, row.try_get("profile_id")?)))
            .collect()
    }

    pub async fn rush_solves(t: &mut PgTx<'_>, id: &str) -> Result<TierCounts, StoreError> {
        run_as(t, None).await?;
        let row = sqlx::query(
            "select count(*) filter (where p.tier = 'easy') as easy,
                    count(*) filter (where p.tier = 'medium') as medium,
                    count(*) filter (where p.tier = 'hard') as hard
               from public.puzzle_attempts a join public.puzzles p on p.id = a.puzzle_id
              where a.rush_run = $1::uuid and a.counted",
        )
        .bind(id)
        .fetch_one(&mut **t)
        .await?;
        Ok(TierCounts {
            easy: row.try_get("easy")?,
            medium: row.try_get("medium")?,
            hard: row.try_get("hard")?,
        })
    }

    macro_rules! battle_select {
        ($rest:literal) => {
            concat!(
                "select id::text, kind, seed, puzzles, starts_at, deadline, a_profile::text, b_kind, b_profile::text,
                        ghost_name, ghost_rating, ghost_timeline, settled_at, winner, a_before, a_after, b_before,
                        b_after
                   from public.rush_battles ",
                $rest
            )
        };
    }

    fn battle_of(row: &PgRow) -> Result<Battle, StoreError> {
        let kind: String = row.try_get("kind")?;
        let winner: Option<String> = row.try_get("winner")?;
        let b_kind: String = row.try_get("b_kind")?;
        let b = if b_kind == "ghost" {
            Rival::Ghost(Ghost {
                name: row.try_get("ghost_name")?,
                rating: row.try_get("ghost_rating")?,
                timeline: row.try_get::<Json<_>, _>("ghost_timeline")?.0,
            })
        } else {
            Rival::Player(row.try_get("b_profile")?)
        };
        let moved = |before: &str, after: &str| -> Result<Option<(f64, f64)>, StoreError> {
            let before: Option<f64> = row.try_get(before)?;
            Ok(before.zip(row.try_get(after)?))
        };
        Ok(Battle {
            id: row.try_get("id")?,
            kind: BattleKind::parse(&kind).ok_or_else(|| bad("battle kind", &kind))?,
            seed: row.try_get("seed")?,
            puzzles: row.try_get::<Json<_>, _>("puzzles")?.0,
            starts_at: row.try_get("starts_at")?,
            deadline: row.try_get("deadline")?,
            a: row.try_get("a_profile")?,
            b,
            settled_at: row.try_get("settled_at")?,
            winner: winner
                .map(|text| Winner::parse(&text).ok_or_else(|| bad("winner", &text)))
                .transpose()?,
            a_move: moved("a_before", "a_after")?,
            b_move: moved("b_before", "b_after")?,
        })
    }

    pub async fn battle_insert(t: &mut PgTx<'_>, battle: &Battle) -> Result<(), StoreError> {
        run_as(t, None).await?;
        let (b_kind, b_profile, ghost) = match &battle.b {
            Rival::Player(profile) => ("player", profile.as_ref(), None),
            Rival::Ghost(ghost) => ("ghost", None, Some(ghost)),
        };
        sqlx::query(
            "insert into public.rush_battles (id, kind, seed, puzzles, starts_at, deadline, a_profile, b_kind,
                                              b_profile, ghost_name, ghost_rating, ghost_timeline)
             values ($1::uuid, $2, $3, $4::jsonb, $5, $6, $7::uuid, $8, $9::uuid, $10, $11, $12::jsonb)",
        )
        .bind(&battle.id)
        .bind(battle.kind.name())
        .bind(&battle.seed)
        .bind(json(&battle.puzzles)?)
        .bind(battle.starts_at)
        .bind(battle.deadline)
        .bind(&battle.a)
        .bind(b_kind)
        .bind(b_profile)
        .bind(ghost.map(|ghost| ghost.name.clone()))
        .bind(ghost.map(|ghost| ghost.rating))
        .bind(ghost.map(|ghost| json(&ghost.timeline)).transpose()?)
        .execute(&mut **t)
        .await?;
        Ok(())
    }

    pub async fn battle_get(t: &mut PgTx<'_>, id: &str, lock: bool) -> Result<Option<Battle>, StoreError> {
        run_as(t, None).await?;
        let sql = if lock {
            battle_select!("where id = $1::uuid for update")
        } else {
            battle_select!("where id = $1::uuid")
        };
        let row = sqlx::query(sql).bind(id).fetch_optional(&mut **t).await?;
        row.as_ref().map(battle_of).transpose()
    }

    pub async fn battle_settle(t: &mut PgTx<'_>, battle: &Battle) -> Result<bool, StoreError> {
        run_as(t, None).await?;
        let done = sqlx::query(
            "update public.rush_battles
                set settled_at = $2, winner = $3, a_before = $4, a_after = $5, b_before = $6, b_after = $7
              where id = $1::uuid and settled_at is null",
        )
        .bind(&battle.id)
        .bind(battle.settled_at)
        .bind(battle.winner.map(Winner::name))
        .bind(battle.a_move.map(|moved| moved.0))
        .bind(battle.a_move.map(|moved| moved.1))
        .bind(battle.b_move.map(|moved| moved.0))
        .bind(battle.b_move.map(|moved| moved.1))
        .execute(&mut **t)
        .await?;
        Ok(done.rows_affected() == 1)
    }

    pub async fn battle_runs(t: &mut PgTx<'_>, id: &str, lock: bool) -> Result<Vec<RushRun>, StoreError> {
        run_as(t, None).await?;
        let sql = if lock {
            rush_select!("where battle = $1::uuid order by profile_id for update")
        } else {
            rush_select!("where battle = $1::uuid order by profile_id")
        };
        let rows = sqlx::query(sql).bind(id).fetch_all(&mut **t).await?;
        rows.iter().map(rush_of).collect()
    }

    pub async fn battles_due(t: &mut PgTx<'_>, before: i64) -> Result<Vec<String>, StoreError> {
        run_as(t, None).await?;
        let rows = sqlx::query(
            "select id::text from public.rush_battles
              where settled_at is null and deadline < $1 order by deadline, id",
        )
        .bind(before)
        .fetch_all(&mut **t)
        .await?;
        rows.iter().map(|row| Ok(row.try_get("id")?)).collect()
    }

    fn challenge_of(row: &PgRow) -> Result<BattleChallenge, StoreError> {
        Ok(BattleChallenge {
            id: row.try_get("id")?,
            from_profile: row.try_get("from_profile")?,
            to_profile: row.try_get("to_profile")?,
            created_at: row.try_get("created_at")?,
            expires_at: row.try_get("expires_at")?,
        })
    }

    pub async fn challenge_insert(t: &mut PgTx<'_>, row: &BattleChallenge) -> Result<bool, StoreError> {
        run_as(t, None).await?;
        sqlx::query(
            "delete from public.rush_battle_challenges
              where from_profile = $1::uuid and to_profile = $2::uuid and expires_at <= $3",
        )
        .bind(&row.from_profile)
        .bind(&row.to_profile)
        .bind(row.created_at)
        .execute(&mut **t)
        .await?;
        let done = sqlx::query(
            "insert into public.rush_battle_challenges (id, from_profile, to_profile, created_at, expires_at)
             values ($1::uuid, $2::uuid, $3::uuid, $4, $5)
             on conflict (from_profile, to_profile) do nothing",
        )
        .bind(&row.id)
        .bind(&row.from_profile)
        .bind(&row.to_profile)
        .bind(row.created_at)
        .bind(row.expires_at)
        .execute(&mut **t)
        .await?;
        Ok(done.rows_affected() == 1)
    }

    pub async fn challenge_get(t: &mut PgTx<'_>, id: &str) -> Result<Option<BattleChallenge>, StoreError> {
        run_as(t, None).await?;
        let row = sqlx::query(
            "select id::text, from_profile::text, to_profile::text, created_at, expires_at
               from public.rush_battle_challenges where id = $1::uuid",
        )
        .bind(id)
        .fetch_optional(&mut **t)
        .await?;
        row.as_ref().map(challenge_of).transpose()
    }

    pub async fn challenge_close(t: &mut PgTx<'_>, id: &str) -> Result<bool, StoreError> {
        run_as(t, None).await?;
        let done = sqlx::query("delete from public.rush_battle_challenges where id = $1::uuid")
            .bind(id)
            .execute(&mut **t)
            .await?;
        Ok(done.rows_affected() == 1)
    }

    pub async fn challenges_of(
        t: &mut PgTx<'_>,
        profile_id: &str,
        now: i64,
    ) -> Result<Vec<BattleChallenge>, StoreError> {
        run_as(t, None).await?;
        let rows = sqlx::query(
            "select id::text, from_profile::text, to_profile::text, created_at, expires_at
               from public.rush_battle_challenges
              where (from_profile = $1::uuid or to_profile = $1::uuid) and expires_at > $2
              order by created_at, id",
        )
        .bind(profile_id)
        .bind(now)
        .fetch_all(&mut **t)
        .await?;
        rows.iter().map(challenge_of).collect()
    }

    pub async fn challenges_close_between(t: &mut PgTx<'_>, x: &str, y: &str) -> Result<u64, StoreError> {
        run_as(t, None).await?;
        let done = sqlx::query(
            "delete from public.rush_battle_challenges
              where (from_profile = $1::uuid and to_profile = $2::uuid)
                 or (from_profile = $2::uuid and to_profile = $1::uuid)",
        )
        .bind(x)
        .bind(y)
        .execute(&mut **t)
        .await?;
        Ok(done.rows_affected())
    }

    pub async fn challenges_purge(t: &mut PgTx<'_>, now: i64) -> Result<Vec<BattleChallenge>, StoreError> {
        run_as(t, None).await?;
        let rows = sqlx::query(
            "delete from public.rush_battle_challenges where expires_at <= $1
              returning id::text, from_profile::text, to_profile::text, created_at, expires_at",
        )
        .bind(now)
        .fetch_all(&mut **t)
        .await?;
        rows.iter().map(challenge_of).collect()
    }
}

mod fake {
    use jackioh_run::puzzle::Tier;
    use jackioh_shared::ranked::glicko2::Glicko;

    use super::super::battles::{Battle, BattleChallenge};
    use super::super::boards::{BoardCursor, BoardKey, Listed, Standing};
    use super::super::rush::{RushCandidate, RushRun, rush_bucket, rush_bucket_distance};
    use super::super::{
        AttemptMode, AttemptRow, DailyAttempt, PickQuery, Prior, PuzzleKind, PuzzleProfile, PuzzleRow,
        TierCounts,
    };
    use super::{PuzzleTables, bucket_count, bucket_of};
    use crate::db::fake::FakeTx;
    use crate::db::store::{ProfileStatus, StoreError};

    fn call<'t>(f: &'t mut FakeTx<'_>, method: &str) -> Result<&'t mut PuzzleTables, StoreError> {
        crate::db::fake::call(f, method)?;
        Ok(&mut f.tables().puzzles)
    }

    pub fn insert(f: &mut FakeTx<'_>, row: &PuzzleRow) -> Result<bool, StoreError> {
        let tables = call(f, "puzzles.insert")?;
        if tables.puzzles.iter().any(|held| held.puzzle.id == row.puzzle.id) {
            return Ok(false);
        }
        // Migration 0125's `puzzles_day_tier_live_key`: one unretired puzzle per day and tier.
        if row.day.is_some()
            && row.retired_at.is_none()
            && tables.puzzles.iter().any(|held| {
                held.day == row.day && held.daily_tier == row.daily_tier && held.retired_at.is_none()
            })
        {
            return Ok(false);
        }
        tables.puzzles.push(row.clone());
        Ok(true)
    }

    pub fn put_hall(f: &mut FakeTx<'_>, row: &PuzzleRow) -> Result<(), StoreError> {
        if insert(f, row)? {
            return Ok(());
        }
        let tables = call(f, "puzzles.putHall")?;
        if let Some(held) = tables
            .puzzles
            .iter_mut()
            .find(|held| held.puzzle.id == row.puzzle.id && held.kind == PuzzleKind::Hall)
        {
            held.puzzle = row.puzzle.clone();
            held.glicko.rating = row.glicko.rating;
            held.retired_at = None;
            held.retired_reason = None;
        }
        Ok(())
    }

    pub fn get(f: &mut FakeTx<'_>, id: &str, _lock: bool) -> Result<Option<PuzzleRow>, StoreError> {
        let tables = call(f, "puzzles.get")?;
        Ok(tables.puzzles.iter().find(|row| row.puzzle.id == id).cloned())
    }

    fn candidates<'t>(tables: &'t PuzzleTables, pick: &PickQuery) -> Vec<&'t PuzzleRow> {
        let (from, to) = pick.window();
        let attempted = |id: &str| {
            pick.profile.as_deref().is_some_and(|profile| {
                tables
                    .attempts
                    .iter()
                    .any(|attempt| attempt.profile_id == profile && attempt.puzzle_id == id)
            })
        };
        tables
            .puzzles
            .iter()
            .filter(|row| {
                row.kind == PuzzleKind::Generated
                    && row.retired_at.is_none()
                    && row.puzzle.tier == pick.tier
                    && (from..=to).contains(&row.glicko.rating)
                    && !attempted(&row.puzzle.id)
            })
            .collect()
    }

    pub fn pick_count(f: &mut FakeTx<'_>, pick: &PickQuery) -> Result<i64, StoreError> {
        let tables = call(f, "puzzles.pickCount")?;
        Ok(i64::try_from(candidates(tables, pick).len()).unwrap_or(i64::MAX))
    }

    pub fn pick(f: &mut FakeTx<'_>, pick: &PickQuery) -> Result<Option<(PuzzleRow, i64)>, StoreError> {
        let tables = call(f, "puzzles.pick")?;
        let mut found = candidates(tables, pick);
        let left = i64::try_from(found.len()).unwrap_or(i64::MAX);
        match pick.offset {
            None => found.sort_by(|a, b| {
                (a.glicko.rating - pick.target)
                    .abs()
                    .total_cmp(&(b.glicko.rating - pick.target).abs())
                    .then_with(|| a.puzzle.id.cmp(&b.puzzle.id))
            }),
            Some(_) => found.sort_by(|a, b| a.puzzle.id.cmp(&b.puzzle.id)),
        }
        let at = usize::try_from(pick.offset.unwrap_or(0)).unwrap_or(usize::MAX);
        Ok(found.get(at).map(|row| ((*row).clone(), left)))
    }

    fn row_mut<'t>(
        f: &'t mut FakeTx<'_>,
        method: &str,
        id: &str,
    ) -> Result<Option<&'t mut PuzzleRow>, StoreError> {
        Ok(call(f, method)?
            .puzzles
            .iter_mut()
            .find(|row| row.puzzle.id == id))
    }

    pub fn set_hash(f: &mut FakeTx<'_>, id: &str, final_hash: &str) -> Result<(), StoreError> {
        if let Some(solution) =
            row_mut(f, "puzzles.setHash", id)?.and_then(|row| row.puzzle.solution.as_mut())
        {
            solution.final_hash = final_hash.to_string();
        }
        Ok(())
    }

    pub fn retire(f: &mut FakeTx<'_>, id: &str, at: i64, reason: &str) -> Result<(), StoreError> {
        if let Some(row) = row_mut(f, "puzzles.retire", id)?.filter(|row| row.retired_at.is_none()) {
            row.retired_at = Some(at);
            row.retired_reason = Some(reason.to_string());
        }
        Ok(())
    }

    pub fn count_attempt(
        f: &mut FakeTx<'_>,
        id: &str,
        solved: bool,
        glicko: &Glicko,
    ) -> Result<(), StoreError> {
        if let Some(row) = row_mut(f, "puzzles.countAttempt", id)? {
            row.attempts += 1;
            row.solves += i64::from(solved);
            row.glicko = *glicko;
        }
        Ok(())
    }

    pub fn bucket_counts(
        f: &mut FakeTx<'_>,
        tier: Tier,
        low: i32,
        high: i32,
        width: i32,
    ) -> Result<Vec<i64>, StoreError> {
        let tables = call(f, "puzzles.bucketCounts")?;
        let mut counts = vec![0; bucket_count(low, high, width)];
        let pooled = tables.puzzles.iter().filter(|row| {
            row.kind == PuzzleKind::Generated && row.retired_at.is_none() && row.puzzle.tier == tier
        });
        for row in pooled {
            if let Some(at) = bucket_of(row.glicko.rating, low, high, width) {
                counts[at] += 1;
            }
        }
        Ok(counts)
    }

    pub fn profile_get(f: &mut FakeTx<'_>, profile_id: &str) -> Result<Option<PuzzleProfile>, StoreError> {
        let tables = call(f, "puzzleProfiles.get")?;
        Ok(tables
            .profiles
            .iter()
            .find(|row| row.profile_id == profile_id)
            .cloned())
    }

    pub fn profile_lock(f: &mut FakeTx<'_>, start: &PuzzleProfile) -> Result<PuzzleProfile, StoreError> {
        let known = f.tables().profiles.iter().any(|row| row.id == start.profile_id);
        let tables = call(f, "puzzleProfiles.lock")?;
        if let Some(row) = tables
            .profiles
            .iter()
            .find(|row| row.profile_id == start.profile_id)
        {
            return Ok(row.clone());
        }
        if !known {
            return Err(StoreError::from("puzzle_profiles.profile_id: no such profile"));
        }
        tables.profiles.push(start.clone());
        Ok(start.clone())
    }

    pub fn profile_put(f: &mut FakeTx<'_>, row: &PuzzleProfile) -> Result<(), StoreError> {
        let tables = call(f, "puzzleProfiles.put")?;
        if let Some(held) = tables
            .profiles
            .iter_mut()
            .find(|held| held.profile_id == row.profile_id)
        {
            *held = row.clone();
        }
        Ok(())
    }

    /// The players a board lists, in its order.
    fn board_order(
        f: &mut FakeTx<'_>,
        method: &str,
        key: BoardKey,
        hidden: &[String],
    ) -> Result<Vec<Listed>, StoreError> {
        let names: Vec<(String, String)> = f
            .tables()
            .profiles
            .iter()
            .filter(|row| row.status != ProfileStatus::Banned && !hidden.contains(&row.id))
            .map(|row| (row.id.clone(), row.username()))
            .collect();
        let tables = call(f, method)?;
        let mut listed: Vec<Listed> = names
            .into_iter()
            .filter_map(|(id, username)| {
                let row = tables.profiles.iter().find(|row| row.profile_id == id)?;
                key.lists(row).then(|| Listed {
                    value: key.value(row),
                    profile_id: id,
                    username,
                })
            })
            .collect();
        listed.sort_by(|a, b| board_cmp((a.value, &a.profile_id), (b.value, &b.profile_id)));
        Ok(listed)
    }

    fn board_cmp(a: (f64, &str), b: (f64, &str)) -> std::cmp::Ordering {
        b.0.total_cmp(&a.0).then_with(|| a.1.cmp(b.1))
    }

    pub fn board_page(
        f: &mut FakeTx<'_>,
        key: BoardKey,
        hidden: &[String],
        after: Option<&BoardCursor>,
        limit: i64,
    ) -> Result<Vec<Listed>, StoreError> {
        let mut listed = board_order(f, "puzzleBoards.page", key, hidden)?;
        if let Some(cursor) = after {
            let edge = (cursor.value, cursor.profile_id.as_str());
            listed.retain(|row| board_cmp(edge, (row.value, &row.profile_id)).is_lt());
        }
        listed.truncate(usize::try_from(limit).unwrap_or(0));
        Ok(listed)
    }

    pub fn board_standing(
        f: &mut FakeTx<'_>,
        key: BoardKey,
        hidden: &[String],
        at: &BoardCursor,
    ) -> Result<Standing, StoreError> {
        let listed = board_order(f, "puzzleBoards.standing", key, hidden)?;
        let edge = (at.value, at.profile_id.as_str());
        Ok(Standing {
            better: listed.iter().filter(|row| row.value > at.value).count() as i64,
            ahead: listed
                .iter()
                .filter(|row| board_cmp((row.value, &row.profile_id), edge).is_lt())
                .count() as i64,
        })
    }

    pub fn attempt_insert(f: &mut FakeTx<'_>, row: &AttemptRow) -> Result<(), StoreError> {
        let known = f.tables().profiles.iter().any(|held| held.id == row.profile_id);
        let tables = call(f, "puzzleAttempts.insert")?;
        if !known || !tables.puzzles.iter().any(|held| held.puzzle.id == row.puzzle_id) {
            return Err(StoreError::from("puzzle_attempts: no such profile or puzzle"));
        }
        if let Some(run) = &row.rush_run
            && !tables.rushes.iter().any(|held| held.id == *run)
        {
            return Err(StoreError::from("puzzle_attempts_rush_run_fkey: no such run"));
        }
        if row.counted && !row.solved {
            return Err(StoreError::from(
                "puzzle_attempts_counted_check: only a solve counts",
            ));
        }
        let same = |held: &&AttemptRow| held.profile_id == row.profile_id && held.puzzle_id == row.puzzle_id;
        if (row.rated && tables.attempts.iter().filter(same).any(|held| held.rated))
            || (row.counted && tables.attempts.iter().filter(same).any(|held| held.counted))
        {
            return Err(StoreError::from(
                "puzzle_attempts: one rated and one counted attempt per account and puzzle",
            ));
        }
        tables.attempts.push(row.clone());
        Ok(())
    }

    pub fn attempt_prior(
        f: &mut FakeTx<'_>,
        profile_id: &str,
        puzzle_id: &str,
        next: Option<&str>,
    ) -> Result<(Prior, bool), StoreError> {
        let tables = call(f, "puzzleAttempts.prior")?;
        let mut prior = Prior::default();
        let mut next_seen = false;
        for held in tables
            .attempts
            .iter()
            .filter(|held| held.profile_id == profile_id)
        {
            if held.puzzle_id == puzzle_id {
                prior.attempted = true;
                prior.counted |= held.counted;
                prior.solution_seen |= held.solution_seen;
            }
            next_seen |= next == Some(held.puzzle_id.as_str()) && held.solution_seen;
        }
        Ok((prior, next_seen))
    }

    pub fn attempt_mark_seen(
        f: &mut FakeTx<'_>,
        profile_id: &str,
        puzzle_id: &str,
    ) -> Result<u64, StoreError> {
        let tables = call(f, "puzzleAttempts.markSeen")?;
        let mut marked = 0;
        for held in tables
            .attempts
            .iter_mut()
            .filter(|held| held.profile_id == profile_id && held.puzzle_id == puzzle_id)
        {
            held.solution_seen = true;
            marked += 1;
        }
        Ok(marked)
    }

    pub fn of_day(f: &mut FakeTx<'_>, day: &str) -> Result<Vec<PuzzleRow>, StoreError> {
        let tables = call(f, "puzzles.ofDay")?;
        let mut rows: Vec<PuzzleRow> = tables
            .puzzles
            .iter()
            .filter(|row| row.day.as_deref() == Some(day))
            .cloned()
            .collect();
        rows.sort_by(|a, b| a.puzzle.id.cmp(&b.puzzle.id));
        Ok(rows)
    }

    pub fn hall_solves(f: &mut FakeTx<'_>, profile_id: &str) -> Result<Vec<String>, StoreError> {
        let tables = call(f, "puzzleAttempts.hallSolves")?;
        let mut solves: Vec<String> = tables
            .attempts
            .iter()
            .filter(|held| held.profile_id == profile_id && held.mode == AttemptMode::Hall && held.counted)
            .map(|held| held.puzzle_id.clone())
            .collect();
        solves.sort();
        Ok(solves)
    }

    pub fn dailies_of(
        f: &mut FakeTx<'_>,
        profile_id: &str,
        day: &str,
    ) -> Result<Vec<DailyAttempt>, StoreError> {
        let tables = call(f, "puzzleAttempts.dailiesOf")?;
        let mut found: Vec<DailyAttempt> = tables
            .attempts
            .iter()
            .filter(|held| held.profile_id == profile_id)
            .filter_map(|held| {
                let puzzle = tables
                    .puzzles
                    .iter()
                    .find(|row| row.puzzle.id == held.puzzle_id)?;
                let tier = puzzle.daily_tier.filter(|_| puzzle.day.as_deref() == Some(day))?;
                Some(DailyAttempt {
                    puzzle_id: held.puzzle_id.clone(),
                    tier,
                    solved: held.solved,
                    counted: held.counted,
                    at: held.at,
                })
            })
            .collect();
        found.sort_by(|a, b| a.at.cmp(&b.at).then_with(|| a.puzzle_id.cmp(&b.puzzle_id)));
        Ok(found)
    }

    pub fn attempts_of(f: &mut FakeTx<'_>, profile_id: &str) -> Result<Vec<AttemptRow>, StoreError> {
        let tables = call(f, "puzzleAttempts.of")?;
        Ok(tables
            .attempts
            .iter()
            .filter(|held| held.profile_id == profile_id)
            .cloned()
            .collect())
    }

    pub fn attempts_purge_logs(f: &mut FakeTx<'_>, before: i64) -> Result<u64, StoreError> {
        let tables = call(f, "puzzleAttempts.purgeLogs")?;
        let mut emptied = 0;
        for held in tables
            .attempts
            .iter_mut()
            .filter(|held| held.at < before && !held.log.is_empty())
        {
            held.log.clear();
            emptied += 1;
        }
        Ok(emptied)
    }

    fn candidates_of(tables: &PuzzleTables, profile_id: Option<&str>) -> Vec<RushCandidate> {
        let mut found: Vec<RushCandidate> = tables
            .puzzles
            .iter()
            .filter(|row| row.kind == PuzzleKind::Generated && row.retired_at.is_none())
            .filter_map(|row| {
                let mut attempted = false;
                for held in tables.attempts.iter().filter(|held| {
                    Some(held.profile_id.as_str()) == profile_id && held.puzzle_id == row.puzzle.id
                }) {
                    if held.solution_seen {
                        return None;
                    }
                    attempted = true;
                }
                Some(RushCandidate {
                    id: row.puzzle.id.clone(),
                    tier: row.puzzle.tier,
                    rating: row.glicko.rating,
                    attempted,
                })
            })
            .collect();
        found.sort_by(|a, b| a.id.cmp(&b.id));
        found
    }

    pub fn rush_candidates(f: &mut FakeTx<'_>, profile_id: &str) -> Result<Vec<RushCandidate>, StoreError> {
        let tables = call(f, "rush.candidates")?;
        Ok(candidates_of(tables, Some(profile_id)))
    }

    /// R8358000: `rush_candidates` in the bucket or buckets at the least distance from `aim`
    /// (`rush::rush_bucket`, `rush::rush_bucket_distance`, the same rule `choose` runs), `dealt` left out.
    pub fn rush_candidates_near(
        f: &mut FakeTx<'_>,
        profile_id: Option<&str>,
        aim: i32,
        dealt: &[String],
    ) -> Result<Vec<RushCandidate>, StoreError> {
        let tables = call(f, "rush.candidatesNear")?;
        let mut left: Vec<RushCandidate> = candidates_of(tables, profile_id)
            .into_iter()
            .filter(|candidate| !dealt.contains(&candidate.id))
            .collect();
        let Some(least) = left
            .iter()
            .map(|candidate| rush_bucket_distance(rush_bucket(candidate.rating), aim))
            .min_by(|a, b| a.total_cmp(b))
        else {
            return Ok(Vec::new());
        };
        left.retain(|candidate| rush_bucket_distance(rush_bucket(candidate.rating), aim) == least);
        Ok(left)
    }

    pub fn rush_insert(f: &mut FakeTx<'_>, run: &RushRun) -> Result<(), StoreError> {
        let known = f.tables().profiles.iter().any(|held| held.id == run.profile_id);
        let tables = call(f, "rush.insert")?;
        if !known {
            return Err(StoreError::from("rush_runs.profile_id: no such profile"));
        }
        // Migration 0126's `rush_runs_open_solo_key`.
        let open_solo = |held: &RushRun| held.finished_at.is_none() && held.battle.is_none();
        if open_solo(run)
            && tables
                .rushes
                .iter()
                .any(|held| held.profile_id == run.profile_id && open_solo(held))
        {
            return Err(StoreError::from(
                "rush_runs_open_solo_key: one open solo run per account",
            ));
        }
        if let Some(battle) = &run.battle {
            if !tables.battles.iter().any(|held| held.id == *battle) {
                return Err(StoreError::from("rush_runs_battle_fkey: no such battle"));
            }
            // Migration 0127's `rush_runs_open_battle_key`.
            if run.finished_at.is_none()
                && tables.rushes.iter().any(|held| {
                    held.profile_id == run.profile_id && held.finished_at.is_none() && held.battle.is_some()
                })
            {
                return Err(StoreError::from(
                    "rush_runs_open_battle_key: one open battle run per account",
                ));
            }
        }
        tables.rushes.push(run.clone());
        Ok(())
    }

    pub fn rush_get(f: &mut FakeTx<'_>, id: &str, _lock: bool) -> Result<Option<RushRun>, StoreError> {
        let tables = call(f, "rush.get")?;
        Ok(tables.rushes.iter().find(|held| held.id == id).cloned())
    }

    pub fn rush_put(f: &mut FakeTx<'_>, run: &RushRun) -> Result<(), StoreError> {
        let tables = call(f, "rush.put")?;
        if run.answered() > run.puzzles.len() {
            return Err(StoreError::from(
                "rush_runs_answered_check: more answers than puzzles",
            ));
        }
        if let Some(held) = tables.rushes.iter_mut().find(|held| held.id == run.id) {
            held.puzzles.clone_from(&run.puzzles);
            held.served_at = run.served_at;
            held.score = run.score;
            held.strikes = run.strikes;
            held.last_solve_at = run.last_solve_at;
            held.finished_at = run.finished_at;
        }
        Ok(())
    }

    pub fn rush_open(f: &mut FakeTx<'_>, profile_id: &str) -> Result<Vec<RushRun>, StoreError> {
        let tables = call(f, "rush.open")?;
        let mut open: Vec<RushRun> = tables
            .rushes
            .iter()
            .filter(|held| held.profile_id == profile_id && held.finished_at.is_none())
            .cloned()
            .collect();
        open.sort_by(|a, b| (a.started_at, &a.id).cmp(&(b.started_at, &b.id)));
        Ok(open)
    }

    pub fn rush_due(f: &mut FakeTx<'_>, before: i64) -> Result<Vec<(String, String)>, StoreError> {
        let tables = call(f, "rush.due")?;
        let mut due: Vec<&RushRun> = tables
            .rushes
            .iter()
            .filter(|held| held.finished_at.is_none() && held.deadline < before)
            .collect();
        due.sort_by(|a, b| (a.deadline, &a.id).cmp(&(b.deadline, &b.id)));
        Ok(due
            .into_iter()
            .map(|held| (held.id.clone(), held.profile_id.clone()))
            .collect())
    }

    pub fn rush_solves(f: &mut FakeTx<'_>, id: &str) -> Result<TierCounts, StoreError> {
        let tables = call(f, "rush.solves")?;
        let mut solves = TierCounts::default();
        for held in tables
            .attempts
            .iter()
            .filter(|held| held.counted && held.rush_run.as_deref() == Some(id))
        {
            let tier = tables
                .puzzles
                .iter()
                .find(|row| row.puzzle.id == held.puzzle_id)
                .map(|row| row.puzzle.tier);
            if let Some(count) = tier.and_then(|tier| solves.of(tier)) {
                *count += 1;
            }
        }
        Ok(solves)
    }

    pub fn battle_insert(f: &mut FakeTx<'_>, battle: &Battle) -> Result<(), StoreError> {
        let known = battle
            .players()
            .iter()
            .all(|id| f.tables().profiles.iter().any(|held| held.id == **id));
        let tables = call(f, "rushBattles.insert")?;
        if !known || battle.puzzles.is_empty() {
            return Err(StoreError::from("rush_battles: no such profile, or no puzzle"));
        }
        tables.battles.push(battle.clone());
        Ok(())
    }

    pub fn battle_get(f: &mut FakeTx<'_>, id: &str, _lock: bool) -> Result<Option<Battle>, StoreError> {
        let tables = call(f, "rushBattles.get")?;
        Ok(tables.battles.iter().find(|held| held.id == id).cloned())
    }

    pub fn battle_settle(f: &mut FakeTx<'_>, battle: &Battle) -> Result<bool, StoreError> {
        let tables = call(f, "rushBattles.settle")?;
        let Some(held) = tables
            .battles
            .iter_mut()
            .find(|held| held.id == battle.id && held.settled_at.is_none())
        else {
            return Ok(false);
        };
        held.settled_at = battle.settled_at;
        held.winner = battle.winner;
        held.a_move = battle.a_move;
        held.b_move = battle.b_move;
        Ok(true)
    }

    pub fn battle_runs(f: &mut FakeTx<'_>, id: &str, _lock: bool) -> Result<Vec<RushRun>, StoreError> {
        let tables = call(f, "rushBattles.runs")?;
        let mut runs: Vec<RushRun> = tables
            .rushes
            .iter()
            .filter(|held| held.battle.as_deref() == Some(id))
            .cloned()
            .collect();
        runs.sort_by(|a, b| a.profile_id.cmp(&b.profile_id));
        Ok(runs)
    }

    pub fn battles_due(f: &mut FakeTx<'_>, before: i64) -> Result<Vec<String>, StoreError> {
        let tables = call(f, "rushBattles.due")?;
        let mut due: Vec<&Battle> = tables
            .battles
            .iter()
            .filter(|held| held.settled_at.is_none() && held.deadline < before)
            .collect();
        due.sort_by(|a, b| (a.deadline, &a.id).cmp(&(b.deadline, &b.id)));
        Ok(due.into_iter().map(|held| held.id.clone()).collect())
    }

    pub fn challenge_insert(f: &mut FakeTx<'_>, row: &BattleChallenge) -> Result<bool, StoreError> {
        let known = [&row.from_profile, &row.to_profile]
            .iter()
            .all(|id| f.tables().profiles.iter().any(|held| held.id == **id));
        let tables = call(f, "rushBattleChallenges.insert")?;
        if !known || row.from_profile == row.to_profile {
            return Err(StoreError::from(
                "rush_battle_challenges: no such profile, or one's own",
            ));
        }
        let same = |held: &BattleChallenge| {
            held.from_profile == row.from_profile && held.to_profile == row.to_profile
        };
        tables
            .challenges
            .retain(|held| !same(held) || held.expires_at > row.created_at);
        if tables.challenges.iter().any(same) {
            return Ok(false);
        }
        tables.challenges.push(row.clone());
        Ok(true)
    }

    pub fn challenge_get(f: &mut FakeTx<'_>, id: &str) -> Result<Option<BattleChallenge>, StoreError> {
        let tables = call(f, "rushBattleChallenges.get")?;
        Ok(tables.challenges.iter().find(|held| held.id == id).cloned())
    }

    /// Deletes the challenges `gone` picks; answers how many.
    fn drop_challenges(tables: &mut PuzzleTables, gone: impl Fn(&BattleChallenge) -> bool) -> u64 {
        let before = tables.challenges.len();
        tables.challenges.retain(|held| !gone(held));
        (before - tables.challenges.len()) as u64
    }

    pub fn challenge_close(f: &mut FakeTx<'_>, id: &str) -> Result<bool, StoreError> {
        let tables = call(f, "rushBattleChallenges.close")?;
        Ok(drop_challenges(tables, |held| held.id == id) == 1)
    }

    pub fn challenges_of(
        f: &mut FakeTx<'_>,
        profile_id: &str,
        now: i64,
    ) -> Result<Vec<BattleChallenge>, StoreError> {
        let tables = call(f, "rushBattleChallenges.of")?;
        let mut open: Vec<BattleChallenge> = tables
            .challenges
            .iter()
            .filter(|held| held.from_profile == profile_id || held.to_profile == profile_id)
            .filter(|held| held.expires_at > now)
            .cloned()
            .collect();
        open.sort_by(|a, b| (a.created_at, &a.id).cmp(&(b.created_at, &b.id)));
        Ok(open)
    }

    pub fn challenges_close_between(f: &mut FakeTx<'_>, x: &str, y: &str) -> Result<u64, StoreError> {
        let tables = call(f, "rushBattleChallenges.closeBetween")?;
        Ok(drop_challenges(tables, |held| {
            (held.from_profile == x && held.to_profile == y)
                || (held.from_profile == y && held.to_profile == x)
        }))
    }

    pub fn challenges_purge(f: &mut FakeTx<'_>, now: i64) -> Result<Vec<BattleChallenge>, StoreError> {
        let tables = call(f, "rushBattleChallenges.purge")?;
        let mut purged = Vec::new();
        tables.challenges.retain(|held| {
            if held.expires_at <= now {
                purged.push(held.clone());
                false
            } else {
                true
            }
        });
        Ok(purged)
    }
}
