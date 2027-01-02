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
- the bots of the queue and the ladder are the same AI, with the duel bots' pacing.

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
- Daily games and Conquest do not offer the mode.

## JJ12. The screens

- **The door** (`/jlards`): play ranked, play the AI at a strength, play a friend, how to play, leaderboard.
- **The table**: the duel's board, plus the shop panel (piles grouped as in JJ4, with price, copies left, Radiant switch and the reason
  a pile cannot be bought), both players' Valor tracks with the Glory marks, Buys, Prophet, a deck list ("what is in my deck") and
  the enemy's purchases. On a desktop the shop stands beside the board in the log's place, and the log opens over it; on a phone it
  is a sheet over the board, behind a button that shows the mana and Buys. The draw that ends a turn plays in about a second.
- **A game against the AI** (`/jlards/practice`): its strength, and Start. It is a practice game like a Random deck's (R10376000).
- **How to play**: one page, with the turn, the shop, Valor, Glory, Invoke and premoves.
- The Play hub, the command menu, the lobby, a challenge, the leaderboard and the profile name the mode, while the server has it open
  (R10378000). A player's rank and record in it are on the door and the profile: `/stats` is card statistics, which the mode stays out of
  (R10375002). Match history says when a game was won on Valor (R10378001).
- **Watching**: where the shop stands beside the board, the watchers' emotes and controls stand in the bottom corner beside the hand, off the piles.

## JJ13. Where it lives: the engine's surface

`crates/engine/src/jlards/` holds the mode. A game of any other kind has no `jlards` in its state, so its hash does not move.

```rust
// CreateGameOptions, ReplayInput and FoldArgs
pub jlards: Option<JlardsSetup>,          // Some: this game is Jlore Jlards; `decks` are empty
pub struct JlardsSetup { pub edition: u32 } // JLARDS_EDITION; a replay of another edition is refused

// GameState.jlards: Option<Jlards>
pub struct Jlards { pub edition: u32, pub piles: Vec<Pile>, pub sides: PerPlayer<JlardsSide> }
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
pub struct JlardsView { pub piles: Vec<PileView>, pub you: JlardsSideView, pub opponent: JlardsSideView,
                        pub goal: i32, pub thresholds: Vec<i32>, pub premoves: Option<Vec<ActionBody>> }
// PileView: the pile, with `price` and `radiant_price` as the viewer pays them now (a discount taken off),
// and why it cannot be bought now (`reason`, `radiant_reason`), absent when it can
// JlardsSideView: valor, prophet, buys, glory, glory_paid, bought, next_buy, and for `you` alone `deck`: every card you own, counted by
// (def_id, radiant, zone kind)

// Effects for card scripts (each does nothing in a game without the mode)
gain_valor, steal_valor, invoke, gain_buys, lock_pile, discount_next_buy, next_buy_to_hand, gain_card (to graveyard, hand or
library top), gain_currency (JJ #1 to #4), choose_pile and chosen_pile (which pile a Lock names; `affordable`
// offers only the piles the player has the price of now), gain_cards (a number of one card),
take_from_pile (copies to the hand that are not bought, R10372001), return_to_library_top (picked graveyard cards)
// Read helpers: valor_of, prophet_of, buys_of, owned_cards_of, mana_purchase (a Bought event paid in mana, R10372000)
```

The files are `pool.rs` (the pools and the copies a pile holds), `deal.rs` (the shop's deal and the starting decks), `shop.rs`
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
