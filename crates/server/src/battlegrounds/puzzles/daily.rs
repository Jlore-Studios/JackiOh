//! R9973000: the Daily of Battlegrounds puzzles, three a day by §17.10's rules (`puzzles::daily`) from this mode's
//! generator and tables.

use std::sync::Arc;

use jackioh_run::battlegrounds::BgGenerated;
use jackioh_run::puzzle::Tier;

use super::{BgPuzzleRow, BgPuzzleShown, check_stored, ensure_open, pool, unsolved};
use crate::api::http::{ApiError, ApiResult, Req};
use crate::app::{App, now_ms};
use crate::db::store::StoreResult;
use crate::puzzles::DailyAttempt;
use crate::puzzles::daily::{DailyKind, DailyRow, Slots, answer, live_of};

impl DailyRow for BgPuzzleRow {
    type Shown = BgPuzzleShown;

    fn id(&self) -> &str {
        &self.id
    }

    fn seed(&self) -> &str {
        &self.seed
    }

    fn daily_tier(&self) -> Option<Tier> {
        self.day.as_ref().map(|_| self.tier)
    }

    fn is_live(&self) -> bool {
        self.retired_at.is_none()
    }

    fn shown(&self) -> BgPuzzleShown {
        BgPuzzleRow::shown(self)
    }
}

pub(crate) struct BgDaily;

impl DailyKind for BgDaily {
    type Row = BgPuzzleRow;
    /// The generator deals the goal itself.
    type Family = ();
    type Made = BgGenerated;
    const FAILED: &'static str = "battlegrounds.puzzles.daily.failed";
    const REFUSED: &'static str = "battlegrounds.puzzles.daily.refused";

    fn slots(app: &App) -> &Slots {
        &app.bg_puzzles.slots
    }

    fn families(_day_seed: &str, _tier: Tier) -> Vec<()> {
        vec![()]
    }

    fn family_name(_family: ()) -> Option<&'static str> {
        None
    }

    async fn rows(app: &Arc<App>, day: &str) -> StoreResult<Vec<BgPuzzleRow>> {
        let mut tx = app.db.begin(None).await?;
        let rows = tx.bg_puzzles_of_day(day).await?;
        tx.commit().await?;
        Ok(rows)
    }

    async fn attempts(app: &Arc<App>, profile_id: &str, day: &str) -> StoreResult<Vec<DailyAttempt>> {
        let mut tx = app.db.begin(None).await?;
        let attempts = tx.bg_puzzle_dailies_of(profile_id, day).await?;
        tx.commit().await?;
        Ok(attempts)
    }

    async fn check(app: &Arc<App>, row: &BgPuzzleRow) -> Result<Option<BgPuzzleRow>, ApiError> {
        Ok(check_stored(app, row.clone()).await?)
    }

    async fn make(app: &Arc<App>, seed: &str, tier: Tier, _family: ()) -> Result<BgGenerated, String> {
        pool::generate(app, seed, tier).await
    }

    async fn store(
        app: &Arc<App>,
        made: BgGenerated,
        seed: &str,
        day: &str,
        tier: Tier,
    ) -> StoreResult<Result<(), String>> {
        let row = BgPuzzleRow {
            day: Some(day.to_string()),
            ..BgPuzzleRow::generated(made, seed, now_ms())
        };
        if let Some(detail) = unsolved(app, &row).await {
            return Ok(Err(detail));
        }
        let mut tx = app.db.begin(None).await?;
        let stored = tx.bg_puzzles_insert(&row).await?;
        tx.commit().await?;
        // Not stored: another server filled the slot first, and its puzzle is the day's.
        Ok(
            if stored || live_of(&Self::rows(app, day).await?, tier).is_some() {
                Ok(())
            } else {
                Err("it was not stored".to_string())
            },
        )
    }
}

/// `GET /api/battlegrounds/puzzles/daily?day=` (`active or guest`).
pub async fn get_daily(app: &Arc<App>, req: Req) -> ApiResult {
    ensure_open(app)?;
    answer::<BgDaily>(app, &req).await
}
