#!/bin/sh
# R5335000: files one finished gather run into production's card statistics as one batch named for the run
# (`jackioh-server stats-import --totals-only --batch-name gather-run:<run id>`). gather-production.yml
# calls it once a day for each finished run, with the run's artifacts downloaded into <dir>; gather.yml
# files the same games into staging's as they are played (training/file-records.sh).
#
#   sh training/file-production.sh <jackioh-server> <run id> <dir>
#
# The record files under <dir> (the run's parts) are joined, in name order, into one file, so a run
# reads and rewrites production's card totals once, where a batch for each file did it about ten times
# an hour. The database claims the name once (`game_record_batches`), so filing a run again folds
# nothing, even after a part run again has changed its files; a game named twice in the joined file
# (two attempts of a part) is folded once (R1976000). Needs PRODUCTION_STATS_IMPORT_DATABASE_URL. A run
# with no records files nothing.
set -eu

[ "$#" -eq 3 ] || {
  echo "usage: sh training/file-production.sh <jackioh-server> <run id> <dir>" >&2
  exit 2
}
server=$1
run=$2
dir=$3
url=${PRODUCTION_STATS_IMPORT_DATABASE_URL:?PRODUCTION_STATS_IMPORT_DATABASE_URL is not set}
joined=$(mktemp)
trap 'rm -f "$joined"' EXIT
# `awk 1` ends each file's last line, so two files never run into one line.
find "$dir" -type f -name '*.jsonl' -print0 | LC_ALL=C sort -z | xargs -0 -r awk 1 > "$joined"
if [ ! -s "$joined" ]; then
  echo "gather run $run: no records"
  exit 0
fi
printf "gather run %s into production's: " "$run"
DATABASE_URL=$url "$server" stats-import --totals-only --batch-name "gather-run:$run" "$joined"
