# The Vainglorious Sovereigns: the brief

The dungeon run's own set (issue #6063, rulings R6063000–R6063999): the designer's content that replaces
[§15](../spec/15-dungeon-run.md)'s placeholders, the engine and run rules it needs, friends' runs, and how the
run is balanced. The designer's notes are [`JackiOh_VaingloriousSovereigns_Cards.md`](../JackiOh_VaingloriousSovereigns_Cards.md);
this brief maps them onto the engine and the run and is the plan until the spec holds each part. Where a note
and this brief differ, the difference is listed in VS14 for the designer, and the spec, once written, wins.

## Contents

- [VS0. The set in one page](#vs0-the-set-in-one-page)
- [VS1. Where it lives](#vs1-where-it-lives)
- [VS2. Boss Auras](#vs2-boss-auras)
- [VS3. The Regenerating Deck](#vs3-the-regenerating-deck)
- [VS4. Artifacts in a fight](#vs4-artifacts-in-a-fight)
- [VS5. Campfire tiers](#vs5-campfire-tiers)
- [VS6. The generic cards](#vs6-the-generic-cards)
- [VS7. The encounters](#vs7-the-encounters)
- [VS8. Difficulty steps](#vs8-difficulty-steps)
- [VS9. Dealing encounters onto the map](#vs9-dealing-encounters-onto-the-map)
- [VS10. Every artifact and what the engine needs for it](#vs10-every-artifact-and-what-the-engine-needs-for-it)
- [VS11. Friends' runs](#vs11-friends-runs)
- [VS12. Balancing: gathering play](#vs12-balancing-gathering-play)
- [VS13. Build order](#vs13-build-order)
- [VS14. Open questions for the designer](#vs14-open-questions-for-the-designer)

## VS0. The set in one page

The Vainglorious Sovereigns are who a dungeon run fights. Every enemy is an **encounter**: a named opponent with
a fixed decklist, a hero health set by its tier, a **Boss Aura** (its resources: mana curve, opening hand,
draws, hand cap) and its own **artifacts**, which act inside the fight as a permanent's text does. An encounter
can stand at several tiers, and at a higher one it takes a **difficulty step** (VS8): an artifact turns
Radiant, a new one joins, its cards turn Radiant.

The set brings:

- **seven generic cards** (VS6) that enemies play and the run's packs deal;
- **each encounter's own cards and tokens** (Happy Dino, the Rats, The True Wish, Ride-or-Die Stan, Astral
  Project, …), dealt only by its deck and its pack;
- **the Boss Auras** (#O1–#O6) and **the Regenerating Deck** (#O7), the general artifacts any encounter may
  carry;
- **each encounter's artifacts** (#A1.1, …), which, but for the Unobtainable ones, the player can win and carry
  in later fights;
- **campfire tiers** (VS5), Comfy, Cozy and Cozy-comfy, each with five choices.

Of the 64 encounter slots the designer filled 18 normal encounters (9 written out in full), one elite, two
mini-bosses and two bosses; the rest are open. A run deals from what is written, and the placeholders fill
each kind the set does not yet hold (VS9).

The dungeon run gains **friends' runs** (VS11): a signed-in player sees a friend's current and past runs and
watches the fight a friend is playing, as Play together already watches a friend's match.

## VS1. Where it lives

- **The set.** A new row of the set table (`set_table!`, `crates/engine/src/wire/catalog_types.rs`):
  `VaingloriousSovereigns = "Vainglorious Sovereigns"`, `stage: HeldSinglePlayer`, segment
  `vainglorioussovereigns`, abbreviation `VS`, no shadow-ban share. It is single-player ([[R1846001]]): no
  deck a player builds holds its cards, and until its release turns it `SinglePlayer` no pool reaches it but
  one that names it ([[R4577000]]). The reserved Boss and Boss-X rows stay empty and reserved.
- **Ids and numbers.** Card ids are `vainglorioussovereigns-<index>` with the index's `.` written `-`, as the
  other sets' tokens are. The encounters are #1–#64 (no card takes a bare encounter number); an encounter's own
  cards are #N.k under its number, as the designer numbered them, the duplicated #8.3 resolved: Happy Dino
  #1.1, The True Wish #6.1, Rat #8.1, Big Rat #8.2, Princess #8.3, Cupcake #8.4, The Sewers #8.5, Skitter #8.6,
  Ride-or-Die Stan #13.1, Astral Project #17.1. The generic cards the designer left `#XX` take #65–#71 in the
  notes' order: Shadowflame #65, Molten Giant #66, Pizza #67, Lightstick Ocean #68, Star Aligner #69,
  Scapegoat #70, Take 'Em Upstate #71. The artifacts keep the designer's numbers as their index: `O1`–`O7` and
  `A<N>.<k>` (ids `vainglorioussovereigns-o1`, `vainglorioussovereigns-a1-1`), in their own range after the
  cards.
- **The spec.** The set's cards are a catalog note, `spec/08-catalog/8.16-vainglorious-sovereigns.md`
  ([[§8.16]]), its tokens in [§7](../spec/07-tokens.md)'s held table as the held sets' are. The run's rules for
  the set (auras, artifacts in fights, campfire tiers, encounters) go into [§15](../spec/15-dungeon-run.md) as
  each part lands, replacing what they supersede; the engine's into [§2](../spec/02-core-systems.md) (the seat
  rules), [§3](../spec/03-zones.md) (the artifact zone) and [§5](../spec/05-card-types.md) (the Artifact type).
- **The run's data.** The encounters are a file of the run crate read at compile time,
  `crates/run/src/sovereigns.json` (CLAUDE.md rule 4), as `assault.json` is the Assault's: each encounter's
  kind, tiers, rarity, health by tier, aura, artifacts, decklist by catalog id, opening-hand rules and
  difficulty steps. `run_catalog_content` deals from it; `placeholder.json` stays the test fixture and fills
  any kind the file leaves empty.

## VS2. Boss Auras

A Boss Aura is an enemy's resources, carried as an Unobtainable artifact. Each encounter names one; an
encounter that names none (Big Happy Dino) carries the Weak Aura. Every aura has the enemy go second, which
a run fight already does (the human is P1, and P1 takes the first turn, §2.1 step 5).

| # | Aura | Mana curve, then holds | Opening hand | Draws a turn | Hand cap | The Coin | Tiers |
| --- | --- | --- | --- | --- | --- | --- | --- |
| O1 | Weak | 1, 1, 2 | 4 | 1 | 10 | none | 1–2 |
| O2 | Normal | 1, 2, 3, 4 | 4 | 1 | 10 | yes | 2–4 |
| O3 | Strong | 2, 3, 4, 5 | 5 | 1 | 10 | yes | 4–7 |
| O4 | Oppressive | 2, 3, 4, 5, 6, 7 | 5 | 2 | 10 | yes | 7–10 |
| O5 | Overpowering | 2, 4, 6, 8 | 6 | 2 | 12 | yes | 11–12 |
| O6 | Absolute | 3, 5, 7, 9, 11 | 7 | 3 | 12 | yes | 13+ |

**The mana curve** is the seat's max mana at each of its own turns, from its first: the nth number at its nth
turn, the last number from then on. It replaces §2.3's refresh (turns started plus `mana_bonus`, capped at
`mana_cap`) for that seat; temporary mana, Overload-style locks, credit and every card's mana change still
apply on top of it, and `MANA_CEILING` still caps what is held. The tier's `RUN_TIERS` row keeps setting the
rest (deck size, hero health).

**What the engine gains** (part 1, `Handicap`, beside [[R180]]–[[R183]] and every field absent by default, so
every other game hashes as before):

- `mana_curve: Option<Vec<i32>>`: the curve above;
- `opening_coins: Option<i32>`: The Coins this seat is dealt after the mulligans in place of
  `OPENING_COINS`' (the Weak Aura's 0);
- `hand_cap: Option<i32>`: this seat's hand size in place of `HAND_CAP`, as a set hand size is
  (`query::hand_cap_of`, [[R1143]]), never past `HAND_CAP_MAX`;
- the opening hand and the draws are the existing `extra_opening_cards` ([[R182]]: P2 draws 4, so Strong's 5
  is +1, Overpowering's 6 +2, Absolute's 7 +3) and `extra_draws_per_turn` ([[R183]]: 2 draws is +1, 3 is +2).

**Prepare** (VS5) is the human's side of the same: `turn_one_mana: Option<i32>`, crystals added on the seat's
first turn only, beside `extra_opening_cards` for its cards.

The aura is data of the run (`sovereigns.json`'s `auras`), turned into those fields by `run_fight_setup`; its
artifact card (#O1–#O6) is what the fight's rail shows, and its script does nothing, the fields being the rule.

## VS3. The Regenerating Deck

\#O7, an Unobtainable artifact (Fading One, Goat Truther). Its seat's library always holds what it started with:

- **Regenerating.** Whenever a card leaves that library by any means (drawn, milled, discarded from the deck,
  exiled, recruited, stolen, cast from the deck), a fresh copy of the card it was at the fight's start (the same
  catalog id, and Radiant or Buffed as the deck's marks dealt it, [[R2702000]]) is shuffled into the library at
  a position the game's `Rng` draws ([[§10.7]]). The library never empties, so the seat never fatigues.
- **Immutable.** Nothing changes a card in that library or takes one from it for another player: a steal,
  swap, transform, cost change, Buff or mark aimed at a card there does nothing to it. A card shuffled in by an
  effect is added as any card is, and is not regenerated when it leaves (only the starting cards are).
- **Its count.** The library's size is shown as any library's. Effects that read the library's cards (Reno's
  "no duplicates", a "draw your highest-cost card") read what is there.

It is a seat flag, `regenerating_deck: Option<bool>` on `Handicap` (part 1), set by the run when the encounter
carries #O7; its artifact card is shown on the rail.

## VS4. Artifacts in a fight

Today an enemy's artifacts change nothing in a fight ([[R3586001]]) and a player's Combat artifacts are
handicap numbers ([[R2922001]]). The Sovereigns' artifacts are text: triggers, auras, start-of-game effects.
They become **cards of a new type, Artifact**, that sit in a new per-seat zone for the whole fight. This
replaces R3586001 for every encounter that carries a Sovereigns artifact, and adds a way for a player's
artifact to be a card.

- **The type.** `CardType::Artifact` ([[§5]]): no cost that is paid, no stats, a base face and a Radiant face,
  which is the designer's `~~~` text. It is never in a deck, a hand or a pool that does not name it, and the
  catalog census counts it apart.
- **The zone.** `artifacts`, one per seat ([[§3]]), public to both seats like the Assault's upgrade tray, with
  no limit. `CreateGameOptions.artifacts: Option<PerPlayerOpt<Vec<ArtifactSeed>>>` (id and Radiant), which
  `replay::ReplayInput` carries the same way; absent, a game hashes as before.
- **When.** They enter at setup, before the shuffle and the opening draw, so a start-of-game hook (Wishful's,
  Masked's, Honest Work's) fires with the start-of-game effects ([[§2.1]]).
- **How they act.** Every hook a card script can declare that a permanent on the field would answer (an Aura,
  a cost rule, Whenever, Start and End of Turn, After you play, a death watcher, a damage watcher, start of
  game) answers from the artifact zone, controlled by its seat. A counter on it (Ooo Feeding Time?'s upgrade)
  lasts the fight. It is not a permanent for any other rule: it cannot be targeted, chosen, destroyed,
  exiled, returned, stolen, copied, silenced or counted as a permanent, and no random pool of permanents
  holds it.
- **Disabled.** An artifact can be **disabled** (Honest Work, Bootstraps): it stays in the zone, face shown
  greyed, and no hook of it answers for the rest of the fight.
- **The view.** `view_for` shows both seats' artifacts face up, each with its Radiant flag, its counters and
  whether it is disabled; the fight's rail lists them under You and the enemy's name ([[R3912000]]).
- **The run.** `run_fight_setup` passes the enemy's artifacts (its aura's card, #O7 when carried, and its own
  at its difficulty step, Radiant as the step says) and the human's held artifacts that are cards, each Radiant
  when the run made it so (Smith, VS5). A player's artifact that is a card has a rarity (Common to Legendary),
  which maps onto the run's tiers for points and prices: Common Bronze, Rare Silver, Epic Gold, Legendary
  Platinum, Mythic Diamond.

## VS5. Campfire tiers

A campfire has a tier by its act: Comfy in the first act, Cozy in the second, Cozy-comfy in the third. It
offers one free choice of five, replacing §15.8's four (rest's max HP and the buff go; Radiant moves into
Rest; the removal becomes Meditate):

| Choice | Comfy | Cozy | Cozy-comfy |
| --- | --- | --- | --- |
| Meditate | remove 1 card | remove up to 2 | remove up to 3 |
| Rest | make a (1) or (2) Cost card Radiant | make a (3) or less Cost card Radiant | make any card Radiant |
| Smith | make a Common artifact Radiant | a Common, Rare or Epic artifact | any artifact |
| Forage | Discover a Common artifact | Discover a Rare or Epic artifact | Discover a random artifact |
| Prepare | +1 card and +1 mana on turn one, next fight | +2 and +2 | +3 and +3 |

Meditate never removes the last card. Rest takes a card that is not Radiant yet. Smith takes a held artifact
that is a card and not Radiant yet. Forage offers three artifacts of the tier's rarities the run does not hold
(Discover's three, [[§6.3]]), dealt by the run's seed, and takes one or none. Prepare's bonus is spent by the
next fight, won or not. Each tier's numbers and rarities are constants of `crates/run/src/config.rs`.

## VS6. The generic cards

| # | Card | Cost | Type, rarity | Base | Radiant | What it uses |
| --- | --- | --- | --- | --- | --- | --- |
| 65 | Shadowflame | 2 | Spell, Rare | Tribute a Unit and deal damage equal to its attack to all enemy Units. | … to all enemies. | Tribute as an additional cost ([[§6.3]]), the tributed Unit's last known attack |
| 66 | Molten Giant | 15 | Unit, Epic | 8/8. Costs (1) less for each health your Hero is below its starting. | 16/16, Flashback, same discount | a cost rule reading the hero's starting health ([[R290]]) |
| 67 | Pizza | 0 | Spell, Common | Cast on Draw: Heal your Hero 4. | Heal 8. | cast on draw ([[R58]]) |
| 68 | Lightstick Ocean | 2 | Field Spell, Rare | Aura: Your Humans have +2/+2 and Lifesteal. | +4/+4 and Lifesteal. | an Aura by tag |
| 69 | Star Aligner | 3 | Unit, Epic | 7/7. Cry: if your Unit zones are full and all your Units have exactly 7 attack, deal 7 damage to a random enemy, 7 times. | 14/14; 7+ attack | a Cry with a board condition, random targets each time |
| 70 | Scapegoat | 0 | Spell, Common | Summon 2 Brittle 1 Sheep Tokens. | Summon 2 The True Sheep. | the Sheep token, Brittle ([[§6.1]]), M #88 The True Sheep |
| 71 | Take 'Em Upstate | 1 | Spell, Rare | Tribute 1. Exile a permanent. | … Give the card you Tributed Flashback. | Tribute, Exile, granting Flashback to a card in the graveyard |

All seven are deckable by enemies and dealt by the run's packs; a player's starting deck takes one only once
extracted (§15.7).

## VS7. The encounters

### VS7.1 The encounters written out

Health is ten times the tier unless the notes say otherwise. "Own cards" are the encounter's set cards.

| # | Encounter | Kind | Tiers | Health | Aura | Artifacts (base; difficulty steps in VS8) | Own cards | Deck | Opening hand |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | Big Happy Dino | normal | 1 | 10 | Weak | Ooo Feeding Time? A1.1, Mana Ceiling: Fruit A1.2 | Happy Dino 1.1 | 20 | random |
| 6 | The True Well | normal | 2, 3 | 20, 30 | Normal | Lucky Clover A6.1, Wishful A6.2 | The True Wish 6.1 | 20 | 4 Wishing Wells |
| 8 | A Giant Rat | normal | 1 | 10 | Normal | Persistence A8.1 | Rat 8.1, Big Rat 8.2, Princess 8.3, Cupcake 8.4, The Sewers 8.5, Skitter 8.6 | 20 | Super-Virus Injection at the bottom |
| 11 | Jul'dan | normal | 3, 4 | 30, 40 | Normal | Handlock A11.1 | none | 30 | at least one Montaña Giant |
| 12 | Fading One | normal | 8, 9 | 80, 90 | Strong | Regenerating Deck O7, Lost Ones A12.1, Masked A12.2 | The True Wish 6.1 | 20 | 4 Wishing Wells |
| 13 | Jungjook | normal | 7, 8 | 70, 80 | Strong | Your Idol A13.1 | Ride-or-Die Stan 13.1 | 30 | random |
| 14 | Verity | normal | 6, 7 | 60, 70 | Strong | The Chosen Tung A14.1 | none | 25 | random |
| 17 | Astral Projection | normal | 6, 7 | 60, 70 | Strong | Not of this World A17.1 | Astral Project 17.1 | 25 | at least one Astral Project; Alnilam at the bottom |
| 18 | Goat Truther | normal | 11, 12 | 110, 120 | Overpowering | Regenerating Deck O7, Honest Work A18.1 | none | 21 | a Scapegoat and a Blue Eyes White Felinor |

The encounters named without lists (The Father Pancake, Bone Blob, Mr. Mrow, Mana Hoarder, Gary the Gambler, A
Wee Whelp, The True 4 Mana 7/7, Dr. Seven, Shmen Shrode, KY Knowledge's End, The Shadow Board) are written into
`sovereigns.json` with their kind, tiers and rarity and no deck, and are not dealt until the designer writes
them (VS9). The two loot rooms (Treasure Room, Underground Forges) and Void Crevasse are not fights (VS9).

### VS7.2 Resolving the decklists

Every card the lists name is in the catalog but the generic cards and the encounters' own cards. The names that
differ from the catalog's:

| The notes | The catalog |
| --- | --- |
| Reoccuring Dream | Reoccurring Dream |
| Coin | The Coin (`core-t-coin`) |
| Arg-Arg Dender | Arg-Arg Defender |
| Kwzki | I Kwzki |
| Radiant Alnilam | Alnilam, a token, dealt Radiant (a deck mark) |
| Take Em Upstate | Take 'Em Upstate (#71) |

Several entries are tokens a player's deck never holds (Golden Grape, Wishing Well, The Coin, Hallucination,
IN33DH3 Prime, Last Word, Alnilam, the Prison). An enemy's deck is the run's to write, so `run_fight_setup`
marks its seat's deck written ([[R6063500]]): the engine takes it whole, tokens and held cards included, its
copies by `deckCopies`; the deck-building rules bind a player's deck, not an encounter's. A dealt seat
([[R433]]) would not do, since the AI's own view would hide its library. The decks are 20 to 30 cards; a deck's
size is its handicap's `deck_size`, its length ([[R184]]).

**Opening-hand rules** are dealt before the opening draw: a card "at least one in the opening hand" is put on
top of the library before the shuffle's draw and the rest shuffled under it; a card "at the bottom" is put at
the bottom after the shuffle; "4 Wishing Wells" puts four on top. They are a new field of the enemy's seat,
`CreateGameOptions.deck_order` (cards to the top, cards to the bottom), part 6's ([[R6063501]]): placed right
after the shuffle, then treated as any card by the rest of the setup (a Cast on Draw card shuffled in, a
mulligan).

## VS8. Difficulty steps

Each written encounter lists "Difficulty Changes" T1 to T3, the T standing for a **step**, not the map's tier:
step 1 is as prescribed, and each step keeps the ones before it. An encounter meets step k at the kth tier it
stands on (its tiers in rising order), so The True Well is step 1 at tier 2 and step 2 at tier 3; a curse
(§15.9) can raise every enemy's step by one, up to 3.

| Encounter | Step 2 | Step 3 |
| --- | --- | --- |
| The True Well | as prescribed | Lucky Clover Radiant |
| A Giant Rat | as prescribed | Persistence Radiant |
| Jul'dan | Handlock Radiant | every Giant in its deck dealt Radiant |
| Fading One | as prescribed | starts with a Prison on its side |
| Jungjook | gains Bias Immigration A13.2 | Your Idol and Bias Immigration Radiant |
| Verity | The Chosen Tung Radiant | starts with 3 random (4) Cost Traps set |
| Astral Projection | gains Purge A17.2 | Not of this World and Purge Radiant |
| Goat Truther | Honest Work Radiant | Honest Work replaced by Bootstraps A18.2 |

Bias Immigration's number, given as a second `#A13.1`, is A13.2.

## VS9. Dealing encounters onto the map

- A fight node of tier t deals, by the run's seed, one encounter of its kind (normal or elite) whose tiers hold
  t and that has a deck, weighted by rarity (Common 8, Rare 4, Epic 2, Legendary 1, Mythic 1, constants of
  `config.rs`), never one met earlier in the run while another is left. With none, the placeholders' enemy is
  dealt, as today.
- A mini-boss (tiers 5 and 10) and the final boss (15) deal from their kinds the same way.
- **Loot rooms** (Treasure Room, Underground Forges, Void Crevasse) stand on fight nodes of their tiers but hold
  no fight: entering one gives what a won fight of that kind pays (VS's notes: "Loot ROOM, no challenge"),
  without the health. Until the designer writes their loot, they are left out of the deal.
- Ghosts stay as built (§15.6).

## VS10. Every artifact and what the engine needs for it

| # | Artifact | Base | Radiant | Hooks it needs | Engine gap |
| --- | --- | --- | --- | --- | --- |
| O1–O6 | Boss Auras | VS2 | none | none (seat fields) | part 1's handicap fields |
| O7 | Regenerating Deck | VS3 | none | none (seat flag) | part 1's seat flag |
| A1.1 | Ooo Feeding Time? | after you play a Fruit, summon a Happy Dino with +1/+1 per earlier summon | and they have Rush and Reborn | after-play by tag, a counter on the artifact | part 3's zone |
| A1.2 | Mana Ceiling: Fruit | your Fruits cost at most (2) | at most (1) | a cost rule by tag | cost cap ("at most") may be new |
| A6.1 | Lucky Clover | you have Lucky 4 | Lucky 8 | a seat-wide Lucky grant ([[R1438]]) | Lucky given to a seat, not a card |
| A6.2 | Wishful | your Wishing Wells cost (0); start of game add one to your hand | a Radiant one | a cost rule by name, start of game | none past the zone |
| A8.1 | Persistence | after 5 of your Units die, add one of them at random to your hand | and make it Radiant | a death watcher with a count | none past the zone |
| A11.1 | Handlock | gain the (0) Life Tap heroic power | Radiant | an Activate on the artifact: draw 1, take 2 damage (Core #98's Life Tap) | an artifact that is activated |
| A12.1 | Lost Ones | your exile starts with 10 random Radiant cards | 20 | start of game, a random pool | none past the zone |
| A12.2 | Masked | you start with two Masochism Masks | two Radiant ones | start of game, put a Field Spell into play | none past the zone |
| A13.1 | Your Idol | Allure every other Unit that attacks your hero | every Unit | an attack watcher, a counter, Allure ([[§6.3]]) | none past the zone |
| A13.2 | Bias Immigration | Buff any card you Steal 3 times | 6 times | a steal watcher | a "you stole" event may be new |
| A14.1 | The Chosen Tung | when you first drop to 10 health, make your hand and deck Radiant | and they cost (2) less | a health watcher, once a fight | make Radiant in hand and library |
| A17.1 | Not of this World | whenever a Unit takes damage, destroy it | an enemy Unit | a damage watcher | none past the zone |
| A17.2 | Purge | end of turn, 1 damage to every enemy Unit | the same | end of turn | none past the zone |
| A18.1 | Honest Work | start of game, the opponent Discovers one of their artifacts: it is disabled | that one stays, the others are disabled | start of game, a Discover over the other seat's artifacts, disabling | disabling, a Discover answered by the other seat |
| A18.2 | Bootstraps | start of game, the opponent Discovers one of their artifacts and every other is disabled | every one is disabled | as Honest Work | as Honest Work |

Every artifact's script and tests go in `crates/cards/src/scripts/vainglorious_sovereigns/`, one file each, as
a card's do (CLAUDE.md rule 6).

## VS11. Friends' runs

A dungeon run today never touches the server (§15.1). Friends' runs let friends see each other's runs, the way
Play together already lets them watch a match ([[§9.5]]):

- **What is shared.** A signed-in player's runs are kept on the server as their run file (the setup, the
  starting unlocks, the action log and the catalog version, §15.2) and each fight's replay input, sent when a
  run starts, after each fight and when it ends, only while the social socket is open, never waking the server
  for it. A setting, "Friends can see my dungeon runs", on by default for a signed-in player like watching a
  match, turns it off and deletes what was kept. A signed-out (Sandbox-only) player shares nothing.
- **What a friend sees.** On Play together, a Runs tab lists each friend's current run (row reached, HP, score,
  the encounter they face) and their last finished runs, newest first. Opening one folds its run file in the
  browser (`run_fold`, the run crate in WebAssembly) and shows the map with the route taken, the deck, the relics
  and curses, each fight's result, and the score; a fight opens its replay. A run still on a fight shows it live:
  the friend's fight is a practice game in their browser, so it is watched by its replay input after each fight,
  not move by move.
- **Racing a seed.** A run's seed can be copied from a friend's run to start your own on the same seed
  (§15.2), and the Runs tab shows friends' runs on today's daily seed side by side.
- **The server** keeps a run per player per day for `RUN_SHARE_RETENTION_DAYS`, folds nothing (the client
  folds), and checks only size and that the reader is a friend. The spec section is §15.14, written with the
  part.

## VS12. Balancing: gathering play

The whole plan (measures, targets, playtest rounds, which knob moves which number) is
[`docs/dungeon-run-balance.md`](dungeon-run-balance.md). Three sources, cheapest first:

1. **The AI, every pull request and nightly.** `cargo jackioh run-sim` gains `--content sovereigns` and a table
   by encounter: each encounter's win rate, HP cost and turns at each tier it stands on, and each difficulty
   step apart. A per-pull-request test holds wide bands (a tier-1 encounter clearly winnable, a tier-15 boss
   clearly hard, step 3 harder than step 1); the daily super run plays the full budget and its report lands in
   the artifacts.
2. **Playtests.** A playtest build serves the set on the Sandbox (`?sovereigns=1` until the release), and a
   playtester's run-over screen offers "Copy run report": the run file and the fights' reports as one block of
   text, pasted into the playtest issue. `cargo jackioh run-report <file>` folds pasted reports and prints the
   same table as run-sim, so human and AI play read side by side.
3. **Played runs.** Friends' runs (VS11) keep run files on the server. Counting them per encounter
   (fights, wins, HP lost) is the same question #6027 asks an owner for finished runs; until that is decided,
   the server aggregates nothing, and the admin's Statistics tab reads only what #6027 allows.

A balance patch quotes the table it moved, as `docs/issues-and-patches.md`, Win rates in a balance patch, asks.

## VS13. Build order

| Part | What | Needs | Rulings |
| --- | --- | --- | --- |
| 1 | Seat rules: the aura fields, Prepare's `turn_one_mana`, the Regenerating Deck | none | R6063000–R6063099 |
| 2 | The set: its row, §8.16, the generic cards and the encounters' own cards with scripts and tests | none | R6063100–R6063199 |
| 3 | Artifacts in a fight: the type, the zone, setup, hooks, disabling, the view, the replay | none | R6063200–R6063299 |
| 4 | Friends' runs: the server's store and routes, the Runs tab, the setting, §15.14 | none | R6063300–R6063399 |
| 5 | The Sovereigns' artifacts as cards, with scripts and tests | 2, 3 | R6063400–R6063499 |
| 6 | The run: `sovereigns.json`, encounters on the map, difficulty steps, deck order, campfire tiers, the fight setup's auras and artifacts | 1, 3, 5 | R6063500–R6063599 |
| 7 | Balancing: run-sim by encounter, `run-report`, the bands test | 6 | R6063600–R6063699 |

Each part's rulings take the lowest free number of its range, so parts built side by side never clash.

## VS14. Open questions for the designer

1. **The Weak Aura's curve.** The artifact's line says 1, 1, 2; the table says 1, 2. The build uses the line
   (1, 1, 2).
2. **The overlapping aura tiers** (Weak 1–2 and Normal 2–4, …) are guidance: each encounter names its aura.
   A Giant Rat, a tier-1 encounter, names the Normal Aura; kept.
3. **Difficulty steps** are read as VS8 has them (the kth tier an encounter stands on). Encounters at one tier
   (A Giant Rat) list steps 2 and 3 all the same: they are reached only by curses.
4. **Fading One's deck** repeats The True Well's word for word, The True Wish included. Kept as written; the
   designer may mean an exile deck.
5. **The campfire** loses §15.8's +max HP rest and its buff. Kept as the notes have it.
6. **Ooo Feeding Time?'s "permanently"** is read as for the rest of the fight. A run-long counter is possible
   (the run keeps a counter per artifact) if meant.
7. **Honest Work and Bootstraps** disable the player's artifacts that are cards and the ones that are not
   (Economic artifacts do nothing in a fight anyway).
8. **Encounter rarity** is read as how often the encounter is dealt (VS9's weights).
9. **Lost Ones' exile cards** come from every card a run can meet, not tokens.
10. **Not of this World** (base) destroys any Unit that takes damage, the enemy's own included, as written.
11. **Deck sizes.** The lists sum to 20 (A Giant Rat), 25 (Verity, Astral Projection) and 21 (Goat Truther),
    not the 19, 26, 26 and 22 first written here; the build deals the lists ([[R6063502]]).
12. **Goat Truther's rarity.** The notes' table says Common and its heading Epic; the build deals it as Common.
13. **Fading One's starting Prison and Verity's three set (4)-Cost Traps** (step 3) are not built: their step 3
    plays as their step 2 ([[R6063504]]).
