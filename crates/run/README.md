# `jackioh-run`

The dungeon run (`docs/dungeon-run.md`): a seeded map of fights and tiles strung around plain games, as
the engine's `duos` wraps two of them. No card and no rule of a game knows about a run. The rules are
spec §15 (`spec/15-dungeon-run.md`) and, for the Infinite Assault, §16 (`spec/16-infinite-assault.md`).
This file is the contract other code relies on. When it or the plan (`docs/dungeon-run.md`,
`docs/infinite-assault.md`) disagrees with the spec, the spec wins and the doc is the bug; the plan stays
where the `DR` and `IA` section tags in the code come from.

It is pure (CLAUDE.md rule 4): it takes only `serde`, `serde_json`, the engine and, behind its `ts`
feature (off by default), `ts-rs`; its `clippy.toml` is the other pure crates' byte for byte, and every
random draw goes through the engine's `Rng`, rebuilt from the run's seed and cursor. Every number is a
constant in `src/config.rs` (rule 9), named by the plan's section that set it (the spec's §15 and §16
tables list each one, and `crates/scans/tests/acceptance.rs` holds the two in step).

## Entry points

| Function | Answers |
| --- | --- |
| `run_seed(source)`, `run_daily_seed(date, n)` | a seed of 6 capital letters: from any text (a number the client rolled), or the day's nth run, the same for everyone (DR2) |
| `run_check_setup(&RunSetup, &RunUnlocks, &RunContent)` | why a starting deck and its artifacts are refused, or `Ok` (DR3) |
| `run_slot_fill(&[String], level, &RunContent)` | R5737000: how many of the deck's cards fill each slot, from Common to Anything, as `run_check_setup` places them; a row over the level's count means the deck is refused for its slots |
| `run_create(&RunSetup, &RunUnlocks, &RunContent) -> Result<RunState, _>` | a run at its start: the setup checked, the map dealt from the seed |
| `run_reduce(&RunState, &RunContent, &RunAction) -> Result<RunState, _>` | the run after one action, or why it is refused, the state unchanged; a Buff of a card on an Immutable face (R9069000) and a relic level that would change nothing (R9179000) are refused here only |
| `run_fold(&RunFile, &RunContent)` | a run file replayed from its start: how a Campaign run is checked before it pays (DR1); every refusal is `run_reduce`'s but those of a Buff of an Immutable card (R9069000) and of a relic level that changes nothing (R9179000), which a log from before them may hold |
| `run_node`, `run_enemy` | the node stood on, and the enemy of the fight being played (what a fight's setup needs) |
| `run_next_cols(&RunState)` | the next row's nodes `Go` may step onto, by index: every node of the first row before the first step, then those the node stood on leads to (its `next`, R3583000) |
| `run_max_hp`, `run_curse_points`, `run_artifact_points` | the run's max HP (`RUN_MAX_HP` plus the wins', campfires' and events' bonus and the passives'), its curse points, an artifact's points |
| `run_score`, `run_score_terms`, `run_embers` | the score so far, its five sums before the percents (`RunScoreTerms`), and the Embers a score pays (DR9) |
| `run_placeholder_content()` | pseudo cards and temporary bosses, artifacts, blessings, events and curses (`src/placeholder.json`) until the designer's lists land |
| `run_catalog_content(&CardDefs)` | the content a run on the cards that ship deals from: every card a deck may hold (`deckable`), each with the faces the engine holds Immutable (`layers::immutable_face`, R9069000), the starting cards `RUN_STARTER_CARDS`, and the placeholder's enemies (their pseudo boss cards dropped), passives, events and curses (DR14) |
| `run_fight_setup(&RunState, &RunContent) -> Option<RunFightSetup>` | in `RunPhase::Fight`, the game to start: its seed (`"{run seed}-{row}-{col}"`), both decks, the human's marks (Radiant and buffed cards) and both handicaps, the human's with the run's HP and each Combat artifact held, once per level, the enemy's its tier's row (`RUN_ELITE_TIERS`' for an elite, else `RUN_TIERS`', its health among it, R3586001) and each curse taken (DR5, R2922001); `None` in any other phase or at a tier no table holds |
| `run_fight_report(&ReplayInput, PlayerId) -> Result<RunAction, _>` | the `RunAction::FightOver` a finished game sends for that seat, folded from its record: the win, the hero's final health, the damage dealt to the enemy's side, the healing on its own, its draws and the turns; a game with no result, one a Glitch voided among them (R4852000: the caller deals that fight again from the same setup), or a setup the engine refuses, is refused |
| `run_level_cost(level)` | the Embers from `level` to the next (`RUN_LEVEL_EMBERS`), `None` at the ladder's top |
| `run_constants()` | the numbers the screens show (the slot ladder, the starting deck's size, its artifacts' count and points, the tiers' points, the max HP a campfire adds, the cards a campfire removes, the named preset starting decks), so the client states none (rule 9) |
| `run_shop_prices(&RunState, &RunContent) -> RunShopPrices` | what a shop's services cost this run, the ones `apply` spends: the remove price after the shop discount, the Radiant and buff Tickets, each held relic's next level (`None` at `RUN_ARTIFACT_LEVEL_MAX`, or where it would change nothing, R9179000) and each stock item's Coins after the discount |
| `puzzle::judge(&Puzzle, &[Action]) -> Verdict` (R8352004) | whether a log solves a puzzle (§17), why, and the `hash_state` it reached: the puzzle's game built under its catalog version (R767000), the log folded strictly (the solver's own moves, each accepted, none after the end), the goal read on the final state (Mirror's fields, R8352005; Clear all's permanents, R9689001) |
| `puzzle::solve(&GamePosition, Option<Goal>, PuzzlePolicy, budget) -> Result<SolveReport, String>`, `puzzle::solve_puzzle(&Puzzle, budget)` (R8353000–R8353003) | one turn of a position searched in full (§17.4): every move the judge folds but a concession, depth first in `legal_actions`' order, each line to game over or Submit and none past the judge's `PUZZLE_LOG_MAX_ACTIONS` (R8354007), states met twice walked once (`transposition_key`); the report says whether it finished (no node budget spent, no listing cut at a bound, no craft or market prompt), each goal family's best value, and for a goal up to `SOLVER_SOLUTION_CAP` distinct winning end states (`end_state_key`, lanes merged where nothing reads them, play order no part of one, R8354006), whether more exist, whether a winning line drew from the `Rng`, the first winning line, its `orderShare` and the near misses (R9269001). A line ends where Submit would solve the puzzle, as the board does (R9269002). `solve_puzzle` runs under the puzzle's catalog version as the judge does; `budget_for(Tier)` names each tier's node budget. Budgets are node counts, never a clock |
| `puzzle::solve_bounded(&GamePosition, Goal, PuzzlePolicy, most, budget) -> Result<SolveReport, String>` (R8445000, R8445001) | `solve` for one goal of a plain position without the states that cannot reach it: the same winning end states, `best` and `tree` over what it walked, `ruledOut` what it left out; it stops at its first solution past `most` (`outnumbered`). Any other position is walked in full |
| `puzzle::generate(seed, Tier, GoalFamily, catalog_version) -> Result<Generated, Refused>` (R8354000, R8354001) | a puzzle generated as a pure function of its inputs and `PUZZLE_GENERATOR_VERSION` (§17.5): candidates dealt from one `Rng` stream and kept when their tier's checks pass and the judge solves their stored line. `puzzle/lab` deals Lethal, Clear board and Clear all at every tier (R9689000) and Win on Hard and Extreme (R9983015): its own small rules engine for `PUZZLE_LAB_CARDS`, held to `reduce` by `lab/tests.rs`, walks a whole turn, and a climb changes the board until its shortest answer is long, quiet and rare enough. Each deal has a theme its answer turns on and a shelf of cards of its own (`lab/theme.rs`, R9983013), and none is won by an undecided coin (R9983014). The other goals come from the pool `puzzle_pool` reads: Easy's dealt at random around cards that act on each other, Medium's and every other Win from plain cards around a plan that wastes nothing (R8445002, R8364006), each solved. No Unit they stand on the board has text that cannot do anything there (R9689004). `Generated` holds the puzzle with its solution, its `Proof` (the lab's `LabAnswer`, or the solve report and the rating features) and what the seed spent, `Refused` each dropped candidate's reason. `GoalFamily::of_tier` names a tier's goals: Hard and the Hall of Fame's candidates take `GoalFamily::LAB` alone. A seed's cost is capped in nodes (`GENERATOR_SEARCH_NODES`, `GENERATOR_MAX_NODES`, R8445003) or, in the lab, in positions (`LabProfile`): an Easy or Medium lab seed takes at most a few seconds, a Hard one about twenty and an Extreme one a minute or two |
| `puzzle::rate(&RatingFeatures, Tier) -> i32`, `puzzle::band(Tier)` (R8354002) | the rating: weighted features of the solve report, clamped into the tier's band. A lab puzzle's reads its answer instead (R9689000) |
| `puzzle::revalidate(&Puzzle, oldest_browser_version, release_order) -> ServeCheck` (R8354003) | the serve check (§17.6): the stored solution judged under the puzzle's catalog version; `Ok { final_hash }` (store it when it moved) or `Retired { reason, detail }`, `earlier_patch` for a version the server or the browser's module does not carry, `rules_changed` for a solution that no longer solves |
| `puzzle::puzzle_day_seed(date, Tier)`, `puzzle::puzzle_rush_seed(run, k)` (R8354004) | the day's puzzle seed of a tier (`puzzle-YYYY-MM-DD-<tier>`, a bad date refused as the Assault's) and a Puzzle Rush run's k-th seed |
| `battlegrounds::combat::run_combat(&CombatInput) -> Result<CombatResult, String>` | one Battlegrounds combat fought from two warbands and a seed: who won, the survivors with their wounds, the attacks made and the last board's `hash_state`. A card in `numbers` has those numbers in place of its printed ones all combat, a Reborn or a resummon included (R9251000), and a Unit's `tags` add to its card's. A Starship Piece that dies waits off the board, and its side's Starship launches when its last Unit is gone (R9253000). Each side casts its `opening` Spells before its start-of-turn text runs (R9254000). The input is never written; `Err` names a warband the board cannot hold. The same input gives the same result wherever the same build runs it |
| `battlegrounds::combat::replay_combat(&CombatInput, PlayerId) -> Result<CombatReplay, String>`, `watch_combat(&CombatInput, &mut dyn FnMut(&GameState))` | the same combat with one seat's `ReplayStep` a step (what the client's replay player steps through) and how many of its events are that step's own (`fresh`), or with each step's state |

