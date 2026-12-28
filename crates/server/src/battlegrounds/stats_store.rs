//! `public.battlegrounds_card_totals`, `public.battlegrounds_published_stats`, `public.battlegrounds_histories` and
//! `public.battlegrounds_player_heroes` (migration 0139), on Postgres and in the fake: the totals (R9259001), what of
//! them is public (R9259003) and a person's own games (R9259004).

use jackioh_run::battlegrounds::BgFinish;
use jackioh_shared::ranked::battlegrounds_stats::{BgCardTotal, BgTally};

use crate::db::store::{StoreResult, Tx};

#[derive(Clone, Debug, PartialEq)]
pub struct BgHistoryRow {
    pub profile_id: String,
    pub game_id: String,
    pub ended_at: i64,
    pub patch: String,
    pub place: i32,
    pub hero: Option<String>,
    pub finish: BgFinish,
    pub rated: Option<(f64, f64)>,
}

/// A page's edge, its last game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BgHistoryCursor {
    pub ended_at: i64,
    pub game_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BgPlayerHeroRow {
    pub profile_id: String,
    /// None for the games left before one was dealt.
    pub hero: Option<String>,
    pub tally: BgTally,
}

/// A patch's public statistics and how far they are from the next.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BgPublished {
    /// Its ranked games. Never in an answer (R9259003).
    pub counted: i64,
    /// What `counted` was as `rows` were written.
    pub published: i64,
    pub rows: Vec<BgCardTotal>,
}

macro_rules! stats_dispatch {
    ($self:ident, $name:ident ( $($arg:expr),* $(,)? )) => {
        match $self {
            Tx::Pg(t) => pg::$name(t, $($arg),*).await,
            Tx::Fake(f) => fake::$name(f, $($arg),*),
        }
    };
}

impl Tx<'_> {
    /// Those of these accounts that exist, none of which can go before the transaction ends. The write of a
    /// ranked game's end takes it first: a deletion locks an account, then what the end writes of it.
    pub async fn battlegrounds_accounts_hold(&mut self, profile_ids: &[String]) -> StoreResult<Vec<String>> {
        stats_dispatch!(self, accounts_hold(profile_ids))
    }

    /// R9259000: adds these games to their players' histories and heroes, and answers whose were new. The rows
    /// are of one game, in the order of their accounts, which exist.
    pub async fn battlegrounds_histories_add(&mut self, rows: &[BgHistoryRow]) -> StoreResult<Vec<String>> {
        stats_dispatch!(self, histories_add(rows))
    }

    /// The games a person has finished, newest first, past `after`.
    pub async fn battlegrounds_history(
        &mut self,
        profile_id: &str,
        after: Option<&BgHistoryCursor>,
        limit: usize,
    ) -> StoreResult<Vec<BgHistoryRow>> {
        stats_dispatch!(self, history(profile_id, after, limit))
    }

    pub async fn battlegrounds_player_heroes(
        &mut self,
        profile_id: &str,
    ) -> StoreResult<Vec<BgPlayerHeroRow>> {
        stats_dispatch!(self, player_heroes(profile_id))
    }

    /// One more ranked game of a patch, whose row is held until the transaction ends.
    pub async fn battlegrounds_game_counted(&mut self, patch: &str) -> StoreResult<BgPublished> {
        stats_dispatch!(self, game_counted(patch))
    }

    /// Makes `rows` what a patch shows.
    pub async fn battlegrounds_publish(&mut self, patch: &str, rows: &[BgCardTotal]) -> StoreResult<()> {
        stats_dispatch!(self, publish(patch, rows))
    }

    /// What a patch shows, in the order of kind and id.
    pub async fn battlegrounds_published(&mut self, patch: &str) -> StoreResult<Vec<BgCardTotal>> {
        stats_dispatch!(self, published(patch))
    }

    /// Every patch that shows anything, in no order.
    pub async fn battlegrounds_published_patches(&mut self) -> StoreResult<Vec<String>> {
        stats_dispatch!(self, published_patches())
    }

    /// Adds to a patch's totals. `rows` are in the order of kind and id, one each.
    pub async fn battlegrounds_totals_add(&mut self, patch: &str, rows: &[BgCardTotal]) -> StoreResult<()> {
        stats_dispatch!(self, totals_add(patch, rows))
    }

    /// A patch's totals as they are now, by kind and id: for `battlegrounds_publish`, never for an answer (R9259003).
    pub async fn battlegrounds_totals(&mut self, patch: &str) -> StoreResult<Vec<BgCardTotal>> {
        stats_dispatch!(self, totals(patch))
    }

    /// R9259005: deletes the games that ended before `before`, their seats with them; how many games.
    /// One with a row somebody holds waits for the next purge, so this waits for no one.
    pub async fn battlegrounds_games_purge(&mut self, before: i64) -> StoreResult<u64> {
        stats_dispatch!(self, games_purge(before))
    }
}

