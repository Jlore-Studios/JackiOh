//! `public.battlegrounds_lobbies` and `public.battlegrounds_lobby_seats` (migration 0133), on Postgres and in the
//! fake.

use std::collections::BTreeMap;

use jackioh_run::battlegrounds::BgPace;

use crate::config::BG_LOBBY_TTL_MS;
use crate::db::store::{StoreResult, Tx};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BgLobbySeat {
    Person {
        profile_id: String,
        ready: bool,
        /// The revision that seated them, which orders who is host next (R9258000).
        joined: i64,
    },
    /// By strength.
    Bot(usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BgLobby {
    pub code: String,
    /// In seat order, none for an empty one.
    pub seats: Vec<Option<BgLobbySeat>>,
    pub pace: BgPace,
    pub rev: i64,
    pub created_at: i64,
    pub expires_at: i64,
    /// The game it plays now.
    pub game_id: Option<String>,
}

impl BgLobby {
    pub fn open_at(&self, now: i64) -> bool {
        self.game_id.is_some() || self.expires_at > now
    }

    /// Who is in it, the longest seated first: the first is the host.
    pub fn people(&self) -> Vec<&str> {
        let mut people: Vec<(i64, &str)> = self
            .seats
            .iter()
            .flatten()
            .filter_map(|seat| match seat {
                BgLobbySeat::Person {
                    profile_id, joined, ..
                } => Some((*joined, profile_id.as_str())),
                BgLobbySeat::Bot(_) => None,
            })
            .collect();
        people.sort_unstable();
        people.into_iter().map(|(_, id)| id).collect()
    }

    pub fn is_host(&self, profile_id: &str) -> bool {
        self.people().first() == Some(&profile_id)
    }

    pub fn seat_of(&self, profile_id: &str) -> Option<usize> {
        self.seats.iter().position(
            |seat| matches!(seat, Some(BgLobbySeat::Person { profile_id: held, .. }) if held == profile_id),
        )
    }

    pub fn empty_seat(&self) -> Option<usize> {
        self.seats.iter().position(Option::is_none)
    }

    pub fn free(&mut self, profile_id: &str) {
        if let Some(seat) = self.seat_of(profile_id) {
            self.seats[seat] = None;
        }
    }

    pub fn unready_all(&mut self) {
        for seat in self.seats.iter_mut().flatten() {
            if let BgLobbySeat::Person { ready, .. } = seat {
                *ready = false;
            }
        }
    }

    /// R9258000: the next revision, its time out from `now`.
    pub fn stamped(self, now: i64) -> BgLobby {
        BgLobby {
            rev: self.rev + 1,
            expires_at: now + BG_LOBBY_TTL_MS,
            ..self
        }
    }
}

/// A lobby and its people's usernames, by profile id.
pub type NamedLobby = (BgLobby, BTreeMap<String, String>);

/// How a write came out. After any but `Done` the transaction is not to be committed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BgLobbyWrite {
    Done,
    /// Another write came first; of a new lobby, its code is taken.
    Changed,
    /// Someone in it is in another lobby.
    InLobby,
}

macro_rules! lobby_dispatch {
    ($self:ident, $name:ident ( $($arg:expr),* $(,)? )) => {
        match $self {
            Tx::Pg(t) => pg::$name(t, $($arg),*).await,
            Tx::Fake(f) => fake::$name(f, $($arg),*),
        }
    };
}

impl Tx<'_> {
    pub async fn bg_lobbies_create(&mut self, lobby: &BgLobby) -> StoreResult<BgLobbyWrite> {
        lobby_dispatch!(self, create(lobby))
    }

    pub async fn bg_lobbies_get(&mut self, code: &str) -> StoreResult<Option<BgLobby>> {
        Ok(self.bg_lobbies_get_named(code).await?.map(|(lobby, _)| lobby))
    }

    /// Seats and names of one instant: one statement, since under READ COMMITTED two could see an account
    /// go between them.
    pub async fn bg_lobbies_get_named(&mut self, code: &str) -> StoreResult<Option<NamedLobby>> {
        lobby_dispatch!(self, get_named(code))
    }

    /// The lobbies those people are in, by code.
    pub async fn bg_lobbies_of(&mut self, profile_ids: &[String]) -> StoreResult<Vec<BgLobby>> {
        lobby_dispatch!(self, of(profile_ids))
    }

    /// The lobby `profile_id` is in, nobody else writing it until the transaction ends.
    pub async fn bg_lobbies_lock_of(&mut self, profile_id: &str) -> StoreResult<Option<BgLobby>> {
        lobby_dispatch!(self, lock_of(profile_id))
    }

    /// Writes `next` over the revision before it.
    pub async fn bg_lobbies_write(&mut self, next: &BgLobby) -> StoreResult<BgLobbyWrite> {
        lobby_dispatch!(self, write(next))
    }

    pub async fn bg_lobbies_delete(&mut self, code: &str, held: i64) -> StoreResult<bool> {
        lobby_dispatch!(self, delete(code, held))
    }

    /// R9258003: gives the lobby of an ended game back to its people, none of them Ready.
    pub(super) async fn bg_lobbies_reopen(&mut self, game_id: &str, at: i64) -> StoreResult<()> {
        lobby_dispatch!(self, reopen(game_id, at + BG_LOBBY_TTL_MS))
    }

    /// Deletes the lobbies whose time ran out by `now`, and answers how many.
    pub async fn bg_lobbies_reap(&mut self, now: i64) -> StoreResult<u64> {
        lobby_dispatch!(self, reap(now))
    }
}

