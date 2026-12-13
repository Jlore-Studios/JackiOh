//! R6027000: finished Dungeon runs and Infinite Assault attempts, counted per day (#6027, migration 0108).
//!
//! ```text
//!   POST /api/runs/finished  <- { mode: "dungeon" | "assault", floor, won, catalog }  -> 204
//! ```
//!
//! Both modes play wholly in the browser, so this is the only thing the server learns of them: a signed-in
//! tab whose social socket is open sends one request when a run ends, and the server adds one to the row of
//! (UTC day, mode, floor, won or lost, catalog) in `public.run_daily`. It keeps no row per run and no
//! account, deck, seed or time. The floor is the map row a Dungeon run ended on, from 1 as the map counts
//! (0 before its first step), up to `RUN_MAP_ROWS`, or the level an Assault attempt ended on, 1 to
//! `ASSAULT_LEVELS`; the catalog must be the server's own (409 `update_required` otherwise), so no client
//! names a row's key the server did not know. The tab sends it only while the server is awake for it, so
//! the counts are a floor (`apps/web/src/net/runCounts.ts`).
//!
//! One account may report `RUN_FINISHES_PER_HOUR` an hour (R6910000), a limiter in memory that stores nothing.
//!
//! The store: `Tx::runs_daily_count` and `Tx::runs_daily_list`, over Postgres (`pg`) or the in-memory fake
//! (`fake`, whose rows are `FakeTables::runs`), the shape `economy::store`'s practice claim counts take.

use std::sync::Arc;

use jackioh_run::config::{ASSAULT_LEVELS, RUN_MAP_ROWS};
use serde::Serialize;
use serde_json::Value;

use crate::admin::daily::day_of;
use crate::api::http::{
    ApiError, ApiErrorCode, ApiResult, Req, account_key, bad_request, caller_of, rate_limited,
};
use crate::app::{App, now_ms};
use crate::db::store::{StoreResult, Tx};
use crate::social::no_content;

const STALE_CATALOG_MESSAGE: &str = "the cards changed; reload the page";

/// The two modes a finished run is counted under (migration 0108's `run_daily_mode_check`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunMode {
    Dungeon,
    Assault,
}

impl RunMode {
    pub fn name(self) -> &'static str {
        match self {
            RunMode::Dungeon => "dungeon",
            RunMode::Assault => "assault",
        }
    }

    fn parse(text: &str) -> Option<RunMode> {
        match text {
            "dungeon" => Some(RunMode::Dungeon),
            "assault" => Some(RunMode::Assault),
            _ => None,
        }
    }

    /// The floors a run of the mode can end on.
    fn floors(self) -> std::ops::RangeInclusive<i64> {
        match self {
            RunMode::Dungeon => 0..=i64::try_from(RUN_MAP_ROWS).unwrap_or(i64::MAX),
            RunMode::Assault => 1..=i64::from(ASSAULT_LEVELS),
        }
    }
}

/// One finished run, as the store counts it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunFinish {
    pub mode: RunMode,
    pub floor: i16,
    pub won: bool,
    pub catalog: String,
}

