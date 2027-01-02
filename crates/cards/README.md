# `jackioh-cards`

The catalog entries of every set, Core (spec §8.1–§8.5), Classic (§8.6, and Glitch, a
hidden token), Classic+ (§8.7), Meditative (§8.8), Meditative+ (§8.9, shipped in v0.3.15 by #1187),
Stinkyscape (§8.10, the Dormant Starship among its cards, shipped by #1884, R1857000), Training
Grounds (§8.11, shipped by #2204, R2194000), Stinkyscape+ (§8.12, shipped by #3573, R3535000), Felinors vs
Humans (§8.14, shipped by #5222, R5222000), Stinkyscape++ (§8.15, shipped by #5677, R5677000), Vainglorious
(§8.16, R8144000) and Vainglorious+ (§8.19, shipped by #9663, R9663000), and the
single-player Infinite Assault (§8.13, 240 cards, held on a stage of its own by R4577000 and open since #4597:
in no deck and no pool that names no set, though an `everySet` pool does reach it, R1846001, and in no census
total or tag count), each set's counts written once in `src/census.rs` (#2581).
A set the catalog holds before it ships, as Meditative was while issue #496 built it, Meditative+
while issue #1173 did (R1178000), Stinkyscape while issue #1836 did, Training Grounds while tracker
#2193 did, Stinkyscape+ while tracker #3533 did (R3535000), Felinors vs Humans while tracker #5220 did
(R5235000), and Stinkyscape++ while tracker #5676 did (R5680000), is in no pool that names no set, no deck and no random deck until the patch that lists it in `SHIPPED_SETS`
(R1420), counts toward none of the census's totals, and a test opens it with the testkit's `preview_sets`; one script file per entry with its tests inside it; the catalog query every random pool goes through; and the
catalog's patch history. This file is the contract between the card files. The spec (`spec/08-catalog/`,
a note a set, for every card, `spec/07-tokens.md` for the tokens) is the only source of card text; when it and this
file disagree, the spec wins. [`docs/ADDING_CARDS.md`](../../docs/ADDING_CARDS.md) is the procedure
for adding, changing or removing a card (CLAUDE.md rule 10).

```
crates/cards
├── catalog.json        the card data, proved against spec §8 by tests/cross/catalog.rs
├── classes.json        each deck card's class (R10929000), edited by hand; docs/card-classes.md says why
├── class-mechanics.json  which classes print each mechanic, and the exceptions (R10929000)
├── card-text.yaml      every card's words but its rules, edited by hand: flavour, artist, voice lines,
│                       Chinese, and the portraits' emote lines (#2498); not card data
├── flavour.json        flavour lines and artist credits (R660), generated from card-text.yaml
├── chinese.json        Simplified Chinese names and faces (R1303), generated from card-text.yaml
├── chinese-terms.json  the frame's Chinese words: types, tags, rarities, keywords, labels (R1303)
├── languages/          every other language's card words (R9596000): `<tag>.yaml`, edited by hand, and
│                       `<tag>.json`, generated from it; absent until the first one is written
├── top_win_rates.json  the ten cards xxFreshJack casts from, a table a major (R9533000), written by
│                       `cargo jackioh winrates --top`
├── patches/            the catalog's history (R388, R646, R5268000):
│   ├── patches.json    every shipped patch, in ship order
│   ├── order.json      the cards' order every delta is folded in
│   ├── deltas/         one {set, unset} delta per patch, <version>.json (R5268000)
│   ├── win_rates/      the frozen win-rate tables, versions.json maps versions to files (R1329000, R5268001)
│   ├── card_metrics/   the BUSTED and complicated lists, versions.json likewise (R2173000, R5268001)
│   ├── records/        each version's win-rate records (R3882000)
│   ├── shipped.json    each patch's commit and blobs
│   ├── index.json      each card to the versions it changed in
│   ├── aliases.json    the version retcon's map (R1371000)
│   ├── technical.json  the technical log (R1369000)
│   ├── pending/        one fragment per patch being built
│   └── held/           a note that waits for a mode to open, which no tool ships (R9265001)
├── build.rs            generates the registry from src/scripts/**, compiles the catalog version in,
│                       cuts every card's code block from its script (R1183004), and counts every
│                       script's code lines into the BUSTED and complicated lists (R1846000),
│                       lists the scripts that owe an extra turn (#3116), and the ones that call a
│                       verb rewriting a card's text (#4609)
├── clippy.toml         the purity lint (CLAUDE.md rule 4), the engine's file
├── src/lib.rs          CATALOG, CATALOG_IDS, CATALOG_VERSION, card_def, register_all, the registry
├── src/query.rs        spec §5.1's catalog.query, the only random-pool source
├── src/history.rs      the carried versions, rebuilt from history.json and its tables (R767000)
├── src/patch_history.rs the patch history as a card's stats window and play versions read it (R1367000, R4675000)
├── src/versions.rs     the two schemes a catalog version is named by (R1371000)
├── src/snapshot_fold.rs the shipped snapshots as the deltas fold to them, tests only (R5268000)
├── src/code_lines.rs   a script's code lines and its flags, shared with build.rs and the tools (R1846000, R2173000)
├── src/automa.rs       the Automa Units' Tribute, Burns and Overload Cry (R5382004)
├── src/ky_last_exam_bank.rs S #4.2 KY's Last Exam's problem bank (R1870002)
├── src/stinkyscape_family.rs the Stinkyscape families' shared card-test bodies, tests only (#3483)
├── src/war_doctrine.rs the War Doctrine text S #137 and S #176 share (R5106000)
├── src/census.rs       each set's cards, tokens, rarities and tag counts (#2581)
├── src/ky_test_bank.rs C+ #42 KY's Test's problems (R420)
├── src/scripts/
│   ├── core/           one Core card or token per file
│   ├── classic/        one Classic card per file
│   ├── classic_plus/   one Classic+ card or token per file
│   ├── meditative/     one Meditative card or token per file (shipped in v0.3.5, R1420)
│   ├── meditative_plus/ one Meditative+ card or token per file (shipped in v0.3.15, R1178000)
│   ├── stinkyscape/    one Stinkyscape card or token per file (shipped by #1884, R1857000)
│   ├── training_grounds/ one Training Grounds card or token per file (shipped by #2204, R2194000)
│   ├── stinkyscape_plus/ one Stinkyscape+ card or token per file (shipped by #3573, R3535000)
│   ├── felinors_vs_humans/ one Felinors vs Humans card or token per file (shipped by #5222, R5222000)
│   ├── stinkyscape_plus_plus/ one Stinkyscape++ card or token per file (shipped by #5677, R5677000)
│   ├── vainglorious_plus/ one Vainglorious+ card or token per file (shipped by #9663, R9663000)
│   ├── series/         one shared body per file for the cards of a series, no card itself (R8784000)
│   └── infinite_assault/ one Infinite Assault card or token per file (R4577000; the single-player set, 255 files)
└── tests/cards.rs      the cross-card tests: tests/cross/<x>.rs (catalog, query, references, radiant
                        standard, flavour, condition_active, preview, invariants, …)
```

## 1. The card file

**One card, one file, its tests inside it** (CLAUDE.md rule 6). The file is
`src/scripts/<set>/<name>.rs`: the spec §5 index in three digits with a `c` in front, then the slug,
every `-` and `.` an `_`. The build holds the folder and the number, not the slug (§4): a few slugs
differ from the card's name on purpose (`core/c097_zephyrs.rs` for Zephrys).

| Card | File |
| --- | --- |
| #2 Speciesist (`core-002`) | `src/scripts/core/c002_speciesist.rs` |
| #51.1 KY's Empty Notebook (`core-051-1`) | `src/scripts/core/c051_1_kys_empty_notebook.rs` |
| Rush Token (`core-t-rush`) | `src/scripts/core/t_rush.rs` |
| C #43 Plague Nuke (`classic-043`) | `src/scripts/classic/c043_plague_nuke.rs` |
| C+ #12.1 Devour (`classicplus-012-1`) | `src/scripts/classic_plus/c012_1_devour.rs` |
| T-AI-1 Helpful Assistant (`classicplus-t-ai-01`) | `src/scripts/classic_plus/t_ai_01_helpful_assistant.rs` |

A card's id is its set and its index (`core-043`, `classic-043`, `classicplus-043`); a token a card
defines adds its number (`core-051-1`), a shared token is named (`core-t-rush`). An index is unique
only within its set, so look a card up by id, or by `(set, index)` with `card_def_by_index`.

The file names its id and builds both faces:

```rust
//! SPEC §8.1 #2 Speciesist (R<n>, each ruling the script cites).
//! <how the script does it, where the code does not show it>

use jackioh_engine::effects::{destroy, destroy_all};
use jackioh_engine::prelude::*;

pub const ID: &str = "core-002";

pub fn script() -> CardScripts {
    let base = Script {
        targets: vec![TargetDecl::target(1, 1, json!({ "side": "enemy", "of": ["unit"], "notTags": ["Human"] }))],
        cry: Some(hook(|_ctx| vec![destroy(json_as(json!({ "target": { "of": "chosen" } })))])),
        ..Script::default()
    };
    let radiant = Script {
        cry: Some(hook(|_ctx| vec![destroy_all(json_as(json!({ "side": "enemy", "rows": ["units"], "notTags": ["Human"] })))])),
        ..Script::default()
    };
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::*;

    #[test]
    fn destroys_the_chosen_enemy_non_human_unit() { /* … */ }
}
```

- **`pub const ID` is mandatory.** `build.rs` reads that line. The definition comes from the
  catalog by `ID`; never restate stats, cost, tags or rarity in a script.
- **The header** (rule 6) is the § row, the card's name and the rulings the script cites, then a line on
  how the script does it where the code does not show that. It never quotes the card's text or gives its
  cost, type, stats or rarity: `catalog.json` and §8 hold them (#5315).
- **A series shares its body** (R8784000). Cards that differ only by a constant or two keep their script in
  `src/scripts/series/<name>.rs`; each card file holds its header, `ID`, constants, tests and one-line calls
  (`use crate::scripts::series::beam;`, then `beam::script()`), its kept scripts' included. The build counts
  the series' code as the card's own. To change one card alone, pass the difference as a constant, or copy
  the body back into its card file and drop the `use`.
- **Both faces are required.** A card whose Radiant face differs only in what the engine reads off
  the catalog (stats, keywords, a config multiple) runs the same script on both:
  `CardScripts { radiant: base.clone(), base }`, and says so in a comment.
- **`Script`** (`crates/engine/src/script.rs`, spec §10.9) is a struct of optional hooks and
  declarations: `cost`, `cry`, `death`, `start_of_game`, `enters_hand`, `resume`, `delayed`, `set_stat`,
  `start_of_turn`, `end_of_turn`, `aura`, `triggers`, `on_play_hook`, `hand_triggers`,
  `static_flags`, `targets`, `modes`, `condition_met`, `preview`, `activations` and the rest; fill
  what the card needs and end with `..Script::default()`. A Spell's resolution hangs off `cry`.
  `resume` is the named continuation a prompt answer re-enters (R113), `delayed` the hook a
  scheduled effect lands on (R126), `set_stat` layer 2's stat hook (R116), `activations` a card's
  Activate abilities (R384).
- **`condition_met`** is R195's yellow glow: a pure read of the card's printed condition now, built
  on the same local predicate its own resolution uses. It never writes, never draws from the rng and
  never reads `state.active` (it reads `your_turn`).
- **`preview`** is R280's number a formula comes to now: `{ label, value }` pairs, each label an
  exact substring of the running face's text, each value what the card's own resolution would deal
  or gain. It reads only public facts and the card's own face and counters, never a library's
  contents or a hand's cards. A declared number (`params`) is not a preview. R2476000: a card that
  remembers something shows it the same way, a count through `count_preview`, a remembered card by
  name through `card_preview` (the dash, `NOTHING_REMEMBERED`, before there is one), read with the
  same function its resolution reads it with; what only its owner may know stays in their hand.
  R9023000: so does a card that reads the game's record of earlier plays, deaths or turns
  (`plays_preview`, `met_preview`, `number_preview`), with `preview_private` where the value could
  tell what a face-down card hides; `crates/scans/tests/acceptance.rs` fails on one that does not.

**Purity (CLAUDE.md rules 4 and 5).** A hook reads its `EffectContext` and returns `Vec<Effect>`;
it never assigns to the state, never calls an engine mutator and never reaches for a clock or the
OS. Every effect comes from `jackioh_engine::effects` (re-exported by the prelude): that module is
the whole vocabulary of a card file. A verb that is missing is missing from the engine; add it there
with its own engine test. A card-specific system (C #57 Echo's copied text, C #90's quests, C+ #29's
last boards, C+ #35's snapshots, C+ #42's problems, C+ #62's curve, C+ #27's perfect hand) is an
engine module under `crates/engine/src/subsystems/` with its own engine tests through fixture
scripts, never logic in the card file. This crate's `clippy.toml` is the engine's, so `cargo clippy`
refuses a clock, a file or an environment read here too.

**The read surface.** A hook may read the state to compute an effect's argument, but only through
the engine's read helpers, never a `GameState` field: no script names `state.players[…]` above its
`#[cfg(test)]` (a test below it may read the state to assert). Every one is in the prelude:

| Read | Answers |
| --- | --- |
| `hero_of(state, player)` | `HeroView { health, armor }`, copied |
| `starting_health_of(state, player)` | the health the player's hero started with: a Duos seat's own HP at setup, spent or not (R4831000), else its handicap's `heroHealth`, else `HERO_HEALTH` (R290, R1866002) |
| `zone_cards(state, player, zone)` / `zone_count(…)` | one off-field pile (`OffFieldZone`: hand, library, graveyard, exile) as a copy, `library[0]` on top; its size |
| `cards_played_this_turn(state, player)` | §10.5 step 4's counter, counting the card being played |
| `unspent_mana_of(state, player)`, `max_mana_of(state, player)` | the mana a player holds now; §2.3's max mana |
| `played_ids_this_turn`, `played_earlier`, `was_played_this_turn` | the turn's plays, §6.2's Combo count, the one-shot gate of §5.1's "return to hand" spells |
| `played_type_of(state, event)` | the type a `cardPlayed` or `cardResolved` play counts as: a card set by its Cloaked the Trap it was set as, else its face's type (R783005); every script typing a play reads it |
| `active_units_of`, `dormant_units_of`, `card_at`, `slots_of`, `slot_of` | the field, by lane (§3.2, R13) |
| `units_on_field_of`, `is_slumbering`, `slumber_turns_of` | the Units filling a side's zones, Dormant ones included, which `active_units_of` leaves out; whether a card is Dormant and its countdown (§6.1, R1839000) |
| `building_a_ship`, `dormant_starship_of`, `is_dormant_starship`, `launched_starship_of`, `is_launched_starship`, `starship_pieces_of`, `launch_cost`, `when_launched` | the Starship (§6.1, §6.2, R1852000–R1852006): whether a player has a Dormant Starship and which, a player's launched Starship, the pieces a Starship holds, what a launch costs now, and a piece's "When launched" trigger; the price rule is the verb `starship_launch_costs` |
| `face_of`, `stats_with_buffs`, `unit_view` | a unit through the §10.4 layers, never off the instance |
| `def_of`, `printed_cost`, `effective_cost`, `query_cost`, `own_cost`, `cost_now` | a definition and its costs (R65, R386, R396, R455); a card on the field is compared by `cost_now`, `effective_cost` pricing its play (R9456000) |
| `tags_of(state, card)` | the card's tags now — its definition's plus what effects granted (R923); every instance-level tag read goes through it |
| `lucky_on(state, card)` | the card's Lucky X now — its printed Lucky as tuning leaves it plus every Lucky it was given (R1438), less its Unlucky (R5236020), the two having cancelled as they landed so only one is left (R6554000); every luck-based roll a card makes reads it |
| `highest_permanent_cost(state, player)` | the highest R396 cost among the permanents acting on a side, `None` with none (R901) |
| `base_stats_of(state, card)` | §10.4 layer 1: the stat override as its face wears it, else the printed stats; no buffs, tuning or auras (R1181) |
| `credit_used_this_turn(state, player)` | whether the player borrowed mana this turn — Jlarna's base face reads it (R1225) |
| `armor_on_field(state)` | every point of Armor on the field, Units through §10.4 and both heroes (R1064) |
| `find_instance(state, id)` | an instance id, wherever the card has since landed (R98) |
| `instance_of(ctx, spec)` | the card a `TargetSpec` names on the stay the run aimed at (R174) |
| `recruit_takes(ctx, args)` | the card a `recruit` of those arguments would take now, by the scan the verb runs: the first match that can be summoned, R690's order kept (R4238000, C #1's forced attacker) |
| `recalled(ctx, key)` | what the running card remembers under a key (`remember`'s write; R102) |
| `killer_of(state, card)` | the Unit that destroyed a card, while it still acts (R42, R361) |
| `when_attacks_of(ctx)` | in a `when_attacks` hook, its attack's facts, before any damage (R2285000) |
| `after_attack_of(ctx)` | in an `after_attack` hook, its combat's facts; it runs only for a surviving attacker (R2285001), or for any with `after_attack_even_if_gone`, `survived` false for a gone one (R426, R2396000) |
| `after_attacked_of(ctx)` | in an `after_attacked` hook, its combat's facts (R1026) |
| `param(ctx, key)` | the running card's current value of a declared number (`params`, R386) |
| `traded_card_of(ctx)` | in a trigger on `traded`, the card that Trade put into a deck (R1864003) |
| `disenchanted_card(event)` | in a trigger on `disenchanted`, the player and the card they Disenchanted (R7760020); its own match is "When Disenchanted" from a graveyard trigger |
| `heroic_mighty(state, player, id)` | whether the player holds a Mighty copy of that Heroic card in hand or controls one on the field, what a Disciple read before R9652001 (R7760010); no live script does |
| `once_per_game_spent(state, player, id)` | whether the player has made that card's Once Per Game effect happen; `once_per_game(ctx, ID, effects)` gates the effects (R7760000) |
| `luck_of(state, player)` | the player's Luck for best-of rolls (R987, Meditative #40) |
| `heal_multiplier_of(state, player)` | how many times as large a heal of the player's hero or Units is now (R1180003, Meditative+ #7) |
| `inflation_chance_of(card, printed)`, `next_inflation_chance(chance)` | the Inflation chance a card rolls at (the one it carries, else its printed one) and the one the copy it makes carries (R1848006, Stinkyscape #153) |
| `freeze::frozen_forever(card)` | whether a Unit is Frozen forever, which never thaws (R1848000) |
| `subsystems::feng_shui::{last_element, element_preview}` | the last-played elements and their `preview` lines (R982, Meditative #40) |
| `subsystems::activation_paid(ctx)` | what an Activate paid (R384, C #21) |
| `subsystems::completed_stage_of(ctx, event)`, `subsystems::quest_stages_of(state, card)`, `subsystems::quest_memory_of(card)` | the stage (1 for the first) a staged quest's own `questCompleted` names, its stages, and its line: the stage it stands at and its wait to hear back (R1854000, R1854004, Stinkyscape #7, #112) |

Board facts live in `crates/engine/src/query.rs`; if the one you need is missing, add it there and
test it there. Randomness goes through `ctx`'s rng and every pool through `query` or `pool` (§3).

**Play-time choices (R81).** Zone, X, embiggen, Tribute and the targets and modes a card needs for
its own play travel in the `play` action. Declare them (`targets: vec![TargetDecl::target(…)]`,
`modes`) so `legal_actions` and the client can build the pickers without running the script; the pick
arrives in `ctx.targets` or `ctx.modes`. An Activate declares its own the same way. Every choice made
during resolution (Discover, a chained step, an Echo repeat, a trigger) is a `PendingChoice` opened
by a `choose*` or `discover*` effect (spec §10.6).

**Instance memory.** Anything a card must remember lives on the instance, written by the `remember`
and `remember_random` effects, so Fuse, copies and replay stay trivial (spec §10.1).

## 2. The catalog entry

`catalog.json` is the printed card. `radiant.text` is the Radiant face written out in full (R277),
every Radiant face meets the standard of R275 and R8853000 (`tests/cross/radiant_standard.rs` against
`docs/radiant-audit.md`), and `refs` lists every card or token the entry's texts name (R279,
`tests/cross/references.rs`). The fields patch v0.2.0 added are all data:

- `printedRarity`: the rarity printed on a token, for display only; a token's `rarity` stays
  `"Token"`, so no pool finds one by rarity.
- `params`: the numbers a Nerf, a Buff and KY's Constant may change (R386), per face, written
  `{key}` in the text. A script reads `param(ctx, key)`, never a literal. Players read Nerf and Buff
  for the engine's Degrade and Upgrade, whose verbs keep their names (`degrade`, `upgrade`, R1320).
  `read` marks a number every line writing it reads at one time or in one place (`"cry"`, `"combo"`,
  `"castOnDraw"`, `"awaken"`, `"evolve"`, `"handOrDeck"`, `"graveyard"`), which a Nerf or a Buff draws
  only where §6.3's table calls it live (R1748000, R3888000, R3888001), and `readOn: "base"` or
  `"radiant"` one only that face's such lines read while the other face's lasting text reads it too
  (R2261001); `catalog check` holds both to the text. A number a Spell or a Field Spell prints is
  declared, or `tests/cross/params.rs` names why it stays fixed (R1748003).
- `dealsDamage: true`: a Spell or a Field Spell that deals damage, which a Buff may give Pierce or
  Lifesteal (R1748001). `usesPlague: true`: a Field Spell that uses the Plague Counters on itself, on
  which a Buff places one and from which a Nerf removes one on the field (R1748002).
- `spellDamage`: a Spell's keys of `params` its face in its holder's hand shows raised by Spell Damage
  (R8393000): each a hit's whole amount, or a number its script raises by Spell Damage. Wording only
  (`WORDING_FIELDS`); `catalog check` holds every damage `{key}` a Spell writes to it or to
  `SPELL_DAMAGE_PRINTED`, which keeps a number printed with its reason (R8393001).
- `snapshotOf`: set on no card since issue #2511 (R2511001). The catalogs shipped from v0.5.5 to
  v0.5.7 set it on Training Grounds #41–#60, the Core card each copies, and a replay folded under
  one still reads it (one Discover offers one of the pair, R2204001); `catalog check` refuses it now.
  Those twenty are the Legacy cards, named `Legacy: <Core name>` and tagged Legacy (R2511000), each
  its own card beside its Core card; its script is a copy of the Core card's code, not a re-export
  (R2195003).
- `loc`: the lines of code of the card's script, read by C #48 and C+ #44, #45. Frozen once a shipped
  snapshot carries the card: nothing recomputes it. A new card, and an edited card of a set in no
  snapshot (the Infinite Assault), takes its number from `cargo jackioh catalog loc <script path>`
  (R8817001).
- A face's own `type` (C+ #22 Blood Moon's Radiant face is a Field Trap) and `xStats` (C+ #69).

`flavor` (R1437000) is what kind of thing the card is, one of the engine's fifteen `Flavor` names,
chosen by `https://github.com/Jlore-Studios/JackiOh/blob/9c9bcbd99ad3e395f5e98cd62309f5993e6f438a/docs/polish/8-flavor.md`. It picks the card's animations and nothing else: no rule, pool or
AI reads it, `catalog check` holds it to the fifteen, and a patch reads the catalog without it, so a
flavor-only change needs no fragment.

A card's class (R10929000, §5.5) is in `classes.json` by id, not on its entry: the history rebuilds past definitions from today's
catalog and a game's state may hold one, so a new field there could move a replay's hash. No rule, pool, validator or AI
reads it, and the client does. `class-mechanics.json` says which mechanics only one class prints and which are
shared, and `tests/cross/classes.rs` holds both files and `docs/card-classes.md` to the catalog.

Tags are the designer's as written (`Jlockeed` is a pool as well as a filter, R278). No two cards
share a name (R381). Texts follow the house style (R432, R373): "Nerf" and "Buff", never "Degrade" or
"Upgrade" (R1320).

## 3. `query`, the only random pool (spec §5.1's `catalog.query`)

```rust
use crate::query::*;   // in a card file that draws from a pool

query(&json_as(json!({ "type": "Unit", "cost": 2 })))     // every matching non-token card
pool("core-057", &json_as(json!({ "tags": ["KY"] })))       // the same, your own id excluded (R387)
query_cost(def)                                             // R65's out-of-play cost
TRAP_TYPES                                                  // [Trap, Field Trap]
```

`src/query.rs` is a thin wrapper over the engine's one filter (`crates/engine/src/catalog.rs`). Its
guarantees, proved by `tests/cross/query.rs`, which names every pool the spec pins down with the exact
arguments it needs: no tokens unless the query asks for them (R382's Fruit pool holds the Grapes);
never the generating card when you use `pool` (R387); costs read out of play (R65); a deterministic
order, set by set and each by index, so a seeded pick replays (§9.3, R60). Never sort, filter or
dedupe a pool yourself afterwards. `"type": "Trap"` drops the Field Traps; where the spec says a
Field Trap counts as a Trap, pass `TRAP_TYPES`.

In a format game (R6369000) `query` and `pool` return the format's members of the pool when any fits,
else the whole pool. A pool drawn only through `pick_unique` or `pick_generated_unique` may use
`query_whole` or `pool_whole` instead: those primitives prefer the format themselves and top up past it
once its fits are drawn, so "add 3" over two fits gives both and one more.

A pool the spec would otherwise list card by card is a named function there (`luck_based`,
`jlockeed_cards`, `weapons_of`, `prime_cards`, …) and a row of `POOLS`, its name, its rule and the
function a script calls (#3804). `cargo jackioh spec index` writes `spec/CARDS.md` from that table:
each pool's members as the catalog holds them and the cards whose scripts call its function, beside
every card by keyword and by tag. A script that draws from such a pool calls its function rather than
writing the query inline, so the list it shows is the pool the game draws from; a spec row states the
rule and links the heading (`[[CARDS#jlockeed]]`).

## 4. The registry

`build.rs` walks `src/scripts/<set>/*.rs`, reads each `pub const ID`, and writes the module tree and
`REGISTRY` (id → `script`) into `$OUT_DIR/registry.rs`, and every card's code block but a token's
into `$OUT_DIR/code_blocks.rs` (`CODE_BLOCKS`, R1183004: its script's lines of code less its `ID`
line, cut to the engine's `CODE_BLOCK_MAX_LINES`, which `register_all` hands to the engine for
Meditative+ #25's code Discover), and the card metrics into `$OUT_DIR/card_metrics.rs` (R1846000:
`CODE_LINES`, every script's lines above its tests that hold code, comments and blank lines left out;
`BUSTED`, the ids over the engine's `BUSTED_CODE_LINES`, and `COMPLICATED`, over its
`COMPLICATED_CODE_LINES`, which the catalog query's `busted` and `complicated` read; and
`EXTRA_TURN_CARDS`, the ids whose script's code names `take_extra_turn` (#3116), which the AI prices in
hand, R846; and `TEXT_REWRITERS`, the ids whose script's code calls a verb that rewrites a card's text,
which the cross test plays at Immutable cards, #4609, R4609000). There is nothing to wire and nothing to
regenerate by hand: drop the file in its folder and build. The folders are the ones that hold card
files, each its set's id segment with `_` between its words (`classic_plus`), so a new set's folder is
listed nowhere (R3114000). The build fails, naming the path, on a file
without `ID`, an `ID` the catalog lacks, two files claiming one id, a file outside a set folder, a
file name that is not a Rust identifier, a file outside its `ID`'s set's folder or named for another
card's number, or a catalog id with no file. It also compiles in `CATALOG_VERSION`, the newest entry
of `patches/patches.json`.

`register_all()` hands the catalog and `REGISTRY` to the engine, once per process: it calls no `script()`,
and the engine builds a card's scripts the first time anything reads them (R9647001), so a `script()` reads
nothing the engine registers. `scripts_of()` builds them all, for tests and tools. It also says where the
older shipped catalogs are found (`register_shipped`) and where a card's past versions are found
(`register_past_versions`, R3538002); the WASM module, the server and the tools
call it at start. A card test calls `crate::register_all()` first.

R767000: `build.rs` also writes `$OUT_DIR/history.json`, how each shipped version but the newest
differs from `catalog.json`, and `src/history.rs` rebuilds a version's catalog from it the first
time a replay of a game played on it asks (`shipped_catalog`, `carried_versions`). It lists, per card,
only the versions where the card's entry changes, so it grows with the changes and not with cards times
versions; the patches, win-rate tables and card lists it indexes are files of their own beside it
(`history_patches.json`, `history_win_rates.json`, `history_card_lists.json`), each parsed the first time
a game asks for something in it, so a card reading a win rate of record in the browser parses no definition. Its scripts are
the build's own, except a script kept for that version in `KEPT_SCRIPTS` (§6). The browser's
module (a `wasm32` target) carries only the versions from `build.rs`'s `BROWSER_CARRIED_FROM` on:
it folds only practice games, and one folds on a carried version only with the setup it kept.
`card_eras` lists a card's runs of carried versions over which its definition and its covering kept
script stay the same, which `cargo jackioh carried` plays and folds back (R4382000).

## 5. Tests

A card's tests are the `#[cfg(test)] mod tests` at the bottom of its file, built on
`jackioh_engine::testkit::scenario(json!({ "p1": {…}, "p2": {…} }))` and its verbs (`play`,
`attack`, `answer`, `end_turn`, `start_turn`, `activate`, `expect_in_zone`, `expect_stats`,
`expect_events`, `expect_health`, `expect_refused`, …; `crates/engine/src/testkit/scenario.rs` says
what each does). `expect_refused` and `expect_refused_with` pass only on a refusal, `reduce`'s or an
answer the open prompt does not offer: any other panic in the step (a reference that matches nothing,
`answer` with no prompt open) fails the test, so refuse the step while the board still holds what the
rule needs (#1247). For **base and radiant separately**: one test per behavior in the card's spec §8 row
and every must-pass case in its BUILD table row where it has one (M4-T4 to M13; a card added after #3111 has none). A
test that proves a ruling is named after it: `fn r64_the_copy_lands_in_the_leftmost_free_zone`
(CLAUDE.md rule 3). A test that only reads printed data back with no action (cost, stats, type, tags
or rarity, which `tests/cross/catalog.rs` proves for every entry) proves nothing a card test should,
so write none (#1125). A "no tuned numbers" clause still gets its
`params.is_none()` test: `catalog.rs` does not assert `params`. Nor does a card's file re-prove an
engine rule its script adds nothing to (#2853): a printed keyword gets one test per face showing it
reaches play, and a plain verb one test of the card's own use of it, while the keyword's rule matrix
and the verb's edge cases (another target or count, an empty library or hand, the hand cap, a full row
or library, a seeded replay) stay with `crates/engine/tests/rules/`.

A card that declares `condition_met` proves both answers in `tests/cross/condition_active.rs`, and
one that declares `preview` proves its values in `tests/cross/preview.rs`; each file also pins the
set of cards that declare the hook to its ruling's list, so a new hook fails until its proof and the
ruling's list are updated.

```
cargo test -p jackioh-cards                     # every card and cross-card test
cargo test -p jackioh-cards c043                # card 043 of every set that has one
cargo test -p jackioh-cards classic_plus::      # one set's cards
cargo test -p jackioh-cards --lib -- scripts::classic_plus::  # one set's unit tests, by module path
cargo test -p jackioh-cards --test cards        # the cross-card tests only
cargo clippy -p jackioh-cards --all-targets -- -D warnings
```

CI runs the crate as two groups of `.github/ci/rust-test.toml`, `cards lib` (`--lib`) and `cards` (`--test cards`,
with the doc tests), one shard each (`scripts/ci-shards.toml`), each compiled once in its build's job and run in
another (#6040); a group that is split is split by test-name hash, never by set prefix (`.github/ci/rust_tests.py`).

## 6. Patches and the catalog version (R388, R646)

Every change to card data is a patch, and every patch is kept.

- `patches/patches.json` lists every shipped patch in ship order (`{ version, date, title, source,
  notes, player, tier, plays }`, `player` the note players read on the Patch notes page, R724001;
  `tier` and `plays`, the families that play differently, recorded from R1366000 on, and the ones the
  owner restarts with no change, which `restarts` names too, R8341012);
  `patches/deltas/<version>.json` is what that patch changed from the one before it (`{ set, unset }`,
  R5268000), so the whole catalog as it left it, its snapshot, is the fold of its delta and every one
  before it, its cards in `patches/order.json`'s order (`src/snapshot_fold.rs` for this crate's tests,
  `build.rs` for the carried history); `patches/win_rates/<version>.json`
  the win-rate table it shipped with (R1329000; none for a patch before v0.3.15, which shipped with
  the empty one, and none since #3049, whose games read the server's snapshot of its card stats,
  R3049000), kept once while it does not change: `win_rates/versions.json`, and `card_metrics/versions.json`
  for the BUSTED and complicated lists, name the file each version's table is in (R5268001);
  `shipped.json` records each patch's commit, snapshot blob and
  table blob (`winRatesBlob`); `index.json` maps each card to the versions it changed in. Shipped
  snapshots and tables are never amended. A carried version's catalog holds beside its snapshot, at the build's
  definition, every entry its cards' `refs` name that the snapshot lacks (R5575000), which
  `snapshot_defs_at`, what `GET /api/catalog/:version` serves, leaves out. `aliases.json` is the version retcon's map (#1371,
  R1371000), each old name to its new one: only a reader of a file without the `versions` marker
  consults it (`src/versions.rs`, `current_version_name`), and the history's names are the new
  ones. Older docs name versions the old way (`docs/issues-and-patches.md`, Version retcon).
- `patches/technical.json` is the technical log (R1369000): the changes that shipped no card data, a
  list in logged order of `{ version, commit, pr?, title, kind, player? }`, `version` the newest
  shipped X when it was logged, `commit` its key, `kind` `app`, `ai` or `internal`, and `player` the
  line the Patch notes page shows under that X (App and AI only). `cargo jackioh patches log
  <base>..<head> [--bodies <path>]` appends to it (`crates/tools/src/technical.rs`'s header has the
  rest); nothing else writes it, and `cargo jackioh patches check` holds the whole file to that
  shape on every run.
- A branch that changes a card claims it with a pending fragment:
  `cargo jackioh patches "<title>" --source "<issue or PR>" --notes "<what changed>"` writes
  `patches/pending/<slug>.json`, named after the title, with no version (R1366000; `--cards` names
  the ids, otherwise they are diffed from the newest shipped snapshot; `--plays <ids>` claims cards
  whose script or engine rule changed how they play with no catalog change, `--rule` a rule every
  game meets, both as `cargo jackioh classify` finds them, which CI's `rust (classify)` holds them to,
  R1370000). Its `player` note is written into the fragment by hand, since no flag
  sets it, and kept when the command runs again (`docs/issues-and-patches.md`, Patch notes players
  read). No fragment claims a win-rate table: none is compiled in, and M #50 CN Tech and M+ #2 NA
  Tech read the snapshot of the server's cached card stats each game is handed (R3049000).
  `cargo jackioh patches check` (CI's `rust (checks, fuzz 200)` job) fails naming
  the card when a change is unclaimed or claimed twice, a claimed card did not change, a `plays` id
  is no shipped card, a `restarts` id is no shipped card or one a fragment claims a change of (R8341012), a fragment claims nothing (a `KEPT_SCRIPTS` row keyed by it is a claim, R4844000), or a fragment's title, sources or notes is empty, when a fragment's or a shipped patch's player note is missing, empty or names a ruling,
  an issue or a § (R724001).
- After the merge, `.github/workflows/patches-ship.yml` runs `cargo jackioh patches ship`: it
  appends each fragment in first-parent order with its player note, named from its tier (a major
  `v0.(Z+1).0`, a patch `v0.Z.(X+1)`, a micro the next letter, R1366000) with the tier and `plays`
  recorded, snapshots the patch before it
  with the cards the fragment claims as the catalog holds them (R1280000), writes no win-rate table
  (R3049000), records `shipped.json`, deletes
  the fragment and bumps the catalog version at every site that carries it
  (`crates/server/.env.example`, and `apps/web/.env.production` when it names one). The binaries take
  the version from `patches.json` at compile time; `cargo jackioh catalog-version` prints it.
- Until the ship, the build's own version reads a pending change as shipped (R8459000), so the ship
  deals no game differently. `past_ids` offers a changed card's definition as that version shipped,
  as `<card>@<build version>`, when it plays differently from `catalog.json`'s. That past id itself
  lists only earlier ones, against its own definition, as after the ship: the engine's `past_ids_of`
  passes `past` to the provider. The build's own version's past is worked out once (`own_past_defs`), and a
  search of the past reads it as definitions. `text_or_number_changes`
  counts the line the ship will write (`history::pending_moved`, a face's text compared as it prints).
- A version is opaque (R105): nothing parses or orders one, and the order of patches is
  `patches.json`'s. A snapshot keeps a card's data, not its script.
- `patch_history()` (`src/patch_history.rs`, R1367000) reads `patches.json` as a card's statistics
  window does: each version's tier and the families that play in it, as recorded, or, for a version
  shipped before tiers were recorded, from its `changes` (`WORDING_FIELDS`, `PATCH_MIN_CARDS`,
  `PRE_TIER_MAJORS`). The server and the tools hand it to the engine's `windowed_card_stats`.
- `play_versions()` (the same file, R4675000) reads it as each card's play versions: the runs of
  shipped versions over which the card plays the same, `<card>~<first version>`, a new one starting
  where a change line moves a field other than `WORDING_FIELDS` and `PLAY_VERSION_QUIET_FIELDS` (`loc`)
  or the version's own `plays` claim its family (an owner's restart among them, R8341012); no tier ends
  one, and a day's cut restates its micros.
  Each is numbered over its card's whole history (R5035000): `v1` first, the next number where a line
  on the card moves a field its face shows (`FACE_FIELDS`), else the next letters (`versions::next_letters`,
  a micro's): v1, v1b, v2.
  `deck_play_versions()` keeps a deck's cards, which the engine's `play_version_figures` reads
  (`GET /api/stats/versions`, R4675001), and `token_play_versions()` the tokens, read after them as
  Created cards (R8230000); a card `catalog.json` holds before the history does, one a branch adds or
  of a set a branch releases, has none until `patches ship`.
- Every shipped version but the newest is carried for replays (R767000): its definitions rebuilt
  from its snapshot, its scripts the build's own, and the win-rate table it shipped with (R1266000:
  its `win_rates/<version>.json`, or the empty table with no file, R1329000). A patch
  that changes what a card's script does, not only a number its definition holds, keeps the script
  it replaces in `src/history.rs`'s `KEPT_SCRIPTS` as `(ID, "fragment:<stem>", a fn building that
  card's scripts)`, `<stem>` the branch's pending fragment, which the build resolves to the newest
  shipped version that ran it (R4779000); without one, a replay that script changes is refused by its
  final hash.
  `cargo jackioh patches check` proves every carried version holds its snapshot's cards, in order,
  each with a script, and its table's rows.

## 7. Flavour (R660)

A card's words other than its rules are written in one file, `card-text.yaml` (#2498): one entry per
catalog card and token, in catalog order with the card's name in a comment beside its id, holding its
`flavour` and `artist`, its `voice` lines (R655, spoken in the voices of
`apps/web/src/audio/card-audio.json5`) and its `zh` (§8), and an `emotes` section with the six
portraits' lines (R644). This crate parses no YAML (CLAUDE.md rule 4):
`cargo test -p jackioh-tools --test export_card_text` writes `flavour.json`, `chinese.json` and
`apps/web/src/audio/voice-text.json` from it, each headed by a `"//"` entry that says so, and fails
while one is stale; commit what it writes. It also holds the YAML's ids to the catalog's, in its order,
and each name comment to the card's name (`cargo jackioh names` writes them).

`flavour.json` is keyed by catalog id, `{ "flavour"?, "artist"? }`. It is not card data: an edit to it
is no patch and claims no fragment. `tests/cross/flavour.rs` holds every key to a catalog entry, every
entry to a flavour line, and each line to one trimmed line under its cap (120 characters, 60 for an
artist); the client's test also refuses rules words. Real art is credited when it lands
(`apps/web/src/cards/art/ART.md`).

## 8. Chinese text (R1303)

`chinese.json`, written from each entry's `zh` in `card-text.yaml` (§7), is keyed by catalog id,
`{ name, base, radiant, previews? }`: the name and both faces in Simplified Chinese, one Chinese line
per English line. It is not card data: an edit to it is no
patch and claims no fragment. Each face keeps exactly its English face's `{key}`s (an English
`{key|one|many}` becomes `{key}` plus a measure word), names every `refs` card by its Chinese name,
and carries `previews` exactly where the script declares `preview`. `chinese-terms.json` holds the
frame's words: types, tags, rarities, keywords, labels, Radiant, Created and the glossary.
`tests/cross/chinese.rs` proves both files. Every card added later adds its Chinese entry in the
same change ([`docs/ADDING_CARDS.md`](../../docs/ADDING_CARDS.md)).

Every other language's card words are `languages/<tag>.yaml` (R9596000), which may be short; the same
export checks each and writes its `<tag>.json` for the client to download. `apps/web/README.md`
(Internationalisation) has the steps. An entry's `from` fingerprints the English name and faces it
translates: once they change, the card reads in English there (R9599000). An entry for a card, term or
sentence there no longer is, is a leftover: it fails nothing, and `cargo jackioh translations --prune`
removes it.
