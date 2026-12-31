//! `public.bot_arena_matches`, `public.bot_arena_tickets` and `public.bot_arena_ratings` (migration 0120,
//! SPEC §9.14, #7861) over Postgres (`pg`) or the fake (`FakeTables::bot_arena_*`), as `bot_api::store` is
//! shaped: each method is a `Tx` method `bot_arena_<verb>`. Times are epoch ms.

use jackioh_engine::wire::PlayerId;
use jackioh_shared::bot_arena::{ArenaKind, ArenaTicketStatus};
use jackioh_shared::deck::FrozenDeck;
use jackioh_shared::ranked::glicko2::Glicko;
use serde::{Deserialize, Serialize};

use super::store::BotConductRow;
use crate::db::store::{StoreResult, Tx};

/// A seat a bot token drives in an arena or qualifier match: the token and the account it acts for.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ArenaSeat {
    pub token_id: String,
    pub owner_id: String,
}

/// R7861003, R7861010: one qualifier or arena match: which token drives each engine seat (`None` for the
/// house bot's), the house bot's profile when one sits, and whether its result has landed.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ArenaMatchRow {
    pub match_id: String,
    pub kind: ArenaKind,
    /// By engine seat, p1 then p2.
    pub seats: (Option<ArenaSeat>, Option<ArenaSeat>),
    pub house_bot_id: Option<String>,
    pub created_at: i64,
    pub finished_at: Option<i64>,
}

impl ArenaMatchRow {
    /// The token that drives `player`'s seat.
    pub fn seat(&self, player: PlayerId) -> Option<&ArenaSeat> {
        match player {
            PlayerId::P1 => self.seats.0.as_ref(),
            PlayerId::P2 => self.seats.1.as_ref(),
        }
    }

    /// Whether one of its seats is `owner_id`'s.
    pub(crate) fn holds(&self, owner_id: &str) -> bool {
        [&self.seats.0, &self.seats.1]
            .into_iter()
            .flatten()
            .any(|seat| seat.owner_id == owner_id)
    }
}

/// R7861004: one token's arena ticket, its deck frozen as a Best-of-1 ticket's is (§9.4).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ArenaTicketRow {
    pub id: String,
    pub token_id: String,
    pub profile_id: String,
    pub rating: f64,
    pub deck: FrozenDeck,
    /// The running catalog's version when it was taken; the sweep cancels an open ticket of another (R8555000).
    pub catalog_version: String,
    /// The queuing request's IP hash (R7861004).
    pub ip_hash: Option<String>,
    pub enqueued_at: i64,
    pub status: ArenaTicketStatus,
    pub match_id: Option<String>,
    pub closed_at: Option<i64>,
}

/// R8776000: what one pass of `Tx::bot_arena_tickets_purge` took.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ArenaTicketsPurged {
    /// Closed tickets deleted.
    pub tickets: u64,
    /// Closed tickets kept whose address hash was cleared.
    pub addresses: u64,
}

/// R7861007: one token's arena rating and record.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ArenaRatingRow {
    pub token_id: String,
    pub profile_id: String,
    pub glicko: Glicko,
    pub games: i32,
    pub wins: i32,
    pub losses: i32,
    pub draws: i32,
    pub updated_at: i64,
}

/// R7861009: one leaderboard row as the store reads it: the rating, the token's name and its owner.
#[derive(Clone, Debug, PartialEq)]
pub struct ArenaBoardRow {
    pub rating: ArenaRatingRow,
    pub token_name: String,
}

macro_rules! arena_dispatch {
    ($self:ident, $name:ident ( $($arg:expr),* $(,)? )) => {
        match $self {
            Tx::Pg(t) => pg::$name(t, $($arg),*).await,
            Tx::Fake(f) => fake::$name(f, $($arg),*),
        }
    };
}

