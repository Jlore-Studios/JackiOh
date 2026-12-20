# Screen record, #7990: the AI on Vainglorious group VG-M

**Verdict: no AI change.** The scenes in `crates/ai/tests/ai/vg_treants_miners.rs` (R7990000) show the AI
playing every card the sweep of record of 2026-12-19 banned or watched by its text, and this branch's
sweep finds no error, timeout or `neverPlayed` flag on any card it reached. `crates/ai/src/` changes only
three waiver reasons, which the AI never reads; `shadow_ban.rs` and `generation.json` are untouched.

- **Tree**: `main` at `9166469`, AI generation 14, with this branch's waiver reasons.
- **Machine**: a 4-core GitHub runner, three sweep processes at a time, with test builds running beside
  them (so the raw timeouts are high; every one was retimed under the margin, R977000).
- **Runs**, one card per process as `.github/workflows/sweep.yml` runs them:
  `jackioh sweep --json <id>` (pass 1, 8 seeds a tier and face), then for the banned and watched cards
  `jackioh sweep --pass2 <its pass-1 file> <id>` (24 seeds a tier and face; the at-risk filler is every
  `SHADOW_BAN` and `SHADOW_WATCH` card, 184 of them). The run's time budget cut pass 2 short: the lines
  below are every one that finished. No `--report` was printed, since a report over half a pass 2 would
  judge cards on part of their games.

## The cards

| Card | Sweep of record (2026-12-19) | This branch | What changed | Ruling and test |
| --- | --- | --- | --- | --- |
| VG #109 Super Evil GIGAcorp | cleared | not swept (the AI is unchanged) | `ACTIVATION_LINE_WAIVED` reason: Hard plays it, no flag in pass 1 | nothing: cleared |
| VG #120 Rivershop | cleared | not swept | nothing | nothing: cleared |
| VG #121 Cull | cleared | not swept | nothing | nothing: cleared |
| VG #141 Gold Treant | cut short, no row | pass 1 clean: 12 plays on 15 playable turns | nothing | nothing: cleared |
| VG #142 Healing Treant | cut short, no row | pass 1 clean: 13 plays on 20 playable turns | nothing | nothing: cleared |
| VG #143 Crystal Treant | cleared | not swept | nothing | nothing: cleared |
| VG #144 Weapon Treant | cleared | not swept | nothing | nothing: cleared |
| VG #145 Book of Treants | cleared | not swept | `DISCOUNT_WAIVED` reason: it prices only the Treant it adds | nothing: cleared |
| VG #146 Living Forest | watched (easy base: 4 plays on 96 turns, mean change −71.4) | pass 1 at risk (2 plays on 80 turns); pass 2 easy base: 5 plays on 75 turns, mean change −7.9, no flag | nothing | R7990000, `r7990000_the_ai_casts_living_forest_before_the_sweep_that_kills_its_treants` |
| VG #147 Treant Summoning | cleared | not swept | nothing | nothing: cleared |
| VG #148 Gold Miner | banned (`error`: the shared `ai:hidden` panic, R8388000) | pass 1 clean; pass 2 easy base and Radiant: 0 errors in 48 games, 12 plays | nothing | R7990000, `r7990000_the_ai_lays_gold_miner_on_an_open_board` |
| VG #149 The Kraken | watched (pass 1 only; pass 2 cleared) | not reached in the time budget | nothing | R7990000, `r7990000_the_ai_tributes_two_for_the_kraken_across_an_enemy` |
| VG #172 Crystal Miner | cut short, no row | pass 1 clean: 12 plays on 17 playable turns | `ACTIVATION_LINE_WAIVED` reason: an Activate Attack, unusable the turn it lands | nothing: cleared |
| VG #194 Diamond Hands | watched (pass 1 only; pass 2 cleared) | not reached in the time budget | nothing | R7990000, `r7990000_the_ai_plays_diamond_hands_with_units_at_risk` |

## Every line that finished

| Card | Pass | Tier | Face | Games | Playable turns | Plays | Errors | Timeouts | Mean evaluate change |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| vainglorious-141 | 1 | easy | base | 8 | 7 | 6 | 0 | 0 | 8.8 |
| vainglorious-141 | 1 | easy | radiant | 8 | 2 | 2 | 0 | 0 | 16.2 |
| vainglorious-141 | 1 | hard | base | 8 | 3 | 2 | 0 | 0 | 9.0 |
| vainglorious-141 | 1 | hard | radiant | 8 | 3 | 2 | 0 | 0 | 11.3 |
| vainglorious-142 | 1 | easy | base | 8 | 6 | 3 | 0 | 0 | 9.5 |
| vainglorious-142 | 1 | easy | radiant | 8 | 5 | 5 | 0 | 0 | 14.5 |
| vainglorious-142 | 1 | hard | base | 8 | 5 | 1 | 0 | 0 | 14.7 |
| vainglorious-142 | 1 | hard | radiant | 8 | 4 | 4 | 0 | 0 | 14.2 |
| vainglorious-146 | 1 | easy | base | 8 | 19 | 0 | 0 | 0 | n/a |
| vainglorious-146 | 1 | easy | radiant | 8 | 14 | 1 | 0 | 0 | -6.4 |
| vainglorious-146 | 1 | hard | base | 8 | 24 | 1 | 0 | 0 | 0.6 |
| vainglorious-146 | 1 | hard | radiant | 8 | 23 | 0 | 0 | 0 | n/a |
| vainglorious-146 | 2 | easy | base | 24 | 75 | 5 | 0 | 0 | -7.9 |
| vainglorious-148 | 1 | easy | base | 8 | 3 | 1 | 0 | 0 | 26.1 |
| vainglorious-148 | 1 | easy | radiant | 8 | 2 | 2 | 0 | 0 | 55.5 |
| vainglorious-148 | 1 | hard | base | 8 | 5 | 1 | 0 | 0 | 27.3 |
| vainglorious-148 | 1 | hard | radiant | 8 | 6 | 2 | 0 | 0 | 22.3 |
| vainglorious-148 | 2 | easy | base | 24 | 14 | 5 | 0 | 0 | 20.1 |
| vainglorious-148 | 2 | easy | radiant | 24 | 15 | 7 | 0 | 0 | 33.0 |
| vainglorious-172 | 1 | easy | base | 8 | 2 | 2 | 0 | 0 | 13.9 |
| vainglorious-172 | 1 | easy | radiant | 8 | 4 | 4 | 0 | 0 | 19.5 |
| vainglorious-172 | 1 | hard | base | 8 | 6 | 3 | 0 | 0 | 12.2 |
| vainglorious-172 | 1 | hard | radiant | 8 | 5 | 3 | 0 | 0 | 27.4 |
