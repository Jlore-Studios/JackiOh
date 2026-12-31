## 19. Jlore Jlards

Jlore Jlards is a 1v1 mode in which nobody brings a deck. Both players start with the same ten weak cards and buy better ones, during the game, from one shop they share. The first player with 100 **Valor** wins, or the one whose opponent's hero falls. Everything this section does not name is the duel's: the board, combat, traps, prompts, the keywords and the state check ([[§2]] to [[§6]]). The design is `docs/jlore-jlards.md`; the mode's own cards are [[§8.20]].

A game is of the mode when it is created with `jlards` (`CreateGameOptions.jlards`, `ReplayInput.jlards`), which names the edition of its pools (`JLARDS_EDITION`); another edition is refused. `GameState.jlards` holds the shop and both sides of it, and a game without it hashes as it always did. The mode deals the decks, so a game of it names none, and takes no handicap, deck mark or deck set. The code is `crates/engine/src/jlards/`, and every number is a constant of `crates/engine/src/config.rs`:

| Constant | What it holds | Where |
| --- | --- | --- |
| `JLARDS_STARTING_COPPERS`, `JLARDS_STARTING_ACOLYTES` | The starting deck: 7 Copper and 3 Novice Acolyte | [[§19.1]] |
| `JLARDS_HAND` | The cards of a new hand: 5 | [[§19.1]] |
| `JLARDS_BUYS_PER_TURN` | The Buys a turn has: 1 | [[§19.3]] |
| `JLARDS_DRAFT_PILES` | The draft piles of a shop: 10, 4 up to (2), 4 of (3) and (4), 2 of (5) and more | [[§19.3]] |
| `JLARDS_DRAFT_UNIT_MIN`, `JLARDS_DRAFT_SPELL_MIN`, `JLARDS_DRAFT_PERMANENT_MIN` | Of those, at least 4 Units, 2 Spells and 1 Trap or Field Spell | [[§19.3]] |
| `JLARDS_PROPHET_PILES` | The Prophet piles of a shop: 2 | [[§19.3]] |
| `JLARDS_RADIANT_PRICE_MULTIPLIER`, `JLARDS_RADIANT_PRICE_STEP` | A Radiant copy's price: twice the pile's, and at least 3 more | [[§19.3]] |
| `JLARDS_GLORY_THRESHOLDS` | The Valor each reward is owed at: 10, 30 and 60 | [[§19.4]] |
| `JLARDS_GLORY_DISCOVER_COST`, `JLARDS_GLORY_CHAOS_CASTS` | The first reward's cards cost (4); the last may cast 5 Calls to Chaos | [[§19.4]] |
| `JLARDS_GOAL` | The Valor that wins: 100 | [[§19.5]] |

### 19.1 Setup and the turn

- **Setup.** Each player's deck is 7 Copper and 3 Novice Acolyte, shuffled. There is no mulligan. Each player draws 5 cards, Player 1 first, and a card that casts on draw is cast. Player 2 also gets The Coin. Player 1's turn starts.
- **Turn start.** The duel's, but for two things: mana is not refreshed ([[§19.2]]) and no card is drawn. The Glory rewards owed are paid last, before the main phase ([[§19.4]]).
- **Main phase.** The duel's, plus buying ([[§19.3]]).
- **Turn end.** The duel's end of turn and cleanup, a Temporary card's discard among them. Then unspent mana and Buys are lost, the hand goes to the graveyard, and the player draws 5 new cards, which casts what casts on draw. The hand's leaving is no discard: nothing answers it. That new hand is the next turn's, so its mana, Valor and Buys are known to both players before the opponent plays ([[R10370003]]).
- **The deck goes round.** A draw from an empty library first shuffles the player's graveyard into it, but for the cards whose catalog entry is a token. If both are empty, nothing is drawn and there is no fatigue.
- **Whose card.** A card always goes to its owner's graveyard, whoever controlled it, and a card an effect creates joins its owner's deck when it reaches that graveyard, unless its catalog entry is a token ([[R10370002]]).
- **Limits.** A hand holds 10 and a library 60, as in a duel; a card that finds the hand full goes to the graveyard, and one that finds the library full stays there. A limit on how many cards a player may draw does not bind the new hand ([[R10370003]]).

### 19.2 Mana

Mana comes from cards. A `Currency` card's "Gain N mana", cast as it is drawn, gives mana for the turn the hand is for, and `mana.max` is what those cards gave, so "Replenish" gives back what was spent of it and no more. Any other card's mana is current mana alone, as in a duel. What raises max mana for the rest of the game adds to every turn's mana ([[R10370001]]).

