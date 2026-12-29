#!/usr/bin/env bash
# Moves production, at most once every 24 hours by itself and whenever someone asks, never past a red super run.
#
# Production takes its commits from STAGING_BRANCH, `_staging` (#3275, the owners' call of 2026-11-05):
# promote-staging.yml (scripts/promote-staging.sh) fast-forwards it every six hours to main's newest
# commit whose push-to-main CI passed, so every commit on it is a commit of main that passed CI, and it
# holds still between moves, which gives the super run one commit to pass instead of a main that moves
# many times an hour.
#
# The daily promotion. Each move of `_staging` starts super.yml's gating half there (#6016), and its
# cron starts one on a commit that has none. When a run on `_staging` passes every gating job
# (super.yml's header: every job but the report-only ones), the commit it tested goes to production,
# on that run's completion, without waiting on the report-only half (a run named REPORT_ONLY_RUN
# tested no gating job, so it is never read as a pass). Not more often than PROMOTE_EVERY_MINUTES,
# though: each promotion restarts production's server, and every live match rebuilds from its seed
# and log when its sockets return (docs/deploy-cloudflare.md), so the cap is the cap on restarts a
# day. It is a day: production moves by itself at most once every 24 hours, counted from its last move
# of any kind, and sooner only when a person asks (below), which no cap holds (the owner's call of
# 2026-12-29; it was six hours from #6016 until then). A passing run inside it waits, and the first
# wake-up past it (a green CI run on main, the next super run) promotes the newest passing run then.
# promote-staging.sh starts those runs with the bot's token, since a run the Actions token starts
# wakes nothing when it completes. This script
# opens a pull request of it into production and merges it at once, since the run that gates
# production already passed on exactly that commit, and the workflow's `deploy` job then puts it on
# jackioh.com, the site and its game server together (wrangler.jsonc). Each such run is acted on once
# (the issue's `daily`). A red run on `_staging` is the night bot's to fix, before anything else in
# its queue (super.yml's `report`), and production waits for the next run that passes; a promotion or
# a deploy that fails is the night bot's too (promote-production.yml's `report`, #3676). The owners
# asked for the daily promotion on 2026-11-03, after a day of production by hand only (#2750).
#
# By hand, sooner. A person comments `/promote` on the one issue labeled RELEASE_LABEL (or runs
# promote-production.yml from the Actions tab); this opens a pull request of staging's commit into
# production, super.yml runs on that pull request, and it merges once every gating job of it passed.
# docs/deploy-cloudflare.md is the plan and the runbook, and apps/web/src/net/promote-production.test.ts
# holds this in place, against a throwaway repository and a stand-in for `gh`;
# bot/tests/test_promotion_pull_requests.py holds which pull requests it merges, the same way.
#
# Staging itself is not this script's: promote-staging.yml moves it and deploy-staging.yml deploys
# each move, and nothing here holds or hurries either. The issue only shows where staging stands:
# the branch, and the newest of its GitHub deployments that succeeded (the deploy job's
# `environment: staging`).
#
# The production issue. One issue labeled RELEASE_LABEL is open at a time. Its title says where
# production stands (everything live, commits waiting, or a candidate under test or red); its body
# says which commit of main each site serves, what production does next, and lists what main has
# that production does not (the queue), each with where it stands on staging and on production, then
# how both move and the commands (#3156's follow-up: the owner found the CI column's `cancelled`
# rows and the missing staging confusing). Its first line is a hidden
# state line: the last comment read (`last`), the last super run it reported (`reported`: a red one,
# or a passing one whose commit `vet` refused) and
# the last passing super run on staging it promoted from (`daily`). Once it is ROTATE_DAYS old, a fresh
# issue takes its place with the same state line, and the old one is retitled with the days it
# covered and closed with a link to the new one, so no thread gathers every comment and retitle
# (#1543 had 43 comments in two weeks). A command someone still leaves on a closed one is carried out
# all the same (COMMENT_ISSUE) and answered on the open one.
# Anyone with write access comments on it:
#   /promote [sha]         opens the promotion pull request: staging's commit, or that commit of
#                          staging. `/fast-forward` says the same.
#   /skip-super <reason>   the emergency way: merges the open promotion pull request, or staging's
#                          commit, at once, without the super run. The reason is required; the issue
#                          and the pull request record who, why and which commit.
#   /cancel                closes the open promotion pull request; nothing merges.
# `/hold`, `/resume` and `/delay`, from the countdown before 2026-11-02, are answered that there is
# nothing to hold: production follows the super run (the hold below is a rollback's, not a command's). Each command gets a +1 reaction, or a confused
# one when it was refused, and a reply saying what came of it.
#
# The promotion pull request. The candidate is pushed as promote/<date>-<sha> and a pull request into
# production opened. super.yml runs on every pull request into production; its `report` job hands a
# red run to the night bot as `priority:high` and `difficulty:hard`. A newer `/promote` closes the open
# one as superseded. Only a pull request this script opens is a promotion pull request (`pending`): its
# head is a promote/ branch of this repository, never a fork's, and its author one of PROMOTERS, the
# two identities it opens them as; any other pull request into production is left alone. Each one
# merges only once its commit passes `vet` again, as it did when it was opened: a commit of staging
# whose push-to-main CI passed (merge_pr refuses a commit that has not). Every run of this script
# then reconciles: when the open pull request's newest super run on its head commit passed, it
# merges it with a merge commit (or, when `vet` refuses its commit, says why); when that run failed, it says
# so on the issue, once a run attempt. The pull request stays open after a failure, so re-running the
# run's failed jobs merges it once they pass, and the next daily promotion of a newer commit
# supersedes it. The daily promotion's own pull request is opened with GH_TOKEN, so super tests
# nothing on it a second time: GitHub holds the `pull_request` runs of a pull request the Actions
# token opens for a person's approval, and this merges it seconds later, so each of them (super's,
# CI's, `pr title`'s, `triage`'s) ends `failure` with no job, as runs 46524254352, 46524253986 and
# 46524253990 did on #5577 (#6011). Nothing reads those runs: the merge needs no check, and
# super.yml's report never runs for one. They stay: the owners keep this pull request (#6011 step 4,
# 2026-12-18; super.yml's header says why). Because production only ever receives merges
# of staging's commits (each a commit of main), its files always equal the candidate's; a production
# that carries anything else (someone committed to it) stops the run before anything is opened, and so does a merge that leaves production
# different from the candidate. Nothing is ever force-pushed. If production does not exist, only
# `/skip-super` makes it: the candidate is pushed as production, with no pull request.
#
# What runs it (EVENT is github.event_name):
#   issue_comment       a command on the production issue.
#   workflow_run        a passing super run on staging, which is the daily promotion; a finished super
#                       run on a promotion pull request, which is when one merges; or a green CI run on
#                       main, which brings the queue up to date. Every run of any kind does the daily
#                       promotion and reconciles, so a wake-up that GitHub's concurrency group dropped
#                       (it keeps one waiting run, not all) is made up by the next.
#   workflow_dispatch   by hand: `/promote` for INPUT_SHA, or staging's commit; with
#                       INPUT_SKIP_REASON, `/skip-super` for it, recorded as ACTOR's.
#
# The hold (#6018). A deploy whose live check showed the build broke the site rolls itself back
# (promote-production.yml's `deploy`, scripts/deploy-rollback.sh) and opens HOLD_TITLE: production's
# branch then holds a commit the site does not serve. While that issue is open nothing promotes, the
# daily promotion, `/promote`, `/skip-super`, a manual run and a promotion whose super run passed
# alike; a passing super run on staging it held is promoted once a person closes the issue. A
# promotion pull request lists the migrations it carries (new files under MIGRATIONS_DIR), since a
# deploy of a migration is never rolled back by itself.
#
# When production moves it writes `promoted=true` to GITHUB_OUTPUT, which is what starts the
# workflow's `deploy` job (GitHub Actions builds production's bundle and deploys it and the server's
# image with wrangler; Cloudflare builds nothing).
#
# It talks to GitHub through `gh` and to git through the checkout's own credentials: the workflow
# checks out main with its whole history. Two tokens. What moves production (the push of the promote
# branch, its pull request, closing it, the `/skip-super` note on it, the merge, the branch's
# deletion) goes out as PROMOTE_TOKEN, which can also comment on the bot's pull request after
# lock-conversations.yml locks it (the Actions token cannot comment on a locked thread),
# and the checkout pushes with the same one: whenever main changed a file under .github/workflows
# since production, GitHub refuses that ref update from the Actions token ("refusing to allow a GitHub
# App to create or update workflow ... without `workflows` permission"), and no `permissions:` entry
# can grant it. The workflow passes BOT_GITHUB_TOKEN, which has the `workflow` scope (bot/README.md).
# It is also why super.yml runs on the pull request at all: a pull request the Actions token opens
# runs no workflow's jobs. Everything else (the issue, its comments, reactions and the label, and
# reading pull requests and runs) stays on GH_TOKEN, the Actions token, whose writes run no workflow,
# so the night bot never sees the issue; so does the daily promotion's pull request, which super
# already passed on, so that no second super run tests it (the runs it leaves have no job, above). The bot's pull request starts no loop: CI and super run on it as on
# any pull request into production, and neither starts this script except through workflow_run, which
# only reconciles; the push of a promote branch or of production starts nothing (every workflow's
# `push` names branches); and the bot's harness ignores its own events.

