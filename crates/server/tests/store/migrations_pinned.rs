//! Migrations are append-only (`src/db/migrate.rs`, #325, SURFACE §11.3).
//! Pins checksums of all migrations to prevent drift and ensure embedded runner sync.

use std::path::PathBuf;

use jackioh_server::db::migrate::{MIGRATIONS, REWRITTEN, checksum};

fn migrations_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("migrations")
}

/// Each migration's checksum (`checksum` in migrate.rs) as every database applied it.
const PINNED: &[(&str, &str)] = &[
    ("0001_profiles_and_invites.sql", "f77a3628"),
    ("0002_collection.sql", "344a1522"),
    ("0003_loadouts.sql", "4dde1c62"),
    ("0004_matches.sql", "b81c43e3"),
    ("0005_service_role_reads_auth_users.sql", "23466ec9"),
    ("0006_redeem_ip_lock.sql", "8b367b28"),
    ("0007_decks_and_trios.sql", "0f080973"),
    ("0008_queue_modes.sql", "ba410c60"),
    ("0009_series.sql", "c138ed05"),
    ("0010_jlockeed_tag.sql", "d4151fa8"),
    ("0011_tutorial_progress.sql", "2539a55f"),
    ("0012_account_deletion.sql", "1c23a243"),
    ("0013_retention_purge.sql", "246be4c6"),
    ("0014_game_records.sql", "3926edb3"),
    ("0015_classic_sets_tags.sql", "edd4789e"),
    ("0016_catalog_growth_grants.sql", "9b79ecdf"),
    ("0017_last_boards.sql", "0a2aab09"),
    ("0018_player_settings.sql", "396091bc"),
    ("0019_hero_portraits.sql", "79687fa8"),
    ("0020_plague_tag.sql", "1384d000"),
    ("0021_player_stats.sql", "4790815c"),
    ("0022_ranked_ladder.sql", "78ccc5b5"),
    ("0023_rematch.sql", "6e568bc0"),
    ("0024_glitch_boards.sql", "c82b008a"),
    ("0025_patch_retcon.sql", "203f79a3"),
    ("0026_catalyst_prime_acclaimed_tags.sql", "1d0838c1"),
    ("0027_lean_newest.sql", "8b9b0b34"),
    ("0028_usernames.sql", "b559b144"),
    ("0029_play_telemetry.sql", "c925ba45"),
    ("0030_meditative_set.sql", "f36f4767"),
    ("0031_meditative_endings.sql", "7abbf8ee"),
    ("0032_ladder_bots.sql", "201f2785"),
    ("0033_bot_trios.sql", "17c2c195"),
    ("0034_account_consent.sql", "ffd9ab32"),
    ("0035_replay_final_hash.sql", "6f99bf0a"),
    ("0036_lean_set.sql", "ccfe33e7"),
    ("0037_custom_cards.sql", "002a0ae4"),
    ("0038_social.sql", "bc59b85e"),
    ("0039_duos.sql", "5de67f7b"),
    ("0040_moderation_switch_grant.sql", "d04e991a"),
    ("0041_card_totals.sql", "a7cb56e1"),
    ("0042_match_checkpoints.sql", "eb40bd37"),
    ("0043_meditative_plus_set.sql", "8cc88ce0"),
    ("0044_deck_cosmetics.sql", "3453857b"),
    ("0045_economy.sql", "50158444"),
    ("0046_dev_accounts.sql", "7ed2aecb"),
    ("0047_practice_seeds.sql", "35aaef2b"),
    ("0048_game_record_builds.sql", "aac6f80d"),
    ("0049_version_retcon.sql", "63210f5e"),
    ("0050_going_live.sql", "c1aa1e14"),
    ("0051_duos_seats_set_null.sql", "dc87fd21"),
    ("0052_bot_rating_generation.sql", "3210ebc5"),
    ("0053_bot_grind.sql", "abaeb6be"),
    ("0054_seat_epoch.sql", "f7850d19"),
    ("0055_deck_size_25.sql", "783027c7"),
    ("0056_foreign_key_indexes.sql", "6df3b0c2"),
    ("0057_portrait_cosmetics.sql", "ca135dd9"),
    ("0058_terminus_quest_otherworldly_other_origins_jelly_bean_tags.sql", "972e8478"),
    ("0059_voted_out_and_fled.sql", "a40e0655"),
    ("0060_game_record_batches.sql", "6699200b"),
    ("0061_cosmetic_loadouts.sql", "f6e5e85f"),
    ("0062_queue_readout_indexes.sql", "e6815282"),
    ("0063_game_totals.sql", "63a219c9"),
    ("0064_season_ranks_ladder_index.sql", "69780339"),
    ("0065_stinkyscape_set.sql", "d98b0c77"),
    ("0066_deck_versions.sql", "7b1c96be"),
    ("0067_idempotency_keys.sql", "62abf045"),
    ("0068_v0_5_retcon.sql", "e229f6f8"),
    ("0069_legacy_tag.sql", "4606bdd4"),
    ("0070_resource_and_faction_tags.sql", "8830ee4d"),
    ("0071_practice_settles.sql", "a9fd580d"),
    ("0072_full_art_tiers.sql", "b6b0d166"),
    ("0073_drop_watching_setting.sql", "23442147"),
    ("0074_jlorious_card_back.sql", "a3f92a74"),
    ("0075_animated_art.sql", "63987d15"),
    ("0076_constructed_and_random_ladders.sql", "9ebc6b71"),
    ("0077_news_claims.sql", "928d4201"),
    ("0078_practice_claim_counts.sql", "c945c6ac"),
    ("0079_card_versions.sql", "27b09e20"),
    ("0080_dev_dashboard.sql", "1c1c7f7b"),
    ("0081_card_proficiency.sql", "11b41ce9"),
    ("0082_drop_custom_cards.sql", "f51609ab"),
    ("0083_starship_tag.sql", "781a2f29"),
    ("0084_variant_levels.sql", "cacf2d2b"),
    ("0085_match_win_rates.sql", "66c77d08"),
    ("0086_fleet_track.sql", "e0fd41a9"),
    ("0087_v0_5_13_retcon.sql", "6029729e"),
    ("0088_stinkyscape_plus_tags.sql", "f37c9822"),
    ("0089_daily_games.sql", "eb422bf6"),
    ("0090_lobbies.sql", "1b219821"),
    ("0091_two_v_two.sql", "c1eb76a2"),
    ("0092_daily_email_days.sql", "86f02307"),
    ("0093_notifications.sql", "96151b07"),
    ("0094_revoke_on_profile_activated.sql", "2ac06ed4"),
    ("0095_no_global_redemption_breaker.sql", "de19167a"),
    ("0096_moderation_audit.sql", "13a16723"),
    ("0097_duos_match_checkpoints.sql", "8a2c2b13"),
    ("0098_stats_and_daily_pay_indexes.sql", "5e5f709f"),
    ("0099_infinite_assault_tags.sql", "44f31a06"),
    ("0100_daily_seats_set_null.sql", "f125f060"),
    ("0101_slow_read_indexes.sql", "57aff639"),
    ("0102_felinors_vs_humans_tags.sql", "39759535"),
    ("0103_losecon_tag.sql", "6ce666bc"),
    ("0104_cards_tags_open.sql", "c574c34e"),
    ("0105_stats_answers.sql", "a1dc10e8"),
    ("0106_card_tallies.sql", "167c2211"),
    ("0107_card_rollups.sql", "9550510d"),
    ("0108_run_daily.sql", "1ab394dd"),
    ("0109_sealed_engine_secrets.sql", "9729bb03"),
    ("0110_drop_plain_engine_secrets.sql", "b91c999f"),
    ("0111_admin_daily.sql", "b8605480"),
    ("0112_players_search_trgm.sql", "1a3088a7"),
    ("0113_formats.sql", "2d83cf44"),
    ("0114_admin_player_search.sql", "caaa3dac"),
    ("0115_notifications_lobby_invite_idx.sql", "18fe5d85"),
    ("0116_quest_replaces_index.sql", "d7dc640d"),
    ("0117_bot_tokens.sql", "cbbf97e4"),
    ("0118_bot_conduct.sql", "e10ba101"),
    ("0119_bot_standing.sql", "f80dece4"),
    ("0120_bot_arena.sql", "4fb2dc16"),
    ("0121_bot_people.sql", "e896b98e"),
    ("0122_drop_dev_stats.sql", "d214379e"),
    ("0123_bot_arena_ticket_catalog.sql", "21937301"),
    ("0124_puzzles.sql", "4ae7087c"),
    ("0125_daily_puzzle_replacement.sql", "fb43b837"),
    ("0126_rush_runs.sql", "d2956e33"),
    ("0127_rush_battles.sql", "3fa53dbf"),
    ("0128_token_seats_ai.sql", "f1595167"),
    ("0129_puzzle_boards.sql", "ce243356"),
    ("0130_puzzle_log_retention.sql", "f7d83de2"),
    ("0131_retire_old_hard_puzzles.sql", "00779b67"),
    ("0132_battlegrounds.sql", "968a1e6d"),
    ("0133_battlegrounds_lobbies.sql", "35eaed9e"),
    ("0134_redeem_ip_counts_failures.sql", "01bee205"),
    ("0135_practice_answers.sql", "59b16f5d"),
    ("0136_username_number_locks.sql", "78e4a933"),
    ("0137_battlegrounds_ranked.sql", "b7cca373"),
    ("0138_retire_short_puzzles.sql", "89b6cbb9"),
    ("0139_battlegrounds_stats.sql", "23773250"),
    ("0140_synthetic_accounts.sql", "82424ac1"),
    ("0141_retire_repeating_puzzles.sql", "6344065a"),
    ("0142_profile_faces.sql", "e4206472"),
    ("0143_battlegrounds_loadouts.sql", "aa92b02e"),
    ("0144_shop_reason.sql", "143ed3fb"),
    ("0145_cosmetic_favorites.sql", "1013b356"),
    ("0146_jlore_accounts.sql", "0e00cc70"),
    ("0147_jlore_jlards.sql", "b8a81962"),
    ("0148_device_accounts.sql", "66fa6362"),
    ("0149_guest_places.sql", "2dacb01e"),
    ("0150_kept_bans.sql", "8c8c0a03"),
    ("0151_activation_without_codes.sql", "caf2e78b"),
    ("0152_kept_bans_unban.sql", "4d4bf1de"),
    ("0153_battlegrounds_unranked.sql", "9a2d35df"),
    ("0154_battlegrounds_puzzles.sql", "82f293e4"),
    ("0155_uncounted_games.sql", "d37d67ba"),
    ("0156_battlegrounds_puzzle_hall.sql", "1c9f9972"),
];

