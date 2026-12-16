The designer's complete list for the Vainglorious set, of 2026-12-16, for tracker #5865 (#1–#213 written out with their tokens; it replaces v5 of 2026-12-14, which wrote out #1–#91 and named the rest), verbatim (typos, numbering, escapes and formatting as the designer wrote them; `~~~` separates a base face from its Radiant face); `docs/vainglorious-set.md` reads it card by card, and SPEC and `crates/cards/catalog.json` are the implemented reading, not this file.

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
  * There are also units tagged as **Disciple** who correspond to each **Heroic** card that either help them become mighty OR help them when they’re already **Heroic**  
    * Mighty counts as **Mighty** in hand OR on the field  
    * Add to your hand *{wherever it is}* so if its in your deck or GY you pull from that instead of generating it  
  * Mighty cards should be Yellow when they are might or have a unique effect / change of art  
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
* **Once Per Game**  
  * This effect can only happen once per game.  
  * Apply retroactively.  
* **Disenchant**  
  * Drag the card from your hand to your Graveyard for an effect.  
  * It stays in the Graveyard

### Misc Changes

* Travertine Stack  
  * Gains Cast on Discard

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

**(4) Mobile Losers, Spell, CN, Legendary, Vainglorious, \#4**  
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
1/1  
**Can’t Attack, Poisonous**  
**End of Turn**: Attack the Pareto Optimal enemy.  
\~\~\~  
2/2  
**Can’t Attack, Poisonous, Pierce**  
**End of Turn**: Attack the Pareto Optimal enemy.

**(1) Mid Mobile Loser, Unit, CN, Token, Legendary, Vainglorious, \#4.3**  
1/1  
**Cry**: Flip a coin. If heads, spend **ICE** on the game. If tails, spend **Glory**. Gain it.  
\~\~\~  
2/2  
**Cry**: Flip a coin. If heads, spend Radiant **ICE** on the game. If tails, spend Radiant **Glory**. Gain it.

**(1) Support Mobile Loser, Unit, CN, Token, Legendary, Vainglorious, \#4.4**  
1/1  
**Divine Shield**  
**Activate Attack**: Shuffle a **Love Bomb** into your deck.  
\~\~\~  
**Divine Shield**  
**Activate Attack**: Shuffle a Radiant **Love Bomb** into your deck.

**(1) Bot Mobile Loser, Unit, CN, Token, Legendary, Vainglorious, \#4.5**  
1/1  
**Ranged**  
**End of Turn**: Gain 1 Jade.  
\~\~\~  
2/2  
**Ranged**  
**End of Turn**: Gain 2 Jade.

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

**(3) Thieves Gloves, Field Spell, Vainglorious, Rare, \#30**  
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
**Heal 5** your hero and give your hero **Armor 1, Draw 1**  
\~\~\~  
**Heal 10** your hero and give your hero **Armor 2, Draw 2, Replenish 1**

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

**(1) Discord Note, Spell, Token, Legendary, Vainglorious, \#54.2**  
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
**Mighty** if you play a card while in your hand with all the following letters: M, O, U, S, E in its card *{as in one card needs to have all 5 letters in its text like Profe Yates}*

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
**Mighty** if you or your opponent play a card while in your hand with all the following letters: M, O, U, S, E in its card *{as in one card needs to have all 5 letters in its text like Profe Yates}*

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

**(1) Mimicked Elemental, Unit, Mythic, Other-Origins, Vainglorious, \#81.2**  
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

**(2) Big Grab Bag, Spell, Common, Vainglorious, \#87**  
Add three random **Items** to your hand and a **Reforger**  
\~\~\~  
Add three random **Radiant** **Items** to your hand and a **Radiant** **Reforger**

**(0) Reforger, Spell, Common, Vainglorious, \#Token**  
Choose a card in your hand, transform it to a random card that shares a tag with it *{preserves radiant such that radiant rerolls into radiant}*  
\~\~\~  
Choose a card in your hand, discover a card to transform it into it that shares a tag with it *{preserves radiant such that radiant rerolls into radiant}*

**(1) Small Grab Bag, Spell, Common, Vainglorious, \#88**  
Add two random **Items** to your hand  
\~\~\~  
Add two random **Radiant** **Items** to your hand

**(1) Eternal Forge, Field Spell, Common, Vainglorious, \#89**  
**Activate:** Add a reforger to your hand  
\~\~\~  
**Activate:** Add a **Radiant** reforger to your hand

**(4) Armed and Dangerous, Spell, Epic, Vainglorious, \#90**  
Summon three random **Items**  
\~\~\~  
Summon three random **Radiant** **Items**

**(1) Coronation, Spell, Mythic, Quickdraw, Vainglorious, \#91**  
Add a random **Heroic** card to your hand and an **Disciple** to help them become **Mighty**  
\~\~\~  
Add a random **Radiant** **Heroic** card to your hand and an **Radiant Disciple** to help them become **Mighty**   
**(1) Weapon Infusion, Field Spell, Item, Item-Consumable, Common, Vainglorious, \#92**  
**Brittle 2**  
**Aura**: Your Units have \+1 attack, **First Strike**, and **\+25 Crit**.  
\~\~\~  
**Aura**: Your Units have \+2 attack, **First Strike**, and **\+50 Crit**.

**(1) Crystal Infusion, Field Spell, Item, Item-Consumable, Common, Vainglorious, \#93**  
**Brittle 2**  
**Spell Damage \+1**  
**Aura:** The first damaging Spell you play each turn is returned to your hand and costs (1) less.  
\~\~\~  
**Brittle 2**  
**Spell Damage \+1**  
**Aura:** The first damaging Spell you play each turn is returned to your hand, made Radiant, and costs (2) less.

**(4) Phinn, Unit, Rare,** **Vainglorious, \#94**  
9/9  
**Immune to Spells, Immutable, Taunt, Armor 3**  
\~\~\~  
18/18  
**Immune to Spells, Immutable, Taunt, Armor 6**

**(0) Craft an Item, Spell, Mythic, Vainglorious, \#95**  
Craft a custom **Item** and add it to your hand  
*{Same thing like craft a card, similar style, ground on either consumable, utility, crystal, weapon, or defense, offer 1 of 5 options, pick mana cost etc}*  
\~\~\~  
Craft a custom **Radiant** **Item** and add it to your hand

**(2) Hero’s Journey, Field Spell, Quickdraw, Quest, Mythic, Vainglorious, \#96**  
**Indestructable**  
Go on a journey to add **The Last Hero** to your hand. There will be trials and tribulations.  
*{add a random **Epic** **Disciple** to your hand}*  
**Quest:** Play {the heroic card that corresponds to the disciple added to your hand}  
**Reward:** Add {random Epic Disciple} to your hand  
**Quest:** Play {the heroic card that corresponds to the disciple added to your hand}  
**Reward:** Add {random Legendary Disciple} to your hand  
**Quest:** Play {the heroic card that corresponds to the disciple added to your hand}  
**Reward:** Add **The Last Hero** to your hand  
\~\~\~  
**Indestructable**  
*{Disciples added to your hand are **Radiant,** and the **The Last Hero** is also **Radiant**}*

**(4) The Last Hero, Unit, Heroic, Token, Mythic, Vainglorious, \#96.1**  
10/10  
**Indestructable, Immutable**  
**Cry:** Exile your hand, deck, GY, and board  
**Mighty** if your deck is empty

- Additional Effects  
  - Verdant Aria  
    - Summon the **Jade Beauty**  
  - Starlight Sonata  
    - Summon the **Drone Battleship** *{all parts}*  
  - Iron Requiem  
    - Summon the **Toxopid** *{trigger its cry}*  
  - Static Lullaby  
    - Add three Elusive *{both a Terminus card and a Token}* **Terminus** cards to your hand

\~\~\~  
20/20  
**Cry:** Exile your hand, deck, GY, and board  
**Indestructable, Immutable**  
Always **Mighty**

**(4) Heir of the Last Light, Unit, Heroic, Disciple, Terminus, Token, Mythic, Vainglorious, \#Terminus Token**  
5/5  
**Indestructable, Immutable**  
Cannot be **Exiled**  
**Disciple of The Last Hero**

- Add **The Last Hero** to your hand and exile your deck.  
- If **The Last Hero** is already **Mighty** instead gain “You are **Immune to Fatigue Damage**”

\~\~\~  
10/10  
**Indestructable, Immutable**  
Cannot be **Exiled**  
**Disciple of The Last Hero**

