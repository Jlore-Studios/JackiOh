# Threat model

What an attacker could want from JackiOh, where they could reach for it, what already stops them and what
does not yet. Issue #2629 section 6 asked for it, with [incident-runbook.md](incident-runbook.md) beside it.
Every mitigation names the file or ruling that holds it; a gap names the open item that tracks it. When a
change adds a route, a secret, a table or a host, it updates the section it touches in the same pull request.

The spec is the authority on the rules this doc quotes: SPEC §9.1 (`spec/09-architecture/9.1-trust-model.md`)
for who owns what, and §9.8 (`spec/09-architecture/9.8-abuse-surface.md`) for the abuse vectors and their
mitigations. `docs/architecture.md` §3 holds the trust boundaries and the RLS matrix. This doc does not
restate them; it ties them to the assets and adds what they leave out: the hosting, the operators and CI.

## Scope

In scope: sign-in, the match server, chat and the social features, the economy, the site Worker and its
hosts, the operator tools, CI and the supply chain, and the data at rest. This is the same ground as
`SECURITY.md`, which also lists what is out of scope for outside reports (denial of service by volume,
social engineering, flaws in Cloudflare, Supabase, GitHub or Google themselves).

**Custom cards are out of scope: they no longer exist.** They were removed from the game in #2956 and
#3095; migration `0082_drop_custom_cards.sql` dropped their table, its policy and both write paths, and
`crates/server/tests/sql/48_drop_custom_cards.sql` fails if any of them comes back. `/api/custom-cards` now
answers as an unknown route (`crates/server/README.md`, "Custom cards are gone"). The Luau start of the
Roblox port and the C module it sat on were removed separately in #6052 (`docs/v0.3.0/SURFACE.md` §10.5),
and there is no `crates/luau`. So #2629 section 4's item to fuzz the custom-card Luau sandbox has nothing
left to test. A future custom-card or scripting feature needs its own section here before it ships.

## The parts and the boundaries between them

| Part | Where | Holds or decides |
| --- | --- | --- |
| Browser client | `apps/web` | Sends intent and renders `viewFor`, enforces no rule (CLAUDE.md rule 7); keeps a session per tab in `sessionStorage` (`apps/web/src/net/session.ts`, R632) |
| Site Worker | `apps/edge`, `wrangler.jsonc` | Static files; hands `/api/*` and `/ws/*` to one container, only for a route the server answers (R6003000) |
| Game server | `crates/server`, one container per site | Every rule, every grant, every match; the only writer of the database (`service_role` / `postgres`) |
| Supabase Auth and Postgres | one project per site (`docs/deploy-cloudflare.md` §8) | Passwords, sessions, provider links; every table, with RLS |
| Resend | `docs/deploy-cloudflare.md` §8 | Sign-in mail, alert mail, daily-game mail |
| GitHub | this repository, its Actions and secrets | The code, CI, the deploys, the bots' tokens |

`docs/architecture.md` §3 lists five boundaries (browser to Supabase Auth, browser to the Data API,
browser to the server's HTTP, browser to the server's sockets, server to Postgres). This doc adds four:
the internet to the Worker, an operator to production (the CLI and the dashboard), GitHub Actions to the
hosts (the deploy and setup tokens), and the night bot and Squishy to the repository.

## 1. Sign-in

