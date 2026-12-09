## 15. Dungeon runs

A dungeon run is a single-player run against the AI, in roguelike-deckbuilder style: a starting deck, a seeded map of fights and tiles, HP that carries from fight to fight, one lost fight ending the run, packs growing the deck, bosses letting the player extract for future runs, and the score paying Embers.

Every fight is an ordinary practice game ([[§9.9]], [[R187]]) whose setup the run writes ([[§15.6]]). No card or game rule knows about a run, and sections two to eight hold inside each fight. A game without a run's setup hashes as before.

The rules are pure Rust in `crates/run`, and its `README.md` is the contract. Every draw goes through the engine's `Rng` from the run's seed and cursor ([[§10.7]]).

The content (`RunContent`: pool, starting cards, enemies, artifacts, blessings, events, curses) is passed in. Until the designer's lists land it is placeholders (`run_placeholder_content()`, `crates/run/src/placeholder.json`).

Every value is a constant of `crates/run/src/config.rs`. One the plan marks a strawman is to be tuned ([[§15.13]]).

| Constant | What it holds | Where |
| --- | --- | --- |
| `RUN_SEED_LENGTH` | The letters of a seed | [[§15.2]] |
| `RUN_ACTS` | The map's acts, each ending at its boss's row: a mini-boss's, then the final boss's for the last | [[§15.5]] |
| `RUN_ACT_ROWS` | The rows of nodes in each act before its boss's row; a strawman | [[§15.5]] |
| `RUN_MAP_COLUMNS` | The columns of the grid the map's rows lie on; a strawman | [[§15.5]] |
| `RUN_MAP_PATHS` | The seeded walks up each act, each from its own column of the act's first row; a strawman | [[§15.5]] |
| `RUN_ROUTE_FIGHTS_MIN` | The fewest fights on any route from a start to the final boss, the bosses counted | [[§15.5]] |
| `RUN_ROUTE_FIGHTS_MAX` | The most fights on any route from a start to the final boss, the bosses counted | [[§15.5]] |
| `RUN_ROUTE_TILES_MIN` | The fewest tiles on any route from a start to the final boss | [[§15.5]] |
| `RUN_ELITE_PERCENT` | The chance, in percent, that a fight node of the map is an elite | [[§15.5]] |
| `RUN_GHOST_PERCENT` | The chance, in percent, that a fight node that is no elite is a ghost | [[§15.5]] |
| `RUN_TILE_WEIGHTS` | The weights of a tile node's kind | [[§15.5]] |
| `RUN_STARTER_SIZE` | The cards of a starting deck, at every level | [[§15.3]] |
| `RUN_SLOT_COUNT` | The kinds of starting-deck slot: Common, Rare, Epic, Legendary, Mythic and Anything, each row of `RUN_SLOT_LADDER`'s width | [[§15.3]] |
| `RUN_SLOT_LADDER` | The starting deck's slots at each level, from level 1, as counts of Common, Rare, Epic, Legendary, Mythic and Anything slots, each row holding `RUN_STARTER_SIZE`; a strawman | [[§15.3]] |
| `RUN_STARTER_CARDS` | The cards any starting deck may hold before anything is extracted; placeholders until the designer's list, the Training Grounds Commons and Rares with the fewest script lines, in catalog order, the first `RUN_STARTER_SIZE` fitting level 1's slots | [[§15.3]] |
| `RUN_PRESET_DECKS` | The named starting decks the start screen offers; placeholders | [[§15.3]] |
| `RUN_LEVEL_EMBERS` | The Embers each step of `RUN_SLOT_LADDER` costs from the level before it; a strawman | [[§15.3]], [[§15.10]] |
| `RUN_STARTER_ARTIFACTS_MAX` | The most artifacts a run starts with | [[§15.3]], [[§15.4]] |
| `RUN_STARTER_ARTIFACT_POINTS` | The most points of artifacts a run starts with | [[§15.3]], [[§15.4]] |
| `RUN_TIER_POINTS` | An artifact's points by its tier | [[§15.3]], [[§15.4]] |
| `RUN_MAX_HP` | The health a run starts with, before wins, campfires, events and passives raise it | [[§15.4]] |
| `RUN_ACT_TIERS` | The enemy tiers each act's rows spread over, from its first row to its last before the boss, whose own is one tier higher | [[§15.6]] |
| `RUN_TIERS` | Each tier's enemy, from tier 1: its handicap and hero health, for every fight but an elite; tiers 5, 10 and 15, the bosses', are Easy's, Medium's and Hard's resources with their own hero health; a strawman | [[§15.6]] |
| `RUN_ELITE_TIERS` | An elite's own rows, one for each tier an elite stands on, each stronger than that tier's `RUN_TIERS` row; a strawman | [[§15.6]] |
| `RUN_ENEMY_DECK_SIZE` | An enemy's deck: its own cards first and the rest dealt from the pool | [[§15.6]] |
| `RUN_MINI_BOSS_DROP_TIER` | The lowest tier of a mini-boss's drop when its content names none | [[§15.6]] |
| `RUN_ARTIFACT_PERCENT` | The chance, in percent, that a won fight offers an artifact; a boss's drop is preseeded | [[§15.7]] |
| `RUN_COINS` | The Coins a won fight pays; a strawman | [[§15.7]] |
| `RUN_TICKETS` | The Tickets a won fight pays; a strawman | [[§15.7]] |
| `RUN_PACK_SIZE` | The cards an opened pack shows, before passives add more | [[§15.7]] |
| `RUN_KEEP` | The cards of an opened pack the player keeps, before passives add more | [[§15.7]] |
| `RUN_KEEP_MAX` | The most cards of a pack anyone keeps | [[§15.7]] |
| `RUN_DECK_MAX` | The most cards a run deck holds, the engine's `LIBRARY_CAP` ([[R2701000]]) | [[§15.7]] |
| `RUN_WIN_MAX_HP` | The max HP every won fight adds for the rest of the run, before refilling to the new max | [[§15.6]] |
| `RUN_CAMPFIRE_MAX_HP` | The max HP a campfire's rest adds for the rest of the run | [[§15.8]] |
| `RUN_CAMPFIRE_REMOVE` | The cards a campfire removes | [[§15.8]] |
| `RUN_SHOP_CARDS` | The cards a shop sells | [[§15.8]] |
| `RUN_SHOP_ARTIFACTS` | The artifacts a shop sells | [[§15.8]] |
| `RUN_CARD_PRICE` | A shop card's Coin price by its rarity; a strawman | [[§15.8]] |
| `RUN_ARTIFACT_PRICE` | A shop artifact's Coin price by its tier; a strawman | [[§15.8]] |
| `RUN_REMOVE_PRICE` | The shop's Coin price for removing a card | [[§15.8]] |
| `RUN_RADIANT_TICKETS` | The shop's Ticket price for making a card Radiant, which a campfire does free | [[§15.8]] |
| `RUN_BUFF_TICKETS` | The shop's Ticket price for buffing a card, which a campfire does free | [[§15.8]] |
| `RUN_LEVEL_TICKETS` | The Tickets an artifact's next level costs, times the level it is at | [[§15.4]], [[§15.8]] |
| `RUN_ARTIFACT_LEVEL_MAX` | An artifact's highest level | [[§15.4]], [[§15.8]] |
| `RUN_CHEST_COINS` | The Coins a chest holds | [[§15.8]] |
| `RUN_CHEST_TICKETS` | The Tickets a chest holds | [[§15.8]] |
| `RUN_CHEST_ARTIFACT_PERCENT` | The chance, in percent, that a chest also holds an artifact | [[§15.8]] |
| `RUN_SHRINE_OFFERS` | The blessings a shrine offers to choose from | [[§15.8]] |
| `RUN_SCORE_ROW` | The score for each row of the map reached; a strawman | [[§15.10]] |
| `RUN_SCORE_FIGHT` | The score for each fight won, by its kind; a strawman | [[§15.10]] |
| `RUN_SCORE_DAMAGE` | The score for each point of damage the fights' reports dealt; a strawman | [[§15.10]] |
| `RUN_SCORE_HEALING` | The score for each point of healing the fights' reports did; a strawman | [[§15.10]] |
| `RUN_SCORE_CARD_DRAWN` | The score for each card the fights' reports drew; a strawman | [[§15.10]] |
| `RUN_SCORE_MINI_BOSS_PERCENT` | Each mini-boss beaten multiplies the score by this percent | [[§15.10]] |
| `RUN_SCORE_FINAL_BOSS_PERCENT` | Beating the final boss multiplies the score by this percent | [[§15.10]] |
| `RUN_SCORE_CURSE_POINT_PERCENT` | Each curse point adds this percent to the score; a strawman | [[§15.9]], [[§15.10]] |
| `RUN_SCORE_PER_EMBER` | The score one Ember is worth; a strawman | [[§15.10]] |
| `RUN_ENCOUNTER_WEIGHTS` | An encounter's weight in a Sovereigns map's deal, by its rarity | [[§15.15]] |
| `RUN_ENCOUNTER_STEP_MAX` | The highest difficulty step an encounter is dealt at | [[§15.15]] |
| `RUN_ARTIFACT_RARITY_TIERS` | An artifact card's run tier by its rarity, for its points, prices and the campfire | [[§15.15]] |
| `RUN_CAMPFIRE_TIERS` | Each act's campfire tier in a Sovereigns run, from the first act | [[§15.15]] |
| `RUN_MEDITATE_REMOVE` | Meditate's most cards removed, by campfire tier | [[§15.15]] |
| `RUN_REST_COSTS` | The printed costs of a card Rest makes Radiant, by campfire tier; none for any | [[§15.15]] |
| `RUN_SMITH_TIERS` | The tiers of a held artifact card Smith makes Radiant, by campfire tier; none for any | [[§15.15]] |
| `RUN_FORAGE_TIERS` | The tiers of the artifacts Forage offers, by campfire tier; none for any | [[§15.15]] |
| `RUN_FORAGE_OFFERS` | The artifacts Forage offers to take one of | [[§15.15]] |
| `RUN_PREPARE` | Prepare's extra opening cards and turn-one mana in the next fight, by campfire tier | [[§15.15]] |

