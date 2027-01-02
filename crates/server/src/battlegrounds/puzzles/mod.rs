//! SPEC §18.15 (#9973): the server's half of Battlegrounds puzzles, by the ways of §17.8 to §17.10 and apart from the
//! card game's: the pool (`pool`), the Daily (`daily`), the tables (`store`) and the routes. Each route is 404 unless
//! both `PUZZLES_OPEN` and the mode are open, and refuses a bot token (R9973003).
//!
//! ```text
//!   GET  /api/battlegrounds/puzzles/next?tier=easy|medium|hard  -> { puzzle, rating }           (active or guest)
//!        a puzzle is { id, tier, rating, puzzle: BgPuzzle }
//!   GET  /api/battlegrounds/puzzles/daily[?day=YYYY-MM-DD]
//!        -> { day, puzzles: [{ tier, puzzle, state }] }                                         (active or guest)
//!   POST /api/battlegrounds/puzzles/attempts <- { puzzleId, version, log, clientMs }
//!        -> { verdict, rated, counted, tooFast, rating, puzzleRating, solved }                  (active or guest)
//!        an account may send `Idempotency-Key`
//!   GET  /api/battlegrounds/puzzles/me                -> { rating, rated, solved, dailies, streak, hallSolved }     (active)
//!   GET  /api/battlegrounds/puzzles/:id/solution      -> { puzzleId, log, told, why }                   (active)
//!   and the Hall of Fame's three (`hall`)
//! ```

pub mod daily;
pub mod e2e;
pub mod hall;
pub mod pool;
pub mod store;

use std::sync::{Arc, LazyLock, Mutex};

use jackioh_run::battlegrounds::{
    BgAction, BgContent, BgGenerated, BgPuzzle, BgPuzzleLesson, BgPuzzleRefused, BgPuzzleVerdict,
    BgPuzzleVersion, bg_puzzle_judge, bg_puzzle_told, bg_puzzle_version,
};
use jackioh_run::config::BG_ACTIONS_MAX;
use jackioh_run::puzzle::{Tier, band};
use jackioh_shared::ranked::glicko2::{Glicko, START_GLICKO, rate_game_scored};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};

use super::content;
use crate::actor::engine;
use crate::api::http::{
    ApiError, ApiErrorCode, ApiResult, Req, bad_request, caller_of, lock, log_info, log_warn, ok_of,
};
use crate::app::{App, now_ms};
use crate::config::{
    PUZZLE_MIN_MS_PER_ACTION, PUZZLE_PICK_SPREAD, PUZZLE_PLAYER_START_RATING, PUZZLE_POOL_ACCOUNT_LOW_WATER,
    PUZZLE_SERVE_TRIES, PUZZLE_START_DEVIATION,
};
use crate::db::store::StoreResult;
use crate::economy::idempotency::{RequestKey, Spent, keep, replayed};
use crate::puzzles::daily::{Slots, extend_streak, in_time, standing_streak};
use crate::puzzles::pool::Wanted;
use crate::puzzles::{
    PickQuery, RatingMove, TierCounts, attempt_allowed, ensure_log_fits, guest_allowed, random_below,
    read_tier, retired, unavailable, uuid_param, whole,
};

/// `bg_puzzle_generate`'s shape as a closure, so a test can stand a cheap one in.
pub type BgPuzzleGenerator =
    Arc<dyn Fn(&str, Tier, &BgContent) -> Result<BgGenerated, BgPuzzleRefused> + Send + Sync>;

/// What is Battlegrounds puzzles' own in memory. The limits, the judge's permits and the serves remembered are
/// `PuzzleState`'s, shared with the card game's (R9973003).
pub struct BgPuzzleState {
    /// The pool's and the Daily's.
    generator: Mutex<BgPuzzleGenerator>,
    wanted: Wanted,
    slots: Slots,
}

impl BgPuzzleState {
    pub fn new(generator: BgPuzzleGenerator) -> BgPuzzleState {
        BgPuzzleState {
            generator: Mutex::new(generator),
            wanted: Wanted::default(),
            slots: Slots::default(),
        }
    }

    pub fn set_generator(&self, generator: BgPuzzleGenerator) {
        *lock(&self.generator) = generator;
    }
}

