## 18. Battlegrounds

Battlegrounds is a mode for 2 to 8 players, each a person or a bot. Every round each player builds a **warband** in a shop of their own, then the warbands fight each other in pairs, without input, until one player is left. No card and no rule of the card game knows about it, as none knows about a dungeon run ([[§15]]): the engine plays one automatic combat ([[R9249020]]), and `crates/run`'s module `battlegrounds` holds everything else, pure and folded from a seed and a log ([[R9249000]]). The design, and what the owner decided of it, is `docs/battlegrounds.md`; the cards' brief is `docs/battlegrounds-content.md`; the cards themselves are the files under `crates/run/src/battlegrounds/content/`, which are their own source of truth.

Every number is a constant of `crates/run/src/config.rs`. Those that set the game's pace and prices were tuned over simulated lobbies ([[R9264004]]); the live statistics say what to move next.

| Constant | What it holds | Where |
| --- | --- | --- |
| `BG_ATTACK_CAP` | The attacks and thaws after which a combat is a tie, for boards that cannot hurt each other (Indestructible, high Armor, a healer). Of 12,000 random five-a-side fights, the longest one a side won took 84: 100 | [[§18.8]] |
| `BG_OTHER_STEP_CAP` | The steps that are no attack (opening Spells, starts of combat, thaws, launches, Burn, perks) after which a combat is a tie, whatever its cards do (R9254008). Units that attack reach `BG_ATTACK_CAP` first: a turn Burns once: 300 | [[§18.8]] |
| `BG_QUIET_ATTACKS` | The attacks in a row that may leave every Unit as it was before a combat is a tie (R9264005): 30 | [[§18.8]] |
| `BG_HERO_HEALTH` | The hero health a combat's board shows when its warband names none: HERO_HEALTH | [[§18.6]] |
| `BG_SEATS_MIN` | Fewest seats of a lobby: 2 | [[§18.1]] |
| `BG_SEATS_MAX` | Most seats of a lobby: 8 | [[§18.1]] |
| `BG_TOP_PLACES` | The places that count as a top one, in the top 4 rate: 4 | [[§18.13]], [[§18.14]] |
| `BG_LANES` | Unit lanes, and backrow lanes behind them: 5 | [[§18.3]] |
| `BG_HERO_SECONDS` | Seconds to pick a hero: 30 | [[§18.1]] |
| `BG_SHOP_SECONDS` | Seconds of round 1's shop: 35 | [[§18.1]] |
| `BG_SHOP_SECONDS_STEP` | Seconds each later round's shop adds: 5 | [[§18.1]] |
| `BG_SHOP_SECONDS_MAX` | Most seconds of a shop, before an augment round's: 75 | [[§18.1]] |
| `BG_AUGMENT_SECONDS` | Seconds an augment round adds: 15 | [[§18.1]] |
| `BG_SHOP_SLOW_PERCENT` | A slow lobby's shop, in percent of its normal seconds: 150 | [[§18.1]] |
| `BG_SHOP_FAST_PERCENT` | A fast lobby's shop, in percent of its normal seconds: 60 | [[§18.1]] |
| `BG_COMBAT_SECONDS_MAX` | Most seconds a combat's playback takes: 25 | [[§18.8]] |
| `BG_GOLD_START` | Gold on round 1: 3 | [[§18.1]] |
| `BG_GOLD_STEP` | Gold each later round adds: 1 | [[§18.1]] |
| `BG_GOLD_MAX` | Most gold a round starts with, before what cards and augments add: 10 | [[§18.1]] |
| `BG_TIER_MAX` | The top tavern tier: 6 | [[§18.2]] |
| `BG_SHOP_UNITS` | Units a shop shows, by tavern tier from 1: [3, 4, 4, 5, 5, 5] | [[§18.2]] |
| `BG_TIER_COST` | Gold to reach tiers 2 to 6: [5, 7, 9, 10, 11] | [[§18.1]] |
| `BG_TIER_COST_STEP` | What each round waited takes off the next tier: 1 | [[§18.1]] |
| `BG_POOL_COPIES` | Copies of each Unit in the lobby's pool, by the Unit's tier from 1: [16, 15, 13, 11, 9, 7] | [[§18.2]] |
| `BG_BACKROW_SLOTS` | Open backrow slots, by tavern tier from 1: [1, 2, 2, 3, 4, 5] | [[§18.4]] |
| `BG_BACKROW_UNITS` | Units that fit in a backrow at a time, in a fight too: 2 | [[§18.3]] |
| `BG_UNIT_PRICE` | Gold a Unit costs when its entry names no price: 3 | [[§18.2]] |
| `BG_SELL_PRICE` | Gold a sold Unit pays: 1 | [[§18.2]] |
| `BG_REFRESH_PRICE` | Gold a refresh costs: 1 | [[§18.2]] |
| `BG_HAND_MAX` | Cards a hand holds: 10 | [[§18.2]] |
| `BG_FUSE_COPIES` | Copies that fuse into a Radiant one: 3 | [[§18.3]] |
| `BG_RADIANT_FACTOR` | What a Radiant copy multiplies its entry's stats by: 2 | [[§18.3]] |
| `BG_FIND_OPTIONS` | Cards a find offers: 3 | [[§18.3]] |
| `BG_HERO_OPTIONS` | Heroes each player picks from: 4 | [[§18.6]] |
| `BG_AUGMENT_ROUNDS` | The rounds that open with an augment offer: [3, 6, 9] | [[§18.7]] |
| `BG_AUGMENT_OPTIONS` | Augments an offer holds: 3 | [[§18.7]] |
| `BG_AUGMENT_TRIBE_ROUND` | From this round a tribe augment is offered only to a warband that fields the tribe: 6 | [[§18.7]] |
| `BG_AUGMENT_TIER_WEIGHTS` | The weights of a lobby's three augment tiers | [[§18.7]] |
| `BG_AUGMENT_WEIGHT` | How often an augment is drawn against the others of its tier, unless its entry says another number: 100 | [[§18.7]] |
| `BG_DAMAGE_CAPS` | The most damage a combat deals, by the last round it holds for: [(3, 5), (7, 10)] | [[§18.9]] |
| `BG_DAMAGE_CAP_LATE` | The most damage after `BG_DAMAGE_CAPS`' rounds: 15 | [[§18.9]] |
| `BG_DAMAGE_UNCAPPED_ALIVE` | With this many alive or fewer, damage has no cap: 4 | [[§18.9]] |
| `BG_TOKEN_TIER` | The tier a survivor that is no Unit of the pool counts as: 1 | [[§18.9]] |
| `BG_REMATCH_ROUNDS` | The rounds a past opponent is avoided for, by players alive at least: [(5, 3), (4, 2), (3, 1)] | [[§18.9]] |
| `BG_ROUNDS_MAX` | The round after whose combat a game ends, ranking the living by Health: 30 | [[§18.1]] |
| `BG_HEALTH_FLOOR` | Health a card or augment may take a hero down to: only a combat puts a player out (BG10): 1 | [[§18.9]] |
| `BG_ACTIONS_MAX` | Actions a seat may take in one shop, Ready and conceding apart: far more than its clock has time for, so what it stops is a script: 300 | [[§18.1]] |
| `BG_RIVAL_RESULTS` | Another seat's latest results a view shows (BG10): 3 | [[§18.1]] |
| `BG_NESTED_MAX` | How deep one effect may set off Cries and tavern spells inside another, so two that set each other off end: 3 | [[§18.3]] |
| `BG_COMBAT_SEEDS` | A combat's own seed is a draw below this, so no player's client is sent the lobby's: 1000000000 | [[§18.8]] |
| `BG_PUZZLE_FIGHTS` | The fights a puzzle is judged over, and the most it may name: 100 | [[§18.15]] |
| `BG_PUZZLE_NUMBER_MAX` | The most gold, Armor, tavern spells cast, free refreshes or gained stats a puzzle's position may write: 999 | [[§18.15]] |
| `BG_PUZZLE_SOLVE_MOVES` | The longest answer the solver looks for unless told otherwise: 9 | [[§18.15]] |
| `BG_PUZZLE_SOLVE_STEPS` | The actions it tries: 1,000,000 | [[§18.15]] |
| `BG_PUZZLE_SOLVE_FIGHTS` | The fights it fights: 200,000 | [[§18.15]] |
| `BG_PUZZLE_ANSWERS_SHOWN` | The answers its report writes out: 10 | [[§18.15]] |
| `BG_PUZZLE_LOBBY_SEATS` | The bots of a lobby a puzzle is taken from: 4 | [[§18.15]] |
| `BG_PUZZLE_UNITS_LEAST` | The fewest Units the enemy of a generated puzzle fields: 2 | [[§18.15]] |
| `BG_PUZZLE_ENEMY_ROUNDS` | The rounds that enemy is taken from, the position's own first: 2 | [[§18.15]] |
| `BG_PUZZLE_CLOSE_FIGHTS` | The fights of the strongest bot's own turn an enemy is chosen by: 20 | [[§18.15]] |
| `BG_PUZZLE_CLOSE` | The fewest and the most of them it wins: (1, 19) | [[§18.15]] |
| `BG_PUZZLE_ANSWERS_MOST` | The most different warbands that answer a generated puzzle in the fewest moves: 3 | [[§18.15]] |
| `BG_PUZZLE_LANES_PERCENT` | Of the swaps of two Units in an answer, the percent that must miss for its lanes to be a lesson: 50 | [[§18.15]] |
| `BG_PUZZLE_RATING_PER_MOVE` | What each move past the tier's fewest adds to a generated puzzle's rating: 100 | [[§18.15]] |
| `BG_PUZZLE_RATING_PER_DOUBLING` | What each doubling of the turn's states adds: 25 | [[§18.15]] |
| `BG_PUZZLE_RATING_PER_ANSWER` | What each different answer past the first takes off: 50 | [[§18.15]] |
| `BG_PUZZLE_DEAL_EASY` | How an Easy puzzle is made: 2 or 3 moves, from rounds 3 to 5, with 1 refresh, 5 Units a shop and 4 cards in hand at most; and what a seed may search | [[§18.15]] |
| `BG_PUZZLE_DEAL_MEDIUM` | A Medium one: 4 to 6 moves, rounds 2 to 4, 1 refresh, 4 Units a shop, 3 cards in hand | [[§18.15]] |
| `BG_PUZZLE_DEAL_HARD` | A Hard one: 7 to 9 moves, rounds 2 and 3, 1 refresh, 2 Units a shop, 1 card in hand | [[§18.15]] |
| `PUZZLE_BG_POOL_TIER` | The puzzles of a tier the server's pool holds before it stops making more, a strawman: 60 | [[§18.15]], [[R9973000]] |
| `PUZZLE_BG_GENERATE_PER_PASS` | The seeds a pass of that pool runs for a tier that is short, a strawman: 2 | [[§18.15]], [[R9973000]] |
| `BG_BOT_NOISE` | By strength from 1, how much a card's worth is misjudged by at most: [420, 220, 70, 50, 0] | [[§18.11]] |
| `BG_BOT_AUGMENT_MOST` | The most an augment's worth moves a bot: 40 | [[§18.11]] |
| `BG_BOT_TASTE_HERO` | What a bot of any strength likes a hero for its own sake, at most: 40 | [[§18.11]] |
| `BG_BOT_TASTE_AUGMENT` | The same of an augment: 115 | [[§18.11]] |
| `BG_BOT_TASTE_TRIBE` | What a Unit of the tribe a bot leans to is worth to it on top: 40 | [[§18.11]] |
| `BG_BOT_CARE` | By strength, the percent it sees of what a card does beyond its stats, tier and copies: [25, 40, 55, 70, 100] | [[§18.11]] |
| `BG_BOT_TIER_LAG` | By strength, the rounds after `BG_BOT_TIER_ROUNDS` it wants each tier: a clumsy one rushes them: [-1, -1, 0, 0, 0] | [[§18.11]] |
| `BG_BOT_ORDERS_FROM` | The weakest strength that swaps augments, and that orders its lanes: 3 | [[§18.11]] |
| `BG_BOT_FREEZES_FROM` | The weakest strength that freezes a shop, and refreshes with gold it cannot spend: 4 | [[§18.11]] |
| `BG_BOT_SHOP_BUDGET` | Actions a bot takes in one shop at most: 80 | [[§18.11]] |
| `BG_BOT_PICKS_KEPT` | The last of them, kept for picks that are open: 20 | [[§18.11]] |
| `BG_BOT_TIER_ROUNDS` | The round from which a bot wants tiers 2 to 6: [3, 5, 7, 10, 12] | [[§18.11]] |
| `BG_BOT_STAT` | A point of Attack or Health: 10 | [[§18.11]] |
| `BG_BOT_GOLD` | A gold: 15 | [[§18.11]] |
| `BG_BOT_TIER_WORTH` | A Unit's tier, over its stats: 15 | [[§18.11]] |
| `BG_BOT_BODY` | A body on an empty lane: 30 | [[§18.11]] |
| `BG_BOT_SLOT` | What a Flexible that opens the backrow to one more Unit is worth on top, with every lane taken: 60 | [[§18.11]] |
| `BG_BOT_CARD` | A card not known yet: a random one, and what each tier of it adds: (30, 40) | [[§18.11]] |
| `BG_BOT_PAIR_WORTH` | The second copy of a Unit: 70 | [[§18.11]] |
| `BG_BOT_KIN_WORTH` | Each Unit fielded that shares its tribe: 8 | [[§18.11]] |
| `BG_BOT_WORDS_WORTH` | Words that act in a fight, by its tier: a Death, an aura: 12 | [[§18.11]] |
| `BG_BOT_PIECE` | A Starship Piece's own stats again, and its own keywords', in percent: they fight once more in its Starship: (150, 200) | [[§18.11]] |
| `BG_BOT_HEALTH` | A point of the hero's Health or Armor: 6 | [[§18.11]] |
| `BG_BOT_TRAP` | A Trap in a close fight: 20 | [[§18.11]] |
| `BG_BOT_CLOSE` | How far apart two seats' streaks and tiers are for their fight to be called close: 4 | [[§18.11]] |
| `BG_BOT_GIANT` | The Attack and Health of the best Unit an enemy has, by round, as lobbies of bots have it (from round 17, lobbies whose heroes have 80 more Armor): [5, 6, 8, 10, 12, 15, 17, 23, 30, 38, 48, 59, 73, 88, 105, 129, 129, 144, 169, 196, 224, 256, 291, 328, 368, 398, 437, 480, 545, 564] | [[§18.11]] |
| `BG_BOT_POISON` | Of that Unit, the percent a Poisonous one destroys: 45 | [[§18.11]] |
| `BG_BOT_BEHIND` | In percent, what a trick for one fight is worth to a seat that is behind: 125 | [[§18.11]] |
| `BG_BOT_LEADS_SMALL_FROM` | The weakest strength that sends its smallest Unit first when it is ahead: 4 | [[§18.11]] |
| `BG_BOT_STAY` | The rounds a Unit is expected to stay: 3 | [[§18.11]] |
| `BG_BOT_GAME` | The round a game is expected to last to: 13 | [[§18.11]] |
| `BG_BOT_LOOK` | What a card must be worth over its price to be bought before the shop is refreshed: 50 | [[§18.11]] |
| `BG_BOT_REPLACE_MARGIN` | How much better than the weakest Unit a card must be to take its lane: 25 | [[§18.11]] |
| `BG_BOT_HAND_FULL` | Cards in hand from which a bot sells even one of a pair it cannot play: 8 | [[§18.11]] |
| `BG_BOT_DANGER` | Health and Armor from which a bot on a losing streak puts off its next tier: 12 | [[§18.11]] |
| `BG_BOT_TRIGGERS` | How often a trigger comes up, in tenths of a round | [[§18.11]] |
| `BG_BOT_PLAYS` | The cards a shop is expected to see played: 4 | [[§18.11]] |
| `BG_BOT_KEYWORDS` | A keyword's worth on a Unit: flat, and for each point of its Attack | [[§18.11]] |
| `BG_BOT_LANE_STEP` | Each lane further right is worth this percent less to a Unit's first attack: 4 | [[§18.11]] |

