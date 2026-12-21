//! `public.bot_tokens` (migration 0117, its standing 0119), `public.bot_conduct` (0118, widened by 0119) and
//! `public.bot_hour_counts` (0119) over Postgres (`pg`) or the fake (`FakeTables::bot_tokens`,
//! `FakeTables::bot_conduct`, `FakeTables::bot_standings`, `FakeTables::bot_hour_counts`), as `admin::store` is
//! shaped: each method is a `Tx` method `bot_tokens_<verb>`, `bot_conduct_<verb>`, `bot_standing_<verb>` or
//! `bot_hour_counts_<verb>`. Times are epoch ms.

use indexmap::IndexMap;
use jackioh_engine::wire::PlayerId;
use jackioh_shared::bot_api::BotScope;
use jackioh_shared::bot_conduct::{BotStanding, ConductReading, GameConduct, GameEnding};
use serde::{Deserialize, Serialize};

use crate::db::store::{StoreError, StoreResult, Tx};

/// One row. `token_hash` and `last_ip_hash` never leave the server ([`BotTokenView`] drops them).
#[derive(Clone, Debug, PartialEq)]
pub struct BotToken {
    pub id: String,
    pub profile_id: String,
    pub name: String,
    pub token_hash: String,
    pub scopes: Vec<BotScope>,
    pub created_at: i64,
    pub expires_at: i64,
    pub revoked_at: Option<i64>,
    pub last_used_at: Option<i64>,
    pub last_ip_hash: Option<String>,
    pub standing: String,
}

impl BotToken {
    /// Neither revoked nor expired at `now`.
    pub fn is_live(&self, now: i64) -> bool {
        self.revoked_at.is_none() && self.expires_at > now
    }
}

/// A token as its owner's list shows it.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BotTokenView {
    pub id: String,
    pub name: String,
    pub scopes: Vec<BotScope>,
    pub standing: String,
    pub created_at: i64,
    pub expires_at: i64,
    pub revoked_at: Option<i64>,
    pub last_used_at: Option<i64>,
}

impl From<&BotToken> for BotTokenView {
    fn from(token: &BotToken) -> BotTokenView {
        BotTokenView {
            id: token.id.clone(),
            name: token.name.clone(),
            scopes: token.scopes.clone(),
            standing: token.standing.clone(),
            created_at: token.created_at,
            expires_at: token.expires_at,
            revoked_at: token.revoked_at,
            last_used_at: token.last_used_at,
        }
    }
}

/// R7859005: one bot seat's conduct in one match, counted by its actor and written with the result.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BotConductRow {
    pub match_id: String,
    /// The home seat: the one the account began in.
    pub seat: PlayerId,
    pub token_id: String,
    pub refused: i32,
    pub too_fast: i32,
    pub expired: i32,
    pub malformed: i32,
    pub recorded_at: i64,
    /// R7860000: every action it sent (accepted, refused, too fast), its turns, those the turn clock ended,
    /// its idle turns, how the game ended for it and on which turn, whether the other seat was a person, and
    /// whether that person objected. `ending` is `None` only on a row written before 0119.
    pub actions_sent: i32,
    pub turns: i32,
    pub clock_turns: i32,
    pub idle_turns: i32,
    pub ending: Option<GameEnding>,
    pub ended_turn: Option<i32>,
    pub vs_person: bool,
    pub objected: bool,
}

fn count(value: i32) -> u32 {
    u32::try_from(value).unwrap_or(0)
}

impl BotConductRow {
    /// The game as `bot_conduct::standing` reads it; `None` for a row older than 0119.
    pub fn game(&self) -> Option<GameConduct> {
        Some(GameConduct {
            actions_sent: count(self.actions_sent),
            refused: count(self.refused),
            too_fast: count(self.too_fast),
            malformed: count(self.malformed),
            turns: count(self.turns),
            clock_turns: count(self.clock_turns),
            idle_turns: count(self.idle_turns),
            ending: self.ending?,
            ended_turn: count(self.ended_turn.unwrap_or(0)),
            vs_person: self.vs_person,
            objected: self.objected,
        })
    }
}

/// R7860012: a token's standing as the conduct tracker keeps it (0119's columns).
#[derive(Clone, Debug, PartialEq)]
pub struct BotStandingRow {
    pub token_id: String,
    pub profile_id: String,
    pub name: String,
    pub standing: BotStanding,
    pub strikes: u32,
    pub suspended_until: Option<i64>,
    /// When the standing began: the window reads the games since. The token's mint before any change.
    pub standing_since: i64,
    pub reasons: Vec<ConductReading>,
    pub revoked_at: Option<i64>,
}

/// R7860012: what one reassessment writes.
#[derive(Clone, Debug, PartialEq)]
pub struct BotStandingUpdate {
    pub standing: BotStanding,
    pub strikes: u32,
    pub suspended_until: Option<i64>,
    pub standing_since: i64,
    pub reasons: Vec<ConductReading>,
}

/// What the fake keeps of 0119's token columns, by token.
#[derive(Clone, Debug, PartialEq)]
pub struct FakeBotStanding {
    pub token_id: String,
    pub strikes: u32,
    pub suspended_until: Option<i64>,
    pub standing_since: Option<i64>,
    pub reasons: Vec<ConductReading>,
}

/// R7860010: one token's counts in one hour.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BotHourCountsRow {
    pub token_id: String,
    pub hour_start: i64,
    pub refusals: i32,
    pub queue_churn: i32,
}

fn reasons_of(value: serde_json::Value) -> Vec<ConductReading> {
    serde_json::from_value(value).unwrap_or_default()
}

/// The ledgers migration 0117 gave `bot_token_id`, in its order.
pub const STAMPED_LEDGERS: [&str; 11] = [
    "collection_grants",
    "jlore_grants",
    "inventory_grants",
    "economy_counter_grants",
    "set_track_grants",
    "quest_grants",
    "cosmetic_grants",
    "news_claims",
    "rating_grants",
    "fleet_track_grants",
    "admin_actions",
];

