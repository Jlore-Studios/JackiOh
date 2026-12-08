//! Friends' dungeon runs' store (SPEC §15.14; migration 0108; R6063300): `public.run_shares` and
//! `public.run_share_fights` over Postgres (`pg`) or the in-memory fake (`fake`, whose rows are
//! `FakeTables::runs`).
//!
//! Same shape as `notifications::store`: each store method is a `Tx` method `runs_<verb>` dispatching to
//! `pg::<name>` or `fake::<name>`, in the caller's transaction. Times are epoch milliseconds. The server
//! folds nothing: a run's file and a fight's replay input are kept as their owner sent them.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::db::store::{StoreResult, Tx};

/// R6063300: what a friend's list shows of a run, as its owner's own fold read it: the row reached, the
/// health, the score, the curse points, the phase it stands in (`map`, `fight`, `won`, `dead`, …) and the
/// enemy it faces in a fight.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RunShareSummary {
    pub row_reached: u32,
    pub hp: u32,
    pub max_hp: u32,
    pub score: u32,
    pub curse_points: u32,
    pub phase: String,
    pub enemy: Option<String>,
}

/// R6063300: one kept run (`public.run_shares`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RunShare {
    pub profile_id: String,
    /// The id the owner's client minted for the run.
    pub run_id: String,
    pub seed: String,
    pub daily: bool,
    /// The catalog version the run started on (§15.2); null for a run kept before versions were.
    pub catalog: Option<String>,
    pub started_at: i64,
    /// When the server last wrote it.
    pub updated_at: i64,
    pub finished: bool,
    pub summary: RunShareSummary,
    /// §15.2's `RunFile`, as the owner sent it.
    pub file: Value,
}

/// R6063302: a kept run as a friend's list shows it: no file, and how many fights hold a replay.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RunShareListing {
    pub profile_id: String,
    pub run_id: String,
    pub seed: String,
    pub daily: bool,
    pub catalog: Option<String>,
    pub started_at: i64,
    pub updated_at: i64,
    pub finished: bool,
    pub summary: RunShareSummary,
    pub fights: i64,
}

/// R6063300: one finished fight's replay input of a kept run (`public.run_share_fights`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RunShareFight {
    pub profile_id: String,
    pub run_id: String,
    /// Its number in the run, from 0.
    pub fight: i64,
    pub replay: Value,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RunShareTables {
    pub runs: Vec<RunShare>,
    pub fights: Vec<RunShareFight>,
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
    /// R6063300: writes `run` whole over the held row of its owner and id, or adds it. Its fights stay.
    pub async fn runs_put(&mut self, run: &RunShare) -> StoreResult<()> {
        runs_dispatch!(self, put(run))
    }

    /// R6063300: keeps `profile_id`'s newest unfinished run and its newest `kept` finished ones, newest by
    /// `updated_at` (the run id breaking a tie), and deletes the rest with their fights; answers how many
    /// runs went.
    pub async fn runs_prune(&mut self, profile_id: &str, kept: i64) -> StoreResult<i64> {
        runs_dispatch!(self, prune(profile_id, kept))
    }

    /// R6063300: writes fight `fight`'s replay input of a held run over any held one; false, writing
    /// nothing, when the owner holds no run of that id.
    pub async fn runs_fight_put(
        &mut self,
        profile_id: &str,
        run_id: &str,
        fight: i64,
        replay: &Value,
    ) -> StoreResult<bool> {
        runs_dispatch!(self, fight_put(profile_id, run_id, fight, replay))
    }

    /// R6063303: deletes every run `profile_id` holds, with their fights; answers how many runs went.
    pub async fn runs_clear(&mut self, profile_id: &str) -> StoreResult<i64> {
        runs_dispatch!(self, clear(profile_id))
    }

    /// R6063302: the runs of `reader`'s friends, neither blocking the other, newest upload first (owner and
    /// run id breaking a tie), at most `limit`.
    pub async fn runs_of_friends(&mut self, reader: &str, limit: i64) -> StoreResult<Vec<RunShareListing>> {
        runs_dispatch!(self, of_friends(reader, limit))
    }

    /// R6063302: one held run, or none.
    pub async fn runs_get(&mut self, profile_id: &str, run_id: &str) -> StoreResult<Option<RunShare>> {
        runs_dispatch!(self, get(profile_id, run_id))
    }

    /// R6063302: a held run's fights, by number.
    pub async fn runs_fights(&mut self, profile_id: &str, run_id: &str) -> StoreResult<Vec<RunShareFight>> {
        runs_dispatch!(self, fights(profile_id, run_id))
    }

    /// R6063300: deletes every run last written before `before`, with its fights; answers how many runs went.
    pub async fn runs_purge(&mut self, before: i64) -> StoreResult<i64> {
        runs_dispatch!(self, purge(before))
    }
}

