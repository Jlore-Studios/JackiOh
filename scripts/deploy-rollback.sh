#!/usr/bin/env bash
# A deploy whose live check shows the build itself broke the site puts back what was live before
# (#6018). deploy-staging.yml and promote-production.yml's `deploy` job run it three times:
#
#   scripts/deploy-rollback.sh record   before `wrangler deploy`: what is live, so it can be put back
#   scripts/deploy-rollback.sh decide   after a check failed: what to do about it (below)
#   scripts/deploy-rollback.sh report   after that: the site's issue, opened or commented on
#
# `record` writes to GITHUB_OUTPUT: `previous`, the commit the live server reports (its
# `x-deployed-commit` at /api/catalog, as .github/actions/poll-live reads it; empty when it does not
# answer); `version`, the Worker version serving all or most of the traffic (`wrangler deployments
# status`); `image`, the image the site's container application runs (`wrangler containers list`);
# and `migrations`, the files under MIGRATIONS_DIR that NEW adds to PREVIOUS (a new file there is a
# new migration: the server's `release` applies every migrations/*.sql in order, crates/server/README.md),
# or `unknown` when the two cannot be compared. The version and the image are named in the issue.
#
# `decide` reads the outcomes of the workflow's checks and writes `action` and `why`:
#   - LIVE failed: the server did not report NEW at /api/catalog within the deploy's wait (poll-live).
#     That is the build's: a server that does not start, or does not answer, shows here, since the
#     server's `/readyz` is the Worker's alone (apps/edge's `run_worker_first` sends only `/api/*` and
#     `/ws/*` to it).
#   - STATS_AFTER failed (.github/actions/check-stats, once the server reported NEW): compared with
#     STATS_BEFORE, the same check run before the deploy against the build it replaced. Passed before:
#     the build's. Failed before too: the database's load, not the build's, and rolling back would
#     fail the same check (`database`: no rollback; the issue gives both measurements). Not run before
#     (a site whose old build predates the check, or one that did not answer): `ask`.
#   - The build's, when the deploy carries a migration (MIGRATIONS not empty): migrations are
#     forward-only, so the build that does not know the new schema is not put back by itself: `ask`.
#   - The build's, with no PREVIOUS (or PREVIOUS is NEW): nothing to put back: `ask`.
#   - The build's otherwise: `rollback`. The workflow then deploys PREVIOUS again from a checkout of it
#     (its web build, and the server image scripts/server-image.sh names by PREVIOUS's inputs, which is
#     the image that was live) and waits for the server to report PREVIOUS.
#   - Anything else (a failed build, bundle check, deploy or page check): `none`, a red run as before.
#
# `report` opens SITE_NAME's issue, or comments on the one open: labelled HUMAN_LABEL and TYPE_LABEL,
# assigned to each login ASSIGNEES lists (HUMAN_ALERT_ASSIGNEES; none when it is empty), and `priority:high` when PRIORITY is true (production's, not staging's). After
# a rollback its title is ROLLBACK_TITLE, which holds the site's next promotion until a person closes
# it (scripts/promote-production.sh's and scripts/promote-staging.sh's HOLD_TITLE): BRANCH is not moved
# back, so the branch and the site now differ. Otherwise CHECK_TITLE, which holds nothing. With
# REHEARSAL set to anything but `none` (deploy-staging.yml's `rehearse` input, which made the check
# fail on purpose), the issue says so first.
#
# apps/web/src/net/deploy-rollback.test.ts holds it, against stand-ins for curl, wrangler and gh.
# The backticks in the printf formats below are Markdown for GitHub, not command substitutions.
# shellcheck disable=SC2016
set -euo pipefail

: "${MIGRATIONS_DIR:=crates/server/migrations}"
: "${SITE_NAME:=production}"
: "${ROLLBACK_TITLE:=CI: $SITE_NAME deploy rolled back}"
: "${CHECK_TITLE:=CI: $SITE_NAME deploy failed its live check}"
: "${HUMAN_LABEL:=human}"
: "${TYPE_LABEL:=architecture}"
: "${PRIORITY:=false}"
# One request's limit, as poll-live's: the one that finds the server asleep waits for it to start.
: "${REQUEST_SECONDS:=120}"

say() { echo "deploy-rollback: $*"; }
fail() { echo "::error::deploy-rollback: $*" >&2; exit 1; }
wrangler() { pnpm --dir apps/edge exec wrangler "$@"; }
output() { echo "$1" >> "${GITHUB_OUTPUT:-/dev/null}"; }
short() { printf '%s' "${1:0:12}"; }