# The backticks in the printf formats below are Markdown for GitHub, not command substitutions.
# shellcheck disable=SC2016
set -Eeuo pipefail
# A command that fails on its own (not through `fail`) still leaves an annotation saying which.
trap 'echo "::error::scripts/promote-production.sh line $LINENO: \`$BASH_COMMAND\` failed (exit $?)" >&2' ERR

: "${GITHUB_REPOSITORY:?}"
: "${EVENT:?}"
: "${INPUT_SHA:=}"
: "${INPUT_SKIP_REASON:=}"
: "${RELEASE_LABEL:=production merge}"   # keep equal to the label named in promote-production.yml's `if`
# Who the production issue and the promotion pull requests are assigned to, and the label that keeps
# the night bot off them (docs/issues-and-patches.md: people's work is `human`, for both of them).
: "${ASSIGNEES:=jgoetzmann,MaxGoetzmann}"
: "${HUMAN_LABEL:=human}"
# The workflow that tests a promotion pull request, the title its `report` job gives the issue a
# red run on one opens for the night bot (super.yml's CANDIDATE_TITLE), and the title of staging's
# own, which takes the report instead while it is open (super.yml's DAILY_TITLE).
: "${SUPER_WORKFLOW:=super.yml}"
: "${SUPER_TITLE:=CI: super run failed on a production candidate}"
: "${GATE_TITLE:=CI: daily super run failed}"
# The run-name of a super run that ran only its report-only half (super.yml's `run-name`).
: "${REPORT_ONLY_RUN:=super (report-only)}"
export REPORT_ONLY_RUN
# The least time between production's last move and a daily promotion (the header says why): a day.
# A person's `/promote`, `/skip-super` or manual run never waits for it.
: "${PROMOTE_EVERY_MINUTES:=1440}"
# main, whose commits staging takes; STAGING_BRANCH, the branch production takes its commits
# from, whose passing super runs it follows (the daily promotion); and PRODUCTION_BRANCH, the
# branch the `jackioh` Worker serves. The long-lived branches start with `_`, so GitHub lists
# them first (#3652).
: "${MAIN_BRANCH:=main}"
: "${STAGING_BRANCH:=_staging}"
: "${PRODUCTION_BRANCH:=_production}"
: "${LISTED_COMMITS:=100}"
# The GitHub environment deploy-staging.yml's job deploys to, and how many of its newest deployments
# are looked through for the newest that succeeded.
: "${STAGING_ENVIRONMENT:=staging}"
: "${STAGING_DEPLOYS:=10}"
# How many days one production issue lasts before a fresh one takes over (the header says why).
: "${ROTATE_DAYS:=7}"
# The clock, in seconds since the epoch: when the open issue is old enough to hand over.
: "${NOW:=$(date -u +%s)}"
# The issue the comment that woke this run is on (the workflow's github.event.issue.number): a
# production issue that has since closed when it is not ISSUE.
: "${COMMENT_ISSUE:=}"
: "${MERGE_ATTEMPTS:=4}"
: "${MERGE_RETRY_SECONDS:=5}"
: "${PROMOTE_TOKEN:=${GH_TOKEN:-}}"
# Who opens a promotion pull request, as `gh` names an author, commas between them: github-actions[bot]
# (`app/github-actions`), GH_TOKEN's, which opens the daily promotion's (and every other one when the
# workflow has no BOT_GITHUB_TOKEN); and the account BOT_GITHUB_TOKEN, PROMOTE_TOKEN, belongs to
# (docs/repository-secrets.md: the night bot's, .harness/config.json's bot_login), which opens the
# rest. `pending` takes no pull request another login opened.
: "${PROMOTERS:=app/github-actions,jgoetzmann-bot}"
export PROMOTERS
# The patch history whose newest entry names the catalog version a commit ships (crates/cards/build.rs
# compiles the same entry into the server and the bundle).
: "${PATCHES_JSON:=crates/cards/patches/patches.json}"
# The hold (the header says why): scripts/deploy-rollback.sh's ROLLBACK_TITLE for production; and the
# server's migrations, which a promotion's pull request lists.
: "${HOLD_TITLE:=CI: production deploy rolled back}"
: "${MIGRATIONS_DIR:=crates/server/migrations}"
export HOLD_TITLE
REPO=$GITHUB_REPOSITORY
SUMMARY=${GITHUB_STEP_SUMMARY:-/dev/null}

fail() { echo "::error::$*" >&2; exit 1; }
[ "$PROMOTE_EVERY_MINUTES" -ge 1440 ] \
  || fail "PROMOTE_EVERY_MINUTES is $PROMOTE_EVERY_MINUTES: it must be a day (1440) or more, since production moves by itself at most once every 24 hours (the owner's call of 2026-12-29)."
