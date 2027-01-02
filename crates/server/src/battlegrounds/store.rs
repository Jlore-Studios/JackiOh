//! `public.battlegrounds_games` and `public.battlegrounds_seats` (migrations 0132, 0137, 0143), on Postgres and in the
//! fake. The queue's and the ratings' tables are `ranked_store`'s, the statistics' `stats_store`'s.

use std::collections::BTreeMap;

use jackioh_run::battlegrounds::BgStatKind;
use jackioh_shared::loadout::Loadout;
use jackioh_shared::ranked::battlegrounds_stats::BgCardTotal;

use crate::battlegrounds::lobby_store::{BgLobby, remove_lobby_seats};
use crate::battlegrounds::puzzles::store::BgPuzzleTables;
use crate::battlegrounds::ranked_store::{BgRatingRow, BgTicketRow};
use crate::battlegrounds::stats_store::{BgHistoryRow, BgPlayerHeroRow, BgPublished};
use crate::db::store::{StoreResult, Tx};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BgSeatRow {
    /// None for a bot's, and for a deleted account's once it is over.
    pub profile_id: Option<String>,
    /// Dealt to a bot, whoever plays it now.
    pub bot: bool,
    /// The ladder bot on a bot's seat (R9257000); none for the dev route's, which nobody holds.
    pub bot_profile_id: Option<String>,
    pub hero: Option<String>,
    pub place: Option<i32>,
    /// R9256005: its person is free.
    pub over: bool,
    /// R9257001: its owner's rating before and after the game, both or neither.
    pub rated: Option<(f64, f64)>,
    /// R9962000: what it wears, frozen as the game starts and cleared as it ends; none wears the defaults. A save
    /// never changes it.
    pub loadout: Option<Loadout>,
}

impl BgSeatRow {
    /// Whose seat it is, for the seat ledger and the rating: its person, else its ladder bot.
    pub fn owner(&self) -> Option<&str> {
        self.profile_id.as_deref().or(self.bot_profile_id.as_deref())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct BgGameRow {
    pub id: String,
    pub version: i64,
    pub content_version: String,
    /// The lobby as JSON, exactly while the game runs.
    pub state: Option<String>,
    pub created_at: i64,
    pub saved_at: i64,
    pub ended_at: Option<i64>,
    pub voided: bool,
    /// R9257001: whether its end rates its seats.
    pub ranked: bool,
    /// In seat order.
    pub seats: Vec<BgSeatRow>,
}

impl BgGameRow {
    pub fn seat_of(&self, profile_id: &str) -> Option<usize> {
        self.seats
            .iter()
            .position(|seat| seat.profile_id.as_deref() == Some(profile_id))
    }
}

/// Where a friend plays, as the friends list reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BgStanding {
    pub game_id: String,
    pub closed: bool,
}

/// One write of a live game: `state` for the lobby as it stands, none to end the game at `at`.
#[derive(Clone, Debug)]
pub struct BgSave {
    pub id: String,
    /// The version the writer last held; the row's is one more after it.
    pub held: i64,
    pub content_version: String,
    pub state: Option<String>,
    pub at: i64,
    pub voided: bool,
    pub seats: Vec<BgSeatRow>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BgTables {
    pub games: Vec<BgGameRow>,
    pub lobbies: Vec<BgLobby>,
    pub ratings: Vec<BgRatingRow>,
    pub tickets: Vec<BgTicketRow>,
    pub histories: Vec<BgHistoryRow>,
    pub heroes: Vec<BgPlayerHeroRow>,
    /// By patch, kind and id.
    pub totals: BTreeMap<(String, BgStatKind, String), BgCardTotal>,
    /// By patch.
    pub published: BTreeMap<String, BgPublished>,
    pub puzzles: BgPuzzleTables,
}

macro_rules! bg_dispatch {
    ($self:ident, $name:ident ( $($arg:expr),* $(,)? )) => {
        match $self {
            Tx::Pg(t) => pg::$name(t, $($arg),*).await,
            Tx::Fake(f) => fake::$name(f, $($arg),*),
        }
    };
}

impl Tx<'_> {
    pub async fn battlegrounds_create(&mut self, row: &BgGameRow) -> StoreResult<()> {
        bg_dispatch!(self, create(row))
    }

    pub async fn battlegrounds_get(&mut self, id: &str) -> StoreResult<Option<BgGameRow>> {
        bg_dispatch!(self, get(id))
    }

