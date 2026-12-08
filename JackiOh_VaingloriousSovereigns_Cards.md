# JackiOh — Vainglorious Sovereigns (the dungeon run's set)

The designer's source notes for the dungeon run's own set, as given on 2026-12-08 (issue #6063). Card lines
keep the designer's form: `(cost) Name, Type, Rarity, Set, #number`, the base face, then `~~~` and the
Radiant face. `docs/vainglorious-sovereigns-set.md` is the brief that maps these notes onto the engine and
the run; where the two differ, the brief records why. Typos in card names are kept here and resolved in the
brief's VS7.2.

## Sovereigns General Artifacts

Weak Aura, Artifact, Unobtainable, Sovereigns, Boss Aura, #O1
Mana curve 1,1,2 (stable {e.g., 2,2…}) ; Always goes second, does not get the coin

Normal Aura, Artifact, Unobtainable, Sovereigns, Boss Aura, #O2
Mana curve 1,2,3,4 (stable {e.g., 4,4…}) ; Always goes second

Strong Aura, Artifact, Unobtainable, Sovereigns, Boss Aura, #O3
Mana curve 2,3,4,5 (stable) ; Always goes second, starting hand is 5 cards

Oppressive Aura, Artifact, Unobtainable, Sovereigns, Boss Aura, #O4
Mana curve 2,3,4,5,6,7 (stable) ; Always goes second, starting hand is 5 cards, draws 2 cards

Overpowering Aura, Artifact, Unobtainable, Sovereigns, Boss Aura, #O5
Mana curve 2,4,6,8 (stable) ; Always goes second, starting hand is 6 cards, draws 2 cards, max hand size is 12

Absolute Aura, Artifact, Unobtainable, Sovereigns, Boss Aura, #O6
Mana curve 3,5,7,9,11; always goes second, start hand is 7 cards, draws 3 cards, max hand size is 12

| Aura | Mana Curve | Turn | Starting Hand | Draw per Turn | Max Hand Size | Tier | |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Weak Aura | 1,2 | Second, No Coin | 4 | 1 | 10 | 1-2 | |
| Normal Aura | 1,2,3,4 | Second, Coin | 4 | 1 | 10 | 2-4 | Easy |
| Strong Aura | 2,3,4,5 | Second, Coin | 5 | 1 | 10 | 4-7 | Medium |
| Oppressive Aura | 2,3,4,5,6,7 | Second, Coin | 5 | 2 | 10 | 7-10 | Hard |
| Overpowering Aura | 2,4,6,8 | Second, Coin | 6 | 2 | 12 | 11-12 | |
| Absolute Aura | 3,5,7,9,11 | Second, Coin | 7 | 3 | 12 | 13+ | |

Regenerating Deck, Artifact, Unobtainable, Sovereigns, #O7
Your deck always contains a copy of the cards it started with {as in when you draw / exile card from your
deck a replacement card of that same type is shuffled inside of its place, essentially turning the starting
deck into a probability of drawing X card and there is always a deck | also deck is immutable as in cannot be
stolen / mutated}

## Sovereigns Mechanics

### Camp Fire

Tiers comfy, cozy, cozy-comfy

Comfy
- Meditate: Remove a card from your deck
- Rest: make a 1 or 2 cost card in your deck Radiant
- Smith: Make a common artifact Radiant
- Forage: Discover a common artifact
- Prepare: Gain +1 card and mana on turn one next fight

Cozy
- Meditate: Remove up to two cards from your deck
- Rest: make a 3 or less cost card in your deck Radiant
- Smith: Make a common, rare, or epic artifact Radiant
- Forage: Discover a rare or epic artifact
- Prepare: Gain +2 cards and mana on turn one next fight

Cozy-comfy
- Meditate: Remove up to three cards from your deck
- Rest: make a card in your deck Radiant
- Smith: Make a any artifact Radiant
- Forage: Discover a random artifact
- Prepare: Gain +3 cards and mana on turn one next fight

## Generic Cards

(2) Shadowflame, Spell, Rare, Sovereigns, #XX
Tribute a Unit and deal damage equal to its attack to all enemy Units.
~~~
Tribute a Unit and deal damage equal to its attack to all enemies.

(15) Molten Giant, Unit, Epic, Sovereigns, #XX
8/8
Costs (1) less for each health your Hero is below its starting.
~~~
16/16
Flashback
Costs (1) less for each health your Hero is below its starting.

(0) Pizza, Spell, Common, Sovereigns, #XX
Cast on Draw: Heal your Hero 4.
~~~
Cast on Draw: Heal your Hero 8.

(2) Lightstick Ocean, Field Spell, Rare, Sovereigns, #XX
Aura: Your Humans have +2/+2 and Lifesteal.
~~~
Aura: Your Humans have +4/+4 and Lifesteal.

(3) Star Aligner, Unit, Epic, Sovereigns, #XX
7/7
Cry: If your Unit zones are full and all your Units have exactly 7 attack, deal 7 damage to a random enemy, 7 times.
~~~
14/14
Cry: If your Unit zones are full and all your Units have 7+ attack, deal 7 damage to a random enemy, 7 times.

(0) Scapegoat, Spell, Common, Sovereigns, #XX
Summon 2 Brittle 1 Sheep Tokens.
~~~
Summon 2 The True Sheep.

(1) Take ‘Em Upstate, Spell, Rare, Sovereigns, #XX
Tribute 1
Exile a permanent.
~~~
Tribute 1
Exile a permanent. Give the card you Tributes Flashback.

## Encounters

### Normal Encounters (32)

| Name | # | Tiers | Rarity | Notes / Theme |
| --- | --- | --- | --- | --- |
| Big Happy Dino | 1 | 1 | Common | Fruits, Big Units |
| The Father Pancake | 2 | 1,6,11 | Epic | Pancake |
| Bone Blob | 3 | 2,3 | Common | Bone Storm + Poison |
| Mr. Mrow | 4 | 1,2,3,4 | Legendary | Felinors, Allure |
| Mana Hoarder | 5 | 2,3,4 | Epic | X Cards |
| The True Well | 6 | 2,3 | Rare | Wishing Well |
| Gary the Gambler | 7 | 2,3,4 | Common | Luck |
| A Giant Rat | 8 | 1 | Common | 1/1 Spam, Hates Felinors |
| A Wee Whelp | 9 | 1 | Common | Small Units, Flying |
| The True 4 Mana 7/7 | 10 | 4 | Common | 7/7 |
| Jul’dan | 11 | 3,4 | Common | Handlock |
| Fading One | 12 | 8,9 | Rare | Exile Stuff |
| Jungjook | 13 | 7,8 | Common | K-Pop, Allure, Fanaticism |
| Verity | 14 | 6,7 | Epic | Zoomer, Horror |
| Treasure Room | 15 | 3,8,13 | Legendary | Loot ROOM No challenge |
| Underground Forges | 16 | 6,7,11 | Legendary | Loot ROOM No challenge |
| Astral Projection | 17 | 6,7 | Common | Brittle, Temporary, Ethereal |
| Goat Truther | 18 | 11,12 | Common | Tribute, Farm Animals |
| (open) | 19–32 | | | |

#### Big Happy Dino, Encounter-T1, Common, Sovereigns, #1

10 HP

Artifacts
- Ooo Feeding Time?, Artifact, Common, Sovereigns, #A1.1
  After playing a fruit, summon a 1/1 Happy Dino and permanently upgrade this {next Dinos gain +1/+1 ~ radiant +2/+2}
  ~~~
  After playing a fruit, summon a 1/1 Happy Dino and permanently upgrade this {next Dinos gain +1/+1 ~ radiant +2/+2} your Happy Dino’s have rush and reborn
- Mana Ceiling: Fruit, Artifact, Common, Sovereigns, #A1.2
  Your fruits cannot cost more than (2)
  ~~~
  Your fruits cannot cost more than (1)

Custom Card / Boss Specific Tokens
- (1) Happy Dino, Unit, Common, Sovereigns, #1.1 — 1/1 ~~~ 2/2

Cards: 3x Fruit Basket, 2x Golden Grape, 5x All Purpose Apple, 5x Two Grapes, 3x Pear, 2x Mulch Muncher

Opening Hand: Random. Custom Behavior: None. Difficulty Changes: N/A

#### The True Well, Encounter-T2,3, Rare, Sovereigns, #6

20/30 HP

Artifacts
- Normal Aura
- Lucky Clover, Artifact, Common, Sovereigns, #A6.1
  You have Luck +4
  ~~~
  You have Luck +8
- Wishful, Artifact, Common, Sovereigns, #A6.2
  Your Wishing Well cost (0); Start of game: add a Wishing Well to your hand
  ~~~
  Your Wishing Well cost (0); Start of game: add a Radiant Wishing Well to your hand

Custom Card / Boss Specific Tokens
- (4) The True Wish, Spell, Legendary, Sovereigns, #6.1
  Roll a d12, if it lands on 12 heal your hero 30 hp and summon 5 random Radiant permanents
  ~~~
  Roll two d12, for each that lands on 12 heal your hero 30 hp and summon 5 random Radiant permanents

Cards: 4x Wishing Well, 2x Reoccuring Dream, 4x CN Peptides, 2x The True Wish, 6x Coin, 2x Stimmycheck

Opening Hand: 4 Wishing Wells. Custom Behavior: None.

Difficulty Changes: T2 as prescribed; T3 Lucky Clover is Radiant.

#### Jul’dan, Encounter-T3-4, Common, Sovereigns, #11

30/40 HP

Artifacts
- Normal Aura
- Handlock, Artifact, Common, Sovereigns, Boss Aura, #A11.1
  Gain the (0) Cost Life Tap Heroic Power.
  ~~~
  Gain the Radiant (0) Cost Life Tap Heroic Power

Custom Card / Boss Specific Tokens: None

Cards: 5x Montaña Giant, 2x Molten Giant, 2x Shadowflame, 2x Stockpile, 1x Twisting Nether, 1x Touched by KY,
2x Infinite Reserves, 2x Midrange Menace, 1x Reno, 2x Arg-Arg Dender, 2x Twisted Sorcerer, 2x Fortify, 2x Unan,
1x Argusland, 1x Nature Titan, 2x Jay Fungus

Opening Hand: Always starts with at least one Montaña Giant. Custom Behavior: None.

Difficulty Changes: T2 Handlock is Radiant; T3 All Giants become Radiant.

#### A Giant Rat, Encounter-T1, Common, Sovereigns, #8

10 HP

Artifacts
- Normal Aura
- Persistence, Artifact, Common, Sovereigns, #A8.1
  After 5 of your Units die, add one of them at random back to your hand.
  ~~~
  After 5 of your Units die, add one of them at random back to your hand. Make it Radiant.

Custom Card / Boss Specific Tokens
- (1) Rat, Unit, Common, Token, Sovereigns, #8.1 — 1/1 ~~~ 2/2
- (3) Big Rat, Unit, Rare, Sovereigns, #8.2 — 3/10 ~~~ 6/20
- (2) Princess, Unit, Legendary, Sovereigns, #8.3 — 2/2, Cry: Destroy a Felinor. Gain its stats. {For AI: The
  flavor of this is an aggressive rottweiler} ~~~ 4/4, Cry: Destroy a Felinor. Gain twice its stats.
