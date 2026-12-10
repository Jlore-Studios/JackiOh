# Calibrating the ladder bots (R748000)

A ladder bot's rating starts at its strength's seed (`BOT_SEED_RATINGS`, `crates/shared/src/config.rs`,
read off the Elo column of `SKILL_ELO_TABLE`; R1454), and its own games move it from there (R610). This is how the five strengths are measured
against each other, how that measurement meets the skill curve the seeds are read from (R747000), and
how it is done again when the AI changes. Issue #748, part of #636; the ruling is
[R748000](../spec/rulings/R748000.md).

Two measurements stand behind the seeds, and they measure different things. The skill curve
(`SKILL_ELO_TABLE`, `crates/server/README.md`, "Skill to Elo") is the AI at the arena's budget playing
at each skill against the reference and against the random policy; each strength's seed is the curve's
reading at its skill, which `BOT_SEED_RATINGS` reads off the table in `const`, and a test
(`r747000_strength_seed_ratings_match_skill_curve`) holds each strength's seed to the curve at its skill.
The calibration here plays the five strengths as they are built, each with its own search budget,
softmax temperature, missed-lethal chance and skill, against one another, which is what the curve does
not measure. The seeds are the curve's until a person moves them on the calibration's evidence, and
then the calibration's rows are the curve's (below): `bot-calibrate --write` rewrites them in
`config.rs`, and `BOT_SEED_RATINGS` follows.

## The reference and the offsets

The strongest of the five strengths (`BOT_STRENGTHS`, the last: the largest budget, full skill, no
softmax temperature and no missed lethal) is the reference bot. The other four are measured as Elo
offsets from it.

```sh
cargo run --release -p jackioh-server -- bot-calibrate
```

plays every pair of strengths `BOT_CALIBRATION_GAMES_PER_PAIR` (100) games, ten pairs and 1000 games in
all, on every core the machine has. Each game is two strengths with All Random decks (R258), the
lower strength of the pair in the first seat in the odd games and the second in the even ones; each
seat plays as a ladder bot's seat does (`bots::seat`): the skill's roll first, on the seat's own
stream, then `decide_styled` at its strength on its node budget when the AI has the decision and the
skill miss (`skill_miss_action`, R2214000) when it does not, with no wall clock. A game is a function
of its seed (`bot-calibration:gen<generation>:<a>v<b>:<n>`, `--seed` changes it), so the same command
on the same commit plays the same games on any number of threads. A game that reaches no result in
`BOT_CALIBRATION_MAX_ACTIONS` moves, or in which one turn takes more than
`BOT_CALIBRATION_MAX_TURN_ACTIONS` (30) actions, is counted as unfinished and left out. The second
limit stands in for the acting clock a live turn has (R79): without it a game can loop for good (see
Results).

The fit is Bradley-Terry over all ten pairs at once, with one drawn game added to every pair (a draw is
half a win each): it ties a strength that loses every game to the reference to the strengths between,
and a pair that sweeps stays finite. The offsets come out in Elo points (`GLICKO_SCALE · ln(strength)`),
the reference at 0, each with its standard error. `--games` can change the 100 and never lower it under
`BOT_CALIBRATION_MIN_GAMES` (30).

## The anchor

The offsets say how far apart the strengths are, not where they stand among people. The anchor is the
rating the reference holds, and a seed is the anchor plus the strength's offset, rounded.

- **Provisional.** Until the reference has played people, the anchor is the seed of record,
  `SKILL_ELO_ANCHOR`: 1200, the value the strongest strength was given by hand, until generation 13's
  calibration moved it to 1832 (Results), and the one the skill curve is held at (R747000).
  `bot-calibrate` prints it as its anchor, shifted by the AI promotions since the seeds were measured
  (below).
- **Measured.** With `LADDER_BOTS=on` the reference plays rated games against people. Once it has
  `BOT_CALIBRATION_MIN_GAMES` of them, a person runs, against production's `DATABASE_URL`,

  ```sh
  cargo run --release -p jackioh-server -- bot-calibrate-live --since=<epoch ms of this generation's merge>
  ```

  which reads every rated game with a bot on one side that ended at or after `--since`
  (`ranked_bot_games_since`), keeps the reference's games against people, and prints the rating that
  matches its score against their ratings before each game, with its standard error. `--since` leaves
  out the games the bot played before the last promotion, on the AI it replaced. The next step is the command it
  prints: `bot-calibrate --anchor=<rating>`.

