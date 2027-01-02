# The perf corpus (#4924)

`cargo jackioh perf` (#3429, `../src/perf.rs`) times the engine on the heaviest states of a set of seeded games. It used to deal
each game from the live pools on every run (`spec_for_seed` in `../src/golden.rs` shuffles the shipped `FUZZ_POOL` and the handicap
pool, `duos_fuzz.rs` the co-op decks), so the day the next card landed every game was dealt again and the medians moved for reasons
the change under test had nothing to do with. Each file here pins one game's deal: its decks and its other start inputs, kept
literally. `perf` plays every game from its record, never from a live pool, so the same build always times the same games.
The Battlegrounds lobbies and the Jlards games joined them in #10562, and the Assault attempt and the
dungeon run in #10919.

## A record

One JSON file per game, named `<kind>-<seed>-<catalogVersion>.json` (one file each, so two changes never conflict); `perf --pin`
writes `…-2.json`, `…-3.json` and on when the name is taken.

| Field | Holds |
| --- | --- |
| `kind` | `plain`, `handicapped`, `run-start`, `coop`, `dealt`, `last-boards`, `glitch-boards`, `format`, `bg`, `jlards`, `assault` or `run`. |
| `seed` | Which game of its kind. A `plain` game is golden seed `PERF_SEED_FIRST`–`PERF_SEED_LAST` and a `handicapped` one golden seed `PERF_HANDICAP_SEED_FIRST`–`PERF_HANDICAP_SEED_LAST`, whose seed names its game's, policy's and mulligan order's streams as `spec_for_seed` names them (`jackioh-fuzz-<seed>`, `jackioh-fuzz-handicap-<seed>`). The `coop` game is `PERF_COOP_SEED`, and its endings-channel game `PERF_COOP_ENDINGS_SEED`; the seed names its streams (`perf-duos-<seed>`). The four shapes the fuzz gate plays beyond those (§10.7, #8182) are plain golden seeds from `PERF_SHAPE_SEED_FIRST` on, which name their streams as a `plain` game's do: `dealt` is the first, `last-boards` the second, `glitch-boards` the third, then one `format` game per `Format::ALL` entry, in its order, so a `format` record's seed is its format's slot (a new format has no record until `perf --pin` deals one). The `run-start` game is `PERF_RUN_START_SEED`, a label: its streams are `perf-run-start`'s own. A `bg` lobby is one of the first `PERF_BG_LOBBIES` numbers from 0 and its lobby seed is `perf-bg-<seed>`; a `jlards` game is one of the first `PERF_JLARDS_GAMES` and its game seed is `perf-jlards:<seed>`. The `assault` game is `PERF_ASSAULT_SEED`, a label: the deal is the pinned day `PERF_ASSAULT_DATE`'s, a Monday. The `run` game is `PERF_RUN_SEED`, a label: the deal is its file's seed, `run_seed("perf-run-0")`. |
| `catalogVersion` | What `cargo jackioh catalog-version` printed the day it was pinned; a version in `crates/cards/patches/patches.json`. |
| `decks` | Every kind but `coop`, `bg`, `jlards`, `assault` and `run`: p1's deck then p2's. |
| `duosDecks` | `coop` alone: the four seats' decks, `a1`, `a2`, `b1` and `b2`. |
| `handicaps` | `handicapped` and `run-start` alone: each handicapped seat's handicap (R180). |
| `deckMarks` | `run-start` alone: each seat's deck marks (R2702000). |
| `dealt` | `dealt` alone: the seats dealt straight into play (R433). |
| `lastBoards` | `last-boards` alone: each seat's manufactured last board (R417), drawn from the live board pool the day it was pinned and kept literally. |
| `glitchBoards` | `glitch-boards` alone: the two manufactured Glitch boards (R678), kept literally. |
| `format` | `format` alone: the format the game is played in (R6369000); it must be the one at the record's seed's slot of `Format::ALL`. |
| `bgContent` | `bg` alone: the ids the lobby deals from, one sorted list for each map of `BgContent` (`units`, `spells`, `backrow`, `heroes` and `augments`), tokens included. |
| `jlardsPiles` | `jlards` alone: the shop as dealt, each pile's card, kind, copies and price, kept literally. |
| `assaultFile` | `assault` alone: the pinned attempt, its setup, the day's record at its start and its action log. |
| `runFile` | `run` alone: the pinned run, its setup, unlocks and action log. |
| `runContent` | `run` alone: the whole `RunContent` the run deals from (every card of the pool with its traits, the starting cards, enemies, relics, events and curses), one row a line. |
| `endings` | One `plain` game and the `coop` game alone: the game takes the fuzz's endings channel (#1572). Skipped when false. |
| `retired` | Optional: which ids left the catalog, and in which patch, or which change broke its log. |

The four shape records deal as `golden record --start dealt|last-boards|glitch-boards` and `--format <format>` do, from the gate's own
`GameSetup` and the shipped pools (R1420), with no `--core`, so a format game draws its decks from the live format pools. They are
plain-seeded 1v1 games with no handicap, played and folded like a `plain` game with their start inputs (the fold's replay carries
them), and their heaviest states join the corpus in one group (`--json`'s `corpus.shapes`).

A `bg` record holds ids, not definitions: `perf` plays the lobby on the live content cut down to them, so a new Unit, spell,
backrow card, hero or augment cannot reach it, while a rebalance of a pinned one does. An entry that a kept one names (a rule that
adds a card, say) is kept too, so an edited rule never names a missing card. A `jlards` record's piles replace the ones its seed
would deal. Seats, bot strengths and policies are code and are not recorded. An `assault` record holds its attempt whole:
`perf` replays its steps through `assault_reduce` on the pinned day, and folds its file to the same end. The day is dealt from the
live catalog's content, but no step reads its levels, so a new card moves nothing. A `run` record holds its file and its content
whole: `perf` replays its log through `run_reduce` on that content, never the live one, and folds it to the same end. The run's seed
shuffles the whole pool and its log names the cards it kept, so on a pool of one card more the log would not replay; on its own
content no card change, added, edited or removed, reaches it.

Only a kind's own fields may be present, and each of them must be. The corpus plays exactly the games the `PERF_*` constants name,
each from its one live record: a game with no live record, a second live record of one game, and a live record of a game no constant
names each fail the run, naming the file and what to do. But for the `assault` and `run` records, the deals are pinned, not the logs: each game is played again from its
record under its fixed streams on every run, so an engine change still moves the timings.

## The endings-channel games (#8676)

Two records play a game with the fuzz's endings channel on: the `plain` game of `PERF_SEED_FIRST`, a variant of
its twin's game, and the `coop` game of `PERF_COOP_ENDINGS_SEED`, each with `"endings": true`. The co-op game has
a seed of its own, because the channel's stream stays silent over the 200-step bound at `PERF_COOP_SEED`, so a
variant of that game would replay its twin and time no endings handling; at `PERF_COOP_ENDINGS_SEED` the
channel sends a seat's concede inside a full-length game (a unit test holds that it sends one). They play from
their decks under the game and policy streams (and the plain game's mulligan-order stream) plus the channel's steps stream
(`jackioh-fuzz-endings-steps-<seed>` for the 1v1 game, `jackioh-duos-fuzz-endings-steps-<seed>` for the co-op
game, as the fuzz waves name them); the choice stream (`endings-`) is never drawn, because the flag replaces
the draw. The pass times each action the channel sent (`reduce` on the state it met, then `legal_actions` and `view_for` on
the state it left), counted as `endingsSteps` and `endingsCoopSteps`, because the heaviest states seldom include them. Only `plain` and `coop` may set it. The `plain` channel variant shares its twin's
`<kind>-<seed>-<catalogVersion>` stem, so `--pin` writes it under the next free suffix (`…-2.json` while the
stem is taken, a fresh stem when the catalog version moved on).

## Adding a record

Only `cargo jackioh perf --pin` writes one. It deals each game the `PERF_*` constants name that has no live record from the shipped
pools, as `perf` dealt it live before #4924, and writes it under the first free name. It never rewrites a file, and it writes nothing
while the corpus has a problem. Widening a range (`PERF_SEED_LAST`, say) is the constant's change and `perf --pin` in the same change;
narrowing one leaves live records of games no constant names, which `perf` fails until they are deleted.

## Retiring a record

When a patch removes or renames an id a record holds (a Battlegrounds entry or a Jlards pile's card included), `perf` fails it, naming the id and the marker to add. Add
`"retired": "<which ids, which patch>"` to the record, then run `cargo jackioh perf --pin` in the same change, which deals the game
again into a new file. The two records that hold a log, `assault` and `run`, also fail when a rule change (a level count, a map's
shape, what a pack shows) leaves the log unable to fold, and take the same marker, naming the change. A `run` record's ids are its own
content's, so no id leaving the catalog fails it. A retired record is listed in `--json`'s `corpus.retired` and not played. Retirement excuses only the missing
ids and the log that no longer folds: the record's shape still lints. Content that only grows needs no new pin. Never edit its decks or other pinned inputs, and never delete the file: the record is what that
game was.

## Running it

```
cargo jackioh perf --smoke --json
cargo test -p jackioh-tools perf
```

`perf` reads and lints every record first, and fails on any problem before it times anything. `--json`'s `corpus.games` names the
records pinned, in play order; `--smoke` reads and lints the `bg`, `jlards`, `assault` and `run` ones and does not play them. The tools' `cargo test` runs `tests/perf.rs`'s `perf_smoke_times_the_corpus_once` on every pull
request, which holds `corpus.games` and `corpus.retired` to the files here, and `perf.rs`'s unit tests, which hold the checked-in
corpus to the games the constants name.

## Scope

The deals only. A Jlards game still reads the live draft pool for a Glory Discover and for the AI's guess at hidden cards. A dungeon run
rolls its packs, relics, shop stock and events from its record's content, so it is frozen: a larger live pool does not slow its sample. A card that draws from an in-game random pool (a Discover, a random summon) draws from the live catalog, so a game
can still play differently once that pool grows: the pinned decks keep the corpus close, not frozen. A new card joins no pinned game
until a record is dealt again, and a `perf.rs` unit test holds the corpus to the shipped sets: a set the fuzz's shipped pool deals
from that has no card in any live record fails it, naming the set, until a range is widened and `perf --pin` run.
