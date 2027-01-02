## 19. Jlore Jlards

Jlore Jlards is a 1v1 mode in which nobody brings a deck. Both players start with the same ten weak cards and buy better ones, during the game, from one shop they share. The first player with 100 **Valor** wins, or the one whose opponent's hero falls. Everything this section does not name is the duel's: the board, combat, traps, prompts, the keywords and the state check ([[§2]] to [[§6]]). The design is `docs/jlore-jlards.md`; the mode's own cards are [[§8.20]]. What follows is the whole mode, which is complexity level 4; a game may be made at a simpler level, which leaves some of it out ([[§19.9]]).

A game is of the mode when it is created with `jlards` (`CreateGameOptions.jlards`, `ReplayInput.jlards`), which names the edition of its pools (`JLARDS_EDITION`) and its complexity level, 4 when it names none ([[§19.9]]); another edition, or a level there is not, is refused. `GameState.jlards` holds the shop and both sides of it, and a game without it hashes as it always did. The mode deals the decks, so a game of it names none, and takes no handicap, deck mark or deck set. The code is `crates/engine/src/jlards/`, and every number is a constant of `crates/engine/src/config.rs`:

| Constant | What it holds | Where |
| --- | --- | --- |
| `JLARDS_EDITION` | The edition the shop's pools and rules were dealt under; another is refused: 1 | [[§19]] |
| `JLARDS_COPPER_DEF_ID` | The starting deck's Copper: `jlorejlards-001` (JJ #1) | [[§19.1]] |
| `JLARDS_ACOLYTE_DEF_ID` | The starting deck's Novice Acolyte, in the whole mode: `jlorejlards-008` (JJ #8) | [[§19.1]] |
| `JLARDS_RECRUITER_DEF_ID` | The starting deck's Cult Recruiter, in the Acolyte's place below level 4: `jlorejlards-030` (JJ #30) | [[§19.9]] |
| `JLARDS_STARTING_COPPERS` | The starting deck holds 7 Coppers | [[§19.1]] |
| `JLARDS_STARTING_OTHERS` | The starting deck holds 3 of its level's other card, Novice Acolyte in the whole mode | [[§19.1]], [[§19.9]] |
| `JLARDS_HERO_HEALTH` | A hero's starting Health: 50 | [[§19.1]] |
| `JLARDS_HAND` | The cards of a new hand: 5 | [[§19.1]] |
| `JLARDS_BUYS_PER_TURN` | The Buys a turn has: 1 | [[§19.3]] |
| `JLARDS_DRAFT_CHEAP_PILES` | The draft piles costing up to (2): 4 | [[§19.3]] |
| `JLARDS_DRAFT_MIDDLING_PILES` | The draft piles costing (3) or (4): 4 | [[§19.3]] |
| `JLARDS_DRAFT_DEAR_PILES` | The draft piles costing (5) or more: 2 | [[§19.3]] |
| `JLARDS_DRAFT_PILES` | The draft piles of a shop: 10, 4 up to (2), 4 of (3) and (4), 2 of (5) and more | [[§19.3]] |
| `JLARDS_CHEAP_COST_MAX` | The most a cheap draft pile's card costs: (2) | [[§19.3]] |
| `JLARDS_MIDDLING_COST_MAX` | The most a middling draft pile's card costs: (4) | [[§19.3]] |
| `JLARDS_DRAFT_OWN_MIN` | Of those, at least 2 of the mode's own cards | [[§19.3]] |
| `JLARDS_DRAFT_UNIT_MIN` | Of those, at least 4 Units | [[§19.3]] |
| `JLARDS_DRAFT_SPELL_MIN` | Of those, at least 2 Spells | [[§19.3]] |
| `JLARDS_DRAFT_PERMANENT_MIN` | Of those, at least 1 Trap, Field Trap or Field Spell | [[§19.3]] |
| `JLARDS_PROPHET_PILES` | The Prophet piles of a shop: 2 | [[§19.3]] |
| `JLARDS_PROPHET_LOW_PILES` | Of those, 1 costs up to 5 Prophet | [[§19.3]] |
| `JLARDS_PROPHET_LOW_PRICE_MAX` | The most a low Prophet pile costs, in Prophet: 5 | [[§19.3]] |
| `JLARDS_RADIANT_PRICE_MULTIPLIER` | A Radiant copy's price: twice the pile's | [[§19.3]] |
| `JLARDS_RADIANT_PRICE_STEP` | A Radiant copy's price: at least 3 more than the pile's | [[§19.3]] |
| `JLARDS_SHOP_STREAM` | The shop is dealt from the game's seed under this stream: `":jlards-shop"` | [[§19.3]] |
| `JLARDS_GLORY_THRESHOLDS` | The Valor each reward is owed at: 25, 50 and 75 | [[§19.4]] |
| `JLARDS_GLORY_DISCOVER_COST` | The first reward's cards cost (4) | [[§19.4]] |
| `JLARDS_GLORY_PRIZES` | The second reward's prizes, Radiant the third's: `meditative-039-5` (Jade Beauty, M #39.5 token) and `stinkyscape-036` (Drone Core X, S #36) | [[§19.4]] |
| `JLARDS_GLORY_CHAOS_CASTS` | The third reward's other choice: 5 random Calls to Chaos cast at once | [[§19.4]] |
| `JLARDS_GOAL` | The Valor that wins: 100 | [[§19.5]] |
| `JLARDS_COMPLEXITY_DEFAULT` | The level of a game that names none: 4, the whole mode | [[§19.9]] |
| `JLARDS_DRAFT_MYTHIC_DEF_ID` | The draft card a level without Prophet piles has for its Mythic: `jlorejlards-039` (Prophesized Jlore, JJ #39) | [[§19.9]] |
| `JLARDS_DRAFT_MYTHIC_PRICE` | What Prophesized Jlore costs in a draft pile, below level 4: 10 mana | [[§19.9]] |

### 19.1 Setup and the turn

- **Setup.** Each hero has 50 Health, and what reads a hero's starting Health reads that ([[R10379000]]). Each player's deck is 7 Copper and 3 Novice Acolyte, shuffled. There is no mulligan. Each player draws 5 cards, Player 1 first, and a card that casts on draw is cast. Player 2 also gets The Coin. Player 1's turn starts.
- **Turn start.** The duel's, but for two things: mana is not refreshed ([[§19.2]]) and no card is drawn. The Glory rewards owed are paid last, before the main phase ([[§19.4]]).
- **Main phase.** The duel's, plus buying ([[§19.3]]).
- **Turn end.** The duel's end of turn and cleanup, a Temporary card's discard among them. Then unspent mana and Buys are lost, the hand goes to the graveyard, and the player draws 5 new cards, which casts what casts on draw. The hand's leaving is no discard: nothing answers it. That new hand is the next turn's, so its mana, Valor and Buys are known to both players before the opponent plays ([[R10370003]]).
- **The deck goes round.** A draw from an empty library first shuffles the player's graveyard into it, but for the cards whose catalog entry is a token. If both are empty, nothing is drawn and there is no fatigue.
- **Whose card.** A card always goes to its owner's graveyard, whoever controlled it, and a card an effect creates joins its owner's deck when it reaches that graveyard, unless its catalog entry is a token ([[R10370002]]).
- **Limits.** A hand holds 10 and a library 60, as in a duel; a card that finds the hand full goes to the graveyard, and one that finds the library full stays there. A limit on how many cards a player may draw does not bind the new hand ([[R10370003]]).

### 19.2 Mana

Mana comes from cards. A `Currency` card's "Gain N mana", cast as it is drawn, gives mana for the turn the hand is for, and `mana.max` is what those cards gave, so "Replenish" gives back what was spent of it and no more. Any other card's mana is current mana alone, as in a duel. What raises max mana for the rest of the game adds to every turn's mana ([[R10370001]]).

### 19.3 The shop

The shop is dealt from the game's seed, is public, and is the same for both players: a copy one buys is gone for the other. It has 19 piles.

| Piles | What | Copies |
| --- | --- | --- |
| Resource | Copper, Silver, Gold, Diamonds, in every game | 30, 24, 18, 12 |
| Valor | Tix, Robux, Jlore, in every game | 16, 12, 12 |
| Draft | 10 cards of the draft pool | By rarity |
| Prophet | 2 cards of the Prophet pool | By rarity |

A pile's price is its card's printed cost, in mana; a Prophet pile's is its own, in Prophet. The pools are `crates/engine/src/jlards/pool.rs`, listed at the end of this section.

- **Dealing.** No two piles sell the same card. The draft piles are 4 cards that cost up to (2), 4 that cost (3) or (4) and 2 that cost (5) or more, and among them are at least 2 of the mode's own cards, 1 Trap, Field Trap or Field Spell, 2 Spells and 4 Units, a card counting for each it is. A draft pile holds 8 copies of a Common, 6 of a Rare, 5 of an Epic and 3 of a Legendary or Mythic card. One Prophet pile costs up to 5 Prophet and the other more, and each holds 2 copies, a Mythic card's 1 ([[R10373001]]).

- **Buying.** In their main phase, with nothing being asked, a player with a Buy and the mana may buy a copy from a pile that has one. It costs one Buy and the price, and the copy goes to the buyer's graveyard. Buying is no play: nothing that answers a play answers it. A purchase from a Prophet pile costs its Prophet and neither mana nor a Buy, and its copy goes to the buyer's hand.
- **Radiant.** Every pile also sells its card Radiant, at twice the price and at least 3 more.
- **Riders.** A card may give Buys, take mana off the turn's next purchase, or send it to the hand. The last two are spent by the next purchase with mana and are gone with the turn.
- **Locked.** Nobody buys from a Locked pile until the turn it names has ended.
- **Traps.** A Trap that answers a purchase answers one made with mana, and reads the mana paid ([[R10372000]]).
- **Taking.** A card may take copies from a pile without buying them: the pile holds fewer, and nothing else of a purchase happens ([[R10372001]]).

**The pools**, by name; a Prophet card's price in Prophet is in square brackets. What may be in them is [[R10373000]].

| Pool | Cards |
| --- | --- |
| Jlore Jlards (30) | Novice Acolyte, Perish Priest, Prophet Injection, Mythmaker, Pomegranate, Market, Big Spenda, Careful Investment, ISDA Agreement, Express Shipping, Miracle Prep, Blackout, Simple Refining, Advanced Refining, Daylight Salesman, Moonlight Salesman, Day Trader, Goldoron, Virtual Bank Robbery, Baby Witch, Mother Witch, Cult Recruiter, Cult Leader, Kwzki Cultist, Harbinger, Tilted Towers, Midnight Raid, Ambush Bid, Clipped Wings, Temple Marketplace |
| Core (39) | Stockpile, Mana Well, Jewelosco Scarab, Mr. Vanilla, Moths to the Flame, Tempo Timmy, Duplicating Felinors, Jlockeed Shredder-10, Jlockeed's Weapons, Me and Mr Token, Hit Job, Bread and Butter, Midrange Menace, Pointmaster, Carnivorous Cube, Glowy Jelly Bean, Knockoff Temu Glowy Jelly Bean, Archivist, Prem Panther, Magic Jammed, Gravedigger, Sheepish, Big Felinor, Snom Bunny Mind Control, K-Pop Fanatic, Straaza, Jilliax, Rush Token Farm, Bear Honeypot, Prejudiced Postdoc, Friend of Felinors, The Rock, Zoomerbin Oomen, Twisted Sorcerer, Call to Arms, Zao Gao, Radiant Saintess, "Miss" Mrow, Felinor Fiender |
| Classic (17) | Tesla, Cloaked Toe Cracker, Exile, Boots on the Ground, Book of Flame, Counterspell, Lizard's Breath, The Power to Punish, Cookie Guild, Felinor Feelings, MC Tech, Nature Titan, Back Breaker, Nurse Cleaver, The Power to Thrive, Sheeople, Flame Lance |
| Classic+ (17) | Doom Shroom, Groom Shroom, Wrong-House Attacker, New Wraps, The Mother Pancake, Mushroom Power, Soul Shot, Nuestro hogar, nuestras tumbas, Solarius, Felinor Flagbearer, Book of Pain, Book of Stats, All Purpose Apple, Mulch Muncher, Pear, Organic Produce, Claude's Datacenter |
| Meditative (16) | Disruptive Disruptor, Rampaging Rhino, Double Counting, Gatling Pea, Trenful Trickster, Polymorph, 饕餮, House Party, Permanent Underclassman, Joon Juicer, Traitorous Blood, Fiery Waraxe, Montaña Giant, Unan, Growing Felinor, Shrinking Felinor |
| Meditative+ (1) | Arch Mage |
| Stinkyscape (12) | Freeze Ray, Absolute Zero, Meteor, Drone Core III, Drone Core V, Paragon mk1, Paragon mk2, Prototype-X1, The Propagation's Wasp, Sacked, Stratos Swarm, Drone Hanger |
| Training Grounds (26) | Personal Trainer, Group leader, Boulder Fist Ogre, Chosen by the Sun, Ravager, Fan of Knives, Thwomp, Fortify, Explosive Trap, Explosive Runes, In a hurry, Celestial Caller, Flaming Felinor, Knife Juggler, Extra Rations, Flame Tongue Totem, Quadrupling Felinors, Path of Exile, Hopeful Jelly Bean, Level Up!, Selfless Protector, Guerilla Felinor, Dino-size, Corpse Recycler, Training Dummy, Tutorial Master |
| Stinkyscape+ (14) | Profe Yates, Jlockeed Shredder-12, Snom Bunny, Gargantuar, Mender, Surge Wall, Thorium Wall, Ripple, Reign, Eclipse, Oct, Omura, Additive Reconstructor, Exponential Reconstructor |
| Felinors vs Humans (42) | NGMI Joe, Overpaid Intern, Mr. Small, Direwolf, Looksmaxxer, Dragon's Bane, Jay Sharpshooter, Adorable Infestation, Pressure Plate, Call of the Shaped Felinors, Devolve, Tubbs, S-Tier Speciesist, Felinor Forager, Fuzzyfruit, Big Game Hunter, Cosplayer, Felinor Reanimator, Illinois Jones, Anaphylaxis, Support Chinook, GIGA Felinor, Twin Tyrant, Rush Token Boss, Plagiarized: Spark Plug, Plagiarized: Crash Test Dummy, Plagiarized: False Positive, Plagiarized: Overflow Error, Plagiarized: Redundant Copy, Plagiarized: Second Draft, Plagiarized: Swarm Shield, Plagiarized: Compute Cluster, Plagiarized: Burning Ambition, Plagiarized: Honeypot Protocol, Plagiarized: Inevitable, Plagiarized: Revenant Process, Plagiarized: Exponent, Plagiarized: Overparameterized, Plagiarized: Phantom Army, Plagiarized: Matrioshka Brain, Plagiarized: Phoenix Protocol, Plagiarized: The Long Game |
| Stinkyscape++ (2) | Wax Rager, CN C35 Fighter |
| Vainglorious (20) | Ishtar, Krul, Book of Eulogies, Sorrow Blade, Bonesaw, Breaking Point, Tornado Trigger, Halcyon Potion, Glaive, Taka, Alpha, Angry Alex, Unstable Potion, SAW, Phinn, 3v3 ARAM, Turret, Snom Bunny Water, Fireball, Crackle |
| Vainglorious+ (5) | Ozo, Brim Stoner, Soul Mirror, Jufufu, Counter Spell+ |
| Prophet (19) | The Unconcerned Lion [3], Zephrys [3], Reno [4], Siva 2 [4], Skull of J'Nari [5], Human Harbinger [5], Felinor Commander [5], League of Losers [5], Mobile Losers [5], Z'Zoth [6], A'Zoth [7], Kwzka [7], BOOM! Big Max [7], Introspection [8], Plagiarized: Loopback, Who Returns [8], Tetrative Reconstructor [9], Plagiarized: Model Collapse [10], Paragon-X [11], Prophesized Jlore [15] |

### 19.4 Valor, Glory and Prophet

Valor and Prophet are counts beside each hero, public and never below 0. "Gain N Valor" and "Lose N Valor" change the first, "Invoke N" adds to the second, and only Prophet piles spend it.

The first time a player's Valor reaches a threshold they are owed its reward, paid as their next turn starts. Losing Valor takes no reward back, and one is paid once ([[R10370004]], [[R10379001]]).

| Valor | Reward |
| --- | --- |
| 25 | Discover a card of the draft pool that costs (4). It goes to your hand and costs (0) this turn |
| 50 | Choose Jade Beauty or Drone Core X, which summons the Drone Battleship. It goes to your hand and costs (0) this turn |
| 75 | Choose Radiant Jade Beauty or Radiant Drone Core X, on the same terms, or have 5 random Calls to Chaos cast at once |

### 19.5 How a game ends

- The state check ends a game as in a duel: a fallen hero loses, and two that fall together draw. If no hero has fallen and a player has 100 Valor or more, the one with more Valor wins, and an equal count is a draw. The reason is `valor`.
- After `TURN_CAP` turns the player with more Valor wins, for the same reason; an equal count is a draw by the turn limit ([[R10370005]]).
- Conceding, an agreed draw, a lost connection and the time ceiling are the duel's.

### 19.6 What a player sees

`PlayerView.jlards` holds the shop, each pile with what the viewer pays now and why they cannot buy, and both sides' Valor, Prophet, Buys, purchases and rewards. The viewer's own side also lists their whole deck, by card and by where it is, in an order the cards alone decide, as their library's list has ([[R310]]); the opponent's list is absent, as their hand and library are hidden. `premoves` on that view holds what the viewer could do now were it their turn (plays, attacks, Activates, purchases, End turn), for a client that lets them line moves up. It is computed from the viewer's own view, so it shows nothing the view does not, and it binds nobody: each move is checked when it is made. A face-down card a premove targets is in `hiddenTargets` with its zone, as one a legal action targets is ([[R10370006]]).

### 19.7 The AI

The AI plays the mode with the search it plays the duel with ([[§9.9]], [[R185]]), on the redacted state, buying among its moves.

- **What it weighs.** The board, the heroes and the tempo as in a duel, plus each side's Valor, Prophet and rewards and what its whole deck gives over the turns the game is taken to have left. A card is worth what it adds to that, so a purchase is weighed against what the same mana plays ([[R10374000]]).
- **What it knows.** The opponent's hidden cards are taken from the deck their purchases show ([[R10374001]]), and the luck of its own next hand does not count ([[R10374002]]).
- **Strengths.** Easy, Medium and Hard differ in how well the AI searches and buys. None has a handicap ([[R10374003]]).

`cargo jackioh jlards-sim` plays the mode between two policies and prints game lengths, win reasons, seat shares and how each card of the shop does. With `--json` each game also lists its decisions, each with its action, its reason and what its search spent ([[R10634000]]). The run also times each AI policy's decision, keeps each game's slowest and the run's slowest and mean, and fails when its slowest Hard decision, re-timed against the 1v1 gate's yardstick, is past [[R10836000]]'s limit.

### 19.8 Online

The mode is `jlards`, a mode of the queue, a room, a friend's challenge, a 1v1 private lobby and a rematch ([[§9.5]]), with a ranked ladder of its own ([[§9.12]], [[R10375000]]). Ladder bots fill its queue as they fill the others'. Its match keeps empty decks and the edition it was dealt under ([[R10375001]]), and no card statistic counts it ([[R10375002]]). The server offers it only where the `JLARDS` switch is on ([[R10375003]], [[R10380000]]), and the client shows it only where the server says so ([[R10378000]]). A room, a challenge and a lobby are at the complexity level their host picks, and the queue is at level 4 ([[R10807001]]). While `GUEST_PLAY` is on a visitor plays it unranked, from its door, in Casual and in a lobby ([[R10637000]]). A listed game says when Valor decided it ([[R10378001]]).

### 19.9 Complexity levels

A game is at one of four complexity levels, picked as it is made. Each level holds all of the one below it, and level 4 is the whole mode. What a level leaves out is how much there is to know, never how strong, rare or long-lived a card is: every level deals a full shop, has both ways to win, and sells every rarity ([[R10807000]]). The code is `crates/engine/src/jlards/levels.rs`.

| Level | Starting deck | What it adds | Draft cards |
| --- | --- | --- | --- |
| 1 | 7 Copper, 3 Cult Recruiter | The board, both ways to win, and every way to build a deck | 79, and Prophesized Jlore |
| 2 | The same | Traps, Field Spells and Glory, and more keywords | 186, and Prophesized Jlore |
| 3 | The same | Radiant copies, and the cards that need them | 194, and Prophesized Jlore |
| 4 | 7 Copper, 3 Novice Acolyte | Invoke, the Prophet piles, the Calls to Chaos and the rest | 241 |

| Mechanic | From level |
| --- | --- |
| Units, Spells, combat, switching a Unit to Defense Position, Taunt, Rush, First Strike, Divine Shield; Cry, Death, Start and End of turn; draw, damage, heal, summon, destroy, transform, discard, Replenish, "Choose one" | 1 |
| Resources, and turning one into a better one; Valor, and stealing it; extra Buys; the next purchase cheaper, or to hand; exiling your own cards; putting cards into a graveyard or on top of a library; taking copies from a pile; Locked piles; Cursed Pigs | 1 |
| Traps, Field Spells, Reveals, Counter, Durability, Brittle, Activate, Aura | 2 |
| Glory: the three rewards, with the printed prizes at 50 and again at 75 | 2 |
| Evasive, Flying, Ranged, Pierce, Cleave, Trample, Charge, Windfury, Armor, Lifesteal, Reborn, Poisonous, Frenzy, Crit, Deft, Animated, Cloaked, Can't attack, Can't Defend, cards that read or change a position, Redirect | 2 |
| Tribute, Recruit, Freeze, Burn, Allure, Stack, Float, Dormant, Tradable, Spell Damage, a Locked zone, Nerf and Fragile | 2 |
| Radiant copies in the shop, cards that make or read Radiant, and the Radiant prizes at 75; Buff, Indestructible, Immutable, Lucky, Echo, Flashback | 3 |
| Invoke, Prophet and the Prophet piles; the Calls to Chaos at 75 | 4 |
| Cards picked at random from the whole game; the engine's rare rolls, which make a Rush Token GIGA or a Drone Core a Drone Core XXX | 4 |
| Equip, Flexible, Two-Man, Crater, Fuse, Toxic, Overload, Unlucky, Dash, Alt-Attack, GIGA, Embiggened, Immune | 4 |

- **A card's level** is the lowest at which everything it needs is there: what its base face prints, its type, every keyword its text can give (a random one, or what a Buff or Nerf may add), and the same of every card it can make. From level 3, where a Radiant copy can be had, its Radiant face counts too. `docs/jlore-jlards.md` JJ18 lists each with its reason.
- **The board's own rules** are the same at every level. A Unit in Defense Position has Taunt and Armor 1 ([[§4.1]]) at level 1 too, where no card gives Armor.
- **Below level 2** nobody is owed a Glory reward, and the shop owes no Trap or Field Spell.
- **Below level 3** no pile sells a Radiant copy, and the reward at 75 Valor is the one at 50 again.
- **Below level 4** there is no Prophet pile and no count of Prophet. Prophesized Jlore may be dealt as a draft pile of 3 copies for 10 mana, as no other Mythic card could be, and a copy bought goes to the graveyard.