### 18.1 The round

- **Before the first round** each player is offered `BG_HERO_OPTIONS` heroes and picks one ([[§18.6]]).
- **A round** is a shop and then a combat, in this order: its pairs are drawn ([[§18.9]]); gold is dealt; what was put off to this round happens; "start of turn" rules run; the shop is filled; an augment is offered on its rounds ([[§18.7]]); players shop; the shop closes; "end of turn" rules run; unspent gold is lost; the warbands fight; damage lands; the dead are placed; "won", "lost" and "died" rules run; Traps are discarded; the next round starts.
- **Chance** ([[R9249010]]) comes from the lobby's seed and from a salt the host adds to each step as it happens, so nothing a player has seen says what comes next. The log holds the salts, and folds to the same game.
- **No clock in the rules.** A phase ends when the host says so: when its time is up, or once every person still playing their seat is there and Ready ([[R9256000]]). The time is `BG_HERO_SECONDS` for the heroes and, for a shop, `BG_SHOP_SECONDS` and `BG_SHOP_SECONDS_STEP` more each round up to `BG_SHOP_SECONDS_MAX`, with `BG_AUGMENT_SECONDS` more on an augment round. A custom lobby may be slow or fast: its shops, and nothing else, take `BG_SHOP_SLOW_PERCENT` or `BG_SHOP_FAST_PERCENT` of that ([[R9258001]]). **The shop's time starts after the combat has been watched**, never during it: a combat's time is its longest fight's playback, `BG_COMBAT_SECONDS_MAX` at most.
- **An action names what it acts on**: the card, hero or augment, and for Ready the round and phase, so one that arrives late is refused rather than done to something else. A player may take `BG_ACTIONS_MAX` actions a shop, and on the server `BG_ACTIONS_PER_SECOND` a second ([[R9265002]]).
- **What a player leaves open is settled for them** as the phase ends ([[R9249000]]): the first hero, the first augment, the first card of each find.
- **Gold** is `BG_GOLD_START` on round 1 and `BG_GOLD_STEP` more each round, `BG_GOLD_MAX` at most.
- A game still going after round `BG_ROUNDS_MAX` ends there, the living ranked as the dead are.