fn scopes_of(texts: &[String]) -> Result<Vec<BotScope>, StoreError> {
    texts
        .iter()
        .map(|text| BotScope::parse(text).ok_or_else(|| StoreError::from(format!("bot: no scope {text:?}"))))
        .collect()
}

macro_rules! bot_dispatch {
    ($self:ident, $name:ident ( $($arg:expr),* $(,)? )) => {
        match $self {
            Tx::Pg(t) => pg::$name(t, $($arg),*).await,
            Tx::Fake(f) => fake::$name(f, $($arg),*),
        }
    };
}

impl Tx<'_> {
    pub async fn bot_tokens_insert(&mut self, token: &BotToken) -> StoreResult<()> {
        bot_dispatch!(self, insert(token))
    }

    /// The token whose hash is `token_hash`, whatever its state.
    pub async fn bot_tokens_by_hash(&mut self, token_hash: &str) -> StoreResult<Option<BotToken>> {
        bot_dispatch!(self, by_hash(token_hash))
    }

    /// Every token of the account, revoked and expired ones too, newest first.
    pub async fn bot_tokens_list(&mut self, profile_id: &str) -> StoreResult<Vec<BotToken>> {
        bot_dispatch!(self, list(profile_id))
    }

    /// [`Self::bot_tokens_list`] for each of `profile_ids` in one read: the owners that hold a token, each with
    /// its tokens in that read's order (newest first). An owner with none, or an id that is no account's, is
    /// left out.
    pub async fn bot_tokens_list_of(
        &mut self,
        profile_ids: &[String],
    ) -> StoreResult<IndexMap<String, Vec<BotToken>>> {
        let mut by_owner: IndexMap<String, Vec<BotToken>> = IndexMap::new();
        if profile_ids.is_empty() {
            return Ok(by_owner);
        }
        let rows: Vec<BotToken> = bot_dispatch!(self, list_of(profile_ids))?;
        for token in rows {
            by_owner.entry(token.profile_id.clone()).or_default().push(token);
        }
        Ok(by_owner)
    }

    /// Sets `revoked_at` on the account's token `id` unless already set; false when it holds no such token.
    pub async fn bot_tokens_revoke(&mut self, profile_id: &str, id: &str, at: i64) -> StoreResult<bool> {
        bot_dispatch!(self, revoke(profile_id, id, at))
    }

    pub async fn bot_tokens_touch(&mut self, id: &str, at: i64, ip_hash: &str) -> StoreResult<()> {
        bot_dispatch!(self, touch(id, at, ip_hash))
    }

    /// Binds the token whose request this transaction serves, so every ledger row it writes records it.
    pub async fn bot_tokens_stamp(&mut self, token_id: &str) -> StoreResult<()> {
        bot_dispatch!(self, stamp(token_id))
    }

    /// How many rows of each of [`STAMPED_LEDGERS`] record `token_id`, the empty ones left out.
    pub async fn bot_tokens_ledger_rows(&mut self, token_id: &str) -> StoreResult<Vec<(String, i64)>> {
        bot_dispatch!(self, ledger_rows(token_id))
    }

    /// R7859005: writes each row, adding its counts to a row already held for its (match, seat, token)
    /// and keeping the later `recorded_at`.
    pub async fn bot_conduct_record(&mut self, rows: &[BotConductRow]) -> StoreResult<()> {
        bot_dispatch!(self, conduct_record(rows))
    }

    /// R7859005: every conduct row of `token_id`, newest first, then by match and seat.
    pub async fn bot_conduct_for_token(&mut self, token_id: &str) -> StoreResult<Vec<BotConductRow>> {
        bot_dispatch!(self, conduct_for_token(token_id))
    }

    /// R7860011: the newest `limit` rows of `token_id` recorded after `since` (the game that set a standing,
    /// recorded at its start, is not read again) that a judgement reads (0119's, `ending` set), newest first.
    pub async fn bot_conduct_window(
        &mut self,
        token_id: &str,
        since: i64,
        limit: i64,
    ) -> StoreResult<Vec<BotConductRow>> {
        bot_dispatch!(self, conduct_window(token_id, since, limit))
    }

    /// R7860017: how many of `token_id`'s games with no person were recorded at or after `since`.
    pub async fn bot_conduct_arena_since(&mut self, token_id: &str, since: i64) -> StoreResult<i64> {
        bot_dispatch!(self, conduct_arena_since(token_id, since))
    }

    /// R7860008: marks objected the newest row, recorded at or after `since`, of a token of `blocked` from a
    /// game against `blocker`; the token's id, or `None` when no row fits.
    pub async fn bot_conduct_object(
        &mut self,
        blocked: &str,
        blocker: &str,
        since: i64,
    ) -> StoreResult<Option<String>> {
        bot_dispatch!(self, conduct_object(blocked, blocker, since))
    }

    /// R7860012: the token's standing, its row locked for the transaction (`for update`).
    pub async fn bot_standing_get(&mut self, token_id: &str) -> StoreResult<Option<BotStandingRow>> {
        bot_dispatch!(self, standing_get(token_id))
    }

    /// R7860012: writes one reassessment.
    pub async fn bot_standing_set(&mut self, token_id: &str, update: &BotStandingUpdate) -> StoreResult<()> {
        bot_dispatch!(self, standing_set(token_id, update))
    }

    /// R7860018: the disabled tokens, newest disabled first, at most `limit`.
    pub async fn bot_standing_disabled(&mut self, limit: i64) -> StoreResult<Vec<BotStandingRow>> {
        bot_dispatch!(self, standing_disabled(limit))
    }

    /// R7860010: adds `refusals` and `queue_churn` to `token_id`'s row of the hour starting `hour_start`.
    pub async fn bot_hour_counts_add(&mut self, row: &BotHourCountsRow) -> StoreResult<()> {
        bot_dispatch!(self, hour_counts_add(row))
    }

    /// R7860010: `token_id`'s counts for the hour starting `hour_start` (zeros when none).
    pub async fn bot_hour_counts_get(
        &mut self,
        token_id: &str,
        hour_start: i64,
    ) -> StoreResult<BotHourCountsRow> {
        bot_dispatch!(self, hour_counts_get(token_id, hour_start))
    }

    /// R7860022: drops `token_id`'s counts for the hour starting `hour_start`.
    pub async fn bot_hour_counts_clear(&mut self, token_id: &str, hour_start: i64) -> StoreResult<()> {
        bot_dispatch!(self, hour_counts_clear(token_id, hour_start))
    }

    /// R7865001: the retention purge's step for a token's own records: deletes every conduct row recorded
    /// before `conduct_before`, every hour row of an hour that started before `hours_before`, and both of
    /// any token whose row is gone (its account deleted).
    pub async fn bot_records_purge(
        &mut self,
        conduct_before: i64,
        hours_before: i64,
    ) -> StoreResult<BotRecordsPurged> {
        bot_dispatch!(self, records_purge(conduct_before, hours_before))
    }
}