Nothing in a build can reach production, so the first calibration's anchor is the provisional one.

## The ceiling gate

A player rated above every bot in the pool is given none but a grinder: `choose_bot`
(`bots/fallback.rs`, R1453) answers no other bot when the player outrates every active bot, and the
ticket waits for a person instead. With a pool seeded from `BOT_SEED_RATINGS` the ceiling is the highest seed. Two tests hold it:
`r1453_above_the_strongest_bot_gets_none` and `r748000_the_strongest_seed_is_the_ceiling`
(`crates/server/tests/api/bots.rs`): a person one point above the highest seed gets no bot, and one
rated exactly at it gets the strongest. A grinder within `MAX_FAIR_GAP` is the one exception
(R1555000): while people outrank every bot, the top bots grind, and a player above every bot may
meet one of them. The live anchor reads each bot by the strength it holds now, so a grinder that
steps up into the reference brings its games from the strength below with it.

The ceiling is why the seeds matter at the top: a reference seeded too low sends the best players
to wait for people, one seeded too high lets a bot beat players who have outgrown it. Live ratings
(R610, Glicko-2) correct a bot that is off, since each game moves it; the ceiling reads those live
ratings, not the seeds.

## After an AI promotion

A promotion (R732001) replaces the AI the strengths run on, and with it what each strength is worth.
The offsets are measured again, and the anchor moves by what the new AI gained.

1. On the new `main`, run `cargo run --release -p jackioh-server -- bot-calibrate`. It reads
   `crates/ai/generation.json` for the generation it is playing, and `training/history/*.jsonl` for the
   promotions after `BOT_CALIBRATION_GENERATION`, and adds the Elo of each one's `vsParent` (wins out of
   games, a game not won counting as lost) to the reference's seed of record. If `bot-calibrate-live`
   has measured the anchor since, pass it as `--anchor=<rating>` instead.
