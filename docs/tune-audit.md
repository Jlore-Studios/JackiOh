# The Buff and Nerf audit

2026-12-24 · issue #8854 (SPEC §6.3 and §5.1, R8854000–R8854002), over #1749 (R1748003) and #3888
(R3888000).

Every number a card prints, held against one standard: a Buff, a Nerf and KY's Constant can change it,
or it stands below with the reason they cannot. `crates/cards/tests/cross/tune_audit.rs` reads the first
two sections and fails for a card with a number that is neither, for a row whose number is gone, and for a
declared number that leaves its category without a reason. The categories themselves are one table in the
engine, `TUNE_CATEGORIES` (`crates/engine/src/effects/tune_categories.rs`), which §6.3 prints.

## How the numbers are read

- A card's cost, its Attack and Health, its keywords and their numbers, X and the Plague cost are the
  menu's own rows (R482), for every card, so a line that only lists numbered keywords is not in this file.
- A number a text writes as `{key}` is declared in the catalog and is a target.
- Any other number is a literal: digits, or a word from "two" to "ten", "twice", "thrice", "double",
  "triple", "half", "third", "fourth" or "fifth". The digits of a card's name are not a number, nor is the
  count an "Activate 2:" or an "Embiggened (+3):" line opens with.
- "A", "one" and "once" are not read. Where a face says "a" and the other a count, the count is declared
  and tuned off the face that prints it.

## Numbers no Buff or Nerf moves

Each row gives the literals its card's two faces print, and the heading says why they stay.

### A table the engine holds

The card draws one line of a table the engine keeps (a Call to Chaos, a map, the powers, the probes, the
grades). A line is an outcome, not one number the card declares, and most lines are not the one drawn.

| id | card | numbers |
|---|---|---|
| core-093 | Combo-Index | 2, 1, 8 |
| core-095 | Call to Chaos (Core Edition) | 3, 35, 4, 25, 0, 2, 5, three |
| core-098 | Heroic Power | 14, 2, 0, 1, two |
| classicplus-073 | Call to Chaos (Classic Edition) | 5, 0, 3, twice, three |
| meditative-008 | Reach the Summit | 1, 0 |
| meditative-039-1 | Auspicious Rock | 20, 75, 5 |
| meditative-095 | Call to Chaos (Meditative Edition) | 1, 2, 0, 10, three |
| stinkyscape-109 | xxFreshJack | 10, two |
| stinkyscape-148 | Alteran Reach | 1, 20, 7, 3, 0, two |
| stinkyscape-150 | Call to Chaos (Stinky Edition) | 3, 5, two, three |
| stinkyscape-151 | Call to Chaos (Scape Edition) | ten, 2, 3, 0, 20, three, 8 |
| stinkyscape-153 | Stimmycheck | 1, 5 |
| stinkyscape-166 | Scanning Probe mk1 | 5, 20, 1, 4 |
| stinkyscape-167 | Scanning Probe mk2 | 5, 20, 1, 4 |
| traininggrounds-039 | Call to Chaos (Training-Grounds Edition) | 2, 3, 1, 4, three |
| stinkyscapeplus-142 | Call to Chaos (Mindustrial-Swarm Edition) | 0, 2, twice, two, 3, three |
| felinorsvshumans-100 | Call to Chaos (Felinors vs. Humans Edition) | three |
| stinkyscapeplusplus-042 | 5 Year Plan | five, 1, 2, 3 |
| vainglorious-191 | Vain Crystal | 40, 3, 8, 5, 16, 7, 18, twice, 6, 10, 32, 14, 36 |
| vainglorious-192 | Call to Chaos (Vain Edition) | 40, 14, 25, 2, 0, 3 |
| vainglorious-193 | Call to Chaos (Glorious Edition) | 0, 2, 5, 10, 3 |
| vaingloriousplus-021 | Go Big or Go Home | 1, 2, 3, 4, 5, 6, 7, 8, 0 |

### An AI generated card

R482: an AI generated card's own numbers are printed, not declared. A Buff or a Nerf still reaches its
cost, stats and keywords.

| id | card | numbers |
|---|---|---|
| classicplus-t-ai-01 | Helpful Assistant | 1 |
| classicplus-t-ai-02 | Scaling Law | 1, 2 |
| classicplus-t-ai-03 | Hallucination | 2 |
| classicplus-t-ai-04 | Chain of Thought | 1, 4, 2 |
| classicplus-t-ai-05 | Autocomplete | 0 |
| classicplus-t-ai-06 | Datacenter Fire | 1, 2 |
| classicplus-t-ai-07 | Alignment Tax | 1, 2 |
| classicplus-t-ai-08 | Rate Limit | 3, 2 |
| classicplus-t-ai-09 | Refusal | 1 |
| classicplus-t-ai-10 | Fine-Tuning | 2 |
| stinkyscape-t-ai-03 | Route Optimizer | 1 |
| stinkyscape-t-ai-05 | Launch Sequencer | 1, 0, 2 |
| stinkyscape-t-ai-06 | Probe Relay | 2, 0 |
| stinkyscape-t-ai-07 | Combat Subroutine | 2 |
| stinkyscape-t-ai-09 | Honeypot | 2 |
| stinkyscapeplus-t-ai-01 | Hallucinated Kiwi | 1, 2 |
| stinkyscapeplus-t-ai-02 | Data-Poisoned Plum | 1, 2 |
| stinkyscapeplus-t-ai-05 | Lantern Distiller | 2, 4 |
| stinkyscapeplus-t-ai-06 | Abacus Optimizer | 1, 2 |
| stinkyscapeplus-t-ai-07 | KY's Line Search Bot | 2, 4 |

### A cost or size that picks cards, neither way better

The number says which cards match, exactly or from there up, and what matches is paid for or belongs to
someone, so more is not better and less is not either. A shop contract's 0 is the cost it gives the card, the
least a cost can be.

