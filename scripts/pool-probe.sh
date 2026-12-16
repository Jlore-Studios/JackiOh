#!/bin/sh
# The pool probe (#3117): runs the suites that draw from real cards with every random pool rotated one
# place (`jackioh-engine`'s `pool-probe` feature, `crates/engine/src/testkit/pool_probe.rs`), so each roll
# lands on its neighbour as it would after one more card joined the pool (R380). A test this fails leans on
# where a roll lands: it searches for the roll with `seed_where`/`cursor_where` (#848) or builds the
# position directly, and a test of a pool's content or order reads it under `with_pool_shift(0, …)`.
#
# By hand, every suite: it builds five crates' tests with a feature no per-PR group enables and runs the
# AI's and the server's games, past the eight-minute job budget (`ci.yml`'s header). Each share runs
# daily: `crates/tools/tests/pool_probe.rs` builds and runs each package's tests under the feature in an
# `#[ignore = "daily: …"]` test super.yml's daily tests job runs (#4181); a by-hand run reproduces a
# daily failure, in two `cargo test` runs at the daily probe's opt-levels. Extra arguments go to each
# `cargo test` (a name filter matching nothing in one package is fine).
#
# `sh scripts/pool-probe.sh --shard <k>/<K>`: the cards' tests alone, at pool_probe.rs's opt-levels
# (CARDS), shard k of K of their names by `.github/ci/matrix.py shard`. ci.yml's `rust (pool probe,
# cards k/K)` runs it on a pull request that changes the cards or the probe (#6114).
set -eu

cd "$(dirname "$0")/.."
CARDS="-p jackioh-cards --tests --features jackioh-engine/pool-probe --config profile.test.package.jackioh-engine.opt-level=1 --config profile.test.package.jackioh-cards.opt-level=0"

if [ "${1:-}" = --shard ]; then
  if [ $# -ne 2 ] || [ "${2%/*}" = "$2" ]; then
    echo "usage: sh scripts/pool-probe.sh --shard <k>/<K>" >&2
    exit 2
  fi
  set -f
  list=$(mktemp)
  # shellcheck disable=SC2086 # CARDS is several arguments on purpose.
  cargo test $CARDS -- --list --format terse > "$list"
  names=$(python3 .github/ci/matrix.py shard "${2%/*}" "${2#*/}" < "$list")
  echo "the pool probe, cards: shard $2, $(printf '%s\n' "$names" | grep -c .) of $(grep -c ': test$' "$list") tests"
  rm -f "$list"
  # With no name, `--exact` runs every test.
  if [ -z "$names" ]; then
    echo "the pool probe, cards: shard $2 holds no test" >&2
    exit 1
  fi
  # shellcheck disable=SC2086 # CARDS and the names are several arguments on purpose.
  if ! cargo test $CARDS --no-fail-fast -- --exact $names; then
    echo "the pool probe failed: each failed cards test leans on where a roll lands (R380); convert it as" \
      "crates/engine/src/testkit/pool_probe.rs's header says" >&2
    exit 1
  fi
  exit 0
fi

# The daily probe's two builds (pool_probe.rs, which holds them to this script): the four packages at its
# opt-levels, the tools' tests at the test profile, whose sims run about 20 times slower at those (#5984).
# Both run whatever the first does, as `--no-fail-fast` does within each, and either's failure fails the run.
status=0
cargo test -p jackioh-cards -p jackioh-ai -p jackioh-server -p jackioh-shared \
  --features jackioh-engine/pool-probe --no-fail-fast \
  --config profile.test.package.jackioh-engine.opt-level=1 \
  --config profile.test.package.jackioh-cards.opt-level=0 "$@" || status=1
cargo test -p jackioh-tools --features jackioh-engine/pool-probe --no-fail-fast "$@" || status=1
exit "$status"
