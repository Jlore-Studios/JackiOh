# Battlegrounds content candidates

Everything here is a starting value. The JSON files beside this one hold the full fields; this page is the readable version.

## Rules the content assumes

The numbers and texts below are only right if these hold. Each needs a ruling before cards are built.

1. **Combat runs on a copy of the board.** Stat gains, deaths, steals, transforms and Radiants made in combat end with it, and the next round starts at full Health. Exponent, Ravager, Wasp and Miss Mrow would all break otherwise.
2. **End of turn** runs when the shop closes. **Start of combat** is new wording; the scripts marked "as is, new timing" run their printed Cry, Start of turn or End of turn hook at that point.
3. **Neither hero is on the combat board.** Many printed scripts hit "a random enemy" or "all enemies", heroes included. Those pools must hold Units only.
4. **Flying and Evasive mean "attacked last".** As printed, only Flying or Ranged Units can attack a Flying Unit and nothing can attack an Evasive one, so one of them left alone forces a tie. Here others attack them once nothing else is left.
5. **Rush and Charge** matter only for a Unit summoned during combat: it attacks at once.
6. **Lifesteal** heals the Unit itself, since the hero is not there.
7. **Burn** ticks once, after its side's turn to attack (R9253001). **Freeze** costs a Unit its next attack. Nothing in this pool applies Toxic.
8. **Trample** does nothing here, since there is no hero behind the target: Mulch Muncher has Cleave instead.
9. **Starship.** Pieces that die fuse at their Battlegrounds stats, without what they gained. The Starship waits off the board and launches free when your last Unit dies. It works once a combat (R9253000).
10. **Summoned copies** never count toward a triple and sell for 0. Otherwise Duplicating Felinors gives a triple in two buys.
11. **A Radiant** has double the Battlegrounds stats and, by default, its printed Radiant text. Every card already has that face and its art.
12. **A combat report.** A few cards act in the next shop on what happened in the fight (who died, how many, who won): Spark Plug, Felinor Forager, Scrap Prototype, Shadowstep, Insurance Fraud, Nine-Lives Accountant, Scandalous Top Hat, and the augments Last Words, Cull, Recycling Initiative and Hostile Takeover. The fight must hand the shop those facts.
13. **"Created"** must be set on every Unit summoned in combat, for Assault Mainframe.

## Stats scale

JackiOh prints far more stats per mana than Hearthstone. The median printed Attack + Health is 4 at (1), 8 at (2), 9 at (3) and 13 at (4). Bodies with no text are bigger still: Mr. Vanilla is 4/4 for (1), Greaser 7/7 for (2), Genn 14/14 for (4), about two to three times Hearthstone's. So printed stats do not map onto tiers. Every Unit was placed by worth and then given stats for its tier:

| Tier | Units | Average Attack + Health |
|---|---|---|
| 1 | 16 | 3.9 |
| 2 | 20 | 5.0 |
| 3 | 22 | 6.0 |
| 4 | 22 | 8.5 |
| 5 | 18 | 10.3 |
| 6 | 12 | 13.3 |

## The five tribes

Two are new to this mode. Both match how the cards are already drawn: the art direction files group nearly the same cards as "Beasts and monsters", "Ships and fleets" and "Starship modules".

### Human (existing, 20 Units + 1 new)

Ordinary people who are dangerous in a group. **Play pattern:** Buff the whole tribe, hold a Taunt line, share Divine Shield, and finish with Poisonous for everyone.

- **Enablers:** Personal Trainer, Arg Arg Defender, Selfless Protector
- **Scalers:** Joon Juicer, Bloodforged Crusader, Ravager
- **Payoffs:** Human Harbinger, Siva 2, Radiant Saintess
- **Members:** Spikey Steven (T1), Personal Trainer (T1), Intrepid Initiate (T1), The Trickster (T1), Right-house defender (T2), Arg Arg Defender (T2), Knife Juggler (T2), Cosplayer (T2), Group leader (T3), Arm of the Jempire (T3), Joon Juicer (T4), Ravager (T4), Selfless Protector (T4), Human Harbinger (T5), Bloodforged Crusader (T5), Rush Token Boss (T5), Starfleet Commander (T5), Siva 2 (T6), Radiant Saintess (T6), Felinor Fiender (T6)
- **New:** Neighborhood Watch

### Felinor (existing, 19 Units + 1 new)

Cats that will not stay dead. **Play pattern:** Trade small bodies, refill lanes through Death and Reborn, steal the best enemy Unit.

- **Enablers:** 𓃠, Duplicating Felinors, Growing Felinor
- **Scalers:** Cosplayer, Right-Hand Felinor, Felinor Flagbearer
- **Payoffs:** Shrinking Felinor, Felinor Commander, Felinor Fiender
- **Members:** Duplicating Felinors (T1), 𓃠 (T1), Felinor Forager (T1), Cosplayer (T2), Right-Hand Felinor (T2), Tubbs (T2), Felinor Containment Chamber (T2), Growing Felinor (T3), Recurring Felinor (T3), Sentient Cat Ears (T3), Felinor Flagbearer (T4), Guerilla Felinor (T4), GIGA Felinor (T4), Paltry Felinor (T4), Shrinking Felinor (T5), "Miss" Mrow (T5), Felinor Reanimator (T5), Felinor Fiender (T6), Felinor Commander (T6)
- **New:** Nine-Lives Accountant

### Plagiarized (existing, 19 Units + 2 new)

Knock-off machines that improve while nobody is looking. **Play pattern:** Survive the early rounds, grow every shop, come back by Reborn, copy what the enemy built.