| id | card | numbers |
|---|---|---|
| core-007 | Jewelosco Scarab | 2, 3 |
| core-042 | Selective Breeding | 2 |
| core-051 | KY's Private Tutor | 0, 1, 2, 3, 4 |
| core-094 | Genn's Greed | 2 |
| classic-004 | Palantir | 1 |
| classic-032 | Felinor Feelings | 1 |
| classicplus-029 | Portal to the Past | 3, 4 |
| classicplus-043 | AI Slop | 1 |
| meditative-004 | Juicy Kumquat Melon | 0, 1, 2, 3, 4, 5 |
| meditative-051 | Devin Bot | 1 |
| meditative-062 | Small Time Recruits | 1 |
| stinkyscapeplus-005 | Dingleberry Droat | 5 |
| felinorsvshumans-018 | Villa-D Moneybags | 6 |
| felinorsvshumans-050 | Field Kit | 1, 2 |
| felinorsvshumans-064 | Fiender Artist | 3 |
| felinorsvshumans-087 | Baku's Bingeing | 1 |
| felinorsvshumans-096 | Magic Inclined Felinor | 1 |
| felinorsvshumans-126 | Plagiarized: Generated Filler | 1 |
| vainglorious-100 | Street Magician | 0, 1 |
| infiniteassault-005 | Generated Filler | 1 |
| infiniteassault-024 | Mass Deployment | 1 |
| stinkyscape-t-cheap-contract | Cheap Contract | 0, 1 |
| stinkyscape-t-professional-contract | Professional Contract | 2, 3, 0 |
| stinkyscape-t-elite-contract | Elite Contract | 4, 5, 0 |
| stinkyscape-t-supreme-contract | Supreme Contract | 6, 0 |
| vainglorious-t-cheap-covenant | Cheap Covenant | 0, 1 |
| vainglorious-t-professional-covenant | Professional Covenant | 2, 3, 0 |
| vainglorious-t-elite-covenant | Elite Covenant | 4, 5, 0 |
| vainglorious-t-supreme-covenant | Supreme Covenant | 6, 0 |

### A number whose better way hangs on the target

It is a boon on one card and a harm on another, or falls on both players alike, so neither a Buff nor a
Nerf can say which way to move it (R902).

| id | card | numbers |
|---|---|---|
| classic-029 | Book of Vital Kill | 17 |
| classic-049 | Anti-Greed Machine | 1 |
| classic-064 | Malzahar's Recycler | 2 |
| meditative-036 | CN Peptides | 50 |
| meditativeplus-021 | Harmony Spirit | 3 |
| stinkyscape-004-5 | 1v1 Final Destination | 1 |
| stinkyscape-046 | Circadian Halfcycler | 3 |
| stinkyscape-116 | Megabase | 8, 16, 32, 100, 200 |
| traininggrounds-034 | Dino-size | 10, 20 |

### A term of a formula

It is one term of a sum, a product or a schedule the text writes out. No step moves the formula as one
number.

| id | card | numbers |
|---|---|---|
| core-024 | Efficiency Dividend | 1 |
| core-031 | KY's Math Equation | 1, 5, 3 |
| core-038 | Quickstriker | 2 |
| core-070 | Spiteful Stab | 1, 30 |
| core-076 | Field of Dreams | 1 |
| classicplus-069 | Buff Billy | 2 |
| meditativeplus-020 | KY's Competition | three, 60, two, 2 |
| meditativeplus-020-1 | Lil' Kenny | 4, 8, 12, 16, 20, 30 |
| stinkyscapeplus-072 | Foreshadow | 1 |
| stinkyscapeplus-087 | Frontier Flora | 3 |
| stinkyscapeplus-t-warhero-token | Warhero Token | twice |
| stinkyscapeplus-t-warhero-token-tag | Warhero Token Tag | twice |
| felinorsvshumans-002 | M.O.T.H.E.R | 1 |
| felinorsvshumans-091 | KY's Log Exp of the FFT | 2 |
| stinkyscapeplusplus-023 | Probe Swarm | 1 |
| vainglorious-062-1 | Second Jolt | twice |
| vaingloriousplus-012 | Midnight Tumulation | 0, 1, 3, 6, 10, 2, 12, 20 |

### Double, triple and half

The word names an operation. "Double" is that operation and holds no number a step moves; another
multiple is another card.

| id | card | numbers |
|---|---|---|
| meditative-084 | Volatility | twice, three |
| meditativeplus-007 | Life Mage | twice |
| stinkyscape-005 | Masochism Unmasked | double |
| stinkyscape-010-2 | Divine Spirit | double, triple |
| stinkyscape-018-2 | BALTHASAR | half |
| stinkyscape-112-1 | Paycheck | twice |
| stinkyscape-119 | Unsecure System | double |
| stinkyscapeplus-027 | Gargantuar | half |
| felinorsvshumans-112-6 | Power Module | double |
| felinorsvshumans-172 | Plagiarized: Exponent | double |
| felinorsvshumans-182 | Plagiarized: Takeoff | double |
| vainglorious-080-4 | Mechanic Break mk2 | double |
| vainglorious-194 | Diamond Hands | half |
| battlegrounds-019 | Midrange Menace | half |
| infiniteassault-068 | Short Circuit | half |
| infiniteassault-096 | Exponential Growth | double |
| infiniteassault-202 | Exponent | double |
| infiniteassault-209 | Takeoff | double |
| puzzlebox-028 | Double or Nothing | double |
| battlegrounds-037 | High Evolutionary | double, triple |
| battlegrounds-043 | Keel Layer | twice |

### What the card is built on

Lanes, zones, sides of a die, ingredients of a fusion, the choices a prompt offers, the steps it asks one
after another the low end of a range and the Durability one use spends. The rest of the text is written
around the number, and moving it would break the card.

| id | card | numbers |
|---|---|---|
| core-065 | Anguish Amulet | twice |
| core-082 | KY's Trial | 3 |
| core-099 | Craft a Card | 2, 3 |
| classic-019 | Lizard's Breath | two |
| classic-074 | Corpse Plantation | 1 |
| classicplus-019 | League of Losers | 1, 5 |
| classicplus-024 | Crushing Walls | 1, 5 |
| classicplus-035 | Rollback | 1, 2, 3 |
| classicplus-053 | Book of Tokens | 1 |
| classicplus-062 | KY's Papaya | 4, 2, 3 |
| meditative-022-1 | Fortify Mind | three |
| meditative-102 | Catboy Maid SSR+ | 1 |
| meditativeplus-024 | Bob, Wisconsin's Strongest Soldier | 1 |
| meditativeplus-025 | KY's Intuition | 3 |
| stinkyscape-046 | Circadian Halfcycler | 1 |
| stinkyscape-079 | Orca | 2 |
| stinkyscape-102 | Book of No-No Words | 1 |
| stinkyscape-112-1 | Paycheck | 18, 39 |
| stinkyscape-154 | Dice of Doom | 100, 67, 0, 1, 80, twice |
| stinkyscape-157 | The Gauntlet | 3 |
| stinkyscapeplus-017 | Smoothie | two |
| stinkyscapeplus-018 | Large Smoothie | three |
| stinkyscapeplus-038 | Arc | twice |
| stinkyscapeplus-061-1 | Shawarma Law | third, three |
| stinkyscapeplus-078 | Slashed Dream Cries in Red | two, 2, 3, 4 |
| felinorsvshumans-016 | Travertine | 1 |
| felinorsvshumans-034 | Half-True Craft a Card | 2, 3 |
| felinorsvshumans-074-1 | Yile, Acceleration Supremacist Prime | 2, four |
| felinorsvshumans-081 | Old-Timer Catboy | 1, 2, 3 |
| felinorsvshumans-112 | Jilliax Deluxe | four |
| felinorsvshumans-131 | Plagiarized: Pattern Recognition | two |
| felinorsvshumans-150 | Plagiarized: Merge Conflict | two |
| felinorsvshumans-171 | Plagiarized: Deep Crawler | three |
| stinkyscapeplusplus-038 | Chancemaker | 12 |
| vainglorious-023 | Bonesaw | third |
| vainglorious-049 | Drake Breeder | two |
| vainglorious-054 | Viola | 3 |
| vainglorious-067 | Vox | twice |
| vainglorious-097-2 | Mimicked Deathstalker | two |
| vainglorious-106 | Lyra | 8 |
| vainglorious-152 | Lorelai | 2 |
| vainglorious-168 | Roll Queue Enabled | 1, 5 |
| vainglorious-170 | Gachaholics Anonymous | 1 |
| vainglorious-180 | Minion Miner | four |
| vainglorious-188 | Ghostwing | 2, 4 |
| vainglorious-189 | Blackclaw | 3 |
| vainglorious-195 | Black Hands | 2 |
| vainglorious-211 | Unbalanced 5-Stack | 1 |
| vainglorious-217 | KY's Archive | 3 |
| infiniteassault-085 | Merge Conflict | two |
| vaingloriousplus-001 | Ozo | 2 |
| vaingloriousplus-004-2 | River Mobile Loser | 0, 1, 2, 3 |
| infiniteassault-184 | Pattern Recognition | two |
| infiniteassault-185 | Deep Crawler | twice |

