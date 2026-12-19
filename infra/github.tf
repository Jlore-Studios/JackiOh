# GitHub: `main`'s branch protection with its five required checks, `main`'s merge queue, the
# `production` and `staging` rulesets, the runner gate's environment and variable, and the
# repository's Actions policy and workflow-token settings.
# Not the labels: bot/go/internal/config `Labels` owns them, and the sweep restores them. Not the
# Actions secrets: state would hold them.
#
# The token is GITHUB_TOKEN, with admin on the repository (README.md, Tokens).
provider "github" {
  owner = "Jlore-Studios"
}

data "github_repository" "jackioh" {
  name = "JackiOh"
}

# The five names ci.yml's summary jobs report and the bots wait on (`required_checks` in
# .harness/config.json and .squishy/config.json); a rename changes all three. The rest is what the
# night bot's `setup --repo-settings` writes (bot/go/internal/gh `SetProtection`), so neither undoes
# the other.
resource "github_branch_protection" "main" {
  repository_id = data.github_repository.jackioh.node_id
  pattern       = "main"

  enforce_admins      = false
  allows_deletions    = false
  allows_force_pushes = false

  required_status_checks {
    strict   = false
    contexts = ["rust", "web", "e2e smoke", "db", "bot selftest"]
  }
}

import {
  to = github_branch_protection.main
  id = "JackiOh:main"
}

# `main`'s merge queue. `strict` above stays off: each pull request's CI ran against `main` as it
# was, so two pull requests each green alone landed red together (four of the five red runs on main
# of 2026-10-29), and `strict` on instead would send every open pull request back to update and
# re-run whenever one merged, several times an hour. The queue lands pull requests in the order they
# became ready to merge. It builds `main` with every one ahead and the next on top, three at a time
# (`max_entries_to_build`). It built five until #3292's follow-up: each build asks for about 40 of
# the 12 hosted runners CI keeps, and when the first failed, the four behind it, which hold its
# change, failed with it and were built again (51 of 125 builds on 2026-11-05 and 06 were thrown
# away). Three at a time land about 12 an hour at a 15-minute build, where the bots merge 3 an hour
# on average and 11 in their busiest hours. It runs ci.yml's `merge_group` there, waits for the same
# five checks the protection above requires, and takes out any whose own build fails, rebuilding
# those behind it without it. `ALLGREEN`: every commit it lands passed CI as it lands, which promote-production.yml
# relies on when it picks a commit of `main`. With squash merges and a least group of one
# (`min_entries_to_merge`), each commit on `main` is one a build passed by itself, which is what lets
# `main`'s push run trust that build's scope (#3564); and while the least is one, the five-minute
# wait for a larger group (`min_entries_to_merge_wait_minutes`) never applies. The check timeout is
# 90 minutes (#6042): it was 240, set past CI's worst wait for runners (90 minutes on 2026-10-29,
# nearly all of it queued), and a build whose run hung, as runs did on 2026-12-07, then held its
# entry and every entry behind it for four hours. No green build took 40 minutes in the fourteen days
# to 2026-12-08 (the longest 39.8), and a queue build never waits at the runner gate; at the default
# 60 the queue would still take a green pull request out on a slow day. The harness's look at a build
# that ended reads this number too (`events.EvacEndedWithin`, held to it by
# bot/go/tests/queue_ruleset_test.go). Three builds at once stays (#6042 step 3): restarts behind an
# entry that left are still most of the cost, and more builds at once would multiply them. On
# 2026-12-08, 40 of the 93 builds thrown away were restarts; after the shared build (#6040), from
# 2026-12-14 to 12-18, 38 of 60 were, against 22 with a failed job of their own, of 482 builds (the
# longest green one 43 minutes, the median 18). Squash, as every bot and lane
# merges. The repository had no such ruleset, so the first apply creates it: no import block.
resource "github_repository_ruleset" "main_merge_queue" {
  name        = "main-merge-queue"
  repository  = "JackiOh"
  target      = "branch"
  enforcement = "active"

  conditions {
    ref_name {
      include = ["refs/heads/main"]
      exclude = []
    }
  }

  rules {
    merge_queue {
      merge_method                      = "SQUASH"
      grouping_strategy                 = "ALLGREEN"
      max_entries_to_build              = 3
      min_entries_to_merge              = 1
      max_entries_to_merge              = 5
      min_entries_to_merge_wait_minutes = 5
      check_response_timeout_minutes    = 90
    }
  }
}

# docs/deploy-cloudflare.md §2.2: Restrict deletions and Block force pushes on `_production`,
# and nothing that would hold back the promotion's pull requests, which no check runs on, or the
# push that creates the branch. The repository had no ruleset at the first import (2026-10-25), so
# this one is created rather than imported: it only adds protection. The branch was `production`
# until #3652 gave the long-lived branches their leading `_` (so GitHub lists them first); the two
# rulesets kept their names. Apply that change before renaming the branches, so each renamed branch
# is protected from its first moment and no deletion rule left on an old name can stand in the way
# of its rename (#3652's pull request has the order).
resource "github_repository_ruleset" "production" {
  name        = "production"
  repository  = "JackiOh"
  target      = "branch"
  enforcement = "active"

  conditions {
    ref_name {
      include = ["refs/heads/_production"]
      exclude = []
    }
  }

  rules {
    deletion         = true
    non_fast_forward = true
  }
}