impl Tx<'_> {
    /// R7861003: records an arena or qualifier match before it starts, writing the `open` skeleton for
    /// `players` (p1, p2) unless a house bot's claim wrote it already, so `Registry::start` promotes it and a
    /// failed start's `matches_discard_open` takes both.
    pub async fn bot_arena_matches_insert(
        &mut self,
        row: &ArenaMatchRow,
        players: &(String, String),
        catalog_version: &str,
    ) -> StoreResult<()> {
        arena_dispatch!(self, matches_insert(row, players, catalog_version))
    }

    pub async fn bot_arena_matches_get(&mut self, match_id: &str) -> StoreResult<Option<ArenaMatchRow>> {
        arena_dispatch!(self, matches_get(match_id))
    }

    /// Stamps `finished_at` once (a repeat keeps the first).
    pub async fn bot_arena_matches_finish(&mut self, match_id: &str, at: i64) -> StoreResult<()> {
        arena_dispatch!(self, matches_finish(match_id, at))
    }

    /// R7861006: the qualifier and arena games `owner_id`'s tokens hold now: matches not finished, and open
    /// tickets.
    pub async fn bot_arena_held(&mut self, owner_id: &str) -> StoreResult<i64> {
        arena_dispatch!(self, held(owner_id))
    }

    /// R8923000: whether one of `owner_id`'s tokens sits in a live qualifier or arena match. It reads the
    /// match's status, not `finished_at`, which a result landing with the Bot API off never stamps; an
    /// open ticket or an unstarted skeleton is no game.
    pub async fn bot_arena_playing(&mut self, owner_id: &str) -> StoreResult<bool> {
        arena_dispatch!(self, playing(owner_id))
    }

    /// R7861006: the qualifier and arena matches `owner_id`'s tokens started at or after `since`, plus its open
    /// tickets (a place in the queue counts from the moment it is taken, on whatever day the check runs).
    pub async fn bot_arena_started_since(&mut self, owner_id: &str, since: i64) -> StoreResult<i64> {
        arena_dispatch!(self, started_since(owner_id, since))
    }

    /// R7861001: the newest `limit` conduct rows of `token_id` from qualifier matches, recorded after `since`
    /// (its standing's start), newest first.
    pub async fn bot_arena_qualifier_window(
        &mut self,
        token_id: &str,
        since: i64,
        limit: i64,
    ) -> StoreResult<Vec<BotConductRow>> {
        arena_dispatch!(self, qualifier_window(token_id, since, limit))
    }

    /// R7861004: a new open ticket; a token holds at most one open (a second is a duplicate).
    pub async fn bot_arena_tickets_insert(&mut self, row: &ArenaTicketRow) -> StoreResult<()> {
        arena_dispatch!(self, tickets_insert(row))
    }

    /// Every open ticket, oldest first.
    pub async fn bot_arena_tickets_open(&mut self) -> StoreResult<Vec<ArenaTicketRow>> {
        arena_dispatch!(self, tickets_open())
    }

    /// The token's newest ticket, whatever its status.
    pub async fn bot_arena_tickets_latest(&mut self, token_id: &str) -> StoreResult<Option<ArenaTicketRow>> {
        arena_dispatch!(self, tickets_latest(token_id))
    }

    /// Cancels the ticket if it is still open; whether it did.
    pub async fn bot_arena_tickets_cancel(&mut self, id: &str, at: i64) -> StoreResult<bool> {
        arena_dispatch!(self, tickets_cancel(id, at))
    }

    /// R7861004: single-shot: every ticket of `ids` open becomes matched to `match_id`, or none changes.
    pub async fn bot_arena_tickets_claim(
        &mut self,
        ids: &[String],
        match_id: &str,
        at: i64,
    ) -> StoreResult<bool> {
        arena_dispatch!(self, tickets_claim(ids, match_id, at))
    }

    /// R8776000: of the tickets closed before `closed_before`, deletes each but its token's newest (as
    /// `bot_arena_tickets_latest` answers it) and clears the address hash of the newest. An open ticket is
    /// never touched.
    pub async fn bot_arena_tickets_purge(&mut self, closed_before: i64) -> StoreResult<ArenaTicketsPurged> {
        arena_dispatch!(self, tickets_purge(closed_before))
    }

    pub async fn bot_arena_ratings_get(&mut self, token_id: &str) -> StoreResult<Option<ArenaRatingRow>> {
        arena_dispatch!(self, ratings_get(token_id))
    }

    /// R7861007: writes the token's rating and record.
    pub async fn bot_arena_ratings_put(&mut self, row: &ArenaRatingRow) -> StoreResult<()> {
        arena_dispatch!(self, ratings_put(row))
    }

    /// R7861009: the best `limit` ratings of live tokens (not revoked, not expired at `now`) of accounts not
    /// banned, best first, equal ratings by token id.
    pub async fn bot_arena_leaderboard(&mut self, now: i64, limit: i64) -> StoreResult<Vec<ArenaBoardRow>> {
        arena_dispatch!(self, leaderboard(now, limit))
    }
}

mod pg {
    use sqlx::Row;
    use sqlx::postgres::PgRow;

    use jackioh_shared::bot_arena::{ArenaKind, ArenaTicketStatus};
    use jackioh_shared::ranked::glicko2::Glicko;

    use super::{
        ArenaBoardRow, ArenaMatchRow, ArenaRatingRow, ArenaSeat, ArenaTicketRow, ArenaTicketsPurged,
    };
    use crate::bot_api::store::BotConductRow;
    use crate::bot_api::store::pg::conduct_of;
    use crate::db::pg::PgTx;
    use crate::db::store::StoreError;

