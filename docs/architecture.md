# JackiOh server architecture

**Scope.** How to take a fresh Supabase project and a checkout of this repo and end up with two
browsers playing a room-code match. This document is derived from SPEC.md §9 and §10.8 and from
BUILD.md M6–M7; where it says something SPEC §9 does not, it says so and names the SPEC §11 row that
records the decision (§11 below collects all nine, R104–R112). SPEC is the contract — if this document
and SPEC disagree, SPEC wins and this document is the bug.

**Audience.** A developer executing BUILD M6 and M7. Nothing here is a game rule; rules live in SPEC
§§2–8 and are implemented once, in `crates/engine`.

---

## 1. Component map

```mermaid
flowchart TD
  B["Browser<br/>apps/web (static bundle)"]
  CDN["Static host / CDN"]
  AUTH["Supabase Auth<br/>email + password, verification"]
  PGR["Supabase Data API (PostgREST)<br/>role: authenticated"]
  API["jackioh-server HTTP routes<br/>codes, collection, decks, trios, queue, rooms, series, tutorial,<br/>friends, challenges, chat, replay shares, co-op rooms"]
  ACT["jackioh-server match and co-op actors<br/>one per live match or co-op match"]
  PG[("Supabase Postgres<br/>20 tables + private app schema")]
  ENG["crates/engine<br/>reduce / view_for / fold"]
  CAT["crates/cards<br/>catalog.json + scripts"]

  CDN -.serves.-> B
  B -->|HTTPS, publishable key + user JWT| AUTH
  B -->|HTTPS, publishable key + user JWT| PGR
  B -->|HTTPS, Bearer user JWT| API
  B -->|WSS, Bearer user JWT| ACT
  PGR -->|RLS enforced| PG
  API -->|DATABASE_URL, service_role| PG
  ACT -->|DATABASE_URL, service_role| PG
  API --> ENG
  ACT --> ENG
  ENG --> CAT
  B -.->|"WASM: hotseat, practice, the Duos dev hotseat"| ENG
```

This is SPEC §9.2's topology with each box named. The only departure from the diagram in SPEC is that
the "API functions" and the "Match actor" are two responsibilities of **one process**
(`jackioh-server`, `crates/server`) rather than two deployment units; §5.3 below explains why, and the split is a
deployment decision that can be made later without touching the code.

