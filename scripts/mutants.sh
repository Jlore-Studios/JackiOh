#!/bin/sh
# Mutation testing (#3490): whether a test fails when the code it covers is wrong, which coverage
# (super.yml's llvm-cov) cannot say. cargo-mutants over the Rust crates (.cargo/mutants.toml: its
# settings and every mutant left out, with the reason) and Stryker over the web's layers and the
# Worker (apps/web/stryker.config.mjs, apps/edge/stryker.config.mjs). mutants.yml runs a shard of
# every area once a week and writes each one's score to its summary.
#
#   sh scripts/mutants.sh <area> [k] [-- <args>]   one shard of an area: shard k mod n, n the area's
#                                                  shard count; without k, every shard (the whole area)
#   sh scripts/mutants.sh --in-diff [base]         the mutants on the lines changed since the branch
#                                                  left base (origin/main), working tree included: a
#                                                  builder's check of their own tests before pushing;
#                                                  it fails when one survives
#                                                  Untracked, non-ignored .rs files count.
#   sh scripts/mutants.sh areas                    every area: its mutants, those left out, its shards,
#                                                  then each exclude_re pattern that matches no mutant
#                                                  of any Rust area; it fails when there is one
#   sh scripts/mutants.sh stale <list> [toml]      each exclude_re pattern of .cargo/mutants.toml that
#                                                  matches no line of <list> (a `cargo mutants --list
#                                                  --no-config` output) with the first line of its
#                                                  comment; fails when it prints any
#   sh scripts/mutants.sh score <area>             the finished run's row of the summary table, its
#                                                  survivors and its counts by file (an audit's rows)
#   sh scripts/mutants.sh floor <scores> [file]    each area's score in <scores> (what `score` printed
#                                                  for each area) held to its line of the floor,
#                                                  .github/mutants-floor.txt; fails naming each
#                                                  area under its floor
#
# The areas: engine, ai, run, shared, server, tools and wasm (each crate, the three WebAssembly ones
# as one); the cards by set, cards-<set> for each of crates/cards/src/scripts/<set>/ and cards-lib for
# the rest of the crate, and `cards` itself, whose k picks the set (k mod the sets) and then that
# set's shard; web-<layer> for each of Game.tsx's layers (animations, effects, audio, cards, drag,
# settings) and the client's two adapters (wire, wasm); edge for the Worker. Shard k of a Rust area
# holds the k-th of n runs of its mutants in the order cargo-mutants finds them, file after file
# (its `slice` sharding, the default since 26.0), and of a web area the k-th run of its source lines,
# file after file (SIZE_WEB_LINES, below); the weeks walk every shard in turn. The tools area's shards
# are its first half's and then its second's (tools_no_sim, below): shard k runs the k-th of their
# sum, the half's own shard of its mutants, the second half exactly as before.
#
# A run writes target/mutants/<area>/: cargo-mutants' mutants.out/ (caught.txt, missed.txt…) or
# Stryker's mutation.json and mutation.html. The Rust areas need cargo-mutants
# (`cargo install cargo-mutants --locked`); the web's need the workspace's install (Stryker is among
# its devDependencies) and the engine's WebAssembly module (scripts/build-wasm.sh). Stryker mutates
# the files where they are, since the tests read files by their path from the repository's root,
# and puts each back when it ends: run it on a clean tree. Anything after `--` goes to cargo-mutants
# or Stryker.
set -euf # -f: no pathname expansion, so the globs below reach cargo-mutants as written

cd "$(dirname "$0")/.."
ROOT=$(pwd)