    fn uuid(text: &str) -> Option<uuid::Uuid> {
        uuid::Uuid::parse_str(text).ok()
    }

    fn seat_of(row: &PgRow, token: &str, owner: &str) -> Result<Option<ArenaSeat>, StoreError> {
        let token_id: Option<String> = row.try_get(token)?;
        let owner_id: Option<String> = row.try_get(owner)?;
        Ok(token_id
            .zip(owner_id)
            .map(|(token_id, owner_id)| ArenaSeat { token_id, owner_id }))
    }

    fn match_of(row: &PgRow) -> Result<ArenaMatchRow, StoreError> {
        let kind: String = row.try_get("kind")?;
        Ok(ArenaMatchRow {
            match_id: row.try_get("match_id")?,
            kind: ArenaKind::parse(&kind)
                .ok_or_else(|| StoreError::from(format!("arena: no kind {kind:?}")))?,
            seats: (
                seat_of(row, "p1_token_id", "p1_owner_id")?,
                seat_of(row, "p2_token_id", "p2_owner_id")?,
            ),
            house_bot_id: row.try_get("house_bot_id")?,
            created_at: row.try_get("created_at")?,
            finished_at: row.try_get("finished_at")?,
        })
    }

    pub async fn matches_insert(
        t: &mut PgTx<'_>,
        row: &ArenaMatchRow,
        players: &(String, String),
        catalog_version: &str,
    ) -> Result<(), StoreError> {
        sqlx::query(
            "insert into public.matches (id, status, seed, p1_profile_id, p2_profile_id, p1_deck, p2_deck,
                                         catalog_version, ceiling_at, created_at)
             values ($1::uuid, 'open', '', $2::uuid, $3::uuid, '[]'::jsonb, '[]'::jsonb, $4,
                     to_timestamp($5::double precision / 1000.0), to_timestamp($5::double precision / 1000.0))
             on conflict (id) do nothing",
        )
        .bind(&row.match_id)
        .bind(&players.0)
        .bind(&players.1)
        .bind(catalog_version)
        .bind(row.created_at)
        .execute(&mut **t)
        .await?;
        let token = |seat: &Option<ArenaSeat>| seat.as_ref().map(|seat| seat.token_id.clone());
        let owner = |seat: &Option<ArenaSeat>| seat.as_ref().map(|seat| seat.owner_id.clone());
        sqlx::query(
            "insert into public.bot_arena_matches (match_id, kind, p1_token_id, p1_owner_id, p2_token_id,
                                                   p2_owner_id, house_bot_id, created_at, finished_at)
             values ($1::uuid, $2, $3::uuid, $4::uuid, $5::uuid, $6::uuid, $7::uuid, $8, $9)",
        )
        .bind(&row.match_id)
        .bind(row.kind.as_str())
        .bind(token(&row.seats.0))
        .bind(owner(&row.seats.0))
        .bind(token(&row.seats.1))
        .bind(owner(&row.seats.1))
        .bind(&row.house_bot_id)
        .bind(row.created_at)
        .bind(row.finished_at)
        .execute(&mut **t)
        .await?;
        Ok(())
    }

    macro_rules! match_columns {
        () => {
            "match_id::text, kind, p1_token_id::text, p1_owner_id::text, p2_token_id::text, p2_owner_id::text, \
             house_bot_id::text, created_at, finished_at"
        };
    }

    pub async fn matches_get(t: &mut PgTx<'_>, match_id: &str) -> Result<Option<ArenaMatchRow>, StoreError> {
        let Some(id) = uuid(match_id) else {
            return Ok(None);
        };
        let row = sqlx::query(concat!(
            "select ",
            match_columns!(),
            " from public.bot_arena_matches where match_id = $1"
        ))
        .bind(id)
        .fetch_optional(&mut **t)
        .await?;
        row.as_ref().map(match_of).transpose()
    }

    pub async fn matches_finish(t: &mut PgTx<'_>, match_id: &str, at: i64) -> Result<(), StoreError> {
        let Some(id) = uuid(match_id) else {
            return Ok(());
        };
        sqlx::query(
            "update public.bot_arena_matches set finished_at = coalesce(finished_at, $2) where match_id = $1",
        )
        .bind(id)
        .bind(at)
        .execute(&mut **t)
        .await?;
        Ok(())
    }

    pub async fn held(t: &mut PgTx<'_>, owner_id: &str) -> Result<i64, StoreError> {
        let Some(id) = uuid(owner_id) else {
            return Ok(0);
        };
        let n: i64 = sqlx::query_scalar(
            "select (select count(*) from public.bot_arena_matches
                      where finished_at is null and $1 in (p1_owner_id, p2_owner_id))
                  + (select count(*) from public.bot_arena_tickets where status = 'open' and profile_id = $1)",
        )
        .bind(id)
        .fetch_one(&mut **t)
        .await?;
        Ok(n)
    }

    pub async fn playing(t: &mut PgTx<'_>, owner_id: &str) -> Result<bool, StoreError> {
        let Some(id) = uuid(owner_id) else {
            return Ok(false);
        };
        let playing: bool = sqlx::query_scalar(
            "select exists (select 1 from public.bot_arena_matches a
                              join public.matches m on m.id = a.match_id and m.status = 'live'
                             where $1 in (a.p1_owner_id, a.p2_owner_id))",
        )
        .bind(id)
        .fetch_one(&mut **t)
        .await?;
        Ok(playing)
    }

    pub async fn started_since(t: &mut PgTx<'_>, owner_id: &str, since: i64) -> Result<i64, StoreError> {
        let Some(id) = uuid(owner_id) else {
            return Ok(0);
        };
        let n: i64 = sqlx::query_scalar(
            "select (select count(*) from public.bot_arena_matches
                      where created_at >= $2 and $1 in (p1_owner_id, p2_owner_id))
                  + (select count(*) from public.bot_arena_tickets where status = 'open' and profile_id = $1)",
        )
        .bind(id)
        .bind(since)
        .fetch_one(&mut **t)
        .await?;
        Ok(n)
    }

    pub async fn qualifier_window(
        t: &mut PgTx<'_>,
        token_id: &str,
        since: i64,
        limit: i64,
    ) -> Result<Vec<BotConductRow>, StoreError> {
        let Some(token) = uuid(token_id) else {
            return Ok(Vec::new());
        };
        let rows = sqlx::query(
            "select c.match_id::text, c.seat, c.token_id::text, c.refused, c.too_fast, c.expired, c.malformed,
                    c.recorded_at, c.actions_sent, c.turns, c.clock_turns, c.idle_turns, c.ending, c.ended_turn,
                    c.vs_person, c.objected
               from public.bot_conduct c
               join public.bot_arena_matches a on a.match_id = c.match_id and a.kind = 'qualifier'
              where c.token_id = $1 and c.recorded_at > $2 and c.ending is not null
              order by c.recorded_at desc, c.match_id, c.seat
              limit $3",
        )
        .bind(token)
        .bind(since)
        .bind(limit)
        .fetch_all(&mut **t)
        .await?;
        rows.iter().map(conduct_of).collect()
    }

    macro_rules! ticket_columns {
        () => {
            "id::text, token_id::text, profile_id::text, rating, deck, catalog_version, ip_hash, enqueued_at, \
             status, match_id::text, closed_at"
        };
    }

    fn ticket_of(row: &PgRow) -> Result<ArenaTicketRow, StoreError> {
        let status: String = row.try_get("status")?;
        Ok(ArenaTicketRow {
            id: row.try_get("id")?,
            token_id: row.try_get("token_id")?,
            profile_id: row.try_get("profile_id")?,
            rating: row.try_get("rating")?,
            deck: serde_json::from_value(row.try_get("deck")?)?,
            catalog_version: row.try_get("catalog_version")?,
            ip_hash: row.try_get("ip_hash")?,
            enqueued_at: row.try_get("enqueued_at")?,
            status: ArenaTicketStatus::parse(&status)
                .ok_or_else(|| StoreError::from(format!("arena: no ticket status {status:?}")))?,
            match_id: row.try_get("match_id")?,
            closed_at: row.try_get("closed_at")?,
        })
    }

    pub async fn tickets_insert(t: &mut PgTx<'_>, row: &ArenaTicketRow) -> Result<(), StoreError> {
        sqlx::query(
            "insert into public.bot_arena_tickets (id, token_id, profile_id, rating, deck, catalog_version, ip_hash,
                                                   enqueued_at, status, match_id, closed_at)
             values ($1::uuid, $2::uuid, $3::uuid, $4, $5, $6, $7, $8, $9, $10::uuid, $11)",
        )
        .bind(&row.id)
        .bind(&row.token_id)
        .bind(&row.profile_id)
        .bind(row.rating)
        .bind(serde_json::to_value(&row.deck)?)
        .bind(&row.catalog_version)
        .bind(&row.ip_hash)
        .bind(row.enqueued_at)
        .bind(row.status.as_str())
        .bind(&row.match_id)
        .bind(row.closed_at)
        .execute(&mut **t)
        .await?;
        Ok(())
    }

    pub async fn tickets_open(t: &mut PgTx<'_>) -> Result<Vec<ArenaTicketRow>, StoreError> {
        let rows = sqlx::query(concat!(
            "select ",
            ticket_columns!(),
            " from public.bot_arena_tickets where status = 'open' order by enqueued_at, id"
        ))
        .fetch_all(&mut **t)
        .await?;
        rows.iter().map(ticket_of).collect()
    }

    pub async fn tickets_latest(
        t: &mut PgTx<'_>,
        token_id: &str,
    ) -> Result<Option<ArenaTicketRow>, StoreError> {
        let Some(token) = uuid(token_id) else {
            return Ok(None);
        };
        let row = sqlx::query(concat!(
            "select ",
            ticket_columns!(),
            " from public.bot_arena_tickets where token_id = $1 order by enqueued_at desc, id desc limit 1"
        ))
        .bind(token)
        .fetch_optional(&mut **t)
        .await?;
        row.as_ref().map(ticket_of).transpose()
    }

    pub async fn tickets_cancel(t: &mut PgTx<'_>, id: &str, at: i64) -> Result<bool, StoreError> {
        let Some(id) = uuid(id) else {
            return Ok(false);
        };
        let done = sqlx::query(
            "update public.bot_arena_tickets set status = 'cancelled', closed_at = $2
              where id = $1 and status = 'open'",
        )
        .bind(id)
        .bind(at)
        .execute(&mut **t)
        .await?;
        Ok(done.rows_affected() == 1)
    }

    pub async fn tickets_claim(
        t: &mut PgTx<'_>,
        ids: &[String],
        match_id: &str,
        at: i64,
    ) -> Result<bool, StoreError> {
        let parsed: Option<Vec<uuid::Uuid>> = ids.iter().map(|id| uuid(id)).collect();
        let Some(parsed) = parsed else {
            return Ok(false);
        };
        // One statement: it changes every ticket or, when one is no longer open, none.
        let done = sqlx::query(
            "with wanted as (select id from public.bot_arena_tickets where id = any($1) and status = 'open'
                              for update)
             update public.bot_arena_tickets b set status = 'matched', match_id = $2::uuid, closed_at = $3
               from wanted where b.id = wanted.id and (select count(*) from wanted) = $4",
        )
        .bind(&parsed)
        .bind(match_id)
        .bind(at)
        .bind(i64::try_from(parsed.len()).unwrap_or(i64::MAX))
        .execute(&mut **t)
        .await?;
        Ok(done.rows_affected() == parsed.len() as u64)
    }

    pub async fn tickets_purge(
        t: &mut PgTx<'_>,
        closed_before: i64,
    ) -> Result<ArenaTicketsPurged, StoreError> {
        // The newer ticket is read as the statement began, so a run of a token's old tickets all go.
        let tickets = sqlx::query(
            "delete from public.bot_arena_tickets t
              where t.status <> 'open' and t.closed_at < $1
                and exists (select 1 from public.bot_arena_tickets n
                             where n.token_id = t.token_id and (n.enqueued_at, n.id) > (t.enqueued_at, t.id))",
        )
        .bind(closed_before)
        .execute(&mut **t)
        .await?
        .rows_affected();
        let addresses = sqlx::query(
            "update public.bot_arena_tickets set ip_hash = null
              where status <> 'open' and closed_at < $1 and ip_hash is not null",
        )
        .bind(closed_before)
        .execute(&mut **t)
        .await?
        .rows_affected();
        Ok(ArenaTicketsPurged { tickets, addresses })
    }

    fn rating_of(row: &PgRow) -> Result<ArenaRatingRow, StoreError> {
        Ok(ArenaRatingRow {
            token_id: row.try_get("token_id")?,
            profile_id: row.try_get("profile_id")?,
            glicko: Glicko {
                rating: row.try_get("rating")?,
                deviation: row.try_get("deviation")?,
                volatility: row.try_get("volatility")?,
            },
            games: row.try_get("games")?,
            wins: row.try_get("wins")?,
            losses: row.try_get("losses")?,
            draws: row.try_get("draws")?,
            updated_at: row.try_get("updated_at")?,
        })
    }

    pub async fn ratings_get(t: &mut PgTx<'_>, token_id: &str) -> Result<Option<ArenaRatingRow>, StoreError> {
        let Some(token) = uuid(token_id) else {
            return Ok(None);
        };
        let row = sqlx::query(
            "select token_id::text, profile_id::text, rating, deviation, volatility, games, wins, losses, draws,
                    updated_at
               from public.bot_arena_ratings where token_id = $1",
        )
        .bind(token)
        .fetch_optional(&mut **t)
        .await?;
        row.as_ref().map(rating_of).transpose()
    }

    pub async fn ratings_put(t: &mut PgTx<'_>, row: &ArenaRatingRow) -> Result<(), StoreError> {
        sqlx::query(
            "insert into public.bot_arena_ratings (token_id, profile_id, rating, deviation, volatility, games,
                                                   wins, losses, draws, updated_at)
             values ($1::uuid, $2::uuid, $3, $4, $5, $6, $7, $8, $9, $10)
             on conflict (token_id) do update
               set rating = excluded.rating, deviation = excluded.deviation, volatility = excluded.volatility,
                   games = excluded.games, wins = excluded.wins, losses = excluded.losses,
                   draws = excluded.draws, updated_at = excluded.updated_at",
        )
        .bind(&row.token_id)
        .bind(&row.profile_id)
        .bind(row.glicko.rating)
        .bind(row.glicko.deviation)
        .bind(row.glicko.volatility)
        .bind(row.games)
        .bind(row.wins)
        .bind(row.losses)
        .bind(row.draws)
        .bind(row.updated_at)
        .execute(&mut **t)
        .await?;
        Ok(())
    }

    pub async fn leaderboard(
        t: &mut PgTx<'_>,
        now: i64,
        limit: i64,
    ) -> Result<Vec<ArenaBoardRow>, StoreError> {
        let rows = sqlx::query(
            "select r.token_id::text, r.profile_id::text, r.rating, r.deviation, r.volatility, r.games, r.wins,
                    r.losses, r.draws, r.updated_at, bt.name as token_name
               from public.bot_arena_ratings r
               join public.bot_tokens bt on bt.id = r.token_id
               join public.profiles p on p.id = r.profile_id
              where bt.revoked_at is null and bt.expires_at > $1 and p.status <> 'banned' and not p.away and r.games > 0
              order by r.rating desc, r.token_id
              limit $2",
        )
        .bind(now)
        .bind(limit)
        .fetch_all(&mut **t)
        .await?;
        rows.iter()
            .map(|row| {
                Ok(ArenaBoardRow {
                    rating: rating_of(row)?,
                    token_name: row.try_get("token_name")?,
                })
            })
            .collect()
    }
}