2. Compare the printed seeds with the skill curve's (Results below shows how). Put the report into
   Results either way, and `BOT_CALIBRATION_GENERATION` at the printed generation when the seeds stay
   at the curve. To move them, run it again with `--write`, which rewrites
   `BOT_CALIBRATION_GENERATION`, `SKILL_ELO_ANCHOR` and the rows of `SKILL_ELO_TABLE` in
   `crates/shared/src/config.rs` (from the repository root; it refuses seeds that do not rise with the
   strengths), or paste the printed items over the three by hand. `BOT_SEED_RATINGS` is read off the
   table, so nothing else moves (the strengths' skills are the rows' skills, and the test that holds a
   strength's seed to the curve fails if they differ). Both measurements carry error, the curve's about 50 Elo (95%) for a run
   of 200 games near an even match and the calibration's the ± of its table, so a person judges
   whether a difference is the strengths' own budgets and temperatures or noise, and a longer run
   (`--games=300`) settles a doubt. A person or the night bot makes the pull request: the training
   lanes never edit `crates/server` (`training/README.md`), and a promotion does not wait for it. The arena's own protocol for the curve (`crates/server/README.md`, "Skill to Elo") is the
   other half of the same job after a new best AI; the two need not be run together.

Rejected: shifting the seeds automatically when the AI is built, or failing a test once the AI is newer
than `BOT_CALIBRATION_GENERATION`. The first would move seeds nobody had read, and the second would stop
every promotion on a number a lane cannot change.

The seeds are for new bots. A bot already in the pool keeps the rating it has earned, so a
re-calibration changes the ratings of the bots made after it, and the ceiling only as bots are replaced
and the live ratings follow the AI. They follow it without waiting for a calibration: a bot's first
rated game on a new AI generation widens its deviation, by `BOT_PROMOTION_DEVIATION_BOOST` per
promotion and capped at a new player's (R1560000), so its next rated games move its rating
to the new AI's strength.

## How calibration differs from live play

- **No deadline.** A live bot's search stops at `BOT_DECISION_DEADLINE_MS` or its acting clock's margin.
  Calibration counts nodes only, so a slow machine does not weaken the strongest strength. A live
  bot on a slow host plays a little below its strength.
- **No manner.** A live bot concedes, answers a draw offer, lets a turn run out and thinks for a
  person's time (R639000). A calibration game has none of them: no think time, no concession, no idle
  turn.
- **All Random decks.** Both seats get a deck dealt as All Random deals one (R258), passing no
  strength, so no card is weighted by its win rate. A live bot plays the decks the pool dealt it, many
  of them people's own lists, and the random ones lean on the cards that win in proportion to its
  strength (R1454, R750000), which a bot's rating takes in over its own games and a calibration does
  not.
- **AI against AI.** The offsets are measured between strengths of the same AI. A person is not another
  strength, and the gap a bigger search opens over a smaller one need not be the gap it opens over a
  person, so the offsets are a first estimate of the spread. A promotion's `vsParent` has the
  same fault: it is the new AI against the old one, at least 220 of 400 (improve) or 60 of 100
  (unban) to be promoted until #1679, and since then the wins out of the games its sequential test
  read (R1679000), which stops when the numbers look clear and so reads a passing candidate's rate a
  little high; and it overstates its gain against people. R610 corrects both in live play,
  and `bot-calibrate-live` replaces the anchor as soon as people have played the reference.

## Results

### Generation 14 (issue #5969)

Run on 2026-12-08 on `main` at `4d4783db29` (generation 14, `crates/ai/generation.json`), from the repo root, as

```sh
cargo build --release -p jackioh-server
target/release/jackioh-server bot-calibrate
```

(100 games per pair, the default seed `bot-calibration:gen14`), on a GitHub Actions runner, 4 threads,
in 1 hour 29 minutes (1:29:24 elapsed, against about 50 minutes for the 2026-10-28 run). No promotion
carries a `vsParent` after generation 13 (R4921000), so the anchor is the seed of record, 1832. The
report is the command's output, unedited but for its heading, one level down.

#### Ladder bot calibration (R748000)

Generation 14, seed `bot-calibration:gen14`, 100 games per pair, anchor 1832.0 (the seed of record 1832.0, no promotion since generation 13).

Wins, draws and losses are the lower strength's.

| Pair | Wins | Draws | Losses | Unfinished |
| --- | ---: | ---: | ---: | ---: |
| 0 v 1 | 44 | 0 | 56 | 0 |
| 0 v 2 | 28 | 0 | 72 | 0 |
| 0 v 3 | 18 | 0 | 82 | 0 |
| 0 v 4 | 15 | 0 | 85 | 0 |
| 1 v 2 | 39 | 0 | 61 | 0 |
| 1 v 3 | 27 | 0 | 73 | 0 |
| 1 v 4 | 14 | 0 | 85 | 1 |
| 2 v 3 | 31 | 0 | 67 | 2 |
| 2 v 4 | 27 | 0 | 73 | 0 |
| 3 v 4 | 28 | 0 | 71 | 1 |

| Strength | Offset | ± | Seed |
| --- | ---: | ---: | ---: |
| 0 | -345.6 | 20.3 | 1486.0 |
| 1 | -293.0 | 19.3 | 1539.0 |
| 2 | -205.2 | 18.7 | 1627.0 |
| 3 | -111.3 | 19.2 | 1721.0 |
| 4 (reference) | +0.0 | 0.0 | 1832.0 |

// jackioh-server bot-calibrate: paste over the items of these names, crates/shared/src/config.rs, or run again with --write (BOT_SEED_RATINGS follows from the table)
pub const BOT_CALIBRATION_GENERATION: i64 = 14;
pub const SKILL_ELO_ANCHOR: f64 = 1832.0;
pub const SKILL_ELO_TABLE: &[(f64, f64)] = &[
    (0.0, 1486.0),
    (0.25, 1539.0),
    (0.5, 1627.0),
    (0.75, 1721.0),
    (1.0, SKILL_ELO_ANCHOR),
];

#### The rule, fixed before the run

If any strength's printed seed differs from its current `SKILL_ELO_TABLE` row by more than twice that
strength's printed ±, the printed `BOT_CALIBRATION_GENERATION`, `SKILL_ELO_ANCHOR` and rows go over the
three items; otherwise the rows stay and only `BOT_CALIBRATION_GENERATION` becomes 14. No second run on
another seed.

| Strength | Current row | Printed seed | Difference | 2 × ± | Verdict |
| --- | ---: | ---: | ---: | --- | --- |
| 0 | 1517 | 1486.0 | 31.0 | 40.6 | kept |
| 1 | 1576 | 1539.0 | 37.0 | 38.6 | kept |
| 2 | 1666 | 1627.0 | 39.0 | 37.4 | moved |
| 3 | 1716 | 1721.0 | 5.0 | 38.4 | kept |
| 4 (reference) | 1832 | 1832.0 | 0.0 | 0.0 | reference |

#### Reading it

| Pair | Gap | ± from the printed ±'s alone | Gap in those |
| --- | ---: | ---: | ---: |
| 0 v 1 | 52.6 | 28.0 | 1.88 |
| 1 v 2 | 87.8 | 26.9 | 3.27 |
| 2 v 3 | 93.9 | 26.8 | 3.50 |
| 3 v 4 | 111.3 | 19.2 | 5.80 |

- **Every neighbouring pair stands apart.** Each gap is more than its error from the printed ±'s alone,
  1.88 at the closest (0 v 1) and 5.80 at the widest (3 v 4). The printed ±'s are each offset's own
  information alone and leave out how two offsets move together through the games they share; added in
  squares, as if the two were independent, they are the conservative read. Either way 0 v 1 is the closest
  pair, and its head-to-head (44 wins of 100 for strength 0) agrees with the fit.
- **The rows went in.** Strength 2's printed seed reads 39 below its row, past twice its ± of 37.4, so the
  printed `BOT_CALIBRATION_GENERATION` (14), `SKILL_ELO_ANCHOR` (1832.0, unchanged) and rows went over the
  three items in `crates/shared/src/config.rs`; `BOT_SEED_RATINGS` follows from the table. Strengths 0 and
  1 read 31 and 37 below their rows, inside twice their ±'s, and strength 3 reads 5 above its. The spread
  from the weakest to the reference is 346.0, against 314.8 on 2026-10-28. Only new bots take the seeds: a
  bot already in the pool keeps its rating and its own games move it (R610).
- **Unfinished games.** 4 of 1000 were unfinished, against 15 on 2026-10-28. One each falls in 1 v 4 and
  3 v 4, and two in 2 v 3.
- **The printed seeds against the current rows.** Three of the four weaker strengths read below their rows
  and strength 3 reads 5 above its; only strength 2's difference clears twice its ±.
- **What it does not tell.** The offsets are measured between strengths of the same AI, and a promotion's
  `vsParent` overstates its gain against people (How calibration differs from live play). What moved the
  strengths unevenly since 2026-10-28 is the new AI itself: generation 14 retired the learned evaluation
  (R4159000), Felinors vs Humans joined the AI's decks (R5223002), and the evaluation changes R5413000,
  R5436000, R5455000, R5460000, R5678000 and R5745000 landed.
- **Stinkyscape++ was already in this run's games, and lifting its gate calls for no new run.** Calibration
  deals every game through `deal_random_deck` (`crates/server/src/actor/engine.rs`), whose All Random deal
  passes an empty `gated_sets` and an empty `banned` list (R258): it draws from every shipped set, with no
  gate and no shadow ban. The AI's own deck gate (`AI_DECK_GATED_SETS`, R5677000) never applied to it, so
  this run's games dealt Stinkyscape++ while that gate still held it. The gate has since gone (#5976);
  that changed nothing calibration deals, so this run's rows stand and no later run is owed for it.
- **`bot-calibrate-live` is still not run, and stays a person's step.**

### The skill miss (issue #2214)

Run on 2026-10-28 on `main` at `eba63924d` (generation 13) with R2214000's skill miss in place of the
random policy, from the repo root, as

```sh
cargo build --release -p jackioh-server
target/release/jackioh-server bot-calibrate
```

(the same command as `cargo run --release -p jackioh-server -- bot-calibrate`; 100 games per pair, the
default), on 4 threads, in about 50 minutes. No promotion has landed since generation 13, so the anchor
is the seed of record, 1832. The report is the command's output, unedited but for its heading, one level
down.

#### Ladder bot calibration (R748000)

Generation 13, seed `bot-calibration:gen13`, 100 games per pair, anchor 1832.0 (the seed of record 1832.0, no promotion since generation 13).

Wins, draws and losses are the lower strength's.

| Pair | Wins | Draws | Losses | Unfinished |
| --- | ---: | ---: | ---: | ---: |
| 0 v 1 | 43 | 0 | 56 | 1 |
| 0 v 2 | 28 | 0 | 72 | 0 |
| 0 v 3 | 24 | 0 | 75 | 1 |
| 0 v 4 | 13 | 0 | 87 | 0 |
| 1 v 2 | 37 | 0 | 61 | 2 |
| 1 v 3 | 35 | 0 | 65 | 0 |
| 1 v 4 | 15 | 0 | 82 | 3 |
| 2 v 3 | 41 | 0 | 57 | 2 |
| 2 v 4 | 26 | 0 | 70 | 4 |
| 3 v 4 | 37 | 0 | 61 | 2 |

| Strength | Offset | ± | Seed |
| --- | ---: | ---: | ---: |
| 0 | -314.8 | 19.9 | 1517.0 |
| 1 | -255.6 | 19.0 | 1576.0 |
| 2 | -166.4 | 18.5 | 1666.0 |
| 3 | -115.6 | 18.7 | 1716.0 |
| 4 (reference) | +0.0 | 0.0 | 1832.0 |

// jackioh-server bot-calibrate: paste over the rows of these names, crates/shared/src/config.rs
pub const BOT_SEED_RATINGS: [f64; 5] = [1517.0, 1576.0, 1666.0, 1716.0, 1832.0];
pub const BOT_CALIBRATION_GENERATION: i64 = 13;

#### Reading it

| Pair | Gap | ± of the gap | Gap in its ±'s | ± from the printed ±'s alone | Gap in those |
| --- | ---: | ---: | ---: | ---: | ---: |
| 0 v 1 | 59.2 | 24.1 | 2.46 | 27.5 | 2.15 |
| 1 v 2 | 89.2 | 23.5 | 3.79 | 26.5 | 3.36 |
| 2 v 3 | 50.8 | 23.3 | 2.18 | 26.3 | 1.93 |
| 3 v 4 | 115.6 | 24.8 | 4.66 | 18.7 | 6.18 |

- **Every neighbouring pair stands apart.** Each gap is more than twice its standard error. The
  error of a gap is the error of a difference of two offsets, which the fit's information matrix
  gives with the reference held at 0: the same Bradley-Terry fit, read off the tallies above. The
  printed ±'s are each offset's own information alone and leave out how two offsets move together
  through the games they share; added in squares, as if the two were independent, they put 2 v 3 at
  1.93 of them. Either way 2 v 3 is the closest pair, and its head-to-head (41 wins of 98 finished
  games for strength 2, -57 Elo) agrees with the fit. A `--games=300` run would cut every error by
  about √3.
- **The spread shrank, from 616.6 to 314.8.** A one-ply reading of the board plays far better than a
  uniform move: the weakest strength won 13 games of 100 against the reference, where it won 1 at
  generation 13, and the gaps between neighbours are 51 to 116 Elo where they were 141 to 168.
  #2214 asked for the strengths to stay at least as far apart as they were. No temperature does that
  and keeps a miss a beginner's move: the issue's plan measured the miss's mistakes at temperatures of
  3, 4, 6, 8 and 12, and at 6 it already ends a turn with a card it could play about half as often as
  the random policy (0.049 against 0.096). A wider spread needs a miss weaker than one-ply play.
- **The rows went in.** The printed row is over `BOT_SEED_RATINGS` and the same readings over
  `SKILL_ELO_TABLE`, so `r747000_strength_seed_ratings_match_skill_curve` holds them equal; the anchor
  and `BOT_CALIBRATION_GENERATION` are unchanged. Strength 0 now seeds at 1517, not 1216, which is 517
  above a new player's `RATING_START`; the fallback still gives a player below every bot the closest
  one (R1453). Only new bots take the seeds: a bot already in the pool keeps its rating and its own
  games move it (R610).
- **Unfinished games.** 15 of 1000 were unfinished, against 1 at generation 13. They fall mostly in the
  pairs with the reference (9 of the 15), one of whose seats never misses, rather than in strength 0's
  pairs (2), one of whose seats misses every decision. Stinkyscape's release (#2178) has shipped since
  generation 13's run.
- **The arena agrees on the order.** `cargo jackioh arena --a self --a-skill S --b self --games 100
  --seed "elo-2214/sS-vs-ref"`, in a release build, for each weaker skill, scored by step 2 of
  `crates/server/README.md`'s "Skill to Elo", reads:

  | Skill | Wins of 100 against the reference | Gap | ± | Calibration's offset |
  | --- | ---: | ---: | ---: | ---: |
  | 0 | 9 | -401.9 | 60.7 | -314.8 |
  | 0.25 | 26 | -181.7 | 39.6 | -255.6 |
  | 0.5 | 30 | -147.2 | 37.9 | -166.4 |
  | 0.75 | 38 | -85.0 | 35.8 | -115.6 |

  Each skill reads above the one before, and each reading is within two of its combined errors of the
  calibration's offset; the arena's reference is the AI at the arena's budget and the calibration
  plays the strengths' own budgets, so the two need not agree further. 100 games read to about ±70
  Elo (95%) near an even match and more for a lopsided one, so 0.25's reading 74 above the calibration
  is inside the noise. The rows pasted are the calibration's.
- **The miss's mistakes.** Over the turn starts of 20 seeded random games
  (`r2214000_a_strength_zero_miss_makes_far_fewer_beginners_mistakes_than_random`,
  `crates/shared/tests/bots_decide.rs`), the random policy ended the turn while a card could be played
  0.094 of the time (95 of 1008 picks) and the miss 0.019 (19), and made an attack the greedy baseline
  scores below standing still 0.066 of the time (20 of 302) and the miss 0.010 (3).

### Generation 13 (issue #1680)

Run on 2026-10-22 on `main` at `d6c10399a` (generation 13, the learned evaluation, #1477), from the repo root:

```sh
cargo run --release -p jackioh-server -- bot-calibrate
```

(100 games per pair, the default), on 4 threads, in about 23 minutes. `bot-calibrate-live` has
still not been run, so the anchor is the seed of record, 1200, shifted by the four promotions after
generation 9 in `training/history`: generations 10, 11 and 12 of the unban lane (72, 80 and 76 of
100) and 13 of the learn lane (220 of 400). The report is the command's output, unedited but for its
heading, one level down.

#### Ladder bot calibration (R748000)

Generation 13, seed `bot-calibration:gen13`, 100 games per pair, anchor 1832.4 (the seed of record 1200.0 +632.4 for the 4 promotion(s) of generations 10 to 13).

Wins, draws and losses are the lower strength's.

| Pair | Wins | Draws | Losses | Unfinished |
| --- | ---: | ---: | ---: | ---: |
| 0 v 1 | 29 | 1 | 70 | 0 |
| 0 v 2 | 12 | 0 | 87 | 1 |
| 0 v 3 | 6 | 0 | 94 | 0 |
| 0 v 4 | 1 | 0 | 99 | 0 |
| 1 v 2 | 27 | 0 | 73 | 0 |
| 1 v 3 | 16 | 0 | 84 | 0 |
| 1 v 4 | 9 | 0 | 91 | 0 |
| 2 v 3 | 28 | 0 | 72 | 0 |
| 2 v 4 | 12 | 1 | 87 | 0 |
| 3 v 4 | 32 | 0 | 68 | 0 |

| Strength | Offset | ± | Seed |
| --- | ---: | ---: | ---: |
| 0 | -616.6 | 27.3 | 1216.0 |
| 1 | -449.0 | 22.4 | 1383.0 |
| 2 | -296.4 | 21.3 | 1536.0 |
| 3 | -140.9 | 22.3 | 1692.0 |
| 4 (reference) | +0.0 | 0.0 | 1832.0 |

// jackioh-server bot-calibrate: paste over the rows of these names, crates/shared/src/config.rs
pub const BOT_SEED_RATINGS: [f64; 5] = [1216.0, 1383.0, 1536.0, 1692.0, 1832.0];
pub const BOT_CALIBRATION_GENERATION: i64 = 13;

### Reading generation 13 against the curve

| Strength | Curve | Calibration | Difference | Difference in its ±'s |
| --- | ---: | ---: | ---: | ---: |
| 0 (skill 0) | 570 | 1216 | +646 | 23.7 |
| 1 (skill 0.25) | 740 | 1383 | +643 | 28.7 |
| 2 (skill 0.5) | 900 | 1536 | +636 | 29.9 |
| 3 (skill 0.75) | 1080 | 1692 | +612 | 27.4 |
| 4 (skill 1) | 1200 | 1832 | +632 | |

- **The offsets agree with the curve.** Measured from the reference, the curve's rows stand 630, 460, 300
  and 120 below it, and the calibration's offsets are 616.6, 449.0, 296.4 and 140.9. Every strength is
  within one standard error of the curve's gap (13, 11, 4 and 21 Elo, against ±'s of 27.3, 22.4, 21.3 and
  22.3), and well within the curve's own 50 Elo error. One game of 1000 was unfinished.
- **The anchor moved 632.4 Elo.** Every seed is 612 to 646 above the curve, and the offsets agree with
  it, so the promotions' `vsParent` account for the difference. That is far past both measurements'
  error, so the seeds move: the printed row goes over `BOT_SEED_RATINGS` and the same readings over
  `SKILL_ELO_TABLE`, the reference's 1832 becomes `SKILL_ELO_ANCHOR`, and `BOT_CALIBRATION_GENERATION`
  becomes 13. No `--games=300` run was needed: more games narrow the ±'s, not a 612 Elo gap.
- **What it does not tell.** A promotion's `vsParent` overstates its gain against people (How
  calibration differs from live play). The random policy, strength 0, plays as it did at generation
  9, yet its seed is 646 above the curve's, since a seed is the anchor plus an offset and the anchor
  carries the promotions' `vsParent`. Only new bots start from these seeds. Bots already in the pool
  keep their ratings and re-settle on generation 13 through their own games (R1560000), and
  `bot-calibrate-live` replaces the anchor once the reference has played people.