# Mutants per shard, sized so one shard fits mutants.yml's five-hour step on a runner's four cores,
# two mutants at a time. A mutant's time is mostly compiling its package and its tests again. In the
# run crate it was 3 s (259 mutants in 13 minutes on #3512's branch), so one shard held the whole
# crate, until the puzzle generator (#8378, #8407, #8446) grew its mutants past a shard and its tests:
# shard 1/2 reached 347 of its 716 before the five hours ended (mutants.yml run 50606596864, week
# 2972), about 52 s a mutant two at a time, so a run shard held 250, until shard 14/20 (generate.rs)
# reached 172 of its 240, 30 of them timeouts (mutants.yml run 52093100335, week 2973), about 1.7 minutes
# a mutant two at a time: it holds 120, about 3.5 hours; in shared about
# a minute (243 mutants in 1 h 46 min, shard 16/21 on #3813's branch) and in
# the AI 3 minutes (118 in 2 h 52 min, shard 1/30 on main, 2026-11-12), but twice that in policy.rs
# and observe.rs (shard 24/32 reached 98 of its 118 before the five hours ended, main, 2026-11-15),
# so an AI shard held 70, until lethal.rs's mutants took about 10 job-minutes each, each running the AI
# suite's 10.5 minutes (386 s of them in tests/ai.rs): shard 45/65 reached 59 of its 70 (mutants.yml
# run 46259341847, week 2969), so an AI shard held 50, until shard 48/117 (evaluate.rs) reached 36 of
# its 50 (mutants.yml run 50606596864, week 2972), about 8.3 minutes a mutant: it holds 30, about 4.2
# hours after the baseline. The engine's are 6 minutes'
# build, since the cards are its tests' dev-dependency and are built again with it, and 2.5 minutes'
# tests, and the server's 8 to 12 minutes' tests: at 150 and 80 a shard, their first shards on main
# (2026-11-12) reached about 35 and 25 mutants before the step's five hours ended, so they hold 40 and
# 20, the server's tested one at a time (JOBS_SERVER, below) and 14 since week 2971 (TEST_MEMORY_SERVER).
# A card set's mutant took about 1.5 minutes, two at a time (Stinkyscape's first shard reached 198 of its
# 225 in the five hours, the others 200 to 230 in about three, #3813's branch, 2026-11-13), so a card
# shard holds 150. The tools' take 17.6 minutes each, two at a time: shard 19/50 reached 34 of its 120
# before the step's five hours ended (mutants.yml run 45016483906, week 2968), since the `jackioh`
# binary's 619 unit tests take about 7.5 of the suite's 8 minutes, so a tools shard held 30, until shard
# 149/217 (retcon.rs and run_sim.rs) reached only 12 of its 30 (mutants.yml run 46259341847, week 2969):
# it held 10. The suite has grown since: in a copy of the tree with mutants.toml's flags under the 4 GiB
# cap it took 1,236 s, 1,092 of them the binary's 826 unit tests (#7162, 2026-12-14), so a mutant costs
# about 43 job-minutes, 21.5 wall-minutes two at a time, and ten would take 215 minutes after a 30-minute
# baseline: a tools shard holds 8, about 200. Stinkyscape's shard 10/14 reached 109 of its 150 in the
# five hours (mutants.yml run 49141101407, week 2971), 2.75 minutes a mutant two at a time, since the
# crate's tests have grown: its 13,322 unit tests take 26 s and tests/cards.rs's 1,393 take 66 s, and one
# mutant's rebuild of the crate and its tests 98 s alone (#7162, 4 cores). So a card shard held 80, two at
# a time, until the crate outgrew two builds at once (JOBS_CARDS, below). One at a time, a rebuild took 178 s,
# the unit tests 48 s and tests/cards.rs 108 s more (#9684, 2026-12-27, 4 cores): 3.8 minutes for a mutant
# the unit tests kill and 5.6 for one that runs both. So a card shard holds 45, 2.9 to 4.2 hours after the
# baseline, and so does cards-lib's.
SIZE_ENGINE=40
SIZE_CARDS=45
SIZE_CARDS_LIB=45
SIZE_AI=30
SIZE_RUN=120
SIZE_SHARED=250
SIZE_SERVER=14
SIZE_TOOLS=8
# The tools' first half holds 30: four `sample_size.rs` mutants with the skips took 29 minutes
# all told (176 s build + 274 s test baseline, then about 4.6 wall-minutes a mutant two at a
# time), against 57 minutes whole (197 s + 571 s baseline, about 10.3 wall-minutes a mutant),
# the same four killed both times (#9720, 2026-12-28, four cores). Thirty hold about 140 minutes
# after the baseline, leaving the step headroom for slower files and timeout mutants.
SIZE_TOOLS_NOSIM=30
# The tools modules no simulation test reaches (`fuzz::`, `duos_fuzz::`, `selfplay::` and
# `assault_sim::`, with their tests), one per word in TOOLS_NO_SIM: a broken line in one of these files
# is judged by the tests that can notice it, with the simulations skipped (TOOLS_NO_SIM_SKIP), in a
# fraction of the time. The list is scripts/ci-scope.sh's, read from the arm under its comment `tools
# modules no simulated game reaches`, which leaves rust_sims off for them (#9719);
# `crates/scans/tests/acceptance.rs` fails when a simulation reaches one of them, or when this reads
# another list than that arm holds. An empty list stops the run: with no `-f` the first half would be
# the whole area, its simulations skipped.
tools_no_sim() {
  TOOLS_NO_SIM=$(sed -n '/# .*tools modules no simulated game reaches/,/) on /p' "$ROOT/scripts/ci-scope.sh" |
    grep -o 'crates/tools/src/[a-z0-9_]*\.rs' | sed 's|.*/||; s|\.rs$||' || true)
  [ -n "$TOOLS_NO_SIM" ] || die "scripts/ci-scope.sh lists no tools module that no simulated game reaches (tools_no_sim reads the arm under that comment)"
}
# The skips, as cargo-mutants' `--cargo-test-arg`, one per word, the first the `--` the test
# command passes to the test binaries: `--skip` is libtest's, matching the test names that hold
# the module path. The unmutated baseline takes the same arguments, so the test timeout shrinks
# with it. `--skip fuzz::` also matches `duos_fuzz::` (.github/ci/rust-test.toml notes it), as the
# test names hold the module path.
TOOLS_NO_SIM_SKIP="--cargo-test-arg -- --cargo-test-arg --skip --cargo-test-arg fuzz:: --cargo-test-arg --skip --cargo-test-arg selfplay:: --cargo-test-arg --skip --cargo-test-arg assault_sim::"
SIZE_WASM=200
# Source lines per Stryker shard. Stryker runs each mutant against only the tests that cover it, but a
# layer the board imports relates most of the web's tests, so a mutant takes about 10 s whatever its
# file: the drag's 1,639 lines held 1,729 mutants, tested at about 10 s each after an 11.5-minute first
# test run (#3512's branch), and animations.ts's 2,019 lines 1,671, of which the step's five hours
# reached 1,524 after a 31-minute first run (main, 2026-11-12). Stryker writes its report only at the
# end, so a shard must finish inside the step. A mutant of a component nearly every test renders runs
# far longer: web-cards' first 900 lines (CardBack.tsx, CardFace.tsx and more) took 4 h 51 min of the
# step's five hours on #3813's branch (2026-11-13), so a shard held 600 lines, and holds 400 since two
# runners do what three did (WEB_RUNNERS, below).
# The files are packed in order, and a file longer than a shard is cut into ranges of lines
# (Stryker's `file:a-b`), so one long file never holds a shard past the step. A mutant whose code
# crosses a cut (a whole function's body, say) falls in neither range.
SIZE_WEB_LINES=400
# web-cards' third shard of 45 (CardFace.tsx's lines 401 to 800, the face's render, which nearly every
# test renders) wrote no report (mutants.yml run 50606596864, week 2972), which Stryker writes only when
# the shard ends inside the step, so web-cards' shards hold half the lines.
SIZE_WEB_LINES_CARDS=200
# cargo-mutants' --jobs: mutants tested at once, each in its own copy of the tree. The server's one at a
# time, as its shards were sized (SIZE_SERVER), its test binary then taking 10 GB of a runner's 16.
JOBS=${MUTANTS_JOBS:-2}
JOBS_SERVER=${MUTANTS_JOBS:-1}
# Every area that tests a card file, one at a time: compiling the cards crate's tests, one rustc reached 9.4
# GiB resident and all of a build's 11.1 GiB (#9684, 2026-12-27), so two builds pass a runner's 16 GB. It also
# leaves cards-lib's runaway build script the runner to itself (BUILD_MEMORY, below).
JOBS_CARDS=${MUTANTS_JOBS:-1}
# The memory, in bytes, one test binary may take: 4 GiB of data (its heap and its other private
# writable mappings, its threads' stacks among them), set by prlimit as cargo's runner for the host,
# so only the tests and never rustc or the linker. A mutant that takes a loop's step away (`at += 1`
# as `at *= 1` in crates/shared's face/diff.rs, whose loop pushes a token each time round) fills a
# runner's 16 GB in seconds, long before the test timeout ends it, and the runner goes with it:
# crates/shared's ninth shard lost two runners so (mutants.yml on main, 2026-11-11). Under the cap the
# allocation past it fails, the test binary aborts, and the mutant is caught. Without prlimit
# (macOS), no cap.
TEST_MEMORY=${MUTANTS_TEST_MEMORY:-4294967296}
# The server's test binary, `server`, runs all of its tests in one process (CI splits them four ways),
# and its data grows as they run. While every test app parsed a catalog of its own and every install of
# the test cards leaked one, that growth passed the 8 GiB cap and then the 11 GiB one, failing every
# baseline of weeks 2970 and 2972 (mutants.yml runs 47645791224 and 50606596864), and it had reached
# 14.03 of the 14.5 GiB that followed. Shared (#8780), its 2,456 tests passed with their data at 3.28 GiB
# at most, 3.02 GiB resident (sampled every 0.2 s; 2026-12-22, mutants.toml's flags, 4 cores). It takes
# 4.5 GiB: that peak and 1.2 GiB for the tests still to come. A server mutant took about 15 minutes before
# #8780 (week 2971's shard tested 19 of its 20 in the step's five hours, mutants.yml run 49141101407), so
# a server shard holds 14 (SIZE_SERVER), about 3.5 hours after the baseline.
TEST_MEMORY_SERVER=${MUTANTS_TEST_MEMORY:-4831838208}
# The engine's `rules` test binary runs its tests in one process, and many register a catalog of their
# own, which the testkit leaks (testkit/scenario.rs), so its data grows past 4 GiB: under the 4 GiB cap
# every baseline aborted, and shard 120/407 tested none of its 40 (mutants.yml run 45016483906, week
# 2968). While every test's setup_catalog leaked one too, its 3,697 tests reached 6.06 GiB, past the 6
# GiB it then had. Shared (#8780), they passed with their data at 3.36 GiB at most, 2.67 GiB resident,
# the most of the engine's test binaries (measured as the server's above). It takes 4.5 GiB: that peak
# and 1.1 GiB more. Two binaries at 4.5 GiB, two mutants at a time, beside a build stay under the
# runner's 16 GB.
TEST_MEMORY_ENGINE=${MUTANTS_TEST_MEMORY:-4831838208}
# The cards' `cards` test binary (tests/cards.rs) grew past the 4 GiB cap too: every baseline of week
# 2972's cards-stinkyscape_plus shard aborted on an allocation past it, and the shard tested none of its
# 79 (mutants.yml run 50606596864). With mutants.toml's flags its 1,416 tests passed with their data at
# 4.22 GiB at most, 2.85 GB resident (sampled every 2 s; #8510, 2026-12-20), so it takes 6 GiB. Every area
# that tests a card file takes it: each cards-<set>, cards-lib and a branch's changed card lines. The crate's
# unit test binary then grew past it too, to 7.54 GiB, and every baseline of week 2973's
# cards-training_grounds shard aborted (mutants.yml run 52093100335): each test of a kept script leaked a
# copy of the catalog. Borrowing the one catalog instead (`under_kept`, #9684), its 15,654 tests passed with
# their data at 2.86 GiB at most, 2.61 GiB resident (sampled every 0.2 s, 2026-12-27).
TEST_MEMORY_CARDS=${MUTANTS_TEST_MEMORY:-6442450944}
host=
if command -v prlimit >/dev/null 2>&1; then
  host=$(rustc -vV 2>/dev/null | sed -n 's/^host: //p' | tr 'a-z-' 'A-Z_')
