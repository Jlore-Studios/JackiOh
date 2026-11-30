# Laser Drill and Airblast Drill sweep, issue #5309, 2026-11-28

R186's two-pass sweep over S+ #52 Airblast Drill and S+ #53 Laser Drill, run on issue #5309's branch
(R5309000: the AI's hand probes set a GIGA card where a play would anchor it), then run again with the
control binary on the same seeds. **This is not a report of record.** It is named so that neither
`sweep --write` nor `scripts/ci-scope.sh` reads it as a `sweep-*.md` report, and its bans are not written
to `crates/ai/src/shadow_ban.rs`.

## How it ran

- **Command**: `cargo jackioh sweep stinkyscapeplus-052 stinkyscapeplus-053`, both passes, since both cards
  are in `SHADOW_WATCH`. Pass 1 played 8 seeds per tier and face, and pass 2 played 24 (at-risk filler ×4)
  at `AI_GATE_BUDGET`. Pass 2 dealt about 160–210 of the 256 at-risk cards as filler on each line.
- **Tree**: `bot/issue-5309`, i.e. `main` at `80b97c74b5` plus this branch's change. **Control**: the same
  command run with `jackioh` built from `80b97c74b5`, the branch's base. The seeds are the same, and so is
  the at-risk list (both drills are in `SHADOW_WATCH`, and pass 1 adds no other card), so the two runs deal
  the same games and only the AI differs.
- **Machine**: a GitHub Actions runner, 4 cores (AMD EPYC 9V45), with nothing else running. The branch ran
  from 18:24 to 18:49 UTC (1460 s), the control from 18:50 to 19:14 UTC (1425 s).
- **Errors and timeouts**: none on either run. One decision on the branch (pass 2, Laser Drill, easy,
  Radiant) was slow on the clock and fast again when re-timed (R977000), so it counts in raw timeouts only.

The 2026-11-25 figures are pass 2's base-face rows in `training/history/assault-sweep-2026-11-26.md`.
That pass forced 139 at-risk cards, so each drill was drawn in 85 to 138 games there, against 7 to 13
here. Compare plays per game drawn, not drawn counts.

## Pass 1

The report prints a pass-1 line only when it flags it. A line read "clean" was played at least once,
and the report prints no counts for it.

| id | name | tier | face | drawn/games | playable turns | plays | plays per game drawn | control (same seeds) |
|---|---|---|---|---|---|---|---|---|
| stinkyscapeplus-052 | Airblast Drill | easy | base | clean | | ≥1 | | 5/8, 14 playable, 0 plays: 0.000 |
| stinkyscapeplus-052 | Airblast Drill | easy | radiant | clean | | ≥1 | | 3/8, 5 playable, 0 plays: 0.000 |
| stinkyscapeplus-052 | Airblast Drill | hard | base | 3/8 | 4 | 0 | 0.000 | 3/8, 4 playable, 0 plays: 0.000 |
| stinkyscapeplus-052 | Airblast Drill | hard | radiant | 4/8 | 7 | 0 | 0.000 | 4/8, 6 playable, 0 plays: 0.000 |
| stinkyscapeplus-053 | Laser Drill | easy | base | 2/8 | 4 | 0 | 0.000 | the same |
| stinkyscapeplus-053 | Laser Drill | easy | radiant | clean | | ≥1 | | clean |
| stinkyscapeplus-053 | Laser Drill | hard | base | clean | | ≥1 | | clean |
| stinkyscapeplus-053 | Laser Drill | hard | radiant | 3/8 | 8 | 0 | 0.000 | the same |

## Pass 2

Every pass-2 row of the control's report, the drills' and every filler card's alike, matches the
branch's except one raw timeout (above). The control's column is therefore the branch's own figure.

| id | name | tier | face | drawn/games | playable turns | plays | plays per game drawn | control (same seeds) | 2026-11-25 plays per game drawn |
|---|---|---|---|---|---|---|---|---|---|
| stinkyscapeplus-052 | Airblast Drill | easy | base | 13/24 | 18 | 0 | 0.000 | 0.000 | 0.071 (6 in 85) |
| stinkyscapeplus-052 | Airblast Drill | easy | radiant | 9/24 | 10 | 1 | 0.111 | 0.111 | |
| stinkyscapeplus-052 | Airblast Drill | hard | base | 10/27 | 16 | 0 | 0.000 | 0.000 | 0.007 (1 in 138) |
| stinkyscapeplus-052 | Airblast Drill | hard | radiant | 12/24 | 19 | 0 | 0.000 | 0.000 | |
| stinkyscapeplus-053 | Laser Drill | easy | base | 12/25 | 12 | 2 | 0.167 | 0.167 | 0.146 (13 in 89) |
| stinkyscapeplus-053 | Laser Drill | easy | radiant | 8/24 | 8 | 0 | 0.000 | 0.000 | |
| stinkyscapeplus-053 | Laser Drill | hard | base | 11/25 | 18 | 0 | 0.000 | 0.000 | 0.017 (2 in 119) |
| stinkyscapeplus-053 | Laser Drill | hard | radiant | 7/24 | 7 | 1 | 0.143 | 0.143 | |
| stinkyscapeplus-054 | Pneumatic Drill (filler) | easy | base | 2/3 | 2 | 1 | 0.500 | 0.500 | 0.569 (62 in 109) |
| stinkyscapeplus-054 | Pneumatic Drill (filler) | hard | base | 0/3 | 0 | 0 | | | 0.415 (44 in 106) |

## Reading

- **Pass 2 shows no lift.** On the same deals, the branch's pass-2 counts match the control's for every
  card. The drills' plays per game drawn are as low as on 2026-11-25. At Pneumatic Drill's rate (0.4 to 0.57),
  each base line would have shown 4 to 7 plays.
- **Pass 1 shows the change acting.** At easy the branch played Airblast Drill on both faces, while the
  control, on the same seeds, never did: 0 plays in 5 and 3 games drawn, over 14 and 5 playable turns.
- **This agrees with the screen.** The deal screen (R5309000's note) played all 400 games move for move
  as the control did.
- **What is likely still holding them back** (an inference, not measured here): the price itself. The
  probe now prices the drills wherever a play would set them (`crates/ai/tests/ai/giga_hand.rs`). But a
  turn hook is priced as one firing, at `AI_EVAL.turn_hook`'s 0.5, and the free Minerals read as full-cost
  (1) cards (issue #1265 declined to change that). So the drill rarely outweighs the play beside it.
  Changing either would be a decision and a screen of its own.
- **By the sweep's own rule**, a line with no plays flags its card `neverPlayed`. On these small pass-2
  samples, both runs would ban both drills ("2 banned"). That says nothing about this change, since the
  control reads the same. The bans are not written.