    /// R9256002: false, and nothing written, when another server holds the game now or it has ended.
    /// The write that ends a custom lobby's game opens the lobby again (R9258003).
    pub async fn battlegrounds_save(&mut self, save: &BgSave) -> StoreResult<bool> {
        let saved: bool = bg_dispatch!(self, save(save))?;
        if saved && save.state.is_none() {
            self.bg_lobbies_reopen(&save.id, save.at).await?;
        }
        Ok(saved)
    }

    /// `battlegrounds_save` of a ranked game, which no lobby holds.
    pub async fn battlegrounds_save_ranked(&mut self, save: &BgSave) -> StoreResult<bool> {
        bg_dispatch!(self, save(save))
    }

    /// R9258005: games not over, one no server holds yet among them.
    pub async fn battlegrounds_live_count(&mut self) -> StoreResult<i64> {
        bg_dispatch!(self, live_count())
    }

    /// R9256002: takes a live game to play on, its version one more.
    pub async fn battlegrounds_claim(&mut self, id: &str, held: i64, at: i64) -> StoreResult<bool> {
        bg_dispatch!(self, claim(id, held, at))
    }

    pub async fn battlegrounds_live_for(&mut self, profile_id: &str) -> StoreResult<Option<String>> {
        bg_dispatch!(self, live_for(profile_id))
    }

    /// Those of `profile_ids`, people and ladder bots, in a live game.
    pub async fn battlegrounds_playing(&mut self, profile_ids: &[String]) -> StoreResult<Vec<String>> {
        bg_dispatch!(self, playing(profile_ids))
    }

    /// R9939001: the live game of each of `profile_ids`, people and ladder bots, by who holds the seat, and whether it
    /// is closed to `viewer`: a seat of it is theirs, or a block stands between them and someone dealt one.
    pub async fn battlegrounds_watchable(
        &mut self,
        viewer: &str,
        profile_ids: &[String],
    ) -> StoreResult<BTreeMap<String, BgStanding>> {
        bg_dispatch!(self, watchable(viewer, profile_ids))
    }

    /// R9939001: whether `viewer` may watch `friend` in `game_id`, as one read: the game is live, the friend was dealt a
    /// seat in it and the viewer none, and no block stands between the viewer and anyone who was. A friend who is out
    /// counts, so a watch that goes on after their place outlives a dropped socket.
    pub async fn battlegrounds_may_watch(
        &mut self,
        viewer: &str,
        friend: &str,
        game_id: &str,
    ) -> StoreResult<bool> {
        bg_dispatch!(self, may_watch(viewer, friend, game_id))
    }

    /// Every live seat of a person or a ladder bot, as profile and game.
    pub async fn battlegrounds_live_seats(&mut self) -> StoreResult<Vec<(String, String)>> {
        bg_dispatch!(self, live_seats())
    }

    /// Live games last saved before `before`, the oldest first.
    pub async fn battlegrounds_stale(&mut self, before: i64) -> StoreResult<Vec<String>> {
        bg_dispatch!(self, stale(before))
    }
}

/// 0132's `battlegrounds_seats_filled_unless_over_check`.
pub fn refuse_live_seat(tables: &BgTables, profile_id: &str) -> StoreResult<()> {
    match fake::live_game(tables, profile_id) {
        Some(row) => Err(format!(
            "battlegrounds_seats_filled_unless_over_check: profile {profile_id} plays in {}",
            row.id
        )
        .into()),
        None => Ok(()),
    }
}

/// `on delete set null` for the game seats, and the cascades of 0133 (its lobby seat), 0137 (its rating and its
/// ticket) and 0139 (its games and its heroes).
pub fn remove_rows(tables: &mut BgTables, profile_id: &str) {
    tables.ratings.retain(|row| row.profile_id != profile_id);
    tables.tickets.retain(|row| row.profile_id != profile_id);
    tables.histories.retain(|row| row.profile_id != profile_id);
    tables.heroes.retain(|row| row.profile_id != profile_id);
    tables.puzzles.attempts.retain(|row| row.profile_id != profile_id);
    tables.puzzles.profiles.retain(|row| row.profile_id != profile_id);
    tables
        .puzzles
        .hall_solves
        .retain(|(profile, _, _)| profile != profile_id);
    for seat in tables.games.iter_mut().flat_map(|row| &mut row.seats) {
        if seat.profile_id.as_deref() == Some(profile_id) {
            seat.profile_id = None;
        }
        if seat.bot_profile_id.as_deref() == Some(profile_id) {
            seat.bot_profile_id = None;
        }
    }
    remove_lobby_seats(&mut tables.lobbies, profile_id);
}

mod pg {
    use std::collections::BTreeMap;