fi
# Each test binary runs under prlimit with `$1` bytes of data, as cargo's runner for the host, through
# scripts/mutants-runner.sh, which kills it outright when cargo-mutants' timeout sends SIGTERM: the
# server's binary stops hearing SIGTERM once its drain test has run, and its timed-out binaries ran on
# beside the next mutants until they took the runner (#3836).
cap_tests() {
  if [ -n "$host" ]; then
    export "CARGO_TARGET_${host}_RUNNER=prlimit --data=$1 -- sh $ROOT/scripts/mutants-runner.sh"
  fi
}
cap_tests "$TEST_MEMORY"
# cards-lib holds crates/cards/src/code_lines.rs, which crates/cards/build.rs #[path]-includes, so each
# of that file's mutants also runs as the build script, where cargo's runner (and so TEST_MEMORY) never
# reaches: one that loops while it allocates took the whole runner three times (cards-lib's shard 0,
# 2026-11-13). So cards-lib runs under prlimit as a whole, every process it starts (cargo, rustc, the
# linker, the build script, and the test binaries inside their own lower cap) at BUILD_MEMORY bytes of
# data, and one mutant at a time (JOBS_CARDS), so a runaway build script at the cap has the runner
# to itself and the allocation past the cap fails the build: the mutant counts as unviable. The cap
# sits above rustc's own need, since a cap rustc meets turns a mutant unviable that is not: rustc on the
# cards crate's tests reached 8 GiB of data on 2026-11-15 and 13.5 GiB on 2026-12-27 (sampled every 0.3 s,
# #9684), past the 12 GiB the cap then was, and the tests build under 14.5 GiB. Higher, a runaway build
# script would take the runner's 16 GB before it met the cap. No other area runs a
# mutant at build time, so none takes this cap. It must be no lower than a test binary's cap, which
# prlimit can lower but never raise.
BUILD_MEMORY=${MUTANTS_BUILD_MEMORY:-15569256448}
# A Rust area's build is never incremental, as CI's is not (Swatinem/rust-cache, which
# .github/actions/setup runs, sets CARGO_INCREMENTAL=0): an incremental one from cargo-mutants' fresh
# copy of the tree takes more memory and is no faster there.
export CARGO_INCREMENTAL=0
# Each copy of the tree cargo-mutants tests in takes `.git` too (--copy-vcs), since tests read the
# repository through git: the tools' `sweep --due HEAD` (tests/sweep_output.rs) fails with no
# repository, and with it every baseline of the tools' shard of week 2972 (mutants.yml run 50606596864,
# #8510), as a `git ls-files` had failed week 2971's (#7162). A card set's copy (cards_tree) has none.
COPY_VCS="--copy-vcs true"
# The heap, in MiB, of each Node process a web area starts (Stryker and its test runners). A stryker job
# lost its runner, and every log with it, 73 minutes into web-cards' shard 25/27 (tallies.ts and
# tilt.ts, main, 2026-11-15). Nothing else of a web shard comes near the runner's 16 GB: a narrowed run
# of that shard on four cores peaked at 2 GB. So, as TEST_MEMORY does for a Rust test binary, a process
# whose mutant allocates without end runs out of heap and fails on its own, with its log, while
# Stryker and its runners at their usual size leave it room under the 16.
# WEB_RUNNERS is Stryker's --concurrency, the test runners it starts; left to itself it starts one a
# core, four. web-settings' shard 1/4 (ChangeEmail.tsx, SettingsButton.tsx, SettingsPanel.tsx; the
# panel's re-export in settings/index.ts relates 5,299 tests to its mutants) left no artifact, its
# runner lost (mutants.yml run 45016483906, week 2968). Run by hand, at a 6144 MiB heap one runner
# reached 5.4 GB and the four together 14.1 GB resident, 448 MB short of the runner's 15 GB; at 3072
# MiB the first test run still passed (14 minutes, its runner at 4.6 GB), each runner stayed under
# 3.8 GB, and the shard scored the same (213 killed, 96 survived), but four together still reached
# 14.4 GB. Three runners under 3.8 GB come to about 11 GB. But at 3072 MiB every web job of the next
# week's run measured nothing (mutants.yml run 46259341847, week 2969): src/routes/almanac.test.tsx
# alone runs out of heap at 3072 MiB after 9 of its 26 tests, so Stryker's first test run lost its
# runner 15 minutes in and Stryker started it again rather than stop, until the step's five hours
# ended with no report. At 6144 MiB and two runners web-wire's shard 5/5 passed its first test run
# (2,438 tests in 14 minutes, at 6.4 GB) and finished in 17 minutes, each runner under 4.4 GB. Two at
# 6144 stay under the runner's 15 GB, where three at #4549's 5.4 GB each would not.
WEB_HEAP_MB=${MUTANTS_WEB_HEAP_MB:-6144}
WEB_RUNNERS=${MUTANTS_WEB_RUNNERS:-2}
# `$@`, under prlimit with AREA_MEMORY bytes of data for every process it starts when the area sets it.
capped() {
  if [ -n "$host" ] && [ -n "$AREA_MEMORY" ]; then
    prlimit --data="$AREA_MEMORY" -- "$@"
  else
    "$@"
  fi
}
# The larger of two byte counts.
larger() {
  if [ "$1" -ge "$2" ]; then echo "$1"; else echo "$2"; fi
}
# Survivors listed under a summary's row, so a summary stays readable; the report has them all.
SURVIVORS_SHOWN=200

