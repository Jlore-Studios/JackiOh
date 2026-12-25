# Card state audit (issue #8855)

A record of one pass over every catalog entry, both faces: what a card keeps while a game runs, or works out from the board, and whether the player holding it can see it. Later cards owe this page nothing: §10.8 and R8855000 hold the rule, and `crates/tools/tests/acceptance.rs` holds a new card to it.

How a card's state reads, by what it is:

| What it is | How it reads |
|---|---|
| A number a card declares | A live `{key}` in its text, marked when it differs from the printed one (R386), with Spell Damage in it where the text says so (R8393000). |
| A count, a record or a number worked out | Braces after the words that name it (R280, R2476000): "for each card in your hand {4}", and toward a goal or a cap "or more Units {2/3}". |
| A count a card keeps on Units | A badge on the Unit with the card's name in its details: "2/3" (R2321000). |
| A counter, a keyword, a stat, a cost, a quest | Its own mark on the card. |
| An effect waiting on a player | A badge by the player (R169). |

**Who sees it.** "Holder" is the controller, of a card in hand or on the field. "Both" is both players, once the card is face-up on the field; a card in a hand or face-down on the field shows its state to its holder alone, and one in a deck to nobody.

## Shown in braces since this issue

Before this issue none of these said its state anywhere. Both faces show it unless a row says one.

