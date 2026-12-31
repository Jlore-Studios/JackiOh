//! `public.device_accounts` (migration 0148) over Postgres (`pg`) or the fake (`FakeTables::device_accounts`), as
//! `bot_api::store` is shaped: each method is a `Tx` method `device_accounts_<verb>`. Times are epoch ms.
//! `guest_places_<verb>` are `public.guest_places`' (migration 0149, R10639000), every visitor's.

use indexmap::IndexMap;

use crate::db::store::{Profile, StoreError, StoreResult, Tx};

/// One row. `key_hash` never leaves the server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceAccount {
    pub profile_id: String,
    pub key_hash: String,
    pub created_at: i64,
    pub last_used_at: i64,
}

/// R10639000: the network a visitor's place in a game is counted against, by its address hash.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuestPlace {
    pub profile_id: String,
    pub network: String,
    pub taken_at: i64,
}

macro_rules! device_dispatch {
    ($self:ident, $name:ident ( $($arg:expr),* $(,)? )) => {
        match $self {
            Tx::Pg(t) => pg::$name(t, $($arg),*).await,
            Tx::Fake(f) => fake::$name(f, $($arg),*),
        }
    };
}

impl Tx<'_> {
    /// R10417000: the row and its profile, of kind `device`, pending and named `Guest#n` by the store.
    pub async fn device_accounts_create(&mut self, account: &DeviceAccount) -> StoreResult<Profile> {
        device_dispatch!(self, create(account))?;
        self.profiles_get_by_id(&account.profile_id)
            .await?
            .ok_or_else(|| StoreError::from("a device account was made without its profile".to_string()))
    }

    pub async fn device_accounts_by_hash(&mut self, key_hash: &str) -> StoreResult<Option<DeviceAccount>> {
        device_dispatch!(self, by_hash(key_hash))
    }

    /// Whether the account was still there to touch.
    pub async fn device_accounts_touch(&mut self, profile_id: &str, at: i64) -> StoreResult<bool> {
        device_dispatch!(self, touch(profile_id, at))
    }

    /// R10639000: those of `profile_ids` that are visitors, as [`super::is_visitor`] has it, by id, each with the
    /// network kept for their place.
    pub async fn guest_places_visitors(
        &mut self,
        profile_ids: &[String],
    ) -> StoreResult<IndexMap<String, Option<String>>> {
        if profile_ids.is_empty() {
            return Ok(IndexMap::new());
        }
        device_dispatch!(self, visitors(profile_ids))
    }

    /// R10639000: keeps `network` for the visitor's place, in place of an earlier one.
    pub async fn guest_places_keep(&mut self, profile_id: &str, network: &str, at: i64) -> StoreResult<()> {
        device_dispatch!(self, keep_place(profile_id, network, at))
    }

    /// R10639000: deletes the network of each place kept before `before` whose visitor is not among `seated`.
    pub async fn guest_places_drop(&mut self, seated: &[String], before: i64) -> StoreResult<()> {
        device_dispatch!(self, drop_places(seated, before))
    }

    /// R10417004: the accounts last used before `before`, the longest unused first.
    pub async fn device_accounts_unused(&mut self, before: i64) -> StoreResult<Vec<String>> {
        device_dispatch!(self, unused(before))
    }

    /// R10417004: deletes the account and all that hangs off its profile, unless it was used since `before`.
    pub async fn device_accounts_delete_unused(
        &mut self,
        profile_id: &str,
        before: i64,
    ) -> StoreResult<bool> {
        if !device_dispatch!(self, lock_unused(profile_id, before))? {
            return Ok(false);
        }
        self.profiles_remove(profile_id).await
    }
}

mod pg {
    use indexmap::IndexMap;
    use sqlx::Row;
    use sqlx::postgres::PgRow;

    use super::DeviceAccount;
    use crate::db::pg::PgTx;
    use crate::db::store::StoreError;

    fn ids(rows: &[PgRow]) -> Result<Vec<String>, StoreError> {
        rows.iter().map(|row| Ok(row.try_get("profile_id")?)).collect()
    }

    fn uuids(profile_ids: &[String]) -> Vec<uuid::Uuid> {
        profile_ids
            .iter()
            .filter_map(|id| uuid::Uuid::parse_str(id).ok())
            .collect()
    }

