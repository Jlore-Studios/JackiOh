#!/usr/bin/env bash
# Moves `_staging`, every STAGING_EVERY_MINUTES (six hours, #7766), to a snapshot of main whose CI passed
# (#3275, the owners' call of 2026-11-05).
#
# Three branches, each a site's (docs/deploy-cloudflare.md, section 2):
#   main        every merge, through the merge queue and its five required checks. No site.
#   _staging    this script's: fast-forwarded to main's newest commit whose CI passed: its
#               merge-queue build or its push-to-main run (#6039, below). deploy-staging.yml deploys
#               each push of it to https://staging.jackioh.com.
#   _production promote-production.yml's: the commit of staging whose super run passed every gating
#               job (super.yml runs on staging, scripts/promote-production.sh), at most once every
#               PROMOTE_EVERY_MINUTES (a day) unless a person asks.
# main moves many times an hour, so a gate that tests main chases a moving target; staging holds
# still between moves, which gives the super run one commit to pass and the night bot one commit to
# fix.
#
# A run per move (#6016). Every move of staging starts the super run's gating half on the commit it
# moved to (`test_staging`, `-f halves=gating`), so each commit of staging gets its gating run at
# once instead of at the next 07:17 cron, a red run's suspects are the commits of one move (super.yml's
# report lists them), and production promotes on that run's completion without waiting on the
# report-only half, which super.yml's cron runs once a day on its own. The cron also starts the
# gating half on a staging commit that has none (a start that failed here, a move by hand outside this
# script). The freeze below reads only runs that ran the gating half: a report-only run's run-name is
# REPORT_ONLY_RUN, and it holds nothing.
#
# The candidate is CAND: INPUT_SHA when someone asked for one (a manual run), else main's newest
# commit whose CI passed. It must be on main and have a green CI run: its merge-queue build
# (`merge_group`) or its push-to-main run. A pull request lands through the merge queue, whose build
# tests the exact commit that becomes main's head and ends before main moves, so staging may take a
# commit as soon as it is pushed instead of 30 to 70 minutes later, when its push run ends (#6039). The
# trade, the owners' to weigh: staging can then hold a commit whose push run later fails on a piece the
# queue's scope left out, a scoping mistake that is rare by design (#3564 records one) and that
# staging is the place to show. A commit pushed to main without the queue (the spec fold's, a version
# bump) has no queue build and waits for its push run, as before. Production keeps asking for the
# green push run (scripts/promote-production.sh), long ended by the time a commit is its candidate. main is
# linear (every merge is a squash), so staging stays an ancestor of main and every commit it holds
# is a commit of main, which is what lets production's promotion and the issue name staging's
# commits as main's. Nothing moves staging backwards: a candidate staging already has is a no-op.
#
# The pace. A scheduled run fires every six hours, but GitHub fires this repository's schedules late,
# sometimes hours late (bot/README.md), so a push to main (whose queue build has passed) and a green
# push-to-main CI run wake this too, and then it moves staging only once the last push to staging is
# STAGING_EVERY_MINUTES old (read from the repository's activity, `repos/<repo>/activity`). A manual
# run never waits. That pace is the owners' (#3275; six hours, not two, since #7766, so staging and
# its deploy checks wake the container less often) and stays for a queue-built commit too (the owners'
# call on #6039, 2026-12-18, its option (a)): such a commit is taken at staging's next move without
# waiting for its push run, and not sooner.
#
# It pushes CAND to staging with the checkout's credentials, which the workflow sets to
# BOT_GITHUB_TOKEN: GitHub refuses the Actions token a push that changes .github/workflows, and a push
# the Actions token makes starts no workflow, so deploy-staging.yml would never hear of it. The push
# is a fast-forward (the `staging` ruleset refuses any other, infra/github.json). It writes
# `moved=true` and `sha=<CAND>` to GITHUB_OUTPUT when staging moved.
#
# apps/web/src/net/promote-staging.test.ts holds it, against a throwaway repository and a stand-in
# for `gh`.
#
# The freeze (the owners' call of 2026-11-10: production had waited four days on red super runs while
# staging kept taking main's newer commits, so each day's run found breakage the last fix had not
# seen). #6016 asked the owners whether a run per move changes that call (a red gating run would
# hold production only, and staging would keep moving so the fix is tested on the next move). Their
# answer (#6016 step 5, 2026-12-18): it does not, and the freeze stays as it is. While the newest finished super run on staging failed, production waits on a fix, so staging
# holds still, on the schedule and on main's green CI runs alike, and the night bot fixes what it
# holds (super.yml's report hands it the issue titled GATE_TITLE). It moves again by itself only to
# test that fix: once the issue closes after the red run ended (the fix's pull request closes it on
# merge, or a person does), staging takes main's newest green commit pushed after the close, which
# carries the fix, without its six hours' wait, and the super run starts on it at once rather than
# the next day. A run that passes ends the freeze, and production promotes it; one still red opens a
# new issue, and staging holds again. While frozen:
#   - a super run on staging still running: staging holds, since that run is testing it;
#   - staging moved since the red run (by hand) and nothing is testing it: the super run starts on it;
#   - a red run with no issue (its report job never ran, as on 2026-11-09): this opens the issue and
#     hands it to the night bot as the report would, REPORT_GRACE_MINUTES after the run ended (the
#     issue search lags a new issue by a little).
#   - the red run's issue open, but that run tested a commit pushed before the newest closed issue
#     closed (#4284: it started before that issue's fix merged, and its report opened a new issue):
#     it never tested the fix, so staging moves to main's newest green commit pushed after that close
#     and the super run starts on it, as at the close; the open issue stays open until a run passes.
#   - the same red run with no issue open (#6011: super.yml's report makes the same test,
#     scripts/staging-fix.sh, and opens none for a run that never tested the last fix): staging
#     moves the same way, and no issue is opened here either.
# A manual run moves staging as ever, frozen or not.
#
# The hold (#6018). A deploy of staging whose live check showed the build broke the site rolls itself
# back (deploy-staging.yml, scripts/deploy-rollback.sh) and opens HOLD_TITLE, so `_staging` and the site
# differ: staging holds still, on the schedule and on main's green CI runs alike, until a person closes
# that issue. A manual run moves it as ever.
#
# What runs it (EVENT is github.event_name):
#   schedule            every six hours: moves staging when it is due, and not frozen.
#   push                a push to main, whose merge-queue build has passed (#6039): the same, at once.
#   workflow_run        a green push-to-main CI run: the same, for a commit pushed without the queue,
#                       and so a late schedule never holds it.
#   workflow_dispatch   by hand: INPUT_SHA, or main's newest green commit, at once.
# The backticks in the printf format below are Markdown for GitHub, not command substitutions.
# shellcheck disable=SC2016
set -Eeuo pipefail
trap 'echo "::error::scripts/promote-staging.sh line $LINENO: \`$BASH_COMMAND\` failed (exit $?)" >&2' ERR

