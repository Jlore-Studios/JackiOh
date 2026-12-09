#!/usr/bin/env bash
# `.github/actions/bot-token`'s check (#6012): is BOT_GITHUB_TOKEN, @jgoetzmann-bot's classic token
# (docs/repository-secrets.md), still accepted for what its workflows do with it? Each workflow that
# reads the secret runs it before the first step that uses the token, and spec-fold.yml runs it daily
# with DAILY=true. One harmless call for each thing the token must do, and what each proves:
#
#   GET /user                  the token is accepted at all (a 401 is an expired or revoked token).
#                              Its X-OAuth-Scopes header is a classic token's scopes: `public_repo`
#                              (or `repo`) to write, `workflow` to push a commit that carries a
#                              workflow change, as promotions and the bots' merges of main do. Its
#                              GitHub-Authentication-Token-Expiration header, sent for a token that
#                              has an expiry, is the date it stops working.
#   GET /repos/<repo>          the token can read this repository.
#   GET <repo>.git/info/refs?service=git-receive-pack
#                              the token can push: the advertisement `git push` (and `git push
#                              --dry-run`) asks for first, which GitHub answers 200 only to a token
#                              with write access. It needs no checkout, so it runs before one.
#
# A 401, or a 403 or 404 that is no rate limit, is a refusal: it writes `refused=true` to the step's
# outputs, opens or comments on the one issue for people titled for the cause (TITLE), and fails. A
# rate limit, a 5xx or a network error proves nothing about the token, so it warns and passes, and the
# step that uses the token fails or succeeds on its own. A secret that is not set passes too (the
# bots and the promotions fall back to the run's own token), except daily, which reports it. Daily, a
# token that expires within EXPIRY_WARN_DAYS opens the same issue without failing.
#
# The issue is written with the run's own token (GH_TOKEN), never the bot's, labelled `human` and
# `priority:high` and assigned as it opens to ASSIGNEES, the logins the repository variable
# HUMAN_ALERT_ASSIGNEES lists (#6078), commas or spaces between them, never the bot; with none it
# opens all the same and the run warns. While it is open, a workflow comments on it once: a hidden
# marker per workflow and cause says which have.
#
# Env: TOKEN (the bot's token), GH_TOKEN (the run's), DAILY, ASSIGNEES, and GitHub's own
# GITHUB_REPOSITORY, GITHUB_WORKFLOW_REF, GITHUB_JOB, GITHUB_RUN_ID, GITHUB_SERVER_URL,
# GITHUB_API_URL and GITHUB_OUTPUT. It never prints the token.
set -euo pipefail

# shellcheck disable=SC2016 # the backticks are Markdown's, not a command.
TITLE='`BOT_GITHUB_TOKEN` was refused'
EXPIRY_WARN_DAYS=14

REPO=$GITHUB_REPOSITORY
API=${GITHUB_API_URL:-https://api.github.com}
SERVER=${GITHUB_SERVER_URL:-https://github.com}
WORKFLOW=${GITHUB_WORKFLOW_REF%@*}
WORKFLOW=${WORKFLOW##*/}
RUN_URL="$SERVER/$REPO/actions/runs/$GITHUB_RUN_ID"
DAILY=${DAILY:-false}
export TITLE

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

# probe <url> [curl args...]: the call's HTTP status in $code ("000" when it never answered),
# its headers in $tmp/h and its body in $tmp/b.
probe() {
  local url=$1
  shift
  : > "$tmp/h"
  : > "$tmp/b"
  code=$(curl -sS --max-time 30 --retry 2 -o "$tmp/b" -D "$tmp/h" -w '%{http_code}' "$@" "$url") || code=000
}

# header <name>: the last value of a response header in $tmp/h, case ignored.
header() {
  grep -i "^$1:" "$tmp/h" | tail -n 1 | cut -d: -f2- | tr -d '\r' | sed 's/^ *//; s/ *$//' || true
}

# verdict: ok, refused or unsure, from $code and the response.
verdict() {
  case $code in
    2??) echo ok ;;
    401) echo refused ;;
    403 | 404 | 429)
      if [ "$(header x-ratelimit-remaining)" = 0 ] || grep -qi 'rate limit' "$tmp/b"; then
        echo unsure
      elif [ "$code" = 429 ]; then
        echo unsure
      else
        echo refused
      fi
      ;;
    *) echo unsure ;;
  esac
}

said_by() {
  printf '<!-- bot-token: %s %s -->' "$WORKFLOW" "$1"
}