# Runs a git or gh command; when it fails, the error names it and quotes what it printed. Its output
# goes to stdout as usual. (Logs need a download; an annotation shows on the run page and in the API.)
try() {
  local err rc
  err=$(mktemp)
  if "$@" 2>"$err"; then rm -f "$err"; return 0; else rc=$?; fi
  local what="$1 $2"
  [ "$1" != promoter ] || what="gh $2"
  fail "\`$what\` failed (exit $rc): $(tr '\n' ' ' <"$err" | cut -c1-600)"
}
run_link() { [ -n "${GITHUB_RUN_ID:-}" ] && echo "([run](${GITHUB_SERVER_URL:-https://github.com}/$REPO/actions/runs/$GITHUB_RUN_ID))" || true; }

# --- git -------------------------------------------------------------------------------------

# The catalog version commit $1 ships, for the pull request and the issue: its PATCHES_JSON's newest
# entry, or nothing when it has none.
catalog() {
  git show "$1:$PATCHES_JSON" 2>/dev/null | jq -r '.[-1].version // empty' 2>/dev/null || true
}
has_production() { git rev-parse --verify -q "origin/$PRODUCTION_BRANCH" >/dev/null; }
# What moves production goes out as PROMOTE_TOKEN (the header says why); the git push uses the
# checkout's credentials, which the workflow sets to the same token.
promoter() { GH_TOKEN=$PROMOTE_TOKEN gh "$@"; }
push_ref() {
  local err
  err=$(mktemp)
  if git push origin "$1" 2>"$err"; then rm -f "$err"; return 0; fi
  fail "Could not push $1: $(tr '\n' ' ' <"$err" | cut -c1-600). When main has changed .github/workflows since production, only a token with the workflow scope may move it: the BOT_GITHUB_TOKEN secret (bot/README.md, 'Setting it up'), which promote-production.yml checks out with."
}
# production moved: the workflow's `deploy` job builds it and deploys it only then.
moved() { echo "promoted=true" >> "${GITHUB_OUTPUT:-/dev/null}"; }
# Stops when production carries anything staging does not (someone committed to it), before anything
# is opened or merged. $1 is the candidate.
same_history() {
  local current base
  current=$(git rev-parse "origin/$PRODUCTION_BRANCH")
  base=$(git merge-base "$current" "$1") || fail "production and $1 share no history."
  git diff --quiet "$base" "$current" || fail "production has diverged: it carries changes that are not on main (git diff ${base:0:12} ${current:0:12}). Not merging; see docs/deploy-cloudflare.md, 'production has diverged'."
}

newest_green() {
  gh run list --workflow ci.yml --branch main --event push --status success --limit 1 \
    --json headSha --jq '.[0].headSha // ""'
}
# staging's commit, or nothing when the branch does not exist.
staging_head() { git rev-parse -q --verify "origin/$STAGING_BRANCH" || true; }
# The hold (the header says why): true, with WHY_NOT, while a rolled-back deploy's issue is open.
held() {
  local number
  number=$(gh issue list --state open --search "in:title \"$HOLD_TITLE\"" --limit 20 --json number,title \
    --jq 'map(select(.title == env.HOLD_TITLE)) | .[0].number // empty')
  [ -n "$number" ] || return 1
  WHY_NOT="Production is held: #$number says its last deploy rolled back, so \`$PRODUCTION_BRANCH\` holds a commit the site does not serve. Nothing promotes until a person closes #$number."
}
# CAND: the full sha of a commit of staging (and so of main) whose push-to-main CI run passed, $1 or
# staging's commit; VETTED, the same, which merge_pr requires of what it merges. When it is refused,
# returns 1 with WHY_NOT saying why.
vet() {
  local c=$1 stage
  CAND='' WHY_NOT='' VETTED=''
  if held; then return 1; fi
  stage=$(staging_head)
  if [ -z "$stage" ]; then WHY_NOT="The \`$STAGING_BRANCH\` branch does not exist, so nothing can be promoted (docs/deploy-cloudflare.md, section 2)."; return 1; fi
  [ -n "$c" ] || c=$stage
  if ! c=$(git rev-parse --verify -q "$c^{commit}"); then WHY_NOT="\`$1\` is not a commit."; return 1; fi
  if ! git merge-base --is-ancestor "$c" "$stage"; then
    WHY_NOT="\`${c:0:12}\` is not on \`$STAGING_BRANCH\` yet: promote-staging.yml moves it to main's newest green commit every six hours (Actions -> promote staging -> Run workflow does it now)."
    return 1
  fi
  if [ -z "$(gh run list --workflow ci.yml --branch main --event push --status success \
    --commit "$c" --limit 1 --json headSha --jq '.[].headSha')" ]; then
    WHY_NOT="\`${c:0:12}\` has no passing push-to-main CI run."
    return 1
  fi
  CAND=$c VETTED=$c
}

# Only when production is moved with the Actions token (no BOT_GITHUB_TOKEN secret): GitHub refuses
# that token a push whose .github/workflows differ from the default branch's, which is the case while
# main has a commit changing a workflow that staging (six hours behind at most) does not have yet. The push of promote/<sha> was refused on 2026-10-04 for exactly that. True (and
# RESULT=waiting) when commit $1 is such a commit. The bot's token has the workflow scope and never
# waits.
must_wait() {
  [ "$PROMOTE_TOKEN" = "${GH_TOKEN:-}" ] || return 1
  git diff --quiet "$1" origin/main -- .github/workflows && return 1
  RESULT=waiting
  echo "::notice::Not promoting ${1:0:12} yet: main has changed .github/workflows since it (newest $(git rev-parse --short origin/main)), and GitHub refuses this token a push of workflow files that differ from main's. It goes once staging has main's change."
}

# --- the promotion pull request ----------------------------------------------------------------

# The open promotion pull request into production, as "number branch head-sha", or nothing. Only one
# this script opened counts: its head is a promote/ branch of this repository (`isCrossRepository` is
# false; a fork's branch of the same name is not one) and its author is one of PROMOTERS.
pending() {
  try gh pr list --base "$PRODUCTION_BRANCH" --state open --limit 100 \
    --json number,headRefName,headRefOid,isCrossRepository,author \
    --jq '(env.PROMOTERS | split(",")) as $by
      | [.[] | select((.headRefName | startswith("promote/")) and .isCrossRepository == false
          and (.author.login as $a | any($by[]; . == $a)))]
      | sort_by(.number) | last // empty | "\(.number) \(.headRefName) \(.headRefOid)"'
}

