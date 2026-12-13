# Screen record, #6956: does Hard skip Strip Miner mk5 and Ice Miner mk5?

**Verdict: drop, no candidate.** The diagnosis found no defect to change, so no candidate was built and
no forced-card screen ran (`training/improve.md`, How much a result says: a no-op or an unmotivated change
is not screened to get a verdict). `crates/ai/src/` is unchanged; the diagnosis scenes stay as tests in
`crates/ai/tests/ai/miners.rs`. The shadow ban is untouched: both ids stay in `SHADOW_UNBANNED`
(`crates/ai/src/shadow_ban.rs`), and pass 2 below clears both on this tree anyway.

- **Cards**: Stinkyscape++ #16 Strip Miner mk5, `stinkyscapeplusplus-016`, a (4) 0/4 (Radiant 0/8),
  Unlucky 2, "Activate 2: Gain 3 random Stinkyscape Resources" (Radiant: Radiant ones); Stinkyscape++ #18
  Ice Miner mk5, `stinkyscapeplusplus-018`, a (4) 0/4 (Radiant 0/8), Lucky 1, "Activate: Gain a Water or a
  Heavy Water" (Radiant: Radiant ones), once a turn (R6510005). Both are on `activation_line_def_ids`.
- **Tree**: `main` at `bf4af44a9616dff9d802090da89ad0aa9ef47c9b` (the sweep of record ran at `44ae8e6`).

## What "Hard" and "Easy" mean here

They are the sweep's handicap tiers, not two search depths. `sweep_config` (`crates/ai/src/sweep.rs`)
seats the same AI at `AI_GATE_BUDGET` on both, against greedy on Easy's handicap; only the AI seat's
handicap differs (`AI_DIFFICULTY`, `crates/engine/src/config.rs`). Easy's is a human's: crystals equal to
the turns it has started, up to `MAX_MANA` 4. Hard's `mana_bonus` 1 and `mana_cap` 7 give it crystals one
over its turns started, up to 7 (R181: 5 on its fourth turn, 7 from its sixth). The same `mana_cap` is
also the deck builder's limit, so its deck is dearer. Hard also gets `HARD_EXTRA_DECK_CARDS` more deck
cards, one more opening card and one more draw every turn. So the question was never what Hard's search
sees, but what a Hard seat's position does to the miner's play line: a fuller hand, up to 3 crystals
more, a dearer deck and a second draw.

## What the sweep of record measured

`training/history/sweep-2026-12-08.md` lines 773, 782 and 902-903: in pass 2 (24 games per face, the
card forced) Hard never played Strip Miner mk5's base face (16 playable turns) or Ice Miner mk5's Radiant
face (27), while Easy played every face of both.

## Sweep, re-run on this tree (not of record)

`cargo jackioh sweep --json stinkyscapeplusplus-016 stinkyscapeplusplus-018` with a release build of this
tree, then `--pass2` on its lines for both ids, then `--report`. Pass 1 ran 09:50 to 10:07 UTC on
2026-12-13 (17 min), pass 2 10:07 to 11:01 (54 min), each one process on a 4-core runner that debug test
builds and test runs shared for most of the time. That can move the timeout counts, and since the sweep
decides against the clock (R5679005) it can move single decisions too. The seeds are the sweep's
(`sweep:<tier>:<id>:<n>`, `sweep2:…`), but the AI and the pool have moved since `44ae8e6`, so the games
differ.

Pass 1, 8 games per face:

| id | tier | face | flags | drawn/games | affordable turns | playable turns | plays | timeouts | raw timeouts | eval delta sum |
|---|---|---|---|---|---|---|---|---|---|---|
| stinkyscapeplusplus-016 | easy | base | — | 4/8 | 5 | 5 | 1 | 0 | 0 | +1.6 |
| stinkyscapeplusplus-016 | easy | radiant | — | 2/8 | 2 | 2 | 2 | 0 | 32 | +2.2 |
| stinkyscapeplusplus-016 | hard | base | neverPlayed | 4/8 | 7 | 6 | 0 | 0 | 0 | n/a |
| stinkyscapeplusplus-016 | hard | radiant | — | 1/8 | 1 | 1 | 0 | 0 | 0 | n/a |
| stinkyscapeplusplus-018 | easy | base | — | 5/8 | 13 | 9 | 3 | 0 | 1 | +7.4 |
| stinkyscapeplusplus-018 | easy | radiant | — | 7/8 | 13 | 9 | 5 | 0 | 13 | +17.5 |
| stinkyscapeplusplus-018 | hard | base | neverPlayed | 4/8 | 12 | 10 | 0 | 0 | 0 | n/a |
| stinkyscapeplusplus-018 | hard | radiant | — | 4/8 | 7 | 6 | 3 | 0 | 2 | +10.5 |