### How many cards the play declares

The play asks for its targets before a tuned number could be read, and a count that outgrows the board
would leave the card unplayable (R8364001).

| id | card | numbers |
|---|---|---|
| core-026 | Glowy Jelly Bean | 2 |
| traininggrounds-050 | Legacy: Glowy Jelly Bean | 2 |
| stinkyscapeplus-023 | GIGA-ify | two |
| infiniteassault-122 | Freeze Ray Drone | two |
| infiniteassault-124 | Firewall Breach | two |
| infiniteassault-125 | Zone Lock | two |
| infiniteassault-143 | Zero-Click | two |
| infiniteassault-157 | Containment Field | two |
| puzzlebox-010 | Sigil Stone | two |

### A goal or a trigger that counts plays

A quest's goal (R7783006), and "their third card": the card is that moment, and its words name it by its
place in the turn.

| id | card | numbers |
|---|---|---|
| meditative-039-5 | Jade Beauty | 5, 10 |
| stinkyscape-007 | The Greatest Heist | 1, 2, 3, 5 |
| stinkyscape-112 | Job Application | 1, 2, three, 8, 0, 3 |
| felinorsvshumans-129 | Plagiarized: Overflow Error | third |
| battlegrounds-046 | Plagiarized: Overflow Error | third |
| vainglorious-200 | In Pursuit of Arcane Dust | 5, 12, 8 |
| vainglorious-215 | Frozen Through Time | third |
| infiniteassault-014 | Overflow Error | third |
| infiniteassault-140 | Kill Switch | third |

### A rule of the game, not the card's number

The floor of a cost or a stat, the crit every card stops at, the price a subsystem sets for what it makes
(a fusion made in hand costs (0), a crafted potion its budget, a launch (4)) and a cost change the engine
applies outside the card's script (Trade, Silly Silas's Bounce).

| id | card | numbers |
|---|---|---|
| core-052 | Silly Silas | 0 |
| core-087 | Pocket Chaos | 1, 0 |
| core-099 | Craft a Card | 0 |
| classic-052 | Final Gambit | 0 |
| classic-060 | Pile On | 1, 2 |
| classic-088 | Siphon Squad | 0 |
| meditativeplus-016 | Jazakus | 1 |
| meditativeplus-016-1 | Jazakus Prime | 3 |
| stinkyscape-118 | Secure System | 0 |
| stinkyscape-t-dormant-starship | Dormant Starship | 3 |
| felinorsvshumans-031 | Desperate Plea | 0, 1 |
| felinorsvshumans-034 | Half-True Craft a Card | 0 |
| felinorsvshumans-156 | Plagiarized: Prompt Engineer | 1 |
| vainglorious-069 | Yates | 0 |
| vainglorious-097-2 | Mimicked Deathstalker | 0 |
| vainglorious-199 | A Dance with Fate | 100 |
| vainglorious-218 | Weighted Trace | 0 |
| infiniteassault-018 | Prompt Engineer | 1 |
| battlegrounds-017 | Plagiarized: Model Collapse | 1 |

### What a later turn does, once the card is gone

The effect runs from the player, not from the card, for the rest of the game. A tuned number would stay
behind on a card that no longer exists.

| id | card | numbers |
|---|---|---|
| stinkyscape-039 | The Narcor Project | two |
| stinkyscapeplus-082 | Endless Expedition | 3 |
| stinkyscapeplus-166 | Mindustrial Revolution | 1 |
| vainglorious-102 | Jamazon Jrime | 0 |
| vainglorious-139 | Consumable Subscription | 0 |
| vainglorious-190 | Deal with the Devil | 2 |

### A number on another form or another card

The stats and keywords of the Embiggened form, of a module worn by another card or of the card it makes.
The menu's own rows tune them where they stand (R482).

| id | card | numbers |
|---|---|---|
| classicplus-065-1 | Rotten Grape | 1 |
| meditative-021 | API Key Fishing | 2 |
| stinkyscapeplus-006-1 | Fine Fermented Grape | 2 |
| stinkyscapeplus-064 | Surge Wall | 0, 25, 50 |
| stinkyscapeplus-065 | Thorium Wall | 0, 50, 5, 100, 10 |
| stinkyscapeplus-066 | Plastanium Wall | 0, 20, 40 |
| stinkyscapeplus-067 | Phase Wall | 5, 25, 10, 50 |
| stinkyscapeplus-t-warhero-token-tag | Warhero Token Tag | 0 |
| felinorsvshumans-112-9 | Twin Module | two |
| vainglorious-072 | Ringo | 1 |
| vainglorious-082 | DC Glitch | 3 |

### What the Battlegrounds shop pays

The shop's rule counts and pays between combats, or as the warband is built for one. A Buff lasts one combat and
never reaches it.