# Opens the promotion pull request for commit CAND of staging. Sets RESULT to opened, testing (one is
# open for it already), uptodate, waiting or noproduction, and PR_NUMBER, BRANCH, COUNT and CATALOG.
# With TESTED set (the link of a super run on staging that passed on CAND), it is the daily promotion's:
# opened with GH_TOKEN, whose pull request runs no workflow's jobs, since super already passed on CAND.
open_candidate() {
  local cand=$CAND current p num head sha body url opener=promoter migrations
  PR_NUMBER='' BRANCH='' COUNT=0 CATALOG=$(catalog "$cand")
  if ! has_production; then RESULT=noproduction; return 0; fi
  current=$(git rev-parse "origin/$PRODUCTION_BRANCH")
  if git merge-base --is-ancestor "$cand" "$current"; then
    RESULT=uptodate
    echo "production already has ${cand:0:12}; nothing to merge."
    return 0
  fi
  same_history "$cand"
  must_wait "$cand" && return 0

  p=$(pending)
  if [ -n "$p" ]; then
    read -r num head sha <<<"$p"
    if [ "$sha" = "$cand" ]; then
      RESULT=testing PR_NUMBER=$num BRANCH=$head
      echo "#$num already promotes ${cand:0:12}."
      return 0
    fi
    try promoter pr close "$num" --comment "Superseded by the promotion of \`${cand:0:12}\`, a newer commit of $STAGING_BRANCH."
    promoter api -X DELETE "repos/$REPO/git/refs/heads/$head" --silent || true
    echo "Closed #$num, superseded."
  fi

  COUNT=$(git rev-list --count "$current..$cand")
  BRANCH="promote/$(date -u +%Y%m%d)-${cand:0:7}"
  body=$(mktemp)
  {
    echo "Promotes \`$STAGING_BRANCH\` up to \`${cand:0:12}\`, a commit of \`main\`, into \`$PRODUCTION_BRANCH\`, which is what players are served: the site and its server, together."
    echo
    if [ -n "${TESTED:-}" ]; then
      echo "The daily promotion: the super run on \`$STAGING_BRANCH\` passed every gating job on this commit ($TESTED), so this merges at once, with no second super run, and \`promote-production.yml\` then deploys it."
    else
      echo "The daily super run (\`super.yml\`) tests this pull request. It merges once every gating job passes, and \`promote-production.yml\` then deploys it. A red run hands its fix to the night bot (\`priority:high\`); this stays open, and re-running the failed jobs merges it once they pass."
    fi
    echo
    echo "- Commit of main: \`${cand:0:12}\`"
    echo "- Catalog: $CATALOG"
    migrations=$(git diff --name-only --diff-filter=A "$current" "$cand" -- "$MIGRATIONS_DIR" | tr '\n' ' ' | sed 's/ *$//')
    [ -z "$migrations" ] || echo "- Migrations: $migrations. Migrations are forward-only, so if this deploy's live check fails it is not rolled back by itself: a person decides (scripts/deploy-rollback.sh)."
    echo "- Started by: $WHY"
    [ -z "${ISSUE:-}" ] || echo "- Production issue: #$ISSUE"
    echo
    echo "Commits ($COUNT):"
    echo
    echo '~~~'
    git log --format='%h %s' "$current..$cand" | head -n "$LISTED_COMMITS" || true
    [ "$COUNT" -le "$LISTED_COMMITS" ] || echo "... and $((COUNT - LISTED_COMMITS)) more"
    echo '~~~'
  } > "$body"

  ensure_label
  push_ref "$cand:refs/heads/$BRANCH"
  [ -z "${TESTED:-}" ] || opener=gh
  url=$(try "$opener" pr create --base "$PRODUCTION_BRANCH" --head "$BRANCH" --label "$RELEASE_LABEL" \
    --label "$HUMAN_LABEL" --assignee "$ASSIGNEES" \
    --title "Promote main to production: $COUNT commit(s) up to ${cand:0:7}" --body-file "$body")
  rm -f "$body"
  PR_NUMBER=${url##*/}
  RESULT=opened
  echo "Opened #$PR_NUMBER for ${cand:0:12}; the super run tests it."
  printf '### Promotion of `%s` opened (%s)\n\nPull request #%s, catalog %s, %s commits.\n' \
    "${cand:0:12}" "$WHY" "$PR_NUMBER" "$CATALOG" "$COUNT" >> "$SUMMARY"
}

# Merges promotion pull request $1, whose head is branch $2 at commit $3, into production. Sets RESULT
# to merged, and PR_NUMBER, COUNT and CATALOG. Every caller vets commit $3 first.
merge_pr() {
  local num=$1 head=$2 cand=$3 current said attempt
  [ -n "$cand" ] && [ "${VETTED:-}" = "$cand" ] \
    || fail "Not merging #$num: its commit \`${cand:0:12}\` did not pass \`vet\` in this run (a commit of $STAGING_BRANCH whose push-to-main CI passed)."
  same_history "$cand"
  current=$(git rev-parse "origin/$PRODUCTION_BRANCH")
  COUNT=$(git rev-list --count "$current..$cand") CATALOG=$(catalog "$cand")
  # GitHub works out whether a new pull request merges cleanly in the background, so the first
  # attempt right after `create` can be refused for a moment.
  said=$(mktemp)
  for attempt in $(seq 1 "$MERGE_ATTEMPTS"); do
    if promoter pr merge "$num" --merge --match-head-commit "$cand" 2>"$said"; then break; fi
    [ "$attempt" -lt "$MERGE_ATTEMPTS" ] || fail "Pull request #$num could not be merged into production; it stays open. GitHub said: $(tr '\n' ' ' <"$said" | cut -c1-600)"
    sleep "$MERGE_RETRY_SECONDS"
  done
  rm -f "$said"
  promoter api -X DELETE "repos/$REPO/git/refs/heads/$head" --silent || true

  git fetch -q origin "+refs/heads/$PRODUCTION_BRANCH:refs/remotes/origin/$PRODUCTION_BRANCH"
  git diff --quiet "$cand" "origin/$PRODUCTION_BRANCH" \
    || fail "production's files differ from ${cand:0:12} after merging #$num. Someone changed production meanwhile; see docs/deploy-cloudflare.md, 'production has diverged'."

  RESULT=merged PR_NUMBER=$num
  moved
  echo "Merged #$num: production now has ${cand:0:12} ($COUNT commits)."
  printf '### production <- `%s` (%s)\n\nPull request #%s, catalog %s, %s commits.\n' \
    "${cand:0:12}" "$WHY" "$num" "$CATALOG" "$COUNT" >> "$SUMMARY"
}

# The emergency way: merges at once, without the super run, as $1 asked for reason $2. The candidate
# is commit $3 of staging when one is named, else the open promotion pull request's, else staging's
# commit; whichever it is passes `vet`, as only the super run is skipped. Sets RESULT to merged,
# created, uptodate or waiting, or returns 1 with WHY_NOT.
skip_super() {
  local who=$1 reason=$2 sha=$3 p='' num head psha
  if held; then return 1; fi
  [ -n "$sha" ] || p=$(pending)
  if [ -n "$p" ]; then
    read -r num head psha <<<"$p"
    if ! vet "$psha"; then WHY_NOT="#$num does not merge: $WHY_NOT"; return 1; fi
  else
    vet "$sha" || return 1
    open_candidate
    case $RESULT in
      uptodate | waiting) return 0 ;;
      noproduction)
        push_ref "$CAND:refs/heads/$PRODUCTION_BRANCH"
        RESULT=created CATALOG=$(catalog "$CAND")
        moved
        echo "production did not exist; it is now ${CAND:0:12}."
        return 0
        ;;
    esac
    num=$PR_NUMBER head=$BRANCH
  fi
  # As the bot: lock-conversations.yml locks the pull request the bot opened for `/promote`, and the
  # Actions token cannot comment on a locked thread, so its comment failed the run before the merge.
  try promoter pr comment "$num" --body "@$who merges this without the super run, the emergency way (\`/skip-super\`): $reason"
  merge_pr "$num" "$head" "$CAND"
}

# --- the daily promotion --------------------------------------------------------------------------

