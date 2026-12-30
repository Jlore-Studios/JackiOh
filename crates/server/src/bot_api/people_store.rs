//! Migration 0121's tables (SPEC §9.14, Meeting people and Ranked, #7862) over Postgres (`pg`) or the fake
//! (`FakeTables::bot_people_*`), shaped as `arena_store`: each method a `Tx` method. Times are epoch ms.
//!
//! - `queue_ticket_terms`: a queue ticket's queue, token and IP hash (R7862000, R7862001, R7862003).
//! - `bot_people_seats`: the token that drives an account's seat in a match or series (R7862009).
//! - `bot_people_ratings` and `bot_people_ranks`: a token's own place on a ranked ladder (R7862004).
//! - `bot_reports` (R7862007) and `bot_challenges` (R7862008).

use jackioh_shared::ranked::glicko2::Glicko;
use jackioh_shared::ranked::ladder::{Ladder, SeasonRank};
use serde::{Deserialize, Serialize};

use crate::db::store::{StoreResult, Tx};

/// A queue ticket's terms beyond a person's ranked one. A ticket with no row is a person's ranked ticket.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct QueueTerms {
    pub ticket_id: String,
    pub ranked: bool,
    pub token_id: Option<String>,
    pub ip_hash: Option<String>,
}

/// What a token's seat binding is for.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum PeopleSeatKind {
    Ranked,
    Casual,
    Challenge,
}

impl PeopleSeatKind {
    pub fn as_str(self) -> &'static str {
        match self {
            PeopleSeatKind::Ranked => "ranked",
            PeopleSeatKind::Casual => "casual",
            PeopleSeatKind::Challenge => "challenge",
        }
    }

    pub fn parse(text: &str) -> Option<PeopleSeatKind> {
        [
            PeopleSeatKind::Ranked,
            PeopleSeatKind::Casual,
            PeopleSeatKind::Challenge,
        ]
        .into_iter()
        .find(|kind| kind.as_str() == text)
    }
}

/// R7862009: the token that drives `profile_id`'s seat in a match, or in every game of a series.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PeopleSeatRow {
    pub match_id: Option<String>,
    pub series_id: Option<String>,
    pub profile_id: String,
    pub token_id: String,
    pub kind: PeopleSeatKind,
    pub created_at: i64,
}

/// R7862004: a token's hidden rating on one ladder; `profile_id` its owner.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PeopleRatingRow {
    pub token_id: String,
    pub ladder: Ladder,
    pub profile_id: String,
    pub glicko: Glicko,
    pub games: i32,
    pub updated_at: i64,
}

/// R7862004: a token's season row on one ladder, with what a standings read needs beside it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PeopleRankRow {
    /// `rank.profile_id` is the token's id.
    pub rank: SeasonRank,
    /// The owner.
    pub profile_id: String,
}

