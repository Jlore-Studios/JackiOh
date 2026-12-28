# JackiOh — project instructions for Claude Code

JackiOh is a 1v1 card game: Hearthstone-style mana, combat and keywords on Yu-Gi-Oh-style lanes with a hidden
trap backrow, with Battlegrounds, a mode of up to eight players, as a main mode beside the duel. Battlegrounds, All
random and Best of 1 have equal priority (SPEC §1, `spec/01-overview.md`, which also holds the owner's prediction of
where players will be). This file binds every agent, not only Claude.

## How to work here

- **Change the spec with the code.** When a call the spec makes should change, change the spec in the same PR
  rather than work around it.
- **Hand off by name.** Stop when you need a decision, an account or access that only a person can give (say
  exactly what), or when the usage limit is about to cut you off (below). A bot's run never stops for a
  decision: it makes it (`bot/prompts/system.md`, Decide for yourself).
- **Mind the usage limit.** Every session and bot run draws on a subscription's 5-hour and weekly limits
  (`bot/README.md`, Subscriptions), and either, or a run's time budget, can cut you off mid-task.
  - Run the subset that covers your change (Running a subset, below) before any whole-workspace suite, and a
    slow suite once, at the end. Read `BUILD.md` and `bot/README.md` by section, and look the spec up an entry
    at a time (`spec/README.md`, Looking things up): one word searched in all of `spec/` returns hundreds of KB.
  - Keep the work resumable. In a session of your own, commit each step as it goes green, push at checkpoints
    and before the limit (a cloud container's unpushed work dies with it) and keep your handoff current (rule
    14). A bot run leaves committing and pushing to its harness, which keeps a cut-off run's work and
    continues it. When the limit or the time budget is nearly spent, finish the step in hand rather than
    start another, and say exactly where to resume (your handoff, or a bot run's report).

## Where things are

- `SPEC.md` points to `spec/`, the only source of rules, cards and engine design; `spec/README.md` maps its
  notes, and §1.1 (`spec/01-overview.md`) is the rules on one page, each line linking its section: start
  there. Section references (§) point here. If a doc disagrees with the spec, the spec wins and the doc is
  the bug.
- Each crate's and app's `README.md`, `e2e/`'s included, is its contract: read it before you change that code.
  So are `infra/README.md` (the hosts' dashboard settings as JSON records a session applies) and
  `bot/go/README.md` (the bots' harness). Also: `docs/issues-and-patches.md` (titles, labels, patch and ruling
  numbers), `docs/architecture.md`, `training/README.md` and `docs/v0.3.0/SURFACE.md` (every boundary between
  the crates and the client). Read `docs/repository-secrets.md` before you ask for a secret.
- `CONTRIBUTING.md` is the short form of `docs/issues-and-patches.md`, and it sets American English (#2445).
- The designer's source notes (`JackiOh_*.md`, the design briefs `docs/*-set*.md`) are what REVIEW Part A
  checks the spec against; read them only when the task is about them. `ARCHITECTURE-CCG.md` is background:
  §9 decides the architecture, and a better design than the notes' is a spec change, not a finding.

## Rules of engagement

1. Before a task, read `spec/README.md` and the spec sections and rulings the task touches, and implement
   what the spec states, not what you remember of Hearthstone or Yu-Gi-Oh.
2. A task is done when its acceptance items are green tests.
3. Rulings live in SPEC §11, one note per ruling, `spec/rulings/R<nnnn>.md` (R58 is `R0058.md`). A decision
   the spec does not make follows Hearthstone semantics and gets a note in the same PR, numbered with the
   lowest free in its issue's block (issue N owns R(N×1000) to R(N×1000+999)), and a proving test named after
   it (`fn r58_…` in Rust, an `it("R58 …")` in TypeScript); its §11 paragraph goes in `spec/pending/<N>.md`,
   since `spec-fold.yml` writes `spec/history/`, `spec/INDEX.md` and `spec/CARDS.md` on `main` daily and a
   branch leaves all three alone. `spec/README.md`, Adding a ruling, has the details; `cargo jackioh spec check`
   fails on any mismatch between the notes, their tests and the R-ids cited in code, comments included.
4. `crates/engine`, `crates/cards`, `crates/ai`, `crates/run` (the dungeon run) and `crates/shared` (the logic
   the server and the client share; its `README.md` holds the host contract) are pure: no clock, I/O,
   environment, threads, async, OS randomness, hash-ordered collection or mutable static. Every random draw
   goes through the `Rng` rebuilt from the state's seed and cursor; every player choice is a `PendingChoice`
   in state. Each takes only `serde`, `serde_json`, `indexmap`, the others of the five (none takes
   `jackioh-shared`) and `ts-rs` behind a `ts` feature (the engine's, the run's or the shared logic's), and
   its `clippy.toml` bans what would break purity, tests included (`crates/scans/tests/acceptance.rs` holds
   both). A static holds constant data, or is a `OnceLock` or `LazyLock` filled once (`crates/engine/README.md`,
   Purity, lists the ones `jackioh_cards::register_all()` fills). Outside the engine's testkit the only
   exceptions are `catalog.rs`'s two thread-locals, `FOLDING` (R767000) and `POOL_HOLD` (R2201001), each set
   for one call and put back after it: `RULE_4_STATICS` in the same acceptance file fails on any other
   thread-local, `static mut`, cell or atomic. Data reaches a pure crate only at compile time
   (`include_str!`, `crates/cards/build.rs`); tooling that needs the disk or a clock goes in `crates/tools`.
5. Card scripts return `Vec<Effect>` built from the engine's effects module (`jackioh_engine::effects`, in
   reach through `jackioh_engine::prelude`): a hook reads its `EffectContext` and the engine's read helpers
   and returns effects, and the engine applies them.
6. Every card has one script file, `crates/cards/src/scripts/<set>/<file>.rs` (its `pub const ID`, its
   header comment and `pub fn script()`), with its tests in the same file (`#[cfg(test)] mod tests`)
   covering base and Radiant behavior per its spec §8 row.
7. The client sends intent and renders `viewFor` (the engine's `view_for`); it never enforces rules and never
   sees hidden information.
8. Before a set ships (a `tier:major` pull request), a separate session runs `REVIEW.md` and its report is
   attached to the pull request, because its Part B audits the code against the spec and fixes nothing.
9. Every number is a named constant:
   - These crates declare theirs in `src/config.rs`: `crates/engine` (the rules', BUILD §2 and the "decide"
     rulings included), `crates/server`, `crates/ai` (or in the module that uses it), `crates/run` and
     `crates/shared` (the server re-exports the ones its code or `serverConfig.ts` name).
   - The client names only its own and restates none of those: it reads the engine's and the server's (the
     shared ones it re-exports among them) from the generated `apps/web/src/wire/engineConfig.ts` and
     `serverConfig.ts`, and the AI's, the run's and the shared logic's from the WebAssembly module.
10. Before any card work (adding, changing or removing a card), read `docs/ADDING_CARDS.md`: its §1 lists
    the files a card change touches, in order, and which gate fails without each.
11. To open an issue, load the `file-issue` skill (`.claude/skills/file-issue/SKILL.md`) and read nothing else
    first: rules 1 and 10 bind whoever builds it. An agent gives its issue one `difficulty:*` label: **hard**
    for engine rules, the AI, design across crates, a migration, or about 40 files or more, **medium** for the
    rest. Torn between two, take the harder; when you cannot judge it, leave it off and the planner rates it.
12. No agent merges a pull request, or reports one green or done, while a required check on its head is red
    or has not run (#950), and none gets a check green by skipping, ignoring or weakening a test, or calls a
    failure pre-existing or environmental without a link to the same check failing on `main`. A report names
    every red check by its name.
13. Ask a person before you delete or disable anything called from outside this codebase: a
    webhook, a scheduled job (a workflow's `schedule:`), an auth callback, an HTTP route that a deploy probes
    or a person or another service calls (`/readyz` is the site Worker's daily wake-up, `/healthz` its
    check of the running image, and the deploy jobs poll `/api/catalog`), or a `cargo jackioh`, server or
    harness subcommand that a workflow, a deploy or a person runs. That nothing in the tree calls it is no
    proof it is dead (#900).
14. A Claude session outside the bots' harness that works an issue or pull request reads its handoffs before
    it starts and leaves its own, one comment edited in place, at the end of every turn that pushes or leaves
    the work unfinished, as `.claude/skills/handoff/SKILL.md` says. The bots' runs are exempt (#2748 section 10).
15. Every correction becomes a check (#4978). When a review, an issue or a revert corrects an agent's mistake,
    the fix lands with the lint, type or test that fails on it (a scan in `crates/scans/tests/acceptance.rs`, a
    ban in `clippy.toml` or `eslint.config.js`, a ruling's proving test), never as a line of Markdown alone. A
    suppression gives its reason: `#[expect(lint, reason = "…")]` in Rust, never `#[allow]`, and an ESLint
    directive names its rules with the reason after ` -- `. No React hooks rule is disabled inline, and
    `eslint-suppressions.json` only shrinks: prune it when you fix one (`eslint.config.js` has the command),
    never add to it.

<!-- Code comments cite these rules by number ("CLAUDE.md rule 7"), so add new rules at the end and never renumber. -->

## Commands

`cargo jackioh <command>` is `cargo run --release -p jackioh-tools --`.

```
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings      # includes rule 4's purity lint
cargo test --workspace --features jackioh-engine/testkit,jackioh-engine/ts   # every crate's tests, the hotseat fixture's fold included; rewrites the generated types in apps/web/src/wire/generated/ and the constants in apps/web/src/wire/engineConfig.ts and serverConfig.ts (commit any diff: CI's V20 step fails on one)
cargo test --workspace --tests --features jackioh-engine/testkit,jackioh-engine/ts -- --ignored   # the daily tests: the many-game sweeps marked #[ignore = "daily: …"]
cargo test -p jackioh-scans        # the repository's text scans, in under a minute: no build of the game (crates/scans)
cargo jackioh catalog check        # catalog.json's shape and its census of cards and tokens by set
cargo jackioh patches check        # every catalog change claimed by exactly one pending fragment
cargo jackioh spec check           # rule 3: ruling notes vs proving tests vs R-ids cited in code
cargo jackioh spec next <N>        # rule 3: the lowest ruling id free in issue N's block
cargo jackioh fuzz --seeds 200     # CI's fuzz gate: random-policy games with replay hashing; --handicap for the handicapped wave, --duos for co-op games (§13); --from <seed> --seeds 1 replays one failing seed
cargo jackioh classify --base origin/main [--parent-bin <path>] [--claims]   # what the change does: its kind, tier and the cards that play differently (R1365000); --claims holds the fragments to it, as CI's `rust (classify)` does (R1370000); run it with --claims before you push, and with --parent-bin (a build of the base's `jackioh`) when it asks for one
sh scripts/mutants.sh --in-diff    # cargo-mutants on the lines the branch changed since origin/main: does a test fail when each is wrong (#3490); fails on a survivor
sh scripts/build-wasm.sh           # the engine as WebAssembly into apps/web/src/wasm/pkg (the web's dev, build, build:e2e and test run it first)
pnpm --dir apps/web dev            # http://localhost:5173: hotseat at /dev/hotseat, the AI at /practice
pnpm --dir apps/web build          # the production bundle
pnpm --dir apps/web typecheck      # CI also runs apps/edge's typecheck, and e2e's typecheck and typecheck:component
pnpm --dir apps/web test           # the web's unit tests (vitest, jsdom)
pnpm exec eslint apps/web apps/edge e2e
cd bot/go && go test ./...                             # the bot selftest's harness suite, the skills' frontmatter included; inside a bot's run, unset HARNESS_HOME and HARNESS_DRY_RUN first
cd bot && python3 -m unittest discover -s tests -t .   # the bot selftest's Python suites (bot/tests/)
sh crates/server/tests/sql/run.sh          # schema, RLS and trigger invariants (Docker: a throwaway postgres:16)
sh crates/server/tests/db/run.sh           # the server's store against postgres:16 (Docker; KEEP_DB=1 keeps it)
```

The rest are in `crates/tools/README.md` (every `cargo jackioh` command), `docs/ADDING_CARDS.md`
(`gen:voice`, `gen:music`), `analysis/README.md` and the crates' READMEs.

### Running a subset

```
cargo test -p jackioh-engine --features testkit --test 'rules*'     # the engine's rule tests (the binaries rules, rules_2 and rules_3)
cargo test -p jackioh-cards c002_speciesist                         # one card's tests
cargo test -p jackioh-engine --features testkit --test 'rules*' r58 # by ruling: every test whose name holds r58
cargo test -p jackioh-server --test server actor::                  # one area of the server suite
pnpm --dir apps/web test src/game/animations.test.ts                # one web test file (its pretest builds the WASM engine)
pnpm exec vitest run --project edge                                 # the Worker's tests (apps/edge)
```

### E2E

```
# Cypress (e2e/README.md has the rest); the root `pnpm install` covers e2e/
E2E=1 pnpm --dir apps/web dev                  # http://localhost:5173, serves /dev/hotseat
E2E=1 cargo run --release -p jackioh-server    # :8787; the networked specs need it (e2e/README.md lists them)
cargo build --release -p jackioh-tools         # target/release/jackioh: the specs that check the browser's log run its `replay`
cd e2e && pnpm exec cypress run --spec cypress/e2e/01-hotseat-full-game.cy.ts
pnpm --dir e2e test:component                  # component/pixel specs, no server needed
pnpm --dir apps/web build:e2e && pnpm --dir apps/web exec vite preview --port 5173 --strictPort   # a built client, as CI serves it
```

`vite dev` reloads the page whenever `apps/web/src` changes, restarting a hotseat game at turn 0, so serve a
built client while you edit; a plain `build` strips `window.__jackioh` and every spec fails.

### CI

- `main` requires five checks, all jobs of `ci.yml`: `rust`, `web`, `e2e smoke`, `db` and `bot selftest`
  (`infra/github.json`). Pull requests land through its merge queue: merge `main` into one only when GitHub
  shows a conflict or the queue took it out, and turn auto-merge on once it is ready. A run that shows
  "Waiting" is held by the runner gate (`bot/README.md`, The runner gate).
- A pull request runs only the jobs that read what it changes (`scripts/ci-scope.sh`'s map): a file a test
  newly reads from outside its crate goes in the script's map in the same pull request, and a path joins its
  skip list only with proof that nothing in `crates/`, `apps/`, `e2e/` or `spec/` reads it.
- Slow or statistical tests run daily in `super.yml`; one moves there (`#[ignore = "daily: <why>"]` in Rust,
  `apps/web/src/test/daily.ts` in the web) only when a cheaper test keeps its rule per pull request, which
  its `daily:` reason names. Each `ci.yml` job stays under eight minutes (its header).

## The night bot

The night bot (`@jgoetzmann-bot`, `.harness/`) and Squishy (`@squishy-squooby`, `.squishy/`) are one harness,
`bot/go/`, under two configs; `bot/README.md` says which issues each takes. `human` keeps every bot off an
issue, `bot:build` queues one for the night bot and `squishy:build` one for Squishy, so add either only when
you mean to queue it. A bot leaves alone what its `config.json` lists in `forbidden_paths` (`.github/`,
`.harness/`, `.squishy/`, `bot/` and `.claude/` among them), and the harness puts such a change back; a task
that needs only such a change, a secret, a dashboard or an account stops as the prompt says, naming what a
person must do.

## Parallel work

`scripts/worktree.sh <name> [base-ref]` creates a git worktree at `../jackioh-wt/<name>` on branch `wt/<name>`
with the web's dependencies linked; cargo builds each worktree into its own `target/`, so each tests only its
own changes (the first build there is a full one). It suits isolated work like card scripts, not the shared
surfaces (one issue's block of ruling numbers in `spec/rulings/`, `crates/engine/src/wire/events.rs`,
`script.rs`, `state.rs`, `effects/mod.rs`), where parallel edits conflict on merge.
