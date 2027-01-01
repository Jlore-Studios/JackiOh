//! Amplify only: an account's row in `app.auth_users` (#9323), and its authenticator app (R9324002).

use std::sync::Mutex;

use indexmap::IndexMap;
use sqlx::{PgPool, Row as _};
use subtle::ConstantTimeEq as _;

use crate::auth::second_factor::FactorState;
use crate::config::{MS_PER_SECOND, SECOND_FACTOR_PROOF_SECONDS};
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

/// A session token's SHA-256, so that no token is kept.
pub type SessionHash = [u8; 32];

const FACTOR_STATE_SQL: &str = "select exists (
    select 1 from app.session_proofs p
     where p.session_hash = $2 and p.user_id = f.user_id and p.proved_at > to_timestamp($3::double precision)
  ) from app.second_factors f where f.user_id = $1::uuid and f.confirmed_at is not null";

const START_FACTOR_SQL: &str = "insert into app.second_factors as f (user_id, secret) values ($1::uuid, $2)
  on conflict (user_id) do update set secret = excluded.secret, last_step = 0 where f.confirmed_at is null";

/// Of two uses of one code at once, the second finds `last_step` moved and proves nothing.
const USE_CODE_SQL: &str = "update app.second_factors
     set last_step = $3, confirmed_at = coalesce(confirmed_at, to_timestamp($4::double precision))
   where user_id = $1::uuid and secret = $2 and last_step < $3";

const PROVE_SQL: &str = "insert into app.session_proofs (session_hash, user_id, proved_at)
  values ($2, $1::uuid, to_timestamp($3::double precision))
  on conflict (session_hash) do update set user_id = excluded.user_id, proved_at = excluded.proved_at";

const DROP_OLD_PROOFS_SQL: &str = "delete from app.session_proofs
  where user_id = $1::uuid and proved_at <= to_timestamp($2::double precision)";

fn seconds(ms: i64) -> f64 {
    ms as f64 / MS_PER_SECOND as f64
}

/// When a proof still good at `now` was made at the earliest (epoch ms).
fn oldest_proof(now: i64) -> i64 {
    now - SECOND_FACTOR_PROOF_SECONDS * MS_PER_SECOND
}

/// Where the sign-in check finds our uuid for an account (`auth::amplify`) and its authenticator app: the
/// tables, or a test's stand-in for them, which `Db::Fake` has no place for.
pub enum Accounts {
    Pg(PgPool),
    Held(Box<Mutex<Held>>),
}

/// The tables' rows, in memory.
#[derive(Default)]
pub struct Held {
    /// Our uuid by Amplify's id.
    ids: IndexMap<String, String>,
    factors: IndexMap<String, HeldFactor>,
    /// Whose session, and when it proved a code.
    proofs: IndexMap<SessionHash, (String, i64)>,
    /// By Jlore ID (`db::jlore`).
    pub(super) links: IndexMap<String, super::jlore::HeldLink>,
    /// By mark (`db::kept_bans`).
    pub(super) bans: IndexMap<String, super::kept_bans::HeldBan>,
}

impl Held {
    pub(super) fn id_of(&self, auth_id: &str) -> Option<&String> {
        self.ids.get(auth_id)
    }
}

struct HeldFactor {
    secret: Vec<u8>,
    on: bool,
    last_step: i64,
}

impl Accounts {
    pub fn held(ids: IndexMap<String, String>) -> Accounts {
        Accounts::Held(Box::new(Mutex::new(Held {
            ids,
            ..Held::default()
        })))
    }