die() {
  echo "mutants: $*" >&2
  exit 1
}

# cargo-mutants 27.1.0 lists a field deletion (`delete field x from struct T expression in f`) without
# asking .cargo/mutants.toml's exclude_re, so an entry that names one leaves nothing out: the five such
# entries let shared's human_deck survivor through (#5470). Name every field of the struct instead,
# so no `..Default::default()` leaves a field to delete.
config_check() {
  dead=$(sed -n '/^exclude_re = \[/,/^\]/p' .cargo/mutants.toml | grep -v '^ *#' | grep 'delete field' || true)
  [ -z "$dead" ] || die ".cargo/mutants.toml's exclude_re names a field deletion, which cargo-mutants never leaves out (name every field instead): $dead"
}

# Each exclude_re pattern of .cargo/mutants.toml (or of [toml]) that matches no line of <list>, a
# `cargo mutants --list --no-config` listing (`path:line:col: description`, the name exclude_re is matched
# against), printed as `<pattern>   (<the first line of the comment above it>)`; it fails when it printed
# any (#6523): a pattern pinned to a line's column goes stale when the line is edited, and then leaves
# nothing out. A commented-out pattern is not read. `grep -P` reads the patterns as cargo-mutants' Rust
# regex does for every syntax the file uses. The list of `areas` is a superset (--no-config also lists
# the mutants of exclude_globs' files), so a pattern that matches only there is not named.
stale() {
  list=$1 toml=${2:-.cargo/mutants.toml}
  [ -f "$list" ] || die "no list file $list"
  [ -f "$toml" ] || die "no settings file $toml"
  tab=$(printf '\t')
  # One `<pattern><TAB><comment>` line per pattern: the comment is the first line of the block directly
  # above the pattern, or of the last block seen when it has none of its own.
  entries=$(sed -n '/^exclude_re = \[/,/^\]/p' "$toml" | awk -v tab="$tab" '
    NR == 1 { next }
    /^\]/ { exit }
    /^[ ]*#/ {
      if (!inblock) { first = $0; sub(/^[ ]*# ?/, "", first); inblock = 1 }
      next
    }
    /^[ ]*'"'"'.*'"'"',[ ]*$/ {
      pat = $0; sub(/^[ ]*'"'"'/, "", pat); sub(/'"'"',[ ]*$/, "", pat)
      print pat tab first; inblock = 0; next
    }
    /^[ ]*$/ { inblock = 0; next }
    { print "unreadable exclude_re line (only single-quoted patterns, one per line): " $0 > "/dev/stderr"; exit 1 }
  ') || die "$toml: exclude_re holds a line stale cannot read"
  missing=0
  while IFS=$tab read -r pat why; do
    [ -n "$pat" ] || continue
    if ! grep -qP -e "$pat" "$list"; then
      echo "$pat   ($why)"
      missing=1
    fi
  done <<EOF
$entries
EOF
  [ "$missing" -eq 0 ]
}

# The card sets, one area each, and the rest of the crate.
card_areas() {
  set +f # the glob below must expand; globs stay off everywhere else
  for path in crates/cards/src/scripts/*; do
    [ -d "$path" ] && echo "cards-${path##*/}"
  done
  set -f
  echo cards-lib
}

