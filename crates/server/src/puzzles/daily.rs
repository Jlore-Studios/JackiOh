//! SPEC §17.10 (#8357): the Daily puzzle: one puzzle per tier per UTC day, the same for everyone, made from
//! the day's stream by the pool loop or a request (R8357000, R9092000), counted toward dailies and the streak
//! in its day's time (R8357001), and kept playable from the archive (R8357002). [`DailyKind`] is what a kind of
//! puzzle gives it: the card game's here, Battlegrounds' in `battlegrounds::puzzles::daily` (R9973000).

use std::marker::PhantomData;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use indexmap::IndexMap;
use jackioh_engine::rng::Rng;
use jackioh_run::puzzle::{
    Generated, GoalFamily, Puzzle, Refused, ServeCheck, Tier, generate, puzzle_day_seed,
};
use serde::Serialize;
use serde_json::json;
use tokio::sync::watch;

use super::pool::families;
use super::{
    DailyAttempt, PuzzleKind, PuzzleRow, check_stored, ensure_open, guest_allowed, serve_check, tier_text,
};
use crate::actor::engine;
use crate::admin::daily::{day_of, parse_day};
use crate::api::http::{
    ApiError, ApiErrorCode, ApiResult, Req, bad_request, lock, log_info, log_warn, ok_of,
};
use crate::app::{App, now_ms};
use crate::config::{DAILY_PUZZLE_GRACE_MS, MS_PER_DAY, PUZZLE_DAILY_TRIES, PUZZLE_DAILY_WAIT_MS};
use crate::db::store::StoreResult;

/// R8357000: the tiers each day has a puzzle of.
const DAILY_TIERS: [Tier; 3] = [Tier::Easy, Tier::Medium, Tier::Hard];

/// `jackioh_run::puzzle::generate`'s shape as a closure, so a test can stand a cheap one in.
pub type DailyGenerator =
    Arc<dyn Fn(&str, Tier, GoalFamily, &str) -> Result<Generated, Refused> + Send + Sync>;

/// One day and tier, by the tier's wire name.
type Slot = (String, &'static str);

/// R8357000: what making one kind's Daily puzzles remembers.
#[derive(Default)]
pub(crate) struct Slots {
    /// The slots being made, each closed when its walk ends.
    making: Mutex<IndexMap<Slot, watch::Receiver<()>>>,
    /// The next candidate of each slot a walk gave up on; a filled slot leaves it.
    tried: Mutex<IndexMap<Slot, u32>>,
}

pub struct DailyMaker {
    generator: Mutex<DailyGenerator>,
    /// One generation at a time, of either kind, taken per candidate, so a slow tier holds another back for one
    /// at most.
    generating: tokio::sync::Semaphore,
    slots: Slots,
}

/// A stored puzzle as its day reads it.
pub(crate) trait DailyRow: Send + Sync {
    type Shown: Serialize + Send;
    fn id(&self) -> &str;
    fn seed(&self) -> &str;
    fn daily_tier(&self) -> Option<Tier>;
    fn is_live(&self) -> bool;
    /// What a client is sent, never the solution.
    fn shown(&self) -> Self::Shown;
}

impl DailyRow for PuzzleRow {
    type Shown = Puzzle;

    fn id(&self) -> &str {
        &self.puzzle.id
    }

    fn seed(&self) -> &str {
        &self.seed
    }

    fn daily_tier(&self) -> Option<Tier> {
        self.daily_tier
    }

    fn is_live(&self) -> bool {
        self.retired_at.is_none()
    }

    fn shown(&self) -> Puzzle {
        PuzzleRow::shown(self)
    }
}

/// A kind of puzzle that has a Daily of its own.
pub(crate) trait DailyKind: Send + Sync + 'static {
    type Row: DailyRow;
    /// What a tier's candidates take in turn.
    type Family: Copy + Send + Sync;
    type Made: Send;
    const FAILED: &'static str;
    const REFUSED: &'static str;

    fn slots(app: &App) -> &Slots;
    fn families(day_seed: &str, tier: Tier) -> Vec<Self::Family>;
    fn family_name(family: Self::Family) -> Option<&'static str>;
    fn rows(app: &Arc<App>, day: &str) -> impl Future<Output = StoreResult<Vec<Self::Row>>> + Send;
    fn attempts(
        app: &Arc<App>,
        profile_id: &str,
        day: &str,
    ) -> impl Future<Output = StoreResult<Vec<DailyAttempt>>> + Send;
    /// The serve check (R9315000): none once it retired the puzzle.
    fn check(
        app: &Arc<App>,
        row: &Self::Row,
    ) -> impl Future<Output = Result<Option<Self::Row>, ApiError>> + Send;
    /// The generator on one candidate, off the runtime; an error is why it made none.
    fn make(
        app: &Arc<App>,
        seed: &str,
        tier: Tier,
        family: Self::Family,
    ) -> impl Future<Output = Result<Self::Made, String>> + Send;
    /// Checks and stores what was made; the inner error says why the stream goes on to the next.
    fn store(
        app: &Arc<App>,
        made: Self::Made,
        seed: &str,
        day: &str,
        tier: Tier,
    ) -> impl Future<Output = StoreResult<Result<(), String>>> + Send;
}

