//! SPEC §17.8-§17.15 (#8356, #8357, #8358, #8359, #8362, #8366): the server's half of Infinite, the Daily puzzle, Puzzle Rush
//! and Rush battles: the pool (`pool`), the Daily puzzle (`daily`), Puzzle Rush and its routes (`rush`), the
//! battles and theirs (`battles`), the leaderboards (`boards`), the Hall of Fame (`hall`), the store (`store`), and the routes, each 404 while `PUZZLES_OPEN` is off outside e2e and refusing a bot token (R8356004).
//!
//! ```text
//!   GET  /api/puzzles/next?tier=easy|medium|hard          -> { puzzle, rating }             (active or guest)
//!   GET  /api/puzzles/next?rush=easy|medium|hard|mixed&dealt=<id>,<id>
//!        -> { puzzle, rating: null }                        (guest, while `GUEST_PLAY` is on; R10637004)
//!   GET  /api/puzzles/me
//!        -> { rating, rated, battleRating, battleGames, solved, dailies, rushBest, streak, hallSolved } (active)
//!   GET  /api/puzzles/daily[?day=YYYY-MM-DD]
//!        -> { day, puzzles: [{ tier, puzzle, state }] }                                      (active or guest)
//!   POST /api/puzzles/attempts <- { puzzleId, mode, log, clientMs }
//!        -> { verdict, rated, counted, tooFast, rating, puzzleRating, solved, granted }    (active or guest)
//!        an account may send `Idempotency-Key`: a try sent again answers as it did (R9529000)
//!   GET  /api/puzzles/leaderboards?board=&tab=&after=
//!        -> { board, tab, rows: [{ profileId, username, rank, value, you }], nextAfter, you }  (active or guest)
//!   GET  /api/puzzles/hall
//!        -> { puzzles: [{ title, puzzle, solved }], solved, rewards: [{ cosmeticId, at }], granted } (active or guest)
//!   GET  /api/puzzles/:id/solution                         -> { puzzleId, log, finalHash }  (active)
//! ```

pub mod battles;
pub mod boards;
pub mod daily;
pub mod e2e;
pub mod hall;
pub mod pool;
pub mod rush;
pub mod store;

use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use indexmap::IndexMap;
use jackioh_engine::wire::{Action, ReplayRefusal};
use jackioh_run::config::PUZZLE_LOG_MAX_ACTIONS;
use jackioh_run::puzzle::{Puzzle, ServeCheck, Tier, Verdict, band, judge, revalidate};
use jackioh_shared::ranked::glicko2::{Glicko, START_GLICKO, rate_game_scored};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::actor::engine::{self, Pinned};
use crate::api::http::{
    ApiError, ApiErrorCode, ApiResult, RateLimiter, Req, account_key, address_key, bad_request, caller_of,
    create_rate_limiter, lock, log_info, log_warn, ok_of, rate_limited,
};
use crate::api::queue::new_seed;
use crate::app::{App, now_ms};
use crate::config::{
    MS_PER_HOUR, PUZZLE_ATTEMPTS_PER_HOUR, PUZZLE_CHECKED_MEMORY_MAX, PUZZLE_GUEST_PER_HOUR,
    PUZZLE_LOG_MAX_BYTES, PUZZLE_MIN_MS_PER_ACTION, PUZZLE_PICK_SPREAD, PUZZLE_PLAYER_START_RATING,
    PUZZLE_POOL_ACCOUNT_LOW_WATER, PUZZLE_SERVE_TRIES, PUZZLE_SERVED_MEMORY_MAX, PUZZLE_START_DEVIATION,
    PUZZLE_VERIFY_CONCURRENCY, RUSH_BATTLE_PUZZLES, RUSH_DURATION_MS, RUSH_STARTS_PER_HOUR,
    RUSH_SUBMITS_PER_HOUR,
};
use crate::economy::idempotency::{RequestKey, Spent, keep, replayed};

/// Migration 0124's `puzzles.kind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PuzzleKind {
    Generated,
    Daily,
    Hall,
}

impl PuzzleKind {
    pub fn name(self) -> &'static str {
        match self {
            PuzzleKind::Generated => "generated",
            PuzzleKind::Daily => "daily",
            PuzzleKind::Hall => "hall",
        }
    }

    pub fn parse(text: &str) -> Option<PuzzleKind> {
        [PuzzleKind::Generated, PuzzleKind::Daily, PuzzleKind::Hall]
            .into_iter()
            .find(|kind| kind.name() == text)
    }
}

/// Migration 0124's `puzzle_attempts.mode`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttemptMode {
    Infinite,
    Daily,
    Rush,
    Hall,
}

impl AttemptMode {
    pub fn name(self) -> &'static str {
        match self {
            AttemptMode::Infinite => "infinite",
            AttemptMode::Daily => "daily",
            AttemptMode::Rush => "rush",
            AttemptMode::Hall => "hall",
        }
    }

    pub fn parse(text: &str) -> Option<AttemptMode> {
        [
            AttemptMode::Infinite,
            AttemptMode::Daily,
            AttemptMode::Rush,
            AttemptMode::Hall,
        ]
        .into_iter()
        .find(|mode| mode.name() == text)
    }

    /// R8356001: the kind of puzzle `/api/puzzles/attempts` takes in a mode; Rush's go to its run (R8358001).
    fn plays(self) -> Option<PuzzleKind> {
        match self {
            AttemptMode::Infinite => Some(PuzzleKind::Generated),
            AttemptMode::Daily => Some(PuzzleKind::Daily),
            AttemptMode::Hall => Some(PuzzleKind::Hall),
            AttemptMode::Rush => None,
        }
    }

    /// R8356001: only Infinite's and the Daily's first attempts are rated.
    fn rates(self) -> bool {
        matches!(self, AttemptMode::Infinite | AttemptMode::Daily)
    }
}

