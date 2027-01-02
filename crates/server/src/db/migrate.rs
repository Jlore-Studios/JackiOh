//! Migration runner: applies `crates/server/migrations` in lexical order over DATABASE_URL, recording each
//! file in `app.migrations` (docs/architecture.md, bring-up step 4); not `supabase db push`, which reads
//! only `supabase/migrations/`. The files are compiled in (`include_str!`, SURFACE §11.3), and
//! `tests/store/migrations_pinned.rs` proves each is in [`MIGRATIONS`] and unchanged.

use std::borrow::Cow;

use anyhow::{anyhow, bail};
use sqlx::postgres::PgConnectOptions;
use sqlx::{AssertSqlSafe, Connection, PgConnection, Postgres, Transaction};

use crate::db::kind::{self, AMPLIFY_FIRST, AMPLIFY_FIRST_NAME, DATABASE_KIND, DatabaseKind};
use crate::db::token;
use crate::seal::{self, EngineKeys, KeyId, sealed_key_id};

/// Every migration, `(filename, contents)`, sorted. A new one also adds its checksum to
/// `tests/store/migrations_pinned.rs`.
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
    (
        "0108_run_daily.sql",
        include_str!("../../migrations/0108_run_daily.sql"),
    ),
    (
        "0109_sealed_engine_secrets.sql",
        include_str!("../../migrations/0109_sealed_engine_secrets.sql"),
    ),
    (
        "0110_drop_plain_engine_secrets.sql",
        include_str!("../../migrations/0110_drop_plain_engine_secrets.sql"),
    ),
    (
        "0111_admin_daily.sql",
        include_str!("../../migrations/0111_admin_daily.sql"),
    ),
    (
        "0112_players_search_trgm.sql",
        include_str!("../../migrations/0112_players_search_trgm.sql"),
    ),
    (
        "0113_formats.sql",
        include_str!("../../migrations/0113_formats.sql"),
    ),
    (
        "0114_admin_player_search.sql",
        include_str!("../../migrations/0114_admin_player_search.sql"),
    ),
    (
        "0115_notifications_lobby_invite_idx.sql",
        include_str!("../../migrations/0115_notifications_lobby_invite_idx.sql"),
    ),
    (
        "0116_quest_replaces_index.sql",
        include_str!("../../migrations/0116_quest_replaces_index.sql"),
    ),
    (
        "0117_bot_tokens.sql",
        include_str!("../../migrations/0117_bot_tokens.sql"),
    ),
    (
        "0118_bot_conduct.sql",
        include_str!("../../migrations/0118_bot_conduct.sql"),
    ),
    (
        "0119_bot_standing.sql",
        include_str!("../../migrations/0119_bot_standing.sql"),
    ),
    (
        "0120_bot_arena.sql",
        include_str!("../../migrations/0120_bot_arena.sql"),
    ),
    (
        "0121_bot_people.sql",
        include_str!("../../migrations/0121_bot_people.sql"),
    ),
    (
        "0122_drop_dev_stats.sql",
        include_str!("../../migrations/0122_drop_dev_stats.sql"),
    ),
    (
        "0123_bot_arena_ticket_catalog.sql",
        include_str!("../../migrations/0123_bot_arena_ticket_catalog.sql"),
    ),
    (
        "0124_puzzles.sql",
        include_str!("../../migrations/0124_puzzles.sql"),
    ),
    (
        "0125_daily_puzzle_replacement.sql",
        include_str!("../../migrations/0125_daily_puzzle_replacement.sql"),
    ),
    (
        "0126_rush_runs.sql",
        include_str!("../../migrations/0126_rush_runs.sql"),
    ),
    (
        "0127_rush_battles.sql",
        include_str!("../../migrations/0127_rush_battles.sql"),
    ),
    (
        "0128_token_seats_ai.sql",
        include_str!("../../migrations/0128_token_seats_ai.sql"),
    ),
    (
        "0129_puzzle_boards.sql",
        include_str!("../../migrations/0129_puzzle_boards.sql"),
    ),
    (
        "0130_puzzle_log_retention.sql",
        include_str!("../../migrations/0130_puzzle_log_retention.sql"),
    ),
    (
        "0131_retire_old_hard_puzzles.sql",
        include_str!("../../migrations/0131_retire_old_hard_puzzles.sql"),
    ),
    (
        "0132_battlegrounds.sql",
        include_str!("../../migrations/0132_battlegrounds.sql"),
    ),
    (
        "0133_battlegrounds_lobbies.sql",
        include_str!("../../migrations/0133_battlegrounds_lobbies.sql"),
    ),
    (
        "0134_redeem_ip_counts_failures.sql",
        include_str!("../../migrations/0134_redeem_ip_counts_failures.sql"),
    ),
    (
        "0135_practice_answers.sql",
        include_str!("../../migrations/0135_practice_answers.sql"),
    ),
    (
        "0136_username_number_locks.sql",
        include_str!("../../migrations/0136_username_number_locks.sql"),
    ),
    (
        "0137_battlegrounds_ranked.sql",
        include_str!("../../migrations/0137_battlegrounds_ranked.sql"),
    ),
    (
        "0138_retire_short_puzzles.sql",
        include_str!("../../migrations/0138_retire_short_puzzles.sql"),
    ),
    (
        "0139_battlegrounds_stats.sql",
        include_str!("../../migrations/0139_battlegrounds_stats.sql"),
    ),
    (
        "0140_synthetic_accounts.sql",
        include_str!("../../migrations/0140_synthetic_accounts.sql"),
    ),
    (
        "0141_retire_repeating_puzzles.sql",
        include_str!("../../migrations/0141_retire_repeating_puzzles.sql"),
    ),
    (
        "0142_profile_faces.sql",
        include_str!("../../migrations/0142_profile_faces.sql"),
    ),
    (
        "0143_battlegrounds_loadouts.sql",
        include_str!("../../migrations/0143_battlegrounds_loadouts.sql"),
    ),
    (
        "0144_shop_reason.sql",
        include_str!("../../migrations/0144_shop_reason.sql"),
    ),
    (
        "0145_cosmetic_favorites.sql",
        include_str!("../../migrations/0145_cosmetic_favorites.sql"),
    ),
    (
        "0146_jlore_accounts.sql",
        include_str!("../../migrations/0146_jlore_accounts.sql"),
    ),
    (
        "0147_jlore_jlards.sql",
        include_str!("../../migrations/0147_jlore_jlards.sql"),
    ),
    (
        "0148_device_accounts.sql",
        include_str!("../../migrations/0148_device_accounts.sql"),
    ),
    (
        "0149_guest_places.sql",
        include_str!("../../migrations/0149_guest_places.sql"),
    ),
    (
        "0150_kept_bans.sql",
        include_str!("../../migrations/0150_kept_bans.sql"),
    ),
    (
        "0151_activation_without_codes.sql",
        include_str!("../../migrations/0151_activation_without_codes.sql"),
    ),
    (
        "0152_kept_bans_unban.sql",
        include_str!("../../migrations/0152_kept_bans_unban.sql"),
    ),
    (
        "0153_battlegrounds_unranked.sql",
        include_str!("../../migrations/0153_battlegrounds_unranked.sql"),
    ),
    (
        "0154_battlegrounds_puzzles.sql",
        include_str!("../../migrations/0154_battlegrounds_puzzles.sql"),
    ),
    (
        "0155_uncounted_games.sql",
        include_str!("../../migrations/0155_uncounted_games.sql"),
    ),
    (
        "0156_battlegrounds_puzzle_hall.sql",
        include_str!("../../migrations/0156_battlegrounds_puzzle_hall.sql"),
    ),
];

