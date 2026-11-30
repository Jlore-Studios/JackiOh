//! Migration runner. Applies every file in `crates/server/migrations` in lexical order over
//! DATABASE_URL and records what it applied in `app.migrations`, so bring-up is one command against
//! a fresh Supabase project (docs/architecture.md, step 4 of the bring-up checklist).
//!
//! Not the Supabase CLI: `supabase db push` reads only `supabase/migrations/<timestamp>_<name>.sql`, and
//! the canonical SQL lives at `crates/server/migrations/` (docs/architecture.md has the CLI variant).
//!
//! The files are compiled into the binary with `include_str!` (SURFACE §11.3), so the Docker image
//! needs no migrations directory at run time. `tests/store/migrations_pinned.rs` proves that every
//! `.sql` file in the directory is in [`MIGRATIONS`] and that none of them changed.
//!
//! A boot with nothing pending (every wake from sleep, the image's `release`) costs one transaction,
//! the one that ensures the ledger and reads it, not a locked transaction per file (#2926).

use anyhow::{anyhow, bail};
use sqlx::{Connection, PgConnection, Postgres, Transaction};

/// Every migration, `(filename, contents)`, in lexical order of the filename. A new migration adds
/// its line here and its checksum to `tests/store/migrations_pinned.rs`; that test fails on a file
/// in the directory that this list does not name.
pub const MIGRATIONS: &[(&str, &str)] = &[
    (
        "0001_profiles_and_invites.sql",
        include_str!("../../migrations/0001_profiles_and_invites.sql"),
    ),
    (
        "0002_collection.sql",
        include_str!("../../migrations/0002_collection.sql"),
    ),
    (
        "0003_loadouts.sql",
        include_str!("../../migrations/0003_loadouts.sql"),
    ),
    (
        "0004_matches.sql",
        include_str!("../../migrations/0004_matches.sql"),
    ),
    (
        "0005_service_role_reads_auth_users.sql",
        include_str!("../../migrations/0005_service_role_reads_auth_users.sql"),
    ),
    (
        "0006_redeem_ip_lock.sql",
        include_str!("../../migrations/0006_redeem_ip_lock.sql"),
    ),
    (
        "0007_decks_and_trios.sql",
        include_str!("../../migrations/0007_decks_and_trios.sql"),
    ),
    (
        "0008_queue_modes.sql",
        include_str!("../../migrations/0008_queue_modes.sql"),
    ),
    (
        "0009_series.sql",
        include_str!("../../migrations/0009_series.sql"),
    ),
    (
        "0010_jlockeed_tag.sql",
        include_str!("../../migrations/0010_jlockeed_tag.sql"),
    ),
    (
        "0011_tutorial_progress.sql",
        include_str!("../../migrations/0011_tutorial_progress.sql"),
    ),
    (
        "0012_account_deletion.sql",
        include_str!("../../migrations/0012_account_deletion.sql"),
    ),
    (
        "0013_retention_purge.sql",
        include_str!("../../migrations/0013_retention_purge.sql"),
    ),
    (
        "0014_game_records.sql",
        include_str!("../../migrations/0014_game_records.sql"),
    ),
    (
        "0015_classic_sets_tags.sql",
        include_str!("../../migrations/0015_classic_sets_tags.sql"),
    ),
    (
        "0016_catalog_growth_grants.sql",
        include_str!("../../migrations/0016_catalog_growth_grants.sql"),
    ),
    (
        "0017_last_boards.sql",
        include_str!("../../migrations/0017_last_boards.sql"),
    ),
    (
        "0018_player_settings.sql",
        include_str!("../../migrations/0018_player_settings.sql"),
    ),
    (
        "0019_hero_portraits.sql",
        include_str!("../../migrations/0019_hero_portraits.sql"),
    ),
    (
        "0020_plague_tag.sql",
        include_str!("../../migrations/0020_plague_tag.sql"),
    ),
    (
        "0021_player_stats.sql",
        include_str!("../../migrations/0021_player_stats.sql"),
    ),
    (
        "0022_ranked_ladder.sql",
        include_str!("../../migrations/0022_ranked_ladder.sql"),
    ),
    (
        "0023_rematch.sql",
        include_str!("../../migrations/0023_rematch.sql"),
    ),
    (
        "0024_glitch_boards.sql",
        include_str!("../../migrations/0024_glitch_boards.sql"),
    ),
    (
        "0025_patch_retcon.sql",
        include_str!("../../migrations/0025_patch_retcon.sql"),
    ),
    (
        "0026_catalyst_prime_acclaimed_tags.sql",
        include_str!("../../migrations/0026_catalyst_prime_acclaimed_tags.sql"),
    ),
    (
        "0027_lean_newest.sql",
        include_str!("../../migrations/0027_lean_newest.sql"),
    ),
    (
        "0028_usernames.sql",
        include_str!("../../migrations/0028_usernames.sql"),
    ),
    (
        "0029_play_telemetry.sql",
        include_str!("../../migrations/0029_play_telemetry.sql"),
    ),
    (
        "0030_meditative_set.sql",
        include_str!("../../migrations/0030_meditative_set.sql"),
    ),
    (
        "0031_meditative_endings.sql",
        include_str!("../../migrations/0031_meditative_endings.sql"),
    ),
    (
        "0032_ladder_bots.sql",
        include_str!("../../migrations/0032_ladder_bots.sql"),
    ),
    (
        "0033_bot_trios.sql",
        include_str!("../../migrations/0033_bot_trios.sql"),
    ),
    (
        "0034_account_consent.sql",
        include_str!("../../migrations/0034_account_consent.sql"),
    ),
    (
        "0035_replay_final_hash.sql",
        include_str!("../../migrations/0035_replay_final_hash.sql"),
    ),
    (
        "0036_lean_set.sql",
        include_str!("../../migrations/0036_lean_set.sql"),
    ),
    (
        "0037_custom_cards.sql",
        include_str!("../../migrations/0037_custom_cards.sql"),
    ),
    (
        "0038_social.sql",
        include_str!("../../migrations/0038_social.sql"),
    ),
    ("0039_duos.sql", include_str!("../../migrations/0039_duos.sql")),
    (
        "0040_moderation_switch_grant.sql",
        include_str!("../../migrations/0040_moderation_switch_grant.sql"),
    ),
    (
        "0041_card_totals.sql",
        include_str!("../../migrations/0041_card_totals.sql"),
    ),
    (
        "0042_match_checkpoints.sql",
        include_str!("../../migrations/0042_match_checkpoints.sql"),
    ),
    (
        "0043_meditative_plus_set.sql",
        include_str!("../../migrations/0043_meditative_plus_set.sql"),
    ),
    (
        "0044_deck_cosmetics.sql",
        include_str!("../../migrations/0044_deck_cosmetics.sql"),
    ),
    (
        "0045_economy.sql",
        include_str!("../../migrations/0045_economy.sql"),
    ),
    (
        "0046_dev_accounts.sql",
        include_str!("../../migrations/0046_dev_accounts.sql"),
    ),
    (
        "0047_practice_seeds.sql",
        include_str!("../../migrations/0047_practice_seeds.sql"),
    ),
    (
        "0048_game_record_builds.sql",
        include_str!("../../migrations/0048_game_record_builds.sql"),
    ),
    (
        "0049_version_retcon.sql",
        include_str!("../../migrations/0049_version_retcon.sql"),
    ),
    (
        "0050_going_live.sql",
        include_str!("../../migrations/0050_going_live.sql"),
    ),
    (
        "0051_duos_seats_set_null.sql",
        include_str!("../../migrations/0051_duos_seats_set_null.sql"),
    ),
    (
        "0052_bot_rating_generation.sql",
        include_str!("../../migrations/0052_bot_rating_generation.sql"),
    ),
    (
        "0053_bot_grind.sql",
        include_str!("../../migrations/0053_bot_grind.sql"),
    ),
    (
        "0054_seat_epoch.sql",
        include_str!("../../migrations/0054_seat_epoch.sql"),
    ),
    (
        "0055_deck_size_25.sql",
        include_str!("../../migrations/0055_deck_size_25.sql"),
    ),
    (
        "0056_foreign_key_indexes.sql",
        include_str!("../../migrations/0056_foreign_key_indexes.sql"),
    ),
    (
        "0057_portrait_cosmetics.sql",
        include_str!("../../migrations/0057_portrait_cosmetics.sql"),
    ),
    (
        "0058_terminus_quest_otherworldly_other_origins_jelly_bean_tags.sql",
        include_str!("../../migrations/0058_terminus_quest_otherworldly_other_origins_jelly_bean_tags.sql"),
    ),
    (
        "0059_voted_out_and_fled.sql",
        include_str!("../../migrations/0059_voted_out_and_fled.sql"),
    ),
    (
        "0060_game_record_batches.sql",
        include_str!("../../migrations/0060_game_record_batches.sql"),
    ),
    (
        "0061_cosmetic_loadouts.sql",
        include_str!("../../migrations/0061_cosmetic_loadouts.sql"),
    ),
    (
        "0062_queue_readout_indexes.sql",
        include_str!("../../migrations/0062_queue_readout_indexes.sql"),
    ),
    (
        "0063_game_totals.sql",
        include_str!("../../migrations/0063_game_totals.sql"),
    ),
    (
        "0064_season_ranks_ladder_index.sql",
        include_str!("../../migrations/0064_season_ranks_ladder_index.sql"),
    ),
    (
        "0065_stinkyscape_set.sql",
        include_str!("../../migrations/0065_stinkyscape_set.sql"),
    ),
    (
        "0066_deck_versions.sql",
        include_str!("../../migrations/0066_deck_versions.sql"),
    ),
    (
        "0067_idempotency_keys.sql",
        include_str!("../../migrations/0067_idempotency_keys.sql"),
    ),
    (
        "0068_v0_5_retcon.sql",
        include_str!("../../migrations/0068_v0_5_retcon.sql"),
    ),
    (
        "0069_legacy_tag.sql",
        include_str!("../../migrations/0069_legacy_tag.sql"),
    ),
    (
        "0070_resource_and_faction_tags.sql",
        include_str!("../../migrations/0070_resource_and_faction_tags.sql"),
    ),
    (
        "0071_practice_settles.sql",
        include_str!("../../migrations/0071_practice_settles.sql"),
    ),
    (
        "0072_full_art_tiers.sql",
        include_str!("../../migrations/0072_full_art_tiers.sql"),
    ),
    (
        "0073_drop_watching_setting.sql",
        include_str!("../../migrations/0073_drop_watching_setting.sql"),
    ),
    (
        "0074_jlorious_card_back.sql",
        include_str!("../../migrations/0074_jlorious_card_back.sql"),
    ),
    (
        "0075_animated_art.sql",
        include_str!("../../migrations/0075_animated_art.sql"),
    ),
    (
        "0076_constructed_and_random_ladders.sql",
        include_str!("../../migrations/0076_constructed_and_random_ladders.sql"),
    ),
    (
        "0077_news_claims.sql",
        include_str!("../../migrations/0077_news_claims.sql"),
    ),
    (
        "0078_practice_claim_counts.sql",
        include_str!("../../migrations/0078_practice_claim_counts.sql"),
    ),
    (
        "0079_card_versions.sql",
        include_str!("../../migrations/0079_card_versions.sql"),
    ),
    (
        "0080_dev_dashboard.sql",
        include_str!("../../migrations/0080_dev_dashboard.sql"),
    ),
    (
        "0081_card_proficiency.sql",
        include_str!("../../migrations/0081_card_proficiency.sql"),
    ),
    (
        "0082_drop_custom_cards.sql",
        include_str!("../../migrations/0082_drop_custom_cards.sql"),
    ),
    (
        "0083_starship_tag.sql",
        include_str!("../../migrations/0083_starship_tag.sql"),
    ),
    (
        "0084_variant_levels.sql",
        include_str!("../../migrations/0084_variant_levels.sql"),
    ),
    (
        "0085_match_win_rates.sql",
        include_str!("../../migrations/0085_match_win_rates.sql"),
    ),
    (
        "0086_fleet_track.sql",
        include_str!("../../migrations/0086_fleet_track.sql"),
    ),
    (
        "0087_v0_5_13_retcon.sql",
        include_str!("../../migrations/0087_v0_5_13_retcon.sql"),
    ),
    (
        "0088_stinkyscape_plus_tags.sql",
        include_str!("../../migrations/0088_stinkyscape_plus_tags.sql"),
    ),
    (
        "0089_daily_games.sql",
        include_str!("../../migrations/0089_daily_games.sql"),
    ),
    (
        "0090_lobbies.sql",
        include_str!("../../migrations/0090_lobbies.sql"),
    ),
    (
        "0091_two_v_two.sql",
        include_str!("../../migrations/0091_two_v_two.sql"),
    ),
    (
        "0092_daily_email_days.sql",
        include_str!("../../migrations/0092_daily_email_days.sql"),
    ),
    (
        "0093_notifications.sql",
        include_str!("../../migrations/0093_notifications.sql"),
    ),
    (
        "0094_revoke_on_profile_activated.sql",
        include_str!("../../migrations/0094_revoke_on_profile_activated.sql"),
    ),
    (
        "0095_no_global_redemption_breaker.sql",
        include_str!("../../migrations/0095_no_global_redemption_breaker.sql"),
    ),
    (
        "0096_moderation_audit.sql",
        include_str!("../../migrations/0096_moderation_audit.sql"),
    ),
    (
        "0097_duos_match_checkpoints.sql",
        include_str!("../../migrations/0097_duos_match_checkpoints.sql"),
    ),
    (
        "0098_stats_and_daily_pay_indexes.sql",
        include_str!("../../migrations/0098_stats_and_daily_pay_indexes.sql"),
    ),
    (
        "0099_infinite_assault_tags.sql",
        include_str!("../../migrations/0099_infinite_assault_tags.sql"),
    ),
    (
        "0100_daily_seats_set_null.sql",
        include_str!("../../migrations/0100_daily_seats_set_null.sql"),
    ),
    (
        "0101_slow_read_indexes.sql",
        include_str!("../../migrations/0101_slow_read_indexes.sql"),
    ),
    (
        "0102_felinors_vs_humans_tags.sql",
        include_str!("../../migrations/0102_felinors_vs_humans_tags.sql"),
    ),
    (
        "0103_losecon_tag.sql",
        include_str!("../../migrations/0103_losecon_tag.sql"),
    ),
    (
        "0104_cards_tags_open.sql",
        include_str!("../../migrations/0104_cards_tags_open.sql"),
    ),
    (
        "0105_stats_answers.sql",
        include_str!("../../migrations/0105_stats_answers.sql"),
    ),
    (
        "0106_card_tallies.sql",
        include_str!("../../migrations/0106_card_tallies.sql"),
    ),
    (
        "0107_card_rollups.sql",
        include_str!("../../migrations/0107_card_rollups.sql"),
    ),
];

