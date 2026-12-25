#!/usr/bin/env bash
# The GitHub half of .github/workflows/patches-ship.yml's ship job (R646, R3944000), which runs it
# after `cargo jackioh patches ship` and `patches cut` have written the promotion into the checkout:
#
#   bash scripts/patches-ship.sh cut-mode   the cut mode an open promotion carries (`production`,
#                                           `force` or nothing), which a run that supersedes it cuts in
#   bash scripts/patches-ship.sh leave      `true` when this run (EVENT) leaves an open promotion to land
#   bash scripts/patches-ship.sh open       commits the promotion, pushes `patches/ship-<sha>`, opens
#                                           its pull request with auto-merge, closes the ones it supersedes
#
# Three faults stopped a ship here (#3872, #6163, #6526), each held by apps/web/src/net/patches-ship.test.ts:
#
# - The bot's token runs out of API calls for up to an hour at a time (#3714). Every `gh` call goes
#   through `gh_once_more`: refused for a rate limit, it waits for the limit's reset (`gh api
#   rate_limit`, which spends none) and tries once more, so a ship fails only when the second try
#   fails too. A GitHub server error (the 504 that stopped 2026-12-11's cut, run 48767169861) waits
#   a few seconds and tries once more the same way. A superseded promotion's branch is deleted with `git push --delete`, which spends no
#   API call: `gh pr close --delete-branch` spent a REST one, the call that failed on 2026-11-13.
# - Ships run one at a time (the workflow's `patches-ship` concurrency group), but two can start from
#   one commit of main: a push's and the day's cut (03:41) on 2026-11-20, run 44733304820, whose
#   push was rejected because the first had pushed `patches/ship-<sha>` already. The second now
#   fetches that branch: with the same tree it pushes nothing and opens no second pull request (it
#   opens one only if the first never did); with another tree it pushes under a name of its own,
#   `patches/ship-<sha>-<run id>`, and supersedes the first as a newer ship does.
#
# A new promotion starts its checks over at the back of the runners' line, so one that can still merge
# itself is left alone by a push (#9193): on 2026-12-24 five in a row were closed for a newer one before their
# checks were done, and nothing shipped for half a day. Its merge touches patches.json, which starts the
# workflow again and ships what came in since. One with a check red, in conflict, or neither set to merge
# itself nor in the merge queue is superseded, as is any by a run by hand (the watch's among them) and by
# the day's cut unless it carries one already.
#
# Reads GH_TOKEN; for `leave`, EVENT (the workflow's event name); for `open`, also RUNNER_TEMP (ship.log and cut.log), CUT_MODE, GITHUB_RUN_ID and
# GITHUB_STEP_SUMMARY. NOW and SLEEP are the tests'.
set -euo pipefail

# How long a refusal waits past the reset it names, for clocks that disagree by a little.
RATE_LIMIT_SLACK_SECONDS=5
# A refusal that names no spent limit (a secondary limit) waits this long.
RATE_LIMIT_FALLBACK_SECONDS=60
# The longest wait: a primary limit resets within the hour. The job's timeout-minutes leaves room.
RATE_LIMIT_MAX_WAIT_SECONDS=3900
# The wait before trying a call GitHub answered with a 502, 503 or 504 once more.
SERVER_ERROR_WAIT_SECONDS=10

# The wait for the latest reset among the limits spent (REST's and GraphQL's), within the bounds above.
wait_for_reset() {
  local now reset wait
  now=${NOW:-$(date -u +%s)}
  reset=$(gh api rate_limit --jq '[.resources.core, .resources.graphql] | map(select(.remaining == 0) | .reset) | max // empty' 2>/dev/null || true)
  wait=$RATE_LIMIT_FALLBACK_SECONDS
  [ -z "$reset" ] || wait=$((reset - now + RATE_LIMIT_SLACK_SECONDS))
  [ "$wait" -ge 1 ] || wait=1
  [ "$wait" -le "$RATE_LIMIT_MAX_WAIT_SECONDS" ] || wait=$RATE_LIMIT_MAX_WAIT_SECONDS
  echo "::warning::GitHub's rate limit refused \`gh $1 $2\`; waiting ${wait}s for its reset, then trying once more (#6163)" >&2
  ${SLEEP:-sleep} "$wait"
}