/// `Tier`'s wire name, which migration 0124 stores.
pub fn tier_text(tier: Tier) -> &'static str {
    match tier {
        Tier::Easy => "easy",
        Tier::Medium => "medium",
        Tier::Hard => "hard",
        Tier::HallOfFame => "hallOfFame",
    }
}

pub fn tier_of(text: &str) -> Option<Tier> {
    [Tier::Easy, Tier::Medium, Tier::Hard, Tier::HallOfFame]
        .into_iter()
        .find(|tier| tier_text(*tier) == text)
}

/// One row of `public.puzzles`: the puzzle (its solution included) and the server's columns around it.
#[derive(Clone, Debug, PartialEq)]
pub struct PuzzleRow {
    pub puzzle: Puzzle,
    pub kind: PuzzleKind,
    pub seed: String,
    pub glicko: Glicko,
    pub attempts: i64,
    pub solves: i64,
    pub created_at: i64,
    pub retired_at: Option<i64>,
    pub retired_reason: Option<String>,
    /// `YYYY-MM-DD`, a daily puzzle's alone (part 6).
    pub day: Option<String>,
    pub daily_tier: Option<Tier>,
}

impl PuzzleRow {
    /// A generated puzzle as the pool stores it, at its generator's rating.
    pub fn generated(puzzle: Puzzle, seed: &str, at: i64) -> PuzzleRow {
        let glicko = Glicko {
            rating: f64::from(puzzle.rating),
            deviation: PUZZLE_START_DEVIATION,
            volatility: START_GLICKO.volatility,
        };
        PuzzleRow {
            puzzle,
            kind: PuzzleKind::Generated,
            seed: seed.to_string(),
            glicko,
            attempts: 0,
            solves: 0,
            created_at: at,
            retired_at: None,
            retired_reason: None,
            day: None,
            daily_tier: None,
        }
    }

    /// R8356000, R8356002: what a client is shown: no solution, the rating as it stands, whole.
    fn shown(&self) -> Puzzle {
        Puzzle {
            solution: None,
            rating: whole(self.glicko.rating),
            ..self.puzzle.clone()
        }
    }
}

/// Counts by tier, Easy, Medium and Hard.
#[derive(Serialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TierCounts {
    pub easy: i64,
    pub medium: i64,
    pub hard: i64,
}

impl TierCounts {
    fn of(&mut self, tier: Tier) -> Option<&mut i64> {
        match tier {
            Tier::Easy => Some(&mut self.easy),
            Tier::Medium => Some(&mut self.medium),
            Tier::Hard => Some(&mut self.hard),
            Tier::HallOfFame => None,
        }
    }
}

/// The best score of each Rush (R8358002).
#[derive(Serialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RushBests {
    pub easy: i64,
    pub medium: i64,
    pub hard: i64,
    pub mixed: i64,
}

/// One row of `public.puzzle_profiles`.
#[derive(Clone, Debug, PartialEq)]
pub struct PuzzleProfile {
    pub profile_id: String,
    pub puzzle: Glicko,
    pub puzzle_rated: i64,
    /// R8359004: moved by rated Rush battles, `battle_games` of them.
    pub battle: Glicko,
    pub battle_games: i64,
    pub solved: TierCounts,
    /// Part 6's.
    pub dailies: TierCounts,
    pub rush_best: RushBests,
    pub streak: i64,
    pub streak_day: Option<String>,
    /// R8366001: the Hall of Fame's puzzles solved.
    pub hall_solved: i64,
    pub updated_at: i64,
}

impl PuzzleProfile {
    /// R8356002: a player before any rated attempt.
    pub fn start(profile_id: &str, at: i64) -> PuzzleProfile {
        let start = Glicko {
            rating: PUZZLE_PLAYER_START_RATING,
            ..START_GLICKO
        };
        PuzzleProfile {
            profile_id: profile_id.to_string(),
            puzzle: start,
            puzzle_rated: 0,
            battle: start,
            battle_games: 0,
            solved: TierCounts::default(),
            dailies: TierCounts::default(),
            rush_best: RushBests::default(),
            streak: 0,
            streak_day: None,
            hall_solved: 0,
            updated_at: at,
        }
    }
}

/// One row of `public.puzzle_attempts`.
#[derive(Clone, Debug, PartialEq)]
pub struct AttemptRow {
    pub id: String,
    pub profile_id: String,
    pub puzzle_id: String,
    pub mode: AttemptMode,
    pub rated: bool,
    pub solved: bool,
    pub counted: bool,
    pub solution_seen: bool,
    pub log: Vec<Action>,
    pub client_ms: i64,
    pub at: i64,
    pub rush_run: Option<String>,
}

/// What an account's earlier attempts on one puzzle settle for its next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Prior {
    pub attempted: bool,
    pub counted: bool,
    pub solution_seen: bool,
}

/// R8357000, R8357001: one of an account's attempts on a puzzle of one day.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DailyAttempt {
    pub puzzle_id: String,
    pub tier: Tier,
    pub solved: bool,
    pub counted: bool,
    pub at: i64,
}