/// Migration 0108: a deleted profile takes its runs and their fights.
pub fn remove_run_rows(tables: &mut RunShareTables, profile_id: &str) {
    tables.runs.retain(|run| run.profile_id != profile_id);
    tables.fights.retain(|fight| fight.profile_id != profile_id);
}

/// R6063300: which of one owner's runs a prune keeps: the newest unfinished and the newest `kept` finished,
/// newest by `updated_at`, the run id breaking a tie. `runs` is any owner's rows; answers the kept ids.
fn kept_ids<'a>(runs: impl Iterator<Item = &'a RunShare>, kept: i64) -> Vec<String> {
    let mut mine: Vec<&RunShare> = runs.collect();
    mine.sort_by(|a, b| (b.updated_at, &b.run_id).cmp(&(a.updated_at, &a.run_id)));
    let current = mine
        .iter()
        .find(|run| !run.finished)
        .map(|run| run.run_id.clone());
    let finished = mine
        .iter()
        .filter(|run| run.finished)
        .take(usize::try_from(kept).unwrap_or(0))
        .map(|run| run.run_id.clone());
    current.into_iter().chain(finished).collect()
}

mod pg {
    use serde_json::Value;
    use sqlx::Row;
    use sqlx::postgres::PgRow;

    use super::{RunShare, RunShareFight, RunShareListing, RunShareSummary};
    use crate::auth::is_uuid;
    // Every method re-stamps its session subject first (`run_as`).
    use crate::db::pg::{PgTx, json, run_as, uuid_text};
    use crate::db::store::StoreError;

    macro_rules! run_columns {
        () => {
            "r.profile_id, r.run_id, r.seed, r.daily, r.catalog, r.started_at, r.updated_at, r.finished, r.summary"
        };
    }

    fn summary_of(row: &PgRow) -> Result<RunShareSummary, StoreError> {
        Ok(serde_json::from_value(row.try_get::<Value, _>("summary")?)?)
    }

    fn listing_of(row: &PgRow) -> Result<RunShareListing, StoreError> {
        Ok(RunShareListing {
            profile_id: uuid_text(row, "profile_id")?,
            run_id: row.try_get("run_id")?,
            seed: row.try_get("seed")?,
            daily: row.try_get("daily")?,
            catalog: row.try_get("catalog")?,
            started_at: row.try_get("started_at")?,
            updated_at: row.try_get("updated_at")?,
            finished: row.try_get("finished")?,
            summary: summary_of(row)?,
            fights: row.try_get("fights")?,
        })
    }

    pub async fn put(t: &mut PgTx<'_>, run: &RunShare) -> Result<(), StoreError> {
        if !is_uuid(&run.profile_id) {
            return Err(StoreError::from(format!(
                "a run share names a profile id that is not a UUID: {}",
                run.profile_id
            )));
        }
        run_as(t, Some(&run.profile_id)).await?;
        sqlx::query(
            "insert into public.run_shares
               (profile_id, run_id, seed, daily, catalog, started_at, updated_at, finished, summary, file)
             values ($1::uuid, $2::text, $3::text, $4::boolean, $5::text, $6::bigint, $7::bigint, $8::boolean,
                     $9::jsonb, $10::jsonb)
             on conflict (profile_id, run_id) do update
               set seed = excluded.seed, daily = excluded.daily, catalog = excluded.catalog,
                   started_at = excluded.started_at, updated_at = excluded.updated_at,
                   finished = excluded.finished, summary = excluded.summary, file = excluded.file",
        )
        .bind(run.profile_id.as_str())
        .bind(run.run_id.as_str())
        .bind(run.seed.as_str())
        .bind(run.daily)
        .bind(run.catalog.as_deref())
        .bind(run.started_at)
        .bind(run.updated_at)
        .bind(run.finished)
        .bind(json(&run.summary)?)
        .bind(json(&run.file)?)
        .execute(&mut **t)
        .await?;
        Ok(())
    }