mod fake {
    use jackioh_shared::bot_arena::{ArenaKind, ArenaTicketStatus};

    use super::{ArenaBoardRow, ArenaMatchRow, ArenaRatingRow, ArenaTicketRow, ArenaTicketsPurged};
    use crate::bot_api::store::BotConductRow;
    use crate::db::fake::FakeTx;
    use crate::db::store::{MatchStatus, ProfileStatus, StoreError};

    pub fn matches_insert(
        f: &mut FakeTx<'_>,
        row: &ArenaMatchRow,
        _players: &(String, String),
        _catalog_version: &str,
    ) -> Result<(), StoreError> {
        crate::db::fake::call(f, "botArena.matchesInsert")?;
        let tables = f.tables();
        if row.seats.0.is_none() && row.seats.1.is_none() {
            return Err(StoreError::from("bot arena: a match with no token's seat"));
        }
        if tables.matches.iter().any(|held| held.id == row.match_id) {
            return Err(StoreError::from(format!(
                "bot arena: match {} has started",
                row.match_id
            )));
        }
        // The skeleton, as Postgres's `open` row: the one a house bot's claim reserved, or a new one.
        if !tables.reserved.iter().any(|held| held.match_id == row.match_id) {
            tables.reserved.push(crate::db::fake::ReservedMatch {
                match_id: row.match_id.clone(),
                claimed_at: row.created_at,
            });
        }
        if tables
            .bot_arena_matches
            .iter()
            .any(|held| held.match_id == row.match_id)
        {
            return Err(StoreError::from(format!(
                "bot_arena_matches.match_id is unique: {}",
                row.match_id
            )));
        }
        tables.bot_arena_matches.push(row.clone());
        Ok(())
    }

