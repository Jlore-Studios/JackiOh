## 13. Duos

Duos is co-op: two players, team A, against team B, the AI team or, in a 2v2 from a private lobby, two more people ([[R3731002]]), in two ordinary 1v1 games side by side, the duels, whose teams share their life and pass cards to each other.

Every card sees a 1v1 game: you and the player across from you. Only three things cross between the duels: a team's shared life ([[§13.4]]), passing ([[§13.5]]) and the round, which ends both duels' turns together ([[§13.3]]). Nobody plays on one combined board, and every player has full control of their own. Sections 2 to 8 hold inside each duel wherever this section says nothing else, and nothing here reaches a 1v1 game: a 1v1 state carries no Duos field, so every 1v1 replay, golden trace and fuzz seed hashes exactly as before.

Duos needs a signed-in, active account, as Play online does ([[§9.4]]). It runs on the server, starts from the Play together page ([[§9.5]], [[§13.9]]) and is unranked ([[§9.12]]). Out of scope: a 2v2 queue, ranked 2v2 and 2v2 daily games (a 2v2 is played from a private lobby only, [[R3731000]]), a team of one person and the AI (but [[§13.8]]'s disconnect), ranked Duos, Duos-only cards, Duos games in the recent games list (a co-op match has its own replay, [[§13.9]]), and emotes and aim arrows in Duos ([[§13.10]]).

### 13.1 Seats and pairing

Four seats in two teams, paired for the whole game; a Glitch's seat swap moves none of them ([[R1168002]]):

| Seat | Team | Duel | In its duel | Teammate | Across |
| --- | --- | --- | --- | --- | --- |
| A1 | A, the humans | 0 | Player 1 | A2 | B1 |
| A2 | A, the humans | 1 | Player 1 | A1 | B2 |
| B1 | B, the AI team or two people | 0 | Player 2 | B2 | A1 |
| B2 | B, the AI team or two people | 1 | Player 2 | B1 | A2 |

So team A goes first and team B second in both duels. In a 2v2 the seed's coin picks which lobby team plays as A, and each team's first seat plays duel 0 ([[R3731001]]). Each seat has its own `DECK_SIZE`-card deck (an AI seat's its tier's, [[§9.9]]), mana, hand, library, graveyard, exile, hero and zones, exactly as a 1v1 player has ([[§3]]).

Card words resolve inside your own duel. "Opponent", "enemy" and "the other player" are the player across from you; "each player", "both players", "all Units", "the field" and every other word for the game's players or cards mean your duel's two players and their cards; Silly Silas's rings ([[§3.1]]) are your duel's ten unit zones and ten backrow zones; a steal ([[§6.3]], [[R12]]) takes from the player across; and Pocket Chaos's swaps ([[R73]]) are with the player across, its health swap as [[§13.4]] says. Your teammate is not a player of your duel: no card targets, counts, damages, heals, reads or copies anything of theirs, and nothing in the catalog reaches the other duel.

### 13.2 Setup

A co-op match ([[§13.9]]) makes its two duels from its seed: duel 0 is a 1v1 game seeded `{seed}:duel0` with A1's and B1's decks, duel 1 one seeded `{seed}:duel1` with A2's and B2's, and each is set up as [[§2.1]] sets up a game. A human seat, team B's too in a 2v2 ([[R3731002]]), brings a saved deck that passes the Best of 1 rules ([[§9.4]]: L2, L3, L5 and L6) or is dealt a random deck as All Random deals one ([[R258]]), leaning on the set its player picks for it, if any ([[R924000]], [[R2031000]]); an AI seat's deck is dealt by the AI's deck-builder at its tier's deck size ([[§9.9]], [[R184]]). Each duel hero starts at its seat's own HP, and each team at its pool ([[§13.4]]), instead of at 30 health.

- Opening hands go by team: team A's seats, each its duel's Player 1, draw 3, and team B's draw 4 ([[§2.1]] step 2, [[R2368000]]).
- All four mulligans are open at once, [[R265]]'s way: each seat answers its own when it likes, an answer is sealed ([[R266]]), and a duel's two resolve, its Player 1's first, once both are in. Each of team B's seats is then dealt The Coin ([[R244]]), and each duel resolves its start-of-game effects ([[§2.1]] step 4).
- The four mulligans share one clock, `DUOS_MULLIGAN_CLOCK_MS` (45 s); a seat still owing when it runs out keeps its whole hand, as [[R268]] says: the AI's own mulligan ([[§13.7]]) never answers for a person, only for a seat past its disconnect grace, which the AI plays outright ([[§13.8]]).
- No seat takes a main-phase action until all four mulligans have resolved, and the round counter stays at 0 meanwhile. Then round 1 opens, with A1 and A2 to act.

### 13.3 Rounds and turns

A round is one team turn. Its round seats are the seats whose turn each duel is on as the round opens, usually both seats of one team, and they act at the same time: each plays its own duel's main phase, and the server applies their actions one at a time, in the order they arrive. Round 1's round seats are A1 and A2.

- Inside a duel the turn loop is [[§2.2]]'s, run as in a 1v1 game. A seat takes its duel's main-phase actions only while it is that duel's round seat and has not ended its turn.
- Each round seat ends its own turn. Its `endTurn` marks it ended and changes nothing in its duel yet. Once both round seats have ended, the round closes: duel 0's turn ends ([[§2.2]]'s end-of-turn steps, then the next turn's start, its draw included), then duel 1's, and the next round opens with each duel's new active player as that duel's round seat.
- A seat that has ended has no main-phase action left, but it still answers a prompt it holds and still receives passes ([[§13.5]]).
- A duel whose turn ends by itself, through an effect ([[R456]]), counts its round seat as ended, and that duel's new active player waits for the round to close before it acts. When that leaves every round seat ended, the round closes in the same step: the other duel's turn end is applied, and only then is the game judged ([[§13.4]]). A turn that ends as it begins (a Tommy Tempo drawn at its start) is still a round's turn there: the next round opens on it with its seat counted as ended, so that duel waits out the round while the other plays it ([[R1168001]]). A Glitch reset ([[R676]]) ends the round's turn in its duel, and the new game's first turn is a later round's there, however its count runs ([[R1168002]]).
- An extra turn ([[R846]]) keeps that duel's next round seat on the same player, so for a round the two duels' round seats can belong to different teams, each acting in its own duel. Nothing waits on a seat that cannot act: each duel's active player is its round seat.
- [[R82]]'s automatic turn end is the round's to apply: a round seat whose only legal actions in its duel are ending the turn, conceding and draw offers, and which has no pass it may make ([[§13.5]]), is ended for it. A card it could still pass keeps it in the round.
- Each duel's turn counter moves once a round, so [[§2.5]]'s turn cap (`TURN_CAP_PLAYER_TURNS`, 60) counts rounds, which are team turns: 30 for each team.
- A prompt belongs to the seat whose duel opened it, and one duel's prompt never holds up the other duel.
- No draw is offered or answered in Duos, and a seat's 1v1 concede is refused: a team concedes together ([[§13.8]]).
- The round's own turn ends reach the duels under nonces of the round's own, in a namespace no seat's action may carry (`duos:`; an action whose nonce starts with it is refused, as [[R270]] keeps the server's `srv-` from a client). So no action can take the nonce a round's close will use and turn that turn end into the duel's replay of an action it has already applied, which would leave the duel's turn where it is and the round never closing. A duel that has already applied a round's nonce refuses that turn end, which is tried again after the next step, rather than taking it as done.