- **Enablers:** Plagiarized: Patient Machine, Plagiarized: Crash Test Dummy, Plagiarized: Glitch Specter
- **Scalers:** Plagiarized: Seedling Mind, Plagiarized: Emergent Mind, Plagiarized: Gestalt
- **Payoffs:** Plagiarized: Loopback, Who Returns, Plagiarized: Phoenix Protocol, Plagiarized: Model Collapse
- **Members:** Plagiarized: Scrap Prototype (T1), Plagiarized: Crash Test Dummy (T1), Plagiarized: Patient Machine (T1), Plagiarized: Seedling Mind (T2), Plagiarized: Evolutionary Loop (T2), Plagiarized: Glitch Specter (T2), Plagiarized: Spark Plug (T3), Plagiarized: Cluster Drone (T3), Plagiarized: Revenant Process (T3), Plagiarized: Mirror Firewall (T3), Plagiarized: Overparameterized (T3), Plagiarized: Exponent (T4), Plagiarized: Gestalt (T4), Plagiarized: Emergent Mind (T4), Plagiarized: Loopback, Who Returns (T5), Plagiarized: Copycat Drone (T5), Plagiarized: Assault Mainframe (T5), Plagiarized: Phoenix Protocol (T6), Plagiarized: Model Collapse (T6)
- **New:** Plagiarized: Group Project, Plagiarized: Version History

### Fleet (Battlegrounds-only, 20 Units + 2 new)

Ships, and the parts that become one. **Play pattern:** Field Starship Pieces, lose them, and win with the Starship built from the wreckage.

- **Enablers:** More Padding, Shield Booster, Spacemine
- **Scalers:** Ultra Capacitor, RR-5000, Starport
- **Payoffs:** Starfleet Commander, Splicing Matrix, Paragon-X
- **Members:** More Padding (T1), Ultralight Chassis (T1), Shield Booster (T1), Felinor Containment Chamber (T2), Spacemine (T2), Flaming Rounds (T2), Shield Amplifier (T2), Stratos (T2), Servo Surge (T3), Ultra Capacitor (T3), Hull Booster (T3), RR-5000 (T4), Reality Stabilizer (T4), Overdrive Module (T4), Starport (T4), Starfleet Commander (T5), Trila 3 (T5), Paragon mk2 (T5), Splicing Matrix (T6), Paragon-X (T6)
- **New:** Salvage Tug, Keel Layer

### Beast (Battlegrounds-only, 20 Units + 3 new)

Everything with teeth. **Play pattern:** Attack first, grow on kills, attack again.

- **Enablers:** A Wee Whelp, Boulder Fist Ogre, Direwolf
- **Scalers:** Corpse Eater, Krul, Mulch Muncher
- **Payoffs:** Carnivorous Cube, High Evolutionary, Blackclaw
- **Members:** A Wee Whelp (T1), Jewelosco Scarab (T1), Sheeople (T1), Boulder Fist Ogre (T2), Space Invader (T2), Lone Drifter (T2), Corpse Eater (T3), Vicious Fledgeling (T3), Direwolf (T3), Moths to the Flame (T3), The Propagation's Wasp (T4), Rampaging Rhino (T4), Recessive Replicators (T4), Gargantuar (T4), Krul (T5), Carnivorous Cube (T5), Twin Tyrant (T5), Mulch Muncher (T5), High Evolutionary (T6), Blackclaw (T6)
- **New:** Litter Runt, Alpha's Understudy, Apex Committee

**Mindustrial is not one of the five.** Its Units would work, but nearly all are Ranged guns and flyers with no card that names the tribe, and that is the space Fleet fills with a real payoff (the Starship). Swap it for Plagiarized if you prefer a third older tribe.

Tatches the Totem counts as every tribe. Felinor Containment Chamber and Felinor Fiender gain a Felinor tag they do not print.

## Units

"Script" says whether the existing engine script can be reused: as is, as is with a new timing, as is with new data (numbers, keywords or a dropped line), none needed, or NEW.

### Tier 1

| Unit | Tribe | Stats | Text | Change | Script |
|---|---|---|---|---|---|
| Spikey Steven | Human | 4/2 |  | restat | as is |
| Personal Trainer | Human | 2/2 | Cry: Give another friendly Human +1/+1. | restat | as is, new data |
| Intrepid Initiate | Human | 2/2 | The first time you play a tavern spell, gain +2 Attack and Divine Shield. | restat | as is, new data |
| The Trickster | Human | 2/1 | Cry: Your next Trap, Field Trap or Field Spell costs (1) less. | restat | as is, new data |
| Duplicating Felinors | Felinor | 1/2 | Cry: Summon a copy of this. | restat | as is |
| 𓃠 | Felinor | 2/1 | Reborn | rewrite | none needed |
| Felinor Forager | Felinor | 2/1 | Death: Add a Normal Grape to your hand. (Here a 0-gold tavern spell: give a Unit +1 Health.) | rewrite | NEW |
| Plagiarized: Scrap Prototype | Plagiarized | 2/2 | Start of turn: If this died last combat, gain +1/+1. | rewrite | NEW |
| Plagiarized: Crash Test Dummy | Plagiarized | 1/3 | Taunt · Death: Deal 2 damage to a random enemy Unit. | rewrite | NEW |
| Plagiarized: Patient Machine | Plagiarized | 4/4 | Dormant for 1 round. | restat | as is, new data |
| More Padding | Fleet | 3/3 | Starship Piece | as printed | as is |
| Ultralight Chassis | Fleet | 3/1 | Starship Piece, Rush | as printed | as is |
| Shield Booster | Fleet | 2/1 | Starship Piece, Divine Shield, Armor 1 | restat | as is |
| A Wee Whelp | Beast | 2/1 | The first time this destroys a Unit, gain +4/+4. | restat | as is, new data |
| Jewelosco Scarab | Beast | 1/1 | Cry: Discover a Tier 1 tavern spell. | rewrite | NEW |
| Sheeople | Beast | 1/2 | When you sell this, get a Sheep Token. | rewrite | NEW |

### Tier 2