    pub async fn prune(t: &mut PgTx<'_>, profile_id: &str, kept: i64) -> Result<i64, StoreError> {
        if !is_uuid(profile_id) {
            return Ok(0);
        }
        run_as(t, Some(profile_id)).await?;
        let done = sqlx::query(
            "delete from public.run_shares r
              where r.profile_id = $1::uuid
                and r.run_id not in (
                  (select run_id from public.run_shares
                    where profile_id = $1::uuid and not finished
                    order by updated_at desc, run_id desc limit 1)
                  union all
                  (select run_id from public.run_shares
                    where profile_id = $1::uuid and finished
                    order by updated_at desc, run_id desc limit $2::bigint))",
        )
        .bind(profile_id)
        .bind(kept)
        .execute(&mut **t)
        .await?;
        Ok(i64::try_from(done.rows_affected()).unwrap_or(i64::MAX))
    }

    pub async fn fight_put(
        t: &mut PgTx<'_>,
        profile_id: &str,
        run_id: &str,
        fight: i64,
        replay: &Value,
    ) -> Result<bool, StoreError> {
        if !is_uuid(profile_id) {
            return Ok(false);
        }
        let Ok(fight) = i32::try_from(fight) else {
            return Ok(false);
        };
        run_as(t, Some(profile_id)).await?;
        let done = sqlx::query(
            "insert into public.run_share_fights (profile_id, run_id, fight, replay)
             select r.profile_id, r.run_id, $3::integer, $4::jsonb
               from public.run_shares r
              where r.profile_id = $1::uuid and r.run_id = $2::text
             on conflict (profile_id, run_id, fight) do update set replay = excluded.replay",
        )
        .bind(profile_id)
        .bind(run_id)
        .bind(fight)
        .bind(json(replay)?)
        .execute(&mut **t)
        .await?;
        Ok(done.rows_affected() == 1)
    }

    pub async fn clear(t: &mut PgTx<'_>, profile_id: &str) -> Result<i64, StoreError> {
        if !is_uuid(profile_id) {
            return Ok(0);
        }
        run_as(t, Some(profile_id)).await?;
        let done = sqlx::query("delete from public.run_shares where profile_id = $1::uuid")
            .bind(profile_id)
            .execute(&mut **t)
            .await?;
        Ok(i64::try_from(done.rows_affected()).unwrap_or(i64::MAX))
    }

