# `jackioh-wasm`

The engine, the cards, the AI, the validator and the dungeon run compiled to WebAssembly for the
web client: hotseat, practice, the tutorial, the deck builder and the dungeon run screen run them in
the browser. JSON strings in, JSON strings out; nothing else crosses. The state is the `GameState`
JSON object, which the client keeps behind its opaque `EngineState` brand (CLAUDE.md rule 7) and
hands back on every call; a run's `RunState` crosses the same way, as plain JSON the client hands back.

## The bindings (`src/lib.rs`)

| Binding | Answers |
| --- | --- |
| `init()` | installs the panic hook and calls `jackioh_cards::register_all()` |
| `catalog()`, `catalog_version()` | the compiled-in catalog and its version |
| `catalog_at(version)` | R8355000: `CardDefs` for a catalog version: the build's own, a carried version's, or `null`; the practice worker's defs for a puzzle on an older version |
| `puzzle_judge(puzzle, log)` | R8352004, R8355002: the judge's `PuzzleVerdict` on a puzzle's log, under the puzzle's catalog version (`jackioh_run::puzzle::judge`) |
| `carried_versions()` | R767000: the older shipped versions it carries for replays, oldest first (from `crates/cards/build.rs`'s `BROWSER_CARRIED_FROM`) |
| `create_game(args)`, `begin_game(state)`, `reduce(state, action)` | a `GameState`, then `ReduceResult`s (`{ state, events, judged?, error? }`, `judged` being what the judge decided, which a log keeps with the action, R9991001) |
| `legal_actions(state, player)`, `view_for(state, player)`, `seat_to_act(state)` | as the engine's |
| `hash_state(state)`, `fold(args)` | the state hash, and a log folded (`{ state, errors }`) |
| `replay_open(args, record)`, `replay_page(checkpoints, seat, from, count)` | R768's `ReplayOpen`, then `ReplayPage` |
| `last_board_for`, `seat_played_by` | as the engine's |
| `combat_forecast(state, seat)` | R3100000: `{ attacks, lethal }`, what each attack `seat` may declare would do (the damage after Armor and Divine Shield, the strike back, whether it kills, whether the attacker lives, whether the shield breaks, a Cleave attack's splash on each neighbour and a Trample attack's overflow onto the hero, R4290000) and whether the attackers that reach the enemy hero finish it, as the board shows it (`jackioh_engine::combat_forecast`); the practice worker asks it of a tutorial lesson's game, and the coach names its attacks by it. |
| `deal_emote_hand(seed, seat)` | `EmoteId[]`: the seat's hand of eight emotes for that seed, as the server deals it (R1341), for hotseat and practice |
| `ai_to_act(state, seat)`, `ai_decide(state, seat, options, deadline_ms)` | the AI; `options` is `{ rngSeed, rngCursor, budget?, difficulty? }` (`difficulty`: the strength in Jlore Jlards, R10374003), the answer `{ decision, rngCursor }` |
| `lethal_hint(state, seat, deadline_ms)` | R2102000: whether `seat` has a sure win this turn by what it can see (`jackioh_ai::lethal_hint`), for the practice AI's lethal hint; a search still running at `deadline_ms` (as `ai_decide`'s) answers no |
| `build_ai_deck(options)` | `{ deck, rngCursor }`; `options` is `{ rngSeed, rngCursor, size }` and `AiDeckOptions`' own keys, `leanSet` among them (R1370) |
| `choose_action(state, seat, rng_seed, rng_cursor)` | spec §10.7's random policy, `{ action, rngCursor }` |
| `validator(call, input)` | one of the validator's functions (`validateDeck`, `validateTrio`, `checkDeckDraft`, `checkImportRoom`, …) by name |
| `host(call)` | #3101: one call of `jackioh-shared`'s match host machine (the clocks, the disconnect grace, the rematch offers and the aim relay as one pure state machine): a `HostCall` (`{ "call": "stepDuel", "host": …, "event": …, "now": … }`, or `stepDuos` for the co-op host, whose answer is `steppedDuos`), answered as a `HostAnswer` (`{ "answer": "stepped", "host": …, "outputs": [ … ] }` or a read; the rematch and Play again books' calls answer their next state). The host holds the `DuelHost` and passes the time in (`crates/shared/README.md`, the host contract); the outputs are timers to set, messages to send, rows to append and moves to decide, carried out in order. #3099: the practice session rides it too, as `{ "call": "practice", "op": … }` (a `PracticeCall`: `start`, `resume`, `step`, `replays`, `replay`), answered as `{ "answer": "practice", "reply": … }`: a game against the AI seat as a `PracticeHost` the caller holds, whose outputs are the page's snapshot, the AI's move to decide, the save and the kept game to write; the web's practice worker (`apps/web/src/practice/driver.ts`) drives it |
| `bots(call)` | #3103: the ladder bots. `bots` is one call of `jackioh-shared`'s decisions around a bot (the pool's size and who grinds, a new bot, its decks and trio, the empty-queue pairing, a Conquest series pick, the cosmetics it wears): a `BotCall` (`{ "call": "chooseBot", "ticket": …, "bots": …, … }`) answered as a `BotAnswer`, over plain records the host read from its store. A bot at a seat is the machine's (`host`): its pace, aim, emotes and habits come out as its timers and actions. |
| `load_language(language)` | R9596000: keeps a language that is not compiled in (`crates/cards/languages/<tag>.json`) for every later `face` and `game_log` call in its locale; until then such a call reads in English |
| `face(call)` | #3106: one call of `jackioh-shared`'s card face model (`crates/shared/src/face`): a `FaceCall` (`{ "call": "card", "source": …, "locale": "zh-CN" }`, or `live`, `view`, `named`, `text`, `wordDiff`, `upgrades`) answered as a `FaceAnswer` (`{ "answer": "face", "face": … }`, `faces`, `rich`, `diff`, `lines`, `noFace`). The catalog is the one `init` registered and the locale an argument, so the answer is final text as spans in the reader's words (`crates/shared/README.md`, the host contract). |
| `game_log(call)` | #3108: one call of `jackioh-shared`'s game log (`crates/shared/src/log`): a `LogCall` (`{ "call": "view", "view": …, "locale": "zh-CN" }` or `gap`) answered as a `LogAnswer` (`{ "answer": "lines", "lines": [ … ] }`, a line or `null` for each event of the view's window, or `{ "answer": "line", "line": … }`). The catalog is the one `init` registered and the locale an argument, so each line is final text as spans in the reader's words, naming only what the view lets its viewer read (`crates/shared/README.md`, the host contract). |
| `constants()`, `engine_tables()` | every rules, AI and run number a client reads, as one flat object (#3093): the AI budgets, shadow-ban ids and deck builder's numbers (`AI_BUDGET`, `AI_GATE_BUDGET`, `SHADOW_BAN_IDS`, `FIXTURE_BANNED_IDS`, `FIXTURE_GATED_SETS`, `AI_DECK`), `RUN` (`run_constants`'s object) and each constant of `apps/web/src/wire/engineConfig.ts` under its own name (`DECK_SIZE`, …), so a host restates none (CLAUDE.md rule 9); the three Call to Chaos tables (Core's, Classic+'s and Meditative's) and the Heroic Power table the web's tests check the card text against (`wire/engine.ts`'s `subsystems`) |
| `preview_sets(sets)` | R1400, R1420: treat `SetName[]` as shipped for the module's life (the dev hotseat's E2E injection); a module built without the `preview` feature refuses any set |
| `duos_create(options)`, `duos_begin(state)`, `duos_reduce(state, action)`, `duos_legal_actions(state, seat)`, `duos_view_for(state, seat)` | #936: the Duos wrapper for `/dev/duos`: a `DuosState` (its four decks and handicaps checked first, as `create_game`'s setup is), then `{ state, events, error? }`, `DuosActionBody[]` and `DuosView`; the seat crosses as its string (`"a1"`). Built only with the `duos` feature (the dev server's build only: `JACKIOH_WASM_DUOS=1`, off by default); without it each throws the reason |
| `craft_preview(recipe, cost, prompt)` | ME-CRAFT (Meditative #17, R880): the engine's own verdict on a recipe — a `CraftPreview` — so the block editor shows what the reducer will say; `prompt` is the open prompt's `{ craftMode, craftOffer }`, its frame, points (R3043000) and offer (R1563007) |
| `ai_competence(cardId)` | R6823000: a card's AI competence for the card statistics (SPEC §9.11), `jackioh_ai::ai_competence`: `{ percent, level, levelPenalty, sweep, sweepPenalty }`, `null` for a definition with no figure (a fused or crafted one) |
| `run_content()` | `RunContent`: `run_catalog_content` over the compiled-in catalog |
| `run_content_at(version)` | R3496000: `RunContent` for a catalog version: the build's own, a carried version's, or `null` when this build carries it no longer |
| `run_check_setup(setup, unlocks, content)`, `run_create(setup, unlocks, content)` | whether the setup may start a run (`null`, or the reason), then the run's `{ state }` |
| `run_reduce(state, content, action)`, `run_fold(file, content)` | the run after one action, or a run file folded from its start: `{ state }` |
| `run_fight_setup(state, content)` | the fight being played (`RunFightSetup`), or `null` outside one |
| `run_score(state, content)`, `run_embers(score)`, `run_max_hp(state, content)`, `run_shop_prices(state, content)` | the run's score, the Embers a score pays, the run's max HP, what a shop's services cost |
| `run_slot_fill(starter, level, content)` | R5737000: each slot's count of the deck's cards, from Common to Anything, as the run places them; the start screen's meter |
| `run_level_cost(level)`, `run_constants()` | the Embers one level costs (or `null` at the top), and the run's numbers the screens show |
| `run_seed(source)`, `run_daily_seed(date, n)` | a seed of capital letters, or the daily run's seed |
| `assault_day_seed(date)` | `"2026-11-23"` -> `"assault-2026-11-23"`, or refused |
| `assault_week_start(date)` | R9498000: `"2027-01-03"` -> `"2026-12-28"`, the Monday of the date's week, which the client deals, or refused |
| `assault_catalog_content(catalog)`, `assault_placeholder_content(catalog)` | the set's cards by tag + assault.json, or shipped stand-ins until the release |
| `assault_content()` | `AssaultContent`: `assault_catalog_content` over the compiled-in catalog since the release (R4597000); `assault_content_at` answers it for a carried version too |
| `assault_content_at(version)` | R3496000: `AssaultContent` for a catalog version: the build's own, a carried version's, or `null` when this build carries it no longer |
| `assault_day(date, content)` | `AssaultDay`: the day's deal (20 levels and their escalations), or refused |
| `assault_create(setup, record, day)` | `{ state }` for an attempt started, `{ error }` for a setup the attempt refuses |
| `assault_reduce(state, day, action)`, `assault_fold(file, day)` | the attempt after one action, or an attempt file folded from its start: `{ state }` |
| `assault_fight_setup(state, day)` | the fight being played (`AssaultFightSetup`), or `null` outside one |
| `assault_fight_report(game, human)` | the `FightOver` a finished fight sends: `{ action }` |
| `assault_record(record, state)`, `assault_constants()` | the week's record folded with the attempt's progress, and the mode's numbers the screens show |
| `assault_day_deck(date)` | `string[]`: practice's fresh random deck for a human (R258's draw, `banned: []`), seeded `{day seed}-deck`, no lean (IA5) |
| `battlegrounds(call)` | #9260: one call of Battlegrounds (`crates/run/src/battlegrounds/call.rs`): a `BgCall` (`{ "step": { "state": …, "entry": … } }`, or `content`, `constants`, `create`, `bots`, `view`, `allReady`, `fight`, `replayCombat`, `puzzleVersion`, `puzzleTurn`, `puzzleTable`, `puzzleFight`, `puzzleVerdict`) answered as a `BgAnswer` (`{ "answer": "state", "state": … }`, `{ "answer": "refused", "refusal": … }`, …). The module parses the content once and keeps it; `replayCombat` needs only the fight's input. |