/// R7862004: one token's standing as the ladder's reads take it.
#[derive(Clone, Debug, PartialEq)]
pub struct PeopleStanding {
    pub row: PeopleRankRow,
    pub token_name: String,
    /// Its hidden rating on the ladder (start, with no rating row).
    pub rating: Option<f64>,
    /// R3290000: its owner is banned.
    pub owner_banned: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BotReportRow {
    pub match_id: String,
    pub reporter_id: String,
    pub token_id: String,
    pub created_at: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BotChallengeRow {
    pub challenge_id: String,
    pub token_id: String,
    pub created_at: i64,
}

macro_rules! people_dispatch {
    ($self:ident, $name:ident ( $($arg:expr),* $(,)? )) => {
        match $self {
            Tx::Pg(t) => pg::$name(t, $($arg),*).await,
            Tx::Fake(f) => fake::$name(f, $($arg),*),
        }
    };
}

impl Tx<'_> {
    /// R7862000, R7862003: a ticket's terms, written with its ticket.
    pub async fn queue_terms_insert(&mut self, row: &QueueTerms) -> StoreResult<()> {
        people_dispatch!(self, terms_insert(row))
    }

    /// The terms of each of `ticket_ids` that has a row.
    pub async fn queue_terms_of(&mut self, ticket_ids: &[String]) -> StoreResult<Vec<QueueTerms>> {
        people_dispatch!(self, terms_of(ticket_ids))
    }

    /// The terms of the newest ticket `token_id` played, whatever its status.
    pub async fn queue_terms_latest_for_token(&mut self, token_id: &str) -> StoreResult<Option<QueueTerms>> {
        people_dispatch!(self, terms_latest_for_token(token_id))
    }

    /// R8776000: clears the address hash of the terms of every ticket enqueued before `enqueued_before` that
    /// is no longer waiting, the rest of each row kept; the rows cleared.
    pub async fn queue_terms_forget_addresses(&mut self, enqueued_before: i64) -> StoreResult<u64> {
        people_dispatch!(self, terms_forget_addresses(enqueued_before))
    }

    /// R7862009: binds a token to its account's seat. A repeat of one match's (or series') seat is refused.
    pub async fn bot_people_seats_insert(&mut self, row: &PeopleSeatRow) -> StoreResult<()> {
        people_dispatch!(self, seats_insert(row))
    }

    pub async fn bot_people_seats_of_match(&mut self, match_id: &str) -> StoreResult<Vec<PeopleSeatRow>> {
        people_dispatch!(self, seats_of_match(match_id))
    }

    pub async fn bot_people_seats_of_series(&mut self, series_id: &str) -> StoreResult<Vec<PeopleSeatRow>> {
        people_dispatch!(self, seats_of_series(series_id))
    }

    pub async fn bot_people_rating_get(
        &mut self,
        token_id: &str,
        ladder: Ladder,
    ) -> StoreResult<Option<PeopleRatingRow>> {
        people_dispatch!(self, rating_get(token_id, ladder))
    }

    pub async fn bot_people_rating_put(&mut self, row: &PeopleRatingRow) -> StoreResult<()> {
        people_dispatch!(self, rating_put(row))
    }

    /// R7862004: every token's rating on `ladder`, for a season's soft reset.
    pub async fn bot_people_ratings_of_ladder(
        &mut self,
        ladder: Ladder,
    ) -> StoreResult<Vec<PeopleRatingRow>> {
        people_dispatch!(self, ratings_of_ladder(ladder))
    }

    /// R7862004: every token's row of `season_id` on `ladder` with its name, rating and owner's ban, tokens
    /// revoked or expired at `now` left out. With `minimum`, only the rows at that ladder position or higher,
    /// none still placing among them (R8983000).
    pub async fn bot_people_standings(
        &mut self,
        season_id: &str,
        ladder: Ladder,
        now: i64,
        minimum: Option<i32>,
    ) -> StoreResult<Vec<PeopleStanding>> {
        people_dispatch!(self, standings(season_id, ladder, now, minimum))
    }

    pub async fn bot_people_rank_get(
        &mut self,
        season_id: &str,
        ladder: Ladder,
        token_id: &str,
    ) -> StoreResult<Option<PeopleRankRow>> {
        people_dispatch!(self, rank_get(season_id, ladder, token_id))
    }

    /// The token's own rated games call it. A stored `peak_jlorious` better (lower) than the row's stays, as in
    /// `ranked_put_rank`.
    pub async fn bot_people_rank_put(&mut self, row: &PeopleRankRow) -> StoreResult<()> {
        people_dispatch!(self, rank_put(row))
    }

    /// R608, R9579000: keeps the token's best Jlorious position in one targeted write, as
    /// `ranked_note_peak_jlorious` keeps a person's, so it cannot undo a game the token just finished elsewhere.
    pub async fn bot_people_note_peak_jlorious(
        &mut self,
        season_id: &str,
        ladder: Ladder,
        token_id: &str,
        position: i32,
    ) -> StoreResult<()> {
        people_dispatch!(self, note_peak_jlorious(season_id, ladder, token_id, position))
    }

    /// R7862007: the report, or `false` when this reporter has reported this match already.
    pub async fn bot_reports_insert(&mut self, row: &BotReportRow) -> StoreResult<bool> {
        people_dispatch!(self, reports_insert(row))
    }

    /// R7862007: marks `token_id`'s conduct row of `match_id` objected, as a block does (R7860008); whether a
    /// row was found.
    pub async fn bot_conduct_object_match(&mut self, token_id: &str, match_id: &str) -> StoreResult<bool> {
        people_dispatch!(self, conduct_object_match(token_id, match_id))
    }

    pub async fn bot_challenges_insert(&mut self, row: &BotChallengeRow) -> StoreResult<()> {
        people_dispatch!(self, challenges_insert(row))
    }

    pub async fn bot_challenges_of(&mut self, challenge_ids: &[String]) -> StoreResult<Vec<BotChallengeRow>> {
        people_dispatch!(self, challenges_of(challenge_ids))
    }
}

fn ladder_text(ladder: Ladder) -> &'static str {
    ladder.as_str()
}

mod pg {
    use sqlx::Row;
    use sqlx::postgres::PgRow;

