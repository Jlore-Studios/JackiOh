#!/bin/sh
# Builds target/release/jackioh for the gather lane (.github/workflows/gather.yml, training/gather.md),
# optimized with a profile of the lane's own games: a build that counts what runs, PROFILE_GAMES games
# played by it, and a second build that lays the code out by the counts. The rules, the AI and every game
# are the plain release build's; only the time a game takes changes (training/README.md has the figures).
#
# Usage: sh scripts/build-gather.sh
#
# Both builds are in target/profiled (CARGO_TARGET_DIR's, if set), apart from target/release, whose
# flags differ. `--target` keeps the counting out of build scripts and procedural macros.

set -eu

# Games the profile is taken from: the first numbers of the series, which run 1 of the lane played.
PROFILE_GAMES=12

cd "$(dirname "$0")/.."
host=$(rustc -vV | sed -n 's/^host: //p')
out="${CARGO_TARGET_DIR:-target}"
mkdir -p "$out/profiled" "$out/release"
work=$(cd "$out/profiled" && pwd)

# llvm-profdata, of the very LLVM the pinned rustc is built with.
rustup component add llvm-tools
profdata="$(rustc --print sysroot)/lib/rustlib/$host/bin/llvm-profdata"

rm -rf "$work/counts"
mkdir -p "$work/counts"
RUSTFLAGS="-Cprofile-generate=$work/counts" \
  cargo build --release -q -p jackioh-tools --target "$host" --target-dir "$work/counting"
"$work/counting/$host/release/jackioh" stats --series gather --even --games "$PROFILE_GAMES" \
  --out "$work/games.jsonl" > /dev/null
"$profdata" merge -o "$work/jackioh.profdata" "$work"/counts/*.profraw
RUSTFLAGS="-Cprofile-use=$work/jackioh.profdata" \
  cargo build --release -q -p jackioh-tools --target "$host" --target-dir "$work/laid-out"
cp "$work/laid-out/$host/release/jackioh" "$out/release/jackioh"