| Entry | What it keeps or works out | Who sees it | Where |
|---|---|---|---|
| FvH #54 Intrepid Initiate | Whether its one time is spent, 0/1 or 1/1 (base) | Both | After "The first time you play a Spell" |
| FvH #68 Closeted Commentator | Whether its one time is spent, 0/1 or 1/1 (base) | Both | After "The first time a card transforms" |
| FvH #145 Plagiarized: Evolutionary Loop | Whether its one time is spent, 0/1 or 1/1 | Both | After "The first time a friendly Unit dies" |
| S+ #27 Gargantuar | Whether its one time is spent, 0/1 or 1/1 | Both | After "The first time this falls below half Health" |
| S+ #75 J-lease S-Space EX-plorer | Whether its one time is spent, 0/1 or 1/1 | Both | After "The first time you launch a Starship" |
| S+ #86 Astrophage | Whether its one time is spent, 0/1 or 1/1 | Both | After "The first time your opponent plays a Unit" |
| S+ #87 Frontier Flora | Whether its one time is spent, 0/1 or 1/1 | Both | After "The first time a Starship is launched" |
| S+ #88 Colony Watcher | Whether its one time is spent, 0/1 or 1/1 | Both | After "The first time this switches from Defense Position to Attack Position" |
| S+ #92 Crystalline Chiton | Whether its one time is spent, 0/1 or 1/1 | Both | After "The first time this survives damage" |
| S+ #101 A Wee Whelp | Whether its one time is spent, 0/1 or 1/1 | Both | After "The first time this destroys a Unit" |
| S+ #161 Space Invader | Whether its one time is spent, 0/1 or 1/1 | Both | After "The first time your turn starts" |
| S+ #T-AI-5 Lantern Distiller | Whether its one time is spent, 0/1 or 1/1 | Both | After "The first time your turn starts" |
| S++ #10 Wax Rager | Whether a Wax Rager's Death made it this turn, so that its own makes none | Both | After "Summon a Wax Rager" |
| #64 Gifted Program | Whether this turn's first cheap card is spent | Both | After "card you play each turn" |
| M #11 Double Header | Whether this turn's first card is spent | Both | After "The first card you play each turn" |
| S+ #30 Yeah I’m a War Hero | Whether this turn's first draw is spent | Both | After "The first card you draw each turn" |
| S+ #43 Segment | Whether it has countered this turn (base) | Both | After "per turn" |
| S #46 Circadian Halfcycler | The AI's actions this turn, of 3 | Both | After "actions of each of your turns" |
| VG #28 Tension Bow | Whether this turn's first attack is spent | Both | After "Your first attack each turn" |
| VG #42 Storm Crown | Whether this turn's first attack is spent | Both | After "Your first attack each turn" |
| FvH #160 Plagiarized: Rate Limiter | The Units your opponent has attacked with this turn, of its limit | Both | After "each turn" |
| C #49 Anti-Greed Machine | The cards drawn this turn, of its limit | Both | After "each turn" |
| VG #195 Black Hands | The Units your opponent has played this turn, of 2 | Holder; both once revealed | After "in a turn" |
| FvH #192 Plagiarized: Loopback, Who Returns | The returns it has used this game, of its limit | Both | After "a game" |
| S #16 Rod of Ages | Its keywords, of the number that makes it Radiant (base) | Both | After "make this Radiant" |
| VG #185 Armory | Your Armories, of the number it asks | Both | After "or more" |
| VG #177 Malene | Which effect her Death runs, once Wicked Escapade's pick gave her one | Holder only, on the field too: the pick is not told to the opponent (§10.6) | After "to gain as a Death" |
| VG #113 Pound Packer | The Shawarmas it has eaten, of 3 | Both | After "eats its next Shawarma" |
| VG #123 Commander of the Guard | Whether it gained its line | Both | After "this attacks her attacker too" |
| VG #178 Manor Attendant | Whether it gained its Death | Both | After "gain" |
| S #26 ZolarKeth | Whether it gained its end of turn | Both | After "End of turn" |
| VG #191 Vain Crystal | The share of Health it was infused with | Both | After "the share of its Health this was infused with" |
| C+ #26 Tommy Tempo | The mana you would lose | Holder | After "per mana lost" |
| M #5 Death by 1000 cuts | X | Holder | After "Echo X" |
| FvH #35 Looksmaxxer | The highest Attack and Health it would copy | Holder | After "the highest Attack", "the highest Health" |
| FvH #118 Plagiarized: Benchmark Run | The highest Attack and Health it would copy | Holder | After "the highest Attack", "the highest Health" |
| FvH #76 Desecrator | The cards in your graveyard | Holder | After "for each card exiled" |
| FvH #104 Dark Skies | The other cards in your hand | Holder | After "for each card in your hand" |
| VG #45 Twilight Drake | The other cards in your hand | Holder | After "for each card in your hand" |
| VG #46 Midnight Drake | The other cards in your hand | Holder | After "for each card in your hand" |
| VG #51 GIGA Drake | The other cards in your hand | Holder | After "for each card in your hand" |
| VG #47 Sunrise Drake | The empty spaces in your hand (VG #51 too) | Holder | After "for each empty space in your hand" |
| VG #48 Midday Drake | The empty spaces in your hand (VG #51 too) | Holder | After "for each empty space in your hand" |
| #76 Field of Dreams | The other cards in your hand | Holder | After "as many … as it holds" |
| FvH #134 Plagiarized: Second Draft | The other cards in your hand | Holder | After "Draw that many cards" |
| FvH #167 Plagiarized: Thermal Throttler | The full steps of Health your hero is missing | Holder; both on the field | After "Health your hero is missing" |
| M #73 Plate Packer | The Armor on the field | Holder | After "for each Armor on the field" |
| S #133 Ultra Capacitor | Your Starship Pieces it would count | Both | After "Starship Piece fused into it" |
| S #137.2 Sea Doctrine | Your Starship's Health | Holder | After "your Starship's Health" |
| S #137.3 Air Doctrine | Your Starship's Attack | Holder | After "your Starship's Attack" |
| VG #117 Aftershock | Your Spell Damage | Both | After "per Spell Damage you have" |
| FvH #158 Plagiarized: Quickgen Turret | The Created cards in your hand | Holder only, on the field too: the count is of a hidden hand | After "for each Created card in your hand" |

## Shown another way since this issue

| Entry | What it keeps or works out | Who sees it | Where |
|---|---|---|---|
| S+ #61.1 Shawarma Law | The Shawarmas each Unit has eaten, of 3 | Both | A badge on the Unit |
| VG #194 Diamond Hands | The Units whose one save is spent | Both | A badge on the Unit |

## Still to come in issue #8855

These wait for the issue's second part, as each needs its catalog entry edited.

