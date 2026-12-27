#!/bin/sh
# `sh scripts/ci-scope.sh <base> <head>`: prints one `<name>=true|false` line per job it scopes,
# which ci.yml's `changes` job appends to $GITHUB_OUTPUT. In order:
#
#   full               every job but `bot selftest` (ci.yml's `changes` job scopes it, `bot`); false
#                      only for a diff of skip-list files
#   db                 true when any of the three below is (the `db` job, as one line)
#   db_sql             the sql invariants (crates/server/tests/sql/run.sh)
#   db_store           the store contract against Postgres (crates/server/tests/db/run.sh)
#   db_deploy          the deploy rehearsal (crates/server/tests/deploy/rehearse.sh)
#   clippy             `rust (fmt, clippy)`
#   rust_engine_rules  the group `engine rules`, and so on: each `rust_<group>` is one of
#   rust_engine        .github/ci/rust-test.toml's groups, by its `scope` (`tools, wasm` is
#   rust_cards_lib     `rust_tools_wasm`;
#   rust_cards         `rust_engine` also runs `engine golden`, `rust_engine_rules` `engine
#   rust_server        rules 2` and `engine rules 3`, and `rust_server` `server api` and `server
#                      practice`). A group compiles in its build's
#                      `rust (build tests <build>)` and runs in a `rust (test <job>)` (#6040); each
#                      of those jobs runs when any of its groups' lines is not `false`
#   rust_ai
#   rust_ai_slow
#   rust_tools_wasm
#   rust_sims          the simulations (#9215): `tools fuzz`, `tools duos, selfplay`, `tools assault`
#                      and, off a pull request, the fuzz slice (ci.yml's `rust (fuzz slice k/K)`)
#   jackioh_build      `rust (release build jackioh)`, and
#   jackioh_checks     `rust (checks, fuzz 200)`'s catalog, patches and spec checks and its 200 seeds
#                      (#6039): both `true` whenever `full` is, whatever changed. They are lines so that
#                      a push to main can turn off the checks its merge-queue build passed
#                      (.github/ci/main_scope.py), and keep the build, whose binary main's run caches
#                      for the classifier. `rust (release build jackioh-server)` runs on `e2e`, the one
#                      job that boots it
#   daily_tests        a pull request's run of the tests marked `#[ignore = "daily: …"]` in the Rust
#                      sources it changes (#6013, #6014): on when any of the three below is
#   daily_tests_ai     `rust (daily tests, ai)`, those of crates/ai/ (#6182)
#   daily_tests_tools  `rust (daily tests, tools)`, those of crates/tools/
#   daily_tests_others `rust (daily tests, others)`, those of every other crate
#   pool_probe         `rust (pool probe, cards k/K)`, a pull request's run of the cards' tests with every
#                      random pool rotated (scripts/pool-probe.sh --shard, #6114), for a change to the cards
#                      or to the probe
#   fuzz_full          `rust (fuzz, daily size k/4)`, a pull request's run of the daily fuzz at its daily
#                      size, for a change to an invariant, a seam or what `jackioh fuzz` runs (#6014)
#   web                `web (typecheck, eslint)` and `web (unit k/4)`; the WASM modules and the client
#                      build run on `web` or `e2e`
#   web_promote        `web (left out)`'s run of
#                      apps/web/src/net/promote-production.test.ts, which the shards leave out (the
#                      daily super run runs it whatever changed)
#   web_audio          `web (left out)`'s run of the audio layer's tests (apps/web/src/audio/), which the
#                      shards leave out and super.yml's `web-extra` runs daily whatever changed (#6013)
#   web_fx             the same, for the fx layer's tests (apps/web/src/fx/) and the card art
#                      convention test (apps/web/src/cards/art/convention.test.ts, #6013)
#   e2e                `e2e smoke`
#   e2e_new            `e2e smoke (new specs, run k/3)`, a pull request's three runs of each e2e or component
#                      spec it adds (#6014)
#
# ci.yml's `changes` job runs `main`'s copy of this script, the base's, not a pull request's own
# (#2986): an edit here scopes the pull requests after it lands, never the one that makes it, which
# runs every job (this script changed) and any line only its copy declares in `LINES=`, as `true`
# (read, never run). Keep `LINES=` one line of names.
#
# ci.yml's `changes` job exports every line and each job runs on its own (#751): a job-level `if:`
# for a job of its own, and for a matrix entry (`rust-test`'s groups, `db-suite`'s suites,
# `web-left-out`'s parts, `rust-build`'s binaries), whose job-level `if:` cannot see `matrix`, a
# matrix the `changes` job builds without the entries whose lines are all `false`
# (.github/ci/matrix.py, #6084), so such an entry starts no job. Each summary job accepts a skip
# only when the skipped piece's own line says `false`, or the matrix it was given is empty.
#
# `full=false` means every file the pull request changes sits on the SKIP list below, which holds
# only paths that no CI job other than `bot selftest` ever reads (ci.yml's `changes` job scopes that
# check on its own, #1455): the night bot's code and its switches, the agent instruction files (CLAUDE.md, AGENTS.md,
# GEMINI.md, CONTRIBUTING.md: code cites them in comments and nothing opens them), the repository's
# meta that only GitHub reads (the issue forms, the pull request template, CODEOWNERS), and the
# training docs (training/*.md: people and the bots read them, no job does; training/history/ is not
# among them), and the notebooks' project, analysis/
# (#445: no file in crates/, apps/, e2e/, spec/ or a per-pull-request job reads it; super.yml's
# `notebooks` job runs its tests once a day), but for the five record files and reports of
# analysis/fixtures/ that the tools' R1994000 test holds `stats report --games` to, the two sweep-verdict.*
# files that the AI slow tests' r390_sweep_verdict test holds `sweep_verdict` to, and the
# dev-40.report.json that its `format-json --check` holds to the record-per-line layout (R5289000), and the
# mutation-testing config, which mutants.yml runs and checks on its own trigger
# (.cargo/mutants.toml). Nothing in crates/, apps/, e2e/ or spec/ reads it: only comments
# name it (.github/mutants-floor.txt's header, mutants.yml itself), and no per-pull-request
# job runs it (`grep mutants .github/workflows/ci.yml` finds nothing). A later CI job that
# starts reading it must take it off the list in the same pull request. scripts/mutants.sh and
# scripts/mutants-runner.sh used to sit here too, but the tools' shellcheck tests read both
# (acceptance.rs's `shell_scripts_pass_shellcheck` and `shellcheck_skip_list_has_no_clean_script`),
# so a diff of either runs the tools group, through the `*.sh` case below (#7244). So is CI's time
# budget, .github/ci/duration.py (#6033): ci-duration.yml runs it from the default branch after a
# merge-queue build, `bot selftest` tests it (bot/tests/test_ci_duration.py), and nothing in crates/,
# apps/, e2e/ or spec/ names it; a change to ci-duration.yml itself runs `web`, as below.
# Nothing a test, a build or a check reads is on the list, and nothing under crates/: ci.yml's
# `rust (classify)` (#1370) reads every change to the cards, the engine and the AI, and runs exactly
# when `full` does. The other docs are
# not: `spec check` reads spec/, the radiant-standard test reads docs/radiant-audit.md, the tune audit's docs/tune-audit.md (#8854), the stats audit's docs/stats-audit.md (#8856), the catalog
# test reads spec/07-tokens.md's table of tokens and, with spec/01-overview.md, its totals (the census
# test), radiant_stats.rs reads spec/08-catalog/, web tests
# read spec/06-keywords/ and spec/05-card-types.md, and the tools' test of shadow_ban.rs
# reads training/history/'s sweep-*.md reports. A
# `full=false` diff prints every other line false too.
#
# Seven workflows are not on the list although only the bots and GitHub run them: bot-commands.yml,
# bot-night.yml, squishy-run.yml, squishy-commands.yml, triage.yml, ci-duration.yml and pr-title.yml.
# apps/web/src/net/env-production.test.ts reads every file of .github/workflows/ (R4701000, R1933001,
# R1933000), so each runs `web` alone (#5002).
#
# Past the skip list, each changed file turns lines on, and a line no file turned on is false:
#
#  - A diff in which every file is one `cargo jackioh patches ship` or `patches cut` writes runs `full`
#    and only rust_cards_lib, rust_cards, rust_server, rust_tools_wasm and rust_sims, plus web when
#    apps/web/.env.production is in it (#4094, an owner-decided cut of per-pull-request coverage: the
#    WASM module and the client embed the catalog, yet web, e2e, the engine's and the AI's groups and every
#    db line stay off; the push to `main` and the daily super run still run everything). Those files are
#    crates/cards/patches/'s deltas/, order.json, patches.json, shipped.json, index.json, card_metrics/,
#    records/ and pending/ (R5268000), crates/server/.env.example and apps/web/.env.production, and both patches.json and
#    shipped.json must be in the diff, as no other pull request edits them. Any other file in the diff
#    scopes as below.
#  - Run web alone: the seven workflows above, so a diff of only these runs `full` and `web` (#5002);
#    the case sits ahead of the `.github/` one below.
#  - Run everything but the db suites: the workspace's Cargo.toml, Cargo.lock, rust-toolchain.toml,
#    .cargo/ but .cargo/mutants.toml, anything under .github/ that is not on the skip list or one of those seven, and this script.
#  - infra/ (#8591): infra/cloudflare.json turns web on (apps/edge's config tests and
#    env-production.test.ts read it, #4011, R8150006) and infra/supabase.json rust_server
#    (export_config.rs reads it); ci.yml's own `bot` line takes infra/github.json and infra/README.md,
#    which bot/go/tests reads. No e2e line turns on for any of it.
#  - The db suites, each on what its script exercises (each script's header says): the migrations
#    all three; tests/sql/ the sql invariants; the store (src/db/), the Supabase bootstrap
#    (tests/db/bootstrap.sql), the server's manifest and Cargo.lock the store contract and the deploy
#    rehearsal, and so do the shared crate's source and manifest (`jackioh-shared`, whose series rows
#    and frozen decks the store writes and whose build the image copies, #3098); the rest of tests/db/,
#    tests/store/ and what they compile with (tests/server_store.rs
#    and tests/support/test_app.rs, the one support module it takes) and what its seed test reads
#    (the real catalog.json and the shipped sets, catalog_types.rs) the store contract; so does every
#    server source outside src/db/ that runs SQL on Postgres (#8554): each module's store.rs and
#    *_store.rs (the admin, Bot API, Duos, economy, lobby and notifications stores), admin/daily.rs,
#    runs.rs, cli/seed_accounts.rs and the catalog's seeding, cli/seed_catalog.rs (acceptance.rs
#    holds every file under crates/server/src that names `sqlx::query` or `sqlx::raw_sql` to
#    db_store); the server's
#    boot path (main.rs, app.rs, env.rs, the catalog's seeding, and its route, which the deploys'
#    live check polls), the Dockerfile, wrangler.jsonc (the image, its build context and the
#    server's settings, which the rehearsal reads as wrangler builds and runs them),
#    crates/server/.env.example (the catalog version it boots on) and tests/deploy/ the deploy
#    rehearsal. A suite
#    a pull request leaves runs in the daily super run (CLAUDE.md, CI), and its skip
#    passes the check.
#  - clippy: any Rust source, manifest, lockfile, clippy.toml, rustfmt.toml, the toolchain or
#    .cargo/ but .cargo/mutants.toml.
#  - The Rust test groups follow the crate graph (`cargo metadata`, dev-dependencies included): a
#    group runs when the change is in a crate it tests or in any crate those build on. The engine or
#    the cards run every group (the engine's tests build on the cards and read their catalog); the AI
#    runs its two groups (ai and ai slow), server and tools, wasm; the server runs
#    server; tools and wasm run tools, wasm; the shared crate (`jackioh-shared`, which the server builds on, #3098) runs server and tools, wasm.
#    A crate the map does not know runs every group. A crate's Cargo.toml also runs tools, wasm,
#    whose acceptance test holds this map to `cargo metadata`, so a new path dependency is checked
#    on the pull request that adds it.
#  - The files outside a crate that its tests read run that crate's groups: apps/web/src/wire/
#    (the engine's and the server's export tests write it, and jackioh-wasm-core's constants test reads
#    engineConfig.ts, #3093) engine and server, and tools, wasm; docs/radiant-audit.md
#    (radiant_standard.rs), docs/tune-audit.md (tune_audit.rs, #8854), docs/stats-audit.md (tools, wasm: acceptance.rs, #8856), spec/07-tokens.md (the catalog test's table of tokens, R1177001, and its totals with spec/01-overview.md's) and
#    spec/08-catalog/ (radiant_stats.rs, a row's two Radiant stats cells, #3804) cards, the folder tools, wasm too
#    (acceptance.rs holds radiant_stats.rs's list of its notes to it); docs/'s set briefs (acceptance.rs reads
#    each one's banner, #6054) tools, wasm; e2e/support/config.ts, and e2e/support/tasks/'s index.ts and
#    rateLimits.ts (R7887000) (the server's tests/api/e2e.rs) server;
#    crates/server/.env.example and apps/web/.env.production (the catalog version's sites, which the
#    tools' patches tests read; the ship case above takes precedence) tools, wasm, the first as well as server; crates/server/tests/'s
#    actor/, api/, bots/, loops/ and support/ run server only because the server binary checks their
#    shared helpers itself (#2385). If a later acceptance.rs scan reads those trees, its added lines
#    must match a reader call, `CARGO_MANIFEST_DIR`, `#[ignore` or `preview_sets(` in the grep below
#    before tools, wasm may remain off. crates/server/migrations/0068_v0_5_retcon.sql and
#    0087_v0_5_13_retcon.sql (the tools' r2532000 and r3631001 retcon tests read them through
#    repo_root().join(MIGRATIONS_REL), #4157) tools, wasm as well as server; and
#    packages/, apps/server/ and ladder/ (acceptance.rs's V28) tools, wasm; training/history/sweep-*.md
#    (the tools' test that holds crates/ai/src/shadow_ban.rs to its reports of record) tools, wasm;
#    crates/server/tests/bot_api_v1.schema.json and apps/web/public/bot-api/ (the Bot API's v1 snapshot,
#    which the server's tests keep, and the openapi.json the tools write from it, R7864000) server and tools, wasm;
#    training/history/hand.jsonl (the AI's test that holds generation.json to its history line, R4921000)
#    ai;
#    analysis/fixtures/'s sweep-verdict.jsonl and sweep-verdict.expected.json (the AI's r390_sweep_verdict test
#    holds `sweep_verdict` to the rows, as `load_sweep_pass2`'s test does) ai slow (shadow_ban.rs is in ai_slow.rs);
#    analysis/fixtures/'s dev-40.jsonl, live-40.jsonl, games.report.json, counts.jsonl and
#    counts.report.json (the tools' test that holds `stats report --games` to them, R1994000) tools,
#    wasm; analysis/fixtures/dev-40.report.json and apps/web/src/audio/voice-manifest.json (the
#    tools' acceptance.rs runs `format-json --check` on them, R5289000) tools, wasm;
#    apps/web/src/audio/voice-text.json (the
#    tools' export_card_text.rs writes it from crates/cards/card-text.yaml, #2498) tools, wasm;
#    apps/web/src/audio/card-audio.json5 (the same test holds its whenever sounds to the scripts'
#    trigger conditions, R5194002) tools, wasm; and
#    apps/web/src/game/cardModes.json (the tools' export_card_modes.rs writes it from the card
#    scripts, #2646) tools, wasm; apps/web/src/fx/wins/winCards.json (the tools' acceptance.rs holds
#    every card script that can win the game to it, R7053000) tools, wasm;
#    apps/web/src/routes/terms.tsx (acceptance.rs holds its AI section to PUZZLES_OPEN, R8359003, and
#    to production's BATTLEGROUNDS in wrangler.jsonc, R9257005) and wrangler.jsonc tools, wasm;
#    and spec/15-dungeon-run.md, spec/16-infinite-assault.md,
#    spec/17-puzzles.md, spec/18-battlegrounds.md and spec/README.md (acceptance.rs holds the first four's
#    tables of constants to crates/run/src/config.rs, and the fifth's map to them, B33, #4584, #8352)
#    tools, wasm. scripts/ci-shards.toml, the shard counts of ci.yml's sharded jobs (#3072), runs
#    every Rust group, and web and e2e as any file outside the lists below does, so a count it
#    changes is seen running. scripts/super-limits.toml, the super run's shard counts and time limits
#    (#6079), runs tools, wasm and the simulations, whose fuzz tests hold the day's seeds to its `fuzz`
#    count and minutes (R6079000). scripts/fuzz-slice.sh, the logic of the merge queue's fuzz slice
#    (ci.yml's `rust (fuzz slice k/K)`, which runs on rust_sims), runs rust_sims and rust_tools_wasm and
#    nothing else: no web or e2e job reads it. Every shell script outside bot/, .github/, .harness/
#    and .squishy/ also runs tools, wasm, whose acceptance test runs shellcheck over them (#6298).
#    scripts/comments-go.go and scripts/comments-ts.mjs, the
#    Go and TypeScript halves of `cargo jackioh comments diff`, which crates/tools/src/comments.rs runs
#    through a root passed in (its go_* tests run the Go one, #5723), run tools, wasm: the Go half
#    nothing else, the TypeScript half web and e2e as well, as any file outside the lists below does
#    (web's comments-diff.test.ts runs it).
#  - rust_sims is on for what a simulated game is built from or its tests read: the engine, the cards,
#    the AI, the run, the shared logic, the tools and the WASM crates (their README, the comment ceilings
#    and the files only acceptance.rs reads aside), the manifests and the toolchain, and the three
#    scripts/ files its map names. The scans below turn on rust_tools_wasm alone (#9215).
#  - acceptance.rs (tools) also scans every source under apps/, crates/ and e2e/ for a Markdown read
#    (V23), every Rust source for a file it includes from outside its crate, every Rust source for
#    an `#[ignore]` that does not say it runs daily, and every Rust source for a preview of sets that
#    all ship (#2257), and holds each crate's and app's comment density to its ceiling in
#    crates/tools/comment-density.json (#5312), so a diff there that adds a line holding a reader call
#    (`readFileSync(`, `include_str!(`, `include_bytes!(`, `read_to_string(`), `CARGO_MANIFEST_DIR`,
#    `#[ignore`, `preview_sets(`, a comment marker (`//`, `/*`) or a line that starts with `*` (the
#    continuation of a block or JSDoc comment) runs tools, wasm, and so does a diff
#    that removes a line that is not a comment from a Rust or TS/JS source under apps/ or crates/: it
#    raises that unit's density without adding a line (the merge queue runs this script too, so nothing
#    else would catch it before main's push). R5715000's scan also reads every source under
#    crates/server/src for a password that reaches a log, a message, a bind or a debug print, so a
#    line added there that names `password` (in any case) or holds `derive(` runs tools, wasm (#5863);
#    its db scan holds every source there that runs SQL through sqlx to db_store's map (#8554), so a
#    line added there that names `sqlx::query`, `sqlx::raw_sql` or `sqlx::Executor`, or starts a
#    `use sqlx::` import, runs tools, wasm too.
#    A text line added inside a block comment that starts
#    with no `*` and no marker is the one rise this does not see; the daily run is its backstop.
#  - web runs for everything but what no web test, build or typecheck reads: the server's and the
#    tools' crates (except each manifest, which every cargo command loads, and the files
#    the web's tests read there: env.rs, app.rs (whose probe routes apps/edge's config test holds),
#    config.rs, api/stats.rs (whose load steps it holds, R6165000),
#    the Dockerfile, tests/deploy/, the practice claim fixture,
#    tests/fixtures/practice-claim.json, which the worker's claim test plays), every crate's README, the
#    engine's, the cards', the AI's, the shared crate's tests (its source and data run it: the shared crate's
#    quest pool, quests.json, has titles the quests panel's test holds to zh-CN, #3104) and the WASM crate's tests (except the engine's tests/fixtures/,
#    which two web tests read), docs/, training/ (but training/file-day.sh,
#    training/file-production.sh, training/file-staging.sh, training/gather-due.sh and training/gather-alert.sh,
#    which env-production.test.ts holds to R1933001, R5335000, R5363000 and R5664000), reviews/, analysis/, infra/ but
#    infra/cloudflare.json (#4011) and the top-level
#    Markdown. The Worker in front of the server, apps/edge/, and wrangler.jsonc are among what it
#    runs for: the job lints, typechecks and tests the Worker, and cloudflare-config.test.ts reads
#    the file.
#  - web_promote runs for what promote-production.test.ts and promote-staging.test.ts run and read:
#    scripts/promote-production.sh, scripts/promote-staging.sh and scripts/staging-fix.sh (which the
#    second sources and super.yml's report runs, #6011), the workflows they read (under
#    .github/, so every job runs), and the tests themselves,
#    and for what any web test runs on (the root and the web's package.json, the lockfile, the pnpm
#    workspace, .nvmrc, both vitest configs and apps/web/src/test/). It turns `web` on too, so the
#    job that runs it runs.
#  - web_audio and web_fx run for their own folders (#6013), as `web_promote` does for its tests: web_audio
#    for apps/web/src/audio/ (its tests, the sound tables and the voice, music and card-audio manifests
#    in it) and apps/web/public/audio/ (the recorded voice and music those tests hold to the manifests),
#    web_fx for apps/web/src/fx/ and apps/web/src/cards/art/ (the convention test reads the art's
#    manifest and recipes there), each for the workflows (under .github/, so every job runs), this script,
#    apps/web/json5-tables.ts (the plugin that parses both folders' tables, #9418)
#    and what any web test runs on (the list `web_promote` names). Each turns `web` on too, so the job that
#    runs it runs. Nothing else does: a new card's catalog entry, which breaks the asset tests on Linux
#    until its assets are rendered, leaves both off, so a card's pull request is not held to its art.
#  - daily_tests runs for a Rust source under crates/ the diff changes that holds, at the head, a test
#    marked `#[ignore = "daily: …"]` (#6013: the daily tests of a module run when the diff touches the
#    module they sit in; #6014: a daily test a pull request adds or changes runs before it merges).
#    ci.yml's `rust (daily tests, <part>)` then runs those files' daily tests and no others
#    (.github/ci/daily_tests.py), on the pull request and never in the merge queue, in one job per part
#    whose line is on (#6182): crates/ai/'s, crates/tools/'s and every other crate's, the folders
#    daily_tests.py's PARTS names, so a diff of one part starts one job; each runs what fits its budget
#    by the times in .github/ci/daily-times.toml (#6114). Not the pool probe's
#    (crates/tools/tests/pool_probe.rs), which rebuilds whole suites: pool_probe runs its cards leg.
#  - pool_probe runs for a change under crates/cards/ but its README, and for the probe itself (its two
#    sources, scripts/pool-probe.sh and its shard count, #6114): the change that adds a card to a pool,
#    or a test that pins where a roll lands, fails the probe there, not in the next day's run (#5166).
#    `rust (pool probe, cards k/K)` runs the cards' tests under the feature in shards
#    (scripts/ci-shards.toml's [probe] cards), on the pull request and never in the merge queue.
#  - fuzz_full runs for crates/engine/src/testkit/invariants.rs and seams.rs, and for a change to
#    a fuzz wave's driver above its tests (#6014, #8061): crates/tools/src/fuzz.rs (the 1v1 waves)
#    and crates/tools/src/duos_fuzz.rs (the Duos wave). Each file's `mod tests` line at the start
#    of a line (an optional `pub…` prefix matches `pub(crate) mod tests`) opens its test module,
#    everything above it is what `jackioh fuzz` runs (the monitor, the driver, the decks and
#    handicaps it deals), and a hunk that starts above that line, in the base's file or the head's,
#    turns the line on. A change to a driver's tests alone (the top-up test among them) does not,
#    nor does a card script: a new invariant merged on 200 seeds twice failed dozens of the daily
#    run's (#3800, #4599), and this plays the daily wave on the pull request that changes one.
#    A test-only helper above the module trips it too: helpers there are rare and behavior-adjacent,
#    the safe direction.
#  - e2e runs for everything but what neither the client, the server, the `jackioh` binary (of whose
#    commands it runs two: `replay`, whose specs 01 and 13 fold the browser's game, and `catalog-version`,
#    which the shard action runs to boot the server) nor a spec reads: every crate's tests (except the
#    engine's tests/golden/, whose hotseat fixture tools' `replay` includes) and README, the tools' sources but the four those commands run (#4219: main.rs,
#    which dispatches them, replay.rs, catalog.rs, whose run_version is `catalog-version`, and patches.rs,
#    whose `js` parser and repo_root it calls) and the fuzz's and the perf corpus's records
#    (crates/tools/fuzz-corpus/, crates/tools/perf-corpus/), so a change to the fuzz, the classifier, the perf
#    or another command leaves e2e off. That is safe: `replay`'s shipped
#    code names no other module of the crate (acceptance.rs's scan holds it and names the file to add here
#    when that stops being true), replay.rs's own tests pin the hotseat game's hash in `tools,
#    wasm`'s jobs, which every change under crates/tools/ runs, and the push to `main` runs e2e smoke after the
#    merge (#3564). crates/tools/Cargo.toml is not among them. The web's unit tests, the docs, spec/,
#    training/, reviews/, analysis/, infra/, the top-level Markdown, the seven workflows above (#5002), the deploy files (the Dockerfile,
#    wrangler.jsonc and the Worker, apps/edge/: e2e smoke boots jackioh-server itself, behind no
#    Worker), the lint and unit-test configs, and the scripts no build runs (scripts/browse.sh,
#    scripts/patches-ship.sh, scripts/promote-production.sh, scripts/promote-staging.sh, scripts/staging-fix.sh,
#    scripts/server-image.sh, scripts/deploy-rollback.sh, scripts/worktree.sh).
#
# apps/web/src/net/ci-scope.test.ts holds every line both ways, and holds `web` and `e2e` to every
# repository path the web's and the Worker's sources name (apps/web, apps/edge), and to every skip-listed file under a directory a source names; crates/tools/tests/acceptance.rs holds the Rust groups to
# `cargo metadata` and to every file a crate includes from outside itself, and `replay`'s source
# (tools' replay.rs) to the modules the e2e case keeps on (#4219).
#
# Anything else, and any doubt, runs everything (every line true): an empty diff, an unreadable one,
# a missing argument. ci.yml never calls this for a push or a dispatch, which always run everything.
#
# Adding a path to the skip list means checking, first, that nothing in crates/, apps/, e2e/, spec/
# or the workflow's other jobs reads it, and narrowing a line means the same for that line's job.