/// R7865001: what one pass of `Tx::bot_records_purge` deleted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BotRecordsPurged {
    pub conduct: u64,
    pub hours: u64,
}

pub(super) mod pg {
    use sqlx::Row;
    use sqlx::postgres::PgRow;

    use jackioh_shared::bot_conduct::{BotStanding, GameEnding};

    use super::{
        BotConductRow, BotHourCountsRow, BotRecordsPurged, BotStandingRow, BotStandingUpdate, BotToken,
        reasons_of, scopes_of,
    };
    use crate::db::pg::PgTx;
    use crate::db::store::StoreError;

    macro_rules! columns {
        () => {
            "id::text, profile_id::text, name, token_hash, scopes, created_at, expires_at, revoked_at, \
             last_used_at, last_ip_hash, standing"
        };
    }

    /// One count per ledger of [`STAMPED_LEDGERS`](super::STAMPED_LEDGERS), as `ledger_rows` reads them.
    const LEDGER_ROWS_SQL: &str = "select tbl, n from (
        select 'collection_grants' as tbl, count(*) as n from public.collection_grants where bot_token_id = $1::uuid
        union all select 'jlore_grants', count(*) from public.jlore_grants where bot_token_id = $1::uuid
        union all select 'inventory_grants', count(*) from public.inventory_grants where bot_token_id = $1::uuid
        union all select 'economy_counter_grants', count(*) from public.economy_counter_grants where bot_token_id = $1::uuid
        union all select 'set_track_grants', count(*) from public.set_track_grants where bot_token_id = $1::uuid
        union all select 'quest_grants', count(*) from public.quest_grants where bot_token_id = $1::uuid
        union all select 'cosmetic_grants', count(*) from public.cosmetic_grants where bot_token_id = $1::uuid
        union all select 'news_claims', count(*) from public.news_claims where bot_token_id = $1::uuid
        union all select 'rating_grants', count(*) from public.rating_grants where bot_token_id = $1::uuid
        union all select 'fleet_track_grants', count(*) from public.fleet_track_grants where bot_token_id = $1::uuid
        union all select 'admin_actions', count(*) from public.admin_actions where bot_token_id = $1::uuid
    ) counted where n > 0 order by tbl";

    fn token_of(row: &PgRow) -> Result<BotToken, StoreError> {
        Ok(BotToken {
            id: row.try_get("id")?,
            profile_id: row.try_get("profile_id")?,
            name: row.try_get("name")?,
            token_hash: row.try_get("token_hash")?,
            scopes: scopes_of(&row.try_get::<Vec<String>, _>("scopes")?)?,
            created_at: row.try_get("created_at")?,
            expires_at: row.try_get("expires_at")?,
            revoked_at: row.try_get("revoked_at")?,
            last_used_at: row.try_get("last_used_at")?,
            last_ip_hash: row.try_get("last_ip_hash")?,
            standing: row.try_get("standing")?,
        })
    }

    pub async fn insert(t: &mut PgTx<'_>, token: &BotToken) -> Result<(), StoreError> {
        let scopes: Vec<&str> = token.scopes.iter().map(|scope| scope.as_str()).collect();
        sqlx::query(
            "insert into public.bot_tokens (id, profile_id, name, token_hash, scopes, created_at, expires_at,
                                            revoked_at, last_used_at, last_ip_hash, standing)
             values ($1::uuid, $2::uuid, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
        )
        .bind(&token.id)
        .bind(&token.profile_id)
        .bind(&token.name)
        .bind(&token.token_hash)
        .bind(&scopes)
        .bind(token.created_at)
        .bind(token.expires_at)
        .bind(token.revoked_at)
        .bind(token.last_used_at)
        .bind(&token.last_ip_hash)
        .bind(&token.standing)
        .execute(&mut **t)
        .await?;
        Ok(())
    }

    pub async fn by_hash(t: &mut PgTx<'_>, token_hash: &str) -> Result<Option<BotToken>, StoreError> {
        let row = sqlx::query(concat!(
            "select ",
            columns!(),
            " from public.bot_tokens where token_hash = $1"
        ))
        .bind(token_hash)
        .fetch_optional(&mut **t)
        .await?;
        row.as_ref().map(token_of).transpose()
    }

    pub async fn list(t: &mut PgTx<'_>, profile_id: &str) -> Result<Vec<BotToken>, StoreError> {
        let rows = sqlx::query(concat!(
            "select ",
            columns!(),
            " from public.bot_tokens where profile_id = $1::uuid order by created_at desc, id desc"
        ))
        .bind(profile_id)
        .fetch_all(&mut **t)
        .await?;
        rows.iter().map(token_of).collect()
    }

    pub async fn list_of(t: &mut PgTx<'_>, profile_ids: &[String]) -> Result<Vec<BotToken>, StoreError> {
        let owners: Vec<uuid::Uuid> = profile_ids
            .iter()
            .filter_map(|id| uuid::Uuid::parse_str(id).ok())
            .collect();
        let rows = sqlx::query(concat!(
            "select ",
            columns!(),
            " from public.bot_tokens where profile_id = any($1) order by profile_id, created_at desc, id desc"
        ))
        .bind(owners)
        .fetch_all(&mut **t)
        .await?;
        rows.iter().map(token_of).collect()
    }

    pub async fn revoke(t: &mut PgTx<'_>, profile_id: &str, id: &str, at: i64) -> Result<bool, StoreError> {
        let Ok(id) = uuid::Uuid::parse_str(id) else {
            return Ok(false);
        };
        let held: Option<i32> = sqlx::query_scalar(
            "update public.bot_tokens set revoked_at = coalesce(revoked_at, $3)
             where id = $1 and profile_id = $2::uuid returning 1",
        )
        .bind(id)
        .bind(profile_id)
        .bind(at)
        .fetch_optional(&mut **t)
        .await?;
        Ok(held.is_some())
    }

    pub async fn touch(t: &mut PgTx<'_>, id: &str, at: i64, ip_hash: &str) -> Result<(), StoreError> {
        sqlx::query("update public.bot_tokens set last_used_at = $2, last_ip_hash = $3 where id = $1::uuid")
            .bind(id)
            .bind(at)
            .bind(ip_hash)
            .execute(&mut **t)
            .await?;
        Ok(())
    }

    pub async fn stamp(t: &mut PgTx<'_>, token_id: &str) -> Result<(), StoreError> {
        sqlx::query("select set_config('jackioh.bot_token_id', $1, true)")
            .bind(token_id)
            .execute(&mut **t)
            .await?;
        Ok(())
    }

    pub async fn ledger_rows(t: &mut PgTx<'_>, token_id: &str) -> Result<Vec<(String, i64)>, StoreError> {
        let rows = sqlx::query(LEDGER_ROWS_SQL)
            .bind(token_id)
            .fetch_all(&mut **t)
            .await?;
        rows.iter()
            .map(|row| Ok((row.try_get("tbl")?, row.try_get("n")?)))
            .collect()
    }
    pub async fn conduct_record(t: &mut PgTx<'_>, rows: &[BotConductRow]) -> Result<(), StoreError> {
        for row in rows {
            sqlx::query(
                "insert into public.bot_conduct (match_id, seat, token_id, refused, too_fast, expired, malformed,
                                                 recorded_at, actions_sent, turns, clock_turns, idle_turns, ending,
                                                 ended_turn, vs_person, objected)
                 values ($1::uuid, $2, $3::uuid, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16)
                 on conflict (match_id, seat, token_id) do update
                   set refused = bot_conduct.refused + excluded.refused,
                       too_fast = bot_conduct.too_fast + excluded.too_fast,
                       expired = bot_conduct.expired + excluded.expired,
                       malformed = bot_conduct.malformed + excluded.malformed,
                       actions_sent = bot_conduct.actions_sent + excluded.actions_sent,
                       turns = bot_conduct.turns + excluded.turns,
                       clock_turns = bot_conduct.clock_turns + excluded.clock_turns,
                       idle_turns = bot_conduct.idle_turns + excluded.idle_turns,
                       ending = coalesce(excluded.ending, bot_conduct.ending),
                       ended_turn = coalesce(excluded.ended_turn, bot_conduct.ended_turn),
                       vs_person = bot_conduct.vs_person or excluded.vs_person,
                       objected = bot_conduct.objected or excluded.objected,
                       recorded_at = greatest(bot_conduct.recorded_at, excluded.recorded_at)",
            )
            .bind(&row.match_id)
            .bind(row.seat.as_str())
            .bind(&row.token_id)
            .bind(row.refused)
            .bind(row.too_fast)
            .bind(row.expired)
            .bind(row.malformed)
            .bind(row.recorded_at)
            .bind(row.actions_sent)
            .bind(row.turns)
            .bind(row.clock_turns)
            .bind(row.idle_turns)
            .bind(row.ending.map(GameEnding::as_str))
            .bind(row.ended_turn)
            .bind(row.vs_person)
            .bind(row.objected)
            .execute(&mut **t)
            .await?;
        }
        Ok(())
    }

    macro_rules! conduct_columns {
        () => {
            "match_id::text, seat, token_id::text, refused, too_fast, expired, malformed, recorded_at, \
             actions_sent, turns, clock_turns, idle_turns, ending, ended_turn, vs_person, objected"
        };
    }

    pub(in crate::bot_api) fn conduct_of(row: &PgRow) -> Result<BotConductRow, StoreError> {
        let seat: String = row.try_get("seat")?;
        let ending: Option<String> = row.try_get("ending")?;
        Ok(BotConductRow {
            match_id: row.try_get("match_id")?,
            seat: seat.parse().map_err(StoreError::from)?,
            token_id: row.try_get("token_id")?,
            refused: row.try_get("refused")?,
            too_fast: row.try_get("too_fast")?,
            expired: row.try_get("expired")?,
            malformed: row.try_get("malformed")?,
            recorded_at: row.try_get("recorded_at")?,
            actions_sent: row.try_get("actions_sent")?,
            turns: row.try_get("turns")?,
            clock_turns: row.try_get("clock_turns")?,
            idle_turns: row.try_get("idle_turns")?,
            ending: ending
                .map(|text| {
                    GameEnding::parse(&text)
                        .ok_or_else(|| StoreError::from(format!("bot conduct: no ending {text:?}")))
                })
                .transpose()?,
            ended_turn: row.try_get("ended_turn")?,
            vs_person: row.try_get("vs_person")?,
            objected: row.try_get("objected")?,
        })
    }

    pub async fn conduct_for_token(
        t: &mut PgTx<'_>,
        token_id: &str,
    ) -> Result<Vec<BotConductRow>, StoreError> {
        let Ok(token_id) = uuid::Uuid::parse_str(token_id) else {
            return Ok(Vec::new());
        };
        let rows = sqlx::query(concat!(
            "select ",
            conduct_columns!(),
            " from public.bot_conduct
              where token_id = $1
              order by recorded_at desc, match_id, seat"
        ))
        .bind(token_id)
        .fetch_all(&mut **t)
        .await?;
        rows.iter().map(conduct_of).collect()
    }

    pub async fn conduct_window(
        t: &mut PgTx<'_>,
        token_id: &str,
        since: i64,
        limit: i64,
    ) -> Result<Vec<BotConductRow>, StoreError> {
        let Ok(token_id) = uuid::Uuid::parse_str(token_id) else {
            return Ok(Vec::new());
        };
        let rows = sqlx::query(concat!(
            "select ",
            conduct_columns!(),
            " from public.bot_conduct
              where token_id = $1 and recorded_at > $2 and ending is not null
              order by recorded_at desc, match_id, seat
              limit $3"
        ))
        .bind(token_id)
        .bind(since)
        .bind(limit)
        .fetch_all(&mut **t)
        .await?;
        rows.iter().map(conduct_of).collect()
    }

    pub async fn conduct_arena_since(
        t: &mut PgTx<'_>,
        token_id: &str,
        since: i64,
    ) -> Result<i64, StoreError> {
        let Ok(token_id) = uuid::Uuid::parse_str(token_id) else {
            return Ok(0);
        };
        let n: i64 = sqlx::query_scalar(
            "select count(*) from public.bot_conduct
              where token_id = $1 and recorded_at >= $2 and ending is not null and not vs_person",
        )
        .bind(token_id)
        .bind(since)
        .fetch_one(&mut **t)
        .await?;
        Ok(n)
    }

    pub async fn conduct_object(
        t: &mut PgTx<'_>,
        blocked: &str,
        blocker: &str,
        since: i64,
    ) -> Result<Option<String>, StoreError> {
        let marked: Option<String> = sqlx::query_scalar(
            "update public.bot_conduct c set objected = true
               from (select c2.match_id, c2.seat, c2.token_id
                       from public.bot_conduct c2
                       join public.bot_tokens bt on bt.id = c2.token_id
                       join public.matches m on m.id = c2.match_id
                      where bt.profile_id = $1::uuid and c2.vs_person and c2.ending is not null
                        and c2.recorded_at >= $3
                        and $2::uuid in (m.p1_profile_id, m.p2_profile_id)
                      order by c2.recorded_at desc, c2.match_id
                      limit 1) newest
              where c.match_id = newest.match_id and c.seat = newest.seat and c.token_id = newest.token_id
              returning c.token_id::text",
        )
        .bind(blocked)
        .bind(blocker)
        .bind(since)
        .fetch_optional(&mut **t)
        .await?;
        Ok(marked)
    }

    macro_rules! standing_columns {
        () => {
            "id::text as token_id, profile_id::text, name, standing, strikes, suspended_until, \
             coalesce(standing_since, created_at) as standing_since, standing_reasons, revoked_at"
        };
    }

    fn standing_of(row: &PgRow) -> Result<BotStandingRow, StoreError> {
        let standing: String = row.try_get("standing")?;
        let strikes: i32 = row.try_get("strikes")?;
        Ok(BotStandingRow {
            token_id: row.try_get("token_id")?,
            profile_id: row.try_get("profile_id")?,
            name: row.try_get("name")?,
            standing: BotStanding::parse(&standing)
                .ok_or_else(|| StoreError::from(format!("bot: no standing {standing:?}")))?,
            strikes: u32::try_from(strikes).unwrap_or(0),
            suspended_until: row.try_get("suspended_until")?,
            standing_since: row.try_get("standing_since")?,
            reasons: reasons_of(row.try_get("standing_reasons")?),
            revoked_at: row.try_get("revoked_at")?,
        })
    }

    pub async fn standing_get(
        t: &mut PgTx<'_>,
        token_id: &str,
    ) -> Result<Option<BotStandingRow>, StoreError> {
        let Ok(token_id) = uuid::Uuid::parse_str(token_id) else {
            return Ok(None);
        };
        let row = sqlx::query(concat!(
            "select ",
            standing_columns!(),
            " from public.bot_tokens where id = $1 for update"
        ))
        .bind(token_id)
        .fetch_optional(&mut **t)
        .await?;
        row.as_ref().map(standing_of).transpose()
    }

    pub async fn standing_set(
        t: &mut PgTx<'_>,
        token_id: &str,
        update: &BotStandingUpdate,
    ) -> Result<(), StoreError> {
        let reasons = serde_json::to_value(&update.reasons)?;
        sqlx::query(
            "update public.bot_tokens
                set standing = $2, strikes = $3, suspended_until = $4, standing_since = $5, standing_reasons = $6
              where id = $1::uuid",
        )
        .bind(token_id)
        .bind(update.standing.as_str())
        .bind(i32::try_from(update.strikes).unwrap_or(i32::MAX))
        .bind(update.suspended_until)
        .bind(update.standing_since)
        .bind(reasons)
        .execute(&mut **t)
        .await?;
        Ok(())
    }

    pub async fn standing_disabled(t: &mut PgTx<'_>, limit: i64) -> Result<Vec<BotStandingRow>, StoreError> {
        let rows = sqlx::query(concat!(
            "select ",
            standing_columns!(),
            " from public.bot_tokens
              where standing = 'disabled'
              order by coalesce(standing_since, created_at) desc, id
              limit $1"
        ))
        .bind(limit)
        .fetch_all(&mut **t)
        .await?;
        rows.iter().map(standing_of).collect()
    }

    pub async fn hour_counts_add(t: &mut PgTx<'_>, row: &BotHourCountsRow) -> Result<(), StoreError> {
        sqlx::query(
            "insert into public.bot_hour_counts (token_id, hour_start, refusals, queue_churn)
             values ($1::uuid, $2, $3, $4)
             on conflict (token_id, hour_start) do update
               set refusals = bot_hour_counts.refusals + excluded.refusals,
                   queue_churn = bot_hour_counts.queue_churn + excluded.queue_churn",
        )
        .bind(&row.token_id)
        .bind(row.hour_start)
        .bind(row.refusals)
        .bind(row.queue_churn)
        .execute(&mut **t)
        .await?;
        Ok(())
    }

    pub async fn hour_counts_get(
        t: &mut PgTx<'_>,
        token_id: &str,
        hour_start: i64,
    ) -> Result<BotHourCountsRow, StoreError> {
        let mut counts = BotHourCountsRow {
            token_id: token_id.to_string(),
            hour_start,
            ..BotHourCountsRow::default()
        };
        let Ok(id) = uuid::Uuid::parse_str(token_id) else {
            return Ok(counts);
        };
        let row = sqlx::query(
            "select refusals, queue_churn from public.bot_hour_counts where token_id = $1 and hour_start = $2",
        )
        .bind(id)
        .bind(hour_start)
        .fetch_optional(&mut **t)
        .await?;
        if let Some(row) = row {
            counts.refusals = row.try_get("refusals")?;
            counts.queue_churn = row.try_get("queue_churn")?;
        }
        Ok(counts)
    }

    pub async fn hour_counts_clear(
        t: &mut PgTx<'_>,
        token_id: &str,
        hour_start: i64,
    ) -> Result<(), StoreError> {
        let Ok(id) = uuid::Uuid::parse_str(token_id) else {
            return Ok(());
        };
        sqlx::query("delete from public.bot_hour_counts where token_id = $1 and hour_start = $2")
            .bind(id)
            .bind(hour_start)
            .execute(&mut **t)
            .await?;
        Ok(())
    }

    pub async fn records_purge(
        t: &mut PgTx<'_>,
        conduct_before: i64,
        hours_before: i64,
    ) -> Result<BotRecordsPurged, StoreError> {
        // Neither table holds a foreign key to its token (0118, 0119), so a deleted account's go here.
        let conduct = sqlx::query(
            "delete from public.bot_conduct c
              where c.recorded_at < $1
                 or not exists (select 1 from public.bot_tokens bt where bt.id = c.token_id)",
        )
        .bind(conduct_before)
        .execute(&mut **t)
        .await?
        .rows_affected();
        let hours = sqlx::query(
            "delete from public.bot_hour_counts h
              where h.hour_start < $1
                 or not exists (select 1 from public.bot_tokens bt where bt.id = h.token_id)",
        )
        .bind(hours_before)
        .execute(&mut **t)
        .await?
        .rows_affected();
        Ok(BotRecordsPurged { conduct, hours })
    }
}

