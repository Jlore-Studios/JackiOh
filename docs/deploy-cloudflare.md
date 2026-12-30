# Hosting: everything on Cloudflare, staging and production

This is the plan and the runbook for running JackiOh on Cloudflare: what runs where, how a commit
reaches each site, what the repo enforces, what a person sets outside the repo, and what to do when
something goes wrong. The database and sign-in are on Supabase.

## 1. Target state

| | Staging | Production |
| --- | --- | --- |
| Purpose | The team sees main as it was at most six hours ago | What players use |
| Address | https://staging.jackioh.com, behind Cloudflare Access: only the team signs in | https://jackioh.com |
| Worker | `jackioh-staging` (`wrangler.jsonc` `env.staging`) | `jackioh` (`wrangler.jsonc`'s top level) |
| Builds from | `_staging`, each time it moves (`deploy-staging.yml`): every six hours, main's newest commit whose CI passed, its merge-queue build or its push run (`promote-staging.yml`) | `_production`, by itself at most once every 24 hours: the newest commit of `_staging` whose super run passed every gating job, or sooner on `/promote` (`promote-production.yml`) |
| Game server | one `jackioh-staging-server` container | one `jackioh-server` container |
| Database and sign-in | AWS Amplify's `staging` environment (`infra/amplify/amplify.jsonc`, #8149); it was Supabase JackiOh-Staging, `exmjdaswedxhnzmpzqrq`, kept until a person deletes it | AWS Amplify's `production` environment, the same way; it was Supabase JackiOh-Production, `fuzpvmjdejvbjcarypyi` (section 8), kept until a person deletes it |
| Routing and headers | `apps/web/public/_redirects` and `_headers`, `wrangler.jsonc` | the same |

Each site is one Worker at one origin (`apps/edge/README.md`). `/api/*` and `/ws/*` go to the Worker,
which hands them to one container running `crates/server/Dockerfile`'s image. So do `/assets/*`,
`/fonts/*` and `/audio/*`, the folders a browser keeps a year: the Worker serves their files from the
`ASSETS` binding and answers a missing one `no-store`, so nobody keeps a "not found" (#9590), and labels
the engine's WebAssembly module, stored brotli-compressed (`/assets/*.wasm-*.br`, #3183), with its
`Content-Encoding`, so the browser decodes it as it downloads. Every other path is a static file from the
web build, a rewrite or the 404 page, served without running any Worker code. The
container sleeps after two minutes (`SLEEP_AFTER`) with no request and no open socket, and the next request starts
it again. A daily cron wakes it, and an hourly one wakes it for the daily games' sweep (#3727) once a sweep has
something due (R4691000); a wake only the sweep caused stops once the sweep answers (#7765).

Each deploy ships the web build and the server together, so a site's client and server are never
from different commits, and production's server no longer runs a day ahead of its client.

`main` stays the only branch anyone merges into. Two branches follow it, one a site (#3275, the
owners' call of 2026-11-05):

| Branch | Site | Moves | Gate |
| --- | --- | --- | --- |
| `main` | none | every merge, through the merge queue | the five required checks |
| `_staging` | staging.jackioh.com | every six hours, by fast-forward to a snapshot of `main` (`promote-staging.yml`); while the super run on it is red, only to test the night bot's fix (section 2.2, the freeze) | that commit's merge-queue build or push-to-main CI run passed (#6039) |
| `_production` | jackioh.com | on each passing gating run on `_staging`, at most once every `PROMOTE_EVERY_MINUTES` (24 hours, counted from its last move of any kind), or sooner on `/promote` (`promote-production.yml`) | the super run passed every gating job on that commit (§2.2) |

`_staging` is a pointer to "the commit of main that is live on staging.jackioh.com", and it only ever
moves forward along main, so every commit on it is a commit of main. `_production` is a pointer to
"the commit of main that is live on jackioh.com". Nothing but `promote-staging.yml` moves `_staging`,
and nothing but `promote-production.yml` moves `_production`, by merging a pull request whose head is
a commit of `_staging` that the super run passed, on `_staging` or on the pull request, so its files
always equal that commit's. main moves many times an hour; `_staging` holds still between moves, so
the daily super run tests one commit, and the night bot fixes one commit, instead of chasing main.

The two, like the bots' state branches (`_bot-state`, `_bot-journal`, `_bot-usage`, `_squishy-state`,
`_squishy-journal`), start with `_` so GitHub lists them first, ahead of the work branches; they were
`staging` and `production` until #3652, and their rulesets keep those names (`infra/github.json`).

## 2. How a commit reaches each site

1. A pull request merges into `main` through the merge queue (branch protection requires the five
   CI checks).
2. CI runs again on the push to main, for what only this run leaves behind (`.github/ci/main_scope.py`): the
   release binaries' cache entries and, when the commit changes what the server's image is built from, the
   deploy rehearsal, whose `deploy-image` artifact a deploy loads. A piece the queue's build of that same
   commit passed is not run twice (#3564); one it skipped runs once every `BACKSTOP_HOURS` (#9544); and
   anything it cannot tell runs everything. Every six hours `promote-staging.yml`
   (`scripts/promote-staging.sh`) fast-forwards `_staging` to main's newest commit whose CI passed: its
   merge-queue build, which ends before `main` moves, or its push-to-main run (#6039); it never moves
   it backwards. GitHub fires this repository's schedules late, so each push to `main` and each green
   push-to-main CI run wake it as well, and it moves `_staging` then once the last move is six hours
   old (`STAGING_EVERY_MINUTES`). It pushes with `BOT_GITHUB_TOKEN`, whose push starts
   `deploy-staging.yml`, which checks out that commit, builds the web with `apps/web/.env.staging`,
   checks the bundle, and runs `wrangler deploy --env staging`, which deploys the Worker, the static files and the container together. The server's
   image is `scripts/server-image.sh`'s: named by what it is built from, so it is pushed to
   Cloudflare's registry once (from CI's `deploy-image`, or built on CI's layer cache) and a commit
   that changes none of it reuses it; the WASM modules likewise come from GitHub's cache when
   nothing under `crates/` changed. It then polls `https://staging.jackioh.com/api/catalog`
   (through Access, with a service token) until the server reports the commit in
   `x-deployed-commit`.
3. Each move of `_staging` starts the super run's gating half on its new commit (#6016:
   `gh workflow run super.yml --ref _staging -f halves=gating`): the builds, golden, every e2e spec,
   the component specs, the web's extra tests and the db rehearsal. Once a day its `schedule` (a
   schedule always runs on the default branch, so its one job there starts the runs on `_staging`)
   starts the report-only half there (every fuzz seed, the full AI gates, the daily tests, coverage
   and the notebooks, which hold nothing and report on their own issue), and the gating half too when
   staging's commit has none. `gh workflow run super.yml --ref <branch>` with no input runs both. (A
   dispatch runs the workflow file of the commit it tests, so on a staging commit from before #6016,
   whose `super.yml` has no `halves` input, the move and the schedule start the run whole.) When
   every gating job passed, the run's completion wakes `promote-production.yml`, which promotes the
   commit it tested without waiting on the report-only half (the daily promotion, section 2.1), unless
   production moved less than `PROMOTE_EVERY_MINUTES` (24 hours, the owner's call of 2026-12-29) ago: each promotion restarts the
   server, so the cap is the cap on restarts a day, and a run inside it is promoted on the first
   wake-up past it (a person's `/promote` never waits). The move starts the run with
   `BOT_GITHUB_TOKEN`, since the completion of a run the Actions token started wakes no workflow. A promotion is a pull request from
   `promote/<date>-<sha>` into `_production` listing the commits, opened with the Actions token so that
   super does not run on it a second time, and merged at once with a merge commit. When a job failed,
   super's report opens "CI: daily super run failed" for the night bot as `priority:high`, which the
   bot takes before everything else it has queued (`GateTitles`, `bot/go/internal/queue`), and
   production waits for the next run on `_staging` that passes. Its issue lists the suspects, main's
   commits since the last commit of `_staging` a gating run passed on, which a run per move keeps to
   one move's. The fix lands on `main`, and `_staging` takes it at once (section 2.2, the freeze). A promotion or a deploy that fails opens "CI: production promotion
   failed" for the night bot, also `priority:high` and also taken before everything else; a staging move that fails opens "CI: staging
   promotion failed" for it too. No workflow hands Squishy a failure: it takes only what a person
   hands it (#3676).
4. Sooner, by hand: a `/promote` on the open issue labeled `production merge` takes `_staging`'s commit
   (or the commit of `_staging` named) and opens the same pull request,
   with the bot's token, so the super run runs on it. When every gating job passed, `promote-production.yml`
   merges it. When one failed, it says so on the issue and the pull request waits, and super's report
   opens "CI: super run failed on a production candidate" for the night bot, as `priority:high` and
   `difficulty:hard`, unless "CI: daily super run failed" is open: then it reports there, and a red run
   on `_staging` that finds the candidate's issue open takes it over under the daily title. One red
   staging is one issue, so one lane of the bot fixes it, not two.
5. The merging run's `deploy` job checks out `_production`, builds the web with
   `apps/web/.env.production`, refuses the bundle if a public setting is missing
   (`apps/web/scripts/check-production-bundle.mjs`), runs `wrangler deploy`, and then checks the live
   site: sign-in configured, `/decks` a 200 with the CSP, an unknown path a 404, and
   `https://jackioh.com/api/catalog` reporting the commit.

The first request after a deploy finds the old server still running (a container keeps the image it
started with), so the Worker stops it and starts the new one: every live match rebuilds from its
seed and log when its sockets return (SPEC §9.5), as after any restart.

### 2.1 The production issue: the daily promotion, promote, skip-super and cancel

Production promotes itself from the super runs on `_staging` (the owners' call of 2026-11-03, on
`main` until #3275 moved it to `_staging`; it was by hand only from 2026-11-02, #2750; a gating run
per staging move and the six-hour cap since #6016): each run on `_staging` that passes every gating
job is promoted once, the newest one past the cap, and a red one promotes nothing until
the night bot's fix, once `_staging` has it, lets the next one pass. One
issue labeled `production merge` is open at a time. Its title says where production stands
("Production: commits on main are not live yet", "the super run is testing 1a2b3c4 (#2901)", "the
super run failed on 1a2b3c4 (#2901)", "everything on main is live"); the count of what waits is in
the body, since a title that carried it was retitled with every commit of `main`. Once the issue is
a week old (`ROTATE_DAYS`), a fresh one takes over with its state, and the old one is retitled with
the days it covered ("Production, 2026-10-21 to 2026-11-04 (continued in #3101)") and closed with a
link to the new one, so the thread never grows long; the closed ones are the history. A command left
on a closed one is still carried out, and answered on the open one. The first line of its body is
a hidden state line; leave it alone. Under it the issue says which commit of `main` each site serves
(production from its branch, staging from the newest of its GitHub deployments that succeeded) and
what production does next, then lists every pull request on `main` that is not on production yet,
with where it stands on staging (live, deploying, the next move of `_staging`, or its checks running
or failed) and on production (being tested in the open promotion, the next promotion once it is on
`_staging`, after staging, or its checks running or failed), and ends with how both sites move and the commands. Its state line also keeps
the last super run on `_staging` it promoted from (`daily`), so a `/cancel` of a daily promotion stays
cancelled until the next day's run.

Each catalog version is also a GitHub release (`.github/workflows/releases.yml`): a pre-release, "on
staging", while only `main` holds it, and a release once a merge brings it to `_production`, the newest
one Latest.

Anyone with write access comments on the issue:

| Comment | Effect |
| --- | --- |
| `/promote` (or `/fast-forward`) | Opens the promotion pull request of `_staging`'s commit into `_production`. The super run tests it; it merges and deploys once every gating job passes. |
| `/promote <sha>` | The same, for that commit of `_staging`. A newer commit of `main` must reach `_staging` first (Actions -> promote staging -> Run workflow). |
| `/skip-super <reason>` | The emergency way: merges the open pull request, or `_staging`'s commit, now, without the super run. The reason is required; the issue and the pull request record who, why and which commit. |
| `/cancel` | Closes the open pull request. Nothing merges. |

Each command is acknowledged with a 👍 (😕 when refused) and a reply saying what came of it. A newer
`/promote`, or the daily promotion of a newer commit, closes the open pull request as superseded; the
daily promotion of a commit an open `/promote` already carries leaves it to its own super run. After a
red super run the pull request stays open: re-running the run's failed jobs (the run's page, Re-run
failed jobs) merges it once they pass, and the next daily run that passes, or a `/promote` once the
fix is on `_staging`, takes the newer commit instead. `/hold`, `/resume` and `/delay`, from the old daily
countdown, are answered that there is nothing to hold: production follows the super run. To stop the
daily promotion for a while, disable `promote-production.yml` (Actions -> promote production -> the
menu -> Disable workflow), which stops `/promote` too.
Actions -> promote production -> Run workflow does the same as `/promote` for its `sha`, or as
`/skip-super` when its `skip_super_reason` is filled; its `redeploy` deploys production as it is.
Staging takes no command: `promote-staging.yml` moves it every six hours, and Actions -> promote
staging -> Run workflow moves it now (to its `sha`, or main's newest green commit).
`scripts/promote-production.sh` holds the rules and the label (`RELEASE_LABEL`), and
`scripts/promote-staging.sh` staging's.

### 2.2 The rules the promotion enforces

- Only the gating jobs of a super run hold anything (the owner's call of 2026-11-28, #5287): every
  job but the report-only ones, fuzz, ai gates, daily tests, coverage and notebooks. A report-only job
  carries `continue-on-error`, so its failure leaves the run green: staging does not freeze, the daily
  promotion goes ahead and a promotion pull request merges. Its failure is reported all the same, on
  its own issue, "CI: super run's report-only jobs failed", handed to the night bot as
  `priority:high`, and a run whose report-only jobs all pass closes it. From 2026-11-18 to 2026-11-27
  one run on `_staging` in 24 passed every job, almost always red on a rare finding of a statistical
  job (a fuzz invariant broken in 1 game of 4,200, a card test that leaned on where a roll landed), so
  production waited or went by `/skip-super`, which tests nothing. `super.yml`'s header has the rest.
- While the newest finished super run on `_staging` failed, `_staging` holds still (the freeze, the
  owners' call of 2026-11-10): the schedule and main's green CI runs leave it be until the night bot's
  fix closes the run's issue, "CI: daily super run failed"; then it takes main's newest green commit
  pushed after the close, at once, and starts the super run on it. A run that passes ends the freeze
  and promotes production; a run still red opens a new issue. A red run with no issue (its `report`
  never ran) gets one from `scripts/promote-staging.sh`, and the daily run never tests a commit a
  finished run already tested. A red run on a commit pushed before the previous issue closed (one
  that started before that fix merged, #4284) never tested the fix: `_staging` moves to test it as at
  the close, and the run's issue stays open until a run passes. A manual run of *promote staging*
  moves it as ever.
- `_staging` only moves forward along `main`, to a commit whose merge-queue build or push-to-main CI run passed: a
  candidate it already has is a no-op, and a `_staging` that holds anything `main` does not fails the
  run. Its ruleset (`infra/github.json`) refuses deletion and force pushes.
- The production candidate must be on `_staging` and have a successful push-to-main CI run, and a
  super run in which every gating job passed, on `_staging` (the daily promotion) or on its promotion pull
  request, unless a person merged it with `/skip-super` and a reason.
- `_production` only receives merges of commits of `_staging`: if someone committed to `_production`,
  the run fails and changes nothing. It never force-pushes.
- Promoting an older commit than `_production` already has is a no-op, not a rollback.
- It moves `_production`, and `promote-staging.yml` moves `_staging`, with the night bot's
  `BOT_GITHUB_TOKEN` (which has the `workflow` scope: GitHub refuses the built-in token a push that
  changes `.github/workflows`, and a push the built-in token makes starts no workflow, so
  `deploy-staging.yml` would never hear of it). The issue and its
  comments stay on `GITHUB_TOKEN`, whose writes start no workflow. Nothing loops: a pull request's
  CI never starts the promotion, and on a push to `_production` only `releases.yml` runs, which writes
  nothing but GitHub releases.

## 3. What a person sets outside the repo

| Where | What | Used by |
| --- | --- | --- |
| Cloudflare | the Workers Paid plan (Containers need it) | both Workers |
| Cloudflare | each Worker's secrets: `SUPABASE_SECRET_KEY`, `DATABASE_URL`, `CODE_PEPPER`, `SUPABASE_JWT_SECRET` (#5724), `ENGINE_SECRET_KEY` (#5717), and optionally `ENGINE_SECRET_KEYS_OLD`, `DATABASE_POOL_MAX` (#9580, section 5), `CREATE_ISSUES_TOKEN`, `DEV_PROFILE_IDS`, `ALERT_RESEND_API_KEY`, `ALERT_EMAILS` (`apps/edge/README.md`, Settings) | the servers |
| Resend | a sending-only API key for jackioh.com, the Worker secret `ALERT_RESEND_API_KEY`, beside the sign-in mail's (section 8) | the server's alert emails (`crates/server/README.md`, Alerts) |
| Resend | another sending-only key for jackioh.com, the Worker secret `PLAYER_RESEND_API_KEY`; unset, no player is emailed. The free plan's 100 a day are shared with the alerts and the sign-in mail, so the server sends at most `DAILY_PLAYER_EMAILS_PER_DAY` (50) of these a UTC day, half the plan, and push still goes past it (#3843) | the daily games' "your move" emails (`crates/server/README.md`, Daily games; #3727) |
| Cloudflare | the Worker secrets `VAPID_PRIVATE_KEY` and `VAPID_PUBLIC_KEY`, one pair per Worker, generated once: `openssl ecparam -name prime256v1 -genkey -noout -out vapid.pem`, then the raw private scalar (`openssl ec -in vapid.pem -outform DER \| tail -c +8 \| head -c 32 \| basenc --base64url \| tr -d '=\n'`) and the raw public point (`openssl ec -in vapid.pem -pubout -outform DER \| tail -c 65 \| basenc --base64url \| tr -d '=\n'`); unset, no push is sent. A new pair orphans every device's subscription, each player turning push on again | the daily games' Web Push (`crates/server/README.md`, Daily games; #3727) |
| Cloudflare Zero Trust | the team's organisation, and a service token for staging's deploy check | Access |
| Cloudflare | Web Analytics' automatic setup, **off** for jackioh.com (Analytics & Logs -> Web Analytics -> the site -> Manage site -> Disable). Cloudflare turns it on by default for a proxied zone and injects its beacon (`static.cloudflareinsights.com/beacon.min.js`) into every page on every hostname, which the CSP blocks and the privacy page's "no third-party trackers" rules out (#5132). `infra/` does not own it: its resource needs the account-wide Account Settings: Edit permission | every page (`public/_headers`' CSP) |
| GitHub secret | `CLOUDFLARE_API_TOKEN`: the Edit Cloudflare Workers template, plus Containers if wrangler asks for it | both deploy jobs |
| GitHub secrets | `CF_ACCESS_CLIENT_ID`, `CF_ACCESS_CLIENT_SECRET`: the service token's pair | staging's live check |
| GitHub secret | `CLOUDFLARE_BILLING_TOKEN`: a custom token with the account's Billing: Read alone | `cf-spend.yml` |
| GitHub secret | `CLOUDFLARE_ANALYTICS_TOKEN`: a custom token with the account's Account Analytics: Read, and Containers: Read so the alert can name each site | `cf-spend.yml` |
| GitHub secret | `BOT_GITHUB_TOKEN` (already set) | moving `_production` |
| GitHub secret | `CODE_PEPPER`: both Workers' pepper, the one copy that can be read back (a Worker's secret cannot) | a person setting it on a new Worker, or `mint-code` |
| Cloudflare Zero Trust | who Access lets into staging: the policy `JackiOh staging: the team` (`infra/cloudflare.json` records the policy, not the addresses) | Access |

Everything else is in the repo: the Workers, their settings that are not secrets (`vars`), the
container's size and placement in `wrangler.jsonc`; the custom domains, Access and Supabase's
redirect URLs in `infra/` (`infra/README.md`). **Never** put `SUPABASE_SECRET_KEY`, `DATABASE_URL`
or `CODE_PEPPER` in the web build or in `wrangler.jsonc`: anything the web build reads is readable by
every visitor, and the repository is public.

## 4. Setting up a Worker, staging's Access and `cutover.yml`

Section 3 lists what lives outside the repo; this is how each is set up, for a new Worker or a lost
secret.

### The Cloudflare account and the deploy token

1. Workers & Pages -> Plans: the **Workers Paid** plan.
2. The deploy token: My Profile -> API Tokens. `CLOUDFLARE_API_TOKEN` is made from the **Edit
   Cloudflare Workers** template. If a deploy says the token may not manage containers, edit the
   token and add the account's Containers permission (Edit).
3. Workers & Pages -> `jackioh` -> Settings -> Build: no Git repository connected (Cloudflare's own
   builds stay off: GitHub Actions builds and deploys).

### A Worker's secrets

For each Worker (`--env staging`, or `--env=""` for production), from `apps/edge`:

```
pnpm exec wrangler secret put SUPABASE_SECRET_KEY --config ../../wrangler.jsonc --env staging
pnpm exec wrangler secret put DATABASE_URL --config ../../wrangler.jsonc --env staging
pnpm exec wrangler secret put CODE_PEPPER --config ../../wrangler.jsonc --env staging
pnpm exec wrangler secret put SUPABASE_JWT_SECRET --config ../../wrangler.jsonc --env staging
pnpm exec wrangler secret put ENGINE_SECRET_KEY --config ../../wrangler.jsonc --env staging
```

`SUPABASE_SECRET_KEY` and `DATABASE_URL` come from the Worker's own project (section 8): its secret
key (Project Settings -> API Keys), and its **session pooler** URI (Connect -> Session pooler), which
works over IPv4. The direct host is IPv6-only, and a container's outbound IPv6 is not something to
depend on. `CODE_PEPPER` is the repository secret of that name (section 3), the same on both Workers,
since every invite code's hash depends on it. `SUPABASE_JWT_SECRET` is the Worker's own project's HS256 JWT secret (Project Settings -> JWT Keys), which that project signs sign-in tokens with: HMAC holds if every elliptic curve and RSA is broken, and a published public key does not (#5714, #5724). Whoever holds it can sign in as anyone, so it goes nowhere but the Worker.

`ENGINE_SECRET_KEY` is the AES-256 key every game's seed and checkpoint is sealed under in the database
(#5717, R5717000): 32 random bytes in base64, `openssl rand -base64 32`, a different one per Worker. Keep
one offline copy of each (a password manager, not a GitHub secret or a file in the repository): a Worker's
secret cannot be read back, and without the key no game in progress, daily games included, can resume and
no finished game's replay opens. The server refuses to start without it, and while the database holds a
value sealed under a key it does not hold. To rotate it (R5717001), set the new key as
`ENGINE_SECRET_KEY` and the old one as `ENGINE_SECRET_KEYS_OLD` (comma-separated for several) in one
deploy: the next boot re-seals every value under the new key, and the deploy after that may drop the old
one. Backups and point-in-time recovery taken before #5717 deployed still hold every seed in the clear
(migration 0110 rewrites the live tables only): let them age out, or take a fresh one and delete the older. A secret reaches a container when it starts, so after
setting one, run **deploy staging** by hand, or **promote production** with **redeploy** ticked.

### The card art bucket

The painted card art lives in one R2 bucket, `jackioh-art`, which both Workers serve at `/art/` (R10195000,
`apps/edge/README.md`). It is not made yet. To make it, in this order, since a deploy that binds a missing bucket fails:

1. The Cloudflare account -> R2: turn R2 on, which asks for a payment method.
2. Make the bucket `jackioh-art`, with no public address (`wrangler r2 bucket create jackioh-art`).
3. See that the deploy token (`CLOUDFLARE_API_TOKEN`) has the account's Workers R2 Storage permission (Edit).
4. In `wrangler.jsonc`, at the top level and again under `env.staging`, which inherits no binding, add
   `"r2_buckets": [{ "binding": "ART", "bucket_name": "jackioh-art" }]`.

### Staging's Access

Staging is behind Cloudflare Access: Zero Trust team `jlorestudios` (`jlorestudios.cloudflareaccess.com`), the
Free plan (up to 50 users), with One-time PIN as the sign-in. `infra/cloudflare.json` records the
Access application `JackiOh staging` on `staging.jackioh.com`, its two policies and the custom domain.
The dashboard holds the service token `JackiOh staging deploy check` (made on 2026-11-02 for a year), whose pair is
the repository secrets `CF_ACCESS_CLIENT_ID` and `CF_ACCESS_CLIENT_SECRET`, for deploy-staging.yml's
live check and its card statistics' check (`.github/actions/check-stats`).

To let someone else into staging, add their address to the policy `JackiOh staging: the team` (Zero
Trust -> Access -> Policies). `infra/cloudflare.json` leaves the addresses to the dashboard, so
applying it keeps them.

### Checking a site

Replace `$SITE` with `https://staging.jackioh.com` or `https://jackioh.com`. On staging a browser asks
for an Access sign-in first.

1. On staging, open `$SITE` signed out of Access: Cloudflare's sign-in page, not the game.
2. `/practice` loads, `/decks` loaded directly and reloaded stays on the deck screen, `/loginx` is a
   404, and DevTools -> Console shows no CSP violations.
3. Sign in. DevTools -> Network: the API calls go to `$SITE/api/...` and the socket to
   `/ws/match` on the same host.
4. Request a password reset: the email's link opens `$SITE`.
5. Save a deck, queue, and play a match in two browsers. Reload one mid-match: it comes back into
   the same position.
6. Leave it idle for 15 minutes, then load `/decks`: it waits a few seconds while the server starts
   (section 7, Cold starts).

`TRUSTED_PROXY_HOPS` is calibrated from the `api.forwarded_for` log (`docs/architecture.md` §10,
step 8).

### `cutover.yml`

**Actions -> cutover** (`.github/workflows/cutover.yml`) runs the setup that needs a secret, one
`step` a run, so no secret passes through a person: each value goes from a repository secret or a
project's Management API straight to where it is used. Its steps are `check-production`,
`production-auth`, `email`, `email-links`, `manual-linking`, `stats-logins` and `dev-stats`, and its
header says what each does. For production it reads `PRODUCTION_SUPABASE_SECRET_KEY` and
`PRODUCTION_DATABASE_URL` (JackiOh-Production's secret key and session pooler URI). The URI may keep
Supabase's `[YOUR-PASSWORD]`, with the password itself in `PRODUCTION_DB_PASSWORD`, which, when set,
replaces any password the URI holds; the workflow percent-encodes it. Step `check-production` writes
nothing and says whether those secrets are a secret key and an address that reaches
JackiOh-Production.

## 5. Day-to-day operation

- **Normal day:** merge to main as usual. Staging takes it within six hours of its CI passing;
  production takes the newest commit of `_staging` a super run passed, once 24 hours have passed since
  it last moved (section 2.1). A red daily
  run goes to the night bot as `priority:high`, and production waits for the next one that passes; a
  promotion or deploy that fails goes to the night bot too.
- **Ship to production sooner:** move `_staging` (Actions -> promote staging -> Run workflow) if the
  change is not on it yet, then `/promote` on the production issue. The super run tests the pull
  request (an hour or so) and it merges and deploys once every gating job passed. A red job goes to the night
  bot as `priority:high`; re-run the failed jobs once it is fixed, or `/promote` again for the newer
  commit.
- **Ship now (hotfix):** merge the fix, wait for its CI on main, run promote staging, then `/promote`. If the super run is
  red for a reason the fix does not touch and it cannot wait, `/skip-super <why>` merges it at once,
  and the issue records who and why.
- **Catalog bump:** nothing special. Client and server ship together, on each site's own schedule.
- **A deploy rolled itself back** (#6018): a deploy whose server never reported its commit at
  `/api/catalog`, or whose card statistics failed after it and loaded before it (each deploy checks
  them against the build it replaces first), deploys the commit that was live again and opens
  "CI: production deploy rolled back" (`human`, `priority:high`) or "CI: staging deploy rolled back"
  (`human`), naming both commits, Worker versions and images and both statistics measurements. The
  branch is not moved back, so `_production` (or `_staging`) and the site differ, and every promotion
  of that site waits until the issue is closed (`scripts/promote-production.sh` and
  `scripts/promote-staging.sh`, the hold; a manual promote staging still moves staging). Fix the cause
  on `main`, then close the issue: the next promotion deploys the fix. Statistics failing before and
  after are the database's load, and a deploy that carries a migration (a new file under
  `crates/server/migrations/`; the promotion's pull request lists them) is never rolled back by
  itself, since migrations go forward only: both open "CI: … deploy failed its live check" instead and
  leave the new build live for a person to decide. `scripts/deploy-rollback.sh`'s header has the
  rules. To see it work on staging, which is the only site that can rehearse it, run
  `gh workflow run deploy-staging.yml -f sha=$(git rev-parse origin/_staging~1) -f rehearse=catalog`
  (an older commit of `_staging` with no migration between it and the head: the wait asks for a
  commit no server reports, so the job puts the head, which was live, back and opens the hold's
  issue) or `-f rehearse=stats` (the statistics' check fails before and after, so nothing rolls back
  and the issue gives both measurements). Each issue says it was a rehearsal: close it once read,
  since staging holds still while the rollback's is open.
- **Roll back:** revert the change on main, wait for its CI, and promote it as a hotfix (above):
  the deploy rebuilds the web and the server from that commit, and the first request restarts the
  server on it. Workers & Pages -> the Worker -> Deployments -> Rollback is quicker for the Worker
  and its static files, but check in the deployment's details that it took the container's image
  back too before relying on it. Either way, nobody `/promote`s until the fix has merged, and the
  next daily promotion deploys main as it stands: if the revert cannot be on main before the next
  daily super run passes, disable `promote-production.yml` until it is (section 2.1).
- **Change a secret:** `wrangler secret put` (section 4, A Worker's secrets), then redeploy that site (Run
  workflow on deploy staging, or promote production with **redeploy**); the first request after it
  restarts a running server on the new settings.
- **A busy day (every screen slow, the server's CPU idle):** the server's requests share
  `DATABASE_POOL_MAX` Postgres connections, 10 when unset (#9580). The Worker's logs show
  `db.pool.waited` when a request waits `POOL_WAIT_WARN_MS` (half a second) or longer for one, at most
  once a minute, with `suppressed` counting the other long waits since the last line. To raise it, `wrangler
  secret put DATABASE_POOL_MAX` on that Worker (a whole number from 5 to 100), then redeploy, as for any
  secret; the boot logs the size in `db.pool.opened`, and the database's delay in `db.round_trip` (`medianMs`) seconds later. The database has its own limit: `DATABASE_URL` is
  Supabase's **session** pooler, where each open connection holds a database connection, and two servers
  overlap during a deploy, so twice the value, with whatever else connects, must fit under the pooler's
  limit. Read that limit in the project's Supabase dashboard before raising it. A value the server
  refuses stops its boot (below), naming the variable.
- **Move staging by hand:** Actions -> promote staging -> Run workflow. With no `sha` it moves
  `_staging` to main's newest green commit now, whatever the six-hour pace; a `sha` given must be on
  main and have a green merge-queue build or push-to-main CI run. Its push deploys staging.
- **Deploy staging by hand:** Actions -> deploy staging -> Run workflow. With no `sha` it deploys
  `_staging`'s commit again (after a secret changed, say); a `sha` given must be on `_staging`.
- **Staging stopped moving:** the issue "CI: staging promotion failed" names the run. "is not an
  ancestor of" means someone pushed to `_staging` by hand: an admin resets it to a green commit of
  main with `git push --force origin <sha>:staging` (temporarily allowing force pushes in the
  `staging` ruleset, then putting the rule back as `infra/github.json` has it).
- **GitHub releases stopped:** the issue "CI: GitHub releases failed" (`releases.yml`, #3632) names
  the failed run. The next run that publishes writes every release the failed ones left out and
  closes it; Actions -> releases -> Run workflow starts one by hand.
- **A dev account (SPEC §14.10):** the `DEV_PROFILE_IDS` secret of that site's Worker, each
  developer's profile id comma-separated (from `/account`: "Sign-in & security", then "Reveal"
  under "Account secret ID"); then redeploy. A malformed id refuses the boot, and the Worker's logs name it.
- **A deploy job fails:** the run's log names the step: the build, the bundle check (a missing
  `VITE_` setting), the deploy (the token, or Docker building the image), or the live check (the
  server did not report the commit in time: Workers & Pages -> the Worker -> Logs shows the server's
  boot, and a failed migration there), or the card statistics' check (`/api/stats/cards?mode=all`
  did not answer with cards within the client's `API_REQUEST_TIMEOUT_SECONDS`: the logs show a
  `slow statement`, a `handler.threw` or the container killed, #5174). Fix it on `main`; for
  production, then run promote production with **redeploy**.
- **An alert:** the server opens `Patch: alert <event> on <site>` (labelled `human`) and emails
  `ALERT_EMAILS` the details (`crates/server/README.md`, Alerts). Read the event in the Worker's logs
  (Workers & Pages -> the Worker -> Logs), and close the issue once it is handled, so the next one emails
  again. To turn the emails on or change who gets them, `wrangler secret put ALERT_RESEND_API_KEY` and
  `ALERT_EMAILS` on that Worker, then redeploy it. When the server will not start or the Worker cannot reach
  it, the Worker opens `Patch: alert server.unreachable on <site>` and emails the same people itself
  (`apps/edge/README.md`, #3618), at most once an hour, and not in the first `ROLLOUT_GRACE_MS` after a
  deploy's rollout, whose gap between containers is no outage (#6323).
- **The server will not start:** its boot runs `release` (migrate, seed the catalog) and exits on
  any failure; with one container there is no older instance to keep serving. The Worker's logs
  show the error. CI's `db` job boots the image against Postgres before any merge that changes the
  migrations or the image, so this should be rare. Roll back (above) while fixing it. The Worker alerts
  when it finds the server failed to start or not listening within `START_WAIT_MS`, and when the daily
  `/readyz` fails (#3618). To check it on staging, set staging's `DATABASE_URL` secret to a bad value,
  redeploy, and request `/api/catalog`: one issue and one email follow, however many requests fail. Restore
  the secret, redeploy, and close the issue.
- **Restore the database:** JackiOh-Production, on the Pro plan, is backed up daily, and the last
  seven backups are kept. Database -> Backups -> Scheduled backups lists them, and Restore on one
  puts the whole project back to it ([Supabase's guide](https://supabase.com/docs/guides/platform/backups)).
  Everything written since that backup is lost, players' games, packs and currency included, and the
  project answers nothing until the restore ends; the bigger the database, the longer that takes.
  Point-in-time recovery would bring the loss down to minutes, but it is a paid add-on and is off
  (#3611). After the restore:
  - **Statistics logins:** a backup keeps no password of a custom role, so `stats_importer` and
    `stats_reader` can no longer sign in. Actions -> cutover, step `stats-logins`, gives both new
    passwords, which go into `PRODUCTION_STATS_IMPORT_DATABASE_URL` and `STATS_DATABASE_URL`
    (section 8). The server signs in as `postgres`, so it is not affected.
  - **Redeploy:** run promote production with **redeploy**. The server boots against the restored
    database, and its `release` migrates the database up to the deployed schema.
  - **What the backup leaves out:** the project's settings (Authentication, SMTP, the URLs) and each
    Worker's secrets.
- **A promote run fails with "refusing to allow a GitHub App to create or update workflow":** the
  run had no `BOT_GITHUB_TOKEN`, or the token lost its `workflow` scope or expired. Renew it
  (`bot/README.md`, "Setting it up"), then `/promote` again.
- **A promote run fails with "production has diverged":** someone committed to `_production` by
  hand. Compare with `git log --oneline --graph origin/main origin/_production`. An admin can reset it
  with `git push --force origin <green-main-sha>:production` (temporarily allowing force pushes in
  the `production` ruleset, then putting the rule back as `infra/github.json` has it, `infra/README.md`).
- **The production issue is missing or doubled:** the next run of promote production (any green
  push to `main` starts one) opens one when none is open and closes all but the oldest.
- **A merged super run did not merge its pull request:** the run that merges is promote
  production's, woken by super's completion; GitHub keeps only one waiting run in its concurrency
  group, so a wake-up can be dropped. Any later run (a comment, a green push to `main`, or Run
  workflow) checks the open pull request's super run and merges it.
- **Scheduled runs stop:** GitHub disables scheduled workflows in a repository with no activity for
  60 days. The daily super run is one: re-enable it in the Actions tab. A promotion's super run is
  not scheduled, so it runs regardless.

## 6. Cost

The Workers Paid plan is $5 a month. Static files cost nothing, but those under `/assets/`, `/fonts/`
and `/audio/` are one Worker request per download (#9590), which a browser then keeps a year, out of the
requests the plan includes. A painted card picture (`/art/`) will be one too, and one R2 read. A container is billed for memory
and disk while it is awake, and for CPU while it works: about $27 a month on top of the plan for one
`standard-1` container (1/2 vCPU, 4 GiB) awake all month, far less when it sleeps, and the plan's
included usage covers the first hours. Each site ran `basic` (1/4 vCPU, 1 GiB, about $7 a month awake)
until 2026-11-28, when both servers were killed loading the card statistics. Staging's container sleeps whenever the team is away. Supabase is the Pro plan, $25
a month for the organization (jlore-studios), whose compute credit covers one project's smallest
instance; the second project's instance is billed on top, and each project's disk past 8 GB
(`db-size.yml` warns before then). GitHub Actions (a public repository) costs nothing. The levers are `SLEEP_AFTER`
(`apps/edge/src/index.ts`, two minutes) and `instance_type` (`wrangler.jsonc`); a signed-in tab keeps its
site's server awake through its presence beat and its social socket until it has been hidden for
`HIDDEN_QUIET_MS` (two minutes, `apps/web/src/together/config.ts`, R3576000), so a tab left in the
background lets the server sleep about four minutes later.

`instance_type` never goes above `standard-1`, and goes below it only once a week's peak memory is under
half the smaller type's (#6006). `apps/edge/src/config.test.ts` holds both: it fails on a larger or a custom
type, and on a smaller one until the peak written in its `MEASURED_PEAK_MIB` allows it. The peak is the
highest `max.memory` of the site's container in Cloudflare's dashboard (Containers, the container, Metrics)
over a week that holds deploys, a `/stats` visit, a ranked game against a ladder bot and the hourly
statistics roll-up. Lower staging first and watch a day of deploys for exit 137 (out of memory), which
`check-stats` reports, before production follows in a pull request of its own.

Cloudflare has no spend cap, so two things watch the usage bill (the plan's $5 aside). The account's
budget alerts (Notifications -> Budget Alert: one at $1 and the auto-created one at $10) email the
owner when the period's projected usage spend crosses them. `cf-spend.yml` watches what the bill is
made of: once a day it reads each site's container's awake hours from the container metrics and opens
a `human` issue naming the site whose container was awake more than `AWAKE_ALERT_HOURS` (4) a day over
three days (R6009000); it needs `CLOUDFLARE_ANALYTICS_TOKEN`. Its dollars alert is the backstop: the
same billing figures, an issue once the period's spend, or its projection, reaches what both
`standard-1` containers cost awake a quarter of the month ($13.50); it needs
`CLOUDFLARE_BILLING_TOKEN`. Each half says so, green, until its token is set (section 3). The dollars
are the current billing period's, of the services this project uses (`PROJECT_SERVICES`, R5672000):
another project's charges on the account are left to the budget alerts above. Once a new period can be
judged, the run closes the issue of the one that ended. Both write their day's figures to
`hosts/usage.json` on the `_pipeline-data` branch.

The daily games' hourly cron (#3727, `DAILY_SWEEP_CRON`) wakes each site's container once an hour for a
sweep that takes a moment, which then stops once the sweep answers (#7765): seconds awake an hour on a
quiet site. Since R4691000 (#4709) it wakes a sleeping container only in an hour when a sweep has something due (a deadline, a notification, a lapse
or a feed row's keep, as the server said going to sleep), so a site with no daily games running sleeps
through the night.

## 7. Known gaps

- **An open tab picks up the new client on its next menu move (R4605000).** A deploy ships both halves together, and a browser that
  loaded the page before it checks `/version.json` when it wakes and loads the new build in place
  of its next menu-to-menu move, never over a board; a screen that still fails on a stale chunk
  reloads once by itself. So "a while" is bounded by the player's next move between menus, and a change to the API or the match
  protocol must keep accepting the previous client only that long, plus for in-flight sockets.
- **One container is one point of failure** (`docs/architecture.md` §4.1), and no old instance is
  kept until the new one is healthy.
- **Cold starts.** The first request after two idle minutes (`SLEEP_AFTER`) waits for the container and the
  server's boot, up to `START_WAIT_MS` (`apps/edge/src/index.ts`). A wake with nothing new reads the
  migration ledger once and writes the catalog in one statement that rewrites no unchanged row
  (#2926), a handful of round trips where it was about 1,100. Timed from the logs on 2026-11-04: the
  catalog step took 0.5 s on staging with that change and 24.5 s on production without it, which
  outran the library's 20-second wait and answered the first visitor with a 500.
- **A deploy whose image is new still waits for its rollout.** Since 2026-11-03 neither deploy
  compiles the server when the registry or CI has its image (`scripts/server-image.sh`), and a
  promotion of a commit staging already ran pushes nothing. The registry keeps the newest ten tags
  (and whatever a site runs), so a Worker rolled back further than that finds no image: promote a
  revert instead.
- **No built file may reach Cloudflare Workers' 25 MiB cap on one asset.** `wrangler deploy` stops
  at the first one ("Asset too large"), as staging's deploys did on 2026-11-05, when the engine's
  module reached 25.5 MiB. The module now ships brotli-compressed (about 2.5 MiB, #3183), and
  `apps/web/scripts/check-assets.mjs` refuses any file at or over `ASSET_REFUSED_BYTES` (a MiB under
  the cap) and any uncompressed `.wasm`: before both deploys (`check-production-bundle.mjs`) and on
  every pull request the web's jobs run on (`src/net/check-assets.test.ts`, over CI's built client).
- **Containers are in beta** on Cloudflare: limits and behaviour can change; read their changelog
  when something surprises you.

## 8. Production's own database

Each site has a Supabase project of its own, both in the jlore-studios organization, in `us-east-2`
(Ohio) beside the containers:

| | Staging | Production |
| --- | --- | --- |
| Project | JackiOh-Staging, `exmjdaswedxhnzmpzqrq`: the original project, which production used until the move | JackiOh-Production, `fuzpvmjdejvbjcarypyi`, made on 2026-11-01 |
| Named in | `apps/web/.env.staging`, `wrangler.jsonc` `env.staging`, `infra/supabase.json` | `apps/web/.env.production`, `wrangler.jsonc`'s top level, `infra/supabase.json` |
| Card statistics | the development lane's (`gather-production.yml`, each finished day as it closes through `STATS_IMPORT_DATABASE_URL`, R5363000, R5664000) and staging's own games | the same development lane's, filed the same way through `PRODUCTION_STATS_IMPORT_DATABASE_URL`, and players' games (R1933001) |
| Read by | no job since #8149 moved it to AWS Amplify | no job since #8149 moved it to AWS Amplify; `winrates-refresh.yml` reads the development games' files it serves |

`apps/web/src/net/env-production.test.ts` fails when the two builds name one project, or when a
build's project is not its own server's `SUPABASE_URL`.

A job that reads a site's database or its statistics files runs that site's own build (#6017), since `main`'s asks for
whatever `main`'s newest migration made and a database has it only once its site is deployed:
`winrates-refresh.yml` builds `jackioh-server stats-cards` from `_production` (the refresh itself
reads only that step's JSON, so it stays `main`'s), and `gather-production.yml` files each database
with the server and the `training/file-*.sh` scripts of `_staging` or `_production`. A scheduled day
on which the win rates were not refreshed counts however its run ended, failed or stopped early
(a refresh pull request still open): two in a row open "Win rates: the
refresh has stalled" for a person (`human`, assigned to `HUMAN_ALERT_ASSIGNEES`), once.
`bot/go/tests/sitebuild_test.go` holds both.

**The development games' statistics files** (#8150, R8150000 to R8150005). To take gather's games off a
site's database, once that site's branch (`_staging`, or `_production` after a promotion) has #8150's
build:

1. Actions -> gather filing -> Run workflow, with `seed` set to the site. Its `file` job writes the
   database's development totals to a new directory with that site's `stats-seed` (it refuses a site
   whose `_stats-<site>` holds files already), files the finished days into it, and its `stats` job
   force-pushes `_stats-<site>`. From then on every filing folds that site's days into its files.
2. Deploy the site (deploy-staging.yml, or promote-production.yml). The deploy copies `_stats-<site>`
   into the site's files at `/stats/dev/` and passes `DEV_TOTALS_URL` to its server, which then reads
   the development games from them and the live games from its database, fetching them with no
   sign-in: staging's Access lets `/stats/dev/` through (R8150006, `infra/cloudflare.json`), and the
   deploy fails by name when the files' stamp does not answer so. The files are as fresh as
   the site's last deploy; `wrangler.jsonc` keeps `DEV_TOTALS_URL` empty, which sends nothing, so a
   site with no branch reads its database whole.
3. Once both sites read their files, migration 0122 deletes the databases' development rows and
   batches (R8150005; a person merges it, since it deletes data). Staging seeded and served its files
   on 2026-12-19 at 12:13 UTC, production at 17:58 UTC. After it, a seed finds nothing to write, so a
   lost `_stats-<site>` starts that site's development statistics again from nothing.

**Setting up JackiOh-Production** (done on 2026-11-03): Authentication as
`docs/architecture.md` §10 steps 1 and 2 say (email confirmations, SMTP, the email templates, MFA,
and each OAuth provider wanted, whose callback is now this project's); the Site URL and Redirect URLs
are `infra/supabase.json`'s. Settings live per project, so none comes over with the data. Actions ->
cutover, step `production-auth` (the repository secret `SUPABASE_ACCESS_TOKEN`, a personal access
token), copies staging's to production, first with `dry_run` to list the changes. What the API does
not hand back, SMTP's password and each provider's client secret among them, it leaves out whole and
names in the run's warnings: those are set by hand. The project's two statistics logins, `stats_importer` and `stats_reader` (read-only), came over
from staging; Actions -> cutover, step `stats-logins`, gives each a password of its own and prints
their addresses sealed to a key a person holds, who opens them into `PRODUCTION_STATS_IMPORT_DATABASE_URL`
and `STATS_DATABASE_URL` (done on 2026-11-03).

**Email.** Both projects send their sign-in mail (confirmations, password resets, invites) through
Resend, from `JackiOh <no-reply@jackioh.com>`, at most 30 an hour each: Supabase's own mailer reaches
only the project's team, two an hour. Resend's records in the jackioh.com zone, and a DMARC policy
that only reports, are `infra/cloudflare.json`'s. Actions -> cutover, step `email` (the repository
secrets `RESEND_API_KEY`, a Full access key, and `SUPABASE_ACCESS_TOKEN`) sets both projects' SMTP to
a sending-only key it makes for the domain, and deletes the one before: run it again to rotate the
key. Resend's free plan sends 100 a day, of which the daily games' player mail takes at most 50
(`DAILY_PLAYER_EMAILS_PER_DAY`, `crates/server/README.md`, Daily games); its dashboard (Emails) shows each one sent and bounced.

**Production's figures count the development games too** (R1933001, the owner's decision of
2026-11-03, which replaced R1933000's live games alone). §9.11's publication gate pads a patch's
public figures with development games until it has `PUBLIC_STATS_MIN_LIVE_GAMES` live games, and with
fewer than 100 players online at once a patch seldom gets there before the next ships. Production's data, copied from staging on 2026-11-03, left
the development rows behind (R1933000 was in force); Actions -> cutover, step `dev-stats`, then
replaced production's development rows with staging's, and the development lanes have filed into
both since: staging's as they play, and since 2026-11-28 production's once a day, a gather run to a
batch (R5335000). Run `dev-stats` again whenever the two may have drifted, such as after an import that
reached staging's and failed on production's and was not rerun.
