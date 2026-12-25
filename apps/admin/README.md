# `@jackioh/admin`: the dev dashboard

The dev dashboard of issue #3074: one page, at its own hostname, where a dev account sees and changes
its own rating, reads every row of the leaderboard (bots included), finds a player by username and lists
their matches, lists the accounts whose bot token was disabled for conduct, posts and takes down news, reads the audit trail of every admin action, and uses everything the web's Dev tools panel offers
(`apps/web/src/routes/DevTools.tsx`). It is a separate Vite + React app with its own Cloudflare Worker;
the player site (`apps/web`) does not link to it.

## Three locks

Each is enough on its own to keep a player out; the last is the one that decides.

1. **Cloudflare Access on the hostname.** `admin.jackioh.com` and `admin-staging.jackioh.com` are behind
   an Access application whose policy lists the devs' emails, so nobody else gets as far as the page.
   `infra/cloudflare.json` owns both hostnames and their Access applications; this app's `wrangler.jsonc`
   names no route or custom domain, and has no `workers.dev` or preview address, either of which would
   be a way around Access. The site's Worker answers `/api/admin/*` only through its `Admin` entrypoint,
   which only this Worker's binding reaches, and 404 on its public hostnames (`apps/edge/README.md`), so
   Access stands in front of the API as well as the page. `/api/dev/*` is the exception: the web's Dev
   tools call it on the site, so there the other two locks hold it.
2. **The account's own sign-in**, against its Supabase project (`src/auth.ts`): email and password, or a
   code mailed to the address (so an account that signs in with Google alone can sign in here too), then
   the authenticator app's code when the account has one. On a strict server (`strict` in
   `GET /api/admin/me`, production's rules) the server requires the session to be `aal2`, so a dev
   account turns two-step sign-in on at `/account` on the site first.
3. **The server's own checks on every route**: the bearer token, the account in `DEV_PROFILE_IDS`, and on
   a strict server the session's `aal2`. A 403 here shows the server's message and Sign out, nothing else.

**The one exception** (#6022): `GET /api/admin/awake` never reaches the server, since asking a sleeping
server whether it is awake must not wake it; the site Worker's `Server` object answers it
(`apps/edge/README.md`). The third lock cannot run on it, so this dashboard's Worker checks the first
itself before it forwards that route (`worker/access.ts`): the `Cf-Access-Jwt-Assertion` token's RS256
signature against the team's keys (`https://jlorestudios.cloudflareaccess.com/cdn-cgi/access/certs`, held a
few minutes: `ACCESS_CERTS_TTL_SECONDS`), its issuer, its audience (the Access application's AUD tag,
the `ACCESS_AUD` secret) and its expiry. Anything else, an unset `ACCESS_AUD` included, is a 403 before any forward. The site's Worker
answers the route only on its `Admin` entrypoint, which only this Worker's binding reaches, and 404 on its
public hostnames. What it exposes: whether the server runs, its last starts and stops, its last request,
when it sleeps, how many requests are in flight and the deployed commit. No player data.

## The one rule