- (2) Cupcake, Unit, Legendary, Sovereigns, #8.3 — 2/2, Cry: Destroy a Felinor. Gain its stats. {For AI: The
  flavor of this is an aggressive pitbull} ~~~ 4/4, Cry: Destroy a Felinor. Gain twice its stats.
- (2) The Sewers, Field Spell, Common, Sovereigns, #8.4 — End of Turn: Summon a Rat token. ~~~ End of Turn:
  Summon a Radiant Rat token.
- (1) Skitter, Spell, Common, Sovereigns, #8.5 — Summon 3 Rat tokens. ~~~ Summon 3 Radiant Rat tokens.

Cards: 2x Big Rat, 2x Mushroom Power, 2x Pizza, 2x Skitter, 2x The Sewers, 2x Plague Crawler, 2x Pestilent Slime,
1x Plague Bringer, 1x Traitorous Blood, 1x Smelly Steven, 1x Princess, 1x Cupcake, 1x Super-Virus Injection

Opening Hand: Super-Virus Injection always starts at the bottom of the deck. Custom Behavior: None.

Difficulty Changes: T2 as prescribed; T3 Persistence is Radiant.

#### Jungjook, Encounter-T7-8, Common, Sovereigns, #13

70,80 HP

Artifacts
- Strong Aura
- Your Idol, Artifact, Epic, Sovereigns, #A13.1
  Allure every other Unit that attacks your Hero.
  ~~~
  Allure any Unit that attacks your Hero.