/// The runner's advisory lock, so two deploys cannot interleave. Taken per transaction, never per session:
/// behind a transaction-mode pooler a session lock stays on its backend, and the next boot (the image's
/// `release` runs this runner on every boot) could hang.
pub const LOCK_ID: i64 = 0x6a61636b; // "jack"

/// The ledger, ensured under the lock before any file runs; `comment on` re-runs to update older ones.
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

/// Files rewritten after some database applied them, with the earlier versions' checksums, which an
/// applied database keeps; any other edit to an applied file is refused. Only for a rewrite the applied
/// databases can do without: 0013's first `set` clause needs a superuser since Postgres 15 (it failed on
/// Supabase); 0068's (R2532000) per-id PL/pgSQL call ran past Render's `release` window; 0037's (#3095)
/// comments, only, cited rulings whose notes were removed, which `cargo jackioh spec check` refuses.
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

/// Whether a ledger row's `previous` sum stands for `filename`: its current `sum`, or a `rewritten` one.
fn accepted(filename: &str, previous: &str, sum: &str) -> bool {
    previous == sum || rewritten(filename).contains(&previous)
}

/// FNV-1a, so an edited applied file is reported: over UTF-16 code units, as 8 lower-case hex digits, the
/// state hash's function (SURFACE §5.2), which every existing ledger holds.
pub fn checksum(text: &str) -> String {
    jackioh_engine::replay::fnv1a32_utf16(text)
}

