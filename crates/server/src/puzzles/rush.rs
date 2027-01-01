//! SPEC §17.11 (#8358): the solo Puzzle Rush: the aims and the pick (R8358000), a run's clock, strikes and
//! routes (R8358001), and its settling and sweep (R8358002). Rows are locked player, run, puzzle, in that
//! order, as `/api/puzzles/attempts` locks player then puzzle. A battle's run (R8359001, `battles`) is one of
//! these, dealt from its battle's list.
//!
//! ```text
//!   POST /api/puzzles/rush            <- { rush: easy|medium|hard|mixed }  -> the run      (active)
//!   GET  /api/puzzles/rush/:id                                             -> the run      (active)
//!   POST /api/puzzles/rush/:id/submit <- { k, log }     -> the run, { verdict, tooFast }   (active)
//!   the run: { id, rush, k, score, strikes, now, startedAt, deadline, finishedAt, puzzle }
//! ```

use std::sync::Arc;
use std::time::Duration;

use jackioh_engine::rng::Rng;
use jackioh_engine::wire::Action;
use jackioh_run::config::PUZZLE_LOG_MAX_ACTIONS;
use jackioh_run::puzzle::{Puzzle, Tier, Verdict, band, puzzle_rush_seed};
use serde::{Deserialize, Serialize};

use super::{
    AttemptMode, AttemptRow, PuzzleProfile, PuzzleRow, battles, check_stored, ensure_log_fits, ensure_open,
    retired, uuid_param, verify,
};
use crate::api::http::{
    ApiError, ApiErrorCode, ApiResult, RateLimiter, Req, account_key, bad_request, caller_of, log_warn,
    ok_of, rate_limited,
};
use crate::app::{App, now_ms};
use crate::config::{
    PUZZLE_MIN_MS_PER_ACTION, PUZZLE_POOL_BUCKET_WIDTH, PUZZLE_SERVE_TRIES, RUSH_GRACE_MS, RUSH_RAMP_STEP,
    RUSH_STRIKES, RUSH_SWEEP_AFTER_MS, RUSH_SWEEP_MS,
};
use crate::db::store::{StoreResult, Tx};
use crate::loops::FailingStreak;
use crate::social::live::push_social_after;

/// Migration 0126's `rush_runs.rush`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RushKind {
    Easy,
    Medium,
    Hard,
    Mixed,
}

impl RushKind {
    pub const ALL: [RushKind; 4] = [RushKind::Easy, RushKind::Medium, RushKind::Hard, RushKind::Mixed];

    pub fn name(self) -> &'static str {
        match self {
            RushKind::Easy => "easy",
            RushKind::Medium => "medium",
            RushKind::Hard => "hard",
            RushKind::Mixed => "mixed",
        }
    }

    pub fn parse(text: &str) -> Option<RushKind> {
        RushKind::ALL.into_iter().find(|kind| kind.name() == text)
    }

    /// R8358000: the rating puzzle `k` (from 0) aims at. Mixed starts where Easy does, and no Rush stops at
    /// its band's top.
    pub fn aim(self, k: usize) -> i32 {
        let floor = match self {
            RushKind::Easy | RushKind::Mixed => band(Tier::Easy).0,
            RushKind::Medium => band(Tier::Medium).0,
            RushKind::Hard => band(Tier::Hard).0,
        };
        let climbed = i32::try_from(k)
            .unwrap_or(i32::MAX)
            .saturating_mul(RUSH_RAMP_STEP);
        floor.saturating_add(climbed)
    }
}

/// One row of `public.rush_runs`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RushRun {
    pub id: String,
    pub profile_id: String,
    pub rush: RushKind,
    /// R8359001: the battle it plays; none for a solo Rush.
    pub battle: Option<String>,
    pub seed: String,
    pub started_at: i64,
    pub deadline: i64,
    /// The puzzles dealt, in order: the answered ones, then the one waiting for an answer, if dealt.
    pub puzzles: Vec<String>,
    /// When the last of them was dealt.
    pub served_at: i64,
    pub score: i64,
    pub strikes: i64,
    /// R8359001: when the last answer that scored arrived.
    pub last_solve_at: Option<i64>,
    pub finished_at: Option<i64>,
}