| Unit | Tribe | Stats | Text | Change | Script |
|---|---|---|---|---|---|
| Right-house defender | Human | 1/1 | Can't attack, Taunt, Divine Shield, Reborn | as printed | as is |
| Arg Arg Defender | Human | 2/3 | Cry: Give adjacent Units +1/+1 and Taunt. | as printed | as is |
| Knife Juggler | Human | 2/3 | Pierce · After you summon a Unit, deal 1 damage to a random enemy. | restat | as is |
| Cosplayer | Human, Felinor | 1/2 | Has +1/+1 for each other Felinor or Human on the field. | restat | as is |
| Right-Hand Felinor | Felinor | 1/1 | Cry: If this is to the right of a Unit, give this and that Unit +2/+2. | restat | as is, new data |
| Tubbs | Felinor | 7/8 | Dormant for 2 rounds. | restat | as is, new data |
| Felinor Containment Chamber | Felinor, Fleet | 2/2 | Starship Piece · Death: Summon a Felinor Token with this Unit's Attack and Health. | restat | as is |
| Plagiarized: Seedling Mind | Plagiarized | 1/2 | End of turn: Gain +1/+1. | as printed | as is |
| Plagiarized: Evolutionary Loop | Plagiarized | 2/3 | The first time a friendly Unit dies, gain +2/+2 and Reborn. | as printed | as is |
| Plagiarized: Glitch Specter | Plagiarized | 4/1 | Evasive and First Strike while you have a face-down card. | as printed | as is |
| Spacemine | Fleet | 4/1 | Starship Piece · Death: Deal damage equal to its Attack to a random enemy. | restat | as is |
| Flaming Rounds | Fleet | 3/2 | Starship Piece · Damage also Burns 2. | restat | as is |
| Shield Amplifier | Fleet | 1/2 | Starship Piece, Divine Shield · After this survives an attack, gain +2/+2. | restat | as is |
| Stratos | Fleet | 2/1 | Flying, Ranged | restat | as is |
| Boulder Fist Ogre | Beast | 4/4 | Rush | restat | as is |
| Space Invader | Beast | 2/2 | Start of combat: Summon a copy of this. | as printed | as is, new timing |
| Lone Drifter | Beast | 2/2 | Has +4/+4 while all your Unit zones are full. | restat | as is, new data |
| Chosen by the Sun | – | 2/3 | Divine Shield | restat | as is |
| I'M WILL BE YOUR DOOM | – | 4/7 | Rush · Start of combat: Summon a Ready… I'm for your opponent. | rewrite | NEW |
| Tatches the Totem | All | 2/2 | Counts as every tribe. | rewrite | NEW |

### Tier 3

| Unit | Tribe | Stats | Text | Change | Script |
|---|---|---|---|---|---|
| Group leader | Human | 3/4 | Aura: Your other Units have +1 Attack. | restat | as is |
| Arm of the Jempire | Human | 3/5 | When one of your Taunt Units is attacked, give it +2 Attack. | restat | as is |
| Growing Felinor | Felinor | 1/1 | Death: Summon a Growing Felinor Sr. | as printed | as is |
| Recurring Felinor | Felinor | 3/2 | While this is in your graveyard: When one of your Traps reveals, resummon this. | rewrite | NEW |
| Sentient Cat Ears | Felinor | 2/2 | Equip · The Unit this is Equipped to also counts as a Felinor. | restat | as is, new data |
| Plagiarized: Spark Plug | Plagiarized | 2/3 | Rush · Start of turn: If this attacked last combat, gain 1 gold. | rewrite | NEW |
| Plagiarized: Cluster Drone | Plagiarized | 3/2 | Death: Deal 2 damage to all enemy Units. | as printed | as is |
| Plagiarized: Revenant Process | Plagiarized | 4/2 | Reborn · When this returns by Reborn, gain +3/+3. | as printed | as is |
| Plagiarized: Mirror Firewall | Plagiarized | 2/6 | Taunt · After this is attacked, deal damage to the attacker equal to the damage this took. | as printed | as is |
| Plagiarized: Overparameterized | Plagiarized | 5/5 | Costs (1) less gold for each other friendly Plagiarized Unit, down to (0). | rewrite | NEW |
| Servo Surge | Fleet | 3/3 | Starship Piece, Windfury | restat | as is |
| Ultra Capacitor | Fleet | 2/3 | Starship Piece · When launched, your Starship gains +2/+2 for each other Starship Piece fused into it. | restat | as is, new data |
| Hull Booster | Fleet | 3/3 | Starship Piece, Armor 2 | restat | as is |
| Corpse Eater | Beast | 2/3 | Whenever another friendly Beast dies, gain +2/+2. | rewrite | NEW |
| Vicious Fledgeling | Beast | 3/3 | After this destroys a Unit, gain a random combat keyword. | rewrite | NEW |
| Direwolf | Beast | 4/2 | Rush, Frenzy, First Strike | restat | as is |
| Moths to the Flame | Beast | 1/9 | Pierce · Start of combat: All enemy Units attack this. | restat | as is, new timing |
| Nuestro hogar, nuestras tumbas | – | 2/3 | Taunt, Reborn | rewrite | none needed |
| Flame Tongue Totem | – | 0/4 | Aura: Adjacent Units have +2 Attack. | restat | as is, new data |
| The Banisher | – | 2/2 | Whenever this damages a Unit, exile that Unit. | restat | as is |
| Midrange Menace | – | 4/5 | Taunt · The first time this falls below half Health, heal it to full. | rewrite | NEW |
| Gatling Pea | – | 2/4 | Armor 1 · Start of combat: Deal 1 damage to a random enemy Unit. · End of turn: This damage permanently goes up by 1. | rewrite | NEW |

### Tier 4