### 19.3 The shop

The shop is dealt from the game's seed, is public, and is the same for both players: a copy one buys is gone for the other. It has 19 piles.

| Piles | What | Copies |
| --- | --- | --- |
| Resource | Copper, Silver, Gold, Diamonds, in every game | 30, 24, 18, 12 |
| Valor | Tix, Robux, Jlore, in every game | 16, 12, 12 |
| Draft | 10 cards of the draft pool | By rarity |
| Prophet | 2 cards of the Prophet pool | By rarity |

A pile's price is its card's printed cost, in mana; a Prophet pile's is its own, in Prophet. The pools are `crates/engine/src/jlards/pool.rs`.

- **Buying.** In their main phase, with nothing being asked, a player with a Buy and the mana may buy a copy from a pile that has one. It costs one Buy and the price, and the copy goes to the buyer's graveyard. Buying is no play: nothing that answers a play answers it. A purchase from a Prophet pile costs its Prophet and neither mana nor a Buy, and its copy goes to the buyer's hand.
- **Radiant.** Every pile also sells its card Radiant, at twice the price and at least 3 more.
- **Riders.** A card may give Buys, take mana off the turn's next purchase, or send it to the hand. The last two are spent by the next purchase with mana and are gone with the turn.
- **Locked.** Nobody buys from a Locked pile until the turn it names has ended.

### 19.4 Valor, Glory and Prophet

Valor and Prophet are counts beside each hero, public and never below 0. "Gain N Valor" and "Lose N Valor" change the first, "Invoke N" adds to the second, and only Prophet piles spend it.

The first time a player's Valor reaches a threshold they are owed its reward, paid as their next turn starts. Losing Valor takes no reward back, and one is paid once ([[R10370004]]).

| Valor | Reward |
| --- | --- |
| 10 | Discover a card of the draft pool that costs (4). It goes to your hand and costs (0) this turn |
| 30 | Choose Jade Beauty or Drone Core X, which summons the Drone Battleship. It goes to your hand and costs (0) this turn |
| 60 | Choose Radiant Jade Beauty or Radiant Drone Core X, on the same terms, or have 5 random Calls to Chaos cast at once |

### 19.5 How a game ends

- The state check ends a game as in a duel: a fallen hero loses, and two that fall together draw. If no hero has fallen and a player has 100 Valor or more, the one with more Valor wins, and an equal count is a draw. The reason is `valor`.
- After `TURN_CAP` turns the player with more Valor wins, for the same reason; an equal count is a draw by the turn limit ([[R10370005]]).
- Conceding, an agreed draw, a lost connection and the time ceiling are the duel's.

### 19.6 What a player sees

`PlayerView.jlards` holds the shop, each pile with what the viewer pays now and why they cannot buy, and both sides' Valor, Prophet, Buys, purchases and rewards. The viewer's own side also lists their whole deck, by card and by where it is; the opponent's list is absent, as their hand and library are hidden. `premoves` on that view holds what the viewer could do now were it their turn (plays, attacks, Activates, purchases, End turn), for a client that lets them line moves up. It is computed from the viewer's own view, so it shows nothing the view does not, and it binds nobody: each move is checked when it is made.

### 19.7 The AI

The AI plays the mode with the search it plays the duel with ([[§9.9]], [[R185]]), on the redacted state, buying among its moves.

- **What it weighs.** The board, the heroes and the tempo as in a duel, plus each side's Valor, Prophet and rewards and what its whole deck gives over the turns the game is taken to have left. A card is worth what it adds to that, so a purchase is weighed against what the same mana plays ([[R10374000]]).
- **What it knows.** The opponent's hidden cards are taken from the deck their purchases show ([[R10374001]]), and the luck of its own next hand does not count ([[R10374002]]).
- **Strengths.** Easy, Medium and Hard differ in how well the AI searches and buys. None has a handicap ([[R10374003]]).

`cargo jackioh jlards-sim` plays the mode between two policies and prints game lengths, win reasons, seat shares and how each card of the shop does.

### 19.8 Online

The mode is `jlards`, a mode of the queue, a room, a friend's challenge, a 1v1 private lobby and a rematch ([[§9.5]]), with a ranked ladder of its own ([[§9.12]], [[R10375000]]). Ladder bots fill its queue as they fill the others'. Its match keeps empty decks and the edition it was dealt under ([[R10375001]]), and no card statistic counts it ([[R10375002]]). The server offers it only where the `JLARDS` switch is on ([[R10375003]]).