### 18.2 The shop and the pool

- **A shop** holds `BG_SHOP_UNITS` Units by tavern tier, one tavern spell and one backrow card, each of the player's tier or lower. A refresh costs `BG_REFRESH_PRICE` and deals a new one. A frozen shop is kept for the next round, its empty places filled.
- **A Unit** costs `BG_UNIT_PRICE` and sells for `BG_SELL_PRICE`. A bought card goes to the hand (`BG_HAND_MAX`) and is played from it; an empty hand keeps its place with one card-sized "Hand empty" outline ([[R10443000]]). A Field Spell sells for `BG_SELL_PRICE` too, from the hand or the backrow ([[R9941000]]).
- **The tavern tier** goes up by one for gold (`BG_TIER_COST`), `BG_TIER_COST_STEP` less for each round it waits. Players read "tier up": "upgrade" is the old word for Buff ([[R1320]]).
- **One pool for the lobby** ([[R9249001]]): `BG_POOL_COPIES` copies of each Unit by tier, whatever the number of players. A copy is in the pool, a shop, a find, a hand or on a board, and goes back when it is sold, passed over or its player goes out. Tavern spells and backrow cards are not counted.

### 18.3 Units, tribes and Radiant copies

- **A Unit's entry** is content over a card of the catalog: its tier, tribes, Attack, Health, text and shop rules. In combat it is that card, with its own script and the entry's numbers, which hold however it comes to stand there ([[R9251000]]). A card whose combat text changes for the mode, and a card made for it, is a card of the Battlegrounds set, which nothing of the card game reaches ([[R9249052]]).
- **Tribes**: Human, Felinor, Plagiarized, Fleet and Beast, the same five in every game, and All: a Unit of every one ([[R9946000]]). A Unit may have several, all or none. The last two are tags of the card game too, no tribes of it ([[R10226000]]). A Unit has its tribes in combat too ([[R9251001]], [[R9253003]]), the ones an augment gave it among them ([[R9255003]]). One given Starship Piece is Fleet too ([[R9965004]]). A Unit is All when its entry says so, or as soon as it holds all five others, however gained: it counts as each of the five everywhere, shows one All chip in place of five, and is the tribe its player fields most only when every Unit they field is.
- **Its words are the mode's own** ([[R9964000]]): plain, on one or two short lines, with no word that means nothing here. They stand in the content files over the card's, and hold for tavern spells, backrow cards, hero powers and augments too.
- **Lanes** are the card game's five ([[§3]]). In the shop a Unit moves between them freely. A Unit with **Flexible** or Flying may stand on an open backrow slot instead, `BG_BACKROW_UNITS` of them at a time ([[R9948000]]). Units beside each other are in one row; "leftmost" goes by lane, both rows together, the one in front first ([[R9948002]]). Each takes one: no Unit of the mode is GIGA ([[R9251002]]).
- **Nine keywords are not in the mode**: Immutable, Lifesteal and Rush ([[R9944000]]), Deft, Evasive, Frenzy, Pierce and Trample ([[R9968000]]), and Immune to Spells ([[R9964002]]). No card has, gives or names one, and a card a combat draws from the catalog fights without them.
- **A random combat keyword** is Taunt, Divine Shield, Reborn, Windfury, Cleave or Poisonous (`SKIRMISH_KEYWORD_POOL`), in a shop and in a combat, and never one the Unit has ([[R9968000]]).
- **A Radiant copy** ([[R9249002]]) is made of `BG_FUSE_COPIES` copies of a Unit across hand and board, at once, however each came to be: bought, found, added or Created, tokens too. Its base numbers are `BG_RADIANT_FACTOR` times the entry's, it wears the card's Radiant face, and it keeps everything the copies gained for good. It goes to the hand. Playing it gives a find of `BG_FIND_OPTIONS` Units of the tier above the player's own when it was made, `BG_TIER_MAX` at most. A Radiant copy never fuses. A shop's Unit that would complete a set says so ([[R9260000]]).
- **Shop rules** are data: when (a Cry, a sale, a purchase, the start and end of the shop, and so on) and what (from one vocabulary of effects). Units, tavern spells, hero powers and augments share both. A text calls the shop's start "Start of shop" and its close "End of shop" ([[R9249004]], [[R9964000]]). A card in the backrow can make those of a player's cards run an additional time ([[R9254005]]).
- **A Unit summoned in the shop is Created**: it is no copy of the pool's and sells for `BG_SELL_PRICE` ([[R9941000]]), and it fuses as any copy does ([[R9249002]]). A card added to the hand is an ordinary copy.
- **A Unit another eats** leaves the board, and its copies go back to the pool; the eater remembers it ([[R9253004]]). One eaten out of the shop gives its eater its Attack and Health ([[R9965003]]).
- **A Vanilla Unit** has lost its text and keeps its stats, its tribes and its gains ([[R9255002]]).
- **A find** goes to the hand and what is passed over to the pool, unless its text says otherwise ([[R9255004]]).
- **A Dormant Unit** holds its lane and joins no combat until its rounds are over.
- **Equip** ([[R9252000]]): a card with it is played onto an empty lane as a Unit, or onto a Unit of yours, which it joins for good. The Unit gains the card's stats, keywords and tribes, and the card's Cry happens to it.
- **A number a card raises shop by shop** is handed to its script as the combat starts, and nothing the combat does to it comes back ([[R9252001]]).