| Entry | What it keeps or works out | Who sees it | Where |
|---|---|---|---|
| IA #112 Evolutionary Loop | Whether its one time is spent, 0/1 or 1/1 | Both | After "The first time a friendly Unit dies" |
| IA #152 Rate Limiter | The Units your opponent has attacked with this turn, of its limit | Both | After "each turn" |
| IA #140 Kill Switch | The cards your opponent has played this turn, of 3 | Holder, face-down | After "in a turn" |
| IA #223 Loopback, Who Returns | The returns it has used this game, of its limit | Both | After "a game" |
| IA #15 Drone Foundry | Your Drones, of the number it asks | Both | After "or more Drones" |
| IA #81 Overprovision | Your Units, of the number it asks | Holder | After "or more Units" |
| IA #208 Emergence | Your Units, of the number it asks | Holder, face-down | After "or more Units" |
| IA #61 Meltdown Charge | The mana you would have left | Holder | After "for each mana you have left" |
| IA #16 Benchmark Run | The highest Attack and Health it would copy | Holder | After "the highest Attack", "the highest Health" |
| IA #176 Imitation Engine | The highest Attack and Health it would copy | Holder | After "the highest Attack", "the highest Health" |
| IA #108 Second Draft | The other cards in your hand | Holder | After "Draw that many cards" |
| IA #71 Thermal Throttler | The full steps of Health your hero is missing | Holder; both on the field | After "Health your hero is missing" |
| IA #39 Shell Game | Your face-down cards | Holder | After "for each face-down card you have" |
| IA #62 Burnout | Your opponent's unspent mana | Holder, face-down | After "unspent mana" |
| IA #79 Thread Pool | Your other Units | Holder | After "for each other friendly Unit" |
| IA #95 The Botnet | Your other Units, for each of your Units | Holder; both on the field | After "for each other friendly Unit" |
| IA #88 Scale Out | The enemy Units | Holder | After "for each enemy Unit" |
| PB #15 Copycat Construct | The last Unit you played this turn, by name | Holder | After "the last Unit you played this turn" |
| IA #207 Recursive Self-Improvement | The bonus this copy gives, its growth in it | Holder | After "+{buff}/+{buff}" |
| IA #11 Quickgen Turret | The Created cards in your hand | Holder only, on the field too: the count is of a hidden hand | After "for each Created card in your hand" |
| VG #53 Crystal Bit | The number Spell Damage raises | Both | The number itself, raised and marked |
| VG #55 Shatterglass | The number Spell Damage raises | Both | The number itself, raised and marked |
| VG #57 Eclipse Prism | The number Spell Damage raises | Both | The number itself, raised and marked |
| VG #58 Heavy Prism | The number Spell Damage raises | Both | The number itself, raised and marked |
| VG #59 Frostburn | The number Spell Damage raises | Both | The number itself, raised and marked |
| VG #60 Broken Myth | The number Spell Damage raises | Both | The number itself, raised and marked |
| VG #65 Clockwork | The number Spell Damage raises | Both | The number itself, raised and marked |

## Shown in braces before this issue

Issues #1289, #2476, #8686 and those that brought each card gave these theirs. The holder sees each in hand where it means something there, and both players on the field.

