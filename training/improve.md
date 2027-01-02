# Measuring a change to the AI

> This was the standing prompt of the improve lane, which #4701 removed with the other training lanes
> (`training/README.md`; the prompt is in git history). What is left is how a change to the AI in
> `crates/ai/` is measured and what it must leave alone: AI issues follow it, and
> `crates/ai/src/config.rs` records each knob's screen by it (A screen).

A change to the AI makes it stronger when it wins more than the AI without it on the same deals. SPEC
§9.9 and the doc comments of `crates/ai/src/` say how the AI plays.

## What a change to the AI leaves alone

- `crates/ai/src/shadow_ban.rs`: the sweep of record keeps the shadow ban (R1678000). Never add a card
  to `SHADOW_BAN`, and above all never one of an earlier set: the table holds only the sets that may
  hold bans (R732000, R1186000), and a test fails on any other. A change that plays a card badly is
  fixed in how the AI plays it, never by banning it.
- `AI_DECK_GATED_SETS` in `crates/ai/src/config.rs`: which sets the AI's decks are gated from is a
  person's call (R1390).
- `AI_BUDGET` and `AI_GATE_BUDGET`: the browser runs the AI at that budget under a time limit (SPEC
  §9.9), so a stronger AI spends the same budget better.
- The tests: keep `cargo test -p jackioh-ai` and `cargo clippy -p jackioh-ai --all-targets -- -D
  warnings` passing, and never weaken a test to make a change pass. The AI stays pure (CLAUDE.md rule
  4): no clock, no I/O, no randomness but the `Rng` it is handed.

## How you measure

Two fixed sets of deals measure a change, each deal played twice with the seats swapped: the
candidate on p1 in a deal's first game and on p2 in its second, with the same decks and shuffles.
That cancels most of the deal's luck, the first seat's edge and the god-hand alike, since a deal
that favors one seat gives each AI one game of it (R850000, R850001).

- **The dev set** is for screens: deals `improve-dev:1` to `:200`, the same in every screen,
  played by `cargo jackioh arena … --set improve-dev`.
- **The hold-out set** was the retired gate's own deals, `improve:<tree>:1` to `:200`, named for
  the committed AI's source tree (#4702 removed the gate). The arena still refuses a seed base
  that names it.

A change gets one kind of screen, the deal screen or the fork screen (or, for a change only the skill
miss reads, the skill screen, below), chosen before it runs and recorded with it: a change still gets one screen under R850001's rule against second reads. The
deal screen plays each deal twice, the candidate against the control, and reads whole games. The
fork screen (`--forks`) measures the change at the moves it changes: the trunk plays each dev-set
deal once with the control on both seats, and wherever the candidate would have made a different
move that position is played out several times both ways, both arms on with the control (R4397000).
A change that acts in one game in ten is buried under the other nine on the deal screen and reads
cleanly on the fork screen; a change that acts only in positions the control never reaches is
invisible to the fork screen and wants the deal screen.

When a change touches how one card plays and the dev-set screen reads few or no decided deals involving it, screen it with forced pairs instead of hundreds of random games the card may never appear in: `cargo jackioh stats --force <id>` on the branch and on the control over the same seeds, then `cargo jackioh stats compare`. Keep on the same edge rule as the deal screen, and never `stats-import` a forced run's file: it is not a sample of random deals. An inconclusive forced comparison neither keeps nor drops the change: play more games (`--games`) or let the card's scene tests settle it.