A binding returns `Err(JsError)`, which JavaScript sees as a thrown `Error` with the engine's message,
where a JSON argument does not parse or the setup is refused (a deck or handicap `create_game` will
not take). `reduce` never throws on an illegal action: its refusal is the result's `error`. The run
bindings work the same way: a run-rule refusal is a returned `{ "error": "…" }` value, never thrown —
except `run_check_setup`, whose refusal is the returned reason string (`string | null`). A fight the
game has not finished reports `{ "error": "…" }` from `assault_fight_report`, as an illegal action reports
`error` from `reduce`.

The pure crates never read a clock (CLAUDE.md rule 4). The AI's wall-clock cap is this crate's:
`ai_decide` gives `decide` a `should_stop` that compares `js_sys::Date::now()` with `deadline_ms`
(`deadline_ms <= 0`: no clock), and a `wrap_up` that fires `AI_WRAP_UP_SHARE` of the way from the call to
`deadline_ms`, past which the beam explores no further (R3498000, `core`'s `SearchClock`).

## Build and the client's seams

`scripts/build-wasm.sh` builds the module in release for `wasm32-unknown-unknown` and runs
`wasm-bindgen --target web --omit-default-module-path` into `apps/web/src/wasm/pkg/` (gitignored), then
writes `jackioh_wasm_bg.wasm.br`, the module brotli-compressed: at quality 11 for a player's build
(`JACKIOH_WASM_PREVIEW=0`), at 5 for every other. The page loads only the `.br` (#3183): the site Worker
serves it with `Content-Encoding: br` (apps/edge), so the browser decodes it as it arrives and
`instantiateStreaming` compiles it while it downloads, and the built site holds no file near Cloudflare
Workers' 25 MiB cap on one asset (`apps/web/scripts/check-assets.mjs` refuses one). The `.wasm` stays in
`pkg/` for the unit tests, which instantiate it from its bytes. It adds the target and
downloads the pinned `wasm-bindgen-cli` (the same version as the crate, `=0.2.129`) only when they
are missing. `apps/web/package.json`'s `predev`, `prebuild`, `prebuild:staging`, `prebuild:e2e` and
`pretest` run it. By default it builds with the `preview` feature (the engine's testkit, for
`preview_sets`, R1400); `prebuild` and `prebuild:staging`, the production and staging bundles', set
`JACKIOH_WASM_PREVIEW=0` and build without it. The `duos`
feature (#936's Duos bindings, which only the development-only `/dev/duos` calls) is off by default
and on only for `predev` (`JACKIOH_WASM_DUOS=1`), so no other module, the one a player loads
included, carries them. Test and lint builds still compile the real bodies: this crate's
dev-dependency on `jackioh-wasm-core`'s `duos` feature (`Cargo.toml`, held by
`crates/scans/tests/acceptance.rs`) turns it on for every test build, while every module
`scripts/build-wasm.sh` makes still builds the stubs.

It keeps nothing between builds itself: both deploys build on GitHub's runners, whose setup action
restores `target/`, so cargo rebuilds only what changed.

`apps/web/src/wasm/index.ts` is the only caller: `loadWasm()` (or `loadWasmSync(bytes)` under jsdom)
and one typed function for each binding the client calls, named as the TypeScript engine named it.
`apps/web/src/wire/` maps the client's `@jackioh/*` imports onto those functions and the generated
types (`apps/web/README.md`).

```
sh scripts/build-wasm.sh
cargo build -p jackioh-wasm --release --target wasm32-unknown-unknown
```

## The shared bodies (`core/`, #1505)

`crates/wasm/core` (`jackioh-wasm-core`) holds the JSON helpers, the state cache, the setup check and
every binding's work as `Result<String, String>` (or `Result<bool | (), String>`) functions;
`src/lib.rs` keeps only the wasm-bindgen wrappers, the panic hook and the clock. Beside the state cache, a content
cache keeps the last two dungeon-run `RunContent`s parsed, each under its exact text (#9462), and
`apps/web/src/wasm/index.ts` writes each content object's text once. The C module that
also wrapped them for a Roblox port (#3093, #2898) was removed on the owner's call (#6052); git
history keeps it for a port that starts again.
