# Screen record, #7990: the AI on Vainglorious group VG-M

**Verdict: no AI change, 0 of 14 banned.** The scenes in `crates/ai/tests/ai/vg_treants_miners.rs` (R7990000)
show the AI playing by its text every card the sweep of record of 2026-12-19 banned or watched. This branch's
sweep over the seven cards that record banned, watched or cut short bans none of them, finds no error and no
timeout once retimed, clears 141, 149 and 172, and leaves 142, 146, 148 and 194 watched. `crates/ai/src/`
changes only three waiver reasons, which the AI never reads; `shadow_ban.rs` and `generation.json` are
untouched. This is a screen, not a report of record: it writes no ban.

- **Tree**: `main` at `9166469`, AI generation 14, with this branch's waiver reasons.
- **Machine**: a 4-core GitHub runner, three to five sweep processes at a time and a test run beside them, so
  the raw timeouts are high; every one was retimed under the margin (R977000), and no timeout stands.
- **Runs**, one card per process as `.github/workflows/sweep.yml` runs them: `jackioh sweep --json <id>`
  (pass 1, 8 seeds a tier and face) for 141, 142, 146, 148, 149, 172 and 194, then
  `jackioh sweep --pass2 <file> <id>` (24 seeds a tier and face) for every one of them at risk: 142 (at risk
  by its own pass 1, so its pass 2 read its pass-1 file) and 146, 148, 149 and 194 (on `SHADOW_BAN` or
  `SHADOW_WATCH`, so their pass 2 ran from an empty pass-1 file). Pass 2's at-risk filler was therefore every
  `SHADOW_BAN` and `SHADOW_WATCH` card, plus 142 in 142's own run, rather than a whole sweep's pass-1 list.
  Then `jackioh sweep --report` over every line: "pass 1 over 7 card(s) …, pass 2 over 5 at-risk card(s) …;
  0 banned, 4 watched, 0 unswept, 0 suspect line(s)".
- **Not swept**: 109, 120, 121, 143, 144, 145 and 147, which the record cleared; the AI's code is unchanged,
  so their games play as they did.

## The cards

| Card | Sweep of record (2026-12-19) | This branch | What changed | Ruling and test |
| --- | --- | --- | --- | --- |
| VG #109 Super Evil GIGAcorp | cleared | not swept | `ACTIVATION_LINE_WAIVED` reason: Hard plays it, no flag in pass 1 | nothing: cleared |
| VG #120 Rivershop | cleared | not swept | nothing | nothing: cleared |
| VG #121 Cull | cleared | not swept | nothing | nothing: cleared |
| VG #141 Gold Treant | cut short, no row | cleared (pass 1 clean) | nothing | nothing: cleared |
| VG #142 Healing Treant | cut short, no row | watched: hard base at risk on pass 1 (1 play on 5 playable turns), pass 2 cleared it (7 plays on 19) | nothing | nothing: not banned or watched by the record |
| VG #143 Crystal Treant | cleared | not swept | nothing | nothing: cleared |
| VG #144 Weapon Treant | cleared | not swept | nothing | nothing: cleared |
| VG #145 Book of Treants | cleared | not swept | `DISCOUNT_WAIVED` reason: it prices only the Treant it adds | nothing: cleared |
| VG #146 Living Forest | watched (easy base on pass 2: 4 plays on 96 turns, mean change −71.4) | watched: pass 2 cleared both easy faces (5 plays each, on 75 and 66 turns) but not the hard ones (1 play each, on 76 and 37) | nothing | R7990000, `r7990000_the_ai_casts_living_forest_before_the_sweep_that_kills_its_treants`, `r7990000_the_ai_keeps_living_forest_when_nothing_clears_its_treants` |
| VG #147 Treant Summoning | cleared | not swept | nothing | nothing: cleared |
| VG #148 Gold Miner | banned (`error`: the shared `ai:hidden` panic, R8388000) | watched: easy and hard base at risk on pass 1 (1 play each), pass 2 cleared both; 0 errors in 128 games | nothing | R7990000, `r7990000_the_ai_lays_gold_miner_on_an_open_board` |
| VG #149 The Kraken | watched (easy Radiant on pass 1; pass 2 cleared) | cleared | nothing | R7990000, `r7990000_the_ai_tributes_two_for_the_kraken_across_an_enemy` |
| VG #172 Crystal Miner | cut short, no row | cleared (pass 1 clean) | `ACTIVATION_LINE_WAIVED` reason: an Activate Attack, unusable the turn it lands | nothing: cleared |
| VG #194 Diamond Hands | watched (easy Radiant on pass 1; pass 2 cleared) | watched: easy base, easy Radiant and hard Radiant at risk on pass 1, pass 2 cleared all three | nothing | R7990000, `r7990000_the_ai_plays_diamond_hands_with_units_at_risk` |

