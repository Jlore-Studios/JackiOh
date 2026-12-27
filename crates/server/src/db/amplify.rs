//! Amplify only (#9323): an account's row in `app.auth_users`.

use std::sync::Mutex;

use indexmap::IndexMap;
use sqlx::{PgPool, Row as _};

use crate::db::store::StoreError;

/// What Amplify answered for a live session, so a request with none, or an ended one, makes no row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeenAccount {
    pub auth_id: String,
    pub email: Option<String>,
    pub email_verified: bool,
}

const FOREIGN_KEY_VIOLATION: &str = "23503";

const READ_SQL: &str = "select id::text as id, email, email_confirmed_at is not null as verified
  from app.auth_users where auth_id = $1";

/// Of two first requests at once, the second waits on `auth_id`'s unique key and answers the first's id.
const WRITE_SQL: &str = "insert into app.auth_users as u (id, auth_id, email, email_confirmed_at)
  values (coalesce($2::uuid, gen_random_uuid()), $1, $3, case when $4 then now() end)
  on conflict (auth_id) do update
    set email = excluded.email,
        email_confirmed_at = case
          when u.email is not distinct from excluded.email and excluded.email_confirmed_at is not null
            then coalesce(u.email_confirmed_at, excluded.email_confirmed_at)
          else excluded.email_confirmed_at
        end
  returning u.id::text as id";

/// `auth_id` where it is a uuid as Postgres writes one.
fn imported_id(auth_id: &str) -> Option<&str> {
    uuid::Uuid::parse_str(auth_id)
        .is_ok_and(|id| id.hyphenated().to_string() == auth_id)
        .then_some(auth_id)
}

/// Our uuid for the account, made the first time it is seen. Call it on every session check, which brings the
/// address and its verification up to date. `None` when Amplify holds the account no longer.
pub async fn account_seen(pool: &PgPool, account: &SeenAccount) -> Result<Option<String>, StoreError> {
    let held = sqlx::query(READ_SQL)
        .bind(&account.auth_id)
        .fetch_optional(pool)
        .await?;
    if let Some(row) = held
        && row.try_get::<Option<String>, _>("email")? == account.email
        && row.try_get::<bool, _>("verified")? == account.email_verified
    {
        return Ok(Some(row.try_get("id")?));
    }
    let written = sqlx::query_scalar(WRITE_SQL)
        .bind(&account.auth_id)
        .bind(imported_id(&account.auth_id))
        .bind(&account.email)
        .bind(account.email_verified)
        .fetch_one(pool)
        .await;
    match written {
        Ok(id) => Ok(Some(id)),
        Err(sqlx::Error::Database(error)) if error.code().as_deref() == Some(FOREIGN_KEY_VIOLATION) => {
            Ok(None)
        }
        Err(error) => Err(StoreError::Db(error)),
    }
}

/// Where the sign-in check finds our uuid for an account (`auth::amplify`): the table, or a test's stand-in
/// for it, which `Db::Fake` has no place for.
pub enum Accounts {
    Pg(PgPool),
    /// Our uuid by Amplify's id.
    Held(Mutex<IndexMap<String, String>>),
}

impl Accounts {
    /// `account_seen`.
    pub async fn seen(&self, account: &SeenAccount) -> Result<Option<String>, StoreError> {
        match self {
            Accounts::Pg(pool) => account_seen(pool, account).await,
            Accounts::Held(held) => Ok(lock(held).get(&account.auth_id).cloned()),
        }
    }

    /// Amplify's id for the account that is `user_id` to us.
    pub async fn auth_id_of(&self, user_id: &str) -> Result<Option<String>, StoreError> {
        match self {
            Accounts::Pg(pool) => {
                sqlx::query_scalar("select auth_id from app.auth_users where id::text = $1")
                    .bind(user_id)
                    .fetch_optional(pool)
                    .await
                    .map_err(StoreError::Db)
            }
            Accounts::Held(held) => Ok(lock(held)
                .iter()
                .find(|(_, ours)| *ours == user_id)
                .map(|(auth_id, _)| auth_id.clone())),
        }
    }

    /// The table's own row goes by its key, once Amplify deletes the account.
    pub fn forget(&self, user_id: &str) {
        if let Accounts::Held(held) = self {
            lock(held).retain(|_, ours| ours != user_id);
        }
    }
}

fn lock(held: &Mutex<IndexMap<String, String>>) -> std::sync::MutexGuard<'_, IndexMap<String, String>> {
    held.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(test)]
mod tests {
    use super::imported_id;

    #[test]
    fn only_an_id_written_as_a_uuid_is_an_imported_one() {
        let imported = "5b0e0f0e-77aa-4c0b-9a55-0d2f7a1c9323";
        assert_eq!(imported_id(imported), Some(imported));
        // 32 hex digits parse as a uuid, so a new player's id could look like one by chance.
        for new in [
            "q7Xk2mPz9LrT4vWb8NcD3fGh6JyS1aEu",
            "5b0e0f0e77aa4c0b9a550d2f7a1c9323",
            "",
        ] {
            assert_eq!(imported_id(new), None, "{new}");
        }
    }
}