    use jackioh_shared::ranked::glicko2::Glicko;
    use jackioh_shared::ranked::ladder::Ladder;

    use super::{
        BotChallengeRow, BotReportRow, PeopleRankRow, PeopleRatingRow, PeopleSeatKind, PeopleSeatRow,
        PeopleStanding, QueueTerms, ladder_text,
    };
    use crate::db::pg::PgTx;
    use crate::db::store::StoreError;

    fn uuid(text: &str) -> Option<uuid::Uuid> {
        uuid::Uuid::parse_str(text).ok()
    }

    fn uuids(texts: &[String]) -> Vec<uuid::Uuid> {
        texts.iter().filter_map(|text| uuid(text)).collect()
    }

    fn ladder_of(text: &str) -> Result<Ladder, StoreError> {
        Ladder::ALL
            .into_iter()
            .find(|ladder| ladder.as_str() == text)
            .ok_or_else(|| StoreError::from(format!("bot people: no ladder {text:?}")))
    }

    fn terms_of_row(row: &PgRow) -> Result<QueueTerms, StoreError> {
        Ok(QueueTerms {
            ticket_id: row.try_get("ticket_id")?,
            ranked: row.try_get("ranked")?,
            token_id: row.try_get("token_id")?,
            ip_hash: row.try_get("ip_hash")?,
        })
    }

    pub async fn terms_insert(t: &mut PgTx<'_>, row: &QueueTerms) -> Result<(), StoreError> {
        sqlx::query(
            "insert into public.queue_ticket_terms (ticket_id, ranked, token_id, ip_hash)
             values ($1::uuid, $2, $3::uuid, $4)",
        )
        .bind(&row.ticket_id)
        .bind(row.ranked)
        .bind(&row.token_id)
        .bind(&row.ip_hash)
        .execute(&mut **t)
        .await?;
        Ok(())
    }

    pub async fn terms_of(t: &mut PgTx<'_>, ticket_ids: &[String]) -> Result<Vec<QueueTerms>, StoreError> {
        let rows = sqlx::query(
            "select ticket_id::text, ranked, token_id::text, ip_hash from public.queue_ticket_terms
              where ticket_id = any($1) order by ticket_id",
        )
        .bind(uuids(ticket_ids))
        .fetch_all(&mut **t)
        .await?;
        rows.iter().map(terms_of_row).collect()
    }

    pub async fn terms_latest_for_token(
        t: &mut PgTx<'_>,
        token_id: &str,
    ) -> Result<Option<QueueTerms>, StoreError> {
        let Some(token) = uuid(token_id) else {
            return Ok(None);
        };
        let row = sqlx::query(
            "select q.ticket_id::text, q.ranked, q.token_id::text, q.ip_hash
               from public.queue_ticket_terms q join public.tickets k on k.id = q.ticket_id
              where q.token_id = $1 order by k.enqueued_at desc, k.id desc limit 1",
        )
        .bind(token)
        .fetch_optional(&mut **t)
        .await?;
        row.as_ref().map(terms_of_row).transpose()
    }

    pub async fn terms_forget_addresses(t: &mut PgTx<'_>, enqueued_before: i64) -> Result<u64, StoreError> {
        // `public.tickets` calls a waiting ticket `queued`.
        let done = sqlx::query(
            "update public.queue_ticket_terms q set ip_hash = null
               from public.tickets k
              where k.id = q.ticket_id and q.ip_hash is not null and k.status <> 'queued'
                and k.enqueued_at < to_timestamp($1::double precision / 1000.0)",
        )
        .bind(enqueued_before)
        .execute(&mut **t)
        .await?;
        Ok(done.rows_affected())
    }

    fn seat_of(row: &PgRow) -> Result<PeopleSeatRow, StoreError> {
        let kind: String = row.try_get("kind")?;
        Ok(PeopleSeatRow {
            match_id: row.try_get("match_id")?,
            series_id: row.try_get("series_id")?,
            profile_id: row.try_get("profile_id")?,
            token_id: row.try_get("token_id")?,
            kind: PeopleSeatKind::parse(&kind)
                .ok_or_else(|| StoreError::from(format!("bot people: no seat kind {kind:?}")))?,
            created_at: row.try_get("created_at")?,
        })
    }

    pub async fn seats_insert(t: &mut PgTx<'_>, row: &PeopleSeatRow) -> Result<(), StoreError> {
        sqlx::query(
            "insert into public.bot_people_seats (match_id, series_id, profile_id, token_id, kind, created_at)
             values ($1::uuid, $2::uuid, $3::uuid, $4::uuid, $5, $6)",
        )
        .bind(&row.match_id)
        .bind(&row.series_id)
        .bind(&row.profile_id)
        .bind(&row.token_id)
        .bind(row.kind.as_str())
        .bind(row.created_at)
        .execute(&mut **t)
        .await?;
        Ok(())
    }

