# Vainglorious: the plan of record

2026-12-07 · written from the designer's preamble of the same day (`JackiOh_Vainglorious_Cards.md`), tracker #5865

> **Status: the plan of record for the build, while the list is still a preamble.** SPEC is still the only
> source of rules (CLAUDE.md). This file reads the designer's list against the engine on `main`, freezes the
> engine surface the new cards code against, gives the reading the build takes wherever the list is silent or
> ambiguous, lists what the designer still owes, and splits the work into parts. A part that builds a card or
> mechanic may change a reading here; it records its choice as a ruling note (CLAUDE.md rule 3), and the
> ruling is what binds. `docs/felinors-vs-humans-set.md` is the model.
>
> The set is built on `main` behind the release gate (R1420), `stage: Held`, so its parts need no pending
> fragment, move no golden trace and can merge in any order (`docs/issues-and-patches.md`, A patch that takes
> several pull requests). It ships, as a major, once every card the designer has written out is built.

## Contents

- [VG0. What the designer asked for](#vg0-what-the-designer-asked-for)
- [VG1. The set in numbers, and its ids](#vg1-the-set-in-numbers-and-its-ids)
- [VG2. Readings](#vg2-readings)
- [VG3. The engine surface (frozen)](#vg3-the-engine-surface-frozen)
- [VG4. What the designer still owes](#vg4-what-the-designer-still-owes)
- [VG5. The parts](#vg5-the-parts)
- [VG6. The road to staging](#vg6-the-road-to-staging)

---

## VG0. What the designer asked for

- **A new set, Vainglorious (VG):** 32 numbered cards written out (two of them print #12), seven tokens
  (#4.1–#4.5, #13.1, #18.1; four of them TBD), and four lists of names with no text yet: 11 Crystal Items,
  8 Utility Items, 6 more Consumable Items and 26 Heroes. Its theme is a MOBA's shop: Items (Field Spells,
  Spells and a Trap that stand for gear and potions) and the heroes who use them.
- **New mechanics:** Crit X with Bad Luck Protection and Lucky, Cast on Discard, Heroic.
- **Supplementary balance changes to shipped cards:**
  - Core #65 Masochism Mask is renamed **Anguish Amulet**.
  - Stinkyscape+ #7 Churnwalker is renamed **Blood Bonder** and gains the **Human** tag.

  These touch shipped cards, so they go live as a patch of their own with a pending fragment
  (`cargo jackioh patches`), not with the held set (VG5, part B).
- "Misc Changes" (`aa`) is a placeholder and asks for nothing.
- **Art.** The names come from a MOBA; the cards' art and FX are JackiOh's own, drawn in the house style
  (`docs/ADDING_CARDS.md`), never another game's assets.

## VG1. The set in numbers, and its ids

| | Count | Notes |
| --- | ---: | --- |
| Numbered cards written out | 33 | #1 to #32, and Capacitor Plate, which the list also numbers #12: it takes **#33** (below) |
| Tokens | 7 | #4.1 Top Mobile Loser, #4.2–#4.5 (TBD), #13.1 Living Blade, #18.1 Fallen Star |
| Named, text to come | 51 | 11 Crystal, 8 Utility, 6 Consumable (Halcyon Potion is #32), 26 Heroes |

**Ids.** `SetName::Vainglorious`, written `"Vainglorious"`, segment `vainglorious`, abbreviation `VG`,
`shadow_ban_share` `(1, 5)` as FvH's. Cards are `vainglorious-NNN`, a token `vainglorious-NNN-k` (index
`"4.1"`). Scripts live in `crates/cards/src/scripts/vainglorious/cNNN_slug.rs` (a token `cNNN_k_slug.rs`;
#3 3-Mans Truther's slug is `c003_three_mans_truther`). The set's row goes at the end of `set_table!` as
`stage: Held`. Its §8 note is `spec/08-catalog/8.15-vainglorious.md`.

**The duplicate #12.** Atlas Pauldron keeps #12; Capacitor Plate takes the next free number, #33, so every
other number, the tokens' among them, stays as the designer wrote it. The named lists are numbered from #34 in
the list's order as their text arrives, unless the designer numbers them.

**Every sub-numbered entry is a token** with `"token": true`, `"rarity": "Token"`, the `Token` tag and its
printed rarity, as FvH's.

**Tags.** New: **Item**, and the Item kinds **Defense-Item**, **Power-Item**, **Crystal-Item**,
**Utility-Item**, **Consumable-Item** (Crystal-Item has no card yet, but #16 Lance reads it). The list's
"Jelly-Bean" is the existing **Jelly Bean** tag (R1837000). Human and CN exist. A tag needs no migration
since #5435 (R5435000): `seed-catalog` checks it against `Tag::ALL`.

**Names.** The list's plain misspellings are corrected in the catalog: #12 Atlas **Pauldron**, #26 Tyrant's
**Monocle**, "Firststrike" is First Strike. Every other name stands as printed.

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
  own text, paid as it resolves, at a dearer price equal to the normal one; a Tribute or whole-hand premium
  is a Mighty term paid at §10.5 step 2 (R5865400). A Mighty may instead open in hand, after Unlucky
  outcomes (R5865402) or a play spelling its letters, at the normal price (R5865401); the options a card
  resolved with are kept as its own text, each cued by its key (R5865403). A cast is never Mighty: one option, its caster's pick, or at random for a random
  cast (R452).

### Cards

Only cards with a reading; every other card plays by its text.

| # | Reading |
| --- | --- |
| 1 | Destroys every Unit on both sides (Radiant: the enemy's), then discards its caster's whole hand (`discard_hand`); the hand's Cast on Discard cards are then cast. |
| 2 | Its text, Draw 4, runs on a play too; Cast on Discard casts it. Radiant: each card those draws put in the hand costs (2) less (`cost_mod`); a card cast on draw is not in the hand and gets nothing. |
| 3 | Cast (E2) into the leftmost open unit zone; Radiant 18/18 with Rush (so it may attack the turn it is cast). |
| 4 | Summons #4.1 to #4.5 left to right into open unit zones. **Held until #4.2–#4.5 have text** (VG4). |
| 4.1 | "Only Legendary and Mythic cards can attack this": an attacker whose catalog rarity is Legendary or Mythic (Radiant: Mythic) may declare an attack on it; any other may not, a token included (its rarity is Token, B2.5). A forced attack (§6.3) is still bound by it (step 2's restrictions hold). Spells and abilities are not attacks. |
| 5 | The hero's max health and health go up by 10 (Radiant 20) while it acts; when it stops, max health goes down by 10 and health is lowered only as far as the new max (Hearthstone's aura rule). |
| 6 | A Trap. A **damaging Spell** is one whose resolution deals damage: the catalog marks each Spell face that can (`damaging`, derived per face, E4). The Trap reveals as an opponent's damaging Spell is cast, before it resolves; its controller's Units and hero gain Armor 5 until the end of that turn (Radiant: Armor 10 until the end of its controller's next turn). The base face's "casts a spell" is the same damaging Spell that revealed it. |
| 7 | Armor 2 (Radiant 4) to its controller's hero and Units while it acts (an Armor aura). The hero takes 15% (Radiant 30%) less from each hit, the cut rounded down, after Armor (§4.4 step 3, beside the hero divisors). |
| 8 | Its controller's Units and hero are Immune to Spells while it acts (the hero's immunity is new, E4). Radiant: the first Spell the opponent plays each turn is Countered (§6.3) as it is played. |
| 9 | A hit cap (§4.4 step 3): no hit takes more than 60% (Radiant 40%) of the target's max health, rounded down, from its controller's Units or hero. The braces' "60%" on the Radiant face repeats the base's and is read as 40%. |
| 10 | At the end of its controller's turn it heals each of their Units and their hero that has taken no damage since the start of the opponent's last turn: 40% of its missing health, rounded down (Radiant: 50% of its max health). Needs a "last damaged on turn" count (E4). |
| 11 | #10's end of turn, and an Activate with an extra turn cooldown (R1841000): heal every Unit of yours and your hero 40% of missing health (Radiant 50% of max), rounded down. |
| 12 | Atlas Pauldron. Armor 1 (Radiant 2) aura to hero and Units; Activate 1: Freeze a Unit (either side). Radiant: Activate 2; "a permanent" is a Unit (R3557002). |
| 13 | Ishtar. Radiant stats 8/8 (the list prints none; §5.2's double). "Whenever this attacks, all Living Blades attack with it": after Ishtar's own combat, each friendly Living Blade on the field attacks Ishtar's target, lane order, as a forced attack (§6.3: no exertion spent, summoning sickness ignored, restrictions held); the run stops when the target has left. |
| 14 | Bounce: to its owner's hand (Radiant: to the caster's, as theirs); it is made Radiant and keeps Rush (Radiant: Charge) in hand (Keyword for good). |
| 15 | Activate (one a turn) on any Unit. |
| 16 | "Whenever your enemy plays a Power-Item or Crystal-Item": the opponent's played card with either tag; Lance is then Allured by the opponent (§6.3 Allure: stolen at the start of their next turn). |
| 18 | Celeste. Activate (Radiant: Activate 2) names a zone of the **enemy's** side, either row, the Fallen Star being Flexible: if empty, a Fallen Star is summoned there **for Celeste's controller**, standing in that zone (Play onto either side, R5238002's `plays_on_either_side`); if one of the controller's Fallen Stars stands there, it is Tributed and deals 4 damage to every Unit in the zones beside it in its row (N−1 and N+1). Can't Defend keeps the opponent from hiding behind it. The designer should confirm (VG4). |
| 19 | Activate ♾️: unlimited a turn, each use spending Durability (base 3; Radiant prints none and has none). "Your next card has Lucky +1": the next card its controller plays this turn or later gains Lucky 1 per use (summed). Aura: Cards have Crit 5 (FvH's `cards_have_aura`, any row or resolving). |
| 20 | Units have +1 Attack (Radiant +2); whenever one of its controller's Units attacks, their hero heals 2 (Radiant 6). |
| 21 | Grants until end of turn. Radiant prints no Durability and has none. |
| 22, 23 | Sorrow Blade, Bonesaw. A Field Spell with stats and Animated on your turn. Played, its controller chooses (a play choice, R81): **as itself**, it stands animated with First Strike and Rush (Radiant also Frenzy); or **Equip** onto one of their Units (§6.1 Equip): the host gains the stats and keywords and **becomes a Field Spell with Animated on your turn** (E4), returning to a backrow zone at its controller's cleanup (with none open, it stays a Unit, R383's rule). Bonesaw's "after this attacks" counts its own attacks; at the third it gains Ignores Taunt (R3560007) for good. |
| 24 | Units have Frenzy. "After your units attack" (base) / "When your units attack" (Radiant): the attacker gains +1 Attack and Armor 1 for good (Radiant +2 and 2), after (before) its combat. |
| 25 | Activate: one of its controller's Units attacks three times (Radiant four), each at a random enemy target it may attack (Targets chosen randomly, forced attacks). Radiant first gives it First Strike until end of turn. Radiant keeps the Crit 25 aura its face does not reprint (a Radiant face is never weaker, §5.2); the designer should confirm (VG4). |
| 28 | "Your first attack each turn": the first attack its controller declares each turn, a Unit's or the hero's; that attacker's strike is a sure crit (E1). Radiant: the strike also deals 1 more (before the doubling) and has Trample. |
| 29 | Counts the health its controller's Units' Lifesteal heals while it acts; at 20 (Radiant 10) it is Tributed (sacrificed) and a random card of its controller's hand that is not Radiant is made Radiant. The Radiant face's "tribute make" reads as the base's "tribute this and make". |
| 30 | Start of its controller's turn: each card in the backrow zones beside it (N−1, N+1) is exiled and a random Item that stands in a backrow (a Field Spell, Trap or Field Trap with the Item tag) is put into that zone for its controller, a Trap face-down (Radiant: Radiant Items). An empty zone beside it gets nothing. |
| 31 | Destroys every face-down card (Radiant: the enemy's), then reveals the opponent's hand: each card in it then is revealed to the caster until it leaves that hand; a card drawn later is hidden (a per-card reveal, E4). Draw 1 (Radiant: Draw 2, Replenish 1). |
| 32 | "Heal 5 your hero 1" reads "heal your hero 5": heal your hero 5, give it Armor 1, draw 1 (Radiant: 10, Armor 2, draw 2, Replenish 1). |
| 33 | Capacitor Plate (the list's second #12). Tradable. Its controller's heals heal 50% more (Radiant 100%), rounded down; a Unit of theirs healed by 1 or more gains Rush until end of turn (Radiant: Rush and Windfury). |

## VG3. The engine surface (frozen)

The names, argument shapes and fields below are what every card script codes against. A part may add private
helpers; it may not rename these. "Exists" points at code on `main` today. Every new state field is an
`Option` skipped when `None`, so no game without a Vainglorious card hashes differently.

### E1. Crit (#5865) — done on this branch (R5865000 to R5865003)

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

### E2. Cast on Discard (#5865) — done on this branch (R5865010)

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

### E3. Heroic (#5865) — done on this branch (R5865020)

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

### E4. The Items' pieces (later parts)

- A Spell face's `damaging` (#6): whether its hook deals damage, derived per face once.
- A hero Immune to Spells while an aura acts (#8): `StaticFlags.hero_immune_to_spells_aura`.
- `StaticFlags.hit_cap_percent: Option<i32>` (#9): a per-hit cap of max health, Units and hero.
- `StaticFlags.hero_damage_cut_percent: Option<i32>` (#7).
- `CardInstance.damaged_on_turn: Option<i32>` and `PlayerState.hero_damaged_on_turn: Option<i32>` (#10, #11).
- A percent heal multiplier (#33) beside `heal_multiplier_of`, and a heal watcher (#33's Rush).
- `StaticFlags.attackable_only_by: Option<Vec<Rarity>>` (#4.1).
- A hero max-health aura (#5).
- An Equip that leaves the host a Field Spell with Animated on your turn (#22, #23).
- A per-card hand reveal (#31) beside `revealed_hand.rs`.
- "Your next card has Lucky +N" (#19): a next-play rider granting Lucky.

## VG4. What the designer still owes

1. **Text for #4.2–#4.5** (Jungle, Mid, Support and Bot Mobile Loser). #4 is held until then.
2. **Text for the named lists**: 11 Crystal Items, 8 Utility Items, 6 Consumable Items (Healing Flask, Weapon
   Infusion, Crystal Infusion, Level Juice, Scout Trap, Scout Cam), and the 26 Heroes (Miho and Viola
   Heroic; "Jacobi trash plebian (cannot use teleport beans)" and "Tanyay (summons a grumpjaw for your
   opponent and allures it)" are notes, not text). Each needs its cost, type, rarity and both faces.
3. **Confirmations** of the readings above that change how a card plays: #18 Celeste's target zones, #25's
   Radiant aura, #13's Radiant stats, #9's Radiant cap, #15 Sprint Boots' kind (the list gives it no Item
   kind; Travel Boots and the other boots are Utility).
4. "Halcyon Fold" in the Heroes list (a map, read as a Field Spell?) and whether the second "Churnwalker"
   in the Heroes list is a new card or the renamed Blood Bonder (read as the latter).

## VG5. The parts

**Part A (this branch): the plan and the mechanics.** The designer's list, this plan, E1 Crit, E2 Cast on
Discard and E3 Heroic, each with its ruling notes in #5865's block and its proving tests.

**Part B: the balance changes.** Core #65 renamed Anguish Amulet; Stinkyscape+ #7 renamed Blood Bonder with
the Human tag. A pending fragment claims both (`cargo jackioh patches`, a player note under `balance`); the
rename keeps both ids (a catalog name is display, the id is what a deck and a log hold). What it touches,
found by grepping both names (history left alone: `crates/cards/patches/`, `crates/cards/src/history.rs`,
`spec/rulings/`, `training/history/`, the older sections of `docs/radiant-audit.md`):
- The data: `catalog.json` (name; Blood Bonder's `tags: ["Human"]`), the §8.3 row 65 and §8.12 row 7, the
  fixture rows in `crates/cards/tests/cross/catalog.rs`, the census's Human count (`stinkyscape_plus(13)` to
  14, `crates/cards/src/census.rs`), the name comments `cargo jackioh names` writes (`card-text.yaml`,
  `card-audio.json5`, `fx/cards/core.json5`, `fx/cards/stinkyscapeplus.json5`), each `zh.name`, and the
  last section of `docs/radiant-audit.md`.
- Masochism Mask's prompts are literals ("Masochism Mask: choose one" and the two "choose twice"), and a
  prompt is state, so a replay of an older version would change hash: build them from
  `def_of(Some(&*ctx.state), ID).name` (ADDING_CARDS §3), which needs no kept script, and give
  `apps/web/src/i18n/zh-CN.json` the new sentences (R711000); the script file keeps its name or moves to
  `c065_anguish_amulet.rs` with the README's slug rule.
- Churnwalker's intro stays as composed: `apps/web/scripts/music/tracks.mjs` `INTRO_CARDS` writes a card's
  facts as the catalog printed them when its intro was composed, "so a later change to a card's tags moves
  no rendered file without a new render" (the Human tag would move it to the `human` family).
- The e2e: `e2e/support/cards.ts` finds #65 by its name; the deck fixtures' descriptions name it.
- A card that counts Humans now counts Blood Bonder: `cargo jackioh classify` names them for `--plays`.

**Part C: set plumbing.** `SetName::Vainglorious` held, the tags, the §8.15 note, the catalog entries.

**Part D onward: the cards**, in slices built against the landed engine, as FvH's stage B:

| Slice | Cards |
| --- | --- |
| D1 | Crit and Power-Items: #19, #20, #21, #24, #25, #26, #27, #28, #29 |
| D2 | Cast on Discard and the plain spells: #1, #2, #3, #14, #31, #32 |
| D3 | Defense-Items: #5–#12, #33 (needs E4) |
| D4 | Units and tokens: #13, #13.1, #15, #16, #17, #18, #18.1, #4.1 |
| D5 | The animated weapons: #22, #23 (needs E4's Equip) |
| D6 | Utility: #30 |
| D7 | #4 and #4.2–#4.5, and the named lists, once their text arrives |
| P1 | every entry's card text, voice lines, Chinese, audio entry and radiant-audit row |
| P2 | every entry's art and FX, the Crit "!" and the keyword visuals |

## VG6. The road to staging

Each part lands on `main` through a pull request with every required check green (`rust`, `web`,
`e2e smoke`, `db`, `bot selftest`; CLAUDE.md rule 12). The held set changes nothing players see until its
last part turns its row `Shipped`; part B goes live on its own, through its fragment. The tracker #5865
records each step.