mod fake {
    use jackioh_shared::bot_conduct::BotStanding;

    use super::{
        BotConductRow, BotHourCountsRow, BotRecordsPurged, BotStandingRow, BotStandingUpdate, BotToken,
        FakeBotStanding,
    };
    use crate::db::fake::FakeTx;
    use crate::db::store::StoreError;

    fn call<'t>(f: &'t mut FakeTx<'_>, method: &str) -> Result<&'t mut Vec<BotToken>, StoreError> {
        crate::db::fake::call(f, method)?;
        Ok(&mut f.tables().bot_tokens)
    }

    pub fn insert(f: &mut FakeTx<'_>, token: &BotToken) -> Result<(), StoreError> {
        let rows = call(f, "botTokens.insert")?;
        if rows
            .iter()
            .any(|row| row.id == token.id || row.token_hash == token.token_hash)
        {
            return Err(StoreError::from("bot: duplicate token"));
        }
        rows.push(token.clone());
        Ok(())
    }

    pub fn by_hash(f: &mut FakeTx<'_>, token_hash: &str) -> Result<Option<BotToken>, StoreError> {
        let rows = call(f, "botTokens.byHash")?;
        Ok(rows
            .iter()
            .find(|row| crate::api::crypto::constant_time_eq(&row.token_hash, token_hash))
            .cloned())
    }

