#!/bin/sh
# `sh scripts/ci-scope.sh <base> <head>`: prints one `<name>=true|false` line per job it scopes, which
# ci.yml's `changes` job appends to $GITHUB_OUTPUT. The rows below are the map, each beside its reason;
# this header says what each line runs and the rules the map keeps.
#
#   full               every job but `bot selftest` (ci.yml's `changes` job scopes it, `bot`); false only for a
#                      diff of skip-list files, which prints every other line false too
#   db                 true when any of the three below is (the `db` job, as one line)
#   db_sql             the sql invariants (crates/server/tests/sql/run.sh)
#   db_store           the store contract against Postgres (crates/server/tests/db/run.sh)
#   db_deploy          the deploy rehearsal (crates/server/tests/deploy/rehearse.sh)
#   clippy             `rust (fmt, clippy)`
#   rust_<group>       .github/ci/rust-test.toml's groups, by each one's `scope`. A group compiles in its
#                      build's `rust (build tests <build>)` and runs in a `rust (test <job>)` (#6040)
#   rust_sims          the simulations (#9215, #9719): `tools fuzz`, `tools duos, selfplay`, `tools assault`, and
#                      ci.yml's `rust (fuzz slice k/K)`. Off for what no simulated game reaches: `crates/shared/*`,
#                      `crates/scans/*`, `crates/wasm/*` outside `core/`, crate READMEs, `crates/tools/perf-corpus/*`,
#                      the engine's, the cards', the AI's and the tools' `tests/*.rs`, and the eighteen tools modules
#                      acceptance.rs names; on for `main.rs`, every other tools module, every manifest, the fuzz
#                      corpus and every compiled-in fixture
#   scans              `rust (scans)`, the repository's text scans (crates/scans). It compiles no JackiOh crate
#                      and reads most of the tree, so it runs for every diff past the skip list and no row
#                      below names a file for it (#9544)
#   jackioh_build      `rust (release build jackioh)`, and
#   jackioh_checks     `rust (checks, fuzz 200)`: both for every diff past the skip list. They are lines so that
#                      a push to main can leave out what its merge-queue build passed (.github/ci/main_scope.py)
#   server_build       `rust (release build jackioh-server)`: on with e2e, which boots it
#   daily_tests        a pull request's run of the tests marked `#[ignore = "daily: …"]` in the Rust sources it
#                      changes (#6013, #6014): on when any of the three below is
#   daily_tests_<part> `rust (daily tests, <part>)`, by the folders of .github/ci/daily_tests.py's PARTS (#6182)
#   pool_probe         `rust (pool probe, cards k/K)`: the cards' tests with every random pool rotated (#6114),
#                      so a card that shifts a roll a test pins fails on its own pull request (#5166)
#   fuzz_full          the fuzz slice at its larger size, on the pull request itself, for a change to an
#                      invariant, a seam or a fuzz driver (#6014, #9544)
#   web                `web (typecheck, eslint)` and `web (unit k/K)`; the WASM modules and the client build run
#                      on `web` or `e2e`
#   web_promote        `web (left out)`'s runs of the web tests the shards leave out: the promotion scripts',
#   web_audio          the audio layer's and
#   web_fx             the fx layer's and the card art's (#6013). Each turns `web` on too
#   e2e                `e2e smoke`
#   e2e_new            `e2e smoke (new specs, run k/3)`: three runs of each spec the pull request adds (#6014)
#
# Two of these run on a pull request and never in the merge queue: daily_tests and pool_probe.
#
# The rules the map keeps:
#
#  - ci.yml runs `main`'s copy of this script, not the pull request's own (#2986): an edit here scopes the pull
#    requests after it lands. The one that makes it runs every job, and any line only its copy names in
#    `LINES=` reads `true`; keep `LINES=` one line of names.
#  - Any doubt runs everything: an empty or unreadable diff, a missing argument, a crate the map does not know.
#  - The skip list holds only what no job but `bot selftest` reads. Before a path joins it, or a line is
#    narrowed, check that nothing in crates/, apps/, e2e/, spec/ or the workflow's jobs reads it: ci.yml's
#    `rust (classify)` reads every change to the cards, the engine and the AI, so nothing there may join.
#  - The Rust groups follow the crate graph (`cargo metadata`, dev-dependencies included): a group runs for a
#    change to a crate it tests or to one that crate builds on, and for a file its tests read from outside it,
#    except `rust_sims` (#9719), which leaves off what no simulated game reaches, and the engine's, the cards'
#    and the AI's `tests/*.rs`, which run only their own groups.
#  - A line a diff leaves off still runs: every line in the daily super run, and on the push to main when no
#    push has run in full for some hours (main_scope.py's BACKSTOP_HOURS).
#  - A summary job accepts a skip only when the skipped piece's own line says `false`, or the matrix it was
#    given is empty (.github/ci/matrix.py, #6084).
#
# Held to the tree by apps/web/src/net/ci-scope.test.ts (every line both ways, `web` and `e2e` to every path
# the client's and the Worker's sources name, the skip list to every folder one names) and by
# crates/scans/tests/acceptance.rs (the Rust groups to `cargo metadata` and to every file a crate includes from
# outside itself, the store's SQL to db_store, `replay`'s source to the modules e2e keeps on, and `rust_sims`
# to the simulation modules it reaches).

