//! `public.bot_tokens` (migration 0117) and `public.bot_conduct` (0118) over Postgres (`pg`) or the fake
//! (`FakeTables::bot_tokens`, `FakeTables::bot_conduct`), as `admin::store` is shaped: each method is a
//! `Tx` method `bot_tokens_<verb>` or `bot_conduct_<verb>`. Times are epoch ms.

use jackioh_engine::wire::PlayerId;
use jackioh_shared::bot_api::BotScope;
use serde::Serialize;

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

    pub fn has_scope(&self, scope: BotScope) -> bool {
        self.scopes.contains(&scope)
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
#[derive(Clone, Debug, PartialEq, Eq)]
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
}

mod pg {
    use sqlx::Row;
    use sqlx::postgres::PgRow;

    use super::{BotConductRow, BotToken, scopes_of};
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
                                                 recorded_at)
                 values ($1::uuid, $2, $3::uuid, $4, $5, $6, $7, $8)
                 on conflict (match_id, seat, token_id) do update
                   set refused = bot_conduct.refused + excluded.refused,
                       too_fast = bot_conduct.too_fast + excluded.too_fast,
                       expired = bot_conduct.expired + excluded.expired,
                       malformed = bot_conduct.malformed + excluded.malformed,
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
            .execute(&mut **t)
            .await?;
        }
        Ok(())
    }

    pub async fn conduct_for_token(
        t: &mut PgTx<'_>,
        token_id: &str,
    ) -> Result<Vec<BotConductRow>, StoreError> {
        let Ok(token_id) = uuid::Uuid::parse_str(token_id) else {
            return Ok(Vec::new());
        };
        let rows = sqlx::query(
            "select match_id::text, seat, token_id::text, refused, too_fast, expired, malformed, recorded_at
               from public.bot_conduct
              where token_id = $1
              order by recorded_at desc, match_id, seat",
        )
        .bind(token_id)
        .fetch_all(&mut **t)
        .await?;
        rows.iter()
            .map(|row| {
                let seat: String = row.try_get("seat")?;
                Ok(BotConductRow {
                    match_id: row.try_get("match_id")?,
                    seat: seat.parse().map_err(StoreError::from)?,
                    token_id: row.try_get("token_id")?,
                    refused: row.try_get("refused")?,
                    too_fast: row.try_get("too_fast")?,
                    expired: row.try_get("expired")?,
                    malformed: row.try_get("malformed")?,
                    recorded_at: row.try_get("recorded_at")?,
                })
            })
            .collect()
    }
}

mod fake {
    use super::{BotConductRow, BotToken};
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
            if [row.refused, row.too_fast, row.expired, row.malformed]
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
        rows.sort_by(|a, b| (b.recorded_at, &a.match_id, a.seat).cmp(&(a.recorded_at, &b.match_id, b.seat)));
        Ok(rows)
    }
}