- Add **Radiant The Last Hero** to your hand and exile your deck.  
- If **The Last Hero** is already **Mighty** instead gain “You are **Immune to Fatigue Damage** and your hero gains **Armor 5**”

**(1) Frozen Through Time, Field Spell, Quickdraw, Quest, Legendary, Vainglorious, \#XX**  
**Indestructable**  
Go on an arduous quest to unlock **Fimbulwinter**. There will be trials and tribulations.  
*{Add the **First Winter** to your hand}*  
**Quest:** Survive *{cast}* the **First Winter**  
**Reward:** Add the **Second Winter** to your hand  
**Quest:** Survive the **Second Winter**  
**Reward:** Add the **Third Winter** to your hand  
**Quest:** Survive the **Third Winter**  
**Reward:** Tribute this and summon **Fimbulwinter** in its place  
\~\~\~  
**Indestructable**  
Go on an arduous quest to unlock **Radiant** **Fimbulwinter**. There will be trials and tribulations.  
*{Winters added to your hand are Radiant}*

**(2) The First Winter, Spell, Token, Legendary, Vainglorious, \#XX.1**  
Transform your hand into **Permafrost**   
\~\~\~  
Transform your hand into **Radiant** **Permafrost** 

**(4) The Second Winter, Spell, Token, Legendary, Vainglorious, \#XX.2**  
Cast **Coldsnap,** summon three **Hrimthurr** for your opponent  
\~\~\~  
Cast **Coldsnap,** summon a **Hrimthurr** for your opponent

**(2) The Third Winter, Spell, Token, Legendary, Vainglorious, \#XX.3**  
Freeze your hero making you unable to take actions until the end of your next turn  
*{visually should freeze your hero but this does not make other cards be able to freeze heroes}*  
\~\~\~  
Freeze your hero making you unable to take actions until the end of your next turn, freeze all enemy permanents  
*{visually should freeze your hero but this does not make other cards be able to freeze heroes}*

**(2) Coldsnap, Spell, Token, Legendary, Vainglorious, \#XX.4**  
Freeze all your permanents for a turn, give them **Brittle 2**  
\~\~\~  
Freeze all your permanents for a turn, give them **Brittle 1**

**(10) Permafrost, Spell, Token, Legendary, Vainglorious, \#XX.5**  
**End of Turn:** Reduce the cost of this by 1  
**Freeze** a permanent forever  
\~\~\~  
**End of Turn:** Reduce the cost of this by 2  
**Freeze** a permanent forever

**(2) Hrimthurr, Spell, Token, Legendary, Vainglorious, \#XX.6**  
8/8  
**Aura:** Has **\+2 Armor** for each permanent that is frozen  
Cannot be frozen  
**End of turn:** Freeze a random permanent  
\~\~\~  
16/16  
**Aura:** Has **\+4 Armor** for each permanent that is frozen  
Cannot be frozen  
**End of turn:** Freeze a random enemy permanent

**(2) Fimbulwinter, Field Spell, Token, Legendary, Vainglorious, \#XX.7**  
**Indestructable**  
**Activate:** Summon a **Frostburn** and a **Hrimthurr**  
**Activate:** transform a card in your opponents hand into **Permafrost**, cast **Coldsnap** for your opponent  
\~\~\~  
**Indestructable**  
**Activate:** Summon a **Radiant Frostburn** and two **Hrimthurr**  
**Activate:** transform two cards in your opponents hand into **Permafrost**, cast **Radiant** **Coldsnap** for your opponent

**(2) Deathstalker Dario, Unit, Disciple, Legendary, Vainglorious, \#97**  
4/1  
**Ranged, Evasive, Pierce**  
**Disciple of Yates**

- Add **Yates** to your hand and go hunting  
- If **Yates** is already mighty instead go on the eternal hunt

Go hunting:  
Add 3 **MOUSE** to your hand

The eternal hunt:  
Deal 2 damage to all enemy units  
Summon a **MOUSE** for your opponent at the start of their turn for the rest of the game  
Summon a **build-a-companion**  
\~\~\~  
8/2  
**Ranged, Evasive, Pierce, Rush**  
**Disciple of Yates**

- Add **Radiant Yates** to your hand and go hunting  
- If **Yates** is already mighty instead go on the eternal hunt

Go hunting:  
Summon 3 **Radiant MOUSEs** for your opponent

The eternal hunt:  
Deal 4 damage to all enemy units  
Summon a **Radiant MOUSEs** for your opponent now and at the start of their turn for the rest of the game  
Summon a **Radiant build-a-companion**

**(1) MOUSE, Unit, Token, Legendary, Vainglorious, \#97.1**  
1/4  
**Can be played for either side**  
**Death:** Give your opponent a **Fruit** that costs (0)  
\~\~\~  
1/4  
**Can be played for either player**  
**Death:** Give your opponent a **Radiant Fruit** that costs (0)

**(2) build-a-companion, Field Spell, Token, Legendary, Vainglorious, \#97.2**  
**Activate: Discover** two humans that cost (1) or less, fuse them together, it costs (0) and has **Temporary 1**  
\~\~\~  
**Activate: Discover** two **Radiant** humans that cost (1) or less, fuse them together, it costs (0) and has **Temporary 1**

**(5) ICE, Spell, Legendary, Vainglorious, \#98**  
**Once Per Game**  
Open a card pack from the set of the last card you played. Summon its contents. You keep them if you win the game.  
{For AI: the rarity gem for this card and this card only should have a light blue dot in the center}  
\~\~\~  
**Once Per Game**  
Open a card pack from the set of the last card you played. Bump all pity counters by 5 beforehand. Summon its contents. You keep them if you win the game.

**(2) Glory, Spell, Common, Vainglorious, \#99**  
Add 3 random Items to your hand. You can **Disenchant** any of them to reduce the cost of the others by (1).  
\~\~\~  
Add 3 random Radiant Items to your hand. You can **Disenchant** any of them to reduce the cost of the others by (1).

**(1) Street Magician, Unit, Common, Human, Vainglorious, \#100**  
3/4  
**Combo:** Add a random **Common** item to your hand, it costs (0)  
\~\~\~  
6/8  
**Combo:** Add a random **Radiant** **Common** item to your hand, it costs (0)

**(1) VG Item Shop**, **Spell, Legendary, Vainglorious, \#101**  
Open up the item shop; you gain 50 gold to buy cards  
*{Same idea as CN Flea Market, but only offer items; always offer a 5 gold reforger}*  
\~\~\~  
Open up the item shop; you gain 80 gold to buy cards; you may barter  
*{Same idea as CN Flea Market, but only offer items; always offer a 5 gold reforger}*

**(4) Jamazon Jrime**, **Spell, Legendary, Vainglorious, \#102**  
**For the rest of the game:** At the **start of your turn** add a random **Rare** or **Epic** item to you hand, it costs (0)  
\~\~\~  
**Now** and **for the rest of the game:** At the **start of your turn** add a random **Radiant** **Rare** or **Radiant** **Epic** item to you hand, it costs (0)

**(1) Crystal Hoarder, Unit, Common, Vainglorious, \#103**  
2/2  
**Cry:** Add a random **Crystal-Item** to your hand  
Has \+1/+1 per spell damage you have  
\~\~\~  
4/4  
**Cry:** Add a random **Radiant** **Crystal-Item** to your hand  
Has \+2/+2 per spell damage you have

**(3) Spell Casting Initiate, Unit, Human, Epic, Vainglorious, \#104**  
4/4  
**Cry:** For the rest of the game gain spell damage \+2  
**Death:** Add two cards that benefit from spell damage to your hand  
\~\~\~  
8/8  
**Cry:** For the rest of the game gain spell damage \+3  
**Death:** Add two **Radiant** cards that benefit from spell damage to your hand

**(3) High Rolling Initiate, Unit, Human, Epic, Vainglorious, \#105**  
4/4  
**Cry:** For the rest of the game gain lucky \+2.  
**Death:** Add two cards that benefit from luck to your hand.  
\~\~\~  
8/8  
**Cry:** For the rest of the game gain spell damage \+3.  
**Death:** Add two **Radiant** cards that benefit from luck to your hand.

**(3) Lyra, Unit, Legendary, Vainglorious, \#106**  
3/7  
**Heroic, Ranged, Flying**  
**Mighty** when you’ve cast 3 Books this game.