impl RushRun {
    /// How many puzzles are answered, so also the `k` that is next.
    pub fn answered(&self) -> usize {
        usize::try_from(self.score + self.strikes).unwrap_or(0)
    }

    /// The puzzle dealt and not answered yet.
    pub fn waiting(&self) -> Option<&str> {
        self.puzzles.get(self.answered()).map(String::as_str)
    }

    /// R8358001: whether `at` is past the deadline and its grace.
    pub fn lapsed(&self, at: i64) -> bool {
        at > self.deadline + RUSH_GRACE_MS
    }

    /// Whether a puzzle may be added at `at`: not once the run is over or past its deadline (R8359001).
    fn takes_a_puzzle(&self, at: i64) -> bool {
        self.finished_at.is_none() && self.waiting().is_none() && at >= self.started_at && at <= self.deadline
    }
}

/// A puzzle a Rush may be dealt.
#[derive(Clone, Debug, PartialEq)]
pub struct RushCandidate {
    pub id: String,
    pub tier: Tier,
    pub rating: f64,
    /// Whether the player has an attempt on it.
    pub attempted: bool,
}

/// R8358000: the rating bucket `rating` falls in, `PUZZLE_POOL_BUCKET_WIDTH` wide from Easy's floor.
/// `store`'s narrowed read computes the same buckets in SQL; keep the two together.
pub(super) fn rush_bucket(rating: f64) -> f64 {
    let width = f64::from(PUZZLE_POOL_BUCKET_WIDTH);
    let base = f64::from(band(Tier::Easy).0);
    ((rating - base) / width).floor()
}

/// R8358000: how near `bucket` is to `aim`: the greatest of `low - aim`, `aim - (low + width)` and 0,
/// where `low` is the bucket's lowest rating. An aim on a bucket's lowest rating is as near the bucket
/// below, which does not hold it. `store`'s narrowed read computes the same distances in SQL.
pub(super) fn rush_bucket_distance(bucket: f64, aim: i32) -> f64 {
    let width = f64::from(PUZZLE_POOL_BUCKET_WIDTH);
    let base = f64::from(band(Tier::Easy).0);
    let aim = f64::from(aim);
    let low = base + bucket * width;
    (low - aim).max(aim - (low + width)).max(0.0)
}

/// R8358000: of `candidates` (by id) not `dealt` yet, one from the rating bucket nearest `aim` (the one holding
/// it, else the lower of two as near), an unattempted one while that bucket holds any, drawn by `seed`.
pub fn choose<'c>(
    candidates: &'c [RushCandidate],
    dealt: &[String],
    aim: i32,
    seed: &str,
) -> Option<&'c RushCandidate> {
    let bucket = |candidate: &RushCandidate| rush_bucket(candidate.rating);
    // An aim on a bucket's lowest rating is as near the bucket below, which does not hold it.
    let home = rush_bucket(f64::from(aim));
    let away = |bucket: f64| rush_bucket_distance(bucket, aim);
    let left: Vec<&RushCandidate> = candidates
        .iter()
        .filter(|candidate| !dealt.contains(&candidate.id))
        .collect();
    let nearest = left.iter().map(|candidate| bucket(candidate)).min_by(|a, b| {
        away(*a)
            .total_cmp(&away(*b))
            .then((*a != home).cmp(&(*b != home)))
            .then(a.total_cmp(b))
    })?;
    let (seen, fresh): (Vec<&RushCandidate>, Vec<&RushCandidate>) = left
        .into_iter()
        .filter(|candidate| bucket(candidate) == nearest)
        .partition(|candidate| candidate.attempted);
    let from = if fresh.is_empty() { seen } else { fresh };
    Rng::new(seed, 0).pick(&from).copied()
}

