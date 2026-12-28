//! R9898000 (issue #9898): the accounts the studio's staff dashboard lists, in the kept summary
//! ([`super::daily::summary_route`], R9833000), and the hidden mark on a synthetic one
//! (`profiles.synthetic`, migration 0140), which only a dev account sets (`api::dev::synthetic`).

use serde::Serialize;

use crate::db::store::{StoreResult, Tx};

/// R9898000: one person's account as the dashboard lists it: no email address.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ListedAccount {
    pub profile_id: String,
    pub username: String,
    pub created_at: i64,
    pub last_seen_at: Option<i64>,
    /// Its finished games, bots' and co-op's by their own rules left aside: the rows of `public.results`.
    pub games: i64,
    pub synthetic: bool,
}

macro_rules! accounts_dispatch {
    ($self:ident, $name:ident ( $($arg:expr),* $(,)? )) => {
        match $self {
            Tx::Pg(t) => pg::$name(t, $($arg),*).await,
            Tx::Fake(f) => fake::$name(f, $($arg),*),
        }
    };
}

impl Tx<'_> {
    /// R9898000: the `limit` people who joined or were seen last, newest first.
    pub async fn accounts_newest(&mut self, limit: i64) -> StoreResult<Vec<ListedAccount>> {
        accounts_dispatch!(self, newest(limit))
    }

    /// R9898000: writes the mark and answers what it was; `None` for no such profile.
    pub async fn profiles_set_synthetic(
        &mut self,
        profile_id: &str,
        synthetic: bool,
    ) -> StoreResult<Option<bool>> {
        accounts_dispatch!(self, set_synthetic(profile_id, synthetic))
    }
}

/// `$1` is how many. The games are counted for the listed alone, each seat by its own index.
pub const ACCOUNTS_NEWEST_SQL: &str = "
with listed as (
  select p.id, p.username_base, p.username_tag, p.created_at, p.synthetic, s.last_seen,
         greatest(p.created_at, s.last_seen) as newest
    from public.profiles p
    left join public.presence s on s.profile_id = p.id
   where p.kind = 'human'
   order by newest desc, p.id
   limit $1
)
select l.id::text as id, l.username_base, l.username_tag, l.created_at, l.last_seen, l.synthetic,
       (select count(*) from public.results r where r.p1_profile_id = l.id)
         + (select count(*) from public.results r where r.p2_profile_id = l.id) as games
  from listed l
 order by l.newest desc, l.id";

/// The row is locked before it is read, so the answer is what this write replaced.
const SET_SYNTHETIC_SQL: &str = "
with held as (select id, synthetic from public.profiles where id = $1::uuid for update)
update public.profiles p set synthetic = $2 from held where p.id = held.id
returning held.synthetic as was";

mod pg {
    use sqlx::Row;
    use time::OffsetDateTime;

    use super::{ACCOUNTS_NEWEST_SQL, ListedAccount, SET_SYNTHETIC_SQL};
    use crate::db::pg::{PgTx, ms_of, run_as};
    use crate::db::store::StoreError;
    use crate::username::render_username;

    pub async fn newest(t: &mut PgTx<'_>, limit: i64) -> Result<Vec<ListedAccount>, StoreError> {
        run_as(t, None).await?;
        let rows = sqlx::query(ACCOUNTS_NEWEST_SQL)
            .bind(limit)
            .fetch_all(&mut **t)
            .await?;
        rows.iter()
            .map(|row| {
                let base: String = row.try_get("username_base")?;
                let tag: Option<i32> = row.try_get("username_tag")?;
                let created_at: OffsetDateTime = row.try_get("created_at")?;
                let last_seen: Option<OffsetDateTime> = row.try_get("last_seen")?;
                Ok(ListedAccount {
                    profile_id: row.try_get("id")?,
                    username: render_username(&base, tag.map(i64::from)),
                    created_at: ms_of(created_at),
                    last_seen_at: last_seen.map(ms_of),
                    games: row.try_get("games")?,
                    synthetic: row.try_get("synthetic")?,
                })
            })
            .collect()
    }

    pub async fn set_synthetic(
        t: &mut PgTx<'_>,
        profile_id: &str,
        synthetic: bool,
    ) -> Result<Option<bool>, StoreError> {
        run_as(t, Some(profile_id)).await?;
        let row = sqlx::query(SET_SYNTHETIC_SQL)
            .bind(profile_id)
            .bind(synthetic)
            .fetch_optional(&mut **t)
            .await?;
        Ok(match row {
            Some(row) => Some(row.try_get("was")?),
            None => None,
        })
    }
}

mod fake {
    use super::ListedAccount;
    use crate::db::fake::{FakeTx, call};
    use crate::db::store::{ProfileKind, StoreError};

    pub fn newest(f: &mut FakeTx<'_>, limit: i64) -> Result<Vec<ListedAccount>, StoreError> {
        call(f, "accounts.newest")?;
        let tables = f.tables();
        let mut listed: Vec<ListedAccount> = tables
            .profiles
            .iter()
            .filter(|profile| profile.kind == ProfileKind::Human)
            .map(|profile| ListedAccount {
                profile_id: profile.id.clone(),
                username: profile.username(),
                created_at: profile.created_at,
                last_seen_at: tables.social.presence.get(&profile.id).copied(),
                games: tables
                    .results
                    .iter()
                    .filter(|result| result.players.0 == profile.id || result.players.1 == profile.id)
                    .count() as i64,
                synthetic: tables.synthetic.contains(&profile.id),
            })
            .collect();
        listed.sort_by(|a, b| {
            let newest = |one: &ListedAccount| one.last_seen_at.unwrap_or(i64::MIN).max(one.created_at);
            newest(b)
                .cmp(&newest(a))
                .then_with(|| a.profile_id.cmp(&b.profile_id))
        });
        listed.truncate(usize::try_from(limit).unwrap_or(0));
        Ok(listed)
    }

    pub fn set_synthetic(
        f: &mut FakeTx<'_>,
        profile_id: &str,
        synthetic: bool,
    ) -> Result<Option<bool>, StoreError> {
        call(f, "profiles.setSynthetic")?;
        let tables = f.tables();
        if !tables.profiles.iter().any(|profile| profile.id == profile_id) {
            return Ok(None);
        }
        Ok(Some(if synthetic {
            !tables.synthetic.insert(profile_id.to_string())
        } else {
            tables.synthetic.shift_remove(profile_id)
        }))
    }
}