/// One row of `public.run_daily`: how many runs ended so on a UTC day (`YYYY-MM-DD`).
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RunDailyCount {
    pub day: String,
    pub mode: String,
    pub floor: i16,
    pub won: bool,
    pub catalog: String,
    pub count: i64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RunTables {
    /// One per (day, mode, floor, won, catalog).
    pub daily: Vec<RunDailyCount>,
}

/// The body's run, or why it is refused; `catalog` is the server's own version.
pub fn read_finish(body: &Value, catalog: &str) -> Result<RunFinish, ApiError> {
    let mode = body
        .get("mode")
        .and_then(Value::as_str)
        .and_then(RunMode::parse)
        .ok_or_else(|| bad_request("\"mode\" must be \"dungeon\" or \"assault\""))?;
    let floors = mode.floors();
    let floor = body
        .get("floor")
        .and_then(Value::as_i64)
        .filter(|floor| floors.contains(floor))
        .and_then(|floor| i16::try_from(floor).ok())
        .ok_or_else(|| {
            bad_request(format!(
                "\"floor\" must be a whole number from {} to {}",
                floors.start(),
                floors.end()
            ))
        })?;
    let won = body
        .get("won")
        .and_then(Value::as_bool)
        .ok_or_else(|| bad_request("\"won\" must be true or false"))?;
    match body.get("catalog").and_then(Value::as_str) {
        Some(sent) if sent == catalog => {}
        Some(_) => return Err(ApiError::new(ApiErrorCode::UpdateRequired, STALE_CATALOG_MESSAGE)),
        None => return Err(bad_request("\"catalog\" must be a string")),
    }
    Ok(RunFinish {
        mode,
        floor,
        won,
        catalog: catalog.to_string(),
    })
}

/// `POST /api/runs/finished` (`active`): 204 once the day's row holds one more.
pub async fn post_finished(app: &Arc<App>, req: Req) -> ApiResult {
    let caller = caller_of(&req)?;
    // R6910000: counted on every attempt, before the body is read, in memory only: no row names the account.
    let key = account_key(&caller.profile.id);
    let now = now_ms();
    if !app.social.run_finishes.allow(&key, now) {
        return Err(rate_limited(
            "too many finished runs; try again later",
            app.social.run_finishes.retry_after_ms(&key, now),
        ));
    }
    let finish = read_finish(&req.body, &app.catalog.version)?;
    // No profile's row: the count is no one's, so it runs as no subject.
    let mut tx = app.db.begin(None).await?;
    tx.runs_daily_count(&finish, now).await?;
    tx.commit().await?;
    Ok(no_content())
}

macro_rules! runs_dispatch {
    ($self:ident, $name:ident ( $($arg:expr),* $(,)? )) => {
        match $self {
            Tx::Pg(t) => pg::$name(t, $($arg),*).await,
            Tx::Fake(f) => fake::$name(f, $($arg),*),
        }
    };
}

impl Tx<'_> {
    /// R6027000: adds one to the row of `finish` on the UTC day of `at`.
    pub async fn runs_daily_count(&mut self, finish: &RunFinish, at: i64) -> StoreResult<()> {
        runs_dispatch!(self, daily_count(finish, at))
    }

    /// Every day's counts, oldest day first, then by mode, floor, outcome and catalog: what #6026's
    /// `admin_daily` reads.
    pub async fn runs_daily_list(&mut self) -> StoreResult<Vec<RunDailyCount>> {
        runs_dispatch!(self, daily_list())
    }
}

mod pg {
    use sqlx::Row;

    use super::{RunDailyCount, RunFinish, day_of};
    use crate::db::pg::{PgTx, run_as};
    use crate::db::store::StoreError;

    pub async fn daily_count(t: &mut PgTx<'_>, finish: &RunFinish, at: i64) -> Result<(), StoreError> {
        run_as(t, None).await?;
        sqlx::query(
            "insert into public.run_daily as counts (day, mode, floor, won, catalog, count)
             values ($1::date, $2::text, $3, $4, $5, 1)
             on conflict (day, mode, floor, won, catalog) do update set count = counts.count + 1",
        )
        .bind(day_of(at))
        .bind(finish.mode.name())
        .bind(finish.floor)
        .bind(finish.won)
        .bind(&finish.catalog)
        .execute(&mut **t)
        .await?;
        Ok(())
    }