    pub fn matches_get(f: &mut FakeTx<'_>, match_id: &str) -> Result<Option<ArenaMatchRow>, StoreError> {
        crate::db::fake::call(f, "botArena.matchesGet")?;
        Ok(f.tables()
            .bot_arena_matches
            .iter()
            .find(|row| row.match_id == match_id)
            .cloned())
    }

    pub fn matches_finish(f: &mut FakeTx<'_>, match_id: &str, at: i64) -> Result<(), StoreError> {
        crate::db::fake::call(f, "botArena.matchesFinish")?;
        if let Some(row) = f
            .tables()
            .bot_arena_matches
            .iter_mut()
            .find(|row| row.match_id == match_id)
        {
            row.finished_at.get_or_insert(at);
        }
        Ok(())
    }

    fn count(n: usize) -> i64 {
        i64::try_from(n).unwrap_or(i64::MAX)
    }

    pub fn held(f: &mut FakeTx<'_>, owner_id: &str) -> Result<i64, StoreError> {
        crate::db::fake::call(f, "botArena.held")?;
        let tables = f.tables();
        let live = tables
            .bot_arena_matches
            .iter()
            .filter(|row| row.finished_at.is_none() && row.holds(owner_id))
            .count();
        let open = tables
            .bot_arena_tickets
            .iter()
            .filter(|row| row.status == ArenaTicketStatus::Open && row.profile_id == owner_id)
            .count();
        Ok(count(live + open))
    }