- Additional Effects  
  - Arcane Passage  
    - Move this Unit to ANY zone.  
    - {For AI: Visually, this should open up a green portal between this Unit’s current zone and the one it’s traveling to}  
  - Principal Arcanum  
    - Gain Windfury and Freeze on its attacks.  
  - Imperial Sigil  
    - Throw a Sigil at a lane for 3 turns. It deals 4 damage to enemies each turn, or heals allies for 4\.  
    - {For AI: Visually, this should post up a rune banner on the lane that pulses with energy}  
  - Bright Bulwark  
    - Summon a Bulwark around surrounding zones for 3 turns. Other cards in it are Vanilla until it dissipates.  
    - {For AI: Visually, this should create a circle of rune energy walls around the surrounding zones}

\~\~\~  
6/14  
**Heroic, Ranged, Flying**  
**Mighty** when you’ve cast 1 Book this game.

**(2) Professor’s Pet, Unit, Human, Vainglorious, \#107**  
1/4  
**Disciple of Lyra**

- Add **Lyra** to your hand and shuffle 3%6 beneficial **Cast on Draw** Books into your deck.  
- If **Lyra** is already **Mighty** instead cast %Radiant% **Culture** {from **Appropriations**} at (4) cost.

\~\~\~  
2/8

**(3) War Treads, Field Spell, Item, Utility-Item, Epic, Vainglorious, \#108**  
**Durability 3**  
**Activate:** Your Units gain **Rush** and are **Immune** this turn.  
\~\~\~  
**Durability 3**  
**Activate:** Your Units gain **Charge** and are **Immune** this turn.

**(8) Super Evil GIGAcorp, Unit, Legendary, Vainglorious, \#109**  
0/20   
**GIGA**  
Whenever you gain an alternate resource, reduce the cost of this by (1).  
**Activate**: Summon 3 **Vainglorious** Units.  
\~\~\~  
0/20   
**GIGA**  
Whenever you gain an alternate resource, reduce the cost of this by (1).  
**Activate**: Summon 3 Radiant **Vainglorious** Units.

**(3) Baron’s Power Play, Spell, Common, Vainglorious, \#110**  
**Overload (1)**  
Deal 10 damage to all Units.  
\~\~\~  
**Overload (1)**  
Deal 20 damage to all enemy Units.

**(4) Jacobi Trash Plebian, Unit, Human, Rare, Vainglorious, \#111**  
4/4  
**Cry:** cast **Teleport Beans** on all units on the board  
Immune to teleport beans  
\~\~\~  
4/4  
**Cry:** cast **Teleport Beans** on all enemy units on the board, cast **Radiant Teleport Beans** on all allies on the board  
Immune to teleport beans

**(1) Level Juice, Spell, Item, Consumable-Item, Jelly-Bean, Common, Vainglorious, \#112**  
Transform a Unit on the field or in your hand into one that is better in every way. {For AI: Costs (1) more, has higher stats, has more lines of code, higher rarity (if possible)}  
\~\~\~  
Transform a Unit on the field or in your hand into one that is better in every way. It’s also Radiant.

**(2) Pound Packer, Unit, Human, Common, Vainglorious, \#113**  
7/7  
**Start of Turn**: This is affected by the next stage of **Shwarma Law**.  
\~\~\~  
14/14  
**Activate**: This is affected by the next stage of **Shwarma Law**.

**(1) Scout Trap, Trap, Item, Consumable-Item, Common, Vainglorious, \#114**  
The enemy’s Pareto Optimal play is revealed to you in their hand. **Reveal** when they play that card if it’s a Unit: Deal 7 damage to it.  
\~\~\~  
The enemy’s Pareto Optimal play is revealed to you in their hand. **Reveal** when they play that card if it’s a Unit: Deal 14 **Cleave** damage to it.

**(1) Scout Mine, Trap, Item, Consumable-Item, Common, Vainglorious, \#115**  
The enemy’s Pareto Optimal play is revealed to you in their hand. **Reveal** when they play that card if it’s a Backrow: Give it **Brittle 1**.  
\~\~\~  
The enemy’s Pareto Optimal play is revealed to you in their hand. **Reveal** when they play that card if it’s a Backrow: Give all their Backrow **Brittle 1**.

**(3) Superscout 2000, Field Spell, Item, Utility-Item, Epic, Vainglorious, \#115**  
**Durability 3**  
**Activate:** Summon a **Scout Mine** or **Scout Cam**.  
\~\~\~  
**Durability 3**  
**Activate:** Summon a Radiant **Scout Mine** or Radiant **Scout Cam**.

**(4) Contraption, Field Spell, Item, Utility-Item, Epic, Vainglorious, \#116**  
**Durability 2**  
**Activate:** Discover a (2) cost Trap and choose to Fuse it with a **Scout Mine** or **Scout Cam**.  
\~\~\~  
**Durability 2**  
**Activate:** Discover a Radiant (2) cost Trap and choose to Fuse it with a Radiant **Scout Mine** or Radiant **Scout Cam**.

**(4) Aftershock, Field Spell, Item, Crystal-Item, Epic, Vainglorious, \#117**  
After a friendly Unit attacks, gain **Spell Damage \+1** for the turn.  
**Activate**: Deal 2 damage to a random enemy 1 time. Times improved by **Spell Damage**.  
\~\~\~  
After a friendly Unit attacks, gain **Spell Damage \+2** for the turn.  
**Activate**: Deal 2 damage to a random enemy 1 time. Times improved by **Spell Damage**.

**(2) Eve of Harvest, Field Spell, Item, Crystal-Item, Vainglorious, Rare, \#118**  
**Spell Damage \+1**  
**Aura:** Your Spells have **Lifesteal**.   
Upon healing 15 Health tribute this and make a card in your hand radiant  
\~\~\~  
**Spell Damage \+2**  
**Aura:** Your Spells have **Lifesteal**.   
Upon healing 10 Health tribute this and make a card in your hand radiant.

**(1) KY’s Archive, Spell, KY, Vainglorious, Rare, \#118**  
**Discover** one of 3 cards that have been changed frequently, then one of 3 patches each where the card has had a different effect. Add that version to your hand.  
*{changed frequently implies 3 or more non system-mechanical changes, i.e., the rock was nerfed when we reworked indestructible to no longer allow for defense position / taunt, that would count as a system change versus reducing in mana or increasing in stats would be a non system mechanic change; patches should just be numbers like KY’s trial}*  
\~\~\~  
**Discover** one of 3 cards that have been changed frequently, then one of 3 patches each where the card has had a different effect. Add the **Radiant** version to your hand.  
*{changed frequently implies 3 or more non system-mechanical changes, i.e., the rock was nerfed when we reworked indestructible to no longer allow for defense position / taunt, that would count as a system change versus reducing in mana or increasing in stats would be a non system mechanic change; patches should just be numbers like KY’s trial}*

**(1) Soulfire, Spell, Vainglorious, Rare, \#119**  
**Disenchant, Flashback**  
Deal 2 damage. Deals double damage when cast from the Graveyard.  
\~\~\~  
Deal 4 damage. Deals double damage when cast from the Graveyard.

**(1) Rivershop, Field Spell, Vainglorious, Quickdraw, Legendary, \#120**  
**Immutable, Immune to Spells, Indestructible**  
**Aura:** The Shop *{stinkyscape shop}* offers Items and Vainglorious cards for both players *{guaranteed one item, and equal odds for the other three to be stinkyscape of vainglorious cards; items are 25% cheaper than their equiv mana cost expected}*  
**Aura:** Start of either players turn they gain \+10 credits, on when either player destroys a unit they gain \+7 credits  
\~\~\~  
**Immutable, Immune to Spells, Indestructible**  
**Aura:** The Shop *{stinkyscape shop}* offers Items and Vainglorious cards *{guaranteed one item, and equal odds for the other three to be stinkyscape of vainglorious cards; items are 25% cheaper than their equiv mana cost expected}*  
**Aura:** Start of either players turn they gain \+10 credits, on when either player destroys a unit they gain \+7 credits  
**Aura:** Whenever you gain credits you gain 40% more

**(1) Cull, Field Spell, Vainglorious, Rare, \#121**  
**Indestructable**  
**Quest:** Destroy 10 units, whenever you destroy a unit gain \+2 credits and heal your hero 1 health  
**Reward:** Gain 50 credits immediately then tribute this  
\~\~\~  
**Indestructable**  
**Quest:** Destroy 10 units, whenever you destroy a unit gain \+5 credits and heal your hero 2 health  
**Reward:** Gain 120 credits immediately then tribute this