/// `PINNED[name]`.
fn pinned(name: &str) -> Option<&'static str> {
    PINNED.iter().find(|(file, _)| *file == name).map(|(_, sum)| *sum)
}

/// The `.sql` files in the directory, sorted.
fn migrations() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(migrations_dir())
        .expect("crates/server/migrations is readable")
        .map(|entry| entry.expect("a directory entry").file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".sql"))
        .collect();
    names.sort();
    names
}

/// The text of one migration file.
fn read(name: &str) -> String {
    std::fs::read_to_string(migrations_dir().join(name)).expect("a migration file is readable UTF-8")
}

mod migrations_are_append_only {
    use super::*;

    #[test]
    fn every_migration_is_pinned_and_a_new_one_adds_its_checksum_here() {
        let unpinned: Vec<String> = migrations()
            .into_iter()
            .filter(|name| pinned(name).is_none())
            .map(|name| format!("(\"{name}\", \"{}\"),", checksum(&read(&name))))
            .collect();
        assert_eq!(unpinned, Vec::<String>::new(), "add each new migration's line to PINNED");
    }

    #[test]
    fn no_migration_a_database_applied_has_changed() {
        let changed: Vec<String> = migrations()
            .into_iter()
            .map(|name| {
                let now = checksum(&read(&name));
                (name, now)
            })
            .filter(|(name, now)| pinned(name).is_some_and(|sum| sum != now))
            .map(|(name, now)| format!("{name}: {} -> {now}", pinned(&name).unwrap_or_default()))
            .collect();
        assert_eq!(changed, Vec::<String>::new(), "add a new migration instead of editing an applied one");
    }