# The Worker version serving the most of WORKER's traffic, or nothing.
version() {
  wrangler deployments status --name "$WORKER" --json 2>/dev/null |
    jq -r '.versions // [] | max_by(.percentage) // {} | .version_id // empty' 2>/dev/null || true
}

record() {
  : "${SITE:?}" "${WORKER:?}" "${CONTAINER:?}" "${NEW:?}"
  local headers previous='' version image migrations='' access=()
  if [ -n "${ACCESS_ID:-}" ]; then
    access=(-H "CF-Access-Client-Id: $ACCESS_ID" -H "CF-Access-Client-Secret: ${ACCESS_SECRET:-}")
  fi
  headers=$(mktemp)
  curl -sS -m "$REQUEST_SECONDS" -D "$headers" -o /dev/null "${access[@]}" "$SITE/api/catalog" 2>/dev/null || true
  previous=$(tr -d '\r' < "$headers" | awk -F': *' 'tolower($1) == "x-deployed-commit" { print tolower($2); exit }')
  rm -f "$headers"
  if ! [[ $previous =~ ^[0-9a-f]{40}$ ]]; then
    echo "::warning::$SITE/api/catalog reported no commit before the deploy, so a deploy that breaks the site has nothing recorded to roll back to."
    previous=''
  fi
  version=$(version)
  image=$(wrangler containers list --json 2>/dev/null |
    jq -r --arg name "$CONTAINER" '.[] | select(.name == $name) | .image // .configuration.image // empty' 2>/dev/null |
    head -n 1 || true)
  if [ -n "$previous" ]; then
    git cat-file -e "$previous^{commit}" 2>/dev/null || git fetch -q --depth 1 origin "$previous" 2>/dev/null || true
    if ! migrations=$(git diff --name-only --diff-filter=A "$previous" "$NEW" -- "$MIGRATIONS_DIR" 2>/dev/null); then
      migrations=unknown
    fi
  fi
  migrations=$(tr '\n' ' ' <<<"$migrations" | sed 's/ *$//')
  say "live before the deploy: commit ${previous:-(none reported)}, Worker version ${version:-(unknown)}, image ${image:-(unknown)}"
  [ -z "$migrations" ] || say "the deploy carries migrations: $migrations"
  output "previous=$previous"
  output "version=$version"
  output "image=$image"
  output "migrations=$migrations"
}