**(1) Questing Adventurer, Unit, Quickdraw, Human, Vainglorious, Epic, \#122**  
2/3  
**Cry:** Embark on a quest *{summon a random quest, trigger its cry/act as if its played if relevant}*  
\~\~\~  
4/6  
**Cry:** Embark on a **Radiant** quest *{summon a random quest, trigger its cry/act as if its played if relevant}*

**(3) Commander of the Guard, Unit, Human, Disciple, Epic, Vainglorious, \#123**  
2/6  
**Can’t Defend**  
**Armor 6**  
**Disciple of Catherine**

- Add **Catherine** to your hand and summon two **Sheeple**  
- If **Catherine** is already **Mighty** instead gain “After **Catherine** deals damage this attacks their attacker too” 

\~\~\~  
4/12  
**Can’t Defend**  
**Armor 12**  
**Disciple of Catherine**

- Add **Radiant Catherine** to your hand and summon two **Sheeple**  
- If **Catherine** is already **Mighty** instead **Vanilla** all units in your opponents hand and gain “After **Catherine** deals damage this attacks their attacker too”

**(1) Songbird, Unit, Human, Disciple, Epic, Vainglorious, \#124**  
1/3  
**Disciple of Viola**

- Add **Viola** to your hand and cast either a **Harmony Note** or a **Discord Note,** your next **Viola** will remember this *{as in will start with either a harmony note or discord note}*  
- If **Viola** is already **Mighty** instead Add a **Harmony Note** and a **Discord Note** to your hand, they cost (0)

\~\~\~  
2/6  
**Disciple of Viola**

- Add **Radiant Viola** to your hand and cast either a **Radiant Harmony Note** or a **Radiant Discord Note,** your next **Viola** will remember this *{as in will start with either a harmony note or discord note}*  
- If **Viola** is already **Mighty** instead Add a **Radiant Harmony Note, Harmony Note, Discord Note,** and **Radiant Discord Note** to your hand, they cost (0)

**(3) Blackfeather, Unit, Human, Epic, Vainglorious, \#125**  
**Evasive, Rush**  
1/6  
When this attacks a **Human Allure** it  
\~\~\~  
**Evasive, Rush**  
2/12  
When this attacks a **Unit Allure** it

**(4) Entrench, Field Spell, Epic, Vainglorious, \#126**  
**Cry:** Summon two **Defense-Items**  
**Aura:** Your front-row is **Locked**  
**Activate: Tribute** this at the start of your next turn  
\~\~\~  
**Cry:** Summon two **Radiant** **Defense-Items**  
**Aura:** Your front-row is **Locked**  
**Activate: Tribute** this

**(4) Silvernail, Unit, Human, Epic, Vainglorious, \#127**  
11/5  
**Ranged**  
**Cry**: Stretch a tripwire across either the enemy Unit zones or Backrow zones. When they play a card along it, lock that zone.  
\~\~\~  
22/10  
**Ranged**  
**Cry**: Stretch a tripwire across both the enemy Unit zones or Backrow zones. When they play a card along it, lock that zone.

**(4) Ultimate Bravery, Spell, Epic, Vainglorious, \#128**  
**Cry:** Add a **Common Item** of each type *{defense item, power item, crystal item, utility item, consumable item}* to your hand, they cost (0)   
\~\~\~  
**Cry:** Add a **Radiant** **Common Item** of each type *{defense item, power item, crystal item, utility item, consumable item}* to your hand, they cost (0) 

**(6) 5v5 ARAM, Spell, Rare, Vainglorious, \#129**  
**Float** reduces cost  
**Unlucky 2**  
**Summon** 5 random **Vainglorious Units**  
\~\~\~  
**Float** reduces cost  
**Summon** 5 random **Vainglorious Units**

**(4) 3v3 ARAM, Spell, Rare, Vainglorious, \#130**  
**Unlucky 2**  
**Summon** 3 random **Vainglorious Units**  
\~\~\~  
**Summon** 3 random **Vainglorious Units**

**(2) Brazen Billy, Spell, Human, Common, Vainglorious, \#131**  
6/4  
**Cry:** Add a random **Power Item** to your hand  
**Aura:** Your units **Can’t** **Defend** but gain **Crit 10**  
\~\~\~  
12/8  
**Cry:** Add a random **Radiant Power Item** to your hand  
**Aura:** Your units **Can’t** **Defend** but gain **Crit 20**

**(3) Turret, Unit, Common, Vainglorious, \#132**   
7/5  
**Flexible, Ranged**  
Has **Armor 5** while no enemy Unit is across from this.  
\~\~\~  
14/10  
**Flexible, Ranged**  
Has **Armor 10** while no enemy Unit is across from this.

**(1) Disenchant Button, Spell, Human, Legendary, Vainglorious, \#133**  
Your cards have **Disenchant**   
When you **Disenchant** a card gain \+5/+10/+15/+20/+25 **credits** corresponding to its rarity  
\~\~\~  
Your cards have **Disenchant**  
When you **Disenchant** a card gain \+10/+20/+30/+40/+50 **credits** corresponding to its rarity

**(1) Travel Boots, Field Spell, Item, Utility-Item, Common, Vainglorious, \#134**  
**Durability 2**  
**Aura:** Your Units with 3 or less attack have **Rush**.  
**Activate**: Transform a friendly Unit into a **Rush Token**.   
\~\~\~  
**Durability 2**  
**Aura:** Your Units with 6 or less attack have **Rush**.  
**Activate**: Transform a friendly Unit into a Radiant **Rush Token**.

**(2) Journey Boots, Field Spell, Item, Utility-Item, Rare, Vainglorious, \#135**  
**Durability 3**  
**Activate:** Give a Unit **Rush**.  
**Activate**: Give a Unit **Windfury**.  
**Activate**: Give a Unit **Frenzy**.  
\~\~\~  
**Durability 6**  
**Activate:** Give a Unit **Rush**.  
**Activate**: Give a Unit **Windfury**.  
**Activate**: Give a Unit **Frenzy**.

**(1) Shoe Seller, Unit, Human, Common, Vainglorious, \#136**  
3/2  
**Rush**  
**Cry:** Add a **Boots** card to your hand  
\~\~\~  
6/4  
**Rush**  
**Cry:** Add a **Radiant** **Boots** card to your hand, it costs (1) less

**(1) Small Shopper, Unit, Human, Common, Vainglorious, \#137**  
2/2  
**Overload (1)**  
**Cry:** Cast a random **Consumable-Item** intelligently  
\~\~\~  
4/4  
**Overload (1)**  
**Cry:** Cast a random **Radiant** **Consumable-Item** intelligently

**(0) Big Haul, Spell, Common, Vainglorious, \#138**  
Add 3 random **Consumable-Item** to your hand, give them **Temporary 1**  
\~\~\~  
Add 3 random **Consumable-Item** to your hand

**(3) Consumable Subscription, Spell, Epic, Vainglorious, \#139**  
Now and for the rest of the game at the start of your turn add a **Consumable-Item** to your hand, it costs (0)  
\~\~\~  
Now and for the rest of the game at the start of your turn add a **Radiant** **Consumable-Item** to your hand, it costs (0)

**(2) Scrappy Inventor, Unit, Human, Rare, Vainglorious, \#140**  
4/5  
**Cry:** Summon a random **Utility-Item Permanent,** give it **Brittle 2**  
\~\~\~  
8/10  
**Cry:** Summon a random **Utility-Item Permanent,** give it **Brittle 2**

**(1) Gold Treant, Unit, Rare, Vainglorious, \#141**  
5/2  
**Rush**  
**Can be played for either side**  
**Death:** give your opponent 30 **credits**  
\~\~\~  
10/4  
**Rush**  
**Death:** give yourself 30 **credits**

**(1) Healing Treant, Unit, Rare, Vainglorious, \#142**  
5/2  
**Rush**  
**Can be played for either side**  
**Death:** cast a **Halcyon Potion** for your opponent  
\~\~\~  
10/4  
**Rush**  
**Death:** cast a **Halcyon Potion** for yourself

**(1) Crystal Treant, Unit, Rare, Vainglorious, \#143**  
5/2  
**Rush**  
**Can be played for either side**  
**Death:** summon a **Crystal Infusion** for your opponent  
\~\~\~  
10/4  
**Rush**  
**Death:** summon a **Crystal Infusion** for yourself