/// 0133's cascade from the profile.
pub fn remove_lobby_seats(lobbies: &mut [BgLobby], profile_id: &str) {
    for lobby in lobbies {
        lobby.free(profile_id);
    }
}

mod pg {
    use std::collections::BTreeMap;

    use serde_json::Value;
    use sqlx::Row;
    use sqlx::postgres::PgRow;

    use super::{BgLobby, BgLobbySeat, BgLobbyWrite, NamedLobby};
    use crate::auth::is_uuid;
    use crate::db::pg::{PgTx, ms_of, run_as, uuid_text_or_null};
    use crate::db::store::StoreError;
    use crate::username::render_username;

    macro_rules! lobbies_where {
        ($which:literal) => {
            lobbies_where!("", "", $which)
        };
        ($columns:literal, $join:literal, $which:literal) => {
            concat!(
                "select l.code, l.seats, l.pace, l.rev, l.created_at, l.expires_at, l.game_id,
                        s.seat, s.profile_id, s.bot, s.ready, s.joined_rev",
                $columns,
                "  from public.battlegrounds_lobbies l
                   left join public.battlegrounds_lobby_seats s on s.code = l.code ",
                $join,
                " where ",
                $which,
                " order by l.code, s.seat"
            )
        };
    }

    fn small(value: usize) -> Result<i16, StoreError> {
        i16::try_from(value).map_err(|error| StoreError::Other(error.to_string()))
    }

    fn index(value: i16) -> Result<usize, StoreError> {
        usize::try_from(value).map_err(|error| StoreError::Other(error.to_string()))
    }

    /// `rows` are of `lobbies_where!`, a lobby's together.
    fn lobbies_of(rows: &[PgRow]) -> Result<Vec<BgLobby>, StoreError> {
        let mut lobbies: Vec<BgLobby> = Vec::new();
        for row in rows {
            let code: String = row.try_get("code")?;
            if lobbies.last().is_none_or(|last| last.code != code) {
                lobbies.push(BgLobby {
                    code,
                    seats: vec![None; index(row.try_get("seats")?)?],
                    pace: serde_json::from_value(Value::String(row.try_get("pace")?))?,
                    rev: row.try_get("rev")?,
                    created_at: ms_of(row.try_get("created_at")?),
                    expires_at: ms_of(row.try_get("expires_at")?),
                    game_id: uuid_text_or_null(row, "game_id")?,
                });
            }
            let Some(at) = row.try_get::<Option<i16>, _>("seat")? else {
                continue;
            };
            let seat = match row.try_get::<Option<i16>, _>("bot")? {
                Some(strength) => BgLobbySeat::Bot(index(strength)?),
                None => BgLobbySeat::Person {
                    profile_id: uuid_text_or_null(row, "profile_id")?.unwrap_or_default(),
                    ready: row.try_get("ready")?,
                    joined: row.try_get("joined_rev")?,
                },
            };
            if let Some(place) = lobbies
                .last_mut()
                .and_then(|lobby| index(at).ok().and_then(|at| lobby.seats.get_mut(at)))
            {
                *place = Some(seat);
            }
        }
        Ok(lobbies)
    }