    /// `account_seen`.
    pub async fn seen(&self, account: &SeenAccount) -> Result<Option<String>, StoreError> {
        match self {
            Accounts::Pg(pool) => account_seen(pool, account).await,
            Accounts::Held(held) => Ok(lock(held).ids.get(&account.auth_id).cloned()),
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
                .ids
                .iter()
                .find(|(_, ours)| *ours == user_id)
                .map(|(auth_id, _)| auth_id.clone())),
        }
    }

    /// The table's own row goes by its key, once Amplify deletes the account.
    pub fn forget(&self, user_id: &str) {
        if let Accounts::Held(held) = self {
            let mut held = lock(held);
            held.ids.retain(|_, ours| ours != user_id);
            held.links.retain(|_, link| link.user_id != user_id);
        }
    }

    pub async fn factor_state(
        &self,
        user_id: &str,
        session: &SessionHash,
        now: i64,
    ) -> Result<FactorState, StoreError> {
        let proved: Option<bool> = match self {
            Accounts::Pg(pool) => {
                sqlx::query_scalar(FACTOR_STATE_SQL)
                    .bind(user_id)
                    .bind(&session[..])
                    .bind(seconds(oldest_proof(now)))
                    .fetch_optional(pool)
                    .await?
            }
            Accounts::Held(held) => {
                let held = lock(held);
                held.factors.get(user_id).filter(|factor| factor.on).map(|_| {
                    held.proofs
                        .get(session)
                        .is_some_and(|(whose, at)| whose == user_id && *at > oldest_proof(now))
                })
            }
        };
        Ok(FactorState {
            on: proved.is_some(),
            proved: proved == Some(true),
        })
    }

    /// Keeps a secret not yet confirmed. False if the account has a confirmed one.
    pub async fn start_factor(&self, user_id: &str, secret: &[u8]) -> Result<bool, StoreError> {
        match self {
            Accounts::Pg(pool) => {
                let done = sqlx::query(START_FACTOR_SQL)
                    .bind(user_id)
                    .bind(secret)
                    .execute(pool)
                    .await?;
                Ok(done.rows_affected() == 1)
            }
            Accounts::Held(held) => {
                let mut held = lock(held);
                if held.factors.get(user_id).is_some_and(|factor| factor.on) {
                    return Ok(false);
                }
                let factor = HeldFactor {
                    secret: secret.to_vec(),
                    on: false,
                    last_step: 0,
                };
                held.factors.insert(user_id.to_string(), factor);
                Ok(true)
            }
        }
    }

    /// The account's sealed secret, confirmed or not.
    pub async fn factor_secret(&self, user_id: &str) -> Result<Option<Vec<u8>>, StoreError> {
        match self {
            Accounts::Pg(pool) => {
                sqlx::query_scalar("select secret from app.second_factors where user_id = $1::uuid")
                    .bind(user_id)
                    .fetch_optional(pool)
                    .await
                    .map_err(StoreError::Db)
            }
            Accounts::Held(held) => Ok(lock(held)
                .factors
                .get(user_id)
                .map(|factor| factor.secret.clone())),
        }
    }

    /// Uses up the code of `step` for `session`, confirming the secret. False if that code, or a newer one,
    /// was used before, or the secret is no longer the one the code was checked against.
    pub async fn prove_factor(
        &self,
        user_id: &str,
        secret: &[u8],
        step: i64,
        session: &SessionHash,
        now: i64,
    ) -> Result<bool, StoreError> {
        match self {
            Accounts::Pg(pool) => {
                let mut tx = pool.begin().await?;
                let used = sqlx::query(USE_CODE_SQL)
                    .bind(user_id)
                    .bind(secret)
                    .bind(step)
                    .bind(seconds(now))
                    .execute(&mut *tx)
                    .await?;
                if used.rows_affected() == 0 {
                    return Ok(false);
                }
                sqlx::query(DROP_OLD_PROOFS_SQL)
                    .bind(user_id)
                    .bind(seconds(oldest_proof(now)))
                    .execute(&mut *tx)
                    .await?;
                sqlx::query(PROVE_SQL)
                    .bind(user_id)
                    .bind(&session[..])
                    .bind(seconds(now))
                    .execute(&mut *tx)
                    .await?;
                tx.commit().await?;
                Ok(true)
            }
            Accounts::Held(held) => {
                let mut held = lock(held);
                let Some(factor) = held
                    .factors
                    .get_mut(user_id)
                    .filter(|factor| bool::from(factor.secret.ct_eq(secret)) && factor.last_step < step)
                else {
                    return Ok(false);
                };
                factor.on = true;
                factor.last_step = step;
                held.proofs.insert(*session, (user_id.to_string(), now));
                Ok(true)
            }
        }
    }

    /// Deletes the secret, and every proof with it.
    pub async fn remove_factor(&self, user_id: &str) -> Result<(), StoreError> {
        match self {
            Accounts::Pg(pool) => {
                sqlx::query("delete from app.second_factors where user_id = $1::uuid")
                    .bind(user_id)
                    .execute(pool)
                    .await?;
            }
            Accounts::Held(held) => {
                let mut held = lock(held);
                held.factors.shift_remove(user_id);
                held.proofs.retain(|_, (whose, _)| whose != user_id);
            }
        }
        Ok(())
    }
}

pub(super) fn lock(held: &Mutex<Held>) -> std::sync::MutexGuard<'_, Held> {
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