: "${GITHUB_REPOSITORY:?}"
: "${EVENT:?}"
: "${INPUT_SHA:=}"
: "${MAIN_BRANCH:=main}"
: "${STAGING_BRANCH:=_staging}"
# How long staging holds still between two moves, at least, unless someone asks.
: "${STAGING_EVERY_MINUTES:=360}"
# How many green CI runs of each kind (push, merge queue) the newest green commit is chosen from.
: "${GREEN_LISTED:=20}"
# The clock, in seconds since the epoch.
: "${NOW:=$(date -u +%s)}"
# The freeze (the header says why): the super run, the title of its issue for a red run on staging
# (super.yml's DAILY_TITLE), who fixes it (super.yml's BOT_LOGIN), and how long after a red run ends
# its issue may still be missing before this opens it.
: "${SUPER_WORKFLOW:=super.yml}"
# The input that starts only the super run's gating half (super.yml's `halves`), and the run-name of a
# run that ran only its report-only half, which neither the freeze nor a promotion reads.
: "${GATING_HALF:=halves=gating}"
: "${REPORT_ONLY_RUN:=super (report-only)}"
# The token that starts the super run: the bot's (promote-staging.yml), because GitHub wakes no
# workflow on the completion of a run the Actions token started, and promote-production.yml waits for
# exactly that wake-up.
: "${DISPATCH_TOKEN:=${GH_TOKEN:-}}"
: "${GATE_TITLE:=CI: daily super run failed}"
: "${BOT_LOGIN:=jgoetzmann-bot}"
: "${REPORT_GRACE_MINUTES:=15}"
# The hold (the header says why): scripts/deploy-rollback.sh's ROLLBACK_TITLE for staging.
: "${HOLD_TITLE:=CI: staging deploy rolled back}"
export GATE_TITLE HOLD_TITLE REPORT_ONLY_RUN
REPO=$GITHUB_REPOSITORY
SUMMARY=${GITHUB_STEP_SUMMARY:-/dev/null}

