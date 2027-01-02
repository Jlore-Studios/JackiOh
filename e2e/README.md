# `e2e/` — the Cypress suite

The end-to-end specs are the files of `cypress/e2e/*.cy.ts`, numbered by the work that added them: BUILD M8's `01`–`17`, `18`–`28`, patch v0.2.0's `29`–`32`, the Card Almanac's `33`, the public Statistics page's `34`, the settings dialog's `35`, the Meditative play-through's `36` (three files, `36-meditative-play-through`, `-1` and `-2`, which share the cards between them, #10457), the rematch offers' `37`, the accessibility check's `38`, the replays' `39`, Duos co-op's `41`, Play together's `42`, the preview rings' `43`, watching a friend's `44`, the economy loop's `45`, every menu on one screen's `46` (two files, `46-menus-fit-one-screen` and `46-menus-fit-one-screen-1`, which share the window sizes between them, #10196), the tap areas' `47`, the tutorial's final exam's `48`, the busy board's frame probe `50` (below), the menus' shell's `51`, daily games' `52` and `53`, the private lobby's `54`, the 2v2 lobby's `55`, the Play hub's `56-play-hub` and the board notices' overlay's `56-board-notices-overlay` (two unrelated files share the number `56`; neither was renumbered), the inbox's `57`, the notification feed's `58`, the Infinite Assault's `59`, the dungeon run's `60-dungeon-run`, the Format picker's `61-formats`, every screen by keyboard and screen reader's `62-keyboard-and-landmarks`, the in-game chrome's overlays' `63-board-chrome-overlay`, the legibility benchmark's `64-legibility` (below), the Puzzles' `65-puzzles`, Battlegrounds' `66-battlegrounds`, the start's language retry's `67-language-retry`, Battlegrounds against the server, `68-battlegrounds-online`, the hand of emotes, `69-emote-hand`, a Radiant Jogg's Box's casts shown one by one, `69-effect-chains` (below; two unrelated files share the number `69`), the wardrobe's, `70-wardrobe`, a public page whose engine does not load, `70-engine-not-loaded` (two unrelated files share the number `70`), playing with no account, `71-guest-play` (below), Battlegrounds with no account, `72-battlegrounds-guest` (below), Jlore Jlards against the AI, online and closed, `73-jlards-practice`, `74-jlards-online`, `75-jlards-closed` and `76-jlards-levels` (below), a fixed line of a Jlards game on the dev harness, `73-jlards-game`, and Battlegrounds' puzzles, `73-battlegrounds-puzzles` (below; three files share the number `73`). The component specs are the files of `cypress/component/*.cy.tsx`. `ls` them for the list: this file states no count of either.

Cypress runs against `apps/web` in `E2E=1` mode: the `/dev/hotseat` route for the local specs and
a test server with fixture accounts for the networked ones, the Rust `jackioh-server` started with
`E2E=1` (`crates/server`). BUILD M8's house rules hold
everywhere in here:

- every spec sets a seed;
- there is no fixed `cy.wait(ms)` — `support/noFixedWait.ts`, which both the e2e and the component
  supports load, throws if a spec calls one (#5403). Waits are assertions: `data-animating` clearing (`cy.settled()`, which also waits for a view just dispatched through the dev handle, #10457), an animation appearing
  (`cy.expectAnimating`), a prompt (`cy.waitForPrompt`), a testid, or the clock the code reads
  (`cy.clock()`/`cy.tick()` for its timers, `realTimePasses(ms)` for `performance.now` and the animation timeline);
- each spec asserts what BUILD's "Key assertions" column says for its row, quoted verbatim in the
  spec's header comment.
- a spec that seeds a hotseat game, by `cy.seedGame` or a support helper that calls it, ends one of its
  games with `cy.replayCheck("<file stem>")`, so the native engine folds the log the browser's WASM game
  recorded and both reach one hash; `crates/scans` holds it (#9846). In a loop, the label adds what tells
  the runs apart, since each call writes `artifacts/<label>.json`.

`e2e/` is a member of the root pnpm workspace, so the root `pnpm install` installs it as CI does, and
it also carries its own `pnpm-workspace.yaml` and lockfile, so `cd e2e && pnpm install` works alone.
`e2e/tsconfig.json` type-checks without the client or the Rust crates being buildable, on purpose: the
`@jackioh/*` specifiers resolve to the client's wire layer (`apps/web/src/wire/`) as its Vite config
resolves them, and the engine is reached only through the `jackioh` binary.

## Install

```
pnpm install                              # repo root: e2e's packages, and tsx, which the tutorialLessons task (specs 22, 23, 27, 48) runs under
cargo build --release -p jackioh-tools    # target/release/jackioh, whose `replay-check` the replayHash task runs (no tsx)
cd e2e && pnpm install                    # on its own, as above; the postinstall fetches the Cypress binary
pnpm exec cypress verify
pnpm exec tsc -p tsconfig.json
pnpm check:fixtures                       # every deck fixture obeys L2/L3/L6 and names a real spec file, and each 08 reserves deck is its base deck but for two documented swaps (#7843), before a browser is involved (`pnpm typecheck` runs it too, as CI does)
```

## Run

```
# 1. the client, in E2E mode
E2E=1 pnpm --dir apps/web dev                  # must serve http://localhost:5173

# 2. the server, in E2E mode, for the networked specs 05, 06, 09, 10, 18, 19, 20, 26, 27, 35, 37, 38, 39, 41, 42, 44, 45, 46, 47, 51, 52, 53, 54, 55, 56 (`56-play-hub.cy.ts`), 57, 58, 61, 65, 68, 69 (`69-emote-hand.cy.ts`), 70 (`70-wardrobe.cy.ts`), 71, 72, 73 (`73-battlegrounds-puzzles`), 74, 75
E2E=1 cargo run --release -p jackioh-server    # http://localhost:8787 and ws://…/ws/match (WS_PATH)

# 3. the suite
cd e2e
pnpm test:e2e                                  # headless, default browser
pnpm test:e2e:chrome                           # Chrome, as CI runs it
pnpm open                                      # interactive
pnpm exec cypress run --spec cypress/e2e/01-hotseat-full-game.cy.ts
```

Specs 71 and 72 also need guest play (below).

Under `E2E=1` the server needs no other variable: the Supabase, database and pepper settings fall
back to fixture placeholders, the store is in memory, and `CATALOG_VERSION` defaults to the version
compiled into it. It reseeds its fixture accounts at every boot and on
`POST /api/e2e/reseed` (R144), which specs 10 and 19 call before each test, so each re-runs, and a retried test
starts afresh, against the same server with no restart. Before every spec file, `before:spec`
(`support/tasks/index.ts`) also calls `POST /api/e2e/rate-limits/reset` (R7887000,
`support/tasks/rateLimits.ts`), which empties the server's R109 limiter: a shard's specs share one server
and the same fixture accounts, and a spec must not meet the minute the specs ahead of it spent (#7887).
The reseed leaves the limiter alone, so a spec's own pages still have 300 requests a minute an account. A
server older than the route answers 404 and fails the run: rebuild it. CI (`.github/actions/e2e-shard`) boots one release `jackioh-server` and one
`vite preview` of the `build:e2e` client per shard, waits for `/api/catalog` and the client to answer,
then runs its shard's specs on Chrome: the smoke list (01, 06, 10, 13, 19, 51,
`scripts/shard-specs.mjs`'s `SMOKE`) on every pull request, every spec in the daily super run.
Specs 46 and 47 run in the daily super run only (#4092): each took a smoke shard to itself, 7 and 6 minutes.
Spec 46 is two files, each every second size of `MENU_SIZES` (`support/menusFit.ts`): as one it took about 300 s of its
420 s stall limit (`support/stallWatch.ts`), and a slow runner took it past (#10196). Spec 36 is three for the same
reason, each every third card of the set (`support/meditativePlayThrough.ts`): as one it ran past its 428 s (#10457).
A pull request that changes a card also plays the specs whose games deal or name it (#5099):
`--smoke` asks the release `jackioh changed-cards --json` (`JACKIOH_BIN` overrides the path;
with no binary, as locally, or in the merge queue and on `main`, it stays `SMOKE`). It adds each
spec that quotes a changed card's id or catalog name — a directly-imported `support/`
helper quoting the id counts too — then each that names the id of a
`fixtures/decks/*.json` deck holding one, quoting it, naming it as `decks/<id>.json`, or
importing a `support/` helper that names it, lightest first by `WEIGHTS`, while their weights
total at most `SMOKE_EXTRA_BUDGET_S` (120 s) a shard. A spec that does not fit in what is left is
skipped and the next one tried (#9461); the skipped are printed as left to the daily run; 46 and 47
never join. Any changed Jlards card also plays `73-jlards-game.cy.ts`, which quotes Copper alone (#10820):
that spec ranks with those naming a card, and like an edited one it stays daily-only when heavier than
one shard's budget. A pull request that adds an e2e spec, or code-changes one, also plays that spec
(#5562): `changed-cards --json` carries the file names as `specs` (its text gains a `changed specs:`
line), and `--smoke` plays them ahead of the card-reached ones, under the same budget. An edit that
only touches comments, or one under `support/`, adds nothing;
46 and 47 never join; an edited spec heavier than one shard's `SMOKE_EXTRA_BUDGET_S` stays
daily-only, and the log names it with the `ci.yml` `e2e: all` dispatch as the way to prove one on
a branch. A pull request that adds or edits a `fixtures/decks/*.json` deck also plays every spec
that quotes the deck's id, names it as `decks/<id>.json` or imports a `support/` helper that quotes it, whatever its `spec` field names (#5924, #6151): `changed-cards --json` carries
the file names as `fixtures` (its text gains a `changed fixtures:` line), any content change
counting, and `--smoke` ranks those specs with the edited ones, under the same budget and
overweight rule, so a spec heavier than one shard's budget stays daily-only.
`scripts/spec-map.json` lists, for every e2e and component spec once, the paths whose change plays it on
a pull request (#6013): a path ending in `/` is a folder and covers the files directly in it, any other
path one file. A spec's list holds at least the folders of the `apps/web/src` files it imports and the
`support/` files it imports (theirs followed), and may name more by hand; a new spec, or a new import,
fails `apps/web/src/net/e2e-smoke-selection.test.ts` until its list says so. `--smoke` adds the e2e
specs the map lists for a changed path under the same budget, in this order: edits and fixture decks,
then the specs that name a changed card (`73-jlards-game.cy.ts` for a Jlards card among them), then the
mapped ones, then those that only deal it (#9461); a spec both named and mapped counts as named.
`--component-changed` prints the component
specs `ci.yml`'s `e2e component (changed)` plays within `COMPONENT_CHANGED_BUDGET_S` (180 s): those the
change edits, then those the map lists that name a changed `apps/web/src` file (its path, the path's end
or its file name, in an import or a comment), then the other listed ones (#9226). Each group goes
lightest first; the listed ones break ties by a hash of the changed paths and the spec's name, so a
change always picks the same specs and different changes spread over all of them; a spec that does not
fit is skipped and left to the daily run, and the next one is tried. The changed paths come from
`JACKIOH_CHANGED_PATHS` (one a line), or with `JACKIOH_SMOKE_DIFF=1`, as CI sets it, from the pull request's merge commit
against its first parent; with neither, as locally, the map adds nothing.
A spec a pull request adds, e2e or component, also runs three times in `ci.yml`'s `e2e smoke (new
specs, run k/3)`, each run on a fresh server, and must pass all three before it merges (#6014): `--new` and
`--component-new` print the specs the diff adds (`JACKIOH_ADDED_PATHS`, or the same diff).
Specs 46, 47 and 51, and 38's block on the menus' shell, run the menus at each of `MENU_SIZES`
(`support/config.ts`), issue #3728's device sizes from a 1440x900 desktop to a 390x844 phone (R3728000).
47 measures the board at BUILD M5-T1's phone alone, and over 600 px emulates touch, as an iPad is held.
`node scripts/shard-specs.mjs --component <k> <K>` splits the component specs the same way, by measured
time, for the super run's component jobs. When #3744 measured them, all 78 component specs then in the tree took 45 of one job's 60 minutes in the daily super run, so
super.yml runs them in shards, four since #6015 measured the last ten runs (`shards.component` in
`scripts/super-limits.toml`).
Electron is no longer run.

Two commands keep the suite honest about time and chance (#6015), both run from `e2e/`:

```
node scripts/flake-hunt.mjs 54 --runs 50          # one spec fifty times, one Cypress process a run, and its pass rate
node scripts/flake-hunt.mjs deckbuilder-layout.cy.tsx --stop-at-first   # a component spec, until its first failure
node scripts/flake-hunt.mjs 54 --before-each 'sh scripts/restart-server.sh'   # a networked spec, on a fresh server each run
node scripts/refresh-weights.mjs                  # WEIGHTS and COMPONENT_WEIGHTS from the last ten super runs on _staging
node scripts/refresh-weights.mjs --write          # the same, written into scripts/shard-specs.mjs
```

`flake-hunt.mjs` takes a spec by its number, file name or path and starts nothing: serve the built client, and the
server for a networked spec, as above. A number several specs share (36, 46, 56, 69, 70, 73) hunts each match in turn, each with its
own evidence directory and summary line, and the command fails when any spec failed a run. A run passes only when Cypress exits 0 and no test needed its second attempt
(the e2e block retries once, and a hunt that let the retry pass would count the failures it looks for as passes).
Each run keeps its evidence in `artifacts/flake-hunt/<spec>/run-<i>/`, a failed one its whole output as
`cypress.log` beside its screenshots, and the command exits 1 when any run failed. A spec that failed a daily run
by chance is fixed when fifty of fifty pass, and a new spec goes through it before it joins the suite. `--browser`
takes a name or a binary's path (Chrome for Testing 154 is what CI pins). `--before-each` takes a shell command
to run before every run, which a networked spec needs: CI boots a server per job, and a server kept through a
hunt refuses a fixture account its eleventh lobby code of the hour (`CODE_TRIES_PER_ACCOUNT_PER_HOUR`, which no
reseed clears), so spec 54 fails from then on with a 429. `scripts/restart-server.sh` is that command: it stops
the release server it started last, starts it again with `E2E=1` and waits for `/healthz`, and fails when a
server it did not start holds the port. Its pid file holds the server's start time beside its pid, so a pid the
system has since given to another process is left alone, and named, rather than stopped (#8031). Two hunts on
one machine each set `HUNT_NAME` (its pid and log go under `artifacts/flake-hunt/servers/<name>/`) and a `PORT`
of their own, with `E2E_API_URL` and `E2E_WS_URL` pointing the specs at it, as the script's header shows.

`refresh-weights.mjs` reads the job logs of the last `--runs` (10) completed super runs on `--branch` (`_staging`)
through `gh api`, takes each spec's Cypress "Duration" (the median of the runs it passed in) and prints both
tables as `shard-specs.mjs` writes them, then what the component job's shards would take with those times, for
super.yml's shard count and one more, against 25 minutes a shard, and each run's slowest shard on its own times.
That is how a pull request says whether the component job needs another shard; the shard count itself is in
`.github/workflows/super.yml` and `ci.yml`, a person's to change. After `--write`, bring the two tables' comments
up to date with the runs it read.

A spec whose page never returns (a blocked main thread, an endless loop) outlives every Cypress timeout, since
those run in the page. `support/stallWatch.ts` (#9791, #9845) watches from Node in both runs: past `STALL_FLOOR_MS` (5 minutes), or
`STALL_WEIGHT_FACTOR` (2) times its weight when that is longer — in `WEIGHTS` for an e2e spec, in `COMPONENT_WEIGHTS`
for a component one — it prints
`[e2e] stalled: <spec> …` with the CPU each renderer used over a second (near 1 s is a loop, near 0 a wait), says
under it where each page stood (`[e2e] where it stood:`, #10097: the test and Cypress command of a page that answers over DevTools, or that it does not answer, so its main thread is blocked), and kills
the page. Cypress then fails that spec as a crashed renderer, plays the next one and exits non-zero. Nothing is retried.

Chrome 155 kills its own network service now and then under Cypress 16, whose Chrome runs pause
every request over the DevTools protocol (crbug.com/559770861, fixed in 156): every fetch in
flight fails at once and every socket drops, so a lobby shows "Couldn't reach JackiOh" while
`cy.request`, which runs in Node, is fine. Chrome 158, on the runner image from 2026-11-25, fails
every spec under Cypress 16.1.0 before its first test, with "`*` is not a valid URL" (#4952). When
the `chrome` Cypress finds is a major in
`support/chrome-pin.ts`'s `BROKEN_CHROME_MAJORS` and `CI` is set, `cypress.config.ts` points
`chrome` at Chrome for Testing `PINNED_CHROME_MILESTONE` (154), downloaded once into the repo's
`.cache/chrome-for-testing/` (Linux x64 only); the run header then says `Chrome for Testing`.
`E2E_CHROME_PIN=1` does the same off CI, `E2E_CHROME_PIN=0` keeps the system Chrome. Every other
Chrome and browser launches as found. The pin fetches the milestone index, then the archive, up to
`CFT_ATTEMPTS` (3) times each, `CFT_RETRY_DELAY_MS` (5 s) apart, each attempt cut off after
`CFT_ATTEMPT_TIMEOUT_MS` (30 s); a pin that still cannot be set up stops the run at its start with the
reason, since the broken Chrome would fail every spec of it (#5178).
Drop 158 from the list once the Cypress in `e2e/package.json` runs the smoke specs on it.

Endpoints are overridable, so nothing in a spec has to change when a port moves:

```
E2E_BASE_URL=http://localhost:4173 pnpm test:e2e
pnpm test:e2e --expose wsUrl=ws://127.0.0.1:8787/ws/match --expose apiUrl=http://127.0.0.1:8787
```

`support/config.ts` lists every overridable key (`loginRoute`, `activateRoute`, `deckbuilderRoute`,
`playRoute`, `matchRoute`, `apiUrl`, `wsUrl`, the fixture accounts). Cypress
16 replaced `Cypress.env()` with `expose` / `Cypress.expose()`, which is why the flag is
`--expose`.

A networked spec reaches the server through `support/config.ts`'s `apiUrl(path)` (the `apiUrl`
origin plus `path`) and `bearerHeaders(token)`, and opens a screen signed in with
`cy.visitAs(account, path, options)`, so no spec spells the origin, the auth header or the session key.

A spec's pictures for a person to look at are taken only with `--expose shots=1` (#9027), e2e and component
alike, since nothing keeps a passing run's; a failing test takes its own `(failed)` picture either way:

```
pnpm exec cypress run --component --browser chrome --spec cypress/component/card-diorama.cy.tsx --expose shots=1
```

A spec takes one with `evidenceShot(name, options?, selector?)` (`support/evidence.ts`), and puts a test that
only takes pictures behind `SHOTS`. A picture the test itself reads is `screenshot` (`support/pixels.ts`),
always taken. ESLint fails on a direct `cy.screenshot` or `.screenshot(` in a spec.

Two runs on one machine (parallel agents, a component run beside an e2e run) must not share the
artifacts folder: Cypress empties its screenshots folder at the start of every run, so one run
deletes the other's evidence. Give each its own, and keep what is already there:

```
E2E_ARTIFACTS=artifacts/my-run E2E_KEEP_ASSETS=1 pnpm exec cypress run --spec …
```

`E2E_ARTIFACTS` moves the e2e and the component folders alike (the CLI's `--config
screenshotsFolder` does not reach the component block). It also moves the e2e downloads folder and the replay-task logs: with `E2E_ARTIFACTS=artifacts/my-run`, downloads land in `artifacts/my-run/downloads` and each replay log in `artifacts/my-run/<label>.json` (e.g. `01-hotseat-full-game.json`). Stop a server you started by its port
(`lsof -tiTCP:<port> -sTCP:LISTEN | xargs kill`), never by a process-name pattern, which also ends
everyone else's. Headless Chrome's default window crops a capture taller than about 633 px; pass
`--config viewportHeight=…` (or `cy.viewport`) with a browser launched at a larger `--window-size`
when a shot must show a full 1280x720, 768x1024 or 390x844 screen, or spec 51's shots of the menus'
shell at each of `MENU_SIZES`. `E2E_WINDOW_SIZE=W,H` does the launch (`cypress.config.ts`, Chrome and
Electron; unset, nothing changes):

```
E2E_WINDOW_SIZE=1600,1200 pnpm exec cypress run --browser chrome --spec cypress/e2e/25-overflow-animations.cy.ts --expose shots=1
E2E_WINDOW_SIZE=1600,1200 pnpm exec cypress run --browser chrome --spec cypress/e2e/51-menu-shell.cy.ts --expose shots=1
E2E_WINDOW_SIZE=1600,1300 pnpm exec cypress run --component --browser chrome --spec cypress/component/lobby-screen.cy.tsx --expose shots=1
```

The component block takes the same variable, so the lobby's shots (#3730) come out whole at every one of
`MENU_SIZES`, into `artifacts/component/screenshots`.

A shot of something in motion also wants `evidenceShot(name, { disableTimersAndAnimations: false })`:
by default Cypress jumps every CSS animation to its end for the capture, and a card that burns or
fizzles away ends invisible.

## What must be true of the app first

The suite is written against the contract BUILD M5-T1 and M5-T4 fix. Until these hold, specs fail
for contract reasons rather than rules reasons.

1. **Testids.** `zone-<side>-<row>-<lane>`, `card-<instanceId>`, `hero-<side>`,
   `hand-card-<instanceId>`, `end-turn`, `offer-draw`, `power`.
2. **`data-animating="<eventType>"`** on the element animating an event, for that event's
   duration, with `prefers-reduced-motion` collapsing durations to 0 (BUILD M5-T4).
3. **`data-prompt-kind="<kind>"`** on the open prompt modal or inline picker (M5-T4
   `promptOpened` / `promptAnswered`).
4. **`/dev/hotseat?seed=&a=&b=`** exposing `window.__jackioh = { state, dispatch, seed }` outside
   production builds (M5-T3).
5. **`E2E=1`** serving the hotseat route and a test server with fixture accounts (M8 preamble).
6. **The session key.** The client reads its access token from
   `localStorage["jackioh.e2e.session"] = { accessToken }` at boot, because spec 05 reloads
   mid-match and the session has to survive it. Already true:
   `apps/web/src/net/session.ts` reads that key alongside the one a real sign-in writes (in the tab's
   `sessionStorage`, R632), in every build but a production one: `build:e2e`, the dev server and the
   component specs are development builds, while `build` and `build:staging` drop the key
   (`apps/web/scripts/check-production-bundle.mjs` refuses a bundle that names it).
   `cy.signIn` / `cy.visitAs` write it, and `support/config.ts` is the only place it is spelled.
7. **The socket path.** `ws://<host>/ws/match` — `WS_PATH` in
   `crates/server/src/actor/ws_server.rs`. A handshake off that path is never upgraded, so this is
   not a preference: `support/config.ts`, `cypress.config.ts` and the `wsPlayer` task all default
   to it.

8. **Play together, private lobbies and Duos** (SPEC §9.4, §9.5, §13). Spec 42 is Play together between
   two fixture accounts, spec 41 a Duos co-op game of those two against the AI team, started from a
   co-op lobby, spec 54 a 1v1 private lobby from Create on `/play` to both players on the board
   (R3730000 to R3730002), and spec 55 a 2v2 lobby of four fixture accounts (`e2e-p1` to `e2e-p4`)
   from Create on `/play`, through a team switch and the host's move, to each seat on its own
   Duos board and a team's concede with no Play again (R3731000, R3731002, R3731003); the other
   seats of 41 and 55 are `support/duos.ts`'s sockets. The component spec `lobby-screen.cy.tsx`
   shoots the lobby, a 2v2's among them, at each of `MENU_SIZES`. All but the component spec are networked, so the server must be up. Their test ids
   (`together-*`, `chat-*`, `lobby-*`, `duos-*`)
   are `apps/web/README.md`'s list, imported from the web's `testids.ts` files where it exports them
   and kept in `support/testids.ts` where it does not (#5269); the
   sockets are `/ws/duos` and `/ws/watch` beside `WS_PATH`, on the same host. Spec 44 watches a
   friend's live game over `/ws/watch`. A watcher holds no seat, so it reseeds and activates
   `e2e-pending` (R144) for the other seat, whose Node socket hears the watcher's emote from the
   sideline strip (`sideline-*`, R2990000).

9. **Daily games** (#3727). Spec 52 is a daily challenge between the two fixture friends: seat one sends
   it from the friends list's Challenge (its Daily), seat two accepts and moves over HTTP, and "Your
   move" passes between them on the Daily screen, the board's clock (`daily-clock`) and the Play
   screen's badge. Spec 53 moves the E2E server's daily clock past the move's deadline
   (`POST /api/e2e/daily-clock {offsetMs}`, put back to 0 after), asks the sweep to settle it
   (`POST /daily-sweep`), and seat one's board says "Lost on time". Both are networked. A daily game
   has no socket: every move is `POST /api/daily/games/:id/actions`, which `support/daily.ts` sends as
   the board does (after the read's `seq`, under a fresh nonce). Their test ids (`daily-*`) are
   `apps/web/src/daily/testids.ts`'s, which the specs import from there (#5269). Spec 58 (#4039, R4039001) makes
   a daily game the same way, opens seat one's Play and waits for its social socket to be live (the
   bell's `data-live="true"`); seat two's move over HTTP then shows seat one "Your move against …" as
   the notification toast (`notification-toast`) and as a `dailyMove` row of the inbox's Recent section
   (`inbox-recent-row`). It imports `apps/web/src/inbox/testids.ts` as spec 57 does. Networked.

Every one of these is either an ask on another team or a convention this suite invented because
BUILD does not fix it. They are all made in `support/`, never in a spec, so each has exactly one
place to change.

| # | Assumption | Where | Ask |
| --- | --- | --- | --- |
| A6 | Routes and fixtures for the non-hotseat specs: `/login`, `/activate`, `/decks`, `/play`, `/match/<id>`; `http://localhost:8787` + `ws://localhost:8787/ws/match` (the path is `WS_PATH`, not an assumption); fixture accounts `e2e-p1`, `e2e-p2`, `e2e-p3` and `e2e-p4` (active, own every card; spec 55's 2v2 seats all four), `e2e-new` (pending, verified email, owing the age check and the terms: spec 10 signs it up, R10423000), `e2e-pending` (pending, verified email) and `e2e-econ` (pending, verified email, and a dev account under `E2E=1` alone: spec 45 activates it into a new account's starter cards, R1310000, R1310004); Cloudflare's check answered by `support/turnstile.ts`, whose site key and token are the server's fixtures. | `support/config.ts` | `apps/web`, `crates/server` |
| A8 | The WS protocol `cy.task("wsPlayer")` speaks: `-> hello {token?,matchId?,roomCode?}`, `-> action {action:{…,nonce}}`; `<- view {view}`, `<- ack {nonce,seq}`, `<- error {code,message,nonce?}`, `<- prompt {forYou,…}`, `<- clock {now,clocks}`. Read off `crates/server/src/actor/protocol.rs`, which fixes every shape, so this is documentation now rather than an assumption. Joining a room is **not** on the socket: `POST /api/rooms/:code/join` is, and a `joinRoom` frame is answered `error {code:"malformed"}` (`protocol.rs`, SURFACE §11.3). | `support/tasks/wsPlayer.ts` | — |

## What `support/` owns, so a spec does not

Beyond the five BUILD names (`seedGame`, `playCard`, `attack`, `answerPrompt`, `endTurn`) and the
waiting helpers (`settled`, `expectAnimating`, `waitForPrompt`, `noPrompt`):

| Command | What it is for |
| --- | --- |
| `signIn(account)` / `signOut()` / `visitAs(account, path)` | A10's session. `signIn` is remembered for the file, and every later `cy.visit` installs it in `onBeforeLoad`, so a `cy.reload()` mid-match keeps it. |
| `installLoadout(account, fixtureId, { deckIndex })` | A12: the account's saved decks replaced by the fixture at `deckIndex` and two padding decks, plus a trio of the three; yields their ids. |
| `savedDecks` / `clearDecks` / `saveDeck` / `saveTrio` | `GET /api/decks`; delete every deck and trio (yields the catalog version); one `PUT /api/decks/:id` or `PUT /api/trios/:id` under a client-minted id (R256), yielding it. |
| `freeAccount(account)` / `concedeAs(account, matchId)` | The E2E server keeps its state for its whole life, so a networked spec starts by taking both accounts out of any queue ticket, live match or unfinished series (a concede, or a forfeit between games, R261). `concedeAs` connects, concedes and closes in one `wsPlayer` task, because the account's own browser would reclaim the seat between two. |
| `stayQueued(account, everyMs)` | R897000: the queue cancels a ticket nobody has heard from for `QUEUE_TICKET_STALE_MS`, and a queued client polls `GET /api/auth/me` every `SERIES_POLL_SECONDS`. A seat a spec enqueues over HTTP and leaves waiting (specs 19 and 37; two accounts 320 apart, as one rated game between new players leaves them, pair only after the newer ticket has waited 50 s) polls through the `stayQueued` task, which ends itself once `queued` is no longer `true`; `before:spec` and `after:spec` clear any left. |
| `support/daily.ts` (functions, not commands) | #3727: a daily game over HTTP for specs 52, 53 and 58: `makeFriends`, `clearDaily` (no running game, challenge or seek left from an earlier run, since a running game counts against the account's cap), `dailyOf`, `dailyGameOf`, `dailyActAs` (after the read's `seq`, a fresh nonce), `dailyKeepHandAs`, `dailyEndTurnAs`, `dailyConcedeAs`, `setDailyClock` and `sweepDaily`. |
| `support/evidence.ts` (functions, not commands) | #9027: `evidenceShot(name, options?, selector?)`, a picture for a person to look at, of the page or of `selector`'s element, taken only with `--expose shots=1`; `SHOTS`, whether it was asked for. |
| `support/pixels.ts`, `support/artPages.tsx`, `support/fxLayer.tsx`, `support/layout.ts` (functions, not commands) | #8493: what the component specs share, each kept once and imported, never pasted into the next spec: `pixels.ts` reads a screenshot (`screenshot`, `pixelAt`, the sampling grid and `differingShare`) and a scene picture (`pixelsOf`, `changedShare`); `artPages.tsx` mounts and finds the faces of the art passes (`Faces`, `Page`, `pagesOf`, `windowOf`, `heightFor`, `Hand`, `settle`, `pickFor`); `fxLayer.tsx` mounts a board and plays a scene through the effects layer and waits for the canvas to light (`mountShown`, `mountScene`, `canvasLit`, `waitLit`); `layout.ts` measures boxes (`must`, `boxes`, `overlaps`, `expectNoPageScroll`). A helper two component specs would otherwise copy goes in one of these (or a new module, if none fits), and the spec keeps its own `describe` and `it`s, with their R-ids. |
| `support/online.ts`, `support/showcase.ts`, `support/hotseat.ts` (functions, not commands) | #8493: what the networked specs (`online.ts`: `PAIRING_TIMEOUT_MS`, `SEAT_TWO`, `enqueue`, `read`, `browserHand`, `seriesPicking`) and the hotseat specs (`hotseat.ts`: `ensureSeat`, which fails when the handle names no seat, `passTurn`, `advanceUntil`; `showcase.ts`: specs 01, 15 and 17's `firstLegal`, `handOf` and `ensureSeatWhenNamed`, which tolerates an unset seat) share. `commands.ts` exports `peek`, `handOf` and the `SidePeek` shape they read, and `cards.ts` `nameOf(index)`, SPEC §8's name for a card. |
| `support/pool.ts` (functions, not commands) | #2334, #7190: the Almanac's and the deck editor's pool mounts only the rows near the view, so a pool card far down has no `card-pool-<id>` until the pool scrolls to it. `revealPoolCard(cardId, { timeout? })` yields that card scrolled into view, seeking it from the pool's top when it is not mounted (never through the search box, which the editor keeps on the device); `eachPoolCard(check, { settle? })` scrolls the pool through a view at a time and checks each card once, `settle` retried at each stop first (spec 33's checks, and `deckbuilder-layout.cy.tsx`'s fit and keyword checks, which wait for the faces in view to be drawn); `poolSettled()` waits for the rows in view to be mounted. Each finds the box that scrolls the pool (the pool, `.ws-layout` on a phone, or the page) and leaves out the focused card, which the pool keeps mounted wherever the view is. Spec 09 reveals a card before `dragCardToDeck`. |
| `dragCardToDeck(cardId, { touch?, first? })` | A11's whole gesture onto the open deck's `deck-drop` by pointer events (R3734001): `pointerdown` on the pool card, a first move across it (or down, `first: "down"`), a move to the deck's middle and `pointerup`; `touch` sends them as a finger's. |
| `handIds(player)` / `unitIds(player)` | Which instance ids might I click. Setup only: assertions belong on the DOM, which is `viewFor` (CLAUDE.md rule 7). |
| `advanceToTurn(turn)` | End turns until `turn`, R82-safe: a turn that ended by itself leaves nothing to press, only a device to hand over. |
| `{ expectAnimating, during }` on `playCard` / `attack` / `endTurn` / `switchPosition` / `usePower` | Every acting command drains `data-animating` before it returns, which closes the window BUILD M5-T4 asks three specs to look through. `expectAnimating` asserts the animation between the click and the drain, and `during` runs any other retried assertions there (spec 25's notices, a number pop), so a spec never has to hand-roll clicks to get in between. |
| `playCard(id, { visiblePart: true })` | Clicks the part of the hand card that shows instead of its center: at 390x844 a full hand fans out and overlaps, and the center is another card's. The point is found as a tap is hit-tested (`elementFromPoint`). |
| `seedGame({ onBeforeLoad })` | More storage for the page before it boots, after the deck injection: spec 25 installs its notice recorder there and, for its screenshots, slows the effects down (`FX_SETTINGS_KEY` in `support/config.ts`). A spec that plays many turns and asserts no animation or cue passes `preferReducedMotion` (`support/config.ts`), so the board draws each view as it arrives and no click waits on the animation queue (specs 02, 08 and 12). |
| `answerPrompt(kind, { first, embiggen })` | `first: 1` takes the first option offered, which is the only way to answer a Discover (its options are rng-drawn). `embiggen: true` is R81's price as the boolean it is, not the picker's `"true"` key. |
| `keepMulligans()` | Both opening mulligans are open at once (R265). On `/dev/hotseat` the device follows the seat that still owes one, so this answers both; networked it answers this client's own, after which the picker gives way to `mulligan-waiting`. |
| `concede()` | The `concede` control only asks ("Concede this game?"); this opens ⋯'s menu (`openMatchMenu()`), presses it and confirms in the dialog it opens. A spec that clicks `concede` alone has conceded nothing. |
| `openMatchMenu()` | R7329000: Offer draw, Concede and a route's extras (practice's New game and Menu) are rows of ⋯'s menu on every layout; this opens it unless it is open. `concede()` and `offerDraw()` call it first. |
| `visitStatsFigures(whileCollecting)` (`support/stats.ts`) | R3324000: `/stats` on a patch that shows its figures. The E2E server's newest patch has too few games, so its Cards tab says its data is still being collected; specs 46 and 47 step to the patch before, after `whileCollecting` checks the collecting page. |
| `expectNoBlockingViolations(route)` (`support/a11y.ts`) | Spec 38's check (#757): axe-core injected from this package's `node_modules`, WCAG 2.0–2.2 A and AA rules, failing on any serious or critical violation `support/axe-exceptions.ts` does not list for `route` (by rule and a selector each flagged element matches, with its reason), and on a listed one that no longer fires. Spec 38 checks every route at 1280x720 and again at 390x844, whose labels end in ` (phone)` (#1561), and the menus' shell (Home, Play, Collection and the friends drawer) at each of `MENU_SIZES`, labelled ` (phone)` at 600 px and under (R3728000). |
| `expectShellNav(signedIn)` (`support/shell.ts`) | R3728000: the menus' shell's Home, Play, Collection, Shop and Friends (the Friends button signed in, the link to Play together signed out) shown inside the window, rail or tab bar; spec 46 calls it on every menu inside the shell. |
| `watchRefusals()` / `expectNoRefusal()` (`support/refusals.ts`) | R109 refuses an account past 300 requests a minute, counted from the spec file's start (R7887000): `watchRefusals` (from a `beforeEach`) records the running test's 429s, and a test that met one fails naming each refused request, by `expectNoRefusal` at its end or in front of the timeout its refused read caused. Specs 46 and 47, whose menus spend an account's minute fastest (#7306, #7376). It cannot see a `cy.request`, a socket upgrade or a request the test's own handler answers. |
| `wsPlayer` `awaitView` `where: { mulliganOpponentReady, drawOfferBy }` | R266's "the other seat is ready" and R269's standing offer, read off seat 2's own view (`view.mulligan.opponentReady`, `view.drawOffer.by`). |
| `wsPlayer` `sendFrame` `{ type: "aim" \| "emote" }` | R738, R643: a cosmetic frame the server never answers, sent as it is (no nonce, no ack awaited); spec 42 aims and emotes from seat two with it. |

| Spec | Needs |
| --- | --- |
| 23 | SPEC §9.10 on `/practice`, against `build:e2e` with no server: the lesson path and its progress in `localStorage["jackioh.tutorial.v1"]` (R294), no Skip step (R314) and Exit, a lesson's seed, decks and handicap (R290, R291) compared with `apps/web/src/tutorial/lessons.ts` through `cy.task("tutorialLessons")`, and a 390x844 smoke. Rebuild the client after a lesson changes, or the task and the bundle disagree. |
| 48 | SPEC §9.10's last lesson on `/practice`, against `build:e2e` with no server: lesson 5 opens once the four before it are won, its human deck and its handicap (no pool hold, R2205003) compared with `lessons.ts` through `cy.task("tutorialLessons")`, the coach's line through the UI to a win that ends the tutorial, a discovery shown and kept in the Field Guide (R2205000, R2205002), and the log folded in Node to the page's hash. Rebuild the client after a lesson changes. |
| 56-board-notices-overlay | The hotseat route (`cy.seedGame`), no server: issue #3868 — showing, stacking or clearing board notices (the attack-reason, the action error, the draw offer) draws them in an overlay over the board and alters no board dimension, so the field, seats, hands and End turn keep their positions and sizes at 1280x800, 390x844 (phone portrait) and 844x390 (phone landscape). |
| 63-board-chrome-overlay | The hotseat route (`cy.seedGame`) and `/practice` (lesson `basics`), no server: issue #7906 — the result chip, the opponent's revealed hand (R434), a card mid-resolution, "The AI is thinking…", the board's status line, the board rail and a hero's aside come and go (the first two by a real concede), and the lesson coach moves between steps and opens More / Less, with the field, seats, hands and End turn keeping their positions and sizes to within a pixel at 1280x720, 768x1024, 390x844 and 844x390 (the coach at 390x844, 844x390 and 390x664). |
| 59 (`59-assault.cy.ts`) | The Infinite Assault (issue #4585; `docs/infinite-assault.md` IA7 and IA10; SPEC §16) on `/assault`, against `build:e2e` with no server: the week's Assault deck, Start, level 1's briefing and fight, a win (the held `fightOver` applied once on the next load, R4733000), level 2's briefing, a reload that keeps the week's record and the open attempt on the device, then Abandon, which ends the attempt and leaves the record. And the layout (#8948): at 360 and 390 px the height line above a tower as wide as its block, each floor's name readable; at 1440 px a panel wider than the sign-in board; no sideways overflow on the picker, day, briefing and lost screens; Start and Try again open at the next screen's top. Daily only: it is not in `scripts/shard-specs.mjs`'s `SMOKE`. |
| 62 (`62-keyboard-and-landmarks.cy.ts`) | Issue #7363, no server: one `main` and one `h1` on the landing, sign-in, the Almanac, the patch notes, practice's setup and the hotseat board, with axe's landmark and heading rules (`AXE_STRUCTURE_RULES`, `support/a11y.ts`, which spec 38's serious-or-critical check passes) and, where no exception names the screen, its serious and critical ones (R7363000, R7363001); the mulligan's and a keyboard play's focus on open (R7363003); the focus back in the hand after a keyboard play and on End turn's housing after End turn (R7363002). |
| 65 (`65-puzzles.cy.ts`) | The Puzzles (issue #8367; SPEC §17), networked: from the Play hub's card, an Infinite puzzle, the day's Easy Daily and a Hall of Fame puzzle, each solved by clicking its winning line; a solo Rush to its three strikes; and a rated Rush battle a simulated opponent fills; each counted on the leaderboards. `POST /api/e2e/puzzles` stocks puzzles of fixed seeds and answers their lines (`support/puzzles.ts`), and R144's reseed runs before each test. Daily only. |
| 66 (`66-battlegrounds.cy.ts`) | Battlegrounds' screens (issues #9260, #9261; SPEC §18), against `build:e2e` with no server: on `/dev/battlegrounds`, from one seed, the hero pick, the first shop, a find, the augment pick and a late shop each fit one screen at every one of `MENU_SIZES`, with 44 px tap areas (R2122000) and axe's serious and critical rules at the two `viewports`, and each of those screens, the fight's result and the places the same on a phone on its side, 844x390; there and at 667x375 and 932x430 (#9527) every hero's Pick is reached, the shop's buttons keep apart, its cards are at least 44 px wide and, at 844x390, nothing lies under a notch or a home bar; a card bought by a drag and, on a phone, played by a drag onto a lane (#10225), a refusal in words, and a round played to the next shop. With `?cosmetics=1` (#9962) the hero pick and a late shop pass the same checks, the viewer's backdrop filling both, and each side of a fight wears its own playmat. Then a whole game to the places, its cards played by taps, a fight in it watched to its end: its damage and the last screen pass the same checks. `--expose shots=1` pictures each screen, the fight and being out too, desktop and phone. Daily only. |
| 67 (`67-language-retry.cy.ts`) | A start whose Chinese does not load (issue #9564; R9564000), against `build:e2e` with no server: the dictionary's chunk is cut off while `/` opens, so the page draws in English; once it is let through, a later try asks the network for the same address again and the page turns Chinese with no reload. |
| 68 (`68-battlegrounds-online.cy.ts`) | Battlegrounds against the server (issue #9265; SPEC §18), networked: a custom lobby of one person and three bots, from the Play hub's card through the door, the lobby, the hero pick, the shops and the fights to the places and back to the open lobby, one fight and one shop of it ended by the server's clock; and a ranked game that bots fill, from the queue to a second shop, given up there, with no screen calling a seat a bot's, and the rating it moves on the door. `POST /api/e2e/battlegrounds` (R9265000) sets the server's phase clock and when bots fill a ranked lobby, and R144's reseed runs before each test. No card or hero is named. Daily only. |
| 69 (`69-emote-hand.cy.ts`) | The hand of emotes an account brings (issue #10041; SPEC §9.9, R10041000, R10041001), networked: seat one picks two emotes on the Settings panel's Emotes tab and the account keeps them; a room's game offers exactly that hand, and the emote sent from the board reaches seat two; seat two's emote from outside its own saved hand is dropped, and one of its hand is drawn. Both accounts' picks are taken back at the end. Daily only. `emotes-collected.cy.tsx` is its component spec: the sheet of the 24 collected emotes and the picker on a desktop and a phone, pictured with `--expose shots=1`. |
| 70 (`70-wardrobe.cy.ts`) | The wardrobe (issue #10043; SPEC §14.2, R10043002), networked: seat one opens it from the Play hub, stars a hero and presses a profile picture, the preview shows both, and seat two's own browser shows them on the board of the room's game. Daily only. |
| 70 (`70-engine-not-loaded.cy.ts`) | A public page whose engine does not load (issue #10434; R10434000), against `build:e2e` with no server: the module's file is answered cut short, as Google's renderer is given it, and `/practice`, `/tutorial`, `/almanac` and a card's page each keep their own title and show the words their static page was served with, beside the notice; `/` keeps its title and its Play door. |
| 71 (`71-guest-play.cy.ts`) | Playing with no account (issue #10420; SPEC §9.4, §9.5, R10420000, R10420005), networked, on a server with guest play on (below): signed out, Play now goes through the one screen and Cloudflare's check into a Casual game, which seat two gives up; and a friend's 1v1 lobby link, opened signed out at 390x844, goes through the same screen into the lobby and a game against its host. Daily only. |
| 72 (`72-battlegrounds-guest.cy.ts`) | Battlegrounds with no account (issue #10421; SPEC §18.13, R10421004), networked, on a server with guest play on (below): signed out, from the Play hub's card to the door, which shows no ranked queue and no leaderboard; Unranked goes through the one screen and Cloudflare's check into a lobby that bots fill (`POST /api/e2e/battlegrounds`, R9265000), a hero pick and the first shop, with no seat called a bot's. Daily only. |
| 73 (`73-battlegrounds-puzzles.cy.ts`) | A Battlegrounds puzzle (issue #9974; SPEC §17.12, §18.15), networked: from the Puzzles tab's Battlegrounds side, Infinite opened, the shop turn played by clicks and submitted, its fight skipped, and the solve and its rating read, which the tab then shows apart from the card game's. `POST /api/e2e/puzzles` with `battlegrounds` stocks the puzzle and answers its line (`support/battlegroundsPuzzles.ts`), and R144's reseed runs before each test. Daily only. |
| 73 (`73-jlards-practice.cy.ts`) | Jlore Jlards with no server (issue #10380; SPEC §19): a whole game against the Easy AI to its own result, the human's first turn by hand with a purchase and the later ones queued on the AI's turn, the log folded to the same state by `replayHash`; and, at 390x844 under a coarse pointer on `/dev/jlards`, a purchase and End turn queued, taken back and run by a finger's taps (`support/touch.ts`). |
| 74 (`74-jlards-online.cy.ts`) | Jlore Jlards on a real server (issue #10380; SPEC §19), networked, seat two a `cy.wsPlayer` socket: a ranked game from the door's queue to its result and the record it moves, two turns of it queued; in private rooms, a connection lost and regained with moves queued, and a turn the server's 45 s clock ends, which the queue then follows. |
| 75 (`75-jlards-closed.cy.ts`) | Jlore Jlards closed (issue #10380; R10375003, R10380000), networked, by `POST /api/e2e/jlards`: signed out and signed in, no screen offers the mode and its addresses are not found; opened again, the same places all show it. |
| 76 (`76-jlards-levels.cy.ts`) | Jlore Jlards at complexity level 1 with no server (issue #10807; SPEC §19.9, R10807001): picked on the setup of a game against the AI, at 1280x720 and on a 390x844 phone, the game's shop has no Radiant switch and no Prophet pile, and a Copper is bought. |

Spec 14 (`14-landing-and-sign-in.cy.ts`) never submits to the auth provider, because a `build:e2e`
bundle has no `VITE_SUPABASE_URL`. So it runs against a static preview with nothing else started:

```
pnpm --dir apps/web build:e2e
pnpm --dir apps/web exec vite preview --port 5173 --strictPort
E2E_BASE_URL=http://localhost:5173 pnpm --dir e2e exec cypress run --spec cypress/e2e/14-landing-and-sign-in.cy.ts
```

## Guest play (specs 71 and 72, issues #10420 and #10421)

CI starts its e2e server (`.github/actions/e2e-shard`) with guest play on, and so does `scripts/restart-server.sh`; both
sites have it off. Start yours the same way:

```
E2E=1 GUEST_PLAY=on TURNSTILE_SITE_KEY=1x00000000000000000000AA TURNSTILE_SECRET_KEY=1x0000000000000000000000000000000AA \
  PUBLIC_ORIGINS=http://localhost:5173,http://example.com target/release/jackioh-server
```

The keys are the ones Cloudflare publishes for tests: they pass everyone, and the answer about a token names
`example.com`, so that is among the origins. Specs 71 and 72 load Cloudflare's own script and the server asks Cloudflare, so
both need the network, and no other spec does. Every other spec sees the signed-out Play page and the title screen as
they are with guest play on.

## The legibility benchmark (spec 64, issue #8518)

Spec `64-legibility.cy.ts` asks how much of an effect chain a viewer can read off the screen. Each
scenario of `fixtures/legibility/` is one recorded action: the two views around it, as the seat that did
not act is shown them, and the true tree of its events and causes. The spec plays the two views on
`/replays` at effects speed 1 under a virtual clock
(`support/virtualClock.ts`, so two plays sample the same moments) and samples only what is drawn:
card faces and name tags in the viewport, at `OPACITY_FLOOR` or more and not covered, the targets
marked and the links drawn. A fixed reader (`apps/web/src/perf/legibility.ts`) rebuilds the causes
from that: a cause is read when its face or name stays up `READABLE_MS` before or while its effects
play, and an effect when a link from that cause is drawn to its target while the target is on screen
(its card or hero visible, or marked). An event whose cause or target the seat may not read is not
scored. No model and no server:
it needs only `build:e2e`, and writes `legibility.json` and `legibility.md` under the artifacts
folder. It runs daily, not in the PR smoke list.

What the client can do to be read (part 3, #8519):

- A link is an element with `data-link-from` and `data-link-to`, each a `data-testid` of the card or
  hero it joins, or `showcase-face`, the card held up (`fx/motifs/causeLink.ts`). The showcase's "Cast by"
  caption counts as one too.
- A link that prints its cause's name (`data-text`, a wipe's plate) is read by that name alone, so its
  `data-link-from` counts for nothing: the viewer has to see the name.
- The effect canvases (`.fx-canvas`, `.aura-canvas`) are not read: they neither link nor cover.

Each scenario's recall is held to a floor in `LEGIBILITY_FLOORS`, what the client measured when it
was recorded; a change that reads better raises it. A floor of 0 cannot catch a regression, so raise
each as soon as its scenario reads anything.

Spec `69-effect-chains.cy.ts` steps the recorded `joggs-box` the same way and reads the showcase itself: each
card the Box casts is held up in order with its counter ("3/16"), the one the seat may not read as a card
back, at the default settings, with the effects off and under reduced motion (R8519000, R8519003).

A recording is frozen: no patch or rule change moves it, so what the floors measure is the client.
Its cards' names alone follow the catalog: the client prints today's, so `legibilityClip` names the true
tree's cards by definition id as it loads, and a renamed card needs no new recording and no new floor.
`cargo jackioh legibility record` records every scenario again on today's engine, from a fixed fuzz
wave and seed searches. Do it when the client can no longer draw an old view, or to score what the
engine emits now. A recording is a new scenario: measure it and set its floor from that run, never
lower a floor for the same one.

### The per-PR check of the plan (#8520)

`apps/web/src/game/legibility.rules.test.ts` holds what the runner plays to three rules, with no browser,
on every pull request that runs the web's tests: each cause is on screen `CAUSE_FLOOR_MS` before its first
effect; each caused effect with a target has a link to it from its cause; and at most `CAUSE_OVERLAP_MAX`
entries play at once, a chain past `CHAIN_LONG_CAUSES` or `CHAIN_LONG_EFFECTS` compressed
(`apps/web/src/game/causes.ts`). It reads its own set, `fixtures/legibility/streams/`: the same eight
scenarios on today's engine, which `cargo jackioh legibility streams` records (about a minute in release).
The frozen recordings above are not touched by it.

Run that command when the daily test `legibility_every_stream_is_what_the_engine_gives_now`
(`crates/tools/src/legibility.rs`) says a stream is stale: a change to a card or a rule moves what the
engine emits, and moves the random picks of a recorded log. It is daily so that no card change fails on it.

A legibility regression a review or the benchmark finds lands with what fails on it: a new `Search` row in
`legibility.rs` (then record the streams), or a batch built by hand in the check, as `attackBatch` in
`animations.causes.test.ts` is.

## The frame probe (spec 50, issue #3605)

Spec `50-busy-board-frames.cy.ts` measures how smoothly the worst-case board draws: both sides
at the lane cap with looping keyword treatments, Mythic and Legendary animated faces, face-down
traps and a full playable hand (`support/busyBoard.ts`, quoted by #3604's later parts). It
samples requestAnimationFrame deltas over an idle window and over a scripted combat turn, times
(#8397) each of `FRAME_PROBE_INPUT_ACTIONS` inputs from its dispatch through `window.__jackioh` to
the frame after it (`probeInputs`: the board's position switches, then hand-overs between the seats,
which redraw the whole board; a card, an attack or a turn's end ended this board's game within nine
moves), and reports per phase the median and p95 frame time, the dropped-frame share (frames over one
expected frame times `FRAME_DROPPED_FACTOR`), the `longtask` count and the idle board's running
`document.getAnimations()` count. A phase over its p95 or long-task budget fails the run, naming
the constant. The budgets live in `apps/web/src/perf/frameBudgets.ts` (CLAUDE.md rule 9) with 5×
headroom for CI's shared runners; judged are only the p95 and the long tasks, so the spec stays
out of the PR smoke list and runs in the daily super run. The spec keeps the client's audio
requests out of Cypress's Command Log (`cy.intercept(…, { log: false })`, #3712): the voice
prefetch fetches hundreds of lines' bytes (R9521000), and each logged request re-renders Cypress's reporter on the
page's own main thread, which the idle window counted as the board's long tasks.
The log itself is hidden too (`hideCommandLog`, #10368): a failed attempt's log stays open, and drawing it made the
retry ten times worse than the attempt and stalled the phases after it.
R5390000: the spec's loop phase keeps its injected busy loop on after its window until the effects
director has shed a stage, polling the page root's `data-fx-shed` (`waitForShedStage`, up to
`FRAME_PROBE_SHED_WAIT_SECONDS`), and fails if the stage stays below `SHED_LOOPS`.

The `input` phase ends on `cy.replayCheck`, which folds its game with `target/release/jackioh`, so the
command builds that binary before the client, into the repository root's `target/` even where
`CARGO_TARGET_DIR` names another directory: the specs read it nowhere else.

```
pnpm --dir e2e probe:frames                 # build jackioh and the e2e client, serve it on :4173, run spec 50
PORT=<port> pnpm --dir e2e probe:frames      # the same on another port (default :4173), so two probes can run side by side
pnpm --dir e2e probe:frames -- --json       # the same report as one JSON object per phase
```

Baseline (#8397, 2026-12-19, the bot's shared machine, 4 cores as GitHub's standard runners have;
headless Chromium 156): three `probe:frames -- --json` runs — idle p95 33.3 to 33.4 ms with
1 long task; combat p95 66.7 to 83.3 ms with 12 to 14; input p95 166.8 to 183.1 ms (median about
140 ms) with 26 to 28. Budgets are 5× the worst p95 and task count rounded up to two significant
figures (idle 170 ms and 5, combat 420 ms and 70, input 920 ms and 140): `FRAME_PROBE_RUNS` in
`apps/web/src/perf/frameBudgets.ts` records the runs, and `frameStats.test.ts` fails a budget that is
not `budgetByRecipe` of them. A run on the same machine with a full vitest suite beside it still
passed every phase (input p95 384.8 ms). The 2026-11-10 baseline (idle p95 350.0 ms, combat 566.7)
gave budgets of 1800 and 2900 ms, under which a lag twenty times the board's own passed.