/// One advisory lock id for the whole runner, so two deploys cannot interleave migrations. It is
/// taken with `pg_advisory_xact_lock` inside each transaction, never as a session lock: behind a
/// transaction-mode pooler a session lock stays held on whichever pooled backend took it, so the next
/// deploy's lock could wait forever and the server never boot (the image's `release` runs this runner
/// on every boot of its container).
pub const LOCK_ID: i64 = 0x6a61636b; // "jack"

/// The ledger, created (if missing) under the lock before any file runs. `comment on` re-runs every
/// time, so an older database's table comment is brought up to date.
pub const LEDGER: &str = "
create schema if not exists app;
create table if not exists app.migrations (
  filename   text primary key,
  applied_at timestamptz not null default now(),
  checksum   text not null
);
comment on table app.migrations is
  'Which files in crates/server/migrations have been applied. Written by crates/server/src/db/migrate.rs.';
";

/// Files rewritten after some database had applied them, each with the checksums of its earlier versions.
/// A database that applied an earlier version keeps it (the ledger is not rewritten); any other edit to an
/// applied file is still refused. Add an entry only when the earlier version can stay where it was applied
/// and the new one is what every database that has not applied it needs.
///
/// 0013_retention_purge.sql: its first version's `set jackioh.retention_purge` clause on
/// app.purge_expired_rows needs a superuser since Postgres 15, so it failed on Supabase.
/// 0068_v0_5_retcon.sql (R2532000): its first version's PL/pgSQL call per renamed record id ran for
/// minutes, past Render's `release` boot window. Where applied, 0013 works as written and 0068's renames
/// are the same.
/// 0037_custom_cards.sql (#3095): its first version's comments cited three of the custom cards'
/// rulings, whose notes go with their removal, and `cargo jackioh spec check` refuses a citation with
/// no note. Only comments changed (`comment on` texts among them), so what the file does is
/// the same, and 0082 drops what it made.
pub const REWRITTEN: &[(&str, &[&str])] = &[
    ("0013_retention_purge.sql", &["16b93e4d"]),
    ("0037_custom_cards.sql", &["f1bfd2c3"]),
    ("0068_v0_5_retcon.sql", &["5827754e"]),
];