The round has one clock, `DUOS_ROUND_CLOCK_MS` (90 s), in place of [[§9.5]]'s turn clock: when it runs out, every round seat that has not ended has its open prompts answered by the AI ([[§13.7]]) and its turn ended. A prompt held by a seat that is not a round seat has its own clock, `DUOS_PROMPT_CLOCK_MS` (30 s), which on expiry answers that prompt alone, as [[R79]]'s prompt clock does in a 1v1 game; since [[R5710000]] its duel's engine answers such a prompt at random as the action that opened it settles, so in play none is left open and that clock is a backstop. Both are server config values.

### 13.4 Life

A team's life is in two layers: each seat's own HP and the team's shared pool. A seat starts with its team's `own_health` as its duel hero's health, and the team's pool starts at its `pool_health`, which is also the pool's cap. The humans' team rules are `DUOS_HUMAN_TEAM`, which every team of people plays, a 2v2's two among them ([[R3731002]]): `DUOS_OWN_HEALTH` (20) own HP for each seat, a `DUOS_POOL_HEALTH` (20) pool, and each seat passing up to `DUOS_PASS_CAP` (10) cards a turn at `DUOS_PASS_COST` (1) mana each ([[§13.5]]); the AI team's rules depend on its tier ([[§13.7]]).

- Damage, once Armor has taken its part of the hit ([[§4.4]]), and life loss ([[R18]]), which no Armor stops, come off the seat's own HP first, then off the pool, the excess carrying over. Fatigue is damage and is taken the same way, by the seat that drew.
- Own HP that reaches 0 or less is spent for the rest of the game: what went past 0 comes off the pool, and from then on the hero's health is the pool. Every word for a hero's health reads own HP while the seat is not spent and the pool once it is. A hero's starting health is the own HP its seat started on, its team's `own_health`, whether or not the seat is spent ([[R4831000]]). A Glitch reset deals its duel again, and its seats' own HP start over, unspent, on their teams' pools as they stand ([[R1168002]]).
- While a seat is spent, damage and life loss on its hero come off the pool, and healing on it goes to the pool, never above the pool's cap. While it is not spent, healing works as in a 1v1 game, with no cap, and never reaches the pool.
- Both duels always agree on a team's pool: after every step the pool is copied to the teammate's duel, and to the teammate's hero's health when the teammate is spent.
- [[§4.4]] step 4a's lethal judge counts all of a seat's life: a hit is lethal only when it would leave the seat's own HP and its team's pool together, the pool alone once the seat is spent, at 0 or less. So does every other judge of lethal: [[§10.7]]'s scorer, the Radiant Mayor Medinamogger's Lucky, and My Pawn's projection, which takes a heal landing before the hit at what a spent hero's pool can take ([[R1168003]]).
- An effect that sets a hero's health sets own HP while the seat is not spent (a value of 0 or less spends it, as damage would) and sets the pool once it is, never above the pool's cap.
- A health swap (Pocket Chaos, [[R73]]) swaps the two heroes' own HP while neither hero is spent, and does nothing once either is.