decide() {
  : "${NEW:?}"
  local action=none why='' build=''
  case "${LIVE:-}/${STATS_AFTER:-}/${STATS_BEFORE:-}" in
    failure/*)
      build="the server did not report \`$(short "$NEW")\` at /api/catalog within the deploy's wait"
      ;;
    success/failure/success)
      build="the card statistics did not load after the deploy, and did before it"
      ;;
    success/failure/failure)
      action=database
      why="the card statistics did not load before the deploy either, so the database's load is at fault, not the build, and rolling back would fail the same check"
      ;;
    success/failure/*)
      action=ask
      why="the card statistics did not load after the deploy, and their check did not run before it, so whether the build or the database is at fault is not known"
      ;;
  esac
  if [ -n "$build" ]; then
    if [ -n "${MIGRATIONS:-}" ]; then
      action=ask
      if [ "$MIGRATIONS" = unknown ]; then
        why="$build; whether the deploy carries a migration could not be told, and migrations are forward-only"
      else
        why="$build; the deploy carries a migration ($MIGRATIONS), and migrations are forward-only"
      fi
    elif [ -z "${PREVIOUS:-}" ] || [ "$PREVIOUS" = "$NEW" ]; then
      action=ask
      why="$build; no other commit was live before it to roll back to"
    else
      action=rollback
      why=$build
    fi
  fi
  say "$action${why:+: $why}"
  output "action=$action"
  output "why=$why"
  if [ "$action" != none ] && [ -n "${WORKER:-}" ]; then output "version=$(version)"; fi
}

report() {
  : "${NEW:?}" "${ACTION:?}" "${BRANCH:?}" "${RUN_URL:?}"
  # HUMAN_ALERT_ASSIGNEES may be unset (#6078, #6164): the issue then opens unassigned, with a warning.
  : "${ASSIGNEES:=}"
  local title open f url number held who labels=()
  case $SITE_NAME in
    production) held="production's next promotion (scripts/promote-production.sh) is held" ;;
    *) held="\`$BRANCH\` does not move by itself (scripts/promote-staging.sh)" ;;
  esac
  f=$(mktemp)
  {
    if [ -n "${REHEARSAL:-}" ] && [ "$REHEARSAL" != none ]; then
      printf 'A rehearsal (`rehearse=%s`): the check below was made to fail on purpose, and nothing is known to be wrong with the build. Close this once it has been read.\n\n' "$REHEARSAL"
    fi
    printf '[The deploy](%s) put `%s` live on %s, and %s.\n\n' "$RUN_URL" "$(short "$NEW")" "$SITE_NAME" "$WHY"
    case $ACTION in
      rollback)
        if [ "${ROLLED_BACK:-}" = success ]; then
          printf 'So it rolled back: it deployed `%s`, what was live before, again, and the server reports it (`x-deployed-commit`).\n\n' "$(short "$PREVIOUS")"
        else
          printf 'So it rolled back to `%s`, what was live before, but the server did not report it either (the rollback'"'"'s check: %s). Look at the site now: it may be down.\n\n' "$(short "$PREVIOUS")" "${ROLLED_BACK:-not run}"
        fi
        ;;
      database) printf 'It did not roll back: the new build stays live.\n\n' ;;
      *) printf 'It did not roll back, so the new build stays live: a person decides whether to fix it forward on `main` or roll it back by hand (docs/deploy-cloudflare.md, section 5, Roll back).\n\n' ;;
    esac
    printf -- '- Deployed: `%s`, Worker version `%s`, image `%s`\n' "$NEW" "${VERSION_AFTER:-unknown}" "${IMAGE_AFTER:-unknown}"
    printf -- '- Live before: `%s`, Worker version `%s`, image `%s`\n' "${PREVIOUS:-unknown}" "${VERSION_BEFORE:-unknown}" "${IMAGE_BEFORE:-unknown}"
    [ "$ACTION" != rollback ] || printf -- '- Rolled back to: `%s`, Worker version `%s`, image `%s`\n' "$PREVIOUS" "${VERSION_ROLLBACK:-unknown}" "${IMAGE_ROLLBACK:-unknown}"
    printf -- '- Card statistics before the deploy: %s\n' "${STATS_BEFORE_RESULT:-not run}"
    printf -- '- Card statistics after the deploy: %s\n' "${STATS_AFTER_RESULT:-not run}"
    printf -- '- Migrations the deploy carries: %s\n' "${MIGRATIONS:-none}"
    if [ "$ACTION" = rollback ] && [ -n "${REHEARSAL:-}" ] && [ "$REHEARSAL" != none ] && [ "${ROLLED_BACK:-}" = success ]; then
      # A rehearsal deploys an older commit of the branch on purpose (deploy-staging.yml's header), so
      # the rollback put the branch's head back: the two agree, and only this issue holds the branch.
      printf '\nThe rehearsal deployed `%s` on purpose, and the rollback put back what `%s` holds, so the branch and the site agree again; %s until this issue is closed.\n' \
        "$(short "$NEW")" "$BRANCH" "$held"
    elif [ "$ACTION" = rollback ]; then
      printf '\n`%s` still holds `%s`, so the branch and the site now differ, and %s until this issue is closed. Fix the cause on `main` (the run'"'"'s failed step names it), then close this, and the next promotion deploys the fix.\n' \
        "$BRANCH" "$(short "$NEW")" "$held"
    fi
    printf '\n---\n_Posted by `scripts/deploy-rollback.sh` (#6018)._\n'
  } > "$f"
  title=$CHECK_TITLE
  [ "$ACTION" != rollback ] || title=$ROLLBACK_TITLE
  open=$(TITLE=$title gh issue list --state open --search "in:title \"$title\"" --json number,title \
    --jq 'map(select(.title == env.TITLE)) | .[0].number // empty')
  if [ -n "$open" ]; then
    gh issue comment "$open" --body-file "$f" >/dev/null
    say "commented on #$open"
  else
    labels=(--label "$HUMAN_LABEL" --label "$TYPE_LABEL")
    [ "$PRIORITY" != true ] || labels+=(--label "priority:high")
    url=$(gh issue create --title "$title" "${labels[@]}" --body-file "$f")
    number=${url##*/}
    say "opened #$number: $title"
    # One login at a time, as the other alerts do: a refused one leaves the issue and the others'.
    for who in ${ASSIGNEES//,/ }; do
      gh issue edit "$number" --add-assignee "$who" >/dev/null || echo "::warning::could not assign $who to #$number"
    done
    [ -n "$ASSIGNEES" ] || echo "::warning::HUMAN_ALERT_ASSIGNEES is not set, so #$number waits on a person and names none (#6078)"
  fi
  rm -f "$f"
  echo "### $title" >> "${GITHUB_STEP_SUMMARY:-/dev/null}"
}

[ $# -eq 1 ] || fail "usage: $0 record | decide | report"
case $1 in
  record) record ;;
  decide) decide ;;
  report) report ;;
  *) fail "unknown command $1: record, decide or report" ;;
esac