## What the caller does

- **Puzzles.** The server keeps a `Puzzle`'s `solution` and never sends it: it serializes only when set,
  and the generated `Puzzle.ts` leaves it out. Nothing calls the judge, the solver, the generator or
  the serve check outside tests and `cargo jackioh puzzle solve` and `puzzle gen` yet (§17). Before serving a stored
  puzzle the server runs `revalidate` with the browser module's oldest version and `jackioh_cards::shipped_versions()`,
  and stores the hash an `Ok` returns.

- **Refusals.** A refusal is a sentence the Sandbox's screens show word for word, so it says "relic"
  where the code says artifact (`apps/web/WRITING.md`'s Plain table). A `Go` onto a node the one stood
  on does not lead to is refused with "no path leads there from here" (R3583000).
- **Content.** The caller passes a `RunContent`: the pool, the starting cards, the enemies, the passives,
  the events and the curses.
- **Unlocks.** The caller keeps `RunUnlocks` (the level, the extracted cards and artifacts, and in the
  Campaign the account's collection) and adds a finished run's `extracted_cards` and
  `extracted_artifacts` to it, and its `run_embers(run_score(…))`.
- **Fights.** In `RunPhase::Fight` the caller starts the game from `run_fight_setup` (the human P1, the
  enemy P2), plays it against `run_enemy`, and sends the `RunAction::FightOver` that `run_fight_report`
  folds from the finished game: the hero's health at the end and what the score reads (damage dealt,
  healing done, cards drawn, turns). A won fight adds `RUN_WIN_MAX_HP` to the max and refills HP to it;
  a lost one drops HP to zero and ends the run. A fight a Glitch voided never happened (R679): it reports
  nothing, the run stays on it with its HP, and the caller deals it again from the same `run_fight_setup`
  (R4852000).

## What it does not do yet

A ghost's deck is random until snapshots exist (M7),
and the extended campaign is not built (M8). The starting cards, the enemies, the artifacts, the
blessings, the events and the curses are placeholders until the designer's lists land (M9). CI holds the
generated `Run*.ts` to the Rust: `jackioh-wasm-core`'s dev-dependencies turn on `ts`, so the `tools, wasm`
group's `cargo test --workspace` writes them and `ci.yml`'s V20 step fails on a diff (#4426).

## Tests

`src/tests.rs`, on the placeholder content: seeds, the map's acts and lone bosses, a step onto a node
the one stood on does not lead to refused and a log holding one that does not fold (R3583000), enemy
decks, the starting deck's slots, ownership and artifact points, a whole run played out and its file folded back, extraction,
packs, campfires, shops, the score and the placeholders' fight effects. `src/fight_tests.rs`, on the
real catalog (`jackioh-cards`, a dev-dependency): the catalog's content, the starting cards, a fight's
setup and seed, the curses and Combat artifacts in it (R2922001), a scripted game's report and the
levels' costs (DR14's B5 to B11). `src/map_tests.rs` deals `MAP_SEEDS` maps on each content and checks each as a
graph: its shape, its edges (none crossing, none wider than a column but a boss's fans), its reach (no
orphan, no dead end) and every route's fights and tiles, by dynamic programming over the whole graph
(R3583000, R3583001). `src/walk_tests.rs` walks whole seeded runs on both contents,
checking bounds, fight setups, each won route's fights and replay. `src/map_fuzz_tests.rs` walks
random-policy map-only runs with stubbed fight reports, firing one illegal action per step and
checking each refusal leaves the state untouched, each acceptance keeps the bounds and each log
replays. `cargo jackioh run-sim` (#3065) plays whole runs' fights to
the end with the AI. The `ts` feature writes the public types to
`apps/web/src/wire/generated/`, which `apps/web/src/wire/run.ts` re-exports as `@jackioh/run`; commit
any diff. `cargo test --workspace` writes them too (`jackioh-wasm-core`'s dev-dependencies turn the feature on),
so a stale file fails CI.

```
cargo test -p jackioh-run
cargo test -p jackioh-run --features ts
cargo clippy -p jackioh-run --all-targets -- -D warnings
```

## The Infinite Assault

The Infinite Assault (`docs/infinite-assault.md` IA0 to IA6, module `src/assault/`; its rules are spec §16): a weekly
20-level gauntlet beside the dungeon run, sharing its seeds, its `Rng` use and its fight report.
Every week deals 20 levels, Commanders on 5, 10, 15 and 20, each one game against the AI. The week turns
on Monday, and its Monday is the date everything is dealt for (R9498000).

| Function | Answers |
| --- | --- |
| `assault_week_start(date)` | the Monday of `date`'s week, the date a caller deals today, or why the date is refused (IA1, R9498000) |
| `assault_day_seed(date)` | the date's seed (`assault-YYYY-MM-DD`), or why the date is refused; any date deals, none is rounded (IA1) |
| `assault_catalog_content(&CardDefs)` | the content the mode deals from: the set's cards by set and tag, with `src/assault.json`'s doctrines and Commanders (IA4) |
| `assault_placeholder_content(&CardDefs)` | the content dealt until the release, a test fixture since: legal decks from shipped cards standing in for each doctrine, with `assault.json`'s twelve stand-in Commanders (IA4) |
| `assault_day(date, &AssaultContent)` | the date's deal: its 20 levels, each with its enemy, doctrine, escalations, upgrades, slots, deck, marks and handicap (IA1, IA2, IA4) |
| `assault_create(&AssaultSetup, &AssaultRecord, &AssaultDay)` | an attempt at its start: the setup checked against the day and the record, or why it is refused (IA6) |
| `assault_reduce(&AssaultState, &AssaultDay, &AssaultAction)` | the attempt after one action, or why it is refused, the state unchanged (IA6) |
| `assault_record(&AssaultRecord, &AssaultState)` | the week's record folded with a finished or running attempt: attempts, best, checkpoints and the first repel (IA6) |
| `assault_fold(&AssaultFile, &AssaultDay)` | an attempt file replayed from its start, the error naming the first refused step (IA6) |
| `assault_fight_setup(&AssaultState, &AssaultDay)` | in `Fight`, the game to start: its seed (`{day seed}-L{level}-A{attempt}`), both decks, the human's `HUMAN_HANDICAP`, the level's handicap and marks, and `enemy_sets`, the Assault's set when every enemy card is its (R4595000, R4597001) (IA6) |
| `assault_fight_report(&ReplayInput, PlayerId)` | the `AssaultAction::FightOver` a finished game sends for that seat, folded from its record: a draw at the turn cap is a loss (IA6, IA15); a fight a Glitch voided is refused and dealt again from the same setup (R4999000) |
| `assault_constants()` | the numbers the screens show (rule 9) |

What the caller does:

- **Content.** The browser deals from the catalog's content since the release (R4597000; the
  placeholder, `assault_placeholder_content`, before it): C1's set (`SetName::InfiniteAssault`), its
  `Commander` tag, and each doctrine by the tag its `assault.json` id names.
- **Records.** Start a week's first record as `AssaultRecord { date, ..Default::default() }`, with
  no attempts yet. Fold the state into the record after create and after each action, with
  `assault_record`. Keep the last `ASSAULT_HISTORY_WEEKS` records on the device.
- **Attempts.** An attempt starts at level 1 or at a checkpoint the record holds (6, 11 or 16),
  one higher than each beaten Commander. Its deck is chosen per attempt and kept for the whole
  attempt. Leave mid-fight keeps the fight, as a dungeon fight does.
- **Fights.** In `Fight` the caller starts the game from `assault_fight_setup` (the human P1, the
  enemy P2, the enemy marks as P2's), plays it, and sends the `AssaultAction::FightOver` that
  `assault_fight_report` folds from the finished game. A fight a Glitch voided never happened (R679):
  it reports nothing, the attempt stays in its fight, and the caller deals it again from the same
  assault_fight_setup (R4999000).
- **Files.** Keep the `AssaultFile` with the catalog version the caller folds under, as a dungeon
  run's file does: nothing here reads it.

**Live since the release (R4597001, spec §16.9).** `assault_fight_setup` fills
`AssaultFightSetup.enemy_sets` with `ASSAULT_SET` when every card of the level's enemy deck is of that
set (R4595000), so the enemy's seat names the set and may hold its cards. `createGame`'s setup check
refuses the same deck when the seat names no set, since the set is single-player.
`r4597001_create_game_takes_every_level_of_a_year_on_the_catalog_content` (`src/assault/fight_tests.rs`)
proves both on `assault_catalog_content` for a year of days. A deck of the placeholder's shipped
stand-ins names no set (`enemy_sets` is empty). Nothing of §16 is listed as unbuilt in §16.9; its Tuning
bullet (every constant a strawman, tuned against `cargo jackioh assault-sim`) is the open work.

The tests and the commands: `src/assault/tests.rs`, on synthetic content, holds the seed, the
determinism, the shape over a year of days, the escalation, the attempt and the fold
([[R4579000]], [[R4579001]], [[R4579002]]); `src/assault/fight_tests.rs`, on the real catalog,
holds the placeholder, the set read by name, every level of a year on `createGame`, every level
of a week folding back to its hash, and the draw reporting a loss ([[R4579001]], [[R4579002]]).

```
cargo test -p jackioh-run assault
cargo test -p jackioh-run --features ts
```

## Battlegrounds

An auto-battler for 2 to 8 seats (`docs/battlegrounds.md`, whose `BG` section tags the code cites; #9248), module
`src/battlegrounds/`: a shop of Units, tavern spells and backrow cards, then every warband fights by itself on the
real engine. The content is data under `src/battlegrounds/content/` (`units/<tribe>.json`, `spells.json`,
`backrow.json`, `heroes.json`, `augments.json`), each entry a catalog card with the mode's own tier, stats, text
and rules.

| Function | Answers |
| --- | --- |
| `bg_content() -> BgContent` | the content the mode deals from, parsed from the files above on each call: keep it |
| `bg_create(&BgSetup, &BgContent) -> Result<BgState, _>` | a lobby before its heroes: the seed, 2 to 8 seats, a bot's strength (1 to 5) in a seat a bot plays (BG7, BG13), whether that bot is marked as one (`says_bot`, R9258002), and the lobby's `pace` (R9258001) |
| `bg_step(&BgState, &BgContent, &BgEntry) -> Result<BgState, _>` | the lobby after a seat's action, the end of a phase or a seat that changes hands, or a sentence its player can read on why not, the state unchanged. An action names what it acts on (a card, an option, the round), so one that comes late or twice is refused; the end of a phase never is |
| `bg_fold(&BgFile, &BgContent)` | a lobby replayed from its setup and steps, the error naming the first step refused |
| `bg_knows(&BgState, &BgContent) -> bool` | whether this build still has every card, hero, augment, counted rule and bot strength a saved lobby holds: void the lobby on `false` |
| `bg_content_version(&BgContent)`, `bg_resumes(&BgState, saved, &BgContent) -> bool` | the content's fingerprint, saved with a lobby, and whether a lobby saved under `saved` may play on (R9256003): this build knows it all, and the content is the same or the lobby counts nothing |
| `bg_offer_stands(&BgContent, &[String]) -> bool` | whether an augment offer keeps its guards (BG8); a later round's may not (R9249008) |
| `bg_offer_of_tier(&BgState, &BgContent, &[String]) -> bool` | whether every option of an offer is of the round's tier, which always holds (R9249008) |
| `bg_all_ready(&BgState)` | whether everyone still playing is ready, so the host may end the phase early |
| `bg_shop_seconds(round, pace)` | how long the round's shop lasts at the lobby's `BgPace`, an augment round's extra time in it (BG2, R9258001) |
| `bg_view(&BgState, &BgContent, seat) -> BgView` | what one seat may see: its own whole, with prices, texts and legal targets, and of the others only what BG10 shows, until the game is over: then each seat's last warband and augments too (`finish`, R9261002) |
| `bg_watched(&BgState, seat, now, turn) -> Option<usize>` | the living seat a seat that is out watches: the one it watches `now` while that one lives, else the next living one, or the one before by its `turn`; `None` for a living seat or once the game is over (R9939000) |
| `bg_living(&BgState, from, turn) -> Option<usize>` | the same round of the living from any seat, for a friend who watches and has none (R9939001) |
| `BgFightView::of(&BgState, seat) -> Option<BgFightView>` | the fight `seat` is in, with its side and its foe: what a host sends that player, and nobody else. In `Combat`, `BgState.fights` holds them all, each with its damage and what that is made of (`BgDamageParts`, R9261001); one with `refused` was not playable and counts as a tie: log it, it is a fault of the content |
| `bg_record(&BgState, &BgContent, seat) -> Option<BgSeatRecord>` | what a placed seat leaves its host to keep: its place, the rounds its person took an action in, its last warband, and what it counts for each hero, card, augment and tribe (R9259001) |
| `bg_bot_action(&BgState, &BgContent, seat, strength) -> Option<BgAction>` | the next action of a bot of that strength (1 to 5) in a seat, always one `bg_step` takes, chosen from the seat's `bg_view` alone; `None` when it has nothing to do (BG11) |
| `bg_bot_step(&BgState, &BgContent) -> Option<BgStep>` | what a lobby does on its own next: a bot seat's action, else the phase's end once all are ready; `None` while a person is to act |
| `bg_puzzle_turn(&BgPuzzle, &[BgAction], &BgContent) -> Result<BgState, _>` | a puzzle's shop (§18.15) after a log of its solver's actions, for `bg_view` to show to seat 0; the empty log is the start, and the log less its last action is Undo. `Err` names a position the mode could not hold (R9971000), one that leaves something to luck or an illegal action (R9971001), or another version (R9971003) |
| `bg_puzzle_table(&BgPuzzle, &[BgAction], &BgContent) -> Result<BgPuzzleTable, _>` | what a puzzle's screen draws after a log (R9974000): the solver's view, the enemy's own side, and the shop the next Refresh shows, or none |
| `bg_puzzle_fight(&BgPuzzle, &[BgAction], seed, &BgContent) -> Result<BgState, _>` | the log submitted and the puzzle's fight of `seed` fought (R9974000), for `bg_view` and `BgFightView::of` to show to seat 0 with the mode's own damage. `Err` for a seed the puzzle does not list |
| `bg_puzzle_judge(&BgPuzzle, &[BgAction], &BgContent) -> Result<BgPuzzleVerdict, _>` | Submit: the log played, the shop closed and the fight fought over each of the puzzle's seeds (R9971002): whether every one met the goal, how many did, the seed of the first that did not, and that fight's `CombatInput` for `replay_combat`. `Err` as above is no verdict |
| `bg_puzzle_seeds(name)`, `bg_position_seeds(&BgPuzzlePosition)`, `bg_puzzle_version(&BgContent)` | what a new puzzle is written with: its `BG_PUZZLE_FIGHTS` seeds, which a generated one names by its position so that they never tell the generator's seed (R9973002), and this build's catalog and content version. A changed content retires every puzzle made before it: judge its solution again and stamp it anew |
| `bg_puzzle_solve(&BgPuzzle, &BgContent, BgSolveBudget) -> Result<BgSolveReport, _>` | the shortest answers to any puzzle the judge takes, or how many moves deep every line was tried without one and which budget ended it (R9972000) |
| `bg_puzzle_generate(seed, Tier, &BgContent) -> Result<BgGenerated, BgPuzzleRefused>` | a puzzle out of a lobby of bots (R9972001 to R9972003) with its rating, its answer, its lessons and why it is one. **Only `BgGenerated.puzzle` may reach a client**: the rest gives the answer away, so none of it has a TypeScript type or a `BgCall` |
| `bg_puzzle_told(&BgPuzzle, &[BgAction], &BgContent) -> Result<Vec<String>, _>` | a log in words, an action each |
| `bg_hall_of_fame(&BgContent) -> Vec<BgHallPuzzle>` | the twenty puzzles of Battlegrounds' Hall of Fame (R9975000) in order, from `puzzle/hall_of_fame.json`: each with its title, hint, idea, tier, rating, answer and the tempting line that misses. They carry this build's version and no other. **Only a title, a hint and `.puzzle` may reach a client**, the answer once it is solved. `puzzle/hall_tests.rs` solves each one: when a change to the cards breaks one, see which with `cargo jackioh puzzle bg-hall`, change its position, or find another puzzle on its idea, write its `solution` and `tempting` anew from `puzzle bg-solve`, and keep its id so that solves stay |
| `bg_call(BgCall, &BgContent) -> BgAnswer` | the functions above as one call and one answer, which the browser's module binds (`crates/wasm`); its `Bots` plays every bot up to the next thing a person or the host has to do |
| `bg_constants()` | the numbers the screens show (rule 9) |

- **The clock is the host's.** Nothing here reads one: when the time of a phase is up the host sends
  `BgStep::EndPhase`, which picks the first of anything left open. `EndPhase` out of the shop plays the fights, and
  out of combat lands their damage, so a client can show a fight before its result.
- **The salt.** Each `BgEntry` carries a `salt`, a new random string from the host for every entry, never one it used
  before nor one it shows: what the entry draws depends on it, so nothing a player has seen lets them work out what
  comes next. Save it in the log, which folds back only with it.
- **Saved lobbies.** A field `BgState` or a seat gains reads as its default from an older save.
- **Secrets.** `BgState` holds every hand, shop, Trap and the pool: send players `bg_view` and their own fight only, and one who is out those of the seat `bg_watched` names.
  A Trap a hero power armed unseen is hidden from its own player too, until its fight.
- **Equip** (R9252000). A hand card's `hosts` in the view are the Units it may join: play it onto one's lane, with no
  target. The host's `worn` names what it holds, `tribes` counts them and `grown` is what the shop raised (R9252001).
- **The pool.** Every copy of a Unit is in the pool or held by a seat, always (`testing::assert_whole`, after each
  step of every test).
- **A Starship in a combat** (R9253000) waits in `GameState.skirmish.starships` and launches before the next attack
  (`engine::skirmish::launch_waiting`): when its side has no Unit left, when a card there has
  `StaticFlags.launches_starship_at` pieces, or when a script asks (`effects::launch_waiting_starship`). A side may
  start with pieces in it: `Warband.starship`. Burn ticks after its side's turn (R9253001).
- **A perk** (R9255000) is what a hero power or an augment does inside a combat: `Warband.perks`, plain data a replay
  and a ghost carry. `combat/perks.rs` acts on them between the engine's steps, each spent once. What is only stats and
  keywords is a `combat` rule instead, applied to the warband as the shop closes.
- **Tribes** are asked through `rules::tribes_of`, never read off an entry: augments give some (R9255003).
- **Finds** (R9255004): `BgFind.to` says where the pick goes. The hand unless told otherwise; `Shop` gives what is
  passed over back to the shop, and `Cast` casts the pick at once.
- **A puzzle draws nothing in its shop** (R9971001): `Table.fixed` holds what its refreshes and fused copies' finds show, and `puzzle/luck.rs` refuses what would draw. It names every `BgEffect` and `BgTrigger`, so a new one says there whether it does.
- **An augment offer** is of the round's tier, always (`bg_offer_of_tier`). It holds three categories, never economy
  beside streak (`bg_offer_stands`), as long as the tier has something unseen to show that way (R9249008).
- **Adding an effect** is a variant of `BgEffect` (or `BgTrigger`, `BgPassive`) in `content.rs`, its arm in
  `Table::apply` (`rules.rs`) and its worth to a bot (`bot/worth.rs`, and `BG_BOT_TRIGGERS` for a trigger); `content_tests.rs` holds what an entry may say.

```
cargo test -p jackioh-run battlegrounds
cargo jackioh battlegrounds sim --games 200        # lobbies of bots, and how each hero, augment and Unit places
```
