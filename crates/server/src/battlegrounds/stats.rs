//! `GET /api/battlegrounds/stats?patch=`, people's ranked games by patch (R9259003), and
//! `GET /api/battlegrounds/me/stats?after=`, the caller's own (R9259004). Their shapes and their arithmetic are
//! `jackioh_shared::ranked::battlegrounds_stats`'s.

use std::collections::BTreeMap;
use std::sync::Arc;

use jackioh_run::battlegrounds::BgStatKind;
use jackioh_shared::ranked::battlegrounds_stats::{
    BgHistoryGame, BgMyStatsView, BgStatsPatch, BgStatsRow, BgStatsView, BgTally, best_heroes, patch_order,
    stats_patch,
};
use serde_json::Value;
use tokio::sync::Mutex;

use crate::api::collection::caller_profile;
use crate::api::cursor::{join_parts, split_parts, time_part, uuid_part};
use crate::api::http::{ApiError, ApiResult, Req, bad_request, ok_of};
use crate::api::stats::{cached_ok, public_count};
use crate::app::{App, now_ms};
use crate::battlegrounds::ensure_open;
use crate::battlegrounds::registry::registry;
use crate::battlegrounds::stats_store::{BgHistoryCursor, BgHistoryRow};
use crate::config::{
    BG_HISTORY_PAGE, CARD_STATS_CACHE_TTL_SECONDS, CARD_STATS_MAX_AGE_SECONDS, CARD_STATS_MIN_SAMPLE,
    MS_PER_DAY, MS_PER_SECOND,
};

/// The public answers as they were first asked for, dropped together `CARD_STATS_CACHE_TTL_SECONDS` later. Its
/// lock is held while one is read, so a crowd reads the database once.
#[derive(Default)]
pub struct KeptStats(Mutex<Option<Kept>>);

struct Kept {
    made_at: i64,
    patches: Vec<BgStatsPatch>,
    /// By patch.
    answers: BTreeMap<String, Value>,
}

impl KeptStats {
    /// The next read is of the database.
    pub async fn let_go(&self) {
        *self.0.lock().await = None;
    }
}

/// The patches a reader may ask for, newest first: those with games and the one played now, as many as anyone may
/// read of the card game's (R4677000).
fn listed(mut patches: Vec<BgStatsPatch>, now: &str) -> Vec<BgStatsPatch> {
    if patches.iter().all(|held| held.patch != now) {
        patches.push(BgStatsPatch {
            patch: now.to_string(),
            games: 0,
        });
    }
    patches.sort_by_cached_key(|held| std::cmp::Reverse(patch_order(&held.patch)));
    let versions: Vec<&str> = patches.iter().map(|held| held.patch.as_str()).collect();
    let public = public_count(&versions);
    patches.truncate(public);
    patches
}

pub async fn get_stats(app: &Arc<App>, req: Req) -> ApiResult {
    ensure_open(app)?;
    let held = registry(app);
    let mut kept = held.stats.0.lock().await;
    let now = now_ms();
    let fresh = |kept: &Kept| now - kept.made_at < CARD_STATS_CACHE_TTL_SECONDS * MS_PER_SECOND;
    if !kept.as_ref().is_some_and(fresh) {
        let mut tx = app.db.begin(None).await?;
        let patches = tx.battlegrounds_totals_patches().await?;
        tx.commit().await?;
        *kept = Some(Kept {
            made_at: now,
            patches: listed(patches, stats_patch(&app.catalog.version)),
            answers: BTreeMap::new(),
        });
    }
    let Some(held) = kept.as_mut() else {
        return Err(ApiError::internal("the Battlegrounds statistics were not kept"));
    };
    let patch = match req.query.get("patch") {
        // The newest with a game, so a new patch does not open on an empty page.
        None => held
            .patches
            .iter()
            .find(|one| one.games > 0)
            .or(held.patches.first())
            .map(|one| one.patch.clone())
            .unwrap_or_default(),
        Some(patch) if held.patches.iter().any(|one| one.patch == *patch) => patch.clone(),
        Some(_) => {
            return Err(bad_request(
                "\"patch\" must be one of the patches this route answers",
            ));
        }
    };
    let answer = match held.answers.get(&patch) {
        Some(answer) => answer.clone(),
        None => {
            let answer = answer_of(app, &patch, &held.patches).await?;
            held.answers.insert(patch, answer.clone());
            answer
        }
    };
    // Until a first game there is nothing worth keeping, and a page of nothing is cheap.
    if held.patches.iter().all(|one| one.games == 0) {
        *kept = None;
    }
    Ok(cached_ok(answer, CARD_STATS_MAX_AGE_SECONDS))
}

async fn answer_of(app: &App, patch: &str, patches: &[BgStatsPatch]) -> Result<Value, ApiError> {
    let mut tx = app.db.begin(None).await?;
    let totals = tx.battlegrounds_totals(patch).await?;
    tx.commit().await?;
    let view = BgStatsView {
        patch: patch.to_string(),
        patches: patches.to_vec(),
        games: totals
            .iter()
            .filter(|row| row.kind == BgStatKind::Hero)
            .map(|row| row.tally.games)
            .sum(),
        min_games: CARD_STATS_MIN_SAMPLE,
        rows: totals.into_iter().map(BgStatsRow::of).collect(),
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