    use sqlx::Row;
    use sqlx::types::Json;
    use time::OffsetDateTime;

    use super::{BgGameRow, BgSave, BgSeatRow, BgStanding, Loadout};
    use crate::auth::is_uuid;
    use crate::db::pg::{PgTx, ms_of, run_as, uuid_text, uuid_text_or_null};
    use crate::db::store::StoreError;
    use crate::seal;

    struct SeatColumns {
        seats: Vec<i16>,
        profiles: Vec<Option<String>>,
        bots: Vec<bool>,
        bot_profiles: Vec<Option<String>>,
        heroes: Vec<Option<String>>,
        places: Vec<Option<i16>>,
        overs: Vec<bool>,
    }

    fn columns(rows: &[BgSeatRow]) -> Result<SeatColumns, StoreError> {
        let small = |value: i64| i16::try_from(value).map_err(|error| StoreError::Other(error.to_string()));
        Ok(SeatColumns {
            seats: (0..).take(rows.len()).map(small).collect::<Result<_, _>>()?,
            profiles: rows.iter().map(|row| row.profile_id.clone()).collect(),
            bots: rows.iter().map(|row| row.bot).collect(),
            bot_profiles: rows.iter().map(|row| row.bot_profile_id.clone()).collect(),
            heroes: rows.iter().map(|row| row.hero.clone()).collect(),
            places: rows
                .iter()
                .map(|row| row.place.map(|place| small(place.into())).transpose())
                .collect::<Result<_, _>>()?,
            overs: rows.iter().map(|row| row.over).collect(),
        })
    }

    fn sealed(t: &PgTx<'_>, id: &str, state: Option<&str>) -> Result<Option<Vec<u8>>, StoreError> {
        state
            .map(|state| t.keys.seal_text(seal::BATTLEGROUNDS_STATE, id, state))
            .transpose()
            .map_err(StoreError::from)
    }