| Entry | The words its state follows |
|---|---|
| #18 Bread and Butter | X = the Float + {bonus}; X = {multiplier} × the Float + {bonus} |
| #22 Carnivorous Cube | remember it |
| #31 KY's Math Equation | Fib(times played + 1); Fib(times played + 3) |
| #38 Quickstriker | X = cards you played earlier this turn |
| #39 Recycling Initiative | each other card you played this turn |
| #40 Echoes of the Forgotten | the cards in your exile; twice the cards in your exile |
| #65 Anguish Amulet | from this |
| #70 Spiteful Stab | Deal {damage} damage, +1 per full {healthStep} Health your hero is below 30, +{perExile} per card in your exile. |
| #91 Fed Fauci | +{mana} mana per Plague Counter |
| #93 Combo-Index | Grade; N = the grades from E to the current one |
| C #1 Curse of the Forgotten Classic | for each card in their exile |
| C #4 Palantir | Once it has stolen {threshold} |
| C #7 InfiniScepter | that Spell |
| C #9 Income Tax | the cards your opponent has drawn in a turn |
| C #19 Lizard's Breath | Your largest pile; Your two largest piles |
| C #38 Jackiestan Auctioneer | in a turn |
| C #43 Plague Nuke | for each Plague Counter that was on them |
| C #46 Divine Favor | Draw |
| C #59 Plague Doctor | the number of Plague Counters on the field |
| C #88 Siphon Squad | −X Attack |
| C+ #3 Second Amendment Snake | for each Plague Counter on this |
| C+ #12.6 Frozen Wastes | for each one destroyed |
| C+ #12.8 Frostspatula | every Unit this destroyed |
| C+ #29 Portal to the Past | the board your last game ended with |
| C+ #34 Memory Leak | Choose one; Activate: Lock an enemy zone; After your opponent plays a Unit or Field Spell, Lock its zone |
| C+ #37 Wardrum | non-Units in a turn; non-Unit you played this turn |
| C+ #39 Book Worm | Plague Counter |
| C+ #44 Simplicity Audit | all permanents; only your opponent's |
| C+ #45 Complexity Audit | all permanents; only your opponent's |
| C+ #74 Twice Forward One Step Backwards | your opponent plays |
| C+ #T-AI-2 Scaling Law | for each AI generated card you've played this game |
| C+ #T-AI-5 Autocomplete | the last Unit, Spell or Field Spell your opponent played |
| C+ #T-AI-6 Datacenter Fire | Deal 1 damage to each hero for each one destroyed; Deal 2 damage to the enemy hero for each one destroyed |
| C+ #T-AI-8 Rate Limit | card in a turn |
| M #8 Reach the Summit | Ascent level |
| M #40 Feng Shui | Your last element; your opponent's last element |
| M #54 Money Machine | the printed card |
| M #57 Clip-Farming Critikal | the card you played before this |
| M #60 Eschews | of your Units have died |
| M #94 Shrinking Felinor | Summon a Shrinking Felinor |
| M #96.1 Journey Complete | the cards that went on this journey |
| M+ #20.1 Lil' Kenny | With X |
| S #5 Masochism Unmasked | up to {cap} each turn |
| S #18.2 BALTHASAR | the last card you played |
| S #18.3 CASPER | if you Floated on your last turn |
| S #112 Job Application | Buff it {buffs\|time\|times}; add a Paycheck; Add your resume |
| S #135.1 Sack | the Unit stuffed into it |
| S #153 Stimmycheck | {chance}% chance |
| S #166 Scanning Probe mk1 | 5% chance; 20% chance |
| S #167 Scanning Probe mk2 | 5% chance; 20% chance |
| S #169 Tiny Asteroid | random Stinkyscape Resource; random Radiant Stinkyscape Resource |
| S #170 Medium Asteroid | random Stinkyscape Resource; random Radiant Stinkyscape Resource |
| S #171 Large Asteroid | random Stinkyscape Resource; random Radiant Stinkyscape Resource |
| S #172 Huge Asteroid | random Stinkyscape Resource; random Radiant Stinkyscape Resource |
| TG #24 Goliath Situation | that Unit |
| TG #25 Trigor | Summon a Trigor |
| TG #57 Legacy: Recycling Initiative | each other card you played this turn |
| S+ #42 Force Projector | up to {pool} each turn |
| S+ #74 Galaxia | The first Unit you play each turn |
| S+ #93 Recessive Replicators | that Unit |
| S+ #123 Oct | up to {pool} each turn |
| S+ #162 Edwin Van’Spacechief | +2X; +4X |
| S+ #T-warhero-token Warhero Token | Credits; the Warhero Tokens' worth; twice the Warhero Tokens' worth |
| S+ #T-warhero-token-tag Warhero Token Tag | Credits; the Warhero Tokens' worth; twice the Warhero Tokens' worth |
| FvH #36 Heartrock | incrementally better |
| FvH #82.1 Weakened Shrinking Felinor | Summon a Shrinking Felinor |
| FvH #91 KY's Log Exp of the FFT | X√(log₂X) |
| FvH #129 Plagiarized: Overflow Error | card in a turn |
| FvH #149 Plagiarized: Inevitable | for each turn this has been on the field |
| FvH #170 Plagiarized: Checkpoint Daemon | that snapshot |
| FvH #189 Plagiarized: Emergent Mind | for each card you played last turn |
| S++ #40 Mencion Stronghold | Immune to Spells; Armor 10; Indestructible; Evasive |
| VG #23 Bonesaw | The third time |
| VG #29 Serpent Mask | Once they have healed {heal} Health |
| VG #93 Crystal Infusion | your first damaging Spell each turn |
| VG #118 Eve of Harvest | After your Spells heal {heal} in all |
| VG #148 Gold Miner | Death: Gain {credits} Credits |
| VG #192.1 Vain Golem | Death: Summon {units} |
| VG #198 Stinky Coder | Discard the highest Cost card in your hand |
| VG #199 A Dance with Fate | take {damage} damage |
| VG #201 Learning to Spell | Each time your Spells have destroyed {kills} more Units |
| VG #202 Paper Weights | Each time you have destroyed {kills} more Units |
| IA #14 Overflow Error | card in a turn |
| IA #84 Distributed Mind | Once per turn; Twice per turn |
| IA #106 Checkpoint Daemon | that snapshot |
| IA #181 Plagiarism Bot | Once per turn; Twice per turn |
| IA #212 Inevitable | for each turn this has been on the field |
| IA #214 Emergent Mind | for each card you played last turn |
| IA #238 Critical Temperature | Deal {damage} damage |

