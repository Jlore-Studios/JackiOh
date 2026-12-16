# Vainglorious: the plan of record

2026-12-14 · revised from the designer's list v5 of the same day (`JackiOh_Vainglorious_Cards.md`), tracker #5865; first written 2026-12-07 from the preamble

> **Status: the plan of record for the build.** SPEC is still the only source of rules (CLAUDE.md). This file
> reads the designer's list v5 against the engine on `main`, names the engine pieces the cards still need
> and who builds them, gives the reading the build takes wherever the list is silent or ambiguous, lists
> what the designer still owes, and splits the cards into slices. A part that builds a card or a piece may
> change a reading here; it records its choice as a ruling note in #5865's block (CLAUDE.md rule 3), and the
> ruling is what binds. `docs/felinors-vs-humans-set.md` is the model.
>
> The set is built on `main` behind the release gate (R1420), `stage: Held`, so its parts need no pending
> fragment, move no golden trace and can merge in any order (`docs/issues-and-patches.md`, A patch that takes
> several pull requests). It ships, as a major, once every card the designer has written out is built.

## Contents

- [VG0. What the designer asked for](#vg0-what-the-designer-asked-for)
- [VG1. The set in numbers, and its ids](#vg1-the-set-in-numbers-and-its-ids)
- [VG2. Readings](#vg2-readings)
- [VG3. The engine surface](#vg3-the-engine-surface)
- [VG4. What the designer still owes](#vg4-what-the-designer-still-owes)
- [VG5. The parts and the card slices](#vg5-the-parts-and-the-card-slices)
- [VG6. The road to staging](#vg6-the-road-to-staging)

---

## VG0. What the designer asked for

- **A new set, Vainglorious (VG)**, list v5 of 2026-12-14: **#1 to #91 written out**, two of them printing #12
  (Capacitor Plate takes #92, VG1), with their tokens (#4.1 to #4.5, #13.1, #18.1, #54.1, #54.2, #62.1,
  #78.1 to #78.3, #79.1, #80.1 to #80.6, #81.1 to #81.5 and Reforger, printed `#Token`, which is #87.1), and
  Coronation's four assistants, #91.1 to #91.4, ours to design (VG4);
  then a list of names with no text yet (Eye of Harvest, Aftershock, Travel Boots, Journey Boots, War
  Treads, Superscout 2000, Contraption, Weapon Infusion, Crystal Infusion, Level Juice, Scout Trap, Scout
  Cam, Halcyon Fold, Blackfeather, Lyra and Malene (both to be Heroic), Phinn, Silvernail, and the note
  "Jacobi trash plebian (cannot use teleport beans)"). Its theme is a MOBA's shop: Items (Field Spells,
  Spells and a Trap that stand for gear and potions) and the heroes who use them.
- **New mechanics:** Crit X with Bad Luck Protection and Lucky, Cast on Discard, Heroic (E1 to E3, done),
  and v5's **Activate Attack**: an Activate used in place of an attack, which spends the attack, and which
  every "attacks more than once" modifier counts.
- **Supplementary balance changes to shipped cards:** Core #65 Masochism Mask is renamed **Anguish Amulet**;
  Stinkyscape+ #7 Churnwalker is renamed **Blood Bonder** and gains the **Human** tag (part B). VG #61
  Churnwalker is a new card of its own.
- "Misc Changes" (`aa`) is a placeholder and asks for nothing.
- **Art.** The names come from a MOBA; the cards' art and FX are JackiOh's own, drawn in the house style
  (`docs/ADDING_CARDS.md`), never another game's assets.

## VG1. The set in numbers, and its ids

| | Count | Notes |
| --- | ---: | --- |
| Numbered cards | 92 | #1 to #91 and #92 Capacitor Plate; 91 have an entry, #4 Mobile Losers is held (VG4) |
| Tokens | 30 | 26 have an entry; #4.2 to #4.5 are held (VG4); #91.1 to #91.4 are Coronation's assistants, ours (VG4) |
| Named, text to come | 18 | the names-only list, numbered from #93 in its order as their text arrives, unless the designer numbers them |

The census (`crates/cards/src/census.rs`) counts #4 and #4.2 to #4.5 among the set's numbers, as at most
(R1420); its rarity split counts #4 as Legendary: 26 Common, 31 Rare, 21 Epic, 9 Legendary, 5 Mythic.

**Ids.** `SetName::Vainglorious`, written `"Vainglorious"`, segment `vainglorious`, abbreviation `VG`,
`shadow_ban_share` `(1, 5)` as FvH's, the last row of `set_table!`, `stage: Held`. Cards are
`vainglorious-NNN`, a token `vainglorious-NNN-k` (index `"4.1"`). Scripts live in
`crates/cards/src/scripts/vainglorious/cNNN_slug.rs` (a token `cNNN_k_slug.rs`; #3 3-Mans Truther's slug is
`c003_three_mans_truther`). Its §8 note is `spec/08-catalog/8.16-vainglorious.md` (§8.16; §8.15 is
Stinkyscape++'s).

**The numbers stand as the designer wrote them**, with three fixes: the second #12, **Capacitor Plate**,
takes **#92**; **Reforger** (`#Token`) is the token **#87.1**, which #87 and #89 make; every sub-numbered
entry is a token, with `"token": true`, `"rarity": "Token"`, the `Token` tag and its printed rarity as
`printedRarity`. **#82 DC Glitch** prints "Token" in its type line but no card makes it: it is read as a
collectible Legendary card (VG4 asks).

**Tags.** New: **Item**, the Item kinds **Defense-Item**, **Power-Item**, **Crystal-Item**,
**Utility-Item**, **Consumable-Item**, and **Heroic** (the list prints it in the type line of #38 Miho, #44
Catherine, #54 Viola and #69 Yates; #91 Coronation adds "a random Heroic card"). Every Item carries **Item**
and its kind; #15 Sprint Boots is a Utility-Item, #20 Book of Eulogies a Power-Item. The list's "Jelly-Bean"
is the existing **Jelly Bean** tag (R1837000). Human, Felinor, CN, Acclaimed, Catalyst, Prime, Quickdraw,
Otherworldly, Other-Origins and Potion exist. A tag needs no migration since #5435 (R5435000).

**Names.** Plain misspellings are corrected in the catalog: #12 Atlas **Pauldron**, #26 Tyrant's **Monocle**,
"Firststrike" is First Strike, "Start of Turm" is Start of turn, "Indestructibl" is Indestructible. Every
other name stands as printed, "VG Flare" and "Yile, Mechanical Anomaly" (a comma in a name) included.

**Every entry**, its id, and what the catalog holds of it (the cost "A embiggen +B" is an Embiggen card's):

| # | Id | Name | Type | Cost | Rarity | Tags | Token |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | `vainglorious-001` | Cataclysm Black | Spell | 2 | Epic | — |  |
| 2 | `vainglorious-002` | Evil Engine | Spell | 2 | Common | — |  |
| 3 | `vainglorious-003` | 3-Mans Truther | Unit | 3 | Common | — |  |
| 4 | `vainglorious-004` (held, VG4) | Mobile Losers | Spell | 3 | Legendary | CN |  |
| 4.1 | `vainglorious-004-1` | Top Mobile Loser | Unit | 1 | Legendary | CN | yes |
| 4.2 | `vainglorious-004-2` (held, VG4) | Jungle Mobile Loser | Unit | 1 | Legendary | CN | yes |
| 4.3 | `vainglorious-004-3` (held, VG4) | Mid Mobile Loser | Unit | 1 | Legendary | CN | yes |
| 4.4 | `vainglorious-004-4` (held, VG4) | Support Mobile Loser | Unit | 1 | Legendary | CN | yes |
| 4.5 | `vainglorious-004-5` (held, VG4) | Bot Mobile Loser | Unit | 1 | Legendary | CN | yes |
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
| 91.1 | `vainglorious-091-1` | Black Cat Charm | Spell | 1 | Mythic | — | yes |
| 91.2 | `vainglorious-091-2` | Muster the Flock | Spell | 2 | Mythic | — | yes |
| 91.3 | `vainglorious-091-3` | Encore | Spell | 0 | Mythic | — | yes |
| 91.4 | `vainglorious-091-4` | Mousetrap | Spell | 1 | Mythic | — | yes |
| 92 | `vainglorious-092` | Capacitor Plate | Field Spell | 2 | Rare | Item, Defense-Item |  |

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

### Cards

Only cards with a reading; every other card plays by its text. Readings the old list made of #1 to #32 stand
where v5 did not change the card; Capacitor Plate's are #92's.

| # | Reading |
| --- | --- |
| 1 | Destroys every Unit on both sides (Radiant: the enemy's), then discards its caster's whole hand (`discard_hand`); the hand's Cast on Discard cards are then cast. |
| 2 | Its text, Draw 4, runs on a play too; Cast on Discard casts it. Radiant: each card those draws put in the hand costs (2) less (`cost_mod`); a card cast on draw is not in the hand and gets nothing. |
| 3 | Cast (E2) into the leftmost open unit zone; Radiant 18/18 with Rush (so it may attack the turn it is cast). |
| 4 | Summons #4.1 to #4.5 left to right into open unit zones. **Held until #4.2 to #4.5 have text** (VG4); #4.1 has its entry. |
| 4.1 | "Only Legendary and Mythic cards can attack this": an attacker whose catalog rarity is Legendary or Mythic (Radiant: Mythic) may declare an attack on it; any other may not, a token included (its rarity is Token, B2.5). A forced attack (§6.3) is still bound by it. Spells, abilities and Activate Attack are not attacks. |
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
| 18 | Celeste. Activate (Radiant: Activate 2) names a zone of the **enemy's** side, either row, the Fallen Star being Flexible: if empty, a Fallen Star is summoned there, on the enemy's side (R5865707); if a Fallen Star stands there, it is Tributed and deals 4 damage to every Unit in the zones beside it in its row (N−1 and N+1). The designer should confirm (VG4). |
| 19 | Activate ♾️ on both faces (the Radiant face's plain "Activate" is read as the base's ♾️, §5.2's never weaker), each use spending Durability (base 3; Radiant prints none and has none). "Your next card has Lucky +1": the next card its controller plays gains Lucky 1 per use (summed). Aura: Cards have Crit 5 (FvH's `cards_have_aura`). |
| 20 | Units have +1 Attack (Radiant +2); whenever one of its controller's Units attacks, their hero heals 2 (Radiant 6). |
| 21 | Grants until end of turn. Radiant prints no Durability and has none. |
| 22, 23 | Sorrow Blade, Bonesaw. A Field Spell with stats and Animated on your turn. Played, its controller chooses (R81): **as itself**, it stands animated with First Strike and Rush (Radiant also Frenzy); or **Equip** onto one of their Units (§6.1 Equip): the host gains the stats and keywords and **becomes a Field Spell with Animated on your turn**, returning to a backrow zone at its controller's cleanup (with none open, it stays a Unit, R383's rule). Bonesaw counts its own attacks; at the third it gains Ignores Taunt (R3560007) for good. |
| 24 | Units have Frenzy. "After your units attack" (base) / "When your units attack" (Radiant): the attacker gains +1 Attack and Armor 1 for good (Radiant +2 and 2), after (before) its combat. |
| 25 | Activate: one of its controller's Units attacks three times (Radiant four), each at a random enemy target it may attack (forced attacks). Radiant first gives it First Strike until end of turn. Radiant keeps the Crit 25 aura its face does not reprint (§5.2); the designer should confirm (VG4). |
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
| 44 | Catherine. Heroic. "When attacking, freeze and vanilla the target": as the attack is declared, the defender is Frozen and Vanilla'd (it loses its text and keywords, §6.3). Mighty: Tribute 3 (Radiant Tribute 1) as its extra price. Radiant stats 4/24: the list's "12/12" is read as a copy of Miho's line (VG4 asks). Captain of the Guard counts its controller's Freezes and Vanillas of enemy cards this game. Stormguard: each instance of damage it takes is also dealt to the attacker of that combat (not a spell's caster). |
| 45 to 48 | Drakes. "Card in your hand" counts its controller's hand as the Cry resolves (the Drake itself is on the field by then); "missing card" is the hand size (`query::hand_cap_of`, Meditative #79's) less the cards in hand. Midnight Drake's Radiant stats are 2/8: the list's "8/2" is read as Twilight's line, swapped (VG4). |
| 49 | Drake Breeder. Start of its controller's turn: two random Drakes of #45 to #48 (Radiant: Radiant) are fused (Classic+ #43's `fuse_generated`, R77) into one hand card at (3). Radiant stats 8/8 (the list's Radiant face repeats 4/4; §5.2). |
| 50 | Conjure Drakes. The hand size is 12 for the rest of the game (`set_hand_cap`, Meditative #79); "one of each Drake" is #45 to #48 (GIGA Drake is not one of the four the list's braces name). |
| 51 | GIGA Drake: one draw picks "per card" or "per missing card", then it gains that many +1/+1 (Radiant +2/+2). Radiant: Lucky 1, which (Meditative #102's Lucky) rolls that pick twice and keeps the larger. |
| 52 | Koshka: a random Crystal-Item (non-token, the pool's sets). "If you control a Crystal-Item": a field card of its controller's carrying the tag. |
| 53, 55, 57, 58 | Crystal Field Spells with Spell Damage (§6.1: their controller's Spell Damage). "Activate: Deal 1 damage. Affected by Spell Damage": a chosen target, enemy or friendly, hero or Unit; the activate's hit is raised by its controller's Spell Damage as a Spell's is (Engine A). |
| 54 | Viola. Heroic. Cry: Immune (to all damage) until its controller's next turn starts, and 3 notes, each a Harmony Note or a Discord Note at 50%. Radiant: one of each note and one of each Radiant note, each costing (0). Mighty: discard your hand as its extra price. Power Ballad's songs are its own effects (Engine B): Fleeting Song (3 Harmony), Tempo (2 Harmony 1 Discord), Dissonance (1 Harmony 2 Discord: Burn 5 to all enemies), Lullaby (3 Discord: enemy Units Dormant 2). |
| 54.1, 54.2 | Harmony Note and Discord Note are Spells. Radiant Echo 2 gives the 3 copies Power Ballad counts. Discord Note's Pierce is printed. |
| 56 | Healing Flask. "Book of Healing" is read as **Classic #3 Book of Heal** (Heal a target), cast by the Activate (VG4 asks). |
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
| 91 | Coronation: a random Heroic card and the assistant made for it (VG4; R5865453): #91.1 Black Cat Charm for #38 Miho (coins whose tails are Unlucky outcomes; Radiant Unlucky 1), #91.2 Muster the Flock for #44 Catherine (Sheep Tokens to Tribute), #91.3 Encore for #54 Viola (Cast on Discard: draw), #91.4 Mousetrap for #69 Yates (its name holds M, O, U, S and E). The designer reviews them. |
| 92 | Capacitor Plate (the list's second #12). Tradable. Its controller's heals heal 50% more (Radiant 100%), rounded down; a Unit of theirs healed by 1 or more gains Rush until end of turn (Radiant: Rush and Windfury). |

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

### E4. What the v5 cards need, by owner

Each piece below is one the engine on `main` lacks, checked against it on 2026-12-14; three parts are building
them now. A card that needs none of them is built from what exists (the list after the tables). Piece codes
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
| A7 | A percent heal multiplier beside `heal_multiplier_of`, and a heal watcher (a Unit healed; Lifesteal healed in all) | #29, #92 |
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
| H7 | Coronation's assistants (cards of our design, as M+ #1 Bob's Plan's) | #91 |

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

### E5. Disenchant, Once Per Game and Disciple (#7760) — R7760000 to R7760022

- **Disenchant** (R7760020, R7760021, R7760022): `Keyword::Disenchant` (`{ "kind": "Disenchant" }`), read through
  the layers as Tradable; `disenchant_hand_aura()` for "Your cards have Disenchant". The action
  `{ type: "disenchant", instanceId }` (`disenchant.rs`, `why_disenchant_refused`) and the public `disenchanted`
  event; "When Disenchanted" is a graveyard trigger on `GameEventType::Disenchanted` matching itself
  (`disenchanted_card`), "When you Disenchant" any trigger on it. `CardView.disenchantable` and
  `disenchantReason`; the AI's candidates after its Trades.
- **Once Per Game** (R7760000): `once_per_game(ctx, effects)` and `once_per_game_spent(state, player, id)`
  (`once_per_game.rs`), one mark per player per catalog id; `CardView.oncePerGameSpent`.
- **Disciple** (R7760010, R7760011): `Tag::Disciple`; `heroic_mighty(state, player, id)` and
  `add_wherever(AddWhereverArgs { def_id, radiant })` (`disciple.rs`). A Disciple's script names its Heroic id.
- **More Mighty terms** (E9, R7760030): `MightyTerms` gains `books`, `flashback`, `emptyDeck` and `always`, each
  opening the Mighty play at the normal price (`heroic::mighty_open`).
- Shipped cards (fragment `vainglorious-mechanics-on-shipped-cards`): Temporal Rift prints Once Per Game,
  Travertine Stack has Cast on Discard (R7760001).

## VG4. What the designer still owes

1. **Text for #4 Mobile Losers' four tokens**, #4.2 Jungle, #4.3 Mid, #4.4 Support and #4.5 Bot Mobile Loser. #4 and
   the four wait; #4.1 Top Mobile Loser has its entry.
2. **Text for the names-only list** (VG0): each needs its cost, type, rarity, tags and both faces. Lyra and Malene
   are to be Heroic.
3. **Book of Healing** (#56): no card defines it. The build reads it as Classic #3 **Book of Heal** until the
   designer writes one.
4. **Coronation's assistants** (#91) are ours to design, as the list asks ("like Bob's Plan"): the Heroic part
   designs them, one per Heroic card's Mighty condition, and the designer reviews them.
5. **Confirmations** of readings that change how a card plays: #82 DC Glitch collectible though its type line
   says Token; #44 Catherine's Radiant 4/24 (the list's 12/12), #46 Midnight Drake's Radiant 2/8 (the list's
   8/2), #49 Drake Breeder's Radiant 8/8 (the list's 4/4); #19's Radiant Activate ♾️; #18 Celeste's target
   zones; #25's Radiant aura; #13's Radiant stats; #9's Radiant cap; #50's four Drakes; #71 Mr. Wide's Radiant
   15/33 (three times its base, kept as printed). From part 2's review (#7759): #69 Yates's letters read in a
   card's name and text together, as Profe Yates reads them (R7759000); #80.3 to #80.5 named "mk1" to "mk3",
   not the list's "v1" to "v3" (R7759002); #24 Breaking Point's Radiant "when your units attack" gains after
   the combat, not before it, until the engine answers an attack declaration on the attacker's side
   (R5865602); #44 Catherine's Captain of the Guard counts her own text's Freezes and Vanillas, not every one
   of her controller's (R5865451); #74 and #75's Lifesteal rider a 1-damage hit of its own (R5865700); #80.3
   and #80.4's "a unit" one of the caster's (R5865963).
6. "Jacobi trash plebian (cannot use teleport beans)" is a note, not a card.
7. **Readings #7760 took** (rulings to confirm): only Temporal Rift among the shipped cards prints Once Per Game (the
   "first time this" cards are a copy's own stay, R7619000); a Once Per Game card still plays once spent; a Disenchant
   is no discard (VG #198 prints both), costs nothing and has no limit a turn, and a unit token cannot be
   Disenchanted; "Add X to your hand" takes X from the deck before the graveyard.

## VG5. The parts and the card slices

**Part A (done): the plan and the mechanics.** E1 Crit, E2 Cast on Discard and E3 Heroic, on `main`.

**Part B: the balance changes and the renames.** Core #65 renamed Anguish Amulet; Stinkyscape+ #7 renamed
Blood Bonder with the Human tag. A pending fragment claims both (`cargo jackioh patches`); the rename keeps
both ids. Built in its own worktree now.

**Part C: set plumbing and every entry** (the foundation). `SetName::Vainglorious` held, the tags, the census,
the §8.16 note, §7's held table, every entry that has text with its catalog entry, fixture row, radiant-audit
row, text, sound and FX placeholders, and a `STUB (#5865)` script per entry that the card slices replace.

**Engine A, Engine B and Heroic** (VG3 E4) are built in parallel with part C; the AI's Crit weight and the
client's visuals (the Crit "!", the Heroic labels, the glossary terms, the set mark) likewise.

**The card slices.** Each slice replaces its entries' stubs with the scripts and their tests (rule 6) and
corrects its §8.16 rows where its build decided otherwise. The first four need no new engine piece and can
start at once from part C's branch; each later one waits on the pieces it names.

| Slice | What | Entries | Waits on |
| --- | --- | --- | --- |
| VG-A | Crit, the Power-Items and plain fighters | #16 Lance, #17 Krul, #20 Book of Eulogies, #21 Blazing Salvo, #24 Breaking Point, #25 Tornado Trigger, #26 Tyrant's Monocle, #27 Lucky Strike, #33 Glaive, #34 Taka, #68 Angry Alex, #83 Make-a-Wish Felinor, #84 SAW, #85 TmackTrogg, #86 TmackTroggasaur (15) | nothing new |
| VG-B | Cast on Discard, plain Spells and Items | #1 Cataclysm Black, #2 Evil Engine, #3 3-Mans Truther, #12 Atlas Pauldron, #14 Teleport Beans, #15 Sprint Boots, #32 Halcyon Potion, #39 Coldlight Joracle, #43 Shiversteel, #56 Healing Flask, #64 Void Battery, #88 Small Grab Bag (12) | nothing new |
| VG-C | Units with tokens, potions and summoned Items | #13 Ishtar, #13.1 Living Blade, #18 Celeste, #18.1 Fallen Star, #30 Thieves Gloves, #37 Ardan, #40 Alpha, #73 Baptiste, #74 Unstable Potion, #76 Potion Launcher, #77 Potion of Madness, #90 Armed and Dangerous (12) | nothing new |
| VG-D | The Drakes and the Other-Origins | #45 Twilight Drake, #46 Midnight Drake, #47 Sunrise Drake, #48 Midday Drake, #49 Drake Breeder, #50 Conjure Drakes, #51 GIGA Drake, #52 Koshka, #78 Otherworldly Potions, #78.1 Blastcrystal Potion, #78.2 Volcanic Potion, #78.3 Greater Healing Potion, #79 Arch Astrologist, #79.1 Arch Astrologist Prime (14) | nothing new |
| VG-E | The Defense-Items | #4.1 Top Mobile Loser, #5 Oakheart, #6 Reflex Block, #7 Metal Jacket, #8 Aegis, #9 Slumbering Husk, #10 Lifespring, #11 Fountain of Renewal, #29 Serpent Mask, #92 Capacitor Plate (10) | A1, A2, A3, A4, A5, A6, A7, A8 |
| VG-F | Fighters on new combat | #28 Tension Bow, #35 Grumpjaw, #36 Tanyay, #42 Storm Crown, #61 Churnwalker, #63 Kestrel, #66 Baron, #67 Vox, #71 Mr. Wide, #72 Ringo (10) | A9, A10, A11, A12, A13, A14, A15, A17, A18 |
| VG-G | The Crystal-Items and the animated weapons | #22 Sorrow Blade, #23 Bonesaw, #53 Crystal Bit, #55 Shatterglass, #57 Eclipse Prism, #58 Heavy Prism, #59 Frostburn, #60 Broken Myth, #62 Alternating Current, #62.1 Second Jolt, #65 Clockwork (11) | A16, A19, B6, B12 |
| VG-H | Hand, luck and time | #19 Minion's Foot, #31 VG Flare, #41 Flare Gun, #70 Windmill, #75 Stable Potion, #82 DC Glitch, #87 Big Grab Bag, #87.1 Reforger, #89 Eternal Forge (9) | B1, B2, B8, B11, B13, B14 |
| VG-I | The Anomaly and the Otherworld | #80 Yile, Mechanical Anomaly, #80.1 Yile, Mechanical Anomaly Prime, #80.2 Yile, Mechanical Anomaly Prime Prime, #80.3 Mechanic Break mk1, #80.4 Mechanic Break mk2, #80.5 Mechanic Break mk3, #80.6 Fusatron-3000, #81 The Mimicked Otherworld, #81.1 Mimicked Frost Lich, #81.2 Mimicked Elemental, #81.3 Mimicked Shadowreaper, #81.4 Mimicked The Hollow, #81.5 Mimicked Bloodreaver (13) | A16, B7, B8, B9, B15 |
| VG-J | The Heroes | #38 Miho, #44 Catherine, #54 Viola, #54.1 Harmony Note, #54.2 Discord Note, #69 Yates, #91 Coronation (7) | A10, B3, B4, B10, H1, H2, H3, H5, H6, H7 |

Then: the AI's pass over the set (its keyword weights, the Heroic choice, the new pieces' scene tests), the
release (the row `Shipped`, intros, voice lines rendered), and #4 and the names-only list as their text arrives.

## VG6. The road to staging

Each part lands on `main` through a pull request with every required check green (`rust`, `web`,
`e2e smoke`, `db`, `bot selftest`; CLAUDE.md rule 12). The held set changes nothing players see until its
release turns its row `Shipped`; part B goes live on its own, through its fragment. Staging deploys from
`main`. The tracker #5865 records each step.
