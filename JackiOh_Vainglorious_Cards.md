The designer's list for the Vainglorious set (a preamble: several cards are TBD and four lists are names only), as written on 2026-12-07 for tracker #5865, verbatim (typos, numbering and formatting as the designer wrote them; `~~~` separates a base face from its Radiant face); `docs/vainglorious-set.md` reads it card by card, and SPEC and `crates/cards/catalog.json` are the implemented reading, not this file.

```text
Vainglorious
Vainglorious Supplementary Balance Changes

* Card
   * Masochism Mask
      * gets renamed to Anguish Amulet 
   * Churnwalker
      * gets renamed to Blood Bonder
      * Gains the “Human” tag

Vainglorious Mechanics 

* Cast on Discard
   * Like Cast on Draw but when the card is discarded 
* Heroic
   * all heroic cards can be played as normal for their mana cost or as an mighty version of themselves with an additional cost (sometimes its flat mana like embiggen, sometimes its overload, tribute, giving your opponents card etc)
   * When a heroic card is played you choose from 1 of 3/4 additional effects to add to it
   * When a heroic card is played in its might form you get all 3/4 additional effects 
* Crit 
   * Crit X
      * This card has an X% chance to critically strike. Multiple instances add together. At Crit 100 or higher, it always crits.
      * A critical strike deals double damage, has Pierce and shows a "!" on the damage number.
   * Bad Luck Protection
      * Rolls start at X/100. Each miss subtracts X from the bottom number until a crit is guaranteed.
      * A crit resets the roll to X/100.
   * Lucky X
      * Roll X extra times and take the best result. Missing every roll counts as one miss.
      * Chance to crit = 1 − (1 − current chance)^(X + 1)
   * Eligibility
      * Attacks, Activates (that deal damage), Spells, Field Spells ← anything that deals damage can crit

Misc Changes

* aa

New Cards 

(2) Cataclysm Black, Spell, Epic, Vainglorious, #1
Destroy all Units. Discard your hand.
~~~
Destroy all enemy Units. Discard your hand.

(2) Evil Engine, Spell, Common, Vainglorious, #2
Cast on Discard: Draw 4.
~~~
Cast on Discard: Draw 4. Reduce the cost of those cards by (2).

(3) 3-Mans Truther, Unit, Common, Vainglorious, #3
9/9
Cast on Discard
~~~
18/18
Cast on Discard
Rush

(3) Mobile Losers, Spell, CN, Legendary, Vainglorious, #4
Summon the 5 Mobile Losers.
~~~
Summon the 5 Radiant Mobile Losers.

(1) Top Mobile Loser, Unit, CN, Token, Legendary, Vainglorious, #4.1
1/1
Only Legendary and Mythic cards can attack this.
~~~
2/2
Only Mythic cards can attack this.

(1) Jungle Mobile Loser, Unit, CN, Token, Legendary, Vainglorious, #4.2
TBD

(1) Mid Mobile Loser, Unit, CN, Token, Legendary, Vainglorious, #4.3
TBD

(1) Support Mobile Loser, Unit, CN, Token, Legendary, Vainglorious, #4.4
TBD

(1) Bot Mobile Loser, Unit, CN, Token, Legendary, Vainglorious, #4.5
TBD

(1) Oakheart, Field Spell, Item, Defense-Item, Common, Vainglorious, #5
Aura: Your hero has +10 health.
~~~
Aura: Your hero has +20 health.

(1) Reflex Block, Trap, Item, Defense-Item, Common, Vainglorious, #6
Reveals when your opponent plays a damaging spell
When your opponent casts a spell your units and hero gain +5 Armor until the of their turn
~~~
Reveals when your opponent plays a damaging spell
When your opponent casts a damaging spell your units and hero gain +10 Armor until the end of your turn

(3) Metal Jacket, Field Spell, Item, Defense-Item, Rare, Vainglorious, #7
Aura: Your hero and units have +2 Armor, your hero takes 15% less damage from all sources
~~~
Aura: Your hero and units have +4 Armor, your hero takes 30% less damage from all sources

(4) Aegis, Field Spell, Item, Defense-Item, Epic, Vainglorious, #8
Aura: Your units and hero are immune to spells
~~~
Aura: Your units and hero are immune to spells; the first spell your opponent plays each turn is Countered

(3) Slumbering Husk, Field Spell, Item, Defense-Item, Rare, Vainglorious, #9
Aura: Your units and hero cannot take more than 60% of their max health in one hit {if they do they take 60% damage rounded down}
~~~
Aura: Your hero and units cannot take more than 40% of their max health in one hit {if they do they take 60% damage rounded down}

(2) Lifespring, Field Spell, Item, Defense-Item, Rare, Vainglorious, #10
End of turn heal your hero and units that have taken no damage since your last turn for 40% of their missing Health {i.e., opponent did not deal damage to them on their last turn and you dealt no damage to them on your current turn}
~~~
End of turn heal your hero and units that have taken no damage since your last turn for 50% of their Max Health {i.e., opponent did not deal damage to them on their last turn and you dealt no damage to them on your current turn}

(4) Fountain of Renewal, Field Spell, Item, Defense-Item, Epic, Vainglorious, #11
End of turn heal your hero and units that have taken no damage since your last turn for 40% of their missing Health {i.e., opponent did not deal damage to them on their last turn and you dealt no damage to them on your current turn}
Activate: Heal your units and hero for 40% of their missing Health, has an extra turn cooldown
~~~
End of turn heal your hero and units that have taken no damage since your last turn for 50% of their Max Health {i.e., opponent did not deal damage to them on their last turn and you dealt no damage to them on your current turn}
Activate: Heal your units and hero for 50% of their max Health, has an extra turn cooldown

(2) Atlas Pouldron, Field Spell, Item, Defense-Item, Rare, Vainglorious, #12
Aura: Your hero and units have +1 Armor
Activate 1: Freeze a unit
~~~
Aura: Your hero and units have +2 Armor
Activate 2: Freeze a permanent

(2) Capacitor Plate, Field Spell, Item, Defense-Item, Rare, Vainglorious, #12
Tradable
Aura: Your heals are 50% stronger; healing a unit gives them rush until end of turn
~~~
Tradable
Aura: Your heals are 100% stronger; healing a unit gives them rush and windfury until end of turn

(3) Ishtar, Unit, Epic, Vainglorious, #13
4/4
Ranged
Cry: Summon 4 Living Blades.
Whenever this attacks, all Living Blades attack with it.
~~~
Ranged
Cry: Summon 4 Radiant Living Blades.
Whenever this attacks, all Living Blades attack with it.

(1) Living Blade, Unit, Token, Epic, Vainglorious, #13.1
1/1
Flexible, Ranged, Pierce
~~~
2/2
Flexible, Ranged, Pierce, Reborn

(2) Teleport Beans, Spell, Item, Jelly-Bean, Rare, Vainglorious, #14
Bounce a Unit. Make it Radiant and give it Rush.
~~~
Bounce a Unit to your hand. Make it Radiant and give it Charge.

(0) Sprint Boots, Field Spell, Item, Common, Vainglorious, #15
Durability 3
Activate: Give a Unit Rush.
~~~
Durability 3
Activate: Give a Unit Charge.

(3) Lance, Unit, Human, Vainglorious, Epic, #16
9/7
Pierce, Armor 3
Whenever your enemy plays a Power-Item or Crystal-Item, this is Allured.
~~~
18/14
Rush, Pierce, Armor 3
Whenever your enemy plays a Power-Item or Crystal-Item, this is Allured.

(2) Krul, Unit, Vainglorious, Epic, #17
1/10
Rush, Windfury, Frenzy
After this attacks, gain +1 attack.
~~~
2/20
Rush, Windfury, Frenzy
After this attacks, gain +2 attack.

(1) Celeste, Unit, Human, Vainglorious, Legendary, #18
1/4
Activate: Summon a Fallen Star in an open zone. If there is already one there, Tribute it, and supernova adjacent tiles for 4 damage.
~~~
2/8
Activate 2: Summon a Fallen Star in an open zone. If there is already one there, Tribute it, and supernova adjacent tiles for 4 damage.

(1) Fallen Star, Unit, Token, Vainglorious, Legendary, #18.1
0/2
Flexible, Can’t Defend
~~~
0/4
Flexible, Can’t Defend

(0) Minion’s Foot, Field Spell, Item, Power-Item, Vainglorious, Common, #19
Durability 3
Tradable
Activate ♾️: Your next card has Lucky +1
Aura: Your cards have Crit +5
~~~
Tradable
Activate: Your next card has Lucky +3
Aura: Your cards have Crit +5

(1) Book of Eulogies, Field Spell, Item, Power-Item, Vainglorious, Common, #20
Aura: Your units have +1 Attack and heal your hero +2 Health when attacking
~~~
Aura: Your units have +2 Attack and heal your hero +6 Health when attacking

(2) Blazing Salvo, Field Spell, Item, Power-Item, Vainglorious, Rare, #21
Durability 3
Activate: Give a unit Frenzy and Firststrike until end of turn
~~~
Activate: Give a unit Frenzy, Firststrike, and Windfury until end of turn

(4) Sorrow Blade, Field Spell, Item, Power-Item, Vainglorious, Epic, #22
Animated on your turn
9/3
Choose one: Gain First strike and Rush or Equip {basically either gives a unit +9/+3 and turn its into a fieldspell with Animated on your turn OR becomes a 9/3 animated on your turn unit with First strike and Rush}
~~~
Animated on your turn
18/6
Choose one: Gain First strike, Rush, and Frenzy or Equip {basically either gives a unit +18/+6 and turn its into a fieldspell with Animated on your turn OR becomes a 18/6 animated on your turn unit with First strike, Rush, and Frenzy}

(4) Bonesaw, Field Spell, Item, Power-Item, Vainglorious, Epic, #23
Animated on your turn
3/6 
Pierce
After this attack gains +2 attack; once when this happens 3 times gain “Ignores Taunt”
Choose one: Gain First strike and Rush or Equip {same thing as Sorrow Blade}
~~~
Animated on your turn
6/12
Pierce
After this attack gains +4 attack; once when this happens 3 times gain “Ignores Taunt”
Choose one: Gain First strike, Rush, and Frenzy or Equip {same thing as Sorrow Blade}

(3) Breaking Point, Field Spell, Item, Power-Item, Vainglorious, Rare, #24
Aura: After your units attack they gain +1 attack and +1 Armor; your units have Frenzy
~~~
Aura: When your units attack they gain +2 attack and +2 Armor; your units have Frenzy

(4) Tornado Trigger, Field Spell, Item, Power-Item, Vainglorious, Rare, #25
Activate: Make a unit attack 3 time, targets chosen randomly
Aura: Your units have a 25% chance to Crit 
~~~
Activate: Give a unit first strike until end of turn, then it attack 4 times targets chosen randomly

(3) Tyrant’s Monocole, Field Spell, Item, Power-Item, Vainglorious, Rare, #26
Aura: Your units have Crit 20
~~~
Aura: Your units have Crit 50

(1) Lucky Strike, Field Spell, Item, Power-Item, Vainglorious, Common, #27
Aura: Your units have Crit 10
~~~
Aura: Your units have Crit 25

(3) Tension Bow, Field Spell, Item, Power-Item, Vainglorious, Rare, #28
Aura: Your first attack each turn Crits
~~~
Aura: Your first attack each turn deals +1 damage and Crits {effective x2 + 2 damage} with Trample

(2) Serpent Mask, Field Spell, Item, Power-Item, Vainglorious, Rare, #29
Aura: Your units have Lifesteal; upon Healing 20 Health tribute this and make a card in your hand radiant
~~~
Aura: Your units have Lifesteal; upon Healing 10 Health tribute make a card in your hand radiant

(3) Thieves Gloves, Field Spell, Item, Utility-Item Vainglorious, Rare, #30
Start of turn: Exile the cards to the left and right of this and replace them with two random Items
~~~
Start of turn: Exile the cards to the left and right of this and replace them with two random Radiant Items

(1) Flare, Spell, Item, Consumable-Item, Vainglorious, Common, #31
Destroy all face down cards, then reveal your opponents hand {the cards stay revealed but new ones drawn are face down}
Draw 1 
~~~
Destroy all enemy face down cards, then reveal your opponents hand {the cards stay revealed but new ones drawn are face down}
Draw 2, Replenish 1

(1) Halcyon Potion, Spell, Item, Consumable-Item, Vainglorious, Common, #32
Heal 5 your hero 1 and give your hero Armor 1, Draw 1
~~~
Heal 10 your hero 1 and give your hero Armor 2, Draw 2, Replenish 1

Crystal
Shatterglass
Crystal Bit
Eclipse Prism
Heavy Prism
Frostburn
Broken Mythic
Alternating Current
Eye of Harvest
Void Battery
Clockwork
Aftershock

Utility
Travel Boots
Journey Boots
War Treads
Superscout 2000
Shiversteel
Flare Gun
Contraption
Stormcrown

Consumable
Halcyon Potion
Healing Flask
Weapon Infusion
Crystal Infusion
Level Juice
Scout Trap
Scout Cam

Heroes

Halcyon Fold
Jacobi trash plebian (cannot use teleport beans)
Grumpjaw
Ardan
Alpha
Baptiste
Baron
Blackfeather
Churnwalker
Glaive
Kestral
Koshka
Lyra
Malene
Miho -> Heroic
Phinn
Ringo
SAW
Silvernail
Taka
Viola -> Heroic
Vox 
Yates
Tanyay (summons a grumpjaw for your opponent and allures it)
```