/// What every Rush route answers.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RushAnswer {
    id: String,
    rush: &'static str,
    k: usize,
    score: i64,
    strikes: i64,
    /// R8361000: the server's clock, which `startedAt` and `deadline` are on.
    now: i64,
    started_at: i64,
    deadline: i64,
    finished_at: Option<i64>,
    /// Puzzle `k`, without its solution; none once the run is over, or while none can be dealt.
    puzzle: Option<Puzzle>,
    #[serde(skip_serializing_if = "Option::is_none")]
    verdict: Option<Verdict>,
    #[serde(skip_serializing_if = "Option::is_none")]
    too_fast: Option<bool>,
}

impl RushAnswer {
    fn of(run: &RushRun, puzzle: Option<&PuzzleRow>) -> RushAnswer {
        RushAnswer {
            id: run.id.clone(),
            rush: run.rush.name(),
            k: run.answered(),
            score: run.score,
            strikes: run.strikes,
            now: now_ms(),
            started_at: run.started_at,
            deadline: run.deadline,
            finished_at: run.finished_at,
            puzzle: puzzle.map(PuzzleRow::shown),
            verdict: None,
            too_fast: None,
        }
    }
}

fn no_run() -> ApiError {
    ApiError::new(ApiErrorCode::NotFound, "no such Puzzle Rush")
}

fn over() -> ApiError {
    ApiError::new(ApiErrorCode::Conflict, "that Puzzle Rush is over")
}

fn not_waiting() -> ApiError {
    ApiError::new(
        ApiErrorCode::Conflict,
        "that Puzzle Rush is not waiting on that puzzle; read it again",
    )
}

pub(super) fn allowed(limiter: &RateLimiter, profile: &str, refusal: &str) -> Result<(), ApiError> {
    let key = account_key(profile);
    let now = now_ms();
    if limiter.allow(&key, now) {
        return Ok(());
    }
    Err(rate_limited(refusal, limiter.retry_after_ms(&key, now)))
}

/// R8358000: puzzle `k` of a run, through the serve check, a retired pick passed over up to
/// `PUZZLE_SERVE_TRIES` times; None when there is none to serve. No `profile` is a guest's run (R10637004).
pub(super) async fn pick(
    app: &Arc<App>,
    profile: Option<&str>,
    rush: RushKind,
    seed: &str,
    dealt: &[String],
) -> Result<Option<PuzzleRow>, ApiError> {
    let k = dealt.len();
    let aim = rush.aim(k);
    let draw = puzzle_rush_seed(seed, u32::try_from(k).unwrap_or(u32::MAX));
    for _ in 0..PUZZLE_SERVE_TRIES {
        let mut tx = app.db.begin(None).await?;
        let candidates = tx.rush_candidates_near(profile, aim, dealt).await?;
        let row = match choose(&candidates, dealt, aim, &draw) {
            Some(chosen) => tx.puzzles_get(&chosen.id).await?,
            None => None,
        };
        tx.commit().await?;
        let Some(row) = row else {
            return Ok(None);
        };
        if let Some(row) = check_stored(app, row).await? {
            return Ok(Some(row));
        }
    }
    Ok(None)
}

async fn read_puzzle(app: &App, id: &str) -> StoreResult<Option<PuzzleRow>> {
    let mut tx = app.db.begin(None).await?;
    let row = tx.puzzles_get(id).await?;
    tx.commit().await?;
    Ok(row)
}

/// R8358000, R8359001: the battle's next puzzle or a pick, serve-checked.
async fn next_of(app: &Arc<App>, run: &RushRun) -> Result<Option<PuzzleRow>, ApiError> {
    match &run.battle {
        Some(battle) => battles::next_puzzle(app, battle, run.puzzles.last()).await,
        None => pick(app, Some(&run.profile_id), run.rush, &run.seed, &run.puzzles).await,
    }
}

/// R8358000: whether `run`'s player has seen `puzzle`'s solution since it was picked, asked under the lock
/// the solution is shown under. A battle's list is fixed, and no solution is shown while it lasts (R8359001).
async fn seen_since(tx: &mut Tx<'_>, run: &RushRun, puzzle: &str) -> StoreResult<bool> {
    Ok(run.battle.is_none()
        && tx
            .puzzle_attempts_prior(&run.profile_id, puzzle)
            .await?
            .solution_seen)
}

