# Screen record, #9815: does Hard refuse Ego Death and Alternate Fate?

**Verdict: drop both, no candidate.** Hard already plays both cards on today's `main`, rarely. At the 76 turn starts
where it declined one, the card's line scored worse in most worlds at 67, level at 5 and better at 4, and no card
met either condition set before the run. So nothing was priced, no forced pair ran and `crates/ai/src/` is unchanged.
The shadow ban is untouched (R186, R1678000): unbanning is the sweep of record's.

- **Cards**: FvH #173 Plagiarized: Ego Death, `felinorsvshumans-173`, a (3) Spell, "Swap hands with your opponent.
  The cards you get cost (1) less." (Radiant: (2) less); M #26 Alternate Fate, `meditative-026`, a (2) Tradable Field
  Spell: neither player generates mana naturally, and at the end of turn a Mana Well fills every empty backrow zone of
  both sides (Radiant: yours are Radiant).
- **Tree**: `bot/issue-9815` on `main` at `0fbe2e580`.

## The counts

`jackioh sweep --json <id>`, then `jackioh sweep --pass2 <both files> <id>`: pass 2's 24 forced games a row, plays /
playable turns. No error, timeout or suspect.

| card | Easy base | Easy Radiant | Hard base | Hard Radiant |
|---|---:|---:|---:|---:|
| #173 today | 9 / 39 | 9 / 36 | 1 / 34 | 2 / 35 |
| #173, `sweep-2026-12-25.md` | 5 / 48 | 7 / 30 | **0 / 43** | 2 / 29 |
| #26 today | 3 / 20 | 1 / 10 | 2 / 18 | 0 / 11 |
| #26, `sweep-2026-12-26.md` | 3 / 16 | 0 / 8 | **0 / 21** | **0 / 7** |

The bold cells are the bans. #26's base rows there also hold games that dealt it as filler (29 on Easy, 35 on Hard),
and `main` has moved since both sweeps, so these are not their games move for move. A ban here rests on a play too
rare to show up in every 24 games, not on a refusal.

## How it was measured