# `gh "$@"`, and once more after the reset when a rate limit refused it, or after a short wait when
# GitHub answered with a server error.
gh_once_more() {
  local err status=0
  err=$(mktemp)
  gh "$@" 2>"$err" || status=$?
  cat "$err" >&2
  if [ "$status" -ne 0 ] && grep -qi 'rate limit' "$err"; then
    rm -f "$err"
    wait_for_reset "$@"
    gh "$@"
    return
  fi
  if [ "$status" -ne 0 ] && grep -qE 'HTTP 50[234]' "$err"; then
    rm -f "$err"
    echo "::warning::GitHub answered \`gh $1 $2\` with a server error; waiting ${SERVER_ERROR_WAIT_SECONDS}s, then trying once more (#6526)" >&2
    ${SLEEP:-sleep} "$SERVER_ERROR_WAIT_SECONDS"
    gh "$@"
    return
  fi
  rm -f "$err"
  return "$status"
}

cut_mode() {
  gh_once_more pr list --state open --base main --json headRefName,body \
    --jq '[.[] | select(.headRefName | startswith("patches/ship-")) | (.body // "") | capture("<!-- patches-cut: (?<mode>production|force) -->") | .mode] | first // empty'
}

# The promotions open now that can still merge themselves, `cut` or `ship` a line.
LANDING_QUERY='query($owner:String!,$name:String!){repository(owner:$owner,name:$name){pullRequests(states:OPEN,baseRefName:"main",first:100,orderBy:{field:CREATED_AT,direction:DESC}){nodes{number headRefName body mergeable isInMergeQueue autoMergeRequest{enabledAt} commits(last:1){nodes{commit{statusCheckRollup{state}}}}}}}}'
LANDING_JQ='.data.repository.pullRequests.nodes[]
  | select(.headRefName | startswith("patches/ship-"))
  | select(.isInMergeQueue or .autoMergeRequest != null)
  | select(.mergeable != "CONFLICTING")
  | select((.commits.nodes[0].commit.statusCheckRollup.state // "PENDING") as $s | ["FAILURE", "ERROR"] | index($s) | not)
  | if ((.body // "") | test("<!-- patches-cut: (production|force) -->")) then "cut" else "ship" end'

leave() {
  local landing
  case "$EVENT" in push | schedule) ;; *) return 0 ;; esac
  # Unread, no promotion is left alone: this run ships, as every run did before there was a `leave`.
  landing=$(gh_once_more api graphql -f owner="${GITHUB_REPOSITORY%/*}" -f name="${GITHUB_REPOSITORY#*/}" \
    -f query="$LANDING_QUERY" --jq "$LANDING_JQ") || {
    echo "::warning::could not read the open promotions; shipping from the newer main" >&2
    return 0
  }
  if [ "$EVENT" = schedule ]; then
    landing=$(grep -x cut <<<"$landing" || true)
  fi
  [ -z "$landing" ] || echo true
}

open_promotion() {
  if [ -z "$(git status --porcelain)" ]; then
    echo "Nothing pending and nothing to cut; no promotion to open."
    return 0
  fi

  local versions cut title head branch who login id reuse url cut_line body
  versions=$(sed -n 's/^patches ship: shipped //p' "$RUNNER_TEMP/ship.log" | paste -sd, - | sed 's/,/, /g')
  cut=""
  if [ -f "$RUNNER_TEMP/cut.log" ]; then
    cut=$(sed -n 's/^patches cut: cut \([^,]*\),.*/\1/p' "$RUNNER_TEMP/cut.log")
  fi
  if [ -n "$versions" ] && [ -n "$cut" ]; then
    title="patches ship: $versions; patches cut: $cut"
  elif [ -n "$cut" ]; then
    title="patches cut: $cut"
  else
    title="patches ship: $versions"
  fi
  head=$(git rev-parse HEAD)
  branch="patches/ship-$(git rev-parse --short HEAD)${cut:+-cut}"
  # GraphQL's viewer, not REST's `gh api user`: the bot's token runs out of REST calls for hours at a
  # time, which stopped two promotions here (#3714), while GraphQL keeps its own limit.
  who=$(gh_once_more api graphql -f query='{viewer{login databaseId}}' --jq '.data.viewer | "\(.login) \(.databaseId)"')
  login=${who% *}
  id=${who#* }

  git checkout -q -b "$branch"
  git add -A
  git -c user.name="$login" -c user.email="$id+$login@users.noreply.github.com" \
    commit -q -m "$title" \
    -m "Promotes the pending fragments on main at $head (R646) and cuts the day's patch when one is due (R3944000): snapshots, patches.json, shipped.json, index.json and CATALOG_VERSION."

  # A ship from this same commit of main pushed this branch already (the header).
  reuse=false
  if git ls-remote --exit-code --heads origin "$branch" >/dev/null; then
    git fetch -q --no-tags origin "refs/heads/$branch"
    if [ "$(git rev-parse 'FETCH_HEAD^{tree}')" = "$(git rev-parse 'HEAD^{tree}')" ]; then
      echo "A ship from main at $head pushed $branch with this same promotion already; pushing nothing."
      reuse=true
    else
      echo "A ship from main at $head pushed $branch with another promotion; this one goes up as $branch-${GITHUB_RUN_ID:-$$}."
      branch="$branch-${GITHUB_RUN_ID:-$$}"
      git branch -q -m "$branch"
    fi
  fi

  url=""
  if [ "$reuse" = true ]; then
    url=$(gh_once_more pr list --state open --base main --head "$branch" --json url --jq '.[0].url // empty')
  fi
  if [ -n "$url" ]; then
    echo "$url, from $branch, is open already; no second pull request."
  else
    [ "$reuse" = true ] || git push -q -u origin "$branch"
    cut_line=""
    if [ -n "$cut" ]; then
      cut_line="\`patches cut\` rolled the micros since the newest major or patch into **$cut**, the day's patch (R3944000): their versions in its \`includes\`, their notes merged, the newest one's snapshot. <!-- patches-cut: $CUT_MODE -->"
    fi
    body=$(printf '%s\n' \
      "Promotes the card patches pending on main at $head (SPEC R646): ${versions:-none}${cut:+, and the daily patch $cut}." \
      "" \
      "\`patches ship\` appended the patches in ship order, each snapshot the patch before it with the cards its fragment claims (R1280000), recorded \`shipped.json\`, deleted the fragments and bumped \`CATALOG_VERSION\`. Opened by \`.github/workflows/patches-ship.yml\`; it merges itself once CI passes." \
      "" \
      "$cut_line")
    url=$(gh_once_more pr create --base main --head "$branch" --title "$title" --body "$body")
    gh_once_more pr merge "$url" --auto --squash
  fi

  # Older promotions still open shipped a subset of what this one ships.
  gh_once_more pr list --state open --base main --json number,headRefName \
    --jq '.[] | select(.headRefName | startswith("patches/ship-")) | "\(.number) \(.headRefName)"' |
    while read -r number ref; do
      [ "$ref" = "$branch" ] && continue
      gh_once_more pr close "$number" --comment "Superseded by $url, which ships everything this one did from a newer main."
      git push -q origin --delete "$ref" || echo "::warning::could not delete $ref, which #$number left"
    done
  echo "### $title" >>"${GITHUB_STEP_SUMMARY:-/dev/null}"
  echo "$url" >>"${GITHUB_STEP_SUMMARY:-/dev/null}"
}

case "${1:-}" in
  cut-mode) cut_mode ;;
  leave) leave ;;
  open) open_promotion ;;
  *)
    echo "usage: bash scripts/patches-ship.sh cut-mode|leave|open" >&2
    exit 2
    ;;
esac