**(1) Weapon Treant, Unit, Rare, Vainglorious, \#144**  
5/2  
**Rush**  
**Can be played for either side**  
**Death:** summon a **Weapon Infusion** for your opponent  
\~\~\~  
10/4  
**Rush**  
**Death:** summon a **Weapon Infusion** for yourself

**(1) Book of Treants, Spell, Epic, Vainglorious, \#145**  
Add a **Radiant Treant** to your hand, it costs (2)  
\~\~\~  
Add a **Radiant Treant** to your hand, it costs (0)

**(1) Living Forest, Spell, Epic, Vainglorious, \#146**  
Summon each **Treant** for your opponent  
\~\~\~  
Summon each **Treant** for your opponent, they cannot **Attack**

**(3) Treant Summoning, Spell, Epic, Vainglorious, \#147**  
Summon each **Treant** for your yourself  
\~\~\~  
Summon each **Radiant** **Treant** for your opponent

**(4) Gold Miner, Unit, Epic, Vainglorious, \#148**  
5/5  
**End of turn: Mine gold** increasing the credits given on Death by 20  
**Death:** Gain 20 credits  
**Aura:** If it is past turn 10 this transforms into **The Kraken**  
\~\~\~   
10/10  
**End of turn: Mine gold** increasing the credits given on Death by 20  
**Death:** Gain 20 credits  
**Aura:** If it is past turn 10 this transforms into **The Kraken**

**(4) The Kraken, Unit, Epic, Vainglorious, \#149**  
**Tribute 2**  
**Can’t attack**  
**Can’t defend**  
**Immutable**  
**End of EITHER player’s turn: Attack** down this lane *{attacks the unit right in front, the backrow, then the hero, ignores taunt}*  
6/28  
\~\~\~   
**Tribute 2**  
**Can’t attack**  
**Can’t defend**  
**Immutable**  
**End of EITHER player’s turn: Attack** down this lane *{attacks the unit right in front, the backrow, then the hero, ignores taunt}*  
12/56

**(1) Munion Seed, Field Spell, Fruit, Common, Vainglorious, \#150**  
**Animated**  
**Start of Turn** even while in hand**:** Gain \+2/+2.  
\~\~\~  
**Animated**  
**Start of Turn** even while in hand**:** Gain \+2/+2.

**(2) Skaarf, Unit, Rare, Vainglorious, \#151**  
6/3  
**Flying**  
**Cry**: Summon a **Goo Puddle** in an empty enemy zone. {For AI: of your choice}  
\~\~\~  
12/6  
**Flying**  
**Cry**: Summon a Radiant **Goo Puddle** in an empty enemy zone. 

**(1) Goo Puddle, Field Spell, Token, Rare, Vainglorious, \#151.1**  
**Flexible**  
Can be **Stacked** on.  
When a Unit **Stacked** on this is attacked, **Burn 3** it.  
\~\~\~  
**Flexible**  
Can be **Stacked** on.  
When a Unit on this is attacked, **Burn 6** it.

**(3) Lorelai, Unit, Rare, Vainglorious, \#152**  
2/6  
**Activate:** Bounce a unit *{uses two durability}*  
**Activate:** Give a unit divine shield  
**Durability 2**  
\~\~\~  
4/12  
**Activate:** Bounce a unit *{uses two durability}*  
**Activate:** Give a unit divine shield  
**Durability 4**

**(3) Rona, Unit, Human, Rare, Vainglorious, \#153**  
6/3  
**First strike, Frenzy**  
After this destroys a unit, summon **Ruptured Ground** where it was  
\~\~\~  
12/6  
**First strike, Frenzy, Rush**  
After this destroys a unit, summon **Radiant Ruptured Ground** where it was

**(1) Ruptured Ground, Unit, Token, Rare, Vainglorious, \#153.1**  
0/5  
**Immutable, Can’t attack, Can’t defend, Brittle 2**  
Any unit can be stacked on top of this but takes 3 damage  
\~\~\~   
0/10  
**Immutable, Can’t attack, Can’t defend, Brittle 3**  
Any unit can be stacked on top of this but takes 6 damage

**(2) Petal, Unit, Rare, Vainglorious, \#154**  
1/1  
**Cry:** Add 4 **Munion Seeds** to your hand. Each excess burned accelerates the growth of **Munion Seeds** in your hand by a turn.  
\~\~\~  
2/2  
**Cry:** Add 4 Radiant **Munion Seeds** to your hand. Each excess burned accelerates the growth of **Munion Seeds** in your hand by a turn.

**(X) Common Trace, Spell, Common, Trace, Vainglorious, \#155**  
**End of turn:** Transform this into a random common card *{transformed card inherits this until played like book of wildfire}*  
\~\~\~  
**End of turn:** Transform this into a random **Radiant** common card *{transformed card inherits this until played like book of wildfire}*

**(X) Rare Trace, Spell, Rare, Trace, Vainglorious, \#156**  
**End of turn:** Transform this into a random Rare card *{transformed card inherits this until played like book of wildfire}*  
\~\~\~  
**End of turn:** Transform this into a random **Radiant** Rare card *{transformed card inherits this until played like book of wildfire}*

**(X) Epic Trace, Spell, Epic, Trace, Vainglorious, \#157**  
**End of turn:** Transform this into a random Epic card *{transformed card inherits this until played like book of wildfire}*  
\~\~\~  
**End of turn:** Transform this into a random **Radiant** Epic card *{transformed card inherits this until played like book of wildfire}*

**(X) Legendary Trace, Spell, Legendary, Trace, Vainglorious, \#158**  
**End of turn:** Transform this into a random legendary card *{transformed card inherits this until played like book of wildfire}*  
\~\~\~  
**End of turn:** Transform this into a random **Radiant** legendary card *{transformed card inherits this until played like book of wildfire}*

**(X) Mythic Trace, Spell, Mythic, Trace, Vainglorious, \#159**  
**End of turn:** Transform this into a random mythic card *{transformed card inherits this until played like book of wildfire}*  
\~\~\~  
**End of turn:** Transform this into a random **Radiant** mythic card *{transformed card inherits this until played like book of wildfire}*

**(1) Pair of Traces, Spell, Rare, Vainglorious, \#160**  
Add 2 random **Traces** to your hand  
\~\~\~  
Add 2 random **Radiant** **Traces** to your hand

**(3) Ocean Tracenami, Unit, Human, Rare, Vainglorious, \#161**  
6/6  
**Cry:** Discard your hand and replace it with **Traces**  
\~\~\~  
12/12  
**Cry:** Discard your hand and replace it with **Radiant Traces**

**(2) Weighted Trace, Spell, Epic, Vainglorious, \#XX**  
Add a random trace to your hand, it always costs (0)  
\~\~\~  
Add a random radiant trace to your hand, it always costs (0)

**(4) Joule, Unit, Human, Legendary, Vainglorious, \#162**  
**Stack**  
6/12  
**Aura:** Has Armor \+5 from unit attack this in the same or adjacent lanes   
**Activate:** Jump to a different lane and switch to attack position for the rest of your turn  
**Activate:** Deal 4 **Pierce** damage to all units in this lane  
\~\~\~  
**Stack**  
12/24  
**Aura:** Has Armor \+10 from unit attack this in the same or adjacent lanes   
**Activate:** Jump to a different lane   
**Activate:** Deal 8 **Pierce** damage to all units in this lane

**(3) Roll Lock: Top, Spell, Rare, Roll-Lock, Vainglorious, \#163**  
Summon a Top Loser and Top Mobile Loser, add 

* **Miho**  
* **Grumpjaw**  
* **Blackfeather**  
* **Rona**  
* **Glaive**  
* **Joule**

To your hand.  
\~\~\~  
All cards summoned and added are **Radiant**

**(3) Roll Lock: Jungle, Spell, Rare, Roll-Lock, Vainglorious, \#164**  
Summon a Jungle Loser and Jungle Mobile Loser, add 

* **Krul**  
* **Taka**  
* **Alpha**  
* **Koshka**  
* **Catherine**  
* **Malene**

To your hand.  
\~\~\~  
All cards summoned and added are **Radiant**

**(3) Roll Lock: Mid, Spell, Rare, Roll-Lock, Vainglorious, \#165**  
Summon a Mid Loser and Mid Mobile Loser, add 

* **Ishtar**  
* **Petal**  
* **Celeste**  
* **Baron**  
* **Skaarf**  
* **Lyra**