/// The card game's.
pub(crate) struct CardDaily;

impl DailyKind for CardDaily {
    type Row = PuzzleRow;
    type Family = GoalFamily;
    type Made = Puzzle;
    const FAILED: &'static str = "puzzles.daily.failed";
    const REFUSED: &'static str = "puzzles.daily.refused";

    fn slots(app: &App) -> &Slots {
        &app.puzzles.daily.slots
    }

    /// R8357000: the tier's goal families, in an order the day seed shuffles.
    fn families(day_seed: &str, tier: Tier) -> Vec<GoalFamily> {
        Rng::new(day_seed, 0).shuffle(&families(tier))
    }

    fn family_name(family: GoalFamily) -> Option<&'static str> {
        Some(family.name())
    }

    async fn rows(app: &Arc<App>, day: &str) -> StoreResult<Vec<PuzzleRow>> {
        let mut tx = app.db.begin(None).await?;
        let rows = tx.puzzles_of_day(day).await?;
        tx.commit().await?;
        Ok(rows)
    }

    async fn attempts(app: &Arc<App>, profile_id: &str, day: &str) -> StoreResult<Vec<DailyAttempt>> {
        let mut tx = app.db.begin(None).await?;
        let attempts = tx.puzzle_dailies_of(profile_id, day).await?;
        tx.commit().await?;
        Ok(attempts)
    }

    async fn check(app: &Arc<App>, row: &PuzzleRow) -> Result<Option<PuzzleRow>, ApiError> {
        check_stored(app, row.clone()).await
    }

    async fn make(app: &Arc<App>, seed: &str, tier: Tier, family: GoalFamily) -> Result<Puzzle, String> {
        let generator = app.puzzles.daily.generator();
        let (seed, version) = (seed.to_string(), app.catalog.version.clone());
        let made = engine::off_runtime(app.engine_thread, move || {
            generator(&seed, tier, family, &version)
        })
        .await;
        match made {
            Ok(Ok(generated)) => Ok(generated.puzzle),
            Ok(Err(refused)) => Err(refused.reason),
            Err(panic) => Err(panicked(&panic)),
        }
    }

    async fn store(
        app: &Arc<App>,
        puzzle: Puzzle,
        seed: &str,
        day: &str,
        tier: Tier,
    ) -> StoreResult<Result<(), String>> {
        store_candidate(app, puzzle, seed, day, tier).await
    }
}

/// Why a candidate whose generation panicked is passed over.
pub(crate) fn panicked(panic: &str) -> String {
    format!("the generator panicked: {panic}")
}

impl DailyMaker {
    pub(super) fn new() -> DailyMaker {
        DailyMaker {
            generator: Mutex::new(Arc::new(generate)),
            generating: tokio::sync::Semaphore::new(1),
            slots: Slots::default(),
        }
    }

    pub fn set_generator(&self, generator: DailyGenerator) {
        *lock(&self.generator) = generator;
    }