- Bias Immigration, Artifact, Epic, Sovereigns, #A13.1 (T2+ only)
  Buff any card you Steal 3 times.
  ~~~
  Buff any card you Steal 6 times.

Custom Card / Boss Specific Tokens
- (1) Ride-or-Die Stan, Unit, Human, Rare, Sovereigns, #13.1 — 4/4, Can’t Defend, Death: Allure the Unit that
  destroyed this. ~~~ 8/8, Reborn, Can’t Defend, Death: Allure the Unit that destroyed this.

Cards: 3x Ride-or-Die Stan, 3x K-Pop Fanatic, 2x Lightstick Ocean, 2x Introspection, 2x Fan of Knives,
2x Snom Bunny, 2x Stockpile, 2x Medina Enforcer, 2x Felinor Feelings, 1x RCTA (CN), 1x Medina Outfitter,
1x Personal Trainer, 1x Do or Die, 1x Legacy: Snom Bunny Mind Control, 1x Divine Favor, 1x Kwzki, 1x MC Tech,
1x Siva 1, 1x Kwzka

Opening Hand: Random. Custom Behavior: None.

Difficulty Changes: T2 Gain Bias Immigration Artifact; T3 Make Your Idol and Bias Immigration Radiant.

#### Fading One, Encounter-T8,9, Rare, Sovereigns, #12