CLAUDE.md rule 7: **the dashboard sends intent and shows the server's answers.** Every button sends what
was typed (an amount or a rating as `usableNumber(text)`, a title and summary as typed, a rebuild's day
trimmed); Give XP, Give Jlore and a ladder's Set stay disabled while their field holds no usable number
(empty, blank or not a number), Post while its title or summary is empty or blank, and Rebuild while its
day is, each sending nothing, and an out-of-range number or a malformed day is still sent; the server checks it,
and a refusal's `message` (`{ "error": { "code", "message" } }`) is shown to the dev word for word in the
status line (`role="status"`). Every number shown is one the server sent. Rule 9: the dashboard restates
no server number; its timeouts and renewal margins are the server's, from the generated
`apps/web/src/wire/serverConfig.ts`, and the set tracks it offers are `SHIPPED_SETS`
(`apps/web/src/wire/catalog.ts`), the list the web's Dev tools read. Those two modules, both data with no
imports, are all the data it takes from `apps/web` (`src/wire.ts`), plus the hidden and idle waits from the web's
import-free `apps/web/src/together/quiet.ts` (R3576000 R4691001) and the trailing-slash trim from the web's
import-free `apps/web/src/wire/trailingSlashes.ts` (#4009). Its own numbers are named constants.

Titles, summaries, usernames and audit entries are React text, never markup: no source uses
`dangerouslySetInnerHTML`, `innerHTML`, `outerHTML` or a document write (`src/no-raw-html.test.ts`).

## What it does

Tabs (`src/Dashboard.tsx`, the registry in `src/tabs.ts`), one request at a time; only the open tab is
mounted, so only its reads issue, and each request the server answers, success or refusal, reads the open
tab again (an unreachable one reads nothing). A tab's read that fails shows its error with Check again
(`src/LoadError.tsx`, #7188), which asks the same read once more and clears on a 200. The tab lives in the URL
hash (`#/<id>`, `src/hash.ts`), so a reload keeps it; the Players tab's may carry `?name=`, which fills its search
box and sends nothing. One file per tab under `src/tabs/` exporting `tab`, found by an eager glob and sorted by `order`, so a
later part adds its own file and nothing else. A view that refreshes by itself polls only through `usePoll`
(`src/poll.tsx`), which runs while the tab is shown and used, pauses hidden (R3576000) or idle (R4691001)
with "Paused. Click to refresh", never overlaps two reads, and stops when its view says so.

- **Overview**: a tile per tab, and the **Server** (`src/Awake.tsx`, #6022): Awake since its last start,
  or Asleep since its last stop, its last request, when it sleeps, what is in flight, the deployed commit,
  and the last starts and stops, newest first (`GET /api/admin/awake`, above). The other tabs' reads wake
  the server, so Overview reads awake alone; the e2e server has no such route (the Worker answers it), so
  there it shows the 404's message.
- **Live** (`src/tabs/live.tsx`, order 10; `src/Live.tsx`, #6023, R6023000): the games the server holds
  now, each with its mode, seats (a bot or the co-op AI marked; a person's name links to the Players tab,
  below), turn, start, time since its last action,
  watchers and whether it is finished (a finished one stays listed through its rematch window), then the
  people online, the open sockets by kind with the dev's own share, and each queue's depth and longest
  wait (`GET /api/admin/live`). It reads awake first: asleep, it says "The server is asleep: no games,
  nobody online" and reads nothing else, and a failed awake read shows its message and reads nothing
  else, so the tab never wakes the server by itself. Awake, it reads live at once and every
  `LIVE_POLL_MS` (ten seconds) through `usePoll`, and stops once an answer shows no game in play and no
  socket but the dev's own: it then reads "Nobody is on. Click to refresh", which asks awake again.
  `online` counts the dev too, so the stop reads the sockets.
  **An opened game** (`src/Game.tsx`, #6024, R6024000, R7676000, R7676001): a row's Open shows that
  game in place of the list, whose poll stops while it is open; Back returns to the list and asks awake
  again. It is read from the seat picked (P1 or P2, the home seats, R677; A1 to B2, the people's seats, for
  a co-op row), which shows that seat's hand and nothing of the other's, a co-op seat's duel and its
  teammate's in full: `GET /api/admin/matches/{id}?seat=`, or `GET /api/admin/duos/matches/{id}?seat=` for
  a co-op seat, at once and every `GAME_POLL_MS` (two seconds)
  through `usePoll`, each view `SPECTATE_DELAY_MS` late as a friend's watch is and how far behind the server
  says, or "No view yet" until one is that old. The poll stops on a view with a result or on a 404 (a game no
  longer held), and either offers "Open its replay". A 404 also offers "Check again", which remounts the
  seat read and polls again. A match id field above the list, there while the server
  sleeps too (opening is a deliberate wake), opens any finished match's replay:
  `GET /api/admin/replays/{id}?seat=&from=`, a page of the server's `REPLAY_PAGE_STEPS` steps with Next and
  Previous; a finished co-op id falls back to `GET /api/admin/duos/replays/{id}?seat=&from=` from A1 on a
  1v1 404, and offers the seats its answer's `seats` names: A1 to B2 for a 2v2, A1 and A2 against the AI
  team or from an older server that sends none. A failed replay read (the server waking, a match not yet
  finished) shows its message with its own "Check again", which re-reads the same page start. Either shows each view as text (the seat, turn, active seat, phase and result, its events one
  per line, and the whole view as `JSON.stringify` text; a co-op view the seat, round and result above the
  whole view), not the site's board. Each read is the server's
  audit row of the dev having seen that seat (one an hour per seat and kind, Audit below).
- **Statistics** (`src/tabs/stats.tsx`, order 20; `src/Stats.tsx`, R6026000): how the game is doing by UTC
  day over the last 7, 30 or 90 days (`ADMIN_DAILY_RANGES_DAYS`, `GET /api/admin/stats/daily?days=`): per
  group (games, peaks, players, times, practice, runs, the economy) a chart of two of its figures and a table
  of all of them by day, each as the server stored it (a cohort as "played of created", a peak as its value
  and the UTC time it was reached, a day with no sampled minute as "Asleep" (R6081000), a figure a row lacks
  as "—", an open day marked), the newest open day's peaks so far above the groups, then Rebuild of one typed day (`POST /api/admin/stats/daily/rebuild`). The
  rows change hourly, so it reads on mount, on a range and after a request, never through `usePoll`.
- **Account** (`src/tabs/account.tsx`, order 50): the username and profile id, whether the server is
  strict, whether two-step sign-in is on, and Sign out (which forgets the tab's session and revokes it,
  `scope=local`); then **Holdings and Dev tools** (`src/Holdings.tsx`): the account's Jlore
  (`GET /api/wallet`) and held quests (`GET /api/quests`), then the Dev tools with exactly
  `apps/web/src/net/api.ts`'s bodies: XP to a shipped set's track, Jlore, Add all cosmetics and cards,
  Unlock all cosmetics (R3156001), each clear, both token bars, give a quest, complete a held quest; then
  **Rating** (`src/Rating.tsx`): both ladders' rating, deviation, volatility, the hand-set flag and the
  rating the games had earned; Set (`PUT /api/admin/rating`) and, when hand-set, Reset to earned
  (`POST /api/admin/rating/reset`). On a strict server a hand-set rating is off the public ladder until
  reset.
- **Leaderboard** (`src/tabs/leaderboard.tsx`, order 60; `src/Leaderboard.tsx`): every row of either
  ladder, people and bots marked, a bot's strength and persona beside its row (read-only), hand-set ratings
  marked.
- **Players** (`src/tabs/players.tsx`, order 65; `src/Players.tsx`, R6080000): a search box that sends
  on submit (the button or Enter), never on a keystroke (`GET /api/admin/players?name=`); the accounts the
  server found, each with its profile id, when it was created and last seen, both ratings and whether it
  is banned, and a note when more matched than it answered; choosing one lists its matches, newest first
  (`GET /api/admin/players/{id}/matches`), each with its match id, mode, the other seat (a bot marked),
  the result, when it ended, its turns and whether its log is kept, and Older appends the next page
  (`?before=`). Every answered lookup writes an audit row on the server, so this tab reads only on a dev's
  own submit or click: never from an effect (StrictMode runs one twice in development and e2e builds) and
  never again when `revision` moves, unlike the other tabs. An answer a newer search or choice has
  overtaken is dropped. The tab holds Search disabled while the base under the last `#` is shorter
  than `USERNAME_MIN_LENGTH` (named under the box), and the server's refusal (a tag that is not a number, a
  name too long) is shown word for word; the server still refuses the short bases too. A match row whose log is kept has an Open button: it shows that match's
  replay in place of the tab's body (`GET /api/admin/replays/{matchId}`, one audit row per read, as the Live
  tab's id box does), and Back returns to the list with its pages, Older cursor and chosen account as they
  were, reading nothing; a purged row has no button. A
  person seat's name on the Live tab links here (`#/players?name=<name#tag>`): the name fills the box, and
  the dev's own submit sends it, as an exact lookup since a seat's name carries its tag.
- **Moderation** (`src/tabs/moderation.tsx`, order 67; `src/Moderation.tsx`, #7860): the accounts whose bot
  token the server disabled for its conduct, newest first (`GET /api/admin/moderation`), for a moderator to
  review: each with its username, the token's name, its strikes, when it was disabled and the readings that
  disabled it in figures, as the server sent them. A hard limit reads "refused 60 / max 50"; a share reads its
  percent and its count of its denominator against the per mille level it reached, "clockTurns 45% (9 of 20)
  ≥ 40%", its watch level marked "(watch)" and one under its minimum sample "not judged yet". No account
  reads "No account is waiting for review.". It reads on mount and after a request, never through `usePoll`.
- **News posts** (`src/tabs/news.tsx`, order 70; `src/News.tsx`): post (`POST /api/admin/news`), the
  newest `NEWS_POSTS_PAGE` posts newest first, Take down (`DELETE /api/admin/news/{id}`). A post pays no
  reward; a reward goes in `crates/server/news.json` by pull request.
- **Audit** (`src/tabs/audit.tsx`, order 80; `src/Audit.tsx`): every admin action, newest first, its
  request and the state before and after as `JSON.stringify` text. A filter row narrows the list to one
  acting account or one route, optionally within a Since/Until window (`?profile_id=`, `?route=`,
  `?since=`, `?until=`; Since and Until are read as UTC, like the list's times), and Older appends the next page past the shown list's `nextBeforeId`
  (`?before_id=`), read with the filter that produced the shown rows; an Older answer overtaken by a
  newer first page is dropped. A Since or Until that is not a date makes Apply warn, naming the field,
  and keep the previous filter and rows; an empty field is no bound.
- **Traffic** (`src/tabs/traffic.tsx`, order 90; `src/Traffic.tsx`, #6025): what Cloudflare counted
  passing through the zone, read from its GraphQL Analytics API by this dashboard's own Worker (which
  wakes no container): per hostname the requests, visits and bytes per hour or day (`?days=1|7|30`,
  the chart's bars and line with a table under each, plus a bytes, status, path and country table; per-day
  figures are per UTC calendar day, and the window's first and last days are partial), each
  Worker's invocations and errors with the 404s it answered under `/api/`, and each container's awake
  hours a day and what that day cost. A panel the plan's dimensions did not give says so instead of
  showing numbers, and while the token below is unset the tab says so and nothing fails.
- **Pipeline** (`src/tabs/pipeline.tsx`, order 100; `src/Pipeline.tsx`, #6028): the three branches (main,
  staging, production) with their commit, age, how many commits and hours each trails the one before and
  the commit its site's deploy last put live, red past `STALE_HOURS` (a day) behind; the last super runs of
  `main` (the scheduled ones) and of `_staging` (the dispatched ones) apart, a failed run with links to its
  failed jobs; the open issues the pipeline's alerts opened, by their fixed titles
  (`ALERT_TITLES` in `worker/pipeline.ts`) and only those the workflows' own token opened (`ALERT_AUTHOR`); and a chart each of the databases' size, the containers'
  awake hours (both from `hosts/usage.json` on the `_pipeline-data` branch, `.github/ci/pipeline_data.py`)
  and the gather lane's games played and filed by version and day (the branch's `gather/<YYYY-MM>.jsonl`).
  Also whether `BOT_GITHUB_TOKEN` was accepted at its last daily check, red with when it last was if not
  (#6012); each super run on `_staging` as its one line, red where its gating half failed (#6077, the
  branch's `super/<YYYY-MM>.jsonl`); and the issues a workflow opened that wait on a person, oldest first,
  with their days and assignees, red where nobody is assigned (#6078, the branch's `waiting.json`).
  `GET /api/admin/pipeline` is the Worker's own answer (below). A part the Worker could not read says
  "Not available" and why, and the rest still show.
- **Chart** (`src/Chart.tsx`): one small bar-plus-line chart in plain SVG (no package) with the value
  under the pointer and a table of the same rows, for the tabs that need one. A figure a row lacks (`null`)
  is a gap (no bar, no point, the line broken there) and reads "—", never a zero; a real zero is plotted.

## Sign-in and the session

`src/auth.ts` talks to Supabase as `apps/web/src/net/auth.ts` does: `grant_type=password`, or
`/auth/v1/otp` (`create_user: false`) then `/auth/v1/verify` (type `email`). When the session's `aal`
claim (read from the token, never verified) is `aal1` and the user object (`GET /auth/v1/user`) has a
verified TOTP factor, it asks for the authenticator code (`/auth/v1/factors/{id}/challenge`, then
`/verify`) and keeps only the `aal2` session that returns. The provider's own words are never shown.

The session lives in this tab's `sessionStorage` (`jackioh.admin.session`), never `localStorage`
(`src/session.ts`). It is renewed `AUTH_SESSION_REFRESH_MARGIN_SECONDS` before it expires, and before any
request made inside that margin; a refused renewal ends it and says so. Then `GET /api/admin/me` decides:
200 opens the dashboard, 403 shows the server's message and Sign out, 401 returns to sign-in with the
server's message. A tab's read the server later refuses is held to the same two answers (`src/authLoss.ts`): a 401
returns to sign-in with its message and a 403 shows the same forbidden screen, either way ending that tab's polling;
both are durable, so neither is retried. A 404, 429, 500 or an unreachable server stays error text on the tab. A game
opened from Live is the one exception for a 403: the server also answers it to a dev who holds a seat in that match
(R6024000), so there only a 401 ends the session and a 403 stays error text with Back.

**Development and e2e builds only** (`MODE` is not `production`): at boot, a
`localStorage["jackioh.e2e.session"]` holding `{ "accessToken": "…" }` is used as the session and
sign-in is skipped, as `apps/web/src/net/session.ts` does for the e2e suite's fixture accounts. Vite
folds the `MODE` test away in a production build, and the key with it: `build.test.ts` builds both and
checks.

## The Worker

`worker/index.ts`, one Worker per environment (`wrangler.jsonc`):

| | Production | Staging |
| --- | --- | --- |
| Worker | `jackioh-admin` (the config's top level) | `jackioh-admin-staging` (`env.staging`) |
| Address | https://admin.jackioh.com, behind Access | https://admin-staging.jackioh.com, behind Access |
| `SITE` service binding | `jackioh`, the site's Worker | `jackioh-staging` |
| Supabase project (`.env.*`) | JackiOh-Production | JackiOh-Staging |

Every path but `/api/*` is a static file from `apps/admin/dist` (`not_found_handling:
single-page-application`). `/api/*` runs the Worker (`run_worker_first`), which hands to
`env.SITE.fetch(request)` only these (`worker/routes.ts`, `forwards(method, pathname)`):

- `GET /api/auth/me`
- `GET /api/admin/awake`, only once Access's token checks out (Three locks, the one exception); the Worker
  dispatches it itself, so `forwards` is false for it (#7616)
- any method under `/api/admin/`
- any method under `/api/dev/`
- `GET /api/quests`, `GET /api/wallet`

`GET /api/admin/traffic` is not in that list: the Worker answers it itself from Cloudflare's analytics once
Access's token checks out (#6025), so the read wakes no container and `SITE` is never called for it.

`worker/routes.test.ts` holds the exact entries that reach the server to the server's route table
(`apps/edge/src/serverRoutes.ts`, R6003000), leaving out the two prefixes, which forward by prefix and need
no such check.

**Worker-answered reads are GET alone** (#7616): awake, traffic and pipeline are under the `/api/admin/` prefix,
yet `forwards` is false for each under every method. Any method but GET on one is a 405 `method_not_allowed`
with `Allow: GET` from the Worker, ahead of Access's check, so a wrong method never reads Access's keys and
never calls `SITE`. (`GET /api/admin/pipeline` is described below.) It answers everything else under `/api/` 404 `{ "error": { "code": "not_found", … } }` without
forwarding it. `SITE` binds the site Worker's `Admin` entrypoint (`entrypoint: "Admin"`), which hands the
request to the game server as the site's own entrypoint does, and answers the awake route itself, so the
page and its API share one origin and need no CORS.

**The pipeline route** (#6028): `GET /api/admin/pipeline` is matched ahead of the `/api/admin/` prefix
(`forwards` is false for it, whatever the method; another method is a 405) and answered by the Worker
itself (`worker/pipeline.ts`): it never calls `SITE`, so no container wakes. It needs Access's token as
the awake route does. Each part is read on its own and is `{ available: true, value }` or
`{ available: false, reason }`. In the Worker's memory, a part that was read is held ten minutes
(`PIPELINE_CACHE_TTL_SECONDS`) and an unavailable one a minute (`PIPELINE_RETRY_SECONDS`), each from the
start of its own read; the next request after that reads again only the parts that are due and keeps the
others (#9316). Callers meanwhile share one read, one still in flight past the minute included.
`generatedAt` is the start of the oldest read the answer holds. The parts:

- GitHub's REST API, with the read-only `GITHUB_READ_TOKEN` secret: each branch's head and its comparison
  with the branch before; the last `super.yml` runs by branch and event (`schedule` on `main`,
  `workflow_dispatch` on `_staging`) with a failed run's failed jobs; staging's last successful GitHub
  deployment and production's last promotion run whose deploy job passed, looked for through up to 300 successful runs since
  most skip the deploy job (a `workflow_run`'s own `head_sha`
  is `main`'s, so production's commit is the newest on `_production`'s first-parent chain dated no later than that deploy job's start); a failed run's failed jobs are every completed job that did not end success, skipped or neutral, a job out of time included; the open issues with
  the alerts' fixed titles that `github-actions[bot]` opened; and the bot's token at its last daily check (#6012): the newest completed
  `spec-fold.yml` runs on `main` (`TOKEN_RUNS_LOOKED_AT`), each run's jobs read for the step named
  "BOT_GITHUB_TOKEN is accepted" (`TOKEN_STEP`). That step goes on past a refusal, so a refusal is its own
  `failure` or a `failure` of the step after it that fails the run (`TOKEN_REFUSED_STEP`); a run that skipped
  or never reached it answers neither way and the next older one is read. The answer is the newest check
  and the newest that passed, so a refusal names when the token last worked; `pipeline-sources.test.ts`
  holds both names to the workflow, and holds the alert titles (#8881): every title beginning `CI: `,
  `Gather: ` or `Win rates: ` that a file of `.github/workflows/` or `.github/ci/owner_check.py` sets under a
  key ending in `TITLE` must be in `ALERT_TITLES`. The merge queue's length is left out, as GitHub's REST API
  does not return it.
  Unset, these parts read "Not available" and GitHub is not asked, since the unauthenticated limit is 60
  requests an hour.
- The data branch, read from `raw.githubusercontent.com` (no API limit; the token is sent when set):
  `hosts/usage.json` (database size, egress, Disk IO, awake hours, dollars) and the last two months of
  `gather/<YYYY-MM>.jsonl` (`played` of each part's last attempt; `folded` of each filing line, the fewer of the two sites', since each
  day is filed into both); the last two months of `super/<YYYY-MM>.jsonl`, which super.yml's `run-line` job
  appends a line a run on `_staging` to (`scripts/findings.py line`; a re-run's line replaces the run's
  first, and the newest `SUPER_LINES_SHOWN` runs are shown); and `waiting.json`, which spec-fold.yml's
  daily run replaces with `scripts/waiting.py`'s list and the time it listed it. A missing file reads
  "Not available" for that part alone.

The route does not use `GET /api/stats/ci`, which would wake the container (#6055 decides its fate).

`public/_headers` sets a strict CSP (`connect-src` is `'self'` and the build's own Supabase origin, which
`headers.ts`, a small Vite plugin, writes in at build time from `VITE_SUPABASE_URL`), `frame-ancestors
'none'`, `X-Frame-Options: DENY`, `Referrer-Policy: no-referrer` and `X-Robots-Tag: noindex`.

## Commands

From the repository root, after `pnpm install`:

```
pnpm --dir apps/admin dev                 # http://localhost:5174, /api proxied to http://localhost:8787
pnpm --dir apps/admin build               # production's bundle into apps/admin/dist (.env.production)
pnpm --dir apps/admin build:staging       # staging's (.env.staging over .env.production, MODE stays production)
pnpm --dir apps/admin build:e2e           # a development-mode bundle, which reads the e2e session
pnpm --dir apps/admin exec vite preview   # serves dist on http://localhost:5174, /api proxied to :8787
pnpm --dir apps/admin typecheck           # the page (tsconfig.json) and the Worker (worker/tsconfig.json)
pnpm exec vitest run --project admin      # every test below
pnpm exec eslint apps/admin
```

Locally the API is the e2e server, `E2E=1 cargo run --release -p jackioh-server` on :8787, whose fixture
accounts the e2e suite signs in through `jackioh.e2e.session`; so
`pnpm --dir apps/admin build:e2e && pnpm --dir apps/admin exec vite preview` serves a dashboard the e2e
suite can drive at http://localhost:5174 (the fixture account must be in that server's
`DEV_PROFILE_IDS`).

### Tests

- `src/auth.test.ts`: password, mailed code, the two-step code, renewal and sign-out against a fake `fetch`.
- `src/api.test.ts`: headers, bodies, the error shape, the timeout, and every route's request.
- `src/session.test.ts`: `sessionStorage` only, the e2e session in development and not in production,
  renewal ahead of expiry.
- `src/App.test.tsx`: each way to sign in, the two-step step, the 403, 401 and fault screens, the e2e boot.
- `src/Dashboard.test.tsx`: every section from canned answers, and every button's request, News Post's none
  while its title or summary is empty or blank; each tab read's
  Check again (#7188), and none after a 401 or 403.
- `src/Players.test.tsx`: a submitted name lists the accounts and choosing one lists its matches, typing
  alone sends nothing, a handed-in name filling the box unsent, Search disabled under the server minimum
  with its hint and sending nothing, a two-character base sending one lookup, the refusal word for word,
  Older, and a newer search dropping an older answer.
- `src/Moderation.test.tsx` (#7860): the accounts and each reason in figures (a hard limit, a share at
  breach and at watch, one not judged yet), the empty list's sentence and a refusal's Check again.
- `src/hash.test.ts`: the tab id and the Players `?name=` in the hash.
- `src/Stats.test.tsx`: each group's chart and table from a canned answer, each range's `days`, a rebuild
  sent with its day trimmed, none sent while the day is empty or blank, and a refusal shown word for word (R6026000); each day's peaks, a day slept through as
  Asleep and the open day's so far (R6081000).
- `src/Live.test.tsx`: asleep or refused, only the awake read; awake, the rows, counts and queues; the poll's
  stop when nobody else is on, and its click; no live read after the idle wait (fake timers); a person
  seat's link to the Players tab, and none for a bot, the AI or a deleted seat; R6024000's Open and
  R7676000's co-op Open with the delayed seat view, and the replay id field, and that the list's poll stops while a game is open.
  `src/Dashboard.test.tsx` follows the seat's link to a prefilled, unsent search.
- `src/Game.test.tsx` (R6024000, R7676000, R7676001): a seat switch's read, the poll's stop on a result (with no Check again)
  and on a 404 with the replay offered and Check again, which re-reads (a 200 shows the game and clears
  the notice, a second 404 shows both again), the waiting text, the replay's Next and Previous, a
  refusal's message and the replay's Check again (a 200 renders the page and clears both, a second failure
  keeps both); a duos seat switch's co-op read, and a finished co-op id's fallback to the duos replay
  with the seats its answer names (four, two, or two when it names none).
- `src/no-raw-html.test.ts`, `src/env.test.ts` (the two `.env` files hold only the web's same two values).
- `worker/pipeline.test.ts`: the pipeline route from canned GitHub and data-branch answers (every part, the
  `main` and `_staging` runs apart, the ten-minute cache and the one-minute retry of a failed part (#9316), a part that
  cannot be read, `SITE` never called).
- `worker/index.test.ts`: the allow-list, that a refused path is never forwarded, and that the awake route
  is forwarded only with a token Access signed for `ACCESS_AUD` (another key, audience or issuer, an
  expired or unsigned token, no token, no `ACCESS_AUD` or unreadable keys: a 403 and no forward).
- `worker/traffic.test.ts` (#6025): the traffic route's series split by hostname, that it never
  forwards, the fifteen-minute cache, the 30-day window's limit, `not_configured` without the token
  and the 403 without Access's token, from one canned GraphQL answer.
- `wrangler.test.ts`, `headers.test.ts`, `build.test.ts`: the config, the CSP (and the Worker's static
  headers against the site Worker's: its four, no cross-origin pair), and real production and e2e builds.

### Deploying

With `CLOUDFLARE_API_TOKEN` exported, and the bundle of that environment built into `apps/admin/dist`
(`build` for production, `build:staging` for staging), deploy with apps/edge's wrangler:

```
pnpm --dir apps/edge exec wrangler deploy --config ../admin/wrangler.jsonc --env=""
pnpm --dir apps/edge exec wrangler deploy --config ../admin/wrangler.jsonc --env staging
```

`--env=""` names the top level, production, explicitly. The site's Worker (`jackioh`, `jackioh-staging`)
must already exist: the service binding names it.

## Test ids

Every control and read value has a `data-testid` from `src/testids.ts`'s `testids`, which the e2e suite
drives: `admin-sign-in-*` (`email`, `password`, `submit`, `method-password`, `method-code`, `send-code`,
`code`, `verify-code`, `totp`, `totp-submit`, `cancel`, `notice`, `error`), `admin-forbidden`,
`admin-sign-out`, `admin-status` (with `data-state`), the tab bar `admin-tabs` with one `admin-tab-<id>`
per tab, the Overview `admin-overview` with one `admin-overview-tile-<id>` per tab, the poll's `admin-paused`
("Paused. Click to refresh"), the chart's `admin-chart` with `admin-chart-value`, and per section `admin-account-*`, `admin-awake-*`
(`state` with `data-running`, `last-request`, `sleeps-at`, `in-flight`, `commit`, `wake` with `data-kind`), `admin-live`
with `admin-live-{asleep,nobody,again,online,queue,seats}` (`queue` with `data-mode`), `admin-live-sockets-<kind>`,
`admin-live-seat-player` (with `data-name`) and `admin-live-match` (with `data-match-id`, `data-finished`) holding
`admin-live-open`, `admin-replay-{id,open}`,
the opened game `admin-game` (with `data-kind`, `data-match-id`) with `admin-game-seat-<seat>` (with
`aria-pressed`), `admin-game-{back,waiting,behind,missing,again,replay-again,open-replay,previous,next}`, `admin-game-view`
(with `data-viewer`) holding `admin-game-event`, and `admin-game-step` (with `data-step`), `admin-xp-*`,
`admin-jlore-*`, `admin-fill`, `admin-unlock-cosmetics`, `admin-bar-<bar>`, `admin-clear-<part>`, `admin-quest-*`,
`admin-rating-{value,deviation,volatility,hand-set,earned,input,set,reset}-<ladder>`, `admin-ladder-<ladder>`,
`admin-leaderboard-row` (with `data-profile-id`, `data-kind`, `data-hand-set`, `data-you`), `admin-news-*`
(`admin-news-row` with `data-post-id`, `data-taken-down`), `admin-players`, `admin-players-name`,
`admin-players-search`, `admin-players-error`, `admin-players-more`, `admin-player-row` (with
`data-profile-id`, `data-banned`), `admin-player-choose`, `admin-player-matches`, `admin-player-match-row`
(with `data-match-id`, `data-log-kept`), `admin-player-match-open`, `admin-player-matches-older`, the Moderation `admin-moderation` with `admin-moderation-row` (with
`data-profile-id`, `data-token-id`) holding `admin-moderation-reason` (with `data-signal`, `data-level`), and
`admin-moderation-empty`, `admin-audit-row` (with `data-action-id`),
`admin-audit-refresh`, `admin-audit-profile`, `admin-audit-route`, `admin-audit-since`, `admin-audit-until`, `admin-audit-apply`, `admin-audit-clear`, `admin-audit-date-error`,
`admin-audit-older`, the Statistics' `admin-stats`, `admin-stats-range-<days>`, `admin-stats-group-<group>`,
`admin-stats-row` (with `data-day`, `data-final`), `admin-stats-empty`, `admin-stats-today`, `admin-stats-day` and
`admin-stats-rebuild`, the Pipeline `admin-pipeline-*` (`branch` with `data-branch` and `data-stale`, `deployed`, `super-run` with `data-conclusion`, `failed-job`, `alert`, `unavailable`, `chart-<database|awake|gather>`), and the Traffic `admin-traffic` with `admin-traffic-days` holding one
`admin-traffic-day-<days>` per window, `admin-traffic-note`, one `admin-traffic-host-<hostname>` per
hostname, `admin-traffic-workers` and `admin-traffic-containers`.

## Left to a person

- The Access applications' policies: the devs' emails, in the policy `JackiOh dev dashboard: the devs` (Zero Trust
  -> Access -> Policies). `infra/cloudflare.json` records the policy and both hostnames but leaves the
  addresses to the dashboard (`infra/README.md`).
- Each dev account's profile id in the server's `DEV_PROFILE_IDS` secret (`apps/edge/README.md`), and
  two-step sign-in turned on for it at `/account` before it uses production's dashboard.
- The first deploys above, and promoting the dashboard to production with the rest of a release.
- #6022: each environment's `ACCESS_AUD` secret, the Application Audience (AUD) tag of its Access
  application (Zero Trust, Access, Applications, "JackiOh dev dashboard" or its staging twin, Overview):
  `pnpm --dir apps/edge exec wrangler secret put ACCESS_AUD --config ../admin/wrangler.jsonc --env=""`,
  and the same with `--env staging`. Until it is set the Server section shows the Worker's 403 and the
  rest of the dashboard works as before.
- #6025: each environment's `CF_ANALYTICS_TOKEN` secret, a Cloudflare API token with Account Analytics:
  Read and Zone Analytics: Read for jackioh.com only (My Profile -> API Tokens -> Create Custom Token),
  so the Traffic tab can read the zone's and the account's analytics:
  `pnpm --dir apps/edge exec wrangler secret put CF_ANALYTICS_TOKEN --config ../admin/wrangler.jsonc --env=""`,
  and the same with `--env staging`. Until it is set the Traffic tab says so and the rest of the
  dashboard works as before. Also confirm `ZONE_TAG` in `worker/traffic.ts` against the jackioh.com
  Zone Overview page.
- #6028: each environment's `GITHUB_READ_TOKEN` secret, a fine-grained personal access token on
  `Jlore-Studios/JackiOh` with Contents, Actions and Issues: Read and nothing else:
  `pnpm --dir apps/edge exec wrangler secret put GITHUB_READ_TOKEN --config ../admin/wrangler.jsonc --env=""`,
  and the same with `--env staging`. Until it is set the Pipeline tab's GitHub parts read "Not available"
  and the data-branch parts still show.