mod pg {
    use jackioh_run::battlegrounds::BgStatKind;
    use jackioh_shared::ranked::battlegrounds_stats::{BgCardTotal, BgTally};
    use sqlx::Row;
    use sqlx::postgres::PgRow;

    use super::{BgHistoryCursor, BgHistoryRow, BgPlayerHeroRow, BgPublished};
    use crate::auth::is_uuid;
    use crate::db::pg::{PgTx, ms_of, run_as, uuid_text};
    use crate::db::store::StoreError;

    fn to_tally(row: &PgRow) -> Result<BgTally, StoreError> {
        Ok(BgTally {
            games: row.try_get("games")?,
            places: row.try_get("places")?,
            top_places: row.try_get("top_places")?,
            firsts: row.try_get("firsts")?,
        })
    }

    fn of(tallies: impl Iterator<Item = BgTally>) -> [Vec<i64>; 4] {
        let mut columns = [const { Vec::new() }; 4];
        for tally in tallies {
            let values = [tally.games, tally.places, tally.top_places, tally.firsts];
            for (column, value) in columns.iter_mut().zip(values) {
                column.push(value);
            }
        }
        columns
    }

    pub async fn accounts_hold(t: &mut PgTx<'_>, profile_ids: &[String]) -> Result<Vec<String>, StoreError> {
        run_as(t, None).await?;
        let ids: Vec<&str> = profile_ids
            .iter()
            .map(String::as_str)
            .filter(|id| is_uuid(id))
            .collect();
        let rows = sqlx::query(
            "select id from public.profiles where id = any($1::uuid[]) order by id for key share",
        )
        .bind(ids)
        .fetch_all(&mut **t)
        .await?;
        rows.iter().map(|row| uuid_text(row, "id")).collect()
    }