| Unit | Tribe | Stats | Text | Change | Script |
|---|---|---|---|---|---|
| Joon Juicer | Human | 3/5 | End of turn: Give the Unit to the right of this +2/+2. | rewrite | NEW |
| Ravager | Human | 4/5 | Rush · After this destroys a Unit, gain +3/+3. | restat | as is, new data |
| Selfless Protector | Human | 3/1 | Death: Give your Units Divine Shield. | restat | as is |
| Felinor Flagbearer | Felinor | 3/3 | Aura: Your other Felinors have +1/+1. · Death: Summon a Felinor Flagbearer Prime. | rewrite | NEW |
| Guerilla Felinor | Felinor | 4/5 | Start of combat: Deal 6 damage randomly split among enemy Units. | restat | as is, new timing |
| GIGA Felinor | Felinor | 5/9 | Cleave | rewrite | NEW |
| Paltry Felinor | Felinor | 2/2 | Death: Summon a random (2) Cost Unit. | rewrite | NEW |
| Plagiarized: Exponent | Plagiarized | 4/4 | Divine Shield · Start of combat: Double its Attack. | restat | as is, new timing |
| Plagiarized: Gestalt | Plagiarized | 2/2 | Cry: Fuse another friendly Plagiarized Unit into this. | rewrite | NEW |
| Plagiarized: Emergent Mind | Plagiarized | 3/3 | End of turn: Gain +1/+1 for each card you played this shop. | rewrite | NEW |
| RR-5000 | Fleet | 2/4 | Starship Piece, Ranged · End of turn: Gain +2 Attack. | restat | as is, new timing |
| Reality Stabilizer | Fleet | 3/8 | Starship Piece, Immutable, Taunt | restat | as is |
| Overdrive Module | Fleet | 4/4 | Starship Piece, Reborn | rewrite | none needed |
| Starport | Fleet | 2/6 | Starship Piece · End of turn: Add a random Starship Piece of your tavern tier or lower to your hand. | rewrite | NEW |
| The Propagation's Wasp | Beast | 2/3 | After this attacks, summon a copy of this and gain Flying. | restat | as is |
| Rampaging Rhino | Beast | 4/7 | Rush, Windfury | rewrite | none needed |
| Recessive Replicators | Beast | 4/4 | The first time a friendly Unit dies, gain “Death: Resummon that Unit.” | as printed | as is |
| Gargantuar | Beast | 8/9 | After this attacks, Freeze this. · The first time this falls below half Health, summon an Imp. | restat | as is |
| 4-mana 7/7 | – | 7/7 |  | rewrite | NEW |
| Jilliax | – | 3/3 | Rush, Taunt, Lifesteal, Divine Shield | restat | as is |
| Keymaster Keenus | – | 2/2 | Equip · Cry: Gain 3 random combat keywords. | rewrite | NEW |
| Nurse Cleaver | – | 3/5 | Rush, Cleave, Lifesteal | restat | as is |

### Tier 5

| Unit | Tribe | Stats | Text | Change | Script |
|---|---|---|---|---|---|
| Human Harbinger | Human | 5/6 | Taunt · Aura: Your other Humans have +2/+2. · Death: Summon a Human Harbinger Prime. | rewrite | NEW |
| Bloodforged Crusader | Human | 3/4 | Cry: For the rest of the game, your Humans have +1/+1. | rewrite | NEW |
| Rush Token Boss | Human | 4/7 | Start of combat: Summon a Rush Token. Each attacks a random enemy Unit. | restat | as is, new timing |
| Starfleet Commander | Human, Fleet | 5/6 | First Strike · Your Starship launches as soon as it has 3 Starship Pieces. | rewrite | NEW |
| Shrinking Felinor | Felinor | 9/9 | Death: Summon a Shrinking Felinor with this Unit's base stats −3/−3. | as printed | as is |
| "Miss" Mrow | Felinor | 1/1 | Can't attack · Death: Steal the Unit that destroyed this. | as printed | as is |
| Felinor Reanimator | Felinor | 3/5 | Death: Resummon the first 2 Felinors that died this combat, except Felinor Reanimators. | rewrite | NEW |
| Plagiarized: Loopback, Who Returns | Plagiarized | 5/5 | Reborn · When this returns by Reborn, gain +3/+3 and Reborn, up to 3 times a combat. | restat | as is, new data |
| Plagiarized: Copycat Drone | Plagiarized | 4/4 | Start of combat: Transform this into a copy of the enemy Unit with the highest Attack. | rewrite | NEW |
| Plagiarized: Assault Mainframe | Plagiarized | 4/8 | Taunt · Aura: Your Created Units have +2/+2. | restat | as is |
| Trila 3 | Fleet | 6/5 | Starship Piece, Windfury, Ranged | restat | as is |
| Paragon mk2 | Fleet | 7/2 | Charge, Flying, Ranged, Divine Shield | restat | as is |
| Krul | Beast | 2/10 | Rush, Windfury, Frenzy · After this attacks, gain +1 Attack. | restat | as is |
| Carnivorous Cube | Beast | 4/6 | Cry: Tribute another friendly Unit and remember it. · Death: Summon 2 copies of it. | as printed | as is, new data |
| Twin Tyrant | Beast | 5/9 | Start of combat: Deal 4 damage to two different random enemy Units. | restat | as is, new timing |
| Mulch Muncher | Beast | 4/4 | Cleave · Has +1/+1 for each tavern spell you've played this game. | rewrite | NEW |
| Unan | – | 2/14 | Armor 1 · Aura: Lethal damage your other Units would take is redirected to this. | restat | as is |
| Armory | – | 0/7 | Can't attack · Aura: Your other Units have Armor +2. | rewrite | NEW |

### Tier 6

