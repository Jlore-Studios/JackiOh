# Repository secrets and variables

Every secret and variable this repository's workflows read (Settings -> Secrets and variables ->
Actions on `jlore-studios/jackioh`): what each is and which workflows read it. **Read this before
asking a person to add a secret.** A secret listed here is one the workflows already use, so it has
been set unless its row says otherwise. Ask a person only for a secret this page does not list, or
one whose row says it is missing or expired.

A secret's value cannot be read back, only replaced, and no session or bot can list them. To tell
whether one is set, read the newest run of a workflow that reads it: each workflow with an optional
secret says when it is missing (`::notice::<NAME> is not set …`) and otherwise uses it. `GITHUB_TOKEN`
is GitHub's own and is not listed. The Workers' own secrets (`SUPABASE_SECRET_KEY`, `DATABASE_URL`,
`CODE_PEPPER` and the rest) live in Cloudflare, not here: [deploy-cloudflare.md](deploy-cloudflare.md)
section 3.

`bot/tests/test_repository_secrets.py` (the bot selftest, on every pull request) holds the tables
below to the workflows. A workflow that names a secret or variable missing from them fails it, and so
does a row that no workflow reads and that does not say so. So a change that adds a secret adds its
row in the same pull request.

## GitHub tokens

| Secret | What it is | Read by |
| --- | --- | --- |
| `BOT_GITHUB_TOKEN` | A classic token of `@jgoetzmann-bot` (`public_repo`, `workflow`). A pull request or push made with it starts CI, which one made with `GITHUB_TOKEN` never does. It also moves `_production`, and pushes and opens the shadow-ban sweep's pull request (R1678000), which a pull request opened with a run's own token would leave without CI; without it, the sweep fails at its push and leaves its record as the run's artifact (`record.patch`). [bot/README.md](../bot/README.md), Setting it up | bot-night, bot-commands, bot-status, patches-ship, spec-fold, winrates-refresh, promote-staging, promote-production, releases, sweep |
| `SQUISHY_GITHUB_TOKEN` | A classic token of `@squishy-squooby`, Squishy's account ([bot/README.md](../bot/README.md), Squishy) | squishy-run, squishy-commands, bot-status |

### When `BOT_GITHUB_TOKEN` is refused

Every workflow that reads `BOT_GITHUB_TOKEN` checks it before its first step that uses it
(`.github/actions/bot-token`, whose `check.sh` says which call proves what; #6012), and spec-fold
checks it every day as well. A token that is refused (expired, revoked, its scopes cut, or its
account no longer able to push) opens one issue, titled "`BOT_GITHUB_TOKEN` was refused", labelled
`human` and `priority:high` and assigned to the logins `HUMAN_ALERT_ASSIGNEES` lists, never the bot; each other workflow that
meets it comments there once, and the workflow opens no failure issue of its own. Fourteen days
before a token with an expiry date runs out, spec-fold's daily check opens the same issue. To fix it:

1. Signed in as `@jgoetzmann-bot`, make a new classic token (Settings -> Developer settings ->
   Personal access tokens -> Tokens (classic)) with the `public_repo` and `workflow` scopes and
   nothing else ([bot/README.md](../bot/README.md), Setting it up, says why). Give it an expiry
   date: the daily check warns two weeks ahead.
2. Replace the secret's value (Settings -> Secrets and variables -> Actions -> `BOT_GITHUB_TOKEN` ->
   Update). Revoke the old token if it still works.
3. Run spec-fold by hand (Actions -> spec fold -> Run workflow, or `gh workflow run spec-fold.yml`):
   its check passes once the new token is in.