| Component | Where it runs | Stateful? | Owns |
| --- | --- | --- | --- |
| `apps/web` | Static bundle on any CDN | No | Rendering `viewFor`, composing intent, the bundled catalog; hotseat and practice run the engine and the AI there as WebAssembly (`crates/wasm`), with no server |
| Supabase Auth | Supabase | Managed | Signup, password hashing, email verification, sessions, JWTs |
| Supabase Postgres | Supabase | Yes (durable) | The 13 tables of BUILD M6 plus `decks`, `trios` and `series` (R250–R263, R330–R341), `tutorial_progress` (R320) and `game_records` (R376), Play together's tables (0038: friends, blocks, presence, challenges, chat, replay shares; SPEC §9.4, §9.5) and the co-op tables (0039: rooms, matches, their logs; SPEC §13), RLS, the private `app` schema |
| Supabase Data API | Supabase | No | Read-only projections to the browser, RLS-enforced |
| `jackioh-server` HTTP routes | One process (a Docker image in a Cloudflare container behind the site's Worker) | No | Redemption, collection reads, deck and trio saves and trio imports, enqueue in three modes and the empty-queue fallback to a ladder bot (R1453), room create/join, the Conquest series and its sweeper, the tutorial's account copy (R320), the ladder bots' pool (R1454), Play together's friends, blocks, presence, friend challenges, chat and replay shares (SPEC §9.4, §9.5), and co-op rooms (SPEC §13.9) |
| `jackioh-server` match actor | The same process | **Yes (in memory)** | `GameState`, two WebSockets (one, when a ladder bot holds the other seat: the pure host machine plays it as a seat, its pace, aim and emotes included, and the actor only runs the AI's search when asked, R1452, #3103), the turn clock (its deadlines decided by the pure host machine of `crates/shared`, #3101), the action log, and the watchers of a friend's live match, ranked or unranked, each fed the friend's seat's views late (SPEC §9.5) |
| `jackioh-server` co-op actor | The same process | **Yes (in memory)** | One per co-op match (SPEC §13): a `DuosState` (two 1v1 duels and the team life between them), the two human seats' WebSockets, the AI seats it plays itself, the round clock (decided by the pure host machine of `crates/shared`, #3101), the co-op action log, the team pings it relays, and the watchers of a person's seat (§5.4, R2881000) |
| `crates/engine` + `crates/cards` | Linked into both of the above | No (pure) | Every rule, `reduce`, `view_for`, `fold` |
| `crates/shared` | Linked into the HTTP routes, and into the WASM module the clients load | No (pure) | The logic the server and the client share (#2956): first, the Conquest series rules (SPEC §9.5, R330–R337), then the loadout visibility rule (SPEC §10.8, R1834003), then the ranked ladder (Glicko-2, tiers, seasons, SPEC §9.12, R603–R612), what a card face prints, in the reader's words (#3106), and the lines of the game log (#3108) |

---

## 2. What the client is allowed to do

SPEC §9.1, restated as channels rather than domains:

| Channel | Credential | What it carries |
| --- | --- | --- |
| Browser → Supabase Auth | publishable key (`sb_publishable_…`) | signup, login (password, an emailed link or code, an OAuth provider), email verification, an authenticator app's enrolment and codes, token refresh (R664–R666) |
| Browser → Data API | publishable key + the user's JWT | **reads only**: own profile row, own collection, own decks and trios, own tickets, own results, own tutorial progress, the `cards` projection |
| Browser → server HTTP | the user's JWT as `Authorization: Bearer` | intent: "redeem this code", "save this deck", "enqueue Conquest with this trio", "pick this deck for game 2", "import this trio", "create a room", "join ABC234", "merge this device's tutorial progress" |
| Browser → server HTTP, no token | none | a sign-in by username: the server passes the password to Supabase Auth with the account's address, which never comes back, and the caller's network, which Auth limits sign-ins by (R1443) |
| Browser → server WebSocket | the user's JWT, offered as the `jackioh.bearer.` subprotocol (R1379000) | intent: one `Action` at a time; receives `viewFor` and nothing else |
| Browser → server WebSocket `/ws/duos` | the user's JWT, as `/ws/match` | intent: one `DuosActionBody` at a time, and team pings; receives its seat's Duos view with its legal actions, and its teammate's pings (SPEC §13.6, §13.10) |
| Browser → server WebSocket `/ws/battlegrounds` | the user's JWT, as `/ws/match` | intent: one `BgAction` at a time; receives its own seat's view, its own fight, the phase's deadline, what each seat wears and the picks of cards it was shown, and once it is out the view and fight of the living seat it watches, which it changes with `watch` (SPEC §18.10, R9256004, R9939000, R9962001) |
| Browser → server WebSocket `/ws/watch` | the user's JWT, as `/ws/match` | a `hello` naming a friend's match or co-op game; receives the friend's seat's `viewFor` (a co-op seat's Duos view, R2881000; in a Battlegrounds game a living seat's view and fight, which it changes with `watch`, R9939001), `SPECTATE_DELAY_MS` late, and nothing it sends after `hello` reaches the game (SPEC §9.5) |
| Browser → server WebSocket `/ws/social` | the user's JWT, as `/ws/match`, checked again every `SOCIAL_SESSION_CHECK_SECONDS` | `hello` only; receives its own account's `social` read (what `GET /api/social` answers it) and `chat {friendId}` and `friends` nudges, never a message's body or another account's state (SPEC §9.4, §9.5, R3214000) |

One rule, from SPEC §9.1: **the client sends intent, never state.** "Play instance 7 in zone 3 with
target 12", never "my deck contains these 25 cards", never "I own a Mythic".

The client's effects layer (`apps/web/src/fx`, SPEC §10.10) decorates what it is sent and reads
nothing else: the redacted event stream, the view each event was planned against and the bundled
catalog (R202). A card's signature animation is its entry in its set's effects table
(`apps/web/src/fx/cards/<set>.json5`, `https://github.com/Jlore-Studios/JackiOh/blob/cefa23e20e843ca685cb4bf4b9cce979b3aa0046/docs/polish/9-card-animations.md`, R2784000): bundled data,
keyed by a `defId` the viewer can already read, so a hidden card keys none, and it paces nothing
(R200). A combat keyword's beat (`fx/motifs/beats.ts`, R2789000) keys on the `via` the engine puts on an
event (R2783001), never on a guess from the view.

---

## 3. Trust boundaries

Five boundaries. Each row names what crosses it, what enforces the crossing, and the failure mode if
the enforcement is missing.

| # | Boundary | What crosses | Enforced by | Failure mode if absent |
| --- | --- | --- | --- | --- |
| 1 | Browser → Supabase Auth | credentials | Supabase Auth | password handling done badly by us instead of them (SPEC §9.4: "managed auth provider") |
| 2 | Browser → Data API | read queries as `authenticated` | **RLS on every table**, default deny | a player reads another player's collection, or any invite code |
| 3 | Browser → server HTTP | intent + a JWT | JWKS signature verification; the profile id is the verified `sub` and never a request field | account takeover by claiming someone else's id |
| 4 | Browser → server WS | `Action` objects | `reduce` itself (SPEC §9.3: "`reduce` refuses illegal actions itself"); actor-side nonce dedupe and rate limit | illegal plays, action flooding (SPEC §9.8) |
| 5 | Server → Postgres | SQL as `service_role` / `postgres` | the secret key and `DATABASE_URL` are server-only env; the private `app` schema is not exposed | a leaked secret key bypasses every policy in the project |

### 3.1 Three things that must never reach a client

SPEC §9.1 and §10.8 name them; SPEC §9.8 lists the vector. They drive concrete policy decisions:

1. **Library order.** Consequence: `matches.seed` is not client-readable, and neither is
   `match_actions`. `(seed, log)` reconstructs the shuffle (SPEC §9.3), so handing a player the log is
   handing them every future draw. This is why `matches` and `match_actions` have RLS enabled and
   **no** SELECT policy at all, and why SPEC §9.5 says "Reconnect gets a fresh full view, never a log
   replay."
2. **The opponent's hand.** Consequence: only `viewFor` crosses the WebSocket, and the opponent's hand
   is a count (SPEC §10.8). BUILD M6-T4 makes this a protocol-level test.
3. **Face-down traps and the other player's pending options.** Consequence: `viewFor` renders the
   opponent's backrow as face-down markers and an open prompt held by the opponent as
   `{ forYou: false }`.

### 3.2 RLS matrix

`anon` gets nothing anywhere. Everything below is for the `authenticated` role, further narrowed by
the policy in the third column. `service_role` bypasses RLS and is the only writer.

| Table | Client read | Policy | Client write |
| --- | --- | --- | --- |
| `profiles` | own row, but never `kind` | `id = auth.uid()` | **none** — identity is server-owned (§9.1); `kind` (0032), which marks a ladder bot's profile, is in no client grant (R1452) |
| `invite_codes` | **none** | no policy | none — a readable code row defeats the gate (§9.8) |
| `code_attempts` | **none** | no policy | none |
| `cards` | all rows | `true` | none — the catalog is static data (§9.4) |
| `collection` | own rows | `profile_id = auth.uid()` | **none** — §9.4: "no client path writes either" |
| `collection_grants` | own rows | `profile_id = auth.uid()` | none; append-only by trigger |
| `loadouts` | own row | `profile_id = auth.uid()` | **none** — retired by R254, kept unread so nothing saved is lost |
| `loadout_decks` | own rows | `profile_id = auth.uid()` | none |
| `loadout_deck_cards` | own rows | `profile_id = auth.uid()` | none |
| `decks` | own rows | `profile_id = auth.uid()` | **none** — the server upserts a draft by the id the client minted (R250, R256) |
| `trios` | own rows | `profile_id = auth.uid()` | none (R252) |
| `tickets` | own rows | `profile_id = auth.uid()` | none — enqueue freezes a deck (§9.5) |
| `matches` | **none** | no policy | none — holds `seed` and both decks (§3.1) |
| `match_actions` | **none** | no policy | none — append-only by trigger (§9.3) |
| `results` | rows you played in | `auth.uid() in (p1_profile_id, p2_profile_id)` | none |
| `series` | **none** | no policy | none — holds both frozen trios and the hidden picks (R259) |
| `tutorial_progress` | own row | `profile_id = auth.uid()` | none — the server merges a device's progress into it, never removing a lesson (R320) |
| `card_cosmetic_picks` | own rows | `profile_id = auth.uid()` | **none** — every write is the server's, through `/api/card-picks`, which checks a pick's kind and ownership (R1834000, R1834001) |
| `card_proficiency` | own rows | `profile_id = auth.uid()` | **none** — every write is the server's: a game's pay counts its plays and levels (R3013000), and `/api/proficiency/stamp` picks a stamp the card's level has unlocked (R3013001) |
| `game_records` | **none** | no policy | none — holds both hands and both decklists of every recorded game (R376) |
| `action_timings` | **none** | no policy | none — the play telemetry, written by the match actor with the result (R1442) |
| `emote_events` | **none** | no policy | none (R1442) |
| `match_signals` | **none** | no policy | none (R1442) |
| `bots` | **none** | no policy | none — the ladder bots' strength, speed, persona, schedule, decks, trio and grind; a readable row would tell a bot's seat from a person's (R1454, R1452, R641000) |
| `friend_requests` | rows you sent or received | `auth.uid() in (from_profile, to_profile)` | none — the server answers a request to a blocked pair as it answers an unknown name (SPEC §9.4) |
| `friendships` | rows you are in | `auth.uid() in (a, b)` | none |
| `blocks` | rows you made | `blocker = auth.uid()` | none — the blocked player never reads that they are blocked |
| `presence` | **none** | no policy | none — a status reaches a player only through their friends list (SPEC §9.4) |
| `challenges` | rows you sent or received | `auth.uid() in (from_profile, to_profile)` | none |
| `chat_messages` | rows you sent or received | `auth.uid() in (from_profile, to_profile)` | none — the server checks, masks, limits and stores every message (SPEC §9.5) |
| `chat_reports` | rows you filed | `reporter = auth.uid()` | none |
| `replay_shares` | rows you shared or were shared | `auth.uid() in (sharer, friend)` | none — a share opens the sharer's seat's steps through `GET /api/replays/:matchId`, never the log (SPEC §9.5) |
| `duos_rooms` | rooms you host or joined | `auth.uid() in (host, guest)` | none |
| `duos_matches` | **none** | no policy | none — holds the seed and, in `options`, all four decks, the AI team's included: §3.1's reason for `matches` (SPEC §13.9) |
| `duos_match_actions` | **none** | no policy | none — the co-op log, which with the seed is every hidden card (§3.1) |
| `duos_match_checkpoints` | **none** | no policy | none — a live co-op match's whole state, every hand and library (#4169) |
| `battlegrounds_games`, `battlegrounds_seats` | **none** | no policy | none — a live lobby's whole state, every hand and the seed, sealed and gone with the game's end; whose each seat is, which were bots', which no player is told, and what each wears while the game runs (R9256002, R9256004, R9962000) |
| `battlegrounds_lobbies`, `battlegrounds_lobby_seats` | **none** | no policy | none — a custom lobby's code, which lets its reader in, and who is in it (R9258000) |
| `battlegrounds_ratings`, `battlegrounds_tickets` | **none** | no policy | none — a person's or ladder bot's Battlegrounds rating, and who waits for a ranked lobby; the client reads the leaderboard and its own row through `GET /api/battlegrounds/leaderboard`, which marks no bot (R9257000, R9257003) |
| `battlegrounds_histories`, `battlegrounds_player_heroes`, `battlegrounds_card_totals`, `battlegrounds_published_stats` | **none** | no policy | none — a person's own ranked Battlegrounds games, read through `GET /api/battlegrounds/me/stats`, and everyone's added up by patch, which names nobody, whose published copy alone is read, through `GET /api/battlegrounds/stats` (R9259003, R9259004) |
| `battlegrounds_puzzles`, `battlegrounds_puzzle_attempts`, `battlegrounds_puzzle_profiles` | **none** | no policy | none — every Battlegrounds puzzle with its solution, each stored attempt and each player's rating at them, read through `/api/battlegrounds/puzzles` (R9973002) |
| `daily_games` | rows you play in | `app.current_profile_id() in (p1_profile_id, p2_profile_id)` | none — a daily game's clock and its public board (turn, both heroes' life, result); its seed, decks and log stay in `matches` and `match_actions` (SPEC §9.13, #3727) |
| `daily_invites` | rows you sent or received, every column but `choice` | `app.current_profile_id() in (from_profile, to_profile)` | none — `choice` is the sender's frozen deck, hidden from the friend it challenges (§3.1), so the column grant leaves it out |
| `daily_notify` | **none** | no policy | none — the email setting, its unsubscribe token and when each channel was last sent |
| `daily_email_days` | **none** | no policy | none — how many "your move" emails the server took each UTC day, held to `DAILY_PLAYER_EMAILS_PER_DAY` (#3843) |
| `notifications` | **none** | no policy | none — each account's in-game notification feed, kept until read, at most `NOTIFICATIONS_KEEP` rows and `NOTIFICATIONS_KEEP_DAYS` old; the client reads its own through `GET /api/notifications` (R4039000, #4039) |
| `push_subscriptions` | **none** | no policy | none — each device's push endpoint and keys, which anyone holding them could push to |

Three Supabase-specific traps this schema avoids on purpose:

- **Views bypass RLS.** There are no views in the exposed schema. If one is added it must be
  `create view … with (security_invoker = true)`.
- **`SECURITY DEFINER` functions in an exposed schema are reachable over HTTP.** Every one of ours
  lives in the private `app` schema, which is not in the Data API's exposed schema list, so
  `app.redeem_invite_code`, `app.upsert_deck`, `app.upsert_trio` and `app.merge_tutorial_progress` have **no HTTP path at all** — they are reachable
  only over `DATABASE_URL`.
- **`user_metadata` is user-editable** and can appear in `auth.jwt()`. No policy or function reads it.
  Authorization comes from `profiles.status`, which only the server writes.

### 3.3 The gate

SPEC §9.4: `profiles.status ∈ pending | active | banned`, and "a pending account can log in, verify
its email and see the code screen, and nothing else: no collection, loadout, queue or match."

Two layers, both required:

- **Database.** `app.profile_is_active()` guards the write functions; a `pending` profile simply has no
  `collection` rows yet, because the launch grant (the starter cards, R1310000) fires on the
  `pending → active` transition.
- **API.** Every route but `/api/codes/redeem` and `/api/me` asserts `status = 'active'` and returns
  403 otherwise (BUILD M6-T1 acceptance).

---

## 4. Why the match actor cannot be a stateless function

SPEC §9.2: "The match actor (Durable Object or equivalent) is the only stateful component: it holds
the state in memory, one WebSocket per player, an alarm for the turn clock, and it appends every
resolved action to the log."

The binding constraint is the clock. SPEC §9.5 and R79 require a turn clock (45 to 90 seconds by the
turn, R10197000), a separate 30-second prompt clock for a prompt held by the non-active player, a
60-second disconnect grace and a 120-minute match ceiling. ARCHITECTURE-CCG §2.1 states the consequence plainly: **a stateless function
cannot run a timer** — it only reacts to requests, and "the opponent never sends one" is exactly the
case the clock exists to handle. A player who closes their laptop mid-turn must lose the turn, then
the match; nobody is going to send the request that makes that happen.

Three further properties push the same way:

- **Ordering.** A single-threaded actor makes action ordering free. Two players acting in the same
  tick through separate stateless invocations would need a lock or a compare-and-set on every action.
- **Cost per action.** A stateless function reloads and re-persists `GameState` on every action, or
  re-folds the log. The actor holds it in memory and writes one append-only row.
- **Push.** After every change the server pushes `viewFor` to both sockets (SPEC §9.3, §10.8). That is
  a server-initiated write to a connection the function does not own.

### 4.1 Specifically: Supabase Edge Functions cannot host it

Edge Functions are request-scoped Deno isolates. They have no durable per-match identity, no alarm or
timer that survives the response, and no way to hold two WebSockets open for the life of a match with
in-memory state between them. There is no Supabase primitive equivalent to a Durable Object. So the
actor is the one piece of this system Supabase does not supply.

ARCHITECTURE-CCG §2.1 offers three options and this design takes the third:

| Option | Verdict here |
| --- | --- |
| Stateful actor per match (Durable Objects) | The reference design. Available if the deployment target becomes Cloudflare; the actor's clock, store and socket calls would be re-pointed (§5.2). |
| Stateless functions + external state + scheduler | Rejected: two storage round trips per action, plus a separate scheduled job for every clock. |
| **Long-running process hosting one actor object per live match** | **Taken.** One `jackioh-server` process, a registry of live actors by match id (`crates/server/src/actor/registry.rs`), `tokio::time` for the clocks, axum's WebSocket for the sockets. ARCHITECTURE-CCG: "Simple to reason about, but you're operating a server." |

What "operating a server" costs us, and the mitigation each cost already has in SPEC:

| Cost | Mitigation |
| --- | --- |
| A restart drops every live match | `(seed, log)` rebuild when the first socket for the match arrives, starting the grace of a seat that has not come back (R744) — SPEC §9.5: "A crashed actor rebuilds its state by folding `(seed, log)`". The reaper reads only the live matches past their ceiling (`matches_past_ceiling`, #4712). |
| One process is one point of failure | The hard ceiling and the reaper (§9.5) guarantee no match and no player is stuck forever, whatever happens to the process. |
| Horizontal scale needs match affinity | Out of scope at this population (ARCHITECTURE-CCG §6.1: "single digits at 3am"). When it is needed, `matches.status` plus a claim column is the smallest change. |

### 4.2 The deployment config

`wrangler.jsonc` deploys both halves §3's table describes, the client and the server, as one
Cloudflare Worker per environment: `jackioh` at jackioh.com (production, from the `_production`
branch) and `jackioh-staging` at staging.jackioh.com (staging, from main, behind Cloudflare Access).
`docs/deploy-cloudflare.md` is the runbook and `apps/edge/README.md` the Worker's contract. Four
things in it are not obvious:

- **The site and the server share an origin.** `assets.run_worker_first` sends `/api/*`, `/ws/*`,
  `/assets/*`, `/fonts/*` and `/audio/*` to `apps/edge`'s Worker; every other path is a static file from
  `apps/web/dist`, served without running any Worker code. The last three are the folders a browser
  keeps a year: the Worker serves them from the `ASSETS` binding and answers a missing file `no-store`
  (#9590), and the engine's module (`/assets/*.wasm-*.br`, #3183) with its stored
  `Content-Encoding: br`. It hands `/api/*` and `/ws/*` to one container running
  `crates/server/Dockerfile`'s image,
  except the reads `isEdgeCachedRead` names: a shipped patch's `GET /api/catalog/<version>` (R4691002)
  and the six public statistics reads (R5365000). The Worker answers those from Cloudflare's cache
  when it holds them, and a request carrying `Authorization` never gets one from it. `/api/catalog`
  itself is never cached. A path no route of the server's answers (a scanner's `/api/.env`) the Worker
  answers 404 itself, by the route list the server writes to `apps/edge/src/serverRoutes.ts`, so it
  starts no container (R6003000); `apps/edge/README.md` has the rest. So `VITE_SERVER_HTTP_URL` is the site's
  own origin and the CSP's `connect-src` names only the site, its socket, Supabase and Google's own
  sign-in button (`https://accounts.google.com/gsi/`, R2983000).
- **One container, which sleeps.** The server holds every live match in memory (§4.1), so every
  request reaches the same instance (`max_instances: 1`), placed in eastern North America beside
  Supabase. After two minutes (`SLEEP_AFTER`, `apps/edge/src/index.ts`) with no request and no open
  socket it stops, and the next request starts it again; a live match always has its sockets open, so it
  never sleeps under one. A daily cron wakes it, so its hourly loops run and the database sees a query, and
  an hourly one wakes it for the daily games' sweep once a sweep has something due (R4691000).
- **The image is the whole server.** `rust:1.101-slim-bookworm` stages run `cargo build --release -p
  jackioh-server` after cargo-chef (pinned) has compiled its dependencies from the workspace's
  manifests alone, in a layer a change to the sources does not rebuild, and a
  `debian:bookworm-slim` stage holds the one binary with CA certificates and `tini`. The catalog,
  the patch history and every migration are compiled into the binary, so nothing at run time needs
  Node, pnpm or the repository. The image's own command, `jackioh-server release`, migrates, seeds
  the catalog and serves. `wrangler deploy` builds it on the deploy job's runner (Docker), with the
  repository root as its context, because the server crate builds against the engine, cards, AI and
  shared-logic crates beside it.
- **A deploy restarts the server.** A container keeps the image it started with, so the first
  request after a deploy compares the running server's `/healthz` `x-deployed-commit` with the
  commit the deploy named (`DEPLOYED_COMMIT`) and stops a server on an older one. It also stops a
  server on the deployed commit whose settings, the secrets among them, are not the Worker's now,
  told by a fingerprint of the container's environment kept in the object's storage (#4118), so a
  redeploy after a secret change takes effect; live matches
  rebuild from `(seed, log)` when their sockets return (§6). The web build and the server deploy in
  the same job, so a client is never ahead of its server.

The SPA rewrite is not boilerplate either: `main.tsx` routes on `window.location.pathname`, so
`/decks`, `/play` and `/match/<id>` are real URLs a player can open or reload, and without it each
is a 404 on a cold load. `apps/web/public/_redirects` lists them, each with and without a trailing
slash, and every other path gets `404.html` with a 404 status, so a missing bundle stays a 404 rather than
being served `index.html` as JavaScript. That `404.html` is the app's own page, no hand-made one:
`apps/web/static-pages.ts` writes it from the built `index.html` (R3127000, #3127), with its entry script,
`noindex`, the title "Page not found · JackiOh" and no canonical link. Cloudflare answers with the 404, the client
starts, routes on `window.location.pathname` and draws its own 404 with the real path. What shows with no script,
or until the bundle starts (a stale deploy, a blocked chunk), is a script-free fallback in the app's look (the
tavern board, the stacked logo and a hand of three placeholder card faces whose cost gems read 4, 0 and 4) that
the client replaces at startup.

### 4.2 Where each clock lives

| Clock | Value | Held by | Also stored on `matches` | Why stored |
| --- | --- | --- | --- | --- |
| Turn clock | 45, 60, 75, then 90 s by the turn number (`TURN_CLOCK_STEP_SECONDS`, R10197000) | actor timer (`tokio::time`) | `turn_deadline_at` | so both clients render it and a rebuild restores it |
| Prompt clock | 30 s (`PROMPT_CLOCK_SECONDS`) | actor timer (`tokio::time`) | `prompt_deadline_at` | a trap prompt held by the non-active player pauses the turn clock (R79) |
| Mulligan clock | 45 s (`MULLIGAN_CLOCK_SECONDS`) | actor timer (`tokio::time`) | `prompt_deadline_at` (the prompt clock never runs at the same time) | both mulligans are open at once (R265), so one deadline covers both seats and both clients render it; on expiry every seat still owing is timed out (R268) |
| Disconnect grace | 60 s (`DISCONNECT_GRACE_SECONDS`) | actor timer (`tokio::time`) | `grace_deadline_at` | SPEC §9.5: "the grace countdown is stored on the match so both clients show it" |
| Match ceiling | 120 min (`MATCH_CEILING_MINUTES`) | actor + the DB reaper | `ceiling_at` | the reaper must be able to resolve a match whose actor died (§9.5) |
| Open-row grace | 5 min (`OPEN_MATCH_REAP_GRACE_SECONDS`) | the reaper | `ceiling_at` (a room's expiry, a queue reservation's claim) | an `open` row nothing will start any more is deleted, freeing its room code and both players (R1450) |

Expiry never mutates state directly. It submits an action — `timeout`, `disconnectExpired`,
`ceilingReached` — through the same `reduce` as a player's click (R79, BUILD M7-T2); the mulligan
clock's expiry is one `timeout` per seat still owing (R268). The engine stays pure; only the actor
knows what time it is. Which clock runs and what an expiry becomes is not the actor's to decide either:
the 1v1 and the co-op clocks, the grace, the AI's pace, the aim relay and the rematch rules are `jackioh_shared::host`'s pure machines
(#3101), which states the timers it wants as data and is told the time with every event; the actor keeps
the `tokio::time` waits, the sockets and the store, so a host with other timers (a Roblox server script)
runs the same decisions.

The co-op actor (§5.4) keeps clocks of its own, `crates/server/src/config.rs` constants like the rest
(SPEC §13.3, §13.8, §13.9):

| Clock | Value | On expiry |
| --- | --- | --- |
| Round clock | 90 s (`DUOS_ROUND_CLOCK_MS`) | every round seat that has not ended has its open prompts answered by the AI and its turn ended |
| Prompt clock | 30 s (`DUOS_PROMPT_CLOCK_MS`) | a prompt held by a seat that is not a round seat is answered by the AI, that prompt alone |
| Mulligan clock | 45 s (`DUOS_MULLIGAN_CLOCK_MS`) | each of the four seats still owing its mulligan keeps its hand |
| Disconnect grace | 60 s (`DISCONNECT_GRACE_SECONDS`, the 1v1 one) | the AI plays the seat until its player reconnects; a team never loses to a disconnect |
| AI step | 700 ms (`DUOS_AI_STEP_DELAY_MS`) | an AI seat that owes an action takes one |
| Room expiry | 10 min (`DUOS_ROOM_TTL_MS`) | a co-op room nobody joined is gone |

Its expiries act the same way, through `duos_reduce` and the co-op log. Play together's own timers are
server constants too: a friend challenge lapses after `CHALLENGE_TTL_MS`, freeing its room, a friend
reads as online for `PRESENCE_TTL_MS` after a heartbeat, and a watcher's views run
`SPECTATE_DELAY_MS` behind (SPEC §9.4, §9.5).

---

## 5. How the actor calls the pure engine

SPEC §9.3: "`reduce(state, action, rng)` is pure: no I/O, no clock reads, no framework. Timestamps
arrive as action data." The engine's public surface is already what the actor needs, and
`crates/server/src/actor/engine.rs` is the one module that calls it:

```rust
use jackioh_engine::{begin_game, create_game, fold, hash_state, legal_actions, reduce, view_for};
jackioh_cards::register_all(); // the catalog and every card script, once per process
```

### 5.1 The loop

```
on socket open:
   verify the JWT -> profileId; check it is p1 or p2 of this match; attach the socket
   push viewFor(state, seat)

on action frame:
   1. rate-limit the socket                              (SPEC §9.8, MATCH_ACTIONS_PER_SECOND)
   2. if action.nonce was already applied -> return the original ack
                                                          (SPEC §9.3, BUILD M6-T4)
   3. stamp seat from the verified JWT; never trust action.playerId from the wire
   4. { state, events, error } = reduce(state, action)
   5. if error -> ack { ok: false, reason: error }; log the rejection with its reason (SPEC §9.8)
   6. append the action to match_actions via app.append_match_action  (SPEC §9.3)
   7. push viewFor(state, 'p1') to p1 and viewFor(state, 'p2') to p2  (SPEC §10.8)
   8. reset the clocks from the new state; if the game is over -> api::results::record_result
      (crates/server/src/api/results.rs) and close
```

Notes that matter:

- **Step 3 is the whole trust model in one line.** The seat comes from the verified token. An action
  claiming `playerId: "p2"` on p1's socket is rejected before it reaches `reduce`.
- **Step 4 does not need `rng` passed in.** Randomness is `(state.seed, state.rng_cursor)`, advanced
  inside the reducer (SPEC §10.7), so the actor never sources entropy. The pure crates cannot reach
  OS randomness or a clock at all (CLAUDE.md rule 4: their dependency lists and `clippy.toml`).
- **Step 6 appends after `reduce` succeeds.** The log is a log of *resolved* actions (SPEC §9.3:
  "Append-only action log per match"), so a fold of it never has to skip rejects.
- **Step 7 pushes two different objects.** `viewFor` is the filter; there is no "full state" frame and
  no debug mode that sends one.
- **Prompts are state, not callbacks** (SPEC §9.3). A choice mid-resolution sets `state.pending` and
  returns; the answer is another action through the same path. That is why a trap firing on the
  opponent's turn (BUILD e2e `03`) needs no special case in the actor: it is one more `reduce`.
- **Play-time choices travel in the `play` action** (R81), so zone, X, embiggen, Tribute, targets and
  modes do not pause resolution and do not round-trip.

### 5.2 Actor lifecycle

| Event | What the actor does |
| --- | --- |
| Room created | nothing yet; the row is `open` and no state exists |
| Second player joins | `createGame({ seed, decks })` then `beginGame`; status `live`; `started_at` and `ceiling_at` stamped |
| Both sockets attached | push `viewFor` to each; start the turn clock |
| One socket drops | start the grace timer, write `grace_deadline_at`, push the countdown to the other player; **the clock keeps running** (SPEC §9.5) |
| Reconnect inside grace | fresh `viewFor`, never a replay (SPEC §9.5); cancel the grace timer |
| Grace expires | submit `disconnectExpired` → a loss (R79) |
| Terminal state | `api::results::record_result` (`crates/server/src/api/results.rs`) writes one `results` row, applies the rating move when the match is ranked (R604), clears both `profiles.current_match_id` and any queued ticket — all in one transaction. The actor stays in the map, where a rematch's presence reads its sockets (R672), until a reaper tick finds `REMATCH_OFFER_TTL_MS` passed since the end and drops it (`Registry::reap_finished`), closing any socket still open with `MATCH_OVER_CLOSE_CODE` (R3694000). An actor rebuilt on a finished match counts that window from the rebuild |
| The result's write fails | tried again, `MATCH_RECORD_RESULT_ATTEMPTS` tries in all with a doubling wait from `MATCH_RECORD_RESULT_BACKOFF_MS`; if none lands, the match row stays `live` with both players in it, the actor is dropped from the map and both sockets close (1001), and the next socket rebuilds the actor, which writes the result as it arms (R1437) |
| A clock's action can't be written | its clock runs out again `MATCH_SERVER_ACTION_RETRY_MS` later until the row lands, the match ends or the actor stops; a new turn, an answered prompt, a closed mulligan window or a reconnect cancels it (R776000) |
| The log already holds the actor's next seq | `StoreError::SeqClash`: the actor is dropped from the map, both sockets close (1001), and the next socket rebuilds it from the log (R776000) |
| Process boot | nothing: no actor is rebuilt until a socket for its match arrives, when `actor/registry.rs` folds `(seed, decks, log)`, from the checkpoint the last drain, or every `MATCH_CHECKPOINT_MIN_ACTIONS`-th row as the match is played (#4224), stored when it passes (#1169); the rebuilt clock restarts the turn clock from full and keeps the ceiling from `started_at` |
| First socket on an actor while the other seat has never attached to it (a restart, a no-show) | start that seat's grace, a fresh 60 s whatever `grace_deadline_at` the restart left stored (R9584000); it expires as a loss like any other. A match no socket returns to is the reaper's ceiling draw (R112, R744) |
| Idle | The process has no hibernation; an actor with no sockets and an expired grace has already ended. The container stops once no request or socket has reached it for two minutes (`SLEEP_AFTER`, `apps/edge`), and the next request boots it, which is a process boot. On Durable Objects this row would read "hibernate". |

The actor reaches the world in four places only: the clock (`tokio::time`), its timers, the store's
`matches_append_actions`, and its two sockets. A Durable Object port would replace those four, not the
actor's logic.

### 5.3 Why the API routes share the process

They do not have to. They are stateless and could be Edge Functions. They share the process because:

- They call `jackioh_engine::validator` and the engine, crates of the same workspace that one binary
  links, so the server and the actor always run the same rules.
- A deck's capped upsert, the redemption transaction, the ticket claim and a series' compare-and-set
  need multi-statement transactions over `DATABASE_URL`, which is a server-only credential either way.
- Matchmaking's opportunistic pairing on enqueue (SPEC §9.5) wants to hand the paired match straight
  to a local actor.

If they are ever split out, nothing in the trust model changes: they would still hold the secret key
and still be the only writers.

### 5.4 The co-op actor and the watch socket

A co-op match (SPEC §13) has an actor of its own, `crates/server/src/duos/`, built as the match actor
is. It holds a `DuosState` in memory: two plain 1v1 `GameState`s, the duels, and the team life and the
round between them. It calls the engine only through its Duos functions (`duos_create`, `duos_begin`,
`duos_reduce`, `duos_legal_actions`, `duos_view_for`, `duos_fold`) and the AI
through `jackioh_ai::duos_decide`. Its loop is §5.1's with four seats:

- the seat comes from the verified token: the host is A1 and the guest A2, and B1 and B2, the AI
  team, are never a socket's;
- each applied action is appended to `duos_match_actions` and pushes `duos_view_for` with that seat's
  legal actions to both human sockets; a refused action answers `illegal_action` with its nonce and
  changes nothing;
- an AI seat that owes an action takes one every `DUOS_AI_STEP_DELAY_MS`, and a human seat past its
  grace is played the same way until it reconnects, its teammate told;
- a ping (SPEC §13.10) is shape-checked, rate-limited and relayed to the teammate's socket alone, and
  never reduced, logged or put in a view;
- a crashed actor folds its match back with `duos_fold`, and the end writes `duos_matches.result` and
  `ended_at` once and records the result for both humans, unranked.

A watcher (SPEC §9.5) attaches to a friend's live match, ranked or unranked, or co-op game, at `/ws/watch`. It
never sends an action: the server pushes it the friend's seat's `viewFor` (a co-op seat's `duos_view_for`,
held by the co-op actor, R2881000), each `SPECTATE_DELAY_MS` after the state it shows, ignores whatever it
sends after `hello`, and tells both players' own sockets how many watch. A friend's Battlegrounds game is
watched there too (R9939001): any living seat's `bg_view` as it was then, by the watcher's turn, with the players told
nothing.

---

## 6. Why `(seed, log)` is the source of truth

SPEC §9.3: "Seeded RNG only… `(seed, log)` reconstructs any match." The in-memory `GameState` is a
cache of a fold, not the record.

A Conquest series (R330–R338, R262–R263) sits above its games and is not folded: `series` is a row of
its own, written by compare-and-set on `version`, and each player's sealed pick for the next game is
in it before the pick is acknowledged (R331). Each of its games is an ordinary match with its own
`(seed, log)`, started only once both decks are picked (R338); the series records which match each
game was and which decks have won, and a game's result and the series' record of it commit in one
transaction (`crates/server/src/api/results.rs`). A sweeper runs the pick clock and starts a game whose picks are
in but whose match a restart left unstarted. Conquest reads which decks have won off the games the
row already recorded, so it needed no migration (R330, R337).

What this buys, in the order it will be needed:

1. **Crash recovery.** SPEC §9.5. The process restarts; the first socket for a live match folds
   its log back and re-arms its clocks, starting the grace of a seat that has not come back (R744).
   No snapshots to keep consistent, no half-written state. BUILD M6-T4's acceptance is exactly this:
   "killing the actor mid-game and reconnecting yields the same `viewFor` for both players."
2. **Determinism as a test oracle.** `hash_state(fold(seed, decks, log))` computed twice must match.
   BUILD's e2e `01` compares the final hash from a browser game against `jackioh replay`'s fold of the
   recorded actions; the fuzz gate folds every seeded game back and compares.
3. **Dispute resolution and balance telemetry.** ARCHITECTURE-CCG §2.2. A finished match's log is
   purged after `MATCH_ACTION_RETENTION_DAYS` (migration 0013), so card win rates are not derived
   from it later: as a match's result is written the server folds the log once through the
   engine's `summarize_game`, a fold its quests read too, and once the result is in keeps what the card statistics need as a `game_records` row
   (SPEC §9.11, R376). The fold is the instrumentation; nothing is added to the state or the log.
   The record is folded into the card statistics' totals as it is written (R1044000): a card's tallies
   are integer columns of `card_tallies` the fold adds to in SQL without reading them back, and the
   snapshot every figure is cut from reads them alone (R5366000, migration 0106); a version's rows are
   rolled up into one per play version, and deleted, once no figure reads it per version (R5368000,
   migration 0107).
4. **Replays for free.** A player's replay of their own game, and a friend's replay of one shared with
   them (SPEC §9.5), are folds of the kept log, sent as one seat's views.

What the database therefore stores per match, and nothing more:

| Column | Role in the fold |
| --- | --- |
| `matches.seed` | the only entropy in the system |
| `matches.p1_deck`, `matches.p2_deck` | the frozen decklists — SPEC §9.5: decks are frozen into the ticket (or dealt, in All Random, R258), never read from a saved deck at match start |
| `matches.catalog_version` | which card definitions the fold must use |
| `match_actions (match_id, seq, action)` | the ordered log; `seq` is assigned under a row lock |
| `match_actions (match_id, nonce)` unique | server-side dedupe so a retrying client is safe (SPEC §9.3) |

One thing sits beside the fold and plays no part in it: the match's `game_records` row, written once
its result is in (R376), with the mode read off the series, the room or the tickets that made the
match. Nothing on a match's own path reads or writes that table, so a server deployed before
migration 0014 is applied loses records (each logged as `game.record.failed`), never a match.

One snapshot, and only beside the log. ARCHITECTURE-CCG §2.2: "Append each action as it resolves;
don't persist snapshots. Periodic snapshots are an optimization for later if replay gets slow." A
30-player-turn cap (R2) bounds a log's length, so the only thing written beside the log
as a match is played is its checkpoint. Each
live match's actor stores one checkpoint every `MATCH_CHECKPOINT_MIN_ACTIONS` rows as played, and
the restart drain stores one per live match as before (`match_checkpoints`, migration 0042,
#1169, #4224), which the very next boot's rebuild resumes when every check passes, folding only
the rows after it, and otherwise ignores for the whole log, unless that fold refuses a row and the
checkpoint failed for its rules build alone (R8433000); a daily game stores one after every action
it logs (R8433001); a finished match drops it, and no replay reads it.

`match_actions` is append-only as a **database** property: `app.deny_row_mutation()` is attached
`before update or delete`. `collection_grants` gets the same trigger for the same reason.

A co-op match is folded the same way (SPEC §13.9): `duos_matches.seed` and `options` (the four decks,
the teams' rules and the AI seats' handicaps) with `duos_match_actions` reconstruct it through
`duos_fold`, its duel `d` seeded `{seed}:duel{d}`, and both tables stay out of every client's reach
for §3.1's reason. Its actor keeps a checkpoint as a match's does (`duos_match_checkpoints`, migration
0097, #4169), stored by the restart drain and also every `MATCH_CHECKPOINT_MIN_ACTIONS` rows while the
game is played, so a crashed actor's rebuild folds at most that many rows; one that fails a 1v1
checkpoint's checks is ignored for the whole log, and the end drops it. A co-op replay (`GET /api/duos/matches/:matchId/replay`) sends a human seat its own
Duos views, step by step, and nothing else.

A Battlegrounds lobby keeps no log: its row holds the lobby as its last phase left it, which a restart resumes from
(R9256002), and holds only the places once it is over.

---

## 7. The catalog

SPEC §9.4: "catalog is static, versioned, shipped with the client; stale catalog version is rejected
at save and queue."

| Copy | Lives in | Used for |
| --- | --- | --- |
| `crates/cards/catalog.json` | the repo, bundled into `apps/web` and compiled into the server and the WASM module | every card name, cost, stat and rules text the client renders |
| `crates/cards/src/scripts/*` | compiled into the engine wherever it runs: the server, and the browser's WASM module for hotseat and practice | what cards actually do |
| `public.cards` | Postgres | referential integrity for `collection`, and the server-side L6 check ("exists in the current catalog version and is not banned") |

`public.cards` is a projection, loaded by `jackioh-server seed-catalog`, which stamps
`catalog_version` on every row and writes the same value to `app.settings`. It is not a source of
truth for rules: the deck builder is fast because a collection read is a short list of
`(card_id, quantity)` and the card data is already in the bundle.

Version mismatch has one behavior everywhere: `app.assert_catalog_version` raises `update required`,
the server maps that to a 409 with the same message, and the client prompts a reload. Checked when a
deck is saved (SPEC §9.4); at enqueue the chosen deck or trio is checked against the current catalog
by L6, whatever version it was saved under (R253).

---

## 8. Env-var contract

Two disjoint halves. The rule is mechanical: **anything the browser needs is prefixed `VITE_` and is
public by construction; anything without that prefix must never appear in a client bundle.**

### 8.1 Public — shipped to the browser

| Variable | Value | Where it comes from |
| --- | --- | --- |
| `VITE_SUPABASE_URL` | `https://<ref>.supabase.co` | Dashboard → Project Settings → Data API → Project URL |
| `VITE_SUPABASE_PUBLISHABLE_KEY` | `sb_publishable_…` | Dashboard → Project Settings → API Keys → Publishable key |
| `VITE_AMPLIFY_BACKEND_URL` | optional, `https://….backend.amplify.app` | R9324005: the Amplify backend this build signs in with, in place of Supabase. Empty on both sites until each moves (#8149); the server's `AMPLIFY_BACKEND_URL` names the same one |
| `VITE_AMPLIFY_BACKEND_PUBLISHABLE_KEY` | optional | that backend's publishable key; public |
| `VITE_JLORE_LOGIN_URL` | optional, https, no path | R10222005: the Jlore Studios login this site signs in through, in place of its own sign-in page. Empty on both sites until players move (#10222); the server's `JLORE_LOGIN_URL` names the same one |
| `VITE_JLORE_ID_DOMAIN` | optional | the domain of that login's stand-in addresses, which are shown to nobody |
| `VITE_SERVER_HTTP_URL` | `https://jackioh.com` | the site's own origin: its Worker hands `/api/*` and `/ws/*` to the server (§4.2) |
| `VITE_SERVER_WS_URL` | `wss://jackioh.com/ws/match` | same host, WebSocket path |
| `VITE_SITE_ORIGIN` | `https://jackioh.com` | #696: the host the bundle is served from, named by its canonical links, sitemap and robots.txt; `apps/web/.env.production` for production, `apps/web/.env.staging` for staging; unset, `SITE_ORIGIN` |
| `VITE_AUTH_OAUTH_PROVIDERS` | optional, e.g. `google,github` | R666: the OAuth providers the sign-in screen offers, by Supabase's names (apple, azure, discord, facebook, github, gitlab, google, twitch, and `custom:roblox`, R3147000). Names only; unset offers none. Set it only once each named provider is enabled in the dashboard (§10, step 2) |
| `VITE_GOOGLE_CLIENT_ID` | optional, `<digits>-<id>.apps.googleusercontent.com` | R2983000: the Google web client ID listed under Client IDs in the Supabase project's Google provider. Set, with `google` in `VITE_AUTH_OAUTH_PROVIDERS`, `/login` draws Google's own button, which signs in on the site's origin by ID token; unset (or when Google's script is blocked), Google signs in through R666's redirect. Public; its `GOCSPX-…` secret stays in Supabase (§10, step 2) |

The client's catalog version is not a variable: the bundle reads it from
`crates/cards/patches/patches.json` when it is built, as the server compiles it in.

A publishable key is safe in a browser **because RLS is the access control**, not because the key is
secret. It maps to the `anon` role before login and `authenticated` after, and §3.2's matrix is the
whole of what it can reach. Legacy `anon` JWT keys still work and are compatibility only.

### 8.2 Server-only — never in a client bundle, never in git

| Variable | Required | Purpose | Where it comes from |
| --- | --- | --- | --- |
| `SUPABASE_URL` | yes | project URL for admin auth calls and the JWKS default | Dashboard → Project Settings → Data API |
| `SUPABASE_SECRET_KEY` | yes | `sb_secret_…`; maps to `service_role` and **bypasses every RLS policy** | Dashboard → Project Settings → API Keys → Secret key |
| `DATABASE_URL` | yes | direct Postgres; the transactions the Data API cannot express (§9.4 redemption, `saveLoadout`, §9.5 ticket claim) | Dashboard → Project Settings → Database → Connection string → URI |
| `DATABASE_POOL_MAX` | no (`10`) | #9580: the most connections the server's Postgres pool holds, 5 to 100; anything else refuses the boot | `docs/deploy-cloudflare.md` section 5, A busy day |
| `SUPABASE_JWKS_URL` | no | defaults to `${SUPABASE_URL}/auth/v1/.well-known/jwks.json`; verifies browser JWTs (RS256/ES256) | derived |
| `SUPABASE_JWT_SECRET` | no | legacy HS256 fallback; discouraged | Dashboard → Project Settings → JWT Keys |
| `CODE_PEPPER` | yes, ≥32 chars | HMAC pepper for `invite_codes.code_hash` and `code_attempts.ip_hash` | `openssl rand -base64 48`; rotating it invalidates unredeemed codes |
| `PORT` | no (8787) | listen port | — |
| `PUBLIC_ORIGINS` | yes | comma-separated allowed origins for CORS and the WebSocket `Origin` check | your web host |
| `NODE_ENV` | no (`development`) | `development \| test \| production` | — |
| `CATALOG_VERSION` | no | the catalog version this server accepts (§9.4) | the server always serves and stamps the version compiled into the binary, the newest entry of `crates/cards/patches/patches.json` (`cargo jackioh catalog-version` prints it); `release` stamps it on `public.cards`. neither deployment sets it, and a stale value only logs a warning, so a card patch never needs a hand edit anywhere (#488) |
| `E2E` | no (`0`) | BUILD M8's test-server mode; refused when `NODE_ENV=production` | — |
| `TRUSTED_PROXY_HOPS` | no (`0`) | R190: how many `X-Forwarded-For` entries, counted from the right, this deployment's own proxies write. The per-IP limits (§9.4 step 3, R157) key on that entry and ignore everything the caller wrote to its left; `CF-Connecting-IP` and `X-Real-IP` are never read. `0` to `5`; `0` (the default) ignores the header and keys on the socket's peer address, which is right with no proxy in front | `wrangler.jsonc` sets it to `1`, the one entry the site's Worker writes (`CF-Connecting-IP`), which can only over-group; set it to the count your own request shows in the `api.forwarded_for` log (§10, step 8); leave unset for a local server |
| `DEPLOYED_COMMIT` | no | the git commit this deploy was built from: the deploy names it (`wrangler deploy --var DEPLOYED_COMMIT:<sha>`), the site's Worker passes it to the container, and it is unset anywhere else. `GET /api/catalog`, `/healthz` and `/readyz` report it in the `x-deployed-commit` response header (the body is untouched, R163); the deploy jobs' live checks wait for it, and the Worker stops a container whose `/healthz` names another, so a deploy reaches the running server. Only a hex SHA is kept | set by the deploy; leave unset for a local server |
| `LADDER_BOTS` | no (`off`) | R1453, R1454, R1452, R641000: `on` seats a ladder bot, which this process plays itself, against a ranked ticket of any mode that waited past its fallback time with no person inside its window (a Conquest ticket's in a series), and sizes the bot pool at boot and hourly. Off unless `on`: unset or `off` seats no bot and keeps no pool, and any other value refuses the boot | the operator; turning it on wants a host with room for the AI's search beside the matches, such as the container's `basic` instance (`wrangler.jsonc`) |
| `BATTLEGROUNDS` | no (`off`) | R9249050: `on` opens the Battlegrounds mode; closed, its every route is a 404. `on` in production and in staging (wrangler.jsonc); end-to-end mode has it on |
| `GUEST_PLAY` | no (`off`) | R10417000: `on` lets a visitor get a device account with no sign-up; off, its routes are 404 | `wrangler.jsonc`, `off` on both sites |
| `TURNSTILE_SITE_KEY`, `TURNSTILE_SECRET_KEY` | with `GUEST_PLAY` | R10417002: the Turnstile widget's public key and its secret; with one missing the server starts and makes no device account | Cloudflare → Turnstile, a widget for each site (`docs/deploy-cloudflare.md` §3) |
| `JLARDS` | no (`off`) | R10375003: `on` opens Jlore Jlards; closed, `jlards` is a mode the server does not know. `off` in production and `on` in staging (wrangler.jsonc); end-to-end mode has it on |
| `PLAYER_RESEND_API_KEY` | no | SPEC §9.13, #3727: a Resend key with Sending access for jackioh.com, apart from the alerts' `ALERT_RESEND_API_KEY`, for the daily games' "your move" emails; unset, no player is emailed | Resend → API Keys, once its domain is verified; `wrangler secret put` per environment (`docs/deploy-cloudflare.md` §3) |
| `VAPID_PRIVATE_KEY` | no | SPEC §9.13, #3727: the daily games' Web Push signing key (RFC 8292), the raw P-256 private scalar in base64url; unset, or no pair with `VAPID_PUBLIC_KEY`, no push is sent | generated once per environment (`docs/deploy-cloudflare.md` §3); rotating it orphans every device's subscription |
| `VAPID_PUBLIC_KEY` | no | its public half, the raw uncompressed point in base64url. Public by nature: the browser subscribes with it, read from `GET /api/daily/settings` rather than a `VITE_` variable, so the pair is set in one place and never drifts | generated with the private key |
| `DEV_TOTALS_URL` | no | R8150003, #8150: where the site serves its development statistics files; set, the development games' totals are read from them and the live games' from the database; unset or empty, the database's are read whole | the site's own address for its statistics files, in `wrangler.jsonc`'s `vars`; empty until the deploy serves them |
| `DEV_PROFILE_IDS` | no (none) | SPEC §14.10, R1300000: the dev accounts, comma-separated profile ids; `/api/auth/me` says `isDev` to a listed account, which may use the `/api/dev/*` tools on its own economy (under `E2E=1` the `e2e-econ` fixture is one too, R1310004). Only the server's boot reads it: since no catalog stamp grants anyone (R1310001), `seed-catalog` does not. A malformed id refuses the boot, naming it; the boot logs only how many are listed | the operator: each developer's account secret ID, from `/account` → "Sign-in & security" → "Reveal"; leave unset for a local server without dev tools |

`crates/server/src/env.rs` loads these from the process environment (the binary reads no `.env`
file), reports **every** missing or malformed variable in one error naming where to get each, and
never logs a secret value — not even truncated. It exports `PUBLIC_ENV_VARS` and
`SERVER_ONLY_ENV_VARS` so a test can assert the halves never cross. Template:
`crates/server/.env.example`. Under `E2E=1` the Supabase, database, pepper, origin and catalog
variables fall back to fixture placeholders, so `E2E=1 jackioh-server` boots with nothing else set.
Nothing in the image needs Node: `NODE_ENV` keeps its name only because the server still reads it,
to refuse `E2E` in production.

Two things that are **not** env vars, deliberately:

- **R79's lifecycle values and §9.12's ranked numbers** — turn clock, prompt clock, grace,
  ceiling, room-code length, the Glicko-2 start and the ladder's tier and season constants
  (R603–R609), and the ladder bots' strengths, fallback times, pool size and think times
  (R1453, R1454, R1452); `LADDER_BOTS` only switches the bots on. They are gameplay, so they are named constants in `crates/server/src/config.rs` and
  change only with a code change and a review. BUILD §2 requires exactly that.
- **The code pepper in Postgres.** Hashing happens in the server, so the pepper never reaches the
  database and `invite_codes` only ever holds `code_hash`. A database dump therefore does not yield a
  single redeemable code.

---

## 9. Local versus hosted

The same four SQL files, the same server, two connection strings.

| | Local | Hosted |
| --- | --- | --- |
| Postgres + Auth + Data API | `supabase start` (Docker) | the Supabase project |
| API URL | `http://127.0.0.1:54321` | `https://<ref>.supabase.co` |
| `DATABASE_URL` | `postgresql://postgres:postgres@127.0.0.1:54322/postgres` | Project Settings → Database → URI |
| Studio | `http://127.0.0.1:54323` | the dashboard |
| Outgoing email | captured locally at `http://127.0.0.1:54324`, nothing is actually sent | your SMTP provider; configure it before inviting anyone, because §9.4 requires a verified email before redemption |
| Keys | printed by `supabase start` | Project Settings → API Keys |
| `jackioh-server` | `cargo run --release -p jackioh-server`, with the environment exported | the Docker image in a Cloudflare container, behind the site's Worker |
| `apps/web` | `pnpm --dir apps/web dev` (Vite, :5173) | static bundle on a CDN |

Notes:

- **The email step is the one real local/hosted difference.** SPEC §9.4 requires a verified email
  before redemption, which means a hosted project needs working SMTP before the first invite goes
  out. Locally, click the link in the captured mail UI. `[auth.email] enable_confirmations` in
  `supabase/config.toml` controls it; leave it **on**, because turning it off locally makes the gate's
  step 1 untestable.
- **Connection modes.** `migrate` takes its advisory lock with `pg_advisory_xact_lock` inside
  each migration's transaction, never as a session lock, so it runs over either a **session-mode**
  connection (the direct `:5432` URI, or Supavisor's session port) or a transaction-mode pooler.
  That matters because the image's `release` (migrate, then seed the catalog) runs before every
  boot of the container over the server's own `DATABASE_URL`, and a session lock taken
  through a transaction-mode pooler stays held on a pooled backend, where the next deploy's runner
  could wait on it forever. The runtime server is fine on either; transaction-mode pooling is the
  cheaper default for it.
- **Migrations run as a role that is not a superuser.** On Supabase the role `DATABASE_URL`
  names is not a superuser, so a migration must not need one: no `set` clause on a function for a
  custom parameter (Postgres 15+ refuses it; set it with `set_config()` in the body, as 0013 does),
  no `alter system`, no extension only a superuser may create. `crates/server/tests/deploy/rehearse.sh`
  applies every migration as such a role; the sql and db suites migrate as a superuser and cannot tell.
- **Deploys bring the database along.** Steps 4 and 6 of the checklist below run on every boot of
  the container, so a deploy that ships new migrations or a new card patch applies them and reseeds
  at its catalog version before the server listens. Both are idempotent. A failure exits the
  process, and with one container there is no previous instance to keep serving, so the server is
  down until a fixed deploy: CI's `db` job boots the image against Postgres
  (`crates/server/tests/deploy/rehearse.sh`) on every change to the migrations or the image, which
  catches such a failure before any deploy. A deploy that bumps
  the game's **minor** version also opens a new ranked season (R609): the first boot opens it and
  runs the soft reset itself, so the operator's part is only the rehearsal —
  `jackioh-server season-start --dry-run` against a copy of the live data beforehand, which prints
  the report and rolls back (`crates/server/README.md`).
- **Exposed schemas.** Confirm `app` is not in the Data API's exposed schema list — `[api] schemas`
  in `supabase/config.toml` locally, Project Settings → Data API in the dashboard. The default
  (`public`, `graphql_public`) is correct. If `app` is ever exposed, every `SECURITY DEFINER` function
  in it becomes an HTTP endpoint.
- **Supabase CLI users.** The canonical SQL is at `crates/server/migrations/` per BUILD §1. The
  CLI only reads `supabase/migrations/<timestamp>_<name>.sql`, so if you want `supabase db push` and
  `supabase db reset`, add `supabase/migrations/` entries that are symlinks or `\i` includes pointing
  at the canonical files, and keep the ordering identical. The bring-up checklist below uses the
  repo's own runner instead, so this is optional.

---

## 10. Bring-up checklist

From nothing to two browsers in a room-code match. Steps 1–8 are the "hand over the keys" path; a
step that is not yet implemented says which BUILD task delivers it.

1. **Create the Supabase project** (or run `supabase start` for local). Note the project URL, the
   publishable key and the secret key. Confirm Project Settings → Data API exposes `public` and
   `graphql_public` only.
2. **Enable email/password auth with confirmations.** Auth → Providers → Email: enabled,
   "Confirm email" on. Hosted: configure SMTP now. SPEC §9.4 makes a verified email a precondition of
   redemption, so this is not optional. Supabase refuses a password over 72 bytes, counted in bytes as
   bcrypt reads them, which is the client's own limit (`AUTH_PASSWORD_MAX_LENGTH`; #4000). Leave SSO
   (SAML 2.0) off: nothing here uses it, and both projects had it off on 2026-11-16 (#4001).
   Then Auth → URL Configuration, which decides where every emailed link lands:
   - **Site URL:** the site's origin (`site_url` in `infra/supabase.json`). Left at its default
     (`http://localhost:3000`), every confirmation and reset link pointed at the reader's own machine.
   - **Redirect URLs:** each site's `<origin>/login` (`uri_allow_list` in `infra/supabase.json`), and
     `http://localhost:5173/login` for local development. The client
     asks for `<origin>/login` on every mailer (`authRedirectUrl`, B35), and the provider honors it
     only when it matches this allow-list, falling back to the Site URL otherwise.
   The mail templates are `infra/email-templates/` (R3024000), since a mail scanner opens links by
   itself: each link opens `/login`, which waits for a press, and only that goes on to Supabase. `cutover.yml`'s
   `email-links` step writes a project's templates once its site serves that button; written sooner, every
   link would land on nothing.
   The links are PKCE links (R323): the mailers send a `code_challenge`, the link comes back to
   `/login?code=…`, and the browser that asked exchanges the code for a session with the verifier
   it kept. A link opened on another device confirms the address and asks for a sign-in (R324).
   No Supabase setting needs changing for PKCE.

   The further ways in (issue #267, R664–R666) need these dashboard steps, done by a person:
   - **Email sign-in link and code (R664).** Auth → Emails → Templates → **Magic Link**: the
     template must carry both the link and `{{ .Token }}` (the code), since the screen offers both; the
     default template has the link only. `infra/email-templates/magic_link.html` has both.
     Auth → Providers → Email: keep **Confirm email** on, and leave the email OTP expiry at its
     default (3600 s) or shorter. Nothing else changes: the link returns to `<origin>/login`, which
     the Redirect URLs above already allow, and it is a PKCE link (R323).
   - **Two-step sign-in (R665).** Auth → Multi-Factor: **TOTP (App Authenticator)** enabled (it is
     on by default on a new project). Leave phone MFA off: the client offers only an authenticator
     app, and the server's `aal2` rule counts only a verified TOTP factor. Supabase Auth never records
     a used code: its v2.197.0 takes the same code again in a new challenge for about 90 seconds
     (#4003; issue #4041 accepts the window: exploiting it needs the account's password and a live code seen within about 90 seconds, and the revisit is the MFA verification attempt hook if the projects move to a plan that offers it).
   - **OAuth providers (R666),** for each provider wanted: create an OAuth app at the provider
     (Google Cloud console, GitHub developer settings, Discord developer portal, …) whose
     authorised redirect URI is `https://<ref>.supabase.co/auth/v1/callback`; then Auth → Sign In /
     Providers → the provider: enabled, its client id and secret pasted in (they stay in Supabase,
     never in this repository or a `VITE_` variable). Then add the provider's name to
     `VITE_AUTH_OAUTH_PROVIDERS` in `apps/web/.env.production` (and `apps/web/.env.staging` for
     staging) and let the web app rebuild. The provider returns to `<origin>/login`, already in
     the Redirect URLs. Keep Supabase's default **automatic linking** (an OAuth sign-in whose
     *verified* address matches an existing account signs into that account), and enable only
     providers that report whether an address is verified (all eight the client names do). Leave
     "Allow manual linking" on: `/account` links and unlinks a provider for a signed-in player (R3025000),
     `security_manual_linking_enabled` in `infra/supabase.json`.
     Before the first provider goes live, check one thing by hand on the project: sign up with a
     password for an address you own and do not confirm it, then sign in with the provider for the
     same address, then try the password. If the password still signs in, Supabase kept an
     unconfirmed account's password through linking (a pre-account takeover); do not enable
     providers until that is resolved.
     Microsoft (`azure`, which `OAUTH_PROVIDER_LABELS` still names) stays off in both projects: it is
     the provider the nOAuth attack was found on, where an `email` claim a user can set to any address
     was trusted as their identity. Before turning it on, repeat #4002's check on staging: make an
     email-and-password account for an address, then sign in with Microsoft for that same address. The
     Microsoft sign-in must not land in the existing account unless Microsoft truly verified the
     address; if it does, leave Microsoft off.
   - **Roblox (R3147000),** a custom OIDC provider, since Supabase has no built-in one: at
     create.roblox.com → Creations → OAuth 2.0 Apps, an app with the scopes `openid` and `profile`
     and the redirect URL `https://<ref>.supabase.co/auth/v1/callback` (each project's own); then
     Auth → Sign In / Providers → Custom Providers → a new OIDC provider with the identifier
     `custom:roblox` exactly (the client sends that name, and it cannot be changed later), the issuer
     `https://apis.roblox.com/oauth/`, the app's client id and secret, and the scopes `openid profile`.
     Keep those two scopes: Roblox names an address only for its `email` scope, so with `openid profile`
     alone its sign-in carries none and never matches an account by one (#4002; asking for `email` would
     let automatic linking join a Roblox sign-in to the account holding that address):
     a Roblox sign-up is a new pending account with no address, which adds one on the code screen
     (R3147001), and a player who already has an account links Roblox from `/account` (R3147002).
     Both projects have it (#3147).
   - **Google's own button (R2983000).** So that Google's sign-in screen names the site
     (`jackioh.com`, `staging.jackioh.com`) rather than `<ref>.supabase.co`: on the Google Cloud OAuth
     client each project already uses for Google, add the site's address (`https://jackioh.com`,
     `https://staging.jackioh.com`) to **Authorized JavaScript origins**; in the project's Auth →
     Sign In / Providers → Google, keep that web client ID in **Client IDs** and **Skip nonce check**
     off; then put the client ID (public) in `VITE_GOOGLE_CLIENT_ID` in `apps/web/.env.production`
     (and `apps/web/.env.staging` for staging) and let the web app rebuild. Until it is set, Google
     signs in through R666's redirect.
3. **Fill the server environment.** `cp crates/server/.env.example crates/server/.env` and set
   `SUPABASE_URL`, `SUPABASE_SECRET_KEY`, `DATABASE_URL`, `CODE_PEPPER` (`openssl rand -base64 48`),
   `PUBLIC_ORIGINS` and `CATALOG_VERSION` (`cargo jackioh catalog-version`). The binary reads only its
   environment, so export the file into the shell that runs it: `set -a; . crates/server/.env; set +a`.
   Then `cargo build --release -p jackioh-server`; the steps below run `target/release/jackioh-server`.
4. **Apply the migrations.** `target/release/jackioh-server migrate`, which applies every file in
   `crates/server/migrations/` (compiled into the binary) in order — `0001_profiles_and_invites.sql` → `0002_collection.sql`
   → `0003_loadouts.sql` → `0004_matches.sql` → `0005` → `0006` → `0007_decks_and_trios.sql` →
   `0008_queue_modes.sql` → `0009_series.sql` → `0010_jlockeed_tag.sql` →
   `0011_tutorial_progress.sql` → `0012_account_deletion.sql` → `0013_retention_purge.sql` →
   `0014_game_records.sql` → `0015_classic_sets_tags.sql` → `0016_catalog_growth_grants.sql` →
   `0017_last_boards.sql` → `0018_player_settings.sql` → `0019_hero_portraits.sql` →
   `0020_plague_tag.sql` → `0021_player_stats.sql` → `0022_ranked_ladder.sql` →
   `0023_rematch.sql` → `0024_glitch_boards.sql` → `0025_patch_retcon.sql` →
   `0026_catalyst_prime_acclaimed_tags.sql` → `0027_lean_newest.sql` → `0028_usernames.sql` →
   `0029_play_telemetry.sql` → `0030_meditative_set.sql` → `0031_meditative_endings.sql` →
   `0032_ladder_bots.sql` → `0033_bot_trios.sql` → `0034_account_consent.sql` →
   `0035_replay_final_hash.sql` → `0036_lean_set.sql` → `0037_custom_cards.sql` → `0038_social.sql` →
   `0039_duos.sql` → `0040_moderation_switch_grant.sql` → `0041_card_totals.sql` →
   `0042_match_checkpoints.sql` → `0043_meditative_plus_set.sql` → `0044_deck_cosmetics.sql` →
   `0045_economy.sql` → `0046_dev_accounts.sql` → `0047_practice_seeds.sql` →
   `0048_game_record_builds.sql` → `0049_version_retcon.sql` → `0050_going_live.sql` →
   `0051_duos_seats_set_null.sql` → `0052_bot_rating_generation.sql` → `0053_bot_grind.sql` →
   `0054_seat_epoch.sql` → `0055_deck_size_25.sql` → `0056_foreign_key_indexes.sql` →
   `0057_portrait_cosmetics.sql` → `0058_terminus_quest_otherworldly_other_origins_jelly_bean_tags.sql` — and
   records them in
   `app.migrations`. Expected result: 63 tables in `public`, all with RLS enabled, plus the private
   `app` schema. On a project that already had
   loadouts, 0007 turns each into three saved decks and a trio named "My trio" (R254) and leaves the
   loadout tables where they are. 0010 only widens the `cards` tag check, so `seed-catalog` can
   write #13 and #14's Jlockeed tag (R278). 0011 adds `tutorial_progress` and its one write path,
   `app.merge_tutorial_progress` (R320); it needs nothing else from the bring-up. 0014 adds
   the server-only `game_records` (R376); `stats-cards` reads it and
   `stats-import` loads an AI development run into it (R377, R378). Patch v0.2.0 adds three: 0015
   widens the `cards` tag check with Book, Pancake and AI (B2.4); 0016 granted every active account
   the cards a new catalog version adds when `seed-catalog` stamps it (R481), until 0050 dropped
   it; and 0017 adds the
   server-only `last_boards` and each match's starting boards for C+ #29 Portal to the Past (R417,
   R565). 0018 adds `player_settings` and its one write path, `app.merge_player_settings` (R633,
   R634), which keeps a player's game settings on the account; like 0011 it needs nothing else from
   the bring-up. 0022 is the ranked ladder (R603–R612): Glicko ratings go fractional and gain the
   deviation and volatility columns, `matches` and `series` gain their `ranked` flag, and the four
   server-only tables land — `seasons`, `season_ranks`, `bot_ratings`, `rated_games`. On a project
   that already has players it also narrows the client grants on `profiles`, `tickets` and
   `results` to column whitelists, because the hidden rating may never reach the client (R612);
   nothing else in the bring-up changes. 0023 adds `matches.mode` and `matches.stake` for
   rematches (R672): only a rematch writes them, older rows keep deriving their mode. 0025 renames
   every row a database filed under the card patches' old names to their new ones (R743); on a new
   project it changes nothing. 0026 only widens the `cards` tag check again, with patch v0.2.Y's
   Catalyst, Prime and Acclaimed, as 0020 did with Plague. 0027 adds `tickets.lean_newest` and
   `matches.room_lean_newest`, where All Random's "More cards from the newest set" waits for the deal
   (R1372); both default to false, so nothing is backfilled. 0028 gives every profile a username
   (R1432–R1436): it replaces `profiles.display_name` with the base name, its key, its tag, the time
   of the last change and whether the prompt was answered, names every existing profile `Player#n`
   in order of sign-up, and names every new one the lowest free `Player#n` by trigger (since 0136
   under a lock on that number alone, so sign-ups never wait for each other; since 0148 a device
   account is `Guest#n`, R10417000); a client
   reads its own row's username columns and writes none of them. It only adds: `display_name`,
   which no server reads from 0028 on, stays for the deploy before it, which reads it until the new
   one serves, and a later migration drops it. 0029 adds the three server-only play telemetry tables
   of R1442, `action_timings`, `emote_events` and `match_signals`, which no client role may read or
   write: the retention purge gains a third cutoff that deletes a match's telemetry once
   `PLAY_TELEMETRY_RETENTION_DAYS` days have passed since it ended, and deleting an account deletes
   the rows of every seat it held. 0013's two-cutoff purge stays beside the new one for the server
   a deploy replaces. 0030 comes with the patch that ships the
   Meditative set (R1420): it widens the `cards` tag check once more, with the set's one new tag,
   Wincon, so `seed-catalog` can write its 102 cards and 30 tokens (R1411). 0031 puts the results' and the
   rated games' reason checks back with the set's two endings, `alt-win` and `won-by-effect`, so a game the
   set ends records its result (R1412). 0032 is the ladder bots
   (R1453, R1454, R1452): `profiles.kind`, `human` for every existing profile and `bot` for a ladder bot's,
   which no client role may read; the server-only `bots` table, one row per bot's profile, with RLS
   on and no policy or grant; and the profile's foreign key to `auth.users` swapped for triggers, so
   inserting a person's profile still needs its auth user and deleting an auth user still deletes
   its profile, while a bot's profile needs none. It also limits the launch collection's backfill,
   which every catalog stamp ran (0016) until 0050, to people's profiles, since a bot owns no collection
   (R1454). It creates no bot: the server sizes the pool only while `LADDER_BOTS` is `on` (§8.2).
   0033 adds `bots.trio` and `bots.trio_catalog_version`, the Conquest trio the pool deals each bot
   and the catalog it was dealt for (R641000); the table stays server-only and no row is backfilled.
   0034 adds the two server-only consent tables (R757000, R757001), with RLS on and no policy or
   grant: `age_checks`, one row per account that passed the age screen (when, and the minimum it
   was checked against, never a birth date), and `terms_acceptances`, one row per account and
   version of the Terms and the Privacy Policy it agreed to. It gives every person's account that
   already exists a `baseline` record dated at its sign-up, so each such account is asked to agree
   to the terms in force on its next visit; an account already active is not asked its age.
   0035 adds the nullable `matches.final_hash`, the final state's hash a match's result records for
   its replay (R768); older matches keep none and their replays are held to their results rows.
   0036 lets "More cards from" pick the set (R924000): `tickets.lean_set` and
   `matches.room_lean_set` hold the pick as text, `newest` for every row 0027's boolean had on and
   null for the rest. It only adds: 0027's columns stay, unread, for the deploy before it.
   0037 adds `custom_cards`: an active account's custom cards, which their owner reads and
   no client role writes, written by the server through `app.create_custom_card` (under the cap,
   `max_custom_cards` in `app.settings`) and `app.update_custom_card` (a compare-and-set on the
   card's version); deleting an account deletes its cards. It needs nothing else from the bring-up.
   Custom cards were removed (#2956), and 0082 drops the table, the two functions and the cap.
   0038 adds Play together's eight tables (SPEC §9.4, §9.5): `friend_requests`, `friendships`,
   `blocks`, the server-only `presence`, `challenges`, `chat_messages`, `chat_reports` and
   `replay_shares`, each readable only by its own players, and `profiles.allow_spectators`, on by
   default, which nothing read after R2615000 and 0073 drops (#2620). 0039 adds the co-op tables (SPEC §13.9): `duos_rooms`, which a room's two people read but
   its frozen deck choices, and the server-only `duos_matches` and `duos_match_actions`. A room goes
   with an account that is deleted (and, until 0051, so did a co-op match); neither needs anything
   else from the bring-up. 0045
   adds the economy's fifteen tables (SPEC §14.11): each holding (Jlore, packs and tokens, pity and
   the bars, set tracks, quests, owned cosmetics) beside its append-only ledger, which its own
   account reads and no client role writes, and `cosmetics`, which step 6 fills; `collection_grants`
   gains its `dev` mark (§14.10). 0047 adds the server-only
   `practice_seeds` (SPEC §14.8, #1303): the seeds a practice game's claim is checked and paid on,
   each once; a seed goes with an account that is deleted, and needs nothing else from the bring-up.
   0050 is going live (SPEC §14.12, R1310000–R1310002): `app.settings.starter_cards`, empty until
   step 6 writes it; the activation grant now grants one copy of each non-token card of the current
   version that list names (R111); the catalog stamp's grant (0016, 0032, 0046) is dropped, so a
   stamp grants nobody (R1310001); every economy ledger takes the reason `launch`; and, once per
   database (`app.settings.economy_launched`), every account keeps its cards while its Jlore, packs,
   tokens, counters, tracks, held quests and full arts are zeroed by offsetting `launch` rows
   (ref `launch:0050`) and its quest schedule is cleared (R1310002). On a new project it zeroes
   nothing. 0051 gives a co-op seat 0012's rule for a 1v1 seat (R1497000): a deleted account's seat
   on a finished co-op match empties while the match, its result and its log stay for the teammate,
   and a delete that would empty a seat of a live one raises. 0052 gives each `bot_ratings` row the
   AI generation it was last rated on (R1560000), which the server alone writes; no step of the
   bring-up fills it. 0053 adds `bots.grinding` and `bots.grind_wins` (R1555000).
5. **Verify the invariants before trusting anything.** `sh crates/server/tests/sql/run.sh` runs all of
   §12's checks against a throwaway Docker Postgres, which is the fast way to confirm the migrations
   are intact before you point them at a real project. Against the project itself, in Studio's SQL
   editor:
   - `select relname from pg_class c join pg_namespace n on n.oid = c.relnamespace where n.nspname = 'public' and c.relkind = 'r' and not c.relrowsecurity;` → **must return zero rows.**
   - `select count(*) from public.decks;` → three per loadout that existed before 0007 (R254).
   - `insert into public.collection …` as an `authenticated` user → must be refused. There is no
     policy, so there is no path (§9.4).
6. **Seed the catalog.** `target/release/jackioh-server seed-catalog`. It writes the catalog compiled
   into the binary, `crates/cards/catalog.json` (BUILD M4-T1, M9-T1). Check `select count(*) from public.cards;` → the entries
   `cargo jackioh catalog check` counts on its second line (`<n> entries (<cards> cards + <tokens> tokens)`:
   every card and token of the ten shipped sets, spec §8) and `select app.catalog_version();` → your
   `CATALOG_VERSION`, the latest card patch's version (R388).
   In the same transaction it writes the cosmetics registry compiled in, `crates/shared/cosmetics.json`
   (R1295000), into `public.cosmetics`: `select count(*) from public.cosmetics;` → 12. Before its
   stamp it writes the starter cards (`STARTER_CARDS`, R1310000) into `app.settings`:
   `select jsonb_array_length(value) from app.settings where key = 'starter_cards';` → 39.
7. **Mint an invite code.** `target/release/jackioh-server mint-code`. It generates 16 characters
   from `CODE_ALPHABET`, formats them `XXXX-XXXX-XXXX-XXXX`, HMACs with `CODE_PEPPER` and inserts
   only the hash (§9.4). The plaintext goes to stdout **once** — the database cannot give it back —
   and the metadata to stderr, so `jackioh-server mint-code > code.txt` captures the code alone. `--max-uses=N`
   (default 1, R161) and `--expires-in-days=N` (default never) are the options; for two accounts on
   one code, `--max-uses=2`. Check `select count(*) from public.invite_codes;` → 1.
   `mint-code` (`crates/server/src/cli/mint_code.rs`) validates the whole environment through
   `load_env` rather than the two variables it reads, because a `CODE_PEPPER` that differs from the server's mints a well-formed
   code that nobody can ever redeem.
8. **Start the server and the client.** `target/release/jackioh-server` and
   `pnpm --dir apps/web dev`. The server must refuse to start with a missing env var, naming it.
   Behind a proxy (the site's Worker), calibrate `TRUSTED_PROXY_HOPS` (R190) from the `api.forwarded_for` log
   lines. The server logs one each time a request carries fewer `X-Forwarded-For` entries than any
   before it (`fewestEntries`, next to the configured `trustedProxyHops`, and never an address). A
   caller can add entries on the left but can never remove the ones the deployment's proxies
   append, so the lowest count is the number of hops those proxies add. So:
   1. Right after a deploy, send a request of your own that carries no `X-Forwarded-For`
      (`curl https://<service>/api/catalog`) and read the `fewestEntries` its line shows.
   2. Set `TRUSTED_PROXY_HOPS` to exactly that count (`wrangler.jsonc`'s `vars`), and redeploy. The
      Worker replaces the header with the one address Cloudflare saw, which gives 1; if the
      container's own ingress appends an entry, it is 2. `wrangler.jsonc`'s 1 is only the safe
      starting point: with 2 hops and 1 trusted, every caller shares the ingress's per-IP bucket,
      so §9.4 step 3's limit could refuse strangers.
   3. Keep an eye on later lines. A `fewestEntries` below the configured count means a path with
      fewer proxies (lower the setting to it). A higher count on its own proves nothing: a caller can
      write extra entries, so never set the hops above the lowest count any request has shown, since
      trusting a caller's entries hands the per-IP key back to the caller.
9. **Sign up two accounts** (BUILD M6-T1). Each gets a `profiles` row at `pending` from the
   `auth.users` trigger. Verify both emails. Confirm a pending account gets 403 from
   `/api/collection`, `/api/decks` and `/api/queue`.
10. **Redeem a code on each** (BUILD M6-T1). `status` flips to `active`, the activation trigger fires
    the launch grant, and `select profile_id, count(*) from public.collection group by 1;` shows
    the 50 starter cards for each profile (R111, R1310000, R1705002), and `select profile_id, jlore from
    public.wallets;` 100 Jlore each, the newest set's track's first level, which the redemption pays
    (§14.7). Confirm the three failure kinds — missing, expired, exhausted — return the
    identical message.
11. **Build a deck on each** in `/decks` (R250). It saves as you go, whether or not it is finished;
    `/play` shows whether it can be queued and, if not, the validator's reason, naming the deck and
    the card: a deck of cards outside the starter cards saves, and its queue is refused under L5.
    `jackioh-server seed-accounts` gives its accounts every card, three starter decks and a trio
    instead.
12. **Create a room** (BUILD M6-T4). `POST /api/rooms { mode: "bo1", deckId }` → a 6-character code
    from `CODE_ALPHABET` (R79). A `matches` row appears at `status = 'open'` with p1's frozen deck.
13. **Join it from the second browser.** `POST /api/rooms/:code/join { mode: "bo1", deckId }` claims
    the open row atomically, sets p2 and makes it `live`. A Conquest room makes a series instead,
    and both players pick their first deck on `/series/:id` (R331, R264).
14. **Play.** Both sockets connect with their JWTs, the actor calls `createGame` and `beginGame`, and
    each player gets their own `viewFor`. Every action appends one `match_actions` row and pushes two
    views. **This is the milestone: a working room-code match.**
15. **Prove the log is the truth.** Kill the server mid-match and restart it: both players reconnect
    to the same `viewFor`, rebuilt by folding `(seed, log)` (BUILD M6-T4 acceptance).
16. **Finish the match** and confirm one `results` row, both ratings recorded unchanged (a
    room-code match is unranked, R604; a queue-paired one would show them moved by the Glicko-2
    update, R603), both `profiles.current_match_id` cleared and both players queue-eligible
    again (BUILD M7-T2).

---

---