    pub async fn histories_add(t: &mut PgTx<'_>, rows: &[BgHistoryRow]) -> Result<Vec<String>, StoreError> {
        run_as(t, None).await?;
        let finishes = rows
            .iter()
            .map(|row| serde_json::to_string(&row.finish))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| StoreError::Other(error.to_string()))?;
        let places = rows
            .iter()
            .map(|row| i16::try_from(row.place).map_err(|error| StoreError::Other(error.to_string())))
            .collect::<Result<Vec<_>, _>>()?;
        let added = sqlx::query(
            "insert into public.battlegrounds_histories
               (profile_id, game_id, ended_at, patch, place, hero, finish, rating_before, rating_after)
             select n.profile_id, n.game_id, to_timestamp(n.ended_at / 1000.0), n.patch, n.place, n.hero,
                    n.finish::jsonb, n.before, n.after
               from unnest($1::uuid[], $2::uuid[], $3::double precision[], $4::text[], $5::smallint[],
                           $6::text[], $7::text[], $8::double precision[], $9::double precision[])
                 as n(profile_id, game_id, ended_at, patch, place, hero, finish, before, after)
             on conflict (profile_id, game_id) do nothing
             returning profile_id",
        )
        .bind(rows.iter().map(|row| row.profile_id.clone()).collect::<Vec<_>>())
        .bind(rows.iter().map(|row| row.game_id.clone()).collect::<Vec<_>>())
        .bind(rows.iter().map(|row| row.ended_at as f64).collect::<Vec<_>>())
        .bind(rows.iter().map(|row| row.patch.clone()).collect::<Vec<_>>())
        .bind(places)
        .bind(rows.iter().map(|row| row.hero.clone()).collect::<Vec<_>>())
        .bind(finishes)
        .bind(
            rows.iter()
                .map(|row| row.rated.map(|(before, _)| before))
                .collect::<Vec<_>>(),
        )
        .bind(
            rows.iter()
                .map(|row| row.rated.map(|(_, after)| after))
                .collect::<Vec<_>>(),
        )
        .fetch_all(&mut **t)
        .await?;
        let added = added
            .iter()
            .map(|row| uuid_text(row, "profile_id"))
            .collect::<Result<Vec<_>, _>>()?;
        let new: Vec<&BgHistoryRow> = rows
            .iter()
            .filter(|row| added.contains(&row.profile_id))
            .collect();
        let [games, places, tops, firsts] = of(new.iter().map(|row| BgTally::of(row.place)));
        sqlx::query(
            "insert into public.battlegrounds_player_heroes as h
               (profile_id, hero, games, places, top_places, firsts)
             select * from unnest($1::uuid[], $2::text[], $3::bigint[], $4::bigint[], $5::bigint[], $6::bigint[])
             on conflict (profile_id, hero) do update
               set games = h.games + excluded.games, places = h.places + excluded.places,
                   top_places = h.top_places + excluded.top_places, firsts = h.firsts + excluded.firsts",
        )
        .bind(new.iter().map(|row| row.profile_id.clone()).collect::<Vec<_>>())
        .bind(new.iter().map(|row| row.hero.clone().unwrap_or_default()).collect::<Vec<_>>())
        .bind(games)
        .bind(places)
        .bind(tops)
        .bind(firsts)
        .execute(&mut **t)
        .await?;
        Ok(added)
    }

    pub async fn history(
        t: &mut PgTx<'_>,
        profile_id: &str,
        after: Option<&BgHistoryCursor>,
        limit: usize,
    ) -> Result<Vec<BgHistoryRow>, StoreError> {
        run_as(t, Some(profile_id)).await?;
        let edge = if after.is_some() {
            "and (ended_at, game_id) < (to_timestamp($3::double precision / 1000.0), $4::uuid)"
        } else {
            ""
        };
        let statement = format!(
            "select profile_id, game_id, ended_at, patch, place, hero, finish::text as finish, rating_before,
                    rating_after
               from public.battlegrounds_histories where profile_id = $1::uuid {edge}
              order by ended_at desc, game_id desc limit $2::bigint"
        );
        let mut query = sqlx::query(sqlx::AssertSqlSafe(statement))
            .bind(profile_id)
            .bind(i64::try_from(limit).unwrap_or(i64::MAX));
        if let Some(after) = after {
            query = query.bind(after.ended_at as f64).bind(after.game_id.as_str());
        }
        let rows = query.fetch_all(&mut **t).await?;
        rows.iter()
            .map(|row| {
                let finish: String = row.try_get("finish")?;
                Ok(BgHistoryRow {
                    profile_id: uuid_text(row, "profile_id")?,
                    game_id: uuid_text(row, "game_id")?,
                    ended_at: ms_of(row.try_get("ended_at")?),
                    patch: row.try_get("patch")?,
                    place: row.try_get::<i16, _>("place")?.into(),
                    hero: row.try_get("hero")?,
                    finish: serde_json::from_str(&finish)
                        .map_err(|error| StoreError::Other(error.to_string()))?,
                    rated: row
                        .try_get::<Option<f64>, _>("rating_before")?
                        .zip(row.try_get("rating_after")?),
                })
            })
            .collect()
    }

    pub async fn player_heroes(
        t: &mut PgTx<'_>,
        profile_id: &str,
    ) -> Result<Vec<BgPlayerHeroRow>, StoreError> {
        run_as(t, Some(profile_id)).await?;
        let rows = sqlx::query(
            "select * from public.battlegrounds_player_heroes where profile_id = $1::uuid order by hero",
        )
        .bind(profile_id)
        .fetch_all(&mut **t)
        .await?;
        rows.iter()
            .map(|row| {
                let hero: String = row.try_get("hero")?;
                Ok(BgPlayerHeroRow {
                    profile_id: uuid_text(row, "profile_id")?,
                    hero: (!hero.is_empty()).then_some(hero),
                    tally: to_tally(row)?,
                })
            })
            .collect()
    }

    pub async fn totals_add(t: &mut PgTx<'_>, patch: &str, rows: &[BgCardTotal]) -> Result<(), StoreError> {
        run_as(t, None).await?;
        let [games, places, tops, firsts] = of(rows.iter().map(|row| row.tally));
        sqlx::query(
            "insert into public.battlegrounds_card_totals as h
               (patch, kind, id, games, places, top_places, firsts, offers, picks)
             select $1::text, n.* from unnest($2::text[], $3::text[], $4::bigint[], $5::bigint[], $6::bigint[],
                                              $7::bigint[], $8::bigint[], $9::bigint[]) as n
             on conflict (patch, kind, id) do update
               set games = h.games + excluded.games, places = h.places + excluded.places,
                   top_places = h.top_places + excluded.top_places, firsts = h.firsts + excluded.firsts,
                   offers = h.offers + excluded.offers, picks = h.picks + excluded.picks",
        )
        .bind(patch)
        .bind(rows.iter().map(|row| row.kind.as_str()).collect::<Vec<_>>())
        .bind(rows.iter().map(|row| row.id.clone()).collect::<Vec<_>>())
        .bind(games)
        .bind(places)
        .bind(tops)
        .bind(firsts)
        .bind(rows.iter().map(|row| row.offers).collect::<Vec<_>>())
        .bind(rows.iter().map(|row| row.picks).collect::<Vec<_>>())
        .execute(&mut **t)
        .await?;
        Ok(())
    }

    pub async fn totals(t: &mut PgTx<'_>, patch: &str) -> Result<Vec<BgCardTotal>, StoreError> {
        run_as(t, None).await?;
        let rows = sqlx::query("select * from public.battlegrounds_card_totals where patch = $1::text")
            .bind(patch)
            .fetch_all(&mut **t)
            .await?;
        let mut totals = rows
            .iter()
            .map(|row| {
                let kind: String = row.try_get("kind")?;
                Ok(BgCardTotal {
                    kind: BgStatKind::ALL
                        .into_iter()
                        .find(|known| known.as_str() == kind)
                        .ok_or_else(|| StoreError::Other(format!("no statistics kind {kind}")))?,
                    id: row.try_get("id")?,
                    tally: to_tally(row)?,
                    offers: row.try_get("offers")?,
                    picks: row.try_get("picks")?,
                })
            })
            .collect::<Result<Vec<_>, StoreError>>()?;
        totals.sort_by(|a, b| (a.kind, &a.id).cmp(&(b.kind, &b.id)));
        Ok(totals)
    }

    fn to_rows(text: &str) -> Result<Vec<BgCardTotal>, StoreError> {
        serde_json::from_str(text).map_err(|error| StoreError::Other(error.to_string()))
    }

    pub async fn game_counted(t: &mut PgTx<'_>, patch: &str) -> Result<BgPublished, StoreError> {
        run_as(t, None).await?;
        let row = sqlx::query(
            "insert into public.battlegrounds_published_stats as s (patch, counted) values ($1::text, 1)
             on conflict (patch) do update set counted = s.counted + 1
             returning counted, published, rows::text as rows",
        )
        .bind(patch)
        .fetch_one(&mut **t)
        .await?;
        Ok(BgPublished {
            counted: row.try_get("counted")?,
            published: row.try_get("published")?,
            rows: to_rows(row.try_get("rows")?)?,
        })
    }

    pub async fn publish(t: &mut PgTx<'_>, patch: &str, rows: &[BgCardTotal]) -> Result<(), StoreError> {
        run_as(t, None).await?;
        let rows = serde_json::to_string(rows).map_err(|error| StoreError::Other(error.to_string()))?;
        sqlx::query(
            "update public.battlegrounds_published_stats
                set published = counted, rows = $2::text::jsonb where patch = $1::text",
        )
        .bind(patch)
        .bind(rows)
        .execute(&mut **t)
        .await?;
        Ok(())
    }

    pub async fn published(t: &mut PgTx<'_>, patch: &str) -> Result<Vec<BgCardTotal>, StoreError> {
        run_as(t, None).await?;
        let row = sqlx::query(
            "select rows::text as rows from public.battlegrounds_published_stats where patch = $1::text",
        )
        .bind(patch)
        .fetch_optional(&mut **t)
        .await?;
        row.map_or(Ok(Vec::new()), |row| to_rows(row.try_get("rows")?))
    }

    pub async fn published_patches(t: &mut PgTx<'_>) -> Result<Vec<String>, StoreError> {
        run_as(t, None).await?;
        let rows = sqlx::query("select patch from public.battlegrounds_published_stats where rows <> '[]'")
            .fetch_all(&mut **t)
            .await?;
        rows.iter().map(|row| Ok(row.try_get("patch")?)).collect()
    }

    pub async fn games_purge(t: &mut PgTx<'_>, before: i64) -> Result<u64, StoreError> {
        run_as(t, None).await?;
        let done = sqlx::query(
            "with due as (
               select id from public.battlegrounds_games
                where ended_at is not null and ended_at < to_timestamp($1::double precision / 1000.0)
                  for update skip locked),
             held as (
               select game_id from public.battlegrounds_seats
                where game_id in (select id from due) for update skip locked),
             whole as (
               select d.id from due d left join held h on h.game_id = d.id group by d.id
               having count(h.game_id) = (select count(*) from public.battlegrounds_seats s where s.game_id = d.id))
             delete from public.battlegrounds_games g using whole where g.id = whole.id",
        )
        .bind(before)
        .execute(&mut **t)
        .await?;
        Ok(done.rows_affected())
    }
}

