//! `public.kept_bans` (R10222009, migration 0150): the bans of players who deleted their account.

use crate::config::MS_PER_SECOND;
use crate::db::amplify::{Accounts, lock};
use crate::db::store::StoreError;

/// A row in memory.
#[derive(Clone, Debug)]
pub struct HeldBan {
    ban: String,
    until: i64,
}

/// The first mark names the ban, unless one of them is on file already.
const KEEP_SQL: &str = "insert into public.kept_bans (mark, ban, until, profile_id)
  select mark, coalesce((select ban from public.kept_bans where mark = any($1::text[]) limit 1), ($1::text[])[1]),
         to_timestamp($2::double precision), $3::uuid
    from unnest($1::text[]) as mark
  on conflict (mark) do update set until = excluded.until";

/// Only a pending player: one a person unbanned is not banned again.
const RECALL_SQL: &str = "update public.profiles set status = 'banned'
   where id = $1::uuid and status = 'pending'
     and exists (select 1 from public.kept_bans
                  where mark = any($2::text[]) and until > to_timestamp($3::double precision))";

/// Every mark of a player whose ban was found goes with it, so that the next deletion adds to one ban.
const JOIN_SQL: &str = "insert into public.kept_bans (mark, ban, until)
  select mark, known.ban, known.until
    from unnest($1::text[]) as mark,
         (select ban, until from public.kept_bans where mark = any($1::text[]) order by until desc limit 1) as known
  on conflict (mark) do nothing";

/// Whose ban it is now, by which migration 0152's trigger forgets it once a person unbans them.
const OWN_SQL: &str = "update public.kept_bans set profile_id = $2::uuid
   where ban in (select ban from public.kept_bans where mark = any($1::text[]))";

const PURGE_SQL: &str = "delete from public.kept_bans where until <= to_timestamp($1::double precision)";

fn seconds(ms: i64) -> f64 {
    ms as f64 / MS_PER_SECOND as f64
}

impl Accounts {
    /// Keeps the ban of the banned player `user_id` under these marks.
    pub async fn keep_ban(&self, user_id: &str, marks: &[String], until: i64) -> Result<(), StoreError> {
        match self {
            Accounts::Pg(pool) => {
                let mut tx = pool.begin().await?;
                sqlx::query(KEEP_SQL)
                    .bind(marks)
                    .bind(seconds(until))
                    .bind(user_id)
                    .execute(&mut *tx)
                    .await?;
                sqlx::query(OWN_SQL)
                    .bind(marks)
                    .bind(user_id)
                    .execute(&mut *tx)
                    .await?;
                tx.commit().await?;
            }
            Accounts::Held(held) => {
                let bans = &mut lock(held).bans;
                let known = marks
                    .iter()
                    .find_map(|mark| bans.get(mark))
                    .map(|held| held.ban.clone());
                let ban = known.or_else(|| marks.first().cloned()).unwrap_or_default();
                for mark in marks {
                    let row = HeldBan {
                        ban: ban.clone(),
                        until,
                    };
                    bans.entry(mark.clone()).or_insert(row).until = until;
                }
            }
        }
        Ok(())
    }

    /// Bans the pending player `user_id` if one of these marks is a kept ban's. Whether it did. In memory it
    /// answers for the mark alone, since the profile is not there.
    pub async fn recall_ban(&self, user_id: &str, marks: &[String], now: i64) -> Result<bool, StoreError> {
        match self {
            Accounts::Pg(pool) => {
                let mut tx = pool.begin().await?;
                let done = sqlx::query(RECALL_SQL)
                    .bind(user_id)
                    .bind(marks)
                    .bind(seconds(now))
                    .execute(&mut *tx)
                    .await?;
                let recalled = done.rows_affected() == 1;
                if recalled {
                    sqlx::query(JOIN_SQL).bind(marks).execute(&mut *tx).await?;
                    sqlx::query(OWN_SQL)
                        .bind(marks)
                        .bind(user_id)
                        .execute(&mut *tx)
                        .await?;
                }
                tx.commit().await?;
                Ok(recalled)
            }
            Accounts::Held(held) => {
                let bans = &lock(held).bans;
                Ok(marks
                    .iter()
                    .any(|mark| bans.get(mark).is_some_and(|held| held.until > now)))
            }
        }
    }

    /// Deletes every kept ban whose time is up, and answers how many rows that was.
    pub async fn purge_bans(&self, now: i64) -> Result<u64, StoreError> {
        match self {
            Accounts::Pg(pool) => {
                let done = sqlx::query(PURGE_SQL).bind(seconds(now)).execute(pool).await?;
                Ok(done.rows_affected())
            }
            Accounts::Held(held) => {
                let bans = &mut lock(held).bans;
                let before = bans.len();
                bans.retain(|_, held| held.until > now);
                Ok((before - bans.len()) as u64)
            }
        }
    }
}
