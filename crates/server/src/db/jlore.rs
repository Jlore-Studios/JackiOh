//! What we hold of the players who came from the Jlore Studios login (R10222001, migration 0146): one row
//! each in `public.jlore_accounts`, next to the account it belongs to (`db::amplify`).

use sqlx::Row as _;

use crate::config::{MIN_ACCOUNT_AGE_YEARS, USERNAME_DEFAULT_BASE};
use crate::db::amplify::{Accounts, lock};
use crate::db::store::StoreError;
use crate::jlore::{Person, Standing};
use crate::username::{away_username, login_username};

/// What a session check needs of the row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Linked {
    pub standing: Standing,
    pub signed_out_at: i64,
    pub has_address: bool,
}

/// A row in memory.
#[derive(Clone, Debug)]
pub struct HeldLink {
    pub(super) user_id: String,
    /// `None` until the login has said who this is.
    person: Option<Person>,
    has_address: bool,
}

/// The first sight of somebody. The login asks for an age before it makes any account (R10222001).
const LINK_SQL: &str = "with linked as (
    insert into public.jlore_accounts (user_id, jlore_id) values ($1::uuid, $2)
    on conflict do nothing
    returning user_id)
  insert into public.age_checks (profile_id, min_age)
  select p.id, $3::smallint from linked join public.profiles p on p.id = linked.user_id
  on conflict (profile_id) do nothing";

/// Only a newer version writes, so notices may come late or twice.
const HEARD_SQL: &str = "update public.jlore_accounts
     set standing = $2, handle = $3, display_name = $4, signed_out_ms = $5, version = $6
   where jlore_id = $1 and version < $6
  returning user_id::text";

/// R10222006: a handle passes from one person to another, and the news of the second may come first. The
/// one still holding it here is nameless until their own news comes.
const FREE_HANDLE_SQL: &str =
    "update public.profiles p set username_base = $3, username_key = '@' || j.jlore_id
    from public.jlore_accounts j
   where j.user_id = p.id and p.username_key = $1 and p.id <> $2::uuid";

const SHOWN_SQL: &str = "update public.profiles
     set away = $2, username_base = $3, username_key = $4, username_tag = null, username_prompted = true
   where id = $1::uuid";

fn is_newer(link: &HeldLink, person: &Person) -> bool {
    link.person
        .as_ref()
        .is_none_or(|held| held.version < person.version)
}

/// A player as the move to the login reads them (R10222007).
#[derive(sqlx::FromRow)]
pub struct Player {
    pub user_id: String,
    pub auth_id: String,
    pub email: String,
    pub verified: bool,
    /// What Amplify calls them: a Roblox player's name there.
    pub provider_name: String,
    pub username_base: String,
    pub username_key: String,
    pub username_tag: Option<i32>,
    pub age_passed: bool,
}

const PLAYERS_SQL: &str = r#"select a.id::text as user_id, a.auth_id, u.email, u."emailVerified" as verified,
         u.name as provider_name, p.username_base, p.username_key, p.username_tag,
         exists (select 1 from public.age_checks c where c.profile_id = p.id) as age_passed
    from app.auth_users a
    join auth."user" u on u.id = a.auth_id
    join public.profiles p on p.id = a.id
   order by p.created_at, p.id"#;

impl Player {
    pub async fn all(pool: &sqlx::PgPool) -> Result<Vec<Player>, StoreError> {
        sqlx::query_as(PLAYERS_SQL)
            .fetch_all(pool)
            .await
            .map_err(StoreError::Db)
    }
}

/// Another account at Amplify that holds an address.
#[derive(sqlx::FromRow)]
pub struct Holder {
    pub auth_id: String,
    /// Whether it was ever let in here, so it may have a player.
    pub known: bool,
}

const HOLDER_SQL: &str = r#"select u.id as auth_id,
         exists (select 1 from app.auth_users a where a.auth_id = u.id) as known
    from auth."user" u where lower(u.email) = lower($1) and u.id <> $2"#;

impl Holder {
    /// Who holds `address` besides `auth_id`.
    pub async fn of(pool: &sqlx::PgPool, address: &str, auth_id: &str) -> Result<Option<Holder>, StoreError> {
        sqlx::query_as(HOLDER_SQL)
            .bind(address)
            .bind(auth_id)
            .fetch_optional(pool)
            .await
            .map_err(StoreError::Db)
    }
}

impl Accounts {
    /// Whether Amplify's account `auth_id` was ever let in here.
    pub async fn has(&self, auth_id: &str) -> Result<bool, StoreError> {
        match self {
            Accounts::Pg(pool) => {
                sqlx::query_scalar("select exists (select 1 from app.auth_users where auth_id = $1)")
                    .bind(auth_id)
                    .fetch_one(pool)
                    .await
                    .map_err(StoreError::Db)
            }
            Accounts::Held(held) => Ok(lock(held).id_of(auth_id).is_some()),
        }
    }

    /// `None` when we have never seen this person, or the login has not yet said who they are.
    pub async fn linked(&self, jlore_id: &str) -> Result<Option<Linked>, StoreError> {
        match self {
            Accounts::Pg(pool) => {
                let row = sqlx::query(
                    "select standing, signed_out_ms, has_address from public.jlore_accounts
                      where jlore_id = $1 and version > 0",
                )
                .bind(jlore_id)
                .fetch_optional(pool)
                .await?;
                let Some(row) = row else {
                    return Ok(None);
                };
                let standing: String = row.try_get("standing")?;
                Ok(Some(Linked {
                    standing: Standing::parse(&standing)
                        .ok_or_else(|| StoreError::Other(format!("standing {standing}")))?,
                    signed_out_at: row.try_get("signed_out_ms")?,
                    has_address: row.try_get("has_address")?,
                }))
            }
            Accounts::Held(held) => Ok(lock(held).links.get(jlore_id).and_then(|link| {
                link.person.as_ref().map(|person| Linked {
                    standing: person.standing,
                    signed_out_at: person.signed_out_at,
                    has_address: link.has_address,
                })
            })),
        }
    }