**Assets.** A player's account and session; the provider secrets that mint sessions
(`SUPABASE_JWT_SECRET`, the project's signing keys, `SUPABASE_SECRET_KEY`); the OAuth client secrets.

**Boundaries.** Browser to Supabase Auth (credentials); browser to the server (a bearer token on HTTP, a
subprotocol on sockets).

| Threat | Mitigation that exists | Gap |
| --- | --- | --- |
| A forged or altered token | `auth.rs` checks HS256 with `SUPABASE_JWT_SECRET`, or ES256/RS256 against the project's key set, and requires `iss` `${SUPABASE_URL}/auth/v1`, `aud` `authenticated` and `exp` (`verify_options`); a token it cannot check locally is refused unless it is a legacy HS256 token with no secret set | none known |
| Claiming another player's id | The profile id is the verified `sub`, never a request field (`docs/architecture.md` §3, boundary 3) | none known |
| A stolen session used after sign-out or a password reset | Sign-out revokes at the provider; the server asks the provider about the session and stops honoring an ended one within `AUTH_SESSION_LIVE_CACHE_SECONDS` (30 s) (R194, R3209000); on Amplify every token is checked that way, as none carries a signature we trust (R9324000); refresh tokens rotate (`refresh_token_rotation_enabled`, `infra/supabase.json`) | Sign-out is `scope=local` (`apps/web/src/net/auth.ts`): there is no "sign out everywhere" (#2629 §2) |
| A token leaked through a URL or a log | A socket's token travels as a subprotocol, not in the address (R1379000); no log line holds a request's query (`crates/server/README.md`, Conventions); no password is copied anywhere in the server, and a source scan fails on one (R5715000) | A socket upgrade's `?token=` is never read (R1379000, #7257), but Cloudflare's Workers Logs keep any request's full address, query included, for 7 days, so a client that still puts a token there leaks it to them |
| Open redirect or a code minted for another browser | Redirect URLs are exactly each site's `/login` (`infra/supabase.json`); `authRedirectUrl()` is always `<origin>/login`; every emailed link and provider sign-in is PKCE (R323, R666) | #2629 §1's hand tests once Google is live, and the Google console review |
| Account takeover by OAuth linking | Automatic linking only on a provider-verified address; Roblox asks no `email` scope (#4002); Microsoft stays off (`docs/architecture.md` §10 step 2) | The pre-account takeover check by hand before each provider goes live (§10 step 2, #2629 §1) |
| Password guessing | Supabase's limits; minimum length 12 and the breached-password check (`infra/supabase.json`); the username sign-in's per-name limit and per-address limit on refused sign-ins, and the caller's network sent to Supabase so its limit counts each caller (R1443, `crates/server/README.md`, Guessable values; IP address forwarding must be on in both projects) | No CAPTCHA at sign-in (a new account and a device account have one, R10423001, R10417002), carried to Better Auth's sign-in (#8149 part 4); Supabase's own rate limits (30 sign-ins per address in five minutes) and token lifetimes are in `infra/supabase.json` since 2026-12-18 |
| A stolen password on an account with two-step sign-in | A verified TOTP factor makes the server require `aal2`, read from the provider, not the token, and remembered through an outage (R665) | Supabase accepts a used code again for about 90 seconds (#4003, accepted in #4041) |
| A program signing up by the thousand | An account becomes active only with a confirmed address, the age check, the terms and a Turnstile token the server checks with Cloudflare itself, good once and from our own hostname only; no keys or no answer makes none (R10423000, R10423001); 100 an hour and 200 a day an address, counted in the database (R10423002); `moderate new-accounts off` (R10423003) | A solving service passes Turnstile, and throwaway addresses confirm; the address limits, `invite-clusters` and the switch are what is left then |
| A program making device accounts by the thousand (guest play, `GUEST_PLAY`, on for staging, off in production) | A Turnstile token the server checks with Cloudflare itself, good once and from our own hostname only, and no account without its yes (R10417002); 100 an hour an address, and 40 visitors in games at once (R10417003), 10 of them from one network (R10639000); one reaches only the routes on a named list (R10417001) and plays only Casual, private lobbies but Conquest's, co-op and 2v2 games, and unranked and custom Battlegrounds, which move no rating, pay it nothing and pay the people in a 1v1, co-op or 2v2 game with it practice's rates, or nothing for a game left early (R10418002, R10419000, R10421002, R9258004, R10637001, R10637003, R10640000); one unused for 30 days is deleted (R10417004); the switch | The hour's counts live in memory, so a restart clears them. A solving service passes Turnstile; the three limits and the switch are what is left then |
| A stolen device key | Sent in a header, or to the match, co-op and Battlegrounds sockets as a subprotocol (R10418003, R10421003, R10637002), never in an address, stored as a SHA-256 only and never logged (R10417000); it opens one guest with no email, no cards and no purchases | No way to revoke one but a ban or 30 days unused |
| A sign-in key leak (`SUPABASE_JWT_SECRET`) | A Worker secret only (`docs/deploy-cloudflare.md` §4) | Whoever holds it can sign in as anyone; rotated as [incident-runbook.md](incident-runbook.md) says (Rotating each key) |

## 2. The match server

**Assets.** The hidden state of every live game (library order, hands, face-down traps); the result and
rating it writes; the server's availability.

**Boundaries.** Browser to the server's sockets (`/ws/match`, `/ws/duos`, `/ws/battlegrounds`, `/ws/watch`); server to Postgres.

| Threat | Mitigation that exists | Gap |
| --- | --- | --- |
| An illegal play | `reduce` refuses it; client checks are UX only (§9.3, §9.8) | none known |
| Reading hidden state over the socket | Only `viewFor` crosses; the opponent's hand is a count, traps are face down (`docs/architecture.md` §3.1, §10.8); a Battlegrounds seat gets its own view and fight (R9256004) | none known |
| Reading hidden state from the database | `matches`, `match_actions` and the co-op tables have RLS and no read policy (§3.2); seeds and checkpoints are sealed with AES-256-GCM under `ENGINE_SECRET_KEY` (R5717000, `seal.rs`) | Backups taken before #5717 still hold seeds in the clear until they age out (`docs/deploy-cloudflare.md` §4) |
| Action flooding | `MATCH_ACTIONS_PER_SECOND` (5) per seat in the actor, `BG_ACTIONS_PER_SECOND` (10) in Battlegrounds (R9265002), and `API_REQUESTS_PER_MINUTE` (300) per account, which counts socket upgrades (R109, R2478000); malformed frames close the socket (R835002); hellos coalesce (R2686000, R2609000); refusals past a threshold alert (R835000, R1717000) | none known |
| Socket exhaustion | Per address `WS_MAX_HANDSHAKES_PER_ADDRESS` (64) before the token is checked and `WS_MAX_CONNECTIONS_PER_ADDRESS` (500) after, per account `WS_MAX_CONNECTIONS_PER_ACCOUNT` (10) (R9577000), pings and an idle timeout, a bounded outbox (R1441); `/ws/social` counted apart (R3214000) | none known |
| Starving live games with replay folds | `REPLAY_FOLDS_RUNNING_MAX` and a 429 past `REPLAY_FOLD_WAIT_MS` (R3500000) | none known |
| Stalling or abandoning | Server clock, disconnect grace, the hard ceiling and the reaper (§9.5) | none known |
| Taking the whole game down | Cloudflare's flood guard on `/api/` (`infra/cloudflare.json`) | One container is one point of failure (`docs/deploy-cloudflare.md` §7); volume attacks are out of scope (`SECURITY.md`) |
| A browser on another site driving a player's socket | The WebSocket `Origin` check against `PUBLIC_ORIGINS` (R162) | none known |

## 3. Chat and the social features

**Assets.** Private messages between friends, the friends list, presence, shared replays, push
subscriptions; a player's safety from harassment.

| Threat | Mitigation that exists | Gap |
| --- | --- | --- |
| Reading someone else's messages | RLS shows a row only to its sender and recipient (`chat_messages`, §3.2); every write is the server's | none known |
| Harassment and spam | Friends only; `CHAT_MESSAGES_PER_MINUTE` (20); `CHAT_MAX_CHARS` (500); the username filter masks words (`social/chat.rs`, R1433); report and block (§9.8) | Nothing alerts on a report; a person must run `moderate chat-reports` at least weekly (`docs/compliance.md` §6) |
| Friend-request spam and name probing | Exact names only, per-account and per-address hourly limits, an unknown name answered as a block (R4008001) | none known |
| Watching a player who did not agree | Friends only, own seat only, `SPECTATE_DELAY_MS` behind, unfriend or block ends it (R2615000) | none known |
| Script injection through a message or a name | React renders text; ESLint refuses a raw-HTML sink in the client and the Worker (`eslint.config.js`, #4016); the CSP allows scripts only from the origin and Google's one script (`apps/web/public/_headers`) | none known |
| Aiming pushes at an address of the attacker's choosing | Only an https endpoint at a known push service, keys checked, no redirect followed (§9.8) | none known |
| A message's text reaching a log or an issue | No log line carries a message's body or a report's reason (`social/chat.rs`) | Evidence of abuse is purged with its message after `CHAT_RETENTION_DAYS` (30) |

## 4. The economy

**Assets.** Jlore, packs, tokens, the collection, pity counters, quests, ratings.

| Threat | Mitigation that exists | Gap |
| --- | --- | --- |
| Writing your own holdings | No client write policy on any table (`docs/architecture.md` §3.2); `01_schema_invariants.sql` CHECK 5 (no write policy for `anon` or `authenticated`) and CHECK 6 (no client write privilege) fail on one | none known |
| Rewriting history | `collection_grants` and `match_actions` are append-only by trigger (CHECK 7, CHECK 11) | none known |
| A spend run twice by a retry | `Idempotency-Key` per account, body kept as an HMAC (R2124000, `economy/idempotency.rs`) | none known |
| Racing two spends | One economy request at a time per account (R1301003, R2378000) | none known |
| Farming | Every roll and grant is the server's; `JLORE_GAMES_DAILY_CAP` a day; a server game is paid from the server's own log, a practice game only once replayed (R1483000, §9.8) | Multi-accounting is watched for by IP-hash clusters only (§9.8; `cli/invite_clusters.rs`, over the addresses accounts became active from, R10423002) |
| A dev account granting itself | Dev tools need the account in `DEV_PROFILE_IDS`; every dev and admin action writes an `admin_actions` row (R3074000) | A dev account needs no authenticator app (R9324009), so a dev's stolen password reaches every dev and admin route on an account that has none |

## 5. The edge, the Worker and the hosts

**Assets.** The site's integrity (what code players run), the Workers' secrets, the dashboards' access.

| Threat | Mitigation that exists | Gap |
| --- | --- | --- |
| Tampered or injected script | Strict CSP, `X-Frame-Options: DENY`, HSTS, COOP and CORP on every file (`apps/web/public/_headers`, held by `cloudflare-config.test.ts`); the Worker's own `SECURITY_HEADERS` on what it answers; the server sends `nosniff` and no `Server` header (`crates/server/src/app.rs`) | HSTS has no `preload` (the domain was never submitted) |
| Probes waking or reaching the server | The Worker forwards only the server's own routes and answers probes 404 itself (R6003000, R6416000); `/readyz`, `/healthz`, `/daily-sweep` are not reachable from outside (`apps/edge/README.md`) | none known |
| Generic web attacks and floods | Cloudflare's managed free ruleset, a 200-per-10-seconds `/api/` rule and no guest account for a cloud server; Always Use HTTPS, TLS 1.2 minimum, DNSSEC, CAA (`infra/cloudflare.json`) | These attach to the jackioh.com zone; production also answers at `jackioh.<account>.workers.dev` (`wrangler.jsonc` `workers_dev: true`, for the deploy's live check), which no zone rule covers. Bot Fight Mode is off (`infra/README.md`) |
| Staging reached by a stranger | Cloudflare Access on `staging.jackioh.com`; no workers.dev address for it (`infra/cloudflare.json`) | Staging's deploy-check policy admits any valid service token in the account (`staging_service_tokens`) |
| A Worker secret in a client bundle or git | Never in `wrangler.jsonc` or the web build (`docs/deploy-cloudflare.md` §3); `env.rs`'s public and server-only lists are disjoint | none known |
| A test mode in production | `E2E=1` with `NODE_ENV=production` refuses to boot (`env.rs`); the Worker sets `NODE_ENV` (`apps/edge/src/routing.ts`) | none known |

## 6. The operator tools

**Assets.** The power to ban, to revoke codes, to read any seat of a live game, to set a rating, to post news.

| Threat | Mitigation that exists | Gap |
| --- | --- | --- |
| A dev acting unseen | Every admin route and each changing `moderate` lever writes `admin_actions` (migrations 0080 and 0096, `crates/server/tests/sql/58_moderation_audit.sql`), which a trigger keeps from update and delete | Nothing alerts on an admin action; the audit is read in the dashboard |
| Who may run the CLI against production | `moderate` and `seed-accounts` read the whole server environment (`crates/server/README.md`, Environment) | Only the two owners, in the shell for one command ([incident-runbook.md](incident-runbook.md), Banning an account); nothing enforces it but who holds the keys |

## 7. CI and the supply chain

**Assets.** The code on `main`, the deploy path to both sites, the repository's secrets
(`docs/repository-secrets.md`), the bots' tokens.

| Threat | Mitigation that exists | Gap |
| --- | --- | --- |
| A change reaching production unreviewed | Five required checks and the merge queue (`infra/github.json`); production deploys only a commit the daily super run passed (`docs/deploy-cloudflare.md` §2.2); CODEOWNERS asks the owners to review `infra/`, the migrations and the auth code | `enforce_admins = false` (`infra/github.json`); code-owner review is not required by branch protection (`.github/CODEOWNERS` header) |
| A fork's pull request reaching secrets | No workflow uses `pull_request_target` (`TestWorkflows_NoWorkflowUsesPullRequestTarget`, `infra/README.md`); a fork's run has a read-only token and no secrets; `ci.yml` defaults to `contents: read` | none known |
| A poisoned action or dependency | Third-party actions pinned to commit SHAs; Dependabot weekly for cargo, npm, gomod, actions and the Rust toolchain (`.github/dependabot.yml`); a weekly RustSec, pnpm and govulncheck audit that opens an issue (`.github/workflows/dependency-audit.yml`) | `actions/*` are on tags; the pnpm audit covers shipped packages only; secret scanning and push protection are repository settings that nothing in the repo records (#2629 §5); CodeQL scans `main` once a day, so its findings come after the merge (`.github/workflows/codeql.yml`, #9282); a new critical or high one opens an issue that links the alert and says nothing of the flaw (#9289), which the night bot fixes from the alert its `work` job alone reads (`bot/README.md`, Code scanning alerts; what its model writes in its own words is not scrubbed); an alert two separate reads of it find false, the second a strong model's when it is critical, is dismissed with no person asked (#10608), by a job that runs no model, writes to nothing but alerts and trusts only the verdict on the state branch, which whoever can write to the repository could forge and could then dismiss the alert anyway; two models that are wrong in the same way, or are both misled by the code they read, would dismiss a real one, which stays listed there as dismissed and can be reopened, while the alerts found by 2026-12-25 (the script's `CUTOFF`), those in test code and the lower severities stay in Security -> Code scanning alone |
| A stolen bot token | A refused `BOT_GITHUB_TOKEN` opens a `human` issue and has written steps (`docs/repository-secrets.md`); bots leave `forbidden_paths` alone and take `bot:build` only from trusted accounts (`crates/server/README.md`, A match its log does not reproduce) | `BOT_GITHUB_TOKEN` and `SQUISHY_GITHUB_TOKEN` are classic tokens with `public_repo` and `workflow` (#2629 §5 asks for fine-grained, expiring ones) |
| A setup token with wide reach | A session applies `infra/`'s records through the owner's connected accounts; no token sits in a file or output (`infra/README.md`, Changing a setting) | `SUPABASE_ACCESS_TOKEN` reaches the whole Supabase account and is also a repository secret for `cutover.yml` |

## 8. Data at rest

**Assets.** The personal data the Privacy Policy lists (`apps/web/src/routes/privacy.tsx`): email, username,
age confirmation, decks, cards, matches, play, friends, chats, shared replays, IP address and browser,
notification settings and push subscriptions.

| Threat | Mitigation that exists | Gap |
| --- | --- | --- |
| A player reading another's rows through the Data API | RLS on every public table (CHECK 1), each read policy shows only the player's own rows or the catalog (CHECK 30), no `SECURITY DEFINER` function in `public` (CHECK 4), no views (`docs/architecture.md` §3.2) | none known |
| A leaked `SUPABASE_SECRET_KEY` or `DATABASE_URL` | Server-only (`docs/architecture.md` §3, boundary 5) | Either bypasses every policy; rotated on a leak as [incident-runbook.md](incident-runbook.md) says (Rotation on a leak) |
| Addresses read from a dump | IP addresses are stored as HMACs under `CODE_PEPPER` (`api/crypto.rs`); game seeds sealed (R5717000) | No rotation path for `CODE_PEPPER`: there is no old-pepper list as `ENGINE_SECRET_KEYS_OLD` is for the engine key |
| Data kept too long | Hourly purge: chat 30 days, code attempts 30, match actions 90, telemetry 365, raw game records 7 (`crates/server/src/config.rs`) | Supabase's and Cloudflare's log retention are not recorded in the repo |
| Losing the data | Daily backups, seven kept, on the Pro plan (`docs/deploy-cloudflare.md` §5) | Point-in-time recovery is off (#3611): a restore loses up to a day |
| A player's right to a copy | Account deletion deletes the provider user as well (`DELETE /api/account`, `api/auth.rs`) | "Email us for a copy" has no tool behind it; the end-to-end test of both is open (#2629 §4) |

## Open items

Each is a gap from the tables above. The ones #2629 already lists are marked with its section.

- No "sign out everywhere", no CAPTCHA at sign-in and no session inactivity timeout, each carried to Better Auth's
  sign-in (#8149 part 4).
- `CODE_PEPPER` has no way to rotate without starting every per-address count over. The rotation steps and
  when to rotate are in [incident-runbook.md](incident-runbook.md), Rotating each key; who runs the admin
  CLI against production is in its Banning an account.
- Production answers at its workers.dev address outside the zone's WAF and flood rule.
- No dev or admin route asks for a two-step code; an account that set one up owes it at sign-in (R9324009).
- No alert on a chat report or an admin action.
- No maintenance switch: see the runbook's "Put the site in a safe state".
- No per-player data export.
- `enforce_admins = false`; bots' tokens are classic and broad; secret scanning and push protection
  not recorded in the repo (#2629 §5).
- Point-in-time recovery off (#3611); log retention of both providers unrecorded.
- An outside test before launch (#2629 §6): `.github/workflows/zap-baseline.yml` runs OWASP ZAP's baseline scan of staging
  by hand (#10426), passively and without signing in, so nobody has tested what a signed-in player can reach.
