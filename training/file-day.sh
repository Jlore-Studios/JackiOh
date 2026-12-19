#!/bin/sh
# R5363000: files one day of the gather lane's games into the card statistics, a batch to each version
# the day played, named for the day and the version (`jackioh-server stats-import --totals-only
# --batch-name gather-day:<day>:<version>`). gather-production.yml calls it once a day for each day
# that is over, with the artifacts of the day's gather runs downloaded into <dir>.
#
#   sh training/file-day.sh <jackioh-server> <day> <dir>
#
# The record files under <dir> (every run's parts) are joined, in name order, into one file, and each
# version's records go to a database in one import call, so a version's card totals are rewritten once
# a day where each file of 250 games rewrote most of them (R5274000). An import is one transaction
# that adds the file's totals in one statement, so a day's games need no batching: what the
# transaction holds is the day's records and one set of totals rows, not a row a game. Each database
# whose address is set takes the batch: STATS_IMPORT_DATABASE_URL is staging's,
# PRODUCTION_STATS_IMPORT_DATABASE_URL production's; one with none is left out. Staging takes only the
# newest major's line (`--newest-major-only`, R6008000): a version its build ships before that major is
# printed as left out and folds nothing there. The database claims the name once (`game_record_batches`),
# so filing a day again folds nothing, whatever the files hold. A game named twice (two attempts of a
# part) is folded once (R1976000). It tries every database and version, then exits non-zero if any could
# not be filed.
#
# R8150002: a site whose statistics directory is given and seeded (STATS_DIR staging's, PRODUCTION_STATS_DIR
# production's, each holding an index.json from `stats-seed`) takes the day into its files instead, with
# `stats-fold --dir <dir>` and the same batch name and flag, and its database is left alone. A directory
# with no index yet is passed over, so a day never begins one that a seed would then refuse.
#
# What it prints is read: before each import, `gather day <day>, version <v> into <site>'s: `, which the
# importer's own line ends. gather-production.yml makes the gather ledger's line for the batch from
# the two (R6020000, .github/ci/gather_ledger.py), so the filing still reads no database.
set -eu

[ "$#" -eq 3 ] || {
  echo "usage: sh training/file-day.sh <jackioh-server> <day> <dir>" >&2
  exit 2
}
server=$1
day=$2
dir=$3
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
# `awk 1` ends each file's last line, so two files never run into one line.
find "$dir" -type f -name '*.jsonl' -print0 | LC_ALL=C sort -z | xargs -0 -r awk 1 > "$scratch/day"
if [ ! -s "$scratch/day" ]; then
  echo "gather day $day: no records"
  exit 0
fi
# Each line's version, one to a line; the records themselves are never rewritten (a record is cut by
# its line, not parsed and printed again).
jq -r '.patch' "$scratch/day" > "$scratch/patches"
failed=0
# file_into <records> <site> <database address> <statistics directory> [--newest-major-only]
file_into() {
  if [ -n "$4" ] && [ -f "$4/index.json" ]; then
    printf "gather day %s, version %s into %s's: " "$day" "$patch" "$2"
    "$server" stats-fold --dir "$4" --batch-name "gather-day:$day:$patch" ${5:+"$5"} "$1" || failed=1
    return 0
  fi
  [ -n "$3" ] || return 0
  printf "gather day %s, version %s into %s's: " "$day" "$patch" "$2"
  DATABASE_URL=$3 "$server" stats-import --totals-only --batch-name "gather-day:$day:$patch" ${5:+"$5"} "$1" || failed=1
}
for patch in $(LC_ALL=C sort -u "$scratch/patches"); do
  awk -v want="$patch" 'NR == FNR { p[NR] = $0; next } p[FNR] == want' "$scratch/patches" "$scratch/day" > "$scratch/records"
  file_into "$scratch/records" staging "${STATS_IMPORT_DATABASE_URL:-}" "${STATS_DIR:-}" --newest-major-only
  file_into "$scratch/records" production "${PRODUCTION_STATS_IMPORT_DATABASE_URL:-}" "${PRODUCTION_STATS_DIR:-}"
done
exit "$failed"