    pub async fn of_friends(
        t: &mut PgTx<'_>,
        reader: &str,
        limit: i64,
    ) -> Result<Vec<RunShareListing>, StoreError> {
        if !is_uuid(reader) {
            return Ok(Vec::new());
        }
        run_as(t, Some(reader)).await?;
        let rows = sqlx::query(concat!(
            "select ",
            run_columns!(),
            ", (select count(*) from public.run_share_fights g
                 where g.profile_id = r.profile_id and g.run_id = r.run_id) as fights
               from public.run_shares r
              where exists (select 1 from public.friendships f
                             where f.a = least(r.profile_id, $1::uuid) and f.b = greatest(r.profile_id, $1::uuid))
                and not exists (select 1 from public.blocks k
                                 where (k.blocker = r.profile_id and k.blocked = $1::uuid)
                                    or (k.blocker = $1::uuid and k.blocked = r.profile_id))
                and r.profile_id <> $1::uuid
              order by r.updated_at desc, r.profile_id desc, r.run_id desc
              limit $2::bigint"
        ))
        .bind(reader)
        .bind(limit)
        .fetch_all(&mut **t)
        .await?;
        rows.iter().map(listing_of).collect()
    }

    pub async fn get(
        t: &mut PgTx<'_>,
        profile_id: &str,
        run_id: &str,
    ) -> Result<Option<RunShare>, StoreError> {
        if !is_uuid(profile_id) {
            return Ok(None);
        }
        run_as(t, Some(profile_id)).await?;
        let row = sqlx::query(concat!(
            "select ",
            run_columns!(),
            ", r.file from public.run_shares r where r.profile_id = $1::uuid and r.run_id = $2::text"
        ))
        .bind(profile_id)
        .bind(run_id)
        .fetch_optional(&mut **t)
        .await?;
        row.map(|row| -> Result<RunShare, StoreError> {
            Ok(RunShare {
                profile_id: uuid_text(&row, "profile_id")?,
                run_id: row.try_get("run_id")?,
                seed: row.try_get("seed")?,
                daily: row.try_get("daily")?,
                catalog: row.try_get("catalog")?,
                started_at: row.try_get("started_at")?,
                updated_at: row.try_get("updated_at")?,
                finished: row.try_get("finished")?,
                summary: summary_of(&row)?,
                file: row.try_get::<Value, _>("file")?,
            })
        })
        .transpose()
    }

    pub async fn fights(
        t: &mut PgTx<'_>,
        profile_id: &str,
        run_id: &str,
    ) -> Result<Vec<RunShareFight>, StoreError> {
        if !is_uuid(profile_id) {
            return Ok(Vec::new());
        }
        run_as(t, Some(profile_id)).await?;
        let rows = sqlx::query(
            "select profile_id, run_id, fight, replay from public.run_share_fights
              where profile_id = $1::uuid and run_id = $2::text
              order by fight",
        )
        .bind(profile_id)
        .bind(run_id)
        .fetch_all(&mut **t)
        .await?;
        rows.iter()
            .map(|row| -> Result<RunShareFight, StoreError> {
                Ok(RunShareFight {
                    profile_id: uuid_text(row, "profile_id")?,
                    run_id: row.try_get("run_id")?,
                    fight: i64::from(row.try_get::<i32, _>("fight")?),
                    replay: row.try_get::<Value, _>("replay")?,
                })
            })
            .collect()
    }

    pub async fn purge(t: &mut PgTx<'_>, before: i64) -> Result<i64, StoreError> {
        run_as(t, None).await?;
        let done = sqlx::query("delete from public.run_shares where updated_at < $1::bigint")
            .bind(before)
            .execute(&mut **t)
            .await?;
        Ok(i64::try_from(done.rows_affected()).unwrap_or(i64::MAX))
    }
}

mod fake {
    use serde_json::Value;

    use super::{RunShare, RunShareFight, RunShareListing, RunShareTables, kept_ids};
    use crate::db::fake::{FakeTables, FakeTx, friends_unblocked_in};
    use crate::db::store::StoreError;

    fn call<'t>(f: &'t mut FakeTx<'_>, method: &str) -> Result<&'t mut RunShareTables, StoreError> {
        crate::db::fake::call(f, method)?;
        Ok(&mut f.tables().runs)
    }

    /// Keeps the fights whose run is still held (the foreign key's cascade).
    fn cascade(tables: &mut RunShareTables) {
        let RunShareTables { runs, fights } = tables;
        fights.retain(|fight| {
            runs.iter()
                .any(|run| run.profile_id == fight.profile_id && run.run_id == fight.run_id)
        });
    }

    pub fn put(f: &mut FakeTx<'_>, run: &RunShare) -> Result<(), StoreError> {
        crate::db::fake::call(f, "runs.put")?;
        // The foreign key to `profiles`.
        if !f.tables().profiles.iter().any(|row| row.id == run.profile_id) {
            return Err(StoreError::from(format!(
                "a run share names a profile that does not exist: {}",
                run.profile_id
            )));
        }
        let tables = &mut f.tables().runs;
        match tables
            .runs
            .iter_mut()
            .find(|held| held.profile_id == run.profile_id && held.run_id == run.run_id)
        {
            Some(held) => *held = run.clone(),
            None => tables.runs.push(run.clone()),
        }
        Ok(())
    }