    fn pace_text(lobby: &BgLobby) -> Result<String, StoreError> {
        match serde_json::to_value(lobby.pace)? {
            Value::String(pace) => Ok(pace),
            other => Err(StoreError::Other(format!("a pace is a word: {other}"))),
        }
    }

    /// `battlegrounds_lobby_seats_person_key` turns away whoever is in another lobby.
    async fn seat_all(t: &mut PgTx<'_>, lobby: &BgLobby) -> Result<BgLobbyWrite, StoreError> {
        let (mut seats, mut people, mut bots) = (Vec::new(), Vec::new(), Vec::new());
        let (mut readies, mut joins) = (Vec::new(), Vec::new());
        for (at, seat) in lobby.seats.iter().enumerate() {
            let (person, bot, ready, joined) = match seat {
                None => continue,
                Some(BgLobbySeat::Person {
                    profile_id,
                    ready,
                    joined,
                }) => (Some(profile_id.as_str()), None, *ready, Some(*joined)),
                Some(BgLobbySeat::Bot(strength)) => (None, Some(small(*strength)?), false, None),
            };
            seats.push(small(at)?);
            people.push(person);
            bots.push(bot);
            readies.push(ready);
            joins.push(joined);
        }
        let filled = seats.len();
        let done = sqlx::query(
            "insert into public.battlegrounds_lobby_seats (code, seat, profile_id, bot, ready, joined_rev)
             select $1::text, s.*
               from unnest($2::smallint[], $3::uuid[], $4::smallint[], $5::boolean[], $6::bigint[])
                 as s(seat, profile_id, bot, ready, joined_rev)
             on conflict (profile_id) where profile_id is not null do nothing",
        )
        .bind(lobby.code.as_str())
        .bind(seats)
        .bind(people)
        .bind(bots)
        .bind(readies)
        .bind(joins)
        .execute(&mut **t)
        .await?;
        Ok(if usize::try_from(done.rows_affected()) == Ok(filled) {
            BgLobbyWrite::Done
        } else {
            BgLobbyWrite::InLobby
        })
    }

    pub async fn create(t: &mut PgTx<'_>, lobby: &BgLobby) -> Result<BgLobbyWrite, StoreError> {
        run_as(t, None).await?;
        let done = sqlx::query(
            "insert into public.battlegrounds_lobbies (code, seats, pace, rev, created_at, expires_at)
             values ($1::text, $2::smallint, $3::text, $4::bigint,
                     to_timestamp($5::double precision / 1000.0), to_timestamp($6::double precision / 1000.0))
             on conflict (code) do nothing",
        )
        .bind(lobby.code.as_str())
        .bind(small(lobby.seats.len())?)
        .bind(pace_text(lobby)?)
        .bind(lobby.rev)
        .bind(lobby.created_at)
        .bind(lobby.expires_at)
        .execute(&mut **t)
        .await?;
        if done.rows_affected() != 1 {
            return Ok(BgLobbyWrite::Changed);
        }
        seat_all(t, lobby).await
    }

    pub async fn get_named(t: &mut PgTx<'_>, code: &str) -> Result<Option<NamedLobby>, StoreError> {
        run_as(t, None).await?;
        let rows = sqlx::query(lobbies_where!(
            ", p.username_base, p.username_tag",
            "left join public.profiles p on p.id = s.profile_id",
            "l.code = $1::text"
        ))
        .bind(code)
        .fetch_all(&mut **t)
        .await?;
        let mut names = BTreeMap::new();
        for row in &rows {
            // A bot's seat and an empty one join no profile.
            if let Some(base) = row.try_get::<Option<String>, _>("username_base")?
                && let Some(id) = uuid_text_or_null(row, "profile_id")?
            {
                let tag = row.try_get::<Option<i32>, _>("username_tag")?.map(i64::from);
                names.insert(id, render_username(&base, tag));
            }
        }
        Ok(lobbies_of(&rows)?.pop().map(|lobby| (lobby, names)))
    }

