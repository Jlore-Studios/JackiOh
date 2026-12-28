//! The move to Amplify (#8149): everything on Supabase copied into Amplify's empty database, once.
//!
//! `release` runs it between the migrations and the catalog while `COPY_SUPABASE_DATA` holds a label, because
//! the server's own boot is the one place that holds both databases' credentials, and the server that wrote
//! to Supabase has been stopped by then. It reads Supabase in one snapshot and writes Amplify in one
//! transaction that ends with the label's row in the ledger, so a boot that fails leaves nothing and the next
//! starts over, and once it has landed no boot copies under that label again (R9324007).
//!
//! Accounts go through Amplify's own API, under the uuid they had, which every other table names. Passwords,
//! linked providers and authenticator apps stay behind: Amplify takes none of them. So does every account
//! `COPY_KEEP_ACCOUNTS` does not list, whose player leaves the copied rows as a deleted account's does
//! (R9324008).

use std::str::FromStr as _;

use anyhow::{Context as _, anyhow, bail, ensure};
use futures_util::TryStreamExt as _;
use indexmap::IndexMap;
use sqlx::postgres::PgConnectOptions;
use sqlx::{AssertSqlSafe, Connection as _, PgConnection, Postgres, Transaction};

use crate::auth::amplify::{Admin, Backend};
use crate::aws::Signer;
use crate::config::COPY_CHUNK_BYTES;
use crate::db::kind::{self, DATABASE_KIND, DatabaseKind};
use crate::db::migrate::{error_message, migrate_as};
use crate::db::token;
use crate::seal::EngineKeys;

/// A label, the day's date say: Supabase's data is copied into Amplify's database once for each. A new label
/// copies again over everything Amplify's database holds, for a site that went back to Supabase and played on.
pub const COPY_SUPABASE_DATA: &str = "COPY_SUPABASE_DATA";

/// The accounts the copy keeps: comma-separated profile ids, each its account's secret ID (R1300000), so a
/// Worker secret.
pub const COPY_KEEP_ACCOUNTS: &str = "COPY_KEEP_ACCOUNTS";

/// The copy's row in `app.migrations`, before its label; the checksum column holds the number of rows copied.
/// The runner ignores a row that names no file.
const COPIED: &str = "copied from Supabase: ";

/// The one table outside `public` that is copied. The others in `app` are each database's own.
const SETTINGS: &str = "app.settings";

/// In staging's Supabase alone, made there by hand: the row a ping kept so that the project was not paused.
const KEEPALIVE: &str = "public.keepalive";

/// What Amplify's half of the accounts keeps, emptied with the rest.
const ACCOUNT_TABLES: [&str; 3] = ["app.auth_users", "app.second_factors", "app.session_proofs"];

/// How many accounts and rows were copied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Copied {
    pub accounts: usize,
    pub rows: u64,
}

/// `release`'s step. `None` when the setting is unset, the server is on Supabase, or it is done already.
pub async fn run() -> anyhow::Result<Option<Copied>> {
    let read = |name: &str| std::env::var(name).ok().filter(|held| !held.trim().is_empty());
    let Some(label) = read(COPY_SUPABASE_DATA) else {
        return Ok(None);
    };
    if kind::current() == DatabaseKind::Supabase {
        println!("copy: nothing to do, {DATABASE_KIND} is not amplify");
        return Ok(None);
    }
    let from = read("DATABASE_URL")
        .context("DATABASE_URL: the Supabase database to copy from, while COPY_SUPABASE_DATA is set")?;
    let to = token::connect_options(&kind::database_url_from_env()).await?;
    let problems = |held: Vec<String>| anyhow!(held.join("\n"));
    let backend = Backend::from_env(read).map_err(problems)?;
    let signer = Signer::from_env(read).map_err(problems)?;
    let admin = Admin::new(&backend.url, signer);
    let keep = parse_keep(&read(COPY_KEEP_ACCOUNTS).unwrap_or_default())?;
    copy(
        &PgConnectOptions::from_str(&from)?,
        &to,
        &admin,
        &*crate::cli::engine_keys()?,
        &keep,
        &label,
    )
    .await
}

/// `COPY_KEEP_ACCOUNTS`. Never empty: unset, the copy would leave every player behind.
pub fn parse_keep(list: &str) -> anyhow::Result<Vec<String>> {
    let keep = list
        .split(',')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .map(|entry| uuid::Uuid::parse_str(entry).map(|id| id.hyphenated().to_string()))
        .collect::<Result<Vec<_>, _>>()
        .with_context(|| format!("{COPY_KEEP_ACCOUNTS}: comma-separated profile ids"))?;
    ensure!(
        !keep.is_empty(),
        "{COPY_KEEP_ACCOUNTS}: the accounts to keep, while {COPY_SUPABASE_DATA} is set"
    );
    Ok(keep)
}

