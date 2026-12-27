# Vainglorious+: the build brief

2026-12-27 · written from the designer's list of the same day (`JackiOh_VaingloriousPlus_Cards.md`), tracker #9662

> **Built in wave 1 (#9663).** `spec/` (§8.19 and the R9663000 block of rulings) is the source of its rules, and
> where this brief and the spec disagree, the spec wins.

## VP1. The set in numbers, and its ids

22 numbered cards (5 Common, 3 Rare, 6 Epic, 6 Legendary, 2 Mythic) and 8 tokens: 30 catalog entries. The list
prints no numbers, so its order gives them.

| # | Card | Cost | Type | Rarity |
| --- | --- | ---: | --- | --- |
| 1 | Ozo | 5 | Unit | Legendary |
| 2 | Bo Knows Vainglorious | 3 | Unit | Mythic |
| 3 | Skye | 2 | Unit | Rare |
| 4 | Roll Lock: River | 4 | Spell | Rare (VP3) |
| 4.1 | River Loser | 2 (VP3) | Unit, Token | Token |
| 4.2 | River Mobile Loser | 1 (VP3) | Unit, Token | Token |
| 5 | Mr. Vamos | 4 | Unit | Legendary |
| 6 | Vamos Machine | 2 | Trap | Epic |
| 7 | Clove | 3 | Unit | Epic |
| 8 | Brim Stoner | 5 | Unit | Epic |
| 9 | DC Kitten | 0 | Unit | Common |
| 10 | Fufuka | 3 embiggen 5 | Spell | Epic |
| 11 | Jafka | 5 | Unit | Legendary (VP2) |
| 12 | Midnight Tumulation | 2 | Unit | Epic (VP3) |
| 13 | Soul Mirror | 4 | Spell | Epic |
| 14 | J-lease V-Vain EX-plorer | 2 | Unit | Legendary |
| 15 | Jel Japo | 1 | Unit | Rare |
| 16 | Wastes Titan | 2 | Unit | Legendary |
| 17 | Itembin Oomen | 1 | Unit | Common |
| 18 | Jufufu | 2 | Unit | Common |
| 19 | F2Per | 1 | Unit | Common |
| 20 | Counter Spell+ | 3 | Trap | Common |
| 21 | Go Big or Go Home | 1 | Spell | Mythic |
| 22 | The Otherworld's Champions | 5 | Spell | Legendary |
| 22.1 | Worldspine Wurm | 6 | Unit, Token | Token (printed Legendary) |
| 22.2 | Green Wurm | 3 | Unit, Token | Token |
| 22.3 | Vigor | 6 | Unit, Token | Token (printed Legendary) |
| 22.4 | It That Betrays | 8 | Unit, Token | Token (printed Legendary) |
| shared | Smoke | 1 | Field Spell, Token | Token (printed Common) |
| shared | False Vacuum | 5 | Spell, Terminus, Token | Token |

The Field Spell that #14 crafts is made in the game and is no catalog entry of this count.
It is named by its cost: The River at (1), Base Walls at (3), The Fountain at (5).

## VP2. The designer's calls of 2026-12-27

They answer the list's first version. The final one left those lines as they were, so the calls still win over it.

1. **Swear Roll, not Swear Loyalities.** The list's "Swear Loyalties" is Vainglorious #171 Swear Roll, whose
   Roll Lock: Support option becomes Roll Lock: River 10% of the time. Stinkyscape #163 Swear Loyalities is untouched.
2. **River is an easter egg.** No card's text in the game mentions the 10% swaps of Swear Roll, League of
   Losers and Mobile Losers. The spec's rows and rulings do state them.
3. **"Bot River Loser" is River Mobile Loser.**
4. **Midnight Tumulation follows the Disciple rework, #9652:** "Disciple of Jafka" alone means it always adds
   Jafka to your hand, with no Mighty condition. The set builds on that issue.
5. **Jafka is Legendary.**
6. **Fufuka's normal version works once.** Embiggened, the Death stays for good.
7. **"Smuggle" is flavor.** Jel Japo's text keeps the word, which means "shuffle into"; it is no keyword.
8. **Go Big or Go Home is Exiled when it pays out at 6 heads or more,** not only at 8. Below that, and on a
   tails, it returns to your hand at the end of the turn.
9. **Its Jogg's Box stays the prize at 4,** and may hurt you. That Box does not end the turn.

10. **Not a major version.** The set joins the current release line, wrapped into Vainglorious (`WRAPPED_SETS`,
    R2204000), and ships in the usual three waves: every card with the AI gated (#9663), the AI on at least 80% of
    the set (#9664), then the whole set with every shadow ban of any set removed (#9665).

11. **It That Betrays steals 2 permanents** each time it attacks.
12. **F2Per may hurt you.** Its pool keeps Swear Roll and Swear Loyalities, either of which can exile much of
    your hand.

## VP3. Readings to confirm

The list and the calls leave these open. The build takes them unless the designer says otherwise.

- Roll Lock: River is Rare and Midnight Tumulation is Epic, as the other Roll Locks and most Disciples are.
- River Loser costs (2) and River Mobile Loser (1), as the Losers and the Mobile Losers do.
- Go Big or Go Home's Radiant face prints Lucky 1, which is what its two coins are ([[R1440]]). More Lucky adds to
  it. Its prizes replace each other, and 8 pays out at once, there being no ninth flip.
- Swear Roll treats the six cards of Roll Lock: River as a Roll Lock of their own, and One Trick can add one.
  Roll Queue Enabled still summons Top to Bot, for it has five lanes to fill.
- API Key Fishing returns itself from the graveyard, as Reoccurring Dream does, so only a Lucky it gained for good is kept (R9663161).
- Dice of Doom's hit replaces the hand. The Terminus cards past a full hand burn, as they do today.
- Worldspine Wurm, Vigor and It That Betrays are tokens, as every Other-Origins card in the game is. They lose (1)
  of cost at the end of each of your turns while they are in your hand.
- F2Per draws from the (0) Cost cards that are not tokens, with random targets and choices.
- F2Per is 1/1, Radiant 2/2: the list prints no stats.
- It That Betrays picks its 2 permanents at random, on both faces: the list gives its Radiant face only Rush and
  its stats.

## VP4. How the build reads the rest

Written with the foundation. A slice that finds a reading unbuildable changes it here and in the spec.

- **Ozo's line.** Rows count from your backrow (0), your Units (1) to the enemy Units (2). The line runs from Ozo's zone
  to the target's, and it hits the enemy Units whose lane it crosses in their row: from the Unit row, from halfway
  between the two lanes to the target's; from the backrow, from three quarters of the way. The target is always hit.
  The zone Ozo moves to is an open one of your Unit zones across from the target or one lane beside it, across first,
  then the nearer to Ozo; with none open the target can't be chosen. "Adjacent" for his other Activate is an enemy Unit
  across from him or one lane beside that, from the Unit row alone.
- **Smokes** are placed by their player on any backrow zone of either side, one at a time. Each has Stack, so an occupied
  zone takes one, which covers what it holds. A Smoke on the enemy side is the enemy's card. Brim Stoner counts a Smoke
  anywhere in a pile, or moving one to the bottom would waste it. While a Smoke is under another card, that card holds
  the Activate that brings it back to the top.
- **Brim Stoner's Burn** comes at the end of its controller's turn: each Smoke on the enemy side Burns 3 the enemy Unit in
  its lane, or the enemy hero when that lane has none.
- **Vamos Machine** replaces the death: the Unit goes from the field to the hand, healed, and may attack once from the
  hand on its owner's turn as if it stood in the open, Ranged, whatever its summoning sickness. After that attack it is
  summoned to an open zone; with none it stays in the hand, its attack spent. It can still be played as a card.
- **Jafka's instances of damage** are the hits your cards have dealt this game, each target of each hit one. Her
  "attacks its target" follows another friendly Unit's attack, never her own, on a target still standing.
- **Fufuka** once: the Unit that comes back holds no Death from it. The Radiant's Cleave gives it to the Units beside the
  target too.
- **Go Big or Go Home** counts heads in a row; a prize is only the last one reached. Cashing out at 0 is not offered.
- **Counter Spell+** casts its copy with random targets of its own, harm at the enemy side and help at its caster's:
  the Spell's own target is mostly the caster's card, and a copy that kept it would hit that.
- **False Vacuum** has no card of the set that makes it: it is met wherever a random Terminus card is.
- **It That Betrays** steals before its hit lands, from the field.