    pub async fn create(t: &mut PgTx<'_>, row: &BgGameRow) -> Result<(), StoreError> {
        run_as(t, None).await?;
        let state = sealed(t, &row.id, row.state.as_deref())?;
        sqlx::query(
            "insert into public.battlegrounds_games (id, version, content_version, state, created_at, saved_at,
                                                     ranked)
             values ($1::uuid, $2::bigint, $3::text, $4::bytea,
                     to_timestamp($5::double precision / 1000.0), to_timestamp($6::double precision / 1000.0),
                     $7::boolean)",
        )
        .bind(row.id.as_str())
        .bind(row.version)
        .bind(row.content_version.as_str())
        .bind(state)
        .bind(row.created_at)
        .bind(row.saved_at)
        .bind(row.ranked)
        .execute(&mut **t)
        .await?;
        let seats = columns(&row.seats)?;
        let loadouts: Vec<Option<Json<&Loadout>>> = row
            .seats
            .iter()
            .map(|seat| seat.loadout.as_ref().map(Json))
            .collect();
        sqlx::query(
            "insert into public.battlegrounds_seats (game_id, seat, profile_id, bot, hero, place, over,
                                                     bot_profile_id, loadout)
             select $1::uuid, s.*
               from unnest($2::smallint[], $3::uuid[], $4::boolean[], $5::text[], $6::smallint[], $7::boolean[],
                           $8::uuid[], $9::jsonb[])
                 as s(seat, profile_id, bot, hero, place, over, bot_profile_id, loadout)",
        )
        .bind(row.id.as_str())
        .bind(seats.seats)
        .bind(seats.profiles)
        .bind(seats.bots)
        .bind(seats.heroes)
        .bind(seats.places)
        .bind(seats.overs)
        .bind(seats.bot_profiles)
        .bind(loadouts)
        .execute(&mut **t)
        .await?;
        Ok(())
    }

    pub async fn get(t: &mut PgTx<'_>, id: &str) -> Result<Option<BgGameRow>, StoreError> {
        run_as(t, None).await?;
        if !is_uuid(id) {
            return Ok(None);
        }
        let Some(row) = sqlx::query(
            "select id, version, content_version, state, created_at, saved_at, ended_at, voided, ranked
               from public.battlegrounds_games where id = $1::uuid",
        )
        .bind(id)
        .fetch_optional(&mut **t)
        .await?
        else {
            return Ok(None);
        };
        let seats = sqlx::query(
            "select profile_id, bot, bot_profile_id, hero, place, over, rating_before, rating_after, loadout
               from public.battlegrounds_seats
              where game_id = $1::uuid order by seat",
        )
        .bind(id)
        .fetch_all(&mut **t)
        .await?;
        let id = uuid_text(&row, "id")?;
        let state: Option<Vec<u8>> = row.try_get("state")?;
        let ended_at: Option<OffsetDateTime> = row.try_get("ended_at")?;
        Ok(Some(BgGameRow {
            version: row.try_get("version")?,
            content_version: row.try_get("content_version")?,
            state: state
                .map(|state| t.keys.open_text(seal::BATTLEGROUNDS_STATE, &id, &state))
                .transpose()
                .map_err(StoreError::from)?,
            created_at: ms_of(row.try_get("created_at")?),
            saved_at: ms_of(row.try_get("saved_at")?),
            ended_at: ended_at.map(ms_of),
            voided: row.try_get("voided")?,
            ranked: row.try_get("ranked")?,
            seats: seats
                .iter()
                .map(|seat| {
                    Ok(BgSeatRow {
                        profile_id: uuid_text_or_null(seat, "profile_id")?,
                        bot: seat.try_get("bot")?,
                        bot_profile_id: uuid_text_or_null(seat, "bot_profile_id")?,
                        hero: seat.try_get("hero")?,
                        place: seat.try_get::<Option<i16>, _>("place")?.map(i32::from),
                        over: seat.try_get("over")?,
                        rated: seat
                            .try_get::<Option<f64>, _>("rating_before")?
                            .zip(seat.try_get("rating_after")?),
                        loadout: seat
                            .try_get::<Option<Json<Loadout>>, _>("loadout")?
                            .map(|Json(loadout)| loadout),
                    })
                })
                .collect::<Result<_, StoreError>>()?,
            id,
        }))
    }

    pub async fn save(t: &mut PgTx<'_>, save: &BgSave) -> Result<bool, StoreError> {
        run_as(t, None).await?;
        if !is_uuid(&save.id) {
            return Ok(false);
        }
        let state = sealed(t, &save.id, save.state.as_deref())?;
        let seats = columns(&save.seats)?;
        let saved: bool = sqlx::query_scalar(
            "with game as (
               update public.battlegrounds_games
                  set version = version + 1, content_version = $3::text, state = $4::bytea, voided = $6::boolean,
                      saved_at = to_timestamp($5::double precision / 1000.0),
                      ended_at = case when $4::bytea is null
                                      then to_timestamp($5::double precision / 1000.0) end
                where id = $1::uuid and version = $2::bigint and ended_at is null
               returning id),
             seated as (
               update public.battlegrounds_seats t
                  set hero = s.hero, place = s.place, over = s.over,
                      loadout = case when $4::bytea is null then null else t.loadout end
                 from game, unnest($7::smallint[], $8::text[], $9::smallint[], $10::boolean[])
                   as s(seat, hero, place, over)
                where t.game_id = game.id and t.seat = s.seat
                  and ((t.hero, t.place, t.over) is distinct from (s.hero, s.place, s.over)
                       or ($4::bytea is null and t.loadout is not null)))
             select exists (select from game)",
        )
        .bind(save.id.as_str())
        .bind(save.held)
        .bind(save.content_version.as_str())
        .bind(state)
        .bind(save.at)
        .bind(save.voided)
        .bind(seats.seats)
        .bind(seats.heroes)
        .bind(seats.places)
        .bind(seats.overs)
        .fetch_one(&mut **t)
        .await?;
        Ok(saved)
    }

    pub async fn claim(t: &mut PgTx<'_>, id: &str, held: i64, at: i64) -> Result<bool, StoreError> {
        run_as(t, None).await?;
        let done = sqlx::query(
            "update public.battlegrounds_games
                set version = version + 1, saved_at = to_timestamp($3::double precision / 1000.0)
              where id = $1::uuid and version = $2::bigint and ended_at is null",
        )
        .bind(id)
        .bind(held)
        .bind(at)
        .execute(&mut **t)
        .await?;
        Ok(done.rows_affected() == 1)
    }

    pub async fn live_count(t: &mut PgTx<'_>) -> Result<i64, StoreError> {
        run_as(t, None).await?;
        let row = sqlx::query(
            "select count(*)::bigint as n from public.battlegrounds_games where ended_at is null",
        )
        .fetch_one(&mut **t)
        .await?;
        Ok(row.try_get("n")?)
    }

    pub async fn live_for(t: &mut PgTx<'_>, profile_id: &str) -> Result<Option<String>, StoreError> {
        run_as(t, Some(profile_id)).await?;
        if !is_uuid(profile_id) {
            return Ok(None);
        }
        let row = sqlx::query(
            "select game_id from public.battlegrounds_seats where profile_id = $1::uuid and not over",
        )
        .bind(profile_id)
        .fetch_optional(&mut **t)
        .await?;
        row.as_ref().map(|row| uuid_text(row, "game_id")).transpose()
    }

    pub async fn playing(t: &mut PgTx<'_>, profile_ids: &[String]) -> Result<Vec<String>, StoreError> {
        run_as(t, None).await?;
        let ids: Vec<&str> = profile_ids
            .iter()
            .map(String::as_str)
            .filter(|id| is_uuid(id))
            .collect();
        let rows = sqlx::query(
            "select coalesce(profile_id, bot_profile_id) as holder from public.battlegrounds_seats
              where (profile_id = any($1::uuid[]) or bot_profile_id = any($1::uuid[])) and not over
              order by holder",
        )
        .bind(ids)
        .fetch_all(&mut **t)
        .await?;
        rows.iter().map(|row| uuid_text(row, "holder")).collect()
    }

    pub async fn watchable(
        t: &mut PgTx<'_>,
        viewer: &str,
        profile_ids: &[String],
    ) -> Result<BTreeMap<String, BgStanding>, StoreError> {
        let ids: Vec<&str> = profile_ids
            .iter()
            .map(String::as_str)
            .filter(|id| is_uuid(id))
            .collect();
        if ids.is_empty() || !is_uuid(viewer) {
            return Ok(BTreeMap::new());
        }
        run_as(t, None).await?;
        let rows = sqlx::query(
            "select coalesce(s.profile_id, s.bot_profile_id) as holder, s.game_id,
                    exists (select 1 from public.battlegrounds_seats o
                             where o.game_id = s.game_id
                               and ($1::uuid in (o.profile_id, o.bot_profile_id)
                                    or exists (select 1 from public.blocks k
                                                where (k.blocker = $1::uuid
                                                       and k.blocked in (o.profile_id, o.bot_profile_id))
                                                   or (k.blocked = $1::uuid
                                                       and k.blocker in (o.profile_id, o.bot_profile_id)))))
                      as closed
               from public.battlegrounds_seats s
              where (s.profile_id = any($2::uuid[]) or s.bot_profile_id = any($2::uuid[])) and not s.over",
        )
        .bind(viewer)
        .bind(ids)
        .fetch_all(&mut **t)
        .await?;
        rows.iter()
            .map(|row| {
                Ok((
                    uuid_text(row, "holder")?,
                    BgStanding {
                        game_id: uuid_text(row, "game_id")?,
                        closed: row.try_get("closed")?,
                    },
                ))
            })
            .collect()
    }

    pub async fn may_watch(
        t: &mut PgTx<'_>,
        viewer: &str,
        friend: &str,
        game_id: &str,
    ) -> Result<bool, StoreError> {
        if ![viewer, friend, game_id].into_iter().all(is_uuid) {
            return Ok(false);
        }
        run_as(t, None).await?;
        // `not exists`: a deleted account's seat has no owner, and a `<>` over its null would refuse everyone.
        let allowed = sqlx::query_scalar(
            "select exists (
                 select 1 from public.battlegrounds_games g
                  where g.id = $3::uuid and g.ended_at is null
                    and exists (select 1 from public.battlegrounds_seats s
                                 where s.game_id = g.id and coalesce(s.profile_id, s.bot_profile_id) = $2::uuid)
                    and not exists (
                        select 1 from public.battlegrounds_seats o
                         where o.game_id = g.id
                           and (coalesce(o.profile_id, o.bot_profile_id) = $1::uuid
                                or exists (select 1 from public.blocks k
                                            where (k.blocker = $1::uuid
                                                   and k.blocked = coalesce(o.profile_id, o.bot_profile_id))
                                               or (k.blocked = $1::uuid
                                                   and k.blocker = coalesce(o.profile_id, o.bot_profile_id))))))",
        )
        .bind(viewer)
        .bind(friend)
        .bind(game_id)
        .fetch_one(&mut **t)
        .await?;
        Ok(allowed)
    }

    pub async fn live_seats(t: &mut PgTx<'_>) -> Result<Vec<(String, String)>, StoreError> {
        run_as(t, None).await?;
        let rows = sqlx::query(
            "select coalesce(profile_id, bot_profile_id) as holder, game_id from public.battlegrounds_seats
              where (profile_id is not null or bot_profile_id is not null) and not over
              order by game_id, seat",
        )
        .fetch_all(&mut **t)
        .await?;
        rows.iter()
            .map(|row| Ok((uuid_text(row, "holder")?, uuid_text(row, "game_id")?)))
            .collect()
    }

    pub async fn stale(t: &mut PgTx<'_>, before: i64) -> Result<Vec<String>, StoreError> {
        run_as(t, None).await?;
        let rows = sqlx::query(
            "select id from public.battlegrounds_games
              where ended_at is null and saved_at < to_timestamp($1::double precision / 1000.0)
              order by saved_at, id",
        )
        .bind(before)
        .fetch_all(&mut **t)
        .await?;
        rows.iter().map(|row| uuid_text(row, "id")).collect()
    }
}