# report <cause> <what was found>: the one issue for people, opened or commented on once per
# workflow and cause.
report() {
  local cause=$1 what=$2 marker open said body
  marker=$(said_by "$cause")
  body=$(printf '%s\n' \
    "$what" \
    "" \
    "Found by \`$WORKFLOW\`'s job \`$GITHUB_JOB\` ([the run]($RUN_URL)), before it used the token. Every workflow that writes with \`BOT_GITHUB_TOKEN\` stops at the same check until it is replaced: the night bot, the promotions to staging and production, the patch ship, the spec fold, the win-rate refresh, the releases and the shadow-ban sweep." \
    "" \
    "**What a person does:** replace the secret as [docs/repository-secrets.md](../blob/main/docs/repository-secrets.md#when-bot_github_token-is-refused) says, under \"When \`BOT_GITHUB_TOKEN\` is refused\", then run again the workflows it lists, and close this. The night bot cannot rotate a token, so this is not assigned to it." \
    "" \
    "$marker" \
    "" \
    "---" \
    "_Posted by \`.github/actions/bot-token\` with the run's own token._")
  open=$(gh issue list -R "$REPO" --state open --limit 100 --search "in:title BOT_GITHUB_TOKEN refused" \
    --json number,title --jq 'map(select(.title == env.TITLE)) | .[0].number // empty')
  if [ -n "$open" ]; then
    said=$(gh issue view "$open" -R "$REPO" --comments --json body,comments --jq '.body, .comments[].body')
    case $said in
      *"$marker"*)
        echo "#$open already says this for $WORKFLOW"
        return 0
        ;;
    esac
    gh issue comment "$open" -R "$REPO" --body "$body"
    echo "commented on #$open"
    return 0
  fi
  url=$(gh issue create -R "$REPO" --title "$TITLE" --label human --label "priority:high" --body "$body")
  echo "opened $url"
  local who
  for who in ${ASSIGNEES//,/ }; do
    gh issue edit "${url##*/}" -R "$REPO" --add-assignee "$who" ||
      echo "::warning::could not assign ${url##*/} to @$who"
  done
  [ -n "${ASSIGNEES//[, ]/}" ] ||
    echo "::warning::HUMAN_ALERT_ASSIGNEES is not set, so $url waits on a person and names none (#6078)"
}

refuse() {
  echo "refused=true" >> "$GITHUB_OUTPUT"
  echo "::error::BOT_GITHUB_TOKEN was refused: $1"
  report refused "\`BOT_GITHUB_TOKEN\`, \`@jgoetzmann-bot\`'s token, was refused: $1"
  exit 1
}

echo "refused=false" >> "$GITHUB_OUTPUT"

if [ -z "${TOKEN:-}" ]; then
  if [ "$DAILY" = true ]; then
    refuse "the secret is empty: it is not set (Settings -> Secrets and variables -> Actions)."
  fi
  echo "::notice::BOT_GITHUB_TOKEN is not set, so there is nothing to check; the workflow falls back as it does without it."
  exit 0
fi

auth=(-H "Authorization: Bearer $TOKEN" -H "Accept: application/vnd.github+json")

probe "$API/user" "${auth[@]}"
case $(verdict) in
  refused) refuse "\`GET /user\` answered $code, so the token expired, was revoked or is wrong." ;;
  unsure)
    echo "::warning::GET /user answered $code (a rate limit or GitHub itself), which says nothing about BOT_GITHUB_TOKEN; not checked this run."
    exit 0
    ;;
esac
scopes=$(header x-oauth-scopes)
expires=$(header github-authentication-token-expiration)
if grep -qi '^x-oauth-scopes:' "$tmp/h"; then
  scope_list=",$(tr -d ' ' <<< "$scopes"),"
  case $scope_list in
    *,public_repo,* | *,repo,*) ;;
    *) refuse "its scopes (\`GET /user\`'s X-OAuth-Scopes: \`${scopes:-none}\`) lack \`public_repo\`, so it cannot write to the repository." ;;
  esac
  case $scope_list in
    *,workflow,*) ;;
    *) refuse "its scopes (\`GET /user\`'s X-OAuth-Scopes: \`${scopes:-none}\`) lack \`workflow\`, so a push that carries a workflow change is refused." ;;
  esac
else
  echo "::warning::GET /user sent no X-OAuth-Scopes header, so BOT_GITHUB_TOKEN is not a classic token, which bot/README.md (Setting it up) says it must be; only the calls below are checked."
fi

probe "$API/repos/$REPO" "${auth[@]}"
case $(verdict) in
  refused) refuse "\`GET /repos/$REPO\` answered $code, so it cannot read the repository." ;;
  unsure) echo "::warning::GET /repos/$REPO answered $code; the read is not checked this run." ;;
esac

probe "$SERVER/$REPO.git/info/refs?service=git-receive-pack" -u "x-access-token:$TOKEN"
case $(verdict) in
  refused) refuse "\`git push\`'s first request (\`$REPO.git/info/refs?service=git-receive-pack\`) answered $code, so it cannot push: the account may have lost write access." ;;
  unsure) echo "::warning::the push check answered $code; the push is not checked this run." ;;
esac

if [ -n "$expires" ]; then
  left=$(( ($(date -u -d "$expires" +%s) - $(date -u +%s)) / 86400 ))
  echo "BOT_GITHUB_TOKEN is accepted; it expires on $expires, in $left days."
  if [ "$left" -le "$EXPIRY_WARN_DAYS" ]; then
    echo "::warning::BOT_GITHUB_TOKEN expires on $expires, in $left days."
    if [ "$DAILY" = true ]; then
      report "expires-$(date -u -d "$expires" +%F)" "\`BOT_GITHUB_TOKEN\`, \`@jgoetzmann-bot\`'s token, is still accepted but expires on $expires, in $left days. Replace it before then."
    fi
  fi
else
  echo "BOT_GITHUB_TOKEN is accepted; it has no expiry date."
fi
