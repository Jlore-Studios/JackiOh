# infra: the hosts' dashboard settings as Terraform

This module is the contract for the settings around the hosts, the ones only a dashboard used to
hold (#1708). Each host's build and routing was already in code, and stays there. A setting this
module owns is changed here, by a pull request, and never in the dashboard: a dashboard edit is drift,
and the next `terraform plan` shows it. Terraform 1.6 or later; OpenTofu reads the same files.

## What it owns, and what it leaves

| Host | Owned here | File | Left to |
| --- | --- | --- | --- |
| Cloudflare | The jackioh.com zone's DNS records (its CAA records among them) and its Always Use HTTPS (#3485) and minimum TLS version (1.2) settings; its WAF's managed rules, its API flood guard (one rate-limiting rule) and DNSSEC (#2629); the Workers' custom domains (`jackioh.com` for `jackioh`, `staging.jackioh.com` for `jackioh-staging`, the dev dashboard's `admin.jackioh.com` for `jackioh-admin` and `admin-staging.jackioh.com` for `jackioh-admin-staging`, and `www.jackioh.com` once it serves); the Access applications and policies that keep staging to the team (all but its statistics files at `/stats/dev/`, which its server fetches with no sign-in, R8150006) and the dev dashboard to the devs (R3074000) | `cloudflare.tf` | `wrangler.jsonc` (both Workers, their assets, containers, settings and workers.dev routes) and `apps/admin/wrangler.jsonc` (the dashboard's two Workers), deployed by `promote-production.yml` and `deploy-staging.yml`; the server's secrets (`wrangler secret put`, `apps/edge/README.md`); the Access service token, whose secret would sit in the state; Bot Fight Mode, off: on the Free plan no rule can exempt the deploy jobs' and `cutover.yml`'s checks from GitHub's runners, so it waits on an owner's call (#2629) |
| Supabase (production's `fuzpvmjdejvbjcarypyi`, staging's `exmjdaswedxhnzmpzqrq`) | Each project's Authentication Site URL, Redirect URLs, leaked-password protection, manual identity linking (R3025000), minimum password length, secure email change and refresh-token rotation, and the rest of Auth's security settings: sign-up and email confirmation, the providers on (Google's client id, never its secret), authenticator-app codes, CAPTCHA, Auth's rate limits, token and session lifetimes and SMTP but its password (#2629) | `supabase.tf` | the migrations, which `jackioh-server release` applies; the keys, which are secrets |
| GitHub (`Jlore-Studios/JackiOh`) | `main`'s branch protection with its five required checks, `main`'s merge queue (the `main-merge-queue` ruleset), the `production` and `staging` rulesets, the runner gate (the `ci-runners` environment and the `CI_GATE_ENVIRONMENT` variable), the two owners (the `PIPELINE_OWNER` and `RELEASE_LINE_OWNER` variables), and the repository's Actions settings (every action allowed; the workflow token reads by default and may approve pull requests, which the daily promotion needs) | `github.tf` | `bot/go/internal/config` `Labels` (the labels, which the sweep restores); the organization's own Actions settings; the Actions event policy that allows `pull_request_target` (pull_request_target, below) |

Not here at all: secret values (Actions secrets, the Workers' secrets, the Access service token),
because the state would hold them. The server's `PUBLIC_ORIGINS` is in `wrangler.jsonc`'s `vars`.
Nor the team's addresses for staging's Access policy, nor the devs' for the dev dashboard's: they are
personal data in a public repository, so `var.staging_team_emails` and `var.admin_emails` are set in
`infra/terraform.tfvars`, which git ignores (Running it).

`email-templates/` holds the four mail templates both Supabase projects send (R3024000). Terraform
does not apply them: `cutover.yml`'s `email-links` step writes a project's, and refuses while its site
runs a commit without them.

`docs/deploy-cloudflare.md` §4 points here for the settings above.

`versions.tf` pins Terraform and the three providers, exactly, and `.terraform.lock.hcl` holds their
checksums for Linux, macOS (Apple silicon and Intel) and Windows; both are committed. Bumping a
provider is a pull request that changes its `version` and the lock file together (`terraform
providers lock`, below).

## Tokens

Each provider reads its token from the environment, and no file here and no output holds one:

| Variable | What it is | Scope |
| --- | --- | --- |
| `CLOUDFLARE_API_TOKEN` | A Cloudflare API token of its own (My Profile -> API Tokens -> Create Custom Token), not the deploy job's | Account: Workers Scripts, Edit; Access: Apps and Policies, Edit. Zone `jackioh.com`: Zone, Read; DNS, Edit; Workers Routes, Edit; Zone Settings, Edit; Zone WAF, Edit (the managed rules and the rate limit) |
| `SUPABASE_ACCESS_TOKEN` | A Supabase personal access token (Account -> Access Tokens) of a member of the project | the whole account: Supabase's tokens have no narrower scope |
| `GITHUB_TOKEN` | A GitHub token of a repository admin | classic: `repo`; fine-grained, on this repository only: Administration, read and write |
| `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY` | The S3 pair of an R2 API token (R2 -> Manage API tokens), for the state | Object Read & Write, on the state bucket only |

A plan with read-only tokens works; an apply needs the write scopes.

## State

The state holds whatever the providers read, so it lives in a remote backend and never in git
(`.gitignore` ignores `.terraform/`, `*.tfstate`, `*.tfstate.*` and `*.tfvars`). `versions.tf` keeps
it in the Cloudflare R2 bucket `jackioh-terraform-state` through the `s3` backend, since the account
already exists. That is a recommendation: whoever sets the module up may pick another backend by
changing that block, before the first `init`. There is no state lock, so one person applies at a
time.

## Running it

From the repository root, with the variables above exported and `infra/terraform.tfvars` holding
the team's addresses for staging (`staging_team_emails = ["you@example.com", ...]`) and the dev accounts'
addresses for the dev dashboard (`admin_emails = [...]`; never commit it):

```
terraform -chdir=infra init       # the backend and the pinned providers
terraform -chdir=infra plan       # what would change; "No changes." when the hosts match the files
terraform -chdir=infra apply      # makes the hosts match the files, after showing the same plan
```

A change to a setting is one pull request: edit the file, run `plan`, put its output on the pull
request (no token is in it), and `apply` once it merges. A `plan` that wants to destroy or replace a
custom domain, a DNS record, the branch protection or the ruleset would take jackioh.com down or
leave a branch unprotected (CLAUDE.md rule 13): stop and find out why instead of applying it.

CI runs `terraform fmt -check -recursive`, `terraform init -backend=false` and `terraform validate`
on a pull request that touches `infra/` (`ci.yml`'s `rust (checks, fuzz 200)`, on
`scripts/ci-scope.sh`'s `infra` line), and fails when `init` had to write a lock file other than the
committed one. `plan` and `apply` need the tokens, so they stay manual.

## The first import

Every resource here that already existed on the hosts comes in through an `import` block beside it,
so the first `apply` changes nothing on them. The `production` ruleset did not exist (the repository
had no rulesets on 2026-10-25), so the first `apply` creates it, which only adds protection. Once in
the state, an `import` block does nothing, so they stay as the record of where each resource came
from.

1. **The state bucket.** Create the bucket (Cloudflare -> R2 -> Create bucket,
   `jackioh-terraform-state`) and the R2 API token for it.
2. **The ids only the accounts show** (filled in on 2026-10-25; redo this for a resource added
   later):
   - The custom domain's id in `cloudflare.tf`: the `id` of `jackioh.com` in
     `curl -sS -H "Authorization: Bearer $CLOUDFLARE_API_TOKEN" https://api.cloudflare.com/client/v4/accounts/3c0495fcdd2622a08e1a91b8de248b46/workers/domains`.
     If that list also has `www.jackioh.com`, give it a `cloudflare_workers_custom_domain` and an
     `import` block like the apex's (it had none on 2026-10-25).
   - The DNS records: the zone's id is on its Overview page, and
     `curl -sS -H "Authorization: Bearer $CLOUDFLARE_API_TOKEN" https://api.cloudflare.com/client/v4/zones/<zone id>/dns_records`
     lists its records. A custom domain's own record (read-only, made by the custom domain) stays
     out; every other record gets a `cloudflare_dns_record` in `cloudflare.tf`, its
     `name` the full hostname and its `type`, `content`, `ttl`, `proxied` (and `priority` for MX)
     as listed, with an `import` block whose `id` is `<zone id>/<record id>`. On 2026-10-25 the
     custom domain's record was the only one.
   - A ruleset that already exists is imported as `<repository>:<ruleset id>`
     (`gh api repos/Jlore-Studios/JackiOh/rulesets` lists them); `production`'s did not exist.
3. **The lock file.** `terraform -chdir=infra providers lock -platform=linux_amd64
   -platform=darwin_arm64 -platform=darwin_amd64 -platform=windows_amd64` writes
   `.terraform.lock.hcl`; commit it.
4. **Plan.** `init`, then `plan`. It reads `Plan: 4 to import, 1 to add, 2 to change, 0 to
   destroy`. The one add is the `production` ruleset, and the two changes are the two
   `supabase_settings`: an import reads every Supabase setting into the state, and the first apply
   drops all but the Site URL, the Redirect URLs, leaked-password protection and manual identity linking (R3025000) from it, and turns
   that protection on in both. Production's sends the URLs its project was set up with; staging's moves its project's Site URL from `https://jackioh.com` to
   `https://staging.jackioh.com` and takes `https://jackioh.com/login` off its list, so apply it only
   once production runs on its own project, as it has since 2026-11-03. Any other change
   means a file differs from the host. Make the file say what the host says, and when the host is the one that is wrong,
   say so on the pull request and let a person decide: a Redirect URL the list lacks (local
   development's `http://localhost:5173/login`, say), or `strict` on `main`'s protection, which
   `training/README.md` expects on ("require branches to be up to date") and the night bot's
   `setup --repo-settings` writes off.
5. **Apply**, then `plan` again: `No changes.` Put that output on the pull request, with anything
   you would rather not publish (none of it is a secret) redacted.
6. **The drift test.** Remove one Redirect URL in Supabase's dashboard (Authentication -> URL
   Configuration). `plan` shows `uri_allow_list` changing back, and `apply` puts it back.

## The dev dashboard

The dashboard's two Access applications, their one policy (`admin_emails`) and the two custom
domains (R3074000, `apps/admin/README.md`) did not exist, so they have no `import` blocks: the first
`apply` after they merged creates them (`Plan: 5 to add`). A custom domain names a Worker, which must
exist first: `deploy-staging.yml` makes `jackioh-admin-staging` on the first deploy of `main` after
the merge, and `promote-production.yml` makes `jackioh-admin` on the next promotion. Until both have
run, apply staging's alone with `-target=cloudflare_workers_custom_domain.admin_staging_jackioh_com`
(Terraform takes its Access application and policy with it). Each domain waits on its Access
application (`depends_on`), so the hostname never serves a request Access has not seen.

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
(`DropWip`) and step-up (`stepup.Clear`), the after-merge spot-check's count (`SpotCheckMerge`),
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
jobs name the environment through it, so with the variable unset nothing waits. Neither existed, so the first `apply` creates
both (`Plan: 2 to add`). Apply it only once the status loop runs a `main` that has
bot/go/internal/cigate: until then nothing would approve the runs, and the sweep, which ticks the
gate too, comes only every few minutes. After the `apply`, a pull request's next run shows
"Waiting" on `what the change touches` and starts within 30 seconds while runners are free; the
loop's log says `runner gate: started …`. To undo it, delete the variable (its resource here, or
Settings -> Secrets and variables -> Actions) and apply: runs that start after it never wait, and an
admin may approve one still waiting by hand.

## The two owners

Two repository variables say what this repository owns (#6036), so a fork, a mirror or a moved copy can
turn all of it off, and no two places deploy or write the release line at once. Two and not one, because the two
can be owned apart: a checkout may ship patches yet deploy nowhere, or the reverse.

- `PIPELINE_OWNER` guards what deploys or promotes: the deploys, the promotions, the daily run on
  staging and the hosts' alerts.
- `RELEASE_LINE_OWNER` guards what writes the release line, which is `main`, its issues and the bots:
  the patch ship, the releases, the spec fold, the win rates, the gathers, the sweep, the bots' and the
  hygiene workflows, and the alerts about the repository itself.

Both are `true` here, and at most one repository may have each other than `false`, so every other copy sets
each to `false`: two that deploy would both deploy to the
same site, and two that write the release line would both write it. A guard runs its job unless its
variable reads `false`, so an unset variable leaves a workflow running as it did before the guards: the
guards reached `main` before the variables existed, and a guard that skipped on an unset variable would
have stopped every deploy, promotion, bot run and alert here without a word (rule 13). A fork or a mirror
sets both to `false` and runs CI alone.

Every job of a guarded workflow opens with its guard, an `if:` that is the job's first key, in one of
two forms:

- **strict**, `vars.PIPELINE_OWNER != 'false'`, alone or followed by `&& (…)` around the job's own
  condition: where the variable reads `false` the job runs not at all, not even by hand. Every job that
  can write (a write permission or a secret) is strict.
- **loose**, `github.event_name == 'workflow_dispatch' || vars.RELEASE_LINE_OWNER != 'false'`, alone or as
  `(…) && (…)`, the form `gather.yml` already had for its own switch: a job that only reads, which a
  person may start by hand in any copy and which starts by itself only where its variable is not `false`. A job that tests a pull
  request (`mutants.yml`, `super.yml`) also opens with `github.event_name == 'pull_request' ||`, as CI
  itself is not guarded: a copy should be able to test.

So in a repository whose variable reads `false` each guarded run ends as skipped, uses no runner and
opens no issue. `bot/go/tests/pipeline_owner_test.go` (bot selftest) holds the table below and fails on a
workflow that is in neither it nor the exempt list, on a job whose guard is missing, not first, on the
other variable or loose though the job can write. Exempt are `ci.yml`, `pr-title.yml` and `voice.yml`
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
| `mutants.yml` | `RELEASE_LINE_OWNER` | the weekly survivors' issue; its test jobs are loose, a pull request's too |
| `ci-duration.yml` | `RELEASE_LINE_OWNER` | CI's budget alert |
| `lock-conversations.yml` | `RELEASE_LINE_OWNER` | locks threads |
| `dependency-audit.yml` | `RELEASE_LINE_OWNER` | the weekly vulnerable-dependency issue; its scans are loose |
| `dequeued.yml` | `RELEASE_LINE_OWNER` | labels pull requests the merge queue dropped |

**Set `false` in every copy.** `github.tf` sets both to `true` here (`Plan: 2 to add` on the first
`apply`, or 1 where `PIPELINE_OWNER` is already there; Settings -> Secrets and variables -> Actions ->
Variables does the same by hand). A copy that has neither runs every guarded workflow, as every copy did
before #6036, and fails where it lacks the secrets: set both to `false` there by hand. To move one, set
it to `false` in the old repository before setting it to `true` (or deleting it) in the new one.

**A variable turned off by mistake is seen within a day.** `owner-check.yml` runs `.github/ci/owner_check.py` daily:
it reads each guarded workflow's newest scheduled run, and when one was skipped that ran here before, it
opens one issue for a person (`human`, `priority:high`), naming the workflow, its variable and what the
variable reads. It carries no guard, since it must run when a variable reads `false`, and it only reads; a
copy that set the variables to `false` before its first scheduled run never ran a guarded workflow, so it
files nothing there. A person who
closes its issue (the pipeline moved) is not told again until that workflow runs here once more.

## The merge queue

`main-merge-queue` is a ruleset of its own, beside the branch protection, so the five checks stay
where the bots read them (`bot/go/internal/gh` `RequiredChecks`). It did not exist, so its first
`apply` creates it (`Plan: 1 to add`), and from then on nothing merges into `main` except through the
queue: a merge button, `gh pr merge --auto` and the bots' auto-merge all put the pull request in the
queue once its own checks pass, and the queue lands it after ci.yml's `merge_group` run passes on
`main` with it on top. Take the `merge_group` trigger in ci.yml to `main` before applying it: a
queue whose checks never report takes every pull request out at the timeout.

It builds three pull requests at a time (`max_entries_to_build`, five until #3292's follow-up: five
builds of about 40 jobs each overran the 12 hosted runners CI keeps, and a failure at the front threw
away the four behind it). It stays three after the shared Rust build (#6040, #6042 step 3): from
2026-12-14 to 12-18, 38 of the 60 builds the queue threw away were restarts behind an entry that left,
which more builds at once would multiply. An `apply` from before that change shows it as `1 to change`, the
`main_merge_queue` ruleset updated in place.

When a pull request leaves the queue, the queue builds every one behind it again, and GitHub leaves
their old builds running; each new build cancels its own pull request's older ones (ci.yml's
`queue-supersede`), so a dead build never holds the runners the live ones wait for.

After the first `apply`, watch the first few merges. Each queued pull request shows a
`gh-readonly-queue/main/pr-<n>-<sha>` run of CI; the squash commit on `main` should be the pull
request's title and number, as before (if it is the bot's own commit message instead, set Settings
-> General -> Pull Requests -> Allow squash merging -> Default commit message to "Pull request
title"). To undo it, delete the `main_merge_queue` resource and apply, or set its `enforcement` to
`disabled`: pull requests then merge as before, straight onto `main`.