# The newest super run on STAGING_BRANCH that passed every gating job, as "id sha url", or nothing. A run on
# a promotion pull request is on its promote/ branch, never staging's; a report-only run passes
# whatever its jobs found and tested no gating job, so it is left out.
newest_staging_pass() {
  try gh run list --workflow "$SUPER_WORKFLOW" --branch "$STAGING_BRANCH" --status success --limit 20 \
    --json databaseId,headSha,url,displayTitle \
    --jq '[.[] | select(.displayTitle != env.REPORT_ONLY_RUN)][0] // empty | "\(.databaseId) \(.headSha) \(.url)"'
}

# Minutes since production last moved (its head's commit time: a promotion's merge), or nothing
# when there is no production.
production_age() {
  has_production || return 0
  echo $(((NOW - $(git log -1 --format=%ct "origin/$PRODUCTION_BRANCH")) / 60))
}

# Promotes the commit the newest passing super run on staging tested, once a run (`daily`): it opens
# the promotion pull request without a second super run and merges it. An open promotion already
# carrying the commit is merged when it is that commit and left to its own run when it is newer; one
# of an older commit is superseded.
daily_promotion() {
  local line id sha url num head psha p age
  line=$(newest_staging_pass)
  [ -n "$line" ] || return 0
  read -r id sha url <<<"$line"
  [ "$id" -gt "${daily//-/0}" ] || return 0
  # Not acted on while held, so the run is promoted once the hold ends (#6018); the cap and the
  # live check below set `daily` themselves (#6016).
  if held; then echo "$WHY_NOT"; return 0; fi
  # A run on a commit production already has (the newest one that passed may be days old) is done
  # with, quietly: vetting it could only say why it is not promoted, about a commit that is live. The
  # first run after #2959 said so of 2026-10-29's run on 52bd29e11fb2, whose CI had aged out.
  if has_production && git merge-base --is-ancestor "$sha" "origin/$PRODUCTION_BRANCH" 2>/dev/null; then
    daily=$id
    return 0
  fi
  # The rate cap (the header): the run waits, unread, for the first wake-up past it.
  age=$(production_age)
  if [ -n "$age" ] && [ "$age" -lt "$PROMOTE_EVERY_MINUTES" ]; then
    echo "The super run on $STAGING_BRANCH passed on ${sha:0:12} ($url); production moved $age minute(s) ago, so it is promoted once that is $PROMOTE_EVERY_MINUTES."
    return 0
  fi
  daily=$id
  WHY="the daily promotion"
  if ! vet "$sha"; then
    say "The super run on \`$STAGING_BRANCH\` passed on \`${sha:0:12}\` ([run]($url)), but it is not promoted: $WHY_NOT"
    return 0
  fi
  p=$(pending)
  if [ -n "$p" ]; then
    read -r num head psha <<<"$p"
    if [ "$psha" != "$CAND" ] && git merge-base --is-ancestor "$CAND" "$psha"; then
      echo "#$num already carries ${CAND:0:12}; its own super run decides it."
      return 0
    fi
  fi
  TESTED="[run]($url)" open_candidate
  case $RESULT in
    opened | testing)
      merge_pr "$PR_NUMBER" "$BRANCH" "$CAND"
      say "Merged to production in #$PR_NUMBER, the daily promotion: the super run on \`$STAGING_BRANCH\` passed every gating job on \`${CAND:0:12}\` ([run]($url)). $COUNT commit(s), catalog $CATALOG; the deploy follows. $(run_link)"
      ;;
    waiting) daily=$((id - 1)) ;;
    noproduction) say "The super run on \`$STAGING_BRANCH\` passed on \`${CAND:0:12}\` ([run]($url)), but \`$PRODUCTION_BRANCH\` does not exist yet: \`/skip-super\` with a reason creates it." ;;
  esac
}

# --- reconciling with the super run --------------------------------------------------------------

# Where the open promotion stands, from its newest super run on its head commit: STATUS is idle (none
# open), testing or failed, with PR_NUMBER, CAND and SUPER_URL. A run that passed merges the pull
# request (STATUS idle again); one that failed is said on the issue once a run attempt.
reconcile() {
  local p num head sha line id attempt status conclusion
  STATUS=idle SUPER_URL=''
  p=$(pending)
  [ -n "$p" ] || return 0
  read -r num head sha <<<"$p"
  PR_NUMBER=$num CAND=$sha STATUS=testing
  line=$(try gh run list --workflow "$SUPER_WORKFLOW" --branch "$head" --event pull_request --commit "$sha" \
    --limit 1 --json databaseId,attempt,status,conclusion,url \
    --jq '.[0] // empty | "\(.databaseId) \(.attempt) \(.status) \(.conclusion) \(.url)"')
  [ -n "$line" ] || return 0
  read -r id attempt status conclusion SUPER_URL <<<"$line"
  [ "$status" = completed ] || return 0
  if [ "$conclusion" = success ]; then
    if held; then echo "#$num waits: $WHY_NOT"; return 0; fi
    # What the super run passed merges only as a commit `vet` passes: one of staging whose push-to-main
    # CI passed. When it does not, that is said on the issue once a run attempt, as a red run is.
    if ! vet "$sha"; then
      CAND=$sha
      echo "#$num does not merge: $WHY_NOT"
      [ "$reported" != "$id.$attempt" ] || return 0
      reported="$id.$attempt"
      say "The super run passed on \`${sha:0:12}\` ([run]($SUPER_URL)), but #$num does not merge: $WHY_NOT"
      return 0
    fi
    WHY="the super run passed"
    merge_pr "$num" "$head" "$CAND"
    STATUS=idle
    say "Merged to production in #$num: the super run passed every gating job on \`${sha:0:12}\` ([run]($SUPER_URL)). $COUNT commit(s), catalog $CATALOG; the deploy follows. $(run_link)"
    return 0
  fi
  STATUS=failed
  [ "$reported" != "$id.$attempt" ] || return 0
  reported="$id.$attempt"
  say "The super run ended \`$conclusion\` on \`${sha:0:12}\` ([run]($SUPER_URL)), so #$num does not merge. Its report hands the fix to the night bot as \`priority:high\` (the issue \"$SUPER_TITLE\", or \"$GATE_TITLE\" while that one is open). #$num stays open: re-running the run's failed jobs merges it once they pass, a \`/promote\` once the fix is on \`$STAGING_BRANCH\` tests the newer commit instead, and \`/skip-super\` with a reason merges it now."
}

# --- the queue -------------------------------------------------------------------------------