    macro_rules! seat_columns {
        () => {
            "select match_id::text, series_id::text, profile_id::text, token_id::text, kind, created_at \
         from public.bot_people_seats"
        };
    }

    pub async fn seats_of_match(t: &mut PgTx<'_>, match_id: &str) -> Result<Vec<PeopleSeatRow>, StoreError> {
        let Some(id) = uuid(match_id) else {
            return Ok(Vec::new());
        };
        let rows = sqlx::query(concat!(
            seat_columns!(),
            " where match_id = $1 order by profile_id"
        ))
        .bind(id)
        .fetch_all(&mut **t)
        .await?;
        rows.iter().map(seat_of).collect()
    }

    pub async fn seats_of_series(
        t: &mut PgTx<'_>,
        series_id: &str,
    ) -> Result<Vec<PeopleSeatRow>, StoreError> {
        let Some(id) = uuid(series_id) else {
            return Ok(Vec::new());
        };
        let rows = sqlx::query(concat!(
            seat_columns!(),
            " where series_id = $1 order by profile_id"
        ))
        .bind(id)
        .fetch_all(&mut **t)
        .await?;
        rows.iter().map(seat_of).collect()
    }

    fn rating_of(row: &PgRow) -> Result<PeopleRatingRow, StoreError> {
        let ladder: String = row.try_get("ladder")?;
        Ok(PeopleRatingRow {
            token_id: row.try_get("token_id")?,
            ladder: ladder_of(&ladder)?,
            profile_id: row.try_get("profile_id")?,
            glicko: Glicko {
                rating: row.try_get("rating")?,
                deviation: row.try_get("deviation")?,
                volatility: row.try_get("volatility")?,
            },
            games: row.try_get("games")?,
            updated_at: row.try_get("updated_at")?,
        })
    }

    macro_rules! rating_columns {
        () => {
            "select token_id::text, ladder, profile_id::text, rating, deviation, volatility, games, \
             updated_at from public.bot_people_ratings"
        };
    }

    pub async fn rating_get(
        t: &mut PgTx<'_>,
        token_id: &str,
        ladder: Ladder,
    ) -> Result<Option<PeopleRatingRow>, StoreError> {
        let Some(token) = uuid(token_id) else {
            return Ok(None);
        };
        let row = sqlx::query(concat!(rating_columns!(), " where token_id = $1 and ladder = $2"))
            .bind(token)
            .bind(ladder_text(ladder))
            .fetch_optional(&mut **t)
            .await?;
        row.as_ref().map(rating_of).transpose()
    }