mod fake {
    use jackioh_shared::ranked::battlegrounds_stats::{BgCardTotal, BgTally};

    use super::{BgHistoryCursor, BgHistoryRow, BgPlayerHeroRow, BgPublished};
    use crate::battlegrounds::store::BgTables;
    use crate::db::fake::FakeTx;
    use crate::db::store::StoreError;

    fn call<'t>(f: &'t mut FakeTx<'_>, method: &str) -> Result<&'t mut BgTables, StoreError> {
        crate::db::fake::call(f, method)?;
        Ok(&mut f.tables().battlegrounds)
    }

    pub fn accounts_hold(f: &mut FakeTx<'_>, profile_ids: &[String]) -> Result<Vec<String>, StoreError> {
        call(f, "battlegrounds.accountsHold")?;
        let mut held: Vec<String> = f
            .tables()
            .profiles
            .iter()
            .map(|profile| profile.id.clone())
            .filter(|id| profile_ids.contains(id))
            .collect();
        held.sort();
        Ok(held)
    }

    pub fn histories_add(f: &mut FakeTx<'_>, rows: &[BgHistoryRow]) -> Result<Vec<String>, StoreError> {
        let tables = call(f, "battlegrounds.historiesAdd")?;
        let mut added = Vec::new();
        for row in rows {
            let held = |old: &BgHistoryRow| old.profile_id == row.profile_id && old.game_id == row.game_id;
            if tables.histories.iter().any(held) {
                continue;
            }
            tables.histories.push(row.clone());
            added.push(row.profile_id.clone());
            let tally = BgTally::of(row.place);
            match tables
                .heroes
                .iter_mut()
                .find(|held| held.profile_id == row.profile_id && held.hero == row.hero)
            {
                Some(held) => held.tally.add(tally),
                None => tables.heroes.push(BgPlayerHeroRow {
                    profile_id: row.profile_id.clone(),
                    hero: row.hero.clone(),
                    tally,
                }),
            }
        }
        Ok(added)
    }