# "#1533 Patch: the stats drill-down's card ...", from a squash commit's "(#1533)" or a merge
# commit's "Merge pull request #1533"; any other commit by its short sha. Escaped for a table cell.
row_label() {
  local s
  s=$(git log -1 --format=%s "$1")
  if [[ $s =~ ^(.*)\ \(#([0-9]+)\)$ ]]; then
    s="#${BASH_REMATCH[2]} ${BASH_REMATCH[1]}"
  elif [[ $s =~ ^Merge\ pull\ request\ \#([0-9]+)\  ]]; then
    s="#${BASH_REMATCH[1]} $(git log -1 --format=%b "$1" | awk 'NF { print; exit }' || true)"
  else
    s="\`$(git rev-parse --short "$1")\` $s"
  fi
  echo "${s//|/\\|}"
}

# The commit of main staging's site serves: the newest of its deployments that succeeded, or nothing
# when they cannot be read or name no commit this clone has. The branch can be ahead of it while a
# deploy runs.
staging_sha() {
  local id sha
  while read -r id sha; do
    [ -n "$id" ] || continue
    if [ "$(gh api "repos/$REPO/deployments/$id/statuses?per_page=1" --jq '.[0].state' 2>/dev/null || true)" = success ]; then
      git rev-parse -q --verify "$sha^{commit}" >/dev/null && echo "$sha"
      return 0
    fi
  done < <(gh api "repos/$REPO/deployments?environment=$STAGING_ENVIRONMENT&per_page=$STAGING_DEPLOYS" \
    --jq '.[] | "\(.id) \(.sha)"' 2>/dev/null || true)
}

# Where commit $1 stands when no commit whose CI passed holds it yet: its own push-to-main CI, from
# RUNS (a "sha status conclusion" line a run). A cancelled run is one a newer push replaced.
checks_cell() {
  local st
  st=$(grep -m1 "^$1 " <<<"$RUNS" | cut -d' ' -f2,3 || true)
  case $st in
    "completed failure" | "completed timed_out" | "completed startup_failure") echo "❌ checks failed" ;;
    completed* | "") echo "⏳ waits for checks" ;;
    *) echo "⏳ checks running" ;;
  esac
}

# `main`'s commit a site's tip holds: production's is a merge whose second parent is main's.
main_of() { git rev-parse --short "$(git rev-parse -q --verify "$1^2" || echo "$1")"; }

# SITES, the body's two sites and the commit of main each serves; QUEUE, what main has that production
# does not, newest first, and where each commit stands on staging and on production; WAITING, its
# length.
refresh_queue() {
  local prod green stage branch c n=0 more=0 rows='' checks scell pcell behind onbranch
  prod=$(git rev-parse -q --verify "origin/$PRODUCTION_BRANCH" || true)
  green=$(newest_green || true)
  stage=$(staging_sha || true)
  branch=$(staging_head)
  RUNS=$(gh run list --workflow ci.yml --branch main --event push --limit 200 --json headSha,status,conclusion \
    --jq '.[] | "\(.headSha) \(.status) \(.conclusion)"' 2>/dev/null || true)
  while read -r c; do
    if [ -n "$prod" ] && git merge-base --is-ancestor "$c" "$prod"; then break; fi
    if [ "$n" -ge "$LISTED_COMMITS" ]; then more=1; break; fi
    n=$((n + 1))
    checks=''
    if [ -z "$green" ] || ! git merge-base --is-ancestor "$c" "$green"; then checks=$(checks_cell "$c"); fi
    onbranch=false
    if [ -n "$branch" ] && git merge-base --is-ancestor "$c" "$branch"; then onbranch=true; fi
    if [ -n "$stage" ] && git merge-base --is-ancestor "$c" "$stage"; then scell="✅ live"
    elif [ -n "$checks" ]; then scell=$checks
    elif [ "$onbranch" = true ] && [ -n "$stage" ]; then scell="🚚 deploying"
    elif [ "$onbranch" = true ]; then scell="—"
    else scell="🕑 next staging move"; fi
    if [ "$STATUS" = testing ] && git merge-base --is-ancestor "$c" "$CAND"; then pcell="🧪 being tested in #$PR_NUMBER"
    elif [ "$STATUS" = failed ] && git merge-base --is-ancestor "$c" "$CAND"; then pcell="❌ test run failed in #$PR_NUMBER"
    elif [ "$onbranch" = true ]; then pcell="🚚 next promotion"
    elif [ -n "$checks" ]; then pcell=$checks
    else pcell="🕑 after staging"; fi
    rows+="| $(row_label "$c") | $scell | $pcell |"$'\n'
  done < <(git rev-list --first-parent origin/main)
  WAITING=$n

  SITES=$'\n### Where things are\n\n| Site | Serves `main` up to | Not there yet |\n| --- | --- | --- |\n'
  if [ -n "$prod" ]; then
    SITES+="| **Production**, jackioh.com | \`$(main_of "$prod")\` | "
    if [ "$n" = 0 ]; then SITES+="nothing"; else SITES+="$n commit(s)"; [ "$more" = 0 ] || SITES+=" or more"; fi
    SITES+=$' |\n'
  else
    SITES+=$'| **Production**, jackioh.com | nothing yet | |\n'
  fi
  if [ -n "$stage" ]; then
    behind=$(git rev-list --count --first-parent "$stage..origin/main")
    SITES+="| **Staging**, staging.jackioh.com | \`$(git rev-parse --short "$stage")\` | "
    if [ "$behind" = 0 ]; then SITES+="nothing"; else SITES+="$behind commit(s)"; fi
    SITES+=$' |\n'
  else
    SITES+=$'| **Staging**, staging.jackioh.com | could not be read | |\n'
  fi

  QUEUE=''
  [ "$n" != 0 ] || return 0
  QUEUE=$'\n### Not on production yet\n\nNewest first'
  [ "$more" = 0 ] || QUEUE+=" (and older ones)"
  QUEUE+=$'. ✅ live there · 🚚 on `_staging`, so its deploy is running, or the next promotion takes it · 🧪 in the open promotion, under test · 🕑 its checks passed, so the next move of `_staging` (every six hours) takes it, and production after that · ⏳ ❌ its checks on `main` are running or failed (the next commit whose checks pass takes it along).\n\n'
  QUEUE+=$'| Pull request | Staging | Production |\n| --- | --- | --- |\n'
  QUEUE+=$rows
}

# --- the production issue ----------------------------------------------------------------------

ensure_label() {
  gh label create "$RELEASE_LABEL" --color 5319e7 --force \
    --description "The merge of main into production (promote-production.yml)" >/dev/null
}
open_issues() {
  gh issue list --state open --label "$RELEASE_LABEL" --limit 100 --json number --jq 'map(.number) | sort | .[]'
}

title_for() {
  case $STATUS in
    testing) echo "Production: the super run is testing ${CAND:0:7} (#$PR_NUMBER)" ;;
    failed) echo "Production: the super run failed on ${CAND:0:7} (#$PR_NUMBER)" ;;
    *)
      # No count: the body's queue has it. A title with the count changed with every commit of main,
      # and GitHub keeps every retitle in the issue's timeline.
      if [ "$WAITING" = 0 ]; then echo "Production: everything on main is live"
      else echo "Production: commits on main are not live yet"; fi
      ;;
  esac
}

body_for() {
  printf '<!-- promote-production last=%s reported=%s daily=%s -->\n' "$last" "$reported" "$daily"
  printf '%s' "$SITES"
  case $STATUS in
    testing)
      printf '\n**Next for production:** #%s moves it up to `%s` once the full test run (super) passes on it%s. It then merges and deploys by itself.\n' \
        "$PR_NUMBER" "${CAND:0:12}" "${SUPER_URL:+ ([run]($SUPER_URL))}"
      ;;
    failed)
      printf '\n**Next for production:** the full test run (super) failed on `%s` ([run](%s)), so #%s waits. Its fix is the night bot'"'"'s ("%s", or "%s" while that one is open). Re-running the failed jobs merges #%s once they pass; the next daily run on `_staging` that passes, or a `/promote` once the fix is on `_staging`, takes a newer commit instead.\n' \
        "${CAND:0:12}" "$SUPER_URL" "$PR_NUMBER" "$SUPER_TITLE" "$GATE_TITLE" "$PR_NUMBER"
      ;;
    *)
      if [ "$WAITING" = 0 ]; then
        printf '\n**Next for production:** nothing to do: everything on `main` is live.\n'
      else
        printf '\n**Next for production:** the newest full test run (super) on `_staging` that passed every gating job puts the commit it tested live, once 24 hours have passed since production last moved. Comment `/promote` to test and promote staging'"'"'s commit now.\n'
      fi
      ;;
  esac
  printf '%s' "$QUEUE"
  cat <<'TEXT'