A scratch crate on `jackioh-ai`, not committed, dealt pass 2's Hard games as `sweep_at_risk` does: the same seeds,
397 at-risk ids, `pass2_keep_out` (S+ #81), `AI_GATE_BUDGET`, and every set previewed, as the sweep command does. Its
plays and playable turns equal the shipped command's on all four rows.

Each turn start where a `Play` of the card was legal is a position. A turn that played or Traded it is no decline. At
each decline:

1. Two sampled worlds were searched with the gate's beam and a wide one (24 lines, 60 root moves, 20,000 nodes), and
   the best line playing the card was kept from each, scored after the reply.
2. Hard's planned line and those lines were replayed on the same 24 fresh worlds (`replay_line`, with the reply). The
   card's line below is the one with the best median there, which leans the comparison toward the card.
3. Both lines were played out from the true state to the end of the game, Hard against greedy, 4 pairs a position,
   each pair on one set of streams. A step the true state refuses hands the turn back to Hard.

A candidate was to be built if either held: the card's line better in at least 18 of 24 worlds at positions of two or
more games sharing a cause; or a card's pooled playouts on a face with a 95% interval above 0.

## What came of it

| card and face | declines (games) | Traded turns | card better / worse / level | playout wins, Hard's line / card's | edge per pair, 95% interval |
|---|---:|---:|---:|---:|---:|
| #173 base | 33 (11) | 0 | 2 / 29 / 2 | 131 / 132 of 132 | +0.008 (-0.010 to +0.025) |
| #173 Radiant | 33 (9) | 0 | 1 / 30 / 2 | 128 / 130 of 132 | +0.015 (-0.005 to +0.035) |
| #26 base | 6 (3) | 10 | 1 / 5 / 0 | 23 / 24 of 24 | +0.042 (-0.184 to +0.267) |
| #26 Radiant | 4 (3) | 7 | 0 / 3 / 1 | 16 / 12 of 16 | -0.250 (-1.482 to +0.982) |

The intervals are clustered by game, since a game's positions are not independent.

**The playouts say little.** Hard on its handicap beats greedy from nearly every one of these positions whichever line
it takes: the two arms ended differently in 10 of 304 pairs. They rule out a large loss from holding #173, and could
not show a small one; for #26 there are too few games to rule out much. The verdict rests on the tallies.

Every decline. Scores are medians over the 24 worlds; `won` and `lost` are a game decided there in the median world,
and a score in the 100,000s averages won endings with open ones. † No search kept a line of the card, so its play
followed by Hard's own line stands in.

| card and face | n, turn | hand, own v enemy | Hard's line | card's line | card better / worse | playout wins of 4, Hard's / card's |
|---|---|---:|---:|---:|---:|---:|
| #173 base | 1, 13 | 8 v 8 | won | 62.0 | 0 / 24 | 4 / 4 |
| #173 base | 3, 7 | 8 v 5 | 67.1 | 29.9 | 0 / 24 | 4 / 4 |
| #173 base | 3, 9 | 8 v 6 | 89.0 | 86.8 | 12 / 12 | 4 / 4 |
| #173 base | **3, 11** | 7 v 7 | 125097.1 | 562558.1 | **16 / 3** | 4 / 4 |
| #173 base | 4, 4 | 8 v 3 | 41.3 | -2.9 | 0 / 24 | 4 / 4 |
| #173 base | 4, 6 | 8 v 3 | won | 33.9 | 0 / 24 | 4 / 4 |
| #173 base | 4, 8 | 9 v 3 | won | 53.3 | 0 / 24 | 4 / 4 |
| #173 base | 9, 3 | 7 v 5 | 10.1 | -16.1 | 0 / 24 | 4 / 4 |
| #173 base | 9, 5 | 7 v 5 | 28.9 | -15.9 | 0 / 24 | 4 / 4 |
| #173 base | 9, 7 | 8 v 5 | won | -25.3 | 0 / 24 | 4 / 4 |
| #173 base | 10, 4 | 7 v 4 | 18.4 | -3.0 | 0 / 24 | 4 / 4 |
| #173 base | 10, 6 | 8 v 5 | 32.1 | -7.6 | 0 / 24 | 4 / 4 |
| #173 base | 12, 4 | 8 v 3 | -16.2 | -32.0 | 1 / 23 | 3 / 4 |
| #173 base | 12, 6 | 9 v 3 | 7.0 | -59.1 | 0 / 24 | 4 / 4 |
| #173 base | 17, 5 | 8 v 4 | 13.9 | -112.1 | 0 / 24 | 4 / 4 |
| #173 base | 17, 7 | 8 v 4 | 67.3 | 7.1 | 0 / 24 | 4 / 4 |
| #173 base | 17, 9 | 9 v 5 | won | won | 0 / 1 | 4 / 4 |
| #173 base | 18, 4 | 11 v 3 | 24.0 | -69.6 | 0 / 24 | 4 / 4 |
| #173 base | 18, 6 | 11 v 3 | 75.4 | -44.1 | 0 / 24 | 4 / 4 |
| #173 base | 18, 8 | 11 v 2 | won | won † | 3 / 0 | 4 / 4 |
| #173 base | 22, 12 | 9 v 4 | won | 59.6 | 1 / 23 | 4 / 4 |
| #173 base | 23, 3 | 7 v 5 | -6.4 | -27.0 | 0 / 24 | 4 / 4 |
| #173 base | 23, 5 | 10 v 5 | 28.6 | -32.5 | 0 / 24 | 4 / 4 |
| #173 base | 23, 7 | 10 v 6 | 54.1 | -16.5 | 0 / 24 | 4 / 4 |
| #173 base | 23, 9 | 10 v 6 | 72.2 | 55.8 | 0 / 24 | 4 / 4 |
| #173 base | 23, 11 | 10 v 5 | 67.3 | -9.1 | 0 / 24 | 4 / 4 |
| #173 base | 23, 13 | 10 v 5 | 94.3 | 30.8 | 0 / 24 | 4 / 4 |
| #173 base | 23, 15 | 9 v 8 | won | won | 0 / 0 | 4 / 4 |
| #173 base | 24, 4 | 8 v 3 | 9.5 | -30.0 | 0 / 24 | 4 / 4 |
| #173 base | 24, 6 | 9 v 3 | -7.3 | -81.5 | 0 / 24 | 4 / 4 |
| #173 base | 24, 8 | 10 v 2 | -27.2 | -163.0 | 0 / 24 | 4 / 4 |
| #173 base | 24, 10 | 10 v 2 | -11.8 | -88.9 | 0 / 24 | 4 / 4 |
| #173 base | 24, 12 | 10 v 2 | won | -42.4 | 0 / 24 | 4 / 4 |
| #173 Radiant | 1, 5 | 8 v 7 | 4.6 | -13.0 | 7 / 17 | 4 / 4 |
| #173 Radiant | 1, 7 | 10 v 7 | 31.4 | 13.9 | 0 / 24 | 4 / 4 |
| #173 Radiant | 1, 9 | 10 v 7 | 78.3 | 20.6 | 2 / 22 | 4 / 4 |
| #173 Radiant | 1, 11 | 10 v 10 | won | 76.6 | 0 / 24 | 4 / 4 |
| #173 Radiant | 2, 4 | 9 v 0 | 8.3 | -54.8 | 0 / 24 | 4 / 4 |
| #173 Radiant | 2, 6 | 10 v 0 | 39.1 | -40.5 | 0 / 24 | 4 / 4 |
| #173 Radiant | 2, 8 | 10 v 0 | 64.5 | -10.8 | 0 / 24 | 4 / 4 |
| #173 Radiant | 2, 10 | 10 v 0 | 94.0 | -11.2 † | 0 / 24 | 4 / 4 |
| #173 Radiant | 2, 12 | 9 v 0 | won | -25.0 | 0 / 24 | 4 / 4 |
| #173 Radiant | 5, 3 | 7 v 5 | 17.5 | -13.2 | 0 / 24 | 4 / 4 |
| #173 Radiant | 5, 5 | 8 v 6 | 103.1 | 59.0 | 0 / 24 | 4 / 4 |
| #173 Radiant | 5, 7 | 7 v 6 | 195.3 | 182.8 | 4 / 20 | 4 / 4 |
| #173 Radiant | 5, 9 | 7 v 5 | won | won | 0 / 0 | 4 / 4 |
| #173 Radiant | 6, 8 | 10 v 3 | won | 43.1 | 0 / 24 | 4 / 4 |
| #173 Radiant | 9, 15 | 4 v 0 | won | won † | 0 / 0 | 4 / 4 |
| #173 Radiant | 12, 4 | 9 v 2 | -14.6 | -60.0 | 0 / 24 | 4 / 4 |
| #173 Radiant | 12, 6 | 10 v 2 | -6.8 | -64.3 | 0 / 24 | 4 / 4 |
| #173 Radiant | 12, 8 | 10 v 4 | -13.4 | -31.9 | 3 / 21 | 4 / 4 |
| #173 Radiant | 12, 10 | 9 v 4 | won | 27.8 | 0 / 23 | 4 / 4 |
| #173 Radiant | 13, 3 | 7 v 6 | 20.8 | 7.9 | 4 / 20 | 4 / 4 |
| #173 Radiant | 13, 5 | 8 v 6 | won | 45.4 | 0 / 23 | 4 / 4 |
| #173 Radiant | 16, 4 | 10 v 3 | -6.9 | -53.6 | 0 / 24 | 4 / 4 |
| #173 Radiant | 16, 8 | 10 v 2 | 42.9 | -27.4 | 0 / 24 | 3 / 4 |
| #173 Radiant | 16, 10 | 10 v 3 | 62.0 | 12.9 | 0 / 24 | 4 / 4 |
| #173 Radiant | 16, 12 | 10 v 3 | 28.6 | 20.2 | 0 / 24 | 2 / 2 |
| #173 Radiant | 16, 14 | 10 v 2 | 9.2 | -17.6 | 0 / 24 | 4 / 4 |
| #173 Radiant | 16, 16 | 10 v 3 | -10.9 | -50.5 | 0 / 24 | 4 / 4 |
| #173 Radiant | 16, 18 | 10 v 3 | 41.8 | -80.9 | 0 / 24 | 4 / 4 |
| #173 Radiant | **16, 20** | 10 v 8 | 91.1 | 169.3 | **16 / 8** | 4 / 4 |
| #173 Radiant | 22, 4 | 9 v 4 | 5.4 | -21.9 | 2 / 22 | 3 / 4 |
| #173 Radiant | 22, 6 | 9 v 3 | 11.3 | -30.6 | 0 / 24 | 4 / 4 |
| #173 Radiant | 22, 8 | 10 v 3 | 22.3 | -17.5 | 1 / 23 | 4 / 4 |
| #173 Radiant | 22, 10 | 9 v 6 | 106.2 | 17.2 | 0 / 24 | 4 / 4 |
| #26 base | 2, 2 | 8 v 2 | -13.4 | -14.4 | 0 / 24 | 4 / 4 |
| #26 base | 2, 4 | 7 v 0 | -4.4 | -19.6 | 0 / 24 | 4 / 4 |
| #26 base | 2, 6 | 8 v 0 | 32.7 | -7.9 | 0 / 24 | 4 / 4 |
| #26 base | 15, 1 | 6 v 5 | -15.4 | -21.4 | 0 / 24 | 3 / 4 |
| #26 base | 20, 18 | 10 v 3 | 24.0 | -27.4 | 0 / 24 | 4 / 4 |
| #26 base | 20, 24 | 10 v 5 | won | won † | 1 / 0 | 4 / 4 |
| #26 Radiant | 4, 6 | 8 v 3 | 18.6 | -39.6 | 1 / 23 | 4 / 4 |
| #26 Radiant | 4, 8 | 8 v 3 | won | 52.0 | 0 / 24 | 4 / 4 |
| #26 Radiant | 16, 18 | 10 v 4 | won | lost | 0 / 24 | 4 / 0 |
| #26 Radiant | 22, 14 | 10 v 2 | won | won | 0 / 0 | 4 / 4 |

The four where the card's line did better:

- **#173 base, game 3, turn 11** (16 of 24): hands of 7 on both sides. Both lines open with the same play and
  attacks, and the swap comes after them.
- **#173 Radiant, game 16, turn 20** (16 of 24): the enemy held 8. The swap again follows the attacks, and Hard, left
  to go on from its own line, played the card that same turn in 3 of 4 playouts: a near-even choice.
- **#173 base, game 18, turn 8** (3 to 0) and **#26 base, game 20, turn 24** (1 to 0): both lines win in the median
  world, and the card's differs in a few.

None reaches 18 of 24. At #173 Radiant, game 12, turn 8, Hard's own plan at the turn start played the swap, later in
the line; it changed its mind on the way.

## Why Hard plays them so seldom

- **Ego Death gives away the better hand.** At its declines Hard held a median of 9 cards (base) and 10 (Radiant)
  against 4 and 3, and no more than the enemy's count at 3 of the 66. The swap is not read as standing still, as the
  issue supposed: the beam plays it out, and `material` prices the sampled hand received, its discount and the hand
  given. A term for "received less own" on top would count it twice.
- **The gate's beam often misses its line, and that costs nothing here.** Only the wide beam kept one at 24 of 33 base
  and 20 of 33 Radiant declines, and those lines scored worse all the same. So the evidence does not ask for the card
  in `AI_SEARCH.discount_def_ids`; it stays in `DISCOUNT_WAIVED`.
- **Alternate Fate is traded on purpose.** R9131020 makes it a dead Tradable card unless the enemy alone shows a Field
  Spell or Field Trap. 17 of its 29 playable turns Traded it, and the sweep's `plays` counts no Trade.

Two readings of Alternate Fate are left as they are. Nothing in `crates/ai/src/` but `duos.rs`
reads `natural_mana_on`, so the evaluation does not charge the seat for the refreshes it will lose. And
`summoned_field_spells` prices the Wells the card names for the seat holding it, not for the enemy. Both flatter the play, so mending them would play an
unplayed card less.

## Why no forced pair ran

A forced pair measures a change, and there is none. The deal screen the issue sized could not have measured one
either: the arena keeps each agent's shadow-banned cards out of its decks, so it would never deal these two.

## A first run on other deals

The scratch crate first ran without the sweep's preview of every set, which deals other filler, so its counts did not
match and its results are not used above. Alternate Fate finished there: 10 declines, and at one (base, game 11,
turn 15) the card's line was better in 24 of 24 worlds; its playouts went 1 to 0 of 4 to Hard's line. One game would
not have met the condition either. Ego Death's part was stopped once the mismatch showed.

## The scenes

In `crates/ai/tests/ai/competence_plays.rs`, each on both faces, Easy at 5 crystals and Hard at 6 and 8, four cursors:
Ego Death is played on an empty hand against a full one and held on a full hand against a thin one; Alternate Fate is
Traded while the enemy shows no field card and played when the enemy's backrow is full, so that only the seat gains
Wells. They pass on `main` without any AI change: they hold what the AI does and prove no fix.

## What the next sweep should expect

- Ego Death on Hard: one or two plays in 24 games a face, so either face may be flagged or cleared with no change to
  the AI.
- Alternate Fate on Hard: about two plays on the base face and none on the Radiant one, whose playable turns are
  mostly Trades.
- If a later record finds Hard declining Ego Death against a hand of 7 or more again, start from the first two
  positions above.