### 18.4 The backrow

- **Slots** open with the tavern tier: `BG_BACKROW_SLOTS`. A card may be set over another, which is lost. A Unit that stands on one ([[R9948000]]) gives way to no card.
- **A Trap** is armed for the next combat only and discarded after it, sprung or not ([[R9249003]]). **Field Spells and Field Traps** are permanent, and a Field Trap is hidden again and may spring again in every combat ([[R9254001]]).
- **A Field Trap** has one rule: it stays, it springs once each combat when its moment comes, and it is set again for the next. Its numbers are multiples of its player's tavern tier, and its moment is one most combats have ([[R9947000]]).
- One Trap or Field Trap of each name at a time. A Trap armed in secret does not count: a refusal would name it.
- **A Field Spell sells** for `BG_SELL_PRICE`, from the hand or the backrow. Selling one sets off nothing ([[R9941000]]).
- **No Trap prevents a player from going out.** One may turn a lost combat into a tie or a win; none stops the damage of a lost one or touches Health or Armor ([[R9254002]]).
- **Two Traps pay after the combat**, in the next shop: Shadowstep and Insurance Fraud ([[R9254003]]).

### 18.5 Tavern spells

A tavern spell is bought with its price and cast from the hand for nothing, in the shop. One that says "next combat" changes the warband that fights, or is cast by it as the combat starts ([[R9254000]]), and nothing after it. One may aim at a Unit in the shop: Rain Check keeps it for the next shop at a lower price ([[R9254004]]). One that wants a kind of Unit says which when it is refused, as an aimed hero power and Cry do ([[R10354000]]). A Unit wears one Scandalous Top Hat ([[R9254006]]). None ever fuses. A **token** spell, such as Normal Grape, is given by a card that names it and by nothing else: no shop, find or random cast draws it ([[R9251005]]). A spell a player casts from hand counts as played this game ([[R9253005]]).

### 18.6 Heroes

A hero has a power and its own Armor. A player starts on `BG_HERO_HEALTH` Health and that Armor, which damage takes first. A power is passive or has a price, and is used once a round unless it says otherwise. Two players may have the same hero. There are 16. What a power does in a combat goes there with the warband, as an augment's does ([[R9255000]]).