### 15.1 Sandbox and Campaign

**Sandbox:** offline, no account. It plays in the browser's practice worker, and the server never folds, pays or records it. It earns nothing on an account: unlocks, Embers, levels, history, stats and leaderboards stay on the device. A signed-in player's runs are also sent to the server, only so their friends can see them ([[§15.14]], [[R6063300]]); a signed-out player's never leave the device.

**Campaign:** signed in. The account holds the unlocks, Embers and levels. The server folds a finished run's file ([[§15.2]]) before it pays, as with practice claims ([[§14.8]], [[R1303000]]). Stats feed the leaderboards. The server acts at a run's start, at its end and for ghosts, never during.

The caller keeps `RunUnlocks` (the level, the extracted cards and artifacts, and in the Campaign the owned cards) and adds a finished run's extractions and Embers.

In the Campaign an extracted card enters a starting deck only if the account owns it ([[§14]]). A boss card is the exception.

The Campaign is not yet built ([[§15.12]]).

### 15.2 Seeds and the daily run

A seed is `RUN_SEED_LENGTH` capital letters A–Z; any other is refused.

The seed deals the map, the enemies and their decks, ghosts, events, shops, packs, every drop and each fight's game seed.

Runs on one seed that start alike and choose alike meet the same things. A different starting deck or different artifacts can change what packs, shops and drops deal, because none deals a card the deck holds or an artifact the run holds.