    pub async fn of(t: &mut PgTx<'_>, profile_ids: &[String]) -> Result<Vec<BgLobby>, StoreError> {
        run_as(t, None).await?;
        let ids: Vec<&str> = profile_ids
            .iter()
            .map(String::as_str)
            .filter(|id| is_uuid(id))
            .collect();
        let rows = sqlx::query(lobbies_where!(
            "l.code in (select code from public.battlegrounds_lobby_seats where profile_id = any($1::uuid[]))"
        ))
        .bind(ids)
        .fetch_all(&mut **t)
        .await?;
        lobbies_of(&rows)
    }

    pub async fn lock_of(t: &mut PgTx<'_>, profile_id: &str) -> Result<Option<BgLobby>, StoreError> {
        run_as(t, None).await?;
        if !is_uuid(profile_id) {
            return Ok(None);
        }
        sqlx::query(
            "select 1 from public.battlegrounds_lobbies
              where code = (select code from public.battlegrounds_lobby_seats where profile_id = $1::uuid)
                for update",
        )
        .bind(profile_id)
        .fetch_optional(&mut **t)
        .await?;
        // A statement of its own, so it reads what the lock waited for.
        Ok(of(t, &[profile_id.to_string()]).await?.pop())
    }

    pub async fn write(t: &mut PgTx<'_>, next: &BgLobby) -> Result<BgLobbyWrite, StoreError> {
        run_as(t, None).await?;
        let done = sqlx::query(
            "update public.battlegrounds_lobbies
                set seats = $3::smallint, pace = $4::text, rev = $2::bigint, game_id = $6::uuid,
                    expires_at = to_timestamp($5::double precision / 1000.0)
              where code = $1::text and rev = $2::bigint - 1",
        )
        .bind(next.code.as_str())
        .bind(next.rev)
        .bind(small(next.seats.len())?)
        .bind(pace_text(next)?)
        .bind(next.expires_at)
        .bind(next.game_id.as_deref())
        .execute(&mut **t)
        .await?;
        if done.rows_affected() != 1 {
            return Ok(BgLobbyWrite::Changed);
        }
        sqlx::query("delete from public.battlegrounds_lobby_seats where code = $1::text")
            .bind(next.code.as_str())
            .execute(&mut **t)
            .await?;
        seat_all(t, next).await
    }

    pub async fn delete(t: &mut PgTx<'_>, code: &str, held: i64) -> Result<bool, StoreError> {
        run_as(t, None).await?;
        let done = sqlx::query(
            "delete from public.battlegrounds_lobbies where code = $1::text and rev = $2::bigint",
        )
        .bind(code)
        .bind(held)
        .execute(&mut **t)
        .await?;
        Ok(done.rows_affected() == 1)
    }

    pub async fn reopen(t: &mut PgTx<'_>, game_id: &str, expires_at: i64) -> Result<(), StoreError> {
        run_as(t, None).await?;
        let codes: Vec<String> = sqlx::query_scalar(
            "update public.battlegrounds_lobbies
                set game_id = null, rev = rev + 1,
                    expires_at = to_timestamp($2::double precision / 1000.0)
              where game_id = $1::uuid
             returning code",
        )
        .bind(game_id)
        .bind(expires_at)
        .fetch_all(&mut **t)
        .await?;
        // A statement of its own, so it clears the seats a leave it waited for wrote again.
        sqlx::query(
            "update public.battlegrounds_lobby_seats set ready = false where code = any($1::text[]) and ready",
        )
        .bind(codes)
        .execute(&mut **t)
        .await?;
        Ok(())
    }

    pub async fn reap(t: &mut PgTx<'_>, now: i64) -> Result<u64, StoreError> {
        run_as(t, None).await?;
        let done = sqlx::query(
            "delete from public.battlegrounds_lobbies
              where game_id is null and expires_at <= to_timestamp($1::double precision / 1000.0)",
        )
        .bind(now)
        .execute(&mut **t)
        .await?;
        Ok(done.rows_affected())
    }
}

mod fake {
    use super::{BgLobby, BgLobbyWrite, NamedLobby};
    use crate::db::fake::FakeTx;
    use crate::db::store::StoreError;

