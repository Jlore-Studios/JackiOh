# Screen record, #8680: FvH #20 Bomb and FvH #39 Whisperer of KY, re-proved after the hidden-card panic fix

**Verdict: clean.** Neither card errors or times out at either tier or on either face, in a local forced-card
sweep of the record's own shape. The one sweep dispatch that lifts both bans is at the end. The ban table is
untouched: only a sweep of record's `--write` rewrites `crates/ai/src/shadow_ban.rs` (R186).

- **Cards**: FvH #20 Bomb, `felinorsvshumans-020`, a (2) Field Spell, "Activate: Summon a Ticking Time Bomb",
  banned `error: easy: 2 engine or search error(s) over 322 games`; FvH #39 Whisperer of KY,
  `felinorsvshumans-039`, a (4) 5/8 Legendary, "Cry: Shuffle 1 copy of each Spell in your deck into your deck,
  with Cast on draw", banned `error: hard: 6 engine or search error(s) over 892 games`.
- **Tree**: this branch, `bot/issue-8680` on `main` at `4932ba91c`. It holds #8638 (`be6df7582`, R8618000) and
  R7985001's guard (`crates/engine/src/damage.rs`). The record of the bans, `training/history/sweep-2026-12-19.md`,
  ran at `a6bbce0`, before that guard.

## What the record held

Neither card's own pass-2 line holds the panic's first error. The first error is on the suspect lines of the
other at-risk cards that games forced with these two also dealt as filler (report lines 1501 to 1520):

| failing game | forced card | errors | first error |
|---|---|---:|---|
| `sweep2:easy:felinorsvshumans-020:4` | Bomb | 2 | `p2: search panic: unknown defId "ai:hidden": register the catalog first` |
| `sweep2:hard:felinorsvshumans-039:7` | Whisperer of KY | 6 | `p1: search panic: unknown defId "ai:hidden": register the catalog first` |

R8618000 traced all 31 `error` rows of that sweep to one cause: R7985001's panic, in VG #103 Crystal Hoarder's
Spell Damage aura, which read the AI's redacted hidden card (R185), a card with no definition.

## The recorded seeds, replayed

`jackioh sweep --replay <seed> --from-report training/history/sweep-2026-12-19.md`, on this tree:

| seed | result | errors | timeouts |
|---|---|---:|---:|
| `sweep2:easy:felinorsvshumans-020:4` | played, 54 s | 0 | 0 (6 raw, re-timed fast) |
| `sweep2:hard:felinorsvshumans-039:7` | played, 16 s | 0 | 0 |

Both replays printed no `panic` line. **Read this with its limit**: the command warned `this checkout is
4932ba9 but the report ran on a6bbce0: a later tree deals and plays differently`. These are games of this
tree, not the very games of the record, so zero errors in them is evidence of the fix, not a replay of the
failure. I did not build `a6bbce0` to reproduce the panic there; R8618000 recorded that replay. What pins the
panic is the scene below, and the sweep.

## The scenes

`crates/ai/tests/ai/fvh_bomb_whisperer_bans.rs`: the AI seat (p1) takes a turn facing a Crystal Hoarder, two
face-down Core #41 Sheepish Traps (the second stacked under the first), a hand card and a library, none of
which it can see. Each scene runs one `decide` and a whole `play_ai_turn` at `AI_GATE_BUDGET` on 4 rng cursors
and asserts no caught panic (`first_sim_panic`, `stats.sim_panics`), a legal first action, and that the turn
played or activated the card itself:

- Bomb at Easy's 4 crystals, on both faces: in hand (played, then `bomb` activated) and standing as the Field
  Spell (`bomb` activated).
- Whisperer of KY on Hard's handicap (7 crystals, `AI_DIFFICULTY.hard`, R181), on both faces, three Core
  Spells in the library for its Cry to copy: played.