    pub fn list(f: &mut FakeTx<'_>, profile_id: &str) -> Result<Vec<BotToken>, StoreError> {
        let rows = call(f, "botTokens.list")?;
        let mut mine: Vec<BotToken> = rows
            .iter()
            .filter(|row| row.profile_id == profile_id)
            .cloned()
            .collect();
        mine.sort_by(|a, b| (b.created_at, &b.id).cmp(&(a.created_at, &a.id)));
        Ok(mine)
    }

    pub fn list_of(f: &mut FakeTx<'_>, profile_ids: &[String]) -> Result<Vec<BotToken>, StoreError> {
        let rows = call(f, "botTokens.listOf")?;
        let mut mine: Vec<BotToken> = rows
            .iter()
            .filter(|row| profile_ids.contains(&row.profile_id))
            .cloned()
            .collect();
        mine.sort_by(|a, b| (&a.profile_id, b.created_at, &b.id).cmp(&(&b.profile_id, a.created_at, &a.id)));
        Ok(mine)
    }

    pub fn revoke(f: &mut FakeTx<'_>, profile_id: &str, id: &str, at: i64) -> Result<bool, StoreError> {
        let rows = call(f, "botTokens.revoke")?;
        let Some(row) = rows
            .iter_mut()
            .find(|row| row.id == id && row.profile_id == profile_id)
        else {
            return Ok(false);
        };
        row.revoked_at.get_or_insert(at);
        Ok(true)
    }