### How the sites move

- **Staging** moves by itself every six hours: the `_staging` branch takes `main`'s newest commit whose checks (`ci.yml`) passed, and the site deploys it. While the full test run on `_staging` is red it holds still, until the night bot's fix closes "CI: daily super run failed"; then it takes `main`'s first green commit after that, and the full test run starts on it at once. *promote staging* in the Actions tab moves it now.
- **Production** moves by itself at most once every 24 hours: the full test run (`super.yml`) runs on each new commit of `_staging`, and the newest one that passed every gating job goes live once 24 hours have passed since production last moved. `/promote` goes sooner, once the same test run passes on staging's commit.

### Commands

Comment here. Only people with write access are heard; a command gets a 👍, or a 😕 when it was refused, and a reply.

| Comment | Effect |
| --- | --- |
| `/promote` | Sooner than the daily promotion: opens a pull request of `_staging`'s commit into `_production`. The full test run (`super.yml`) tests it, and it merges and deploys once every gating job passes. A red run hands its fix to the night bot as `priority:high`, and the pull request waits. |
| `/promote <sha>` | The same, for that commit of `_staging`. |
| `/skip-super <reason>` | The emergency way: merges the open pull request, or `_staging`'s commit, now, without the full test run. The reason is required, and it is recorded here and on the pull request with who and which commit. |
| `/cancel` | Closes the open pull request. Nothing merges. |

A newer `/promote`, or the daily promotion of a newer commit, closes the open pull request as superseded. Running *promote production* from the Actions tab does the same as `/promote`, or as `/skip-super` with its reason box filled. A promotion or a deploy that fails opens "CI: production promotion failed" for the night bot (`promote-production.yml`'s `report`).
TEXT
  printf '\nA fresh issue takes over from this one every %s days, carrying its state, so the thread stays short: [the closed ones](%s) are the history. Plan: `docs/deploy-cloudflare.md`. Written by `scripts/promote-production.sh`; the first line is its state, so leave it be.\n' \
    "$ROTATE_DAYS" "${GITHUB_SERVER_URL:-https://github.com}/$REPO/issues?q=is%3Aissue+is%3Aclosed+label%3A%22${RELEASE_LABEL// /+}%22"
}

# Reads issue $1, or starts its state afresh when it has lost its state line. A line the countdown
# wrote before 2026-11-02 (`due=… held=… last=…`) keeps its `last`, and one from before the daily
# promotion (no `daily`) starts it at none: production already holding the commit a passing run
# tested makes that run a no-op.
load_issue() {
  local m info
  info=$(try gh issue view "$1" --json title,body,createdAt)
  title=$(jq -r .title <<<"$info")
  body=$(jq -r .body <<<"$info" | tr -d '\r')
  created=$(jq -r '.createdAt // empty | fromdateiso8601' <<<"$info" 2>/dev/null) \
    || echo "::warning::#$1's createdAt did not parse, so it is not handed over to a fresh issue."
  m=$(grep -o 'promote-production [^>]*' <<<"$body" | head -n1 || true)
  last=0 reported=- daily=-
  if [[ $m =~ last=([0-9]+) ]]; then last=${BASH_REMATCH[1]}; else echo "#$1 has lost its state line; starting it afresh."; fi
  if [[ $m =~ reported=([0-9.]+) ]]; then reported=${BASH_REMATCH[1]}; fi
  if [[ $m =~ daily=([0-9]+) ]]; then daily=${BASH_REMATCH[1]}; fi
}
save_issue() {
  local f want text
  want=$(title_for)
  text=$(body_for)
  if [ "$text" != "$body" ] || [ "$want" != "$title" ]; then
    f=$(mktemp)
    printf '%s\n' "$text" > "$f"
    try gh issue edit "$ISSUE" --title "$want" --body-file "$f"
    rm -f "$f"
  fi
  title=$want body=$text
}
# Opens a production issue holding the state in hand (last, reported, daily), and makes it ISSUE.
new_issue() {
  local f url
  title=$(title_for) body=$(body_for) created=$NOW
  f=$(mktemp)
  printf '%s\n' "$body" > "$f"
  ensure_label
  url=$(try gh issue create --title "$title" --label "$RELEASE_LABEL" --label "$HUMAN_LABEL" \
    --assignee "$ASSIGNEES" --body-file "$f")
  rm -f "$f"
  ISSUE=${url##*/}
}
# The production issue, ISSUE: the oldest open one, a newer duplicate closed; or a new one when none
# is open.
find_issue() {
  local issues n
  issues=$(open_issues)
  if [ -z "$issues" ]; then
    last=0 reported=- daily=-
    new_issue
    echo "Opened #$ISSUE, the production issue."
  else
    ISSUE=$(head -n1 <<<"$issues")
    for n in $issues; do
      [ "$n" = "$ISSUE" ] || gh issue close "$n" --reason "not planned" --comment "Superseded by #$ISSUE, the production issue that stays open."
    done
  fi
  load_issue "$ISSUE"
}
# Once ISSUE is ROTATE_DAYS old, a fresh one takes over with its state line (comment ids are the
# repository's, so `last` holds across issues), and the old one is retitled with the days it covered
# and closed with a link to the new one. Run after this run's replies, which stay with the comments
# they answer.
rotate_issue() {
  local old=$ISSUE span
  [ -n "$created" ] && [ $((NOW - created)) -ge $((ROTATE_DAYS * 86400)) ] || return 0
  span="$(jq -rn --argjson t "$created" '$t | strftime("%Y-%m-%d")') to $(jq -rn --argjson t "$NOW" '$t | strftime("%Y-%m-%d")')"
  new_issue
  try gh issue close "$old" --reason completed \
    --comment "Continued in #$ISSUE: a fresh production issue takes over every $ROTATE_DAYS days, with this one's state, so no thread grows long. Comment there from now on."
  try gh issue edit "$old" --title "Production, $span (continued in #$ISSUE)"
  echo "Opened #$ISSUE, the production issue from now on; closed #$old ($span)."
}
say() { try gh issue comment "$ISSUE" --body "$1" >/dev/null; }
react() { gh api -X POST "repos/$REPO/issues/comments/$1/reactions" -f content="$2" --silent >/dev/null || true; }

# --- the commands --------------------------------------------------------------------------------

# Says on the issue what came of a promotion's RESULT, asked by $1.
said_promote() {
  case $RESULT in
    opened) say "Opened #$PR_NUMBER ($1): $COUNT commit(s) of \`$STAGING_BRANCH\` up to \`${CAND:0:12}\`, catalog $CATALOG. The super run tests it now, and it merges and deploys once every gating job passes." ;;
    testing) say "#$PR_NUMBER already promotes \`${CAND:0:12}\`; the super run is on it." ;;
    uptodate) say "Nothing to merge: \`$PRODUCTION_BRANCH\` already has \`${CAND:0:12}\`." ;;
    waiting) say "Not promoting \`${CAND:0:12}\` yet: \`main\` has changed \`.github/workflows\` since it, and GitHub refuses this workflow's token that push. Ask again once \`$STAGING_BRANCH\` has main's change (promote-staging.yml moves it every six hours), or give the workflow BOT_GITHUB_TOKEN." ;;
    noproduction) say "\`$PRODUCTION_BRANCH\` does not exist yet, so a pull request has nothing to merge into: \`/skip-super\` with a reason creates it at \`${CAND:0:12}\`." ;;
  esac
}
# The same for /skip-super, asked by $1 for reason $2.
said_skip() {
  case $RESULT in
    merged) say "Merged #$PR_NUMBER into production without the super run, at @$1's word: $2 ($COUNT commit(s) up to \`${CAND:0:12}\`, catalog $CATALOG). The deploy follows. $(run_link)" ;;
    created) say "Created \`$PRODUCTION_BRANCH\` at \`${CAND:0:12}\` without the super run, at @$1's word: $2. The deploy follows." ;;
    *) said_promote "@$1" ;;
  esac
}