mod fake {
    use std::collections::BTreeMap;

    use super::{BgGameRow, BgSave, BgStanding, BgTables};
    use crate::db::fake::FakeTx;
    use crate::db::store::{BlockRow, StoreError};

    fn call<'t>(f: &'t mut FakeTx<'_>, method: &str) -> Result<&'t mut BgTables, StoreError> {
        crate::db::fake::call(f, method)?;
        Ok(&mut f.tables().battlegrounds)
    }

    pub fn live_game<'t>(tables: &'t BgTables, profile_id: &str) -> Option<&'t BgGameRow> {
        tables
            .games
            .iter()
            .find(|row| row.seat_of(profile_id).is_some_and(|seat| !row.seats[seat].over))
    }

    /// The same for a ladder bot too.
    fn holds(tables: &BgTables, id: &str) -> bool {
        let live = |row: &BgGameRow| {
            row.seats
                .iter()
                .any(|seat| !seat.over && seat.owner() == Some(id))
        };
        tables.games.iter().any(live)
    }

    pub fn create(f: &mut FakeTx<'_>, row: &BgGameRow) -> Result<(), StoreError> {
        let tables = call(f, "battlegrounds.create")?;
        if tables.games.iter().any(|held| held.id == row.id) {
            return Err(format!("battlegrounds_games_pkey: {}", row.id).into());
        }
        let owners: Vec<&str> = row.seats.iter().filter_map(|seat| seat.owner()).collect();
        for (index, id) in owners.iter().enumerate() {
            if owners[..index].contains(id) || holds(tables, id) {
                return Err(format!("battlegrounds_seats_live_key: {id} plays already").into());
            }
        }
        tables.games.push(row.clone());
        Ok(())
    }

    pub fn get(f: &mut FakeTx<'_>, id: &str) -> Result<Option<BgGameRow>, StoreError> {
        let tables = call(f, "battlegrounds.get")?;
        Ok(tables.games.iter().find(|row| row.id == id).cloned())
    }

    pub fn save(f: &mut FakeTx<'_>, save: &BgSave) -> Result<bool, StoreError> {
        let tables = call(f, "battlegrounds.save")?;
        let Some(row) = tables
            .games
            .iter_mut()
            .find(|row| row.id == save.id && row.version == save.held && row.ended_at.is_none())
        else {
            return Ok(false);
        };
        row.version += 1;
        row.content_version = save.content_version.clone();
        row.state = save.state.clone();
        row.voided = save.voided;
        row.saved_at = save.at;
        row.ended_at = save.state.is_none().then_some(save.at);
        for (held, seat) in row.seats.iter_mut().zip(&save.seats) {
            held.hero = seat.hero.clone();
            held.place = seat.place;
            held.over = seat.over;
            if save.state.is_none() {
                held.loadout = None;
            }
        }
        Ok(true)
    }

    pub fn claim(f: &mut FakeTx<'_>, id: &str, held: i64, at: i64) -> Result<bool, StoreError> {
        let tables = call(f, "battlegrounds.claim")?;
        let Some(row) = tables
            .games
            .iter_mut()
            .find(|row| row.id == id && row.version == held && row.ended_at.is_none())
        else {
            return Ok(false);
        };
        row.version += 1;
        row.saved_at = at;
        Ok(true)
    }

    pub fn live_count(f: &mut FakeTx<'_>) -> Result<i64, StoreError> {
        let tables = call(f, "battlegrounds.liveCount")?;
        Ok(tables.games.iter().filter(|row| row.ended_at.is_none()).count() as i64)
    }

    pub fn live_for(f: &mut FakeTx<'_>, profile_id: &str) -> Result<Option<String>, StoreError> {
        let tables = call(f, "battlegrounds.liveFor")?;
        Ok(live_game(tables, profile_id).map(|row| row.id.clone()))
    }

    pub fn playing(f: &mut FakeTx<'_>, profile_ids: &[String]) -> Result<Vec<String>, StoreError> {
        let tables = call(f, "battlegrounds.playing")?;
        let mut ids: Vec<String> = profile_ids
            .iter()
            .filter(|id| holds(tables, id))
            .cloned()
            .collect();
        ids.sort();
        ids.dedup();
        Ok(ids)
    }

    /// Whether a seat of `owner`'s keeps `viewer` out of its game: it is theirs, or a block stands between them.
    fn shuts_out(blocks: &[BlockRow], viewer: &str, owner: &str) -> bool {
        owner == viewer
            || blocks.iter().any(|block| {
                let pair = (block.blocker.as_str(), block.blocked.as_str());
                pair == (viewer, owner) || pair == (owner, viewer)
            })
    }

    pub fn watchable(
        f: &mut FakeTx<'_>,
        viewer: &str,
        profile_ids: &[String],
    ) -> Result<BTreeMap<String, BgStanding>, StoreError> {
        crate::db::fake::call(f, "battlegrounds.watchable")?;
        let tables = f.tables();
        let shut_by = |owner: &str| shuts_out(&tables.social.blocks, viewer, owner);
        let live = tables.battlegrounds.games.iter().flat_map(|row| {
            let seats = row.seats.iter().filter(|seat| !seat.over);
            seats.filter_map(move |seat| Some((seat.owner()?, row)))
        });
        Ok(live
            .filter(|(owner, _)| profile_ids.iter().any(|id| id == owner))
            .map(|(owner, row)| {
                let closed = row.seats.iter().filter_map(|seat| seat.owner()).any(shut_by);
                let game_id = row.id.clone();
                (owner.to_string(), BgStanding { game_id, closed })
            })
            .collect())
    }

    pub fn may_watch(
        f: &mut FakeTx<'_>,
        viewer: &str,
        friend: &str,
        game_id: &str,
    ) -> Result<bool, StoreError> {
        crate::db::fake::call(f, "battlegrounds.mayWatch")?;
        let tables = f.tables();
        let games = &tables.battlegrounds.games;
        let Some(row) = games
            .iter()
            .find(|row| row.id == game_id && row.ended_at.is_none())
        else {
            return Ok(false);
        };
        let owners = || row.seats.iter().filter_map(|seat| seat.owner());
        Ok(owners().any(|owner| owner == friend)
            && !owners().any(|owner| shuts_out(&tables.social.blocks, viewer, owner)))
    }

    pub fn live_seats(f: &mut FakeTx<'_>) -> Result<Vec<(String, String)>, StoreError> {
        let tables = call(f, "battlegrounds.liveSeats")?;
        let mut games: Vec<&BgGameRow> = tables.games.iter().collect();
        games.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(games
            .into_iter()
            .flat_map(|row| {
                row.seats
                    .iter()
                    .filter(|seat| !seat.over)
                    .filter_map(|seat| Some((seat.owner()?.to_string(), row.id.clone())))
            })
            .collect())
    }

    pub fn stale(f: &mut FakeTx<'_>, before: i64) -> Result<Vec<String>, StoreError> {
        let tables = call(f, "battlegrounds.stale")?;
        let mut games: Vec<&BgGameRow> = tables
            .games
            .iter()
            .filter(|row| row.ended_at.is_none() && row.saved_at < before)
            .collect();
        games.sort_by(|a, b| (a.saved_at, &a.id).cmp(&(b.saved_at, &b.id)));
        Ok(games.into_iter().map(|row| row.id.clone()).collect())
    }
}