# The cards crate reaches its scripts through the registry build.rs writes to OUT_DIR, which
# cargo-mutants cannot follow: it finds a crate's files by their `mod` lines. So a card set's area
# runs on a scratch copy of the tree whose cards lib.rs also declares every script as a module no
# build compiles (`#[cfg(any())]`): cargo-mutants finds the scripts there, and the registry that the
# copy's own build.rs writes compiles each mutated file. TREE is the copy, made once.
TREE=
cards_tree() {
  [ -z "$TREE" ] || return 0
  TREE=$(mktemp -d "${TMPDIR:-/tmp}/jackioh-mutants.XXXXXX")
  trap 'rm -rf "$TREE"' EXIT
  git ls-files -co --exclude-standard | while IFS= read -r file; do
    if [ -f "$file" ]; then echo "$file"; fi
  done | tar -cf - -T - | tar -xf - -C "$TREE"
  for file in $(git ls-files -co --exclude-standard -- 'crates/cards/src/scripts/*/*.rs'); do
    rel=${file#crates/cards/src/}
    module=$(echo "${rel#scripts/}" | sed 's/\.rs$//; s|/|_|')
    printf '\n#[cfg(any())]\n#[path = "%s"]\nmod mutants_%s;\n' "$rel" "$module"
  done >>"$TREE/crates/cards/src/lib.rs"
}

# FILTER (cargo-mutants' arguments that pick the area's mutants, its tree among them) and SIZE for a
# Rust area.
rust_area() {
  AREA_JOBS=$JOBS AREA_MEMORY=
  cap_tests "$TEST_MEMORY"
  case "$1" in
    engine)
      FILTER="-p jackioh-engine" SIZE=$SIZE_ENGINE
      cap_tests "$TEST_MEMORY_ENGINE"
      ;;
    ai) FILTER="-p jackioh-ai" SIZE=$SIZE_AI ;;
    run) FILTER="-p jackioh-run" SIZE=$SIZE_RUN ;;
    shared) FILTER="-p jackioh-shared" SIZE=$SIZE_SHARED ;;
    server)
      FILTER="-p jackioh-server" SIZE=$SIZE_SERVER AREA_JOBS=$JOBS_SERVER
      cap_tests "$TEST_MEMORY_SERVER"
      ;;
    tools) FILTER="-p jackioh-tools" SIZE=$SIZE_TOOLS ;;
    wasm) FILTER="-p jackioh-wasm -p jackioh-wasm-core" SIZE=$SIZE_WASM ;;
    cards-lib)
      FILTER="-p jackioh-cards -e crates/cards/src/scripts/**" SIZE=$SIZE_CARDS_LIB
      AREA_JOBS=$JOBS_CARDS AREA_MEMORY=$BUILD_MEMORY
      cap_tests "$TEST_MEMORY_CARDS"
      ;;
    cards-?*)
      [ -d "crates/cards/src/scripts/${1#cards-}" ] || return 1
      cap_tests "$TEST_MEMORY_CARDS"
      cards_tree
      FILTER="--dir $TREE -p jackioh-cards -f crates/cards/src/scripts/${1#cards-}/**" SIZE=$SIZE_CARDS
      AREA_JOBS=$JOBS_CARDS
      ;;
    *) return 1 ;;
  esac
  SIZE=${MUTANTS_SHARD_SIZE:-$SIZE}
}

# The web layer's source files, one per line, from the repository's root.
web_files() {
  case "$1" in
    animations) paths=apps/web/src/game/animations.ts ;;
    effects) paths=apps/web/src/fx ;;
    audio) paths=apps/web/src/audio ;;
    cards) paths=apps/web/src/cards ;;
    drag) paths=apps/web/src/game/drag ;;
    settings) paths=apps/web/src/settings ;;
    wire) paths=apps/web/src/wire ;;
    wasm) paths=apps/web/src/wasm ;;
    *) return 1 ;;
  esac
  # Not the generated (ts-rs's types in generated/, the engine's and the server's constants), and not
  # the cards' procedural art (cards/art/, 155 files and 80,000 lines when it was left out): its
  # numbers draw a picture, so its mutant changes the picture, which a unit test cannot judge and
  # e2e's component and pixel specs do.
  git ls-files -- $paths | grep -E '\.tsx?$' |
    grep -vE '\.test\.tsx?$|\.d\.ts$|/test/|/generated/|/pkg/|/wire/(engineConfig|serverConfig)\.ts$|/cards/art/' || true
}

# The Worker's source files, not its tests' fakes (network.fake.ts, container.fake.ts), which
# stryker.config.mjs leaves out too: the --mutate list run_web passes replaces the config's.
edge_files() {
  git ls-files -- apps/edge/src | grep -E '\.ts$' | grep -vE '\.test\.ts$|\.fake\.ts$' || true
}

# Shards in an area of `count` items at `size` each: at least one.
shards() {
  n=$((($1 + $2 - 1) / $2))
  [ "$n" -ge 1 ] || n=1
  echo "$n"
}

count_lines() {
  wc -l | tr -d ' '
}

# The two halves' cargo-mutants file arguments: the first half the listed files (`-f` each),
# the second every other file (`-e` each). In cargo-mutants 27.1.0 both add to
# .cargo/mutants.toml's exclude_globs, and `main.rs` stays left out by it either way.
tools_half_filters() {
  tools_no_sim
  NOSIM=
  REST=
  for module in $TOOLS_NO_SIM; do
    NOSIM="$NOSIM -f crates/tools/src/$module.rs"
    REST="$REST -e crates/tools/src/$module.rs"
  done
}

# One shard of the tools area's two halves: shard k mod the first half's shards and then the
# second's. The first half holds the files no simulation reaches (TOOLS_NO_SIM), tested with the
# simulations skipped (TOOLS_NO_SIM_SKIP); the second holds the rest, tested whole as before. The
# label, the left-out count and the printed total stay the whole area's. `areas` (below) prints
# the one `tools` row both halves add up to. Without a k (run_rust's other arm) the area runs
# whole with the whole suite: two runs would share one mutants.out, and several `-f` add up, so a
# caller's own `-- -f <file>` would stop narrowing.
run_tools_shard() {
  k=$1
  shift
  tools_half_filters
  total_nosim=$(cargo mutants --list $FILTER $NOSIM | count_lines)
  total_rest=$(cargo mutants --list $FILTER $REST | count_lines)
  total=$((total_nosim + total_rest))
  all=$(cargo mutants --list --no-config $FILTER | count_lines)
  size_nosim=${MUTANTS_SHARD_SIZE:-$SIZE_TOOLS_NOSIM}
  n_nosim=$(shards "$total_nosim" "$size_nosim")
  n_rest=$(shards "$total_rest" "$SIZE")
  n=$((n_nosim + n_rest))
  k=$((k % n))
  if [ "$k" -lt "$n_nosim" ]; then
    half=$NOSIM half_shard="--shard $k/$n_nosim" extra=$TOOLS_NO_SIM_SKIP
  else
    half=$REST half_shard="--shard $((k - n_nosim))/$n_rest" extra=
  fi
  label="$((k + 1))/$n"
  mkdir -p "$out"
  # The shard's mutants by name, as the outcome files name them, so `score` can name any it never
  # finished.
  cargo mutants --list $FILTER $half $half_shard >"$out/list.txt"
  mine=$(count_lines <"$out/list.txt")
  printf 'shard=%s\nmutants=%s\nexcluded=%s\n' "$label" "$mine" "$((all - total))" >"$out/area.env"
  echo "mutants: tools shard $label, $mine of the area's $total mutants ($((all - total)) left out)"
  code=0
  capped cargo mutants $FILTER $half $half_shard $COPY_VCS --jobs "$AREA_JOBS" $extra --output "$out" "$@" || code=$?
  case $code in
    0 | 2 | 3) return 0 ;;
    *) return "$code" ;;
  esac
}

