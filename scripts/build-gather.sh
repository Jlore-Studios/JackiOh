#!/bin/sh
# Builds target/release/jackioh for the gather lane (.github/workflows/gather.yml, training/gather.md),
# its code laid out by what the lane's own games run. The rules, the AI and every game are the plain
# release build's; only the time a game takes changes (training/README.md has the figures).
#
#   1. A build that counts what runs plays PROFILE_GAMES games.
#   2. rustc builds the tool again by those counts (profile-guided optimization).
#   3. BOLT, when `llvm-bolt-19` is installed (Ubuntu's `bolt-19`), counts the same games on that binary
#      and lays its blocks and functions out again. Without it the build of step 2 is the result.
#   4. The result plays the same games once more, and fails here unless its records are step 1's, byte
#      for byte.
#
# Usage: sh scripts/build-gather.sh
#
# Everything is built in target/profiled (CARGO_TARGET_DIR's, if set), apart from target/release, whose
# flags differ. `--target` keeps the counting out of build scripts and procedural macros.

set -eu

# The games the counts are taken from: numbers of run 1's, of ordinary length, under a minute on four vCPUs.
PROFILE_FROM=8
PROFILE_GAMES=8

cd "$(dirname "$0")/.."
host=$(rustc -vV | sed -n 's/^host: //p')
out="${CARGO_TARGET_DIR:-target}"
mkdir -p "$out/profiled" "$out/release"
work=$(cd "$out/profiled" && pwd)

# play <binary> <records file>
play() {
  "$1" stats --series gather --even --from "$PROFILE_FROM" --games "$PROFILE_GAMES" --out "$2" > /dev/null
}

# llvm-profdata, of the very LLVM the pinned rustc is built with.
rustup component add llvm-tools
profdata="$(rustc --print sysroot)/lib/rustlib/$host/bin/llvm-profdata"

rm -rf "$work/counts"
mkdir -p "$work/counts"
RUSTFLAGS="-Cprofile-generate=$work/counts" \
  cargo build --release -q -p jackioh-tools --target "$host" --target-dir "$work/counting"
play "$work/counting/$host/release/jackioh" "$work/counting.jsonl"
"$profdata" merge -o "$work/jackioh.profdata" "$work"/counts/*.profraw

# BOLT moves code by the relocations the linker leaves in.
RUSTFLAGS="-Cprofile-use=$work/jackioh.profdata -Clink-arg=-Wl,--emit-relocs" \
  cargo build --release -q -p jackioh-tools --target "$host" --target-dir "$work/laid-out"
built="$work/laid-out/$host/release/jackioh"

if command -v llvm-bolt-19 > /dev/null; then
  # The tool finds its runtime library beside itself, not beside the link on the PATH.
  bolt=$(readlink -f "$(command -v llvm-bolt-19)")
  rm -f "$work/jackioh.fdata"
  "$bolt" "$built" -instrument --instrumentation-file="$work/jackioh.fdata" -o "$work/jackioh-counting" > /dev/null
  play "$work/jackioh-counting" "$work/bolt.jsonl"
  "$bolt" "$built" -data="$work/jackioh.fdata" -reorder-blocks=ext-tsp -reorder-functions=cdsort \
    -split-functions -split-all-cold -split-eh -o "$work/jackioh-bolted" > /dev/null
  built="$work/jackioh-bolted"
else
  echo "llvm-bolt-19 is not installed: the build stands without BOLT's layout"
fi

play "$built" "$work/built.jsonl"
cmp "$work/counting.jsonl" "$work/built.jsonl"
cp "$built" "$out/release/jackioh"
