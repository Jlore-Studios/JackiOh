#!/bin/sh
# R5664000: files a gather run from before R5363000 into staging's card statistics again, a file at a
# time, as the run itself did while it played (`jackioh-server stats-import --totals-only <file>`, no
# batch name). gather-production.yml calls it only when dispatched with `staging_run`, for a run whose
# own filing staging refused in part (run 161, #5664), with the run's artifacts downloaded into <dir>.
#
#   sh training/file-staging.sh <jackioh-server> <dir>
#
# Staging claimed each file the run filed by the SHA-256 of its contents (R1976000), and the artifacts
# are the same bytes, so filing every file of the run folds only those staging is missing. Production
# is left alone: it took the run as one batch (R5335000). Needs STATS_IMPORT_DATABASE_URL. It tries
# every file, then exits non-zero if any could not be filed.
set -eu

[ "$#" -eq 2 ] || {
  echo "usage: sh training/file-staging.sh <jackioh-server> <dir>" >&2
  exit 2
}
server=$1
dir=$2
url=${STATS_IMPORT_DATABASE_URL:?STATS_IMPORT_DATABASE_URL is not set}
list=$(mktemp)
trap 'rm -f "$list"' EXIT
find "$dir" -type f -name '*.jsonl' | LC_ALL=C sort > "$list"
failed=0
while read -r file; do
  [ -s "$file" ] || continue
  printf "%s into staging's: " "$(basename "$file")"
  DATABASE_URL=$url "$server" stats-import --totals-only "$file" < /dev/null || failed=1
done < "$list"
exit "$failed"