/// R8358000: the puzzle `run` waits on, dealt and recorded first when there is none. Safe to ask twice: a
/// puzzle joins the list only while the list is as `run` had it. `record` deals an answer's next puzzle
/// itself when one is ready.
async fn deal(app: &Arc<App>, mut run: RushRun) -> Result<(RushRun, Option<PuzzleRow>), ApiError> {
    if run.finished_at.is_some() {
        return Ok((run, None));
    }
    if let Some(id) = run.waiting().map(str::to_string) {
        let held = read_puzzle(app, &id).await?;
        if held.as_ref().is_some_and(|row| row.retired_at.is_none()) {
            return Ok((run, held));
        }
        run = drop_held(app, &run, &id).await?;
    }
    if !run.takes_a_puzzle(now_ms()) {
        return Ok((run, None));
    }
    let Some(row) = next_of(app, &run).await? else {
        return Ok((run, None));
    };
    let mut tx = app.db.begin(None).await?;
    tx.puzzle_profiles_lock(&PuzzleProfile::start(&run.profile_id, now_ms()))
        .await?;
    let mut held = tx.rush_get(&run.id, true).await?.ok_or_else(no_run)?;
    if held.finished_at.is_none()
        && held.puzzles == run.puzzles
        && !seen_since(&mut tx, &held, &row.puzzle.id).await?
    {
        held.puzzles.push(row.puzzle.id.clone());
        held.served_at = now_ms();
        tx.rush_put(&held).await?;
        tx.commit().await?;
        return Ok((held, Some(row)));
    }
    tx.commit().await?;
    // Another request dealt it, or ended the run, meanwhile; or its solution was read, and the next read picks.
    let puzzle = match held.waiting().filter(|_| held.finished_at.is_none()) {
        Some(id) => read_puzzle(app, id).await?,
        None => None,
    };
    Ok((held, puzzle))
}

/// R8358000: takes the waiting puzzle `id`, retired since it was dealt, back off the list: no strike, and the
/// next deal replaces it.
async fn drop_held(app: &App, run: &RushRun, id: &str) -> Result<RushRun, ApiError> {
    let mut tx = app.db.begin(None).await?;
    let mut held = tx.rush_get(&run.id, true).await?.ok_or_else(no_run)?;
    if held.finished_at.is_none() && held.waiting() == Some(id) {
        held.puzzles.pop();
        tx.rush_put(&held).await?;
    }
    tx.commit().await?;
    Ok(held)
}

/// R8358002: ends `run` at `at`, never later than its deadline: its score, its Rush's best and its counted
/// solves. Both rows are locked by the caller; a run already over is left as it is.
pub(super) async fn end(
    tx: &mut Tx<'_>,
    player: &mut PuzzleProfile,
    run: &mut RushRun,
    at: i64,
) -> StoreResult<()> {
    if run.finished_at.is_some() {
        return Ok(());
    }
    run.finished_at = Some(at.min(run.deadline));
    let solves = tx.rush_solves(&run.id).await?;
    player.solved.easy += solves.easy;
    player.solved.medium += solves.medium;
    player.solved.hard += solves.hard;
    let best = match run.rush {
        RushKind::Easy => &mut player.rush_best.easy,
        RushKind::Medium => &mut player.rush_best.medium,
        RushKind::Hard => &mut player.rush_best.hard,
        RushKind::Mixed => &mut player.rush_best.mixed,
    };
    *best = run.score.max(*best);
    player.updated_at = now_ms();
    tx.puzzle_profiles_put(player).await?;
    tx.rush_put(run).await
}