    pub async fn rating_put(t: &mut PgTx<'_>, row: &PeopleRatingRow) -> Result<(), StoreError> {
        sqlx::query(
            "insert into public.bot_people_ratings (token_id, ladder, profile_id, rating, deviation, volatility,
                                                    games, updated_at)
             values ($1::uuid, $2, $3::uuid, $4, $5, $6, $7, $8)
             on conflict (token_id, ladder) do update
               set rating = excluded.rating, deviation = excluded.deviation, volatility = excluded.volatility,
                   games = excluded.games, updated_at = excluded.updated_at",
        )
        .bind(&row.token_id)
        .bind(ladder_text(row.ladder))
        .bind(&row.profile_id)
        .bind(row.glicko.rating)
        .bind(row.glicko.deviation)
        .bind(row.glicko.volatility)
        .bind(row.games)
        .bind(row.updated_at)
        .execute(&mut **t)
        .await?;
        Ok(())
    }

    pub async fn ratings_of_ladder(
        t: &mut PgTx<'_>,
        ladder: Ladder,
    ) -> Result<Vec<PeopleRatingRow>, StoreError> {
        let rows = sqlx::query(concat!(rating_columns!(), " where ladder = $1 order by token_id"))
            .bind(ladder_text(ladder))
            .fetch_all(&mut **t)
            .await?;
        rows.iter().map(rating_of).collect()
    }

    fn rank_of(row: &PgRow) -> Result<PeopleRankRow, StoreError> {
        Ok(PeopleRankRow {
            rank: serde_json::from_value(row.try_get("rank")?)?,
            profile_id: row.try_get("profile_id")?,
        })
    }

    pub async fn standings(
        t: &mut PgTx<'_>,
        season_id: &str,
        ladder: Ladder,
        now: i64,
        minimum: Option<i32>,
    ) -> Result<Vec<PeopleStanding>, StoreError> {
        // A row still placing holds a null ladder, which no minimum admits.
        let rows = sqlx::query(
            "select r.rank, r.profile_id::text, bt.name, g.rating, (p.status = 'banned' or p.away) as banned
               from public.bot_people_ranks r
               join public.bot_tokens bt on bt.id = r.token_id
               join public.profiles p on p.id = r.profile_id
               left join public.bot_people_ratings g on g.token_id = r.token_id and g.ladder = r.ladder
              where r.season_id = $1 and r.ladder = $2 and bt.revoked_at is null and bt.expires_at > $3
                and ($4::integer is null or (r.rank ->> 'ladder')::integer >= $4)
              order by r.token_id",
        )
        .bind(season_id)
        .bind(ladder_text(ladder))
        .bind(now)
        .bind(minimum)
        .fetch_all(&mut **t)
        .await?;
        rows.iter()
            .map(|row| {
                Ok(PeopleStanding {
                    row: rank_of(row)?,
                    token_name: row.try_get("name")?,
                    rating: row.try_get("rating")?,
                    owner_banned: row.try_get::<Option<bool>, _>("banned")?.unwrap_or(false),
                })
            })
            .collect()
    }

    pub async fn rank_get(
        t: &mut PgTx<'_>,
        season_id: &str,
        ladder: Ladder,
        token_id: &str,
    ) -> Result<Option<PeopleRankRow>, StoreError> {
        let Some(token) = uuid(token_id) else {
            return Ok(None);
        };
        let row = sqlx::query(
            "select rank, profile_id::text from public.bot_people_ranks
              where season_id = $1 and ladder = $2 and token_id = $3",
        )
        .bind(season_id)
        .bind(ladder_text(ladder))
        .bind(token)
        .fetch_optional(&mut **t)
        .await?;
        row.as_ref().map(rank_of).transpose()
    }

    pub async fn rank_put(t: &mut PgTx<'_>, row: &PeopleRankRow) -> Result<(), StoreError> {
        sqlx::query(
            "insert into public.bot_people_ranks (season_id, ladder, token_id, profile_id, rank, updated_at)
             values ($1, $2, $3::uuid, $4::uuid, $5, $6)
             on conflict (season_id, ladder, token_id) do update
               set rank = jsonb_set(excluded.rank, '{peakJlorious}', coalesce(to_jsonb(least(
                     (bot_people_ranks.rank ->> 'peakJlorious')::integer,
                     (excluded.rank ->> 'peakJlorious')::integer)), 'null'::jsonb)),
                   updated_at = excluded.updated_at",
        )
        .bind(&row.rank.season_id)
        .bind(ladder_text(row.rank.format))
        .bind(&row.rank.profile_id)
        .bind(&row.profile_id)
        .bind(serde_json::to_value(&row.rank)?)
        .bind(row.rank.updated_at)
        .execute(&mut **t)
        .await?;
        Ok(())
    }

    /// `least` ignores NULL, so a row with no peak takes the position.
    pub async fn note_peak_jlorious(
        t: &mut PgTx<'_>,
        season_id: &str,
        ladder: Ladder,
        token_id: &str,
        position: i32,
    ) -> Result<(), StoreError> {
        sqlx::query(
            "update public.bot_people_ranks
                set rank = jsonb_set(rank, '{peakJlorious}',
                                     to_jsonb(least((rank ->> 'peakJlorious')::integer, $4::integer)))
              where season_id = $1 and ladder = $2 and token_id = $3::uuid",
        )
        .bind(season_id)
        .bind(ladder_text(ladder))
        .bind(token_id)
        .bind(position)
        .execute(&mut **t)
        .await?;
        Ok(())
    }

    pub async fn reports_insert(t: &mut PgTx<'_>, row: &BotReportRow) -> Result<bool, StoreError> {
        let done = sqlx::query(
            "insert into public.bot_reports (match_id, reporter_id, token_id, created_at)
             values ($1::uuid, $2::uuid, $3::uuid, $4) on conflict (match_id, reporter_id) do nothing",
        )
        .bind(&row.match_id)
        .bind(&row.reporter_id)
        .bind(&row.token_id)
        .bind(row.created_at)
        .execute(&mut **t)
        .await?;
        Ok(done.rows_affected() == 1)
    }

    pub async fn conduct_object_match(
        t: &mut PgTx<'_>,
        token_id: &str,
        match_id: &str,
    ) -> Result<bool, StoreError> {
        let (Some(token), Some(id)) = (uuid(token_id), uuid(match_id)) else {
            return Ok(false);
        };
        let done = sqlx::query(
            "update public.bot_conduct set objected = true
              where token_id = $1 and match_id = $2 and vs_person and ending is not null",
        )
        .bind(token)
        .bind(id)
        .execute(&mut **t)
        .await?;
        Ok(done.rows_affected() > 0)
    }

    pub async fn challenges_insert(t: &mut PgTx<'_>, row: &BotChallengeRow) -> Result<(), StoreError> {
        sqlx::query(
            "insert into public.bot_challenges (challenge_id, token_id, created_at) values ($1::uuid, $2::uuid, $3)",
        )
        .bind(&row.challenge_id)
        .bind(&row.token_id)
        .bind(row.created_at)
        .execute(&mut **t)
        .await?;
        Ok(())
    }

    pub async fn challenges_of(
        t: &mut PgTx<'_>,
        challenge_ids: &[String],
    ) -> Result<Vec<BotChallengeRow>, StoreError> {
        let ids = uuids(challenge_ids);
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let rows = sqlx::query(
            "select challenge_id::text, token_id::text, created_at from public.bot_challenges
              where challenge_id = any($1) order by challenge_id",
        )
        .bind(ids)
        .fetch_all(&mut **t)
        .await?;
        rows.iter()
            .map(|row| {
                Ok(BotChallengeRow {
                    challenge_id: row.try_get("challenge_id")?,
                    token_id: row.try_get("token_id")?,
                    created_at: row.try_get("created_at")?,
                })
            })
            .collect()
    }
}