Pass 1 put both cards at risk again, each on its base face, so pass 2 ran (24 games per face, at-risk
filler ×4; the games column also counts the other card's forced games it was dealt into as filler):

| id | tier | face | verdict | drawn/games | affordable turns | playable turns | plays | uses | landed uses | timeouts | raw timeouts | mean eval delta |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| stinkyscapeplusplus-016 | easy | base | cleared | 14/26 | 26 | 26 | 6 | 30 | 6 | 0 | 22 | 1.7 |
| stinkyscapeplusplus-016 | easy | radiant | cleared | 8/24 | 10 | 10 | 6 | 20 | 6 | 0 | 9 | 2.4 |
| stinkyscapeplusplus-016 | hard | base | cleared | 11/25 | 28 | 16 | 1 | 2 | 1 | 0 | 9 | 1.6 |
| stinkyscapeplusplus-016 | hard | radiant | cleared | 11/24 | 26 | 18 | 2 | 7 | 2 | 0 | 28 | 3.1 |
| stinkyscapeplusplus-018 | easy | base | cleared | 14/26 | 32 | 20 | 4 | 12 | 4 | 0 | 11 | 2.0 |
| stinkyscapeplusplus-018 | easy | radiant | cleared | 12/24 | 26 | 21 | 9 | 19 | 9 | 0 | 28 | 4.1 |
| stinkyscapeplusplus-018 | hard | base | cleared | 13/30 | 43 | 30 | 2 | 2 | 2 | 0 | 17 | 2.0 |
| stinkyscapeplusplus-018 | hard | radiant | cleared | 11/24 | 33 | 18 | 2 | 3 | 2 | 0 | 2 | 3.0 |

Pass 2 clears both on every face: Hard plays each face, rarely (1 to 2 plays in 16 to 30 playable
turns), to a positive mean change, against Easy's 4 to 9 in 10 to 26. The rest of this record asks
whether that low rate is a defect.

## The positions Hard declines in

`cargo jackioh trace` replays only the gate matchups, and sweep games keep no log, so the 0-play seeds
cannot be traced. Instead a throwaway test (not committed) built each game as `sweep_config` does for pass
1 (the forced card, `SHADOW_BAN` filler, each tier's handicap, greedy on Easy's), on seeds 1 to 24, and
played it with `play_match`. No clock was in the loop, so its games are not the sweep's. At every AI
decision where the miner could be played, it recorded the AI's choice and ran `beam_search` on the true
state at `AI_GATE_BUDGET` with the decision's prices.

| card | tier | face | playable turns | decisions | played | miner-first line ranked first, declined | played, miner-first line not first | median hand at a decline |
|---|---|---|---|---|---|---|---|---|
| #16 | easy | base | 19 | 25 | 5 | 0 of 5 | 0 | 9 |
| #16 | hard | base | 16 | 29 | 3 | 1 of 3 | 1 | 9 |
| #18 | easy | base | 14 | 16 | 7 | 0 of 6 | 1 | 5 |
| #18 | hard | base | 33 | 48 | 3 | 2 of 3 | 2 | 9 |
| #18 | hard | Radiant | 19 | 23 | 7 | 3 of 7 | 3 | 9 |

- On 81 of Hard's 87 declines the search's own best line did not start with the miner. Its best
  miner-first line scored a median 19.5 to 32.8 below it. The smallest gap was 4.2 on Easy and 0 on Hard, a tie the decision broke elsewhere.
- On Hard the decision disagreed with the true-state beam both ways about equally: it declined the
  miner 6 times where the beam ranked its line first, and played it 6 times where it did not. The decision
  scores 3 determinized worlds with the enemy's reply, not the true state, and Hard's fuller hands give it
  more near-tied lines. Easy played the miner on all 11 decisions where the beam ranked its line first. That reads as noise between near-equal lines, not as a
  bias against the miner.
- On 3 of Hard's 100 spots no line started with the miner at all: another `activation_line_def_ids` card
  in hand took the one `discount_lines` slot (hypothesis (c) of the plan). A beam 8 and 16 lines wide on
  those three states, with 8 times the nodes, found the miner-first lines scoring -50.2 against the best 7.9
  and 40.7 to 95.9 against 112.7 to 120.1: the cut lost nothing better.

## The scenes on Easy's crystals

These scenes carry no handicap. The AI is on turn 9 with 4 crystals, an Easy seat's most, and an empty
field, against Mr. Vanilla (4/4), the miner in hand beside copies of a card it cannot cast; seed `r6956`. Mr. Small (`felinorsvshumans-013`, a (5) vanilla 20/20) is
the filler. Every card of (6) or more in the pool carries "Float reduces cost" or other cost text, and
"Float" rows use Unstoppable Force (`felinorsvshumans-033`, (10), Float reduces cost) instead. "Hold",
"play" and "mined" are `evaluate(…, NextSwing::Enemy, &AI_EVAL)` of the state as it is, after the play,
and after every Activate it has this turn. "7/7" is the state after playing Core #25 (a (4) 7/7 Armor 7)
instead. "AI" is what `play_ai_turn` did on cursors 0 to 3 at `AI_GATE_BUDGET`: `P<n>` played the miner
and used it n times, `-` held it.

| card | face | beside the miner | hand | hold | play | mined | 7/7 | AI |
|---|---|---|---|---|---|---|---|---|
| #16 | base | 2 Mr. Small | 3 | -34.8 | -33.2 | -27.2 | — | P2 P2 P2 P2 |
| #16 | base | 8 Mr. Small | 9 | -19.8 | -18.2 | -16.2 | — | P2 P2 P2 P2 |
| #16 | base | 9 Mr. Small | 10 | -17.3 | -15.7 | -14.7 | — | P2 P2 P2 P2 |
| #16 | base | 7/7, 2 Mr. Small | 4 | -32.6 | -31.0 | -25.0 | -10.3 | - - - - |
| #16 | base | 7/7, 8 Mr. Small | 10 | -17.6 | -16.0 | -15.0 | 4.7 | - - - - |
| #16 | Radiant | 2 Mr. Small | 3 | -32.3 | -29.2 | -20.2 | — | P2 P2 P2 P2 |
| #16 | Radiant | 9 Mr. Small | 10 | -14.8 | -11.7 | -10.2 | — | P2 P2 P2 P2 |
| #16 | Radiant | 7/7, 2 Mr. Small | 4 | -30.1 | -27.0 | -18.0 | -7.8 | P2 P2 P2 P2 |
| #16 | Radiant | 7/7, 8 Mr. Small | 10 | -15.1 | -12.0 | -10.5 | 7.2 | - - - - |
| #18 | base | 2 Mr. Small | 3 | -34.8 | -32.8 | -31.8 | — | P1 P1 P1 P1 |
| #18 | base | 9 Mr. Small | 10 | -17.3 | -15.3 | -14.3 | — | P1 P1 P1 P1 |
| #18 | base | 7/7, 2 Mr. Small | 4 | -32.6 | -30.6 | -29.6 | -10.3 | - - - - |
| #18 | Radiant | 2 Mr. Small | 3 | -32.3 | -28.8 | -27.3 | — | P1 P1 P1 P1 |
| #18 | Radiant | 9 Mr. Small | 10 | -14.8 | -11.3 | -9.8 | — | P1 P1 P1 P1 |
| #18 | Radiant | 7/7, 2 Mr. Small | 4 | -30.1 | -26.6 | -25.1 | -7.8 | - - - - |
| #16 | base | 2 Float | 3 | -34.2 | -32.6 | -26.6 | — | P2 P2 P2 P2 |
| #16 | Radiant | 2 Float | 3 | -31.7 | -28.6 | -19.6 | — | P2 P2 P2 P2 |
| #18 | base | 2 Float | 3 | -34.2 | -32.2 | -31.2 | — | - - - - |
| #18 | Radiant | 2 Float | 3 | -31.7 | -28.2 | -26.7 | — | P1 P1 P1 P1 |

What they show, against the plan's hypotheses:

- **(a) Hand cap, on 4 crystals: not it.** Beside nine dead cards the hand is full. Ice's one gain takes
  the slot the miner's own play frees, and Strip's gains past that slot burn (§6.3). The evaluation reads the burn:
  Strip's mining adds 1.0 to 2.0 there, against 6.0 (base) and 9.0 (Radiant) in the smaller hand. The AI
  still plays every face and mines it out on every cursor.
- **(b) Resource prices: no wrong number.** On every scene the AI plays the miner wherever nothing else
  scores above it, and its mined-out line always scores above holding (by 2.6 to 12.1).
- **What the AI plays instead: a better line.** Beside the (4) 7/7, the 7/7 scores 14.7 (#16 base) to
  19.3 (#18 base) above the mined-out miner, and the AI plays it. Strip's Radiant face is played over it,
  though its static "mined" is below the 7/7: its line goes on to cast the Radiant Resources it
  gained. Once a full hand burns most of them, the AI plays the 7/7 there too.
- **Float competes too.** Ending the turn on 4 crystals takes (4) off each Float card in hand. The
  passed line then nets 2 × 4 × `float_discount` (0.8) less 4 × `unspent_mana` (0.8), +3.2 with two such
  cards. The AI floats over Ice's base face, whose mining adds 3.0, and plays every face whose mining adds
  more (Ice Radiant 5.0, Strip 7.6 and 12.1). Every card of (6) or more in the pool is a Float card or
  carries other cost text. Hard's deck builder weighs a card down as uncastable only above (8)
  (`mana_cap` 7 plus `AI_DECK.cost_slack`), Easy's above (5) (`mana_cap` 4, `MAX_MANA`), and Hard's
  curve moves 7.5 points of share into the (4)+ bucket where Easy's moves none (`curve_shift_per_mana`
  times `mana_cap` over `MAX_MANA`, 0 for Easy). So the miner's rivals for its 4 crystals are more common
  in a Hard seat's hand.
- **(d) Replay cuts: not measured on their own.** `SearchStats.replaysCut` was not read. The two-way
  disagreement above suggests that whatever cutting a replay at a gained card (R4447000) costs, it moves
  Hard's close calls both ways rather than against the miner.

## The scenes at a Hard seat's crystals

The scenes above hold a full hand, but not a Hard seat's crystals or its second draw. These give the AI
seat Hard's handicap, on the turn that gives it 5 crystals (turn 7) and 7 crystals (turn 11), all of them
unspent. The dead cards are Mr. Smalls at (9) (`costMod` 4, the harness's R65 cost setup), above
anything a Hard seat's 7 crystals can cast. The board and opponent are as above. "Hold", "play",
"mined" and "AI" read as before, and "rival" is the state after playing the card beside the miner.

| card | face | crystals | beside the miner | hand | hold | play | mined | rival | AI |
|---|---|---|---|---|---|---|---|---|---|
| #16 | base | 5 and 7 | 9 dead | 10 | -35.3 | -33.7 | -32.7 | — | P2 P2 P2 P2 |
| #16 | Radiant | 5 and 7 | 9 dead | 10 | -32.8 | -29.7 | -28.2 | — | P2 P2 P2 P2 |
| #18 | base | 5 and 7 | 9 dead | 10 | -35.3 | -33.3 | -32.3 | — | P1 P1 P1 P1 |
| #18 | Radiant | 5 and 7 | 9 dead | 10 | -32.8 | -29.3 | -27.8 | — | P1 P1 P1 P1 |
| #16 | base | 7 | 7/7, 8 dead | 10 | -33.6 | -32.0 | -31.0 | -11.3 | - - - - |
| #16 | Radiant | 7 | 7/7, 8 dead | 10 | -31.1 | -28.0 | -26.5 | -8.8 | - - - - |
| #18 | base | 7 | 7/7, 8 dead | 10 | -33.6 | -31.6 | -30.6 | -11.3 | - - - - |
| #18 | Radiant | 7 | 7/7, 8 dead | 10 | -31.1 | -27.6 | -26.1 | -8.8 | - - - - |
| each | each | 7 | 7/7 at (3), 8 dead | 10 | | | | | P2 / P1 on every cursor, beside the 7/7 |
| #18 | base | 7 | Pointmaster, 8 dead | 10 | | | | | P0 P0 P0 P0 |
| #18 | base, no handicap | 7 | Pointmaster, 8 dead | 10 | | | | | P1 P1 P1 P1 |

- **With nothing better, a Hard seat plays every face.** On 5 and on 7 crystals it plays every face and
  mines it out on every cursor. At 7 its 3 spare crystals cast what it gained.
- **A stronger play wins, and with room for both the AI plays both.** At 7 crystals a (4) 7/7 and a
  (4) miner don't both fit. The AI plays the 7/7, which scores 17.3 (Ice Radiant) to 19.7 (Strip base)
  above the mined-out miner. With the 7/7 at (3) both fit, and it plays both and mines the miner out.
- **The second draw makes a gain into a near-full hand cost a card.** Ice base beside Pointmaster (2)
  on 7 crystals: the AI plays both, and Pointmaster takes the 4/4. At that point the Activate would hold
  the hand at 9, and a Hard seat's two draws next turn would burn one (§6.3). Ending the turn holds 8,
  which takes both draws. The true-state beam ranks the Activate first (-12.2 against -13.2, scored at
  the end of the turn). The reply (`reply_score`, which plays the opponent's turn and the seat's next
  draws) reverses it on all three determinizations of seed `r6956`: -11.1, -11.1 and -10.8 for the gain
  against -10.5, -10.8 and -10.5 for ending. So the AI ends its turn with the Activate unused on every
  cursor. With the handicap removed (one draw a turn), the gain burns nothing. The reply scores it a
  point above ending (-11.0, -11.0, -10.7 against -12.0, -12.0, -11.7), and the AI takes it on every
  cursor. Strip's gains are worth more than the draw they burn: beside Pointmaster the AI mined Strip
  out on every cursor, on either face (not kept as a test). Ice's Radiant Water is about even with the
  draw: there the reply put the two lines within 0.2 on each world, and the AI took the gain on 2 cursors
  of 4 (not kept as a test).

That last scene is hypothesis (a) in the form only a Hard seat meets: its hand cap reached through the
second draw. The search reads the burn as it is, so this is a correct decline, not a defect. It is also
not a decline of the miner: the miner is played, and only a low-value gain is skipped.

## Verdict

So Hard's low rate comes from its position. The real-position analysis above is what rests on
real Hard states: games built as `sweep_config` builds them, with Hard's handicap, crystals and dearer
deck. In them Hard's best line did not start with the miner on 81 of its 87 declines, by a median 19.5 to
32.8. On the other 6 the decision disagreed with the true-state beam, and 6 plays where the beam ranked
the miner's line lower balance them. Its hand at a decline was a median 9 cards, which the second draw
keeps near full. The Hard scenes add the two ways that shows. With 5 or 7 crystals Hard more often holds
a play its evaluation scores above a (4) 0/4, and a gain into a near-full hand can cost next turn's
draw. Neither set holds a miner where the AI's own evaluation scored the miner's line above the one it
took.

The tests (`cargo test -p jackioh-ai --test ai miners::`): on Easy's crystals,
`strip_miner_mk5_scores_hold_and_play_as_traced` (the numbers of the Strip base rows beside 2 and 8 Mr.
Smalls and beside the 7/7 and 2), `easy_position_plays_either_miner_and_mines_it_out`,
`a_full_hand_plays_either_miner_and_mines_it_out_though_its_gains_burn`,
`either_miner_yields_to_a_seven_seven_its_evaluation_scores_higher` and
`ice_miner_mk5_yields_to_float_where_floating_scores_higher`; with a Hard seat's handicap,
`hard_seat_plays_either_miner_and_mines_it_out_at_five_and_seven_crystals`,
`hard_seat_on_seven_crystals_yields_either_miner_to_a_stronger_play_and_plays_both_when_both_fit` and
`a_hard_seats_second_draw_burns_where_ice_miner_mk5s_base_gain_fills_the_hand`.

## Why no screen ran

The plan for #6956 decided before any code: a candidate only for a defect the diagnosis finds (Hard
holding the miner where its own evaluation scores the play-and-use line above holding, or a price the
scenes show wrong in numbers), and no screen without a candidate. The scenes and the real positions found
neither. Rejected without a defect behind them, as the plan set out: listing the ids again (both are
already in `activation_line_def_ids`), a heavier `activation` weight or Activate price, a wider
`discount_lines` (the three slot cuts lost nothing better), banning or watching the cards, `AI_BUDGET`,
card data and `sweep --write`.

If a later sweep shows Hard skipping a miner on a turn it has nothing better to cast, start from the Hard
scenes above: they pin where the line between playing and holding falls today. If it shows Hard playing
a miner and leaving its Activate unused, check the second-draw burn first.