### 18.7 Augments

- Offered as the rounds of `BG_AUGMENT_ROUNDS` start: a player picks 1 of `BG_AUGMENT_OPTIONS`. Each option may be swapped once, for nothing. The offer comes before anything else in the shop, and can be put aside to look at the board ([[R9260001]]).
- **The tier is the lobby's** ([[R9249008]]): one sequence of Silver, Gold and Prismatic, a tier for each of those rounds, is drawn as the game starts, by `BG_AUGMENT_TIER_WEIGHTS`. The options are each player's own.
- **The tier always holds** ([[R9249008]]): a swap gives an augment of the tier of the one swapped. No two options of an offer are of one category, economy never stands beside streak, and an augment a player has been shown is not shown to them again, a swap's included, as long as the tier has one to show that way. When it has not, those rules give way in that order. One already picked, or on the screen, is never shown. From round `BG_AUGMENT_TRIBE_ROUND` a tribe augment is shown only for a tribe the player fields.
- There are 36, 12 a tier.
- **They grow** ([[R9949000]]): one that gives stats, Armor or gold has one number, which follows the tavern's tier, the combats won, or the wins or losses in a row. Its text says that number as it is for the player now.
- **Few are about tribes** ([[R9949001]]): two, drawn less often than the others, so that at most a third of players are shown one in a game.

### 18.8 Combat

One combat is a function of its two warbands and a seed, played by the card game's own engine and scripts as one turn in which nobody acts ([[R9249020]]).

- **Who stands behind.** A Unit with Flexible or Flying that finds its row full stands in the backrow, while fewer than `BG_BACKROW_UNITS` Units do ([[R9948000]]). Past that it is as if the backrow were full.
- **Who attacks.** The side with more Units attacks first, the seed deciding between equals. The sides alternate. A side's Units attack in lane order, on one lane the one in front first ([[R9948001]]), and round again, one Unit a turn with all the attacks it has; a Unit that cannot attack is passed by, and a Frozen one thaws instead ([[R9249021]]).
- **Charge** in this mode reads "Attacks at the start of combat." Once both sides' start-of-combat texts have run, each Unit with Charge attacks once, the first side's in lane order and then the other's, and keeps its place in the usual order ([[R9944001]]). One that arrives during the fight does so before the next turn to attack ([[R9944002]]).
- **Whom.** A random enemy Unit among those [[§4.2]] lets it attack, so Taunt comes first. The Units in front protect none behind them ([[R9948001]]). Heroes are not in the fight. A Unit that Flying puts out of reach is attacked once nothing else is left ([[R9249022]]).
- **Attacks are declared**, so Traps spring on them as they do in a game.
- **It is all one turn**: "this turn" lasts the combat, "once per turn" is once in it, and Toxic and Dormant never tick. Burn ticks once after its side's turn to attack ([[R9253001]]). A random Unit comes from the whole catalog, as in a game.
- **Before the first attack** each side casts the "next combat" Spells its player cast in the shop, then runs its start-of-turn text once, the first side's first ([[R9254000]]).
- **A Starship waits off the board** ([[R9253000]]): each side's Starship Pieces that die are set aside, and fuse, at half their Attack and Health each ([[R9264002]]), into one Starship that launches free once that side has no Unit left, or sooner if a card says so. It takes 3 pieces, or one that waited before the combat ([[R9264002]]). One that is due launches before the next attack, a Windfury's second included. With every zone taken it lands on a pile ([[R9255005]]). Once a combat for each side; one a card asks for is a copy, and leaves the pieces waiting ([[R9264003]]). What a player's Starship has gained for good it has over its pieces ([[R9965002]]).
- **A hero power or an augment** that acts in a combat acts between its steps, each time as a step of its own ([[R9255000]]): one that starts it, right after its side's start-of-turn text; One More Chance, after the Starship ([[R9255001]]).
- **Two Units on one lane**: Bunk Bed lays a Unit from the hand beneath the one of lane 1. It fights once it is uncovered, as a carried Unit does in the card game, and is no Unit of the board: its death is not the board's.
- **A combat ends** when a side has no Unit left and no Starship waiting, and the other wins; when no Unit can attack, or after `BG_ATTACK_CAP` attacks and thaws, or after `BG_OTHER_STEP_CAP` steps that are no attack, or once `BG_QUIET_ATTACKS` attacks in a row changed no Unit ([[R9264005]]), it is a tie ([[R9249023]], [[R9254008]]).
- **Nothing in it lasts** ([[R9249005]]) but what a card gives "for good" ([[R9965000]]): both warbands are afterwards as they were when the shop closed. The shop is told only who won, the survivors, whose tiers make the damage, and which Units attacked and which died. A Unit that became another in it is still the one of its lane.
- **A copy made in combat** has its entry's numbers on the face it wears and the gains of the Unit it copied, never its own ([[R9252002]]).
- **What returns the dead** never returns another of its own name ([[R9251003]]), so a combat ends.
- **The server decides and the client plays it again** from the same input. The result carries a hash of the last board, so a client knows whether what it showed is what happened: when it is not, the player sees the server's result alone. The playback fits the time the server gives the combat ([[R9261000]]), slowest at its first and last blows ([[R9952000]]), with no time for a step in which nothing is seen to happen and each effect drawn from the card behind it ([[R10317002]]), and its music follows how intense the fight is at each step ([[R9953001]]). Its board shows nothing that only the card game has ([[R10317000]]), its log has the mode's words ([[R10317001]], [[R10354001]]) and tells the whole fight, a skipped one too ([[R10337000]]), each thing once the board shows it ([[R10354002]]), and a card it holds up covers no lane on a phone ([[R10317004]]). The board says over a Unit what a card did to it ([[R10354003]]), and a Sack shows the Unit in it ([[R10354004]]).

### 18.9 Damage, pairs and places