/// `/api/puzzles/next`'s query of the store: unretired generated puzzles of `tier` rated within `low..=high`
/// and within `spread` of `target`, none `profile` attempted; the nearest (ties by id), or the
/// `offset`-th by id.
#[derive(Clone, Debug, PartialEq)]
pub struct PickQuery {
    pub tier: Tier,
    pub profile: Option<String>,
    pub target: f64,
    pub low: f64,
    pub high: f64,
    pub spread: f64,
    pub offset: Option<i64>,
}

impl PickQuery {
    /// The rating window a candidate's rating lies in.
    pub fn window(&self) -> (f64, f64) {
        (
            (self.target - self.spread).max(self.low),
            (self.target + self.spread).min(self.high),
        )
    }
}

/// The puzzles' memory: the flag, the judge's permits, the limiters, the serves this server remembers, the
/// puzzles it has checked, the tiers an account is running out of, the requests lately answered and the Daily
/// puzzles it is making.
pub struct PuzzleState {
    open: AtomicBool,
    /// What `puzzles.pool` makes puzzles with (R8356003).
    pub pool_generator: pool::Generator,
    /// R9576000: the newest API requests, which tell the pool a busy server.
    pub(crate) requests: pool::RecentRequests,
    pub verifications: tokio::sync::Semaphore,
    pub guest_serves: RateLimiter,
    pub guest_attempts: RateLimiter,
    /// R10637004: the Rush puzzles each address is dealt with no account.
    pub guest_rush: RateLimiter,
    pub attempts: RateLimiter,
    pub rush_starts: RateLimiter,
    pub rush_submits: RateLimiter,
    served: Mutex<IndexMap<(String, String), i64>>,
    /// R9315000: the stored puzzles that passed the serve check, by `checked_key`, and the hash each reached.
    checked: Mutex<IndexMap<[u8; 32], String>>,
    /// R9411000: the tiers marked for the pool's next pass, in `pool::POOL_TIERS`' order.
    wanted: [AtomicBool; pool::POOL_TIERS.len()],
    pub daily: daily::DailyMaker,
    /// R8359003: the players waiting for a rated Rush battle.
    pub battle_queue: battles::BattleQueue,
    /// R8362002: the leaderboards' pages read lately.
    pub boards: boards::KeptBoards,
    pub hall: hall::Hall,
    /// R8359001: the runs with answers at the judge, by how many.
    judging: Mutex<IndexMap<String, usize>>,
    /// BUILD M8's e2e mode only (`e2e`): a Rush's length, and the fixed puzzles.
    rush_ms: AtomicI64,
    e2e_stock: tokio::sync::OnceCell<Vec<PuzzleRow>>,
}

/// R8359001: an answer to a run is with the judge until this is dropped.
struct Judging<'s> {
    state: &'s PuzzleState,
    run: String,
}

impl Drop for Judging<'_> {
    fn drop(&mut self) {
        let mut judging = lock(&self.state.judging);
        if let Some(count) = judging.get_mut(&self.run) {
            *count -= 1;
            if *count == 0 {
                judging.shift_remove(&self.run);
            }
        }
    }
}

impl PuzzleState {
    /// `pool_generator` is `jackioh_run::puzzle::generate` on a real server. It runs on the blocking pool,
    /// which a dropped runtime joins, so a test app takes a cheap one.
    pub fn new(open: bool, pool_generator: pool::Generator) -> PuzzleState {
        PuzzleState {
            open: AtomicBool::new(open),
            pool_generator,
            requests: pool::RecentRequests::default(),
            verifications: tokio::sync::Semaphore::new(PUZZLE_VERIFY_CONCURRENCY),
            guest_serves: create_rate_limiter(PUZZLE_GUEST_PER_HOUR, MS_PER_HOUR),
            guest_attempts: create_rate_limiter(PUZZLE_GUEST_PER_HOUR, MS_PER_HOUR),
            guest_rush: create_rate_limiter(RUSH_SUBMITS_PER_HOUR, MS_PER_HOUR),
            attempts: create_rate_limiter(PUZZLE_ATTEMPTS_PER_HOUR, MS_PER_HOUR),
            rush_starts: create_rate_limiter(RUSH_STARTS_PER_HOUR, MS_PER_HOUR),
            rush_submits: create_rate_limiter(RUSH_SUBMITS_PER_HOUR, MS_PER_HOUR),
            served: Mutex::new(IndexMap::new()),
            checked: Mutex::new(IndexMap::new()),
            wanted: Default::default(),
            daily: daily::DailyMaker::new(),
            battle_queue: battles::BattleQueue::default(),
            boards: boards::KeptBoards::default(),
            hall: hall::Hall::new(),
            judging: Mutex::new(IndexMap::new()),
            rush_ms: AtomicI64::new(RUSH_DURATION_MS),
            e2e_stock: tokio::sync::OnceCell::new(),
        }
    }

    /// `RUSH_DURATION_MS`, unless an e2e spec shortened it.
    pub(super) fn rush_ms(&self) -> i64 {
        self.rush_ms.load(Ordering::Relaxed)
    }

    fn set_rush_ms(&self, ms: i64) {
        self.rush_ms.store(ms, Ordering::Relaxed);
    }

