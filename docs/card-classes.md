# Every card's class

The class of each card a deck may hold, and why (R10929000, §5.5). `crates/cards/classes.json` is the data the client
reads; this page holds the reason beside it, and the counts. `crates/cards/tests/cross/classes.rs` fails when the two differ, and its
message prints the counts to paste here. A new card adds a row in both (`docs/ADDING_CARDS.md` §1).

A class is what a card does and is about, on both faces. Its set, name and tags never decide it.

## Counts

| Rarity | Common | Rare | Epic | Legendary | Mythic | Total |
|---|---|---|---|---|---|---|
| Engineer | 25 | 34 | 29 | 19 | 5 | 112 |
| Beastmaster | 29 | 34 | 29 | 15 | 5 | 112 |
| Scholar | 26 | 37 | 29 | 17 | 5 | 114 |
| Warlord | 29 | 34 | 27 | 19 | 5 | 114 |
| Occultist | 27 | 36 | 27 | 15 | 6 | 111 |
| Cleric | 30 | 33 | 28 | 15 | 5 | 111 |
| Hustler | 28 | 34 | 28 | 19 | 6 | 115 |
| Trickster | 30 | 35 | 26 | 18 | 7 | 116 |
| Neutral | 108 | 113 | 83 | 47 | 24 | 375 |
| All | 332 | 390 | 306 | 184 | 68 | 1280 |

| Cost | X | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7+ | Total |
|---|---|---|---|---|---|---|---|---|---|---|
| Engineer | 0 | 7 | 21 | 28 | 25 | 18 | 7 | 0 | 6 | 112 |
| Beastmaster | 0 | 3 | 27 | 31 | 22 | 16 | 9 | 0 | 4 | 112 |
| Scholar | 1 | 11 | 35 | 26 | 25 | 9 | 6 | 0 | 1 | 114 |
| Warlord | 1 | 2 | 23 | 26 | 28 | 24 | 9 | 0 | 1 | 114 |
| Occultist | 1 | 7 | 28 | 31 | 19 | 15 | 9 | 0 | 1 | 111 |
| Cleric | 0 | 7 | 35 | 29 | 17 | 14 | 7 | 1 | 1 | 111 |
| Hustler | 7 | 12 | 43 | 15 | 20 | 10 | 6 | 1 | 1 | 115 |
| Trickster | 0 | 6 | 43 | 31 | 20 | 13 | 3 | 0 | 0 | 116 |
| Neutral | 5 | 22 | 112 | 97 | 61 | 37 | 38 | 1 | 2 | 375 |
| All | 15 | 77 | 367 | 314 | 237 | 156 | 94 | 3 | 17 | 1280 |

| Type | Unit | Spell | Field Spell | Trap | Field Trap | Total |
|---|---|---|---|---|---|---|
| Engineer | 49 | 32 | 31 | 0 | 0 | 112 |
| Beastmaster | 62 | 33 | 15 | 2 | 0 | 112 |
| Scholar | 29 | 56 | 27 | 0 | 2 | 114 |
| Warlord | 80 | 13 | 20 | 1 | 0 | 114 |
| Occultist | 60 | 34 | 15 | 2 | 0 | 111 |
| Cleric | 34 | 48 | 26 | 3 | 0 | 111 |
| Hustler | 32 | 53 | 26 | 0 | 4 | 115 |
| Trickster | 50 | 29 | 9 | 23 | 5 | 116 |
| Neutral | 215 | 129 | 22 | 6 | 3 | 375 |
| All | 611 | 427 | 191 | 37 | 14 | 1280 |

| Set | Core | Classic | Classic+ | Meditative | Meditative+ | Stinkyscape | Training Grounds | Stinkyscape+ | Felinors vs Humans | Stinkyscape++ | Vainglorious | Vainglorious+ | Total |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Engineer | 2 | 0 | 3 | 3 | 1 | 41 | 1 | 22 | 19 | 12 | 8 | 0 | 112 |
| Beastmaster | 8 | 2 | 6 | 8 | 1 | 4 | 8 | 24 | 21 | 0 | 29 | 1 | 112 |
| Scholar | 13 | 12 | 12 | 8 | 9 | 4 | 2 | 5 | 21 | 0 | 27 | 1 | 114 |
| Warlord | 5 | 2 | 4 | 5 | 1 | 39 | 5 | 19 | 5 | 3 | 25 | 1 | 114 |
| Occultist | 12 | 30 | 6 | 7 | 1 | 8 | 5 | 7 | 21 | 2 | 10 | 2 | 111 |
| Cleric | 10 | 5 | 16 | 8 | 7 | 5 | 8 | 15 | 13 | 5 | 18 | 1 | 111 |
| Hustler | 8 | 3 | 5 | 18 | 1 | 13 | 2 | 10 | 13 | 6 | 33 | 3 | 115 |
| Trickster | 10 | 17 | 7 | 11 | 0 | 13 | 2 | 9 | 25 | 3 | 16 | 3 | 116 |
| Neutral | 32 | 19 | 19 | 34 | 5 | 50 | 27 | 55 | 59 | 12 | 53 | 10 | 375 |
| All | 100 | 90 | 78 | 102 | 26 | 177 | 60 | 166 | 197 | 43 | 219 | 22 | 1280 |

## Cards

