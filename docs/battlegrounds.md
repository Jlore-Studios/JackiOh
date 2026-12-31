# Battlegrounds: the plan

2026-12-25 · written from the owner's request and answers of the same day (squishy-squooby)

> **Status: the plan of record** (tracker #9248, part 1 #9249). The rules are spec §18 (`spec/18-battlegrounds.md`); where this plan and
> the spec disagree, the spec wins and this file is the bug. The mode's numbers are named constants
> (CLAUDE.md rule 9: `BG_…` in `crates/run/src/config.rs`), tuned over simulated lobbies (BG3). The tracker lists the parts.

## Contents

- [BG0. The mode in one page](#bg0-the-mode-in-one-page)
- [BG1. What the owner decided](#bg1-what-the-owner-decided)
- [BG2. The round](#bg2-the-round)
- [BG3. The shop](#bg3-the-shop)
- [BG4. Units, tribes and Radiant copies](#bg4-units-tribes-and-radiant-copies)
- [BG5. The backrow](#bg5-the-backrow)
- [BG6. Tavern spells](#bg6-tavern-spells)
- [BG7. Heroes](#bg7-heroes)
- [BG8. Augments](#bg8-augments)
- [BG9. Combat](#bg9-combat)
- [BG10. Damage, pairing and places](#bg10-damage-pairing-and-places)
- [BG11. Bots](#bg11-bots)
- [BG12. Ranked, the rating and the leaderboard](#bg12-ranked-the-rating-and-the-leaderboard)
- [BG13. Custom lobbies](#bg13-custom-lobbies)
- [BG14. Statistics](#bg14-statistics)
- [BG15. Rewards](#bg15-rewards)
- [BG16. Where it lives](#bg16-where-it-lives)
- [BG17. The switch, and opening](#bg17-the-switch-and-opening)
- [BG18. The parts](#bg18-the-parts)
- [BG19. Out of scope](#bg19-out-of-scope)
- [BG20. Parity with All random and Best of 1](#bg20-parity-with-all-random-and-best-of-1)

## BG0. The mode in one page

Eight players, each with a hero, build a warband and fight each other in pairs until one is left.

1. You pick 1 of 4 heroes, each with a hero power.
2. Each round opens with the **shop**: you spend gold on Units, one tavern spell and one backrow card a shop,
   refresh it, freeze it or raise your tavern tier for stronger cards.
3. Your warband is the board the game already has: 5 Units on 5 lanes, and up to 5 backrow cards behind them.
   A Unit with Flexible or Flying may stand in the backrow instead.
4. Three copies of a Unit become one **Radiant** copy, twice as strong, and playing it finds you a Unit of the
   next tier.
5. On rounds 3, 6 and 9 everyone picks 1 of 3 **augments**, the lobby all on the same tier.
6. When the shop closes you fight one other player. Combat plays itself. The loser takes damage.
7. The last player standing is 1st. In ranked, the top 4 is a win.

The shape is Hearthstone Battlegrounds', the augments are Teamfight Tactics', and the warband, the hidden
Traps, the lanes and Radiant are JackiOh's.

## BG1. What the owner decided

| Question | Answer (2026-12-25) |
| --- | --- |
| How far a card may change | Adapt freely (its own tier, stats and text; same name, art and idea), and new Battlegrounds-only cards too |
| Backrow | A Trap is armed for one combat, then gone, sprung or not. Field Spells are permanent |
| Heroes | Yes, with hero powers: pick 1 of 4, about 16 at launch, beside the augments |
| Bots | Unmarked, as on the ranked ladder: the Terms say so, nothing in a ranked lobby or on the leaderboard does |
| Tribes | Five, the same five in every game, 2 or 3 of them made for Battlegrounds; existing cards may be tagged |
| Release | Merged closed: off in production, on in staging, until the owner says open, which was 2026-12-30 |
| The bot's priority | `priority:medium` |
| Rewards | Ranked pays by place, top 4 as a win at the ladder's rates, under the same daily cap. Custom lobbies pay nothing |
| Statistics | A page of its own, from people's ranked games; no gather lane |

Read into those, and open to a veto:

- **Field Traps are permanent**, as Field Spells are: in the card game a Field Trap is the trap that stays.
- **In a custom lobby** the host adds the bots, so its bot seats say they are bots. "Unmarked" is ranked's.
- **Players see "rating", never "Elo"**: the client's writing rules ban the word (`apps/web/src/writing.test.ts`).
  The number is shown, as the puzzles' is, though the ranked ladder hides its own.

## BG2. The round

| | |
| --- | --- |
| Hero pick | 30 s |
| Shop time | 35 s on round 1, 5 s more each round, 75 s at most; 15 s more on an augment round |
| Gold | 3 on round 1, 1 more each round, 10 at most; unspent gold is lost |
| Combat | played back in at most 25 s; the shop's clock starts after it |

A shop ends early when every person alive has pressed Ready. **The shop's clock starts when the playback ends**,
never during it: Hearthstone's runs from the start of combat, and long fights eating the shop is that mode's
oldest complaint.

What happens, in order: the round starts (its pairs, gold, start-of-round effects, the augment offer on its
rounds) → the shop → the shop ends (end-of-shop effects, unspent gold lost) → combat → damage → the dead are placed
→ each surviving player's Traps are discarded → the next round.

## BG3. The shop

| Tier | Units offered | Gold to reach it | Copies of each Unit in the pool | Backrow slots |
| --- | --- | --- | --- | --- |
| 1 | 3 | — | 16 | 1 |
| 2 | 4 | 5 | 15 | 2 |
| 3 | 4 | 7 | 13 | 2 |
| 4 | 5 | 9 | 11 | 3 |
| 5 | 5 | 10 | 9 | 4 |
| 6 | 5 | 11 | 7 | 5 |

- Beside the Units each shop holds **one tavern spell and one backrow card**, at your tier or below.
- A Unit costs 3 gold and sells for 1. A refresh costs 1. Freezing keeps the whole shop for next round, free.
- Going up a tier costs 1 less for each round you wait. Tier 6 is the top. Players read "tier up", never "upgrade", which is the old word for Buff (R1320).
- **One pool.** The whole lobby draws Units from the same copies, whatever its size. Sold Units go back, a
  Radiant copy as the copies it took from the pool (a Created one took none); a dead player's Units go back too. Spells and backrow cards are not limited.
- Bought cards go to your **hand** (10 at most), and are played from it onto a lane. Units can be moved between
  lanes freely in the shop. Lanes matter: adjacency and cleave are real, and Units attack from left to right.

The numbers were tuned over simulated lobbies (#9264). `crates/tools/src/battlegrounds/targets.rs` holds what they are tuned to, and a daily check keeps them there.
`.github/workflows/battlegrounds.yml` plays thousands more lobbies of bots every day and keeps one issue of the cards and comps that are out of line (#9956).

## BG4. Units, tribes and Radiant copies

- **A Unit's Battlegrounds entry** is content, not a catalog edit: its tier, tribes, Attack, Health, text and
  shop effects, over an existing card's art, name and engine script (`def`). What it does **in combat** is that
  script, unchanged; what it does **in the shop** is the entry's own list of shop rules (below). A card whose
  combat text has to change, and a brand-new card, is a card of the **Battlegrounds set**, a single-player set no
  deck, pack or pool ever reaches (as Infinite Assault is, R4577000).
  An entry whose words are its card's own leaves `text` and `radiantText` out, and never lists the card's
  keywords: both are read from the card, so a card reworded in the card game is reworded here. A copy fails a test.
- **A Cry** happens when the Unit is played from hand in the shop, never in combat, and is written as shop rules.
- **Tribes.** Five, all in every game, plus tribeless Units: see the content files for the lists.
- **Radiant copies.** Three copies of a Unit across your hand and board, Created ones and tokens too, fuse at once
  into its Radiant copy: twice the entry's stats, plus every lasting buff the three had, on its Radiant face.
  Playing it finds a Unit: pick 1 of 3 from the tier above yours (6 at most), fixed when the copy was made.
  Radiant copies never fuse again.

**Shop rules** are data, so a designer or the bot adds cards without engine code: a trigger (`cry`, `sold`,
`bought`, `roundStart`, `shopEnd`, `refreshed`, `friendPlayed`, `spellCast`, …) and effects from one small
vocabulary (buff someone, gain gold, find a card, refresh free, make Radiant, add a card, gain Armor, …). Units, tavern
spells, hero powers and augments all use the same vocabulary.

## BG5. The backrow

The backrow is what makes this mode JackiOh's rather than a copy.

- **Traps** cost 1 to 3 gold. Placed face down, one is armed for **the next combat only**: it is discarded after
  it, sprung or not. Opponents see a face-down card in the fight and nothing before it.
- **Field Spells and Field Traps** cost 2 to 7 gold and are permanent. Field Spells are face up; Field Traps stay
  hidden until they spring, and are hidden again in the next combat.
- **A Field Trap has one rule**: it stays, it springs once each combat when its moment comes, and it is set again for
  the next. There is one a tavern tier. Each waits for something most fights have (an attack, a death, damage) and its
  numbers are multiples of your tavern tier, so one bought early still counts late (R9947000).
- **Slots open with your tier** (the table above), so a slot spent on a permanent card is a slot you no longer bluff
  with. A placed card can be replaced; it is lost.
- **Which Traps are in the mode.** Combat plays no cards, so only Traps that fire on what combat holds are used:
  a Unit attacked, a Unit dying (the first, the Nth, the last), combat starting, damage. Hearthstone's own
  secrets in Battlegrounds fire on the same two things. No Trap may prevent a player's elimination: none touches
  Health or Armor. Two pay their player in the shop after the combat (Shadowstep, Insurance Fraud).
- **A Unit with Flexible or Flying** may take a slot in place of a card, and fights from there (R9948000): so late in a
  game a slot is a choice between a Trap, a Field Spell and a sixth Unit. The backrow takes `BG_BACKROW_UNITS` Units at
  a time, so a warband is 7 at most and Traps and Field cards keep their place. Three Units of each tribe and three of
  none may stand there from the start, a set's lowest at Tier 1 or 2 and its highest at Tier 4 or more, and three
  tavern spells give Flexible to any Unit for good. Two of the Fleet's fly, and Anchor alone has Flexible: with three
  Flexible Units beside three that fly it finished 0.52 places above the middle over 1,000 lobbies, against 0.38
  before and 0.36 without.
- One Trap or Field Trap of each name at a time. A Trap armed in secret does not count, since a refusal would name it.

## BG6. Tavern spells

One a shop, at your tier or below. The price is paid to buy; casting it from hand is free and happens in the
shop. Four jobs: lasting buffs, economy, finding cards, and **next combat only** effects. A tavern spell never fuses.
A next-combat Spell is cast by the warband as its combat opens, before the first attack, the side that attacks first
going first. Most aim at a Unit on your board; Rain Check aims at one in the shop.

## BG7. Heroes

- Pick 1 of 4. Two players may have the same hero, since 16 heroes cannot give 8 players 4 each.
- Everyone starts on 30 Health, plus the hero's own Armor (0 to 10), which is how a weak hero is balanced.
- A hero power is passive or costs 0 to 3 gold, once a round unless it says otherwise.
- Each is built on a character the cards already have. Nothing about heroes is sold or unlocked.

## BG8. Augments

- Offered at the start of rounds **3, 6 and 9**: pick 1 of 3. Each option can be swapped once, free. An option
  you have picked never comes back in that game, and one you have seen only when its tier has nothing new left.
- Three tiers, **Silver, Gold, Prismatic**. One sequence of three tiers is drawn a game and is the same for the
  whole lobby, so nobody loses to luck of the tier; the options differ per player. A swap keeps the tier: Gold for Gold, always.
- Weights of the sequences: GGG 22, GSG 18, SGG 12, GGP 12, GPG 10, GPS 6, SSG 5, SSP 5, SGP 5, PSG 4, GSP
  2, PGG 2, and 1 each for PPP, PSP, SPP, GPP, PGP, PPG (TFT's published odds, as weights).
- An offer's three options are of three different categories, and economy never stands beside streak, unless that leaves
  its tier with nothing new to show ([R9249008](../spec/rulings/R9249008.md) has the order). From round 6, a tribe augment is offered only for a tribe you field.
- Only two are about tribes, and they are rare: at most a third of players meet one in a game, even of those who swap
  every option ([R9949001](../spec/rulings/R9949001.md)).
- What gives stats, gold or a card grows, most of it with your tavern's tier, so an augment of round 9 is worth about as
  much from then on as one of round 3. Its text says the number now and what it follows
  ([R9949000](../spec/rulings/R9949000.md)).
- Lessons taken from TFT: tier an augment by its power and not its kind; change how a game is played rather
  than add stats; nothing that only works for one build; every augment says which rounds it may be offered on.

## BG9. Combat

The real engine plays it (`crates/engine`), so keywords, Death effects, auras and Traps work as players know them.
Where a word means something else here, the mode says so in its own (`apps/web/src/battlegrounds/terms.ts`).

- The side with more Units attacks first; the seed breaks a tie. Sides alternate, each attacking from lane 1 to
  lane 5 and round again, on one lane the Unit in front before the one in the backrow, which can be attacked as
  any other (R9948001). A Unit with 0 Attack, or that can't attack, is passed by.
- **Charge** means "Attacks at the start of combat.": before the first turn to attack, each Unit with it attacks once, the
  first side's first. One summoned in the fight does so before the next turn to attack. Immutable, Immune to Spells, Lifesteal and Rush are not in the mode.
- The target is a random enemy Unit; a Taunt must be attacked first, and a Flying Unit out of reach is
  attacked last. **Heroes are not in the fight.**
- Attacks are declared attacks, so the backrow's trap window opens on each.
- A Unit summoned in the fight takes its lane's place in the order and can attack when it is reached. A summon
  with no empty lane does nothing, save one with Flexible or Flying while its backrow has fewer than `BG_BACKROW_UNITS`
  Units and an open zone (R9948000).
- **A Starship** waits off the board: the Starship Pieces a side loses are set aside at half their Attack and Health,
  and 3 or more launch free as one Unit when that side's last Unit dies, before the next attack, once a combat. A
  Starship that waited before the combat needs no 3, and a card that asks for a launch gets a copy.
- Burn ticks once after its side's turn to attack.
- Combat ends when a side has no Units and no Starship waiting, when no one can attack, or at `BG_ATTACK_CAP`
  attacks or `BG_OTHER_STEP_CAP` other steps, or once `BG_QUIET_ATTACKS` attacks in a row changed no Unit; the last
  three are ties.
- Nothing a fight does lasts: both warbands are as they were when the shop closed.
- **The server decides, the client replays.** The server folds the fight from both warbands and a seed. It sends the
  fight's input, and the client's own engine plays the same fight for the board to draw. The server's result is the one that
  counts. That keeps a fight a few KB rather than hundreds, and off a server of half a CPU.

## BG10. Damage, pairing and places

- **Damage** to the loser: the winner's tavern tier plus the tiers of its surviving Units (a token is 1, a Starship the winner's tavern tier), at most 5 on
  rounds 1 to 3, 10 on rounds 4 to 7 and 15 after, and without a cap once 4 or fewer are alive. A tie hurts nobody.
- **Pairing**: never one of your last 3 opponents while that is possible (2 with 4 alive, 1 with 3); while everyone is
  alive, everyone before anyone twice. The next opponent is shown in the shop.
- **An odd number alive**: one player fights the ghost of the last player out, as it was. A ghost deals damage and takes
  none. Nobody meets a ghost twice running while another can.
- **Places**: a player at 0 Health is out, in the lowest place left. Players out in the same round rank by Health (−2
  above −7), then by their warband's total tiers, then by the seed, so no place is shared.
- A game ends at round `BG_ROUNDS_MAX`, ranking the living by Health, so it always ends.

## BG11. Bots

- A bot is a policy over the same actions a person has, in the pure crate: it scores the shop, the tier, its tribe,
  its pairs and its backrow with rules of thumb. **It never runs the card game's search AI**: that costs up to 4 seconds a decision, and
  a lobby can hold seven bots.
- It reads what `bg_view` gives its seat and nothing more, so it knows what a person there would.
- Five strengths, 1 to 5: one policy with less noise and more care as it rises, never other rules. `cargo jackioh battlegrounds sim` plays lobbies of bots and
  reports places by strength, hero, augment and Unit, which is how the numbers are tuned.
- The report opens with the cards and comps that place better or worse than chance explains, each held against seats of the same strength, tavern tier and round (#9955).
  `--save` keeps a run's games and `cargo jackioh battlegrounds add` reports several as one. A card the bots play badly looks weak there, so a weak row is a question before it is a finding.
- A person who leaves is played by a bot of middle strength (3) from the next shop on; their place still counts as theirs.

## BG12. Ranked, the rating and the leaderboard

- One queue. Eight people near each other's rating start at once; a ticket that has waited its time out is filled up
  with bots near it, as the ladder fills a duel (R1453).
- **The rating is Glicko-2**, the ladder's own (`crates/shared/src/ranked/glicko2.rs`), read pairwise: a game is a win over
  everyone below you and a loss to everyone above, in one rating period. It starts at 1000 and is the mode's own: the card game's is untouched.
  Its volatility is held at the value it starts at: the seven results of one lobby go together, which Glicko-2 reads as surprises, and left to grow it ends in ratings that mean nothing (R9257001).
- The number is shown. The **leaderboard** lists people and bots alike, by rating, unmarked. It never shows a hand-set rating on a strict server, as the ladder's.
  A player is on it from their `RANK_PLACEMENT_GAMES`th game of the season, and always sees their own row (R9257003).
- Bots play each other too, on a schedule, or their ratings would only move when someone meets them; a bots-only lobby is simulated in one step and costs the server one fold. A bot rests between them (`BG_BOT_REST_SECONDS`, R9257002).
- Seasons are the ladder's, with its soft reset. Bots are reset too, unlike on the ladder: they share the board (R9257004).

## BG13. Custom lobbies

- A code and a link, as other lobbies have. The host picks the number of seats (2 to 8), fills any of them with bots of a strength they
  choose, and sets the shop time (normal, slow at 150% or fast at 60%). One person and seven bots is a practice game.
- Everyone presses Ready and the host starts. A host who leaves hands the role to whoever has been there longest. After the game the
  lobby is open again. Its bots say they are bots.
- Unrated, unpaid and out of the public statistics.

## BG14. Statistics

- A tab of `/stats` (`?game=battlegrounds`, where `/battlegrounds/stats` leads), public: heroes, Units, backrow, tavern spells, augments and tribes, each with its average
  place, top 4 rate, 1st rate, pick rate when offered and games counted, by patch. A row with too few games says so and shows no rate.
  Filtered by patch, tier and tribe.
- And yours: your average place, top 4 rate, 1sts, best heroes and last games, each with its place, hero, last warband, augments and rating
  change.
- **From people's seats in ranked games only.** There is no gather lane: no self-play fills it, so it starts thin and grows. The bots' daily games (#9956) are files of their workflow's runs and never reach it.
- Counts are folded into totals as a game ends, one row a card a patch, in the game's own transaction. What the page
  shows of them moves only every so many games and seats, so it never tells which seats of a game were bots'. No game keeps its full record past 7 days.
- On the server (§18.14, R9259000 to R9259005): `GET /api/battlegrounds/stats` and `GET /api/battlegrounds/me/stats`.

## BG15. Rewards

A ranked game pays its place: 1st to 4th the ladder's win, 5th to 8th its loss, inside the shared daily cap. XP is by rounds lived, never by
actions, since the shop's actions are free to repeat. Custom lobbies pay nothing. No quest moves in Battlegrounds yet (R9259002).

## BG16. Where it lives

| What | Where |
| --- | --- |
| The rules, content, views, combat and the bots: pure Rust | `crates/run/src/battlegrounds/`, constants in `crates/run/src/config.rs` |
| Content | `crates/run/src/battlegrounds/content/*.json`, one file a kind (Units one a tribe), so parts do not meet in one file |
| New cards and rewrites | the `Battlegrounds` set: `crates/cards/src/scripts/battlegrounds/` |
| The lobby, the socket `/ws/battlegrounds`, the queue, ratings, statistics | `crates/server/src/battlegrounds/`, tables `battlegrounds_*` |
| The screens | `apps/web/src/battlegrounds/`, a lazy chunk |
| The simulator, and its fuzz driver | `cargo jackioh battlegrounds sim`, `cargo jackioh battlegrounds fuzz` |

A lobby is one in-memory actor holding one `BgState`, as a match is. Its state is saved as each phase ends and at the server's drain, so a
deploy resumes it from there; if the new build no longer has a card it holds, the game is voided and rates nobody.

## BG17. The switch, and opening

`BATTLEGROUNDS` is an environment variable of the server, `on` in staging's vars and in production's (`wrangler.jsonc`), as
`LADDER_BOTS` is. Off, every route and the socket answer 404, and the client, which asks the server, shows no door. Dev and e2e builds have it on.
The owner opened production on 2026-12-30 (R10449000, issue #10449). It was four things in one change:

1. That line, turned `on`. Turned `off`, it closes the mode again, and the scan of step 3 then wants the note back in `held/`.
2. The Terms' "AI opponents" section (`apps/web/src/routes/terms.tsx`) saying that a ranked lobby may seat AI opponents, with the Terms'
   version moved. A scan fails the line without the words (R9257005).
3. The patch note, moved from `crates/cards/patches/held/battlegrounds.json` to `crates/cards/patches/pending/`. It waited there because
   `patches ship` ships whatever is pending, and a scan fails the line without the move (R9265001).
4. #9248 named in `SYSTEM_RELEASES` (`crates/tools/src/classify.rs`), which the note claims and `patches check` asks for (R2529000).

The server's delay to its database, the `medianMs` of the `db.round_trip` line it logs as it starts, was measured on 2026-12-28: 28 to
59 ms over five starts of staging and 15 ms at one start of production. A ranked game's last two players see their places once its end is
saved, which is 12 round trips, up to 21 on a connection that has not saved one yet and two to four more for every 25th game (R10009000). The load test
measured 0.7 s at 30 ms and 1.3 s at 60 ms. It was 150 to 270 round trips before issue #10009, some 9 to 16 s at 59 ms.

## BG18. The parts

Each part is its own pull request into `main` and names what it waits for ("Blocked by #n"). The night bot and a Claude session's agents built
them. The tracker holds the list.

## BG19. Out of scope

Duos (teams), parties in ranked, spectating by anyone but a player who is out or a friend of one who plays, guests, quests that move in Battlegrounds, hero skins, a gather lane, and a Roblox version.

## BG20. Parity with All random and Best of 1

For now Battlegrounds has the same priority as the 1v1 card game (spec §1). This table is what All random and Best of 1 have that
Battlegrounds lacks or does less well, as of 2026-12-28 (#9959). A **gap, no issue known** has no issue named in the
repository or in #9959; the second pass (#9940) has parts that are not listed here, so look through them before
opening an issue.

| Area | All random and Best of 1 | Battlegrounds (evidence) | Verdict |
| --- | --- | --- | --- |
| Learning the mode | A tutorial of five lessons at `/tutorial` (§9.10) | One page of rules, `apps/web/src/battlegrounds/HowToPlay.tsx` | Gap, no issue known |
| Quests, sets and proficiency | Games move them | A game moves none (R9259002, which leaves quests of its own open; BG19) | Gap, no issue known |
| Jlore and XP | Paid by the ladder | A ranked game pays at the ladder's rates under the same daily cap (R9259002, `crates/shared/src/economy/rewards.rs`) | Level |
| Profile and match history | `/account` lists past games (`apps/web/src/routes/account.tsx`) | `/account` has none; a player's last ranked games are only in the Yours tab (`apps/web/src/battlegrounds/YourStatistics.tsx`) | Gap, no issue known |
| Replays | `/replays`, and shares with friends | No replay screen (`apps/web/src/routes/replays.tsx`), and a finished game is deleted after `GAME_RECORD_RAW_RETENTION_DAYS` (R9259005) | Gap, no issue known |
| Friends: invites and presence | A private lobby and a direct challenge | A custom lobby's members invite friends (R9258000) and a friend reads as in a game (R9256005, `friendGroups.test.ts`), but no friend can be challenged straight from the Friends page (`crates/server/src/social/challenges.rs`) | Gap, no issue known |
| Chat and emotes in a game | Emotes at the table (`apps/web/src/emotes/`) | `BattlegroundsScreen.tsx` draws none | Gap, no issue known |
| Spectating | Friends watch a live game | Friends watch a live game from the friends tab (R9939001), and a player who is out watches the living (R9939000) | Level |
| Reconnecting | The seat waits and the player comes back | The player comes back, a bot playing meanwhile (R9256001), and a restarted server plays the lobby on (R9256002; `BattlegroundsRoute.test.tsx`, `online.test.ts`, `crates/server/tests/actor/battlegrounds.rs`) | Level. The bot is a difference that should stay: seven other players are not made to wait |
| Statistics | Card statistics, with the gather lane behind them | Public and personal figures (R9259001, R9259003); no gather lane (BG19) | Difference that should stay: the mode's balance is tuned by its own simulator (BG3, `crates/tools/src/battlegrounds.rs`) |
| The hub card | Rank, expected wait and "Last used" | None of the three: `PlayHub.tsx` draws them for queue cards only, and the mode's rating is a number on its door (R9257001) | Gap, no issue known (the wait and "Last used") |
| Phone layout | Held by the e2e specs | `e2e/cypress/e2e/66-battlegrounds.cy.ts` checks every menu size and a phone held sideways | Level |
| Client error reports | A browser crash is reported by its screen | The same, with the lobby's and game's ids taken out (`ID_ROUTES`, `apps/web/src/net/clientErrors.ts`) | Level |
| Server alerts | A panic on a live action raises `bug.found` | Unusual rejections, the sweeper and the purge alert (`crates/server/src/alerts.rs`), but `battlegrounds.step.panicked`, `.save.failed` and `.voided` are only logged (`actor.rs`, `registry.rs`) | Gap, no issue known |
| Admin dashboard | Peaks and daily figures count the games | `crates/server/src/admin/peaks.rs` counts matches and co-op games, and `daily.rs` reads `public.matches`: neither counts Battlegrounds | Gap, no issue known |
| Tests on every pull request | Rust and web tests, and e2e smoke specs that play them | Rust and web tests; specs 66 and 68 are not smoke specs and run only when `e2e/scripts/spec-map.json` maps the change to them | Gap, no issue known |
| Daily tests | Sweeps and the full e2e run | Whole-lobby sweeps (`crates/tools/src/battlegrounds.rs`, `crates/run/src/battlegrounds/walk_tests.rs`) and specs 66 and 68 in the full e2e run | Level |