| id | card | numbers |
|---|---|---|
| battlegrounds-014 | Nine-Lives Accountant | 9, 2, 4 |
| battlegrounds-015 | Plagiarized: Spark Plug | 1, 2 |
| battlegrounds-020 | Gatling Pea | 1, 2 |
| battlegrounds-022 | Keymaster Keenus | 3, 6 |
| battlegrounds-025 | Plagiarized: Group Project | 2, 1, 4 |
| battlegrounds-027 | Coupon Clipper | 1, 2, 4 |
| battlegrounds-028 | Exchange Student | 2, 4 |
| battlegrounds-030 | RR-5000 | 2, 4 |
| battlegrounds-036 | Mulch Muncher | 1, 2 |
| battlegrounds-040 | Alpha's Understudy | 2, 4 |
| battlegrounds-042 | Salvage Tug | 2 |
| battlegrounds-051 | Shadowstep | 2 |
| battlegrounds-056 | Plagiarized: Compute Cluster | 1, 2, 4 |
| battlegrounds-062 | Insurance Fraud | 1, 2, 4, 8 |
| battlegrounds-064 | Frequent Buyer Card | 5, 3 |
| battlegrounds-065 | Rain Check | 1, 2 |
| battlegrounds-070 | Medina Outfitter | 1, 2 |
| battlegrounds-073 | Commander of the Guard | 3 |
| battlegrounds-074 | Old-Timer Catboy | 1, 2 |
| battlegrounds-078 | Jlockeed's Spacerace Propaganda | 1, 2 |
| battlegrounds-081 | Lane Eater | 2, 4 |
| battlegrounds-082 | Grumpjaw | 2 |

### The number KY's Constant is named for

It is the card: a different number would be a different constant.

| id | card | numbers |
|---|---|---|
| classicplus-041 | KY's Constant | 3 |

## Numbers that leave their category

A declared number takes its step, floor and cap from its category (R8854000). These keep their own, each
for the reason its row gives.

| id | card | number | why |
|---|---|---|---|
| core-023 | Reoccurring Dream | `chance` | The designer named its step in the card's own balance issue. |
| core-054 | Straaza | `cost` | No card the pool can give costs more. |
| core-067 | Zoomerbin Oomen | `cost` | No card the pool can give costs more. |
| core-098 | Heroic Power | `endTimes` | The designer named its step in the card's own balance issue. |
| core-098 | Heroic Power | `shot` | The designer named its step in the card's own balance issue. |
| classic-009 | Income Tax | `draws` | At 1 it would fire on every play or draw, so the count would stop being a count. |
| classic-038 | Jackiestan Auctioneer | `plays` | At 1 it would fire on every play or draw, so the count would stop being a count. |
| classic-075 | Argusland | `divisor` | Divided by 1, damage is not divided. |
| classic-079 | Risky Die | `threshold` | 0 is a cost a card can have, so 0 is the least it can name. |
| classicplus-014 | Forever& | `floor` | A Spell that comes back each time must cost something, or one turn has no end. |
| classicplus-030 | Felinor Fuser | `costLimit` | No card the pool can give costs more. |
| classicplus-037 | Wardrum | `threshold` | At 1 it would fire on every play or draw, so the count would stop being a count. |
| classicplus-042-1 | KY's Gift | `cost` | No card the pool can give costs more. |
| classicplus-067 | Pear | `cost` | No card the pool can give costs more. |
| classicplus-074 | Twice Forward One Step Backwards | `plays` | At 1 it would fire on every play or draw, so the count would stop being a count. |
| meditative-020 | Aestheticize the Game | `board` | The designer named its step in the card's own balance issue. |
| meditative-020 | Aestheticize the Game | `graveyard` | The designer named its step in the card's own balance issue. |
| meditative-020 | Aestheticize the Game | `health` | The designer named its step in the card's own balance issue. |
| meditative-022 | Mind Games | `fortifyCost` | 0 is a cost a card can have, so 0 is the least it can name. |
| meditative-042 | CN Flea Market | `yuan` | The designer named its step in the card's own balance issue. |
| meditative-045-1 | Knowledge Breaker Prime | `traps` | It summons into zones, or picks from the board, and there are five. |
| meditative-049-1 | YileGPT Prime | `picks` | It summons into zones, or picks from the board, and there are five. |
| meditative-058 | Permanent Underclassman | `cost` | No card the pool can give costs more. |
| meditative-059 | Permanent Upperclassman | `cost` | No card the pool can give costs more. |
| meditative-069 | The Maestro | `price` | An ability paid with counters must spend one. |
| meditative-079 | Touched by KY | `handSize` | The designer named its step in the card's own balance issue. |
| meditative-097-4 | Mega Church | `cheap` | 0 is a cost a card can have, so 0 is the least it can name. |
| meditative-097-6 | University | `times` | Each Buff is an effect on each permanent, so the total is bounded. |
| meditativeplus-001-2 | Spa Day | `heal` | The designer named its step in the card's own balance issue. |
| meditativeplus-001-6 | Stasis Field | `heal` | The designer named its step in the card's own balance issue. |
| meditativeplus-024 | Bob, Wisconsin's Strongest Soldier | `coins` | 0 is the least a random hit can deal or a drawback can take. |
| stinkyscape-003 | Meteor | `damage` | The designer named its step in the card's own balance issue. |
| stinkyscape-004-2 | KY's Last Exam | `damage` | The designer named its step in the card's own balance issue. |
| stinkyscape-004-4 | Last Word | `mana` | It is as much mana as the turn could ever use; a smaller step would do nothing. |
| stinkyscape-022 | Gatinsir | `chance` | The designer named its step in the card's own balance issue. |
| stinkyscape-095 | Faction: Vanguard Coalition | `cards` | It gives different cards of the list its text names, and no more than the list holds. |
| stinkyscape-159 | Faction: ETHICS | `cards` | It gives different cards of the list its text names, and no more than the list holds. |
| stinkyscape-160 | Faction: Golden Accord | `cards` | It gives different cards of the list its text names, and no more than the list holds. |
| stinkyscape-161 | Faction: Pegasus | `cards` | It gives different cards of the list its text names, and no more than the list holds. |
| stinkyscape-162 | Faction: Star-Jumper Core | `cards` | It gives different cards of the list its text names, and no more than the list holds. |
| stinkyscape-165 | The Trade Union | `trades` | Every turn already has one Trade. |
| stinkyscape-174 | Aerelret | `chance` | The designer named its step in the card's own balance issue. |
| battlegrounds-050 | Aerelret | `chance` | It keeps the step the designer named for the card it rewrites. |
| traininggrounds-028 | Occidental | `lanes` | It summons into zones, or picks from the board, and there are five. |
| stinkyscapeplus-035 | Scatter | `least` | 0 is the least a random hit can deal or a drawback can take. |
| stinkyscapeplus-080 | No Turning Back | `steepCost` | Below its printed (5) it would be no surcharge. |
| felinorsvshumans-046 | Manifestor | `cost` | No card the pool can give costs more. |
| felinorsvshumans-057-2 | Tackling | `look` | One card looked at is no choice. |
| felinorsvshumans-066 | Fuzzyfruit | `cost` | No card the pool can give costs more. |
| felinorsvshumans-080 | Support Chinook | `cost` | No card the pool can give costs more. |
| felinorsvshumans-082 | The Last Meow | `surcharge` | 0 is the least a random hit can deal or a drawback can take. |
| felinorsvshumans-097 | Paltry Felinor | `cost` | No card the pool can give costs more. |
| felinorsvshumans-101 | Dangerous Variant | `cost` | No card the pool can give costs more. |
| stinkyscapeplusplus-001 | Starpiece Assembler mk3 | `cost` | No card the pool can give costs more. |
| stinkyscapeplusplus-002 | Starpiece Assembler mk4 | `cost` | No card the pool can give costs more. |
| stinkyscapeplusplus-003 | Starpiece Assembler mk5 | `cost` | No card the pool can give costs more. |
| stinkyscapeplusplus-025 | Jelly Bean Crumb | `costLimit` | 0 is a cost a card can have, so 0 is the least it can name. |
| vainglorious-050 | Conjure Drakes | `drakes` | It gives different cards of the list its text names, and no more than the list holds. |
| vainglorious-097-1 | MOUSE | `theirCost` | 0 is a cost a card can have, so 0 is the least it can name. |
| vainglorious-163 | Roll Lock: Top | `units` | It gives different cards of the list its text names, and no more than the list holds. |
| vainglorious-164 | Roll Lock: Jungle | `units` | It gives different cards of the list its text names, and no more than the list holds. |
| vainglorious-165 | Roll Lock: Mid | `units` | It gives different cards of the list its text names, and no more than the list holds. |
| vainglorious-166 | Roll Lock: Support | `units` | It gives different cards of the list its text names, and no more than the list holds. |
| vainglorious-167 | Roll Lock: Bot | `units` | It gives different cards of the list its text names, and no more than the list holds. |
| vaingloriousplus-019 | F2Per | `cost` | 0 is a cost a card can have, so 0 is the least it can name. |
| infiniteassault-021 | Endless Production Line | `costLimit` | No card the pool can give costs more. |
| infiniteassault-024 | Mass Deployment | `costLimit` | No card the pool can give costs more. |
| infiniteassault-197 | Long Context | `handSize` | It holds a hand size between the game's own limit and what the table can show, one card at a time. |
| infiniteassault-211 | Grey Goo | `transforms` | There are two adjacent Units. |
| vaingloriousplus-004 | Roll Lock: River | `units` | It gives different cards of the list its text names, and no more than the list holds. |