fail() { echo "::error::$*" >&2; exit 1; }

case $EVENT in
  schedule | push | workflow_run | workflow_dispatch) ;;
  *) fail "promote-staging.sh does not handle the $EVENT event." ;;
esac

git fetch -q origin "$MAIN_BRANCH" "$STAGING_BRANCH" 2>/dev/null \
  || git fetch -q origin "$MAIN_BRANCH"
git rev-parse -q --verify "origin/$STAGING_BRANCH" >/dev/null \
  || fail "The $STAGING_BRANCH branch does not exist. Create it at a commit of $MAIN_BRANCH whose CI passed (git push origin <sha>:refs/heads/$STAGING_BRANCH); docs/deploy-cloudflare.md, section 2."
current=$(git rev-parse "origin/$STAGING_BRANCH")

# The newest commit of main, along main, with a green CI run: its push-to-main run or its merge-queue
# build (#6039; the header says why). "" for none. A queue build's branch is the queue's
# (`gh-readonly-queue/main/…`), so it is listed by its event alone, and a build whose pull request never
# landed is left out because its commit is not on main. The arguments narrow both lists (`--commit`,
# `--created`).
green() {
  local pushed queued sha best='' most=-1 n
  pushed=$(gh run list --workflow ci.yml --branch "$MAIN_BRANCH" --event push --status success --limit "$GREEN_LISTED" "$@" \
    --json headSha --jq '.[].headSha') || return 1
  queued=$(gh run list --workflow ci.yml --event merge_group --status success --limit "$GREEN_LISTED" "$@" \
    --json headSha --jq '.[].headSha') || return 1
  for sha in $(printf '%s\n%s\n' "$pushed" "$queued" | awk 'NF && !seen[$0]++'); do
    git merge-base --is-ancestor "$sha" "origin/$MAIN_BRANCH" 2>/dev/null || continue
    n=$(git rev-list --count "$sha")
    if [ "$n" -gt "$most" ]; then
      most=$n best=$sha
    fi
  done
  printf '%s\n' "$best"
}

# pushed_since <sha> <time>: whether a commit was pushed since a fix closed (#4284, #6011), the one
# test super.yml's report makes too.
# shellcheck source=scripts/staging-fix.sh
. "$(dirname "${BASH_SOURCE[0]}")/staging-fix.sh"

# Seconds since the epoch of an ISO 8601 time.
epoch() { jq -rn --arg t "$1" '$t | sub("\\.[0-9]+"; "") | fromdateiso8601'; }

# Starts super.yml on staging with the arguments given, as DISPATCH_TOKEN; when GitHub refuses that
# token, as GH_TOKEN: the run then tests staging all the same, and production takes it on a later
# wake-up (a green CI run on main).
start_super() {
  GH_TOKEN=$DISPATCH_TOKEN gh workflow run "$SUPER_WORKFLOW" --ref "$STAGING_BRANCH" "$@" && return 0
  [ "$DISPATCH_TOKEN" != "${GH_TOKEN:-}" ] || return 1
  gh workflow run "$SUPER_WORKFLOW" --ref "$STAGING_BRANCH" "$@" || return 1
  echo "::warning::The bot's token could not start the super run on $STAGING_BRANCH, so the Actions token did: its completion does not wake promote-production.yml."
}