| Unit | Tribe | Stats | Text | Change | Script |
|---|---|---|---|---|---|
| Siva 2 | Human | 6/7 | Aura: Your Humans have Poisonous. | restat | as is |
| Radiant Saintess | Human | 3/3 | Death: Make your other Units Radiant. | restat | as is |
| Felinor Fiender | Human, Felinor | 5/7 | Also has the stats of all your Felinors. | as printed | as is |
| Felinor Commander | Felinor | 7/7 | Aura: Your Felinors have +2/+2. · Start of combat: Fill your board with Felinor Tokens. | rewrite | NEW |
| Plagiarized: Phoenix Protocol | Plagiarized | 7/7 | Reborn · Start of combat: Give your other Units Reborn. | as printed | as is, new timing |
| Plagiarized: Model Collapse | Plagiarized | 8/8 | Start of combat: Give enemy Units −3/−3, to a minimum of 1 Health. | rewrite | NEW |
| Splicing Matrix | Fleet | 4/4 | Starship Piece · When launched, summon a copy of its Starship. | restat | as is |
| Paragon-X | Fleet | 10/3 | Immutable, Immune to Spells, Evasive, Charge, Flying, Ranged, Divine Shield | restat | as is, new data |
| High Evolutionary | Beast | 7/7 | Start of combat: Double the Attack and Health your Beasts have gained. | rewrite | NEW |
| Blackclaw | Beast | 6/16 | Armor 3 · Damage Burns. | rewrite | NEW |
| Z'Zoth | – | 6/8 | Start of combat: Trigger each friendly Unit's Death. | rewrite | NEW |
| A'Zoth | – | 8/6 | End of turn: Trigger the Cry of each adjacent Unit, with random targets. | rewrite | NEW |

## Backrow

### Traps (one combat, then gone)

| Card | Tier | Gold | Text | Change | Script |
|---|---|---|---|---|---|
| Explosive Trap | 1 | 1 | Reveals when an enemy Unit attacks: Deal 2 damage to all enemy Units. | rewrite | battlegrounds-044 |
| Plagiarized: False Positive | 1 | 1 | Reveals when an enemy Unit attacks: Cancel the attack and Freeze the attacker. | as printed | as is |
| Plagiarized: Honeypot Protocol | 2 | 1 | Reveals when an enemy Unit attacks: Summon a Decoy Server. Redirect the attack to it. | as printed | as is |
| Pocket Peptides | 2 | 1 | Reveals when a friendly Unit would die in combat: Cast CN Peptides on it. | as printed | as is |
| Prepare For Liftoff | 2 | 1 | Reveals when one of your Starship Pieces dies: Launch your Starship. | rewrite | battlegrounds-045 |
| Traitorous Blood | 3 | 2 | Reveals when an enemy Unit with an adjacent Unit attacks: Redirect the attack to that adjacent Unit. | as printed | as is |
| Plagiarized: Redundant Copy | 3 | 2 | Reveals when a friendly Unit dies: Summon a copy of it. | as printed | as is |
| Plagiarized: Swarm Shield | 3 | 2 | Reveals when an enemy Unit attacks: Summon three Workers. Give them Taunt. | as printed | as is |
| Plagiarized: Overflow Error | 3 | 2 | Reveals when your third Unit dies in a combat: Deal 3 damage to all enemy Units. | rewrite | battlegrounds-046 |
| Groom Shroom | 4 | 2 | Reveals when your last Unit dies: Fill your board with Felinor Tokens. Give them Taunt and +1/+1. | rewrite | battlegrounds-047 |
| Sheepish | 4 | 2 | Reveals when an enemy Unit attacks: After the attack, transform the attacker into a Sheep Token. | rewrite | battlegrounds-048 |
| Final Gambit | 4 | 2 | Reveals when your last Unit dies: Destroy the Unit that destroyed it. | rewrite | battlegrounds-049 |
| Aerelret | 5 | 2 | 30% chance to reveal when an enemy Unit attacks: Summon 2 Paragon mk1s. The attack goes on. | rewrite | battlegrounds-050 |
| Shadowstep | 5 | 2 | Reveals when a friendly non-Token Unit dies: Add a plain copy of it to your hand after the combat. | rewrite | battlegrounds-051 |
| Unlicensed Experimentation | 5 | 2 | Reveals when your first non-Token Unit dies: Fuse it onto a random friendly Unit for this combat. | rewrite | battlegrounds-052 |
| Doom Shroom | 6 | 2 | Crater · Reveals when your last Unit dies: Exile all Units. | rewrite | battlegrounds-053 |
| My Pawn | 6 | 2 | Reveals when your last Unit dies: Steal the enemy Unit with the highest Attack for this combat. | rewrite | battlegrounds-054 |

### Field Spells and Field Traps (permanent)

| Card | Tier | Gold | Text | Change | Script |
|---|---|---|---|---|---|
| Bread and Butter (Field Trap) | 1 | 3 | Left out: the gold left as a shop closes is gone before the warband is built, so nothing could count it. | – | none |
| Mana Well | 2 | 4 | Start of turn: Gain 1 gold. | restat | as is, new timing |
| Suppressive Aura | 2 | 3 | Aura: All Units have −1/−1. | as printed | as is |
| Force Projector | 2 | 3 | Aura: The first 5 damage your Units would take each combat is nullified. | restat | as is, new data |
| Rush Token Farm | 3 | 4 | Start of combat: Summon a Rush Token. | as printed | as is, new timing |
| Tyrant's Monocle | 3 | 4 | Aura: Your Units have Crit +25. | as printed | as is |
| Tesla (Field Trap) | 3 | 4 | Reveals when an enemy Unit is summoned, once each combat: Deal 4 damage to it. | rewrite | battlegrounds-055 |
| Plagiarized: Compute Cluster | 4 | 5 | End of turn: Give 2 random friendly Units +1/+1. | rewrite | battlegrounds-056 |
| Joint Filing | 4 | 4 | Aura: Your Start of combat and End of turn effects trigger an additional time. | rewrite | as is, its passive in the shop |
| Level Up! | 5 | 5 | After a friendly Unit attacks, if it destroyed an enemy Unit, it becomes Radiant. | as printed | as is |
| Double Counting | 5 | 5 | Aura: Your Cry and Death effects trigger an additional time. | rewrite | as is, its passive in the shop |
| Corpse Recycler | 5 | 5 | The first 2 times a friendly non-Token Unit dies each combat, summon a Rush Token. | rewrite | battlegrounds-057 |
| Siphon Squad (Field Trap) | 6 | 5 | Start of combat: Reveal. · Aura: Enemy Units have −X Attack, where X is their number. | restat | battlegrounds-058 |
| Jlockeed's Weapons | 6 | 5 | Aura: Your Units have +1 Attack, Rush and First Strike. | as printed | as is |