### Generation 9 (issue #748)

Run on 2026-10-13 on `main` at `a4b29f814` (R747000's skills, R750000's decks and the gather lane in) with
the code of this change, from the repo root:

```sh
cargo run --release -p jackioh-server -- bot-calibrate --games=100
```

(the default, `BOT_CALIBRATION_GAMES_PER_PAIR`), on 4 threads, in about 14 minutes. The anchor is the
seed of record, 1200 (`SKILL_ELO_ANCHOR`): `bot-calibrate-live` has not been run, since production has no
rated games of the reference against people yet (it needs `LADDER_BOTS=on`). The report is the command's
output, unedited.

## Ladder bot calibration (R748000)

Generation 9, seed `bot-calibration:gen9`, 100 games per pair, anchor 1200.0 (the seed of record 1200.0, no promotion since generation 9).

Wins, draws and losses are the lower strength's.

| Pair | Wins | Draws | Losses | Unfinished |
| --- | ---: | ---: | ---: | ---: |
| 0 v 1 | 27 | 0 | 73 | 0 |
| 0 v 2 | 14 | 0 | 86 | 0 |
| 0 v 3 | 7 | 0 | 93 | 0 |
| 0 v 4 | 3 | 0 | 97 | 0 |
| 1 v 2 | 41 | 0 | 59 | 0 |
| 1 v 3 | 16 | 0 | 84 | 0 |
| 1 v 4 | 9 | 0 | 91 | 0 |
| 2 v 3 | 40 | 0 | 60 | 0 |
| 2 v 4 | 16 | 0 | 84 | 0 |
| 3 v 4 | 33 | 0 | 67 | 0 |