mod fake {
    use jackioh_shared::ranked::ladder::Ladder;

    use super::{
        BotChallengeRow, BotReportRow, PeopleRankRow, PeopleRatingRow, PeopleSeatRow, PeopleStanding,
        QueueTerms,
    };
    use crate::db::fake::FakeTx;
    use crate::db::store::{ProfileStatus, StoreError, TicketStatus};

    pub fn terms_insert(f: &mut FakeTx<'_>, row: &QueueTerms) -> Result<(), StoreError> {
        crate::db::fake::call(f, "botPeople.termsInsert")?;
        let tables = f.tables();
        if !tables.tickets.iter().any(|ticket| ticket.id == row.ticket_id) {
            return Err(StoreError::from("queue_ticket_terms.ticket_id: no such ticket"));
        }
        if tables
            .queue_ticket_terms
            .iter()
            .any(|held| held.ticket_id == row.ticket_id)
        {
            return Err(StoreError::from("queue_ticket_terms.ticket_id is unique"));
        }
        tables.queue_ticket_terms.push(row.clone());
        Ok(())
    }

    pub fn terms_of(f: &mut FakeTx<'_>, ticket_ids: &[String]) -> Result<Vec<QueueTerms>, StoreError> {
        crate::db::fake::call(f, "botPeople.termsOf")?;
        let mut rows: Vec<QueueTerms> = f
            .tables()
            .queue_ticket_terms
            .iter()
            .filter(|row| ticket_ids.contains(&row.ticket_id))
            .cloned()
            .collect();
        rows.sort_by(|a, b| a.ticket_id.cmp(&b.ticket_id));
        Ok(rows)
    }

    pub fn terms_latest_for_token(
        f: &mut FakeTx<'_>,
        token_id: &str,
    ) -> Result<Option<QueueTerms>, StoreError> {
        crate::db::fake::call(f, "botPeople.termsLatestForToken")?;
        let tables = f.tables();
        Ok(tables
            .queue_ticket_terms
            .iter()
            .filter(|row| row.token_id.as_deref() == Some(token_id))
            .filter_map(|row| {
                let ticket = tables.tickets.iter().find(|ticket| ticket.id == row.ticket_id)?;
                Some(((ticket.enqueued_at, ticket.id.clone()), row))
            })
            .max_by(|a, b| a.0.cmp(&b.0))
            .map(|(_, row)| row.clone()))
    }

    pub fn terms_forget_addresses(f: &mut FakeTx<'_>, enqueued_before: i64) -> Result<u64, StoreError> {
        crate::db::fake::call(f, "botPeople.termsForgetAddresses")?;
        let tables = f.tables();
        let mut cleared = 0;
        for row in &mut tables.queue_ticket_terms {
            let closed = tables.tickets.iter().any(|ticket| {
                ticket.id == row.ticket_id
                    && ticket.status != TicketStatus::Open
                    && ticket.enqueued_at < enqueued_before
            });
            if closed && row.ip_hash.take().is_some() {
                cleared += 1;
            }
        }
        Ok(cleared)
    }

