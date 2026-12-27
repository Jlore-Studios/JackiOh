# Vainglorious: the build brief

2026-12-16 · revised from the designer's complete list of the same day (`JackiOh_Vainglorious_Cards.md`, #1–#213 with their tokens), wave 1 #7753, tracker #5865; first written 2026-12-07 from the preamble, revised 2026-12-14 from list v5

> **Vainglorious shipped in wave 1's release (#8144, R8144000)**, gated for the AI's own decks until its wave 2.
> `spec/` is the source of its rules: its cards are the rows of [[§8.16]] and its decisions are ruling notes in
> `spec/rulings/`. Where this brief and the spec disagree, the spec wins. The brief below is the build's record,
> kept for the item numbers code cites and for REVIEW Part A.
>
> **As written for the build.** This file
> reads the designer's complete list against the engine on `main`, names the engine pieces the cards still need
> and who builds them, gives the reading the build takes wherever the list is silent or ambiguous, lists
> what the owner ratified (VG4), and splits the cards into slices. A part that builds a card or a piece may
> change a reading here; it records its choice as a ruling note in its own issue's block (CLAUDE.md rule 3), and
> the ruling is what binds. `docs/felinors-vs-humans-set.md` is the model.
>
> The set is built on `main` behind the release gate (R1420), `stage: Held`, so its parts need no pending
> fragment, move no golden trace and can merge in any order (`docs/issues-and-patches.md`, A patch that takes
> several pull requests). It ships, as a major, once every card of the complete list is built (wave 1's last part,
> #7753), with the AI gated.

## Contents

- [VG0. What the designer asked for](#vg0-what-the-designer-asked-for)
- [VG1. The set in numbers, and its ids](#vg1-the-set-in-numbers-and-its-ids)
- [VG2. Readings](#vg2-readings)
- [VG3. The engine surface](#vg3-the-engine-surface)
- [VG4. What the owner ratified](#vg4-what-the-owner-ratified)
- [VG5. The parts and the card slices](#vg5-the-parts-and-the-card-slices)
- [VG6. The road to staging](#vg6-the-road-to-staging)

---

## VG0. What the designer asked for

- **A new set, Vainglorious (VG)**, the complete list of 2026-12-16: **#1 to #213 written out**, with their tokens. It
  replaces v5 of 2026-12-14, which wrote out #1 to #91 and named the rest. Seven entries the list does not number
  uniquely take #214 to #220 (the owner's call of 2026-12-16, #7753; VG1), and #175 is unused. Its theme is a MOBA's
  shop and arena: Items (Field Spells, Spells and Traps that stand for gear and potions), the heroes who use them and
  their Disciples, the lanes' Minions and Turrets, the Traces, the Roll Locks and a rank system.
- **New mechanics:** Crit X with Bad Luck Protection and Lucky, Cast on Discard, Heroic (E1 to E3, done), Activate
  Attack (v5, done, A9), and the complete list's **Disciple**, **Once Per Game** and **Disenchant** (E5 to E7, part 3,
  #7760), with "Mighty cards should be yellow" (E8).
- **Supplementary balance changes to shipped cards:** Core #65 Masochism Mask renamed **Anguish Amulet**, and
  Stinkyscape+ #7 Churnwalker renamed **Blood Bonder** with the **Human** tag (done, v5's part B). The complete list
  adds: **FvH #16.1 Travertine Stack gains Cast on Discard** ("Misc Changes"), and shipped cards whose effect happens
  once a game gain **Once Per Game** ("apply retroactively"). Both go live as a balance patch of their own, with a
  pending fragment (part 3, #7760).
- **Changed entries of #1 to #91** (part 2, #7759): #4 Mobile Losers costs (4) and #4.2 to #4.5 have text; #30 Thieves
  Gloves loses Item and Utility-Item; #54.2 Discord Note is a Spell; #69 Yates reads M, O, U, S and E in a card's text;
  #81.2 Mimicked Elemental is a Unit; #87 Big Grab Bag costs (2), #88 Small Grab Bag (1), #90 Armed and Dangerous (4);
  #91 Coronation adds a Disciple, and its four assistants (#91.1 to #91.4) are retired (the owner's call, #7753).
- **Art.** The names come from a MOBA; the cards' art and FX are JackiOh's own, drawn in the house style
  (`docs/ADDING_CARDS.md`), never another game's assets. The list's "{For AI: …}" notes ask for looks (#98's rarity
  gem, #106's portal, rune banner and walls, #179's alternate skin); the set's look-and-sound part takes them.

## VG1. The set in numbers, and its ids

| | Count | Notes |
| --- | ---: | --- |
| Numbered cards | 219 | #1 to #220 but #175, which is unused; every one has an entry |
| Tokens | 47 | on the sub-numbers of the cards that make them; #91.1 to #91.4 are retired |

Its 219 cards are **48 Common, 72 Rare, 59 Epic, 30 Legendary and 10 Mythic**, the tokens apart. #1 to #91 and
#214 Capacitor Plate (91 cards, #4 counted) were v5's and are built (wave 0, #5865); #4 Mobile Losers, its four tokens
#4.2 to #4.5, and #92 to #220 (153 entries with #4) are new, written by part 1's foundation (#7758) with stub scripts
that the slices (VG5) replace.

**Ids.** `SetName::Vainglorious`, written `"Vainglorious"`, segment `vainglorious`, abbreviation `VG`,
`shadow_ban_share` `(1, 5)` as FvH's, the last row of `set_table!`, `stage: Held`. Cards are
`vainglorious-NNN`, a token `vainglorious-NNN-k` (index `"4.1"`). Scripts live in
`crates/cards/src/scripts/vainglorious/cNNN_slug.rs` (a token `cNNN_k_slug.rs`, the slug the name lowercased with `_` between its words: #3 3-Mans
Truther's `c003_3_mans_truther`, #129 5v5 ARAM's `c129_5v5_aram`). Its §8 note is
`spec/08-catalog/8.16-vainglorious.md` (§8.16; §8.15 is Stinkyscape++'s).

**The numbers stand as the designer wrote them** (the owner's call of 2026-12-16, #7753), with these fixes, in list
order:

| Id | Card | Why |
| --- | --- | --- |
| #214 | Capacitor Plate | v5's `vainglorious-092`, the list's second #12. #92 is Weapon Infusion's. |
| #215 | Frozen Through Time | Printed `#XX`. Its tokens (`#XX.1` to `#XX.7`) are #215.1 to #215.7. |
| #216 | Superscout 2000 | The second #115 |
| #217 | KY's Archive | The second #118 |
| #218 | Weighted Trace | Printed `#XX` |
| #219 | Sovereigns Rise | The second #187 |
| #220 | The Forgotten | The second #198 |

**The unnumbered tokens** take a number under the card that makes them:

| Id | Token | Printed | Made by |
| --- | --- | --- | --- |
| #87.1 | Reforger | `#Token` | #87 Big Grab Bag and #89 Eternal Forge (v5) |
| #96.2 | Heir of the Last Light | `#Terminus Token` | #96.1 The Last Hero's Static Lullaby (a Terminus token), under #96 Hero's Journey's chain |
| #180.1 | Stabby Minion | `#Token` | #180 Minion Miner, and every "random Minion" (#181 to #185, #192) |
| #180.2 | Shooty Minion | `#Token` | as #180.1 |
| #180.3 | Big Minion | `#Token` | as #180.1 |
| #180.4 | Minion Captain | `#Token` | as #180.1 |

Two tokens the list names but never writes out are ours to design, a reading the owner ratified (VG4), numbered
under their maker: **#191.1 Rupture Cascade** and **#191.2 Halcyon Missiles** (#191 Vain Crystal's Activate casts
them). #220 The Forgotten's "Echoes of the Forgotten" is Core #40, a Field Spell its Death summons.

Every sub-numbered entry is a token, with `"token": true`, `"rarity": "Token"`, the `Token` tag and its printed rarity
as `printedRarity`: #192.1 Vain Golem and #192.2 Glory Golem print Legendary with no Token, and are read as tokens.
#82 DC Glitch prints "Token" but no card makes it: a collectible Legendary card (v5).

**Types.** Read where the type line disagrees with the text, each a reading the owner ratified (VG4): **#131 Brazen Billy**, **#185
Armory** and **#215.6 Hrimthurr** print Spell with a Unit's stats and are **Units**; **#190 Deal with the Devil** prints
Unit with no stats and casts itself when discarded, a **Spell**; **#195 Black Hands** is a **Field Trap**, the existing
type (§2.2), and **#215.7 Fimbulwinter**, **#151.1 Goo Puddle**, **#97.2 build-a-companion** Field Spells.

**Tags.** v5's: **Item** and its kinds **Defense-Item**, **Power-Item**, **Crystal-Item**, **Utility-Item**,
**Consumable-Item**, and **Heroic**. New in the complete list, added by part 1 (the engine's `Tag`, the catalog test's
`ALLOWED_TAGS`, the census's tag counts): **Disciple** (every "Disciple of X", including #107 Professor's Pet, #178 Manor
Attendant and #179 Miho Main, which print the text but not the tag), **Minion** ("Minions all innately have the minion
tag": #180.1 to #180.4), **Trace** (#155 to #159) and **Roll-Lock** (#163 to #167). The list spells the consumable tag two
ways, `Item-Consumable` on #92 and #93 and `Consumable-Item` elsewhere: one tag, **Consumable-Item**. "Jelly-Bean" is the
existing **Jelly Bean** (R1837000). Quest, Quickdraw, Fruit, KY, Golem, Losecon, Call to Chaos, Terminus, Human,
Acclaimed and CN exist. A tag needs no migration since #5435 (R5435000).

**Names.** Plain misspellings are corrected in the catalog: v5's (#12 Atlas **Pauldron**, #26 Tyrant's **Monocle**,
"Firststrike", "Start of Turm", "Indestructibl"), and the complete list's "Indestructable" (Indestructible), "Sipport"
(Support), "Most be played" (Must), "Shwarma Law" (S+ #61.1 **Shawarma Law**), "Swear loyalties" (S #163 **Swear
Loyalities**, the catalog's spelling). Every other name stands as printed, lower case included (#97.1 **MOUSE**, #97.2
**build-a-companion**), "Eve of Harvest" (v5's names-only list had "Eye of Harvest"), and "Jacobi Trash Plebian".

**Every entry**, its id, and what the catalog holds of it (the cost "A embiggen +B" is an Embiggen card's, "X" a cost
the card sets):
| # | Id | Name | Type | Cost | Rarity | Tags | Token |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | `vainglorious-001` | Cataclysm Black | Spell | 2 | Epic | — |  |
| 2 | `vainglorious-002` | Evil Engine | Spell | 2 | Common | — |  |
| 3 | `vainglorious-003` | 3-Mans Truther | Unit | 3 | Common | — |  |
| 4 | `vainglorious-004` | Mobile Losers | Spell | 4 | Legendary | CN |  |
| 4.1 | `vainglorious-004-1` | Top Mobile Loser | Unit | 1 | Legendary | CN | yes |
| 4.2 | `vainglorious-004-2` | Jungle Mobile Loser | Unit | 1 | Legendary | CN | yes |
| 4.3 | `vainglorious-004-3` | Mid Mobile Loser | Unit | 1 | Legendary | CN | yes |
| 4.4 | `vainglorious-004-4` | Support Mobile Loser | Unit | 1 | Legendary | CN | yes |
| 4.5 | `vainglorious-004-5` | Bot Mobile Loser | Unit | 1 | Legendary | CN | yes |
| 5 | `vainglorious-005` | Oakheart | Field Spell | 1 | Common | Item, Defense-Item |  |
| 6 | `vainglorious-006` | Reflex Block | Trap | 1 | Common | Item, Defense-Item |  |
| 7 | `vainglorious-007` | Metal Jacket | Field Spell | 3 | Rare | Item, Defense-Item |  |
| 8 | `vainglorious-008` | Aegis | Field Spell | 4 | Epic | Item, Defense-Item |  |
| 9 | `vainglorious-009` | Slumbering Husk | Field Spell | 3 | Rare | Item, Defense-Item |  |
| 10 | `vainglorious-010` | Lifespring | Field Spell | 2 | Rare | Item, Defense-Item |  |
| 11 | `vainglorious-011` | Fountain of Renewal | Field Spell | 4 | Epic | Item, Defense-Item |  |
| 12 | `vainglorious-012` | Atlas Pauldron | Field Spell | 2 | Rare | Item, Defense-Item |  |
| 13 | `vainglorious-013` | Ishtar | Unit | 3 | Epic | — |  |
| 13.1 | `vainglorious-013-1` | Living Blade | Unit | 1 | Epic | — | yes |
| 14 | `vainglorious-014` | Teleport Beans | Spell | 2 | Rare | Item, Utility-Item, Jelly Bean |  |
| 15 | `vainglorious-015` | Sprint Boots | Field Spell | 0 | Common | Item, Utility-Item |  |
| 16 | `vainglorious-016` | Lance | Unit | 3 | Epic | Human |  |
| 17 | `vainglorious-017` | Krul | Unit | 2 | Epic | — |  |
| 18 | `vainglorious-018` | Celeste | Unit | 1 | Legendary | Human |  |
| 18.1 | `vainglorious-018-1` | Fallen Star | Unit | 1 | Legendary | — | yes |
| 19 | `vainglorious-019` | Minion's Foot | Field Spell | 0 | Common | Item, Power-Item |  |
| 20 | `vainglorious-020` | Book of Eulogies | Field Spell | 1 | Common | Item, Power-Item |  |
| 21 | `vainglorious-021` | Blazing Salvo | Field Spell | 2 | Rare | Item, Power-Item |  |
| 22 | `vainglorious-022` | Sorrow Blade | Field Spell | 4 | Epic | Item, Power-Item |  |
| 23 | `vainglorious-023` | Bonesaw | Field Spell | 4 | Epic | Item, Power-Item |  |
| 24 | `vainglorious-024` | Breaking Point | Field Spell | 3 | Rare | Item, Power-Item |  |
| 25 | `vainglorious-025` | Tornado Trigger | Field Spell | 4 | Rare | Item, Power-Item |  |
| 26 | `vainglorious-026` | Tyrant's Monocle | Field Spell | 3 | Rare | Item, Power-Item |  |
| 27 | `vainglorious-027` | Lucky Strike | Field Spell | 1 | Common | Item, Power-Item |  |
| 28 | `vainglorious-028` | Tension Bow | Field Spell | 3 | Rare | Item, Power-Item |  |
| 29 | `vainglorious-029` | Serpent Mask | Field Spell | 2 | Rare | Item, Power-Item |  |
| 30 | `vainglorious-030` | Thieves Gloves | Field Spell | 3 | Rare | — |  |
| 31 | `vainglorious-031` | VG Flare | Spell | 1 | Common | Item, Consumable-Item |  |
| 32 | `vainglorious-032` | Halcyon Potion | Spell | 1 | Common | Item, Consumable-Item |  |
| 33 | `vainglorious-033` | Glaive | Unit | 4 | Epic | Felinor |  |
| 34 | `vainglorious-034` | Taka | Unit | 2 | Rare | — |  |
| 35 | `vainglorious-035` | Grumpjaw | Unit | 4 | Legendary | — |  |
| 36 | `vainglorious-036` | Tanyay | Unit | 3 | Legendary | Human, Acclaimed |  |
| 37 | `vainglorious-037` | Ardan | Unit | 3 | Epic | Human |  |
| 38 | `vainglorious-038` | Miho | Unit | 4 | Mythic | Heroic, Acclaimed |  |
| 39 | `vainglorious-039` | Coldlight Joracle | Unit | 2 | Rare | — |  |
| 40 | `vainglorious-040` | Alpha | Unit | 2 | Legendary | — |  |
| 41 | `vainglorious-041` | Flare Gun | Field Spell | 3 | Rare | Item, Utility-Item |  |
| 42 | `vainglorious-042` | Storm Crown | Field Spell | 4 | Rare | Item, Utility-Item |  |
| 43 | `vainglorious-043` | Shiversteel | Field Spell | 3 | Rare | Item, Utility-Item |  |
| 44 | `vainglorious-044` | Catherine | Unit | 4 | Legendary | Heroic |  |
| 45 | `vainglorious-045` | Twilight Drake | Unit | 2 | Rare | — |  |
| 46 | `vainglorious-046` | Midnight Drake | Unit | 2 | Rare | — |  |
| 47 | `vainglorious-047` | Sunrise Drake | Unit | 2 | Rare | — |  |
| 48 | `vainglorious-048` | Midday Drake | Unit | 2 | Rare | — |  |
| 49 | `vainglorious-049` | Drake Breeder | Unit | 2 | Rare | Human |  |
| 50 | `vainglorious-050` | Conjure Drakes | Spell | 1 | Rare | — |  |
| 51 | `vainglorious-051` | GIGA Drake | Unit | 4 | Rare | — |  |
| 52 | `vainglorious-052` | Koshka | Unit | 1 | Epic | Felinor |  |
| 53 | `vainglorious-053` | Crystal Bit | Field Spell | 1 | Common | Item, Crystal-Item |  |
| 54 | `vainglorious-054` | Viola | Unit | 4 | Legendary | Human, Heroic |  |
| 54.1 | `vainglorious-054-1` | Harmony Note | Spell | 1 | Legendary | — | yes |
| 54.2 | `vainglorious-054-2` | Discord Note | Spell | 1 | Legendary | — | yes |
| 55 | `vainglorious-055` | Shatterglass | Field Spell | 4 | Epic | Item, Crystal-Item |  |
| 56 | `vainglorious-056` | Healing Flask | Field Spell | 2 | Common | Item, Consumable-Item |  |
| 57 | `vainglorious-057` | Eclipse Prism | Field Spell | 2 | Rare | Item, Crystal-Item |  |
| 58 | `vainglorious-058` | Heavy Prism | Field Spell | 3 | Rare | Item, Crystal-Item |  |
| 59 | `vainglorious-059` | Frostburn | Field Spell | 3 | Epic | Item, Crystal-Item |  |
| 60 | `vainglorious-060` | Broken Myth | Field Spell | 4 | Epic | Item, Crystal-Item |  |
| 61 | `vainglorious-061` | Churnwalker | Unit | 4 | Legendary | — |  |
| 62 | `vainglorious-062` | Alternating Current | Field Spell | 2 | Epic | Item, Crystal-Item |  |
| 62.1 | `vainglorious-062-1` | Second Jolt | Spell | X | Epic | — | yes |
| 63 | `vainglorious-063` | Kestrel | Unit | 2 | Epic | — |  |
| 64 | `vainglorious-064` | Void Battery | Field Spell | 2 | Common | Item, Crystal-Item |  |
| 65 | `vainglorious-065` | Clockwork | Field Spell | 4 | Epic | Item, Crystal-Item |  |
| 66 | `vainglorious-066` | Baron | Unit | 1 | Rare | Human |  |
| 67 | `vainglorious-067` | Vox | Unit | 2 | Rare | Human |  |
| 68 | `vainglorious-068` | Angry Alex | Unit | 1 | Common | Human |  |
| 69 | `vainglorious-069` | Yates | Unit | 4 | Mythic | Heroic, Acclaimed |  |
| 70 | `vainglorious-070` | Windmill | Field Spell | 2 | Common | — |  |
| 71 | `vainglorious-071` | Mr. Wide | Unit | 2 | Common | Human |  |
| 72 | `vainglorious-072` | Ringo | Unit | 3 embiggen +1 | Common | Human |  |
| 73 | `vainglorious-073` | Baptiste | Unit | 2 | Common | Human |  |
| 74 | `vainglorious-074` | Unstable Potion | Spell | 1 | Common | Potion |  |
| 75 | `vainglorious-075` | Stable Potion | Spell | 1 | Common | Potion |  |
| 76 | `vainglorious-076` | Potion Launcher | Unit | 3 | Epic | — |  |
| 77 | `vainglorious-077` | Potion of Madness | Spell | 1 | Common | Potion |  |
| 78 | `vainglorious-078` | Otherworldly Potions | Spell | 2 | Epic | Otherworldly |  |
| 78.1 | `vainglorious-078-1` | Blastcrystal Potion | Spell | 1 | Epic | Other-Origins | yes |
| 78.2 | `vainglorious-078-2` | Volcanic Potion | Spell | 0 | Epic | Other-Origins | yes |
| 78.3 | `vainglorious-078-3` | Greater Healing Potion | Spell | 1 | Epic | Other-Origins | yes |
| 79 | `vainglorious-079` | Arch Astrologist | Unit | 1 | Epic | Human, Catalyst |  |
| 79.1 | `vainglorious-079-1` | Arch Astrologist Prime | Unit | 1 embiggen +3 | Epic | Human, Prime | yes |
| 80 | `vainglorious-080` | Yile, Mechanical Anomaly | Unit | 2 | Mythic | Human, Acclaimed, Catalyst |  |
| 80.1 | `vainglorious-080-1` | Yile, Mechanical Anomaly Prime | Unit | 2 | Mythic | Human, Acclaimed, Prime | yes |
| 80.2 | `vainglorious-080-2` | Yile, Mechanical Anomaly Prime Prime | Unit | 2 | Mythic | Human, Acclaimed, Prime | yes |
| 80.3 | `vainglorious-080-3` | Mechanic Break mk1 | Spell | 0 | Mythic | — | yes |
| 80.4 | `vainglorious-080-4` | Mechanic Break mk2 | Spell | 2 | Mythic | — | yes |
| 80.5 | `vainglorious-080-5` | Mechanic Break mk3 | Spell | 4 | Mythic | — | yes |
| 80.6 | `vainglorious-080-6` | Fusatron-3000 | Unit | 10 | Mythic | — | yes |
| 81 | `vainglorious-081` | The Mimicked Otherworld | Spell | 2 | Mythic | Otherworldly |  |
| 81.1 | `vainglorious-081-1` | Mimicked Frost Lich | Field Spell | 3 | Mythic | Other-Origins | yes |
| 81.2 | `vainglorious-081-2` | Mimicked Elemental | Unit | 1 | Mythic | Other-Origins | yes |
| 81.3 | `vainglorious-081-3` | Mimicked Shadowreaper | Field Spell | 3 | Mythic | Other-Origins | yes |
| 81.4 | `vainglorious-081-4` | Mimicked The Hollow | Field Spell | 3 | Mythic | Other-Origins | yes |
| 81.5 | `vainglorious-081-5` | Mimicked Bloodreaver | Field Spell | 3 | Mythic | Other-Origins | yes |
| 82 | `vainglorious-082` | DC Glitch | Spell | 1 embiggen +3 | Legendary | — |  |
| 83 | `vainglorious-083` | Make-a-Wish Felinor | Unit | 1 | Common | Felinor |  |
| 84 | `vainglorious-084` | SAW | Unit | 3 | Rare | Human |  |
| 85 | `vainglorious-085` | TmackTrogg | Unit | 1 | Common | — |  |
| 86 | `vainglorious-086` | TmackTroggasaur | Unit | 2 | Rare | — |  |
| 87 | `vainglorious-087` | Big Grab Bag | Spell | 2 | Common | — |  |
| 87.1 | `vainglorious-087-1` | Reforger | Spell | 0 | Common | — | yes |
| 88 | `vainglorious-088` | Small Grab Bag | Spell | 1 | Common | — |  |
| 89 | `vainglorious-089` | Eternal Forge | Field Spell | 1 | Common | — |  |
| 90 | `vainglorious-090` | Armed and Dangerous | Spell | 4 | Epic | — |  |
| 91 | `vainglorious-091` | Coronation | Spell | 1 | Mythic | Quickdraw |  |
| 92 | `vainglorious-092` | Weapon Infusion | Field Spell | 1 | Common | Item, Consumable-Item |  |
| 93 | `vainglorious-093` | Crystal Infusion | Field Spell | 1 | Common | Item, Consumable-Item |  |
| 94 | `vainglorious-094` | Phinn | Unit | 4 | Rare | — |  |
| 95 | `vainglorious-095` | Craft an Item | Spell | 0 | Mythic | — |  |
| 96 | `vainglorious-096` | Hero's Journey | Field Spell | 2 | Mythic | Quickdraw, Quest |  |
| 96.1 | `vainglorious-096-1` | The Last Hero | Unit | 4 | Mythic | Heroic | yes |
| 96.2 | `vainglorious-096-2` | Heir of the Last Light | Unit | 4 | Mythic | Heroic, Disciple, Terminus | yes |
| 97 | `vainglorious-097` | Deathstalker Dario | Unit | 2 | Legendary | Disciple |  |
| 97.1 | `vainglorious-097-1` | MOUSE | Unit | 1 | Legendary | — | yes |
| 97.2 | `vainglorious-097-2` | build-a-companion | Field Spell | 2 | Legendary | — | yes |
| 98 | `vainglorious-098` | ICE | Spell | 5 | Legendary | — |  |
| 99 | `vainglorious-099` | Glory | Spell | 2 | Common | — |  |
| 100 | `vainglorious-100` | Street Magician | Unit | 1 | Common | Human |  |
| 101 | `vainglorious-101` | VG Item Shop | Spell | 1 | Legendary | — |  |
| 102 | `vainglorious-102` | Jamazon Jrime | Spell | 4 | Legendary | — |  |
| 103 | `vainglorious-103` | Crystal Hoarder | Unit | 1 | Common | — |  |
| 104 | `vainglorious-104` | Spell Casting Initiate | Unit | 3 | Epic | Human |  |
| 105 | `vainglorious-105` | High Rolling Initiate | Unit | 3 | Epic | Human |  |
| 106 | `vainglorious-106` | Lyra | Unit | 3 | Legendary | Heroic |  |
| 107 | `vainglorious-107` | Professor's Pet | Unit | 2 | Epic | Human, Disciple |  |
| 108 | `vainglorious-108` | War Treads | Field Spell | 3 | Epic | Item, Utility-Item |  |
| 109 | `vainglorious-109` | Super Evil GIGAcorp | Unit | 8 | Legendary | — |  |
| 110 | `vainglorious-110` | Baron's Power Play | Spell | 3 | Common | — |  |
| 111 | `vainglorious-111` | Jacobi Trash Plebian | Unit | 4 | Rare | Human |  |
| 112 | `vainglorious-112` | Level Juice | Spell | 1 | Common | Item, Consumable-Item, Jelly Bean |  |
| 113 | `vainglorious-113` | Pound Packer | Unit | 2 | Common | Human |  |
| 114 | `vainglorious-114` | Scout Trap | Trap | 1 | Common | Item, Consumable-Item |  |
| 115 | `vainglorious-115` | Scout Mine | Trap | 1 | Common | Item, Consumable-Item |  |
| 116 | `vainglorious-116` | Contraption | Field Spell | 4 | Epic | Item, Utility-Item |  |
| 117 | `vainglorious-117` | Aftershock | Field Spell | 4 | Epic | Item, Crystal-Item |  |
| 118 | `vainglorious-118` | Eve of Harvest | Field Spell | 2 | Rare | Item, Crystal-Item |  |
| 119 | `vainglorious-119` | Soulfire | Spell | 1 | Rare | — |  |
| 120 | `vainglorious-120` | Rivershop | Field Spell | 1 | Legendary | Quickdraw |  |
| 121 | `vainglorious-121` | Cull | Field Spell | 1 | Rare | Quest |  |
| 122 | `vainglorious-122` | Questing Adventurer | Unit | 1 | Epic | Quickdraw, Human |  |
| 123 | `vainglorious-123` | Commander of the Guard | Unit | 3 | Epic | Human, Disciple |  |
| 124 | `vainglorious-124` | Songbird | Unit | 1 | Epic | Human, Disciple |  |
| 125 | `vainglorious-125` | Blackfeather | Unit | 3 | Epic | Human |  |
| 126 | `vainglorious-126` | Entrench | Field Spell | 4 | Epic | — |  |
| 127 | `vainglorious-127` | Silvernail | Unit | 4 | Epic | Human |  |
| 128 | `vainglorious-128` | Ultimate Bravery | Spell | 4 | Epic | — |  |
| 129 | `vainglorious-129` | 5v5 ARAM | Spell | 6 | Rare | — |  |
| 130 | `vainglorious-130` | 3v3 ARAM | Spell | 4 | Rare | — |  |
| 131 | `vainglorious-131` | Brazen Billy | Unit | 2 | Common | Human |  |
| 132 | `vainglorious-132` | Turret | Unit | 3 | Common | — |  |
| 133 | `vainglorious-133` | Disenchant Button | Spell | 1 | Legendary | Human |  |
| 134 | `vainglorious-134` | Travel Boots | Field Spell | 1 | Common | Item, Utility-Item |  |
| 135 | `vainglorious-135` | Journey Boots | Field Spell | 2 | Rare | Item, Utility-Item |  |
| 136 | `vainglorious-136` | Shoe Seller | Unit | 1 | Common | Human |  |
| 137 | `vainglorious-137` | Small Shopper | Unit | 1 | Common | Human |  |
| 138 | `vainglorious-138` | Big Haul | Spell | 0 | Common | — |  |
| 139 | `vainglorious-139` | Consumable Subscription | Spell | 3 | Epic | — |  |
| 140 | `vainglorious-140` | Scrappy Inventor | Unit | 2 | Rare | Human |  |
| 141 | `vainglorious-141` | Gold Treant | Unit | 1 | Rare | — |  |
| 142 | `vainglorious-142` | Healing Treant | Unit | 1 | Rare | — |  |
| 143 | `vainglorious-143` | Crystal Treant | Unit | 1 | Rare | — |  |
| 144 | `vainglorious-144` | Weapon Treant | Unit | 1 | Rare | — |  |
| 145 | `vainglorious-145` | Book of Treants | Spell | 1 | Epic | — |  |
| 146 | `vainglorious-146` | Living Forest | Spell | 1 | Epic | — |  |
| 147 | `vainglorious-147` | Treant Summoning | Spell | 3 | Epic | — |  |
| 148 | `vainglorious-148` | Gold Miner | Unit | 4 | Epic | — |  |
| 149 | `vainglorious-149` | The Kraken | Unit | 4 | Epic | — |  |
| 150 | `vainglorious-150` | Munion Seed | Field Spell | 1 | Common | — |  |
| 151 | `vainglorious-151` | Skaarf | Unit | 2 | Rare | — |  |
| 151.1 | `vainglorious-151-1` | Goo Puddle | Field Spell | 1 | Rare | — | yes |
| 152 | `vainglorious-152` | Lorelai | Unit | 3 | Rare | — |  |
| 153 | `vainglorious-153` | Rona | Unit | 3 | Rare | Human |  |
| 153.1 | `vainglorious-153-1` | Ruptured Ground | Unit | 1 | Rare | — | yes |
| 154 | `vainglorious-154` | Petal | Unit | 2 | Rare | — |  |
| 155 | `vainglorious-155` | Common Trace | Spell | X | Common | Trace |  |
| 156 | `vainglorious-156` | Rare Trace | Spell | X | Rare | Trace |  |
| 157 | `vainglorious-157` | Epic Trace | Spell | X | Epic | Trace |  |
| 158 | `vainglorious-158` | Legendary Trace | Spell | X | Legendary | Trace |  |
| 159 | `vainglorious-159` | Mythic Trace | Spell | X | Mythic | Trace |  |
| 160 | `vainglorious-160` | Pair of Traces | Spell | 1 | Rare | — |  |
| 161 | `vainglorious-161` | Ocean Tracenami | Unit | 3 | Rare | Human |  |
| 162 | `vainglorious-162` | Joule | Unit | 4 | Legendary | Human |  |
| 163 | `vainglorious-163` | Roll Lock: Top | Spell | 3 | Rare | Roll-Lock |  |
| 164 | `vainglorious-164` | Roll Lock: Jungle | Spell | 3 | Rare | Roll-Lock |  |
| 165 | `vainglorious-165` | Roll Lock: Mid | Spell | 3 | Rare | Roll-Lock |  |
| 166 | `vainglorious-166` | Roll Lock: Support | Spell | 3 | Rare | Roll-Lock |  |
| 167 | `vainglorious-167` | Roll Lock: Bot | Spell | 3 | Rare | Roll-Lock |  |
| 168 | `vainglorious-168` | Roll Queue Enabled | Spell | 8 | Rare | — |  |
| 169 | `vainglorious-169` | Meta Plays | Spell | 4 | Epic | — |  |
| 170 | `vainglorious-170` | Gachaholics Anonymous | Field Spell | 2 | Epic | — |  |
| 171 | `vainglorious-171` | Swear Roll | Spell | 0 | Rare | — |  |
| 172 | `vainglorious-172` | Crystal Miner | Unit | 2 | Rare | — |  |
| 173 | `vainglorious-173` | One Trick | Spell | 2 | Epic | — |  |
| 174 | `vainglorious-174` | Two Trick | Spell | 3 | Epic | — |  |
| 176 | `vainglorious-176` | Release a Beast | Spell | 2 | Rare | — |  |
| 177 | `vainglorious-177` | Malene | Unit | 4 | Legendary | Heroic |  |
| 178 | `vainglorious-178` | Manor Attendant | Unit | 1 | Epic | Human, Disciple |  |
| 179 | `vainglorious-179` | Miho Main | Unit | 2 | Legendary | Human, Acclaimed, Disciple |  |
| 180 | `vainglorious-180` | Minion Miner | Unit | 4 | Rare | — |  |
| 180.1 | `vainglorious-180-1` | Stabby Minion | Unit | 1 | Common | Minion | yes |
| 180.2 | `vainglorious-180-2` | Shooty Minion | Unit | 1 | Common | Minion | yes |
| 180.3 | `vainglorious-180-3` | Big Minion | Unit | 2 | Common | Minion | yes |
| 180.4 | `vainglorious-180-4` | Minion Captain | Unit | 3 | Rare | Minion | yes |
| 181 | `vainglorious-181` | Minion Trickle | Spell | 2 | Rare | — |  |
| 182 | `vainglorious-182` | Minion Wave | Spell | 4 | Rare | — |  |
| 183 | `vainglorious-183` | Minion Cave | Field Spell | 3 | Rare | — |  |
| 184 | `vainglorious-184` | Minion Tower | Spell | 2 | Rare | — |  |
| 185 | `vainglorious-185` | Armory | Unit | 2 | Epic | — |  |
| 186 | `vainglorious-186` | Armory Buildout | Spell | 4 | Epic | — |  |
| 187 | `vainglorious-187` | Halcyon Fold | Spell | 12 | Epic | — |  |
| 188 | `vainglorious-188` | Ghostwing | Unit | 2 | Epic | — |  |
| 189 | `vainglorious-189` | Blackclaw | Unit | 4 | Epic | — |  |
| 190 | `vainglorious-190` | Deal with the Devil | Spell | 0 | Mythic | Quickdraw |  |
| 191 | `vainglorious-191` | Vain Crystal | Unit | 4 | Legendary | Losecon |  |
| 191.1 | `vainglorious-191-1` | Rupture Cascade | Spell | 2 | Legendary | — | yes |
| 191.2 | `vainglorious-191-2` | Halcyon Missiles | Spell | 2 | Legendary | — | yes |
| 192 | `vainglorious-192` | Call to Chaos (Vain Edition) | Spell | 4 | Legendary | — |  |
| 192.1 | `vainglorious-192-1` | Vain Golem | Unit | 4 | Legendary | Golem | yes |
| 192.2 | `vainglorious-192-2` | Glory Golem | Unit | 4 | Legendary | Golem | yes |
| 193 | `vainglorious-193` | Call to Chaos (Glorious Edition) | Spell | 4 | Legendary | — |  |
| 194 | `vainglorious-194` | Diamond Hands | Field Spell | 3 | Rare | — |  |
| 195 | `vainglorious-195` | Black Hands | Field Trap | 2 | Rare | — |  |
| 196 | `vainglorious-196` | Certified Throwcon | Field Spell | 4 | Legendary | — |  |
| 197 | `vainglorious-197` | Tempo Discard | Field Spell | 1 | Rare | — |  |
| 198 | `vainglorious-198` | Stinky Coder | Unit | 1 | Common | Human |  |
| 199 | `vainglorious-199` | A Dance with Fate | Field Spell | 1 | Epic | Quest |  |
| 200 | `vainglorious-200` | In Pursuit of Arcane Dust | Field Spell | 1 | Epic | Quest |  |
| 201 | `vainglorious-201` | Learning to Spell | Field Spell | 2 | Epic | — |  |
| 202 | `vainglorious-202` | Paper Weights | Field Spell | 2 | Epic | — |  |
| 203 | `vainglorious-203` | Snom Bunny Water | Spell | 3 | Rare | — |  |
| 204 | `vainglorious-204` | Fireball | Spell | 2 | Common | — |  |
| 205 | `vainglorious-205` | Pyro Blast | Spell | 3 | Rare | — |  |
| 206 | `vainglorious-206` | Crackle | Spell | 1 | Common | — |  |
| 207 | `vainglorious-207` | Lightning Bolt | Spell | 0 | Common | — |  |
| 208 | `vainglorious-208` | Rolling Fireball | Spell | 2 | Rare | — |  |
| 209 | `vainglorious-209` | Skill Based Match Making | Field Spell | 1 | Legendary | — |  |
| 210 | `vainglorious-210` | Unit Mastery | Field Spell | 1 | Legendary | — |  |
| 211 | `vainglorious-211` | Unbalanced 5-Stack | Field Spell | 1 | Legendary | — |  |
| 212 | `vainglorious-212` | Boosting Session | Field Spell | 1 | Legendary | — |  |
| 213 | `vainglorious-213` | Ranked Lobby | Field Spell | 3 | Mythic | — |  |
| 214 | `vainglorious-214` | Capacitor Plate | Field Spell | 2 | Rare | Item, Defense-Item |  |
| 215 | `vainglorious-215` | Frozen Through Time | Field Spell | 1 | Legendary | Quickdraw, Quest |  |
| 215.1 | `vainglorious-215-1` | The First Winter | Spell | 2 | Legendary | — | yes |
| 215.2 | `vainglorious-215-2` | The Second Winter | Spell | 4 | Legendary | — | yes |
| 215.3 | `vainglorious-215-3` | The Third Winter | Spell | 2 | Legendary | — | yes |
| 215.4 | `vainglorious-215-4` | Coldsnap | Spell | 2 | Legendary | — | yes |
| 215.5 | `vainglorious-215-5` | Permafrost | Spell | 10 | Legendary | — | yes |
| 215.6 | `vainglorious-215-6` | Hrimthurr | Unit | 2 | Legendary | — | yes |
| 215.7 | `vainglorious-215-7` | Fimbulwinter | Field Spell | 2 | Legendary | — | yes |
| 216 | `vainglorious-216` | Superscout 2000 | Field Spell | 3 | Epic | Item, Utility-Item |  |
| 217 | `vainglorious-217` | KY's Archive | Spell | 1 | Rare | KY |  |
| 218 | `vainglorious-218` | Weighted Trace | Spell | 2 | Epic | — |  |
| 219 | `vainglorious-219` | Sovereigns Rise | Spell | 16 | Epic | — |  |
| 220 | `vainglorious-220` | The Forgotten | Unit | 3 | Epic | — |  |

## VG2. Readings

Each is the build's reading, written as a ruling note by the part that builds it. Hearthstone semantics fill
anything not listed (CLAUDE.md rule 3).

### Mechanics

- **Crit X** (E1). A numbered keyword, more is better; every source's entries add (printed, granted, auras:
  Lucky Strike's Crit 10 and Tyrant's Monocle's Crit 20 make Crit 30), and a Buff or a Nerf tunes it as any
  numbered keyword. **What rolls:** every damage instance (§4.4) whose source card reads Crit above 0 through
  the layers as the hit is dealt: a Unit's strike, attacking or striking back, a Cleave splash (its own hit),
  a Spell's hits, a Field Spell's, a Trap's, an Activate's. **What does not:** a hit with no source (fatigue),
  a Burn or Toxic tick, lose health (no damage), and a hit's own continuations (Trample's excess, a chain's
  echo or share, a redirect), which carry the first hit's result instead of rolling again. **When:** §4.4's
  step 0, after Spell Damage raises the hit and every "no instance" check (immune targets) and before Divine
  Shield; a shielded hit still rolls. **What:** the hit's amount is doubled and it has Pierce (step 2
  skipped); its `damage` event carries `crit: true`, which the client shows as a "!" after the number. Any
  "+N damage" rider on the hit is added before the doubling (#28's Radiant face: x2 + 2).
- **Bad Luck Protection** (E1). The roller keeps `crit_spent`, what its misses have taken off the bottom
  number. A roll's chance is X / (100 − spent); at X ≥ 100 − spent it crits without a draw. A miss adds X to
  spent, a crit sets it back to 0. The count is the card's own, reset when it leaves the field (R78: a
  returned card is a new one); a Spell starts each cast at 0. When X changes between rolls, the next roll
  reads the new X against the same spent.
- **Lucky and Crit** (E1). A crit roll is luck-based: the roller's net luck (Lucky − Unlucky, `lucky_on`)
  rolls that many extra times and keeps any crit (below 0: keeps any miss), so the chance is
  1 − (1 − p)^(X+1). A roll whose every draw misses is one miss. No draw is taken at Crit 0 or on a sure crit,
  so no game without Crit replays differently.
- **A sure crit** (E1, #28). A hit may be told to crit (`DamageFlags.crit`): it crits without a roll and
  leaves the roller's count alone.
- **Cast on Discard** (E2). Cast on draw's twin: a card with it that is discarded from a hand, by any discard
  (random, chosen, a whole hand, Temporary's end-of-turn discard, a discard paid as a cost), is cast from the
  graveyard it reached once the discarding effect has resolved, as a Cast (§6.3): it costs nothing, is no
  play, and no count of plays takes it (R2179002's rule for cast on draw). A Unit is cast into its
  controller's leftmost open unit zone, its Cry running as a cast-on-draw Unit's does, and with none open it
  stays in the graveyard uncast (R459's rule). A card that has left the graveyard by then is not cast. Each
  discard is its own cast, in the order the cards were discarded. A cap per action
  (`CAST_ON_DISCARD_ACTION_CAP`, as R2067000's for cast on draw) bounds loops. A unit token that ceases to
  exist on discard (R11) is not cast.
- **Heroic** (E3, R5865020). A Heroic card has a list of three or four **Heroic options**, extra effects its
  own text adds to, declared as one mode declaration (R81, Choose one's) holding the options and then
  `MIGHTY`. Its Mighty price is its Embiggen price (§2.3): it prints "A embiggen B" and labels its Mighty
  version "Mighty (+N): …" as an embiggen card labels its Embiggened one. Played at the normal price its
  player declares one option: its text runs, then that option. Played Mighty, the declaration offers `MIGHTY`
  alone, and its text runs, then every option in the order printed. Mighty is being Embiggened, so
  Mountaintop Garden's stamp (R5109000) plays a Heroic card Mighty at its normal price, as it does any
  embiggen card. A premium other than mana (Overload, a card given to the opponent) is the Mighty version's
  own text, paid as it resolves, at a dearer price equal to the normal one; a Tribute (#44) or whole-hand (#54)
  premium is a Mighty term paid at §10.5 step 2 (R5865400). A Mighty may instead open in hand, after Unlucky
  outcomes (#38, R5865402) or a play spelling its letters (#69, R5865401), at the normal price; the options a
  card resolved with are kept as its own text, each cued by its key (R5865403). A cast is never Mighty: one option, its caster's pick, or at random for a random
  cast (R452).

- **Activate Attack** (v5, Engine A). An Activate whose use stands in for one of the Unit's attacks: it is
  offered only while the Unit could declare an attack (exerted, sick, Frozen or Can't attack bar it, as they
  bar an attack), and using it spends one attack as declaring one would (Windfury, "attacks N times" and
  every "may attack again" count it). It is not an attack: no attack trigger fires, no defender strikes back
  and Taunt does not bind its targets. It is no Activate of the once-a-turn kind (R384): its uses are its
  attacks.
- **Items.** A tag family, no rule: "random Item" draws from every non-token Item of the pool's sets (R380),
  of any type; "summon a random Item" (#90) and "replace with a random Item" (#30) draw from the Items that
  stand in a backrow (Field Spells and Traps), a Trap face-down.

- **Disciple** (E5, part 3). A Unit tagged Disciple prints "Disciple of X: A. If X is already Mighty, B instead",
  read as its **Cry**: it runs B when its controller's Heroic X is Mighty, else A. "X is Mighty" holds for a copy of X
  its controller has **in hand or on the field** that is Mighty (E3's Mighty terms met, or played Mighty) ("Mighty
  counts as Mighty in hand OR on the field"). "Add X to your hand" **takes** a copy of X from its controller's deck,
  else from their graveyard, the first found in that order, and only **makes** one when neither holds X ("so if its in
  your deck or GY you pull from that instead of generating it"); a Radiant face's "Add a Radiant X" takes one and makes
  it Radiant. The pairs: #38 Miho and #179 Miho Main, #44 Catherine and #123 Commander of the Guard, #54 Viola and #124
  Songbird, #69 Yates and #97 Deathstalker Dario, #106 Lyra and #107 Professor's Pet, #177 Malene and #178 Manor
  Attendant, #96.1 The Last Hero and #96.2 Heir of the Last Light. #178 Manor Attendant's "If Malene is already in your
  Graveyard" reads the graveyard, not Mighty, as printed.
- **Once Per Game** (E6, part 3). A printed line: the card's effect happens once a game for its controller, counted by
  definition, so a copy, a Radiant one or a card that returns is refused once one has resolved (Hearthstone's
  "once per game"). A card whose play is refused this way cannot be played; one cast is cast for nothing. The list asks
  it "retroactively", so part 3 gives the line to the shipped cards whose effect is already once a game, in a balance
  fragment of their own.
- **Disenchant** (E7, part 3). A player action, in its controller's main phase: drag a hand card that has Disenchant to
  its own graveyard, for its Disenchant effect; the card stays there (it is no discard, so Cast on Discard does not
  cast it, and no play). A card's "When Disenchanted:" or "Disenchant:" line is the effect; a card that only has the
  keyword (#119 Soulfire, #177 Malene's Radiant face) has none but the move, which feeds Flashback and graveyard counts.
  "Your cards have Disenchant" (#133) and "can be Disenchanted" (#200) grant it. The AI offers it as a legal move.
- **The Mighty look** (E8). A card that is Mighty in hand or on the field is drawn yellow (its frame), as the list asks;
  a unique effect or art per card is the look-and-sound part's.
- **More Mighty terms** (E9, part 3, beside R5865400 to R5865403): **#106 Lyra** is Mighty once its controller has cast 3
  Books this game (Radiant 1), counted from the game's start whether or not Lyra was in hand then (a "this game" count);
  **#177 Malene** is Mighty when she is played by Flashback (its graveyard play); **#96.1 The Last Hero** is Mighty while
  its controller's deck is empty, and its Radiant face always. None of them has an embiggen price: Mighty costs the
  normal price once its term holds.
- **Credits** are the Marketplace's Credits (S, R1853000; `gain_market_credits`), which every "credits" of the list means:
  the Minions' Deaths, the Treants', Gold Miner's, Rivershop's, Cull's, Disenchant Button's and Diamond Hands'. Gaining
  them opens the Marketplace as any Credits do. "Spend ICE on the game" and "Glory" (#4.3) name the cards **#98 ICE**
  and **#99 Glory** (VG's two currencies): Mid Mobile Loser adds one of them to its controller's hand ("Gain it").
  "Jade" (#4.5) is the Meditative Jade counter (`add_jade`, R962). "Gold" (#101) is the item shop's own money, as the
  night market's yuan (Meditative #42).
- **Items, refreshed.** "Random Item" draws from every non-token Item of the pool's sets (R380); "a random X-Item", one
  of that kind; "a Common Item" by its printed rarity. "Of each type" (#128) is one of each of the five kinds. A
  "Utility-Item permanent" (#140) is a Utility-Item Field Spell or Trap. #30 Thieves Gloves is no Item any more (part 2).
- **Pools the list names** (each a function of `crates/cards/src/query.rs` and a row of its `POOLS`, written by the slice
  that first needs it): **Treants** (#141 to #144); **Boots** (#15 Sprint Boots, #134 Travel Boots, #135 Journey Boots:
  the Items whose name holds "Boots"); **Minions** (#180.1 to #180.4, drawn 40%, 40%, 15% and 5%, the list's odds, a
  config table); **Disciples** by printed rarity (Epic: #123, #124, #107, #178; Legendary: #97, #179; non-token);
  **Heroic cards** (non-token: #38, #44, #54, #69, #106, #177); **each Roll Lock's Units** (the six its text lists,
  non-token); **Traces** (#155 to #159); **Quests** (non-token Field Spells tagged Quest); **Terminus tokens** (cards
  tagged both Terminus and Token: Static Lullaby's "Elusive Terminus cards"); **Resources** (the Resource-tagged cards);
  **luck-based cards** and **cards that benefit from Spell Damage** (E19); **Vainglorious Units** (non-token Units of the
  set); **Frenzy Units**; **damaging Spells** (`dealsDamage`, R1748001).
- **Quest chains** are E-staged quests (`Script.stages`, `quests.rs`, S #112's): #96 Hero's Journey (three stages, each
  "play the Heroic card of the Disciple it added last"), #215 Frozen Through Time (three: cast each Winter), #121 Cull,
  #199 A Dance with Fate, #200 In Pursuit of Arcane Dust. "Indestructable" on a Quest is Indestructible.
- **Traces** (E13). A Trace (#155 to #159) cost X: it cannot be played as itself (its cost is the card it becomes). At the
  end of its holder's turn it transforms into a random non-token card of its printed rarity (Radiant: made Radiant) of
  the pool's sets, and that card keeps "End of turn: transform this…" until it is played (Classic #55 Book of Wildfire's
  `swapsBook`, generalized). "It always costs (0)" (#218, #192's 7) is kept through every transform too.
- **The rank system** (E29, #209 to #213). While a ranked Field Spell stands, every card has a rank: a card's natural
  rank, 1 to 10, is drawn when it first needs one and kept on it (the list's "naturally assigned rank is 1-10"); "BOOSTED
  N ranks" raises its controller's Units' ranks by N while the Field Spell stands. The list's table of ranks 0 to 14 and
  their bonus effects is a config table; a bonus effect applies only under #210 Unit Mastery (or #213's copy of it). Rank
  0 is the minimum, and a rank past 10 keeps rank 10's bonus. A tie in #209's fight is won by the attacker.

### Cards

Only cards with a reading; every other card plays by its text. Readings of #1 to #91 are v5's, which part 2 (#7759)
reviews against the complete list; #214 Capacitor Plate's are v5's #92's.

| # | Reading |
| --- | --- |
| 1 | Destroys every Unit on both sides (Radiant: the enemy's), then discards its caster's whole hand (`discard_hand`); the hand's Cast on Discard cards are then cast. |
| 2 | Its text, Draw 4, runs on a play too; Cast on Discard casts it. Radiant: each card those draws put in the hand costs (2) less (`cost_mod`); a card cast on draw is not in the hand and gets nothing. |
| 3 | Cast (E2) into the leftmost open unit zone; Radiant 18/18 with Rush (so it may attack the turn it is cast). |
| 4 | Mobile Losers (4). Summons #4.1 to #4.5 left to right into its caster's open unit zones (Radiant: Radiant ones), skipping full or Locked zones (C+ #19 League of Losers' rule). |
| 4.1 | "Only Legendary and Mythic cards can attack this": an attacker whose catalog rarity is Legendary or Mythic (Radiant: Mythic) may declare an attack on it; any other may not, a token included (its rarity is Token, B2.5). A forced attack (§6.3) is still bound by it. Spells, abilities and Activate Attack are not attacks. |
| 4.2 | Jungle Mobile Loser. Can't attack, but at the end of its controller's turn it attacks (a forced attack, §6.3, whatever Can't attack says) the enemy whose attack the autopilot's trial on the same §10.7 scorer ranks best (`autopilot::best_forced_attack`, R7780002; the Pareto judge scores plays only), if any it may attack. |
| 4.3 | Mid Mobile Loser. Cry: a coin flip (luck-based, §10.7); heads adds #98 ICE, tails #99 Glory, to its controller's hand (Radiant: Radiant). |
| 4.4 | Support Mobile Loser. Activate Attack (A9): shuffles a Meditative #30.1 Love Bomb (Radiant: Radiant) into its controller's deck. |
| 4.5 | Bot Mobile Loser. End of its controller's turn: Jade +1 (Radiant +2), the Jade counter (R962). |
| 5 | The hero's max health and health go up by 10 (Radiant 20) while it acts; when it stops, max health goes down by 10 and health is lowered only as far as the new max (Hearthstone's aura rule). |
| 6 | A Trap. A **damaging Spell** is one the catalog marks `dealsDamage` (R1748001, the existing mark R1859005's pools read). The Trap reveals as an opponent's damaging Spell is cast, before it resolves; its controller's Units and hero gain Armor 5 until the end of that turn (Radiant: Armor 10 until the end of its controller's next turn). The base face's "casts a spell" is the same damaging Spell that revealed it. |
| 7 | Armor 2 (Radiant 4) to its controller's hero and Units while it acts (an Armor aura). The hero takes 15% (Radiant 30%) less from each hit, the cut rounded down, after Armor (§4.4 step 3, beside the hero divisors). |
| 8 | Its controller's Units and hero are Immune to Spells while it acts. Radiant: the first Spell the opponent plays each turn is countered (§6.3) as it is played. |
| 9 | A hit cap (§4.4 step 3): no hit takes more than 60% (Radiant 40%) of the target's max health, rounded down, from its controller's Units or hero. The braces' "60%" on the Radiant face repeats the base's and is read as 40%. |
| 10 | At the end of its controller's turn it heals each of their Units and their hero that has taken no damage since the start of the opponent's last turn: 40% of its missing health, rounded down (Radiant: 50% of its max health). |
| 11 | #10's end of turn, and an Activate with an extra turn cooldown (R1841000): heal every Unit of yours and your hero 40% of missing health (Radiant 50% of max), rounded down. |
| 12 | Atlas Pauldron. Armor 1 (Radiant 2) aura to hero and Units; "Activate 1" is once a turn: Freeze a Unit (either side). Radiant: Activate 2; "a permanent" is a Unit (R3557002). |
| 13 | Ishtar. Radiant stats 8/8 (the list prints none; §5.2's double). "Whenever this attacks, all Living Blades attack with it": after Ishtar's own combat, each friendly Living Blade on the field attacks Ishtar's target, lane order, as a forced attack (§6.3: no exertion spent, summoning sickness ignored, restrictions held); the run stops when the target has left. |
| 14 | Bounce: to its owner's hand (Radiant: to the caster's, as theirs); it is made Radiant and keeps Rush (Radiant: Charge) in hand (Keyword for good). |
| 15 | A Utility-Item. Activate (once a turn) on any Unit, spending Durability. |
| 16 | "Whenever your enemy plays a Power-Item or Crystal-Item": the opponent's played card with either tag; Lance is then Allured by the opponent (§6.3 Allure: stolen at the start of their next turn). |
| 18 | Celeste. Activate (Radiant: Activate 2) names a zone of the **enemy's** side, either row, the Fallen Star being Flexible: if empty, a Fallen Star is summoned there, on the enemy's side (R5865707); if a Fallen Star stands there, it is Tributed and deals 4 damage to every Unit in the zones beside it in its row (N−1 and N+1). Ratified (VG4). |
| 19 | Activate ♾️ on both faces (the Radiant face's plain "Activate" is read as the base's ♾️, §5.2's never weaker), each use spending Durability (base 3; Radiant prints none and has none). "Your next card has Lucky +1": the next card its controller plays gains Lucky 1 per use (summed). Aura: Cards have Crit 5 (FvH's `cards_have_aura`). |
| 20 | Units have +1 Attack (Radiant +2); whenever one of its controller's Units attacks, their hero heals 2 (Radiant 6). |
| 21 | Grants until end of turn. Radiant prints no Durability and has none. |
| 22, 23 | Sorrow Blade, Bonesaw. A Field Spell with stats and Animated on your turn. Played, its controller chooses (R81): **as itself**, it stands animated with First Strike and Rush (Radiant also Frenzy); or **Equip** onto one of their Units (§6.1 Equip): the host gains the stats and keywords and **becomes a Field Spell with Animated on your turn**, returning to a backrow zone at its controller's cleanup (with none open, it stays a Unit, R383's rule). Bonesaw counts its own attacks; at the third it gains Ignores Taunt (R3560007) for good. |
| 24 | Units have Frenzy. "After your units attack" (base) / "When your units attack" (Radiant): the attacker gains +1 Attack and Armor 1 for good (Radiant +2 and 2), after (before) its combat. |
| 25 | Activate: one of its controller's Units attacks three times (Radiant four), each at a random enemy target it may attack (forced attacks). Radiant first gives it First Strike until end of turn. Radiant keeps the Crit 25 aura its face does not reprint (§5.2); ratified (VG4). |
| 28 | "Your first attack each turn": the first attack its controller declares each turn, a Unit's or the hero's; its strike is a sure crit (E1). Radiant: it also deals 1 more (before the doubling) and has Trample. |
| 29 | Counts the health its controller's Units' Lifesteal heals while it acts; at 20 (Radiant 10) it is Tributed and a random card of its controller's hand that is not Radiant is made Radiant. The Radiant face's "tribute make" reads as the base's "tribute this and make". |
| 30 | Start of its controller's turn: each card in the backrow zones beside it (N−1, N+1) is exiled and a random backrow Item is put into that zone for its controller, a Trap face-down (Radiant: Radiant Items). An empty zone beside it gets nothing. |
| 31 | Destroys every face-down card (Radiant: the enemy's), then reveals the opponent's hand: each card in it then is revealed to the caster until it leaves that hand; a card drawn later is hidden (a per-card reveal). Draw 1 (Radiant: Draw 2, Replenish 1 mana). |
| 32 | Heal your hero 5, give it Armor 1, draw 1 (Radiant: 10, Armor 2, draw 2, Replenish 1 mana). |
| 33 | Glaive: Crit 25 (Radiant 50) printed, with Cleave; each Cleave splash rolls its own crit (E1). |
| 34 | Taka: "for 1 turn" is until its controller's next turn starts (R5237001's "for a turn"). Radiant has Evasive printed and no Cry. |
| 35 | Grumpjaw. Activate Attack: one declared Unit, either side, not Immutable, is Stacked beneath it (`hold_beneath`, R1850003); Radiant also gives Grumpjaw the Unit's printed Attack and Health for good. When the pile unstacks, the held Unit returns to the field under its **owner's** control (the list's AI note). |
| 36 | Tanyay. The Grumpjaw is summoned on the opponent's side, then Allured (stolen back at the start of Tanyay's controller's next turn). Radiant: it comes Frozen. |
| 37 | Ardan. Cry casts Stinkyscape #157 The Gauntlet (Radiant: its Radiant face) as a Cast (§6.3). "In The Gauntlet": Ardan stands in a unit zone The Gauntlet's aura traps; there it is Indestructible. |
| 38 | Miho. Heroic with four options. Mighty costs no mana: it is on once its holder has been **Unlucky** five times (Radiant once) while Miho was in their hand, "Unlucky" being a luck-based card's final outcome that was not its best (the list's AI note: rerolls inside it don't count). Shingetsu marks 4 random cards of the opponent's hand; at the start of Miho's controller's next turn each marked card still in that hand is stolen. Unguarded: every countdown its controller's effects hold (a delay, a Dormant count, a timed buff, a quest's turns) moves a turn closer, and any that reaches 0 happens now. |
| 39 | Each player draws 2. Radiant: Flashback. |
| 40 | Alpha. Activate (once a turn): Alpha is Tributed, then deals 3 damage (Radiant 6) to a random enemy, hero or Unit. Death (any death, the Tribute included): its controller holds a Dormant copy of it that awakens after 2 of their turns and is resummoned (a Dormant countdown, R1839001). Radiant: Rush. |
| 41 | Activate (once a turn): a Cast of #31 VG Flare (Radiant: its Radiant face). |
| 42 | #28's "first attack each turn": it deals 5 more (Radiant 10) and has Pierce and First Strike (Radiant also Trample), for that combat. |
| 43 | Each of its controller's Units Freezes the Unit it attacks as it declares the attack (Radiant: Frozen forever, R1848000). The hero is not Frozen by it. |
| 44 | Catherine. Heroic. "When attacking, freeze and vanilla the target": as the attack is declared, the defender is Frozen and Vanilla'd (it loses its text and keywords, §6.3). Mighty: Tribute 3 (Radiant Tribute 1) as its extra price. Radiant stats 4/24: the list's "12/12" is read as a copy of Miho's line (ratified, VG4). Captain of the Guard counts its controller's Freezes and Vanillas of enemy cards this game. Stormguard: each instance of damage it takes is also dealt to the attacker of that combat (not a spell's caster). |
| 45 to 48 | Drakes. "Card in your hand" counts its controller's hand as the Cry resolves (the Drake itself is on the field by then); "missing card" is the hand size (`query::hand_cap_of`, Meditative #79's) less the cards in hand. Midnight Drake's Radiant stats are 2/8: the list's "8/2" is read as Twilight's line, swapped (VG4). |
| 49 | Drake Breeder. Start of its controller's turn: two random Drakes of #45 to #48 (Radiant: Radiant) are fused (Classic+ #43's `fuse_generated`, R77) into one hand card at (3). Radiant stats 8/8 (the list's Radiant face repeats 4/4; §5.2). |
| 50 | Conjure Drakes. The hand size is 12 for the rest of the game (`set_hand_cap`, Meditative #79); "one of each Drake" is #45 to #48 (GIGA Drake is not one of the four the list's braces name). |
| 51 | GIGA Drake: one draw picks "per card" or "per missing card", then it gains that many +1/+1 (Radiant +2/+2). Radiant: Lucky 1, which (Meditative #102's Lucky) rolls that pick twice and keeps the larger. |
| 52 | Koshka: a random Crystal-Item (non-token, the pool's sets). "If you control a Crystal-Item": a field card of its controller's carrying the tag. |
| 53, 55, 57, 58 | Crystal Field Spells with Spell Damage (§6.1: their controller's Spell Damage). "Activate: Deal 1 damage. Affected by Spell Damage": a chosen target, enemy or friendly, hero or Unit; the activate's hit is raised by its controller's Spell Damage as a Spell's is (Engine A). |
| 54 | Viola. Heroic. Cry: Immune (to all damage) until its controller's next turn starts, and 3 notes, each a Harmony Note or a Discord Note at 50%. Radiant: one of each note and one of each Radiant note, each costing (0). Mighty: discard your hand as its extra price. Power Ballad's songs are its own effects (Engine B): Fleeting Song (3 Harmony), Tempo (2 Harmony 1 Discord), Dissonance (1 Harmony 2 Discord: Burn 5 to all enemies), Lullaby (3 Discord: enemy Units Dormant 2). |
| 54.1, 54.2 | Harmony Note and Discord Note are Spells. Radiant Echo 2 gives the 3 copies Power Ballad counts. Discord Note's Pierce is printed. |
| 56 | Healing Flask. "Book of Healing" is read as **Classic #3 Book of Heal** (Heal a target), cast by the Activate (ratified, VG4). |
| 59, 60, 65 | "Improved by Spell Damage": the number the text names grows by its controller's Spell Damage: #59's (1) more (and its cap of (4) does not move), #60's "(1) or less", #65's "3 times" (Engine B). |
| 61 | Churnwalker (VG). Shipped Stinkyscape+ #7's chains (R3554007) as an aura while it stands. Radiant: a chained enemy takes twice the hit; the friendly split goes first to Armored Units ("smartly"), then evenly, rounded down. |
| 62, 62.1 | Alternating Current: Activate Tributes one of its controller's Units and adds a Second Jolt stamped with that Unit's cost, Attack and Health as it stood. Second Jolt costs the stamp's cost, deals its Attack to a chosen target and heals its caster's hero its Health (Radiant: twice both). |
| 63 | Kestrel. Activate Attack: "the path" is the lane Kestrel stands in, the enemy side's unit zone and backrow and then the enemy hero, in that order; each enemy there takes Kestrel's Attack. |
| 64 | Void Battery: Discover among the `dealsDamage` Spells of the pool's sets (R1859005's pool) that cost no more than the mana its controller has. |
| 66 | Baron. The damage its attacks deal (its strike, Cleave's splash) is set aside and dealt at the start of its controller's next turn, to whatever stands then (each hit a §4.4 instance). It takes the defender's strike back as usual. |
| 67 | Vox. After a hit Vox deals (attacking or striking back), the same amount jumps to a random Unit next to the hit one (a neighbouring lane's unit zone, or the backrow card in front of or behind it), and on, until no unhit neighbour is left (S+ #38 Arc's chain, R3554006, on an attack). |
| 69 | Yates. Heroic. Mighty is on once a card whose name and text hold M, O, U, S and E between them (any case, any order; R7759000, as Profe Yates reads them) is played by its controller (Radiant: either player) while Yates is in their hand. Devastation Flail: three attacks a turn, the second at 115% and the third at 130% of its Attack, rounded (7, 8, 9). Wolf's Maw: an enemy Unit moves to the zone facing Yates if empty, in Defense Position, its Attack 0 until end of turn. Iron Mandate: Yates is Stacked on a chosen friendly Unit; each Unit in the pile gains "Activate: Rotate this pile (this one on top) and gain Charge". |
| 70 | Windmill: two Activates, each once a turn, each spending Durability. "A random Tribute card": a non-token card that prints a Tribute cost. |
| 71 | Mr. Wide stands in three neighbouring unit zones of its controller's front row (Engine A): it needs three open in a row to be played; an attack aimed at any of them is aimed at it. |
| 72 | Ringo. "Can attack 6 times per turn" (Radiant 12) replaces Windfury's count. "This unit's crits Freeze their target." Embiggened (+1): it also has "Activate: Burn 5 (Radiant 10) an enemy with 5 (10) or less health" with Durability 1, one use for the game. |
| 73, 76 | "Cast an Unstable Potion at an enemy unit": a Cast of #74 aimed at the declared enemy Unit. Potion Launcher is a Starship Piece. |
| 74, 75 | Unstable Potion: a chosen enemy (Unit or hero; Nerf and Allure pass a hero by). One extra effect is drawn as it resolves. Stable Potion: the extra is drawn when the card is made (put in a deck or hand) and printed on it (Engine B). |
| 77 | Potion of Madness. Steal an enemy Unit with 2 (Radiant 4) or less Attack; it gains Rush; at the end of its new controller's turn control goes back to its owner (`steal`, then a delayed `give_control`). |
| 78 | Adds the three tokens #78.1 to #78.3 (Radiant: their Radiant faces). |
| 78.1 | Destroys a Unit and one of its caster's mana crystals (`lose_max_mana`). Radiant Cleave: also the Units beside it. |
| 78.3 | Greater Healing Potion. "Heal 12 health" heals one target its caster picks, a hero or a Unit (R19), then draws. |
| 79, 79.1, 80 to 80.2 | Catalyst and Prime, as Stinkyscape's (Death shuffles the next form into the deck). #79.1's "fill it" adds Other-Origins cards until the hand is full. |
| 80.3 to 80.5 | Mechanic Break: when the card is made it draws one of its four effects, printed on it (Engine B); Radiant: Choose one of the four. "Discover a card in either exile" offers cards from both exiles. "+3 Armor that can't be lowered": hero Armor no damage removes. "A card from anywhere": any catalog entry, tokens and boss cards included, weighted to the rare ones. "Infinite luck": its controller is Lucky without limit for the rest of the game. "Fill your board with the strongest Units": the highest-cost non-token Units, then tokens. |
| 80.6 | Fusatron-3000. Aura: a permanent of either side that costs (2) or less (Radiant (3)) is exiled as it stands. End of its controller's turn: every Unit card in either exile is fused into it (R77). |
| 81 | The Mimicked Otherworld: one of #81.1, #81.3, #81.4, #81.5 at random (Radiant: Choose one, Radiant). |
| 81.1, 81.3 to 81.5 | Field Spells with a Cry (it runs as the Field Spell is played). #81.2 Mimicked Elemental is a **Unit**. #81.4: "Play a copy of the last Spell or Unit you played" casts a copy (a Cast, §6.3) at its cost less (2) (Radiant: at no cost), paid. #81.5: "front spaces only" is the unit zones; "the strongest" rank by printed Attack plus Health, then cost (R5865310). |
| 82 | DC Glitch. Collectible (VG1). Base: it ends its caster's turn after the roll. "Banned": its caster loses the game. "Immune for the next two turns": its hero takes no damage during the opponent's next two turns. Embiggened (+3): its caster is Lucky 3 for the roll (Lucky rerolls toward the immune outcome). |
| 83 | The perfect card: Core #97 Zephrys's "perfect" card (the dry run of R29), added, not discovered. |
| 84 | SAW: Activate swaps Ranged and Windfury for Rush and Pierce for good (Radiant: until end of turn). |
| 85, 86 | "Whenever an enemy casts a Spell": the opponent plays or casts a Spell. #86 summons a TmackTrogg into an open zone. |
| 87, 88, 90 | "Random Items" draws from the non-token Items. #90 "Summon": random backrow Items into its caster's open backrow zones, Traps face-down. |
| 87.1 | Reforger: one chosen hand card is transformed into a random card that shares a tag with it (Radiant: Discover one of three), keeping Radiant. A card with no tag gets nothing. |
| 91 | Coronation: a random non-token Heroic card (VG2's pool), Radiant on the Radiant face; its Disciple (E5) is added by slice VG-T (R5865453). Until then it adds the Heroic card alone; v5's assistants #91.1 to #91.4 are retired. |
| 92 | Weapon Infusion. An aura on its controller's Units: +1 Attack, First Strike and Crit +25 (Radiant +2, +50). Brittle 2. |
| 93 | Crystal Infusion. Spell Damage +1, Brittle 2. "The first damaging Spell you play each turn" (`dealsDamage`), the first such play it hears while it stands (S+ #74's), "is returned to your hand": after it resolves, a fresh copy of it is added to its caster's hand (the house wording, R692: only Bounce returns a card from the field, and a resolved Spell is in the graveyard), costing (1) less (Radiant: a Radiant copy, (2) less) while it stays there (R7773002). |
| 94 | Phinn: keywords only. |
| 95 | Craft an Item. Meditative #17 True Craft a Card's crafting (`subsystems/craft.rs`, E18) over Items: choose a kind (Consumable, Utility, Crystal, Power or Defense; "weapon" is Power), then one of 5 offers for each step, its cost among them, and add the Item (Radiant: Radiant). |
| 96 | Hero's Journey. Cry adds a random Epic Disciple; each stage's quest is "play the Heroic card the Disciple last added is Disciple of" (any copy, from anywhere); the rewards add an Epic Disciple, a Legendary Disciple, then #96.1 The Last Hero, in turn. Radiant: every card it adds is Radiant. A Disciple added by "take it from wherever" (E5) is still the one it added. |
| 96.1 | The Last Hero. Heroic (E3) with four options and Mighty while its controller's deck is empty (E9; Radiant always). Cry: exiles its controller's hand, deck, graveyard and every other card of theirs on the board, before the options run. Verdant Aria summons Meditative #39.5 Jade Beauty; Starlight Sonata the three Drone Battleship layers (S's `stinkyscape-t-*-layer`); Iron Requiem S+ #121 Toxopid, its Cry run; Static Lullaby adds 3 random Terminus tokens (VG2's pool). |
| 96.2 | Heir of the Last Light. Disciple (E5) of #96.1. "Cannot be Exiled": an exile of it is refused (it stays where it is). "Exile your deck" exiles its controller's deck after The Last Hero is taken from it. Fatigue immunity is `fatigueImmune` (S+ #79's); Radiant also Armor 5 on the hero, once. |
| 97 | Deathstalker Dario. Disciple of #69 Yates. "Go hunting" adds 3 #97.1 MOUSEs (Radiant: summons 3 Radiant MOUSEs on the opponent's side, as printed). "The eternal hunt": 2 damage (Radiant 4) to every enemy Unit, a MOUSE summoned for the opponent at the start of each of their turns for the rest of the game (Radiant: one now too), and a #97.2 build-a-companion for its controller. |
| 97.1 | MOUSE. "Can be played for either side" (`plays_on_either_side`, FvH #42). Its name holds M, O, U, S and E (Yates's Mighty, part 2's text reading). Death: its controller's opponent gets a random Fruit card costing (0). |
| 97.2 | build-a-companion. Activate (once a turn): two Discovers of Humans costing (1) or less, fused (C+ #30's `fuse_cards`), costing (0) with Temporary 1, added to hand. |
| 98 | ICE. Once Per Game (E6). "The set of the last card you played": the set of its caster's last played card before ICE (Core if none). It opens one card pack of that set in game (E22: §14.3's pack, its slots' rarities and pity from a counter of 0, Radiant +5 first) and summons its contents: Units into open unit zones, Field Spells and Traps into open backrow zones (a Trap face-down), a Spell cast (R452); what does not fit is added to hand. "You keep them if you win": each opening is recorded on its opener's side (R7769024), and after a ranked game between two people the server grants the winner the cards of the packs they opened, as a pack opening grants them: new cards unlock, a duplicate goes to its cosmetic or the bars (R7769025), the account's pity untouched (R7769026). Not casual, practice, a bot game, daily, Duos, hotseat or the dungeon run (VG4, decided 2026-12-16). |
| 99 | Glory. Three random Items, each given Disenchant (E7) with "Disenchant: the others Glory added that are still in your hand cost (1) less". |
| 100 | Street Magician. Combo (`cards_played_this_turn`): a random Common Item, costing (0). |
| 101 | VG Item Shop. Meditative #42 CN Flea Market's night market (E21) with 50 gold (Radiant 80), offering Items only, and always a #87.1 Reforger at 5 gold. "You may barter" (Radiant): a hand card may be sold to the shop for gold, its price as the shop's would be. |
| 102 | Jamazon Jrime. A lasting start-of-turn effect for its caster (Radiant: once now too). |
| 103 | Crystal Hoarder. +1/+1 (Radiant +2/+2) for each Spell Damage its controller has, each Unit's read through layers 1 to 4, since an aura reading its own layer recurses (R7773001). |
| 104 | Spell Casting Initiate. A `SpellDamage` player modifier for good. Death: 2 random cards of the "benefit from Spell Damage" pool (E19). |
| 105 | High Rolling Initiate. Lucky +2 for good (a player-level Lucky its cards roll with). Radiant: **Lucky +3**; the list's "spell damage +3" repeats #104's line (VG4). Death: 2 random luck-based cards (E19). |
| 106 | Lyra. Heroic (E3) with four options, Mighty by E9's Books count. Arcane Passage: moves to any open zone of either side's unit row, as Flexible may (`move_to_lane` widened, E28). Principal Arcanum: Windfury and "this Freezes the Unit it attacks". Imperial Sigil: a lane, for 3 turns, at the end of each turn: 4 damage to each enemy in it and heal 4 to each of its controller's Units in it (E28). Bright Bulwark: for 3 turns, every other card in the zones around Lyra (N−1 and N+1, both rows) is Vanilla (E28). |
| 107 | Professor's Pet. Disciple of #106 Lyra; no printed rarity, read as **Epic** (the Disciples' Epic), and its Radiant face (printing 2/8 alone) as its base text with Radiant Lyra and 6 Books (the list's "3%6"). "Beneficial Cast on Draw Books": random Book-tagged Spells with no harm to their caster, each given Cast on draw. "Cast %Radiant% Culture at (4) cost": a Cast of C+ #40 Appropriations choosing Culture with X = 4, paid nothing. |
| 108 | War Treads. Activate: its controller's Units gain Rush (Radiant Charge) and Immune until end of turn, spending Durability: two this-turn lends, later arrivals too (R7774001). |
| 109 | Super Evil GIGAcorp. "An alternate resource" is any resource but mana: Credits, Jade, Resources, yuan, gold (E20's watcher). Activate: 3 random Vainglorious Units summoned (Radiant: Radiant). |
| 110 | Baron's Power Play. Overload (1): its caster's next turn has a mana less (`next_turn_mana`). |
| 111 | Jacobi Trash Plebian. "Immune to Teleport Beans": #14 Teleport Beans passes it by. Cry: a Cast of #14 at each other Unit, both sides (Radiant: Radiant at its allies). |
| 112 | Level Juice. "Better in every way" (E16): a non-token Unit costing (1) more, with higher Attack and Health, more lines of code (`loc`) and a higher rarity where one exists, at random; none found, nothing happens. A hand Unit keeps its place. |
| 113 | Pound Packer. Its own next stage of S+ #61.1 Shawarma Law's three Shawarmas (the stage function made public), at its controller's turn start (Radiant: an Activate, once a turn). |
| 114 | Scout Trap. While it stands face-down, its controller sees the opponent's hand cards the Pareto judge calls optimal, in their main phase (R7774010), and each opponent play is judged as made. It reveals when that card is played, if it is a Unit: 7 damage (Radiant 14 with Cleave). #114 is the list's "Scout Cam" (#216, #116; VG4). |
| 115 | Scout Mine. As #114; reveals when that card is played if it is a Field Spell or a Trap: Brittle 1 (Radiant: every backrow card of theirs). |
| 116 | Contraption. Activate: Discover a (2) Cost Trap, then choose #115 Scout Mine or #114 Scout Trap and fuse it (R77) into one hand card. |
| 117 | Aftershock. After a friendly Unit attacks: Spell Damage +1 (Radiant +2) this turn. Activate: 2 damage to a random enemy, 1 + its controller's Spell Damage times (each a separate hit, not raised, R7774006). |
| 118 | Eve of Harvest. Spells have Lifesteal while it stands; the health they heal is counted (#29 Serpent Mask's count, A7), and at 15 (Radiant 10) it Tributes itself and a random non-Radiant hand card becomes Radiant. |
| 119 | Soulfire. Disenchant (E7) and Flashback: its Flashback cast (from the graveyard) deals twice. |
| 120 | Rivershop. The Marketplace's offers (R1853000) reroll from Items and Vainglorious cards, one Item guaranteed, the other offers Vainglorious or Stinkyscape cards at equal odds, Items priced 25% under their mana's Credit quote (E20): for both players (Radiant: its controller only). Each player gains 10 Credits at the start of their turn and 7 when they destroy a Unit (`kill_credit`). Radiant: its controller gains 40% more Credits, rounded down. |
| 121 | Cull. A quest of 10 Units its controller destroys; each gives 2 Credits and heals 1 (Radiant 5, 2); the reward is 50 Credits (Radiant 120), then it Tributes itself. |
| 122 | Questing Adventurer. Summons a random Quest Field Spell (Radiant: Radiant) into an open backrow zone and runs its Cry. |
| 123 | Commander of the Guard. Disciple of #44 Catherine. "Sheeple" are Core's Sheep Tokens. Mighty branch: it gains "After Catherine deals damage, this attacks the Unit that attacked her" (a forced attack, §6.3). Radiant also Vanillas every Unit card in the opponent's hand. |
| 124 | Songbird. Disciple of #54 Viola. "Your next Viola will remember this": the note cast is recorded, and the next Viola its controller plays starts with that note among its last three Notes (B10). |
| 125 | Blackfeather. "When this attacks a Human, Allure it": as its attack is declared, a Human defender (Radiant: any Unit) is Allured (§6.3). |
| 126 | Entrench. Cry: two random Defense-Items summoned into open backrow zones. Aura: its controller's unit zones are Locked (no card enters them; `lock_lane`). Activate: Tributes itself at the start of its controller's next turn (Radiant: now). |
| 127 | Silvernail. A tripwire (E26) across the enemy unit row or backrow (its controller chooses; Radiant: both): when the opponent plays a card into a zone of it, that zone is Locked after the card lands. |
| 128 | Ultimate Bravery. "Cry:" on a Spell is its text: one random Common Item of each of the five kinds, each costing (0). |
| 129, 130 | ARAMs. Unlucky 2 on the base face; "Float reduces cost" is Float's (`float_reduces_cost`). Random Vainglorious Units summoned into open zones. |
| 131 | Brazen Billy. A **Unit** (VG1). Aura: its controller's Units have Can't Defend and Crit +10 (Radiant +20). Cry: a random Power-Item. |
| 132 | Turret. Armor 5 (Radiant 10) while the enemy unit zone across its lane is empty (E30). |
| 133 | Disenchant Button. For the rest of the game, its caster's cards have Disenchant (E7); each Disenchant gains Credits by the card's printed rarity, 5/10/15/20/25 (Radiant 10/20/30/40/50) from Common to Mythic, a token by its `printedRarity`. Its Disenchant effect is only that gain. |
| 134 | Travel Boots. Aura: Units of its controller with 3 (Radiant 6) or less Attack have Rush. Activate: transforms a friendly Unit into Core's Rush Token (Radiant: Radiant). |
| 135 | Journey Boots. Three Activates, each once a turn, each spending a Durability. |
| 136 | Shoe Seller. "A Boots card" from the Boots pool (VG2, `query::boots`, R7774002). |
| 137 | Small Shopper. Overload (1). "Cast intelligently": a random Cast of a Consumable-Item whose targets are aimed by their declarations (`targetEnemies`, R656: harm at enemies, help at home), not at random among all (R7774003). |
| 138 | Big Haul. Temporary 1 (base only) on the three cards. |
| 139 | Consumable Subscription. As #102, every turn, from now. |
| 140 | Scrappy Inventor. A random Utility-Item Field Spell or Trap summoned into an open backrow zone, given Brittle 2. |
| 141 to 144 | Treants. "Can be played for either side" on the base face (`plays_on_either_side`); "your opponent" in its Death is its controller's opponent. Healing Treant's Death casts #32 Halcyon Potion for that player (E10); Crystal and Weapon Treant summon #93 and #92 into that player's backrow. The Radiant face plays on its owner's side and gives its controller the reward. |
| 145 | Book of Treants. A random Radiant Treant, costing (2) (Radiant (0)) for good. |
| 146 | Living Forest. #141 to #144, one each, summoned on the opponent's side (Radiant: they can't attack, for good). |
| 147 | Treant Summoning. One of each Treant on its caster's side. Radiant: Radiant Treants on its caster's side; the list's "for your opponent" is read as a copy of #146's line (VG4). |
| 148 | Gold Miner. End of its controller's turn: its Death's Credits +20 (kept on it). "Past turn 10": from turn 11 (the game's turn count), it transforms into #149 The Kraken (Radiant: Radiant) at once. |
| 149 | The Kraken. Tribute 2 (§10.5). At the end of each player's turn it "attacks down this lane" (E23): one hit of its Attack on the enemy Unit across, else the enemy backrow card in its lane, else the enemy hero, ignoring Taunt; Can't attack and Can't Defend do not stop it. |
| 150 | Munion Seed. The list tags it Fruit, but no Field Spell is a Fruit (R1837000): it carries no tag (VG4). A Field Spell, Animated (an Animated Field Spell has stats): the list prints none, read as 1/1 (Radiant 2/2) (VG4). Start of its controller's turn, in hand or in play: +2/+2 for good (E12). |
| 151, 151.1 | Skaarf summons a #151.1 Goo Puddle into an empty enemy backrow zone its controller picks. Goo Puddle: its printed Flexible is a Unit's keyword, which a Field Spell prints none of (R3828000), so it is dropped (VG4); a Unit may be Stacked on it (E25); when a Unit Stacked on it is attacked, that Unit gets Burn 3 (Radiant 6). |
| 152 | Lorelai. Durability 2 (Radiant 4). Activate: Bounce a Unit, spending 2 Durability (`ActivationCost.durability`, R7774000); Activate: Divine Shield, spending 1. Each once a turn. |
| 153, 153.1 | Rona. After it destroys a Unit, a #153.1 Ruptured Ground is summoned into the zone that Unit stood in, on its side. Ruptured Ground: any Unit may be Stacked on it (E25), taking 3 damage (Radiant 6) as it is. |
| 154 | Petal. 4 #150 Munion Seeds. "Each excess burned": each card its controller burns from a full hand (overdraw) makes every Munion Seed in their hand take its start-of-turn growth once more, now (E12). |
| 155 to 159 | Traces (VG2, E13). |
| 160, 218 | Pair of Traces; Weighted Trace's Trace "always costs (0)", kept through its transforms (E13). |
| 161 | Ocean Tracenami. Discards its controller's hand, then adds as many random Traces as it discarded. |
| 162 | Joule. Stack (it may be Stacked onto a Unit, Core #92's `stack_onto`). "Armor +5 from unit attack this in the same or adjacent lanes": Armor +5 (Radiant +10) against a Unit attacking it from its own lane or the lanes beside it (E30). Activate: moves to another open zone of its row (`move_to_lane`) and is put in attack position until its controller's turn ends (Radiant: no position change). Activate: 4 damage (Radiant 8) with Pierce to every Unit in its lane, both sides. Each once a turn. |
| 163 to 167 | Roll Locks. "Top Loser" is C+ #19.1 (the C+ #19 Losers), "Top Mobile Loser" #4.1 (and so on per lane), summoned into open zones, and the six named cards added to hand (a full hand burns the rest). Radiant: everything Radiant. |
| 168 | Roll Queue Enabled. Float reduces its cost. "A perfect team": one random non-token Unit of each Roll Lock's six, Top to Bot into lanes 1 to 5 (a full lane skipped), their Cries triggered. |
| 169 | Meta Plays. One random Unit of Roll Lock: Mid's six and one of Support's, Cries triggered; a linked pair (E27): when either dies, the other is destroyed. |
| 170 | Gachaholics Anonymous. Activate (once a turn): a random luck-based card (E19) with Disenchant; "sometimes" is half the time (a luck-based flip, so Lucky helps), Lucky +1 (Radiant: +1 to +5 at random). |
| 171 | Swear Roll. S #163 Swear Loyalities' shape over the Roll Locks: choose one of #163 to #167, add it to hand, then exile every card in its caster's hand and deck that is another Roll Lock or one of another Roll Lock's six Units. The list prints no Radiant face: it adds a Radiant one. |
| 172 | Crystal Miner. Cry: from now, the Marketplace's offers include Vainglorious cards (E20) for both players. Activate Attack (A9): 3 random Resources (Radiant: Radiant). |
| 173, 174 | One Trick, Two Trick. A random Unit of a Roll Lock's six, made Radiant (Radiant: costing (0)). #174's Radiant "a Roll Locked units" is read as two, as its base (VG4). |
| 176 | Release a Beast. A random Frenzy Unit summoned, then forced attacks on random enemy Units (§6.3) until it dies, leaves or no enemy Unit is left (a cap of `LIBRARY_CAP` attacks bounds it). |
| 177 | Malene. Heroic (E3) with four options and Mighty when played by Flashback (E9). Light Ribbons and Shadow Tendrils: 4 hits of 4 on random enemy Units, on the field or in the opponent's hand (a hand Unit's Health is its card's; one destroyed in hand is discarded), then the survivors are Frozen (in hand: Frozen as it lands) or gain Fragile. Wicked Escapade: Reborn, and a Discover of the other three options, which runs at her Death. Radiant adds Disenchant (E7). |
| 178 | Manor Attendant. Disciple of #177 Malene; Epic and tagged Disciple (VG1). Its Death lowers the cost of the Malene it added, wherever it is. The graveyard branch: enemy Unit cards cost (1) more (Radiant (2)) during the opponent's next turn. |
| 179 | Miho Main. Disciple of #38 Miho. Summons a #19 Minion's Foot. Mighty branch: a random Unit summoned Dormant (`dormant_target`) instead, and Miho gets an alternate skin, a look only (the look-and-sound part). |
| 180 | Minion Miner. Aura: its controller's Minions have +3/+3 (Radiant +6/+6). Activate (Radiant: Activate 2): a random Minion (VG2's odds); Radiant's "Lucky 1" rolls that draw with Lucky 1 toward the rarer Minions. |
| 180.1 to 180.4 | Minions. Death: their controller gains the Credits. Captain's aura: its controller's other Minions +1/+1. |
| 181 to 184 | Minion Trickle, Wave, Cave, Tower. Wave's 33% is one roll. Tower: one layered summon of three Minions (`summon_pile`, R1842000, R7776005), which needs no E25. |
| 185, 186 | Armory: a **Unit** (VG1). Aura: its controller's Units, itself included, have Armor +2 (Radiant +4, R7776006), and each is Immune to damage while a friendly Unit stands in the same lane as this Armory (E30); while its controller has 3 or more Armories, their hero is Immune to damage. Death: a random Minion. |
| 187, 219 | Halcyon Fold, Sovereigns Rise. Cost (1) less for each turn of the game so far (`Script.cost`, the game's turn count). Their summons go where each fits (E24: Blackclaw in lane 3, Ghostwing in 2 or 4, the rest left to right); one with no legal zone is skipped. "Radiant summons": every summon Radiant. |
| 188 | Ghostwing. Played only into lane 2 or 4 (E24). Death: the Unit credited with destroying it (`kill_credit`) becomes Radiant. |
| 189 | Blackclaw. Tribute 3; played only into lane 3 (E24). "Damage dealt also burns": each hit it deals Burns its target by that amount too (E30). Attacks down its lane at each end of turn (E23). |
| 190 | Deal with the Devil. A **Spell** (VG1) with Cast on Discard (E2) and "End of turn: Discard this" (a hand trigger, E14). Its four options: one at random ("{Random outcome}"). Metal Flesh: its controller's hero Health is set to 1 and gains Armor 15 (Radiant 30). Midas's Touch: its controller's Units become Radiant and gain Fragile (Radiant: every card of theirs becomes Radiant). Crowdsourced Help: S #147.2 Wardrum Blob summoned, whose each helpful act after the first has a 20% chance (Radiant 10%) more each time to be a harmful one. Payday Loan: max mana set to 8 (Radiant 10), then one less at the end of each of their turns (E15). |
| 191 | Vain Crystal. Losecon, with its win piece (R7053000). Can't attack. Cry: its controller chooses an Infusion: none, 40%, 80% or all of their hero's current Health lost (rounded down; "all" is Losecon: it loses them the game), and the Crystal takes that level's stats, Armor and keywords. Activate: casts #191.1 or #191.2 (the none level), both (40% and 80%), or both with Activate 2 (all). |
| 191.1, 191.2 | Rupture Cascade and Halcyon Missiles, **ours**, a reading the owner ratified (VG4): 2 damage to every enemy Unit (Radiant 4); 1 damage to a random enemy 3 times (Radiant 6). |
| 192 | Call to Chaos (Vain Edition). Its Call to Chaos tag comes with its table (R5698000: every tagged card names a Call to Chaos table in the engine), which slice VG-V writes; the foundation leaves it off. One of its ten at random (Radiant: three different ones). 1: #191 summoned at the 40% level with no Cry and no health lost. 4: the hand size 15 (`set_hand_cap`), then #45 to #48. 6: #149 or #189 into lane 3, the card there exiled first. 7: Traces whose cards always cost (0). 8: #192.1 or #192.2. 9: grants Disenchant, and each later Disenchant of its caster's casts a random Call to Chaos 25% of the time. 10: a random Call to Chaos card of any set, cast. |
| 192.1, 192.2 | Vain Golem: after each attack, its Death summons one Minion more and it gains Lucky +1. Glory Golem: whenever it attacks, a random backrow Item summoned (Radiant: Radiant). |
| 193 | Call to Chaos (Glorious Edition). As #192, its tag and table slice VG-T's. 1: a random Heroic card made Mighty (its terms held met) costing (0). 3: two random Disciples costing (0). 4: random backrow Items into every open backrow zone. 7: a Cast of a random Vainglorious card costing (5) or more. 8: a random Quest (as #122) and S #6 Tylannt to hand. 9: Crit +10 on its caster's cards for good, and each crit of theirs casts a random Call to Chaos (bounded per action). |
| 194 | Diamond Hands. The first time each of its controller's Units would be dealt damage that takes it below half its max Health, rounded down, that hit is cut to leave it at half and its controller gains 1 Credit (Radiant 10); once per Unit while it stands (E30). Radiant: Draw 1 is its Cry. |
| 195 | Black Hands. A **Field Trap**. It reveals as the opponent plays their second Unit in a turn; from then, the first two Units the opponent plays each turn attack each other (the second attacks the first, a forced attack, §6.3) as the second lands (E31); Radiant gives both Fragile first. The turn it reveals, those two fight at once. |
| 196 | Certified Throwcon. Cry: a #116 Contraption into each backrow zone beside it (if open), each with Durability 3. Aura: each Unit or Field Spell its controller plays is replaced, as it is played, by a #114 Scout Trap with Stack and Flexible (E32; Radiant: Radiant, and "Activate: Tribute this"). |
| 197 | Tempo Discard. Start of its controller's turn: a random hand card discarded. End of turn: a hand card its controller chooses gains Cast on Discard for good (E14). Radiant: Lucky 2. |
| 198 | Stinky Coder. Cry: the highest-cost hand card (ties: leftmost) discarded and remembered; Death: 3 copies of it (Radiant: Radiant). |
| 199 | A Dance with Fate. Aura: its controller's Units have Crit +50 (Radiant also Lucky 1). Whenever a crit roll of theirs misses, their hero takes 1 damage, then 1 more for each miss after (counted on it). Activate: Tribute it. Quest: 3 crits in a row (a miss resets the count). Reward: its aura's Crit becomes 100. |
| 200 | In Pursuit of Arcane Dust. Aura: its controller's leftmost hand card has Disenchant (E7), whose effect is the line for its type. "A random (1) cost Spell" is cast (a Cast, R452); "a coin" is The Coin; "anything else" (none is left, the five types being all) never happens. Quest: 12 Disenchants (Radiant 8). Reward: an Activate, once a turn, that moves the opponent's leftmost hand card to its owner's graveyard as a Disenchant with no effect for anyone. |
| 201, 202 | Learning to Spell, Paper Weights. Each 3 (Radiant 2) Units its controller's Spells (Paper Weights: anything of theirs) destroy: Spell Damage +1 (a Lucky +1, every card of theirs) for good. Activate (once a turn): a random damaging Spell (a luck-based card, E19). |
| 203 | Snom Bunny Water. A Unit it destroys is summoned again on its caster's side, a fresh copy of its card, Radiant as it was (R7773000). |
| 204 to 208 | Fireball, Pyro Blast, Crackle (2 to 6, one luck-based roll; Radiant 4 to 8 with Lucky 1), Lightning Bolt (Overload (1)), Rolling Fireball (8 to a Unit; the excess over its Health goes to the enemy Unit in the lane to its right, and on, E30). |
| 209 to 213 | Ranks (VG2, E29). #209: when a Unit attacks a Unit, the lower rank is destroyed before combat; a tie is won by the Unit of #209's controller, or at random between two of the same player's. #211: at its controller's end of turn, a Nerf on their highest-ranked Unit (ties: leftmost) and its rank −1, a Buff on each other Unit of theirs (Radiant: 3 Buffs) and its rank +1. #212: the rank of its controller's last played card is kept; a card played at a lower rank (Radiant: lower or equal) is made Radiant. #213 has the four auras at once, and its own BOOST. |
| 214 | Capacitor Plate (v5's #92, the list's second #12). Tradable. Its controller's heals heal 50% more (Radiant 100%), rounded down; a Unit of theirs healed by 1 or more gains Rush until end of turn (Radiant: Rush and Windfury). |
| 215 | Frozen Through Time. A staged quest: Cry adds #215.1; each stage's quest is "cast that Winter"; the first two rewards add the next Winter, the third Tributes it and summons #215.7 Fimbulwinter into its zone. Radiant: the Winters and Fimbulwinter are Radiant. |
| 215.1 | The First Winter. Every other card in its caster's hand becomes #215.5 Permafrost (Radiant: Radiant). |
| 215.2 | The Second Winter. A Cast of #215.4 Coldsnap for its caster, then 3 #215.6 Hrimthurrs (Radiant 1) on the opponent's side. |
| 215.3 | The Third Winter. "Freeze your hero": its caster can take no action until the end of their next turn (that turn is passed; E11); their hero is not Frozen as a Unit is ("this does not make other cards able to freeze heroes"), and the look is a frozen portrait. Radiant: every enemy permanent Frozen too. |
| 215.4 | Coldsnap. Every permanent of its caster's Frozen for a turn and given Brittle 2 (Radiant 1). |
| 215.5 | Permafrost. (10). In hand, at its holder's end of turn, its cost goes down by 1 (Radiant 2) for good. Freeze a permanent forever (R1848000). |
| 215.6 | Hrimthurr. A **Unit** token (VG1). Can't be Frozen. Armor +2 (Radiant +4) for each Frozen permanent on the board. End of its controller's turn: Freezes a random permanent, either side (Radiant: an enemy one). |
| 215.7 | Fimbulwinter. Indestructible. Activate (once a turn): #59 Frostburn and a Hrimthurr summoned (Radiant: Radiant Frostburn and two). Activate (once a turn): a random card (Radiant two) of the opponent's hand becomes Permafrost, and #215.4 Coldsnap is cast for the opponent (E10; Radiant: Radiant). |
| 216 | Superscout 2000 (the list's second #115). Activate: a #115 Scout Mine or #114 Scout Trap, its controller's choice, summoned face-down. |
| 217 | KY's Archive (the list's second #118). E17: three cards of the pool's sets whose shipped history holds 3 or more changes to their text or numbers (a change every card met at once, a `--rule` patch's, is not counted), then three of that card's past versions whose effects differ, the card added as that version (`past_ids_of`; Radiant: Radiant). |
| 220 | The Forgotten (the list's second #198). Disenchant (E7) and "Summon when Discarded", read as Cast on Discard (E2): a Unit cast from the graveyard into an open zone. When Disenchanted: the opponent discards 2 random cards (Radiant 4). End of its controller's turn: a card in their graveyard exiled (the oldest). Death: Core #40 Echoes of the Forgotten, the Field Spell of that name, summoned into an open backrow zone (Radiant: Radiant). |

## VG3. The engine surface

The names, argument shapes and fields below are what every card script codes against. A part may add private
helpers; it may not rename these. "Exists" points at code on `main` today. Every new state field is an
`Option` skipped when `None`, so no game without a Vainglorious card hashes differently.

### E1. Crit (#5865) — done, on `main` (R5865000 to R5865003)

- `Keyword::Crit { n: i32 }`, `KeywordKind::Crit = "Crit"`; catalog `{ "kind": "Crit", "n": X }`. Numbered
  (`NumberedKey::Crit`, more is better), summed across sources as Armor and Lucky are
  (`tuning::sums_across_sources`), in `LAYERED_NUMBERED_KEYWORDS` and `PRINTED_NUMBERED`, the catalog
  check's numbered list and the keyword line order (after Pierce).
- `crit.rs`: `crit_on` (the summed Crit through the layers, 0 without), `crit_chance`, and the crate's
  `settles_crit` and `rolls_crit`; `CardInstance.crit_spent: Option<i32>` (Bad Luck Protection's count),
  cleared by `zones::reset_instance`.
- `DamageFlags.crit: Option<bool>`: a sure crit (only `Some(true)`); `DamageFlags.crit_rolled` (not
  serialized) marks a settled hit so its continuations never roll again.
- `damage.rs` `land`: the roll after the no-instance checks and before the own-turn redirect, re-entering
  with the result (twice the amount, `ignore_armor`).
- `GameEvent::Damage.crit: Option<bool>` (only `Some(true)`), a client cue `as_rules_read` drops.
- `CRIT_SURE_AT: i32 = 100` and `CRIT_MULTIPLIER: i32 = 2` in `config.rs`; the glossary row.
- The client's keyword mark `CT`, visual and glyph (`keywordMarks.ts`, `keywordVisuals.ts`, `KeywordFx.tsx`,
  `keywords.css`, the hand-written `Keyword` union in `wire/catalog.ts`) and its Chinese term, also on this
  branch (the fragment `the-crit-keyword-s-mark.json`, `--visual`).
- Owed by the set's look-and-sound part: the "!" on a crit's damage number. Owed by the first Crit card: the
  AI's keyword weight (`KeywordWeights::of` names no Crit, so the AI prices it at nothing) and its scene
  tests.

### E2. Cast on Discard (#5865) — done, on `main` (R5865010)

- `StaticFlags.cast_on_discard: Option<bool>`, printed "Cast on Discard" (catalog text, as Cast on draw);
  fused as any quality (`fuse.rs`).
- `discard_cast.rs`: `casts_on_discard(state, card)`, `offer_discard_cast` on the card's own `discarded`
  (offered beside the summon watches in `triggers.rs`), a queued entry `DISCARD_CAST = "@discardCast"`
  (`triggers::queue_discard_cast`) and `run_discard_cast`, which casts it from the graveyard through
  `resolve::cast_card` with `CastOptions.from_discard` (`PlayRun.from_discard`, no play as a cast on draw).
- `CAST_ON_DISCARD_ACTION_CAP` in `config.rs` (`LIBRARY_CAP`, as `CAST_ON_DRAW_ACTION_CAP`), counted on the
  frontier (`Frontier.discard_casts`).
- A Spell's numbers under Cast on Discard are its `cry` numbers; no new `ParamRead` is needed until a Unit
  prints a "Cast on Discard:" line of its own.
- Owed by the first Cast on Discard card: its glossary term (`crates/shared/data/glossary.json`, §6.2, with its
  Chinese term), which takes the §6.2 row out of the web's rules-only rows (`apps/web/src/cards/rules.test.ts`
  `RULES_ONLY_ROWS`).

### E3. Heroic (#5865) — done, on `main` (R5865020)

- `heroic.rs`: `MIGHTY = "mighty"`, `heroic_modes(&OPTIONS)` (the card's `ModeDecl`, its options then
  `MIGHTY`), `as_declared` (read by `play_choices::declared_modes`: `MIGHTY` alone on an Embiggened card,
  the rest otherwise), `mighty(ctx)` (`ctx.embiggened`) and `heroic_options(ctx, &OPTIONS)` (every option
  when Mighty, else the declared one), in reach through the prelude.
- No new play field: the Mighty play is the embiggen play (`embiggen: true`), so `legal_actions`, the
  refusal, the AI's enumeration, the view's `embiggenCost` and the client's embiggen choice all serve it.
- R5865400 to R5865403 (the v5 Heroic cards): `StaticFlags.mighty` (`heroic::MightyTerms`: `tribute`,
  `discardHand`, `unlucky`, `letters`, `eitherPlayer`), `CardInstance.heroic` (`HeroicMemory`: hand
  progress, then the options kept), `PlayerState.unlucky` and `unlucky.rs` (`unlucky_count`), the cues
  `heroicOption` and `unlucky`, `CardView.heroic` and `UnitView.heroic` (`HeroicView`), and for scripts
  `heroic_option_effects`, `option_cue`, `has_option`, `granted_by`, `keywords_by_option`, `mighty_open`,
  `spells`, in the prelude.
- Owed by the cards: the card-text lint (`tests/cross/card_text.rs`) names "Embiggened (+N):" for an
  embiggen card's dearer version, so the first Heroic card teaches it "Mighty (+N):" for a card declaring
  `MIGHTY`; the client's labels for the options (`modeText.ts`); the "Heroic" glossary term (§6.3), which takes
  the row out of the web's `RULES_ONLY_ROWS` and must not match inside "Heroic Power".

### E4. What the v5 cards needed, by owner — done, on `main`

Each piece below was one the engine on `main` lacked on 2026-12-14; wave 0's Engine A, Engine B and Heroic parts built
them. A card that needs none of them is built from what exists (the list after the tables). Piece codes
(A1, B2, H3, …) are what VG5's slices and the §8.16 rows' Engine cells cite. Every new state field is an
`Option` skipped when `None`, and every number a named constant (CLAUDE.md rule 9).

**Engine A: damage, combat and the board.**

| Piece | What | Cards |
| --- | --- | --- |
| A1 | A per-hit cap: a hit takes at most N% of the target's max health (§4.4 step 3), Units and hero | #9 |
| A2 | A hero damage cut, N% less after Armor | #7 |
| A3 | "Damaged on turn" trackers for Units and the hero (took no damage since your last turn) | #10, #11 |
| A4 | Attackable only by a rarity (an attacker's catalog rarity) | #4.1 |
| A5 | A hero max-health aura (Hearthstone's aura rule when it ends) | #5 |
| A6 | A hero Immune to Spells aura, and "the first Spell your opponent plays each turn is countered" | #8 |
| A7 | A percent heal multiplier beside `heal_multiplier_of`, and a heal watcher (a Unit healed; Lifesteal healed in all) | #29, #214 |
| A8 | A Trap that reveals on an opponent's damaging Spell; the catalog's `dealsDamage` (R1748001) classifies, and R1859005's pool filter already reads it | #6 |
| A9 | **Activate Attack** (VG2): an Activate that spends an attack | #35 (#36 summons it), #63 |
| A10 | N attacks a turn ("can attack 6 times", replacing Windfury's count) and escalating attacks (each attack +15% of the base) | #72, #69 (Devastation Flail) |
| A11 | Churnwalker's chains as an aura: shipped S+ #7's `chain_units` (R3554007), plus "twice the damage" and the Armor-first split | #61 |
| A12 | Delayed attack damage (set aside, dealt at its controller's next turn start) | #66 |
| A13 | Chaining of a Unit's attack damage to adjacent Units (S+ #38 Arc's `chain_lightning`, R3554006, on a hit) | #67 |
| A14 | Kestrel's path (the lane's enemy zones then the hero) | #63 |
| A15 | A Unit that takes three unit zones | #71 |
| A16 | An Equip that leaves the host a Field Spell with Animated on your turn; and "transform a Unit into a Field Spell with Animated on your turn" | #22, #23, #80.4 |
| A17 | "Your first attack each turn" rider: +N damage, a sure crit (E1's `DamageFlags.crit`), keywords for that combat | #28, #42 |
| A18 | A crit watcher: "this unit's crits Freeze their target" | #72 |
| A19 | An Activate's damage raised by its controller's Spell Damage ("Affected by Spell Damage") | #53, #55, #57, #58 |

**Engine B: hand, time and the rest.**

| Piece | What | Cards |
| --- | --- | --- |
| B1 | A per-card hand reveal beside `revealed_hand.rs` (cards in hand now, not later draws) | #31, #41 |
| B2 | "Your next card has Lucky +N": a next-play rider granting Lucky, summed | #19 |
| B3 | Marked-to-steal hand cards (stolen at the marker's next turn start) | #38 (Shingetsu) |
| B4 | "A turn sooner": every countdown of the controller's effects moves a turn closer | #38 (Unguarded) |
| B6 | A generated card stamped with numbers (cost, damage, heal) from a Unit | #62, #62.1 |
| B7 | Play (cast) a copy of the last Spell or Unit you played, at a price; the last-played record exists (S #18.2 BALTHASAR, FvH #139) | #81.4 |
| B8 | A random effect fixed when a card is made and printed on it | #75, #80 to #80.5 |
| B9 | Fusatron's exile aura (low-cost permanents exiled as they stand) and fuse-from-exile at end of turn | #80.5, #80.6 |
| B10 | Viola's note tracking (the last 3 Notes played) and Power Ballad's four songs | #54, #54.1, #54.2 |
| B11 | DC Glitch's lose-the-game and hero immunity for the opponent's next two turns (`make_hero_immune` covers one turn) | #82 |
| B12 | "Improved by Spell Damage" for a number that is not damage (a cost step, a cost limit, a count) | #59, #60, #65 |
| B13 | A random card that shares a tag with a given card (transform, and Discover) | #87, #87.1, #89 |
| B14 | A Tribute-card pool (cards that print a Tribute cost) | #70 |
| B15 | Mechanic Break's options: Discover from either exile, a card from anywhere weighted to rare ones, unlowerable hero Armor, infinite luck | #80.3, #80.5 |

**Heroic: Mighty beyond mana.**

| Piece | What | Cards |
| --- | --- | --- |
| H1 | A Mighty premium of Tribute N | #44 |
| H2 | A Mighty premium of discarding your hand | #54 |
| H3 | A conditional Mighty: Unlucky N times while in hand, with Unlucky outcome tracking (a luck-based card's final result below its best) | #38 |
| H5 | A conditional Mighty: a card whose name and text hold M, O, U, S and E played while in hand (Radiant: by either player) | #69 |
| H6 | Options that grant keywords, text or Activates (and the options' own effects, with Engine A and B's pieces) | #38, #44, #54, #69 |
| H7 | Coronation's assistants (cards of our design, as M+ #1 Bob's Plan's); retired by the complete list (#7753), Coronation adding a Disciple (E5) instead | #91 |

**What exists, by card** (no new piece): #1 `destroy_all`, `discard_hand`; #2 `draw`, `cost_mod`; #3 Cast on
Discard (E2); #12 an Armor aura, `freeze`; #13 `summon`, `forced_attacks_on`; #14 `bounce`, `set_radiant`,
`gain_keyword_for_good`; #15, #21 Durability, `grant_keyword`; #16 `allure_unit`; #17, #24 `afterAttack`,
`allyAttack`, `buff`; #18 R5238002's either-side play, `sacrifice`, `adjacent_to`; #20 `give_units_attack`;
#25 `forced_attack_random`; #26, #27, #33, #68 Crit (E1); #30 `exile_adjacent_to`, a random Trap's summon
(S+ #4); #32 `heal`, `gain_hero_armor`, `refresh_mana`; #34 `grant_for_turns`; #36 `summon`, `freeze`,
`allure_unit`; #37 `cast` of S #157, an Indestructible condition (S+ #121's); #39 Flashback; #40 `sacrifice`,
`damage_random_enemies`, Dormant (R1839001); #43 `freeze` (`forever`, R1848000); #45 to #48, #50, #51
`set_hand_cap`, `hand_cap_of`, GIGA, Lucky; #49 `fuse_generated`; #52 a tag pool, a conditional keyword aura;
#56 `cast` of Classic #3; #64 `discover_from_catalog` with R1859005's `dealsDamage`; #73, #74, #76 `cast_new`,
`burn`, `toxic`, `freeze`, `vanilla`, `allure_unit`, Starship Piece; #77 `steal`, `delay`, `give_control`;
#78 to #78.3 `lose_max_mana`, `destroy_adjacent_to`, `damage_all`; #79, #79.1, #80 to #80.2 Catalyst and
Prime (`shuffle_card_into`); #81, #81.1 to #81.3, #81.5 `summon`, `refresh_ability`, `make_hero_immune`,
`fill_board_random` among the friendly dead (FvH #180's record); #83 the perfect card (Core #97); #84
`lose_keyword`, `grant_keyword`; #85, #86 an opponent's-Spell watcher, GIGA; #88, #90 a tag pool, `summon`
of backrow cards.

### E5 to E32. What the complete list's cards need, by owner

Checked against the engine on `main` on 2026-12-16. Each piece is one the engine lacks; a card that needs none is built
from what exists (the list after the tables). Piece codes are what VG5's slices and the §8.16 rows' Engine cells cite.
Every new state field is an `Option` skipped when `None`, every number a named constant (CLAUDE.md rule 9), and every
rule the spec does not decide a ruling note in its owner's issue block with a proving test (rule 3). The owners:

- **Part 3** (#7760): the list's three mechanics and the Mighty pieces beside them (E5 to E9).
- **Engine C** (casts, hand and time), **Engine D** (generated cards), **Engine E** (Credits and shops), **Engine F**
  (lanes and stacks), **Engine G** (ranks) and **Engine I** (damage and play rules): one sub-issue of #7753 each,
  launched beside the slices. A slice whose piece is not on `main` yet waits for it, or builds the card's other text
  first.
- **Done on `main`** (v5, wave 0): A1 to A19, B1 to B15, H1 to H6 (E4; H7's assistants are retired), which the new cards reuse: A9 Activate Attack
  (#4.4, #172), A7's heal watcher (#118), B1's per-card hand reveal (#114, #115), B10's notes (#124).

**Part 3 (#7760): the mechanics.**

| Piece | What | Cards |
| --- | --- | --- |
| E5 | **Disciple** (VG2): the tag's "Disciple of X" Cry with its Mighty branch; "X is Mighty" read in hand or on the field; "Add X to your hand" takes X from the deck, else the graveyard, and makes one only when neither holds it | #96.2, #97, #107, #123, #124, #178, #179; #91, #96, #193 add Disciples |
| E6 | **Once Per Game** (VG2): a printed line, the effect once a game per player and definition; the shipped once-a-game cards' balance fragment | #98 |
| E7 | **Disenchant** (VG2): the player action (intent, refusal, `PendingChoice` where needed, view, the client's drag, the AI's legal moves), a card's Disenchant effect, a granted Disenchant ("your cards have", "can be") and a watcher on Disenchants | #99, #119, #133, #170, #177, #192, #200, #220 |
| E8 | **The Mighty look**: a Mighty card drawn yellow in hand and on the field (`CardView`/`UnitView.heroic` already says so) | every Heroic card |
| E9 | **More Mighty terms** beside `MightyTerms`: N Books cast this game, played by Flashback, an empty deck, always | #96.1, #106, #177 |

**Engine C: casts, hand and time.**

| Piece | What | Cards |
| --- | --- | --- |
| E10 | **A Cast for the opponent**: `cast_new`'s caster may be the opponent (`CastHow` gains the caster), its choices theirs | #142, #215.7 |
| E11 | **A frozen hero**: its controller passes their next turn (no action until it ends: the turn is passed, not skipped, so its start- and end-of-turn effects still run) | #215.3 |
| E12 | **Hand growth**: a hand card's start-of-turn buff of itself (`hand_triggers` with a buff that lands in hand), and "grow a turn sooner" for each card burned from an overfull hand | #150, #154 |
| E13 | **Traces** (VG2): a hand card's end-of-turn transform into a random card of a rarity that passes the text on until played (Book of Wildfire's `swapsBook` generalized to a rarity pool), an "X" cost that cannot be paid as itself, and a cost of (0) kept through the transforms | #155 to #161, #192, #218 |
| E14 | **Granted Cast on Discard** (a hand card gains E2's flag for good) and a hand card's "End of turn: Discard this" | #190, #197 |
| E15 | **Set max mana** to a number (`change_max_mana` is a delta) and lose one at each of its player's turn ends | #190 |

**Engine D: generated cards.**

| Piece | What | Cards |
| --- | --- | --- |
| E16 | **"Better in every way"**: a Unit pool relative to a given Unit (cost +1, more Attack and Health, more `loc`, a higher rarity where one exists) | #112 |
| E17 | **A patch-history Discover**: the cards whose shipped history changed their text or numbers 3 or more times, and their past versions whose effects differ, added as that version (`past_ids_of`, `PastPool`) | #217 |
| E18 | **Craft an Item**: True Craft a Card's crafting (`subsystems/craft.rs`) over the Item kinds, each step one of 5 offers, its cost among them | #95 |
| E19 | **Two pools by what a card reads**: "cards that benefit from Spell Damage" (non-token cards whose script reads Spell Damage: `dealsDamage` Spells and the cards whose text names Spell Damage) and "luck-based cards" (non-token cards whose script rolls with luck, `lucky_on`), each a named function and a `POOLS` row | #104, #105, #170, #201, #202 |

**Engine E: Credits and shops.**

| Piece | What | Cards |
| --- | --- | --- |
| E20 | **Credits, more**: a percent Credit multiplier beside `add_market_credits`; Credits per player at turn start and per Unit destroyed while an aura holds; Marketplace offers from a pool an effect sets (Items, Vainglorious cards, one Item guaranteed, Items 25% cheaper), for one or both players, beside `MARKETPLACE_TABLE`; a watcher on "a resource other than mana gained" (Credits, Jade, Resources, yuan, gold) | #109, #120, #121, #133, #172, #192, #194 |
| E21 | **The item shop**: the night market (`subsystems/night_market.rs`) with gold, an Items-only offer, a fixed Reforger at 5 gold, and a barter (sell a hand card for gold) | #101 |
| E22 | **ICE's pack**: a card pack of a set opened in game (§14.3's slots and rarities as engine constants: the engine cannot reach `jackioh-shared`'s economy, rule 4), pity from 0 with a bump, its contents summoned; each opening recorded on its opener's side, and the server's grant of a ranked winner's packs to their collection as a pack opening grants them (`crates/server/src/economy/game_packs.rs`, R7769024 to R7769026) | #98 |

**Engine F: lanes and stacks.**

| Piece | What | Cards |
| --- | --- | --- |
| E23 | **Attack down this lane** at the end of each player's turn: one hit on the enemy Unit across, else the backrow card in the lane, else the hero, ignoring Taunt, Can't attack and Can't Defend | #149, #189, #192 |
| E24 | **Lane-bound plays** ("can only be played in lane 3", "in lane 2 or 4"; `legal_zones_for`) and "where each fits best" for a many-card summon | #187, #188, #189, #219 |
| E25 | **Stacking, more**: a Field Spell or a token a Unit may be Stacked on (`stack_onto` onto a non-Unit), damage taken as it is Stacked, a Stacked Unit's "is attacked" watcher, and a summon Stacked onto a summoned Unit | #151.1, #153.1, #196 |
| E26 | **Tripwires**: a mark across a side's unit row or backrow that Locks a zone after the opponent plays a card into it (`lock_played_zone`) | #127 |
| E27 | **A linked pair**: two Units each destroyed when the other dies (`remember_onto` and a death watcher, as a public effect) | #169 |
| E28 | **Lyra's lanes**: a move to any open zone of either side's unit row; a lane sigil for N turns (damage to enemies, heal to allies, at each end of turn); a bulwark that Vanillas the cards in the zones around a card for N turns, ended when it does | #106 |

**Engine G: ranks.**

| Piece | What | Cards |
| --- | --- | --- |
| E29 | **The rank system** (VG2): a card's natural rank drawn 1 to 10 when first needed and kept (`CardInstance`), BOOST while a ranked Field Spell stands, a rank's bonus effect from a config table (rank 0 to 10, past 10 as 10), a fight by rank before combat, rank shifts, the last played rank's memory; its client badge | #209 to #213 |

**Engine I: damage and play rules.**

| Piece | What | Cards |
| --- | --- | --- |
| E30 | **Damage rules** (§4.4): a hit stopped at half Health once per Unit (#194); Immune to damage while a friendly Unit shares a lane with a given card, and a hero Immune while N cards of a name stand (#185); damage that also Burns (#189); Armor against attackers from a lane and the lanes beside it (#162); Armor while the zone across is empty (#132); a Spell's excess damage passed to the Unit on the right (#208) | #132, #162, #185, #189, #194, #208 |
| E31 | **Black Hands**: a Field Trap that reveals on the opponent's second Unit in a turn, and the first two Units a player plays each turn made to attack each other as the second lands | #195 |
| E32 | **A play replaced**: while an aura holds, a Unit or Field Spell its controller plays is replaced as it lands by a given card (a Scout Trap with Stack and Flexible) | #196 |

**What exists, by card** (no new piece; the pools are VG2's, each written by its slice): #4 `summon` of #4.1 to #4.5
(C+ #19's lanes); #4.2 a forced attack (§6.3) on the autopilot's best-ranked target (`forced_attack_best`, R7780002); #4.3 a coin flip, `add_to_hand`;
#4.4 Activate Attack (A9), `shuffle_card_into`; #4.5 `add_jade`; #92 an aura of `give_units_attack`, a keyword aura,
Crit (E1), Brittle; #93 Spell Damage, a first-damaging-Spell watcher, `bounce` with `cost_mod`; #94 keywords; #97, #97.1
`add_to_hand`, `summon_for_opponent`, a lasting start-of-turn delay, `plays_on_either_side`, a Fruit pool; #97.2
`discover_from_catalog` twice and `fuse_cards`, Temporary; #99, #100, #102, #128, #138, #139 `add_random_from_catalog`
with `cost_mod`, Combo (`cards_played_this_turn`), Temporary; #103 an aura on itself from Spell Damage; #104, #105
`add_player_modifier` (`SpellDamage`, `never`), a player Lucky; #108 Durability, Immune this turn; #110, #137, #207
Overload (`next_turn_mana`); #111 `cast` of #14; #113 S+ #61.1's stage made public; #114, #115 Traps, B1's reveal, the
Pareto scorer; #116 `discover_from_catalog`, `fuse_cards`; #117 `allyAttack`, `add_player_modifier` this turn,
`damage_random_enemies`; #118 A7's heal count, `set_radiant`; #119 Flashback (`graveyard_play.rs`), E7; #122 a Quest pool,
`summon`, `run_cry`; #123 `summon` of Core's Sheep Token, a forced attack, `vanilla` in hand; #124 B10; #125
`allure_unit` on `whenAttacks`; #126 `summon` of Items, `lock_lane`, `delay`; #129, #130 Float, Unlucky; #131 a keyword
aura; #134 a conditional keyword aura, `transform`; #135, #152 Durability, `ActivationCost`; #136, #140 pools, Brittle;
#141 to #147 `plays_on_either_side`, `summon_for_opponent`, `gain_market_credits`; #145 `cost_mod`; #148 an end-of-turn
count, `transform` on the turn count; #151 `summon` into a chosen enemy zone; #153 `afterKill`, `summon` into a zone;
#161 `discard_hand`; #162 `move_to_lane`, `damage_all` of a lane; #163 to #168, #173, #174 pools, `summon`, `run_cry`;
#171 S #163's shape; #176 `forced_attack_random` in a loop; #179 `dormant_target`; #180 to #183 the Minion pool; #188
`kill_credit`, `set_radiant`; #190 `set_health`, `gain_hero_armor`, `set_radiant`, Fragile; #191 `lose_health`
(Losecon), a Choose one, `cast_new`; #192, #193 Call to Chaos (S #150, #151's shape); #197 a random discard; #198
`remember_onto`, `add_copy`; #199 a crit watcher (E1's `Damage.crit`), quests; #203 Core #49's copy; #204 to #206
`deal_damage`, a luck roll; #215 staged quests; #215.1 `transform` of the hand; #215.4 `freeze_all`, `give_brittle`;
#215.5 a hand end-of-turn `set_cost_mod` (Classic #29's); #215.6 a Frozen count, `freeze` of a random permanent; #216
`summon` of a Trap; #220 Cast on Discard (E2), E7, `exile` from the graveyard.

### E5 to E9 as built: Disenchant, Once Per Game and Disciple (#7760) — R7760000 to R7760022

- **Disenchant** (R7760020, R7760021, R7760022): `Keyword::Disenchant` (`{ "kind": "Disenchant" }`), read through
  the layers as Tradable; `disenchant_hand_aura()` for "Your cards have Disenchant". The action
  `{ type: "disenchant", instanceId }` (`disenchant.rs`, `why_disenchant_refused`) and the public `disenchanted`
  event; "When Disenchanted" is a graveyard trigger on `GameEventType::Disenchanted` matching itself
  (`disenchanted_card`), "When you Disenchant" any trigger on it. `CardView.disenchantable` and
  `disenchantReason`; the AI's candidates after its Trades.
- **Once Per Game** (R7760000): `once_per_game(ctx, ID, effects)` and `once_per_game_spent(state, player, id)`
  (`once_per_game.rs`), one mark per player per catalog id; `CardView.oncePerGameSpent`.
- **Disciple** (R7760010, R7760011): `Tag::Disciple`; `heroic_mighty(state, player, id)` and
  `add_wherever(AddWhereverArgs { def_id, radiant })` (`disciple.rs`). A Disciple's script names its Heroic id.
- **More Mighty terms** (E9, R7760030): `MightyTerms` gains `books`, `flashback`, `emptyDeck` and `always`, each
  opening the Mighty play at the normal price (`heroic::mighty_open`).
- Shipped cards (fragment `vainglorious-mechanics-on-shipped-cards`): Temporal Rift prints Once Per Game,
  Travertine Stack has Cast on Discard (R7760001).

## VG4. What the owner ratified

**The owner ratified every reading below on 2026-12-20 (#8435, R8435000), closing #7316.** Each stands as Vainglorious's
ruling of record, Healing Flask casting Classic #3 Book of Heal for "Book of Healing" (R5865659) among them. A
designer's later answer that differs is an ordinary balance patch to that card, with its own fragment and ruling.

Carried from #7316 (v5's questions) where the complete list did not settle them, and the complete list's own.

1. **Text the list names but never writes**: **Book of Healing** (#56 Healing Flask): still no card; read as Classic #3
   **Book of Heal**. **Rupture Cascade** and **Halcyon Missiles** (#191 Vain Crystal): ours, #191.1 and #191.2 (VG1): 2 damage to every
   enemy Unit (Radiant 4), and 1 damage to a random enemy 3 times (Radiant 6) (R7776004).
   **Echoes of the Forgotten** (#220 The Forgotten) is read as Core #40, the card of that name. **Scout Cam** (#216, #116): read as #114 **Scout
   Trap**. **Sheeple** (#123): Core's **Sheep Token**. **#171 Swear Roll** has only a note: read as S #163's shape (VG2).
2. **The owner's call on ICE** (#98), **decided 2026-12-16** (#7753): "Yes it should act like a "pack" in ranked
   games". After a ranked game between two people, the opener who wins keeps their packs' cards, credited as a pack
   opening credits them (R7769025); the roll stays the game's, pity from 0 (Radiant +5), and the account's pity
   counters are neither read nor moved (R7769026; a designer's later answer is a balance patch).
3. **Types the type line contradicts** (VG1): #131 Brazen Billy, #185 Armory and #215.6 Hrimthurr Units; #190 Deal with the
   Devil a Spell; #192.1 and #192.2 tokens.
4. **Tags the rules refuse**: #150 Munion Seed's Fruit (no Field Spell is a Fruit, R1837000) and #151.1 Goo Puddle's Flexible (a Unit's keyword, R3828000) are left off. #192's and #193's Call to Chaos tag waits for their tables (VG2), and #191's Losecon came
   with its win piece (R7053000, `apps/web/src/fx/wins/`), added by slice VG-N.
5. **Numbers the list leaves out or repeats**: #150 Munion Seed's stats (1/1, Radiant 2/2) and its Radiant face (the same
   text as its base); #107 Professor's Pet's rarity (Epic) and its Radiant text; #105 High Rolling Initiate's Radiant
   "spell damage +3" (read Lucky +3); #147 Treant Summoning's Radiant "for your opponent" (read for its caster); #174 Two
   Trick's Radiant "a Roll Locked units" (read two); #140 Scrappy Inventor's Radiant face (only its stats change); #4.4
   Support Mobile Loser's Radiant stats (none printed: 2/2, as its siblings').
6. **Readings that change how a card plays**: #4.2's "Pareto Optimal enemy" (the target the autopilot's trial ranks best, R7780002); #4.3's "spend ICE on the game" (adds #98 or #99); #96.2 Heir made by
   Static Lullaby; #98's "set of the last card you played"; #101's barter; #109's "alternate resource"; #113's Shawarma
   stage; #137's "intelligently" (aimed by declaration, R7774003); #108's "Your Units gain" (later arrivals too, R7774001); #114 and #115's reveal (the judge's optimal cards in the opponent's main phase only, R7774010); #134's Attack (read before auras, R7774004); #149's and #189's lane attack ignoring Can't attack; #154's "excess burned"; #155 to
   #159's "X" cost; #93's "first damaging Spell" (the first it hears, and a copy, R7773002); #203's copy (its caster's, fresh, R7773000); #168's Cries, their choices at random (R7779002); #170's "sometimes" (half the time); #190's random option (its "{choose one}" note read as the
   random outcome its header names); #194's "falls below half"; #200's "anything else"; #209's tie; #211's highest-rank
   tie; #176's "no enemies left" (no enemy Unit, the hero never attacked, R7779005); the rank system's natural rank (VG2).
   Slice VG-M's (#7775): #121 Cull's "destroy" read as Rivershop's kill (R7769002), a Destroy counting nothing
   (R7775006); #148's "past turn 10" read on the game's turn count, every player's turn counted (R7775003); #120's
   shape applied as it enters, its Cry rerolling the open offers (R7775005); the Treants' "your opponent" read as
   their controller's (R7775000).
   Slice VG-S's (#7781): #215's "Survive" met once the Winter resolves (R7781005); "permanent" read as Unit wherever a
   Freeze lands or is counted (#215.4, #215.6; R7781001); #215.6's random Freeze among the Units it would change
   (R7781003); #199's "you" as each crit roll of its controller's cards, its misses counted on it (R7781011); #96's
   Disciples taken from wherever (R7781007).
   Slice VG-N's (#7776): every Minion roll luck-based, at its card's Lucky and its controller's Luck (R7776000);
   #182's 33% one luck-based roll (R7776002); #191's Health lost rounded down, and a Crystal summoned without its Cry
   at None (R7776003); #185's Armor aura on its own Units, itself included (R7776006).
   Slice VG-U's (#7783): #105's and #202's Lucky for the game, a player modifier its cards roll with (R7783000);
   #119's double from the graveyard, before Spell Damage (R7783001); #129's and #130's Unlucky 2, each random Unit
   a luck-rolled pick keeping the costlier (R7783002); #133's lines lasting the rest of the game (R7783003); #200's
   effect for a Disenchant from the leftmost slot, by any grant, and its reward's Disenchant with no effect
   (R7783005, R7783006); #201's "destroy with spells" as a Spell's damage kill, its Spell Damage kept for good
   (R7783007); #202's "you destroy" as the opponent's Units dying, by any cause (R7783008).
   Slice VG-T's (#7782): #107's helpful Books (R7782007); #124's "next Viola" (R7782004); #178's Death reaching Malene
   in hand or deck (R7782002); #179's Dormant for 1 turn (R7782001); #193's crit watcher capped at 5 casts a turn
   (R7782009); #177's hand hits as a Health loss and a landing Freeze (R7782010).
7. **v5's confirmations** (#7316), part 2's settled where the list now does: #44 Catherine's Radiant 4/24, #46
   Midnight Drake's Radiant 2/8, #49 Drake Breeder's Radiant 8/8, #19's Radiant Activate ♾️, #18 Celeste's target zones,
   #25's Radiant aura, #13's Radiant stats, #9's Radiant cap, #50's four Drakes, #71 Mr. Wide's Radiant 15/33.
   From part 2's review (#7759): #69 Yates's letters read in a card's name and text together, as Profe Yates reads
   them (R7759000); #80.3 to #80.5 named "mk1" to "mk3", not the list's "v1" to "v3" (R7759002); #74 and #75's
   Lifesteal rider a 1-damage hit of its own (R5865700); #80.3 and #80.4's "a unit" one of the caster's (R5865963).
8. **Readings #7760 took** (ratified): only Temporal Rift among the shipped cards prints Once Per Game (the
   "first time this" cards are a copy's own stay, R7619000); a Once Per Game card still plays once spent; a Disenchant
   is no discard (VG #198 prints both), costs nothing and has no limit a turn, and a unit token cannot be
   Disenchanted; "Add X to your hand" takes X from the deck before the graveyard.
9. **Slice VG-O's readings** (#7777): #126 Entrench's aura Lock, its Cry Locking its controller's open unit zones and its
   Death opening them (R7777001); #153 Rona's "where it stood", the foe's lane as its fight was declared (R7777000);
   #162 Joule's "for the rest of your turn", back to Defense at its end only if it was in Defense (R7777002); #187's and
   #219's "per turn the game has gone on", the game's player turns, the current one included (R7777003).
10. **Readings #7778 (slice VG-P) took** (ratified): #113 Pound Packer eats on the count every Shawarma Law
   keeps, by the Law's base numbers, and stops at three (R7778000); #198 Stinky Coder's "highest cost" ties go to the
   leftmost card and its copies are Radiant when the discarded card was (R7778001); #220 The Forgotten exiles the oldest
   card of your graveyard (R7778002); #161 Ocean Tracenami adds a Trace for each card discarded (R7778004); #197 Tempo
   Discard's end-of-turn card is chosen, not random (R7778005).

9. **Readings slice VG-V took** (#7784, ratified): #190's harmful Wardrum Blob act casts its pool's least
   helpful card (R7784009), and Radiant Midas's Touch reaches the hand, field and deck (R7784010); #192's "max hand
   size to 15" lands on the game's largest, 14 (R1143), its Disenchant watchers stack to 3 (R7784005), its 40% Crystal
   runs no Cry (R7784008); #192.1 Vain Golem's attack it dies in adds no Minion (R7784001); #213 Ranked Lobby holds
   the four's texts as its own face prints them, with its own BOOST alone (R7784006).

## VG5. The parts and the card slices

**Wave 0 (done, #5865).** E1 Crit, E2 Cast on Discard, E3 Heroic, Engine A, B and Heroic (E4), the renames, and #1 to
#91 with #214 Capacitor Plate built (slices VG-A to VG-J, and VG-W's FX).

**Wave 1 (#7753)**, every card of the complete list, in parts:

1. **Part 1 (#7758): this plan and the foundation.** The ids (VG1), the four new tags, and every new entry's catalog
   entry, §8.16 row, census, fixture row, radiant-audit row, text, sound and FX placeholders, art placeholder and a
   `STUB (#7758):` script; Capacitor Plate moved to #214; #91.1 to #91.4 retired, Coronation adding the Heroic card alone
   until slice VG-T builds the Disciples (R5865453).
2. **Part 2 (#7759): #1 to #91 against the complete list** (VG0's changed entries; v5's confirmations).
3. **Part 3 (#7760): the mechanics**, E5 to E9, and the shipped cards' balance fragment (Travertine Stack's Cast on
   Discard, Once Per Game).
4. **The engine parts**, one sub-issue each: Engine C (E10 to E15), Engine D (E16 to E19), Engine E (E20 to E22),
   Engine F (E23 to E28), Engine G (E29), Engine I (E30 to E32).
5. **The card slices** below, one sub-issue each. Each replaces its entries' `STUB (#7758):` scripts with the scripts
   and their tests (rule 6), writes the pools VG2 gives it, and corrects its own §8.16 rows, catalog entries and
   placeholders where its build decided otherwise. A slice may start at once and build the cards whose pieces are on
   `main`; it finishes when the pieces it waits on land.
6. **The release**: Vainglorious in `SHIPPED_SETS` and `AI_DECK_GATED_SETS` (as R5677000 did for Stinkyscape++), the
   R5678002 pin, one pending fragment claiming the set, the voice lines rendered, the intros, and REVIEW.md in a
   separate session (CLAUDE.md rule 8).

| Slice | What | Entries | Waits on |
| --- | --- | --- | --- |
| VG-K | Plain Spells, Infusions and Units | #92 Weapon Infusion, #93 Crystal Infusion, #94 Phinn, #100 Street Magician, #102 Jamazon Jrime, #103 Crystal Hoarder, #110 Baron's Power Play, #128 Ultimate Bravery, #131 Brazen Billy, #138 Big Haul, #139 Consumable Subscription, #203 Snom Bunny Water, #204 Fireball, #205 Pyro Blast, #206 Crackle, #207 Lightning Bolt (16) | nothing new |
| VG-L | Utility-Items, scouts and boots | #108 War Treads, #114 Scout Trap, #115 Scout Mine, #116 Contraption, #117 Aftershock, #118 Eve of Harvest, #134 Travel Boots, #135 Journey Boots, #136 Shoe Seller, #137 Small Shopper, #140 Scrappy Inventor, #152 Lorelai, #216 Superscout 2000 (13) | nothing new |
| VG-M | Treants, Credits and the miners | #109 Super Evil GIGAcorp, #120 Rivershop, #121 Cull, #141 Gold Treant, #142 Healing Treant, #143 Crystal Treant, #144 Weapon Treant, #145 Book of Treants, #146 Living Forest, #147 Treant Summoning, #148 Gold Miner, #149 The Kraken, #172 Crystal Miner, #194 Diamond Hands (14) | E10, E20, E23, E30 |
| VG-N | Minions, Armories and the Vain Crystal | #180 Minion Miner, #180.1 Stabby Minion, #180.2 Shooty Minion, #180.3 Big Minion, #180.4 Minion Captain, #181 Minion Trickle, #182 Minion Wave, #183 Minion Cave, #184 Minion Tower, #185 Armory, #186 Armory Buildout, #191 Vain Crystal, #191.1 Rupture Cascade, #191.2 Halcyon Missiles (14) | E30 (merged from engine I; #184 built on `summon_pile`, R7776005) |
| VG-O | The arena's lanes | #126 Entrench, #127 Silvernail, #132 Turret, #151 Skaarf, #151.1 Goo Puddle, #153 Rona, #153.1 Ruptured Ground, #162 Joule, #187 Halcyon Fold, #188 Ghostwing, #189 Blackclaw, #195 Black Hands, #196 Certified Throwcon, #208 Rolling Fireball, #219 Sovereigns Rise (15) | E23, E24, E25, E26, E30, E31, E32 |
| VG-P | Traces and the hand | #113 Pound Packer, #150 Munion Seed, #154 Petal, #155 Common Trace, #156 Rare Trace, #157 Epic Trace, #158 Legendary Trace, #159 Mythic Trace, #160 Pair of Traces, #161 Ocean Tracenami, #197 Tempo Discard, #198 Stinky Coder, #218 Weighted Trace, #220 The Forgotten (14) | E7 (#220), E12, E13, E14 |
| VG-Q | Roll Locks | #125 Blackfeather, #163 Roll Lock: Top, #164 Roll Lock: Jungle, #165 Roll Lock: Mid, #166 Roll Lock: Support, #167 Roll Lock: Bot, #168 Roll Queue Enabled, #169 Meta Plays, #171 Swear Roll, #173 One Trick, #174 Two Trick, #176 Release a Beast (12) | E27 |
| VG-R | The Mobile Losers, ICE, Glory and the shop | #4 Mobile Losers, #4.2 Jungle Mobile Loser, #4.3 Mid Mobile Loser, #4.4 Support Mobile Loser, #4.5 Bot Mobile Loser, #95 Craft an Item, #98 ICE, #99 Glory, #101 VG Item Shop, #111 Jacobi Trash Plebian, #217 KY's Archive (11) | E6, E7, E17, E18, E21, E22 |
| VG-S | Quests and the long winter | #96 Hero's Journey, #96.1 The Last Hero, #96.2 Heir of the Last Light, #122 Questing Adventurer, #199 A Dance with Fate, #215 Frozen Through Time, #215.1 The First Winter, #215.2 The Second Winter, #215.3 The Third Winter, #215.4 Coldsnap, #215.5 Permafrost, #215.6 Hrimthurr, #215.7 Fimbulwinter (13) | E5, E9, E10, E11 |
| VG-T | The Heroes and their Disciples | #91 Coronation, #97 Deathstalker Dario, #97.1 MOUSE, #97.2 build-a-companion, #106 Lyra, #107 Professor's Pet, #123 Commander of the Guard, #124 Songbird, #177 Malene, #178 Manor Attendant, #179 Miho Main, #193 Call to Chaos (Glorious Edition) (12) | E5, E7, E9, E28 |
| VG-U | Disenchant, luck and Spell Damage | #104 Spell Casting Initiate, #105 High Rolling Initiate, #119 Soulfire, #129 5v5 ARAM, #130 3v3 ARAM, #133 Disenchant Button, #170 Gachaholics Anonymous, #200 In Pursuit of Arcane Dust, #201 Learning to Spell, #202 Paper Weights (10) | E7, E19, E20 |
| VG-V | Ranks and the Devil's chaos | #112 Level Juice, #190 Deal with the Devil, #192 Call to Chaos (Vain Edition), #192.1 Vain Golem, #192.2 Glory Golem, #209 Skill Based Match Making, #210 Unit Mastery, #211 Unbalanced 5-Stack, #212 Boosting Session, #213 Ranked Lobby (10) | E7, E13, E14, E15, E16, E29 |

The twelve slices hold 154 entries: the 153 new ones and #91 Coronation, whose Disciple VG-T adds (R5865453). Then: the
AI's pass over the set (its keyword weights, the Heroic and Disciple choices, Disenchant, the new pieces' scene tests),
the look-and-sound pass (the Mighty look's unique effects, the FX signatures, the "For AI" looks), and the release.

## VG6. The road to staging

Three waves, as #5865 set them out. **Wave 0** (#5865, done) built v5's #1 to #91 and the mechanics behind the gate.
**Wave 1** (#7753) builds every card of the complete list in the parts and slices of VG5, each landing on `main`
through its own pull request with every required check green (`rust`, `web`, `e2e smoke`, `db`, `bot selftest`;
CLAUDE.md rule 12) and auto-merge on; its release part ships the set (the row `Shipped`, in `AI_DECK_GATED_SETS`), and
`promote staging` follows its merge. **Wave 2** lifts the AI's gate once its pass over the set holds the smoke gate.
Each wave goes to staging once it merges; production waits for the owner's word each time (#7753). The held set changes
nothing players see until its release; part 3's balance fragment goes live on its own. The tracker #5865 records each
step.
