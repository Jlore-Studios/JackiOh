The designer's list for the Vainglorious set, v5 of 2026-12-14 for tracker #5865 (#1–#91 written out with their tokens, then a list of names with no text yet), verbatim (typos, numbering, escapes and formatting as the designer wrote them; `~~~` separates a base face from its Radiant face); `docs/vainglorious-set.md` reads it card by card, and SPEC and `crates/cards/catalog.json` are the implemented reading, not this file.

```text
# Vainglorious

## Vainglorious Supplementary Balance Changes

* **Card**  
  * Masochism Mask  
    * gets renamed to Anguish Amulet   
  * Churnwalker  
    * gets renamed to Blood Bonder  
    * Gains the “Human” tag

## Vainglorious Mechanics 

* **Cast on Discard**  
  * Like Cast on Draw but when the card is discarded   
  * I think this can retroactively applied to some cards  
* **Heroic**  
  * all heroic cards can be played as normal for their mana cost or as an mighty version of themselves with an additional cost (sometimes its flat mana like embiggen, sometimes its overload, tribute, giving your opponents card etc)  
  * When a heroic card is played you choose from 1 of 3/4 additional effects to add to it  
  * When a heroic card is played in its mighty form you get all 3/4 additional effects   
* **Crit**   
  * Crit X  
    * This card has an X% chance to critically strike. Multiple instances add together. At Crit 100 or higher, it always crits.  
    * A critical strike deals double damage, has Pierce and shows a "\!" on the damage number.  
  * Bad Luck Protection  
    * Rolls start at X/100. Each miss subtracts X from the bottom number until a crit is guaranteed.  
    * A crit resets the roll to X/100.  
  * Lucky X  
    * Roll X extra times and take the best result. Missing every roll counts as one miss.  
    * Chance to crit \= 1 − (1 − current chance)^(X \+ 1\)  
  * Eligibility  
    * Attacks, Activates (that deal damage), Spells, Field Spells ← anything that deals damage can crit  
* **Activate Attack**  
  * An Activate ability that can be used in the place of an attack.  
  * This consumes the attack.  
  * Modifiers that allow attacking multiple times apply to this.

### Misc Changes

* aa

### New Cards 

**(2) Cataclysm Black, Spell, Epic, Vainglorious, \#1**  
Destroy all Units. Discard your hand.  
\~\~\~  
Destroy all enemy Units. Discard your hand.

**(2) Evil Engine, Spell, Common, Vainglorious, \#2**  
**Cast on Discard:** Draw 4\.  
\~\~\~  
**Cast on Discard:** Draw 4\. Reduce the cost of those cards by (2).

**(3) 3-Mans Truther, Unit, Common, Vainglorious, \#3**  
9/9  
**Cast on Discard**  
\~\~\~  
18/18  
**Cast on Discard**  
**Rush**

**(3) Mobile Losers, Spell, CN, Legendary, Vainglorious, \#4**  
Summon the 5 **Mobile Losers**.  
\~\~\~  
Summon the 5 Radiant **Mobile Losers**.

**(1) Top Mobile Loser, Unit, CN, Token, Legendary, Vainglorious, \#4.1**  
1/1  
Only Legendary and Mythic cards can attack this.  
\~\~\~  
2/2  
Only Mythic cards can attack this.

**(1) Jungle Mobile Loser, Unit, CN, Token, Legendary, Vainglorious, \#4.2**  
TBD

**(1) Mid Mobile Loser, Unit, CN, Token, Legendary, Vainglorious, \#4.3**  
TBD

**(1) Support Mobile Loser, Unit, CN, Token, Legendary, Vainglorious, \#4.4**  
TBD

**(1) Bot Mobile Loser, Unit, CN, Token, Legendary, Vainglorious, \#4.5**  
TBD

**(1) Oakheart, Field Spell, Item, Defense-Item, Common, Vainglorious, \#5**  
**Aura**: Your hero has \+10 health.  
\~\~\~  
**Aura**: Your hero has \+20 health.

**(1) Reflex Block, Trap, Item, Defense-Item, Common, Vainglorious, \#6**  
Reveals when your opponent plays a damaging spell  
When your opponent casts a spell your units and hero gain **\+5 Armor** until the of their turn  
\~\~\~  
Reveals when your opponent plays a damaging spell  
When your opponent casts a damaging spell your units and hero gain **\+10 Armor** until the end of your turn

**(3) Metal Jacket, Field Spell, Item, Defense-Item, Rare, Vainglorious, \#7**  
**Aura:** Your hero and units have **\+2 Armor,** your hero takes 15% less damage from all sources  
\~\~\~  
**Aura:** Your hero and units have **\+4 Armor,** your hero takes 30% less damage from all sources

**(4) Aegis, Field Spell, Item, Defense-Item, Epic, Vainglorious, \#8**  
**Aura:** Your units and hero are immune to spells  
\~\~\~  
**Aura:** Your units and hero are immune to spells; the first spell your opponent plays each turn is Countered

**(3) Slumbering Husk, Field Spell, Item, Defense-Item, Rare, Vainglorious, \#9**  
**Aura:** Your units and hero cannot take more than 60% of their max health in one hit *{if they do they take 60% damage rounded down}*  
\~\~\~  
**Aura:** Your hero and units cannot take more than 40% of their max health in one hit *{if they do they take 60% damage rounded down}*

**(2) Lifespring, Field Spell, Item, Defense-Item, Rare, Vainglorious, \#10**  
**End of turn** heal your hero and units that have taken no damage since your last turn for 40% of their missing Health *{i.e., opponent did not deal damage to them on their last turn and you dealt no damage to them on your current turn}*  
\~\~\~  
**End of turn** heal your hero and units that have taken no damage since your last turn for 50% of their Max Health *{i.e., opponent did not deal damage to them on their last turn and you dealt no damage to them on your current turn}*

**(4) Fountain of Renewal, Field Spell, Item, Defense-Item, Epic, Vainglorious, \#11**  
**End of turn** heal your hero and units that have taken no damage since your last turn for 40% of their missing Health *{i.e., opponent did not deal damage to them on their last turn and you dealt no damage to them on your current turn}*  
**Activate:** Heal your units and hero for 40% of their missing Health, has an extra turn cooldown  
\~\~\~  
**End of turn** heal your hero and units that have taken no damage since your last turn for 50% of their Max Health *{i.e., opponent did not deal damage to them on their last turn and you dealt no damage to them on your current turn}*  
**Activate:** Heal your units and hero for 50% of their max Health, has an extra turn cooldown

**(2) Atlas Pouldron, Field Spell, Item, Defense-Item, Rare, Vainglorious, \#12**  
**Aura:** Your hero and units have **\+1 Armor**  
**Activate 1:** Freeze a unit  
\~\~\~  
**Aura:** Your hero and units have **\+2 Armor**  
**Activate 2:** Freeze a permanent

**(2) Capacitor Plate, Field Spell, Item, Defense-Item, Rare, Vainglorious, \#12**  
**Tradable**  
**Aura:** Your heals are 50% stronger; healing a unit gives them rush until end of turn  
\~\~\~  
**Tradable**  
**Aura:** Your heals are 100% stronger; healing a unit gives them rush and windfury until end of turn

**(3) Ishtar, Unit, Epic, Vainglorious, \#13**  
4/4  
**Ranged**  
**Cry**: Summon 4 **Living Blades**.  
Whenever this attacks, all Living Blades attack with it.  
\~\~\~  
**Ranged**  
**Cry**: Summon 4 Radiant **Living Blades**.  
Whenever this attacks, all Living Blades attack with it.

**(1) Living Blade, Unit, Token, Epic, Vainglorious, \#13.1**  
1/1  
**Flexible, Ranged, Pierce**  
\~\~\~  
2/2  
**Flexible, Ranged, Pierce, Reborn**

**(2) Teleport Beans, Spell, Item, Utility-Item, Jelly-Bean, Rare, Vainglorious, \#14**  
**Bounce** a Unit. Make it Radiant and give it **Rush**.  
\~\~\~  
**Bounce** a Unit to your hand. Make it Radiant and give it **Charge**.

**(0) Sprint Boots, Field Spell, Item, Utility-Item, Common, Vainglorious, \#15**  
**Durability 3**  
**Activate**: Give a Unit **Rush**.  
\~\~\~  
**Durability 3**  
**Activate**: Give a Unit **Charge**.

**(3) Lance, Unit, Human, Vainglorious, Epic, \#16**  
9/7  
**Pierce, Armor 3**  
Whenever your enemy plays a **Power-Item** or **Crystal-Item**, this is **Allured**.  
\~\~\~  
18/14  
**Rush, Pierce, Armor 3**  
Whenever your enemy plays a **Power-Item** or **Crystal-Item**, this is **Allured**.

**(2) Krul, Unit, Vainglorious, Epic, \#17**  
1/10  
**Rush, Windfury, Frenzy**  
After this attacks, gain \+1 attack.  
\~\~\~  
2/20  
**Rush, Windfury, Frenzy**  
After this attacks, gain \+2 attack.

**(1) Celeste, Unit, Human, Vainglorious, Legendary, \#18**  
1/4  
**Activate**: Summon a **Fallen Star** in an open zone. If there is already one there, Tribute it, and supernova adjacent tiles for 4 damage.  
\~\~\~  
2/8  
**Activate 2**: Summon a **Fallen Star** in an open zone. If there is already one there, Tribute it, and supernova adjacent tiles for 4 damage.

**(1) Fallen Star, Unit, Token, Vainglorious, Legendary, \#18.1**  
0/2  
**Flexible, Can’t Defend**  
\~\~\~  
0/4  
**Flexible, Can’t Defend**

**(0) Minion’s Foot, Field Spell, Item, Power-Item, Vainglorious, Common, \#19**  
**Durability 3**  
**Activate** ♾️: Your next card has **Lucky \+1**  
**Aura:** Your cards have **Crit \+5**  
\~\~\~  
**Activate**: Your next card has **Lucky \+3**  
**Aura:** Your cards have **Crit \+5**

**(1) Book of Eulogies, Field Spell, Item, Power-Item, Vainglorious, Common, \#20**  
**Aura:** Your units have **\+1 Attack** and heal your hero **\+2 Health** when attacking  
\~\~\~  
**Aura:** Your units have **\+2 Attack** and heal your hero **\+6 Health** when attacking

**(2) Blazing Salvo, Field Spell, Item, Power-Item, Vainglorious, Rare, \#21**  
**Durability 3**  
**Activate:** Give a unit **Frenzy** and **Firststrike** until end of turn  
\~\~\~  
**Activate:** Give a unit **Frenzy, Firststrike,** and **Windfury** until end of turn

**(4) Sorrow Blade, Field Spell, Item, Power-Item, Vainglorious, Epic, \#22**  
**Animated on your turn**  
9/3  
**Choose one:** Gain **First strike** and **Rush** or **Equip** *{basically either gives a unit \+9/+3 and turn its into a fieldspell with Animated on your turn OR becomes a 9/3 animated on your turn unit with First strike and Rush}*  
\~\~\~  
**Animated on your turn**  
18/6  
**Choose one:** Gain **First strike, Rush,** and **Frenzy** or **Equip** *{basically either gives a unit \+18/+6 and turn its into a fieldspell with Animated on your turn OR becomes a 18/6 animated on your turn unit with First strike, Rush, and Frenzy}*

**(4) Bonesaw, Field Spell, Item, Power-Item, Vainglorious, Epic, \#23**  
**Animated on your turn**  
3/6   
**Pierce**  
After this attack gains \+2 attack; once when this happens 3 times gain **“Ignores Taunt”**  
**Choose one:** Gain **First strike** and **Rush** or **Equip** *{same thing as Sorrow Blade}*  
\~\~\~  
**Animated on your turn**  
6/12  
**Pierce**  
After this attack gains \+4 attack; once when this happens 3 times gain **“Ignores Taunt”**  
**Choose one:** Gain **First strike, Rush,** and **Frenzy** or **Equip** *{same thing as Sorrow Blade}*

**(3) Breaking Point, Field Spell, Item, Power-Item, Vainglorious, Rare, \#24**  
**Aura:** After your units attack they gain **\+1 attack** and **\+1 Armor**; your units have **Frenzy**  
\~\~\~  
**Aura:** When your units attack they gain **\+2 attack** and **\+2 Armor**; your units have **Frenzy**

**(4) Tornado Trigger, Field Spell, Item, Power-Item, Vainglorious, Rare, \#25**  
**Activate:** Make a unit attack 3 time, *targets chosen randomly*  
**Aura:** Your units have a 25% chance to **Crit**   
\~\~\~  
**Activate:** Give a unit **first strike** until end of turn, then it attack 4 times *targets chosen randomly*

**(3) Tyrant’s Monocole, Field Spell, Item, Power-Item, Vainglorious, Rare, \#26**  
**Aura:** Your units have **Crit 20**  
\~\~\~  
**Aura:** Your units have **Crit 50**

**(1) Lucky Strike, Field Spell, Item, Power-Item, Vainglorious, Common, \#27**  
**Aura:** Your units have **Crit 10**  
\~\~\~  
**Aura:** Your units have **Crit 25**

**(3) Tension Bow, Field Spell, Item, Power-Item, Vainglorious, Rare, \#28**  
**Aura:** Your first attack each turn **Crits**  
\~\~\~  
**Aura:** Your first attack each turn deals **\+1 damage** and **Crits** *{effective x2 \+ 2 damage}* with **Trample**

**(2) Serpent Mask, Field Spell, Item, Power-Item, Vainglorious, Rare, \#29**  
**Aura:** Your units have **Lifesteal;** upon Healing 20 Health tribute this and make a card in your hand radiant  
\~\~\~  
**Aura:** Your units have **Lifesteal;** upon Healing 10 Health tribute make a card in your hand radiant

**(3) Thieves Gloves, Field Spell, Item, Utility-Item Vainglorious, Rare, \#30**  
**Start of turn:** Exile the cards to the left and right of this and replace them with two random **Item**s  
\~\~\~  
**Start of turn:** Exile the cards to the left and right of this and replace them with two random **Radiant** **Item**s

**(1) VG Flare, Spell, Item, Consumable-Item, Vainglorious, Common, \#31**  
Destroy all face down cards, then reveal your opponents hand *{the cards stay revealed but new ones drawn are face down}*  
**Draw 1**   
\~\~\~  
Destroy all enemy face down cards, then reveal your opponents hand *{the cards stay revealed but new ones drawn are face down}*  
**Draw 2, Replenish 1**

**(1) Halcyon Potion, Spell, Item, Consumable-Item, Vainglorious, Common, \#32**  
**Heal 5** your hero 1 and give your hero **Armor 1, Draw 1**  
\~\~\~  
**Heal 10** your hero 1 and give your hero **Armor 2, Draw 2, Replenish 1**

**(4) Glaive, Unit, Felinor, Epic, Vainglorious, \#33**  
5/11  
**Rush, Cleave, Crit 25**  
\~\~\~  
10/22  
**Rush, Cleave, Crit 50**

**(2) Taka, Unit, Rare, Vainglorious, \#34**  
3/2  
**Poisonous, Frenzy**  
**Cry**: Gain **Evasive** for 1 turn.  
\`\~\~\~  
6/4  
**Evasive, Poisonous, Frenzy**

**(4) Grumpjaw, Unit, Legendary, Vainglorious, \#35**  
3/10  
**Activate Attack: Stack** a Unit under this. {For AI: Unit returns to its original controller when unstacked}  
\~\~\~  
6/20  
**Activate Attack: Stack** a Unit under this. Gain its stats. {For AI: Unit returns to its original controller when unstacked}

**(3) Tanyay, Unit, Human, Acclaimed, Legendary, Vainglorious, \#36**  
2/2  
**Cry:** Summon a **Grumpjaw** for your enemy and Allure it.  
\~\~\~  
4/4  
**Cry:** Summon a Frozen **Grumpjaw** for your enemy and Allure it.

**(3) Ardan, Unit, Human, Epic, Vainglorious, \#37**  
4/8  
**Cry**: Cast **The Gauntlet**.  
**Aura**: Indestructible while in **The Gauntlet**.  
\~\~\~  
8/16  
**Cry**: Cast Radiant **The Gauntlet**.  
**Aura**: Indestructible while in **The Gauntlet**.

**(4) Miho, Unit, Heroic, Acclaimed, Mythic, Vainglorious, \#38**  
6/6  
**Heroic**  
**Mighty** after you’ve been Unlucky 5 times while in hand.   
{For AI: this is when you have not achieved the optimal result from a luck-based card. Only consider the final outcome, not internal rerolls}

- Additional Effects  
  - Reizan  
    - Gain Charge and Divine Shield  
  - Shingetsu  
    - Mark 4 cards in the enemy hand to Steal next turn.  
    - {For AI: Visually, this should shoot blue columns of flames to the cards marked}  
  - Tsukuyomi  
    - Allure an enemy Unit and Units adjacent to it.  
    - {For AI: Visually, this should shoot a blue energy crescent towards the targeted enemy, large enough that the crescent edges also clip its neighbors}  
  - Unguarded  
    - All effects set to happen in in a future turn happen a turn sooner.  
    - {For AI: Visually, this should cause blue flames to burst out of the cards accelerated, with larger flames coming out of the ones that hit 0 and happen now}

\~\~\~  
12/12  
**Heroic**  
**Mighty** after you’ve been Unlucky 1 time while in hand. 

**(2) Coldlight Joracle, Unit, Rare, Vainglorious, \#39**  
2/2  
**Cry**: Each player Draws 2\.  
\~\~\~  
4/4  
**Flashback**  
**Cry**: Each player Draws 2\.

**(2) Alpha, Unit, Legendary, Vainglorious, \#40**  
6/3  
**Activate**: Tribute this and deal 3 damage to a random enemy.  
**Death**: Go Dormant for 2 turns, then resummon this.  
\~\~\~  
12/6  
**Rush**  
**Activate**: Tribute this and deal 6 damage to a random enemy.  
**Death**: Go Dormant for 2 turns, then resummon this.

**(3) Flare Gun, Field Spell, Item, Utility-Item, Rare, Vainglorious, \#41**  
**Activate 1:** Cast **VG Flare**  
\~\~\~  
**Activate 1:** Cast **Radiant** **VG Flare**

**(4) Storm Crown, Field Spell, Item, Utility-Item, Rare, Vainglorious, \#42**  
**Aura:** Your first attack each turn deals **\+5** damage and has **Pierce** and **Firststrike**  
\~\~\~  
**Aura:** Your first attack each turn deals **\+10** damage and has **Pierce, Firststrike,** and **Trample**

**(3) Shiversteel, Field Spell, Item, Utility-Item, Rare, Vainglorious, \#43**  
**Aura:** Your units **Freeze** their targets when attacking  
\~\~\~  
**Aura:** Your units **Permanently Freeze** their targets when attacking

**(4) Catherine, Unit, Heroic, Legendary, Vainglorious, \#44**  
2/12  
**Heroic**  
When attacking, **freeze** and **vanilla** the target  
**Mighty** Tribute 3 

- Additional Effects  
  - Captain of the Guard  
    - Gains: Has **\+1 Armor** for every time this game you’ve **Frozen** or **Vanilla-ed** an enemy  
  - Merciless Pursuit  
    - Gains: **Rush, Windfury,** and **Firststrike**  
  - Stormguard  
    - Gains: “Any damage this takes is dealt to the attacker and **Immune to Spells**”  
    - {For AI: Visually, there should be a purple bubble around the unit}  
  - Blast Tremor  
    - Vanilla all enemies then deal 2 damage to them all  
    - {For AI: Visually, there should be a shield slammed on the ground with runes}

\~\~\~  
12/12  
**Heroic**  
**Mighty** Tribute 1

**(2) Twilight Drake, Unit, Rare, Vainglorious, \#45**  
4/1  
**Cry**: Gain \+1 health per card in your hand  
\~\~\~  
8/2  
**Cry**: Gain \+2 health per card in your hand

**(2) Midnight Drake, Unit, Rare, Vainglorious, \#46**  
1/4  
**Cry**: Gain \+1 attack per card in your hand  
\~\~\~  
8/2  
**Cry**: Gain \+2 attack per card in your hand

**(2) Sunrise Drake, Unit, Rare, Vainglorious, \#47**  
4/1  
**Cry**: Gain \+1 health per missing card in your hand *{max cards \- current cards, word clearer}*  
\~\~\~  
8/2  
**Cry**: Gain \+2 health per missing card in your hand *{max cards \- current cards, word clearer}*

**(2) Midday Drake, Unit, Rare, Vainglorious, \#48**  
4/1  
**Cry**: Gain \+1 attack per missing card in your hand *{max cards \- current cards, word clearer}*  
\~\~\~  
8/2  
**Cry**: Gain \+2 attack per missing card in your hand *{max cards \- current cards, word clearer}*

**(2) Drake Breeder, Unit, Human, Rare, Vainglorious, \#49**  
4/4  
**Start of turn:** Fuse two Drakes together and add the combined monstrosity to your hand, it costs (3) *{e.g., fuse Twilight, Midnight, Sunrise, or Midday drake together}*  
\~\~\~  
4/4  
**Start of turn:** Fuse two **Radiant** Drakes together and add the combined monstrosity to your hand, it costs (3) *{e.g., fuse Twilight, Midnight, Sunrise, or Midday drake together}*

**(1) Conjure Drakes, Spell, Rare, Vainglorious, \#50**  
Increase your max hand size to 12 then add one of each **Drake** to your hand  
\~\~\~  
Increase your max hand size to 12 then add one of each **Radiant** **Drake** to your hand

**(4) GIGA Drake, Unit, Rare, Vainglorious, \#51**  
**GIGA**  
4/4  
**Cry:** Gain \+1/+1 per missing card in your hand or per card in your hand at random  
\~\~\~  
**GIGA**  
8/8  
**Lucky**  
**Cry:** Gain \+2/+2 per missing card in your hand or per card in your hand at random

**(1) Koshka, Unit, Felinor, Epic, Vainglorious, \#52**  
3/1  
**Cry**: Add a random Crystal-Item to your hand.  
**Aura**: Has Poisonous if you control a Crystal-Item.  
\~\~\~  
6/2  
**Cry**: Add a random Radiant Crystal-Item to your hand.  
**Aura**: Has Poisonous if you control a Crystal-Item.

**(1) Crystal Bit, Field Spell, Item, Crystal-Item, Common, Vainglorious, \#53**  
**Spell Damage \+1, Durability 1**  
**Activate:** Deal 1 damage. Affected by Spell Damage.  
\~\~\~  
**Spell Damage \+2, Durability 1**  
**Activate:** Deal 1 damage. Affected by Spell Damage.

**(4) Viola, Unit, Human, Heroic, Legendary, Vainglorious, \#54**  
2/6  
**Heroic**  
**Cry:** become Immune for a turn and add 3 copies of **Harmony Note** or **Discord Note** to your hand *{50% each}*  
**Mighty** Discard your hand

- Additional Effects  
  - Melodious Tune  
    - Gains \+1 Spell Damage after casting a spell  
  - Harmony  
    - Activate 1: Cast Harmony Note  
    - {For AI: Play a harmonic sound pattern}  
  - Discord  
    - Activate 1: Cast Discord Note  
    - {For AI: Play a discordic sound pattern}  
  - Power Ballad  
    - Innately track the last 3 notes you played  
    - Activate 1: If you have 3 notes, consume them all then cast one of the following effects based on the amount of Harmony and Discord notes  
      - 3 Harmony: Fleeting Song  
        - Allies gain **Indestructibl**e and **Immune to Spells** until start of your next turn  
      - 2 Harmony, 1 Discord: Tempo  
        - Allies gain **Firststrike, Rush,** and **Frenzy** until end of turn  
      - 1 Harmony, 2 Discord: Dissonance   
        - Burn 5 all enemies  
      - 3 Discord: Lullaby  
        - All enemy units go Dormant for 2 turns  
    - {For AI: Visually, should store the three notes around, play a different sound pattern based on the ratio, the visuals should be different for each effect}

\~\~\~  
4/12  
**Cry:** become Immune for a turn and add add a copies of **Harmony Note, Discord Note, Radiant Harmony Note,** and **Radiant Discord Note** to your hand, they cost (0)  
**Heroic**  
**Mighty** Discard your hand

**(1) Harmony Note, Spell, Token, Legendary, Vainglorious, \#54.1**  
Heal your allies for 3 health and give your allies armor \+3 until the start of your next turn *{affected by spell damage}*  
\~\~\~  
Heal your allies for 3 health and give your allies armor \+3 until the start of your next turn *{affected by spell damage},* **Echo 2** *{gives you 3 copies of the notes for power ballad}*

**(1) Discord Note, Unit, Token, Legendary, Vainglorious, \#54.2**  
Deal 2 **Pierce** damage to all enemies  
\~\~\~  
Deal 2 **Pierce** damage to all enemies *{affected by spell damage},* **Echo 2** *{gives you 3 copies of the notes for power ballad}*

**(4) Shatterglass, Field Spell, Item, Crystal-Item, Epic, Vainglorious, \#55**  
**Spell Damage \+3**  
**Activate:** Deal 1 damage. Affected by Spell Damage.  
\~\~\~  
**Spell Damage \+6**  
**Activate:** Deal 1 damage. Affected by Spell Damage.

**(2) Healing Flask, Field Spell, Item, Consumable-Item, Common, Vainglorious, \#56**  
**Durability 2**  
**Activate:** Cast **Book of Healing**.  
\~\~\~  
**Durability 2**  
**Activate:** Cast Radiant **Book of Healing**.

**(2) Eclipse Prism, Field Spell, Item, Crystal-Item, Rare, Vainglorious, \#57**  
**Spell Damage \+2, Durability 1, Brittle 2**  
**Activate:** Deal 1 damage. Affected by Spell Damage.  
\~\~\~  
**Spell Damage \+4, Durability 1, Brittle 2**  
**Activate:** Deal 1 damage. Affected by Spell Damage.

**(3) Heavy Prism, Field Spell, Item, Crystal-Item, Rare, Vainglorious, \#58**  
**Spell Damage \+2, Durability 3**  
**Activate:** Deal 1 damage. Affected by Spell Damage.  
\~\~\~  
**Spell Damage \+4, Durability 3**  
**Activate:** Deal 1 damage. Affected by Spell Damage.

**(3) Frostburn, Field Spell, Item, Crystal-Item, Epic, Vainglorious, \#59**  
**Spell Damage \+1**  
**Activate:** Make a random card in the enemy hand cost (1) more (up to (4)). Improved by Spell Damage.  
\~\~\~  
**Spell Damage \+2**  
**Activate:** Make a random card in the enemy hand cost (1) more (up to (4)). Improved by Spell Damage.

**(4) Broken Myth, Field Spell, Item, Crystal-Item, Epic, Vainglorious, \#60**  
**Spell Damage \+1, Durability 2**  
**Activate:** Destroy a permanent that costs (1) or less. Improved by Spell Damage.  
\~\~\~  
**Spell Damage \+2, Durability 2**  
**Activate:** Destroy a permanent that costs (1) or less. Improved by Spell Damage.

**(4) Churnwalker, Unit, Legendary, Vainglorious, \#61**  
2/12   
**Armor 2**  
**Aura:**

- Chain all enemy units together, when one takes damage all other chained units also take the damage  
- Chain all friendly units together, when one takes damage it is split between all allies (rounded down)

\~\~\~  
4/24   
**Armor 4**  
**Aura:**

- Chain all enemy units together, when one takes damage all other chained units also take **twice** the damage  
- Chain all friendly units together, when one takes damage it is split between all allies smartly (rounded down) *{smartly implies that it splits all damage to armored targets then splits normally}*

**(2) Alternating Current, Field Spell, Item, Crystal-Item, Epic, Vainglorious, \#62**  
**Spell Damage \+1**  
**Activate:** Tribute a Unit and add a Second Jolt to your hand with its stats.  
\~\~\~  
**Spell Damage \+2**  
**Activate:** Tribute a Unit and add a Radiant Second Jolt to your hand with its stats.

**(X) Second Jolt, Spell, Token, Epic, Vainglorious, \#62.1**  
Deal X damage and heal your hero X. {Cost is equal to the Tributed Unit’s cost, damage to the Unit’s attack, and heal to the Unit’s health}  
\~\~\~  
Deal 2X damage and heal your hero 2X.

**(2) Kestrel, Unit, Epic, Vainglorious, \#63**  
5/2  
**Cry**: Gain **Evasive** for 1 turn.  
**Activate Attack**: Deal this Unit’s attack to all enemies in the path of this ability.  
\~\~\~  
10/4  
**Evasive**  
**Activate Attack**: Deal this Unit’s attack to all enemies in the path of this ability.

**(2) Void Battery, Field Spell, Item, Crystal-Item, Common, Vainglorious, \#64**  
**Durability 3**  
**Activate**: Discover a playable damaging spell.  
\~\~\~  
**Durability 3**  
**Activate**: Discover a Radiant playable damaging spell.

**(4) Clockwork, Field Spell, Item, Crystal-Item, Epic, Vainglorious, \#65**  
**Spell Damage \+1**  
**End of Turn:** Reduce the cost of a card in your hand by (1) 3 times. Number of times improved by Spell Damage.  
\~\~\~  
**Spell Damage \+2**  
**End of Turn:** Reduce the cost of a card in your hand by (1) 3 times. Number of times improved by Spell Damage.

**(1) Baron, Unit, Human, Rare, Vainglorious, \#66**  
5/2  
**Ranged, Cleave**  
Damage from its attacks are delayed a turn  
\~\~\~  
10/4  
**Ranged, Cleave, Pierce**  
Damage from its attacks are delayed a turn

**(2) Vox, Unit, Human, Rare, Vainglorious, \#67**  
2/7  
**Rush, Windfury**  
Damage randomly chains to an adjacent unit *{e.g., can change to a unit if in an adjacent lane or in the backrow, repeats until no valid targets, cannot chain to the same unit twice in one activate}*  
\~\~\~  
4/14  
**Rush, Windfury, Frenzy**  
Damage randomly chains to an adjacent unit *{e.g., can change to a unit if in an adjacent lane or in the backrow, repeats until no valid targets, cannot chain to the same unit twice in one activate}*

**(1) Angry Alex , Unit, Human, Common, Vainglorious, \#68**  
4/1   
**Rush**  
**Crit 50**  
\~\~\~  
8/2  
**Rush**  
**Crit 100**

**(4) Yates, Unit, Heroic, Acclaimed, Mythic, Vainglorious, \#69**  
7/7  
**Heroic**  
**Mighty** if you play a card while in your hand with all the following letters: M, O, U, S, E in its name *{as in one card needs to have all 5 letters in its title / name area}*

- Additional Effects  
  - Devastation Flail  
    - Can attack three times per turn, each successive attack in a turn deals 15% more damage *{based off base attack, rounded to nearest whole number so practically 7,8,9 OR 14,16,18}*  
  - Wolf’s Maw  
    - Gain: Activate: Pull a unit to defense position and set its attack to 0 until end of turn, *{it should also move it closer Yates, ideally right in front}*  
    - {For AI: Visually, this should shoot a hook towards the card}  
  - Overwhelm  
    - Freeze and deal 2 damage to all enemy units, increased to 5 for units in the lane Yates is in  
    - {For AI: This should create a circle around yates that explodes freezing and damaging nearby units}  
  - Iron Mandate  
    - Choose a friendly unit to stack this on top of, this and all units stacked below gain: “Activate 1: Rotate this unit in the stack and gain charge” *{effectively letting you rotate between all of them while only having one be on top so the top doesnt disable the units below, word better}*  
    - {For AI: Visually, this should cause a crash down on the card where Yates aids them}

\~\~\~  
14/14  
**Heroic**  
**Mighty** if you or your opponent play a card while in your hand with all the following letters: M, O, U, S, E in its name

**(2) Windmill, Field Spell, Common, Vainglorious, \#70**  
**Activate:** Add a random **Tribute** card to your hand  
**Activate:** Summon a Sheep Token  
**Durability 3**  
\~\~\~  
**Activate:** Add a random **Radiant Tribute** card to your hand  
**Activate:** Summon a **Radiant** Sheep Token  
**Durability 4**

**(2) Mr. Wide, Unit, Human, Common, Vainglorious, \#71**  
Takes up 3 lane slots   
**Can’t defend**  
5/11  
\~\~\~  
Takes up 3 lane slots   
**Can’t defend**  
15/33

**(3 embiggen \+1) Ringo, Unit, Human, Common, Vainglorious, \#72**  
Can attack 6 times per turn  
**Crit 25**  
1/8  
**Ranged, Rush**  
This units crits **Freeze** their target  
Embiggen \+1: gain the following{  
**Activate 1:** Burn 5 an enemy with 5 or less health  
**Durability 1**  
} *{find a way to reduce wording}*  
\~\~\~  
Can attack 12 times per turn  
**Crit 25**  
2/16  
**Ranged, Rush**  
This units crits **Freeze** their target  
Embiggen \+1: gain the following{  
**Activate 1:** Burn 10 an enemy with 10 or less health  
**Durability 1**  
} *{find a way to reduce wording}*

**(2) Baptiste, Unit, Human, Common, Vainglorious, \#73**  
2/6  
**Spell damage \+1**  
**Activate 1:** Cast a Unstable Potion at an enemy unit  
\~\~\~  
4/12  
**Spell damage \+2**  
**Activate 1:** Cast a **Radiant** Unstable Potion at an enemy unit

**(1) Unstable Potion, Spell, Potion, Common, Vainglorious, \#74**  
Deal 3 damage; gains one of the following at random:

- Freeze the target for a turn  
- Apply burn 3  
- Apply toxic 2  
- Deal \+1 damage and gain lifesteal  
- Additionally nerf the target *{for permanents specifically}*  
- Additionally allure the target *{for permanents specifically}*

\~\~\~  
Deal 6 damage; gains one of the following at random:

- Freeze the target forever  
- Additionally burn 6  
- Additionally apply toxic 4  
- Deal \+1 damage and gain lifesteal  
- Additionally nerf the target *{for permanents specifically}*  
- Additionally allure the target *{for permanents specifically}*

**(1) Stable Potion, Spell, Potion, Common, Vainglorious, \#75**  
Deal 2 damage; gains one of the following at random: *{you know which one this has}*

- Freeze the target for a turn  
- Apply burn 3  
- Apply toxic 2  
- Deal \+1 damage and gain lifesteal  
- Additionally nerf the target *{for permanents specifically}*  
- Additionally allure the target *{for permanents specifically}*

\~\~\~  
Deal 4 damage; gains one of the following at random: *{you know which one this has}*

- Freeze the target forever  
- Additionally burn 6  
- Additionally apply toxic 4  
- Deal \+1 damage and gain lifesteal  
- Additionally nerf the target *{for permanents specifically}*  
- Additionally allure the target *{for permanents specifically}*

**(3) Potion Launcher, Unit, Epic, Vainglorious, \#76**  
0/3  
**Starship Piece**  
**Activate:** Cast a Unstable Potion at an enemy unit  
\~\~\~  
0/6  
**Starship Piece**  
**Activate:** Cast a **Radiant** Unstable Potion at an enemy unit

**(1) Potion of Madness, Spell, Potion, Common, Vainglorious, \#77**  
Take control of an enemy unit that has (2) or less attack until the end of your turn, give it **rush**  
\~\~\~  
Take control of an enemy unit that has (4) or less attack until the end of your turn, give it **rush**

**(2) Otherworldly Potions, Spell, Epic, Otherworldly, Vainglorious, \#78**  
Add a **Blastcrystal Potion, Greater Healing Potion,** and **Volcanic Potion** to your hand  
\~\~\~  
Add a **Radiant Blastcrystal Potion, Radiant Greater Healing Potion,** and **Radiant Volcanic Potion** to your hand

**(1) Blastcrystal Potion, Spell, Epic, Token, Other-Origins, Vainglorious, \#78.1**  
Destroy a unit and one of your mana crystals  
\~\~\~  
Destroy a unit and one of your mana crystals  
**Cleave**

**(0) Volcanic Potion, Spell, Epic, Token, Other-Origins, Vainglorious, \#78.2**  
Deal 2 damage to all units  
**Pierce**  
\~\~\~  
Deal 4 damage to all units  
**Pierce**

**(1) Greater Healing Potion, Spell, Epic, Token, Other-Origins, Vainglorious, \#78.3**  
Heal 12 health, draw 1  
\~\~\~  
Heal 24 health, draw 2

**(1) Arch Astrologist, Unit, Human, Epic, Catalyst, Vainglorious, \#79**  
3/2  
**Cry:** Add a random **Other-Origins** card to your hand  
**Death:** Shuffle a **Arch Astrologist Prime** into your deck  
\~\~\~  
6/4  
**Cry:** Add a random **Radiant** **Other-Origins** card to your hand  
**Death:** Shuffle a **Radiant** **Arch Astrologist Prime** into your deck

**(1 embiggen \+3) Arch Astrologist Prime, Unit, Token, Human, Epic, Prime, Vainglorious, \#79.1**  
5/5  
**Cry:** Discard your hand and fill it with **Other-Origins** cards   
**Embiggen:** they cost (2) less  
\~\~\~  
10/10  
**Cry:** Discard your hand and fill it with **Radiant** **Other-Origins** cards   
**Embiggen:** they cost (2) less

**(2) Yile, Mechanical Anomaly, Unit, Human, Acclaimed, Mythic, Catalyst, Vainglorious, \#80**  
2/6  
**Cry:** Add a **Mechanic Break v1** to your hand  
**Death:** Shuffle a **Yile, Mechanical Anomaly Prime** into your deck  
\~\~\~  
4/12  
**Cry:** Add a **Radiant** **Mechanic Break v1** to your hand  
**Death:** Shuffle a **Radiant Yile, Mechanical Anomaly Prime** into your deck

**(2) Yile, Mechanical Anomaly Prime, Unit, Token, Human, Acclaimed, Mythic, Prime, Vainglorious, \#80.1**  
4/12  
**Cry:** Add a **Mechanic Break v2** to your hand  
**Death:** Shuffle a **Yile, Mechanical Anomaly Prime Prime** into your deck  
\~\~\~  
8/24  
**Cry:** Add a **Radiant** **Mechanic Break v2** to your hand  
**Death:** Shuffle a **Radiant Yile, Mechanical Anomaly Prime Prime** into your deck

**(2) Yile, Mechanical Anomaly Prime Prime, Unit, Token, Human, Acclaimed, Mythic, Prime, Vainglorious, \#80.2**  
8/24  
**Cry:** Add a **Mechanic Break v3** to your hand  
\~\~\~  
16/48  
**Cry:** Add a **Radiant** **Mechanic Break v3** to your hand

**(0) Mechanic Break v1, Spell, Token, Mythic, Vainglorious, \#80.3**  
*{has 1 of 4 of the below effects, displayed here}*

- Choose a unit, it ignores **Taunt**  
- Discover a card in either exile, make it radiant   
- Give your hero \+3 Armor, it cannot be lowered  
- Add a card from ANYWHERE in the game to your hand, preferring cards that can’t normally appear *{boss cards, infinite assault cards, anomaly found / rare token cards}*

\~\~\~  
*{becomes a choose one out of four}*

**(2) Mechanic Break v2, Spell, Token, Mythic, Vainglorious, \#80.4**  
*{has 1 of 4 of the below effects, displayed here}*

- Transform a unit into a field spell, give it **Animated on your turn**  
- Give a unit “End of turn: Double this units attack and health”  
- Give a unit “Immune to Spells, Indestructible, Evasive”  
- Gain 200 **Credits**

\~\~\~  
*{becomes a choose one out of four}*

**(4) Mechanic Break v3, Spell, Token, Mythic, Vainglorious, \#80.5**  
*{has 1 of 4 of the below effects, displayed here}*

- Summon a **State of the Game** and **The Rock** in defense position with working Taunt  
- Add a **API Key Fishing** and **Dice of Doom** to your hand, you have infinite luck for the rest of the game  
- Summon a **Fusatron-3000,** trigger its cry  
- Fill your board with the strongest units *{counts tokens, prioritizes high tribute / high cost units}*

\~\~\~  
*{becomes a choose one out of four}*

**(10) Fusatron-3000, Unit, Token, Mythic, Vainglorious, \#80.6**  
4/12  
**Immune to Spells**  
**Cry:** Exile both GYs  
**Aura:** All permanents that cost (2) or less are exiled  
**End of Turn: Fuse** all units in either Exile into this  
\~\~\~  
8/24  
**Immune to Spells**  
**Cry:** Exile both GYs  
**Aura:** All permanents that cost (3) or less are exiled  
**End of Turn: Fuse** all units in either Exile into this

**(2) The Mimicked Otherworld, Spell, Mythic, Otherworldly, Vainglorious, \#81**  
Add at random either **Mimicked Frost Lich, Mimicked Shadowreaper, Mimicked the Hollow,** or **Mimicked Bloodreaver** to your hand  
\~\~\~  
Choose either **Radiant Mimicked Frost Lich, Radiant Mimicked Shadowreaper, Radiant Mimicked the Hollow,** or **Radiant Mimicked Bloodreaver** to your hand

**(3) Mimicked Frost Lich, Field Spell, Mythic, Other-Origins, Vainglorious, \#81.1**  
**Indestructible, Immutable**  
**Cry:** Summon a **Mimicked Elemental**  
**Activate:** Deal 1 **Pierce Damage,** if this kills a unit summon a **Mimicked Elemental**  
\~\~\~  
**Indestructible, Immutable**  
**Cry:** Summon a **Radiant** **Mimicked Elemental**  
**Activate:** Deal 2 **Pierce Damage,** if this kills a unit summon a **Radiant** **Mimicked Elemental**

**(1) Mimicked Elemental, Field Spell, Mythic, Other-Origins, Vainglorious, \#81.2**  
3/6  
**Lifesteal**  
Damage dealt **Freezes**  
\~\~\~  
6/12  
**Lifesteal**  
Damage dealt **Freezes**

**(3) Mimicked Shadowreaper, Field Spell, Mythic, Other-Origins, Vainglorious, \#81.3**  
**Indestructible, Immutable**  
**Cry:** Destroy all units that have (5) or more attack  
**Activate:** Deal 2 damage  
**Aura:** After you play a card, refresh  
\~\~\~  
**Indestructible, Immutable**  
**Cry:** Destroy all enemy units that have (5) or more attack  
**Activate:** Deal 3 **Pierce** damage  
**Aura:** After you play a card, refresh

**(3) Mimicked The Hollow, Field Spell, Mythic, Other-Origins, Vainglorious, \#81.4**  
**Indestructible, Immutable**  
**Cry:** Your hero is immune to damage until the start of your next turn  
**Activate:** Play a copy of the last spell or unit you played for (2) less  
\~\~\~  
**Indestructible, Immutable**  
**Cry:** Your hero is immune to damage until the start of your next turn  
**Activate:** Play a copy of the last spell or unit you played *{no cost}*

**(3) Mimicked Bloodreaver, Field Spell, Mythic, Other-Origins, Vainglorious, \#81.5**  
**Indestructible, Immutable**  
**Cry:** Fill your board *{front spaces only}* with random friendly units that died this game   
**Activate:** Deal 3 damage, **Lifesteal**  
\~\~\~  
**Indestructible, Immutable**  
**Cry:** Fill your board *{front spaces only}* with the strongest friendly units that died this game, give them \+2/+2  
**Activate:** Deal 6 damage, **Lifesteal**

**(1 embiggen \+3) DC Glitch, Spell, Token, Legendary, Vainglorious, \#82**  
**Tradable**  
End the turn and abuse the DC glitch.  
You have a 10% chance to get banned and lose the game.  
You have a 40% chance for nothing to happen.  
You have a 50% chance to be immune to damage for the next two turns *{your opponent, you, your opponent, you, then your opponent can damage you}*  
Embiggen \+3: **Lucky \+3**  
\~\~\~  
**Tradable**  
Abuse the DC glitch.  
You have a 1% chance to get banned and lose the game.  
You have a 24% chance for nothing to happen.  
You have a 75% chance to be immune to damage for the next two turns *{your opponent, you, your opponent, you, then your opponent can damage you}*  
Embiggen \+3: **Lucky \+3**

**(1) Make-a-Wish Felinor, Unit, Felinor, Common, Vainglorious, \#83**  
1/1  
**Fragile**  
**Start of Turn**: Add the perfect card to your hand.  
\~\~\~  
2/2  
**Fragile**  
**Start of Turm**: Add the perfect Radiant card to your hand.

**(3) SAW, Unit, Human, Rare, Vainglorious, \#84**  
7/9  
**Ranged, Windfury**  
**Activate**: Lose Ranged and Windfury to gain Rush and Pierce.  
\~\~\~  
14/18  
**Ranged, Windfury**  
**Activate**: Lose Ranged and Windfury to gain Rush and Pierce. Get them back at the **End of Turn**.

**(1) TmackTrogg, Unit, Common, Vainglorious, \#85**  
2/4  
Whenever an enemy casts a Spell, gain \+4 attack.  
\~\~\~  
4/8  
Whenever an enemy casts a Spell, gain \+8 attack.

**(2) TmackTroggasaur, Unit, Rare, Vainglorious, \#86**  
4/8  
**GIGA**  
Whenever an enemy casts a Spell, gain \+4 attack and summon a **TmackTrogg**.  
\~\~\~  
8/16  
**GIGA**  
Whenever an enemy casts a Spell, gain \+8 attack and summon a Radiant **TmackTrogg**.

**(1) Big Grab Bag, Spell, Common, Vainglorious, \#87**  
Add three random **Items** to your hand and a **Reforger**  
\~\~\~  
Add three random **Radiant** **Items** to your hand and a **Radiant** **Reforger**

**(0) Reforger, Spell, Common, Vainglorious, \#Token**  
Choose a card in your hand, transform it to a random card that shares a tag with it *{preserves radiant such that radiant rerolls into radiant}*  
\~\~\~  
Choose a card in your hand, discover a card to transform it into it that shares a tag with it *{preserves radiant such that radiant rerolls into radiant}*

**(0) Small Grab Bag, Spell, Common, Vainglorious, \#88**  
Add two random **Items** to your hand  
\~\~\~  
Add two random **Radiant** **Items** to your hand

**(1) Eternal Forge, Field Spell, Common, Vainglorious, \#89**  
**Activate:** Add a reforger to your hand  
\~\~\~  
**Activate:** Add a **Radiant** reforger to your hand

**(0) Armed and Dangerous, Spell, Epic, Vainglorious, \#90**  
Summon three random **Items**  
\~\~\~  
Summon three random **Radiant** **Items**

**(1) Coronation, Spell, Mythic, Quickdraw, Vainglorious, \#91**  
Add a random **Heroic** card to your hand and an assistant to help them become **Mighty** *{come up with the assistants, it should be like Bob’s Plan where there are cards (potentially AI generated) to help you get there}*  
\~\~\~  
Add a random **Radiant** **Heroic** card to your hand and an assistant to help them become **Radiant Mighty** *{come up with the assistants, it should be like Bob’s Plan where there are cards (potentially AI generated) to help you get there}*

**Eye of Harvest**  
**Aftershock**

**Travel Boots**  
**Journey Boots**  
**War Treads**  
**Superscout 2000**  
**Contraption**

**Weapon Infusion**  
**Crystal Infusion**  
**Level Juice**  
**Scout Trap**  
**Scout Cam**

**Halcyon Fold**  
Jacobi trash plebian (cannot use teleport beans)  
**Blackfeather**  
**Lyra \-\> Heroic (max will do once home)**  
**Malene \-\> Heroic (max will do once home)**  
**Phinn**  
**Silvernail**  
```