When the question is whether the AI is right to refuse a card, and forced pairs cannot deal the case (they deal no handicap and no Radiant face, so not a sweep's Hard tier), look at the refusals themselves before building a candidate: `cargo jackioh declined <id>` deals the sweep's pass-2 games again and, at each turn the card could be played and was not, replays the AI's line and the card's best line on the same fresh worlds (`training/history/screen-9816-airblast-drill.md` is one run). A position where the card's line is better in most worlds is a lead, a line the search missed, and one where no search kept a line of the card is a lead on the beam. Neither keeps a change: the scores are the AI's own evaluation, so they cannot show that evaluation wrong, and a candidate built on a lead still takes its screen.

A screen can also measure on one format's cards: `cargo jackioh arena … --format core --seed <base> --games N` deals each game's decks from that format's sets and files the format on each record, so a Core-only change is measured on Core games instead of on mixed games where it rarely appears. The dev set stays format-blind by design (`--format` is refused with `--set`), so a format screen uses `--games` seeds, costs its own compute, and its report names the seeds it played.

A change confined to the Duos co-op team (`crates/ai/src/duos.rs` and the Duos-only constants it reads) takes none of the screens above: it takes the Duos screen, below, as its one screen. A change confined to the Jlards mode (below) takes none of the screens above either: it takes the Jlards screen, below, as its one screen.

### A screen

1. Before you change anything, build a control from the committed tip, the AI without your change:
   `cargo build --release -p jackioh-tools && cp target/release/jackioh ~/control-jackioh`. Rebuild
   it each time you commit a change.
2. Make one change and screen it against the control, which measures the change and nothing else:

   ```sh
   cargo jackioh arena --a self --b bin:~/control-jackioh --set improve-dev
   ```

   It plays 400 games, 25 to 45 minutes on two cores. Each game prints a duel line; the tally that closes them gives the wins and `aShare` with
   its interval (`aLow`, `aHigh`), and the paired result: `deals`, and `edge`, the change's wins
   less the control's as a share of the games, with its 95% interval `edgeLow` to `edgeHigh`.
   It also gives `decided`, the deals the change actually decided split into `wonBoth` and
   `lostBoth`, and `diverged`, the deals the two agents played differently; a screen with fewer
   than `SCREEN_MIN_DECIDED` (20) decided deals prints `inconclusive: true` and says nothing
   (R4319000).
3. Keep the change only when `edgeLow` is above 0, and then commit it.
   Otherwise revert it. You may stop a screen early when it is plainly losing, never keep one early.
   A screen reading `inconclusive: true` neither keeps nor drops the change: the knob is settled
   by its scene tests, and its config comment records the screen as inconclusive with its decided
   count. On the fork screen (`--forks`, 200 trunk games) keep the change only when `forkEdgeLow`
   is above 0; it reads `inconclusive: true` below `SCREEN_MIN_DECIDED` (20) live forks, and a change
   whose gain compounds across moves reads low on it, never high (R4397000). Size one by #4448's:
   the screen of `AI_EVAL.turn_hook` played 200 trunk games and 155 forks in 3 h 7 min, and that of
   `AI_EVAL.activation` 200 and 205 in 4 h 0 min, each on a 4-core Intel Xeon at 2.30 GHz, about 12
   and 16 core-hours. Neither fits a bot's model call (150 minutes). A fully extended deal screen
   is the same multi-hour exposure, so pass `--save` at a path inside your worktree on either
   screen: each finished deal is appended to the file as soon as it is done, the harness carries
   the file into a continued run, and after a cut the same command plays only the deals still
   missing (R4607000). A rerun with different agents, flags or seeds is refused before a game
   plays; a finished save plays nothing and prints its tally again. The deal screen still files
   records as today (`--out` names the file); the fork screen ignores `--out`, its save file the
   record store. The first run of #4448's `turn_hook` screen died 3 hours in, when the idle cloud
   session it ran in was reclaimed. Record the tally in the knob's config comment as today, and
   delete the save file before finishing.
4. Decide a screen's size before you start it. 400 games is the floor; a change you expect to gain
   only a point or two needs more to show it (`--games 800` plays deals 1 to 400). Never extend a
   screen because it came close, never screen the same change again to get a better read, and never
   keep the best of several arms of a knob because it read best: each arm you keep needs its own
   `edgeLow` above 0.
   `--extend` is the one exception: decided in advance by the flag, it plays on in 100-deal batches
   to `SCREEN_MIN_DECIDED` decided deals or `SCREEN_MAX_GAMES`, reading the edge only at the end;
   the stop looks at how many deals were decided, never which way, so under a neutral change each
   decided deal is a fair coin however many there are. On the fork screen `--extend` plays on in
   100-deal batches to `SCREEN_MIN_DECIDED` live forks or `SCREEN_MAX_GAMES` games, reading the
   edge only at the end.
5. Record every screen (in the knob's config comment, and in the pull request) with its interval and its decided (`wonBoth`–`lostBoth`)
   and diverged counts, kept or reverted, for example `400 games on improve-dev, 214-186, edge
   +0.070 (+0.012 to +0.128), 12 decided (8–4), 40 diverged vs control 1a2b3c4: kept`. Record a fork
   screen with its kind and its forks, live forks and edge, for example `fork screen on
   improve-dev, 34 forks, 11 live, edge +0.062 (-0.104 to +0.229) vs control 1a2b3c4: reverted`.

`cargo jackioh trace` prints one game turn by turn when you need to see why the AI lost it; trace
the dev set's games, never the gate's.

### The skill screen

Every screen above plays at full skill, where the skill miss (R2214000) never runs: `plays_best`
returns before it draws. So a change that only the miss reads plays the same games on the deal screen
as the control does and measures nothing there. Such a change gets the skill screen instead, as its
one screen (R7673000):

- **Which changes.** A change confined to `crates/ai/src/skill.rs` or to the constants it reads that a
  full-skill decision never does: `AI_SKILL_MISS_TEMPERATURE`, `GREEDY_EVAL` and `GREEDY_MULLIGAN` (the
  last two are also the gates' frozen yardstick, SPEC §9.9, so moving one takes its own ruling first). A change that also
  touches anything full skill plays is two changes: split it and screen each part by its kind. The
  AI's helpers the miss shares with the search (`candidate_set`, `evaluate` and the rest) keep their
  usual screens, and `greedy_action` (`baselines.rs`) is out of reach: no arena seat plays it, only
  the gates' greedy matchup.
- **The command.** Build the control as in step 1, then:

  ```sh
  cargo jackioh arena --a self --b bin:~/control-jackioh --set improve-dev --a-skill 0.5 --b-skill 0.5
  ```

  Both seats play at 0.5, `BOT_STRENGTHS`' middle row, the same for every change so that no change
  picks the skill it reads best at; a half-skill candidate against a full-skill control, about 200
  Elo apart (`SKILL_ELO_TABLE`), would lose most deals whatever it changed. The `bin:` seat plays its own build's miss through the
  agent's `miss` op, so a control built before R7673000 has none and is refused: rebuild it.
- **The keep rule** is the deal screen's: keep the change only when `edgeLow` is above 0, read
  `inconclusive: true` below `SCREEN_MIN_DECIDED` (20) decided deals, decide the size and any
  `--extend` in advance, and never read it twice. `--forks` stays at full skill and cannot run it.
  Each duel line's `misses` counts both seats' missed decisions: a skill screen whose games read 0
  measured nothing, and prints `inconclusive: true` (as a short one does): it keeps or drops nothing.
- **Its size.** #7673's screen of `AI_SKILL_MISS_TEMPERATURE` at 3 played its 400 games in 43 minutes
  on a 4-core Intel Xeon (about 2.7 core-hours), with 17,172 missed decisions; it prints nothing until
  its tally, so run it in the background with `--out` outside the tree.
- **The record** goes in the knob's config comment and the pull request, for example `skill screen
  at 0.5 on improve-dev, 400 games, 202-198, edge +0.010 (-0.071 to +0.091), 68 decided (35–33),
  192 diverged vs control eafea15c8: reverted` (`AI_SKILL_MISS_TEMPERATURE`'s).

### The Duos screen

Every screen above plays 1v1 games, where a change confined to the Duos co-op team plays the same games on both builds and measures nothing. Such a change gets the Duos screen instead, as its one screen (R8199000):

- **Which changes.** A change confined to `crates/ai/src/duos.rs` or to the constants it reads that no 1v1 game plays: `DUOS_PASS_MAX_FOLLOWUPS`, `DUOS_PASS_MARGIN_PER_COST` and `DUOS_PASS_MIN_GAIN`. A change that also touches what a 1v1 game plays is two changes: split it and screen each part by its kind.
- **The command.** Build the control as in step 1, then play the same co-op deals on both builds and pair their outputs:

  ```sh
  cargo jackioh gate --duos --games 200 > before.jsonl   # the control build; ignore its exit code
  cargo jackioh gate --duos --games 200 > after.jsonl    # the candidate build; ignore its exit code
  cargo jackioh duos-compare --before before.jsonl --after after.jsonl
  ```

  Each `--games N` plays N games per matchup (random and greedy), so the default `--games 20` pairs only 40 deals: nearly always inconclusive, a smoke run, not a screen. Size the run in advance as a deal screen is sized (400 games is the floor there, 400 deals here at `--games 200`), and never extend it because the read came close, unless `--extend` was decided in advance. Both runs must use the same `--games`, since the seeds are the game numbers. `gate --duos` can exit 1 on a floor miss yet still print every line, so redirect stdout and ignore its exit code.
- **Resume and extend.** A Duos screen is the same multi-hour exposure as a deal screen, so pass `--save` at a path inside your worktree on both runs: each finished game is appended as soon as it is done, and after a cut the same command plays only the games still missing (R4607000). A rerun with other flags, or on a build whose AI plays otherwise, is refused; a finished save plays nothing and prints its games and reports again. Delete the save files before finishing.

  `--extend`, decided in advance, plays both builds on in batches of 100 games a matchup until `SCREEN_MIN_DECIDED` (20) deals are decided or `SCREEN_MAX_GAMES` (2,000) games are played on each (R4319000). A deal is decided between the two builds, so each run names the other's save file, and you run them in turn:

  ```sh
  for turn in $(seq 20); do
    ~/control-jackioh gate --duos --games 200 --save before.save --extend after.save > before.jsonl
    cargo jackioh gate --duos --games 200 --save after.save --extend before.save > after.jsonl
    [ -s before.jsonl ] && [ -s after.jsonl ] && break
  done
  cargo jackioh duos-compare --before before.jsonl --after after.jsonl
  ```

  A run that needs the other build's games first says so on stderr, exits 1 and prints no game, so neither file holds anything until the screen is over and the edge is read once. The control has to be a build with `--extend` too.
- **The keep rule** is the deal screen's: keep the change only when the low end of the edge interval is above 0, read `inconclusive` below `SCREEN_MIN_DECIDED` (20) decided deals, decide the size in advance, and never read it twice. The split names candidate-only and control-only wins, since each side plays a deal once instead of twice with the seats swapped; `diverged` counts the deals whose two lines differ in `won`, `drawn`, `reason` or `actions` (the game lines carry no hash, unlike the deal screen's).
- **The record** goes in the pull request, for example `duos screen on 400 deals (--games 200), edge +0.062 (-0.011 to +0.135), 41 decided (24–17), 133 diverged vs control 1a2b3c4: reverted`. Name the flags of a saved or extended run, for example `duos screen on 600 deals (--games 200 --save --extend), edge +0.007 (-0.008 to +0.021), 20 decided (12–8), 71 diverged vs control 1a2b3c4: reverted`.

### The Jlards screen

Every screen above plays duel games, where a change confined to the Jlards mode plays the same games on both builds and measures nothing. Such a change gets the Jlards screen instead, as its one screen (SPEC §19.7):

- **Which changes.** A change confined to `crates/ai/src/jlards.rs` (`decide_jlards_at`, `JlardsWeights`, `jlards_tier`, the AI-side `JLARDS_*` constants) or `crates/ai/src/jlards_play.rs` (`JlardsPolicy`), or to Jlards-mode card handling no duel deal reaches, which only runs when `state.jlards.is_some()` (SPEC §19.7). The engine's `JLARDS_*` numbers in `crates/engine/src/config.rs` are mode rules owned by the spec's §19 table, so changing one is a rules change with a ruling and engine tests, not a screen. A change that also touches what a duel game plays is two changes: split it and screen each part by its kind.
- **The matchup** has to read what the change moves and leave policy `a` games to gain. `random` leaves none: Hard wins nearly every game against it and Easy won 58 of 60, so a better build has almost nothing left to flip and reads `inconclusive`. `money` leaves room at every strength: Hard won 265 of 400 against it, Medium 33 of 60 and Easy 9 of 60 (under the mode's numbers since #10379).

  | The change | The run | Read by |
  |---|---|---|
  | A value of `JLARDS_WEIGHTS` | one build: `--a hard:<name>=<value> --b hard` | policy a's share |
  | `jlards.rs` code, `JLARDS_ROOT_BUYS`, `JLARDS_STEP_BUYS`, Hard's row of `jlards_tier` | both builds: `--a hard --b money` | `jlards-compare` |
  | `JLARDS_BUY_ERROR`, Medium's row | both builds: `--a medium --b money` | `jlards-compare` |
  | Easy's row | both builds: `--a easy --b money` | `jlards-compare` |

  `JLARDS_BUY_ERROR` is multiplied by the style's temperature, which is 0 at Hard and in `money` (`@quick`), so only Medium and Easy read it: a `--a hard` run of it plays the same games on both builds.
- **A weight's command.** The policy syntax sets weights (`JlardsWeights::with` has the names), so one build plays both arms head to head and nothing else differs between them:

  ```sh
  cargo jackioh jlards-sim --a hard:valor=60 --b hard --seed jlards --games 400
  ```

  Every game is a decision between the arms, so `jlards-compare` has no part in it. A code change put behind a new weight whose neutral value turns it off can be screened this way too, and that is the cleaner read.
- **A code change's command.** Build the control as in step 1 (one from before #10497 prints no `gameRows` and is refused), then play the same Jlards deals on both builds and pair their outputs:

  ```sh
  ~/control-jackioh jlards-sim --a hard --b money --seed jlards --games 400 --json > before.json   # the control build
  cargo jackioh jlards-sim --a hard --b money --seed jlards --games 400 --json > after.json        # the candidate build
  cargo jackioh jlards-compare --before before.json --after after.json
  ```

  Both runs must use the same `--seed`, `--from` and `--games`: game `n` is seed `S:n` with the same `seat_of_a` on both builds, so each game index is a paired deal. A refusal, panic or fallback exits 1 with the command that replays its game, so a run that exits 1 for one measured nothing: fix it and play both runs again. A run that exits 1 with `jlards-sim failed on time` played and printed every game, so its report still counts: compare it, and look into the slow Hard decision it names before the change ships (R10836000).
- **A one-card shop change's command.** Tuning what one card is worth buying, and when, gets the forced screen instead: the card's pile shows up in too few of 400 games to read. Name the card and both builds play only games whose shops hold it:

  ```sh
  ~/control-jackioh jlards-sim --a hard --b money --seed jlards --cards jlorejlards-009 --games 400 --json > before.json   # the control build
  cargo jackioh jlards-sim --a hard --b money --seed jlards --cards jlorejlards-009 --games 400 --json > after.json        # the candidate build
  cargo jackioh jlards-compare --before before.json --after after.json
  ```

  The run searches `--seed`'s `<seed>:<n>` shops for the named ids and plays the ones holding one, numbered from 0, so the same `--seed --cards --games` pairs game by game across builds like a code change's run. An id no searched shop holds exits 1 naming it before any game plays: check the id and play both runs again. So does a search that finds fewer holding shops than `--games` (it reads `CARD_SCAN_PER_GAME` shops a game asked for, at least `CARD_SCAN_MIN`), so a run that plays is the size asked for. The keep rule and the record are the code change's; name the card in the record, for example `jlards screen on 400 holding games (--a hard --b money --cards jlorejlards-009), edge +0.062 (+0.002 to +0.122), 151 decided (88–63), 290 diverged vs control 1a2b3c4: kept`. Size it like a code change's run, decided in advance and never extended because the read came close, unless `--extend` was decided in advance.
- **What moves with the build.** `money` is each build's own code, at the `@quick` budget and buying only Resources and Valor. A change to code both seats run moves the opponent too, which usually hides part of a gain but would show a false one if it only made `money` worse, so say in the record when the change reaches it. When a code change also moves weights, pin the opponent's at their old values on the candidate build (`--b money:<name>=<old>`). The `JLARDS_BUY_ERROR` and `jlards_tier` runs have no such drift: `money` reads neither.
- **What moved.** Each game of a `--json` run lists its decisions (R10634000). Notebook 03 (`analysis/README.md`) with `JACKIOH_JLARDS=before.json,after.json`, or one head-to-head file, shows the buys that moved most. It explains a read and decides nothing.
- **The keep rule.** Head to head, keep the value only when the interval of policy a's share (`policy a wins 55.0% ±4.9`) lies wholly above 50%. Across builds it is the deal screen's: keep the change only when the low end of the edge interval is above 0, and read `inconclusive` below `SCREEN_MIN_DECIDED` (20) decided games. Each game scores policy `a` (its win 1, a draw 0.5, anything else 0, an `unfinished` game 0 like a thrown Duos game); `diverged` counts the games whose two rows differ in `winner`, `reason` or `actions` (wall-clock fields stay out of the comparison), and 0 diverged means the matchup never read the change. Either way decide the size in advance and never read it twice. The rule keeps a change meant to play stronger; one meant to make Easy or Medium weaker is a choice of difficulty, which `jlards_gate`'s daily floors hold, not a screen.
- **Its size.** 400 games is the floor, as on the deal screen; never extend it because the read came close, unless `--extend` was decided in advance. The control's `--a hard --b money` run on `--seed jlards` won 265 of 400 (66.3% ±4.6), so 135 games are left for a better build to win; it took 6.3 minutes on 3 threads, and a head-to-head game of Hard takes about 4 seconds of a core. Screens run on demand, never per pull request, and the `jlards_gate` few-game tests are untouched.
- **Resume and extend.** `--save` and `--extend` work as on the Duos screen (R4607000, R4319000). `--save` at a path inside your worktree keeps each finished game, and the same command plays only the missing ones after a cut; other policies, seeds, joins, first games or card filters are refused before a game plays. `--extend`, for two builds and decided in advance, plays both on in 100-game batches until `SCREEN_MIN_DECIDED` (20) games are decided between them or `SCREEN_MAX_GAMES` (2,000) are played on each:

  ```sh
  for turn in $(seq 20); do
    ~/control-jackioh jlards-sim --a hard --b money --seed jlards --games 400 --save before.save --extend after.save --json > before.json
    cargo jackioh jlards-sim --a hard --b money --seed jlards --games 400 --save after.save --extend before.save --json > after.json
    [ -s before.json ] && [ -s after.json ] && break
  done
  cargo jackioh jlards-compare --before before.json --after after.json
  ```

  With `--cards` it takes one id, and the search has to find `SCREEN_MAX_GAMES` holding shops before a game plays. A head-to-head run decides every game, so it has nothing to extend. After a fault, delete both save files before you play the runs again, and delete them before finishing.
- **The record** goes in the knob's config comment and the pull request with its matchup, for example `jlards screen on 400 games (--a hard --b money), edge +0.062 (+0.002 to +0.122), 151 decided (88–63), 290 diverged vs control 1a2b3c4: kept`, or head to head `jlards screen on 400 games (--a hard:valor=60 --b hard), 51.2% ±4.9: reverted`. Name the flags of a saved or extended run, for example `jlards screen on 600 games (--a hard --b money --save --extend), edge +0.007 (-0.008 to +0.021), 20 decided (12–8), 71 diverged vs control 1a2b3c4: reverted`.

### How much a result says

The improve lane's history shows how much a series can mislead. Its sessions kept changes on 60-game
reads 1 to 2 standard deviations wide (`37-23` reads as anything from 49% to 73%), swept knobs and kept the best
arm on the seeds that measured it, and built stacks that read 40 to 68 of 100 on the gate's seeds and
about even (95-105, 101-99) when their pieces were re-screened at 200 games against a control.
Fresh-seed reads ran about 10 points above the gate's in every session from s40 to s48. A change
that wins by chance is reverted by the next fair measure. So:

- the retired gate's sequential test (R1679000) passed an equal successor about 5% of the time, a
  stack that truly won 52% about 60% of the time and one at 53% about nine times in ten, in about
  800 games;
- 400 paired games put a change's edge within about ±0.1 of its true value when a deal's two games
  fall independently, and closer when the deal's luck cancels, so a screen keeps a gain of a few
  points only when pairing has narrowed the interval, or on a larger screen decided in advance;
- **never fish for seeds.** Never screen a change again on new deals because the first read came
  close: the gate's deals came from the committed tree, so a change that did nothing drew new ones,
  and the lane's sessions learned that a second read on fresh seeds only measures luck.

Fewer, measured changes beat many lucky ones.

### Strength first

Change how the AI plays the tutorial's lessons only when one of their tests fails on your change
(Beyond the screen), and keep that fix to the lessons' games.

## Beyond the screen

A screen is not the only check a change to the AI must pass: CI runs every check on its pull request.
The checks an AI change can break are the tests outside `crates/ai` that play the shipping AI on fixed seeds:

- the tutorial's lessons (R293, `apps/web/src/tutorial/scripts/*.test.ts`). Each lesson is a game
  against this AI (the tutorial plays the AI every tier plays, R290), and it must still be won within
  its turns, reach every step its coach shows and bring up its mechanics;
- practice (`apps/web/src/practice/`, `apps/web/src/routes/practice*.test.tsx`), and e2e spec 13,
  whose Easy game must last four turns of a human who only ends them (CI runs it; you cannot).

A change that breaks one changes how the AI plays, not the test: keep each change to the cards and
situations it is for, and the lessons' games stay as they were. Run them before you commit a kept
change:

```sh
sh scripts/build-wasm.sh && pnpm --dir apps/web exec vitest run src/tutorial src/practice src/routes/practice
```