    pub fn history(
        f: &mut FakeTx<'_>,
        profile_id: &str,
        after: Option<&BgHistoryCursor>,
        limit: usize,
    ) -> Result<Vec<BgHistoryRow>, StoreError> {
        let tables = call(f, "battlegrounds.history")?;
        let mut rows: Vec<&BgHistoryRow> = tables
            .histories
            .iter()
            .filter(|row| row.profile_id == profile_id)
            .filter(|row| after.is_none_or(|at| (row.ended_at, &row.game_id) < (at.ended_at, &at.game_id)))
            .collect();
        rows.sort_by(|a, b| (b.ended_at, &b.game_id).cmp(&(a.ended_at, &a.game_id)));
        Ok(rows.into_iter().take(limit).cloned().collect())
    }

    pub fn player_heroes(f: &mut FakeTx<'_>, profile_id: &str) -> Result<Vec<BgPlayerHeroRow>, StoreError> {
        let tables = call(f, "battlegrounds.playerHeroes")?;
        let mut rows: Vec<BgPlayerHeroRow> = tables
            .heroes
            .iter()
            .filter(|row| row.profile_id == profile_id)
            .cloned()
            .collect();
        rows.sort_by(|a, b| a.hero.cmp(&b.hero));
        Ok(rows)
    }