# Reads the comments on the issue newer than `last` and carries out each command, in order. When the
# comment that woke this run is on a production issue that has since closed (COMMENT_ISSUE), that
# one's comments are read too, so a command left there is not lost; the replies come here.
apply_commands() {
  local line id who cmdline cmd arg sha p num head from=$ISSUE
  [ -z "$COMMENT_ISSUE" ] || [ "$COMMENT_ISSUE" = "$ISSUE" ] || from="$ISSUE $COMMENT_ISSUE"
  while IFS= read -r line; do
    id=$(jq -r .id <<<"$line")
    [ "$id" -gt "$last" ] || continue
    last=$id
    cmdline=$(jq -r .body <<<"$line" | tr -d '\r' \
      | grep -iE -m1 '^[[:space:]]*/(promote|fast-forward|skip-super|cancel|hold|resume|release|unhold|delay)([[:space:]]|$)' || true)
    [ -n "$cmdline" ] || continue
    read -r cmd arg <<<"$cmdline"
    cmd=$(tr '[:upper:]' '[:lower:]' <<<"${cmd#/}")
    who=$(jq -r .login <<<"$line")
    if ! jq -e '(.assoc == "OWNER" or .assoc == "MEMBER" or .assoc == "COLLABORATOR") and (.bot | not)' <<<"$line" >/dev/null; then
      echo "Comment $id: /$cmd from $who ignored: not someone with write access."
      react "$id" confused
      continue
    fi
    case $cmd in
      promote | fast-forward)
        sha=''
        if [[ ${arg%% *} =~ ^[0-9a-fA-F]{7,40}$ ]]; then sha=${arg%% *}; fi
        WHY="/$cmd from @$who"
        if ! vet "$sha"; then react "$id" confused; say "$WHY_NOT"; continue; fi
        open_candidate
        said_promote "@$who"
        ;;
      skip-super)
        if [ -z "${arg// /}" ]; then
          react "$id" confused
          say "\`/skip-super\` needs a reason after it, such as \`/skip-super the fuzz wave is red on a seed this change does not touch\`: the reason is recorded with the merge."
          continue
        fi
        WHY="/skip-super from @$who: $arg"
        if ! skip_super "$who" "$arg" ""; then react "$id" confused; say "$WHY_NOT"; continue; fi
        said_skip "$who" "$arg"
        ;;
      cancel)
        p=$(pending)
        if [ -z "$p" ]; then
          say "No promotion pull request is open, so there is nothing to cancel."
        else
          read -r num head _ <<<"$p"
          try promoter pr close "$num" --comment "Cancelled by @$who on #$ISSUE."
          promoter api -X DELETE "repos/$REPO/git/refs/heads/$head" --silent || true
          say "Closed #$num, as @$who asked. Nothing merges."
        fi
        ;;
      *)
        react "$id" confused
        say "There is nothing to hold, resume or delay: production follows the super run, promoting itself when the daily run on \`$STAGING_BRANCH\` passes, or a \`/promote\` here once its own run passes. \`/cancel\` closes an open promotion pull request."
        continue
        ;;
    esac
    react "$id" '+1'
  done < <(for n in $from; do
      gh api "repos/$REPO/issues/$n/comments" --paginate \
        --jq '.[] | {id, login: .user.login, bot: (.user.type == "Bot"), assoc: .author_association, at: .created_at, body} | tojson'
    done | jq -c -s 'sort_by(.id) | .[]')
}

# A manual run: /promote for INPUT_SHA, or /skip-super with INPUT_SKIP_REASON.
dispatch() {
  local who=${ACTOR:-someone}
  if [ -n "${INPUT_SKIP_REASON// /}" ]; then
    WHY="a manual run by @$who, without the super run: $INPUT_SKIP_REASON"
    skip_super "$who" "$INPUT_SKIP_REASON" "$INPUT_SHA" || fail "$WHY_NOT"
    [ "$RESULT" != waiting ] || fail "Nothing merged: main has changed .github/workflows since ${CAND:0:12}, and GitHub refuses this workflow's token a push of workflow files that differ from main's. Run this again once $STAGING_BRANCH has main's change, or give the workflow BOT_GITHUB_TOKEN."
    said_skip "$who" "$INPUT_SKIP_REASON"
    return 0
  fi
  WHY="a manual run by @$who"
  vet "$INPUT_SHA" || fail "$WHY_NOT"
  open_candidate
  case $RESULT in
    waiting) fail "Nothing opened: main has changed .github/workflows since ${CAND:0:12}, and GitHub refuses this workflow's token a push of workflow files that differ from main's. Run this again once $STAGING_BRANCH has main's change, or give the workflow BOT_GITHUB_TOKEN." ;;
    noproduction) fail "production does not exist yet: run this again with a skip_super_reason, which creates it." ;;
    uptodate) ;;
    *) said_promote "by hand, @$who" ;;
  esac
}

# --- the events ------------------------------------------------------------------------------

case $EVENT in
  issue_comment | workflow_run | workflow_dispatch) ;;
  *) fail "promote-production.sh does not handle the $EVENT event: production follows a passing super run, by itself or on /promote." ;;
esac

# staging is the candidates' branch and production the one they go to: each fetched whole, as the
# checkout has main's alone (promote-production.yml's). Either may not exist yet.
for b in "$STAGING_BRANCH" "$PRODUCTION_BRANCH"; do
  git fetch -q origin "+refs/heads/$b:refs/remotes/origin/$b" 2>/dev/null || true
done
SITES='' QUEUE='' STATUS=idle WAITING=0 WHY='' RESULT='' PR_NUMBER='' BRANCH='' CAND='' VETTED='' SUPER_URL='' COUNT=0 CATALOG='' created=''
find_issue
case $EVENT in
  issue_comment) apply_commands ;;
  workflow_dispatch) dispatch ;;
esac
daily_promotion
reconcile
refresh_queue
rotate_issue
save_issue