To your hand.  
\~\~\~  
All cards summoned and added are **Radiant**

**(3) Roll Lock: Support, Spell, Rare, Roll-Lock, Vainglorious, \#166**  
Summon a Support Loser and Sipport Mobile Loser, add 

* **Lance**  
* **Ardan**  
* **Churnwalker**  
* **Yates**  
* **Phinn**  
* **Lorelai**

To your hand.  
\~\~\~  
All cards summoned and added are **Radiant**

**(3) Roll Lock: Bot, Spell, Rare, Roll-Lock, Vainglorious, \#167**  
Summon a Bot Loser and Bot Mobile Loser, add 

* **Kestrel**  
* **Ringo**  
* **Baptiste**  
* **SAW**  
* **Viola**  
* **Vox**

To your hand.  
\~\~\~  
All cards summoned and added are **Radiant**

**(8) Roll Queue Enabled, Spell, Rare, Vainglorious, \#168**  
**Float** reduces cost  
Summon a perfect team *{as in a non-token card from Roll Locks where lane one is Top, lane two is Jungle, Mid, Support, Bot respective; trigger their cries}*  
\~\~  
**Float** reduces cost  
Summon a perfect **Radiant** team 

**(4) Meta Plays, Spell, Epic, Vainglorious, \#169**  
Summon a **Midlane Unit** and a **Support Unit** *{as in a non-token card from Roll Lock Mid, and Roll Lock Support, trigger their cries}* when one dies, the other dies  
\~\~\~  
Summon a **Radiant Midlane Unit** and a **Radiant Support Unit {***as in a non-token card from Roll Lock Mid, and Roll Lock Support, trigger their cries}* when one dies, the other dies

**(2) Gachaholics Anonymous, Field Spell, Epic, Vainglorious, \#170**  
**Activate:** Add a Luck-based card to your hand. Give it **Disenchant** and Lucky \+1 sometimes.  
\~\~\~  
**Activate:** Add a Luck-based card to your hand. Give it **Disenchant** and Lucky \+1-5 sometimes.

**(0) Swear Roll, Spell, Rare, Vainglorious, \#171**  
*{Swear loyalties but for roll-lock}*

**(2) Crystal Miner, Unit, Rare, Vainglorious, \#172**  
5/7  
**Cry**: The Marketplace now contains Vainglorious cards.  
**Activate Attack**: Add 3 Resources to your hand.  
{For AI flavor: He got replaced by Minion Miner}  
\~\~\~  
10/14  
**Cry**: The Marketplace now contains Vainglorious cards.  
**Activate Attack**: Add 3 Radiant Resources to your hand.

**(2) One Trick, Spell, Epic, Vainglorious, \#173**  
Add a Roll Lock unit to your hand, make it **Radiant**   
\~\~\~  
Add a Roll Lock unit to your hand, make it **Radiant**, it costs (0)

**(3) Two Trick, Spell, Epic, Vainglorious, \#174**  
Add two Roll Locked units to your hand, make it **Radiant**   
\~\~\~  
Add a Roll Locked units to your hand, make it **Radiant**, it costs (0)

**(2) Release a Beast, Spell, Rare, Vainglorious, \#176**  
Summon a random **Frenzy** unit, it continuously attack enemy units until it dies or there are no enemies left  
\~\~\~  
Summon a random **Radiant** **Frenzy** unit, it continuously attack enemy units until it dies or there are no enemies left

**(4) Malene, Unit, Legendary, Vainglorious, \#177**  
4/4  
**Heroic, Flashback**  
**Mighty** when you **Flashback** this.

- Additional Effects  
  - Light Ribbons  
    - Deal 4 damage to 4 random Units on the enemy field or in their hand. Any that survive are **Frozen**.  
  - Shadow Tendrils  
    - Deal 4 damage to 4 random Units on the enemy field or in their hand. Any that survive gain **Fragile**.  
  - Royal Amnesty  
    - Gain \+4/+4 and **Divine Shield**.  
  - Wicked Escapade  
    - Gain **Reborn** and **Discover** one of the other additional effects to gain on **Death**.

\~\~\~  
8/8  
**Heroic, Flashback, Disenchant**  
**Mighty** when you **Flashback** this.

**(1) Manor Attendant, Unit, Human, Epic, Vainglorious, \#178**  
1/2  
**Disciple of Malene**

- Add **Malene** to your hand and gain “**Death**: Reduce the cost of **Malene** by (1)”.  
- If **Malene** is already in your Graveyard**,** enemy Units cost (1) more next turn.

\~\~\~  
2/4  
**Disciple of Malene**

- Add Radiant **Malene** to your hand and gain “**Death**: Reduce the cost of **Malene** by (2)”.  
- If **Malene** is already in your Graveyard**,** enemy Units cost (2) more next turn.

**(2) Miho Main, Unit, Human, Acclaimed, Legendary, Vainglorious, \#179**  
2/2  
**Disciple of Miho**

- Add **Miho** to your hand and summon a **Minion’s Foot**.  
- If **Miho** is already **Mighty,** summon a random Dormant Unit instead and give her a cool alternate skin.

\~\~\~  
4/4  
**Disciple of Miho**

- Add Radiant **Miho** to your hand and summon a **Minion’s Foot**.  
- If **Miho** is already **Mighty,** summon a random Radiant Dormant Unit instead and give her a cool alternate skin.

**Minions all innate have the minion tag,** when a card summons a minion at random the odds are as follows: 40%,40%,15%,5% for stabby, shooty, big, captain respectively.

**(1) Stabby Minion, Unit, Common, Vainglorious, \#Token**  
3/1  
**Flexible**  
**Death**: You gain \+7 credits  
\~\~\~  
6/2  
**Flexible**  
**Death:** You gain \+14 credits

**(1) Shooty Minion, Unit, Common, Vainglorious, \#Token**  
2/1  
**Ranged**  
**Flexible**  
**Death**: You gain \+7 credits  
\~\~\~  
4/2  
**Ranged**  
**Flexible**  
**Death:** You gain \+14 credits

**(2) Big Minion, Unit, Common, Vainglorious, \#Token**  
2/5  
**Ranged, Pierce**  
**Flexible**  
**Death**: You gain \+10 credits  
\~\~\~  
4/10  
**Ranged, Pierce**  
**Flexible**  
**Death:** You gain \+20 credits

**(3) Minion Captain, Unit, Rare, Vainglorious, \#Token**  
3/6  
**Aura:** Your other minions gain \+1/+1  
**Flexible**  
**Death**: You gain \+30 credits  
\~\~\~  
6/12  
**Aura:** Your other minions gain \+1/+1  
**Flexible**  
**Death**: You gain \+60 credits

**(4) Minion Miner, Unit, Rare, Vainglorious, \#180**  
3/10  
**Can’t attack**  
**Flexible**  
**Activate:** Summon a minion  
**Aura:** Your minions gains \+3/+3  
\~\~\~  
6/20  
**Can’t attack**  
**Flexible**  
**Activate 2:** Summon a minion **Lucky 1**  
**Aura:** Your minions gains \+6/+6

**(2) Minion Trickle, Spell, Rare, Vainglorious, \#181**  
Summon 2 random minions  
\~\~\~  
Summon 2 random **Radiant** minions

**(4) Minion Wave, Spell, Rare, Vainglorious, \#182**  
Summon 2 stabby minions, 2 shooty minions, 1 big minion *{33% chance that the big minion is replaced with a minion captain}*  
\~\~\~  
Summon 2 **Radiant** stabby minions, 2 **Radiant** shooty minions, 1 **Radiant** big minion *{33% chance that the big minion is replaced with a **Radiant** minion captain}*

**(3) Minion Cave, Field Spell, Rare, Vainglorious, \#183**  
**Activate:** Summon a random minion  
\~\~\~  
**Activate:** Summon a random **Radiant** minion

**(2) Minion Tower, Spell, Rare, Vainglorious, \#184**  
Summon a random minion, and stack two random minions above it  
\~\~\~  
Summon a random **Radiant** minion, and stack two random **Radiant** minions above it

**(2) Armory, Spell, Epic, Vainglorious, \#185**  
0/3  
**Can’t defend**  
**Flexible**  
**Aura:** Your units have **Armor \+2,** immune to damage if there is a friendly unit in the same lane as this  
**Aura:** If you have 3 or more **Armorys** your hero is immune to damage  
**Death:** Summon a random Minion  
\~\~\~  
0/6  
**Can’t defend**  
**Flexible**  
**Aura:** Your units have **Armor \+4,** immune to damage if there is a friendly unit in the same lane as this  
**Aura:** If you have 3 or more **Armorys** your hero is immune to damage  
**Death:** Summon a random **Radiant** Minion