## Tavern spells

| Spell | Tier | Gold | Kind | Text |
|---|---|---|---|---|
| The Coin | 1 | 0 | economy | Gain 1 gold this turn. |
| Fortify | 1 | 1 | buff | Give a Unit +3 Health and Taunt. |
| Adorable Infestation | 1 | 1 | buff | Give a Unit +1/+1. Add a Felinor Token to your hand. |
| Rapid Replenish | 1 | 2 | shop | Your next 3 refreshes this turn cost (0). |
| Freeze Ray | 2 | 1 | next combat | Next combat: Freeze the enemy's highest-Attack Unit and the Units adjacent to it. |
| Friend of Felinors | 2 | 1 | next combat | Next combat: Fill your empty lanes with Felinor Tokens. |
| Rewind | 2 | 2 | buff | Trigger the Cry of one of your Units. |
| Scandalous Top Hat | 2 | 1 | buff | Give a Unit +1/+1 and "Death: Add a Scandalous Top Hat to your hand." A Unit wears only one. |
| Plastic Surgery | 3 | 3 | buff | Give a Unit +2/+2 and 1 random combat keyword. |
| New Wraps | 3 | 2 | buff | Give a Unit Reborn. |
| Jelly Bean Crumb | 3 | 3 | buff | Make a friendly Tier 1 Unit Radiant. |
| KY's Private Tutor | 3 | 4 | discover | Choose a friendly Unit. Discover a Unit of its tribe, of your tavern tier or lower. |
| Short Term Loan | 3 | 0 | economy | Gain 3 gold. Next turn, you start with 4 less. |
| Jlockeed's Shipbuilding Grant | 3 | 4 | economy | Add 2 random Starship Pieces of your tavern tier or lower to your hand. |
| Tireless Cultivation | 3 | 2 | shop | Transform a friendly Unit into a random Unit one tier higher. It keeps its stat gains. |
| Book of Stats | 4 | 3 | buff | Give a Unit +4/+4. |
| Zephrys | 4 | 3 | discover | Discover the perfect Unit. (Each option completes a pair or shares a tribe with your board.) |
| Grubby Gloves | 4 | 3 | shop | Add a plain copy of a random Unit from your last opponent's board to your hand. |
| Fortify Flesh | 4 | 3 | hero | Your hero gains a random 3 to 6 Armor. |
| Hit Job | 5 | 4 | next combat | Next combat: Destroy a random enemy Unit at the start. |
| Adaptive Growth | 5 | 4 | buff | Give all your Units +2/+2. |
| Jogg's Box | 5 | 5 | shop | Cast 4 random tavern spells, on random friendly targets. |
| Glowy Jelly Bean | 6 | 7 | buff | Make a friendly Tier 4 or lower Unit Radiant. |
| Craft a Card | 6 | 8 | discover | Left out: a fused card has two cards' scripts, and a warband's Unit names one. |

## Heroes

The first six are the existing hero portraits; the rest are recurring characters who would need a portrait crop. Bob is left out on purpose: he is the obvious shopkeeper.

| Hero | Armor | Power | Gold | Text | Supports |
|---|---|---|---|---|---|
| Mr. Vanilla | 5 | No Notes | 1 | Vanilla a friendly Unit that has text. It keeps what it gained. Then give it +3/+3. | stats / tempo |
| Gary the Gambler | 4 | Six Flips | 1 | Flip a coin 4 times. A friendly Unit gains +1 Attack per heads and +1 Health per tails. | stats / single carry |
| Tempo Timmy | 5 | First! | passive | In combat, you attack first and your leftmost Unit has First Strike. | aggression / streaks |
| Big D-fender | 5 | Hold the Line | passive | Your Taunt Units have +1 Attack and Armor 1. | Taunt |
| Duplicating Felinors | 3 | Copy Cats | 2 | Add a plain copy of a friendly Tier 3 or lower Unit to your hand. Usable every other turn. | triples / Radiant |
| Jlockeed Shredder-10 | 4 | Two to Everyone | passive | Start of combat: Deal 1 damage to all enemy Units. From round 8, deal 2. | anti-token / Divine Shield |
| KY | 6 | Powers of Two | passive | On rounds 2, 4, 8 and 16, Discover a Unit one tier above your tavern. | planning / high tiers |
| Yile, Acceleration Supremacist | 8 | Already Moving | passive | Raising your tavern's tier costs 2 less gold. Each time you do, lose 2 Health. | fast tiers |
| Silly Silas | 4 | Change Places | 1 | Put a friendly Unit in your shop, then Discover a Unit of its tier or lower that was there. | flexible / Cries |
| J-lease | 6 | EX-pedition | passive | After every 4th refresh, add a random Beast of your tavern tier or lower to your hand. | refreshing / Beasts |
| Jazakus | 6 | Custom Potion | 1 | Discover 1 of 3 Potions for your next combat: your Units have +2 Attack, +3 Health or Pierce. | combat planning |
| Zoomerbin Oomen | 7 | Under the Ramp | 1 | Arm a random Trap of your tavern tier or lower. It is hidden from you too. | backrow |
| Zephrys | 2 | Three Wishes | 0 | 3 times per game: Discover the perfect Unit. (Each option completes a pair or shares a tribe with your board.) | triples / any tribe |
| xxFreshJack | 3 | Own Ship | passive | You start every combat with a Starship holding an X/X More Padding. X is your tavern's tier. | Fleet / last stand |
| Drake Breeder | 8 | Crossbreed | 2 | Choose a friendly Beast: the Beast to its right fuses into it. Usable every third round. | Beasts / fusion |
| Yates | 5 | M-O-U-S-E | passive | Each card you buy gives you one letter you still need from its name: M, O, U, S or E. With all five, Discover a Unit of your tavern tier and start again. | buying many cards |