# cargo-mutants exits 2 when a mutant survived and 3 when one timed out: a report, not a failure.
run_rust() {
  config_check
  area=$1 k=$2
  shift 2
  out=$ROOT/target/mutants/$area
  if [ "$area" = tools ] && [ -n "$k" ]; then
    run_tools_shard "$k" "$@"
    return $?
  fi
  total=$(cargo mutants --list $FILTER | count_lines)
  all=$(cargo mutants --list --no-config $FILTER | count_lines)
  n=$(shards "$total" "$SIZE")
  shard=
  label="1/1"
  if [ -n "$k" ] && [ "$n" -gt 1 ]; then
    shard="--shard $((k % n))/$n"
    label="$((k % n + 1))/$n"
  fi
  mkdir -p "$out"
  # The shard's mutants by name, as the outcome files name them, so `score` can name any it never
  # finished.
  cargo mutants --list $FILTER $shard >"$out/list.txt"
  mine=$(count_lines <"$out/list.txt")
  printf 'shard=%s\nmutants=%s\nexcluded=%s\n' "$label" "$mine" "$((all - total))" >"$out/area.env"
  echo "mutants: $area shard $label, $mine of the area's $total mutants ($((all - total)) left out)"
  code=0
  capped cargo mutants $FILTER $shard $COPY_VCS --jobs "$AREA_JOBS" --output "$out" "$@" || code=$?
  case $code in
    0 | 2 | 3) return 0 ;;
    *) return "$code" ;;
  esac
}

# An area's files as Stryker shards: "<shard> <pattern>" per line, each pattern a file or a range of
# its lines, packed in order to at most the area's lines a shard (SIZE_WEB_LINES; web-cards', SIZE_WEB_LINES_CARDS).
web_shards() {
  most=$SIZE_WEB_LINES
  [ "$2" != web-cards ] || most=$SIZE_WEB_LINES_CARDS
  echo "$1" | while IFS= read -r file; do
    lines=$(count_lines <"$file")
    if [ "$lines" -le "$most" ]; then
      echo "$lines $file"
    else
      from=1
      while [ "$from" -le "$lines" ]; do
        to=$((from + most - 1))
        [ "$to" -le "$lines" ] || to=$lines
        echo "$((to - from + 1)) $file:$from-$to"
        from=$((to + 1))
      done
    fi
  done | awk -v most="$most" '
    { if (lines > 0 && lines + $1 > most) { shard++; lines = 0 } lines += $1; print shard + 0, $2 }'
}

run_web() {
  area=$1 k=$2
  shift 2
  out=$ROOT/target/mutants/$area
  case "$area" in
    edge) app=apps/edge files=$(edge_files) ;;
    *) app=apps/web files=$(web_files "${area#web-}") ;;
  esac
  [ -n "$files" ] || die "$area has no source files"
  total=$(echo "$files" | count_lines)
  packed=$(web_shards "$files" "$area")
  n=$(($(echo "$packed" | tail -n 1 | cut -d' ' -f1) + 1))
  label="1/1"
  mine=$(echo "$packed" | cut -d' ' -f2)
  if [ -n "$k" ] && [ "$n" -gt 1 ]; then
    mine=$(echo "$packed" | awk -v k="$((k % n))" '$1 == k { print $2 }')
    label="$((k % n + 1))/$n"
  fi
  mkdir -p "$out"
  printf 'shard=%s\nfiles=%s\n' "$label" "$(echo "$mine" | count_lines)" >"$out/area.env"
  echo "mutants: $area shard $label, of the area's $total files:" $mine
  mutate=$(echo "$mine" | sed "s|^$app/||" | paste -sd, -)
  (cd "$app" && NODE_OPTIONS="--max-old-space-size=$WEB_HEAP_MB${NODE_OPTIONS:+ $NODE_OPTIONS}" \
    MUTANTS_OUT=$out pnpm exec stryker run stryker.config.mjs --mutate "$mutate" \
    --concurrency "$WEB_RUNNERS" "$@")
}

run_area() {
  area=$1 k=
  shift
  if [ $# -gt 0 ] && [ "$1" != "--" ]; then
    k=$1
    shift
    case "$k" in
      *[!0-9]*) die "k is a shard number (0, 1, 2…), not $k" ;;
    esac
  fi
  [ "${1:-}" != "--" ] || shift
  case "$area" in
    cards)
      [ -n "$k" ] || die "cards takes a k (it picks the set); for every card, run each cards-<set>"
      areas=$(card_areas)
      count=$(echo "$areas" | count_lines)
      set=$(echo "$areas" | sed -n "$((k % count + 1))p")
      rust_area "$set"
      run_rust "$set" "$((k / count))" "$@"
      ;;
    web-* | edge) run_web "$area" "$k" "$@" ;;
    *)
      rust_area "$area" || die "no area $area (sh scripts/mutants.sh areas lists them)"
      run_rust "$area" "$k" "$@"
      ;;
  esac
}

