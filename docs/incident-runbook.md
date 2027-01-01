# Incident runbook

What to do when something has gone wrong with players' accounts, their data or the site's secrets: who
decides, the first hour, how to put the site in a safe state, how to rotate each key, how to ban an
account, what evidence to keep, and the GDPR breach notice. Issue #2629 section 6 asked for it;
[threat-model.md](threat-model.md) says what each part is exposed to. For an outage with no security side
(a deploy that broke the site, a server that will not start), [deploy-cloudflare.md](deploy-cloudflare.md)
section 5 is the runbook and this one is not needed.

Every step here is one the repository's docs already support, with where they say so. Where a step does
not exist yet, this page says it is missing rather than describing one.

## Who decides

The two owners, @jgoetzmann and @MaxGoetzmann: the people `.github/CODEOWNERS` names and
`HUMAN_ALERT_ASSIGNEES` assigns every alert issue to (`infra/github.json`). Nobody else, and no bot.

- Either owner may pull any lever in [Put the site in a safe state](#put-the-site-in-a-safe-state) alone,
  and tells the other at once.
- Notifying the supervisory authority or players is the owners' decision together. If the other owner
  cannot be reached in time for the 72 hours, the one present decides and records why.
- Never hand an incident to the night bot or Squishy: no `bot:build` or `squishy:build` label on anything
  about it. Their work is public, and they run with tokens an incident may itself concern.

## Severity

The repository has no severity scale of its own; this is it.

| Level | What it is | Examples | Where it is worked |
| --- | --- | --- | --- |
| SEV1 | Personal data or a production secret is exposed or likely exposed, or someone can act as players or as the server | A leaked `SUPABASE_SECRET_KEY`, `DATABASE_URL` or `SUPABASE_JWT_SECRET`; a route that returns other players' rows; accounts taken over in numbers | A private security advisory; both owners now |
| SEV2 | A flaw that could become SEV1 with no sign it was used, or harm to a few players | A reported vulnerability; one account taken over; harassment through chat | A private security advisory |
| SEV3 | A protection is weakened, no player harmed | An expired token (`docs/repository-secrets.md`, When `BOT_GITHUB_TOKEN` is refused); a noisy alert | A normal issue labelled `human` |

The repository is public. An alert issue names only the event, site, build and time, by design
(`crates/server/README.md`, Alerts). Keep it that way: no SEV1 or SEV2 detail goes into an issue, a pull
request title or a commit message until it is fixed. Work it in a draft security advisory (the repository's
Security tab, Advisories), the same private place `SECURITY.md` asks reporters to use.

## The first hour

1. **Start the record.** Open a draft security advisory. Write down when and how the incident became
   known: for a personal-data breach, that moment starts the GDPR clock (below). Add every later step with
   its time.
2. **Tell the other owner**, and agree who leads.
3. **Keep the evidence** before anything purges or rotates it ([Evidence](#evidence)).
4. **Contain.** Pick the least lever that stops the harm ([Put the site in a safe state](#put-the-site-in-a-safe-state)),
   and rotate any secret that may have left its place ([Rotating each key](#rotating-each-key)). A key you
   suspect is a key you rotate.
5. **Decide whether personal data was involved.** If it was or may have been, the breach notice applies;
   decide within the 72 hours whether to notify, and record the reason either way.
6. **Hold deploys you did not plan.** Nobody `/promote`s anything but the fix while the incident is open
   (`docs/deploy-cloudflare.md` §2.1).

## Put the site in a safe state

From the least to the most. None of these deletes anything.

| Lever | What it does | How |
| --- | --- | --- |
| Ban an account | Its next request answers `account_banned`, chat included, and its `/ws/match` upgrade is refused; a match already running plays on and the reaper owns it | `moderate ban <profile-id>` ([Banning an account](#banning-an-account)) |
| Pause new accounts | No account becomes active; no session and no active player is touched, and the person is told that sign-ups are paused (R10423003) | `moderate new-accounts off`; `on` to resume |
| End one player's sessions | A password reset ends a session, and the server stops honoring its tokens within `AUTH_SESSION_LIVE_CACHE_SECONDS` (30 s) (R194) | The player resets their password. The repo has no command that ends another account's sessions |
| Stop production taking new commits | Production moves only when a person promotes, so agree that nobody does until the fix is on `main`. A deploy that rolled back holds promotions by itself | Say so on the production issue. To make it certain, disable `promote-production.yml` (`docs/deploy-cloudflare.md` §5, Roll back) and enable it again when the incident closes |
| Roll production back | Puts an earlier build live | Workers & Pages -> `jackioh` -> Deployments -> Rollback, checking that it took the container's image back too; or revert on `main` and promote it as a hotfix, with `/skip-super <why>` if it cannot wait (`docs/deploy-cloudflare.md` §5) |
| Ship a fix now | Puts the fix live the same day | Merge it, wait for its CI on `main`, run promote staging, then `/promote` (`docs/deploy-cloudflare.md` §5, Ship now) |
| Cut the server off from its database | The server can open no new database connection, and once it restarts it does not start at all: every `/api` and `/ws` request fails while the static pages still load. The Worker opens `server.unreachable` and emails `ALERT_EMAILS` (`apps/edge/README.md`) | Change the database password in Supabase, then redeploy so the running container restarts; its `release` fails and exits (`docs/deploy-cloudflare.md` §5, The server will not start). Restore by putting the new `DATABASE_URL` on the Worker and redeploying. Crude, and the only way the repo's docs show to stop the server |

**Missing:** there is no maintenance switch that answers players with a notice, and nothing in the repo
closes `jackioh.com` itself. Staging's Cloudflare Access application (`infra/cloudflare.json`) is the
pattern a closed site would follow; production has none. Writing one down, or adding a switch, is a
follow-up of #2629.

## Rotating each key

General rules, from `docs/deploy-cloudflare.md` §4 and §5:

- A Worker secret is set with `pnpm exec wrangler secret put <NAME> --config ../../wrangler.jsonc --env=""`
  from `apps/edge` (`--env staging` for staging). A secret cannot be read back. It reaches the container only
  when it starts, so redeploy after: Run workflow on **deploy staging**, or **promote production** with
  **redeploy** ticked.
- A repository secret is replaced in Settings -> Secrets and variables -> Actions; its value cannot be read
  back either (`docs/repository-secrets.md`).
- Put the new value in place before revoking the old one, unless the old one is known to be in someone
  else's hands: then revoke first and accept the outage.

| Secret | Where it lives | How to rotate | What breaks while it changes |
| --- | --- | --- | --- |
| `ENGINE_SECRET_KEY` | Each Worker, a different value each; one offline copy (`docs/deploy-cloudflare.md` §4) | Set the new key as `ENGINE_SECRET_KEY` and the old as `ENGINE_SECRET_KEYS_OLD` in one deploy; the next boot re-seals everything; a later deploy drops the old (R5717001), but not while `public.kept_bans` has a row with an `until` less than `BAN_KEPT_DAYS` after the change, since a kept ban is found only under the key it was made with (R10222009) | Nothing, done that way. Without either key no live game resumes and no replay opens, and the server will not start (R5717002). Dropping the old one too early lets banned players who deleted their account back in, and nothing says so |
| `SUPABASE_SECRET_KEY` | Each Worker; production's also as the repository secret `PRODUCTION_SUPABASE_SECRET_KEY` (`cutover.yml`) | A new key from the project's Project Settings -> API Keys (`docs/deploy-cloudflare.md` §4), on the Worker, redeploy, then revoke the old (Rotation on a leak, below) | Until the redeploy: the server's calls to Supabase Auth (session checks, the username sign-in, account deletion). Bypasses every RLS policy while leaked |
| `DATABASE_URL` (the database password) | Each Worker; production's owner URI and password also as `PRODUCTION_DATABASE_URL` and `PRODUCTION_DB_PASSWORD` | Reset the password in Supabase, put the new session pooler URI on the Worker (Connect -> Session pooler), redeploy, update the two repository secrets (Rotation on a leak, below) | The server, from the change to the redeploy. The statistics logins are separate roles and keep working |
| `STATS_DATABASE_URL`, `STATS_IMPORT_DATABASE_URL`, `PRODUCTION_STATS_IMPORT_DATABASE_URL` | Repository secrets | Actions -> cutover, step `stats-logins`, gives both roles new passwords (`docs/deploy-cloudflare.md` §5 and §8) | The win-rate refresh, the daily filing and `db-size` until the secrets are replaced |
| `SUPABASE_JWT_SECRET` | Each Worker | A new secret from the project's Project Settings -> JWT Keys, on the Worker, redeploy (`docs/deploy-cloudflare.md` §4) | Tokens signed under the old secret fail at the server; a client renews once (R194). Until the redeploy the server refuses the newly signed ones. Whoever holds it can sign in as anyone |
| The project's signing keys | Supabase; the server reads `SUPABASE_JWKS_URL` | Rotate in Supabase. The server refetches on an unknown key at most once per `JWKS_COOLDOWN_MS` and keeps the last good set up to `JWKS_STALE_MAX_MS` (R1144000) | Nothing on the Worker |
| `CODE_PEPPER` | Both Workers, the same value; a readable copy as the repository secret `CODE_PEPPER` | A new value (`openssl rand -base64 48`, `docs/architecture.md` §10 step 3) on both Workers and the repository secret, then redeploy both. **There is no old-pepper list**, so nothing carries over | The per-address counts start over, and `invite-clusters` tells the addresses before it from those after; a spend retried with a key from the last `IDEMPOTENCY_KEY_TTL_HOURS` is refused 422 instead of replayed |
| `CREATE_ISSUES_TOKEN` | Each Worker (read by the server and the Worker) | A fine-grained token on this repository with Issues read and write, from an account the night bot trusts (`crates/server/README.md`, A match its log does not reproduce), then redeploy. Revoke the old at GitHub | Alert issues and bug reports until the redeploy; the boot logs `bug.reports.refused` while it is wrong |
| `TURNSTILE_SECRET_KEY` | Each Worker | Rotate the widget's secret in Cloudflare -> Turnstile, `wrangler secret put` the new one, redeploy (R10423001, R10417002). To stop new accounts at once instead, `moderate new-accounts off`, and guests, set `GUEST_PLAY` to `off` | New accounts and device accounts, from the old secret's end to the redeploy; the log says `turnstile.unanswered`, or `sign_up.closed` at boot when a key is missing. Those already made keep working. Whoever holds it can only check tokens |
| `ALERT_RESEND_API_KEY`, `PLAYER_RESEND_API_KEY` | Each Worker | A new sending-only key for jackioh.com in Resend, `wrangler secret put`, redeploy, delete the old (`docs/deploy-cloudflare.md` §3) | Alert emails, or the daily games' emails |
| The sign-in mail's SMTP key | Each Supabase project | Actions -> cutover, step `email`: makes a new sending key and deletes the one before (`docs/deploy-cloudflare.md` §8) | Sign-in mail for the seconds between |
| `RESEND_API_KEY` | Repository secret (Full access) | A new key in Resend, replace the secret | `cutover`'s `email` step only |
| `VAPID_PRIVATE_KEY`, `VAPID_PUBLIC_KEY` | Each Worker, one pair each | A new pair (`docs/deploy-cloudflare.md` §3), both secrets, redeploy | Every device's push subscription; each player turns push on again |
| `CLOUDFLARE_API_TOKEN` (deploys) | Repository secret | My Profile -> API Tokens, from the Edit Cloudflare Workers template plus Containers (`docs/deploy-cloudflare.md` §4); replace the secret; delete the old token | Both deploy jobs |
| The access a session applies `infra/`'s records with | The owner's Cloudflare and Supabase accounts connected to the session, never a file (`infra/README.md`, Changing a setting) | Disconnect the account, then connect it again | Applying `infra/` only |
| `SUPABASE_ACCESS_TOKEN` (repository secret) | Repository secret, for `cutover.yml` | Account -> Access Tokens; replace; revoke the old. It reaches the whole Supabase account | `cutover` only |
| `CLOUDFLARE_BILLING_TOKEN`, `CLOUDFLARE_ANALYTICS_TOKEN` | Repository secrets | Custom tokens with the permissions `docs/repository-secrets.md` lists | `cf-spend` |
| `CF_ACCESS_CLIENT_ID`, `CF_ACCESS_CLIENT_SECRET` | Repository secrets; the token in Zero Trust, made 2026-11-02 for a year | A new service token in Zero Trust, the pair into both secrets, then revoke the old. Staging's policy admits any valid service token (`infra/cloudflare.json`), so Terraform needs no change | staging's deploy check, `cutover` and `zap-baseline` |
| `BOT_GITHUB_TOKEN` | Repository secret | `docs/repository-secrets.md`, When `BOT_GITHUB_TOKEN` is refused, steps 1 to 5 | Promotions, the spec fold, releases, the bots |
| `SQUISHY_GITHUB_TOKEN`, `CLAUDE_CODE_OAUTH_TOKEN*`, `CODEX_AUTH_JSON`, `MUSE_*` | Repository secrets | `bot/README.md`, Setting it up and Setting up each subscription | The bots |
| OAuth providers' client secrets | Each Supabase project only, never this repository (`docs/architecture.md` §10 step 2) | A new secret at the provider, pasted into the project's provider settings | Sign-in with that provider for the seconds between |
| `DEV_PROFILE_IDS` | Each Worker | Remove the account's id and redeploy (`docs/deploy-cloudflare.md` §5, A dev account) | That account's dev tools |

After a rotation, check the site as `docs/deploy-cloudflare.md` §4 (Checking a site) says, and record in the
advisory what was rotated and when.

### When to rotate

No key here rotates on a calendar (#2629 §4, kept as it was: the owners named no period). Each rotates:

- on a suspected leak: in a log, an issue, a commit, a screenshot, or on a machine that was lost or shared;
- when someone who held it leaves the team, or a bot's or a service's access to it ends;
- when its host says to (a provider's breach notice), or its own expiry comes (the Access service token,
  made for a year on 2026-11-02).

`SUPABASE_SECRET_KEY`, `SUPABASE_JWT_SECRET` and the database password end with the move off Supabase
(#8149): the server reaches Amplify's database with an hourly token from its AWS credentials, which then
join this table.

### Rotation on a leak

For `CODE_PEPPER`, `SUPABASE_SECRET_KEY` and the database password, in this order, staging's project and
Worker first when only production's leaked is not known:

1. **Open the private advisory** (The first hour) and say which key, where it was seen and since when.
2. **Cut the old one off.** A leaked key is in someone else's hands, so revoke first and take the outage:
   - `SUPABASE_SECRET_KEY`: in the project, Project Settings -> API Keys, create a secret key, then
     delete the leaked one. The server's calls to Supabase Auth fail until step 3.
   - The database password: the project's Database settings, Reset database password. The server
     stops reaching its database until step 3; the statistics logins are other roles and keep working.
   - `CODE_PEPPER`: nothing to revoke, since it is only a pepper; go to step 3.
3. **Set the new value** on the Worker (`wrangler secret put`, above): the new secret key as
   `SUPABASE_SECRET_KEY`; the session pooler URI with the new password (Connect -> Session pooler) as
   `DATABASE_URL`; a new `openssl rand -base64 48` as `CODE_PEPPER` on both Workers. Then redeploy.
4. **Replace the repository copies**: `PRODUCTION_SUPABASE_SECRET_KEY`, `PRODUCTION_DATABASE_URL` and
   `PRODUCTION_DB_PASSWORD`, or `CODE_PEPPER` (`docs/repository-secrets.md`).
5. **Check the site** (`docs/deploy-cloudflare.md` §4, Checking a site), then look for what the key was
   used for while it was out: the project's Auth and database logs (`SUPABASE_SECRET_KEY` and the password
   bypass every RLS policy), and the Audit tab's `admin_actions` rows. What it reached decides the
   breach notice (The GDPR breach notice).

## Banning an account

`jackioh-server moderate` reads the same environment as the server (`crates/server/README.md`,
Environment), so it runs from a checkout with production's settings in the shell:

```
cargo run --release -p jackioh-server -- moderate ban <profile-id>
cargo run --release -p jackioh-server -- moderate unban <profile-id>
cargo run --release -p jackioh-server -- moderate new-accounts off
cargo run --release -p jackioh-server -- moderate chat-reports
```

- The profile id is the account secret ID `/account` shows, or the one `chat-reports` prints for a report.
- A ban is idempotent and lands at once; `unban` restores it (`crates/server/src/cli/moderate.rs`).
- An `unban` also forgets the kept ban the player was found by (R10222009). If they were found only by an address that
  used to be somebody else's, that frees the other person too: ban them again if they come back.
- Every lever that changes something writes an `admin_actions` row, read in the database
  (migration 0096, `crates/server/tests/sql/58_moderation_audit.sql`). Name the ban in the advisory
  too.
- A ban does not end the account's Supabase sessions or stop a match it is playing; the reaper ends it.
- Chat reports: `docs/compliance.md` §6. An account found to be under the minimum age: §2 of the same doc.

**Who runs it** (#2629 §4, as it stands: the owners named no one else). Only the two owners (Who decides) hold
production's `DATABASE_URL` and `SUPABASE_SECRET_KEY`, so only they run `moderate` against production. They
set the two in the shell for the one command, from the project's dashboard, and never write them to a file
or a shell history (a leading space, or `read -s`). Anyone else asks an owner.

## Evidence

Copy what you need before it is purged or rotated, into the advisory or a private place, never an issue.

| Source | Where | Kept for |
| --- | --- | --- |
| The server's and the Worker's logs | Workers & Pages -> the Worker -> Logs (`observability` in `wrangler.jsonc`) | Cloudflare's own retention, which the repo does not record: export the window on day one |
| Alert details | The alert emails to `ALERT_EMAILS`, which carry every field the issue leaves out (`crates/server/README.md`, Alerts) | The mailbox |
| Admin and moderation actions | `admin_actions`, in the database | For good: a trigger refuses every update and delete (migration 0080), and a deleted account's rows stay with the actor forgotten |
| Chat messages and reports | `moderate chat-reports` | `CHAT_RETENTION_DAYS` (30) after the message |
| Match logs | `match_actions` | `MATCH_ACTION_RETENTION_DAYS` (90) |
| Puzzle attempts' moves | `puzzle_attempts.log`, `battlegrounds_puzzle_attempts.log` | `PUZZLE_LOG_RETENTION_DAYS` (90), then emptied; the attempt's row stays |
| Accounts made active (hashed addresses) | `account_activations` | `ACTIVATION_RETENTION_DAYS` (30) |
| Sign-in and database logs | The Supabase project's dashboard | Supabase's own retention, not recorded in the repo |
| Sent and bounced mail | Resend's dashboard, Emails (`docs/deploy-cloudflare.md` §8) | Resend's own retention |
| Deploys and workflow runs | Actions, each run's log; Workers & Pages -> Deployments | GitHub's and Cloudflare's |
| Traffic by host, path, status and country | Cloudflare's dashboard, the zone's Analytics | Cloudflare's analytics window |
| The database as a whole | Database -> Backups, seven daily backups (`docs/deploy-cloudflare.md` §5) | Seven days |

Evidence about players is personal data. Keep it only as long as the incident needs it.

## The GDPR breach notice

A personal data breach is a breach of security that leads to the accidental or unlawful destruction, loss,
alteration, unauthorised disclosure of, or access to, personal data (GDPR Article 4(12)). What JackiOh
holds is the list on the Privacy Policy (`apps/web/src/routes/privacy.tsx`, What we collect): email,
username, age confirmation, decks, cards, matches and play, friends, chats, shared replays, IP address and
browser, notification settings and push subscriptions.

**To the supervisory authority (Article 33).** Notify without undue delay and, where feasible, within
72 hours of becoming aware of the breach, unless it is unlikely to result in a risk to people's rights and
freedoms. A later notice gives the reasons for the delay. The notice may come in phases as facts arrive.
It describes:

- the nature of the breach, with the categories and approximate number of people and of records concerned;
- a contact point for more information;
- its likely consequences;
- the measures taken or proposed, including those to limit its effects.

**To affected players (Article 34).** When the breach is likely to result in a high risk to them, tell them
without undue delay, in clear and plain language, with the last three points above. This is not required
when the data was unintelligible to whoever reached it (as a game's seed sealed under `ENGINE_SECRET_KEY`
is, R5717000), when later measures mean the high risk is no longer likely, or, if telling each would take
disproportionate effort, when a public notice reaches them as effectively.

**Our processors** (Cloudflare, Supabase, Resend: "our hosting and sign-in providers" on the Privacy Policy)
must tell us of a breach on their side without undue delay. The clock for our notice starts when we become
aware, whether from them, from a report under `SECURITY.md`, or from an alert.

**Record every breach (Article 33(5)),** notified or not: the facts, its effects and what was done, in the
advisory, with when the owners became aware, what they decided about notifying, and why.

**Missing, to settle before launch:**

- Which supervisory authority is competent. The Privacy Policy names the contact address and "a small team
  of developers" and no authority or representative.
- How to reach every player. The site sends at most `DAILY_PLAYER_EMAILS_PER_DAY` (50) player emails a UTC
  day on Resend's free plan of 100 (`docs/deploy-cloudflare.md` §3), so it cannot email all players at once.
  An entry in `crates/server/news.json`, by pull request, is the only broadcast in the repo.
- Supabase's and Cloudflare's log retention, to know what can still be read back.

## After the incident

1. **The fix lands with its check** (CLAUDE.md rule 15): the test, lint or scan that fails on the mistake,
   in the same pull request: a scan in `crates/scans/tests/acceptance.rs`, a ban in a `clippy.toml` or
   `eslint.config.js`, a route's test in `crates/server/tests/api/`, an invariant in
   `crates/server/tests/sql/`. A sentence of Markdown alone is not a fix. A decision the spec did not make
   gets a ruling and its proving test (rule 3).
2. **Put back what was switched off**: re-enable `promote-production.yml`, resume new accounts, and anything
   else rule 13 covers.
3. **Update [threat-model.md](threat-model.md)**: the threat, its new mitigation, and any gap it showed.
4. **Close the advisory.** For a reported vulnerability, publish it once fixed and credit the reporter if
   they want it (`SECURITY.md`). Then, and only then, the public issue or pull request may say what happened.
5. **Write down what was slow or missing** in this runbook, and fix it in the same way.
