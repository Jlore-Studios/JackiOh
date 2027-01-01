# apps/edge: the Worker in front of the site and its game server

One Cloudflare Worker per environment serves the whole site at one origin (`wrangler.jsonc`):

| | Production | Staging |
| --- | --- | --- |
| Worker | `jackioh` (the config's top level) | `jackioh-staging` (`env.staging`) |
| Address | https://jackioh.com, and `jackioh.<account>.workers.dev` | https://staging.jackioh.com, behind Cloudflare Access; no workers.dev or preview address |
| Deployed by | `promote-production.yml`, from `_production` | `deploy-staging.yml`, from `main` once its CI passes |
| Container | `jackioh-server` | `jackioh-staging-server` |

`assets.run_worker_first` sends five prefixes to `src/index.ts`: `/api/*`, `/ws/*`, `/assets/*`,
`/fonts/*` and `/audio/*`. Every other path is a static file from `apps/web/dist`, a rewrite or the 404
page, served by Cloudflare without running this code. No narrower rule may stand beside one of these
(wrangler refuses to deploy a redundant rule; `config.test.ts` holds it).

- `/api/*` and `/ws/*`: a request the server routes (below) goes to the `Server` Durable Object, which
  runs one container of `crates/server/Dockerfile`'s image (`jackioh-server release`: migrate, seed the
  catalog, serve).