4. Run again what stopped while the token was refused, newest failure first: each one's failed run
   is named on the issue. These read the token:
   - `promote-staging.yml` (staging, and production after it, waits on it)
   - `patches-ship.yml`
   - `promote-production.yml`
   - `spec-fold.yml`
   - `winrates-refresh.yml`
   - `releases.yml`
   - `sweep.yml` (re-run the failed run: its record is the run's artifact)
   - `bot-night.yml`, `bot-commands.yml` and `bot-status.yml`, which the next schedule restarts on its
     own within the hour
5. Close the issue.

## Model subscriptions

The bots' logins, one secret per subscription ([bot/README.md](../bot/README.md), Subscriptions and
Setting up each subscription). A run's plan picks one by name, so the workflows also read them as
`secrets[<name>]`.

| Secret | What it is | Read by |
| --- | --- | --- |
| `CLAUDE_CODE_OAUTH_TOKEN` | `claude-1`'s token, from `claude setup-token` | bot-night, bot-commands, bot-status, claude-wake, squishy-run, squishy-commands, hygiene |
| `CLAUDE_CODE_OAUTH_TOKEN_2` to `CLAUDE_CODE_OAUTH_TOKEN_8` | `claude-2` to `claude-8`'s tokens, the same way | bot-night, bot-commands, bot-status, claude-wake, squishy-run, squishy-commands |
| `CLAUDE_CODE_OAUTH_TOKEN_SQUISHY` | Squishy's own Claude subscription | bot-night, bot-commands, bot-status, claude-wake, squishy-run, squishy-commands |
| `CODEX_AUTH_JSON` | The whole of `~/.codex/auth.json` after `codex login` | bot-night, bot-commands, bot-status, claude-wake, squishy-run, squishy-commands |
| `MUSE_AUTH` | `~/.config/muse/auth.json` after `muse login`, or a Meta API key | bot-night, bot-commands, bot-status, claude-wake, squishy-run, squishy-commands |
| `MUSE_1` to `MUSE_4` | `muse-1` to `muse-4`'s logins: each the `~/.config/muse/auth.json` of its own `muse login` on Linux (on macOS the file holds no tokens; bot/README.md, Setting up each subscription) | bot-night, bot-commands, bot-status, claude-wake, squishy-run, squishy-commands |

## Databases

Supabase's two projects, JackiOh-Production and JackiOh-Staging ([deploy-cloudflare.md](deploy-cloudflare.md)
section 8). Every address is a session pooler URI (Supabase -> Connect -> Session pooler), since
GitHub's runners have no IPv6.