    /// R8359001: marks an answer to `run` as being judged.
    fn judging(&self, run: String) -> Judging<'_> {
        *lock(&self.judging).entry(run.clone()).or_insert(0) += 1;
        Judging { state: self, run }
    }

    fn is_judging(&self, run: &str) -> bool {
        lock(&self.judging).contains_key(run)
    }

    pub fn is_open(&self) -> bool {
        self.open.load(Ordering::Relaxed)
    }

    pub fn set_open(&self, open: bool) {
        self.open.store(open, Ordering::Relaxed);
    }

    fn wanted_mark(&self, tier: Tier) -> Option<&AtomicBool> {
        let at = pool::POOL_TIERS.iter().position(|pooled| *pooled == tier)?;
        self.wanted.get(at)
    }

    /// R9411000: marks `tier` for the pool's next pass, an account having few of its puzzles left.
    fn want_tier(&self, tier: Tier) {
        if let Some(mark) = self.wanted_mark(tier) {
            mark.store(true, Ordering::Relaxed);
        }
    }

    /// R9411000: whether `tier` was marked, the mark cleared.
    fn take_wanted(&self, tier: Tier) -> bool {
        self.wanted_mark(tier)
            .is_some_and(|mark| mark.swap(false, Ordering::Relaxed))
    }

    /// R8356001: the first serve is the one remembered, so asking again never restarts the clock.
    fn note_served(&self, profile: &str, puzzle: &str, at: i64) {
        let mut served = lock(&self.served);
        served
            .entry((profile.to_string(), puzzle.to_string()))
            .or_insert(at);
        while served.len() > PUZZLE_SERVED_MEMORY_MAX {
            served.shift_remove_index(0);
        }
    }

    fn served_at(&self, profile: &str, puzzle: &str) -> Option<i64> {
        lock(&self.served)
            .get(&(profile.to_string(), puzzle.to_string()))
            .copied()
    }

    /// R9315000: remembers a pass, the oldest dropped past `PUZZLE_CHECKED_MEMORY_MAX`.
    fn note_checked(&self, key: [u8; 32], final_hash: &str) {
        let mut checked = lock(&self.checked);
        checked.insert(key, final_hash.to_string());
        while checked.len() > PUZZLE_CHECKED_MEMORY_MAX {
            checked.shift_remove_index(0);
        }
    }

    /// R9315000: the hash the serve check reached on the puzzle of `key`, if it passed in this process.
    fn checked(&self, key: &[u8; 32]) -> Option<String> {
        lock(&self.checked).get(key).cloned()
    }
}

/// R8356002: a rating as the wire shows it.
pub fn whole(rating: f64) -> i32 {
    rating.round() as i32
}

fn closed() -> ApiError {
    ApiError::new(ApiErrorCode::NotFound, "no such endpoint")
}

fn ensure_open(app: &App) -> Result<(), ApiError> {
    if app.puzzles.is_open() {
        Ok(())
    } else {
        Err(closed())
    }
}

/// The path's `:id` as the store writes one, however it is spelled; none for what is no uuid.
fn uuid_param(req: &Req) -> Option<String> {
    let id = uuid::Uuid::parse_str(req.params.get("id")?).ok()?;
    Some(id.to_string())
}

fn guest_allowed(limiter: &RateLimiter, req: &Req) -> Result<(), ApiError> {
    let key = address_key(&req.address);
    let now = now_ms();
    if limiter.allow(&key, now) {
        return Ok(());
    }
    Err(rate_limited(
        "too many puzzles from this address; sign in or try again later",
        limiter.retry_after_ms(&key, now),
    ))
}

fn read_tier(query: &IndexMap<String, String>) -> Result<Tier, ApiError> {
    query
        .get("tier")
        .and_then(|text| tier_of(text))
        .filter(|tier| *tier != Tier::HallOfFame)
        .ok_or_else(|| bad_request("\"tier\" must be \"easy\", \"medium\" or \"hard\""))
}

fn random_below(count: i64) -> i64 {
    let mut bytes = [0u8; 8];
    getrandom::fill(&mut bytes).expect("the operating system's random source failed");
    (u64::from_le_bytes(bytes) % count.max(1) as u64) as i64
}

/// `/api/puzzles/next`'s answer.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct NextAnswer {
    puzzle: Puzzle,
    /// The caller's puzzle rating, whole; none for a guest.
    rating: Option<i32>,
}

/// R10637004: the next puzzle of a Rush played with no account, which the page keeps: puzzle `k` of it, `k` being
/// how many it names as dealt. Nothing is recorded, so the draw is a fresh one.
async fn guest_rush_next(app: &Arc<App>, req: &Req, rush: &str) -> ApiResult {
    let rush = rush::RushKind::parse(rush)
        .ok_or_else(|| bad_request("\"rush\" must be \"easy\", \"medium\", \"hard\" or \"mixed\""))?;
    let dealt: Vec<String> = match req.query.get("dealt").map(String::as_str) {
        None | Some("") => Vec::new(),
        Some(ids) => ids.split(',').map(str::to_string).collect(),
    };
    if dealt.len() > RUSH_BATTLE_PUZZLES || dealt.iter().any(String::is_empty) {
        return Err(bad_request(
            "\"dealt\" must be the ids of the puzzles dealt so far",
        ));
    }
    guest_allowed(&app.puzzles.guest_rush, req)?;
    let row = rush::pick(app, None, rush, &new_seed(), &dealt)
        .await?
        .ok_or_else(|| {
            ApiError::new(
                ApiErrorCode::Unavailable,
                "no puzzle is ready for that Rush; try again soon",
            )
        })?;
    ok_of(&NextAnswer {
        puzzle: row.shown(),
        rating: None,
    })
}

