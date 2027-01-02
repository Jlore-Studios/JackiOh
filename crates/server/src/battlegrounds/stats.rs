//! `GET /api/battlegrounds/stats?patch=`, people's ranked games by patch (R9259003), and
//! `GET /api/battlegrounds/me/stats?after=`, the caller's own (R9259004). Their shapes and their arithmetic are
//! `jackioh_shared::ranked::battlegrounds_stats`'s.

use std::collections::BTreeMap;
use std::sync::Arc;

use jackioh_shared::ranked::battlegrounds_stats::{
    BgHistoryGame, BgMyStatsView, BgStatsRow, BgStatsView, BgTally, best_heroes, patch_order, stats_patch,
};
use serde_json::Value;

use crate::api::collection::caller_profile;
use crate::api::cursor::{join_parts, split_parts, time_part, uuid_part};
use crate::api::http::{ApiError, ApiResult, Req, bad_request, ok_of};
use crate::api::stats::{cached_ok, public_count};
use crate::app::{App, now_ms};
use crate::auth::Flights;
use crate::battlegrounds::ensure_open;
use crate::battlegrounds::registry::registry;
use crate::battlegrounds::stats_store::{BgHistoryCursor, BgHistoryRow};
use crate::config::{
    BG_HISTORY_PAGE, CARD_STATS_CACHE_TTL_SECONDS, CARD_STATS_MAX_AGE_SECONDS, CARD_STATS_MIN_SAMPLE,
    MS_PER_DAY, MS_PER_SECOND,
};

/// The public answers as they were first asked for, dropped together `CARD_STATS_CACHE_TTL_SECONDS` later.
/// Requests that arrive together share the build in flight, the way the leaderboard does: the lock is only
/// ever held for the look and the keep, never across I/O.
pub struct KeptStats {
    kept: std::sync::Mutex<KeptInner>,
    /// By the generation the build set out in plus the raw `patch` query (`None` for none), so one patch's
    /// readers share one build and never read another patch's answer.
    flights: Flights<(u64, Option<String>), Result<Value, ApiError>>,
}

struct Kept {
    made_at: i64,
    opens_on: Option<String>,
    patches: Vec<String>,
    /// By patch.
    answers: BTreeMap<String, Value>,
}

#[derive(Default)]
struct KeptInner {
    /// How often the kept answers have been dropped: a build that set out before the latest drop is not kept.
    generation: u64,
    kept: Option<Kept>,
}

impl Default for KeptStats {
    fn default() -> KeptStats {
        KeptStats {
            kept: std::sync::Mutex::new(KeptInner::default()),
            flights: Flights::new(),
        }
    }
}

/// What the kept answers say about one request, decided under the lock alone.
enum Look {
    /// The kept answer.
    Hit(Value),
    /// The patch is not one the kept list answers.
    Unknown,
    /// The kept list is fresh but holds no answer for `patch` yet: build it from `patches`.
    Build { patches: Vec<String>, patch: String },
    /// Nothing is kept, or it lapsed: load the list first, then build.
    Cold,
}

impl KeptStats {
    /// The next read is of the database; a build in flight is still answered, but not kept.
    pub fn let_go(&self) {
        let mut inner = self.kept.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        inner.generation += 1;
        inner.kept = None;
    }

    fn look(&self, patch: Option<&str>, now: i64) -> (u64, Look) {
        let mut inner = self.kept.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let fresh = inner
            .kept
            .as_ref()
            .is_some_and(|kept| now - kept.made_at < CARD_STATS_CACHE_TTL_SECONDS * MS_PER_SECOND);
        if !fresh {
            if inner.kept.is_some() {
                // Lapsed: nobody new joins the build that read it, and its landing is not kept.
                inner.generation += 1;
                inner.kept = None;
            }
            return (inner.generation, Look::Cold);
        }
        let generation = inner.generation;
        let kept = inner.kept.as_ref().expect("fresh answers are kept");
        match resolve_patch(patch, kept.opens_on.as_ref(), &kept.patches) {
            None => (generation, Look::Unknown),
            Some(resolved) => match kept.answers.get(&resolved) {
                Some(answer) => (generation, Look::Hit(answer.clone())),
                None => (
                    generation,
                    Look::Build {
                        patches: kept.patches.clone(),
                        patch: resolved,
                    },
                ),
            },
        }
    }