80,90 HP

Artifacts
- Strong Aura
- Regenerating Deck
- Lost Ones, Artifact, Common, Sovereigns, #A12.1
  Your exile starts with 10 random Radiant cards
  ~~~
  Your exile starts with 20 random Radiant cards
- Masked, Artifact, Rare, Sovereigns, #A12.2
  Your start with two Masochism Masks
  ~~~
  Your start with two Radiant Masochism Masks

Custom Card / Boss Specific Tokens
- (4) The True Wish, Spell, Legendary, Sovereigns, #6.1 (as The True Well's)

Cards: 4x Wishing Well, 2x Reoccuring Dream, 4x CN Peptides, 2x The True Wish, 6x Coin, 2x Stimmycheck

Opening Hand: 4 Wishing Wells. Custom Behavior: None.

Difficulty Changes: T2 as prescribed; T3 Spawns in the game with a Prison.

#### Astral Projection, Encounter-T6,7, Common, Sovereigns, #17

60,70 HP

Artifacts
- Strong Aura
- Not of this World, Artifact, Common, Sovereigns, #A17.1
  Whenever a Unit takes damage, destroy it.
  ~~~
  Whenever an enemy Unit takes damage, destroy it.
- Purge, Artifact, Common, Sovereigns, #A17.2 (Only T2+)
  End of Turn: Deal 1 damage to all enemy Units.
  ~~~
  End of Turn: Deal 1 damage to all enemy Units.

Custom Card / Boss Specific Tokens
- (2) Astral Project, Field Spell, Epic, Sovereigns, #17.1
  Activate: Make a copy of a Unit. It has Brittle 2 and Evasive.
  ~~~
  Activate: Make a copy of a Unit. It has Brittle 2 and Evasive.

Cards: 2x Spectre, 2x Paul Allen’s Ghost, 2x Spirit Lash, 2x Chosen by the Moon, 2x Celestial Caller,
2x Imprisoned Cosmality, 2x Spell Basket, 2x Soul Shot, 2x Hallucination, 2x Astral Project, 2x Comet Crash,
1x Warp Disruptor, 1x Tireless Cultivation, 1x Radiant Alnilam

Opening Hand: At least 1 Astral Project. Alnilam always starts at the bottom of the deck. Custom Behavior: None.

Difficulty Changes: T2 Gain the Purge Artifact; T3 Both Not of this World and Purge Artifacts become Radiant.

#### Verity, Encounter-T6,7, Epic, Sovereigns, #14

60,70 HP