/// One row of `public.battlegrounds_puzzles`: all of it but `puzzle` stays on the server until it is solved or given
/// up.
#[derive(Clone, Debug, PartialEq)]
pub struct BgPuzzleRow {
    pub id: String,
    pub seed: String,
    pub tier: Tier,
    pub puzzle: BgPuzzle,
    pub solution: Vec<BgAction>,
    pub lessons: Vec<BgPuzzleLesson>,
    pub why: String,
    pub glicko: Glicko,
    pub attempts: i64,
    pub solves: i64,
    pub created_at: i64,
    pub retired_at: Option<i64>,
    /// `YYYY-MM-DD`, a Daily's alone.
    pub day: Option<String>,
}

impl BgPuzzleRow {
    /// A new puzzle, under an id that tells nothing of its seed.
    pub fn generated(made: BgGenerated, seed: &str, at: i64) -> BgPuzzleRow {
        BgPuzzleRow {
            id: uuid::Uuid::new_v4().to_string(),
            seed: seed.to_string(),
            tier: made.tier,
            puzzle: made.puzzle,
            solution: made.solution,
            lessons: made.lessons,
            why: made.why,
            glicko: Glicko {
                rating: f64::from(made.rating),
                deviation: PUZZLE_START_DEVIATION,
                volatility: START_GLICKO.volatility,
            },
            attempts: 0,
            solves: 0,
            created_at: at,
            retired_at: None,
            day: None,
        }
    }

    fn shown(&self) -> BgPuzzleShown {
        BgPuzzleShown {
            id: self.id.clone(),
            tier: self.tier,
            rating: whole(self.glicko.rating),
            puzzle: self.puzzle.clone(),
        }
    }
}

/// R9973002: what a client is sent of a puzzle, written field by field so that nothing beside it goes along.
#[derive(Serialize)]
pub struct BgPuzzleShown {
    id: String,
    tier: Tier,
    rating: i32,
    puzzle: BgPuzzle,
}

/// One row of `public.battlegrounds_puzzle_profiles`.
#[derive(Clone, Debug, PartialEq)]
pub struct BgPuzzleProfile {
    pub profile_id: String,
    pub glicko: Glicko,
    pub rated: i64,
    pub solved: TierCounts,
    pub dailies: TierCounts,
    pub streak: i64,
    pub streak_day: Option<String>,
    pub updated_at: i64,
}

impl BgPuzzleProfile {
    pub fn start(profile_id: &str, at: i64) -> BgPuzzleProfile {
        BgPuzzleProfile {
            profile_id: profile_id.to_string(),
            glicko: Glicko {
                rating: PUZZLE_PLAYER_START_RATING,
                ..START_GLICKO
            },
            rated: 0,
            solved: TierCounts::default(),
            dailies: TierCounts::default(),
            streak: 0,
            streak_day: None,
            updated_at: at,
        }
    }
}

/// One row of `public.battlegrounds_puzzle_attempts`.
#[derive(Clone, Debug, PartialEq)]
pub struct BgAttemptRow {
    pub id: String,
    pub profile_id: String,
    pub puzzle_id: String,
    pub rated: bool,
    pub solved: bool,
    pub counted: bool,
    pub solution_seen: bool,
    pub log: Vec<BgAction>,
    pub client_ms: i64,
    pub at: i64,
}

/// R9973003: both switches.
fn ensure_open(app: &App) -> Result<(), ApiError> {
    super::ensure_open(app)?;
    crate::puzzles::ensure_open(app)
}

/// The version this build judges under. Its content is one for the process.
fn current_version() -> BgPuzzleVersion {
    static CONTENT: LazyLock<String> = LazyLock::new(|| bg_puzzle_version(content()).content);
    // First: reading the content registers the cards, without which the catalog has no version yet.
    let content = CONTENT.clone();
    BgPuzzleVersion {
        catalog: jackioh_engine::catalog::catalog_version().to_string(),
        content,
    }
}

/// `bg_puzzle_judge` off the runtime. The outer error is a panic's text.
async fn judge(
    app: &Arc<App>,
    puzzle: &BgPuzzle,
    log: &[BgAction],
) -> Result<Result<BgPuzzleVerdict, String>, String> {
    let (puzzle, log) = (puzzle.clone(), log.to_vec());
    engine::off_runtime(app.engine_thread, move || {
        bg_puzzle_judge(&puzzle, &log, content())
    })
    .await
}