in_diff() {
  config_check
  base=${1:-origin/main}
  [ $# -lt 1 ] || shift
  [ "${1:-}" != "--" ] || shift
  out=$ROOT/target/mutants/in-diff
  mkdir -p "$out"
  git diff "$(git merge-base "$base" HEAD)" -- '*.rs' >"$out/diff.patch"
  git ls-files -o --exclude-standard -- '*.rs' >"$out/untracked.txt"
  while IFS= read -r file; do
    [ -n "$file" ] || continue
    code=0
    git diff --no-index -- /dev/null "$file" >>"$out/diff.patch" || code=$?
    case $code in 0|1) ;; *) exit "$code" ;; esac
  done <"$out/untracked.txt"
  if ! [ -s "$out/diff.patch" ]; then
    echo "mutants: no Rust line changed since $base"
    return 0
  fi
  dir=
  # A changed engine line is tested by the engine's `rules` binary, which takes its own cap (above), a
  # changed card line by the cards' `cards` binary, and a changed server line by the server's. Cargo's
  # runner holds one cap for the whole run, so it is the largest of the changed crates'.
  cap=$TEST_MEMORY
  if grep -q '^+++ b/crates/engine/' "$out/diff.patch"; then
    cap=$(larger "$cap" "$TEST_MEMORY_ENGINE")
  fi
  if grep -q '^+++ b/crates/cards/' "$out/diff.patch"; then
    JOBS=$JOBS_CARDS
    cap=$(larger "$cap" "$TEST_MEMORY_CARDS")
  fi
  if grep -q '^+++ b/crates/server/' "$out/diff.patch"; then
    JOBS=$JOBS_SERVER
    cap=$(larger "$cap" "$TEST_MEMORY_SERVER")
  fi
  cap_tests "$cap"
  # A changed line of code_lines.rs runs as the cards' build script too, so cards-lib's cap (above).
  AREA_MEMORY=
  if grep -q '^+++ b/crates/cards/src/code_lines.rs' "$out/diff.patch"; then
    # Never under the tests' cap (MUTANTS_TEST_MEMORY can set it higher), which the runner's prlimit
    # cannot raise.
    AREA_MEMORY=$(larger "$BUILD_MEMORY" "$cap")
  fi
  if grep -q '^+++ b/crates/cards/src/scripts/' "$out/diff.patch"; then
    cards_tree
    dir="--dir $TREE"
  fi
  # The simulations' skips when every changed Rust file is one the tools' first half holds
  # (TOOLS_NO_SIM): a deleted file is in the diff's names but in no `+++ b/` line, so the names
  # come from git, not the patch. Any other `.rs` file in the diff, `main.rs` or
  # `crates/tools/tests/` among them, keeps the whole suite.
  tools_no_sim
  skips=$TOOLS_NO_SIM_SKIP
  changed=$(git diff "$(git merge-base "$base" HEAD)" --name-only --no-renames -- '*.rs'; cat "$out/untracked.txt")
  for file in $changed; do
    listed=
    for module in $TOOLS_NO_SIM; do
      if [ "$file" = "crates/tools/src/$module.rs" ]; then listed=1; break; fi
    done
    if [ -z "$listed" ]; then skips=; break; fi
  done
  capped cargo mutants $dir --in-diff "$out/diff.patch" $COPY_VCS --jobs "$JOBS" $skips --output "$out" "$@"
}

# Every area, one per line, as a run's summary table names it (`cards` reports as its week's set).
known_areas() {
  echo engine
  card_areas
  for area in ai run shared server tools wasm; do echo "$area"; done
  for layer in animations effects audio cards drag settings wire wasm; do echo "web-$layer"; done
  echo edge
}

# Each Rust area's `--no-config` list goes to the one scratch file LIST (git-ignored under target/), the
# union of them all, and `stale` reads it after the table (#6523). No trap: cards_tree owns the EXIT one.
list_areas() {
  config_check
  LIST=$ROOT/target/mutants/areas.list
  mkdir -p "$ROOT/target/mutants"
  : >"$LIST"
  echo "| area | mutants | left out | shards |"
  echo "|---|---:|---:|---:|"
  for area in $(known_areas); do
    case "$area" in
      edge) files=$(edge_files) ;;
      web-*) files=$(web_files "${area#web-}") ;;
      *)
        rust_area "$area"
        if [ "$area" = tools ]; then
          # One `tools` row: the whole area's mutants, in the first half's shards and then the
          # second's (run_tools_shard's), which together hold every mutant exactly once.
          tools_half_filters
          total_nosim=$(cargo mutants --list $FILTER $NOSIM | count_lines)
          total_rest=$(cargo mutants --list $FILTER $REST | count_lines)
          total=$((total_nosim + total_rest))
          n_nosim=$(shards "$total_nosim" "${MUTANTS_SHARD_SIZE:-$SIZE_TOOLS_NOSIM}")
          n_rest=$(shards "$total_rest" "$SIZE")
          n=$((n_nosim + n_rest))
        else
          total=$(cargo mutants --list $FILTER | count_lines)
          n=$(shards "$total" "$SIZE")
        fi
        # CARGO_TERM_COLOR=always (mutants.yml's) would colour the names `stale` matches against.
        all=$(CARGO_TERM_COLOR=never cargo mutants --list --no-config $FILTER | tee -a "$LIST" | count_lines)
        echo "| $area | $total | $((all - total)) | $n |"
        continue
        ;;
    esac
    total=$(echo "$files" | count_lines)
    echo "| $area | $total files | | $(($(web_shards "$files" "$area" | tail -n 1 | cut -d' ' -f1) + 1)) |"
  done
  # A pattern that matches no mutant of any Rust area leaves nothing out; the run fails on one.
  if unmatched=$(stale "$LIST") && [ -z "$unmatched" ]; then
    return 0
  fi
  printf '\n### Left-out patterns that match no mutant\n\n'
  printf '%s\n' "$unmatched" | sed 's/^/- `/; s/   (/`: /; s/)$//'
  printf '\nFix or remove each in .cargo/mutants.toml, with its reason.\n'
  return 1
}

# The floor: each `<area> <percent>` line of the floor file holds that area's score in a finished
# run's table (the rows `score` printed, gathered in one file) to at least its percent. An area the
# run did not score, whose score is `–` (no mutant judged), or that has no line is not held. A line
# that names no area fails, so a mistyped area never goes ungated unseen. Each area under its floor
# is an error naming it, and the floor fails once every line is read.
floor() {
  scores=$1 file=${2:-.github/mutants-floor.txt}
  [ -f "$scores" ] || die "no scores file $scores"
  [ -f "$file" ] || die "no floor file $file"
  known=$(known_areas)
  fail=0
  while read -r area min rest; do
    case "$area" in "" | "#"*) continue ;; esac
    if ! echo "$known" | grep -qx "$area"; then
      echo "::error title=mutation floor::$file names no area $area (sh scripts/mutants.sh areas lists them)"
      fail=1
      continue
    fi
    case "$min" in
      "" | *[!0-9.]* | *.*.*)
        echo "::error title=mutation floor::$file: $area's floor is a percent, not \"$min\""
        fail=1
        continue
        ;;
    esac
    [ -z "$rest" ] || {
      echo "::error title=mutation floor::$file: $area's line holds more than its floor: $rest"
      fail=1
      continue
    }
    # A row's cells, split at its pipes: $2 the area, $9 the score.
    score=$(awk -F'|' -v area="$area" '{ a = $2; gsub(/ /, "", a) }
      /^\|/ && a == area { s = $9; gsub(/[ %]/, "", s); print "=" s; exit }' "$scores")
    case "$score" in
      "") continue ;;
      = | *[!=0-9.]*)
        echo "mutants: $area has no score this run, not held to its $min%"
        continue
        ;;
    esac
    score=${score#=}
    if awk -v s="$score" -v f="$min" 'BEGIN { exit !(s + 0 < f + 0) }'; then
      echo "::error title=mutation floor::$area scored $score%, under its floor of $min% ($file)"
      fail=1
    else
      echo "mutants: $area scored $score%, at or over its floor of $min%"
    fi
  done <"$file"
  return "$fail"
}