    /// Notes whose account this is. The row knows nothing more until `heard`, so a notice that comes in
    /// between is not lost.
    pub async fn link(&self, user_id: &str, jlore_id: &str) -> Result<(), StoreError> {
        match self {
            Accounts::Pg(pool) => {
                let min_age = i16::try_from(MIN_ACCOUNT_AGE_YEARS)
                    .map_err(|_| StoreError::Other(format!("min_age {MIN_ACCOUNT_AGE_YEARS}")))?;
                sqlx::query(LINK_SQL)
                    .bind(user_id)
                    .bind(jlore_id)
                    .bind(min_age)
                    .execute(pool)
                    .await?;
            }
            Accounts::Held(held) => {
                let link = HeldLink {
                    user_id: user_id.to_string(),
                    person: None,
                    has_address: false,
                };
                lock(held).links.entry(jlore_id.to_string()).or_insert(link);
            }
        }
        Ok(())
    }

    /// Notes the person as the login just described them, names them so (R10222006), and hides one who left or
    /// was banned. Our id for
    /// them, or `None` when we do not know them or knew this already.
    pub async fn heard(&self, person: &Person) -> Result<Option<String>, StoreError> {
        match self {
            Accounts::Pg(pool) => {
                let mut tx = pool.begin().await?;
                let known: Option<String> = sqlx::query_scalar(HEARD_SQL)
                    .bind(&person.jlore_id)
                    .bind(person.standing.as_str())
                    .bind(&person.handle)
                    .bind(&person.display_name)
                    .bind(person.signed_out_at)
                    .bind(person.version)
                    .fetch_optional(&mut *tx)
                    .await?;
                let Some(user_id) = known else {
                    return Ok(None);
                };
                let left = person.standing == Standing::Closed;
                let (base, key) = if left {
                    away_username(&person.jlore_id)
                } else {
                    login_username(&person.display_name, &person.handle)
                };
                sqlx::query(FREE_HANDLE_SQL)
                    .bind(&key)
                    .bind(&user_id)
                    .bind(USERNAME_DEFAULT_BASE)
                    .execute(&mut *tx)
                    .await?;
                sqlx::query(SHOWN_SQL)
                    .bind(&user_id)
                    .bind(left || person.standing == Standing::Banned)
                    .bind(&base)
                    .bind(&key)
                    .execute(&mut *tx)
                    .await?;
                tx.commit().await?;
                Ok(Some(user_id))
            }
            Accounts::Held(held) => {
                let mut held = lock(held);
                let link = held
                    .links
                    .get_mut(&person.jlore_id)
                    .filter(|link| is_newer(link, person));
                Ok(link.map(|link| {
                    link.person = Some(person.clone());
                    link.user_id.clone()
                }))
            }
        }
    }

    pub async fn has_address(&self, jlore_id: &str) -> Result<(), StoreError> {
        match self {
            Accounts::Pg(pool) => {
                sqlx::query("update public.jlore_accounts set has_address = true where jlore_id = $1")
                    .bind(jlore_id)
                    .execute(pool)
                    .await?;
            }
            Accounts::Held(held) => {
                if let Some(link) = lock(held).links.get_mut(jlore_id) {
                    link.has_address = true;
                }
            }
        }
        Ok(())
    }

    /// Our id for this person.
    pub async fn player_of(&self, jlore_id: &str) -> Result<Option<String>, StoreError> {
        match self {
            Accounts::Pg(pool) => {
                sqlx::query_scalar("select user_id::text from public.jlore_accounts where jlore_id = $1")
                    .bind(jlore_id)
                    .fetch_optional(pool)
                    .await
                    .map_err(StoreError::Db)
            }
            Accounts::Held(held) => Ok(lock(held).links.get(jlore_id).map(|link| link.user_id.clone())),
        }
    }

    /// Whether Amplify's account `auth_id` was let in here, and never through the login, whatever address it holds
    /// now.
    pub async fn is_from_before(&self, auth_id: &str) -> Result<bool, StoreError> {
        match self {
            Accounts::Pg(pool) => sqlx::query_scalar(
                "select exists (select 1 from app.auth_users a where a.auth_id = $1
                  and not exists (select 1 from public.jlore_accounts j where j.user_id = a.id))",
            )
            .bind(auth_id)
            .fetch_one(pool)
            .await
            .map_err(StoreError::Db),
            Accounts::Held(held) => {
                let held = lock(held);
                Ok(held
                    .id_of(auth_id)
                    .is_some_and(|user_id| held.links.values().all(|link| link.user_id != *user_id)))
            }
        }
    }

    pub async fn jlore_id_of(&self, user_id: &str) -> Result<Option<String>, StoreError> {
        match self {
            Accounts::Pg(pool) => {
                sqlx::query_scalar("select jlore_id from public.jlore_accounts where user_id::text = $1")
                    .bind(user_id)
                    .fetch_optional(pool)
                    .await
                    .map_err(StoreError::Db)
            }
            Accounts::Held(held) => Ok(lock(held)
                .links
                .iter()
                .find(|(_, link)| link.user_id == user_id)
                .map(|(jlore_id, _)| jlore_id.clone())),
        }
    }
}