/// Why `row`'s own solution does not solve it any more, if it does not.
async fn unsolved(app: &Arc<App>, row: &BgPuzzleRow) -> Option<String> {
    match judge(app, &row.puzzle, &row.solution).await {
        Ok(Ok(verdict)) if verdict.solved => None,
        Ok(Ok(verdict)) => Some(verdict.reason),
        Ok(Err(refused)) => Some(refused),
        Err(panic) => {
            log_warn(
                "battlegrounds.puzzles.check.panicked",
                json!({ "puzzle": row.id, "panic": panic }),
            );
            Some(format!("the serve check panicked: {panic}"))
        }
    }
}

/// R9973001: the serve check. The stored solution is judged by the rules as they are, once a process for given
/// contents (R9315000): a puzzle it still solves is stamped with their version, any other is retired, and none.
async fn check_stored(app: &Arc<App>, mut row: BgPuzzleRow) -> StoreResult<Option<BgPuzzleRow>> {
    let stored = std::mem::replace(&mut row.puzzle.version, current_version());
    let key: Option<[u8; 32]> = serde_json::to_vec(&(&row.puzzle, &row.solution))
        .ok()
        .map(|bytes| Sha256::digest(&bytes).into());
    let known = key.is_some_and(|key| app.puzzles.checked(&key).is_some());
    if !known && let Some(detail) = unsolved(app, &row).await {
        log_info(
            "battlegrounds.puzzles.retired",
            json!({ "puzzle": row.id, "detail": detail }),
        );
        let mut tx = app.db.begin(None).await?;
        tx.bg_puzzles_retire(&row.id, now_ms()).await?;
        tx.commit().await?;
        return Ok(None);
    }
    if let Some(key) = key {
        app.puzzles.note_checked(key, "");
    }
    if stored != row.puzzle.version {
        let mut tx = app.db.begin(None).await?;
        tx.bg_puzzles_stamp(&row.id, &row.puzzle.version).await?;
        tx.commit().await?;
    }
    Ok(Some(row))
}

#[derive(Serialize)]
struct NextAnswer {
    puzzle: BgPuzzleShown,
    /// The caller's rating at Battlegrounds puzzles, whole; none for a guest.
    rating: Option<i32>,
}

/// `GET /api/battlegrounds/puzzles/next?tier=` (`active or guest`), R9973000: as R8356000 picks, from this pool.
pub async fn get_next(app: &Arc<App>, req: Req) -> ApiResult {
    ensure_open(app)?;
    let tier = read_tier(&req.query)?;
    let mut pick = band_of(tier);
    let rating = match &req.caller {
        Some(caller) => {
            let profile_id = caller.profile.id.clone();
            let mut tx = app.db.begin(None).await?;
            let rating = tx
                .bg_puzzle_profiles_get(&profile_id)
                .await?
                .map_or(PUZZLE_PLAYER_START_RATING, |row| row.glicko.rating);
            tx.commit().await?;
            pick.target = rating.clamp(pick.low, pick.high);
            pick.profile = Some(profile_id);
            Some(whole(rating))
        }
        None => {
            guest_allowed(&app.puzzles.guest_serves, &req)?;
            pick.spread = f64::from(PUZZLE_PICK_SPREAD);
            None
        }
    };
    let row = serve(app, &mut pick).await?;
    if let Some(profile) = &pick.profile {
        app.puzzles.note_served(profile, &row.id, now_ms());
    }
    ok_of(&NextAnswer {
        puzzle: row.shown(),
        rating,
    })
}

/// Every pooled puzzle of `tier` in its band, for nobody in particular.
fn band_of(tier: Tier) -> PickQuery {
    let (low, high) = band(tier);
    let (low, high) = (f64::from(low), f64::from(high));
    PickQuery {
        tier,
        profile: None,
        target: PUZZLE_PLAYER_START_RATING.clamp(low, high),
        low,
        high,
        spread: high - low,
        offset: None,
    }
}

