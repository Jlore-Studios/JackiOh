# JackiOh — Build File

Work order for implementing JackiOh from `SPEC.md` (the master game specification). `§` references point at SPEC.md sections. This file says what to build, where it lives, in what order, and what "done" means. SPEC.md is the only source of rules; if this file and SPEC.md disagree, SPEC.md wins and this file gets fixed.

## 0. How to work this file

- Read SPEC.md end to end before writing code. Re-read the relevant section before each task.
- Tasks are `M<milestone>-T<n>`. Each lists **Files** and **Acceptance**. A task is done when every acceptance item is a green automated test (or a lint rule), not when the code exists.
- The milestones (§3) are all built; new work comes as issues (`docs/issues-and-patches.md`). A task id (`M4-T1`) cited in code names the milestone whose row in §3 links its full text.
- Rulings: every SPEC §11 row (R1–R168 as of 2026-09-17; R380–R439 are patch v0.2.0's) is implemented exactly as written. Rows marked "decide" (R1, R4, R5, R14, R26, R39) live behind named constants in `crates/engine/src/config.rs` so a designer can flip them in one line; R2's cap stays a constant there, though patch v0.2.0 decided it (R389). Every ruling has a test named after it, e.g. `fn r8_death_fires_on_both_deaths_of_a_reborn_unit` (in TypeScript, `it("R8 …")`), listed in its note's `proven_in` (CLAUDE.md rule 3).
- If SPEC.md is silent on something you hit, follow Hearthstone semantics, add a ruling note to `spec/rulings/` (the lowest R-number free in its issue's block, CLAUDE.md rule 3) in the same PR, and name the test after it.
- M1–M3 acceptance items that name a card (Gravedigger, Hinder, Super-Virus, Twinspell, Mana Well, Jlockeed Shredder, Big D-fender, Moths to the Flame, Big Felinor, Hit Job, Right-house defender and others) are tested with a test-only fixture script under `crates/engine/tests/rules/fixtures/` that reproduces just that behavior; the real card test in M4 covers the same case again.
- Stack (since v0.3.0): Rust 2024 in one Cargo workspace (`crates/`) for the engine, the cards, the AI, the server and the tools, with `clippy.toml` banning clocks, I/O, environment reads, threads, hash-ordered collections and interior mutability inside the pure crates (`crates/engine`, `crates/cards`, `crates/ai`, `crates/run` and `crates/shared`); the engine as WebAssembly in the browser; TypeScript strict, React + Vite and vitest for `apps/web`; Cypress for `e2e`; Postgres (Supabase) for `crates/server`, which hosts one stateful actor per match in one long-running process (`docs/architecture.md` §5).
- No card script mutates state directly. Scripts return `Vec<Effect>` built from `crates/engine/src/effects/*`. A PR that adds a primitive to a card file instead of the effects library is rejected.

## 1. Repository layout

Since v0.3.0 (#306) everything but the browser UI is Rust, in one Cargo workspace; the map from each file of the TypeScript layout this section used to describe to the Rust file it became is in git history (`git show 3c5c7a81:docs/v0.3.0/PORT-MAP.md`).

```
jackioh/
  Cargo.toml  Cargo.lock       the workspace: members crates/*, every third-party crate pinned in [workspace.dependencies]
  rust-toolchain.toml          Rust 1.101.0 with rustfmt, clippy and the wasm32-unknown-unknown target
  rustfmt.toml                 max_width 110
  .cargo/config.toml           `cargo jackioh <command>` = `cargo run --release -p jackioh-tools -- <command>`
  package.json  pnpm-workspace.yaml  eslint.config.js  vitest.config.ts   the pnpm workspace of apps/web and e2e
  SPEC.md (→ spec/)  BUILD.md  REVIEW.md  CLAUDE.md
  JackiOh_Mechanics.md  JackiOh_Core_Cards.md  JackiOh_Classic_Cards.md  ARCHITECTURE-CCG.md   source design notes (REVIEW Part A inputs; the architecture notes are background)
  spec/                        the specification: NN-<slug>.md per section, rulings/R<nnnn>.md per §11 row, INDEX.md (generated)
  scripts/build-wasm.sh        builds crates/wasm into apps/web/src/wasm/pkg
  crates/
    engine/                    jackioh-engine: pure rules engine, zero I/O
      clippy.toml              the purity lint (CLAUDE.md rule 4); cards and ai carry the same file
      src/wire/                types shared by every layer: Action (§10.2) with playerId + nonce, GameEvent (§10.3),
                               the catalog types, PlayerView, the game record (§9.11)
      src/config.rs            all constants (section 2 below)
      src/catalog.rs           the registered catalog: def_of, def_by_index, query (§5.1)
      src/script.rs            Effect, EffectContext, Script and hook types (§10.9)
      src/scripts.rs           the script registry: script_of, flags_of
      src/prelude.rs           everything a card script may name
      src/resolve.rs           run a hook, apply effects, cast a card (R70)
      src/state.rs             GameState, PlayerState, CardInstance (§10.1); create_game
      src/rng.rs               seeded PRNG + helpers (§10.7)
      src/reduce.rs            reduce(state, action) -> { state, events, error? }; legal_actions; seat_to_act
      src/zones.rs             zone moves, lanes, adjacency, ring rotation, locks, stack piles
      src/mana.rs              refresh, temporary mana, cost calculation with modifiers
      src/draw.rs              draw, cast-on-draw, fatigue, hand cap
      src/setup.rs             shuffle, opening draw table, Quickdraw, mulligan, start-of-game
      src/turn.rs              phases, start/end-of-turn trigger dispatch, cleanup, turn cap
      src/combat.rs            attack validation, forced attacks, combat resolution (§4.2–4.3)
      src/damage.rs            the damage pipeline (§4.4, steps 0–10 and 4a); heal; lose-health
      src/state_check.rs       deaths, Reborn, Death triggers, hero check loop (§4.5)
      src/layers.rs            stat and keyword layer computation (§10.4)
      src/triggers.rs          trigger registry, queue, ordering, the resolution loop (§10.3)
      src/traps.rs             trap matching and immediate resolution
      src/prompts.rs           PendingChoice open/answer/resume (§10.6)
      src/work.rs              the resumable-work queue (R113)
      src/modifiers.rs         player modifiers, delayed effects, expiry
      src/query.rs             the board facts a card script reads
      src/effects/             one module per primitive family (section 3, M3-T1), re-exported by effects/mod.rs
      src/subsystems/          fuse, rotation, scorer, ai_policy, hero_power, combo_index, call_to_chaos, lethal, …
      src/view_for.rs          filtered per-player view (§10.8)
      src/replay.rs            fold(seed, log) -> state; the state hash
      src/validator.rs         deck, trio and queue rules (D1–D4, T1–T3, L1–L6, §9.4), used by the server and, as WASM, the client
      src/testkit/             feature `testkit`: scenario() and its verbs, the I1–I4 invariant monitor, the glow helpers
      tests/rules*.rs, rules/  the engine's tests, in three binaries (a–o, p–r, s–z); rules/fixtures/ holds test-only card scripts
      tests/golden.rs, golden/ the hotseat fixture and the pre-Equip log, folded with the real cards (the 240 golden traces were retired in #2578)
      tests/export_config.rs   writes apps/web/src/wire/engineConfig.ts
    cards/                     jackioh-cards
      catalog.json             every card and token of the ten shipped sets, spec §8 (schema in M4-T1, M9-T1)
      card-text.yaml           every card's words but its rules, edited by hand (#2498): flavour, voice lines, Chinese, emotes
      flavour.json             flavour lines and artist credits (R660), written from card-text.yaml
      patches/                 patches.json and one whole-catalog snapshot per card patch (M9-T2, R388); pending/ fragments (R646)
      build.rs                 the registry, generated from src/scripts/**; the compiled-in catalog version
      src/lib.rs               CATALOG, CATALOG_VERSION, card_def, register_all, REGISTRY
      src/query.rs             catalog.query, the only random-pool source (§5.1)
      src/census.rs            each set's cards, tokens, rarities and tag counts, written once (#2581)
      src/scripts/core/cNNN_slug.rs          one file per Core card (NNN = zero-padded index) with its tests; tokens cNNN_k_slug.rs, t_slug.rs
      src/scripts/classic/cNNN_slug.rs       Classic cards
      src/scripts/classic_plus/cNNN_slug.rs  Classic+ cards, tokens cNNN_k_slug.rs, AI cards t_ai_NN_slug.rs
      tests/cards.rs, cross/   the cross-card tests: catalog.rs (M4-T1 acceptance), query.rs, references.rs, radiant_standard.rs, …
    ai/                        jackioh-ai: the practice opponent (§9.9); generation.json, the AI generation this tree holds (SURFACE §14.3)
    wasm/                      jackioh-wasm: the engine, cards, AI and validator as WebAssembly for apps/web
    server/                    jackioh-server: the HTTP API and the match actors, one binary
      Dockerfile               the image the Cloudflare container runs (wrangler.jsonc)
      migrations/              profiles, invite_codes, code_attempts, cards, collection, collection_grants, loadouts,
                               loadout_decks, loadout_deck_cards, tickets, matches, match_actions, results, decks, trios,
                               series, tutorial_progress, game_records, …; compiled into the binary
      src/api/                 codes, collection, decks, queue, series, results, … (one handler per route)
      src/actor/match_actor.rs one actor per match: state, WS, clock, action log
      src/actor/protocol.rs    WS messages: hello, view, action, ack, error, prompt, clock
      src/db/                  the store over Postgres and the in-memory fake; the migration runner
      src/config.rs, env.rs    the server's constants and its environment
      tests/server.rs          the server suite (api, actor, store) on the fake store; sql/, db/, deploy/ need Docker
    tools/                     jackioh-tools: the `jackioh` CLI (fuzz, replay, catalog, patches, gate, sweep, stats, golden, spec, arena, agent; `crates/tools/README.md` lists every command)
  apps/
    web/                       React client
      src/game/Board.tsx Hand.tsx Zone.tsx Hero.tsx Backrow.tsx Prompt.tsx Log.tsx
      src/game/animations.ts   eventType -> animation table (section 5)
      src/game/engine.ts       the hotseat's engine port over the WASM module
      src/game/hotseat.ts      local loop: reduce in-browser, seat switching, seeded
      src/game/net.ts          WebSocket client, reconnect, view refresh
      src/game/deckbuilder/    the deck workshop, its verdicts from the validator
      src/routes/dev/hotseat.tsx   /dev/hotseat?seed=&a=&b= for tests
      src/wasm/index.ts        the only caller of the WASM module
      src/wire/                the generated types and constants, and the @jackioh/* imports the client resolves to
  e2e/
    cypress.config.ts
    cypress/e2e/*.cy.ts        section 6.4
    fixtures/decks/*.json      scenario decks
    support/                   commands: seedGame, playCard, attack, answerPrompt, endTurn; tasks/ (the Node player, the replay fold)
  training/                    the retired training lanes' record (history/) and the gather and filing scripts (gather.md, improve.md, *.sh); training/README.md says what is left
```

## 2. Constants (`crates/engine/src/config.rs`)

Every number below is a named constant, under the name it had in TypeScript (`pub const DECK_SIZE: i32 = 25;`; an object becomes a struct constant). Nothing in the engine hard-codes them: `crates/scans/tests/acceptance.rs` fails on a constant no code reads, and one the engine plays at a single value (`CRY_ON_PLAY_ONLY`, `ROTATION_RING`, `FIENDER_STATS_MODE`, `DRAW_OFFERS_PER_TURN`, `MULLIGAN_ORDER`) is asserted at compile time where its rule is played (#1640). The ones the client reads are exported to `apps/web/src/wire/engineConfig.ts` by `crates/engine/tests/export_config.rs`.

| Constant | Value | Spec |
| --- | --- | --- |
| `DECK_SIZE` | 25 | §2.6, R1705000 |
| `EARLIER_DECK_SIZE` | 20: the deck size before #1705, which a recorded game made then is held to | §2.6, R1705003 |
| `MEDIUM_EXTRA_DECK_CARDS` / `HARD_EXTRA_DECK_CARDS` | 5 / 10: the cards a Medium and a Hard AI seat's deck holds past `DECK_SIZE` | §9.9, R1705000 |
| `MAX_COPIES` | 1 | §2.6, §9.4 |
| `MAX_MANA` | 5 | §2.3 |
| `X_CEILING` | 10: the most X an X-cost card chooses or counts; costs and the mana held are not capped | §2.3, R7372001 |
| `MANA_OVERFLOW_GUARD` | 1,000,000,000: no game number, only the bound that keeps mana sums from overflowing an `i32` | R7372001 |
| `HERO_HEALTH` | 30 | §2 |
| `TURN_CAP_PLAYER_TURNS` | 60 | §2.5, R2, R389 |
| `HAND_CAP` | 10 | §2.4, R4 (decide) |
| `OPENING_DRAW` | `[3, 4]` (index = seat) | §2.1, R2368000 |
| `OPENING_COINS` | `[0, 1]` (index = seat: The Coin for the seat going second) | §2.1, R244 |
| `COIN_DEF_ID` | `"core-t-coin"` | §7, R245 |
| `UNIT_ZONES` / `BACKROW_ZONES` | 5 / 5 | §3 |
| `LANE_RESTRICTED_ATTACKS` | false | R5 (decide) |
| `CRY_ON_PLAY_ONLY` | true | R1 (decide) |
| `ROTATION_RING` | "two-rings" | R14 (decide) |
| `GENN_GREED_EXILES` | "odd" | R26 (decide) |
| `FIENDER_STATS_MODE` | "printed-plus-sum" | R39 (decide) |
| `FATIGUE_DAMAGE(n)` | n | R3 |
| `DRAW_OFFERS_PER_TURN` | 1 | §2.5, R36 |
| `DRAW_OFFER_BLOCK_TURNS` | 3 | §2.5, R36 |
| `CALL_TO_CHAOS_CHAIN_CAP` | 20 | R28 |
| `TIMEOUT_ANSWER_CAP` | 500 | §2.5, R79 |
| `CAST_ON_DRAW_CHAIN_CAP` | 20 | R58 |
| `CAST_ON_DRAW_ACTION_CAP` | `LIBRARY_CAP` (60): cast-on-draw cards one action casts over all its chains | §2.4, R2067000 |
| `RESOLUTION_EVENT_CAP` | 2000: the most events one interaction emits before its loop stops at the loop cap (measured maxima: fuzz 455, a play of Stinkyscape #4.6 The Big Crunch, seed 23, also `perf --smoke`'s; handicap 285, a play of Stinkyscape+ #80 The Last Voyage, seed 148; Duos 220, an End turn Classic #57 Echo cut short, seed 60; `gate` 278, an End turn Classic+ #47 Jogg's Box cut short; golden 16, the setup; R2067000's sixty-cast action 523) | §10.3, R3925000 |
| `LIBRARY_CAP` | 60 | R80 |
| `ANTI_ONESHOT_CAP` | `{ base: 4, radiant: 3 }` (5 and 3 until #2657) | §8 #73 |
| `QUICKSTRIKER_COMBO_MULTIPLE` | `{ base: 1, radiant: 2 }`: the X each Quickstriker's granted Combo deals, as one hit | §8 #38, R281 |
| `RANDOM_KEYWORD_POOL` | Taunt, Rush, First Strike, Flying, Ranged, Poisonous, Reborn, Divine Shield, Windfury, Cleave, Deft, Lifesteal, Pierce, Trample, Frenzy, in that order | R21, R346, R636, R49, R781005, R1025000, R1615000, R3551004 |
| `FIB` | `[0,1,1,2,3,5,8,13,21,34,55,89]`, index clamps at 11 | R25 |
| `FUSE_COST_CAP` | 4 | §6.3 |
| `MULLIGAN_ORDER` | "draw-then-shuffle" | R9 |
| `AI_END_TURN_PROBABILITY` | 0.1 | §10.7 |
| `DRAWS_PER_TURN` | 1 | §2.4, R183 |
| `HUMAN_HANDICAP` | `{ deckSize: DECK_SIZE, manaBonus: 0, manaCap: MAX_MANA, extraOpeningCards: 0, extraDrawsPerTurn: 0 }` | §9.9, R180 |
| `AI_DIFFICULTY` | easy = `HUMAN_HANDICAP`; medium `{ DECK_SIZE + MEDIUM_EXTRA_DECK_CARDS (30), +1, cap 6, +1 opening, +0 draws }`; hard `{ DECK_SIZE + HARD_EXTRA_DECK_CARDS (35), +1, cap 8, +1 opening, +1 draw }` (fields in `Handicap` order) | §9.9, R180–R184, R1705000 |
| `TUTORIAL_HUMAN` | `{ ...HUMAN_HANDICAP, deckSize: EARLIER_DECK_SIZE, heroFloor: TUTORIAL_HERO_FLOOR }`: a lesson's human seat, whose fixed deck holds 20 and whose hero cannot fall | §9.10, R1705005, R2201000 |
| `TUTORIAL_HERO_FLOOR` | 1: the least health a lesson's human hero can fall to | §9.10, R2201000 |
| `AI_TUTORIAL` | `{ deckSize: 12, manaBonus: 0, manaCap: 3, extraOpeningCards: 0, extraDrawsPerTurn: 0, heroHealth: 20 }`: the tutorial opponent's handicap, below Easy (lessons 1–4 set `poolHold` on the human seat, R2201001) | §9.10, R290, R291 |
| `ACTIVATE_UNLIMITED_CAP` | 100: uses of one ability of a card (Activate ♾️) in one turn | §6.2, R384 |
| `BRITTLE_FIRST_TICK_TURNS` | 2: a Brittle count started on turn t first ticks at its controller's first start of turn numbered t + 2 or later | §6.1, R385 |
| `TUNE_STAT_TOTAL` | 4: the stats a Nerf takes or a Buff gives, split between attack and health | §6.3, R386 |
| `TUNE_COST_CAP` / `TUNE_COST_FLOOR` | 4 / 0: a Nerf never lifts a cost above (4), a Buff never takes one below (0) | §6.3, R386 |
| `TUNE_X_STEP` | 1: an X or a numbered keyword moves 1 per application | §6.3, R386 |
| `TUNE_MIN_AMOUNT` | 1: a tuned amount, an X, Activate X and Tribute X never go below it | §5, §6.3, R386 |
| `BRITTLE_TICK` | 1: what each Brittle tick takes | §6.1, R385 |
| `TUNE_COST_STEP` / `TUNE_ATTACK_FLOOR` / `TUNE_HEALTH_FLOOR` | 1 / 0 / 1: a cost change's size, and the floors a stats change stops at | §6.3, R386 |
| `TUNE_HARMFUL_KEYWORDS` | Can't attack, Brittle, Untributable, Can't Defend, Crater: keywords a Nerf never removes | §6.3, R386, R442, R1220, R2657005 |
| `TUNE_BUFF_REMOVES` / `TUNE_BUFF_ANY_KEYWORDS` / `TUNE_NERF_HAND_KEYWORDS` | Can't attack and Can't Defend, which a Buff may remove / Flashback, which a Buff may add to any card / Crater, which a Nerf may add to a Unit, Field Spell or Trap where §6.3's table calls it live | §6.3, R2657005, R3888000 |
| `TUNE_BUFF_HAND_KEYWORDS` / `TUNE_BUFF_HAND_REMOVES` | Cloaked, which a Buff may add to a Unit, Spell or Field Spell / Crater, which a Buff may remove from a card, each where §6.3's table calls it live | §6.3, R2727000, R2727001, R3888000 |
| `TUNE_ACTS_IN_HAND` / `TUNE_ACTS_AT_PLAY` / `TUNE_ACTS_ON_ENTRY_TURN` / `TUNE_ACTS_FROM_GRAVEYARD` | the keywords §6.3's table says act from a hand (Cloaked, Tradable, Temporary) / as the card is played or enters (Crater, Equip, Stack, GIGA, Woozy, Flexible) / on the turn a Unit enters (Rush, Charge) / from a graveyard (Flashback); every other keyword lasts | §6.3, R3888000 |
| `MIN_PLAGUE_PAYMENT` / `PLAGUE_TOKEN_MANA` | 1 / 1: a play paid with Plague Counters spends at least one, each paying (1) | §6.3 Play, R454; C #74 |
| `PLAGUE_MULTIPLIER_NONE` | 1: a card's Plague placement multiplier when it declares none | §6.3, R471 |
| `RANDOM_CAST_CHAIN_CAP` | 20: casts one random cast and the casts inside it may make | §6.3 Cast, R452 |
| `LAST_FACE_UP_SKIPPED_TAGS` | AI: tags whose plays the last face-up record skips | R451; T-AI-5 |
| `DAMAGE_REDIRECT_CAP` | `2 × BACKROW_ZONES`: redirects of one hit before it lands where it stands | §6.3 Redirect, R460 |
| `FUSED_ID_CAP` | 120: characters a fused id may spell out before it becomes a digest | R468 |
| `BERSERK_MARK` | the mark a Berserk unit carries, red | §6.1, R437; C+ #19.5 |
| `FROZEN_MARK` | the mark a Unit is announced Frozen and thawed with, cyan | §6.1, §6.3 Freeze, R437, R1174000 |
| `POOL_TOKEN_TAGS` | Fruit: the tags whose pools hold their tokens | §5.1, R382 |
| `PARAM_DEFAULT_STEP` | 1 for a number up to 5, 2 for 6 to 12, a quarter (rounded) above 12, where a `params` entry names no `step` | §5, §6.3, R386 |
| `CALL_TO_CHAOS_RADIANT_EFFECTS` | 3: the different effects a Radiant Call to Chaos of any edition resolves | §8 #95, §8.7 C+ #73, §8.8 M #95, R423 |
| `CHAOS_PLUS_FRUITS` / `CHAOS_PLUS_BOOKS` / `CHAOS_PLUS_CLASSIC_CARDS` | 5 / 3 / 3: the cards C+ #73's first, second and fourth entries add | §8.7 C+ #73 |
| `CHAOS_PLUS_UPGRADES` / `CHAOS_PLUS_DEGRADES` | 2 per card of your hand and deck / 3 per card of the opponent's field and hand | §8.7 C+ #73, R386 |
| _(removed)_ `MID_LANE` | Balance patch 1 computes midlane from the lane count (`midlane_lanes` in `zones.rs`: odd count → center lane, even count → both center lanes; R685) instead of hard-coding lane 3 | §3.1, §8.6 C #22 |
| `GLITCH_NUMBERS` | 0 to 10: C #18's number prompt | §8.6 C #18, §10.6 |
| `BLADE_STORM_ROUNDS` | 30: the printed round cap, C+ #32.3's `rounds` param, which a Nerf or Buff moves on that card's Radiant face only (R824000) | §4.5, §8.7 C+ #32.3, R59 |
| `ROLLBACK_MAX_TURNS` / `BOARD_HISTORY_DEPTH` | 3 / 4 (this turn's snapshot and the three before it) | §10.1, §8.7 C+ #35, R419 |
| `GRAPE_ODDS` | Rotten 12, Normal 60, Large 20, Golden 7, Mythic 1 percent, in Lucky's order worst to best | §8.7 C+ #65, C+ #66, R382 |
| `KY_TEST_DIFFICULTIES` / `KY_TEST_OPTIONS` / `KY_TEST_MIN_PROBLEMS` | Easy, Medium, Hard / 4 / 30 per difficulty (the bank test's floor, in `crates/cards`) | §8.7 C+ #42, R420 |
| `KY_TEST_REWARDS` | Easy: 3 The Coins; a random (2) Cost KY card; a random Legendary card that costs (0); 2 random Books. Medium: 2 random (4) Cost cards that cost (1); 5 random Books; 5 random KY cards; random Books up to `HAND_CAP`. Hard: KY's Gift that costs (0) | §8.7 C+ #42, R420 |
| `KY_TEST_EASY_ADDENDS` / `KY_TEST_EASY_MISSES` | 10 ≤ a, b ≤ 99 for an Easy problem's a + b / +1, −1, +2, −2, +10, −10: the three wrong options are a + b moved by three different ones of these (C+ #42's Easy problems through v0.5.2, `script_v0_5_2`, issue #2179) | §8.7 C+ #42, R420, R767000 |
| `KY_TEST_FOUR_DIGIT_OPERANDS` / `KY_TEST_FOUR_DIGIT_MISSES` | 1000 ≤ a, b ≤ 9999 for an Easy problem's a + b or a − b, a difference written larger first / +1, −1, +10, −10, +100, −100: the three wrong options are the answer moved by three different ones of these | §8.7 C+ #42, R2179003 |
| `KY_COMPETITION_MAX` / `KY_COMPETITION_OPERANDS` / `KY_COMPETITION_EASY_OPERANDS` | 30 right answers end a question sequence / 100 ≤ a, b ≤ 999 on the base face / 1 ≤ a, b ≤ 99 on the Radiant face, for a + b or a − b with a ≥ b | §8.9 M+ #20, R1184000 |
| `SPELL_ANSWER_CHAIN_CAP` | 20: answers one chain of R1180005 names before the next targeted resolution in it calls nothing | §8.9 M+ #17, R1180006 |
| `KY_COMPETITION_MISSES` / `KY_COMPETITION_EASY_MISSES` | +1, −1, +10, −10, +100, −100 / `KY_TEST_EASY_MISSES`, C+ #42's Easy misses through v0.5.2: a question's three wrong options are its answer moved by three different ones of its face's list, none below 0 | §8.9 M+ #20, R1184000 |
| `PAPAYA_ROWS` / `PAPAYA_MAX_CELLS` | 4 (y 0 your backrow, 1 your units, 2 their units, 3 their backrow) / 4 (degree at most 3), so one cell prompt lists at most 21 answers | §10.6, §8.7 C+ #62, R422 |
| `PAPAYA_OFFERS` / `PAPAYA_BASE_OFFERS` | 3: the random cells each Discover of the curve offers, the Radiant face's (both faces' through v0.4.0f) / 2: the base face's | §8.7 C+ #62, R831003, R1704000 |
| `MAX_PROMPT_ANSWERS` | 256 | §10.6, §8.7 C+ #62 |
| `CHAIN_OF_THOUGHT_REPEATS` | 4: repeats after the first draw, a termination bound | §8.7 T-AI-4 |
| `FENG_SHUI_DAMAGE` / `FENG_SHUI_BRITTLE` | 10 base, 20 on the Radiant face / Brittle 2: a punished play's hit and count (R985) | §8.8 M #40, R983 |
| `HETU_ELEMENTS` / `ELEMENT_WITHOUT_DIGIT` | by digit 0–9: 土水火木金土水火木金 / 土: an index's element and an index with no digit's (R980) | §8.8 M #40 |
| `GENERATING_CYCLE` / `OVERCOMING_CYCLE` | 木火土金水 / 木土水火金: the reaction's two cycles (R981) | §8.8 M #40 |
| `ACTIVATE_COOLDOWN_TURNS` | 1: how many of its user's own turns an ability that "has an extra turn cooldown" sits out after a use | §6.2, R1841000 |
| `HALF_DAMAGE_TO_HEROES_DIVISOR` | 2: "deals half damage to heroes" divides a hit on a hero, rounded down, before Armor | §4.4, R1841001 |
| `FLOAT_TRIBUTE_REDUCTION` | 1: what each of its owner's Floats takes off a card's Tribute X, whatever the Float's size | §6.2, §6.3, R1841003 |

A card's own printed numbers that nothing outside its script reads (C+ #7's 2 in 3, C+ #41's 3, #31's return cap of (4), every "costs (0)") stay named constants in its script, as Core's do; the numbers Nerf, Buff and KY's Constant may tune are the card's `params` (§5), not constants. In Too Deep's quest tree (C #90) is card data in its file.

Server constants (`crates/server/src/config.rs`, added in M7; the ones the client and e2e read are exported to `apps/web/src/wire/serverConfig.ts`) carry R79's values: `TURN_CLOCK_STEP_SECONDS` [45, 60, 75, 90] and `TURN_CLOCK_ROUNDS_PER_STEP` 2 (R10197000), `PROMPT_CLOCK_SECONDS` 30, `MULLIGAN_CLOCK_SECONDS` 45 (R268), `DISCONNECT_GRACE_SECONDS` 60, `MATCH_CEILING_MINUTES` 120 (R389), `ROOM_CODE_LENGTH` 6, and the ranked ladder's: `RATING_START` 1000, `RATING_DEVIATION_START` 350, `RATING_VOLATILITY_START` 0.06, `GLICKO_TAU` 0.5, `GLICKO_SCALE` 400/ln 10, `GLICKO_CONVERGENCE` 1e-6 and `GLICKO_MAX_ITERATIONS` 100 (R603); `RANK_TIER_PERCENTS` Rotten 12, Normal 60, Large 20, Golden 7, Mythic 1, `RANK_DIVISIONS_PER_TIER` 3, `RANK_PIPS_PER_DIVISION` 3 and `RANK_PLACEMENT_GAMES` 5 (R605); `RANK_WIN_PIPS` 1, `RANK_LOSS_PIPS` 1, `RANK_STREAK_LENGTH` 3, `RANK_STREAK_BONUS_PIPS` 1, `RANK_CONVERGENCE_GAP_PIPS` 3 and `RANK_CONVERGENCE_PIPS` 1 (R606); `JLORIOUS_SIZE` 100 (R608); `SEASON_RESET_STRENGTH` 0.5 and `SEASON_RESET_DEVIATION_BOOST` 150 (R609); since patch v0.2.0 `DECK_CODE_VERSION` 2 and `TRIO_CODE_VERSION` 2 with the per-set number offsets Core 0, Classic 1000, Classic+ 2000 (R255, R339); and since #579 the username's `USERNAME_MIN_LENGTH` 2, `USERNAME_MAX_LENGTH` 16, `USERNAME_MAX_MARKS` 3 and `USERNAME_CHANGE_COOLDOWN_SECONDS` 86400 (R1432, R1435).

The AI's sweep constants (`AI_SWEEP` in `crates/ai/src/sweep.rs`, R186, R390): `seeds_per_card_at_risk` 24, `at_risk_boost` 4, pass 2's `ban_affordable_turns` 6 and `ban_harm_plays` 8, `never_played_odds` 0.05 (a face never played is banned only when no play is that unlikely at its other face's rate, R8416000) (pass 1's `min_affordable_turns` 3 and `min_harm_plays` 4), at-risk at half of a flag's condition, and `SHADOW_WATCH` in `shadow_ban.rs`. The training lanes and their gate constants were retired by #4702 (R4702000); `AI_DIFFICULTY` stays in the engine's `config.rs`. The client's (`apps/web`): `FX_SPEED_MIN` 0.25 and `FX_SPEED_MAX` 3 (R201, R435), and the last-30-seconds threshold of the turn-clock visual (R439).

## 3. Milestones

> **History.** Every milestone is built. M1–M9 were built in TypeScript, before v0.3.0 (#306) ported every package to Rust, so the paths their tasks name (`packages/engine/src/*.ts`, `apps/server/src/*`, `pnpm …` commands) are that layout's; the map in git history (`git show 3c5c7a81:docs/v0.3.0/PORT-MAP.md`) gives each one's Rust file, and §1, §4 and §5 are the current layout, tests and gates. The tasks' full text (`M<n>-T<n>`, their files, acceptance items and per-card must-pass tables) is at the pinned commit each row links; the Rust tests port the acceptance items one for one.

| Milestone | Pinned text | What it built |
|---|---|---|
| M1 | [f0c3e35c](https://github.com/Jlore-Studios/JackiOh/blob/f0c3e35c967ca6263d3b456e209f3b446a6870d7/BUILD.md#m1--engine-core-packagesengine) | Engine core: state, RNG, turns, mana, the reducer (`packages/engine`, now `crates/engine`) |
| M2 | [f0c3e35c](https://github.com/Jlore-Studios/JackiOh/blob/f0c3e35c967ca6263d3b456e209f3b446a6870d7/BUILD.md#m2--combat-packagesengine) | Combat: lanes, attacks, damage and deaths (`packages/engine`) |
| M3 | [f0c3e35c](https://github.com/Jlore-Studios/JackiOh/blob/f0c3e35c967ca6263d3b456e209f3b446a6870d7/BUILD.md#m3--effects-triggers-prompts-layers-view-packagesengine) | Effects, triggers, prompts, layers and the view (`packages/engine`) |
| M4 | [f0c3e35c](https://github.com/Jlore-Studios/JackiOh/blob/f0c3e35c967ca6263d3b456e209f3b446a6870d7/BUILD.md#m4--catalog-and-card-scripts-packagescards) | The catalog and the card scripts (`packages/cards`, now `crates/cards`) |
| M5 | [f0c3e35c](https://github.com/Jlore-Studios/JackiOh/blob/f0c3e35c967ca6263d3b456e209f3b446a6870d7/BUILD.md#m5--hotseat-client-and-animations-appsweb) | The hotseat client and its animations (`apps/web`) |
| M6 | [f0c3e35c](https://github.com/Jlore-Studios/JackiOh/blob/f0c3e35c967ca6263d3b456e209f3b446a6870d7/BUILD.md#m6--server-accounts-collection-loadouts-match-actor-appsserver-packagesvalidator) | The server, accounts, collection, loadouts and the match actor (`apps/server`, `packages/validator`, now `crates/server`) |
| M7 | [f0c3e35c](https://github.com/Jlore-Studios/JackiOh/blob/f0c3e35c967ca6263d3b456e209f3b446a6870d7/BUILD.md#m7--clock-disconnects-results-matchmaking) | The clock, disconnects, results and matchmaking |
| M8 | [f0c3e35c](https://github.com/Jlore-Studios/JackiOh/blob/f0c3e35c967ca6263d3b456e209f3b446a6870d7/BUILD.md#m8--end-to-end-e2e) | End to end (`e2e/`) |
| M9 | [f0c3e35c](https://github.com/Jlore-Studios/JackiOh/blob/f0c3e35c967ca6263d3b456e209f3b446a6870d7/BUILD.md#m9--patch-v020-classic-classic-the-new-keywords-and-mechanics-issue-40) | Patch v0.2.0: Classic, Classic+, the new keywords and mechanics (#40) |
| M10 | [f0c3e35c](https://github.com/Jlore-Studios/JackiOh/blob/f0c3e35c967ca6263d3b456e209f3b446a6870d7/BUILD.md#m10--patch-v03x-meditative-issue-496) | The Meditative set (#496) |
| M11 | [f0c3e35c](https://github.com/Jlore-Studios/JackiOh/blob/f0c3e35c967ca6263d3b456e209f3b446a6870d7/BUILD.md#m11--patch-v03x-meditative-issue-1173) | The Meditative+ set (#1173) |
| M12 | [f0c3e35c](https://github.com/Jlore-Studios/JackiOh/blob/f0c3e35c967ca6263d3b456e209f3b446a6870d7/BUILD.md#m12--patch-v04x-stinkyscape-issue-1836) | The Stinkyscape set (#1836) |
| M13 | [f0c3e35c](https://github.com/Jlore-Studios/JackiOh/blob/f0c3e35c967ca6263d3b456e209f3b446a6870d7/BUILD.md#m13--patch-training-grounds-tracker-2193) | The Training Grounds set (tracker #2193) |

## 4. Test strategy summary

- Unit: every engine module, every effect, every subsystem, every card (base and radiant, in the `mod tests` of its own file), every validator rule, every server endpoint: `cargo test --workspace --features jackioh-engine/testkit,jackioh-engine/ts`.
- Property: random combats (M2), random legal-action games (`cargo jackioh fuzz`: the I1–I4 invariants checked at every step), random loadouts against the validator.
- Determinism: every fuzz game is folded back from `(seed, decks, log)` and hashed against the live game; any mismatch fails the run. A change is held to its base build by replay: `classify --parent-bin` records golden-seeded games on the head with `golden record` and have the base build replay them with `golden check --file`, the state, both views, the events and the legal actions hashed at every step; nothing is committed (#2578 retired the 240 traces recorded from the TypeScript engine). The committed hotseat fixture folds to `HOTSEAT_HASH`.
- Rulings: every SPEC §11 row is a note in `spec/rulings/` whose `proven_in` names the tests that prove it; `cargo jackioh spec check` fails on a note without a proof and on an `R<n>` cited in code without a note.
- Catalog: `crates/cards/tests/cross/catalog.rs` diffs `catalog.json` against a fixture transcribed from SPEC §8; `cargo jackioh catalog check` holds its shape and census.
- Wire: the client's TypeScript types and constants are generated from the Rust (`--features ts`, each crate's `tests/export_config.rs`), and CI fails when they differ from what is committed.
- Coverage floor: 90% lines over `crates/engine`, `crates/cards` and `crates/ai` (`cargo llvm-cov`, `.github/coverage-floor.txt`, in the daily super run); every catalog id has a script file with its tests (`crates/cards/build.rs` fails the build on a missing one).
- E2E: the specs above, headless on Chrome: specs 01, 06, 10, 13, 19 and 51 on every pull request, all of them daily (46 and 47 daily only, #4092).

## 5. Definition of done

- CI green on the pull request, its four checks (`rust`, `web`, `e2e smoke`, `db`) and `bot selftest`: `cargo fmt --check`; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo test --workspace --features jackioh-engine/testkit,jackioh-engine/ts` with no change to `apps/web/src/wire/`; `cargo jackioh catalog check`, `patches check`, `spec check` and `fuzz --seeds 200`; the web's typecheck, eslint and unit tests; the e2e smoke specs; the db suites when the change touches what they test. The daily super run (`super.yml`) green on the result.
- `crates/cards/tests/cross/catalog.rs` passes: every set's cards, tokens and rarity counts are the census's (`crates/cards/src/census.rs`, §8), and the catalog's totals its sums (`catalog_membership_build_m4_t1_b2_1`, `rarity_distribution_spec_8_b2_5_build_m4_t1`).
- Every catalog id has its script file and every script file names a catalog id (`crates/cards/build.rs` refuses to build otherwise).
- `cargo jackioh spec check` is clean: every SPEC §11 row, R1–R439 and the blocks the workstreams used, has a ruling note with a proving test.
- Fuzz gate: `cargo jackioh fuzz` runs 1,000 seeds with the full card pool and prints its own counts (seeds, panics, games over the action bound, replay mismatches, invariant violations, endings). CI plays seeds 1–200 on every pull request and the daily run 10,000, plain and with `--handicap`. The card pool is never reduced, and any exclusion must be a named entry in `POOL_EXCLUSIONS` (`crates/tools/src/fuzz.rs`) with a reason, printed on every run so a narrowing cannot be hidden.
- `cargo jackioh golden check` folds the hotseat fixture to `HOTSEAT_HASH`.
- `animations.test.ts` passes: every event type animated, reduced-motion path drains synchronously but for the cause beats (R8519003).
- A networked room-code game between two browsers completes and records a result.
- The spec has a ruling note for every ruling the code makes; no ruling exists only in code comments.