base=$1
head=$2

# The loops below split `git diff`'s output, $LINES and $RUST on whitespace; no name may expand as
# a glob.
set -f

LINES="full db db_sql db_store db_deploy clippy rust_engine_rules rust_engine rust_cards_lib rust_cards rust_server rust_ai rust_ai_slow rust_tools_wasm rust_sims scans jackioh_build jackioh_checks server_build daily_tests daily_tests_ai daily_tests_tools daily_tests_others pool_probe fuzz_full web web_promote web_audio web_fx e2e e2e_new"
RUST="rust_engine_rules rust_engine rust_cards_lib rust_cards rust_server rust_ai rust_ai_slow rust_tools_wasm rust_sims"

# Every line, set to $1.
every() {
  for name in $LINES; do
    echo "$name=$1"
  done
}

if [ -z "$base" ] || [ -z "$head" ]; then
  every true
  exit 0
fi

# --no-renames: a move lists both paths, so a file moved onto the skip list still counts where it was.
files=$(git diff --no-renames --name-only "$base...$head" 2>/dev/null) || files=
if [ -z "$files" ]; then
  echo "ci-scope: no readable diff for $base...$head, running everything" >&2
  every true
  exit 0
fi

# The skip list: true for a path no job but `bot selftest` reads.
skipped() {
  case "$1" in
    # The bots' web gate: web-gate.test.ts runs it (#8277).
    bot/web-gate.mjs) return 1 ;;
    bot/* | .harness/* | .squishy/*) ;;
    CLAUDE.md | AGENTS.md | GEMINI.md | CONTRIBUTING.md) ;;
    .github/ISSUE_TEMPLATE/* | .github/pull_request_template.md | .github/CODEOWNERS) ;;
    training/history/*) return 1 ;;
    training/*.md) ;;
    analysis/fixtures/dev-40.jsonl | analysis/fixtures/live-40.jsonl | analysis/fixtures/games.report.json) return 1 ;;
    analysis/fixtures/dev-40.report.json) return 1 ;;
    analysis/fixtures/counts.jsonl | analysis/fixtures/counts.report.json) return 1 ;;
    analysis/fixtures/sweep-verdict.jsonl | analysis/fixtures/sweep-verdict.expected.json) return 1 ;;
    analysis/*) ;;
    .cargo/mutants.toml) ;;
    .github/ci/duration.py) ;;
    *) return 1 ;;
  esac
}

full=false
for file in $files; do
  if ! skipped "$file"; then
    echo "ci-scope: $file is not on the skip list, running everything" >&2
    full=true
    break
  fi
done

if [ "$full" = false ]; then
  every false
  exit 0
fi

# The lines the diff turns on, each named once.
turned=
on() {
  for name in "$@"; do
    case " $turned " in
      *" $name "*) ;;
      *) turned="$turned $name" ;;
    esac
  done
}

# The repository's text scans, the `jackioh` release build and the checks on it run on every diff past the
# skip list (#6039, #9544).
on scans jackioh_build jackioh_checks

# Prints every line: full, and the rest by what was turned on. e2e smoke boots the server it needs built.
emit() {
  case " $turned " in
    *" e2e "*) on server_build ;;
  esac
  echo "full=true"
  case " $turned " in
    *" db_sql "* | *" db_store "* | *" db_deploy "*) echo "db=true" ;;
    *) echo "db=false" ;;
  esac
  for name in $LINES; do
    case "$name" in
      full | db) continue ;;
    esac
    case " $turned " in
      *" $name "*) echo "$name=true" ;;
      *) echo "$name=false" ;;
    esac
  done
}

# True for a diff in which every file is one `cargo jackioh patches ship` or `patches cut` writes
# (#4094), and both history files are in it, which no other pull request edits.
ships() {
  saw_patches=false
  saw_shipped=false
  for file in $files; do
    case "$file" in
      crates/cards/patches/patches.json) saw_patches=true ;;
      crates/cards/patches/shipped.json) saw_shipped=true ;;
      crates/cards/patches/index.json | crates/cards/patches/deltas/* | crates/cards/patches/order.json | \
        crates/cards/patches/card_metrics/* | \
        crates/cards/patches/records/* | crates/cards/patches/pending/* | \
        crates/server/.env.example | apps/web/.env.production) ;;
      *) return 1 ;;
    esac
  done
  [ "$saw_patches" = true ] && [ "$saw_shipped" = true ]
}

if ships; then
  echo "ci-scope: a patches ship or cut (#4094): only the cards, the server and the tools read what it writes" >&2
  # No simulation (#9544): the cards a game deals are the ones main already plays, and `rust (checks, fuzz
  # 200)` plays 200 games on the new history.
  on rust_cards_lib rust_cards rust_server rust_tools_wasm
  for file in $files; do
    case "$file" in
      apps/web/.env.production) on web ;;
    esac
  done
  emit
  exit 0
fi

for file in $files; do
  skipped "$file" && continue

  # The workflows that run the bot or watch the repo (#5002): env-production.test.ts reads every file of
  # .github/workflows/, so web runs for them and no other job does. `continue` keeps the `.github/*` cases
  # below (every job) and the e2e catch-all from firing.
  case "$file" in
    .github/workflows/bot-commands.yml | .github/workflows/bot-night.yml | \
      .github/workflows/squishy-run.yml | .github/workflows/squishy-commands.yml | \
      .github/workflows/triage.yml | .github/workflows/ci-duration.yml | .github/workflows/pr-title.yml)
      echo "ci-scope: $file is read by env-production.test.ts, so web runs" >&2
      on web
      continue
      ;;
  esac

  case "$file" in
    Cargo.toml | Cargo.lock | rust-toolchain.toml | .cargo/* | .github/* | scripts/ci-scope.sh)
      echo "ci-scope: $file runs every job" >&2
      on clippy $RUST web web_promote web_audio web_fx e2e
      ;;
  esac

  # The db suites, each on what its script exercises (each script's header says).
  case "$file" in
    crates/server/migrations/* | crates/server/amplify/*) on db_sql db_store db_deploy ;;
    # The store suite's Amplify half is made with these two (#9323, tests/db/run.sh).
    crates/server/tests/sql/00_amplify_*.sql) on db_sql db_store ;;
    crates/server/tests/sql/*) on db_sql ;;
    crates/server/tests/db/bootstrap.sql | crates/server/src/db/* | crates/server/Cargo.toml | Cargo.lock | \
      crates/shared/src/* | crates/shared/Cargo.toml) on db_store db_deploy ;;
    crates/server/tests/db/* | crates/server/tests/store/* | crates/server/tests/support/test_app.rs | crates/server/tests/server_store.rs) on db_store ;;
    crates/cards/catalog.json | crates/engine/src/wire/catalog_types.rs) on db_store ;;
    # The store's SQL outside src/db/ (#8554): acceptance.rs holds every server source that runs
    # SQL to db_store (ci_scope_runs_the_store_suite_for_every_server_source_with_sql).
    crates/server/src/cli/seed_catalog.rs) on db_store db_deploy ;;
    crates/server/src/*/store.rs | crates/server/src/*_store.rs | crates/server/src/admin/accounts.rs | \
      crates/server/src/admin/daily.rs | \
      crates/server/src/runs.rs | crates/server/src/cli/seed_accounts.rs) on db_store ;;
    # No SQL of their own, but tests/store/round_trips.rs counts the statements they run (#10097, #10090,
    # ci_scope_runs_the_store_suite_for_what_the_round_trip_pins_measure).
    crates/server/src/api/auth.rs | crates/server/src/api/game_records.rs | crates/server/src/api/http.rs | \
      crates/server/src/api/ranked.rs | crates/server/src/api/replays.rs | crates/server/src/api/results.rs | \
      crates/server/src/api/settings.rs | crates/server/src/battlegrounds/board.rs | \
      crates/server/src/battlegrounds/mod.rs | crates/server/src/battlegrounds/queue.rs | \
      crates/server/src/battlegrounds/records.rs | crates/server/src/daily/games.rs | \
      crates/server/src/daily/invites.rs | crates/server/src/daily/notify.rs | \
      crates/server/src/daily/told.rs | crates/server/src/economy/grants.rs | \
      crates/server/src/economy/idempotency.rs | crates/server/src/economy/packs.rs | \
      crates/server/src/economy/rewards.rs | crates/server/src/lobby/mod.rs | \
      crates/server/src/notifications/mod.rs | crates/server/src/puzzles/battles.rs | \
      crates/server/src/puzzles/daily.rs | crates/server/src/puzzles/mod.rs | \
      crates/server/src/puzzles/rush.rs | crates/server/src/social/challenges.rs | \
      crates/server/src/social/chat.rs | crates/server/src/social/live.rs | crates/server/src/social/mod.rs | \
      crates/server/src/social/reads.rs | crates/server/src/social/watch.rs) on db_store ;;
    crates/server/src/env.rs | crates/server/src/main.rs | crates/server/src/app.rs | \
      crates/server/src/api/catalog.rs | crates/server/Dockerfile | wrangler.jsonc | crates/server/.env.example | \
      crates/server/tests/deploy/*) on db_deploy ;;
    # The three db jobs' `pre-pull postgres` (#6611).
    scripts/pull-image.sh) on db_sql db_store db_deploy ;;
  esac

  case "$file" in
    *.rs | Cargo.toml | */Cargo.toml | Cargo.lock | clippy.toml | */clippy.toml | rustfmt.toml | */rustfmt.toml | rust-toolchain.toml | .cargo/*) on clippy ;;
  esac

  # What the pool probe's cards leg runs and reads (#6114).
  case "$file" in
    crates/cards/README.md | crates/cards/patches/pending/* | crates/cards/patches/technical.json) ;;
    crates/cards/* | crates/engine/src/testkit/pool_probe.rs | crates/tools/tests/pool_probe.rs | scripts/pool-probe.sh | \
      scripts/ci-shards.toml) on pool_probe ;;
  esac

  # The crate map, which acceptance.rs holds to `cargo metadata`. A file only crates/scans reads needs no
  # row: `scans` runs whatever changed.
  case "$file" in
    crates/server/.env.example) on rust_server rust_tools_wasm ;;
    # What `rust (checks)` holds, and no build or Rust test reads: `patches check` the pending fragments and
    # the technical notes, `comments check` the ceilings.
    crates/cards/patches/pending/* | crates/cards/patches/technical.json | crates/tools/comment-density.json) ;;
    # The engine's, the cards', the AI's and the tools' tests narrow to their own groups (#9719): only `.rs`
    # files, so the compiled-in fixtures keep the simulations on. In a `case` pattern `*` crosses `/`.
    crates/engine/tests/*.rs) on rust_engine_rules rust_engine rust_tools_wasm ;;
    crates/cards/tests/*.rs) on rust_cards rust_tools_wasm ;;
    crates/ai/tests/*.rs) on rust_ai rust_ai_slow rust_tools_wasm ;;
    crates/tools/tests/*.rs) on rust_tools_wasm ;;
    # Crate READMEs no Rust test reads (#9719): the tools' tests alone, like the tools' README. Named singly,
    # so the fuzz corpus README keeps the simulations on. `crates/scans/README.md` stays with no group.
    crates/engine/README.md | crates/cards/README.md | crates/ai/README.md | crates/run/README.md | \
      crates/shared/README.md | crates/wasm/README.md) on rust_tools_wasm ;;
    crates/ai/tests/*) on rust_ai rust_ai_slow rust_server rust_tools_wasm rust_sims ;;
    # The cards take their judge from the AI (R9991000), so its code reaches what theirs does.
    crates/engine/* | crates/cards/* | crates/ai/*) on $RUST ;;
    # The two migrations the tools' retcon tests read (r2532000, r3631001).
    crates/server/migrations/0068_v0_5_retcon.sql | crates/server/migrations/0087_v0_5_13_retcon.sql) on rust_server rust_tools_wasm ;;
    # `bot-api openapi`'s staleness test reads the v1 snapshot and the document it writes (R7864000).
    crates/server/tests/bot_api_v1.schema.json | apps/web/public/bot-api/*) on rust_server rust_tools_wasm ;;
    crates/server/*) on rust_server ;;
    # export_config.rs holds supabase.json's password_min_length to AUTH_PASSWORD_MIN_LENGTH (#2629).
    infra/supabase.json) on rust_server ;;
    # `crates/shared/*` leaves the simulations off (#9719); `crates/run/*` keeps them.
    crates/shared/*) on rust_server rust_tools_wasm ;;
    crates/run/*) on rust_server rust_tools_wasm rust_sims ;;
    # The scans themselves; the tools' tests build on the crate's library alone.
    crates/scans/tests/* | crates/scans/README.md) ;;
    # `crates/scans/*` leaves the simulations off (#9719): no simulated game reaches it.
    crates/scans/*) on rust_tools_wasm ;;
    # crates/tools/tests/tree.rs holds its command table to the built `jackioh`.
    crates/tools/README.md) on rust_tools_wasm ;;
    # The eighteen tools modules no simulated game reaches (#9719): the tools' tests alone, so a new module
    # defaults to on. `replay.rs` stays on: the simulations reach it through `carried.rs`.
    # `battlegrounds.rs` stays on: the fuzz gate's changed-content rotation forces pieces through it (#10255).
    crates/tools/src/board.rs | crates/tools/src/bot_api.rs | \
      crates/tools/src/bot_play.rs | crates/tools/src/duos_compare.rs | crates/tools/src/fx_census.rs | \
      crates/tools/src/legibility.rs | crates/tools/src/names.rs | crates/tools/src/perf.rs | \
      crates/tools/src/puzzle.rs | crates/tools/src/sample_size.rs | crates/tools/src/spec.rs | \
      crates/tools/src/spec_cards.rs | crates/tools/src/stats.rs | crates/tools/src/sweep.rs | \
      crates/tools/src/think.rs | crates/tools/src/trace.rs | crates/tools/src/win_probability.rs | \
      crates/tools/src/winrates.rs) on rust_tools_wasm ;;
    # The tools' perf corpus no simulated game reads (#9719); the fuzz corpus keeps the simulations on.
    crates/tools/perf-corpus/*) on rust_tools_wasm ;;
    # `crates/wasm/core/*` keeps the simulations on (#9719: `assault_sim.rs` calls two functions there);
    # the rest of `crates/wasm/*` leaves them off.
    crates/wasm/core/*) on rust_tools_wasm rust_sims ;;
    crates/tools/*) on rust_tools_wasm rust_sims ;;
    crates/wasm/*) on rust_tools_wasm ;;
    crates/*)
      echo "ci-scope: $file is in no crate the map knows, running every Rust group" >&2
      on $RUST
      ;;
    apps/web/src/wire/*) on rust_engine rust_server rust_tools_wasm ;;
    # export_routes.rs holds the Worker's list of the server's routes to the router (R6003000).
    apps/edge/src/serverRoutes.ts) on rust_server ;;
    # export_alerts.rs holds the Worker's alert constants to the server's config.rs.
    apps/edge/src/alertConstants.ts) on rust_server ;;
    # client_errors.rs holds the web's trigger union to the server's config.rs.
    apps/web/src/net/clientErrors.ts) on rust_server ;;
    # runs.rs holds the web's finished-run path, mode union and body keys to the server's route and validation.
    apps/web/src/net/runCounts.ts) on rust_server ;;
    # The CORS preflight's header hold reads what `send()` sets (#6858).
    apps/web/src/net/api.ts) on rust_server ;;
    # The cards' tests read these, spec/08-catalog/ a note a subsection (radiant_stats.rs).
    docs/radiant-audit.md | docs/tune-audit.md | docs/card-classes.md | spec/07-tokens.md | spec/01-overview.md | spec/08-catalog/*) on rust_cards ;;
    # The run crate's solver tests read the §17.4 lane-keyword row at compile time (solve_tests.rs).
    spec/17-puzzles.md) on rust_server rust_tools_wasm rust_sims ;;
    e2e/support/config.ts | e2e/support/tasks/index.ts | e2e/support/tasks/rateLimits.ts) on rust_server ;;
    # The tools' legibility tests read each recorded scenario (#8518), and so do the web's of the cause beats (#8519).
    e2e/fixtures/legibility/*) on rust_tools_wasm web ;;
    # The catalog version's sites, which the tools' patches tests read, and shadow_ban.rs's reports of record.
    apps/web/.env.production | training/history/sweep-*.md) on rust_tools_wasm ;;
    training/history/hand.jsonl) on rust_ai ;;
    analysis/fixtures/sweep-verdict.jsonl | analysis/fixtures/sweep-verdict.expected.json) on rust_ai_slow ;;
    apps/web/src/audio/voice-text.json | apps/web/src/audio/card-audio.json5) on rust_tools_wasm ;;
    apps/web/src/game/cardModes.json) on rust_tools_wasm ;;
    scripts/ci-shards.toml) on $RUST ;;
    # The tools' fuzz tests hold the daily fuzz to its shards and minutes there (R6079000).
    scripts/super-limits.toml) on rust_tools_wasm rust_sims ;;
    # The fuzz slice's own logic (`rust (fuzz slice k/K)`), which runs on this line.
    scripts/fuzz-slice.sh) on rust_sims ;;
    # crates/tools/tests/pool_probe.rs reads PROBE_START and PROBE_END from it and holds its report to them (#6874).
    # crates/tools/tests/triage.rs runs both (#9181).
    # The two fuzz modules hold their reports to failures.py's patterns.
    scripts/failures.py) on rust_tools_wasm rust_sims ;;
    scripts/findings.py | scripts/pool-probe.sh) on rust_tools_wasm ;;
    # crates/tools/tests/battlegrounds_daily.rs runs it on what GitHub answers (#9956).
    scripts/battlegrounds-daily.py) on rust_tools_wasm ;;
    # crates/tools/src/comments.rs runs both halves of `comments diff`; its go_* tests run the Go one (#5723).
    scripts/comments-go.go | scripts/comments-ts.mjs) on rust_tools_wasm ;;
    analysis/fixtures/dev-40.jsonl | analysis/fixtures/live-40.jsonl | analysis/fixtures/games.report.json) on rust_tools_wasm ;;
    analysis/fixtures/counts.jsonl | analysis/fixtures/counts.report.json) on rust_tools_wasm ;;
  esac

  # A manifest can add a dependency, or a feature cargo unifies over the workspace the tools' build compiles.
  # The shared, scans and wasm manifests keep the simulations on (#9719): the case takes its first match.
  case "$file" in
    crates/shared/Cargo.toml | crates/scans/Cargo.toml | crates/wasm/Cargo.toml) on rust_tools_wasm rust_sims ;;
    crates/*/Cargo.toml) on rust_tools_wasm ;;
  esac

  # web: everything but what no web test, build or typecheck reads. A server or tools file here is one a web or
  # Worker test reads, and every cargo command that builds the WASM loads each manifest.
  case "$file" in
    crates/server/Cargo.toml | crates/tools/Cargo.toml) on web ;;
    crates/server/src/env.rs | crates/server/src/app.rs | crates/server/Dockerfile | crates/server/tests/deploy/* | crates/engine/tests/fixtures/*) on web ;;
    # apps/edge's config.test.ts holds the loading check's step count to api/stats.rs's (R6165000) and reads
    # config.rs too; the alert constants are generated from config.rs (export_alerts.rs), not read.
    crates/server/src/config.rs | crates/server/src/api/stats.rs) on web ;;
    # i18n.test.ts reads the engine's Call to Chaos labels and modifier labels (R711000).
    crates/engine/src/view_for.rs | crates/engine/src/subsystems/*) on web ;;
    crates/server/tests/fixtures/practice-claim.json) on web ;;
    # i18n.test.ts holds the series refusals the client translates to the words this file sends (#10129).
    crates/server/src/api/series.rs) on web ;;
    # language-data.test.ts reads the made-up language's card words (R9596000).
    crates/tools/tests/fixtures/language.json) on web ;;
    crates/server/* | crates/tools/* | crates/scans/* | crates/*/README.md) ;;
    crates/engine/tests/* | crates/cards/tests/* | crates/ai/tests/* | crates/wasm/tests/* | crates/shared/tests/*) ;;
    training/file-day.sh | training/file-production.sh | training/file-staging.sh | training/gather-due.sh | training/gather-alert.sh) on web ;;
    # apps/edge's amplify.test.ts holds it to the pages' and the server's settings (#9324).
    infra/cloudflare.json | infra/amplify/amplify.jsonc) on web ;;
    docs/* | training/* | reviews/* | analysis/* | infra/*) ;;
    SPEC.md | BUILD.md | REVIEW.md | README.md | ARCHITECTURE-CCG.md | JackiOh_*.md) ;;
    scripts/fuzz-slice.sh | scripts/comments-go.go | scripts/pool-probe.sh | scripts/battlegrounds-daily.py | \
      scripts/mutants.sh | scripts/mutants-runner.sh) ;;
    *) on web ;;
  esac

  # What the two promotion tests run and read, and what any web test runs on.
  case "$file" in
    scripts/promote-production.sh | apps/web/src/net/promote-production.test.ts) on web web_promote ;;
    scripts/promote-staging.sh | scripts/staging-fix.sh | apps/web/src/net/promote-staging.test.ts) on web web_promote ;;
    package.json | apps/web/package.json | pnpm-lock.yaml | pnpm-workspace.yaml | .nvmrc) on web web_promote web_audio web_fx ;;
    vitest.config.ts | apps/web/vitest.config.ts | apps/web/src/test/*) on web web_promote web_audio web_fx ;;
  esac

  # The web's tests the shards leave out, each on its own folder (#6013).
  case "$file" in
    apps/web/src/audio/* | apps/web/public/audio/*) on web web_audio ;;
    apps/web/src/fx/* | apps/web/src/cards/art/*) on web web_fx ;;
    # A card's cost and rarity set its animation's scale, which the fx layer's notes print (#10291).
    crates/cards/catalog.json) on web web_fx ;;
    # The plugin that parses both folders' `.json5` tables (#9418).
    apps/web/json5-tables.ts) on web web_audio web_fx ;;
  esac

  # e2e boots jackioh-server itself, behind no Worker, and runs two commands of the `jackioh` binary, `replay`
  # and `catalog-version` (#4219): the four tools sources they run keep it on (acceptance.rs holds the list);
  # the rest of crates/tools/src/ and the fuzz's and the perf's records do not.
  case "$file" in
    crates/engine/tests/golden/*) on e2e ;;
    crates/*/tests/* | crates/*/README.md | apps/web/*.test.ts | apps/web/*.test.tsx) ;;
    crates/scans/* | crates/cards/patches/pending/* | crates/cards/patches/technical.json) ;;
    docs/* | spec/* | training/* | reviews/* | analysis/* | infra/*) ;;
    SPEC.md | BUILD.md | REVIEW.md | README.md | ARCHITECTURE-CCG.md | JackiOh_*.md) ;;
    crates/server/Dockerfile | wrangler.jsonc | apps/edge/* | eslint.config.js | eslint-suppressions.json | vitest.config.ts) ;;
    scripts/browse.sh | scripts/patches-ship.sh | scripts/promote-production.sh | scripts/promote-staging.sh | scripts/staging-fix.sh | \
      scripts/server-image.sh | scripts/deploy-rollback.sh | scripts/worktree.sh | scripts/pool-probe.sh) ;;
    scripts/fuzz-slice.sh | scripts/comments-go.go | scripts/pull-image.sh | scripts/battlegrounds-daily.py | \
      scripts/mutants.sh | scripts/mutants-runner.sh) ;;
    bot/web-gate.mjs) ;;
    crates/tools/src/main.rs | crates/tools/src/replay.rs | crates/tools/src/catalog.rs | crates/tools/src/patches.rs) on e2e ;;
    crates/tools/src/* | crates/tools/fuzz-corpus/* | crates/tools/perf-corpus/*) ;;
    *) on e2e ;;
  esac
done

# The daily tests of the Rust sources the diff changes (#6013, #6014): one that holds an
# `#[ignore = "daily: …"]` test at the head. Not the pool probe's, which has no row yet (#6013). Each
# such source turns on its part's line too (#6182), by the folders of daily_tests.py's PARTS.
daily_ai=
daily_tools=
daily_others=
fuzz=crates/tools/src/fuzz.rs
duos=crates/tools/src/duos_fuzz.rs
battlegrounds=crates/tools/src/battlegrounds/fuzz.rs
fuzz_changed=false
duos_changed=false
battlegrounds_changed=false
for file in $files; do
  case "$file" in
    crates/tools/tests/pool_probe.rs) ;;
    crates/ai/*.rs) daily_ai="$daily_ai $file" ;;
    crates/tools/*.rs) daily_tools="$daily_tools $file" ;;
    crates/*.rs) daily_others="$daily_others $file" ;;
  esac
  case "$file" in
    crates/engine/src/testkit/invariants.rs | crates/engine/src/testkit/seams.rs) on fuzz_full ;;
    "$fuzz") fuzz_changed=true ;;
    "$duos") duos_changed=true ;;
    "$battlegrounds") battlegrounds_changed=true ;;
  esac
done
# Whether one of the sources in $1 holds a daily test at the head: the mark as an attribute, at the
# start of a line, as daily_tests.py's MARK_LINE reads it (a comment that quotes it, as acceptance.rs's
# header does, holds none).
holds_daily() {
  # shellcheck disable=SC2086 # $1 is one path a word, and `set -f` is on.
  [ -n "$1" ] && git grep -q -E -e '^[[:space:]]*#\[ignore = "daily:' "$head" -- $1 2>/dev/null
}
if holds_daily "$daily_ai"; then on daily_tests daily_tests_ai; fi
if holds_daily "$daily_tools"; then on daily_tests daily_tests_tools; fi
if holds_daily "$daily_others"; then on daily_tests daily_tests_others; fi

# What the slice's waves run is each one's driver above its test module (#6014, #8061, #10731): the line
# of the file's `mod tests` at the start of a line, in the diff's old side (the merge base's file)
# and in the head's. The optional `pub…` prefix matches `pub(crate) mod tests`, and the line
# anchor keeps indented inner modules from matching. A file with no such line on either side
# (added, removed, or its tests moved out) counts whole.
tests_at() {
  git show "$1:$2" 2>/dev/null | grep -n -E '^(pub[^ ]* )?mod tests \{' | head -n 1 | cut -d: -f1
}
# Whether the diff touches $1 above its test module, whose boundary sits at $2 (old side) and $3
# (new side).
above_tests() {
  git diff --no-renames -U0 "$base...$head" -- "$1" 2>/dev/null | awk -v old="$2" -v new="$3" '
    /^@@ / {
      was = 1; if (split(substr($2, 2), a, ",") == 2) was = a[2]
      now = 1; if (split(substr($3, 2), b, ",") == 2) now = b[2]
      if ((was > 0 && a[1] + 0 < old + 0) || (now > 0 && b[1] + 0 < new + 0)) above = 1
    }
    END { exit above ? 0 : 1 }'
}
# Whether the diff touches the driver $1 above its test module.
driver_trips() {
  driver_old=$(tests_at "$(git merge-base "$base" "$head" 2>/dev/null)" "$1")
  driver_new=$(tests_at "$head" "$1")
  if [ -z "$driver_old" ] || [ -z "$driver_new" ]; then
    return 0
  fi
  above_tests "$1" "$driver_old" "$driver_new"
}
if [ "$fuzz_changed" = true ] && driver_trips "$fuzz"; then
  on fuzz_full
fi
if [ "$duos_changed" = true ] && driver_trips "$duos"; then
  on fuzz_full
fi
if [ "$battlegrounds_changed" = true ] && driver_trips "$battlegrounds"; then
  on fuzz_full
fi

# A spec the diff adds (#6014): three runs of it, and three passes, before it merges. `--no-renames`
# counts a spec moved to a new name as added, which runs it three times too.
if [ -n "$(git diff --no-renames --name-only --diff-filter=A "$base...$head" -- \
  'e2e/cypress/e2e/*.cy.ts' 'e2e/cypress/component/*.cy.tsx' 2>/dev/null)" ]; then
  on e2e_new
fi

emit