# A row of mutants.yml's summary table and the survivors under it. Killed counts the mutants that
# timed out (a mutant that hangs the tests is caught); the score is killed over killed and survived.
score() {
  area=$1
  out=target/mutants/$area
  shard='?' mutants='?' excluded=
  # shellcheck source=/dev/null
  [ -f "$out/area.env" ] && . "./$out/area.env"
  if [ -f "$out/mutation.json" ]; then
    python3 - "$out/mutation.json" "$area" "$shard" "$SURVIVORS_SHOWN" <<'EOF'
import collections, json, sys
path, area, shard, shown = sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4])
files = json.load(open(path))["files"]
status = collections.Counter(m["status"] for f in files.values() for m in f["mutants"])
timeout = status["Timeout"]
killed = status["Killed"] + timeout
survived = status["Survived"] + status["NoCoverage"]
unviable = status["CompileError"] + status["RuntimeError"]
judged = killed + survived
score = f"{100 * killed / judged:.1f}%" if judged else "–"
print(f"| {area} | {shard} | {killed} | {survived} | {timeout} | {unviable} | {status['Ignored']} | {score} |")
lines = [f"{name}:{m['location']['start']['line']} {m['mutatorName']}: {m.get('replacement', '')!r} ({m['status']})"
         for name, f in sorted(files.items()) for m in f["mutants"] if m["status"] in ("Survived", "NoCoverage")]
if lines:
    print(f"\n<details><summary>{area}: {len(lines)} survived</summary>\n\n```")
    print("\n".join(lines[:shown]) + ("\n…" if len(lines) > shown else ""))
    print("```\n</details>\n")
# By file, an audit's rows (no leading pipe, so the report's summary table takes none of them).
killed_as = {"Killed", "Timeout"}
survived_as = {"Survived", "NoCoverage"}
print(f"<details><summary>{area} by file</summary>\n\nfile | killed | survived | ignored\n--- | ---: | ---: | ---:")
for name, f in sorted(files.items()):
    by = collections.Counter(m["status"] for m in f["mutants"])
    print(f"{name} | {sum(by[s] for s in killed_as)} | {sum(by[s] for s in survived_as)} | {by['Ignored']}")
print("\n</details>\n")
EOF
    return 0
  fi
  dir=$out/mutants.out
  [ -d "$dir" ] || {
    echo "| $area | $shard | no report | | | | | |"
    return 0
  }
  caught=0 missed=0 timeout=0 unviable=0
  [ -f "$dir/caught.txt" ] && caught=$(count_lines <"$dir/caught.txt")
  [ -f "$dir/missed.txt" ] && missed=$(count_lines <"$dir/missed.txt")
  [ -f "$dir/timeout.txt" ] && timeout=$(count_lines <"$dir/timeout.txt")
  [ -f "$dir/unviable.txt" ] && unviable=$(count_lines <"$dir/unviable.txt")
  killed=$((caught + timeout))
  judged=$((killed + missed))
  done=$((judged + unviable))
  pct=–
  [ "$judged" -eq 0 ] || pct=$(awk -v k="$killed" -v j="$judged" 'BEGIN { printf "%.1f%%", 100 * k / j }')
  [ "$done" = "$mutants" ] || shard="$shard ($done of $mutants tested)"
  echo "| $area | $shard | $killed | $missed | $timeout | $unviable | $excluded | $pct |"
  if [ "$missed" -gt 0 ]; then
    printf '\n<details><summary>%s: %s survived</summary>\n\n```\n' "$area" "$missed"
    head -n "$SURVIVORS_SHOWN" "$dir/missed.txt"
    [ "$missed" -le "$SURVIVORS_SHOWN" ] || echo "…"
    printf '```\n</details>\n\n'
  fi
  # The mutants the shard never finished (a build or a test that outlived the step), named when
  # their count is the shortfall's, so the next audit can see which held the job.
  if [ "$done" != "$mutants" ] && [ -f "$out/list.txt" ]; then
    for outcome in caught missed timeout unviable; do
      if [ -f "$dir/$outcome.txt" ]; then cat "$dir/$outcome.txt"; fi
    done | LC_ALL=C sort >"$out/finished.txt"
    LC_ALL=C sort "$out/list.txt" | LC_ALL=C comm -23 - "$out/finished.txt" >"$out/unfinished.txt"
    unfinished=$(count_lines <"$out/unfinished.txt")
    if [ "$unfinished" -gt 0 ] && [ "$unfinished" -eq $((mutants - done)) ]; then
      printf '<details><summary>%s: %s not finished</summary>\n\n```\n' "$area" "$unfinished"
      head -n "$SURVIVORS_SHOWN" "$out/unfinished.txt"
      printf '```\n</details>\n\n'
    fi
  fi
  # By file, an audit's rows (no leading pipe, so the report's summary table takes none of them).
  [ "$done" -gt 0 ] || return 0
  printf '<details><summary>%s by file</summary>\n\nfile | killed | survived | unviable\n--- | ---: | ---: | ---:\n' "$area"
  for outcome in caught timeout missed unviable; do
    if [ -f "$dir/$outcome.txt" ]; then sed "s/:.*/ $outcome/" "$dir/$outcome.txt"; fi
  done | awk '{ n[$1 " " $2]++; files[$1] = 1 }
    END {
      for (f in files) printf "%s | %d | %d | %d\n", f, n[f " caught"] + n[f " timeout"], n[f " missed"], n[f " unviable"]
    }' | sort
  printf '\n</details>\n\n'
}

case "${1:-}" in
  --in-diff)
    shift
    in_diff "$@"
    ;;
  areas) list_areas ;;
  stale)
    [ $# -ge 2 ] && [ $# -le 3 ] || die "usage: sh scripts/mutants.sh stale <list> [toml]"
    shift
    stale "$@"
    ;;
  score)
    [ $# -eq 2 ] || die "usage: sh scripts/mutants.sh score <area>"
    score "$2"
    ;;
  floor)
    [ $# -ge 2 ] && [ $# -le 3 ] || die "usage: sh scripts/mutants.sh floor <scores> [file]"
    shift
    floor "$@"
    ;;
  "" | -h | --help) sed -n '2,/^set -euf/p' "$0" | sed '$d' | sed 's/^# \{0,1\}//' ;;
  *) run_area "$@" ;;
esac
