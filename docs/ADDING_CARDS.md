# Adding a card

Read this before any card work. It is the procedure for a **standard** card: one whose text is made of
verbs, keywords and filters the engine already has. Anything else is [§6](#6-a-card-the-engine-cannot-express-yet).

It was first written by reading C+ #5 Guy Att, #6 Wrong-House Attacker, #77 Anti-Softlock and the Rush Token, grepping every file that
names a card of each kind, and adding a dummy Classic+ unit (a vanilla (1) 1/1 Human) to a scratch worktree and running every gate;
since v0.3.0 the cards are Rust, and the files and gates below are the Rust ones. The contract a card file is held to is
[`crates/cards/README.md`](../crates/cards/README.md). Its voice lines are rendered by a synthesizer you install once, or by GitHub's runners: [§7](#7-rendering-the-voice-lines).

Before you write a hook, look for what already does the job: the prelude's read helpers, the `effects` verbs,
the random pools in `crates/cards/src/query.rs` and a card with the same keyword. The engine's README,
[Reuse before you write](../crates/engine/README.md#reuse-before-you-write), maps them, with the testkit's `scenario()` for the tests.

## 1. The files, in the order to touch them

A Classic+ card is shown. Core cards live in `src/scripts/core/`, Classic in `src/scripts/classic/`. `cNNN_slug` is the card's spec
index in three digits after a `c`, then its slug with every `-` and `.` an `_` ([cards README §1](../crates/cards/README.md#1-the-card-file)).

| # | File | What changes | A gate fails without it |
|---|---|---|---|
| 1 | `spec/08-catalog/`, the note of the card's set: `8.7-classic-plus.md` for §8.7 (`8.1` to `8.5` Core, `8.6-classic.md`; `spec/07-tokens.md` for a token) | the card's row: the only source of card text (CLAUDE.md) | none |
| 2 | `crates/cards/catalog.json` | the entry, after the set's highest card index and before its shared tokens (`T-AI-…`); a token follows its card; it carries a `flavor`, chosen by [https://github.com/Jlore-Studios/JackiOh/blob/9c9bcbd99ad3e395f5e98cd62309f5993e6f438a/docs/polish/8-flavor.md](https://github.com/Jlore-Studios/JackiOh/blob/9c9bcbd99ad3e395f5e98cd62309f5993e6f438a/docs/polish/8-flavor.md) (a change to a flavor alone needs no fragment, R1437000). The file holds a card a line (R5289000): write the entry, then run `cargo jackioh format-json`, which lays it out | `catalog check`, `tests/cross/catalog.rs`, `format-json --check` |
| 3 | `crates/cards/src/scripts/classic_plus/cNNN_slug.rs` | the script and its tests in one file ([§2](#2-templates)) | the build: `build.rs` refuses a catalog id with no file; `acceptance.rs` (`scripts_every_card_file_holds_its_tests_or_names_its_prover`) refuses a script with no `mod tests` and no `// No mod tests: … (<file>.rs)` waiver. A card of a series calls its body in `src/scripts/series/` (R8784000, [cards README §1](../crates/cards/README.md#1-the-card-file)), which also says how one card leaves it |
| 4 | `crates/cards/tests/cross/catalog.rs` and `crates/cards/src/census.rs` | the card's fixture row in `CLASSIC_PLUS`; in `CENSUS` its set's `cards` (a token: its index in `card_defined_tokens` or `shared_tokens`) and its rarity's count, and in `tag_count` each tag it carries but Token. Every total and each set's fixture-row count is the census's sum | `tests/cross/catalog.rs`, `catalog check`, `cargo test -p jackioh-tools` |
| 5 | `docs/radiant-audit.md` | one row `\| <id> \| <name> \| <verdict> \| <reasoning> \|` in the last section: the verdict against R275 and R8853000 (the Radiant face aims at 2.5 times the base effect and no number is over 3 times it; doubling stats alone is not enough for a unit with text) and its reasoning are yours, and the name is `cargo jackioh names`'s | `tests/cross/radiant_standard.rs` |
| 6 | `apps/web/src/audio/card-audio.json5` | the card's entry in catalog order, its name comment written by `cargo jackioh names`: the voice of a Unit's play, attack and death lines (R1448), of anything else's cast line, and any effects (R655; the file's header says how). A card may also carry the recurring hooks, `startOfTurn`, `endOfTurn`, `whenever` (only when every trigger of its script declares its condition in `when`, R5194002), `activate`, `hit` and a Unit's `hurt`, each a voice, an effect or both (R5188000), and those of the hooks R5189000 marks, `onPlayHook`, `allyAttacked`, `allyAttack`, `startOfGame`, `entersHand`, `delayed` and a Unit's `whenAttacks`, `afterAttack` and `afterAttacked` (R5189001), and any hook's effect may be a list played in order (a wind-up, the release, a tail). The lines' words are row 7's. A card in a range the census lists (`sound-space.test.ts` `CENSUS_RANGES`, read from its set's file, `apps/web/src/audio/census/<set>.json5`, which a new set adds: #6050) meets its rarity's floor of sounds added (each effect of a list counted, R5192000) and stays under its ceiling of lines (R5188001), each new line in words no other line has (R5194001) | `voice-lines.test.ts`, `voiceData.test.ts`, `sound-space.test.ts`, the tools' `export_card_text.rs` |
| 7 | `crates/cards/card-text.yaml` | the card's entry in catalog order, its name comment written by `cargo jackioh names` (#2498; the file's header says how): its `flavour`, one short line in the source notes' voice, no rules words, at most 120 characters (R660); its `voice` lines, one for each hook row 6 gives a voice, under the hook's name, any of them a list, a pool the client picks one of each time (R5188000), and every line added since R5188001 four words at most; and its `zh` (row 11). Then run `cargo test -p jackioh-tools --test export_card_text`, which writes `crates/cards/flavour.json`, `crates/cards/chinese.json` and `apps/web/src/audio/voice-text.json` from it, and commit them. It is not card data, so no fragment claims it | `crates/tools/tests/export_card_text.rs`, `tests/cross/flavour.rs`, `apps/web/src/cards/flavour.test.tsx`, `voice-lines.test.ts` |
| 8 | a pinned pool, when the card joins one | `tests/cross/query.rs` names the pools the spec pins down card by card (the KY pool, the (1) Cost Traps, R35's Legendaries, …). No spec row or keyword list needs the card: `spec/CARDS.md`, the cards by keyword, tag and pool, is written from the catalog (#3804) | `tests/cross/query.rs` |
| 9 | `crates/cards/patches/pending/<slug>.json` | the fragment, `cargo jackioh patches …` ([§3](#3-the-patch-and-its-order)); the shipped history and the version sites move at promotion, not here | `patches check` |
| 10 | a Legendary or Mythic, or a token printed so: `apps/web/scripts/music/intros/cards/<family>.mjs`, `apps/web/src/audio/music-cards.json`, `assets/music/LICENSES.md` | its intro (R1352): a row (its facts, its `family`, one of those R5825000 lists, chosen by hand from the card's theme with a comment saying why when no tag names one, and a `tune` if it is hand-tuned), its `"intro": "intro-<id>"` entry, `pnpm --filter @jackioh/web gen:music` (FluidSynth and ffmpeg, Linux included) with the rendered file and manifest row committed, and its license row | `music-assets.test.ts` (the daily audio run) |
| 11 | `crates/cards/card-text.yaml` (the entry's `zh`, row 7) | the card's Chinese (R1303; the [translation guide](i18n.md) covers the other languages): `name`, `base` and `radiant` in Simplified Chinese, each face keeping exactly its English face's `{key}`s, plus `previews` exactly where the script declares `preview`; it is not card data, so no fragment claims it; no other language is owed a translation: a card whose English changed reads in English there once row 7's command has rewritten `crates/cards/languages/<tag>.json`, which you commit (R9596000), and `cargo jackioh translations` lists it for the next batch (R9599000); and the words of every sentence the script writes for a player (a label, a badge, a quest's goal or reward, a choice, a reason, and `number: <key as words>` for a new number's name) in `crates/shared/data/zh-CN.json` and, in the same change, under `sentences` in the `<tag>.yaml` of every language that is on (R10100000), then row 7's command again; and one entry in `apps/web/src/i18n/zh-CN.json` for each prompt the script writes as a literal (`"prompt": "…"`, both arms of an `if radiant`), written in Simplified Chinese with the card's `chinese.json` name where the prompt names the card (R711000) | `tests/cross/chinese.rs`, `apps/web/src/i18n/i18n.test.ts` (`R711000 every prompt a card script or the engine opens reads in Chinese`), `crates/scans/tests/acceptance.rs` and `crates/shared/tests/sentences.rs` (`r10100000_…`) |
| 12 | `apps/web/src/fx/cards/<set>.json5` (Stinkyscape's `stinkyscape-1` to 090, `stinkyscape-2` from 091) | the card's line in catalog order, its name comment written by `cargo jackioh names` (R2784000; the file's header says how): a motif per hook (`{ cast: { motif: "bolt" } }`, `cry` for a Unit), `{ bespoke: "<recipe>" }` with its recipe in `fx/cards/<set>/`, `{ setPiece: "<key>" }` for a card that clears the board (R2800000, `fx/setPieces.ts`), or `"none: <reason>"`; a Field Spell's or a lasting effect's standing look is an `aura: { look, palette?, scope }` beside its hooks or alone (R2787000), and a marquee Unit's entrance an `entrance: "<key>"` beside its hooks (R2794000); a new recipe's fixture goes in `RECIPE_FIXTURES` (`fx/motifs/gallery.ts`) so `/dev/fx` plays it ([https://github.com/Jlore-Studios/JackiOh/blob/cefa23e20e843ca685cb4bf4b9cce979b3aa0046/docs/polish/9-card-animations.md](https://github.com/Jlore-Studios/JackiOh/blob/cefa23e20e843ca685cb4bf4b9cce979b3aa0046/docs/polish/9-card-animations.md)) | `tables.test.ts` |
| 13 | `crates/shared/data/long-texts.json` | the card's long description (R5693000), when its text on either face names an effect without its target, uses an X or a "per" without saying what it counts, moves a card without naming both zones, or gives a trigger without whose turn, or gives a trigger a limit or a stop condition it doesn't state, or prints a short form or clamps and its whole text does one of those: its rules in whole sentences from its §8 row and its script, its numbers as its face's `{key}`s, a `radiant` entry where its faces' words differ (`crates/shared/src/face/long.rs` says how to write one). A card whose text says all that takes none. A change to a card's text or numbers updates its entry. An entry claims no card; a batch of them players should hear about takes a `--visual` fragment for its player note, as #5693's parts do | `cargo test -p jackioh-shared --features jackioh-engine/testkit --test shared r5693000` (an unknown id, an undeclared or left-out `{key}`, differing faces without Radiant words, an entry written twice) |
| 14 | `docs/art-direction/groups/<group>.json` | the card's line, in catalog order in the group it looks like: `name`, `status` (`todo`) and a one-picture `brief`; then `python3 scripts/art_direction.py accept <id>` (`docs/art-direction/README.md`) | none in CI; `python3 scripts/art_direction.py check` fails |
| 15 | `crates/cards/classes.json` and `docs/card-classes.md`, for a card a deck may hold and for no token or mode's own card | the card's class (R10929000, §5.5): its line in catalog order, `"<id>": "<Class>"`, and its row `\| <id> \| <name> \| <class> \| <why> \|`, a few words on what the card does. Pick the class whose §5.5 line says what the card does on both faces, or Neutral when any deck could use it, never by its set. A mechanic it prints narrows the choice: `crates/cards/class-mechanics.json` lists each one's classes, and a new mechanic or keyword takes a row there with its `why`. A card that names another (`refs`) has that card's class-only mechanics too; one that may never bring it, a random or chosen pick, goes in the row's `except` with the reason. The failing test prints the page's new counts to paste. A rename or a new mechanic on an old card edits the same rows | `tests/cross/classes.rs` |

The catalog and pool counts elsewhere (the web's deck builder, Almanac and patch tests, the e2e component specs) count
`catalog.json` and `patches.json` themselves and need no edit for a new card. The patch-list tests pin only the history shipped
before yours, so a pending-claimed card needs no edit there (R646). What stays hand-kept is the proof: `tests/cross/catalog.rs`'s rows and
`src/census.rs`, each set's counts, rarities, tokens and tag counts written once and never computed from `catalog.json` (#108, #2581).
BUILD's must-pass tables take no row for a new card; its own tests are the record (CLAUDE.md rule 6).
A card that rolls a chance or range it prints reports it with `report_chance`, `report_then` or `report_hit` (R8856000), keeping its script on the same side of the pools' code-line marks (`classify` lists the readers if it moves), and joins `CHANCE_DEF_IDS`; one that only
draws a random card, Unit or place takes a row in `docs/stats-audit.md`. `stats_audit.rs` and `acceptance.rs` fail without (R8856001).
A new tag needs no server migration: `seed-catalog` checks each entry's tags against the engine's `Tag::ALL`, and `public.cards` keeps no list of its own (R5435000).

**A card of a set that has not shipped** (R1420: the Meditative set was one while issue #496 built it, and the Meditative+ set while issue #1173 built it, until it shipped in v0.3.15, R1178000; the Stinkyscape set while issue #1836 built it, until its release, issue #1884, R1857000; the Training Grounds set while tracker #2193 built it, until its release, issue #2204, R2194000; and the Stinkyscape+ set while tracker #3533 built it, until its release, issue #3573, R3535000; the single-player Infinite Assault set was held, while tracker #4576 built it, on a stage of its own, `HeldSinglePlayer`, R4577000, until its release, #4597; and the Felinors vs Humans set while tracker #5220 built it, until wave 1's release, issue #5222, R5222000; the Stinkyscape++ set while tracker #5676 built it, R5680000, its foundation, issue #5680, having written every entry, row and a `STUB (#5680):` script; the Vainglorious set is one while tracker #5865 builds it, R5865100, its foundation having written every entry the designer gave text, its rows and a `STUB (#5865):` script, `docs/vainglorious-set.md` VG5 the slices that replace them) differs in five places, the Training Grounds paths below standing for any held set's (the Infinite Assault's foundation, issue #4602, wrote every entry, row and a stub script for #25–#240: each card part replaced its stubs with the scripts and their tests, and corrected its own rows where its build decided otherwise, under `docs/infinite-assault.md` IA11):
- Its script goes in `src/scripts/training_grounds/` (id `traininggrounds-NNN`, a token's `traininggrounds-NNN-k`; Stinkyscape's
  had entries outside the numbers too, `stinkyscape-t-<name>`). The foundation (issue #2194) wrote a stub for every entry there,
  `STUB (#2194):` in its header (the snapshots #41–#60 are part 2's, #2195, which adds their entries and scripts): a card
  part **replaces its stub** with the script and its tests, and updates its own entry's `loc` in `catalog.json` (`cargo jackioh
  catalog loc <path>`), the one line of the catalog it touches.
- Rows 1, 2, 4, 5, 6, 7 and 11 are already written. §8.11, §7's held table, the `TRAINING_GROUNDS` fixture, the census
  (`crates/cards/src/census.rs`), `docs/radiant-audit.md`, `card-audio.json5` and `card-text.yaml` list
  every card of the set (`docs/training-grounds-set.md` is its brief), so a card part corrects its rows only where its build decided
  otherwise.
- There is no row 9. The patches tool reads the catalog without the set, so its cards need no fragment until the release
  claims the whole set at once. The census's totals don't move either: they sum the sets that ship.
- The set's cards are in no pool that names no set, in no deck and in no random deck. A test that needs them there opens the set
  with the engine testkit's `preview_sets(&[SetName::TrainingGrounds])` (one thread, until its guard drops).
- `cargo jackioh fuzz` previews every set, so the card is fuzzed from the day it lands, while `golden record` deals from the
  shipped sets alone.
- Its `card-audio.json5` and `card-text.yaml` entries are written as for any card, but no voice file is expected for it until the set ships
  (`gen-voice.mjs --check` leaves it out, but for the Battlegrounds set, R9967002), so [§7](#7-rendering-the-voice-lines)'s rendering is owed by the release, not by the card.
  Its intro (row 10) is the release's too: the intros' totality test reads the sets that ship. (The Stinkyscape set's intros
  came early, with its look-and-sound part, issue #1883, R1883000, the Stinkyscape+ set's with its own, issue #3572,
  R3572000, and the single-player Infinite Assault set's with its own, issue #4596, R4596000, so no such release owes any.)
- Its picture is not the release's: the web's art tests hold every catalog entry, a held set's included, to its rarity's
  detail floor (R3331001) and every Legendary and Mythic to a motion recipe of its own (R3340000), so a held set's cards draw
  placeholder scenes from the day they land (`apps/web/src/cards/art/infiniteAssaultRecipes.ts`, R4577009; Stinkyscape+'s,
  R3572001), its set has its mark (`apps/web/src/cards/setMark.ts`, R2718000), and no default look reaches it until it ships
  (R3535000). That art is a change under `apps/web/src/cards/`, so its pull request takes a pending fragment claiming
  `--visual` (R2529000) though it claims no card, which `rust (classify)` asks for.
- Tests that count the catalog count the sets that ship (`set_is_open` in Rust, `setShips` in the web), never every entry, and a
  test that pins a list of cards reads the shipped sets or the held set's entries that have landed (`landed()` in
  `tests/cross/catalog.rs`, R1857000). `docs/training-grounds-set.md` TG3 says the rest (`docs/stinkyscape-set.md`,
  `docs/meditative-plus-set.md` MP3 and `docs/meditative-set.md` M3 for the earlier held sets' builds).

### A new set

A set is one row of the set table (`set_table!` in `crates/engine/src/wire/catalog_types.rs`, R3114000), which every per-set list
reads: `SetName`, the catalog order, the sets that ship, the deck codes' set offsets, `spec check`'s set names, the client's
`SetName` and `SHIPPED_SETS`, and the shadow ban's sets and ceilings (R3114001). To add one:
- Append its row at the table's end, `stage: Held`, with its name, its id segment (the name lowercased, `+` written `plus`, spaces
  and `-` taken out), the abbreviation ruling notes write before a `#` (`TG #12`), and its shadow-ban share, `(part, whole)`, or
  `None` while the ban takes none of its cards. Never move or remove a row: its place is the set's in the catalog order (R1420)
  and in the deck codes (R1410).
- Add its census entry (`crates/cards/src/census.rs`) after the last set the catalog orders and before the single-player
  sets' (the census lists the catalog order, then the single-player sets with cards), and its scripts folder, `src/scripts/<segment with _
  between its words>/`, with its first card.
- Run the workspace tests, which regenerate `apps/web/src/wire/generated/SetName.ts` (and `engineConfig.ts` when the set ships);
  commit the diff.
- The release that ships it changes its row's `Held` to `Shipped`, nothing else of the table. It also adds the set's row
  (a sample card and its mark) to `ROWS` in `apps/web/src/routes/almanac-sets.test.tsx`, which fails naming the set without it.
  A single-player set (R1846001) built card by card before its mode ships is appended `stage: HeldSinglePlayer` instead,
  which no pool reaches but one that names the set, and the release that opens its mode turns it to `SinglePlayer` (R4577000).

Its cards still need their own files, row by row above: the catalog entries, the fixture rows, the FX table
(`apps/web/src/fx/cards/<set>.json5`), the art, the sounds and the text.

### A Battlegrounds card

The Battlegrounds set (id segment `battlegrounds`, `BG #N`) holds the eight-player mode's own cards. It stays `HeldSinglePlayer`
for good (R9249052), so no pool, pack, deck, Almanac list or statistic of the card game reaches one, no fragment names one
(no row 9), and the census's totals don't move. A game pinned to an older version finds the set at the build's definition, as the
Puzzle Box's (R8363004), so `crates/run` looks its cards up under any version. Two kinds of card differ in what they touch.

**A rewrite** of a card players know carries `"lookOf": "<the original's id>"` in its catalog entry and wears that card's
picture, sounds, effects, intro and flavour line everywhere (R9249053, `apps/web/src/cards/lookOf.ts`). Its `name`, `type`,
`rarity` and `flavor` are its original's (`catalog check` holds them), its Chinese name too, and a test that means it uses its id,
since a name alone means the original. Copy BG #1 (`battlegrounds-001`); the files are:

| # | File | What changes |
|---|---|---|
| 1 | `spec/08-catalog/8.18-battlegrounds.md` | the card's row |
| 2 | `crates/cards/catalog.json` | the entry, last in the file, with `lookOf` after `loc`; then `cargo jackioh format-json` |
| 3 | `crates/cards/src/scripts/battlegrounds/cNNN_slug.rs` | the script and its tests |
| 4 | `crates/cards/tests/cross/catalog.rs`, `crates/cards/src/census.rs` | its row in `BATTLEGROUNDS`; the set's `cards` and its rarity's count |
| 5 | `crates/cards/card-text.yaml` | its entry with `zh` alone, no `flavour` and no `voice`; then `cargo test -p jackioh-tools --test export_card_text` |

It has no line in `card-audio.json5`, `fx/cards/battlegrounds.json5`, `music-cards.json`, the scene recipes, the motion and
diorama lists or `docs/art-direction/`, and `scripts/art_direction.py check` refuses one there. `docs/radiant-audit.md` takes a row
only when the Radiant face is not plainly double: other text or keywords, or a stat or a declared number that is not exactly
twice the base's (R9249054). Declare every number the text prints in `params`, so the same text serves both faces. As for any
card, a text that leaves its target or its count unsaid takes an entry in `crates/shared/data/long-texts.json` (row 13), a
prompt its Chinese in `zh-CN.json` (row 11), and a Trap its row in the bots' table (`crates/ai/src/config.rs`).

**A card new to the mode** has no `lookOf`. It touches the files above and those a rewrite borrows:

| # | File | What changes |
|---|---|---|
| 6 | `crates/cards/card-text.yaml` | its `flavour`, and its `voice` lines |
| 7 | `apps/web/src/audio/card-audio.json5` | its voices and effects (row 6 of §1) |
| 8 | `apps/web/src/fx/cards/battlegrounds.json5` | its line (row 12 of §1); the counts in `fx/cards/coverage.test.ts` and `routes/dev/fx.test.tsx` move |
| 9 | `apps/web/src/cards/art/battlegroundsRecipes.ts` | its row in `BATTLEGROUNDS_SCENE_CARDS`: what stands in the tavern |
| 10 | `docs/art-direction/groups/battlegrounds.json` | its brief; the first one creates the file. Then `python3 scripts/art_direction.py accept <id>` |
| 11 | a Legendary or Mythic: `apps/web/src/cards/art/motion.ts` (`RARE_CARDS`, at its end), `fx/cards/signature.test.ts` (`SIGNATURE_PENDING`); a Mythic also a diorama in `cards/art/dioramas/battlegrounds/`, listed in `dioramas/index.ts`, the first with the folder's row in `dioramas.test.ts` (`SET_DIRS`) | its motion, its place in the queue for a signature animation, its diorama |
| 12 | `crates/cards/patches/pending/<slug>.json` | a `--visual` fragment for the pull request, since row 9 is under `apps/web/src/cards/` (R2529000) |
| 13 | `apps/web/public/audio/voice/`, `apps/web/src/audio/voice-manifest.json` | its recorded lines ([§7](#7-rendering-the-voice-lines)): the set never ships, so they come with the card (R9967002) |

A pool of the mode's own names the set or the card (`"set": "Battlegrounds"`, or `defId`).

### A Jlore Jlards card

The Jlore Jlards set (id segment `jlorejlards`, `JJ #N`) holds the cards of that mode (§19), and is `HeldSinglePlayer` for good
as the Battlegrounds set is (R10370000). It has no rewrites, so a card touches every file of both tables above, under its own names:
`spec/08-catalog/8.20-jlore-jlards.md`, `crates/cards/src/scripts/jlore_jlards/`, `JLORE_JLARDS` in `tests/cross/catalog.rs`,
`fx/cards/jlorejlards.json5`, `JLORE_JLARDS_SCENE_CARDS` in `apps/web/src/cards/art/jloreJlardsRecipes.ts` and
`docs/art-direction/groups/jlore-jlards.json`. Its test starts in the mode with `scenario(…).jlards()` (`crates/engine/README.md`,
Jlore Jlards), its verbs are `effects/jlards.rs`'s, and it is sold only if `crates/engine/src/jlards/pool.rs` names it.

`golden check` pins one Jlards game. A card added to `DRAFT_POOL` or `PROPHET_POOL`, a change to a pooled card's cost or
rarity, a raised `JLARDS_EDITION` or another `JLARDS_*` rule number can move or refuse it: re-record it with
`cargo jackioh golden record --jlards-seed 215 --out crates/tools/tests/fixtures/jlards-golden.json` and put the hash it
prints in `JLARDS_HASH` (`crates/tools/src/golden.rs` and `crates/tools/tests/fixtures/hashes.rs`). The seed should also
replay with every pool rotated (`every_no_file_fixture_folds_to_its_pinned_hash_with_every_pool_rotated`); if 215 no
longer does, pick another and set `JLARDS_SEED` in both files.

### The Battlegrounds and Assault pins

`golden check` pins one Battlegrounds lobby and one Infinite Assault attempt. A change to Battlegrounds' content or rules,
a `BG_*` number, or a card the lobby's fights play can move or refuse the lobby: re-record it with
`cargo jackioh golden record --bg-seed 1 --out crates/tools/tests/fixtures/bg-golden.json` and put the hash it prints in
`BG_HASH`. It should also replay with every pool rotated
(`every_no_file_fixture_folds_to_its_pinned_hash_with_every_pool_rotated`); if lobby 1 no longer does, pick another and set
`BG_SEED`. A change to the bots or the fuzz driver leaves the recorded lobby folding, but fails the test that records it
again byte for byte: re-record it the same way. A card of the Assault's set added, removed or retagged, an `ASSAULT_*`
number or a change to how a day is dealt moves the attempt: re-record it with
`cargo jackioh golden record --assault-date 2026-11-23 --out crates/tools/tests/fixtures/assault-golden.json` and put the
hash in `ASSAULT_HASH`. Each hash has a twin in `crates/tools/tests/fixtures/hashes.rs`.

## 2. Templates

**Catalog entry** (C+ #6). `loc` is the script's lines of code, from `cargo jackioh catalog loc <script path>` once the script is written
([§3](#3-the-patch-and-its-order)); text is the printed text, with `{key}` where a number is declared in `params`, marked `"read"` when every line that
writes it reads it at one time or in one place: `"cry"`, `"combo"`, `"castOnDraw"`, `"awaken"` ("When this awakens"), `"evolve"` ("Evolve:" or "Evolves when"), `"handOrDeck"` or `"graveyard"` (R1748000, R3888001), with `"readOn": "base"` (`"radiant"`) when only that face's such lines do and the other face's lasting text writes it too (R2261001); `catalog check` holds the mark to the text. A Spell or a Field Spell declares every number it prints unless `tests/cross/params.rs` names why it is fixed
(R1748003); one that deals damage carries `"dealsDamage": true` (R1748001), a Spell lists in `"spellDamage"` the keys its face in hand shows raised by Spell Damage, each a hit's whole amount it deals as it resolves (`catalog check` fails a damage `{key}` neither listed nor kept printed in its `SPELL_DAMAGE_PRINTED` table, R8393001), and a Field Spell that uses its own Plague Counters
`"usesPlague": true` (R1748002). A token has
`"token": true`, `"rarity": "Token"` and the `Token` tag. A new entry, a token's too, carries a `flavor` (§1 row 2).

```json
"classicplus-006": {
  "id": "classicplus-006", "index": "6", "name": "Wrong-House Attacker", "set": "Classic+",
  "type": "Unit", "tags": ["Human"], "rarity": "Common", "token": false, "cost": 1, "loc": 3,
  "base":    { "attack": 1, "health": 1, "keywords": [{ "kind": "Rush" }, { "kind": "Lifesteal" }, { "kind": "Poisonous" }],
               "text": "Rush, Lifesteal, Poisonous" },
  "radiant": { "attack": 2, "health": 2, "keywords": [{ "kind": "Rush" }, { "kind": "Lifesteal" }, { "kind": "Poisonous" }, { "kind": "Reborn" }],
               "text": "Rush, Lifesteal, Poisonous, Reborn" }
}
```

**Header.** A script opens with a `//!` header ([cards README §1](../crates/cards/README.md#1-the-card-file)): its § row, the card's name and
the rulings it cites, then any line on how the script does it that the code does not show, never the card's text, cost, stats or rarity (#5315):

```rust
//! SPEC §8.13 IA #74 Parallel Instance (R4577000).
//! One summon of IA #74.1 into R64's leftmost free zone; the Radiant face's is Radiant.
```

**Script, keywords only** (`src/scripts/classic_plus/c006_wrong_house_attacker.rs`, its header comment left out). Keywords are catalog
data, so there is nothing to run:

```rust
use jackioh_engine::prelude::*;

pub const ID: &str = "classicplus-006";

pub fn script() -> CardScripts {
    let base = Script::default();
    // The Radiant face adds Reborn and doubles the stats: catalog data only.
    let radiant = base.clone();
    CardScripts { base, radiant }
}
```

**Script with an effect** (`c005_guy_att.rs`). Hooks return `Vec<Effect>` from the engine's effects and never touch state:

```rust
use jackioh_engine::prelude::*;

pub const ID: &str = "classicplus-005";

pub fn script() -> CardScripts {
    CardScripts {
        base: Script {
            cry: Some(hook(|_ctx| vec![destroy_all(json_as(json!({ "side": "self", "rows": ["backrow"] })))])),
            ..Script::default()
        },
        radiant: Script {
            cry: Some(hook(|_ctx| vec![destroy_all(json_as(json!({ "side": "any", "rows": ["backrow"] })))])),
            ..Script::default()
        },
    }
}
```

Read a declared number with `param(ctx, "draw")`, never a literal. Declared targets and modes go in `targets` and `modes`
([cards README §1](../crates/cards/README.md#1-the-card-file)). A card with no script of its own for one face reuses `base`.
A face whose Discover or Choose one, opened as it resolves, offers choices read off a zone the other seat cannot read (the
types its library holds, the numbers on a hand card) sets `secret_option_counts: true`, so the other seat is not told how many
it offers (R2739000).

**Tests**, at the bottom of the same file (in the shape of C+ #6's; printed cost and stats need no test, `tests/cross/catalog.rs` proves them). Build every game with the crate's `scenario()`
(`use crate::scenario;`), which registers the shipped cards first, and name a test after the ruling it pins (`fn r64_the_copy_lands_in_the_leftmost_free_zone`):

```rust
#[cfg(test)]
mod tests {
    use super::ID;
    use jackioh_engine::testkit::*;

    use crate::scenario;

    #[test]
    fn radiant_enters_the_field_when_played() {
        let mut s = scenario(json!({ "p1": { "hand": [{ "def": ID, "radiant": true }] } }));
        s.play(ID, json!({}));
        s.expect_in_zone(ID, "field");
    }

    // …one case per behavior in the spec row, base and radiant separately.
}
```

**Shared test helpers.** `crates/cards/src/lib.rs` holds the helpers the card tests share, each `#[cfg(test)]` and taken
with `use crate::<name>;`; use them rather than a copy: `scenario` (the shipped cards registered, then the testkit's),
`js` (an engine value as JSON, never `serde_json::to_value(…).expect(…)`), `merged` (TS `{ ...base, ...over }`: a
side's setup over its defaults), `matches_object` (TS `toMatchObject`), `filler(count)` (`count` Stockpiles, Core #5,
for a library), `ids` (the cards' ids), `def_ids` (the cards' def ids), `events_json` (the events so far, as JSON), `unit_or_blank`,
`stand_in_backrow`, `give_flying`, `give_lucky`, `built_starship` (p1's Dormant Starship built from the pieces
given, #1859), `launch_starship`, and `upgrade_number`, `degrade_number`, `can_upgrade_number` and
`can_degrade_number`. Take the engine testkit's `Scenario::unit_at`, `pick::…`, `must` and `nonempty` the same way;
`crates/scans/tests/acceptance.rs` refuses a copy, and a `register_all();` on the line above a `scenario(` (#1826, #2023, #2930). Read events and offered actions through `Scenario::count`, `last_count`, `events_of`, `last_events_of` and `offered(seat)` rather than a copy (#3504). Read an open prompt's Mode options through `Scenario::prompt_modes` (or `prompt_modes_of(&pending)` for a prompt you hold) and answer one with `pick::mode`; the acceptance scan refuses a hand-written `Selection::Mode { option } => option.clone()` (#3796). Read one card's offered plays through `Scenario::plays_of`, `can_play` and `play_targets` (`plays_in` for a state you hold or another seat, `is_play_of` for one action, `pick::instance_ids` for the ids among targets); the scan refuses a copy of those names (#3913). Aim a play with `pick::targets(pick::id(..))`, `pick::targets(pick::instance(..))` or `pick::targets(pick::hero("p2"))`, and in the rules tests look a card up with the harness's `live` (an owned copy) or `live_mut`; the scan refuses a copy under another name (#3827). Keep a local helper only when its body differs. A loop over what a test expects to find (the cards drawn, the cards added) goes through `nonempty(items, what)` first, since a loop over nothing passes; and no test notes a value in a bare `let _ = name;`: compare it or never capture it (the acceptance scan refuses one, #3914).

**Helper cards** (#3486). A test that needs only a card's numbers (some 3-cost 9/9, a textless Spell to fill a
hand) names a stand-in, a card its id spells out, `const BIG: &str = "stand-in (3) 9/9";`, rather than a real
card a balance patch may change; the grammar is in `crates/engine/src/testkit/stand_in.rs` (`"stand-in (1) 4/4
R12/12"`, `"stand-in (4) 7/7 Armor 7"`, `"stand-in (1) 3/3 Rush, First Strike"`, `"stand-in (0) Spell"`, `"stand-in
(1) Trap"`). A helper kept for its text, name, tag or set keeps its real id, with the card's name in its comment
and an optional role, `const KILL: &str = "core-016"; // Hit Job: the removal`, which `cargo jackioh names`
writes. No comment beside a real card's id gives a cost or stats: `names --check`, which a `jackioh-tools` test
runs over the card tests, refuses one.

## 3. The patch, and its order

A change to a card is a patch (R388, R646). No one names its version: `patches ship` names it when it
ships (R1366000, R3944000): a major when a set ships or the owner names the release one
(`--major <issue>`, R9280001), and otherwise a micro (the next letters), however
many cards it reprints or plays, for wording alone and for a change to how cards look
(`apps/web/src/cards/`, claimed with `--visual`, R2529000); never reopen a shipped one. Once a day
`patches cut` rolls the micros since the newest major or patch into the day's patch, `v0.X.Y`, the
release players read ([issues-and-patches.md](issues-and-patches.md), Version numbers). A change to a card's text or numbers also updates its long description, if it has one, or writes one when the new text is shorthand ([§1](#1-the-files-in-the-order-to-touch-them) row 13, R5693000). A branch claims its card changes with a pending fragment:

```
cargo jackioh patches "<title>" --source "<issue or PR>" --notes "<what changed>" [--plays <ids>] [--rule] [--restarts <ids>] [--visual]
```

It writes or updates `crates/cards/patches/pending/<slug>.json`, named after the title, containing the
title, sources, notes, the player note and every catalog id the patch changes. A card whose script (or
an engine rule) changed how it plays with no catalog change is claimed with `--plays`, and a rule every
game meets with `--rule`: `cargo jackioh classify --base origin/main --parent-bin <main's jackioh>`
names them, and CI's `rust (classify)` fails a pull request whose fragments claim less or more than it
finds (R1370000). A script edit that crosses 10, 20, 40, 60 or 100 code lines plays the cards that read
the complexity levels or the simple cards (FvH #114, S #109, S #111, and the random fuses that name
`simplest`, R5560000) differently, so `classify` asks a fragment to claim them with `--plays` (R5558000).
Only the owner restarts a card's statistics with no change: `--restarts` names cards whose play did not
change, which `patches ship` adds to the patch's plays so they start over, which no game backs and so no
check refutes, and which `patches check` fails on a card any fragment claims a change of; its player note
says so in one `balance` line naming each card in full (R8341012).
A new script that calls `fuse_random_into` or `fuse_generated` names `simplest`, `true` to draw only its
pool's simplest cards or `false` with a comment saying why, and `crates/scans/tests/acceptance.rs` fails
one that does not (R5560000). It never changes the shipped
history, its snapshots or the catalog version. The player note, `player` (R724001), is what the Patch
notes page shows of the patch: no flag sets it, so write it into the fragment by hand, a short title
and one fact per line under `new`, `balance`, `changes`, `text` and `fixes`
([issues-and-patches.md](issues-and-patches.md), Patch notes players read); running the command again
keeps it. No card data holds win rates: M #50 CN Tech and M+ #2 NA Tech read the snapshot of the
server's cached card stats each game is handed as it starts, so a new set's cards rank as soon as their
games are filed, and nothing is refreshed by hand (R3049000). `cargo jackioh patches check` must pass
before the branch merges, and fails while the note is empty.
The post-merge promotion (`patches-ship.yml`) runs `cargo jackioh patches ship`: it snapshots the patch
before it with the cards the fragment claims as the catalog holds them (R1280000), appends the shipped
patch and bumps the catalog version wherever it is written; the binaries compile it in from
`patches.json`.

Replays fold a game under the version it was played on (R767000): the build carries every older
shipped version's definitions, rebuilt from the snapshots, and the frozen win-rate table it shipped with,
if any (R1329000), which its games read unless they hold a snapshot (R3049000), and runs
its own scripts for them. A patch
that changes what a card's script does, not only a number in its definition, keeps the script it
replaces: add `(ID, "fragment:<stem>", a fn that builds the old scripts)`, `<stem>` your fragment's
file name in `crates/cards/patches/pending/` without `.json`, to `KEPT_SCRIPTS` in
`crates/cards/src/history.rs`. `patches ship` records each version's fragment, and the build reads the
key as the version just before the one your fragment shipped as, or the newest shipped version while it
is pending, so a version shipped while you wait in the merge queue is covered (R4779000). A later part
of a split patch keys by a fragment still pending or by its own. Rows keyed by a version stay;
`patches check` fails a key naming no shipped version nor fragment, and a pending fragment named as one
already shipped. When `classify` finds no card playing differently (the change shows only in a stolen or
random cast, which its forced games never reach), the fragment claims no `--plays`, so no card's
statistics restart: the kept script keyed by it is its claim (R4844000). Without it, the replays that script would change are
refused by their final hash rather than shown wrong. `cargo jackioh carried` plays every era of every carried
catalog and folds it back, so a kept script that is missing and panics there fails it (R4382000, R4382001). A script that writes its card's words into the
state (a badge, a prompt) reads them with `def_of(Some(&*ctx.state), ID)`, the definition the game
folds under, never `crate::card_def`, the build's: then a patch to those words keeps no script.

A shipped card's `loc` is frozen: nothing recomputes it, and a refactor of its script leaves it as it is. A card in no shipped
snapshot, as every Infinite Assault card is, has no frozen one: an edit to its script sets its `loc` to the new count, which no
fragment claims (R8817001). That count, and a new card's, comes
from `cargo jackioh catalog loc crates/cards/src/scripts/<set>/<file>.rs` (its non-blank, non-comment, non-`use` lines above
`#[cfg(test)]`), written into its entry by hand; `cargo test -p jackioh-tools` fails on an entry without `loc`, and on a `loc` the
newest shipped snapshot lacks or holds otherwise that is not this count. In a patch split over several PRs, only the part that
changes card data adds the fragment ([issues-and-patches.md](issues-and-patches.md)).

## 4. Gates, and what a new card breaks that is not your card's fault

Run, from the repo root:

```
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo jackioh catalog check
cargo jackioh patches check
cargo jackioh spec check
cargo jackioh names --check                               # every name comment is the catalog's; without --check it writes them
cargo test -p jackioh-cards c006_wrong_house_attacker    # your card's own tests first
cargo test --workspace --features jackioh-engine/testkit,jackioh-engine/ts
cargo jackioh fuzz --seeds 200                            # CI's wave; plain `cargo jackioh fuzz` plays 1,000
cargo jackioh fuzz --seeds 200 --cards core-006           # your card in both decks of every seed (a set's name: its cards in turn)
pnpm --dir apps/web test                                  # the voice lines and the flavour line
```

A plain wave deals any one card in fewer than one seed in ten, so CI's `fuzz --seeds 200` also plays the cards your pull request changes (#3113): each card whose script code or catalog entry moved, or that a pending fragment claims, goes into both decks of a wave of its own, and its fused pairs are played, in the log as `changed cards:` and `changed fused pairs:`. A card of a set that has not shipped is included, and a wording or flavor edit is not. Run the `--cards` wave by hand too, with `--handicap` as well, to see it before you push: the gate plays only the 1v1 wave. Replay one fuzz seed with `cargo jackioh fuzz --from <seed> --seeds 1`, or a `--cards` failure with its `reproduce:` line.

One more card shifts every random draw from the pool (R380), so tests and games that were lucky stop being so:

- **Seed-pinned tests** ("the first Discover offers Speciesist, the second Twisted Sorcerer"): pin no pool's roll (#848). A test that
  needs a roll to land one way searches at run time with the testkit's `seed_where(prefix, accept)` or `cursor_where(seed, accept)`
  (bounded by `SEED_SEARCH_BOUND`; `accept` builds the position and reads where the roll landed), or builds the position directly, and
  a test about a Craft a Card result and not about its offers builds the fused card with `cross::craft_fused` (R77). Keep a search
  within a few hundred tries. `sh scripts/pool-probe.sh` runs the cards', AI's, server's, tools' and shared logic's tests with every random pool rotated
  one place (#3117), by hand, and super.yml's daily tests run the cards' that way through `crates/tools/tests/pool_probe.rs` (#4181). A
  pull request that changes the cards runs their tests that way too, in `rust (pool probe, cards k/K)` (#6114). A test that fails
  any of these leans on a roll, so convert it. A test of a pool's content or order reads it under `with_pool_shift(0, …)`.
- **The cross-build replay** (`cargo jackioh classify --base origin/main --parent-bin <base build's jackioh>`, which `rust (classify)`
  runs on the pull request) records golden-seeded games on your build with `golden record` and has the base build replay them with `golden check --file`;
  a divergence names the seed, the step and the hash. Nothing is committed (the 240 golden traces were retired in #2578), so nothing is
  re-recorded.
- **The fuzz waves** play seeded games and may now draw a game nobody has played. Four latent bugs came out this way, all fixed: a fused
  card of two ingredients that define `targetChecks` threw from `legalActions` (#104), a client table made the animation runner replay a
  whole event window (#106), `determinize` put a Siphon Squad in a hidden slot the seat's own view rules out (#107), and a deeply nested
  fusion resumed Final Gambit's step against the wrong ingredient (#105). If a wave fails at a seed that has nothing to do with
  your card, print the failing game's state, find which card the panic or the diff names, and file it rather than editing the test. A failure you fix or file gets a record in `crates/tools/fuzz-corpus/` in the same change (its README), so its deal survives the next card.
- **The perf corpus** (`crates/tools/perf-corpus/`, #4924) pins its games' decks, its Battlegrounds lobbies' content ids, its
  Jlards shops, its Assault attempt and its dungeon run's whole content, so a new card re-deals none of them. A removed or renamed id of
  any of them but the dungeon run, which reads no live card, fails `cargo jackioh perf` and the
  per-pull-request `tests/perf.rs`, naming the record: add its `retired` marker and run `cargo jackioh perf --pin` (its README).
  A new card joins none of them; a new set's release fails `perf.rs`'s set-coverage test until a `PERF_*` range is widened and
  `perf --pin` run, so one record holds a card of it.
- **The fused-pair sweep** (`cargo jackioh fused-pairs`, #2381) fuses the text of every card with a Death, a trigger, a start- or
  end-of-turn hook, an aura or a fused hook onto every fusable Unit, and plays each pair until the board settles. A new card with one of
  those hooks joins the texts, and a new Unit joins the bodies, so the pull request's stride sample can move onto pairs nobody has
  played. A failure prints both ids, the seed and `cargo jackioh fused-pairs --pair <body>+<text>`, which plays it again on any day. Fix
  it, or file it and list the pair in `KNOWN_OPEN` (`crates/tools/src/fused_pairs.rs`) with its open issue; never skip it any other way.
- **The carried-catalog sweep** (`cargo jackioh carried`, #4382) plays each card on every older catalog the build carries, one era
  for each run of versions over which its definition and kept script stay the same, and folds the game back as a replay pinned to
  that version. The `fuzz` gate plays the eras of the cards you changed, and the whole sweep runs daily. A failure names the version,
  the card and the stage and prints `cargo jackioh carried --catalog <version> --card <id>`, which plays that era again: usually a
  current script reading what the old definition lacks, or making a card the old catalog lacks, which a kept script fixes. Fix it
  or report it; never skip it.
- **A card with an Activate on both faces** (#6770), a token included, fails `every_activate_card_is_listed_or_waived` in
  `crates/ai/src/config.rs` until it is in `AI_SEARCH.activation_line_def_ids` or in `ACTIVATION_LINE_WAIVED` with the reason it is
  not listed. A card is listed when Hard never plays it and its worth is its Activate's use on the turn it lands (R5679001); a listing
  is a change of its own, with a ruling and `discount_lines.rs` beam tests, as R6495000's. A new card has no sweep yet, so waive it
  as "unjudged" with its issue, and a card that loses its Activate fails until its waiver goes.
- **A card with a `starshipLaunched` trigger on both faces** (#6879), a Starship Piece's "When launched" or any card's answer to a
  launch, fails `every_launch_card_is_listed_or_waived` in `crates/ai/src/config.rs` until it is in `AI_SEARCH.launch_death_def_ids`
  or in `LAUNCH_DEATH_WAIVED` with the reason it is not listed. A listing is a change of its own, with a ruling and a re-screen
  (R5678001). A new card has no sweep yet, so waive it as "unjudged" with its issue, and a card that loses its launch trigger fails
  until its waiver goes.
- **A card whose text prices cards, clears a board, says "perfect" or answers an attack from the backrow** (#7155), a token
  included, fails its hold in `crates/ai/src/config.rs` until it is listed or waived with the reason it is not listed: a price clause
  on the seat's cards ("Your Spells cost (1) less", "It costs (0)") `every_discount_card_is_listed_or_waived`
  (`AI_SEARCH.discount_def_ids` or `DISCOUNT_WAIVED`); a Spell whose "all", "every", "each" or "random" reaches Units, enemies,
  permanents or cards on the board `every_clear_card_is_listed_or_waived` (`clear_def_ids` or `CLEAR_WAIVED`); "perfect"
  `every_expensive_card_is_listed_or_waived` (`expensive_def_ids` or `EXPENSIVE_WAIVED`); a Trap or Field Trap triggered by an attack
  `every_attack_trap_card_is_listed_or_waived` (`ai_turn_trap_ids` or `ATTACK_TRAP_WAIVED`). The holds read the printed text (the
  Trap one the scripts), so a card that only words like one fails too: waive it with what it does instead. A listing is a change of
  its own, with a ruling and beam tests (R7036000, R5858000). A new card has no sweep yet, so waive one that could be listed as
  "unjudged" with its issue, and a card reworded out of a shape fails until its waiver goes.
- **A card that starts a rest-of-game effect** (`for_rest_of_game`, R9127000), a token included, fails
  `held_effect_starters_are_listed_or_waived` in `crates/tools/tests/tree.rs` until it is in `AI_HELD_EFFECT_CARDS`, which its
  play belongs in, or in `HELD_EFFECT_WAIVED` with the reason its play is not cast to price it (`crates/ai/src/config.rs`).
- **A card the AI might hold back** (#7209), a token included, fails its hold in `crates/ai/src/config.rs` until it is listed or
  waived with the reason the hold's premise fails for it: a sentence that draws, exiles, discards or destroys a whole deck, a list's
  included ("Draw your deck", "Exile your hand, deck, graveyard and board") `every_last_resort_card_is_listed_or_waived` (`AI_LAST_RESORT` or `LAST_RESORT_WAIVED`), and a listed one
  that empties it undrawn `every_refilled_last_resort_is_listed_or_waived` (`AI_LAST_RESORT_REFILLED` or
  `LAST_RESORT_REFILLED_WAIVED`); a field glow beside a start-of-turn hook on one face, or a printed start-of-turn Tribute, destroy or
  exile of itself, `every_doomed_card_is_listed_or_waived` (`AI_HELD_WHILE_DOOMED` or `HELD_WHILE_DOOMED_WAIVED`); a Unit face that
  can neither attack nor defend and has no Taunt `every_unsupported_card_is_listed_or_waived` (`AI_HELD_UNSUPPORTED` or
  `HELD_UNSUPPORTED_WAIVED`), Tradable or not. A listing changes what the AI plays, so it is a change of its own with a ruling, as
  R4783040, R5691020 and R5691021 were; until then waive a card that could be listed as a listing candidate with why.
- **A Field Spell whose turn hook reads the zones beside it** (#10125), a token included ("Start of turn: Exile the cards beside
  this"), fails `r7981005_every_lane_hook_card_is_waived` in `crates/ai/src/config.rs` until `LANE_HOOK_WAIVED` names it with the
  reason, "unjudged" with its issue for a new one. Pricing a hand copy in each backrow zone it can take, as `AI_LANE_UNIT_HOOKS`
  does for S+ #40 Mender, is a change of its own with a ruling (R7981005, R10126000).
- **A renamed card** (a patch that changes a `name`): run `cargo jackioh names`, which writes the new name into the comment beside its id in `card-audio.json5` (R655), `card-text.yaml` (#2498) and its `fx/cards/` table (R2784000), and into its row in the audit's last section. The audit row of a card older than #3111 still holds its name in its `Card` cell, and `tests/cross/catalog.rs`'s fixture row too: edit those by hand.
- **A card patched to Legendary or Mythic** (or a token's `printedRarity`) fails `music-assets.test.ts` until it has row 10's intro, and one
  patched down from either until its `intro` is taken out (R1352).

## 5. Do not read

These look relevant and do not change for a standard card: `crates/cards/src/lib.rs` and `build.rs` (the registry is generated: there is
nothing to wire), the snapshots in `crates/cards/patches/`, `crates/engine/**` (unless the text needs a new verb,
[§6](#6-a-card-the-engine-cannot-express-yet)), `apps/web/src/cards/**` (faces and art are drawn from the catalog; procedural art needs
nothing), `crates/server/src/**` and `crates/ai/src/**` (they read the catalog), `e2e/fixtures/decks/*.json`, `reviews/`, `https://github.com/Jlore-Studios/JackiOh/blob/2c11d3a71f9472aadf1f5d75be0ef3a601e8dc3b/docs/polish/reference.md`,
`docs/v0.3.0/`, and the designer's source notes (`JackiOh_*.md`).

## 6. A card the engine cannot express yet

When the text needs a verb, keyword, filter or board fact that no card uses: find where the most similar existing mechanic lives, add the new
one beside it in that pattern, and test it there. A verb is an effect in `crates/engine/src/effects/` (re-exported by `effects/mod.rs` and the
prelude), a new board fact goes in `crates/engine/src/query.rs`, a new keyword also needs its row in spec §6.1 (the web glossary reads that
table), and no list of the cards that print it (`spec/CARDS.md` holds that). A new random pool a spec row would name card by card is a named
function in `crates/cards/src/query.rs` and a row of its `POOLS`, which the script calls and the row links (`[[CARDS#<name>]]`, #3804). Engine tests that need the card's behavior use a fixture script in `crates/engine/tests/rules/fixtures/`. Keep the card's script a
list of those effects (CLAUDE.md rules 4 and 5). A rule the spec does not decide is a new ruling note with a proving test (CLAUDE.md rule 3).
No escalation step.

## 7. Rendering the voice lines

Every card needs its voice lines **rendered**: `apps/web/src/audio/voice-assets.test.ts` (B35, B36, B37, R501) expects an `.m4a` per line in
`apps/web/public/audio/voice/` and a manifest entry. Every voice is a Kokoro-82M blend (R5526000), so `pnpm --filter @jackioh/web gen:voice`
renders them on Linux, macOS or Windows with ffmpeg and a Python 3.10 to 3.12 that has `apps/web/scripts/kokoro-requirements.txt` (its
header says how to install it; the weights, about 330 MB, download on the first render). A new card's lines take a minute or two. Without
that, write the `card-audio.json5` entry and the `card-text.yaml` lines (the text needs no tool but the export, row 7; a Unit has a play, an
attack and a death line, R1448) and push a commit whose message holds `[gen:voice]`: the `voice` workflow renders the lines on GitHub's
runners, commits them back to the branch, and runs `node apps/web/scripts/gen-voice.mjs --check` (R1448). Its commits start no CI, so push
once more afterwards. The workflow starts only for a push that changes one of the files a line is made from or the workflow writes (its
`paths:` in `.github/workflows/voice.yml`: `card-text.yaml`, `catalog.json`, `apps/web/src/audio/`, `apps/web/public/audio/voice/`,
`engineConfig.ts`, `gen-voice.mjs` and the scripts it runs, and the workflow itself; #7262). A push that adds a card's `card-audio.json5`
entry and `card-text.yaml` lines does; a `[gen:voice]` push that touches none of them starts nothing, so a re-render with no file changed
needs the manual run (Actions → voice → Run workflow). Without either, say in the PR that the audio is owed. A hook that is only an effect renders nothing, so it is never
owed. A line whose word has no vowel ("Bzzt", "Shh") needs a spoken form in `apps/web/scripts/kokoro-spoken.json5`, or Kokoro spells it
out; `voice-lines.test.ts` names any that lacks one. The asset tests run in the daily super run, not on a pull request.
