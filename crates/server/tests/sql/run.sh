#!/bin/sh
# Apply every migration (0001-0156) to a throwaway Postgres and assert the
# invariants of SPEC §9.1, §9.4 and §9.5 against a real database.
#
#   sh crates/server/tests/sql/run.sh        # as CI's db job runs it
#
# Needs Docker only. This is NOT part of `cargo test`, and it never will be: the
# cargo suite under crates/server runs against an in-memory fake, and every
# assertion in these files is a property of a real Postgres that a fake cannot
# have — row-level security under the `authenticated` role, the append-only
# deny_row_mutation triggers, SECURITY DEFINER boundaries, and the L4 unique
# index on (profile_id, card_id) that BUILD M6-T3 names as a raw SQL test. Run
# both: `cargo test` for the server logic, this script for the schema.
#
# Exit status is the whole point — this is a gate, not a report. It exits 0 only
# when every migration applied without noise and every check passed. It exits 1
# when psql stops on an error (`\set ON_ERROR_STOP on` plus a `raise exception`
# from a failed assertion), and also when any check merely *prints* FAIL or
# UNEXPECTED: `raise notice` does not stop psql, so the grep below stays as a
# second net even though all three files now raise.
#
# 00_supabase_stub.sql stands in for the Supabase-managed pieces the migrations
# reference (the `anon`/`authenticated`/`service_role` roles, `auth.users` and
# `auth.uid()`), so a plain postgres image is enough. It is never applied to a
# real project — Supabase provides all of it. 0005 and 0006 need nothing more
# from it: 0005 grants service_role what the stub already grants (a GRANT that
# is already held is a no-op), and 0006 only replaces a function body.
#
# The migrations go in three batches with a seed between each two, because two
# of them are DATA migrations that act on rows that exist when they run, so
# there have to be rows for them to find. R254: 0007 turns every loadout into
# three decks and a trio. 03b seeds one — through 0003's own app.save_loadout,
# as a player of the old server saved it — after 0001-0006 and before
# 0007-0027, exactly the order a database that predates 0007 sees. 04 then
# checks what 0007 made of it. R1434: 0028 names every existing profile
# `Player#n` in order of sign-up. 14b signs up three profiles that predate it,
# with sign-up times out of insertion order, after 0007-0027 and before 0028.
# 15 then checks the numbers 0028 gave them and 03b's profile.
#
# The CONTAINER name is fixed so a run can be inspected afterwards; the script
# removes a previous container of that name before it starts, so never point it
# at a name another tool uses.
set -e

# #9323: every check runs on both databases the server supports until production leaves Supabase, one after
# the other: `supabase` (Postgres 16) with 00_supabase_stub.sql, and `amplify` (Postgres 17) with
# 00_amplify_stub.sql, where the migrations run as `amplify_admin`, not as a superuser, under the names
# `db::kind` gives them (its test holds AMPLIFY_NAMES to it). `DB_KIND=amplify sh …` runs one alone.
if [ -z "${DB_KIND:-}" ]; then
  for kind in supabase amplify; do
    echo "=== $kind ==="
    DB_KIND=$kind sh "$0" || exit 1
  done
  exit 0
fi
AMPLIFY_NAMES='s/auth\.users/app.auth_users/g; s/auth\.uid()/app.auth_uid()/g'
# A client is signed in by Amplify's id for the account, not by our uuid (00_amplify_accounts.sql).
AMPLIFY_CLIENT="s/set_config\\('request.jwt.claim.sub', (.*), true\\)/set_config('request.jwt.claims', stub.signed_in_as(\\1), true)/"
case "$DB_KIND" in
  supabase) IMAGE=postgres:16 MIGRATE_AS=postgres ;;
  amplify) IMAGE=postgres:17 MIGRATE_AS=amplify_admin ;;
  *) echo "FAIL: DB_KIND is supabase or amplify, not $DB_KIND" >&2; exit 1 ;;
esac

REPO=$(CDPATH='' cd -- "$(dirname -- "$0")/../../../.." && pwd)
SQL="$REPO/crates/server/tests/sql"
MIGRATIONS="$REPO/crates/server/migrations"
CONTAINER=jackioh-pg-test
PSQL="docker exec $CONTAINER psql -U postgres -v ON_ERROR_STOP=1 -q"

failed=0