    pub fn totals_add(f: &mut FakeTx<'_>, patch: &str, rows: &[BgCardTotal]) -> Result<(), StoreError> {
        let tables = call(f, "battlegrounds.totalsAdd")?;
        for row in rows {
            let held = tables
                .totals
                .entry((patch.to_string(), row.kind, row.id.clone()))
                .or_insert_with(|| BgCardTotal {
                    tally: BgTally::default(),
                    offers: 0,
                    picks: 0,
                    ..row.clone()
                });
            held.tally.add(row.tally);
            held.offers += row.offers;
            held.picks += row.picks;
        }
        Ok(())
    }

    pub fn totals(f: &mut FakeTx<'_>, patch: &str) -> Result<Vec<BgCardTotal>, StoreError> {
        let tables = call(f, "battlegrounds.totals")?;
        Ok(tables
            .totals
            .iter()
            .filter(|((held, ..), _)| held == patch)
            .map(|(_, row)| row.clone())
            .collect())
    }

    pub fn game_counted(f: &mut FakeTx<'_>, patch: &str) -> Result<BgPublished, StoreError> {
        let tables = call(f, "battlegrounds.gameCounted")?;
        let held = tables.published.entry(patch.to_string()).or_default();
        held.counted += 1;
        Ok(held.clone())
    }

    pub fn publish(f: &mut FakeTx<'_>, patch: &str, rows: &[BgCardTotal]) -> Result<(), StoreError> {
        let tables = call(f, "battlegrounds.publish")?;
        if let Some(held) = tables.published.get_mut(patch) {
            (held.published, held.rows) = (held.counted, rows.to_vec());
        }
        Ok(())
    }

    pub fn published(f: &mut FakeTx<'_>, patch: &str) -> Result<Vec<BgCardTotal>, StoreError> {
        let tables = call(f, "battlegrounds.published")?;
        Ok(tables
            .published
            .get(patch)
            .map(|held| held.rows.clone())
            .unwrap_or_default())
    }

    pub fn published_patches(f: &mut FakeTx<'_>) -> Result<Vec<String>, StoreError> {
        let tables = call(f, "battlegrounds.publishedPatches")?;
        let shown = tables.published.iter().filter(|(_, held)| !held.rows.is_empty());
        Ok(shown.map(|(patch, _)| patch.clone()).collect())
    }

    pub fn games_purge(f: &mut FakeTx<'_>, before: i64) -> Result<u64, StoreError> {
        let tables = call(f, "battlegrounds.gamesPurge")?;
        let held = tables.games.len();
        tables
            .games
            .retain(|row| row.ended_at.is_none_or(|at| at >= before));
        Ok(u64::try_from(held - tables.games.len()).unwrap_or(0))
    }
}