    fn call<'t>(f: &'t mut FakeTx<'_>, method: &str) -> Result<&'t mut Vec<BgLobby>, StoreError> {
        crate::db::fake::call(f, method)?;
        Ok(&mut f.tables().battlegrounds.lobbies)
    }

    fn holds_anyone_of(lobbies: &[BgLobby], lobby: &BgLobby) -> bool {
        let people = lobby.people();
        lobbies
            .iter()
            .filter(|held| held.code != lobby.code)
            .any(|held| people.iter().any(|id| held.seat_of(id).is_some()))
    }

    pub fn create(f: &mut FakeTx<'_>, lobby: &BgLobby) -> Result<BgLobbyWrite, StoreError> {
        let lobbies = call(f, "bgLobbies.create")?;
        if lobbies.iter().any(|held| held.code == lobby.code) {
            return Ok(BgLobbyWrite::Changed);
        }
        if holds_anyone_of(lobbies, lobby) {
            return Ok(BgLobbyWrite::InLobby);
        }
        lobbies.push(lobby.clone());
        Ok(BgLobbyWrite::Done)
    }

    pub fn get_named(f: &mut FakeTx<'_>, code: &str) -> Result<Option<NamedLobby>, StoreError> {
        let lobbies = call(f, "bgLobbies.get")?;
        let Some(lobby) = lobbies.iter().find(|lobby| lobby.code == code).cloned() else {
            return Ok(None);
        };
        let people = lobby.people();
        let names = f
            .tables()
            .profiles
            .iter()
            .filter(|profile| people.contains(&profile.id.as_str()))
            .map(|profile| (profile.id.clone(), profile.username()))
            .collect();
        Ok(Some((lobby, names)))
    }

    pub fn of(f: &mut FakeTx<'_>, profile_ids: &[String]) -> Result<Vec<BgLobby>, StoreError> {
        let lobbies = call(f, "bgLobbies.of")?;
        let mut held: Vec<BgLobby> = lobbies
            .iter()
            .filter(|lobby| profile_ids.iter().any(|id| lobby.seat_of(id).is_some()))
            .cloned()
            .collect();
        held.sort_by(|a, b| a.code.cmp(&b.code));
        Ok(held)
    }

    pub fn lock_of(f: &mut FakeTx<'_>, profile_id: &str) -> Result<Option<BgLobby>, StoreError> {
        Ok(of(f, &[profile_id.to_string()])?.pop())
    }

    pub fn write(f: &mut FakeTx<'_>, next: &BgLobby) -> Result<BgLobbyWrite, StoreError> {
        let lobbies = call(f, "bgLobbies.write")?;
        let Some(at) = lobbies
            .iter()
            .position(|held| held.code == next.code && held.rev == next.rev - 1)
        else {
            return Ok(BgLobbyWrite::Changed);
        };
        if holds_anyone_of(lobbies, next) {
            return Ok(BgLobbyWrite::InLobby);
        }
        lobbies[at] = BgLobby {
            created_at: lobbies[at].created_at,
            ..next.clone()
        };
        Ok(BgLobbyWrite::Done)
    }

    pub fn delete(f: &mut FakeTx<'_>, code: &str, held: i64) -> Result<bool, StoreError> {
        let lobbies = call(f, "bgLobbies.delete")?;
        let before = lobbies.len();
        lobbies.retain(|lobby| lobby.code != code || lobby.rev != held);
        Ok(lobbies.len() != before)
    }

    pub fn reopen(f: &mut FakeTx<'_>, game_id: &str, expires_at: i64) -> Result<(), StoreError> {
        let lobbies = call(f, "bgLobbies.reopen")?;
        if let Some(lobby) = lobbies
            .iter_mut()
            .find(|lobby| lobby.game_id.as_deref() == Some(game_id))
        {
            lobby.game_id = None;
            lobby.rev += 1;
            lobby.expires_at = expires_at;
            lobby.unready_all();
        }
        Ok(())
    }

    pub fn reap(f: &mut FakeTx<'_>, now: i64) -> Result<u64, StoreError> {
        let lobbies = call(f, "bgLobbies.reap")?;
        let before = lobbies.len();
        lobbies.retain(|lobby| lobby.open_at(now));
        Ok((before - lobbies.len()) as u64)
    }
}
