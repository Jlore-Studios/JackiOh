//! `public.battlegrounds_ratings` and `public.battlegrounds_tickets` (migrations 0137 and 0150), on Postgres and in the
//! fake: the queue's tickets (R9257000), the ratings (R9257001) and the leaderboard's reads of them (R9257003).

use jackioh_shared::ranked::glicko2::{Glicko, START_GLICKO};

use crate::db::store::{StoreResult, Tx};

#[derive(Clone, Debug, PartialEq)]
pub struct BgTicketRow {
    pub id: String,
    pub profile_id: String,
    /// Compared only for a ranked one (R10421001).
    pub rating: f64,
    pub enqueued_at: i64,
    /// Which of the two queues it waits in (R10421000).
    pub ranked: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BgRatingRow {
    pub profile_id: String,
    pub glicko: Glicko,
    /// This season's.
    pub games: i32,
    /// This season's games placed in `BG_TOP_PLACES`.
    pub top_places: i32,
    /// R9257003: set by hand, so never on a strict server's board.
    pub hand_set: bool,
    /// When its last rated game ended; it outlives the season.
    pub last_game_at: Option<i64>,
}

impl BgRatingRow {
    pub fn start(profile_id: &str) -> BgRatingRow {
        BgRatingRow {
            profile_id: profile_id.to_string(),
            glicko: START_GLICKO,
            games: 0,
            top_places: 0,
            hand_set: false,
            last_game_at: None,
        }
    }
}

/// Who the leaderboard lists (R9257003): an account with `min_games` this season, no banned one, and no hand-set
/// rating when `strict`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BgBoardRule {
    pub min_games: i32,
    pub strict: bool,
}

/// A page's edge, its last row's key.
#[derive(Clone, Debug, PartialEq)]
pub struct BgBoardCursor {
    pub rating: f64,
    pub profile_id: String,
}

/// One listed row, best first, ties by profile id.
#[derive(Clone, Debug, PartialEq)]
pub struct BgBoardRow {
    pub username: String,
    pub row: BgRatingRow,
}

macro_rules! ranked_dispatch {
    ($self:ident, $name:ident ( $($arg:expr),* $(,)? )) => {
        match $self {
            Tx::Pg(t) => pg::$name(t, $($arg),*).await,
            Tx::Fake(f) => fake::$name(f, $($arg),*),
        }
    };
}

