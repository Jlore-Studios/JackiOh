#!/bin/sh
# Files development record files into staging's card statistics, as totals only (`jackioh-server
# stats-import --totals-only`, R1976000). gather.yml calls it after each batch it plays. Production's
# take each finished gather run once a day, as one batch named for the run (training/file-production.sh,
# gather-production.yml, R5335000), so no file a run plays is filed into production here.
#
#   sh training/file-records.sh <jackioh-server> <records.jsonl>...
#
# Each file goes into staging's database when its address is set (STATS_IMPORT_DATABASE_URL); without
# it, it files nothing. The database claims a file once by the SHA-256 of its contents, so filing the
# same file again folds nothing: a rerun files only what the database is missing. An empty file is
# skipped. It stops at the first file the database refuses or cannot take, and exits non-zero.
set -eu

[ "$#" -ge 2 ] || {
  echo "usage: sh training/file-records.sh <jackioh-server> <records.jsonl>..." >&2
  exit 2
}
server=$1
shift
url=${STATS_IMPORT_DATABASE_URL:-}
[ -n "$url" ] || exit 0
for file in "$@"; do
  [ -s "$file" ] || continue
  printf "%s into staging's: " "$(basename "$file")"
  DATABASE_URL=$url "$server" stats-import --totals-only "$file"
done