# Starts the super run's gating half on staging's commit. A dispatch runs the workflow file of the
# commit it tests, and GitHub refuses an input that file does not declare: a staging commit from before
# #6016 has no `halves`, so the run is then started whole, as it was before (a frozen staging would
# otherwise never be tested again, since it moves only once a run passes). One that does not start
# either way is tried again by the next run of this while frozen (staging moved since the red run with
# nothing testing it), and otherwise by super.yml's daily cron, which starts it on a staging commit
# that has no gating run.
test_staging() {
  local what="the super run's gating half"
  if ! start_super -f "$GATING_HALF"; then
    what="the whole super run (its gating half alone did not start)"
    if ! start_super; then
      echo "::warning::Could not start the super run on $STAGING_BRANCH; the next run of this while frozen, or super.yml's daily cron, starts it."
      return 0
    fi
  fi
  echo "Started $what on $STAGING_BRANCH (\`${1:0:12}\`)."
  printf '### %s starts on `%s` (`%s`)\n' "$what" "$STAGING_BRANCH" "${1:0:12}" >> "$SUMMARY"
}

# Opens the issue a red run on staging should have had, handed to the night bot as super.yml's report
# hands it, when that report never ran.
report_red() {
  local url number
  url=$(gh issue create --title "$GATE_TITLE" --body "$(printf '%s\n' \
    "[The super run]($1) on \`$STAGING_BRANCH\` (\`${2:0:7}\`) failed, and no issue was opened for it: its \`report\` job did not run. The run's page names each failed job and links its log." \
    "" \
    "Night bot: this run is on \`$STAGING_BRANCH\`, so it is yours, and it comes first (\`priority:high\`): production waits on it, and \`$STAGING_BRANCH\` holds still until this closes (scripts/promote-staging.sh, the freeze). Root-cause every failed job from its log and fix them all in a pull request on \`main\` that closes this; then \`$STAGING_BRANCH\` takes main's first green commit after the close and the super run starts on it at once. A flake is not a root cause, so make a flaky test robust instead of re-running it, and never skip, disable or quarantine a test to get green. You cannot change \`.github/\`: make the part of the fix that lives elsewhere, and give a person the exact lines for the rest." \
    "" \
    "---" \
    "_Posted by \`scripts/promote-staging.sh\` in place of \`.github/workflows/super.yml\`'s \`report\`._")")
  number=${url##*/}
  echo "Opened #$number for the red run, which had no issue."
  gh issue edit "$number" --add-assignee "$BOT_LOGIN" --add-label "bot:build" \
    --add-label "priority:high" --add-label "difficulty:hard" \
    || echo "::warning::could not hand #$number to @$BOT_LOGIN"
}

# The hold (the header says why).
if [ "$EVENT" != workflow_dispatch ]; then
  # A read that fails fails the job naming it: holding or moving on a guess would both be wrong.
  rolled=$(gh issue list --state open --search "in:title \"$HOLD_TITLE\"" --limit 20 --json number,title \
    --jq 'map(select(.title == env.HOLD_TITLE)) | .[0].number // empty') \
    || fail "Could not list open \"$HOLD_TITLE\" issues (gh issue list)."
  if [ -n "$rolled" ]; then
    echo "$STAGING_BRANCH holds still: #$rolled says staging's last deploy rolled back, so $STAGING_BRANCH and the site differ. It moves once a person closes #$rolled (or by hand)."
    exit 0
  fi
fi

# The freeze (the header says why). Sets `attempt` when staging should move to test a fix; exits when
# it holds still.
attempt=false cand=''
if [ "$EVENT" != workflow_dispatch ]; then
  last=$(gh run list --workflow "$SUPER_WORKFLOW" --branch "$STAGING_BRANCH" --limit 20 \
    --json status,conclusion,headSha,updatedAt,url,displayTitle --jq '
      [.[] | select(.displayTitle != env.REPORT_ONLY_RUN)]
      | ([.[] | select(.status != "completed")] | length) as $busy
      | ([.[] | select(.status == "completed" and .conclusion != "cancelled" and .conclusion != "skipped")][0] // {}) as $last
      | "\($busy) \($last.conclusion // "none") \($last.headSha // "-") \($last.updatedAt // "-") \($last.url // "-")"') \
    || fail "Could not list super runs on $STAGING_BRANCH (gh run list $SUPER_WORKFLOW): the freeze cannot tell red from green without it."
  read -r busy conclusion tested ended url <<<"$last"
  if [ "$conclusion" != success ] && [ "$conclusion" != none ]; then
    held="$STAGING_BRANCH holds still: the super run on it ended $conclusion on \`${tested:0:12}\` ($url), so production waits on a fix"
    if [ "$busy" != 0 ]; then
      echo "$held, and a super run on $STAGING_BRANCH is under way."
      exit 0
    fi
    if [ "$tested" != "$current" ]; then
      echo "$held. $STAGING_BRANCH has moved since, to \`${current:0:12}\`, and nothing is testing it."
      test_staging "$current"
      exit 0
    fi
    # Only the issues the Actions token opened (`github-actions[bot]`: super.yml's report and
    # report_red above) count; another under the same title neither holds nor moves staging.
    issue=$(gh issue list --state all --search "in:title \"$GATE_TITLE\" author:app/github-actions sort:created-desc" --limit 10 \
      --json number,title,state,closedAt --jq '
        map(select(.title == env.GATE_TITLE)) | sort_by(.number)
        | (last // {}) as $newest | (map(select(.state == "CLOSED")) | last // {}) as $fixed
        | "\($newest.number // "-") \($newest.state // "-") \($newest.closedAt // "-") \($fixed.number // "-") \($fixed.closedAt // "-")"') \
      || fail "Could not list \"$GATE_TITLE\" issues (gh issue list): the freeze cannot tell an open issue from a closed one without it."
    read -r number state closed fixed fixed_at <<<"$issue"
    if [ "$state" = OPEN ]; then
      # #4284: a red run on a commit pushed before the newest closed issue closed never tested that
      # issue's fix, so staging moves to test it as at the close; the open issue stays open.
      seen=-
      [ "$fixed" = - ] || seen=$(pushed_since "$tested" "$fixed_at") \
        || fail "Could not check whether \`${tested:0:12}\` was pushed since #$fixed closed (gh run list ci.yml --commit): the freeze cannot tell a tested fix from an untested one without it."
      if [ -n "$seen" ]; then
        echo "$held: #$number. It moves once #$number closes."
        exit 0
      fi
      stale="$held: #$number, but that run tested \`${tested:0:12}\`, pushed before #$fixed closed at $fixed_at"
      cand=$(green --created ">=$fixed_at") \
        || fail "Could not list green CI runs since $fixed_at (gh run list ci.yml): the freeze moves staging only to a commit whose CI passed."
      if [ -z "$cand" ]; then
        echo "$stale; it moves to main's first commit after that whose CI passes."
        exit 0
      fi
      attempt=true
      echo "$stale, so it never tested #$fixed's fix: $STAGING_BRANCH moves now to test it."
    elif [ "$fixed" != - ] && [ "$(epoch "$closed")" -lt "$(epoch "$ended")" ] && {
      # A failed lookup fails the job naming it: reading it as "not pushed since" would
      # move staging past a red run that never tested the last fix (#6011).
      seen=$(pushed_since "$tested" "$fixed_at") \
        || fail "Could not check whether \`${tested:0:12}\` was pushed since #$fixed closed (gh run list ci.yml --commit): the freeze cannot tell a tested fix from an untested one without it."
      [ -z "$seen" ]
    }; then
      # #6011: the same run with no issue open. super.yml's report opened none for it (it commented
      # on #$fixed), so no issue is owed here either: staging moves on to test the fix.
      stale="$held, but that run tested \`${tested:0:12}\`, pushed before #$fixed closed at $fixed_at"
      cand=$(green --created ">=$fixed_at") \
        || fail "Could not list green CI runs since $fixed_at (gh run list ci.yml): the freeze moves staging only to a commit whose CI passed."
      if [ -z "$cand" ]; then
        echo "$stale; it moves to main's first commit after that whose CI passes."
        exit 0
      fi
      attempt=true
      echo "$stale, so it never tested #$fixed's fix and no issue was opened for it: $STAGING_BRANCH moves now to test it."
    elif [ "$closed" = - ] || [ "$(epoch "$closed")" -lt "$(epoch "$ended")" ]; then
      if [ $(((NOW - $(epoch "$ended")) / 60)) -lt "$REPORT_GRACE_MINUTES" ]; then
        echo "$held, and its issue is not open yet."
      else
        echo "$held, and no issue was opened for it."
        report_red "$url" "$tested"
      fi
      exit 0
    else
      cand=$(green --created ">=$closed") \
        || fail "Could not list green CI runs since $closed (gh run list ci.yml): the freeze moves staging only to a commit whose CI passed."
      if [ -z "$cand" ]; then
        echo "$held. #$number closed at $closed; it moves to main's first commit after that whose CI passes."
        exit 0
      fi
      attempt=true
      echo "#$number closed at $closed, after the red run: $STAGING_BRANCH moves now to test the fix."
    fi
  fi
fi

[ -n "$cand" ] || cand=$INPUT_SHA
[ -n "$cand" ] || cand=$(green) \
  || fail "Could not list green CI runs (gh run list ci.yml)."
[ -n "$cand" ] || fail "No commit of $MAIN_BRANCH has a passing CI run (a merge-queue build or a push run), so there is nothing to move $STAGING_BRANCH to."
cand=$(git rev-parse -q --verify "$cand^{commit}") || fail "\`$INPUT_SHA\` is not a commit."
git merge-base --is-ancestor "$cand" "origin/$MAIN_BRANCH" || fail "\`${cand:0:12}\` is not on $MAIN_BRANCH."
checked=$(green --commit "$cand") \
  || fail "Could not list CI runs for \`${cand:0:12}\` (gh run list ci.yml --commit)."
[ -n "$checked" ] || fail "\`${cand:0:12}\` has no passing CI run: neither its merge-queue build nor its push-to-$MAIN_BRANCH run passed."
# An older commit (a CI run passing again, by hand, on an old commit makes it the newest green run)
# is a no-op, never a step back.
if git merge-base --is-ancestor "$cand" "$current"; then
  echo "$STAGING_BRANCH (\`${current:0:12}\`) already has ${cand:0:12}; nothing to move."
  exit 0
fi
git merge-base --is-ancestor "$current" "$cand" \
  || fail "$STAGING_BRANCH (\`${current:0:12}\`) is not an ancestor of \`${cand:0:12}\`: it holds something $MAIN_BRANCH does not, or $MAIN_BRANCH was rewritten. Not moving it; compare them with git log --oneline --graph origin/$MAIN_BRANCH origin/$STAGING_BRANCH."

# A fix under test goes at once (the freeze), as a manual run does.
if [ "$EVENT" != workflow_dispatch ] && [ "$attempt" = false ]; then
  pushed=$(gh api "repos/$REPO/activity?ref=refs/heads/$STAGING_BRANCH&per_page=1" --jq '.[0].timestamp // ""' 2>/dev/null || true)
  if [ -n "$pushed" ] && at=$(jq -rn --arg t "$pushed" '$t | sub("\\.[0-9]+"; "") | fromdateiso8601' 2>/dev/null); then
    age=$(((NOW - at) / 60))
    if [ "$age" -lt "$STAGING_EVERY_MINUTES" ]; then
      echo "$STAGING_BRANCH moved $age minute(s) ago; it moves again once it is $STAGING_EVERY_MINUTES old (to ${cand:0:12} or newer)."
      exit 0
    fi
  else
    echo "::notice::When $STAGING_BRANCH was last pushed could not be read; moving it now."
  fi
fi

count=$(git rev-list --count "$current..$cand")
err=$(mktemp)
if ! git push origin "$cand:refs/heads/$STAGING_BRANCH" 2>"$err"; then
  fail "Could not push ${cand:0:12} to $STAGING_BRANCH: $(tr '\n' ' ' <"$err" | cut -c1-600). Moving it past a change to .github/workflows needs a token with the workflow scope: the BOT_GITHUB_TOKEN secret (bot/README.md, 'Setting it up'), which promote-staging.yml checks out with."
fi
rm -f "$err"
{
  echo "moved=true"
  echo "sha=$cand"
} >> "${GITHUB_OUTPUT:-/dev/null}"
echo "Moved $STAGING_BRANCH from ${current:0:12} to ${cand:0:12} ($count commit(s)); deploy-staging.yml deploys it."
test_staging "$cand"
{
  printf '### %s <- `%s`\n\n%s commit(s) of `%s` since `%s`:\n\n~~~\n' "$STAGING_BRANCH" "${cand:0:12}" "$count" "$MAIN_BRANCH" "${current:0:12}"
  git log --format='%h %s' "$current..$cand" | head -n 100
  echo '~~~'
} >> "$SUMMARY"