    pub fn seats_insert(f: &mut FakeTx<'_>, row: &PeopleSeatRow) -> Result<(), StoreError> {
        crate::db::fake::call(f, "botPeople.seatsInsert")?;
        if row.match_id.is_some() == row.series_id.is_some() {
            return Err(StoreError::from("bot_people_seats: one of a match and a series"));
        }
        let seats = &mut f.tables().bot_people_seats;
        if seats.iter().any(|held| {
            held.profile_id == row.profile_id
                && held.match_id == row.match_id
                && held.series_id == row.series_id
        }) {
            return Err(StoreError::from("bot_people_seats: one token a seat"));
        }
        seats.push(row.clone());
        Ok(())
    }

    pub fn seats_of_match(f: &mut FakeTx<'_>, match_id: &str) -> Result<Vec<PeopleSeatRow>, StoreError> {
        crate::db::fake::call(f, "botPeople.seatsOfMatch")?;
        let mut rows: Vec<PeopleSeatRow> = f
            .tables()
            .bot_people_seats
            .iter()
            .filter(|row| row.match_id.as_deref() == Some(match_id))
            .cloned()
            .collect();
        rows.sort_by(|a, b| a.profile_id.cmp(&b.profile_id));
        Ok(rows)
    }

    pub fn seats_of_series(f: &mut FakeTx<'_>, series_id: &str) -> Result<Vec<PeopleSeatRow>, StoreError> {
        crate::db::fake::call(f, "botPeople.seatsOfSeries")?;
        let mut rows: Vec<PeopleSeatRow> = f
            .tables()
            .bot_people_seats
            .iter()
            .filter(|row| row.series_id.as_deref() == Some(series_id))
            .cloned()
            .collect();
        rows.sort_by(|a, b| a.profile_id.cmp(&b.profile_id));
        Ok(rows)
    }

    pub fn rating_get(
        f: &mut FakeTx<'_>,
        token_id: &str,
        ladder: Ladder,
    ) -> Result<Option<PeopleRatingRow>, StoreError> {
        crate::db::fake::call(f, "botPeople.ratingGet")?;
        Ok(f.tables()
            .bot_people_ratings
            .iter()
            .find(|row| row.token_id == token_id && row.ladder == ladder)
            .cloned())
    }

    pub fn rating_put(f: &mut FakeTx<'_>, row: &PeopleRatingRow) -> Result<(), StoreError> {
        crate::db::fake::call(f, "botPeople.ratingPut")?;
        if row.games < 0 || row.glicko.deviation <= 0.0 || row.glicko.volatility <= 0.0 {
            return Err(StoreError::from("bot_people_ratings: a value out of range"));
        }
        let ratings = &mut f.tables().bot_people_ratings;
        match ratings
            .iter_mut()
            .find(|held| held.token_id == row.token_id && held.ladder == row.ladder)
        {
            Some(held) => *held = row.clone(),
            None => ratings.push(row.clone()),
        }
        Ok(())
    }

    pub fn ratings_of_ladder(f: &mut FakeTx<'_>, ladder: Ladder) -> Result<Vec<PeopleRatingRow>, StoreError> {
        crate::db::fake::call(f, "botPeople.ratingsOfLadder")?;
        let mut rows: Vec<PeopleRatingRow> = f
            .tables()
            .bot_people_ratings
            .iter()
            .filter(|row| row.ladder == ladder)
            .cloned()
            .collect();
        rows.sort_by(|a, b| a.token_id.cmp(&b.token_id));
        Ok(rows)
    }

    pub fn standings(
        f: &mut FakeTx<'_>,
        season_id: &str,
        ladder: Ladder,
        now: i64,
        minimum: Option<i32>,
    ) -> Result<Vec<PeopleStanding>, StoreError> {
        crate::db::fake::call(f, "botPeople.standings")?;
        let tables = f.tables();
        let mut rows: Vec<PeopleStanding> = tables
            .bot_people_ranks
            .iter()
            .filter(|row| row.rank.season_id == season_id && row.rank.format == ladder)
            .filter(|row| minimum.is_none_or(|floor| row.rank.ladder.is_some_and(|at| at >= floor)))
            .filter_map(|row| {
                let token = tables
                    .bot_tokens
                    .iter()
                    .find(|token| token.id == row.rank.profile_id && token.is_live(now))?;
                let owner = tables
                    .profiles
                    .iter()
                    .find(|profile| profile.id == row.profile_id)?;
                Some(PeopleStanding {
                    row: row.clone(),
                    token_name: token.name.clone(),
                    rating: tables
                        .bot_people_ratings
                        .iter()
                        .find(|rating| rating.token_id == token.id && rating.ladder == ladder)
                        .map(|rating| rating.glicko.rating),
                    owner_banned: owner.status == ProfileStatus::Banned,
                })
            })
            .collect();
        rows.sort_by(|a, b| a.row.rank.profile_id.cmp(&b.row.rank.profile_id));
        Ok(rows)
    }