/// The earlier checksums a database may hold for `filename`.
pub fn rewritten(filename: &str) -> &'static [&'static str] {
    REWRITTEN
        .iter()
        .find(|(name, _)| *name == filename)
        .map(|(_, earlier)| *earlier)
        .unwrap_or(&[])
}

/// Whether a ledger row's `previous` checksum stands for `filename`, whose text now sums to `sum`:
/// its own, or one of its `rewritten` earlier versions.
fn accepted(filename: &str, previous: &str, sum: &str) -> bool {
    previous == sum || rewritten(filename).contains(&previous)
}

/// FNV-1a, so a changed file that was already applied is reported instead of silently skipped.
/// Over the UTF-16 code units of the text, as 8 lower-case hex digits: the same function as the
/// state hash's (SURFACE §5.2), so every checksum an existing ledger holds matches.
pub fn checksum(text: &str) -> String {
    jackioh_engine::replay::fnv1a32_utf16(text)
}

/// The `.sql` files, sorted by name.
fn list_migrations() -> Vec<(&'static str, &'static str)> {
    let mut entries: Vec<(&'static str, &'static str)> = MIGRATIONS
        .iter()
        .copied()
        .filter(|(name, _)| name.ends_with(".sql"))
        .collect();
    entries.sort_by(|a, b| a.0.cmp(b.0));
    entries
}