impl Tx<'_> {
    /// R9257000: held to the transaction's end, by a join of this queue and of the card queue alike: an account has
    /// one ticket across the two tables, and no key covers both.
    pub async fn queue_lock_account(&mut self, profile_id: &str) -> StoreResult<()> {
        ranked_dispatch!(self, queue_lock_account(profile_id))
    }

    /// False when the account holds one already.
    pub async fn battlegrounds_ticket_insert(&mut self, row: &BgTicketRow) -> StoreResult<bool> {
        ranked_dispatch!(self, ticket_insert(row))
    }

    pub async fn battlegrounds_ticket_of(&mut self, profile_id: &str) -> StoreResult<Option<BgTicketRow>> {
        ranked_dispatch!(self, ticket_of(profile_id))
    }

    /// Both queues, the oldest first, ties by id (R166).
    pub async fn battlegrounds_tickets(&mut self) -> StoreResult<Vec<BgTicketRow>> {
        ranked_dispatch!(self, tickets())
    }

    /// Whether anyone waits in either queue: an `exists` so the beat reads one bit, not every row.
    pub async fn battlegrounds_tickets_any(&mut self) -> StoreResult<bool> {
        ranked_dispatch!(self, tickets_any())
    }

    /// Takes these tickets out of the queue; answers how many were still in it.
    pub async fn battlegrounds_tickets_take(&mut self, ids: &[String]) -> StoreResult<u64> {
        ranked_dispatch!(self, tickets_take(ids))
    }

    /// Takes these accounts out of the queue.
    pub async fn battlegrounds_tickets_drop(&mut self, profile_ids: &[String]) -> StoreResult<u64> {
        ranked_dispatch!(self, tickets_drop(profile_ids))
    }

    /// The rows these accounts have, by profile id.
    pub async fn battlegrounds_ratings_of(
        &mut self,
        profile_ids: &[String],
    ) -> StoreResult<Vec<BgRatingRow>> {
        ranked_dispatch!(self, ratings_of(profile_ids))
    }

    /// R9257001: a row for each of these accounts that still exists, a new player's where it had none, held to the
    /// end of the transaction. Locked in profile order, as every writer of the table locks them.
    pub async fn battlegrounds_ratings_lock(
        &mut self,
        profile_ids: &[String],
    ) -> StoreResult<Vec<BgRatingRow>> {
        ranked_dispatch!(self, ratings_lock(profile_ids))
    }

    /// R9257004: every row, locked as `battlegrounds_ratings_lock` does.
    pub async fn battlegrounds_ratings_lock_all(&mut self) -> StoreResult<Vec<BgRatingRow>> {
        ranked_dispatch!(self, ratings_lock_all())
    }

    /// Writes rows a lock answered.
    pub async fn battlegrounds_ratings_put(&mut self, rows: &[BgRatingRow]) -> StoreResult<()> {
        ranked_dispatch!(self, ratings_put(rows))
    }

    /// R9257001: what the game did to its seats' owners, as seat, rating before and rating after.
    pub async fn battlegrounds_seats_rated(
        &mut self,
        game_id: &str,
        seats: &[(usize, f64, f64)],
    ) -> StoreResult<()> {
        ranked_dispatch!(self, seats_rated(game_id, seats))
    }

    /// R9257003: a page of the board past `after`.
    pub async fn battlegrounds_board(
        &mut self,
        rule: BgBoardRule,
        after: Option<&BgBoardCursor>,
        limit: usize,
    ) -> StoreResult<Vec<BgBoardRow>> {
        ranked_dispatch!(self, board(rule, after, limit))
    }

    /// R9257003: how many the board lists before `at`.
    pub async fn battlegrounds_board_ahead(
        &mut self,
        rule: BgBoardRule,
        at: &BgBoardCursor,
    ) -> StoreResult<i64> {
        ranked_dispatch!(self, board_ahead(rule, at))
    }
}

mod pg {
    use jackioh_shared::ranked::glicko2::{Glicko, START_GLICKO};
    use sqlx::Row;
    use sqlx::postgres::PgRow;
    use time::OffsetDateTime;

    use super::{BgBoardCursor, BgBoardRow, BgBoardRule, BgRatingRow, BgTicketRow};
    use crate::auth::is_uuid;
    use crate::db::pg::{PgTx, ms_of, run_as, uuid_text};
    use crate::db::store::StoreError;
    use crate::username::render_username;

    fn uuids(ids: &[String]) -> Vec<&str> {
        ids.iter().map(String::as_str).filter(|id| is_uuid(id)).collect()
    }

    fn to_ticket(row: &PgRow) -> Result<BgTicketRow, StoreError> {
        Ok(BgTicketRow {
            id: uuid_text(row, "id")?,
            profile_id: uuid_text(row, "profile_id")?,
            rating: row.try_get("rating")?,
            enqueued_at: ms_of(row.try_get("enqueued_at")?),
            ranked: row.try_get("ranked")?,
        })
    }

    fn to_rating(row: &PgRow) -> Result<BgRatingRow, StoreError> {
        Ok(BgRatingRow {
            profile_id: uuid_text(row, "profile_id")?,
            glicko: Glicko {
                rating: row.try_get("rating")?,
                deviation: row.try_get("deviation")?,
                volatility: row.try_get("volatility")?,
            },
            games: row.try_get("games")?,
            top_places: row.try_get("top_places")?,
            hand_set: row.try_get("hand_set")?,
            last_game_at: row
                .try_get::<Option<OffsetDateTime>, _>("last_game_at")?
                .map(ms_of),
        })
    }

    /// As the economy's `lock_account`, under its own key.
    pub async fn queue_lock_account(t: &mut PgTx<'_>, profile_id: &str) -> Result<(), StoreError> {
        run_as(t, Some(profile_id)).await?;
        sqlx::query("select pg_advisory_xact_lock(hashtextextended('jackioh.queue:' || $1::text, 0))")
            .bind(profile_id)
            .execute(&mut **t)
            .await?;
        Ok(())
    }

