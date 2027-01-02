# `jackioh-server`

The authority for everything that is not presentation: identity, usernames (R1432–R1436) and the
activation of new accounts, the collection ledger, saved decks and trios, an active account's tutorial progress
(R320) and settings (R633), each profile's last board (R417), matchmaking in three modes, the
Conquest series, the ranked ladder and the ladder bots it plays itself when the queue is empty
(R1453, R1454, R1451, R1452), and the match itself: one actor per match holding the
`GameState` in memory, one WebSocket per player, `reduce` on every action and `view_for` pushed to
each player after every change (spec §9.1–§9.5, §10.8). Every match that ends leaves a game record
for the card statistics (§9.11, R376–R378). Play together lives here too: friends, blocks and
presence (§9.4), friend challenges, watching a friend's game, shared replays and chat (§9.5), and
Duos co-op, two players against an AI team this server plays, one co-op actor per match (§13).

The client sends intent and renders `view_for`; it never enforces a rule and never sees hidden
information (CLAUDE.md rule 7). Deployment, the schema, RLS and the env contract are in
[`docs/architecture.md`](../../docs/architecture.md).

## How it fits together

```
browser ──HTTPS──▶ Supabase Auth           (sign up, sign in, email confirmation)
browser ──HTTPS──▶ jackioh-server  ──▶ Postgres
browser ──WSS────▶ match actor     ──▶ jackioh-engine (reduce, view_for, legal_actions, fold)
```

The browser authenticates against Supabase Auth directly and sends the access token, which this
server verifies (JWKS, or the HS256 fallback). It never brokers a password outside E2E mode, except
a sign-in by username, which it makes with the account's address and answers without it (R1443).