# CI pulls postgres:16 before this script; the other image is pulled as patiently (#6611).
docker image inspect "$IMAGE" >/dev/null 2>&1 || sh "$REPO/scripts/pull-image.sh" "$IMAGE" >&2
docker rm -f "$CONTAINER" >/dev/null 2>&1 || true
docker run -d --name "$CONTAINER" -e POSTGRES_PASSWORD=postgres "$IMAGE" >/dev/null
# Ready means the real server. The image's entrypoint first starts a temporary one for its own
# setup, which answers on the socket but not on TCP and then shuts down, cutting off whatever is
# connected (#100). Asked over TCP, pg_isready hears only the real server.
i=0
ready=0
while [ "$i" -lt 60 ]; do
  if docker exec "$CONTAINER" pg_isready -h 127.0.0.1 -U postgres >/dev/null 2>&1; then
    ready=1
    break
  fi
  i=$((i + 1))
  sleep 1
done
if [ "$ready" -ne 1 ]; then
  echo "FAIL: postgres in $CONTAINER was not ready after ${i}s" >&2
  exit 1
fi

docker exec "$CONTAINER" psql -U postgres -q -c 'create database jackioh' >/dev/null

FILES=$(mktemp -d)
trap 'rm -rf "$FILES"' EXIT
cp "$SQL"/*.sql "$MIGRATIONS"/*.sql "$REPO"/crates/server/amplify/*.sql "$FILES"/
if [ "$DB_KIND" = amplify ]; then
  for f in "$SQL"/[0-9]*.sql "$MIGRATIONS"/*.sql; do
    case "$f" in
      */00_*) ;;
      "$SQL"/*) sed -E "$AMPLIFY_CLIENT" "$f" | sed "$AMPLIFY_NAMES" >"$FILES/$(basename "$f")" ;;
      *) sed "$AMPLIFY_NAMES" "$f" >"$FILES/$(basename "$f")" ;;
    esac
  done
fi
chmod -R a+rX "$FILES"
docker cp "$FILES"/. "$CONTAINER":/tmp/ >/dev/null

$PSQL -d jackioh -f "/tmp/00_${DB_KIND}_stub.sql" >/dev/null

# The one line each of these three files prints on Amplify, whole, so any other line of theirs, and these
# from another file, is still a PROBLEM. Nothing is lost by any of them:
#   * 0001: `app` is there already, made by 0000_auth_users.sql, which has to come first.
#   * 0005: `auth` belongs to Amplify, and amplify_admin may use it but not hand that on. service_role needs
#     no use of it there: the server never becomes service_role, and every `auth.` name a migration writes is
#     one of ours in `app` (`db::kind`'s test). The file's other grant, on our own table, does take effect.
#   * 0112: Amplify's backend comes with an `extensions` schema, and pg_trgm still goes in it.
expected_on_amplify() {
  [ "$DB_KIND" = amplify ] || return 0
  case "$1" in
    0001_profiles_and_invites) echo 'psql:/tmp/0001_profiles_and_invites.sql:31: NOTICE:  schema "app" already exists, skipping' ;;
    0005_service_role_reads_auth_users) echo 'psql:/tmp/0005_service_role_reads_auth_users.sql:37: WARNING:  no privileges were granted for "auth"' ;;
    0112_players_search_trgm) echo 'psql:/tmp/0112_players_search_trgm.sql:32: NOTICE:  schema "extensions" already exists, skipping' ;;
  esac
}

# One migration file, applied the way src/db/migrate.rs applies it: inside a
# transaction of its own, so a file lands whole or not at all. "Clean" means
# psql said nothing but the expected "does not exist, skipping" notices of a
# drop-if-exists on a first run, or the line `expected_on_amplify` names (none is an empty pattern, which
# takes out empty lines alone).
apply_migration() {
  printf '%s: ' "$1"
  out=$(docker exec "$CONTAINER" psql -U "$MIGRATE_AS" -v ON_ERROR_STOP=1 -q -d jackioh -1 -f "/tmp/$1.sql" 2>&1 |
    grep -v "does not exist, skipping" | grep -v "^$" | grep -vxF -e "$(expected_on_amplify "$1")" || true)
  if [ -z "$out" ]; then
    echo "clean"
  else
    echo "PROBLEM"
    echo "$out"
    failed=1
  fi
}

# Every migration this script applies, in order, named once: the loop seeds 03b after 0006 and 14b
# after 0027, puts 89b before 0151 and checks 89c after it, and the check after it refuses a migration file the list does not name.
APPLIED="0001_profiles_and_invites 0002_collection 0003_loadouts 0004_matches \
  0005_service_role_reads_auth_users 0006_redeem_ip_lock 0007_decks_and_trios 0008_queue_modes 0009_series \
  0010_jlockeed_tag 0011_tutorial_progress 0012_account_deletion 0013_retention_purge 0014_game_records \
  0015_classic_sets_tags 0016_catalog_growth_grants 0017_last_boards 0018_player_settings 0019_hero_portraits \
  0020_plague_tag 0021_player_stats 0022_ranked_ladder 0023_rematch 0024_glitch_boards 0025_patch_retcon \
  0026_catalyst_prime_acclaimed_tags 0027_lean_newest 0028_usernames 0029_play_telemetry 0030_meditative_set \
  0031_meditative_endings 0032_ladder_bots 0033_bot_trios 0034_account_consent 0035_replay_final_hash \
  0036_lean_set 0037_custom_cards 0038_social 0039_duos 0040_moderation_switch_grant 0041_card_totals \
  0042_match_checkpoints 0043_meditative_plus_set 0044_deck_cosmetics 0045_economy 0046_dev_accounts \
  0047_practice_seeds 0048_game_record_builds 0049_version_retcon 0050_going_live 0051_duos_seats_set_null \
  0052_bot_rating_generation 0053_bot_grind 0054_seat_epoch 0055_deck_size_25 0056_foreign_key_indexes \
  0057_portrait_cosmetics 0058_terminus_quest_otherworldly_other_origins_jelly_bean_tags \
  0059_voted_out_and_fled 0060_game_record_batches 0061_cosmetic_loadouts 0062_queue_readout_indexes \
  0063_game_totals 0064_season_ranks_ladder_index 0065_stinkyscape_set 0066_deck_versions \
  0067_idempotency_keys 0068_v0_5_retcon 0069_legacy_tag 0070_resource_and_faction_tags 0071_practice_settles \
  0072_full_art_tiers 0073_drop_watching_setting 0074_jlorious_card_back 0075_animated_art \
  0076_constructed_and_random_ladders 0077_news_claims 0078_practice_claim_counts 0079_card_versions \
  0080_dev_dashboard 0081_card_proficiency 0082_drop_custom_cards 0083_starship_tag 0084_variant_levels \
  0085_match_win_rates 0086_fleet_track 0087_v0_5_13_retcon 0088_stinkyscape_plus_tags 0089_daily_games \
  0090_lobbies 0091_two_v_two 0092_daily_email_days 0093_notifications 0094_revoke_on_profile_activated \
  0095_no_global_redemption_breaker 0096_moderation_audit 0097_duos_match_checkpoints \
  0098_stats_and_daily_pay_indexes 0099_infinite_assault_tags 0100_daily_seats_set_null \
  0101_slow_read_indexes 0102_felinors_vs_humans_tags 0103_losecon_tag 0104_cards_tags_open \
  0105_stats_answers 0106_card_tallies 0107_card_rollups 0108_run_daily 0109_sealed_engine_secrets \
  0110_drop_plain_engine_secrets 0111_admin_daily 0112_players_search_trgm 0113_formats 0114_admin_player_search \
  0115_notifications_lobby_invite_idx 0116_quest_replaces_index 0117_bot_tokens 0118_bot_conduct 0119_bot_standing 0120_bot_arena 0121_bot_people 0122_drop_dev_stats 0123_bot_arena_ticket_catalog \
  0124_puzzles 0125_daily_puzzle_replacement 0126_rush_runs 0127_rush_battles 0128_token_seats_ai 0129_puzzle_boards \
  0130_puzzle_log_retention \
  0131_retire_old_hard_puzzles 0132_battlegrounds 0133_battlegrounds_lobbies \
  0134_redeem_ip_counts_failures 0135_practice_answers 0136_username_number_locks 0137_battlegrounds_ranked \
  0138_retire_short_puzzles 0139_battlegrounds_stats 0140_synthetic_accounts \
  0141_retire_repeating_puzzles 0142_profile_faces 0143_battlegrounds_loadouts \
  0144_shop_reason 0145_cosmetic_favorites 0146_jlore_accounts 0147_jlore_jlards 0148_device_accounts \
  0149_guest_places 0150_kept_bans \
  0151_activation_without_codes 0152_kept_bans_unban 0153_battlegrounds_unranked \
  0154_battlegrounds_puzzles 0155_uncounted_games 0156_battlegrounds_puzzle_hall"

if [ "$DB_KIND" = amplify ]; then
  echo "--- the stand-in for auth.users ---"
  apply_migration 0000_auth_users
  $PSQL -d jackioh -f /tmp/00_amplify_accounts.sql
fi

echo "--- migrations 0001-0006 ---"
for f in $APPLIED; do
  apply_migration "$f"
  case "$f" in
    0006_redeem_ip_lock)
      echo "--- 03b: a loadout saved before 0007 (R254's input) ---"
      if ! $PSQL -d jackioh -f /tmp/03b_legacy_loadout_seed.sql; then
        echo "!!! 03b_legacy_loadout_seed: the legacy loadout could not be seeded"
        failed=1
      fi
      echo "--- migrations 0007-0027 ---"
      ;;
    0027_lean_newest)
      echo "--- 14b: profiles that predate usernames (R1434's input) ---"
      if ! $PSQL -d jackioh -f /tmp/14b_profiles_before_usernames.sql; then
        echo "!!! 14b_profiles_before_usernames: the profiles could not be seeded"
        failed=1
      fi
      echo "--- migrations 0028-0156 ---"
      ;;
    0150_kept_bans)
      echo "--- 89b: codes, their attempts and a pause, as they stood before 0151 ---"
      if ! $PSQL -d jackioh -f /tmp/89b_before_0151.sql; then
        echo "!!! 89b_before_0151: the codes could not be seeded"
        failed=1
      fi
      ;;
    0151_activation_without_codes)
      echo "--- 89c: what 0151 keeps of them ---"
      if ! $PSQL -d jackioh -f /tmp/89c_after_0151.sql; then
        echo "!!! 89c_after_0151: 0151 did not carry over what it should"
        failed=1
      fi
      ;;
  esac
done

# A migration directory with a file this list does not name is a migration no
# check ever ran against. Refuse it rather than pass without it.
for f in "$MIGRATIONS"/*.sql; do
  name=$(basename "$f" .sql)
  case " $APPLIED " in
    *" $name "*) ;;
    *) echo "!!! migration $name is not applied by this script; add it above"; failed=1 ;;
  esac
done

for f in 01_schema_invariants 02_rls_as_client 03_match_lifecycle 04_decks_and_series \
         05_tutorial_progress 06_account_deletion 07_retention_purge 08_game_records 09_catalog_growth \
         10_last_boards 11_player_settings 12_ranked 13_glitch 14_patch_retcon 15_usernames \
         16_play_telemetry 17_ladder_bots 18_account_consent 19_replays 20_lean_set \
         22_social 23_duos 24_card_totals 25_economy 26_dev_accounts 27_game_record_builds 28_version_retcon \
         29_going_live 30_seat_epoch 31_deck_size 32_portrait_cosmetics 33_game_record_batches \
         34_cosmetic_loadouts 35_game_totals 36_deck_versions 37_idempotency_keys 38_v0_5_retcon \
         39_practice_settles 40_full_art_tiers 41_jlorious_card_back 42_animated_art 43_news_claims \
         44_practice_claim_counts 45_card_versions 46_dev_dashboard \
         47_card_proficiency 48_drop_custom_cards 49_variant_levels 50_match_win_rates 51_fleet_track \
         52_v0_5_13_retcon 53_daily_games 54_lobbies 55_two_v_two 56_daily_email_days 57_notifications \
         58_moderation_audit 59_stats_answers 60_card_tallies 61_card_rollups 62_run_daily \
         63_admin_daily 64_formats 65_bot_tokens 66_bot_conduct 67_bot_standing 68_bot_arena 69_bot_people 70_drop_dev_stats \
         71_bot_arena_ticket_catalog 72_puzzles 73_daily_puzzle 74_rush_runs 75_rush_battles 76_token_seats_ai \
         77_amplify_accounts 78_battlegrounds 79_battlegrounds_lobbies \
         81_battlegrounds_ranked 82_battlegrounds_stats 83_synthetic_accounts 84_profile_faces 85_shop_reason \
         86_cosmetic_favorites 87_jlore_accounts 88_jlore_jlards 89_device_accounts \
         90_guest_places 91_kept_bans 92_activation 93_battlegrounds_puzzles 94_uncounted_games 95_battlegrounds_puzzle_hall; do
  echo "--- $f ---"
  status=0
  out=$(docker exec "$CONTAINER" psql -U postgres -q -v ON_ERROR_STOP=1 \
    -d jackioh -f "/tmp/$f.sql" 2>&1) || status=$?
  printf '%s\n' "$out"
  if [ "$status" -ne 0 ]; then
    echo "!!! $f: psql exited $status — a check raised, and everything after it was skipped"
    failed=1
  fi
  # A `raise notice 'FAIL ...'` leaves psql's exit status at 0, so the text would be
  # the only signal. All five files raise instead, which is why the exit-status
  # check above is the primary gate; this grep is the backstop for a check that ever
  # regresses to a notice.
  if printf '%s\n' "$out" | grep -E 'FAIL|UNEXPECTED' >/dev/null 2>&1; then
    echo "!!! $f: a check reported FAIL/UNEXPECTED (see the lines above)"
    failed=1
  fi
done

if [ "$failed" -ne 0 ]; then
  echo "--- FAILED (docker rm -f $CONTAINER to clean up) ---"
  exit 1
fi

echo "--- done (docker rm -f $CONTAINER to clean up) ---"