    pub async fn ticket_insert(t: &mut PgTx<'_>, row: &BgTicketRow) -> Result<bool, StoreError> {
        run_as(t, None).await?;
        let done = sqlx::query(
            "insert into public.battlegrounds_tickets (id, profile_id, rating, enqueued_at, ranked)
             values ($1::uuid, $2::uuid, $3::double precision, to_timestamp($4::double precision / 1000.0), $5::boolean)
             on conflict (profile_id) do nothing",
        )
        .bind(row.id.as_str())
        .bind(row.profile_id.as_str())
        .bind(row.rating)
        .bind(row.enqueued_at)
        .bind(row.ranked)
        .execute(&mut **t)
        .await?;
        Ok(done.rows_affected() == 1)
    }

    pub async fn ticket_of(t: &mut PgTx<'_>, profile_id: &str) -> Result<Option<BgTicketRow>, StoreError> {
        run_as(t, None).await?;
        if !is_uuid(profile_id) {
            return Ok(None);
        }
        let row = sqlx::query(
            "select id, profile_id, rating, enqueued_at, ranked from public.battlegrounds_tickets
              where profile_id = $1::uuid",
        )
        .bind(profile_id)
        .fetch_optional(&mut **t)
        .await?;
        row.as_ref().map(to_ticket).transpose()
    }

    pub async fn tickets(t: &mut PgTx<'_>) -> Result<Vec<BgTicketRow>, StoreError> {
        run_as(t, None).await?;
        let rows = sqlx::query(
            "select id, profile_id, rating, enqueued_at, ranked from public.battlegrounds_tickets
              order by enqueued_at, id",
        )
        .fetch_all(&mut **t)
        .await?;
        rows.iter().map(to_ticket).collect()
    }

    pub async fn tickets_any(t: &mut PgTx<'_>) -> Result<bool, StoreError> {
        run_as(t, None).await?;
        let any: bool = sqlx::query_scalar("select exists (select 1 from public.battlegrounds_tickets)")
            .fetch_one(&mut **t)
            .await?;
        Ok(any)
    }

    pub async fn tickets_take(t: &mut PgTx<'_>, ids: &[String]) -> Result<u64, StoreError> {
        run_as(t, None).await?;
        let done = sqlx::query("delete from public.battlegrounds_tickets where id = any($1::uuid[])")
            .bind(uuids(ids))
            .execute(&mut **t)
            .await?;
        Ok(done.rows_affected())
    }

    pub async fn tickets_drop(t: &mut PgTx<'_>, profile_ids: &[String]) -> Result<u64, StoreError> {
        run_as(t, None).await?;
        let done = sqlx::query("delete from public.battlegrounds_tickets where profile_id = any($1::uuid[])")
            .bind(uuids(profile_ids))
            .execute(&mut **t)
            .await?;
        Ok(done.rows_affected())
    }

    pub async fn ratings_of(
        t: &mut PgTx<'_>,
        profile_ids: &[String],
    ) -> Result<Vec<BgRatingRow>, StoreError> {
        run_as(t, None).await?;
        let rows = sqlx::query(
            "select * from public.battlegrounds_ratings where profile_id = any($1::uuid[]) order by profile_id",
        )
        .bind(uuids(profile_ids))
        .fetch_all(&mut **t)
        .await?;
        rows.iter().map(to_rating).collect()
    }

    pub async fn ratings_lock(
        t: &mut PgTx<'_>,
        profile_ids: &[String],
    ) -> Result<Vec<BgRatingRow>, StoreError> {
        run_as(t, None).await?;
        // The update changes nothing: it is what locks a row that was there, and answers it as it is now.
        let rows = sqlx::query(
            "insert into public.battlegrounds_ratings as r (profile_id, rating, deviation, volatility)
             select p.id, $2::double precision, $3::double precision, $4::double precision
               from public.profiles p where p.id = any($1::uuid[]) order by p.id
             on conflict (profile_id) do update set games = r.games
             returning *",
        )
        .bind(uuids(profile_ids))
        .bind(START_GLICKO.rating)
        .bind(START_GLICKO.deviation)
        .bind(START_GLICKO.volatility)
        .fetch_all(&mut **t)
        .await?;
        rows.iter().map(to_rating).collect()
    }

    pub async fn ratings_lock_all(t: &mut PgTx<'_>) -> Result<Vec<BgRatingRow>, StoreError> {
        run_as(t, None).await?;
        let rows = sqlx::query("select * from public.battlegrounds_ratings order by profile_id for update")
            .fetch_all(&mut **t)
            .await?;
        rows.iter().map(to_rating).collect()
    }

