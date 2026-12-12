# Screen record, #6742: does Hard underplay Psy Op's symmetric Brittle?

**Verdict: drop, no candidate.** The diagnosis found no defect to change, so no candidate was built and
no forced-card screen ran (`training/improve.md`, How much a result says: a no-op or an unmotivated change
is not screened to get a verdict). `crates/ai/src/` is unchanged; the diagnosis scenes stay as tests in
`crates/ai/tests/ai/brittle.rs`. The shadow ban gains no entry: Psy Op keeps its `SHADOW_WATCH` row
(`crates/ai/src/shadow_ban.rs`), untouched.

- **Card**: Stinkyscape++ #12 Psy Op, `stinkyscapeplusplus-012`, cost 1 embiggen 2, a Spell: give every
  Unit Brittle 3 (Radiant: 2); embiggened, only the enemy's Units.
- **Tree**: `main` at `b12926a96a60b85a1c01d2e21669df28406f295d` (the sweep of record ran at `44ae8e6`;
  #6389 has since changed `evaluate.rs` and `search.rs`).

## The hunch, against the code

The issue guessed that Hard's evaluation reads the base face's own-side weakening as pure cost. It does
not. Hard scores a line on the state after it: `unit_worth` (`crates/ai/src/evaluate.rs`) multiplies each
unit's worth, on either side alike, by `brittle_share`, `1 − brittle_discount / n` with `brittle_discount`
0.5 (`AI_EVAL`), so 1/6 off at the base face's Brittle 3 and 1/4 off at Radiant's 2, and the root takes the
seat's material less the enemy's. The own side's loss therefore already nets against the enemy's, and a
change that "prices symmetric grants net of their own-side weakening" would change nothing.

## What the sweep of record measured

`training/history/sweep-2026-12-08.md` lines 37-38 and 755-758:

- pass 1 (8 games per face, the card forced into Hard's deck, against greedy on Easy's handicap): Hard
  never cast it, on 13 playable base-face turns over 4 games and 6 Radiant-face turns over 2;
- pass 2 (24 games per face, also forced): Hard cast it 5 times on 30 playable base-face turns (mean
  evaluation change +1.1) and 4 times on 34 Radiant-face turns (+4.3), and pass 2 cleared it.

The issue's "forced games" are this pass 2, not `cargo jackioh stats --force`. Pass 1's sample is 19
playable turns, on a seat playing a handicapped greedy opponent, where it may often lead on board and the
symmetric face then costs it more than it takes from the enemy.

## Sweep pass 1, re-run on this tree (not of record)

`cargo jackioh sweep --json stinkyscapeplusplus-012` on this tree, 2026-12-12, one process on a 4-core
runner (11 min 50 s, 7 of them the release build; a short debug test and a clippy run shared the machine
for part of it, which can move the timeout counts, not the plays). The same seeds as the sweep's pass 1
(`sweep:<tier>:<id>:<n>`), but the AI and the pool have moved since `44ae8e6`, so the games differ.

| tier | face | flags | drawn/games | affordable turns | playable turns | plays | timeouts | raw timeouts | eval delta sum |
|---|---|---|---|---|---|---|---|---|---|
| easy | base | — | 6/8 | 22 | 22 | 3 | 0 | 2 | -41.9 |
| easy | radiant | — | 6/8 | 17 | 17 | 3 | 0 | 0 | +28.7 |
| hard | base | — | 5/8 | 18 | 18 | 1 | 0 | 5 | +5.3 |
| hard | radiant | — | 3/8 | 6 | 6 | 1 | 0 | 0 | +23.9 |

Hard casts it on both faces here, and no row raises `neverPlayed`: on the current tree pass 1 alone would
not have put the card at risk. One cast in 18 and one in 6 is still a low rate, which fits the scenes below:
Hard casts the symmetric face only where the enemy's board outweighs its own, and against the handicapped
greedy seat it plausibly leads on board more often than not (not measured here).

## The scenes

Psy Op the AI's only hand card, its own Units summoned this turn so it has no attack to make, the enemy
holding Mr. Vanilla (`core-008`, a 4/4) in hand; seed `ai-psy-op`, the AI on turn 9. "Hold", "base cast"
and "embiggened cast" are `evaluate(…, NextSwing::Enemy, &AI_EVAL)` of the state as it is and after each
cast. "Hard" is the face `play_ai_turn` cast on seeds `r6742-a` to `r6742-d` at `AI_GATE_BUDGET` and then
at `AI_BUDGET` (`B` base, `E` embiggened, `-` held). A 2/2 is `stand-in (2) 2/2`.

| face | mana | board | hold | base cast | embiggened cast | Hard |
|---|---|---|---|---|---|---|
| base | 1 | enemy three 4/4s, own one 2/2 | -56.100 | -53.733 | — | BBBBBBBB |
| base | 1 | one 4/4 each | -29.900 | -31.200 | — | -------- |
| base | 1 | own three 4/4s, enemy one 2/2 | -3.100 | -8.067 | — | -------- |
| base | 2 | enemy three 4/4s, own one 2/2 | -56.100 | -53.733 | -53.000 | EEEEEEEE |
| base | 2 | one 4/4 each | -29.900 | -31.200 | -29.733 | EEEEEEEE |
| base | 2 | own three 4/4s, enemy one 2/2 | -3.100 | -8.067 | -3.667 | EEEEEEEE |
| Radiant | 1 | enemy three 4/4s, own one 2/2 | -55.600 | -51.900 | — | BBBBBBBB |
| Radiant | 1 | one 4/4 each | -29.400 | -31.200 | — | -------- |
| Radiant | 1 | own three 4/4s, enemy one 2/2 | -2.600 | -9.900 | — | -------- |
| Radiant | 2 | enemy three 4/4s, own one 2/2 | -55.600 | -51.900 | -50.800 | EEEEEEEE |
| Radiant | 2 | one 4/4 each | -29.400 | -31.200 | -29.000 | EEEEEEEE |
| Radiant | 2 | own three 4/4s, enemy one 2/2 | -2.600 | -9.900 | -3.300 | EEEEEEEE |

What they show:

- On mirrored boards the base cast scores exactly the hand card it spends (-1.3 base, -1.8 Radiant, whose
  hand card is priced higher): the weakening nets to zero, it is not read as a cost.
- At 1 mana Hard casts the base face wherever its evaluation scores the cast above holding the card, and
  holds it wherever the cast scores below: a correct decline, not a defect.
- With 2 mana Hard casts the enemy-only face on every board. On the board it leads, the static score after
  the embiggened cast is 0.567 (base) and 0.700 (Radiant) below holding, and Hard casts it anyway: the
  search reads more than the static score (the enemy's reply, its hand), and in any case that is a cast,
  not the skip the issue is about.
- No search defect: on no scene did Hard hold a card its own evaluation scored above holding it.

The tests: `psy_ops_own_side_weakening_nets_against_the_enemys`,
`hard_casts_psy_op_when_the_enemy_board_outweighs_its_own`,
`hard_holds_psy_op_when_its_own_board_outweighs_the_enemys` and
`hard_pays_for_the_embiggened_psy_op_where_it_holds_the_base_face`
(`cargo test -p jackioh-ai --test ai brittle::`).

## Why no screen ran

The plan for #6742 decided before any code: a candidate only for a defect the diagnosis finds (Hard
holding a cast its evaluation scores above holding, or a mispricing the scenes show in numbers), and no
screen without a candidate. The scenes found neither. Rejected without a defect behind them, as the plan
set out: moving `brittle_discount` (it reprices every printed-Brittle card and R4154402's Living Bomb
share), weighting the enemy's Brittle above the AI's own, the shadow ban, `AI_BUDGET` and card data.

If a later sweep of record shows Hard skipping Psy Op on boards where it trails, start from a scene of
that board: the tests above say where the evaluation's line between casting and holding falls today.