Both tests pass on this tree. With R7985001's guard taken out of `crates/engine/src/damage.rs` (a
scratch edit, put back), both fail with `unknown defId "ai:hidden": register the catalog first`, the recorded
panic and its first error, so the scenes reach it. Without the Hoarder in the scene, a first version of them
passed on both trees, so the Hoarder is what makes them prove anything.

## The forced-card sweep

`cargo jackioh sweep felinorsvshumans-020` and `cargo jackioh sweep felinorsvshumans-039` (no `--write`, each in
its own process, two at once on a 4-core machine, nothing else heavy running but the build of the tests), 8
games per tier and face in pass 1 and 24 in pass 2, the card forced and the at-risk cards dealt as filler. The
reports' `0 suspect line(s)`, `0 banned` and `0 unswept` and the pass-2 rows, errors and timeouts columns:

| id | name | tier | face | verdict | drawn/games | plays | errors | timeouts | raw timeouts |
|---|---|---|---|---|---|---:|---:|---:|---:|
| felinorsvshumans-020 | Bomb | easy | base | cleared | 13/24 | 5 | 0 | 0 | 87 |
| felinorsvshumans-020 | Bomb | easy | radiant | cleared | 9/24 | 9 | 0 | 0 | 47 |
| felinorsvshumans-020 | Bomb | hard | base | cleared | 8/24 | 6 | 0 | 0 | 25 |
| felinorsvshumans-020 | Bomb | hard | radiant | cleared | 5/24 | 3 | 0 | 0 | 1 |
| felinorsvshumans-039 | Whisperer of KY | easy | base | cleared | 11/24 | 3 | 0 | 0 | 40 |
| felinorsvshumans-039 | Whisperer of KY | easy | radiant | cleared | 11/24 | 8 | 0 | 0 | 30 |
| felinorsvshumans-039 | Whisperer of KY | hard | base | cleared | 10/24 | 5 | 0 | 0 | 17 |
| felinorsvshumans-039 | Whisperer of KY | hard | radiant | cleared | 10/24 | 9 | 0 | 0 | 9 |

Pass 1 held no error or timeout for either card. Its one flag for each is `neverPlayed` at Hard on the base
face, which only puts a card at risk (Bomb: 2 drawn of 8 games, affordable on 4 turns, playable on 3;
Whisperer: 2 drawn of 8, affordable on 5 turns, playable on 4), and each cleared in pass 2 with plays. Both
runs took under an hour (3440 s and 3324 s). The `raw timeouts` are decisions slower than the limit that
R977000's re-timer then played again fast, so they do not count (the record's cleared lines carry raw
timeouts too). The report's own `SHADOW_BAN entries:` block is empty and its `SHADOW_WATCH` block holds
one `at risk` line for each card (their `neverPlayed` flag at Hard), as the reports of record hold for cards
at risk that pass 2 cleared.

**Limit of the sweep**: it plays the 8 + 24 forced games per tier and face of a sweep of record, not the
~900 games of the record's filler-and-forced totals the bans counted over (`322` and `892`), so it cannot show
the panic gone from those exact games. It shows the cards' own paths clean, at the shape and size the bans'
reports are decided at.

## What unbans them

Nothing here: the ban rows stay until a sweep of record clears them. The dispatch that does it is
`sweep.yml`'s `workflow_dispatch`, run on `main`, whose one input is `ids`:

```
gh workflow run sweep.yml -f ids="felinorsvshumans-020 felinorsvshumans-039"
```

Its `due` step takes those ids as the dispatch's ("a dispatch, over 2 card(s)"), the shards run both passes,
and the report it commits under `training/history/` is what `cargo jackioh sweep --write` reads to rewrite
`crates/ai/src/shadow_ban.rs` in the sweep's own pull request (branch `sweep/shadow-ban`). Dispatch it after
this branch merges, so the sweep runs on a tree with these scenes. An open sweep pull request is superseded by
it (its ids join the run's).