/// Whether `ledger` (every `(filename, checksum)` row of `app.migrations`) holds each listed
/// migration with an `accepted` checksum: nothing pending, nothing edited. Rows for files this binary
/// does not list are ignored, as the per-file loop ignores them.
pub fn fully_applied(ledger: &[(String, String)]) -> bool {
    list_migrations().into_iter().all(|(filename, sql)| {
        ledger
            .iter()
            .find(|(name, _)| name == filename)
            .is_some_and(|(_, previous)| accepted(filename, previous, &checksum(sql)))
    })
}

/// The message of a database error without sqlx's "error returned from database: " prefix; any
/// other error as it displays.
fn error_message(error: &sqlx::Error) -> String {
    match error {
        sqlx::Error::Database(db) => db.message().to_string(),
        other => other.to_string(),
    }
}

/// One transaction under the lock. The caller commits it; a `?` that leaves before the commit drops
/// the transaction, and sqlx rolls a dropped transaction back.
async fn locked(client: &mut PgConnection) -> anyhow::Result<Transaction<'_, Postgres>> {
    let mut tx = client.begin().await.map_err(|e| anyhow!(error_message(&e)))?;
    sqlx::query("select pg_advisory_xact_lock($1)")
        .bind(LOCK_ID)
        .execute(&mut *tx)
        .await
        .map_err(|e| anyhow!(error_message(&e)))?;
    Ok(tx)
}