- `/assets/*`, `/fonts/*` and `/audio/*` (`KEPT_ROUTES`, #9590): the folders `apps/web/public/_headers`
  lets a browser keep a year. Cloudflare puts that header on whatever it answers under them, a missing
  file's 404 among them, so a file asked for in the middle of a deploy stayed "not found" in that browser
  for a year. The Worker answers from the `ASSETS` binding: a found file, or a 304, exactly as it came,
  and anything else with `Cache-Control: no-store` (`keptOnlyIfFound`). Each download of a file in these
  folders is one Worker request; a browser keeps the file a year, so a repeat load asks for nothing. A
  copy a browser kept before this stays until the file's name or `?v=` changes.
- The engine's module (`/assets/*.wasm-*.br`, #3183) is stored brotli-compressed, and the Worker serves
  it with `Content-Encoding: br`, `Content-Type: application/wasm` and `encodeBody: "manual"`
  (`src/routing.ts` `precompressedModule`), so the browser decodes it natively and compiles it while it
  downloads. A `_headers` rule could not do it: Cloudflare's asset Worker applies `_headers` to a response
  it built without `encodeBody: "manual"`, so the runtime would compress the stored file again.

The custom domains and Access are `infra/cloudflare.json`'s.

## How it behaves

- **One instance.** The server holds every live match, queue and series in memory, so every request
  reaches the same container (`INSTANCE`, `max_instances: 1`). It is placed in eastern North
  America (`constraints.regions`, `locationHint`), beside Supabase's us-east-2.
- **It sleeps.** After `SLEEP_AFTER` (2 minutes) with no request, the container is stopped (SIGTERM,
  so the server drains), and the next request starts it again; that request waits for the boot, up
  to `START_WAIT_MS` (60 seconds, where the library's own wait is 20 and a slower boot's first caller
  got a 500). An open WebSocket counts as a request in flight, so a live match, a watcher or a co-op room keeps it
  awake, and a signed-in tab keeps it awake with its presence beat (`PRESENCE_HEARTBEAT_MS`, 45 s).
  Memory and disk are billed only while it is awake.
- **It says what kept it awake** (#6002). The library's own count and idle timer are private, so the
  `Server` object keeps its own (`src/activity.ts`, `Activity`): every request it hands the container
  passes its `containerFetch`, which counts it open by its route's class (`api`, `ws/<kind>`, `cron` for
  `/daily-sweep` and `/readyz`, `image-check` for `/healthz`, `next-due` for `/daily-next`, `summary` for `/dashboard-summary`,
  `refresh` for the statistics refresh below) until its
  answer is read to the end, cancelled or given up on (below), or, for a socket, until either side closes
  (the object relays the library's socket through a pair of its own to see it). Each renewal of the
  timer logs `server.activity.renewed` with `{ cause, open, causes }` (the open one with the latest
  traffic, else the one that closed within `ACTIVITY_JUST_CLOSED_MS`, else `none`: a start, an alarm, or
  something the library holds that the object does not know of), at most once per
  `ACTIVITY_LOG_EVERY_MS` (a minute) per cause; each expiry logs `server.activity.expired` with
  `{ last, quietSeconds, open, causes }`. A cause that keeps renewing with no player on the site is
  what holds it. A `refresh` leaves the idle deadline where it was and logs no renewal (#9919): a
  renewal asked for while nobody waits on the boot and only refreshes are open, or just closed, is
  skipped, and anything else that ends while only refreshes stay open renews the timer at that moment,
  since the library renews only when its own count reaches zero. One exception: a refresh still in
  flight when the deadline runs out renews it for one more `SLEEP_AFTER` (the library's alarm would
  otherwise fire over and over until it ends). `src/activity.test.ts` holds, over a fake of the library's 0.3.7 timer and count
  (`src/container.fake.ts`), that the container stops two minutes after the last answer is read, the
  last socket closes, or a client hangs up mid-boot.
- **It gives up on an answer nobody reads** (#10000). The object is not always told that a client hung up, and
  the library then counts that request for good. So an answer whose reader asks for nothing for
  `ANSWER_STALL_MS` (a minute), or whose client aborts, is cancelled, which gives both counts back. The wait
  runs only between a reader's asks, so a slow server never ends an answer.
- **It ends every answer it asks for itself** (#6076). The library counts a request in flight until its
  answer's body has been piped through to a reader, and a counted request renews the idle timer for
  good, so an answer the object takes for itself and leaves unread keeps the container awake. Every
  call the object makes to its own container whose answer goes to no client passes one helper
  (`Server.ask`): the hourly sweep (the status), the image check (`x-deployed-commit`), the next due
  time (the JSON) and a statistics refresh (`fetchIfAwake`, the whole answer, read before it is handed
  on). `ask` returns what its caller keeps and ends the body (`endBody`): read to its end, else
  cancelled, which fails the library's pipe and gives the count back. The daily cron's `/readyz` answer
  is cancelled in `scheduled`, which reads its status alone. `src/index.test.ts` holds each to an
  answer whose body records how it ended (`watched`, `src/container.fake.ts`), and fails on a
  `containerFetch(` outside the helper or a `this.fetch(` anywhere but in it; `src/activity.test.ts`
  holds, over the fake library's count, that the container stops two minutes after them.
- **A deploy reaches the running server.** A container keeps the image and the settings it started
  with, so the first request after a deploy asks the running server's `/healthz` for its
  `x-deployed-commit`; if that is not the Worker's `DEPLOYED_COMMIT`, it stops the old server (giving
  it `RETIRE_WAIT_MS` to drain) and the request starts the new one. Live matches rebuild from their
  seed and log when their sockets return (SPEC §9.5). #4118: a server on the deployed commit is
  stopped the same way when the Worker's settings are not the ones it started with, which is what a
  redeploy after changing a secret needs (a redeploy names the same commit). The Worker keeps a SHA-256
  fingerprint of the container's environment in the object's storage (`SETTINGS_FINGERPRINT_KEY`,
  never logged or sent), stores it when no server runs or a retire settles, and logs
  `server.settings_changed`, naming no setting, when a running server's differs. A missing
  fingerprint counts as changed. One that cannot be read leaves the server running
  (`server.settings_unreadable`) and a later request asks again; one that cannot be written
  (`server.settings_unwritten`) costs at most one extra restart at a later deploy. A check that fails
  (the old server does not answer `/healthz` with a success within `IMAGE_CHECK_TIMEOUT_MS`, or the stop
  errors) is logged (`server.image_check_failed`, `server.retire_failed`), the request goes through,
  and a later request asks again, no sooner than `IMAGE_CHECK_RETRY_MS` after the last try.
- **It answers Amplify for Roblox** (R9324004). `GET /api/auth/roblox-profile` (`src/roblox.ts`) asks Roblox who
  a player is, with the token Amplify sends, and adds a made-up address. Both sites' backends ask jackioh.com's,
  since Access guards staging's (R9324011). It starts no container, and answers 404
  while `AMPLIFY_BACKEND_URL` is empty. An address whose tokens Roblox keeps refusing, or a token sent too often,
  gets a 429 with `Retry-After`. A call Roblox has yet to answer counts as refused until it does, and an IPv6
  address counts by its /56, as the server's limits do (R190).
- **It names the visitor's country** (R9600000). `GET /api/country` (`src/country.ts`) answers
  `{ "country": "BR" }`, the two letters Cloudflare works out for each request (`request.cf.country`), or `null`
  where it names none, with `Cache-Control: no-store`. It starts no container, and stores and logs nothing. The page
  asks it to offer a first-time visitor the language of that country.
- **Whether it is awake, without waking it** (#6022). `GET /api/admin/awake` (`AWAKE_PATH`) is answered
  by the `Server` object itself (`awake`), never by the container: `{ running, startedAt, lastRequestAt,
  sleepsAt, inFlight, deployedCommit, wakes }`. The object keeps the last `WAKES_KEPT` (20) starts and
  stops in its storage (`WAKES_KEY`, written in `onStart` and `onStop`: two writes a wake), newest first;
  `lastRequestAt` is kept in memory, so a restarted object reads null until the next request; `sleepsAt`
  and `inFlight` are the library's own idle deadline and in-flight count (an open socket counts), read
  from its private fields, null while it sleeps (`sleepsAt` also while anything is in flight).
  `deployedCommit` is this Worker's, the one the next start runs. Only the `Admin` entrypoint answers it:
  a named `WorkerEntrypoint` has no public address, and no Worker binds it since the dev dashboard's
  went (R9312000); one that does must check who asks first, since the server cannot. The public entrypoint answers the path 404 on
  every hostname, without asking the object. The 200 carries the Worker's static security headers
  (`SECURITY_HEADERS`, #4297) beside `Cache-Control: no-store`; any other method gets a 405 with the same
  headers and `Allow: GET`. It carries timestamps, counts and a commit, no player data.
- **Once a day** (`triggers.crons`) the Worker requests `/readyz`, which wakes the server: its hourly
  loops run, and a server that cannot start or reach its database is told to people the same day
  (#3618). Both Supabase projects are on the Pro plan, which pauses no project, so the wake is not
  what keeps a database up.
- **Once an hour** (`DAILY_SWEEP_CRON`, #3727) the Worker posts to the server's `/daily-sweep`
  (`DAILY_SWEEP_PATH`), which ends the daily games whose move ran out and sends the "your move" emails
  and pushes while nobody else wakes it (SPEC §9.13). The path is outside `/api/*` and `/ws/*`, so
  nobody else reaches it through the Worker. The daily wake-up stays as it was (CLAUDE.md rule 13).
  R4691000 (#4709): the cron goes through the object's `sweepDaily`, which leaves a sleeping server
  asleep while the time it gave as it went to sleep is still to come. When `SLEEP_AFTER` runs out,
  `onActivityExpired` asks the server's `/daily-next` (`DAILY_NEXT_PATH`, bounded by
  `DAILY_NEXT_TIMEOUT_MS`) when a sweep next has something due, and keeps the answer under
  `DAILY_NEXT_DUE_KEY` before the stop. `onStart` forgets it, so a server stopped any other way left
  none. A running server, a kept time that has come, no kept time, or a storage that cannot be read
  all mean a sweep as before. #7765: a wake the sweep itself caused stops once the sweep answers,
  keeping the next due time first, instead of waiting out `SLEEP_AFTER`; a request or a socket in
  between, or one still waiting on the boot (#8166), keeps it up for `SLEEP_AFTER` as before.
  R8413000 (#8413): the same holds for the ask before an ordinary sleep: the object takes the time
  before the ask and, when a person's request or socket began, moved or ended since (or one waits
  on the boot), it keeps the answer, renews the idle timeout (`renewActivityTimeout`) and does not stop
  the container; it sleeps `SLEEP_AFTER` after that person. An entry opened earlier and still open is no
  arrival (`Activity.personArrivedSince`).
- **It keeps a summary for the studio's staff dashboard** (R9833000, #9833). Right after `/daily-next` as
  the server goes to sleep, and after each hourly sweep, the object asks `/dashboard-summary`
  (`DASHBOARD_SUMMARY_PATH`, bounded by `SUMMARY_TIMEOUT_MS`): the figures by day, how many people have
  accounts and the newest accounts by username (R9898000). It keeps the answer's text under `SUMMARY_KEY`, and an unreadable answer leaves
  the last one. The `Dashboard` entrypoint's one method, `summary()`, answers that copy or null without
  the container, to a Worker of the same account that binds it. The studio's dashboard is that Worker, in
  a repository of its own, so nothing here binds it: ask before renaming or removing either
  (CLAUDE.md rule 13).
- **A shipped patch's catalog comes from the edge** (R4691002, #4713). A query-less
  `GET /api/catalog/<version>` (`isEdgeCachedRead`) is answered from the data centre's cache when it
  holds it (`edgeCachedRead`, the Worker's one Cache API call), and a 200 the server marked `public`
  (a day, `CATALOG_SNAPSHOT_MAX_AGE_SECONDS`) is kept for the next read. `/api/catalog` and every other
  `/api/*` read are never cached (#4011).
- **The public card statistics come from the edge too** (R5365000, #5365). The six public
  statistics reads — `GET /api/stats/cards`, one card's drill-down (`/api/stats/cards/:id`),
  `games`, `versions`, `play-rates` and `hall-of-fame` — carry a query string on every call
  (`?mode=`, `?face=`, `?patch=`), so each visit used to wake the server. With any query string
  they are answered from the data centre's cache when it holds them (`isEdgeCachedRead`,
  `edgeCachedRead`, the Worker's one Cache API call, keyed by the full URL under the deployed
  commit, so a deploy's first read, `check-stats` among them, reaches the new server), and a 200
  the server marked `public` is kept for the next read. R6005000 (#6005): the browser keeps it as the
  server marked it (`CARD_STATS_MAX_AGE_SECONDS`, five minutes, on five routes;
  `PLAY_RATES_REFRESH_SECONDS` on play-rates), while the edge's copy is fresh for as long as the
  server keeps the figures (`STATS_EDGE_FRESH_SECONDS`, six hours; `PLAY_RATES_EDGE_FRESH_SECONDS`,
  an hour; `config.test.ts` holds them to the server's). A stale copy still answers, however old
  (the cache holds it `STATS_EDGE_KEEP_SECONDS`), but the browser keeps a stale copy only for
  its remaining edge freshness (`max-age` 0 once fully aged, R6990000 amends R6005000), so it
  revalidates against the edge instead of holding old figures a further full period; and it is
  refreshed behind the answer only when the container already runs (`Server.fetchIfAwake`, which
  reads the answer to its end; the Worker cancels one it does not keep): a refresh never wakes it, nor
  keeps it up (#9919, "It says what kept it awake"). A request carrying `Authorization` —
  a dev account's answer differs (R4677000) — always reaches the server and is never read
  from the cache nor kept; `/api/stats/loading` and `/api/stats/player` are
  never cached. The public players list, `GET /api/stats/players`, is kept keyed by its full URL
  with the server's `public, max-age=60`, expired by the data centre after a minute and never served
  stale while the server sleeps (R6190000 amends R6128000, #6190): its answer is the same for every
  reader, and the server marks it `public` for `PLAYER_STATS_CACHE_TTL_SECONDS`.
  The public Battlegrounds statistics, `GET /api/battlegrounds/stats`, are kept as the card
  statistics are, six hours fresh (R10707000, #10707); no other Battlegrounds read is cached.
- **A sleeping server's loading check is the Worker's** (R6165000, #6165). `GET /api/stats/loading`
  (`isLoadingCheck`) reaches the server only when its container already runs (`Server.fetchIfAwake`),
  so a load it runs still shows. While it sleeps, `loadingCheck` answers what a server just started
  would: no load, none finished, no age, `steps` the server's `LOAD_STEPS` (`STATS_LOAD_STEPS`,
  `config.test.ts`), `no-store`. A `/stats` visit whose figures the edge holds then wakes nothing.
- **When it cannot reach the server** (#3618). A server that cannot boot, or that the Worker cannot reach,
  tells nobody itself, so the Worker raises `server.unreachable` (`src/alerts.ts`) when a request's start
  threw or outran `START_WAIT_MS`, and when the daily `/readyz` fails. It tells people as the server's own
  alerts do (`crates/server/README.md`, Alerts): an issue `Patch: alert server.unreachable on <site>`
  (`architecture`, `human`) through `CREATE_ISSUES_TOKEN`, or a comment while one is open that the token's own
  account opened (its login from GitHub's `GET /user`, in the search's `author:` and checked on the answer;
  another account's issue with the title is passed by, as the server's alerts do), and an email through
  Resend to `ALERT_EMAILS` with the same `Idempotency-Key` (one per new issue, else one per site a day), so it
  never spends the 100 emails a day the sign-in mail shares. The `Server` object keeps when it last told in its
  storage, so a server failing on every request tells once an hour (`ALERT_WINDOW_MS`), not once a request, and
  a restart does not forget. Every send runs under `ctx.waitUntil`, never while a player's request waits. The
  issue names no field, since the repository is public: the cause is in the email and the Worker's logs. A
  request whose client hung up is no alert, and neither is the hourly sweep that fails. Nor is a deploy's own
  gap (#6323): a new version's rollout stops the running container and Cloudflare may give the new one none
  for minutes, so `onError` keeps the rollout's time (`ROLLOUT_AT_KEY`) and a notice inside
  `ROLLOUT_GRACE_MS` of it is only logged (`server.alert_held`); a server still failing after that tells.
  The alert's seven server numbers and strings (the repository, the API URLs, the mail sender, the labels, the
  window and the timeout) are generated into `src/alertConstants.ts` from `crates/server/src/config.rs`
  (`crates/server/tests/export_alerts.rs`, which fails when the file differs: run it and commit the file after
  changing one). The Worker needs them baked in, since it uses them when the server cannot be reached.
- **Only the server's own routes wake it** (R6003000, R6416000, #6003). The server writes every route it answers
  under `/api/` and `/ws/`, method and path pattern, to `src/serverRoutes.ts`
  (`crates/server/tests/export_routes.rs`, which fails when the file is not the router's: run it and
  commit the file after changing a route). The Worker hands
  an `/api/*` or `/ws/*` request to the `Server` object only when a listed route takes it (its method, or
  a CORS preflight's `OPTIONS`, which is an `OPTIONS` carrying `Access-Control-Request-Method`, as the
  server's CORS layer reads one; `isRoutedRequest`); anything else, and a path holding `/.` or ending in
  `.php`, `.env`, `.git` or `.sql` even under a real route (`PROBE_PATH`), gets the Worker's own 404
  (`Cache-Control: no-store`, #9781) and starts nothing. A `:name` segment that decodes to a NUL takes no route either, as the server's router
  refuses it (R5160000). It logs nothing of its own for one: Workers Logs already holds every invocation with
  its path and status. The server's other routes (`/readyz`, `/healthz`, `/daily-sweep`, `/daily-next`,
  `/dashboard-summary`)
  are not on the list and answer 404 from outside, as before; the Worker's cron and object call them.
  `AWAKE_PATH` (#6022, above) is no server route: it is answered before this gate, through the `Admin`
  entrypoint only.
- **The dashboard's API only through the dashboard.** Every `/api/admin/*` path (`ADMIN_PREFIX`, `AWAKE_PATH`
  among them) is answered only through the `Admin` entrypoint, which no Worker binds since
  the dev dashboard's went (R9312000). The public entrypoint answers it 404 on every
  hostname, the workers.dev address included, before the gate and without asking the object, so a session
  token alone reaches none of it from the site. `/api/dev/*` is not under it: the web's Dev tools call it on
  the site.
- **The caller's address.** The Worker replaces `X-Forwarded-For` with the address Cloudflare saw
  (`CF-Connecting-IP`), and `TRUSTED_PROXY_HOPS` is 1 (R190). Calibrate it once after the first
  deploy: the server's `api.forwarded_for` log line shows the entries it received; if the platform
  appends one of its own, it is 2.
- **The container's port is the Worker's.** The containers library picks the port a request goes to from
  its `cf-container-target-port` header (`CONTAINER_PORT_HEADER`) when one is set, so `forServer` drops a
  caller's, and every request reaches the server's `SERVER_PORT`.

## Settings

The server's settings that are not secrets are `vars` in `wrangler.jsonc`, one set per environment
(`SERVER_VARS` in `src/routing.ts`). The secrets are set once per Worker and never in git
(`SERVER_SECRETS`; `crates/server/README.md` says what each is):

```
cd apps/edge
pnpm exec wrangler secret put SUPABASE_SECRET_KEY --config ../../wrangler.jsonc --env=""
pnpm exec wrangler secret put DATABASE_URL --config ../../wrangler.jsonc --env=""
pnpm exec wrangler secret put CODE_PEPPER --config ../../wrangler.jsonc --env=""
```

and the same three with `--env staging`. `CREATE_ISSUES_TOKEN`, `DEV_PROFILE_IDS`, `ALERT_RESEND_API_KEY`
and `ALERT_EMAILS` are optional. The last two email the server's alerts (#3595, `crates/server/README.md`,
Alerts): a Resend API key with Sending access for jackioh.com, and the addresses, comma-separated, kept a
secret since the repository is public. The Worker reads `CREATE_ISSUES_TOKEN`, `ALERT_RESEND_API_KEY` and
`ALERT_EMAILS` itself too, for its own alert when the server cannot be reached (#3618, above). `SUPABASE_JWT_SECRET` is optional, and preferred: the project's HS256 JWT secret, the sign-in key that holds if every elliptic curve is broken (#5724, `crates/server/README.md`). `ENGINE_SECRET_KEY` is required: the key every game's seed and checkpoint is sealed under (#5717; `docs/deploy-cloudflare.md` section 4 says how to make, keep and rotate it, with `ENGINE_SECRET_KEYS_OLD`). `PLAYER_RESEND_API_KEY`, `VAPID_PRIVATE_KEY` and `VAPID_PUBLIC_KEY`
are optional too: the daily games' "your move" email and Web Push (#3727, `docs/deploy-cloudflare.md` section 3
says how to make the VAPID pair); with one unset its channel is off.
`TURNSTILE_SITE_KEY` (`vars`) and the secret `TURNSTILE_SECRET_KEY` are Cloudflare's check on a new account
(R10423001, `docs/deploy-cloudflare.md` section 3): with either missing the server starts, and no new account
becomes active. `GUEST_PLAY` (`vars`) is device accounts (R10417000), which need the same two: on for staging, off in production.
`SUPABASE_JWKS_URL` and `GITHUB_ISSUES_REPO` are optional `vars` too (#6821): the address sign-in
tokens are checked against, defaulting to `${SUPABASE_URL}/auth/v1/.well-known/jwks.json`, and the
`owner/name` automatic bug reports are filed in, default `Jlore-Studios/JackiOh`
(`crates/server/README.md`, Environment, says what each is).
`DATABASE_KIND`, `AMPLIFY_DATABASE_URL`, `AWS_REGION`, `AMPLIFY_BACKEND_URL` and
`AMPLIFY_BACKEND_PUBLISHABLE_KEY` (`vars`), with the secrets `AWS_ACCESS_KEY_ID` and `AWS_SECRET_ACCESS_KEY`,
put the server on Amplify's database (#9323) and sign-in (#9324): an empty `DATABASE_KIND` is Supabase, and
`DATABASE_URL` stays as it is either way. `COPY_SUPABASE_DATA` (`vars`), a label such as the day's date, copies
Supabase's data into Amplify's database at the server's next boot, once for each label (R9324007); it is empty
except while a site moves. `COPY_KEEP_ACCOUNTS`, a secret, lists the accounts that copy keeps (R9324008).
`JLORE_LOGIN_URL` and `JLORE_ID_DOMAIN` (`vars`), with the secret `JLORE_MESSAGE_KEY`, join a site to the Jlore
Studios login (R10222000). The address stays empty until the site uses it, and the key is put in place first.
`JLORE_MOVE_PLAYERS` (`vars`) set to `yes` moves every player to that login at the server's next boot (R10222007), and to
`list https://…`, the login's address, only prints who could not be moved. With the address set, the server doesn't start while Amplify still signs in
by password, emailed code, Google or Roblox (R10222008).
`DATABASE_POOL_MAX` is optional too (#9580): the most Postgres connections the server holds, 5 to 100,
default 10. It is no secret, but is put as one so changing it needs no commit
(`docs/deploy-cloudflare.md` section 5, A busy day).
`DATABASE_URL` is Supabase's pooler URI (Connect -> Session pooler), which works over IPv4; the
direct database host is IPv6 only. A container reads its settings when it starts, so after changing
one, deploy again: the first request after the deploy restarts a running server whose settings
changed (above).

## Commands

From the repository root, with `CLOUDFLARE_API_TOKEN` exported, Docker running (wrangler builds the
image) and the web built into `apps/web/dist`:

```
pnpm --dir apps/edge exec wrangler deploy --config ../../wrangler.jsonc --env="" --var DEPLOYED_COMMIT:$(git rev-parse HEAD)
pnpm --dir apps/edge exec wrangler deploy --config ../../wrangler.jsonc --env staging --var DEPLOYED_COMMIT:$(git rev-parse HEAD)
pnpm exec vitest run --project edge     # src/*.test.ts: the routing and wrangler.jsonc
pnpm --dir apps/edge typecheck
```

The workflows run the deploys; a person runs them only to set things up. `--env=""` names the top
level, production, explicitly.