**(4) Armory Buildout, Spell, Epic, Vainglorious, \#186**  
Summon 3 **Armory**  
\~\~\~  
Summon 3 **Radiant** **Armory**

**(12) Halcyon Fold, Spell, Epic, Vainglorious, \#187**  
Costs (1) less per turn the game has gone on for  
Summon a **turrets**, a **gold miner**, a **crystal miner**, and **the kraken**  
\~\~\~  
*{radiant summons}*

**(16) Sovereigns Rise, Spell, Epic, Vainglorious, \#187**  
Costs (1) less per turn the game has gone on for  
**Summon 2 turrets, 3 armory, a vain crystal, blackclaw, ghostwing**  
*{place smartly}*  
\~\~\~  
*{radiant summons}*

**(2) Ghostwing, Unit, Epic, Vainglorious, \#188**  
5/4  
**Flying, Windfury**  
Most be played in Lane 2 or 4  
**Death:** Make the unit that destroyed this **Radiant**  
\~\~\~  
10/8  
**Flying, Windfury, Rush**  
Most be played in Lane 2 or 4  
**Death:** Make the unit that destroyed this **Radiant**

**(4) Blackclaw, Unit, Epic, Vainglorious, \#189**  
4/16  
**Armor 2**  
**Tribute 3**  
Must be played in the midlane  
**Damage** dealt also burns  
**End of EITHER player’s turn: Attack** down this lane *{attacks the unit right in front, the backrow, then the hero, ignores taunt}*  
\~\~\~  
8/32  
**Armor 4**  
**Tribute 3**  
Must be played in the midlane  
**Damage** dealt also burns  
**End of EITHER player’s turn: Attack** down this lane *{attacks the unit right in front, the backrow, then the hero, ignores taunt}*

**(0) Deal with the Devil, Unit, Mythic, Quickdraw, Vainglorious, \#190**  
**End of turn:** Discard this  
**Cast when discarded** *{Random outcome}*  
Make a deal with the devil for great rewards at a large cost *{choose one of the options below}*

- Metal Flesh  
  - Set your HP to (1) give your hero Armor 15%30  
- Midas’s Touch  
  - All your units are **radiant** but gain Fragile *{radiant also makes all cards radiant}*  
- Crowdsourced Help  
  - Summon a **Wardrum Blob**, something is off with it *{after your wardrum blob does an action it gains stacking 20% chance to do something harmful instead of helpful, first turn it triggers is 100% chance for helpful, then 80%, then 60% etc} {radiant makes stacking chance 10%}*   
- Payday Loan  
  - Set your max mana to 8%10, at the end of your turn reduce your max mana by 1

\~\~\~  
*{see above}*

**(4) Vain Crystal, Unit, Legendary, Losecon, Vainglorious, \#191**  
**Cry: Infuse** your vain crystal with your life giving it strength at the cost of health *{as in it gains death lose this amount of your current health}*  
**Infusion none**   
4/8%8/16  
**Armor 3%6**  
**Can’t Attack**  
**Activate:** Cast either %Radiant% **Rupture Cascade** or %Radiant% **Halcyon Missiles**  
**Infusion 40% of your life**  
4/10%8/20  
**Armor 4%8**  
**Can’t Attack**  
**Activate:** Cast %Radiant%  **Rupture Cascade** and %Radiant% **Halcyon Missiles**  
**Infusion 80% of your life**  
6/14%12/28  
**Immune to Spells**  
**Armor 6%12**  
**Can’t Attack**  
**Activate:** Cast %Radiant% **Rupture Cascade** and %Radiant% **Halcyon Missiles**  
**Infusion 100% of your life *{lose con}***  
8/20%16/40  
**Immune to Spells**  
**Armor 8%16**  
**Can’t Attack**  
**Activate 2:** Cast %Radiant% **Rupture Cascade** and %Radiant% **Halcyon Missiles**

**(4) Call to Chaos (Vain Edition), Spell, Legendary, Call to Chaos, Vainglorious, \#192**  
???  
*(One of the following random effects)*

1. Summon a **40% infused vain crystal** without **death**  
2. Fill your board with random Minions  
3. Fill your board with **Radiant Treants**  
4. Set your max hand size to 15, then add one of each drake to your hand  
5. Summon a radiant rush token, give all cards in your hand, board, and deck crit \+25 and luck \+2  
6. Summon the Kraken or Blackclaw in the midlane {exile the card under it}  
7. Fill your hand with traces, their cards always cost (0)  
8. GOLEM: summon the Vain or Glory Golem  
9. OTHER CHAOS: your cards in your hand and deck gain disenchant, for the rest of the game when you disenchant you have a 25% chance to cast a random call to chaos   
10. RANDOM CHAOS: Cast a random **Call to Chaos**

\~\~\~  
\!\!\!  
*(three effects)*

**(4) Vain Golem, Unit, Golem, Legendary, Vainglorious, \#192.1**  
8/8  
Rush, Frenzy  
After this attacks increase the death minion amount by 1 and gain Lucky \+1  
Death: Summon 3 random minions  
\~\~\~  
16/16  
{summons radiant minions}

**(4) Glory Golem, Unit, Golem, Legendary, Vainglorious, \#192.2**  
8/8  
Rush, Windfury  
When this attacks summon a random item   
\~\~\~  
16/16  
{items summoned are radiant}

**(4) Call to Chaos (Glorious Edition), Spell, Legendary, Call to Chaos, Vainglorious, \#193**  
???  
*(One of the following random effects)*

1. Add a **Heroic** card to your hand, it is **mighty** and costs (0)  
2. Add a **Heroic** card to your hand, it is **radiant** and costs (0)  
3. Add two disciples to your hand, they cost (0)  
4. Fill your back row with Items  
5. Summon a breaking point anda krul, make one of them radiant   
6. Fill your hand with radiant consumables that cost (0)  
7. Cast a vainglorious card that costs (5) or more  
8. Embark on a quest, add a tylannt to your hand  
9. OTHER CHAOS: for the rest of the game your cards gain crit \+10, when you crit cast a random call to chaos  
10. RANDOM CHAOS: Cast a random **Call to Chaos**

\~\~\~  
\!\!\!  
*(three effects)*

**(3) Diamond Hands,** Field Spell, Rare, Vainglorious, \#194  
The first time each of your units falls {or would fall} below half health, cancel the remaining damage and gain \+1 credit.  
\~\~\~  
The first time each of your units falls {or would fall} below half health, cancel the remaining damage and gain \+10 credits.  
Draw 1

**(2) Black Hands, Field Trap, Rare, Vainglorious, \#195**  
Reveals the first time your opponent plays two units in the same turn.   
Aura: the first two units your opponent plays each turn immediately attack each other  
\~\~\~  
Reveals the first time your opponent plays two units in the same turn.   
Aura: the first two units your opponent plays each turn have fragile and immediately attack each other.

**(4) Certified Throwcon, Field Spell, Legendary, Vainglorious, \#196**  
Brittle 3  
Cry: Summon a Contraptions to left and right of this, they have an additional durability.  
Aura: your units and field spells you play are replaced with scout traps with stack and flexible  
\~\~\~  
{scout traps and contraptions are radiant}  
{Gain activate: tribute this}

**(1) Tempo Discard, Field Spell, Rare, Vainglorious, \#197**  
**Start of turn:** Discard a random card in your hand  
**End of turn:** Give a card in your hand **Cast When Discarded**  
\~\~\~  
**Lucky 2**  
**Start of turn:** Discard a random card in your hand  
**End of turn:** Give a card in your hand **Cast When Discarded**

**(1) Stinky Coder, Unit, Human, Common, Vainglorious, \#198**  
2/1  
**Cry:** Discard the highest cost card in your hand  
**Death:** Add three copies of the card into your hand  
\~\~\~  
4/2  
**Cry:** Discard the highest cost card in your hand  
**Death:** Add three **Radiant** copies of the card into your hand