    pub async fn ratings_put(t: &mut PgTx<'_>, rows: &[BgRatingRow]) -> Result<(), StoreError> {
        run_as(t, None).await?;
        let of = |pick: fn(&BgRatingRow) -> f64| -> Vec<f64> { rows.iter().map(pick).collect() };
        sqlx::query(
            "update public.battlegrounds_ratings r
                set rating = n.rating, deviation = n.deviation, volatility = n.volatility, games = n.games,
                    top_places = n.top_places, hand_set = n.hand_set,
                    last_game_at = to_timestamp(n.last_game_at / 1000.0)
               from unnest($1::uuid[], $2::double precision[], $3::double precision[], $4::double precision[],
                           $5::integer[], $6::integer[], $7::boolean[], $8::double precision[])
                 as n(profile_id, rating, deviation, volatility, games, top_places, hand_set, last_game_at)
              where r.profile_id = n.profile_id",
        )
        .bind(rows.iter().map(|row| row.profile_id.clone()).collect::<Vec<_>>())
        .bind(of(|row| row.glicko.rating))
        .bind(of(|row| row.glicko.deviation))
        .bind(of(|row| row.glicko.volatility))
        .bind(rows.iter().map(|row| row.games).collect::<Vec<_>>())
        .bind(rows.iter().map(|row| row.top_places).collect::<Vec<_>>())
        .bind(rows.iter().map(|row| row.hand_set).collect::<Vec<_>>())
        .bind(
            rows.iter()
                .map(|row| row.last_game_at.map(|at| at as f64))
                .collect::<Vec<_>>(),
        )
        .execute(&mut **t)
        .await?;
        Ok(())
    }

    pub async fn seats_rated(
        t: &mut PgTx<'_>,
        game_id: &str,
        seats: &[(usize, f64, f64)],
    ) -> Result<(), StoreError> {
        run_as(t, None).await?;
        let places = seats
            .iter()
            .map(|(seat, ..)| i16::try_from(*seat).map_err(|error| StoreError::Other(error.to_string())))
            .collect::<Result<Vec<_>, _>>()?;
        sqlx::query(
            "update public.battlegrounds_seats t set rating_before = s.before, rating_after = s.after
               from unnest($2::smallint[], $3::double precision[], $4::double precision[])
                 as s(seat, before, after)
              where t.game_id = $1::uuid and t.seat = s.seat",
        )
        .bind(game_id)
        .bind(places)
        .bind(seats.iter().map(|(_, before, _)| *before).collect::<Vec<_>>())
        .bind(seats.iter().map(|(.., after)| *after).collect::<Vec<_>>())
        .execute(&mut **t)
        .await?;
        Ok(())
    }

    /// `$1` the fewest games and `$2` whether the server is strict.
    const LISTED: &str = "from public.battlegrounds_ratings r join public.profiles u on u.id = r.profile_id
          where r.games >= $1::integer and not (r.hand_set and $2::boolean) and u.status <> 'banned' and not u.away";

    pub async fn board(
        t: &mut PgTx<'_>,
        rule: BgBoardRule,
        after: Option<&BgBoardCursor>,
        limit: usize,
    ) -> Result<Vec<BgBoardRow>, StoreError> {
        run_as(t, None).await?;
        let edge = if after.is_some() {
            "and r.rating <= $4::double precision
             and (r.rating < $4::double precision or r.profile_id > $5::uuid)"
        } else {
            ""
        };
        let statement = format!(
            "select r.*, u.username_base, u.username_tag {LISTED} {edge}
              order by r.rating desc, r.profile_id limit $3::bigint"
        );
        let mut query = sqlx::query(sqlx::AssertSqlSafe(statement))
            .bind(rule.min_games)
            .bind(rule.strict)
            .bind(i64::try_from(limit).unwrap_or(i64::MAX));
        if let Some(after) = after {
            query = query.bind(after.rating).bind(after.profile_id.as_str());
        }
        let rows = query.fetch_all(&mut **t).await?;
        rows.iter()
            .map(|row| {
                let base: String = row.try_get("username_base")?;
                let tag = row.try_get::<Option<i32>, _>("username_tag")?.map(i64::from);
                Ok(BgBoardRow {
                    username: render_username(&base, tag),
                    row: to_rating(row)?,
                })
            })
            .collect()
    }

