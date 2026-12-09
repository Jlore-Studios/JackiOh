#!/bin/sh
# R5664000: tells a person that the gather lane failed, through one issue labelled `human`. gather.yml
# calls it when a part fails or a finished day is still unfiled hours after it closed, and
# gather-production.yml when a filing fails.
#
#   sh training/gather-alert.sh <title> <body file>
#
# The issue is found by its exact title among the open ones. While one is open, another failure adds
# its body there as a comment and opens nothing, as db-size.yml's issue does; once it is closed, the
# next failure opens a new one. A body that holds a database's `relation … does not exist` refusal
# gets a line saying why: each database is filed by its site's own build (#6017), so its schema is
# behind its branch, whose deploy (staging) or promotion (production) moved the branch without
# migrating it (#5664). Needs REPO and GH_TOKEN.
set -eu

[ "$#" -eq 2 ] || {
  echo "usage: sh training/gather-alert.sh <title> <body file>" >&2
  exit 2
}
: "${REPO:?REPO is not set}"
title=$1
body=$(mktemp)
trap 'rm -f "$body"' EXIT
cat "$2" > "$body"
if grep -q 'relation .* does not exist' "$body"; then
  printf '\n%s\n' "A database refused the games because a table they need is not there: its schema is behind its own site's branch (\`_staging\` or \`_production\`), whose build files them (#6017). Run its deploy (\`deploy-staging.yml\`) or promotion (\`promote-production.yml\`) again, then dispatch \`gather-production.yml\`; the database claims each batch once, so nothing is filed twice." >> "$body"
fi
# shellcheck disable=SC2016 # the backticks are Markdown, not a command.
printf '\n---\n_Posted by `training/gather-alert.sh` (#5664)._\n' >> "$body"

open=$(TITLE=$title gh issue list --repo "$REPO" --state open --label human --search "in:title \"$title\"" \
  --json number,title --jq 'map(select(.title == env.TITLE)) | .[0].number // empty')
if [ -n "$open" ]; then
  gh issue comment "$open" --repo "$REPO" --body-file "$body" > /dev/null
  echo "commented on #$open"
else
  url=$(gh issue create --repo "$REPO" --title "$title" --label human --body-file "$body")
  echo "opened $url"
fi