| Strength | Offset | ± | Seed |
| --- | ---: | ---: | ---: |
| 0 | -564.5 | 26.4 | 636.0 |
| 1 | -377.9 | 21.1 | 822.0 |
| 2 | -266.0 | 20.3 | 934.0 |
| 3 | -141.8 | 21.1 | 1058.0 |
| 4 (reference) | +0.0 | 0.0 | 1200.0 |

// jackioh-server bot-calibrate: paste over the rows of these names, crates/shared/src/config.rs
pub const BOT_SEED_RATINGS: [f64; 5] = [636.0, 822.0, 934.0, 1058.0, 1200.0];
pub const BOT_CALIBRATION_GENERATION: i64 = 9;

### Reading it against the curve

The seeds in `config.rs` are the skill curve's: 570, 740, 900, 1080 and 1200. Strength by strength, the
calibration reads:

| Strength | Curve | Calibration | Difference | Difference in its ±'s |
| --- | ---: | ---: | ---: | ---: |
| 0 (skill 0) | 570 | 636 | +66 | 2.5 |
| 1 (skill 0.25) | 740 | 822 | +82 | 3.9 |
| 2 (skill 0.5) | 900 | 934 | +34 | 1.7 |
| 3 (skill 0.75) | 1080 | 1058 | -22 | 1.0 |
| 4 (skill 1) | 1200 | 1200 | 0 | |