**(3) The Forgotten, Unit, Epic, Vainglorious, \#198**  
**Disenchant, Summon** when Discarded  
7/5  
When Disenchanted your opponent discards two random cards from their hand  
**End of turn:** Exile a card in your GY  
**Death:** Summon a **Echoes of the Forgotten**  
\~\~\~  
**Disenchant, Summon** when Discarded  
14/10  
When Disenchanted your opponent discards four random cards from their hand  
**End of turn:** Exile a card in your GY  
**Death:** Summon a **Radiant** **Echoes of the Forgotten**

**(1) A Dance with Fate, Field Spell, Quest, Epic, Vainglorious, \#199**  
**Aura:** Whenever you don’t crit take 1 damage and then increase the damage you take by 1  
**Aura:** Your units have **Crit 50**  
**Activate:** Tribute this  
**Quest:** Crit 3 times in a row  
**Reward:** Increase the **Crit** to **100**  
\~\~\~  
**Aura:** Whenever you don’t crit take 1 damage and then increase the damage you take by 1  
**Aura:** Your units have **Crit 50** and **Lucky 1**  
**Activate:** Tribute this  
**Quest:** Crit 3 times in a row  
**Reward:** Increase the **Crit** to **100**

**(1) In Pursuit of Arcane Dust, Field Spell, Epic, Quest, Vainglorious, \#200**  
**Aura:** Your left most card can be disenchanted and you gain an effect depending on what kind of card it was

- Spell \-\> Cast a random (1) cost spell  
- Unit \-\> Summon a Rush token  
- Trap \-\> Your opponent discards a card  
- Field Spell \-\> Add a coin to your hand  
- Field Trap \-\> Make a random card in your hand radiant  
- Else \-\> trigger a random other disenchant effect *{preempt}*

**Quest:** Disenchant 12 cards  
**Reward:** Gain “Activate: Disenchant the left most card in your opponents hand”   
\~\~\~  
**Aura:** Your left most card can be disenchanted and you gain an effect depending on what kind of card it was

- Spell \-\> Cast a random (2) cost spell  
- Unit \-\> Summon a **Radiant** Rush token  
- Trap \-\> Your opponent discards two cards  
- Field Spell \-\> Add a **Radiant** coin to your hand  
- Field Trap \-\> Make a random card in your hand radiant then buff it three times  
- Else \-\> trigger a random other disenchant effect *{preempt}*

**Quest:** Disenchant 8 cards  
**Reward:** Gain “Activate: Disenchant the left most card in your opponents hand” 

**(2) Learning to Spell, Field Spell, Epic, Vainglorious, \#201**  
**Aura:** Every time you destroy a 3 units with spells gain **Spell Damage \+1**  
**Activate:** Add a random damaging spell to your hand *{benefits from spell damage}*  
\~\~\~  
**Aura:** After you destroy a 2 units with spells gain **Spell Damage \+1**  
**Activate:** Add a random **Radiant** damaging spell to your hand *{benefits from spell damage}*

**(2) Paper Weights, Field Spell, Epic, Vainglorious, \#202**  
**Aura:** Every time you destroy a 3 units your team gains **Lucky \+1**  
**Activate:** Add a random luck based card to your hand *{benefits from lucky}*  
\~\~\~  
**Aura:** Every time you destroy a 2 units your team gains **Lucky \+1**  
**Activate:** Add a random **Radiant** luck based card to your hand *{benefits from lucky}*

**(3) Snom Bunny Water, Spell, Rare, Vainglorious, \#203**  
Deal 4 damage; if this destroys a unit summon a copy of it  
\~\~\~  
Deal 10 damage; if this destroys a unit summon a copy of it

**(2) Fireball, Spell, Common, Vainglorious, \#204**  
Deal 6 damage  
\~\~\~  
Deal 12 damage

**(3) Pyro Blast, Spell, Rare, Vainglorious, \#205**  
Deal 10 damage  
\~\~\~  
Deal 20 damage

**(1) Crackle, Spell, Common, Vainglorious, \#206**  
Deal 2\~6 damage  
\~\~\~  
Deal 4\~8 damage; **Lucky 1**

**(0) Lightning Bolt, Spell, Common, Vainglorious, \#207**  
Deal 3 damage; **Overload (1)**  
\~\~\~  
Deal 6 damage; **Overload (1)**

**(2) Rolling Fireball, Spell, Rare, Vainglorious, \#208**  
Deal 8 damage in a unit, excess damage tramples to the right   
\~\~\~  
Deal 16 damage in a unit, excess damage tramples to the right 

**The following are “Ranks”; they are quasi keywords as in they can be given to card randomly *{like feng shui}* and depending on the cards you have in play they also gain additional effects; so for example I might have a card that assigns ranks to all cards AND also their bonus effects or maybe I just have a card that assigns ranks to each card and says with unit to unit combat the unit with higher rk always wins. A nautrally assigned rank is 1-10** 

**Unranked rk0** *{min}*  
**\> Bonus effect: End of turn:** Destroy this

**Just Beginning rk1**  
**\> Bonus effect: Fragile**

**Getting There rk2**  
**\> Bonus effect: Rush**

**Rock Solid rk3**  
**\> Bonus effect: Armor 3**

**Worthy Foe rk4**  
**\> Bonus effect: Can only take (1) damage at a time**

**Got Swagger rk5**  
**\> Bonus effect: Frenzy & First Strike**

**Credible Threat rk6**  
**\> Bonus effect: Poisonous, Ranged**

**The Hotness rk7**  
**\> Bonus effect: After damaging an enemy they are allured**

**Simply Amazing rk8**  
**\> Bonus effect: Ranged, Lifesteal, Pierce, Windfury**

**Pinnacle of Awesomeness rk9**  
**\> Bonus effect: Always Radiant**

**Vainglorious rk10**  
**\> Bonus effect: All Previous Bonus Effects**

**Vainglorious+ rk11**  
**Vainglorious++ rk12**  
**Vainglorious+++ rk13**  
**Vainglorious++++ rk14**  
*{infinite, bonus effect is the same as rk10}*

**(1) Skill Based Match Making, Field Spell, Legendary, Vainglorious, \#209**  
**Cards** are affected by **Vainglorious** Rank system  
Your units are BOOSTED one rank  
**Aura:** When a unit attacks another unit the unit with the lower rank is destroyed *{on tie you win, or random if both the same player}*  
\~\~\~  
**Cards** are affected by **Vainglorious** Rank system  
Your units are BOOSTED three ranks  
**Aura:** When a unit attacks another unit the unit with the lower rank is destroyed *{on tie you win, or random if both the same player}*

**(1) Unit Mastery, Field Spell, Legendary, Vainglorious, \#210**  
**Cards** are affected by **Vainglorious** Rank system  
Your units are BOOSTED one rank  
**Aura:** Units gain their Bonus effect from their rank  
\~\~\~  
**Cards** are affected by **Vainglorious** Rank system  
Your units are BOOSTED three ranks  
**Aura:** Units gain their Bonus effect from their rank

**(1) Unbalanced 5-Stack, Field Spell, Legendary, Vainglorious, \#211**  
**Cards** are affected by **Vainglorious** Rank system  
Your units are BOOSTED one rank  
**End of turn:** nerf your highest rank unit and decrease its rank by 1, and buff all your other units and increase their rank by 1  
\~\~\~  
**Cards** are affected by **Vainglorious** Rank system  
Your units are BOOSTED three ranks  
**End of turn:** nerf your highest rank unit and decrease its rank by 1, and buff all your other units three times and increase their rank by 1

**(1) Boosting Session, Field Spell, Legendary, Vainglorious, \#212**  
**Cards** are affected by **Vainglorious** Rank system  
Your units are BOOSTED one rank  
**Aura:** Remember the rank of the last card you played, if you play a card that is a lower rank than the previous card make it radiant  
\~\~\~  
**Cards** are affected by **Vainglorious** Rank system  
Your units are BOOSTED three ranks  
**Aura:** Remember the rank of the last card you played, if you play a card that is equal to or a lower rank than the previous card make it radiant

**(3) Ranked Lobby, Field Spell, Mythic, Vainglorious, \#213**  
**Cards** are affected by **Vainglorious** Rank system  
Your units are BOOSTED one rank  
**Aura:** has the effect of **Boosting Session, Unbalanced 5-Stack, Unit Mastery,** and **Skill Based Match Making**  
\~\~\~  
**Cards** are affected by **Vainglorious** Rank system  
Your units are BOOSTED three ranks  
**Aura:** has the effect of **Boosting Session, Unbalanced 5-Stack, Unit Mastery,** and **Skill Based Match Making**
```
