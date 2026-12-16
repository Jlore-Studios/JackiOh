# Vainglorious Sovereigns: handoff

Written 2026-12-16 to move the work to another computer. It says what was asked, what is built, where it
stands, what is left and what to watch for. It is a snapshot. The live handoff is the comment on #6063
(https://github.com/Jlore-Studios/JackiOh/issues/6063#issuecomment-7527766754). Delete this file before the
pull request goes to `main`.

## Where everything is

| What | Where |
| --- | --- |
| Tracker issue | #6063, "Patch: the Vainglorious Sovereigns, the dungeon run's own set, and friends' runs" (open) |
| Branch | `claude/optimistic-galileo-53s12k` in `Jlore-Studios/JackiOh`, head 6f35c80a before this file |
| Pull request | https://github.com/Jlore-Studios/JackiOh/pull/6152, open, mergeable |
| Its base | `vainglorious-sovereigns`, a side branch cut from `main` at 1cc6d52e (2026-12-09), **not `main`** |
| Designer's notes | `JackiOh_VaingloriousSovereigns_Cards.md` |
| The plan of record | `docs/vainglorious-sovereigns-set.md` (VS0–VS14; build order in VS13, open questions in VS14) |
| The balancing plan | `docs/dungeon-run-balance.md` (B1–B5) |
| Rulings | `spec/rulings/R6063000.md` … `R6063507.md`, with their §11 paragraphs in `spec/pending/6063.md` |
| The set's catalog | `spec/08-catalog/8.16-vainglorious-sovereigns.md`, scripts in `crates/cards/src/scripts/vainglorious_sovereigns/` |
| The run's content | `crates/run/src/sovereigns.json`, `crates/run/README.md`, spec §15.15 |

## What was asked

The owner asked for five things:
1. Map out the Vainglorious Sovereigns, the dungeon run's own set, with the engine changes it needs, on a
   separate branch.
2. Use subagents to build it.
3. Run the tests on the public CI.
4. Plan how to gather play data from the dungeon run, to balance it.
5. Add co-op features to the dungeon run, so a player can see their friends' runs.

Then the owner asked for a pull request into another branch, and said to idle until they send the rest of
the plan. The rest has not arrived. Nothing beyond fixing CI and finishing Part 6 was started after that
request.

## State at a glance

- **Built and merged on the branch:** Parts 1 to 6 of the seven in VS13, and the friends' runs feature.
- **CI on 6f35c80a is green:** run https://github.com/Jlore-Studios/JackiOh/actions/runs/48309942448.
  - `rust`, `web`, `e2e smoke` and `db` passed.
  - `bot selftest` was skipped, since nothing under `bot/` changed.
  - A pull request runs `rust (checks, fuzz 200)` and skips the fuzz slices, which a dispatched or daily run
    plays. The seed that failed in the dispatched run of 2026-12-08 (handicapped wave, seed 1415) passes
    locally on 6f35c80a: `cargo jackioh fuzz --handicap --from 1415 --seeds 1`.
- **Not started:** Part 7, the balancing tools.
- **Not landed:** `main` is 765 commits ahead of the pull request's base and has changed things this branch
  touches (see "Landing it on main" below).

## What is built, part by part

### Part 1: the Boss Auras' seat rules and the Regenerating Deck (engine), R6063000–R6063006

New `Handicap` fields in `crates/engine/src/config.rs`:
- `mana_curve`: a `ManaCurve`, at most 16 turns.
- `opening_coins`
- `hand_cap`
- `turn_one_mana`
- `regenerating_deck`

Each is absent by default, so old games and replays hash as before.
- The Regenerating Deck is in `crates/engine/src/regenerating.rs`. Its starting cards are immutable
  (R6063006).
- Tests: `crates/engine/tests/rules/sovereign_seats.rs`.
- §2.1 says a seat's opening Coins and the artifacts' start-of-game order.

R6063007 (seed-catalog skips Artifacts) also sits in this block. It was added while fixing CI.

### Part 2: the set and its cards, R6063100–R6063107

- The set is `HeldSinglePlayer`: its row comes after Stinkyscape++ in the set table, and its census numbers
  its cards from #65.
- It has 17 cards, with ids `vainglorioussovereigns-065` … `-071` and `-001-1` … `-017-1`, and two tokens.
- Each card has one script and its tests.
- New engine opt-in: `StaticFlags.keeps_tributed`, for Take 'Em Upstate.

### Part 3: artifacts in a fight (engine), R6063200–R6063209

- `CardType::Artifact`, and a per-seat zone, `PlayerState.artifacts`, that is public and unlimited.
- Seeds: `CreateGameOptions.artifacts`, carried by `MatchSetup`, `ReplayInput` and `PracticeReplaySetup`.
- Hooks answer from the zone.
- Effects `disable_artifact(s)`, `discover_artifact` and `chosen_artifact`, in
  `crates/engine/src/effects/artifacts.rs`.
- Readers `artifacts_of`, `live_artifacts_of`, `is_artifact` and `is_disabled`, in
  `crates/engine/src/artifacts.rs`.
- No deck pool deals an Artifact (R6063200).

### Part 4: friends' runs (server and web), R6063300–R6063306, §15.14

- Migration `crates/server/migrations/0108_run_shares.sql`.
- Routes: `PUT/GET /api/runs/…`, with fight replays at `/api/runs/:runId/fights/:n`.
- The setting `runs.shareWithFriends` is **on by default**.
- Play together has a Runs tab. A friend's run is folded in the reader's browser, and "Play this seed"
  starts a run on its seed.
- Retention: the newest unfinished run plus `RUN_SHARE_KEPT` finished ones, for `RUN_SHARE_RETENTION_DAYS`.
- Left out: a fight's replay (the client sends none yet), and the daily seed side by side.

### Part 5: the artifacts as cards, R6063400–R6063414

- The 22 artifacts are cards:
  - the six Boss Auras, ids `-o1` … `-o6`
  - the Regenerating Deck, `-o7`
  - 15 encounter artifacts, `-a1-1` … `-a18-2`
- New tools:
  - A price rule has a `cap`, and price rules can reach cards by tag or id.
  - `exile_random_from_catalog`.
  - `DiscoverArtifactArgs.only`.
  - `is_unobtainable(set, index)`.
- `jackioh_cards::census::ARTIFACT_CENSUS` lists them.

### Part 6: the set in the dungeon run, R6063500–R6063507, §15.15

- **The content:** `crates/run/src/sovereigns.json`, read with `include_str!`.
- **Dealing:** encounters are dealt onto the map by rarity from the run's seed, with no repeats while
  another is left (R6063503). A mini-boss drops a random artifact.
- **Difficulty:** an encounter plays its tier's difficulty step, and each Vainglory curse raises it one
  (R6063504).
- **Deck order:** `CreateGameOptions.deck_order` puts named cards on top or at the bottom (R6063501).
- **The fight:** `run_fight_setup` and `run_fight_options` give it the enemy's aura (as its handicap),
  health, artifacts, Radiant cards and deck order, and the human's relics and Prepare (R6063505).
- **Campfires:** five choices by the act's tier: Meditate, Rest, Smith, Forage and Prepare (R6063506). The
  numbers are in `crates/run/src/config.rs`.
- **The switch:** a run uses the set only when its setup has `RunSetup.sovereigns` or the run page has
  `?sovereigns=1`. A default run is unchanged (R6063507).
- **Encounter decks:** `Handicap.written_deck` lets a mode-written deck hold Tokens and held single-player
  cards, but never an Artifact (R6063500). That is how encounter decks use the unreleased set while it
  stays out of every player's deck and every random pool.
- **WASM:** a new binding, `run_sovereigns_content_at`, in the core, bindgen and C modules.

### Docs

`docs/dungeon-run-balance.md` is the plan for gathering play to balance the run. It has three sources:
- the AI's `run-sim`
- playtests with `?sovereigns=1`
- played runs, which wait on #6027's privacy decision

## What is left

### Part 7: the balancing tools, R6063600–R6063699 (not started)

From VS13 and B5:
- `cargo jackioh run-sim --content sovereigns` by encounter (`--encounter`, `--tier`, `--step`).
- `cargo jackioh run-report`.
- A bands test.
- The client's "Copy run report" on the run-over screen.

The hooks Part 6 left for it:
- `run_encounter_enemy(content, id, tier, step)` gives an encounter's enemy. Put it on a node, call
  `run_fight_setup`, then `run_fight_options(&setup, P1)`.
- `RunEnemy.encounter` holds the encounter's number, step, aura, health, artifacts, Radiant cards and order.
  run-sim's `fight_config` already carries them.
- A run report reads a `RunFile` whose setup has `sovereigns: true`, the `FightOver` reports in its log, and
  each node's `enemy.encounter` in the folded state's map.

### Part 6's gaps

- Fading One's starting Prison and Verity's three set (4)-Cost Traps are not built. Their step 3 plays as
  step 2.
- The fight screen's tray shows the enemy's artifacts as ids, not names. The map node names them.

### For the designer (VS14 lists them all)

Readings the build took:
- The Weak Aura's curve is 1, 1, 2.
- The deck sizes are the lists' own: A Giant Rat 20, Verity and Astral Projection 25 each, Goat Truther 21.
- Goat Truther is dealt as Common (its heading says Epic).
- Fading One's deck repeats The True Well's word for word.
- The campfire loses its +max HP rest.
- Ooo Feeding Time?'s "permanently" means for the rest of the fight.

Card readings, each written as a ruling:
- Astral Project's Radiant face makes a Radiant copy (R6063103).
- The True Wish summons Radiant permanents of the shipped sets (R6063106).
- Purge's Radiant face deals 2 (R6063412).
- Honest Work and Bootstraps only touch Obtainable artifacts (R6063413).
- Persistence returns one of each five deaths at random (R6063404).
- Lost Ones puts its cards straight into exile, with none shown being exiled (R6063406).

### For the owner

- Friends' runs sharing is on by default (R6063303). Keep it?
- #6027's question on counting played runs.
- Whether this lands on `main` as one pull request, or is rebuilt on today's `main` (next section).

## Landing it on main

The pull request goes into `vainglorious-sovereigns`, which sits at `main` as of 2026-12-09. `main` has
moved 765 commits since then, across 6,364 files. Retargeting #6152 to `main` means merging `main` into the
branch first. Expect real work there:
- **Migration number clash:** `main` now has `0108_run_daily.sql`, and this branch adds
  `0108_run_shares.sql`. Renumber this branch's migration to the next free one (`main` is up to 0116), and
  the four files that name it: `crates/server/src/db/migrate.rs`, `crates/server/tests/sql/run.sh`,
  `crates/server/tests/sql/62_run_shares.sql` and `crates/server/tests/store/migrations_pinned.rs`.
- **Another Vainglorious set:** `main` has a different held set, "Vainglorious" (#5865, #7381). It has 117
  cards with ids `vainglorious-NNN`, scripts in `crates/cards/src/scripts/vainglorious/`, notes in
  `JackiOh_Vainglorious_Cards.md` and a plan in `docs/vainglorious-set.md`. The ids don't collide with
  `vainglorioussovereigns-…`, but the set table, the census order, `long-texts.json`'s catalog order and
  every list of sets will conflict.
- **Core #65 was renamed:** it is now Anguish Amulet on `main` (Masochism Mask on this branch). The artifact
  Masked (`a12_2_masked.rs`, R6063407) summons Core #65 by id, so it still works, but its text, comments and
  ruling name the old card.
- **The run crate moved on:** `main`'s `crates/run/src/` now has `assault.json`, `assault/`,
  `invariants.rs` and new map and walk tests, so Part 6's changes to the run crate need porting.
- **Expect** shared surfaces to conflict: `state.rs`, `effects/mod.rs`, the generated wire types, comment
  density ceilings, and the server constants count in `crates/server/tests/export_config.rs`.
- **Before it ships:** the set ships as `tier:major`, so a separate session runs `REVIEW.md` first
  (CLAUDE.md rule 8).

## Picking it up on another computer

```bash
git fetch origin claude/optimistic-galileo-53s12k
```

```bash
git checkout claude/optimistic-galileo-53s12k
```

```bash
cargo build --release -p jackioh-tools
```

The checks that cover this work:

```bash
cargo jackioh spec check
```

```bash
cargo jackioh catalog check
```

```bash
cargo jackioh patches check
```

```bash
cargo test -p jackioh-engine --features testkit --test 'rules*' r6063
```

```bash
cargo test -p jackioh-run -p jackioh-shared
```

```bash
cargo test -p jackioh-tools --test acceptance
```

```bash
cargo jackioh fuzz --handicap --seeds 50
```

To run CI on the branch without the pull request:

```bash
gh api -X POST repos/Jlore-Studios/JackiOh/actions/workflows/ci.yml/dispatches -f ref=claude/optimistic-galileo-53s12k
```

## Things learned the hard way

- **`target/release/jackioh` checks the checkout it was built in.** `repo_root()` is fixed at compile time.
  A binary built in another worktree checks that worktree, not yours. Build it where you check.
- **A pull request that conflicts with its base runs no CI.** GitHub shows nothing pending. Look at the
  pull request's `mergeable` field.
- **A run that shows "Waiting" is held by the runner gate.** It starts on its own.
- **Disk:**
  - Each worktree's `target/` grows to 10–17 GB, and the cards crate's test build at opt-level 2 needs
    about 7 GB of memory.
  - Use `--config profile.test.package.jackioh-cards.opt-level=0 --config profile.test.package.jackioh-cards.debug=0`
    and `CARGO_BUILD_JOBS=2` or 3 on a small machine.
  - Delete `target/debug/incremental` when the disk fills.
- **Merges that reflow code can drop a line silently.** Merging `main` once lost the `+ 1` for
  `RUN_SHARE_FILE_BYTES_MAX` in the server constants count. The test caught it.
- **`spec/pending/6063.md` conflicts on every merge.** Keep its paragraphs in R-id order.
- **Changing the set's art needs a fragment.** A change under `apps/web/src/cards/`, such as the set's art,
  needs a pending fragment with `--visual` (R2529000). This branch's is
  `crates/cards/patches/pending/the-vainglorious-sovereigns-card-art-and-set-mark.json`.