## The report's entries

`SHADOW_BAN` entries: none. Cleared ids: `vainglorious-141`, `vainglorious-149`, `vainglorious-172`.
`SHADOW_WATCH` entries:

```rust
    ("vainglorious-142", "at risk: hard: pass 1 affordable on 5 turns and playable on 5 over 8 games, played 1 time(s), mean evaluate change 14.7; pass 2 cleared: 7 plays over 24 games"),
    ("vainglorious-146", "at risk: easy: pass 1 affordable on 19 turns and playable on 19 over 8 games, never played; pass 2 cleared: 5 plays over 24 games; easy (Radiant): pass 1 affordable on 14 turns and playable on 14 over 8 games, played 1 time(s), mean evaluate change -6.4; pass 2 cleared: 5 plays over 24 games; hard: pass 1 affordable on 24 turns and playable on 24 over 8 games, played 1 time(s), mean evaluate change 0.6; pass 2 affordable on 76 turns and playable on 76 over 24 games, played 1 time(s), mean evaluate change -38.9; hard (Radiant): pass 1 affordable on 23 turns and playable on 23 over 8 games, never played; pass 2 affordable on 37 turns and playable on 37 over 24 games, played 1 time(s), mean evaluate change -1.8"),
    ("vainglorious-148", "at risk: easy: pass 1 affordable on 3 turns and playable on 3 over 8 games, played 1 time(s), mean evaluate change 26.1; pass 2 cleared: 5 plays over 24 games; hard: pass 1 affordable on 5 turns and playable on 5 over 8 games, played 1 time(s), mean evaluate change 27.3; pass 2 cleared: 7 plays over 24 games"),
    ("vainglorious-194", "at risk: easy: pass 1 affordable on 15 turns and playable on 15 over 8 games, played 1 time(s), mean evaluate change 2.0; pass 2 cleared: 4 plays over 24 games; easy (Radiant): pass 1 affordable on 4 turns and playable on 4 over 8 games, played 1 time(s), mean evaluate change 6.2; pass 2 cleared: 10 plays over 24 games; hard (Radiant): pass 1 affordable on 14 turns and playable on 14 over 8 games, never played; pass 2 cleared: 5 plays over 24 games"),
```

## Every line

Errors and timeouts are 0 on every line; raw timeouts are the slow decisions before the retime.