/// The `.sql` files `kind` gets, sorted by name: on Amplify, `AMPLIFY_FIRST` before the rest (#9323).
fn list_migrations(kind: DatabaseKind) -> Vec<(&'static str, &'static str)> {
    let mut entries: Vec<(&'static str, &'static str)> = MIGRATIONS
        .iter()
        .copied()
        .filter(|(name, _)| name.ends_with(".sql"))
        .collect();
    if kind == DatabaseKind::Amplify {
        entries.push((AMPLIFY_FIRST_NAME, AMPLIFY_FIRST));
    }
    entries.sort_by(|a, b| a.0.cmp(b.0));
    entries
}

/// Whether `ledger` holds every listed migration with an `accepted` sum; rows for unlisted files are
/// ignored, as the loop ignores them.
pub fn fully_applied(kind: DatabaseKind, ledger: &[(String, String)]) -> bool {
    list_migrations(kind).into_iter().all(|(filename, sql)| {
        ledger
            .iter()
            .find(|(name, _)| name == filename)
            .is_some_and(|(_, previous)| accepted(filename, previous, &checksum(sql)))
    })
}

/// A database error's message without sqlx's prefix; any other error as it displays.
pub(super) fn error_message(error: &sqlx::Error) -> String {
    match error {
        sqlx::Error::Database(db) => db.message().to_string(),
        other => other.to_string(),
    }
}

/// One transaction under the lock; dropped uncommitted (a `?`), sqlx rolls it back.
async fn locked(client: &mut PgConnection) -> anyhow::Result<Transaction<'_, Postgres>> {
    let mut tx = client.begin().await.map_err(|e| anyhow!(error_message(&e)))?;
    sqlx::query("select pg_advisory_xact_lock($1)")
        .bind(LOCK_ID)
        .execute(&mut *tx)
        .await
        .map_err(|e| anyhow!(error_message(&e)))?;
    Ok(tx)
}

// #5717: a game's seed and checkpoints, sealed at rest (`seal.rs`)

/// R5717002: in this file's transaction and before its statements, the runner seals every plain value into
/// 0109's columns (`seal_plain_rows`); the file then drops the plain columns.
pub const SEAL_BEFORE: &str = "0110_drop_plain_engine_secrets.sql";

struct Sealed {
    table: &'static str,
    id: &'static str,
    column: &'static str,
    aad: &'static str,
}

/// As named once 0110 has run.
const SEALED: [Sealed; 4] = [
    Sealed {
        table: "public.matches",
        id: "id",
        column: "seed",
        aad: seal::MATCH_SEED,
    },
    Sealed {
        table: "public.duos_matches",
        id: "id",
        column: "seed",
        aad: seal::DUOS_MATCH_SEED,
    },
    Sealed {
        table: "public.match_checkpoints",
        id: "match_id",
        column: "body",
        aad: seal::MATCH_CHECKPOINT,
    },
    Sealed {
        table: "public.duos_match_checkpoints",
        id: "match_id",
        column: "body",
        aad: seal::DUOS_MATCH_CHECKPOINT,
    },
];

/// Sealed from its first row, in a table 0110 does not know.
const SEALED_SINCE: [Sealed; 1] = [Sealed {
    table: "public.battlegrounds_games",
    id: "id",
    column: "state",
    aad: seal::BATTLEGROUNDS_STATE,
}];

/// R9324002: in a table only Amplify's first file makes.
const SEALED_ON_AMPLIFY: [Sealed; 1] = [Sealed {
    table: "app.second_factors",
    id: "user_id",
    column: "secret",
    aad: seal::SECOND_FACTOR_SECRET,
}];

async fn sql_rows(
    tx: &mut Transaction<'_, Postgres>,
    sql: String,
    key: Option<&[u8]>,
) -> anyhow::Result<Vec<(String, Vec<u8>)>> {
    sqlx::query_as(AssertSqlSafe(sql))
        .bind(key)
        .fetch_all(&mut **tx)
        .await
        .map_err(|e| anyhow!(error_message(&e)))
}