    pub(super) fn generator(&self) -> DailyGenerator {
        Arc::clone(&lock(&self.generator))
    }
}

/// A slot's mark, cleared however its walk ends.
struct Making<K: DailyKind> {
    app: Arc<App>,
    slot: Slot,
    _done: watch::Sender<()>,
    kind: PhantomData<K>,
}

impl<K: DailyKind> Drop for Making<K> {
    fn drop(&mut self) {
        lock(&K::slots(&self.app).making).shift_remove(&self.slot);
    }
}

/// R8357001: whether an attempt arriving at `at` is in `day`'s time: before the day ends, or within
/// `DAILY_PUZZLE_GRACE_MS` after.
pub(crate) fn in_time(day: &str, at: i64) -> bool {
    parse_day(day).is_some_and(|start| at < start + MS_PER_DAY + DAILY_PUZZLE_GRACE_MS)
}

/// R8357001: a first daily of `day` (the puzzle's) on the streak: the next day extends it, a later one
/// starts it again, and the last day or an earlier one leaves it.
pub(crate) fn extend_streak(streak: &mut i64, streak_day: &mut Option<String>, day: &str) {
    let Some(start) = parse_day(day) else {
        return;
    };
    match streak_day.as_deref().and_then(parse_day) {
        Some(last) if start <= last => return,
        Some(last) if start == last + MS_PER_DAY => *streak += 1,
        _ => *streak = 1,
    }
    *streak_day = Some(day.to_string());
}

/// R8360000: the streak as `now` reads it: the stored one while its last day is today or yesterday, else 0.
pub(crate) fn standing_streak(streak: i64, streak_day: Option<&str>, now: i64) -> i64 {
    let last = streak_day.and_then(parse_day);
    let today = parse_day(&day_of(now));
    match (last, today) {
        (Some(last), Some(today)) if last + MS_PER_DAY >= today => streak,
        _ => 0,
    }
}

/// What the caller has done with a day's puzzle of one tier.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
enum DailyState {
    Unattempted,
    Failed,
    Solved,
}

/// R8357000: a slot's state over every puzzle it has held: a solve of any stands, else an attempt on the
/// one it holds now failed.
fn state_of(attempts: &[DailyAttempt], tier: Tier, live: Option<&impl DailyRow>) -> DailyState {
    let mut slot = attempts.iter().filter(|attempt| attempt.tier == tier);
    if slot.clone().any(|attempt| attempt.solved) {
        return DailyState::Solved;
    }
    match live {
        Some(row) if slot.any(|attempt| attempt.puzzle_id == row.id()) => DailyState::Failed,
        _ => DailyState::Unattempted,
    }
}

#[derive(Serialize)]
struct DailyEntry<P> {
    tier: Tier,
    /// None while the tier's puzzle is still being made, or on a past day that never had one.
    puzzle: Option<P>,
    state: DailyState,
}

/// `GET /api/puzzles/daily`'s answer: Easy, Medium and Hard, in that order.
#[derive(Serialize)]
struct DailyAnswer<P> {
    day: String,
    puzzles: Vec<DailyEntry<P>>,
}

pub(crate) fn live_of<R: DailyRow>(rows: &[R], tier: Tier) -> Option<&R> {
    rows.iter()
        .find(|row| row.daily_tier() == Some(tier) && row.is_live())
}

/// `GET /api/puzzles/daily?day=` (`active or guest`), R8357000, R8357002: the day's three puzzles, each
/// after the serve check (R9315000), without its solution, and the caller's state on each.
pub async fn get_daily(app: &Arc<App>, req: Req) -> ApiResult {
    ensure_open(app)?;
    answer::<CardDaily>(app, &req).await
}