    #[test]
    fn a_rewrite_migrate_allows_is_pinned_at_its_current_version() {
        for (name, earlier) in REWRITTEN {
            let current = pinned(name);
            assert!(current.is_some(), "{name} is in REWRITTEN but not pinned");
            assert!(
                !earlier.contains(&current.unwrap_or_default()),
                "{name}: REWRITTEN lists its current checksum as an earlier one"
            );
        }
    }

    #[test]
    fn the_runner_embeds_every_migration_in_the_directory_byte_for_byte() {
        let embedded: Vec<&str> = MIGRATIONS.iter().map(|(name, _)| *name).collect();
        let on_disk = migrations();
        assert_eq!(
            embedded,
            on_disk.iter().map(String::as_str).collect::<Vec<&str>>(),
            "MIGRATIONS in src/db/migrate.rs must name every file in crates/server/migrations, in order"
        );
        for (name, text) in MIGRATIONS {
            assert_eq!(*text, read(name), "{name}: the embedded text is not the file's");
            assert_eq!(Some(checksum(text).as_str()), pinned(name), "{name}: the embedded text's checksum");
        }
    }
}

/// The fast path of a boot with nothing pending (#2926): the pure check on what one read of the
/// ledger answers. The database half is `postgres.rs`'s `migrate_on_a_wake`.
mod fully_applied_ {
    use super::*;
    use jackioh_server::db::kind::{AMPLIFY_FIRST, AMPLIFY_FIRST_NAME, DatabaseKind};
    use jackioh_server::db::migrate::{fully_applied, rewritten};

