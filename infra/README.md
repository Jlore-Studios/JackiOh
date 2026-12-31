# infra: the hosts' settings, as records a session applies

This folder records the settings around the hosts that only a dashboard holds (#1708): GitHub's
repository settings, Cloudflare's zone and Access, and Supabase Auth. Each host's build and routing
is in code already and stays there. Terraform held these until #8591. Nobody ran `terraform apply`,
so merged settings sat unapplied for weeks (TLS 1.2, the WAF, DNSSEC and CAA until 2026-12-21). Now
each is a plain JSON record of what its host should hold, and a session applies a change through the
host's API, then reads it back.

## What each record holds

| Host | Record | Holds | Left to |
| --- | --- | --- | --- |
| GitHub (`Jlore-Studios/JackiOh`) | `github.json` | `main`'s branch protection with its five required checks, `main`'s merge queue (the `main-merge-queue` ruleset), the `production` and `staging` rulesets, the runner gate (the `ci-runners` environment and the `CI_GATE_ENVIRONMENT` variable), the two owners (the `PIPELINE_OWNER` and `RELEASE_LINE_OWNER` variables), `HUMAN_ALERT_ASSIGNEES`, and the repository's Actions settings (every action allowed; the workflow token reads by default and may approve pull requests, which a promotion needs) | `bot/go/internal/config` `Labels` (the labels, which the sweep restores); the Actions secrets; the organization's own settings; the Actions event policy that allows `pull_request_target` (pull_request_target, below) |
| Cloudflare (the jackioh.com zone) | `cloudflare.json` | Always Use HTTPS (#3485) and minimum TLS 1.2, DNSSEC, the WAF's managed rules, its own rules against bots and the `/api/` flood guard (#2629), the redirect of `www.jackioh.com` to `jackioh.com` (#9233), every DNS record but the custom domains' own (the CAA records among them), Email Routing, which forwards support@jackioh.com, the two Workers' custom domains (`jackioh.com` and `staging.jackioh.com`), and the Access applications and policies that keep staging to the team (all but its statistics files at `/stats/dev/`, which its server fetches with no sign-in, R8150006) | `wrangler.jsonc` (the Workers, their assets, containers, settings and workers.dev routes), deployed by `promote-production.yml` and `deploy-staging.yml`; the Workers' secrets (`apps/edge/README.md`); the Access service token's secret; Bot Fight Mode, off until an owner's call (#2629) |
| Supabase (production's `fuzpvmjdejvbjcarypyi`, staging's `exmjdaswedxhnzmpzqrq`) | `supabase.json` | Each project's Authentication Site URL, Redirect URLs, leaked-password protection, manual identity linking (R3025000), minimum password length, secure email change and refresh-token rotation, and the rest of Auth's security settings: sign-up and email confirmation, the providers on (Google's client id, never its secret), authenticator-app codes, CAPTCHA, Auth's rate limits, token and session lifetimes, and SMTP but its password (#2629) | the migrations, which `jackioh-server release` applies; the keys, which are secrets |
| AWS Amplify (each site's backend) | `amplify/amplify.jsonc` | Sign-in's settings for #8149's move: the page it trusts, password rules, Google, Roblox, emailed codes and Amazon SES's SMTP. It names the secrets, which live in Amplify as `BACKEND` variables |

Each entry carries the host's own id where the host gives one, and a `why` where the setting has a
reason. Not here at all: secret values, the addresses Access lets into staging and the dev
dashboard, and the inbox support@jackioh.com forwards to, which are personal data in a public repository and are set in Cloudflare's dashboard.

`email-templates/` holds the four mail templates both Supabase projects send (R3024000).
`cutover.yml`'s `email-links` step writes a project's, and refuses while its site runs a commit
without them.

`docs/deploy-cloudflare.md` §4 points here for the settings above.

## Changing a setting

A change is one pull request that edits the record, and the session that opens it applies the
change through the host's API and reads it back. The session reaches each host through the owner's
accounts connected to it, so no token sits in a file, a variable or an output. Each host has its own
route:

| Record | Apply with | Read back with |
| --- | --- | --- |
| `github.json` | `gh api` on `repos/{owner}/{repo}/branches/main/protection`, `…/rulesets/{id}`, `…/actions/permissions`, `…/actions/permissions/workflow`, `…/environments/{name}` and `…/actions/variables/{name}` | the same routes with `GET` |
| `cloudflare.json` | Cloudflare's API: `zones/{zone}/settings/{setting}`, `zones/{zone}/dnssec`, `zones/{zone}/rulesets/phases/{phase}/entrypoint`, `zones/{zone}/dns_records`, `zones/{zone}/email/routing` and `email/routing/rules`, `accounts/{account}/workers/domains` and `accounts/{account}/access/apps` and `access/policies` | the same routes with `GET` |
| `supabase.json` | the Management API's `PATCH /v1/projects/{ref}/config/auth`, sending only the keys that change | `GET /v1/projects/{ref}/config/auth` |

A session's proxy may refuse some writes (GitHub's Actions variables, rulesets and settings, on
2026-12-21). Then the pull request says so, and a person makes the change in Settings, as the record
says. Removing a custom domain, a DNS record, the branch protection or a ruleset would take a site down
or leave a branch unprotected (CLAUDE.md rule 13): ask a person first.

A record says what its host should hold, not what it holds. When a session reads a host and finds it
differs, it says so on the pull request or issue it is working, and either applies the record or, if
the host is the one that is right, corrects the record.

## pull_request_target

From 2026-12-02 GitHub blocks `pull_request_target` in public repositories unless an Actions event
policy allows it, and a blocked event shows as a run that ended as a startup failure, with the
policy's annotation. No workflow uses it, so no dashboard setting can stop one starting
(`bot/go/tests`, `TestWorkflows_NoWorkflowUsesPullRequestTarget`). The policy was never set, and
every run of the bots' command workflows on a pull request event failed to start from the evening
of 2026-12-02 until they moved off it (#6029).

All five that used it run on `pull_request` now. `pr-title.yml` and `triage.yml` need no secret
(triage's labels on a fork's pull request skip quietly). `lock-conversations.yml` locks this
repository's branches as they open and leaves a fork's pull request to its hourly sweep.
`bot-commands.yml` and `squishy-commands.yml` hear a pull request's `labeled`, `assigned` and
`closed` from this repository's own branches, every bot pull request among them, with their
secrets; each checks out the default branch and reads the event's payload only.

Two kinds of event still reach neither bot: any on a fork's pull request, which the filter skips
(its run has a read-only token and no secrets), and any GitHub does not deliver while a pull
request has a merge conflict. The ten-minute sweep repairs part of what such a missed `closed`
starts (`events.OnPullClosed`): it takes the `pr-open` label off an issue with no open bot pull
request (`plan` housekeeping), takes `bot:merging` off a closed one (`sweep.Merging`) and gives a
waiting draft its turn (`plan.SyncTurns`), and a label or assignment waits for the next sweep.
Nothing repairs the rest for those few: the item's record (`closed_at`, `merged`), its `wip` branch
(`DropWip`) and its strikes and escalation (`stepup.Clear`), the after-merge spot-check's count (`SpotCheckMerge`),
and the comment on, or the closing of, its issue. A merged pull request has no conflict, so every
bot merge is heard.

`bot-broke.yml` still counts the runs of every workflow that ended as a startup failure each hour
and opens one issue, "Workflows GitHub could not start", labelled `human` and `priority:high`,
naming each workflow and event, so a workflow GitHub refuses for any reason is seen within the hour
(the policy's lapse went unseen for five days: 1,392 runs failed on 12-07 and 12-08 before anyone
looked).
## The runner gate

`ci-runners` is the environment a pull request's CI, `main`'s and the super run wait in, holding no
runner, until the night bot's account, its one required reviewer, approves them once the gate's
target has room: it fills GitHub's 60 hosted runners to 57 (95%), counting every workflow's jobs on
them and a share of what CI's runs going have yet to ask for, the merge queue's builds and the deploys
first, which never wait (bot/README.md "The runner gate", bot/go/internal/cigate). The
`CI_GATE_ENVIRONMENT` variable is what turns it on: ci.yml's `gate` job and super.yml's first
jobs name the environment through it, as does the `gate` job of each scan (`cigate.Scans`: CodeQL, the
mutants, the dependency audit, the shadow-ban sweep and Battlegrounds' daily games, which go behind all CI), so with the variable
unset nothing waits. Both are in
`github.json`. While it is on, a pull request's run shows "Waiting" on `what the change touches` and
starts within 30 seconds while runners are free; the loop's log says `runner gate: started …`. To
undo it, delete the variable (Settings -> Secrets and variables -> Actions) and its entry in
`github.json`: runs that start after it never wait, and an admin may approve one still waiting by
hand.

## The two owners

Two repository variables say what this repository owns (#6036), so a fork, a mirror or a moved copy does
none of it, and no two places deploy or write the release line at once. Two and not one, because the two
can be owned apart: a checkout may ship patches yet deploy nowhere, or the reverse.

- `PIPELINE_OWNER` guards what deploys or promotes: the deploys, the promotions, the daily run on
  staging and the hosts' alerts.
- `RELEASE_LINE_OWNER` guards what writes the release line, which is `main`, its issues and the bots:
  the patch ship, the releases, the spec fold, the win rates, the gathers, the sweep, the bots' and the
  hygiene workflows, and the alerts about the repository itself.

Both are `true` here, and at most one repository may have each `true`: two that deploy would both deploy to
the same site, and two that write the release line would both write it. A guard runs its job only where its
variable reads `true`, so a fork or a mirror, which has neither, runs CI alone with nothing to set. Until
#8241 a guard ran unless its variable read `false`: the guards reached `main` before the variables existed,
and one that skipped on an unset variable would have stopped every deploy, promotion, bot run and alert
here without a word (rule 13). So here a deleted variable now stops what it guards, which the daily check
below reports.

Every job of a guarded workflow opens with its guard, an `if:` that is the job's first key, in one of
two forms:

- **strict**, `vars.PIPELINE_OWNER == 'true'`, alone or followed by `&& (…)` around the job's own
  condition: where the variable does not read `true` the job runs not at all, not even by hand. Every job that
  can write (a write permission or a secret) is strict.
- **loose**, `github.event_name == 'workflow_dispatch' || vars.RELEASE_LINE_OWNER == 'true'`, alone or as
  `(…) && (…)`, the form `gather.yml` already had for its own switch: a job that only reads, which a
  person may start by hand in any copy and which starts by itself only where its variable reads `true`. A job that tests a pull
  request (`mutants.yml`, `super.yml`) also opens with `github.event_name == 'pull_request' ||`, as CI
  itself is not guarded: a copy should be able to test.

So in a repository whose variable does not read `true` each guarded run ends as skipped, uses no runner and
opens no issue. None of the five required checks can skip this way, since `ci.yml` names neither variable.
`bot/go/tests/pipeline_owner_test.go` (bot selftest) holds the table below and fails on a
workflow that is in neither it nor the exempt list, on a job whose guard is missing, not first, on the
other variable or loose though the job can write, and on an exempt workflow that names either variable. Exempt are `ci.yml`, `pr-title.yml` and `voice.yml`
(they test, check a title, or commit voice lines to the branch they run on) and `owner-check.yml`.

| Workflow | Variable | What it guards |
| --- | --- | --- |
| `deploy-staging.yml` | `PIPELINE_OWNER` | deploys `_staging` |
| `promote-staging.yml` | `PIPELINE_OWNER` | moves `_staging` |
| `promote-production.yml` | `PIPELINE_OWNER` | moves `_production` and deploys it |
| `super.yml` | `PIPELINE_OWNER` | its scheduled run starts the daily runs on staging; its test jobs are loose |
| `db-size.yml` | `PIPELINE_OWNER` | the databases' alert |
| `cf-spend.yml` | `PIPELINE_OWNER` | Cloudflare's spend alert |
| `cutover.yml` | `PIPELINE_OWNER` | by hand: the hosts' sign-in and email settings |
| `zap-baseline.yml` | `PIPELINE_OWNER` | by hand: ZAP's passive scan of staging |
| `patches-ship.yml` | `RELEASE_LINE_OWNER` | ships the pending fragments to `main` |
| `releases.yml` | `RELEASE_LINE_OWNER` | the GitHub releases |
| `spec-fold.yml` | `RELEASE_LINE_OWNER` | folds the spec on `main` |
| `winrates-refresh.yml` | `RELEASE_LINE_OWNER` | the win-rate table's pull request |
| `gather-production.yml` | `RELEASE_LINE_OWNER` | files the gathered games |
| `gather.yml` | `RELEASE_LINE_OWNER` | gathers and files games; the gathering itself is loose |
| `sweep.yml` | `RELEASE_LINE_OWNER` | records the shadow-ban sweep; its passes are loose |
| `bot-night.yml` | `RELEASE_LINE_OWNER` | the night bot |
| `bot-commands.yml` | `RELEASE_LINE_OWNER` | the night bot's ears and sweep |
| `bot-cache.yml` | `RELEASE_LINE_OWNER` | the night bot's build cache (loose) |
| `bot-status.yml` | `RELEASE_LINE_OWNER` | the bots' status loop |
| `bot-broke.yml` | `RELEASE_LINE_OWNER` | the bots' and the startup failures' alert |
| `squishy-run.yml` | `RELEASE_LINE_OWNER` | Squishy |
| `squishy-commands.yml` | `RELEASE_LINE_OWNER` | Squishy's ears and sweep |
| `claude-wake.yml` | `RELEASE_LINE_OWNER` | the accounts' sessions |
| `comments.yml` | `RELEASE_LINE_OWNER` | each job carries the guard of the workflow it calls: `PIPELINE_OWNER` for `promote-production.yml` |
| `issues.yml` | `RELEASE_LINE_OWNER` | each job carries the guard of the workflow it calls |
| `ci-finished.yml` | `RELEASE_LINE_OWNER` | each job carries the guard of the workflow it calls |
| `triage.yml` | `RELEASE_LINE_OWNER` | labels and assigns |
| `hygiene.yml` | `RELEASE_LINE_OWNER` | the weekly hygiene issues and report |
| `hygiene-delete.yml` | `RELEASE_LINE_OWNER` | deletes ticked branches |
| `code-audit.yml` | `RELEASE_LINE_OWNER` | the code audit's issue |
| `translations.yml` | `RELEASE_LINE_OWNER` | the weekly issue per language with words to translate |
| `mutants.yml` | `RELEASE_LINE_OWNER` | the weekly survivors' issue; its test jobs are loose, a pull request's too |
| `ci-duration.yml` | `RELEASE_LINE_OWNER` | CI's budget alert |
| `lock-conversations.yml` | `RELEASE_LINE_OWNER` | locks threads |
| `dependency-audit.yml` | `RELEASE_LINE_OWNER` | the weekly vulnerable-dependency issue; its scans are loose |
| `codeql.yml` | `RELEASE_LINE_OWNER` | CodeQL's daily scan of `main`, and an issue for the night bot for each new critical or high alert |
| `code-alerts.yml` | `RELEASE_LINE_OWNER` | dismisses the alerts the night bot read twice as false positives, and closes the issues of closed alerts |
| `battlegrounds.yml` | `RELEASE_LINE_OWNER` | the issue of what is broken in Battlegrounds; its games and their report are loose |
| `ai-decline.yml` | `RELEASE_LINE_OWNER` | the issue of an AI that got worse than its last release; its games are loose |
| `dequeued.yml` | `RELEASE_LINE_OWNER` | labels pull requests the merge queue dropped |

**Set only here.** `github.json` has both `true` here (Settings -> Secrets and variables
-> Actions -> Variables sets them). A copy that has neither runs no guarded workflow. To move one, delete
it (or set it to `false`) in the old repository before setting it to `true` in the new one.

**A variable turned off by mistake is seen within a day.** `owner-check.yml` runs `.github/ci/owner_check.py` daily:
it reads each guarded workflow's newest scheduled run, and when one was skipped that ran here before, it
opens one issue for a person (`human`, `priority:high`), naming the workflow, its variable and what the
variable reads. It carries no guard, since it must run when a variable is lost, and it only reads; a
copy that never set the variables never ran a guarded workflow, so it files nothing there. A person who
closes its issue (the pipeline moved) is not told again until that workflow runs here once more.

## The merge queue

`main-merge-queue` is a ruleset of its own, beside the branch protection, so the five checks stay
where the bots read them (`bot/go/internal/gh` `RequiredChecks`). Nothing merges into `main` except
through the queue: a merge button, `gh pr merge --auto` and the bots' auto-merge all put the pull request in the
queue once its own checks pass, and the queue lands it after ci.yml's `merge_group` run passes on
`main` with it on top. ci.yml must keep its `merge_group` trigger: a queue whose checks never report
takes every pull request out at the timeout.

It builds three pull requests at a time (`max_entries_to_build`, five until #3292's follow-up: five
builds of about 40 jobs each overran the 12 hosted runners CI keeps, and a failure at the front threw
away the four behind it). It stays three after the shared Rust build (#6040, #6042 step 3): from
2026-12-14 to 12-18, 38 of the 60 builds the queue threw away were restarts behind an entry that left,
which more builds at once would multiply. Its check timeout is 90 minutes (#6042), which the
harness's look at an ended build reads too (`events.EvacEndedWithin`).

When a pull request leaves the queue, the queue builds every one behind it again, and GitHub leaves
their old builds running; each new build cancels its own pull request's older ones (ci.yml's
`queue-supersede`), so a dead build never holds the runners the live ones wait for.

Each queued pull request shows a `gh-readonly-queue/main/pr-<n>-<sha>` run of CI; the squash commit
on `main` is the pull request's title and number (if it is the bot's own commit message instead, set
Settings -> General -> Pull Requests -> Allow squash merging -> Default commit message to "Pull
request title"). To undo it, set the ruleset's `enforcement` to `disabled`, in GitHub and in
`github.json`: pull requests then merge as before, straight onto `main`.