/// `GET /api/puzzles/next?tier=` (`active or guest`), R8356000.
pub async fn get_next(app: &Arc<App>, req: Req) -> ApiResult {
    ensure_open(app)?;
    if app.env.guest_play
        && req.caller.is_none()
        && let Some(rush) = req.query.get("rush")
    {
        return guest_rush_next(app, &req, rush).await;
    }
    let tier = read_tier(&req.query)?;
    let (low, high) = band(tier);
    let (low, high) = (f64::from(low), f64::from(high));
    let clamp = |rating: f64| rating.clamp(low, high);
    let mut pick = PickQuery {
        tier,
        profile: None,
        target: clamp(PUZZLE_PLAYER_START_RATING),
        low,
        high,
        // R8367001: an account's nearest puzzle, however far off it is rated; a guest's draw is kept near.
        spread: high - low,
        offset: None,
    };
    let rating = match &req.caller {
        Some(caller) => {
            let profile_id = caller.profile.id.clone();
            let mut tx = app.db.begin(None).await?;
            let rating = tx
                .puzzle_profiles_get(&profile_id)
                .await?
                .map_or(PUZZLE_PLAYER_START_RATING, |row| row.puzzle.rating);
            tx.commit().await?;
            pick.target = clamp(rating);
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
        app.puzzles.note_served(profile, &row.puzzle.id, now_ms());
    }
    ok_of(&NextAnswer {
        puzzle: row.shown(),
        rating,
    })
}

/// R8356000: the pick put through the serve check (§17.6): a retired puzzle, or one whose check panics, is
/// marked and the next tried, a changed hash stored, up to `PUZZLE_SERVE_TRIES`; then 503. An account's pick
/// with few puzzles left, or none, marks the tier for the pool (R9411000).
async fn serve(app: &Arc<App>, pick: &mut PickQuery) -> Result<PuzzleRow, ApiError> {
    let unavailable = || {
        ApiError::new(
            ApiErrorCode::Unavailable,
            "no puzzle is ready in that tier; try again soon",
        )
    };
    for _ in 0..PUZZLE_SERVE_TRIES {
        let mut tx = app.db.begin(None).await?;
        if pick.profile.is_none() {
            let mut count = tx.puzzles_pick_count(pick).await?;
            if count == 0 {
                // R8367001: none near, so any of the band's.
                pick.spread = pick.high - pick.low;
                count = tx.puzzles_pick_count(pick).await?;
            }
            if count == 0 {
                tx.commit().await?;
                return Err(unavailable());
            }
            pick.offset = Some(random_below(count));
        }
        let picked = tx.puzzles_pick(pick).await?;
        tx.commit().await?;
        // A guest's count is over the window they draw from, and they never run out.
        if pick.profile.is_some()
            && picked.as_ref().map_or(0, |(_, left)| *left) < PUZZLE_POOL_ACCOUNT_LOW_WATER
        {
            app.puzzles.want_tier(pick.tier);
        }
        let Some((row, _)) = picked else {
            return Err(unavailable());
        };
        if let Some(row) = check_stored(app, row).await? {
            return Ok(row);
        }
    }
    Err(unavailable())
}

/// §17.6's serve check off the runtime; a panic is a retirement as `rules_changed` (R8356000).
async fn serve_check(app: &Arc<App>, puzzle: &Puzzle) -> ServeCheck {
    let checked = puzzle.clone();
    engine::off_runtime(app.engine_thread, move || {
        let order = jackioh_cards::shipped_versions();
        revalidate(&checked, jackioh_cards::browser_carried_from(), &order)
    })
    .await
    .unwrap_or_else(|panic| {
        log_warn(
            "puzzles.check.panicked",
            serde_json::json!({ "puzzle": puzzle.id, "panic": panic }),
        );
        ServeCheck::Retired {
            reason: ReplayRefusal::RulesChanged,
            detail: format!("the serve check panicked: {panic}"),
        }
    })
}

/// R9315000: what a pass of the serve check is remembered by: a digest of the stored puzzle but for the two
/// fields the check never reads, its rating (the live one, which each rated attempt moves) and its
/// solution's hash (which a pass brings up to date). None for a puzzle that does not serialize, which is
/// checked every time.
fn checked_key(puzzle: &Puzzle) -> Option<[u8; 32]> {
    let mut read = puzzle.clone();
    read.rating = 0;
    if let Some(solution) = read.solution.as_mut() {
        solution.final_hash.clear();
    }
    let bytes = serde_json::to_vec(&read).ok()?;
    Some(Sha256::digest(&bytes).into())
}

/// R8356000: a stored puzzle put through the serve check before it is shown: the row with its hash brought
/// up to date and stored, or None once it is marked retired. A puzzle that already passed in this process is
/// not folded again (R9315000). A check that changes nothing, the usual one, opens no transaction.
async fn check_stored(app: &Arc<App>, mut row: PuzzleRow) -> Result<Option<PuzzleRow>, ApiError> {
    let key = checked_key(&row.puzzle);
    let check = match key.and_then(|key| app.puzzles.checked(&key)) {
        Some(final_hash) => ServeCheck::Ok { final_hash },
        None => {
            let check = serve_check(app, &row.puzzle).await;
            if let (Some(key), ServeCheck::Ok { final_hash }) = (key, &check) {
                app.puzzles.note_checked(key, final_hash);
            }
            check
        }
    };
    match check {
        ServeCheck::Ok { final_hash } => {
            let stored = row
                .puzzle
                .solution
                .as_ref()
                .map(|solution| solution.final_hash.as_str());
            if stored != Some(final_hash.as_str()) {
                let mut tx = app.db.begin(None).await?;
                tx.puzzles_set_hash(&row.puzzle.id, &final_hash).await?;
                tx.commit().await?;
                if let Some(solution) = row.puzzle.solution.as_mut() {
                    solution.final_hash = final_hash;
                }
            }
            Ok(Some(row))
        }
        ServeCheck::Retired { reason, detail } => {
            log_info(
                "puzzles.retired",
                serde_json::json!({ "puzzle": row.puzzle.id, "reason": reason, "detail": detail }),
            );
            let mut tx = app.db.begin(None).await?;
            tx.puzzles_retire(&row.puzzle.id, now_ms(), reason.as_str())
                .await?;
            tx.commit().await?;
            Ok(None)
        }
    }
}

/// `GET /api/puzzles/me`'s answer.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OwnAnswer {
    rating: i32,
    /// Rated attempts behind `rating`.
    rated: i64,
    battle_rating: i32,
    battle_games: i64,
    solved: TierCounts,
    dailies: TierCounts,
    rush_best: RushBests,
    /// R8357001: the streak as it stands, 0 once a day was missed.
    streak: i64,
    hall_solved: i64,
}