    pub async fn board_ahead(
        t: &mut PgTx<'_>,
        rule: BgBoardRule,
        at: &BgBoardCursor,
    ) -> Result<i64, StoreError> {
        run_as(t, None).await?;
        let statement = format!(
            "select count(*) as ahead {LISTED} and r.rating >= $3::double precision
                and (r.rating > $3::double precision or r.profile_id < $4::uuid)"
        );
        let row = sqlx::query(sqlx::AssertSqlSafe(statement))
            .bind(rule.min_games)
            .bind(rule.strict)
            .bind(at.rating)
            .bind(at.profile_id.as_str())
            .fetch_one(&mut **t)
            .await?;
        Ok(row.try_get("ahead")?)
    }
}

mod fake {
    use super::{BgBoardCursor, BgBoardRow, BgBoardRule, BgRatingRow, BgTicketRow};
    use crate::battlegrounds::store::BgTables;
    use crate::db::fake::{FakeTables, FakeTx};
    use crate::db::store::{ProfileStatus, StoreError};

    fn call<'t>(f: &'t mut FakeTx<'_>, method: &str) -> Result<&'t mut BgTables, StoreError> {
        crate::db::fake::call(f, method)?;
        Ok(&mut f.tables().battlegrounds)
    }

    /// The fake runs one transaction at a time.
    pub fn queue_lock_account(f: &mut FakeTx<'_>, _profile_id: &str) -> Result<(), StoreError> {
        call(f, "battlegrounds.queueLockAccount")?;
        Ok(())
    }

    pub fn ticket_insert(f: &mut FakeTx<'_>, row: &BgTicketRow) -> Result<bool, StoreError> {
        let tables = call(f, "battlegrounds.ticketInsert")?;
        let free = tables
            .tickets
            .iter()
            .all(|held| held.profile_id != row.profile_id);
        if free {
            tables.tickets.push(row.clone());
        }
        Ok(free)
    }

    pub fn ticket_of(f: &mut FakeTx<'_>, profile_id: &str) -> Result<Option<BgTicketRow>, StoreError> {
        let tables = call(f, "battlegrounds.ticketOf")?;
        Ok(tables
            .tickets
            .iter()
            .find(|row| row.profile_id == profile_id)
            .cloned())
    }

    pub fn tickets(f: &mut FakeTx<'_>) -> Result<Vec<BgTicketRow>, StoreError> {
        let mut rows = call(f, "battlegrounds.tickets")?.tickets.clone();
        rows.sort_by(|a, b| (a.enqueued_at, &a.id).cmp(&(b.enqueued_at, &b.id)));
        Ok(rows)
    }

    pub fn tickets_any(f: &mut FakeTx<'_>) -> Result<bool, StoreError> {
        Ok(!call(f, "battlegrounds.ticketsAny")?.tickets.is_empty())
    }

    fn remove(tables: &mut BgTables, gone: impl Fn(&BgTicketRow) -> bool) -> u64 {
        let before = tables.tickets.len();
        tables.tickets.retain(|row| !gone(row));
        u64::try_from(before - tables.tickets.len()).unwrap_or(0)
    }

    pub fn tickets_take(f: &mut FakeTx<'_>, ids: &[String]) -> Result<u64, StoreError> {
        Ok(remove(call(f, "battlegrounds.ticketsTake")?, |row| {
            ids.contains(&row.id)
        }))
    }

    pub fn tickets_drop(f: &mut FakeTx<'_>, profile_ids: &[String]) -> Result<u64, StoreError> {
        Ok(remove(call(f, "battlegrounds.ticketsDrop")?, |row| {
            profile_ids.contains(&row.profile_id)
        }))
    }