/// A kind's day, for a route that is open.
pub(crate) async fn answer<K: DailyKind>(app: &Arc<App>, req: &Req) -> ApiResult {
    let today = day_of(now_ms());
    let day = req.query.get("day").cloned().unwrap_or_else(|| today.clone());
    // Both are `YYYY-MM-DD`, which orders as text; a day to come would give its puzzle away.
    if parse_day(&day).is_none() || day > today {
        return Err(bad_request(
            "\"day\" must be a day written YYYY-MM-DD, today or before",
        ));
    }
    let profile_id = req.caller.as_ref().map(|caller| caller.profile.id.clone());
    if profile_id.is_none() {
        guest_allowed(&app.puzzles.guest_serves, req)?;
    }
    let held = K::rows(app, &day).await?;
    let past = day < today;
    if past && held.is_empty() {
        // R8357002: nobody makes a past day, or anyone could have the server generate every date.
        return Err(ApiError::new(
            ApiErrorCode::NotFound,
            "that day had no Daily puzzle",
        ));
    }
    let mut ready = Vec::new();
    let mut missing = Vec::new();
    for tier in DAILY_TIERS {
        let had = held.iter().any(|row| row.daily_tier() == Some(tier));
        let live = match live_of(&held, tier) {
            Some(row) => K::check(app, row).await?,
            None => None,
        };
        match live {
            Some(row) => ready.push(row),
            // A past day is never given a tier it never had.
            None if past && !had => {}
            None => missing.push(tier),
        }
    }
    let waits = start::<K>(app, &day, missing);
    if !waits.is_empty() {
        let _ = tokio::time::timeout(Duration::from_millis(PUZZLE_DAILY_WAIT_MS), settled(waits)).await;
        for row in K::rows(app, &day).await? {
            let tier = row.daily_tier();
            if row.is_live() && !ready.iter().any(|held: &K::Row| held.daily_tier() == tier) {
                ready.push(row);
            }
        }
    }
    let attempts = match &profile_id {
        Some(profile) => K::attempts(app, profile, &day).await?,
        None => Vec::new(),
    };
    let puzzles = DAILY_TIERS
        .into_iter()
        .map(|tier| {
            let live = live_of(&ready, tier);
            if let (Some(profile), Some(row)) = (&profile_id, live) {
                // R8356001: the server's clock times the attempt from here.
                app.puzzles.note_served(profile, row.id(), now_ms());
            }
            DailyEntry {
                tier,
                puzzle: live.map(DailyRow::shown),
                state: state_of(&attempts, tier, live),
            }
        })
        .collect();
    ok_of(&DailyAnswer { day, puzzles })
}

/// R9092000: makes today's missing tiers, never a later day's, and waits for them.
pub(crate) async fn make_today<K: DailyKind>(app: &Arc<App>) {
    let day = day_of(now_ms());
    match K::rows(app, &day).await {
        Ok(rows) => {
            // No serve check: each request runs it before it serves one (R9315000).
            let missing = DAILY_TIERS
                .into_iter()
                .filter(|tier| live_of(&rows, *tier).is_none())
                .collect();
            settled(start::<K>(app, &day, missing)).await;
        }
        Err(error) => log_warn(K::FAILED, json!({ "day": day, "error": error.to_string() })),
    }
}

/// R8357000: spawns a walk for each tier nobody is making, and returns the waits on all. Not `async`, so a
/// caller that stops cancels no walk.
fn start<K: DailyKind>(app: &Arc<App>, day: &str, tiers: Vec<Tier>) -> Vec<watch::Receiver<()>> {
    let mut waits = Vec::new();
    let mut walks = Vec::new();
    for tier in tiers {
        let (wait, walk) = make::<K>(app, day, tier);
        waits.push(wait);
        walks.extend(walk);
    }
    if !walks.is_empty() {
        // Polled in tier order, so the tiers queue for the generator Easy first.
        tokio::spawn(futures_util::future::join_all(walks));
    }
    waits
}

async fn settled(waits: Vec<watch::Receiver<()>>) {
    futures_util::future::join_all(
        waits
            .into_iter()
            .map(|mut done| async move { while done.changed().await.is_ok() {} }),
    )
    .await;
}

