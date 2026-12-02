#!/bin/sh
# R5664000: which finished gather days are due for filing, and which are overdue. gather.yml's `file`
# job calls it as each gather run ends, so a day is filed soon after it closes whatever GitHub's
# scheduler does with gather-production.yml's own schedule, and a day nobody filed opens an issue.
#
#   sh training/gather-due.sh <gather runs.json> <filing runs.json> <now> <this run's id> <late seconds>
#
# Both files are a `workflow_runs` array from the Actions API: gather.yml's runs and
# gather-production.yml's, over the same few days. <now> is in seconds since the epoch; <this run's
# id> is the gather run asking, which is still in progress while it asks but has finished playing,
# so it counts as ended at <now>.
#
# A day is a UTC day, and a gather run belongs to the day it started on (R5363000). A day closes when
# it is over and the last gather run that started on it has ended: its close is the later of the
# midnight that ends it and that run's end. A closed day prints
#   due <day>                  when no filing run has been created since it closed, so one is started;
#   overdue <day> <hours>      when it closed <late seconds> ago or more and no filing created since
#                              has succeeded, so a person hears of it.
# A day with a gather run still going prints nothing: it is not over.
set -eu

[ "$#" -eq 5 ] || {
  echo "usage: sh training/gather-due.sh <gather runs.json> <filing runs.json> <now> <run id> <late seconds>" >&2
  exit 2
}
jq -nr --slurpfile runs "$1" --slurpfile filings "$2" --argjson now "$3" --argjson self "$4" --argjson late "$5" '
  def epoch: sub("\\.[0-9]+Z$"; "Z") | fromdateiso8601;
  ($now | todate[0:10]) as $today
  | [$runs[0][]
      | {
          day: ((.run_started_at // .created_at)[0:10]),
          ended: (.id == $self or .status == "completed"),
          end: (if .id == $self then $now else (.updated_at | epoch) end)
        }]
  | group_by(.day)[]
  | select(.[0].day < $today and all(.ended))
  | .[0].day as $day
  | ([(($day + "T00:00:00Z") | epoch) + 86400] + map(.end) | max) as $closed
  | [$filings[0][] | select((.created_at | epoch) >= $closed)] as $since
  | (if ($since | length) == 0 then "due \($day)" else empty end),
    (if ($now - $closed) >= $late and ([$since[] | select(.conclusion == "success")] | length) == 0
     then "overdue \($day) \((($now - $closed) / 3600) | floor)" else empty end)
'