- **They agree on the order and the spread.** Every strength is below the next, from 636 to 1200 where
  the curve runs from 570 to 1200, and no pair of neighbours is closer than 100 Elo. The skills do most
  of the separating, as R747000 set them to (the earlier runs below, without a skill, spread the
  strengths far less). No game was unfinished.
- **The two weakest read higher than the curve.** Strengths 0 and 1 measure 66 and 82 above it, 2.5 and
  3.9 times the calibration's standard error. The curve's own error is about 50 Elo (95%) for a run of 200
  games near an even match and more for a lopsided one (`crates/server/README.md`, "Skill to Elo"), and
  the games differ: the curve is the AI at the arena's budget, the calibration plays the strengths'
  own budgets, with the reference at the largest one. Strength 0 is the random policy in both, and its
  three wins in 100 against the reference match the arena's 21 of 800; the added drawn game and its
  other pairs pull its offset up from the -604 those three wins alone read.
- **The seeds stay at the curve.** This change does not move them. The test that holds a strength's
  seed to the curve's reading (`r747000_strength_seed_ratings_match_skill_curve`) would fail on the
  printed row until `SKILL_ELO_TABLE` agrees, and R747000 measured and set that table; whether its two
  lowest rows move 66 and 82 Elo is a person's decision, taken with the games above and a longer run if
  wanted (`--games=300` cuts the errors to between 12 and 15). The ratings of the bots in the pool do not wait
  for it: R610 moves each bot's from the games it plays.

### Earlier runs, and the University loop

Before R747000 gave the strengths a skill, the same command on the same strengths, with the budgets,
temperatures and missed-lethal chances alone, read offsets of -126.1, -37.0, -16.9, -4.2 and 0 (100
games, seeds 1074, 1163, 1183, 1196 and 1200) and, in a first run of 40 games per pair, errors of about
28 Elo, wider than the gap between three of the strengths. Those numbers do not describe the strengths
as they are now and are not kept as results; they say that a search budget and a temperature alone
separate the strengths by little, which is why the skill exists.

The first attempt at 100 games hung. In game 66 of pair 0 v 1 a University (Meditative 97.6) Buffs
itself, which raises its own "Activate N" limit, so the AI can activate it for ever and every step costs
half as much again as the last. A live game ends such a turn with the acting clock (R79); a calibration
game has none, hence the turn limit above. That a card can do this is an engine and card design question
for a person: nothing here changes it.