`run_seed(source)` makes a seed from any text (a random run's roll). Seeds can be shared and typed in.

Daily run: `run_daily_seed(date, n)`, so everyone's nth run of a day shares a seed.

`RunFile` is the setup, the starting unlocks and the action log. `run_fold` replays it and names the first refused step.

A run folds under the catalog version it started on: the device keeps the version with the run file, and the rest of the run plays on the content it was dealt from ([[R3496000]]). A run kept before versions were kept folds as today's ([[R3496000]]).

`run_reduce` rebuilds the `Rng` from the seed and cursor, as the engine's reduce does. A refused action changes nothing.

### 15.3 The starting deck

The deck is `RUN_STARTER_SIZE` distinct pool cards at every level: the content's starting cards (`RUN_STARTER_CARDS`, simple Training Grounds Commons and Rares, placeholders) and every card extracted since ([[§15.7]]).

Slots are Common, Rare, Epic, Legendary, Mythic and Anything. A slot takes its rarity ([[§5]]) or lower; Anything takes any card; a boss card ([[§15.6]]) fits only Anything.

The level, from 1, is a row of `RUN_SLOT_LADDER`: each slot's count, summing to `RUN_STARTER_SIZE`. A level past the ladder is refused. A deck is refused when more of its cards need some rank or better than the level has slots of that rank or better. The start screen's meter shows the slot each card fills, as `run_slot_fill` places them, so a row reads over its count exactly when the deck is refused for its slots ([[R5737000]]).

Embers buy the next level at `RUN_LEVEL_EMBERS`, up to the ladder's top.

Artifacts: at most `RUN_STARTER_ARTIFACTS_MAX`, distinct, worth at most `RUN_STARTER_ARTIFACT_POINTS` by `RUN_TIER_POINTS`. Each is Combat or Economic, not Unobtainable, and a starter or extracted ([[§15.4]]).

Curses: any of the content's, each at most once ([[§15.9]], [[R4067000]]).

The start screen offers the named starting decks of `RUN_PRESET_DECKS` (placeholders until the designer's lists): each holds `RUN_STARTER_SIZE` distinct cards of `RUN_STARTER_CARDS` fitting level 1's slots, so any player may pick any of them from their first run, then tweak the picks in the builder.

`run_check_setup` gives the reason for a refusal. `run_create` also refuses content that lacks a normal, elite, mini-boss or final-boss enemy, or an event.

A run starts at max HP, with no Coins or Tickets, artifacts at level 1 and no card Radiant or buffed.

### 15.4 Artifacts and blessings

**Kinds:**

- Combat: works inside a fight: its fight effect changes the human's side of each fight's setup, once per level ([[§15.6]], [[R2922001]]).
- Economic: works on the map.
- Enemy: carried by enemies only (a boss's own), changing nothing in a fight ([[R3586001]]).
- Blessing: a shrine's, from a god.

A player's artifact has a tier, Bronze to Diamond, which sets its strength, its points (`RUN_TIER_POINTS`) and its price (`RUN_ARTIFACT_PRICE`).

Those points are what the starting deck's limits count ([[§15.3]]): at most `RUN_STARTER_ARTIFACTS_MAX` artifacts, worth at most `RUN_STARTER_ARTIFACT_POINTS`.

Artifacts start at level 1, and a shop raises them, at `RUN_LEVEL_TICKETS` times the level, up to `RUN_ARTIFACT_LEVEL_MAX` ([[§15.8]]). An artifact's map or fight effect counts once per level; a blessing's counts once.

**Effects:**

- keep more cards per pack, never past `RUN_KEEP_MAX`;
- keep none of a pack, for Coins;
- bigger packs;
- a percent off shop Coin prices, never below zero;
- Coins or Tickets per won fight;
- more max HP.

Max HP is `RUN_MAX_HP`, plus the run's own permanent changes (each won fight's `RUN_WIN_MAX_HP` ([[§15.6]], [[R3584000]]), each campfire's `RUN_CAMPFIRE_MAX_HP` ([[§15.8]]) and each event option's `max_hp` ([[§15.8]], [[R3584001]])), plus the max-HP effects. A rise heals by the rise, and HP never stays above the max.

**Fight effects** (a Combat artifact's): more cards in the opening hand, or Armor the hero starts each fight with ([[R2922000]]), which wears with each hit it meets ([[R5183000]]): Thick Skin gives 3 a level and the Crown 6 ([[R5243000]]).

No run holds an artifact twice. Every roll (reward, chest, event, shop) deals a Combat or Economic artifact that is neither Unobtainable nor held, and a boss drop already held is replaced by another ([[§15.7]], [[R3286000]]).

Unobtainable: a final boss's own artifact. Nothing else deals it, and it can neither start a run nor be extracted.

A few artifacts start unlocked (the content's starters). Final bosses unlock the rest, one extraction at a time.

### 15.5 The map

The map is `RUN_ACTS` acts. Each act is `RUN_ACT_ROWS` rows of nodes, then its boss's row of one node: a mini-boss for each act but the last, the final boss for the last.

The rows lie on a grid `RUN_MAP_COLUMNS` wide. `RUN_MAP_PATHS` seeded walks go up each act, each from a column of its own on the act's first row. Each step goes to the column left, the same or right, never across an edge an earlier walk took. Every node a walk visits is kept with every edge it takes, so the paths split and merge ([[R3583000]]).

A boss stands on the middle column. Every node of its act's last row leads to it, and a mini-boss leads to every node of the next act's first row. Those fans are the only edges wider than a column, and every route passes both mini-bosses and the final boss.

Before the first step the player steps onto any node of the first row. After it, only a node of the next row that the node stood on leads to may be chosen; any other step is refused, the run unchanged ([[R3583000]]).

The first row's nodes are all fights, so a run opens on one. A fight node is an Elite at `RUN_ELITE_PERCENT`, else a Ghost at `RUN_GHOST_PERCENT`, else a Fight. A tile is a Shop, Campfire, Event, Chest or Shrine, by `RUN_TILE_WEIGHTS`. A row may mix fights and tiles.

Every route from a start to the final boss holds `RUN_ROUTE_FIGHTS_MIN` to `RUN_ROUTE_FIGHTS_MAX` fights, the bosses counted, and at least `RUN_ROUTE_TILES_MIN` tiles. The deal holds the bounds for every route, not on average ([[R3583001]]). A route with fewer fights is the fast way, one with more the slow way.

The whole map (its paths, enemies, decks, bosses' drops and events) is dealt at the start from the seed, and the whole of it is shown.

A run kept from before the map had paths is folded on the map its seed deals today. It ends lost at its first refused step and still banks what it had extracted ([[R3496000]]); one whose every step that map accepts plays on.

Between fights the top bar shows HP, Coins, Tickets, the deck's size, the relics held and the score, and a Your run panel lists the deck (Radiant and buffed cards marked), the relics and blessings held with their text, the curses taken with their names and text, and the seed, which can be copied.

### 15.6 The fights

**The human:** the run deck in order, with `HUMAN_HANDICAP`, its deck size the deck's length and its hero health the run's HP, always the max ([[R180]], [[R290]], [[R3584000]]). At setup, before the opening draw, each Radiant card is dealt Radiant ([[§5.2]]) and each buff is applied as one Buff ([[§6.3]]). A fight's game is built under the current catalog, as a fight started today is: a card the run holds that the catalog no longer knows is left out of the fight's deck, and stays in the run ([[R3496000]]).

**The enemy:** its deck, with its tier's handicap and hero health ([[R3586001]]). A fight node's tier is set by its row ([[R3586000]]): each act's `RUN_ACT_ROWS` rows spread evenly over its `RUN_ACT_TIERS` tiers, from its lowest on its first row to its highest on its last row before the boss, and its boss stands one tier higher, so the mini-bosses are tiers 5 and 10 and the final boss is tier 15. Every route meets the tiers in rising order, and a route with fewer fights skips some. An elite plays its tier's row of `RUN_ELITE_TIERS`, each stronger than the same tier's normal row; every other fight, ghosts and bosses included, plays its row of `RUN_TIERS`, and tiers 5, 10 and 15 are `AI_DIFFICULTY`'s Easy, Medium and Hard resources ([[R180]]) with their own hero health. Its deck size is its deck's length. The map labels each fight node with its tier, and the fight shows it beside the enemy's relics, an elite's as "Elite, tier N". An enemy's own artifacts change nothing in a fight.

The game seed is the run's seed, row and column. A fight left unfinished waits where it stood: when the run, still on its fight, starts it again, the kept fight is resumed on its turn ([[R3476000]]). Leaving still asks first ([[R2706000]], [[R2972000]]). The fight's controls carry Menu, which leaves to the Play menu after asking ([[R3932000]], [[R2972000]]). Its result panel's Continue is followed by Main menu, which does what Menu does once the fight is over ([[R4742000]]). The fight's rail lists every live modifier in full, under You and the enemy's name, as every other table's does ([[R3912000]], [[R169]]).

Enemy decks are random for now: the enemy's own cards, then the open pool up to `RUN_ENEMY_DECK_SIZE`. A Sovereigns run's encounters play their own whole decks and auras instead ([[§15.15]]).

Boss cards are the single-player sets' cards ([[R1846001]]). Only a boss's deck and its pack deal them.

**Ghosts as built:** a random open-pool deck, no artifacts, at its row's tier ([[R3586001]]). **The second stage:** decks of real players who died near that point, never boss cards, from friends' runs, some pre-seeded, from snapshots.

A mini-boss always drops its content's artifact, or else one of `RUN_MINI_BOSS_DROP_TIER` or better. The final boss drops its own Unobtainable artifact.

**The report:** won or not, the human's final health, damage dealt to the enemy's hero and units, healing on the human's side, cards drawn, turns.

A win of any kind adds `RUN_WIN_MAX_HP` to the max for the rest of the run, then refills HP to the new max, whatever the hero's final health was ([[R3584000]]). Any other end but a void drops HP to zero and ends the run. A fight a Glitch voids never happened ([[R679]]): it reports nothing, and the run, its HP as it was, deals it again fresh from the same seed ([[R4852000]]).

**Curses and Combat artifacts** change the two handicaps after the tier's row ([[R2922001]]). Each curse taken changes the enemy's once: more hero health, more opening cards, or more crystals every turn, bonus and cap together ([[R181]]). Each Combat artifact held changes the human's once per level: more opening cards ([[R182]]) or starting Armor ([[R2922000]], [[R5243000]]). A negative amount counts as none, and an enemy's own artifacts change nothing. The placeholders' numbers are strawmen ([[§15.13]]).

### 15.7 After a fight

A won fight pays in this order.

**First, health:** `RUN_WIN_MAX_HP` more max HP for the rest of the run, then HP refilled to the new max ([[R3584000]]).

**Second, currencies:** `RUN_COINS` and `RUN_TICKETS` by kind, plus the passives'.

**Third, an artifact:** a boss's drop; a drop already held, or none, is replaced by a roll at `RUN_ARTIFACT_PERCENT`, a mini-boss's replacement of `RUN_MINI_BOSS_DROP_TIER` or better ([[R3286000]]). There is none when no artifact is left to roll. It is taken or left before any pack.

**Fourth, four packs:** the beaten enemy's deck with its boss cards, a random one, a set's, and one of a card type, tag or rarity (a random pack when the pool lacks one).

- The player opens one. It shows up to `RUN_PACK_SIZE` cards plus the passives', never a card the deck holds.
- The player keeps exactly `RUN_KEEP` plus the passives', at most `RUN_KEEP_MAX`, at most what it shows and at most the room left in the deck. With a Skip passive they may keep none, for its Coins.
- The run deck holds at most `RUN_DECK_MAX` cards, the engine's library cap, so every fight starts ([[R2701000]]). A card a full deck would gain, from a pack, a shop or an event, is not gained.

**Last, extraction:** after a mini-boss, one card of the deck or none, never the last card. After the final boss, one held artifact or none, never an Unobtainable one, and the run is won.

What is extracted leaves the run at once and is unlocked for future starting decks. A run that cannot be folded at all ends lost and still banks what it had extracted of the cards and artifacts the current content knows ([[R3496000]]).

### 15.8 The tiles

**Shop:** stock rolls on entry: `RUN_SHOP_CARDS` open-pool cards the deck lacks, at `RUN_CARD_PRICE` by rarity, and up to `RUN_SHOP_ARTIFACTS` artifacts at `RUN_ARTIFACT_PRICE`. Until the player leaves, they may:

- buy each item once, a card only while the deck has room ([[R2701000]]);
- remove a card for `RUN_REMOVE_PRICE` Coins, never the last;
- make a card Radiant for `RUN_RADIANT_TICKETS`;
- buff a card for `RUN_BUFF_TICKETS`;
- level an artifact for `RUN_LEVEL_TICKETS` times its level, up to `RUN_ARTIFACT_LEVEL_MAX`.

Discounts cut Coin prices only, and a price the run cannot pay is refused.

**Campfire:** one free choice:

- rest: `RUN_CAMPFIRE_MAX_HP` more max HP for the rest of the run;
- make a card that is not Radiant Radiant;
- buff a card;
- or remove `RUN_CAMPFIRE_REMOVE` different cards, leaving at least one.

A Sovereigns run's campfire offers five choices by its act instead ([[§15.15]]).

**Event** (placeholder stories): an option may change max HP ([[R3584001]]), Coins and Tickets, add a random open-pool card the deck lacks (none to a full deck, [[R2701000]]), or give an artifact. It is refused if max HP would fall below 1 or it costs more than the run holds. HP follows the max.

**Chest,** on entry: `RUN_CHEST_COINS`, `RUN_CHEST_TICKETS`, and an artifact at `RUN_CHEST_ARTIFACT_PERCENT`.

**Shrine** (a monastery or a statue): up to `RUN_SHRINE_OFFERS` blessings not held; the player takes one or none, for the rest of the run.

Abandoning at any time ends a run, lost, still scored and paid Embers under [[§15.10]]. A run whose version this build no longer carries, or whose log folds under no carried version, ends lost with no row, no score and no Embers because there is nothing to fold to score it ([[R3496000]]). The start screen asks first, and the map links back to the Play menu ([[R2972000]]). An ended run refuses every action.

### 15.9 Curses

Curses are tiers chosen at the start, like Ascension. Each is worth its points, like Hades' Heat, and stacking them is the challenge.

Each point adds `RUN_SCORE_CURSE_POINT_PERCENT` to the score.

Each also makes every fight's enemy stronger ([[§15.6]], [[R2922001]]). The Sovereigns' Vainglory raises every encounter's difficulty step instead ([[§15.15]]).

### 15.10 Score, Embers and leaderboards

**Currencies,** by plain id, named through translations: `coins` and `tickets` inside a run; `embers` on the account (on the device in the Sandbox); Jlore unchanged ([[§14.1]]).

**Score,** in whole numbers rounded down:

- `RUN_SCORE_ROW` per row reached;
- `RUN_SCORE_FIGHT` per win, by kind;
- `RUN_SCORE_DAMAGE`, `RUN_SCORE_HEALING` and `RUN_SCORE_CARD_DRAWN` per point of every fight's report, a lost fight's included;
- then `RUN_SCORE_MINI_BOSS_PERCENT` percent per mini-boss beaten, then `RUN_SCORE_FINAL_BOSS_PERCENT` percent for the final boss, then the curse points' percent (`RUN_SCORE_CURSE_POINT_PERCENT`).

Time and turns are shown beside the score, not in it. A run's time is the time it was played: it counts only while the run is open and shown, so a run left and picked up later is not timed by the calendar ([[R3502000]]).

**Embers** are earned only by playing: `run_embers`, the score divided by `RUN_SCORE_PER_EMBER`, paid when a run ends. They buy levels ([[§15.3]]) at `RUN_LEVEL_EMBERS`. Spending them on upgrading artifacts or buying buffs is not built.

**Leaderboards:** deepest row, most curse points, top score and fastest win, with an on-screen timer. The Sandbox's stay on the device; the Campaign's hold checked runs.

The run-over screen shows the run's seed, and a past run's details name its curses from the run's content; an id the content no longer holds shows as itself.

**Stats:** `RunStats`'s fields, in words: nodes visited; fights, elites, ghosts, mini-bosses and bosses won; damage dealt, healing done, cards drawn and turns; damage taken and healing taken; Coins and Tickets earned and spent; cards kept, bought, removed, made Radiant and buffed; packs skipped; artifacts taken and leveled; blessings taken; events seen; chests opened.

### 15.11 The extended campaign

Not yet built: it waits for the second stage.

Past the final boss, the run goes on into endless worlds.

Every enemy carries a prestige artifact, so each world is harder.

Artifacts and curses are kept, and HP resets.

The deck goes back to `RUN_STARTER_SIZE` cards, half from the run's deck and half from the starting deck.

Today, beating the final boss ends the run, won.

### 15.12 What is built

**The first stage, the Sandbox:** `crates/run`'s core; fights that read the run (HP, the enemy's tier, Radiant and buffed cards); the Sandbox screens and device store; Economic artifacts and blessings; Combat artifacts and curses inside fights; real cards, with placeholder enemies, artifacts, blessings, events and curses.

**Friends' runs** ([[§15.14]]): the upload, the "Friends can see my dungeon runs" setting, the server's store and Play together's Runs tab; not their fights' replays.

**The second stage:** the Campaign, ghosts from real players, the extended campaign.

The designer's content replaces the placeholders: the Vainglorious Sovereigns' written encounters, behind the run's switch ([[§15.15]]).

**Measuring it:** `cargo jackioh run-sim` plays seeded whole runs with the AI in the player's seat at [[R747000]]'s skill, from level 1 with no artifact or curse unless `--level`, `--artifacts` and `--curses` set them (each refused when the content lacks it), and prints each kind of fight's, each act's and each tier's win rate, HP cost and turns, the elites apart ([[R3586001]]), the max HP at each boss, the rows reached, the fights on each run's route, the score by term (rows, wins, damage, healing, cards drawn, and what the boss percents and the curse percent add), the Embers (#3065, #3481) and the economy (the Coins and Tickets earned, the shops entered, what is held entering one, the cheapest shop card and the Remove, Radiant and buff prices charged): a guide to tuning the strawmen, not a target. A per-pull-request test holds the strawmen to wide win-rate bands at the tiny budget: tier 1's first fights stay clearly winnable, the final boss clearly hard and an elite harder than the normal fight at its tier ([[R3586000]], [[R3586001]]); a deliberate retune of the tiers moves the bands in the same patch. A second test holds the economy to wide bands in the same way: Coins and Tickets earned by a won run, the cheapest shop card affordable by a run's first shop, Remove, Radiant and buff payable over a run, and the score and Embers a run pays stay within a factor of two of the measured figures; a deliberate retune of the prices, the drops or the score row moves the bands in the same patch.

### 15.13 Open questions

These are the plan's DR13 open questions, not decided here:

- copies (as built, one of each card, and nothing deals a card the deck holds);
- the Buff's size and whether it repeats (as built, each buff is one Buff and a card can take more);
- the starting cards and starter artifacts;
- the prestige artifacts;
- ghost snapshots;
- the enemy tiers, `RUN_TIERS` and `RUN_ELITE_TIERS`, strawmen to tune against run-sim's table by tier ([[R3586000]], [[R3586001]]);
- tuning the strawmen, against [[§15.12]]'s `cargo jackioh run-sim`.

### 15.14 Friends' runs

A signed-in player's friends can follow the player's dungeon runs on Play together's Runs tab ([[§9.5]]). The server keeps what the player's client sent and folds nothing; each friend's browser folds a run itself.

**Sending.** While the player is signed in and "Friends can see my dungeon runs" is on, the client sends each run it plays: the run file ([[§15.2]]), the catalog version the run started on, when it started, whether it is over, and a summary of its own fold's numbers (the row reached, HP, the score, the curse points, the phase and the enemy faced). It sends at the run's start, after each fight and when the run ends, the whole run each time, and only while the tab's social socket is open, so a send never wakes the server ([[R6063304]]). A run past the server's cap stays on the device ([[R6063301]]).

**Keeping.** The server keeps each player's newest unfinished run and newest `RUN_SHARE_KEPT` finished ones, each for `RUN_SHARE_RETENTION_DAYS` after its last upload ([[R6063300]]). A friend, and only a friend while neither has blocked the other, lists them and reads one ([[R6063302]]).

**The setting.** "Friends can see my dungeon runs" is an account setting on the account page's Privacy & data, on until the player turns it off. Turning it off stops the sends and deletes every run the server kept ([[R6063303]]).

**The Runs tab.** Each friend's run in progress and recent runs, newest upload first, each saying where it stands or how it ended in its owner's numbers. Opening one folds its file in the browser on the content of the catalog version it started on, as a run kept on the device is folded ([[R3496000]]), and shows the map with the route taken, the deck, relics, blessings and curses, each fight's result and the score, all as the fold says. A file this build cannot fold shows as unavailable ([[R6063305]]). "Play this seed" opens the start screen with the run's seed typed in ([[R6063306]]).

**Not built.**

- A fight's replay. The server keeps and serves a fight's replay input beside its run (`PUT /api/runs/:runId/fights/:fight`), but the client sends none: a run's fight is never kept as a replay ([[R2706000]]), and the replay viewer opens a practice game kept on the device or an online match, not a replay input a friend sent. Until both are built, a friend sees each fight's result, not the fight.
- The daily run side by side with a friend's run on the same seed.
- The Campaign's runs, which are not built ([[§15.12]]); when they are, they are shared the same way.

### 15.15 The Vainglorious Sovereigns

The designer's encounters (`docs/vainglorious-sovereigns-set.md`, the held set of [[§8.16]]) play in a run whose setup asks for them (`RunSetup.sovereigns`, `?sovereigns=1` on the run's page); every other run is dealt, played and folded as before ([[R6063507]]). Their data is `crates/run/src/sovereigns.json`: the six Boss Auras, the Regenerating Deck, the Vainglory curse and the encounters, each with its number, kind, rarity, tiers, health and step on each tier, aura, deck by catalog id, opening rules and steps. An encounter with no deck is not written yet, and a loot room is no fight: neither is dealt ([[R6063502]]).

**The content.** The catalog's run content, plus the held set's cards in the pool as boss cards, its Obtainable Artifacts as relics that are cards, of the tier their rarity maps to (`RUN_ARTIFACT_RARITY_TIERS`), and the encounters ([[R6063502]]).

**The deal.** Each fight node draws an encounter of its kind standing on its tier, by `RUN_ENCOUNTER_WEIGHTS`, none twice while another is left, else a placeholder enemy ([[R6063503]]). It plays its tier's difficulty step, one higher for each Vainglory, up to its last and `RUN_ENCOUNTER_STEP_MAX` ([[R6063504]]). Fading One's starting Prison and Verity's three set Traps are not built, so their step 3 plays as their step 2.

**The fight.** Its aura is the enemy's handicap (mana curve, opening hand, draws, hand size, Coin), with the encounter's health and whole deck, its written deck's Tokens and held cards ([[R6063500]]), its artifacts in its zone, its step's Radiant cards and its opening rules as a deck order ([[R6063501]]). The human's relics that are cards are laid in its zone, Radiant once Smithed, and a Prepare is spent ([[R6063505]]).

**The campfire.** Comfy, Cozy or Cozy-comfy by act (`RUN_CAMPFIRE_TIERS`), with one free choice of Meditate, Rest, Smith, Forage and Prepare, each by `RUN_MEDITATE_REMOVE`, `RUN_REST_COSTS`, `RUN_SMITH_TIERS`, `RUN_FORAGE_TIERS` and `RUN_FORAGE_OFFERS`, and `RUN_PREPARE` ([[R6063506]]).

**Playing one headless.** `run_encounter_enemy` deals an encounter at a tier and step; a run state standing on a node that holds it gives `run_fight_setup`, and `run_fight_options` the game.