    pub fn touch(f: &mut FakeTx<'_>, id: &str, at: i64, ip_hash: &str) -> Result<(), StoreError> {
        let rows = call(f, "botTokens.touch")?;
        if let Some(row) = rows.iter_mut().find(|row| row.id == id) {
            row.last_used_at = Some(at);
            row.last_ip_hash = Some(ip_hash.to_string());
        }
        Ok(())
    }

    pub fn stamp(f: &mut FakeTx<'_>, token_id: &str) -> Result<(), StoreError> {
        f.stamp_bot_token(token_id);
        Ok(())
    }

    pub fn ledger_rows(f: &mut FakeTx<'_>, token_id: &str) -> Result<Vec<(String, i64)>, StoreError> {
        crate::db::fake::call(f, "botTokens.ledgerRows")?;
        let mut counts: Vec<(String, i64)> = Vec::new();
        for stamp in f
            .tables()
            .bot_ledger_stamps
            .iter()
            .filter(|stamp| stamp.token_id == token_id)
        {
            match counts.iter_mut().find(|(table, _)| table == stamp.table) {
                Some((_, rows)) => *rows += stamp.rows,
                None => counts.push((stamp.table.to_string(), stamp.rows)),
            }
        }
        counts.sort();
        Ok(counts)
    }

