# v0.3.0 Surface: the interface freeze

This is the fullsend `SPEC.md` for the v0.3.0 rewrite (#306). Every part's builder reads it before
writing a line and matches it **exactly** at every boundary: crate names, module paths, type names,
function names, argument order, JSON shapes, routes, CLI flags, file formats. Inside a module, do
what you like. At an edge, this file is law. It does not change during Waves 1–2. If it is wrong, the
contact part (part 31) records the hole in `.fullsend/notes/spec-gaps.md` and the orchestrator
patches this file between waves, never a builder in the middle of one.

The plan that used it, this folder's README, was removed once the run was long done (#6054; `git show 698088aa:docs/v0.3.0/` lists the folder as it stood), and its acceptance table is §0 below. "Research A" to "D" are the inventories written for this plan at `91cc43c`: A-engine, B-ai and C-server (removed in #832) and D-ci-spec (removed later), all in git history; they give file:line facts the rules below lean on. Every TypeScript file's fate was in
`PORT-MAP.md`, removed once that layout was gone (`git show 3c5c7a81:docs/v0.3.0/PORT-MAP.md`). The briefs of the parts are #306's sub-issues.

Contents:

0. Acceptance: the V behaviors
1. Workspace layout
2. Stack (toolchain and pinned dependencies)
3. Purity (CLAUDE.md rule 4, in Rust)
4. Translation rules, TypeScript to Rust
5. Wire compatibility (serde conventions, the hash)
6. The engine crate
7. Card scripts
8. The testkit (`scenario()` in Rust)
9. The AI crate
10. The WASM bindings and the web client's seams
11. The server
12. The `jackioh` CLI
13. Golden traces
14. The training arena and the promotion gate
15. The spec graph
16. Fullsend notes and the fixed assumption keys

---

## 0. Acceptance: the V behaviors

The rewrite's numbered behaviors (fullsend's B-numbers, called V so they do not collide with the
milestone tasks' `M<n>-T<n>`), moved here from the run's plan (#6054). Code and workflows cite them
as `SURFACE §0, V<n>`; `crates/scans/tests/acceptance.rs` holds the structural ones no crate's own
tests hold. The "Checked by" column names the check as the run built it; a part number is a #306
sub-issue.

| V | Behavior | Checked by |
|---|---|---|
| V1 | `cargo build --workspace` and `cargo clippy --workspace --all-targets -- -D warnings` pass | CI `rust` job |
| V2 | The pure crates depend on nothing but serde, serde_json, indexmap and each other | `clippy.toml` + Cargo.toml review in part 37 |
| V3 | `Rng::new("golden", 0)`'s first ten draws equal TS's | `crates/engine/src/rng.rs` unit test |
| V4 | Every golden trace (the 240 games, retired in #2578) replays with identical view hashes, event hashes and legal sets | `crates/engine/tests/golden.rs` |
| V5 | Every TS card test, ported, passes | `cargo test -p jackioh-cards` |
| V6 | Every §11 ruling has a proving Rust test named `r<n>_…`, and every cited R-id exists | `cargo jackioh spec check` |
| V7 | `cargo jackioh fuzz --seeds 1000` finds no invariant breach and every game folds back to its hash | daily super run (CI: 200 seeds; the merge queue: 1,600 plain and handicapped and 200 Duos, failing only a seed its base passes) |
| V8 | `cargo jackioh catalog check` and `patches check` pass on the moved data | CI `rust` job |
| V9 | `replay(args, log)` of a game equals the live state's `hash_state` | fuzz + server actor test |
| V10 | The AI gates pass: vs greedy 50 at its `gateNeeded` count, and Hard vs Easy 4, every game clean (R10153000) | daily super run (`cargo jackioh gate --full`) |
| V11 | No AI decision reads hidden information: two states that differ only in hidden cards redact identically | ported `observe` tests |
| V12 | `crates/ai`'s `SHADOW_BAN` equals TS's 11 entries at cutover | AI unit test |
| V13 | Every REST route answers with TS's status, headers and JSON body for the same request | `crates/server/tests/api/*` |
| V14 | Every WebSocket message has TS's shape; a match is playable end to end over the socket | `crates/server/tests/actor/*` + e2e specs 05, 06 |
| V15 | A match survives a server restart by folding (seed, log) | actor test + e2e |
| V16 | The `Store` contract suite passes against the fake and against Postgres | `cargo test` + `test:db` |
| V17 | Migrations apply unchanged on an empty Postgres and on the live schema; RLS and trigger invariants hold | `test:sql` |
| V18 | The server serves the catalog version of the newest `patches.json` entry, with `x-deployed-commit` | API test + `deploy-watch.yml` |
| V19 | The web client plays a hotseat game and a practice game on the WASM engine | e2e specs 01 and 13 |
| V20 | `apps/web`'s TS types are exactly what `ts-rs` generates | CI diff check |
| V21 | All 35 e2e specs pass on Chrome | daily super run |
| V22 | The Docker image boots on Render's command with the env contract of `docs/architecture.md` | `test:deploy` |
| V23 | No test reads prose from a Markdown file | part 28's grep |
| V24 | Per-PR CI's slowest job finishes under 8 minutes (5 until #3785) | `ci-duration.yml` |
| V25 | The daily super run opens or updates one issue on failure and closes it on success | its workflow |
| V26 | `cargo jackioh promote` promotes exactly by §8's table, and writes `generation.json` and the history line | `crates/tools` tests |
| V27 | A training lane runs forever, survives a reboot, and logs one `GameRecord` per game it plays | part 39's check on the box |
| V28 | No TypeScript remains under `packages/` or `apps/server/`, and `ladder/` is gone | part 37 |

## 1. Workspace layout

One Cargo workspace at the repository root. Rust replaces everything that is not the browser UI:
`packages/shared`, `packages/engine`, `packages/validator`, `packages/cards` (its code; its data
moves), `packages/ai`, `apps/server` and `ladder/`. `apps/web` (TypeScript/React) and `e2e/`
(Cypress) stay TypeScript. `bot/` stays Python and is not part of this rewrite, apart from part 39.

```
Cargo.toml                 workspace manifest: members = ["crates/*"], resolver = "3", [workspace.dependencies]
Cargo.lock                 committed
rust-toolchain.toml        channel "1.101.0", components rustfmt + clippy, targets wasm32-unknown-unknown
rustfmt.toml               max_width = 110, edition = "2024"
.cargo/config.toml         [alias] jackioh = "run --release -p jackioh-tools --"
crates/
  engine/                  package jackioh-engine (lib)   ← packages/shared, packages/engine/src, packages/validator
    Cargo.toml             features: testkit (off), ts (off)
    clippy.toml            purity (§3)
    src/lib.rs             module tree (frozen by part 1) + the re-exports of §6
    src/prelude.rs         what a card script may name (§7.1)
    src/wire/<x>.rs        ← packages/shared/src/<x>.ts
    src/<module>.rs        one per packages/engine/src/<module>.ts
    src/effects/<x>.rs     one per packages/engine/src/effects/<x>.ts (effects/index.ts → effects/mod.rs)
    src/subsystems/<x>.rs  one per packages/engine/src/subsystems/<x>.ts (index.ts → mod.rs)
    src/validator.rs       ← packages/validator/src/index.ts
    src/testkit/           feature "testkit": scenario() (§8), invariants, glow
    tests/rules.rs         an integration-test binary for ported engine tests: `mod rules;` (a–o)
    tests/rules_2.rs       the second (p–r), its `mod rules;` from rules/mod_2.rs (#2090, #2957)
    tests/rules_3.rs       the third (s–z), its `mod rules;` from rules/mod_3.rs (#2957)
    tests/rules/mod.rs     `pub mod <x>;` per file below from a to o, `pub mod fixtures;`
    tests/rules/mod_2.rs   the same from p through r
    tests/rules/mod_3.rs   the same from s on
    tests/rules/<x>.rs     one per ported packages/engine/test/<x>.test.ts
    tests/rules/fixtures/  ← packages/engine/test/fixtures/*.ts (test-only scripts and catalogs)
    tests/golden.rs        golden trace replay (§13)
    tests/golden/          the 240 recorded games (§13.3), retired in #2578
    tests/golden/01-hotseat-full-game.json
    tests/fixtures/code-input-cases.json  shared with apps/web (§10.4)
  cards/                   package jackioh-cards (lib)    ← packages/cards/src, catalog.json, flavour.json, patches/
    Cargo.toml
    clippy.toml            purity (§3)
    build.rs               generates the registry from src/scripts/** (§7.4)
    catalog.json           copied from packages/cards/catalog.json, byte for byte (part 1); the original is deleted by part 37
    flavour.json           copied likewise
    patches/               copied likewise
    src/lib.rs             include!(registry) + register_all() + catalog accessors
    src/query.rs           ← packages/cards/src/query.ts
    src/ky_test_bank.rs    ← packages/cards/src/kyTestBank.ts
    src/scripts/core/      ← packages/cards/src/scripts/*.ts            (one .rs per card: script + its tests)
    src/scripts/classic/   ← packages/cards/src/scripts/classic/*.ts
    src/scripts/classic_plus/ ← packages/cards/src/scripts/classic-plus/*.ts
    tests/cards.rs         the one integration-test binary for cross-card tests: `mod cross;`
    tests/cross/mod.rs, tests/cross/<x>.rs   one per ported packages/cards/test/<x>.test.ts that is not a per-card file
  ai/                      package jackioh-ai (lib)       ← packages/ai/src (minus personas, which go to the web)
    Cargo.toml, clippy.toml
    generation.json        the main AI's generation record (§14.3)
    src/<module>.rs        one per packages/ai/src/<module>.ts
    tests/ai.rs, tests/ai/<x>.rs   ported packages/ai/test/<x>.test.ts
  wasm/                    package jackioh-wasm (cdylib)  the bindings of §10, nothing else
  server/                  package jackioh-server (bin "jackioh-server" + lib) ← apps/server
    Cargo.toml
    Dockerfile
    .env.example
    migrations/            copied from apps/server/src/db/migrations/, byte for byte (part 1)
    src/main.rs, src/lib.rs, src/…   §11
    tests/server.rs        the one integration-test binary: `mod api; mod actor; mod store; mod support;`
    tests/<area>/<x>.rs
    tests/sql/             copied from apps/server/test/sql/ (unchanged SQL)
    tests/db/run.sh, tests/deploy/rehearse.sh
  tools/                   package jackioh-tools (bin "jackioh") ← packages/*/scripts, ladder/, scripts/catalog-version.mjs
    src/main.rs            clap dispatch (§12), written by part 1
    src/<command>.rs       one per subcommand
training/                  the AI's training (§14): README.md, improve.md, gather.md, file-day.sh, file-production.sh, history/
spec/                      SPEC.md split into notes (§15)
apps/web/src/wasm/         the TS wrapper over the WASM module (§10); pkg/ is generated and gitignored
apps/web/src/wire/         the client's wire layer (§10.4): generated types and constants, hand-kept helpers
scripts/build-wasm.sh      builds crates/wasm into apps/web/src/wasm/pkg
```

Rules that follow from the tree:

- `match` is a Rust keyword, so the server's match actor lives in `crates/server/src/actor/`.
- **Every `lib.rs`, `mod.rs`, `main.rs` and `Cargo.toml` is written once, by part 1**, and declares
  every module listed in `PORT-MAP.md` for its crate. A Wave 1 part fills module files;
  it never edits those files. A dependency or module it wishes existed goes under `GAPS` in its notes
  (§16) and part 31 adds it.
- Integration tests are one binary per crate (`tests/rules.rs`, `tests/cards.rs`, `tests/ai.rs`,
  `tests/server.rs`, `tests/shared.rs`, plus `tests/golden.rs`). Each file directly under `tests/` is its
  own binary and its own link step, so 300 of them would cost minutes per `cargo test`. The engine's rules
  are three, `tests/rules.rs`, `tests/rules_2.rs` and `tests/rules_3.rs`, which CI compiles side by
  side (#2090, #2957).
- Data files are **copied** by part 1, not moved: the TypeScript engine must keep working on
  `staging` until part 23 has recorded the golden traces and Wave 3 has used them. Part 37 deletes
  the originals.

## 2. Stack

Toolchain: Rust **1.101.0**, edition **2024**, pinned in `rust-toolchain.toml`. Node **24.19.0** and
pnpm **11.3.0** remain for `apps/web` and `e2e` only.

`[workspace.dependencies]` in the root `Cargo.toml` pins every third-party crate. A crate's own
`Cargo.toml` names them with `{ workspace = true }` and nothing else. Nobody adds a crate that is not
on this list during Waves 1–3.

| Crate | Version | Features | Used by |
|---|---|---|---|
| serde | 1.0.229 | derive | engine, cards, ai, wasm, server, tools |
| serde_json | 1.0.151 | — (no `preserve_order`, but for `crates/cards/build.rs`: its `[build-dependencies]` alone turn it on) | engine, cards, ai, wasm, server, tools |
| indexmap | 2.14.2 | serde | engine, cards, ai |
| ts-rs | 12.0.1 | serde-compat, no-serde-warnings | engine (feature `ts`, off by default) |
| wasm-bindgen | =0.2.129 | — | wasm |
| js-sys | 0.3.106 | — | wasm (the clock for the AI's `should_stop`) |
| console_error_panic_hook | 0.1.7 | — | wasm |
| axum | 0.8.9 | ws, macros | server |
| tokio | 1.53.2 | full, test-util | server |
| tower | 0.5.3 | util | server (tests: `oneshot`) |
| tower-http | 0.7.1 | cors, trace | server |
| sqlx | 0.9.0 | runtime-tokio, tls-rustls, postgres, json, time, uuid | server |
| futures-util | 0.3.34 | — (default-features = false) | server (the statistics' totals read as a stream, `db::pg::stats_totals_load`; already in the lock through sqlx) |
| jsonwebtoken | 12.0.0 | aws_lc_rs | server |
| reqwest | 0.13.5 | json, rustls-tls (default-features = false) | server (JWKS, Supabase Auth `/user` and admin calls) |
| hmac | 0.13.0 | — | server |
| sha2 | 0.11.0 | — | server |
| base64 | 0.23.1 | — | server |
| uuid | 1.27.0 | v4, serde | server |
| time | 0.3.55 | serde, formatting, parsing | server |
| getrandom | 0.4.3 | — | server (room codes, seeds) |
| ring | 0.17.14 | — | server (the daily games' Web Push, #3727: RFC 8291's ECDH P-256, HKDF-SHA256 and AES-128-GCM, RFC 8292's ES256 VAPID token; already in the lock through rustls) |
| flate2 | 1.1 | — | server (the development lanes' card statistics as gzipped JSON parts, `db::stats_files`, #8150: Cloudflare serves no static asset over 25 MiB) |
| tracing | 0.1.44 | — | server |
| tracing-subscriber | 0.3.23 | json, env-filter | server |
| anyhow | 1.0.104 | — | server (main and CLIs only), tools |
| mimalloc | 3.7.3 | — (none by default; never `override`, which would replace C's `malloc` too) | tools (the `jackioh` binary's global allocator, #9063) |
| thiserror | 2.0.21 | — | server |
| clap | 4.6.7 | derive | server (main), tools |
| rayon | 1.12.0 | — | tools (parallel games) |
| caseless | 0.2.2 | — | server (username checks, R1432–R1434) |
| unicode-normalization | 0.1.25 | — | server (username checks, R1432–R1434) |
| unicode-properties | 0.1.4 | — | server (username checks, R1432–R1434) |
| unicode-script | 0.5.8 | — | server (username checks, R1432–R1434) |
| unicode-segmentation | 1.13.3 | — | server (username checks, R1432–R1434) |
| yaml_serde | 0.10.7 | — | tools (tests only: `export_card_text.rs` reads `crates/cards/card-text.yaml`, #2498; no pure crate takes it, CLAUDE.md rule 4) |
| proc-macro2 | 1.0.107 | — | tools (`comments diff`'s Rust token comparison, #5312; no pure crate takes it, CLAUDE.md rule 4) |

Crate edges (path dependencies; every crate also takes the third-party crates its rows above name):

| Crate | `[dependencies]` | `[dev-dependencies]` |
|---|---|---|
| `jackioh-engine` | — (features: `testkit`, `ts` = `dep:ts-rs`) | `jackioh-cards` (golden traces, hotseat fixture), `jackioh-ai` (the fixtures' judge, R9991000) |
| `jackioh-cards` | `jackioh-engine`, `jackioh-ai` (whose judge `register_all` hands the engine, R9991000) | `jackioh-engine` with `features = ["testkit"]` |
| `jackioh-ai` | `jackioh-engine` | `jackioh-cards`, `jackioh-engine` with `testkit` |
| `jackioh-wasm` | `jackioh-cards`, `jackioh-wasm-core` | `jackioh-wasm-core` with `duos` (#4542) |
| `jackioh-server` | `jackioh-engine`, `jackioh-cards`, `jackioh-ai`, `jackioh-shared` | `jackioh-engine` with `testkit` |
| `jackioh-tools` | `jackioh-engine` with `testkit` (fuzz's invariant monitor), `jackioh-cards`, `jackioh-ai` | — |
| `jackioh-shared` | `jackioh-engine`, `jackioh-ai` (features: `ts` = `dep:ts-rs`, #3098); the server and `jackioh-wasm-core` depend on it, no pure crate does | `jackioh-cards` (#3101: the host machine's tests play on the real catalog), `serde_json` |

The engine's own integration tests run with `cargo test -p jackioh-engine --features testkit`. A dev-dependency
on a crate that depends on you is legal for integration tests (`tests/`), which link the normal library.

`wasm-bindgen-cli` **0.2.129** (the same version as the crate, or the build refuses) is installed by
`scripts/build-wasm.sh` from its GitHub release tarball, never compiled.

## 3. Purity (CLAUDE.md rule 4, in Rust)

`jackioh-engine`, `jackioh-cards`, `jackioh-ai`, `jackioh-run` and `jackioh-shared` are pure
(CLAUDE.md rule 4 has what each takes): no clock, no I/O, no environment, no
threads, no OS randomness, no hash-ordered collections, **no mutable statics**. Two mechanisms
enforce it, and nothing else is needed (the ESLint purity rules go):

1. **Their `Cargo.toml` depends only on `serde`, `serde_json`, `indexmap`, each other, and `ts-rs`
   behind the engine's off-by-default `ts` feature.** No `rand`, no `getrandom`, no `tokio`, no
   `time`. A crate you cannot name, you cannot call.
2. **Each has the same `clippy.toml`** (clippy reads the one in the crate's own directory;
   `crates/scans/tests/acceptance.rs` holds the six byte for byte the same and runs clippy over a
   fixture with one use of each entry) and CI runs `cargo clippy --workspace --all-targets -- -D
   warnings`. `crates/engine/clippy.toml` is the list (#1600): the hash-ordered collections and
   `RandomState`, the clock, the disk (`File`, `OpenOptions`, `DirBuilder`, the `std::fs` functions,
   `Path`'s disk reads), the environment and the command line, stdin, stdout and stderr, the network,
   processes and threads, and `Mutex`, `RwLock` and `RefCell`. Its header names what stays free:
   `Cell` and `thread::LocalKey`, `OnceLock` and `LazyLock`, `mpsc` and the tests' atomic nonces.

- **The only statics** in the pure crates are the catalog and the script registry, each a
  `std::sync::OnceLock` set once by `jackioh_cards::register_all()` and read-only after; the registry keeps a
  `OnceLock` for each card, filled on its first read (R9647001). Everything
  that varies per game (transient defs, fused scripts, digests) is read from `GameState`;
  everything that varies per call (re-entrancy flags such as TS's `let converting` in
  `replacements.ts:383` and `let dryRunning` in `subsystems/scorer.ts:225`) is a field of the
  per-call `EngineSink` (§6.5). The tools run games on many threads at once; a mutable static would
  let one game see another's cards.
- Data reaches a pure crate only at compile time: `include_str!("../catalog.json")`. Test modules of
  a pure crate use `include_str!` too (`clippy.toml` applies to them).

## 4. Translation rules, TypeScript to Rust

Every Wave 1 builder translates by these rules. They are mechanical on purpose: two builders who
both need `zones.activeUnitsOf` write the same call without ever seeing each other.

### 4.1 Paths

| TypeScript | Rust |
|---|---|
| `packages/engine/src/<camelName>.ts` | `crates/engine/src/<snake_name>.rs` (`playSteps.ts` → `play_steps.rs`) |
| `packages/engine/src/effects/<x>.ts` | `crates/engine/src/effects/<snake_x>.rs` (`effects/index.ts` → `effects/mod.rs`) |
| `packages/engine/src/subsystems/<x>.ts` | `crates/engine/src/subsystems/<snake_x>.rs` (`index.ts` → `mod.rs`) |
| `packages/shared/src/<x>.ts` | `crates/engine/src/wire/<snake_x>.rs` (`catalog-types.ts` → `catalog_types.rs`) |
| `packages/validator/src/index.ts` | `crates/engine/src/validator.rs` |
| `packages/ai/src/<x>.ts` | `crates/ai/src/<snake_x>.rs` |
| `packages/cards/src/scripts/NNN-slug.ts` | `crates/cards/src/scripts/core/cNNN_slug.rs` |
| `packages/cards/src/scripts/NNN-K-slug.ts` | `crates/cards/src/scripts/core/cNNN_K_slug.rs` |
| `packages/cards/src/scripts/t-slug.ts` | `crates/cards/src/scripts/core/t_slug.rs` |
| `packages/cards/src/scripts/classic/…` | `crates/cards/src/scripts/classic/…` (same rule) |
| `packages/cards/src/scripts/classic-plus/…` | `crates/cards/src/scripts/classic_plus/…` (same rule) |
| `packages/cards/test/<card path>.test.ts` | the `#[cfg(test)] mod tests` at the bottom of that card's `.rs` |
| `packages/engine/test/<x>.test.ts` | `crates/engine/tests/rules/<snake_x>.rs` (`effects-core.test.ts` → `effects_core.rs`) |
| `packages/engine/test/fixtures/<x>.ts` | `crates/engine/tests/rules/fixtures/<snake_x>.rs` |
| `packages/cards/test/<x>.test.ts` (not a card) | `crates/cards/tests/cross/<snake_x>.rs` |
| `packages/ai/test/<x>.test.ts` | `crates/ai/tests/ai/<snake_x>.rs` |
| `apps/server/src/api/<x>.ts` | `crates/server/src/api/<snake_x>.rs` |
| `apps/server/src/match/<x>.ts` | `crates/server/src/actor/<snake_x>.rs` |
| `apps/server/src/ranked/<x>.ts` | `crates/server/src/ranked/<snake_x>.rs` |
| `apps/server/src/db/<x>.ts` | `crates/server/src/db/<snake_x>.rs` |
| `apps/server/test/<area>/<x>.test.ts` | `crates/server/tests/<area>/<snake_x>.rs` (`match/` → `actor/`) |

Slugs: every `-` and `.` becomes `_`, and a name that would start with a digit gets a `c` prefix
(`012-1-devour.ts` → `c012_1_devour.rs`). A module named after a Rust keyword takes a trailing
underscore (`type.ts` → `type_.rs`, `match` → `actor`). `PORT-MAP.md` listed every
resulting path, so nobody has to apply these by hand.

### 4.2 Names

- Functions and variables: `camelCase` → `snake_case` (`activeUnitsOf` → `active_units_of`,
  `viewFor` → `view_for`). Acronyms lower-case whole (`aiToAct` → `ai_to_act`).
- Types, interfaces, type aliases: unchanged (`GameState`, `CardInstance`, `PlayerView`). A TS type
  that is only a string union becomes a Rust `enum` with the same name.
- Constants: unchanged (`TURN_CAP_PLAYER_TURNS`). A constant object (`AI_GATE = { … }`) becomes a
  `pub const AI_GATE: AiGate = AiGate { … }` with a struct named in PascalCase after it. A constant
  array becomes a `pub const X: &[T]`.
- An exported function keeps its module: a call to `zones.activeUnitsOf` is
  `crate::zones::active_units_of`. Never move a function to another module during Wave 1.
- TS namespaces keep their path: `subsystems.chooseAction` is `crate::subsystems::ai_policy::choose_action`
  and is also re-exported as `crate::subsystems::choose_action` by part 1's `subsystems/mod.rs`.

### 4.3 Types

| TypeScript | Rust | serde |
|---|---|---|
| `number` (game quantity: stat, cost, count, turn, damage) | `i32` | — |
| `number` (index into an array) | `usize` | — |
| `number` (rng cursor, `nextId`, `nextSeq`) | `u32` | — |
| `number` that can be fractional (AI scores, probabilities, scorer weights) | `f64` | — |
| `string` | `String` (`&'static str` for constants) | — |
| string literal union `"a" \| "b"` | `enum` | `#[serde(rename_all = "camelCase")]`, or `#[serde(rename = "…")]` per variant when the literal is not camelCase (`"hero-death"`, `"Field Spell"`) |
| `boolean` | `bool` | — |
| `T[]`, `readonly T[]` | `Vec<T>` | — |
| `[A, B]` tuple | `(A, B)` | a 2-array, as TS |
| `x?: T` (optional property) | `Option<T>` | `#[serde(default, skip_serializing_if = "Option::is_none")]` |
| `x?: boolean` that TS writes as `false` on purpose (e.g. `faceUp`) | `Option<bool>` | as `x?:` — `Some(false)` serializes `false`, `None` is absent, exactly TS's three states |
| `x?: true` | `Option<bool>` holding only `Some(true)` | as `x?:` |
| `x: T \| null` | `Option<T>` | **no** skip: serializes `null`, as TS |
| `Record<string, T>` / `{ [k: string]: T }` | `IndexMap<String, T>` (insertion order, as JS) | — |
| `Record<PlayerId, T>` | `PerPlayer<T>` (§6.4) | `{ "p1": …, "p2": … }` |
| `Partial<Record<PlayerId, T>>` | `PerPlayerOpt<T>` = `{ p1: Option<T>, p2: Option<T> }` with skip | — |
| `Map<K, V>` | `IndexMap<K, V>` | — |
| `Set<T>` | `IndexSet<T>` | — |
| `Record<string, unknown>` (the `data` and `memory` bags) | `IndexMap<String, serde_json::Value>` | — |
| `unknown` / `any` crossing JSON | `serde_json::Value` | — |
| discriminated union `{ type: "x"; … } \| …` | `enum` | `#[serde(tag = "type", rename_all = "camelCase")]` |
| union discriminated on another key (`kind`, `pick`, `z`) | `enum` | `#[serde(tag = "<that key>")]` |
| `Effect` (TS: `{ kind, apply(ctx), expand?(ctx, memo) }`, a closure object) | `Effect` (§6.6) | never serialized |
| a hook (TS: `(ctx) => Effect[]` and friends) | `Option<Hook>` / the typed hook aliases of §6.6 | never serialized |

### 4.4 Semantics that must survive the port exactly

These are the places where a straightforward port silently changes behavior. The golden traces
(§13) catch every one, at the cost of a debugging session; follow the rule and there is none.

1. **Sorting.** `Array.prototype.sort` is stable; so are `slice::sort` and `sort_by`. Never use
   `sort_unstable*` in the pure crates. A comparator returning `a - b` becomes `a.cmp(&b)`. String
   `<` compares UTF-16 code units; every compared string in the engine is ASCII (ids, keys), so
   `str::cmp` equals it. The 18 sort sites are listed in research A §3.4; `instanceView.ts:49`'s
   comparator-less `.sort()` on strings is a plain `sort()` on `String`s.
2. **Iteration order.** JS `Map`, `Set` and string-keyed objects iterate in insertion order, hence
   `IndexMap`/`IndexSet`. `[...new Set(xs)]` (dedupe keeping first-seen order) is
   `xs.into_iter().collect::<IndexSet<_>>().into_iter().collect()`.
3. **`JSON.stringify` as equality.** `enchantments.ts:27` and `subsystems/scorer.ts:246-247` compare
   or key by `JSON.stringify` (insertion order). Port as `==` on `#[derive(PartialEq)]` types and as
   `serde_json::to_string` of the same struct (field order = TS's literal order) for keys.
4. **Integer arithmetic.** `Math.floor(a / b)` on non-negative integers is `a / b`; `Math.ceil(a / b)`
   is `(a + b - 1) / b` for `a >= 0, b > 0`; `Math.round(x)` rounds .5 up (`(x + 0.5).floor()`);
   `Math.trunc` is `as i32` on an `f64`; `x | 0` is `x as i32`; `Math.imul` is `wrapping_mul`;
   `>>> 0` is `as u32`; `Math.min(...[])` is `Infinity`, so guard it where TS guards it.
   `Number.parseFloat(index)` on catalog indexes (`"12"`, `"12.3"`, `"T-…"`) is
   `index.parse::<f64>().unwrap_or(f64::INFINITY)` (no current index hits JS's lenient-prefix case).
5. **Randomness.** `rng.ts` ports bit for bit (§6.3). Every draw happens in the same order as in TS:
   never hoist, cache, skip or add a `next()`/`int`/`pick`/`shuffle` call. The side streams keep
   their seeds: `"{seed}:instance-ids{stream}"` (`state.ts:890`), `"{seed}:instance-ids:{nextId}"`
   (`state.ts:950`), `"zephyrs-dry-run"` cursor 0 (`subsystems/scorer.ts:346`).
6. **Truthiness.** `if (x)` on a number is `x != 0`; on a string `!x.is_empty()`; on an optional
   `is_some()`. `a || b` on numbers picks `b` when `a == 0`: `if a != 0 { a } else { b }`.
7. **Presence.** TS deletes fields (92 `delete` statements) and leaves optionals absent so that old
   hashes stay stable. Rust sets the `Option` to `None` exactly where TS deletes, and to `Some(false)`
   exactly where TS writes `false`. The hash (§5.2) sees the difference.
8. **Cloning.** `cloneState` (`JSON.parse(JSON.stringify(state))`) is `GameState::clone()`. Its JSON
   side effects (dropping `undefined`, `-0` to `0`) cannot happen in Rust, so nothing to port.
9. **Errors.** A TS function that returns `{ error }` or a refusal string returns
   `Result<T, EngineError>` (§6.2) **with the TS message text verbatim**: 83 TS test assertions match
   it and the client shows it. A TS `throw` on an impossible state is `panic!` with the same message.
10. **Defensive re-parsing of bags.** The ~58 `typeof`/`Array.isArray` guards on `data`/`memory`
    values port as `Value::as_i64()`/`as_str()`/`as_array()` with the same fallbacks. Do not type the
    bags: their JSON is hashed (§5.2).

## 5. Wire compatibility

### 5.1 JSON

The client keeps its TypeScript. Whatever JSON the TS engine and server produced, the Rust ones
produce: the same keys, casing, discriminators, `null`s and absences. The golden traces (§13) prove it
for state, views and events; the server's tests prove it for REST and WebSocket bodies.

- Every serialized struct: `#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]` and
  `#[serde(rename_all = "camelCase")]`.
- Every serialized enum: as §4.3. Unit-variant string unions also derive
  `Copy, Eq, Hash, PartialOrd, Ord`.
- `PlayerId` is `enum PlayerId { P1, P2 }`, serialized `"p1"`/`"p2"`.
- **The client's TS types are generated, not hand-written.** With `--features ts`, every type in
  `crates/engine/src/wire/` and every type reachable from `PlayerView`, `GameEvent`, `Action`,
  `CardDef`, `GameRecord` and `GameState` (the web's tests read the state's fields) derives `ts_rs::TS` with
  `#[ts(export, export_to = "../../apps/web/src/wire/generated/")]`, and
  `cargo test -p jackioh-engine --features ts export_bindings` writes them. They are committed; CI
  regenerates them and fails on a diff (V20).
- **The client's constants are generated too**, by two plain tests (no new dependency):
  `crates/engine/tests/export_config.rs` writes `apps/web/src/wire/engineConfig.ts` (the 12 engine
  constants and 2 types the web imports: `DECK_SIZE`, `MAX_COPIES`, `DIFFICULTIES`, `AI_DIFFICULTY`,
  `AI_TUTORIAL`, `HUMAN_HANDICAP`, `DRAWS_PER_TURN`, `TURN_CAP_PLAYER_TURNS`, `HERO_HEALTH`,
  `MAX_MANA`, `COIN_DEF_ID`, `GLITCH_DEF_ID`, `type Handicap`, `type Difficulty`), and
  `crates/server/tests/export_config.rs` writes `apps/web/src/wire/serverConfig.ts` (every constant of
  `apps/server/src/config.ts` that a file under `apps/web/src` or `e2e/` imports today; part 18 lists
  them). Each line is `export const NAME = <JSON value>;`. Same diff check.
- **The site Worker's list of the server's routes is generated** (R6003000): `crates/server/tests/export_routes.rs`
  writes `apps/edge/src/serverRoutes.ts` from the router's `ROUTES` and `SOCKET_PATHS` (the routes under `/api/` and `/ws/` alone), and fails when the
  committed file differs, so the Worker never wakes the server for a path it does not route.
- **The site Worker's alert constants are generated**: `crates/server/tests/export_alerts.rs` writes `apps/edge/src/alertConstants.ts`
  from `config.rs`'s `BUG_REPORT_REPO_DEFAULT` (`ALERT_REPO`), `BUG_REPORT_API_URL` (`GITHUB_API_URL`), `ALERT_ISSUE_LABELS`,
  `ALERT_EMAIL_API_URL`, `ALERT_EMAIL_FROM`, `ALERT_WINDOW_MS` and `ALERT_TIMEOUT_MS`, and fails when the committed file differs.

### 5.2 The state hash

`hash_state(state)` reproduces TS's `hashState` (`packages/engine/src/replay.ts:12-37`) **exactly**,
because practice saves on players' devices store it (the practice session, `crates/shared`'s `host/practice`, refuses a
save that does not fold to its hash), `packages/cards/test/fixtures/01-hotseat-full-game.json` pins
`"a798906b"`, and e2e specs 01, 13 and 22 compare browser and Node hashes:

1. Serialize the state to `serde_json::Value`; remove the top-level keys `applied`, `opening`,
   `generators` (the Created cards' generators, presentation only, R1956001), `makers` (the Created
   cards' makers, the game record's and the views', R4672001, R8748000) and `winCards` (held wins' cards, for `gameOver`'s
   `wonBy`, R7053001).
2. `canonical(v)`: a string, number, bool or null as `JSON.stringify` writes it (serde_json writes the
   same for integers and for the escapes `\" \\ \b \f \n \r \t \u00xx`, lower-case hex, non-ASCII
   raw); an array as `[` + items joined by `,` + `]`; an object as `{` + `"key":canonical(value)`
   pairs, keys sorted ascending, joined by `,` + `}`.
3. FNV-1a 32 over the **UTF-16 code units** of that string (`for u in s.encode_utf16()`: `h ^= u as
   u32; h = h.wrapping_mul(0x0100_0193)`; start `0x811c_9dc5`), printed as 8 lower-case hex digits.
   UTF-8 bytes would differ: state strings carry `× − – ♾ ³ ²`.

`canonical(&serde_json::Value) -> String` and `fnv1a32_utf16(&str) -> String` are public in
`crates/engine/src/replay.rs` (part 5); the golden traces (§13) and the server's migration checksum
use the same two functions.

## 6. The engine crate

### 6.1 Entry points

`crates/engine/src/lib.rs` re-exports what `packages/engine/src/index.ts` exported (by §4.2), the
wire types, `effects` and `subsystems` as modules, and these entry points every other crate uses:

```rust
pub fn create_game(args: &CreateGameArgs) -> GameState;            // TS createGame({seed, decks, catalog?, handicaps?, lastBoards?, glitchBoards?, dealt?, sandbox?, winRates?, format?})  // winRates: R3049000; format: R6369000
pub fn begin_game(state: &GameState) -> ReduceResult;
pub fn reduce(state: &GameState, action: &Action) -> ReduceResult;
pub fn reduce_unpiloted(state: &GameState, action: &Action) -> ReduceResult; // the AI's simulated steps: an autopilot's turn left owed (#1337)
pub fn legal_actions(state: &GameState, player: PlayerId) -> Vec<ActionBody>;
pub fn view_for(state: &GameState, player: PlayerId) -> PlayerView;
pub fn seat_to_act(state: &GameState) -> Option<PlayerId>;
pub fn hash_state(state: &GameState) -> String;                     // §5.2
pub fn fold(args: &FoldArgs) -> FoldResult;                         // TS fold: { state, errors: [{nonce, error}] }
pub fn last_board_for(state: &GameState, seat: PlayerId) -> Vec<LastBoardEntry>;
pub fn seat_played_by(state: &GameState, home: PlayerId) -> PlayerId;
pub fn mulligan_owed(state: &GameState) -> Vec<PlayerId>;
pub fn seats_swapped(state: &GameState) -> bool;
pub fn summarize_game(args: &FoldArgs) -> Option<GameSummary>;
pub fn summarize_game_with(args: &FoldArgs, step: impl FnMut(&GameState, &[GameEvent], &GameState)) -> Option<GameSummary>;
                                                                    // R4552000: the same one fold, each step handed to `step` too
                                                                    // (jackioh_ai::summarize_with_swing_turns, #2213)
pub fn recorded_start(args: &FoldArgs) -> GameState;                // R4552000: the start summarize_game replays from
pub fn read_steps(start: &GameState, log: &[Action], step: impl FnMut(&GameState, &[GameEvent], &GameState)) -> GameState;
                                                                    // R4552000: its steps; jackioh_ai::swing_turns reads the same
pub fn registered_catalog() -> &'static CardDefs;                   // after jackioh_cards::register_all()

pub struct ReduceResult {                                           // serializes as { state, events, error? }; the WASM module adds judged? (R9991001)
    pub state: GameState,
    pub events: Vec<GameEvent>,
    pub error: Option<String>,                                      // Some ⇔ refused; then `state` is the input, unchanged, and `events` is empty
}
```

`reduce` never panics on an illegal action: it returns the input state with `error: Some(msg)`,
`msg` being TS's text. The `rng` argument TS's `reduce` takes is dropped: the match rng is always
rebuilt from `(state.seed, state.rng_cursor)` (`reduce.ts:436`), as TS already does when no rng is
passed. The `activatePower` action stays (a legacy alias of `activate`): stored match logs carry it
and `match_actions` rows are immutable by trigger, so it is load-bearing, not an exception to remove.

### 6.2 Errors

```rust
pub struct EngineError { pub message: String }                      // Display = message
```

One type, one field.

### 6.3 Randomness (`crates/engine/src/rng.rs`, part 1)

```rust
pub struct Rng { seed_int: u32, cursor: u32 }
impl Rng {
    pub fn new(seed: &str, cursor: u32) -> Rng;    // seed_int = xmur3 over seed.encode_utf16()
    pub fn cursor(&self) -> u32;
    pub fn next(&mut self) -> f64;                 // mulberry32 at (seed_int, cursor) / 4294967296.0, then cursor += 1
    pub fn int(&mut self, n: i32) -> i32;          // n <= 0 → 0 with no draw; else (next() * n as f64).floor() as i32 % n
    pub fn pick<'a, T>(&mut self, list: &'a [T]) -> Option<&'a T>;   // empty → None, no draw
    pub fn shuffle<T: Clone>(&mut self, list: &[T]) -> Vec<T>;       // Fisher–Yates top down: for i in (1..len).rev() { j = int(i+1) }
    pub fn coin(&mut self) -> bool;                // next() < 0.5
    pub fn chance(&mut self, p: f64) -> bool;      // next() < p
    pub fn lucky<T>(&mut self, x: i32, roll: impl FnMut(&mut Rng) -> T, better: impl Fn(T, T) -> T) -> T;  // 1 + max(0, x) rolls
}
```

`rng.ts`'s arithmetic line for line: `Math.imul` → `wrapping_mul` on `u32`, `>>> n` → `>> n` on
`u32`, the `a + Math.imul(…)` double sum → `wrapping_add` on `u32`. Part 1's unit test pins the first
ten `next()` values of `Rng::new("golden", 0)` and of `Rng::new("jackioh-fuzz-1", 0)` to the ones TS
prints (part 1 runs `pnpm exec tsx -e` once to get them).

### 6.4 State, wire and script types

Part 1 writes these by translating, field for field and by §4.3, every type **and function** in:

- `packages/shared/src/{catalog-types,actions,events,view}.ts` → `crates/engine/src/wire/*.rs`
- `packages/engine/src/state.ts` → `state.rs` (types, `create_game`, `clone`, `new_instance`,
  `find_instance`, `validate_deck`, the handicap helpers)
- `packages/engine/src/script.ts` → `script.rs`
- `packages/engine/src/config.ts` → `config.rs` (values verbatim; plus the rule-9 constants research A
  §4 found outside `config.ts`, moved in, and the training constants of §14.2)
- `packages/engine/src/rng.ts` → `rng.rs`

(`replay.ts` is part 5's, with `reduce`: its `fold` calls `reduce`. Part 5 writes `canonical`,
`fnv1a32_utf16`, `hash_state` and `fold` in `replay.rs` by §5.2; everyone else calls them by those names.)

and makes `cargo check -p jackioh-engine` pass on them with every other module file present and
empty. That compiled set **is** the freeze for state, wire and script types. A Wave 1 builder who
needs a field that is not there writes the code against the field it wishes existed (the TS name,
snake_cased) and lists it under `GAPS`; part 31 adds it.

```rust
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct PerPlayer<T> { pub p1: T, pub p2: T }
impl<T> std::ops::Index<PlayerId> for PerPlayer<T> { type Output = T; /* … */ }
impl<T> std::ops::IndexMut<PlayerId> for PerPlayer<T> { /* … */ }
```

Since #2783 the event union says why things happen, for the client's cues (#2782) and nothing else.
`damage`, `damageAbsorbed`, `healed`, `destroyed` and `summoned` carry an optional `via: KeywordKind`,
serialized only when set: Cleave, Trample, First Strike, Pierce, Lifesteal, Poisonous, Fragile or Reborn, the
engine's `damage.rs`, `combat.rs` and `state_check.rs` setting it where the keyword applies (a hit's
route rides `DamageFlags.via`, never serialized; a death's keyword `Frontier.death_via`, which dies
with the action). `GameEvent::HookResolving { source_id, def_id, controller, hook: HookKind,
hidden_from }` marks each first run of a Cry, Death, start-of-turn or end-of-turn hook, Whenever
trigger and Activate just before its effects (`hook_marks.rs`), and since R5189000 of an `onPlayHook`,
`whenAttacks`, `afterAttack`, `afterAttacked`, `allyAttacked`, `allyAttack`, `startOfGame`, `entersHand`
and delayed effect (`delayed`), whose markers the loop cap does not count. Neither reaches the trigger loop
(`as_rules_read`, `triggers::withhold_report`), so no rule reads them and no hash moves; `view_for`
withholds a marker from a seat that could not read its card and never forwards `hiddenFrom`, and the
golden texts leave both out (R2783000, R2783001). Since #3857 `GameEvent::ArmorGained { player, amount,
armor }` reports a hero's kept Armor gain (`effects::gain_hero_armor`), `armor` being `hero_armor_of`
after it. It is withheld from the trigger loop, public, takes no room in R168's floor and is left out
of the golden texts (R3857000). Since #5045 `GameEvent::DamageNullified { instance_id, source_id,
target_id, amount, combat }` reports what each damage pool soaked of a hit (`damage::spend_pool`),
`instance_id` the pool's card; withheld from the trigger loop, redacted as `damage` is, taking no room
in R168's floor and left out of the golden texts (R5045000). Since #5183 `GameEvent::ArmorWorn { player,
armor }` reports that a hit wore 1 off the Armor on a hero itself (`damage::wear_hero_armor`), `armor`
being `hero_armor_of` after it; withheld, public, taking no room in R168's floor and left out of the
golden texts (R5183000). Since #3925 `GameEvent::LoopCapped { player }` reports that an
interaction reached `RESOLUTION_EVENT_CAP` events and its loop stopped (`loop_cap.rs`, whose count rides
`Frontier.interaction_from` and dies with the action); public, and emitted only by a capped interaction,
so no game that never reaches the cap hashes differently (R3925000). Since #4423 `destroyed` carries an
optional `diedAs: CardType`, the card's type as it died (`faces::card_type_of`, read by
`state_check.rs` before any collected card moves), serialized only when it differs from the printed
face's: a Field Trap or Trap for a card set by its Cloaked, a Unit for an Animated one in a unit zone.
Unlike `via` the rules read it (`as_rules_read` keeps it; `query::is_unit_death`); `view_for` removes it
with the card's identity, and the golden texts leave it out (R4423000). Since #8817 it also carries an
optional `tokenFace: TokenFace` (`{ statsOverride?, armorOverride? }`), what a dead unit token was summoned
as, and so does the recursion log's `DeathRecord`; the rules read it (`effects::DeadCopy`), `view_for`
removes it with the card's identity, and `hash_state` and the golden texts leave it out (R8817000).
Since #8974 it also carries an optional `killerController: PlayerId`, who controlled the killer as it died,
set only when the killer died in the same check as a unit token or as a stolen card a destroy-to-exile aura
exiled; the rules read it (`market_auras::destroyer_of`), `view_for` removes it for both seats, and
`hash_state` and the golden texts leave it out (R8974001).

### 6.5 Mutation convention and the per-call sink

A TS function that mutates its `state` argument takes `&mut GameState`; one that only reads takes
`&GameState`. TS's `EngineSink = {state, events, rng}` (`resolve.ts:13`) is

```rust
pub struct EngineSink<'a> {
    pub state: &'a mut GameState,
    pub events: &'a mut Vec<GameEvent>,
    pub rng: &'a mut Rng,
    pub converting: u32,      // replacements.ts:383's re-entrancy counter, formerly a module `let`
    pub dry_running: bool,    // subsystems/scorer.ts:225's flag, formerly a module `let`
}
```

and every TS mutator that took a sink takes `&mut EngineSink`. A builder who calls into another
module and cannot tell which form it takes guesses from the TS (assigns to anything reachable from
`state`, or calls something that does → `&mut`); the compiler finds every miss in Wave 3.

### 6.6 Effects and hooks are shared closures

TS effects are closure objects and TS hooks are functions; fused cards compose them at runtime from
ingredient ids. Rust keeps that shape:

```rust
pub type Hook = std::sync::Arc<dyn Fn(&EffectContext) -> Vec<Effect> + Send + Sync>;
pub fn hook(f: impl Fn(&EffectContext) -> Vec<Effect> + Send + Sync + 'static) -> Hook;

#[derive(Clone)]
pub struct Effect {
    pub kind: &'static str,
    pub apply: std::sync::Arc<dyn Fn(&mut EffectContext) + Send + Sync>,
    pub expand: Option<std::sync::Arc<dyn Fn(&mut EffectContext, &Memo) -> EffectPart + Send + Sync>>,
}
```

- A TS effect constructor `damage(args) => ({ kind: "damage", apply(ctx) { … } })` becomes
  `pub fn damage(args: DamageEffectArgs) -> Effect { Effect::new("damage", move |ctx| { … }) }`.
- Every other function-valued `Script` field (`cost`, `setStat`, `aura`, `conditionMet`, `preview`,
  `costAura`, `heroGuard`, …) is `Option<Arc<dyn Fn(<its TS argument struct>) -> <its TS return> +
  Send + Sync>>` with a type alias named after the TS type (`AuraHook`, `ConditionHook`, …). Part 1
  writes the aliases in `script.rs`.
- **The registration hooks go.** TS registers ~25 handlers at import time only to break import
  cycles (`registerWorkHandler` ×16, `registerDefaultWorkHandler`, `registerPromptAnswerer` ×4,
  `registerTargetingHooks`, `registerCastDriver`, `registerDeclarationCheck`,
  `registerGraveyardRedirect`). Rust modules in one crate call each other directly: `work.rs`'s
  dispatcher is a `match resume.hook.as_str() { "@setup" => setup::…, "@deaths" => state_check::…,
  … }` over the table in research A §2.7, and `prompts.rs` matches answerer keys the same way.
  `registerAttackBar` (never registered) is not ported.
- **Effect argument types are data.** Every struct and enum an effect constructor takes
  (`TargetSpec`, `BoardScope`, `PlayerSpec`, `DamageEffectArgs`, `SummonArgs`, … research A §2.9's
  50 types) derives `Serialize, Deserialize, Clone, Debug, PartialEq` with camelCase serde, and
  `Default` when all its fields are optional, so a card can build one from the TS object literal
  with `json_as(json!({ … }))`. A field that holds a function (a filter callback) is skipped by
  serde (`#[serde(skip)]`) and set in Rust.
- **Fused scripts are built on lookup, never registered.** `scripts::script_of(state, def_id)`
  returns the registry's `CardScripts` for a catalog id, or, for a fused/crafted id found in
  `state.transient_defs`, a `CardScripts` it composes then and there from the ingredients' scripts
  with TS's `combineObjects` rules by calling
  `crate::subsystems::fuse::compose_fused_scripts(state: &GameState, def: &CardDef) -> CardScripts`
  (part 8 writes it; part 2's `scripts.rs` calls it). `syncFusedScripts` and the process-global
  digest table (`catalog.ts:181`) are not ported; `reduce` no longer mutates its input (research A §8
  #18).

## 7. Card scripts

### 7.1 One file per card

`crates/cards/src/scripts/<set>/<file>.rs` holds the card's script and, at the bottom, its tests:

```rust
//! SPEC §8.1 #2 Speciesist. <the TS file's header comment, kept>

use jackioh_engine::prelude::*;
use jackioh_engine::effects::{destroy, destroy_all};

pub const ID: &str = "core-002";            // the id the TS file passed to cardDef(...)

pub fn script() -> CardScripts {
    CardScripts {
        base: Script {
            targets: vec![TargetDecl::target(1, 1, json!({ "side": "enemy", "of": ["unit"], "notTags": ["Human"] }))],
            cry: Some(hook(|_ctx| vec![destroy(DestroyArgs { target: TargetSpec::Chosen { index: None } })])),
            ..Script::default()
        },
        radiant: Script {
            cry: Some(hook(|_ctx| vec![destroy_all(json_as(json!({ "side": "enemy", "rows": ["units"], "notTags": ["Human"] })))])),
            ..Script::default()
        },
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::*;
    #[test]
    fn destroys_the_chosen_enemy_non_human_unit() { /* … */ }
}
```

- `ID` is mandatory: `build.rs` reads it (§7.4). TS's `def: cardDef("core-002")` is not ported:
  the def comes from the catalog by `ID`.
- A TS `export const radiant: Script = base;` is `radiant: base.clone()` (build `base` once in a
  local).
- `jackioh_engine::prelude` re-exports every engine value a TS card script imports today (research A
  §5.3's 74 values, the `subsystems` members cards use, the effect-argument types and
  `serde_json::json`) plus `json_as<T: DeserializeOwned>(Value) -> T`, which lets an object literal
  port as `json!` when its argument struct is large. Part 1 writes `prelude.rs` from that list. A
  script never touches `GameState` fields directly (CLAUDE.md rule 5).
- `packages/cards/src/query.ts`'s wrapper (`catalog.query`, `pool`, `TRAP_TYPES`, …) ports to
  `crates/cards/src/query.rs` (part 9), and the two scripts that use it import
  `crate::query::*`.

### 7.2 Hooks

Every hook is an `Option<Hook>` (or its typed alias) built with `hook(|ctx| …)` (§6.6). A TS hook
that closes over a module constant reads it directly; a TS factory (`makeCry(3)`) becomes a Rust
function returning a `Hook`. `Script.resume: Record<string, Hook>` is `IndexMap<&'static str, Hook>`.
`StaticFlags.deftDuelist` (legacy, read nowhere) and `Script.activate` (read nowhere) are not
ported.

### 7.3 Tests in the same file

The card's TS test file becomes the `mod tests` of its script file, one `#[test]` per TS `it(...)`
(and one `mod` per TS `describe`), named after the title by §4.2. A title that cites rulings keeps
them as leading tokens: `it("R90 no legal target: …")` → `fn r90_no_legal_target_…`; two rulings →
`fn r90_r81_…`. That token is what `spec check` (§15) reads. Keep every `it`, keep the header comment
above `mod tests`.

### 7.4 The registry

`crates/cards/build.rs` (part 1) walks `src/scripts/**/*.rs`, reads each file's
`pub const ID: &str = "…";` line, and writes `$OUT_DIR/registry.rs`:

```rust
pub mod scripts {
    pub mod core { #[path = "<abs>/src/scripts/core/c001_big_d_fender.rs"] pub mod c001_big_d_fender; /* … */ }
    pub mod classic { /* … */ }
    pub mod classic_plus { /* … */ }
}
pub static REGISTRY: &[(&str, fn() -> jackioh_engine::CardScripts)] = &[ /* (ID, script), sorted by ID */ ];
```

`crates/cards/src/lib.rs`:

```rust
include!(concat!(env!("OUT_DIR"), "/registry.rs"));
pub fn register_all();                       // idempotent; hands the catalog and REGISTRY to the engine's OnceLocks; a card's CardScripts are built on their first read (R9647001)
pub fn catalog_json() -> &'static str;       // include_str!("../catalog.json")
pub fn flavour_json() -> &'static str;       // include_str!("../flavour.json")
pub fn catalog_version() -> &'static str;    // the newest entry of patches/patches.json, parsed at compile time by build.rs
```

`build.rs` fails the build, naming the path, for a card file without `ID`, an `ID` the catalog
lacks, a duplicate `ID`, or a catalog id with no file. That replaces `_generated.ts`,
`gen-registry.ts`, `missing-tests.ts` and `registry.test.ts`'s completeness checks.

### 7.5 `loc` is frozen data

`catalog.json`'s `loc` (the TS script's code-line count) is gameplay data: C+ #44, C+ #45 and Classic
#48 read it. It stays exactly as it is in `catalog.json`; nothing recomputes it from Rust.
`gen-loc.ts` and `test/loc.test.ts` are deleted. A card added after v0.3.0 gets its `loc` from
`cargo jackioh catalog loc <script path>` (non-blank, non-comment, non-`use` lines above
`#[cfg(test)]`), which only prints.

## 8. The testkit

`jackioh_engine::testkit` (feature `testkit`; every test crate enables it as a dev-dependency
feature) is `packages/cards/test/_harness.ts`, `_invariants.ts` and `_glow.ts` in Rust, plus
`pub use crate::*;` so a test can name **every** engine item (TS tests reach 165 engine values,
including `make_context`, `register_scripts`, `new_instance`, `place_on_field`, `move_to_zone`,
`settle`). Its verbs are the harness's, snake_cased, and take `serde_json::Value` wherever the TS
took an object literal, so a TS test ports by copying its literals into `json!(…)`:

| TypeScript (`_harness.ts`) | Rust (`testkit`) |
|---|---|
| `const s = scenario({ p1: {…}, p2: {…}, seed?, turn?, active?, lastBoards?, glitchBoards? })` | `let mut s = scenario(json!({ "p1": {…}, "p2": {…} }));` |
| `s.play("core-002", { targets: [...] })` | `s.play("core-002", json!({ "targets": [...] }));` |
| `s.play("core-002")` | `s.play("core-002", json!({}));` |
| `s.attack(attacker, target \| "hero")` | `s.attack(attacker, "hero")` / `s.attack(attacker, target)` |
| `s.answer(selection)` | `s.answer(json!(selection))` |
| `s.endTurn()`, `s.startTurn()` | `s.end_turn()`, `s.start_turn()` |
| `s.switchPosition(card)` | `s.switch_position(card)` |
| `s.activate(card, {…})` | `s.activate(card, json!({…}))` (sends `activatePower` when TS did) |
| `expect(() => s.play(...)).toThrow()` | `s.expect_refused(\|s\| s.play(...));` |
| `expect(() => …).toThrow(/text/)` | `s.expect_refused_with(\|s\| …, "text");` |
| `s.state`, `s.events`, `s.lastEvents` | `s.state()`, `s.events()`, `s.last_events()` |
| `s.view(p?)`, `s.unit(p, lane)`, `s.backrow(p, lane)`, `s.hand(p?)`, `s.pile(p, zone)`, `s.card(ref)`, `s.stats(card)` | same names, snake_cased; `card()` returns `&CardInstance` |
| `s.expectInZone(ref, "graveyard")` | `s.expect_in_zone(ref, "graveyard");` |
| `s.expectStats(ref, { attack: 12, maxHealth: 2 })` | `s.expect_stats(ref, json!({ "attack": 12, "maxHealth": 2 }));` |
| `s.expectEvents([...])`, `s.expectHealth(p, n)`, `s.expectMana(p, n)` | `s.expect_events(json!([...]))`, `s.expect_health(p, n)`, `s.expect_mana(p, n)` |
| `expect(x).toBe(y)`, `toEqual` | `assert_eq!(x, y);` |
| `expect(x).toBeTruthy()` | `assert!(x)` (with §4.4.6's truthiness) |
| `expect(arr).toContain(x)` | `assert!(arr.contains(&x));` |
| `expect(s).toMatch(/re/)` | `assert!(s.contains("…"))` for a literal pattern; a real regex becomes a small hand check (no regex crate) |
| `DEFAULT_SEED`, `DEFAULT_TURN` | same constants |

**Test-only registries.** TS tests swap the global registries (`registerScripts`,
`registerCatalog`) to run fixture cards. Rust keeps one `OnceLock` for production and gives the
testkit a **thread-local override**: `testkit::register_scripts(scripts)` and
`testkit::register_catalog(defs)` set it for the calling thread (each `#[test]` runs on its own
thread; `#[tokio::test]` defaults to a current-thread runtime, so an actor task spawned in it sees
it too), and `catalog::registered_catalog()`/`scripts::script_of()` consult it first, under
`#[cfg(feature = "testkit")]` only. That one `thread_local!` is the only allowed exception to §3's
`RefCell` ban (`#[allow(clippy::disallowed_types)]` on that item alone). Both leak what they are given, so
cards that many tests share are built once in a test support `static` and set with
`testkit::register_shared_cards(defs, scripts)`, which leaks nothing (#8780).

**Stand-in cards** (#3486, `testkit/stand_in.rs`). A test that needs only a card's numbers names a
card whose id spells them out, `"stand-in (3) 9/9"`, `"stand-in (1) 4/4 R12/12"`, `"stand-in (4) 7/7 Armor 7"`
or `"stand-in (0) Spell"` (`STAND_IN_GRAMMAR` gives the grammar; a Unit with no Radiant face written takes
R349's fallback), rather than borrowing a real card a balance patch may change. Under `testkit`,
`catalog::find_def` builds the card on a miss and caches it in a thread-local beside the overrides, each
card leaked as `register_catalog` leaks; a malformed id panics with the grammar. The cache stays out of
`registered()`, so no `query`, random pool, `def_by_index` or deck validation reaches a stand-in and no
seeded draw moves; production builds compile none of it. A stand-in is a Common Core card with no tags,
no script and no text but its keywords, named by its id.

A card reference resolves by catalog id, §5 index or name, as in TS. `s.unit_at(p, lane)` is `s.unit(p, lane)`
that panics on an empty lane, and `testkit::pick` holds the one-pick selection builders (`id`, `instance`,
`card`, `unit_at`, `hero`) and `targets`, a play's `{ "targets": … }` around one; tests take these rather
than a copy (#1826, #3827). `testkit::must(value, what)` is an
`Option`'s value or a panic `expected {what}`, and tests take it too (#2023). `s.count(kind)` and
`s.events_of(kind)` read the log by event type (a `GameEventType` or its string; a string naming none panics),
`s.last_count(kind)` and `s.last_events_of(kind)` the last step's, and `s.offered(p)` is `legal_actions` for that
seat now (#3504). `s.plays_of(card)`, `s.can_play(card)` and `s.play_targets(card)` read one card's offered plays
for its owner, `s.activations_of(card)` and `s.attacks_of(card)` its activations and attacks for its controller;
`testkit::plays_in(state, seat, id)` and `testkit::is_play_of(action, id)` are the same read for a state a test
holds, another seat or one action, and `pick::instance_ids(selections)` the instance ids among a `Selection[]`;
tests take these rather than a copy (#3913). `testkit::invariants::InvariantMonitor`
is `_invariants.ts`'s invariant monitor (used by `cargo jackioh fuzz`). `testkit::glow` is `_glow.ts`.

## 9. The AI crate

`crates/ai/src/lib.rs` re-exports what `packages/ai/src/index.ts` exported (by §4.2), except the R645
emote personas, which are presentation and moved to `apps/web/src/practice/personas.ts` (part 21), and since
issue #5269 live in `jackioh-shared`'s `bots::persona`, which the page calls through the module's `bots` (R5269000).
Fixed here:

```rust
pub fn decide(state: &GameState, seat: PlayerId, options: &mut AiOptions) -> Option<Decision>;
pub struct AiOptions<'a> {
    pub rng: Rng,                                   // the caller reads rng.cursor() back afterwards
    pub budget: SearchBudget,                       // default AI_BUDGET
    pub should_stop: Option<&'a dyn Fn() -> bool>,  // TS shouldStop; the browser's clock, never read by this crate
    pub wrap_up: Option<&'a dyn Fn() -> bool>,      // R3498000: the beam's earlier stop, a host's clock at AI_WRAP_UP_SHARE of its limit (wrap_up_after_ms)
}
pub fn wrap_up_after_ms(limit_ms: i64) -> i64;      // R3498000: the ms into a host's limit at which it fires wrap_up
    // SearchStats gains replied and worldsScored, and Decision::fell_short() a finalist left unscored on a sampled world (R3498000)
    // SearchStats gains replaysCut, the finalist replays a sampled world cut short (R4447000)
pub fn build_ai_deck(rng: &mut Rng, size: i32, options: &AiDeckOptions) -> Vec<String>;
    // AiDeckOptions { banned, include, theme, mana_cap, boost, lean_set: Option<SetName> } (serde camelCase;
    // `leanSet`, R1370: at least ceil(size × AI_DECK.lean_min_share) of the deck from that set; absent, the
    // pre-R1370 draw, a pick that would cost the theme's and the units' floors drawn again from the same
    // roll, R4784000; `format: Option<Format>`, R6368000: only that format's sets dealt, as gating every set
    // outside it would; absent, every set; `even: bool`, R9133000: every card about as likely, the gather lane's;
    // `primed: bool`, R9288000: a player's random deck, `AiDeckOptions::player()`, primed by its first cards)
pub fn build_ai_deck_traced(rng: &mut Rng, size: i32, options: &AiDeckOptions) -> TracedAiDeck;  // { deck, lean_forced }
pub fn redact(state: &GameState, seat: PlayerId) -> GameState;
pub fn ai_to_act(state: &GameState, seat: PlayerId) -> bool;
pub fn lethal_hint(state: &GameState, seat: PlayerId, should_stop: Option<&dyn Fn() -> bool>) -> bool;   // R2102000: a sure win this turn by what `seat` sees
pub fn lethal_hint_counted(state: &GameState, seat: PlayerId, should_stop: Option<&dyn Fn() -> bool>, tally: &dyn NodeCounter) -> bool;   // lethal_hint, each panic it caught counted on `tally` (as R7672000's probes)
pub fn unstoppable_lethal(state: &GameState, seat: PlayerId, should_stop: Option<&dyn Fn() -> bool>) -> bool;   // R2660000: a lethal on the opponent's board that nothing the seat does this turn stops
pub fn unstoppable_lethal_counted(state: &GameState, seat: PlayerId, should_stop: Option<&dyn Fn() -> bool>, tally: &dyn NodeCounter) -> bool;   // unstoppable_lethal, each panic it caught counted on `tally` (as R7672000's probes)
pub fn random_action(state: &GameState, seat: PlayerId, rng: &mut Rng) -> Option<ActionBody>;   // §10.7's policy, via subsystems::choose_action
pub fn greedy_action(state: &GameState, seat: PlayerId, rng: &mut Rng) -> Option<ActionBody>;
pub fn greedy_action_counted(state: &GameState, seat: PlayerId, rng: &mut Rng, tally: &dyn NodeCounter) -> Option<ActionBody>;
pub fn skill_miss_action_counted(state: &GameState, seat: PlayerId, rng: &mut Rng, tally: &dyn NodeCounter) -> Option<ActionBody>;
pub fn one_ply_scores_counted(det: &GameState, seat: PlayerId, candidates: &[ActionBody], tally: &dyn NodeCounter) -> Vec<f64>;
    // R7672000: greedy_action, skill_miss_action and one_ply_scores (the same picks and draws), counting each
    // panic their one-ply probes caught on `tally` (`create_tally_counter()`); play_match and the arena read it
pub fn play_match(config: &MatchConfig, hooks: &mut MatchHooks) -> MatchRecord;
pub const SHADOW_BAN: &[(&str, &str)];              // shadow_ban.rs: (defId, reason), the 11 TS entries, sorted by id
pub const SHADOW_WATCH: &[(&str, &str)];            // empty, as TS
pub fn ai_competence(def_id: &str) -> Option<AiCompetence>;   // R6823000: the card statistics' AI competence, { percent, level, level_penalty, sweep, sweep_penalty } (serde camelCase); None with no complexity level
pub fn card_sweep_penalty(def_id: &str, verdict: SweepStanding) -> u8;   // R8631000: the verdict's points, a watch row pass 2 cleared on every face and tier (pass_2_cleared_everywhere) taking AI_COMPETENCE.watched_cleared
```

## 10. The WASM bindings and the web client's seams

### 10.1 Bindings (`crates/wasm/src/lib.rs`, part 21)

JSON strings in and out; nothing else crosses. The state is the `GameState` JSON object, which TS
keeps behind its opaque `EngineState` brand.

```rust
#[wasm_bindgen] pub fn init();                                                     // panic hook + jackioh_cards::register_all()
#[wasm_bindgen] pub fn catalog() -> String;                                        // CardDefs JSON
#[wasm_bindgen] pub fn catalog_version() -> String;
#[wasm_bindgen] pub fn catalog_at(version_json: &str) -> String;                   // R8355000: CardDefs for the build's or a carried version, or null
#[wasm_bindgen] pub fn puzzle_judge(puzzle_json: &str, log_json: &str) -> String;  // R8355002: jackioh_run::puzzle::judge's PuzzleVerdict
#[wasm_bindgen] pub fn create_game(args_json: &str) -> String;                     // GameState
#[wasm_bindgen] pub fn begin_game(state_json: &str) -> String;                     // ReduceResult
#[wasm_bindgen] pub fn reduce(state_json: &str, action_json: &str) -> String;      // ReduceResult
#[wasm_bindgen] pub fn legal_actions(state_json: &str, player: &str) -> String;    // ActionBody[]
#[wasm_bindgen] pub fn view_for(state_json: &str, player: &str) -> String;         // PlayerView
#[wasm_bindgen] pub fn seat_to_act(state_json: &str) -> String;                    // "p1" | "p2" | ""
#[wasm_bindgen] pub fn hash_state(state_json: &str) -> String;
#[wasm_bindgen] pub fn fold(args_json: &str) -> String;                            // { state, errors }
#[wasm_bindgen] pub fn last_board_for(state_json: &str, seat: &str) -> String;
#[wasm_bindgen] pub fn seat_played_by(state_json: &str, home: &str) -> String;
#[wasm_bindgen] pub fn ai_to_act(state_json: &str, seat: &str) -> bool;
#[wasm_bindgen] pub fn ai_decide(state_json: &str, seat: &str, options_json: &str, deadline_ms: f64) -> String;
    // options: { rngSeed, rngCursor, budget? }; answers { decision: Decision | null, rngCursor };
    // should_stop = js_sys::Date::now() >= deadline_ms (deadline_ms <= 0: no clock), and wrap_up the same at
    // AI_WRAP_UP_SHARE of the time from the call to deadline_ms (R3498000)
#[wasm_bindgen] pub fn lethal_hint(state_json: &str, seat: &str, deadline_ms: f64) -> bool;  // R2102000: jackioh_ai::lethal_hint, the practice AI's lethal hint; deadline_ms as ai_decide's
#[wasm_bindgen] pub fn build_ai_deck(options_json: &str) -> String;
    // options: { rngSeed, rngCursor, size, banned?, manaCap?, theme?, include?, boost?, leanSet? }; answers { deck, rngCursor }
#[wasm_bindgen] pub fn validator(call: &str, input_json: &str) -> String;
    // call ∈ validateDeck | validateTrio | validateLoadout | checkDeckDraft | checkTrioDraft | checkImportRoom | trioConflicts | normalizeName;
    // the input and output are those TS functions' argument and result, as JSON
#[wasm_bindgen] pub fn constants() -> String;
    // one flat object of every rules, AI and run number a client reads (#3093): AI_BUDGET, AI_GATE_BUDGET, SHADOW_BAN_IDS, FIXTURE_BANNED_IDS, FIXTURE_GATED_SETS, AI_DECK (practice, the tutorial harness, the lean toggle, R1370, and their tests),
    // RUN (run_constants's object) and each constant of engineConfig.ts (§5.1) under its own name (DECK_SIZE, …), so a host that is not the web restates none (CLAUDE.md rule 9)
#[wasm_bindgen] pub fn combat_forecast(state_json: &str, seat: &str) -> String;      // R3100000: CombatForecast { attacks: AttackForecast[], lethal } (query.rs's combat_forecast): what each attack `seat` may declare would do, as the board shows it, for the tutorial's coach; the browser and C modules bind it
#[wasm_bindgen] pub fn deal_emote_hand(seed: &str, seat: &str) -> String;          // EmoteId[]: the seat's emote hand for that seed (wire/emotes.rs's deal_emote_hand, R1341), for hotseat and practice
#[wasm_bindgen] pub fn choose_action(state_json: &str, seat: &str, rng_seed: &str, rng_cursor: f64) -> String;
    // §10.7's random policy (subsystems::ai_policy::choose_action); answers { action: ActionBody | null, rngCursor }
#[wasm_bindgen] pub fn engine_tables() -> String;
    // { chaosEffects: [{label}], chaosPlusEffects: [{label}], heroPowerNames: [..], heroPowers: [{name, x, title, radiantTitle, label, radiantLabel}] }
#[wasm_bindgen] pub fn craft_preview(recipe_json: &str, cost: f64, prompt_json: &str) -> String;
    // ME-CRAFT (Meditative #17, R880): the engine's own verdict on a recipe at the chosen cost, a CraftPreview; a malformed recipe throws, an invalid one is a verdict with valid: false;
    // prompt_json is the open prompt's { craftMode, craftOffer } (either absent), so the verdict is its answer's (R1563007)
#[wasm_bindgen] pub fn host(call_json: &str) -> String;
    // #3101: jackioh-shared's match host machine (SPEC §9.5, R79, R265, R268, R672, R738, R744, R1563006, R2685000). A HostCall in ({ call: "stepDuel", host, event, now } | { call: "newDuel", setup, now } | the same for "Duos" | the rematch and Play again books' calls),
    // a HostAnswer out ({ answer: "stepped", host, outputs } | { answer: "steppedDuos", host, outputs } | { view } | { duosView } | { presence } | the books'); the host holds the DuelHost, passes the time in and carries out the outputs in order (crates/shared/README.md, the host contract)
#[wasm_bindgen] pub fn bots(call_json: &str) -> String;
    // #3103: jackioh-shared's ladder bots (SPEC §9.12, R1453, R1454, R641000, R1555000, R1834005). A BotCall in ({ call: "chooseBot", ticket, bots, recent, busy, hour, catalogVersion } | { call: "planPool" | "planGrind" | "newBot" | "drawDecks" | "drawTrio" | "fallbackDue" | "pickIsDue" | "botPick" | "eligibleCosmetics" | "redrawCosmetics" | … }),
    // a BotAnswer out ({ answer: "chosen", bot } | { change } | { ids } | { bot } | { decks } | { trio } | { due } | { row } | { refused } | { holdings } | { draw } | …); the host reads its store into plain records and writes what comes out
#[wasm_bindgen] pub fn game_log(call_json: &str) -> String;
    // #3108: jackioh-shared's game log (SPEC §10.10, R97, R745). A LogCall in ({ call: "view", view, locale } | { call: "gap", locale }), a LogAnswer out ({ answer: "lines", lines: (LogLine | null)[] } | { answer: "line", line }):
    // a line for each event of the view's window, final text as spans in the reader's words, naming no card the viewer may not read; the catalog is the one init registered (crates/shared/README.md, src/log/)
```

### 10.2 Build

`scripts/build-wasm.sh` (part 21): installs nothing that is present; else `rustup target add
wasm32-unknown-unknown` and downloads `wasm-bindgen-cli` 0.2.129's release tarball into
`.cache/bin/`; then `cargo build -p jackioh-wasm --release --target wasm32-unknown-unknown` and
`wasm-bindgen --target web --omit-default-module-path --out-dir apps/web/src/wasm/pkg target/wasm32-unknown-unknown/release/jackioh_wasm.wasm`
(with `--remove-name-section` for a player's build), then writes `pkg/jackioh_wasm_bg.wasm.br`, the module
brotli-compressed (#3183). `apps/web/package.json`'s `predev`, `prebuild`, `prebuild:e2e` and `pretest`
run it. The page fetches only the `.br`; the site Worker serves it with `Content-Encoding: br` and
`Content-Type: application/wasm` (apps/edge/src/routing.ts `precompressedModule`, routed by
wrangler.jsonc's `run_worker_first`), so the browser decodes it as it arrives and the module compiles
while it downloads (§10.3). The deploy jobs
(`promote-production.yml`, `deploy-staging.yml`) install the pinned toolchain the way CI does before
the web build.

### 10.3 The TS wrapper (`apps/web/src/wasm/index.ts`, part 21)

`export async function loadWasm(): Promise<void>` (idempotent; `init()` + `pkg.init()`; it fetches
`jackioh_wasm_bg.wasm.br` and hands the decoded response to `instantiateStreaming`, giving it the
`application/wasm` type a static server that labels the file by its extension leaves out, and refusing,
with the route it missed, a body that arrives still compressed),
`export function loadWasmSync(bytes: BufferSource): void` (for jsdom tests, from
`apps/web/src/test/setup.ts`),
`export function loadWasmOnDemandForTests(load: () => void): void` (tests only, #9033: `setup.ts` registers a
`load` that calls `loadWasmSync`, and the first call that needs the module runs it, `wasmLoaded`,
`whenWasmLoaded`, `loadWasm` and `loadWasmFrom` included; the page and the worker register nothing), and one typed function for each binding the client calls that parses and stringifies, named
as the TS engine named it (`createGame`, `reduce`, `legalActions`, `viewFor`, `hashState`, `fold`,
`lastBoardFor`, `seatPlayedBy`, `aiToAct`, `decide`, `buildAiDeck`, `registeredCatalog`,
`dealEmoteHand`, `catalogAt` and `puzzleJudge` (R8355000, R8355002), `combatForecast` (R3100000: the normal module's own, as the Duos bindings are), `game_log` (#3108: the game log's lines, the normal module's own too), …).
`apps/web/src/main.tsx` starts `loadWasm()` at boot (`src/wasm/engineStart.ts`), and its `EngineGate` holds every
screen that calls the engine until it resolves (#778; the deck builder calls the validator synchronously);
`practice.worker.ts` awaits it before handling a message. On `/` and `/zh-cn` (R9647000) the boot's start waits
until the page has painted and gone idle, or for the first press, key, or pointer or focus on a link or button, or for a
move to another screen, whichever comes first; the scene tables start with it. `loadWasm()` itself never waits, and there is one
download however it starts. While the visitor stays on `/`, the sound tables wait for the first gesture, the
flavour lines for a card opened, and an English reader is sent no Chinese card tables.

### 10.4 `apps/web/src/wire/` and the aliases

So that the ~150 web files that import `@jackioh/shared`, `@jackioh/engine`, `@jackioh/engine/config`,
`@jackioh/validator`, `@jackioh/cards`, `@jackioh/ai` and `@jackioh/cards/*.json` need no edit (`registerAll()` calls aside: there is nothing to register, so part 21 deletes them), `apps/web/vite.config.ts`,
`apps/web/vitest.config.ts`, `apps/web/tsconfig.json`, `e2e/tsconfig.json` and the component-test
config alias them:

| Import specifier | Resolves to |
|---|---|
| `@jackioh/shared` | `apps/web/src/wire/index.ts`: `export * from "./generated/…"` + the hand-kept helpers |
| `@jackioh/engine/config` | `apps/web/src/wire/engineConfig.ts` (generated, §5.1) |
| `@jackioh/engine` | `apps/web/src/wire/engine.ts`: the `../wasm` functions under their TS names, `type GameState` (generated), `createRng`/`type Rng` from `./rng.ts` (a copy of `packages/engine/src/rng.ts` whose object also carries `readonly seed`), and `subsystems` = `{ CHAOS_EFFECTS, CHAOS_PLUS_EFFECTS, HERO_POWER_NAMES, HERO_POWERS }` from `engine_tables()` plus `chooseAction(state, seat, rng)` over `choose_action`, which then draws the TS `rng` forward to the returned cursor |
| `@jackioh/validator` | `apps/web/src/wire/validator.ts` (types + WASM-backed functions) |
| `@jackioh/cards/catalog.json`, `@jackioh/cards/flavour.json` | `crates/cards/catalog.json`, `crates/cards/flavour.json` |
| `@jackioh/cards` | `apps/web/src/wire/cards.ts` (`CATALOG`, `CATALOG_VERSION`, `type CardFlavour`) |
| `@jackioh/ai`, `@jackioh/ai/config` | `apps/web/src/wire/ai.ts` (`decide`, `aiToAct`, `lethalHint` (R2102000), `buildAiDeck` over WASM; `AI_BUDGET`, `AI_GATE_BUDGET`, `SHADOW_BAN_IDS`, `type SearchBudget`; the emote personas are `jackioh-shared`'s, through `bots`, R5269000) |
| `../../server/src/config` (relative, 23 web and 10 e2e files) | replaced by `@jackioh/server-config` → `apps/web/src/wire/serverConfig.ts` (generated, §5.1); part 21 rewrites those import lines |

The hand-kept helpers are the runtime values the web imports from `@jackioh/shared` today
(`keywordKey`, `fillParams`, `opponentOf`, `hasKeyword`, `SHIPPED_SETS`, `PARAM_PLACEHOLDER`,
`readCodeInput`, `normalizeCodeText`, `findCodeInText`, `formattedCaret`, `isCodeSeparator`,
`excludedCharacters`, `portraitOrDefault`, `pickPortrait`, `isPortraitId`, `PORTRAITS`,
`PORTRAIT_IDS`, `DEFAULT_PORTRAIT`, `isEmoteId`, `isVoiceEmote`, `isCollectedEmote`, `emoteGate`, `EMOJI_EMOTE_IDS`,
`DEALT_EMOJI_EMOTE_IDS`, `COLLECTED_EMOTE_IDS`, `VOICE_EMOTE_IDS`, `EMOTE_IDS`, `EMOTE_HAND_SIZE`, `EMOTE_HAND_VOICE`, `handHolds`, `parseAim`, `aimKey`, and
`stats.ts`'s formatters): part 21 copies their TS
sources from `packages/shared/src/` into `apps/web/src/wire/{catalog,codes,emotes,aim,stats}.ts`
unchanged. The Rust server needs the same functions; part 5 ports them to `crates/engine/src/wire/`.
Both sides test against one fixture, `crates/engine/tests/fixtures/code-input-cases.json` (from
`packages/shared/test/fixtures/code-input-cases.ts`, part 5), so they cannot drift.

### 10.5 The C module (removed, #6052)

The C WebAssembly module, the bindings as `extern "C"` functions for a host that is not JavaScript
(#3093), and the Luau start of the Roblox port on it (#2898) were removed on the owner's call (#6052).
Git history keeps both for a port that starts again.

## 11. The server

The Rust server serves the **same** routes, statuses, headers, JSON bodies, WebSocket frames, close
codes and database rows as `apps/server`, with the deltas listed below and nothing else. Research C
§2–§4 is the contract; parts 18–20 copy the tables they need.

### 11.1 Module tree (`crates/server/src/`; `lib.rs`, `main.rs` and every `mod.rs` are part 1's)

```
main.rs        clap: serve (default) | release (migrate, seed-catalog, serve) | migrate | seed-catalog | seed-accounts | season-start | stats-cards | stats-import
lib.rs         pub mod env; pub mod config; pub mod app; pub mod auth; pub mod api; pub mod actor; pub mod ranked; pub mod db; pub mod cli;
env.rs         ← src/env.ts (part 18): every variable, same names, defaults and refusals (E2E with production refused)
config.rs      ← src/config.ts (part 18): every constant, server and client-only; ROOM_CODE_TTL_SECONDS = 900 added (rule 9)
app.rs         ← src/index.ts (part 18): App, the route table, boot, background loops
auth.rs        (part 18) the Auth enum (from src/api/auth.ts's provider half and src/api/e2e.ts's fixture auth)
api/<x>.rs     ← src/api/<x>.ts (parts 18 and 19, by PORT-MAP)
actor/<x>.rs   ← src/match/<x>.ts (part 19); actor.ts → match_actor.rs (clippy's module_inception)
ranked/<x>.rs  ← src/ranked/<x>.ts (part 18), pure; since #3105 `jackioh-shared`'s (crates/shared/src/ranked/), which the server re-exports as `ranked`
db/store.rs    (part 20) the Db and Tx enums and every store method (← src/api/ports.ts's Store half)
db/pg.rs       (part 20) ← src/db/store.ts: one free async fn per store method over sqlx
db/fake.rs     (part 20) ← src/api/memory-stores.ts + e2e-store.ts: one free fn per store method over FakeData
db/migrate.rs  (part 20) ← src/db/migrate.ts
cli/<x>.rs     (part 20) ← src/db/{seed-catalog,seed-accounts,season-start,card-stats,import-dev-records}.ts
daily/<x>.rs   (#3727, SPEC §9.13) daily games over plain HTTPS, no actor: games (read, act, settle, list), invites (challenges, seeks), notify (sweep, email, settings), webpush (RFC 8291, RFC 8292)
runs.rs        (#6027, R6027000) POST /api/runs/finished: a finished Dungeon run's or Assault attempt's count in run_daily, and its store (pg and fake)
puzzles/       (#8356, #8357, #8358, #8359, #8362, #8366, SPEC §17.8-§17.15) Infinite's server half, the Daily puzzle, Puzzle Rush, Rush battles, the leaderboards and the Hall of Fame: daily (GET /api/puzzles/daily, the day's stream, the streak), mod (GET /api/puzzles/next, POST /api/puzzles/attempts, GET /api/puzzles/:id/solution; the pick, the serve check, the judge, the rating), rush (POST /api/puzzles/rush, GET /api/puzzles/rush/:id, POST /api/puzzles/rush/:id/submit; the aims, the runs, the puzzles.rush sweep), battles (/api/puzzles/battles: challenges, the rated queue, GET :id, the settling; the simulated opponent is jackioh-shared's puzzle::ghost), boards (GET /api/puzzles/leaderboards), hall (GET /api/puzzles/hall, the card backs), store (pg and fake: puzzles, puzzle_attempts, puzzle_profiles, rush_runs, rush_battles, rush_battle_challenges), pool (the puzzles.pool loop)
battlegrounds/puzzles/ (#9973, SPEC §18.15) Battlegrounds puzzles' server half, on the card game's helpers and limits (App.puzzles) with App.bg_puzzles beside them: mod (GET /api/battlegrounds/puzzles/next, me and :id/solution, POST /api/battlegrounds/puzzles/attempts), daily (GET /api/battlegrounds/puzzles/daily, a puzzles::daily::DailyKind), pool (a step of the puzzles.pool loop), hall (#9975: GET /api/battlegrounds/puzzles/hall and hall/:id/solution, POST hall/attempts, over jackioh_run's bg_hall_of_fame), store (pg and fake: battlegrounds_puzzles, battlegrounds_puzzle_attempts, battlegrounds_puzzle_profiles)
admin/daily.rs (#6026, R6026000) the dev dashboard's figures by day in admin_daily: the reads, the build, the `admin.daily` loop and its store (pg and fake); the routes are api/admin.rs's
admin/peaks.rs (#6081, R6081000) each day's peaks: the sample the loop takes, memory's held days, and the max-merge a pass and the drain store
bot_api/       (#7858, SPEC §9.14) bot tokens: mod (format, hash, `Via`, `resolve_bot`, the task-local token `Db::begin` stamps), store (pg and fake: `bot_tokens`, and #7859's `bot_conduct`), account (mint, list, revoke), facade (`/api/bot/v1`) and seat (#7859: the `jackioh.bot.v1.` subprotocol, a bot's upgrade, `SeatDriver`, the seat check and `BotConduct`), and conduct (#7860: `reassess`, `admission`/`admit`, the `HourTally`, `GET /api/bot/v1/standing` answering `jackioh_shared::bot_api::BotApiStanding`, the moderation list; store's `bot_standing_*` and `bot_hour_counts_*`, the feed's `botStanding` kind), and arena and arena_store (#7861: the qualifier and the Bot Arena: `post_qualify`, the arena queue and its `sweep`, `rate_result`, `pays`, the public leaderboard; `bot_arena_matches`, `bot_arena_tickets`, `bot_arena_ratings`, migration 0120), and people and people_store (#7862: the ranked and unranked token queues, `people_tickets`, seat bindings, a token's ladder reads, a token's challenge and Report bot; `queue_ticket_terms`, `bot_people_seats`, `bot_people_ratings`, `bot_people_ranks`, `bot_reports`, `bot_challenges`, migration 0121)
```

A daily game's boundary (#3727) is plain HTTPS, so a client with no socket and no engine (a Roblox
server, later) can play one: the caller's `view_for`, legal actions and the forecast of its attacks (R3855000)
under the game's catalog, the `seq` an action is sent `after`, and the clock as `jackioh_shared::host::daily`'s `DailyHold`s
(`apps/web/src/wire/generated/DailyHold.ts`). The routes are `crates/server/README.md`'s "Daily games".

### 11.2 The shared shapes (frozen)

```rust
// app.rs (part 18)
pub struct App {
    pub env: env::Env,
    pub db: db::Db,
    pub auth: auth::Auth,
    pub matches: actor::registry::Registry,          // part 19
    pub limiter: api::http::RateLimiter,             // part 18
    pub catalog: Arc<api::catalog::Catalog>,         // part 18: defs JSON, version, deployed commit; `Arc` so test apps share one (#8780)
}
pub async fn build(env: env::Env) -> anyhow::Result<std::sync::Arc<App>>;     // PgStore or, under E2E=1, FakeStore + E2eAuth + fixtures (R144)
pub fn router(app: std::sync::Arc<App>) -> axum::Router;                       // /ws/match + one fallback that runs api::http::dispatch
pub async fn serve(env: env::Env) -> anyhow::Result<()>;                       // build, spawn loops, listen on $PORT

// api/http.rs (part 18): TS's own router, so its order and its 404-for-a-wrong-method survive
pub struct Req { pub caller: Option<Caller>, pub params: indexmap::IndexMap<String, String>,
                 pub query: indexmap::IndexMap<String, String>, pub body: serde_json::Value, pub address: String,
                 pub headers: axum::http::HeaderMap }
pub struct Caller { pub profile: db::Profile, pub user: auth::AuthUser }
pub enum AuthLevel { None, User, Active }
pub type ApiResult = Result<axum::response::Response, ApiError>;
pub struct ApiError { pub code: ApiErrorCode, pub message: String, pub details: Option<serde_json::Value>, pub retry_after_ms: Option<i64> }
pub fn json(status: u16, body: serde_json::Value) -> axum::response::Response;  // content-type and cache-control as TS
// every handler, in parts 18 and 19, has exactly this shape and the TS handler's name snake_cased:
//     pub async fn <name>(app: &App, req: Req) -> ApiResult
// app.rs's ROUTES lists (method, path, AuthLevel, handler) in TS's allRoutes() order, wrapping each
// handler with a macro `h!(api::queue::enqueue)` into a boxed-future fn pointer.

// auth.rs (part 18)
pub enum Auth { Supabase(SupabaseAuth), Amplify(amplify::AmplifyAuth), E2e(E2eAuth) }
impl Auth {
    pub async fn verify(&self, token: &str) -> Result<AuthUser, AuthError>;
    pub async fn sign_in(&self, email: &str, password: &str) -> Result<Session, AuthError>;  // E2e only; a real provider answers unavailable
    pub async fn delete_user(&self, user_id: &str) -> Result<(), AuthError>;
}

// db/store.rs (part 20): no trait, two variants, every method on Tx
pub enum Db { Pg(sqlx::PgPool), Fake(std::sync::Arc<tokio::sync::Mutex<fake::FakeData>>) }
pub enum Tx<'a> { Pg(sqlx::Transaction<'a, sqlx::Postgres>), Fake(fake::FakeTx<'a>) }
impl Db {
    pub async fn begin(&self, claim_sub: Option<&str>) -> Result<Tx<'_>, StoreError>;  // Pg: BEGIN; SET LOCAL role service_role; request.jwt.claim.sub (store.ts's rule 2)
}
impl Tx<'_> {
    pub async fn commit(self) -> Result<(), StoreError>;
    // one method per TS Store method, named <substore>_<method> snake_cased, TS's argument order:
    //   profiles_get_by_id, profiles_get_by_user_id, profiles_get_many, profiles_create, profiles_set_status,
    //   profiles_set_glicko, profiles_set_in_match, profiles_remove,
    //   profiles_username_tag_for, profiles_default_username_tag,
    //   profiles_claim_username, profiles_answer_username_prompt (R1434, R1435),
    //   matches_create, matches_get, matches_append_actions, matches_actions, matches_set_clocks, matches_finish,
    //   matches_live, matches_mode_of, matches_discard_open, matches_forget_voided, …,
    //   activate_account, purge_expired   (the root methods keep their names)
    // each body: match self { Tx::Pg(t) => pg::<name>(t, …).await, Tx::Fake(f) => fake::<name>(f, …) }
}
// TS's store.tx(async (t) => …) becomes: let mut tx = app.db.begin(sub).await?; …; tx.commit().await?;
// TS's ProfileStore.setRating (no caller) is not ported.

// actor/registry.rs (part 19)
pub struct Registry { /* live actors by match id; a finished one stays until reap_finished drops it after its rematch window, or a restart */ }
impl Registry {
    pub fn new() -> Registry;
    pub async fn start(&self, app: &std::sync::Arc<App>, input: StartMatchInput) -> Result<(), api::http::ApiError>;
    pub async fn attach(&self, app: &std::sync::Arc<App>, match_id: &str, profile_id: &str, socket: actor::ws_server::Socket) -> Result<(), AttachError>;
    pub fn has(&self, match_id: &str) -> bool;
    pub async fn stop(&self, match_id: &str);
    pub fn presence_of(&self, match_id: &str) -> Option<PerPlayer<bool>>;
    pub async fn reap_finished(&self, now: i64) -> Vec<String>;
    pub fn summaries(&self) -> Vec<actor::match_actor::LiveSummary>;  // R6023000: each actor in memory, finished ones too, never rebuilt
}
// actor/ws_server.rs (part 19)
pub async fn handle(app: std::sync::Arc<App>, req: axum::extract::Request) -> axum::response::Response;  // the /ws/match upgrade
// background loops app.rs spawns (names fixed):
//   api::queue::run_matchmaker(app) (3 s), api::series::run_sweeper(app) (5 s),
//   api::results::run_reaper(app) (30 s), api::retention::run_purge(app) (boot + hourly),
//   api::ranked::open_season(&app) (once at boot)
```

Tests (`crates/server/tests/`): `support/deps.rs` (part 18) exposes `pub async fn test_app() -> Arc<App>`
(FakeStore, E2eAuth, the E2E fixtures) and `pub async fn call(app, method, path, token, body) ->
(u16, HeaderMap, Value)` (a `tower::ServiceExt::oneshot` over `router`). `support/engine.rs` (part
19) ports `test/fakes/engine.ts`'s test cards (`test-prompt-self`, `test-prompt-enemy`,
`test-lethal`) as real engine scripts installed with the testkit override (§8); the server links
the real engine and has no `Engine` trait. `support/socket.rs` (part 19) is a fake socket over an
mpsc channel. Time: `tokio::time::pause()` and `advance()` replace the TS manual timers.

### 11.3 Fixed decisions

- **No traits** on the server: `Db`, `Tx` and `Auth` are enums with one variant per implementation
  (two each). TS's other ports go: `Timers` → `tokio::time`, `Logger` → `tracing` JSON lines with the
  same `event` names (`api.forwarded_for`, `server.listening`, `match.fold.errors`, …), `Ids` →
  `uuid` + `getrandom`, `Hashes` → functions in `api/crypto.rs`, `EnginePort` → direct calls into
  `jackioh_engine`, `loadStore`/`STORE_EXPORT_CANDIDATES`/`StoreUnavailableError` → nothing.
- **Router**: TS's matcher, in TS's order; a wrong method on a known path answers **404**
  `not_found` "method not allowed for this path"; preflight `OPTIONS` answered by the CORS layer
  first (`api/cors.rs`); bodies over `API_MAX_BODY_BYTES` (131,072 bytes since issue #2204) are 400; a body that is not a JSON object is 400.
- **WebSocket** at `/ws/match` on the same port. The token comes from an offered `jackioh.bearer.`
  subprotocol, its UTF-8 in base64url without padding (R1379000; a `?token=` in the address is never
  read, #7257); the unused `Authorization` path is dropped, and only `jackioh.v1`
  is echoed. A frame over 65,536 bytes closes with
  1009 (one check). `joinRoom` frames are answered `malformed`. The action nonce is read only inside
  `action` (the client's form). The client's handler for a `legal` frame the server never sends is
  deleted (part 21).
- **Migrations**: `db/migrate.rs` keeps the ledger `app.migrations(filename, applied_at, checksum)`,
  the checksum (FNV-1a 32 over UTF-16 code units, 8 hex, the same function as §5.2's), `REWRITTEN =
  {"0013_retention_purge.sql": ["16b93e4d"]}` and `pg_advisory_xact_lock(0x6a61636b)` per file;
  the files are embedded with `include_str!`. `tests/store/migrations_pinned.rs` pins every checksum.
- **The catalog version** is `jackioh_cards::catalog_version()`, compiled in from
  `crates/cards/patches/patches.json`. `CATALOG_VERSION` in the environment is still read, but only
  to warn when it disagrees: the compiled-in version is served either way, so a stale dashboard value
  never stops a deploy (#488; it first refused to boot, which made every card patch a hand edit).
  `GET /api/catalog` keeps `x-deployed-commit`, from `RENDER_GIT_COMMIT` then and `DEPLOYED_COMMIT` now.
- **Routes dropped** (unused): `POST /api/auth/signup` (503 in production). `GET /api/catalog/:version`
  stays, since R388 and §9.4 promise it (#2160). `POST /api/auth/signin` stays under `E2E=1` only. The legacy queue body (`deckIndex`, no `mode`)
  goes; `e2e/cypress/e2e/99-online-smoke.cy.ts` moves to `{ mode: "bo1", deckId }` (part 21).
- **All Random's lean** (#549, R1372; #924, R924000): "More cards from" is a request field, not a
  socket frame (the queue, the rooms and the rematch are HTTP routes, and `actor/protocol.rs` carries
  none of them): `leanSet: "newest" | <a shipped set>` on `POST /api/queue` and `POST /api/rooms` /
  `POST /api/rooms/:code/join` in mode `random`, and on `POST /api/matches/:id/rematch`; absent or
  `null` is none, anything else is 400, and an older client's `leanNewest: true` reads as "newest".
  `GET /api/matches/:id/rematch` answers `mode` beside the offers. The pick is the engine's
  `LeanPick` (`wire/catalog_types.rs`) and waits in `tickets.lean_set` and, for a room's host,
  `matches.room_lean_set` (migration 0036); a rematch offer's waits with the offer in memory.
  `actor::engine::deal_random_deck(seed, lean: Option<SetName>)` deals a seat's deck, `lean_of(pick)`
  resolving "newest" to the engine's `newest_shipped_set()` (R1371) at deal time; the client mirrors
  `LeanPick` and `newestShippedSet()` in `src/wire/catalog.ts` to name the choices, and never deals.
- **The emote hand** (#545, R1340–R1345): the pool is twenty-four `EmoteId`s (the ten, then MN03's
  fourteen emoji), and each seat is dealt `EMOTE_HAND_SIZE` (8) of them, `EMOTE_HAND_VOICE` (3) voice
  lines and five emoji, by `jackioh_engine::deal_emote_hand(seed, seat)` on the stream
  `"{seed}:emotes:{seat}"` (never the match rng). The actor deals each account's hand by the seat it
  began in when it is built, and the `portraits` frame gains the receiving account's own:
  `{ "type": "portraits", "p1", "p2", "emotes": EmoteId[] }` (`ServerMessage::Portraits { p1, p2,
  emotes }`), on attach and on `hello` alike; the opponent's hand is never sent. An `emote` frame whose
  id is in the pool but not in the sender's hand parses, and the actor drops it before the rate gate
  (`hand_holds`), relaying nothing, answering nothing and logging `match.emote.outside_hand`; an id
  outside the pool is still `malformed`. The client reads a missing or `null` `emotes` as a server that
  deals none and shows its default hand (`apps/web/src/emotes/hand.ts`); hotseat and practice deal
  both seats through the `deal_emote_hand` binding.
  Since #10041 (R10041000–R10041003) the pool goes on with the 24 of `COLLECTED_EMOTE_IDS`, each the
  account cosmetic `emote-<id>`, which no deal draws (`DEALT_EMOJI_EMOTE_IDS`). A seat's hand is its
  account's pick, the settings group `emotes` (`voice1`–`voice3`, `emoji1`–`emoji5`), frozen on
  `Loadout.emotes` as the match starts, else the deal. It is on no `SeatLoadout`, so the `portraits` frame
  is the only one that carries it, to its own seat.
- **Loadouts** (#1834, R1834000–R1834005): two frames ride beside `portraits`, never in `PlayerView`.
  `{ "type": "loadouts", "p1", "p2" }` (`ServerMessage::Loadouts { p1, p2 }`), each a `SeatLoadout`
  `{ table, field, cardBack, foil, finish, border, starshipHull, starshipLivery, starshipTrail,
  starshipPieceSkin }` of registry ids (the four Starship picks since #3335, R3335000, each its kind's
  default when a stored frame lacks it), goes on `hello` and attach
  before the view and to a watcher as it attaches; `{ "type": "cardLoadouts", "seat", "cards" }`
  (`ServerMessage::CardLoadouts { seat, cards }`), `cards` a list of `{ cardId, foil?, finish?,
  border?, fullArt? }` (`fullArt` `true` for the card's still Epic full art, or a Legendary's, a
  Mythic's or an Animated art's id, R2655000, R2715000), goes after the first view to a socket that shows a card that seat's deck
  dealt, once per socket (`jackioh_shared::loadout::shown_defs`, `cards_due`). Both are read off
  `matches.loadouts` (migration 0061; a jsonb column, not the retired `loadouts` tables), which
  `Registry::start` freezes (`jackioh_shared::loadout::SeatPicks::freeze`, #3102). A replay page
  (`GET /api/replays/:matchId`, `ReplaySteps`) gains `loadouts` (`{ p1, p2 }`, the same halves) and
  `cardLoadouts` (`[{ seat, cards }]`, the cards its steps show). #3976 (R3976000): and `portraits`
  (`{ p1, p2 }`, the match row's, `vanilla` before them). #3013 (R3013002): a frozen loadout
  holds `stamps` (`[{ cardId, stamp }]`, each dealt card's proficiency stamp), and a `cardLoadouts`
  frame and a replay page's entry carry the stamps of the cards they send, `{ seat, cards, stamps? }`,
  `stamps` left out when none, by the same send rule; two more `Active` routes, `GET /api/proficiency`
  → `{ cards }` (`{ cardId, plays, level, stamp }`) and `PUT /api/proficiency/stamp` `{ cardId, stamp }`
  (`api/proficiency.rs`, over `public.card_proficiency`, migration 0081; R3013000, R3013001). Three routes, all `Active`:
  `GET /api/card-picks` → `{ cards }`, `PUT /api/card-picks` `{ cardId, foil?, finish?, border?,
  fullArt? }` (absent keeps, `null` clears; `fullArt` a boolean or a full art's id, `full-art-…` or `animated-…`, R2655000, R2715000) and `POST /api/card-picks/upload` `{ cards }`
  (`api/card_picks.rs`, over `public.card_cosmetic_picks`). The client reads the frames in
  `apps/web/src/game/net.ts` and `src/cards/loadouts.ts`; without them every seat but the viewer's
  draws the defaults.
- **Post-game frames** (#3213, R3213000): two frames ride beside `portraits` on `/ws/match`, never in
  `PlayerView`, each built for its seat alone (`jackioh_shared::host::post_game::PostGameFrame`, generated
  to `apps/web/src/wire/generated/PostGameFrame.ts`). A match in no series sends `{ "type": "rematch",
  "v", "youOffered", "opponentOffer", "opponentHere", "matchId", "mode" }` (`mode` `"bo1"` or `"random"`,
  `RematchMode`), the seat's `GET /api/matches/:matchId/rematch` answer, and none when a bot token drives
  either seat (that GET is 409 `automated_seat`, R8804000); a Conquest game sends
  `{ "type": "series", "v", "series" }`, the seat's `SeriesView` as `GET /api/matches/:matchId/series`
  answers it. Each goes after the portraits of every `hello` and attach, and again when the rematch book,
  a seat's presence or the series changes; `v` is the server's `POST_GAME_FRAME_VERSION` (exported to
  `serverConfig.ts`), and the client reads only a frame of the version it knows, keeps the newest in its
  match snapshot and polls neither GET while its open socket has sent one.
- **The dev dashboard's player lookups** (#6080, R6080000): two more `Active` routes in `api/admin.rs`,
  behind `admin_caller` as every `/api/admin/*` route is, which nothing sends since
  the dashboard's app went (R9312000). `GET /api/admin/players?name=` → `{ players, more }`, each player
  `{ profileId, username, createdAt, lastSeenAt, rating: { constructed, random }, banned }` (each rating
  `{ rating, deviation, volatility }`, `lastSeenAt` `null` when never seen), at most `ADMIN_PLAYERS_PAGE`;
  a name under `ADMIN_PLAYERS_NAME_MIN_LENGTH` is 400. `GET /api/admin/players/:profileId/matches?before=`
  → `{ matches, nextBefore }`, each match `{ matchId, mode, opponent: { profileId, username, kind:
  "person" | "bot" | null }, result: "win" | "loss" | "draw", endedAt, turns, logKept }`,
  `ADMIN_PLAYER_MATCHES_PAGE` at a time, `nextBefore` the replays list's cursor; 404 for no such account.
  Each answered lookup writes an `admin_actions` row. The search reads 0112's
  `profiles_username_key_c_idx` (`db::pg::PROFILES_SEARCH_USERNAME_SQL`), the matches 0101's seat indexes
  (`MATCHES_OF_PROFILE_SQL`, `MATCHES_OF_PROFILE_BEFORE_SQL`); `tests/store/admin_plans.rs` holds the plans.
- **Kept on purpose**: E2E mode (fixture tokens and codes are a contract with `e2e/support/config.ts`),
  rematch offers held in memory, finished actors kept in memory through their rematch window (`Registry::reap_finished`), the `vanilla` portrait default for
  old rows, `matches.mode` fallbacks for old rows, the retired `loadouts` tables.
- **Deploy**: `crates/server/Dockerfile` (multi-stage: `rust:1.101-slim` builds
  `cargo build --release -p jackioh-server`; `debian:bookworm-slim` with `ca-certificates` runs
  `/app/jackioh-server release`), now run in a Cloudflare container behind the
  site's Worker (`wrangler.jsonc`, `apps/edge`), with the same env contract minus the Node-only keys
  (`NODE_VERSION`, `CYPRESS_INSTALL_BINARY`) and Render's `RENDER_GIT_COMMIT`, now `DEPLOYED_COMMIT`.
  `NODE_ENV` is still read (E2E refusal).

## 12. The `jackioh` CLI

`crates/tools`, binary `jackioh`, run as `cargo jackioh <cmd>` (the alias of §1). `main.rs` is part
1's: a clap `enum Command` with one variant per row below, each holding `<module>::Args` and calling
`<module>::run(args) -> anyhow::Result<()>`; each module (owned by the part named) defines its own
`#[derive(clap::Args)] pub struct Args` and `pub fn run`. Exit code 0 on success, 1 on a failed check,
2 on bad usage. Output to stdout, nothing interactive.

| Command | Module | Part | Replaces | Does |
|---|---|---|---|---|
| `fuzz [--from N] [--seeds N] [--handicap]` | `fuzz.rs` | 22 | `pnpm fuzz`, `fuzz.test.ts`, `fuzz-handicap.test.ts` | random-policy games exactly as `fuzz.test.ts` seeds and deals them; every invariant `testkit::invariants` lists checked at each applicable step; `fold(args, log)` hash equals the live hash; rayon-parallel |
| `replay` | `replay.rs` | 22 | `e2e/support/tasks/replay-runner.ts`'s TS fold | reads `{seed, decks, log, handicaps?, dealt?, lastBoards?, glitchBoards?, sandbox?}` on stdin, prints `{"hash", "errors"}` |
| `trace <matchup> <n>` | `trace.rs` | 22 | `packages/ai/scripts/trace.ts` | prints one gate game turn by turn |
| `catalog check` | `catalog.rs` | 22 | `validate-catalog.ts`, the catalog/registry/references/params/radiant-standard tests | data checks |
| `catalog loc <path>` | `catalog.rs` | 22 | `gen-loc.ts` | §7.5 |
| `catalog-version` | `catalog.rs` | 22 | `scripts/catalog-version.mjs` | prints the newest version in `patches.json` |
| `patches <version> <date> "<title>"`, `patches check`, `patches ship`, `patches cut` | `patches.rs` | 22 | `packages/cards/scripts/{patches,patch,patches-io,versions,naming}.ts` | same files, same formats; from R1329000 to R3049000 a fragment could claim the win-rate table (`winRates`) and `ship` wrote each version's table to `patches/win_rates/<version>.json` with its blob in `shipped.json` (`winRatesBlob`); since R3049000 none is claimed or written, and those files stay the frozen tables of the versions before it; since R1366000 a fragment is `pending/<slug>.json` with no version, `plays` and `rule`, and `ship` names each version from its tier and records `tier` and `plays`; since R3944000 `ship` names only majors and micros, a major recording the micros it rolls up in `includes`, and `cut` (no TypeScript original) writes the day's patch, its `includes` the micros since the newest major or patch |
| `gate [--full] [--shard k/K] [--out dir]`, `gate merge <dir>` | `gate.rs` | 22 | `pnpm ai:gate`, `gate-*.test.ts`, `gate-merge.ts` | the two matchups (R10153000), plus the perf gate |
| `sweep [ids…] [--pass2 …] [--report …]` | `sweep.rs` | 22 | `pnpm ai:sweep` | R186's two-pass sweep; prints `SHADOW_BAN` rows |
| `stats [--games N] [--patch v] [--out file]` | `stats.rs` | 22 | `pnpm ai:stats` | R378's development run |
| `golden check`, `golden bless [--seeds N]` (retired in #2578), `golden record` | `golden.rs` | 23 | — | §13 |
| `spec check`, `spec index` | `spec.rs` | 28 | `pnpm rulings:coverage`, `rulings.test.ts` | §15 |
| `arena …`, `agent` | `arena.rs`, `agent.rs` | 29 | `ladder/`, `duel.ts` | §14 |
| `compare-ai [--against <version\|commit>] [--deals N] [--shard k/K]`, `compare-ai merge [dir]` | `compare_ai.rs` | #10153 | — | this build's AI against an older one on today's cards (R10153001) |
| `bot-api openapi [--check]` | `bot_api.rs` | #7864 | — | the Bot API's `openapi.json` from the v1 snapshot (R7864000) |
| `bot-play --server <url> --mode qualify\|arena\|solo` | `bot_play.rs` | #7864 | — | the Bot API's reference bot, through the facade and the match socket alone (R7864001) |

## 13. Golden traces

> **Historical (#2578).** The 240 games below, the oracle of the TypeScript → Rust port, are retired, and `golden bless` with them. The
> format lives on: `golden record --seeds A..B [--force ids] [--core] [--start run|dealt|last-boards|glitch-boards] [--format id] --out <path>` (`--core` deals the decks, and a `--start last-boards` or `glitch-boards` game's boards, from Core cards alone; `--start` and `--format` set every game up as §10.7's gate does, from its own seed streams, #7332) writes §13.3's lines from the build it runs on, and
> `golden check --file <path>` replays them with §13.2's hashes on any build; `golden check` alone folds the hotseat fixture to
> `HOTSEAT_HASH` (now `fa708f6b`), one pinned co-op record to `DUOS_HASH`, one pinned handicapped record
> (`tests/fixtures/handicap-golden.json`, §13.1's seed 224 dealt with `--core`) to `HANDICAP_HASH` and one pinned dungeon-fight record
> (`tests/fixtures/runstart-golden.json`, seed 32 dealt with `--start run --core`) to `RUN_START_HASH`, and seven more pinned records, six of seed 58 (`tests/fixtures/{dealt,lastboards,glitchboards,core,classic,meditative}-golden.json`, five dealt with `--core`: with `--start dealt`, `--start last-boards`, `--start glitch-boards`, `--format classic` and `--format meditative`, and a `core` format game with `--format core` and no `--core`, since the format holds Core alone) and a Stinkyscape one (`stinkyscape-golden.json`, seed 92, `--format stinkyscape` with no `--core`, since the format holds no Core card) to `DEALT_HASH`, `LAST_BOARDS_HASH`, `GLITCH_BOARDS_HASH`, `CORE_HASH`, `CLASSIC_HASH`, `MEDITATIVE_HASH` and `STINKYSCAPE_HASH`, the state hash its last step ends on
> (`crates/tools/src/golden.rs`, #7646, #7751, #7930). Each record replays identically with every random pool rotated, since a pool that names no set draws from every set (R380)
> and Core decks alone would not hold it still; a unit test folds all eleven fixtures with every pool rotated (#7130, #7646, #7751, #7930).
> A change to a handicapped game's fold moves `HANDICAP_HASH` and regenerates the record
> (`golden record --seeds 224..224 --core --out crates/tools/tests/fixtures/handicap-golden.json`) with the ruling that moved it, and the dungeon-fight record's
> (`golden record --seeds 32..32 --start run --core --out crates/tools/tests/fixtures/runstart-golden.json`) likewise, and each of the seven start records
> (`golden record --seeds 58..58 --start dealt --core --out crates/tools/tests/fixtures/dealt-golden.json`, `--start last-boards` into `lastboards-golden.json`, `--start glitch-boards` into `glitchboards-golden.json`, `--format core` into `core-golden.json` with no `--core`, `--format classic` into `classic-golden.json` and `--format meditative` into `meditative-golden.json`, each with `--core` but the `core` one; `golden record --seeds 92..92 --format stinkyscape --out crates/tools/tests/fixtures/stinkyscape-golden.json`). The co-op
> record is regenerated the same way, from its pinned setup (`golden record --duos --out crates/tools/tests/fixtures/duos-golden.json`), and a test holds the file to what the command writes.
>
> **Battlegrounds and Assault (#10819).** `golden check` also folds one lobby (`tests/fixtures/bg-golden.json`, to `BG_HASH`) and one Infinite Assault attempt (`tests/fixtures/assault-golden.json`, to `ASSAULT_HASH`). Neither is a §13.3 line: each is one JSON line with a `mode` (`battlegrounds` or `assault`), `v`, `seed`, the setup, `steps` of `{a, s}` (`a` a `BgEntry` or an `AssaultAction`, `s` `fnv1a32_utf16` of the state's JSON after it, an Assault step's with the fight's setup) and `end`, which `golden check --file` replays through `bg_step` or `assault_reduce`, naming the seed, step and action of the first refusal or other hash. The lobby is lobby 1 of `battlegrounds fuzz` with nothing forced and replays identically with every pool rotated; the Assault record wins every level without playing a duel. Refresh a record with the ruling that moved it: `golden record --bg-seed 1 --out crates/tools/tests/fixtures/bg-golden.json`, `golden record --assault-date 2026-11-23 --out crates/tools/tests/fixtures/assault-golden.json`.

The oracle the rewrite is held to, recorded from the TypeScript engine **before** any Rust runs
(part 23), and replayed by the Rust engine.

### 13.1 Recording (TS, `scripts/golden/record.ts`, run with `pnpm exec tsx`)

For seed `k` in `1..=200`: deal and seed the game **exactly as `packages/cards/test/fuzz.test.ts`
does for fuzz seed `k`** (copy its deck builder, `FUZZ_POOL` and `decksForSeed`; never import the
test file, whose top-level `describe` needs the vitest runner: pool = every catalog id whose def is
not a token (`token !== true` and no `Token` tag) sorted, decks = `createRng("jackioh-fuzz-decks-<k>").shuffle(pool)`
first and next 20, game seed `"jackioh-fuzz-<k>"`), and pick actions with
`subsystems.chooseAction(state, actor, createRng("jackioh-fuzz-policy-<k>"))` (mulligan order from
`createRng("jackioh-fuzz-policy-order-<k>")`), nonce `golden-<n>`, as the fuzz loop does. Seeds
`201..=240`: the same with `fuzz-handicap.test.ts`'s rotating handicap. Stop at game over or at step
3,000.

### 13.2 What is hashed

With §5.2's `canonical` and `fnv1a32_utf16` (TS: copy `replay.ts`'s `canonical` and its FNV loop):

- `s`: `hashState(state)` after the action (the state hash itself);
- `v`: `[fnv(canonical(viewFor(state, "p1"))), fnv(canonical(viewFor(state, "p2")))]`;
- `e`: `fnv(canonical(events))`;
- `l`: `fnv` of the actor's legal actions **as a set**: each action's `canonical` string, sorted,
  joined by `\n`. Order is not pinned (the Rust random policy and AI need not match TS's order);
  membership is.

### 13.3 File format

The traces file (committed under `crates/engine/tests/golden/` until #2578, now what `golden record --out` writes), one game per line,
written with keys in this order:

```json
{"v":1,"seed":"jackioh-fuzz-1","args":{"seed":"jackioh-fuzz-1","decks":[[…],[…]],"handicaps":null},
 "begin":{"s":"…","v":["…","…"],"e":"…"},
 "steps":[{"a":{…Action with playerId and nonce…},"l":"…","s":"…","v":["…","…"],"e":"…"}],
 "end":{"winner":"p1","reason":"hero-death","steps":153}}
```

Rust (`crates/engine/tests/golden.rs`, and `cargo jackioh golden check` over the same file): for each
line, `create_game(args)`, `begin_game`, check `begin`; then for each step check `l` for the actor
(`a.playerId`), apply `a` with `reduce`, check `s`, `v`, `e`. On the first mismatch, fail naming seed,
step, which hash, the action, and write the Rust side's canonical JSON to
`target/golden-diff/<seed>-<step>-<which>.json`; `scripts/golden/record.ts --seed k --dump-step n`
writes TS's side next to it (it stays runnable until part 37). `crates/engine/tests/golden/01-hotseat-full-game.json`
(copied from `packages/cards/test/fixtures/`) must fold to `"a798906b"`.

## 14. The training arena and the promotion gate

### 14.1 The agent protocol

`cargo jackioh agent` reads JSON lines on stdin and answers each with one JSON line on stdout:

```
→ {"op":"info"}
← {"generation":7,"lane":"improve","shadowBan":["core-042", …],"skillMiss":true}
→ {"op":"decide","state":<redact(state, seat) JSON>,"seat":"p1","rngSeed":"…","rngCursor":0}
← {"action":<ActionBody JSON>,"rngCursor":3}
→ {"op":"miss","state":<redact(state, seat) JSON>,"seat":"p1","rngSeed":"…","rngCursor":2}
← {"action":<ActionBody JSON>,"rngCursor":4}
→ {"op":"quit"}
```

The referee holds the true state and sends each agent only `redact(state, seat)` (R185). `miss`
(R7673000) is the build's skill miss, asked when the referee's skill roll for the seat misses; `info`'s
`skillMiss` says the build answers it, and an arena refuses a `bin:` build without it below full skill; a
miss whose one-ply probes panicked adds `"stats":{"simPanics":n}` and `"firstSimPanic"`, which the referee
counts on the seat (R7672000). Both binaries
must share an engine version, so `compare-ai` builds an older AI's source on today's engine (R10153001): an `ai/*` branch differs from `main` only under `crates/ai/` and
`training/history/` (CI enforces it, part 30).

### 14.2 `arena`

```
cargo jackioh arena --a self|random|bin:<path> --b self|random|bin:<path> (--set improve-dev [--games N] [--extend] [--forks [--save <path>]] | --seed <base> --games N [--paired]) [--out <dir>]
```

`arena` plays game `n` on the seed `<base>:<n>`, agent `a` on `p1` in odd games. `--paired` (R850000)
plays each deal twice with the seats swapped: deal `d`'s seed is `<base>:<d>`, game `2d − 1` seats `a`
on `p1` and game `2d` on `p2`, so the game count is even. `--set improve-dev` is the improve lane's
fixed dev set (R850001): the base `improve-dev`, paired, 400 games unless `--games` says more, and never fewer.
It writes one `GameRecord` JSONL line per
game (`packages/shared/src/stats.ts`'s format, R376; `source: "dev"`, `mode: "random"`, `pilots`
naming the two agents; a paired game's id ends with `a`'s seat, `:p1` or `:p2`, so a deal's two games
are two records) to `--out` (default `$JACKIOH_TRAINING_OUT/<date>.jsonl`, else stdout). A tally
closes its duel lines: `a`, `b`, `games`, `aWins`, `bWins`, `draws`, `aborted`, and `aShare` (`aWins`
over `games`) with its 95% Wilson interval `aLow` and `aHigh`, then, for a paired series only,
`deals` and `edge`, the mean over deals of `a`'s wins less `b`'s over the deal's two games (from −1 to
1), with its 95% interval `edgeLow` and `edgeHigh` (the mean ± 1.96 standard errors), then
`decided` (the deals whose edge is not 0, split into `wonBoth` and `lostBoth`) and `diverged`
(the deals whose two games end on different hashes), each share rounded to three decimals. A
screen (`--set`) with fewer than `SCREEN_MIN_DECIDED` (20) decided deals prints
`inconclusive: true` and says nothing: it neither keeps nor drops the change (R4319000).
`--extend` plays a screen on in 100-deal batches until `SCREEN_MIN_DECIDED` deals are decided or
`SCREEN_MAX_GAMES` (2,000) games are played, reading the edge only at the end.

`--forks` is the fork screen (R4397000): the trunk plays each deal of the set once with the
control on both seats, and at each trunk decision the candidate gets the same request the
control's seat got, never the true state. When its action differs that decision is a fork (at most
`FORK_MAX_PER_GAME`, 2, per game); each fork plays `FORK_ROLLOUTS` (8) pairs from the fork's state,
once after each action, both arms on to the end with the control on both seats. The tally adds
`trunkGames`, `forks`, `liveForks`, `forksPerGame`, `rollouts` and `forkEdge` with its 95% interval
`forkEdgeLow` and `forkEdgeHigh`, keeps a change when `forkEdgeLow` is above 0, and reads
`inconclusive: true` below `SCREEN_MIN_DECIDED` live forks. `--save <path>` (R4607000) appends
each finished deal to the file as soon as it is done: one header line naming the set, `--games`,
`--extend`, the budget, `FORK_ROLLOUTS`, `FORK_MAX_PER_GAME`, the catalog version and each agent's
label and `info` answer, then one JSON line a deal. A rerun of the same command refuses a foreign
file by field name, replays the first saved deal's trunk once as an identity check, and plays only
the deals still missing; a finished save, run again, plays nothing and prints its tally again.

`promote`, the training lanes' gate (a sequential test on each lane's hold-out deals, R1679000), is
gone since #4702 (R4702000), with `TRAINING_GATE`; git history holds it. Its promotions' records are
§14.3's.

### 14.3 `crates/ai/generation.json`

The main AI's record. Generation 0 is the port of the last successful TS AI (`packages/ai` at
`91cc43c`: 94/100, 35/50, 47/50), written by part 29 with `"generation": 0, "lane": "port"` and
filled with its first Rust measurement by part 40.

## 15. The spec graph

`SPEC.md` becomes `spec/` (part 28), Obsidian-style: atomic notes that link by `[[id]]`.

```
spec/README.md            the map: one line per section note, the note format, how to add a ruling
spec/01-overview.md … spec/10-engine-guide.md      one note per SPEC § (its ### subsections inside)
spec/11-rulings.md        §11's provenance paragraphs (the prose above the table), verbatim
spec/rulings/R0001.md … spec/rulings/R0762.md      one note per §11 row (4-digit, zero-padded; 561 files)
spec/INDEX.md             generated by `cargo jackioh spec index`: id | title | note | touches
```

A ruling note:

```markdown
---
id: R195
title: When a card glows yellow (`conditionActive`)
cards: "§10.8, §10.9, #10, #53, #68, #71, #93, C #22, C #36, C #40"
proven_in:
  - crates/engine/tests/rules/condition_active.rs
  - crates/cards/tests/cross/condition_active.rs
---
<the row's ruling cell, verbatim, with every R-number written [[R113]] and every § written [[§10.3]]>
```

`cargo jackioh spec check` replaces `rulings.test.ts`'s index and `rulings-coverage.ts`:

1. every note's `id` matches its file name, and ids are unique;
2. every `proven_in` path exists and holds a proof of the id: a Rust file with a `fn` or `mod`
   whose name has the `_`-delimited token `r<n>` (`fn r195_glows_…`, `fn r90_r81_…`), or a TS file
   (`apps/web/`, `e2e/`: 63 rulings are proven only in web tests) with `it(` or `describe(` whose
   title contains `R<n>` as a word;
3. every `r<n>` test token and every `R<n>` cited in `crates/`, `apps/web/src/` and `e2e/` (comments
   included, recursively) has a note;
4. every `[[…]]` link resolves to a note or section.

It reads ids, file names and test names, never prose (#133).

## 16. Fullsend notes and the fixed assumption keys

Every part writes `.fullsend/notes/part-<NN>.md` (the fullsend builder template: `BUILDS-RUN`,
`FILES`, `SURFACE`, `DEPENDS-ON`, `GAPS`) and `.fullsend/notes/part-<NN>.assumptions`, and commits
both with its last push. `.fullsend/` lives on `staging` until part 37 deletes it.

The keys every part answers. The values below are this file's decisions; copy them, and change one
only if you actually did something else (part 31's diff then finds you):

```
id.instance: String (TS "c<n>")
num.game: i32
num.cursor: u32
map.ordered: IndexMap
bag.data: IndexMap<String, serde_json::Value>
error.style: Result<_, EngineError> with TS's message; panic only on invariants
null.optional: Option + skip_serializing_if
null.nullable: Option, serialized null
case.json: camelCase via serde rename_all
case.rust: snake_case
state.mut: &mut GameState writes, &GameState reads, &mut EngineSink for TS sink mutators
rng.source: Rng::new(&state.seed, state.rng_cursor) and write the cursor back
hook.style: Arc<dyn Fn + Send + Sync> via hook(); no fn pointers, no Box
registry.style: OnceLock set once by register_all, each card's script built on its first read; fused scripts built on lookup from state
async.style: tokio in crates/server only; none in pure crates
log.style: tracing JSON to stdout, server only
```

## 17. Amendments from the reconcile (part 31, Wave 2)

Holes the Wave 2 reconcilers found, each settled once and applied to the code (`.fullsend/notes/spec-gaps.md` has the reasoning and `.fullsend/notes/reconcile-decisions.md` the per-crate decisions). Where a section above says otherwise, this section wins.

- **§2, `jsonwebtoken`:** the workspace entry carries `features = ["aws_lc_rs"]` (without a provider it panics on the first verify; `rust_crypto` until #8237).
- **§4.3, three more TS shapes:** an AI node budget or count (`SearchBudget`, `SearchStats`, `NodeCounter`, `find_lethal`'s limit, `MatchRecord.nodes`) is `usize`, the AI's config counts stay `i32`; a store's counts, caps, positions, sequence numbers and epoch ms are `i64` at the `Tx` boundary; TS's optional nullable `x?: T | null` is `Option<Option<T>>` with `#[serde(default, skip_serializing_if = "Option::is_none", with = "absent_or_null")]`.
- **§5.1 / §10.1, the web's engine constants:** `engineConfig.ts` carries 13, `LIBRARY_CAP` included.
- **§6.1, `view_for`'s clock:** `view_for_with_clock(state: &GameState, player: PlayerId, clock_ms: Option<i32>) -> PlayerView` sits beside `view_for` (TS's third argument, R79; the server's actor passes it).
- **§6.5, `EngineSink`:** two more fields, `frontier: triggers::FrontierSlot<'a>` (which of an action's events are dispatched; TS used object identity) and `owed_behind: Option<IndexSet<String>>` (R117). `reborrow` shares `frontier` and copies the rest.
- **§3 / §6.6, fused scripts** (part 40): a state keeps the scripts it composed for its fused definitions in `GameState::fused_scripts` (serde-skipped, equal on every state, shared by `Arc` with every clone), composed as a Fuse mints a definition and on entry to `reduce` (`scripts::sync_fused_scripts`, R179); `script_of` answers from it while the definition, its ingredient list and the registry are the ones it was composed from, and composes on lookup otherwise. `ScriptRef` is `Static(&'static Script)` or `Composed(Arc<Script>)`. Composing on every lookup cost a Classic+ #74 fusion chain seconds per AI decision late in a game.
- **§6.6, closures:** `TriggerWhen = Arc<dyn Fn(&mut EffectContext, &GameEvent) -> bool>` (Classic+ #74 writes while it declines, R99). In effect arguments, a field that builds a list or a query reads `&mut EffectContext` (`ForEachCardArgs.cards`, `CastEachArgs.cards`, `DrawWhileArgs.more`, `DiscoverFromCatalogArgs.query_fn`, `CastNewDef::Read`, `CastRandomQuery::Read`, `CastRandomCount::Read`); a filter reads `&EffectContext` (`ChooseTargetWhereArgs.where_`, `ChooseFromHandArgs.where_`); `forEachCard`/`castEach` answer card ids.
- **§7.1, the prelude:** it names `catalog`'s items one by one and leaves out `register_catalog`, so a card test's two globs (`super::*`, `testkit::*`) do not collide on it.
- **§8, the testkit:** `s.state_mut() -> &mut GameState` (TS assigned `g.state.…`) and `s.card_mut(ref) -> &mut CardInstance` (TS wrote through `s.card(…)`'s live object). Test seams exist under `#[cfg(feature = "testkit")]` only, beside the registry override: `register_work_handler` (a test-made work hook, TS `registerWorkHandler`), `mock_brittle_tick` / `mock_animate_at_turn_start` / `mock_return_at_cleanup` (TS `vi.mock` of the three turn stages) and `holding_off_turn` (R5710000: a prompt for the player not on turn stays open). In the cards crate, one registering `scenario()` per test binary (`crate::scenario`, `cross::scenario`) and the JSON helpers `js`, `matches_object`, `merged`, `unit_or_blank`.
- **§9, the AI's counter:** `NodeCounter` is a trait with `&self` methods whose tallies live in `Cell` (`clippy.toml` bans `RefCell` only); node-spending functions take `&dyn NodeCounter`.
- **§10.1, the bindings:** each returns `Result<String, JsError>` (`ai_to_act`: `Result<bool, JsError>`), the same JS type, throwing where TS threw. `validator("checkDeckDraft", …)` takes `{ name, cards, deckable: string[], portrait?, portraitKnown?, nameMaxLength }` (its TS argument holds two predicates; the binding rebuilds them).
- **§11.2, handlers:** `pub async fn <name>(app: &Arc<App>, req: Req) -> ApiResult` (a handler that starts a match needs the `Arc` for `Registry::start`); `app::Handler`, `h!` and `api::http::dispatch` follow.
- **§14.2, the arena's records:** `pilots` are both `"ai"` (R376's `Pilot` allows only `human`/`ai`); the two agents are named in the record's `id`, `dev:<patch>:arena:<a>-vs-<b>:<seed>`.
- **§11.3, the Docker build stage** (part 35): `rust:1.101-slim-bookworm`, not `rust:1.101-slim` (that tag is Debian trixie, whose glibc 2.38 the bookworm runtime lacks; the binary would not start).
- **§6.1 / §13.2, the unit view (#849, R849000):** `UnitView` carries `sick` (`combat::is_asleep`) and `attackReason` (`combat::why_cannot_declare`, now `pub`); a view field moves only the golden `v` hashes, so `golden bless` (retired in #2578) rewrote those alone.
- **§6.3 / §9, price Auras over a player (issue #9125, R9125000):** `cost_rules` gains `cost_auras_over(state: &GameState, player: PlayerId) -> impl Iterator<Item = CostAura>`, the field's price Auras and bans reaching what `player` would play, whatever the card; `cost_auras_for` filters it for one card. The AI prices a hidden hand by it.
- **§6.1 / §10.8, the Death icon (issue #8394, R8394000):** `UnitView` gains `hasDeath?: true` (`grants::has_death_ability`: the unit's current script has a Death hook, or it holds a granted Death, a script whose hook is always there reading `Script.death_when` for the condition; a Vanilla or Dormant card has none). `golden::view_texts` strips it, so no golden hash moves. Nothing else on the wire changes: the Durability icon reads the `Durability n` keyword the view already carries (R5236031).
- **§6.1 / §6.6, counts kept on a unit (#2321, R2321000):** `Script` gains `tallies: Option<TallyHook>`, a pure read of `ConditionContext` returning `Vec<UnitTally>` (`{ instance_id, value, goal }`), combined across a Fuse's ingredients in order as `preview` is; `UnitView` carries `tallies: Option<Vec<TallyView>>` (`{ defId, value, goal }`, `preview::tallies_on`), absent when no card counts the unit, so no golden hash moves for a game without one.
- **§6.1 / §6.6, where an ability comes from (#3291, R3291000):** `Script` gains `activation_sources: Vec<ActivationSource>`, one per `activations` entry on a fused script (`fuse.rs` `script_record`, concatenated in ingredient order as `activations` is), empty on a card's own; `ActivationView` carries `printedOn: Option<ActivationSource>` (`{ defId, radiant? }`, `activate::activation_views_for`), absent on a card's own ability and the engine's. It dresses the view and plays no part in the game, so `testkit::golden::view_texts` leaves it out as it does `sourceDefId`, and a trace recorded on either side of it replays on the other.
- **§6.2 / §6.3 / §10.1 / §10.3 / §10.8 / §10.9, Evolve and Evolves (issue #3536, R3536000–R3536005):** `CardInstance` gains `evolved: Option<bool>` (R78's reset takes it off) and `enters_evolved: Option<bool>` (rides every zone until the state check after entry); `PlayerState` gains `evolutions: Option<i32>` (absent until the first); `Script` gains `evolves_when: Option<HasHook>` (dropped by a fusion) and `evolve_extra: Option<TriggerExtraHook>` (dropped by a fusion; read as `Multiplied::Evolutions`); new verbs `evolve(target)` (once per instance, graveyard included) and `evolveDeck(player?)`; new event `Evolved { player, instance_id, def_id }` (`"evolved"`, public as the card is); `Discarded` gains `by_temporary: Option<bool>`; `CardView`, `UnitView` and `PublicBackrowView` gain `evolved: Option<bool>`; the face gains the `Evolved` badge (`data-evolved`, star glyph) and the client its glow. Every new field is absent until set, so old games hash the same.
- **§2.2 / §3 / §4.4 / §6.3 / §10.1 / §10.3 / §10.8, Burn and Toxic (issue #3540, R3540000–R3540005):** `Counters` and `BackrowCounters` gain `burn: Option<i32>` and `toxic: Option<i32>`, `HeroView` gains the same (absent at none); `PlayerState` gains `hero_burn: Option<i32>` and `hero_toxic: Option<i32>` (absent until the first); `CounterKind` gains `Burn` and `Toxic` (a hero's `CounterChanged` names `hero-<player>`, `placed` the amount a gain added); `StaticFlags` gains `burns_on_damage`, `toxic_on_damage` (numbers, summed by a Fuse), `damage_burns` and `damage_is_toxic` (flags); new verbs `burn(to, amount)`, `toxic(to, amount)`, `burnAll` and `toxicAll` (`amount`, `heroes?`, a board scope); `DamageFlags.via` is set to `Burn` or `Toxic` by the start-of-turn tick (`afflictions::tick_at_turn_start`, run in `turn::start_of_turn_brittle`); `query` re-exports `burn_on`, `toxic_on`, `hero_burn_of` and `hero_toxic_of`; the log gains `{target} Burn Counters: {value}` and its Toxic twin, and the client the `.counter-burn`, `.counter-toxic`, `.hero-burn` and `.hero-toxic` badges. Every new field is absent until set and the tick draws no rng, so old games hash the same.
- **§3 / §4.2–§4.4 / §6.1 / §10.1 / §10.5 / §10.8, GIGA (issue #3546, R3546000–R3546004):** `config` gains `GIGA_LANES` (2, the lanes a GIGA permanent spans in each row); `CardInstance` gains `giga: Option<bool>` (stamped as the card enters the field — printed, granted in the hand or embiggened alike — and fixed there; R78's reset takes it off, Flicker and Transform keep it); `PlayRun` and `RebornEntry` gain `giga_zones: Option<Vec<ZoneRef>>` (the other three zones a GIGA play or return holds with its anchor, R210 and R64); `UnitView`, `PublicBackrowView` and `FaceDownBackrowView` gain `giga: Option<bool>` (the anchor's flag, the three covered zones empty in the view, public on a face-down card too); new module `giga.rs` (the four-zone geometry — `spanned_slots`, `covering`, `fits`, `first_anchor`, `entry_anchor` — and the both-lanes reads — `lanes_of`, `occupant_at`, `adjacent_slots`, `lanes_meet`); the prelude re-exports `enters_giga`, `is_giga`, `lanes_of` and `occupant_at`; the client draws the anchor's card across its four zones (`data-giga`). Every new field is absent until set, so old games hash the same.
- **§2.2 / §2.3 / §3.2 / §6.1 / §6.3 / §10.1 / §10.8, Stinkyscape+ E5 (issue #3548, R3548000–R3548004):** `config` gains `WOOZY_DECAY`, `WOOZY_BLUR_CHANCE_PER_STACK`, `WOOZY_BLUR_CHANCE_CAP`, `WARHERO_TOKEN_DEF_ID`, `WARHERO_GROWTH_MIN`, `WARHERO_GROWTH_MAX` and `WARHERO_RADIANT_MULTIPLIER`; `PlayerState` gains `tipsy: Option<WoozyCounter>` (`{ count, since }`, absent at none) and `GameState` gains `warhero_worth: Option<i32>` (absent until the first Warhero Token is minted); `CardInstance` gains `woozy: Option<WoozyStamp>` (`{ player, level, turn }`, stamped as the card is drawn, played or summoned while the counter is up, R78's reset takes it off); `NextId` gains `minted` (the `GameState` impl starts the worth at 0); new modules `woozy.rs` (the counter, the decay at its owner's turn start, and the blur, drawn from a stream of the seed and the card's id and stamped turn, never the game's `Rng`) and `warhero.rs` (the worth, growing 0–10 at every cleanup from the match rng); `CounterKind` gains `Woozy` and `Warhero`; `CardView`, `UnitView` and `PublicBackrowView` gain `tipsyBlur: Option<WoozyBlur>` (owner's view alone, never face-down); `SideView` gains `tipsy: Option<i32>` and `infiniteMana: Option<true>`; `StaticFlags` gains `infinite_mana: Option<bool>` (kept by a Fuse); new verbs `refreshActivates` (`refresh_ability`) and `has_infinite_mana` with `credit::can_pay` (every refusal and listing reads the one check; the X range keeps `spendable_mana`); the log gains `{target} Woozy counter: {value}` and `Warhero Tokens are worth {value} Credits`, and the client the stein badge (`.hero-woozy`), the `.woozy-blur` blur and the infinite tray. Every new field is absent until set, and no rng is drawn without a Warhero, so old games hash the same.
 - **§3 / §4.2–§4.4 / §6.3 / §10.1 / §10.5 / §10.8, Stinkyscape+ E7 (issue #3554, R3554000–R3554009):** `config` gains `BLACK_HOLE_LANE` (3), `BLACK_HOLE_CAPACITY` (10), `SLASH_BASE_LANE` (3) and `SLASH_LANES` ([2, 3, 4]); `GameState` gains `black_hole: Option<BlackHole>` (`{ lane, swallowed?, pulls?, capacity? }`, `openBlackHole`'s `capacity`, else `BLACK_HOLE_CAPACITY`, R3561000; a new hole replacing an open one), `slashed_lane: Option<i32>` and `chains_made: Option<u32>` (all absent until set); `CardInstance` gains `half: Option<Half>`, `shared_chain: Option<u32>` and `split_chain: Option<u32>` (R78's reset and the resolving zone's exit take them off); `PlayRun` gains `half: Option<Half>` (the `mode` prompt's answer, stamped at §10.5 step 5) and `Awaiting` gains `Half`; `DamageFlags` gains `chain_hit: bool` (serde-skipped); `StaticFlags` gains `sweep_lane` and `sweep_adjacent: Option<i32>` (numbers, summed by a Fuse, read through the declared numbers `sweepLane` and `sweepAdjacent`); `SummonPlacement` and `SummonArgs` gain `exile_below: Option<bool>`; new module `geometry.rs` (the hole and slash reads — `in_hole`, `is_void`, `half_of_lane`, `half_of_card`, `lane_in_half`, `reaches`, `chain_members`, `line_cells` — and the turn steps — `exile_zone`, `swallow_standing` in the state check, `pull_at_turn_start` at each turn's start) and `effects/geometry.rs` (new verbs `openBlackHole`, `slashBoard`, `askSlashLane`/`chosenSlashLane`, `lineTile`/`lineDamage` (`LineRules`, `LINE_STEP`), `chainLightning` and `chainUnits`); new event `LineDrawn { player, cells, laser? }` (`"lineDrawn"`, public positions only); `PlayerView` gains `black_hole: Option<BlackHoleView>` and `slashed_lane: Option<i32>`, `UnitView` gains `shared_chain`/`split_chain: Option<u32>`; the log gains `{seat} drew a line across the board`; the client the hole lane (`data-lane-mark="blackHole"`, the count), the slash mark (`data-lane-mark="slashed"`), the chain marks (`data-chain`) and the `line` recipe (`lineDrawn`). Every new field is absent until set, `chain_hit` never serializes, and the hot predicates read an `Option` only, so old games hash the same.
- **§2.1 / §3 / §4.5 / §6.2 / §6.3 / §10.1 / §10.8 / §10.9, Stinkyscape+ E8 (issue #3558, R3558000–R3558008):** `config` gains `DECK_CAST_ACTION_CAP` (60, a whole library's worth); `query` gains `HandSide` (`left`/`right`, right the default) and the hand-position reads (`hand_index`, index 0 the leftmost; `is_leftmost_in_hand`); `Script` gains `hand_aura: Option<HandAuraHook>` (a fusion carries each ingredient's) and `cast_from_deck_when: Option<HasHook>` (a fusion drops it, as `evolvesWhen`), `StaticFlags` gains `starts_at_bottom: Option<bool>` (carried by a fusion); `GameState` gains `hand_meets: Option<Vec<HandMeet>>` (`{ player, left, right, cost? }`) and `radiance_lends: Option<Vec<RadianceLend>>` (`{ player, lender, card }`); new modules `hand_order.rs` (`hand_aura_cost_delta`, `sync_hand_auras`, `add_meet`/`meets_partner`/`meet_pairs`, `MEET_MARK`/`MEET_MARK_COLOR`) and `deck_cast.rs` (`queue_deck_casts`, the hidden `@deckCast` entry, `run_deck_cast`, at most the cap an action); `Frontier` gains `deck_casts: i32`; new verbs `addMeetingPair` (`AddMeetingPairArgs`, the left card to the left end, the right to the right) and `cast_new_times` (N separate `castNew` effects); `fuseRandomInto` gains `count` and `unfusedOnly`, `fuseGenerated` gains `untilCost`, `addToHand` gains `at`, the catalog query gains `nameContains`; the owner's hand view marks a waiting pair (`meet`, gold), which the AI's `redact` drops for the opponent. Every new field is absent until set, no rng is drawn, so old games hash the same.
 - **§4.1 / §4.2 / §4.4 / §6.2 / §6.3 / §10.8, Stinkyscape+ E6 (issue #3550, R3550000–R3550009):** `config` gains `ACTIVATE_BASE_COOLDOWN` (1, a normal Activate's cooldown in the designer's count); `StaticFlags` gains `attacks_per_turn` and `counters_ranged` (numbers, read through the declared numbers `attacks` and `perTurn`), `damage_pool` (summed by a Fuse, read through `pool`) and `attacks_only_across`, `freezes_damaged` and `counters_ranged_all` (flags); `ActivationCost` gains `cooldown_turns: Option<i32>`; `ActivationView` gains `cooldown_turns_left: Option<i32>`; new module `countering.rs` (`counter_declared_attack`, `counter_activation`, the `@countered` note and the `AttackCancelled` on a countered declaration); new verbs `forcedAttack` (`ForcedAttackArgs`), `killDeadline` (`KillDeadlineArgs`, the `@delayedKillDeadline` hook, `DEADLINE_MARK`/`DEADLINE_MARK_COLOR` and `meet_kill_deadlines` in the state check), `snapshotSide`/`restoreSideSnapshot` (the `@sideSnapshot` note, dropped from the opponent's cards by the AI's `redact`) and `secret_pick`/`keepSecretPick` (the `@secretPick` note); new queries `enemy_unit_arrival`, `is_frozen_event`, `damage_pool_left`, `enemy_permanents`, `secret_pick_hit` (`SecretPickHit`) and `stands_across`; `damage.rs` soaks a per-turn pool after Armor (`@damagePool`, `damage_pool_used`) and rides the freeze rider in step 7; the client the cooldown badge (`data-cooldown`, the hourglass) and the deadline mark. Every new field is absent until set, and the memory notes appear only for the new flags, so old games hash the same.
 - **§2.3 / §5.2 / §6.3 / §10.3, Stinkyscape+ S22 (issue #3569, R3569000–R3569008):** `GameState` gains `radiant_world: Option<bool>` (`radiantWorld`, set by the verb `makeAllRadiant` and kept true of every card of both players in every zone by `radiate_world` at the settled state check; the sweep draws nothing); `CardZone` gains `graveyard` and `exile` (a card scope may name them); new verbs `fuseBoardInto` (`FuseBoardIntoArgs`: every Unit the Spell reaches fused into a fresh card on the caster's side) and `loseMaxMana` (`LoseMaxManaArgs`: the persistent modifier to max mana lowered, an empty crystal first). Every new field is absent until set, so old games hash the same.
 - **§2.3 / §4.2 / §6.3, Stinkyscape+ S13 (issue #3560, R3560000–R3560008):** `StaticFlags` gains `graveyard_price` and `ignores_taunt`, and `PlayerState` gains `once_a_game: Option<Vec<String>>` (not in any view, and dropped from the opponent's side by the AI's redaction).
- **§6.1, a stat line by count (issue #3542, R3542000):** `Script` gains `stat_line_when: Option<HasHook>`, dropped by a fusion and read by `layers::has_stat_line` beside the printed, fused, `statsOverride` and X stats; `plague::place_plague_on` owes R2280001's animation when a counter first gives a card both.
- **§6.1 / §6.2 / §10.8, Stinkyscape+ S10 (issue #3556, R3556000–R3556001):** `slumber.rs` gains `DORMANT_PARAM` (`dormant`, tuning a Dormant countdown) and starts a face-up Field Spell printing Dormant asleep as a Unit, counting down after the Units at its controller's turn start; `triggers.rs` and `cry_trigger.rs` skip a Dormant backrow card's triggers and Cry re-firings; `PublicBackrowView` gains `slumber: Option<Slumber>` and `LiveCard` carries it, so the dormant badge reads in the backrow too; `StaticFlags` gains `spell_echo_aura: Option<SpellEchoAura>` (`SpellEchoAura { amount, both }`, summed by a Fuse, read through the declared number `spellEcho`), and `echo.rs` gains `echo::aura_echo` (each Spell played or cast resolving N more times while the card acts). Every new field is absent until set, so old games hash the same.
 - **§6.3, Stinkyscape+ S25 (issue #3571, R3571000, R3571001):** `LineRules` gains `pierce: bool` (Lancer, Vela and Corvus set it, KY's Line Search Bot does not); `MarketPool` gains `OpenIds` (the ids named whose set is open, R1420), the AI lot's pool, now 17 ids (`MARKETPLACE_AI_CARDS`); nothing reaches the client.
- **§6.1 / §10.8, the switch's refusal on the unit view (issue #3821, R3821000):** `UnitView` carries `switchReason` (`combat::why_cannot_switch_in` to `position_after_switch`, spending exertion), gated by `view_for::turn_open_to`. `golden::view_texts` strips it, so no golden hash moves. jackioh-shared's `LiveCard`, `InPlay` and `FaceModel` carry it, `InPlay` dropping it where it repeats `attackReason`.
- **§4.5 / §6.1 / §6.2, a death into exile (issue #4207, R4207000):** `RebornEntry` gains `exiled: Option<bool>`, set when the body died into its exile pile, which §4.5 step 4 then returns it from; absent otherwise, so old games hash the same. Nothing reaches the client.
- **§8.5 #98, End Times' bank (issue #4828, R4828000):** `Tuning` gains `taken: Option<IndexMap<String, i32>>`, the cuts End Times' End of Turn made since its last use, by the declared number's key: kept and copied with the rest of the tuning, and taken by a Fuse with the `set` it records (`tuning::taken_of`, `set_taken`); `memory.endTimesTaken` is the kept v0.6.14 script's. Absent until set, so old games hash the same; the web's generated `Tuning.ts` carries it.
- **§6.3 / §10.4, a Transform's Aura draw (issue #4991, R4991000):** new query `query::self_arrived_on_field` (a `summoned` naming the running card, or a Transform's `transformed` whose new card it is, acting on the field), which M #65's and S #111's arrival draw reads; nothing reaches the client.
- **§4.5 / §9.9, the Reborn body read ahead (issue #4798, R4798000):** `state_check.rs` gains `reborn_body_of`, the card a Unit with its Reborn unspent would come back as were it destroyed now (its keeper's card, R2618000; a unit token's summoned X/X, R175), built from §4.5 step 4's own `reborn_token` and `prepare_body`, whose arguments are now the keep and the face rather than the whole `RebornEntry`. The AI reads it; no state changes and nothing reaches the client.
- **§6.3 / §10.8, a fused text's numbers (issue #5049, R5049000):** `params::tuned_value` (a declared number on a face as a `Tuning` moves it, the formula `params_view` reads) is public, and jackioh-shared's face model fills each leaf of a fused definition's text with that leaf's own numbers through it (`face::tuning::with_part_numbers`, `face::fused::leaves_of`). No shape, state or view changes, so no hash moves.
- **§6.1 / §10.10, a unit holding gear (issue #5050, R5050000):** jackioh-shared's `FaceModel` gains `equipped?: EquippedFace` (`host`, `list` of `StarshipPieceRef`, `term`), set for a fused definition holding Miners or Weapons and one host (`face::fused::equipped_of`), whose face then prints the host's name, text and keywords; the log names such a card for its host (`face::fused::equipped_host`). Absent for every other card; the web's generated `FaceModel.ts` and `EquippedFace.ts` carry it. Nothing in the engine changes.
- **§6.1 / §10.1 / §10.8, Tipsy renamed Woozy (issue #5181, R5181000):** the keyword kind is `Woozy` (`KeywordKind::Woozy`, `Keyword::Woozy { n }`), reading `Tipsy` as an alias and never writing it; the Rust names follow (`woozy.rs`, `WOOZY_DECAY`, `WOOZY_BLUR_CHANCE_PER_STACK`, `WOOZY_BLUR_CHANCE_CAP`, `WoozyCounter`, `WoozyStamp`, `WoozyBlur`, `CounterKind::Woozy`). What a game writes keeps the old name: `PlayerState` and `CardInstance` store `woozy` as `tipsy`, `SideView` sends `tipsy`, `CardView`, `UnitView` and `PublicBackrowView` send `tipsyBlur`, `CounterKind::Woozy` is the literal `tipsy`, and the blur's seed stream stays `:tipsy-blur`, so a filed game's hash, a view, an event list and a blur are what they were. The client's chip mark is `WZ`.
- **§6.1 / §6.3 / §10.2 / §10.5 / §10.8, Felinors vs Humans E1 to E3 (issues #5236–#5238, R5236000–R5236021, R5236031, R5237005, R5238001, R5238002):** what the held set's engine work adds at the wire (docs/felinors-vs-humans-set.md FV3 names every item). `KeywordKind` gains `Durability`, `Fragile` and `Unlucky` (`Keyword::Durability { n }`, `Keyword::Fragile` and `Keyword::Unlucky { n }`; `NumberedKey` gains `Durability` and `Unlucky`, so both are tuned), which the instance view lists among its keywords, Durability as its count left (R5236031), and a Fragile kill's `destroyed` carries `via: Fragile`; `CounterKind` gains `Durability` (the literal `durability`, a use's spend, `subsystems::activate::spend_durability`); `ActivationView` gains `durabilityLeft: Option<i32>` (`0` once spent, when the ability is refused; absent without Durability and on the engine's own abilities, R5236001); `CardInstance` gains `durabilitySpent: Option<i32>` (R78's reset takes it off) and `shownToOpponent: Option<Vec<Keyword>>`, a secret grant's disguise on its target and each decoy, which the unit view adds to its keywords for the seat that does not control the card and for no other, and the AI's redaction believes (`effects::secret_grant::keywords_shown_to`, `believe_secret_grants`, R5238001); `ZoneChoice` gains `player: Option<PlayerId>` (absent: the playing player's own side), accepted only for a card with `StaticFlags.plays_on_either_side`, whose zones `legal_actions` lists on both sides (R5238002); `GameEvent::CardPlayed` gains `fromHand: Option<HandPlace>` (`{ index, of }`, index 0 the leftmost and `of` the hand's size, the played card included; public, and kept by `as_rules_read`, R5237005). `fromHand` and `PlayerState.last_float` are written only in a game holding a Felinors vs Humans card (`recursion_log::fvh_kept`) and every other new field is absent until set, so no other game's hash moves; the web's generated types carry each.
- **§4.4 / §9.9, a hero's Armor wearing in a projection (issue #5228, R5228000):** `subsystems::projected_hero_damage_worn` is `projected_hero_damage` for the next of several hits, carrying a worn count, over `damage::hero_hit_wearing`, which `project_hit` now reads too. The AI's Taunt walk reads it; no state, view or wire shape changes.
- **§4.4 / §9.9, the damage riders read ahead (issue #5229, R5229000):** `afflictions.rs` gains `Riders` and `riders_of`, the riders a source's hits carry ("Damage also Burns N", "Damage dealt also Burns", "Damage also applies Toxic N", each N its declared number, R386), and `Riders::after(dealt)`, what one hit adds to a target it left standing. `ride_damage` reads it, so every game plays and hashes as before, and `query` re-exports `riders_of` for the AI. Nothing reaches the client.
- **§2.3 / §3.1 / §10.5 / §10.8, Felinors vs Humans Balance Changes II (issue #5482, R5482004–R5482006):** `GameState` gains `both_halves: Option<Vec<PlayerId>>` (`bothHalves`, absent until a Radiant S+ #78 marks its caster), which `effects::duplicate_across_halves` (`duplicateAcrossHalves`) writes and `geometry::casts_on_both_halves` reads, and `PlayRun` gains `other_half` for a Spell's second run on the Right half (R5482004); `StaticFlags` gains `x_can_be_zero`, `config` gains `LEAST_X_CAN_BE_ZERO` (0) and `play_choices` gains `least_x` and `why_x_refused_from`, which `legal_x_values`, the play's refusal and a cast's X read (R5482005); jackioh-shared's `face::fused` gains `JILLIAX_MODULE_IDS`, gear beside the Miners and Weapons, so `equipped_of` lists FvH #112's Modules (R5482006). The view carries none of the new state.
- **§5 / §6.1 / §6.3 / §10.8, Stinkyscape++ F and E1 and the release (issues #5680, #5681, #5677, R5680000–R5680002, R5681000–R5681004, R5677000):** what the set's engine work adds at the wire (docs/stinkyscape-plus-plus-set.md SPP3 names every item). `SetName` gains `StinkyscapePlusPlus` (the literal `Stinkyscape++`, abbreviation `S++`, segment `stinkyscapeplusplus`), shipped since R5677000, so `engineConfig.ts`'s `SHIPPED_SETS` lists it; `Tag` gains `Miner`, which `query::miners()` reads in place of R3869002's name match (R5680001); `ResourceDef` gains `rolls: Option<bool>` (absent: it rolls; `false` keeps the Resource out of every roll and the Marketplace's quotes, while a gain whose pool names it still gains it, R5680002) `config::ICE_MINER_ODDS` (Water 75, Heavy Water 25) stays in the engine. The effect verbs `dormantAll` (`DormantAllArgs`: a flattened `BoardScope` and `turns`, R5681000) and `discoverResource` (`DiscoverResourceArgs`: `step`, `count?`, `prompt?`, `data`, R5681001) are new; `BounceArgs` gains `costModUpTo` (R5681002); `SummonArgs` and `SummonPlacement` gain `giga?` and `arrivesWith?` (R5681003); `effects::coins::roll_die_highest` returns a `RollResult` that its caller reports in the existing `rolled` event (R5681004). Every new field is absent until set, so no other game's hash moves; the web's generated types carry each.
- **§9.11, a Call to Chaos entry's statistics group (issue #5698, R5698000):** `ChaosEffectDef` gains `group: ChaosGroup` (`Golem`, `More`, `Other`, `Unique`, serialized camelCase), set on every entry of every table, the engine's and Scape's (S #151); `Script` gains `chaos_table: Option<&'static [ChaosEffectDef]>`, set by each edition's script on both faces and dropped by a fusion, which `subsystems::chaos_table_of` reads from the registry; `wire::stats::rolled_figures` takes the card's id and a table lookup, and `RolledFigures` gains `relevant`, `group` and `unique`. No game reads any of it, so old games hash the same.
- **§9.11, a card's traits on /stats (issue #5694, R5694000–R5694002):** `catalog` gains `is_x_cost_card`, `is_choose_one_card`, `rolls_a_die`, `rolls_dice_or_coins`, `casts_call_to_chaos` and `has_several_outcomes`; `wire::stats` gains `CardTrait` (`xCost`, `embiggen`, `chooseOne`, `callToChaos`, `diceAndCoins`, `multipleOutcomes`, `oneOutcome`, `choices`, `outputs`, `outcomes`; the web's generated `CardTrait.ts`) and `card_traits`, a definition's text traits. `GET /api/stats/cards`'s card and Created rows gain `traits`, the text's and the card's Extended statistics sections', and its `cost` filter takes `x`, which lists the X-cost cards and moves them off every number. No game reads any of it, so old games hash the same.
- **§4.1 / §9.9, a Unit's own kept sickness read ahead (issue #5745, R5745000):** `combat::stays_sick`, the part of `is_sick` a card's text keeps (R5237004), is now `pub`, so the AI reads it for a side's next turn. No state, view or wire shape changes; every game plays and hashes as before.
- **§3.2 / §6.3, a summon's whole fit (issue #5966, R5966000):** the prelude re-exports `giga::summon_lands_for` (a fresh definition's fit, a GIGA's four zones when it would enter GIGA), `giga::card_summon_lands` (a card's own, as it stands) and `giga::pool_summon_lands` (a random pool's, before any draw), which the summoning Activates, Bear Honeypot and Wardrum's glow now read; `draw::room_to_cast` asks for a GIGA fit of a Unit that would enter GIGA. No state, view or wire shape changes; without FvH #100's lasting GIGA every game plays and hashes as before.
- **§11.2 / §17, the dev dashboard's Live tab (issue #6023, R6023000):** `GET /api/admin/live` answers `{ matches: [{ matchId, mode, seats: [{ name, kind }], turn, startedAt, sinceLastActionMs, watchers, finished }], sockets: { social, match, watch }, yourSockets: { social, match, watch }, online, queues: [{ mode, depth, longestWaitMs }] }`, `mode` `ranked`, `casual`, `botVsBot` or `duos` and `kind` `person`, `bot` or `ai`. It reads `Registry::summaries`, `DuosRegistry::summaries` (only when `duos::registry::registry_if_made` finds one), `LiveSockets::open_counts` and the store's new `presence_count_since`, beside `tickets_list_open` and `profiles_get_many`. `MatchActor` and `DuosActor` keep the newest logged action's `at` beside the host, which keeps no time. The client reads it in `apps/admin/src/Live.tsx` and never sees game state.
- **§11.2 / §17, one game opened on the dev dashboard (issue #6024, R6024000):** `GET /api/admin/matches/:matchId?seat=p1|p2` answers `{ matchId, seat, finished, behindMs, view }`, `view` a `PlayerView` (`null` with `behindMs` until one is `SPECTATE_DELAY_MS` old), read by `MatchActor::dev_look` from the actor's spectate records without adding a watcher; only `Registry::get`'s actors are read, never one built from the store. `GET /api/admin/replays/:matchId?seat=p1|p2&from=&count=` answers the players' `ReplaySteps`, built by `api::replays::seat_page`, which `GET /api/replays/:matchId` now calls after its own `replay_reader`. Both write an `admin_actions` row (`route` `GET /api/admin/matches/<id>` or `GET /api/admin/replays/<id>`, `request` `{ matchId, seat }`) unless the dev has one for that route and seat within `ADMIN_GAME_AUDIT_WINDOW_MS`, found with `admin_actions_page`. The client reads them in `apps/admin/src/Game.tsx`, as text.
- **§5 / §9.9, the formats and the deal in one (issue #6368, R6368000):** the engine's `catalog_types` gains `Format` (`core`, `classic`, `meditative`, `stinkyscape`, and since R10232000 `vainglorious`), `FormatRow` (`format`, `name`, `sets`), `FORMAT_TABLE` (which `engineConfig.ts` and the WebAssembly constants carry), `FormatPick` (`"all"`, the default, `"random"` or a format's id) and `LeanPick::resolve_in`, "newest" within a format; the web's generated `Format.ts`, `FormatRow.ts` and `FormatPick.ts` carry them. The AI's `AiDeckOptions` gains `format` and `ungated_lean_in`; jackioh-shared gains `formats::formats_pair` and `formats::resolve_format`, which no WebAssembly body binds yet. No game's state, view or hash changes.
- **§9.5 / §9.13, All Random queued, paired, dealt and recorded by format (issue #6370, R6370000):** an All Random request's body gains `format` (`FormatPick`: `"all"`, also absent or `null`, `"random"` or a format's id; else 400, and any `format` on `bo1` or `bo3` is 400) on `POST /api/queue`, `POST /api/rooms` and its join, `POST /api/challenges`, the daily challenge, its accept and the daily seek; a private 1v1 lobby's settings gain `cardFormat` (`LobbySettings::Duel { mode, card_format }`, absent when `all`). A room's create, join and peek and the caller's open rooms name `format` when it is not `all`. The `portraits` frame gains `format` (`ServerMessage::Portraits { p1, p2, emotes, format }`), the format the match was dealt in, `"all"` or an id, never `"random"`; a daily game's read and the replays list (`ReplayListing.format`) name it too, as `GET /api/daily`'s challenges and seeks name their stored pick when it is not `all` (R9175000), and `GameRecord` gains `format: Option<Format>` (the web's generated `GameRecord.ts`; absent for every set). The server's store gains `Ticket.format`, `Room.host_format`, `MatchRow.format` and `StartMatchInput.format` (migration 0113: `tickets.format_pick`, `matches.room_format_pick`, `matches.format`); `actor::engine::deal_random_deck_in(seed, lean, format)` deals a seat, `create_game_args` and `fold_args` take the format, and jackioh-shared's `host::rematch::next_seats` takes the finished match's. `PlayerView` carries none of it.
- **§6.3 / §10.8, Heroic's Mighty terms, kept options and Unlucky outcomes (issue #5865, R5865400–R5865403):** `StaticFlags` gains `mighty: Option<MightyTerms>` (`tribute?`, `discardHand?`, `unlucky?`, `letters?`, `eitherPlayer?`); `CardInstance` gains `heroic?: HeroicMemory` (`unlucky?`, `spelled?`, `options?`, `mighty?`), `PlayerState` gains `unlucky?`, `CardView` and `UnitView` gain `heroic?: HeroicView` (`options?`, `mighty?`, and to the holder only `tribute?`, `discardsHand?`, `unlucky?`, `unluckyNeeded?`, `letters?`, `unlocked?`). `GameEvent` gains two markers, `heroicOption` (`player`, `instanceId`, `defId`, `option`, `mighty?`) and `unlucky` (`player`, `instanceId`, `defId`, `count`), both withheld from the trigger loop and the loop cap; the web sounds neither and animates `heroicOption` alone, as a pop-up (R10019000). Every new field is absent until set and Unlucky outcomes count only in a game with a card that counts them, so no other game's hash moves.
- **§6.1 / §10.4, Lucky and Unlucky cancel as they land (issue #6554, R6554000):** `Tuning` gains `luckCancelled: Option<IndexMap<String, i32>>` and `CardInstance` gains `givenLuckCancelled: Option<IndexMap<String, i32>>`, each keyed `"Lucky"` and `"Unlucky"`: what cancellation took off the face's Lucky and Unlucky, the face's own (kept and copied with the rest of the tuning, summed by a Fuse) and a given keyword's (reset with the given keywords by R78, carried by a copy that carries them, summed by a Fuse, and cleared by both redactions, `scorer`'s and `jackioh_ai::observe`'s). The engine gains `luck` (`settle`, `settle_instance`, `settle_all`, `net_print`, `face_offsets`, `shown`), `layers::tuned_face_keywords` and `query::face_lucky_cancelled`. Both fields are absent until a card holds both keywords, so no other game's hash moves; the web's generated `Tuning.ts` and `CardInstance.ts` carry them.
- **§10.3 / §10.8, a played Smoothie's Fruits (issue #7600, R7600000):** `GameEvent::CardPlayed` gains `runs: Option<Vec<PlayRecord>>` (`runs?: Array<PlayRecord>` in the web's generated `GameEvent.ts`), each part of a text the card gained off the field (a Smoothie's Fruits) on its face, set only when the played card carries one. `as_rules_read` drops it and the golden texts leave it out, so no hash moves; `view_for` strips it with the card's identity when the seat cannot read the card. The web's showcase names the Fruits from it (`ShowcasePlay.runs`).
- **§6.3 / §10.10, Can't be Frozen, Can't be Exiled and crit rolls reported (issue #7781, R7781000, R7781009, R7781010):** `StaticFlags` gains `cantBeFrozen?` and `cantBeExiled?` (only `true`), read where a Freeze lands and where an Exile moves a card. `GameEvent` gains the marker `critRolled` (`player`, `instanceId`, `defId`, `crit`), public as its card is and dispatched to triggers (VG #199 A Dance with Fate watches it); the web animates and sounds it as nothing. Only a game with a Crit roll reports one, and only the Vainglorious set's cards roll Crit, so no shipped game's hash moves.
- **§11.2 / §11.3, bot tokens and the `/api/bot/v1` facade (issue #7858, R7858000–R7858006):** `AuthLevel` gains `Bot(BotScope)` (`jackioh_shared::bot_api::BotScope`: `account:read`, `decks:write`, `economy:write`, `play:ranked`) and `Caller` gains `via: bot_api::Via` (`Person`, or `Bot { token_id, scopes }`, whose `user` is an `AuthUser` with no email, no verified email, no second factor and no claims). `ApiErrorCode` gains `BotForbidden` (403 `bot_forbidden`). `App` gains `bot_api_live` (`config::BOT_API_LIVE`) and `bot_limiter`. The routes are `crates/server/README.md`'s; their answers are `jackioh_shared::bot_api`'s `BotApi*` types (`apps/web/src/wire/generated/BotApi*.ts`), and minting answers `{ token, bot }`, `bot` as the list's `{ id, name, scopes, standing, createdAt, expiresAt, revokedAt, lastUsedAt }`. Migration 0117 adds `public.bot_tokens` and `bot_token_id` to every ledger but `match_actions`, and to `admin_actions`, filled from the transaction's `jackioh.bot_token_id`.
- **§11.2, `GET /api/auth/me` in one transaction (issue #9580):** `Caller` gains `me: Option<Box<MeReads>>`: `resolve_caller` makes `Tx::me_reads` in its own transaction for `api::auth::ME_PATH` and leaves it `None` for every other path, a bot's `Caller` included; `get_me` reads nothing itself.
- **§9.14 / §11.2, bot seats on the match socket (issue #7859, R7859000–R7859005):** `/ws/match` reads an offered `jackioh.bot.v1.<base64url token>` (`bot_api::seat::WS_BOT_PROTOCOL_PREFIX`, `bot_protocol`); `handle_match_socket` takes `ws_server::MatchCredential` (`Bearer(Option<String>)` or `Bot { token, address }`) and `Registry` gains `attach_as(…, SeatDriver)` beside `attach`. `ServerMessage` gains `legal` (`{ actions }`, a bot's socket only; `actor::engine::bot_legal_actions`), and `portraits`, `loadouts` and `ReplaySteps` gain `automated?: { p1, p2 }`, left out when no seat is a token's. jackioh-shared's `Loadout` gains `automated` (absent while false), `DuelSetup` and `DuelHost` gain `automated: PerPlayer<bool>` (default false), `TimerKey` gains `botPace { player }`, `ActionAnswer` gains `paced` (framed `rate_limited`) and `DuelHost` gains `automated()`, `paced(home)` and `held_nonce(home)`; `config` gains `BOT_MIN_ACTION_GAP_MS` (1,000), re-exported by the server and the WebAssembly module. The server's store gains `StartMatchInput.automated: (bool, bool)` (no queue sets it yet), `bot_api::store::BotConductRow` and `Tx::bot_conduct_record` / `bot_conduct_for_token` (migration 0118, `public.bot_conduct`, server-only). The web's generated `DuelSetup.ts`, `DuelHost.ts`, `Loadout.ts`, `TimerKey.ts` and `ActionAnswer.ts` carry the new fields; no person's frame changes.
- **§9.14 / §11.2, the qualifier and the Bot Arena (issue #7861, R7861000–R7861010):** `BotScope` gains `PlayArena` (`play:arena`) and `BotPlayMode` `Qualifier`; probation admits only it (`bot_conduct::admits`). `jackioh_shared::bot_arena` holds the rules; `bot_api::seat::seat_refusal` takes a `SeatGame` (`Ranked`, `Arena { kind, token_id }`, `Other`) where it took `ranked: bool`, and `registry::bots_of` the match id. New routes: `POST`/`GET /api/bot/v1/qualify`, `POST`/`GET`/`DELETE /api/bot/v1/arena/queue`, `GET /api/bot/v1/arena/rating` and the public `GET /api/arena/leaderboard`, answering `BotApiQualifierMatch`, `BotApiQualifier`, `BotApiArenaTicket`, `BotApiArenaRating` and `ArenaLeaderboard` (`apps/web/src/wire/generated/`). Migration 0120 adds `bot_arena_matches`, `bot_arena_tickets` and `bot_arena_ratings`; the results writer reads the first while `BOT_API_LIVE` is on.
- **§9.14 / §11.2, bots meeting people (issue #7862, R7862000–R7862010):** `BotScope` gains `PlayCasual` (`play:casual`). `jackioh_shared::bot_people` holds the rules. `SeatGame::Ranked` becomes `People { kind, token_id }`, the seat's binding. `api::queue::enqueue_ticket` takes `TicketTerms`; `POST /api/queue` takes `ranked: false` while `BOT_API_LIVE` is on. `RankedGameInput` gains `tokens`; `LeaderboardRow` and `JloriousRow` gain `automated` and `ownerUsername` (absent for a person); `social::challenges::Challenge` gains `fromBot` (`BotBadge`). New routes: `POST`/`DELETE /api/bot/v1/ranked/queue` and `/api/bot/v1/casual/queue`, `GET /api/bot/v1/queue`, `/api/bot/v1/match` and `/api/bot/v1/ranked`, `GET /api/bot/v1/series/:id`, `POST /api/bot/v1/series/:id/pick`, `POST /api/bot/v1/challenges` and a person's `POST /api/matches/:matchId/report-bot`, answering `BotApiPeopleTicket` and `BotApiRank` (`apps/web/src/wire/generated/`). Migration 0121 adds six server-only tables.
- **§9.14 / §11.2, what a person sees (issue #7863, R7863000):** new route `GET /api/account/bots/:id/standing` (a person's, `AuthLevel::Active`), answering `jackioh_shared::bot_api::BotTokenHealth` (`apps/web/src/wire/generated/BotTokenHealth.ts`): the token's standing with its reasons, its arena rating and its qualifier progress. The server's `config` gains `BOT_API_DEPRECATION_DAYS` and exports the Bot API's limits to `serverConfig.ts`. The web gains `apps/web/src/bots/` (`/account/bots`, `/arena`, `/developers`, the Automated badge and Report bot) and the `botOpponents` setting, all hidden while `BOT_API_LIVE` is off.
- **§9.14, the v1 surface (issue #7864, R7864000–R7864002):** `crates/server/tests/bot_api_v1.schema.json` is the v1 snapshot (routes, scopes, socket frames and their JSON Schemas, read off the generated wire types), held by `api::bot_api_v1`; `apps/web/public/bot-api/v1/openapi.json` is written from it by `cargo jackioh bot-api openapi`. `jackioh_shared::bot_play` holds the reference bot's choice, frame handling and back-off (`choose`, `ReferenceBot`, `standing_move`, `retry_after_ms`) and `config` gains `BOT_PLAY_TURN_ACTIONS_MAX`, `BOT_PLAY_RETRY_MS`, `BOT_PLAY_ACTION_GAP_MS`, `BOT_PLAY_POLL_MS`, `BOT_PLAY_RECONNECT_DELAYS_MS` and `BOT_PLAY_FINAL_CLOSES` (the last two #8904's: the bot rejoins a dropped match with `ReferenceBot::reconnected`), re-exported by the WebAssembly module. `/developers` is a static page, out of the sitemap while `BOT_API_LIVE` is off (R7864002).
- **§9.14, going live (issue #7865, R7865000–R7865001):** `BOT_API_LIVE` is on. `api::retention::purge_bot_records(app)` (a step of `run_purge`) calls the store's `bot_records_purge(conduct_before, hours_before)`, answering `BotRecordsPurged { conduct, hours }`: it deletes `bot_conduct` rows past `BOT_CONDUCT_RETENTION_DAYS`, `bot_hour_counts` rows past `BOT_HOUR_COUNTS_RETENTION_DAYS`, and both of a token whose `bot_tokens` row is gone (R7865001). `/arena` joins the static public pages, listed while the API is live (R7865000).
- **§9.4 / §11.2, device accounts (issue #10417, R10417000–R10417004):** `bot_api::Via` gains `Device`, whose `user` fails closed as a bot's does, and a request may send `Authorization: Device <key>`. `ApiErrorCode` gains `DeviceForbidden` (403 `device_forbidden`) and `CheckFailed` (403 `check_failed`). `App` gains `device_accounts` (`device_accounts::DeviceAccounts`), `ProfileKind` gains `Device`, and `seats::Taken::seat` is an `Option`, `None` when R10417003's cap refused. New routes, both open: `GET /api/device-accounts` answers `{ open, siteKey }` and `POST /api/device-accounts` `{ key, username }`; `GET /api/auth/me` adds `deviceAccount: true` for a device account alone. `api::retention::purge_device_accounts(app)` (a step of `run_purge`) answers `DevicesPurged { deleted, refused }`. Migration 0148 adds `public.device_accounts`.
- **§9.8 / §11.2, guest places (issue #10639, R10639000):** `Seats::note_devices` and `forget_device` become `hear_visitor(profile, network, now)`, `know_visitor(profile, kept)` and `forget_visitor(profile)`, and gain `forget_idle_visitors(before)`. `seats::admit_visitors(app, people)` is what a door calls before `reserve`. `Taken::seat` is `None` when a network's share refused, too. `Tx` gains `guest_places_visitors`, `guest_places_keep` and `guest_places_drop` and loses `device_accounts_among`. Migration 0149 adds `public.guest_places`.
- **§9.4 / §9.5 / §11.2, Casual (issue #10418, R10418000–R10418003):** `POST /api/queue` takes `ranked: false` while `GUEST_PLAY` or `BOT_API_LIVE` is on, and there `{ mode: "bo1", readyDeck }`, an id of `config::READY_DECKS` (exported to `serverConfig.ts`, which Practice's decks read); `POST` and `DELETE /api/queue` join `DEVICE_ROUTES`. `/ws/match` takes the subprotocol `jackioh.device.v1.<base64url key>` (`WS_DEVICE_PROTOCOL_PREFIX`). `api::queue::enqueue_ticket` takes an `api::decks::TicketChoice` in place of the mode's input. `jackioh_shared::bot_people::PeopleTicket` gains `visitor`; `bots::fallback` gains `choose_easiest_bot`; `DuelSetup` and `DuelHost` lose `ranked`, since a bot stays for a rematch whatever the stakes.
- **§9.4 / §11.2, activation without codes (issue #10423, R10423000–R10423004):** new routes, both `AuthLevel::User` and neither a device account's: `GET /api/account/activation` answers `{ siteKey: string | null, paused }`, and `POST /api/account/activate` takes `{ turnstileToken }` and answers `{ status: "active" }`. `ApiErrorCode` gains `SignUpsPaused` (503 `sign_ups_paused`). `POST /api/codes/redeem` answers 409 `update_required`, `GET /api/codes/status` is gone, and `GET /api/auth/me` still sends `needsInviteCode`, for open tabs alone. The CLI loses `mint-code` and `moderate revoke-code`, and `moderate redemption` becomes `moderate new-accounts`. Migration 0151 makes `public.code_attempts` `public.account_activations`, deletes the unused codes from `public.invite_codes` and keeps the used ones as a record nothing reads, drops `app.redeem_invite_code`, and adds `app.activate_account(p_profile_id, p_ip_hash, p_per_hour, p_per_day)`.
- **§9.4 / §9.5 / §11.2, visitors in 1v1 lobbies (issue #10419, R10419000–R10419002):** `DEVICE_ROUTES` gains the private lobby's routes but `invite`, `team` and `move`, and `GET` and `POST /api/matches/:matchId/rematch`. A 1v1 lobby's `pick` takes `{ mode: "bo1", readyDeck }` from anyone, and `yourPick` answers it so; `lobby::store::LobbyPick.choice` is an `api::decks::TicketChoice`, which now serializes, its `Ready` holding the mode and the id. A Start answers 409 `guest_play_off` with a visitor seated once `GUEST_PLAY` is off. A visitor's requests count as presence while it is on.
- **§9.4 / §9.5 / §13.9 / §17.11, visitors in the other unranked modes (issue #10637, R10637000–R10637004):** `DEVICE_ROUTES` gains the lobby's `team` and `move`, `GET /api/duos/live`, and `GET` and `POST /api/duos/matches/:matchId/again`. A co-op or a 2v2 lobby's `pick` takes `{ readyDeck }` from anyone, as one of three with `deckId` and `random: true`. `/ws/duos` takes the subprotocol `jackioh.device.v1.<base64url key>`. `GET /api/puzzles/next` takes `rush` and `dealt` from a caller with no credential while `GUEST_PLAY` is on, answering `{ puzzle, rating: null }`. `duos::finish_match` takes the round the game ended in, and `economy::rewards::visitor_game_mode` may answer `None` for `GameMode::Coop`.
- **§9.14, closed tickets (issue #8776, R8776000):** `purge_bot_records` answers `BotStepPurged { records: BotRecordsPurged, tickets, addresses }`. It also calls the store's `bot_arena_tickets_purge(closed_before)`, answering `ArenaTicketsPurged { tickets, addresses }` (closed arena tickets past the cutoff deleted but each token's newest, and the hashes cleared of those kept), and `queue_terms_forget_addresses(enqueued_before)`, answering the `queue_ticket_terms` rows whose `ip_hash` it cleared.
- **§6.3 / §10.8, Vainglorious Balance Changes I (issue #8389, R8389002–R8389010):** `GameEvent` gains `optionTaken` (`player`, `instanceId`, `defId`, `option`, `random?: true`), public on both seats, which the client shows on Call to Chaos's panel (`fx/option.ts`, recipe `option`); the engine's `heroic::option_taken_cue` pushes it. `UnitView` gains `auraChain?: ChainKind` and `ChainKind` gains `spread`; `StaticFlags` gains `spreadsEnemies?`; `TargetFilter` gains `lockedOk?`; `AttackRamp` gains `endsOnHero?`; `items` gains `ramp_attacks_units`, `enemy_spreads`, `spread_shares` and `aura_chain_of`. The generated `engineConfig.ts` gains `WIDE_LANES`, which the board's `wideCellOf` (`game/giga.ts`) reads to draw a wide Unit across its zones (`data-wide`); `geometry.ts` gains `chainLinkOf` (the `chain-link` drawn between chained Units, `testid.chainLink`).
- **§6.1 / §6.5 / §8 / §10.4, the puzzle game (issue #8352, R8352000–R8352005):** the testkit scenario's recipe moved to the public module `position` (`GamePosition { seed, rngCursor?, turn, active, p1, p2 }` over `SideSetup`, `FieldEntry` (which gains `sick?` and `attacked?`), `PileEntry`, `PileSetup`, `FieldSetup`, `DefRef`, `CostSetup`, now `Serialize` and exported to the web's generated types), `build_position(&GamePosition) -> Result<GameState, String>` refusing a bad position with a reason; `testkit::scenario` re-exports the types and builds through it without the puzzle's bounds. `GameState` gains `puzzle: Option<PuzzleGame { solver, stop }>` (`puzzle.rs`; `PuzzleStop` is `{ kind: "afterSubmit" }` or `{ kind: "afterEnemyTurn", policy: "v1" }`), absent in every other game, so no hash moves; `puzzle::build_puzzle_game(&GamePosition, PuzzleStop)` builds one. `GameOverReason` gains `puzzle-submitted` (no winner). `subsystems::puzzle_policy` (`due`, `choose`) is policy v1, which `reduce`'s turn loop drives in every world, as the puzzle's own rule. `SideView` gains `library?: CardView[]`, set only in a puzzle game, where `view_for` hides nothing. `crates/run`'s module `puzzle` holds `Puzzle` (its `solution` serialized only when set and left out of `Puzzle.ts`), `Goal` (`PuzzleGoal.ts`), `Tier` (`PuzzleTier.ts`), `Verdict` (`PuzzleVerdict.ts`) and `judge`.
- **§6.1, the puzzle solver (issue #8353, R8353000–R8353003):** the engine gains `reduce::legal_actions_truncated(&GameState, PlayerId) -> bool` (R8353002: whether a bound cut `legal_actions`: prompt answers at `MAX_PROMPT_ANSWERS`, a mulligan past `MAX_MULLIGAN_SUBSETS`, or a hand or graveyard play or an Activate whose combinations R90 cut), with `prompts::prompt_answers_truncated`, `play_choices::graveyard_play_choices_truncated` and `subsystems::activate::activation_choices_truncated` beside it. `jackioh_run::puzzle` gains `solve`, `solve_puzzle`, `budget_for`, `transposition_key`, `end_state_key` and `SolveReport` (serde only, no generated type: no client reads it yet); `cargo jackioh puzzle solve` prints the report. No wire type, view or hash changes.
- **§6.1, the puzzle generator and the serve check (issue #8354, R8354000–R8354007):** `jackioh_run::puzzle` gains `generate`, `GoalFamily`, `Generated`, `Refused`, `puzzle_pool`, `is_niche`, `rate`, `band`, `RatingFeatures`, `revalidate`, `ServeCheck`, `puzzle_day_seed`, `puzzle_rush_seed` and `tier_name` (serde only, no generated type: no client reads them yet); `end_state_key` reads a game that ended mid-action as settled (R8354005) and an end state without its play order (R8354006); the solver's walk keeps its own stack and cuts a line at `PUZZLE_LOG_MAX_ACTIONS` (R8354007); `cargo jackioh puzzle gen` prints generated puzzles. No wire type, view or hash changes.
- **§6.1, chain boards and the auto-submit (issue #9269, R9269000–R9269005):** `jackioh_run::puzzle` loses `is_niche`; `GoalFamily` gains `CHAIN`; `RatingFeatures` holds `chain_links` in `niche_cards`' place and `GoalReport` gains `near_misses` (serde default 0). `PracticeSnapshot` gains `submits`, present and true while Submit would solve the puzzle on the board. No engine type, view or hash changes.
- **§6.1, the lab, Clear all and a puzzle's decks (issue #9689, R9689000–R9689006):** `jackioh_run::puzzle`'s `Goal` gains `ClearAll` (`{ "kind": "clearAll" }` in the generated `PuzzleGoal.ts`) and `GoalFamily` with it; `GoalFamily::CHAIN` becomes `LAB` and `GoalFamily::of_tier(tier)` names a tier's goals; `Generated` holds `proof: Proof` (`Solver { report, features }` or `Lab { answer }`) in place of `report` and `features`; `LabAnswer` is new; `RatingFeatures` loses `chain_links`. No engine type, view or hash changes: the client draws `SideView.library`, which a puzzle's view already carried, as each side's deck in draw order.
- **§6.3, a met Mighty condition plays Mighty only (issue #8513, R8513000):** `HeroicMemory` gains `forced?` (only `true`, in the web's generated `HeroicMemory.ts`), set beside `mighty?` by `AddRandomFromCatalogArgs.mighty` (Call to Chaos (Glorious Edition)'s entry 1); `AddRandomFromCatalogArgs` gains `mightyUnforced?` and `MightyTerms` gains `optional?`, both set only by the scripts kept for the versions before #8513 (R767000). The engine gains `heroic::mighty_forced(&GameState, &CardInstance) -> bool` and `heroic::optional_mighty(CardScripts) -> CardScripts`, both in the prelude, and the testkit `embiggens_in(&GameState, PlayerId, &str) -> Vec<bool>`. `legalActions` lists only the Mighty play of a forced card and §10.5 step 1 refuses its normal play, so the client asks no normal-or-Mighty question there; the web's remaining Mighty choice names the dearer card Mighty for a one-price Heroic card (Catherine, Viola), Radiant only for Mountaintop Garden's play (R5865551). No recorded hash moves: the new field is absent until set.
- **§6.1, a failed chance roll is an Unlucky outcome (issue #8907, R8907000):** `MightyTerms` gains `rolledOnly?` (only `true`), set only by the script kept for the versions before #8907 (R767000). The engine gains `unlucky::note_failed_roll() -> Effect` and `heroic::rolled_only_mighty(CardScripts) -> CardScripts`, both in the prelude, and `heroic::game_counts_failed_rolls(&GameState) -> bool`. The `unlucky` event keeps its shape.
- **§4.4 / §10.8 / §10.10, a hand Spell's numbers raised by Spell Damage (issue #8393, R8393000, R8393001):** `CardDef` gains `spellDamage?` (the keys of `params` a Spell's face raises; wording, `WORDING_FIELDS`), `CardView` gains `spellDamage?` (on the viewer's own hand Spell that marks numbers, `preview::spell_damage_shown`, read by `damage::spell_damage_if_cast`, the sum §4.4 step 0 reads; absent at 0), and jackioh-shared's `LiveCard` and `InPlay` carry it to the face model, whose `face::tuning::filled_text_raised` adds it to each marked number and whose `Span::Number` gains `spellDamage?`, titled by `number_title`. No state changes; a view hash moves only where a viewer's own hand holds a marked Spell under Spell Damage.
- **§10.3 / §10.8, every event names its cause (issue #8517, R8517000, R8517001):** new wire type `EventCause { source_id?, parent?, depth? }` (generated `EventCause.ts`, each field off the wire at rest, so a root's cause is `{}`); `AppliedAction` gains `causes: Vec<EventCause>` and `PlayerView` gains `causes: Vec<EventCause>`, each index for index with its `events` (a view's `parent` an index into `view.events`) and absent when empty (an older state's entry; a window of roots alone). New engine module `causes.rs` stamps them from the action's `Frontier` (`Frontier.causes`), at the points the fuzz run record opens and closes its spans; `HookOptions`, `HookResumableOptions` and `ResumeOptions` gain `parent: Option<usize>`, never stored; `EffectContext`'s `Drop` runs in every build. The fuzz monitor's I34 holds each recorded step's causes to the run record. No `GameEvent`, no hash and no golden text moves: `hash_state` and the golden state text leave `applied` out and the golden view texts strip `causes`.
- **§10.8 / §10.10, the boards along an action (issue #10440, R10440000, R10440001):** `PlayerView` gains `trail: Vec<ViewStep>` (absent when empty), with new wire types `ViewStep { at, undo }`, `ViewPatch { splice?, gone?, set?, within? }` and `ViewSplice { at, cut, put }`. New engine entry `reduce_watched(&GameState, &Action, &[PlayerId])`, which `reduce` calls with no seat; the duel host, practice and the WebAssembly `reduce` name the seats watched. `GameState.trail` is in no JSON; `ReplayCheckpoints` keeps each checkpointed action's. No `GameEvent`, no hash and no golden text moves.
- **§6.1 / §9.11 / §10.10, the outcomes a card rolled (issue #8850, R8850000–R8850003):** `critRolled` gains `odds?` (the chance to crit in `ROLL_EXPECTED_SCALE`ths; absent when the roller's Crit X can never miss) and `rolled` gains `worstKept?` (only `true`), both bookkeeping for the game record: `as_rules_read` drops `odds`, no view forwards either and golden traces omit them, so no state hash moves. `RolledOutcome` gains the kind `crit` (`card`, `rolls`, `crits`, `expected`), `RolledKind` gains `crit`, and `GET /api/stats/cards/:id` gains `rollsOutcomes`. An older record or client ignores each.
- **§6.1 / §9.11 / §10.10, a card's own chances told to the record (issue #8856, R8856000–R8856002):** `GameEvent` gains the marker `outcomeRolled { player, instanceId, defId, roll?, landed, outcomes }`, each outcome a `ChanceOutcome { key, label, odds }` (`odds` in `ROLL_EXPECTED_SCALE`ths, at the net luck it rolled at). It is for the game record alone: no view forwards it, golden traces omit it and no state hash moves. `RolledOutcome` and `RolledKind` gain `chance` (`card`, `roll?`, `landed`, `outcomes`), its group key `chance:<card>` or `chance:<card>#<roll>`. A Heroic card's variant no longer carries `embiggened`. An older record or client ignores each.
- **§4.4 / §9.9, a position's facts read once by the AI (issue #8928):** `damage` gains `HeroHitSteps`, a hero's Armor, divisor, percent cut and cap (§4.4 steps 2 and 3) read once, whose `wearing` deals a projection's next hit; `hero_hit_amount` runs the same body, and the AI's Taunt walk now reads it in place of `projected_hero_damage_worn`. `graveyard_play` gains `playable_in_graveyard(&AuraTable, PlayerId)`, `playable_from_graveyard` for a whole side. `items::cut_hero_hit` takes the cut in place of the state. No state, view or wire shape changes, and every game plays and hashes as before.
- **§6.3 / §10.8, a card something is fused into stays itself (issue #9157, R9157000, R9157001):** `FusedIngredient` gains `kept?` (only `true`), the ingredient the others were fused into, marked `!` in the fused id, a digest included; the engine gains `catalog::identity_of(&str) -> &str`, the card an id is, in the prelude with `KEPT_INGREDIENT_MARK`. `FuseArgs` and `FuseCardsArgs` lose `keepCost`, `FuseRandomIntoArgs` too, and the first two gain `together?`. `config` gains `FUSED_NAME_PREFIX`, exported to `engineConfig.ts`. `EquippedFace` gains `gear`, whether its list is headed Equipped or Fused. A fused definition's name, tags, rarity, `token`, cost and id change, so a game with a fusion hashes anew.
- **§9.9 / §10.1, one quest priced by the AI (issue #9126, R9126000):** `subsystems::shown_progress_of(&GameState, &CardInstance, &QuestDef) -> (i32, i32)`, the progress and goal a card shows (R9022000), is public, and `subsystems::complete_quest(&mut EngineSink, card_id, quest_id)` marks one open quest of a card met. The AI's root probe alone calls it. No state, view or wire shape changes, and every game plays and hashes as before.

**§9.11, the gather lane's even deal (issue #9133, R9133000):** `AiDeckOptions` gains `even` (absent, `false`). The AI crate gains `EvenDeal { new_cards }`, `DEV_NEW_CARD_WEIGHT` and `even_dev_game_config`, and `DevRunOptions` gains `even: Option<EvenDeal>`, which `cargo jackioh stats --even` fills. No state, view or wire shape changes, and every other deal is what it was.
- **§9.9, a player's random deck is primed (issue #9288, R9288000):** `AiDeckOptions` gains `primed` (absent, `false`) and the constructor `player()`, which every player's deal uses; `AI_DECK` gains `primers`, `primersLeaning`, `primedCards` and `primedBoost`, which the client reads from the module. No state, view or wire shape changes, and every unprimed deal is what it was.

**§6.3 / §10.1, a Unit's death counted by name (issue #9234, R9234000):** `GameState` gains `namedDeaths: Option<IndexMap<String, NamedDeaths>>` (`{ turn, ids }`, generated `NamedDeaths.ts`, absent until a counted card dies) and `StaticFlags` gains `death_name: Option<String>` (read off the card a dying one is, not its running text, so a Fuse composes none); `state_check::collect` records them before any Death runs, and `query::first_of_name_to_die` reads them. No view carries it, and a game without such a card hashes as before.

**§3.2 / §6.1 / §10.8, a card's size (issue #9762, R9762000–R9762003):** `giga.rs` gains `Size` (`One`, `Wide`, `Giga`, `Side`; `slots`, `fits`, `first_anchor`), `size_of`, `entry_size` and `open_anchor`, and `entry_anchor` and `entry_anchor_where` take a `Size`; `spanned_slots`, `wide_slots`, `fits`, `wide_fits`, `first_anchor` and `first_wide_anchor` go. `CardView` gains `wide: Option<bool>` (a GIGA one in the viewer's own hand), and `PublicBackrowView` and `FaceDownBackrowView` gain it beside `giga`. `engineConfig.ts` and the WebAssembly module's constants gain `GIGA_LANES`. No state field is added, so a game without a wide GIGA hashes as before.

**§6.1 / §7 / §10.7, one judge, and its verdicts in the log (issue #9991, R9991000–R9991002):** `subsystems::judge` is the engine's one opinion of a position: `Judge { value: fn(&GameState, PlayerId) -> f64 }`, registered once by `jackioh_cards::register_all()` (`register_judge`) from `jackioh_ai::register_judge()`, so `jackioh-cards` depends on `jackioh-ai`, and asking with none registered panics. `Action` and `DuosAction` gain `judged: Vec<JudgeVerdict>` (absent while empty, generated `JudgeVerdict.ts`), which a host fills with `subsystems::recorded(action, &after)` or `recorded_duos` before it logs the action; `verdicts_of` and `duos_verdicts_of` read them, and the WASM module's `reduce` and `duos_reduce` answer them as `judged`. `GameState` and `DuosState` gain `judged`, never serialized. `config` loses `SCORER_WEIGHTS` and `SCORER_LOW_HEALTH` and gains `PARETO_CLOSE` and `SCORER_NESTED_SAMPLE`; `ScorePriority` is `Value` or `Lethal`. Issue #10152 adds `Judge.next_action: fn(&GameState, PlayerId) -> Option<ActionBody>`, the practice AI's search for the next action of a turn the autopilot plays (R1183003), and `jackioh_ai`'s `AUTOPILOT_BUDGET`.

**§3.2 / §10.8, the cards beneath a pile (issue #10178, R10178000):** `UnitView`, `PublicBackrowView` and `FaceDownBackrowView` gain `beneath: Option<Vec<BackrowView>>`, the cards under a pile's top, top first (absent at none, and on an entry), as long as `buried`, which stays. An entry the viewer may not read is a bare `{ "faceDown": true }`; a readable one leaves out every field that says what the card could do. No state shape changes.

**§3.2 / §10.8, a Two-Man pair (issue #10343, R10343025):** `UnitView` and `PublicBackrowView` gain `rears: Option<Vec<UnitView>>`, the cards that act from behind the zone's top, left to right (absent at none, and on an entry); `buried` and `beneath` leave them out. `SideView::rears()` lists a side's. `CardInstance` has `twoMan`, `CardKeyword` `Two-Man-L` and `Two-Man-R`.

**§3.2 / §10.1 / §10.8, how a Two-Man card enters (issue #10742, R10742011, R10742012):** `ZoneChoice` gains `place: Option<PlaceAt>` (`stack`, `left`, `right`), one listed choice per way in where a zone has more than one; one without it takes the Two-Man side. `SideView` gains `setInUnits: Option<Vec<SetInUnitsView>>` (`row`, absent on a unit zone, `lane`, `behind`, `card: BackrowView`), absent at none. `CardInstance` has `element` (R10742016), scrubbed from a hidden card.

**§3.2 / §6.3 / §10.5, Vainglorious+ Balance Changes II (issue #10232, R10232001–R10232011):** `RevealAt` gains `replaced`, which `Play.faceDown` takes when an optional `replacesPlays` aura (`PlayReplacement.optional`) may swap the card; `legalActions` offers it beside the play as printed, and `play_rules::offered_replacement` names what it becomes. `DiscoverFromCatalogArgs` gains `choose` (the prompt is a Choose one of the options) and `ShuffleIntoArgs` gains `exact` (whole copies). `config.rs` gains `MARKETPLACE_OFFER_FLOOR_GAP`, which a roll of offers reads. No state or view field is new, and a game whose decks and shop hold none of these hashes as before.