    /// Keeps a loaded list, unless the kept answers were dropped since `generation`: answers what is kept,
    /// so concurrent builds never strand one another's. An empty page is never kept. What to build from.
    fn keep_list(
        &self,
        generation: u64,
        made_at: i64,
        opens_on: Option<String>,
        patches: Vec<String>,
    ) -> (Option<String>, Vec<String>) {
        let mut inner = self.kept.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if inner.generation == generation && opens_on.is_some() && inner.kept.is_none() {
            inner.kept = Some(Kept {
                made_at,
                opens_on: opens_on.clone(),
                patches: patches.clone(),
                answers: BTreeMap::new(),
            });
        }
        match inner.kept.as_ref() {
            Some(kept) => (kept.opens_on.clone(), kept.patches.clone()),
            None => (opens_on, patches),
        }
    }

    /// Keeps a built answer, unless the kept answers were dropped since `generation`. An empty page keeps
    /// nothing: until there is something to show there is nothing worth keeping.
    fn keep_answer(&self, generation: u64, patch: &str, answer: Value) {
        let mut inner = self.kept.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if inner.generation != generation {
            return;
        }
        if inner.kept.as_ref().is_some_and(|kept| kept.opens_on.is_none()) {
            inner.kept = None;
            return;
        }
        if let Some(kept) = inner.kept.as_mut() {
            kept.answers.insert(patch.to_string(), answer);
        }
    }
}

/// The patch `patch` asks for of `patches`, opening on `opens_on`, or None for one the list does not answer.
fn resolve_patch(patch: Option<&str>, opens_on: Option<&String>, patches: &[String]) -> Option<String> {
    match patch {
        None => Some(opens_on.cloned().or(patches.first().cloned()).unwrap_or_default()),
        Some(patch) if patches.iter().any(|held| held == patch) => Some(patch.to_string()),
        Some(_) => None,
    }
}

/// The refusal for a patch no kept list answers.
fn unknown_patch() -> ApiError {
    bad_request("\"patch\" must be one of the patches this route answers")
}

/// The patches a reader may ask for, newest first: `shown` and the one played `now`, as many as anyone may read of the
/// card game's (R4677000).
fn listed(shown: &[String], now: &str) -> Vec<String> {
    let mut patches = shown.to_vec();
    if patches.iter().all(|held| held != now) {
        patches.push(now.to_string());
    }
    patches.sort_by_cached_key(|held| std::cmp::Reverse(patch_order(held)));
    let public = public_count(&patches.iter().map(String::as_str).collect::<Vec<_>>());
    patches.truncate(public);
    patches
}

pub async fn get_stats(app: &Arc<App>, req: Req) -> ApiResult {
    ensure_open(app)?;
    let held = registry(app);
    let patch = req.query.get("patch").cloned();
    let (generation, look) = held.stats.look(patch.as_deref(), now_ms());
    match look {
        Look::Hit(answer) => Ok(cached_ok(answer, CARD_STATS_MAX_AGE_SECONDS)),
        Look::Unknown => Err(unknown_patch()),
        Look::Build { .. } | Look::Cold => {
            let answer = held
                .stats
                .flights
                .run((generation, patch.clone()), || async {
                    // The build before this one may have landed since the look above.
                    match held.stats.look(patch.as_deref(), now_ms()) {
                        (_, Look::Hit(answer)) => Ok(answer),
                        (_, Look::Unknown) => Err(unknown_patch()),
                        (generation, Look::Build { patches, patch }) => {
                            let answer = answer_of(app, &patch, &patches).await?;
                            held.stats.keep_answer(generation, &patch, answer.clone());
                            Ok(answer)
                        }
                        (generation, Look::Cold) => {
                            // The window starts before the read, so a slow one keeps no answers longer.
                            let made_at = now_ms();
                            let mut tx = app.db.begin(None).await?;
                            let shown = tx.battlegrounds_published_patches().await?;
                            tx.commit().await?;
                            let patches = listed(&shown, stats_patch(&app.catalog.version));
                            // The newest that shows anything, so a new patch does not open on an empty page.
                            let opens_on = patches.iter().find(|patch| shown.contains(patch)).cloned();
                            // A concurrent build may have landed since: build from what is kept, and keep the
                            // list even when this request asks for no patch it answers.
                            let (opens_on, patches) =
                                held.stats.keep_list(generation, made_at, opens_on, patches);
                            let patch = resolve_patch(patch.as_deref(), opens_on.as_ref(), &patches)
                                .ok_or_else(unknown_patch)?;
                            let answer = answer_of(app, &patch, &patches).await?;
                            held.stats.keep_answer(generation, &patch, answer.clone());
                            Ok(answer)
                        }
                    }
                })
                .await?;
            Ok(cached_ok(answer, CARD_STATS_MAX_AGE_SECONDS))
        }
    }
}

