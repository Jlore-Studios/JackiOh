## 17. Puzzles

Puzzles are a single-player mode of one-turn problems: a board is laid out mid-game, and the player has one turn to reach a goal on it (win this turn, clear the enemy's units, survive the enemy's reply, and so on). Every puzzle is one ordinary game of JackiOh's rules started from a laid-out position rather than from a deal, and a judge reads whether the turn played reached the goal. Its sub-modes, which later parts build on what is here, are the tiers' puzzles (Easy, Medium and Hard, each rated) and the Hall of Fame (tracker issue #8351).

No card and no game rule knows about a puzzle, as none knows about a dungeon run ([[§15]]): the engine builds a game from a position ([[R8352000]]), stops it where the puzzle ends ([[R8352001]]), plays the enemy's reply by a frozen policy ([[R8352002]]) and shows both players everything ([[R8352003]]); `crates/run`'s module `puzzle` holds the puzzle itself, its judge ([[R8352004]]), its solver ([[§17.4]]), its generator and ratings ([[§17.5]]) and its serve check ([[§17.6]]), and `crates/run/README.md` is the contract. The practice machine plays a puzzle in the browser and asks the judge for its verdict ([[§17.7]]); `cargo jackioh puzzle solve` and `puzzle gen` run the solver and the generator. The server keeps a pool of generated puzzles, serves them, judges each attempt and keeps the puzzle ratings ([[§17.8]], [[§17.9]]), deals the Daily puzzle ([[§17.10]]), runs Puzzle Rush and its battles ([[§17.11]]), ranks its players ([[§17.13]]) and keeps the Hall of Fame's progress ([[§17.15]]).

Every number is a constant of `crates/run/src/config.rs`; a position's bounds and the policy's guard are the engine's, which that file names (`pub use`). The server's numbers for the pool, the attempts and the ratings are `crates/server/src/config.rs`'s, tabled in [[§17.8]], the Daily puzzle's in [[§17.10]] and Puzzle Rush's in [[§17.11]], with the simulated opponent's, which are `crates/shared/src/config.rs`'s.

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
| `SOLVER_NEAR_MISS` | How much health short a line may be and still be a near miss: 2 | [[§17.4]], [[R9269001]] |
| `SOLVER_NEAR_MISS_CAP` | The near misses a report counts up to: 99 | [[§17.4]], [[R9269001]] |
| `SOLVER_LANE_WORDS` | The words that make a card's text lane-aware, so no lanes merge while it can act: lane, adjacent, neighbo, beside, left, right, opposite, across, middle, random, zone | [[§17.4]], [[R8353001]] |
| `SOLVER_LANE_KEYWORDS` | The keywords that make a card lane-aware: Cleave, GIGA, Wide, Two-Man-L, Two-Man-R, Crater, Stack, Animated, Animated on your turn, Flexible, Flying, Ranged, Starship Piece, Starship, Lucky, Unlucky, Crit, Evolve | [[§17.4]], [[R8353001]], [[R10343020]], [[R10481000]] |
| `SOLVER_PLAIN_UNIT_KEYWORDS` | The keywords a plain Unit may hold, each one the bound reads: Taunt, Armor, Divine Shield, Lifesteal, Pierce, Rush, Charge, First Strike, Immune to Spells, Can't attack, Can't Defend, Cleave, Stack | [[§17.4]], [[R8445000]] |
| `SOLVER_PLAIN_ENEMY_KEYWORDS` | The keywords the enemy's plain Units may hold beside those: Frenzy | [[§17.4]], [[R8445000]] |
| `SOLVER_PLAIN_SPELL_KEYWORDS` | The keywords a plain Spell may hold: Pierce, Lifesteal | [[§17.4]], [[R8445000]] |
| `DEFENSE_ARMOR` | The Armor Defense Position adds ([[§4.1]]), as the bound reads it: 1 | [[§17.4]], [[R8445001]] |
| `PUZZLE_GENERATOR_VERSION` | The generator's version, on every puzzle it makes: 10 | [[§17.6]], [[R8354003]] |
| `PUZZLE_BOX_PERCENT_MEDIUM` | How many of a hundred Medium deals use a Puzzle Box card, a strawman: 10 | [[§17.5]], [[R8363005]] |
| `EASY_SOLUTION_CARDS` | The solution cards an Easy puzzle deals (hand cards and ready field units), fewest and most: 3 to 5 | [[§17.5]], [[R8354000]] |
| `MEDIUM_SOLUTION_CARDS` | A Medium puzzle's solution cards: 7 to 9 | [[§17.5]], [[R8354000]] |
| `EASY_LAB` | Easy's lab boards, strawmen: the fewest and most Units, Field Spells, hand and library cards, mana and hero health (`size`), the positions one walk holds and the walk that proves an answer (`states`, `proof`), what the answer must be at least (`target`, and `clear_all` for Clear all) and the positions one seed walks (`positions`) | [[§17.5]], [[R9689000]] |
| `MEDIUM_LAB` | Medium's, a strawman | [[§17.5]], [[R9689000]] |
| `HARD_LAB` | Hard's, a strawman | [[§17.5]], [[R9689000]] |
| `EXTREME_LAB` | The Extreme profile's, a strawman | [[§17.5]], [[R9689000]] |
| `EASY_DISTRACTORS` | An Easy puzzle's distractors, fewest and most: 0 to 1 | [[§17.5]], [[R8354000]] |
| `MEDIUM_DISTRACTORS` | A Medium puzzle's distractors: 2 to 3 | [[§17.5]], [[R8354000]] |
| `MEDIUM_ORDER_SHARE_MAX` | The most percent of `orderShare`'s reorderings of a Medium line that may still win, a strawman | [[§17.5]], [[R8354000]] |
| `EASY_GOAL_SLACK` | How far short of the optimum an Easy puzzle's number may be set, a strawman: 2 | [[§17.5]], [[R8354001]] |
| `MEDIUM_HAND_CARDS` | The most solution cards a Medium deal puts in the hand, the rest ready on the field, a strawman: 3 | [[§17.5]], [[R8354000]] |
| `EXTREME_TIER_WORD` | The Extreme profile's name in a seed: `extreme` | [[§17.5]], [[R8365000]] |
| `PUZZLE_HEAL_WORD` | The word that makes a card heal, one of which a Reach health deal deals first | [[§17.5]], [[R8354000]] |
| `PUZZLE_LAB_CARDS` | The 57 cards the lab deals from and plays: Units whose Death does something, Units with no text to act on, GIGA and Flying Units, Field Spells, Spells and four Terminus cards | [[§17.5]], [[R9689000]], [[R9983013]] |
| `PUZZLE_LAB_DEFENSE_ARMOR` | The Armor Defense Position adds ([[§4.1]]), as the lab counts it: 1 | [[§17.5]], [[R9689000]] |
| `PUZZLE_LAB_SCORE` | What a climb betters, strawmen: 100 a move, 60 a quiet move, 25 a halving, 30 a Death set off and 40 a card drawn, less 12 for each card on the table | [[§17.5]], [[R9689000]] |
| `PUZZLE_LAB_DEATH_PERCENT` | How many of a hundred of a lab deal's Units have a Death, a strawman: 65 | [[§17.5]], [[R9689000]] |
| `PUZZLE_LAB_RADIANT_PERCENT` | How many of a hundred of its cards on the board are Radiant, a strawman: 20 | [[§17.5]], [[R9689000]] |
| `PUZZLE_LAB_DAMAGED_PERCENT` | How many of a hundred of its Units start hurt, a strawman: 30 | [[§17.5]], [[R9689000]] |
| `PUZZLE_LAB_DRAW_PERCENT` | How many of a hundred of its changes and extra cards are about drawing, a strawman: 35 | [[§17.5]], [[R9689000]] |
| `PUZZLE_LAB_THEMES` | How often a lab deal is about each theme, weights, strawmen: Deaths 1, Lanes 3, Locks 5, Space 3, Terminus 4, Sky 2, Luck 3 | [[§17.5]], [[R9983013]] |
| `PUZZLE_LAB_SHELF` | How many cards of each part one deal draws from, strawmen: 5 Units with a Death, 4 with none, 2 Field Spells for either side and 2 for the solver's, 3 Spells and 2 of its theme's own | [[§17.5]], [[R9983013]] |
| `PUZZLE_LAB_DRAWS_PERCENT` | How many shelves of a hundred ask for a card that draws, a strawman: 70 | [[§17.5]], [[R9983013]] |
| `PUZZLE_LAB_STRONG` | The cards the climb makes the most of: War Drum, Corpse Recycler, Sheeople, Updraft and Book of Knowledge | [[§17.5]], [[R9983013]] |
| `PUZZLE_LAB_STRONG_PERCENT` | How many deals of a hundred may have each of them on the shelf, a strawman: 35 | [[§17.5]], [[R9983013]] |
| `PUZZLE_LAB_SHELVES` | How many shelves a seed's positions are for, a strawman: 4 | [[§17.5]], [[R9983013]] |
| `PUZZLE_LAB_HELD_PERCENT` | How many of a hundred of a theme's cards that could stand on the field start in the hand, a strawman: 50 | [[§17.5]], [[R9983013]] |
| `PUZZLE_LAB_LOCKS` | The zones Locked at the start of a deal about Locks, fewest and most, strawmen: 2 to 6 | [[§17.5]], [[R9983013]] |
| `PUZZLE_LAB_THEME_MANA` | The most mana of a deal about GIGA Units or a Terminus card, whose cards cost more, a strawman: 5 | [[§17.5]], [[R9983013]] |
| `PUZZLE_LAB_SHARE_MAX` | The most puzzles of a hundred one card may be in, over a sweep: 33 | [[§17.5]], [[R9983013]] |
| `PUZZLE_LAB_START` | The fewest moves the answer of a board dealt at random takes for the climb to begin on it, a strawman: 3 | [[§17.5]], [[R9689000]] |
| `PUZZLE_LAB_TWICE_PERCENT` | How many of a hundred steps of the climb change two things at once, a strawman: 35 | [[§17.5]], [[R9689000]] |
| `PUZZLE_LAB_STALE` | The changes in a row that better nothing before a climb ends, a strawman: 40 | [[§17.5]], [[R9689000]] |
| `PUZZLE_LAB_PLENTY` | The enemy hero's health where the goal does not ask for it: 99 | [[§17.5]], [[R9689000]] |
| `PUZZLE_POOL_EXCLUDED_WORDS` | Words that keep a card out of the pool: a craft or a market, which the solver cannot list, and "the AI plays", a search at every node of the solver's | [[§17.5]], [[R8354000]] |
| `PUZZLE_RNG_WORDS` | Words that keep a card out of an Easy or Medium deal: a random pick, a Discover, a shuffle, Tradable, Crit, a chance | [[§17.5]], [[R8354000]] |
| `PUZZLE_SYNERGY_VERBS` | The verbs two cards share to act on each other, for the dealer's weights | [[§17.5]], [[R8354000]] |
| `PUZZLE_DEAL_WEIGHT_BASE` | A pool card's weight in the dealer's pick, a strawman: 1 | [[§17.5]], [[R8354000]] |
| `PUZZLE_DEAL_WEIGHT_SHARED` | The weight each keyword, verb or tag shared with the dealt cards adds, a strawman: 3 | [[§17.5]], [[R8354000]] |
| `PUZZLE_FIELD_PERCENT` | The percent chance a solution Unit is dealt ready on the field, a strawman | [[§17.5]], [[R8354000]] |
| `PUZZLE_ENEMY_UNITS` | The enemy's units, fewest and most, a strawman: 1 to 3 | [[§17.5]], [[R8354000]] |
| `PUZZLE_SURVIVE_ENEMY_UNITS` | A Survive puzzle's enemy units, each one that may attack, a strawman: 3 to 5 | [[§17.5]], [[R8354000]] |
| `PUZZLE_ANSWERS` | Which enemy keyword answers a solution card's word (Taunt against Pierce, removal, Cleave and Collateral Damage; Divine Shield against pings) | [[§17.5]], [[R8354000]] |
| `PUZZLE_DRAW_WORD` | The word that makes a dealt card draw, so a library is dealt | [[§17.5]], [[R8354000]] |
| `PUZZLE_LIBRARY_CARDS` | The library dealt when a card in play draws, a strawman: 3 | [[§17.5]], [[R8354000]] |
| `PUZZLE_DEAL_TURN` | The turn a dealt position stands on, a strawman: 9 | [[§17.5]], [[R8354000]] |
| `PUZZLE_DEAL_HEALTH` | Each hero's health as dealt, before the goal sets a number, a strawman: 20 | [[§17.5]], [[R8354000]] |
| `PUZZLE_TIGHT_GROUPS` | The groups a tight deal's hits are split into, fewest and most: 3 and 4 | [[§17.5]], [[R8445002]] |
| `PUZZLE_TIGHT_TRIES` | The plans a tight candidate deals before it is dropped: 1000 | [[§17.5]], [[R8445002]] |
| `PUZZLE_TIGHT_SPARE_HEALTH` | How much sturdier than it must be a tight deal makes a Unit, less one: 4 | [[§17.5]], [[R8445002]] |
| `PUZZLE_TIGHT_DAMAGE` | The damage a Mirror deal starts a Unit with past the plan's, less one: 3 | [[§17.5]], [[R8445002]] |
| `PUZZLE_TIGHT_DRAINERS` | A Reach health deal's Units with Lifesteal, fewest and most: 1 and 2 | [[§17.5]], [[R8445002]] |
| `PUZZLE_TIGHT_DRAIN_ATTACK` | Their Attack, lowest and highest: 2 and 7 | [[§17.5]], [[R8445002]] |
| `GENERATOR_MAX_CANDIDATES` | The candidates one seed deals before it gives up, a strawman: 100 | [[§17.5]], [[R8354000]] |
| `GENERATOR_SEARCH_NODES` | The nodes one search of a candidate walks before the candidate is dropped, a strawman: 4000 | [[§17.5]], [[R8445003]] |
| `GENERATOR_MAX_NODES` | The nodes after which a seed deals no further candidate, a strawman: 60000 | [[§17.5]], [[R8445003]] |
| `GENERATOR_MIN_ACCEPT_RATE` | The fewest percent of the daily sweep's seeds each tier must turn into a puzzle, a strawman | [[§17.5]], [[R8354000]] |
| `PUZZLE_BAND_EASY` | Easy's rating band: 400 to 1000 | [[§17.5]], [[R8354002]] |
| `PUZZLE_BAND_MEDIUM` | Medium's rating band: 1000 to 1600 | [[§17.5]], [[R8354002]] |
| `PUZZLE_BAND_HARD` | Hard's rating band: 1600 to 2200 | [[§17.5]], [[R8354002]] |
| `PUZZLE_BAND_EXTREME` | An Extreme deal's rating band: 2200 to 3000 | [[§17.5]], [[R8365000]] |
| `PUZZLE_RATING_PER_ACTION` | Rating per action of the stored line, a strawman: 30 | [[§17.5]], [[R8354002]] |
| `PUZZLE_RATING_PER_TREE_DOUBLING` | Rating per doubling of the searched tree's states, a strawman: 25 | [[§17.5]], [[R8354002]] |
| `PUZZLE_RATING_PER_DISTRACTOR` | Rating per distractor, a strawman: 40 | [[§17.5]], [[R8354002]] |
| `PUZZLE_RATING_PER_LAB_MOVE` | Rating per move of a lab answer past its tier's fewest, a strawman: 60 | [[§17.5]], [[R9689000]] |
| `PUZZLE_RATING_PER_LAB_QUIET` | Rating per quiet move of one past them, a strawman: 40 | [[§17.5]], [[R9689000]] |
| `PUZZLE_RATING_PER_LAB_HALVING` | Rating per halving of the odds of finding one past them, a strawman: 15 | [[§17.5]], [[R9689000]] |
| `PUZZLE_RATING_PER_LAB_LINK` | Rating per Death one sets off past them, a strawman: 20 | [[§17.5]], [[R9689000]] |
| `PUZZLE_RATING_PER_ORDER_PERCENT` | Rating taken per percent of reorderings that still win, a strawman: 2 | [[§17.5]], [[R8354002]] |
| `PUZZLE_RATING_PER_EXTRA_SOLUTION` | Rating taken per winning end state past the first, a strawman: 50 | [[§17.5]], [[R8354002]] |
| `PUZZLE_DAY_SEED_PREFIX` | The prefix of a day's puzzle seed: `puzzle-` | [[§17.5]], [[R8354004]] |
| `PUZZLE_RUSH_SEED_PREFIX` | The prefix of a Puzzle Rush seed: `puzzle-rush-` | [[§17.5]], [[R8354004]] |

### 17.1 What a puzzle is

A puzzle of Battlegrounds, a shop turn and its fight, is [[§18.15]]'s and shares none of what follows but the server's ways of [[§17.8]] to [[§17.10]], over a pool, a Daily and a rating of its own ([[R9973000]], [[R9973002]]).

- **A position** ([[R8352000]]) is what the game is built from: each side's hand, field (each card's lane and row, position, damage, counters, Radiant face, stats override, face up, and whether it is summoning sick or has attacked; a field unit is ready unless its entry says otherwise), backrow, library in order (the next draw first), graveyard, exile, hero health and Armor, and the mana each side holds, up to `PUZZLE_MANA_MAX`, past `MAX_MANA` as temporary mana is, and the unit and backrow zones that start Locked ([[R9983000]]); then the turn, the active player (the solver), the seed and the rng cursor. Cards are named by catalog id. The build starts in the main phase, skipping the mulligan and the opening start of turn: it draws nothing and fires no trigger.
- **A refused position.** The engine refuses, with a reason, a position holding a card the catalog it runs under does not know (a carried catalog's, [[R767000]]), a lane out of range, a card's or a Lock's, or two cards in one zone, more than `HAND_CAP` cards in a hand, a hero's health outside 1 to `PUZZLE_HEALTH_MAX`, mana outside 0 to `PUZZLE_MANA_MAX`, negative Armor, or a turn before the first or at the turn cap ([[§2.5]]).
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
| ClearAll | After Submit, no permanent stands on the field: no Unit, Field Spell or Trap of either side's, the solver's own included ([[R9689001]]). |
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

The solver (`puzzle::solve`, `puzzle::solve_puzzle`, [[R8353000]]) searches one turn of a puzzle position in full: from the built game, which hides nothing, it tries every move the solver may make that the judge folds ([[§17.2]]) but a concession, each answer to each prompt included, depth first in `legal_actions`' order. A line toward a goal ends at the first state Submit solves, as the board does ([[R9269002]]), and any other line only at game over, which Submit reaches once the puzzle's stop has run (Survive's enemy turn included, [[§17.3]]); a prompt that parks the turn's end is answered in every way first. States reached twice are walked once: their transposition key is the whole state but its nonce history, since the rules read instance ids, the next id and sequence numbers. It takes nothing from the AI.

- **Solutions** ([[R8353001]]). Two winning end states are one solution when they match with their cards renamed in zone order and their counters of ids and sequences dropped; the rng cursor stays. A game that ended mid-action is read as settled: its undispatched events dropped and each card still resolving counted in its side's graveyard ([[R8354005]]), its queued triggers dropped and its standing win conditions read without their ids ([[R8365001]]). The order the turn was played in is no part of an end state: graveyards and exiles are sorted by what their cards are, and the records of the last spell, play and element, the field-exit sequences and the order of the turn's plays and attackers are dropped or sorted ([[R8354006]]). Lanes merge, the lowest walked, where nothing reads them: a puzzle stopping at Submit, no zone-keyed record, no lane-aware card in play (by `SOLVER_LANE_WORDS` and `SOLVER_LANE_KEYWORDS`) and the two lanes alike with their neighbours on both rows and both backrows.
- **Finished or not** ([[R8353002]]). A search is unfinished when its node budget runs out, when a listing it walked was cut at a bound ([[R90]], `MAX_PROMPT_ANSWERS`), when a line reached the judge's `PUZZLE_LOG_MAX_ACTIONS` with the game still running, which it cuts there ([[R8354007]]), or when it met an open-ended prompt (a craft or a market). Only a finished search proves a count.
- **The report** ([[R8353003]]), `SolveReport`: finished or not and why, the budget and the nodes used, the searched tree's size (states, end states, the longest line), each goal family's best value over every end state (damage dealt to the enemy hero and whether it died, units left on each side, mirror distance, the solver's health at the stop, a win, the solver's hero lost), and for a goal the distinct winning end states up to `SOLVER_SOLUTION_CAP` with each one's family values, whether more exist, whether any winning line drew from the `Rng`, the first winning line in the walk's order, its `orderShare` (of `SOLVER_ORDER_SAMPLES` seeded reorderings of its moves, how many are legal and still win) and the near misses, the end states one step short ([[R9269001]]).
- **The bounded search** ([[R8445001]], `puzzle::solve_bounded`) finds the same winning end states of a plain position ([[R8445000]]: bare Units and one-sentence Spells, whose whole effect is a few numbers) while walking no state that cannot reach the goal. A bound that only errs toward reach reads each state's hits, heals and changes left; a move ruled out stays ruled out after a move apart from it; states that differ only in play order are one. Its best values and tree cover what it walked. The generator uses it for the goals the lab does not deal; `solve` still walks everything.
- **The lab** ([[R9689000]], [[§17.5]]) is the search behind Lethal, Clear board, Clear all and Hard's Win: its own small rules engine for `PUZZLE_LAB_CARDS`, held to `reduce` by a test, walks a whole turn a thousand times faster than the solver does. It plays lanes, Locks, GIGA and Flying Units, and a coin that a card decides; one nothing decides it tries both ways ([[R9983014]]).
- **Budgets** are node counts, never a clock: `SOLVER_NODES_EASY`, `_MEDIUM`, `_HARD` and `_EXTREME` by the puzzle's tier, a Hall of Fame puzzle taking Extreme.
- `cargo jackioh puzzle solve <position-or-puzzle.json> [--goal …] [--budget …]` prints the report (`crates/tools/README.md`).

### 17.5 The generator and the ratings

The generator (`puzzle::generate`, [[R8354000]]) makes a puzzle as a pure function of its seed, tier, goal family, catalog version and `PUZZLE_GENERATOR_VERSION`: one `Rng` stream (`{seed}:{tier}:{family}:puzzle-gen`) deals candidates in order, each kept only if its tier's checks pass and the judge solves it with the stored line. A dropped candidate is followed by the next from the same stream, up to `GENERATOR_MAX_CANDIDATES` and until the seed has walked `GENERATOR_MAX_NODES` nodes ([[R8445003]]), or its tier's lab positions. It makes Easy, Medium and Hard puzzles, and Extreme candidates for the Hall of Fame ([[R8365000]]), whose own puzzles are chosen by hand ([[§17.14]]).

- **Three dealers.** The lab ([[R9689000]]) deals Lethal, Clear board and Clear all at every tier. Easy's own dealer deals Mirror, Survive and Reach health from the pool, and Medium's tight one deals those three and both tiers' Win. Hard and Extreme have the lab's goals alone, those three and a Win of their own ([[R9983015]]), since the others name the moves they want.
- **The lab** ([[R9689000]]) deals from `PUZZLE_LAB_CARDS`: Units whose Death hurts, heals, buffs, summons, breaks or sets off another, Units with nothing but keywords, Field Spells that change the turn for both sides, and a hand of Spells, one of which draws. A board drawn at random is walked in full, then changed one or two cards at a time, each change kept when its answer is no worse, until `PUZZLE_LAB_STALE` changes in a row better nothing. What it betters is the answer itself: more moves, more **quiet** moves (those that show no progress toward the goal: no enemy hurt or killed, for Clear all nothing gone), a rarer answer (how many times a player who moves at random must halve their chance), more Deaths set off, a card drawn, and fewer cards on the table that nobody uses. The walk knows the shortest way to the goal from every position, so its length is proven, never guessed.
- **A theme and a shelf** ([[R9983013]]). Each deal is about something: Deaths, Lanes (who stands across from whom), Locks (zones that start Locked), Space (GIGA Units), a Terminus card, Sky (Flying, and what burns the rest) or Luck (a coin a Weighted Coin decides). The theme's own cards stay on the board, and a board is kept only when the answer turns on them: with them gone, or the Locks open, there is none or it is of another length. The other cards come from a shelf, a few of each part drawn at random for the seed, so that no card is in more than a third of the puzzles, which a sweep holds.
- **Luck without luck** ([[R9983014]]). A coin is dealt only beside a Weighted Coin. A board that a coin nothing decides could win is dropped, whichever way it has to land.
- **Hard's Win** ([[R9983015]]): the solver holds Coda Aeterna, which wins as it dies with nothing else of its controller's left on the field, in the hand or in the library. Hard and Extreme alone have it, held to Clear all's targets.
- **What an answer must be** ([[R9689000]]). A lab puzzle is kept when its shortest answer meets its profile's `target`: at least 4 moves on Easy, 6 on Medium, 8 on Hard and 10 on Extreme, of which 1, 3, 4 and 5 are quiet, with 2, 3, 4 and 5 Deaths. Clear all ([[R9689001]]) asks 4, 6, 7 and 9, fewer of them quiet, since almost every move there removes something. Several orders and more than one end may solve it: it is hard because the short ways do not work, not because one end is asked for. Lethal's enemy health is the most the board can deal.
- **A deck to draw from** ([[R9689000]]). Where a dealt card draws, the solver has a library, in an order the page shows ([[R9689003]]). A library no answer needs is taken away.
- **No idle text** ([[R9689004]]). A Unit dealt onto the board has no text, only keywords, or text that can still do something there: a Death, or what it does when hurt. A Unit that acts as it is played (Cry) is dealt only into the hand, one whose text does nothing in a puzzle is dealt nowhere, and a card that needs another or a Lock to do anything is dealt only with its theme ([[R9983013]]). No Trap is dealt from the pool, since none could be sprung.
- **The pool** is the catalog version's deckable cards ([[R1420]]: no token, none only a rule makes, only open sets) but an X-cost card and one whose text opens a craft or a market or has the AI play the turn. An Easy or Medium deal also leaves out every card that rolls a die or a coin, casts a Call to Chaos or names a `PUZZLE_RNG_WORDS` word. No Duos-only card exists ([[§13]]), so none is left out for that.
- **Easy's dealer** deals the solution's cards first (Reach health's first a card that heals), each pick weighted toward cards sharing keywords, tags and `PUZZLE_SYNERGY_VERBS` with those dealt; a Unit goes ready onto the field `PUZZLE_FIELD_PERCENT` of the time; any card else goes into the hand, a Unit only while a lane is left for it, and the hand's cost within `PUZZLE_MANA_MAX`. Then an enemy board those cards answer (`PUZZLE_ANSWERS`; a Survive puzzle's enemy is `PUZZLE_SURVIVE_ENEMY_UNITS` Units that may attack), then the distractors in hand (each costing mana, so the solution's is spent on them), then mana equal to the hand's solution cost, and a library of `PUZZLE_LIBRARY_CARDS` only where a dealt card draws.
- **Medium's tight dealer** ([[R8445002]]) deals from plain cards ([[R8445000]]) around a plan that wastes nothing: five ready Units, at most `MEDIUM_HAND_CARDS` Spells and the mana for exactly those, weighted as Easy's are. Each hit has its share of an enemy Unit's health, Taunts set the order, and a deal whose numbers share out a second way is dealt again. Reach health's Units with Lifesteal need the Taunts felled first; Survive's Frenzy Unit leaves the solver at 1; Mirror's row is the solver's own as the plan leaves both. The distractors answer nothing the plan does.
- **The Puzzle Box** ([[R8363005]], [[§8.17]]): the pool never holds the set, so a deal names it. The lab is built from it. Of the others, Easy's own dealer uses none, and `PUZZLE_BOX_PERCENT_MEDIUM` of Medium's tight deals use one, as a mana gain the plan cannot be paid for without (Mana Key) or as an enemy Unit without Taunt that the plan removes (Practice Golem).
- **Win's deal** ([[R8364006]]): The Puzzle Box stands alone on the solver's side with exactly the health the solution's damage spells deal, on both tiers, and a Mana Key pays for the last of them on Medium. Hard has the lab's ([[R9983015]]).
- **The goal at the optimum** ([[R8354001]]), for the two pool dealers. A tight deal's number is its plan's, and a bounded search for one point more must finish without a line. Easy's number is measured with it out of reach, then set where only the best lines reach it: Survive sets the solver's health one above the least damage any line lets through; Reach health sets N to the most health reached; Mirror seeds the enemy's unit row with a copy of the row one seeded random line reaches. Easy may set a number up to `EASY_GOAL_SLACK` short of the optimum. A candidate with nothing to measure (no damage taken, no healing, no unit to copy) is dropped.
- **Their checks**, on the solve for the goal, each one that failed reported: the search finished ([[R8353002]]); Easy has a winning line and Medium exactly one winning end state; no winning line draws from the `Rng`; Medium's `orderShare` stays within `MEDIUM_ORDER_SHARE_MAX` percent; Submit with no move made does not reach the goal ([[R8367002]]); a line uses at least the tier's fewest solution cards. Each search, Easy's measuring one included, has `GENERATOR_SEARCH_NODES` nodes ([[R8445003]]).
- **The Extreme profile** ([[R8365000]]) deals the Hall of Fame's candidates: the lab's boards with `EXTREME_LAB`'s sizes and targets.
- **The rating** ([[R8354002]]), clamped into `PUZZLE_BAND_EASY`, `_MEDIUM`, `_HARD` or `_EXTREME`, starts from the band's lowest. A lab puzzle's adds `PUZZLE_RATING_PER_LAB_MOVE`, `_QUIET`, `_HALVING` and `_LINK` for what its answer has past its tier's fewest ([[R9689000]]). Any other's, `rate(features, tier)`, adds `PUZZLE_RATING_PER_ACTION` for each action of the line, `_PER_TREE_DOUBLING` for each doubling of the searched states and `_PER_DISTRACTOR` for each, less `_PER_ORDER_PERCENT` for each percent of the order share and `_PER_EXTRA_SOLUTION` for each winning end state past the first.
- **Seeds** ([[R8354004]]): `puzzle_day_seed(date, tier)` is `puzzle-YYYY-MM-DD-<tier>`, a date that is no real day refused as the Assault's is ([[§16.1]]); `puzzle_rush_seed(run, k)` is `puzzle-rush-<run>-<k>`.
- **What is proven.** Every tier's generation from fixed seeds, every goal family it makes, per pull request, the stored line judged, and each lab puzzle's length walked again from its stored position; the lab against `reduce`, move by move on random boards; each tier's checks on hand-built candidates small enough to solve, each check failing and passing; the bounded search against the full one on random plain deals ([[R8445001]]). Daily, thousands more boards, and a wider sweep that holds each tier to `GENERATOR_MIN_ACCEPT_RATE`.
- `cargo jackioh puzzle gen --tier <t> [--goal <g>] --seed <s> [--count n]` prints puzzles and their reports (`crates/tools/README.md`).

### 17.6 Pinning and the serve check

- **The version** ([[R8354003]]). `PUZZLE_GENERATOR_VERSION` goes on each puzzle. A sweep checksum pins the generator: fixed seeds, every goal family of each tier proven per pull request, folded into one FNV-1a golden a tier as the Assault's day deal is ([[§16.1]]), generated on a carried catalog version ([[R767000]]) so a card patch to the build's catalog does not move it. A change to what any seed generates bumps the version and the golden together; a stored puzzle never re-generates.
- **The serve check** ([[R8354003]]), `revalidate(puzzle, oldest_browser_version, release_order)`, replaces a test per past puzzle. It folds the stored solution under the puzzle's catalog version through the judge ([[R767000]]): the same hash, or a new hash with the goal still met, is `Ok` with the hash to store; a goal no longer met (or no stored solution) is `Retired` as `rules_changed`; a version the server no longer carries, or one older than the browser module's oldest ([[R3538002]]'s `PAST_FROM`) in the release order, is `Retired` as `earlier_patch`. Versions are ordered by the release order the caller passes, never by their names ([[R1371000]]).
- **Once a process** ([[R9315000]]). The check reads nothing that changes while a server runs, so a server folds a stored puzzle's solution once for given contents and serves a pass from memory, up to `PUZZLE_CHECKED_MEMORY_MAX` puzzles. A new build is a new process, which checks every puzzle again.

### 17.7 Puzzles in the browser

- **One machine** ([[R8355000]]). Practice, the dungeon fight and the Assault fight run on `crates/shared`'s practice machine in the practice worker, and a puzzle rides it too: a config carrying a puzzle builds the puzzle's game from its position under the puzzle's catalog version ([[R767000]]), plays every step under it, and sends the page that version's cards (`catalog_at`). The solver is the position's active player. There is no AI seat: a Survive puzzle's enemy turn plays inside Submit ([[§17.3]]). A puzzle writes no save, keeps no game, brings and leaves no last board and asks no lethal hint.
- **Undo and reset** ([[R8355001]]) fold the position again with the log less its last accepted action, or with none; either reopens a finished puzzle. Undoing a Submit that solved the puzzle takes the action before it too. The snapshot says when the log holds an action to take back.
- **It submits itself** ([[R9269002]]). After each action the machine asks the judge whether Submit would solve the board as it stands, and the page submits once the last move has played out. An unsolved board is never told so.
- **The report** ([[R8355002]]) is the judge's verdict ([[§17.2]]) on the log, with that log, once the game has ended; `puzzle_judge` gives the browser the same verdict on any log.
- **The decks are open** ([[R9689003]]). A puzzle hides nothing ([[R8352003]]), so each side's Deck pile opens as a list, the next draw first.
- **The goal's placard** ([[R9689005]]) stands beside the board over Submit, and on a phone held upright between the hand and Submit, in every mode, where it covers no card: an icon, the goal in a few words, its rule, and a count of what is left of it (the enemy hero's health, the enemy's Units, every permanent, or the solver's health against the number asked).
- **A dev route**, `/dev/puzzle`, served only in dev and e2e builds as `/dev/hotseat` is, plays a puzzle pasted or loaded as JSON on the normal board, End turn reading Submit, and shows the verdict. What players get is [[§17.12]].

### 17.8 The pool and Infinite

Infinite is the tiers' endless mode: the server serves a puzzle, the browser plays it on the practice machine ([[§17.7]]), and the server judges the Submit again and rates it. The server's half is `crates/server/src/puzzles/` and migration 0124's three tables: `puzzles` (every puzzle with its solution, its rating and whether it was retired), `puzzle_attempts` (each stored Submit) and `puzzle_profiles` (each player's puzzle rating and counters, the ones later parts fill among them). All three are server-only.

- **Who** ([[R8356004]]). While `PUZZLES_OPEN` is off, every puzzle route answers 404, except under `E2E=1`, and the pool loop runs nothing; under `E2E=1` it never runs, and the specs stock their own. `/next`, `/daily` and `/attempts` take an active account or a guest, who sends no credential, is limited per address hash and leaves nothing stored; the leaderboards answer a guest too. Puzzle Rush's routes take an active account only, and a guest's Rush is dealt by `/next` ([[§17.11]]). A bot token is refused on every puzzle route ([[§9.14]]).
- **The pool** ([[R8356003]]). A supervised loop keeps each rating bucket of Easy, Medium and Hard stocked, generating off the runtime under the server's catalog version from seeds the server draws and stores. A pass runs a fixed number of seeds and keeps what they make, since the generator cannot aim at a bucket; a tier holding `PUZZLE_POOL_TIER_MAX` puzzles makes no more, since some buckets it never reaches, unless some account has fewer than `PUZZLE_POOL_ACCOUNT_LOW_WATER` of it left to try: that account's pick marks the tier, and the next pass makes a pass's seeds for it whatever it holds, so no account runs out for good ([[R9411000]]). Each pass gives every tier its seeds, and a seed's cost is capped ([[R8445003]]), so no tier holds another back. Live play comes first ([[R9576000]]): a pass ends before its next seed while a game is being played or a burst of requests has just arrived, a marked tier keeping its mark, and it rests after each seed for a multiple of the time the seed took. A generation still running when the server stops is abandoned. The Hard puzzles made before generator version 6 were retired as Hard became chain boards ([[R9269005]]), and every puzzle made before version 8 as the lab took over ([[R9689006]]). Before each pass the same loop makes the day's Daily puzzles ([[R9092000]], [[§17.10]]).
- **The pick** ([[R8356000]]). `GET /api/puzzles/next?tier=` serves the account the unretired generated puzzle of the tier it has never attempted, nearest its rating clamped into the band, however far off that is ([[R8367001]]); asking again serves the same one, and how many it had to choose from is what marks the tier ([[R9411000]]). A guest gets a random one within ± `PUZZLE_PICK_SPREAD` of the starting rating, or of the whole band when none is that near. Each pick passes the serve check first ([[§17.6]], run once a process for a given puzzle, [[R9315000]]): a retired puzzle, or one whose check fails outright, is marked and the next tried, and a changed hash is stored. The solution never leaves with it.
- **The player's numbers** ([[R8360000]]). `GET /api/puzzles/me` answers an active account its ratings, its solved counts, its best Rushes and its streak, storing nothing.
- **The attempt** ([[R8356001]]). `POST /api/puzzles/attempts` judges the log under the puzzle's catalog version, off the runtime, behind `PUZZLE_VERIFY_CONCURRENCY`. A log over `PUZZLE_LOG_MAX_ACTIONS` or `PUZZLE_LOG_MAX_BYTES` is refused (400), neither judged nor stored. An account's try sent again with its `Idempotency-Key` answers as it did and is stored once ([[R9529000]]). An account's first attempt on a puzzle is the rated one ([[§17.9]]). A solve counts once per puzzle in its tier's solved count. An attempt faster than `PUZZLE_MIN_MS_PER_ACTION` per action is judged but neither counted nor rated, and so is a solve after the solution was seen. `GET /api/puzzles/:id/solution` answers the stored line once the caller has attempted the puzzle, and marks it seen; not while the caller's Puzzle Rush waits on that puzzle ([[R8358001]]), and none while they play a Rush battle ([[R8359001]]). An attempt's log is emptied `PUZZLE_LOG_RETENTION_DAYS` after the attempt and the rest of its row stays ([[R9094000]]).

| Constant | What it holds | Where |
| --- | --- | --- |
| `PUZZLES_OPEN` | Whether the puzzle routes answer and the pool fills outside e2e: on since #8367 | [[R8356004]] |
| `PUZZLE_POOL_BUCKET_WIDTH` | A rating bucket's width inside a band: 100 | [[R8356003]] |
| `PUZZLE_POOL_LOW_WATER` | The fewest puzzles a bucket holds before the pool makes more, a strawman: 20 | [[R8356003]] |
| `PUZZLE_POOL_TIER_MAX` | The most puzzles a tier's buckets hold together before the pool stops making more: 480 | [[R8356003]] |
| `PUZZLE_POOL_ACCOUNT_LOW_WATER` | An account with fewer of a tier's puzzles left to try than this marks the tier for more, a strawman: 20 | [[R9411000]] |
| `PUZZLE_GENERATE_CONCURRENCY` | Puzzles generated at once: 1 | [[R8356003]] |
| `PUZZLE_GENERATE_PER_PASS` | Seeds a pass runs for a tier short of its low water or marked, a strawman: 6 | [[R8356003]], [[R9411000]] |
| `PUZZLE_POOL_PASS_MS` | The pool's sleep between passes: 60,000 | [[R8356003]] |
| `PUZZLE_POOL_QUIET_REQUESTS_MAX` | The most API requests in the last `PUZZLE_POOL_QUIET_MS` with which the pool still generates, a strawman: 5 | [[R9576000]] |
| `PUZZLE_POOL_QUIET_MS` | How far back the pool counts requests: 5,000 | [[R9576000]] |
| `PUZZLE_GENERATE_REST_TIMES` | How many times a seed's generation the pool rests after it, a strawman: 3 | [[R9576000]] |
| `PUZZLE_PICK_SPREAD` | How far from the starting rating a guest's pick looks first: 150 | [[R8367001]] |
| `PUZZLE_SERVE_TRIES` | Picks one request puts through the serve check before it answers 503: 5 | [[R8356000]] |
| `PUZZLE_CHECKED_MEMORY_MAX` | The stored puzzles that passed the serve check a server remembers: 2,000 | [[R9315000]] |
| `PUZZLE_GUEST_PER_HOUR` | Puzzles, and attempts, a guest's address may ask for in an hour: 30 | [[R8356004]] |
| `PUZZLE_ATTEMPTS_PER_HOUR` | Attempts an account may submit in an hour: 240 | [[R8356004]] |
| `PUZZLE_LOG_MAX_BYTES` | The most bytes an attempt's log may take as stored: 32,768 | [[R8356001]] |
| `PUZZLE_LOG_RETENTION_DAYS` | Days an attempt's log is kept, as a match's is: 90 | [[R9094000]] |
| `PUZZLE_VERIFY_CONCURRENCY` | Attempts judged at once: 2 | [[R8356001]] |
| `PUZZLE_MIN_MS_PER_ACTION` | The least time per action of a counted or rated attempt, a strawman: 400 | [[R8356001]] |
| `PUZZLE_SERVED_MEMORY_MAX` | The serves the server remembers, to time an attempt by its own clock: 20,000 | [[R8356001]] |
| `PUZZLE_PLAYER_START_RATING` | A player's puzzle rating before any rated attempt: the ladder's start, 1000 | [[R8356002]] |
| `PUZZLE_START_DEVIATION` | A new puzzle's rating deviation: the ladder's start, 350 | [[R8356002]] |

### 17.9 Ratings

- **One game per first attempt** ([[R8356001]]). An account's first attempt on a puzzle in Infinite, or in the Daily within its day's time ([[R8357001]]), is one Glicko-2 game ([[R603]], `rate_game_scored`) between the player and the puzzle: 1 for a solve, 0 otherwise, each rated against the other's rating from before. The player's rating moves in `puzzle_profiles` and the puzzle's in `puzzles`. Every later attempt is unrated, and so is a first one under the speed floor or in a Puzzle Rush ([[R8358002]]), which still uses up the slot.
- **Shown** ([[R8356002]]). Puzzle ratings are shown, unlike the ladder's hidden rating ([[R612]]): the player's own and each puzzle's, as whole numbers. A player starts at `PUZZLE_PLAYER_START_RATING`, and a puzzle at its generator's rating ([[§17.5]]) with `PUZZLE_START_DEVIATION`.

### 17.10 The Daily puzzle

One puzzle per tier per UTC day, the same for everyone. It is always called "the Daily puzzle", its routes under `/api/puzzles/daily`, so it is not confused with Daily games ([[§9.13]]).

- **The day's three.** `GET /api/puzzles/daily[?day=YYYY-MM-DD]` answers `{ day, puzzles: [{ tier, puzzle, state }] }`, Easy, Medium and Hard, each puzzle without its solution, `day` today by the server's clock when not given. An account's `state` for a tier is `solved` (any attempt solved a puzzle that tier held that day), else `failed` (the puzzle it holds was attempted), else `unattempted`; a guest's is always `unattempted`.
- **The day's stream** ([[R8357000]], [[R9092000]]). While the puzzles are open the server's pool loop ([[§17.8]]) makes today's puzzles without waiting for a request, and a request that finds a tier missing starts it too. A tier's candidates come from `puzzle_day_seed(date, tier)` ([[§17.5]]) under the server's catalog version, the first that generates and passes the serve check ([[§17.6]]) stored if the slot holds none, so racing starts store one. Generation runs off the request, one at a time, and a request waits `PUZZLE_DAILY_WAIT_MS` for it, then answers `puzzle: null` for a tier still being made. A stored day is never re-dealt. Each read puts its puzzles through the serve check, run once a process for a given puzzle ([[R9315000]]); a retired Daily puzzle is replaced by the stream's next candidate, and solves of it stand.
- **Its own day** ([[R8357001]]). Attempts go through [[§17.8]]'s `POST /api/puzzles/attempts` with mode `daily`. One arriving before the puzzle's UTC day ends, or within `DAILY_PUZZLE_GRACE_MS` after, is in time: only it can be rated ([[§17.9]]), and its counted solve adds one to the account's dailies solved for the tier, once a day and tier.
- **The streak** ([[R8357001]]) is the run of consecutive UTC days with at least one daily solved, of any tier, kept in `puzzle_profiles` with its last day. It reads 0 once a whole day has passed without one ([[R8360000]]).
- **The archive** ([[R8357002]]). A past day's puzzles stay playable, unrated and not counted toward dailies; a solve still counts toward puzzles solved. A past day that never got one has none (404), and a day to come or no real day is refused (400).

| Constant | What it holds | Where |
| --- | --- | --- |
| `DAILY_PUZZLE_GRACE_MS` | How long after its UTC day ends an attempt on a Daily puzzle still counts for it: 60,000 | [[R8357001]] |
| `PUZZLE_DAILY_TRIES` | The candidates one walk generates for a day's tier before it gives up, the next request or pool loop turn going on: 6 | [[R8357000]] |
| `PUZZLE_DAILY_WAIT_MS` | How long `/api/puzzles/daily` waits for a puzzle being made: 5,000 | [[R8357000]] |

### 17.11 Puzzle Rush

As many puzzles as the player can solve in five minutes, each harder than the last, three strikes ending it. There are four: Easy, Medium, Hard and Mixed. Its runs are migration 0126's `rush_runs`, server-only. The solo Rush comes first here, then the battles, which play on the same runs.

- **The routes** ([[R8358001]]), an active account's only: `POST /api/puzzles/rush { rush }` starts a run, `POST /api/puzzles/rush/:id/submit { k, log }` answers puzzle *k*, and `GET /api/puzzles/rush/:id` reads the run after a reload. Each answers `{ id, rush, k, score, strikes, startedAt, deadline, finishedAt, puzzle }`, the puzzle without its solution; a submit adds the judge's `verdict` and `tooFast`.
- **The puzzles** ([[R8358000]]). Puzzle *k*, from 0, aims at the Rush's floor (its band's lowest rating, [[§17.5]]; Easy's for Mixed) plus *k* × `RUSH_RAMP_STEP`, past the band's top if the player gets there. It comes from the pool's rating bucket nearest the aim, whatever its tier, one the player has not attempted if there is one, through the serve check ([[§17.6]]), and joins the run's list.
- **The clock** ([[R8358001]]). The server stamps the start once the first puzzle is ready, and the deadline is `RUSH_DURATION_MS` later. An answer arriving up to `RUSH_GRACE_MS` past the deadline counts; a later one is refused and ends the run. No puzzle is dealt past the deadline.
- **Answers** ([[R8358001]]) are judged as attempts are ([[§17.8]]), behind the same permits. A solve scores 1; a miss, or a solve under the speed floor, is a strike. Both move on to the next puzzle: there is no skip. `RUSH_STRIKES` strikes end the run.
- **Settling** ([[R8358002]]). A run settles once: on its last strike, on the first read or answer past its time, when its player starts another, or by a sweep. Its score becomes the player's best for that Rush if it is higher, and its solves join puzzles solved by tier. Rush moves no rating.
- **With no account** ([[R10637004]]). While `GUEST_PLAY` is on a guest plays a solo Rush by the same clock, strikes and aims, kept by the page: `GET /api/puzzles/next?rush=&dealt=` deals each next puzzle and nothing is stored. Its end says that the score is not kept and that an account keeps it.

| Constant | What it holds | Where |
| --- | --- | --- |
| `RUSH_DURATION_MS` | How long a Rush lasts: 300,000 | [[R8358001]] |
| `RUSH_GRACE_MS` | How long past the deadline an answer still arrives in time: 2,000 | [[R8358001]] |
| `RUSH_STRIKES` | The strikes that end a Rush: 3 | [[R8358001]] |
| `RUSH_RAMP_STEP` | How much higher each puzzle aims than the one before: 40 | [[R8358000]] |
| `RUSH_STARTS_PER_HOUR` | Rushes an account may start in an hour: 30 | [[R8358001]] |
| `RUSH_SUBMITS_PER_HOUR` | Answers an account may send its Rushes in an hour: 720 | [[R8358001]] |
| `RUSH_SWEEP_MS` | The sweep's sleep between passes: 60,000 | [[R8358002]] |
| `RUSH_SWEEP_AFTER_MS` | How long past its grace the sweep leaves an open run: 60,000 | [[R8358002]] |

**Rush battles.** Two sides play the same Mixed Rush at the same time, and the most solved wins. A battle is with a friend, unrated, or from the rated queue. It is migration 0127's `rush_battles`, server-only, and each player in it has a Mixed run of their own, played through the routes above.

- **One list** ([[R8359001]]). The battle's puzzles are drawn when it is made, up to `RUSH_BATTLE_PUZZLES` of them, by the solo pick at Mixed's aims ([[R8358000]]), none whose solution a player of it has seen and, where the bucket holds one, one that neither has attempted. Both sides are dealt that list in order, each at their own pace; a puzzle retired since is skipped for both. While a player's battle run is open, `GET /api/puzzles/:id/solution` refuses them every puzzle's solution (409), since the list was drawn before.
- **One clock** ([[R8359001]]). The battle starts `RUSH_BATTLE_COUNTDOWN_MS` after it is made, nothing is dealt before that, and the deadline, grace and strikes are the solo Rush's. An account plays one battle at a time.
- **The end** ([[R8359001]]). A battle settles once, when both sides have ended or the deadline and its grace have passed: on the answer that ends it, on a player's read, or by the Rush sweep. The most solved wins, then the fewer strikes, then the earlier last solve, else a draw. Each run counts toward its player's Mixed best and puzzles solved as a solo one does ([[R8358002]]). A player's social sockets are sent a fresh `social` frame when an answer ends their run, and each player's once the deadline and its grace have passed, so none keeps naming the battle ([[R8359002]]). A friend battle that settles past its grace tells its players whoever settled it; a rated one's settling tells nobody ([[R9756000]]).
- **A friend's challenge** ([[R8359002]]), `/api/puzzles/battles/challenges`: a live challenge ([[§9.5]]) that makes a battle rather than a room, listed under `rush` in `GET /api/social` and its frame. It lapses after `CHALLENGE_TTL_MS`, and the sweep that deletes it tells both ([[R9756000]]).
- **The rated queue** ([[R8359003]]), `POST` and `DELETE /api/puzzles/battles/queue`. A player waits by asking again every `RUSH_BATTLE_POLL_MS`, and is dropped `RUSH_BATTLE_STALE_MS` after the last ask. Two pair when their battle ratings are within a gap that grows from `RUSH_BATTLE_START_GAP` to `RUSH_BATTLE_MAX_GAP` over the longer wait's `RUSH_BATTLE_WAIT_MS`; a player still alone then plays a simulated opponent. Nothing the server answers marks one. Leaving is refused (409) while the caller's battle is being made or is on ([[R9487000]]).
- **The simulated opponent** ([[R8359000]]) has a rating, the player's own, and a timeline worked out when the battle is made: on each puzzle of the list it solves with chance 1 / (1 + 10^((*r* − *R*) / `GHOST_SOLVE_SCALE`)), *r* the puzzle's rating and *R* its own, after a time of the tier's median × 10^((*r* − *R*) / `GHOST_TIME_SCALE`) × a log-normal noise. Its score shows as the clock passes each answer.
- **The battle rating** ([[R8359004]]) is apart from the puzzle rating. A rated battle is one Glicko-2 game between the sides, each from before it; a draw is a half. A friend battle moves nothing.
- **The read**, `GET /api/puzzles/battles/:id`, for its players alone: both sides' name, score, strikes and whether they have finished, a friend battle's friend ([[R8361001]]), the server's clock, and once it is over the result and the caller's rating move.

| Constant | What it holds | Where |
| --- | --- | --- |
| `RUSH_BATTLE_COUNTDOWN_MS` | From a battle's making to its start: 5,000 | [[R8359001]] |
| `RUSH_BATTLE_PUZZLES` | The most puzzles a battle draws: 100 | [[R8359001]] |
| `RUSH_BATTLE_POLL_MS` | How often a client asks the queue again, or reads its battle: 2,000 | [[R8359003]] |
| `RUSH_BATTLE_STALE_MS` | How long a waiting player goes unheard before the queue drops them: five polls, 10,000 | [[R8359003]] |
| `RUSH_BATTLE_WAIT_MS` | How long a player waits before a simulated opponent takes the seat: 15,000 | [[R8359003]] |
| `RUSH_BATTLE_START_GAP` | The widest rating gap a player who just joined is paired across: 100 | [[R8359003]] |
| `RUSH_BATTLE_MAX_GAP` | The widest gap at all: 400 | [[R8359003]] |
| `GHOST_MEDIAN_MS_EASY` | A simulated opponent's median time on an Easy puzzle at its own rating, a strawman: 20,000 | [[R8359000]] |
| `GHOST_MEDIAN_MS_MEDIUM` | The same on a Medium one, a strawman: 45,000 | [[R8359000]] |
| `GHOST_MEDIAN_MS_HARD` | The same on a Hard one, a strawman: 90,000 | [[R8359000]] |
| `GHOST_TIME_SIGMA` | The spread of its times, the sigma of their logarithm, a strawman: 0.35 | [[R8359000]] |
| `GHOST_MIN_MS` | The least time it takes on a puzzle: 3,000 | [[R8359000]] |
| `GHOST_SOLVE_SCALE` | The rating gap that makes the odds of a solve a tenth: 400 | [[R8359000]] |
| `GHOST_TIME_SCALE` | The rating gap that makes it ten times as slow: 800 | [[R8359000]] |

### 17.12 The Puzzles screens

`/puzzles` is the hub, and `/puzzles/infinite`, `/puzzles/daily`, `/puzzles/rush` and `/puzzles/battle` its modes, with the leaderboards ([[§17.13]]) at `/puzzles/leaderboards` and the Hall of Fame ([[§17.15]]) at `/puzzles/hall-of-fame`. They are served while the client's `PUZZLES_OPEN` is on (part 16 of #8351 turns it on), and always in dev and e2e builds.

- **The hub** has a card for each mode, a tier picker for Infinite under Infinite's card labeled Difficulty, which opens on the difficulty last picked on the device and on Easy before any pick ([[R9113000]]), the player's puzzle rating as a number ([[R8356002]]), today's Daily marks and the streak ([[R8360000]]).
- **Two games** ([[R9974001]]). Where Battlegrounds is open the hub starts with two sides, the card game's puzzles and Battlegrounds' ([[§18.15]]), each with its rating, streak and today's marks; the one pressed is kept on the device and has its modes below. Battlegrounds' are Infinite, the Daily and a Hall of Fame of its own ([[R9975002]]). All below is the card game's but the Daily puzzle's screen and the loading, which are both games'.
- **The puzzle screen** ([[R8360001]]) is the normal board with the goal in words above it, Survive's enemy turn ([[§17.3]]) included, End turn reading Submit, and Undo, Reset and Leave beside it, Undo and Reset off while there is nothing to take back ([[R8355001]]). Between two puzzles the finished board stays, taking no move, until the next is ready; the setup screen is for the first. A puzzle newer than the page's build loads the newer build, or says it needs one ([[R9308000]]). A finished try is sent to the server with its log; the result shows the verdict, the rating's move, and the way to the next puzzle, another try or the solution. The solver's hero dying ends the try at once, and the result says so. A guest plays without an account and keeps no rating.
- **The execution** ([[R9269003]]). A solved Submit plays a volley from the solver's hero at the enemy's, which shatters, before the result shows; reduced motion or effects off plays none. A Rush does not wait for it.
- **Loading** ([[R9337000]]): the hub, the lists, the pickers and the leaderboards draw without the engine or the board; a puzzle waits for both on its setup screen, which offers Try again and Leave if a download fails. A Rush is not started, nor the battle queue joined, until both are in.
- **The solution** ([[R8360003]]) is played on the board a move at a time, from the opening.
- **The Daily puzzle's screen** ([[R8360002]]) has the day's three with their marks, the streak, and the days before it, read again once a try is answered ([[R9032000]]). A result goes on to the day's next tier still to try, and after the last back to the day ([[R9713000]]).
- **While a screen loads** ([[R9218000]]), a line waiting on the player's numbers keeps its room, and the Daily puzzle and the Hall of Fame show a skeleton.
- **Puzzle Rush** ([[R8361000]]) picks one of the four with the player's bests, then plays the run its address names: the server's countdown, the score and the strikes beside the board, each Submit sent at once and the next puzzle dealt with the answer. Its end gives the score, the strikes and the best, and offers another. A run reached again is read from the server ([[R9032000]]). Leaving while the run is unfinished asks first ([[R9110000]]).
- **A Rush battle** ([[R8361001]]) is reached from the rated queue's screen or a friend's challenge ([[R8361002]]). It shows its countdown, the same board with both sides' scores and strikes, read every `RUSH_BATTLE_POLL_MS`, then who won, what decided it and a rated battle's rating move. A rated battle's end searches for another opponent at one press. Leaving before the player's own run or the battle is over asks first ([[R9110000]]).

Their numbers are the client's, in `apps/web/src/puzzles/config.ts`: `PUZZLE_ARCHIVE_DAYS`, the past days the archive lists (14); `PUZZLE_DAILY_REREAD_MS`, how long before a puzzle still being made is asked for again (5,000); `PUZZLE_DAILY_REREADS`, how many times it is (12); `RUSH_REREAD_MS`, how often a Rush with no puzzle to play is read again (2,000); `PUZZLE_SUBMIT_BEAT_MS`, how long a solved board rests before it submits itself (350); and `PUZZLE_EXECUTION_MS`, how long the result waits for the execution (2,800).

### 17.13 Leaderboards

Five boards rank the numbers `puzzle_profiles` keeps, which the attempts, Rushes and battles above move. They are read at `/puzzles/leaderboards?board=&tab=`, by anyone, a guest too.

| Board | What it ranks | Its tabs |
| --- | --- | --- |
| rating | The puzzle rating ([[§17.9]]) | All |
| solved | Distinct puzzles solved ([[§17.8]]) | All (the sum), Easy, Medium, Hard |
| daily | Dailies solved ([[§17.10]]) | All (the sum), Easy, Medium, Hard |
| rush | The best Puzzle Rush score ([[§17.11]]) | All (Mixed), Easy, Medium, Hard |
| battle | The battle rating ([[§17.11]]) | All |

- **The route**, `GET /api/puzzles/leaderboards?board=&tab=&after=`, answers `{ board, tab, rows: [{ profileId, username, rank, value, you }], nextAfter, you }`, `you` being the caller's own `{ username, rank, value, needed }` and null for a guest.
- **Who is listed** ([[R8362000]]). A count board lists every player with one. A rating board waits for `PUZZLE_BOARD_MIN_RATED` rated attempts or `RUSH_BOARD_MIN_BATTLES` rated battles. Dev and banned accounts are never listed, and a simulated opponent is no account. Tied players share a place.
- **Pages** ([[R8362001]]) hold `PUZZLE_BOARD_PAGE` rows and go on by a cursor, so a score that moves meanwhile repeats or skips nobody.
- **Kept answers** ([[R8362002]]). A page is answered from memory for `PUZZLE_BOARD_CACHE_TTL_SECONDS`; the caller's own place is read each time.

| Constant | What it holds | Where |
| --- | --- | --- |
| `PUZZLE_BOARD_PAGE` | The rows of a page: 50 | [[R8362001]] |
| `PUZZLE_BOARD_MIN_RATED` | The rated attempts before a puzzle rating is listed: 20 | [[R8362000]] |
| `RUSH_BOARD_MIN_BATTLES` | The rated battles before a battle rating is listed: 10 | [[R8362000]] |
| `PUZZLE_BOARD_CACHE_TTL_SECONDS` | How long a page is answered from memory: 60 | [[R8362002]] |
| `PUZZLE_BOARD_CACHE_PAGES` | The most pages kept: 256 | [[R8362002]] |

### 17.14 The Puzzle Hall of Fame

Twenty fixed puzzles, `puzzle::hall_of_fame()` ([[R8365002]]), that climb from medium to very hard, each played on the catalog version it was solved on and rated by hand. None asks for Mirror or Reach health, which name the moves they want. Fifteen are the lab's ([[R9689000]]): the shortest answer to each is proven by a finished walk, 7 to 14 moves long. Three of them ask for Clear all ([[R9689001]]) and one for Win, by Coda Aeterna ([[R9983015]]), and eight are the ones that took the places of puzzles leaning on War Drum and Corpse Recycler ([[R9983013]]). The other five have one answer, proven by a finished search. A puzzle that takes another's place takes its id, so an account's solved marks stay. The table gives each puzzle's idea and never its line.

| # | Title | Goal | Rating | The idea |
| --- | --- | --- | --- | --- |
| 1 | Open the Box | Win | 1200 | The Puzzle Box stands on your side, so your own spells must break it. |
| 2 | Wide Load | Clear the board | 1300 | One wounded giant and two small Units share five attackers and one kind of spell. |
| 3 | Call It in the Air | Lethal | 1400 | Two coins to flip, and the enemy's own Weighted Coin says how they land. |
| 4 | Leave Nothing | Clear all | 1480 | Everything goes, on both sides, and one card in your hand is made for only one Field Spell. |
| 5 | Encore | Lethal | 1580 | The enemy has 39 Health, and your three attackers reach 10 between them. |
| 6 | Under Lock | Clear the board | 1700 | Five zones start Locked, and every Unit that dies can Lock more. |
| 7 | Pull Together | Lethal | 1780 | Four Levers and a Domino: the damage is in what one spell sets off. |
| 8 | One Mana | Clear the board | 1860 | A 9/9, a 6/4 and a golem that will not budge, and you start with one mana. |
| 9 | Full Recovery | Win | 1940 | Aestheticize the Game wins at 100 health, and one swing has to heal for the rest. |
| 10 | Other Side of the Table | Lethal | 2020 | You can swap boards with the enemy, so work out whose Units you want to end with. |
| 11 | Last One Standing | Survive | 2100 | Four attackers wait, and only three of them can be stopped. |
| 12 | Top of the Deck | Clear all | 2200 | Two Units and a hand that looks short, but your deck is open and you can read ahead. |
| 13 | Close Quarters | Clear all | 2300 | A 10/20 GIGA has to go, and three Trapdoors have to fit around the Locks. |
| 14 | Elbow Room | Clear the board | 2400 | One spell makes a Unit GIGA and crushes whatever stands beside it. |
| 15 | Last to Leave | Win | 2500 | Coda Aeterna wins as it dies, once nothing else of yours is left. |
| 16 | Eviction Notice | Lethal | 2600 | Six zones start Locked, and one spell empties every one of them, yours too. |
| 17 | Three Trapdoors | Clear the board | 2700 | Every enemy Trapdoor opens under a lane of yours, and the golem has 16 Health. |
| 18 | Assembly Line | Lethal | 2800 | The enemy has 49 Health, and each Death moves a row of Units one lane along. |
| 19 | Thirteen Steps | Lethal | 2900 | One attack at a time does not reach 12, and hardly any move looks like progress. |
| 20 | The Long Fuse | Lethal | 3000 | Fourteen moves, two War Drums and an enemy Fault Line under everyone's feet. |

### 17.15 The Hall of Fame's progress

Every puzzle of the Hall of Fame ([[§17.14]]) is open from the start, to play in any order. Its screen is `/puzzles/hall-of-fame`, titled "Puzzle hall of fame", since `/stats` has a card Hall of Fame ([[R4681001]]).

- **The puzzles** ([[R8366000]]) are the server build's own data. It stores each as kind `hall`, for the attempts to name, and brings a stored one up to date when its data changed.
- **The read**, `GET /api/puzzles/hall`, answers `{ puzzles: [{ title, puzzle, solved }], solved, rewards: [{ cosmeticId, at }], granted }`, never a solution. A guest may read and play, and keeps nothing.
- **A solve** ([[R8366001]]), sent through `POST /api/puzzles/attempts` in mode `hall`, moves no rating. The first counts once toward the Hall of Fame and once toward puzzles solved ([[§17.8]]), in the tier whose band the puzzle's rating is in.
- **The solution** ([[R8366002]]) is shown only to a player who has solved the puzzle.
- **The card backs** ([[R8366003]]). `HALL_OF_FAME_REWARD_SOLVES` solves earn the earned-only card backs Proof by Construction and Q.E.D. ([[§14.2]]), each granted in the transaction that settles the solve, or on the player's next read if it was earned before it could be granted.
- **The screen** has a tile per puzzle with its title, rating and solved mark, a bar to each card back beside the back itself, and a card back just earned shown when it is granted. An account's answered try reads the hall again behind the board ([[R9100000]]). A result goes on to the next unsolved puzzle after this one, or back to the list when there is none ([[R9713000]]).

### 17.16 What is built

- **Live** (issue #8367): `PUZZLES_OPEN` is on. The Play hub's Solo group has a Puzzles card for everyone, signed in or not ([[R3729000]]); the pool fills and every route answers ([[R8356004]]); and the Terms name Rush battles beside ranked as where an AI opponent may play ([[R8367000]]).
- **The parts** (tracker #8351): the puzzle and its judge, the solver, the generator, the browser's worker, the pool and Infinite, the Daily puzzle, Puzzle Rush and its battles, the screens, the leaderboards, the Puzzle Box set, the Hall of Fame and its progress.
- **Proven end to end** by `e2e/cypress/e2e/65-puzzles.cy.ts`: Infinite, the Daily, the Hall of Fame, a solo Rush and a battle against a simulated opponent, each counted on the leaderboards.