/// `GET /api/puzzles/me` (`active`), R8360000: the caller's own puzzle numbers, a new player's before any
/// attempt; writes nothing.
pub async fn get_me(app: &Arc<App>, req: Req) -> ApiResult {
    ensure_open(app)?;
    let caller = caller_of(&req)?;
    let now = now_ms();
    let mut tx = app.db.begin(None).await?;
    let player = tx
        .puzzle_profiles_get(&caller.profile.id)
        .await?
        .unwrap_or_else(|| PuzzleProfile::start(&caller.profile.id, now));
    tx.commit().await?;
    ok_of(&OwnAnswer {
        rating: whole(player.puzzle.rating),
        rated: player.puzzle_rated,
        battle_rating: whole(player.battle.rating),
        battle_games: player.battle_games,
        solved: player.solved,
        dailies: player.dailies,
        rush_best: player.rush_best,
        streak: daily::standing_streak(&player, now),
        hall_solved: player.hall_solved,
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AttemptRequest {
    puzzle_id: String,
    mode: String,
    log: Vec<Action>,
    client_ms: i64,
}

/// A rating before and after one rated attempt, whole.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct RatingMove {
    pub before: i32,
    pub after: i32,
}

/// `POST /api/puzzles/attempts`' answer.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AttemptAnswer {
    verdict: Verdict,
    rated: bool,
    counted: bool,
    /// Faster than `PUZZLE_MIN_MS_PER_ACTION` an action: judged, neither counted nor rated.
    too_fast: bool,
    rating: Option<RatingMove>,
    puzzle_rating: Option<RatingMove>,
    solved: Option<TierCounts>,
    /// R8366003: the card backs this solve earned.
    granted: Vec<String>,
}

/// R8356001: refuses a log too long to judge or to store, measured as it would be stored.
fn ensure_log_fits(log: &[Action]) -> Result<(), ApiError> {
    if log.len() > PUZZLE_LOG_MAX_ACTIONS {
        return Err(bad_request(format!(
            "\"log\" may hold at most {PUZZLE_LOG_MAX_ACTIONS} actions"
        )));
    }
    let bytes = serde_json::to_vec(log)
        .map_err(|error| ApiError::internal(format!("a puzzle attempt's log does not serialize: {error}")))?
        .len();
    if bytes > PUZZLE_LOG_MAX_BYTES {
        return Err(bad_request(format!(
            "\"log\" may take at most {PUZZLE_LOG_MAX_BYTES} bytes"
        )));
    }
    Ok(())
}

/// The route an attempt's `Idempotency-Key` is kept under.
const ATTEMPT_ROUTE: &str = "/api/puzzles/attempts";

/// `POST /api/puzzles/attempts` (`active or guest`), R8356001: judged off the runtime under the puzzle's
/// catalog, then, for an account, stored, rated and counted in one transaction. An account's try sent
/// again with its `Idempotency-Key` answers as it did and changes nothing (R9529000).
pub async fn post_attempt(app: &Arc<App>, req: Req) -> ApiResult {
    ensure_open(app)?;
    // R8357001: a Daily attempt is in time by when it arrived, not by when the judge got to it.
    let arrived = now_ms();
    let profile_id = req.caller.as_ref().map(|caller| caller.profile.id.clone());
    match &profile_id {
        Some(profile) => {
            let key = account_key(profile);
            let now = now_ms();
            if !app.puzzles.attempts.allow(&key, now) {
                return Err(rate_limited(
                    "too many puzzle attempts; try again later",
                    app.puzzles.attempts.retry_after_ms(&key, now),
                ));
            }
        }
        None => guest_allowed(&app.puzzles.guest_attempts, &req)?,
    }
    let request: AttemptRequest = serde_json::from_value(req.body.clone())
        .map_err(|error| bad_request(format!("that is not a puzzle attempt: {error}")))?;
    let mode = AttemptMode::parse(&request.mode)
        .ok_or_else(|| bad_request("\"mode\" must be \"infinite\", \"daily\", \"rush\" or \"hall\""))?;
    if request.client_ms < 0 {
        return Err(bad_request("\"clientMs\" must be a whole number of 0 or more"));
    }
    ensure_log_fits(&request.log)?;
    let Some(kind) = mode.plays() else {
        return Err(bad_request("a Puzzle Rush answer goes to its run's own submit"));
    };
    // A guest's try stores nothing, so there is nothing of theirs to answer again.
    let request_key = match &profile_id {
        Some(_) => RequestKey::of(app, &req, ATTEMPT_ROUTE)?,
        None => None,
    };
    if mode == AttemptMode::Hall {
        hall::ensure_stored(app).await?;
    }
    let mut tx = app.db.begin(None).await?;
    // R9529000: before the puzzle's checks, since it may have been retired since the try was stored.
    if let Some(profile) = &profile_id
        && let Some(kept) = replayed::<AttemptAnswer>(&mut tx, profile, request_key.as_ref()).await?
    {
        return kept.answer();
    }
    let row = tx.puzzles_get(&request.puzzle_id).await?;
    tx.commit().await?;
    let row = row.ok_or_else(|| ApiError::new(ApiErrorCode::NotFound, "no such puzzle"))?;
    if row.kind != kind {
        return Err(bad_request(format!(
            "a {} attempt plays no {} puzzle",
            mode.name(),
            row.kind.name()
        )));
    }
    if row.retired_at.is_some() {
        return Err(retired());
    }
    let Some(verdict) = verify(app, &row, request.log.clone()).await? else {
        let mut tx = app.db.begin(None).await?;
        tx.puzzles_retire(&row.puzzle.id, now_ms(), "earlier_patch")
            .await?;
        tx.commit().await?;
        return Err(retired());
    };
    // R8356001: the server's own clock since it first served this account the puzzle, else the client's.
    let now = now_ms();
    let elapsed = profile_id
        .as_deref()
        .and_then(|profile| app.puzzles.served_at(profile, &row.puzzle.id))
        .map_or(request.client_ms, |at| request.client_ms.min(now - at));
    let actions = i64::try_from(request.log.len()).unwrap_or(i64::MAX);
    let too_fast = elapsed < actions.saturating_mul(PUZZLE_MIN_MS_PER_ACTION);
    let Some(profile) = profile_id else {
        return ok_of(&AttemptAnswer {
            verdict,
            rated: false,
            counted: false,
            too_fast,
            rating: None,
            puzzle_rating: None,
            solved: None,
            granted: Vec::new(),
        });
    };
    let attempt = AttemptRow {
        id: uuid::Uuid::new_v4().to_string(),
        profile_id: profile.clone(),
        puzzle_id: row.puzzle.id.clone(),
        mode,
        rated: false,
        solved: verdict.solved,
        counted: false,
        solution_seen: false,
        log: request.log,
        client_ms: request.client_ms,
        at: arrived,
        rush_run: None,
    };
    settle(app, attempt, verdict, too_fast, request_key.as_ref())
        .await?
        .answer()
}

fn retired() -> ApiError {
    ApiError::new(
        ApiErrorCode::Conflict,
        "that puzzle was retired; ask for the next",
    )
}

/// R8356001: the judge's verdict on `log` under a permit, or None when this build carries no catalog the
/// puzzle names (`earlier_patch`); a panic is an unsolved verdict, never a 500.
async fn verify(app: &Arc<App>, row: &PuzzleRow, log: Vec<Action>) -> Result<Option<Verdict>, ApiError> {
    let _permit = app
        .puzzles
        .verifications
        .acquire()
        .await
        .map_err(|_| ApiError::internal("the puzzle verifications' permits are closed"))?;
    let puzzle = row.puzzle.clone();
    let id = puzzle.id.clone();
    let ran = engine::off_runtime(app.engine_thread, move || {
        let pinned = Pinned::of(&puzzle.catalog_version).ok()?;
        Some(pinned.run(|| judge(&puzzle, &log)))
    })
    .await;
    Ok(ran.unwrap_or_else(|panic| {
        log_warn(
            "puzzles.judge.panicked",
            serde_json::json!({ "puzzle": id, "panic": panic }),
        );
        Some(Verdict {
            solved: false,
            reason: "the judge could not fold this log".to_string(),
            final_hash: None,
        })
    }))
}

/// R8356001: stores one account's attempt. The player's row, then the puzzle's, are locked in that order;
/// the first attempt is the rated one (a fast one too, unrated), a solve counts once per puzzle and never
/// after the solution was seen. A Daily puzzle's attempt is rated, and its counted solve a daily, only in
/// its day's time (R8357001). 409 when the puzzle was retired meanwhile. The answer is kept under
/// `request_key` in the same transaction, and a key kept already answers instead (R9529000).
async fn settle(
    app: &Arc<App>,
    mut attempt: AttemptRow,
    verdict: Verdict,
    too_fast: bool,
    request_key: Option<&RequestKey>,
) -> Result<Spent<AttemptAnswer>, ApiError> {
    let now = attempt.at;
    let mut tx = app.db.begin(None).await?;
    let mut player = tx
        .puzzle_profiles_lock(&PuzzleProfile::start(&attempt.profile_id, now))
        .await?;
    // R9529000: under the player's row lock, so of two sends at once one stores the try.
    if let Some(kept) = replayed(&mut tx, &attempt.profile_id, request_key).await? {
        return Ok(kept);
    }
    let Some(mut puzzle) = tx.puzzles_lock(&attempt.puzzle_id).await? else {
        return Err(retired());
    };
    if puzzle.retired_at.is_some() {
        return Err(retired());
    }
    let prior = tx
        .puzzle_attempts_prior(&attempt.profile_id, &attempt.puzzle_id)
        .await?;
    let in_time = puzzle.day.as_deref().is_none_or(|day| daily::in_time(day, now));
    attempt.solution_seen = prior.solution_seen;
    attempt.rated = !prior.attempted && !too_fast && attempt.mode.rates() && in_time;
    attempt.counted = attempt.solved && !prior.counted && !prior.solution_seen && !too_fast;
    let mut rating = None;
    let mut puzzle_rating = None;
    let mut granted = Vec::new();
    if attempt.rated {
        let score = if attempt.solved { 1.0 } else { 0.0 };
        let moved = rate_game_scored(&player.puzzle, &puzzle.glicko, score, 1.0 - score);
        rating = Some(RatingMove {
            before: whole(player.puzzle.rating),
            after: whole(moved.a.rating),
        });
        puzzle_rating = Some(RatingMove {
            before: whole(puzzle.glicko.rating),
            after: whole(moved.b.rating),
        });
        player.puzzle = moved.a;
        player.puzzle_rated += 1;
        puzzle.glicko = moved.b;
    }
    if attempt.counted {
        if let Some(count) = player.solved.of(hall::counted_tier(&puzzle.puzzle)) {
            *count += 1;
        }
        if puzzle.kind == PuzzleKind::Hall {
            player.hall_solved += 1;
            granted = hall::grant(&mut tx, app, &attempt.profile_id, player.hall_solved, now).await?;
        }
        if let Some(day) = puzzle.day.as_deref().filter(|_| in_time) {
            // R8357001: one daily a day and tier, a replaced puzzle's solve among them.
            let held = tx.puzzle_dailies_of(&attempt.profile_id, day).await?;
            let had = held.iter().any(|earlier| {
                earlier.tier == puzzle.puzzle.tier && earlier.counted && daily::in_time(day, earlier.at)
            });
            if !had {
                if let Some(count) = player.dailies.of(puzzle.puzzle.tier) {
                    *count += 1;
                }
                daily::extend_streak(&mut player, day);
            }
        }
    }
    player.updated_at = now;
    tx.puzzles_count_attempt(&attempt.puzzle_id, attempt.solved, &puzzle.glicko)
        .await?;
    tx.puzzle_profiles_put(&player).await?;
    tx.puzzle_attempts_insert(&attempt).await?;
    let answer = AttemptAnswer {
        verdict,
        rated: attempt.rated,
        counted: attempt.counted,
        too_fast,
        rating,
        puzzle_rating,
        solved: Some(player.solved),
        granted,
    };
    keep(&mut tx, &attempt.profile_id, request_key, &answer).await?;
    tx.commit().await?;
    Ok(Spent::Now(answer))
}

/// `/api/puzzles/:id/solution`'s answer.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SolutionAnswer {
    puzzle_id: String,
    log: Vec<Action>,
    final_hash: String,
}