## What issue #8854 changed

The numbers it made targets. Each keeps its printed value; `↑` and `↓` give the way a Buff moves it.

| id | card | new targets |
|---|---|---|
| core-040 | Echoes of the Forgotten | `exileTimes` ↑ |
| core-054 | Straaza | `cost` ↑ |
| core-067 | Zoomerbin Oomen | `cost` ↑ |
| core-077 | Professor Curvature | `minCost` ↓ |
| core-089 | Corpse Eater | `multiple` ↑ |
| core-092 | Felinor Fiender | `felinorTimes` ↑ |
| classic-006 | Cloaked Toe Cracker | `trapSetCost` ↓ |
| classicplus-030 | Felinor Fuser | `costLimit` ↑ |
| classicplus-042-1 | KY's Gift | `cost` ↑ |
| classicplus-043 | AI Slop | `setCost` ↓ |
| classicplus-053 | Book of Tokens | `most` ↑ |
| classicplus-054 | Book of Books | `temporary` ↑ |
| classicplus-067 | Pear | `cost` ↑ |
| meditative-058 | Permanent Underclassman | `cost` ↑ |
| meditative-059 | Permanent Upperclassman | `cost` ↑ |
| meditative-080 | Aluneth | `draw` ↑ |
| meditative-102 | Catboy Maid SSR+ | `draw` ↑, `jade` ↑ |
| meditativeplus-004 | Jlockeed's Supply Drop | `times` ↑ |
| meditativeplus-006 | Bloodbloom | `echo` ↑ |
| meditativeplus-010 | Medina Grifter | `setCost` ↓ |
| meditativeplus-022 | Mountaintop Garden | `setCost` ↓ |
| meditativeplus-024 | Bob, Wisconsin's Strongest Soldier | `turns` ↑ |
| stinkyscape-004 | Olivian Expanse | `setCost` ↓ |
| stinkyscape-004-2 | KY's Last Exam | `echoGain` ↑ |
| stinkyscape-004-5 | 1v1 Final Destination | `setCost` ↓ |
| stinkyscape-012-3 | Psychic Scream | `costLimit` ↑ |
| stinkyscape-016 | Rod of Ages | `goal` ↓ |
| stinkyscape-017 | Imprisoned Ship Smith | `dormant` ↓ |
| stinkyscape-019 | Imprisoned Cosmality | `dormant` ↓ |
| stinkyscape-026 | ZolarKeth | `pieces` ↑ |
| stinkyscape-046 | Circadian Halfcycler | `most` ↑ |
| stinkyscape-057 | Flak mk4 | `rounds` ↑ |
| stinkyscape-061 | Flak mk5 | `rounds` ↑ |
| stinkyscape-070 | Z'Zoth | `times` ↑ |
| stinkyscape-078 | Ozark | `miners` ↑ |
| stinkyscape-079 | Orca | `miners` ↑ |
| stinkyscape-080 | Galaxy | `miners` ↑ |
| stinkyscape-102 | Book of No-No Words | `cards` ↑, `most` ↑ |
| stinkyscape-113 | A Very Dandy Lad | `exileCost` ↑ |
| stinkyscape-128 | Jlockeed's Yamato Cannon | `embiggenedAttack` ↑ |
| stinkyscape-129 | Jlockeed's Missile Pod | `multiple` ↑ |
| stinkyscape-144 | Prepare For Liftoff | `setCost` ↓ |
| stinkyscape-149 | Wildar | `theirCost` ↑, `setCost` ↓ |
| stinkyscape-173 | Abandoned Spice Tower | `setCost` ↓ |
| traininggrounds-028 | Occidental | `lanes` ↑ |
| traininggrounds-056 | Legacy: Corpse Eater | `multiple` ↑ |
| stinkyscapeplus-004-1 | Profe Yates Prime | `traps` ↑ |
| stinkyscapeplus-005 | Dingleberry Droat | `setCost` ↓ |
| stinkyscapeplus-021 | Jlockeed Shredder-12 | `times` ↑ |
| stinkyscapeplus-035 | Scatter | `least` ↑, `most` ↑ |
| stinkyscapeplus-039 | Mindustrial Cross-over | `discount` ↑ |
| stinkyscapeplus-052 | Airblast Drill | `setCost` ↓ |
| stinkyscapeplus-053 | Laser Drill | `setCost` ↓, `finds` ↑ |
| stinkyscapeplus-057 | Phase Weaver | `setCost` ↓ |
| stinkyscapeplus-059 | Mass Driver | `setCost` ↓ |
| stinkyscapeplus-068 | Shadiris Visions | `discount` ↑ |
| stinkyscapeplus-069-1 | Sweet Essence | `neighborDiscount` ↑ |
| stinkyscapeplus-075-1 | J-lease S-Space EX-plorer Pack | `setCost` ↓ |
| stinkyscapeplus-096 | Open Enrollment | `setCost` ↓, `discount` ↑ |
| stinkyscapeplus-097 | Selective Enrollment | `discount` ↑ |
| stinkyscapeplus-098 | Doomed Ship | `setCost` ↓ |
| stinkyscapeplus-103 | Transcend | `step` ↑ |
| stinkyscapeplus-104 | Tireless Cultivation | `step` ↑ |
| stinkyscapeplus-105 | Spacersi | `step` ↑ |
| stinkyscapeplus-125 | Omura | `cooldown` ↓ |
| stinkyscapeplus-155 | The Far Vagabond | `setCost` ↓ |
| stinkyscapeplus-162 | Edwin Van’Spacechief | `comboTimes` ↑ |
| stinkyscapeplus-165 | Shadiris | `casts` ↑ |
| felinorsvshumans-016 | Travertine | `temporary` ↑ |
| felinorsvshumans-016-2 | Living Travertine | `floatTimes` ↑ |
| felinorsvshumans-017 | Jlockeed Shredder-14 | `times` ↑ |
| felinorsvshumans-035 | Looksmaxxer | `times` ↑ |
| felinorsvshumans-043 | Dragon's Bane | `times` ↑ |
| felinorsvshumans-046 | Manifestor | `cost` ↑ |
| felinorsvshumans-053 | Jay Sharpshooter | `shotPrice` ↓ |
| felinorsvshumans-061 | Devolve | `step` ↑ |
| felinorsvshumans-066 | Fuzzyfruit | `cost` ↑ |
| felinorsvshumans-080 | Support Chinook | `cost` ↑ |
| felinorsvshumans-087 | Baku's Bingeing | `discount` ↑ |
| felinorsvshumans-093 | Twin Tyrant | `targets` ↑ |
| felinorsvshumans-097 | Paltry Felinor | `cost` ↑ |
| felinorsvshumans-101 | Dangerous Variant | `cost` ↑ |
| felinorsvshumans-115 | Chaos Vending Machine | `chaosPrice` ↓ |
| felinorsvshumans-117 | Plagiarized: Backdoor | `steals` ↑ |
| felinorsvshumans-119 | Plagiarized: Scrap Prototype | `copies` ↑ |
| felinorsvshumans-123 | Plagiarized: Doppelganger Protocol | `brittleGain` ↑ |
| felinorsvshumans-126 | Plagiarized: Generated Filler | `temporary` ↑ |
| felinorsvshumans-129 | Plagiarized: Overflow Error | `discards` ↑ |
| felinorsvshumans-131 | Plagiarized: Pattern Recognition | `look` ↑ |
| felinorsvshumans-136 | Plagiarized: Swarm Shield | `workers` ↑ |
| felinorsvshumans-139 | Plagiarized: Callback | `copies` ↑ |
| felinorsvshumans-143 | Plagiarized: Deepfake | `brittleGain` ↑ |
| felinorsvshumans-152 | Plagiarized: Mana Leech | `crystals` ↑ |
| felinorsvshumans-155 | Plagiarized: Patient Machine | `dormant` ↓ |
| felinorsvshumans-160 | Plagiarized: Rate Limiter | `attackers` ↓ |
| felinorsvshumans-161 | Plagiarized: Replica Hatchery | `brittleGain` ↑ |
| felinorsvshumans-165 | Plagiarized: Synthetic Data | `temporary` ↑ |
| felinorsvshumans-168 | Plagiarized: Undo | `surcharge` ↑, `draw` ↑ |
| felinorsvshumans-174 | Plagiarized: Mirror Firewall | `multiple` ↑ |
| felinorsvshumans-175 | Plagiarized: Ouroboros Engine | `draw` ↑ |
| felinorsvshumans-176 | Plagiarized: Privilege Escalation | `stealCost` ↑ |
| felinorsvshumans-186 | Plagiarized: Clone Vat | `brittleGain` ↑ |
| felinorsvshumans-187 | Plagiarized: Dream Within a Dream | `brittleGain` ↑ |
| felinorsvshumans-192 | Plagiarized: Loopback, Who Returns | `returns` ↑ |
| felinorsvshumans-194 | Plagiarized: Model Collapse | `times` ↑ |
| felinorsvshumans-197 | Plagiarized: The Long Game | `dormant` ↓, `draw` ↑ |
| stinkyscapeplusplus-001 | Starpiece Assembler mk3 | `cost` ↑ |
| stinkyscapeplusplus-002 | Starpiece Assembler mk4 | `cost` ↑ |
| stinkyscapeplusplus-003 | Starpiece Assembler mk5 | `cost` ↑ |
| stinkyscapeplusplus-020 | Zubron | `setCost` ↓ |
| stinkyscapeplusplus-021 | Hydrax | `setCost` ↓ |
| stinkyscapeplusplus-038 | Chancemaker | `multiple` ↑ |
| stinkyscapeplusplus-040 | Mencion Stronghold | `stanceArmor` ↑ |
| stinkyscapeplusplus-t-heavy-water | Heavy Water | `surcharge` ↑, `costLimit` ↑ |
| vainglorious-019 | Minion's Foot | `cardCrit` ↑ |
| vainglorious-025 | Tornado Trigger | `crit` ↑ |
| vainglorious-049 | Drake Breeder | `setCost` ↓ |
| vainglorious-054 | Viola | `setCost` ↓ |
| vainglorious-059 | Frostburn | `surcharge` ↑, `costLimit` ↑ |
| vainglorious-060 | Broken Myth | `destroyCost` ↑ |
| vainglorious-061 | Churnwalker | `chainSpread` ↑ |
| vainglorious-065 | Clockwork | `discount` ↑ |
| vainglorious-097-1 | MOUSE | `theirCost` ↑ |
| vainglorious-097-2 | Mimicked Deathstalker | `temporary` ↑ |
| vainglorious-100 | Street Magician | `setCost` ↓ |
| vainglorious-106 | Lyra | `books` ↓ |
| vainglorious-119 | Soulfire | `multiple` ↑ |
| vainglorious-128 | Ultimate Bravery | `setCost` ↓ |
| vainglorious-136 | Shoe Seller | `discount` ↑ |
| vainglorious-138 | Big Haul | `temporary` ↑ |
| vainglorious-148 | Gold Miner | `turn` ↓ |
| vainglorious-170 | Gachaholics Anonymous | `lucky` ↑, `mostLucky` ↑ |
| vainglorious-173 | One Trick | `setCost` ↓ |
| vainglorious-174 | Two Trick | `setCost` ↓ |
| vainglorious-180 | Minion Miner | `lucky` ↑ |
| vainglorious-185 | Armory | `armoriesHeld` ↓ |
| vainglorious-187 | Halcyon Fold | `discount` ↑ |
| vainglorious-194 | Diamond Hands | `draw` ↑ |
| vainglorious-219 | Sovereigns Rise | `discount` ↑ |
| infiniteassault-002 | Scrap Prototype | `copies` ↑ |
| infiniteassault-004 | Wave Spawner | `drones` ↑ |
| infiniteassault-005 | Generated Filler | `temporary` ↑ |
| infiniteassault-006 | Hotfix | `draw` ↑ |
| infiniteassault-010 | Assault Carrier | `drones` ↑ |
| infiniteassault-014 | Overflow Error | `discards` ↑ |
| infiniteassault-020 | Synthetic Data | `temporary` ↑ |
| infiniteassault-021 | Endless Production Line | `costLimit` ↑ |
| infiniteassault-023 | The Generator | `cards` ↑ |
| infiniteassault-024 | Mass Deployment | `costLimit` ↑ |
| infiniteassault-025 | Mirage Weaver | `figments` ↑ |
| infiniteassault-028 | Doppelganger Protocol | `brittleGain` ↑ |
| infiniteassault-031 | Unreliable Narrator | `cards` ↑, `look` ↑ |
| infiniteassault-034 | Mass Hallucination | `costLimit` ↑ |
| infiniteassault-036 | Deepfake | `brittleGain` ↑ |
| infiniteassault-038 | Imaginary Friend | `figments` ↑ |
| infiniteassault-042 | Paranoia Engine | `figments` ↑ |
| infiniteassault-044 | The Lie Detector | `figments` ↑ |
| infiniteassault-045 | Dream Within a Dream | `brittleGain` ↑ |
| infiniteassault-052 | Thermal Paste | `brittleGain` ↑ |
| infiniteassault-062 | Burnout | `multiple` ↑ |
| infiniteassault-072 | Overclock to Infinity | `setCost` ↓ |
| infiniteassault-073 | Worker Thread | `copies` ↑ |
| infiniteassault-082 | Fork Bomb | `forks` ↑ |
| infiniteassault-084 | Distributed Mind | `timesPerTurn` ↑, `draw` ↑ |
| infiniteassault-086 | Replica Hatchery | `brittleGain` ↑ |
| infiniteassault-087 | Swarm Shield | `workers` ↑ |
| infiniteassault-094 | Batch Monarch | `brittleGain` ↑ |
| infiniteassault-101 | Rewind Drone | `spells` ↑ |
| infiniteassault-103 | Undo | `surcharge` ↑, `draw` ↑ |
| infiniteassault-104 | Stack Trace | `draw` ↑ |
| infiniteassault-105 | Callback | `copies` ↑ |
| infiniteassault-114 | Ouroboros Engine | `draw` ↑ |
| infiniteassault-118 | The Recursionist | `triggerTimes` ↑ |
| infiniteassault-119 | Snapshot Lich | `draw` ↑ |
| infiniteassault-123 | Cost Injection | `surcharge` ↑ |
| infiniteassault-124 | Firewall Breach | `draw` ↑ |
| infiniteassault-125 | Zone Lock | `draw` ↑ |
| infiniteassault-126 | Exploit Grunt | `times` ↑ |
| infiniteassault-131 | Privilege Escalation | `stealCost` ↑ |
| infiniteassault-133 | Backdoor | `steals` ↑ |
| infiniteassault-134 | Rootkit Runner | `steals` ↑ |
| infiniteassault-135 | Mana Leech | `crystals` ↑ |
| infiniteassault-142 | The Jailbreaker | `theirSurcharge` ↑ |
| infiniteassault-144 | Total Compromise | `costLimit` ↑, `surcharge` ↑ |
| infiniteassault-152 | Rate Limiter | `attackers` ↓ |
| infiniteassault-156 | Mirror Firewall | `multiple` ↑ |
| infiniteassault-178 | Dataset Thief | `steals` ↑ |
| infiniteassault-180 | Scraped Profile | `copies` ↑ |
| infiniteassault-181 | Plagiarism Bot | `timesPerTurn` ↑ |
| infiniteassault-184 | Pattern Recognition | `look` ↑ |
| infiniteassault-188 | Overfitting | `buff` ↑ |
| infiniteassault-189 | Clone Vat | `brittleGain` ↑ |
| infiniteassault-190 | Total Recall | `cards` ↑ |
| infiniteassault-197 | Long Context | `draw` ↑ |
| infiniteassault-199 | Patient Machine | `dormant` ↓ |
| infiniteassault-200 | Superintelligence Seed | `dormant` ↓ |
| infiniteassault-211 | Grey Goo | `transforms` ↑ |
| infiniteassault-213 | The Long Game | `dormant` ↓, `draw` ↑ |
| infiniteassault-215 | The Optimizer | `transforms` ↑ |
| infiniteassault-217 | Echo-1, First Hallucination | `figments` ↑ |
| infiniteassault-218 | Thousand Faces | `draw` ↑ |
| infiniteassault-223 | Loopback, Who Returns | `returns` ↑ |
| infiniteassault-225 | Root Kit, the Exploiter | `tax` ↑ |
| infiniteassault-229 | The Harvester | `steals` ↑, `copies` ↑ |
| infiniteassault-231 | The Black Box | `exiles` ↑, `health` ↑ |
| infiniteassault-233 | Model Collapse | `times` ↑ |
| infiniteassault-235 | The Prime Generator | `cards` ↑ |
| infiniteassault-235-1 | The Prime Generator, Iteration Two | `summons` ↑ |
| infiniteassault-239 | Zero-Day | `costLimit` ↑ |
| puzzlebox-006 | Domino | `units` ↑ |