/// `end` for a run whose time is up, in a transaction of its own; None when it is gone.
async fn end_lapsed(app: &App, profile: &str, id: &str) -> StoreResult<Option<RushRun>> {
    let mut tx = app.db.begin(None).await?;
    let mut player = tx
        .puzzle_profiles_lock(&PuzzleProfile::start(profile, now_ms()))
        .await?;
    let Some(mut run) = tx.rush_get(id, true).await? else {
        return Ok(None);
    };
    let deadline = run.deadline;
    end(&mut tx, &mut player, &mut run, deadline).await?;
    tx.commit().await?;
    Ok(Some(run))
}

#[derive(Deserialize)]
struct StartRequest {
    rush: String,
}

/// `POST /api/puzzles/rush` (`active`), R8358001: the clock starts once the first puzzle is ready; an open
/// solo run of the player's ends first.
pub async fn post_start(app: &Arc<App>, req: Req) -> ApiResult {
    ensure_open(app)?;
    let profile = caller_of(&req)?.profile.id.clone();
    let rush = serde_json::from_value::<StartRequest>(req.body.clone())
        .ok()
        .and_then(|request| RushKind::parse(&request.rush))
        .ok_or_else(|| bad_request("\"rush\" must be \"easy\", \"medium\", \"hard\" or \"mixed\""))?;
    allowed(
        &app.puzzles.rush_starts,
        &profile,
        "too many Puzzle Rushes; try again later",
    )?;
    let seed = uuid::Uuid::new_v4().to_string();
    let first = pick(app, Some(&profile), rush, &seed, &[])
        .await?
        .ok_or_else(|| {
            ApiError::new(
                ApiErrorCode::Unavailable,
                "no puzzle is ready for a Puzzle Rush; try again soon",
            )
        })?;
    let mut tx = app.db.begin(None).await?;
    let mut player = tx
        .puzzle_profiles_lock(&PuzzleProfile::start(&profile, now_ms()))
        .await?;
    // Read under the player's lock, so two starts at once each see the other's run.
    let now = now_ms();
    for open in tx.rush_open(&profile).await? {
        if open.battle.is_none()
            && let Some(mut open) = tx.rush_get(&open.id, true).await?
        {
            end(&mut tx, &mut player, &mut open, now).await?;
        }
    }
    let run = RushRun {
        id: uuid::Uuid::new_v4().to_string(),
        profile_id: profile,
        rush,
        battle: None,
        seed,
        started_at: now,
        deadline: now + app.puzzles.rush_ms(),
        puzzles: vec![first.puzzle.id.clone()],
        served_at: now,
        score: 0,
        strikes: 0,
        last_solve_at: None,
        finished_at: None,
    };
    tx.rush_insert(&run).await?;
    tx.commit().await?;
    ok_of(&RushAnswer::of(&run, Some(&first)))
}

/// The caller's run named by the path (another's is no run) and, `with_puzzle`, the puzzle it waits on.
async fn own_run(
    app: &App,
    req: &Req,
    profile: &str,
    with_puzzle: bool,
) -> Result<(RushRun, Option<PuzzleRow>), ApiError> {
    let id = uuid_param(req).ok_or_else(no_run)?;
    let mut tx = app.db.begin(None).await?;
    let run = tx
        .rush_get(&id, false)
        .await?
        .filter(|run| run.profile_id == profile);
    let puzzle = match run.as_ref().and_then(RushRun::waiting) {
        Some(waiting) if with_puzzle => tx.puzzles_get(waiting).await?,
        _ => None,
    };
    tx.commit().await?;
    Ok((run.ok_or_else(no_run)?, puzzle))
}

/// `GET /api/puzzles/rush/:id` (`active`), R8358001: the run as it stands, for a reload.
pub async fn get_run(app: &Arc<App>, req: Req) -> ApiResult {
    ensure_open(app)?;
    let profile = caller_of(&req)?.profile.id.clone();
    let (mut run, _) = own_run(app, &req, &profile, false).await?;
    // R8359001: a battle waits for an answer that is with the judge, so its run does too.
    let judged = run.battle.is_some() && app.puzzles.is_judging(&run.id);
    if run.finished_at.is_none() && run.lapsed(now_ms()) && !judged {
        run = end_lapsed(app, &profile, &run.id).await?.ok_or_else(no_run)?;
    }
    let (run, puzzle) = deal(app, run).await?;
    ok_of(&RushAnswer::of(&run, puzzle.as_ref()))
}