fn failed(error: sqlx::Error) -> anyhow::Error {
    anyhow!(error_message(&error))
}

/// Copies `from`, Supabase's database, into `to`, Amplify's, whose migrations have run.
pub async fn copy(
    from: &PgConnectOptions,
    to: &PgConnectOptions,
    admin: &Admin,
    keys: &EngineKeys,
    keep: &[String],
    label: &str,
) -> anyhow::Result<Option<Copied>> {
    let ledger_row = format!("{COPIED}{label}");
    let mut target = PgConnection::connect_with(to).await.map_err(failed)?;
    let done: bool = sqlx::query_scalar("select exists (select 1 from app.migrations where filename = $1)")
        .bind(&ledger_row)
        .fetch_one(&mut target)
        .await
        .map_err(failed)?;
    if done {
        return Ok(None);
    }
    // Both on the same migrations, so that the tables match: Supabase has none that this build brought.
    migrate_as(DatabaseKind::Supabase, from, keys)
        .await
        .context("Supabase's migrations")?;
    let mut source = PgConnection::connect_with(from).await.map_err(failed)?;
    let mut source = source
        .begin_with("begin isolation level repeatable read read only")
        .await
        .map_err(failed)?;
    run_sql(&mut source, "set local statement_timeout = 0").await?;

    let accounts = accounts(&mut source, keep).await?;
    let ids = in_amplify(&mut target, admin, &accounts).await?;
    let mut target = target.begin().await.map_err(failed)?;
    run_sql(&mut target, "set local statement_timeout = 0").await?;
    let rows = copy_rows(&mut source, &mut target, &accounts, &ids).await?;
    leave_the_rest(&mut target, &accounts).await?;
    sqlx::query("insert into app.migrations (filename, checksum) values ($1, $2)")
        .bind(&ledger_row)
        .bind(rows.to_string())
        .execute(&mut *target)
        .await
        .map_err(failed)?;
    target.commit().await.map_err(failed)?;
    let copied = Copied {
        accounts: accounts.len(),
        rows,
    };
    println!("copy: {} accounts and {rows} rows from Supabase", copied.accounts);
    Ok(Some(copied))
}

async fn run_sql(tx: &mut Transaction<'_, Postgres>, sql: impl Into<String>) -> anyhow::Result<()> {
    sqlx::raw_sql(AssertSqlSafe(sql.into()))
        .execute(&mut **tx)
        .await
        .map_err(failed)?;
    Ok(())
}

#[derive(sqlx::FromRow)]
struct Account {
    id: String,
    email: Option<String>,
    /// When the address was confirmed, as Postgres writes it.
    confirmed: Option<String>,
    banned: bool,
}

/// The kept accounts. One that Amplify could not hold as it is stops the copy before anything is written.
async fn accounts(source: &mut Transaction<'_, Postgres>, keep: &[String]) -> anyhow::Result<Vec<Account>> {
    // Through JSON, since `banned_until` is a column of Supabase's own that no migration of ours names.
    let accounts: Vec<Account> = sqlx::query_as(
        "select id::text as id, nullif(email, '') as email, email_confirmed_at::text as confirmed,
                coalesce((to_jsonb(u) ->> 'banned_until')::timestamptz > now(), false) as banned
           from auth.users u where id::text = any($1) order by id",
    )
    .bind(keep)
    .fetch_all(&mut **source)
    .await
    .map_err(failed)?;
    if let Some(missing) = keep
        .iter()
        .find(|id| accounts.iter().all(|account| account.id != **id))
    {
        bail!("{COPY_KEEP_ACCOUNTS}: Supabase holds no account {missing}");
    }
    let without_email = accounts.iter().filter(|account| account.email.is_none()).count();
    let banned = accounts.iter().filter(|account| account.banned).count();
    ensure!(
        without_email == 0 && banned == 0,
        "{without_email} of the accounts to keep have no address and {banned} are banned, which this copy does \
         not carry (#8149)"
    );
    Ok(accounts)
}