| Secret | What it is | Read by |
| --- | --- | --- |
| `STATS_DATABASE_URL` | Production's read-only statistics login, `stats_reader` (R1933001): the card statistics' totals, which `jackioh-server stats-cards --window` reads. Set: winrates-refresh's run 43600686946 (2026-11-14) read production through it | winrates-refresh, db-size (production) |
| `STATS_IMPORT_DATABASE_URL` | Staging's statistics importer, `stats_importer`, which the development lanes file their games through. cutover also takes its pooler host for production's addresses | gather-production (the daily filing; R5363000), db-size (staging), cutover |
| `PRODUCTION_STATS_IMPORT_DATABASE_URL` | Production's `stats_importer`, set on 2026-11-03 by cutover's `stats-logins` (R1933001) | gather-production (the daily filing; R5363000 and R5335000; gather until 2026-11-28) |
| `PRODUCTION_DATABASE_URL` | JackiOh-Production's session pooler URI for its owner role, as Supabase shows it | cutover |
| `PRODUCTION_DB_PASSWORD` | That role's password, which cutover percent-encodes into the URI | cutover |
| `PRODUCTION_SUPABASE_SECRET_KEY` | JackiOh-Production's secret API key | cutover (`check-production`) |
| `SUPABASE_ACCESS_TOKEN` | A Supabase personal access token, for the Management API (both projects' sign-in settings and mail) | cutover |

## Cloudflare and mail

| Secret | What it is | Read by |
| --- | --- | --- |
| `CLOUDFLARE_API_TOKEN` | The Edit Cloudflare Workers template, plus Containers, for `wrangler deploy` | deploy-staging, promote-production |
| `CF_ACCESS_CLIENT_ID` | The Access service token's id, so a check can reach staging behind Access | deploy-staging, cutover |
| `CF_ACCESS_CLIENT_SECRET` | That service token's secret | deploy-staging, cutover |
| `CLOUDFLARE_BILLING_TOKEN` | A custom token with the account's Billing: Read alone | cf-spend |
| `CLOUDFLARE_ANALYTICS_TOKEN` | A custom token with the account's Account Analytics: Read, for each site's container's awake hours (R6009000), and Containers: Read so each application's name can be read; without the second the alert names an application by its id. Not set as of 2026-12-09: until it is, that half of cf-spend says so and is green | cf-spend |
| `RESEND_API_KEY` | A Resend Full access key, to add jackioh.com and make the sending keys | cutover (`email`) |

## Kept here, read by no workflow

| Secret | What it is | Read by |
| --- | --- | --- |
| `CODE_PEPPER` | The Workers' pepper, its one copy that can be read back, since a Worker's secret cannot ([deploy-cloudflare.md](deploy-cloudflare.md) section 3) | no workflow: a person setting it on a new Worker |
| `CF_ANALYTICS_TOKEN` | The dev dashboard's Cloudflare API token, with Account Analytics: Read and Zone Analytics: Read for jackioh.com only, so its Worker can answer `GET /api/admin/traffic` (#6025). A Cloudflare Worker secret on both admin Workers, set by a person (apps/admin/README.md, Left to a person) | no workflow: a person setting it on both admin Workers |

## Variables

| Variable | What it is | Read by |
| --- | --- | --- |
| `CI_GATE_ENVIRONMENT` | `ci-runners`, the environment the runner gate holds CI in ([bot/README.md](../bot/README.md), The runner gate). Deleting it turns the gate off | ci, super |
| `CODEQL_WORKFLOW` | `true` runs CodeQL from `codeql.yml` (#9215): set it once the repository's CodeQL default setup is off, since GitHub refuses a workflow's results while that is on. Unset, the workflow skips every job | codeql |
| `GATHER_ON_PATCH` | `false` turns the gather lane off | gather |
| `HYGIENE_REPORT_ISSUE` | `true` opens the weekly hygiene report as an issue of its own (`human`, assigned to nobody) beside the run's summary; unset, it is the summary alone. The owners' pick (#6035; [bot/README.md](../bot/README.md), The report) | hygiene |
| `HUMAN_ALERT_ASSIGNEES` | The logins, comma-separated, that an issue a workflow opens for a person is assigned to as it opens (#6078; `infra/github.json` holds it, and `bot/go/tests/human_alert_test.go` the workflows to it). Unset, such an issue opens assigned to nobody and its run warns. | bot-broke, bot-commands, bot-night, bot-status, cf-spend, db-size, deploy-staging, gather, gather-production, hygiene, owner-check, patches-ship, promote-production, promote-staging, releases, spec-fold, sweep, winrates-refresh |
| `PIPELINE_OWNER` | `true` in the one repository that deploys and promotes: every job of the deploys, the promotions, the daily run on staging and the hosts' alerts opens with it ([infra/README.md](../infra/README.md), The two owners). A guard runs unless it reads `false`, which a fork or a mirror sets to do none of it; owner-check only reports what it reads | cf-spend, comments, cutover, db-size, deploy-staging, owner-check, promote-production, promote-staging, super |
| `RELEASE_LINE_OWNER` | `true` in the one repository that writes the release line (`main`, its issues, the bots): every job of the patch ship, the releases, the spec fold, the gathers, the bots' and the hygiene workflows opens with it ([infra/README.md](../infra/README.md), The two owners). A guard runs unless it reads `false`, which a fork or a mirror sets to run CI alone | bot-broke, bot-cache, bot-commands, bot-night, bot-status, ci-duration, ci-finished, claude-wake, code-audit, codeql, comments, dependency-audit, dequeued, gather-production, gather, hygiene-delete, hygiene, issues, lock-conversations, mutants, owner-check, patches-ship, releases, spec-fold, squishy-commands, squishy-run, sweep, triage, winrates-refresh |