/// The pick put through the serve check, up to `PUZZLE_SERVE_TRIES`, then 503. An account with few left marks the tier
/// (R9411000).
async fn serve(app: &Arc<App>, pick: &mut PickQuery) -> Result<BgPuzzleRow, ApiError> {
    for _ in 0..PUZZLE_SERVE_TRIES {
        let mut tx = app.db.begin(None).await?;
        if pick.profile.is_none() {
            let mut count = tx.bg_puzzles_pick_count(pick).await?;
            if count == 0 {
                pick.spread = pick.high - pick.low;
                count = tx.bg_puzzles_pick_count(pick).await?;
            }
            pick.offset = Some(random_below(count));
        }
        let picked = tx.bg_puzzles_pick(pick).await?;
        tx.commit().await?;
        let left = picked.as_ref().map_or(0, |(_, left)| *left);
        if pick.profile.is_some() && left < PUZZLE_POOL_ACCOUNT_LOW_WATER {
            app.bg_puzzles.wanted.mark(pick.tier);
        }
        let Some((row, _)) = picked else {
            break;
        };
        if let Some(row) = check_stored(app, row).await? {
            return Ok(row);
        }
    }
    Err(unavailable())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OwnAnswer {
    rating: i32,
    rated: i64,
    solved: TierCounts,
    dailies: TierCounts,
    /// As it stands, 0 once a day was missed.
    streak: i64,
    /// R9975001: the Hall of Fame's puzzles solved.
    hall_solved: i64,
}

/// `GET /api/battlegrounds/puzzles/me` (`active`): the caller's numbers at these puzzles; writes nothing.
pub async fn get_me(app: &Arc<App>, req: Req) -> ApiResult {
    ensure_open(app)?;
    let caller = caller_of(&req)?;
    let now = now_ms();
    let mut tx = app.db.begin(None).await?;
    let player = tx
        .bg_puzzle_profiles_get(&caller.profile.id)
        .await?
        .unwrap_or_else(|| BgPuzzleProfile::start(&caller.profile.id, now));
    let hall_solves = tx.bg_puzzle_hall_solves(&caller.profile.id).await?;
    tx.commit().await?;
    ok_of(&OwnAnswer {
        rating: whole(player.glicko.rating),
        rated: player.rated,
        solved: player.solved,
        dailies: player.dailies,
        streak: standing_streak(player.streak, player.streak_day.as_deref(), now),
        hall_solved: i64::try_from(hall_solves.len()).unwrap_or(i64::MAX),
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AttemptRequest<Id> {
    puzzle_id: Id,
    /// The version the puzzle was shown under.
    version: BgPuzzleVersion,
    log: Vec<BgAction>,
    client_ms: i64,
}

fn read_attempt<Id: DeserializeOwned>(req: &Req) -> Result<AttemptRequest<Id>, ApiError> {
    let request: AttemptRequest<Id> = serde_json::from_value(req.body.clone())
        .map_err(|error| bad_request(format!("that is not a puzzle attempt: {error}")))?;
    if request.client_ms < 0 {
        return Err(bad_request("\"clientMs\" must be a whole number of 0 or more"));
    }
    ensure_log_fits(&request.log, usize::try_from(BG_ACTIONS_MAX).unwrap_or(0))?;
    Ok(request)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AttemptAnswer {
    verdict: BgPuzzleVerdict,
    rated: bool,
    counted: bool,
    too_fast: bool,
    rating: Option<RatingMove>,
    puzzle_rating: Option<RatingMove>,
    solved: Option<TierCounts>,
}

impl AttemptAnswer {
    /// One that moves and counts nothing.
    fn unrated(verdict: BgPuzzleVerdict) -> AttemptAnswer {
        AttemptAnswer {
            verdict,
            rated: false,
            counted: false,
            too_fast: false,
            rating: None,
            puzzle_rating: None,
            solved: None,
        }
    }
}

/// The route an attempt's `Idempotency-Key` is kept under.
const ATTEMPT_ROUTE: &str = "/api/battlegrounds/puzzles/attempts";

fn rules_changed() -> ApiError {
    ApiError::new(
        ApiErrorCode::Conflict,
        "the rules changed since that puzzle was shown; ask for it again",
    )
}

/// `POST /api/battlegrounds/puzzles/attempts` (`active or guest`), R9973002: judged off the runtime, then, for an
/// account, stored, rated and counted in one transaction. A try sent again with its key answers as it did.
pub async fn post_attempt(app: &Arc<App>, req: Req) -> ApiResult {
    ensure_open(app)?;
    let arrived = now_ms();
    let profile_id = req.caller.as_ref().map(|caller| caller.profile.id.clone());
    attempt_allowed(app, &req)?;
    let request: AttemptRequest<uuid::Uuid> = read_attempt(&req)?;
    let request_key = match &profile_id {
        Some(_) => RequestKey::of(app, &req, ATTEMPT_ROUTE)?,
        None => None,
    };
    let mut tx = app.db.begin(None).await?;
    // Before the puzzle's checks: it may have been retired since the try was stored (R9529000).
    if let Some(profile) = &profile_id
        && let Some(kept) = replayed::<AttemptAnswer>(&mut tx, profile, request_key.as_ref()).await?
    {
        return kept.answer();
    }
    let row = tx.bg_puzzles_get(&request.puzzle_id.to_string()).await?;
    tx.commit().await?;
    let row = row.ok_or_else(|| ApiError::new(ApiErrorCode::NotFound, "no such puzzle"))?;
    if row.retired_at.is_some() {
        return Err(retired());
    }
    let row = check_stored(app, row).await?.ok_or_else(retired)?;
    if row.puzzle.version != request.version {
        return Err(rules_changed());
    }
    let verdict = verify(app, &row.id, &row.puzzle, &request.log).await?;
    let now = now_ms();
    let elapsed = profile_id
        .as_deref()
        .and_then(|profile| app.puzzles.served_at(profile, &row.id))
        .map_or(request.client_ms, |at| request.client_ms.min(now - at));
    let actions = i64::try_from(request.log.len()).unwrap_or(i64::MAX);
    let too_fast = elapsed < actions.saturating_mul(PUZZLE_MIN_MS_PER_ACTION);
    let Some(profile_id) = profile_id else {
        return ok_of(&AttemptAnswer {
            too_fast,
            ..AttemptAnswer::unrated(verdict)
        });
    };
    let attempt = BgAttemptRow {
        id: uuid::Uuid::new_v4().to_string(),
        profile_id,
        puzzle_id: row.id,
        rated: false,
        solved: verdict.solved,
        counted: false,
        solution_seen: false,
        log: request.log,
        client_ms: request.client_ms,
        at: arrived,
    };
    settle(
        app,
        attempt,
        &row.puzzle.version,
        verdict,
        too_fast,
        request_key.as_ref(),
    )
    .await?
    .answer()
}

/// The verdict on a player's log, under one of the judge's permits. A log the rules refuse, or that the judge cannot
/// fold, has none (R9971002): 400, so it is no miss.
async fn verify(
    app: &Arc<App>,
    id: &str,
    puzzle: &BgPuzzle,
    log: &[BgAction],
) -> Result<BgPuzzleVerdict, ApiError> {
    let _permit = app
        .puzzles
        .verifications
        .acquire()
        .await
        .map_err(|_| ApiError::internal("the puzzle verifications' permits are closed"))?;
    match judge(app, puzzle, log).await {
        Ok(verdict) => verdict.map_err(bad_request),
        Err(panic) => {
            log_warn(
                "battlegrounds.puzzles.judge.panicked",
                json!({ "puzzle": id, "panic": panic }),
            );
            Err(bad_request("the judge could not play that log"))
        }
    }
}

/// R9973002: stores one account's attempt as R8356001 and R8357001 do, on this mode's own rows: the player's row is
/// locked, then the puzzle's. 409 when the puzzle was retired or stamped anew since it was judged.
async fn settle(
    app: &Arc<App>,
    mut attempt: BgAttemptRow,
    version: &BgPuzzleVersion,
    verdict: BgPuzzleVerdict,
    too_fast: bool,
    request_key: Option<&RequestKey>,
) -> Result<Spent<AttemptAnswer>, ApiError> {
    let now = attempt.at;
    let mut tx = app.db.begin(None).await?;
    let mut player = tx
        .bg_puzzle_profiles_lock(&BgPuzzleProfile::start(&attempt.profile_id, now))
        .await?;
    // Under the player's row lock, so of two sends at once one stores the try.
    if let Some(kept) = replayed(&mut tx, &attempt.profile_id, request_key).await? {
        return Ok(kept);
    }
    let mut puzzle = tx
        .bg_puzzles_lock(&attempt.puzzle_id)
        .await?
        .filter(|row| row.retired_at.is_none())
        .ok_or_else(retired)?;
    if puzzle.puzzle.version != *version {
        return Err(rules_changed());
    }
    let prior = tx
        .bg_puzzle_attempts_prior(&attempt.profile_id, &attempt.puzzle_id)
        .await?;
    let timely = puzzle.day.as_deref().is_none_or(|day| in_time(day, now));
    attempt.solution_seen = prior.solution_seen;
    attempt.rated = !prior.attempted && !too_fast && timely;
    attempt.counted = attempt.solved && !prior.counted && !prior.solution_seen && !too_fast;
    let mut rating = None;
    let mut puzzle_rating = None;
    if attempt.rated {
        let score = if attempt.solved { 1.0 } else { 0.0 };
        let moved = rate_game_scored(&player.glicko, &puzzle.glicko, score, 1.0 - score);
        rating = Some(RatingMove::of(&player.glicko, &moved.a));
        puzzle_rating = Some(RatingMove::of(&puzzle.glicko, &moved.b));
        player.glicko = moved.a;
        player.rated += 1;
        puzzle.glicko = moved.b;
    }
    if attempt.counted {
        if let Some(count) = player.solved.of(puzzle.tier) {
            *count += 1;
        }
        if let Some(day) = puzzle.day.as_deref().filter(|_| timely) {
            let held = tx.bg_puzzle_dailies_of(&attempt.profile_id, day).await?;
            let had = held
                .iter()
                .any(|earlier| earlier.tier == puzzle.tier && earlier.counted && in_time(day, earlier.at));
            if !had {
                if let Some(count) = player.dailies.of(puzzle.tier) {
                    *count += 1;
                }
                extend_streak(&mut player.streak, &mut player.streak_day, day);
            }
        }
    }
    player.updated_at = now;
    tx.bg_puzzles_count_attempt(&attempt.puzzle_id, attempt.solved, &puzzle.glicko)
        .await?;
    tx.bg_puzzle_profiles_put(&player).await?;
    tx.bg_puzzle_attempts_insert(&attempt).await?;
    let answer = AttemptAnswer {
        verdict,
        rated: attempt.rated,
        counted: attempt.counted,
        too_fast,
        rating,
        puzzle_rating,
        solved: Some(player.solved),
    };
    keep(&mut tx, &attempt.profile_id, request_key, &answer).await?;
    tx.commit().await?;
    Ok(Spent::Now(answer))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SolutionAnswer {
    puzzle_id: String,
    log: Vec<BgAction>,
    /// `log` in words; empty for a puzzle retired since, which the rules no longer take.
    told: Vec<String>,
    why: String,
}

/// `GET /api/battlegrounds/puzzles/:id/solution` (`active`), R9973002: once the caller has attempted the puzzle, 404
/// before. Asking after a miss gives it up: every attempt of theirs, and each after, is marked as having seen it.
pub async fn get_solution(app: &Arc<App>, req: Req) -> ApiResult {
    ensure_open(app)?;
    let caller = caller_of(&req)?;
    let not_found = || ApiError::new(ApiErrorCode::NotFound, "attempt that puzzle first");
    let puzzle_id = uuid_param(&req).ok_or_else(not_found)?;
    let mut tx = app.db.begin(None).await?;
    let mut row = tx.bg_puzzles_get(&puzzle_id).await?.ok_or_else(not_found)?;
    // The lock a settle holds, so a solve is stored before this is marked seen, or after and uncounted.
    tx.bg_puzzle_profiles_lock(&BgPuzzleProfile::start(&caller.profile.id, now_ms()))
        .await?;
    let marked = tx
        .bg_puzzle_attempts_mark_seen(&caller.profile.id, &puzzle_id)
        .await?;
    if marked == 0 {
        return Err(not_found());
    }
    tx.commit().await?;
    row.puzzle.version = current_version();
    told(app, row.id, row.puzzle, row.solution, row.why).await
}

/// A solution sent, its moves in words too.
async fn told(
    app: &Arc<App>,
    puzzle_id: String,
    puzzle: BgPuzzle,
    log: Vec<BgAction>,
    why: String,
) -> ApiResult {
    let played = log.clone();
    let told = engine::off_runtime(app.engine_thread, move || {
        bg_puzzle_told(&puzzle, &played, content())
    })
    .await;
    ok_of(&SolutionAnswer {
        puzzle_id,
        log,
        told: told.ok().and_then(Result::ok).unwrap_or_default(),
        why,
    })
}