    /// As the table's foreign key, checks and primary key: the match must exist, no count is negative,
    /// and a row held for the same key takes the sums.
    pub fn conduct_record(f: &mut FakeTx<'_>, rows: &[BotConductRow]) -> Result<(), StoreError> {
        crate::db::fake::call(f, "botConduct.record")?;
        let tables = f.tables();
        for row in rows {
            if !tables.matches.iter().any(|held| held.id == row.match_id) {
                return Err(StoreError::from(format!(
                    "bot conduct names no match {}",
                    row.match_id
                )));
            }
            if [
                row.refused,
                row.too_fast,
                row.expired,
                row.malformed,
                row.actions_sent,
                row.turns,
                row.clock_turns,
                row.idle_turns,
                row.ended_turn.unwrap_or(0),
            ]
            .iter()
            .any(|count| *count < 0)
            {
                return Err(StoreError::from("bot conduct: a negative count"));
            }
            let held = tables.bot_conduct.iter_mut().find(|held| {
                held.match_id == row.match_id && held.seat == row.seat && held.token_id == row.token_id
            });
            let Some(held) = held else {
                tables.bot_conduct.push(row.clone());
                continue;
            };
            let sum = |a: i32, b: i32| {
                a.checked_add(b)
                    .ok_or_else(|| StoreError::from("bot conduct: integer out of range"))
            };
            held.refused = sum(held.refused, row.refused)?;
            held.too_fast = sum(held.too_fast, row.too_fast)?;
            held.expired = sum(held.expired, row.expired)?;
            held.malformed = sum(held.malformed, row.malformed)?;
            held.actions_sent = sum(held.actions_sent, row.actions_sent)?;
            held.turns = sum(held.turns, row.turns)?;
            held.clock_turns = sum(held.clock_turns, row.clock_turns)?;
            held.idle_turns = sum(held.idle_turns, row.idle_turns)?;
            held.ending = row.ending.or(held.ending);
            held.ended_turn = row.ended_turn.or(held.ended_turn);
            held.vs_person |= row.vs_person;
            held.objected |= row.objected;
            held.recorded_at = held.recorded_at.max(row.recorded_at);
        }
        Ok(())
    }

    pub fn conduct_for_token(f: &mut FakeTx<'_>, token_id: &str) -> Result<Vec<BotConductRow>, StoreError> {
        crate::db::fake::call(f, "botConduct.forToken")?;
        let mut rows: Vec<BotConductRow> = f
            .tables()
            .bot_conduct
            .iter()
            .filter(|row| row.token_id == token_id)
            .cloned()
            .collect();
        newest_first(&mut rows);
        Ok(rows)
    }

    fn newest_first(rows: &mut [BotConductRow]) {
        rows.sort_by(|a, b| (b.recorded_at, &a.match_id, a.seat).cmp(&(a.recorded_at, &b.match_id, b.seat)));
    }

    pub fn conduct_window(
        f: &mut FakeTx<'_>,
        token_id: &str,
        since: i64,
        limit: i64,
    ) -> Result<Vec<BotConductRow>, StoreError> {
        crate::db::fake::call(f, "botConduct.window")?;
        let mut rows: Vec<BotConductRow> = f
            .tables()
            .bot_conduct
            .iter()
            .filter(|row| row.token_id == token_id && row.recorded_at > since && row.ending.is_some())
            .cloned()
            .collect();
        newest_first(&mut rows);
        rows.truncate(usize::try_from(limit).unwrap_or(0));
        Ok(rows)
    }

    pub fn conduct_arena_since(f: &mut FakeTx<'_>, token_id: &str, since: i64) -> Result<i64, StoreError> {
        crate::db::fake::call(f, "botConduct.arenaSince")?;
        let n = f
            .tables()
            .bot_conduct
            .iter()
            .filter(|row| {
                row.token_id == token_id && row.recorded_at >= since && row.ending.is_some() && !row.vs_person
            })
            .count();
        Ok(i64::try_from(n).unwrap_or(i64::MAX))
    }

    pub fn conduct_object(
        f: &mut FakeTx<'_>,
        blocked: &str,
        blocker: &str,
        since: i64,
    ) -> Result<Option<String>, StoreError> {
        crate::db::fake::call(f, "botConduct.object")?;
        let tables = f.tables();
        let tokens: Vec<String> = tables
            .bot_tokens
            .iter()
            .filter(|token| token.profile_id == blocked)
            .map(|token| token.id.clone())
            .collect();
        let against: Vec<String> = tables
            .matches
            .iter()
            .filter(|row| row.players.0 == blocker || row.players.1 == blocker)
            .map(|row| row.id.clone())
            .collect();
        let newest = tables
            .bot_conduct
            .iter_mut()
            .filter(|row| {
                tokens.contains(&row.token_id)
                    && against.contains(&row.match_id)
                    && row.vs_person
                    && row.ending.is_some()
                    && row.recorded_at >= since
            })
            .max_by(|a, b| (a.recorded_at, &b.match_id).cmp(&(b.recorded_at, &a.match_id)));
        Ok(newest.map(|row| {
            row.objected = true;
            row.token_id.clone()
        }))
    }

