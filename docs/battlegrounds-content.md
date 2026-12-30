# Battlegrounds content

What each card, hero and augment of the mode is there for, and what was done to the card it was made of. **The JSON files in `crates/run/src/battlegrounds/content/` are the truth** for every number and text: tier, price, stats, Armor, rounds and words. This page restates none of them, since a balance change moves them and would leave it wrong. `cargo jackioh battlegrounds sim` says how each does.

## Rules the content assumes

The numbers and texts are only right because these hold. Each is decided: the rulings `R9249…` to `R9264…` in `spec/rulings/` and spec §18 say how.

1. **Combat runs on a copy of the board.** Stat gains, deaths, steals, transforms and Radiants made in combat end with it, but for what a card gives "for good" (R9965000), and the next round starts at full Health. Exponent, Ravager, Wasp and Miss Mrow would all break otherwise.
2. **Start of shop** is when the shop opens and **End of shop** when it closes. **Start of combat** is new wording; the scripts marked "as is, new timing" run their printed Cry, Start of turn or End of turn hook at that point.
3. **Neither hero is on the combat board.** Many printed scripts hit "a random enemy" or "all enemies", heroes included. Those pools must hold Units only.
4. **Flying means "attacked last".** As printed, only Flying or Ranged Units can attack a Flying Unit, so one left alone forces a tie. Here others attack it once nothing else is left.
5. **Charge** is "Attacks at the start of combat.": once, before the first turn to attack, or before the next one for a Unit summoned during combat (R9944001, R9944002).
6. **Immutable, Lifesteal and Rush** (R9944000), **Deft, Evasive, Frenzy, Pierce and Trample** (R9968000), and **Immune to Spells** (R9964002), are not in the mode: a card that prints one has it neither in its entry nor in combat. A random combat keyword is Taunt, Divine Shield, Reborn, Windfury, Cleave or Poisonous.
7. **Burn** ticks once, after its side's turn to attack (R9253001). **Freeze** costs a Unit its next attack. Nothing in this pool applies Toxic.
8. **Mulch Muncher** has Cleave in place of Trample, which needs a hero behind the target.
9. **Starship.** Pieces that die wait off the board at half their Battlegrounds stats (R9264002), without what they gained, and 3 or more launch free as one Unit when your last Unit dies. It works once a combat (R9253000). Prepare For Liftoff launches a copy (R9264003).
10. **Summoned copies** count toward a triple and sell for 1 (R9941000). So Duplicating Felinors gives a triple in two buys, and is Tier 2 for it (#9942).
11. **A Radiant** has double the Battlegrounds stats and, by default, its printed Radiant text. Every card already has that face and its art.
12. **A combat report.** A few cards act in the next shop on what happened in the fight (who died, how many, who won): Spark Plug, Felinor Forager, Scrap Prototype, Shadowstep, Insurance Fraud, Nine-Lives Accountant, Scandalous Top Hat, and the augments Last Words, Cull, Recycling Initiative and Hostile Takeover. The fight must hand the shop those facts.
13. **Flexible** (R9948000) is an entry's own, in `extraKeywords`, which its text's line of keywords says by itself, on three Units of each tribe but the Fleet and three of none. Flying does the same: the Fleet has two Units with that, and one with Flexible. Three tavern spells give it.
14. **"Created"** must be set on every Unit summoned in combat, for Assault Mainframe.

## Writing a card's text

The rules are R9964000, and two tests hold them (`wording_tests.rs`, and `wording.test.ts` for the finished sentences in English and Chinese). In short:

1. **One thing, or two that belong together.** If it does not fit on one or two short lines (100 characters, 50 in Chinese; 125 and 60 for a hero power or an augment), change the card.
2. **Keywords first**, on one line of their own: `Starship Piece, Ranged`.
3. **Then when, then what.** `Cry:`, `Death:`, `Start of combat:`, `Start of shop:` and `End of shop:` take a colon. Anything else is a sentence: "When one of your Units dies, summon a copy of it."
4. **"Your Humans have +1/+1"** holds while the card stands. **"Give"** and **"gain"** happen once.
5. **"Get a Felinor Token"**, never "add to your hand". **"Is free"** or **"costs 1 less gold"**, never a number in brackets.
6. **"A random Unit"** is of the tavern's tier or lower without saying so. Say any other tier: "of your tavern's tier", "Tier 6", "one tier above your tavern, up to Tier 6".
7. **A number that grows with the tavern** is "2 damage per tavern tier", and one of something is "a random Unit", not "1 random Unit". A lane is "your middle lane": no screen numbers one. The card in its slot adds what that comes to.
8. **"For good"** only where a gain made in a combat stays after it.
9. **Leave out what the kind of card says**: a Trap is used up, a Field Trap springs once each combat.
10. **A card you name** is explained beside yours by its own text in this mode, so give a new Token an entry (`"token": true`), the last of its file.

Write the entry's own `text` and `radiantText`, with both sentences' Chinese in `apps/web/src/i18n/zh-CN.json`. An entry with neither reads its catalog card's words, which must then keep the same rules. New words for something the mode already says are a mistake: look for a card that does the same and copy its sentence.

## Stats scale

JackiOh prints far more stats per mana than Hearthstone. The median printed Attack + Health is 4 at (1), 8 at (2), 9 at (3) and 13 at (4). Bodies with no text are bigger still: Mr. Vanilla is 4/4 for (1), Greaser 7/7 for (2), Genn 14/14 for (4), about two to three times Hearthstone's. So printed stats do not map onto tiers. Every Unit was placed by worth and then given stats for its tier, about 4 points of Attack and Health at tier 1 and 13 at tier 6.


## The five tribes

Two are new to this mode. Both match how the cards are already drawn: the art direction files group nearly the same cards as "Beasts and monsters", "Ships and fleets" and "Starship modules".

### Human (existing, 19 Units + 5 new)

Ordinary people who are dangerous in a group. **Play pattern:** Buff the whole tribe, hold a Taunt line, share Divine Shield, and finish with Poisonous for everyone.

- **Enablers:** Personal Trainer, Arg Arg Defender, Selfless Protector
- **Scalers:** Joon Juicer, Bloodforged Crusader, Ravager, Life Mage, Tutorial Master
- **Payoffs:** Human Harbinger, Siva 2, Radiant Saintess, Commander of the Guard
- **Members:** Spikey Steven, Personal Trainer, Intrepid Initiate, The Trickster, Right-house defender, Arg Arg Defender, Knife Juggler, Cosplayer, Arm of the Jempire, Joon Juicer, Ravager, Selfless Protector, Human Harbinger, Bloodforged Crusader, Rush Token Boss, Starfleet Commander, Siva 2, Radiant Saintess, Felinor Fiender
- **New:** Neighborhood Watch, Medina Outfitter, Life Mage, Tutorial Master, Commander of the Guard

### Felinor (existing, 19 Units + 4 new)

Cats that will not stay dead. **Play pattern:** Trade small bodies, refill lanes through Death and Reborn, steal the best enemy Unit.

- **Enablers:** 𓃠, Duplicating Felinors, Growing Felinor
- **Scalers:** Cosplayer, Right-Hand Felinor, Felinor Flagbearer, Make-a-Wish Felinor
- **Payoffs:** Shrinking Felinor, Felinor Commander, Felinor Fiender, Big Felinor
- **Members:** Duplicating Felinors, 𓃠, Felinor Forager, Cosplayer, Right-Hand Felinor, Tubbs, Felinor Containment Chamber, Growing Felinor, Recurring Felinor, Sentient Cat Ears, Felinor Flagbearer, Guerilla Felinor, GIGA Felinor, Paltry Felinor, Shrinking Felinor, "Miss" Mrow, Felinor Reanimator, Felinor Fiender, Felinor Commander
- **New:** Nine-Lives Accountant, Old-Timer Catboy, Make-a-Wish Felinor, Big Felinor

### Plagiarized (existing, 19 Units + 3 new)

Knock-off machines that improve while nobody is looking. **Play pattern:** Survive the early rounds, grow every shop, come back by Reborn, copy what the enemy built.

- **Enablers:** Plagiarized: Patient Machine, Plagiarized: Crash Test Dummy
- **Scalers:** Plagiarized: Seedling Mind, Plagiarized: Emergent Mind, Plagiarized: Gestalt, Plagiarized: Ouroboros Engine
- **Payoffs:** Plagiarized: Loopback, Who Returns, Plagiarized: Phoenix Protocol, Plagiarized: Model Collapse
- **Members:** Plagiarized: Scrap Prototype, Plagiarized: Crash Test Dummy, Plagiarized: Patient Machine, Plagiarized: Seedling Mind, Plagiarized: Evolutionary Loop, Plagiarized: Spark Plug, Plagiarized: Cluster Drone, Plagiarized: Revenant Process, Plagiarized: Mirror Firewall, Plagiarized: Overparameterized, Plagiarized: Exponent, Plagiarized: Gestalt, Plagiarized: Emergent Mind, Plagiarized: Loopback, Who Returns, Plagiarized: Copycat Drone, Plagiarized: Assault Mainframe, Plagiarized: Phoenix Protocol, Plagiarized: Model Collapse
- **New:** Plagiarized: Group Project, Plagiarized: Version History, Plagiarized: Ouroboros Engine

### Fleet (Battlegrounds-only, 19 Units + 3 new)

Ships, and the parts that become one. **Play pattern:** Field Starship Pieces, lose them, and win with the Starship built from the wreckage.

- **Enablers:** More Padding, Shield Booster, Spacemine
- **Scalers:** Ultra Capacitor, RR-5000, Starport, Anchor
- **Payoffs:** Starfleet Commander, Splicing Matrix, Paragon-X
- **Members:** More Padding, Ultralight Chassis, Shield Booster, Felinor Containment Chamber, Spacemine, Flaming Rounds, Shield Amplifier, Stratos, Servo Surge, Ultra Capacitor, Hull Booster, RR-5000, Reality Stabilizer, Overdrive Module, Starport, Starfleet Commander, Trila 3, Splicing Matrix, Paragon-X
- **New:** Salvage Tug, Keel Layer, Anchor

### Beast (Battlegrounds-only, 18 Units + 7 new)

Everything with teeth. **Play pattern:** Attack first, grow on kills, attack again.

- **Enablers:** A Wee Whelp, Boulder Fist Ogre, Direwolf
- **Scalers:** Corpse Eater, Krul, Mulch Muncher, Prem Panther, Grumpjaw
- **Payoffs:** Carnivorous Cube, High Evolutionary, Blackclaw, The Kraken
- **Members:** A Wee Whelp, Jewelosco Scarab, Sheeople, Boulder Fist Ogre, Space Invader, Lone Drifter, Corpse Eater, Vicious Fledgeling, Direwolf, Moths to the Flame, Recessive Replicators, Gargantuar, Krul, Carnivorous Cube, Twin Tyrant, Mulch Muncher, High Evolutionary, Blackclaw
- **New:** Litter Runt, Alpha's Understudy, Apex Committee, Prem Panther, Lane Eater, Grumpjaw, The Kraken

**Mindustrial is not one of the five.** Its Units would work, but nearly all are Ranged guns and flyers with no card that names the tribe, and that is the space Fleet fills with a real payoff (the Starship). Swap it for Plagiarized if you prefer a third older tribe.

Tatches the Totem and Genn count as every tribe. Felinor Containment Chamber and Felinor Fiender gain a Felinor tag they do not print.

## Units

"Script" says whether the existing engine script can be reused: as is, as is with a new timing, as is with new data (numbers, keywords or a dropped line), none needed, or NEW.

### Tier 1

| Unit | Tribe | Change | Script |
|---|---|---|---|
| Spikey Steven | Human | restat | as is |
| Personal Trainer | Human | restat | as is, new data |
| Intrepid Initiate | Human | restat | as is, new data |
| The Trickster | Human | restat | as is, new data |
| 𓃠 | Felinor | rewrite | none needed |
| Felinor Forager | Felinor | rewrite | NEW |
| Plagiarized: Scrap Prototype | Plagiarized | rewrite | NEW |
| Plagiarized: Crash Test Dummy | Plagiarized | rewrite | NEW |
| Plagiarized: Patient Machine | Plagiarized | restat | as is, new data |
| More Padding | Fleet | as printed | as is |
| Ultralight Chassis | Fleet | as printed | as is |
| Shield Booster | Fleet | restat | as is |
| A Wee Whelp | Beast | restat | as is, new data |
| Jewelosco Scarab | Beast | rewrite | NEW |
| Sheeople | Beast | rewrite | NEW |

### Tier 2

| Unit | Tribe | Change | Script |
|---|---|---|---|
| Right-house defender | Human | as printed | as is |
| Arg Arg Defender | Human | as printed | as is |
| Knife Juggler | Human | restat | as is |
| Cosplayer | Human, Felinor | restat | as is |
| Medina Outfitter | Human | rewrite | none needed |
| Duplicating Felinors | Felinor | restat | as is |
| Right-Hand Felinor | Felinor | restat | as is, new data |
| Tubbs | Felinor | restat | as is, new data |
| Felinor Containment Chamber | Felinor, Fleet | restat | as is |
| Old-Timer Catboy | Felinor | rewrite | none needed |
| Plagiarized: Seedling Mind | Plagiarized | as printed | as is |
| Plagiarized: Evolutionary Loop | Plagiarized | as printed | as is |
| Spacemine | Fleet | restat | as is |
| Flaming Rounds | Fleet | restat | as is |
| Shield Amplifier | Fleet | restat | as is |
| Stratos | Fleet | restat | as is |
| Boulder Fist Ogre | Beast | restat | as is |
| Space Invader | Beast | as printed | as is, new timing |
| Lone Drifter | Beast | restat | as is, new data |
| Chosen by the Sun | – | restat | as is |
| I'M WILL BE YOUR DOOM | – | rewrite | NEW |
| Tatches the Totem | All | rewrite | NEW |
| Anime Armor | – | rewrite | battlegrounds-090 |

### Tier 3

| Unit | Tribe | Change | Script |
|---|---|---|---|
| Arm of the Jempire | Human | restat | as is |
| Life Mage | Human | rewrite | NEW |
| Growing Felinor | Felinor | as printed | as is |
| Recurring Felinor | Felinor | rewrite | NEW |
| Sentient Cat Ears | Felinor | restat | as is, new data |
| Make-a-Wish Felinor | Felinor | rewrite | NEW |
| Plagiarized: Spark Plug | Plagiarized | rewrite | NEW |
| Plagiarized: Cluster Drone | Plagiarized | as printed | as is |
| Plagiarized: Revenant Process | Plagiarized | as printed | as is |
| Plagiarized: Mirror Firewall | Plagiarized | as printed | as is |
| Plagiarized: Overparameterized | Plagiarized | rewrite | NEW |
| Servo Surge | Fleet | restat | as is |
| Ultra Capacitor | Fleet | restat | as is, new data |
| Hull Booster | Fleet | restat | as is |
| Corpse Eater | Beast | rewrite | NEW |
| Vicious Fledgeling | Beast | rewrite | NEW |
| Direwolf | Beast | restat, Charge | as is |
| Moths to the Flame | Beast | restat | as is, new timing |
| Prem Panther | Beast | rewrite | NEW |
| Lane Eater | Beast | rewrite | none needed |
| The Banisher | – | restat | as is |
| Midrange Menace | – | rewrite | NEW |
| Gatling Pea | – | rewrite | NEW |
| Bad Luck Felinor | Felinor | rewrite | battlegrounds-092 |
| Hired Shrimp | Beast | rewrite | battlegrounds-093 |

### Tier 4

| Unit | Tribe | Change | Script |
|---|---|---|---|
| Joon Juicer | Human | rewrite | NEW |
| Ravager | Human | restat | as is, new data |
| Selfless Protector | Human | restat | as is |
| Tutorial Master | Human | rewrite | NEW |
| Felinor Flagbearer | Felinor | rewrite | NEW |
| Guerilla Felinor | Felinor | restat | as is, new timing |
| GIGA Felinor | Felinor | rewrite | NEW |
| Paltry Felinor | Felinor | rewrite | NEW |
| Plagiarized: Exponent | Plagiarized | restat | as is, new timing |
| Plagiarized: Gestalt | Plagiarized | rewrite | NEW |
| Plagiarized: Emergent Mind | Plagiarized | rewrite | NEW |
| Plagiarized: Ouroboros Engine | Plagiarized | rewrite | NEW |
| RR-5000 | Fleet | restat | as is, new timing |
| Reality Stabilizer | Fleet | restat | as is |
| Overdrive Module | Fleet | rewrite | none needed |
| Starport | Fleet | rewrite | NEW |
| Recessive Replicators | Beast | as printed | as is |
| Gargantuar | Beast | restat | as is |
| 4-mana 7/7 | – | rewrite | NEW |
| Jilliax | – | restat | as is |
| Keymaster Keenus | – | rewrite | NEW |
| Nurse Cleaver | – | restat, Charge | as is |
| Wrong-House Attacker | Human | restat, Charge for Rush | as is |
| Paul Allen's Ghost | – | rewrite | battlegrounds-094 |
| Normalization Module | Fleet | rewrite | battlegrounds-098 |
| Plagiarized: Social Engineer | Plagiarized | rewrite | battlegrounds-097 |

### Tier 5

| Unit | Tribe | Change | Script |
|---|---|---|---|
| Human Harbinger | Human | rewrite | NEW |
| Bloodforged Crusader | Human | rewrite | NEW |
| Rush Token Boss | Human | restat | as is, new timing |
| Starfleet Commander | Human, Fleet | rewrite | NEW |
| Shrinking Felinor | Felinor | as printed | as is |
| "Miss" Mrow | Felinor | as printed | as is |
| Felinor Reanimator | Felinor | rewrite | NEW |
| Plagiarized: Loopback, Who Returns | Plagiarized | restat | as is, new data |
| Plagiarized: Copycat Drone | Plagiarized | rewrite | NEW |
| Plagiarized: Assault Mainframe | Plagiarized | restat | as is |
| Trila 3 | Fleet | restat | as is |
| Anchor | Fleet | rewrite | NEW |
| Krul | Beast | restat | as is |
| Carnivorous Cube | Beast | as printed | as is, new data |
| Twin Tyrant | Beast | restat | as is, new timing |
| Mulch Muncher | Beast | rewrite | NEW |
| Grumpjaw | Beast | rewrite | none needed |
| Unan | – | restat | as is |
| Armory | – | rewrite | NEW |

### Tier 6

| Unit | Tribe | Change | Script |
|---|---|---|---|
| Siva 2 | Human | restat | as is |
| Radiant Saintess | Human | restat | as is |
| Felinor Fiender | Human, Felinor | as printed | as is |
| Commander of the Guard | Human | rewrite | none needed |
| Felinor Commander | Felinor | rewrite | NEW |
| Big Felinor | Felinor | rewrite | NEW |
| Plagiarized: Phoenix Protocol | Plagiarized | as printed | as is, new timing |
| Plagiarized: Model Collapse | Plagiarized | rewrite | NEW |
| Splicing Matrix | Fleet | restat | as is |
| Paragon-X | Fleet | restat | as is, new data |
| High Evolutionary | Beast | rewrite | NEW |
| Blackclaw | Beast | rewrite | NEW |
| The Kraken | Beast | rewrite | NEW |
| Z'Zoth | – | rewrite | NEW |
| A'Zoth | – | rewrite | NEW |
| Genn | All | rewrite | NEW |

## Backrow

### Traps (one combat, then gone)

| Card | Change | Script |
|---|---|---|
| Explosive Trap | rewrite | battlegrounds-044 |
| Plagiarized: False Positive | as printed | as is |
| Plagiarized: Honeypot Protocol | as printed | as is |
| Pocket Peptides | rewrite | battlegrounds-069 |
| Prepare For Liftoff | rewrite | battlegrounds-045 |
| Traitorous Blood | as printed | as is |
| Plagiarized: Redundant Copy | as printed | as is |
| Plagiarized: Swarm Shield | as printed | as is |
| Plagiarized: Overflow Error | rewrite | battlegrounds-046 |
| Groom Shroom | rewrite | battlegrounds-047 |
| Sheepish | rewrite | battlegrounds-048 |
| Final Gambit | rewrite | battlegrounds-049 |
| Aerelret | rewrite | battlegrounds-050 |
| Shadowstep | rewrite | battlegrounds-051 |
| Unlicensed Experimentation | rewrite | battlegrounds-052 |
| Doom Shroom | rewrite | battlegrounds-053 |
| My Pawn | rewrite | battlegrounds-054 |
| Sacked | rewrite | battlegrounds-091 |
| Wormhole | rewrite | battlegrounds-095 |

### Field Spells and Field Traps (permanent)

| Card | Change | Script |
|---|---|---|
| Bread and Butter (Field Trap) | Left out: the gold left as a shop closes is gone before the warband is built, so nothing could count it. | none |
| Mana Well | restat | as is, new timing |
| Suppressive Aura | as printed | as is |
| Force Projector | restat | as is, new data |
| Rush Token Farm | as printed | as is, new timing |
| Tyrant's Monocle | as printed | as is |
| Tesla (Field Trap) | rewrite | battlegrounds-055 |
| Plagiarized: Compute Cluster | rewrite | battlegrounds-056 |
| Joint Filing | rewrite | as is, its passive in the shop |
| Level Up! | as printed | as is |
| Double Counting | rewrite | as is, its passive in the shop |
| Corpse Recycler | rewrite | battlegrounds-057 |
| Siphon Squad (Field Trap) | rewrite: answers damage, no longer an Aura | battlegrounds-058 |
| Intern Stimmy (Field Trap) | rewrite | battlegrounds-066 |
| Masochism Unmasked (Field Trap) | rewrite | battlegrounds-067 |
| Plagiarized: Core Dump (Field Trap) | rewrite | battlegrounds-068 |
| Jlockeed's Weapons | as printed | as is |
| Jlockeed's Spacerace Propaganda | rewrite | battlegrounds-078 |

## Tavern spells

| Spell | Kind |
|---|---|
| The Coin | economy |
| Fortify | buff |
| Adorable Infestation | buff |
| Rapid Replenish | shop |
| Freeze Ray | next combat |
| Friend of Felinors | next combat |
| Teleport Beans | buff, Flexible |
| Rewind | buff |
| Scandalous Top Hat | buff |
| Plastic Surgery | buff |
| New Wraps | buff |
| Base Camp | buff, Flexible |
| Jelly Bean Crumb | buff |
| KY's Private Tutor | discover |
| Short Term Loan | economy |
| Jlockeed's Shipbuilding Grant | economy |
| Tireless Cultivation | shop |
| Adaptive UI | buff, Flexible |
| Book of Stats | buff |
| Zephrys | discover |
| Grubby Gloves | shop |
| Fortify Flesh | hero |
| Hit Job | next combat |
| Soul Mirror | next combat |
| Adaptive Growth | buff |
| Jogg's Box | shop |
| Glowy Jelly Bean | buff |
| Craft a Card | discover |
| Kethspiracy | buff, Starship Piece |
| Release a Beast | buff, eats from the shop |
| One Trick | buff, for the rest of the game |

## Heroes

The first six are the existing hero portraits; the rest are recurring characters who would need a portrait crop. Bob is left out on purpose: he is the obvious shopkeeper.

| Hero | Power | Supports |
|---|---|---|
| Mr. Vanilla | No Notes | stats / tempo |
| Gary the Gambler | Four Flips | stats / single carry |
| Tempo Timmy | First! | aggression / streaks |
| Big D-fender | Hold the Line | Taunt |
| Duplicating Felinors | Copy Cats | triples / Radiant |
| Jlockeed Shredder-10 | Two to Everyone | anti-token / Divine Shield |
| KY | Powers of Two | planning / high tiers |
| Yile, Acceleration Supremacist | Already Moving | fast tiers |
| Silly Silas | Change Places | flexible / Cries |
| J-lease | EX-pedition | refreshing / Beasts |
| Jazakus | Custom Potion | combat planning |
| Zoomerbin Oomen | Under the Ramp | backrow |
| Zephrys | Three Wishes | triples / any tribe |
| xxFreshJack | Own Ship | Fleet / last stand |
| Drake Breeder | Crossbreed | Beasts / fusion |
| Yates | M-O-U-S-E | buying many cards |

Changed from the first brief as they were built (#9255):

- **Silly Silas** and **Drake Breeder**: a power aims at one Unit, so the second one comes from a find, or from the lane beside it.
- **Tempo Timmy**, **xxFreshJack**: the same effect in the words of the other texts.
- **J-lease**, **Jazakus**, **Zoomerbin Oomen**, **Drake Breeder**: more Armor (4, 4, 5 and 3 before), since they placed past 5.5 in 2,000 lobbies of bots.

## Augments

**Offer rule:** the three options come from three different categories, with at most one from economy or streak and at most one tribe option, so no offer is all economy or all tribe. All three are of the round's tier, always, a swap's included: when the tier has nothing new left to show that way, first a category may stand twice, then economy beside streak, and last an option seen before may come back. No augment adds "+1 to a tribe count", because no tribe here has a count to reach.

Changed from the first brief as they were built (#9255):

- **Closed for Renovation**: 3 Units instead of 2, since it placed 7.12 in 2,000 lobbies of bots.
- **Anti-oneshot Policy**, **Midlane Menace**: a cap on a hit and an immunity act inside a step of the engine, which knows no augment. Little in the pool freezes, steals or transforms.
- **Bunk Bed**: a second Unit on a lane of the shop's board would touch every rule that reads the board, so it comes from the hand and only for the combat.
- **Double Funeral**: the same words, with the moment named.
- **Last Words**, **Unification Mandate**: the same effect, with the words saying which Units it reaches.

Changed so that they grow, with fewer about tribes (#9949): what an augment gives by stats, gold or a card follows the tavern's tier, or the wins or losses ([R9949000](../spec/rulings/R9949000.md) has every number).

- **Honorary Member**, **Dual Citizenship**: gone. **The Usual** is Silver, its Unit 1 gold cheaper, and **Unification Mandate** gives Health in combat too: the only two about tribes, and rare ([R9949001](../spec/rulings/R9949001.md)).
- **Handyman**: the wall comes when the first Unit falls and not as the combat starts, where it was one more small body in round 9 ([R9949002](../spec/rulings/R9949002.md)).
- **Cull**: a card each time 15 have died and not once a game, or on round 9 it would never be paid.
- **Main Character**: the stats follow every combat won and are in the shop's Units, so one loss does not take them away.
- **Star Pupil**, **Punch Card**: new, in the two places that Gold had left.

### Silver

| Augment | Category |
|---|---|
| Stimmycheck | economy |
| Opening Gambit | combat |
| Handyman | combat |
| The Usual | tribe |
| Toe Insurance | backrow |
| Window Shopping | shop |
| Extra Shelf | shop |
| Bench Press | board |
| Crash Diet | trade-off |
| Delivery Window | quest |
| Last Words | on death |
| Sore Loser | streak |

### Gold

| Augment | Category |
|---|---|
| Rainy Day Jar | economy |
| Right of Way | combat |
| Anti-oneshot Policy | combat |
| Reset the Snare | backrow |
| Bulk Discount | shop |
| Punch Card | shop |
| Midlane Menace | board |
| Star Pupil | board |
| All In on Red | trade-off |
| Cull | quest |
| Recycling Initiative | on death |
| Hot Hand | streak |

### Prismatic

| Augment | Category |
|---|---|
| Severance Package | economy |
| One More Chance | combat |
| Hostile Takeover | combat |
| Unification Mandate | tribe |
| Gifted Program | backrow |
| The Back Room | shop |
| Selective Breeding | shop |
| Bunk Bed | board |
| Deal with the Devil | trade-off |
| Closed for Renovation | quest |
| Double Funeral | on death |
| Main Character | streak |

Named after an existing card on purpose: Stimmycheck, Midlane Menace, Cull, Recycling Initiative, Gifted Program, Selective Breeding, Deal with the Devil.

## New cards (16, all Battlegrounds-only)

| Card | Type | Tribe | Gap it fills |
|---|---|---|---|
| **NEW** Litter Runt | Unit | Beast | Beasts had nothing that dies cheaply for Corpse Eater to feed on. |
| **NEW** Alpha's Understudy | Unit | Beast | Beasts had no reason to be bought together: no existing card names the group. |
| **NEW** Apex Committee | Unit | Beast | A tribe-wide payoff for killing, before tier 6. |
| **NEW** Salvage Tug | Unit | Fleet | No existing Fleet Cry works in a shop. |
| **NEW** Keel Layer | Unit | Fleet | By the existing rule a piece fuses at its base stats, so shop buffs are lost. |
| **NEW** Plagiarized: Group Project | Unit | Plagiarized | Every existing Plagiarized Unit scales alone; none helps another. |
| **NEW** Plagiarized: Version History | Unit | Plagiarized | Ties the Reborn half of the tribe to the growing half. |
| **NEW** Neighborhood Watch | Unit | Human | Humans give out Divine Shield (Selfless Protector) with nothing paying for it. |
| **NEW** Nine-Lives Accountant | Unit | Felinor | Felinors die a lot but had no lasting growth. |
| **NEW** Coupon Clipper | Unit | – | Middle step between Intrepid Initiate and Mulch Muncher for spell boards. |
| **NEW** Exchange Student | Unit | – | No payoff for mixed boards, which every other tribe card punishes. |
| **NEW** Surprise Audit | Trap | – | Only Crop Dusting fires at the start, and Plague Counters do nothing here. |
| **NEW** Insurance Fraud | Trap | – | No backrow card helps a player who is behind. |
| **NEW** Motion Sensor | Field Trap | – | Of the existing Field Traps only Segment answers an attack, and only a Ranged one. |
| **NEW** Frequent Buyer Card | Field Spell | – | Existing economy fields all make mana, cards in hand or a deck. |
| **NEW** Rain Check | Spell | – | No existing Spell can touch a shop, and it helps a broke turn. |

## What was looked at first

- **Double Counting** with Carnivorous Cube, Recessive Replicators or Selfless Protector: ordinary.
- **Siva 2** (every Human Poisonous) with Right-house defenders and Divine Shield: ordinary for tier 6.
- **Growing Felinor:** four bodies from one tier-3 card: ordinary.
- **Phoenix Protocol** beside Loopback and Version History: it stands on winning boards because they lived to tier 6, and adds little to a fight.
- **Zoomerbin Oomen's power:** a cheap random Trap every turn: he places in the middle.

## Decided since

- Worker and Decoy Server, summoned by Swarm Shield and Honeypot Protocol, are tokens of the Infinite Assault set. The Felinors vs Humans cards already summon them, so they are used here too.
- Groom Shroom, My Pawn, Final Gambit and One More Chance can turn a lost combat into a win or a tie. They change a fight, not a player's Health, so they stand beside "no Trap may prevent an elimination".
- A Starship, a last-Unit Trap and One More Chance act before a combat ends (R9253000, R9254000, R9255001).
- No Unit is GIGA in the mode: each has one lane.
- There is no Defense Position, and Big D-fender's aura reads Taunt instead.
- A backrow card never triples. It is Radiant only for the Gifted Program augment, which leaves Traps out, so a Trap's Radiant face is never met.