Artifacts
- Strong Aura
- The Chosen Tung, Artifact, Epic, Sovereigns, #A14.1
  When you first drop to 10HP, make your hand and deck Radiant.
  ~~~
  When you first drop to 10HP, make your hand and deck Radiant and reduce their costs by (2).

Custom Card / Boss Specific Tokens: None

Cards: 2x Zoomerbin Oomen, 2x Otherworldly Nightmare, 2x Book of Blood, 2x Shade-iris, 2x Clip-Farming Critikal,
2x Gachaholic, 2x IN33DH3 Prime, 2x Ayys LMAO, 2x Hallucination, 2x Drone Core IX, 2x xxFreshJack, 1x My Pawn,
1x Final Gambit, 1x Last Word

Opening Hand: Random. Custom Behavior: None.

Difficulty Changes: T2 The Chosen Tung Artifact becomes Radiant; T3 Start the game with 3 random (4) cost traps.

#### Goat Truther, Encounter-T11,12, Epic, Sovereigns, #18

110,120 HP

Artifacts
- Overpowering Aura
- Regenerating Deck
- Honest Work, Artifact, Common, Sovereigns, #A18.1
  Start of Game: Your opponent Discovers one of their Obtainable Artifacts. It’s disabled.
  ~~~
  Start of Game: Your opponent Discovers one of their Obtainable Artifacts. That one is preserved, the others are disabled.
- Bootstraps, Artifact, Unobtainable, Sovereigns, #A18.2
  Start of Game: Your opponent Discovers one of their Obtainable Artifacts. Disable every single other Obtainable Artifact they own.
  ~~~
  Start of Game: Your opponent disables every single Obtainable Artifact they own.

Custom Card / Boss Specific Tokens: None

Cards: 4x Scapegoat, 2x Blue Eyes White Felinor, 2x The True Sheep, 2x Jlockeed’s Evil Blueprints, 2x Sheeople,
1x Take Em Upstate, 1x Golly Bob Howdy, 1x Legacy: Rush Token Farm, 1x Lava Golem, 1x Trigor, 1x Prototype X-1,
1x Foreshadow, 1x Eclipse, 1x Nature Titan

Opening Hand: Always starts with a Scapegoat and Blue Eyes White Felinor. Custom Behavior: None.

Difficulty Changes: T2 Honest Work becomes Radiant; T3 Lose Honest Work, gains Bootstraps.

### Elite Encounters

| Name | # | Tiers | Rarity | Notes / Theme |
| --- | --- | --- | --- | --- |
| (open) | 33 | 1 | | |
| (open) | 34 | 2 | | |
| (open) | 35–37 | 3,4 | | |
| (open) | 38–39 | 6,7 | | |
| Void Crevasse | 40 | 8,13 | Mythic | Terminus Flavored Loot, No threats |
| (open) | 41–42 | 8,9 | | |
| (open) | 43–44 | 11,12 | | |
| (open) | 45–46 | 13 | | |
| (open) | 47–48 | 14 | | |

### Mini-Bosses

| Name | # | Tiers | Rarity | Notes / Theme |
| --- | --- | --- | --- | --- |
| Dr. Seven | 49 | 5 | Rare | 7/7, Tempo |
| (open) | 50–52 | 5 | | |
| Shmen Shrode | 53 | 5,10 | Legendary | You’re playing Marvel Snap now |
| (open) | 54–56 | 5,10 | | |
| (open) | 57–60 | 10 | | |

### Bosses

| Name | # | Tiers | Rarity | Notes / Theme |
| --- | --- | --- | --- | --- |
| (open) | 61 | 15 | Legendary | |
| KY, Knowledge’s End | 62 | 15 | Legendary | KY, CN, Meditative |
| The Shadow Board | 63 | 15 | Legendary | Jlockheed, Mindustrial |
| (open) | 64 | 15 | Mythic | |

### The encounter template

```
[name], <Encounter|Elite-Encounter|Mini-Boss|Boss>-TX, [Rarity], Sovereigns, #XX
10 HP
Artifacts
  [unobt], Artifact, Unobtainable, Sovereigns, Boss Aura, #OX
  [name], Artifact, Common, Sovereigns, #AX
Custom Card / Boss Specific Tokens
Cards
Opening Hand: Random
Custom Behavior: None
Difficulty Changes: TX As prescribed; TY …
```