    /// The day reads back through `to_char`, since `date::text` follows the session's DateStyle.
    pub async fn daily_list(t: &mut PgTx<'_>) -> Result<Vec<RunDailyCount>, StoreError> {
        run_as(t, None).await?;
        let rows = sqlx::query(
            "select to_char(day, 'YYYY-MM-DD') as day, mode, floor, won, catalog, count
               from public.run_daily
              order by day, mode collate \"C\", floor, won, catalog collate \"C\"",
        )
        .fetch_all(&mut **t)
        .await?;
        rows.iter()
            .map(|row| -> Result<RunDailyCount, StoreError> {
                Ok(RunDailyCount {
                    day: row.try_get("day")?,
                    mode: row.try_get("mode")?,
                    floor: row.try_get("floor")?,
                    won: row.try_get("won")?,
                    catalog: row.try_get("catalog")?,
                    count: row.try_get("count")?,
                })
            })
            .collect()
    }
}

mod fake {
    use super::{RunDailyCount, RunFinish, RunTables, day_of};
    use crate::db::fake::FakeTx;
    use crate::db::store::StoreError;

    fn call<'t>(f: &'t mut FakeTx<'_>, method: &str) -> Result<&'t mut RunTables, StoreError> {
        crate::db::fake::call(f, method)?;
        Ok(&mut f.tables().runs)
    }

    pub fn daily_count(f: &mut FakeTx<'_>, finish: &RunFinish, at: i64) -> Result<(), StoreError> {
        let tables = call(f, "runs.daily.count")?;
        let day = day_of(at);
        let mode = finish.mode.name();
        let same = |row: &&mut RunDailyCount| {
            row.day == day
                && row.mode == mode
                && row.floor == finish.floor
                && row.won == finish.won
                && row.catalog == finish.catalog
        };
        match tables.daily.iter_mut().find(same) {
            Some(row) => row.count += 1,
            None => tables.daily.push(RunDailyCount {
                day,
                mode: mode.to_string(),
                floor: finish.floor,
                won: finish.won,
                catalog: finish.catalog.clone(),
                count: 1,
            }),
        }
        Ok(())
    }

    pub fn daily_list(f: &mut FakeTx<'_>) -> Result<Vec<RunDailyCount>, StoreError> {
        let mut rows = call(f, "runs.daily.list")?.daily.clone();
        rows.sort_by(|a, b| {
            (&a.day, &a.mode, a.floor, a.won, &a.catalog).cmp(&(&b.day, &b.mode, b.floor, b.won, &b.catalog))
        });
        Ok(rows)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const CATALOG: &str = "v1";

    #[test]
    fn r6027000_a_body_names_its_mode_floor_outcome_and_the_servers_catalog() {
        let ok = read_finish(
            &json!({ "mode": "dungeon", "floor": 0, "won": false, "catalog": CATALOG }),
            CATALOG,
        );
        assert_eq!(
            ok.ok(),
            Some(RunFinish {
                mode: RunMode::Dungeon,
                floor: 0,
                won: false,
                catalog: CATALOG.to_string()
            })
        );
        let top = i64::try_from(RUN_MAP_ROWS).unwrap_or(i64::MAX);
        let refused = [
            json!({ "mode": "practice", "floor": 1, "won": true, "catalog": CATALOG }),
            json!({ "mode": "dungeon", "floor": top + 1, "won": true, "catalog": CATALOG }),
            json!({ "mode": "dungeon", "floor": -1, "won": true, "catalog": CATALOG }),
            json!({ "mode": "assault", "floor": 0, "won": true, "catalog": CATALOG }),
            json!({ "mode": "assault", "floor": i64::from(ASSAULT_LEVELS) + 1, "won": true, "catalog": CATALOG }),
            json!({ "mode": "assault", "floor": 1, "won": "yes", "catalog": CATALOG }),
            json!({ "mode": "assault", "floor": 1, "won": true }),
        ];
        for body in refused {
            let error = read_finish(&body, CATALOG).err();
            assert_eq!(error.map(|e| e.code), Some(ApiErrorCode::BadRequest), "{body}");
        }
        let stale = read_finish(
            &json!({ "mode": "assault", "floor": 1, "won": true, "catalog": "v0" }),
            CATALOG,
        );
        assert_eq!(stale.err().map(|e| e.code), Some(ApiErrorCode::UpdateRequired));
    }
}
