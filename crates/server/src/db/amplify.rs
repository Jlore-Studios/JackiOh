//! Amplify only (#9323): an account's row in `app.auth_users`, which pairs Amplify's id for it with the uuid
//! every other table uses. Nothing on Supabase calls this, whose `auth.users` is the auth server's own.

use sqlx::{PgPool, Row as _};

use crate::db::store::StoreError;

/// What Amplify answered for a live session. Only that answer makes one: a request with no session, or an
/// ended one, has no account to name here, so it makes no row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeenAccount {
    /// Amplify's id: an imported player's is the uuid they had, a new player's is no uuid.
    pub auth_id: String,
    pub email: Option<String>,
    pub email_verified: bool,
}

const FOREIGN_KEY_VIOLATION: &str = "23503";

const READ_SQL: &str = "select id::text as id, email, email_confirmed_at is not null as verified
  from app.auth_users where auth_id = $1";

/// One statement, so two first requests at once make one row: the second waits on `auth_id`'s unique key,
/// then updates the first's row and answers its id. An address keeps the time it was first seen verified.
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

/// The uuid `auth_id` already is, written as Postgres writes one; `None` for a new player's.
fn imported_id(auth_id: &str) -> Option<&str> {
    uuid::Uuid::parse_str(auth_id)
        .is_ok_and(|id| id.hyphenated().to_string() == auth_id)
        .then_some(auth_id)
}

/// Our uuid for the account, made the first time it is seen, with its address and whether that is verified
/// brought up to date. Call it on every session check: a player who verifies or changes an address later
/// would otherwise look unverified or keep the old one. It writes only when something changed.
///
/// `None` when Amplify holds no such account: deleted since the session was read.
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