/// Apply every pending migration over `connection_string`; answers the files it applied, in order.
pub async fn migrate(connection_string: &str) -> anyhow::Result<Vec<String>> {
    let mut client = PgConnection::connect(connection_string)
        .await
        .map_err(|e| anyhow!(error_message(&e)))?;
    let mut applied: Vec<String> = Vec::new();

    let result = run_migrations(&mut client, &mut applied).await;
    // The connection closes whether or not a file failed.
    let _ = client.close().await;
    result?;

    Ok(applied)
}

/// The ledger, read in the same locked transaction, then, only when a file is pending or edited, one locked
/// transaction per file.
async fn run_migrations(client: &mut PgConnection, applied: &mut Vec<String>) -> anyhow::Result<()> {
    // The fast path (#2926): a boot with nothing new (every wake from sleep) reads the ledger once, in the
    // transaction that ensures it, instead of taking the lock again for each of the files. With the lock
    // held no other runner is applying a file, and a file's ledger row is inserted in the transaction that
    // runs its SQL, so a file in this read has landed. One that is not (pending), or whose checksum
    // differs (edited), falls through to the loop below, which applies it or raises the error: it stays
    // the only path that applies anything. The read is inside the transaction because a lone statement
    // over sqlx's prepared protocol commits twice, and a wake's cost is round trips.
    let ledger: Vec<(String, String)> = {
        let mut tx = locked(client).await?;
        sqlx::raw_sql(LEDGER)
            .execute(&mut *tx)
            .await
            .map_err(|e| anyhow!(error_message(&e)))?;
        let ledger = sqlx::query_as("select filename, checksum from app.migrations")
            .fetch_all(&mut *tx)
            .await
            .map_err(|e| anyhow!(error_message(&e)))?;
        tx.commit().await.map_err(|e| anyhow!(error_message(&e)))?;
        ledger
    };
    if fully_applied(&ledger) {
        return Ok(());
    }

    for (filename, sql) in list_migrations() {
        let sum = checksum(sql);

        // One transaction per file: a migration either lands whole or not at all. The ledger is
        // read under the lock, so a runner that waited on another sees what that one applied.
        let mut tx = locked(client).await?;
        let previous: Option<String> =
            sqlx::query_scalar("select checksum from app.migrations where filename = $1")
                .bind(filename)
                .fetch_optional(&mut *tx)
                .await
                .map_err(|e| anyhow!(error_message(&e)))?;
        if let Some(previous) = previous {
            if !accepted(filename, &previous, &sum) {
                bail!(
                    "{filename} was already applied but its contents changed ({previous} -> {sum}). \
                     Migrations are append-only: add a new file instead of editing this one."
                );
            }
            tx.commit().await.map_err(|e| anyhow!(error_message(&e)))?;
            continue;
        }
        if let Err(error) = sqlx::raw_sql(sql).execute(&mut *tx).await {
            bail!("{filename} failed: {}", error_message(&error));
        }
        sqlx::query("insert into app.migrations (filename, checksum) values ($1, $2)")
            .bind(filename)
            .bind(&sum)
            .execute(&mut *tx)
            .await
            .map_err(|e| anyhow!(error_message(&e)))?;
        tx.commit().await.map_err(|e| anyhow!(error_message(&e)))?;

        applied.push(filename.to_string());
    }
    Ok(())
}

/// `jackioh-server migrate`, and the first step of `release`. The arguments are unused.
pub async fn run(_args: Vec<String>) -> anyhow::Result<()> {
    let connection_string = std::env::var("DATABASE_URL").unwrap_or_default();
    if connection_string.is_empty() {
        bail!(
            "DATABASE_URL is not set. Supabase dashboard -> Project Settings -> Database -> \
             Connection string -> URI (or the local value printed by `supabase start`)."
        );
    }

    let applied = migrate(&connection_string).await?;
    if applied.is_empty() {
        println!("migrate: nothing to do, the database is up to date");
        return Ok(());
    }
    for filename in &applied {
        println!("migrate: applied {filename}");
    }
    Ok(())
}