/// R5717002: fills 0109's columns; needs the key only when a row is there to seal.
pub async fn seal_plain_rows(tx: &mut Transaction<'_, Postgres>, keys: &EngineKeys) -> anyhow::Result<()> {
    // A write between the read and the seal would be lost: writers wait the few ms until 0110 commits.
    lock_sealed(tx, &SEALED.map(|place| place.table).join(", ")).await?;
    for place in &SEALED {
        let (table, id, plain) = (place.table, place.id, place.column);
        let rows: Vec<(String, String)> = sqlx::query_as(AssertSqlSafe(format!(
            "select {id}::text, {plain} from {table} where {plain}_sealed is null"
        )))
        .fetch_all(&mut **tx)
        .await
        .map_err(|e| anyhow!(error_message(&e)))?;
        let mut ids = Vec::with_capacity(rows.len());
        let mut sealed = Vec::with_capacity(rows.len());
        for (match_id, value) in rows {
            sealed.push(
                keys.seal_text(place.aad, &match_id, &value)
                    .map_err(|e| anyhow!("{SEAL_BEFORE}: {e}"))?,
            );
            ids.push(match_id);
        }
        write_sealed(tx, place, &format!("{plain}_sealed"), &ids, &sealed).await?;
    }
    Ok(())
}

async fn write_sealed(
    tx: &mut Transaction<'_, Postgres>,
    place: &Sealed,
    column: &str,
    ids: &[String],
    sealed: &[Vec<u8>],
) -> anyhow::Result<()> {
    let (table, id) = (place.table, place.id);
    sqlx::query(AssertSqlSafe(format!(
        "update {table} t set {column} = u.sealed
           from unnest($1::uuid[], $2::bytea[]) as u(id, sealed)
          where t.{id} = u.id"
    )))
    .bind(ids)
    .bind(sealed)
    .execute(&mut **tx)
    .await
    .map_err(|e| anyhow!(error_message(&e)))?;
    Ok(())
}

async fn lock_sealed(tx: &mut Transaction<'_, Postgres>, tables: &str) -> anyhow::Result<()> {
    sqlx::raw_sql(AssertSqlSafe(format!(
        "lock table {tables} in share row exclusive mode"
    )))
    .execute(&mut **tx)
    .await
    .map_err(|e| anyhow!(error_message(&e)))?;
    Ok(())
}