#[derive(Deserialize)]
struct SubmitRequest {
    k: usize,
    log: Vec<Action>,
}

/// `POST /api/puzzles/rush/:id/submit` (`active`), R8358001: judged off the runtime as an attempt is, then
/// scored under the locks, and the next puzzle dealt.
pub async fn post_submit(app: &Arc<App>, req: Req) -> ApiResult {
    // In time by when it arrived, not by when the judge got to it.
    let arrived = now_ms();
    ensure_open(app)?;
    let profile = caller_of(&req)?.profile.id.clone();
    // R8359001: held until this returns, so an opponent's read does not settle the battle over this answer.
    let judging = uuid_param(&req).map(|run| app.puzzles.judging(run));
    allowed(
        &app.puzzles.rush_submits,
        &profile,
        "too many Puzzle Rush answers; try again later",
    )?;
    let request: SubmitRequest = serde_json::from_value(req.body.clone())
        .map_err(|error| bad_request(format!("that is not a Puzzle Rush answer: {error}")))?;
    ensure_log_fits(&request.log, PUZZLE_LOG_MAX_ACTIONS)?;
    let (run, held) = own_run(app, &req, &profile, true).await?;
    if run.finished_at.is_some() {
        return Err(over());
    }
    if run.lapsed(arrived) {
        end_lapsed(app, &profile, &run.id).await?;
        return Err(over());
    }
    let Some(puzzle_id) = run.waiting().filter(|_| request.k == run.answered()) else {
        return Err(not_waiting());
    };
    let row = held.ok_or_else(not_waiting)?;
    // Picked beside the judge: the clock runs and the verdict does not change the pick.
    let ahead = async {
        if now_ms() > run.deadline {
            return None;
        }
        // A failed pick fails no answer: `deal` picks again.
        next_of(app, &run).await.unwrap_or_else(|error| {
            log_warn(
                "puzzles.rush_pick_failed",
                serde_json::json!({ "run": run.id, "message": error.to_string() }),
            );
            None
        })
    };
    let (verdict, next) = tokio::join!(verify(app, &row, request.log.clone()), ahead);
    let Some(verdict) = verdict? else {
        let mut tx = app.db.begin(None).await?;
        tx.puzzles_retire(puzzle_id, now_ms(), "earlier_patch").await?;
        tx.commit().await?;
        drop_held(app, &run, puzzle_id).await?;
        return Err(retired());
    };
    let elapsed = (arrived - run.served_at).max(0);
    let actions = i64::try_from(request.log.len()).unwrap_or(i64::MAX);
    let too_fast = elapsed < actions.saturating_mul(PUZZLE_MIN_MS_PER_ACTION);
    let attempt = AttemptRow {
        id: uuid::Uuid::new_v4().to_string(),
        profile_id: profile,
        puzzle_id: puzzle_id.to_string(),
        mode: AttemptMode::Rush,
        rated: false,
        solved: verdict.solved,
        counted: false,
        solution_seen: false,
        log: request.log,
        client_ms: elapsed,
        at: arrived,
        rush_run: Some(run.id.clone()),
    };
    let (run, dealt) = record(app, &run, attempt, too_fast, next).await?;
    drop(judging);
    if let Some(battle) = run.battle.as_deref().filter(|_| run.finished_at.is_some()) {
        // R8359002: this player alone is told their part is over, and the answer does not wait.
        push_social_after(app, vec![run.profile_id.clone()], 0);
        battles::settle_after_run(app, battle).await;
    }
    let (run, puzzle) = match dealt {
        Some(row) => (run, Some(row)),
        None => deal(app, run).await?,
    };
    ok_of(&RushAnswer {
        verdict: Some(verdict),
        too_fast: Some(too_fast),
        ..RushAnswer::of(&run, puzzle.as_ref())
    })
}