| Layer | Modules | Rule |
| --- | --- | --- |
| Boot and routes | `main.rs`, `app.rs`, `loops.rs` | the route table (`ROUTES`, in the order the router tries them), the background loops (each started through `loops::spawn_supervised`, which logs a panic as `loop.crashed` or a return as `loop.returned`, both alerts, and restarts the loop; the sweeps feed each step's result to a `loops::FailingStreak`, #3770), `serve`; on SIGTERM or Ctrl-C, `serve_until`'s drain (loops aborted, requests finished, each live match checkpointed and its actor stopped with 1001, and each co-op actor checkpointed, then stopped, #4169; both registries marked draining first, so a match `start` or a rebuild makes once the drain has begun, a rebuild in flight across it or begun after it among them, is stopped the same way, never kept live, every practice claim still settling waited for, R2422000, every rematch create and lobby Start on its own task too, R5296000, every room join too, R5352000, every queue enqueue's sweep too, R5418000, store closed) inside `SHUTDOWN_DRAIN_SECONDS`; then `run_to_end` ends the runtime without waiting for its blocking jobs, so a puzzle generation cut off midway never holds the exit (R8356003) |
| Handlers | `api/*.rs` | `pub async fn <name>(app: &Arc<App>, req: Req) -> ApiResult`; no SQL of their own |
| Match | `actor/match_actor.rs`, `clock.rs`, `registry.rs`, `rooms.rs`, `starts.rs`, `ws_server.rs`, `seats.rs` | state in memory; time from `tokio::time`. The 1v1 actor decides no clock, reconnect or rematch rule (#3101): `jackioh_shared::host`'s pure machine does (`step(host, event, now) -> (host, outputs)`: which clock runs and what an expiry becomes, the disconnect grace, the order every view is sent in, the aim relay, a bot's turn, what a rematch offer meets), and the actor feeds it events and carries out its outputs: a tokio timer (`clock.rs` is only that), a socket send, a store write. The Duos actor is the same driver over `host::duos`'s machine (the mulligan, round and prompt clocks, the grace after which the AI plays a person's seat, the AI's pause and fallback, the ceiling's retry), and `duos/again.rs` keeps the request, the store reads and the wake-up of an offer waiting on a create around `host::again`'s book. `seats.rs` is the seat ledger, the one game each profile holds (a match, a series not over or a co-op match), which every door into a game reserves all its seats through in one step before it writes; the in-match flag stays its record and second guard, boot fills it from the database after bumping `app.seat_epoch`, the reaper's tick reconciles it (`seats.drift`), and a claim on an older epoch writes nothing (R1523000) |
| Wire | `actor/protocol.rs`, `actor/contracts.rs` | every WebSocket frame |
| Persistence | `db/store.rs` (`Db`, `Tx`), `db/pg.rs`, `db/fake.rs`, `db/migrate.rs` | one method per store operation, over Postgres or the in-memory fake. The Postgres pool holds at most `DATABASE_POOL_MAX` connections and logs `db.pool.waited` when a request waits `POOL_WAIT_WARN_MS` or longer for one, at most once a `POOL_WAIT_WARN_EVERY_MS`, with the waits it left out counted in the next line (#9580). It keeps `POOL_MIN_CONNECTIONS` warm with `pg::heartbeat`, pings a connection only once it has sat idle past `POOL_PING_AFTER_IDLE_MS`, and a transaction opens in one round trip and stamps its subject only when it changes (#3208) |
| Ranked | `api/ranked.rs`; the rules are `jackioh_shared::ranked` (#3105), re-exported as `ranked` | Glicko-2, the ladder, the seasons and one rated game decided as data (`decide`) are `crates/shared/src/ranked/`; `api/ranked.rs` reads the standings, calls them and writes what they decide (the leaderboards' queries and the season-open transaction stay here). A rated game reads the rows from Mythic Grape up and its sides', and counts the rest in SQL (`ranked_placed_counts`, `decide_among`, #9579). **Its locks** (R9579000), always in this order, each group by id: the season, shared among results and exclusive to an open (`hold_season`); the seats' economies (`economy_lock_account`); their `profiles` rows (`profiles_lock_many`; a token's side holds its owner's); the season rows, people's then tokens'; the Jlorious grants. Each wait is bounded by `RANKED_LOCK_TIMEOUT_MS`. A write that joins a result's transaction keeps to it, or two results deadlock |
| Ladder bots | `bots/pool.rs`, `calibrate.rs` | the pool's refresh (it sizes the pool and deals decks, trios, wardrobes and grinders, and writes them) with the store rows as the pure decisions read them, and the strengths' measured seed ratings (R1454, R748000, R1834005). What a bot decides is `jackioh-shared` (#3103): its move, pace, aim, emotes and habits are a seat of the match host's machine, and the pairing, the picks, the pool's draws, the usernames and the wardrobe and loadout it wears are `jackioh_shared::bots` (R1453, R641000, R1454, R1452, R639000, R1834005); `bots/mod.rs` names the last as `bots::cosmetics`, where the store's `bots.cosmetics` column and the tests reach it |
| Cosmetics | `cosmetics.rs` (a re-export of `jackioh_shared::cosmetics`, which holds the registry and its `cosmetics.json` since #3104), `loadout.rs` | the cosmetics registry (the card slots, the deck slots: playmat, backdrop, card back, the full arts, an Epic, a Legendary and a Mythic on each full-art card, and its Animated art, a second Epic `animated-<slug>` (R2715000), the registry being the list of those cards (R2655000, R2655001), and the hero portraits, one per portrait id) and its check: no id twice, ids a settings text can carry, one default per kind a player picks and per portrait, a full art naming its own card, its id `full-art-…` or `animated-…`, an `animated-…` one Epic, no default and no second full art of its rarity, or second Animated art, on its card (R1295000, R1297000, R1313000, R2655000, R2715000), an account cosmetic other than its kind's default at `GLOBAL_COSMETIC_FLOOR_RARITY` or better (R1661000), and one `portrait-<id>` entry per portrait id, vanilla the default (R1827000); `is_id_of` checks a deck's pick, `owns_portrait` and `owns_account_cosmetic` whether an account owns a portrait or another account cosmetic (R1833000), and `global_cosmetics` lists what a duplicate's global roll may drop (R1661001), the five portraits but vanilla and #1833's 18 playmats, backdrops and card backs on the shipped registry; the versions are the levels of the variants' ladders (`level`, `ladder`, `levels_below`, `is_next`), each ladder held to its shape, its rarities and its first level's offer by `level_problems` (R3015000, R3015001), and a retired full art or augment owns the levels it maps to (`implied_by`, `row_owns`, R3015006); a level may be a card rarity's default look (`is_default_look`, `default_look`), which every account owns on those cards with no row and which is offered nowhere there (R3343000); `check_pick` refuses a pick that is not of its slot's kind, not offered or not owned where it is worn (R1834001, R2725001), and `level_of_pick` reads which level a card's pick names, an older shape mapped, and `worn_level` the one it wears (R3015005). `loadout.rs` names `jackioh_shared::loadout`, which freezes each seat's loadout as its match starts and says which cards' picks a view makes due (R1834002, R1834003), and reads a seat's picks off the ledger, the settings row and the proficiency rows (`read_seat_picks`) |
| Usernames | `username/` | a username's form, the profanity filter (its blocklists compiled in) and the case-fold key (R1432–R1434) |
| Play together | `social/` | friends, requests, blocks and presence, friend challenges, chat (masked by the usernames' filter), replay shares, the watch socket and the social socket (§9.4, §9.5, R3214000) |
| Duos co-op | `duos/` | co-op rooms, the co-op actor (a `DuosState` in memory, the AI team's seats played by `jackioh_ai::duos_decide`, or a 2v2's team B two more people, R3731002; the round clock, team pings), `finish_match`, which writes a result once and pays every person (R1502000, R3731003), and `live_match_of` (§13) |
| Economy | `economy/store.rs`, `grants.rs`, `rewards.rs`, `packs.rs`, `cosmetic_packs.rs`, `practice.rs`, `quests.rs`, `idempotency.rs`, `news.rs`, `news.json`, `proficiency.rs` | migration 0045's tables (§14.11): `Tx`'s `economy_*` methods, each grant writing its holding and its ledger row together and refusing what the schema's checks refuse before either store, `economy_lock_account`, an opening's lock on its account (R1301003), 0047's practice seeds, and 0067's idempotency keys, a spend's key and the answer it committed, read and written in the spend's transaction under that lock so a retry replays its answer and spends nothing again (R2124000); `grants.rs`, which writes an economy outcome (the `LedgerGrant`s `jackioh_shared::economy` answers, in order, each as its holding's new value and its ledger row) and reads an account's counter rows into the plain counters a decision takes; the pure math, the level curve and pity, forced on top of a card pack's rolled slots (R1298000, R1339001), the tiered roll every drop goes through, one integer draw on a weight table whose lowest tier is the fallback, a floor a fallback too, and the odds it answers (R1339000), the card pack roll, its slots' tiered rarities, the card draw and the dupe chain with a duplicate's global roll for an account cosmetic, in R1339002's draw order (R1301001, R1301002, R1339000–R1339002, R1661001), the token bars (every slot adding its rolled rarity's points to both whatever it grants, `slot_points`, R1953000, R1999000; each bar paying when it reaches its size, R1305000), the cosmetic pack roll and a set track's reward table are `jackioh-shared`'s `economy` since #3104, which `packs.rs` and `cosmetic_packs.rs` call as `decide(records, inputs, seed, now_ms) -> outcome`. A finished game's pay is another (#3104 part 2): `jackioh_shared::economy::rewards::pay_game` decides the Jlore and XP at each mode's rate, the daily cap's partial pay, the track levels and the quests (the pool, `crates/shared/quests.json`, the rhythm, the draws and what each goal counts) from the records `rewards.rs` reads under the account's lock, and `rewards.rs` and `quests.rs` write its grants; the reward hook a finished game pays through (§14.8), for ladder, unranked, Conquest, practice and co-op games at each one's rates (R1502000), holding the Jlore an account's games pay to `JLORE_GAMES_DAILY_CAP` over the UTC day under the account's lock (R1483000), and answering what it paid (`GameEconomy`: each set track's XP before and after and each level it reached, `TrackGain`, and each quest it completed) for the result to animate (#1657); buying and opening a pack, what an opening did to each token bar answered as `BarsSettled`, each in one transaction, the opening's catalog version, cosmetics, seed and result logged in its rows' `ref` (R1301003); opening a cosmetic pack, its slots' cosmetic rarities tiered rolls from a seed and logged the same way (R1306003), and the Chase Shard bar it fills and what the bar buys (R1306000–R1306003); a practice claim's check, its log folded from the seed's setup to the claimed result, no AI move re-run (§14.8, R1303000–R1303003, R2560000); each claim's outcome counted by UTC day in 0078's `practice_claim_counts` (`ClaimBucket`, #2884); and the daily quests (§14.9): their pool and its check (every payout from `QUEST_JLORE_MIN` to `QUEST_JLORE_MAX`, a harder entry paying more), a quest for the cards of every set that ships, and position switches and Radiant upgrades counted as the game's record counts them (R2253000), their rhythm and top-up, the store's read locking the account's schedule so two top-ups at once bring a quest once (R1304000), what a finished game moves through the reward hook and the payout of one that completes (R1304001), and a held quest's daily replace by a fresh draw, counted from the day's `removed` rows (R2210000); and the news (§14.13): `news.json`'s entries, checked at boot (a slug id, a summary of at most `NEWS_SUMMARY_MAX_SENTENCES` sentences, a patch's version in `patches.json`, a known reward, a left-out one defaulting by its patch, R2875003), each live `NEWS_TTL_DAYS` from its `postedAt` (R2875001), and its reward's claim, once per account and entry (R2875000); and card proficiency (§14.14): each seat's own dealt plays from hand (`proficiency_plays`), counted by the reward hook for a ladder, unranked or Conquest game in the result's transaction, each card's level on `PROFICIENCY_LEVEL_PLAYS`, never falling (R3013000) |
| Puzzles | `puzzles/` (`mod.rs`, `daily.rs`, `rush.rs`, `battles.rs`, `boards.rs`, `hall.rs`, `store.rs`, `pool.rs`, `e2e.rs`) | §17.8-§17.15 (#8356, #8357, #8358, #8359, #8362, #8366): migrations 0124's to 0129's tables (`puzzles`, `puzzle_attempts`, `puzzle_profiles`, `rush_runs`, `rush_battles`, `rush_battle_challenges`) over Postgres and the fake; the routes, the pick and its serve check (`jackioh_run::puzzle::revalidate`, R8356000), the judge off the runtime and the one rated, once-counted attempt (`jackioh_shared::ranked::glicko2::rate_game_scored`, R8356001), all behind `App.puzzles` (`PUZZLES_OPEN`, or `E2E=1`, R8356004); and the `puzzles.pool` loop, which keeps Easy's, Medium's and Hard's rating buckets at `PUZZLE_POOL_LOW_WATER`, up to `PUZZLE_POOL_TIER_MAX` puzzles a tier, with `jackioh_run::puzzle::generate` (R8356003), only while no game is live and few requests have just arrived, resting after each seed (R9576000), and past it for a tier in which an account's pick found fewer than `PUZZLE_POOL_ACCOUNT_LOW_WATER` left (R9411000); and the Daily puzzle (`daily.rs`): each UTC day's three, made from the day's stream by the `puzzles.pool` loop before anyone asks (R9092000), or by a request that finds one missing, off the request (R8357000), its dailies and streak (R8357001) and its archive (R8357002); and Puzzle Rush (`rush.rs`): the pick by aim (R8358000), a run's clock and strikes (R8358001), its one settling, and the `puzzles.rush` loop that settles abandoned runs (R8358002); and Rush battles (`battles.rs`): two Mixed runs over one drawn list and their one settling (R8359001), a friend's challenge (R8359002), the in-memory rated queue and its simulated opponent (R8359003, `jackioh_shared::puzzle::ghost`) and the battle rating (R8359004); and the leaderboards (`boards.rs`): who is listed (R8362000), their keyset pages (R8362001) and the pages kept in memory (R8362002); and the Hall of Fame (`hall.rs`): the build's puzzles stored once a process (R8366000) and the card backs its solves earn (R8366003). Rows are locked player, run, puzzle, in that order, and to settle a battle players by id, battle, runs, never inside a run's own transaction |
| Device accounts | `device_accounts/` (`mod.rs`, `store.rs`, `turnstile.rs`) | a visitor's account with no sign-up, behind `GUEST_PLAY` (R10417000 to R10417004): its two routes, its key, the routes it reaches and the match and co-op sockets' offer of it (R10418003, R10637002); and the check with Cloudflare, which `api/activation.rs` asks too |
| Battlegrounds | `battlegrounds/` (`mod.rs`, `actor.rs`, `registry.rs`, `store.rs`, `lobby.rs`, `lobby_store.rs`, `protocol.rs`, `ws.rs`; ranked: `queue.rs`, `careers.rs`, `ratings.rs`, `board.rs`, `ranked_store.rs`; its statistics: `records.rs`, `stats.rs`, `stats_store.rs`; its puzzles: `puzzles/`; `e2e.rs`) | the mode behind `BATTLEGROUNDS` (R9249050, `docs/battlegrounds.md`): `is_open`, and `ensure_open`, which every one of its routes calls first; `start_game`, the live lobbies (below, The Battlegrounds socket) and the custom ones (`lobby.rs`, R9258000); ranked, its pay and its statistics (below, Ranked Battlegrounds); and its puzzles (§18.15, #9973), served, judged and rated by `puzzles/`'s helpers and under its limits, over migration 0154's tables |
| Jlore Jlards | `jlards.rs` | a mode of the duel's own queue, rooms, lobbies and rematches (R10375000, `docs/jlore-jlards.md`), so what is its alone is its switch: `is_open`, which `read_mode_choice` and `ladder_asked` read, and `ensure_may_start`, the last check before a match of it is made (R10375003) |
| Dev tools | `api/dev.rs` | a dev account's own grants and clears (§14.10, R1300000): XP, Jlore, the fill, every cosmetic alone (R3156001), the clears and a token bar filled so it pays (R1310003), each one transaction of ledger rows marked `dev`; 403 `forbidden` to any account `DEV_PROFILE_IDS` does not list (and, under `E2E=1`, to any but the `e2e-econ` fixture, R1310004) |
| Config | `env.rs`, `config.rs` | every environment variable and every server number |

There are no traits: `Db`, `Tx` and `Auth` are enums with one variant per implementation (`Pg` and
`Fake`, `Supabase` and `E2e`). A transaction is `let mut tx = app.db.begin(sub).await?; …;
tx.commit().await?`.

**The seams to the pure crates.** `actor/engine.rs` is the one path to the engine's game functions
(`create_game`, `begin_game`, `reduce`, `legal_actions`, `view_for`, `fold`) and deals All Random's
decks with `jackioh_ai::build_ai_deck` (R258), leaning a seat's deck on the set its player picked,
"newest" being the newest set that ships (`deal_random_deck(seed, lean_of(lean))`, R1372, R924000); it calls
`jackioh_cards::register_all()` first. A ladder bot's moves come from `jackioh_ai::decide_styled`
(`jackioh_shared::bots::decide`, which the actor runs when the machine asks), on the blocking pool so no search holds up the runtime (R1452). Every whole-log
fold on an async path (a rebuild's three, a replay's opening, the reaper's, a finished match's one, before its result's transaction, which its quests and its game record share (#2213), a refiled game record's) runs there too,
one job per call, through `actor::engine::off_runtime`, its thread set up by `App::engine_thread` (#1035). The
deck and trio rules are `jackioh_engine::validator`, the same module the client runs through WASM;
no rule is restated here. The Conquest series' transitions and projection are `jackioh_shared::series`
(R330–R337), which `api/series.rs`, `api/queue.rs` and `actor/rooms.rs` call, as they call `jackioh_shared::bots::pick`; `db/store.rs` and
`loadout.rs` re-export its types. The loadout rule (SPEC §10.8, R1834002, R1834003, R3013002) is
`jackioh_shared::loadout`: what a seat wears when its match starts (`SeatPicks::freeze`, `freeze_loadout`,
`freeze_stamps`, `worn_stamps`), and `shown_defs`, `cards_due` and the deal they read (`dealt_cards`, which
`actor/engine.rs` re-exports), called natively by `actor/registry.rs`, `actor/match_actor.rs` and `api/replays.rs`;
`loadout.rs` keeps the store reads that build their records and names the rest as it always has. A co-op match calls the engine's Duos functions (`duos_create`,
`duos_begin`, `duos_reduce`, `duos_legal_actions`, `duos_view_for`,
`duos_fold`) and the AI's `duos_decide` the same way, deciding nothing of its own (§13). The
catalog and its version are compiled in from `crates/cards`.

## Running it

```
cargo build --release -p jackioh-server
E2E=1 target/release/jackioh-server                  # the test-server mode e2e uses: :8787, fixture accounts, in-memory store
target/release/jackioh-server --help                 # every subcommand
```

Against a Supabase project, copy `crates/server/.env.example` to `crates/server/.env`, fill it in,
and export it: the binary reads the process environment and nothing else.

```
set -a; . crates/server/.env; set +a
target/release/jackioh-server migrate           # 1. the schema: every migrations/*.sql in order, ledger in app.migrations
target/release/jackioh-server seed-catalog      # 2. public.cards at the compiled-in catalog version, public.cosmetics and the starter cards (again after every patch)
target/release/jackioh-server seed-accounts     # 3. active test accounts, which skip sign-up (optional); refused under NODE_ENV=production
target/release/jackioh-server                   # 4. serve (the default subcommand)
```

`release` runs 1, 2 and then serves; it is what the Docker image (`Dockerfile`) runs in its
Cloudflare container behind the `jackioh` and `jackioh-staging` Workers (wrangler.jsonc,
`apps/edge`), on every boot: a deploy, and each wake after the container has slept, migrates and
reseeds the database itself. Both steps are idempotent.

- **Migrations are append-only.** `migrate` refuses to start when a file the database already
  applied has changed (its FNV-1a checksum in `app.migrations`). Change the schema with a new file.
  `tests/store/migrations_pinned.rs` pins every checksum, and a new migration adds its line there.
- **Invite clusters.** `invite-clusters [--window=<seconds>] [--min-accounts=<N>]` is SPEC §9.8's
  watch for accounts sharing an IP hash: it reads `account_activations` (`DATABASE_URL`) and prints a
  Markdown table of every hash that at least N distinct accounts (default `INVITE_CLUSTER_MIN_ACCOUNTS`,
  6) became active from in the window (default `INVITE_CLUSTER_WINDOW_SECONDS`, a week; at most the 30
  days the table is kept), with its account and activation counts. It is read-only and advisory: nothing
  is banned or disabled, since a campus or a carrier's NAT puts many honest players behind one hash,
  and a hash is printed shortened to `INVITE_CLUSTER_HASH_PREFIX_LEN` characters.
- **Moderation.** `moderate ban <profile-id>` / `moderate unban <profile-id>` ban an account and
  restore it through `profiles_set_status`: a banned account's next Active request answers
  `account_banned` and its `/ws/match` socket is refused, while the running actor is untouched
  and the reaper owns the in-flight game (the account-deletion posture, so a ban lands at once
  even mid-match). `moderate new-accounts off` / `moderate new-accounts on`
  pause and resume new accounts for everyone, the only global pause (§9.4, R10423003): an activation is 503
  `sign_ups_paused` meanwhile, touching no account or session. Each lever is idempotent and prints what changed (`banned <id>`, `already banned
  <id>`, `new accounts paused`, …); an unknown profile is refused
  without writing anything, and a pending account is never unbanned — that would skip
  Cloudflare's check and R111's launch grant, so ban pending accounts only to stop abuse. A lever that changes something
  leaves two records: the line it prints, and one `admin_actions` row in its own transaction
  (R3074000's audit, migration 0096) with no profile, its route (`MODERATE_ROUTES`, such as `CLI
  moderate ban`), the request and the state before and after. A lever that changes nothing (an `already …`, an unknown profile, a
  pending account's unban) writes no row. The dev dashboard's Audit page shows the rows.
  `moderate chat-reports` is the one read among them, and writes nothing: every chat report the
  store holds (B53), oldest first, each with when and why it was made, the reporter's and the
  sender's profile ids and the message as stored. A report goes with its message after
  `CHAT_RETENTION_DAYS`, so `docs/compliance.md` §6 reads them weekly.
- **A reported match.** `match-export <match id> [--out=<file>]` writes one stored match as the file
  `cargo jackioh replay` folds, as the server folds it, the win-rate snapshot and an All Random deal
  included ([A match its log does not reproduce](#a-match-its-log-does-not-reproduce)).
- **Seasons.** `season-start --dry-run` walks R609's season open and soft reset and rolls it back,
  printing the report; without the flag it commits. Re-running is safe.

## Environment

`env.rs` validates everything at boot and refuses to start on any missing or malformed value, naming
each. Under `E2E=1` the Supabase, database, pepper, origin and catalog variables default to fixture
placeholders (`app::load_server_env`).

| Variable | Required | What it is |
| --- | --- | --- |
| `SUPABASE_URL` | yes | `https://<ref>.supabase.co` |
| `SUPABASE_SECRET_KEY` | yes | `sb_secret_…`; bypasses every RLS policy, server only |
| `DATABASE_URL` | yes | the Postgres connection string for the transactions of §9.4 and §9.5 |
| `DATABASE_POOL_MAX` | no | the most connections the Postgres pool holds, a whole number from `POOL_MAX_FLOOR` (5) to `POOL_MAX_CEILING` (100), default `POOL_MAX_DEFAULT` (10); anything else refuses the boot, and the boot logs the size (`db.pool.opened`). Every request shares them, so raise it when the log says `db.pool.waited`. The database has its own limit: `DATABASE_URL` is Supabase's session pooler, where each open connection holds a database connection, and a deploy briefly runs two servers, so twice this must fit under the limit the Supabase dashboard shows (#9580) |
| `DATABASE_KIND` | no | which managed Postgres `DATABASE_URL` names (#9323): `supabase`, the default when unset, or `amplify`, for which `migrate` first makes `app.auth_users` (`amplify/0000_auth_users.sql`) and the migrations and the store name it in place of `auth.users` (`db::kind`); any other value refuses the boot |
| `AMPLIFY_DATABASE_URL` | no | read in place of `DATABASE_URL` while `DATABASE_KIND` is `amplify`: `postgres://amplify_admin@<host>:5432/amplify`, with no password, so going to Amplify or back changes `DATABASE_KIND` alone (#9323) |
| `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY`, `AWS_REGION` | with `DATABASE_KIND` `amplify` | the AWS key the server asks for its database password with, a token of an hour at most (`db::token`); `DATABASE_URL` then names the host, the database and `amplify_admin`, and no password. The same key signs the deletion of an account (`auth::amplify`). It is secret |
| `AMPLIFY_BACKEND_URL`, `AMPLIFY_BACKEND_PUBLISHABLE_KEY` | with `DATABASE_KIND` `amplify` | where Amplify checks a sign-in (`https://<branch>--<app>.backend.amplify.app`, no path) and its public key, which every call carries (#9324, `auth::amplify`). The `SUPABASE_*` names are still required and unread |
| `JLORE_LOGIN_URL` | no | the Jlore Studios login's https address, with no path; empty, the server does not use it (R10222000, `jlore/`) |
| `JLORE_ID_DOMAIN`, `JLORE_MESSAGE_KEY` | with `JLORE_LOGIN_URL` | the domain of the login's stand-in addresses, and the `whsec_` key it and the server sign their messages with. The key is secret, and set before the address. With the domain and no address, an account of the login's that was never let in here gets no player (R10222007) |
| `JLORE_MOVE_PLAYERS` | no | `yes`: `release` first moves every player to the login `JLORE_LOGIN_URL` names, and does not start while the login or Amplify does not answer (R10222007, `jlore::moving`). `list`, or `list https://…` on a site without `JLORE_LOGIN_URL`: the server only prints, beside its start, each player the move would leave behind, and a last line saying the list is done |
| `COPY_SUPABASE_DATA` | no | a label, such as the day's date: `release`, on Amplify, first copies what `DATABASE_URL`'s Supabase holds into Amplify's database, once for each label (R9324007, `db::copy`). The accounts are made in Amplify under the ids they had, with no password. A new label copies again **over whatever Amplify's database holds**, so empty it once the site has moved |
| `COPY_KEEP_ACCOUNTS` | with `COPY_SUPABASE_DATA` | the accounts that copy keeps, comma-separated profile ids; every other player is left behind as if deleted (R9324008). Secret, as `DEV_PROFILE_IDS` is |
| `CODE_PEPPER` | yes | ≥ 32 characters; keys the HMAC over IP addresses and a kept request's body |
| `ENGINE_SECRET_KEY` | yes, unless `E2E=1` | 32 random bytes in base64 (`openssl rand -base64 32`): the AES-256-GCM key every game's seed and checkpoint is sealed under in the database (`seal.rs`, #5717, R5717000), so the database, its link and its backups hold no live game's hidden state. `migrate` (so `release`) also refuses while a stored value names a key it does not hold. A Worker secret, different per Worker, with an offline copy: lost, no game in progress resumes and no replay opens (`docs/deploy-cloudflare.md` section 4) |
| `ENGINE_SECRET_KEYS_OLD` | no | comma-separated, each like `ENGINE_SECRET_KEY`: keys a rotation still opens with (R5717001). The next `migrate` re-seals every value under `ENGINE_SECRET_KEY`, after which a key may leave this list, unless `kept_bans` still has rows made with it (R10222009, `docs/incident-runbook.md`) |
| `CATALOG_VERSION` | no | the server always serves the version compiled into the binary (`cargo jackioh catalog-version`); a different value only logs a warning, so a stale host value never stops a deploy (R105, R388, #488) |
| `SUPABASE_JWKS_URL` | no | defaults to `${SUPABASE_URL}/auth/v1/.well-known/jwks.json` |
| `SUPABASE_JWT_SECRET` | no | ≥ 32 characters; the HS256 secret the project signs sign-in tokens with, preferred over the key set's public keys because HMAC holds if every elliptic curve and RSA is broken (#5714, #5724). Whoever holds it can sign in as anyone: a Worker secret only |
| `PORT` | no | default 8787 |
| `PUBLIC_ORIGINS` | no | allowed browser origins, for CORS and the WebSocket `Origin` check (R162) |
| `NODE_ENV` | no | `development`, `test` or `production`; `E2E` with `production` is refused |
| `E2E` | no | BUILD M8's test-server mode: fixture auth, accounts and codes, the in-memory store, and a puzzle pool nothing fills but `POST /api/e2e/puzzles` |
| `TRUSTED_PROXY_HOPS` | no | R190's `X-Forwarded-For` entries the deployment's proxies append, 0 to 5, default 0; wrangler.jsonc sets 1, since the Worker replaces the header with `CF-Connecting-IP` (calibrate from the `api.forwarded_for` log line) |
| `DEPLOYED_COMMIT` | no | the full sha `wrangler deploy --var DEPLOYED_COMMIT:<sha>` names, which the Worker hands the container; `GET /api/catalog`, `/healthz` and `/readyz` report it as `x-deployed-commit`, and the Worker restarts a container whose `/healthz` names another |
| `LADDER_BOTS` | no | `on` seats a ladder bot against a ranked ticket of any mode left alone past its fallback time (a Conquest ticket's in a series, R641000), and keeps the bot pool (R1453, R1454, R1452); off unless `on` (unset or `off`), and any other value refuses the boot. The bots decide in this process, so turning it on wants a host with room for the AI's search (wrangler.jsonc's `instance_type`) |
| `BATTLEGROUNDS` | no | `on` opens the Battlegrounds mode (`battlegrounds/`, R9249050); off unless `on` (unset or `off`), when every route of it is a 404 and `/api/auth/me` says `battlegroundsOpen: false`, and any other value refuses the boot. End-to-end mode has it on. wrangler.jsonc holds it `off` in production and `on` in staging |
| `GUEST_PLAY` | no | `on` opens device accounts (`device_accounts/`, R10417000) and Casual, the unranked queue, to people and visitors, with its AI opponents (R10418000, R10418001), every private lobby but a Conquest one and the co-op game to visitors (R10419000, R10637001, R10637002), a solo Puzzle Rush that is not kept to guests (R10637004), and, where `BATTLEGROUNDS` is on, its unranked queue to both and its custom lobbies to visitors (R10421000, R10421003); off unless `on` (unset or `off`), when their routes are 404 and a device key is no credential, and any other value refuses the boot. End-to-end mode does not open it. wrangler.jsonc holds it `off` on both sites |
| `TURNSTILE_SITE_KEY` | for sign-up | the Turnstile widget's public key, which `GET /api/account/activation` and `GET /api/device-accounts` give the browser. Missing, the server starts, no new account becomes active (503 `unavailable`) and it logs `sign_up.closed` as an error, naming what is missing (R10423001); nor does it make a device account while `GUEST_PLAY` is on (R10417002). Under `E2E=1` an activation passes a fixture token alone, whatever the keys |
| `TURNSTILE_SECRET_KEY` | for sign-up | checks the widget's tokens with Cloudflare; missing, as `TURNSTILE_SITE_KEY`. Secret |
| `JLARDS` | no | `on` opens Jlore Jlards (`jlards.rs`, R10375003); off unless `on` (unset or `off`), when `jlards` is a queue, room, lobby and ladder name the server does not know, nothing starts a game of it and `/api/auth/me` says `jlardsOpen: false`, and any other value refuses the boot. End-to-end mode has it on. wrangler.jsonc holds it `off` in production and `on` in staging |
| `CREATE_ISSUES_TOKEN` | no | a token that may open issues in `GITHUB_ISSUES_REPO`, with which the server files a match its own log does not reproduce ([below](#a-match-its-log-does-not-reproduce)); unset, such a match is only logged. Secret |
| `GITHUB_ISSUES_REPO` | no | the `owner/name` those issues go to; default `Jlore-Studios/JackiOh` (`BUG_REPORT_REPO_DEFAULT`) |
| `DEV_PROFILE_IDS` | no | the dev accounts (§14.10, R1300000): comma-separated profile ids, each the account secret ID `/account` shows; unset, none. A malformed id refuses the boot, naming it. Only the boot reads it: no catalog stamp grants anyone (R1310001), so `seed-catalog` does not. The boot logs how many, never which |
| `ALERT_RESEND_API_KEY` | no | a Resend API key with Sending access for jackioh.com, with which an alert is emailed to `ALERT_EMAILS` ([Alerts](#alerts), #3595); unset, no alert is emailed. Secret |
| `ALERT_EMAILS` | no | the addresses an alert is emailed to, comma-separated; an entry that is not an address is left out with a warning that never prints it, and nothing here refuses the boot. A Worker secret, since the repository is public; the boot logs how many, never which |
| `PLAYER_RESEND_API_KEY` | no | a Resend API key with Sending access for jackioh.com, apart from the alerts' key, with which the daily games' "your move" emails go ([Daily games](#daily-games-913-3727), #3727); unset, no player is emailed. Secret |
| `VAPID_PRIVATE_KEY` | no | the daily games' Web Push signing key (RFC 8292): the raw P-256 private scalar, base64url without padding; unset, or no pair with `VAPID_PUBLIC_KEY` (logged as `daily.push.keys_refused`), no push is sent. Changing the pair makes every push service answer 403 to the subscriptions made under the old one, and the next push deletes them; each device turns push on again. Secret |
| `VAPID_PUBLIC_KEY` | no | its public half, the raw uncompressed point (65 bytes) in base64url, which `GET /api/daily/settings` gives the browser to subscribe with; a Worker secret beside the private half, so the two always match |
| `DEV_TOTALS_URL` | no | R8150003: where the site serves its development statistics files (`db::stats_files`, R8150000), or a local directory for `balance-watch` and `card-stats`. Set, the development games' totals are read from the files and the live games' from the database, and the kept answers' generation adds the files' (`stamp.json`); unset or empty, the database's totals are read whole. wrangler.jsonc holds it empty until the deploy serves the files (#8150) |
| `DEV_STRICT` | no | the dev dashboard's strict mode (§14.10, R3074000): `on` (the default when unset) keeps a hand-set rating off the public ladder until it is reset (R3074001); `off` shows it. It asks nobody for a two-step code (R9324009). wrangler.jsonc sets `on` for production and `off` for staging, and end-to-end mode defaults it to `off`. Any other value refuses the boot |

`migrate` reads `DATABASE_URL`, `DATABASE_KIND`, `ENGINE_SECRET_KEY` and `ENGINE_SECRET_KEYS_OLD`: it seals the rows migration 0110
finds in the clear (R5717002), needing the key only when there are some, and checks and rotates the keys of the
sealed ones. `moderate` and `seed-accounts` read the same environment (`seed-accounts` also
`SEED_ACCOUNTS_PROJECT` and `SEED_ACCOUNTS_PASSWORD`); `stats-cards`, `stats-import`,
`stats-export`, `match-export`, `balance-watch` (without `--file`), `timing-fit` and `cosmetics-fit` read `DATABASE_URL`. The client's half is `VITE_*` (`apps/web/.env.example`); `env.rs`'s
`PUBLIC_ENV_VARS` and `SERVER_ONLY_ENV_VARS` are disjoint by design.

## HTTP surface

Every response is JSON; errors are `{ "error": { "code", "message", "details"? } }` with the codes
of `ApiErrorCode` (`api/http.rs`). Each route declares its auth level in `app.rs`'s `ROUTES`: `None`
(open), `User` (a verified token and a profile of any status: the sign-up screen) or `Active` (also
`status = 'active'`; a pending account gets 403). A wrong method on a known path is 404, and so is a path whose parameter decodes to text holding a NUL (U+0000), which names no route (R5160000); a body over
`API_MAX_BODY_BYTES` (131,072 bytes, the account statistics cap, R1142000) or not a JSON object is 400. Every route counts against §9.8's per-account rate limit,
`API_REQUESTS_PER_MINUTE` a minute (R109), keyed on the caller's profile or, for a request that names
none, its address hash (R157); a refusal is 429 `rate_limited` with its wait (R192) and is logged as
`api.rate_limited`, and a key refused more than `API_REJECTION_ALERT_THRESHOLD` times inside
`API_REJECTION_ALERT_WINDOW_MS` raises `api.rejections.unusual`, once a window (R1717000).
Once this server has resolved an account's profile (`KnownProfiles`, at most `KNOWN_PROFILES_MAX` users),
a request from it while its budget is spent is refused before the store is read, and every match, co-op,
watch and social socket upgrade counts as one request against the same budget (R2478000, R3214000). A request whose caller
passes auth, the rate limit and the gate refreshes its queue presence (R897000), held from its token's
check until the answer (R9574000), and, for an active account or a visitor while `GUEST_PLAY` is on (R10419002), its presence to friends, written at most
once a `PRESENCE_TOUCH_EVERY_MS` (R3210000).

A device account (R10417000) sends `Authorization: Device <key>`. It reaches the routes `DEVICE_ROUTES` lists
(`device_accounts/mod.rs`), `GET /api/auth/me`, `POST` and `DELETE /api/queue` (Casual, R10418000), a private lobby's but for
`invite` (R10419000, R10637001), a rematch's (R10419001), a co-op game's live read and Play again (R10637002), and Battlegrounds' queue, lobbies but for `invite`, and own game (R10421000,
R10421003). `/ws/match` (R10418003), `/ws/duos` (R10637002) and `/ws/battlegrounds` (R10421003) take the key as the
subprotocol `jackioh.device.v1.<base64url key>`, and any other signed-in one answers it 403
`device_forbidden` before a lookup (R10417001). To open a route to it, add the route there and to the list in
`tests/api/device_accounts.rs`; on an `Active` one a pending person then passes too, so ask first for the age check
and the terms they may still owe (`assert_visitor_agreed`). A route that starts a game for one calls
`seats::admit_visitors` with its people just before it reserves their seats: it asks the store who is a visitor, so each
is counted toward the guest places and their network's share, and keeps the network for a restart (R10639000).

The Bot API (SPEC §9.14, `bot_api/`) adds a fourth level, `Bot(scope)`, shown below as `bot <scope>`: a
live `Authorization: Bot <token>` holding the scope, of an active account. Only those routes take a token;
any other answers one 403 `bot_forbidden` (R7858002), and a refused token one 401 after
`BOT_AUTH_RESPONSE_FLOOR_MS` (R7858001). A token's request also counts against `BOT_REQUESTS_PER_MINUTE`
for the token (R7858005), never refreshes its account's presence (its queue join and read keep only its own
ticket, R9028000), runs its transactions stamped with its id so every
ledger row records it (R7858000), and `/api/bot/` carries no CORS header (R7858006). `BOT_API_LIVE` turns
all of it on, and has since #7865; turned off, all of it is off. The retention loop deletes a token's
conduct rows past `BOT_CONDUCT_RETENTION_DAYS` and its hour counts past `BOT_HOUR_COUNTS_RETENTION_DAYS`, and
both of a token its account's deletion took (`purge_bot_records`, R7865001). The same step deletes an arena
ticket closed over `QUEUE_TICKET_CANCELLED_KEEP_SECONDS` ago, each token's newest aside, and clears the address
hash of every arena or queue ticket closed and that old, a queue ticket's age from its enqueue (R8776000).

| Method | Path | Auth | What |
| --- | --- | --- | --- |
| `POST` | `/api/auth/signin` | none | E2E mode only: a fixture account's session |
| `POST` | `/api/e2e/reseed` | none | E2E mode only, elsewhere a path nobody serves (404): R144's reseed on demand, which spec 10 calls first; answers `{ profiles, grantedCards, codes }`. The fixtures: `e2e-p1` and `e2e-p2`, active and granted every card past their starter cards; `e2e-pending`, pending, for spec 10; and `e2e-econ`, pending and a dev account in E2E mode alone, for spec 45, the one that walks the economy (R1310004) |
| `POST` | `/api/e2e/rate-limits/reset` | none | E2E mode only, elsewhere a path nobody serves (404): R7887000, the API's R109 limiter emptied, every key's counts and refusals; answers `{ cleared }`, the keys it held. The e2e suite's `before:spec` calls it, so each spec file starts with every fixture account's whole minute; the reseed leaves the limiter alone |
| `POST` | `/api/auth/username-signin` | none | a username and password: the session, never the address. Limited per address (refused sign-ins only) and per username (every try); the provider is told the caller's network (R1443) |
| `GET` | `/api/auth/me` | user | profile status, `guestPlay`, whether `GUEST_PLAY` is on (R10420004), whether a code is still needed, the current match, series and live co-op match (`currentDuosMatchId`, R1566000), or, while a bot token of the caller's plays that match or series, both null and `botGame: { name }` (left out otherwise, R8982000), the caller's `username: { name, nextChangeAt, promptOwed }` (R1435), `ageCheckOwed` and `termsOwed` (R757000, R757001), `queued` (R897000; a bot token's ticket does not count, R8982000), `battlegroundsQueued` (R9257000), and `isDev`, whether `DEV_PROFILE_IDS` lists the caller (R1300000) |
| `GET` | `/api/auth/second-factor` | none | On Amplify only, as the three below (503 elsewhere): `{ on, proved }`, whether the account has an authenticator app and whether this session proved a code from it. Each reads its bearer token itself, since the session may still owe the code (R9324002) |
| `POST` | `/api/auth/second-factor` | none | starts an app: 201 `{ secret, uri }`, their only showing; 409 while one is on |
| `POST` | `/api/auth/second-factor/prove` | none | `{ code }`: proves this session and turns a new app on; 400 `invalid_code`, 404 with no app, 429 past R9324003's limit |
| `DELETE` | `/api/auth/second-factor` | none | turns the app off, from a session that proved it |
| `POST` | `/api/jlore/notice` | none | the Jlore Studios login's `{ type, person }`, signed as Standard Webhooks says (R10222002): 204 once done or already known, 401 unsigned, 404 on a site without the login; anything but 204 and it is sent again |
| `POST` | `/api/jlore/address` | user | asks the login whether the caller has an address there by now (R10222003): 200 `{ emailVerified }`, 503 while it does not answer |
| `GET` | `/api/profile` | active | the account screen: who the caller is, their record and win rate over the games they played, not a bot token's (R8984000), and when the account was made (`createdAt`, R3733000), and the profile picture and frame it picked (`face`, null for each it never did, R10039001) |
| `PUT` | `/api/profile/face` | active | `{ picture?, frame? }`: picks the profile picture, the frame around it or both, a key left out kept: 200 `{ face }`; 400 for an id of another kind or one the account does not own, nothing written (R10039001) |
| `GET` | `/api/username/preview?name=…` | active | the exact username a save would give, tag included, or why it is refused (R1432–R1435) |
| `PUT` | `/api/username` | active | save the previewed username: 200 `{ username }`; saving the name the caller already has writes nothing and answers 200 `{ username, preview }`, `preview` the cooldown verdict while the clock runs and the unchanged one otherwise; 409 with a fresh preview when the outcome changed or the cooldown blocks a new name (R1434, R1435) |
| `POST` | `/api/username/skip` | active | answer the username prompt by keeping `Player#n` (R1435) |
| `DELETE` | `/api/account` | user | delete the caller's account and every row only it owns; 409 in a live match, series, co-op match or running daily game (each past its deadline lost on time first, R3727008), or while its bot is in a running arena or qualifier game (R8923000) |
| `POST` | `/api/account/bots` | active | `{ name, scopes, expiresInDays }`: mints a bot token, 201 `{ token, bot }`, the token's only showing; 409 while `BOT_API_LIVE` is false or at `BOT_TOKENS_MAX` live tokens, 403 `email_unverified` or `forbidden` (younger than `BOT_ACCOUNT_MIN_AGE_DAYS`), 400 for a bad name, scope or life (R7858003) |
| `GET` | `/api/account/bots` | active | `{ bots }`: every token of the account, newest first, never its hash (R7858003) |
| `DELETE` | `/api/account/bots/:id` | active | revokes a token, again harmlessly; 404 for one the account lacks (R7858003) |
| `GET` | `/api/account/bots/:id/standing` | active | `BotTokenHealth`: one of the account's tokens' standing as `GET /api/bot/v1/standing` answers it, its qualifier progress and its arena rating, for the bots page; 404 for one the account lacks (R7863000) |
| `GET` | `/api/bot/v1/me` | bot account:read | `BotApiMe`: the account, the token's name, scopes, standing and expiry (R7858000) |
| `GET` | `/api/bot/v1/standing` | bot account:read | `BotApiStanding`: the token's standing (an ended suspension lapsed first), strikes, `suspendedUntil`, the reasons last set and every signal's reading over the games since the standing began (R7860020) |
| `GET` | `/api/bot/v1/collection` | bot account:read | `BotApiCollection`: each card owned, by id |
| `GET` | `/api/bot/v1/wallet` | bot account:read | `BotApiWallet`: the Jlore held and the unopened card packs |
| `GET` | `/api/bot/v1/quests` | bot account:read | `BotApiQuests`: `GET /api/quests`' answer |
| `POST` | `/api/bot/v1/quests/:questId/replace` | bot economy:write | `POST /api/quests/:questId/replace`, its `Idempotency-Key` required (R7858002) |
| `GET` | `/api/bot/v1/decks` | bot account:read | `BotApiDecks`: the saved decks |
| `PUT` | `/api/bot/v1/decks/:id` | bot decks:write | `PUT /api/decks/:id`'s save and checks, answering `BotApiDeck` |
| `GET` | `/api/bot/v1/trios` | bot account:read | `BotApiTrios`: the saved trios |
| `PUT` | `/api/bot/v1/trios/:id` | bot decks:write | `PUT /api/trios/:id`'s save and checks, answering `BotApiTrio` |
| `POST` | `/api/bot/v1/packs/open` | bot economy:write | `{ pack }`: `POST /api/packs/open`, its `Idempotency-Key` required, answering `BotApiOpenedPack` (R7858002) |
| `POST` | `/api/bot/v1/qualify` | bot play:arena | `{ deckId }`: a qualifier against a house bot, answering `BotApiQualifierMatch` (`{ matchId }`) to join on `/ws/match`; 403 `bot_forbidden` off probation, 409 or 429 past the account's caps, 503 with no house bot free (R7861003, R7861006) |
| `GET` | `/api/bot/v1/qualify` | bot account:read | `BotApiQualifier`: the token's standing and its qualifier window's progress (R7861001), qualified whenever it is past probation (R9412001) |
| `POST` | `/api/bot/v1/arena/queue` | bot play:arena | `{ deckId }`: a ticket at the token's arena rating, the sweep run at once, answering `BotApiArenaTicket`; 403 `bot_forbidden` unless its standing admits the arena, 409 `already_queued` with `details.ticketId`, 409 or 429 past the caps (R7861004, R7861006) |
| `GET` | `/api/bot/v1/arena/queue` | bot account:read | `BotApiArenaTicket`: the token's newest ticket, `status` `none`, `open`, `matched` (with `matchId`) or `cancelled` |
| `DELETE` | `/api/bot/v1/arena/queue` | bot play:arena | leaves the queue, a ticket it cancels counting one queue churn (R7861010); answers `BotApiArenaTicket` |
| `GET` | `/api/bot/v1/arena/rating` | bot account:read | `BotApiArenaRating`: the token's arena rating and deviation in whole points and its record (R7861007) |
| `POST` | `/api/bot/v1/ranked/queue` | bot play:ranked | the queue's own body (`POST /api/queue`'s); the token's ticket as its account's one ticket, at its own rating (R7862004), the queue's shared sweep waited for at most `QUEUE_JOIN_WAIT_MS` (R9573000), answering `BotApiPeopleTicket`; 403 `bot_forbidden` below the entry bar (R7862000), 409 while its account is queued or in a game, its person included (R7862002) |
| `POST` | `/api/bot/v1/casual/queue` | bot play:casual | as the ranked one, in the unranked queue, which pairs a person with it only when their `matchPlayerBots` is on (R7862003) |
| `DELETE` | `/api/bot/v1/ranked/queue` | bot play:ranked | leaves that queue: cancels only the token's own open ticket of it, counting one queue churn (R7862010), none for a ticket a pairing claimed first (R9565000); answers `BotApiPeopleTicket` |
| `DELETE` | `/api/bot/v1/casual/queue` | bot play:casual | as the ranked one, for the unranked queue (R7862010) |
| `GET` | `/api/bot/v1/queue` | bot account:read | `BotApiPeopleTicket`: the token's newest human-facing ticket (`queue` `ranked` or `casual`), `status` `none`, `open`, `matched` (with `matchId`, or `seriesId` for Conquest) or `cancelled`; an open one's read keeps it alive, as its join does, and nothing its account's person sends (R9028000) |
| `GET` | `/api/bot/v1/match` | bot account:read | `{ matchId, seriesId }`: the game its account's seat is in while this token drives it, nulls for none (R7862009) |
| `GET` | `/api/bot/v1/ranked` | bot account:read | `?ladder=` `constructed` (the default) or `random`: `BotApiRank`, the token's own season row, never its rating (R7862004) |
| `GET`, `POST` | `/api/bot/v1/series/:id`, `/api/bot/v1/series/:id/pick` | bot play:ranked | the Conquest series the token plays, and its pick, as `/api/series/:id` and its pick answer its account; 404 to a token not bound to it (R7862009) |
| `POST` | `/api/bot/v1/challenges` | bot play:casual | `{ friendId, mode }` as `POST /api/challenges`, from the owner's account, counted in its `CHALLENGES_PER_HOUR`: Best of 1 or All Random only (400 for Conquest), 403 `bot_forbidden` below the entry bar; the friend sees `fromBot` (R7862008). Once the token can no longer play a person, the friend's join is 404 and closes it (R9208000) |
| `POST` | `/api/account/consent` | user | `{ termsVersion, birthYear?, birthMonth? }`: the age screen's answer (an account under `MIN_ACCOUNT_AGE_YEARS` is deleted, 403 `under_age`) and agreement to `TERMS_VERSION` (409 `update_required` for any other); stores only that the age check passed, never the birth date (R757000, R757001) |
| `GET` | `/api/account/activation` | user | `{ siteKey, paused }`: the Turnstile widget's public key (`null` while a key is missing) and whether the operator has paused new accounts (R10423001, R10423003) |
| `POST` | `/api/account/activate` | user | `{ turnstileToken }`: makes a pending account active, `{ status: "active" }`; an active one gets the same answer, and Cloudflare is not asked. In order: 403 `account_banned`, 403 `email_unverified`, 403 `consent_owed` (R757001), 503 `sign_ups_paused`, 403 `check_failed` or 503 `unavailable` (R10423001), 429 past `ACTIVATIONS_PER_ADDRESS_PER_HOUR` or `ACTIVATIONS_PER_ADDRESS_PER_DAY` from one address (R10423002). It grants the starter cards (R111) and pays the newest set's track its first level (R1310000), once |
| `GET` | `/api/device-accounts` | none | `{ open, siteKey }`: whether a visitor can get a device account and the Turnstile widget's public key (`null` while closed); 404 while `GUEST_PLAY` is off (R10417000) |
| `POST` | `/api/device-accounts` | none | `{ termsVersion, birthYear, birthMonth, turnstileToken }`: makes a device account, 201 `{ key, username }`, the key's only showing. 409 `update_required`, 403 `under_age`, 403 `check_failed` (the token is wrong, used or another site's), 429 past `DEVICE_ACCOUNTS_PER_ADDRESS_PER_HOUR`, 503 `unavailable` while closed or Cloudflare does not answer; 404 while `GUEST_PLAY` is off (R10417000 to R10417003) |
| `GET` | `/api/catalog` | none | `{ version, defs }`, the bytes the client ships (R163); `x-deployed-commit` |
| `GET` | `/api/catalog/:version` | none | the snapshot shipped patch `version` left, in `/api/catalog`'s shape; 404 for a version never shipped (SPEC §9.4, R388) |
| `GET` | `/api/arena/leaderboard` | none | `ArenaLeaderboard`: `{ entries }`, the best `ARENA_LEADERBOARD_SIZE` arena ratings of live bot tokens that have played, of accounts not banned, each only `{ botName, ownerUsername, rating }`; 404 while `BOT_API_LIVE` is off (R7861009) |
| `POST` | `/api/codes/redeem` | none | 409 `update_required` with "Reload the page" for whoever asks: a page left open from before #10423 prints it (R10423004) |
| `GET` | `/api/collection` | active | the cards owned (a card cleared to 0 is not sent); there is no write route but the dev tools' |
| `GET`, `POST` | `/api/packs`, `/api/packs/buy`, `/api/packs/open` | active | the caller's pity counters and their thresholds, one roll's odds of a slot, of the floored slot and of a duplicate's cosmetic, the fallback included (R1339000), and of a duplicate's global roll, `odds.globalCosmetic` (its `chance` and its `tiers` floored at Epic, R1661001), and `odds.levelSkip`, the chance a duplicate's out-of-order pull is taken where one is open (R3015003), and the unopened packs held; buy `{ pack, count? }` (a shipped set's name or `global`; `count` 1 to `PACKS_BUY_MAX`, 1 when left out, else 400) in one spend: one Jlore row debiting `count` × `PACK_PRICE_JLORE` and one inventory row per pack, 409 when the wallet cannot cover the whole spend, which then writes nothing (R5817000); open one, 409 when none of that kind is held: its slots (a duplicate's out-of-order pull with `below`, the levels it grants beneath it, R3015003), the pity counters after it, the packs left and `bars`, each token bar's points `before` and `after`, `size` and `pays` with the cosmetic cycle's steps it paid (`cosmeticPaid`, R1305000, R1305001), the size of each step the cosmetic bar crossed (`cosmeticSizes`, the cosmetic bar's `size` the step it rests on, R2728000) and the points each slot added to each bar (`slotPoints`, every slot's its rolled rarity's, R1953000, R1999000) (R1301001–R1301003, R1339000–R1339002, R1661001) |
| `POST` | `/api/packs/open-all` | active | Open all: `{ pack, count }`, `count` packs of one kind (1 to `PACKS_OPEN_ALL_BATCH`, else 400) in one spend, with an optional `Idempotency-Key` kept under its own route, in the account's turn: under the account's economy lock the records are read once and each pack rolls from a fresh server seed on what the one before it left, as that many opens would, then every grant is written in one statement per holding (inventory, collection quantities and rows, cosmetics, counters), each opening's own ledger rows with its log as `ref`; answers `{ openings }`, each what `POST /api/packs/open` answers, in order. Fewer held than asked is 409 `conflict` and writes nothing; so is any call while the economy is off (R3212000). The client sends one request per batch until every held pack of the kind is open (R7052000) |
| `GET` | `/api/tokens` | active | both token bars' points and sizes, the cosmetic bar's the size of the step it stands at, the cosmetic cycle's next step and the tokens held, a Legendary token among them (§14.5; R1305000, R1305001, R1305004, R2728000) |
| `POST` | `/api/tokens/redeem-card` | active | `{ cardId }`: a card token unlocks one chosen unowned card of a set that ships, 409 for a choice it cannot pay for, answering the tokens after it (R1305002) |
| `POST` | `/api/tokens/redeem-cosmetic` | active | `{ token, cosmeticId, cardId? }`: a Rare, Epic or Legendary token buys one cosmetic at its tier or below, a Legendary chase included and a Mythic never, and a variant's level only as its card's next, 400 `bad_request` for a retired cosmetic, one not offered on the card or a level past the next (R3015004), 409 for a choice it cannot pay for, answering the tokens after it (R1305003, R2728000) |
| `GET` | `/api/cosmetic-packs` | active | the Chase Shard bar's points and size, the cosmetic packs unopened, a pack's `price` and one roll's odds of a slot and of the floored slot, `odds.kinds` and `odds.flooredKinds`, each slot's chance of a hero, an emote, a picture and a frame for what the caller owns (R10042000), and `odds.levelSkip`, the chance an out-of-order pull is taken where one is open (§14.6; R1306002, R1339000, R3015003) |
| `POST` | `/api/cosmetic-packs/buy` | active | `{ count? }`: buy 1 to `PACKS_BUY_MAX` cosmetic packs, one when left out, for `COSMETIC_PACK_PRICE_JLORE` each, all or nothing: the balance and the packs unopened after it, 409 when the wallet cannot cover them all (R10042000) |
| `GET` | `/api/shop` | active | what the Shop sells by name (§14.6): the caller's balance, the featured cosmetics with their prices and owned marks, `endsInMs`, how long they still stand, the hero bundles as the caller stands, and the prices by rarity, `bundlePercent` and `periodDays` (R10042001, R10042002) |
| `POST` | `/api/shop/featured` | active | `{ cosmeticId }`: buy a cosmetic while it is featured: the balance after it and what it granted; 400 for one never sold, then 409 for one no longer featured, one already owned, or too little Jlore, writing nothing (R10042001) |
| `POST` | `/api/shop/bundle` | active | `{ bundleId }`: buy the pieces of a hero bundle the caller lacks, answering as `/api/shop/featured`; 400 for an unknown bundle, 409 for one owned in full or too little Jlore, writing nothing (R10042002) |
| `POST` | `/api/cosmetic-packs/open` | active | open one cosmetic pack, 409 when none is held: its slots, each an unowned cosmetic (and its card, when the account lacked it, and `below`, the levels an out-of-order pull grants beneath it, R3015003) or bar points, the Chase Shard bar's points before it (`shardBefore`) and the bar after it, the packs left and `bars`, as a card pack's opening answers them (R1306000, R1306001, R1306003) |
| `POST` | `/api/cosmetic-packs/chase` | active | `{ cosmeticId, cardId? }`: a full Chase Shard bar buys one unowned Legendary or Mythic cosmetic and empties, a variant's level only as its card's next, 400 `bad_request` for a retired cosmetic, one not offered on the card or a level past the next (R3015004), 409 for a choice it cannot pay for, answering the bar and packs after it (R1306002) |
| `GET` | `/api/wallet` | active | the caller's Jlore balance (§14.1); read-only, like the collection |
| `GET` | `/api/tracks` | active | the caller's set tracks in catalog order — level, XP, the XP the current level spans (`levelXp`) and the XP to the next level, the next rewards (all three `null` on the last level, R1302005) and how many levels have paid (§14.7), then `fleet`, the Fleet track (§14.15, R3335001): its level and XP, `levelXp` and `xpToNext` (both `null` on its last level), `xpToday`, the Fleet XP this UTC day's games paid, and `nextRewards`, the ids of the next `FLEET_TRACK_NEXT_REWARDS_SHOWN` levels' cosmetics; read-only, like the collection |
| `GET` | `/api/quests` | active | the caller's held quests, `{ quests: [{ questId, title, progress, target, jlore, xp, arrivedAt }], nextDueAt, replacesLeft }`, topped up first while the economy is live (R1304000); `nextDueAt` is `null` at `QUEST_MAX_HELD` and while the economy is off, when none arrives (R1304002); `replacesLeft` is the replaces the account may still spend this UTC day, `QUEST_REPLACES_PER_DAY` less its `removed` quest rows of the day, and 0 while the economy is off (R2210000) |
| `POST` | `/api/quests/:questId/replace` | active | replaces a held quest, a spend with an optional `Idempotency-Key` whose hash covers the quest, in the account's turn: in one transaction under the account's economy lock it writes the quest's `removed` row and the `arrived` row of one drawn as an arrival is (uniformly among the entries not held, the replaced one excluded, its seed in the `ref`), which takes its slot at once with 0 progress, the replaced quest's progress lost and the arrival rhythm unmoved; answers what `GET /api/quests` answers. 409 `conflict` while the economy is off, when today's `QUEST_REPLACES_PER_DAY` are spent and when no other quest is left to draw, 404 `not_found` for a quest not held; a refusal writes nothing (R2210000) |
| `GET` | `/api/news` | active | the news live now (R2875001), `{ news: [{ id, kind, version, title, summary, postedAt, reward: { kind, amount, pack?, tier? } | null, claimed }] }`, newest first, `claimed` the caller's own (R2875002); a dev's post from the dashboard standing now is an `alert` whose `reward` is null (R3074003) |
| `POST` | `/api/news/:newsId/claim` | active | claims the entry's reward, a spend with an optional `Idempotency-Key` whose hash covers the entry, in the account's turn: in one transaction under the account's economy lock it pays the reward as `news` ledger rows, `ref` the entry's id, and writes the account's `news_claims` row; answers what `GET /api/news` answers. 409 `conflict` while the economy is off, for an entry past its `NEWS_TTL_DAYS` and for one claimed already, 404 `not_found` for one not posted or unknown; a refusal pays nothing (R2875000, R2875001). A dev's post is claimed the same way, paying nothing, and one taken down is 404 (R3074003) |
| `POST` | `/api/news/claim-all` | active | Claim all: one spend, with an optional `Idempotency-Key` kept under its own route, in the account's turn: in one transaction under the account's economy lock it claims every entry live now and every dev post standing now that the caller has not claimed, the test one entry's claim puts, writing the claims in one statement and the rewards in one statement per ledger, each entry its own `news` ledger row, `ref` its id; answers what `GET /api/news` answers. Nothing left to claim writes nothing. 409 `conflict` while the economy is off, writing nothing (R3191000) |
| `POST` | `/api/dev/quests` | active | a dev tool: a quest at once, drawn as an arrival is and marked `dev`, `{ quest }`; 409 at `QUEST_MAX_HELD`. 403 `forbidden` to any account `DEV_PROFILE_IDS` does not list (R1300000) |
| `POST` | `/api/dev/quests/:questId/complete` | active | a dev tool: completes a held quest and pays it, every row marked `dev`, `{ completed, jlore, xp }`; 404 for a quest not held. 403 `forbidden` to any account `DEV_PROFILE_IDS` does not list (R1300000) |
| `POST` | `/api/practice/seeds` | active | `{ difficulty, humanSeat, deck, catalog }`: a practice game's seed, kept with that setup and the last board the server holds for the caller (R1303003), 201 `{ seed, lastBoard, expiresAt }`; 400 for a deck its claim's deal would refuse (`economy::practice::deal_refusal`, dealt off the runtime before a connection opens), checked before anything is written (R4317000); prunes the caller's seeds older than `PRACTICE_SEED_TTL_SECONDS` (R1303001); 409 while the economy is off, for a catalog it cannot fold, or while the caller holds `PRACTICE_SEEDS_OPEN_MAX` seeds unclaimed or claimed and not yet settled, which it counts under the account's economy lock and issues nothing for (R1483000, R3500001) |
| `DELETE` | `/api/practice/seeds/:seed` | active | the caller's unclaimed seed given back, deleted under the account's economy lock so its place among `PRACTICE_SEEDS_OPEN_MAX` is free at once and a later claim of it is `unknown_seed`; 200 `{ released: true }`; 404, changing nothing, for another account's seed, a claimed one or one never issued (R2379000) |
| `POST` | `/api/practice/claims` | active | `{ seed, result, log }`: a finished practice game, folded to its result, no AI move re-run (R2560000), at most `PRACTICE_VERIFY_CONCURRENCY` at once, the rest waiting; 200 `{ paid: true, jlore, xp, jloreCapped, tracks, quests }` (`jlore` what was paid, short of the game's rate when `jloreCapped` says the day's cap held some back, R1483000; `tracks` each set track the game moved, its level and XP `before` and `after` and every level it reached with its rewards, and `quests` each quest it completed, `economy::rewards::GameEconomy`), or `{ paid: false, reason }` for every refusal; the seed is burned first, so it pays once (R1303001); a pay the store fails is tried again, `PRACTICE_PAY_ATTEMPTS` tries in all, and one that never lands is a 500 that leaves the seed burned (R1688000); the claim is kept with its seed until it settles, paid or refused, once, and the retention loop pays one still unsettled `PRACTICE_SETTLE_GRACE_SECONDS` after it was made, with no board, and skips one this process is still settling (R2422000, R3500001). A claim sent again answers what its settle did, kept with the seed: waited for while this process settles it, settled at once when none does, and `already_claimed` only for a seed settled before migration 0135 (R9566000) |
| `GET` | `/api/cosmetics` | active | the cosmetics the caller owns, `{ cards: [{ cardId, cosmeticId }], account }`, never another's; the starter cosmetics have no row (R1313000) |
| `GET` | `/api/cosmetics/favorites` | active | the cosmetics the caller marked as favorites, `{ favorites: { portrait?, table?, field?, cardBack? } }`, each a list of ids (R10043000) |
| `PUT` | `/api/cosmetics/favorites` | active | `{ kind, ids }`: replaces the caller's favorites of one kind, `[]` clearing them: 200 `{ kind, ids }`; 400 for an unknown kind, an id of another kind, a repeated one or one the account does not own, nothing written (R10043000) |
| `GET`, `PUT`, `POST` | `/api/card-picks`, `/api/card-picks/upload` | active | the caller's own per-card picks (`card_cosmetic_picks`, R1834000): `{ cards }`, each `{ cardId, foil?, finish?, border?, fullArt? }` as written, `fullArt` the one level a card wears (R3015005): `false` (the normal face), `true` (Full art's first level on a full-art card, R2655000) or a level's `version-…` id, a pick written before #3015 kept as written (a retired full art's id, augments) and read as the level it drew (`cosmetics::level_of_pick`); a `PUT` of one card's, `{ cardId, foil?, finish?, border?, fullArt?, augments? }`, a key left out kept and `null` cleared, 400 `bad_request` for a card not in the catalog or a pick not of its kind, not owned or not offered on that card (R1834001, R2725001), a retired full art's id in `fullArt` or a non-empty `augments` (the augments are retired, R3015000; `null` or `[]` clears them), every write of `fullArt` clearing the augments held; the device's one-time upload, `{ cards }`, which never overwrites a card the account holds, keeps an id this build does not know, keeps a pick as the level it names or the highest below it the card is offered and owns, and keeps no augment. Each answers `{ cards }` |
| `GET`, `PUT` | `/api/proficiency`, `/api/proficiency/stamp` | active | the caller's own card proficiency (`card_proficiency`, §14.14): `{ cards }`, each `{ cardId, plays, level, stamp }` by card, `stamp` `null` for none, a card never played not listed (R3013000); a `PUT` of one card's stamp, `{ cardId, stamp }`, `stamp` 1 to `PROFICIENCY_LEVELS` or `null`, in the account's turn, 400 `bad_request` writing nothing for a stamp above the card's level, a card never played among them, a card not in the catalog, a token or a stamp out of range (R3013001). Each answers `{ cards }` |
| `POST` | `/api/dev/xp`, `/api/dev/jlore`, `/api/dev/fill`, `/api/dev/clear/:part` | active | a dev account's own tools (§14.10, R1300000): `{ setId, xp }` to a shipped set's track, its level stopping at `SET_TRACK_LEVELS`; `{ jlore }`; every collectable card and every cosmetic but the defaults, every level on each card it is offered (R3015000); a clear of `cards`, `cosmetics`, `jlore`, `counters`, `tracks` or `everything`; every row reason `dev`, marked `dev`. One request gives at most `DEV_XP_PER_REQUEST_MAX` XP or `DEV_JLORE_PER_REQUEST_MAX` Jlore, and every dev tool, the quest and bar tools too, writes an audit row (R3074000). 403 `forbidden` to any account `DEV_PROFILE_IDS` does not list |
| `POST` | `/api/dev/cosmetics` | active | a dev tool (R3156001): every cosmetic `/api/dev/fill` grants and nothing else, no card and no proficiency, `{ cosmetics }`, the rows written, marked `dev`; a second press writes nothing. Audited as every dev tool is (R3074000). 403 `forbidden` to any account `DEV_PROFILE_IDS` does not list |
| `GET` | `/api/admin/me` | active | the dev dashboard's entry (§14.10, R3074000): `{ profileId, username, strict, secondFactor }`. Every `/api/admin/*` route answers 403 `forbidden` to an account `DEV_PROFILE_IDS` does not list |
| `GET`, `PUT` | `/api/admin/rating` | active | the caller's own hidden rating on each ladder, `{ ladders: [{ ladder, rating, deviation, volatility, handSet, earned }] }`, Constructed first; `PUT { ladder, rating }` hand-sets one, `rating` from `DEV_RATING_MIN` to `DEV_RATING_MAX`, keeping the rating its games earned, a `rating_grants` row marked `dev` and an audit row (R3074001) |
| `POST` | `/api/admin/rating/reset` | active | `{ ladder }`: puts the earned rating back and ends the hand-set one, a ledger row and an audit row; 409 `conflict` for a ladder that is not hand-set (R3074001) |
| `GET` | `/api/admin/leaderboard` | active | `?ladder=`: every season row of the ladder, highest rating first, `{ season, ladder, rows: [{ profileId, username, kind: person \| bot, rating, games, wins, losses, draws, rank, handSet, you, bot: { strength, persona, retired } \| null }] }`: with `/api/admin/live` and the player lookups (R6080000), one of the reads that mark a bot (R3074002) |
| `GET`, `POST` | `/api/admin/news` | active | the newest `NEWS_POSTS_PAGE` posts, `{ posts: [{ id, title, summary, postedAt, postedBy, takenDownAt }] }`; `POST { title, summary }` posts one with no reward, checked as `news.json`'s entries are, 201 `{ post }`, 400 naming every problem (R3074003) |
| `DELETE` | `/api/admin/news/:postId` | active | takes a post down, `{ post }`; 404 for no such post, 409 for one down already (R3074003) |
| `GET` | `/api/admin/audit` | active | the newest `ADMIN_AUDIT_PAGE` audit rows matching `?before_id=<id>&profile_id=<id>&route=<METHOD path>` (all optional: `before_id` the cursor naming the shown page's last row, answered in the `(at, id)` sort key's order, the other two exact matches), `{ actions: [{ id, profileId, username, route, request, before, after, at }], nextBeforeId: <id> \| null }`, newest first; `nextBeforeId` is the last row's id when the page is full, else `null` (R3074000); a moderation lever's row (`CLI moderate …`, #4141) has `profileId` and `username` empty |
| `GET` | `/api/admin/live` | active | what is in play now, from memory and three small reads, holding no game state (R6023000): `{ matches: [{ matchId, mode: ranked \| casual \| botVsBot \| duos, seats: [{ name, kind: person \| bot \| ai }], turn, startedAt, sinceLastActionMs, watchers, finished }], sockets: { social, match, watch }, yourSockets, online, queues: [{ mode, depth, longestWaitMs }] }`. Every game the registries hold, oldest first, one finished inside its rematch window marked `finished`; `yourSockets` is the caller's share of `sockets`; `online` counts the profiles seen within `PRESENCE_TTL_MS`, the caller among them; `queues` lists `bo1`, `bo3` and `random`, `longestWaitMs` `null` when empty |
| `GET` | `/api/admin/moderation` | active | `{ accounts: [{ profileId, username, tokenId, tokenName, strikes, disabledAt, reasons }] }`: the accounts whose bot tokens were disabled for conduct, newest first, at most `ADMIN_MODERATION_PAGE`. One audit row naming the tokens answered (R7860018) |
| `GET` | `/api/admin/players` | active | `?name=`: the people whose username starts with the text, case ignored (R1434's key), first by name then by tag, at most `ADMIN_PLAYERS_PAGE`, or, for a whole `name#tag`, that account alone; `{ players: [{ profileId, username, createdAt, lastSeenAt, rating: { constructed, random }, banned }], more }`, never an email; ladder bots left out; 400 for a base under `ADMIN_PLAYERS_NAME_MIN_LENGTH` characters or a `#` without a tag. One audit row naming the text and the accounts answered (R6080000) |
| `GET` | `/api/admin/players/:profileId/matches` | active | `?before=`: the account's finished 1v1 matches, newest first, `ADMIN_PLAYER_MATCHES_PAGE` at a time over `GET /api/replays`'s keyset, those with a purged log too; `{ matches: [{ matchId, mode, opponent: { profileId, username, kind: person \| bot \| null }, result, endedAt, turns, logKept }], nextBefore }`; 404 for no such account. One audit row naming the account and the matches answered (R6080000) |
| `GET` | `/api/admin/matches/:matchId` | active | `?seat=p1\|p2` (the home seat, R677): a 1v1 match held in memory as a watcher of that seat sees it (R6024000): `{ matchId, seat, finished, behindMs, view }`, `view` the seat's newest `view_for` at least `SPECTATE_DELAY_MS` old (its hand, none of the other's), `behindMs` how long ago its state was reached, both `null` before one is that old. Adds no watcher. 400 for another `seat`, 404 for a match not held (a co-op one included), 403 to a dev seated in it. A 200 writes one audit row a dev, match, seat and `ADMIN_GAME_AUDIT_WINDOW_MS` |
| `GET` | `/api/admin/replays/:matchId` | active | `?seat=p1\|p2&from=&count=`: the `ReplaySteps` page a seat holder of the finished 1v1 match reads from its own seat (`GET /api/replays/:matchId`), for any match whose log is kept (R6024000), under the same limit and fold pool. 404 unknown, 404 naming the 1v1-only scope for a co-op id, 409 live, 410 `expired`, `replay_unavailable`, 403 to a dev seated in it; the audit row as above |
| `GET` | `/api/admin/duos/matches/:matchId` | active | `?seat=a1\|a2\|b1\|b2` (the person's seat): a co-op game held in memory as a watcher of that seat sees it (R7676000): `{ matchId, seat, finished, behindMs, view }`, `view` the seat's newest recorded view at least `SPECTATE_DELAY_MS` old (its duel and its teammate's in full), `behindMs` how long ago its state was reached, both `null` before one is that old. Adds no watcher. 400 for another `seat`, 404 for a match not held and for an AI-team seat, 403 to a dev seated in it; the audit row as above |
| `GET` | `/api/admin/duos/replays/:matchId` | active | `?seat=a1\|a2\|b1\|b2&from=&count=`: the page of the finished co-op match's replay from the person's seat, folded as the players read it (`GET /api/duos/matches/:matchId/replay`), `{ matchId, seat, seats, from, steps, total }`, `seats` the seats people held (R7676001), under the same limit and fold pool. 404 unknown, 409 live, 410 `expired`, `replay_unavailable`, 403 to a dev seated in it; the audit row as above |
| `GET` | `/api/admin/stats/daily` | active | `?days=` (1 to `ADMIN_DAILY_DAYS_MAX`, the default; else 400): the stored figures of the last `days` UTC days, today included, `{ rows: [{ day, figures, builtAt, final }] }`, oldest first, no row for a day never built; `final` once the day is older than every day a build names (R6026000, [The dashboard's figures by day](#the-dashboards-figures-by-day-r6026000)) |
| `POST` | `/api/admin/stats/daily/rebuild` | active | `{ day }` (`YYYY-MM-DD`, today back `ADMIN_DAILY_DAYS_MAX - 1` days; else 400): builds the day's figures again, a final day's too, `{ row }`, and an audit row with the figures before (`null` for a day never built) and after (R6026000) |
| `POST` | `/api/dev/bar/:bar` | active | a dev tool: fills the caller's `card` or `cosmetic` token bar so it pays at once, a card token or the cosmetic token cycle's next step, the cosmetic bar to its current step's size (R1305000, R1305001, R2728000), every row reason `dev`, marked `dev`; 404 `no such bar` for any other `:bar`. 403 `forbidden` to any account that is not a dev account (R1310003) |
| `POST` | `/api/dev/stats-refresh` | active | `/stats`' Fetch live, a dev tool (R5274000): the server lets go of the card statistics it keeps, `CARD_STATS_CACHE_TTL_SECONDS` (six hours) at a time, and the snapshot with them unless its load is under way, so the next reads wait for figures loaded now, and drops the answers kept in `stats_answers` first, so no server answers them again (R5364000); answers `GET /api/stats/loading`'s body; anyone else 403 `forbidden` |
| `POST` | `/api/dev/synthetic` | active | a dev tool (R9898000): `{ username, synthetic }` sets or clears the staff's hidden mark on that account, one made for testing, and answers the same; 404 for a name nobody holds. No route a player calls answers the mark. Audited as every dev tool is (R3074000). 403 `forbidden` to any account `DEV_PROFILE_IDS` does not list |
| `GET`, `PUT`, `DELETE` | `/api/decks`, `/api/decks/:id` | active | saved decks as drafts, by client-minted id (R250, R256); a deck also carries its portrait (R641), a portrait the account owns (R1827000), and its `tableCosmetic`, `fieldCosmetic` and `cardBackCosmetic` picks, each an id of its kind in `cosmetics.json` or absent (R1297000), and a playmat, backdrop and card back the account owns (R1833000, R1834001) |
| `POST` | `/api/decks/sync` | active | the deck workshop's autosave pass in one request (R3212001): `{ decks, trios, deletedTrios, deletedDecks }`, each deck and trio its `PUT` body with its `id`, each deletion an id, at most `DECK_SYNC_ITEMS_MAX` items in all (else 400, running none); run in that order, each as its own `PUT` or `DELETE` in its own transaction; answers the four lists index-aligned, each item `{ id, deck }`, `{ id, trio }`, `{ id, deleted }` or, refused, `{ id, status, error }` as its route would answer; a refused item refuses alone, and a server fault fails the request. No spend: no turn, no key |
| `GET`, `POST` | `/api/decks/:id/versions`, `/api/decks/:id/versions/:versionId/restore` | active | the caller's deck's earlier versions, newest first, `{ versions }`, each `{ id, name, cards, savedAt }`, which every save keeps (R2100000); a restore, `{ catalogVersion }`, saves one's name and cards as the deck's, checked as a `PUT` is, and as a new version, answering `{ deck, versions }`; another account's deck is 404 `not_found`, as a missing one |
| `PUT`, `DELETE` | `/api/trios/:id` | active | trios (R252) |
| `POST` | `/api/trios/import` | active | a trio code's decks and trio in one transaction (R340, R341) |
| `POST`, `DELETE` | `/api/queue` | active | (a visitor passes too, for Casual, while `GUEST_PLAY` is on, R10418000) enqueue (with `ranked: false`, Casual, while `BOT_API_LIVE` or `GUEST_PLAY` is on, else 503 `unavailable`, R7862003, R10418000; Casual's `{ mode: "bo1", readyDeck }` names one of `READY_DECKS`, and a visitor brings that, `random` or `jlards`, R10637000) `{ mode: "bo1", deckId }`, `{ mode: "bo3", trioId }` or `{ mode: "random", leanSet?, format? }` (R257, R253; `format` `"all"`, `"random"` or a format's id, pairing only with a pick `formats_pair` admits, R6370000), or leave, answering `{ cancelled: true, ticketId }`, or `{ cancelled: false }` when nothing was canceled: no open ticket, or one a pairing claimed first, which keeps its holds and presence (R167, R9565000); a ticket unheard from for `QUEUE_TICKET_STALE_MS` is canceled before it can pair (R897000), a request still being answered counting as heard (R9574000), a token's ticket heard only through its token (R9028000); a ticket stamped with an earlier catalog version, one that waited through a card patch, is canceled at the next sweep, fenced by the seat epoch (R5159000); 409 `already_in_match` in a live match, a series or a co-op match (R264, R1065000); 409 `already_queued` for a caller already queued, its open ticket's id as `details.ticketId`; a pair's start fails, through its failed-start cleanup, for a seat the ledger finds taken, and a sweep on an older epoch claims no pair, leaving both tickets open (R1523000); the pairing sweep an enqueue runs is on its own task, so a cut-off request still ends with each claimed pair started or undone (R5418000); joins share one sweep at a time (`queue::shared_sweep`), and one still waiting after `QUEUE_JOIN_WAIT_MS` is answered `open` with no match while the sweep goes on (R9573000) |
| `GET` | `/api/queue/population` | user | the queue readout: each mode's expected wait and the last hour's games (R640002), counted at most once per `QUEUE_READOUT_CACHE_TTL_SECONDS` and kept for every caller (R1996000) |
| `GET`, `POST`, `DELETE` | `/api/rooms`, `/api/rooms/:code`, `/api/rooms/:code/join` | active | a room code in a mode, and its atomic claim (R264); 409 `already_in_match` for a caller in a match, a series or a co-op match, `conflict` for a host in one (R264, R1065000), the ledger's answer to a join racing another door (R1523000); 503 `unavailable` while a newer server holds the seats (R1523000); the caller's open rooms, newest first, never a challenge's; the host's cancel of a room nobody has joined, `200 {cancelled}`, idempotent, 404 for another's room and 409 for a challenge's (R1075000); a code past R4008000's allowance is 429 `rate_limited`; a join runs on its own task from its claim on, so a cut-off request still ends with the game started or the join undone (R5352000) |
| `GET`, `POST` | `/api/series/:id`, `/pick`, `/forfeit` | active | a Conquest series as its player may see it, a sealed pick, a forfeit (R330–R336); the game's id is named only once the caller's in-match flag names it, and the game's start outlives the pick's request (R5417000) |
| `GET` | `/api/matches/:matchId/series`, `/ranks` | active | a match's series; both seats' ranks, each with its `profileId`, `username` and win `streak` (R604, R612, R1436, R2101000), and once a ranked match's rated record is written its `rankBefore` and `rankAfter` off it, a ranked series' on its last game (R2388000); a seat a bot token drives carries the token's rank, streak and move (R8983000) |
| `GET`, `POST` | `/api/matches/:matchId/rematch` | active | (a visitor passes too while `GUEST_PLAY` is on, R10419001) rematch offers (R672), which swap the finished match's seats: its P2 takes P1 (R1989000); 409 `automated_seat`, on both methods and before any other reason, for a match a bot token drove a seat of (R8804000); 409 `update_required` for a match played on another catalog version (R1638000); an offer past `REMATCH_OFFER_TTL_MS` of the match's end lapses silently, recording nothing (R2685000); the made game's id is answered only once both seats are flagged in it, and the create outlives its request (R5296000) |
| `GET` | `/api/ranked`, `/api/leaderboard` | active | the caller's season and rank; the ladder; every player shown with their `profileId` and `username` (R608, R612, R1436). R2778000: each on `?ladder=` (`constructed`, the default, `random`, or `jlards` while Jlore Jlards is open, R10375003), named in the body's `ladder`. R9581000: the leaderboard answers each ladder from one read for `LEADERBOARD_CACHE_TTL_SECONDS` (15), the caller's marks and rank added per request |
| `GET`, `PUT` | `/api/tutorial`, `/api/settings` | active | the account's tutorial progress (R320) and settings (R633, R634), merged; friends may always watch, so the settings carry no watching switch (R2615000); a `cosmetics` group's six picks must each be of its kind, or the write is 400 `bad_request` (R1834001); a pick the account does not own is left out of the write, keeping the stored one (R4403000); the group's `portrait`, the account's favorite hero, is one more such pick and may be absent (R10040000); an `emotes` group is the picked hand of emotes, whole: 400 when it is not a hand, and left out for the stored one when it holds an emote the account does not own (R10041001) |
| `POST` | `/api/runs/finished` | active | R6027000: a finished Dungeon run or Infinite Assault attempt, `{ mode, floor, won, catalog }` (`mode` is `dungeon` or `assault`; `floor` 0 to `RUN_MAP_ROWS` for a Dungeon run, 1 to `ASSAULT_LEVELS` for an attempt); 204 once the day's `run_daily` row holds one more. No account, deck, seed or time is kept. A floor out of range or a malformed body is 400, a catalog version not the server's is 409 `update_required`. Past `RUN_FINISHES_PER_HOUR` an hour per account (R6910000), counted on every attempt after sign-in and before the body is read, in memory only so a restart resets it, the next is 429 `rate_limited` with `retryAfterMs` and adds nothing. The client sends it only while its social socket is live, so the counts are a floor |
| `GET` | `/api/jlards/constants` | none | R10375003: `{ "open": true }` while Jlore Jlards is open, 404 while it is closed; a signed-in page reads `jlardsOpen` from `/api/auth/me` |
| `GET` | `/api/battlegrounds/constants` | none | R9249050, R9249051: `{ "open": true }` while Battlegrounds is open, 404 while it is closed, so a signed-out page can ask too; a signed-in one reads `battlegroundsOpen` from `/api/auth/me` |
| `POST` | `/api/battlegrounds/dev/games` | active | a game of the caller and seven bots, `201 { gameId }`, for an account in `DEV_PROFILE_IDS` or in end-to-end mode (403 `forbidden` for others); 409 `already_in_match` for a caller in any game, `conflict` with `details.reason` `server_full` past `BG_LIVE_GAMES_MAX` (R9258005); 404 while closed |
| `POST`, `GET` | `/api/battlegrounds/lobbies`, `/api/battlegrounds/lobbies/:code`, `/api/battlegrounds/lobbies/:code/{join,leave,remove,move,settings,bot,ready,invite,start}` | active | a custom lobby (`battlegrounds/lobby.rs`, R9258000 to R9258005), 404 while closed. `{seats?, pace?}` makes one, `201 {code, link}`; `GET` of the first is `{lobby}`, the code of the caller's own or null (dropping a block-separated caller first, as opening it does, R9258000), and of `:code` a `BgLobbyView`, to anyone holding the code, its `gameId` to its people alone. `join` takes the first empty seat (`200 {code}`); `leave` frees the caller's, the last person's closing it; `ready {ready}`; `invite {profileId}` a friend no member is blocked from, a `battlegroundsInvite` frame counted against `CHALLENGES_PER_HOUR`, a friend in a game refused `busy` and one not online `offline` (R10542000). The host's: `remove {profileId}`, `move {profileId, seat}` (swapping), `settings {seats?, pace?}` and `bot {seat, strength}` (`null` for none), these two taking every Ready off, and `start`, `200 {gameId}`. The rest answer 204. A refusal is `409 conflict` with `details.reason`: `full`, `started`, `in_lobby`, `not_host`, `too_few_seats`, `taken`, `already_in`, `not_ready`, `busy`, `offline`, `changed`, `server_full`, `guest_play_off`. A visitor reaches all but `invite` while `GUEST_PLAY` is on (R10421003). An unknown, expired or blocked code is one 404. Every change is a `battlegroundsLobby` frame to its people; a code past R4008000's allowance is 429 `rate_limited` |
| `POST`, `DELETE` | `/api/battlegrounds/queue` | active | R9257000, R10421000: join the ranked queue, or with `{"ranked": false}` the unranked one, a visitor's too and 503 `unavailable` while `GUEST_PLAY` is off, `200 { matched, gameId }` (`gameId` null until a lobby starts, and for a join still waiting for its sweep after `QUEUE_JOIN_WAIT_MS`, R9573000; `/api/auth/me` says `battlegroundsQueued` and keeps the ticket), 409 `already_queued` with `details.ticketId` for a ticket in any queue, 409 `already_in_match` for a caller in any game; leave it, `200 { cancelled }`. 404 while closed |
| `GET` | `/api/battlegrounds/leaderboard?after=…` | active | R9257003: `{ rows, nextAfter, you }`, `BG_BOARD_PAGE` rows a page, each `{ rank, profileId, username, rating, games, top4Rate, you }`; `you` is the caller's own row wherever the page is, its `rank` null and `needed` the games left until they are listed; `after` is a page's `nextAfter`, and any other text is 400. No row says it is a bot's. R10801000: the whole board is one store statement, its answer kept for `LEADERBOARD_CACHE_TTL_SECONDS` (15) or until a ranked game ends on the server, and a request cuts its page, ranks and `you` from that read. 404 while closed |
| `GET` | `/api/battlegrounds/stats?patch=…` | none | R9259003: a `BgStatsView`, people's seats in ranked games on one patch, `{ patch, patches, minGames, rows }`. `patches` are the names a reader may ask for, newest first, any other a 400; with no `patch` it is the newest that shows anything. The rows are the patch's published copy: written again every `BG_STATS_PUBLISH_GAMES` ranked games, a row in it with every `BG_STATS_PUBLISH_SEATS` seats more, so no answer says how many games there were or what one added. A row is `{ kind, id, games, averagePlace, top4Rate, firstRate, offers, picks, pickRate }`, by kind (`hero`, `unit`, `backrow`, `spell`, `augment`, `tribe`) then id, a tribe's id its name in the catalog; what too few games have counted has no row. Rates are 0 to 1, the three of places null under `minGames` games and `pickRate` null under `minGames` offers, which a tribe never has. Names, tiers and tribes are in the client's catalog. `Cache-Control: public` as the card statistics, kept `CARD_STATS_CACHE_TTL_SECONDS` in memory. It names nobody and no bot. 404 while closed |
| `GET` | `/api/battlegrounds/me/stats?after=…` | active | R9259004: a `BgMyStatsView`, the caller's own ranked games, `{ total, heroes, history, nextAfter }`. `total` is `{ games, averagePlace, top4Rate, firstRate }` of all of them, its rates null with none; `heroes` the same with a `hero`, best first; `history` a page of `BG_HISTORY_PAGE`, newest first, each `{ gameId, endedAt, patch, place, hero, finish, ratingBefore, ratingAfter }`: `finish` is the view's `BgFinish` (the last warband and the augments), `hero` null for who left before one was dealt, the ratings whole and null for a game that rated nobody. `after` is a page's `nextAfter`, and any other text is 400. Nothing in it is of another seat, or says a bot had one. 404 while closed |
| `GET` | `/api/battlegrounds/games/:id` | active | R9262001: what a game did for the caller, live or over: `{ ranked, over, place, seats, rating }`, `seats` a count, `place` null while they play on, `rating` `{ before, after }` as whole numbers once a ranked game's end has rated them, else null. Nothing of another seat. 404 for a game the caller has no seat in, and while closed |
| `GET` | `/api/battlegrounds/puzzles/next?tier=…` | active or guest | R9973000: a Battlegrounds puzzle of `tier` the caller has not attempted, `{ puzzle: { id, tier, rating, puzzle }, rating }`, the inner `puzzle` a `BgPuzzle`, `rating` the caller's at these puzzles, null for a guest. 503 `unavailable` with none ready; 429 past a guest's `PUZZLE_GUEST_PER_HOUR`. This route and the seven below are 404 while the puzzles or Battlegrounds are closed (R9973003) |
| `GET` | `/api/battlegrounds/puzzles/daily?day=…` | active or guest | R9973000: `/api/puzzles/daily` of these puzzles |
| `POST` | `/api/battlegrounds/puzzles/attempts` | active or guest | R9973002: `{ puzzleId, version, log, clientMs }`, `version` the shown puzzle's: `{ verdict, rated, counted, tooFast, rating, puzzleRating, solved }`, `verdict` a `BgPuzzleVerdict`. 400 for a log the rules refuse, 409 for a retired puzzle or another version (R9973001), neither stored. An account may send an `Idempotency-Key` |
| `GET` | `/api/battlegrounds/puzzles/me` | active | R9973002: `{ rating, rated, solved, dailies, streak, hallSolved }`, of these puzzles alone, `hallSolved` the solves of their Hall of Fame (R9975001) |
| `GET` | `/api/battlegrounds/puzzles/:id/solution` | active | R9973002: `{ puzzleId, log, told, why }`, `told` the log in words, once the caller has attempted the puzzle (404 before); no later solve of theirs counts |
| `GET` | `/api/battlegrounds/puzzles/hall` | active or guest | R9975001: Battlegrounds' Hall of Fame in order, `{ puzzles: [{ title, hint, solved, puzzle: { id, tier, rating, puzzle } }], solved }`, never an answer or an idea. A guest's are all unsolved, and the read spends one of `PUZZLE_GUEST_PER_HOUR` |
| `POST` | `/api/battlegrounds/puzzles/hall/attempts` | active or guest | R9975001: a try at one of them, `/attempts`' body and answer, `rated` and `tooFast` always false. An account's first solve is kept (`counted`), and nothing else is. 404 for an unknown puzzle, 409 for another version |
| `GET` | `/api/battlegrounds/puzzles/hall/:id/solution` | active | R9975001: `{ puzzleId, log, told, why }` once the caller has solved it, 409 before |
| `GET` | `/api/puzzles/me` | active | R8360000: the caller's own puzzle numbers, `{ rating, rated, battleRating, battleGames, solved, dailies, rushBest, streak, hallSolved }`: ratings whole, `rated` and `battleGames` the games that moved them, `solved` and `dailies` by tier, `rushBest` by Rush tier, `streak` 0 once its last day is before yesterday (UTC). Stores nothing: the starting numbers for an account with no profile. 404 while closed |
| `GET` | `/api/puzzles/next?tier=…` | active or guest | R8356000: a puzzle of `tier` (`easy`, `medium` or `hard`) the caller has not attempted, `{ puzzle, rating }`: the unretired generated puzzle rated nearest the caller's puzzle rating clamped into the tier's band and inside the band, however far off (R8367001), ties by id, so asking again serves the same one; a guest's is a random one within ± `PUZZLE_PICK_SPREAD` of `PUZZLE_PLAYER_START_RATING`, or of the whole band when none is that near, `PUZZLE_GUEST_PER_HOUR` an hour per address hash, and nothing of theirs is stored. Each pick passes §17.6's serve check first, run once a process for a given puzzle (R9315000): a retired puzzle is marked and the next tried, up to `PUZZLE_SERVE_TRIES`, a changed hash stored. Never the solution or its hash; `rating` whole, none for a guest. 503 `unavailable` with no puzzle left in the band, 400 for another tier. An account's pick with fewer than `PUZZLE_POOL_ACCOUNT_LOW_WATER` left, or none, marks the tier, and the pool's next pass makes more of it (R9411000). 404 while `PUZZLES_OPEN` is off outside e2e (R8356004) |
| `GET` | `/api/puzzles/next?rush=…&dealt=…` | guest | R10637004: while `GUEST_PLAY` is on, the next puzzle of a Rush (`easy`, `medium`, `hard` or `mixed`) the page keeps, `{ puzzle, rating: null }`, `dealt` the ids it was dealt so far, comma-separated, whose count is the puzzle's number and so its aim (R8358000). Nothing is stored. 400 past `RUSH_BATTLE_PUZZLES` ids or for another rush, 503 `unavailable` with no puzzle to serve, 429 past `RUSH_SUBMITS_PER_HOUR` an hour per address hash. With the switch off, or a credential, `rush` is not read and the row above answers |
| `GET` | `/api/puzzles/daily?day=…` | active or guest | R8357000, R8357002, R9092000: the Daily puzzle of `day` (today in UTC by default), `{ day, puzzles: [{ tier, puzzle, state }] }` for `easy`, `medium` and `hard`, `state` `unattempted`, `failed` or `solved` (a guest's always `unattempted`), never a solution or its hash. The pool loop makes today's before anyone asks; a request that finds a tier of today missing starts it, waits `PUZZLE_DAILY_WAIT_MS`, and answers `puzzle: null` for one not stored yet. Each read puts its puzzles through the serve check, run once a process for a given puzzle (R9315000), a retired puzzle replaced. A guest spends one of `PUZZLE_GUEST_PER_HOUR`. 400 for a day to come or no day, 404 for a past day that never got a puzzle. 404 while closed |
| `GET` | `/api/puzzles/leaderboards?board=…&tab=…&after=…` | active or guest | R8362000: `{ board, tab, rows: [{ profileId, username, rank, value, you }], nextAfter, you }`, best first, ties sharing a place. `board` is `daily`, `rush`, `solved` (each with `tab` `all`, the default, `easy`, `medium` or `hard`; Rush's `all` is Mixed), `rating` or `battle` (`all` alone), those two from `PUZZLE_BOARD_MIN_RATED` and `RUSH_BOARD_MIN_BATTLES` rated games. Never a dev or banned account. `you` is the caller's own `{ username, rank, value, needed }`, `rank` null while unlisted, null for a guest. A page of `PUZZLE_BOARD_PAGE` answers `nextAfter` for `after` (R8362001) and is kept `PUZZLE_BOARD_CACHE_TTL_SECONDS` (R8362002). 400 for another board, tab or cursor. 404 while closed |
| `GET` | `/api/puzzles/hall` | active or guest | R8366000: the Puzzle Hall of Fame in order, `{ puzzles: [{ title, puzzle, solved }], solved, rewards: [{ cosmeticId, at }], granted }`, never a solution or its hash. `solved` marks the caller's counted solves (none for a guest, who spends one of `PUZZLE_GUEST_PER_HOUR`), `rewards` the card backs and the solves that earn each, `granted` those this read granted, earned before it (R8366003). 404 while closed |
| `POST` | `/api/puzzles/attempts` | active or guest | R8356001: `{ puzzleId, mode, log, clientMs }`, judged off the runtime under the puzzle's catalog behind `PUZZLE_VERIFY_CONCURRENCY` permits: `{ verdict, rated, counted, tooFast, rating, puzzleRating, solved, granted }`. An account's first attempt on a puzzle in `infinite` or `daily` is one Glicko-2 game against the puzzle, both ratings moving (`rating` and `puzzleRating` are `{ before, after }`, whole); a solve counts in `solved` once per puzzle, never after the solution was seen, a `hall` one also toward `hallSolved`, `granted` the card backs it earned (R8366001, R8366003); an attempt faster than `PUZZLE_MIN_MS_PER_ACTION` an action (the least of `clientMs` and the server's own time since it served it) is judged, neither counted nor rated. A guest's is judged and stored nowhere (`PUZZLE_GUEST_PER_HOUR` an hour per address hash); an account's limit is `PUZZLE_ATTEMPTS_PER_HOUR`. An account may send an `Idempotency-Key`: the try sent again with it answers as it did and stores nothing, though the puzzle was retired since, and of two sends at once one is stored (R9529000); with another body it is 422. 400 for a malformed body, a log over `PUZZLE_LOG_MAX_ACTIONS` actions or `PUZZLE_LOG_MAX_BYTES` (neither judged nor stored), `rush` (its answers go to its run), or a mode not of the puzzle's kind; 404 for an unknown puzzle; 409 for a retired one. 404 while closed |
| `GET` | `/api/puzzles/:id/solution` | active | R8356001: `{ puzzleId, log, finalHash }`, the stored line, once the caller has attempted the puzzle (404 before); marks the caller's attempts on it as having seen it, so no later solve of it counts. 409 for a Hall of Fame puzzle the caller has not solved (R8366002), while the caller's open Puzzle Rush waits on that puzzle (R8358001), and for every puzzle while the caller plays a Rush battle (R8359001). 404 while closed |
| `POST` | `/api/puzzles/rush` | active | R8358000, R8358001: `{ rush }` (`easy`, `medium`, `hard` or `mixed`) starts a Puzzle Rush of `RUSH_DURATION_MS`, ending the caller's open one: `{ id, rush, k, score, strikes, now, startedAt, deadline, finishedAt, puzzle }`, the times on the server's clock `now` (R8361000), `puzzle` the one numbered `k` (from 0), never with its solution. 503 `unavailable` with no puzzle to serve, 429 past `RUSH_STARTS_PER_HOUR`. 404 while closed |
| `GET` | `/api/puzzles/rush/:id` | active | R8358001: the caller's run as it stands, in the same shape; `puzzle` null once it is over, past the deadline, or while none can be dealt. Settles a run past its deadline and grace. 404 for another's run. 404 while closed |
| `POST` | `/api/puzzles/rush/:id/submit` | active | R8358001, R8358002: `{ k, log }` answers puzzle `k`, judged as an attempt is: the run in the same shape, moved on, with `verdict` and `tooFast`. A solve scores 1, anything else (a too-fast solve among them) is a strike, `RUSH_STRIKES` ending the run; unrated. 409 for a `k` not waiting, a run that is over, an answer past the deadline and `RUSH_GRACE_MS` (which settles the run), or a puzzle retired meanwhile (read the run again); 429 past `RUSH_SUBMITS_PER_HOUR`; 400 for a malformed body or a log too long. 404 while closed |
| `POST` | `/api/puzzles/battles/challenges` | active | R8359002: `{ friendId }` challenges a friend to an unrated Rush battle: 201 `{ challengeId, expiresAt }`. The live challenge's checks: 404 for no friend, 409 `busy`, `offline` or `already_challenged`, 429 past `CHALLENGES_PER_HOUR`, counted together. Pushed to both over `/ws/social`. 404 while closed |
| `POST` | `/api/puzzles/battles/challenges/:id/accept` | active | R8359002: by the friend challenged: `{ battleId }`, the battle starting `RUSH_BATTLE_COUNTDOWN_MS` later. 404 for a challenge gone or another's, 409 `busy` or `offline`, 503 `unavailable` with no puzzle to deal. 404 while closed |
| `POST` | `/api/puzzles/battles/challenges/:id/decline` | active | R8359002: by the friend challenged: 204. 404 for a challenge gone or another's. 404 while closed |
| `DELETE` | `/api/puzzles/battles/challenges/:id` | active | R8359002: by the challenger: 204. 404 for a challenge gone or another's. 404 while closed |
| `POST` | `/api/puzzles/battles/queue` | active | R8359003: enters the rated queue, or keeps the caller in it: `{ state, battleId }`, `state` `waiting` or `matched`; asked again every `RUSH_BATTLE_POLL_MS`. 429 past `RUSH_STARTS_PER_HOUR` when it enters, 503 `unavailable` with no puzzle to deal, the caller still waiting. 404 while closed |
| `DELETE` | `/api/puzzles/battles/queue` | active | R8359003: leaves the queue: 204, waiting or not; 409 while the caller's battle is being made or is on (R9487000). 404 while closed |
| `GET` | `/api/puzzles/battles/:id` | active | R8359001, R8359003: for a player in it, `{ id, kind, state, now, startsAt, deadline, you, opponent, friendId, result, rating }`: each side `{ name, score, strikes, finished }`, `you` with the `runId` the caller answers through `/api/puzzles/rush/:id/submit`; `friendId` a friend battle's other player, null in a rated one (R8361001); `result` (`win`, `loss`, `draw`) and a rated battle's `rating` (`{ before, after }`) once settled. Settles a battle that is over. Never marks a simulated opponent. 404 for another's battle. 404 while closed |
| `GET` | `/api/stats/cards`, `/api/stats/cards/:id`, `/api/stats/players` | none | public card and player statistics, a player's with their `profileId` and `username` (R654, R1436); each card over its own window, through the engine's `windowed_card_stats` (R1367000); the build's windows are cut from one snapshot, every patch's records and each card's totals folded into its window at the build and each before it that it can show (R7748000, R9292000), kept `CARD_STATS_CACHE_TTL_SECONDS` (six hours, R5274000) and loaded once, while a browser may reuse an answer `CARD_STATS_MAX_AGE_SECONDS` (five minutes); any other shipped patch loads its own windows, folded the same way and kept per key, and the drill-down's history reads each listed patch alone, one such load at a time (`CARD_STATS_LOADS_AT_ONCE`, R7748000), and a patch the server does not ship reads only its own totals and is never kept (R3067000); the snapshot is kept from when its load finished, and once figures are held a read past their time answers with them while one refresh runs beside it (R5245000); anyone's `?mode=all` read of the cards, while the server holds none of its figures (after a boot), answers the answer the last load kept in `stats_answers` under this catalog version at once, and starts one refresh beside it when the totals' generation moved or the build changed since (R5364000); anyone but a dev account reads the newest patches alone, a patch past them 403 `patch_dev_only` and the patch list and the drill-down's history cut to them, and a dev account's answer, told by its token, is `private, no-store` (R4677000); `/api/stats/cards`'s `cost=x` lists the X-cost cards, which no number lists (R5694000), and each card and Created row carries `traits`, its text's (`card_traits`) and the Extended statistics sections the drill-down would show it on that face and patch, Choices, Outputs with a relevant row and Outcomes with one or `rollsOutcomes` (R5694001, R8850003); both card routes take `face=all\|normal\|radiant`, All when missing, reading one face against its own field and band, and the drill-down answers the card's Normal and Radiant figures and their gap at its `patch=`, past the caller's patches 403 `patch_dev_only` (R4673000, R4673001); the drill-down answers `variants`, the card's choices by kind (`mode`, `x`, `embiggen`), each row's share, adjusted rate, range and tier read against the card's other choices of its kind, in a field of every card's choices on that face and patch (R4676000, R5695000); and `outputs`, each card it made or offered, read against its other outputs, with `offered` and `pickRate` for a pick (R4679000) and `relevant`, whether Relevant only shows it (R5697000); and `rolled`, each outcome its plays rolled by kind (`effect`, `coin`, `die`, `crit`, R8850000), its `expected` share beside its `share`, read against its other outcomes (R4707001), with `relevant` (the card's own, not an edition its Recursion cast) and a Call to Chaos entry's `group` and `unique` number (R5698000), and `rollsOutcomes`, whether its definition rolls any (R8850003); `/api/stats/players` pages by `?page=` or by `?before=`, the `nextBefore` a full page answers (`<games>_<updatedAt>_<profileId>`, the last shown row's sort key; a `before` wins over `page`, a malformed one is 400, a short page answers null; without a `before`, a present `page` that is not a whole number from 1 to `PLAYER_STATS_PAGE_BOUND` is 400 (R7617000), and one past the bound is 400 naming the bound and the `before` cursor that walks further (R8067000)), so a stats write between reads skips or repeats no row (R6388000) |
| `GET` | `/api/stats/loading` | none | what the card statistics' kept snapshot's load is doing, for `/stats`' progress bar: `loading`, its `step` of `steps`, `elapsedMs`, and `expectedMs`, how long the last load took (null before one has finished since the server started), and `loadedAgoMs`, how long ago the kept snapshot finished loading (null before the first load since the server started; R5481000); it never waits on a load, the load runs on a task of its own so a read that gives up leaves it to finish, and no cache keeps it (`Cache-Control: no-store`, R5186000) |
| `GET` | `/api/stats/play-rates` | none | each card's play rate, the share of the human seats of every live game that played it, for cards `PLAY_RATES_MIN_GAMES` seats held; kept `PLAY_RATES_REFRESH_SECONDS` (R1583000); each load keeps its answer in `stats_answers`, which a server holding no play rates answers at once, refreshing beside it when the totals moved (R5364000) |
| `GET` | `/api/stats/games` | none | the patch's game figures (the first seat's wins with their interval, the endings, the turns, R1256000's counts) over the window every card shares, under R654's gate, split by both seats' pilots, through the engine's `windowed_game_figures`; kept and cached as the cards', and a patch past the caller's 403 `patch_dev_only` as there (R1994000, R4677000); anyone's `?mode=all` read is kept in `stats_answers` and answered from it as the cards' is (R5364000) |
| `GET` | `/api/stats/versions` | none | every deck card's play versions (R4675000), in catalog order, each with its figures summed over the versions it spans and read against a field of every play version's, figures only and no source (`?pilot=`, `?mode=`, `?scope=`); through the engine's `play_version_figures`, one table per pilot and mode cut from the cards' snapshot and cached as theirs (R4675001); each row also counts `patches`, the windows every card shares that its versions reach, which `/stats`' Experimental tab shows (R4678001), sends `firstShipped`, the position of its first version in the shipped history, which the Date sort reads (R5033000), `winRate` and `playRate`, the Cards tab's summed over the span, `null` when no game was counted or seen (R5037000), and `iteration`, its play version's display label (`v1`, `v1b`, `v2`, R5035000), beside `iterationSort`, the sortable `[number, letterCount, letters]` tuple the Iteration sort reads without parsing the label (R5479000); `?scope=major` sends the live ones alone, each cut to the newest major's line and read against those rows' own field, kept once per scope (R5040000); each row also sends `decisiveness`, its Decisiveness over its span, and the body the typical one's (R5036000); every token's play versions follow the deck cards', each row's `token` true (a deck card's false) and read from its Created tallies against a field of the token rows, the body sending their typical Decisiveness as `createdDecisiveness`, and the snapshot's folds and the roll-up file a token's totals by its play versions (`filed_play_versions`, R8230000); the `?mode=all` table of either scope is kept in `stats_answers` and answered from it as the cards' is (R5364000) |
| `GET` | `/api/stats/hall-of-fame` | none | the four Hall of Fame lists over `?mode=`, public and cached as the versions are (R4681001) |
| `GET`, `PUT` | `/api/stats/player` | active | the caller's own tracked statistics and privacy setting (R654); a PUT keeps only R1142000's summary inputs, for catalog cards (R1771000) |
| `GET` | `/api/replays`, `/api/replays/:matchId` | active | the caller's finished matches whose log is kept, each with the opponent's `profileId` and `username` (R1436) and, when a bot token drove a seat, `automated` by the seat each account began in (R8984000), and `onValor: true` when Valor decided it (R10378001); one seat's steps of one (R768), or the sharer's seat's to a friend holding a share (§9.5), each page with both seats' frozen `loadouts` and the `cardLoadouts` of the cards its steps show (R1834003) and both seats' `portraits` (R3976000, `vanilla` before them); a page of a replay kept in memory waits for nothing, while an opening that is not kept folds its whole game behind `REPLAY_FOLDS_RUNNING_MAX` folds at once for the whole server (the co-op replays' too), a concurrent opening of the same match sharing that fold, and one that waits past `REPLAY_FOLD_WAIT_MS` is 429 `rate_limited` with `retryAfterMs` (`REPLAY_FOLD_RETRY_AFTER_MS`, R192, R3500000) |
| `GET` | `/api/friends` | active | the caller's friends with their status (`offline`, `online`, `inMatch`), whether they may be watched and, `duos: true`, whether the game holding them is a co-op one (R2881000), `battlegrounds: true` whether it is a Battlegrounds one (R9256005, watched by R9939001), for an offline friend `lastSeenAt` when presence kept a heartbeat, for a friend in a watchable 1v1 game its `turn`, for an online friend with an unstarted lobby with an empty seat its `lobbyCode` (R3732001), the requests in and out, and the players the caller blocks (§9.4), read in one transaction by a fixed number of set-based queries whatever the number of friends |
| `GET` | `/api/friends/recent` | active | `{ recent: [{ profileId, username, playedAt }] }`: the opponents of the caller's unranked games with no seat a bot token drove (R8805000), read a page of `RECENT_OPPONENTS_SCAN` at a time for up to `RECENT_OPPONENTS_MAX_PAGES` pages, each seat looking no further than its newest `RECENT_OPPONENTS_LOOKBACK` finished matches (a room, lobby, challenge, daily or unranked queue game, never one the ranked queue paired, an AI opponent met in Casual listed like anyone and a device account never, R1452, R3732000), newest first, at most `RECENT_OPPONENTS_MAX`, each once, leaving out the caller, friends and anyone a block stands between (R3732000) |
| `POST`, `DELETE` | `/api/friends/requests`, `/:id/accept`, `/:id/decline`, `/api/friends/requests/:id`, `/api/friends/:profileId` | active | a request by exact `name#tag` (an unknown name and a blocked pair answer the same 404; `self`, `already_friends`, `already_requested`, `friend_cap` are 409; past `FRIEND_REQUESTS_PER_HOUR` per account, `FRIEND_REQUESTS_PER_ADDRESS_PER_HOUR` per address (R4008001), is 429; a mutual request is accepted at once), its answer or its cancel, and removing a friend (which deletes the replay shares between the two, either way, cancels every open challenge between them and frees its room (R1689000), and lets go a watch of either by the other) |
| `POST`, `DELETE` | `/api/blocks`, `/api/blocks/:profileId` | active | block (removing the friendship, every request and every replay share either way, letting go a watch of either by the other, and muting the two's emotes in a live match between them, R1351000) and unblock |
| `POST` | `/api/presence` | active | the heartbeat, which a client sends only after `PRESENCE_HEARTBEAT_MS` with no other signed-in request (R3210000); a friend reads as online for `PRESENCE_TTL_MS` after the last write; records nothing while the account owes the terms (R970002) |
| `GET` | `/api/social` | active | the social poll's one read (R3210000): `{incoming, outgoing, unread}`, the caller's open challenges in and out and its unread counts by friend, read in one transaction for the caller alone, with `dailyWaiting` (#3727) and `notificationsUnread`, the caller's unread feed rows (R4039000), and `rush`, its Rush battles' `{ incoming, outgoing, battle }`: open challenges in and out and the id of the battle it is playing, else null (R8359002) |
| `GET` | `/api/notifications?before=<id>&limit=<n>` | active | the caller's notification feed (`notifications/`, R4039000), newest first: `{notifications: [{id, kind, actor, subject, payload, createdAt, read}], nextBefore, unread}`, `limit` from 1 to `NOTIFICATIONS_PAGE_MAX` (`NOTIFICATIONS_PAGE` without it) and `nextBefore` the next page's `before` or null; any other `before` or `limit` is 400. A `lobbyInvite` whose lobby is gone, started or expired is deleted as it is read |
| `POST` | `/api/notifications/read` | active | `{upTo?}`: marks the caller's unread rows up to that id, inclusive, or all of them, read: `{unread}`; nobody else's; an `upTo` that is no positive whole number is 400 |
| `POST`, `DELETE` | `/api/challenges`, `/:id/decline`, `/api/challenges/:id` | active | challenge an online, idle friend with `POST /api/rooms`'s body plus `friendId`, making the room and the challenge (409 `busy`, `offline`, `already_challenged`); a challenge's room joined by its friend alone, while the two are still friends, anyone else getting an unknown code's 404 (R1689000); a bot token's challenge whose token can no longer play a person is left out of its friend's list, and the friend's join gets that 404 and closes it (R9208000); decline, cancel; `CHALLENGE_TTL_MS` frees an unanswered one's room, and the sweeper then deletes every challenge row that old; past `CHALLENGES_PER_HOUR` an hour a challenger gets 429 |
| `POST` | `/api/matches/:matchId/report-bot` | active | Report bot: 204 once the match has ended, only to the person on the other seat of a token's seat, once per match (409 again), `BOT_REPORTS_PER_HOUR` attempts an hour per account (429 past it); marks the token's game objected as a block does (R7862007); 404 while `BOT_API_LIVE` is off |
| `GET`, `POST` | `/api/chat/:friendId`, `/api/chat/messages/:id/report` | active | a page of a conversation (`CHAT_PAGE`, newest last, marked read, `nextCursor` the opaque cursor of the page before it, R1384000), a message `{ body, id? }` to a friend (`id` the message's own UUID, else 400: sent again it answers the stored message, 201, and tells nobody twice, and one another message holds is 409, R9566000; 1 to `CHAT_MAX_CHARS` once trimmed, 422 `empty` or `too_long`, masked, `CHAT_MESSAGES_PER_MINUTE` a sender), a report |
| `GET`, `POST`, `DELETE` | `/api/replays/shared`, `/api/replays/:matchId/shares`, `/api/replays/:matchId/shares/:friendId` | active | the newest `SHARED_REPLAYS_LIST_MAX` replays shared with the caller; the friends the caller shared a finished match it held a seat in with (`GET`, R1435000), share it with a friend, and unshare it; a share counts against `REPLAY_SHARES_PER_HOUR` (R4391000), the next is 429, and a share already held answers 204 and tells the friend nothing |
| `POST`, `GET`, `DELETE` | `/api/duos/rooms`, `/api/duos/rooms/:code`, `/api/duos/rooms/:code/join` | active | a co-op room with a difficulty and the host's deck or a random one (`201 {code}`); the room; the guest's join, which starts the match (host A1, guest A2, the AI B1 and B2; 409 `full`, `own_room`, `update_required` for a host's deck frozen under another catalog; `conflict` for a host's fourth open room, R1047002; `already_in_match` for a guest in a game and `conflict` for a host in one, R1065000, the ledger's answer to a join racing another door, and 503 `unavailable` while a newer server holds the seats, R1523000); the host's cancel before anyone joins. A room nobody joins lapses after `DUOS_ROOM_TTL_MS`; to a blocked pair, and once joined to anyone but its two people, a room reads as an unknown code (404) (§13.9); a code past R4008000's allowance is 429 `rate_limited` |
| `POST`, `GET` | `/api/lobbies`, `/api/lobbies/:code`, `/api/lobbies/:code/{enter,leave,remove,settings,pick,ready,invite,start,team,move}` | active | a private lobby (`lobby/`, R3730000 to R3730006, R3731000): `{format: "duel", mode}`, `{format: "coop", difficulty}` or `{format: "2v2"}` makes one (`201 {code}`, `conflict` past `MAX_OPEN_ROOMS_PER_HOST` of a format); the caller's lobbies not started; the lobby as the caller sees it (`kind: "lobby"`: settings, `you`, `yourPick`, two seats of `{role, player {profileId, username, status}, state: choosing\|chosen\|ready, deck, random}` (a 2v2's four, `host`, `guest`, `guest2`, `guest3`, in two teams), a 1v1 opponent's deck and a 2v2's other team's never named, `startedAt`, `matchId`, `seriesId`), or with no lobby a classic room still open under the code (`kind: "room"` or `"coopRoom"`, R3730006), else 404. `enter` takes the empty seat; `leave` frees it, the host's closes the lobby; `remove {profileId}` is the host's; `settings {mode}` or `{difficulty}` the host's, taking every Ready off; `pick` takes the queue's choice in the lobby's mode or a ready-made deck, `{mode: "bo1", readyDeck}` (a 1v1 lobby, R264, R10419000), or, in a co-op or a 2v2 lobby, a co-op room's or `{readyDeck}` (R10637001), frozen (R253), and takes the caller's Ready off; `ready {ready}`; `invite {profileId}` a friend, a `lobbyInvite` toast, counted against `CHALLENGES_PER_HOUR`; `start` the host's, once every seat is ready (`200 {matchId, seriesId}`; a 2v2's a Duos match whose team A the seed's coin picks, R3731001, taking an end-to-end server's `seed`); a 2v2's `team` moves a member but the host to the other team's empty seat and the host's `move {profileId, seat}` seats a member at `guest`, `guest2` or `guest3`, swapping, each taking every Ready off. A member's refusal is `409 conflict` with `details.reason`: `full`, `own_lobby`, `not_host`, `started`, `not_ready`, `no_pick`, `already_in`, `changed`, `busy`, `mode` (with `details.mode`), `guest_play_off` (a Start with a visitor seated once `GUEST_PLAY` is off), and a 2v2's `team_full` and `host_stays`. A visitor passes on all but `invite` while `GUEST_PLAY` is on, for any lobby but a Conquest one, with a random or ready-made deck; a Conquest lobby, a saved deck or a classic room's code is 403 `device_forbidden` or `account_pending` to them, and `consent_owed` where they owe the age check or the terms (R10419000, R10637001). Every change is a `lobby` frame to its members (R3730000), which a visitor, with no social socket, reads the lobby for; a code past R4008000's allowance is 429 `rate_limited` |
| `GET` | `/api/duos/live`, `/api/duos/matches/:matchId/replay` | active | the caller's live co-op match, for the menus' way back (R765), a visitor's too while `GUEST_PLAY` is on (R10637002); a human seat's own Duos views of a finished co-op match, step by step, folded once on the blocking pool under the match's catalog version and kept as the 1v1 replays are, 404 to anyone else, 409 while it is live, 410 once its log is purged, 422 `replay_unavailable` (`earlier_patch`, `rules_changed`) when it cannot be folded to its recorded end, held to `REPLAY_REQUESTS_PER_MINUTE`, and an opening not kept in memory folds behind the same `REPLAY_FOLDS_RUNNING_MAX` as the 1v1 replays', sharing one fold per match, and is 429 `rate_limited` with `retryAfterMs` past `REPLAY_FOLD_WAIT_MS` (§13.9, R3500000) |
| `POST`, `GET` | `/api/duos/matches/:matchId/again` | active | (a visitor passes too while `GUEST_PLAY` is on, R10637002) Play again after a finished co-op match (none for a 2v2: the offer is 409 and the status `unavailable: true`, R3731003): either human seat's offer, and the game both offers make with the same seats and difficulty under a fresh seed (a saved deck replayed, a dealt one dealt afresh on its latest pick; 404 to a non-seat and an unknown id, 409 while it is live, an offer past `REMATCH_OFFER_TTL_MS` lapsing silently, 409 `update_required` on a stale catalog, `already_in_match` for a seat in another game, an unknown code's 404 to a blocked pair), and what each seat offered with whether the teammate is still here (R2092000) |
| `POST` | `/api/client-errors` | none | #3619: a crash in a player's browser, `{ trigger, message, stack, route?, catalogVersion? }` (`trigger` is `boundary`, `error` or `unhandledrejection`); a body over `CLIENT_ERROR_BODY_MAX_BYTES` is 400, as is a malformed report (an unknown trigger or a missing or non-string field), which spends neither allowance, and `CLIENT_ERROR_REPORTS_PER_ADDRESS` per address, and, with a verifying bearer token, `CLIENT_ERROR_REPORTS_PER_ACCOUNT` per account, in `CLIENT_ERROR_WINDOW_MS` is 429; an unverifiable token counts as none. Each field is cut to its cap and nothing else is kept; raises the `client.error` alert, whose details go by email and never into the public issue |
| `GET` | `/healthz` | none | liveness: `{ status, version }` and `x-deployed-commit`; reads nothing from the store (#861) |
| `GET` | `/readyz` | none | readiness, what the Worker's daily cron requests to wake the server: the same once the store answers `select 1`, else 503 `unavailable` (`READINESS_PROBE_TIMEOUT_MS`) |

Deck and trio codes are the client's business; their format versions (`DECK_CODE_VERSION`,
`TRIO_CODE_VERSION`) are server numbers in `config.rs` (R255, R339).

**Idempotency keys** (SPEC §14.11, R2124000, migration 0067). The thirteen spends, `POST /api/packs/buy`,
`/api/packs/open`, `/api/packs/open-all` (R3212000), `/api/tokens/redeem-card`, `/api/tokens/redeem-cosmetic`, `/api/cosmetic-packs/buy` (R10042000), `/api/cosmetic-packs/open`,
`/api/cosmetic-packs/chase`, `/api/shop/featured` (R10042001), `/api/shop/bundle` (R10042002), `/api/news/:newsId/claim` (its hash covering the entry its path names, so
the key sent for another entry is 422; R2875000), `/api/news/claim-all` (R3191000) and `/api/quests/:questId/replace` (its hash covering the quest its path names, so
the key sent for another quest is 422), take an optional `Idempotency-Key` header holding a
UUID (`economy/idempotency.rs`); anything else there is 400 `bad_request`, and a request without one runs
as before. Under the account's economy lock, in the spend's transaction, a key the account committed a
spend with answers that spend's status and body again and spends nothing, the same key with another route
or body is 422 `idempotency_key_reused`, and a new key's answer is written with its grant. A refusal keeps
nothing. A puzzle try (R9529000) and a daily seek (R9566000, its 201 kept by `keep_as`) take a key the
same way, each under its own lock. Keys are per account, kept `IDEMPOTENCY_KEY_TTL_HOURS` and swept by the retention loop;
the body is kept as an HMAC under `<CODE_PEPPER>:body`. CORS allows the header (`api/cors.rs`), without
which the browser's preflight refuses every spend; `apps/web/src/net/api.ts` mints a key per press and
sends it again on that press's retries. `POST /api/puzzles/attempts` and `POST /api/battlegrounds/puzzles/attempts`, no spends, take one
from an account the same way under the player's profile row lock, the client minting it per finished try
(R9529000).

**One spend at a time** (SPEC §14.11, R2378000). The ten economy spends above, and the other routes that write under the account's economy lock for a press (`PUT /api/card-picks`,
`POST /api/card-picks/upload`, `POST /api/practice/seeds`, `DELETE /api/practice/seeds/:seed`;
issue #2610; and `PUT /api/proficiency/stamp`, R3013001), claim the account's turn before they read the store
(`economy/spend_slots.rs`, `App::spends`) and hold it until they answer. `ECONOMY_SPENDS_RUNNING_MAX` run at
once; the next ones wait their turn in the process, in the order sent, holding no database connection, so a
burst never holds the pool's connections waiting on the economy lock. One sent while `ECONOMY_SPENDS_WAITING_MAX` already wait is 429
`rate_limited` with `SPEND_BUSY_RETRY_AFTER_MS`, and writes and keeps nothing.

**Guessable values** (#4008, part of #3897; the part of #2629 §4's inventory of every write route's limits that guards secrets). A limit on a guessable
value counts **guesses**, not requests or frames, and each door below takes one guess in a request or frame, so a batch carries no more (R4008000). A new
route or frame that answers right or wrong to a value a caller could guess adds its line here and its test to `tests/api/guess_limits.rs`. The address is
R190's, hashed.

| Door | Guessed value | Per account | Per address | Per request or frame | Test |
| --- | --- | --- | --- | --- | --- |
| `POST /api/auth/username-signin` | a username's password | `USERNAME_SIGN_IN_ATTEMPTS_PER_WINDOW` per name (R1443) | `USERNAME_SIGN_IN_ATTEMPTS_PER_WINDOW` per address, refused sign-ins only, each slot taken before the answer (R1443) | one; an array is 400 | `auth.rs`'s `r1443_limits_attempts_per_address_and_per_name`, `r4008000_username_sign_in_reads_one_guess_a_request` |
| `POST /api/auth/second-factor/prove` | an authenticator code, six digits (R9324002) | `SECOND_FACTOR_TRIES_PER_WINDOW` (R9324003) | the general `API_REQUESTS_PER_MINUTE` | one; an array is 400 | `amplify_auth.rs`'s `r9324003_…` |
| `GET` and `POST /api/daily/unsubscribe?token=` | a UUID v4 token, 122 bits | none (an open route) | the general `API_REQUESTS_PER_MINUTE` | one; only the first `token` is read | `r4008000_the_unsubscribe_link_is_…`, `r4008000_an_unsubscribe_request_reads_one_token` |
| `POST /api/friends/requests` | a `name#tag` | `FRIEND_REQUESTS_PER_HOUR` (R4008001) | `FRIEND_REQUESTS_PER_ADDRESS_PER_HOUR` (R4008001) | one; an array is 400 | `r4008001_…` |
| The code doors: `POST /api/rooms/:code/join`, `DELETE /api/rooms/:code`, `GET`, `POST …/join` and `DELETE /api/duos/rooms/:code`, `GET /api/lobbies/:code`, `POST /api/lobbies/:code/enter`, `GET /api/battlegrounds/lobbies/:code`, `POST /api/battlegrounds/lobbies/:code/join` | a room's, co-op room's or lobby's code, 30 bits | `CODE_TRIES_PER_ACCOUNT_PER_HOUR` distinct codes tried, right or wrong, in `CODE_TRY_WINDOW_SECONDS`, claimed before the answer; joining your own room, or entering a lobby you are a member of, claims nothing (R7618000); then every lookup is 429 | `CODE_TRIES_PER_ADDRESS_PER_HOUR`, the same | one, the path's | `r4008000_…` rooms, at once, right code, doors, address, people, Battlegrounds lobbies; `r7618000_…` own joins, another code |
| `GET /api/auth/me` with a device key | a device key, 256 bits (R10417000) | none (a wrong one names nobody) | the general `API_REQUESTS_PER_MINUTE` | one, the header's | `device_accounts.rs`'s `r10417001_…` |
| Socket frames (`/ws/match`, `/ws/duos`, `/ws/battlegrounds`, `/ws/watch`, `/ws/social`) | nothing guessable: `hello` ignores `token`, `matchId` and `roomCode`, `joinRoom` is `malformed`, a watcher's `hello {matchId, friendId}` needs a friend (UUIDs), an action is one a frame at `MATCH_ACTIONS_PER_SECOND` (`BG_ACTIONS_PER_SECOND` in Battlegrounds) | n/a | the upgrade is one `API_REQUESTS_PER_MINUTE` request (R2478000), and `WS_MAX_CONNECTIONS_PER_ADDRESS` | one | `r4008000_no_socket_frame_carries_a_code_or_checks_one` |

Left out: a UUID id (122 bits, and ownership-checked, so a wrong one is 404 as an unknown one is); the auth provider's sign-in, sign-up, reset, email
confirmation and authenticator code (the provider's own dashboard limits, not this crate's); and the e2e-only `/api/auth/signin`.

**Comparing secrets** (#4014, part of #3897). A secret a caller sends is compared in constant time or looked up by its keyed hash, never compared with
`==` or `!=` (the rule is in Conventions). The table lists every comparison the audit checked, the Worker's among them; a new door that takes a secret adds
its row, and `tests/api/secret_comparisons.rs` fails on an equality operator beside the name of a hash, a token, a pepper or a password in `src/`.

| Value | Where | How it is compared |
| --- | --- | --- |
| An unsubscribe token | `GET` and `POST /api/daily/unsubscribe` | Parsed as a UUID, then SQL `where unsubscribe_token = $1::uuid` (`daily_notify_unsubscribe`): a lookup. The in-memory store's `==` (`db/fake.rs`) is test-only and is left. |
| A room's, co-op room's or lobby's code | the code doors above | SQL lookup by the code (`rooms_get`, `duos_rooms_get`, `lobbies_get`; the in-memory stores' `==` are test-only). A code is 30 bits and short-lived, behind the per-account and per-address guess limits, and is not stored hashed. |
| `Idempotency-Key` | `economy/idempotency.rs` | The key is looked up in SQL by account and UUID (`economy_idempotency_get`). The stored body's HMAC against the request's was `!=` and is now `api::crypto::constant_time_eq`: the one fix of this audit. |
| A device key (R10417000) | `device_accounts/mod.rs` | SQL `where key_hash = …` by its SHA-256 (`device_accounts_by_hash`): a lookup by hash of 256 random bits. `TURNSTILE_SECRET_KEY` is only sent out, never compared. |
| The session JWT and passwords | `auth.rs` | `jsonwebtoken` checks an HS256 signature with `aws_lc_rs`'s `hmac::verify`, which compares in constant time, and an ES256 or RS256 one against the provider's published public keys. A password goes to the provider (`password_grant`), which compares it. `SUPABASE_SECRET_KEY`, `CREATE_ISSUES_TOKEN`, the Resend keys and `VAPID_PRIVATE_KEY` are only sent out, never compared. |
| An authenticator code (R9324002) | `auth/second_factor.rs` | `subtle`'s `ct_eq` against each of the three codes good now. A session's proof is a SQL lookup by the token's SHA-256. |
| Fixtures | `E2eAuth` in `auth.rs`, `db/fake.rs` | `E2eAuth` compares a fixture password and looks tokens up in a map; `E2E=1` with `NODE_ENV=production` refuses to boot (`env.rs`), so it is unreachable in production. `db/fake.rs` is test-only. Both are left. |
| Not secrets | `actor/checkpoint.rs`, `DEV_PROFILE_IDS`, CORS origins | An FNV-1a checksum of the server's own stored row; profile ids of an already verified session; public origins. |
| The Worker | `apps/edge` | `apps/edge` compares the running server's `x-deployed-commit` (its own answer, a public commit SHA) with `DEPLOYED_COMMIT`. It never compares a caller's value with a secret, and no shared-secret header exists: `/daily-sweep` is reachable only through the Worker, which forwards only `/api` and `/ws` from the public. |

A lookup in Postgres is not constant-time at the byte level; the keyed hash, the UUID's 122 bits and the guess limits above are what keep it from being a
side channel worth timing.

**Custom cards are gone** (#2956, migration 0082). `/api/custom-cards` answers as any unknown route does,
and the store has no custom-card methods. Players' saved custom cards were deleted with their table, with no
export. The server never ran a game that used one (R915005: they played in practice only) and never stored one,
so no log it folds names a custom card; a practice claim whose deck names a custom id does not fold
(`DoesNotFold`).

**Daily games** (SPEC §9.13, #3727; `daily/`, [below](#daily-games-913-3727)). Plain HTTPS with a bearer
token, no socket, no cookie and no engine in the client, so any client can play one:

| Route | Auth | What it does |
| --- | --- | --- |
| `GET /api/daily` | Active | `{games, challenges: {incoming, outgoing}, seeks, waiting}`: the caller's running games and its newest `DAILY_RECENT_FINISHED` finished ones, its open challenges both ways and its open seeks, and how many games wait on its move; a game past its deadline is ended first (R3727000). An All Random challenge or seek made with a format names it as `format` (`"random"` or a format's id), left off for All sets and Best of 1 (R9175000). A game's `opponent` whose account was deleted after it ended is `{profileId: "", username: ""}` (R4621000) |
| `POST /api/daily/challenges` | Active | `{friendId, mode: "bo1"\|"random", perMoveDays, deckId?, leanSet?}`: 201 `{id}`. Any friend, online or not, in a game or not; 404 for anyone else, 422 `bad_mode` or `bad_time`, 409 `already_challenged` (one open per friend) or `daily_full` (R3727004); counted against `CHALLENGES_PER_HOUR` with the live ones. Lapses `DAILY_CHALLENGE_TTL_DAYS` after it was sent |
| `POST /api/daily/challenges/:id/accept` | Active | `{mode, deckId?, leanSet?}`, the friend's own deck: 201 `{matchId}`; 409 `mode_mismatch`, `daily_full`; 404 once closed or lapsed, but the same friend's accept sent again is the same 201 `{matchId}` while the challenge is kept (R9566000) |
| `POST /api/daily/challenges/:id/decline`, `DELETE /api/daily/challenges/:id` | Active | the friend declines, the challenger cancels: 204 |
| `POST /api/daily/seeks` | Active | `{mode, perMoveDays, deckId?, leanSet?}`: 201 `{matchId}` when it pairs at once with the oldest open seek of the same mode and time from someone neither blocks, else 201 `{seekId}`; never a ladder bot. Two fitting seeks at once become one game: a seek opens only in a transaction that has just checked, under the mode and time's seeks lock, that nobody fitting waits (R9592000). 409 `already_seeking`, `daily_full`. An optional `Idempotency-Key`: the seek sent again with it answers the 201 it first did and makes nothing (R9566000). Lapses `DAILY_SEEK_TTL_DAYS` later |
| `DELETE /api/daily/seeks/:id` | Active | cancels the caller's seek: 204 |
| `GET /api/daily/games/:matchId` | Active | `{matchId, seat, view, legal, forecast, seq, opponentTurn, holds, hasMove, perMoveDays, mode, catalogVersion, olderCatalog, opponent, over, lostOnTime, nextGame}`: the caller's own `view_for`, legal actions and `forecast` only (`opponentTurn` is `new` when the opponent has acted since the caller did, `seen` when only before, else `none`, R9238000; `forecast` is the engine's `combat_forecast` for the seat kept to the attacks `legal` lists, R3855000; `legal` holds only a concede and `forecast` is empty while the move is the other player's), under the game's catalog (R3727005); 404 for a game the caller does not play. A finished game whose log the retention purge took answers 200 with its list row (the stored board's turn, life and result, and when it ended) plus `expired: true` and no `view`, `legal` or `forecast`, never folded (R3934000). An `opponent` whose account was deleted after the game ended is `{profileId: "", username: ""}` (R4621000) |
| `GET /api/daily/games/:matchId/opponent-turn?from=&count=` | Active | `{matchId, seq, turn, unseen, steps}` (R9238000): `turn` the opponent's last turn and `unseen` what they did since the caller's last action, each `{from, to}` in steps numbered by `seq`, or null; `steps` the caller's own views (R768) from `from`, else from `unseen`'s start or `turn`'s, at most `REPLAY_PAGE_STEPS`. Folded behind the replays' permits and rate limit (R3500000) and kept by match and `seq`. Both null with no steps when the log no longer folds to the game as played; 400 for a step outside both, 404 for a game the caller does not play, 410 once its log is purged |
| `POST /api/daily/games/:matchId/actions` | Active | `{after, nonce, action}`, `after` the `seq` it was read at: 200 with the read. A nonce already logged answers 200 and applies nothing; 409 `stale` (the log moved on, or another request sent after the same `seq` was logged first: the clock is written only on `daily_games.seq` still at `after`), `time_up` or `over`; 422 `not_your_move` (anything but `concede` from a seat holding no move, R3727006's offerer among them) or `illegal`. Every refusal carries `game`, the read as it stands. A finished game whose log the purge took answers 409 `over` (`time_up` if it was lost on time) with its `expired` read as `game`, and logs nothing (R3934000) |
| `GET /api/daily/settings`, `PUT /api/daily/settings` | Active | `{emailOn, hasEmail, vapidPublicKey, pushDevices, emailAvailable}`, `emailAvailable` whether the server sends player email at all (`PLAYER_RESEND_API_KEY` set, R4039000); the `PUT` takes `{emailOn}` |
| `POST /api/daily/push` | Active | `{endpoint, keys: {p256dh, auth}}`, this device's subscription (an `https` endpoint at a browser's push service, one of `PUSH_SERVICE_HOSTS` or a subdomain of one, else 400; past `PUSH_MAX_DEVICES` the oldest goes): 204 |
| `DELETE /api/daily/push` | User | `{endpoint}`: the device's subscription goes, as the web signs out: 204 |
| `GET /api/daily/unsubscribe?token=`, `POST …` | None | the email's own link: a small page whose button posts the `POST`, so opening it (a mail scanner following every link) changes nothing; the `POST` is RFC 8058's one-click, emails off for the token's account (a form-encoded or `multipart/form-data` body of `List-Unsubscribe=One-Click` is read as empty): a small page saying so |
| `POST /daily-sweep` | None | the Worker's hourly cron: `{expired, settled, purged, emailed, pushed}`. Outside `/api` and `/ws`, which the Worker never forwards from the public |
| `GET /daily-next` | None | the Worker's ask on going to sleep: `{nextDueAt}`, when something is next due (R4691000). Outside `/api` and `/ws`, which the Worker never forwards from the public |
| `GET /dashboard-summary` | None | the Worker's ask for the studio's staff dashboard (R9833000): `{asOf, accounts: {people, seen: [{days, people}]}, people: [{username, createdAt, lastSeenAt, games, admin, synthetic}], rows: [{day, figures, builtAt}]}`, the newest `DASHBOARD_ACCOUNTS_MAX` accounts by username and no email (R9898000), the open days built first. Outside `/api` and `/ws`, which the Worker never forwards from the public |
| `POST /api/e2e/daily-clock` | None | `{offsetMs}`, end-to-end mode only (404 elsewhere): the daily clock reads that far ahead, for spec 53 |
| `POST /api/e2e/battlegrounds` | None | `{phaseMs?, fillMs?}` → the same two, end-to-end mode only (404 elsewhere), for spec 68 (R9265000): how long every Battlegrounds phase that starts from now on lasts, and how long a ranked ticket waits for bots, which `fillMs` also makes; one left out is the mode's own again, and neither is over an hour |
| `POST /api/e2e/jlards` | None | `{open}` → the same, end-to-end mode only (404 elsewhere), for spec 75 (R10380000): `false` closes Jlore Jlards as `JLARDS=off` does, `true` opens it again |
| `POST /api/e2e/puzzles` | None | `{profileId, rushMs?, battlegrounds?}` → `{lines, rushMs}`, end-to-end mode only (404 elsewhere), for spec 65: the pool, which that mode never fills, holds a fixed set of Easy puzzles, generated on the first ask and kept though its caller hangs up, today's Easy Daily is a fixed one, the player is one game short of the two rating boards, the boards' kept pages are dropped, and a Rush or battle started after lasts `rushMs`. `lines` is each puzzle's winning line, the Hall of Fame's included. With `battlegrounds: true`, for spec 73, it stocks one hand-built Easy Battlegrounds puzzle instead, under a new id each time, retires the one before, and answers `{lines}` alone |

`GET /api/social` and the `social` frame carry `dailyWaiting`, and a daily match's
`POST` and `GET /api/matches/:matchId/rematch` are 409 `daily` (its rematch is a new daily challenge).

## WebSocket surface

One socket per player per match, at `/ws/match` on the same port. A second socket of the same account
takes the seat and the first is closed with `SEAT_TAKEN_CLOSE_CODE` (4412, R3767000), which no client
reconnects on; a watcher's replacement stays 1000. A socket already closed when it reaches a seat
(`/ws/match` or `/ws/duos`) takes none — the seat keeps what it held and no other socket is closed —
and one that drops while it is being seated starts the seat's grace like any other drop (R744, R3767000). The token comes from an offered
`jackioh.bearer.` subprotocol, its UTF-8 in base64url without padding (R1379000; a `?token=` in the
address is never read, #7257); only `jackioh.v1` is echoed, and `/ws/duos`,
`/ws/watch` and `/ws/social` read the token the same way. The message union is `actor/protocol.rs`:
the client sends `hello` and `action`, the server sends `hello`, `view`, `ack`, `error`, `prompt` and
`clock` (a seat's `view` carries `forecast`, the engine's forecast of that seat's attacks, R3477000; a
watcher's never does), and the cosmetic `portraits` (R642, naming the match's `format`, R6370000; a watcher's has an empty hand, R10040000), `loadouts` and `cardLoadouts` (R1834003), `emote` (R643), `aim` (R738) and `choiceHover` (R2739001) frames ride beside them,
never part of an action or a view. Two post-game frames stand in for the screen's polls (R3213000, `jackioh_shared::host::post_game`): a match in no series sends `rematch` (`{ v, youOffered, opponentOffer, opponentHere, matchId, mode }`, what that seat's `GET /api/matches/:id/rematch` answers) and a Conquest game sends `series` (`{ v, series }`, that seat's `GET /api/matches/:id/series` view), after the portraits of every `hello` and attach and again whenever the rematch book, a seat's presence (a socket arriving or leaving, a bot's linger ending) or the series changes; only to that seat's own socket, never to a watcher and never for a bot's seat, no `rematch` at all for a match a bot token drives a seat of (R8804000), and `v` is `POST_GAME_FRAME_VERSION`, which a changed shape moves on. `loadouts` (`{ p1, p2 }`, each seat's `{ table, field, cardBack, foil, finish, border }` as `matches.loadouts` froze them, R1834002) goes with `portraits` on every `hello` and attach, before the view; `cardLoadouts` (`{ seat, cards, stamps? }`, `stamps` each card's proficiency stamp, `{ cardId, stamp }`, left out when none, R3013002) goes after the first view to a socket that shows a card that seat's deck dealt, still as it was dealt, and not again on that socket until its next `hello` or attach (`jackioh_shared::loadout::shown_defs`, `cards_due`), so no frame names a card the socket's views have not shown. A seat's `view` frames carry `jloreCapped: true` once its match is over and the daily Jlore cap held back that account's Jlore for it (R1483000): read off the ledger after the result lands, sent only to that seat, again on every reconnect and from a rebuilt actor, and left off a frame while false, a watcher's included. Once the result is written they also carry `economy`, what it paid that seat's account (the game's Jlore and XP, each track it moved from before to after with the levels reached, and the quests completed, `economy::rewards::GameEconomy`), so the client fills the track bars without the level curve; only to that seat, again on a reconnect to the same actor, never to a watcher or a bot's side, and not from a rebuilt actor or after a repeated write, which pay nothing and so have nothing to tell. The co-op `/ws/duos` views carry the same `economy` for each human seat. The `portraits` frame also carries the receiving account's own emote
hand, the eight its account picked, frozen on `matches.loadouts` (`Loadout::emotes`, R10041000), or eight dealt from the match seed (R1341, R1342), and the actor drops an emote outside
the sender's hand as silently as a rate-limited one, and relays nothing between two accounts either of which blocks the other (R1351000). A frame over `MAX_FRAME_BYTES` closes the socket with 1009.
A profile opens it onto the match it is in, or onto a finished match it held a seat in until
`REMATCH_OFFER_TTL_MS` after that match ended; past that it is refused as a stranger is (4403), and a
finished match whose log the retention purge took is not found (4404, R1285000). A match named to its players
while its start is still being written is waited for (R9575000, `actor/starts.rs`): each door that names one
early holds `Registry::starting(match_id, profiles)` from before its claim to the start's end, made or undone,
and `actor_for` waits on it, holding no lock and no connection, for `MATCH_START_WAIT_SECONDS` at most, then
seats the socket or refuses it 4404. A new door that sets the in-match flags before `Registry::start` holds one
too. Sockets still open
on a finished match once that window has passed, its watchers' included, are closed on the reaper's next
tick with `MATCH_OVER_CLOSE_CODE` (4411), and its actor goes; the co-op sweep does the same from the
game's end (R3694000).
An upgrade whose token verifies counts as one request against its account's `API_REQUESTS_PER_MINUTE`;
one past it gets the `forbidden` frame and close 4429, which the match and co-op clients retry on their backoff
(the watch page takes the frame as a refusal; R2478000), and `/ws/duos`, `/ws/watch` and `/ws/social` count
the same way.
A socket is one of its address's handshakes until its account is known, then one of its account's (R9577000,
`ws_server::ConnectionSlot`): `WS_MAX_HANDSHAKES_PER_ADDRESS` (64) of the first, past which the upgrade is a 429 before
its token is read; `WS_MAX_CONNECTIONS_PER_ACCOUNT` (10) and `WS_MAX_CONNECTIONS_PER_ADDRESS` (500) of the second, past
which it gets the `forbidden` frame and close 4413 or 4414 (R9577001), on which the clients say why and retry. A full
count first cuts one of the account's own sockets the server has already closed. A door passes its socket to
`authenticate_upgrade`, which does the move; one that did not would leave it a handshake for as long as it lives.
The pump pings every `WS_PING_INTERVAL_SECONDS` and drops a socket that has sent no frame for
`WS_IDLE_TIMEOUT_SECONDS`, which starts its seat's grace; a socket's outgoing queue holds
`WS_OUTBOX_MAX_FRAMES` frames, and the one that overflows it is closed (R1441).

A bot token takes a seat on `/ws/match` by offering `jackioh.bot.v1.<base64url token>` instead of the
bearer (§9.14, R7859004, `bot_api::seat`); offered at all, the bearer beside it is never read. The token
passes as a `Bot` route's does (an unknown, revoked or expired one, or any while `BOT_API_LIVE` is false,
is 4401 after R7858001's floor), counts once against `BOT_REQUESTS_PER_MINUTE` and its account's
`API_REQUESTS_PER_MINUTE` (4429 past either), and `Registry::attach_as` refuses with 4403 and a
`forbidden` frame a token on a seat its match did not freeze `automated`, a person on one that did, a
token without the mode's play scope (`play:ranked` for a ranked match, `play:arena` for a qualifier or arena
match, whose seat takes only the token `bot_arena_matches` names, R7861010) and a standing that does not
allow the mode. A bot's socket also gets `legal` (`{ actions }`, its seat's `legal_actions` less
`SERVER_ONLY_ACTION_TYPES`, built in `actor/engine.rs`) after each `view` that leaves it something to do,
and a person's socket or a watcher never does (R7859000, R7859001). `portraits`, `loadouts` and a replay
page carry `automated: { p1, p2 }` when a token drives either seat, as `matches.loadouts` froze it
(`Loadout.automated`, from `StartMatchInput.automated`), and never for a ladder bot (R7859002). Against a
person, the match host holds a bot seat's actions `BOT_MIN_ACTION_GAP_MS` apart, answering another sent
meanwhile `rate_limited` (R7859003), and each bot seat's refusals, refusals for going too fast, clock
expiries and malformed frames are written to `bot_conduct` with the result (R7859005).

A token's conduct standing (SPEC §9.14, Conduct, #7860) is `bot_api/conduct.rs`'s over
`jackioh_shared::bot_conduct`. The actor also counts each token seat's actions sent, turns, turns the clock
ended and idle turns, and the result's input carries each token's row, written in the result's transaction
(R7860000, R7860001). A seat that never connected has no row in that input: `conduct::no_show` answers one for
a disconnect result, which the write adds (R9413000). `conduct::reassess` then judges the token in a transaction that locks its row: it lapses
an ended suspension (clearing that hour's counts, R7860022), reads the games since its standing began and
this hour's `bot_hour_counts`, writes standing, strikes, `suspended_until`, `standing_since` and the reasons (a throttle's or suspension's
kept while it stands, R9412000),
and after the commit sends the owner a `botStanding` feed row per change of standing or strikes (R7860019); `disabled` revokes the token and raises `bot.disabled`
(R7860018). It runs after a result, after an hour count past a hard limit, and after a block marks a game
objected (R7860008). A token's refused requests, upgrades and seats count in memory (`HourTally`) and are added
to `bot_hour_counts` with its once-a-minute touch (R7860010). A refusal by the account's limit counts only when
the token asked past its own allowance, which `App::bot_asked` records apart from its budget (R9757000).
`conduct::admission` and `admit` say what the standing lets it play; the socket's seat check asks with the match's mode, and part 5's queues call `admit`
(R7860017).

The qualifier and the Bot Arena (SPEC §9.14, #7861) are `bot_api/arena.rs`'s over `jackioh_shared::bot_arena`,
their rows `bot_api/arena_store.rs`'s (`bot_arena_matches`, `bot_arena_tickets`, `bot_arena_ratings`,
migration 0120; a ticket's `catalog_version`, migration 0123). A qualifier or arena match is unranked Best of 1 with no seat of the owner's account and no
in-match flag (R7861010), so `DELETE /api/account` reads its live matches itself (`bot_arena_playing`,
R8923000); a house bot is a free bot of the ladder pool, claimed as a rematch claims one, and in a
qualifier plays at `BOT_QUALIFY_STRENGTH` (`registry::bots_of`, R7861003). `conduct::reassess` moves a token on
probation to good once `arena::judge_qualifier` finds it qualified (R7861000, R7861001). `arena::sweep` pairs the
arena's tickets on each enqueue and each matchmaker beat while `BOT_API_LIVE` is on (R7861004, R7861005),
first cancelling, under the seat fence and with no churn, each open ticket taken under another catalog version
(R8555000).
The results writer rates an arena result on the arena's own ladder (`arena::rate_result`, R7861007), pays it as
unranked and a qualifier nothing (`arena::pays`, R7861008), and leaves the owner's tickets alone.
In every mode it saves no last board (R417) for a seat a bot token drove, by the loadouts' mark (R8924000),
and a ranked game with such a seat, or a ladder bot's, grants neither side the cards of the packs opened in it
(R7769025).

Bots meeting people (SPEC §9.14, #7862) are `bot_api/people.rs`'s over `jackioh_shared::bot_people`, their rows
`bot_api/people_store.rs`'s (`queue_ticket_terms`, `bot_people_seats`, `bot_people_ratings`, `bot_people_ranks`,
`bot_reports`, `bot_challenges`, migration 0121). A token's ticket goes through `api::queue::enqueue_ticket` with
its `TicketTerms` as its account's one ticket (R7862002); `try_pair` reads `people::people_tickets` and pairs only
what `may_meet` admits (R7862001, R7862003), in Casual whatever the ratings (R10418001). A token's ticket its token can no longer play (not live, or a
standing that refuses a person) has no entry in that read, and `try_pair` cancels it, fenced, before it pairs
(`queue.token_refused`, R8774000). It binds each token's seat in the start's transaction
(`people::bind_seats`, R7862009), as `actor::rooms` binds a token's challenge (R7862008). A challenge's token is held
to the queue's test (`people::plays_people`) at the friend's join, and one that fails it ends the challenge there
(`challenges::admit_join`, R9208000). The registry's seat check
reads the binding (`seat_binding`). The results writer and the series rate a bound ranked seat as its token on its
own rows (`RankedGameInput.tokens`, R7862004); the leaderboard merges `people::token_standings` and marks them
(R7862005). Every read that gives a Jlorious position adds the tokens' rows from `ladder::jlorious_floor()` up to
its order, and `GET /api/matches/:matchId/ranks` reads a bound seat's own row (`bindings_of`, R8983000); a token's Jlorious grant goes to its account once (R7862006). `POST /api/matches/:matchId/report-bot`
marks the token's game objected (`bot_conduct_object_match`, R7862007).

What the actor holds, each with a test named after it:

- Every action carries a client nonce and is deduped: a reused nonce returns the original ack, with no
  second reduce, log row or view (§9.3). A client nonce starting `srv-` is refused (R270).
- `reduce` refuses illegal actions and the actor relays the reason; it never re-implements a rule.
- The server stamps `playerId` from the authenticated seat, through `seat_played_by` after a Glitch
  swap (R677).
- The only per-player payload is `view_for`; no frame carries a `GameState`.
- Each home seat keeps an `actor::guard::SeatGuard`: its action window (`MATCH_ACTIONS_PER_SECOND`,
  R137, or `JLARDS_ACTIONS_PER_SECOND` in Jlore Jlards, R10375004), the count of its refusals that raises `match.rejections.unusual` once (R835000), its
  malformed-frame budget, past which its socket is closed with 1008 (R835002), and the socket
  generation and time of its last answered `hello`: a later hello of the same socket sooner than
  `WATCH_HELLO_INTERVAL_MS` is dropped unanswered, and a reattach's first hello is always answered
  (R2686000).
- Every resolved action is appended to `match_actions`. A rebuilt actor folds `(seed, decks, log)`
  with the last boards, Glitch boards and dealt seats frozen into the match at its start (R417, R678,
  R433), and a reconnect gets a fresh view, never a log replay (§9.5). Each live match's actor
  stores a checkpoint every `MATCH_CHECKPOINT_MIN_ACTIONS`-th row as it is played, and the restart
  drain stores one of each live match of `MATCH_CHECKPOINT_MIN_ACTIONS` actions or more
  (`match_checkpoints`, migration 0042, `actor/checkpoint.rs`), and the next rebuild folds only the
  rows after it when it passes every check (`MATCH_CHECKPOINT_VERSION`, the build's rules
  fingerprint from `build.rs`, the catalog, its row's seq and nonce, its hash, and its row's
  Jlards edition against the one in its body, R10375001), or else logs
  `match.checkpoint.refused` with the reason and folds the whole log; finishing drops it (#1169, #4224).
  When that whole fold refuses a row and the checkpoint failed for the rules fingerprint alone
  (`checkpoint::verify_other_rules`), the rebuild resumes from it all the same, its telemetry and bot
  turns too, logs `match.checkpoint.resumed` and files both folds' refusals (R8433000).
  A match is played, rebuilt, reaped and recorded under the catalog version it started on (R388,
  R767000): a start on a version this build neither is nor carries is refused, and a rebuild of such
  a match logs `match.catalog.unpinned` and plays on this build's catalog, as Duos's does.
- Clocks (R79, R268) are `config.rs` constants and live here, never in the engine: an expiry is a
  server-only action (`timeout`, `disconnectExpired`, `ceilingReached`) that goes through `reduce` and
  the log like any other. Every terminal reason writes exactly one `results` row and moves the rating
  once when the match is ranked (R604); a voided game writes none (R679).
  A clock's server action whose row the store fails to write is tried again `MATCH_SERVER_ACTION_RETRY_MS`
  later, its clock run out once more, until it lands; an append the store refuses as
  `StoreError::SeqClash` makes the actor let go as an unrecorded result does (R1437), for the next
  socket to rebuild it from the log (R776000).
- A seat a ladder bot holds has no socket: the actor plays it itself (`drive_bots`), its moves
  server actions with `srv-bot-<seq>` nonces through the same path a client's take, its seat never
  disconnected and so never given a grace, and its persona's emotes relayed as a player's are (R1452).
  It counts as attached as the actor arms, so a person who has not opened the match is away from
  then (R744), and it reads as present (`presence`) until the game ends. As for any match, a
  restart's actor is rebuilt when the person's socket comes back.

After a result commits, `api::results` files the game in `game_records` (`api::game_records`, from the
engine's `summarize_game` fold made once before the result's transaction, #2213) under the match's mode and the patch the match started on (its row's
`catalog_version`), as `source: "live"`, and the store folds it into the card statistics' totals in
the same transaction (R1044000); a failure is logged as `game.record.failed` and the result stands.
An unranked game past a limit of R10638000 is filed nowhere: its match is marked in `uncounted_games` and logged as
`game.left_out` with the reason. `networks.rs` remembers, in memory, the network each account was last heard from
(R10638001), which `run_route` and the match socket tell it.

### The Battlegrounds socket (§18)

`/ws/battlegrounds` is authenticated as `/ws/match` is, a device key included (R10421003) and a bot's token not, and is a 404 before the upgrade while the mode is closed
(R9249050). The client sends `hello {gameId?}` (without one, the game the account is in) and `action {nonce, action}`
(a `BgAction`), or, once its seat is out, `watch {turn}` (`next` or `previous`); the server sends `loadouts {seats}`, `cardLoadouts {seat, cards}`, `view {view}`, `fight {fight}`, `clock {now, deadline}`, `ack {nonce}` and
`error {code, message, nonce?}` (`malformed`, `illegal_action`, `forbidden`, `rate_limited`, `internal`), and to a seat that
is out `watch {view}` and `watchFight {fight}`, the living seat it watches (R9939000). The frames are `jackioh_shared::host::battlegrounds`'s, and what they never hold is R9256004's. One actor plays a
lobby:

- `jackioh_shared`'s `BgHost` decides its clocks, bots and seats; the actor steps the `BgState`, a fresh salt from
  `api::crypto` each time, plays a phase's end on the blocking pool and shows each seat what changed for it;
- `run_start` freezes what each seat wears (`loadout::freeze_lobby`, R9962000) from one batched read, before its
  transaction, into the seat's row; a save never touches it and the write that ends the game clears it. A greeted
  socket gets `loadouts` first, and `cardLoadouts` after the view or fight that showed it those cards, each once a
  socket (R9962001; `jackioh_shared::battlegrounds_loadout` decides which);
- it saves the lobby as each phase ends, as a player is placed and as the drain stops it (R9256002). A save that
  fails is `battlegrounds.save.failed` and the lobby plays on; one that finds the row another server's is
  `battlegrounds.row.lost`, closes the sockets with 1001 and lets go;
- a phase's end that fails calls the game off (R9256003), its sockets closed with 4411;
- each seat has a 1v1 seat's `SeatGuard`, at `BG_ACTIONS_PER_SECOND` (R9265002), and hello gate, and the last `BG_NONCES_KEPT` nonces it had accepted are
  answered again without being done again;
- a seat that is out keeps which seat it watches in memory alone (`show_watched`, over the run crate's `bg_watched`):
  `watch` spends the seat's action budget and never steps the `BgState`;
- the loop `battlegrounds.sweeper` drops finished actors once nobody watches or `REMATCH_OFFER_TTL_MS` has passed,
  and resumes a live game nobody has saved for `BG_RESUME_AFTER_MS`; it deletes the custom lobbies whose time is out too;
- the write that ends or voids a custom lobby's game opens the lobby again (`Tx::battlegrounds_save`, R9258003), and
  its people are told after the commit.

### Ranked Battlegrounds (§18.13)

`src/battlegrounds/` again, over `jackioh_shared::ranked::battlegrounds`'s rules, their rows `ranked_store.rs`'s. While the
mode is closed nothing here runs but the sweep, which empties the queue.

- A join of this queue and one of the card queue take the account's one lock (`Tx::queue_lock_account`) and look at the
  other queue's tickets before they write their own, so two at once leave one ticket (R9257000).
- `queue::sweep` runs for each enqueue and each matchmaker beat (R9257000), shared and waited for as the card queue's is
  (`api::queue::SweptQueue`, R9573000), a failed one logged as `battlegrounds.queue_failed` and a run of failed beats raising `battlegrounds.queue.failing`: it drops the tickets of people who may not play, starts
  each full lobby of people, then fills with ladder bots, while `LADDER_BOTS` is on, one for each ticket past its fallback time. A
  start takes its tickets in the transaction that makes the game, so two sweeps start a ticket once; one that fails is
  `battlegrounds.start_failed` and leaves them for the next sweep. At `BG_LIVE_GAMES_MAX` live games (R9258005) the pass stops,
  `battlegrounds.server_full`, and every ticket waits for a later one. The bots' own games are never live, so the cap does not
  count them.
- The unranked queue is the same table's tickets with `ranked` false. The pass comes to them after the ranked ones, the longest
  waits first whatever their ratings, and passes over a visitor with no guest place free (R10421001). With `GUEST_PLAY` off it
  empties that queue alone (R10421000). Their games rate, count and pay nothing (R10421002).
- A bot's live seat is the ledger's and `battlegrounds_playing`'s as a person's is, so the card queue's bot picks pass it over.
- The actor rates a ranked game in the transaction that saves its end (`ratings::rate_game`, R9257001).
- `careers::kick_off`, on the same beat, plays one bots-only lobby at a time off the runtime (R9257002) and logs
  `battlegrounds.career` with `tookMs`.
- The transaction that opens a season resets every rating (`ratings::reset_season`, R9257004).
- The transaction that ends a ranked game (`records::end_ranked`) saves it, rates it and records it (`record_game`, R9259000): it holds the people's accounts first
  (`battlegrounds_accounts_hold`), adds the game to each one's history, pays those it was new to (`pay_table_rewards`, R9259002), and
  last, under the lock of the patch's row in `battlegrounds_published_stats`, adds the seats their people finished to its totals and
  publishes them when due (R9259003), so games that end together never deadlock. No route reads the totals themselves.
  Its last players wait for it, so each step is one statement of many rows (R10009000), which `tests/store/round_trips.rs` counts.
- `api::retention::purge_battlegrounds` deletes finished games and their seats after a week, but for one whose rows somebody holds, which the next takes (R9259005); `battlegrounds.purged`.

### The co-op socket (§13)

A co-op match has its own socket, `/ws/duos`, authenticated as `/ws/match` is, a device key included (R10637002) and a bot's token not. The client sends
`hello {matchId}`, `action {nonce, body}` (a `DuosActionBody`: a duel action, a pass or the team's
concede) and `ping {ping, target}`; the server sends `view {view, legal, forecast}` (the seat's
`DuosView`, its legal actions and the forecast of the attacks among them, R3477000, which a watcher's
view never carries), `ack {nonce, seq}`, `error {code, message, nonce?}` (`malformed`,
`illegal_action`, `forbidden`, `rate_limited`, `match_over`, `internal`), `clock {now, roundDeadline,
graceDeadlines {a1, a2, b1?, b2?}}` (team B's only while a 2v2 person's grace runs), `teammate {connected,
aiPlaying}` and the teammate's `ping`. Before its hello the
socket waits behind `actor::guard::HelloGate`: a frame that is not the hello is answered `malformed`
and past `MALFORMED_FRAMES_PER_WINDOW` of them the socket is closed with 1008, and a hello that does not
come within `WS_IDLE_TIMEOUT_SECONDS` is refused (R835002). The co-op actor holds what the match actor
holds, with four seats:

- the seat is stamped from the verified token, the host's A1 and the guest's A2 (a 2v2's four people
  each at the seat its row names, `b1` and `b2` among them, R3731002); B1 and B2 are otherwise the
  AI's, played here through `duos_decide` at `DUOS_AI_BUDGET` (R2575000; `jackioh_ai`'s, re-exported by
  `config.rs`, the budget the Duos gate plays at, R6467000), one action every
  `DUOS_AI_STEP_DELAY_MS`, whenever they owe one;
- every applied action goes to `duos_match_actions` and pushes fresh views to both human seats; an
  illegal action answers `illegal_action` with its nonce and changes nothing; a rebuilt actor folds the
  log with `duos_fold` on the blocking pool, only for a profile that holds a seat and, once the match
  has ended, only within `REMATCH_OFFER_TTL_MS` of its `ended_at` (past that the seat is not found,
  4404, and nothing is folded: R1398000), and the end writes the result and `ended_at` once, unranked,
  for every person; every engine call runs under the catalog version the match was dealt from
  (`DuosMatchOptions::catalog_version`, R767000). The actor stores a checkpoint of its `DuosState`
  (`duos_match_checkpoints`, migration 0097, `duos/checkpoint.rs`) when the restart drain stops it and
  after every `MATCH_CHECKPOINT_MIN_ACTIONS`-th row it logs, and a rebuild folds only the rows after one
  that passes a 1v1 checkpoint's checks (the same `actor::checkpoint::verify_body`), or else logs
  `duos.checkpoint.refused` with the reason and folds the whole log; finishing drops it (#4169);
- a nonce starting `srv-` or `duos:` (the engine's round's own) is `malformed`, and a `hello` repeated
  while one from the same socket is still queued is absorbed (R835001's rule); one that finds none
  queued is dropped unanswered when it comes less than `WATCH_HELLO_INTERVAL_MS` after the socket's
  last answered one, while a reattach's first hello is answered at once (R2686000);
- each human seat keeps the same `actor::guard::SeatGuard` as a 1v1 seat: `MATCH_ACTIONS_PER_SECOND`
  (R137, the overflow answered `rate_limited`), the malformed-frame budget and its 1008 close (R835002),
  and the count of refusals, the flood's included, that raises `match.rejections.unusual` once per
  seat per match (R835000). Only a person's own refusals count: the AI's `srv-` moves never do;
- the round clock (`DUOS_ROUND_CLOCK_MS`) answers every unended round seat's prompts by the AI and
  ends its turn; a prompt held off the round has `DUOS_PROMPT_CLOCK_MS`; the four mulligans share
  `DUOS_MULLIGAN_CLOCK_MS`, whose expiry keeps each owing person's whole hand (R268); a move the AI
  decided under one hold of a seat is dropped if the hold changed before it applies;
- the match's ceiling is `MATCH_CEILING_MS` after its row's `created_at` (R1047000): the actor sends the
  engine's `ceilingReached` as one server action, and the `ceiling` draw ends the game and writes its
  result, also when a rebuilt actor arms past it; the sweep ends a live match it cannot fold back once
  that deadline has passed, with the same result, which frees both people (R1047001);
- a human seat disconnected past `DISCONNECT_GRACE_SECONDS` is played by the AI until it reconnects,
  its teammate told `teammate {aiPlaying: true}`; a team never loses to a disconnect;
- a ping is shape-checked (a `hand` target names the sender's own team's side and an index inside that
  hand), limited to `PING_RATE_LIMIT` per `PING_RATE_WINDOW_MS` (the rest dropped silently) and
  relayed to the teammate's socket alone; it never enters the log, a replay or a view. A co-op match
  deals no emote hand and relays no emote or aim.

### The watch socket (§9.5)

A friend watches at `/ws/watch`, authenticated as `/ws/match` is: `hello {matchId, friendId}` for a
friend's live match, ranked or unranked, that has fewer than `SPECTATORS_PER_MATCH` watchers; no setting of the
friend's refuses it, and unfriending or a block ends a watch already running (R2615000). The watcher gets `view {view, legal: []}`, the friend's seat's
`view_for`, each `SPECTATE_DELAY_MS` after the state it shows (the record keeps the view the seat was sent and
encodes it when a watcher is first due it, so a match nobody watches encodes nothing); anything else is `error forbidden` and a
close. It is sent `loadouts` as it attaches and a `cardLoadouts` after each delayed view that newly
shows a dealt card, by the match sockets' rule (R1834003). Before its hello the socket waits behind the same `actor::guard::HelloGate` as `/ws/duos`: a
frame that is not the hello is answered `malformed`, past `MALFORMED_FRAMES_PER_WINDOW` of them it is
closed with 1008, and with no hello within `WS_IDLE_TIMEOUT_SECONDS` it is refused (`forbidden`, 4403)
(R835002). Once it is in, a later `hello` is answered with the view it was last sent, again (nothing
before its first; R1103000), so the watch screen's wake probe (R1441) hears a live socket, at most once
per `WATCH_HELLO_INTERVAL_MS`; its emotes are relayed (below), and every other frame a watcher sends is
unanswered, and past `MALFORMED_FRAMES_PER_WINDOW` of them it is closed with 1008, as a seat's is (R2609000).
Leaving changes nothing in the match.
Both players' own match sockets get `watchers {count}` when the count changes. A watcher already in
gets the same `error forbidden` and close the moment the two unfriend or either blocks the other
(`MatchActor::revoke_watchers`); no setting lets a watcher go (R2615000).
Once the match is over, a watcher that has been sent the view with the result is closed with 1000, `the
match is over`, and both players get the new count (R1107000); a void still closes every watcher at once
with `MATCH_VOIDED_CLOSE_CODE`.

A friend's live co-op game is watched over the same socket and hello (R2881000): when the hello's match is
no 1v1 match, `social::watch` reads it as a `duos_matches` row, live, holding the friend in a1 or a2 and the
watcher in neither, so the friend's own teammate is refused, and with no block either way between the watcher
and the friend's teammate, whose duel the seat's view holds (`POST /api/blocks` lets such a watcher go too,
`social::watch::revoke_blocked`). The co-op actor (`duos/actor.rs`, its
`// Watchers` section) then keeps the 1v1 actor's rules: one `SPECTATORS_PER_MATCH` for the game, both seats'
watchers counted together; `view {view, legal: []}` frames of the friend's seat's `duos_view_for`, with the
clock as that seat was shown it, each `SPECTATE_DELAY_MS` late, and nothing else the seat is sent (no ping,
`clock` or `teammate` frame, `jloreCapped` or `economy`), and no loadouts; `watchers {count}` to both
people's `/ws/duos` sockets, and again to one that reattaches; the hello answers, the malformed budget and
the revokes of an unfriend, a block or a deleted account. A finished game's actor is reaped only once its
watchers have had the result's view and been closed with 1000, or once `REMATCH_OFFER_TTL_MS` has passed
since its end (R3694000).

A friend's live Battlegrounds game is watched over it too (R9939001): a hello naming neither a 1v1 match nor a co-op
game is read as a `battlegrounds_games` row, live, whose seats hold the friend and not the watcher, with no block
between the watcher and anyone dealt a seat (`revoke_blocked` lets such a watcher go). The lobby's actor keeps the
states of the last `SPECTATE_DELAY_MS` (`battlegrounds/spectate.rs`; with nobody watching, the newest alone) and
sends `watch {view}`, `watchFight {fight}` and `clock {now, deadline}` of the seat watched, as `/ws/battlegrounds`
sends a seat that is out; the watcher may send `watch {turn}`. It has no `watchers` count, loadouts or emotes. The
end is the friend's final view and a close with 1000, and the actor is reaped after it.

A watcher, of a 1v1 match or a co-op game, throws emotes from the sidelines (R2990000). As it attaches, after
`loadouts` and before any view, it alone is sent `spectatorHand {emotes}`: `SPECTATOR_EMOTE_HAND_SIZE` distinct
emoji and no voice line, dealt from the match seed and its own account on the stream
`{seed}:spectator-emotes:{profileId}` (`social::watch::deal_spectator_emote_hand`, R2990001). It sends `emote
{emote}`, the seat's frame (`social::watch::parse_watch_frame`): an id outside the pool is answered `error
malformed` and counts against its malformed budget; one outside its hand, a voice line among them, or past its
limit (`SPECTATOR_EMOTE_COOLDOWN_MS`, `SPECTATOR_EMOTE_WINDOW_MS`, `SPECTATOR_EMOTE_WINDOW_MAX`, by the engine's
`emote_gate_within`, kept per account for the actor's life; R2990002) is dropped silently. One let through goes
out at once as `spectatorEmote {watcher, emote}`, `watcher` the sender's `name#tag`, to each person's own
`/ws/match` or `/ws/duos` socket and every other watcher, never back to the sender, and to none that blocks it or
is blocked by it, one store read per emote off the actor's lock (`social::watch::send_spectator_emote`,
R2990003). It is never queued: no `reduce`, log, hash, record, telemetry, card that hears emotes (R1127) or bot
persona (R645) sees it.

### The social socket (§9.4, §9.5)

Each signed-in tab holds one socket at `/ws/social` (`social::live`, R3214000), over which the server tells it
what changed instead of the tab polling `GET /api/social` every `SOCIAL_POLL_MS` and an open conversation every
`CHAT_POLL_MS`; the tab polls only while it is down, and older tabs poll as before. It signs in as `/ws/match`
does (the subprotocol, R1379000; one request against the account's budget, 4429 past it, R2478000; §9.4's gate,
4403), with every refusal one `error forbidden` frame and a close. It is sent ten frames, each only what its own
account may read:

- `social {incoming, outgoing, unread, dailyWaiting, notificationsUnread, rush}`: exactly what that account's `GET
  /api/social` answers (`reads::social_snapshot`; `dailyWaiting` is how many daily games wait on its move, #3727,
  `notificationsUnread` how many of its feed's rows are unread, R4039000), first as it opens, then after each
  change to its challenges, unread counts, daily games, feed or Rush battle, a lapse among them (told again by
  the sweep that deletes the challenge, and a friend battle's settling past its grace, R9756000), and in
  answer to a `hello`;
- `chat {friendId}`: a message between it and that friend was sent, either way; no body rides it, and the tab
  reads the conversation itself;
- `friends`: its friends list changed; the tab reads `GET /api/friends` itself. A friend's status is not pushed:
  the list keeps its own `FRIENDS_POLL_MS` read on the screens that show it.
- `lobby {code}`: a private lobby it is in, or was just in, changed (a seat filled or freed, a pick, a Ready, a
  setting, the Start, the lobby closed; R3730000); the tab reads `GET /api/lobbies/:code` itself;
- `lobbyInvite {code, format, from}`: a friend invites it into their lobby's empty seat (R3730005), a toast; the
  feed keeps a `lobbyInvite` row of it too;
- `battlegroundsLobby {code}`: the Battlegrounds lobby it is in, or was just in, changed, started or is open again
  after its game (R9258000, R9258003); the tab reads `GET /api/battlegrounds/lobbies/:code` itself;
- `battlegroundsInvite {code, from}`: a friend invites it into one (R9258000), a toast that no feed keeps;
- `lobbyInviteGone {code}`: a lobby whose invite the account holds closed or started (R5476000), so the tab
  drops the invite's toast, bell and inbox row;
- `notificationGone {kind, subject}`: a `friendRequest` or `dailyChallenge` its sender canceled (R5535000), or a `replayShared` its sharer took back (R5604000), so
  the tab drops a held toast of that kind and subject; a `social` frame follows it;
- `notification {notification}`: a row of its notification feed, as `GET /api/notifications` lists it, as it is
  written (R4039000), with a `social` frame after it.

The pushes, each after its handler's commit and only on success: a challenge made (both, and both again when it
lapses, `CHALLENGE_TTL_MS` later), declined or canceled (both; a bot token's challenge its friend's refused join
closes among them, R9208000), and accepted (both, once the room's game or
series has started, so the challenger's follow finds it); a message sent (`chat` to both, `social` to its
recipient) and a read that marked one (`social` to the reader alone); a friend request made, accepted, declined
or canceled (`friends` to both); a friendship ended (`friends` and `social` to both); a block (`friends` to the
blocker, and to the blocked with a `social` to both only when the block ended a friendship, a request or a
challenge between them, so a blocked stranger is told nothing) and an unblock (`friends` to the blocker); a feed
row written (`notification` and `social` to its recipient) and a read of the feed marked (`social` to the reader);
a lobby closed or its game started (`lobbyInviteGone` and a new-count `social` to every invited friend who is
not a member, R5476000); a friend request or a daily challenge its sender canceled (`notificationGone` and then
a new-count `social` to its recipient, R5535000), and a replay share its sharer took back (the same two frames,
R5604000); a Rush battle made (`social` to each player), a player's run of one ended by their answer (`social`
to them alone) and its deadline and grace passed (`social` to each player, R8359002). An account with no social socket costs no read; a read that
fails is logged as `social.live.read_failed` and dropped.

R9530000: no request waits for a `social` frame. `push_social` notes which accounts with a socket open are owed
one and returns, and at most `SOCIAL_READS_AT_ONCE` (4) tasks read and send them behind the answer. An account
waiting is not noted twice; one noted while it is being read is read once more, the overtaken frame unsent, so
the last frame pushed holds the newest state. The other frames are sent where the change is made, so before the
`social` frame that follows them. A test that reads an account's frames waits for `app.social.live.idle()`.

The socket takes one frame, `{type: "hello"}`, answered with a `social` frame at most once a
`WATCH_HELLO_INTERVAL_MS`, so the tab's wake probe (R1441) hears a live socket; anything else is answered
`error malformed`, and past `MALFORMED_FRAMES_PER_WINDOW` of them it is closed with 1008 (R835002). Every
`SOCIAL_SESSION_CHECK_SECONDS` (an R194 window, `AUTH_SESSION_LIVE_CACHE_SECONDS`) the server checks again what
the upgrade checked, without counting a request: a token the auth no longer verifies (a session the provider
ended, R194) or a profile gone is closed with 4401 "sign in first", an account banned meanwhile with 4403 and the
gate's words. An account holds at most `SOCIAL_SOCKETS_PER_ACCOUNT` social sockets (the next is refused with
4403 "too many open tabs"), and an address's social sockets are counted apart from its match, co-op and watch
sockets, to the same limits (R9577000, WebSocket surface), so idle tabs never take a game's socket's room.

## Card statistics (§9.11, R376–R378, R1044000, R1044001, R1994000)

```
target/release/jackioh-server stats-cards                                   # live games of every mode and patch, their human seats
target/release/jackioh-server stats-cards --mode=random --patch=v0.2.5 --pilot=human
target/release/jackioh-server stats-cards --card=core-002 --json
cargo jackioh stats --patch v0.2.5 --out v0.2.5-dev.jsonl                   # a pre-release AI run
target/release/jackioh-server stats-import v0.2.5-dev.jsonl                 # loaded; refused whole unless every line is a dev record
target/release/jackioh-server stats-import --totals-only v0.2.5-dev.jsonl   # the same file as counts alone: no row per game, the file claimed once (R1976000)
target/release/jackioh-server stats-import --totals-only --batch-name gather-day:2026-11-29:v0.2.5 day.jsonl   # claimed by the name, not the file; a day a version (R5363000, R5335000)
target/release/jackioh-server stats-import --totals-only --batch-name gather-day:2026-11-29:v0.2.5 --newest-major-only day.jsonl   # staging's: leaves out a version shipped before the newest major (R6008000)
target/release/jackioh-server stats-cards --source=dev --patch=v0.2.5       # read beside the same patch's live games
target/release/jackioh-server stats-export --out=live.jsonl                 # the records still held in full, a line each, in id order
target/release/jackioh-server stats-export --claims --out=claims.jsonl      # how practice claims ended, per UTC day and outcome (#2884)
cargo jackioh stats report live.jsonl --json                                # the same figures with no database
target/release/jackioh-server stats-cards --window > window.json            # every card over its own window, off the totals (R1367000)
target/release/jackioh-server stats-cards --versions                         # every deck card's play versions with their figures, as GET /api/stats/versions sends them; --json writes the table (R4675001)
target/release/jackioh-server stats-cards --versions --past-lines --json    # the play versions of the two major lines before the newest, cut to them, tokens' too: what `cargo jackioh winrates --top` ranks (R9533000)
DATABASE_URL=… target/release/jackioh-server stats-seed --dir stats/   # a database's development totals, written to a new statistics directory (R8150001)
target/release/jackioh-server stats-fold --dir stats/ --batch-name gather-day:2026-12-17:v0.8.8 day.jsonl   # stats-import --totals-only into the directory (R8150002)
DEV_TOTALS_URL=stats/ target/release/jackioh-server stats-cards --source=dev # the development games read from the directory, the live ones from the database (R8150003)
```

### The development lanes' statistics files (R8150000–R8150005, #8150)

The databases move to AWS Amplify, billed while awake (#8149), so gather's games leave them. A site's
development totals are a directory of gzipped JSON parts (`db::stats_files`, R8150000): `index.json` (the
format, the generation, the batches folded, every records key's records and game totals), `stamp.json` (the
format and generation alone), and each version's `cards/`, `drills/` and, for a version the database had
rolled up, `thin/` parts, with the roll-ups in `rollups.<n>.json.gz`; no part passes `STATS_FILE_PART_BYTES`
(48 MiB) before gzip, so each is a Cloudflare static asset. `stats-seed` begins a site's directory from its
database's development rows as the tables hold them, once (R8150001); `stats-fold` folds a day into it as
`stats-import --totals-only` folds one into a database, rewriting only the versions the day played (R8150002).
Each site's directory is the one commit of `_stats-<site>`, which gather's filing folds into and its deploy
serves at `/stats/dev/` (R8150004). With `DEV_TOTALS_URL` naming it, every totals read
(`db::stats_files::TotalsSource`) reads the development games from the files a version at a time and the
live ones from the database, and adds the two: no key holds both, so every route answers as one database
holding both would (R8150003). Each part is parsed as the read keeps it: the cards it files nowhere are
skipped, and the Cards tab's parts and the drills are dropped when it reads neither (R8340003). The kept answers' generation is then the database's plus the files'. Both sites read
theirs since 2026-12-19, and migration 0122 deleted every development row and batch the databases held
(R8150005), so a server with no `DEV_TOTALS_URL` reads live games alone. Over HTTP, a file not read whole
within `STATS_FILE_TIMEOUT_SECONDS` fails that read, so a site gone quiet cannot hold the readers who wait on it.

Every figure, `stats-cards`, `balance-watch`, the public routes and the ladder bots' decks, reads the
totals each record is folded into as it is written (migration 0041: `record_totals`, `card_totals`,
`decklist_totals`; `Tx::stats_totals_load`, `Tx::stats_decklists`), by the engine's `StatsTotals`, the
counting a record file is read with, so a report is what the records gave. A card's tallies are
`card_tallies`' integer columns (migration 0106, R5366000), which a fold adds its counts to in one upsert and
reads none of back; `card_totals` keeps the drill-down's turn and co-played counts, which a fold still reads,
adds to and writes back. Once a version falls before the run of the patches anyone may read and the window before them, the retention loop
rolls its card rows up (`Tx::stats_totals_roll_up`, migration 0107, R5368000): each into one `card_rollups` row
per play version, filed under its first version, and into a `card_thin_tallies` row of its breakdowns, and then
deletes them. `Tx::stats_totals_load` reads `card_tallies` as one stream, each row's columns
straight into its `CardStats` as it arrives (and, with `drills`, `card_totals`' counts of the same key beside
them), and the parts most cards leave empty (their swing tallies, choices and faces' drills) are the engine's `Sparse`,
one pointer while empty: every patch's totals, which the public routes keep (`kept_snapshot`), came to
329,000 rows on staging by 2026-11-25, and read whole with those parts inline they outgrew the game
server's 1 GiB, which was killed loading them. A read a patch at a time instead took minutes there,
past the client's `API_REQUEST_TIMEOUT_SECONDS`, since each patch's rows lie scattered through the
table. So the read files each row as it arrives (`StatsTotalsQuery::cards`, R4965000). Kept as filed, the public
run (`api::stats::snapshot_filing`) still outgrew production's 4 GiB by 2026-12-16 (#7748), so the snapshot
reads the records first and folds each card's totals into its window at the build and the one before, and
while both are short of R654's gate each earlier one, back to the start of the window every card shared before
the current one, where the search for a card short of games ends (R9151000, R9292000), each under its first
version (`api::stats::window_folds`, `CardRows::Folds`, R7748000), and drops the rest; any other patch reads
its own windows folded the same way when asked (its own window alone for a live or
development read, which never falls back, and a live one takes no card total off the statistics files,
R8340004), and the play rates keep one
total per card and key. Only the play versions' table and the Hall of Fame read every version's rows, each
deck card's held as one total per play version cut at the newest major alone (R8714000), and only
when asked (R5174000, R7748000). That snapshot keeps the cards with play versions alone (`CardFolds::plays`),
dropping the created tokens' rows that are most of the table, in a cell of its own beside the build's,
kept on its own time, and never cut for the cards (R8340000), and reads the choices and made cards' turns only the
Cards tab reads null (`CardRows::reads_cards_tab_parts`, R8340001); each table it builds sums one shipped version's figures at a time (R8340002), and the statistics files' parts are parsed only for what it keeps (R8340003). Each other patch's window is kept beside the snapshot with each card's
Decisiveness worked out when it is cut and its turn rows let go, and those windows weigh at most
`CARD_STATS_KEPT_WINDOWS_BYTES` together, by their JSON's bytes; past it the one kept longest ago goes, to be
cut again when next read (R8053000). After each load of the totals the server hands what it let go back to
the system (glibc's `malloc_trim`, `api::stats::give_back`), which glibc otherwise keeps: a staging server
held 827 MiB for two hours after a few patches' loads (#8053). The snapshot every other figure reads, the win-rate snapshot each match starts with among them,
names its patches (`CardRows::patches`) and reads their rows alone, through the primary key, since the
gather lane files a version's worth of rows into both databases for every version main ships. Each read of the
totals builds its `where` from the filters it was given, a statement per shape (`StatsFilters`, R5369000). `stats-import` writes and
folds `STATS_FOLD_BATCH_RECORDS` (500) records to a transaction. A record written before migration
0041 is not folded until the retention loop folds it at boot (R1044000). Once
folded, a record's detail is emptied `GAME_RECORD_RAW_RETENTION_DAYS` (7) after it was written by the
retention purge; its row and id stay, so the same game is never written or counted again (R1044001).
`stats-import --totals-only` files a development run's file as counts alone (R1976000): the same
checks, then one transaction folds every record into the totals and writes no row of `game_records`,
and claims the file in `game_record_batches` (migration 0060) by the SHA-256 of its contents with how
many it folded. The same file imported again folds nothing, and a record whose id `game_records`
holds, or that the file repeats, is left out; the games themselves are read off the file, which the
gather workflow keeps as its runs' artifacts. Each record folded also folds its
whole game under its `record_totals` key into `game_totals` (migration 0063), read and added to in
Rust as a card row is, so the game figures `GET /api/stats/games` and `stats report --games` read
outlive the purge; a record folded before 0063 counts in `record_totals` alone, with no back-fill
(R1994000). A finished match whose record failed to write after its result is filed again by the retention loop, each pass for a day after it ended (`GAME_RECORD_REFILE_WINDOW_SECONDS`) and once more before the purge takes its log, naming no build (R1596000).
Records track the face each card was played on, and `playedRadiant` and `playedNormal` split the played
decks into those that played the card Radiant at least once and those that never did (R1147000).
Records written since R5054000 also list the dealt cards each seat held Radiant in its hand
(`heldRadiant`), and `seenRadiant` and `seenNormal` split the seen decks the same way, played or not:
the Face control's Normal and Radiant read those, so a win-more card's plays are not its whole face. A
total folded before them reads empty on a face, with no back-fill.
A Created card (R943: a token, a generated or copied card, a transform's result, The Coin) is no deck
card: a record lists each seat's Created cards apart, those it made and used and those it made and never
used, and its figures (`createdPlayed`, `createdNotPlayed` and the used ones split by face) ride in the
card's row beside the deck's (since R5366000 `card_tallies`' `created_*` columns), so a record written
before them adds none, with no back-fill. `stats-cards` prints them as a second table after
the deck's, `--json` as `created`, `--card` filtering both, and `GET /api/stats/cards` answers them as
`created` (R2089000), each row only its games, an adjusted win rate, its range and a tier (R4083000), read
against the other Created cards (`created_field`, answered as `tiers.created`), or against the average deck for The Coin, Glitch and
the Dormant Starship, which a rule makes (R4082000).
Each play also records what was chosen for it (its Choose One options, X and Embiggen, R4672000) and what it
rolled (R4707000), each Created card the card whose effect made it (R4672001) and each Discover-like choice what
it offered and picked (R4672002); the totals keep each card's `variants`, `outputs`, `offers` and `rolled`
(R4707001) in the same row (since R5366000 `card_tallies.choices`),
a seat once a game by face, with no back-fill (R4672003). `stats-cards --card=<id>` prints its variants and
outputs tables after its other tables, and `--json` writes them as `choices`; no public route reads them yet.

The public answers `/stats` reads first are kept in the database (R5364000, migration 0105), so a server that
boots, after a deploy or a wake from its sleep, answers them without loading the snapshot. Each fold into the
totals (`stats_totals_add`: a record's write, a development batch, `stats-import`, the retention loop's fold) bumps the one
row of `stats_totals_generation` as its last statement, in its own transaction; a fold of nothing bumps
nothing. Each load of the snapshot reads that generation before any totals and, at its end, writes the answers
it built to `stats_answers` in one transaction (`Tx::stats_answers_put`), keyed by route and query: the Cards
tab's and the game figures' at `?mode=all` (`cards?mode=all&face=all`, `games?mode=all`), built by the routes'
own builders off the window the load cut, and, when the load folds the older play versions in, the Versions
tab's two tables (`versions?mode=all&scope=all`, `versions?mode=all&scope=major`); the play rates' load writes
`play-rates`. Each row holds the bytes the route sends, the generation, the catalog version and build, and
when. A read of one of those answers by anyone but a dev account, while the server holds none of the figures
it is cut from, answers the row kept under its catalog version at once (`Tx::stats_answers_get`); when the
generation moved or the build changed since, it also starts one refresh beside it, whose load writes the row
again. With no row it waits for a load, as before. A load that replaces a snapshot past its time and reads the
generation the held snapshot's own load read reads no totals: it keeps that snapshot's figures from then and
writes no answers, theirs standing (R7809000, `stats.snapshot.renewed`); Fetch live never renews, and
`cutover.yml`'s dev-stats step bumps the generation with the rows it replaces. A write or read that fails is logged
(`stats.answers.write_failed`, `stats.answers.read_failed`) and fails no answer. Fetch live drops every row
(`Tx::stats_answers_clear`). Each load also keeps the win-rate table a match's snapshot is cut from, under
`win-rates`, which no route answers: the bot pool's refresh (R3049002) reads that row alone
(`api::stats::kept_win_rates`) and never loads the snapshot, so a boot reads no card total for it. With no row
for the catalog it deals leaning on nothing, looks again every `BOT_POOL_WIN_RATES_RETRY_SECONDS` and deals
those bots again once a load has kept one (R6004000). A match start reads the same row
(`api::stats::match_win_rates`): the queue's sweep, a room join, a series game and `registry::prepare_match`
take the game's snapshot (R3049000) from it and never from the snapshot of the statistics, so no match start
loads a card total or waits on a load; with no row for the catalog the game starts on the empty table
(R6004001). So nothing but a statistics read (`/stats`, a deploy's `check-stats`) and Fetch live loads the
snapshot.

`stats-cards` takes `--source=live|dev|all` (live unless told otherwise), `--mode=bo1|bo3|random`,
`--patch=<version>`, `--pilot=human|ai|unified`, `--card=<id>` and `--json`. With no `--pilot` it
counts the human seats when it reads live data alone and every seat when it reads development data,
so a ladder bot's side is read only with `--pilot=ai` or `--pilot=unified`, or with `--source=all`,
which counts every seat of both sources unless a pilot is named (R1451).
The training box's gather lane (`training/README.md`, The gather lane) runs `cargo jackioh stats` without
end under its own series and loads each finished day with `stats-import`, so `stats-cards --source=dev
--patch=<version>` reads its games.

`stats-export` writes the records a `stats-cards` call with the same `--source`, `--mode` and `--patch` reads
whose detail is still held (the last `GAME_RECORD_RAW_RETENTION_DAYS`, R1044001), one `GameRecord` (R376)
per line in id order, to the file `--out=<file>` names (required, resolved against
the directory the command was started in, an existing file replaced). Every seat of every game is in the file,
so `--pilot` and `--card` are not its flags: they are the reader's. The file is what `cargo jackioh stats --out`
writes, so `cargo jackioh stats report` reads it, `analysis/` loads it and `stats-import` takes it when it holds
only development records (a live record is refused, R378). It reads
`DATABASE_URL` like `stats-cards`, writes nothing to the database, and holds live games unless `--source=dev`
or `--source=all` asks for a development run's (R378).

`stats-export --claims` writes migration 0078's practice claim counts instead (#2884): one
`{ day, outcome, count }` per line, oldest UTC day first, `outcome` `paid` or a refusal as the claim's answer
names it (`economy::practice::ClaimBucket`). It holds no account, seed or log, and takes no `--source`,
`--mode` or `--patch`. `expired` counts the claims that came after their seed lapsed
(`PRACTICE_SEED_TTL_SECONDS`, R1303001), so a change to that TTL has numbers behind it; `does_not_fold`
counts the logs that do not replay from their seed's setup, which is what a forged log answers (§9.8). To look one refusal up, each also logs `practice.claim.refused` with its seed and reason.

`balance-watch --patch=<version> [--source=live|all] [--file=<records.jsonl>]…` is the offline, advisory outlier watch whose
Markdown pastes into #699: per card it prints the in-deck win rate with its games, z-score against
50% and played delta, flagging too-strong and too-weak bands (`BALANCE_WATCH_Z_THRESHOLD`, 2.5, at
`BALANCE_WATCH_MIN_GAMES`, 40 games) and large played deltas (`BALANCE_WATCH_PLAYED_DELTA_THRESHOLD`,
15 points). Cards under `CARD_STATS_MIN_SAMPLE` games are listed as not enough games and never
flagged. Below `PUBLIC_STATS_MIN_LIVE_GAMES` live games the report says provisional; seat counting
matches the public endpoint (live records count human seats only, development runs every seat,
R1451). It reads `DATABASE_URL` or, with `--file` (repeatable), those record files (what `stats-export` and
`cargo jackioh stats --out` write, the gather lane's `~/training-out/gather/*.jsonl`), so the played delta, the
detector for a card the AI cannot use, runs over a development corpus with no database. The files are resolved
as `stats-import` resolves its file, filtered to the patch and source the query names, one record per id, so it
prints the database path's report; a file it cannot read, or a line that is not a record, is an error naming
the file and line. It changes no card and files nothing.

```
target/release/jackioh-server balance-watch --patch=v0.3.6
target/release/jackioh-server balance-watch --patch=v0.3.6 --file=2026-10-13.jsonl --file=2026-10-14.jsonl
```

## Play telemetry (§9.11, R1442)

```
target/release/jackioh-server timing-fit        # human think times and habits fitted, rows to paste into config
```

Once a live match's result commits, the actor writes how it was played in one transaction
(`actor::telemetry`): `action_timings` (each person's move, and each bot token's marked `ai`, R8803000, its think time from the push that made
it the seat's move, the clock left, the rank bucket), `emote_events` and `match_signals` (concedes,
draws, rematches and timeouts), each keyed by match and seat with no profile id and no client grant
(migration 0029). A failure is logged as `telemetry.write_failed` and the result stands.

`timing-fit` groups the human moves (`pilot = 'ai'` left out) by rank bucket, action kind
and first move of the turn, fits each bucket of at least `TIMING_FIT_MIN_SAMPLES` with a log-normal
and prints one `ThinkTimeFit` row per bucket (with its moves' mean `ln(legal_count)`), to paste by
hand into `config.rs`'s `THINK_TIME_FITS`, as `cargo jackioh sweep` prints its rows. It then prints
the ladder bots' other rows (R639000), from people's timings, emotes and signals beside their
matches' results (`play_telemetry_emotes`, `play_telemetry_outcomes`): the complexity slope and the
lethal shift a think time grows by, the concession, draw-answer, timeout and rematch rates, the two
emote delay windows and the persona weights, each a `pub const` to paste over the row of its name,
or a comment keeping the hand-set prior when fewer than `TIMING_FIT_MIN_SAMPLES` observations back
it. Neither takes an option.

## A match its log does not reproduce

A match is its `(seed, decks, boards, log)` (§9.3), and the server checks that in five places: a
1v1 rebuild (`actor::registry`), a co-op rebuild (`duos::registry`), a daily game's load
(`daily::games`, filed as `FoundIn::DailyRebuild`, R8433002; a finished game's only logs
`daily.fold.finished`, R8481000), the reaper's recovery fold
(`api::results`) and the fold of a finished match for its game record (`api::game_records`; a match
that started on an earlier catalog version only logs `game.record.rules_changed`, R9985000). When a
fold refuses an action the log holds, the match goes on as before (a rebuild keeps the state it
folded to, or a 1v1 rebuild and a daily load the checkpoint as played when one of another rules
build passes every other check, R8433000; a finished match keeps the result it recorded), and `bug_reports.rs` logs it as the
alert `bug.found` and, with `CREATE_ISSUES_TOKEN` set, files one GitHub issue for the night bot
per failure signature (`bug_reports::Signature`: where it was found, the build, the catalog and
the first refused action's type), titled `Patch: match <first id> … (<signature>)` and
labeled `BUG_REPORT_LABELS` (`patch`, `bot:build`, `difficulty:hard`, `priority:high`). A later
match with the signature is added to that issue's body, once per match per process, up to
`BUG_REPORT_LISTED_MATCHES`; a process opens at most `BUG_REPORTS_PER_WINDOW` issues in
`BUG_REPORT_WINDOW_MS`, and none when an issue whose title holds the signature exists already
(its later matches are only logged). The repository is public and the match may still be live,
so the issue names each match, the build, the catalog and each refused row's seq, seat and action
type, and never a refusal's text, a card or an instance id.

A live action whose `reduce` panics (R1253000) is filed the same way, as `FoundIn::Live`
(`FoundIn::DuosLive` in co-op): the issue names the match, the seq the action would have taken, its
seat and its type, never the panic's message, which only the server's log line `match.action.panicked`
(`duos.action.panicked`) holds.

The night bot takes `bot:build` only from an account at level 2 or more in `.harness/trust.txt` or
a collaborator (bot/README.md, Who may do what), so the token is made on such an account: a
fine-grained personal access token for this repository with Issues read and write, set on each
Worker as the secret `CREATE_ISSUES_TOKEN` (`wrangler secret put`, apps/edge/README.md). At boot
the server asks GitHub to open an issue with no title, which GitHub refuses as unprocessable when the token may open issues and as forbidden when it
may not, so nothing is filed. A success is logged as `bug.reports.ready` and a refusal as the alert
`bug.reports.refused` with GitHub's message; an unreachable GitHub is logged as
`bug.reports.unreachable`. Nothing else reports the token's health: `GET /api/catalog` sends only
`x-deployed-commit`, so a public answer never says whether the token works.

To read a reported match, export it (the file holds both hands and the whole log, so it stays out of the
issue and goes to your terminal or a file; it reads `DATABASE_URL` as `stats-export` does):

```
target/release/jackioh-server match-export <match id> --out=match.json
target/release/jackioh-server match-export <match id> | cargo jackioh replay
```

`match-export` writes the match as the server folds it (`actor::registry::stored_fold_args`, the one
function the rebuild, a replay, the reaper and a daily game build their fold from): the seed, the decks,
the boards, the log, the All Random deal its mode names (R258, R433) and the win-rate snapshot its row
kept (R3049000), plus its `catalogVersion` and its `finalHash`. A setup field added later reaches the
export with the fold, so nothing is typed by hand. `cargo jackioh replay < match.json` prints the hash
(equal to `finalHash` for a finished match) and every refused action with its reason, and `cargo jackioh
think --file match.json --at K` shows the position after K actions. An id found in neither
`matches` nor `duos_matches`, and a finished match whose log the retention purge took (R1285000), exit 1
and name the id. A live actor that folded a log out of order rewinds its match, as the text-ordered read of
`match_actions` did before `store::contract`'s `reads_a_log_of_ten_or_more_actions_back_in_seq_order`.

The file keeps the catalog version the match was played on (`catalogVersion`), and `replay` and `think`
fold it under that version's catalog (R767000); a version this build neither is nor carries exits 1 as
`earlier_patch`, so fold it with a build of that version. Without the key, the match folds under this
build's catalog, not the one it was played on. A co-op match (`(co-op)` in the title) is exported by the
same command from `duos_matches` as `{options, log}`, its catalog version inside `options`, and
`cargo jackioh replay` prints its `duos_hash` and `refusedAt`, the index of the log action its fold refused.

## Alerts

An alert is an error log line marked `alert = true`: `api::http::log_alert`'s (`api.rejections.unusual`,
`match.rejections.unusual`, `bot.disabled` (a bot token's review strike, R7860018), `ranked.profile_missing`, `game_records.fold_poison`, `bug.found`,
`bug.reports.refused`, `api.route.failing`, and `client.error`, a crash in a player's browser sent to `POST /api/client-errors`, #3619) and `loops.rs`'s (`loop.crashed`, `loop.returned`, and a sweep step's `<step>.failing`). `alerts.rs` (#3595) tells people
of each, from a tracing layer beside the JSON log, at most once an hour per event in a process
(`ALERT_WINDOW_MS`; the rest are logged as `alert.held`, and the next notice says how many). `alerts::meaning`
explains each event in its issue and its email, and `alerts.rs`'s test `every_alert_the_server_raises_says_what_it_means`
scans the server's source for each `FailingStreak::new` step, `log_alert` event and `alert = true` line and
fails on one that has no text:

- **A GitHub issue**, with `CREATE_ISSUES_TOKEN`, titled `Patch: alert <event> on <site>` (the site being the
  first of `PUBLIC_ORIGINS`) and labelled `ALERT_ISSUE_LABELS` (`architecture`, `human`: triage assigns both
  people). The repository is public, so it names the event, the site, the build and the time, never the
  alert's data: a profile id is an account secret ID and a rate limit's key a player's address. While the
  event's issue is open, its next notice comments there; close it once handled, and the next opens another.
  The event's issue is one the token's own account opened: the notice asks GitHub whose the token is
  (`GET /user`), searches with that login as `author:` and checks it on each answer, so another account's
  open issue with the same title is passed by and the notice opens its own and emails. A `GET /user` that
  fails is a GitHub failure (an email, no issue). The labels are not matched: GitHub drops them silently
  when the token's account lacks push access, and a person may take them off.
  `bug.found` gets none, since its report has its own ([above](#a-match-its-log-does-not-reproduce)).
- **An email** through Resend to `ALERT_EMAILS`, with `ALERT_RESEND_API_KEY`, holding every field of the
  line. It goes with each new issue, and with each notice no issue carries (no token, GitHub failing,
  `bug.found`); a comment on an open issue sends none. Resend's free plan sends 100 a day, the sign-in
  mail's included (docs/deploy-cloudflare.md section 8), so a process sends at most `ALERT_EMAILS_PER_DAY` a
  day, and each email carries an `Idempotency-Key` (`alerts::email_key`) that Resend keeps a day: one email
  per new issue, or else one per event and site a day, however often the container restarts.

Either alone works. The boot logs `alerts.ready` (`issues`, and how many addresses) or `alerts.off`; a notice
that fails logs `alert.issue.failed` or `alert.email.failed`, never another alert. The end-to-end server tells
nobody. A server that cannot boot cannot tell anyone, nor can one the Worker cannot reach, so the Worker raises
`server.unreachable` itself, with the same issue and email (`apps/edge/README.md`, #3618).

A sweep that keeps failing (#3770). Each sweep catches its own failure and tries again on the next pass, so
a step that failed on every pass was a warning an hour or a few seconds apart and nobody told. `loops.rs`'s
`FailingStreak`, one per step and fed each pass's result, raises one alert, `<step>.failing`, once the step
has failed on at least `LOOP_FAILING_ALERT_PASSES` passes in a row over at least `LOOP_FAILING_ALERT_MS`
(both must hold, so the 3 s matchmaker alerts after five minutes and the hourly purge on its third failed
pass), with the failure's text in the line's `message` (the issue shows only the event name, the email every
field); `ALERT_WINDOW_MS` then holds the event to one notice an hour. The steps are `matchmaker`,
`matches.reaper`, `matches.open_reaper`, `seats.reconcile`, `series.sweeper`, `duos.sweeper`, `battlegrounds.sweeper`, `battlegrounds.queue` (both Battlegrounds queues, on the matchmaker's beat), `challenges.sweeper`, `daily.sweeper`, `admin.daily`, `bots.pool` and the retention
purge's sixteen, `game_records.fold`, `game_records.refile`, `stats.roll_up`, `retention.purge`, `shares.purge`, `tickets.purge`, `bots.purge`, `chat.purge`, `duos.logs.purge`, `puzzles.logs.purge`, `battlegrounds.purge`, `device_accounts.purge`,
`idempotency.sweep`, `lobbies.sweep`, `practice.sweep` and `practice.prune`. Each step's text in `alerts::meaning` names its job and what
players notice while it fails (for the matchmaker, that nobody who queues gets a game), and says that the
email's `message` field holds the error. A reaper pass in which any match would not reap counts as failed,
so one wedged match is reported while the others reap; a co-op pass in which any match would not end
(`duos::sweep` answers the ids, #3826) counts as failed too, and the open-room reap (R1450) is a step of its
own. The first good pass after an alert logs
`<step>.recovered` at info, and a later streak alerts again. A step that fails only now and then raises
nothing, and the per-match and per-series warnings stay as they were. The count lives in the loop's future,
so a restart of the loop or the process starts it afresh.

A route that keeps failing (#3826). An internal error answers "something went wrong" and wrote a
`handler.threw` warning per request, so a route broken for every player (opening packs, joining the queue,
after a bad migration) told nobody. `api::http::RouteHealth`, one per `App`, holds one run per `(method,
pattern)`: the route's own pattern, never the request's path, so ids cannot grow the map, and `GET` and `PUT`
of one pattern are two routes. The five socket upgrades (`/ws/match`, `/ws/watch`, `/ws/social`, `/ws/duos`, `/ws/battlegrounds`)
have one each, under the method `WS`. An internal error is a failure and any other answer, a 4xx refusal
included, ends the run; a route that matches no request counts for nothing. Once a run has at least
`ROUTE_FAILING_ALERT_COUNT` internal errors over at least `ROUTE_FAILING_ALERT_MS` (both must hold), it
raises one alert, `api.route.failing`, with `method`, `pattern`, `failures`, `failingForMs` and `message` in
the line's `data`, which reaches only the email (the issue shows the event name, never the pattern or an
id); the route's next good answer logs `api.route.recovered` at info and drops its run, and a later run
alerts again. All routes share one event name, so two broken routes in an hour are one notice, whose email
names the pattern it was raised for. The count is in memory, per process, as the sweeps' is.

## The dashboard's figures by day (R6026000)

The dev dashboard's Statistics tab (#6026) reads one row a UTC day of `public.admin_daily` (migration 0111):
that day's games (by mode and by who sat), players (active, new, and the cohorts of
`ADMIN_DAILY_COHORT_DAYS`), times (game length, queue wait and turn time, each a count, a median and a
high), practice claims, finished runs and the economy without dev rows, counts alone, naming no player.
`admin::daily`'s loop, `admin.daily`, rebuilds today's and yesterday's rows (`ADMIN_DAILY_OPEN_DAYS`) at
boot and then every `ADMIN_DAILY_BUILD_INTERVAL_SECONDS`: the server sleeps when idle, so the boot is what
finishes yesterday's row on a quiet day, and the Worker's daily `/readyz` wake brings one every day. No pass
rebuilds an older built day, so its row is final; a dev rebuilds one by hand (`POST /api/admin/stats/daily/rebuild`).
After its first window pass that worked, a boot also builds the older days back to `ADMIN_DAILY_DAYS_MAX` that
hold no figures (a day the window skipped, or one with only peaks), newest first, at most
`ADMIN_DAILY_BACKFILL_MAX`, with no peaks (`backfill_pass`); the hourly pass stays windowed.
A build reads each source once through an index that leads with its time column (`*_SQL`, each looked up
row by row through a scalar subquery rather than a join a planner may hash; `tests/store/admin_daily_plans.rs`
plans each), counts in `figures_of` for both stores alike, and merges its groups into the stored object, so a
group it does not build is kept.
R8984000: a seat a bot token drove (`matches.loadouts`) is a bot's: its owner is not active or a cohort's player
for it, and a token's queue ticket (`queue_ticket_terms`) is no person's wait. Days already built stay.

The same loop samples every `ADMIN_PEAKS_SAMPLE_MINUTES` (R6081000, `admin::peaks`) what the Live tab reads:
people online, live games (finished ones left out), open sockets and each queue's depth and longest wait. A
sample only reads; memory keeps each figure's peak on the UTC day and when it was reached, and each pass, and
the drain before `db.close`, stores them as the row's `peaks` group with the minutes sampled, the larger of
stored and held, so a restart never lowers a stored peak. A day with zero sampled minutes is one the server
slept through. A rebuild by hand keeps the stored peaks.

## Daily games (§9.13, #3727)

A daily game is a 1v1 game of Best of 1 or All Random with 1, 3, 7 or 14 days per move
(`DAILY_TIME_PER_MOVE_DAYS`), played over the routes [above](#http-surface). Nothing of it stays in memory:
it is its `matches` row (unranked, its catalog version frozen, R3727005), its `match_actions` log, a
`match_checkpoints` row stored after every action it logs while it runs (R8433001; resumed across a change
of rules when the whole log's fold refuses a row, `daily.checkpoint.resumed`, R8433000), and a `daily_games` row holding its clock
(`jackioh_shared::host::daily::DailyClock`: who holds the move and until when) and a board summary for the
list. Each request loads and folds the game (`daily::games::load`, as a rebuild folds), and an action is
reduced and then appended, with the clock and the checkpoint after it, in one transaction (R8852000), the next `seq` the log's own key, so of two
requests at once one lands and the other is `stale`. It never has a match actor: `Registry::rebuild` refuses
a daily id, `app.live_matches()` and both stores' `matches_live` and `matches_past_ceiling` leave daily games
out of a restart's recovery and the reaper's ceiling,
and its start takes no seat of the ledger and sets no in-match flag (R3727004), so its result clears no live
game's flag and cancels no live queue ticket.

**Deadlines.** Who holds the move and its deadline are `jackioh_shared`'s, pure: the player whose turn it
is, the player a prompt waits on with a fresh window (R3727001), both seats at the mulligan (R3727002), and
the other player while a draw offer stands (R3727006). A move past its deadline loses for its holder
(R3727000): `daily::games::settle` logs the server's own `disconnectExpired` under the nonce
`srv-daily-<seq>` and records the result. Every read settles a game first, and the sweep settles every game
due: `daily::notify::sweep`, every `DAILY_SWEEP_MINUTES` while the server is awake (`daily.sweeper`) and
on the Worker's hourly cron (`POST /daily-sweep`) while it sleeps, one at a time (`DailyState::begin_sweep`:
one that lands while another runs does nothing). The sweep also deletes every invite past its `expires_at`,
whatever became of it; the game it started stays (R4390000). A game over whose result's write failed (its match still
`live`) is due too, so the sweep writes it; a Glitch's void (R679) goes through `results::void_match`. A
game is written in the transaction that accepts its challenge, so a start that fails leaves the challenge
open; a seek's claim and its game commit together, so a start that fails or is cut off leaves the waiting seek open (R5440000).
R3727004's cap is read once before the choice is frozen, for a quick `daily_full`, and again in the
transaction that writes the challenge, the seek or the game, under the account's daily lock
(`Tx::daily_lock_account`: a transaction-level advisory lock in Postgres; the fake runs one transaction at a
time), so of requests at once only those that fit are written (#3842). A seek's opening transaction takes
the mode and time's seeks lock (`Tx::daily_lock_seeks`, after the account's lock) across its recount and
its peek, so two fitting seeks at once open in turn and never both wait (R9592000).

**What a request costs.** A read is one transaction for the game and what the answer shows beside it
(`daily::games::read_stored`: the opponent's profile, the caller's other games), and an action one more
(`daily::games::write`). What either tells (the feed's rows, the read marks, `social` frames) is queued for one
task behind the answer, in order (`daily::told`, `DAILY_TOLD_QUEUE` deep, R8852000); the shutdown drain waits for
it. An action sends a frame only to the accounts it changed the move for, or to both players when it ended the
game, besides those a row or a mark is for (R9531000), so a card played mid-turn queues no telling of its own and
no notifier decision. `tests/store/round_trips.rs` pins the round trips.

**Telling a player.** What to send is `jackioh_shared::notify::decide_notify`'s (a game newly waiting, and
once `DAILY_REMINDER_HOURS` before a deadline; an email at most every `DAILY_EMAIL_MIN_GAP_HOURS`, and none
to an account with the setting off or no address). The sweep decides for every player a game waits on; a move
decides for the account it passed to (`daily::games::passed`, R9531000), and a game's start for both players. A
move is answered first: `daily::notify::after_move` queues that account for
one task (`NotifyQueue`, `DAILY_NOTIFY_QUEUE` deep, a profile already waiting is not queued twice) that decides
for each in turn, so a slow mail or push service never holds a move; a profile the full queue refused, or the
server dropped at a stop, is decided for by the next sweep (#3856). An email goes through Resend under
`PLAYER_RESEND_API_KEY`, one per decision, listing every game waiting with a link to its board, with
`List-Unsubscribe` and `List-Unsubscribe-Post`; Resend's free plan's 100 a day is shared with the alerts and
the sign-in mail, so the player mail is held to `DAILY_PLAYER_EMAILS_PER_DAY` (50, half) a UTC day (#3843):
before each send `notify_one` takes one from migration 0092's `daily_email_days` (`Tx::daily_email_claim`, one
conditional upsert, so the sweep and the queue together, and a restart, never pass it) and gives it back when
the send fails (`daily_email_release`). Past it no email goes that day, logged once a day as
`daily.email.capped`, and the push still goes; nothing is marked sent, so the email goes the next day. A count
that does not answer is logged as `daily.email.claim_failed`: the push still goes, and the email at the next sweep.
`tests/sql/56_daily_email_days.sql` checks the table.
**The notification feed** (`notifications/`, R4039000, issue #4039) is the channel that is always on; email and
push are extras while their keys are set. Each event's handler, after its own commit, calls
`notifications::notify`, which writes its rows in a transaction of its own (a notice its own actor would get, or
one across a block either way, writes nothing), sends each unread row to its recipient's social sockets and logs a
failure as `notifications.write_failed` without failing the event. The kinds: `dailyMove` (a hold that began with
an action, `daily::games::apply`, and the waiting seeker of a paired seek), `dailyEnded` (both players, on time and
by concession included, a void excepted), `dailyChallenge`, `dailyAnswered` (accept and decline; a cancel tells
nobody), `friendRequest`, `friendAccepted` (an accept and a mutual request), `lobbyInvite`, `replayShared` and
`botStanding` (a bot token's change of standing, to its owner, R7860019). A new row of any kind but `botStanding`
replaces its recipient's unread row of the same kind, actor and subject (`Tx::notifications_add`), each
account keeps its newest `NOTIFICATIONS_KEEP`, and the sweep deletes rows older than `NOTIFICATIONS_KEEP_DAYS`
(`notifications_purge`). R4233000 (issue #4233): a row counts as seen once its owner opens or answers what it is
about. Reading a daily board (or acting there) marks that game's `dailyMove`/`dailyEnded` rows read, and the
accepted `dailyAnswered` row whose payload `matchId` is the game (R5638000), behind the
answer (`Tx::notifications_mark_game`, in `daily::told`); accepting or declining a daily challenge or a
friend request, entering a lobby and a friend's read of a shared replay each mark that subject's row read after
their own commit (`notifications::mark_subject`, which pushes the owner's social frame when it changed a row and
logs a failure as `notifications.mark_failed` without failing the act). The sender's own `dailyEnded` row is
written already read (`Notice::read`) but still listed. `Tx::notifications_unread` leaves out a `lobbyInvite`
whose lobby is gone, started or expired, the same test the page reads by, (R5535000) a `friendRequest` whose
request is gone and a `dailyChallenge` no longer open or lapsed, and (R5604000) a `replayShared` whose share is
no longer held — no `replay_shares` row with the row's subject as `match_id`, its actor as `sharer` and its owner
as `friend` — all in one statement; those rows stay listed, unread. Migration 0093 adds
`public.notifications`, the server's alone (RLS on, no policy, no grant), and `tests/sql/57_notifications.sql`
checks it.
A push goes to each of the account's subscriptions (`daily::webpush`: RFC 8291's aes128gcm and RFC 8292's
VAPID, with `ring`), and a subscription its push service answers 404, 410 or 403 is deleted (403 is what a
push service answers after the VAPID pair changes, #3844). A subscription is kept only at a browser's push
service (`webpush::is_push_service`, `PUSH_SERVICE_HOSTS`), and the push client follows no redirect, so no
player can aim the server's requests elsewhere. With a key unset its channel is off, and the end-to-end
server sends neither. A block or an unfriending cancels the open daily challenges between the two
(R3727007); a game already running goes on. `DELETE /api/account` settles the caller's overdue daily games
and is refused (409 `conflict`) while one still runs, since 0012's `matches_seats_filled_unless_over_check`
would refuse it in Postgres, and the in-memory store refuses it alike (R3727008). Once a game is over the delete
goes through and the game stays for the other player, the gone seat read as `""` (R4621000).

**What a push may carry** (R5725000, issue #5725). The P-256 in `daily/webpush.rs` is fixed by RFC 8291
(the browser's `p256dh` key and the ECDH) and RFC 8292 (ES256 for VAPID, the only signature the push
services accept); no Ed25519 or post-quantum Web Push exists, so it is never migrated. Whoever records the
link to a push service could read every push once P-256 falls, so a push carries only `title`, `body` and
`url` (`daily::notify::push_payload`), never a game's seed, state, hand or deck; `tests/api/daily.rs` pins
it.

## Ladder bots (§9.5, §9.12, R1453, R1454, R1451, R1452, R639000, R641000, R747000)

With `LADDER_BOTS=on`, a ranked ticket of any mode that has waited past its fallback time (15–40 s,
drawn from its id and a key the server keeps to itself) with no person inside its window is seated
against a ladder bot, which this process plays itself: in a match for Best of 1 and All Random, in a
series for Conquest. Off, no bot is seated and the pool is never sized; a bot already seated in a
series still makes its picks.

- `jackioh_shared::bots::fallback` is pure (its key, which the server keeps to itself, is `api/queue.rs`'s
  `FALLBACK_KEY`; the server's bots are hidden, so every ticket waits its fallback time, R3103000): which
  waiting ticket may have a bot (`fallback_due`) and which bot it gets (`choose_bot`: in the pool, on its schedule, in no match and a side of no
  series that is not over, not one of the player's last `BOT_RECENT_OPPONENTS`, for Best of 1
  holding decks and for Conquest a trio dealt for this catalog, the closest in rating, or for a
  visitor's Casual ticket the lowest rated, `choose_easiest_bot`, R10418001; for a
  player rated above every bot, only a grinder within `MAX_FAIR_GAP`, R1555000). The queue's sweep
  (`api/queue.rs`, `try_pair`) pairs every two people it can first, then claims a ticket and its bot in one statement (`tickets_claim_for_bot`,
  single-shot like a pair's claim) and starts the match, ranked as the ticket is, seated by the match seed's coin
  (`seat_coin_p1_first`, R1989000) like a pair, not the person always p1 (R1453); a start that fails lets both go. A Conquest ticket and its
  bot (R641000) are claimed and made a series in one transaction (`start_bot_series`:
  `tickets_claim_for_bot_series`, which puts the bot in no match, then `start_series`): between
  games the series is what holds the bot, so every bot claim checks, after it locks the bot, that
  it is a side of no series that is not over (`lock_free_bot` in `db/pg.rs`, a statement of its own
  so it reads what an earlier claim committed). The series' p1 is the coin's (R1989000), not always the person; the series is ranked and
  rated once as it ends, the bot's side as the bot it is (`plan_series_rating`). While the top bots
  grind (R1555000), a sweep that finds no ticket open at all then kicks off a ranked Best-of-1 match
  between two bots (`kick_off_bot_match`): the pair is `choose_bot_pair`'s (the lowest-rated ready
  grinder and the ready bot closest to it, not one of its recent opponents), at most
  `BOT_VS_BOT_MAX_LIVE` live (`bot_matches`) and `BOT_VS_BOT_MIN_GAP_SECONDS` after the last ended
  (`bot_match_gap_passed`), both claimed in one statement (`bots_claim_pair`), seated by the same coin (R1989000), and
  neither draws a rematch plan (`plan_bot_rematches`). A sweep also folds back a match two bots hold
  whose actor is not in memory, which no socket would come back to rebuild after a restart. The sweep
  decides on `bots_states` (no decks or cosmetics) and loads `bots_list` only to choose a pair. A
  match's start and rebuild, and an arena result, read only their own bots (`bots_get_many`).
- `jackioh_shared::bots::pick` is a bot's Conquest pick (R641000), which the series sweeper makes (`sweep_series`,
  `bot_picked`) once `pick_due_at` has come: `BOT_PICK_DELAY_MIN_MS` to `BOT_PICK_DELAY_MAX_MS` after
  the pick phase opened, before the clock runs out. The pick (`pick_slot`) follows the rule
  (`rule_slot`: the fastest deck by mean cost on the play, the slowest on the draw, of those that have
  not won) `BOT_PICK_RULE_SHARE` of the time and is uniform otherwise, and goes through `pick_deck`,
  sealed as a person's. Its streams are `{seed_base}:bot-pick-delay:{seat}:{game}` and
  `{seed_base}:bot-pick:{seat}:{game}`, from the series seed no client holds. A series game draws
  its bot no rematch plan (`MatchActorInput::series_game`), as a series game offers no rematch.
- A bot's move is the match host's machine's (`jackioh_shared::host`, `bots::decide`, `bots::think`, R3103000): the
  machine asks (`decide`) and the actor runs `decide_styled` at the bot's strength (`BOT_STRENGTHS`: a search
  budget (the middle two strengths' `BOT_MID_STRENGTH_BUDGET`, R2575000), a softmax temperature, a chance to miss a lethal and, R747000, a skill) on the spec's
  resources, answers `decided`, and the machine draws the
  think time from `THINK_TIME_FITS` or the hand-set priors, times the bot's speed, inside its
  acting clock (the search's deadline too, and the time the search took counts toward it) and sets the timer that plays it; a move whose write failed is decided again
  `BOT_WRITE_RETRY_MS` later. A move decided before the person acted still goes while
  it is the same turn and the engine takes it, so the person's own actions never hold it back. Its streams (`{seed}:bot-ai:{home}`, `{seed}:bot-timing:{home}`) are the server's
  own, never the match rng, so a match with a bot replays from `(seed, log)` like any other, and a
  rebuilt actor resumes the bot's seat with its streams started again (R1452). R639000: the think
  time also grows with the move's legal actions (`THINK_COMPLEXITY_SLOPE`) and on a lethal decision
  (`THINK_LETHAL_SHIFT`), and a mulligan, a draw answer and a concession have priors of their own
  (`BOT_THINK_PRIORS`); at the start of its own turn the bot may concede, only facing a lethal on
  the opponent's board it cannot stop (`jackioh_ai::unstoppable_lethal`, inside the decision's
  deadline, R2660000), and otherwise may offer a draw while well behind (`BOT_DRAW_OFFER`,
  R2660001), and it answers a draw offer by `bots::signals` rather than the AI's refusal (R188 holds
  for practice); the machine plays every move but an emote (`never_played`). A rebuild reads the turn each bot last moved in off the log
  (`actor::telemetry::replay_with_bots`), so a restart in the middle of the bot's turn does not begin that
  turn again. R747000: the skill is rolled first, on the bot's AI stream (`jackioh_ai::plays_best`,
  no draw at full or zero skill); a decision the roll does not give to the AI is the skill miss's
  (`skill_miss_action`, R2214000: a softmax over the greedy baseline's one-ply scores) with no search, whose
  draw-offer answer is still the bot's own roll's, and `r188_forbidden` filters either.
- `jackioh_shared::bots::signals` draws a ladder bot's other habits from `config.rs`'s fitted rows (R639000), each
  on a stream of its own from cursor 0 (`{seed}:bot-concede:{home}`, `bot-draw`, `bot-offer-draw`,
  `bot-idle`, `bot-rematch`, `bot-aim`), so the actor keeps no cursor and a rebuilt actor draws the
  same: its concession temper (`BOT_CONCEDE_FIT.share`, whether it concedes at all, then only when
  the caller's `unstoppable_lethal` holds, R2660000), a draw answer (`BOT_DRAW_ANSWER_FIT`, only
  while it trails), a draw offer (`BOT_DRAW_OFFER`, hand-set, only while it trails by
  `min_behind`, R2660001), an idle turn its clock times out
  (`BOT_TIMEOUT_FIT`), its plan once a ranked match ends (`BOT_REMATCH_FIT`: how long it stays, whether it offers and whether
  it meets an offer, and when) and its aim's lead. Where it stands (`standing`) is read through
  `redact` on one `determinize`d world (`{seed}:bot-standing:{home}:{turn}`), since the evaluation
  cannot look up a face-down placeholder: the deficit on R1442's scale, and how far it trails its
  opponent, centered on an even board, which the draw answer and the draw offer read.
- `jackioh_shared::bots::aim` is the mirror of the web's aim (`apps/web/src/game/aim/aim.ts`): the aim a
  person's client would show for a targeted play, Activate, hero power or attack. The machine relays it
  through R738's relay (`receive_aim`, judged by `aim_is_public`) `aim_lead_ms` before the move and
  takes it down after.
- Once a match a bot played ends, ranked or Casual, the bot reads as present (`presence`) until its plan's
  linger ends (the plan is drawn under the lock that ends the game, so there is no gap while the
  result is written), offers a normal rematch when its plan says once the result has landed, and
  meets a person's offer at their stakes when its plan accepts and it is still there, staying until
  its answer lands (`MatchActor::on_rematch_offer`, told by `api/rematch.rs`'s `offer_as` through
  `Registry::get`); its offers go through the route's own path (`offer_for_bot`). A rematch with a bot claims it in one statement (`bots_claim_for_rematch`: free
  and not retired, whatever its schedule) and lets it go if the start fails.
- `jackioh_shared::bots::persona` is the AI's personas, the ladder bots' and the practice page's alike
  (the page rolls them through the module's `bots`, R5269000), its tables `config.rs`'s `AI_PERSONAS`
  and `AI_EMOTE`, drawing on its own stream (`{seed}:bot-persona:{home}`) and within the bot seat's
  dealt hand (R645, R1344). A ladder bot is dealt its persona by `BOT_PERSONA_WEIGHTS` (`pick_bot_persona`) and
  waits out its emotes inside `BOT_EMOTE_DELAY_FIT` and `BOT_EMOTE_REPLY_DELAY_FIT`
  (`EmotePersona::with_delays`), the rows `timing-fit` refits; the caps and R643's rate limit are
  unchanged (R639000).
- `bots::pool` sizes the pool (`jackioh_shared::bots::pool` decides it; this module reads the store and
  writes what it answers) as the server boots and every `BOT_POOL_REFRESH_INTERVAL_SECONDS`
  (`run_bot_pool`): `clamp(BOT_POOL_MIN, round(BOT_POOL_PER_WEEKLY_ACTIVE × weekly active people),
  BOT_POOL_MAX)` active bots, one per weekly person between 40 and 400 since R2778001, retiring the
  youngest accounts and reinstating the most recently retired first.
  A new bot draws a strength (its R610 rating seeded from it), a speed, a persona, a schedule, an
  account age and a username or the default `Player#n`; its two or three Best-of-1 decks are the
  patch's human Best-of-1 decklists, then decks dealt as All Random deals a player's
  (`deal_random_deck`: no shadow ban, no soft gate), each checked legal, and they are dealt
  again when the catalog version changes (R1454). Its Conquest trio (`draw_trio`, R641000) is its
  own decks that share no card, in order, then decks dealt with the cards taken left out
  (`deal_random_deck_excluding`), checked as a trio (`validate_trio`), and dealt again with them. The queue's sweeper lets go a bot whose claimed
  match was still unstarted `BOT_STALE_START_SECONDS` after the claim, with its player
  (`release_stale_starts`), which is what a restart mid-start leaves; it does so whatever
  `LADDER_BOTS` says, since a restart may have turned it off, and long before the reaper's
  open-row sweep (R1450) would delete the skeleton. Each refresh ends by setting grinding the bots
  `plan_grind` names (R1555000), planned on each ladder and grinding every bot either names (R2778000): the top `BOT_GRINDERS` active bots while the season's
  `BOT_GRIND_REFERENCE_RANK`-th placed person is more than `BOT_GRIND_GAP` above every one, until a
  bot is within the gap less `BOT_GRIND_HYSTERESIS` (`bots_set_grinding`). A grinder is on
  `BOT_GRIND_ACTIVE_HOURS` a day (`fallback::scheduled_hours`), and each of its rated wins counts
  toward its next strength (`bots_note_grind_win`, from `api::ranked::commit_ranked_game`).
  Each refresh also draws the cosmetics of every active bot that holds decks and has drawn none, was
  dealt a deck since it drew, or drew `BOT_COSMETIC_REDRAW_DAYS` ago (`bots::cosmetics`, R1834005):
  a wardrobe from its seed (`{seed}:cosmetics:…`) of each cosmetic at least `BOT_COSMETIC_MIN_OWNERS`
  people own, first granted to a person `BOT_COSMETIC_MIN_AGE_DAYS` ago, at the share of people of
  its account age that own it (`economy_cosmetic_owners`, a bot's profile never counted), and from it
  its account picks, each deck's slots and its cards' own picks, all kept on `bots.cosmetics` and
  never in the ledger. The draw is `jackioh_shared::bots::cosmetics` (`eligible`, `redraw`, #3103): the
  refresh reads `bots_list` and `economy_cosmetic_owners`, calls it per bot and writes the `BotDraw`
  (`bots_set_cosmetics`, and `bots_set_decks` / `bots_set_trio` for the decks it gave slots). Its seat
  freezes through `jackioh_shared::loadout::SeatPicks::freeze` with the wardrobe as what it owns. The shares
  are `BOT_COSMETIC_FITS` (`crates/shared/src/config.rs`), a row per account-age bucket, pasted from
  `cosmetics-fit` (below), else `BOT_COSMETIC_PRIOR`.
- `jackioh-server cosmetics-fit` (`cli/cosmetics_fit.rs`, R1834006) reads the loadouts people's
  seats froze over `BOT_COSMETIC_FIT_WINDOW_DAYS` (`matches.loadouts`, never a bot's seat or one a bot token drove, R8803000) and
  what each of those people owns, buckets them by account age (`BOT_COSMETIC_AGE_BUCKETS_DAYS`) and
  prints a `CosmeticFit` row for each bucket of at least `BOT_COSMETIC_FIT_MIN_SAMPLES` seats, to
  paste by hand into `BOT_COSMETIC_FITS` in `crates/shared/src/config.rs`, and a comment keeping the prior for the rest: each slot
  item's share, defaults included, the share of seats with cards of their own picks and their mean
  number, each default's and starter's foil, finish and border's share of those cards' picks, each
  earned one's wear on the card it is owned on (of the people who own it there and play the card),
  each full art's wear rate and each non-starter's ownership rate. Aggregates only, no
  account id or username; it takes no option.
- `bots::calibrate` measures the seed ratings the skill curve holds (R748000,
  `docs/bot-calibration.md`). `jackioh-server bot-calibrate` plays every pair of `BOT_STRENGTHS`
  `BOT_CALIBRATION_GAMES_PER_PAIR` games as the bot seat plays them (the skill's roll, then
  `decide_styled` or the skill miss, and no clock), fits each strength's Elo offset from the
  strongest and prints the items to put in config; it reads no database, and its anchor is the seed
  of record shifted by the AI promotions in `training/history` since `BOT_CALIBRATION_GENERATION`.
  The curve (`SKILL_ELO_TABLE`, R747000, "Skill to Elo" below) is the one home of the seeds:
  `BOT_SEED_RATINGS` is read off its Elo column in `const`. Printing is the default; with `--write`
  (run from the repository root) it rewrites `BOT_CALIBRATION_GENERATION`, `SKILL_ELO_ANCHOR` and
  the rows of `SKILL_ELO_TABLE` in `crates/shared/src/config.rs` in place, as `cargo jackioh sweep
  --write` does the shadow ban's, and a person reads the diff in the pull request. The same
  calibration written again leaves no diff. `bot-calibrate-live [--since=<epoch ms>]` reads the strongest bot's
  rated games against people (`ranked_bot_games_since`) and prints the rating they say it performs
  at, to give `bot-calibrate` as `--anchor`. Run it again after each AI promotion.

### Skill to Elo (R747000)

A strength's `skill` is the chance each of a bot's decisions follows the AI, the rest being the skill
miss (R2214000; `crates/ai/README.md`, Matches). `expected_elo_for_skill(skill)` in `config.rs` is the
Elo a bot at that skill is expected to hold: `SKILL_ELO_TABLE` read by straight lines between its
rows, clamped to its ends, with the full-skill reference at `SKILL_ELO_ANCHOR` (1832 since generation 13's
calibration, `docs/bot-calibration.md`, and 1200, the strongest bot's old seed, before it: high, so that a
player who has climbed still finds a bot to be paired with, R1453). Each
strength's `seed_rating` is that function at its skill, and a test holds them equal. The table is a
prior: a bot's live Glicko-2 rating (R610) is the calibration that goes on.

| Skill | Elo | Gap to the reference | Against the reference | Against random |
| --- | --- | --- | --- | --- |
| 0 (the random policy) | 570 | −628 | 21 of 800 | the null check: 107 wins, 1 draw, 92 losses of 200 |
| 0.25 | 740 | −461 | 14 of 200 (−449) | 142 of 200 (+155, −472) |
| 0.5 | 900 | −300 | 32 of 200 (−288) | 172 of 200 (+315, −312) |
| 0.75 | 1080 | −123 | 66 of 200 (−123) | not run |
| 1 (the reference) | 1200 | 0 | | |

This table is R747000's measurement, held at 1200, of the miss as it was then, a uniform random move.
Since generation 14 the rows of `SKILL_ELO_TABLE` are R748000's calibration of the strengths instead, and
with the skill miss since R2214000 they are 1486, 1539, 1627, 1721 and 1832 (`docs/bot-calibration.md`,
Results, generation 14). Generation 13's calibration, with the uniform miss, agreed with this table's gaps to the
reference to within 21 Elo, and the anchor moved by the promotions of generations 10 to 13.

The games are `cargo jackioh arena` between this build's AI at each skill and the reference, and
between each skill and the random policy, in a release build, on seeds a run's own name gives
(`elo-747/…`), with the seats alternating. "Against the reference" is the wins of the skill's side;
the figures in brackets are the Elo gap those games give and, against random, the gap to the
reference after adding the random policy's. Before R2214000 the 0 row was the random policy exactly
(skill 0 played `random_action` and nothing else), so its row is the reference's games against `random`:
779 wins of 800 for the reference. The reference against 0.0 is not run again, and 0.75 against random, which
the AI wins nearly always, resolves nothing, so it is not run. A cross-check ladder of adjacent
skills, 100 games each, agrees with the table to within its noise: 0.5 beat 0.25 73–27 (+173, the
table's +160), 0.75 beat 0.5 73–27 (+173, the table's +180), the reference beat 0.75 74–26 (+182,
the table's +120).

**Re-measuring** (after a new best AI, or when a set ships, and the table pasted over):

1. `cargo build --release -p jackioh-tools`, then, with the AI whose curve is wanted as `self`:
   `cargo jackioh arena --a self --b random --games 200 --seed "elo-<run>/random-vs-ref"`, four
   times with the seeds `…/random-vs-ref`, `…-b`, `…-c` and `…-d` (the shut-out needs the games);
   then for each skill
   `S` in 0, 0.25, 0.5 and 0.75, `--a self --a-skill S --b self --games 200 --seed "elo-<run>/sS-vs-ref"`
   (skill 0 is the skill miss since R2214000, no longer the random policy)
   (the duel lines and the tally are on stderr, with no `--out`), and for 0.25 and 0.5,
   `--a self --a-skill S --b random --games 200 --seed "elo-<run>/sS-vs-random"`.
2. Score each run from the measured side: `p = (wins + draws / 2) / games`, held inside `[1 / 2N,
   1 − 1 / 2N]` for N games (so a shut-out reads as a bound, not infinity), and the gap
   `400 · log10(p / (1 − p))`. The random policy's gap to the reference is its own run's. A skill's
   gap is the mean of the gaps it has: its games against the reference, and its games against
   random plus the random policy's gap.
3. A row's Elo is `SKILL_ELO_ANCHOR` plus the gap, rounded to the nearest 10. Paste the rows over
   `SKILL_ELO_TABLE`; `BOT_SEED_RATINGS`, the strengths' `seed_rating`s, is read off it, and
   `r747000_strength_seed_ratings_match_skill_curve` still holds each strength's seed to the curve
   at its skill. Put the new numbers over this table.

A run of 200 games near an even match is good to about ±50 Elo (95%), and a run of 50 to about ±95,
which is as fast a check that an AI change moved the curve as is worth running; a shut-out run
(the random policy against the reference) is a bound, and why it has four times the games. The
curve is the AI at the arena's budget (`agent::decide_with`, the browser's): the budgets,
temperatures and missed-lethal chances of the strengths' rows are not measured by it, which live
ratings take in.

Migration 0032 adds `profiles.kind` (`human`, or `bot` for a ladder bot; no client role may read
it), the server-only `bots` table (one row per bot's profile: strength, speed, persona, schedule,
decks and when it retired; RLS on with no policy and no client grant), and swaps the profile's
foreign key to `auth.users` for triggers: inserting a person's profile still needs its auth user
and deleting an auth user still deletes its profile, but a bot's profile needs none; and it limits
the launch collection's backfill (`app.grant_launch_collection_all`, which every catalog stamp
ran until migration 0050 dropped it) to people, since a bot owns no collection. A bot's rating
is a `bot_ratings` row (0022, R610), and its rank a `season_ranks` row its ranked games move as a
person's move theirs, read against people's ratings alone (R640000). Nothing a client reads carries
a profile's `kind`, a seat's pilot or a bot's nonces: `GET /api/leaderboard` and
`GET /api/matches/:matchId/ranks` show a bot's row as a player's, and Jlorious and the percentiles
read people's rows only, so a bot that would qualify stays Mythic Grape (R640000, R1452). The human
side of a bot game counts in every statistic like any live game's; the bot side is filed as `ai`,
with its bot id in `rated_games`, and is read only when a query asks for it (R1451).

Migration 0033 adds `bots.trio` and `bots.trio_catalog_version`: the Conquest trio the pool dealt
the bot, frozen as a ticket's is, and the catalog it was dealt for (R641000). The table stays
server-only.

Migration 0038 adds Play together's tables (§9.4, §9.5): `friend_requests`, `friendships` (one row
per pair, `a < b`), `blocks`, `presence` (server-only), `challenges`, `chat_messages` (1 to 500
characters), `chat_reports` (one per message and reporter) and `replay_shares`, each with RLS on and a
select policy for its own players only, and a watching setting on `profiles` (on by default), which no
server has read since R2615000 and migration 0073 drops. The retention
loop deletes chat messages older than `CHAT_RETENTION_DAYS`. Migration 0039 adds the co-op tables
(§13.9): `duos_rooms` (the code, host, guest, difficulty, each side's deck choice, the match once it
starts, and its expiry), `duos_matches` (the seed, both humans, the difficulty, the create options,
the result) and `duos_match_actions` (the log, unique by seq and by nonce); the seed and the log are
the server's alone, as a 1v1 match's are: a room's host and guest may read it (but its frozen deck
choices), and no client role reads a co-op match or its log (no grant, no policy). The retention
loop deletes a co-op match's log `MATCH_ACTION_RETENTION_DAYS` after the match ended, as a 1v1
match's (`duos::purge_expired_logs`); the match row and its result stay. The loop also empties a puzzle
attempt's log `PUZZLE_LOG_RETENTION_DAYS` after the attempt and keeps its row (`puzzles.logs.purge`,
R9094000, served by migration 0130's index). The loop also deletes a replay
share whose match's log is gone (`shares.purge`, R4390001). It also deletes a cancelled queue ticket
enqueued more than `QUEUE_TICKET_CANCELLED_KEEP_SECONDS` ago (`tickets.purge`, R4446000); queued and
claimed tickets stay, as a queue match's mode is read from its claimed ticket (`matches_mode_of`).

Migration 0041 adds the card statistics' totals (R1044000): `record_totals`, `card_totals` and
`decklist_totals`, server-only like `game_records` (RLS on, no policy, no grant), and
`game_records.folded`. A record's `record` may now be null, and only once it is folded. The retention
loop first folds any record not yet folded (`api::game_records::fold_pending`), then
`app.purge_expired_rows`' fourth cutoff empties the detail of each folded record written more than
`GAME_RECORD_RAW_RETENTION_DAYS` ago (R1044001). A record the fold cannot read is marked folded with no
counts and its detail emptied, and alerted as `game_records.fold_poison` with its id (R1715000). The
store folds under a transaction-level advisory lock per patch and source, so two folds into the same
rows never interleave.

Migration 0042 adds `match_checkpoints` (#1169): at most one row per live match, the state, play
telemetry and bot turns its actor held after one log row, written by the restart drain and, since
#4224, after every `MATCH_CHECKPOINT_MIN_ACTIONS`-th row as the match is played, and read by the next
rebuild. It holds both hands and both libraries, so it is server-only like `matches` (RLS
on, no policy, no grant). It is written only while the match is live and its log holds that row,
replaced only by a later seq, deleted by `matches_finish` and with a voided match (on delete
cascade); the retention purge never meets one.

Migration 0045 adds the economy's holdings, each beside its append-only ledger as `collection` is
beside `collection_grants` (§14.11): `wallets` and `jlore_grants` (Jlore), `inventory` and
`inventory_grants` (unopened packs and tokens), `economy_counters` and `economy_counter_grants` (pity,
the token bars, the cosmetic token cycle, the Chase Shard bar), `set_tracks` and `set_track_grants`,
`held_quests`, `quest_schedules` and `quest_grants`, and `card_cosmetics`, `account_cosmetics` and
`cosmetic_grants`, over `cosmetics`, the registry's projection, which `seed-catalog` upserts from
`cosmetics.json` beside `public.cards`. Each account reads its own rows (RLS, select-own) and every
authenticated account the cosmetics; no client role writes any, and a ledger row is never edited and
goes only with its account (`app.deny_row_mutation('profile_id')`). Every ledger row has a reason and
a `dev` mark (§14.10), which `collection_grants` gains too, false for every existing row.

Migration 0046 adds the dev accounts' two rules (§14.10). `collection_grants` takes the reason `dev`,
a dev tool's own, written only marked `dev` (`collection_grants_dev_check`, R1300000). And
`app.grant_launch_collection_all`, which a catalog stamp ran (R481), passed over the profiles the
transaction's `jackioh.dev_profile_ids` setting named, which `seed-catalog` set from
`DEV_PROFILE_IDS` before its stamp, so a dev account's clear stayed cleared (R1300001), until
migration 0050 dropped the grant.

Migration 0047 adds `practice_seeds` (#1303): one row per seed `POST /api/practice/seeds` issued an
account, with the game's setup (the AI tier, the human's seat, the deck, the last board it brought
and the catalog version), when it was issued and when it was claimed. It is server-only like
`match_checkpoints` (RLS on, no policy, no grant), since a seed is what lets a claim pay, and it goes
with its account (on delete cascade). A claim burns its seed in one transaction, then
`economy::practice::verify` steps the practice session's machine (`jackioh_shared::host::practice`, #3099) over the log off the runtime, at most
`PRACTICE_VERIFY_CONCURRENCY` at once, in a task that outlives the request, and a second
transaction pays and keeps the board, tried again up to `PRACTICE_PAY_ATTEMPTS` times when the store fails it (R1688000). An issue counts the account's seeds issued within `PRACTICE_SEED_TTL_SECONDS` that are unclaimed or claimed and not yet settled (a claim waiting for its check keeps its place, R3500001) under its economy lock and refuses past `PRACTICE_SEEDS_OPEN_MAX` (R1483000); `practice_seeds_profile_issued` leads that count and the prune, so it needs no migration. An issue deals the game before its transaction opens (R4317000), so a row's setup holds at most `DECK_SIZE` catalog ids, and the retention loop's `practice.prune` deletes every account's lapsed unclaimed or settled seeds each pass (R4317001), a delete by `issued_at` that the hour's few honest rows keep cheap: no new index, no migration. Measured in release before #2560 took the AI re-run out (2026-10-20): the recorded game, 46 actions
of which 29 the AI's, verified in 680–700 ms, about 20–45 ms per AI move; the fold alone remains.

Migration 0048 holds the shape of a game record's `build` (R1367000): absent, or the commit that
played the game with, when the AI played a seat, its AI generation (`game_records_build_check`). The
live writer (`api/game_records.rs`) files the deployed commit (`DEPLOYED_COMMIT`) and, for a ladder
bot's game, `crates/ai/generation.json`'s generation; with no deployed commit it files none. A record
written before it has no build and reads as before.

Migration 0050 is going live (§14.12). It adds `app.settings.starter_cards`, which `seed-catalog`
writes from `config::STARTER_CARDS` before its stamp, and the activation grant
(`app.grant_launch_collection`, R111) grants one copy of each non-token card of the current version
that it names, and nothing else (R1310000); the in-memory store reads `STARTER_CARDS` itself
(`db/fake.rs`). It drops the catalog stamp's grant, the trigger, `app.on_catalog_version_stamped`
and `app.grant_launch_collection_all`, so a stamp grants nobody and `seed-catalog` reads no
`DEV_PROFILE_IDS` (R1310001). Every economy ledger takes the reason `launch` (`JloreReason::Launch`,
`EconomyReason::Launch`, which no server path writes). And, once per database
(`app.settings.economy_launched`), every account keeps every card while its wallet, inventory,
counters, set tracks, held quests and owned full arts are zeroed by offsetting `launch` rows (ref
`launch:0050`), each written before its holding's row is deleted, and its quest schedule is
deleted, so its quest clock starts again (R1310002). The starter cosmetics have no row and are
untouched. On a new project the reset zeroes nothing.

Migration 0051 gives a co-op seat 0012's rule for a 1v1 seat (R1497000). `duos_matches.a1` and `a2`
become nullable and `on delete set null`, replacing 0039's cascade, so a deleted account's seat on a
finished co-op match empties while the match, its result and its log stay for the teammate, whose
replay still opens. `duos_matches_seats_filled_unless_over_check` lets only a match that has ended
have an empty seat, so a delete that would empty a seat of a live co-op match raises, behind
`DELETE /api/account`'s own 409. Both stores read an emptied seat back as `""` (`duos::store`), and
the in-memory store refuses the live case too (`duos::store::refuse_live_seat`). A co-op room still
goes with either of its people.

Migration 0052 gives each `bot_ratings` row `ai_generation`, the AI generation
(`crates/ai/generation.json`) the bot was last rated on (R1560000). A rated game against a bot whose
row names an older generation, or none, widens its deviation by `BOT_PROMOTION_DEVIATION_BOOST` in
quadrature per promotion (one for none), capped at a new player's, before rating it
(`api/ranked.rs`, `ranked::glicko2::widen_for_promotions`), and stamps the row with the server's
generation, so a bot's rating re-settles on each new AI from its rated games.

Migration 0053 adds `bots.grinding` and `bots.grind_wins` (R1555000): whether a ladder bot grinds
now, which the pool's refresh sets and clears, and its rated wins since it started grinding or last
stepped up a strength.

Migration 0055 follows the deck to 25 cards (§2.6, R1705000). `app.settings.deck_size`, 0003's
copy of `DECK_SIZE`, which the deck save's D2 reads, becomes 25, and a deck saved at 20 stays as it
is, a draft that saves and fails L2 at the queue until five cards are added (R1705001). The pool's
refresh deals a ladder bot again when a deck it holds is not of `DECK_SIZE` cards
(`bots::fallback::holds_decks`, `holds_trio`), which needs no migration. `app.settings.starter_cards`
gains the eleven Core cards the practice presets took to reach 25 (`config::STARTER_CARDS`, now 50,
R1705002), as a sorted union, so the grant reads them before `seed-catalog` next writes the list.
And `app.grant_starter_cards_to_active()` runs the activation grant (`app.grant_launch_collection`,
R111) for every active person's profile, a ladder bot's passed over (R1454), so an account made
active under the 39-card list owns the eleven too; the migration runs it once, and a second run
grants nothing.

Migration 0056 indexes every foreign key that a delete or a lookup walks (#1800): `tickets.match_id`,
which `matches_mode_of` reads at every match start, and `profiles.current_match_id`, both walked by
every delete of a match; the keys into `profiles` an account deletion walks, among them five whose
only leading index was partial on another predicate (`tickets.profile_id`,
`challenges.from_profile`, `chat_messages.to_profile`, `duos_matches.a1` and `a2`); and `trios`'
three slot keys. Each nullable key is indexed partially on `is not null`, and no data changes.
`tests/sql/01_schema_invariants.sql` CHECK 19 fails on any foreign key in `public` with no valid
btree index leading with its columns, whole or partial only on one of them `is not null`, except the
keys into the catalog (`cards`, `cosmetics`), whose rows the server never deletes. A new foreign key
brings its index in the same migration.

Migration 0057 makes the hero portraits account cosmetics (R1827000). It writes the six `portrait-*`
rows of `public.cosmetics` as `cosmetics.json` has them, since `release` migrates before
`seed-catalog` writes the registry, and then gives every person's profile then signed up, whatever its
status and a ladder bot's passed over (R1454), the five that are not starters: an
`account_cosmetics` row each, with its `cosmetic_grants` row on no card, reason `launch` and ref
`launch:0057`, so an account that existed keeps every portrait it could pick. It runs once:
`app.settings.portraits_granted` marks it done. An account made after it owns `portrait-vanilla`
alone, a starter with no row, and a deck's save refuses a portrait its account does not own
(`api/decks.rs`).

Migration 0058 only widens the `cards` tag check again, as 0043 did with Potion: it admits the five
tags #1837 puts on shipped cards, Terminus, Quest, Otherworldly, Other-Origins and Jelly Bean
(R1837000), so `seed-catalog` can write Core #26 to #29, #100, Classic #90 and Classic+ #32 and its
tokens with them. No row is rewritten; the seed writes each card's tags as the catalog holds them.

Migration 0059 records issue #1843's two endings (R1843005): `results_reason_check` and
`rated_games_reason_check` admit `voted-out`, `both-voted-out`, `fled` and `fled-decisive`, as 0031
admitted the Meditative set's two, and no row changes. `voted-out` and `fled-decisive` join
`DECISIVE_REASONS` (`db/pg.rs`); `fled` is the engine's `LOSER_DRAWS_REASONS`, a win for its winner
and a draw for the other player, which `results_record_for` (both stores), the replays list, the
reward hook and the ladder read: the ranked plan rates each side by its own score
(`ranked::glicko2::rate_game_scored`, 1 and 0.5) and moves each season row by its own result
(R1843004).

Migration 0061 adds the cosmetic loadouts (#1834) and only adds objects. `card_cosmetic_picks` holds
an account's per-card picks, one row per account and card (`foil`, `finish`, `border`, `full_art`,
at least one set), current state with no ledger, each id kept as written with no foreign key into
the registry or the catalog; RLS lets an account read its own rows, and only the server writes,
through `/api/card-picks` (R1834000). `tickets.deck_cosmetics`, `matches.room_deck_cosmetics` and
each deck of `frozen_trio` freeze a deck's three slots with it, as the portrait freezes (R642);
`matches.loadouts` holds both seats' frozen loadouts, seat order, `NULL` on an older match, which
every reader takes as all defaults (R1834002); and `bots.cosmetics` a ladder bot's wardrobe and
picks, never in the ledger (R1834005). Its checks pin a slug of at most 40 characters and the jsonb
shapes; what an id names is the server's to check, against `cosmetics.json` (R1834001).

Migration 0062 indexes the three reads of a recent window of a table nothing purges (#1996), and
only adds indexes: `tickets (claimed_at) where status = 'claimed'` for `tickets_recent_waits` and
`results (ended_at)` for `results_count_since`, the queue readout's two counts (R640002), and
`matches (ended_at) where status = 'over'` for `game_records_unfiled`, the refile sweep's
(R1596000). `tests/sql/01_schema_invariants.sql` CHECK 20 plans each query with sequential scans
off, and fails when one reads its table whole or does not use its index.

Migration 0063 adds `game_totals` (R1994000) and only adds objects: one row per `record_totals` key,
its `total` the engine's `GameTotal` as JSON (games, draws, first-seat wins, games per ending and per
turn count, R1256000's sums with the count of records that carry them), written whole by
`stats_totals_add` under 0041's advisory locks. Its checks pin the source, mode and pilots as
`record_totals`' do, and a total of at least one game. RLS is on with no policy and no grant, as the
other totals: the server alone reads it.

Migration 0064 only adds `season_ranks_season_ladder_idx` on `season_ranks (season_id, ladder)`, for
`ranked_standings_subset` (#2022): the read of `own_rank`, `match_ranks` and `ladder_tiers`, which
takes a season's rows for the profiles shown plus every row from `ladder::jlorious_floor()` up, bound
from the ladder code so the index is not partial (the tokens' rows from that floor up are read beside it,
R8983000). `tests/sql/01_schema_invariants.sql` CHECK 21 plans
it with sequential scans off, and fails when the Mythic range is filtered rather than read through
the index.

Migration 0065 ships the Stinkyscape set (#1884) and only widens the `cards` tag check again, as 0043
did with Potion: it admits the four family tags the set's foundation added, Drone Core, Weapon, War
Doctrine and Swarm (R1857000), so `seed-catalog` can write the set's 175 cards, its Dormant Starship
and its 52 tokens the day `SHIPPED_SETS` lists it (R1420). No row is rewritten; the seed writes each
card's tags as the catalog holds them, and 0016's grant hands every active account the cards the new
catalog version adds (R481).

Migration 0069 widens the `cards` tag check once more, as 0065 did, with #2521's Resource and Faction tags,
so `seed-catalog` can write the six Resources and the five Faction cards as the catalog now tags them.

Migration 0066 adds `deck_versions` (R2100000) and only adds objects and rows: one row per version of
a saved deck, its name and cards as one save wrote them and `saved_at`, read newest first through
`deck_versions_deck_saved_idx`. Its composite foreign key on `(profile_id, deck_id)` names only a deck
of the same profile and cascades, so a deck's delete and its account's take its versions. What a save
keeps (`DECK_VERSION_DEBOUNCE_MS`, `DECK_VERSIONS_KEPT`, a restore) is `store::deck_version_step`'s,
which both stores call. RLS is on with one select-own policy, as `decks`; the server alone writes.
A deck saved before 0066 starts with one version, itself as last saved.

Migration 0067 adds `idempotency_keys` (R2124000) and only adds objects: one row per account and key
(`primary key (profile_id, key)`), its route, the keyed hash of its body (64 lower-case hex digits), the
2xx status and the jsonb body the spend answered, and when it was written, indexed for the sweep. RLS is
on with no policy and no grant, as `practice_seeds`: the server alone reads and writes it. Its rows go
with their profile (`on delete cascade`), and `economy::idempotency::sweep_expired` deletes those older
than `IDEMPOTENCY_KEY_TTL_HOURS` from the retention loop. `tests/sql/37_idempotency_keys.sql` checks its
shape, its checks, the client's refusal, the cascade and the re-apply.

Migration 0071 adds three columns to `practice_seeds` (R2422000) and rewrites no row: `claim`, the claim
as sent (`{ result, log }`), written by the burn and cleared once it settles, and `settled` (`paid` or
`refused`) with `settled_at`, set by the pay in its own transaction, or by the refusal, only where they are
null. `practice_seeds_settled_check` holds a mark to its time and to the two outcomes, and a claim or a mark
to a claimed seed; the partial index `practice_seeds_unsettled` serves the retention loop's sweep
(`api::practice::sweep_unsettled`), which settles every claim still unsettled
`PRACTICE_SETTLE_GRACE_SECONDS` after `claimed_at`, skipping a claim this process still settles (R3500001). The prune keeps an unsettled claim until it settles. A
seed claimed before 0071 holds no claim, so nothing settles it and the prune deletes it as before.
`tests/sql/39_practice_settles.sql` checks its columns, its index, its check and the re-apply.

Migration 0135 adds `answer` to `practice_seeds` (R9566000) and rewrites no row: the body a claim answered with, paid
or refused, written in the transaction that marks the seed settled, so the claim sent again is answered the same.
`practice_seeds_answer_check` holds it to a settled seed. The same SQL file checks both and the re-apply.

Migration 0072 adds `full_art_id` to `card_cosmetic_picks` (R2655000) and rewrites no row: the id of
the full art a card's pick wears (its Epic, Legendary or Mythic), kept as written beside `full_art =
true`; a row with the switch on and no id is the card's Epic, as every row before 0072 means it.
`card_cosmetic_picks_full_art_id_check` holds the id to the switch being on and to a `full-art-…` slug
of at most 40 characters (0075 widens it to an `animated-…` one too). The store reads the two columns
as one `FullArtPick` (`true`, `false` or the id). `tests/sql/40_full_art_tiers.sql` checks the id kept
and the shapes refused.

Migration 0073 drops the watching setting 0038 added to `profiles` (#2620), and its column grant to
`authenticated` with it: friends may always watch (R2615000), so no server has read it since. It waited
until no server on the code before R2615000 could be serving, since that code reads it while a deploy
overlaps. `tests/sql/22_social.sql` checks that the column and its grant are gone and that the file
re-applies.

Migration 0074 adds the Jlorious card back (R2755000): its `cosmetics` row, as 0057 wrote the
portraits' before `seed-catalog` runs, and `jlorious` among `cosmetic_grants`' reasons, the grant a rated
game writes to each person it leaves Jlorious (`api/ranked.rs`, `commit_ranked_game`). It grants the
back once to every person whose season row holds a Jlorious peak, an `account_cosmetics` row each with
its `cosmetic_grants` row on no card, reason `jlorious` and ref `jlorious:0074`, passing over one who
owns it and every ladder bot. `tests/sql/41_jlorious_card_back.sql` checks the row, the reason and the
grant over people of its own, and that the file re-applies.

Migration 0075 widens 0072's `card_cosmetic_picks_full_art_id_check` (R2715000) and rewrites no row: a
card's pick may keep its Animated art, the Epic `animated-<slug>` beside its still Epic, so the id is a
`full-art-…` or an `animated-…` slug of at most 40 characters, still only beside `full_art = true`.
Every row 0072's check took, it takes. `tests/sql/42_animated_art.sql` checks the id kept, the shapes
refused and the re-apply.

Migration 0076 splits the ranked ladder in two (R2778000): Constructed, which the Best of 1 and Conquest
queues play for, and All Random. `profiles` gains the All Random hidden triple (`random_rating`,
`random_rating_deviation`, `random_rating_volatility`), copied from the profile's own triple, which stays
the Constructed one. No client role's column grant reaches the new columns (R612). `season_ranks` and
`bot_ratings` gain `format` (`constructed` or `random`), which joins each one's key. Every row of the
newest season and every bot rating is copied onto All Random, so nobody loses a rank, and 0064's ladder
index is rebuilt over `(season_id, format, ladder)`. `rated_games` records each game's `format`, a row from
before being Constructed. In the code the ladder is `ranked::ladder::Ladder`:
- a game's is its mode's (`db::store::ladder_of_mode`);
- every ranked store read and write takes it;
- `Profile::glicko` and `BotRow`'s `BotRecord::rating_for` (`bots/pool.rs`) read a rating on it.

`tests/sql/12_ranked.sql` checks the columns, keys, checks and the refusal (R2778000).

Migration 0147 adds Jlore Jlards (R10375000), the mode `jlards` of `tickets`, a room and a rematch, and the
ladder `jlards` beside the two above. `profiles` gains `jlards_rating`, `jlards_rating_deviation` and
`jlards_rating_volatility`, a new player's for everyone, on no client role's column grant; each ladder bot's
All Random rating is copied onto it at a new player's deviation. `matches.jlards_edition` is the edition of the
mode's rules the match froze (R10375001), null for every other match, which is also how a statistics read tells
the mode's games and leaves them out (R10375002). The results' reasons gain `valor`, and `game_records` keeps
refusing the mode. `tests/sql/88_jlore_jlards.sql` applies it over rows that predate it.

Migration 0077 keeps the news claims (R2875000): `public.news_claims`, one row per account and news
entry, its key `(profile_id, news_id)`, the id a slug of `news.json`'s, a row going only with its account
and a client reading only its own and writing none. A claim's reward is paid in the ledgers, whose
reason checks (0050's) gain `news`, in the claim's transaction. `tests/sql/43_news_claims.sql` checks the
table, its policy, grants and trigger, the reasons, the duplicate refused, the cascade and the re-apply.

Migration 0078 counts how practice claims end (#2884): `practice_claim_counts`, one row per UTC day and
outcome, `paid` or one of the eight refusals, with no account, no foreign key, RLS on, no policy and no grant.
The claim adds one as the last statement of the transaction that decides its outcome
(`Tx::economy_practice_claim_count`). A claim whose seed burned counts once, in the settle that marks the
seed paid or refused, the sweep's included; `already_claimed` from a settle that found the seed marked counts
nothing more (R2422000). A refusal before the burn counts once per request, best effort: a count the store
fails is logged (`practice.claim.countFailed`) and the claim answers as before. At most nine rows a day, so
nothing purges it. `tests/sql/44_practice_claim_counts.sql` checks the shape, the checks, the refusal to
client roles and the re-apply.

Migration 0079 adds `augments` to `card_cosmetic_picks` (R2725000) and rewrites no row: the augment ids
(`augment-…`, Animated and Signature) a card layers on the version it wears, NULL for none.
`card_cosmetic_picks_augments_check` holds the list to one id or more, each `augment-` and a slug of at
most 40 characters, none NULL; `card_cosmetic_picks_full_art_id_check` widens again to take a version's id
(`version-…`, the Full art version `version-full-art` first), still only beside `full_art = true`; and
`card_cosmetic_picks_some_check` counts an augments list as a pick. Nothing is granted: a retired full art
owns the version and augments it combines where the server reads it (R2725002), never as a row.
`tests/sql/45_card_versions.sql` checks the column, the ids kept, the shapes refused and the re-apply.

Migration 0080 keeps what the dev dashboard writes (§14.10, §14.13; R3074000, R3074001, R3074003), four
tables with RLS on, no policy and no client privilege, the server their only reader and writer:
`admin_actions`, the append-only audit of every dev and admin write (who, which route, the request, the
values before and after, when), which outlives its account with its profile set null; `hand_set_ratings`,
the ladders an account holds a hand-set rating on, each with the rating its games had earned, one row per
account and ladder, deleted by the reset; `rating_grants`, the append-only rating ledger, reason `dev` and
marked `dev`; and `news_posts`, the posts with no reward, each id `post-` and a slug, which a take-down
marks and keeps, and which outlive their author. The standings reads join `hand_set_ratings` to mark a
row `hand_set` (`SeasonStanding`), which `api::ranked::counts` leaves out of the public ladder, the
percentiles and Jlorious while `DEV_STRICT` is on. They also mark a row `banned` from `profiles.status`,
which `counts` and `listed` leave out on every server until the ban is lifted (R3290000). The dashboard's
store methods are `admin::store`'s (`Tx::admin_*`). `tests/sql/46_dev_dashboard.sql` checks the tables, their
privileges, triggers, checks, foreign keys, the cascade and set-null and the re-apply.

Migration 0081 keeps card proficiency (R3013000, R3013001): `public.card_proficiency`, one row per account
and card, its key `(profile_id, card_id)`, the card a slug with no foreign key (the catalog is data), `plays`
at least 1, `level` 0 or more and `stamp` NULL or from 1 to the row's level, a row going only with its
account and a client reading only its own and writing none. Current state with no ledger and no trigger: a
game's pay updates its plays and level (`economy::proficiency::add_plays`), a stamp pick its stamp, and a
dev fill every collectable card's level. Kept apart from `card_cosmetic_picks`. `tests/sql/47_card_proficiency.sql`
checks the table, its checks, policy and grants, the stamp held to the level, the cascade and the re-apply.

Migration 0082 drops custom cards (#2956): the table they were kept in, with its policy, checks, index and
grants, the two functions that wrote it (`app.create_custom_card`, `app.update_custom_card`) and the cap's row in
`app.settings` (`max_custom_cards`). `0037_custom_cards.sql` stays, because a migration is history.
`tests/sql/48_drop_custom_cards.sql` checks that none is left, that the file deletes the cards a database
held (0037 re-applied for the test) and keeps their owner, and the re-apply.

Migration 0083 widens the `cards` tag check once more, as 0070 did, with #3038's Starship tag (R3038000),
so `seed-catalog` can write the Dormant Starship as the catalog now tags it.

Migration 0084 turns the card looks into variants, each a ladder of levels (R3015000, R3015006), and only
inserts: the fifteen new levels' `cosmetics` rows, as `cosmetics.json` has them, ahead of `seed-catalog`
since the grants need them; then, per account and card, the levels each combination it holds covers,
read off three flags (full art: `version-full-art` or any `full-art-…`; animated: `augment-animated`, an
`animated-…` or a Legendary or Mythic `full-art-…`; signed: `augment-signature` or a Mythic `full-art-…`):
`version-animated` where animated, `version-full-art`, `version-full-art-animated` and
`version-full-art-signed` as full art, animated and signed stack, `version-alt-art` beside a held
`version-alt-full-art` and `version-alt-full-art-animated` with animated too, and each one-art version's
`version-<v>-animated` beside `version-<v>` with animated, never a moving level on a Legacy card. Each row
inserted gets its `cosmetic_grants` row on its card, +1, reason `launch`, ref `levels:0084`; a row already
held gets none. Nothing is deleted or rewritten: the retired full arts and augments stay with their owners
and still own their levels where the server reads them (`cosmetics::implied_by`), and Signature without
both Full art and Animated owns none. `card_cosmetic_picks` is untouched: a pick of an older shape is read
as the level it drew (R3015005). `tests/sql/49_variant_levels.sql` checks the new rows, every combination's
levels and ledger rows over one account, the Legacy card and the re-apply.

Migration 0085 adds `win_rates` to `matches` (R3049000) and rewrites no row: the win-rate snapshot a match
started with, as the game kept it (`{ patch, source, cards: [{ id, wins, games }] }`), which `registry::start`
takes off the row the card statistics' last load kept (`api::stats::match_win_rates`, R6004001) and every fold of the match is handed (a
rebuild, the reaper, a replay, telemetry, a game record's summary). NULL on a match handed none and on every
match from before it, which folds against its version's frozen table (R1266000). `matches_win_rates_check`
holds it to a jsonb object. `tests/sql/50_match_win_rates.sql` checks the column, the shapes refused and the
re-apply.

Migration 0088 widens the `cards` tag check once more, as 0083 did, with #3535's nine Stinkyscape+ tags
(R3535002) — Mindustrial, Mineral, Automa-α, Automa-β, Automa-γ, Automa-δ, Automa-Ω, Automa-ζ and
Paperclip — so `seed-catalog` can write the set's entries the day it ships (#3573, R3535000), and comments
`cards.set_id` with the eight sets that ship.

Migration 0096 widens `admin_actions_route_check` by the four moderation lever routes, each named exactly, as
`check_route` holds them (`MODERATE_ROUTES`), so `jackioh-server moderate` writes its audit rows (#4141), and
rewrites no row. `tests/sql/58_moderation_audit.sql` checks the routes taken, the near names refused and the
re-apply.

Migration 0132 adds Battlegrounds' tables (R9256002, R9256005): `battlegrounds_games`, one row per game with its
version, its content's fingerprint and, exactly while it runs, the whole lobby sealed (`seal::BATTLEGROUNDS_STATE`),
and `battlegrounds_seats`, whose each seat is, whether it was dealt to a bot, its hero, its place and whether the game
is over for it. Server-only: RLS on, no policy, no grant. The end drops the state, so no purge reads them. A live
seat is one per account and keeps its account; a finished one outlives it, empty.

Migration 0133 adds the custom lobbies' (R9258000, R9258003): `battlegrounds_lobbies`, by code, with its number of
seats, its pace, its revision, its time out and the game it plays, and `battlegrounds_lobby_seats`, a row a filled seat:
a person, their Ready and the revision that seated them (the lowest is the host's), or a bot's strength. One lobby a
person, by a unique index; a seat cascades from its lobby and its profile. Server-only, as 0132's.

Migration 0136 (R1434, #9588) replaces the body of 0028's `app.assign_default_username`: a new account tries an
advisory lock on the one `Player#n` it takes, not on the key `player`, and steps over a number another open
transaction is taking, so sign-ups no longer wait for each other. `profiles_claim_username` locks the key, then the
tag it expects.

Migration 0137 adds ranked Battlegrounds (R9257000, R9257001, R9257003, R9257004): `battlegrounds_ratings`, a row an account or
ladder bot with its rating, the season's games and top 4 places; `battlegrounds_tickets`, one an account; and on 0132's tables
whether a game is ranked, which ladder bot has a seat (one live seat a bot) and each seat's rating before and after. Server-only, as
0132's. `tests/sql/81_battlegrounds_ranked.sql` checks what each row may hold and what a deletion takes.

Migration 0138 (R9689006, #9689) retires every generated puzzle made before generator version 8, as `rules_changed`,
so the pool fills again with the lab's. It rewrites `retired_at` and `retired_reason` alone, and touches no Daily puzzle
and none of the Hall of Fame's.

Migration 0139 adds what ranked Battlegrounds adds up to (R9259000 to R9259005): `battlegrounds_card_totals`, a row a patch, kind and
id; `battlegrounds_published_stats`, a row a patch, what the public route shows of them; `battlegrounds_histories`, a row a person and game, whose key keeps a game from counting or paying twice;
`battlegrounds_player_heroes`, those by hero; and an index on 0132's games for their purge. Server-only, as 0132's.
`tests/sql/82_battlegrounds_stats.sql` checks what each row may hold and what a deletion takes and leaves.

Migration 0141 (R9983016, #9983) retires every generated puzzle made before generator version 9 as 0138 did those before
version 8, so the pool fills again with ones that do not repeat the same few cards.

Migration 0154 adds Battlegrounds puzzles (R9973000 to R9973002): `battlegrounds_puzzles`, each with its solution and the
version it was last checked under; `battlegrounds_puzzle_attempts`, a row a stored Submit; and
`battlegrounds_puzzle_profiles`, a player's rating, counts and streak at them. Server-only, as 0124's.
`tests/sql/93_battlegrounds_puzzles.sql` checks what each row may hold and what a deletion takes.

Migration 0155 adds `uncounted_games` (R10638000): each match left out of the card statistics and why, so the hourly
refile (R1596000) never files it. Server-only. `tests/sql/94_uncounted_games.sql` checks it.

Migration 0156 adds `battlegrounds_puzzle_hall_solves` (R9975001): which puzzles of Battlegrounds' Hall of Fame an account has
solved, a row each. Server-only. `tests/sql/95_battlegrounds_puzzle_hall.sql` checks it.

Migration 0152 gives a kept ban the `profile_id` of its player while they have an account, and a trigger that forgets it
when a person unbans them (R10222009).

Migration 0150 adds `kept_bans`: fingerprints of the Jlore ID and the address of a banned player who deleted their
account, by which the ban finds them again for `BAN_KEPT_DAYS` (R10222009, `db::kept_bans`, logged as
`kept_bans.purged` once deleted). Server-only.

Migration 0149 adds `guest_places` (R10639000): the keyed hash of the network of each visitor in a game, which
`seats::admit_visitors` writes as they sit down and the reaper's `seats::try_reconcile` deletes once they are out.
Server-only.

Migration 0153 adds `battlegrounds_tickets.ranked` (R10421000), true for every ticket there was: which of the two
Battlegrounds queues it waits in.

Migration 0148 adds device accounts (R10417000): `profiles.kind` takes `device`; `device_accounts` holds each one's
key as a SHA-256 and its last use, by which the hourly `api::retention::purge_device_accounts` deletes it unless it is
in a game (R10417004, logged as `device_accounts.purged`); and `app.assign_default_username` names one `Guest#n`, by
0136's lock.

Migration 0146 adds `jlore_accounts`, what the Jlore Studios login last said of each player who came from it, and
`profiles.away`, which hides one who left it or was banned there (R10222001, R10222002). Server-only.

Migration 0145 adds `player_settings.favorites` (R10043000): the cosmetics an account marked as favorites, by kind. The
server alone writes it (`PUT /api/cosmetics/favorites`), and a settings merge leaves it as it is.

Migration 0143 adds `battlegrounds_seats.loadout` (R9962000): what the seat wears while its game runs, null for the defaults.

Migration 0097 adds `duos_match_checkpoints` (#4169), 0042's table for a co-op or 2v2 match: at most one
row per live match, the `DuosState` its actor held after one log row, written by the restart drain and
after every `MATCH_CHECKPOINT_MIN_ACTIONS`-th row while the match is played, and read by the next
rebuild. A table of its own, since 0042's rows reference `matches`. It holds all four hands and
libraries, so it is server-only like `duos_matches` (RLS on, no policy, no grant). It is written only
while the match has no `ended_at` and its log holds that row, replaced only by a later seq, and deleted
by `duos_matches_finish`; the retention purge never meets one. A catalog retcon leaves it on the old
version, so the next rebuild refuses it as `catalog` and folds the whole log.

Migration 0098 only adds three indexes (#4468). `player_stats_public_games_idx` is keyed on
`player_stats_list_public`'s `order by`, expression for expression, and partial on `is_private = false`, so
`GET /api/stats/players` walks it in order and stops after its page instead of sorting every public row
(R654, R3911000); a change to that `order by` needs a migration that rebuilds it.
`jlore_grants_profile_reason_at_idx` and `fleet_track_grants_profile_reason_at_idx` on
`(profile_id, reason, at)` let `game_jlore_totals` and `fleet_get`, the payout's and the daily-cap reads' day
sums (R1483000), read one day of the account's `game` rows, not its whole history.
`tests/sql/01_schema_invariants.sql` CHECK 26 and CHECK 27 plan them with sequential scans off, and fail
when the list sorts or a ledger filters the day.

Migration 0100 gives a daily seat 0012's rule for a 1v1 seat (R4621000), as 0051 gave a co-op seat.
`daily_games.p1_profile_id` and `p2_profile_id` become nullable and `on delete set null`, replacing 0089's
cascade, so a deleted account's seat on a finished daily game empties while the game stays on the other
player's Daily screen, its board, result and replay opening as before. It adds no check: the game's
`matches` row already refuses emptying a running game's seat (`matches_seats_filled_unless_over_check`,
R3727008). Both stores read an emptied seat back as `""` (`remove_daily_rows` empties it in memory), and
`daily::games` names such an opponent with empty fields and never looks it up.
`tests/sql/53_daily_games.sql` checks the keys, the emptied seat and the running game's refusal.

Migration 0101 only adds five indexes (#4712), for three reads that read rows they threw away, and the reaper
gets a read of its own. `replays_list_with_modes` (`GET /api/replays`) finds its page
first, one arm per seat, each walking `matches_p1_over_ended_idx` or `matches_p2_over_ended_idx` (a seat, then
the list's `order by`, partial on `status = 'over'`) in order, keeping the rows strictly below the page's
keyset cursor (`ended_at`, then `id`) and stopping after `limit` rows, and joins
only the page; it answers `ReplayListRow`, the seats, catalog version, ranked flag, portraits, result, log length
and mode the route reads, never a deck, board, loadout or win-rate snapshot (a change to that `order by`
needs a migration that rebuilds both indexes). `replays_recent_people` (`GET /api/friends/recent`, R8805000)
walks the same two indexes, each seat's arm taking at most its newest `RECENT_OPPONENTS_LOOKBACK` finished
matches before it leaves out ranked games and those a bot token drove (`matches.loadouts`), so an account whose
bot plays thousands of games costs a bounded read; `tests/store/admin_plans.rs` holds its generic plans. `results_record_for` (`GET /api/profile`) sums one count per seat,
each read from `results_p1_record_idx` or `results_p2_record_idx` alone, the second leaving out a row that seats
the player twice, as the `or` it replaces counted such a row once. It takes away the games a bot token drove
(R8984000), each seat's rows joined to the matches `bot_arena_matches` and `bot_people_seats` name, and reads
none of that for an account with no row in them: on 20,000 arena results about 11 ms against 2.4 ms before, and
an account with no bot costs what it did. `results_recent_opponents` (the ladder-bot fallback) leaves the same
games out. `last_boards_sample_others` (every match
start, R678) takes the boards from a random key on in profile order through `last_boards_server_sample_idx`,
topped up from the lowest id, instead of sorting every board at random: a sample less even, which its doc
comment weighs. The reaper reads `matches_past_ceiling`, the live matches past their ceiling through 0004's
`matches_status_ceiling_at_idx`, rather than every live match and win-rate snapshot every
`MATCH_REAPER_INTERVAL_SECONDS`; `matches_live` stays a restart's recovery. On synthetic data (300,000 finished
matches, 11,000 of them one player's) the list's page went from about 150 ms to under 2 ms, the record from 8 ms
to 2 ms, the sample from 4 ms to under 0.1 ms and the reaper's pass over 400 live matches from about 150 ms to 2 ms.
`tests/sql/01_schema_invariants.sql` CHECK 29 holds each index to its shape and plans each read with sequential
scans off.

Migration 0112 only adds `profiles_username_key_c_idx` (#6080, R6080000), `(username_key collate "C",
coalesce(username_tag, 0))`, for the dev dashboard's player search (`profiles_search_username`). Under the
database's own collation (postgres:16's default is `en_US.utf8`) neither a `like` prefix nor a range can seek
0028's `profiles_username_unique`, and a bound `like` pattern seeks nothing in a generic plan, so the search reads
the range `>= prefix` and `< prefix || U+10FFFF` under the C collation and orders by the index's own expressions,
walking it in order and stopping after the page. It costs one more index entry per profile, written on every new
account and every username change, and its build holds a SHARE lock on `profiles` (sign-ups and username
changes wait) for as long as it takes. Measured on postgres:16 with 100,000 profiles, half of them named and half
`Player#n`: 3,178,496 bytes (about 32 bytes a profile, beside the 15.8 MB table), built in 60 ms on the test
container's in-memory data directory with fsync off, so a lower bound for a real disk.
`tests/sql/01_schema_invariants.sql` CHECK 30 holds the index to its shape and `tests/store/admin_plans.rs` the
search's and an account's matches' generic plans to their indexes.

Migration 0104 drops `cards_tags_check` (R5435000), the closed tag list 0002 added and 0010, 0015, 0020, 0026,
0030, 0043, 0058, 0065, 0069, 0070, 0083, 0088, 0099, 0102 and 0103 each put back with their patch's tags.
`seed-catalog` checks each entry's tags against the engine's `Tag::ALL` before it connects, so a new tag needs no
migration. It rewrites no row; 0003's Token rule and 0084's Legacy rule still read the column.
`tests/sql/01_schema_invariants.sql` CHECK 18 checks the constraint is gone and that a tag no migration names is
accepted.

Migration 0105 adds `stats_totals_generation` and `stats_answers` (R5364000) and only adds objects:
`stats_totals_generation` is one row (`singleton`, held true by its check), seeded at 0, its `generation`
bumped by `stats_totals_add` as each fold's last statement; `stats_answers` one row per kept public answer of
the card statistics, keyed by route and query, its `body` the bytes the route sends (`bytea`, compressed at
rest by TOAST), beside the generation, catalog version and build it was built from and `built_at`. RLS is on
with no policy and no grant on both, as the totals: the server alone reads and writes them.
`tests/sql/59_stats_answers.sql` holds the bump and the write to their shapes.

Migration 0106 adds `card_tallies` (R5366000) and drops `card_totals.stats`: keyed as `card_totals`, it holds
the fourteen breakdowns of a `CardStats` as `<name>_games`, `_wins` and `_draws` (`integer`), each swing tally's
played, acting and facing sums as a `bigint[]` of `CARD_TALLIES_SWING_SLOTS` (44) slots (`[turns, Σq]` per bucket
from -10 to 10 but 0, then the three moments and the cluster, null when empty), its made-acting map (`jsonb`)
and held-acting turns, and the card's choices (`jsonb`), with `fillfactor` 80 so a fold's update stays on its
page. A fold adds to them with one `insert … on conflict do update` and the two pure additions
`app.card_tallies_sums_add` (slot by slot) and `app.card_tallies_jsonb_add` (key by key, a rolled outcome's
newest words kept), both saturating at the `bigint` bounds. The back-fill moves every row's `stats` in one
statement under an exclusive lock on `card_totals`, then drops the column: on 400,000 synthetic rows of staging's
shape (345 MB of `stats`) the file ran in about 10 s on postgres:16, and `card_tallies` took 188 MB. A binary from
before it waits on the lock and then fails on the missing column, so its fold rolls back whole: a live record is
filed again by R1596000's sweep, a gather batch must be run again, and its snapshot load fails until it is
replaced. The column's bytes stay in `card_totals`' files until a `vacuum full public.card_totals`, a person's
call. RLS is on with no policy and no grant, as the totals; `tests/sql/60_card_tallies.sql` holds the upsert's
additions, the slot check and a re-apply.

Migration 0107 adds the rolled-up card totals (R5368000), and rolls nothing up itself. `card_rollups` is keyed as
`card_tallies`, its `patch` a play version's first version, with `card_tallies`' 53 tally columns in their order
and `card_totals`' `turns` and `co`; `card_thin_tallies` is keyed as `card_tallies` with the 42 breakdown columns
alone. The retention loop's `stats.roll_up` step (`api::stats::roll_up_totals`) rolls up every shipped version
before the run `snapshot_filing` keeps, oldest first and `STATS_ROLL_UP_VERSIONS_PER_PASS` a pass, each under
the fold's advisory locks of that version in a transaction of its own: the tallies are added in SQL as a fold
adds them, the drills read back and added by `CardTotal::add` (co-played cards cut to `CO_PLAYED_KEPT`), then
the version's `card_tallies` and `card_totals` rows are deleted. A load reads beside `card_tallies`, in one
statement, `card_rollups` when it reads every patch and files or merges the play versions
(`CardRows::reads_rollups`), and `card_thin_tallies`, under each rolled version's own patch, for any other read:
one that names its patches, or keeps every total under its own patch (the admin scripts'). A binary from before 0107 reads neither: while it serves, during a deploy, its versions table
misses the versions already rolled up. A retcon after 0107 renames both tables' patches and every rolled row's
co-played record ids (`crates/tools/src/retcon.rs`). `tests/sql/61_card_rollups.sql` holds the upserts'
additions, the checks and a re-apply.

Migration 0112 only adds an index (#6466), and `pg_trgm` in the `extensions` schema when the database has
none (an existing `pg_trgm` stays where it is; the index looks its operator class up). A search of
`GET /api/stats/players` (R1436) is its own statement, `PLAYER_STATS_SEARCH_PUBLIC_SQL`, matching
`username_key || coalesce('#' || username_tag, '')` by a `like` whose `\`, `%` and `_` are escaped
(`like_substring`), so it holds the same rows `position()` did; `profiles_username_search_trgm_idx`, a GIN
trigram index keyed on that expression as the statement spells it, answers it, where `position()` walked
0098's index row by row until the page filled. The page with no term is the other statement,
`PLAYER_STATS_LIST_PUBLIC_SQL`, and still walks 0098's index. Each has an `_AFTER_SQL` twin for a page
after a cursor (R6388000), so four statements in all, built from one macro; none is a `$1 is null or …`
catch-all, whose generic plan neither index serves (R5369000). The index serves a role that bypasses RLS, as
`service_role` does: `like` is not leakproof, so under an RLS policy Postgres filters `profiles` first.
`tests/store/player_stats_plans.rs` plans all four statements generically and CHECK 26 the two first pages
with sequential scans off; a change to the searched expression needs a migration that rebuilds the index.

Migration 0113 keeps All Random's format (R6370000): `tickets.format_pick` and, on an open room's row,
`matches.room_format_pick` hold a pick (`'all'`, `'random'` or a format's id), and `matches.format` the format
the match was dealt in (`'all'` for every set, never `'random'`), which `stored_fold_args` and the record's fold
hand the game (R6369000). Each is `text not null default 'all'`, so an older row, and one an older server
writes during a deploy, reads every set; the checks hold the shape without naming a format, and the store
refuses an id this build does not know rather than read it as `'all'`. A daily seek's pick rides in its
`daily_invites.choice`, read by the seek's peek and claim. `tests/sql/64_formats.sql` holds the checks and a
re-apply.

Migration 0115 only adds `notifications_lobby_invite_subject_idx` (#7238, R5476000), `(subject)` partial on
`kind = 'lobbyInvite'`, for the read that finds a lobby's invited friends when its host closes it or starts its
game (`notifications::store::INVITEES_SQL`, from `lobby::tell_invite_gone`). 0093's indexes all lead with
`profile_id`, `actor_id` or `created_at`, so that read walked every account's feed. The index is partial on the
query's literal `kind`, so a generic plan matches it too, and the query compares with `subject = $1` rather than
`is not distinct from`, which is no btree operator; the bound lobby code is never null, so both keep the same
rows. Only lobby-invite inserts pay to write it, and its build holds writes to `notifications` (no
`concurrently`: the runner applies each file in a transaction) for as long as it takes over those few rows.
`tests/sql/01_schema_invariants.sql` CHECK 32 holds the index to its shape and the read's plan to a seek on
`subject`, and `tests/store/notifications_plans.rs` holds the read's generic plan to the same seek.

Migration 0116 only adds `quest_grants_profile_change_reason_at_idx` (#7237), `(profile_id, change, reason,
at)`, for the count of the day's quest replaces (`economy::store::QUESTS_REMOVED_COUNT_SQL`, from
`replaces_left`, which `GET /api/quests` and every replace ask; R2210000). `quest_grants` had only
`(profile_id, id)` (0045), so that count read every quest row the account ever wrote, each game's `progressed`
rows among them, and filtered by change, reason and day. The three equalities lead and `at` comes last, so both
of the day's bounds are a range of the index. It is not partial on `change = 'removed'`: the query binds change
and reason, and a generic plan cannot prove a partial index's predicate from a bind, as 0098's daily pay indexes
are not. `quest_grants_profile_idx` stays for the reads in `id` order. Its build holds writes to `quest_grants`
(no `concurrently`, as 0115). `tests/sql/01_schema_invariants.sql` CHECK 33 holds the index to its shape and the
count's plan to both day bounds in its `Index Cond`, and `tests/store/quest_plans.rs` holds the count's generic
plan to the same.

## Tests

```
cargo test -p jackioh-server                          # the whole suite, on the in-memory store and fixture auth
cargo test -p jackioh-server --test server actor::    # one area of the general binary: api::, actor::, bots::, loops::
cargo test -p jackioh-server --test server_store store::   # the store suite, on the in-memory store
cargo test -p jackioh-server --test stats_memory           # what one kept card total costs, heap included (#5129)
cargo test -p jackioh-server --test stats_memory_sequence  # the card statistics' memory on a production-sized store (#8053)
cargo test -p jackioh-server --test stats_memory_versions  # the play versions' load's memory beside production's created tokens (#8340)
sh crates/server/tests/sql/run.sh                     # schema, RLS and trigger invariants (Docker)
sh crates/server/tests/db/run.sh                      # the store contract against Postgres (Docker; KEEP_DB=1 keeps it; DB_SHARDS=n databases at once, 3 by default)
node crates/server/tests/load/battlegrounds.mjs       # Battlegrounds' load test, on the release build (below; not in CI)
sh crates/server/tests/deploy/rehearse.sh             # the container's boot rehearsed: the image, a non-superuser migration, a production boot (Docker)
```

Two main binaries: `tests/server.rs` is the general one over `tests/{api,actor,bots,loops,support}/`, and
`tests/server_store.rs` the store's, over `tests/store/` and `support/test_app.rs` alone, so that
`tests/db/run.sh` builds and links only that, the engine, the cards and the AI at opt-level 0 through its
`PROFILE_FLAGS`, which each of its `cargo` calls repeats, each finding the build fresh because every root
`build.rs` hashes exists (#3162, #3410, #3436). CI's `db (store contract)` job compiles nothing: it runs the
binaries `rust (build tests server)` compiled, through `STORE_PREBUILT=1` (#9802). A
`store::` test lives in `server_store` only, and every other area in `server` only. `tests/stats_memory.rs`
(#5129) stands alone because its allocator counts what each thread holds: it holds a kept card total's cost,
heap included, to a budget, and the count would slow every other test in the binary that holds it. So does
`tests/stats_memory_sequence.rs` (#8053), one test, whose allocator counts every thread's bytes, as the loads
cross threads: it seeds about 630,000 card totals into the fake store, reads what the bot's card-sets reader
and a `/stats` reader read, and holds what the statistics hold and peak at above the store under
`CARD_STATS_MEMORY_BUDGET_BYTES`. `tests/stats_memory_versions.rs` (#8340), one test likewise, seeds the
same store and production's created tokens beside it, about 576,000 more card totals, gives the newest
version's deck cards choices of production's weight (R8340001), and holds what the play versions' tables and
the Hall of Fame hold and peak at under `PLAY_VERSIONS_MEMORY_BUDGET_BYTES` (R8340002), their answers the same as with neither. `tests/stats_memory_files.rs` (R8340003) reads them instead off the statistics files of four such
versions, under `STATS_FILES_MEMORY_BUDGET_BYTES`, answering as the store does without the tokens and choices. All three seed through `tests/support/stats_fixture.rs`, which holds the counting allocator. The
fake store shares its statistics totals with a transaction's snapshot
(`Arc`), and its load files each row as it reads it, as Postgres does, so neither copies the table. CI's three
server groups split the suite by test name (.github/ci/rust-test.toml says how), so only
the lib and `server` hold tests whose path has `api::`, and only `server` ones with `api::practice::`.
`support/test_app.rs` builds a test `App` on `Db::Fake` and `Auth::E2e`; `support/deps.rs` re-exports it and calls the router with
`tower`'s `oneshot`;
`support/engine.rs` installs test cards (`test-prompt-self`, `test-prompt-enemy`, `test-lethal`)
through the engine testkit's override; `support/socket.rs` is an in-memory socket; `support/store.rs` holds
the helpers every file shares (the fake store: `fake`, `fake_ref`, `fake_lock`, its tables `table` and
`fake_read`, its faults `fail_on` and `stop_failing`; one store call in its own transaction: `q!`, `store!`,
`try_store!`; `to_json`, `from`, `uuid`, `hmac_sha256_hex`); time is `tokio::time::pause()` and that
module's steps (`advance`, `advance_and_yield`, `sleep_settled`). `support/engine.rs` also gives the
catalog's playable ids (`playable`). `tests/support/shared_helpers.rs` (#2385) fails a file under
`actor/`, `api/`, `bots/`, `loops/` or `support/` that defines its own copy of one.
The fake store is strict where Postgres is strict (a
transaction restores every table when it fails, claims are single-shot). `tests/store/contract.rs`
runs every case against `Db::Fake` always and against `Db::Pg` when `DATABASE_URL` is set, which is
what `tests/db/run.sh` sets, so a change to the store goes there. RLS and triggers are a property of
real Postgres, so only the three Docker suites check them (CI's `db` job).
`tests/store/stats_plans.rs` seeds the statistics' tables and holds each read's generic plan to its key (R5369000).
`tests/store/admin_plans.rs` does the same for the dev dashboard's player search and an account's matches (R6080000),
for Recently played's read (R8805000) and for a replay page open's (R768).
`tests/store/notifications_plans.rs` does the same for a lobby's invitees (R5476000).

`actor::perf` (#3429) plays random-policy matches at once through the actor on the in-memory store, on
a runtime of `SERVER_PERF_WORKER_THREADS` workers. Daily, `perf_server_holds_its_budgets` holds the
median action's `submit` round trip (answered only after both seats' views are pushed) to
`SERVER_PERF_BROADCAST_MS_BUDGET` and the matches finished per second to
`SERVER_PERF_MATCHES_PER_SECOND_FLOOR` (`config.rs`'s `SERVER_PERF_*`) and prints its table; per pull
request `perf_server_smoke_plays_matches_at_once` plays `SERVER_PERF_SMOKE_MATCHES` with no budget. It
is this binary's only daily test: a second `#[ignore = "daily: …"]` here would run beside it under
`--ignored` and skew its clock.

`tests/load/battlegrounds.mjs` (#9265) loads a server with live Battlegrounds lobbies beside All Random duels, played
over the real sockets on a Postgres 16 of its own, by people who take a person's time. The server runs in a CPU group of
half a CPU, production's `standard-1`, with 3 ms to its database and back (`--cpu`, `--db-ms`; the group needs root on
Linux). Build first (`cargo build --release -p jackioh-server`), then, from the root:

```
node crates/server/tests/load/battlegrounds.mjs --ranked 5 --custom 5 --duels 10 --seconds 60
```

`--ranked` counts lobbies of eight people, `--custom` ones of one person and seven bots, and `--ranked 0 --custom 0` is
what the duels feel alone. The first games are rushed to every stage of a game before anything is measured, about a minute.
Every person and ladder bot owns and wears a cosmetic of every slot, on the account and on each of the mode's cards
(R9962000), and a run in which no frame carries any fails.
It prints the server's CPU and memory, the database's delay as the server itself measured it (`db.round_trip`), and the
median, 95th and 99th percentile and most of: an action until its `ack` (refused ones apart), everyone's last Ready
until the fights are there (`fights`: all four are made and the lobby is saved), until the next shop, and until the end
of a ranked game, whose ratings, statistics and pay are written first.
`--flood 10` adds a lobby of eight people who each freeze and unfreeze their shop ten times a second, at round 8 and on
(R9265002). `--pace 4` plays the lobbies four times as fast, so 50 of them, `BG_LIVE_GAMES_MAX`, load it as 200 would. What it
measured is in R9258005. Nothing else that is busy may run beside it.

`tests/export_config.rs` writes `apps/web/src/wire/serverConfig.ts`, the constants the client and e2e
read; CI fails when a run changes it.
`tests/export_cosmetics.rs` writes `apps/web/src/wire/generated/cosmetics.ts` from `cosmetics.json`,
the card and deck slot cosmetics, the full arts and the portraits, the registry `crates/shared/src/cosmetics.rs` checks (R1295000, R1297000, R1313000, R1827000), and beside it
`cosmeticNames.ts`, their names, a module of its own so the first load has none (#3499), and `cosmeticOffers.ts`, each version's offered cards (R2725001), a module of its own so the client loads it after its first paint (#4714); CI fails when a run changes any of them.

## Conventions

- Server numbers live in `config.rs`, rules numbers in `crates/engine/src/config.rs`; nothing else
  states a number (CLAUDE.md rule 9).
- Logs are `tracing` JSON lines to stdout with stable `event` names (`server.listening`,
  `api.forwarded_for`, `match.fold.errors`, `game.record.failed`, …).
- A socket's address carries no secret in a log: no line holds a request's query (#4017), and the server
  reads no credential from it (R1379000, #7257).
- Anything the spec does not decide is marked `// NOT IN SPEC:` where it is decided.
- An awaited future larger than `clippy.toml`'s `future-size-threshold` (16 KiB) is boxed (`Box::pin(…).await`); `clippy::large_futures` (`src/lib.rs`) fails CI's clippy on one that isn't. CI's e2e server is built at opt-level 0 (`ci.yml`'s `rust (release build jackioh-server)`), where a handler's stack frame holds each future it awaits inline, and the daily sweep's chain of 60 KB futures overflowed a tokio thread's 2 MiB stack in `53-daily-time-up.cy.ts` (#8504).
- Symmetric encryption is an AEAD (AES-GCM or ChaCha20-Poly1305, through `ring`), never CBC or another
  bare block mode, whose padding errors decrypt a ciphertext byte by byte; today Web Push's
  `aes128gcm` (`daily/webpush.rs`) is the only one. Nothing parses XML from a player or another
  service; a parser that ever does disables DTDs and external entities (XXE). `tests/api/dependencies.rs`
  keeps both kinds of crate out of `Cargo.lock` (#4006, #4007).
- A secret a caller sends (an unsubscribe token, a key, a password, a bearer token) is compared in constant time
  or looked up by its keyed hash, never compared with `==` or `!=`, which stop at the first wrong byte, so response times would
  leak it byte by byte. In code that is `api::crypto::constant_time_eq` (`subtle`; `ring::constant_time` is deprecated) or
  `hmac`'s `verify_slice`; otherwise the store looks it up in SQL (Comparing secrets lists each). `tests/api/secret_comparisons.rs` fails on `==` or
  `!=` beside the name of a hash, token, pepper or password in `src/` (#4014).