Changed from the first brief as they were built (#9255):

- **Silly Silas** and **Drake Breeder**: a power aims at one Unit, so the second one comes from a find, or from the lane beside it.
- **Tempo Timmy**, **xxFreshJack**: the same effect in the words of the other texts.
- **J-lease**, **Jazakus**, **Zoomerbin Oomen**, **Drake Breeder**: more Armor (4, 4, 5 and 3 before), since they placed past 5.5 in 2,000 lobbies of bots.

## Augments

**Offer rule:** the three options always come from three different categories, with at most one from economy or streak and at most one tribe option. That makes an all-economy or all-tribe offer impossible. No augment adds "+1 to a tribe count", because no tribe here has a count to reach.

Changed from the first brief as they were built (#9255):

- **Closed for Renovation**: 3 Units instead of 2, since it placed 7.12 in 2,000 lobbies of bots.
- **Honorary Member**, **Dual Citizenship**: picking an augment aims at nothing, so the board says which Unit and which tribes.
- **Anti-oneshot Policy**, **Midlane Menace**: a cap on a hit and an immunity act inside a step of the engine, which knows no augment. Little in the pool freezes, steals or transforms.
- **Bunk Bed**: a second Unit on a lane of the shop's board would touch every rule that reads the board, so it comes from the hand and only for the combat.
- **Double Funeral**: the same words, with the moment named.
- **Last Words**, **Unification Mandate**: the same effect, with the words saying which Units it reaches.

### Silver

| Augment | Category | Rounds | Text |
|---|---|---|---|
| Stimmycheck | economy | 3, 6 | Gain 3 gold now and 3 more next shop. |
| Opening Gambit | combat | 3, 6, 9 | Your leftmost and rightmost Units have First Strike on their first attack each combat. |
| Handyman | combat | 3 | Start of combat: Summon a Wall of Bricks (0/5, Taunt, can't attack) in your first empty lane. |
| Honorary Member | tribe | 3, 6, 9 | Your leftmost Unit counts as every tribe. |
| Toe Insurance | backrow | 3, 6, 9 | The first Trap you buy each shop costs (0). |
| Window Shopping | shop | 3, 6, 9 | Your first 2 refreshes each shop cost (0). |
| Extra Shelf | shop | 3, 6, 9 | Your shops show 1 more Unit. |
| Bench Press | board | 3, 6 | End of turn: Give each Unit in your hand +1/+1. |
| Crash Diet | trade-off | 3 | Your hero loses 8 Health. Add 2 random Tier 3 Units to your hand. |
| Delivery Window | quest | 3, 6 | In 4 rounds, add a random Radiant Tier 3 Unit to your hand. |
| Last Words | on death | 3, 6, 9 | The first Unit on your board to die each combat gives the Units beside it +1/+1 for good. |
| Sore Loser | streak | 3, 6 | After you lose a combat, gain 1 gold next shop. After your third loss in a row, Discover a Unit of your tavern tier, then start counting again. |

### Gold

| Augment | Category | Rounds | Text |
|---|---|---|---|
| Rainy Day Jar | economy | 3, 6 | Keep up to 4 unspent gold between shops. |
| Right of Way | combat | 3, 6, 9 | The first friendly Unit to attack each combat attacks again right away. |
| Anti-oneshot Policy | combat | 3, 6, 9 | In combat, your leftmost Unit has Divine Shield and Armor 2. |
| Dual Citizenship | tribe | 3, 6, 9 | Your Units of your two most fielded tribes count as both. |
| The Usual | tribe | 3, 6, 9 | Each shop, the first Unit shown shares a tribe with your leftmost Unit. |
| Reset the Snare | backrow | 3, 6, 9 | The first Trap that reveals each combat sets itself again once, for that combat. |
| Bulk Discount | shop | 3, 6, 9 | The third Unit you buy each shop costs (0). |
| Midlane Menace | board | 3, 6, 9 | In combat, your Unit in lane 3 has Cleave and +2/+2. |
| All In on Red | trade-off | 3, 6, 9 | Your shops show 2 fewer Units. Every Unit in them has +2/+2. |
| Cull | quest | 3, 6 | After your Units destroy 25 enemy Units, Discover a Tier 6 Unit. |
| Recycling Initiative | on death | 3, 6 | Each time 5 friendly Units have died, add a random tavern spell to your hand. |
| Hot Hand | streak | 3, 6 | After you win a combat, gain 1 gold next shop for each win in a row, up to 3. |

### Prismatic

| Augment | Category | Rounds | Text |
|---|---|---|---|
| Severance Package | economy | 3, 6 | The first Unit you sell each shop sells for gold equal to its tier + 1. |
| One More Chance | combat | 3, 6, 9 | Once each combat, when your last Unit dies, resummon your first Unit that died, with its stats. |
| Hostile Takeover | combat | 3, 6, 9 | After you win a combat, add a plain copy of a random enemy Unit from it, of your tavern tier or lower, to your hand. |
| Unification Mandate | tribe | 3, 6, 9 | Every Unit on your board and in your hand counts as every tribe. |
| Gifted Program | backrow | 3, 6, 9 | Your Field Spells and Field Traps are Radiant. |
| The Back Room | shop | 3, 6, 9 | One Unit in every shop is one tier above your tavern. |
| Selective Breeding | shop | 3, 6 | Tier 3 and lower Units fuse into a Radiant from 2 copies instead of 3. |
| Bunk Bed | board | 3, 6, 9 | In combat, the leftmost Unit in your hand lies beneath your Unit in lane 1 and fights on when that one dies. |
| Deal with the Devil | trade-off | 3, 6 | Halve your hero's Health, rounded up. Your tavern goes up 2 tiers now. |
| Closed for Renovation | quest | 6 | You have no shop next round and the round after. Then add 3 random Tier 6 Units to your hand. |
| Double Funeral | on death | 3, 6, 9 | The first Death you trigger each combat triggers 2 more times, right after that attack. |
| Main Character | streak | 3, 6, 9 | While you are on a winning streak of 2 or more, your shops cost 1 less gold to refresh and every Unit you buy has +2/+2. |

Named after an existing card on purpose: Stimmycheck, Midlane Menace, Cull, Recycling Initiative, Gifted Program, Selective Breeding, Deal with the Devil.

## New cards (16, all Battlegrounds-only)

| Card | Type | Tribe | Tier | Gold | Stats | Text | Gap it fills |
|---|---|---|---|---|---|---|---|
| **NEW** Litter Runt | Unit | Beast | 2 | 3 | 1/2 | Death: Summon two 1/1 Runts. | Beasts had nothing that dies cheaply for Corpse Eater to feed on. |
| **NEW** Alpha's Understudy | Unit | Beast | 3 | 3 | 2/3 | After you play another Beast, give it and this +1/+1. | Beasts had no reason to be bought together: no existing card names the group. |
| **NEW** Apex Committee | Unit | Beast | 5 | 3 | 5/6 | After a friendly Beast destroys a Unit, your Beasts gain +2/+1. | A tribe-wide payoff for killing, before tier 6. |
| **NEW** Salvage Tug | Unit | Fleet | 3 | 3 | 2/3 | Starship Piece · Cry: Discover a Starship Piece of your tavern tier or lower. | No existing Fleet Cry works in a shop. |
| **NEW** Keel Layer | Unit | Fleet | 5 | 3 | 4/6 | Your Starship Pieces keep their stat gains when they fuse into your Starship. | By the existing rule a piece fuses at its base stats, so shop buffs are lost. |
| **NEW** Plagiarized: Group Project | Unit | Plagiarized | 4 | 3 | 3/4 | End of turn: Give your other Plagiarized Units +1/+1. | Every existing Plagiarized Unit scales alone; none helps another. |
| **NEW** Plagiarized: Version History | Unit | Plagiarized | 4 | 3 | 3/4 | When a friendly Unit returns by Reborn, give your Plagiarized Units +2/+2. | Ties the Reborn half of the tribe to the growing half. |
| **NEW** Neighborhood Watch | Unit | Human | 4 | 3 | 3/5 | When a friendly Unit loses Divine Shield, give your Humans +2 Attack. | Humans give out Divine Shield (Selfless Protector) with nothing paying for it. |
| **NEW** Nine-Lives Accountant | Unit | Felinor | 5 | 3 | 4/5 | After every 9th friendly Unit dies, give your Felinors +2/+2 for good. | Felinors die a lot but had no lasting growth. |
| **NEW** Coupon Clipper | Unit | – | 3 | 3 | 2/3 | After you cast a tavern spell, gain +1/+2. | Middle step between Intrepid Initiate and Mulch Muncher for spell boards. |
| **NEW** Exchange Student | Unit | – | 5 | 3 | 4/4 | End of turn: Give a random friendly Unit of each tribe +2/+2. | No payoff for mixed boards, which every other tribe card punishes. |
| **NEW** Surprise Audit | Trap | – | 4 | 2 | – | Reveals at the start of combat: Halve the enemy's highest Attack, rounded up. | Only Crop Dusting fires at the start, and Plague Counters do nothing here. |
| **NEW** Insurance Fraud | Trap | – | 3 | 1 | – | Reveals when your last Unit dies: If you lose the combat, gain 1 gold next shop for each of your Units that died, up to 4. | No backrow card helps a player who is behind. |
| **NEW** Motion Sensor | Field Trap | – | 2 | 3 | – | Reveals when an enemy Unit attacks, once each combat: Deal 3 damage to it before it hits. | Of the existing Field Traps only Segment answers an attack, and only a Ranged one. |
| **NEW** Frequent Buyer Card | Field Spell | – | 2 | 3 | – | After every 5th Unit you buy, add a random Unit of your tavern tier or lower to your hand. | Existing economy fields all make mana, cards in hand or a deck. |
| **NEW** Rain Check | Spell | – | 1 | 1 | – | Choose a Unit in the shop. It is in your next shop too, for 1 less gold. | No existing Spell can touch a shop, and it helps a broke turn. |

## Test these first

- **The Propagation's Wasp:** its script copies buffs too, so a buffed Wasp can fill the board with copies.
- **Double Counting** with Carnivorous Cube, Recessive Replicators or Selfless Protector.
- **Siva 2** (every Human Poisonous) with Right-house defenders and Divine Shield.
- **Growing Felinor:** four bodies from one tier-3 card.
- **Phoenix Protocol** beside Loopback and Version History.
- **Zoomerbin Oomen's power:** a cheap random Trap every turn, in a mode where Traps last one combat.

## Decisions still open

- Worker and Decoy Server, summoned by Swarm Shield and Honeypot Protocol, are tokens of the Infinite Assault set. The Felinors vs Humans cards already summon them, so they are used here too.
- Groom Shroom, My Pawn, Final Gambit and One More Chance can turn a lost combat into a win or a tie. They change a fight, not a player's Health, but they sit close to "no Trap may prevent an elimination".
- A combat must not end while a Starship, a last-Unit Trap or One More Chance is still waiting to act.
- "Reuses its script" was judged from reading about 40 scripts and the printed text of the rest. None was run in this mode.
- Whether a Field Spell can triple into a Radiant. The JSON gives Radiant text for every backrow card in case it can.
- Whether a GIGA Unit covers backrow lanes too, as it does today. These numbers assume it covers only two Unit lanes.
- Whether Defense Position exists here. These cards assume it does not, and Big D-fender's aura reads Taunt instead.
- What "Buff" can do here. CN Peptides Buffs a Unit seven times, and one possible Buff is a lower mana cost, which means nothing in this mode.