    pub fn rank_get(
        f: &mut FakeTx<'_>,
        season_id: &str,
        ladder: Ladder,
        token_id: &str,
    ) -> Result<Option<PeopleRankRow>, StoreError> {
        crate::db::fake::call(f, "botPeople.rankGet")?;
        Ok(f.tables()
            .bot_people_ranks
            .iter()
            .find(|row| {
                row.rank.season_id == season_id
                    && row.rank.format == ladder
                    && row.rank.profile_id == token_id
            })
            .cloned())
    }

    pub fn rank_put(f: &mut FakeTx<'_>, row: &PeopleRankRow) -> Result<(), StoreError> {
        crate::db::fake::call(f, "botPeople.rankPut")?;
        let ranks = &mut f.tables().bot_people_ranks;
        match ranks.iter_mut().find(|held| {
            held.rank.season_id == row.rank.season_id
                && held.rank.format == row.rank.format
                && held.rank.profile_id == row.rank.profile_id
        }) {
            Some(held) => {
                let best = [held.rank.peak_jlorious, row.rank.peak_jlorious];
                held.rank = row.rank.clone();
                held.rank.peak_jlorious = best.into_iter().flatten().min();
            }
            None => ranks.push(row.clone()),
        }
        Ok(())
    }

    pub fn note_peak_jlorious(
        f: &mut FakeTx<'_>,
        season_id: &str,
        ladder: Ladder,
        token_id: &str,
        position: i32,
    ) -> Result<(), StoreError> {
        crate::db::fake::call(f, "botPeople.notePeakJlorious")?;
        if let Some(held) = f.tables().bot_people_ranks.iter_mut().find(|held| {
            held.rank.season_id == season_id && held.rank.format == ladder && held.rank.profile_id == token_id
        }) {
            let peak = held.rank.peak_jlorious;
            held.rank.peak_jlorious = Some(peak.map_or(position, |peak| peak.min(position)));
        }
        Ok(())
    }

    pub fn reports_insert(f: &mut FakeTx<'_>, row: &BotReportRow) -> Result<bool, StoreError> {
        crate::db::fake::call(f, "botPeople.reportsInsert")?;
        let reports = &mut f.tables().bot_reports;
        if reports
            .iter()
            .any(|held| held.match_id == row.match_id && held.reporter_id == row.reporter_id)
        {
            return Ok(false);
        }
        reports.push(row.clone());
        Ok(true)
    }

    pub fn conduct_object_match(
        f: &mut FakeTx<'_>,
        token_id: &str,
        match_id: &str,
    ) -> Result<bool, StoreError> {
        crate::db::fake::call(f, "botPeople.conductObjectMatch")?;
        let mut found = false;
        for row in f.tables().bot_conduct.iter_mut().filter(|row| {
            row.token_id == token_id && row.match_id == match_id && row.vs_person && row.ending.is_some()
        }) {
            row.objected = true;
            found = true;
        }
        Ok(found)
    }

    pub fn challenges_insert(f: &mut FakeTx<'_>, row: &BotChallengeRow) -> Result<(), StoreError> {
        crate::db::fake::call(f, "botPeople.challengesInsert")?;
        let challenges = &mut f.tables().bot_challenges;
        if challenges
            .iter()
            .any(|held| held.challenge_id == row.challenge_id)
        {
            return Err(StoreError::from("bot_challenges.challenge_id is unique"));
        }
        challenges.push(row.clone());
        Ok(())
    }

    pub fn challenges_of(
        f: &mut FakeTx<'_>,
        challenge_ids: &[String],
    ) -> Result<Vec<BotChallengeRow>, StoreError> {
        crate::db::fake::call(f, "botPeople.challengesOf")?;
        let mut rows: Vec<BotChallengeRow> = f
            .tables()
            .bot_challenges
            .iter()
            .filter(|row| challenge_ids.contains(&row.challenge_id))
            .cloned()
            .collect();
        rows.sort_by(|a, b| a.challenge_id.cmp(&b.challenge_id));
        Ok(rows)
    }
}