    pub async fn create(t: &mut PgTx<'_>, account: &DeviceAccount) -> Result<(), StoreError> {
        // The name prompt is answered: a device account never picks one.
        sqlx::query(
            "insert into public.profiles (id, kind, status, username_prompted, created_at)
             values ($1::uuid, 'device', 'pending', true, to_timestamp($2::double precision / 1000))",
        )
        .bind(&account.profile_id)
        .bind(account.created_at)
        .execute(&mut **t)
        .await?;
        sqlx::query(
            "insert into public.device_accounts (profile_id, key_hash, created_at, last_used_at)
             values ($1::uuid, $2, $3, $4)",
        )
        .bind(&account.profile_id)
        .bind(&account.key_hash)
        .bind(account.created_at)
        .bind(account.last_used_at)
        .execute(&mut **t)
        .await?;
        Ok(())
    }

    pub async fn by_hash(t: &mut PgTx<'_>, key_hash: &str) -> Result<Option<DeviceAccount>, StoreError> {
        let row = sqlx::query(
            "select profile_id::text as profile_id, key_hash, created_at, last_used_at
               from public.device_accounts where key_hash = $1",
        )
        .bind(key_hash)
        .fetch_optional(&mut **t)
        .await?;
        row.map(|row| {
            Ok(DeviceAccount {
                profile_id: row.try_get("profile_id")?,
                key_hash: row.try_get("key_hash")?,
                created_at: row.try_get("created_at")?,
                last_used_at: row.try_get("last_used_at")?,
            })
        })
        .transpose()
    }

    pub async fn touch(t: &mut PgTx<'_>, profile_id: &str, at: i64) -> Result<bool, StoreError> {
        let done =
            sqlx::query("update public.device_accounts set last_used_at = $2 where profile_id = $1::uuid")
                .bind(profile_id)
                .bind(at)
                .execute(&mut **t)
                .await?;
        Ok(done.rows_affected() == 1)
    }

    pub async fn visitors(
        t: &mut PgTx<'_>,
        profile_ids: &[String],
    ) -> Result<IndexMap<String, Option<String>>, StoreError> {
        let rows = sqlx::query(
            "select p.id::text as profile_id, g.network
               from public.profiles p left join public.guest_places g on g.profile_id = p.id
              where p.id = any($1) and (p.kind = 'device' or p.status = 'pending') order by 1",
        )
        .bind(uuids(profile_ids))
        .fetch_all(&mut **t)
        .await?;
        rows.iter()
            .map(|row| Ok((row.try_get("profile_id")?, row.try_get("network")?)))
            .collect()
    }

    pub async fn keep_place(
        t: &mut PgTx<'_>,
        profile_id: &str,
        network: &str,
        at: i64,
    ) -> Result<(), StoreError> {
        sqlx::query(
            "insert into public.guest_places (profile_id, network, taken_at) values ($1::uuid, $2, $3)
             on conflict (profile_id) do update set network = excluded.network, taken_at = excluded.taken_at",
        )
        .bind(profile_id)
        .bind(network)
        .bind(at)
        .execute(&mut **t)
        .await?;
        Ok(())
    }

    pub async fn drop_places(t: &mut PgTx<'_>, seated: &[String], before: i64) -> Result<(), StoreError> {
        sqlx::query("delete from public.guest_places where taken_at < $2 and not profile_id = any($1)")
            .bind(uuids(seated))
            .bind(before)
            .execute(&mut **t)
            .await?;
        Ok(())
    }

    pub async fn unused(t: &mut PgTx<'_>, before: i64) -> Result<Vec<String>, StoreError> {
        let rows = sqlx::query(
            "select profile_id::text as profile_id from public.device_accounts
              where last_used_at < $1 order by last_used_at, profile_id",
        )
        .bind(before)
        .fetch_all(&mut **t)
        .await?;
        ids(&rows)
    }

    /// The lock makes a request's touch and the delete take turns: a touch first saves the account, and one
    /// after finds no row.
    pub async fn lock_unused(t: &mut PgTx<'_>, profile_id: &str, before: i64) -> Result<bool, StoreError> {
        let row = sqlx::query(
            "select 1 from public.device_accounts
              where profile_id = $1::uuid and last_used_at < $2 for update",
        )
        .bind(profile_id)
        .bind(before)
        .fetch_optional(&mut **t)
        .await?;
        Ok(row.is_some())
    }
}