/// R8357000: the wait on a slot's puzzle and, when nobody is making it yet, the walk that will.
fn make<K: DailyKind>(
    app: &Arc<App>,
    day: &str,
    tier: Tier,
) -> (
    watch::Receiver<()>,
    Option<impl Future<Output = ()> + Send + use<K>>,
) {
    let slot: Slot = (day.to_string(), tier_text(tier));
    let mut making = lock(&K::slots(app).making);
    if let Some(done) = making.get(&slot) {
        return (done.clone(), None);
    }
    let (sender, done) = watch::channel(());
    making.insert(slot.clone(), done.clone());
    drop(making);
    let mark = Making::<K> {
        app: Arc::clone(app),
        slot,
        _done: sender,
        kind: PhantomData,
    };
    let walk = async move {
        if let Err(error) = walk::<K>(&mark.app, &mark.slot, tier).await {
            log_warn(
                K::FAILED,
                json!({ "day": mark.slot.0, "tier": mark.slot.1, "error": error.to_string() }),
            );
        }
    };
    (done, Some(walk))
}

/// R8357000: walks the slot's stream from where it stands to the first candidate that generates and passes
/// the serve check, and stores it if the slot still holds none, up to `PUZZLE_DAILY_TRIES` candidates.
async fn walk<K: DailyKind>(
    app: &Arc<App>,
    slot: &Slot,
    tier: Tier,
) -> Result<(), crate::db::store::StoreError> {
    let day = slot.0.as_str();
    let day_seed = puzzle_day_seed(day, tier).map_err(crate::db::store::StoreError::from)?;
    let order = K::families(&day_seed, tier);
    let prefix = format!("{day_seed}-");
    for _ in 0..PUZZLE_DAILY_TRIES {
        let permit = app
            .puzzles
            .daily
            .generating
            .acquire()
            .await
            .map_err(|_| crate::db::store::StoreError::from("the daily generator's permit is closed"))?;
        let rows = K::rows(app, day).await?;
        if live_of(&rows, tier).is_some() {
            break;
        }
        // Past every candidate the slot has held: a retired one is never dealt again.
        let after_held = rows
            .iter()
            .filter_map(|row| row.seed().strip_prefix(&prefix)?.parse::<u32>().ok())
            .map(|k| k.saturating_add(1))
            .max()
            .unwrap_or(0);
        let k = lock(&K::slots(app).tried)
            .get(slot)
            .map_or(after_held, |tried| after_held.max(*tried));
        let seed = format!("{prefix}{k}");
        let family = order[k as usize % order.len()];
        let made = K::make(app, &seed, tier, family).await;
        drop(permit);
        let refused = match made {
            Ok(made) => match K::store(app, made, &seed, day, tier).await? {
                Ok(()) => break,
                Err(reason) => reason,
            },
            Err(reason) => reason,
        };
        log_info(
            K::REFUSED,
            json!({ "seed": seed, "family": K::family_name(family), "reason": refused }),
        );
        lock(&K::slots(app).tried).insert(slot.clone(), k.saturating_add(1));
    }
    if live_of(&K::rows(app, day).await?, tier).is_some() {
        lock(&K::slots(app).tried).shift_remove(slot);
    }
    Ok(())
}

/// R8357000: a fresh candidate put through the serve check and stored if absent; the inner `Err` says why
/// the stream goes on to the next.
async fn store_candidate(
    app: &Arc<App>,
    mut puzzle: Puzzle,
    seed: &str,
    day: &str,
    tier: Tier,
) -> StoreResult<Result<(), String>> {
    let final_hash = match serve_check(app, &puzzle).await {
        ServeCheck::Ok { final_hash } => final_hash,
        ServeCheck::Retired { detail, .. } => return Ok(Err(detail)),
    };
    if let Some(solution) = puzzle.solution.as_mut() {
        solution.final_hash = final_hash;
    }
    let row = PuzzleRow {
        kind: PuzzleKind::Daily,
        day: Some(day.to_string()),
        daily_tier: Some(tier),
        ..PuzzleRow::generated(puzzle, seed, now_ms())
    };
    let mut tx = app.db.begin(None).await?;
    let stored = tx.puzzles_insert(&row).await?;
    tx.commit().await?;
    // Not stored: another server filled the slot first, and its puzzle is the day's; or the id is taken.
    if stored || live_of(&CardDaily::rows(app, day).await?, tier).is_some() {
        Ok(Ok(()))
    } else {
        Ok(Err("its id is taken".to_string()))
    }
}