A co-op game ends at the first of these, judged after each step. The round's close is part of the step that closed it, whether its last round seat ended by `endTurn`, through an effect ([[R456]]) or by [[R82]]'s automatic end: both duels' turn ends ([[§13.3]]) are applied, duel 0's and then duel 1's (a turn an effect ended was applied as it ended), before the game is judged, so pools emptied by either turn end are emptied in the same step, and a team whose pool one of them empties does not win because the other was not yet applied.

| Condition | Result |
| --- | --- |
| A team's pool at 0 or less after a step | That team loses (`poolEmptied`) |
| Both teams' pools at 0 or less after the same step | Draw |
| A seat holding a win at its duel's game-end point ([[R850]]) | That seat's team wins (`duelResult`) |
| A duel reaching the turn cap | Draw (`turnCap`) |
| A team's concede, offered and confirmed ([[§13.8]]) | That team loses (`concede`) |
| The hard match ceiling ([[§9.5]]), `MATCH_CEILING_MS` after the match was made ([[R1047000]]) | Draw (`ceiling`) |
| A Glitch voiding a duel ([[R679]]) | Draw (`voided`, [[R1168002]]) |

The result panel names the duel behind a `duelResult` ending: the seat's own board when its duel has ended, else its teammate's, with the reason in the 1v1 result's words for that seat ([[R850]], [[R1843000]], [[R1843001]], [[R1843002]]); with neither duel ended it says only that a duel decided the game.

A disconnect never ends a co-op game ([[§13.8]]).

### 13.5 Passing

On its own turn a seat may pass a card from its hand to its teammate's hand. A pass names the card and is legal while all of these hold:

- the seat is a round seat that has not ended its turn;
- the card is in its hand;
- it has at least its team's pass cost in mana (`DUOS_PASS_COST`, 1, for the humans);
- it has passed fewer cards this round than its team's pass cap (`DUOS_PASS_CAP`, 10);
- its teammate's hand is below that player's hand size ([[§2.4]]: 10, or the size M #79 set, [[R1143]]).

A pass pays the pass cost and moves the card from the passer's hand to the right end of the teammate's, under a new instance id, with the teammate as its owner and its controller, as a steal from a hand makes the thief its owner ([[R12]]). The card keeps its buffs, its cost modifiers and its face; of what it remembers it keeps only what is the card itself, its return price and Heroic Power's rolled power, and a link into the duel it left stays behind ([[R1168000]]). Its stay in the passer's hand ends as any way out of a hand ends one ([[R1140]]). It arrives at once, so a teammate who is a round seat and has not ended may play it the same round. A pass is not a draw, a play or a discard, and nothing triggers on it. Each seat's passes start again each round, and its team sees how many each of its seats has left ([[§13.6]]).

The team sees the card go across; each opposing seat sees only a card back leave one hand or arrive in the other, as the hand count its 1v1 view already shows, and the events that named the card while it was in the passer's hand stay hidden from the passer's opponent once it has gone ([[R1074000]]). The client offers a pass only where the seat's legal actions hold it, on an inspected hand card, with the pass cost and the passes left beside it; a hand card dragged onto the portal or the teammate's board passes nothing ([[R2095000]]). It checks nothing itself (CLAUDE.md rule 7).

### 13.6 Information and the view

A team shares its private information, and an opponent's hidden cards stay hidden from both teammates. Each seat's view holds:

| Part | What |
| --- | --- |
| Its own duel | `view_for` of its duel from its seat, as in a 1v1 game ([[§10.8]]) |
| Its teammate's duel | `view_for` of the teammate's duel from the teammate's seat: their hand, their face-down cards, their mana and their prompts, and their opponent as they see them |
| Both teams' life | each seat's own HP and whether it is spent, and each team's pool and its cap |
| Its own team's turn | which of its seats have ended this round, how many passes each has left, and the pass cost |
| The game | the round number, each duel's round seat ([[R1168001]]), its own team's standing concede offer, and the result once there is one |

A team B person in a 2v2 sees the same from their own seat, their duel as its Player 2 ([[R3731002]]). Of the other team a seat sees the life only: whether those seats have ended and how many passes they have left stay hidden. Nothing of an opponent's hidden cards appears beyond what a 1v1 `view_for` already gives that seat, and the teammate's part shows only what the teammate may see.

The client draws the seat's own duel as the 1v1 board ([[§10.10]]), with a life strip that shows both teams' own HP and pools, a spent seat's own bar giving way to its pool. A portal on the board flips it to the teammate's duel, read-only: its cards can be hovered and inspected and never played. On a screen wide enough, the player may instead show the teammate's duel beside their own, still read-only and silent ([[R2095000]]). A teammate strip always shows the teammate's own HP, mana and hand count and whether they have ended, and once the seat has ended its turn the board says it is waiting for its teammate. A Duos match deals no emote hand and relays no emote and no aim ([[§9.5]]): a team talks by pings ([[§13.10]]). A friend of any person, on either team, may watch the game from that person's seat as [[§9.5]] says, `SPECTATE_DELAY_MS` behind, seeing that seat's view and no ping ([[R2881000]]).

When the team game ends somewhere the shown duel did not decide, the client still shows that duel's board as over: it folds the team result into each shown duel view whose duel is undecided, the board reads Game over with the victory, defeat or draw music and the seat's sting once, and the result chip opens the team's panel ([[R6234000]]).

### 13.7 The AI team

Against the AI team, one AI plays both seats of team B; in a 2v2 team B is two people, and the AI plays a person's seat of either team only as [[§13.8]] says ([[R3731002]]). Each seat plays its own duel as the practice AI plays a 1v1 game ([[§9.9]]): its mulligan and its prompts by the 1v1 decision, and its own turn by the same search at the budget the practice AI had before it was doubled ([[R2575000]]), except that when the search would end the turn, the seat first makes its passes and then ends it. It counts a seat's life as [[§13.4]]'s lethal judge does, its own HP and its team's pool together, and values a seat against the life it started with ([[R964000]]). Where it judges whether the enemy can kill the team next round, it also counts what the enemy board in its teammate's duel is about to take off the pool past the teammate's own HP ([[R4188000]]).

- **Passing.** When it can pay, a seat passes a hand card its teammate can play this turn, whether or not the seat can play it itself: the teammate is a round seat that has not ended, can afford the card, priced in the teammate's duel ([[R1168000]]), and has a zone for it, and only when the pass is worth it: the teammate's best bounded follow-up with the card beats its best without it by more than the card is worth in the seat's own hand and the pass's price ([[R1723000]]), plus, for a card the seat can play itself, what its own best bounded play of the card would gain it in its own duel, when that is above 0 ([[R2827000]], amending [[R1723000]]). When passing is free, it also passes a card the teammate can afford next turn and it cannot. A seat affords a card this turn as the engine's one check has it, credit and infinite mana counted ([[R3548004]]), and next turn as its field stands, so a card giving infinite mana that acts on a seat's field now pays its every price next turn too, and a Dormant one counts for nothing ([[R6148000]]). It passes the best cards first, and never more than its passes left or its teammate's free hand slots. Best is measured as [[R1127000]] has it: the card that gives the teammate the best bounded legal follow-up. Past the bound, both scores weigh the first plays of the teammate's best-valued hand cards, not its first-listed ones ([[R4932000]]).
- **A move decided on an older state.** The server asks every AI seat that owes a move at once, each on the state as it stands then, and plays each answer as it arrives if the engine still takes it. A pass decided on a state the game has since moved past is dropped instead and the seat decided for again, since the teammate it was priced for may have played or ended since; so is an end of turn decided before the seat's hand changed, since a card passed to it meanwhile may be one it can play. Any other move, a play or an attack in its own duel, is played as before ([[R4813000]]).
- **Information.** It decides from what its team may know ([[R185]]): its own duel through the 1v1 decision's determinization, and its teammate's own state and duel as the teammate sees them, which the team shares ([[§13.6]]). It never reads an opponent's hidden card.
- **Determinism.** The same state and AI seed give the same decision, so a co-op game replays exactly.
- **Concedes.** The AI never concedes ([[R188]]), so an AI seat neither offers a team's concede nor confirms one.

The difficulty sets the AI team's rules ([[§13.4]]) and each AI seat's handicap, extending [[§9.9]]'s tiers:

| | Easy | Medium | Hard |
| --- | --- | --- | --- |
| Team rules (`duos_ai_team`) | `DUOS_HUMAN_TEAM`, the humans' | the humans', passing free | the humans', passing free, pool `DUOS_POOL_HEALTH_HARD` |
| Own HP per seat | 20 | 20 | 20 |
| Pool and its cap | 20 | 20 | 30 |
| Pass cost | 1 | 0 | 0 |
| Passes per seat per turn | 10 | 10 | 10 |
| Each AI seat's handicap (`AI_DIFFICULTY`, [[§9.9]]) | Easy's | Medium's | Hard's |

The humans play `DUOS_HUMAN_TEAM` at every tier. A quality gate (`cargo jackioh gate --duos`) holds the AI team to two floors, each over `DUOS_GATE_GAMES_SMOKE` (20) games: the Easy AI team must beat a team playing [[§10.7]]'s random policy in at least `DUOS_GATE_WIN_FLOOR` (80%) of them, and a team whose seats each play [[§9.9]]'s one-ply greedy baseline in their own duel and never pass in at least `DUOS_GATE_GREEDY_WIN_FLOOR` (70%), the count an AI team as strong as measured on fresh deals reaches in 95% of runs. Every action of an AI seat in those games must be the decision this section describes: one that comes off a fallback path instead (the seat's own fallback when the 1v1 decision answers nothing the seat may send, or the 1v1 decision's own fallback, as when its search scores nothing) is counted for its game and for the run, and any one fails the gate, which names each such game's seed and its count and no card. A panic caught inside an AI seat's search fails the gate too, as it fails the 1v1 gates ([[§9.9]]): the gate names the game's seed, the seat and the first panic's message.

### 13.8 Leaving

- **A disconnect.** A human seat, of either team's people, whose socket has been gone past the disconnect grace (`DISCONNECT_GRACE_SECONDS`, 60 s, [[§9.5]]) is played by the AI, as [[§13.7]] plays team B's seats, until its player reconnects, and its teammate is told that the AI is playing it. Going back off a live co-op table asks first, naming the teammate and the AI ([[R2973000]]). A team never loses to a disconnect. A move the AI decided while it held a person's seat one way (played outright past the grace, or only to answer for a clock that ran out, [[§13.3]]) is dropped if that hold changed before the move applied, and the seat is decided for again: a player who is back is never played for, whatever clock ran out meanwhile.
- **Concede.** Conceding takes both of a team's people. A seat's concede opens its team's concede offer, which both teammates see, and the teammate's concede while the offer stands ends the game, the other team winning. Each team has an offer of its own: the other team's concede neither takes nor clears it. An offer lapses when its round ends.
- **The way back.** A player who leaves a co-op game's page may go back to it while it lasts: the menus' banner offers it, as it offers a live match ([[R765]], [[R1566000]]).

### 13.9 Co-op rooms

A co-op game starts from a co-op lobby, made on the Play together page, the private lobby of [[§9.5]] in its co-op format ([[R3730000]]).

- The host makes a lobby with a difficulty (Easy, Medium or Hard, [[§13.7]]), which only the host changes and whose change takes both Readys off ([[R3730003]]). The lobby has a code of 6 characters from the room-code alphabet ([[§9.5]]) and closes `DUOS_ROOM_TTL_MS` (10 minutes) after its last change; the host may close it before then, and the host leaving closes it ([[R3730004]]). Its seats are four in two teams, the second team the AI's. The host invites a friend into the empty seat by a live invite, or shares its link, by chat or by hand ([[R3730005]], [[R2094000]]). A host holds at most `MAX_OPEN_ROOMS_PER_HOST` (3) co-op lobbies not started, counted apart from their 1v1 ones as [[R890000]] bounds those; a fourth is refused ([[R1047002]], [[R3730004]]).
- A second active account enters by the code; each picks their own deck, a saved one or a random one, and presses Ready ([[R3730001]]). The host's Start, once both are ready, starts the match: the host is A1, the guest A2, and the AI plays B1 and B2. Both players are taken to the game after the countdown ([[R3730002]]). A third account is refused as the lobby being full, and the host cannot enter their own lobby. A co-op room an older client made, or an old link names, still joins by its code with the guest's deck, starting the match at once ([[R3730006]]).
- A co-op match holds its two people as a 1v1 match does ([[R1065000]]): no one in a 1v1 match, a Conquest series that is not over or a live co-op match makes or joins a co-op room, and a join is refused while the host is in one. While their co-op match lasts they neither queue, open or join a 1v1 room, nor are paired, nor start a rematch, and its start cancels any ticket either left open.
- A code is no key past a block ([[§9.4]]): to a player the host has blocked, or who has blocked the host, the room answers as an unknown code does, to read it and to join it. Once joined, a room answers its host and its guest alone; anyone else reads it as an unknown code (a join is still told the room is full).
- A host's saved deck is checked against the catalog when the room is made and frozen with that catalog's version. A join after a catalog change is refused as an update, as a 1v1 room's is ([[§9.4]]): the running catalog may no longer deal that deck. The match is pinned to the catalog version it is dealt from: its play, every rebuild of it and its replay read that version's cards ([[R767000]]).
- One actor per co-op match holds its state on the server, as a 1v1 match's does ([[§9.2]]). Each human seat's socket gets its view and its legal actions as it connects and fresh ones after every applied action; an illegal action is refused and changes nothing. The AI's seats act on the server whenever they owe an action, one action every `DUOS_AI_STEP_DELAY_MS` (700 ms), so the humans can follow them.
- Every applied action is appended to the match's log, and a crashed actor rebuilds its state by folding `(seed, log)` under the match's catalog version: the fold reaches the same state and the same hash as live play, and stops at the first action it refuses. Its actor stores a checkpoint of the state after the log's newest row when the restart drain stops it and every `MATCH_CHECKPOINT_MIN_ACTIONS` (32) rows while it is played; a rebuild resumes from one that passes a 1v1 checkpoint's checks and folds only the rows after it, and otherwise folds the whole log ([[§9.3]]). The end drops it, and no replay reads it. A socket that holds no seat in the match, but a watcher [[§9.5]] has let in, is refused before anything is folded for it, and a fold runs off the server's request threads. A finished match is folded back for its seat only within `REMATCH_OFFER_TTL_MS` of its end, the window a finished 1v1 match's socket reopens in ([[R1285000]]): past it, with no actor still holding the game, the seat is answered as an unknown match is, nothing is folded, and the game is watched from its replay ([[R1398000]]). An actor still holding a finished game closes its sockets and watchers the same way once that window has passed since the end, and leaves memory ([[R3694000]]). The end writes the result once. The server's sweep folds back a live match that has no actor; one it cannot fold back is ended at its ceiling as the ceiling's draw, which frees both people ([[R1047001]]). A live action whose `reduce` panics changes nothing, as in a 1v1 match, and one the server made itself, the AI's or the ceiling's, ends the match at once as the ceiling's draw ([[R1253000]]). As for a 1v1 match, the seed, the decks and the log never leave the server ([[§9.1]]). Random-policy co-op games fold back to the hashes they were played to (`cargo jackioh fuzz --duos`), as 1v1 games do. A pull request that changes cards also plays a bounded changed-Duos rotation with those cards forced into all four seats' decks, through the same checks, failing the gate as the 1v1 changed-cards wave does.
- The socket takes a 1v1 socket's nonce rules ([[R270]]) and the round's own namespace (`duos:`, [[§13.3]]) is refused as `srv-` is; a `hello` repeated while one from the same socket is still queued is absorbed by it, as [[R835001]] has it for a 1v1 socket ([[§9.1]]), and one that finds none queued is dropped unanswered when it comes less than `WATCH_HELLO_INTERVAL_MS` after the socket's last answered one; a new socket's first hello is always answered ([[R2686000]]).
- A co-op game is unranked: it records a result for both humans and moves no rating ([[§9.12]]), and pays each of them as [[§14.8]] says ([[R1502000]]).
- Either human seat may watch a finished co-op game again, its own seat's view after each step, as [[§9.5]]'s replays show a 1v1 match; an account that held no human seat gets what an unknown match gets, and a game still being played has no replay until it ends. The replay folds under the catalog version the match was played on and is refused, never cut short, when this build neither is nor carries that version, or when the log no longer folds to its end or to the result the match recorded ([[R768]], [[R767000]]). A co-op game's log is kept `MATCH_ACTION_RETENTION_DAYS` after the game ends, as a 1v1 match's is ([[§9.5]]); then the retention purge takes it and its replay is gone, while the match and its result stay. A co-op game is not in the recent games list. Its replay offers Download JSON: one file of the seat's own views, each step's index and round, the seat and the build's catalog version, and no seed, log, deck, match id, account or ping, packed as the 1v1 file is ([[R5124000]]). The recent games page's Open replay JSON opens it again in the page ([[R1242000]]).
- **2v2.** A 2v2 lobby ([[§9.5]], [[R3731000]]) seats four people in two teams, the host's and the other, each member picking a team (Switch team, or the host's Move); the host's Start, once all four are ready, starts a Duos match whose team A the seed's coin picks ([[R3731001]]) and whose team B is the other team's two people, playing as team A's do: their rules, clocks, views, pings, concede, disconnect and watching ([[R3731002]]). It is unranked, pays each of the four, and gives each their own seat's replay; it offers no Play again ([[R3731003]]).
- Deleting an account ([[§9.4]]) is refused while it holds a seat in a live co-op match, as in a live 1v1 match; once a co-op game has ended, the deleted account's seat on it empties and the match, its result and its log stay, so the teammate still watches its replay ([[R1497000]]).
- Either human seat of a finished co-op game may offer Play again, and once both seats have offered the server starts one new co-op match for the same two people against the AI team: the host stays A1 at the same difficulty, under a fresh seed. `POST /api/duos/matches/:matchId/again` records the offer and answers the new game's id once both have offered, else null; `GET` on the same path answers each seat's offer, whether the teammate is still on the finished game, and the new game's id. A saved deck is replayed from the finished match's `options`, a dealt one dealt afresh, leaning on the set its latest offer picked; an offer counts only within `REMATCH_OFFER_TTL_MS` of the end, and a seat emptied by a deleted account cannot be played again ([[R2092000]]).

### 13.10 Pings

A team talks by pings. On any card a player can see, in either duel, they may send one of five: thumbs up (`thumbsUp`), thumbs down (`thumbsDown`), the portal (`portal`, "pass this"), careful (`careful`) and kill this (`killThis`).

- A ping names its card by a public handle, as an aim does ([[R738]]): a hero, or a unit or backrow zone by its duel, side and lane, or a hand card of the sender's own team, their own or their teammate's, by its position. A card in the other team's hands is never a target.
- The server checks a ping's shape, drops one that names the other team's hand or a position past a hand's end, drops every ping past `PING_RATE_LIMIT` (5) in `PING_RATE_WINDOW_MS` (3 s) silently, and relays the rest to the teammate's socket alone, never a watcher's. A ping never enters the action log, a replay or a view, and no game state sees it.
- A ping wheel on a hovered or inspected card offers the five. A received ping plays its own sound and marks its card for `PING_SHOW_MS` (2.5 s) on whichever view shows it, the own duel or the teammate's, and flashes the portal when that view is not the one showing.