    pub fn prune(f: &mut FakeTx<'_>, profile_id: &str, kept: i64) -> Result<i64, StoreError> {
        let tables = call(f, "runs.prune")?;
        let keep = kept_ids(
            tables.runs.iter().filter(|run| run.profile_id == profile_id),
            kept,
        );
        let before = tables.runs.len();
        tables
            .runs
            .retain(|run| run.profile_id != profile_id || keep.contains(&run.run_id));
        let gone = before - tables.runs.len();
        cascade(tables);
        Ok(i64::try_from(gone).unwrap_or(i64::MAX))
    }

    pub fn fight_put(
        f: &mut FakeTx<'_>,
        profile_id: &str,
        run_id: &str,
        fight: i64,
        replay: &Value,
    ) -> Result<bool, StoreError> {
        let tables = call(f, "runs.fightPut")?;
        if i32::try_from(fight).is_err()
            || !tables
                .runs
                .iter()
                .any(|run| run.profile_id == profile_id && run.run_id == run_id)
        {
            return Ok(false);
        }
        let written = RunShareFight {
            profile_id: profile_id.to_string(),
            run_id: run_id.to_string(),
            fight,
            replay: replay.clone(),
        };
        match tables
            .fights
            .iter_mut()
            .find(|held| held.profile_id == profile_id && held.run_id == run_id && held.fight == fight)
        {
            Some(held) => *held = written,
            None => tables.fights.push(written),
        }
        Ok(true)
    }

    pub fn clear(f: &mut FakeTx<'_>, profile_id: &str) -> Result<i64, StoreError> {
        let tables = call(f, "runs.clear")?;
        let before = tables.runs.len();
        tables.runs.retain(|run| run.profile_id != profile_id);
        let gone = before - tables.runs.len();
        cascade(tables);
        Ok(i64::try_from(gone).unwrap_or(i64::MAX))
    }

    pub fn of_friends(
        f: &mut FakeTx<'_>,
        reader: &str,
        limit: i64,
    ) -> Result<Vec<RunShareListing>, StoreError> {
        crate::db::fake::call(f, "runs.ofFriends")?;
        let all: &FakeTables = f.tables();
        let mut listed: Vec<RunShareListing> = all
            .runs
            .runs
            .iter()
            .filter(|run| friends_unblocked_in(all, &run.profile_id, reader))
            .map(|run| RunShareListing {
                profile_id: run.profile_id.clone(),
                run_id: run.run_id.clone(),
                seed: run.seed.clone(),
                daily: run.daily,
                catalog: run.catalog.clone(),
                started_at: run.started_at,
                updated_at: run.updated_at,
                finished: run.finished,
                summary: run.summary.clone(),
                fights: i64::try_from(
                    all.runs
                        .fights
                        .iter()
                        .filter(|fight| fight.profile_id == run.profile_id && fight.run_id == run.run_id)
                        .count(),
                )
                .unwrap_or(i64::MAX),
            })
            .collect();
        listed.sort_by(|a, b| {
            (b.updated_at, &b.profile_id, &b.run_id).cmp(&(a.updated_at, &a.profile_id, &a.run_id))
        });
        listed.truncate(usize::try_from(limit).unwrap_or(0));
        Ok(listed)
    }

    pub fn get(f: &mut FakeTx<'_>, profile_id: &str, run_id: &str) -> Result<Option<RunShare>, StoreError> {
        let tables = call(f, "runs.get")?;
        Ok(tables
            .runs
            .iter()
            .find(|run| run.profile_id == profile_id && run.run_id == run_id)
            .cloned())
    }

    pub fn fights(
        f: &mut FakeTx<'_>,
        profile_id: &str,
        run_id: &str,
    ) -> Result<Vec<RunShareFight>, StoreError> {
        let tables = call(f, "runs.fights")?;
        let mut held: Vec<RunShareFight> = tables
            .fights
            .iter()
            .filter(|fight| fight.profile_id == profile_id && fight.run_id == run_id)
            .cloned()
            .collect();
        held.sort_by_key(|fight| fight.fight);
        Ok(held)
    }

    pub fn purge(f: &mut FakeTx<'_>, before: i64) -> Result<i64, StoreError> {
        let tables = call(f, "runs.purge")?;
        let held = tables.runs.len();
        tables.runs.retain(|run| run.updated_at >= before);
        let gone = held - tables.runs.len();
        cascade(tables);
        Ok(i64::try_from(gone).unwrap_or(i64::MAX))
    }
}