The numbers whose step now follows their category, where one Buff moved a large number by 1, or a
percentage had no cap.

| id | card | step |
|---|---|---|
| core-004 | Gary the Gambler | `coins` 1 → 2 |
| core-027 | Blood Ridden Glowy Jelly Bean | `loss` 1 → 2 |
| meditative-039-6 | Cosmic Jade | `jade` 1 → 25 |
| meditativeplus-004 | Jlockeed's Supply Drop | `embiggenedDamage` 1 → 2 |
| stinkyscape-019 | Imprisoned Cosmality | `damage` 1 → 2 |
| stinkyscape-054 | Beam mk4 | `damage` 2 → 1 |
| stinkyscape-058 | Beam mk5 | `damage` 2 → 1 |
| stinkyscape-145 | Fortify Flesh | `most` 1 → 2 |
| stinkyscape-158 | Stratos Swarm | `most` 1 → 2 |
| traininggrounds-005 | Midlane Menace | `buff` 1 → 2 |
| stinkyscapeplus-002 | Lone Drifter | `buff2` 1 → 2 |
| stinkyscapeplus-006-2 | Stinky Cheese | `buff2` 1 → 2 |
| stinkyscapeplus-022 | Cryofluid | `buff` 1 → 2; `buff2` 1 → 2 |
| stinkyscapeplus-024 | Forced Propagation | `copy` 1 → 4 |
| stinkyscapeplus-035 | Scatter | `damage2` 1 → 2 |
| stinkyscapeplus-048 | Thorium | `buff` 1 → 2; `buff2` 1 → 2 |
| stinkyscapeplus-055 | Thorium Reactor | `chance` 1 → 2, at most 100; `damage` 1 → 8 |
| stinkyscapeplus-077 | Black Hole | `permanents` 1 → 2 |
| stinkyscapeplus-079 | A Glimpse into the Endless Sea | `armor` 1 → 2 |
| stinkyscapeplus-080 | No Turning Back | `starships` 1 → 2 |
| stinkyscapeplus-089 | Animosity | `card` 1 → 2 |
| stinkyscapeplus-100 | Plesiosize | `buff` 1 → 2; `buff2` 1 → 6 |
| stinkyscapeplus-101 | A Wee Whelp | `buff` 1 → 2; `buff2` 1 → 4 |
| stinkyscapeplus-123 | Oct | `heal` 1 → 2 |
| stinkyscapeplus-125 | Omura | `damage` 1 → 2 |
| stinkyscapeplus-126 | Vela | `damage` 1 → 2 |
| stinkyscapeplus-127 | Corvus | `damage` 1 → 20 |
| stinkyscapeplus-145 | Fire Beam mk5 | `burn` 1 → 2 |
| stinkyscapeplus-148 | Scourge Mortar mk5 | `toxic` 1 → 2 |
| stinkyscapeplus-t-the-enigmata | The Enigmata | `count` 1 → 2 |
| felinorsvshumans-016 | Travertine | `stacks` 1 → 2 |
| felinorsvshumans-016-2 | Living Travertine | `cap` 1 → 2 |
| felinorsvshumans-025 | Book of Jade | `chance` 6 → 10 |
| felinorsvshumans-067 | Big Game Hunter | `attack` 1 → 2 |
| felinorsvshumans-082 | The Last Meow | `felinor` 1 → 2 |
| felinorsvshumans-098-1 | Yarma Prime | `portals` 1 → 2 |
| felinorsvshumans-144 | Plagiarized: Doomsday Clock | `damage` 2 → 5 |
| felinorsvshumans-167 | Plagiarized: Thermal Throttler | `health` 1 → 2 |
| stinkyscapeplusplus-016 | Strip Miner mk5 | `resources` 1 → 2 |
| vainglorious-005 | Oakheart | `heroHealth` 1 → 2 |
| vainglorious-007 | Metal Jacket | `damageCut` 1 → 4 |
| vainglorious-009 | Slumbering Husk | `hitCap` 1 → 10, at most 100 |
| vainglorious-010 | Lifespring | `percent` 1 → 10, at most 100 |
| vainglorious-011 | Fountain of Renewal | `percent` 1 → 10, at most 100 |
| vainglorious-026 | Tyrant's Monocle | `crit` 1 → 6, at most 100 |
| vainglorious-027 | Lucky Strike | `crit` 1 → 2, at most 100 |
| vainglorious-029 | Serpent Mask | `heal` 1 → 5 |
| vainglorious-050 | Conjure Drakes | `size` 1 → 2 |
| vainglorious-069 | Yates | `percent` 1 → 4, at most 100 |
| vainglorious-072 | Ringo | `attacks` 1 → 2 |
| vainglorious-078-3 | Greater Healing Potion | `heal` 1 → 2 |
| vainglorious-080-4 | Mechanic Break mk2 | `credits` 1 → 50 |
| vainglorious-082 | DC Glitch | `ban` 1 → 2, at most 100; `nothing` 1 → 10, at most 100; `immune` 1 → 10, at most 100 |
| vainglorious-092 | Weapon Infusion | `crit` 1 → 6, at most 100 |
| vainglorious-101 | VG Item Shop | `gold` 1 → 9 |
| vainglorious-110 | Baron's Power Play | `damage` 1 → 2 |
| vainglorious-114 | Scout Trap | `damage` 1 → 2 |
| vainglorious-118 | Eve of Harvest | `heal` 1 → 4 |
| vainglorious-120 | Rivershop | `credits` 1 → 2; `killCredits` 1 → 2; `creditBonus` 1 → 5 |
| vainglorious-121 | Cull | `kills` 1 → 2; `reward` 1 → 13 |
| vainglorious-131 | Brazen Billy | `crit` 1 → 2, at most 100 |
| vainglorious-133 | Disenchant Button | `rare` 1 → 2; `epic` 1 → 4; `legendary` 1 → 5; `mythic` 1 → 6 |
| vainglorious-141 | Gold Treant | `credits` 5 → 9 |
| vainglorious-180-1 | Stabby Minion | `credits` 1 → 2 |
| vainglorious-180-2 | Shooty Minion | `credits` 1 → 2 |
| vainglorious-180-3 | Big Minion | `credits` 1 → 2 |
| vainglorious-180-4 | Minion Captain | `credits` 1 → 8 |
| vainglorious-182 | Minion Wave | `captain` 1 → 8, at most 100 |
| vainglorious-190 | Deal with the Devil | `armor` 1 → 5; `mana` 1 → 2 |
| vainglorious-199 | A Dance with Fate | `crit` 1 → 10, at most 100 |
| vainglorious-204 | Fireball | `damage` 1 → 2 |
| vainglorious-205 | Pyro Blast | `damage` 1 → 2 |
| vainglorious-206 | Crackle | `high` 1 → 2 |
| vainglorious-208 | Rolling Fireball | `damage` 1 → 2 |
| vainglorious-214 | Capacitor Plate | `healBonus` 1 → 10 |
| infiniteassault-059 | Voltage Spike | `health` 1 → 4; `empowered` 1 → 2 |
| infiniteassault-070 | Redline Overlord | `health` 1 → 4 |
| infiniteassault-071 | Thermal Throttler | `health` 1 → 2 |
| infiniteassault-072 | Overclock to Infinity | `damage` 1 → 2 |
| infiniteassault-161 | Defense in Depth | `armor` 1 → 2 |
| infiniteassault-168 | Impenetrable | `armor` 1 → 2 |