/// R8358001, R8358002: stores one answer and scores it: a solve adds one, anything else (a solve too fast
/// among them) is a strike, and the last strike ends the run. `seen` is the run as it was judged against: one
/// that moved on since takes no answer. `next` comes back when it was dealt in the same write.
async fn record(
    app: &App,
    seen: &RushRun,
    mut attempt: AttemptRow,
    too_fast: bool,
    next: Option<PuzzleRow>,
) -> Result<(RushRun, Option<PuzzleRow>), ApiError> {
    let mut tx = app.db.begin(None).await?;
    let mut player = tx
        .puzzle_profiles_lock(&PuzzleProfile::start(&attempt.profile_id, attempt.at))
        .await?;
    let mut run = tx.rush_get(&seen.id, true).await?.ok_or_else(no_run)?;
    if run.finished_at.is_some() {
        return Err(over());
    }
    if run.puzzles != seen.puzzles || run.answered() != seen.answered() {
        return Err(not_waiting());
    }
    let puzzle = tx
        .puzzles_lock(&attempt.puzzle_id)
        .await?
        .ok_or_else(not_waiting)?;
    if puzzle.retired_at.is_some() {
        run.puzzles.pop();
        tx.rush_put(&run).await?;
        tx.commit().await?;
        return Err(retired());
    }
    // R8358000: `next`'s solution may have been read since it was picked; a battle's list is fixed (`seen_since`).
    let asked = next
        .as_ref()
        .filter(|_| run.battle.is_none())
        .map(|row| row.puzzle.id.as_str());
    let (prior, next_seen) = tx
        .puzzle_attempts_prior_and_next(&attempt.profile_id, &attempt.puzzle_id, asked)
        .await?;
    let scored = attempt.solved && !too_fast;
    attempt.solution_seen = prior.solution_seen;
    attempt.counted = scored && !prior.counted && !prior.solution_seen;
    // R8358002: unrated, so the puzzle's rating is written back as it stands.
    tx.puzzles_count_attempt(&attempt.puzzle_id, attempt.solved, &puzzle.glicko)
        .await?;
    tx.puzzle_attempts_insert(&attempt).await?;
    if scored {
        run.score += 1;
        run.last_solve_at = Some(attempt.at);
    } else {
        run.strikes += 1;
    }
    let mut dealt = None;
    if run.strikes >= RUSH_STRIKES {
        end(&mut tx, &mut player, &mut run, attempt.at).await?;
    } else {
        // Timed now: the next answer's floor runs from here (R8358001).
        let now = now_ms();
        dealt = next.filter(|_| !next_seen && run.takes_a_puzzle(now));
        if let Some(row) = &dealt {
            run.puzzles.push(row.puzzle.id.clone());
            run.served_at = now;
        }
        tx.rush_put(&run).await?;
    }
    tx.commit().await?;
    Ok((run, dealt))
}

/// The supervised loop (`puzzles.rush`), R8358002.
pub async fn run_sweeper(app: Arc<App>) {
    let mut sweeps = FailingStreak::new("puzzles.rush");
    loop {
        if app.puzzles.is_open()
            && let Err(error) = sweeps.track(sweep(&app).await)
        {
            log_warn(
                "puzzles.rush_sweep_failed",
                serde_json::json!({ "message": error.to_string() }),
            );
        }
        tokio::time::sleep(Duration::from_millis(RUSH_SWEEP_MS)).await;
    }
}

/// R8358002: ends every open run `RUSH_SWEEP_AFTER_MS` past its grace, so an answer sent in time and still
/// with the judge is not cut off; answers how many. Then R8359001's battles as long past it.
pub async fn sweep(app: &App) -> StoreResult<usize> {
    let mut tx = app.db.begin(None).await?;
    let due = tx
        .rush_due(now_ms() - RUSH_GRACE_MS - RUSH_SWEEP_AFTER_MS)
        .await?;
    tx.commit().await?;
    for (id, profile) in &due {
        end_lapsed(app, profile, id).await?;
    }
    battles::sweep(app).await?;
    Ok(due.len())
}