| Id | Name | Class | Why |
|---|---|---|---|
| core-001 | Big D-fender | Warlord | raises Attack and Armor of defending Units |
| core-002 | Speciesist | Neutral | conditional removal of one enemy Unit |
| core-003 | Right-house defender | Cleric | shielded Unit that keeps coming back |
| core-004 | Gary the Gambler | Hustler | flips coins to set its stats |
| core-005 | Stockpile | Cleric | heals your hero and draws |
| core-006 | Mana Well | Hustler | gains extra mana every turn |
| core-007 | Jewelosco Scarab | Neutral | simple card discovery body |
| core-008 | Mr. Vanilla | Neutral | vanilla body with no text |
| core-009 | Moths to the Flame | Warlord | huge Health body drawing all attacks |
| core-010 | Rapid Replenish | Scholar | Combo Spell that only draws cards |
| core-011 | Tempo Timmy | Neutral | simple aggressive body |
| core-012 | Duplicating Felinors | Neutral | simple two-body Unit |
| core-013 | Jlockeed Shredder-10 | Engineer | a machine that damages every enemy each turn |
| core-014 | Jlockeed's Weapons | Beastmaster | buffs every Unit you control |
| core-015 | Me and Mr Token | Neutral | simple body plus a token |
| core-016 | Hit Job | Neutral | generic destroy a Unit |
| core-017 | Flood | Neutral | generic board clear |
| core-018 | Bread and Butter | Hustler | rewards Floating mana |
| core-019 | Midrange Menace | Cleric | a guard that heals to full every turn |
| core-020 | Pointmaster | Neutral | simple combat body |
| core-021 | Hinder | Neutral | small discard nuisance |
| core-022 | Carnivorous Cube | Occultist | Tributes a Unit and copies it on Death |
| core-023 | Reoccurring Dream | Hustler | random chance to make cards Radiant |
| core-024 | Efficiency Dividend | Neutral | flexible damage or healing |
| core-025 | 4-mana 7/7 | Neutral | plain large statline |
| core-026 | Glowy Jelly Bean | Neutral | simple card upgrade |
| core-027 | Blood Ridden Glowy Jelly Bean | Cleric | makes random hand cards Radiant |
| core-028 | Knockoff Temu Glowy Jelly Bean | Hustler | random targets across deck, hand and board |
| core-029 | GIGA Glowy Jelly Bean | Scholar | upgrades every card held |
| core-030 | Archivist | Neutral | simple body that draws one |
| core-031 | KY's Math Equation | Scholar | recurring damage Spell that scales with casts |
| core-032 | Prem Panther | Beastmaster | a hunting Beast whose kills feed you cards |
| core-033 | Unstable Clone Machine | Scholar | shuffles copies into your deck and draws |
| core-034 | Collateral Damage | Neutral | removal of any permanent |
| core-035 | Lunar Eclipse | Neutral | plain damage to one target |
| core-036 | Magic Jammed | Trickster | destroys or steals backrow and Locks the zone |
| core-037 | Gravedigger | Occultist | returns cards from your graveyard |
| core-038 | Quickstriker | Scholar | Combo damage from playing many cards |
| core-039 | Recycling Initiative | Scholar | returns copies of cards played this turn |
| core-040 | Echoes of the Forgotten | Occultist | damages from exiled cards |
| core-041 | Sheepish | Trickster | Trap transforms the enemy Unit into a Sheep |
| core-042 | Selective Breeding | Scholar | thins and reshapes your deck |
| core-043 | Big Felinor | Neutral | big body with removal |
| core-044 | True Strike | Neutral | plain piercing damage |
| core-045 | Deft Duelist | Beastmaster | a Unit that attacks at once |
| core-046 | Suppressive Aura | Neutral | simple board debuff |
| core-047 | Fig of Life | Cleric | large heal on a target |
| core-048 | 5pek Controller | Neutral | simple position switching utility |
| core-049 | Snom Bunny Mind Control | Trickster | takes an enemy card |
| core-050 | K-Pop Fanatic | Trickster | takes an enemy permanent by Allure |
| core-051 | KY's Private Tutor | Scholar | discovers a chosen card from your deck |
| core-052 | Silly Silas | Neutral | chaotic board reshuffle anyone could try |
| core-053 | Reno | Cleric | heals your hero up to full |
| core-054 | Straaza | Hustler | random Units at a heavy discount |
| core-055 | Lava Golem | Neutral | big body doubling as removal |
| core-056 | Jilliax | Warlord | weapon with Rush, Taunt, Lifesteal and shield |
| core-057 | Conjure KY | Scholar | adds several random cards to hand |
| core-058 | Rush Token Farm | Beastmaster | summons a token every turn and buffs them |
| core-059 | Unbiased Immigration | Engineer | a program that supplies cards turn after turn |
| core-060 | Bear Honeypot | Trickster | Trap ambushing the opponent's play |
| core-061 | Prejudiced Postdoc | Neutral | simple body copier |
| core-062 | Friend of Felinors | Beastmaster | fills the board with Felinor tokens and buffs |
| core-063 | Plastic Surgery | Warlord | grants a random combat keyword |
| core-064 | Gifted Program | Cleric | makes your cheap cards Radiant |
| core-065 | Anguish Amulet | Occultist | pays Health and exiles cards for reward |
| core-066 | The Rock | Occultist | a huge body paid for with a Tribute |
| core-067 | Zoomerbin Oomen | Trickster | sets a hidden Trap in your backrow |
| core-068 | Twisted Sorcerer | Occultist | dark magic measured by your hero's Health |
| core-069 | Call to Arms | Beastmaster | recruits several small Units from deck |
| core-070 | Spiteful Stab | Occultist | damage grows from lost Health and exile |
| core-071 | Intern Stimmy | Neutral | simple Trap recruit |
| core-072 | Reminisce | Occultist | recovers a card from your graveyard |
| core-073 | Anti-oneshot Armor | Cleric | protects your hero from big hits |
| core-074 | Adaptive UI | Neutral | flexible X Spell doing a bit of everything |
| core-075 | Infinite Reserves | Neutral | simple cantrip utility |
| core-076 | Field of Dreams | Occultist | fills hand with graveyard recovery |
| core-077 | Professor Curvature | Hustler | discounts your next expensive card |
| core-078 | /fullsend | Scholar | discounts and draws for a big Spell turn |
| core-079 | Twinspell | Scholar | gives your next Spell Echo |
| core-080 | Zao Gao | Occultist | discards cards to summon tokens |
| core-081 | Radiant Saintess | Cleric | makes your other Units Radiant |
| core-082 | KY's Trial | Scholar | discovers a card by set and number |
| core-083 | Transmogulate | Neutral | chaotic replacement of your cards |
| core-084 | Going Long | Warlord | gives your hero Armor |
| core-085 | Unlicensed Experimentation | Neutral | adds your opponent's permanents to your own |
| core-086 | "Miss" Mrow | Trickster | steals whatever destroys it |
| core-087 | Pocket Chaos | Trickster | disrupts the opponent's position |
| core-088 | Twisting Nether | Neutral | generic destroy everything clear |
| core-089 | Corpse Eater | Beastmaster | grows from friendly deaths |
| core-090 | Super-Virus Injection | Trickster | plants a virus in the opponent's deck |
| core-091 | Fed Fauci | Occultist | applies Toxic and builds Plague Counters |
| core-092 | Felinor Fiender | Beastmaster | grows with all your Felinors |
| core-093 | Combo-Index | Scholar | grades up by playing many cards |
| core-094 | Genn's Greed | Hustler | gains mana from cost parity deckbuilding |
| core-095 | Call to Chaos (Core Edition) | Neutral | holds a little of every class's work in one random effect |
| core-096 | My Pawn | Trickster | a Trap that cancels a lethal attack and scrambles the turn |
| core-097 | Zephrys | Neutral | flexible utility card |
| core-098 | Heroic Power | Neutral | flexible repeatable power |
| core-099 | Craft a Card | Cleric | blends the cards it Discovers into one, as a Smoothie does Fruit |
| core-100 | Ceaseless Void | Occultist | exiles all permanents, cheaper as cards burn |
| classic-001 | Curse of the Forgotten Classic | Neutral | direct damage plus a draw |
| classic-002 | The Trickster | Hustler | discounts your next Trap or Field Spell |
| classic-003 | Book of Heal | Cleric | heals a target |
| classic-004 | Palantir | Trickster | limits enemy draws and steals their Spells |
| classic-005 | Tesla | Neutral | Trap that shoots one Unit |
| classic-006 | Cloaked Toe Cracker | Trickster | hidden body that discounts your Traps |
| classic-007 | InfiniScepter | Scholar | recasts a stored Spell repeatedly |
| classic-008 | Pickle | Occultist | forces discards and exiles |
| classic-009 | Income Tax | Trickster | takes the opponent's hand when they draw |
| classic-010 | Exile | Trickster | counters and exiles an enemy card |
| classic-011 | Mind Melt | Trickster | looks at and exiles opponent's hand cards |
| classic-012 | Book of Blood | Occultist | a Spell that drains life from a Unit |
| classic-013 | Boots on the Ground | Neutral | small charging body that draws |
| classic-014 | Shadowstep | Trickster | Trap that Bounces your dead Units |
| classic-015 | Nose Hunter | Occultist | discards cards and exiles enemy deck cards |
| classic-016 | Book of Flame | Neutral | plain overflow damage Spell |
| classic-017 | Counterspell | Trickster | counters an enemy Spell |
| classic-018 | Glitch in the System | Occultist | exiles everything of one Cost |
| classic-019 | Lizard's Breath | Neutral | plain damage with pile bonuses |
| classic-020 | The Power to Punish | Neutral | repeatable damage choices |
| classic-021 | Turtinator | Occultist | Tributes a Unit to deal damage |
| classic-022 | Mid Runner | Trickster | Bounces enemy permanents |
| classic-023 | Devil's Pact | Scholar | Spell Damage and turns cards into Spells |
| classic-024 | Book of Knowledge | Neutral | plain card draw |
| classic-025 | Lag in the System | Occultist | exiles every cheap card in play |
| classic-026 | Rapid Draw | Scholar | draws then discards many cards |
| classic-027 | Pestilent Slime | Occultist | multiplies and spreads Plague Counters |
| classic-028 | Second Wind | Occultist | discards and replays cards from graveyard |
| classic-029 | Book of Vital Kill | Neutral | sets a hero's Health |
| classic-030 | Recycle | Occultist | shuffles your graveyard back into deck |
| classic-031 | Cookie Guild | Beastmaster | recruits cheap Units from your deck |
| classic-032 | Felinor Feelings | Trickster | steals an enemy Unit |
| classic-033 | Joro | Cleric | takes Spells aimed at your Units |
| classic-034 | Ancient Acquisition | Occultist | returns cards from your graveyard |
| classic-035 | Prep | Scholar | discounts your next Spell and draws one |
| classic-036 | Burn | Scholar | a cheap Spell that draws when mana is left |
| classic-037 | Last Hurrah | Scholar | draws your whole deck |
| classic-038 | Jackiestan Auctioneer | Scholar | draws and damages per card played |
| classic-039 | Outbreak | Occultist | places Plague Counters to steal or draw |
| classic-040 | MC Tech | Trickster | steals an enemy permanent |
| classic-041 | State of the Game | Neutral | simple Indestructible body |
| classic-042 | Transmutable Toxins | Occultist | Plague Counters weaken enemies and buff yours |
| classic-043 | Plague Nuke | Occultist | destroys all Units and counts Plague |
| classic-044 | Back from the GY | Occultist | summons Units from your graveyard |
| classic-045 | Nature Titan | Cleric | heals your hero |
| classic-046 | Divine Favor | Scholar | draws up to the other player's hand |
| classic-047 | Recurring Felinor | Occultist | recovers cards from your graveyard |
| classic-048 | Hired Shrimp | Neutral | body with quirky single removal |
| classic-049 | Anti-Greed Machine | Neutral | big Rush body |
| classic-050 | Voidwalker | Occultist | exiles graveyards and future deaths |
| classic-051 | Back Breaker | Neutral | body that destroys backrow on Death |
| classic-052 | Final Gambit | Cleric | prevents lethal and heals your hero |
| classic-053 | Plague Crawler | Occultist | places Plague Counters and draws |
| classic-054 | Rewind | Occultist | reuses Cries from your graveyard |
| classic-055 | Book of Wildfire | Scholar | damage Spell that turns into other Books |
| classic-056 | Spell Tyrant | Occultist | casts Spells from your graveyard |
| classic-057 | Echo | Scholar | copies the last Spell played |
| classic-058 | Common Resources | Scholar | draws from the opponent's deck |
| classic-059 | Plague Doctor | Occultist | damage scales with Plague Counters |
| classic-060 | Pile On | Beastmaster | recruits every permanent from your deck |
| classic-061 | Plague Bringer Goliath | Occultist | places Plague Counters |
| classic-062 | Living Bomb | Occultist | Plague Counters destroy permanents |
| classic-063 | Crop Dusting | Occultist | spreads Plague Counters on everything |
| classic-064 | Malzahar's Recycler | Scholar | converts discards into draws |
| classic-065 | Ace in the Hole | Hustler | coin flip decides the recruit |
| classic-066 | EU Striker | Neutral | tricky tempo body |
| classic-067 | Felinor Feeler | Trickster | forces the enemy's Units out of their attack |
| classic-068 | Small Card Lobbyist | Trickster | taxes or blocks expensive cards |
| classic-069 | Plague Charger | Occultist | grows with Plague Counters |
| classic-070 | Book of Plague | Occultist | places Plague Counters or gives Plague cards |
| classic-071 | Lane Eater | Trickster | Locks a lane and clears it |
| classic-072 | Grand Counterspell | Trickster | counters or steals enemy cards |
| classic-073 | Nurse Cleaver | Warlord | rushing Cleave and Lifesteal fighter |
| classic-074 | Corpse Plantation | Occultist | plays Units from your graveyard |
| classic-075 | Argusland | Cleric | halves damage to your hero |
| classic-076 | Plague Bringer | Occultist | places Plague Counters and draws |
| classic-077 | Anti-Magic Monkey | Trickster | makes Spells cost more |
| classic-078 | Mutate Spell | Occultist | spends and places Plague Counters |
| classic-079 | Risky Die | Hustler | gamble drawing discounted cards |
| classic-080 | BOOM! Big Max | Warlord | giant Trample attacker with Crater |
| classic-081 | The Power to Thrive | Neutral | flexible heal, draw or discount |
| classic-082 | Sheeople | Occultist | extra Tribute value and draws on Death |
| classic-083 | Flame Lance | Neutral | plain big damage to one Unit |
| classic-084 | Lockdown | Trickster | locks zones after permanents are played |
| classic-085 | King Wagtoggle | Neutral | swaps the two decks, whatever they hold |
| classic-086 | Genn | Neutral | large vanilla body with no text |
| classic-087 | Plague Chalice | Occultist | builds on Plague Counters to counter cards |
| classic-088 | Siphon Squad | Trickster | a Trap that saps the enemy's numbers |
| classic-089 | Paul Allen's Ghost | Neutral | shielded body that taxes targeting with discards |
| classic-090 | In Too Deep | Neutral | general reward engine any deck could use |
| classicplus-001 | Doom Shroom | Occultist | exiles every Unit when your hero is attacked |
| classicplus-002 | Groom Shroom | Beastmaster | fills your board with Felinor Units |
| classicplus-003 | Second Amendment Snake | Occultist | builds Plague Counters that explode on Death |
| classicplus-004 | Juhan Biggest Bat | Neutral | mostly a body with a stacking quirk |
| classicplus-005 | Guy Att | Neutral | simple body that destroys your own backrow |
| classicplus-006 | Wrong-House Attacker | Occultist | Poisonous killer that can come back |
| classicplus-007 | The House | Occultist | spends Plague Counters to summon defenders |
| classicplus-008 | Withering Storm | Trickster | Nerfs cards in your opponent's deck |
| classicplus-009 | Silence | Trickster | takes away what a Unit can do |
| classicplus-010 | New Wraps | Cleric | gives a Unit Reborn and makes it Radiant |
| classicplus-011 | Anime Armor | Cleric | caps damage to your hero and itself |
| classicplus-012 | The Mother Pancake | Cleric | keeps making Pancake food tokens |
| classicplus-013 | Mommy Barker | Cleric | leaves a Pancake food token on Death |
| classicplus-014 | Forever& | Scholar | makes your next Spell return to hand |
| classicplus-015 | Conjure Rush Token | Warlord | token gains a combat keyword |
| classicplus-016 | Conjure Rush Token+ | Hustler | coin flip decides the token's keywords |
| classicplus-017 | Conjure Rush Token++ | Warlord | tokens loaded with six combat keywords |
| classicplus-018 | Gullible Treatler | Neutral | plain big body with a drawback condition |
| classicplus-019 | League of Losers | Hustler | five Losers, and a coin flip on whether Mid is Fed |
| classicplus-020 | Mushroom Power | Beastmaster | grows the Units beside it |
| classicplus-021 | Whirlwind | Neutral | plain damage to every Unit |
| classicplus-022 | Blood Moon | Trickster | Trap that turns enemy healing into damage |
| classicplus-023 | Dropshipping | Hustler | cheap random goods that must be sold on at once |
| classicplus-024 | Crushing Walls | Neutral | plain destruction of two lanes |
| classicplus-025 | Soul Shot | Neutral | plain removal of a random enemy Unit |
| classicplus-026 | Tommy Tempo | Warlord | Taunt body that grows huge |
| classicplus-027 | Zephrys Zealotism | Neutral | generic hand replacement |
| classicplus-028 | Nuestro hogar, nuestras tumbas | Cleric | heals your hero and keeps coming back |
| classicplus-029 | Portal to the Past | Scholar | discovers cards from your last game |
| classicplus-030 | Felinor Fuser | Beastmaster | discovers Felinor Units and fuses them |
| classicplus-031 | Fusion Lab | Engineer | Field Spell that fuses cards repeatedly |
| classicplus-032 | Otherworldly Removal | Neutral | hands you generic removal Spells |
| classicplus-033 | Ivory Tower | Engineer | fuses a stacked Unit into a Field Spell |
| classicplus-034 | Memory Leak | Trickster | locks enemy zones as they play |
| classicplus-035 | Rollback | Trickster | takes back the turns the other player has taken |
| classicplus-036 | Conjure Bones | Scholar | shuffles many Spells into your deck |
| classicplus-037 | Wardrum | Scholar | rewards playing Spells and recasts them |
| classicplus-038 | Solarius | Scholar | adds Spell Damage |
| classicplus-039 | Book Worm | Occultist | collects Plague Counters and pays off on Death |
| classicplus-040 | Appropriations | Neutral | flexible choice of several effects |
| classicplus-041 | KY's Constant | Scholar | Spell trick that rewrites a card number |
| classicplus-042 | KY's Test | Scholar | a KY exam paid in cards |
| classicplus-043 | AI Slop | Scholar | fuses random cards into your hand, free |
| classicplus-044 | Simplicity Audit | Neutral | mass removal with a quirky condition |
| classicplus-045 | Complexity Audit | Neutral | mass removal with a quirky condition |
| classicplus-046 | Felinor Flagbearer | Beastmaster | buffs your other Felinors |
| classicplus-047 | Jogg's Box | Scholar | casts a flood of Spells |
| classicplus-048 | Jlockeed's Lobbyist | Neutral | small body with a Death reward |
| classicplus-049 | Jay Fungus | Neutral | solid defensive body with a discount |
| classicplus-050 | Adaptive Growth | Neutral | generic board-wide stat swing |
| classicplus-051 | Jlockeed's J15 Fighter | Warlord | loaded with attack keywords |
| classicplus-052 | Jlockeed's Permanent Defense Contract | Engineer | contract that delivers tech cards every turn |
| classicplus-053 | Book of Tokens | Neutral | cheap simple token summon |
| classicplus-054 | Book of Books | Scholar | generates Books that repeat with Flashback |
| classicplus-055 | Book of Greed | Hustler | greed for the rarest cards |
| classicplus-056 | Book of Pain | Occultist | discard based disruption |
| classicplus-057 | Book of Stats | Beastmaster | grows one Unit |
| classicplus-058 | Fruit Basket | Cleric | adds Fruits to your hand |
| classicplus-059 | All Purpose Apple | Cleric | Fruit that heals and summons a token |
| classicplus-060 | Doctors Orders | Cleric | repeatedly hands out healing Apples |
| classicplus-061 | Bauble Bubble | Cleric | stores Stockpiles, which heal |
| classicplus-062 | KY's Papaya | Cleric | a Fruit Spell |
| classicplus-063 | Fruit Tree | Cleric | grows a free Fruit every turn |
| classicplus-064 | Mulch Muncher | Cleric | gets cheaper for each Fruit played |
| classicplus-065 | Two Grapes | Cleric | adds Grapes to your hand |
| classicplus-066 | Vine of Grapes | Cleric | adds many Grapes to your hand |
| classicplus-067 | Pear | Cleric | a Fruit that summons cheap Units |
| classicplus-068 | Organic Produce | Cleric | adds Fruits and makes them Radiant |
| classicplus-069 | Buff Billy | Neutral | scalable plain body |
| classicplus-070 | Chaos Machine | Hustler | random Buffs and Nerfs each turn |
| classicplus-071 | Book of Buff | Beastmaster | Buffs one permanent again and again |
| classicplus-072 | Book of Nerf | Trickster | Nerfs an enemy card heavily |
| classicplus-073 | Call to Chaos (Classic Edition) | Neutral | holds a little of every class's work in one random effect |
| classicplus-074 | Twice Forward One Step Backwards | Scholar | copies every second card the other player plays |
| classicplus-075 | J-lease J-Jungle EX-plorer | Neutral | plain body that seeds a pack |
| classicplus-076 | Brother Lar | Neutral | small body that leaves another behind |
| classicplus-077 | Anti-Softlock | Trickster | unlocks zones and alters every card |
| classicplus-078 | Claude's Datacenter | Scholar | adds a card with each activation |
| meditative-001 | Disruptive Disruptor | Occultist | forces repeated discarding |
| meditative-002 | Rampaging Rhino | Beastmaster | a beast Unit with discard drawback |
| meditative-003 | Jlockwork Machine | Neutral | big body with a drawback |
| meditative-004 | Juicy Kumquat Melon | Cleric | a Fruit that draws a curve of cards |
| meditative-005 | Death by 1000 cuts | Scholar | a Spell that Echoes for the mana left |
| meditative-006 | Me no Likey | Occultist | gives up a Unit for power |
| meditative-007 | Introspection | Cleric | heals allies every turn |
| meditative-008 | Reach the Summit | Neutral | generic scaling win condition |
| meditative-009 | Joint Filing | Engineer | amplifies recurring turn effects |
| meditative-010 | Double Counting | Neutral | generic Cry and Death doubler |
| meditative-011 | Double Header | Scholar | adds a free copy of your first card |
| meditative-012 | Fear Mongerer | Neutral | body that triggers your end effects |
| meditative-013 | Gatling Pea | Neutral | generic damage engine |
| meditative-014 | Prime Time | Neutral | card draw with a quirk |
| meditative-015 | Smelly Steven | Trickster | taxes your opponent's Spells |
| meditative-016 | Trenful Trickster | Trickster | summons random Traps each turn |
| meditative-017 | True Craft a Card | Neutral | generic card creation |
| meditative-018 | Expedition12 | Neutral | plain card upgrade |
| meditative-019 | Expedition123 | Neutral | generic armor and card gain |
| meditative-020 | Aestheticize the Game | Cleric | wins at a huge Health total |
| meditative-021 | API Key Fishing | Neutral | a long shot any deck can keep trying |
| meditative-022 | Mind Games | Neutral | generic choice of mana, damage or healing |
| meditative-023 | Golly Bob Howdy | Trickster | turns its neighbours into Sheep |
| meditative-024 | Polymorph | Trickster | turns a threat into a Sheep |
| meditative-025 | Blue-Eyes White Felinor | Neutral | big body with a Tribute cost |
| meditative-026 | Alternate Fate | Hustler | rewrites how mana is generated |
| meditative-027 | Clip-Farming Lawyer | Trickster | unlocks and locks zones for Coins |
| meditative-028 | Shade-iris | Occultist | plants Ancient Curses in the other player's deck |
| meditative-029 | Forbiddenous Factory | Occultist | spends Plague Counters to spread curses |
| meditative-030 | Fickle E-Kitten | Trickster | a charmer who changes sides for a richer owner |
| meditative-031 | The Conductor | Beastmaster | draws all your Created cards |
| meditative-032 | Spiritually 中国 | Hustler | randomly transforms your hand and summons |
| meditative-033 | First Day of 学校 | Neutral | plain random card gain |
| meditative-034 | 高考 | Neutral | mass removal with tribal condition |
| meditative-035 | RCTA (CN) | Neutral | simple stat buff |
| meditative-036 | CN Peptides | Hustler | coin flip buffs or destroys a Unit |
| meditative-037 | CN in a Bottle | Cleric | brings a Radiant card |
| meditative-038 | H1B Printer | Cleric | prints a Radiant card each turn |
| meditative-039 | 赌石 Addict | Hustler | gambling rock added to hand |
| meditative-040 | Feng Shui | Neutral | unusual element matching system |
| meditative-041 | CN Smuggler | Hustler | supplies gambling rocks every turn |
| meditative-042 | CN Flea Market | Hustler | spend currency shopping at a night market |
| meditative-043 | CN Jade Market | Hustler | adds gambling rocks for X mana |
| meditative-044 | CN Jade Well | Hustler | repeatedly produces gambling rocks |
| meditative-045 | Knowledge Breaker | Trickster | Nerfs other cards on field and in hands |
| meditative-046 | Conjure Intellect | Scholar | adds Books and other cards to hand |
| meditative-047 | 饕餮 | Beastmaster | a Beast that eats Units and grows by them |
| meditative-048 | Tranquility | Neutral | simple stall Spell |
| meditative-049 | YileGPT | Neutral | a small body that comes back as a Prime |
| meditative-050 | CN Tech | Hustler | whatever card is winning most |
| meditative-051 | Devin Bot | Neutral | board fill with small bodies |
| meditative-052 | Economic Anxiety | Neutral | simple combat buff |
| meditative-053 | Prestige | Cleric | moves Radiant status to another card |
| meditative-054 | Money Machine | Hustler | prints coins and tokens with coin flips |
| meditative-055 | Dragon Fruit | Cleric | a Fruit that gives a Prime card |
| meditative-056 | House Party | Warlord | summons a wall of defenders |
| meditative-057 | Clip-Farming Critikal | Scholar | returns the last card to replay it |
| meditative-058 | Permanent Underclassman | Neutral | body plus a random Unit |
| meditative-059 | Permanent Upperclassman | Neutral | body plus a random Unit |
| meditative-060 | Eschews | Hustler | casts random cards every turn |
| meditative-061 | Joon Juicer | Beastmaster | feeds the Unit beside it each turn |
| meditative-062 | Small Time Recruits | Neutral | plain card draw |
| meditative-063 | Skull of J'Nari | Beastmaster | summons a Unit from hand each turn |
| meditative-064 | Traitorous Blood | Trickster | Trap that redirects an enemy attack |
| meditative-065 | Keymaster Keenus | Warlord | equipped weapon with many combat keywords |
| meditative-066 | Fiery Waraxe | Warlord | weapon that attacks with First Strike |
| meditative-067 | Sentient Cat Ears | Warlord | is Equipped into a Unit |
| meditative-068 | Catnip | Neutral | plain animated body Trap |
| meditative-069 | The Maestro | Occultist | spends Plague Counters to exile cards |
| meditative-070 | I'M WILL BE YOUR DOOM | Neutral | big Rush body that gifts a Unit |
| meditative-071 | Pareto Optimality | Neutral | odd summoned attacker |
| meditative-072 | The Banisher | Occultist | exiles any Unit it damages |
| meditative-073 | Plate Packer | Warlord | grows with all the Armor on the field |
| meditative-074 | Montaña Giant | Neutral | big body with a hand size discount |
| meditative-075 | Ever Growing Tree | Engineer | Field Spell that fuses more into itself |
| meditative-076 | Do or Die | Trickster | marks and steals cards from their hand |
| meditative-077 | Bulk Booster | Hustler | cards in bulk, whatever they are |
| meditative-078 | Occidentless Mandate | Neutral | mass removal with a tribal condition |
| meditative-079 | Touched by KY | Scholar | raises hand size and draws four |
| meditative-080 | Aluneth | Scholar | draws three cards every turn |
| meditative-081 | Deadman's Hand | Scholar | shuffles copies of your hand into deck |
| meditative-082 | Medina Outfitter | Hustler | random Buffs across your hand |
| meditative-083 | Medina Enforcer | Hustler | Buffs the whole hand for later |
| meditative-084 | Volatility | Hustler | doubles random Buffs and Nerfs |
| meditative-085 | Playtester | Neutral | body that supplies utility |
| meditative-086 | Mayor Medinamogger | Neutral | plain body with an aura |
| meditative-087 | Tatches the Totem | Beastmaster | summons on tribal plays and buffs cards |
| meditative-088 | The True Sheep | Occultist | worth several Tributes, and finds a card to spend them on |
| meditative-089 | Jlarna | Hustler | lets you borrow mana on credit |
| meditative-090 | Spell Basket | Scholar | adds random Spells to your hand |
| meditative-091 | Windfast | Beastmaster | summons hand Units to make attacks |
| meditative-092 | Unan | Cleric | protects your hero and other Units |
| meditative-093 | Growing Felinor | Beastmaster | grows into a bigger Felinor on Death |
| meditative-094 | Shrinking Felinor | Neutral | big body that keeps coming back |
| meditative-095 | Call to Chaos (Meditative Edition) | Neutral | holds a little of every class's work in one random effect |
| meditative-096 | Meditative Journey | Neutral | hand cycling with a draw |
| meditative-097 | Jlockeed's Evil Blueprints | Engineer | discover a building and piece it together |
| meditative-098 | Showdown | Trickster | locks every other lane |
| meditative-099 | Paranoia | Trickster | makes your hidden trap-like set Spells Cloaked and tricky |
| meditative-100 | Greaser | Neutral | vanilla body with no text |
| meditative-101 | Gachaholic | Hustler | hands you random luck-based cards with Lucky |
| meditative-102 | Catboy Maid SSR+ | Hustler | Lucky draws and random counter gains |
| meditativeplus-001 | Bob's Plan | Neutral | generic discover of a win condition |
| meditativeplus-002 | NA Tech | Engineer | fuses two cards into one |
| meditativeplus-003 | Wondrous Wand | Scholar | a wand that draws cheap cards |
| meditativeplus-004 | Jlockeed's Supply Drop | Neutral | delayed damage or free random cards |
| meditativeplus-005 | Spirit Lash | Neutral | plain damage to all Units |
| meditativeplus-006 | Bloodbloom | Occultist | pays Health instead of mana for Spells |
| meditativeplus-007 | Life Mage | Cleric | Spell Lifesteal and doubled healing with Divine Shield |
| meditativeplus-008 | Arch Mage | Scholar | large Spell Damage boost |
| meditativeplus-009 | Magic Amplifier | Scholar | Spell Damage aura and adds damaging Spells |
| meditativeplus-010 | Medina Grifter | Scholar | takes a card when played as a Combo |
| meditativeplus-011 | Living Mana Potion | Scholar | tributes itself for burst Spell Damage |
| meditativeplus-012 | Living Armor Potion | Warlord | gives your hero Armor on demand |
| meditativeplus-013 | Living Health Potion | Cleric | potion that heals all allies |
| meditativeplus-014 | Potion Pouch | Cleric | fills your hand with potions |
| meditativeplus-015 | Book of Potions | Cleric | adds Radiant potions to your hand |
| meditativeplus-016 | Jazakus | Cleric | crafts custom potions |
| meditativeplus-017 | Dogpile | Scholar | Spell that chains off your targeted Spells |
| meditativeplus-018 | Cognitive Offloading | Hustler | random AI takes over for bonus mana |
| meditativeplus-019 | Grubby Gloves | Scholar | reads cards off the other player's deck |
| meditativeplus-020 | KY's Competition | Neutral | summons one big body |
| meditativeplus-021 | Harmony Spirit | Beastmaster | resizes all Units and fills the board |
| meditativeplus-022 | Mountaintop Garden | Cleric | lets cards be played Radiant |
| meditativeplus-023 | Enormous Elderberry | Cleric | Fruit that adds embiggen cards |
| meditativeplus-024 | Bob, Wisconsin's Strongest Soldier | Neutral | flexible modal value Unit |
| meditativeplus-025 | KY's Intuition | Scholar | finds a card by reading its code |
| meditativeplus-026 | Scratch Pad | Scholar | write your own card into hand |
| stinkyscape-001 | Freeze Ray | Trickster | freezes adjacent or all enemy Units |
| stinkyscape-002 | Absolute Zero | Trickster | freezes a Unit permanently |
| stinkyscape-003 | Meteor | Trickster | locks the zone it lands in |
| stinkyscape-004 | Olivian Expanse | Neutral | generic discover of a finisher |
| stinkyscape-005 | Masochism Unmasked | Trickster | Trap redirects your damage to the opponent |
| stinkyscape-006 | Tylannt | Beastmaster | puts one more Quest on your board and moves them all on |
| stinkyscape-007 | The Greatest Heist | Engineer | a long Quest that pays Resources |
| stinkyscape-008 | Conjure Rosemary Triscuit | Cleric | brings a snack |
| stinkyscape-009 | Ticketed | Neutral | odd utility Field Spell |
| stinkyscape-010 | Otherworldly Endurance | Cleric | adds buff and shield Spells |
| stinkyscape-011 | Otherworldly Magic | Scholar | brings three damaging Spells |
| stinkyscape-012 | Otherworldly Nightmare | Occultist | adds the Shadow Words, which destroy Units by their stats |
| stinkyscape-013 | Asphyxiants Cloud | Occultist | a poison cloud that returns from the graveyard |
| stinkyscape-014 | Arm of the Jempire | Warlord | Taunt Units gain Attack when attacked |
| stinkyscape-015 | Arg Arg Defender | Neutral | small utility buff body |
| stinkyscape-016 | Rod of Ages | Warlord | weapon-like Field Spell gaining combat keywords |
| stinkyscape-017 | Imprisoned Ship Smith | Warlord | awakens to summon a weapon |
| stinkyscape-018 | Imitated Instrumentality | Trickster | three machines that Allure, copy and may vote you out |
| stinkyscape-019 | Imprisoned Cosmality | Occultist | an imprisoned horror that wakes in anger |
| stinkyscape-020 | Tnack Trav | Scholar | copies another Unit's text |
| stinkyscape-021 | Moonberry | Cleric | Fruit that adds a random card |
| stinkyscape-022 | Gatinsir | Warlord | answers an attack with Units that Equip weapons |
| stinkyscape-023 | Warp Disruptor | Warlord | raises Attack and forces attacks |
| stinkyscape-024 | Warp Disruptor II | Warlord | makes all Units attack enemy summons |
| stinkyscape-025 | KY's Tricknology | Hustler | chaos in the zones, one random Piece each |
| stinkyscape-026 | ZolarKeth | Neutral | one of two big effects to choose from |
| stinkyscape-027 | Drone Core I | Engineer | Drone Core summoning a machine |
| stinkyscape-028 | Drone Core II | Engineer | Drone Core summoning a machine |
| stinkyscape-029 | Drone Core III | Engineer | Drone Core summoning two machines |
| stinkyscape-030 | Drone Core IV | Engineer | Drone Core summoning three machines |
| stinkyscape-031 | Drone Core V | Engineer | Drone Core summoning a Corvette |
| stinkyscape-032 | Drone Core VI | Engineer | Drone Core summoning five machines |
| stinkyscape-033 | Drone Core VII | Engineer | Drone Core summoning a Corvette and drones |
| stinkyscape-034 | Drone Core VIII | Engineer | Drone Core filling the board with drones |
| stinkyscape-035 | Drone Core IX | Engineer | Drone Core summoning three Corvettes |
| stinkyscape-036 | Drone Core X | Engineer | Drone Core summoning a Battleship |
| stinkyscape-037 | Kwzka | Trickster | allures cheaper enemy Units as they are played |
| stinkyscape-038 | Shield Amplifier | Neutral | a shield part that suits any ship |
| stinkyscape-039 | The Narcor Project | Engineer | mines a Narcor Resource every turn |
| stinkyscape-040 | Poison Capsule | Warlord | a Piece that wears the enemy down each turn |
| stinkyscape-041 | Drone Sympathizer | Engineer | adds Drone Core cards to hand |
| stinkyscape-042 | Core Researcher | Engineer | Death adds a Radiant Drone Core |
| stinkyscape-043 | Healing Capsule | Neutral | a repair part that suits any ship |
| stinkyscape-044 | Great Paperclip Theory I | Engineer | builds an escalating Drone Core chain |
| stinkyscape-045 | Drone Commander | Engineer | fills your hand with Drone Cores |
| stinkyscape-046 | Circadian Halfcycler | Hustler | hands control to the AI |
| stinkyscape-047 | Circadian Fullcycler | Hustler | AI plays your turns |
| stinkyscape-048 | Ultralight Chassis | Neutral | plain Rush body |
| stinkyscape-049 | Spacemine | Neutral | plain damage on Death |
| stinkyscape-050 | Beam mk3 | Warlord | weapon Piece firing Cleave damage |
| stinkyscape-051 | Repeater mk3 | Warlord | weapon Piece firing repeated Pierce shots |
| stinkyscape-052 | Cannon mk3 | Warlord | a weapon Piece firing heavy shots |
| stinkyscape-053 | Flak mk3 | Warlord | weapon Piece hitting all enemy Units |
| stinkyscape-054 | Beam mk4 | Warlord | weapon Piece firing Cleave damage |
| stinkyscape-055 | Repeater mk4 | Warlord | weapon Piece firing repeated Pierce shots |
| stinkyscape-056 | Cannon mk4 | Warlord | a weapon Piece firing heavy shots |
| stinkyscape-057 | Flak mk4 | Warlord | weapon Piece hitting all enemy Units twice |
| stinkyscape-058 | Beam mk5 | Warlord | weapon Piece firing Cleave damage |
| stinkyscape-059 | Repeater mk5 | Warlord | weapon Piece firing repeated Pierce shots |
| stinkyscape-060 | Cannon mk5 | Warlord | a weapon Piece firing heavy shots |
| stinkyscape-061 | Flak mk5 | Warlord | weapon Piece hitting all enemy Units repeatedly |
| stinkyscape-062 | Miner mk1 | Engineer | mining Piece that gathers Resources |
| stinkyscape-063 | Miner mk2 | Engineer | mining Piece that gathers Resources |
| stinkyscape-064 | Miner mk3 | Engineer | mining Piece that gathers Resources |
| stinkyscape-065 | Miner mk4 | Engineer | mining Piece that gathers Resources |
| stinkyscape-066 | Miner mk5 | Engineer | mining Piece that gathers Resources |
| stinkyscape-067 | Tractor Beam | Engineer | gathers a Resource every turn |
| stinkyscape-068 | Stratos | Neutral | plain keyword body |
| stinkyscape-069 | Falcon | Neutral | plain aggressive body |
| stinkyscape-070 | Z'Zoth | Occultist | resummons graveyard Units and triggers their Deaths |
| stinkyscape-071 | A'Zoth | Occultist | resummons Units from your graveyard |
| stinkyscape-072 | Paragon mk1 | Warlord | Charge Flying Ranged striker |
| stinkyscape-073 | Paragon mk2 | Warlord | shielded Charge Flying Ranged striker |
| stinkyscape-074 | Paragon-X | Warlord | huge evasive shielded attacker |
| stinkyscape-075 | Badger | Engineer | gathers Resources when attacking |
| stinkyscape-076 | Honey Badger | Engineer | Rush attacker that gathers Resources |
| stinkyscape-077 | Yuma | Neutral | small utility body with a trade offer |
| stinkyscape-078 | Ozark | Warlord | equips a random mining Piece as weapon |
| stinkyscape-079 | Orca | Warlord | equips a mining Piece into itself |
| stinkyscape-080 | Galaxy | Warlord | equips Radiant Miners into itself |
| stinkyscape-081 | Radix | Warlord | equips two discovered Weapons into itself |
| stinkyscape-082 | Phalanx | Warlord | Armor body equipping two Weapons |
| stinkyscape-083 | Halo | Warlord | equips discovered Weapons into itself |
| stinkyscape-084 | Power Cell | Engineer | shuffles Metal Scraps into your deck |
| stinkyscape-085 | Prototype-X1 | Warlord | equips two Epic Weapons into itself |
| stinkyscape-086 | Prototype-X2 | Warlord | tributes to equip many Weapons |
| stinkyscape-087 | Siva 1 | Trickster | allures enemy Units to your side |
| stinkyscape-088 | Siva 2 | Occultist | gives your Humans Poisonous |
| stinkyscape-089 | Spice | Engineer | discovers cards from the space sets |
| stinkyscape-090 | After Burner | Neutral | big plain body |
| stinkyscape-091 | The Propagation's Wasp | Beastmaster | copies itself after attacking |
| stinkyscape-092 | The Propagation's Hornet | Beastmaster | Rush Unit that copies itself |
| stinkyscape-093 | Patcher Nanobots | Warlord | a guard for the ship |
| stinkyscape-094 | Tmack Trav | Neutral | plain keyword body |
| stinkyscape-095 | Faction: Vanguard Coalition | Neutral | discovers assorted named Units |
| stinkyscape-096 | Ocean Tsunami | Engineer | trades your hand for Resources |
| stinkyscape-097 | Asteroid Field | Engineer | damage on draw plus a Resource |
| stinkyscape-098 | Hull Booster | Neutral | plain armored body |
| stinkyscape-099 | No-No Words | Neutral | generic removal of one Unit |
| stinkyscape-100 | AP Rounds | Neutral | plain keyword body |
| stinkyscape-101 | Overdrive Module | Neutral | plain sticky body |
| stinkyscape-102 | Book of No-No Words | Neutral | generic removal card generation |
| stinkyscape-103 | Vxyl | Trickster | a hidden Unit that also hands you removal |
| stinkyscape-104 | Reflective Plating | Neutral | plain Piece that returns damage |
| stinkyscape-105 | Disintegrex | Neutral | changes death for both sides, on any ship |
| stinkyscape-106 | Warpfield Amplifier | Warlord | sends every Unit to the attack at launch |
| stinkyscape-107 | RR-5000 | Neutral | plain scaling body |
| stinkyscape-108 | Trila 3 | Warlord | a fighter that attacks twice from range |
| stinkyscape-109 | xxFreshJack | Neutral | generic big value body |
| stinkyscape-110 | iKwzki | Cleric | makes your permanents Radiant |
| stinkyscape-111 | Shockwave447 | Hustler | replaces both hands with random cards |
| stinkyscape-112 | Job Application | Hustler | long quest ending in Paychecks and discounts |
| stinkyscape-113 | A Very Dandy Lad | Neutral | exiles all cheap permanents |
| stinkyscape-114 | Arctic Citadel | Neutral | odd value body |
| stinkyscape-115 | Scornboi | Occultist | exiles every non-Human Unit |
| stinkyscape-116 | Megabase | Neutral | a wall that pays both players Credits |
| stinkyscape-117 | Core System | Scholar | returns every permanent to hand, to be played again |
| stinkyscape-118 | Secure System | Neutral | zeroes all Units' Attack |
| stinkyscape-119 | Unsecure System | Warlord | doubles Attack and grants First Strike |
| stinkyscape-120 | Wild System | Neutral | board clear through forced fights |
| stinkyscape-121 | System Schematic | Neutral | flexible utility card |
| stinkyscape-122 | Vamp Rounds | Neutral | plain Lifesteal body |
| stinkyscape-123 | Gokugains | Trickster | secretly Nerfs cards in their hand |
| stinkyscape-124 | Jlockeed's Shipbuilding Grant | Neutral | a few Pieces for any deck that flies a ship |
| stinkyscape-125 | Jlockeed's Spacerace Propaganda | Engineer | Field Spell supplying and discounting Starship Pieces |
| stinkyscape-126 | Jlockeed's Permanent Procurement Lobbying | Engineer | adds a Starship Piece every turn |
| stinkyscape-127 | Jlockeed's Siege Tank | Warlord | a tank that attacks every turn |
| stinkyscape-128 | Jlockeed's Yamato Cannon | Neutral | small keyword body |
| stinkyscape-129 | Jlockeed's Missile Pod | Neutral | recurring plain damage |
| stinkyscape-130 | Jlockeed's Starship Retrofitting Program | Engineer | turns a Unit into a Starship Piece |
| stinkyscape-131 | Spacerace Stimulus | Hustler | big cheap body on a condition |
| stinkyscape-132 | Defensive Crystal | Neutral | plain defensive body |
| stinkyscape-133 | Ultra Capacitor | Engineer | boosts Starship stats per Piece |
| stinkyscape-134 | Felinor Containment Chamber | Neutral | plain body with Death token |
| stinkyscape-135 | Sacked | Trickster | traps an enemy Unit in a Sack |
| stinkyscape-136 | Magic Module | Neutral | a module that suits any ship |
| stinkyscape-137 | Starfleet Commander | Warlord | a commander who strikes first and launches the fleet |
| stinkyscape-138 | Pocket Peptides | Cleric | Trap saves dying Units with peptides |
| stinkyscape-139 | Wormhole | Trickster | counters a Spell and steals it |
| stinkyscape-140 | Rush Token Launcher | Neutral | a gun that fires tokens, for any ship |
| stinkyscape-141 | Fruit Launcher | Neutral | fires a Fruit at anything, for any ship |
| stinkyscape-142 | Jade Launcher | Hustler | random rock rewards and counters |
| stinkyscape-143 | Book Launcher | Hustler | fires whatever Book comes up |
| stinkyscape-144 | Prepare For Liftoff | Neutral | half a graveyard card, half a launch card, so no one class's |
| stinkyscape-145 | Fortify Flesh | Warlord | grants a large amount of Armor |
| stinkyscape-146 | Flash Freeze | Trickster | freezes all Units on draw |
| stinkyscape-147 | IN33DH3 | Neutral | odd utility body |
| stinkyscape-148 | Alteran Reach | Engineer | Field Spell journey yielding Resources each turn |
| stinkyscape-149 | Wildar | Hustler | hands out random Call to Chaos cards |
| stinkyscape-150 | Call to Chaos (Stinky Edition) | Neutral | holds a little of every class's work in one random effect |
| stinkyscape-151 | Call to Chaos (Scape Edition) | Neutral | holds a little of every class's work in one random effect |
| stinkyscape-152 | Sanctum | Occultist | gives your deck and graveyard Flashback |
| stinkyscape-153 | Stimmycheck | Hustler | gains mana with random inflation |
| stinkyscape-154 | Dice of Doom | Neutral | a free roll each turn that any deck can hold |
| stinkyscape-155 | Comet Crash | Engineer | breaks into building Resources when it crumbles |
| stinkyscape-156 | Catalyst Comet | Neutral | simple random card adder |
| stinkyscape-157 | The Gauntlet | Warlord | forces middle lanes to fight only each other |
| stinkyscape-158 | Stratos Swarm | Beastmaster | floods the board with several Units at once |
| stinkyscape-159 | Faction: ETHICS | Neutral | plain card fetch from a fixed list |
| stinkyscape-160 | Faction: Golden Accord | Neutral | plain card fetch from a fixed list |
| stinkyscape-161 | Faction: Pegasus | Neutral | plain card fetch from a fixed list |
| stinkyscape-162 | Faction: Star-Jumper Core | Neutral | plain card fetch from a fixed list |
| stinkyscape-163 | Swear Loyalities | Scholar | tutors a faction card and prunes your deck |
| stinkyscape-164 | The Syndicate | Hustler | trading becomes a coin toss for Radiant or exile |
| stinkyscape-165 | The Trade Union | Neutral | simple card cycling field |
| stinkyscape-166 | Scanning Probe mk1 | Hustler | a long shot at a rare Anomaly, with better odds each time |
| stinkyscape-167 | Scanning Probe mk2 | Hustler | a long shot at a rare Anomaly, with better odds each time |
| stinkyscape-168 | Drone Hanger | Engineer | field that builds a drone every activation |
| stinkyscape-169 | Tiny Asteroid | Engineer | destroyed to gather building Resources |
| stinkyscape-170 | Medium Asteroid | Engineer | destroyed to gather building Resources |
| stinkyscape-171 | Large Asteroid | Engineer | destroyed to gather building Resources |
| stinkyscape-172 | Huge Asteroid | Engineer | destroyed to gather building Resources |
| stinkyscape-173 | Abandoned Spice Tower | Engineer | Death pays out Spice Resources |
| stinkyscape-174 | Aerelret | Trickster | hidden Trap springs on enemy attacks |
| stinkyscape-175 | Frost Module | Neutral | a gun that holds a Unit still, for any ship |
| stinkyscape-176 | Preemptive Strike | Warlord | an early launch, and a war doctrine to go with it |
| stinkyscape-177 | Cloaking Module | Engineer | a module that hides the ship it is built into |
| traininggrounds-001 | Spikey Steven | Neutral | vanilla attacking body |
| traininggrounds-002 | Personal Trainer | Beastmaster | buffs another friendly Human Unit |
| traininggrounds-003 | Group leader | Beastmaster | gives all your other Units more Attack |
| traininggrounds-004 | Boulder Fist Ogre | Neutral | plain big body with Rush |
| traininggrounds-005 | Midlane Menace | Neutral | body that grows if placed midlane |
| traininggrounds-006 | Chosen by the Sun | Cleric | comes with a Divine Shield |
| traininggrounds-007 | Chosen by the Moon | Neutral | plain defensive body |
| traininggrounds-008 | Clobberer | Neutral | vanilla huge body |
| traininggrounds-009 | Ravager | Warlord | grows with each Unit it kills |
| traininggrounds-010 | Fan of Knives | Neutral | plain area damage and a draw |
| traininggrounds-011 | Thwomp | Neutral | plain damage to one Unit |
| traininggrounds-012 | Fortify | Warlord | grants Armor and Taunt to a Unit |
| traininggrounds-013 | Explosive Trap | Trickster | a Trap for an attacking board |
| traininggrounds-014 | Explosive Runes | Neutral | simple damage Trap on a played Unit |
| traininggrounds-015 | In a hurry | Warlord | burst of Rush attackers |
| traininggrounds-016 | Celestial Caller | Warlord | Taunt Armor body with two defenders |
| traininggrounds-017 | Flaming Felinor | Neutral | plain board damage on a body |
| traininggrounds-018 | Knife Juggler | Neutral | simple damage on summon body |
| traininggrounds-019 | Extra Rations | Neutral | plain card draw over three turns |
| traininggrounds-020 | Recruitment Posters | Neutral | plain supply of random cards |
| traininggrounds-021 | Flame Tongue Totem | Beastmaster | strengthens the Units beside it |
| traininggrounds-022 | Right-Hand Felinor | Beastmaster | grows together with its neighbour |
| traininggrounds-023 | Quadrupling Felinors | Beastmaster | fills the board with copies of itself |
| traininggrounds-024 | Goliath Situation | Hustler | makes cheaper hand cards free |
| traininggrounds-025 | Trigor | Occultist | takes three Tributes and returns from its Death bigger |
| traininggrounds-026 | Path of Exile | Occultist | exiles a permanent |
| traininggrounds-027 | Hopeful Jelly Bean | Cleric | makes a permanent Radiant |
| traininggrounds-028 | Occidental | Trickster | takes out a lane the enemy thought was safe |
| traininggrounds-029 | Easterner | Neutral | destroys permanents in one lane |
| traininggrounds-030 | Floodgates | Warlord | huge Armor wall that hardens |
| traininggrounds-031 | Level Up! | Cleric | winners in combat turn Radiant |
| traininggrounds-032 | Selfless Protector | Cleric | gives your Units Divine Shield on death |
| traininggrounds-033 | Guerilla Felinor | Neutral | plain split damage on a body |
| traininggrounds-034 | Dino-size | Neutral | simple stat setting Spell |
| traininggrounds-035 | Corpse Recycler | Occultist | pays off whenever Units die |
| traininggrounds-036 | Training Dummy | Neutral | body that leaves a random card on death |
| traininggrounds-037 | Seance | Scholar | copies a permanent into your hand |
| traininggrounds-038 | Tutorial Master | Cleric | guards you, and leaves a hand of cards behind |
| traininggrounds-039 | Call to Chaos (Training-Grounds Edition) | Neutral | holds a little of every class's work in one random effect |
| traininggrounds-040 | Goetzmann Game Design | Neutral | adds one random card a bit cheaper |
| traininggrounds-041 | Legacy: Speciesist | Neutral | destroys one enemy Unit on entry |
| traininggrounds-042 | Legacy: Stockpile | Cleric | heals your hero and draws |
| traininggrounds-043 | Legacy: Mr. Vanilla | Neutral | vanilla body with no text |
| traininggrounds-044 | Legacy: Duplicating Felinors | Neutral | simple two-body Unit |
| traininggrounds-045 | Legacy: Jlockeed's Weapons | Beastmaster | big Attack buff to all your Units |
| traininggrounds-046 | Legacy: Hit Job | Neutral | generic destroy a Unit |
| traininggrounds-047 | Legacy: Midrange Menace | Cleric | a guard that heals to full every turn |
| traininggrounds-048 | Legacy: Jlockeed Shredder-10 | Engineer | a machine that damages every enemy each turn |
| traininggrounds-049 | Legacy: Reoccurring Dream | Hustler | luck roll that repeats every turn |
| traininggrounds-050 | Legacy: Glowy Jelly Bean | Neutral | simple upgrade Spell |
| traininggrounds-051 | Legacy: Big Felinor | Neutral | board wipe body |
| traininggrounds-052 | Legacy: Snom Bunny Mind Control | Neutral | takes one enemy Unit, and does no more |
| traininggrounds-053 | Legacy: Prejudiced Postdoc | Neutral | simple copy body |
| traininggrounds-054 | Legacy: The Rock | Occultist | a huge body paid for with a Tribute |
| traininggrounds-055 | Legacy: Reminisce | Occultist | retrieves a card from your graveyard |
| traininggrounds-056 | Legacy: Corpse Eater | Beastmaster | grows from friendly deaths |
| traininggrounds-057 | Legacy: Recycling Initiative | Scholar | copies every card you played back to hand |
| traininggrounds-058 | Legacy: True Strike | Neutral | plain damage once then exiled |
| traininggrounds-059 | Legacy: Fig of Life | Cleric | heals a target a lot |
| traininggrounds-060 | Legacy: Rush Token Farm | Beastmaster | summons a token every turn |
| stinkyscapeplus-001 | Starfruit | Cleric | Fruit food that can Lifesteal |
| stinkyscapeplus-002 | Lone Drifter | Beastmaster | grows when your board is full |
| stinkyscapeplus-003 | High Evolutionary | Beastmaster | buffs and multiplies hand buffs |
| stinkyscapeplus-004 | Profe Yates | Trickster | sets a random Trap |
| stinkyscapeplus-005 | Dingleberry Droat | Cleric | fuses Fruit cards into a big one |
| stinkyscapeplus-006 | Wines McCheese | Cleric | food and drink each turn |
| stinkyscapeplus-007 | Blood Bonder | Cleric | can spread damage to protect your Units |
| stinkyscapeplus-008 | Drone Assembler mk3 | Engineer | assembler that keeps building attacking drones |
| stinkyscapeplus-009 | Drone Assembler mk4 | Engineer | assembler that keeps building attacking drones |
| stinkyscapeplus-010 | Drone Assembler mk5 | Engineer | assembler that keeps building attacking drones |
| stinkyscapeplus-011 | Energy Booster | Neutral | simple utility Starship Piece |
| stinkyscapeplus-012 | Shield Booster | Warlord | plating with a shield and Armor |
| stinkyscapeplus-013 | Shield Repairer | Neutral | a shield part that suits any ship |
| stinkyscapeplus-014 | Hull Repairer mk1 | Engineer | repairs itself each turn |
| stinkyscapeplus-015 | Hull Repairer mk2 | Engineer | repairs itself each turn |
| stinkyscapeplus-016 | Servo Surge | Warlord | a servo that gives the ship a second attack |
| stinkyscapeplus-017 | Smoothie | Cleric | blends two random Fruits into one Spell |
| stinkyscapeplus-018 | Large Smoothie | Cleric | blends three random Fruits into one Spell |
| stinkyscapeplus-019 | Normalization Module | Neutral | simple silence utility piece |
| stinkyscapeplus-020 | B-Patch | Hustler | coin flip buffs or nerfs everything |
| stinkyscapeplus-021 | Jlockeed Shredder-12 | Warlord | a war machine that hits every enemy each turn |
| stinkyscapeplus-022 | Cryofluid | Beastmaster | big stat buff to a Unit |
| stinkyscapeplus-023 | GIGA-ify | Beastmaster | grows one of your cards to GIGA |
| stinkyscapeplus-024 | Forced Propagation | Neutral | mass copying Spell |
| stinkyscapeplus-025 | Snom Bunny | Neutral | body with a payoff on death |
| stinkyscapeplus-026 | Jlockeed’s Forever War | Neutral | steady token generator |
| stinkyscapeplus-027 | Gargantuar | Beastmaster | a giant Beast with an Imp on its back |
| stinkyscapeplus-028 | Zombie-Box | Hustler | Nerfs your hand for a free body |
| stinkyscapeplus-029 | Grinder Veteran | Beastmaster | trades a Felinor for two tokens |
| stinkyscapeplus-030 | Yeah I’m a War Hero | Engineer | turns a draw each turn into a Warhero Token Resource |
| stinkyscapeplus-031 | Soul Read | Trickster | peeks at their hand and steals a card |
| stinkyscapeplus-032 | Z-Patch | Hustler | mass buff then nerf chaos |
| stinkyscapeplus-033 | True Conservative | Trickster | changes the opponent's Units |
| stinkyscapeplus-034 | Neoconservative | Neutral | adds one themed card to hand |
| stinkyscapeplus-035 | Scatter | Neutral | repeatable random area damage |
| stinkyscapeplus-036 | Duo | Beastmaster | a small body that attacks twice each turn |
| stinkyscapeplus-037 | Scorch | Warlord | ranged piercing fighter that burns |
| stinkyscapeplus-038 | Arc | Neutral | chaining damage to Units |
| stinkyscapeplus-039 | Mindustrial Cross-over | Engineer | discovers a machine and makes it a Piece |
| stinkyscapeplus-040 | Mender | Cleric | heals and shields your nearby Units |
| stinkyscapeplus-041 | Mend Projector | Cleric | heals all your Units and adds Health |
| stinkyscapeplus-042 | Force Projector | Cleric | nullifies damage to your allies |
| stinkyscapeplus-043 | Segment | Trickster | hidden Trap counters enemy ranged and activations |
| stinkyscapeplus-044 | Blast Compound | Trickster | locks a zone while buffing attack |
| stinkyscapeplus-045 | Surge Alloy | Beastmaster | lets a Unit attack twice each turn |
| stinkyscapeplus-046 | Phase Fabric | Cleric | protects a Unit with immunity and Armor |
| stinkyscapeplus-047 | Plastanium | Cleric | gives Health and Divine Shield |
| stinkyscapeplus-048 | Thorium | Beastmaster | big temporary stat buff |
| stinkyscapeplus-049 | Metaglass | Warlord | grants Ranged and Attack |
| stinkyscapeplus-050 | Graphite | Beastmaster | lets a Unit attack twice each turn |
| stinkyscapeplus-051 | Chains Bind Me | Neutral | control of one Unit, after a wait |
| stinkyscapeplus-052 | Airblast Drill | Engineer | fills your hand with Minerals and Resources |
| stinkyscapeplus-053 | Laser Drill | Engineer | activates for Minerals and Resources |
| stinkyscapeplus-054 | Pneumatic Drill | Engineer | yields a Mineral or Resource each turn |
| stinkyscapeplus-055 | Thorium Reactor | Engineer | reactor field paying mana each turn |
| stinkyscapeplus-056 | Impact Reactor | Engineer | reactor field that powers up over time |
| stinkyscapeplus-057 | Phase Weaver | Neutral | hands out one utility Spell at a time |
| stinkyscapeplus-058 | Phase Conveyer | Engineer | yields Minerals and Resources every turn |
| stinkyscapeplus-059 | Mass Driver | Engineer | delivers Minerals and Resources after a delay |
| stinkyscapeplus-060 | Radi | Warlord | discovers and equips a weapon |
| stinkyscapeplus-061 | Jayaad | Cleric | comes with Shawarma, a feast for both sides |
| stinkyscapeplus-062 | Overdrive Projector | Beastmaster | gives your Units Rush and Windfury |
| stinkyscapeplus-063 | Overdrive Dome | Beastmaster | gives your Units Charge and Windfury |
| stinkyscapeplus-064 | Surge Wall | Warlord | Taunt wall that damages enemies |
| stinkyscapeplus-065 | Thorium Wall | Neutral | plain defensive wall |
| stinkyscapeplus-066 | Plastanium Wall | Neutral | plain defensive wall |
| stinkyscapeplus-067 | Phase Wall | Neutral | plain defensive wall |
| stinkyscapeplus-068 | Shadiris Visions | Scholar | discovers and copies a Spell from deck |
| stinkyscapeplus-069 | Exotic Jelly Bean | Cleric | a sweet that becomes an essence |
| stinkyscapeplus-070 | Spaceberry | Cleric | Fruit that seeds cast on draw cards |
| stinkyscapeplus-071 | Mindustrial Contract | Neutral | plain supply of random cards |
| stinkyscapeplus-072 | Foreshadow | Neutral | huge ranged body that shoots newcomers |
| stinkyscapeplus-073 | Ripple | Trickster | shoots whatever the enemy summons |
| stinkyscapeplus-074 | Galaxia | Neutral | simple buff aura body |
| stinkyscapeplus-075 | J-lease S-Space EX-plorer | Engineer | an explorer who waits for the first launch |
| stinkyscapeplus-076 | Ayys LMAO | Trickster | summons Cloaked disguised tokens |
| stinkyscapeplus-077 | Black Hole | Occultist | swallows permanents from both boards |
| stinkyscapeplus-078 | Slashed Dream Cries in Red | Neutral | splits the board in two for both players |
| stinkyscapeplus-079 | A Glimpse into the Endless Sea | Neutral | delayed instant-win Spell |
| stinkyscapeplus-080 | No Turning Back | Hustler | stakes everything you have on random Starships |
| stinkyscapeplus-081 | Doomsayer | Occultist | exiles your own board for a payoff |
| stinkyscapeplus-082 | Endless Expedition | Hustler | random free-flowing Terminus cards |
| stinkyscapeplus-083 | Offworld Replicant | Beastmaster | a Beast that stacks on another and copies itself |
| stinkyscapeplus-084 | Bogos Binted | Cleric | brings your Units back Radiant |
| stinkyscapeplus-085 | Body Snatch | Trickster | disguises a Unit as a weak Ayy |
| stinkyscapeplus-086 | Astrophage | Occultist | spreads Plague and drains stats |
| stinkyscapeplus-087 | Frontier Flora | Hustler | pays out on the first launch |
| stinkyscapeplus-088 | Colony Watcher | Beastmaster | recruits Units when switching stance |
| stinkyscapeplus-089 | Animosity | Occultist | fires once your exile fills up |
| stinkyscapeplus-090 | Meltdown | Beastmaster | attacks twice each turn and grows each time |
| stinkyscapeplus-091 | Tsunami | Trickster | ranged damage that Freezes |
| stinkyscapeplus-092 | Crystalline Chiton | Neutral | body that gains Jade when damaged |
| stinkyscapeplus-093 | Recessive Replicators | Beastmaster | brings back a dead friendly Unit |
| stinkyscapeplus-094 | PIP | Neutral | conditional removal of a Unit |
| stinkyscapeplus-095 | JC Backed | Neutral | a pile of strong random cards for mana |
| stinkyscapeplus-096 | Open Enrollment | Neutral | refills hand with weak random cards |
| stinkyscapeplus-097 | Selective Enrollment | Neutral | adds random strong cards to hand |
| stinkyscapeplus-098 | Doomed Ship | Neutral | random card pair adder |
| stinkyscapeplus-099 | Big Time Recruits | Neutral | big draw Spell |
| stinkyscapeplus-100 | Plesiosize | Warlord | creates one very big body |
| stinkyscapeplus-101 | A Wee Whelp | Beastmaster | a young Beast that grows from its first kill |
| stinkyscapeplus-102 | Cosmic Bard | Scholar | draws two Units on Combo |
| stinkyscapeplus-103 | Transcend | Hustler | randomly transforms your permanents into costlier ones |
| stinkyscapeplus-104 | Tireless Cultivation | Neutral | small general upgrade utility |
| stinkyscapeplus-105 | Spacersi | Hustler | randomly transforms other Units into costlier ones |
| stinkyscapeplus-106 | Spectre | Beastmaster | attacks twice each turn with a huge GIGA body |
| stinkyscapeplus-107 | Fuse | Warlord | armored ranged attacker with multiplied lane damage |
| stinkyscapeplus-108 | Swarmer | Neutral | a plain body with attack keywords |
| stinkyscapeplus-109 | Lancer | Warlord | armored wall that pierces a line of Units |
| stinkyscapeplus-110 | Dagger | Neutral | cheap small Ranged body |
| stinkyscapeplus-111 | Mace | Neutral | small Ranged body with burning damage |
| stinkyscapeplus-112 | Fortress | Neutral | ranged armored body with Overload |
| stinkyscapeplus-113 | Scepter | Beastmaster | attacks twice each turn on a big body |
| stinkyscapeplus-114 | Reign | Beastmaster | attacks twice each turn on an even bigger body |
| stinkyscapeplus-115 | Flare | Neutral | tiny flying ranged rusher |
| stinkyscapeplus-116 | Horizon | Neutral | cheap flying ranged rusher |
| stinkyscapeplus-117 | Zenith | Neutral | flying ranged burning attacker with Overload |
| stinkyscapeplus-118 | Antumbra | Neutral | large keyword body |
| stinkyscapeplus-119 | Eclipse | Neutral | a big plain body with attack keywords |
| stinkyscapeplus-120 | Crawler | Occultist | Death and Flashback generate a Toxic Toxopid |
| stinkyscapeplus-121 | Toxopid | Warlord | enormous Rush body with leg guards |
| stinkyscapeplus-122 | Quad | Neutral | machine with repeating heal and damage |
| stinkyscapeplus-123 | Oct | Neutral | passive healing and damage prevention body |
| stinkyscapeplus-124 | Sei | Neutral | activated damage on a body |
| stinkyscapeplus-125 | Omura | Neutral | a large body that can shoot one Unit each turn |
| stinkyscapeplus-126 | Vela | Neutral | activated line damage on a stationary body |
| stinkyscapeplus-127 | Corvus | Neutral | huge line damage from a stationary body |
| stinkyscapeplus-128 | Additive Reconstructor | Engineer | Field Spell producing a machine each turn |
| stinkyscapeplus-129 | Multiplicative Reconstructor | Engineer | Field Spell producing a machine each turn |
| stinkyscapeplus-130 | Exponential Reconstructor | Engineer | Field Spell producing big machines each turn |
| stinkyscapeplus-131 | Tetrative Reconstructor | Engineer | Field Spell producing legendary machines each turn |
| stinkyscapeplus-132 | Great Paperclip Theory II | Engineer | builds up a sequence of ever bigger machines |
| stinkyscapeplus-133 | Great Paperclip Theory III | Beastmaster | grows one Unit through five ever bigger bodies |
| stinkyscapeplus-134 | Basket of Crawlers | Beastmaster | supplies small Units for the board |
| stinkyscapeplus-135 | Crawler Swarm | Beastmaster | fills your board with small Units |
| stinkyscapeplus-136 | Crawler Assembly Line | Beastmaster | keeps adding Units to the board |
| stinkyscapeplus-137 | The Perfect Pair | Neutral | adds two cards, bodies for any deck |
| stinkyscapeplus-138 | Delta Definition | Neutral | adds three random cards |
| stinkyscapeplus-139 | Operation Omega | Engineer | adds two legendary war machines |
| stinkyscapeplus-140 | Automa Reintegration Plan | Engineer | discovers a machine and makes it Starship Piece |
| stinkyscapeplus-141 | Stinky 1x Engineer | Occultist | Radiant destroys random permanents |
| stinkyscapeplus-142 | Call to Chaos (Mindustrial-Swarm Edition) | Neutral | holds a little of every class's work in one random effect |
| stinkyscapeplus-143 | Fire Beam mk3 | Warlord | Starship weapon that burns with Cleave |
| stinkyscapeplus-144 | Fire Beam mk4 | Warlord | Starship weapon burning with Cleave |
| stinkyscapeplus-145 | Fire Beam mk5 | Warlord | Starship weapon with heavy Cleave burn |
| stinkyscapeplus-146 | Scourge Mortar mk3 | Warlord | a mortar that poisons its target |
| stinkyscapeplus-147 | Scourge Mortar mk4 | Warlord | a mortar that poisons its target |
| stinkyscapeplus-148 | Scourge Mortar mk5 | Warlord | a mortar that poisons its target |
| stinkyscapeplus-149 | Flaming Rounds | Neutral | a plain Piece that burns |
| stinkyscapeplus-150 | Scorching Rounds | Neutral | simple body with burning piece |
| stinkyscapeplus-151 | Volcanic Rounds | Neutral | body with Cleave and burn |
| stinkyscapeplus-152 | Venomous Rounds | Neutral | ammunition that suits any ship |
| stinkyscapeplus-153 | Noxious Rounds | Neutral | ammunition that suits any ship |
| stinkyscapeplus-154 | Chaos Accelerator | Hustler | casts a random chaos effect at launch |
| stinkyscapeplus-155 | The Far Vagabond | Neutral | one random Starship, for any deck |
| stinkyscapeplus-156 | Horizon Breaker | Neutral | casts one random card as it launches |
| stinkyscapeplus-157 | Phantom Shipyard | Neutral | exiles itself to launch a fused ship, which no one class does |
| stinkyscapeplus-158 | Quick Chaos | Scholar | casts a random Spell on draw |
| stinkyscapeplus-159 | Raven | Warlord | discovers a weapon and equips it |
| stinkyscapeplus-160 | Icarus | Warlord | big Spell immune body that equips weapons |
| stinkyscapeplus-161 | Space Invader | Neutral | one small body that becomes two |
| stinkyscapeplus-162 | Edwin Van’Spacechief | Scholar | grows with every card played before it in a turn |
| stinkyscapeplus-163 | Accelerationist | Hustler | grows with mana saved through discounts |
| stinkyscapeplus-164 | KPIs | Occultist | mass destruction of weaker cards |
| stinkyscapeplus-165 | Shadiris | Scholar | casts Visions Spells twice |
| stinkyscapeplus-166 | Mindustrial Revolution | Neutral | adds one random card every turn |
| felinorsvshumans-001 | NGMI Joe | Neutral | plain big body with a drawback |
| felinorsvshumans-002 | M.O.T.H.E.R | Neutral | body with a discount Cry |
| felinorsvshumans-003 | KY's Pocket Galaxy | Scholar | changes costs across hand and deck |
| felinorsvshumans-004 | KY's Unification Mandate | Beastmaster | sets every Unit you summon to fixed stats |
| felinorsvshumans-005 | Reanimator | Occultist | summons a Unit and triggers its Death |
| felinorsvshumans-006 | Overpaid Intern | Trickster | destroys a hidden card |
| felinorsvshumans-007 | Whimsy! | Cleric | makes a Unit immune and indestructible |
| felinorsvshumans-008 | Joy! | Warlord | grants Cleave, Lifesteal and Pierce |
| felinorsvshumans-009 | Whimsy and Joy! | Warlord | gives a combat keyword Spell |
| felinorsvshumans-010 | Shadow Judge | Trickster | makes a Unit Dormant to disable it |
| felinorsvshumans-011 | Ban Hammer | Warlord | equippable Poisonous weapon |
| felinorsvshumans-012 | Mr. Big | Neutral | vanilla body with Tradable |
| felinorsvshumans-013 | Mr. Small | Neutral | vanilla huge body |
| felinorsvshumans-014 | Direwolf | Neutral | keyword combat body |
| felinorsvshumans-015 | Unstable Magma-Cell | Neutral | plain big cheap body that expires |
| felinorsvshumans-016 | Travertine | Neutral | adds a specific card to hand |
| felinorsvshumans-017 | Jlockeed Shredder-14 | Engineer | a machine that damages every enemy each turn |
| felinorsvshumans-018 | Villa-D Moneybags | Hustler | raises max mana cap and fetches expensive cards |
| felinorsvshumans-019 | Trowel | Engineer | Field Spell producing a wall each activation |
| felinorsvshumans-020 | Bomb | Engineer | Field Spell producing a bomb each activation |
| felinorsvshumans-021 | Scandalous Top Hat | Beastmaster | a small growth that comes back to be given again |
| felinorsvshumans-022 | The Mad Hatter | Neutral | board-wide small buff body |
| felinorsvshumans-023 | Book of Excavation | Engineer | adds random crafting Resources |
| felinorsvshumans-024 | Book of Starflight | Engineer | summons a Starship built from random pieces |
| felinorsvshumans-025 | Book of Jade | Hustler | adds a rock worth a gamble |
| felinorsvshumans-026 | Book of Entropy | Hustler | adds random chaos cards |
| felinorsvshumans-027 | Book of Monstruo | Neutral | adds one random Unit card |
| felinorsvshumans-028 | Book of Design Principles | Neutral | generates two cards |
| felinorsvshumans-029 | Book of Legends | Cleric | generates Radiant cards |
| felinorsvshumans-030 | Big Book | Scholar | casts five random Book Spells |
| felinorsvshumans-031 | Desperate Plea | Cleric | heals your hero for a huge amount |
| felinorsvshumans-032 | Refreshable Shop | Hustler | rerolls your whole hand into random cards |
| felinorsvshumans-033 | Unstoppable Force | Beastmaster | one giant body, which attacks twice each turn when Radiant |
| felinorsvshumans-034 | Half-True Craft a Card | Cleric | blends the cards it Discovers into one, as a Smoothie does Fruit |
| felinorsvshumans-035 | Looksmaxxer | Neutral | body with stat copying |
| felinorsvshumans-036 | Heartrock | Engineer | field that builds ever better Asteroids, each holding Resources |
| felinorsvshumans-037 | Old Grum | Neutral | one big body with a delay |
| felinorsvshumans-038 | Short Term Loan | Hustler | gains mana now with Overload later |
| felinorsvshumans-039 | Whisperer of KY | Scholar | shuffles Cast on draw copies of your Spells |
| felinorsvshumans-040 | Travel Master Drungar | Beastmaster | recruits a Unit from each set |
| felinorsvshumans-041 | Icecream Vendor | Trickster | Freezes or Vanillas a Unit each turn |
| felinorsvshumans-042 | Big Billy | Neutral | odd big body with removal |
| felinorsvshumans-043 | Dragon's Bane | Neutral | plain recurring random damage body |
| felinorsvshumans-044 | Felinor Converter | Neutral | rush body that duplicates |
| felinorsvshumans-045 | Subject 9 | Neutral | Trap draw on a body |
| felinorsvshumans-046 | Manifestor | Trickster | hides which Unit is Fragile from the opponent |
| felinorsvshumans-047 | Blazing Battlemage | Cleric | makes itself Radiant |
| felinorsvshumans-048 | Toxic Timmy | Occultist | poisonous to whatever it fights |
| felinorsvshumans-049 | Candle Master | Neutral | small body summoning another small thing |
| felinorsvshumans-050 | Field Kit | Neutral | activated ping and utility |
| felinorsvshumans-051 | Scavenger's Ingenuity | Beastmaster | fetches a Felinor and grows it |
| felinorsvshumans-052 | Ace Hunter Jay | Beastmaster | buffs all your Units |
| felinorsvshumans-053 | Jay Sharpshooter | Neutral | body with paid ping damage |
| felinorsvshumans-054 | Intrepid Initiate | Cleric | wins a Divine Shield from your first Spell |
| felinorsvshumans-055 | Adorable Infestation | Beastmaster | buffs and adds Felinor tokens |
| felinorsvshumans-056 | Pressure Plate | Trickster | Trap that destroys an enemy Unit on a Spell |
| felinorsvshumans-057 | Otherworldly Hunting | Beastmaster | adds tribal beast support cards |
| felinorsvshumans-058 | Call of the Shaped Felinors | Beastmaster | summons three Felinor Units |
| felinorsvshumans-059 | Voracious Reader | Neutral | body with end of turn draw |
| felinorsvshumans-060 | Toolmaster Luna | Engineer | sets out a whole kit of tools |
| felinorsvshumans-061 | Devolve | Hustler | random transformation of Units |
| felinorsvshumans-062 | Tubbs | Neutral | large body that starts Dormant |
| felinorsvshumans-063 | S-Tier Speciesist | Occultist | destroys all non-Human cards |
| felinorsvshumans-064 | Fiender Artist | Scholar | discovers a Unit |
| felinorsvshumans-065 | Felinor Forager | Cleric | Death gives a Fruit |
| felinorsvshumans-066 | Fuzzyfruit | Cleric | a Fruit Spell summoning a buffed Felinor |
| felinorsvshumans-067 | Big Game Hunter | Trickster | picks off the enemy's biggest attacker |
| felinorsvshumans-068 | Closeted Commentator | Trickster | lures all enemy Units with Allure |
| felinorsvshumans-069 | Cosplayer | Beastmaster | grows with each tribe ally on field |
| felinorsvshumans-070 | Felinor Commander | Neutral | fills the board and buffs it |
| felinorsvshumans-071 | Felinor Reanimator | Occultist | summons Felinors from your graveyard every turn |
| felinorsvshumans-072 | Otherworldly Naturalism | Beastmaster | nature package buffing your board |
| felinorsvshumans-073 | Bloodforged Crusader | Neutral | an all-Human deck's payoff, whatever its Humans do |
| felinorsvshumans-074 | Yile, Acceleration Supremacist | Trickster | brings the Aesthetist whose Felinors Allure every turn |
| felinorsvshumans-075 | Illinois Jones | Trickster | raids the enemy's Field Spell for cards |
| felinorsvshumans-076 | Desecrator | Occultist | exiles your graveyard to grow |
| felinorsvshumans-077 | Anaphylaxis | Occultist | a death that can be cast again from the graveyard |
| felinorsvshumans-078 | Human Harbinger | Beastmaster | buffs your other Humans |
| felinorsvshumans-079 | Post Human Aesthetist | Trickster | grants a Unit that lures or steals enemies |
| felinorsvshumans-080 | Support Chinook | Neutral | flying body with draw and summon |
| felinorsvshumans-081 | Old-Timer Catboy | Neutral | body that picks a keyword |
| felinorsvshumans-082 | The Last Meow | Occultist | exiles hand and board, loses on last death |
| felinorsvshumans-083 | Maomao | Occultist | applies Toxic with its damage |
| felinorsvshumans-084 | 𓃠 | Neutral | plain sticky Taunt body |
| felinorsvshumans-085 | Living Fire Potion | Neutral | one-shot area damage |
| felinorsvshumans-086 | Living Poison Potion | Occultist | tributes itself for Toxic on all enemies |
| felinorsvshumans-087 | Baku's Bingeing | Occultist | exiles even cost cards for power |
| felinorsvshumans-088 | Cattail | Neutral | plain keyword body |
| felinorsvshumans-089 | GIGA Felinor | Neutral | vanilla big GIGA body |
| felinorsvshumans-090 | Lone Defender | Cleric | alone, it is shielded and heals you |
| felinorsvshumans-091 | KY's Log Exp of the FFT | Scholar | KY's formula turns mana into damage |
| felinorsvshumans-092 | KY's Patented Log 2 Utility | Scholar | knowledge trick rewriting every card's numbers |
| felinorsvshumans-093 | Twin Tyrant | Neutral | big body with two random damage hits |
| felinorsvshumans-094 | Bad Luck Felinor | Neutral | Taunt body with Death effect |
| felinorsvshumans-095 | Platebreaker | Warlord | gives all your cards Pierce |
| felinorsvshumans-096 | Magic Inclined Felinor | Scholar | Spell Damage and adds cheap Spells |
| felinorsvshumans-097 | Paltry Felinor | Occultist | its Death leaves a Unit behind |
| felinorsvshumans-098 | Yarma | Occultist | Death sends a stronger Prime into the deck |
| felinorsvshumans-099 | Jlorewalker Cho | Scholar | copies every Spell into your deck |
| felinorsvshumans-100 | Call to Chaos (Felinors vs. Humans Edition) | Neutral | holds a little of every class's work in one random effect |
| felinorsvshumans-101 | Dangerous Variant | Neutral | body that keeps transforming itself |
| felinorsvshumans-102 | Diving Gryphon | Neutral | small Rush body drawing a card |
| felinorsvshumans-103 | Frantic Forager | Scholar | adds a random Spell to hand |
| felinorsvshumans-104 | Dark Skies | Scholar | Spell Damage scaling with hand size and Combo |
| felinorsvshumans-105 | Maddened Felinor | Neutral | big body with mass attack |
| felinorsvshumans-106 | Rock Addict | Hustler | generates rocks tied to luck |
| felinorsvshumans-107 | KY, Himself | Trickster | swaps hands with the opponent |
| felinorsvshumans-108 | Rush Token Boss | Beastmaster | summons Rush Tokens every turn |
| felinorsvshumans-109 | Keymaster Kalabaster | Trickster | copies the opponent's drawn cards cheaply |
| felinorsvshumans-110 | Lord Jakrov | Occultist | makes Units Fragile and casts Whirlwind |
| felinorsvshumans-111 | Vicious Fledgeling | Beastmaster | a young Beast that grows with each bite |
| felinorsvshumans-112 | Jilliax Deluxe | Warlord | equips chosen modules into itself |
| felinorsvshumans-113 | Ball Knower | Neutral | Unit discover with a small bonus |
| felinorsvshumans-114 | Kethspiracy | Engineer | turns your cards into Starship Pieces |
| felinorsvshumans-115 | Chaos Vending Machine | Hustler | pay mana to cast random chaos |
| felinorsvshumans-116 | Plagiarized: Spark Plug | Hustler | gains mana when it attacks |
| felinorsvshumans-117 | Plagiarized: Backdoor | Trickster | steals cards from hand when opponent casts Spells |
| felinorsvshumans-118 | Plagiarized: Benchmark Run | Neutral | simple single Unit stat buff |
| felinorsvshumans-119 | Plagiarized: Scrap Prototype | Engineer | a prototype rebuilt better each time it breaks |
| felinorsvshumans-120 | Plagiarized: Crash Test Dummy | Neutral | plain defensive body with Death damage |
| felinorsvshumans-121 | Plagiarized: Compute Shard | Hustler | discounts your most expensive card each turn |
| felinorsvshumans-122 | Plagiarized: Data Point | Scholar | discovers cards from the opposing deck |
| felinorsvshumans-123 | Plagiarized: Doppelganger Protocol | Scholar | copies an enemy Unit |
| felinorsvshumans-124 | Plagiarized: False Positive | Trickster | Trap cancels an attack and Freezes attacker |
| felinorsvshumans-125 | Plagiarized: Fingerprinter | Scholar | copies a Spell into your hand |
| felinorsvshumans-126 | Plagiarized: Generated Filler | Neutral | simple temporary card generation |
| felinorsvshumans-127 | Plagiarized: Glitch Specter | Neutral | fragile attacker with keywords |
| felinorsvshumans-128 | Plagiarized: Moore's Law | Hustler | discounts the Units in hand |
| felinorsvshumans-129 | Plagiarized: Overflow Error | Neutral | reactive punishment with plain damage |
| felinorsvshumans-130 | Plagiarized: Packet Sniffer | Trickster | looks at and Nerfs opponent's hand |
| felinorsvshumans-131 | Plagiarized: Pattern Recognition | Scholar | looks through a deck and copies cards |
| felinorsvshumans-132 | Plagiarized: Pit Crew | Hustler | discounts your next Unit this turn |
| felinorsvshumans-133 | Plagiarized: Redundant Copy | Neutral | simple death insurance |
| felinorsvshumans-134 | Plagiarized: Second Draft | Neutral | plain hand refresh |
| felinorsvshumans-135 | Plagiarized: Seedling Mind | Beastmaster | grows every turn |
| felinorsvshumans-136 | Plagiarized: Swarm Shield | Beastmaster | summons three Workers when attacked |
| felinorsvshumans-137 | Plagiarized: Compute Cluster | Engineer | a Field Spell that builds your Units up every turn |
| felinorsvshumans-138 | Plagiarized: Burning Ambition | Occultist | pays Health every turn for power |
| felinorsvshumans-139 | Plagiarized: Callback | Neutral | ordinary body with Death effect |
| felinorsvshumans-140 | Plagiarized: Cluster Drone | Neutral | body with area damage on Death |
| felinorsvshumans-141 | Plagiarized: Copycat Drone | Scholar | copies the other player's last Unit |
| felinorsvshumans-142 | Plagiarized: Core Dump | Trickster | hidden trap that saves a copy of a dying Unit |
| felinorsvshumans-143 | Plagiarized: Deepfake | Scholar | copies an enemy Unit |
| felinorsvshumans-144 | Plagiarized: Doomsday Clock | Engineer | a clock that counts down to one blow |
| felinorsvshumans-145 | Plagiarized: Evolutionary Loop | Occultist | a friend's death makes it stronger and Reborn |
| felinorsvshumans-146 | Plagiarized: Emergent Behavior | Beastmaster | grows a Unit by the turns gone by |
| felinorsvshumans-147 | Plagiarized: Ground Truth | Trickster | keeps opponent's hand revealed and taxes it |
| felinorsvshumans-148 | Plagiarized: Honeypot Protocol | Trickster | Trap redirects an attack to a decoy |
| felinorsvshumans-149 | Plagiarized: Inevitable | Engineer | Field Spell that ramps over time |
| felinorsvshumans-150 | Plagiarized: Merge Conflict | Engineer | fuses two of your Units |
| felinorsvshumans-151 | Plagiarized: Logic Bomb | Neutral | timed board clear any deck could use |
| felinorsvshumans-152 | Plagiarized: Mana Leech | Neutral | plain resource swing any deck could use |
| felinorsvshumans-153 | Plagiarized: Overclocked Core | Scholar | makes your Spells cheaper |
| felinorsvshumans-154 | Plagiarized: Patch Tuesday Exploit | Trickster | Nerfs the opponent's whole hand |
| felinorsvshumans-155 | Plagiarized: Patient Machine | Engineer | a machine that takes time to start |
| felinorsvshumans-156 | Plagiarized: Prompt Engineer | Engineer | makes everything you Create cheaper |
| felinorsvshumans-157 | Plagiarized: Prompt Injection | Hustler | makes targets random |
| felinorsvshumans-158 | Plagiarized: Quickgen Turret | Neutral | body with random ping damage |
| felinorsvshumans-159 | Plagiarized: Ransomware | Trickster | Trap Freezes Unit and taxes mana |
| felinorsvshumans-160 | Plagiarized: Rate Limiter | Engineer | a limiter on how many Units may attack |
| felinorsvshumans-161 | Plagiarized: Replica Hatchery | Engineer | Field Spell producing every turn |
| felinorsvshumans-162 | Plagiarized: Revenant Process | Occultist | Reborn, and stronger for dying |
| felinorsvshumans-163 | Plagiarized: Scrape the Graveyard | Occultist | takes cards from the opposing graveyard |
| felinorsvshumans-164 | Plagiarized: Shadow Library | Scholar | copies opponent's played cards each turn |
| felinorsvshumans-165 | Plagiarized: Synthetic Data | Neutral | one-turn card burst |
| felinorsvshumans-166 | Plagiarized: Thought Accelerator | Engineer | starts up your Dormant machines at once |
| felinorsvshumans-167 | Plagiarized: Thermal Throttler | Occultist | rewards missing Health with power |
| felinorsvshumans-168 | Plagiarized: Undo | Neutral | simple single target bounce |
| felinorsvshumans-169 | Plagiarized: DDoS | Trickster | Freezes the enemy's Units |
| felinorsvshumans-170 | Plagiarized: Checkpoint Daemon | Cleric | restores your hero's Health to an earlier mark |
| felinorsvshumans-171 | Plagiarized: Deep Crawler | Trickster | mines the opposing deck |
| felinorsvshumans-172 | Plagiarized: Exponent | Neutral | shielded growing threat |
| felinorsvshumans-173 | Plagiarized: Ego Death | Trickster | swaps hands with the opponent |
| felinorsvshumans-174 | Plagiarized: Mirror Firewall | Neutral | plain Taunt body that answers an attack |
| felinorsvshumans-175 | Plagiarized: Ouroboros Engine | Occultist | shuffles your graveyard back into the deck |
| felinorsvshumans-176 | Plagiarized: Privilege Escalation | Neutral | simple single theft effect |
| felinorsvshumans-177 | Plagiarized: Overparameterized | Neutral | plain big body |
| felinorsvshumans-178 | Plagiarized: Phantom Army | Beastmaster | fills the board with tokens |
| felinorsvshumans-179 | Plagiarized: Rerun | Scholar | recasts your past Spells |
| felinorsvshumans-180 | Plagiarized: Rollback Point | Occultist | brings back Units that died |
| felinorsvshumans-181 | Plagiarized: Social Engineer | Trickster | swaps control to take an enemy Unit |
| felinorsvshumans-182 | Plagiarized: Takeoff | Beastmaster | doubles a Unit's size |
| felinorsvshumans-183 | Plagiarized: Zero Trust | Neutral | plain defensive aura effect |
| felinorsvshumans-184 | Plagiarized: Assault Mainframe | Engineer | a mainframe that runs every Unit you have Created |
| felinorsvshumans-185 | Plagiarized: Bastion.exe | Cleric | makes your hero immune to damage |
| felinorsvshumans-186 | Plagiarized: Clone Vat | Beastmaster | summons a copy every turn |
| felinorsvshumans-187 | Plagiarized: Dream Within a Dream | Beastmaster | fills your board with copies |
| felinorsvshumans-188 | Plagiarized: Eternal Return | Scholar | shuffles played cards back and draws |
| felinorsvshumans-189 | Plagiarized: Emergent Mind | Neutral | plain growing body |
| felinorsvshumans-190 | Plagiarized: Gestalt | Neutral | combine effect on a body |
| felinorsvshumans-191 | Plagiarized: Everything You've Ever Played | Scholar | copies the Units the other player has played |
| felinorsvshumans-192 | Plagiarized: Loopback, Who Returns | Occultist | Reborn again and again, each time stronger |
| felinorsvshumans-193 | Plagiarized: Matrioshka Brain | Neutral | plain huge body |
| felinorsvshumans-194 | Plagiarized: Model Collapse | Trickster | Nerfs enemy Units and hand every turn |
| felinorsvshumans-195 | Plagiarized: Phoenix Protocol | Cleric | gives your Units Reborn and Divine Shield |
| felinorsvshumans-196 | Plagiarized: Singularity | Cleric | wins if you keep one Unit alive long enough |
| felinorsvshumans-197 | Plagiarized: The Long Game | Neutral | delayed body with board wipe |
| stinkyscapeplusplus-001 | Starpiece Assembler mk3 | Hustler | a gun that fires whichever Piece comes up |
| stinkyscapeplusplus-002 | Starpiece Assembler mk4 | Hustler | a gun that fires whichever Piece comes up |
| stinkyscapeplusplus-003 | Starpiece Assembler mk5 | Hustler | a gun that fires whichever Piece comes up, with luck |
| stinkyscapeplusplus-004 | Axnit Launcher | Engineer | weapon Piece that fires Axnit Resources |
| stinkyscapeplusplus-005 | Mineral Launcher | Engineer | fires the minerals your machines run on |
| stinkyscapeplusplus-006 | Spacemine Launcher | Neutral | shoots one Unit each turn |
| stinkyscapeplusplus-007 | Moonmelon | Cleric | Fruit that hands you random cards |
| stinkyscapeplusplus-008 | Catalyst Conference | Neutral | big random summon |
| stinkyscapeplusplus-009 | Circle Back Next Q | Trickster | puts the whole board to sleep |
| stinkyscapeplusplus-010 | Wax Rager | Occultist | its Death brings it straight back |
| stinkyscapeplusplus-011 | Snomflake | Neutral | plain big fragile body |
| stinkyscapeplusplus-012 | Psy Op | Neutral | delayed mass removal any deck could use |
| stinkyscapeplusplus-013 | Precision Miner mk4 | Engineer | Starship Piece that discovers Resources |
| stinkyscapeplusplus-014 | Precision Miner mk5 | Engineer | Starship Piece that discovers two Resources |
| stinkyscapeplusplus-015 | Strip Miner mk4 | Engineer | Starship Piece that gains random Resources |
| stinkyscapeplusplus-016 | Strip Miner mk5 | Engineer | Starship Piece that gains many Resources |
| stinkyscapeplusplus-017 | Ice Miner mk4 | Engineer | Starship Piece mining Water Resources |
| stinkyscapeplusplus-018 | Ice Miner mk5 | Engineer | Starship Piece mining Water Resources |
| stinkyscapeplusplus-019 | Icy Heart | Trickster | Freezes Units and lures frozen enemies |
| stinkyscapeplusplus-020 | Zubron | Engineer | makes a Spice Resource every turn |
| stinkyscapeplusplus-021 | Hydrax | Engineer | makes several Spice Resources every turn |
| stinkyscapeplusplus-022 | Research Station | Hustler | keeps handing out long shots at a rare Anomaly |
| stinkyscapeplusplus-023 | Probe Swarm | Hustler | takes many long shots at a rare Anomaly at once |
| stinkyscapeplusplus-024 | Jelly Bean Jar | Cleric | casts a helpful Jelly Bean each turn |
| stinkyscapeplusplus-025 | Jelly Bean Crumb | Cleric | makes a cheap card Radiant |
| stinkyscapeplusplus-026 | Infiltrator | Trickster | hides among the Field Spells and attacks from there |
| stinkyscapeplusplus-027 | Padding | Neutral | plain vanilla body |
| stinkyscapeplusplus-028 | More Padding | Neutral | plain vanilla body |
| stinkyscapeplusplus-029 | Even More Padding | Neutral | plain vanilla body |
| stinkyscapeplusplus-030 | Evenner More Padding | Neutral | plain vanilla body |
| stinkyscapeplusplus-031 | Evennist More Padding | Neutral | plain vanilla body |
| stinkyscapeplusplus-032 | Reality Stabilizer | Neutral | plain defensive Piece |
| stinkyscapeplusplus-033 | Navigation Unit | Neutral | a quick part that suits any ship |
| stinkyscapeplusplus-034 | Anchor | Warlord | huge Armored body that cannot attack |
| stinkyscapeplusplus-035 | Broadside-Ready | Warlord | First Strike Trample big attacker |
| stinkyscapeplusplus-036 | Starport | Warlord | Piece that builds a Radi with a weapon Equipped each turn |
| stinkyscapeplusplus-037 | Splicing Matrix | Engineer | copies the launched Starship |
| stinkyscapeplusplus-038 | Chancemaker | Hustler | rolls a die to grow the ship |
| stinkyscapeplusplus-039 | Coda Aeterna | Occultist | exiles your backrow and wins on Death |
| stinkyscapeplusplus-040 | Mencion Stronghold | Cleric | grants Units rotating protective stances |
| stinkyscapeplusplus-041 | Coercive Compute Build Out | Engineer | builds a GIGA Datacenter machine |
| stinkyscapeplusplus-042 | 5 Year Plan | Cleric | welfare, food and Fruit over five years |
| stinkyscapeplusplus-043 | CN C35 Fighter | Neutral | plain evasive attacker |
| vainglorious-001 | Cataclysm Black | Occultist | destroys all Units and discards your hand |
| vainglorious-002 | Evil Engine | Occultist | pays off when discarded |
| vainglorious-003 | 3-Mans Truther | Occultist | big body that casts when discarded |
| vainglorious-004 | Mobile Losers | Hustler | five gamblers, the middle one flipping for a reward |
| vainglorious-005 | Oakheart | Cleric | raises your hero's maximum Health |
| vainglorious-006 | Reflex Block | Cleric | shields Units and hero |
| vainglorious-007 | Metal Jacket | Cleric | protects your hero and Units from damage |
| vainglorious-008 | Aegis | Cleric | protects Units and hero from Spells |
| vainglorious-009 | Slumbering Husk | Cleric | caps damage taken from one hit |
| vainglorious-010 | Lifespring | Cleric | heals undamaged hero and Units each turn |
| vainglorious-011 | Fountain of Renewal | Cleric | heals hero and Units repeatedly |
| vainglorious-012 | Atlas Pauldron | Warlord | grants Armor to hero and Units |
| vainglorious-013 | Ishtar | Beastmaster | summons four Living Blades |
| vainglorious-014 | Teleport Beans | Trickster | whisks a Unit back to hand |
| vainglorious-015 | Sprint Boots | Neutral | simple utility item |
| vainglorious-016 | Lance | Trickster | lured out by opposing items |
| vainglorious-017 | Krul | Beastmaster | grows Attack each time it attacks |
| vainglorious-018 | Celeste | Neutral | body with repeatable effect |
| vainglorious-019 | Minion's Foot | Warlord | grants Crit to your cards' attacks |
| vainglorious-020 | Book of Eulogies | Cleric | heals your hero on attacks |
| vainglorious-021 | Blazing Salvo | Beastmaster | grants a Unit attack keywords |
| vainglorious-022 | Sorrow Blade | Warlord | weapon that animates or equips with First Strike |
| vainglorious-023 | Bonesaw | Warlord | weapon that grows with each attack |
| vainglorious-024 | Breaking Point | Warlord | Frenzy and growth from attacking |
| vainglorious-025 | Tornado Trigger | Warlord | forces extra attacks with Crit |
| vainglorious-026 | Tyrant's Monocle | Warlord | gives your Units high Crit |
| vainglorious-027 | Lucky Strike | Warlord | gives your Units Crit |
| vainglorious-028 | Tension Bow | Warlord | makes your first attack crit |
| vainglorious-029 | Serpent Mask | Cleric | your Units heal you as they fight, and a card turns Radiant |
| vainglorious-030 | Thieves Gloves | Hustler | swaps neighbors for random Items |
| vainglorious-031 | VG Flare | Neutral | utility Spell that draws |
| vainglorious-032 | Halcyon Potion | Neutral | plain healing, Armor and a draw |
| vainglorious-033 | Glaive | Warlord | Cleave Rush attacker with Crit |
| vainglorious-034 | Taka | Occultist | kills each Unit it strikes, with Poisonous |
| vainglorious-035 | Grumpjaw | Neutral | fairly big plain body |
| vainglorious-036 | Tanyay | Trickster | gives opponent an Allured Unit to exploit |
| vainglorious-037 | Ardan | Neutral | big body with self protection |
| vainglorious-038 | Miho | Trickster | steals cards and Allures enemy Units |
| vainglorious-039 | Coldlight Joracle | Scholar | a murloc that lets everyone draw |
| vainglorious-040 | Alpha | Occultist | Tributes itself and resummons after Death |
| vainglorious-041 | Flare Gun | Neutral | reusable utility item |
| vainglorious-042 | Storm Crown | Warlord | powers up your first attack each turn |
| vainglorious-043 | Shiversteel | Warlord | grants Armor to attacking Units |
| vainglorious-044 | Catherine | Beastmaster | a huge fighter whose powers grow it |
| vainglorious-045 | Twilight Drake | Neutral | plain stat body |
| vainglorious-046 | Midnight Drake | Neutral | plain stat body |
| vainglorious-047 | Sunrise Drake | Neutral | plain stat body |
| vainglorious-048 | Midday Drake | Neutral | plain stat body |
| vainglorious-049 | Drake Breeder | Beastmaster | breeds fused Drakes every turn |
| vainglorious-050 | Conjure Drakes | Beastmaster | supplies two free Drakes |
| vainglorious-051 | GIGA Drake | Neutral | big stat gaining body |
| vainglorious-052 | Koshka | Neutral | small body that fetches an item |
| vainglorious-053 | Crystal Bit | Scholar | gives Spell Damage and pings |
| vainglorious-054 | Viola | Scholar | builds Spell Damage through Spells and Notes |
| vainglorious-055 | Shatterglass | Scholar | large Spell Damage boost with pings |
| vainglorious-056 | Healing Flask | Cleric | repeatedly casts a healing book |
| vainglorious-057 | Eclipse Prism | Scholar | gives Spell Damage and pings |
| vainglorious-058 | Heavy Prism | Scholar | gives Spell Damage and pings |
| vainglorious-059 | Frostburn | Scholar | Spell Damage that taxes opponent's cards |
| vainglorious-060 | Broken Myth | Scholar | Spell Damage field that improves its own destruction |
| vainglorious-061 | Churnwalker | Neutral | spreads damage on both boards, for any deck |
| vainglorious-062 | Alternating Current | Scholar | Spell Damage and turns Units into a Spell |
| vainglorious-063 | Kestrel | Trickster | slips out of reach, then shoots a whole lane |
| vainglorious-064 | Void Battery | Scholar | repeatedly discovers damaging Spells |
| vainglorious-065 | Clockwork | Scholar | Spell Damage that discounts cards in hand |
| vainglorious-066 | Baron | Warlord | ranged cleaving attacker with delayed damage |
| vainglorious-067 | Vox | Beastmaster | attacks twice each turn, its damage leaping between Units |
| vainglorious-068 | Angry Alex | Warlord | rushing attacker with critical hits |
| vainglorious-069 | Yates | Beastmaster | a champion who can take on a whole pack of Units in one turn |
| vainglorious-070 | Windmill | Engineer | field that pays off each activation |
| vainglorious-071 | Mr. Wide | Neutral | plain big body with one keyword |
| vainglorious-072 | Ringo | Warlord | ranged attacker striking many times with crits |
| vainglorious-073 | Baptiste | Scholar | Spell Damage that casts potions |
| vainglorious-074 | Unstable Potion | Cleric | a potion with a surprise in it |
| vainglorious-075 | Stable Potion | Cleric | a potion with one known effect |
| vainglorious-076 | Potion Launcher | Neutral | activates a random-effect damage potion |
| vainglorious-077 | Potion of Madness | Trickster | temporarily steals an enemy Unit |
| vainglorious-078 | Otherworldly Potions | Cleric | gives potions including healing |
| vainglorious-079 | Arch Astrologist | Neutral | plain body that generates a card |
| vainglorious-080 | Yile, Mechanical Anomaly | Neutral | a small body that hands out a card and comes back as a Prime |
| vainglorious-081 | The Mimicked Otherworld | Neutral | generates one random powerful card |
| vainglorious-082 | DC Glitch | Cleric | may make your hero immune |
| vainglorious-083 | Make-a-Wish Felinor | Scholar | adds the ideal card every turn |
| vainglorious-084 | SAW | Beastmaster | trades range for speed and keeps striking |
| vainglorious-085 | TmackTrogg | Beastmaster | a Trogg that grows when the enemy casts |
| vainglorious-086 | TmackTroggasaur | Beastmaster | summons more copies and grows |
| vainglorious-087 | Big Grab Bag | Engineer | gives Items and a Reforger for fusing |
| vainglorious-088 | Small Grab Bag | Engineer | gives Items and a Reforger for fusing |
| vainglorious-089 | Eternal Forge | Engineer | field that yields a fusing tool repeatedly |
| vainglorious-090 | Armed and Dangerous | Neutral | random Items onto the board |
| vainglorious-091 | Coronation | Beastmaster | calls a hero and its follower to your side |
| vainglorious-092 | Weapon Infusion | Warlord | buffs attack with First Strike and crits |
| vainglorious-093 | Crystal Infusion | Scholar | Spell Damage that copies damaging Spells |
| vainglorious-094 | Phinn | Neutral | plain big defensive body |
| vainglorious-095 | Craft an Item | Neutral | generic card creation |
| vainglorious-096 | Hero's Journey | Beastmaster | calls one Disciple after another to your side |
| vainglorious-097 | Apex Predator Dario | Warlord | evasive ranged piercing attacker |
| vainglorious-098 | ICE | Hustler | opens a random pack and summons contents |
| vainglorious-099 | Glory | Hustler | random Items, with discounts on the rest |
| vainglorious-100 | Street Magician | Scholar | combo adds a free cheap Item |
| vainglorious-101 | VG Item Shop | Hustler | spend gold shopping for Items |
| vainglorious-102 | Jamazon Jrime | Neutral | recurring card generation |
| vainglorious-103 | Crystal Hoarder | Scholar | grows with Spell Damage and fetches crystals |
| vainglorious-104 | Spell Casting Initiate | Scholar | grants permanent Spell Damage and related cards |
| vainglorious-105 | High Rolling Initiate | Hustler | grants permanent luck and luck cards |
| vainglorious-106 | Lyra | Beastmaster | a Flying Unit whose powers let it attack twice or move |
| vainglorious-107 | Professor's Pet | Scholar | shuffles helpful Books that cast on draw |
| vainglorious-108 | War Treads | Warlord | Units gain Rush and Immune to fight |
| vainglorious-109 | Super Evil GIGAcorp | Neutral | a huge body that summons random Units |
| vainglorious-110 | Baron's Power Play | Scholar | a Spell that burns every Unit |
| vainglorious-111 | Jacobi Trash Plebian | Neutral | one effect on all Units |
| vainglorious-112 | Level Juice | Cleric | a drink that betters a Unit |
| vainglorious-113 | Pound Packer | Neutral | plain big body with an upkeep effect |
| vainglorious-114 | Scout Trap | Neutral | reveals a card and damages it |
| vainglorious-115 | Scout Mine | Trickster | reveals a card then bounces backrow |
| vainglorious-116 | Contraption | Engineer | fuses Spells into Traps each use |
| vainglorious-117 | Aftershock | Scholar | Spell Damage from attacks feeding random blasts |
| vainglorious-118 | Eve of Harvest | Scholar | Spell Damage and Lifesteal Spells |
| vainglorious-119 | Soulfire | Occultist | stronger when cast from the graveyard |
| vainglorious-120 | Rivershop | Hustler | opens a shop with credit income |
| vainglorious-121 | Cull | Hustler | earns Credits toward a big payout |
| vainglorious-122 | Questing Adventurer | Hustler | sets out on whatever quest comes up |
| vainglorious-123 | Commander of the Guard | Beastmaster | summons guard tokens beside it |
| vainglorious-124 | Songbird | Scholar | brings Viola and the Notes that Spell Damage improves |
| vainglorious-125 | Blackfeather | Trickster | evasive attacker that Allures its targets |
| vainglorious-126 | Entrench | Trickster | locks your front row while dropping defenses |
| vainglorious-127 | Silvernail | Trickster | tripwire locks zones the opponent uses |
| vainglorious-128 | Ultimate Bravery | Neutral | adds five free Items |
| vainglorious-129 | 5v5 ARAM | Hustler | summons random Units, and is Unlucky about it |
| vainglorious-130 | 3v3 ARAM | Hustler | summons random Units, and is Unlucky about it |
| vainglorious-131 | Brazen Billy | Warlord | aura gives crits and adds power items |
| vainglorious-132 | Turret | Warlord | an armored gun at range |
| vainglorious-133 | Disenchant Button | Hustler | turns cards into Credits by rarity |
| vainglorious-134 | Travel Boots | Neutral | simple item granting Rush |
| vainglorious-135 | Journey Boots | Beastmaster | gives your Units Rush, Windfury or Frenzy |
| vainglorious-136 | Shoe Seller | Neutral | small Rush body adding a Boots card |
| vainglorious-137 | Small Shopper | Hustler | buys a random Item on credit |
| vainglorious-138 | Big Haul | Hustler | a haul of free goods that do not keep |
| vainglorious-139 | Consumable Subscription | Cleric | a potion or snack every turn |
| vainglorious-140 | Scrappy Inventor | Engineer | deploys a random utility machine permanent |
| vainglorious-141 | Gold Treant | Hustler | Death hands out Credits |
| vainglorious-142 | Healing Treant | Neutral | small Rush body |
| vainglorious-143 | Crystal Treant | Scholar | Death leaves a Spell Damage Crystal Infusion |
| vainglorious-144 | Weapon Treant | Warlord | Death leaves a Weapon Infusion of Attack and Crit |
| vainglorious-145 | Book of Treants | Neutral | adds a random Treant card |
| vainglorious-146 | Living Forest | Trickster | clogs the opponent's board with their own Treants |
| vainglorious-147 | Treant Summoning | Beastmaster | fills the board with living trees |
| vainglorious-148 | Gold Miner | Hustler | mines Credits paid out on death |
| vainglorious-149 | The Kraken | Beastmaster | a sea Beast that lashes out every turn |
| vainglorious-150 | Munion Seed | Beastmaster | Unit that keeps growing each turn |
| vainglorious-151 | Skaarf | Beastmaster | a flying Beast that spits goo |
| vainglorious-152 | Lorelai | Trickster | bounces Units repeatedly |
| vainglorious-153 | Rona | Warlord | frenzy first striker that wrecks zones |
| vainglorious-154 | Petal | Beastmaster | adds growing seeds that feed the board |
| vainglorious-155 | Common Trace | Hustler | transforms into a random card each turn |
| vainglorious-156 | Rare Trace | Hustler | transforms into a random card each turn |
| vainglorious-157 | Epic Trace | Hustler | transforms into a random card each turn |
| vainglorious-158 | Legendary Trace | Hustler | transforms into a random card each turn |
| vainglorious-159 | Mythic Trace | Hustler | transforms into a random card each turn |
| vainglorious-160 | Pair of Traces | Hustler | adds two shifting random cards |
| vainglorious-161 | Ocean Tracenami | Neutral | body that swaps your hand |
| vainglorious-162 | Joule | Trickster | jumps between lanes, even Locked ones |
| vainglorious-163 | Roll Lock: Top | Neutral | generic Unit package |
| vainglorious-164 | Roll Lock: Jungle | Neutral | generic Unit package |
| vainglorious-165 | Roll Lock: Mid | Hustler | runs the coin flips of both Mid Losers |
| vainglorious-166 | Roll Lock: Support | Neutral | generic Unit package |
| vainglorious-167 | Roll Lock: Bot | Neutral | generic Unit package |
| vainglorious-168 | Roll Queue Enabled | Beastmaster | fills all five lanes with Units |
| vainglorious-169 | Meta Plays | Neutral | plain double summon |
| vainglorious-170 | Gachaholics Anonymous | Hustler | repeatedly hands out luck cards and Lucky |
| vainglorious-171 | Swear Roll | Scholar | tutors a group and reshapes your deck |
| vainglorious-172 | Crystal Miner | Engineer | opens market and grants random Resources |
| vainglorious-173 | One Trick | Neutral | adds one random Radiant Unit |
| vainglorious-174 | Two Trick | Neutral | adds two random Radiant Units |
| vainglorious-176 | Release a Beast | Neutral | removal by summoning an attacker |
| vainglorious-177 | Malene | Neutral | recastable Unit with several chosen powers |
| vainglorious-178 | Manor Attendant | Neutral | small body that fetches and discounts a card |
| vainglorious-179 | Miho Main | Warlord | arms your cards with Crit through a Minion's Foot |
| vainglorious-180 | Minion Miner | Neutral | body supporting its summoned Minions |
| vainglorious-181 | Minion Trickle | Beastmaster | summons two Minion Units |
| vainglorious-182 | Minion Wave | Beastmaster | summons a wave of Minions |
| vainglorious-183 | Minion Cave | Beastmaster | field that keeps summoning Minions |
| vainglorious-184 | Minion Tower | Beastmaster | summons a stack of Minions |
| vainglorious-185 | Armory | Cleric | keeps heroes and itself safe |
| vainglorious-186 | Vain Protections | Neutral | plain triple summon with Overload |
| vainglorious-187 | Halcyon Fold | Engineer | builds a Turret and the miners |
| vainglorious-188 | Ghostwing | Beastmaster | a Flying attacker that strikes twice |
| vainglorious-189 | Blackclaw | Warlord | massive armored body attacking each turn |
| vainglorious-190 | Deal with the Devil | Neutral | choose among unrelated risky bargains |
| vainglorious-191 | Vain Crystal | Occultist | pays hero Health for power |
| vainglorious-192 | Call to Chaos (Vain Edition) | Neutral | holds a little of every class's work in one random effect |
| vainglorious-193 | Call to Chaos (Glorious Edition) | Neutral | holds a little of every class's work in one random effect |
| vainglorious-194 | Diamond Hands | Hustler | earns Credits when damage is cancelled |
| vainglorious-195 | Black Hands | Trickster | Trap turning enemy summons on each other |
| vainglorious-196 | Certified Throwcon | Trickster | turns cards into Scout Traps |
| vainglorious-197 | Tempo Discard | Occultist | repeatedly discards cards for effects |
| vainglorious-198 | Stinky Coder | Occultist | discards a card to get copies |
| vainglorious-199 | A Dance with Fate | Warlord | crit buff for attacking Units |
| vainglorious-200 | In Pursuit of Arcane Dust | Neutral | mixed rewards for Disenchanting cards |
| vainglorious-201 | Learning to Spell | Scholar | Spell kills raise Spell Damage and add Spells |
| vainglorious-202 | Paper Weights | Hustler | grants Lucky and luck cards |
| vainglorious-203 | Snom Bunny Water | Scholar | a damaging Spell that copies what it kills |
| vainglorious-204 | Fireball | Neutral | plain damage Spell |
| vainglorious-205 | Pyro Blast | Neutral | plain big damage Spell |
| vainglorious-206 | Crackle | Hustler | damage by the roll |
| vainglorious-207 | Lightning Bolt | Neutral | cheap plain damage with splash |
| vainglorious-208 | Rolling Fireball | Neutral | plain damage to Units with overflow |
| vainglorious-209 | Skill Based Match Making | Hustler | rank system decides which Units die |
| vainglorious-210 | Unit Mastery | Hustler | rank system grants bonus effects |
| vainglorious-211 | Unbalanced 5-Stack | Hustler | rank system shuffling buffs and nerfs |
| vainglorious-212 | Boosting Session | Hustler | rank system rewards with Radiant cards |
| vainglorious-213 | Ranked Lobby | Hustler | combines every rank system effect |
| vainglorious-214 | Capacitor Plate | Beastmaster | sends healed Units in at once |
| vainglorious-215 | Frozen Through Time | Cleric | survive the winters to progress |
| vainglorious-216 | Superscout 2000 | Trickster | summons Scout Traps repeatedly |
| vainglorious-217 | KY's Archive | Scholar | discovers past versions of cards |
| vainglorious-218 | Weighted Trace | Hustler | adds a free shifting random card |
| vainglorious-219 | Sovereigns Rise | Beastmaster | fills the board with six big bodies at once |
| vainglorious-220 | The Forgotten | Occultist | discards and exiles from the graveyard |
| vaingloriousplus-001 | Ozo | Trickster | freezes enemies while dashing |
| vaingloriousplus-002 | Bo Knows Vainglorious | Neutral | big body with card discovery |
| vaingloriousplus-003 | Skye | Neutral | simple attacking body |
| vaingloriousplus-004 | Roll Lock: River | Hustler | runs the coin flips of both River Losers |
| vaingloriousplus-005 | Mr. Vamos | Neutral | body with a companion Trap |
| vaingloriousplus-006 | Vamos Machine | Trickster | Trap that saves by bouncing |
| vaingloriousplus-007 | Clove | Neutral | recastable ranged body with Smoke |
| vaingloriousplus-008 | Brim Stoner | Neutral | body with zone effects |
| vaingloriousplus-009 | DC Kitten | Neutral | tiny body adding a card when hurt |
| vaingloriousplus-010 | Fufuka | Cleric | grants a Unit resurrection |
| vaingloriousplus-011 | Jafka | Neutral | a flexible body with four chosen powers |
| vaingloriousplus-012 | Midnight Tumulation | Neutral | splits damage among enemy Units |
| vaingloriousplus-013 | Soul Mirror | Scholar | copies the enemy's whole board |
| vaingloriousplus-014 | J-lease V-Vain EX-plorer | Neutral | body with conditional creation |
| vaingloriousplus-015 | Jel Japo | Occultist | a poisonous Tribute Unit that returns from the graveyard |
| vaingloriousplus-016 | Wastes Titan | Warlord | a large body that calls up backup as it attacks |
| vaingloriousplus-017 | Itembin Oomen | Neutral | small body summoning a cheap Item |
| vaingloriousplus-018 | Jufufu | Beastmaster | grows when switching to attack |
| vaingloriousplus-019 | F2Per | Hustler | casts random cards |
| vaingloriousplus-020 | Counter Spell+ | Trickster | counters a Spell and casts it |
| vaingloriousplus-021 | Go Big or Go Home | Hustler | coin flip gamble for escalating prizes |
| vaingloriousplus-022 | The Otherworld's Champions | Occultist | calls three horrors from the Otherworld |