/// Amplify's id for each account, by Supabase's. One already there under the same address, verified, is the
/// same person's: they signed in before the copy, or an earlier try made it.
async fn in_amplify(
    target: &mut PgConnection,
    admin: &Admin,
    accounts: &[Account],
) -> anyhow::Result<IndexMap<String, String>> {
    let held: Vec<(String, String, bool)> =
        sqlx::query_as(r#"select id, lower(email), "emailVerified" from auth."user""#)
            .fetch_all(&mut *target)
            .await
            .map_err(failed)?;
    let held: IndexMap<String, (String, bool)> = held
        .into_iter()
        .map(|(id, email, verified)| (email, (id, verified)))
        .collect();
    let mut ids = IndexMap::new();
    for account in accounts {
        let email = account.email.as_deref().unwrap_or_default();
        let auth_id = match held.get(&email.to_lowercase()) {
            // Anyone can sign up with an address they have not proved, so it is no claim to this player.
            Some((id, verified)) if *id != account.id && !verified => bail!(
                "an account made in Amplify has player {}'s address, unverified: delete it there first",
                account.id
            ),
            Some((id, _)) => id.clone(),
            None => admin
                .create_user(&account.id, email, account.confirmed.is_some())
                .await
                .map_err(|problem| anyhow!("player {}'s account: {problem}", account.id))?,
        };
        ids.insert(account.id.clone(), auth_id);
    }
    Ok(ids)
}

/// Each table of `public` and `SETTINGS`, with its columns and their types, both by name.
type Shape = IndexMap<String, Vec<(String, String)>>;

async fn shape(tx: &mut Transaction<'_, Postgres>) -> anyhow::Result<Shape> {
    let columns: Vec<(String, String, String)> = sqlx::query_as(
        r#"select format('%I.%I', n.nspname, c.relname), format('%I', a.attname),
                  format_type(a.atttypid, a.atttypmod)
             from pg_class c
             join pg_namespace n on n.oid = c.relnamespace
             join pg_attribute a on a.attrelid = c.oid and a.attnum > 0 and not a.attisdropped
              and a.attgenerated = ''
            where c.relkind in ('r', 'p') and not c.relispartition
              and (n.nspname = 'public' or format('%I.%I', n.nspname, c.relname) = $1)
            order by n.nspname, c.relname, a.attname"#,
    )
    .bind(SETTINGS)
    .fetch_all(&mut **tx)
    .await
    .map_err(failed)?;
    let mut shape = Shape::new();
    for (table, column, kind) in columns {
        shape.entry(table).or_default().push((column, kind));
    }
    Ok(shape)
}

async fn names(
    tx: &mut Transaction<'_, Postgres>,
    sql: &'static str,
) -> anyhow::Result<Vec<(String, String)>> {
    sqlx::query_as(sql).fetch_all(&mut **tx).await.map_err(failed)
}

/// Every foreign key a copy has to hold back until all the rows are in.
const KEYS: &str = "select conrelid::regclass::text, format('%I', conname) from pg_constraint
   where contype = 'f' and connamespace = 'public'::regnamespace and not condeferrable
   order by 1, 2";

const SEQUENCES: &str = "select format('%I.%I', schemaname, sequencename), last_value::text from pg_sequences
   where schemaname = 'public' and last_value is not null order by 1";

async fn copy_rows(
    source: &mut Transaction<'_, Postgres>,
    target: &mut Transaction<'_, Postgres>,
    accounts: &[Account],
    ids: &IndexMap<String, String>,
) -> anyhow::Result<u64> {
    let shape_here = shape(target).await?;
    let mut shape_there = shape(source).await?;
    shape_there.shift_remove(KEEPALIVE);
    if let Some(table) = shape_here
        .keys()
        .chain(shape_there.keys())
        .find(|table| shape_here.get(*table) != shape_there.get(*table))
    {
        bail!("{table} is not the same table in both databases, so nothing was copied");
    }

    // Our triggers would write what the rows already hold, and the keys can point both ways between tables.
    let every: Vec<&str> = shape_here
        .keys()
        .map(String::as_str)
        .chain(ACCOUNT_TABLES)
        .collect();
    let triggers = |state: &str| {
        every
            .iter()
            .map(|table| format!("alter table {table} {state} trigger user;"))
            .collect::<String>()
    };
    let keys = names(target, KEYS).await?;
    let checked = |when: &str| {
        keys.iter()
            .map(|(table, key)| format!("alter table {table} alter constraint {key} {when};"))
            .collect::<String>()
    };
    run_sql(target, triggers("disable")).await?;
    run_sql(target, checked("deferrable initially deferred")).await?;
    run_sql(target, "set constraints all deferred").await?;
    // What the migrations put there: Supabase's rows hold it too, as it has since become.
    run_sql(target, format!("truncate {}", every.join(", "))).await?;

    for account in accounts {
        sqlx::query(
            "insert into app.auth_users (id, auth_id, email, email_confirmed_at)
             values ($1::uuid, $2, $3, $4::timestamptz)",
        )
        .bind(&account.id)
        .bind(ids.get(&account.id))
        .bind(&account.email)
        .bind(&account.confirmed)
        .execute(&mut **target)
        .await
        .map_err(failed)?;
    }
    let mut rows = 0;
    for (table, columns) in &shape_here {
        let columns = columns
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        rows += copy_table(source, target, table, &columns)
            .await
            .with_context(|| table.clone())?;
    }
    for (sequence, last) in names(source, SEQUENCES).await? {
        sqlx::query("select setval($1::regclass, $2::bigint)")
            .bind(&sequence)
            .bind(&last)
            .execute(&mut **target)
            .await
            .map_err(failed)
            .with_context(|| sequence.clone())?;
    }

    let count = shape_here
        .keys()
        .map(|table| format!("select '{table}', count(*) from {table}"))
        .collect::<Vec<_>>()
        .join(" union all ");
    let (here, there) = (counts(target, &count).await?, counts(source, &count).await?);
    if let Some((table, held)) = there.iter().find(|(table, held)| here.get(*table) != Some(*held)) {
        bail!("{table} holds {held} rows in Supabase and another number here, so nothing was copied");
    }

    // Every key is checked here, over every row.
    run_sql(target, "set constraints all immediate").await?;
    run_sql(target, checked("not deferrable")).await?;
    run_sql(target, triggers("enable")).await?;
    Ok(rows)
}

/// R9324008: takes out every player no kept account is, over the copied rows and with our triggers and keys back
/// in place, so what a deleted account leaves is what they leave: a finished game's record and the card
/// statistics stay, without them. An unfinished game of theirs goes. A kept account can play at once.
async fn leave_the_rest(target: &mut Transaction<'_, Postgres>, accounts: &[Account]) -> anyhow::Result<()> {
    let kept: Vec<&str> = accounts.iter().map(|account| account.id.as_str()).collect();
    // An unfinished game takes its moves with it, which only this lets out of their append-only table.
    run_sql(target, "set local jackioh.retention_purge = 'on'").await?;
    for sql in [
        "delete from public.matches m using public.profiles p
          where m.status <> 'over' and p.id in (m.p1_profile_id, m.p2_profile_id)
            and p.kind = 'human' and p.id::text <> all($1)",
        "delete from public.series s using public.profiles p
          where s.status <> 'over' and p.id in (s.p1_profile_id, s.p2_profile_id)
            and p.kind = 'human' and p.id::text <> all($1)",
        "delete from public.duos_matches d using public.profiles p
          where d.ended_at is null and p.id in (d.a1, d.a2, d.b1, d.b2)
            and p.kind = 'human' and p.id::text <> all($1)",
        "delete from public.profiles where kind = 'human' and id::text <> all($1)",
        "insert into public.profiles (id, status) select id::uuid, 'pending' from unnest($1) as id
         on conflict (id) do nothing",
        "update public.profiles set status = 'active', activated_at = coalesce(activated_at, now())
          where id::text = any($1) and status = 'pending'",
    ] {
        sqlx::query(sql)
            .bind(&kept)
            .execute(&mut **target)
            .await
            .map_err(failed)?;
    }
    run_sql(target, "set local jackioh.retention_purge = 'off'").await
}

async fn counts(tx: &mut Transaction<'_, Postgres>, sql: &str) -> anyhow::Result<IndexMap<String, i64>> {
    let counts: Vec<(String, i64)> = sqlx::query_as(AssertSqlSafe(sql))
        .fetch_all(&mut **tx)
        .await
        .map_err(failed)?;
    Ok(counts.into_iter().collect())
}

/// One table's rows, straight from one connection to the other.
async fn copy_table(
    source: &mut Transaction<'_, Postgres>,
    target: &mut Transaction<'_, Postgres>,
    table: &str,
    columns: &str,
) -> anyhow::Result<u64> {
    let mut rows = source
        .copy_out_raw(&format!("copy (select {columns} from {table}) to stdout"))
        .await
        .map_err(failed)?;
    let mut sink = target
        .copy_in_raw(&format!("copy {table} ({columns}) from stdin"))
        .await
        .map_err(failed)?;
    let mut held: Vec<u8> = Vec::with_capacity(COPY_CHUNK_BYTES);
    while let Some(row) = rows.try_next().await.map_err(failed)? {
        held.extend_from_slice(&row);
        if held.len() >= COPY_CHUNK_BYTES {
            sink.send(std::mem::take(&mut held)).await.map_err(failed)?;
        }
    }
    sink.send(held).await.map_err(failed)?;
    sink.finish().await.map_err(failed)
}