/// R9259003: from what is published and never from the totals themselves.
async fn answer_of(app: &App, patch: &str, patches: &[String]) -> Result<Value, ApiError> {
    let mut tx = app.db.begin(None).await?;
    let shown = tx.battlegrounds_published(patch).await?;
    tx.commit().await?;
    let view = BgStatsView {
        patch: patch.to_string(),
        patches: patches.to_vec(),
        min_games: CARD_STATS_MIN_SAMPLE,
        rows: shown.into_iter().map(BgStatsRow::of).collect(),
    };
    serde_json::to_value(&view).map_err(|error| ApiError::internal(error.to_string()))
}

/// `<endedAt>_<gameId>`.
fn cursor_text(cursor: &BgHistoryCursor) -> String {
    join_parts(&[&cursor.ended_at, &cursor.game_id])
}

/// A cursor exactly as a page wrote it, or None.
fn parse_cursor(text: &str) -> Option<BgHistoryCursor> {
    let [ended_at, game_id] = split_parts::<2>(text)?;
    let cursor = BgHistoryCursor {
        ended_at: time_part(ended_at, now_ms(), MS_PER_DAY)?,
        game_id: uuid_part(game_id)?,
    };
    (cursor_text(&cursor) == text).then_some(cursor)
}

fn shown(row: BgHistoryRow) -> BgHistoryGame {
    BgHistoryGame {
        game_id: row.game_id,
        ended_at: row.ended_at,
        patch: row.patch,
        place: row.place,
        hero: row.hero,
        finish: row.finish,
        rating_before: row.rated.map(|(before, _)| before.round() as i64),
        rating_after: row.rated.map(|(_, after)| after.round() as i64),
    }
}

pub async fn get_my_stats(app: &Arc<App>, req: Req) -> ApiResult {
    ensure_open(app)?;
    let caller = caller_profile(&req)?;
    let after = match req.query.get("after") {
        None => None,
        Some(text) => Some(
            parse_cursor(text)
                .ok_or_else(|| bad_request("\"after\" must be the nextAfter a page answered"))?,
        ),
    };
    let mut tx = app.db.begin(Some(&caller.id)).await?;
    let heroes = tx.battlegrounds_player_heroes(&caller.id).await?;
    let mut page = tx
        .battlegrounds_history(&caller.id, after.as_ref(), BG_HISTORY_PAGE + 1)
        .await?;
    tx.commit().await?;
    let more = page.len() > BG_HISTORY_PAGE;
    page.truncate(BG_HISTORY_PAGE);
    let next_after = page.last().filter(|_| more).map(|last| {
        cursor_text(&BgHistoryCursor {
            ended_at: last.ended_at,
            game_id: last.game_id.clone(),
        })
    });
    let mut total = BgTally::default();
    for row in &heroes {
        total.add(row.tally);
    }
    ok_of(&BgMyStatsView {
        total: total.figures(1),
        heroes: best_heroes(
            heroes
                .into_iter()
                .filter_map(|row| Some((row.hero?, row.tally)))
                .collect(),
        ),
        history: page.into_iter().map(shown).collect(),
        next_after,
    })
}
