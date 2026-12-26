//! Which managed Postgres the server is on (#9323). `DATABASE_KIND` unset is Supabase, sent every statement
//! as written. On AWS Amplify `amplify/0000_auth_users.sql` makes `app.auth_users` and `app.auth_uid()`, and
//! `DatabaseKind::sql` writes those names for Supabase's.

use std::borrow::Cow;
use std::sync::OnceLock;

use sqlx::AssertSqlSafe;

pub const DATABASE_KIND: &str = "DATABASE_KIND";
/// Amplify's address, with no password in it, so a site can hold both databases' at once.
pub const AMPLIFY_DATABASE_URL: &str = "AMPLIFY_DATABASE_URL";

/// `AMPLIFY_FIRST`'s name in the ledger.
pub const AMPLIFY_FIRST_NAME: &str = "0000_amplify_auth_users.sql";
/// Applied before 0001 on Amplify, and never on Supabase.
pub const AMPLIFY_FIRST: &str = include_str!("../../amplify/0000_auth_users.sql");

/// Run with every migration on Amplify: its data API serves `public` to anyone with the site's published key,
/// as these roles, and the client reads no table.
pub const AMPLIFY_REVOKES: &str = "
  revoke all on all tables in schema public from public, anon, authenticated;
  revoke all on all sequences in schema public from public, anon, authenticated;
  revoke all on all routines in schema public from public, anon, authenticated;";

/// Supabase's names, and what Amplify has in their place.
const NAMES: [(&str, &str); 2] = [("auth.users", "app.auth_users"), ("auth.uid()", "app.auth_uid()")];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DatabaseKind {
    Supabase,
    Amplify,
}

impl DatabaseKind {
    pub fn parse(value: Option<&str>) -> Result<Self, String> {
        match value.unwrap_or("") {
            "" | "supabase" => Ok(Self::Supabase),
            "amplify" => Ok(Self::Amplify),
            other => Err(format!(
                "{DATABASE_KIND}: must be supabase (the default when unset) or amplify (got {other:?})."
            )),
        }
    }

    /// The role a transaction switches to. Amplify's login can become no other, so it stays itself.
    pub fn acting_role(self) -> Option<&'static str> {
        match self {
            Self::Supabase => Some("service_role"),
            Self::Amplify => None,
        }
    }

    /// The setting a transaction names its profile in, which `auth.uid()` or `app.auth_uid()` reads.
    pub fn subject_setting(self) -> &'static str {
        match self {
            Self::Supabase => "request.jwt.claim.sub",
            Self::Amplify => "app.profile_id",
        }
    }

    pub fn sql(self, text: &'static str) -> Cow<'static, str> {
        match self {
            Self::Supabase => Cow::Borrowed(text),
            Self::Amplify => Cow::Owned(
                NAMES
                    .iter()
                    .fold(text.to_string(), |sql, (theirs, ours)| sql.replace(theirs, ours)),
            ),
        }
    }
}

/// This process's kind, read once. `load_env` and `migrate::run` refuse a value that names none first.
pub fn current() -> DatabaseKind {
    static KIND: OnceLock<DatabaseKind> = OnceLock::new();
    *KIND.get_or_init(|| {
        DatabaseKind::parse(std::env::var(DATABASE_KIND).ok().as_deref()).unwrap_or(DatabaseKind::Supabase)
    })
}

/// The address of the database `DATABASE_KIND` names.
pub fn database_url<T: AsRef<str>>(read: impl Fn(&str) -> Option<T>) -> Option<T> {
    let kind = read(DATABASE_KIND);
    if DatabaseKind::parse(kind.as_ref().map(AsRef::as_ref)) == Ok(DatabaseKind::Amplify)
        && let Some(address) = read(AMPLIFY_DATABASE_URL).filter(|held| !held.as_ref().trim().is_empty())
    {
        return Some(address);
    }
    read("DATABASE_URL")
}

pub fn database_url_from_env() -> String {
    database_url(|name| std::env::var(name).ok()).unwrap_or_default()
}

pub fn query_text(text: &'static str) -> AssertSqlSafe<Cow<'static, str>> {
    AssertSqlSafe(current().sql(text))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::migrate::MIGRATIONS;

    #[test]
    fn unset_is_supabase_and_an_unknown_kind_is_refused() {
        for unset in [None, Some(""), Some("supabase")] {
            assert_eq!(DatabaseKind::parse(unset), Ok(DatabaseKind::Supabase));
        }
        assert_eq!(DatabaseKind::parse(Some("amplify")), Ok(DatabaseKind::Amplify));
        for wrong in ["Amplify", "aws", " "] {
            let problem = DatabaseKind::parse(Some(wrong)).expect_err(wrong);
            assert!(problem.starts_with(DATABASE_KIND), "{problem}");
        }
    }

    #[test]
    fn only_a_site_on_amplify_reads_amplifys_address() {
        let read = |kind: &'static str, amplify: &'static str| {
            database_url(move |name| match name {
                DATABASE_KIND => Some(kind),
                AMPLIFY_DATABASE_URL => Some(amplify),
                _ => Some("theirs"),
            })
        };
        assert_eq!(read("", "ours"), Some("theirs"));
        assert_eq!(read("supabase", "ours"), Some("theirs"));
        assert_eq!(read("amplify", "ours"), Some("ours"));
        assert_eq!(read("amplify", " "), Some("theirs"));
    }

    #[test]
    fn supabase_gets_every_migration_as_written() {
        for (name, sql) in MIGRATIONS {
            assert!(
                matches!(DatabaseKind::Supabase.sql(sql), Cow::Borrowed(same) if std::ptr::eq(same, *sql)),
                "{name}"
            );
        }
    }

    /// Any other name in Supabase's `auth` schema would reach Amplify as written and fail there.
    #[test]
    fn amplify_gets_no_supabase_auth_name_outside_a_comment() {
        for (name, sql) in MIGRATIONS {
            let ours = DatabaseKind::Amplify.sql(sql);
            for line in ours.lines() {
                let code = line.split("--").next().unwrap_or("");
                for (at, _) in code.match_indices("auth.") {
                    let before = code[..at].chars().next_back();
                    assert!(
                        before.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '\''),
                        "{name} names Supabase's auth schema: {line}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_sql_suite_renames_what_the_server_does() {
        let script = include_str!("../../tests/sql/run.sh");
        let renames = NAMES
            .map(|(theirs, ours)| format!("s/{}/{ours}/g", theirs.replace('.', "\\.")))
            .join("; ");
        assert!(
            script.contains(&format!("AMPLIFY_NAMES='{renames}'")),
            "{renames}"
        );
    }

    #[test]
    fn the_first_file_sorts_before_every_migration() {
        assert!(MIGRATIONS.iter().all(|(name, _)| AMPLIFY_FIRST_NAME < *name));
    }
}