base=$1
head=$2

# The loops below split `git diff`'s output, $LINES and $RUST on whitespace; no name may expand as
# a glob.
set -f

LINES="full db db_sql db_store db_deploy clippy rust_engine_rules rust_engine rust_cards_lib rust_cards rust_server rust_ai rust_ai_slow rust_tools_wasm rust_sims jackioh_build jackioh_checks daily_tests daily_tests_ai daily_tests_tools daily_tests_others pool_probe fuzz_full web web_promote web_audio web_fx e2e e2e_new"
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

# The `jackioh` release build and the checks on it run on every diff past the skip list (#6039).
on jackioh_build jackioh_checks

# Prints every line: full, and the rest by what was turned on.
emit() {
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
  on rust_cards_lib rust_cards rust_server rust_tools_wasm rust_sims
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
    crates/server/src/*/store.rs | crates/server/src/*_store.rs | crates/server/src/admin/daily.rs | \
      crates/server/src/runs.rs | crates/server/src/cli/seed_accounts.rs) on db_store ;;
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
    crates/cards/README.md) ;;
    crates/cards/* | crates/engine/src/testkit/pool_probe.rs | crates/tools/tests/pool_probe.rs | scripts/pool-probe.sh | \
      scripts/ci-shards.toml) on pool_probe ;;
  esac

  # The crate map, which acceptance.rs holds to `cargo metadata`.
  case "$file" in
    crates/server/.env.example) on rust_server rust_tools_wasm ;;
    crates/engine/* | crates/cards/*) on $RUST ;;
    crates/ai/*) on rust_ai rust_ai_slow rust_server rust_tools_wasm rust_sims ;;
    crates/server/migrations/*) on rust_server rust_tools_wasm ;;
    # `bot-api openapi`'s staleness test reads the v1 snapshot and the document it writes (R7864000).
    crates/server/tests/bot_api_v1.schema.json | apps/web/public/bot-api/*) on rust_server rust_tools_wasm ;;
    crates/server/*) on rust_server ;;
    # export_config.rs holds supabase.json's password_min_length to AUTH_PASSWORD_MIN_LENGTH (#2629).
    infra/supabase.json) on rust_server ;;
    crates/shared/* | crates/run/*) on rust_server rust_tools_wasm rust_sims ;;
    # Read by acceptance.rs alone, so no simulation: a comment's density is in most changes.
    crates/tools/README.md | crates/tools/comment-density.json) on rust_tools_wasm ;;
    crates/tools/* | crates/wasm/*) on rust_tools_wasm rust_sims ;;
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
    docs/radiant-audit.md | docs/tune-audit.md | spec/07-tokens.md | spec/01-overview.md) on rust_cards ;;
    # The tools' acceptance test holds each script that draws to its row (#8856).
    docs/stats-audit.md) on rust_tools_wasm ;;
    # The tools' acceptance test reads each set brief's banner (#6054).
    docs/*-set.md | docs/*-sets.md) on rust_tools_wasm ;;
    # §8 is one note a subsection: radiant_stats.rs reads each, and the tools' acceptance test holds its
    # list to the folder.
    spec/08-catalog/*) on rust_cards rust_tools_wasm ;;
    e2e/support/config.ts | e2e/support/tasks/index.ts | e2e/support/tasks/rateLimits.ts) on rust_server ;;
    e2e/cypress/e2e/01-* | e2e/cypress/e2e/13-*) on rust_tools_wasm ;;
    # The tools' legibility tests read each recorded scenario (#8518).
    e2e/fixtures/legibility/*) on rust_tools_wasm ;;
    # The tools' acceptance test holds e2e's list of specs to e2e/cypress/e2e (#7631).
    e2e/README.md) on rust_tools_wasm ;;
    apps/web/.env.production | packages/* | apps/server/* | ladder/* | training/history/sweep-*.md) on rust_tools_wasm ;;
    training/history/hand.jsonl) on rust_ai ;;
    analysis/fixtures/sweep-verdict.jsonl | analysis/fixtures/sweep-verdict.expected.json) on rust_ai_slow ;;
    apps/web/src/audio/voice-text.json | apps/web/src/audio/voice-manifest.json | apps/web/src/audio/card-audio.json5) on rust_tools_wasm ;;
    apps/web/src/game/cardModes.json) on rust_tools_wasm ;;
    # The tools' acceptance test holds every card that can win to its win piece (R7053000).
    apps/web/src/fx/wins/winCards.json) on rust_tools_wasm ;;
    # The tools' acceptance test holds the Terms' AI section to PUZZLES_OPEN (R8359003) and to production's
    # BATTLEGROUNDS (R9257005).
    apps/web/src/routes/terms.tsx | wrangler.jsonc) on rust_tools_wasm ;;
    spec/15-dungeon-run.md | spec/16-infinite-assault.md | spec/17-puzzles.md | spec/18-battlegrounds.md | spec/README.md) on rust_tools_wasm ;;
    scripts/ci-shards.toml) on $RUST ;;
    # The tools' fuzz tests hold the daily fuzz to its shards and minutes there (R6079000).
    scripts/super-limits.toml) on rust_tools_wasm rust_sims ;;
    scripts/fuzz-slice.sh) on rust_tools_wasm rust_sims ;;
    # crates/tools/tests/pool_probe.rs reads PROBE_START and PROBE_END from it and holds its report to them (#6874).
    # crates/tools/tests/triage.rs runs both (#9181).
    # The two fuzz modules hold their reports to failures.py's patterns.
    scripts/failures.py) on rust_tools_wasm rust_sims ;;
    scripts/findings.py) on rust_tools_wasm ;;
    # crates/tools/src/comments.rs runs both halves of `comments diff`; its go_* tests run the Go one (#5723).
    scripts/comments-go.go | scripts/comments-ts.mjs) on rust_tools_wasm ;;
    analysis/fixtures/dev-40.jsonl | analysis/fixtures/live-40.jsonl | analysis/fixtures/games.report.json) on rust_tools_wasm ;;
    analysis/fixtures/dev-40.report.json) on rust_tools_wasm ;;
    analysis/fixtures/counts.jsonl | analysis/fixtures/counts.report.json) on rust_tools_wasm ;;
  esac

  case "$file" in
    crates/*/Cargo.toml) on rust_tools_wasm ;;
  esac

  # The tools' acceptance test runs shellcheck over every tracked shell script but the bots'
  # and the workflows' (#6298). It lists them with git, which the runtime scan cannot see.
  case "$file" in
    bot/* | .github/* | .harness/* | .squishy/*) ;;
    *.sh) on rust_tools_wasm ;;
  esac

  case "$file" in
    crates/server/Cargo.toml | crates/tools/Cargo.toml) on web ;;
    crates/server/src/env.rs | crates/server/src/app.rs | crates/server/Dockerfile | crates/server/tests/deploy/* | crates/engine/tests/fixtures/*) on web ;;
    # apps/edge's config.test.ts holds the loading check's step count to api/stats.rs's (R6165000) and reads
    # config.rs too; the alert constants are generated from config.rs (export_alerts.rs), not read.
    crates/server/src/config.rs | crates/server/src/api/stats.rs) on web ;;
    # i18n.test.ts reads the engine's Call to Chaos labels and modifier labels (R711000).
    crates/engine/src/view_for.rs | crates/engine/src/subsystems/*) on web ;;
    crates/server/tests/fixtures/practice-claim.json) on web ;;
    crates/server/* | crates/tools/* | crates/*/README.md) ;;
    crates/engine/tests/* | crates/cards/tests/* | crates/ai/tests/* | crates/wasm/tests/* | crates/shared/tests/*) ;;
    training/file-day.sh | training/file-production.sh | training/file-staging.sh | training/gather-due.sh | training/gather-alert.sh) on web ;;
    infra/cloudflare.json) on web ;;
    docs/* | training/* | reviews/* | analysis/* | infra/*) ;;
    SPEC.md | BUILD.md | REVIEW.md | README.md | ARCHITECTURE-CCG.md | JackiOh_*.md) ;;
    scripts/fuzz-slice.sh | scripts/comments-go.go | scripts/pool-probe.sh | \
      scripts/mutants.sh | scripts/mutants-runner.sh) ;;
    *) on web ;;
  esac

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
    # The plugin that parses both folders' `.json5` tables (#9418).
    apps/web/json5-tables.ts) on web web_audio web_fx ;;
  esac

  # e2e runs two commands of the `jackioh` binary (header, #4219): the four tools sources they run keep it
  # on; the rest of crates/tools/src/ and the fuzz's and the perf's records do not.
  case "$file" in
    crates/engine/tests/golden/*) on e2e ;;
    crates/*/tests/* | crates/*/README.md | apps/web/*.test.ts | apps/web/*.test.tsx) ;;
    docs/* | spec/* | training/* | reviews/* | analysis/* | infra/*) ;;
    SPEC.md | BUILD.md | REVIEW.md | README.md | ARCHITECTURE-CCG.md | JackiOh_*.md) ;;
    crates/server/Dockerfile | wrangler.jsonc | apps/edge/* | eslint.config.js | eslint-suppressions.json | vitest.config.ts) ;;
    scripts/browse.sh | scripts/patches-ship.sh | scripts/promote-production.sh | scripts/promote-staging.sh | scripts/staging-fix.sh | \
      scripts/server-image.sh | scripts/deploy-rollback.sh | scripts/worktree.sh | scripts/pool-probe.sh) ;;
    scripts/fuzz-slice.sh | scripts/comments-go.go | scripts/pull-image.sh | \
      scripts/mutants.sh | scripts/mutants-runner.sh) ;;
    bot/web-gate.mjs) ;;
    crates/tools/src/main.rs | crates/tools/src/replay.rs | crates/tools/src/catalog.rs | crates/tools/src/patches.rs) on e2e ;;
    crates/tools/src/* | crates/tools/fuzz-corpus/* | crates/tools/perf-corpus/*) ;;
    *) on e2e ;;
  esac
done

# acceptance.rs's scans, which read every source under apps/, crates/ and e2e/.
if git diff --no-renames -U0 "$base...$head" -- apps crates e2e 2>/dev/null |
  grep -qE '^\+.*(readFileSync\(|include_str!\(|include_bytes!\(|read_to_string\(|CARGO_MANIFEST_DIR|#\[ignore|preview_sets\(|//|/\*)|^\+[[:space:]]*\*'; then
  on rust_tools_wasm
fi

# acceptance.rs's invariant-range scan reads every tracked file past the skip list (#6524), so an
# added line naming an `I1`-to-`I<n>` range in the tree's en dash or the ASCII hyphen runs the tools
# group too (#7244). A dumb substring on purpose: a quoted fixture over-triggers once, which costs
# minutes and is safe, while an under-trigger reopens the bug. Past the `full=false` early exit, so
# skip-only diffs still print every line `false`.
if git diff --no-renames -U0 "$base...$head" 2>/dev/null |
  grep -qE '^\+.*I1(–|-)I[0-9]'; then
  on rust_tools_wasm
fi

# The daily tests of the Rust sources the diff changes (#6013, #6014): one that holds an
# `#[ignore = "daily: …"]` test at the head. Not the pool probe's, which has no row yet (#6013). Each
# such source turns on its part's line too (#6182), by the folders of daily_tests.py's PARTS.
daily_ai=
daily_tools=
daily_others=
fuzz=crates/tools/src/fuzz.rs
duos=crates/tools/src/duos_fuzz.rs
fuzz_changed=false
duos_changed=false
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

# What `jackioh fuzz` runs is each wave's driver above its test module (#6014, #8061): the line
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

# A spec the diff adds (#6014): three runs of it, and three passes, before it merges. `--no-renames`
# counts a spec moved to a new name as added, which runs it three times too.
if [ -n "$(git diff --no-renames --name-only --diff-filter=A "$base...$head" -- \
  'e2e/cypress/e2e/*.cy.ts' 'e2e/cypress/component/*.cy.tsx' 2>/dev/null)" ]; then
  on e2e_new
fi

# R5715000's scan reads every source under crates/server/src for a password reaching a log, a message, a
# bind or a debug print (#5863): an added line there that names a password (in any case) or derives a
# trait runs it.
if git diff --no-renames -U0 "$base...$head" -- crates/server/src 2>/dev/null | grep -qiE '^\+.*(password|derive\()'; then
  on rust_tools_wasm
fi

# acceptance.rs holds every source under crates/server/src that runs SQL through sqlx to db_store's map
# above (#8554): an added line there that runs SQL, or imports what does, runs it, so a store that starts
# running SQL in a file the map does not name fails on its own pull request.
if git diff --no-renames -U0 "$base...$head" -- crates/server/src 2>/dev/null |
  grep -qE '^\+(.*sqlx::(query|raw_sql|Executor)|[[:space:]]*(pub(\([a-z]+\))? )?use sqlx::)'; then
  on rust_tools_wasm
fi

# The comment-density ratchet (#5312) reads every Rust and TS/JS source under apps/ and crates/, and a
# change that only removes or shortens code raises a unit's density without adding a `//`: a line
# removed from such a source that is not itself a comment runs it. No other trigger runs it before main's
# push, so the merge queue would not catch the rise.
if git diff --no-renames -U0 "$base...$head" -- 'apps/*.rs' 'crates/*.rs' 'apps/*.ts' 'crates/*.ts' \
  'apps/*.tsx' 'crates/*.tsx' 'apps/*.js' 'crates/*.js' 'apps/*.mjs' 'crates/*.mjs' 'apps/*.cjs' 'crates/*.cjs' \
  'apps/*.jsx' 'crates/*.jsx' 'apps/*.mts' 'crates/*.mts' 'apps/*.cts' 'crates/*.cts' 2>/dev/null |
  grep -vE '^--- ' | grep -qE '^-[[:space:]]*([^[:space:]/*]|/[^/*]|\*[^[:space:]/]|$)'; then
  on rust_tools_wasm
fi

emit