- **Damage** ([[R9249007]]): the loser takes the winner's tavern tier plus the tier of each of its surviving Units, a Unit of no entry counting `BG_TOKEN_TIER` and a Starship its owner's tavern tier ([[R9264001]]). It is at most `BG_DAMAGE_CAPS`' number in those rounds and `BG_DAMAGE_CAP_LATE` after, with no cap once `BG_DAMAGE_UNCAPPED_ALIVE` or fewer players are alive. A tie hurts nobody. A fight says what its damage is made of and what it leaves the loser, so the screen adds up nothing of its own ([[R9261001]]): it gathers the survivors' stars and the tavern's into that number, on the fight's own board ([[R9952001]]), or says that a ghost takes nothing ([[R10317003]]). A fight whose time is over still ends on that result ([[R10353000]]).
- **Pairs** ([[R9249006]]): while nobody is out, everyone meets everyone before anyone twice. After that the pairs that repeat the fewest of each player's last `BG_REMATCH_ROUNDS` opponents, the seed choosing among equals. The opponent is known from the start of the shop.
- **A ghost** stands in when the number alive is odd: a copy of the warband of the player who went out last, or, when nobody has, of a living player's. A ghost deals damage and takes none, and scores nothing.
- **Places** ([[R9249007]]): a player at 0 Health or less is out, in the lowest place left. Players who go out together rank by Health, then by the tiers they fielded, then by the seed, so no place is shared. A player reads a Health below 0 as 0 ([[R10354005]]). A player who concedes is out at once, in the lowest place left.

### 18.10 What a player sees

A player sees all of their own seat, but for a Trap an effect armed in secret. Of the others they see the hero, Health, Armor, tavern tier, streak, the tribe they field most, their results and their place, and who they face next. No answer holds another player's board, hand, shop, gold, finds, augment offer or backrow, or how many copies the pool has left ([[R9249009]]). A player who is out of a game that goes on watches the living, one at a time, each as that player sees their own seat, and can do nothing to the game ([[R9939000]]). A friend of someone who plays may watch in the same way, `SPECTATE_DELAY_MS` late ([[R9939001]]). Once the game is over, everyone sees each seat's last warband and its augments ([[R9261002]]). A bot the host of a custom lobby seated says it is one; nothing says so of any other ([[R9258002]]). A card wears its catalog card's art and prints its entry's words, with its tier in the place of its Cost ([[R9260002]]), on a fight's board too ([[R9952002]]), and each of its terms is explained as this mode plays it ([[R9945000]]). A Starship Piece on the board counts those a Starship takes ([[R9945001]]), and says what the Starship has gained ([[R9965002]]). Its Attack and Health are marked buffed or nerfed against what this mode prints for it, in a fight too ([[R10022000]]). A card of the player's own says whether the tavern takes it ([[R9950001]]). While an augment makes their Field Spells and Field Traps Radiant, each looks and reads so wherever their view has it ([[R10318000]]). A name on a Unit's portrait is whole, and an option of a pick has its words in sight ([[R10318001]]).

The cosmetics each player owns and has equipped show too ([[§14.2]]): the server freezes them as the game starts ([[R9962000]]) and tells a player a card's only once it has shown them that card ([[R9962001]]). They dress a player's own cards, the tavern and each side of a fight, and give way wherever they would cover what a card says ([[R9962002]]).

### 18.11 Bots

- **What a bot is**: a policy over the actions a person has, by rules of thumb. It reads what [[§18.10]] shows its seat and nothing else, and draws its mistakes from that too ([[R9250000]]). It is never the card game's search AI (`crates/ai`), and never plays a fight out to see who wins.
- **Strengths** ([[R9250001]]) are 1 to 5: one policy, on the same rules and the same view, that misjudges less (`BG_BOT_NOISE`) and sees more of what a card does (`BG_BOT_CARE`) as it rises. From `BG_BOT_ORDERS_FROM` a bot swaps augments and orders its lanes, and from `BG_BOT_FREEZES_FROM` it freezes a shop.
- **A shop** takes a bot at most `BG_BOT_SHOP_BUDGET` actions, the last `BG_BOT_PICKS_KEPT` of them for finds and offers still open, and ends in Ready.
- **Worth** is in tenths of a point of Attack or Health, read off the shop rules, the keywords and the words a Unit has, never off a card by name. Every trigger is either priced in `BG_BOT_TRIGGERS` or directly handled where it fires, as `bg11_every_trigger_has_a_worth_to_the_bots` lists. A Starship Piece is worth its own stats and keywords in part again (`BG_BOT_PIECE`), since its Starship launches ([[R9253000]]). What a script gives for good is worth what its entry says a combat leaves ([[R9965006]]). A card that ignores size is worth a share of the best Unit an enemy has by that round ([[R9966001]]). A find is never worth less than nothing: being offered cards is worth at least the option over them ([[R10483000]]).
- **Taste** ([[R9264000]]): a bot likes some heroes and augments for their own sake, and leans to one tribe all game, whatever its strength, so the best do not all choose alike.
- A person who leaves is played by a bot from the next shop on, once their socket has been gone for the card game's disconnect grace, and has the seat back the moment they return ([[R9256001]]). A seat that changes hands is not Ready until its new player says so. The bot is of strength `BG_TAKEOVER_STRENGTH`, the middle one.

### 18.12 What is built