    /// What a database that applied every migration holds: each file with its own checksum.
    fn ledger() -> Vec<(String, String)> {
        MIGRATIONS.iter().map(|(name, text)| (name.to_string(), checksum(text))).collect()
    }

    #[test]
    fn a_ledger_holding_every_file_with_its_checksum_is_fully_applied() {
        assert!(fully_applied(DatabaseKind::Supabase, &ledger()));
    }

    #[test]
    fn a_ledger_missing_any_one_file_is_not_fully_applied() {
        for missing in 0..MIGRATIONS.len() {
            let mut held = ledger();
            let (name, _) = held.remove(missing);
            assert!(!fully_applied(DatabaseKind::Supabase, &held), "a ledger without {name}");
        }
        assert!(!fully_applied(DatabaseKind::Supabase, &[]), "an empty ledger");
    }

    #[test]
    fn a_ledger_with_an_edited_checksum_is_not_fully_applied() {
        for edited in 0..MIGRATIONS.len() {
            let mut held = ledger();
            held[edited].1 = "deadbeef".to_string();
            assert!(!fully_applied(DatabaseKind::Supabase, &held), "{} edited", held[edited].0);
        }
    }

    #[test]
    fn a_rewritten_files_earlier_checksum_is_accepted() {
        for (name, earlier) in REWRITTEN {
            for sum in *earlier {
                let mut held = ledger();
                let row =
                    held.iter_mut().find(|(file, _)| file == name).expect("a rewritten file is a migration");
                row.1 = sum.to_string();
                assert!(fully_applied(DatabaseKind::Supabase, &held), "{name} at {sum}");
            }
        }
        assert!(
            !rewritten("0013_retention_purge.sql").is_empty(),
            "the cases above cover 0013's first version"
        );
    }

    #[test]
    fn rows_for_files_the_binary_does_not_list_are_ignored() {
        let mut held = ledger();
        held.push(("9999_a_newer_binarys_file.sql".to_string(), "00000000".to_string()));
        assert!(fully_applied(DatabaseKind::Supabase, &held));
    }

    #[test]
    fn amplify_needs_its_first_file_too_and_supabase_never_does() {
        assert!(!fully_applied(DatabaseKind::Amplify, &ledger()));
        let mut held = ledger();
        held.push((AMPLIFY_FIRST_NAME.to_string(), checksum(AMPLIFY_FIRST)));
        assert!(fully_applied(DatabaseKind::Amplify, &held));
        assert!(fully_applied(DatabaseKind::Supabase, &held));
    }
}

/// `tests/sql/72_puzzles.sql` applies it over rows of each kind on a real Postgres.
#[test]
fn r9269005_migration_0131_retires_only_the_generated_hard_puzzles_before_version_6() {
    let name = "0131_retire_old_hard_puzzles.sql";
    let (_, sql) = MIGRATIONS.iter().find(|(held, _)| *held == name).expect("the runner carries it");
    let statements: String =
        sql.lines().filter(|line| !line.starts_with("--")).collect::<Vec<_>>().join("\n");
    assert_eq!(statements.matches("update public.puzzles").count(), 1);
    for clause in [
        "retired_reason = 'rules_changed'",
        "kind = 'generated'",
        "tier = 'hard'",
        "generator_version < 6",
        "retired_at is null",
    ] {
        assert!(statements.contains(clause), "{clause}");
    }
}

/// `tests/sql/72_puzzles.sql` applies it over rows of each kind on a real Postgres.
#[test]
fn r9689006_r9983016_migrations_0138_and_0141_retire_the_generated_puzzles_before_versions_8_and_9() {
    for (name, version) in [("0138_retire_short_puzzles.sql", 8), ("0141_retire_repeating_puzzles.sql", 9)] {
        retires_before(name, version);
    }
}

fn retires_before(name: &str, version: u32) {
    let (_, sql) = MIGRATIONS.iter().find(|(held, _)| *held == name).expect("the runner carries it");
    let statements: String =
        sql.lines().filter(|line| !line.starts_with("--")).collect::<Vec<_>>().join("\n");
    assert_eq!(statements.matches("update public.puzzles").count(), 1);
    for clause in [
        "retired_reason = 'rules_changed'",
        "kind = 'generated'",
        &format!("generator_version < {version}\n"),
        "retired_at is null",
    ] {
        assert!(statements.contains(clause), "{name}: {clause}");
    }
    assert!(!statements.contains("tier ="), "{name}: every tier's");
}