## Shown in braces by issue #9023

Cards that read an earlier play, cast or death. Its pull request (#9065) gives each its braces, so this issue leaves them out.

| Entry | The words its state follows |
|---|---|
| S+ #84 Bogos Binted | that state |
| FvH #139 Plagiarized: Callback | the last Spell you played |
| FvH #141 Plagiarized: Copycat Drone | the last Unit your opponent played |
| FvH #146 Plagiarized: Emergent Behavior | for each turn you've started this game |
| FvH #164 Plagiarized: Shadow Library | a random card your opponent played last turn |
| FvH #179 Plagiarized: Rerun | you played this game |
| FvH #180 Plagiarized: Rollback Point | that died this game |
| FvH #188 Plagiarized: Eternal Return | every card you've played this game |
| FvH #191 Plagiarized: Everything You've Ever Played | different random Units your opponent played this game |
| VG #38 Miho | while this is in your hand |
| VG #44 Catherine | you've Frozen or Vanilla'd an enemy |
| VG #81.4 Mimicked The Hollow | the last Spell or Unit you played |
| VG #81.5 Mimicked Bloodreaver | random friendly Units that died this game; the strongest friendly Units that died this game |
| VG #98 ICE | the set of the last card you played |
| VG #106 Lyra | cast 3 Books this game; cast a Book this game |
| VG #200 In Pursuit of Arcane Dust | up to 5 times a turn |
| VG #212 Boosting Session | the last card you played |
| VG #213 Ranked Lobby | Boosting Session |
| IA #4 Wave Spawner | played a Created card this turn |
| IA #99 Recall | a random friendly Unit that died this game |
| IA #105 Callback | the last Spell you played |
| IA #107 Recursive Call | for each Recursive Call you've played this game |
| IA #110 Infinite Loop | a random friendly Unit that died this turn |
| IA #113 Rerun | you played this game |
| IA #116 Groundhog Day | the friendly Units that died since your last turn |
| IA #119 Snapshot Lich | the snapshot |
| IA #120 Eternal Return | every card you've played this game |
| IA #172 Training Data | your opponent played |
| IA #173 Copycat Drone | the last Unit your opponent played |
| IA #183 Shadow Library | a random card your opponent played last turn |
| IA #190 Total Recall | the last five cards your opponent played |
| IA #195 Power Law | for each Infinite Assault card you've played this game |
| IA #196 Emergent Behavior | for each turn you've started this game |
| IA #224 Rollback Point | that died this game |
| IA #229 The Harvester | a copy of a random Unit your opponent played this game; two copies of a random Unit your opponent played this game |
| IA #230 Everything You've Ever Played | random Units your opponent played this game |

## Shown by a mark of its own

| What a card keeps | Entries | Who sees it | Where |
|---|---|---|---|
| Counters (Plague, Credits, Jade), the Grade | Every card that places or reads them | Both | The counter on the card or by the player; #93's Grade in braces |
| Dormant, Brittle, Temporary, Durability, Charges and a used Activate | Every card with one | Both; the holder in hand | The keyword's own number, and the Activate button |
| Stats, Cost and keywords a card gains, or works out from the board | #89 Corpse Eater, C+ #64 Mulch Muncher, M #74 Montaña Giant, FvH #69 Cosplayer, FvH #82 The Last Meow, FvH #177 Plagiarized: Overparameterized, IA #80 Hive Ganger, IA #201 Overparameterized, VG #103 Crystal Hoarder, VG #187 Halcyon Fold, VG #215.6 Hrimthurr, VG #219 Sovereigns Rise and every card that Buffs, Nerfs or grants | Both; the holder in hand | The stat, the Cost gem, the keyword line and the Buff and Nerf marks |
| A quest's stage and count | C #90 In Too Deep, S #7 The Greatest Heist, S #112 Job Application, VG #96 Hero's Journey, VG #121 Cull, VG #199 A Dance with Fate, VG #200 In Pursuit of Arcane Dust, VG #215 Frozen Through Time | Both | The quest's lines on the card |
| A Heroic option taken, and Mighty | Every Heroic Unit | Both | The Heroic lines on the card |
| An effect fixed as the card was made | VG #80.3 Mechanic Break mk1, VG #80.4 Mechanic Break mk2, VG #80.5 Mechanic Break mk3 | Holder | The face prints that effect alone (R8566010) |
| A Unit's rank | VG #211 Unbalanced 5-Stack | Both | The rank mark on the Unit |
| Attacks a card counts on its Units | TG #31 Level Up! | Both | A badge on the Unit (R2321000) |
| A Unit an effect waits on | #50 K-Pop Fanatic, TG #15 In a hurry, S+ #94 PIP, S+ #98 Doomed Ship | Both | A mark on the Unit (R437) |
| A text given to another card | FvH #21 Scandalous Top Hat, VG #80.4 Mechanic Break mk2 | Both | The gained line in the Unit's details |
| An effect for the rest of the game, or on the next card played | #35 Lunar Eclipse, #77 Professor Curvature, #78 /fullsend, C #35 Prep, FvH #73 Bloodforged Crusader, FvH #82 The Last Meow, IA #60 Pit Crew, IA #225 Root Kit, the Exploiter, M #53 Prestige, PB #11 Double Take, S #44 Great Paperclip Theory I, S #137.2 Sea Doctrine, S #137.3 Air Doctrine, S+ #132 Great Paperclip Theory II, S+ #133 Great Paperclip Theory III, S+ #T-the-enigmata The Enigmata, VG #96.2 Heir of the Last Light, VG #97 Deathstalker Dario, VG #104 Spell Casting Initiate, VG #105 High Rolling Initiate, VG #124 Songbird | Both | A badge by the player (R169) |
| A countdown | FvH #144 Plagiarized: Doomsday Clock, FvH #151 Plagiarized: Logic Bomb, FvH #196 Plagiarized: Singularity, IA #141 Logic Bomb, IA #205 Doomsday Clock, IA #216.1 Singularity | Both | A badge by the player, or the number on the card |
| A card stored in, stacked on or fused into it | #22 Carnivorous Cube, C+ #33 Ivory Tower, FvH #112 Jilliax Deluxe, S #16 Rod of Ages, S #135.1 Sack | Both | The card shown with it, or its name in braces |
| A map and its position | S #148 Alteran Reach | Both | The Starscape's map |
| Whether its condition holds now | C #22 Mid Runner, C #36 Burn, C #40 MC Tech, #60 Bear Honeypot, #68 Twisted Sorcerer, #71 Intern Stimmy, C+ #50 Adaptive Growth | Holder | The glow on the card in hand |
| Whether it has revealed | C #5 Tesla, S #131 Spacerace Stimulus | Both | It lies face-up |
| A graveyard it lets you play from this turn | C #74 Corpse Plantation | Holder | The playable cards light up |
| Fruits, Modules, a copied Spell and other parts chosen for it | C #57 Echo, FvH #112 Jilliax Deluxe, S+ #17 Smoothie, S+ #18 Large Smoothie | Holder; both on the field | The face prints what it holds |

## Not shown, and why

Each keeps something for a moment, or something its holder reads elsewhere.

| Entries | What it keeps | Why no line of its own |
|---|---|---|
| #32 Prem Panther, #43 Big Felinor, #99 Craft a Card, C #28 Second Wind, C #37 Last Hurrah, C #44 Back from the GY, C #79 Risky Die, C+ #8 Withering Storm, C+ #32.2 Brawl, C+ #49 Jay Fungus, FvH #34 Half-True Craft a Card, FvH #45 Subject 9, FvH #51 Scavenger's Ingenuity, FvH #60.2 Tools of Cremation, FvH #74.1 Yile, Acceleration Supremacist Prime, FvH #93 Twin Tyrant, FvH #102 Diving Gryphon, FvH #108 Rush Token Boss, IA #28 Doppelganger Protocol, IA #127 Bad Prompt, IA #174 Scrape the Graveyard, IA #211 Grey Goo, IA #215 The Optimizer, M #4 Juicy Kumquat Melon, M #62 Small Time Recruits, M #78 Occidentless Mandate, M #96 Meditative Journey, M+ #1 Bob's Plan, M+ #1.1 Base Camp, M+ #3 Wondrous Wand, S #4.2 KY's Last Exam, S #4.5 1v1 Final Destination, S #6 Tylannt, S #40 Poison Capsule, S #T-anomaly-found Anomaly Found!, S #T-reknite Reknite, S+ #24 Forced Propagation, S+ #25 Snom Bunny, S+ #99 Big Time Recruits, S+ #141 Stinky 1x Engineer, VG #6 Reflex Block, VG #36 Tanyay, VG #54.1 Harmony Note, VG #80 Yile, Mechanical Anomaly, VG #80.1 Yile, Mechanical Anomaly Prime, VG #80.2 Yile, Mechanical Anomaly Prime Prime, VG #153 Rona, VG #161 Ocean Tracenami, VG #173 One Trick | The cards it drew, made or hit | It holds them for one resolution, and it is over before anyone could read it. |
| S #23 Warp Disruptor, S #24 Warp Disruptor II | The summons it has answered | A guard against answering one summon twice; it changes no later play. |
| C #65 Ace in the Hole | That its coin came up heads | It fires as the same turn ends. |
| FvH #46 Manifestor | Which of its two Units is Fragile | A secret from its opponent (its text says so); its holder sees Fragile on the one. |
| M #22.1 Fortify Mind | The guess | Chosen and answered in one resolution; the opponent's secret stays secret. |
| M #71 Pareto Optimality | Which The Cane is its own | The Cane stands on the board. |
| IA #86 Replica Hatchery, FvH #161 Plagiarized: Replica Hatchery, IA #94 Batch Monarch, IA #194 Compute Shard, FvH #121 Plagiarized: Compute Shard | The card or number it would pick | Already printed on a card the holder can see. |
| S #37 Kwzka, S #87 Siva 1, S #18.3 CASPER | The Units it Allured | Each wears Allure. |
| IA #198 Growth Spurt | The growth waiting on its Unit | It belongs to no card on the field; the Unit's stats show each step as it comes. A line of its own would need new state on the Unit, which would change the hash of games in progress. |
| VG #54 Viola | The Spell Damage its Melodious Tune has gained, its last Notes and how long it is Immune | The Spell Damage is a keyword on it, the Notes are listed in its details, and it wears Immune. |
| VG #190 Deal with the Devil, S #147.2 Wardrum Blob | How far off the Blob is | "Something is off with it" is a surprise its text keeps from both players. |
| S+ #55 Thorium Reactor | The card it asked you to discard | It holds it for one resolution. |
| VG #81.3 Mimicked Shadowreaper | That its Activate is ready again | The Activate button shows it. |
| VG #126 Entrench | The zones it Locked, and its Tribute to come | The zones show their Locks, and its Activate shows as used. |
| VG #124 Songbird | The Note your next Viola starts with | The badge says a Note waits; its words are stored in the game, so naming the Note would change the hash of games in progress. The log names the Note. |
| VG #69 Yates | The attacks its Flail has used | The attack glow says whether it can attack, and each hit shows its number. |
| VG #10 Lifespring, VG #11 Fountain of Renewal | Which of your Units took no damage since your last turn | The damage is each Unit's own and shows on it; a badge on every Unit still untouched would crowd the board to say nothing happened. |
| S+ #6.2 Stinky Cheese | What it gains as Temporary ends | The keywords and stats themselves show it. |
| S+ #120 Crawler, S+ #121 Toxopid | Nothing | What it remembered belongs to an earlier version of the card. |
| S+ #104 Tireless Cultivation | That it returns to hand this turn | It always does, as its text says. |
| S+ #89 Animosity, M+ #17 Dogpile | Something kept only in a deck | Nobody may read a deck. |
| VG #155 Common Trace, VG #156 Rare Trace, VG #157 Epic Trace, VG #158 Legendary Trace, VG #159 Mythic Trace | The text a transformed card keeps | The card prints it. |

A number that depends on the target a player has yet to pick, or on an X chosen as the card is played, is not shown: the card cannot know it before the choice.
