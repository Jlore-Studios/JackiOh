The designer's card list for the Vainglorious+ set, of 2026-12-27 (its final iteration), verbatim (typos, numbering and formatting as the designer wrote them; `%` marks what the Radiant face changes, and `~~~` separates a base face from its Radiant face); `docs/vainglorious-plus-set.md` records the designer's later calls, which win over this list, and reads what it leaves open. SPEC and `crates/cards/catalog.json` are the implemented reading, not this file.

```text
Vainglorious+

Additional Balance:

* Mid Mobile Loser -> Radiant version gains Lucky 1
* Swear Loyalties, League of Losers, Mobile Losers each have a 10% chance to replace their option of Support Loser, Support Mobile Loser / Roll Lock: Support with Roll Lock: River
* All cards added to your hand from Roll Lock: River are considered roll lock cards
* API key fishing end of turn becomes like Dice of Doom or Reoccuring Dream
* Dice of Doom -> Replaced your hand with every terminus card, they cost (0)


(5) Ozo, Unit, Vainglorious+, Legendary
Flexible 
2/12%4/24
Activate 2: deal 4%8 damage to an adjacent enemy unit 
Activate 1: (2 durability) select an enemy unit that has an adjacent space free. Draw a line between Ozo’s current position and the selected enemy, any enemy unit caught in it takes 4%8 damage and frozen. Ozo switches positions to the adjacent space.
Durability 3%5

(3) Bo Knows Vainglorious, Unit, Human, Acclaimed, Vainglorious+, Mythic
7/7%14/14
Cry: Discover the perfect %Radiant% Vainglorious card. You see the perfect target for it.

(2) Skye, Unit, Human, Rare
7/2%14/4
Flexible, Durability 1
Activate Attack: Gain Evasive and Ranged.

(4) Roll Lock: River, Spell
Summon a River Loser and Bot River Loser and trigger their cries. Add a Skye, Mr Vamos, Clove, Jafka, Ozo, and Brim Stoner to your hand
~~~
Make them radiant

River Loser, Unit
3/3%6/6
%Lucky 1%
Cry: Flip a coin, heads, give your other units +2/+2%+4/+4; tails: your other units attack this

River Mobile Loser, Unit
1/1%2/2
%lucky 1%
Cry: Flip three coins, depending on the amount of heads summon a %radiant% 
0: a minion
1: Crystal Miner
2: Gold Miner
3: Minion Miner

(4) Mr. Vamos, Unit, Human, Legendary
7/4%14/8
Cry: Summon a %Radiant% Vamos Machine.
If your Vamos Machine is destroyed, gain every Combat Keyword for one turn.

(2) Vamos Machine, Trap, Epic
Reveal when a friendly Unit would die on the enemy turn. Return it to your hand. It gains Ranged %and make it Radiant%  and can attack once from your hand. Once it does, resummon it. {for AI: the card while in your hand while it can attack needs an aura around it}

(3) Clove, Unit, Human, Epic
6/7%12/14
Ranged, Flashback, %Lifesteal%
Cry: Place 2 %Radiant% Smokes.

(5) Brim Stoner, Unit, Human, Epic
5/12%10/24
Cry: Place 3%6 Smokes.
Aura: Smokes on your side give your Units Frenzy. Smokes on the enemy size Burn 3.

(1) Smoke, Field Spell, Token, Common
Brittle 3
Stack
Activate %2%: “Move to the bottom of the Stack” if at the top of the stack or the top card has “Move to the top of the Stack” if not at the top. {For AI: don’t show all this text.

(0) DC Kitten, Unit, Felinor, Common
0/2%0/4
When this Unit takes damage, shuffle a %Radiant% Love Bomb into your deck.

(3 embiggen +2) Fufuka, Spell, Epic, Vainglorious+
Give a unit, death: “Resummon this” embiggen: permanently 
~~~
Cleave
Give a unit, death: “Resummon this” embiggen: permanently

(5) jafka, Epic, Human, Heroic, Unit
2/16%4/16
Ranged
Damage applies toxic
Mighty if you have dealt 20%15 instances of damage this game 

Mercy is Not Forgiveness: Apply toxic 2%3 to all enemies 

Caressing Moonlight: Deal 3%6 damage to a unit, cleave  {applies toxic}

Twilight: Trill Trigger toxic instances for you opponents 3%4 times {i.e., if they have toxic 2 they would take 2 damage three times}

Gentle but Cruel: Whenever a friendly unit attack this also attack their target after %twice%

(2) Midnight Tumulation, Unit, Human
3/2%6/4
Disciple of jafka
Damage applies toxic 
Pierce
Cry: spend an additional 0 to 5 mana to deal
0: 1%2
1: 2%4
2: 4%8
3: 7%14
4: 11%22
5: 16%32
Damage split among all enemy units

(4) Soul Mirror, Spell, Epic
Summon %Radiant% copies of your opponents Units. Your copies attack the originals.

(2) J-lease V-Vain EX-plorer, Unit, Human, Legendary
5/5%10/10
Cry: If you played 5 cards of different costs this game, craft a custom Field Spell. %Uncover secret extra options!% {For AI: voiceline is “I remember this place well.”} {For AI: make sure stats encodes each of these options}

* The field spell has Durability 2
* Cost (Discover this first)
   * (1), (3), or (5)
   * Higher cost = stronger effect
   * Field Spell names: The River/Base Walls/The Fountain
* Normal Choices (Discover from them twice)
   * Bursting Geyser
      * Deal 2/4/6 damage to all enemies.
   * Lava Stream
      * Gain 2/4/6 Armor
   * Nesting Grounds
      * Summon a Rush Token
      * Summon 2 Rush Tokens
      * Fill your board with Rush Tokens
   * Radiant Crystals
      * Summon a 1/1 copy of a friendly Unit
      * Summon a copy of a friendly Unit
      * Summon a Radiant copy of a friendly Unit
   * Runic Inscriptions
      * Discover a Spell. It costs (1) less.
      * Discover a Spell. It costs (3) less.
      * Discover a Radiant Spell. It costs (3) less.
   * Shining Moonlight
      * Summon a random Common Crystal Item.
      * Summon a random Rare Crystal Item.
      * Summon a random Epic Crystal Item.
   * Snapping Plants
      * Give your Units +2/4/6 attack
* Radiant Choices (added to the above pool when Radiant and at least one of the options will be these)
   * Edge of the World
      * Add a random Terminus card to your hand.
      * Discover a Terminus card.
      * Discover a Terminus card. It costs (0).
   * Unending Stampede
      * Recruit a Unit.
      * Recruit your most expensive Unit.
      * Recruit your 3 most expensive Units.
   * Treasure Trove
      * Gain 2/3/4 Jade and 50/100/150 Credits.
   * Mysterious Portal
      * Steal 1/2/3 cards from the enemy Hand, Deck, and Graveyard to add them to your own.


(1) Jel Japo, Unit, Human, Rare
2/5%4/10
Tribute 1, Flashback
Cry: Smuggle two %Radiant% BUSTED cards into your deck.

(2) Wastes Titan, Unit, Legendary
6/6%12/12
Tribute 2%1
Can also pay Tribute with Backrow.
Cry and on attack: Recruit a Backrow.

(1) Itembin Oomen, Unit, Human, Common
1/2%2/4
Cry: Summon a random %Radiant% (1) Cost Item.

(2) Jufufu, Unit, Felinor, Common
4/3%8/6
First Strike, Deft
When this switches to Attack Position, gain +4%8 attack.

(1) F2Per, Unit, Human, Common
Cry and Death: Cast a random %Radiant% (0) Cost card.

(3) Counter Spell+, Trap, Common
Reveals when your opponent plays a spell: Counter it then cast a copy of it on your behalf.
~~~
Reveals when your opponent plays a spell: Counter it then cast a copy of it on your behalf and add a Radiant copy of it to your hand that costs (0).

(5) False Vacuum, Spell, Terminus, Token
Cast %Radiant% Anomaly Found, then add two more copies to your hand

(1) Go Big or Go Home, Spell, Mythic
Flip heads to get rewards, landing a tails loses it all
{basically flip a coin, if you land heads gain a reward then you get an option to continue or cashout}
0 heads: nothing
1 head: add a coin to your hand
2: add a narcor to your hand
3: draw 3
4: cast a jogg’s box
5: add 3 radiant narcor to your handr
6: add a terminus card to your hand
7: add a terminus card to your hand that costs (0)
8: add a radiant terminus card to your hand that cost (0) and exile this {play an animation}
End of turn: Return this to your hand
~~~
Radiant flip two coins and if one lands on heads you continue

(5) The Otherworld’s Champions, Spell, Legendary, Otherworldly
Add a Worldspine Wurm, Vigor, and It That Betrays to your hand
~~~
{add radiant versions}

(6) Worldspine Wurm, Unit, Legendary, Other-Origins
15/15%30/30
Trample %Frenzy%
Death: Summon 3 %Radiant% 5/5 Green Wurms
End of turn: Reduce the cost of this by (1)

(3) Green Wurm, Unit, Token
5/5%10/10
Trample %Frenzy%

(6) Vigor, Legendary, Unit, Other-Origins
6/6%12/12
Trample %Lifesteal%
Aura: When damage is deal to a different friend unit, negate it, and this gains stats equal to %twice% the damage negated {3 damage negated = +3/+3}
End of turn: Reduce the cost of this by (1)

(8) It that Betrays, Legendary, Unit, Other-Origins
11/11%22/22
%Rush%
Whenever this attacks, steal of your opponents permanents 
End of turn: Reduce the cost of this by (1)
```