/// `GET /api/puzzles/:id/solution` (`active`), R8356001: the stored line, once the caller has attempted the
/// puzzle; every attempt of theirs on it, and each after, is marked as having seen it. None during a Rush battle.
pub async fn get_solution(app: &Arc<App>, req: Req) -> ApiResult {
    ensure_open(app)?;
    let caller = caller_of(&req)?;
    let puzzle_id = req.params.get("id").cloned().unwrap_or_default();
    let not_found = || ApiError::new(ApiErrorCode::NotFound, "attempt that puzzle first");
    let mut tx = app.db.begin(None).await?;
    let Some(row) = tx.puzzles_get(&puzzle_id).await? else {
        return Err(not_found());
    };
    let Some(solution) = row.puzzle.solution else {
        return Err(not_found());
    };
    // The lock a battle is made under (R8359001): it draws after this is marked seen, or is seen here.
    tx.puzzle_profiles_lock(&PuzzleProfile::start(&caller.profile.id, now_ms()))
        .await?;
    let now = now_ms();
    let mut open = tx.rush_open(&caller.profile.id).await?;
    open.retain(|run| !run.lapsed(now));
    // R8359001: a battle's list is fixed. Refusing its puzzles alone would tell which are to come.
    if open.iter().any(|run| run.battle.is_some()) {
        return Err(ApiError::new(
            ApiErrorCode::Conflict,
            "no solution is shown while you play a Rush battle; finish it first",
        ));
    }
    // R8358001: an attempt in another mode must not open the answer to the puzzle a Rush waits on.
    if open.iter().any(|run| run.waiting() == Some(puzzle_id.as_str())) {
        return Err(ApiError::new(
            ApiErrorCode::Conflict,
            "your Puzzle Rush is waiting on that puzzle; answer it first",
        ));
    }
    // R8366002: a Hall of Fame solution seen first would put its card backs out of reach for good.
    if row.kind == PuzzleKind::Hall
        && !tx
            .puzzle_attempts_prior(&caller.profile.id, &puzzle_id)
            .await?
            .counted
    {
        return Err(ApiError::new(
            ApiErrorCode::Conflict,
            "solve that Hall of Fame puzzle first; its solution is shown after",
        ));
    }
    if tx
        .puzzle_attempts_mark_seen(&caller.profile.id, &puzzle_id)
        .await?
        == 0
    {
        return Err(not_found());
    }
    tx.commit().await?;
    ok_of(&SolutionAnswer {
        puzzle_id,
        log: solution.log,
        final_hash: solution.final_hash,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn r9315000_the_memory_drops_its_oldest_past_the_bound() {
        let state = PuzzleState::new(false, jackioh_run::puzzle::generate);
        let key = |n: usize| -> [u8; 32] { Sha256::digest(n.to_le_bytes()).into() };
        for n in 0..=PUZZLE_CHECKED_MEMORY_MAX {
            state.note_checked(key(n), "a-hash");
        }
        assert_eq!(lock(&state.checked).len(), PUZZLE_CHECKED_MEMORY_MAX);
        assert_eq!(state.checked(&key(0)), None);
        assert_eq!(state.checked(&key(1)).as_deref(), Some("a-hash"));
        assert_eq!(
            state.checked(&key(PUZZLE_CHECKED_MEMORY_MAX)).as_deref(),
            Some("a-hash")
        );
    }
}