    pub fn playing(f: &mut FakeTx<'_>, owner_id: &str) -> Result<bool, StoreError> {
        crate::db::fake::call(f, "botArena.playing")?;
        let tables = f.tables();
        Ok(tables.bot_arena_matches.iter().any(|row| {
            row.holds(owner_id)
                && tables
                    .matches
                    .iter()
                    .any(|game| game.id == row.match_id && game.status == MatchStatus::Live)
        }))
    }

    pub fn started_since(f: &mut FakeTx<'_>, owner_id: &str, since: i64) -> Result<i64, StoreError> {
        crate::db::fake::call(f, "botArena.startedSince")?;
        let tables = f.tables();
        let started = tables
            .bot_arena_matches
            .iter()
            .filter(|row| row.created_at >= since && row.holds(owner_id))
            .count();
        let open = tables
            .bot_arena_tickets
            .iter()
            .filter(|row| row.status == ArenaTicketStatus::Open && row.profile_id == owner_id)
            .count();
        Ok(count(started + open))
    }

    pub fn qualifier_window(
        f: &mut FakeTx<'_>,
        token_id: &str,
        since: i64,
        limit: i64,
    ) -> Result<Vec<BotConductRow>, StoreError> {
        crate::db::fake::call(f, "botArena.qualifierWindow")?;
        let tables = f.tables();
        let qualifiers: Vec<&str> = tables
            .bot_arena_matches
            .iter()
            .filter(|row| row.kind == ArenaKind::Qualifier)
            .map(|row| row.match_id.as_str())
            .collect();
        let mut rows: Vec<BotConductRow> = tables
            .bot_conduct
            .iter()
            .filter(|row| {
                row.token_id == token_id
                    && row.recorded_at > since
                    && row.ending.is_some()
                    && qualifiers.contains(&row.match_id.as_str())
            })
            .cloned()
            .collect();
        rows.sort_by(|a, b| (b.recorded_at, &a.match_id, a.seat).cmp(&(a.recorded_at, &b.match_id, b.seat)));
        rows.truncate(usize::try_from(limit).unwrap_or(0));
        Ok(rows)
    }

