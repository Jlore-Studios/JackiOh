# Screen record, #9927: should Hard cast The Otherworld's Champions' base face?

**Verdict: reverted.** Pricing the champions' bodies in hand made the AI cast the card, but the screen did not show that
it wins more: +1.2 points over 400 forced pairs, 95% interval -1.2 to +3.7, 25 decided (15 to 10). The rule set before
the run keeps a change only when the interval is above 0, so `crates/ai/src/` is unchanged. The shadow ban is untouched
(R186, R1678000).

- **Card**: Vainglorious+ #22 The Otherworld's Champions, `vaingloriousplus-022`, a (5) Spell, "Add a Worldspine Wurm,
  a Vigor and an It That Betrays to your hand." The 2026-12-28 sweep of record banned its base face on Hard: 13 playable
  turns, no play.
- **Tree**: `bot/issue-9927` on `main` at `d11ab20b3`, which is also the control.

## Why Hard refuses it

- **The evaluation reads no body in hand.** `doomed_hand_card_value` prices a hand card by its cost, so a base 15/15
  counts as a 1/1 of its cost, and `crystals_past_reach` takes more off while it costs more than the seat's crystals can
  reach (R9124000). With the card and a plain (5) 5/5 in hand, the AI played the 5/5 on 8 of 8 turns (four seeds, at 5
  crystals and at Hard's most). The Radiant face counts part of what its body has over the printed one
  (`face_uplift`), and Hard casts that face.
- **The hand is often full.** At 10 of Hard's 16 playable base turns below it held 10 cards, where a cast made first
  keeps one champion and burns two (R4).

## The declined turns

`jackioh declined vaingloriousplus-022`, Hard, games 1 to 24 a face, on both builds. Each build scores with its own
evaluation, so this is a lead and no keep rule. The builds' games part once a play differs.

| face | build | playable turns | declined | games with a cast |
|---|---|---:|---:|---:|
| base | control | 16 | 16 | 0 |
| base | change | 11 | 9 | 2 |
| Radiant | control | 8 | 3 | 4 |
| Radiant | change | 6 | 2 | 4 |

On the control the cast's line scored better in most of 24 worlds at three base turns, all in game 13: turn 11 (23 to 1),
turn 13 (17 to 7) and turn 19 (17 to 7). The control's base turns:

| n, turn | hand | Hard's line | best card line | card better / worse |
|---|---:|---:|---:|---:|
| 11, 7 | 10 | 75.2 | 21.9 | 0 / 24 |
| 11, 9 | 10 | won | 101.3 | 0 / 24 |
| 13, 7 | 10 | 14.9 | -9.9 | 0 / 24 |
| 13, 9 | 9 | 27.7 | -9.3 | 0 / 24 |
| 13, 11 | 10 | -1.5 | 4.6 | 23 / 1 |
| 13, 13 | 10 | 7.6 | 8.4 | 17 / 7 |
| 13, 15 | 10 | 30.7 | 17.9 | 0 / 24 |
| 13, 17 | 10 | 44.2 | 41.3 | 12 / 12 |
| 13, 19 | 10 | 54.2 | 62.1 | 17 / 7 |
| 13, 21 | 10 | 46.0 | 27.2 | 1 / 23 |
| 14, 8 | 8 | 28.4 | -9.1 | 0 / 24 |
| 14, 10 | 8 | 37.4 | -0.4 | 0 / 24 |
| 14, 12 | 8 | 95.9 | 92.1 | 12 / 12 |
| 14, 14 | 8 | won | won | 2 / 0 |
| 24, 8 | 9 | 84.8 | 57.2 | 2 / 22 |
| 24, 10 | 10 | won | won | 5 / 0 |

## The change that was screened

In `own_hand_card_value`, a Worldspine Wurm, a Vigor or an It That Betrays in the seat's own hand added 0.25 of its
printed base body's `face_worth`, times `stay_turn_share` for each crystal its own cost stood past `next_turn_crystals`,
in the same Brittle, discard and Bind shares as its price by cost. No other card's price moved.

The weight was chosen before the screen: 0.25 if it passed every scene, else 0.5. It passed, so 0.5 was never tried. In
the scenes the AI cast the card over the 5/5 on all 8 turns, played an 8/8 instead with a full hand, played a Taunt
instead when facing lethal, and played each champion once it was affordable. 0.75 was ruled out by arithmetic: a held
Vigor would have counted as much as one on the field.

## The screen

Forced pairs, since the arena deals neither side a shadow-banned card and the dev set cannot measure this one. 400 games a
build, fixed in advance: `jackioh stats --force vaingloriousplus-022 --games 400`, then `stats compare`. They deal the
base face to one seat, both seats at full strength and with no handicap.

| holder's wins, control | holder's wins, change | paired | 95% interval | decided | diverged |
|---:|---:|---:|---:|---:|---:|
| 49.2% | 50.5% | +1.2 points | -1.2 to +3.7 | 25 (15 to wins, 10 to losses) | 131 |

At 25 decided games it is over `SCREEN_MIN_DECIDED` (20), so it is not an inconclusive read that the scenes could settle.
It rules out a loss of more than about a point and leaves room for a small gain. It was not extended, and no second weight
was tried on these deals.

CPU, both builds in turn on games 1 to 12, three rounds: 158.7, 157.5 and 151.9 s on the control, 168.4, 163.0 and 163.2 s
on the change. Four of the 12 games played out differently, so this does not separate the term's own cost from longer
games. A later attempt should measure that before it is kept.

## For a later attempt

- Do not screen this weight again on new deals to get a better read (`training/improve.md`). A different change needs its
  own reason, and its own screen sized in advance.
- With the change on, Hard still declined two base turns whose cast it scored higher, both in game 14: turn 10 (24 to 0)
  and turn 12 (16 to 8). The search missed those lines, which the price cannot mend. One game is too few to widen the beam
  on.
- A later sweep may flag or clear the base face with no change to the AI, since a ban here rests on a card seldom worth
  casting over the turn's other plays.
