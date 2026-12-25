//! Which managed Postgres the server is on (#9323): Supabase, or AWS Amplify's. `DATABASE_KIND` says, and
//! unset it is Supabase, for which this file changes nothing: every statement is sent as written.
//!
//! The migrations and the store name Supabase's `auth.users` and `auth.uid()`. Amplify has neither with a
//! uuid, so there `crates/server/amplify/0000_auth_users.sql` makes `app.auth_users` and `app.auth_uid()`,
//! and `DatabaseKind::sql` writes those names instead. No column of a live database changes type.

use std::borrow::Cow;
use std::sync::OnceLock;

use sqlx::AssertSqlSafe;

pub const DATABASE_KIND: &str = "DATABASE_KIND";

/// The ledger's name for `AMPLIFY_FIRST`, sorted before every migration's.
pub const AMPLIFY_FIRST_NAME: &str = "0000_amplify_auth_users.sql";
/// Applied before 0001 on Amplify, and never on Supabase.
pub const AMPLIFY_FIRST: &str = include_str!("../../amplify/0000_auth_users.sql");

/// Supabase's names, and what Amplify has in their place.
const NAMES: [(&str, &str); 2] = [("auth.users", "app.auth_users"), ("auth.uid()", "app.auth_uid()")];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DatabaseKind {
    Supabase,
    Amplify,
}

impl DatabaseKind {
    /// `DATABASE_KIND`'s value; unset or empty is Supabase.
    pub fn parse(value: Option<&str>) -> Result<Self, String> {
        match value.unwrap_or("") {
            "" | "supabase" => Ok(Self::Supabase),
            "amplify" => Ok(Self::Amplify),
            other => Err(format!(
                "{DATABASE_KIND}: must be supabase (the default when unset) or amplify (got {other:?})."
            )),
        }
    }

    /// The role a transaction switches to: Supabase's `service_role`. Amplify's login, `amplify_admin`, is a
    /// member of no other role, so there it stays itself.
    pub fn acting_role(self) -> Option<&'static str> {
        match self {
            Self::Supabase => Some("service_role"),
            Self::Amplify => None,
        }
    }

    /// The setting a transaction names its profile in, which `auth.uid()` reads on Supabase and
    /// `app.auth_uid()` on Amplify. There `auth.uid()` reads Amplify's own id for the account from the
    /// token's claims, which is not our uuid, so the server has a setting of its own.
    pub fn subject_setting(self) -> &'static str {
        match self {
            Self::Supabase => "request.jwt.claim.sub",
            Self::Amplify => "app.profile_id",
        }
    }

    /// `text` with this database's names; Supabase's is `text` itself.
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

/// This process's kind, read once. A value that names no kind never gets here: `load_env` and `migrate::run`
/// refuse it first.
pub fn current() -> DatabaseKind {
    static KIND: OnceLock<DatabaseKind> = OnceLock::new();
    *KIND.get_or_init(|| {
        DatabaseKind::parse(std::env::var(DATABASE_KIND).ok().as_deref()).unwrap_or(DatabaseKind::Supabase)
    })
}

/// One of the store's own statements, in this process's names.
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

    /// The SQL suite renames with sed, so it must rename exactly what `sql` does.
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
