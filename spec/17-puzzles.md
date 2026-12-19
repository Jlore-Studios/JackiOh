## 17. Puzzles

Puzzles are a single-player mode of one-turn problems: a board is laid out mid-game, and the player has one turn to reach a goal on it (win this turn, clear the enemy's units, survive the enemy's reply, and so on). Every puzzle is one ordinary game of JackiOh's rules started from a laid-out position rather than from a deal, and a judge reads whether the turn played reached the goal. Its sub-modes, which later parts build on what is here, are the tiers' puzzles (Easy, Medium and Hard, each rated) and the Hall of Fame (tracker issue #8351).

No card and no game rule knows about a puzzle, as none knows about a dungeon run ([[§15]]): the engine builds a game from a position ([[R8352000]]), stops it where the puzzle ends ([[R8352001]]), plays the enemy's reply by a frozen policy ([[R8352002]]) and shows both players everything ([[R8352003]]); `crates/run`'s module `puzzle` holds the puzzle itself, its judge ([[R8352004]]) and its solver ([[§17.4]]), and `crates/run/README.md` is the contract. Nothing calls them outside tests and `cargo jackioh puzzle solve` until later parts.

Every number is a constant of `crates/run/src/config.rs`; a position's bounds and the policy's guard are the engine's, which that file names (`pub use`).

| Constant | What it holds | Where |
| --- | --- | --- |
| `PUZZLE_MANA_MAX` | The most mana a position's side holds, past `MAX_MANA` as temporary mana is: 10 (the engine's) | [[§17.1]], [[R8352000]] |
| `PUZZLE_HEALTH_MAX` | A position's highest hero health, the lowest being 1: 99 (the engine's) | [[§17.1]], [[R8352000]] |
| `PUZZLE_POLICY_MAX_ACTIONS` | The most actions policy v1 takes in the enemy's turn before it ends the turn: 40 (the engine's) | [[§17.3]], [[R8352002]] |
| `PUZZLE_LOG_MAX_ACTIONS` | The most actions a log the judge folds may hold, a strawman: 200 | [[§17.2]], [[R8352004]] |
| `SOLVER_NODES_EASY` | The nodes (`reduce` calls) the solver searches an Easy puzzle's turn with, a strawman: 20000 | [[§17.4]], [[R8353000]] |
| `SOLVER_NODES_MEDIUM` | A Medium puzzle's node budget, and a bare position's, a strawman: 100000 | [[§17.4]], [[R8353000]] |
| `SOLVER_NODES_HARD` | A Hard puzzle's node budget, a strawman: 500000 | [[§17.4]], [[R8353000]] |
| `SOLVER_NODES_EXTREME` | A Hall of Fame puzzle's node budget, a strawman: 2000000 | [[§17.4]], [[R8353000]] |
| `SOLVER_SOLUTION_CAP` | The distinct winning end states a report keeps: 4 | [[§17.4]], [[R8353001]] |
| `SOLVER_ORDER_SAMPLES` | The seeded reorderings of the winning line `orderShare` tries, a strawman: 32 | [[§17.4]], [[R8353003]] |
| `SOLVER_LANE_WORDS` | The words that make a card's text lane-aware, so no lanes merge while it can act | [[§17.4]], [[R8353001]] |
| `SOLVER_LANE_KEYWORDS` | The keywords that make a card lane-aware: Cleave, GIGA, Crater, Stack, Animated, Animated on your turn, Flexible, Flying, Ranged, Starship Piece, Starship, Lucky, Evolve | [[§17.4]], [[R8353001]] |

### 17.1 What a puzzle is