| Card | Pass | Tier | Face | Games | Playable turns | Plays | Errors | Timeouts | Raw timeouts | Mean evaluate change |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| vainglorious-141 | 1 | easy | base | 8 | 7 | 6 | 0 | 0 | 41 | 8.8 |
| vainglorious-141 | 1 | easy | radiant | 8 | 2 | 2 | 0 | 0 | 21 | 16.2 |
| vainglorious-141 | 1 | hard | base | 8 | 3 | 2 | 0 | 0 | 3 | 9.0 |
| vainglorious-141 | 1 | hard | radiant | 8 | 3 | 2 | 0 | 0 | 7 | 11.3 |
| vainglorious-142 | 1 | easy | base | 8 | 6 | 3 | 0 | 0 | 0 | 9.5 |
| vainglorious-142 | 1 | easy | radiant | 8 | 5 | 5 | 0 | 0 | 3 | 14.5 |
| vainglorious-142 | 1 | hard | base | 8 | 5 | 1 | 0 | 0 | 7 | 14.7 |
| vainglorious-142 | 1 | hard | radiant | 8 | 4 | 4 | 0 | 0 | 0 | 14.2 |
| vainglorious-142 | 2 | easy | base | 24 | 17 | 8 | 0 | 0 | 2 | 9.1 |
| vainglorious-142 | 2 | easy | radiant | 24 | 11 | 11 | 0 | 0 | 46 | 15.1 |
| vainglorious-142 | 2 | hard | base | 24 | 19 | 7 | 0 | 0 | 24 | 7.7 |
| vainglorious-142 | 2 | hard | radiant | 24 | 4 | 4 | 0 | 0 | 47 | 15.5 |
| vainglorious-146 | 1 | easy | base | 8 | 19 | 0 | 0 | 0 | 33 | n/a |
| vainglorious-146 | 1 | easy | radiant | 8 | 14 | 1 | 0 | 0 | 18 | -6.4 |
| vainglorious-146 | 1 | hard | base | 8 | 24 | 1 | 0 | 0 | 16 | 0.6 |
| vainglorious-146 | 1 | hard | radiant | 8 | 23 | 0 | 0 | 0 | 22 | n/a |
| vainglorious-146 | 2 | easy | base | 24 | 75 | 5 | 0 | 0 | 66 | -7.9 |
| vainglorious-146 | 2 | easy | radiant | 24 | 66 | 5 | 0 | 0 | 115 | -4.7 |
| vainglorious-146 | 2 | hard | base | 24 | 76 | 1 | 0 | 0 | 35 | -38.9 |
| vainglorious-146 | 2 | hard | radiant | 24 | 37 | 1 | 0 | 0 | 33 | -1.8 |
| vainglorious-148 | 1 | easy | base | 8 | 3 | 1 | 0 | 0 | 13 | 26.1 |
| vainglorious-148 | 1 | easy | radiant | 8 | 2 | 2 | 0 | 0 | 8 | 55.5 |
| vainglorious-148 | 1 | hard | base | 8 | 5 | 1 | 0 | 0 | 11 | 27.3 |
| vainglorious-148 | 1 | hard | radiant | 8 | 6 | 2 | 0 | 0 | 2 | 22.3 |
| vainglorious-148 | 2 | easy | base | 24 | 14 | 5 | 0 | 0 | 46 | 20.1 |
| vainglorious-148 | 2 | easy | radiant | 24 | 15 | 7 | 0 | 0 | 26 | 33.0 |
| vainglorious-148 | 2 | hard | base | 24 | 24 | 7 | 0 | 0 | 39 | 16.8 |
| vainglorious-148 | 2 | hard | radiant | 24 | 13 | 4 | 0 | 0 | 46 | 24.9 |
| vainglorious-149 | 1 | easy | base | 8 | 3 | 2 | 0 | 0 | 65 | 34.5 |
| vainglorious-149 | 1 | easy | radiant | 8 | 2 | 2 | 0 | 0 | 3 | 31.3 |
| vainglorious-149 | 1 | hard | base | 8 | 4 | 4 | 0 | 0 | 2 | 14.0 |
| vainglorious-149 | 1 | hard | radiant | 8 | 8 | 6 | 0 | 0 | 18 | 26.3 |
| vainglorious-149 | 2 | easy | base | 24 | 8 | 8 | 0 | 0 | 33 | 21.5 |
| vainglorious-149 | 2 | easy | radiant | 24 | 7 | 6 | 0 | 0 | 99 | 26.9 |
| vainglorious-149 | 2 | hard | base | 24 | 23 | 8 | 0 | 0 | 6 | 15.3 |
| vainglorious-149 | 2 | hard | radiant | 24 | 10 | 6 | 0 | 0 | 41 | 30.4 |
| vainglorious-172 | 1 | easy | base | 8 | 2 | 2 | 0 | 0 | 0 | 13.9 |
| vainglorious-172 | 1 | easy | radiant | 8 | 4 | 4 | 0 | 0 | 4 | 19.5 |
| vainglorious-172 | 1 | hard | base | 8 | 6 | 3 | 0 | 0 | 7 | 12.2 |
| vainglorious-172 | 1 | hard | radiant | 8 | 5 | 3 | 0 | 0 | 8 | 27.4 |
| vainglorious-194 | 1 | easy | base | 8 | 15 | 1 | 0 | 0 | 31 | 2.0 |
| vainglorious-194 | 1 | easy | radiant | 8 | 4 | 1 | 0 | 0 | 52 | 6.2 |
| vainglorious-194 | 1 | hard | base | 8 | 19 | 3 | 0 | 0 | 15 | 2.0 |
| vainglorious-194 | 1 | hard | radiant | 8 | 14 | 0 | 0 | 0 | 1 | n/a |
| vainglorious-194 | 2 | easy | base | 24 | 22 | 4 | 0 | 0 | 56 | 1.6 |
| vainglorious-194 | 2 | easy | radiant | 24 | 37 | 10 | 0 | 0 | 86 | 3.0 |
| vainglorious-194 | 2 | hard | base | 24 | 31 | 3 | 0 | 0 | 25 | 2.0 |
| vainglorious-194 | 2 | hard | radiant | 24 | 30 | 5 | 0 | 0 | 3 | 4.1 |
