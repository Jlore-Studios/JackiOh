# Jlore Jlards, the plan

The plan of record for tracker issue #10369: a deck-building duel on JackiOh's own board. The rules are spec §19
(`spec/19-jlore-jlards.md`), which wins where the two disagree. The designer's notes
the mode is made from are the "JloreJlards" v5.1 document; this page says what was kept, changed and cut.

## Contents

- [JJ0. The mode in one page](#jj0-the-mode-in-one-page)
- [JJ1. What was asked, and what was read into it](#jj1-what-was-asked-and-what-was-read-into-it)
- [JJ2. The turn](#jj2-the-turn)
- [JJ3. Mana, Resources and Valor](#jj3-mana-resources-and-valor)
- [JJ4. The shop](#jj4-the-shop)
- [JJ5. Glory](#jj5-glory)
- [JJ6. Invoke and the Prophet Shop](#jj6-invoke-and-the-prophet-shop)
- [JJ7. How a game ends](#jj7-how-a-game-ends)
- [JJ8. The cards](#jj8-the-cards)
- [JJ9. Premoves](#jj9-premoves)
- [JJ10. The AI](#jj10-the-ai)
- [JJ11. Online: queue, ladder, leaderboard, friends](#jj11-online-queue-ladder-leaderboard-friends)
- [JJ12. The screens](#jj12-the-screens)
- [JJ13. Where it lives: the engine's surface](#jj13-where-it-lives-the-engines-surface)
- [JJ14. The switch](#jj14-the-switch)
- [JJ15. Balance targets](#jj15-balance-targets)
- [JJ16. The parts](#jj16-the-parts)
- [JJ17. Out of scope](#jj17-out-of-scope)
- [JJ18. The complexity levels](#jj18-the-complexity-levels)

## JJ0. The mode in one page

Two players start with the same ten weak cards and buy better ones from one shop as they fight.

1. The board is the duel's: 5 Unit lanes, 5 backrow slots, heroes with 50 Health. Units attack, Traps wait face
   down, Cries, Deaths, Taunt, Radiant and every other rule work as they do in a duel.
2. **Your mana comes from your deck.** Resource cards say "Cast on draw: Gain N mana", and that mana pays for
   playing cards and for buying them.
3. On your turn you play cards, attack, and make **1 Buy**. A bought card goes to your graveyard.
4. When you end your turn, unspent mana is lost, the cards left in your hand go to your graveyard, and you draw 5.
   An empty library takes the graveyard back, shuffled. Dead Units and spent Spells come around again.
5. So you see your next hand and its mana while the other player is still playing, and you may **premove**: queue
   plays, attacks, buys and End turn, which run as your turn starts.
6. Valor cards say "Cast on draw: Gain N Valor". At 25, 50 and 75 Valor you win a **Glory** reward.
7. **100 Valor wins the game. So does taking the enemy hero to 0 Health.**

That is the whole mode, complexity level 4. A game may be made at level 1, 2 or 3, which leave parts of it out (JJ18).

The deck, the shop and the points are Dominion's shape; the board, the cards and Radiant are JackiOh's.

## JJ1. What was asked, and what was read into it

| Asked (2026-12-30) | How it is done |
| --- | --- |
| A new mode "like Battlegrounds", named Jlore Jlards | A main mode with its own door, queue, ladder, leaderboard, AI and rules page |
| "Basically Dominion", may cut cards | The deck-building loop above. About 40 of the document's 500 cards are built; the rest are cut (JJ8) |
| Merge existing JackiOh cards and mechanics in | The shop's draft piles are mostly existing cards, unchanged |
| "There should be a board and units attacking" | The duel's own board and combat, and the enemy hero's Health as the second way to win |
| "Should still be in the JackiOh engine, so borrow a lot of mechanics" | The mode is a `GameState` of `crates/engine`, reduced by the same `reduce`; nothing of the duel is written twice |
| Premoving, to play on the opponent's turn | JJ9 |
| An AI | JJ10 |
| Leaderboard, "etc." | JJ11: a ranked ladder of its own, bots in the queue, friend games, replays, spectating, rematches |

Read into those, and open to a veto:

- **"Cast on draw" does not draw again here.** In a duel a card cast on draw is replaced by another draw (§2.4). In
  this mode it takes its place in the five you draw, as a Dominion treasure does, or a deck of Resources would draw
  itself whole.
- **Playing a bought card still costs its mana.** The document's older cards were free to play and spent "Actions";
  JackiOh's cards are balanced on their cost, so cost stays and Actions are cut.
- **Trash is Exile, Discard pile is graveyard, Money is mana**: the document's words for things the game already has.
- **Points are Valor**, the document's newest word for them, and count as they are gained, not at the end.
- **Bots play unmarked** in the queue and on the ladder, as on the duel's ladders, under the same Terms.

## JJ2. The turn

Setup: each deck is 7 Copper and 3 Novice Acolytes, shuffled. No mulligan. Each player draws 5, Player 1 first, the
Resources among them casting as they are drawn. Player 2 has The Coin, as in a duel. Both hands and both players' mana
are ready before turn 1.

The start of a turn is the duel's (§2.2: exertion, Dormant, delayed effects, "Start of turn" triggers) but for two steps:
there is no mana refresh (JJ3) and no draw. A Glory reward owed is paid (JJ5).

The main phase is the duel's, plus buying (JJ4), in any order and as often as mana and Buys allow.

The end of a turn is the duel's up to its cleanup, then:

1. Unspent mana is lost, and so are unspent Buys and what the next purchase was given: Buys are set to 1 for the next
   turn here, not at its start, so a card drawn in step 3 that gives a Buy gives it to that turn.
2. The rest of the hand goes to the graveyard. This is not a discard: nothing triggers. A Temporary card is
   discarded first, as ever.
3. The player draws 5, one at a time, casting what casts on draw.

An empty library is refilled from the graveyard, shuffled, when a draw needs it, here and in the main phase. A card whose
catalog entry is a token stays in the graveyard. A card goes to its owner's graveyard, whoever controlled it, and a card
an effect makes joins the deck of the player whose graveyard it reaches. With both empty the draw does nothing: there is no fatigue.

## JJ3. Mana, Resources and Valor

Mana is the engine's `mana.current`, with no crystals and no natural refresh. It carries from the draw at the end of
your turn to the end of your next one. "Gain N mana next turn" adds to it as the turn starts. `mana.max` holds what your
Resources gave you for this turn, so "Replenish" gives back spent mana up to that. Other cards' mana raises
`mana.current` alone.

| # | Card | Price | Cast on draw | Radiant |
| --- | --- | --- | --- | --- |
| JJ #1 | Copper | (0) | Gain 1 mana | 2 |
| JJ #2 | Silver | (1) | Gain 2 mana | 4 |
| JJ #3 | Gold | (2) | Gain 3 mana | 6 |
| JJ #4 | Diamonds | (4) | Gain 5 mana | 10 |
| JJ #5 | Tix | (2) | Gain 3 Valor | 6 |
| JJ #6 | Robux | (4) | Gain 8 Valor | 16 |
| JJ #7 | Jlore | (7) | Gain 18 Valor | 36 |

They are Spells with a tag of their own, `Currency` for the first four and `Valor` for the last three. The tag
`Resource` stays Stinkyscape's.

## JJ4. The shop

One shop, shared and public, dealt from the game's seed at setup:

- the four Resource piles and the three Valor piles, always;
- **10 draft piles**, drawn from the draft pool (JJ8) so that every game has cheap, middling and dear ones, Units,
  Spells, at least one Trap or Field Spell and at least two of the mode's own cards;
- **2 Prophet piles** (JJ6), one at a low price and one dear.

A pile holds a number of copies and is gone when they are bought. A card's price is its printed cost.

Buying takes one Buy and the price in mana, in your own main phase with no question open. The card goes to your
graveyard, and both players see what was bought. **A Radiant copy costs twice the price, and at least (3) more.** Cards may
give Buys, make the next purchase cheaper, send it to your hand, or **Lock** a pile, which nobody buys from until it opens.

## JJ5. Glory

The first time your Valor reaches a threshold you are owed its reward, paid as your next turn starts. The Discover offers
any card of the draft pool at (4), sold in this shop or not. The Drone Battleship is Drone Core X, the card that summons
it. The Calls to Chaos are random ones of the shipped sets, exiled once cast.

| Valor | Reward |
| --- | --- |
| 25 | Discover a (4) cost card of the draft pool. It goes to your hand and costs (0) this turn |
| 50 | Choose Jade Beauty or Drone Core X. It goes to your hand and costs (0) this turn |
| 75 | Choose Radiant Jade Beauty, Radiant Drone Core X, or 5 Calls to Chaos, cast at once |
| 100 | You win |

Losing Valor (a Cursed Pig, a card that steals it) never takes a reward back, and one is paid once. Valor is never below 0.

## JJ6. Invoke and the Prophet Shop

**Invoke N**: gain N Prophet. Prophet is a counter of its own that nothing resets. A Prophet pile holds one or two copies of
a strong card, priced in Prophet. Buying one takes no mana and no Buy, and the card goes to your **hand**.

## JJ7. How a game ends

- A hero at 0 Health loses, by the duel's state check.
- A player at 100 Valor or more wins at once. Both in one check: the one with more Valor, and a draw if equal. A dead hero
  loses first.
- At the turn cap (60 player turns) the player with more Valor wins, and equal Valor is a draw.
- Conceding, timeouts, disconnects and draw offers are the duel's.

## JJ8. The cards

**The set.** The mode's own cards are the catalog set "Jlore Jlards" (segment `jlorejlards`, `JJ #N`), `HeldSinglePlayer` for
good as the Battlegrounds set is: no pool, pack, deck, Almanac list or statistic of the card game reaches one.

- JJ #1 to #7 above, and the document's newest five: JJ #8 Novice Acolyte (2) 1/1 Human "Cry: Invoke 1", JJ #9 Perish Priest (3)
  2/2 Human "Cry: Invoke 1 for each adjacent Unit" (Radiant: each ally Unit), JJ #10 Prophet Injection (3) Spell "Invoke 1. Replenish
  3 mana", JJ #11 Mythmaker (4) 2/2 "Death: Invoke 2", JJ #12 Pomegranate (4) Fruit Spell "Invoke 2" (each Radiant doubled).
- JJ #13 Cursed Pig, a card other cards put into the enemy's deck: "Cast on draw: Lose 1 Valor".
- JJ #14 to #40: older cards of the document, rewritten as JackiOh cards (its Actions become Units, Spells, Traps and Field
  Spells; +Card is a draw, +Money is mana, +Buy is a Buy). The list is in parts 2 and 3, and each keeps its name and idea.

**The draft pool.** At least 150 existing cards of the shipped sets, chosen by hand for this mode: cards that work with no mulligan,
no deck list, no crystals and a deck that comes around, plus the mode's own cards. Left out: cards about the deck you built, about
maximum mana, about fatigue or an empty library, start-of-game cards, cards that end or restart the game, and anything the
simulations show looping or winning alone.

**The Prophet pool.** About 19 strong cards, most of them Legendary or Mythic, each with a Prophet price. Both pools are listed in
spec §19.3.

## JJ9. Premoves

While the other player's turn runs, the active controls of your board stay live and what you do is queued:

- a play (with its lane and targets), an attack, an activation, a buy, End turn;
- each queued move shows on the board as a ghost with its number, and the mana and Buys left are counted down;
- click a queued move to take it and everything after it back, or clear the queue with one button;
- as your turn starts and nothing is asked of you, the queue runs in order, each sent as the ordinary action it is;
- the first move the engine refuses, and any question that opens, stops the queue: the rest is dropped with a notice
  saying which move and why.

The engine lists what may be queued (`JlardsView.premoves`, from the player's own view: `legal_actions` as if their turn had just
begun). A premove that targets a face-down card names it by id, and `PlayerView.hiddenTargets` gives the zone its back
lies in, as on the player's own turn (R10370006). The client narrows that list as moves are queued, and enforces nothing. A premove says nothing to the opponent or the server
until it runs, so it reveals nothing. It works in ranked, friend and practice games alike.

What the client does with that list (`apps/web/src/jlards/premoves.ts`, one queue a seat, in the page alone):

- **What a queued move uses up leaves the list**: the card it plays, trades or Tributes, the lane it takes, the unit's attack or
  switch, the ability's use, a pile's last copy, and after End turn everything.
- **While the other player's action plays out**, the boards on the way to the newest view offer nothing to queue (R10440001); what is
  queued stands, and can still be taken back.
- **Mana and Buys**: past what is left, nothing more can be queued, unless a queued play, attack or activation might give the rest
  (The Coin, a card with a Buy). Then it may, unlit, and the count goes below zero; the engine refuses it if nothing did.
- **Only what the board shows now can be queued.** An attack by a unit queued to be played, or on a hero whose Taunt a queued attack
  would remove, is not on the engine's list, so it waits for the turn itself.
- **The next move is sent once the last one is answered** and the board has shown it. While the queue runs, the player's other moves
  wait; taking the queue back stops it at once.
- **A question already open as the turn starts** (a Trap's, a Start of turn's) holds the queue until it is answered. One that opens
  after a queued move ran drops the rest.
- **A turn that ends by itself** with only End turn left to run has done what was queued, so nothing is said. With more left, the
  notice says the turn ended.
- **A dropped connection** refuses the move it was on, as it does any move. A reload, a new game and the game's end drop the queue.
- The opponent sees no aim (the arrow R738 shows) while a player picks a queued move's target.
- A spectator and a replay see no queue: the server never had it.

## JJ10. The AI

`crates/ai` plays the mode's board with its own search (`decide`), on the redacted state, as in every game. What it adds:

- the opponent's hidden cards are drawn from the deck their purchases show, not from the whole catalog;
- the score of a position counts Valor, Prophet, and what each deck will give over the turns left;
- a **buy policy**: what a card is worth to this deck now (economy early, Valor and finishers late, answers to the enemy's
  board), weighed against what the same mana does on the board;
- the practice strengths scale both the search and the buying mistakes, with no handicap, since the mode deals both decks;
- the bots of the queue and the ladder are the same AI, with the duel bots' pacing;
- at a lower complexity level it knows that level's cards and mechanics alone: Glory and Radiant weigh nothing where there are none.

`cargo jackioh jlards-sim` plays it against itself and prints lengths, win reasons, seat shares and what was bought.

## JJ11. Online: queue, ladder, leaderboard, friends

The mode is a fourth queue mode of the duel's pipeline, `jlards`, as All Random is: no deck is chosen.

- Ranked, with a ladder of its own (`Ladder::Jlards`): rating, placements, rank, floors, season, streaks, rewards.
- The leaderboard page gets the ladder's tab, and the mode's door links to it.
- Bots fill the queue as they do in the others.
- Friend challenges and private lobbies may pick it. Rematch, reconnect, the turn clock, spectating, replays, chat and emotes
  come with the pipeline.
- A game counts for XP, Jlore and daily quests as an All Random game does. It counts toward no card statistic and no win rate table.
- A match keeps two empty decks, two dealt heroes and `matches.jlards_edition`, from which every restart, replay and spectator folds it.
- A seat may send twenty actions a second, where a duel's may send five, so a queue of premoves is never refused for its speed.
- A room, a challenge and a 1v1 lobby are at their host's complexity level, which the other player is told first; the queue, the ladder
  and the bots are at level 4 (R10807001).
- Daily games and Conquest do not offer the mode.

## JJ12. The screens

- **The door** (`/jlards`): play ranked, play the AI at a strength, play a friend, how to play, leaderboard.
- **The table**: the duel's board, plus the shop panel (piles grouped as in JJ4, with price, copies left, Radiant switch and the reason
  a pile cannot be bought), both players' Valor tracks with the Glory marks, Buys, Prophet, a deck list ("what is in my deck") and
  the enemy's purchases. On a desktop the shop stands beside the board in the log's place, and the log opens over it; on a phone it
  is a sheet over the board, behind a button that shows the mana and Buys. The draw that ends a turn plays in about a second.
- **A game against the AI** (`/jlards/practice`): its strength, its complexity level, and Start. It is a practice game like a Random deck's (R10376000).
- **How to play**: one page, with the turn, the shop, Valor, Glory, Invoke and premoves, as the picked complexity level plays them.
- The Play hub, the command menu, the lobby, a challenge, the leaderboard and the profile name the mode, while the server has it open
  (R10378000). A player's rank and record in it are on the door and the profile: `/stats` is card statistics, which the mode stays out of
  (R10375002). Match history says when a game was won on Valor (R10378001).
- **Watching**: where the shop stands beside the board, the watchers' emotes and controls stand in the bottom corner beside the hand, off the piles.

## JJ13. Where it lives: the engine's surface

`crates/engine/src/jlards/` holds the mode. A game of any other kind has no `jlards` in its state, so its hash does not move.

```rust
// CreateGameOptions, ReplayInput and FoldArgs
pub jlards: Option<JlardsSetup>,          // Some: this game is Jlore Jlards; `decks` are empty
pub struct JlardsSetup { pub edition: u32, pub complexity: u8 } // JLARDS_EDITION; a replay of another edition is refused.
                                          // `complexity` is 1 to 4 (JJ18), and 4, the default, is written nowhere

// GameState.jlards: Option<Jlards>
pub struct Jlards { pub edition: u32, pub complexity: u8, pub piles: Vec<Pile>, pub sides: PerPlayer<JlardsSide> }
pub struct Pile { pub id: String, pub kind: PileKind, pub def_id: String, pub left: i32, pub price: i32,
                  pub locked_through: Option<i32> }
pub enum PileKind { Resource, Valor, Draft, Prophet }
pub struct JlardsSide { pub valor: i32, pub prophet: i32, pub buys: i32, pub glory: i32, pub glory_paid: i32,
                        pub bought: Vec<BoughtCard>, pub next_buy: NextBuy, pub free: Vec<String> }
pub struct BoughtCard { pub def_id: String, pub radiant: bool, pub turn: i32 }

// ActionBody
Buy { pile: String, radiant: Option<bool> }

// GameEvent
Bought { player, pile, instance_id, def_id, radiant, price }   ValorChanged { player, amount, total }
ProphetChanged { player, amount, total }   BuysChanged { player, buys }   GloryReached { player, threshold }
PileLocked { pile, through }   LibraryRecycled { player, count }   HandCleared { player, instance_ids }

// PlayerView.jlards: Option<JlardsView>
pub struct JlardsView { pub complexity: Option<u8>, pub piles: Vec<PileView>, pub you: JlardsSideView, pub opponent: JlardsSideView,
                        pub goal: i32, pub thresholds: Vec<i32>, pub premoves: Option<Vec<ActionBody>> }
// PileView: the pile, with `price` and `radiant_price` as the viewer pays them now (a discount taken off),
// and why it cannot be bought now (`reason`, `radiant_reason`), absent when it can;
// no `radiant_price` at a level without Radiant copies, and no `prophet` on a side at one without Prophet
// JlardsSideView: valor, prophet, buys, glory, glory_paid, bought, next_buy, and for `you` alone `deck`: every card you own, counted by
// (def_id, radiant, zone kind)

// Effects for card scripts (each does nothing in a game without the mode)
gain_valor, steal_valor, invoke, gain_buys, lock_pile, discount_next_buy, next_buy_to_hand, gain_card (to graveyard, hand or
library top), gain_currency (JJ #1 to #4), choose_pile and chosen_pile (which pile a Lock names; `affordable`
// offers only the piles the player has the price of now), gain_cards (a number of one card),
take_from_pile (copies to the hand that are not bought, R10372001), return_to_library_top (picked graveyard cards)
// Read helpers: valor_of, prophet_of, buys_of, owned_cards_of, mana_purchase (a Bought event paid in mana, R10372000)
```

The files are `pool.rs` (the pools and the copies a pile holds), `levels.rs` (what each complexity level has), `deal.rs` (the shop's deal and the starting decks), `shop.rs`
(one check for the offer, the refusal and the view), `turn.rs`, `glory.rs`, `reward.rs` and `view.rs`. A card's test starts in the
mode with `scenario(…).jlards()` (`crates/engine/README.md`, Jlore Jlards).

`GameOverReason::Valor` names the win. Every number is a `JLARDS_*` constant of `crates/engine/src/config.rs`.

## JJ14. The switch

`JLARDS` is an environment variable of the server, `on` in staging and in the browser tests, `off` in production (`wrangler.jsonc`),
as `BATTLEGROUNDS` is. Off, the door, the hub card and the queue are not there: the server answers `jlards` as a mode it does not know, and
what was opened before the switch closed starts nothing. `GET /api/auth/me` tells the client with `jlardsOpen`, and `GET /api/jlards/constants` is
there only while the mode is open. An end-to-end server has the mode open, and `POST /api/e2e/jlards` closes it for the
browser test of a closed one (R10380000). Production opens when the owner says so: one line and the
Terms' "AI opponents" words, a pull request of its own.

## JJ15. Balance targets

Read from `cargo jackioh jlards-sim`, the strongest AI on both sides:

- half of the games end within 9 to 15 turns each, and under 3% reach the turn cap;
- Player 1 wins 45% to 55%;
- of the games won, 30% to 70% are won on Valor and the rest on Health;
- a plan that only buys Resources and Valor loses to the AI at least 60% of the time, and so does one that never buys Valor;
- no draft card is in over 75% of the winners' decks of the games that offered it.

### Before

The first AI (#10374), on the first pool of 34 draft cards, in 200 games of Hard against itself: 1.5% won on Valor, Player 1 won 62.5%,
12.2 turns each. The left column below is the same AI and the same prices on the full pool of 241 draft cards, just before the balance pass.

### After the balance pass (#10379)

A hero starts at 50 Health (R10379000). Tix costs (2) for 3 Valor, Robux (4) for 8, Jlore (7) for 18, and Glory is owed at 25, 50 and
75 (R10379001). The AI now counts a card dearer than the mana beside it in a hand for less, and Attack for more while nothing is in its
way (R10374000). 200 games of `jlards-sim` a line, seed `jlards`, Hard on both sides (`--b money@hard` and `--b no-valor@hard` for
the plans):

| | Target | Before | After | |
| --- | --- | --- | --- | --- |
| Won on Valor | 30% to 70% | 3.5% ±2.5 | 45.5% ±6.9 | met |
| Player 1 wins | 45% to 55% | 57.5% ±6.9 | 47.0% ±6.9 | met |
| Turns each | half of the games in 9 to 15 | 12.3 on average | 12.2 on average, 81.0% ±5.4 in 9 to 15 | met |
| At the turn limit | under 3% | none | none | met |
| Hard beats Resources and Valor alone | at least 60% | 66.0% ±6.6 | 61.5% ±6.7 | met, with nothing to spare |
| Hard beats a plan that never buys Valor | at least 60% | 47.0% ±6.9 | 66.5% ±6.5 | met |
| No draft card in over 75% of the winners' decks | none | 48 of 241 cards | 18 of 241 cards | **missed** |

Player 2 gets no gift (more Health, or a card fewer in Player 1's first hand): Player 1's share holds without one, and a gift would be a
rule without a reason.

The last row is read from `quick` games (1,600 on each side), since a card is on offer in about one game in 26. The 1,600 after agree
on the rest: 45.6% ±2.4 won on Valor, Player 1 wins 52.7% ±2.4, 82.0% ±1.9 end in 9 to 15 turns each.

**The target that is missed.** Eighteen draft cards are in over 75% of the winners' decks of the games that offered them (`jlards-sim` names
them in its last line, and under `overTarget` in `--json`). The buyers of the first seventeen win 46% to 55%, about as often as anyone;
Gatling Pea's do better, and it is read on its own below.

| Card | Games on offer | In the winner's deck | Its buyers win |
| --- | --- | --- | --- |
| Tubbs | 35 | 100% | 50% |
| NGMI Joe | 38 | 100% | 50% |
| Angry Alex | 35 | 97% | 51% |
| Mr. Vanilla | 33 | 97% | 49% |
| Big Game Hunter | 43 | 95% | 51% |
| Group leader | 36 | 94% | 49% |
| Tempo Timmy | 35 | 91% | 48% |
| Chosen by the Sun | 44 | 91% | 51% |
| Boulder Fist Ogre | 44 | 89% | 50% |
| The Propagation's Wasp | 34 | 88% | 51% |
| MC Tech | 40 | 88% | 49% |
| Rampaging Rhino | 38 | 84% | 55% |
| Back Breaker | 49 | 80% | 46% |
| Knife Juggler | 37 | 78% | 52% |
| Nature Titan | 41 | 78% | 46% |
| Jilliax | 45 | 78% | 46% |
| Gargantuar | 72 | 78% | 46% |
| Gatling Pea | 46 | 76% | 65% |

The target counts a card both players bought as in the winner's deck, so it says how often the AI buys a card, not how much the card wins. The first
seventeen are the best bodies for their price in most shops, and both sides buy them. They stay in the pool: dropping them would only make the
next best bodies the ones everybody buys. An earlier trial that dropped the top cards saw that, but it was not measured again here. Genn and State of
the Game, over the line in the first pool, left it with #10400.

**Gatling Pea** was bought by 54 sides in those games, too few to judge it by. So it was put in the shop of 320 more `quick` games (seed
`forced`, in place of one cheap draft pile, by a build that was not kept), and the same seeds were played without that:

| 320 games | Sold in every shop | The shops as dealt |
| --- | --- | --- |
| Gatling Pea in the winner's deck | 64% ±5 | |
| Its buyers win | 60% ±5 (339 sides) | |
| Its buyers win when the other side has none | 76% ±7 (133 sides) | |
| Won on Valor | 22% ±5 | 48% ±5 |
| Player 1 wins | 40% ±5 | 51% ±5 |

So it is under the 75% line once enough games are read, but it is a strong card: its damage grows every turn and the deck keeps bringing it
back. A side that leaves it to the other usually loses, and its games are mostly won on Health. It stays for now because it keeps the target
it was listed for, both sides can buy it, and about one shop in 35 sells it, so the lines above hold with it in. If a later pass drops one card,
it should be this one.

**What these games cannot say.**

- The AI takes a Spell that gives no mana, Valor or Prophet itself to be worth its cost, so it does not see what Virtual Bank Robbery or
  Pomegranate leads to. No side bought 122 of the 241 draft cards in the 1,600 games, and a card nobody bought is not shown to be weak.
- Virtual Bank Robbery went to (4) by arithmetic: it gives a Robux and a Tix, which cost 3 together before and 6 now.
- No Currency loop was seen. A deck's shuffle inside a turn brought back 4 cards at most.
- One of the 1,600 `quick` games (seed `jlards`, game 764) had a decision that nothing could score, so it fell back. No `hard` game did.

### By complexity level (#10807)

The same lines at each level (JJ18), from `jlards-sim --complexity 1` to `3`, seed `jlards`; the two plans are 60 games a level. Level 4 is
the table above, which its games still play. A line in bold is missed.

|  | Target | Level 1 | Level 2 | Level 3 | Level 4 |
| --- | --- | --- | --- | --- | --- |
| Games, Hard on both sides |  | 200 | 120 | 120 | 200 |
| Won on Valor | 30% to 70% | 43.0% ±6.9 | 59.2% ±8.8 | 37.5% ±8.7 | 45.5% ±6.9 |
| Player 1 wins | 45% to 55% | **67.5% ±6.5** | 48.3% ±8.9 | over, not settled: 58.3% ±8.8 | 47.0% ±6.9 |
| Within 9 to 15 turns each | at least 50% | 78.5% ±5.7 | 87.5% ±5.9 | 75.8% ±7.7 | 81.0% ±5.4 |
| At the turn limit | under 3% | none | none | none | none |
| Hard beats Resources and Valor alone | at least 60% | 90.0% ±7.6 | **53.3% ±12.6** | 65.0% ±12.1 | 61.5% ±6.7 |
| Hard beats a plan that never buys Valor | at least 60% | **28.3% ±11.4** | 63.3% ±12.2 | **50.0% ±12.7** | 66.5% ±6.5 |
| No draft card in over 75% of the winners' decks | none | **9 of 80** | **14 of 185** | **15 of 193** | **18 of 241** |

**What is missed.**

- **Level 1, Player 1's share.** About two games in three, and 72.0% ±4.4 of 400 `quick` games. With no Trap to set and few cards that
  remove a Unit, the side that fills its board first probably keeps it; no game was played to show that is why.
- **Level 1, a plan that never buys Valor** beats Hard in 72% of its games. The board decides more at this level than Hard allows for: the
  worth it gives Valor was set on level 4's shops (R10379001).
- **Level 3, Player 1's share** is over in the Hard games, by less than they can tell, and 400 `quick` games say 55.2% ±4.9, which does not
  settle it. Level 2's Hard games meet the target, but 400 `quick` ones say 56.5% ±4.9, a little over.
- **Level 2, Resources and Valor alone** holds Hard to a little over half.
- **Level 3, a plan that never buys Valor** holds Hard to half too.
- **The cards most winners hold** are the good bodies for their price, as at level 4. Levels 2 and 3 offered each of theirs in nine games at
  most, and 400 `quick` games in 17 and 27 at most (10 of 187 cards over, and 17 of 195), which names no card. In the 400 at level 1 they are Boulder Fist Ogre, Mr. Vanilla, Midrange Menace, Big Game Hunter, MC Tech, Tempo Timmy, Personal Trainer, Chosen by the Sun,
  Twisted Sorcerer and Prem Panther, and their buyers win 51% to 67%.

Nothing was changed for these: each would be a rule or a weight of one level's own, and the mode's prices, Health and AI weights are shared
with level 4, which does not move here. Prophesized Jlore at 10 mana was bought 5 times in the 114 `quick` games that offered it at level 1,
so its price is at least not one that every game turns on; whether it is too high these games cannot say.

## JJ16. The parts

| Issue | Part | After |
| --- | --- | --- |
| #10370 | The foundations: the mode in the engine, its shop, Valor and first cards | nothing |
| #10371 | Cards from the document, first half | #10370 |
| #10372 | Cards from the document, second half | #10370 |
| #10373 | The draft pool and the Prophet pool from existing cards | #10370 |
| #10374 | The AI that plays and buys, and self-play simulations | #10370 |
| #10375 | The server: queue, ladder, leaderboard, bots, friend games, the switch | #10370 |
| #10376 | The browser: the table, the shop, a game against the AI | #10370 |
| #10377 | Premoves | #10376 |
| #10378 | The browser: door, queue, leaderboard, rules page | #10375, #10376 |
| #10379 | A balance pass from simulated games | #10371, #10372, #10373, #10374 |
| #10380 | End to end: browser tests, the review, staging | #10377, #10378, #10379 |

Each part is one pull request into `main`. The parts that wait for part 1 only may be built at once.

## JJ17. Out of scope

More than two players, drafts between games, card statistics for the mode, a collection or cosmetics of its own, achievements, a
tutorial lesson, translations beyond Simplified Chinese (the batches catch up), and the document's cards the list leaves out: Actions,
Books, Relics, Food, Eggs, Plague Tokens in the shop, auctions and Heroic Auras.

## JJ18. The complexity levels

Four levels, each holding the one below (#10807, spec §19.9, R10807000). The mechanics of each are §19.9's table; this is every card of the
mode with the lowest level that plays with it, and why: for level 1, what the card does; for the others, what it needs that the level below
leaves out. "(on …)" is a card it makes, and "(Radiant)" its Radiant face, which counts from level 3.

What no card says is level 4's too: only there may a Rush Token land GIGA (1 in 1000, R8190003) or a Drone Core that reaches a hand turn
into Drone Core XXX (1 in 10000, R8566018).

The lists are `crates/engine/src/jlards/levels.rs`. A test reads every card's faces, and those of each card it can make, against them
(`crates/cards/tests/cross/jlards_levels.rs`), and a scan holds these tables to them.

**Starting deck**

| Id | Card | Lowest level | Why |
| --- | --- | --- | --- |
| `jlorejlards-001` | Copper | 1 | Seven at every level: Cast on draw, mana |
| `jlorejlards-030` | Cult Recruiter | 1 | Three at levels 1 to 3: Cry, Buy |
| `jlorejlards-008` | Novice Acolyte | 4 | Three at level 4: Invoke |

**Resources**

| Id | Card | Lowest level | Why |
| --- | --- | --- | --- |
| `jlorejlards-001` | Copper | 1 | Cast on draw, mana |
| `jlorejlards-002` | Silver | 1 | Cast on draw, mana |
| `jlorejlards-003` | Gold | 1 | Cast on draw, mana |
| `jlorejlards-004` | Diamonds | 1 | Cast on draw, mana |

**Valor**

| Id | Card | Lowest level | Why |
| --- | --- | --- | --- |
| `jlorejlards-005` | Tix | 1 | Cast on draw, Valor |
| `jlorejlards-006` | Robux | 1 | Cast on draw, Valor |
| `jlorejlards-007` | Jlore | 1 | Cast on draw, Valor |

**Draft pool**

| Id | Card | Lowest level | Why |
| --- | --- | --- | --- |
| `jlorejlards-014` | Market | 1 | Draw, Buy |
| `jlorejlards-015` | Big Spenda | 1 | Cry, Draw, Buy |
| `jlorejlards-016` | Careful Investment | 1 | Draw |
| `jlorejlards-017` | ISDA Agreement | 1 | Buy, Exile |
| `jlorejlards-018` | Express Shipping | 1 | plain text |
| `jlorejlards-019` | Miracle Prep | 1 | plain text |
| `jlorejlards-020` | Blackout | 1 | Lock draft piles, Draw |
| `jlorejlards-021` | Simple Refining | 1 | Transform |
| `jlorejlards-022` | Advanced Refining | 1 | plain text |
| `jlorejlards-023` | Daylight Salesman | 1 | Cry, Exile |
| `jlorejlards-024` | Moonlight Salesman | 1 | Cry, Exile |
| `jlorejlards-025` | Day Trader | 1 | Cry |
| `jlorejlards-026` | Goldoron | 1 | Cry |
| `jlorejlards-027` | Virtual Bank Robbery | 1 | Exile |
| `jlorejlards-028` | Baby Witch | 1 | Cry |
| `jlorejlards-029` | Mother Witch | 1 | Cry, Transform |
| `jlorejlards-030` | Cult Recruiter | 1 | Cry, Buy |
| `jlorejlards-031` | Cult Leader | 1 | Cry |
| `jlorejlards-032` | Kwzki Cultist | 1 | Cry, Valor |
| `jlorejlards-033` | Harbinger | 1 | Cry |
| `jlorejlards-035` | Midnight Raid | 1 | Steal, Valor |
| `core-005` | Stockpile | 1 | Draw, Heal |
| `core-008` | Mr. Vanilla | 1 | no text |
| `core-011` | Tempo Timmy | 1 | Rush, First Strike |
| `core-012` | Duplicating Felinors | 1 | Cry, Summon |
| `core-013` | Jlockeed Shredder-10 | 1 | End of turn, damage |
| `core-015` | Me and Mr Token | 1 | Cry, Summon, Rush |
| `core-016` | Hit Job | 1 | Destroy |
| `core-019` | Midrange Menace | 1 | Taunt, End of turn, Heal |
| `core-020` | Pointmaster | 1 | Rush, First Strike |
| `core-030` | Archivist | 1 | Cry, Choose one, Draw |
| `core-032` | Prem Panther | 1 | Rush |
| `core-037` | Gravedigger | 1 | Start of turn |
| `core-043` | Big Felinor | 1 | Cry, Destroy |
| `core-049` | Snom Bunny Mind Control | 1 | Steal |
| `core-061` | Prejudiced Postdoc | 1 | Cry, Summon, Vanilla |
| `core-062` | Friend of Felinors | 1 | plain text |
| `core-068` | Twisted Sorcerer | 1 | Cry, damage |
| `classic-019` | Lizard's Breath | 1 | damage, Exile |
| `classic-032` | Felinor Feelings | 1 | Steal |
| `classic-040` | MC Tech | 1 | Cry |
| `classicplus-020` | Mushroom Power | 1 | Cry |
| `classicplus-025` | Soul Shot | 1 | Destroy |
| `classicplus-056` | Book of Pain | 1 | plain text |
| `classicplus-057` | Book of Stats | 1 | plain text |
| `classicplus-059` | All Purpose Apple | 1 | Summon, Rush, Heal, damage |
| `meditative-094` | Shrinking Felinor | 1 | Death, Summon |
| `traininggrounds-002` | Personal Trainer | 1 | Cry |
| `traininggrounds-004` | Boulder Fist Ogre | 1 | Rush |
| `traininggrounds-006` | Chosen by the Sun | 1 | Divine Shield |
| `traininggrounds-009` | Ravager | 1 | Rush |
| `traininggrounds-011` | Thwomp | 1 | damage |
| `traininggrounds-015` | In a hurry | 1 | Rush |
| `traininggrounds-017` | Flaming Felinor | 1 | Cry, damage |
| `traininggrounds-023` | Quadrupling Felinors | 1 | Cry, Summon |
| `traininggrounds-026` | Path of Exile | 1 | Exile, Draw |
| `traininggrounds-032` | Selfless Protector | 1 | Death, Divine Shield |
| `traininggrounds-033` | Guerilla Felinor | 1 | Cry, damage |
| `traininggrounds-034` | Dino-size | 1 | plain text |
| `felinorsvshumans-013` | Mr. Small | 1 | no text |
| `felinorsvshumans-035` | Looksmaxxer | 1 | Cry |
| `felinorsvshumans-043` | Dragon's Bane | 1 | End of turn, damage |
| `felinorsvshumans-055` | Adorable Infestation | 1 | Summon |
| `felinorsvshumans-063` | S-Tier Speciesist | 1 | Cry, Destroy |
| `felinorsvshumans-067` | Big Game Hunter | 1 | Cry, Destroy |
| `felinorsvshumans-069` | Cosplayer | 1 | plain text |
| `felinorsvshumans-077` | Anaphylaxis | 1 | Destroy |
| `felinorsvshumans-093` | Twin Tyrant | 1 | Cry, damage |
| `felinorsvshumans-108` | Rush Token Boss | 1 | End of turn, Summon, Rush |
| `felinorsvshumans-116` | Plagiarized: Spark Plug | 1 | Rush |
| `felinorsvshumans-120` | Plagiarized: Crash Test Dummy | 1 | Taunt, Death, damage |
| `felinorsvshumans-134` | Plagiarized: Second Draft | 1 | Discard, Draw |
| `felinorsvshumans-172` | Plagiarized: Exponent | 1 | Divine Shield, Start of turn |
| `felinorsvshumans-177` | Plagiarized: Overparameterized | 1 | plain text |
| `stinkyscapeplusplus-010` | Wax Rager | 1 | Death, Summon |
| `vainglorious-203` | Snom Bunny Water | 1 | damage |
| `vainglorious-204` | Fireball | 1 | damage |
| `vainglorious-206` | Crackle | 1 | damage |
| `vaingloriousplus-013` | Soul Mirror | 1 | Summon |
| `jlorejlards-034` | Tilted Towers | 2 | Reborn |
| `jlorejlards-036` | Ambush Bid | 2 | a Trap, Reveals |
| `jlorejlards-037` | Clipped Wings | 2 | a Trap, Reveals |
| `core-006` | Mana Well | 2 | a Field Spell, Tradable |
| `core-009` | Moths to the Flame | 2 | Pierce |
| `core-014` | Jlockeed's Weapons | 2 | a Field Spell, Aura |
| `core-018` | Bread and Butter | 2 | a Field Trap, Reveals, Float |
| `core-022` | Carnivorous Cube | 2 | Tribute |
| `core-036` | Magic Jammed | 2 | the backrow, Lock a zone |
| `core-041` | Sheepish | 2 | a Trap, Reveals, Tribute (on Lava Golem) |
| `core-050` | K-Pop Fanatic | 2 | Allure |
| `core-058` | Rush Token Farm | 2 | a Field Spell |
| `core-060` | Bear Honeypot | 2 | a Trap, Reveals |
| `core-069` | Call to Arms | 2 | Recruit |
| `core-080` | Zao Gao | 2 | Deft |
| `core-086` | "Miss" Mrow | 2 | Can't attack |
| `core-092` | Felinor Fiender | 2 | Stack |
| `classic-005` | Tesla | 2 | a Field Trap, Animated, Lifesteal |
| `classic-006` | Cloaked Toe Cracker | 2 | Cloaked, Aura, Trap |
| `classic-010` | Exile | 2 | a Trap, Reveals, Counter |
| `classic-013` | Boots on the Ground | 2 | Charge |
| `classic-016` | Book of Flame | 2 | Trample |
| `classic-017` | Counterspell | 2 | a Trap, Reveals, Counter |
| `classic-020` | The Power to Punish | 2 | a Field Spell, Durability, Activate |
| `classic-031` | Cookie Guild | 2 | Recruit |
| `classic-045` | Nature Titan | 2 | Tribute |
| `classic-051` | Back Breaker | 2 | Stack, the backrow |
| `classic-073` | Nurse Cleaver | 2 | Cleave, Lifesteal |
| `classic-081` | The Power to Thrive | 2 | a Field Spell, Durability, Activate |
| `classic-082` | Sheeople | 2 | Tribute |
| `classic-083` | Flame Lance | 2 | Trample |
| `classicplus-006` | Wrong-House Attacker | 2 | Poisonous, Lifesteal |
| `classicplus-010` | New Wraps | 2 | Reborn |
| `classicplus-028` | Nuestro hogar, nuestras tumbas | 2 | Reborn |
| `classicplus-046` | Felinor Flagbearer | 2 | Aura |
| `classicplus-064` | Mulch Muncher | 2 | Trample |
| `meditative-001` | Disruptive Disruptor | 2 | a Field Spell, Aura, Activate |
| `meditative-002` | Rampaging Rhino | 2 | Windfury |
| `meditative-013` | Gatling Pea | 2 | Armor |
| `meditative-024` | Polymorph | 2 | Tribute (on Sheep Token) |
| `meditative-056` | House Party | 2 | Brittle, Reborn, Can't attack (on Right-house defender) |
| `meditative-064` | Traitorous Blood | 2 | a Trap, Reveals, Redirect |
| `meditative-066` | Fiery Waraxe | 2 | a Field Spell, Animated |
| `meditative-092` | Unan | 2 | Armor, Aura |
| `meditative-093` | Growing Felinor | 2 | Can't Defend |
| `meditativeplus-008` | Arch Mage | 2 | Spell Damage |
| `stinkyscape-001` | Freeze Ray | 2 | Freeze |
| `stinkyscape-002` | Absolute Zero | 2 | Freeze |
| `stinkyscape-003` | Meteor | 2 | Lock a zone |
| `stinkyscape-029` | Drone Core III | 2 | Deft (on Drone Interceptor), Flying (on Drone Interceptor), Ranged (on Drone Interceptor) |
| `stinkyscape-031` | Drone Core V | 2 | Deft (on Drone Corvette), Flying (on Drone Corvette), Ranged (on Drone Corvette) |
| `stinkyscape-072` | Paragon mk1 | 2 | Charge, Flying, Ranged |
| `stinkyscape-073` | Paragon mk2 | 2 | Charge, Flying, Ranged |
| `stinkyscape-091` | The Propagation's Wasp | 2 | Flying |
| `stinkyscape-135` | Sacked | 2 | a Trap, Reveals, Can't Defend (on Sack) |
| `stinkyscape-158` | Stratos Swarm | 2 | Flying (on Stratos), Ranged (on Stratos) |
| `stinkyscape-168` | Drone Hanger | 2 | a Field Spell, Activate, Deft (on Drone Interceptor) |
| `traininggrounds-003` | Group leader | 2 | Aura |
| `traininggrounds-010` | Fan of Knives | 2 | Pierce |
| `traininggrounds-012` | Fortify | 2 | Armor |
| `traininggrounds-013` | Explosive Trap | 2 | a Trap, Reveals |
| `traininggrounds-014` | Explosive Runes | 2 | a Trap, Trample, Reveals |
| `traininggrounds-016` | Celestial Caller | 2 | Armor |
| `traininggrounds-018` | Knife Juggler | 2 | Pierce |
| `traininggrounds-019` | Extra Rations | 2 | a Field Spell, Brittle |
| `traininggrounds-021` | Flame Tongue Totem | 2 | Aura |
| `traininggrounds-035` | Corpse Recycler | 2 | a Field Spell |
| `stinkyscapeplus-021` | Jlockeed Shredder-12 | 2 | Tribute |
| `stinkyscapeplus-025` | Snom Bunny | 2 | Can't Defend |
| `stinkyscapeplus-027` | Gargantuar | 2 | Freeze, Can't Defend (on Imp), Charge (on Imp) |
| `stinkyscapeplus-040` | Mender | 2 | a Field Spell |
| `stinkyscapeplus-114` | Reign | 2 | Tribute, Windfury, Ranged |
| `stinkyscapeplus-119` | Eclipse | 2 | Tribute, Flying, Ranged |
| `stinkyscapeplus-123` | Oct | 2 | Tribute, Can't attack, Can't Defend |
| `stinkyscapeplus-125` | Omura | 2 | Tribute, Ranged, Armor |
| `felinorsvshumans-001` | NGMI Joe | 2 | Nerf, which may give it Fragile |
| `felinorsvshumans-006` | Overpaid Intern | 2 | Tradable, the backrow |
| `felinorsvshumans-014` | Direwolf | 2 | Frenzy |
| `felinorsvshumans-053` | Jay Sharpshooter | 2 | Activate, Pierce |
| `felinorsvshumans-056` | Pressure Plate | 2 | a Trap, Reveals |
| `felinorsvshumans-058` | Call of the Shaped Felinors | 2 | Aura (on Square Felinor), Charge (on Narrow Felinor) |
| `felinorsvshumans-075` | Illinois Jones | 2 | Field Spell |
| `felinorsvshumans-124` | Plagiarized: False Positive | 2 | a Trap, Reveals, Cancel |
| `felinorsvshumans-129` | Plagiarized: Overflow Error | 2 | a Trap, Reveals |
| `felinorsvshumans-133` | Plagiarized: Redundant Copy | 2 | a Trap, Reveals |
| `felinorsvshumans-136` | Plagiarized: Swarm Shield | 2 | a Trap, Reveals |
| `felinorsvshumans-137` | Plagiarized: Compute Cluster | 2 | a Field Spell |
| `felinorsvshumans-138` | Plagiarized: Burning Ambition | 2 | a Field Spell, Pierce |
| `felinorsvshumans-148` | Plagiarized: Honeypot Protocol | 2 | a Trap, Reveals, Redirect |
| `felinorsvshumans-149` | Plagiarized: Inevitable | 2 | a Field Spell |
| `felinorsvshumans-162` | Plagiarized: Revenant Process | 2 | Reborn |
| `felinorsvshumans-178` | Plagiarized: Phantom Army | 2 | Brittle (on Phantom) |
| `felinorsvshumans-195` | Plagiarized: Phoenix Protocol | 2 | Reborn |
| `felinorsvshumans-197` | Plagiarized: The Long Game | 2 | Dormant |
| `stinkyscapeplusplus-043` | CN C35 Fighter | 2 | a Field Spell, Evasive, Animated |
| `vainglorious-017` | Krul | 2 | Windfury, Frenzy |
| `vainglorious-020` | Book of Eulogies | 2 | a Field Spell, Aura |
| `vainglorious-024` | Breaking Point | 2 | a Field Spell, Aura, Frenzy |
| `vainglorious-025` | Tornado Trigger | 2 | a Field Spell, Activate, Aura |
| `vainglorious-032` | Halcyon Potion | 2 | Armor |
| `vainglorious-033` | Glaive | 2 | Crit, Cleave |
| `vainglorious-034` | Taka | 2 | Frenzy, Poisonous, Evasive |
| `vainglorious-040` | Alpha | 2 | Activate, Tribute, Dormant |
| `vainglorious-068` | Angry Alex | 2 | Crit |
| `vainglorious-084` | SAW | 2 | Windfury, Ranged, Activate |
| `vaingloriousplus-018` | Jufufu | 2 | Deft, positions |
| `vaingloriousplus-020` | Counter Spell+ | 2 | a Trap, Reveals, Counter |
| `core-026` | Glowy Jelly Bean | 3 | Radiant |
| `core-028` | Knockoff Temu Glowy Jelly Bean | 3 | Radiant |
| `core-066` | The Rock | 3 | Indestructible |
| `core-081` | Radiant Saintess | 3 | Radiant |
| `meditative-061` | Joon Juicer | 3 | Buff, which may give Flashback |
| `meditative-074` | Montaña Giant | 3 | Radiant |
| `traininggrounds-027` | Hopeful Jelly Bean | 3 | Radiant |
| `traininggrounds-031` | Level Up! | 3 | Radiant |
| `jlorejlards-008` | Novice Acolyte | 4 | Invoke |
| `jlorejlards-009` | Perish Priest | 4 | Invoke |
| `jlorejlards-010` | Prophet Injection | 4 | Invoke |
| `jlorejlards-011` | Mythmaker | 4 | Invoke |
| `jlorejlards-012` | Pomegranate | 4 | Invoke |
| `jlorejlards-038` | Temple Marketplace | 4 | Invoke |
| `core-007` | Jewelosco Scarab | 4 | a card picked at random from the whole game |
| `core-054` | Straaza | 4 | a card picked at random from the whole game |
| `core-056` | Jilliax | 4 | Embiggened, Equip |
| `core-067` | Zoomerbin Oomen | 4 | a card picked at random from the whole game |
| `classicplus-001` | Doom Shroom | 4 | Crater |
| `classicplus-002` | Groom Shroom | 4 | a card picked at random from the whole game |
| `classicplus-012` | The Mother Pancake | 4 | a card picked at random from the whole game |
| `classicplus-038` | Solarius | 4 | a card picked at random from the whole game (on Solarius Prime) |
| `classicplus-067` | Pear | 4 | a card picked at random from the whole game |
| `classicplus-068` | Organic Produce | 4 | a card picked at random from the whole game |
| `classicplus-078` | Claude's Datacenter | 4 | a card picked at random from the whole game |
| `meditative-010` | Double Counting | 4 | a card picked at random from the whole game |
| `meditative-016` | Trenful Trickster | 4 | a card picked at random from the whole game |
| `meditative-047` | 饕餮 | 4 | Alt-Attack, Fuse |
| `meditative-058` | Permanent Underclassman | 4 | a card picked at random from the whole game |
| `stinkyscape-085` | Prototype-X1 | 4 | a card picked at random from the whole game, Equip |
| `traininggrounds-036` | Training Dummy | 4 | a card picked at random from the whole game |
| `traininggrounds-038` | Tutorial Master | 4 | a card picked at random from the whole game |
| `stinkyscapeplus-004` | Profe Yates | 4 | a card picked at random from the whole game |
| `stinkyscapeplus-064` | Surge Wall | 4 | Embiggened, GIGA |
| `stinkyscapeplus-065` | Thorium Wall | 4 | Embiggened, GIGA |
| `stinkyscapeplus-073` | Ripple | 4 | Flexible |
| `stinkyscapeplus-128` | Additive Reconstructor | 4 | a card picked at random from the whole game, Crater (on Toxopid), Toxic (on Toxopid) |
| `stinkyscapeplus-130` | Exponential Reconstructor | 4 | a card picked at random from the whole game |
| `felinorsvshumans-061` | Devolve | 4 | a card picked at random from the whole game |
| `felinorsvshumans-062` | Tubbs | 4 | Crater |
| `felinorsvshumans-065` | Felinor Forager | 4 | a card picked at random from the whole game |
| `felinorsvshumans-066` | Fuzzyfruit | 4 | a card picked at random from the whole game |
| `felinorsvshumans-071` | Felinor Reanimator | 4 | a card picked at random from the whole game |
| `felinorsvshumans-080` | Support Chinook | 4 | a card picked at random from the whole game |
| `felinorsvshumans-089` | GIGA Felinor | 4 | GIGA |
| `felinorsvshumans-193` | Plagiarized: Matrioshka Brain | 4 | GIGA |
| `vainglorious-013` | Ishtar | 4 | Flexible (on Living Blade) |
| `vainglorious-022` | Sorrow Blade | 4 | Equip |
| `vainglorious-023` | Bonesaw | 4 | Equip |
| `vainglorious-074` | Unstable Potion | 4 | Toxic |
| `vainglorious-094` | Phinn | 4 | Immune to Spells |
| `vainglorious-130` | 3v3 ARAM | 4 | a card picked at random from the whole game, Unlucky |
| `vainglorious-132` | Turret | 4 | Flexible |
| `vaingloriousplus-001` | Ozo | 4 | Flexible, Dash |
| `vaingloriousplus-008` | Brim Stoner | 4 | Two-Man, Flexible (on Smoke) |

**Prophet pool**

| Id | Card | Lowest level | Why |
| --- | --- | --- | --- |
| `jlorejlards-040` | The Unconcerned Lion | 4 | sold for Prophet, which Invoke gives |
| `core-097` | Zephrys | 4 | sold for Prophet, which Invoke gives |
| `core-053` | Reno | 4 | sold for Prophet, which Invoke gives |
| `stinkyscape-088` | Siva 2 | 4 | sold for Prophet, which Invoke gives |
| `meditative-063` | Skull of J'Nari | 4 | sold for Prophet, which Invoke gives |
| `felinorsvshumans-078` | Human Harbinger | 4 | sold for Prophet, which Invoke gives |
| `felinorsvshumans-070` | Felinor Commander | 4 | sold for Prophet, which Invoke gives |
| `classicplus-019` | League of Losers | 4 | sold for Prophet, which Invoke gives |
| `vainglorious-004` | Mobile Losers | 4 | sold for Prophet, which Invoke gives |
| `stinkyscape-070` | Z'Zoth | 4 | sold for Prophet, which Invoke gives |
| `stinkyscape-071` | A'Zoth | 4 | sold for Prophet, which Invoke gives |
| `stinkyscape-037` | Kwzka | 4 | sold for Prophet, which Invoke gives |
| `classic-080` | BOOM! Big Max | 4 | sold for Prophet, which Invoke gives |
| `meditative-007` | Introspection | 4 | sold for Prophet, which Invoke gives |
| `felinorsvshumans-192` | Plagiarized: Loopback, Who Returns | 4 | sold for Prophet, which Invoke gives |
| `stinkyscapeplus-131` | Tetrative Reconstructor | 4 | sold for Prophet, which Invoke gives |
| `felinorsvshumans-194` | Plagiarized: Model Collapse | 4 | sold for Prophet, which Invoke gives |
| `stinkyscape-074` | Paragon-X | 4 | sold for Prophet, which Invoke gives |
| `jlorejlards-039` | Prophesized Jlore | 1 | Cast on draw, Valor. A draft pile at 10 mana below level 4, the only Mythic there; a Prophet pile at 4 |
