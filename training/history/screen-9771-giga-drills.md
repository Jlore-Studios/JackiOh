# Screen record, #9771: does Hard refuse the GIGA Mineral drills?

**Verdict: drop, no candidate.** Replaying the sweep's own Hard games on today's `main` found Hard playing both
Radiant drills, and declining a drill mostly where its line scores worse. One declined turn of 37 looks like a
real miss and a second may be a small one, which is not enough to change the AI on. So no candidate was built, no forced pair ran and
`crates/ai/src/` is unchanged. The shadow ban is untouched (R186, R1678000): unbanning is the sweep of record's.

- **Cards**: Stinkyscape+ #52 Airblast Drill, `stinkyscapeplus-052`, a (5) GIGA Field Spell, "End of turn: Fill
  your hand with random Minerals and Resources. The Minerals cost (0)."; Stinkyscape+ #53 Laser Drill,
  `stinkyscapeplus-053`, a (5) GIGA Field Spell, "Activate: Add three random Minerals or Resources to your hand.
  The Minerals cost (0)." Their Radiant faces add Radiant ones.
- **Tree**: `bot/issue-9771` on `main` at `c4f8c94fd` (the sweep of record ran at `008132c`).

## How it was measured

A scratch crate on `jackioh-ai`, not committed, dealt pass 2's games as `sweep_at_risk` does: Hard's handicap
against greedy on Easy's, seeds `sweep2:hard:<id>:<n>` and `sweep2:hard:<id>:radiant:<n>` for n 1 to 24, the 397
at-risk ids of `sweep-2026-12-26.md` boosted by `AI_SWEEP.at_risk_boost`, S+ #81 (`pass2_keep_out`) out of the
filler, `AI_GATE_BUDGET`. `main` has moved since the sweep's tree, so these are not the sweep's games move for
move. No game had a thrown error, a rejected action, a simulated panic or a fallback.

Each turn start where a `Play` of the drill was legal is a position. For each one the drill was not played in:

1. Two sampled worlds were searched with the gate's beam and with a wide one (24 lines, 20,000 nodes), and the best line
   holding the drill was kept from each search, scored after the opponent's reply.
2. Hard's own planned line and those drill lines were replayed on the same 24 fresh worlds (`replay_line`, with
   the reply). "Better / worse" counts the worlds where the best drill line scored above and below Hard's.

Picking the best of up to four drill lines leans the comparison toward the drill.

## What Hard did

| face | affordable turns | playable turns | games it was played in | sweep of record: playable, plays |
|---|---:|---:|---:|---|
| 052 base | 22 | 6 | 0 | 8, 0 (27 games) |
| 052 Radiant | 45 | 15 | 1 (n 11, turn 23) | 7, 0 |
| 053 base | 21 | 8 | 0 | 2, 0 (25 games) |
| 053 Radiant | 28 | 10 | 1 (n 20, turn 20) | 6, 0 |

These count turn starts only; the sweep also counts a turn a card is played in, and games that dealt it as filler.

The drill was a candidate at every one of the 39 positions, so none is missing from the candidates. The 37 where it
was not played, the scores medians over the 24 worlds, `won` a line that wins the game there in the median world:

| face | n, turn | hand | Hard's line | best drill line | drill better / worse |
|---|---|---:|---:|---:|---:|
| 052 base | 4, 6 | 10 | 13.0 | -10.7 | 0 / 24 |
| 052 base | 4, 8 | 10 | 34.8 | -30.0 | 0 / 24 |
| 052 base | 11, 7 | 9 | -8.5 | -45.8 | 0 / 24 |
| 052 base | 13, 7 | 10 | 61.4 | 26.4 | 5 / 19 |
| 052 base | 18, 12 | 10 | 94.0 | 28.4 | 0 / 24 |
| 052 base | 24, 10 | 9 | won | -31210.5 | 0 / 24 |
| 052 Radiant | 1, 7 | 10 | 69.2 | 35.4 | 0 / 24 |
| 052 Radiant | 4, 8 | 9 | 27.4 | 21.8 | 0 / 24 |
| 052 Radiant | 4, 10 | 10 | 68.6 | -9.0 | 0 / 24 |
| 052 Radiant | 4, 12 | 10 | won | won | 0 / 0 |
| 052 Radiant | **6, 16** | 6 | -155.0 | -89.1 | **21 / 3** |
| 052 Radiant | 11, 15 | 8 | 62532.5 | 62504.5 | 0 / 24 |
| 052 Radiant | 11, 17 | 5 | 125034.2 | 125034.2 | 0 / 0 |
| 052 Radiant | 13, 7 | 10 | won | won | 0 / 0 |
| 052 Radiant | 16, 10 | 10 | 28.1 | -3.6 | 0 / 24 |
| 052 Radiant | 16, 12 | 9 | 98.7 | 30.1 | 0 / 24 |
| 052 Radiant | 22, 8 | 8 | 21.3 | 7.8 | 0 / 24 |
| 052 Radiant | 22, 10 | 9 | 19.5 | 15.9 | 0 / 24 |
| 052 Radiant | **22, 16** | 10 | -40.2 | -32.3 | **23 / 1** |
| 052 Radiant | 24, 10 | 10 | 46.2 | 21.0 | 0 / 24 |
| 053 base | 11, 7 | 6 | -11.0 | -22.6 | 7 / 17 |
| 053 base | 11, 9 | 10 | 249998.6 | 0.4 | 0 / 24 |
| 053 base | 14, 8 | 10 | 71.0 | 16.4 | 0 / 24 |
| 053 base | 18, 10 | 9 | -31169.6 | -31214.6 | 0 / 24 |
| 053 base | 18, 12 | 9 | -62439.0 | -62442.4 | 10 / 14 |
| 053 base | 23, 7 | 8 | 61.1 | 22.3 | 0 / 24 |
| 053 base | **23, 9** | 8 | 85.0 | 90.3 | **24 / 0** |
| 053 base | 24, 8 | 10 | won | 80.9 | 0 / 23 |
| 053 Radiant | 5, 7 | 9 | 96.4 | 72.5 | 1 / 23 |
| 053 Radiant | 17, 15 | 9 | 58.2 | 11.9 | 3 / 21 |
| 053 Radiant | 19, 9 | 10 | 54.1 | 32.1 | 5 / 19 |
| 053 Radiant | 20, 8 | 10 | -11.9 | -17.5 | 6 / 18 |
| 053 Radiant | 20, 10 | 10 | -4.6 | -7.9 | 9 / 15 |
| 053 Radiant | 20, 12 | 9 | -82.8 | -88.0 | 7 / 17 |
| 053 Radiant | 20, 18 | 10 | 22.0 | -25.9 | 12 / 12 |
| 053 Radiant | 22, 8 | 10 | 55.8 | 47.2 | 1 / 23 |
| 053 Radiant | 22, 10 | 9 | won in 12 of 24 | 49.0 | 2 / 20 |

The drill line was worse in most worlds at 30 positions, level at 4 and better at 3:

- **052 Radiant, game 6, turn 16: a miss.** On a hand of 6 with 8 crystals, a line of the drill, Comet Crash and
  Mind Games beats Hard's Miner mk5. Decided again on 16 other random streams, Hard planned the drill once;
  with 12 lines and 6,000 nodes, also once. The seat was well behind and lost the game.
- **052 Radiant, game 22, turn 16**: the drill line opens with Hard's own first play, RCTA (CN), and adds the
  drill at the end of the turn, on a hand that had been full. Hard planned the drill on 0 of 16 streams, so this
  may be a small miss too. The seat won the game.
- **053 base, game 23, turn 9**: the drill line opens with Hard's own first step, an attack. Hard won the game
  that turn.

## Why Hard plays it so seldom

- **052 is priced, and the price is small on a full hand.** `turn_hook_prices` (R2477000, R5309000) gave the Radiant
  face 11.4 on a hand of 4, 9.1 on 5, 6.8 on 6, 3.0 on 8, 1.5 on 9 and 0 on 10; the base 1.0 on 9 and 0 on 10. Hard
  draws two cards a turn, and 16 of the 20 positions where it declined 052 had a hand of 9 or 10.
- **The gate's beam often drops 052's line**, and a line list would not help: a wide beam (24 lines, 60,000
  nodes) kept a drill line at every position on both worlds, and the table compares the best of those.
- **053 is weighed closely.** At turns 8, 10, 12 and 18 of Radiant game 20, other random streams planned the drill
  on 4, 3, 8 and 7 of 16: a near-even choice, not a refusal.

This matches `screen-8631-weak-cards.md`: the gap to Easy comes from a Hard seat's fuller hand. "Hard" and "Easy"
are handicaps on one AI, not two search depths.

## Why no forced pair ran

A forced pair measures a change (`training/improve.md`), and there is none: both builds would be the same AI.
`cargo jackioh stats --force` could not have measured this in any case, since it deals no handicap and has no
option for a Radiant face. So there is no interval, decided or diverged count to record.

## The scenes

The tests pass on `main` without any AI change: they hold what Hard does and prove no fix. In
`crates/ai/tests/ai/competence_plays.rs`, both drills on both faces are played on every cursor by Easy at 5
crystals and Hard at 6 and 8, Airblast Drill on hands of 1, 4, 7 and 10; every decision is legal, no fallback and
free of simulated panics. In `crates/ai/tests/ai/giga_hand.rs`,
`r5309000_a_hand_airblast_drill_is_priced_by_the_room_its_fill_finds` holds the price's fall to 0 on a full hand.

## What the next sweep should expect

- Both Radiant faces were played here, once each in 24 games. That is rare enough for a sweep to go either way.
- Neither base face was, so either may be flagged `neverPlayed` again, for the full hand above.
- If a later record finds Hard declining Airblast Drill on a hand of 6 or fewer again, start from Radiant game 6,
  turn 16. A second such position would be a reason to look at the search.