- The rules, the combat, a first pool of cards, a plain bot and `cargo jackioh battlegrounds sim` (issue #9249).
- The Humans and Felinors (issue #9251).
- The Plagiarized Units, the Units of no tribe, and Equip (issue #9252). Tatches the Totem, which counts as every tribe, came with issue #9264.
- The Fleet and the Beasts, and the Starship in combat (issue #9253).
- The rest of the backrow and the tavern spells (issue #9254).
- All 16 heroes and 36 augments (issue #9255).
- The bots of [[§18.11]] (issue #9250).
- The live lobby on the server (issue #9256): its clocks ([[R9256000]]), its socket ([[R9256004]]), its restarts ([[R9256002]], [[R9256003]]) and a person's one game ([[R9256005]]). A developer can start one with seven bots.
- Custom lobbies on the server (issue #9258): a host, 2 to 8 seats of people and bots, a pace and invites ([[R9258000]]), and a start that gives the lobby back after the game ([[R9258003]]). They count for nothing ([[R9258004]]), and `BG_LIVE_GAMES_MAX` caps the live games of every kind ([[R9258005]]).
- Ranked, on the server ([[§18.13]], issue #9257).
- Playing with no account (issue #10421): the unranked queue, the custom lobbies and the door, while guest play is on ([[R10421003]], [[R10421004]]).
- Statistics and rewards, on the server ([[§18.14]], issue #9259). Their pages are the leaderboard and the statistics below ([[R9263000]], [[R9263001]]).
- The hero pick, the shop, the augment pick and the find in the browser, against bots with no server, at `/dev/battlegrounds` in the dev and e2e builds (issue #9260).
- The shop as one board that fills any window, with its motion ([[R9950000]], issue #9950).
- The fight's pace, its damage told on its board, and the motion between it and the shop ([[R9952000]], [[R9952003]], issue #9952).
- The fight played back, its damage and the final places in the browser, on the same page (issue #9261).
- The online mode in the browser (issue #9262): its door, the ranked queue and its result, custom lobbies, the live game and how to play, shown only where the server says the mode is on ([[R9262000]]).
- A portrait of their own for each of the 16 heroes, whose face follows their seat ([[R9951000]]) (issue #9951).
- The leaderboard's page ([[R9263000]]) and the statistics, on their tab of `/stats` with the player's own ([[R9263001]], [[R9263002]], [[R10561000]]), under the same switch (issues #9263 and #10561).
- The mode's cards, heroes and augments in the Almanac, on a tab of their own ([[R10561001]], [[R10561002]], issue #10561).
- The whole path in a browser against the real server, on an end-to-end server's own clocks ([[R9265000]]), and a load test of the live lobbies on production's half a CPU, which holds the cap on them ([[R9258005]]) (issue #9265).
- The balance pass (issue #9264): the numbers, and the daily check that holds the mode to its targets ([[R9264004]]), and the second one, which adds what a comp is held to ([[R9957000]], issue #9957).
- Watching the players who are left, once out ([[R9939000]]), and a friend's game from the friends tab ([[R9939001]], issue #9939), in the online mode.
- The cards' voices and the shop's sounds (issue #9967): who speaks, how often ([[R9967000]]) and in what turn ([[R9967001]]).
- The bartender (issue #9954): the same one in every lobby ([[R9954000]], [[R10344000]]), in one recorded voice ([[R10344001]]), what they say and when ([[R9954001]]), and the press that quiets them ([[R9954002]]).
- The title screen's hand, Battlegrounds cards as often as the player plays the mode ([[R9961000]]).
- Each player's cosmetics, on their cards, the tavern, the fight and the final screen ([[R9962000]], [[R9962002]]) (issue #9962).
- Bots' games played every day on three of GitHub's runners (issue #9956): what they say together ([[R9956000]]), and one issue of what is broken ([[R9956001]]). They reach no statistics page.
- Ten cards that beat a bigger warband by a trick, how often the smaller side wins ([[R9966000]]), and the bots that play them ([[R9966001]]) (issue #9966).
- The fuzz wave (issue #10731): random-action lobbies with forged refusals among them, holding every step to the log's fold ([[R9249000]]), the pool's wholeness ([[R9249001]]), singly awarded places and each recorded result to its fight ([[§18.9]]) and rival-view secrecy ([[R9249009]]). The daily super run plays the day's lobbies, new ones each week past the first shard's ([[R6079000]], [[R9227000]]), and the merge queue the first of them on each change, failing it only for a lobby it broke.
- The rules of puzzles and their judge ([[§18.15]], issue #9971), in the browser's module and on the server, their solver and generator (issue #9972), as commands, and the server that serves, judges and rates them (issue #9973), their screens in the Puzzles tab (issue #9974), where the mode's door leads too ([[R10668000]]), and their Hall of Fame (issue #9975). The rest is issue #9970's parts.
- The switch `BATTLEGROUNDS` ([[R9249050]]), on at both sites since the owner opened production ([[R10449000]]). The rest of the mode is issue #9248's parts.

### 18.13 Ranked

- **The queue** ([[R9257000]]): one, for people on their own. Eight whose ratings are near each other start at once, and how near widens as they wait, as the ladder's does. A ticket that has waited its fallback time starts with ladder bots in the seats left. Nothing says which seats are bots.
- **The unranked queue** ([[R10421000]]), while guest play is on, takes people with an account and visitors with none. It seats the longest waits whatever their ratings, and bots fill it as they fill the ranked one ([[R10421001]]). Its games move no rating, are in no statistics and pay nothing ([[R10421002]]).
- **The rating** ([[R9257001]]) is the mode's own, by Glicko-2: a game is a win over every seat placed below and a loss to every seat above. The number is shown. A voided game and an unranked one move none.
- **The ladder bots** also play each other, off screen, so their ratings move with nobody online ([[R9257002]]).
- **The leaderboard** ([[R9257003]]) lists people and bots alike by rating, once they have played `RANK_PLACEMENT_GAMES` this season, and always shows your own row. It is read once for `LEADERBOARD_CACHE_TTL_SECONDS` ([[R10801000]]).
- **Seasons** are the ladder's, with its soft reset, for bots too ([[R9257004]]).
- It opens in production only with Terms that name it ([[R9257005]]).

### 18.14 Statistics and rewards

- **What counts** ([[R9259001]]): people's seats in ranked games, for each hero, Unit, backrow card, tavern spell, augment and tribe: the games it was in, their average place, top 4 rate and 1st rate, and how often it was offered and picked. No bot's seat and no custom lobby adds to them.
- **When** ([[R9259000]]): in the transaction that ends the game, once, with its people's own history and pay.
- **The public totals** ([[R9259003]]) are by patch, open to anyone and name nobody. They are shown as they were every `BG_STATS_PUBLISH_GAMES` ranked games, a row only once `BG_STATS_PUBLISH_SEATS` more seats are in it, so they never tell which seats of a game were people's. A row with fewer than `CARD_STATS_MIN_SAMPLE` games shows its count and no rate. The site's edge keeps the answer as it does the card statistics ([[R10707000]]).
- **Your own** ([[R9259004]]): every ranked game's place, hero, last warband, augments and rating change, with your average place, top 4 rate, 1st rate and best heroes.
- **Rewards** ([[R9259002]]) are [[§14.8]]'s: a top 4 place pays a ladder win and any other a ladder loss, inside the same daily cap, and XP is by the rounds a person took an action in. No quest moves.
- A finished game's own rows go `GAME_RECORD_RAW_RETENTION_DAYS` after its end ([[R9259005]]).

### 18.15 Puzzles

A puzzle is one shop turn from a written position, and a goal its fight has to meet. It is not one of [[§17]]'s, whose turn is the card game's.

- **A position** ([[R9971000]]) is a shop as it opens in a game with two players left: what each side has, and what the solver's shop shows. One the mode could not hold is refused with a reason.
- **The turn** is played by the mode's own rules, with no clock. The solver sees the enemy's warband and backrow, which the puzzle itself shows, and may undo or start over until they Submit.
- **Nothing in the shop is hidden or left to luck** ([[R9971001]]): the position lists what every Refresh shows and what a fused copy finds, and holds no card, hero or augment whose result there would be drawn.
- **Submit** closes the shop as the round does ([[§18.1]]), and the two warbands fight once for each of the puzzle's seeds, `BG_PUZZLE_FIGHTS` as a rule.
- **Solved** means that every one of those fights meets the goal ([[R9971002]]). The verdict says how many did, and gives one that did not, to be watched.

| Goal | A fight meets it when |
| --- | --- |
| Win | The solver's warband wins it. A tie is no win. |
| Win with n | The solver's warband wins it with n Units left or more, the summoned ones counted. |
| Survive | The solver's warband wins or ties, or loses by less than the Health and Armor the hero has left. |
| Win without | The solver's warband wins it, and the turn never went up a tier, never refreshed, or neither, as the goal says. |

- **The screen** ([[R9974000]]) is the mode's own tavern with the goal in words, the enemy's side and the shop the next Refresh shows, and no clock, Ready or standings. After a Submit one fight is watched, one that missed when any did, and the result says how many met the goal. It is reached from the Puzzles tab ([[§17.12]]), where the mode's door leads too ([[R10668000]]), and the mode has no other puzzle screen.
- **Its version** ([[R9971003]]) is the catalog's and the content's it was made under, and no other judges it. The browser and the server give the same verdict.

**The solver** ([[R9972000]]) searches a puzzle's shop turn for its shortest answers. A move is one action, so buying a Unit and playing it are two. It tries every line of one move, then of two, and so on, and fights the enemy with every warband they end in. It counts moves that lead to the same warband once, says how many moves deep every line was tried, and says that there is no answer only when it walked the whole turn.

**The generator** ([[R9972001]]) takes its positions from lobbies of bots: one seat's shop as it opened, against another seat's warband of that round or the next. It deals the goals Win and Win with n.

- **A good puzzle** ([[R9972002]]) asks for more than any shorter line keeps. The obvious plays miss: no move at all, the strongest Unit bought and played, and for Medium and Hard the strongest bot's own turn. At most `BG_PUZZLE_ANSWERS_MOST` different warbands answer it, and they all need the same lesson: the order, the lanes, a triple, a sale, Taunt or a backrow card. A lesson is proven by taking it away.
- **Its tier and its rating** ([[R9972003]]) go by how long and how hidden the answer is, in the bands of [[§17.5]]:

| Tier | Moves of the shortest answer |
| --- | --- |
| Easy | 2 or 3 |
| Medium | 4 to 6 |
| Hard | 7 to 9 |

- **The answer is kept beside the puzzle**, never in it, so a client that is sent the puzzle is not sent the answer.

**The server** (issue #9973) serves, judges and rates them by the ways of [[§17.8]] to [[§17.10]], in `crates/server/src/battlegrounds/puzzles/` and migration 0154's three server-only tables. No table of the card game's puzzles is read or written.

- **Who and where** ([[R9973003]]). Only while both `PUZZLES_OPEN` and `BATTLEGROUNDS` are on; each route is a 404 otherwise. A guest plays unrated and leaves nothing stored, a bot token is refused, and the hourly limits and the judge's permits are shared with the card game's puzzles.
- **The pool** ([[R9973000]]). The loop that stocks the card game's pool then keeps `PUZZLE_BG_POOL_TIER` puzzles of each tier, more for a tier an account is running out of.
- **Infinite**, `GET /api/battlegrounds/puzzles/next?tier=`, serves the one the account has never tried that is nearest its rating.
- **The Daily**, `GET /api/battlegrounds/puzzles/daily?day=`, is three a day, the same for everyone, with a streak of its own.
- **The version** ([[R9973001]]). A stored puzzle is checked by the rules as they are before it is shown or judged: one whose solution still holds is stamped with their version, any other is retired. An attempt names the version it was shown and is refused (409) under another.
- **The attempt** ([[R9973002]]), `POST /api/battlegrounds/puzzles/attempts`, is judged again on the server. An account's first on a puzzle is rated, against a rating these puzzles alone move, and a solve counts once. `GET /api/battlegrounds/puzzles/me` answers the account's numbers.
- **The solution**, `GET /api/battlegrounds/puzzles/:id/solution`, is sent only to an account that has attempted the puzzle. No solve counts after it was seen.

**The Hall of Fame** (issue #9975) is twenty fixed puzzles, `bg_hall_of_fame()` ([[R9975000]]), from one anybody solves to some few will. Each turns on one idea and has a title and a hint. Its answer is a shortest one, and the same turn without the idea misses. They are played by the cards as they are: each has a test that fails when a change to a card breaks it, and that change repairs it. The table never gives an answer.

| # | Title | Goal | Tier and rating | The idea |
| --- | --- | --- | --- | --- |
| 1 | Size Isn't Everything | Win | Easy, 450 | A small Unit that beats a big one |
| 2 | Shrink to Fit | Win | Easy, 520 | A Trap |
| 3 | Leave the Third | Win with 2 | Easy, 590 | A triple held back |
| 4 | One More of the Same | Win | Easy, 650 | The hero power |
| 5 | Stand in Front | Win | Easy, 710 | Taunt in the right lane |
| 6 | Read the Small Print | Win | Easy, 770 | A small Unit that beats a big one |
| 7 | Small Change | Win | Easy, 830 | A sale that affords a fusion |
| 8 | Who Can Go? | Win | Easy, 890 | A sale that affords a fusion |
| 9 | After You | Win | Easy, 950 | The order of the Units |
| 10 | Not That Door | Win | Medium, 1050 | Taunt in the right lane |
| 11 | Line Them Up | Win | Medium, 1130 | The order of the Units |
| 12 | A New Face | Win | Medium, 1210 | A triple held back |
| 13 | Look Across | Win with 2 | Medium, 1300 | The order of the Units |
| 14 | Better Apart | Win with 3 | Medium, 1400 | A triple held back |
| 15 | All on One | Win | Medium, 1500 | The hero power |
| 16 | Stand Well Back | Win with 2 | Hard, 1640 | A Trap |
| 17 | Second in Line | Win | Hard, 1740 | Taunt in the right lane |
| 18 | One Big Plate | Win | Hard, 1850 | The hero power |
| 19 | In the Way | Win with 3 | Hard, 1980 | Taunt in the right lane |
| 20 | The Long Way Around | Win | Hard, 2120 | A Trap |

- **What is kept** ([[R9975001]]): which of them an account has solved (migration 0156), and nothing else. A solve moves no rating, count or streak and earns no card back. `GET /api/battlegrounds/puzzles/hall` lists them, `POST …/hall/attempts` judges a try, and `GET …/hall/:id/solution` is for an account that has solved that one.
- **The screen** ([[R9975002]]) is the card game's Hall of Fame's ([[§17.15]]), reached from Battlegrounds' side of the Puzzles tab. A puzzle's hint is behind a button of its table.