    fn sorted<'t>(rows: impl Iterator<Item = &'t BgRatingRow>) -> Vec<BgRatingRow> {
        let mut rows: Vec<BgRatingRow> = rows.cloned().collect();
        rows.sort_by(|a, b| a.profile_id.cmp(&b.profile_id));
        rows
    }

    fn rated(ratings: &[BgRatingRow], profile_ids: &[String]) -> Vec<BgRatingRow> {
        sorted(ratings.iter().filter(|row| profile_ids.contains(&row.profile_id)))
    }

    pub fn ratings_of(f: &mut FakeTx<'_>, profile_ids: &[String]) -> Result<Vec<BgRatingRow>, StoreError> {
        Ok(rated(&call(f, "battlegrounds.ratingsOf")?.ratings, profile_ids))
    }

    pub fn ratings_lock(f: &mut FakeTx<'_>, profile_ids: &[String]) -> Result<Vec<BgRatingRow>, StoreError> {
        call(f, "battlegrounds.ratingsLock")?;
        let tables = f.tables();
        for id in profile_ids {
            let exists = tables.profiles.iter().any(|profile| profile.id == *id);
            let ratings = &mut tables.battlegrounds.ratings;
            if exists && ratings.iter().all(|row| row.profile_id != *id) {
                ratings.push(BgRatingRow::start(id));
            }
        }
        Ok(rated(&tables.battlegrounds.ratings, profile_ids))
    }

    pub fn ratings_lock_all(f: &mut FakeTx<'_>) -> Result<Vec<BgRatingRow>, StoreError> {
        Ok(sorted(call(f, "battlegrounds.ratingsLockAll")?.ratings.iter()))
    }

    pub fn ratings_put(f: &mut FakeTx<'_>, rows: &[BgRatingRow]) -> Result<(), StoreError> {
        let tables = call(f, "battlegrounds.ratingsPut")?;
        for held in &mut tables.ratings {
            if let Some(row) = rows.iter().find(|row| row.profile_id == held.profile_id) {
                *held = row.clone();
            }
        }
        Ok(())
    }

    pub fn seats_rated(
        f: &mut FakeTx<'_>,
        game_id: &str,
        seats: &[(usize, f64, f64)],
    ) -> Result<(), StoreError> {
        let tables = call(f, "battlegrounds.seatsRated")?;
        let held = tables.games.iter_mut().filter(|row| row.id == game_id);
        for row in held {
            for (seat, before, after) in seats {
                row.seats[*seat].rated = Some((*before, *after));
            }
        }
        Ok(())
    }

    /// Every row the board lists, in its order.
    fn listed(tables: &FakeTables, rule: BgBoardRule) -> Vec<BgBoardRow> {
        let mut rows: Vec<BgBoardRow> = tables
            .battlegrounds
            .ratings
            .iter()
            .filter(|row| row.games >= rule.min_games && !(rule.strict && row.hand_set))
            .filter_map(|row| {
                let profile = tables
                    .profiles
                    .iter()
                    .find(|profile| profile.id == row.profile_id)?;
                (profile.status != ProfileStatus::Banned).then(|| BgBoardRow {
                    username: profile.username(),
                    row: row.clone(),
                })
            })
            .collect();
        rows.sort_by(|a, b| {
            (b.row.glicko.rating.total_cmp(&a.row.glicko.rating))
                .then_with(|| a.row.profile_id.cmp(&b.row.profile_id))
        });
        rows
    }

    /// Whether the board has `row` before `at`.
    fn ahead(row: &BgBoardRow, at: &BgBoardCursor) -> bool {
        let rating = row.row.glicko.rating;
        rating > at.rating || (rating == at.rating && row.row.profile_id < at.profile_id)
    }

    pub fn board(
        f: &mut FakeTx<'_>,
        rule: BgBoardRule,
        after: Option<&BgBoardCursor>,
        limit: usize,
    ) -> Result<Vec<BgBoardRow>, StoreError> {
        call(f, "battlegrounds.board")?;
        let past =
            |row: &BgBoardRow| after.is_none_or(|at| !ahead(row, at) && row.row.profile_id != at.profile_id);
        Ok(listed(f.tables(), rule)
            .into_iter()
            .filter(past)
            .take(limit)
            .collect())
    }

    pub fn board_ahead(f: &mut FakeTx<'_>, rule: BgBoardRule, at: &BgBoardCursor) -> Result<i64, StoreError> {
        call(f, "battlegrounds.boardAhead")?;
        let count = listed(f.tables(), rule)
            .iter()
            .filter(|row| ahead(row, at))
            .count();
        Ok(i64::try_from(count).unwrap_or(i64::MAX))
    }
}