    pub fn tickets_insert(f: &mut FakeTx<'_>, row: &ArenaTicketRow) -> Result<(), StoreError> {
        crate::db::fake::call(f, "botArena.ticketsInsert")?;
        let tables = f.tables();
        if tables.bot_arena_tickets.iter().any(|held| {
            held.id == row.id
                || (row.status == ArenaTicketStatus::Open
                    && held.status == ArenaTicketStatus::Open
                    && held.token_id == row.token_id)
        }) {
            return Err(StoreError::Duplicate("bot_arena_tickets_open_key".to_string()));
        }
        tables.bot_arena_tickets.push(row.clone());
        Ok(())
    }

    pub fn tickets_open(f: &mut FakeTx<'_>) -> Result<Vec<ArenaTicketRow>, StoreError> {
        crate::db::fake::call(f, "botArena.ticketsOpen")?;
        let mut rows: Vec<ArenaTicketRow> = f
            .tables()
            .bot_arena_tickets
            .iter()
            .filter(|row| row.status == ArenaTicketStatus::Open)
            .cloned()
            .collect();
        rows.sort_by(|a, b| (a.enqueued_at, &a.id).cmp(&(b.enqueued_at, &b.id)));
        Ok(rows)
    }

    pub fn tickets_latest(f: &mut FakeTx<'_>, token_id: &str) -> Result<Option<ArenaTicketRow>, StoreError> {
        crate::db::fake::call(f, "botArena.ticketsLatest")?;
        Ok(f.tables()
            .bot_arena_tickets
            .iter()
            .filter(|row| row.token_id == token_id)
            .max_by(|a, b| (a.enqueued_at, &a.id).cmp(&(b.enqueued_at, &b.id)))
            .cloned())
    }

