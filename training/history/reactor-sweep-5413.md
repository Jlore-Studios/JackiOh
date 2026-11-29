# Impact Reactor sweep, issue #5413, 2026-11-29

R186's two-pass sweep over S+ #56 Impact Reactor, run on issue #5413's branch (R5413000: the AI counts the
infinite mana a card on the field will give its side), then run again with the control binary on the same
seeds. **This is not a report of record.** It is named so that neither `sweep --write` nor
`scripts/ci-scope.sh` reads it as a `sweep-*.md` report, and its bans are not written to
`crates/ai/src/shadow_ban.rs`.

## How it ran

- **Command**: `cargo jackioh sweep stinkyscapeplus-056`, both passes, since the card is in `SHADOW_WATCH`.
  Pass 1 played 8 seeds per tier and face, and pass 2 played 24 at `AI_GATE_BUDGET`. Pass 2 dealt 192 to 252
  of the 350 at-risk cards as filler on each line.
- **Tree**: `bot/issue-5413`, i.e. `main` at `b5f64a3db3` plus this branch's change. **Control**: the same
  command run with `jackioh` built from `b5f64a3db3`, the branch's base. The seeds are the same, and so is
  the at-risk list (the Reactor is in `SHADOW_WATCH`, and pass 1 adds no other card), so the two runs deal
  the same games and only the AI differs.
- **Machine**: a GitHub Actions runner, 4 cores (AMD EPYC 7763), with nothing else running. The branch ran
  from 10:58 to 11:16 UTC (1059 s), the control from 11:16 to 11:35 UTC (1135 s).
- **Errors and timeouts**: no errors and no timeouts on either run. Some decisions were slow on the clock and
  fast again when re-timed (R977000), so they count in raw timeouts only: 2 on the branch, 5 on the control.

The 2026-11-29 figures are pass 2's base-face rows in `training/history/sweep-2026-11-29.md` (lines
845-846), on the card as it is today (it last changed in #4897). That pass dealt Impact Reactor in 97 games
at easy and 127 at hard, against 10 to 14 here. Compare plays per game drawn, not drawn counts.

## Pass 1

The report prints a pass-1 line only when it flags it, so a line read "clean" was played at least once.
The branch's `SHADOW_WATCH` row gives the counts of its clean easy and hard base lines.

| id | name | tier | face | drawn/games | affordable turns | playable turns | plays | control (same seeds) |
|---|---|---|---|---|---|---|---|---|
| stinkyscapeplus-056 | Impact Reactor | easy | base | clean (8 games) | 27 | 6 | 1 | clean |
| stinkyscapeplus-056 | Impact Reactor | easy | radiant | 2/8 | 10 | 6 | 0 | the same |
| stinkyscapeplus-056 | Impact Reactor | hard | base | clean (8 games) | 16 | 9 | 1 | 5/8, 23 affordable, 13 playable, 0 plays |
| stinkyscapeplus-056 | Impact Reactor | hard | radiant | clean | | | ≥1 | 5/8, 15 affordable, 6 playable, 0 plays |

## Pass 2

| id | name | tier | face | drawn/games | affordable turns | playable turns | plays | plays per game drawn | mean eval delta | control (same seeds) | 2026-11-29 plays per game drawn |
|---|---|---|---|---|---|---|---|---|---|---|---|
| stinkyscapeplus-056 | Impact Reactor | easy | base | 14/24 | 46 | 29 | 6 | 0.429 | 1.8 | 4 in 14, 0.286 (55 affordable, 37 playable) | 0.093 (9 in 97) |
| stinkyscapeplus-056 | Impact Reactor | easy | radiant | 10/24 | 35 | 19 | 3 | 0.300 | 6.7 | 1 in 10, 0.100 (44, 24) | |
| stinkyscapeplus-056 | Impact Reactor | hard | base | 11/24 | 34 | 18 | 2 | 0.182 | 8.3 | 0 in 11, 0.000 (49, 25): `neverPlayed` | 0.016 (2 in 127) |
| stinkyscapeplus-056 | Impact Reactor | hard | radiant | 11/24 | 25 | 14 | 1 | 0.091 | 3.1 | 0 in 11, 0.000 (28, 17): `neverPlayed` | |

The Reactor is forced into every pass-2 game, so once it is played differently the rest of the game
differs too: 104 of the 580 filler rows differ between the two reports, and no filler row is flagged in
either.

## Reading

- **The branch plays the card more, on every line.** On the same deals, pass 2's plays per game drawn rose
  from 0.286 to 0.429 at easy base, from 0.100 to 0.300 at easy Radiant, and from 0 to 0.182 and 0.091 at hard.
  Pass 1 shows the same at hard: the control never played the card in 5 games drawn on either face, and the
  branch played it on both.
- **The AI's own evaluation now rates the play.** The mean evaluate change of a Reactor play rose from 0.0
  (control, easy base) to 1.8, and at hard base the branch's 2 plays read 8.3, where the 2026-11-29 sweep's
  read 0.3.
- **The playable turns fell** (29 against 37 at easy base, 18 against 25 at hard base). An inference the
  sweep does not measure: each play takes the card out of hand, so it sits there playable on fewer turns.
- **By the sweep's own rule**, the control's report bans the card ("1 banned": `neverPlayed` at hard on
  both faces), and the branch's keeps it in `SHADOW_WATCH` ("0 banned, 1 watched"). These samples are small
  (10 to 14 games drawn a line), so this says the change acts, not how often the card is now played over a
  whole sweep. The bans are not written.