    fn standing_of(token: &BotToken, kept: Option<&FakeBotStanding>) -> Result<BotStandingRow, StoreError> {
        Ok(BotStandingRow {
            token_id: token.id.clone(),
            profile_id: token.profile_id.clone(),
            name: token.name.clone(),
            standing: BotStanding::parse(&token.standing)
                .ok_or_else(|| StoreError::from(format!("bot: no standing {:?}", token.standing)))?,
            strikes: kept.map_or(0, |kept| kept.strikes),
            suspended_until: kept.and_then(|kept| kept.suspended_until),
            standing_since: kept
                .and_then(|kept| kept.standing_since)
                .unwrap_or(token.created_at),
            reasons: kept.map(|kept| kept.reasons.clone()).unwrap_or_default(),
            revoked_at: token.revoked_at,
        })
    }

    pub fn standing_get(f: &mut FakeTx<'_>, token_id: &str) -> Result<Option<BotStandingRow>, StoreError> {
        crate::db::fake::call(f, "botStanding.get")?;
        let tables = f.tables();
        let Some(token) = tables.bot_tokens.iter().find(|token| token.id == token_id) else {
            return Ok(None);
        };
        let kept = tables.bot_standings.iter().find(|kept| kept.token_id == token_id);
        standing_of(token, kept).map(Some)
    }

    /// As the table's checks: strikes fit an integer.
    pub fn standing_set(
        f: &mut FakeTx<'_>,
        token_id: &str,
        update: &BotStandingUpdate,
    ) -> Result<(), StoreError> {
        crate::db::fake::call(f, "botStanding.set")?;
        if i32::try_from(update.strikes).is_err() {
            return Err(StoreError::from("bot standing: strikes out of range"));
        }
        let tables = f.tables();
        let Some(token) = tables.bot_tokens.iter_mut().find(|token| token.id == token_id) else {
            return Ok(());
        };
        token.standing = update.standing.as_str().to_string();
        let kept = FakeBotStanding {
            token_id: token_id.to_string(),
            strikes: update.strikes,
            suspended_until: update.suspended_until,
            standing_since: Some(update.standing_since),
            reasons: update.reasons.clone(),
        };
        match tables
            .bot_standings
            .iter_mut()
            .find(|held| held.token_id == token_id)
        {
            Some(held) => *held = kept,
            None => tables.bot_standings.push(kept),
        }
        Ok(())
    }

    pub fn standing_disabled(f: &mut FakeTx<'_>, limit: i64) -> Result<Vec<BotStandingRow>, StoreError> {
        crate::db::fake::call(f, "botStanding.disabled")?;
        let tables = f.tables();
        let mut rows = tables
            .bot_tokens
            .iter()
            .filter(|token| token.standing == BotStanding::Disabled.as_str())
            .map(|token| {
                standing_of(
                    token,
                    tables.bot_standings.iter().find(|kept| kept.token_id == token.id),
                )
            })
            .collect::<Result<Vec<_>, _>>()?;
        rows.sort_by(|a, b| (b.standing_since, &a.token_id).cmp(&(a.standing_since, &b.token_id)));
        rows.truncate(usize::try_from(limit).unwrap_or(0));
        Ok(rows)
    }

    /// As the table's checks: no count is negative.
    pub fn hour_counts_add(f: &mut FakeTx<'_>, row: &BotHourCountsRow) -> Result<(), StoreError> {
        crate::db::fake::call(f, "botHourCounts.add")?;
        if row.refusals < 0 || row.queue_churn < 0 {
            return Err(StoreError::from("bot hour counts: a negative count"));
        }
        let tables = f.tables();
        match tables
            .bot_hour_counts
            .iter_mut()
            .find(|held| held.token_id == row.token_id && held.hour_start == row.hour_start)
        {
            Some(held) => {
                held.refusals = held.refusals.saturating_add(row.refusals);
                held.queue_churn = held.queue_churn.saturating_add(row.queue_churn);
            }
            None => tables.bot_hour_counts.push(row.clone()),
        }
        Ok(())
    }

    pub fn hour_counts_get(
        f: &mut FakeTx<'_>,
        token_id: &str,
        hour_start: i64,
    ) -> Result<BotHourCountsRow, StoreError> {
        crate::db::fake::call(f, "botHourCounts.get")?;
        Ok(f.tables()
            .bot_hour_counts
            .iter()
            .find(|held| held.token_id == token_id && held.hour_start == hour_start)
            .cloned()
            .unwrap_or_else(|| BotHourCountsRow {
                token_id: token_id.to_string(),
                hour_start,
                ..BotHourCountsRow::default()
            }))
    }

    pub fn hour_counts_clear(f: &mut FakeTx<'_>, token_id: &str, hour_start: i64) -> Result<(), StoreError> {
        crate::db::fake::call(f, "botHourCounts.clear")?;
        f.tables()
            .bot_hour_counts
            .retain(|held| !(held.token_id == token_id && held.hour_start == hour_start));
        Ok(())
    }

    pub fn records_purge(
        f: &mut FakeTx<'_>,
        conduct_before: i64,
        hours_before: i64,
    ) -> Result<BotRecordsPurged, StoreError> {
        crate::db::fake::call(f, "botRecords.purge")?;
        let tables = f.tables();
        let tokens: Vec<String> = tables.bot_tokens.iter().map(|token| token.id.clone()).collect();
        let held = |token_id: &str| tokens.iter().any(|id| id == token_id);
        let before = (tables.bot_conduct.len(), tables.bot_hour_counts.len());
        tables
            .bot_conduct
            .retain(|row| row.recorded_at >= conduct_before && held(&row.token_id));
        tables
            .bot_hour_counts
            .retain(|row| row.hour_start >= hours_before && held(&row.token_id));
        Ok(BotRecordsPurged {
            conduct: (before.0 - tables.bot_conduct.len()) as u64,
            hours: (before.1 - tables.bot_hour_counts.len()) as u64,
        })
    }
}