- **A position** ([[R8352000]]) is what the game is built from: each side's hand, field (each card's lane and row, position, damage, counters, Radiant face, stats override, face up, and whether it is summoning sick or has attacked; a field unit is ready unless its entry says otherwise), backrow, library in order (the next draw first), graveyard, exile, hero health and Armor, and the mana each side holds, up to `PUZZLE_MANA_MAX`, past `MAX_MANA` as temporary mana is; then the turn, the active player (the solver), the seed and the rng cursor. Cards are named by catalog id. The build starts in the main phase, skipping the mulligan and the opening start of turn: it draws nothing and fires no trigger.
- **A refused position.** The engine refuses, with a reason, a position holding a card the catalog it runs under does not know (a carried catalog's, [[R767000]]), a lane out of range or two cards in one zone, more than `HAND_CAP` cards in a hand, a hero's health outside 1 to `PUZZLE_HEALTH_MAX`, mana outside 0 to `PUZZLE_MANA_MAX`, negative Armor, or a turn before the first or at the turn cap ([[§2.5]]).
- **The puzzle game** ([[R8352001]]) is that game with `GameState.puzzle` set: its solver and its stop. The solver plays one turn as any game's turn is played and submits it by ending the turn. After its end-of-turn steps ([[§2.2]]) the game ends (`puzzle-submitted`, no winner) before the enemy's start of turn, unless it already ended; a Survive puzzle instead plays the enemy's turn ([[§17.3]]) and ends the game before the solver's next start of turn. A puzzle game takes no owed extra turn, never reads the turn cap, and keeps the automatic turn end ([[R82]]) off for both seats.
- **Nothing is hidden** ([[R8352003]]): in a puzzle game each seat's view shows the opponent's hand and face-down cards as their owner sees them, and both libraries in order. The rules and the AI read what they always read, so the game plays as any game does.
- **A puzzle** holds its id, the catalog version it is built and judged under, the version of the generator that made it, its policy version ([[R8352002]]), its tier (Easy, Medium, Hard or Hall of Fame), its goal ([[§17.2]]), its position, its rating, and its known solution: the solver's log and the `hash_state` it reaches. The server never sends the solution to a client.

### 17.2 The goals

The judge ([[R8352004]]) builds the puzzle's game under its catalog version (the build's catalog for the build's own version, a carried one for an older, refused for any other, [[R767000]]), folds the log and reads the goal on the state it reaches. It folds only the solver's own moves (a play, an attack, a switch of position, an Activate, an answer, End Turn, a trade, a disenchant, a market buy or a concession), each one accepted, none after the game ended, and at most `PUZZLE_LOG_MAX_ACTIONS`; any other log is unsolved. Losing the solver's own hero fails every goal.

| Goal | Solved when |
| --- | --- |
| Lethal | The enemy hero dies on the solver's turn, the solver the winner by a hero's death; mid-turn counts, the log stopping there. |
| Win | The solver wins, by any means. |
| ClearBoard | After Submit, no unit stands in the enemy's unit row; the backrow is not counted. |
| ReachHealth n | After Submit, the solver's hero has at least n health. |
| Mirror | After Submit, the solver's unit row matches the enemy's lane by lane, at least one unit standing ([[R8352005]]). |
| Survive | The game ends after the enemy's turn ([[§17.3]]), or the solver wins first. |

### 17.3 Survive's enemy turn

In a Survive puzzle, once the solver's turn has ended, the enemy's turn starts as any turn does (its start-of-turn steps, its draw) and is played inside the same action by a frozen policy ([[R8352002]]). Policy v1:

- plays no card and Activates nothing;
- attacks with each Attack-Position unit that can attack, by lane from 1 to 5, at the solver's hero when the attack may name it, else at the Taunt unit in the lowest lane; a unit with neither does not attack, and one with attacks left attacks again before the next lane;
- answers a prompt that opens for it as an off-turn prompt is answered ([[R5710000]]), from the seed, while a prompt for the solver in that turn is off-turn and answered so too;
- ends its turn, at the latest after `PUZZLE_POLICY_MAX_ACTIONS` actions; a turn the rules end sooner, by a turn-ending rider ([[R456]]) or a frozen hero ([[R7767007]]), ends between two of its actions as any turn does.

Policy v1 never changes: a change is a new policy version beside it, so a published puzzle judges the same forever.

### 17.4 The solver

The solver (`puzzle::solve`, `puzzle::solve_puzzle`, [[R8353000]]) searches one turn of a puzzle position in full: from the built game, which hides nothing, it tries every move the solver may make that the judge folds ([[§17.2]]) but a concession, each answer to each prompt included, depth first in `legal_actions`' order. A line ends only at game over, which Submit reaches once the puzzle's stop has run (Survive's enemy turn included, [[§17.3]]); a prompt that parks the turn's end is answered in every way first. States reached twice are walked once: their transposition key is the whole state but its nonce history, since the rules read instance ids, the next id and sequence numbers. It takes nothing from the AI.

- **Solutions** ([[R8353001]]). Two winning end states are one solution when they match with their cards renamed in zone order and their counters of ids and sequences dropped; the rng cursor stays. Lanes merge, the lowest walked, where nothing reads them: a puzzle stopping at Submit, no zone-keyed record, no lane-aware card in play (by `SOLVER_LANE_WORDS` and `SOLVER_LANE_KEYWORDS`) and the two lanes alike with their neighbours on both rows and both backrows.
- **Finished or not** ([[R8353002]]). A search is unfinished when its node budget runs out, when a listing it walked was cut at a bound ([[R90]], `MAX_PROMPT_ANSWERS`), or when it met an open-ended prompt (a craft or a market). Only a finished search proves a count.
- **The report** ([[R8353003]]), `SolveReport`: finished or not and why, the budget and the nodes used, the searched tree's size (states, end states, the longest line), each goal family's best value over every end state (damage dealt to the enemy hero and whether it died, units left on each side, mirror distance, the solver's health at the stop, a win, the solver's hero lost), and for a goal the distinct winning end states up to `SOLVER_SOLUTION_CAP` with each one's family values, whether more exist, whether any winning line drew from the `Rng`, the first winning line in the walk's order and its `orderShare` (of `SOLVER_ORDER_SAMPLES` seeded reorderings of its moves, how many are legal and still win).
- **Budgets** are node counts, never a clock: `SOLVER_NODES_EASY`, `_MEDIUM`, `_HARD` and `_EXTREME` by the puzzle's tier, a Hall of Fame puzzle taking Extreme.
- `cargo jackioh puzzle solve <position-or-puzzle.json> [--goal …] [--budget …]` prints the report (`crates/tools/README.md`).