mod fake {
    use indexmap::IndexMap;

    use super::{DeviceAccount, GuestPlace};
    use crate::config::RATING_START;
    use crate::db::fake::{FakeTx, call, new_profile};
    use crate::db::store::{ProfileKind, StoreError};
    use crate::device_accounts::is_visitor;

    pub fn create(f: &mut FakeTx<'_>, account: &DeviceAccount) -> Result<(), StoreError> {
        call(f, "deviceAccounts.create")?;
        if f.tables()
            .device_accounts
            .iter()
            .any(|row| row.key_hash == account.key_hash)
        {
            return Err(StoreError::from("device_accounts.key_hash is unique".to_string()));
        }
        let mut profile = new_profile(
            f,
            &account.profile_id,
            ProfileKind::Device,
            RATING_START,
            account.created_at,
        );
        profile.username_prompted = true;
        f.tables().profiles.push(profile);
        f.tables().device_accounts.push(account.clone());
        Ok(())
    }

    pub fn by_hash(f: &mut FakeTx<'_>, key_hash: &str) -> Result<Option<DeviceAccount>, StoreError> {
        call(f, "deviceAccounts.byHash")?;
        Ok(f.tables()
            .device_accounts
            .iter()
            .find(|row| row.key_hash == key_hash)
            .cloned())
    }

    pub fn touch(f: &mut FakeTx<'_>, profile_id: &str, at: i64) -> Result<bool, StoreError> {
        call(f, "deviceAccounts.touch")?;
        let held = f
            .tables()
            .device_accounts
            .iter_mut()
            .find(|row| row.profile_id == profile_id);
        Ok(held.map(|row| row.last_used_at = at).is_some())
    }

    pub fn visitors(
        f: &mut FakeTx<'_>,
        profile_ids: &[String],
    ) -> Result<IndexMap<String, Option<String>>, StoreError> {
        call(f, "guestPlaces.visitors")?;
        let tables = f.tables();
        let kept = |id: &str| {
            let place = tables.guest_places.iter().find(|row| row.profile_id == id);
            place.map(|row| row.network.clone())
        };
        let mut found: IndexMap<String, Option<String>> = tables
            .profiles
            .iter()
            .filter(|profile| profile_ids.contains(&profile.id) && is_visitor(profile))
            .map(|profile| (profile.id.clone(), kept(&profile.id)))
            .collect();
        found.sort_keys();
        Ok(found)
    }

    pub fn keep_place(
        f: &mut FakeTx<'_>,
        profile_id: &str,
        network: &str,
        at: i64,
    ) -> Result<(), StoreError> {
        call(f, "guestPlaces.keep")?;
        let places = &mut f.tables().guest_places;
        places.retain(|row| row.profile_id != profile_id);
        places.push(GuestPlace {
            profile_id: profile_id.to_string(),
            network: network.to_string(),
            taken_at: at,
        });
        Ok(())
    }

    pub fn drop_places(f: &mut FakeTx<'_>, seated: &[String], before: i64) -> Result<(), StoreError> {
        call(f, "guestPlaces.drop")?;
        let places = &mut f.tables().guest_places;
        places.retain(|row| row.taken_at >= before || seated.contains(&row.profile_id));
        Ok(())
    }

    pub fn unused(f: &mut FakeTx<'_>, before: i64) -> Result<Vec<String>, StoreError> {
        call(f, "deviceAccounts.unused")?;
        let mut rows: Vec<&DeviceAccount> = f
            .tables()
            .device_accounts
            .iter()
            .filter(|row| row.last_used_at < before)
            .collect();
        rows.sort_by(|a, b| (a.last_used_at, &a.profile_id).cmp(&(b.last_used_at, &b.profile_id)));
        Ok(rows.into_iter().map(|row| row.profile_id.clone()).collect())
    }

    pub fn lock_unused(f: &mut FakeTx<'_>, profile_id: &str, before: i64) -> Result<bool, StoreError> {
        call(f, "deviceAccounts.lockUnused")?;
        Ok(f.tables()
            .device_accounts
            .iter()
            .any(|row| row.profile_id == profile_id && row.last_used_at < before))
    }
}