    pub fn tickets_cancel(f: &mut FakeTx<'_>, id: &str, at: i64) -> Result<bool, StoreError> {
        crate::db::fake::call(f, "botArena.ticketsCancel")?;
        match f
            .tables()
            .bot_arena_tickets
            .iter_mut()
            .find(|row| row.id == id && row.status == ArenaTicketStatus::Open)
        {
            Some(row) => {
                row.status = ArenaTicketStatus::Cancelled;
                row.closed_at = Some(at);
                Ok(true)
            }
            None => Ok(false),
        }
    }

    pub fn tickets_claim(
        f: &mut FakeTx<'_>,
        ids: &[String],
        match_id: &str,
        at: i64,
    ) -> Result<bool, StoreError> {
        crate::db::fake::call(f, "botArena.ticketsClaim")?;
        let tickets = &mut f.tables().bot_arena_tickets;
        let all_open = ids.iter().all(|id| {
            tickets
                .iter()
                .any(|row| &row.id == id && row.status == ArenaTicketStatus::Open)
        });
        if !all_open {
            return Ok(false);
        }
        for row in tickets.iter_mut().filter(|row| ids.contains(&row.id)) {
            row.status = ArenaTicketStatus::Matched;
            row.match_id = Some(match_id.to_string());
            row.closed_at = Some(at);
        }
        Ok(true)
    }

    pub fn tickets_purge(f: &mut FakeTx<'_>, closed_before: i64) -> Result<ArenaTicketsPurged, StoreError> {
        crate::db::fake::call(f, "botArena.ticketsPurge")?;
        let tickets = &mut f.tables().bot_arena_tickets;
        let old = |row: &ArenaTicketRow| {
            row.status != ArenaTicketStatus::Open && row.closed_at.is_some_and(|at| at < closed_before)
        };
        let gone: Vec<String> = tickets
            .iter()
            .filter(|row| {
                old(row)
                    && tickets.iter().any(|newer| {
                        newer.token_id == row.token_id
                            && (newer.enqueued_at, &newer.id) > (row.enqueued_at, &row.id)
                    })
            })
            .map(|row| row.id.clone())
            .collect();
        tickets.retain(|row| !gone.contains(&row.id));
        let mut addresses = 0;
        for row in tickets.iter_mut().filter(|row| old(row)) {
            if row.ip_hash.take().is_some() {
                addresses += 1;
            }
        }
        Ok(ArenaTicketsPurged {
            tickets: gone.len() as u64,
            addresses,
        })
    }

    pub fn ratings_get(f: &mut FakeTx<'_>, token_id: &str) -> Result<Option<ArenaRatingRow>, StoreError> {
        crate::db::fake::call(f, "botArena.ratingsGet")?;
        Ok(f.tables()
            .bot_arena_ratings
            .iter()
            .find(|row| row.token_id == token_id)
            .cloned())
    }

    /// As the table's checks: no count is negative.
    pub fn ratings_put(f: &mut FakeTx<'_>, row: &ArenaRatingRow) -> Result<(), StoreError> {
        crate::db::fake::call(f, "botArena.ratingsPut")?;
        if [row.games, row.wins, row.losses, row.draws]
            .iter()
            .any(|n| *n < 0)
        {
            return Err(StoreError::from("bot arena rating: a negative count"));
        }
        let ratings = &mut f.tables().bot_arena_ratings;
        match ratings.iter_mut().find(|held| held.token_id == row.token_id) {
            Some(held) => *held = row.clone(),
            None => ratings.push(row.clone()),
        }
        Ok(())
    }

    pub fn leaderboard(f: &mut FakeTx<'_>, now: i64, limit: i64) -> Result<Vec<ArenaBoardRow>, StoreError> {
        crate::db::fake::call(f, "botArena.leaderboard")?;
        let tables = f.tables();
        let mut rows: Vec<ArenaBoardRow> = tables
            .bot_arena_ratings
            .iter()
            .filter(|row| row.games > 0)
            .filter_map(|row| {
                let token = tables
                    .bot_tokens
                    .iter()
                    .find(|token| token.id == row.token_id && token.is_live(now))?;
                tables.profiles.iter().find(|profile| {
                    profile.id == row.profile_id && profile.status != ProfileStatus::Banned
                })?;
                Some(ArenaBoardRow {
                    rating: row.clone(),
                    token_name: token.name.clone(),
                })
            })
            .collect();
        rows.sort_by(|a, b| {
            b.rating
                .glicko
                .rating
                .total_cmp(&a.rating.glicko.rating)
                .then_with(|| a.rating.token_id.cmp(&b.rating.token_id))
        });
        rows.truncate(usize::try_from(limit).unwrap_or(0));
        Ok(rows)
    }
}