fn hex(id: &[u8]) -> String {
    id.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// R5717001, every boot: refuses a value under a key not held, then re-seals what an old key sealed.
pub async fn check_sealing_keys(
    tx: &mut Transaction<'_, Postgres>,
    kind: DatabaseKind,
    keys: &EngineKeys,
) -> anyhow::Result<()> {
    let current = keys.current_id();
    let on_amplify: &[Sealed] = match kind {
        DatabaseKind::Supabase => &[],
        DatabaseKind::Amplify => &SEALED_ON_AMPLIFY,
    };
    for place in SEALED.iter().chain(&SEALED_SINCE).chain(on_amplify) {
        let (table, id, column) = (place.table, place.id, place.column);
        let named: Vec<Vec<u8>> = sqlx::query_scalar(AssertSqlSafe(format!(
            "select distinct substring({column} from 1 for {width}) from {table} where length({column}) > 0",
            width = crate::config::SEALED_KEY_ID_BYTES
        )))
        .fetch_all(&mut **tx)
        .await
        .map_err(|e| anyhow!(error_message(&e)))?;
        let named: Vec<KeyId> = named.iter().filter_map(|prefix| sealed_key_id(prefix)).collect();
        if let Some(missing) = named.iter().find(|named| !keys.holds(named)) {
            bail!(
                "{table}.{column} holds values sealed under key {}, which neither ENGINE_SECRET_KEY nor ENGINE_SECRET_KEYS_OLD holds: put that key back (in ENGINE_SECRET_KEYS_OLD once it is not the current one) before this server starts (#5717)",
                hex(missing)
            );
        }
        if named.iter().all(|named| Some(*named) == current) {
            continue;
        }
        lock_sealed(tx, table).await?;
        let stale = sql_rows(
            tx,
            format!(
                "select {id}::text, {column} from {table}
                  where length({column}) > 0 and substring({column} from 1 for {width}) <> $1",
                width = crate::config::SEALED_KEY_ID_BYTES
            ),
            current.as_ref().map(|id| &id[..]),
        )
        .await?;
        let mut ids = Vec::with_capacity(stale.len());
        let mut sealed = Vec::with_capacity(stale.len());
        for (match_id, value) in stale {
            let plain = keys.open(place.aad, &match_id, &value).map_err(|e| anyhow!(e))?;
            sealed.push(keys.seal(place.aad, &match_id, &plain).map_err(|e| anyhow!(e))?);
            ids.push(match_id);
        }
        write_sealed(tx, place, column, &ids, &sealed).await?;
    }
    Ok(())
}

/// Applies every pending migration, then `check_sealing_keys`; answers the files applied, in order.
pub async fn migrate(connection_string: &str, keys: &EngineKeys) -> anyhow::Result<Vec<String>> {
    let options = token::connect_options(connection_string).await?;
    migrate_as(kind::current(), &options, keys).await
}

/// `migrate` on a database of either kind, whichever this process is on.
pub async fn migrate_as(
    kind: DatabaseKind,
    options: &PgConnectOptions,
    keys: &EngineKeys,
) -> anyhow::Result<Vec<String>> {
    let mut client = PgConnection::connect_with(options)
        .await
        .map_err(|e| anyhow!(error_message(&e)))?;
    let mut applied: Vec<String> = Vec::new();

    let result = run_migrations(&mut client, kind, keys, &mut applied).await;
    // Closes whether or not a file failed.
    let _ = client.close().await;
    result?;

    Ok(applied)
}

/// The ledger read in one locked transaction, then one per pending or edited file.
async fn run_migrations(
    client: &mut PgConnection,
    kind: DatabaseKind,
    keys: &EngineKeys,
    applied: &mut Vec<String>,
) -> anyhow::Result<()> {
    // Fast path: a boot with nothing new reads the ledger once. Under the lock no runner is mid-file, and
    // a file's row is inserted with its SQL, so a file in this read has landed; a pending or edited one
    // falls to the loop, the only path that applies. Read inside the transaction: a lone statement over
    // sqlx's prepared protocol commits twice, and a wake's cost is round trips.
    {
        let mut tx = locked(client).await?;
        sqlx::raw_sql(LEDGER)
            .execute(&mut *tx)
            .await
            .map_err(|e| anyhow!(error_message(&e)))?;
        let ledger: Vec<(String, String)> = sqlx::query_as("select filename, checksum from app.migrations")
            .fetch_all(&mut *tx)
            .await
            .map_err(|e| anyhow!(error_message(&e)))?;
        if fully_applied(kind, &ledger) {
            check_sealing_keys(&mut tx, kind, keys).await?;
            tx.commit().await.map_err(|e| anyhow!(error_message(&e)))?;
            return Ok(());
        }
        tx.commit().await.map_err(|e| anyhow!(error_message(&e)))?;
    }

    for (filename, sql) in list_migrations(kind) {
        // Of the file as written, so the ledger reads the same on both kinds.
        let sum = checksum(sql);

        // One transaction per file, so it lands whole or not at all. Reading the ledger under the lock
        // shows what a runner this one waited on applied.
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
        if filename == SEAL_BEFORE {
            seal_plain_rows(&mut tx, keys).await?;
        }
        // Amplify's own first file means Amplify's `auth`; every other means Supabase's.
        let text = if filename == AMPLIFY_FIRST_NAME {
            Cow::Borrowed(sql)
        } else {
            kind.sql(sql)
        };
        if let Err(error) = sqlx::raw_sql(AssertSqlSafe(text)).execute(&mut *tx).await {
            bail!("{filename} failed: {}", error_message(&error));
        }
        if kind == DatabaseKind::Amplify {
            sqlx::raw_sql(kind::AMPLIFY_REVOKES)
                .execute(&mut *tx)
                .await
                .map_err(|e| anyhow!("{filename}: the browser roles' grants: {}", error_message(&e)))?;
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
    let mut tx = locked(client).await?;
    check_sealing_keys(&mut tx, kind, keys).await?;
    tx.commit().await.map_err(|e| anyhow!(error_message(&e)))?;
    Ok(())
}

/// `jackioh-server migrate`, and the first step of `release`, with `ENGINE_SECRET_KEY` and
/// `ENGINE_SECRET_KEYS_OLD` (#5717). The arguments are unused.
pub async fn run(_args: Vec<String>) -> anyhow::Result<()> {
    let connection_string = crate::db::kind::database_url_from_env();
    if connection_string.is_empty() {
        bail!(
            "DATABASE_URL is not set. Supabase dashboard -> Project Settings -> Database -> \
             Connection string -> URI (or the local value printed by `supabase start`)."
        );
    }

    DatabaseKind::parse(std::env::var(DATABASE_KIND).ok().as_deref()).map_err(|e| anyhow!(e))?;

    let applied = migrate(&connection_string, &*crate::cli::engine_keys()?).await?;
    if applied.is_empty() {
        println!("migrate: nothing to do, the database is up to date");
        return Ok(());
    }
    for filename in &applied {
        println!("migrate: applied {filename}");
    }
    Ok(())
}