# docs/deploy-cloudflare.md §2.2 (#3275): `_staging`, which promote-staging.yml fast-forwards to a
# green commit of main every six hours (with BOT_GITHUB_TOKEN) and deploy-staging.yml deploys on each
# push. Restrict deletions and Block force pushes, as on `_production`, so it only ever moves forward
# along main, and nothing that would hold back that push. Made with the API on 2026-11-06, with the
# branch itself (at 334d721581, the commit staging served), so the import adopts it.
resource "github_repository_ruleset" "staging" {
  name        = "staging"
  repository  = "JackiOh"
  target      = "branch"
  enforcement = "active"

  conditions {
    ref_name {
      include = ["refs/heads/_staging"]
      exclude = []
    }
  }

  rules {
    deletion         = true
    non_fast_forward = true
  }
}

import {
  to = github_repository_ruleset.staging
  id = "JackiOh:26673542"
}

# The repository's Actions policy and its workflow token's defaults, set by hand on 2026-11-04 and
# held here since.
#
# `allowed_actions` stays `all`. Every workflow here uses actions from outside the repository. From
# 18:47Z to 19:49Z on 2026-11-04 it was `local_only`, set while the organization's page was being
# changed, and every workflow failed at startup.
#
# `can_approve_pull_request_reviews` stays on. promote-production.yml's daily path opens its pull
# request into `_production` with the workflow's own token and merges it with PROMOTE_TOKEN, which
# GitHub allows only with this on. It was off until 2026-11-04, and every daily promotion before
# #3054 failed on it (#3029).
#
# The token's default stays `read`: each workflow asks for what it writes in its own
# `permissions:`. The organization's setting of the same name must be on as well; the organization
# is not this file's to hold.
resource "github_actions_repository_permissions" "jackioh" {
  repository      = "JackiOh"
  enabled         = true
  allowed_actions = "all"
}

import {
  to = github_actions_repository_permissions.jackioh
  id = "JackiOh"
}

resource "github_workflow_repository_permissions" "jackioh" {
  repository                       = "JackiOh"
  default_workflow_permissions     = "read"
  can_approve_pull_request_reviews = true
}

import {
  to = github_workflow_repository_permissions.jackioh
  id = "JackiOh"
}

# The runner gate (bot/go/internal/cigate, bot/README.md "The runner gate"): GitHub runs a fixed
# number of hosted jobs at once for the organization (the Team plan's 60, #3740; the Free plan's 20
# before), shared with the bots' runs, and takes queued jobs in the order they came with no priority
# of any kind, so a pull request's CI, `main`'s and the super run wait in this environment, holding
# no runner, until the night bot's account, its one required reviewer, approves them, which the
# status loop does once the hosted runners have room: the gate fills the 60 to 57 (95%), counting every
# workflow's jobs on them and a share of what CI's runs going have yet to ask for (the owner's call of
# 2026-12-11), the merge queue's builds and the deploys first (they never wait), then
# staging's and production's checks, then `main`'s CI, then pull requests'. ci.yml's `gate` job and
# super.yml's first jobs name it through the variable below; with the variable gone, nothing waits.
#
# The bot approves runs it started itself, so self-review stays allowed. An admin may bypass the
# rule, approving a waiting run by hand, and deleting `ci_gate_environment` turns the gate off for
# every run that starts after: the way out if the status loop and the sweep both stop. The
# repository had neither, so the first apply creates them: no import blocks. Apply only once the
# status loop runs a `main` with cigate (its log says "runner gate:" when runs wait).
resource "github_repository_environment" "ci_runners" {
  repository          = "JackiOh"
  environment         = "ci-runners"
  can_admins_bypass   = true
  prevent_self_review = false

  reviewers {
    # jgoetzmann-bot, the night bot's account (`gh api users/jgoetzmann-bot --jq .id`).
    users = [324324626]
  }
}

resource "github_actions_variable" "ci_gate_environment" {
  repository    = "JackiOh"
  variable_name = "CI_GATE_ENVIRONMENT"
  value         = github_repository_environment.ci_runners.environment
}

# The two owners (#6036, README "The two owners"): what this repository owns, so a fork, a mirror or a
# moved copy can turn all of it off. PIPELINE_OWNER guards what deploys or promotes (the deploys, the
# promotions, the daily run on staging, the hosts' alerts); RELEASE_LINE_OWNER guards what writes the
# release line: `main`, its issues and the bots (the patch ship, the releases, the spec fold, the win
# rates, the gathers, the sweep, the bots' and the hygiene workflows). Every job of those workflows
# opens with an `if:` on its variable (bot/go/tests/pipeline_owner_test.go holds them to it, and has the
# two lists). A guard runs its job unless its variable reads `false`, so these two only make explicit
# what an unset variable does; every other copy sets each to `false` by hand. Moving one is setting it to
# `false` here and to `true` there, in that order.
resource "github_actions_variable" "pipeline_owner" {
  repository    = "JackiOh"
  variable_name = "PIPELINE_OWNER"
  value         = "true"
}

resource "github_actions_variable" "release_line_owner" {
  repository    = "JackiOh"
  variable_name = "RELEASE_LINE_OWNER"
  value         = "true"
}

# Who an issue a workflow opens for a person is assigned to as it opens (#6078): the logins, commas
# between them, so none is written into a workflow (bot/go/tests/human_alert_test.go holds the
# workflows to it). Unset, such an issue opens assigned to nobody and its run warns. The same people
# as .harness/config.json's decision_assignees, whom the bots ask.
resource "github_actions_variable" "human_alert_assignees" {
  repository    = "JackiOh"
  variable_name = "HUMAN_ALERT_ASSIGNEES"
  value         = "jgoetzmann,MaxGoetzmann"
}
