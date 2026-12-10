#!/usr/bin/env bash
# Did a commit of staging ever test the last fix? One test, sourced by its two callers (#6011):
#
#   scripts/promote-staging.sh   the freeze: a red super run on a commit pushed before the newest
#                                closed "daily super run failed" issue closed never tested that
#                                issue's fix, so staging moves on to a commit that has it (#4284);
#   super.yml's `report`         the same red run opens no second issue for failures the fix already
#                                answers (#4265, #4284 and seven of #5085's eight jobs each cost a
#                                planning run that found nothing left to fix).
#
# pushed_since <sha> <time>: prints <sha> when main's push CI run on it passed and was created at or
# after <time> (ISO 8601), and nothing when there is none. Staging takes only commits of main whose
# push CI passed, and that run is created when the commit is pushed, so nothing printed means the
# commit was pushed before <time>. A lookup that fails is the caller's to read (its exit status).
#
# Env: MAIN_BRANCH (default main). `gh` reads the repository from the checkout or GH_REPO.
pushed_since() {
  gh run list --workflow ci.yml --branch "${MAIN_BRANCH:-main}" --event push --status success --limit 1 \
    --commit "$1" --created ">=$2" --json headSha --jq '.[0].headSha // ""'
}
